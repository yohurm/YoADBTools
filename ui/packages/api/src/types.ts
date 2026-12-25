/**
 * @yohu/api — 与 core/yohu-protocol 严格对齐的 wire 类型。
 *
 * 对齐规则：serde 默认 JSON（snake_case 字段；枚举 lowercase；
 * AppEvent 内部 tag `kind`（camelCase））。由 fixture 契约测试守护（types.test.ts）。
 */

import type { LibraryExpand } from "./library-expand";
import type { LogColorScheme } from "./log-color-scheme";
import type { LogLineLayout } from "./log-line-layout";

export type { LibraryExpand, LogColorScheme, LogLineLayout };

// ===== device =====

export type DeviceState = "online" | "unauthorized" | "offline";

export interface DeviceInfo {
  serial: string;
  model?: string;
  state: DeviceState;
  connection: string;
}

export interface DeviceStatus {
  serial: string;
  generation: number;
  night?: boolean;
  battery_pct?: number;
  charging?: boolean;
  sdk?: number;
  release?: string;
  screen_on?: boolean;
  brand?: string;
}

// ===== log =====

export interface LogLine {
  seq: number;
  ts: string;
  pid: number;
  tid: number;
  uid?: string;
  level: string;
  tag: string;
  msg: string;
}

/** 从设备环按 seq 取原始行。仅供诊断和集成工具使用，不参与 UI 视口主链。 */
export interface LogRangeRequest {
  serial: string;
  from_seq: number;
  limit: number;
}

/** 设备环前进的水位信号（不含正文）。UI 据此调用 log.query 取得过滤视口页。 */
export interface LogAppended {
  serial: string;
  last_seq: number;
}

/** core 侧过滤分页方向（ADR-v6-050）。 */
export type LogQueryDirection = "forward" | "backward";

/** core 侧过滤分页请求：UI 只持视口，过滤/分页在 core 执行。 */
export interface LogQueryRequest {
  snapshot_id?: number;
  serial: string;
  filter: LogFilter;
  from_seq: number;
  to_seq: number;
  limit: number;
  direction: LogQueryDirection;
}

/** 过滤分页结果，`lines` 始终按 seq 升序。 */
export interface LogQueryPage {
  serial: string;
  lines: LogLine[];
  has_more: boolean;
  /** 空环标记。边界序号从 0 开始，first/last 都为 0 也可能代表一条真实记录。 */
  ring_empty: boolean;
  ring_first_seq: number;
  ring_last_seq: number;
}

export type CaptureState = "running" | "stopped";

export interface CaptureStart {
  serial: string;
  generation: number;
  adopted: boolean;
}

export interface CaptureStatus {
  serial: string;
  capturing: boolean;
  generation: number;
  last_seq: number;
}

export interface ProcessEntry {
  pid: number;
  name: string;
}

/**
 * 进程索引快照。`generation` **必填**：迟到旧世代不得写进新世代，
 * 与 `captureState` 同一条「只升不减」规则。
 */
export interface ProcessIndexSnapshot {
  serial: string;
  generation: number;
  entries: ProcessEntry[];
  degraded: boolean;
}

export type LogScope =
  | { kind: "all" }
  | { kind: "pid"; pid: number }
  | { kind: "package"; pids: number[] };

export interface LogFilter {
  /** 精确级别字母；缺省/空 = 不限（含 `?`）。不是最低含以上。 */
  levels?: string[];
  /** 逗号 / 分号 / `|` 分隔多个针，任一忽略大小写精确命中；空 = 不限。无正则。 */
  tag_contains?: string;
  message_contains?: string;
  scope: LogScope;
}

// ===== process =====

export interface ExecOutcome {
  exit_code: number;
  stdout: string;
  stderr: string;
}

// ===== settings =====

export type Theme = "light" | "dark" | "system";

export type Density = "compact" | "comfortable";

export type MirrorProtocol = "usb" | "wifi";

/** 右键策略。`back` = `BACK_OR_SCREEN_ON`（灭屏则点亮，否则返回）。 */
export type MirrorRightClick = "back" | "forward" | "none";

/** 中键策略。`home` = Home。 */
export type MirrorMiddleClick = "home" | "forward" | "none";

/** 墙钟显示形状。终端默认 time_millis；日志默认 datetime_millis。 */
export type TerminalTimeFormat = "time_millis" | "time" | "datetime_millis" | "datetime";

