import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const source = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewPane.tsx"), "utf8");

describe("预览媒体控件", () => {
  it("使用 asset URL、原生控件和延迟加载", () => {
    expect(source).toContain("previewAssetUrl(path)");
    expect(source).toContain("controls");
    expect(source).toContain('preload="metadata"');
    expect(source).toContain("playsinline");
    expect(source).toContain("onError={() => setFailedAssetId(descriptor.id)}");
  });

  it("媒体失败时提供系统打开回退文案", () => {
    expect(source).toContain("当前 WebView 无法解码此媒体");
    expect(source).toContain("filesPreviewOpenExternal(descriptor().id)");
    expect(source).toContain("下载文件");
  });
});
