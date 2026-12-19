import { beforeEach, describe, expect, it, vi } from "vitest";

import type { LogLine, LogQueryPage } from "@yohu/api";
import { makeSession } from "./session-lifecycle";
import type { LogUiState } from "./log-model";
import { createViewportPage } from "./viewport-page";

const logQuery = vi.hoisted(() => vi.fn());
vi.mock("@yohu/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@yohu/api")>()),
  logQuery,
}));

const line = (seq: number): LogLine => ({
  seq,
  ts: "2026-01-01 00:00:00.000",
  pid: 1,
  tid: 1,
  level: "I",
  tag: "T",
  msg: `m${seq}`,
});

const page = (lines: LogLine[], last = lines.at(-1)?.seq ?? 0): LogQueryPage => ({
  serial: "S1",
  lines,
  has_more: false,
  ring_empty: false,
  ring_first_seq: 0,
  ring_last_seq: last,
});

function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

function fixture() {
  const state: LogUiState = {
    serial: "S1",
    devices: {},
    sessions: [],
    activeSessionId: null,
    bufferCapacity: 1_000,
  };
  const session = makeSession(state, { kind: "all" }, "System", "S1");
  session.capturing = true;
  session.fromSeq = 0;
  session.visible = [{ line: line(10) }];
  state.sessions = [session];
  state.activeSessionId = session.id;
  const appended: number[][] = [];
  const prepended: number[][] = [];
  const seen: number[] = [];
  const api = createViewportPage(state, {
    resetRingCursor: () => undefined,
    setLastSeen: (_id, seq) => seen.push(seq),
    appendRingLines: (_id, lines) => appended.push(lines.map((item) => item.seq)),
    prependWindow: (_id, lines) => prepended.push(lines.map((item) => item.seq)),
    firstSeqOf: () => state.sessions[0]?.visible[0]?.line.seq ?? null,
    lastSeqOf: () => state.sessions[0]?.visible.at(-1)?.line.seq ?? null,
    narrowVisible: () => undefined,
  });
  return { state, api, appended, prepended, seen, id: session.id };
}

beforeEach(() => logQuery.mockReset());

describe("viewport page runtime ordering", () => {
  it("触顶重复通知只保留一个 older 请求和一次前插", async () => {
    const { api, prepended, id } = fixture();
    const pending = deferred<LogQueryPage>();
    logQuery.mockReturnValueOnce(pending.promise);

    const first = api.loadOlder(id);
    const second = api.loadOlder(id);
    expect(second).toBe(first);
    expect(logQuery).toHaveBeenCalledTimes(1);

    pending.resolve(page([line(9), line(8)]));
    await first;
    expect(prepended).toEqual([[9, 8]]);
  });

  it("过滤重载开始后，旧页响应不得覆盖新窗口", async () => {
    const { api, appended, id } = fixture();
    const oldPage = deferred<LogQueryPage>();
    const newPage = deferred<LogQueryPage>();
    logQuery.mockReturnValueOnce(oldPage.promise).mockReturnValueOnce(newPage.promise);

    const oldRequest = api.loadPage(id);
    const newRequest = api.loadPage(id);
    newPage.resolve(page([line(20)], 20));
    await newRequest;
    oldPage.resolve(page([line(19)], 19));
    await oldRequest;

    expect(appended).toEqual([[20]]);
  });

  it("catchUp 同飞行期间再次触发会在首页完成后用最新游标再追一次", async () => {
    const { api, state, appended, id } = fixture();
    const firstPage = deferred<LogQueryPage>();
    const secondPage = deferred<LogQueryPage>();
    logQuery.mockReturnValueOnce(firstPage.promise).mockReturnValueOnce(secondPage.promise);

    const run = api.catchUp(id);
    const again = api.catchUp(id);
    expect(again).toBe(run);
    firstPage.resolve(page([line(11)], 11));
    await Promise.resolve();
    state.sessions[0]!.lastSeenSeq = 11;
    secondPage.resolve(page([line(12)], 12));
    await run;

    expect(logQuery).toHaveBeenCalledTimes(2);
    expect(appended).toEqual([[11], [12]]);
  });

  it("向下分页遇到多页时收敛到尾部，并推进原始环水位", async () => {
    const { api, appended, seen, id } = fixture();
    logQuery.mockReturnValueOnce(Promise.resolve({ ...page([line(11)], 20), has_more: true }));
    logQuery.mockReturnValueOnce(Promise.resolve(page([line(19), line(20)], 20)));

    await api.loadNewer(id);

    expect(logQuery).toHaveBeenCalledTimes(2);
    expect(appended).toEqual([[19, 20]]);
    expect(seen).toEqual([20]);
  });

  it("清环使在途向下页失效，旧响应不能回写窗口", async () => {
    const { api, appended, id } = fixture();
    const pending = deferred<LogQueryPage>();
    logQuery.mockReturnValueOnce(pending.promise);

    const run = api.loadNewer(id);
    api.invalidateSession(id);
    pending.resolve(page([line(11)], 11));
    await run;

    expect(appended).toEqual([]);
  });
});