/** 粘贴落点已存在时的策略。两种都不覆盖（ADR-v6-051）。 */
export type PasteConflict = "rename" | "skip";

export interface AppSettings {
  adb_path: string;
  data_root: string;
  devices_auto_refresh: boolean;
  buffer_capacity: number;
  clear_device_on_start: boolean;
  theme: Theme;
  density: Density;
  export_default_path: string;
  export_ask_every_time: boolean;
  log_display_columns: LogDisplayColumns;
  log_time_format: TerminalTimeFormat;
  log_color_scheme: LogColorScheme;
  log_line_layout: LogLineLayout;
  mirror_max_size: number;
  mirror_video_bit_rate: number;
  mirror_max_fps: number;
  mirror_protocol: MirrorProtocol;
  mirror_force_forward: boolean;
  mirror_openh264: boolean;
  /** 右键策略：`back` 默认 / `forward` / `none`。 */
  mirror_right_click: MirrorRightClick;
  /** 中键策略：`home` 默认 / `forward` / `none`。 */
  mirror_middle_click: MirrorMiddleClick;
  /** 设备 → 本机文本剪贴板同步（默认开）。 */
  mirror_clipboard_sync: boolean;
  /** 投屏编辑快捷键（Ctrl+Z/Y/A/C/X、Ctrl+Shift+Z…；舞台焦点态；默认开）。 */
  mirror_shortcuts: boolean;
  terminal_prepend_adb: boolean;
  files_drop_into_folder: boolean;
  /** 粘贴落点已存在时的策略。两种都不覆盖。 */
  files_paste_conflict: PasteConflict;
  terminal_time_format: TerminalTimeFormat;
  terminal_library_expand: LibraryExpand;
}

/** 日志清单元数据列开关；消息列始终显示。默认对齐官方 STANDARD。 */
export interface LogDisplayColumns {
  ts: boolean;
  uid: boolean;
  pid: boolean;
  tid: boolean;
  tag: boolean;
  app: boolean;
  level: boolean;
}

export type SettingKey =
  | "adb_path"
  | "data_root"
  | "devices_auto_refresh"
  | "buffer_capacity"
  | "clear_device_on_start"
  | "theme"
  | "density"
  | "export_default_path"
  | "export_ask_every_time"
  | "log_display_columns"
  | "log_time_format"
  | "log_color_scheme"
  | "log_line_layout"
  | "mirror_max_size"
  | "mirror_video_bit_rate"
  | "mirror_max_fps"
  | "mirror_protocol"
  | "mirror_force_forward"
  | "mirror_openh264"
  | "mirror_right_click"
  | "mirror_middle_click"
  | "mirror_clipboard_sync"
  | "mirror_shortcuts"
  | "terminal_prepend_adb"
  | "files_drop_into_folder"
  | "files_paste_conflict"
  | "terminal_time_format"
  | "terminal_library_expand";

/** `settings.set` 单键值类型：按键映射到 `AppSettings` 对应字段类型。
 * `SettingKey` 成员与 `AppSettings` 字段一一同名，故索引映射即精确值类型。
 * 例：`SettingValue<"theme"> = Theme`、`SettingValue<"buffer_capacity"> = number`。
 */
export type SettingValue<K extends SettingKey> = AppSettings[K];

/**
 * 设置键名常量表。由 `SettingKey` 派生并用 `satisfies` 锁死：
 * 少一个键、拼错一个键、多一个键都在编译期失败。
 * 模块只引用本常量，禁止再写 `"buffer_capacity"` 之类字面量。
 */
