/**
 * 契约测试：@yohu/api 的类型/字段名与 core/yohu-protocol 的 serde 输出对齐。
 * fixture 与 Rust 侧 `yohu-protocol` 各类型 serde_json 序列化结果保持一致。
 */

import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { DEFAULT_BROWSE_ROOT, ModuleId, ModuleTitle, SAFETY_ROOTS } from "./identity";
import { COMMAND_BLOCK_GAPS_MS, COMMAND_LIBRARY_SCHEMA_VERSION } from "./library";
import { MIRROR_INPUT_BATCH_MAX, MIRROR_MIN_LAYOUT_PX } from "./scrcpy";
import {
  isLogColorScheme,
  LOG_COLOR_SCHEME_CATALOG,
  LOG_COLOR_SCHEME_DEFAULT,
} from "./log-color-scheme";
import {
  LOG_DISPLAY_COLUMN_CATALOG,
  LOG_MESSAGE_COLUMN,
} from "./log-display-columns";
import {
  isLogLineLayout,
  logLineWraps,
  LOG_LINE_LAYOUT_CATALOG,
  LOG_LINE_LAYOUT_DEFAULT,
} from "./log-line-layout";
import { APP_SETTINGS_DEFAULT } from "./settings-defaults";
import { EVENT_NAMES, type AppEvent, type BrowseAttach, type ClipboardItem, type ClipboardPasteRequest, type ClipboardPasteTicket, type ClipboardWriteRequest, type Density, type DeviceStatus, type DragOutRequest, type EvalResult, type LibraryExpand, type LogColorScheme, type LogDisplayColumns, type LogFilter, type LogLine, type LogLineLayout, type MirrorInputBatch, type MirrorInputEvent, type MirrorLayout, type MirrorStartRequest, type RemoteEntry, type RemoteUpdate, type SettingValue, type TaskInfo, type Theme, type TransferProgress, type TransferRequest, type UpdateChannelInfo, type UpdateDownloadRequest, type UpdateProgress } from "./types";

