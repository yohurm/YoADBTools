/**
 * @yohu/api — 类型化 invoke 命令封装（与 app/yohu-adbtools/src/commands/* 一一对应）。
 *
 * 命令名是架构文档的点分名（`device.refresh`）。必须用 `cargo tauri build` 打包：
 * Rust 侧 `#[tauri::command(rename = "device.refresh")]` 只在 tauri-cli 生产构建中生效；
 * 裸 `cargo build --release` 仍注册函数名，不能用来验收桌面 IPC。
 */

import { invoke } from "@tauri-apps/api/core";

import type {
  AdbExecRequest,
  AppSettings,
  CaptureStart,
  CaptureStatus,
  BlockRunRequest,
  BrowseAttach,
  CommandLibraryDto,
  DeviceInfo,
  DeviceStatus,
  TaskInfo,
  MirrorSessionSnapshot,
  ExecOutcome,
  ExportRequest,
  ExportResult,
  GroupRunRequest,
  ImportPreviewDto,
  LogQueryPage,
  LogQueryRequest,
  LogRangeRequest,
  PathOpRequest,
  ProcessEntry,
  RemoteEntry,
  RenameRequest,
  SerialEvalResult,
  SettingKey,
  SettingValue,
  SystemInfo,
  TerminalEvalRequest,
  TerminalExecRequest,
  TransferRequest,
  DragOutRequest,
  RemoteUpdate,
  UpdateChannelInfo,
  UpdateDownloadRequest,
  UpdateDownloadAccepted,
  MirrorStart,
  MirrorStartRequest,
  MirrorInputBatch,
  MirrorLayout,
  MirrorScreenshotRequest,
  ClipboardWriteRequest,
  ClipboardWriteResult,
  ClipboardSnapshot,
  ClipboardPasteRequest,
  ClipboardPasteTicket,
  PreviewDescriptor,
  PreviewRequest,
  PreviewTicket,
} from "./types";

// ===== device =====

export const deviceList = () => invoke<DeviceInfo[]>("device.list");

export const deviceRefresh = () => invoke<DeviceInfo[]>("device.refresh");

export const deviceStatus = (serial?: string) =>
  invoke<DeviceStatus[]>("device.status", serial ? { serial } : {});

export const deviceSetNightMode = (serial: string, night: boolean) =>
  invoke<DeviceStatus>("device.setNightMode", { serial, night });

export const taskList = () => invoke<TaskInfo[]>("task.list");

// ===== adb =====

export const adbExec = (req: AdbExecRequest) => invoke<ExecOutcome>("adb.exec", { req });

// ===== terminal =====

export const terminalEval = (req: TerminalEvalRequest) =>
  invoke<SerialEvalResult[]>("terminal.eval", { req });

export const terminalExec = (req: TerminalExecRequest) =>
  invoke<SerialEvalResult[]>("terminal.exec", { req });

export const groupRun = (req: GroupRunRequest) => invoke<number>("group.run", { req });

export const blockRun = (req: BlockRunRequest) => invoke<number>("block.run", { req });

export const groupCancel = (runId: number) => invoke<void>("group.cancel", { runId });

// ===== command library =====

export const commandlibLoad = () => invoke<CommandLibraryDto>("commandlib.load");

export const commandlibSave = (dto: CommandLibraryDto) =>
  invoke<void>("commandlib.save", { dto });

export const commandlibPreview = (paths: string[]) =>
  invoke<ImportPreviewDto>("commandlib.preview", { paths });

export const commandlibApply = (paths: string[], entryIds: string[]) =>
  invoke<CommandLibraryDto>("commandlib.apply", { paths, entryIds });

// ===== files =====

export const filesList = (serial: string, path: string, generation: number) =>
  invoke<RemoteEntry[]>("files.list", { serial, path, generation });

export const filesSessionAttach = (serial: string) =>
  invoke<BrowseAttach>("files.session.attach", { serial });

export const filesSessionDetach = (serial: string, generation: number) =>
  invoke<void>("files.session.detach", { serial, generation });

export const filesPush = (req: TransferRequest) => invoke<number>("files.push", { req });

export const filesPull = (req: TransferRequest) => invoke<number>("files.pull", { req });

export const filesCancel = (id: number) => invoke<void>("files.cancel", { id });

export const filesDelete = (req: PathOpRequest) => invoke<void>("files.delete", { req });

export const filesMkdir = (req: PathOpRequest) => invoke<void>("files.mkdir", { req });

export const filesCreate = (req: PathOpRequest) => invoke<void>("files.create", { req });

export const filesRename = (req: RenameRequest) => invoke<void>("files.rename", { req });

export const filesDragOut = (req: DragOutRequest) => invoke<void>("files.dragOut", { req });

export const filesPreviewOpen = (req: PreviewRequest) =>
  invoke<PreviewTicket>("files.preview.open", { req });

export const filesPreviewGet = (id: number) =>
  invoke<PreviewDescriptor>("files.preview.get", { id });

export const filesPreviewCancel = (id: number) =>
  invoke<void>("files.preview.cancel", { id });

export const filesPreviewOpenExternal = (id: number) =>
  invoke<void>("files.preview.openExternal", { id });

export const filesPreviewClear = (id: number) =>
  invoke<void>("files.preview.clear", { id });

// ===== clipboard（ADR-v6-051）=====

export const clipboardWrite = (req: ClipboardWriteRequest) =>
  invoke<ClipboardWriteResult>("clipboard.write", { req });

