import { describe, expect, it } from "vitest";

import { createPreviewDocument, formatXmlDocument } from "./preview-document";

describe("preview document", () => {
  it("把单行 XML 设备转储格式化成层级行", () => {
    const document = createPreviewDocument("dump.xml", '<hierarchy><node index="0" text="" resource-id="x" /></hierarchy>', "xml", "xml");
    expect(document.lines).toEqual([
      "<hierarchy>",
      '  <node index="0" text="" resource-id="x" />',
      "</hierarchy>",
    ]);
  });

  it("保留代码空行与缩进", () => {
    expect(createPreviewDocument("main.ts", "const a = 1;\n\n  const b = 2;", "code", "typescript").lines).toEqual(["const a = 1;", "", "  const b = 2;"]);
  });

  it("空 XML 回退为换行归一化文本", () => {
    expect(formatXmlDocument("a\r\nb")).toBe("a\nb");
  });
});
