import { describe, expect, it } from "vitest";

import { classifyText, isAsciiPrintable } from "./classify";
import { TEXT_FLUSH_IDLE_MS, TextBuffer } from "./text";

describe("文本分类", () => {
  it("纯 ASCII 可打印走 Text", () => {
    expect(isAsciiPrintable("hello 123!")).toBe(true);
    expect(classifyText("hello")).toBe("text");
  });

  it("CJK / emoji 走剪贴板", () => {
    expect(classifyText("中文")).toBe("clipboard");
    expect(classifyText("🙂")).toBe("clipboard");
  });

  it("控制符不走 Text", () => {
    expect(classifyText("a\nb")).toBe("clipboard");
  });

  it("空串无动作", () => {
    expect(classifyText("")).toBeNull();
  });
});

describe("IME 缓冲", () => {
  it("组合期不产出，组合结束才产出", () => {
    const buf = new TextBuffer();
    buf.begin();
    expect(buf.update("中")).toEqual([]);
    expect(buf.isComposing).toBe(true);
    expect(buf.end("中文")).toEqual(["中文"]);
    expect(buf.isComposing).toBe(false);
  });

  it("非组合期直接键入即产出", () => {
    const buf = new TextBuffer();
    expect(buf.type("ab")).toEqual(["ab"]);
  });

  it("空闲 flush 只在非组合期生效", () => {
    const buf = new TextBuffer();
    buf.begin();
    buf.update("x");
    expect(buf.flush()).toEqual([]);
    buf.end("");
    const buf2 = new TextBuffer();
    buf2.type("y");
    expect(buf2.flush()).toEqual([]);
  });

  it("TEXT_FLUSH_IDLE_MS 是正数产品常量", () => {
    expect(TEXT_FLUSH_IDLE_MS).toBeGreaterThan(0);
  });
});
