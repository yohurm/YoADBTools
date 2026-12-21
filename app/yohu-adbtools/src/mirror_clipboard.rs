//! 设备 → 本机的单消费者。正文只交给系统剪贴板，事件只携带摘要。
use crate::clipboard::{self, ClipboardError};
use crate::state::AppState;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};
use yohu_mirror::DeviceTextReceiver;
use yohu_protocol::{AppEvent, ClipboardDirection};

#[derive(Default)]
struct Applied(Option<(String, u64, [u8; 32])>);

impl Applied {
    async fn write(
        &mut self,
        serial: &str,
        generation: u64,
        text: &str,
        write: impl std::future::Future<Output = Result<(), ClipboardError>>,
    ) -> Option<Result<(), ClipboardError>> {
        let key = (
            serial.to_owned(),
            generation,
            Sha256::digest(text.as_bytes()).into(),
        );
        if self.0.as_ref() == Some(&key) {
            return None;
        }
        let result = write.await;
        if result.is_ok() {
            self.0 = Some(key);
        }
        Some(result)
    }
}

/// 设备 → 本机：门控 + 去环 + 写系统剪贴板。
///
/// 返回 `Some(())` 表示尝试写入，`None` 表示被门控或去重挡掉。
async fn apply_device_text(
    app: &AppHandle,
    state: &AppState,
    applied: &mut Applied,
    serial: &str,
    generation: u64,
    text: String,
) -> Option<Result<(), ClipboardError>> {
    // 门控一：开关（本机侧，立即生效）。
    if !state.settings_snapshot().mirror_clipboard_sync {
        return None;
    }
    // 门控二：舞台激活。
    if !state.services.present.is_active() {
        return None;
    }
    // 门控三：serial 与当前舞台一致。
    if !state.services.present.is_stage_serial(serial) {
        return None;
    }
    if !state.services.mirror.can_control(serial, generation) {
        return None;
    }
    applied
        .write(serial, generation, &text, clipboard::write_text(app, &text))
        .await
}

/// 设备正文消费 task。**自有 task**，不占 `events.rs` 的串行分发器。
pub fn spawn_device_text_consumer(app: AppHandle, mut rx: DeviceTextReceiver) {
    tauri::async_runtime::spawn(async move {
        let mut applied = Applied::default();
        while let Some(item) = rx.recv().await {
            let chars = item.text.chars().count() as u32;
            let state = app.state::<AppState>();
            let outcome = apply_device_text(
                &app,
                &state,
                &mut applied,
                &item.serial,
                item.generation,
                item.text,
            )
            .await;
            let Some(result) = outcome else {
                // 被门控或去重挡掉：不发事件（后台设备推送不该打扰用户）。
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_completed_writes_in_the_same_session_are_deduplicated() {
        let mut applied = Applied::default();
        assert!(matches!(
            applied
                .write("a", 1, "甲", async { Err(ClipboardError::Busy) })
                .await,
            Some(Err(ClipboardError::Busy))
        ));
        assert!(matches!(
            applied.write("a", 1, "甲", async { Ok(()) }).await,
            Some(Ok(()))
        ));
        assert!(applied
            .write("a", 1, "甲", async { panic!() })
            .await
            .is_none());
        assert!(applied
            .write("a", 2, "甲", async { Ok(()) })
            .await
            .is_some());
        assert!(applied
            .write("b", 2, "甲", async { Ok(()) })
            .await
            .is_some());
    }
}
