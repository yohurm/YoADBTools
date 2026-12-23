import type { PreviewTextFormat } from "@yohu/api";

export interface PreviewDocument {
  source: string;
  lines: string[];
  language?: string;
}

function normalizeNewlines(source: string): string {
  return source.replace(/\r\n?/g, "\n");
}

/** XML 设备层级转储通常没有换行。按标签建立稳定的展示层级，不改节点内容。 */
export function formatXmlDocument(source: string): string {
  const tokens = normalizeNewlines(source).match(/<[^>]*>|[^<]+/g) ?? [];
  const lines: string[] = [];
  let depth = 0;
  for (const raw of tokens) {
    const token = raw.trim();
    if (!token) continue;
    if (token.startsWith("</")) depth = Math.max(0, depth - 1);
    lines.push(`${"  ".repeat(depth)}${token}`);
    if (token.startsWith("<") && !token.startsWith("</") && !token.startsWith("<?") && !token.startsWith("<!") && !token.endsWith("/>")) {
      depth += 1;
    }
  }
  return lines.length > 0 ? lines.join("\n") : normalizeNewlines(source);
}

export function createPreviewDocument(name: string, source: string, format?: PreviewTextFormat, language?: string): PreviewDocument {
  const normalized = format === "xml" ? formatXmlDocument(source) : normalizeNewlines(source);
  return { source: normalized, lines: normalized.split("\n"), language };
}