export const SETTING_KEYS = {
  adb_path: "adb_path",
  data_root: "data_root",
  devices_auto_refresh: "devices_auto_refresh",
  buffer_capacity: "buffer_capacity",
  clear_device_on_start: "clear_device_on_start",
  theme: "theme",
  density: "density",
  export_default_path: "export_default_path",
  export_ask_every_time: "export_ask_every_time",
  log_display_columns: "log_display_columns",
  log_time_format: "log_time_format",
  log_color_scheme: "log_color_scheme",
  log_line_layout: "log_line_layout",
  mirror_max_size: "mirror_max_size",
  mirror_video_bit_rate: "mirror_video_bit_rate",
  mirror_max_fps: "mirror_max_fps",
  mirror_protocol: "mirror_protocol",
  mirror_force_forward: "mirror_force_forward",
  mirror_openh264: "mirror_openh264",
  mirror_right_click: "mirror_right_click",
  mirror_middle_click: "mirror_middle_click",
  mirror_clipboard_sync: "mirror_clipboard_sync",
  mirror_shortcuts: "mirror_shortcuts",
  terminal_prepend_adb: "terminal_prepend_adb",
  files_drop_into_folder: "files_drop_into_folder",
  files_paste_conflict: "files_paste_conflict",
  terminal_time_format: "terminal_time_format",
  terminal_library_expand: "terminal_library_expand",
} as const satisfies { readonly [K in SettingKey]: K };

/** 应用身份（`system.info.identity`；常量见 `identity.ts`）。 */
export interface AppIdentity {
  name: string;
  display_name: string;
  identifier: string;
  version: string;
  description: string;
  copyright: string;
}

/** 解析后的绝对路径目录（`system.info.paths`）。 */
export interface AppPathCatalog {
  local_root: string;
  install_dir: string;
  executable: string;
  config_dir: string;
  settings_file: string;
  logs_dir: string;
  data_root: string;
  cache_dir: string;
  webview_dir: string;
  update_cache_dir: string;
  adb_tools_dir: string;
  library_file: string;
  exports_dir: string;
  drag_out_dir: string;
  /** 文件页剪贴板会话目录。 */
  clipboard_dir: string;
}

/** `system.info`：关于 / 诊断。 */
export interface SystemInfo {
  identity: AppIdentity;
  paths: AppPathCatalog;
  adb_path: string;
  settings: AppSettings;
  os: string;
}

// ===== transfer =====

export type Direction = "push" | "pull";
export type TransferState = "running" | "done" | "failed" | "cancelled";

/** 传输失败分类。只带 kind + 路径/serial；禁止用户句子。 */
export type TransferFault =
  | { kind: "path"; path: string }
  | { kind: "not_absolute"; path: string }
  | { kind: "traversal"; path: string }
  | { kind: "invalid_name"; detail: string }
  | { kind: "outside_root"; path: string }
  | { kind: "remote_not_found"; path: string }
  | { kind: "not_a_directory"; path: string }
  | { kind: "permission_denied"; path: string }
  | { kind: "read_only"; path: string }
  | { kind: "already_exists"; path: string }
  | { kind: "remote_failed"; path: string }
  | { kind: "readlink_unparseable"; path: string }
  | { kind: "local_not_found"; path: string }
  | { kind: "local"; path: string }
  | { kind: "device_offline"; serial: string }
  | { kind: "timeout" }
  | { kind: "io" }
  | { kind: "truncated" }
  | { kind: "pump_panic" }
  | { kind: "shell_no_stdin" }
  | { kind: "shell_no_stdout" }
  | { kind: "shell_handshake" }
  | { kind: "shell_ended" }
  | { kind: "shell_exec" }
  | { kind: "tool_unavailable" }
  | { kind: "progress_join" }
  | { kind: "tree_limit"; limit: number }
  | { kind: "tree_depth"; depth: number };

export interface TransferProgress {
  id: number;
  direction: Direction;
  bytes: number;
  total?: number;
  state: TransferState;
  fault?: TransferFault;
  name?: string;
}

export interface BrowseAttach {
  serial: string;
  generation: number;
  adopted: boolean;
}

export type EntryKind = "dir" | "file" | "symlink" | "other";

export interface RemoteEntry {
  name: string;
  kind: EntryKind;
  size: number;
  permission: string;
  link_target?: string;
  /** 修改时间（`YYYY-MM-DD HH:mm:ss`；`ls -lla` 规范化后） */
  mtime?: string;
}

// ===== preview =====

export type PreviewKind = "text" | "image" | "audio" | "video" | "unsupported";
export type PreviewTextFormat = "plain" | "code" | "markdown" | "html" | "xml";
export type PreviewState = "queued" | "running" | "ready" | "unsupported" | "failed" | "cancelled";
export type PreviewFault =
  | { kind: "not_attached" }
  | { kind: "remote_not_found" }
  | { kind: "not_a_file" }
  | { kind: "permission_denied" }
  | { kind: "too_large"; limit: number }
  | { kind: "unsupported" }
  | { kind: "device_offline"; serial: string }
  | { kind: "timeout" }
  | { kind: "io" }
  | { kind: "cancelled" }
  | { kind: "cache" }
  | { kind: "encoding" }
  | { kind: "internal" };

