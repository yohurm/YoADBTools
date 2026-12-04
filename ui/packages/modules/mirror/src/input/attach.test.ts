import { describe, expect, it } from "vitest";

import { buttonOf, mirrorPointerCaptures, mirrorPointerReleases, pointerEvent } from "./attach";

/**
 * P0-a / P1-c / P1-d / P1-h 的 **DOM 适配层**断言。
 *
 * `attach.ts` 是唯一的 DOM ↔ 语义事件翻译点：捕获谓词决定「拖出舞台还收不收
 * move/up」，`buttonOf` 决定右键/中键/第 4/5 键能不能被认出来。这两件事错了，
 * 壳里的策略再对也收不到事件。
 */

describe("指针捕获谓词", () => {
  it("只有 down 抓捕获（move 不抓）", () => {
    expect(mirrorPointerCaptures("down")).toBe(true);
    expect(mirrorPointerCaptures("move")).toBe(false);
    expect(mirrorPointerCaptures("up")).toBe(false);
    expect(mirrorPointerCaptures("cancel")).toBe(false);
  });

  it("up 与 cancel 都释放捕获", () => {
    expect(mirrorPointerReleases("up")).toBe(true);
    expect(mirrorPointerReleases("cancel")).toBe(true);
    expect(mirrorPointerReleases("down")).toBe(false);
    expect(mirrorPointerReleases("move")).toBe(false);
  });
});

describe("buttonOf：DOM button → 语义按钮", () => {
  it("0..4 逐个映射，顺序与 DOM 规范一致", () => {
    expect(buttonOf(0)).toBe("primary");
    // DOM 1 是**中键**（不是 secondary）——写反会让中键变成右键。
    expect(buttonOf(1)).toBe("middle");
    expect(buttonOf(2)).toBe("secondary");
    expect(buttonOf(3)).toBe("fourth");
    expect(buttonOf(4)).toBe("fifth");
  });

  it("未知按钮返回 null（不猜）", () => {
    expect(buttonOf(5)).toBeNull();
    expect(buttonOf(-1)).toBeNull();
    expect(buttonOf(99)).toBeNull();
  });

  it("五个语义按钮两两不同（映射表没有撞车）", () => {
    const mapped = [0, 1, 2, 3, 4].map(buttonOf);
    expect(new Set(mapped).size).toBe(5);
  });
});

describe("pointerEvent：语义事件形状", () => {
  it("字段与 MirrorInputEvent.pointer 契约一致", () => {
    expect(pointerEvent("down", "secondary", 12, 34, true)).toEqual({
      kind: "pointer",
      phase: "down",
      button: "secondary",
      x: 12,
      y: 34,
      shift: true,
    });
  });

  it("坐标原样透传，不做取整或缩放（换算在壳）", () => {
    const event = pointerEvent("move", "primary", 10.6, 20.4, false);
    expect(event).toMatchObject({ x: 10.6, y: 20.4 });
  });

  it("shift 默认不丢：false 也显式写入", () => {
    const event = pointerEvent("up", "primary", 0, 0, false);
    expect(event).toHaveProperty("shift", false);
  });
});
