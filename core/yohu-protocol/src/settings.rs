//! 应用设置模型（键表见需求文档 §4.5）。

use serde::{Deserialize, Serialize};

/// 主题（默认跟随系统，P7）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// 界面密度（UI设计系统-v6.md §2.3；立即生效）。新安装默认 Comfortable（鸿蒙 PC）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
}

/// 日志清单内容配色。`yohu` = 鸿蒙语义级别板；`logcat` = 官方 Android Studio Logcat V2。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogColorScheme {
    #[default]
    Yohu,
    Logcat,
}

/// 日志清单长文本。对照官方 Soft-Wrap：`clip` = 关（硬 `\n` 写入 headerWidth 空格，超宽横滑）；`wrap` = 开（裸 `\n`，续行第 0 列）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLineLayout {
    #[default]
    Clip,
    Wrap,
}

/// 粘贴落点已存在时的策略。两种都不覆盖（ADR-v6-051 §6.3）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasteConflict {
    /// 同名加 ` (1)` / ` (2)` 后缀（上限 64 次）。默认。
    #[default]
    Rename,
    /// 记 `PasteSkip` 并继续下一条，终态 toast 点名。
    Skip,
}

/// 日志清单显示哪些元数据列（消息列始终显示）。
/// 缺字段回落 Default：对齐官方 STANDARD（UID 关，PID+TID / AppName 开）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogDisplayColumns {
    #[serde(default = "crate::default_true")]
    pub ts: bool,
    #[serde(default)]
    pub uid: bool,
    #[serde(default = "crate::default_true")]
    pub pid: bool,
    #[serde(default = "crate::default_true")]
    pub tid: bool,
    #[serde(default = "crate::default_true")]
    pub tag: bool,
    #[serde(default = "crate::default_true")]
    pub app: bool,
    #[serde(default = "crate::default_true")]
    pub level: bool,
}

impl Default for LogDisplayColumns {
    fn default() -> Self {
        Self {
            ts: crate::default_true(),
            uid: false,
            pid: crate::default_true(),
            tid: crate::default_true(),
            tag: crate::default_true(),
            app: crate::default_true(),
            level: crate::default_true(),
        }
    }
}