export interface PreviewRequest {
  serial: string;
  generation: number;
  path: string;
}

export interface PreviewTicket {
  id: number;
  serial: string;
  generation: number;
}

export interface PreviewProgress {
  id: number;
  serial: string;
  generation: number;
  state: PreviewState;
  preview_kind?: PreviewKind;
  bytes: number;
  total?: number;
  fault?: PreviewFault;
}

export interface PreviewDescriptor {
  id: number;
  name: string;
  kind: PreviewKind;
  mime?: string;
  size: number;
  text_format?: PreviewTextFormat;
  text?: string;
  truncated: boolean;
  /** 仅为应用预览缓存路径，先转换成 asset URL 再交给媒体元素。 */
  asset_path?: string;
}

/** 文件预览的跨模块上下文。文件页只负责组装，预览面板与弹窗只消费这个 DTO。 */
export interface PreviewContext {
  serial: string;
  generation: number;
  path: string;
  entry: {
    name: string;
    kind: EntryKind;
    size: number;
    permission: string;
    mtime: string;
  };
}

// ===== clipboard（ADR-v6-051）=====

/** 一次复制/剪切的一条。清单里已有这些字段，不再 ls。 */
export interface ClipboardItem {
  /** 设备绝对路径。 */
  remote: string;
  /** 末段名。私有格式与纯文本都用它。 */
  name: string;
  kind: EntryKind;
  /** 文件字节数；目录为 0。 */
  size: number;
}

export type ClipboardMode = "copy" | "cut";

export interface ClipboardWriteRequest {
  serial: string;
  /** 服务目录描述符树（`list_tree` 走浏览会话）。 */
  generation: number;
  mode: ClipboardMode;
  items: ClipboardItem[];
}

/** 本次写进剪贴板的格式。 */
export type ClipboardFormat =
  | "preferred_drop_effect"
  | "file_group_descriptor"
  | "file_contents"
  | "host_file_urls"
  | "file_drop"
  | "plain_text"
  | "device_list";

export interface ClipboardWriteResult {
  formats: ClipboardFormat[];
  /** 目录描述符树仍在后台展开。 */
  expanding: boolean;
  /** 树触顶。只丢系统文件格式，私有格式照写。 */
  tree_fault?: TransferFault;
}

/** 私有格式载荷。应用内粘贴只认这一份，从不枚举目录。 */
export interface ClipboardDeviceSource {
  serial: string;
  generation: number;
  cut: boolean;
  items: ClipboardItem[];
}

/** `clipboard.read` 结果：只元数据，不回字节。 */
export interface ClipboardSnapshot {
  device?: ClipboardDeviceSource;
  /** 本机绝对路径（`CF_HDROP` / `NSPasteboardTypeFileURL`）。 */
  host_paths: string[];
  /** 纯文本原文。 */
  text?: string;
}

/** `clipboard.paste` 请求。冲突策略与 `generation` 都不在这里。 */
export interface ClipboardPasteRequest {
  serial: string;
  /** 落点目录（设备绝对路径）。 */
  dest_dir: string;
}

/** 粘贴路由。壳按「私有格式 > 本机文件 > 文本」判定。 */
export type PasteRoute = "device_copy" | "device_move" | "host_relay" | "host_push" | "empty";

export interface ClipboardPasteTicket {
  job_id: number;
  route: PasteRoute;
  /** 计划处理条数（`empty` 为 0）。 */
  planned: number;
}

export interface PasteSkip {
  name: string;
  fault: TransferFault;
}

export type PasteState = "running" | "done" | "failed" | "cancelled";

/** `clipboard/paste` 事件负载。终态必达。 */
export interface PasteProgress {
  job_id: number;
  state: PasteState;
  done: number;
  planned: number;
  skipped?: PasteSkip[];
}

// ===== commands DTO =====

export interface AdbExecRequest {
  serial: string;
  argv: string[];
  timeout_ms?: number;
}

export interface ExportRequest {
  snapshot_id?: number;
  serial: string;
  from_seq: number;
  filter: LogFilter;
  path?: string;
}

