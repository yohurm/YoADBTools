/** 限制单次分词和标记传输的文档长度。 */
export const CODE_HIGHLIGHT_LIMIT = 512 * 1024;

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
  cfg: "ini",
  conf: "ini",
  properties: "ini",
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

/** 一行内的语法标记使用 UTF-16 位置，与 JS 字符串切片一致。 */
export interface CodeToken {
  end: number;
  className: string;
}

export type HighlightRows = CodeToken[][];

export interface HighlightRequest {
  source: string;
  language: string;
}
