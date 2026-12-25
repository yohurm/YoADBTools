/** 工作区只组合窗口生命周期、设备绑定与阅读器。 */
import type { SetStoreFunction } from "solid-js/store";
import type { ProcessEntry } from "@yohu/api";
import { assignDefaultSerial, bindPackageSessions } from "./device-projection";
import type { LogUiState } from "./log-model";
import { captureStarted, SESSION_NEVER_STARTED } from "./panel";
import { createSessionReader } from "./session-reader";
import {
  closeOthers, closeSession, createSession, duplicateSession, ensureSession, renameSession,
  setActive, setColumnView, type ColumnViewPatch,
} from "./session-lifecycle";
import type { SessionScope } from "./filter";

export type { DeviceUiState, LogSessionState, LogUiState, SessionFilterPatch } from "./log-model";
export { SYSTEM_SESSION_TITLE } from "./log-model";
export { deviceSlice } from "./device-projection";
export { SESSION_NEVER_STARTED } from "./panel";

/** 窗口已绑定设备且至少开始过一次采集。导出与镜像补洞共用这一事实。 */
export function sessionHasCapture<T extends { serial: string | null; fromSeq: number }>(
  session: T | null | undefined,
): session is T & { serial: string } {
  return Boolean(session?.serial) && captureStarted(session?.fromSeq ?? SESSION_NEVER_STARTED);
}

/** 尚未绑定设备或尚未开始采集。导出拒绝时只显示这一句。 */
export const EXPORT_NEEDS_CAPTURE = "请先选择设备并采集日志";

export type WorkspaceApi = ReturnType<typeof createWorkspace>;

export function createWorkspace(state: LogUiState, setState: SetStoreFunction<LogUiState>) {
  const reader = createSessionReader(state, setState);
  return {
    reader,
    ensureSession: () => ensureSession(state, setState),
    createSession: (scope: SessionScope, title: string, serial?: string | null) =>
      createSession(state, setState, scope, title, serial),
    closeSession: (id: number) => closeSession(state, setState, id),
    closeOthers: (id: number) => closeOthers(state, setState, id),
    renameSession: (id: number, title: string) => renameSession(state, setState, id, title),
    duplicateSession: (id: number) => duplicateSession(state, setState, id),
    setActive: (id: number) => setActive(setState, id),
    setColumnView: (id: number, patch: ColumnViewPatch) => setColumnView(state, setState, id, patch),
    patchFilter: reader.patchFilter,
    setPaused: reader.setPaused,
    bindPackageSessions: (serial: string, entries?: readonly ProcessEntry[]) =>
      bindPackageSessions(state, setState, serial, entries, reader.rebind),
    assignDefaultSerial: (serial: string | null) => assignDefaultSerial(state, setState, serial),
  };
}
