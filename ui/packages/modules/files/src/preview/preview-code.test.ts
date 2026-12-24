import { describe, expect, it, vi } from "vitest";
import { fireEvent, render } from "@solidjs/testing-library";

import { CODE_HIGHLIGHT_LIMIT, codeLanguageForName } from "./preview-code";
import { highlightRows } from "./preview-highlight";
import { CodePreview } from "./CodePreview";
import { CodeViewport } from "./CodeViewport";

describe("代码预览语言和高亮", () => {
  it("按源码扩展名选择常见语言", () => {
    expect(codeLanguageForName("main.tsx")).toBe("typescript");
    expect(codeLanguageForName("server.py")).toBe("python");
    expect(codeLanguageForName("Cargo.RS")).toBe("rust");
    expect(codeLanguageForName("notes.txt")).toBeUndefined();
  });

  it("整篇着色保留跨行注释、空行、制表符及 Unicode，标记只影响样式", () => {
    const source = "/* 一\n\t😀 */\n\nconst x = '<script>'";
    const rows = highlightRows(source, "typescript");
    expect(rows?.[1]?.[0]?.className).toBe("hljs-comment");
    expect(rows?.[2]).toEqual([]);
    const lines = source.split("\n");
    const { container } = render(() => CodeViewport({ lines, rows }));
    expect(container.querySelector(".hljs-keyword")?.textContent).toBe("const");
    expect(container.querySelector("script")).toBeNull();
    expect([...container.querySelectorAll(".yohu-files__code-line-text")].map(el => el.textContent)).toEqual(lines);
  });

  it("XML 标签、属性名与属性值分开标记", () => {
    const source = '<node index="0" text="上下文"/>';
    const rows = highlightRows(source, "xml");
    const { container } = render(() => CodeViewport({ lines: [source], rows }));
    expect(container.querySelector(".hljs-name")?.textContent).toBe("node");
    expect(container.querySelector(".hljs-attr")?.textContent).toBe("index");
    expect(container.querySelector(".hljs-string")?.textContent).toBe('"0"');
    expect(container.querySelector(".yohu-files__code-line")?.textContent).toBe(source);
  });

  it("大文件和未注册语言直接使用纯文本", () => {
    expect(highlightRows("x".repeat(CODE_HIGHLIGHT_LIMIT + 1), "typescript")).toBeUndefined();
    expect(highlightRows("abc", "missing-language")).toBeUndefined();
  });

  it("万行文档只挂载可见区，滚动复用重叠行并同步行号", async () => {
    const source = Array.from({ length: 10000 }, (_, i) => "line " + (i + 1)).join("\n");
    const { container } = render(() => CodePreview({ name: "many.txt", source }));
    const view = container.querySelector(".yohu-scroller__view")!;
    const line = container.querySelector('[data-line="15"]');
    expect(line).toBeTruthy();
    expect(container.querySelectorAll(".yohu-files__code-line").length).toBeLessThan(50);
    fireEvent.wheel(view, { deltaY: 22 * 10 });
    await vi.waitFor(() => expect(container.querySelector(".yohu-files__code-line-number")?.textContent).toBe("3"));
    expect(container.querySelector('[data-line="15"]')).toBe(line);
    fireEvent.wheel(view, { deltaY: 22 * 48 });
    await vi.waitFor(() => expect(container.querySelector('[data-line="59"]')?.textContent).toBe("line 59"));
    expect(container.querySelector('[data-line="1"]')).toBeNull();
    expect(container.querySelector(".yohu-files__code-gutter")?.textContent).toContain("59");
  });
});
