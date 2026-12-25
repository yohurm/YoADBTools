/** 已通过查询过滤的有界文档，按页提交。行数组只读，避免为历史行建立 Solid 代理。 */
import type { LogLine } from "@yohu/api";
import type { LogSessionState } from "./log-model";
import { collapseStack, stackFrameMessage, type ViewRow } from "./stack";

export const SESSION_NEVER_STARTED = -1;
export const EMPTY_VIEW_ROWS: readonly ViewRow[] = Object.freeze([]);
export const captureStarted = (fromSeq: number) => fromSeq >= 0;

export function nextDiscardFromSeq(from: number, visible: number | undefined, seen: number): number {
  return from < 0 ? from : Math.max(from, (visible ?? -1) + 1, seen + 1);
}

export function trimRows(rows: readonly ViewRow[], cap: number): readonly ViewRow[] {
  return rows.length > cap ? rows.slice(-cap) : rows;
}

export function signalCountOf(rows: readonly ViewRow[]): number {
  return rows.reduce((sum, row) => sum + Number(!!row.signal), 0);
}

export function panelFromLines(lines: readonly LogLine[], cap: number): readonly ViewRow[] {
  return lines.length ? Object.freeze(trimRows(collapseStack(lines), cap)) : EMPTY_VIEW_ROWS;
}

export type WindowState = Pick<LogSessionState, "visible" | "docShift" | "signalCount" | "hasNewer">;

export function replaceWindow(visible: readonly ViewRow[]): WindowState {
  return { visible: Object.freeze(visible), signalCount: signalCountOf(visible), docShift: 0, hasNewer: false };
}

/** 连续的堆栈帧跨 IPC 批次时只重算边界行。 */
export function appendWindow(
  previous: WindowState,
  lines: readonly LogLine[],
  cap: number,
  hasNewer = false,
): WindowState {
  const before = previous.visible;
  const last = before.at(-1);
  const added = collapseStack(lines);
  const first = added[0];
  const joined = last && first && stackFrameMessage(last.line.msg) && stackFrameMessage(first.line.msg);
  const keep = before.length - (joined ? 1 : 0);
  if (joined) {
    added[0] = { ...last, collapsedAfter: (last.collapsedAfter ?? 0) + 1 + (first.collapsedAfter ?? 0) };
  }
  const drop = Math.max(0, keep + added.length - cap);
  const tail = added.slice(Math.max(0, drop - keep));
  const visible = Object.freeze(before.slice(drop, keep).concat(tail));
  const signalCount = previous.signalCount - signalCountOf(before.slice(0, Math.min(drop, keep)))
    - Number(!!joined && !!last.signal) + signalCountOf(tail);
  return { visible, signalCount, docShift: previous.docShift + drop, hasNewer };
}

export function prependWindow(previous: WindowState, lines: readonly LogLine[], cap: number): WindowState {
  const older = collapseStack(lines).slice(-cap);
  const rows = older.concat(previous.visible);
  const visible = Object.freeze(rows.slice(0, cap));
  return {
    visible,
    signalCount: signalCountOf(visible),
    docShift: previous.docShift - older.length,
    hasNewer: previous.hasNewer || rows.length > cap,
  };
}
