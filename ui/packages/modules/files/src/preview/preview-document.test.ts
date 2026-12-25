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

  it("保留引号中的大于号和注释内的标签", () => {
    expect(formatXmlDocument('<a><!-- <b/> --><node text="x > y"/></a>')).toBe(
      '<a>\n  <!-- <b/> -->\n  <node text="x > y"/>\n</a>',
    );
  });

  it("保留带缩进的 XML、混合正文和未完成的属性", () => {
    for (const input of ["<a>\n\n\t<b/>\n</a>\n", "<a> one <b/> two </a>", '<a text=">']) {
      expect(formatXmlDocument(input)).toBe(input);
    }
  });

  it("深层转储限制生成的缩进，不改变实际闭合层级", () => {
    const lines = formatXmlDocument("<a>".repeat(100) + "</a>".repeat(100)).split("\n");
    expect(lines).toHaveLength(200);
    expect(lines[99]?.trimStart()).toBe("<a>");
    expect(lines[99]!.length).toBeLessThan(30);
    expect(lines.at(-1)).toBe("</a>");
  });

  it("单行 XML 的叶子文本保留实体和空格", () => {
    expect(formatXmlDocument("<r><a> 1  &gt;  0 </a><b/></r>")).toBe("<r>\n  <a> 1  &gt;  0 </a>\n  <b/>\n</r>");
    const preserve = '<r xml:space="preserve">   <b/>   </r>';
    expect(formatXmlDocument(preserve)).toBe(preserve);
  });
});
