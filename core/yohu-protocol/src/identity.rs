//! 应用身份与路径目录契约（关于 / 标题栏 / 安装包 / 数据根共用）。
//!
//! 常量是产品单源：文件夹名、模块数据目录、展示名不得在壳或 UI 再写一份。
//! 版本号运行时由 `yohu-adbtools` 填入 [`AppIdentity::with_version`]（`CARGO_PKG_VERSION`）。

use serde::{Deserialize, Serialize};

use crate::settings::AppSettings;

/// 产品名 / 主程序文件名 / LocalAppData 目录名。
pub const PRODUCT_NAME: &str = "YohuAdbTools";
/// 窗口标题、状态栏、关于页展示名。
pub const DISPLAY_NAME: &str = "Yohu ADB Tools";
/// 包标识（Tauri `identifier`）。
pub const IDENTIFIER: &str = "com.yohu.adbtools";
/// 一句话定位（关于页）。
pub const DESCRIPTION: &str = "设备工具工作台";
/// 版权行。
pub const COPYRIGHT: &str = "© 2026 Yohu";
/// 产品家园目录名：`%LOCALAPPDATA%\<DATA_DIR_NAME>\`
pub const DATA_DIR_NAME: &str = PRODUCT_NAME;

/// 设备路径安全根（ADR-v6-013）。UI 面包屑夹紧与 domain `SafetyRoot::default` 共用。
pub mod safety_root {
    pub const SDCARD: &str = "/sdcard";
    pub const STORAGE: &str = "/storage";
    pub const ALL: &[&str] = &[SDCARD, STORAGE];
}

/// 官方 scrcpy-server 钉死版本（协议无前后兼容）。
pub mod scrcpy {
    pub const SERVER_VERSION: &str = "4.1";
    pub const DEVICE_SERVER_PATH: &str = "/data/local/tmp/scrcpy-server.jar";
    pub const DEVICE_NAME_FIELD_LENGTH: usize = 64;
    pub const VIDEO_PACKET_HEADER_LENGTH: usize = 12;
    pub const CODEC_H264: u32 = 0x6832_3634;
    pub const CODEC_H265: u32 = 0x6832_3635;
    pub const CODEC_AV1: u32 = 0x0061_7631;
    /// 设备元数据：视频流关闭（scrcpy dummy fourcc）。
    pub const CODEC_DUMMY_OFF: u32 = 0;
    /// 设备元数据：编码器配置失败（scrcpy dummy fourcc）。
    pub const CODEC_DUMMY_ERROR: u32 = 1;

    pub const PACKET_FLAG_SESSION: u64 = 1 << 63;
    pub const PACKET_FLAG_CONFIG: u64 = 1 << 62;
    pub const PACKET_FLAG_KEY_FRAME: u64 = 1 << 61;
    pub const PACKET_PTS_MASK: u64 = PACKET_FLAG_KEY_FRAME - 1;
    pub const MAX_PACKET_SIZE: u32 = 10 * 1024 * 1024;

    pub const CTRL_INJECT_KEYCODE: u8 = 0;
    pub const CTRL_INJECT_TEXT: u8 = 1;
    pub const CTRL_INJECT_TOUCH: u8 = 2;
    pub const CTRL_INJECT_SCROLL: u8 = 3;
    pub const CTRL_BACK_OR_SCREEN_ON: u8 = 4;
    pub const CTRL_EXPAND_NOTIFICATION: u8 = 5;
    pub const CTRL_EXPAND_SETTINGS: u8 = 6;
    pub const CTRL_COLLAPSE_PANELS: u8 = 7;
    pub const CTRL_GET_CLIPBOARD: u8 = 8;
    pub const CTRL_SET_CLIPBOARD: u8 = 9;
    pub const CTRL_SET_DISPLAY_POWER: u8 = 10;
    pub const CTRL_ROTATE_DEVICE: u8 = 11;

