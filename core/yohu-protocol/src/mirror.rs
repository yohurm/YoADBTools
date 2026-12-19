//! 投屏模块 wire 类型（官方 scrcpy-server 4.1 协议；客户端自写；呈现见 ADR-v6-024）。

use serde::{Deserialize, Serialize};

/// 可用区任一边低于此物理像素则不 Present。判定只走 `layout_is_presentable`。
/// UI `layoutIsPresentable` 与这一份对齐。
pub const MIRROR_MIN_LAYOUT_PX: u32 = 64;

/// 两边都达到最小可用区。可见性由调用方另判。
pub fn layout_is_presentable(width: u32, height: u32) -> bool {
    width >= MIRROR_MIN_LAYOUT_PX && height >= MIRROR_MIN_LAYOUT_PX
}

/// 一条投屏投影（ADR-v6-040）。壳把槽位和呈现闩合成这一行。
/// 没有会话的设备不出现。Stopping 不出现。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MirrorSessionSnapshot {
    pub serial: String,
    pub generation: u64,
    pub phase: MirrorSessionState,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub control: bool,
    pub has_frame: bool,
    pub painted_fps: u32,
    pub paused: bool,
    pub fullscreen: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// 壳报告的呈现绑定。缺省 Idle。`yohu-mirror` 不写这一项。
    #[serde(default)]
    pub present_bind: PresentBindState,
    /// 无原生表面时洞内标题。空串表示洞保持透明。
    #[serde(default)]
    pub hole_title: String,
    /// 洞内正文，与 `hole_title` 成对。
    #[serde(default)]
    pub hole_body: String,
    #[serde(default)]
    pub present_action: PresentHoleAction,
}

/// 启动结果（对标 [`crate::CaptureStart`]：adopt = 已有 Live 会话）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorStart {
    pub serial: String,
    pub generation: u64,
    pub adopted: bool,
}

/// 控制面状态（`send().await` 必达）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MirrorSessionState {
    Starting,
    Live,
    Stopped,
    Failed,
}

/// `mirror.start` 请求。编码参数由壳用 `yohu-domain::start_encode` 展开，UI 不传质量数字。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorStartRequest {
    pub serial: String,
    pub control: bool,
    pub connection: String,
    pub session_quality_touched: bool,
}

/// 控制注入（壳内 `mirror_present/input` 产出；UI 只发语义事件，见 [`MirrorInputEvent`]）。
///
/// 所有新字段**必填**（无 serde 缺省）：构造点只有壳 `input/` 与 core 单测，同一刀更新。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MirrorControlMessage {
    Touch {
        action: u8,
        x: u32,
        y: u32,
        width: u16,
        height: u16,
        /// 4.1 u16 定点：down/move = 0xFFFF，up = 0。
        pressure: u16,
        /// 按下时的按钮位掩码；抬起为 0。
        action_button: i32,
        /// 当前按住的按钮位掩码。
        buttons: i32,
    },
    Scroll {
        x: u32,
        y: u32,
        width: u16,
        height: u16,
        /// 单位＝格（正 = 向下/向右）。core 换成 i16 定点。
        h: f32,
        v: f32,
        buttons: i32,
    },
    Key {
        keycode: u32,
        down: bool,
        repeat: u32,
        meta_state: u32,
    },
    Text {
        text: String,
    },
    SetClipboard {
        text: String,
        /// 本设计恒 `false`（粘贴由转发的 `Ctrl+V` 完成，避免双贴）。
        paste: bool,
    },
    GetClipboard {
        /// 0 none / 1 copy / 2 cut。
        copy_key: u8,
    },
    DisplayPower {
        on: bool,
    },
    BackOrScreenOn,
    ExpandNotification,
    ExpandSettings,
    CollapsePanels,
    RotateDevice,
}

/// 指针阶段。`Cancel`（`pointercancel` / 窗口失焦）等价于抬全部。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorPointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// 鼠标按钮语义（不含 Android 位值；位值在 `yohu-mirror::control`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorPointerButton {
    Primary,
    Secondary,
    Middle,
    Fourth,
    Fifth,
}

/// 键盘修饰位（DOM 语义；`metaState` 数值在 `yohu-domain::mirror_key`）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorKeyMeta {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// 设备栏语义键（一次 down + up）。映射到 keycode 只在 `yohu-domain::mirror_key`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorDeviceKey {
    Back,
    Home,
    AppSwitch,
    VolumeUp,
    VolumeDown,
    Power,
    BrightnessUp,
    BrightnessDown,
}

