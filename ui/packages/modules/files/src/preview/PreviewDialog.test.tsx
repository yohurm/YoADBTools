import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@solidjs/testing-library";

import type { PreviewContext } from "./preview-model";

vi.mock("@yohu/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@yohu/api")>();
  return {
    ...actual,
    filesPreviewOpen: vi.fn(() => new Promise(() => undefined)),
    filesPreviewGet: vi.fn(),
    filesPreviewCancel: vi.fn(async () => undefined),
    filesPreviewClear: vi.fn(),
    onPreviewProgress: vi.fn(async () => () => undefined),
  };
});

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
});
