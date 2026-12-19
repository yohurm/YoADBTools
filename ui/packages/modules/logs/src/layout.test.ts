import { describe, expect, it } from "vitest";

import { Density } from "@yohu/ui";
import {
  DEFAULT_LOG_DISPLAY_COLUMNS,
  formatColumns,
} from "./editor/format";
import { ALL_LOG_DISPLAY_COLUMNS, defaultFormatOptions, headerWidth } from "./editor/format-columns";
import { dataRowHeight, logClipContentWidth } from "./layout";
import { logsChromeActions } from "./logs-chrome-actions";

describe("日志显示列", () => {
  it("默认 STANDARD：时间/BOTH/Tag/App/级别，headerWidth=100", () => {
    const options = defaultFormatOptions(DEFAULT_LOG_DISPLAY_COLUMNS);
    expect(headerWidth(options)).toBe(100);
    expect(formatColumns(options).map((c) => c.key)).toEqual([
      "ts",
      "pid",
      "tag",
      "app",
      "level",
      "msg",
    ]);
  });

  it("PID+TID 合成 ProcessThread BOTH，打开 UID 后 header 加 9", () => {
    const options = defaultFormatOptions(ALL_LOG_DISPLAY_COLUMNS);
    expect(formatColumns(options).map((c) => c.key)).toEqual([
      "ts",
      "uid",
      "pid",
      "tag",
      "app",
      "level",
      "msg",
    ]);
    expect(headerWidth(options)).toBe(109);
  });

  it("关闭元数据列后消息仍在", () => {
    const display = { ...DEFAULT_LOG_DISPLAY_COLUMNS, ts: false, uid: false, tag: false, app: false };
    const options = defaultFormatOptions(display);
    expect(formatColumns(options).map((c) => c.key)).toEqual(["pid", "level", "msg"]);
    expect(headerWidth(options)).toBe(12 + 4);
  });

  it("全部元数据关闭只剩消息", () => {
    const display = { ts: false, uid: false, pid: false, tid: false, tag: false, app: false, level: false };
    const options = defaultFormatOptions(display);
    expect(headerWidth(options)).toBe(0);
    expect(formatColumns(options).map((c) => c.key)).toEqual(["msg"]);
  });

  it("页眉功能栏按采集态增删，不直切 Show", () => {
    expect(logsChromeActions({ capturing: false, overflowed: false })).toEqual([
      "capture",
      "clear",
      "clear-device",
      "export",
    ]);
    expect(logsChromeActions({ capturing: true, overflowed: false })).toEqual([
      "capture",
      "pause",
      "clear",
      "clear-device",
      "export",
    ]);
    expect(logsChromeActions({ capturing: true, overflowed: true })).toEqual([
      "capture",
      "pause",
      "clear",
      "clear-device",
      "export",
      "overflow",
    ]);
  });
});

describe("clip 内容宽（Soft-Wrap 关才横滑）", () => {
  it("clip 按最长行 + 1 列折 px，给 VirtualList 声明 inner 宽", () => {
    expect(logClipContentWidth("clip", 120, 8)).toBe(968);
  });

  it("wrap 吃视口软折，不声明横滑宽", () => {
    expect(logClipContentWidth("wrap", 500, 8)).toBe(0);
  });

  it("chPx 未测到（0）时不猜宽度", () => {
    expect(logClipContentWidth("clip", 120, 0)).toBe(0);
  });

  it("无行（maxChars 0 / 负）不声明横滑宽", () => {
    expect(logClipContentWidth("clip", 0, 8)).toBe(0);
    expect(logClipContentWidth("clip", -5, 10)).toBe(0);
  });
});
