//! 按钮 → 语义映射（策略在此，不在状态机里）。
//!
//! 官方 `doc/mouse.md` 的 SDK 模式默认绑定：
//! 右键 = `BACK_OR_SCREEN_ON`、中键 = HOME、第 4 键 = APP_SWITCH、第 5 键 = 展开通知面板。
//! `Shift` + 按钮转发原始触摸。本产品的两项设置（`mirror_right_click` /
//! `mirror_middle_click`）可把右键/中键改成 `forward` 或 `none`。

use yohu_protocol::{MirrorControlMessage, MirrorDeviceCommand, MirrorPointerButton};

/// 右键策略。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RightClick {
    #[default]
    Back,
    Forward,
    None,
}

/// 中键策略。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum MiddleClick {
    #[default]
    Home,
    Forward,
    None,
}

/// 设置到呈现线程的不可变快照（`settings_apply` 写，呈现线程读）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct InputMapping {
    pub right: RightClick,
    pub middle: MiddleClick,
}

/// 编码成 `Arc<AtomicU8>` 用的位模式（2 bit + 2 bit）。
impl InputMapping {
    pub(crate) fn to_bits(self) -> u8 {
        let right = match self.right {
            RightClick::Back => 0,
            RightClick::Forward => 1,
            RightClick::None => 2,
        };
        let middle = match self.middle {
            MiddleClick::Home => 0,
            MiddleClick::Forward => 1,
            MiddleClick::None => 2,
        };
        right | (middle << 2)
    }

    pub(crate) fn from_bits(bits: u8) -> Self {
        let right = match bits & 0b11 {
            1 => RightClick::Forward,
            2 => RightClick::None,
            _ => RightClick::Back,
        };
        let middle = match (bits >> 2) & 0b11 {
            1 => MiddleClick::Forward,
            2 => MiddleClick::None,
            _ => MiddleClick::Home,
        };
        Self { right, middle }
    }
}

/// 按钮在当前策略下的语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonAction {
    /// `BACK_OR_SCREEN_ON`：灭屏则点亮，否则返回。
    BackOrScreenOn,
    Home,
    AppSwitch,
    ExpandNotification,
    /// 把原始按钮作为触摸转发（`Shift` 或设置 `forward`）。
    ForwardAsTouch,
    Ignore,
}

/// 按钮 → 语义。`None` 表示「按普通触摸处理」（左键与未配置的按钮）。
///
/// 注意：`Shift` 转发在 UI 侧已经决定（UI 发 `Pointer{Secondary}` 并置 shift 语义），
/// 壳这一层不重复判 `Shift`——`shift` 参数只用于把 `forward` 策略统一到一条路径。
pub(crate) fn button_action(
    button: MirrorPointerButton,
    mapping: InputMapping,
) -> Option<ButtonAction> {
    match button {
        // 左键永远是 finger：保住 Android 自己的 tap / long-press / 双击。
        MirrorPointerButton::Primary => None,
        MirrorPointerButton::Secondary => Some(match mapping.right {
            RightClick::Back => ButtonAction::BackOrScreenOn,
            RightClick::Forward => ButtonAction::ForwardAsTouch,
            RightClick::None => ButtonAction::Ignore,
        }),
        MirrorPointerButton::Middle => Some(match mapping.middle {
            MiddleClick::Home => ButtonAction::Home,
            MiddleClick::Forward => ButtonAction::ForwardAsTouch,
            MiddleClick::None => ButtonAction::Ignore,
        }),
        MirrorPointerButton::Fourth => Some(ButtonAction::AppSwitch),
        MirrorPointerButton::Fifth => Some(ButtonAction::ExpandNotification),
    }
}

/// 第 5 键双击窗口（毫秒）。上游 `input_manager.c` 用 `DOUBLE_CLICK_TIMEOUT`。
pub(crate) const DOUBLE_CLICK_MS: u128 = 300;

/// 第 5 键点击计数器：窗口内第二次点击 → 展开设置面板。
///
/// 与上游一致：**不预判**，第一次点击照常发 `ExpandNotification`，
/// 第二次（窗口内）发 `ExpandSettings`。
#[derive(Debug, Default)]
pub(crate) struct FifthClick {
    last_ms: Option<u128>,
}

impl FifthClick {
    /// 记录一次第 5 键点击（`now_ms` 由调用方提供，便于单测）。
    /// 返回 `true` 表示这是双击（本次应发 `ExpandSettings`）。
    pub(crate) fn click(&mut self, now_ms: u128) -> bool {
        let double = matches!(
            self.last_ms,
            Some(prev) if now_ms.saturating_sub(prev) <= DOUBLE_CLICK_MS
        );
        // 双击后清空，三连击重新从单击算起。
        self.last_ms = if double { None } else { Some(now_ms) };
        double
    }
}

