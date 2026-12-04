//! DOM 键盘词汇 → Android keycode 常量（纯函数；无 IO）。
//!
//! **数值只有一份**：`yohu_protocol::android_key` / `android_meta`。本模块不定义任何
//! keycode 数字，只做转换；`testdata/mirror_keys.json` 存常量名，不存数字。

use yohu_protocol::{android_key as k, android_meta as m, MirrorDeviceKey, MirrorKeyMeta};

/// DOM `KeyboardEvent.code` → Android keycode。
///
/// 返回 `None` 表示该 `code` 没有对应 keycode（调用方据此走 `Text` 或剪贴板粘贴）。
pub fn keycode_of(code: &str) -> Option<u32> {
    Some(match code {
        // 字母
        "KeyA" => k::A,
        "KeyB" => k::B,
        "KeyC" => k::C,
        "KeyD" => k::D,
        "KeyE" => k::E,
        "KeyF" => k::F,
        "KeyG" => k::G,
        "KeyH" => k::H,
        "KeyI" => k::I,
        "KeyJ" => k::J,
        "KeyK" => k::K,
        "KeyL" => k::L,
        "KeyM" => k::M,
        "KeyN" => k::N,
        "KeyO" => k::O,
        "KeyP" => k::P,
        "KeyQ" => k::Q,
        "KeyR" => k::R,
        "KeyS" => k::S,
        "KeyT" => k::T,
        "KeyU" => k::U,
        "KeyV" => k::V,
        "KeyW" => k::W,
        "KeyX" => k::X,
        "KeyY" => k::Y,
        "KeyZ" => k::Z,
        // 数字行
        "Digit0" => k::DIGIT_0,
        "Digit1" => k::DIGIT_1,
        "Digit2" => k::DIGIT_2,
        "Digit3" => k::DIGIT_3,
        "Digit4" => k::DIGIT_4,
        "Digit5" => k::DIGIT_5,
        "Digit6" => k::DIGIT_6,
        "Digit7" => k::DIGIT_7,
        "Digit8" => k::DIGIT_8,
        "Digit9" => k::DIGIT_9,
        // 编辑与空白
        "Enter" | "NumpadEnter" => k::ENTER,
        "Backspace" => k::DEL,
        "Tab" => k::TAB,
        "Space" => k::SPACE,
        "Escape" => k::ESCAPE,
        "Delete" => k::FORWARD_DEL,
        "Insert" => k::INSERT,
        "CapsLock" => k::CAPS_LOCK,
        "ScrollLock" => k::SCROLL_LOCK,
        "Pause" => k::BREAK,
        "ContextMenu" => k::MENU,
        // 导航
        "ArrowUp" => k::DPAD_UP,
        "ArrowDown" => k::DPAD_DOWN,
        "ArrowLeft" => k::DPAD_LEFT,
        "ArrowRight" => k::DPAD_RIGHT,
        "Home" => k::MOVE_HOME,
        "End" => k::MOVE_END,
        "PageUp" => k::PAGE_UP,
        "PageDown" => k::PAGE_DOWN,
        // 标点与符号
        "Comma" => k::COMMA,
        "Period" => k::PERIOD,
        "Semicolon" => k::SEMICOLON,
        "Quote" => k::APOSTROPHE,
        "Slash" => k::SLASH,
        "Backslash" => k::BACKSLASH,
        "BracketLeft" => k::LEFT_BRACKET,
        "BracketRight" => k::RIGHT_BRACKET,
        "Minus" => k::MINUS,
        "Equal" => k::EQUALS,
        "Backquote" => k::GRAVE,
        // 功能键
        "F1" => k::F1,
        "F2" => k::F2,
        "F3" => k::F3,
        "F4" => k::F4,
        "F5" => k::F5,
        "F6" => k::F6,
        "F7" => k::F7,
        "F8" => k::F8,
        "F9" => k::F9,
        "F10" => k::F10,
        "F11" => k::F11,
        "F12" => k::F12,
        // 修饰键（不作为独立按键发送，但映射存在，便于 chord 判定）
        "ShiftLeft" => k::SHIFT_LEFT,
        "ShiftRight" => k::SHIFT_RIGHT,
        "ControlLeft" => k::CTRL_LEFT,
        "ControlRight" => k::CTRL_RIGHT,
        "AltLeft" => k::ALT_LEFT,
        "AltRight" => k::ALT_RIGHT,
        "MetaLeft" => k::META_LEFT,
        "MetaRight" => k::META_RIGHT,
        _ => return None,
    })
}

