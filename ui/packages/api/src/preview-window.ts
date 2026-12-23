import { WebviewWindow } from "@tauri-apps/api/webviewWindow";

import type { PreviewWindowRequest } from "./types";

export const PREVIEW_WINDOW_QUERY = "yohuPreview";

let previewWindowSequence = 0;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isPreviewWindowRequest(value: unknown): value is PreviewWindowRequest {
  if (!isRecord(value) || typeof value.serial !== "string" || !Number.isFinite(value.generation)) return false;
  if (typeof value.path !== "string" || !isRecord(value.entry)) return false;
  const entry = value.entry;
  return (
    typeof entry.name === "string" &&
    (entry.kind === "dir" || entry.kind === "file" || entry.kind === "symlink" || entry.kind === "other") &&
    typeof entry.size === "number" &&
    Number.isFinite(entry.size) &&
    typeof entry.permission === "string" &&
    typeof entry.mtime === "string"
  );
}

/** 从窗口 URL 读取独立预览请求。无效载荷直接回退主工作台。 */
export function previewWindowRequestFromLocation(
  location: Pick<Location, "search"> = window.location,
): PreviewWindowRequest | undefined {
  const raw = new URLSearchParams(location.search).get(PREVIEW_WINDOW_QUERY);
  if (!raw) return undefined;
  try {
    const parsed: unknown = JSON.parse(raw);
    return isPreviewWindowRequest(parsed) ? parsed : undefined;
  } catch {
    return undefined;
  }
}

/** 生成同一 SPA 的独立窗口地址，避免把设备路径放进裸 URL。 */
export function previewWindowUrl(
  request: PreviewWindowRequest,
  baseUrl: string = window.location.href,
): string {
  const url = new URL(baseUrl);
  url.search = new URLSearchParams({
    [PREVIEW_WINDOW_QUERY]: JSON.stringify(request),
  }).toString();
  url.hash = "";
  return `${url.pathname}${url.search}`;
}

/** 新建原生预览窗口。每次点击产生独立实例，窗口内部不共享文件页 store。 */
export function openPreviewWindow(request: PreviewWindowRequest): Promise<void> {
  const label = `preview-${Date.now()}-${previewWindowSequence++}`;
  let child: WebviewWindow;
  try {
    child = new WebviewWindow(label, {
      url: previewWindowUrl(request),
      title: `预览 · ${request.entry.name}`,
      width: 960,
      height: 720,
      minWidth: 640,
      minHeight: 480,
      resizable: true,
      decorations: true,
      visible: true,
      focus: true,
      preventOverflow: true,
    });
  } catch (error) {
    return Promise.reject(error);
  }
  return new Promise((resolve, reject) => {
    let settled = false;
    void child.once("tauri://created", () => {
      if (settled) return;
      settled = true;
      resolve();
    });
    void child.once("tauri://error", (event) => {
      if (settled) return;
      settled = true;
      reject(event.payload);
    });
  });
}