export interface ExportResult {
  path: string;
  lines: number;
}

export interface PathOpRequest {
  serial: string;
  path: string;
}

/** `files.rename`：只给新条目名，落点由 core 拼在同目录，不是跨目录移动。 */
export interface RenameRequest {
  serial: string;
  path: string;
  name: string;
}

export interface TransferRequest {
  serial: string;
  local: string;
  remote: string;
  expected_bytes?: number;
}

export interface DragOutItem {
  remote: string;
  is_dir: boolean;
  size: number;
}

export interface DragOutRequest {
  serial: string;
  generation: number;
  items: DragOutItem[];
}

export interface GroupRunRequest {
  group_id: string;
  serials: string[];
}

/** `terminal.eval`：按命令库 id 填充并多设备并行。 */
export interface TerminalEvalRequest {
  command_id: string;
  values: string[];
  serials: string[];
}

/** `terminal.exec`：自定义命令行，多设备并行。 */
export interface TerminalExecRequest {
  command: string;
  serials: string[];
}

/** 单台设备的 `terminal.eval` / `terminal.exec` 结果。 */
export interface SerialEvalResult {
  serial: string;
  ok: boolean;
  message: string;
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
}

/** `terminal.eval` 单台原始输出（不含 serial）。`ok` 仅反映退出码。 */
export interface EvalResult {
  ok: boolean;
  message: string;
  exit_code: number;
  stdout: string;
  stderr: string;
  /** 执行用时（毫秒） */
  duration_ms: number;
}

export interface CommandParamDto {
  index: number;
  description: string;
}

export interface CommandDto {
  id: string;
  name: string;
  template: string;
  /** `{n}` 的说明；缺省空。 */
  params?: CommandParamDto[];
}

export interface CommandStepDto {
  template: string;
  /** 本步 `{n}` 的说明；缺省空。 */
  params?: CommandParamDto[];
}

export interface CommandBlockDto {
  id: string;
  name: string;
  gap_ms: number;
  steps: CommandStepDto[];
}

export type LibraryEntryKind = "command" | "block";

export type LibraryEntryDto =
  | ({ kind: Extract<LibraryEntryKind, "command"> } & CommandDto)
  | ({ kind: Extract<LibraryEntryKind, "block"> } & CommandBlockDto);

export interface CommandGroupDto {
  id: string;
  name: string;
  entries: LibraryEntryDto[];
}

/** `block.run` 请求。 */
export interface BlockRunRequest {
  block_id: string;
  values: string[];
  serials: string[];
}

export interface CommandLibraryDto {
  schema_version: number;
  groups: CommandGroupDto[];
}

/** 导入预览：相对当前库。 */
export type ImportPresence = "new" | "existing";

export interface ImportEntryPreviewDto {
  id: string;
  name: string;
  kind: LibraryEntryKind;
  presence: ImportPresence;
}

export interface ImportGroupPreviewDto {
  id: string;
  name: string;
  presence: ImportPresence;
  entries: ImportEntryPreviewDto[];
}

/** `commandlib.preview` 响应。不含 template。 */
export interface ImportPreviewDto {
  groups: ImportGroupPreviewDto[];
}

/** `update.check` 响应。 */
export interface RemoteUpdate {
  has_new_version: boolean;
  version: string;
  description: string;
  installer_url: string | null;
  installer_name: string;
  page_url: string;
  sha256: string;
  size_bytes: number;
}

/** `update.download` 请求。 */
export interface UpdateDownloadRequest {
  url: string;
  sha256: string;
  size_bytes: number;
  version: string;
}

/** `update.download` 响应（invoke 立即返回；路径经 progress.ready）。 */
export type UpdateDownloadAccepted = Record<string, never>;

/** `update/progress` 阶段。 */
export type UpdateStage = "downloading" | "verifying" | "ready" | "applying" | "failed";

/** `update/progress` 负载。 */
export interface UpdateProgress {
  version: string;
  stage: UpdateStage;
  received_bytes: number;
  total_bytes: number;
  /** ready 时已校验安装包路径 */
  installer_path?: string;
  /** failed 时为 ipc_update 的结果 */
  error?: IpcError;
}

/** `update.info` 响应（不含密钥）。 */
export interface UpdateChannelInfo {
  remote: string;
  page_url: string;
}