    /// `INJECT_TEXT` 单条文本上限（4.1 `INJECT_TEXT_MAX_LENGTH`）。
    pub const INJECT_TEXT_MAX_LENGTH: usize = 300;
    /// 控制消息总长上限（4.1 `MESSAGE_MAX_SIZE = 1 << 18`）。
    pub const CONTROL_MSG_MAX_SIZE: usize = 1 << 18;
    /// 本机 → 设备剪贴板文本上限（4.1 `MESSAGE_MAX_SIZE - 14`）。
    pub const CLIPBOARD_TEXT_MAX_LENGTH: usize = CONTROL_MSG_MAX_SIZE - 14;
    /// 设备 → 本机剪贴板文本上限（4.1 `DeviceMessageWriter.CLIPBOARD_TEXT_MAX_LENGTH`）。
    pub const DEVICE_CLIPBOARD_TEXT_MAX_LENGTH: usize = 262139;

    /// `DeviceMessage` 类型（服务端 → 客户端）。
    pub const DEVMSG_CLIPBOARD: u8 = 0;
    pub const DEVMSG_ACK_CLIPBOARD: u8 = 1;
    pub const DEVMSG_UHID_OUTPUT: u8 = 2;

    /// `GET_CLIPBOARD` 的 copyKey。
    pub const COPY_KEY_NONE: u8 = 0;
    pub const COPY_KEY_COPY: u8 = 1;
    pub const COPY_KEY_CUT: u8 = 2;

    /// 未使用的剪贴板序号（4.1 `SC_SEQUENCE_INVALID`）。
    pub const SEQUENCE_INVALID: u64 = 0;

    pub const ACTION_DOWN: u8 = 0;
    pub const ACTION_UP: u8 = 1;
    pub const ACTION_MOVE: u8 = 2;
    /// `AMOTION_EVENT_ACTION_HOVER_MOVE`（服务端据此判 mouse 分支）。
    pub const ACTION_HOVER_MOVE: u8 = 7;

    pub const BUTTON_PRIMARY: i32 = 1;
    pub const BUTTON_SECONDARY: i32 = 2;
    pub const BUTTON_TERTIARY: i32 = 4;
    pub const BUTTON_BACK: i32 = 8;
    pub const BUTTON_FORWARD: i32 = 16;

    pub const POINTER_ID_MOUSE: i64 = -1;
    pub const TOUCH_PRESSURE_MAX: u16 = 0xFFFF;

    /// 滚轮：1 格对应的 i16 定点值（服务端 `i16FixedPointToFloat(s) * 16 = s / 2048`）。
    pub const SCROLL_FP_PER_UNIT: f32 = 2048.0;
    /// 滚轮单包饱和（格）＝ i16 满量程 / 每格定点。
    pub const WHEEL_MAX_UNITS: f32 = 32767.0 / SCROLL_FP_PER_UNIT;
}

/// Android `KeyEvent` metaState 位。
pub mod android_meta {
    pub const SHIFT: u32 = 0x1;
    pub const ALT: u32 = 0x2;
    pub const CTRL: u32 = 0x1000;
    pub const META: u32 = 0x10000;
}

/// Android KeyEvent keycode（**唯一数值表**）。投屏键盘与设备栏都引用这里；
/// `yohu-domain::mirror_key` 只做 DOM `code` / 产品语义 → 本表常量的转换。
pub mod android_key {
    pub const HOME: u32 = 3;
    pub const BACK: u32 = 4;
    pub const VOLUME_UP: u32 = 24;
    pub const VOLUME_DOWN: u32 = 25;
    pub const POWER: u32 = 26;
    pub const APP_SWITCH: u32 = 187;
    pub const BRIGHTNESS_DOWN: u32 = 220;
    pub const BRIGHTNESS_UP: u32 = 221;
    pub const WAKEUP: u32 = 224;