/// 非按键的设备命令。`BACK_OR_SCREEN_ON` **不在**这里：它的唯一生产者是
/// `Pointer{Secondary}` 的默认映射，避免同一手势两条词汇。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorDeviceCommand {
    DisplayPower {
        on: bool,
    },
    ExpandNotification,
    ExpandSettings,
    CollapsePanels,
    RotateDevice,
    /// 注入 COPY 键（Android ≥ 7）。
    ClipboardCopy,
    /// 注入 CUT 键。
    ClipboardCut,
}

/// 语义输入事件。UI 产出，壳翻译成 [`MirrorControlMessage`]。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MirrorInputEvent {
    /// 主窗客户区物理像素（与 `mirror.layout` 同一套）。UI 不算 dest。
    Pointer {
        phase: MirrorPointerPhase,
        button: MirrorPointerButton,
        x: i32,
        y: i32,
        /// `Shift` 按住：右键/中键转发原始按钮（官方 `mouse.md` 语义）。
        shift: bool,
    },
    /// 滚轮：单位＝格；`v` 正 = 向下。
    Wheel { x: i32, y: i32, h: f32, v: f32 },
    /// 物理键。`code` 是 DOM `KeyboardEvent.code`。
    Key {
        code: String,
        down: bool,
        repeat: bool,
        meta: MirrorKeyMeta,
    },
    /// 已确定的可打印字符（IME 上屏 / ASCII）。core 按 300 字节切包。
    Text { text: String },
    /// 设备栏语义键：一次 down + up。
    DeviceKey { key: MirrorDeviceKey },
    /// 非按键设备命令。
    DeviceCommand { command: MirrorDeviceCommand },
}

/// `mirror.input` 请求：**一帧一包**，唯一输入入口。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MirrorInputBatch {
    pub serial: String,
    /// 发送时 UI 已知的会话世代。`0` 或与 `Stage.generation` 不符 → 整批丢弃。
    pub generation: u64,
    /// 顺序即注入顺序。上限 `INPUT_BATCH_MAX`。
    pub events: Vec<MirrorInputEvent>,
}

/// `mirror.input` 单包事件数上限。
pub const INPUT_BATCH_MAX: usize = 32;

/// 剪贴板内容种类（v7：一个内容可以有多种表示，`kinds` 是位集合语义，不做互斥）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipKind {
    Text,
    Html,
    Image,
    Files,
    Uri,
}

/// 剪贴板内容摘要（**无正文**）：给 UI 决定菜单可选项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipSummary {
    pub kinds: Vec<ClipKind>,
    pub total_bytes: u64,
    pub file_count: u32,
    pub truncated: bool,
}

/// 投屏粘贴意图（v7）：UI 只发意图，不发「先做 A 再做 B」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteIntent {
    Auto,
    Text,
    Files,
    Image,
    PasteAndSend,
    ClipboardOnly,
}

/// `mirror.paste` 请求（v7 唯一粘贴入口）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorPasteRequest {
    pub serial: String,
    pub generation: u64,
    pub intent: PasteIntent,
}

/// 粘贴被拒绝的枚举（可解释失败，不是「没反应」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteRefusalKind {
    Empty,
    ControlOff,
    NoRoute,
    TooLarge,
    NoFileStage,
    Unsupported,
}

/// `mirror.paste` 的结果（无正文）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorPasteOutcome {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ClipKind>,
    pub chars: u32,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<PasteRefusalKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 可执行的呈现洞动作。文案仍由壳提供，UI 不解析错误句。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentHoleAction {
    #[default]
    None,
    DownloadOpenh264,
}

/// 壳内呈现绑定。与会话 `Live` 并列，不进 `yohu-mirror`。
/// 没有原生表面时 `Failed` 才让 WebView 画舞台文案。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentBindState {
    #[default]
    Idle,
    Failed,
    Loading,
    Video,
    Paused,
}

/// 舞台内容模式（壳 chrome 仍用）。文案与色值在壳 chrome，不进 layout。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorStageMode {
    #[default]
    Empty,
    Loading,
    Paused,
    Video,
}

/// 可用区相对主窗客户区的物理像素矩形（`mirror.layout`）。
/// HWND 是 WS_CHILD；可见则独占该矩形的像素，不与 WebView XOR。
/// 占用（contain vs fill）与 chrome 绘制不在本 DTO。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MirrorLayout {
    pub serial: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    /// `window.devicePixelRatio`
    #[serde(default = "default_dpr")]
    pub dpr: f32,
    pub fullscreen: bool,
    pub paused: bool,
    pub control: bool,
    pub has_device: bool,
    pub failed: bool,
    #[serde(default)]
    pub error: String,
    /// HWND chrome / letterbox 跟工作台 `data-theme`，不是设备夜览。
    pub dark: bool,
}

