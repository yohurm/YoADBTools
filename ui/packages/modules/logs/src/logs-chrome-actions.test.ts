import { describe, expect, it } from "vitest";

import {
  logsChromeActions,
  logsChromeIsCapture,
  logsChromeIsClear,
  logsChromeIsClearDevice,
  logsChromeIsExport,
  logsChromeIsPause,
} from "./logs-chrome-actions";

describe("日志页眉动作", () => {
  it("采集中才有暂停，滞后才有溢出标记", () => {
    expect(logsChromeActions({ capturing: false, overflowed: false })).toEqual([
      "capture",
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

  it("采集、暂停、清空、清设备、导出各判一次", () => {
    expect(logsChromeIsCapture("capture")).toBe(true);
    expect(logsChromeIsPause("pause")).toBe(true);
    expect(logsChromeIsClear("clear")).toBe(true);
    expect(logsChromeIsClearDevice("clear-device")).toBe(true);
    expect(logsChromeIsExport("export")).toBe(true);
    expect(logsChromeIsPause("overflow")).toBe(false);
    expect(logsChromeIsClear("clear-device")).toBe(false);
  });
});
