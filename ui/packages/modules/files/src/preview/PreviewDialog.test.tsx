import { describe, expect, it, vi } from "vitest";
import { createSignal } from "solid-js";
import { filesPreviewCancel, filesPreviewGet, filesPreviewOpen } from "@yohu/api";
import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";

import type { PreviewContext } from "./preview-model";

vi.mock("@yohu/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@yohu/api")>();
  return {
    ...actual,
    previewAssetUrl: () => "asset://localhost/preview.png",
    filesPreviewOpen: vi.fn(() => new Promise(() => undefined)),
    filesPreviewGet: vi.fn(),
    filesPreviewCancel: vi.fn(async () => undefined),
    filesPreviewClear: vi.fn(),
    onPreviewProgress: vi.fn(async () => () => undefined),
  };
});

import { PreviewPane } from "./PreviewPane";
import { PreviewDialog } from "./PreviewDialog";

const CONTEXT: PreviewContext = {
  serial: "S1",
  generation: 3,
  path: "/sdcard/readme.txt",
  entry: { name: "readme.txt", kind: "file", size: 4, permission: "-rw-r--r--", mtime: "2026-12-21 10:00:00" },
};

describe("PreviewDialog 应用内弹窗", () => {
  it("open=false 时不渲染对话框", () => {
    render(() => <PreviewDialog open={() => false} context={() => CONTEXT} onClose={() => {}} />);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(filesPreviewOpen).not.toHaveBeenCalled();
  });

  it("open 时用 YoDialog 打开当前文件预览，关闭按钮回调 onClose", () => {
    const onClose = vi.fn();
    render(() => <PreviewDialog open={() => true} context={() => CONTEXT} onClose={onClose} />);
    const dialog = screen.getByRole("dialog");
    expect(dialog).toBeTruthy();
    expect(document.body.textContent).toContain("预览");
    expect(document.body.textContent).toContain("readme.txt");
    fireEvent.click(screen.getByRole("button", { name: "关闭" }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("未选择文件时禁用放大入口", () => {
    render(() => <PreviewPane context={() => undefined} onExpand={() => {}} />);
    expect((screen.getByRole("button", { name: "弹窗预览" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("图片弹窗用标题标识文件，保留媒体操作区", async () => {
    const entry = { ...CONTEXT.entry, name: "preview.png" };
    const context = { ...CONTEXT, path: "/sdcard/preview.png", entry };
    vi.mocked(filesPreviewOpen).mockResolvedValueOnce({ serial: "S1", generation: 3, id: 80 });
    vi.mocked(filesPreviewGet).mockResolvedValueOnce({
      id: 80, name: entry.name, kind: "image", size: 4, truncated: false, asset_path: "preview.png",
    });
    render(() => <PreviewDialog open={() => true} context={() => context} onClose={() => {}} />);
    const dialog = await screen.findByRole("dialog", { name: /preview.png/ });
    await within(dialog).findByRole("button", { name: "用系统打开" });
    expect(dialog.querySelector("img")?.getAttribute("src")).toBe("asset://localhost/preview.png");
    expect(dialog.querySelector(".yohu-files__preview-summary")).toBeNull();
  });

  it("侧栏和弹窗独立读取，关闭、重新打开和 Escape 不影响侧栏", async () => {
    let ticket = 100;
    vi.mocked(filesPreviewOpen).mockImplementation(async ({ serial, generation }) => ({ serial, generation, id: ++ticket }));
    vi.mocked(filesPreviewGet).mockImplementation(async (id) => ({
      id, name: "readme.txt", kind: "text", size: 4, text: "a\n\nb", truncated: false,
    }));
    const [open, setOpen] = createSignal(false);
    const { container } = render(() => <>
      <PreviewPane context={() => CONTEXT} onExpand={() => setOpen(true)} />
      <PreviewDialog open={open} context={() => CONTEXT} onClose={() => setOpen(false)} />
    </>);
    const pane = await within(container).findByRole("document");
    const trigger = screen.getByRole("button", { name: "弹窗预览" });
    trigger.focus();
    fireEvent.click(trigger);
    const dialog = await screen.findByRole("dialog", { name: /readme.txt/ });
    const code = await within(dialog).findByRole("document");
    expect(code.querySelectorAll("[data-line]")).toHaveLength(3);
    expect(dialog.querySelector(".yohu-files__preview-summary")).toBeNull();
    fireEvent.click(within(dialog).getByRole("button", { name: "关闭" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(filesPreviewCancel).toHaveBeenCalledWith(102);
    expect(document.activeElement).toBe(trigger);
    fireEvent.click(trigger);
    await within(await screen.findByRole("dialog")).findByRole("document");
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(filesPreviewCancel).toHaveBeenCalledWith(103);
    expect(filesPreviewCancel).not.toHaveBeenCalledWith(101);
    expect(within(container).getByRole("document")).toBe(pane);
  });
});
