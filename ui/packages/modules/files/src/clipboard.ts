/**
 * 文件页剪贴板 store（ADR-v6-051）。
 *
 * 只做：选中集 → `ClipboardItem[]`、调 `clipboard.*`、把事件折进 `state`。
 * 不读系统剪贴板、不拼 adb argv、不判路由（路由在壳 `clipboard::model`）。
 */

import { createStore } from "solid-js/store";

import {
  clipboardPaste,
  clipboardWrite,
  entryIsDir,
  onClipboardPaste,
  onClipboardReady,
  pasteIsDone,
  pasteIsTerminal,
  treeDepthText,
  treeLimitText,
} from "@yohu/api";
import type {
  ClipboardItem,
  ClipboardMode,
  ClipboardPasteTicket,
  PasteProgress,
  PasteRoute,
  TransferFault,
} from "@yohu/api";

import { caughtFaultLine } from "./fault";
import { browseGenerationAbsent, listingStore } from "./listing";
import { childPath } from "./model";

/** 剪贴板 toast 句。壳只给分类，句子在这里。 */
export const CLIPBOARD_EMPTY = "剪贴板里没有可粘贴的内容";
export const CLIPBOARD_NEED_DEVICE = "先选一台在线设备";
export const CLIPBOARD_EXPANDING = "正在读取目录…";

/**
 * 目录树触顶的提示句（ADR-v6-051 §6.5）。
 *
 * 触顶只丢**系统文件格式**，私有格式照写：应用内粘贴仍可用，
 * 只是拖到 Explorer / Finder 会少条目。这句话必须说清这个区别，
 * 否则用户会以为复制失败。
 */
export function treeFaultText(fault: TransferFault): string {
  const why =
    fault.kind === "tree_limit"
      ? treeLimitText(fault.limit)
      : fault.kind === "tree_depth"
        ? treeDepthText(fault.depth)
        : "目录过大";
  return `${why}，仅应用内可粘贴`;
}

/**
 * 复制/剪切的提示语气（`ToastTone`）。
 *
 * 树触顶是**降级**不是失败：私有格式照写，应用内粘贴仍可用。
 * 只有真的复制不成立（没有内容 / 没设备 / 越界）才按错误弹。
 */
export function copyNoteTone(note: string): "info" | "error" {
  return note.includes("仅应用内可粘贴") ? "info" : "error";
}

export interface ClipboardState {
  /** 上一次复制的条目名（用于列表灰显）。 */
  copied: readonly string[];
  /** 上一次剪切（粘贴成功后清空）。 */
  cut: boolean;
  /** 目录描述符树仍在后台展开。 */
  expanding: boolean;
  /** 进行中的粘贴作业。 */
  paste: PasteProgress | undefined;
}

/** 选中集 → 剪贴板条目。落点不在安全根内时给拒绝理由。 */
export function clipboardItems(
  dir: string,
  names: readonly string[],
  entries: readonly { name: string; kind: string; size: number }[],
): { ok: true; items: ClipboardItem[] } | { ok: false; reason: string } {
  const byName = new Map(entries.map((entry) => [entry.name, entry]));
  const items: ClipboardItem[] = [];
  for (const name of names) {
    const entry = byName.get(name);
    if (!entry) continue;
    const child = childPath(dir, name);
    if (listingStore.childPathRejected(child)) return { ok: false, reason: child.reason };
    items.push({
      remote: child.path,
      name,
      kind: entryIsDir(entry.kind) ? "dir" : "file",
      size: entry.size,
    });
  }
  return { ok: true, items };
}

/** 粘贴路由的用户句。 */
export function pasteRouteText(route: PasteRoute): string {
  switch (route) {
    case "device_copy":
      return "正在设备内复制";
    case "device_move":
      return "正在设备内移动";
    case "host_relay":
      return "正在跨设备中转";
    case "host_push":
      return "正在上传";
    case "empty":
      return CLIPBOARD_EMPTY;
  }
}

