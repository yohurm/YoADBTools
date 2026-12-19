/**
 * 视口分页（ADR-v6-050）：UI 只持视口窗口，过滤与分页由 core `log.query` 执行。
 *
 * - `loadPage`：换过滤 / 首次开始 / 恢复 → 从环尾 `backward` 取一窗命中作为新窗口。
 * - `catchUp`：实时水位 → `forward` 取窗口游标之后的命中；积压超过一窗则回退为取环尾一窗。
 * - `loadOlder` / `loadNewer`：滚动分页（向前/向后）。
 */

import { logQuery, type LogFilter, type LogQueryPage, type LogQueryRequest } from "@yohu/api";

import { sessionWire, toSessionFilter } from "./filter";
import type { LogUiState } from "./log-model";
import { sessionCaptureIsLive } from "./session-chrome";
import { sessionById } from "./session-lifecycle";
import { docCap } from "./viewport";

const PAGE = 500;

export type ViewportPageApi = {
  loadPage: (id: number) => Promise<void>;
  catchUp: (id: number) => Promise<void>;
  loadOlder: (id: number) => Promise<void>;
  loadNewer: (id: number) => Promise<void>;
  /** 设备环清空等状态转移会使当前页响应失效，但会话仍可继续使用。 */
  invalidateSession: (id: number) => void;
  /** 会话关闭时撤销所有在途页请求，避免响应回写并释放飞行表条目。 */
  forgetSession: (id: number) => void;
};

export type ViewportPageDeps = {
  resetRingCursor: (id: number) => void;
  setLastSeen: (id: number, seq: number) => void;
  appendRingLines: (id: number, lines: readonly import("@yohu/api").LogLine[], force?: boolean) => void;
  prependWindow: (id: number, lines: readonly import("@yohu/api").LogLine[]) => void;
  firstSeqOf: (id: number) => number | null;
  lastSeqOf: (id: number) => number | null;
  narrowVisible: (id: number) => void;
};

function filterOf(session: Parameters<typeof toSessionFilter>[0]): LogFilter {
  return sessionWire(toSessionFilter(session));
}

type ViewportFlight = {
  epoch: number;
  older: Promise<void> | null;
  newer: Promise<void> | null;
  catchUp: Promise<void> | null;
  catchUpAgain: boolean;
};