    // 数字行
    pub const DIGIT_0: u32 = 7;
    pub const DIGIT_1: u32 = 8;
    pub const DIGIT_2: u32 = 9;
    pub const DIGIT_3: u32 = 10;
    pub const DIGIT_4: u32 = 11;
    pub const DIGIT_5: u32 = 12;
    pub const DIGIT_6: u32 = 13;
    pub const DIGIT_7: u32 = 14;
    pub const DIGIT_8: u32 = 15;
    pub const DIGIT_9: u32 = 16;

    // 字母行（A=29 … Z=54）
    pub const A: u32 = 29;
    pub const B: u32 = 30;
    pub const C: u32 = 31;
    pub const D: u32 = 32;
    pub const E: u32 = 33;
    pub const F: u32 = 34;
    pub const G: u32 = 35;
    pub const H: u32 = 36;
    pub const I: u32 = 37;
    pub const J: u32 = 38;
    pub const K: u32 = 39;
    pub const L: u32 = 40;
    pub const M: u32 = 41;
    pub const N: u32 = 42;
    pub const O: u32 = 43;
    pub const P: u32 = 44;
    pub const Q: u32 = 45;
    pub const R: u32 = 46;
    pub const S: u32 = 47;
    pub const T: u32 = 48;
    pub const U: u32 = 49;
    pub const V: u32 = 50;
    pub const W: u32 = 51;
    pub const X: u32 = 52;
    pub const Y: u32 = 53;
    pub const Z: u32 = 54;

    // 标点与符号
    pub const COMMA: u32 = 55;
    pub const PERIOD: u32 = 56;
    pub const ALT_LEFT: u32 = 57;
    pub const ALT_RIGHT: u32 = 58;
    pub const SHIFT_LEFT: u32 = 59;
    pub const SHIFT_RIGHT: u32 = 60;
    pub const TAB: u32 = 61;
    pub const SPACE: u32 = 62;
    pub const ENTER: u32 = 66;
    pub const DEL: u32 = 67;
    pub const GRAVE: u32 = 68;
    pub const MINUS: u32 = 69;
    pub const EQUALS: u32 = 70;
    pub const LEFT_BRACKET: u32 = 71;
    pub const RIGHT_BRACKET: u32 = 72;
    pub const BACKSLASH: u32 = 73;
    pub const SEMICOLON: u32 = 74;
    pub const APOSTROPHE: u32 = 75;
    pub const SLASH: u32 = 76;
    pub const AT: u32 = 77;
    pub const PLUS: u32 = 81;

    // 编辑与导航
    pub const MENU: u32 = 82;
    pub const NOTIFICATION: u32 = 83;
    pub const SEARCH: u32 = 84;
    pub const PAGE_UP: u32 = 92;
    pub const PAGE_DOWN: u32 = 93;
    pub const ESCAPE: u32 = 111;
    pub const FORWARD_DEL: u32 = 112;
    pub const CTRL_LEFT: u32 = 113;
    pub const CTRL_RIGHT: u32 = 114;
    pub const CAPS_LOCK: u32 = 115;
    pub const SCROLL_LOCK: u32 = 116;
    pub const META_LEFT: u32 = 117;
    pub const META_RIGHT: u32 = 118;
    pub const BREAK: u32 = 121;
    pub const MOVE_HOME: u32 = 122;
    pub const MOVE_END: u32 = 123;
    pub const INSERT: u32 = 124;

    // F1–F12
    pub const F1: u32 = 131;
    pub const F2: u32 = 132;
    pub const F3: u32 = 133;
    pub const F4: u32 = 134;
    pub const F5: u32 = 135;
    pub const F6: u32 = 136;
    pub const F7: u32 = 137;
    pub const F8: u32 = 138;
    pub const F9: u32 = 139;
    pub const F10: u32 = 140;
    pub const F11: u32 = 141;
    pub const F12: u32 = 142;

    // 方向键
    pub const DPAD_UP: u32 = 19;
    pub const DPAD_DOWN: u32 = 20;
    pub const DPAD_LEFT: u32 = 21;
    pub const DPAD_RIGHT: u32 = 22;
}

