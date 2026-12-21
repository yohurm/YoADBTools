import { convertFileSrc } from "@tauri-apps/api/core";

/** 把后端限定在预览缓存目录内的路径转换为 Tauri asset URL。 */
export function previewAssetUrl(path: string): string {
  return convertFileSrc(path);
}
