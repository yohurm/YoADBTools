/**
 * @yohu/api — AppEvent 订阅。只 listen 并原样转发已是 AppEvent 的负载。
 */

import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { EVENT_NAMES, type AppEvent, type ClipboardWriteResult, type PasteProgress } from "./types";

function on<K extends AppEvent["kind"]>(
  name: string,
  handler: (payload: Extract<AppEvent, { kind: K }>) => void,
): Promise<UnlistenFn> {
  return listen<Extract<AppEvent, { kind: K }>>(name, (event) => {
    handler(event.payload);
  }).catch(() => () => undefined);
}

export const onDevicesChanged = (h: (e: Extract<AppEvent, { kind: "devicesChanged" }>) => void) =>
  on(EVENT_NAMES.devicesChanged, h);

export const onDeviceOffline = (h: (e: Extract<AppEvent, { kind: "deviceOffline" }>) => void) =>
  on(EVENT_NAMES.deviceOffline, h);

export const onDeviceStatus = (h: (e: Extract<AppEvent, { kind: "deviceStatus" }>) => void) =>
  on(EVENT_NAMES.deviceStatus, h);

export const onLogAppended = (h: (e: Extract<AppEvent, { kind: "logAppended" }>) => void) =>
  on(EVENT_NAMES.logAppended, h);

export const onProcessIndex = (h: (e: Extract<AppEvent, { kind: "processIndex" }>) => void) =>
  on(EVENT_NAMES.processIndex, h);

export const onCaptureState = (h: (e: Extract<AppEvent, { kind: "captureState" }>) => void) =>
  on(EVENT_NAMES.captureState, h);

export const onTransferProgress = (h: (e: Extract<AppEvent, { kind: "transferProgress" }>) => void) =>
  on(EVENT_NAMES.transferProgress, h);

export const onGroupProgress = (h: (e: Extract<AppEvent, { kind: "groupProgress" }>) => void) =>
  on(EVENT_NAMES.groupProgress, h);

export const onTaskSummary = (h: (e: Extract<AppEvent, { kind: "taskSummary" }>) => void) =>
  on(EVENT_NAMES.taskSummary, h);

export const onSettingsChanged = (h: (e: Extract<AppEvent, { kind: "settingsChanged" }>) => void) =>
  on(EVENT_NAMES.settingsChanged, h);

export const onMirrorState = (h: (e: Extract<AppEvent, { kind: "mirrorState" }>) => void) =>
  on(EVENT_NAMES.mirrorState, h);

export const onMirrorPresent = (h: (e: Extract<AppEvent, { kind: "mirrorPresent" }>) => void) =>
  on(EVENT_NAMES.mirrorPresent, h);

export const onMirrorPainted = (h: (e: Extract<AppEvent, { kind: "mirrorPainted" }>) => void) =>
  on(EVENT_NAMES.mirrorPainted, h);

export const onMirrorClipboard = (h: (e: Extract<AppEvent, { kind: "mirrorClipboard" }>) => void) =>
  on(EVENT_NAMES.mirrorClipboard, h);

export const onUpdateProgress = (h: (e: Extract<AppEvent, { kind: "updateProgress" }>) => void) =>
  on(EVENT_NAMES.updateProgress, h);

export const onPreviewProgress = (h: (e: Extract<AppEvent, { kind: "previewProgress" }>) => void) =>
  on(EVENT_NAMES.previewProgress, h);

/**
 * 剪贴板事件（ADR-v6-051 §8.2）。两个事件名用 `/`（ADR-v6-020），
 * 且不并进 `AppEvent`（它们是剪贴板专有负载，不是全局事件流的一部分）。
 */
export const onClipboardReady = (h: (e: ClipboardWriteResult) => void): Promise<UnlistenFn> =>
  listen<ClipboardWriteResult>("clipboard/ready", (event) => h(event.payload));

export const onClipboardPaste = (h: (e: PasteProgress) => void): Promise<UnlistenFn> =>
  listen<PasteProgress>("clipboard/paste", (event) => h(event.payload));
