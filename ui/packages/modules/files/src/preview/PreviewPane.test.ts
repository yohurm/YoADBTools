import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const source = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewPane.tsx"), "utf8");
const contentSource = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewContent.tsx"), "utf8");

describe("预览媒体控件", () => {
  it("通过上下文接入，不直接依赖文件列表 store", () => {
    expect(source).toContain("context: Accessor<PreviewContext | undefined>");
    expect(source).toContain("createPreviewStore()");
    expect(source).not.toContain("listingStore");
    expect(source).not.toContain("../model");
  });

  it("使用 asset URL、原生控件和延迟加载", () => {
    expect(contentSource).toContain("previewAssetUrl(props.descriptor.asset_path)");
    expect(contentSource).toContain("controls");
    expect(contentSource).toContain('preload="metadata"');
    expect(contentSource).toContain("playsinline");
    expect(contentSource).toContain("onError={() => setFailed(true)}");
  });

  it("媒体失败时提供系统打开回退文案", () => {
    expect(contentSource).toContain("当前 WebView 无法解码此媒体");
    expect(contentSource).toContain("filesPreviewOpenExternal(props.descriptor.id)");
    expect(contentSource).toContain("下载文件");
  });

  it("提供独立窗口入口", () => {
    expect(source).toContain('icon="window-restore"');
    expect(source).toContain("onOpenWindow");
  });
});