export function createViewportPage(state: LogUiState, deps: ViewportPageDeps): ViewportPageApi {
  const flights = new Map<number, ViewportFlight>();

  function flightOf(id: number): ViewportFlight {
    const existing = flights.get(id);
    if (existing) return existing;
    const created: ViewportFlight = {
      epoch: 0,
      older: null,
      newer: null,
      catchUp: null,
      catchUpAgain: false,
    };
    flights.set(id, created);
    return created;
  }

  function refreshEpoch(id: number): number {
    const flight = flightOf(id);
    flight.epoch += 1;
    flight.catchUpAgain = false;
    return flight.epoch;
  }

  function isCurrent(id: number, epoch: number): boolean {
    const flight = flights.get(id);
    return flight !== undefined && flight.epoch === epoch && sessionById(state, id) !== undefined;
  }

  async function pageOf(req: LogQueryRequest): Promise<LogQueryPage> {
    return logQuery(req);
  }

  function baseReq(id: number, direction: LogQueryRequest["direction"], from_seq: number, to_seq: number, limit: number): LogQueryRequest | null {
    const session = sessionById(state, id);
    if (!session?.serial || !sessionCaptureIsLive(session) || session.fromSeq < 0) return null;
    return { serial: session.serial, filter: filterOf(session), from_seq, to_seq, limit, direction };
  }

  async function loadPage(id: number): Promise<void> {
    const epoch = refreshEpoch(id);
    const req = baseReq(id, "backward", Number.MAX_SAFE_INTEGER, 0, docCap(state.bufferCapacity));
    if (!req) return;
    const page = await pageOf(req);
    if (!isCurrent(id, epoch)) return;
    if (page.ring_empty) {
      // 环已空（设备缓冲被清）：保留已画窗口并按新过滤重筛，不冲空。
      deps.narrowVisible(id);
      return;
    }
    deps.resetRingCursor(id);
    deps.setLastSeen(id, page.ring_last_seq);
    if (page.lines.length > 0) deps.appendRingLines(id, page.lines, true);
  }

  async function catchUpOnce(id: number, epoch: number): Promise<void> {
    const session = sessionById(state, id);
    if (!session) return;
    const cap = docCap(state.bufferCapacity);
    const from = Math.max(0, session.lastSeenSeq + 1);
    const req = baseReq(id, "forward", from, Number.MAX_SAFE_INTEGER, cap);
    if (!req) return;
    const page = await pageOf(req);
    if (!isCurrent(id, epoch)) return;
    if (page.has_more) {
      // 积压超过一窗：直接取环尾一窗（视口只需最近内容）。
      await loadPage(id);
      return;
    }
    deps.setLastSeen(id, page.ring_last_seq);
    if (page.lines.length > 0) deps.appendRingLines(id, page.lines, false);
  }

  function catchUp(id: number): Promise<void> {
    const flight = flightOf(id);
    if (flight.catchUp) {
      flight.catchUpAgain = true;
      return flight.catchUp;
    }
    const run = (async () => {
      do {
        flight.catchUpAgain = false;
        await catchUpOnce(id, flight.epoch);
      } while (flight.catchUpAgain);
    })();
    flight.catchUp = run;
    void run.then(
      () => {
        if (flight.catchUp === run) flight.catchUp = null;
      },
      () => {
        if (flight.catchUp === run) flight.catchUp = null;
      },
    );
    return run;
  }

  async function loadOlderOnce(id: number, epoch: number): Promise<void> {
    const first = deps.firstSeqOf(id);
    if (first === null || first <= 0) return;
    const req = baseReq(id, "backward", first - 1, 0, PAGE);
    if (!req) return;
    const page = await pageOf(req);
    if (!isCurrent(id, epoch)) return;
    if (page.lines.length > 0) deps.prependWindow(id, page.lines);
  }

  function loadOlder(id: number): Promise<void> {
    const flight = flightOf(id);
    if (flight.older) return flight.older;
    const epoch = flight.epoch;
    const run = loadOlderOnce(id, epoch);
    flight.older = run;
    void run.then(
      () => {
        if (flight.older === run) flight.older = null;
      },
      () => {
        if (flight.older === run) flight.older = null;
      },
    );
    return run;
  }

  async function loadNewerOnce(id: number, epoch: number): Promise<void> {
    const last = deps.lastSeqOf(id);
    if (last === null) return;
    const req = baseReq(id, "forward", last + 1, Number.MAX_SAFE_INTEGER, PAGE);
    if (!req) return;
    const page = await pageOf(req);
    if (!isCurrent(id, epoch)) return;
    if (page.has_more) {
      // 这一页不是尾页时，直接重建尾部窗口。只把已返回的一页写入 lastSeen
      // 会让恢复跟滚漏掉后续页，使用 loadPage 统一收敛到环尾。
      await loadPage(id);
      return;
    }
    // ring_last_seq 是原始环水位，过滤后也要推进到它，避免只有未命中过滤的
    // 新行时反复从旧游标扫描。has_more=true 的分支已交给 loadPage 处理。
    deps.setLastSeen(id, page.ring_last_seq);
    if (page.lines.length > 0) deps.appendRingLines(id, page.lines, false);
  }

  function loadNewer(id: number): Promise<void> {
    const flight = flightOf(id);
    if (flight.newer) return flight.newer;
    const epoch = flight.epoch;
    const run = loadNewerOnce(id, epoch);
    flight.newer = run;
    void run.then(
      () => {
        if (flight.newer === run) flight.newer = null;
      },
      () => {
        if (flight.newer === run) flight.newer = null;
      },
    );
    return run;
  }

  function forgetSession(id: number): void {
    flights.delete(id);
  }

  function invalidateSession(id: number): void {
    const flight = flights.get(id);
    if (!flight) return;
    flight.epoch += 1;
    flight.catchUpAgain = false;
  }

  return { loadPage, catchUp, loadOlder, loadNewer, invalidateSession, forgetSession };
}