/// 全部设置项（JSON 文件全量序列化；字段级缺省回落到 [`AppSettings::default`]）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    /// 自定义 adb 路径；空 = 自动解析（用户设置 → 应用旁 → 内置解压）
    #[serde(default)]
    pub adb_path: String,
    /// 数据目录；空 = 默认 `%LOCALAPPDATA%\<DATA_DIR_NAME>\data`（重启生效）
    #[serde(default)]
    pub data_root: String,
    /// 设备目录自动刷新。默认开；周期是产品常量，不设间隔。
    #[serde(default = "crate::default_true")]
    pub devices_auto_refresh: bool,
    /// 设备共享环形缓冲行数（core 环 + UI 镜像 + 可见区同一上限；采集环下次启动生效）
    #[serde(default = "default_buffer_capacity")]
    pub buffer_capacity: usize,
    /// 开始采集前执行 `adb logcat -c`
    #[serde(default = "crate::default_true")]
    pub clear_device_on_start: bool,
    #[serde(default)]
    pub theme: Theme,
    /// 界面密度（compact/comfortable；立即生效）
    #[serde(default)]
    pub density: Density,
    /// 日志导出默认目录；空 = 应用 exports 目录
    #[serde(default)]
    pub export_default_path: String,
    /// 手动导出每次询问保存位置（默认开）
    #[serde(default = "crate::default_true")]
    pub export_ask_every_time: bool,
    /// 日志清单显示列（立即生效；消息列始终在）
    #[serde(default)]
    pub log_display_columns: LogDisplayColumns,
    /// 日志清单时间显示形状。立即生效；默认日期+时分秒.毫秒（与当前清单一致）。
    #[serde(default = "default_log_time_format")]
    pub log_time_format: TerminalTimeFormat,
    /// 日志清单内容配色。立即生效；默认 Yohu（鸿蒙语义板）。
    #[serde(default)]
    pub log_color_scheme: LogColorScheme,
    /// 日志清单长文本。立即生效；默认 clip（LogCat 单行）。
    #[serde(default)]
    pub log_line_layout: LogLineLayout,
    /// 投屏长边上限（像素）；0 = 设备原始。下次启动生效。
    #[serde(default = "default_mirror_max_size")]
    pub mirror_max_size: u32,
    /// 投屏视频码率（bps）。下次启动生效。
    #[serde(default = "default_mirror_video_bit_rate")]
    pub mirror_video_bit_rate: u32,
    /// 投屏帧率上限；0 = 不限制。下次启动生效。
    #[serde(default = "default_mirror_max_fps")]
    pub mirror_max_fps: u32,
    /// 投屏协议（usb / wifi）。下次启动生效。
    #[serde(default)]
    pub mirror_protocol: MirrorProtocol,
    /// 强制 ADB forward（跳过 reverse）。下次启动生效。
    #[serde(default)]
    pub mirror_force_forward: bool,
    /// Linux 没有 H.264 VLD 时，是否 `dlopen` 单独下载的 Cisco OpenH264。立即生效；默认开。
    #[serde(default = "crate::default_true")]
    pub mirror_openh264: bool,
    /// 投屏右键语义（ADR-v6-052）。立即生效；默认 `back`。
    #[serde(default)]
    pub mirror_right_click: MirrorRightClick,
    /// 投屏中键语义（ADR-v6-052）。立即生效；默认 `home`。
    #[serde(default)]
    pub mirror_middle_click: MirrorMiddleClick,
    /// 设备 → 本机文本剪贴板同步（ADR-v6-052）。立即生效；默认开。
    #[serde(default = "crate::default_true")]
    pub mirror_clipboard_sync: bool,
    /// 投屏编辑快捷键（Ctrl+Z/Y/A/C/X、Ctrl+Shift+Z…；舞台焦点态）。立即生效；默认开。
    #[serde(default = "crate::default_true")]
    pub mirror_shortcuts: bool,
    /// 终端输入默认在命令前加上 `adb`。立即生效；默认关。
    #[serde(default)]
    pub terminal_prepend_adb: bool,
    /// 拖入时指向目录行。立即生效；默认关（进当前目录）。
    #[serde(default)]
    pub files_drop_into_folder: bool,
    /// 粘贴落点已存在时的策略。立即生效；默认改名（`a (1).txt`）。两种都不覆盖。
    #[serde(default)]
    pub files_paste_conflict: PasteConflict,
    /// 终端 IO 行时间显示形状。立即生效；默认时分秒.毫秒。
    #[serde(default)]
    pub terminal_time_format: TerminalTimeFormat,
    /// 命令库默认展开。立即生效；默认全部折叠。`ids` 是命令组 id。
    #[serde(default)]
    pub terminal_library_expand: LibraryExpand,
}

fn default_log_time_format() -> TerminalTimeFormat {
    TerminalTimeFormat::DatetimeMillis
}

/// 投屏链路协议。USB 与无线各套一套编码参数；改长边/码率/帧率不另立协议。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MirrorProtocol {
    #[default]
    Usb,
    Wifi,
}

/// 投屏右键语义（ADR-v6-052）。默认 `back`。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorRightClick {
    /// `BACK_OR_SCREEN_ON`（Android 的「返回」语义）。
    #[default]
    Back,
    /// 转发次级按钮（`BUTTON_SECONDARY`）。
    Forward,
    /// 什么都不做。
    None,
}

/// 投屏中键语义（ADR-v6-052）。默认 `home`。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorMiddleClick {
    /// 注入 HOME。
    #[default]
    Home,
    /// 转发三级按钮（`BUTTON_TERTIARY`）。
    Forward,
    /// 什么都不做。
    None,
}