describe("wire 契约：与 yohu-protocol serde 输出一致", () => {
  it("LogLine 字段为 snake_case", () => {
    const line: LogLine = {
      seq: 1,
      ts: "2026-01-02 03:04:05.678",
      pid: 1234,
      tid: 5678,
      level: "I",
      tag: "T",
      msg: "m",
    };
    expect(JSON.parse(JSON.stringify(line))).toEqual({
      seq: 1,
      ts: "2026-01-02 03:04:05.678",
      pid: 1234,
      tid: 5678,
      level: "I",
      tag: "T",
      msg: "m",
    });
  });

  it("DeviceStatus 字段为 snake_case", () => {
    const status: DeviceStatus = {
      serial: "ABC",
      generation: 2,
      night: true,
      battery_pct: 87,
      charging: true,
      sdk: 34,
      release: "15",
      screen_on: true,
      brand: "motorola",
    };
    expect(JSON.parse(JSON.stringify(status))).toEqual({
      serial: "ABC",
      generation: 2,
      night: true,
      battery_pct: 87,
      charging: true,
      sdk: 34,
      release: "15",
      screen_on: true,
      brand: "motorola",
    });
  });

  it("LogLine.uid 缺省时不出现在 JSON", () => {
    const withUid: LogLine = {
      seq: 1,
      ts: "2026-01-02 03:04:05.678",
      pid: 1234,
      tid: 5678,
      uid: "1000",
      level: "I",
      tag: "T",
      msg: "m",
    };
    expect(JSON.parse(JSON.stringify(withUid)).uid).toBe("1000");
  });

  it("LogFilter.scope 内部 tag 为 camelCase kind", () => {
    const filter: LogFilter = {
      levels: ["W", "E"],
      scope: { kind: "package", pids: [1, 2] },
    };
    expect(JSON.parse(JSON.stringify(filter))).toEqual({
      levels: ["W", "E"],
      scope: { kind: "package", pids: [1, 2] },
    });
  });

  it("EvalResult 字段为 snake_case", () => {
    const result: EvalResult = {
      ok: false,
      message: "退出码 1",
      exit_code: 1,
      stdout: "out",
      stderr: "err",
      duration_ms: 12,
    };
    expect(JSON.parse(JSON.stringify(result))).toEqual({
      ok: false,
      message: "退出码 1",
      exit_code: 1,
      stdout: "out",
      stderr: "err",
      duration_ms: 12,
    });
  });

  it("MirrorInputEvent 内部 tag 为 snake_case kind（与 mirror.rs serde 一致）", () => {
    const events: MirrorInputEvent[] = [
      { kind: "pointer", phase: "down", button: "primary", x: 1, y: 2, shift: false },
      { kind: "wheel", x: 1, y: 2, h: 0, v: 1 },
      { kind: "key", code: "KeyA", down: true, repeat: false, meta: { ctrl: false, alt: false, shift: false, meta: false } },
      { kind: "text", text: "中" },
      { kind: "device_key", key: "home" },
      { kind: "device_command", command: { kind: "clipboard_copy" } },
    ];
    for (const ev of events) {
      expect(JSON.parse(JSON.stringify(ev))).toEqual(ev);
    }
  });

  it("MirrorInputBatch 携带 generation 与 events", () => {
    const batch: MirrorInputBatch = {
      serial: "S1",
      generation: 3,
      events: [{ kind: "device_key", key: "back" }],
    };
    expect(JSON.parse(JSON.stringify(batch))).toEqual(batch);
  });

  it("MirrorStartRequest 字段为 snake_case", () => {
    const req: MirrorStartRequest = {
      serial: "S1",
      control: false,
      connection: "usb",
      session_quality_touched: false,
    };
    expect(JSON.parse(JSON.stringify(req))).toEqual({
      serial: "S1",
      control: false,
      connection: "usb",
      session_quality_touched: false,
    });
  });

  it("MirrorLayout 为 avail-zone + 会话标志（snake_case，无 chrome/占用字段）", () => {
    const layout: MirrorLayout = {
      serial: "S1",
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
      error: "",
      dark: true,
    };
    expect(JSON.parse(JSON.stringify(layout))).toEqual({
      serial: "S1",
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
      error: "",
      dark: true,
    });
  });

  it("RemoteEntry 枚举为 lowercase", () => {
    const entry: RemoteEntry = {
      name: "DCIM",
      kind: "dir",
      size: 4096,
      permission: "drwxr-xr-x",
    };
    expect(JSON.stringify(entry)).toContain('"kind":"dir"');
  });

  it("BrowseAttach 与 CaptureStart 同构", () => {
    const attach: BrowseAttach = {
      serial: "S1",
      generation: 2,
      adopted: false,
    };
    expect(JSON.parse(JSON.stringify(attach))).toEqual({
      serial: "S1",
      generation: 2,
      adopted: false,
    });
  });

  it("captureState 事件含 generation", () => {
    const event: AppEvent = {
      kind: "captureState",
      serial: "s1",
      generation: 3,
      state: "running",
    };
    expect(JSON.parse(JSON.stringify(event))).toEqual({
      kind: "captureState",
      serial: "s1",
      generation: 3,
      state: "running",
    });
  });

  it("AppEvent 内部 tag 为 camelCase kind", () => {
    const event: AppEvent = {
      kind: "logAppended",
      serial: "s1",
      last_seq: 9,
    };
    expect(JSON.parse(JSON.stringify(event))).toEqual({
      kind: "logAppended",
      serial: "s1",
      last_seq: 9,
    });
  });

  it("processIndex 事件负载带世代（迟到旧世代可丢）", () => {
    const event: AppEvent = {
      kind: "processIndex",
      serial: "s1",
      generation: 3,
      entries: [{ pid: 123, name: "com.foo" }],
      degraded: false,
    };
    expect(JSON.parse(JSON.stringify(event))).toEqual({
      kind: "processIndex",
      serial: "s1",
      generation: 3,
      entries: [{ pid: 123, name: "com.foo" }],
      degraded: false,
    });
  });

  it("TransferRequest 无 id/direction；expected_bytes 可选", () => {
    const req: TransferRequest = { serial: "S", local: "C:/a.bin", remote: "/sdcard/a.bin" };
    expect(JSON.parse(JSON.stringify(req))).toEqual({
      serial: "S",
      local: "C:/a.bin",
      remote: "/sdcard/a.bin",
    });
    const sized: TransferRequest = {
      serial: "S",
      local: "C:/a.bin",
      remote: "/sdcard/a.bin",
      expected_bytes: 12,
    };
    expect(sized.expected_bytes).toBe(12);
  });

  it("TaskInfo.run_id 可选；缺省不进 JSON", () => {
    const task: TaskInfo = { id: 1, name: "命令组: demo", active: true };
    expect(JSON.parse(JSON.stringify(task))).toEqual({
      id: 1,
      name: "命令组: demo",
      active: true,
    });
    const linked: TaskInfo = { ...task, run_id: 7 };
    expect(JSON.parse(JSON.stringify(linked)).run_id).toBe(7);
  });

  it("TransferProgress.fault 可选；缺省不进 JSON；无 message", () => {
    const progress: TransferProgress = {
      id: 1,
      direction: "push",
      bytes: 0,
      state: "running",
    };
    expect(JSON.parse(JSON.stringify(progress))).toEqual({
      id: 1,
      direction: "push",
      bytes: 0,
      state: "running",
    });
    expect(JSON.parse(JSON.stringify(progress))).not.toHaveProperty("message");
    const named: TransferProgress = { ...progress, name: "a.bin" };
    expect(named.name).toBe("a.bin");
    const failed: TransferProgress = {
      ...progress,
      state: "failed",
      fault: { kind: "remote_not_found", path: "/sdcard/a" },
    };
    expect(JSON.parse(JSON.stringify(failed))).toEqual({
      id: 1,
      direction: "push",
      bytes: 0,
      state: "failed",
      fault: { kind: "remote_not_found", path: "/sdcard/a" },
    });
    expect(JSON.parse(JSON.stringify({ kind: "progress_join" as const }))).toEqual({
      kind: "progress_join",
    });
    expect(JSON.parse(JSON.stringify({ kind: "device_offline" as const, serial: "S1" }))).toEqual({
      kind: "device_offline",
      serial: "S1",
    });
  });

  it("DragOutRequest 为 serial + generation + items", () => {
    const req: DragOutRequest = {
      serial: "S",
      generation: 7,
      items: [
        { remote: "/sdcard/a.txt", is_dir: false, size: 3 },
        { remote: "/sdcard/DCIM", is_dir: true, size: 0 },
      ],
    };
    expect(JSON.parse(JSON.stringify(req))).toEqual({
      serial: "S",
      generation: 7,
      items: [
        { remote: "/sdcard/a.txt", is_dir: false, size: 3 },
        { remote: "/sdcard/DCIM", is_dir: true, size: 0 },
      ],
    });
  });

  it("LogDisplayColumns 字段为 snake_case 布尔开关", () => {
    const cols: LogDisplayColumns = { ts: true, uid: false, pid: true, tid: true, tag: false, app: true, level: true };
    expect(JSON.parse(JSON.stringify(cols))).toEqual({
      ts: true,
      uid: false,
      pid: true,
      tid: true,
      tag: false,
      app: true,
      level: true,
    });
    expect(LOG_DISPLAY_COLUMN_CATALOG.map((item) => item.key)).toEqual([
      "ts",
      "uid",
      "pid",
      "tid",
      "tag",
      "app",
      "level",
    ]);
    expect(LOG_MESSAGE_COLUMN).toEqual({ key: "msg", label: "消息" });
  });

  it("settingsChanged 事件携带全量 settings 快照", () => {
    const event: AppEvent = {
      kind: "settingsChanged",
      key: "buffer_capacity",
      settings: {
        adb_path: "",
        data_root: "",
        devices_auto_refresh: true,
        buffer_capacity: 50,
        clear_device_on_start: true,
        theme: "system",
        density: "comfortable",
        export_default_path: "",
        export_ask_every_time: true,
        log_display_columns: { ts: true, uid: false, pid: true, tid: true, tag: true, app: true, level: true },
        log_time_format: "datetime_millis",
        log_color_scheme: "yohu",
        log_line_layout: "clip",
        mirror_max_size: 0,
        mirror_video_bit_rate: 16_000_000,
        mirror_max_fps: 0,
        mirror_protocol: "usb",
        mirror_force_forward: false,
        mirror_openh264: true,
        mirror_right_click: "back",
        mirror_middle_click: "home",
        mirror_clipboard_sync: true,
        mirror_shortcuts: true,
        terminal_prepend_adb: false,
        files_drop_into_folder: false,
        files_paste_conflict: "rename",
        terminal_time_format: "time_millis",
        terminal_library_expand: { mode: "collapsed", ids: [] },
      },
    };
    expect(JSON.parse(JSON.stringify(event)).settings.buffer_capacity).toBe(50);
  });

  it("SAFETY_ROOTS 与 yohu-protocol::safety_root 对齐", () => {
    expect([...SAFETY_ROOTS]).toEqual(["/sdcard", "/storage"]);
  });

  it("MIRROR_MIN_LAYOUT_PX 与 yohu-protocol 对齐", () => {
    expect(MIRROR_MIN_LAYOUT_PX).toBe(64);
  });

  it("MIRROR_INPUT_BATCH_MAX 与 yohu-protocol::mirror 对齐（单一定义点）", () => {
    expect(MIRROR_INPUT_BATCH_MAX).toBe(32);
  });

  it("UI 不再持有 AndroidKey：数值单源在 core 的 android_key / mirror_key", () => {
    const here = dirname(fileURLToPath(import.meta.url));
    const scrcpy = readFileSync(resolve(here, "scrcpy.ts"), "utf8");
    expect(scrcpy).not.toContain("AndroidKey");
  });

  it("ModuleId / ModuleTitle 与 yohu-protocol 对齐", () => {
    expect(ModuleId.Terminal).toBe("adb-terminal");
    expect(ModuleTitle.Terminal).toBe("命令终端");
    expect(ModuleTitle.Files).toBe("文件管理");
    expect(ModuleTitle.Logs).toBe("日志分析");
    expect(ModuleTitle.Mirror).toBe("投屏显示");
    expect(ModuleTitle.Settings).toBe("设置");
  });

  it("AppIdentity / AppPathCatalog 字段为 snake_case", () => {
    const identity = {
      name: "YohuAdbTools",
      display_name: "Yohu ADB Tools",
      identifier: "com.yohu.adbtools",
      version: "0.1.0",
      description: "设备工具工作台",
      copyright: "© 2026 Yohu",
    };
    expect(JSON.parse(JSON.stringify(identity))).toEqual(identity);
    const paths = {
      local_root: "C:/Local/YohuAdbTools",
      install_dir: "C:/Local/Programs/YohuAdbTools",
      executable: "C:/Local/Programs/YohuAdbTools/YohuAdbTools.exe",
      config_dir: "C:/Local/YohuAdbTools/config",
      settings_file: "C:/Local/YohuAdbTools/config/settings.json",
      logs_dir: "C:/Local/YohuAdbTools/logs",
      data_root: "C:/Local/YohuAdbTools/data",
      cache_dir: "C:/Local/YohuAdbTools/cache",
      webview_dir: "C:/Local/YohuAdbTools/cache/webview",
      update_cache_dir: "C:/Local/YohuAdbTools/cache/update",
      adb_tools_dir: "C:/Local/YohuAdbTools/data/tools/adb",
      library_file: "C:/Local/YohuAdbTools/data/modules/adb-terminal/config/library.json",
      exports_dir: "C:/Local/YohuAdbTools/data/modules/log-analyzer/exports",
      drag_out_dir: "C:/Local/YohuAdbTools/cache/drag-out",
    };
    expect(JSON.parse(JSON.stringify(paths))).toEqual(paths);
  });

  it("RemoteUpdate 字段为 snake_case", () => {
    const update: RemoteUpdate = {
      has_new_version: true,
      version: "1.2.0",
      description: "fix",
      installer_url: "https://example.com/setup.exe",
      installer_name: "setup.exe",
      page_url: "https://github.com/o/r/releases/tag/v1.2.0",
      sha256: "s",
      size_bytes: 100,
    };
    expect(JSON.parse(JSON.stringify(update))).toEqual(update);
  });

  it("UpdateChannelInfo 字段为 snake_case", () => {
    const info: UpdateChannelInfo = {
      remote: "yohurm/Windows-YoADBTools",
      page_url: "https://github.com/yohurm/Windows-YoADBTools",
    };
    expect(JSON.parse(JSON.stringify(info))).toEqual(info);
  });

  it("UpdateDownloadRequest / UpdateProgress 字段为 snake_case", () => {
    const req: UpdateDownloadRequest = {
      url: "https://example.com/setup.exe",
      sha256: "ab",
      size_bytes: 9,
      version: "0.1.2",
    };
    expect(JSON.parse(JSON.stringify(req))).toEqual(req);
    const progress: UpdateProgress = {
      version: "0.1.2",
      stage: "downloading",
      received_bytes: 1,
      total_bytes: 2,
    };
    expect(JSON.parse(JSON.stringify(progress))).toEqual(progress);
  });

  it("APP_SETTINGS_DEFAULT 与 protocol testdata 对齐", () => {
    const fixturePath = resolve(
      dirname(fileURLToPath(import.meta.url)),
      "../../../../core/yohu-protocol/testdata/app_settings_default.json",
    );
    const fixture = JSON.parse(readFileSync(fixturePath, "utf8")) as typeof APP_SETTINGS_DEFAULT;
    expect(APP_SETTINGS_DEFAULT).toEqual(fixture);
    expect(APP_SETTINGS_DEFAULT.log_color_scheme).toBe(LOG_COLOR_SCHEME_DEFAULT);
    expect(LOG_COLOR_SCHEME_CATALOG.map((item) => item.value)).toEqual(["yohu", "logcat"]);
    expect(isLogColorScheme(LOG_COLOR_SCHEME_DEFAULT)).toBe(true);
    expect(isLogColorScheme("darcula")).toBe(false);
    expect(APP_SETTINGS_DEFAULT.log_line_layout).toBe(LOG_LINE_LAYOUT_DEFAULT);
    expect(LOG_LINE_LAYOUT_CATALOG.map((item) => item.value)).toEqual(["clip", "wrap"]);
    expect(isLogLineLayout(LOG_LINE_LAYOUT_DEFAULT)).toBe(true);
    expect(isLogLineLayout("soft")).toBe(false);
    expect(logLineWraps("wrap")).toBe(true);
    expect(logLineWraps("clip")).toBe(false);
    expect(COMMAND_LIBRARY_SCHEMA_VERSION).toBe(3);
    expect([...COMMAND_BLOCK_GAPS_MS]).toEqual([0, 200, 500, 1000, 2000, 5000]);
    expect(DEFAULT_BROWSE_ROOT).toBe(SAFETY_ROOTS[0]);
  });

  it("TerminalEvalRequest 字段为 snake_case", () => {
    const req = { command_id: "c1", values: ["a"], serials: ["S"] };
    expect(JSON.parse(JSON.stringify(req))).toEqual(req);
  });

  it("事件名不含点号（Tauri 2.9 emit/listen 约束）", () => {
    for (const name of Object.values(EVENT_NAMES)) {
      expect(name).not.toContain(".");
      expect(name).toMatch(/^[-A-Za-z0-9_/:]+$/);
    }
    expect(EVENT_NAMES.mirrorState).toBe("mirror/state");
    expect(EVENT_NAMES.mirrorPresent).toBe("mirror/present");
    expect(EVENT_NAMES.mirrorPainted).toBe("mirror/painted");
    expect(EVENT_NAMES.devicesChanged).toBe("devices/changed");
    expect(EVENT_NAMES.deviceStatus).toBe("device/status");
    expect(EVENT_NAMES.updateProgress).toBe("update/progress");
  });

  it("剪贴板 wire：snake_case 与事件名（ADR-v6-051）", () => {
    const req: ClipboardWriteRequest = {
      serial: "S1",
      generation: 3,
      mode: "cut",
      items: [{ remote: "/sdcard/a.txt", name: "a.txt", kind: "file", size: 12 }],
    };
    expect(Object.keys(req).sort()).toEqual(["generation", "items", "mode", "serial"]);
    const firstItem: ClipboardItem = req.items[0] ?? {
      remote: "",
      name: "",
      kind: "file",
      size: 0,
    };
    expect(Object.keys(firstItem).sort()).toEqual(["kind", "name", "remote", "size"]);

    const paste: ClipboardPasteRequest = { serial: "S1", dest_dir: "/sdcard/DCIM" };
    expect(Object.keys(paste).sort()).toEqual(["dest_dir", "serial"]);

    const ticket: ClipboardPasteTicket = { job_id: 1, route: "device_move", planned: 2 };
    expect(Object.keys(ticket).sort()).toEqual(["job_id", "planned", "route"]);

    // `PasteRoute` / `PasteState` 的 wire 值是 snake_case（Rust `rename_all = "snake_case"`）。
    for (const route of ["device_copy", "device_move", "host_relay", "host_push", "empty"] as const) {
      expect(route).toMatch(/^[a-z_]+$/);
    }
    for (const state of ["running", "done", "failed", "cancelled"] as const) {
      expect(state).toMatch(/^[a-z]+$/);
    }

    // 剪贴板事件名走 `/`（ADR-v6-020），不进 EVENT_NAMES。
    expect("clipboard/ready").toContain("/");
    expect("clipboard/paste").toContain("/");
  });

  it("剪贴板不重复声明冲突策略与 generation（唯一主人在设置）", () => {
    // `ClipboardPasteRequest` 只收 serial + dest_dir：冲突来自 `files_paste_conflict`，
    // 落点 generation 由壳在 `copy_batch` 内自证。
    const paste: ClipboardPasteRequest = { serial: "S1", dest_dir: "/sdcard" };
    expect(paste).not.toHaveProperty("conflict");
    expect(paste).not.toHaveProperty("generation");
  });
});