export const clipboardRead = () => invoke<ClipboardSnapshot>("clipboard.read");

export const clipboardPaste = (req: ClipboardPasteRequest) =>
  invoke<ClipboardPasteTicket>("clipboard.paste", { req });

export const clipboardCancel = (jobId: number) =>
  invoke<void>("clipboard.cancel", { jobId });

// ===== log =====

export const logCaptureStart = (serial: string) =>
  invoke<CaptureStart>("log.capture.start", { serial });

export const logCaptureStop = (serial: string) =>
  invoke<void>("log.capture.stop", { serial });

export const logCaptureStatus = (serial: string) =>
  invoke<CaptureStatus>("log.capture.status", { serial });

export const logClearDevice = (serial: string) =>
  invoke<void>("log.clearDevice", { serial });

export const logRange = (req: LogRangeRequest) => invoke<ArrayBuffer>("log.range", { req });

/** core 侧过滤分页（ADR-v6-050）。 */
export const logFreeze = (serial: string) => invoke<number | null>("log.freeze", { serial });
export const logRelease = (snapshotId: number) => invoke<void>("log.release", { snapshotId });
export const logQuery = (req: LogQueryRequest) => invoke<LogQueryPage>("log.query", { req });


export const logExport = (req: ExportRequest) => invoke<ExportResult>("log.export", { req });

export const logProcessSnapshot = (serial: string) =>
  invoke<ProcessEntry[]>("log.processSnapshot", { serial });

export const logPackageSnapshot = (serial: string) =>
  invoke<string[]>("log.packageSnapshot", { serial });

// ===== mirror =====

export const mirrorStart = (req: MirrorStartRequest) =>
  invoke<MirrorStart>("mirror.start", { req });

export const mirrorStop = (serial: string) => invoke<void>("mirror.stop", { serial });

/** 唯一输入入口（ADR-v6-052）：一帧一包，语义事件由壳翻译成控制字节。 */
export const mirrorInput = (req: MirrorInputBatch) => invoke<void>("mirror.input", { req });

export const mirrorCloseControl = (serial: string) =>
  invoke<void>("mirror.closeControl", { serial });

/** 工作台在模块身份变化时开关舞台。`dark` 是当时已解析主题；回放上次 avail 时用它盖住缓存里的铬色。未激活时 `mirror.layout` 不得建 HWND。 */
export const mirrorPresentSetActive = (active: boolean, dark: boolean) =>
  invoke<void>("mirror.present.setActive", { active, dark });

export const mirrorLayout = (req: MirrorLayout) => invoke<void>("mirror.layout", { req });

/** 当前投屏投影。hydrate 读一次。 */
export const mirrorSession = () => invoke<MirrorSessionSnapshot[]>("mirror.session");

/**
 * 指定文本 → 设备：同一条 `SET_CLIPBOARD(paste=false)` + `Ctrl+V`，但不读本机剪贴板。
 *
 * 非 ASCII（CJK / emoji）走这条：`INJECT_TEXT` 送不了这些字形，
 * 而读本机剪贴板会粘出上一次复制的东西。
 */
export const mirrorClipboardSend = (serial: string, generation: number, text: string) =>
  invoke<import("./types").MirrorPasteOutcome>("mirror.clipboard.send", { serial, generation, text });

/** v7 唯一粘贴入口：意图 → 壳 plan_paste → 执行。 */
export const mirrorPaste = (serial: string, generation: number, intent: import("./types").PasteIntent) =>
  invoke<import("./types").MirrorPasteOutcome>("mirror.paste", { req: { serial, generation, intent } });

/** v7 剪贴板摘要（无正文）：菜单据此显示 Text/Files/Image 意图。 */
export const mirrorClipboardPeek = () => invoke<import("./types").ClipSummary>("mirror.clipboard.peek");

export const mirrorScreenshot = (req: MirrorScreenshotRequest) =>
  invoke<void>("mirror.screenshot", { req });

export interface Openh264Status {
  ready: boolean;
}

/** 数据目录里是否已经有单独下载的 OpenH264。不会发网络请求。 */
export const mirrorOpenh264Status = () =>
  invoke<Openh264Status>("mirror.openh264.status");

/** 用户点击后从 Cisco 下载 OpenH264。成功不启动投屏。 */
export const mirrorOpenh264Acquire = () =>
  invoke<Openh264Status>("mirror.openh264.acquire");

// ===== settings =====

/** 返回全量快照。壳 settingsStore.set 回写后经会话 settings 注入模块。 */
export const settingsSet = <K extends SettingKey>(key: K, value: SettingValue<K>) =>
  invoke<AppSettings>("settings.set", { key, value });

// ===== system =====

export const systemInfo = () => invoke<SystemInfo>("system.info");

export const systemOpenPath = (path: string) => invoke<void>("system.openPath", { path });

export const systemReportError = (message: string) =>
  invoke<void>("system.reportError", { message });

export const systemLog = (level: string, module: string, message: string) =>
  invoke<void>("system.log", { level, module, message });

// ===== update =====

export const updateCheck = () => invoke<RemoteUpdate>("update.check");

export const updateInfo = () => invoke<UpdateChannelInfo>("update.info");

export const updateDownload = (request: UpdateDownloadRequest) =>
  invoke<UpdateDownloadAccepted>("update.download", { request });

export const updateInstall = (path: string) => invoke<void>("update.install", { path });

export const updateCancel = () => invoke<void>("update.cancel");

export const updateOpen = (url: string) => invoke<void>("update.open", { url });
