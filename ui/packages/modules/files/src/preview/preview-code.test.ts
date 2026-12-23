import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { render } from "@solidjs/testing-library";

import { CODE_HIGHLIGHT_LIMIT, codeLanguageForName, highlightCode } from "./preview-code";
import { CodePreview } from "./CodePreview";

const source = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "CodePreview.tsx"), "utf8");

describe("代码预览语言和高亮", () => {
  it("按源码扩展名选择常见语言", () => {
    expect(codeLanguageForName("main.tsx")).toBe("typescript");
    expect(codeLanguageForName("server.py")).toBe("python");
    expect(codeLanguageForName("Cargo.RS")).toBe("rust");
    expect(codeLanguageForName("notes.txt")).toBeUndefined();
  });

  it("返回虚拟节点树而不是 HTML 字符串", () => {
    const tree = highlightCode("const value = 1", "typescript");
    expect(tree?.some((node) => node.type === "element")).toBe(true);
    expect(JSON.stringify(tree)).toContain("hljs-keyword");
    expect(JSON.stringify(tree)).toContain("const");
  });

  it("大文件回退纯文本", () => {
    expect(highlightCode("x".repeat(CODE_HIGHLIGHT_LIMIT + 1), "typescript")).toBeUndefined();
  });

  it("渲染结果保留源码换行而不是压成一行", () => {
    const { container } = render(() => CodePreview({ name: "main.ts", source: "const one = 1;\n\nconst two = 2;" }));
    expect([...container.querySelectorAll(".yohu-files__code-line-text")].map((line) => line.textContent).join("\n")).toBe("const one = 1;\n \nconst two = 2;");
  });

  it("虚拟视口只挂可见行，并向滚轴声明内容尺", () => {
    expect(source).toContain("extent={() => ({");
    expect(source).toContain("block: props.lines.length * CODE_LINE_HEIGHT");
    expect(source).toContain("inline: contentWidth()");
    expect(source).toContain("visibleLines");
    expect(source).toContain("onOffset={(block, inline)");
  });
});