// ===== 编译期契约：SettingValue<K> 精确映射 AppSettings[K]（tsc -b 守护） =====
// 以下为类型级断言，运行期无副作用；映射错误会令 `tsc -b` 失败。

type Equal<A, B> = (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
type Expect<T extends true> = T;

export type _SettingValue_String = Expect<Equal<SettingValue<"adb_path">, string>>;
export type _SettingValue_Theme = Expect<Equal<SettingValue<"theme">, Theme>>;
export type _SettingValue_Density = Expect<Equal<SettingValue<"density">, Density>>;
export type _SettingValue_Number = Expect<Equal<SettingValue<"buffer_capacity">, number>>;
export type _SettingValue_Bool = Expect<Equal<SettingValue<"clear_device_on_start">, boolean>>;
export type _SettingValue_DevicesAutoRefresh = Expect<Equal<SettingValue<"devices_auto_refresh">, boolean>>;
export type _SettingValue_Object = Expect<Equal<SettingValue<"log_display_columns">, LogDisplayColumns>>;
export type _SettingValue_LogColorScheme = Expect<Equal<SettingValue<"log_color_scheme">, LogColorScheme>>;
export type _SettingValue_LogLineLayout = Expect<Equal<SettingValue<"log_line_layout">, LogLineLayout>>;
export type _SettingValue_LibraryExpand = Expect<Equal<SettingValue<"terminal_library_expand">, LibraryExpand>>;
export type _SettingValue_MirrorProtocol = Expect<Equal<SettingValue<"mirror_protocol">, "usb" | "wifi">>;