fn default_dpr() -> f32 {
    1.0
}

/// 壳内截图落盘。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorScreenshotRequest {
    pub serial: String,
    pub path: String,
}

impl Default for MirrorStartRequest {
    fn default() -> Self {
        Self {
            serial: String::new(),
            control: false,
            connection: "usb".into(),
            session_quality_touched: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_message_internally_tagged() {
        let msg = MirrorControlMessage::DisplayPower { on: true };
        let v = serde_json::to_value(&msg).expect("json");
        assert_eq!(v["kind"], "display_power");
        assert_eq!(v["on"], true);
    }

    #[test]
    fn session_state_lowercase() {
        assert_eq!(
            serde_json::to_value(MirrorSessionState::Live).unwrap(),
            serde_json::json!("live")
        );
    }

    /// §15：`MirrorInputEvent` 内部 tag 为 snake_case kind，六种事件全覆盖。
    #[test]
    fn input_event_internally_tagged_snake_case() {
        let events = vec![
            (
                MirrorInputEvent::Pointer {
                    phase: MirrorPointerPhase::Down,
                    button: MirrorPointerButton::Primary,
                    x: 1,
                    y: 2,
                    shift: false,
                },
                "pointer",
            ),
            (
                MirrorInputEvent::Wheel {
                    x: 1,
                    y: 2,
                    h: 0.0,
                    v: 1.5,
                },
                "wheel",
            ),
            (
                MirrorInputEvent::Key {
                    code: "KeyA".into(),
                    down: true,
                    repeat: false,
                    meta: MirrorKeyMeta::default(),
                },
                "key",
            ),
            (MirrorInputEvent::Text { text: "中".into() }, "text"),
            (
                MirrorInputEvent::DeviceKey {
                    key: MirrorDeviceKey::Home,
                },
                "device_key",
            ),
            (
                MirrorInputEvent::DeviceCommand {
                    command: MirrorDeviceCommand::ClipboardCopy,
                },
                "device_command",
            ),
        ];
        for (event, kind) in events {
            let v = serde_json::to_value(&event).expect("json");
            assert_eq!(v["kind"], kind, "{event:?}");
        }
    }

    /// §15：`wheel` 的 h/v 是 f32，序列化为 JSON 数字。
    #[test]
    fn wheel_axes_are_numbers() {
        let v = serde_json::to_value(MirrorInputEvent::Wheel {
            x: 0,
            y: 0,
            h: -0.5,
            v: 2.0,
        })
        .expect("json");
        assert!(v["h"].is_number());
        assert!(v["v"].is_number());
        assert_eq!(v["h"], serde_json::json!(-0.5));
    }

    /// §15：`Pointer` 的 `phase` / `button` 是 snake_case。
    #[test]
    fn pointer_phase_and_button_are_snake_case() {
        let v = serde_json::to_value(MirrorInputEvent::Pointer {
            phase: MirrorPointerPhase::Cancel,
            button: MirrorPointerButton::Fifth,
            x: 0,
            y: 0,
            shift: true,
        })
        .expect("json");
        assert_eq!(v["phase"], "cancel");
        assert_eq!(v["button"], "fifth");
        assert_eq!(v["shift"], true);
    }

    /// §15：`MirrorInputBatch` 带 `generation`，且 `events` 顺序即注入顺序。
    #[test]
    fn input_batch_carries_generation_and_order() {
        let batch = MirrorInputBatch {
            serial: "S1".into(),
            generation: 7,
            events: vec![
                MirrorInputEvent::DeviceKey {
                    key: MirrorDeviceKey::Back,
                },
                MirrorInputEvent::Text { text: "a".into() },
            ],
        };
        let v = serde_json::to_value(&batch).expect("json");
        assert_eq!(v["serial"], "S1");
        assert_eq!(v["generation"], 7);
        let events = v["events"].as_array().expect("array");
        assert_eq!(events[0]["kind"], "device_key");
        assert_eq!(events[1]["kind"], "text");
    }

    /// §15：`Touch` / `Key` 的必填字段没有 `#[serde(default)]`——
    /// 缺字段必须反序列化失败，防止「默认 0 静默生效」。
    #[test]
    fn touch_and_key_require_all_fields() {
        assert!(
            serde_json::from_value::<MirrorControlMessage>(serde_json::json!({
                "kind": "touch",
                "action": 0,
                "x": 1,
                "y": 2,
                "width": 3,
                "height": 4,
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<MirrorControlMessage>(serde_json::json!({
                "kind": "key",
                "keycode": 3,
                "down": true,
            }))
            .is_err()
        );
    }

    /// §15：`SetClipboard` 字段名与语义（字节序在 `control::encode` 里断言）。
    #[test]
    fn set_clipboard_serde() {
        let v = serde_json::to_value(MirrorControlMessage::SetClipboard {
            text: "hi".into(),
            paste: false,
        })
        .expect("json");
        assert_eq!(v["kind"], "set_clipboard");
        assert_eq!(v["text"], "hi");
        assert_eq!(v["paste"], false);
    }

    #[test]
    fn start_request_is_slim() {
        let req = MirrorStartRequest {
            serial: "S1".into(),
            control: true,
            connection: "tcp:192.168.1.8:5555".into(),
            session_quality_touched: false,
        };
        assert_eq!(
            serde_json::to_value(&req).unwrap(),
            serde_json::json!({
                "serial": "S1",
                "control": true,
                "connection": "tcp:192.168.1.8:5555",
                "session_quality_touched": false
            })
        );
    }

    #[test]
    fn layout_serde_roundtrip() {
        let layout = MirrorLayout {
            serial: "S1".into(),
            x: 10,
            y: 20,
            width: 300,
            height: 600,
            visible: true,
            dpr: 1.5,
            fullscreen: false,
            paused: true,
            control: true,
            has_device: true,
            failed: false,
            error: String::new(),
            dark: true,
        };
        let v = serde_json::to_value(&layout).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "serial": "S1",
                "x": 10,
                "y": 20,
                "width": 300,
                "height": 600,
                "visible": true,
                "dpr": 1.5,
                "fullscreen": false,
                "paused": true,
                "control": true,
                "has_device": true,
                "failed": false,
                "error": "",
                "dark": true
            })
        );
        assert_eq!(MIRROR_MIN_LAYOUT_PX, 64);
        let back: MirrorLayout = serde_json::from_value(v).expect("layout");
        assert_eq!(back, layout);
    }

    #[test]
    fn layout_defaults_dpr_to_one() {
        let v = serde_json::json!({
            "serial": "S1",
            "x": 0,
            "y": 0,
            "width": 64,
            "height": 64,
            "visible": true,
            "fullscreen": false,
            "paused": false,
            "control": false,
            "has_device": false,
            "failed": false,
            "dark": false
        });
        let layout: MirrorLayout = serde_json::from_value(v).expect("layout");
        assert_eq!(layout.dpr, 1.0);
        assert!(layout.error.is_empty());
    }

    #[test]
    fn pointer_phase_is_snake_case() {
        // `mirror.pointer` 已按 ADR-v6-052 删除；阶段枚举只在 `mirror.input` 内用。
        for (phase, wire) in [
            (MirrorPointerPhase::Down, "down"),
            (MirrorPointerPhase::Move, "move"),
            (MirrorPointerPhase::Up, "up"),
            (MirrorPointerPhase::Cancel, "cancel"),
        ] {
            assert_eq!(
                serde_json::to_value(phase).unwrap(),
                serde_json::json!(wire)
            );
        }
    }

    #[test]
    fn pointer_button_is_snake_case() {
        for (button, wire) in [
            (MirrorPointerButton::Primary, "primary"),
            (MirrorPointerButton::Secondary, "secondary"),
            (MirrorPointerButton::Middle, "middle"),
            (MirrorPointerButton::Fourth, "fourth"),
            (MirrorPointerButton::Fifth, "fifth"),
        ] {
            assert_eq!(
                serde_json::to_value(button).unwrap(),
                serde_json::json!(wire)
            );
        }
    }

    #[test]
    fn layout_edge_is_one_gate() {
        assert!(!layout_is_presentable(63, 64));
        assert!(!layout_is_presentable(64, 63));
        assert!(layout_is_presentable(64, 64));
        let files = [
            include_str!("../../../app/yohu-adbtools/src/mirror_present/stage.rs"),
            include_str!("../../../app/yohu-adbtools/src/mirror_present/mod.rs"),
            include_str!("../../../app/yohu-adbtools/src/mirror_present/windows/host.rs"),
            include_str!("../../../app/yohu-adbtools/src/mirror_present/windows/surface.rs"),
            include_str!("../../../app/yohu-adbtools/src/mirror_present/windows/follow.rs"),
        ];
        for file in files {
            assert!(!file.contains(">= MIRROR_MIN_LAYOUT_PX"));
            assert!(!file.contains("< MIRROR_MIN_LAYOUT_PX"));
        }
    }
}
