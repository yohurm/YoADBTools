import { describe, expect, it, vi } from "vitest";

import { mirrorStageMenu, type MirrorStageMenuCtx } from "./menu";

/**
 * P1-n / P1-o 的菜单谓词断言。
 *
 * `control=false`（仅显示）时，六个控制项必须 `disabled`；
 * 截图与全屏按各自谓词可用；动作分发到 ctx 上对应的回调。
 */

function ctx(over: Partial<MirrorStageMenuCtx> = {}): MirrorStageMenuCtx {
  return {
    control: true,
    pictureReady: true,
    playbackReady: true,
    keyboardCapture: false,
    back: vi.fn(),
    home: vi.fn(),
    appSwitch: vi.fn(),
    copy: vi.fn(),
    cut: vi.fn(),
    kinds: [],
    paste: vi.fn(),
    screenshot: vi.fn(),
    fullscreen: vi.fn(),
    toggleKeyboard: vi.fn(),
    ...over,
  };
}

function item(id: string, c: MirrorStageMenuCtx) {
  const found = mirrorStageMenu.items(c).find((i) => i.id === id);
  if (!found) throw new Error(`缺少菜单项 ${id}`);
  return found;
}

const CONTROL_ITEMS = ["back", "home", "app-switch", "copy", "cut", "paste", "keyboard"];

describe("投屏舞台菜单", () => {
  it("control=false：六个控制项全部 disabled", () => {
    const c = ctx({ control: false });
    for (const id of CONTROL_ITEMS) {
      expect(item(id, c).disabled, id).toBe(true);
    }
  });

  it("control=true：控制项全部可用", () => {
    const c = ctx();
    for (const id of CONTROL_ITEMS) {
      expect(item(id, c).disabled, id).toBe(false);
    }
  });

  it("截图只认 pictureReady", () => {
    expect(item("screenshot", ctx({ pictureReady: false })).disabled).toBe(true);
    // 控制关不影响截图（截图不注入）。
    expect(item("screenshot", ctx({ control: false, pictureReady: true })).disabled).toBe(false);
  });

  it("全屏只认 playbackReady", () => {
    expect(item("fullscreen", ctx({ playbackReady: false })).disabled).toBe(true);
    expect(item("fullscreen", ctx({ control: false, playbackReady: true })).disabled).toBe(false);
  });

  it("键盘项文案随捕获状态切换", () => {
    expect(item("keyboard", ctx({ keyboardCapture: false })).label).toBe("开启键盘捕获");
    expect(item("keyboard", ctx({ keyboardCapture: true })).label).toBe("关闭键盘捕获");
  });

  it("菜单按摘要展示意图，只有显式选择才发送 Enter", () => {
    const c = ctx({ kinds: ["text", "files"] });
    const ids = mirrorStageMenu.items(c).map((i) => i.id);
    expect(ids).toContain("text");
    expect(ids).toContain("files");
    expect(ids).not.toContain("image");
    mirrorStageMenu.onSelect("paste", c);
    mirrorStageMenu.onSelect("paste_and_send", c);
    expect(c.paste).toHaveBeenNthCalledWith(1, "auto");
    expect(c.paste).toHaveBeenNthCalledWith(2, "paste_and_send");
  });

  it("选中动作分发到对应回调", () => {
    const c = ctx();
    const cases: [string, keyof MirrorStageMenuCtx][] = [
      ["back", "back"],
      ["home", "home"],
      ["app-switch", "appSwitch"],
      ["copy", "copy"],
      ["cut", "cut"],
      ["paste", "paste"],
      ["screenshot", "screenshot"],
      ["fullscreen", "fullscreen"],
      ["keyboard", "toggleKeyboard"],
    ];
    for (const [id, handler] of cases) {
      mirrorStageMenu.onSelect(id as never, c);
      expect(c[handler], id).toHaveBeenCalledTimes(1);
    }
  });

  it("场景 id 与文档一致", () => {
    expect(mirrorStageMenu.id).toBe("mirror.stage");
  });
});
