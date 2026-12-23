import { describe, expect, it, vi } from "vitest";

import { paneDelta, YoPaneResizer } from "./PaneResizer";
import { fireEvent, render } from "@solidjs/testing-library";

function pointer(el: HTMLElement, type: "pointerdown" | "pointermove" | "pointerup", clientX: number): void {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clientX", { configurable: true, value: clientX });
  Object.defineProperty(event, "button", { configurable: true, value: 0 });
  Object.defineProperty(event, "pointerId", { configurable: true, value: 1 });
  el.dispatchEvent(event);
}

describe("YoPaneResizer", () => {
  it("右侧面板向左拖动时变宽，向右拖动时变窄", () => {
    expect(paneDelta("end", 300, 260)).toBe(40);
    expect(paneDelta("end", 300, 340)).toBe(-40);
    expect(paneDelta("start", 300, 340)).toBe(40);
  });

  it("使用独立的面板分隔线语义", () => {
    const { container } = render(() => (
      <YoPaneResizer value={240} minWidth={180} maxWidth={520} side="end" label="调节预览栏宽度" />
    ));
    const handle = container.querySelector(".yohu-pane-resizer");
    expect(handle?.getAttribute("role")).toBe("separator");
    expect(handle?.getAttribute("aria-orientation")).toBe("vertical");
    expect(handle?.getAttribute("aria-valuenow")).toBe("240");
    expect(handle?.getAttribute("data-side")).toBe("end");
  });

  it("拖动事件按面板方向回写绝对宽度", () => {
    const onWidthChange = vi.fn();
    const { container } = render(() => (
      <YoPaneResizer value={240} minWidth={180} maxWidth={520} side="end" onWidthChange={onWidthChange} />
    ));
    const handle = container.querySelector(".yohu-pane-resizer") as HTMLElement;
    pointer(handle, "pointerdown", 300);
    pointer(handle, "pointermove", 260);
    pointer(handle, "pointerup", 260);
    expect(onWidthChange).toHaveBeenCalledWith(240, "start");
    expect(onWidthChange).toHaveBeenCalledWith(280, "move");
    expect(onWidthChange).toHaveBeenCalledWith(280, "end");
  });

  it("键盘方向与鼠标方向一致", () => {
    const onWidthChange = vi.fn();
    const { container } = render(() => (
      <YoPaneResizer value={240} minWidth={180} maxWidth={520} side="end" onWidthChange={onWidthChange} />
    ));
    const handle = container.querySelector(".yohu-pane-resizer") as HTMLElement;
    fireEvent.keyDown(handle, { key: "ArrowLeft" });
    expect(onWidthChange).toHaveBeenCalledWith(248, "end");
    fireEvent.keyDown(handle, { key: "Home" });
    expect(onWidthChange).toHaveBeenCalledWith(180, "end");
  });
});
