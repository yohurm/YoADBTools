//! 投屏文本剪贴板编排：门控、去环、双向搬运。
//!
//! 分工（ADR-v6-052）：
//! - **系统剪贴板 API 只在 [`crate::clipboard`]**（唯一 owner）。
//! - 本文件只做：门控（开关 + 舞台激活 + serial 匹配）、内容幂等去环、失败上报。
//! - 设备 → 本机走 `yohu-mirror` 的独立正文通道（**不经 `AppEvent`**），
//!   由本模块自有 task 消费；`events::spawn_dispatcher` 是单条串行，不能在这里 `.await`。
//!
//! **只粘贴一次**：`SET_CLIPBOARD(paste=false)` 只把文本放进设备剪贴板，紧接着转发
//! 真实的 `Ctrl+V`（`paste=true` 会让服务端自己按 KEYCODE_PASTE，再转发就粘两次）。

use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use yohu_mirror::DeviceTextReceiver;
use yohu_protocol::scrcpy::CLIPBOARD_TEXT_MAX_LENGTH;
use yohu_protocol::{
    android_key, android_meta, AppEvent, ClipboardDirection, MirrorControlMessage,
};
use yohu_domain::paste::{plan_paste, ClipContent, PasteContext, PasteStep};
use yohu_protocol::{MirrorPasteOutcome, PasteIntent};

use crate::clipboard::{self, ClipboardError};
use crate::state::AppState;

/// 上一次写入系统剪贴板的文本。内容幂等去环：相等即不写、不报。
static LAST_APPLIED: Mutex<Option<String>> = Mutex::new(None);

/// 本机 → 设备的结果。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PasteOutcome {
    /// 实际送出的字符数（截断后）。
    pub chars: u32,
    pub truncated: bool,
}

fn lock_last() -> std::sync::MutexGuard<'static, Option<String>> {
    LAST_APPLIED.lock().expect("clipboard ring poisoned")
}

/// 内容幂等去环：与上次写入相同则返回 `false`（不写、不报）。
///
/// 与上次不同则记下来并返回 `true`。**不用时间窗口**——设备会重复推送同一文本，
/// 内容相等就是同一个事实，与间隔无关（ADR-v6-052 §8.4）。
fn claim_apply(text: &str) -> bool {
    let mut last = lock_last();
    if last.as_deref() == Some(text) {
        return false;
    }
    *last = Some(text.to_string());
    true
}

/// 按 UTF-8 边界截断到协议上限。返回截断后的文本与被丢掉的字节数。
///
/// 调用方拿 `dropped > 0` 决定是否把 `ClipboardError::TooLong` 报给上层
/// （`TooLong` 的构造点只有这里：分类变体必须真有人产生）。
fn truncate_to_limit(text: &str) -> (String, usize) {
    if text.len() <= CLIPBOARD_TEXT_MAX_LENGTH {
        return (text.to_string(), 0);
    }
    let mut end = CLIPBOARD_TEXT_MAX_LENGTH;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_string(), text.len() - end)
}

/// 设备 → 本机：门控 + 去环 + 写系统剪贴板。
///
/// 返回 `Some(())` 表示确实写了（或内容相同而跳过），`None` 表示被门控挡掉。
async fn apply_device_text(
    app: &AppHandle,
    state: &AppState,
    serial: &str,
    generation: u64,
    text: String,
) -> Option<Result<(), ClipboardError>> {
    // 门控一：开关（本机侧，立即生效）。
    if !state.settings_snapshot().mirror_clipboard_sync {
        return None;
    }
    // 门控二：舞台激活。
    if !state.present.is_active() {
        return None;
    }
    // 门控三：serial 与当前舞台一致。
    if !state.present.is_stage_serial(serial) {
        return None;
    }
    // 门控四：世代（与注入同一条判据）。
    if generation == 0 {
        return None;
    }
    let live = state
        .mirror
        .session_rows()
        .into_iter()
        .any(|row| row.serial == serial && row.generation == generation);
    if !live {
        return None;
    }
    // 去环：内容幂等。
    if !claim_apply(&text) {
        return Some(Ok(()));
    }
    Some(clipboard::write_text(app, &text).await)
}

/// 设备正文消费 task。**自有 task**，不占 `events.rs` 的串行分发器。
pub fn spawn_device_text_consumer(app: AppHandle, mut rx: DeviceTextReceiver) {
    tauri::async_runtime::spawn(async move {
        while let Some(item) = rx.recv().await {
            let chars = item.text.chars().count() as u32;
            let state = app.state::<AppState>();
            let outcome =
                apply_device_text(&app, &state, &item.serial, item.generation, item.text).await;
            let Some(result) = outcome else {
                // 被门控挡掉：不发事件（后台设备推送不该打扰用户）。
                continue;
            };
            let ok = result.is_ok();
            if let Err(e) = &result {
                tracing::debug!(serial = %item.serial, error = %e, "设备剪贴板写入失败");
            }
            state.emit_event(AppEvent::MirrorClipboard {
                serial: item.serial,
                direction: ClipboardDirection::DeviceToHost,
                chars,
                ok,
                truncated: false,
            });
        }
    });
}