/// 墙钟显示形状。终端默认 time_millis；日志默认 datetime_millis。行上存完整墙钟，展示投影。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalTimeFormat {
    /// `HH:mm:ss.SSS`
    #[default]
    TimeMillis,
    /// `HH:mm:ss`
    Time,
    /// `YYYY-MM-DD HH:mm:ss.SSS`
    DatetimeMillis,
    /// `YYYY-MM-DD HH:mm:ss`
    Datetime,
}

/// 命令库展开名单上限（去重前的列表长度）。
pub const LIBRARY_EXPAND_MAX_IDS: usize = 256;

/// 单个命令组 id 的字数上限。
pub const LIBRARY_EXPAND_MAX_ID_CHARS: usize = 128;

/// 命令库默认展开哪些组。`ids` 只在 `groups` 时被树读取；另外两种模式仍保留名单。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryExpand {
    pub mode: LibraryExpandMode,
    #[serde(default)]
    pub ids: Vec<String>,
}

/// 命令库默认展开策略。产品默认全部折叠。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryExpandMode {
    #[default]
    Collapsed,
    Expanded,
    Groups,
}

fn default_buffer_capacity() -> usize {
    100_000
}

/// 投屏默认长边（USB 协议；0 = 设备原始）。
pub const fn default_mirror_max_size() -> u32 {
    0
}

/// 投屏默认码率 16 Mbps（USB 原分辨率）。
pub const fn default_mirror_video_bit_rate() -> u32 {
    16_000_000
}

/// 投屏默认帧率上限；0 = 不限制。
pub const fn default_mirror_max_fps() -> u32 {
    0
}

/// WiFi 投屏默认长边。
pub const fn default_wifi_mirror_max_size() -> u32 {
    1280
}

/// WiFi 投屏默认码率 4 Mbps。
pub const fn default_wifi_mirror_video_bit_rate() -> u32 {
    4_000_000
}

/// WiFi 投屏默认帧率上限。
pub const fn default_wifi_mirror_max_fps() -> u32 {
    30
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            adb_path: String::new(),
            data_root: String::new(),
            devices_auto_refresh: crate::default_true(),
            buffer_capacity: default_buffer_capacity(),
            clear_device_on_start: crate::default_true(),
            theme: Theme::default(),
            density: Density::default(),
            export_default_path: String::new(),
            export_ask_every_time: crate::default_true(),
            log_display_columns: LogDisplayColumns::default(),
            log_time_format: default_log_time_format(),
            log_color_scheme: LogColorScheme::default(),
            log_line_layout: LogLineLayout::default(),
            mirror_max_size: default_mirror_max_size(),
            mirror_video_bit_rate: default_mirror_video_bit_rate(),
            mirror_max_fps: default_mirror_max_fps(),
            mirror_protocol: MirrorProtocol::default(),
            mirror_force_forward: false,
            mirror_openh264: crate::default_true(),
            mirror_right_click: MirrorRightClick::default(),
            mirror_middle_click: MirrorMiddleClick::default(),
            mirror_clipboard_sync: crate::default_true(),
            mirror_shortcuts: crate::default_true(),
            terminal_prepend_adb: false,
            files_drop_into_folder: false,
            files_paste_conflict: PasteConflict::default(),
            terminal_time_format: TerminalTimeFormat::default(),
            terminal_library_expand: LibraryExpand::default(),
        }
    }
}

/// 设置键（`settings.set` 与 `settings/changed` 事件使用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingKey {
    AdbPath,
    DataRoot,
    DevicesAutoRefresh,
    BufferCapacity,
    ClearDeviceOnStart,
    Theme,
    Density,
    ExportDefaultPath,
    ExportAskEveryTime,
    LogDisplayColumns,
    LogTimeFormat,
    LogColorScheme,
    LogLineLayout,
    MirrorMaxSize,
    MirrorVideoBitRate,
    MirrorMaxFps,
    MirrorProtocol,
    MirrorForceForward,
    MirrorOpenh264,
    MirrorRightClick,
    MirrorMiddleClick,
    MirrorClipboardSync,
    MirrorShortcuts,
    TerminalPrependAdb,
    FilesDropIntoFolder,
    FilesPasteConflict,
    TerminalTimeFormat,
    TerminalLibraryExpand,
}

