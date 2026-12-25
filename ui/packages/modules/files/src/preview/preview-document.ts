import type { PreviewTextFormat } from "@yohu/api";

export interface PreviewDocument {
  source: string;
  lines: string[];
  language?: string;
  formattedXml: boolean;
}

function normalizeNewlines(source: string): string {
  return source.replace(/\r\n?/g, "\n");
}

/** 只展开压成一行的 XML。保留已有排版、混合文本和不完整的标签。 */
export function formatXmlDocument(source: string): string {
  const normalized = normalizeNewlines(source);
  const input = normalized.trim();
  if (!input.startsWith("<") || input.includes("\n") || /\bxml:space\s*=/.test(input)) return normalized;

  // 引号内的 >、注释和处理指令均不能作为标签边界。粘滞匹配避免跳过内容。
  const token = /<!--[\s\S]*?-->|<\?[\s\S]*?\?>|<\/?[\w:.-]+(?:[^"'<>]|"[^"]*"|'[^']*')*>/y;
  const lines: string[] = [];
  let depth = 0;
  let offset = 0;
  while (offset < input.length) {
    const tokenStart = offset;
    token.lastIndex = offset;
    const tag = token.exec(input)?.[0];
    if (!tag) return normalized;
    offset = token.lastIndex;
    const opening = !/^<[!?/]/.test(tag) && !tag.endsWith("/>");
    let leaf = false;
    if (opening) {
      const end = input.indexOf("<", offset);
      if (end > offset && input.startsWith("</", end)) {
        token.lastIndex = end;
        const closing = token.exec(input)?.[0];
        if (!closing || closing.slice(2, -1).trim() !== tag.slice(1).split(/[\s>]/, 1)[0]) return normalized;
        offset = token.lastIndex;
        leaf = true;
      }
    }
    if (tag.startsWith("</")) {
      if (!depth) return normalized;
      depth--;
    }
    // 仅限制生成的缩进，深层节点的实际层级仍用于闭合。避免深层转储膨胀成二次方。
    lines.push("  ".repeat(Math.min(depth, 12)) + input.slice(tokenStart, offset));
    if (opening && !leaf) depth++;
    while (input[offset] === " " || input[offset] === "\t") offset++;
  }
  return depth === 0 ? lines.join("\n") : normalized;
}

export function createPreviewDocument(name: string, source: string, format?: PreviewTextFormat, language?: string): PreviewDocument {
  const original = normalizeNewlines(source);
  const xml = format === "xml" || (format == null && (language === "xml" || /\.xml$/i.test(name)));
  const normalized = xml ? formatXmlDocument(original) : original;
  return { source: normalized, lines: normalized.split("\n"), language, formattedXml: xml && original !== normalized };
}
