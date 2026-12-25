/** 采集装配。读取和滚动全部委托给会话阅读器。 */

import type { SetStoreFunction } from "solid-js/store";
import {
  logCaptureStatus,
  logClearDevice,
  logExport,
  type ExportResult,
} from "@yohu/api";

import { createCaptureOrchestrator, logCaptureStatusFailed } from "./capture-orchestrator";
import { createCaptureSubscriptions } from "./capture-subscriptions";
import { raiseDeviceGen } from "./device-projection";
import { sessionWire, toSessionFilter } from "./filter";
import { isHistory } from "./stream/reading";
import { sessionById } from "./session-lifecycle";
import { sessionHasCapture, type LogUiState, type WorkspaceApi } from "./workspace";

export type CaptureApi = {
  bindSerial: (next: string | null) => Promise<void>;
  setBufferCapacity: (capacity: number) => void;
  startCapture: () => Promise<void>;
  stopCapture: () => Promise<void>;
  clearVisible: (id: number) => Promise<void>;
  clearDevice: () => Promise<void>;
  refreshProcesses: (serial?: string | null) => Promise<void>;
  refreshPackages: (serial?: string | null) => Promise<void>;
  /** 导出指定窗口：显式接会话 id，返回条数回读结果（未采集返回 null）。 */
  exportSession: (id: number | null, path?: string) => Promise<ExportResult | null>;
  closeSession: (id: number) => void;
  closeOthers: (id: number) => void;
  resumeFollow: (id: number) => Promise<void>;
  detachFollow: (id: number) => void;
  /** View 在 visibilitychange / focus 且页面可见时调用：把所有在采窗口的页追到尾部。 */
  resumeVisible: () => void;
  /** 视口向上滚动：向 core 取上一页命中前插。 */
  loadOlder: (id: number) => Promise<void>;
  /** 视口向下滚动：向 core 取下一页命中追加。 */
  loadNewer: (id: number) => Promise<void>;
  serial: () => string | null;
  /** 命令目标的唯一回落链（View 不再自算）。 */
  commandSerialOf: (sessionId: number | null, explicit?: string | null) => string | null;
  dispose: () => void;
};

export function createCapture(
  state: LogUiState,
  setState: SetStoreFunction<LogUiState>,
  workspace: WorkspaceApi,
): CaptureApi {
  let bindGen = 0;

  const { reader } = workspace;
  const orchestrator = createCaptureOrchestrator(state, setState, { workspace });

  function setBufferCapacity(capacity: number): void {
    const next = Math.max(1, capacity);
    if (next === state.bufferCapacity) return;
    setState("bufferCapacity", next);
    reader.resize();
  }

  const subscriptions = createCaptureSubscriptions(state, setState, {
    workspace,
    orchestrator,
    setBufferCapacity,
  });

  const serial = (): string | null => state.serial;

  async function bindSerial(next: string | null): Promise<void> {
    if (next !== state.serial) {
      setState("serial", next);
    }
    workspace.assignDefaultSerial(next);
    const gen = ++bindGen;
    if (next && state.serial === next) {
      try {
        const status = await logCaptureStatus(next);
        if (gen !== bindGen || state.serial !== next) return;
        raiseDeviceGen(state, setState, next, status.generation);
      } catch (e) {
        logCaptureStatusFailed(e);
      }
    }
  }

  async function clearVisible(id: number): Promise<void> {
    reader.clear(id);
  }

  async function clearDevice(): Promise<void> {
    const session = sessionById(state, state.activeSessionId);
    const current = session?.serial ?? state.serial;
    if (!current) return;
    // 仅在设备确认成功后让全部在途读取、旧游标及快照同时失效。
    await logClearDevice(current);
    for (const item of state.sessions) {
      if (item.serial === current) reader.clear(item.id, true);
    }
  }

  async function exportSession(id: number | null, path?: string): Promise<ExportResult | null> {
    const session = sessionById(state, id);
    if (!sessionHasCapture(session)) return null;
    const snapshot = isHistory(session.mode) ? await reader.snapshot(session.id) : undefined;
    if (isHistory(session.mode) && snapshot == null) throw new Error("当前仅保留本地阅读页，可选中日志后复制");
    return logExport({
      ...(snapshot != null ? { snapshot_id: snapshot } : {}),
      serial: session.serial,
      from_seq: session.fromSeq,
      // `pidSet` 在 toSessionFilter 里算一次，wire 侧复用同一份。
      filter: sessionWire(toSessionFilter(session)),
      path,
    });
  }

  return {
    bindSerial,
    setBufferCapacity,
    startCapture: orchestrator.startCapture,
    stopCapture: orchestrator.stopCapture,
    clearVisible,
    clearDevice,
    refreshProcesses: orchestrator.refreshProcesses,
    refreshPackages: orchestrator.refreshPackages,
    exportSession,
    closeSession: orchestrator.closeSession,
    closeOthers: orchestrator.closeOthers,
    resumeFollow: reader.follow,
    detachFollow: reader.detach,
    resumeVisible: reader.resumeVisible,
    loadOlder: reader.loadOlder,
    loadNewer: reader.loadNewer,
    serial,
    commandSerialOf: orchestrator.commandSerialOf,
    dispose: () => { subscriptions.dispose(); reader.dispose(); }
  };
}
