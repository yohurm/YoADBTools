//! 事件模型（core → UI）与事件名常量。
//!
//! 事件经 Tauri `emit` 推送；负载为 [`AppEvent`]（serde 内部 tag `kind`，camelCase）。
//! 事件名常量见 [`event_names`]，前端 `@yohu/api` 按同样常量 `listen`。

use serde::{Deserialize, Serialize};

use crate::{
    AppSettings, CaptureState, DeviceInfo, DeviceStatus, LogAppended, MirrorSessionState,
    PreviewProgress, ProcessIndexSnapshot, TransferProgress, UpdateProgress,
};

/// 文本剪贴板同步方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardDirection {
    /// 设备 → 本机（服务端 autosync 主动推）。
    DeviceToHost,
    /// 本机 → 设备（`mirror.clipboard.send` 或 `mirror.paste`）。
    HostToDevice,
}

/// 后台任务登记信息（状态栏）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskInfo {
    pub id: u32,
    pub name: String,
    #[serde(rename = "active")]
    pub active: bool,
    /// 悬停明细（如「3 台设备 · 5 条命令」；状态栏 title 提示）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// 组/块运行号（`group_runs` 抄写；传输/采集/更新为 None）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<u32>,
}

/// 命令组进度（每命令完成一条）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupProgress {
    pub run_id: u32,
    pub serial: String,
    /// 命令名（展示用）。空串表示没有名字。
    pub name: String,
    /// 已填充的具体命令行（不含 adb）
    pub template: String,
    pub ok: bool,
    /// 原始输出（stdout + stderr；执行失败则为错误文案）。空串表示没有正文。
    pub message: String,
    /// 单命令用时（毫秒）
    pub duration_ms: u64,
}

/// 统一事件负载。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AppEvent {
    DevicesChanged {
        devices: Vec<DeviceInfo>,
    },
    DeviceOffline {
        serial: String,
    },
    DeviceStatus {
        status: DeviceStatus,
    },
    LogAppended(LogAppended),
    ProcessIndex(ProcessIndexSnapshot),
    CaptureState {
        serial: String,
        generation: u64,
        state: CaptureState,
    },
    TransferProgress(TransferProgress),
    GroupProgress(GroupProgress),
    TaskSummary {
        tasks: Vec<TaskInfo>,
    },
    SettingsChanged {
        key: String,
        /// 变更后的全量快照（模块投影用；读注入 / `system.info`，无单键 get）。
        settings: AppSettings,
    },
    MirrorState {
        serial: String,
        generation: u64,
        state: MirrorSessionState,
        width: u32,
        height: u32,
        codec: String,
        control: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        /// 无原生表面且会话失败时，洞内标题。`yohu-mirror` 恒为 None，壳在转发前填。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hole_title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hole_body: Option<String>,
    },
    /// 壳报告呈现绑定。不进 `yohu-mirror` 的会话机。
    MirrorPresent {
        serial: String,
        bind: crate::PresentBindState,
        hole_title: String,
        hole_body: String,
        #[serde(default)]
        present_action: crate::PresentHoleAction,
    },
    MirrorPainted {
        serial: String,
        generation: u64,
        painted_fps: u32,
    },
    /// 文本剪贴板同步结果。**只带元数据**：正文不经事件（`events::spawn_dispatcher`
    /// 对所有 `AppEvent` 无条件 emit），走 `MirrorService` 的独立通道。
    MirrorClipboard {
        serial: String,
        direction: crate::ClipboardDirection,
        /// 本次涉及的字符数。
        chars: u32,
        ok: bool,
        /// 是否发生截断（本机 → 设备超 `CLIPBOARD_TEXT_MAX_LENGTH`）。
        truncated: bool,
    },
    UpdateProgress(UpdateProgress),
    PreviewProgress(PreviewProgress),
}

/// 事件名常量（emit / listen 共用，禁止散落字符串字面量）。
///
/// Tauri 2.9+ 事件名只允许字母数字和 `-` `/` `:` `_`，**禁止点号**。
pub mod event_names {
    pub const DEVICES_CHANGED: &str = "devices/changed";
    pub const DEVICE_OFFLINE: &str = "device/offline";
    pub const DEVICE_STATUS: &str = "device/status";
    pub const LOG_APPENDED: &str = "log/appended";
    pub const PROCESS_INDEX: &str = "log/processIndex";
    pub const CAPTURE_STATE: &str = "log/captureState";
    pub const TRANSFER_PROGRESS: &str = "transfer/progress";
    pub const GROUP_PROGRESS: &str = "group/progress";
    pub const TASK_SUMMARY: &str = "task/summary";
    pub const SETTINGS_CHANGED: &str = "settings/changed";
    pub const MIRROR_STATE: &str = "mirror/state";
    pub const MIRROR_PRESENT: &str = "mirror/present";
    pub const MIRROR_PAINTED: &str = "mirror/painted";
    pub const MIRROR_CLIPBOARD: &str = "mirror/clipboard";
    pub const UPDATE_PROGRESS: &str = "update/progress";
    pub const PREVIEW_PROGRESS: &str = "preview/progress";
}

