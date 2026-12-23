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

  function sameTicket(progress: PreviewProgress): boolean {
    return Boolean(
      activeTicket &&
        progress.id === activeTicket.id &&
        progress.serial === activeTicket.serial &&
        progress.generation === activeTicket.generation,
    );
  }

  function listenOnce(): Promise<void> {
    if (unlisten) return Promise.resolve();
    if (listening) return listening;
    listening = onPreviewProgress((progress) => {
      if (!sameTicket(progress)) return;
      setState({ status: progress.state, progress, fault: progress.fault, error: undefined });
      if (progress.state === "ready") {
        void filesPreviewGet(progress.id)
          .then((descriptor) => {
            if (sameTicket(progress)) setState("descriptor", descriptor);
          })
          .catch((error) => {
            if (sameTicket(progress)) setState({ status: "failed", error: errorText(error) });
          });
      }
    }).then((dispose) => {
      unlisten = dispose;
    });
    return listening;
  }

  async function open(request: PreviewRequest, key: string): Promise<void> {
    await listenOnce();
    try {
      const ticket = await filesPreviewOpen(request);
      if (activeKey !== key) {
        await filesPreviewCancel(ticket.id).catch(() => undefined);
        return;
      }
      activeTicket = ticket;
      setState({ key, status: "queued", ticket, descriptor: undefined, fault: undefined, error: undefined });
      // `files.preview.open` 可能在 invoke 返回前完成，读取一次补齐事件竞态。
      void filesPreviewGet(ticket.id)
        .then((descriptor) => {
          if (activeTicket?.id === ticket.id && activeKey === key) {
            setState({ status: "ready", descriptor, progress: undefined, fault: undefined, error: undefined });
          }
        })
        .catch(() => undefined);
    } catch (error) {
      if (activeKey === key) setState({ status: "failed", error: errorText(error) });
    }
  }

  function cancelActive(): void {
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
    if (key === activeKey) return;
    cancelActive();
    activeKey = key;
    activeRequest = { serial, generation, path };
    if (entry.kind !== "file") {
      setState({ key, status: "unsupported", fault: { kind: "not_a_file" }, error: "目录和链接不能作为文件预览" });
      return;
    }
    setState({ key, status: "queued", descriptor: undefined, fault: undefined, error: undefined });
    void open({ serial, generation, path }, key);
  }

  function dispose(): void {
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
    const key = activeKey;
    if (!ticket || !request || !key) return;
    activeTicket = undefined;
    try {
      await filesPreviewClear(ticket.id);
    } catch (error) {
      if (activeKey === key) setState({ status: "failed", error: errorText(error) });
      return;
    }
    if (activeKey !== key) return;
    setState({ status: "queued", ticket: undefined, descriptor: undefined, progress: undefined, fault: undefined, error: undefined });
    void open(request, key);
  }

  return { state, select, reset, dispose, clearCache };
}

export type PreviewStore = ReturnType<typeof createPreviewStore>;