// ===== mirror =====

export type MirrorSessionState = "starting" | "live" | "stopped" | "failed";

/** 壳内呈现绑定。与会话 phase 并列。 */
export type PresentBindState = "idle" | "failed" | "loading" | "video" | "paused";
export type PresentHoleAction = "none" | "download_openh264";

export interface MirrorSessionSnapshot {
  serial: string;
  generation: number;
  phase: MirrorSessionState;
  width: number;
  height: number;
  codec: string;
  control: boolean;
  has_frame: boolean;
  painted_fps: number;
  paused: boolean;
  fullscreen: boolean;
  error?: string | null;
  present_bind?: PresentBindState;
  hole_title?: string;
  hole_body?: string;
  present_action?: PresentHoleAction;
}

export interface MirrorStart {
  serial: string;
  generation: number;
  adopted: boolean;
}

export interface MirrorStartRequest {
  serial: string;
  control: boolean;
  connection: string;
  session_quality_touched: boolean;
}

export type MirrorPointerPhase = "down" | "move" | "up" | "cancel";

/** 鼠标按钮语义（不含 Android 位值；位值只在 core）。 */
export type MirrorPointerButton = "primary" | "secondary" | "middle" | "fourth" | "fifth";

/** 键盘修饰位（DOM 语义）。 */
export interface MirrorKeyMeta {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  meta: boolean;
}

/** 设备栏语义键。映射 keycode 只在 core。 */
export type MirrorDeviceKey =
  | "back"
  | "home"
  | "app_switch"
  | "volume_up"
  | "volume_down"
  | "power"
  | "brightness_up"
  | "brightness_down";

/** 非按键设备命令。`BACK_OR_SCREEN_ON` 不在此列（由右键映射）。 */
export type MirrorDeviceCommand =
  | { kind: "display_power"; on: boolean }
  | { kind: "expand_notification" }
  | { kind: "expand_settings" }
  | { kind: "collapse_panels" }
  | { kind: "rotate_device" }
  | { kind: "clipboard_copy" }
  | { kind: "clipboard_cut" };

/** 语义输入事件（`mirror.input` 的唯一词汇）。 */
export type MirrorInputEvent =
  | { kind: "pointer"; phase: MirrorPointerPhase; button: MirrorPointerButton; x: number; y: number; shift: boolean }
  | { kind: "wheel"; x: number; y: number; h: number; v: number }
  | { kind: "key"; code: string; down: boolean; repeat: boolean; meta: MirrorKeyMeta }
  | { kind: "text"; text: string }
  | { kind: "device_key"; key: MirrorDeviceKey }
  | { kind: "device_command"; command: MirrorDeviceCommand };

/** `mirror.input` 请求：一帧一包，唯一输入入口。 */
export interface MirrorInputBatch {
  serial: string;
  /** UI 已知的会话世代；`0` 或与壳不符 → 整批丢弃。 */
  generation: number;
  events: MirrorInputEvent[];
}

/** v7：剪贴板内容种类（一个内容可以多种表示，`kinds` 不是互斥枚举）。 */
export type ClipKind = "text" | "html" | "image" | "files" | "uri";

/** v7：剪贴板摘要（无正文）——UI 只拿它决定菜单里显示哪些意图。 */
export interface ClipSummary {
  kinds: ClipKind[];
  total_bytes: number;
  file_count: number;
  truncated: boolean;
}

/** v7：投屏粘贴意图。UI 只发意图，不发「先 A 再 B」。 */
export type PasteIntent =
  | "auto"
  | "text"
  | "files"
  | "image"
  | "paste_and_send"
  | "clipboard_only";

export interface MirrorPasteRequest {
  serial: string;
  generation: number;
  intent: PasteIntent;
}

/** v7：`mirror.paste` 的结果（无正文）。`refusal` 是可解释的拒绝枚举。 */
export interface MirrorPasteOutcome {
  ok: boolean;
  kind?: ClipKind;
  chars: number;
  truncated: boolean;
  refusal?: "empty" | "control_off" | "no_route" | "too_large" | "no_file_stage" | "unsupported";
  note?: string;
}

/** 舞台内容模式（壳 chrome 仍用）。文案与色值在壳 chrome，不进 layout。 */
export type MirrorStageMode = "empty" | "loading" | "paused" | "video";

