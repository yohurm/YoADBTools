//! 设置立即生效：环容量、ADB 路径、`settings/changed`。commands 只反序列化并转发。

use std::path::PathBuf;

use crate::settings_store::SettingsStoreError;
use crate::state::AppState;
use yohu_protocol::{AppEvent, AppSettings, SettingKey};

/// 设置里的 adb 路径。空串是自动解析，交给 `ToolResolver`。
pub fn user_adb_path(adb_path: &str) -> Option<PathBuf> {
    if adb_path.is_empty() {
        None
    } else {
        Some(PathBuf::from(adb_path))
    }
}

pub async fn set(
    state: &AppState,
    key: SettingKey,
    value: &serde_json::Value,
) -> Result<AppSettings, SettingsStoreError> {
    let updated = state.services.settings.set(key, value)?;

    if key == SettingKey::BufferCapacity {
        // 唯一壳侧写点：容量策略在 `capture_runs::apply_buffer_capacity`。
        crate::capture_runs::apply_buffer_capacity(state, updated.buffer_capacity);
    }

    if key == SettingKey::MirrorOpenh264 {
        if !updated.mirror_openh264 {
            if let Some(token) = state.jobs.openh264_acquire.lock().await.take() {
                token.cancel();
            }
        }
        #[cfg(target_os = "linux")]
        state
            .services
            .present
            .set_openh264_enabled(updated.mirror_openh264);
    }

    // 投屏输入映射（ADR-v6-052）：右键 / 中键策略立即下发到呈现线程。
    if matches!(
        key,
        SettingKey::MirrorRightClick | SettingKey::MirrorMiddleClick
    ) {
        crate::mirror_present::apply_settings_mapping(&state.services.present, &updated);
    }

    if key == SettingKey::AdbPath {
        let path = user_adb_path(&updated.adb_path);
        state.services.app_log.info(if path.is_none() {
            "ADB 路径已重置为自动解析".to_string()
        } else {
            format!("ADB 路径已切换: {}", updated.adb_path)
        });
        state.services.client.set_user_path(path);
        crate::browse_runs::reset_transport(state).await;
    }

    let _ = state
        .shared
        .event_tx
        .send(AppEvent::SettingsChanged {
            key: key.as_str().to_string(),
            settings: updated.clone(),
        })
        .await;
    Ok(updated)
}