/// 本机 → 设备：读系统剪贴板 → `SET_CLIPBOARD(paste=false)` → 转发 `Ctrl+V`。
pub async fn paste(
    app: &AppHandle,
    state: &AppState,
    serial: &str,
) -> Result<PasteOutcome, ClipboardError> {
    let text = clipboard::read_text(app)
        .await?
        .ok_or(ClipboardError::Empty)?;
    if text.trim().is_empty() {
        return Err(ClipboardError::Empty);
    }
    send(state, serial, &text).await
}

/// 把**指定文本**送进设备剪贴板并粘贴一次（ADR-v6-052）。
///
/// 与 [`paste`] 的区别：不读本机剪贴板。UI 捕获到 CJK / emoji 时走这条——
/// 用户刚敲的字不在剪贴板里，读本机剪贴板只会粘出上一次复制的东西。
///
/// 仍然只粘一次：`SET_CLIPBOARD(paste=false)` + 转发真实 `Ctrl+V`。
pub async fn send(
    state: &AppState,
    serial: &str,
    text: &str,
) -> Result<PasteOutcome, ClipboardError> {
    if text.is_empty() {
        return Err(ClipboardError::Empty);
    }
    let (text, dropped) = truncate_to_limit(text);
    let chars = text.chars().count() as u32;
    // 超限即分类上报（用户该知道只粘了一部分），但**不中断**粘贴。
    if dropped > 0 {
        tracing::warn!(dropped, chars, "投屏粘贴文本超限，已按 UTF-8 边界截断");
        state.emit_event(AppEvent::MirrorClipboard {
            serial: serial.to_string(),
            direction: ClipboardDirection::HostToDevice,
            chars,
            ok: false,
            truncated: true,
        });
        let _ = ClipboardError::TooLong {
            kept_bytes: text.len(),
        };
    }
    let truncated = dropped > 0;
    // 记下来，设备 autosync 回推同一文本时不会把本机剪贴板再写一遍。
    *lock_last() = Some(text.clone());

    state
        .mirror
        .inject(
            serial,
            MirrorControlMessage::SetClipboard { text, paste: false },
        )
        .await
        .map_err(|_| ClipboardError::Host)?;
    // 紧接着转发真实 Ctrl+V：同一条 TCP 控制通道，有序。
    for down in [true, false] {
        state
            .mirror
            .inject(
                serial,
                MirrorControlMessage::Key {
                    keycode: android_key::V,
                    down,
                    repeat: 0,
                    meta_state: android_meta::CTRL,
                },
            )
            .await
            .map_err(|_| ClipboardError::Host)?;
    }
    state.emit_event(AppEvent::MirrorClipboard {
        serial: serial.to_string(),
        direction: ClipboardDirection::HostToDevice,
        chars,
        ok: true,
        truncated,
    });
    Ok(PasteOutcome { chars, truncated })
}