impl AppEvent {
    /// 事件负载对应的 Tauri 事件名。
    pub fn name(&self) -> &'static str {
        use event_names::*;
        match self {
            AppEvent::DevicesChanged { .. } => DEVICES_CHANGED,
            AppEvent::DeviceOffline { .. } => DEVICE_OFFLINE,
            AppEvent::DeviceStatus { .. } => DEVICE_STATUS,
            AppEvent::LogAppended(_) => LOG_APPENDED,
            AppEvent::ProcessIndex(_) => PROCESS_INDEX,
            AppEvent::CaptureState { .. } => CAPTURE_STATE,
            AppEvent::TransferProgress(_) => TRANSFER_PROGRESS,
            AppEvent::GroupProgress(_) => GROUP_PROGRESS,
            AppEvent::TaskSummary { .. } => TASK_SUMMARY,
            AppEvent::SettingsChanged { .. } => SETTINGS_CHANGED,
            AppEvent::MirrorState { .. } => MIRROR_STATE,
            AppEvent::MirrorPresent { .. } => MIRROR_PRESENT,
            AppEvent::MirrorPainted { .. } => MIRROR_PAINTED,
            AppEvent::MirrorClipboard { .. } => MIRROR_CLIPBOARD,
            AppEvent::UpdateProgress(_) => UPDATE_PROGRESS,
            AppEvent::PreviewProgress(_) => PREVIEW_PROGRESS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppSettings, CaptureState};

