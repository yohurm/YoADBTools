import { render } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";

import { YoSplitView, clampSize, deltaFor } from "./SplitView";

function firePointer(el: HTMLElement, type: "pointerdown" | "pointermove" | "pointerup", clientX: number): void {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clientX", { configurable: true, value: clientX });
  Object.defineProperty(event, "button", { configurable: true, value: 0 });
  Object.defineProperty(event, "pointerId", { configurable: true, value: 1 });
  el.dispatchEvent(event);
}

describe("YoSplitView", () => {
  it("用单一网格输出主区、分隔器和预览区", () => {
    const { container } = render(() => <YoSplitView open size={300} minSize={240} maxSize={560} main={<div>list</div>} aside={<div>preview</div>} />);
    expect(container.querySelector(".yohu-split-view__main")?.textContent).toBe("list");
    expect(container.querySelector(".yohu-split-view__aside")?.textContent).toBe("preview");
    expect(container.querySelector('[role="separator"]')?.getAttribute("aria-valuenow")).toBe("300");
  });

  it("end 侧向左拖动扩大预览栏并限制边界", () => {
    expect(deltaFor("end", 800, 700)).toBe(100);
    expect(clampSize(100, 240, 560)).toBe(240);
    expect(clampSize(700, 240, 560)).toBe(560);
    const onSizeChange = vi.fn();
    const { container } = render(() => <YoSplitView open size={300} minSize={240} maxSize={560} onSizeChange={onSizeChange} main={<div />} aside={<div />} />);
    const divider = container.querySelector('[role="separator"]') as HTMLElement;
    firePointer(divider, "pointerdown", 800);
    firePointer(divider, "pointermove", 700);
    firePointer(divider, "pointerup", 700);
    expect(onSizeChange).not.toHaveBeenCalledWith(400, "move");
    expect(onSizeChange).toHaveBeenLastCalledWith(400, "end");
  });

  it("pointer resize batches the local track and commits only the end phase", async () => {
    const changes: Array<{ size: number; phase: string }> = [];
    const { container } = render(() => (
      <YoSplitView
        open
        size={300}
        minSize={240}
        maxSize={560}
        label="预览"
        onSizeChange={(size, phase) => changes.push({ size, phase })}
        main={<div>main</div>}
        aside={<div>aside</div>}
      />
    ));
    const divider = container.querySelector('[role="separator"]') as HTMLElement;
    firePointer(divider, "pointerdown", 800);
    firePointer(divider, "pointermove", 720);
    await vi.waitFor(() => {
      expect(container.querySelector<HTMLElement>(".yohu-split-view")?.style.getPropertyValue("grid-template-columns")).toContain("380px");
    });
    expect(changes.at(-1)).toEqual({ size: 300, phase: "start" });
    firePointer(divider, "pointerup", 720);
    expect(changes.at(-1)).toEqual({ size: 380, phase: "end" });
  });
});