/// 设备栏语义键 → Android keycode。
pub fn device_keycode(key: MirrorDeviceKey) -> u32 {
    match key {
        MirrorDeviceKey::Back => k::BACK,
        MirrorDeviceKey::Home => k::HOME,
        MirrorDeviceKey::AppSwitch => k::APP_SWITCH,
        MirrorDeviceKey::VolumeUp => k::VOLUME_UP,
        MirrorDeviceKey::VolumeDown => k::VOLUME_DOWN,
        MirrorDeviceKey::Power => k::POWER,
        MirrorDeviceKey::BrightnessUp => k::BRIGHTNESS_UP,
        MirrorDeviceKey::BrightnessDown => k::BRIGHTNESS_DOWN,
    }
}

/// DOM 修饰位 → Android `metaState`。
pub fn meta_state(meta: MirrorKeyMeta) -> u32 {
    let mut state = 0;
    if meta.shift {
        state |= m::SHIFT;
    }
    if meta.alt {
        state |= m::ALT;
    }
    if meta.ctrl {
        state |= m::CTRL;
    }
    if meta.meta {
        state |= m::META;
    }
    state
}

/// 该 `code` 是否属于修饰键本身（不发独立按键，只挂在 metaState 上）。
pub fn is_modifier_code(code: &str) -> bool {
    matches!(
        code,
        "ShiftLeft"
            | "ShiftRight"
            | "ControlLeft"
            | "ControlRight"
            | "AltLeft"
            | "AltRight"
            | "MetaLeft"
            | "MetaRight"
            | "CapsLock"
            | "NumLock"
            | "ScrollLock"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fixture 只存常量名，数值仍只有 `android_key` 一份。
    #[derive(serde::Deserialize)]
    struct Fixture {
        codes: Vec<CodeRow>,
        device: Vec<DeviceRow>,
        meta: Vec<MetaRow>,
    }

    #[derive(serde::Deserialize)]
    struct CodeRow {
        code: String,
        #[serde(rename = "const")]
        konst: String,
    }

    #[derive(serde::Deserialize)]
    struct DeviceRow {
        key: String,
        #[serde(rename = "const")]
        konst: String,
    }

    #[derive(serde::Deserialize)]
    struct MetaRow {
        flag: String,
        #[serde(rename = "const")]
        konst: String,
    }

    fn fixture() -> Fixture {
        serde_json::from_str(include_str!("../testdata/mirror_keys.json")).expect("fixture")
    }

    /// 按常量名从 `android_key` 取值——数值表只有一份，fixture 只做名字对照。
    fn key_const(name: &str) -> Option<u32> {
        Some(match name {
            "HOME" => k::HOME,
            "BACK" => k::BACK,
            "VOLUME_UP" => k::VOLUME_UP,
            "VOLUME_DOWN" => k::VOLUME_DOWN,
            "POWER" => k::POWER,
            "APP_SWITCH" => k::APP_SWITCH,
            "BRIGHTNESS_DOWN" => k::BRIGHTNESS_DOWN,
            "BRIGHTNESS_UP" => k::BRIGHTNESS_UP,
            "WAKEUP" => k::WAKEUP,
            "DIGIT_0" => k::DIGIT_0,
            "DIGIT_1" => k::DIGIT_1,
            "DIGIT_2" => k::DIGIT_2,
            "DIGIT_3" => k::DIGIT_3,
            "DIGIT_4" => k::DIGIT_4,
            "DIGIT_5" => k::DIGIT_5,
            "DIGIT_6" => k::DIGIT_6,
            "DIGIT_7" => k::DIGIT_7,
            "DIGIT_8" => k::DIGIT_8,
            "DIGIT_9" => k::DIGIT_9,
            "A" => k::A,
            "B" => k::B,
            "C" => k::C,
            "D" => k::D,
            "E" => k::E,
            "F" => k::F,
            "G" => k::G,
            "H" => k::H,
            "I" => k::I,
            "J" => k::J,
            "K" => k::K,
            "L" => k::L,
            "M" => k::M,
            "N" => k::N,
            "O" => k::O,
            "P" => k::P,
            "Q" => k::Q,
            "R" => k::R,
            "S" => k::S,
            "T" => k::T,
            "U" => k::U,
            "V" => k::V,
            "W" => k::W,
            "X" => k::X,
            "Y" => k::Y,
            "Z" => k::Z,
            "COMMA" => k::COMMA,
            "PERIOD" => k::PERIOD,
            "ALT_LEFT" => k::ALT_LEFT,
            "ALT_RIGHT" => k::ALT_RIGHT,
            "SHIFT_LEFT" => k::SHIFT_LEFT,
            "SHIFT_RIGHT" => k::SHIFT_RIGHT,
            "TAB" => k::TAB,
            "SPACE" => k::SPACE,
            "ENTER" => k::ENTER,
            "DEL" => k::DEL,
            "GRAVE" => k::GRAVE,
            "MINUS" => k::MINUS,
            "EQUALS" => k::EQUALS,
            "LEFT_BRACKET" => k::LEFT_BRACKET,
            "RIGHT_BRACKET" => k::RIGHT_BRACKET,
            "BACKSLASH" => k::BACKSLASH,
            "SEMICOLON" => k::SEMICOLON,
            "APOSTROPHE" => k::APOSTROPHE,
            "SLASH" => k::SLASH,
            "MENU" => k::MENU,
            "PAGE_UP" => k::PAGE_UP,
            "PAGE_DOWN" => k::PAGE_DOWN,
            "ESCAPE" => k::ESCAPE,
            "FORWARD_DEL" => k::FORWARD_DEL,
            "CTRL_LEFT" => k::CTRL_LEFT,
            "CTRL_RIGHT" => k::CTRL_RIGHT,
            "CAPS_LOCK" => k::CAPS_LOCK,
            "SCROLL_LOCK" => k::SCROLL_LOCK,
            "META_LEFT" => k::META_LEFT,
            "META_RIGHT" => k::META_RIGHT,
            "BREAK" => k::BREAK,
            "MOVE_HOME" => k::MOVE_HOME,
            "MOVE_END" => k::MOVE_END,
            "INSERT" => k::INSERT,
            "F1" => k::F1,
            "F2" => k::F2,
            "F3" => k::F3,
            "F4" => k::F4,
            "F5" => k::F5,
            "F6" => k::F6,
            "F7" => k::F7,
            "F8" => k::F8,
            "F9" => k::F9,
            "F10" => k::F10,
            "F11" => k::F11,
            "F12" => k::F12,
            "DPAD_UP" => k::DPAD_UP,
            "DPAD_DOWN" => k::DPAD_DOWN,
            "DPAD_LEFT" => k::DPAD_LEFT,
            "DPAD_RIGHT" => k::DPAD_RIGHT,
            _ => return None,
        })
    }

    #[test]
    fn codes_match_android_key_constants() {
        for row in fixture().codes {
            let expected = key_const(&row.konst)
                .unwrap_or_else(|| panic!("fixture 常量名不在 android_key: {}", row.konst));
            assert_eq!(
                keycode_of(&row.code),
                Some(expected),
                "code {} → {}",
                row.code,
                row.konst
            );
        }
    }

    #[test]
    fn device_keys_match_android_key_constants() {
        for row in fixture().device {
            let expected = key_const(&row.konst).expect("fixture const");
            let key = match row.key.as_str() {
                "back" => MirrorDeviceKey::Back,
                "home" => MirrorDeviceKey::Home,
                "app_switch" => MirrorDeviceKey::AppSwitch,
                "volume_up" => MirrorDeviceKey::VolumeUp,
                "volume_down" => MirrorDeviceKey::VolumeDown,
                "power" => MirrorDeviceKey::Power,
                "brightness_up" => MirrorDeviceKey::BrightnessUp,
                "brightness_down" => MirrorDeviceKey::BrightnessDown,
                other => panic!("unknown device key {other}"),
            };
            assert_eq!(device_keycode(key), expected, "device {}", row.key);
        }
    }

    #[test]
    fn meta_flags_match_android_meta() {
        for row in fixture().meta {
            let meta = MirrorKeyMeta {
                ctrl: row.flag == "ctrl",
                alt: row.flag == "alt",
                shift: row.flag == "shift",
                meta: row.flag == "meta",
            };
            let expected = match row.konst.as_str() {
                "SHIFT" => m::SHIFT,
                "ALT" => m::ALT,
                "CTRL" => m::CTRL,
                "META" => m::META,
                other => panic!("unknown meta const {other}"),
            };
            assert_eq!(meta_state(meta), expected, "meta {}", row.flag);
        }
    }

    #[test]
    fn unknown_code_is_none() {
        assert_eq!(keycode_of("Unidentified"), None);
        assert_eq!(keycode_of(""), None);
    }

    #[test]
    fn modifiers_are_flagged() {
        assert!(is_modifier_code("ShiftLeft"));
        assert!(is_modifier_code("ControlRight"));
        assert!(!is_modifier_code("KeyA"));
    }

    #[test]
    fn every_device_key_has_a_code() {
        // 反向：每个 MirrorDeviceKey 都有数值，不会漏。
        for key in [
            MirrorDeviceKey::Back,
            MirrorDeviceKey::Home,
            MirrorDeviceKey::AppSwitch,
            MirrorDeviceKey::VolumeUp,
            MirrorDeviceKey::VolumeDown,
            MirrorDeviceKey::Power,
            MirrorDeviceKey::BrightnessUp,
            MirrorDeviceKey::BrightnessDown,
        ] {
            assert_ne!(device_keycode(key), 0, "{key:?}");
        }
    }
}