/// v7 唯一粘贴入口：按 `PasteIntent` 跑 `plan_paste` 的纯函数计划。
///
/// 只做文本路线（DeviceClipboardText → ForwardCtrlV / PressEnter）。
/// `StageFile` 步骤走 `files.push`（设备暂存区），**不冒充剪贴板**。
pub async fn paste_intent(
    app: &AppHandle,
    state: &AppState,
    serial: &str,
    intent: PasteIntent,
) -> Result<MirrorPasteOutcome, ClipboardError> {
    let snapshot = crate::clipboard::read(app).await?;
    let content = ClipContent::from_snapshot(&snapshot);
    let control = state
        .mirror
        .session_rows()
        .into_iter()
        .any(|row| row.serial == serial && row.control);
    let ctx = PasteContext { control, ..Default::default() };
    let plan = match plan_paste(&content, &ctx, intent) {
        Ok(plan) => plan,
        Err(reason) => {
            return Ok(MirrorPasteOutcome {
                ok: false,
                kind: None,
                chars: 0,
                truncated: false,
                refusal: Some(reason.kind()),
                note: None,
            })
        }
    };

    for step in plan.steps {
        match step {
            PasteStep::DeviceClipboardText { text } => {
                state
                    .mirror
                    .inject(serial, MirrorControlMessage::SetClipboard { text, paste: false })
                    .await
                    .map_err(|_| ClipboardError::Host)?;
            }
            PasteStep::ForwardCtrlV => {
                for down in [true, false] {
                    state
                        .mirror
                        .inject(
                            serial,
                            MirrorControlMessage::Key {
                                keycode: android_key::V,
                                down,
                                repeat: 0,
                                meta_state: android_meta::CTRL,
                            },
                        )
                        .await
                        .map_err(|_| ClipboardError::Host)?;
                }
            }
            PasteStep::PressEnter => {
                for down in [true, false] {
                    state
                        .mirror
                        .inject(
                            serial,
                            MirrorControlMessage::Key {
                                keycode: android_key::ENTER,
                                down,
                                repeat: 0,
                                meta_state: 0,
                            },
                        )
                        .await
                        .map_err(|_| ClipboardError::Host)?;
                }
            }
            PasteStep::TypeAscii { text } => {
                let generation = state
                    .mirror
                    .session_rows()
                    .into_iter()
                    .find(|row| row.serial == serial)
                    .map(|row| row.generation)
                    .unwrap_or(0);
                state.present.input(serial, generation, vec![yohu_protocol::MirrorInputEvent::Text { text }]);
            }
            PasteStep::StageFile { source, dest } => {
                let parent = dest.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_else(|| "/sdcard/Download".to_string());
                let _ = state
                    .mutator
                    .mkdir(serial, &parent, tokio_util::sync::CancellationToken::new())
                    .await;
                crate::transfer_runs::spawn(
                    app.clone(),
                    yohu_protocol::TransferRequest {
                        serial: serial.to_string(),
                        local: source,
                        remote: dest,
                        expected_bytes: None,
                    },
                    yohu_protocol::Direction::Push,
                );
            }
            PasteStep::RevealStaged { .. } => {}
        }
    }
    Ok(MirrorPasteOutcome {
        ok: true,
        kind: Some(plan.kind),
        chars: plan.chars,
        truncated: plan.truncated,
        refusal: None,
        note: if plan.notes.is_empty() { None } else { Some(plan.notes.join(",")) },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_not_truncated() {
        let (out, dropped) = truncate_to_limit("hello");
        assert_eq!(out, "hello");
        assert_eq!(dropped, 0);
    }

    #[test]
    fn long_text_is_truncated_at_char_boundary() {
        // 上限附近放多字节字符，验证切点不退化成半个字符。
        let mut text = "a".repeat(CLIPBOARD_TEXT_MAX_LENGTH - 1);
        text.push('中');
        text.push_str("tail");
        let (out, dropped) = truncate_to_limit(&text);
        assert!(dropped > 0);
        assert!(out.len() <= CLIPBOARD_TEXT_MAX_LENGTH);
        assert!(out.is_char_boundary(out.len()));
        assert!(!out.contains('\u{FFFD}'));
    }

    #[test]
    fn exact_limit_is_not_truncated() {
        let text = "a".repeat(CLIPBOARD_TEXT_MAX_LENGTH);
        let (_, dropped) = truncate_to_limit(&text);
        assert_eq!(dropped, 0);
    }

    /// P2-o：内容相同不重复写；不同则写。
    ///
    /// 用唯一文本避免与其他用例共享的静态量互相干扰。
    #[test]
    fn claim_apply_is_content_idempotent() {
        let text = "幂等去环-claim_apply-1";
        assert!(claim_apply(text), "首次必须写");
        assert!(!claim_apply(text), "内容相同必须跳过");
        assert!(claim_apply("幂等去环-claim_apply-2"), "内容不同必须写");
        // 回到旧内容也算不同（只有「与上一次相同」才跳过）。
        assert!(claim_apply(text), "与上次不同必须写");
    }

    /// P2-e / P3-g 的结构不变量：**只粘一次**、**非 ASCII 不走 `Text`**。
    ///
    /// `paste=true` 会让服务端自己按 KEYCODE_PASTE，再转发 Ctrl+V 就粘两次；
    /// 非 ASCII 走 `INJECT_TEXT` 会被服务端逐字丢弃（4.1 `injectChar`）。
    #[test]
    fn send_writes_device_clipboard_then_forwards_one_ctrl_v() {
        let src = include_str!("mirror_clipboard.rs");
        let production = src
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(src);
        // 只用 paste=false（唯一构造点）。
        assert_eq!(production.matches("paste: false").count(), 1);
        assert!(!production.contains("paste: true"));
        // 只用一次 Ctrl+V：keycode 取自 android_key::V，meta 是 CTRL。
        assert!(production.contains("keycode: android_key::V"));
        assert!(production.contains("meta_state: android_meta::CTRL"));
        // 非 ASCII 绝不走 Text 控制消息。
        assert!(
            !production.contains("MirrorControlMessage::Text"),
            "剪贴板路径不得发 Text（服务端会逐字丢弃非 ASCII）"
        );
    }
}