impl SettingKey {
    /// 与 serde `snake_case` 相同的键名（`settings.set` 与 `settings/changed` 共用）。
    pub fn as_str(&self) -> &'static str {
        match self {
            SettingKey::AdbPath => "adb_path",
            SettingKey::DataRoot => "data_root",
            SettingKey::DevicesAutoRefresh => "devices_auto_refresh",
            SettingKey::BufferCapacity => "buffer_capacity",
            SettingKey::ClearDeviceOnStart => "clear_device_on_start",
            SettingKey::Theme => "theme",
            SettingKey::Density => "density",
            SettingKey::ExportDefaultPath => "export_default_path",
            SettingKey::ExportAskEveryTime => "export_ask_every_time",
            SettingKey::LogDisplayColumns => "log_display_columns",
            SettingKey::LogTimeFormat => "log_time_format",
            SettingKey::LogColorScheme => "log_color_scheme",
            SettingKey::LogLineLayout => "log_line_layout",
            SettingKey::MirrorMaxSize => "mirror_max_size",
            SettingKey::MirrorVideoBitRate => "mirror_video_bit_rate",
            SettingKey::MirrorMaxFps => "mirror_max_fps",
            SettingKey::MirrorProtocol => "mirror_protocol",
            SettingKey::MirrorForceForward => "mirror_force_forward",
            SettingKey::MirrorOpenh264 => "mirror_openh264",
            SettingKey::MirrorRightClick => "mirror_right_click",
            SettingKey::MirrorMiddleClick => "mirror_middle_click",
            SettingKey::MirrorClipboardSync => "mirror_clipboard_sync",
            SettingKey::MirrorShortcuts => "mirror_shortcuts",
            SettingKey::TerminalPrependAdb => "terminal_prepend_adb",
            SettingKey::FilesDropIntoFolder => "files_drop_into_folder",
            SettingKey::FilesPasteConflict => "files_paste_conflict",
            SettingKey::TerminalTimeFormat => "terminal_time_format",
            SettingKey::TerminalLibraryExpand => "terminal_library_expand",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_comfortable_system_and_sane() {
        let s = AppSettings::default();
        assert_eq!(s.theme, Theme::System);
        assert_eq!(s.density, Density::Comfortable);
        assert!(s.devices_auto_refresh);
        assert_eq!(s.buffer_capacity, 100_000);
        assert!(s.clear_device_on_start);
        assert!(s.export_ask_every_time);
        assert!(s.export_default_path.is_empty());
        assert_eq!(s.log_display_columns, LogDisplayColumns::default());
        assert_eq!(s.log_color_scheme, LogColorScheme::Yohu);
        assert_eq!(s.log_line_layout, LogLineLayout::Clip);
        assert_eq!(s.mirror_max_size, 0);
        assert_eq!(s.mirror_video_bit_rate, 16_000_000);
        assert_eq!(s.mirror_max_fps, 0);
        assert_eq!(s.mirror_protocol, MirrorProtocol::Usb);
        assert!(!s.mirror_force_forward);
        assert!(s.mirror_openh264);
        assert_eq!(s.mirror_right_click, MirrorRightClick::Back);
        assert_eq!(s.mirror_middle_click, MirrorMiddleClick::Home);
        assert!(s.mirror_clipboard_sync);
        assert!(s.mirror_shortcuts);
        assert!(!s.terminal_prepend_adb);
        assert!(!s.files_drop_into_folder);
        assert_eq!(s.files_paste_conflict, PasteConflict::Rename);
        assert_eq!(s.terminal_time_format, TerminalTimeFormat::TimeMillis);
        assert_eq!(s.log_time_format, TerminalTimeFormat::DatetimeMillis);
        assert_eq!(s.terminal_library_expand, LibraryExpand::default());
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../testdata/app_settings_default.json"))
                .expect("fixture");
        let serialized = serde_json::to_value(&s).expect("default json");
        assert_eq!(serialized, fixture);
    }

    #[test]
    fn missing_density_uses_comfortable_default() {
        let json = r#"{
            "adb_path": "",
            "data_root": "",
            "devices_auto_refresh": true,
            "buffer_capacity": 50000,
            "display_limit": 2000,
            "clear_device_on_start": true,
            "theme": "dark"
        }"#;
        let s: AppSettings = serde_json::from_str(json).expect("未知字段应忽略");
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.density, Density::Comfortable);
        assert!(s.export_ask_every_time);
    }

    #[test]
    fn setting_keys_serialize_to_wire_names() {
        use serde_json::json;
        assert_eq!(
            serde_json::to_value(SettingKey::AdbPath).unwrap(),
            json!("adb_path")
        );
        assert_eq!(
            serde_json::to_value(SettingKey::DevicesAutoRefresh).unwrap(),
            json!("devices_auto_refresh")
        );
        assert_eq!(
            serde_json::to_value(SettingKey::ClearDeviceOnStart).unwrap(),
            json!("clear_device_on_start")
        );
        assert_eq!(
            serde_json::to_value(SettingKey::Theme).unwrap(),
            json!("theme")
        );
        assert_eq!(
            serde_json::to_value(SettingKey::Density).unwrap(),
            json!("density")
        );
        assert_eq!(
            serde_json::to_value(SettingKey::LogDisplayColumns).unwrap(),
            json!("log_display_columns")
        );
        assert_eq!(SettingKey::BufferCapacity.as_str(), "buffer_capacity");
        assert_eq!(
            SettingKey::LogDisplayColumns.as_str(),
            "log_display_columns"
        );
        assert_eq!(
            SettingKey::BufferCapacity.as_str(),
            serde_json::to_value(SettingKey::BufferCapacity)
                .unwrap()
                .as_str()
                .unwrap()
        );
    }

    #[test]
    fn all_setting_keys_as_str_match_serde_wire_names() {
        // 锁住 as_str 与 serde snake_case 键名一致，防止漂移（Nit #9）。
        let all = [
            SettingKey::AdbPath,
            SettingKey::DataRoot,
            SettingKey::DevicesAutoRefresh,
            SettingKey::BufferCapacity,
            SettingKey::ClearDeviceOnStart,
            SettingKey::Theme,
            SettingKey::Density,
            SettingKey::ExportDefaultPath,
            SettingKey::ExportAskEveryTime,
            SettingKey::LogDisplayColumns,
            SettingKey::LogTimeFormat,
            SettingKey::LogColorScheme,
            SettingKey::LogLineLayout,
            SettingKey::MirrorMaxSize,
            SettingKey::MirrorVideoBitRate,
            SettingKey::MirrorMaxFps,
            SettingKey::MirrorProtocol,
            SettingKey::MirrorForceForward,
            SettingKey::MirrorOpenh264,
            SettingKey::MirrorRightClick,
            SettingKey::MirrorMiddleClick,
            SettingKey::MirrorClipboardSync,
            SettingKey::MirrorShortcuts,
            SettingKey::TerminalPrependAdb,
            SettingKey::FilesDropIntoFolder,
            SettingKey::FilesPasteConflict,
            SettingKey::TerminalTimeFormat,
            SettingKey::TerminalLibraryExpand,
        ];
        for key in all {
            let wire = serde_json::to_value(key).unwrap();
            assert_eq!(
                key.as_str(),
                wire.as_str().unwrap(),
                "SettingKey {:?} as_str 与 serde 键名不一致",
                key
            );
        }
    }

    #[test]
    fn density_serializes_lowercase() {
        assert_eq!(
            serde_json::to_value(Density::Compact).unwrap(),
            serde_json::json!("compact")
        );
        assert_eq!(
            serde_json::to_value(Density::Comfortable).unwrap(),
            serde_json::json!("comfortable")
        );
    }

    #[test]
    fn theme_serializes_lowercase_including_system() {
        assert_eq!(
            serde_json::to_value(Theme::Light).unwrap(),
            serde_json::json!("light")
        );
        assert_eq!(
            serde_json::to_value(Theme::Dark).unwrap(),
            serde_json::json!("dark")
        );
        assert_eq!(
            serde_json::to_value(Theme::System).unwrap(),
            serde_json::json!("system")
        );
    }

    #[test]
    fn missing_theme_field_deserializes_to_system() {
        let json = r#"{
            "adb_path": "",
            "data_root": "",
            "devices_auto_refresh": true,
            "buffer_capacity": 10000,
            "clear_device_on_start": true
        }"#;
        let s: AppSettings = serde_json::from_str(json).expect("缺 theme 应回落默认");
        assert_eq!(s.theme, Theme::System);
        assert_eq!(s.log_display_columns, LogDisplayColumns::default());
        assert_eq!(s.terminal_time_format, TerminalTimeFormat::TimeMillis);
        assert_eq!(s.log_time_format, TerminalTimeFormat::DatetimeMillis);
        assert_eq!(s.log_color_scheme, LogColorScheme::Yohu);
        assert_eq!(s.log_line_layout, LogLineLayout::Clip);
        assert_eq!(s.terminal_library_expand, LibraryExpand::default());
    }

    #[test]
    fn library_expand_mode_serializes_snake_case() {
        assert_eq!(
            serde_json::to_value(LibraryExpandMode::Collapsed).unwrap(),
            serde_json::json!("collapsed")
        );
        assert_eq!(
            serde_json::to_value(LibraryExpandMode::Expanded).unwrap(),
            serde_json::json!("expanded")
        );
        assert_eq!(
            serde_json::to_value(LibraryExpandMode::Groups).unwrap(),
            serde_json::json!("groups")
        );
    }

    #[test]
    fn log_color_scheme_serializes_lowercase() {
        assert_eq!(
            serde_json::to_value(LogColorScheme::Yohu).unwrap(),
            serde_json::json!("yohu")
        );
        assert_eq!(
            serde_json::to_value(LogColorScheme::Logcat).unwrap(),
            serde_json::json!("logcat")
        );
    }

    #[test]
    fn log_line_layout_serializes_lowercase() {
        assert_eq!(
            serde_json::to_value(LogLineLayout::Clip).unwrap(),
            serde_json::json!("clip")
        );
        assert_eq!(
            serde_json::to_value(LogLineLayout::Wrap).unwrap(),
            serde_json::json!("wrap")
        );
    }

    #[test]
    fn terminal_time_format_serializes_snake_case() {
        assert_eq!(
            serde_json::to_value(TerminalTimeFormat::TimeMillis).unwrap(),
            serde_json::json!("time_millis")
        );
        assert_eq!(
            serde_json::to_value(TerminalTimeFormat::Time).unwrap(),
            serde_json::json!("time")
        );
        assert_eq!(
            serde_json::to_value(TerminalTimeFormat::DatetimeMillis).unwrap(),
            serde_json::json!("datetime_millis")
        );
        assert_eq!(
            serde_json::to_value(TerminalTimeFormat::Datetime).unwrap(),
            serde_json::json!("datetime")
        );
    }

    #[test]
    fn devices_auto_refresh_defaults_on_and_reads_bool() {
        assert!(AppSettings::default().devices_auto_refresh);
        let missing: AppSettings = serde_json::from_str(r#"{}"#).expect("missing");
        assert!(missing.devices_auto_refresh);
        let off: AppSettings =
            serde_json::from_str(r#"{"devices_auto_refresh":false}"#).expect("false");
        assert!(!off.devices_auto_refresh);
        let on: AppSettings =
            serde_json::from_str(r#"{"devices_auto_refresh":true}"#).expect("true");
        assert!(on.devices_auto_refresh);
    }

    #[test]
    fn partial_log_display_columns_defaults_missing_uid_off_tid_app_on() {
        let s: LogDisplayColumns =
            serde_json::from_str(r#"{"uid":false,"tag":false}"#).expect("部分列开关");
        assert!(s.ts && s.pid && s.tid && s.app && s.level);
        assert!(!s.uid && !s.tag);
    }
}
