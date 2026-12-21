import { common, createLowlight } from "lowlight";

/** 高亮上限，避免把大型源码同步解析阻塞文件页。 */
export const CODE_HIGHLIGHT_LIMIT = 512 * 1024;

const lowlight = createLowlight(common);
type HighlightNode = ReturnType<typeof lowlight.highlight>["children"][number];

const LANGUAGE_BY_EXTENSION: Record<string, string> = {
  c: "c",
  cc: "cpp",
  cpp: "cpp",
  cs: "csharp",
  css: "css",
  go: "go",
  h: "c",
  hpp: "cpp",
  ini: "ini",
  java: "java",
  js: "javascript",
  jsx: "javascript",
  json: "json",
  kt: "kotlin",
  less: "less",
  lua: "lua",
  md: "markdown",
  markdown: "markdown",
  php: "php",
  pl: "perl",
  ps1: "powershell",
  py: "python",
  r: "r",
  rb: "ruby",
  rs: "rust",
  scss: "scss",
  sh: "bash",
  sql: "sql",
  swift: "swift",
  toml: "ini",
  ts: "typescript",
  tsx: "typescript",
  vb: "vbnet",
  xml: "xml",
  yaml: "yaml",
  yml: "yaml",
};

export function codeLanguageForName(name: string): string | undefined {
  const extension = name.split(".").pop()?.toLowerCase();
  return extension ? LANGUAGE_BY_EXTENSION[extension] : undefined;
}

export function highlightCode(source: string, language: string): HighlightNode[] | undefined {
  if (source.length > CODE_HIGHLIGHT_LIMIT || !lowlight.registered(language)) return undefined;
  try {
    return lowlight.highlight(language, source).children;
  } catch {
    return undefined;
  }
}

export function highlightNodeClass(node: HighlightNode): string | undefined {
  if (node.type !== "element") return undefined;
  const className = node.properties?.className;
  if (Array.isArray(className)) return className.join(" ");
  return typeof className === "string" ? className : undefined;
}
