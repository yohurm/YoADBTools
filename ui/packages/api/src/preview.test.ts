import { describe, expect, it } from "vitest";

import { previewAssetUrl } from "./preview";
import { PREVIEW_WINDOW_QUERY, previewWindowRequestFromLocation, previewWindowUrl } from "./preview-window";
import { EVENT_NAMES, type AppEvent, type PreviewDescriptor, type PreviewProgress } from "./types";

describe("文件预览协议", () => {
  it("资源 URL 只走 asset protocol 转换", () => {
    expect(previewAssetUrl("C:\\Users\\me\\cache\\previews\\a.mp4")).toContain("asset://localhost/");
  });

  it("事件名和负载镜像包含 generation 对账键", () => {
    const progress: PreviewProgress = {
      id: 4,
      serial: "S1",
      generation: 9,
      state: "running",
      preview_kind: "video",
      bytes: 12,
      total: 100,
    };
    const event: AppEvent = { kind: "previewProgress", ...progress };
    expect(EVENT_NAMES.previewProgress).toBe("preview/progress");
    expect(event.generation).toBe(9);
  });

  it("媒体描述符只承载受控缓存路径", () => {
    const descriptor: PreviewDescriptor = {
      id: 4,
      name: "a.mp4",
      kind: "video",
      mime: "video/mp4",
      size: 12,
      truncated: false,
      asset_path: "C:\\Users\\me\\cache\\previews\\a.mp4",
    };
    expect(descriptor.asset_path).toContain("cache\\previews");
    expect(descriptor.text).toBeUndefined();
  });

  it("独立窗口请求可以安全往返 URL", () => {
    const request = {
      serial: "S1",
      generation: 3,
      path: "/sdcard/src/main.ts",
      entry: {
        name: "main.ts",
        kind: "file" as const,
        size: 42,
        permission: "-rw-r--r--",
        mtime: "2026-12-21 10:00:00",
      },
    };
    const url = previewWindowUrl(request, "http://localhost/index.html?old=1");
    const parsed = previewWindowRequestFromLocation({ search: new URL(url, "http://localhost").search });
    expect(new URL(url, "http://localhost").searchParams.has(PREVIEW_WINDOW_QUERY)).toBe(true);
    expect(parsed).toEqual(request);
  });

  it("无效独立窗口请求回退到主工作台", () => {
    expect(previewWindowRequestFromLocation({ search: "?yohuPreview=%7B%22serial%22%3A%22%22%7D" })).toBeUndefined();
  });
});
