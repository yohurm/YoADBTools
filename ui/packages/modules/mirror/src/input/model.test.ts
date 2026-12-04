import { describe, expect, it } from "vitest";
import type { MirrorInputEvent } from "@yohu/api";

import { mergeBatch, onlyDroppable } from "./model";

function move(x: number): MirrorInputEvent {
  return { kind: "pointer", phase: "move", button: "primary", x, y: x, shift: false };
}

describe("输入合并", () => {
  it("连续 move 折叠为最后一个", () => {
    const out = mergeBatch([move(1), move(2), move(3)]);
    expect(out).toHaveLength(1);
    expect(out[0]).toEqual(move(3));
  });

  it("down/up 不合并、不丢", () => {
    const down: MirrorInputEvent = { kind: "pointer", phase: "down", button: "primary", x: 1, y: 2, shift: false };
    const up: MirrorInputEvent = { kind: "pointer", phase: "up", button: "primary", x: 1, y: 2, shift: false };
    expect(mergeBatch([down, move(1), move(2), up])).toEqual([down, move(2), up]);
  });

  it("连续 wheel 累加", () => {
    const a: MirrorInputEvent = { kind: "wheel", x: 1, y: 1, h: 0, v: 1 };
    const b: MirrorInputEvent = { kind: "wheel", x: 2, y: 2, h: 0, v: 2 };
    const out = mergeBatch([a, b]);
    expect(out).toHaveLength(1);
    expect(out[0]).toEqual({ kind: "wheel", x: 2, y: 2, h: 0, v: 3 });
  });

  it("move 之间的 key 不被吞", () => {
    const key: MirrorInputEvent = {
      kind: "key",
      code: "KeyA",
      down: true,
      repeat: false,
      meta: { ctrl: false, alt: false, shift: false, meta: false },
    };
    expect(mergeBatch([move(1), key, move(2)])).toEqual([move(1), key, move(2)]);
  });

  it("只有 move/wheel 的批可整批丢弃；含离散事件则不可", () => {
    expect(onlyDroppable([move(1), { kind: "wheel", x: 0, y: 0, h: 0, v: 1 }])).toBe(true);
    expect(
      onlyDroppable([move(1), { kind: "device_key", key: "home" }]),
    ).toBe(false);
  });
});
