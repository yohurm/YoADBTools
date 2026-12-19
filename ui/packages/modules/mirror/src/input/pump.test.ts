import { describe, expect, it } from "vitest";
import type { MirrorInputEvent } from "@yohu/api";

import { buttonOf, mirrorPointerCaptures, mirrorPointerReleases } from "./attach";
import { mergeBatch } from "./model";
import { INPUT_BATCH_MAX, INPUT_QUEUE_MAX, InputPump } from "./pump";

describe("指针捕获谓词", () => {
  it("按下抓，抬起/取消放", () => {
    expect(mirrorPointerCaptures("down")).toBe(true);
    expect(mirrorPointerCaptures("move")).toBe(false);
    expect(mirrorPointerReleases("up")).toBe(true);
    expect(mirrorPointerReleases("cancel")).toBe(true);
    expect(mirrorPointerReleases("down")).toBe(false);
  });

  it("DOM button 映射", () => {
    expect(buttonOf(0)).toBe("primary");
    expect(buttonOf(1)).toBe("middle");
    expect(buttonOf(2)).toBe("secondary");
    expect(buttonOf(3)).toBe("fourth");
    expect(buttonOf(4)).toBe("fifth");
    expect(buttonOf(9)).toBeNull();
  });
});

describe("输入队列背压", () => {
  function move(x: number): MirrorInputEvent {
    return { kind: "pointer", phase: "move", button: "primary", x, y: x, shift: false };
  }

  it("超过上限丢最旧 move", () => {
    const pump = new InputPump(() => { throw new Error("意外提前组包"); });
    for (let i = 0; i < INPUT_QUEUE_MAX + 5; i += 1) pump.push(move(i));
    expect(pump.size).toBe(INPUT_QUEUE_MAX);
  });

  it("离散事件不被丢", () => {
    const pump = new InputPump(() => { throw new Error("意外提前组包"); });
    pump.push({ kind: "device_key", key: "home" });
    for (let i = 0; i < INPUT_QUEUE_MAX + 5; i += 1) pump.push(move(i));
    expect(pump.size).toBeLessThanOrEqual(INPUT_QUEUE_MAX);
    // 取一包后能见到 device_key（它不会被丢）。
    const batch = pump.takeBatch();
    expect(batch.some((e) => e.kind === "device_key")).toBe(true);
  });

  it("全为离散事件时按原序提前交出整包，后到的 move 不能挤掉按键", () => {
    const submitted: MirrorInputEvent[] = [];
    const pump = new InputPump((events) => submitted.push(...events));
    const keys = Array.from({ length: INPUT_QUEUE_MAX * 3 }, (_, i): MirrorInputEvent =>
      ({ kind: "device_key", key: i % 3 ? "home" : "back" }));
    pump.pushAll(keys.slice(0, INPUT_QUEUE_MAX));
    pump.push(move(5));
    expect(submitted).toEqual([]);
    pump.pushAll(keys.slice(INPUT_QUEUE_MAX));
    expect(pump.size).toBeLessThanOrEqual(INPUT_QUEUE_MAX);
    while (pump.size) submitted.push(...pump.takeBatch());
    expect(submitted).toEqual(keys);
  });

  it("每包不超过 INPUT_BATCH_MAX 条", () => {
    const pump = new InputPump(() => { throw new Error("意外提前组包"); });
    for (let i = 0; i < INPUT_BATCH_MAX + 10; i += 1) {
      pump.push({ kind: "device_key", key: "home" });
    }
    const batch = pump.takeBatch();
    expect(batch.length).toBeLessThanOrEqual(INPUT_BATCH_MAX);
  });

  it("失焦立即交出取消事件，排队中的移动不会在下次聚焦重放", () => {
    const pump = new InputPump(() => { throw new Error("意外提前组包"); });
    pump.push(move(5));
    expect(pump.release()).toEqual([{ kind: "pointer", phase: "cancel", button: "primary", x: 0, y: 0, shift: false }]);
    expect(pump.takeBatch()).toEqual([]);
  });

  it("取包批内合并 move", () => {
    const pump = new InputPump(() => { throw new Error("意外提前组包"); });
    pump.pushAll([move(1), move(2), move(3)]);
    const batch = pump.takeBatch();
    expect(batch).toEqual(mergeBatch([move(1), move(2), move(3)]));
  });
});
