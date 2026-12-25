import { describe, expect, it } from "vitest";

import type { LogLine } from "@yohu/api";

import {
  appendWindow, prependWindow, replaceWindow, EMPTY_VIEW_ROWS, nextDiscardFromSeq, captureStarted,
  panelFromLines, signalCountOf, trimRows,
} from "./panel";
import { collapseStack } from "./stack";
import { EXPORT_NEEDS_CAPTURE, sessionHasCapture } from "./workspace";

const line = (seq: number, over: Partial<LogLine> = {}): LogLine => ({
  seq,
  ts: "2026-01-01 00:00:00.000",
  pid: 100,
  tid: 1,
  level: "I",
  tag: "T",
  msg: "m",
  ...over,
});

describe("panel 游标", () => {
  it("清空把 fromSeq 推过已见与镜像末 seq", () => {
    expect(nextDiscardFromSeq(0, 4, 9)).toBe(10);
    expect(nextDiscardFromSeq(0, undefined, 9)).toBe(10);
    expect(nextDiscardFromSeq(3, 1, 1)).toBe(3);
    expect(nextDiscardFromSeq(-1, 4, 9)).toBe(-1);
  });
});

describe("panel 选择", () => {
  it("trimRows 只裁尾部容量；未超 cap 保持同一引用", () => {
    const rows = collapseStack([line(0), line(1), line(2)]);
    expect(trimRows(rows, 2).map((r) => r.line.seq)).toEqual([1, 2]);
    expect(trimRows(rows, 10)).toBe(rows);
    expect(panelFromLines([], 10)).toBe(EMPTY_VIEW_ROWS);
  });

  it("多次前插累计偏移并限制尾部，向下分页恢复中间行", () => {
    const initial = replaceWindow(panelFromLines([line(3), line(4), line(5)], 3));
    const first = prependWindow(initial, [line(2)], 3);
    const second = prependWindow(first, [line(1)], 3);
    expect(second.docShift).toBe(-2);
    expect(second.hasNewer).toBe(true);
    expect(second.visible.map(r => r.line.seq)).toEqual([1, 2, 3]);
    const next = appendWindow(second, [line(4)], 3, true);
    expect(next.visible.map(r => r.line.seq)).toEqual([2, 3, 4]);
    expect(next.docShift).toBe(-1);
  });

  it("跨批次合并堆栈帧并保留未变行身份", () => {
    const current = replaceWindow(panelFromLines([line(0), line(1, { msg: "at a()" })], 10));
    const next = appendWindow(current, [line(2, { msg: "at b()" }), line(3)], 10);
    expect(next.visible[0]).toBe(current.visible[0]);
    expect(next.visible[1]?.collapsedAfter).toBe(1);
    expect(next.visible.map(r => r.line.seq)).toEqual([0, 1, 3]);
  });

  it("持续写入 10 万行，信号计数与有界文档一致，未变的行不重新构造", () => {
    let doc = replaceWindow(EMPTY_VIEW_ROWS);
    for (let seq = 0; seq < 100000; seq += 100) {
      const prev = doc;
      const batch = Array.from({ length: 100 }, (_, i) =>
        line(seq + i, i === 1 ? { level: "E", tag: "AndroidRuntime", msg: "FATAL EXCEPTION: main" } : {}));
      doc = appendWindow(doc, batch, 2000);
      if (prev.visible.length === 2000 && prev.visible[100] !== doc.visible[0]) throw Error("重建了未变行");
      if (doc.signalCount !== signalCountOf(doc.visible)) throw Error("信号计数漂移");
    }
    expect(doc.signalCount).toBe(20);
    expect(doc.visible).toHaveLength(2000);
    expect(doc.docShift).toBe(98000);
  });
});

describe("panel 派生", () => {
  it("panelFromLines 折叠行；信号计数由 signalCountOf 单点派生", () => {
    const visible = panelFromLines(
      [line(0, { level: "E", tag: "AndroidRuntime", msg: "FATAL EXCEPTION: main" })],
      100,
    );
    expect(visible).toHaveLength(1);
    expect(signalCountOf(visible)).toBe(1);
  });

  it("信号计数跟裁剪后的可见行，不累计已滚出的崩溃", () => {
    const visible = panelFromLines(
      [
        line(0, { level: "E", tag: "AndroidRuntime", msg: "FATAL EXCEPTION: main" }),
        line(1, { msg: "ok" }),
        line(2, { msg: "still ok" }),
      ],
      2,
    );
    expect(visible.map((r) => r.line.seq)).toEqual([1, 2]);
    expect(signalCountOf(visible)).toBe(0);
  });
});

describe("sessionHasCapture", () => {
  it("没设备或从未开始都不能导出", () => {
    expect(captureStarted(-1)).toBe(false);
    expect(captureStarted(0)).toBe(true);
    expect(sessionHasCapture(null)).toBe(false);
    expect(sessionHasCapture({ serial: null, fromSeq: 0 })).toBe(false);
    expect(sessionHasCapture({ serial: "S1", fromSeq: -1 })).toBe(false);
    expect(sessionHasCapture({ serial: "S1", fromSeq: 0 })).toBe(true);
    expect(EXPORT_NEEDS_CAPTURE).toBe("请先选择设备并采集日志");
  });
});
