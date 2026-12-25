import { createStore } from "solid-js/store";

import {
  errorText,
  filesPreviewCancel,
  filesPreviewClear,
  filesPreviewGet,
  filesPreviewOpen,
  onPreviewProgress,
  type PreviewDescriptor,
  type PreviewFault,
  type PreviewProgress,
  type PreviewRequest,
  type PreviewState,
  type PreviewTicket,
} from "@yohu/api";

import type { PreviewEntry } from "./preview-model";

type ViewState = {
  key: string;
  status: PreviewState | "idle";
  ticket?: PreviewTicket;
  progress?: PreviewProgress;
  descriptor?: PreviewDescriptor;
  fault?: PreviewFault;
  error?: string;
};

export function createPreviewStore() {
  const [state, setState] = createStore<ViewState>({ key: "", status: "idle" });
  let activeTicket: PreviewTicket | undefined;
  let activeKey = "";
  let activeRequest: PreviewRequest | undefined;
  let unlisten: (() => void) | undefined;
  let listening: Promise<void> | undefined;
  let disposed = false;
  // 后端可能先推送终态，再返回任务号。只暂存本次等待期间的终态。
  const early = new Map<number, PreviewProgress>();

  function sameTicket(progress: PreviewProgress): boolean {
    return Boolean(
      activeTicket &&
        progress.id === activeTicket.id &&
        progress.serial === activeTicket.serial &&
        progress.generation === activeTicket.generation,
    );
  }

  function readDescriptor(ticket: PreviewTicket, required: boolean): void {
    void filesPreviewGet(ticket.id).then((descriptor) => {
      if (ticket !== activeTicket || (state.status !== "queued" && state.status !== "running")) return;
      setState({ status: "ready", descriptor, progress: undefined, fault: undefined, error: undefined });
    }).catch((error) => {
      if (required && ticket === activeTicket && state.status !== "ready") {
        setState({ status: "failed", error: errorText(error) });
      }
    });
  }

  function onProgress(progress: PreviewProgress): void {
    if (!activeTicket) {
      if (
        state.status === "queued" && activeRequest?.serial === progress.serial &&
        activeRequest.generation === progress.generation &&
        progress.state !== "running" && progress.state !== "queued"
      ) early.set(progress.id, progress);
      return;
    }
    if (!sameTicket(progress) || (state.status !== "queued" && state.status !== "running")) return;
    if (progress.state === "ready") {
      // 描述符到达前继续显示加载状态，避免出现没有正文的 ready 帧。
      readDescriptor(activeTicket, true);
    } else {
      setState({ status: progress.state, progress, fault: progress.fault, error: undefined });
    }
  }

  function listenOnce(): Promise<void> {
    if (unlisten) return Promise.resolve();
    return listening ??= onPreviewProgress(onProgress).then((dispose) => {
      if (disposed) dispose();
      else unlisten = dispose;
    }).finally(() => { listening = undefined; });
  }

  async function open(request: PreviewRequest): Promise<void> {
    try {
      await listenOnce();
      if (activeRequest !== request) return;
      const ticket = await filesPreviewOpen(request);
      if (activeRequest !== request) {
        await filesPreviewCancel(ticket.id).catch(() => undefined);
        return;
      }
      activeTicket = ticket;
      setState("ticket", ticket);
      const progress = early.get(ticket.id);
      early.clear();
      if (progress && sameTicket(progress)) onProgress(progress);
      else readDescriptor(ticket, false);
    } catch (error) {
      if (activeRequest === request) setState({ status: "failed", error: errorText(error) });
    }
  }

  function cancelActive(): void {
    early.clear();
    if (!activeTicket) return;
    const ticket = activeTicket;
    activeTicket = undefined;
    void filesPreviewCancel(ticket.id).catch(() => undefined);
  }

  function reset(): void {
    cancelActive();
    activeKey = "";
    activeRequest = undefined;
    setState({ key: "", status: "idle", ticket: undefined, descriptor: undefined, progress: undefined, fault: undefined, error: undefined });
  }

  function select(entry: PreviewEntry, serial: string, generation: number, path: string): void {
    const key = `${serial}\0${generation}\0${path}`;
    if (disposed || key === activeKey) return;
    cancelActive();
    activeKey = key;
    activeRequest = undefined;
    setState({ key, status: "queued", ticket: undefined, descriptor: undefined, progress: undefined, fault: undefined, error: undefined });
    if (entry.kind !== "file") {
      setState({ key, status: "unsupported", fault: { kind: "not_a_file" }, error: "目录和链接不能作为文件预览" });
      return;
    }
    activeRequest = { serial, generation, path };
    void open(activeRequest);
  }

  function dispose(): void {
    disposed = true;
    cancelActive();
    unlisten?.();
    unlisten = undefined;
    listening = undefined;
    activeKey = "";
    activeRequest = undefined;
  }

  async function clearCache(): Promise<void> {
    const ticket = activeTicket;
    const request = activeRequest;
    if (!ticket || !request) return;
    activeTicket = undefined;
    try {
      await filesPreviewClear(ticket.id);
    } catch (error) {
      if (activeRequest === request) setState({ status: "failed", error: errorText(error) });
      return;
    }
    if (activeRequest !== request) return;
    setState({ status: "queued", ticket: undefined, descriptor: undefined, progress: undefined, fault: undefined, error: undefined });
    void open(request);
  }

  return { state, select, reset, dispose, clearCache };
}

export type PreviewStore = ReturnType<typeof createPreviewStore>;
