/** 会话阅读器。采集模块只传递生命周期事件和设备水位，视图只传递用户意图。 */
import { batch } from "solid-js";
import type { SetStoreFunction } from "solid-js/store";
import { logQuery, normalizeLevels, YoLog, type LogQueryRequest } from "@yohu/api";
import { rebindIfPackage } from "./device-projection";
import { sessionWire, toSessionFilter } from "./filter";
import type { LogUiState, SessionFilterPatch } from "./log-model";
import { appendWindow, EMPTY_VIEW_ROWS, nextDiscardFromSeq, panelFromLines, prependWindow, replaceWindow, trimRows } from "./panel";
import { sessionById, sessionIndex } from "./session-lifecycle";
import { createArchives } from "./stream/archives";
import { createReadQueue, type ReadKind } from "./stream/read-queue";
import { isHistory, transition } from "./stream/reading";
import { docCap } from "./viewport";

const END = Number.MAX_SAFE_INTEGER;
const PAGE = 500;
const report = (error: unknown) => YoLog.warn("logs", "日志读取失败，已保留当前页", { error: String(error) });

export function createSessionReader(state: LogUiState, setState: SetStoreFunction<LogUiState>) {
  const archives = createArchives();
  const queue = createReadQueue(read);
  const capacity = () => docCap(state.bufferCapacity);
  const session = (id: number) => sessionById(state, id);
  const failed = new Set<number>();

  async function read(id: number, intent: ReadKind, current: () => boolean): Promise<void> {
    const s = session(id);
    if (!s?.serial || s.fromSeq < 0) return;
    if (intent === "append" && (!s.capturing || s.mode !== "tail")) return;
    const filter = sessionWire(toSessionFilter(s));
    const cap = capacity();
    const unfiltered = !filter.levels?.length && !filter.tag_contains && !filter.message_contains && filter.scope.kind === "all";
    // 全量流落后超过一个视口时，直接定位尾页，避免先传输必然要丢弃的整页。
    const jump = unfiltered && s.remoteLastSeq - s.lastSeenSeq > cap;
    const kind = intent !== "append" ? intent : failed.has(id) ? "replace" : jump ? "tail" : "append";
    const from = s.fromSeq;
    const first = s.visible[0]?.line.seq;
    const last = s.visible.at(-1)?.line.seq;
    const req: LogQueryRequest = {
      serial: s.serial, filter, direction: "backward", from_seq: END, to_seq: from, limit: cap,
    };
    if (kind === "older") {
      if (first === undefined || first <= from) return;
      req.from_seq = first - 1;
      req.limit = Math.min(PAGE, Math.max(1, Math.floor(cap / 2)));
    } else if (kind === "newer") {
      if (last === undefined || !s.hasNewer) return;
      req.direction = "forward";
      req.from_seq = last + 1;
      req.to_seq = s.lastSeenSeq;
      req.limit = Math.min(PAGE, Math.max(1, Math.floor(cap / 2)));
    } else if (kind === "append") {
      req.direction = "forward";
      req.from_seq = Math.max(from, s.lastSeenSeq + 1);
      req.to_seq = END;
    }

    if (isHistory(s.mode)) {
      const key = await archives.key(id);
      if (!current()) return;
      if (key == null) {
        const kept = archives.fallback(id, filter);
        if (kept && kind === "replace") {
          setState("sessions", sessionIndex(state, id), replaceWindow(trimRows(kept, capacity())));
        }
        return;
      }
      req.snapshot_id = key;
    } else if (!s.capturing) return;

    let page;
    try {
      page = await logQuery(req);
    } catch (error) {
      if (current() && kind === "replace") failed.add(id);
      throw error;
    }
    if (!current() || page.serial !== req.serial || page.ring_empty) return;
    const idx = sessionIndex(state, id);
    if (idx < 0) return;
    const limit = capacity();
    if (kind === "older") {
      if (page.lines.length) setState("sessions", idx, prependWindow(s, page.lines, limit));
      return;
    }
    if (kind === "newer") {
      setState("sessions", idx, appendWindow(s, page.lines, limit, page.has_more));
      return;
    }
    if (kind === "append" && page.has_more) {
      // 落后超过一整个视口时直接读取最新页。用户翻页始终逐页前进。
      await read(id, "tail", current);
      return;
    }
    const water = page.ring_last_seq;
    const document = kind === "append"
      ? (page.lines.length ? appendWindow(s, page.lines, limit) : {})
      : replaceWindow(panelFromLines(page.lines, limit));
    failed.delete(id);
    setState("sessions", idx, {
      ...document,
      lastSeenSeq: water,
      remoteLastSeq: Math.max(water, s.remoteLastSeq),
    });
  }

  function open(id: number, resume: boolean) {
    const s = session(id);
    if (!s) return;
    forget(id);
    const fromSeq = resume ? Math.max(0, s.fromSeq) : 0;
    setState("sessions", sessionIndex(state, id), {
      mode: transition(s.mode, "start"), fromSeq, frozenThroughSeq: null, pendingCount: 0,
      ...(!resume ? { ...replaceWindow(EMPTY_VIEW_ROWS), lastSeenSeq: -1, remoteLastSeq: -1 } : {}),
    });
    return queue.request(id, "replace").catch(report);
  }

  async function stop(id: number, stopped?: Promise<void>): Promise<void> {
    const s = session(id);
    if (!s?.serial || !s.capturing) return;
    queue.invalidate(id);
    const tail = s.mode === "tail";
    const ready = archives.retain(id, s.serial, s.visible, stopped);
    setState("sessions", sessionIndex(state, id), {
      mode: transition(s.mode, "stop"), frozenThroughSeq: s.frozenThroughSeq ?? s.lastSeenSeq,
      pendingCount: tail ? 0 : Math.max(s.pendingCount, s.remoteLastSeq - s.lastSeenSeq),
    });
    const key = await ready;
    if (archives.key(id) !== ready || key == null || !tail) return;
    // 归档包含 IPC 在途时的最后一批。用户已在阅读历史时，保持阅读页原位。
    await queue.request(id, "replace").catch(report);
  }

  async function patchFilter(id: number, patch: SessionFilterPatch): Promise<void> {
    const s = session(id);
    if (!s || !Object.keys(patch).length) return;
    const idx = sessionIndex(state, id);
    batch(() => {
      setState("sessions", idx, patch.levels === undefined ? patch : { ...patch, levels: normalizeLevels(patch.levels) });
      if (patch.scope || !isHistory(s.mode)) rebindIfPackage(state, setState, idx);
    });
    if (s.fromSeq >= 0) await queue.request(id, "replace");
  }

  function signal(id: number, seq: number): void {
    const s = session(id);
    if (!s?.capturing || s.fromSeq < 0 || seq <= s.remoteLastSeq) return;
    const frozen = s.frozenThroughSeq ?? s.lastSeenSeq;
    setState("sessions", sessionIndex(state, id), {
      remoteLastSeq: seq,
      ...(s.mode === "reading" ? { pendingCount: Math.max(0, seq - frozen) } : {}),
    });
    if (s.mode === "tail") void queue.request(id, "append").catch(report);
  }

  function detach(id: number): void {
    const s = session(id);
    if (!s?.visible.length) return;
    if (isHistory(s.mode)) {
      queue.invalidate(id, true);
      setState("sessions", sessionIndex(state, id), { mode: transition(s.mode, "leave") });
      return;
    }
    if (!s.capturing || !s.following) return;
    queue.invalidate(id, true);
    setState("sessions", sessionIndex(state, id), {
      mode: transition(s.mode, "leave"), frozenThroughSeq: s.lastSeenSeq,
      pendingCount: Math.max(0, s.remoteLastSeq - s.lastSeenSeq),
    });
  }

  async function follow(id: number): Promise<void> {
    const s = session(id);
    if (!s || s.following) return;
    if (isHistory(s.mode) && !s.pendingCount && !s.hasNewer) {
      setState("sessions", sessionIndex(state, id), { mode: transition(s.mode, "follow") });
      return;
    }
    queue.invalidate(id);
    setState("sessions", sessionIndex(state, id), {
      mode: transition(s.mode, "follow"), pendingCount: 0, frozenThroughSeq: null,
    });
    if (!s.paused) await queue.request(id, "tail");
  }

  async function setPaused(id: number, paused: boolean): Promise<void> {
    const s = session(id);
    if (!s?.capturing || s.paused === paused) return;
    queue.invalidate(id, true);
    const mode = transition(s.mode, paused ? "pause" : "unpause");
    setState("sessions", sessionIndex(state, id), {
      mode,
      ...(mode === "reading" ? { pendingCount: Math.max(0, s.remoteLastSeq - (s.frozenThroughSeq ?? s.lastSeenSeq)) } : {}),
    });
    if (mode === "tail") await queue.request(id, "append");
  }

  function clear(id: number, device = false): void {
    const s = session(id);
    if (!s) return;
    forget(id);
    const fromSeq = device && s.fromSeq >= 0 ? 0
      : nextDiscardFromSeq(s.fromSeq, s.visible.at(-1)?.line.seq, Math.max(s.lastSeenSeq, s.remoteLastSeq));
    const cursor = Math.max(-1, fromSeq - 1);
    setState("sessions", sessionIndex(state, id), {
      ...replaceWindow(EMPTY_VIEW_ROWS), fromSeq, lastSeenSeq: cursor, remoteLastSeq: cursor,
      mode: transition(s.mode, "clear"), frozenThroughSeq: null, pendingCount: 0,
    });
  }

  function forget(id: number): void {
    queue.invalidate(id);
    failed.delete(id);
    archives.release(id);
  }

  return {
    open, stop, forget, clear, signal, follow, detach, patchFilter, setPaused,
    snapshot: (id: number) => archives.key(id),
    loadOlder: (id: number) => queue.request(id, "older"),
    loadNewer: (id: number) => queue.request(id, "newer"),
    rebind(id: number) {
      if (session(id)?.mode === "tail") void queue.request(id, "replace").catch(report);
    },
    resumeVisible() {
      for (const s of state.sessions) {
        if (s.capturing && s.mode === "tail") void queue.request(s.id, "append").catch(report);
      }
    },
    resize() {
      state.sessions.forEach((s, idx) => {
        if (s.visible.length > capacity()) setState("sessions", idx, appendWindow(s, [], capacity(), s.hasNewer));
      });
    },
    dispose() {
      queue.dispose();
      archives.dispose();
      failed.clear();
    },
  };
}
