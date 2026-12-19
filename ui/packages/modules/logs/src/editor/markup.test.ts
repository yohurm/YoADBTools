import { describe, expect, it } from "vitest";

import { formatMessage, DEFAULT_LOG_DISPLAY_COLUMNS } from "./format";
import { defaultFormatOptions } from "./format-columns";
import { markupPaintIsInk, markupPaintIsMark, markupPaintIsWash, markupRunsFromRanges, markupWashCells } from "./markup-model";
import { nameMarkupRuns } from "./markup-policy";

import type { LogLine } from "@yohu/api";

function line(over: Partial<LogLine> = {}): LogLine {
  return {
    seq: 1,
    ts: "2026-01-01 12:00:00.000",
    pid: 100,
    tid: 200,
    level: "I",
    tag: "Yohu",
    msg: "hello",
    ...over,
  };
}

const shown = defaultFormatOptions(DEFAULT_LOG_DISPLAY_COLUMNS);
describe("MarkupModel 与 Formatter 解耦", () => {
  it("Yohu Debug 级别是 wash，尾空格不进 run", () => {
    const painted = formatMessage(line({ level: "D" }), shown);
    const runs = markupRunsFromRanges(painted.ranges);
    const level = painted.ranges.find((range) => range.kind === "level" && range.tone);
    expect(level?.tone).toBe("wash");
    expect(runs.some((run) => run.from === level?.start && run.to === level?.end && run.paint.kind === "wash")).toBe(
      true,
    );
    const trail = painted.ranges.find((range) => range.kind === "level" && !range.tone);
    expect(trail).toBeTruthy();
    expect(runs.some((run) => run.from === trail?.start && run.to === trail?.end)).toBe(false);
  });

  it("Yohu 与 Logcat 已知级别都是 wash", () => {
    const fatal = markupRunsFromRanges(formatMessage(line({ level: "F" }), shown).ranges);
    expect(fatal.some((run) => run.paint.kind === "wash")).toBe(true);
    const logcat = markupRunsFromRanges(
      formatMessage(line({ level: "D" }), { ...shown, scheme: "logcat" }).ranges,
    );
    expect(logcat.some((run) => run.paint.kind === "wash")).toBe(true);
  });
});

describe("Markup 名", () => {
  it("ink / wash / mark 映射到 ::highlight 名，不写色值", () => {
    const debug = formatMessage(line({ level: "D" }), shown);
    const named = nameMarkupRuns(markupRunsFromRanges(debug.ranges));
    expect(named.some((run) => run.name === "yohu-wash-level-d")).toBe(true);
    expect(named.some((run) => run.name === "yohu-ink-level-d")).toBe(true);
    const fatal = formatMessage(line({ level: "F" }), shown);
    expect(nameMarkupRuns(markupRunsFromRanges(fatal.ranges)).some((run) => run.name === "yohu-wash-level-f")).toBe(
      true,
    );
    const logcat = formatMessage(line({ level: "D" }), { ...shown, scheme: "logcat" });
    expect(
      nameMarkupRuns(markupRunsFromRanges(logcat.ranges)).some((run) => run.name === "yohu-wash-logcat-level-d-bg"),
    ).toBe(true);
  });
});
