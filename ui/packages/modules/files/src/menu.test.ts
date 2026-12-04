import { describe, expect, it, vi } from "vitest";

import { createKindTitle } from "./create-kind";
import { filesListMenu, type FilesListMenuCtx } from "./menu";
import { RENAME_TITLE } from "./rename";

/** 菜单 ctx 的最小夹具：动作全给 `vi.fn()`，标志默认关。 */
function menuCtx(overrides: Partial<FilesListMenuCtx> = {}): FilesListMenuCtx {
  return {
    canDownload: false,
    canDelete: false,
    canCopy: false,
    canRename: false,
    newFile: vi.fn(),
    newDir: vi.fn(),
    download: vi.fn(),
    copy: vi.fn(),
    cut: vi.fn(),
    paste: vi.fn(),
    copyPath: vi.fn(),
    rename: vi.fn(),
    remove: vi.fn(),
    ...overrides,
  };
}

describe("filesListMenu", () => {
  it("无选中时下载/复制/剪切/复制路径/重命名/删除禁用，粘贴恒可用", () => {
    const items = filesListMenu.items(menuCtx());
    expect(items.map((item) => item.id)).toEqual([
      "new-file",
      "new-dir",
      "download",
      "copy",
      "cut",
      "paste",
      "copy-path",
      "rename",
      "delete",
    ]);
    for (const id of ["download", "copy", "cut", "copy-path", "rename", "delete"]) {
      expect(items.find((item) => item.id === id)?.disabled, id).toBe(true);
    }
    // 粘贴不做异步可用性判定（ADR-v6-051 §11）：空剪贴板由动作内 toast。
    expect(items.find((item) => item.id === "paste")?.disabled).toBeFalsy();
    expect(items.find((item) => item.id === "new-file")?.label).toBe(createKindTitle("file"));
    expect(items.find((item) => item.id === "new-dir")?.label).toBe(createKindTitle("dir"));
    expect(items.find((item) => item.id === "rename")?.label).toBe(RENAME_TITLE);
    expect(items.find((item) => item.id === "delete")?.danger).toBe(true);
  });

  it("单选一行才放开重命名", () => {
    const ctx = menuCtx({ canDelete: true, canCopy: true, canRename: true });
    expect(filesListMenu.items(ctx).find((item) => item.id === "rename")?.disabled).toBe(false);
    expect(
      filesListMenu.items({ ...ctx, canRename: false }).find((item) => item.id === "rename")
        ?.disabled,
    ).toBe(true);
  });

  it("复制与剪切共用 canCopy", () => {
    const on = filesListMenu.items(menuCtx({ canCopy: true }));
    expect(on.find((item) => item.id === "copy")?.disabled).toBe(false);
    expect(on.find((item) => item.id === "cut")?.disabled).toBe(false);
    expect(on.find((item) => item.id === "copy-path")?.disabled).toBe(false);
  });

  it("onSelect 分发给对应 ctx 动作", () => {
    const ctx = menuCtx({ canDownload: true, canDelete: true, canCopy: true, canRename: true });
    for (const id of ["copy", "cut", "paste", "copy-path", "rename", "delete"] as const) {
      filesListMenu.onSelect(id, ctx);
    }
    expect(ctx.copy).toHaveBeenCalledTimes(1);
    expect(ctx.cut).toHaveBeenCalledTimes(1);
    expect(ctx.paste).toHaveBeenCalledTimes(1);
    expect(ctx.copyPath).toHaveBeenCalledTimes(1);
    expect(ctx.rename).toHaveBeenCalledTimes(1);
    expect(ctx.remove).toHaveBeenCalledTimes(1);
  });

  it("复制与复制路径是两个动作", () => {
    // 「复制」写多格式（ADR-v6-051）；「复制路径」只写纯文本，老习惯不破。
    const ctx = menuCtx({ canCopy: true });
    filesListMenu.onSelect("copy", ctx);
    expect(ctx.copy).toHaveBeenCalledTimes(1);
    expect(ctx.copyPath).not.toHaveBeenCalled();
    filesListMenu.onSelect("copy-path", ctx);
    expect(ctx.copyPath).toHaveBeenCalledTimes(1);
    expect(ctx.copy).toHaveBeenCalledTimes(1);
  });
});
