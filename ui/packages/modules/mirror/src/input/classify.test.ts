import { describe, expect, it } from "vitest";

import { classifyText, isAsciiPrintable } from "./classify";

/**
 * 分流策略（ADR-v6-052 §6）。
 *
 * 服务端 `injectText` 走 `KeyCharacterMap`，非 ASCII 拿不到字形会**逐字丢弃**——
 * 静默丢字是最坏的结果，所以只要有一个非 ASCII 就整段改走剪贴板。
 */
describe("isAsciiPrintable", () => {
  it("空串不算可打印", () => {
    expect(isAsciiPrintable("")).toBe(false);
  });

  it("纯 ASCII 可见字符通过", () => {
    expect(isAsciiPrintable("Hello, World! 123 ~")).toBe(true);
  });

  it("空格是 0x20，属于可打印", () => {
    expect(isAsciiPrintable(" ")).toBe(true);
  });

  it("DEL(0x7f) 与制表/换行都不算", () => {
    expect(isAsciiPrintable("\u007f")).toBe(false);
    expect(isAsciiPrintable("\t")).toBe(false);
    expect(isAsciiPrintable("\n")).toBe(false);
    expect(isAsciiPrintable("\r")).toBe(false);
  });

  it("CJK 与 emoji 不通过", () => {
    expect(isAsciiPrintable("中")).toBe(false);
    expect(isAsciiPrintable("a中")).toBe(false);
    expect(isAsciiPrintable("🙂")).toBe(false);
  });
});

describe("classifyText", () => {
  it("空串无动作", () => {
    expect(classifyText("")).toBeNull();
  });

  it("纯 ASCII 走 Text", () => {
    expect(classifyText("adb devices")).toBe("text");
  });

  it("含一个 CJK 就整段走剪贴板", () => {
    expect(classifyText("adb 设备")).toBe("clipboard");
  });

  it("emoji 走剪贴板", () => {
    expect(classifyText("done ✅")).toBe("clipboard");
  });

  it("换行也走剪贴板（INJECT_TEXT 送不了控制符）", () => {
    expect(classifyText("line1\nline2")).toBe("clipboard");
  });
});