export function createClipboardStore() {
  const [state, setState] = createStore<ClipboardState>({
    copied: [],
    cut: false,
    expanding: false,
    paste: undefined,
  });

  let selectionId = 0;
  let requestId = 0;
  let displayedRequest = 0;
  let session = 0;
  let pending = 0;
  const jobs = new Map<number, {
    request: number;
    selection: number;
    destination: string;
    serial: string;
    route: PasteRoute;
  }>();
  // 终态事件可能先于 invoke 回执到达。只在还有待回执调用时缓存每个作业的最新事件。
  const early = new Map<number, PasteProgress>();
  const disposers: (() => void)[] = [];

  function onProgress(progress: PasteProgress): void {
    const job = jobs.get(progress.job_id);
    if (!job) {
      const seen = early.get(progress.job_id);
      if (pending > 0 && (!seen || !pasteIsTerminal(seen.state))) {
        early.set(progress.job_id, progress);
      }
      return;
    }
    if (job.request === displayedRequest) setState("paste", progress);
    if (!pasteIsTerminal(progress.state)) return;
    jobs.delete(progress.job_id);
    if (
      job.selection === selectionId &&
      state.cut &&
      (job.route === "device_move" || job.route === "host_relay") &&
      pasteIsDone(progress.state) &&
      progress.done > 0 &&
      progress.done === progress.planned &&
      !progress.skipped?.length
    ) {
      setState({ cut: false, copied: [] });
    }
    if (
      progress.done > 0 &&
      job.serial === listingStore.serial() &&
      job.destination === listingStore.session.path
    ) {
      void listingStore.requestListing("transfer");
    }
  }

  async function subscribe(): Promise<void> {
    const active = ++session;
    for (const off of disposers.splice(0)) off();
    const offPaste = await onClipboardPaste(onProgress);
    if (active !== session) return offPaste();
    disposers.push(offPaste);
    const offReady = await onClipboardReady((result) => setState("expanding", result.expanding));
    if (active !== session) return offReady();
    disposers.push(offReady);
  }

  function dispose(): void {
    ++session;
    for (const off of disposers.splice(0)) off();
    jobs.clear();
    early.clear();
    setState("paste", undefined);
  }

  async function write(names: readonly string[], mode: ClipboardMode): Promise<string | undefined> {
    const serial = listingStore.serial();
    if (!serial) return CLIPBOARD_NEED_DEVICE;
    const generation = listingStore.generation();
    if (browseGenerationAbsent(generation)) return CLIPBOARD_NEED_DEVICE;
    const built = clipboardItems(listingStore.session.path, names, listingStore.entries);
    if (!built.ok) return built.reason;
    if (built.items.length === 0) return CLIPBOARD_EMPTY;
    try {
      const result = await clipboardWrite({
        serial,
        generation,
        mode,
        items: built.items,
      });
      ++selectionId;
      setState({ copied: names.slice(), cut: mode === "cut", expanding: result.expanding });
      // 树触顶只丢系统文件格式，私有格式仍可应用内粘贴——必须告诉用户这个降级。
      const fault = result.tree_fault;
      return fault ? treeFaultText(fault) : undefined;
    } catch (err) {
      return caughtFaultLine("复制失败", err);
    }
  }

  function copy(names: readonly string[]): Promise<string | undefined> {
    return write(names, "copy");
  }

  function cut(names: readonly string[]): Promise<string | undefined> {
    return write(names, "cut");
  }

  /** 粘贴到当前目录。返回 toast 句（`undefined` = 无话可说）。 */
  async function paste(): Promise<{ ticket: ClipboardPasteTicket; text: string } | { text: string }> {
    const serial = listingStore.serial();
    if (!serial) return { text: CLIPBOARD_NEED_DEVICE };
    const caller = session;
    const request = ++requestId;
    const selection = selectionId;
    const destination = listingStore.session.path;
    ++pending;
    try {
      const ticket = await clipboardPaste({ serial, dest_dir: destination });
      if (caller === session) {
        displayedRequest = Math.max(displayedRequest, request);
        jobs.set(ticket.job_id, { request, selection, destination, serial, route: ticket.route });
        const progress = early.get(ticket.job_id);
        early.delete(ticket.job_id);
        if (progress) onProgress(progress);
      }
      return { ticket, text: pasteRouteText(ticket.route) };
    } catch (err) {
      const line = caughtFaultLine("粘贴失败", err);
      return { text: line ?? CLIPBOARD_EMPTY };
    } finally {
      if (--pending === 0) early.clear();
    }
  }
  /** 列表行是否处于「已复制」灰显。 */
  function isCopied(name: string): boolean {
    return state.copied.includes(name);
  }

  /** 粘贴是否在进行（用于禁用重复触发）。 */
  function busy(): boolean {
    const p = state.paste;
    return p !== undefined && !pasteIsTerminal(p.state);
  }

  return {
    state,
    subscribe,
    dispose,
    copy,
    cut,
    paste,
    isCopied,
    busy,
  };
}

export const clipboardStore = createClipboardStore();
