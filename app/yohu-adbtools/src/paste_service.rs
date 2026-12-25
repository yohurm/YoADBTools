//! 投屏粘贴执行。剪贴板快照和 IME 正文只在输入端不同，使用同一个计划器和控制队列。
mod jobs;
mod stage;

use crate::clipboard::{self, ClipboardError};
use crate::state::AppState;
pub(crate) use jobs::PasteJobs;
use tauri::AppHandle;
use yohu_domain::paste::{
    plan_paste, ClipContent, PasteContext, PastePlan, PasteRefusal, PasteStep,
};
use yohu_mirror::MirrorError;
use yohu_protocol::{
    android_key, android_meta, ClipKind, ClipSummary, MirrorControlMessage as Message,
    MirrorPasteOutcome, MirrorPasteRequest, PasteIntent,
};

#[derive(Debug)]
pub(crate) enum PasteError {
    Clipboard(ClipboardError),
    Control(MirrorError),
    File(yohu_files::FileError),
    Staging,
    TooLarge,
    Cancelled,
}

pub(crate) async fn peek(app: &AppHandle) -> Result<ClipSummary, ClipboardError> {
    Ok(ClipContent::from_snapshot(&clipboard::read(app).await?).summary())
}

fn refused(reason: PasteRefusal) -> MirrorPasteOutcome {
    MirrorPasteOutcome {
        ok: false,
        kind: None,
        chars: 0,
        truncated: false,
        refusal: Some(reason.kind()),
        note: None,
    }
}

fn complete(plan: &PastePlan, note: Option<String>) -> MirrorPasteOutcome {
    MirrorPasteOutcome {
        ok: true,
        kind: Some(plan.kind),
        chars: plan.chars,
        truncated: plan.truncated,
        refusal: None,
        note,
    }
}

fn press(messages: &mut Vec<Message>, keycode: u32, meta_state: u32) {
    messages.extend([true, false].map(|down| Message::Key {
        keycode,
        down,
        repeat: 0,
        meta_state,
    }));
}

fn deliver(
    plan: PastePlan,
    enqueue: impl FnOnce(&[Message]) -> Result<(), MirrorError>,
) -> Result<MirrorPasteOutcome, PasteError> {
    let outcome = complete(&plan, None);
    let mut messages = Vec::new();
    for step in plan.steps {
        match step {
            PasteStep::DeviceClipboardText { text } => {
                messages.push(Message::SetClipboard { text, paste: false })
            }
            PasteStep::ForwardCtrlV => press(&mut messages, android_key::V, android_meta::CTRL),
            PasteStep::PressEnter => press(&mut messages, android_key::ENTER, 0),
            PasteStep::StageFile { .. } => unreachable!("文件计划交给暂存执行器"),
        }
    }
    enqueue(&messages).map_err(PasteError::Control)?;
    Ok(outcome)
}

fn context(state: &AppState, serial: &str, generation: u64) -> PasteContext {
    let control = state.services.mirror.can_control(serial, generation);
    PasteContext {
        control,
        file_stage: control,
        ..Default::default()
    }
}

pub(crate) fn send(
    state: &AppState,
    serial: &str,
    generation: u64,
    text: String,
) -> Result<MirrorPasteOutcome, PasteError> {
    if text.is_empty() {
        return Ok(refused(PasteRefusal::Empty));
    }
    let content = ClipContent {
        text: Some(text),
        ..Default::default()
    };
    match plan_paste(
        &content,
        &context(state, serial, generation),
        PasteIntent::Text,
    ) {
        Err(reason) => Ok(refused(reason)),
        Ok(plan) => deliver(plan, |messages| {
            state
                .services
                .mirror
                .enqueue_controls(serial, generation, messages)
        }),
    }
}

pub(crate) async fn paste(
    app: &AppHandle,
    state: &AppState,
    req: MirrorPasteRequest,
) -> Result<MirrorPasteOutcome, PasteError> {
    let MirrorPasteRequest {
        serial,
        generation,
        intent,
    } = req;
    if !state.services.mirror.can_control(&serial, generation) {
        return Ok(refused(PasteRefusal::ControlOff));
    }
    let job =
        state
            .jobs
            .mirror_sessions
            .pastes
            .begin(&serial, generation, &state.shared.root_cancel);
    let snapshot = clipboard::read(app).await.map_err(PasteError::Clipboard)?;
    let content = ClipContent::from_snapshot(&snapshot);
    let _turn = job.turn().await?;
    let plan = match plan_paste(&content, &context(state, &serial, generation), intent) {
        Ok(plan) => plan,
        Err(reason) => return Ok(refused(reason)),
    };
    match plan.kind {
        ClipKind::Files | ClipKind::Image => stage::run(state, &job, plan).await,
        _ => deliver(plan, |messages| {
            state
                .services
                .mirror
                .enqueue_controls(&serial, generation, messages)
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(intent: PasteIntent) -> PastePlan {
        let content = ClipContent {
            text: Some("中文🙂".to_owned()),
            ..Default::default()
        };
        plan_paste(
            &content,
            &PasteContext {
                control: true,
                ..Default::default()
            },
            intent,
        )
        .unwrap()
    }

    #[test]
    fn clipboard_and_keyboard_share_a_single_ordered_submission() {
        for (intent, length) in [
            (PasteIntent::ClipboardOnly, 1),
            (PasteIntent::Auto, 3),
            (PasteIntent::Text, 3),
            (PasteIntent::PasteAndSend, 5),
        ] {
            let result = deliver(plan(intent), |messages| {
                assert_eq!(messages.len(), length);
                assert!(matches!(&messages[0], Message::SetClipboard { text, paste: false } if text == "中文🙂"));
                let (pairs, tail) = messages[1..].as_chunks::<2>();
                assert!(tail.is_empty());
                let keys = [(android_key::V, android_meta::CTRL), (android_key::ENTER, 0)];
                for (pair, (key, meta)) in pairs.iter().zip(keys) {
                    for (message, pressed) in pair.iter().zip([true, false]) {
                        assert!(matches!(message, Message::Key { keycode, down, repeat: 0, meta_state }
                            if *keycode == key && *down == pressed && *meta_state == meta));
                    }
                }
                Ok(())
            }).unwrap();
            assert_eq!(result.chars, 3);
            assert!(!serde_json::to_string(&result).unwrap().contains("中文"));
        }
    }

    #[test]
    fn no_success_on_queue_failure() {
        assert!(matches!(
            deliver(plan(PasteIntent::Auto), |_| Err(MirrorError::ControlFull)),
            Err(PasteError::Control(MirrorError::ControlFull))
        ));
    }
}
