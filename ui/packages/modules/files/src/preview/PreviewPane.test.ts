import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const source = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewPane.tsx"), "utf8");
const bodySource = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewBody.tsx"), "utf8");
const dialogSource = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewDialog.tsx"), "utf8");
const contentSource = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "PreviewContent.tsx"), "utf8");

describe("预览媒体控件", () => {
  it("通过上下文接入，不直接依赖文件列表 store", () => {
    expect(source).toContain("context: Accessor<PreviewContext | undefined>");
    expect(bodySource).toContain("context: Accessor<PreviewContext | undefined>");
    expect(bodySource).toContain("createPreviewStore()");
    expect(source).not.toContain("listingStore");
    expect(bodySource).not.toContain("listingStore");
    expect(source).not.toContain("../model");
    expect(bodySource).not.toContain("../model");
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

  it("提供应用内弹窗预览入口", () => {
    expect(source).toContain('icon="window-restore"');
    expect(source).toContain('title="弹窗预览"');
    expect(source).toContain("onExpand");
    expect(source).not.toContain("onOpenWindow");
  });

  it("弹窗是应用内 YoDialog，不创建原生窗口", () => {
    expect(dialogSource).toContain("YoDialog");
    expect(dialogSource).toContain("PreviewBody");
    expect(dialogSource).toContain("width={880}");
    expect(dialogSource).toContain("height={640}");
    expect(dialogSource).toContain("onClose={props.onClose}");
    expect(dialogSource).not.toContain("WebviewWindow");
  });
});