    /// §15：`mirror/clipboard` 载荷**不含**正文，只有 `serial/direction/chars/ok/truncated`。
    /// 正文永远不进 JS——这条断言是编译期与运行期的双保险。
    #[test]
    fn mirror_clipboard_event_has_no_body() {
        let event = AppEvent::MirrorClipboard {
            serial: "S1".into(),
            direction: crate::ClipboardDirection::DeviceToHost,
            chars: 12,
            ok: true,
            truncated: false,
        };
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "mirrorClipboard");
        assert_eq!(v["serial"], "S1");
        assert_eq!(v["direction"], "device_to_host");
        assert_eq!(v["chars"], 12);
        assert_eq!(v["ok"], true);
        assert_eq!(v["truncated"], false);
        // 载荷字段集合必须精确等于这五个——多一个 `text` 就失败。
        let obj = v.as_object().expect("object");
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["chars", "direction", "kind", "ok", "serial", "truncated"]
        );
        assert_eq!(event.name(), event_names::MIRROR_CLIPBOARD);
        assert_eq!(event.name(), "mirror/clipboard");
    }

    #[test]
    fn group_progress_keeps_empty_message() {
        let event = AppEvent::GroupProgress(GroupProgress {
            run_id: 1,
            serial: "A1".into(),
            name: String::new(),
            template: "echo hi".into(),
            ok: true,
            message: String::new(),
            duration_ms: 0,
        });
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "groupProgress");
        assert_eq!(v["message"], "");
        assert_eq!(v["name"], "");
    }

    #[test]
    fn device_status_event_nests_snapshot() {
        let event = AppEvent::DeviceStatus {
            status: crate::DeviceStatus {
                serial: "s1".into(),
                generation: 3,
                night: Some(true),
                battery_pct: Some(80),
                charging: None,
                sdk: None,
                release: None,
                screen_on: None,
                brand: None,
            },
        };
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "deviceStatus");
        assert_eq!(v["status"]["serial"], "s1");
        assert_eq!(v["status"]["generation"], 3);
        assert_eq!(v["status"]["night"], true);
        assert_eq!(v["status"]["battery_pct"], 80);
        assert_eq!(event.name(), event_names::DEVICE_STATUS);
    }

    #[test]
    fn capture_state_event_includes_generation() {
        let event = AppEvent::CaptureState {
            serial: "s1".into(),
            generation: 3,
            state: CaptureState::Running,
        };
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "captureState");
        assert_eq!(v["serial"], "s1");
        assert_eq!(v["generation"], 3);
        assert_eq!(v["state"], "running");
    }

    #[test]
    fn settings_changed_event_carries_snapshot() {
        let event = AppEvent::SettingsChanged {
            key: "buffer_capacity".into(),
            settings: AppSettings::default(),
        };
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "settingsChanged");
        assert_eq!(v["key"], "buffer_capacity");
        assert_eq!(v["settings"]["buffer_capacity"], 100_000);
    }

    #[test]
    fn mirror_state_event_lowercase_and_generation() {
        let event = AppEvent::MirrorState {
            serial: "s1".into(),
            generation: 2,
            state: crate::MirrorSessionState::Live,
            width: 1080,
            height: 1920,
            codec: "h264".into(),
            control: false,
            error: None,
            hole_title: None,
            hole_body: None,
        };
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "mirrorState");
        assert_eq!(v["serial"], "s1");
        assert_eq!(v["generation"], 2);
        assert_eq!(v["state"], "live");
        assert_eq!(v["codec"], "h264");
        assert_eq!(event.name(), event_names::MIRROR_STATE);
    }

    #[test]
    fn mirror_painted_event_name_and_kind() {
        let event = AppEvent::MirrorPainted {
            serial: "s1".into(),
            generation: 4,
            painted_fps: 60,
        };
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "mirrorPainted");
        assert_eq!(v["serial"], "s1");
        assert_eq!(v["generation"], 4);
        assert_eq!(v["painted_fps"], 60);
        assert_eq!(event.name(), event_names::MIRROR_PAINTED);
    }

    #[test]
    fn update_progress_event_flattens_fields() {
        let event = AppEvent::UpdateProgress(crate::UpdateProgress {
            version: "0.1.2".into(),
            stage: crate::UpdateStage::Downloading,
            received_bytes: 10,
            total_bytes: 20,
            installer_path: None,
            error: None,
        });
        let v = serde_json::to_value(&event).expect("serialize");
        assert_eq!(v["kind"], "updateProgress");
        assert_eq!(v["version"], "0.1.2");
        assert_eq!(v["stage"], "downloading");
        assert_eq!(v["received_bytes"], 10);
        assert_eq!(event.name(), event_names::UPDATE_PROGRESS);
    }

    #[test]
    fn preview_progress_event_keeps_outer_and_inner_tags_distinct() {
        let event = AppEvent::PreviewProgress(crate::PreviewProgress {
            id: 8,
            serial: "s1".into(),
            generation: 3,
            state: crate::PreviewState::Running,
            preview_kind: Some(crate::PreviewKind::Image),
            bytes: 5,
            total: Some(10),
            fault: None,
        });
        let value = serde_json::to_value(&event).expect("serialize");
        assert_eq!(value["kind"], "previewProgress");
        assert_eq!(value["preview_kind"], "image");
        assert_eq!(event.name(), event_names::PREVIEW_PROGRESS);
    }

    #[test]
    fn task_info_omits_none_run_id() {
        let task = TaskInfo {
            id: 1,
            name: "上传".into(),
            active: true,
            detail: None,
            run_id: None,
        };
        let v = serde_json::to_value(&task).expect("serialize");
        assert!(v.get("run_id").is_none());
        let linked = TaskInfo {
            run_id: Some(7),
            ..task
        };
        assert_eq!(
            serde_json::to_value(&linked).expect("serialize")["run_id"],
            7
        );
    }

    #[test]
    fn event_names_are_tauri_safe() {
        for name in [
            event_names::DEVICES_CHANGED,
            event_names::DEVICE_OFFLINE,
            event_names::DEVICE_STATUS,
            event_names::LOG_APPENDED,
            event_names::PROCESS_INDEX,
            event_names::CAPTURE_STATE,
            event_names::TRANSFER_PROGRESS,
            event_names::GROUP_PROGRESS,
            event_names::TASK_SUMMARY,
            event_names::SETTINGS_CHANGED,
            event_names::MIRROR_STATE,
            event_names::MIRROR_PRESENT,
            event_names::MIRROR_PAINTED,
            event_names::MIRROR_CLIPBOARD,
            event_names::UPDATE_PROGRESS,
            event_names::PREVIEW_PROGRESS,
        ] {
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | ':' | '_')),
                "Tauri 2.9 禁止点号事件名: {name}"
            );
        }
    }

    /// 事件名常量与共享 fixture 双端锁：16 项逐一相等，无缺失/多余。
    #[test]
    fn event_names_match_fixture() {
        let raw = include_str!("../../../testdata/event_names.json");
        let fixture: std::collections::BTreeMap<String, String> =
            serde_json::from_str(raw).expect("fixture json");
        let expected: [(&str, &str); 16] = [
            ("devicesChanged", event_names::DEVICES_CHANGED),
            ("deviceOffline", event_names::DEVICE_OFFLINE),
            ("deviceStatus", event_names::DEVICE_STATUS),
            ("logAppended", event_names::LOG_APPENDED),
            ("processIndex", event_names::PROCESS_INDEX),
            ("captureState", event_names::CAPTURE_STATE),
            ("transferProgress", event_names::TRANSFER_PROGRESS),
            ("groupProgress", event_names::GROUP_PROGRESS),
            ("taskSummary", event_names::TASK_SUMMARY),
            ("settingsChanged", event_names::SETTINGS_CHANGED),
            ("mirrorState", event_names::MIRROR_STATE),
            ("mirrorPresent", event_names::MIRROR_PRESENT),
            ("mirrorPainted", event_names::MIRROR_PAINTED),
            ("mirrorClipboard", event_names::MIRROR_CLIPBOARD),
            ("updateProgress", event_names::UPDATE_PROGRESS),
            ("previewProgress", event_names::PREVIEW_PROGRESS),
        ];
        assert_eq!(
            fixture.len(),
            expected.len(),
            "fixture 项数与常量表不一致（不得缺失或多余）"
        );
        for (kind, value) in expected {
            assert_eq!(
                fixture.get(kind).map(String::as_str),
                Some(value),
                "事件常量 {kind} 与 fixture 不一致"
            );
        }
    }
}