/// 模块 id（与 UI `ModuleDescriptor.id`、数据目录 `modules/<id>/` 一致）。
pub mod module_id {
    pub const TERMINAL: &str = "adb-terminal";
    pub const FILES: &str = "file-manager";
    pub const LOGS: &str = "log-analyzer";
    pub const MIRROR: &str = "screen-mirror";
    pub const SETTINGS: &str = "settings";
}

/// 模块导航 / 页眉展示名（与 `ModuleDescriptor.title` 一致；不是目录名）。
pub mod module_title {
    pub const TERMINAL: &str = "命令终端";
    pub const FILES: &str = "文件管理";
    pub const LOGS: &str = "日志分析";
    pub const MIRROR: &str = "投屏显示";
    pub const SETTINGS: &str = "设置";
}

/// 产品家园下的固定段（不随 `data_root` 迁移，除非另注）。
pub mod dir {
    pub const CONFIG: &str = "config";
    pub const SETTINGS_FILE: &str = "settings.json";
    pub const DEVICES_CATALOG: &str = "devices-catalog.json";
    pub const LOGS: &str = "logs";
    pub const DATA: &str = "data";
    pub const CACHE: &str = "cache";
    pub const WEBVIEW: &str = "webview";
    pub const UPDATE: &str = "update";
    pub const TOOLS: &str = "tools";
    pub const ADB: &str = "adb";
    pub const SIDECAR_STAMP: &str = ".sidecar-stamp";
    /// 官方 scrcpy-server 文件名（与 `tools/scrcpy-server`、bundle resources 一致）。
    pub const SCRCPY_SERVER: &str = "scrcpy-server";
    pub const MODULES: &str = "modules";
    pub const LIBRARY_CONFIG: &str = "config";
    pub const LIBRARY_FILE: &str = "library.json";
    pub const EXPORTS: &str = "exports";
    pub const DRAG_OUT: &str = "drag-out";
    /// 文件页剪贴板会话目录（延迟渲染 / 小数据直写 / 跨设备中转）。
    pub const CLIPBOARD: &str = "clipboard";
    /// 文件预览缓存目录，只存放经安全复核后拉取的副本。
    pub const PREVIEWS: &str = "previews";
    /// Cisco OpenH264 二进制的单独目录。不进安装包。
    pub const OPENH264: &str = "openh264";
}

/// 应用身份（`system.info.identity`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdentity {
    pub name: String,
    pub display_name: String,
    pub identifier: String,
    pub version: String,
    pub description: String,
    pub copyright: String,
}

impl AppIdentity {
    /// 用工作区版本填满身份（名称等取本模块常量）。
    pub fn with_version(version: impl Into<String>) -> Self {
        Self {
            name: PRODUCT_NAME.into(),
            display_name: DISPLAY_NAME.into(),
            identifier: IDENTIFIER.into(),
            version: version.into(),
            description: DESCRIPTION.into(),
            copyright: COPYRIGHT.into(),
        }
    }
}

/// 解析后的绝对路径目录（`system.info.paths`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppPathCatalog {
    /// 产品家园（Windows `%LOCALAPPDATA%\YohuAdbTools`）
    pub local_root: String,
    /// 安装根（Windows `%LOCALAPPDATA%\Programs\YohuAdbTools`）。不跟着进程路径改。
    pub install_dir: String,
    /// 这次启动的程序文件（`std::env::current_exe`）。
    pub executable: String,
    pub config_dir: String,
    pub settings_file: String,
    pub logs_dir: String,
    /// 数据根（可配置；默认 `local_root/data`）
    pub data_root: String,
    pub cache_dir: String,
    pub webview_dir: String,
    pub update_cache_dir: String,
    pub adb_tools_dir: String,
    pub library_file: String,
    pub exports_dir: String,
    pub drag_out_dir: String,
    /// 文件页剪贴板会话目录。
    pub clipboard_dir: String,
}

