import { entryIsDir, entryIsFile, entryIsSymlink, type PreviewKind, type PreviewWindowRequest } from "@yohu/api";
import { formatByteCount } from "@yohu/ui";

/** 预览组件唯一输入。它不依赖文件列表 store，也不持有目录导航状态。 */
export interface PreviewContext extends PreviewWindowRequest {}

export type PreviewEntry = PreviewWindowRequest["entry"];

export function previewEntryOpensAsDir(kind: PreviewEntry["kind"]): boolean {
  return entryIsDir(kind) || entryIsSymlink(kind);
}

export function previewEntryTypeLabel(entry: PreviewEntry): string {
  if (entryIsDir(entry.kind)) return "目录";
  if (entryIsSymlink(entry.kind)) return "链接";
  const extension = entry.name.split(".").pop();
  if (extension && extension !== entry.name) return extension.toUpperCase();
  return "文件";
}

export function previewEntrySizeText(entry: PreviewEntry): string {
  return entryIsFile(entry.kind) ? formatByteCount(entry.size) : "—";
}

export function previewKindLabel(kind: PreviewKind): string {
  switch (kind) {
    case "text": return "文本";
    case "image": return "图片";
    case "audio": return "音频";
    case "video": return "视频";
    case "unsupported": return "不支持";
    default: return "预览";
  }
}