/** 可用区相对主窗客户区的物理像素矩形（`mirror.layout`）。占用与 chrome 不在本 DTO。 */
export interface MirrorLayout {
  serial: string;
  x: number;
  y: number;
  width: number;
  height: number;
  visible: boolean;
  /** `window.devicePixelRatio` */
  dpr: number;
  fullscreen: boolean;
  paused: boolean;
  control: boolean;
  has_device: boolean;
  failed: boolean;
  error: string;
  /** HWND chrome / letterbox 跟工作台 `data-theme`，不是设备夜览。 */
  dark: boolean;
}

/** 壳内截图落盘（`mirror.screenshot`）。 */
export interface MirrorScreenshotRequest {
  serial: string;
  path: string;
}

// ===== events =====

export interface TaskInfo {
  id: number;
  name: string;
  active: boolean;
  /** 悬停明细（状态栏 title 提示） */
  detail?: string;
  /** 组/块运行号；传输/采集/更新缺省 */
  run_id?: number;
}

export interface GroupProgress {
  run_id: number;
  serial: string;
  /** 命令名。空串表示没有名字。 */
  name: string;
  template: string;
  ok: boolean;
  /** 原始输出。空串表示没有正文。 */
  message: string;
  /** 单命令用时（毫秒） */
  duration_ms: number;
}

/** core → UI 统一事件负载（kind = AppEvent 内部 tag，camelCase）。 */
export type AppEvent =
  | { kind: "devicesChanged"; devices: DeviceInfo[] }
  | { kind: "deviceOffline"; serial: string }
  | { kind: "deviceStatus"; status: DeviceStatus }
  | ({ kind: "logAppended" } & LogAppended)
  | ({ kind: "processIndex" } & ProcessIndexSnapshot)
  | { kind: "captureState"; serial: string; generation: number; state: CaptureState }
  | { kind: "transferProgress" } & TransferProgress
  | { kind: "groupProgress" } & GroupProgress
  | { kind: "taskSummary"; tasks: TaskInfo[] }
  | { kind: "settingsChanged"; key: SettingKey; settings: AppSettings }
  | {
      kind: "mirrorState";
      serial: string;
      generation: number;
      state: MirrorSessionState;
      width: number;
      height: number;
      codec: string;
      control: boolean;
      error?: string;
      hole_title?: string;
      hole_body?: string;
    }
  | {
      kind: "mirrorPresent";
      serial: string;
      bind: PresentBindState;
      hole_title: string;
      hole_body: string;
      present_action?: PresentHoleAction;
    }
  | { kind: "mirrorPainted"; serial: string; generation: number; painted_fps: number }
  | {
      kind: "mirrorClipboard";
      serial: string;
      direction: MirrorClipboardDirection;
      chars: number;
      ok: boolean;
      truncated: boolean;
    }
  | { kind: "updateProgress" } & UpdateProgress
  | { kind: "previewProgress" } & PreviewProgress;

/** 文本剪贴板同步方向（与 yohu-protocol::ClipboardDirection 一致）。 */
export type MirrorClipboardDirection = "device_to_host" | "host_to_device";

/** 事件名常量（与 yohu-protocol::event_names 一致）。 */
export const EVENT_NAMES = {
  devicesChanged: "devices/changed",
  deviceOffline: "device/offline",
  deviceStatus: "device/status",
  logAppended: "log/appended",
  processIndex: "log/processIndex",
  captureState: "log/captureState",
  transferProgress: "transfer/progress",
  groupProgress: "group/progress",
  taskSummary: "task/summary",
  settingsChanged: "settings/changed",
  mirrorState: "mirror/state",
  mirrorPresent: "mirror/present",
  mirrorPainted: "mirror/painted",
  mirrorClipboard: "mirror/clipboard",
  updateProgress: "update/progress",
  previewProgress: "preview/progress",
} as const;

// ===== error =====

export type IpcErrorCode =
  | "invalid_args"
  | "device_offline"
  | "unauthorized"
  | "adb_error"
  | "not_found"
  | "cancelled"
  | "internal"
  | "clipboard_busy"
  | "clipboard_empty"
  | "clipboard_too_long"
  | "clipboard_unsupported";

export interface IpcError {
  code: IpcErrorCode;
  message: string;
}