/// `system.info`：关于 / 诊断。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemInfo {
    pub identity: AppIdentity,
    pub paths: AppPathCatalog,
    pub adb_path: String,
    pub settings: AppSettings,
    /// 编译目标 OS：`windows` / `macos` / `linux`（`std::env::consts::OS`）。
    pub os: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_serde_snake_case() {
        let id = AppIdentity::with_version("0.1.0");
        let v = serde_json::to_value(&id).expect("identity json");
        assert_eq!(v["name"], PRODUCT_NAME);
        assert_eq!(v["display_name"], DISPLAY_NAME);
        assert_eq!(v["identifier"], IDENTIFIER);
        assert_eq!(v["version"], "0.1.0");
        assert_eq!(v["description"], DESCRIPTION);
        assert_eq!(v["copyright"], COPYRIGHT);
    }

    #[test]
    fn data_dir_name_matches_product() {
        assert_eq!(DATA_DIR_NAME, PRODUCT_NAME);
    }

    #[test]
    fn module_ids_are_stable_path_segments() {
        assert_eq!(module_id::TERMINAL, "adb-terminal");
        assert_eq!(module_id::FILES, "file-manager");
        assert_eq!(module_id::LOGS, "log-analyzer");
        assert_eq!(module_id::MIRROR, "screen-mirror");
        assert_eq!(module_id::SETTINGS, "settings");
        assert_eq!(module_title::TERMINAL, "命令终端");
        assert_eq!(module_title::FILES, "文件管理");
        assert_eq!(module_title::LOGS, "日志分析");
        assert_eq!(module_title::MIRROR, "投屏显示");
        assert_eq!(module_title::SETTINGS, "设置");
        assert_eq!(scrcpy::SERVER_VERSION, "4.1");
        assert_eq!(scrcpy::CODEC_H264, 0x6832_3634);
        assert_eq!(scrcpy::CODEC_DUMMY_OFF, 0);
        assert_eq!(scrcpy::CODEC_DUMMY_ERROR, 1);
        assert_eq!(scrcpy::VIDEO_PACKET_HEADER_LENGTH, 12);
        assert_eq!(scrcpy::PACKET_FLAG_SESSION, 1 << 63);
        assert_eq!(scrcpy::PACKET_FLAG_CONFIG, 1 << 62);
        assert_eq!(scrcpy::CTRL_SET_DISPLAY_POWER, 10);
        assert_eq!(scrcpy::POINTER_ID_MOUSE, -1);
        assert_eq!(scrcpy::TOUCH_PRESSURE_MAX, 0xFFFF);
        assert_eq!(android_key::HOME, 3);
        assert_eq!(android_key::BACK, 4);
        assert_eq!(android_key::VOLUME_UP, 24);
        assert_eq!(android_key::VOLUME_DOWN, 25);
        assert_eq!(android_key::POWER, 26);
        assert_eq!(android_key::APP_SWITCH, 187);
        assert_eq!(android_key::BRIGHTNESS_DOWN, 220);
        assert_eq!(android_key::BRIGHTNESS_UP, 221);
        assert_eq!(android_key::WAKEUP, 224);
        assert_eq!(dir::SCRCPY_SERVER, "scrcpy-server");
        assert_eq!(dir::CONFIG, "config");
        assert_eq!(dir::CACHE, "cache");
        assert_eq!(dir::WEBVIEW, "webview");
        assert_eq!(dir::UPDATE, "update");
        assert_eq!(dir::SIDECAR_STAMP, ".sidecar-stamp");
        assert_eq!(dir::DEVICES_CATALOG, "devices-catalog.json");
    }

    #[test]
    fn safety_roots_are_absolute_device_paths() {
        assert_eq!(safety_root::ALL, &["/sdcard", "/storage"]);
        for root in safety_root::ALL {
            assert!(root.starts_with('/'));
            assert!(!root.contains(".."));
        }
    }
}
