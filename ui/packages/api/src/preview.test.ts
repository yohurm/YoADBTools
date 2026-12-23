import { describe, expect, it } from "vitest";

import { previewAssetUrl } from "./preview";
import { EVENT_NAMES, type AppEvent, type PreviewContext, type PreviewDescriptor, type PreviewProgress } from "./types";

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

  it("预览上下文只携带跨模块 DTO 字段", () => {
    const context: PreviewContext = {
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
    expect(context.entry.name).toBe("main.ts");
    expect(context.serial).toBe("S1");
  });
});