/// 设备命令 → 线路消息。
pub(crate) fn device_command(command: MirrorDeviceCommand) -> MirrorControlMessage {
    match command {
        MirrorDeviceCommand::DisplayPower { on } => MirrorControlMessage::DisplayPower { on },
        MirrorDeviceCommand::ExpandNotification => MirrorControlMessage::ExpandNotification,
        MirrorDeviceCommand::ExpandSettings => MirrorControlMessage::ExpandSettings,
        MirrorDeviceCommand::CollapsePanels => MirrorControlMessage::CollapsePanels,
        MirrorDeviceCommand::RotateDevice => MirrorControlMessage::RotateDevice,
        MirrorDeviceCommand::ClipboardCopy => MirrorControlMessage::GetClipboard {
            copy_key: yohu_protocol::scrcpy::COPY_KEY_COPY,
        },
        MirrorDeviceCommand::ClipboardCut => MirrorControlMessage::GetClipboard {
            copy_key: yohu_protocol::scrcpy::COPY_KEY_CUT,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping(right: RightClick, middle: MiddleClick) -> InputMapping {
        InputMapping { right, middle }
    }

    #[test]
    fn primary_is_always_a_touch() {
        assert_eq!(
            button_action(
                MirrorPointerButton::Primary,
                mapping(RightClick::Back, MiddleClick::Home)
            ),
            None
        );
    }

    #[test]
    fn default_right_is_back_or_screen_on() {
        assert_eq!(
            button_action(
                MirrorPointerButton::Secondary,
                mapping(RightClick::Back, MiddleClick::Home)
            ),
            Some(ButtonAction::BackOrScreenOn)
        );
    }

    #[test]
    fn right_forward_and_none() {
        assert_eq!(
            button_action(
                MirrorPointerButton::Secondary,
                mapping(RightClick::Forward, MiddleClick::Home)
            ),
            Some(ButtonAction::ForwardAsTouch)
        );
        assert_eq!(
            button_action(
                MirrorPointerButton::Secondary,
                mapping(RightClick::None, MiddleClick::Home)
            ),
            Some(ButtonAction::Ignore)
        );
    }

    #[test]
    fn middle_home_forward_none() {
        assert_eq!(
            button_action(
                MirrorPointerButton::Middle,
                mapping(RightClick::Back, MiddleClick::Home)
            ),
            Some(ButtonAction::Home)
        );
        assert_eq!(
            button_action(
                MirrorPointerButton::Middle,
                mapping(RightClick::Back, MiddleClick::Forward)
            ),
            Some(ButtonAction::ForwardAsTouch)
        );
        assert_eq!(
            button_action(
                MirrorPointerButton::Middle,
                mapping(RightClick::Back, MiddleClick::None)
            ),
            Some(ButtonAction::Ignore)
        );
    }

    #[test]
    fn fourth_and_fifth_are_fixed() {
        let m = mapping(RightClick::Back, MiddleClick::Home);
        assert_eq!(
            button_action(MirrorPointerButton::Fourth, m),
            Some(ButtonAction::AppSwitch)
        );
        assert_eq!(
            button_action(MirrorPointerButton::Fifth, m),
            Some(ButtonAction::ExpandNotification)
        );
    }

    #[test]
    fn bits_roundtrip_all_combinations() {
        for right in [RightClick::Back, RightClick::Forward, RightClick::None] {
            for middle in [MiddleClick::Home, MiddleClick::Forward, MiddleClick::None] {
                let m = mapping(right, middle);
                assert_eq!(InputMapping::from_bits(m.to_bits()), m);
            }
        }
    }

    #[test]
    fn default_mapping_is_back_and_home() {
        let m = InputMapping::default();
        assert_eq!(m.right, RightClick::Back);
        assert_eq!(m.middle, MiddleClick::Home);
    }

    #[test]
    fn clipboard_commands_use_copy_key() {
        match device_command(MirrorDeviceCommand::ClipboardCopy) {
            MirrorControlMessage::GetClipboard { copy_key } => {
                assert_eq!(copy_key, yohu_protocol::scrcpy::COPY_KEY_COPY);
            }
            other => panic!("unexpected {other:?}"),
        }
        match device_command(MirrorDeviceCommand::ClipboardCut) {
            MirrorControlMessage::GetClipboard { copy_key } => {
                assert_eq!(copy_key, yohu_protocol::scrcpy::COPY_KEY_CUT);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn fifth_click_double_within_window_is_settings() {
        let mut c = FifthClick::default();
        assert!(!c.click(1_000));
        assert!(c.click(1_200));
    }

    #[test]
    fn fifth_click_outside_window_is_two_singles() {
        let mut c = FifthClick::default();
        assert!(!c.click(1_000));
        assert!(!c.click(1_000 + DOUBLE_CLICK_MS + 1));
    }

    #[test]
    fn fifth_click_triple_starts_over() {
        let mut c = FifthClick::default();
        assert!(!c.click(1_000));
        assert!(c.click(1_100));
        // 双击后清空：第三次回到单击。
        assert!(!c.click(1_200));
        assert!(c.click(1_300));
    }
}
