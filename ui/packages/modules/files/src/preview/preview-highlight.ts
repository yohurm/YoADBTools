import { common, createLowlight } from "lowlight";
import { CODE_HIGHLIGHT_LIMIT, type HighlightRows } from "./preview-code";

const lowlight = createLowlight(common);
type Node = ReturnType<typeof lowlight.highlight>["children"][number];

/** 整篇解析保留跨行词法上下文。只传样式段，不把源文件转换为 HTML。 */
export function highlightRows(source: string, language: string): HighlightRows | undefined {
  if (source.length > CODE_HIGHLIGHT_LIMIT || !lowlight.registered(language)) return undefined;
  const rows: HighlightRows = [[]];
  let column = 0;
  function visit(node: Node, inherited = ""): void {
    if (node.type === "element") {
      const classes = node.properties.className;
      const name = Array.isArray(classes) ? classes.join(" ") : classes;
      for (const child of node.children) visit(child, typeof name === "string" ? name : inherited);
    } else if (node.type === "text") {
      const parts = node.value.split("\n");
      for (let i = 0; i < parts.length; i++) {
        if (i) {
          rows.push([]);
          column = 0;
        }
        const part = parts[i]!;
        if (!part.length) continue;
        column += part.length;
        const row = rows[rows.length - 1]!;
        const previous = row.at(-1);
        if (previous?.className === inherited) previous.end = column;
        else row.push({ end: column, className: inherited });
      }
    }
  }
  try {
    for (const node of lowlight.highlight(language, source).children) visit(node);
    return rows;
  } catch {
    return undefined;
  }
}
