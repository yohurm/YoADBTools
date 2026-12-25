import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@solidjs/testing-library";
import { createSignal, type Component } from "solid-js";
import { overlayOffset, pointerContentY, rowTopInViewport } from "./reorder-model";
import { YoVirtualList } from "./VirtualList";
import type { YoScrollerHandle } from "./Scroller";
import { scrollerPlaneTransform } from "./scroller-model";
import { virtualNearestScrollTop } from "./virtuallist-model";

Object.defineProperty(HTMLElement.prototype, "setPointerCapture", {
  value: () => undefined,
  writable: true,
  configurable: true,
});
Object.defineProperty(HTMLElement.prototype, "releasePointerCapture", {
  value: () => undefined,
  writable: true,
  configurable: true,
});

const TestRow: Component<{ item: string; index: number }> = (props) => (
  <span data-text={props.item}>{props.item}</span>
);

function makeItems(count: number): string[] {
  return Array.from({ length: count }, (_, i) => `row-${i}`);
}

/** 选择模式测试载体：selectedKey 由父级信号驱动（与真实调用方一致）。 */
function SelectionHarness(props: { count?: number; handle?: (api: YoScrollerHandle) => void }) {
  const [selected, setSelected] = createSignal<string | number | null>(null);
  const items = makeItems(props.count ?? 60);
  return (
    <YoVirtualList
      items={() => items}
      itemHeight={22}
      ariaLabel="测试列表"
      selectedKey={selected}
      onSelectRow={(_, key) => setSelected(key)}
      handle={props.handle}
      renderRow={TestRow}
    />
  );
}

function options(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll('[role="option"]'));
}

function scroller(container: HTMLElement): HTMLElement {
  return container.querySelector(".yohu-scroller__view") as HTMLElement;
}

function captureHandle(): {
  current: YoScrollerHandle | undefined;
  bind: (api: YoScrollerHandle) => void;
} {
  const slot: { current: YoScrollerHandle | undefined; bind: (api: YoScrollerHandle) => void } = {
    current: undefined,
    bind: (api) => {
      slot.current = api;
    },
  };
  return slot;
}

function innerEl(container: HTMLElement): HTMLElement {
  return container.querySelector(".yohu-virtual-list__inner") as HTMLElement;
}

/** jsdom 无 PointerEvent；clientY / pointerId 直接写到 Event 上。 */
function firePointer(
  target: EventTarget,
  type: "pointerdown" | "pointermove" | "pointerup",
  clientY: number,
  pointerId = 1,
): void {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clientY", { configurable: true, value: clientY });
  Object.defineProperty(event, "button", { configurable: true, value: 0 });
  Object.defineProperty(event, "pointerId", { configurable: true, value: pointerId });
  target.dispatchEvent(event);
}

describe("YoVirtualList", () => {
  it("虚拟化：仅渲染可视区（含 overscan）内的行", () => {
    const items = makeItems(100);
    const { container } = render(() => (
      <YoVirtualList items={() => items} itemHeight={22} renderRow={TestRow} />
    ));
    const rows = container.querySelectorAll(".yohu-virtual-list__row");
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.length).toBeLessThan(100);
    expect(screen.getByText("row-0")).toBeTruthy();
    expect(screen.queryByText("row-50")).toBeNull();
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("data-tone")).toBe("document");
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("data-layout")).toBe("flow");
    expect((container.querySelector(".yohu-virtual-list__row") as HTMLElement).style.position).toBe(
      "relative",
    );
    expect(container.querySelector(".yohu-virtual-list__cluster")).not.toBeNull();
    expect(container.querySelector('[data-gap="lead"]')).toBeNull();
  });

  it("class 挂在宿主上，不另包一层", () => {
    const items = makeItems(2);
    const { container } = render(() => (
      <YoVirtualList class="yohu-cm__list" items={() => items} itemHeight={22} renderRow={TestRow} />
    ));
    const host = container.querySelector(".yohu-virtual-list");
    expect(host?.classList.contains("yohu-cm__list")).toBe(true);
    expect(host?.parentElement).toBe(container);
  });

  it("文件清单显式 tone=list 才画行间线", () => {
    const items = makeItems(8);
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        tone="list"
        renderRow={TestRow}
      />
    ));
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("data-tone")).toBe("list");
  });

  it("contentWidth 声明后开 both 轴，inner / flow 行拿显式宽（clip 横滑）", () => {
    const { container } = render(() => (
      <YoVirtualList
        items={() => makeItems(8)}
        itemHeight={22}
        contentWidth={() => 640}
        renderRow={TestRow}
      />
    ));
    expect(container.querySelector(".yohu-scroller")?.getAttribute("data-axis")).toBe("both");
    expect(innerEl(container).style.width).toBe("640px");
    // flow 行不再每批写 px 宽：行宽交给视图（日志 clip 用 max-content + min-width:100%）。
    const row = container.querySelector(".yohu-virtual-list__row") as HTMLElement;
    expect(row.style.width).toBe("");
  });

  it("自持 YoScroller：产品条在清单内，宿主不是滚口", () => {
    const { container } = render(() => (
      <YoVirtualList items={() => makeItems(8)} itemHeight={22} renderRow={TestRow} />
    ));
    expect(container.querySelector(".yohu-virtual-list .yohu-scroller")).not.toBeNull();
    expect(container.querySelector(".yohu-scroller__thumb")?.getAttribute("role")).toBe("scrollbar");
    expect(container.querySelector(".yohu-virtual-list")?.classList.contains("yohu-scroller")).toBe(false);
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf-8");
    expect(src).toContain("from \"./Scroller\"");
    expect(src).not.toContain('state="on"');
    expect(src).not.toContain("onWheel");
    expect(src).not.toContain("resolveScrollerWheelDelta");
    expect(src).not.toContain("scrollHeight");
    expect(src).not.toContain("container.scrollTop");
    expect(src).not.toContain("el.scrollTop");
    expect(src).toContain("scrollToEnd");
    expect(src).toContain("scrollTo(");
    expect(src).toContain("virtualNearestScrollTop");
    expect(src).toContain("measureVirtualViewContentWidth");
    expect(src).not.toContain("createVirtualIndicatorHotBinder");
    expect(src).not.toContain("virtualIndicatorFill");
    expect(src).toContain("virtualInnerWidth");
    expect(src).toContain("contentWidth");
    expect(src).not.toContain("data-indicator-hot");
    expect(src).toContain("extent=");
    expect(src).toContain("virtualPoolBindIndex");
    expect(src).toContain("virtualFlowWindow");
    expect(src).toContain("flowItems");
    expect(src).toContain("FlowRow");
    expect(src).toContain("adoptWindow");
    expect(src).toContain("paintPlane");
    expect(src).toContain("scrollerPlaneTransform");
    expect(src).toContain("onOffset");
    expect(src).not.toContain("virtualFlowLeadHeight");
    expect(src).not.toContain("onInlineOffset");
    expect(src).not.toContain("addEventListener(\"scroll\"");
    expect(src).not.toContain("getComputedStyle");
    expect(src).not.toContain("syncIndicatorHot");
    expect(src).not.toContain("indicatorPressed");
    expect(src).not.toContain("virtualContentWidth");
    expect(src).toContain('axis={scrollerAxis()}');
    expect(src).toContain("state={props.state}");
    expect(src).toContain("innerWidth()");
    expect(src).toContain("refreshViewWidth");
    expect(src).toContain("api.sync()");
    expect(src).toContain("preventScroll: true");
    expect(src).not.toContain("scrollIntoView");
  });

  it("state 转给内嵌 YoScroller，库自己不写死 On", () => {
    const { container } = render(() => (
      <YoVirtualList items={() => makeItems(8)} itemHeight={22} renderRow={TestRow} state="on" />
    ));
    expect(container.querySelector(".yohu-scroller")?.getAttribute("data-bar")).toBe("on");
  });

  it("VirtualList.css 只管槽位几何，行铬不在本文件", () => {
    const css = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.css"), "utf-8");
    expect(css).toMatch(
      /\[data-layout="pool"\] \.yohu-virtual-list__row \{\s*position: absolute;\s*top: 0;\s*left: 0;\s*right: 0;\s*display: flex;\s*align-items: stretch;\s*min-width: 0;\s*\}/,
    );
    expect(css).toMatch(
      /\[data-layout="pool"\] \.yohu-virtual-list__row > \* \{\s*flex: 1 1 auto;\s*min-width: 0;\s*min-height: 0;\s*\}/,
    );
    expect(css).toMatch(/\[data-layout="flow"\] \.yohu-virtual-list__row \{\s*position: relative;/);
    expect(css).toContain("yohu-virtual-list__cluster");
    expect(css).toContain("transform-origin: 0 0");
    expect(css).not.toContain("yohu-virtual-list__gap");
    expect(css).toMatch(
      /\[data-tone="document"\]:not\(\[role="listbox"\]\):not\(\[data-reordering\]\) \{\s*user-select: text;/,
    );
    expect(css).not.toMatch(
      /\[data-tone="document"\]:not\(\[role="listbox"\]\):not\(\[data-reordering\]\) \{\s*user-select: text;\s*cursor: text;/,
    );
    expect(css).toMatch(
      /\[data-tone="document"\]:not\(\[role="listbox"\]\):not\(\[data-reordering\]\) \.yohu-virtual-list__row \{\s*user-select: text;\s*cursor: text;\s*\}/,
    );
    expect(css).not.toContain("@import");
    expect(css).not.toContain("*::selection");
    expect(css).not.toContain("::selection");
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf-8");
    expect(src).not.toContain("import \"./doc-sel.css\"");
    expect(src).toContain("virtualListLayout");
    expect(src).toContain("virtualFlowRowStyle");
    expect(css).toMatch(/\[role="listbox"\]:not\(\[data-reordering\]\) \{\s*user-select: none;/);
    expect(css).toMatch(/\.yohu-virtual-list \{[\s\S]*?overflow:\s*hidden;/);
    expect(css).not.toContain("!important");
    expect(css).not.toContain(":has(.yohu-list-row");
    expect(css).toContain("overscroll-behavior: contain");
    expect(css).not.toMatch(/overflow-y\s*:\s*auto/);
    expect(css).not.toContain("scrollbar-width");
    expect(css).not.toContain("::-webkit-scrollbar");
    expect(css).not.toContain("scrollbar-gutter");
    expect(css.match(/\.yohu-virtual-list__inner\s*\{[^}]*\}/)?.[0] ?? "").not.toContain("overflow");
    expect(css).not.toMatch(/\.yohu-virtual-list \{[\s\S]*?overflow:\s*auto;/);
    expect(css).not.toContain("yohu-virtual-list__scroll");
    expect(css).not.toContain("--yohu-motion-spatial-small");
    expect(css).not.toContain("--yohu-state-reorder-source");
    expect(css).not.toContain("cursor: grabbing");
    expect(css).not.toContain("yohu-focus-ring");
    expect(css).not.toContain("yohu-interactive");
    expect(css).not.toContain("border-radius");
    expect(css).not.toContain("border-bottom");
    expect(css).not.toContain("[data-tone=\"list\"]");
  });

  it("槽位行 inline 绝对定位，Y 走 translate3d", () => {
    const { container } = render(() => <SelectionHarness count={8} />);
    const row = container.querySelector(".yohu-virtual-list__row") as HTMLElement;
    expect(row.style.position).toBe("absolute");
    expect(row.style.top).toBe("0px");
    expect(row.style.transform).toBe("translate3d(0, 0px, 0)");
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("data-layout")).toBe("pool");
    expect(row.classList.contains("yohu-list-row")).toBe(true);
    expect(row.classList.contains("yohu-interactive")).toBe(false);
    expect(row.classList.contains("yohu-focus-ring--inset")).toBe(false);
  });

  it("items 换新数组时相同 key 的行节点保持同一引用", async () => {
    const [items, setItems] = createSignal(["a", "b", "c"]);
    const { container } = render(() => (
      <YoVirtualList
        items={items}
        itemHeight={22}
        getItemKey={(item) => item}
        renderRow={TestRow}
      />
    ));
    const before = container.querySelector('[data-key="b"]');
    const textNode = before?.querySelector("span")?.firstChild;
    expect(before).toBeTruthy();
    setItems(["a", "b", "c", "d"]);
    await Promise.resolve();
    const after = container.querySelector('[data-key="b"]');
    expect(after).toBe(before);
    expect(after?.querySelector("span")?.firstChild).toBe(textNode);
  });

  it("滚动时槽位行节点保持同一引用，只改 data-key", async () => {
    const items = makeItems(80);
    const selected = new Set<string | number>(items);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={20}
        overscan={2}
        getItemKey={(item) => item}
        selectedKeys={() => selected}
        onSelectRow={() => undefined}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 100, configurable: true });
    api.current?.scrollTo(0);
    await Promise.resolve();
    const slot0 = container.querySelector(".yohu-virtual-list__row") as HTMLElement;
    const beforeKey = slot0.getAttribute("data-key");
    const inner = slot0.querySelector("span") as HTMLElement;
    const textNode = inner.firstChild;
    expect(beforeKey).toBe("row-0");
    api.current?.scrollTo(80);
    await Promise.resolve();
    const after = container.querySelector(".yohu-virtual-list__row") as HTMLElement;
    expect(after).toBe(slot0);
    expect(after.getAttribute("data-key")).not.toBe(beforeKey);
    expect(after.querySelector("span")).toBe(inner);
    expect(inner.firstChild).toBe(textNode);
    expect(list.scrollTop).toBe(0);
    expect(innerEl(container).style.transform).toBe(scrollerPlaneTransform(80));
  });

  it("flow 滚动一格时中间行节点保持同一引用", async () => {
    const items = makeItems(80);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={20}
        overscan={2}
        getItemKey={(item) => item}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 100, configurable: true });
    api.current?.scrollTo(0);
    await Promise.resolve();
    const mid = container.querySelector('[data-key="row-1"]');
    const textNode = mid?.querySelector("span")?.firstChild;
    expect(mid).toBeTruthy();
    api.current?.scrollTo(60);
    await Promise.resolve();
    expect(container.querySelector('[data-key="row-0"]')).toBeNull();
    expect(container.querySelector('[data-key="row-1"]')).toBe(mid);
    expect(mid?.querySelector("span")?.firstChild).toBe(textNode);
  });

  it("getItemKey 写入 data-key", () => {
    const items = makeItems(20);
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        getItemKey={(item) => `key-${item}`}
        renderRow={TestRow}
      />
    ));
    const first = container.querySelector(".yohu-virtual-list__row");
    expect(first?.getAttribute("data-key")).toBe("key-row-0");
  });

  it("autoScrollToBottom 时追加数据自动滚底", async () => {
    const [items, setItems] = createSignal<string[]>(["a"]);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={items}
        itemHeight={22}
        autoScrollToBottom={() => true}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    const plane = innerEl(container);
    Object.defineProperty(list, "clientHeight", { value: 20, configurable: true });
    Object.defineProperty(plane, "offsetHeight", { value: 66, configurable: true });
    setItems(["a", "b", "c"]);
    await Promise.resolve();
    expect(api.current?.offset()).toBe(46);
    expect(list.scrollTop).toBe(0);
    expect(plane.style.transform).toBe(scrollerPlaneTransform(46));
  });

  it("文档已在本地时跟尾钉在轨道末端，拖动不向环要页", async () => {
    const onLine = vi.fn();
    const [scale, setScale] = createSignal({ total: 1000, at: 920 });
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={() => makeItems(80)}
        itemHeight={20}
        autoScrollToBottom={() => true}
        lineScale={scale}
        onLine={onLine}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 200, configurable: true });
    setScale({ total: 1000, at: 920 });
    await Promise.resolve();
    expect(api.current?.offset()).toBe(1000 * 20 - 200);
    expect(innerEl(container).style.transform).toBe(scrollerPlaneTransform(0));
    expect(innerEl(container).style.height).toBe("200px");

    onLine.mockClear();
    api.current?.scrollTo(920 * 20 + 400);
    await new Promise((resolve) => requestAnimationFrame(() => resolve(undefined)));
    expect(onLine).not.toHaveBeenCalled();
    expect(api.current?.offset()).toBe(920 * 20 + 400);
  });

  it("离开底部 onAtBottomChange(false)，回到底部时 true", () => {
    const onAtBottom = vi.fn();
    const items = makeItems(100);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        onAtBottomChange={onAtBottom}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 200, configurable: true });
    api.current?.scrollTo(0);
    expect(onAtBottom).toHaveBeenCalledWith(false);

    api.current?.scrollTo(2000);
    expect(onAtBottom).toHaveBeenCalledWith(true);
  });

  it("跟尾中用户上滑：新批次不得把视口拽回尾（跟尾闸门）", async () => {
    const onAtBottom = vi.fn();
    const [items, setItems] = createSignal(makeItems(100));
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={items}
        itemHeight={20}
        autoScrollToBottom={() => true}
        lineScale={() => ({ total: items().length, at: 0 })}
        onAtBottomChange={onAtBottom}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 200, configurable: true });
    // 新批次到达：跟尾钉在轨道末端。
    setItems(makeItems(101));
    await Promise.resolve();
    const tail = 101 * 20 - 200;
    expect(api.current?.offset()).toBe(tail);

    // 用户滚轮上滑：同步抬跟尾，不等帧拍。
    fireEvent.wheel(list, { deltaY: -120 });
    expect(onAtBottom).toHaveBeenCalledWith(false);
    const up = api.current?.offset() ?? 0;
    expect(up).toBeLessThan(tail);

    // 后续批次只许长文档，不许把视口拉回尾。
    setItems(makeItems(140));
    await Promise.resolve();
    expect(api.current?.offset()).toBe(up);
  });

  it("不足一行的上滑立即解除跟随，换页、缩短文档、横滑都不能恢复跟随", async () => {
    const [items, setItems] = createSignal(makeItems(100));
    const [follow, setFollow] = createSignal(true);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={items}
        itemHeight={20}
        contentWidth={() => 1800}
        autoScrollToBottom={follow}
        lineScale={() => ({ total: items().length, at: 0 })}
        onAtBottomChange={setFollow}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 207, configurable: true });
    Object.defineProperty(list, "clientWidth", { value: 600, configurable: true });
    setItems(makeItems(101));
    await Promise.resolve();
    fireEvent.wheel(list, { deltaY: -1 });
    expect(follow()).toBe(false);
    const offset = api.current?.offset();
    setItems(makeItems(120));
    expect(api.current?.offset()).toBe(offset);
    setItems(makeItems(2));
    fireEvent.wheel(list, { deltaX: 120 });
    await new Promise((resolve) => requestAnimationFrame(resolve));
    expect(follow()).toBe(false);
    setItems(makeItems(150));
    expect(follow()).toBe(false);
    fireEvent.wheel(list, { deltaY: 4000 });
    expect(follow()).toBe(true);
    fireEvent.wheel(list, { deltaY: -1 });
    setItems(makeItems(151));
    expect(follow()).toBe(false);
  });

  it("上滑冻结后滚回底部：重新接管跟尾，下一批继续钉尾", async () => {
    const [items, setItems] = createSignal(makeItems(100));
    const [follow, setFollow] = createSignal(true);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={items}
        itemHeight={20}
        autoScrollToBottom={follow}
        lineScale={() => ({ total: items().length, at: 0 })}
        onAtBottomChange={(atBottom) => setFollow(atBottom)}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientHeight", { value: 200, configurable: true });
    setItems(makeItems(101));
    await Promise.resolve();
    const tail = 101 * 20 - 200;
    expect(api.current?.offset()).toBe(tail);

    fireEvent.wheel(list, { deltaY: -200 });
    expect(follow()).toBe(false);

    // 滚回底部：回调把跟滚重新置 true，下一批必须继续钉尾。
    fireEvent.wheel(list, { deltaY: 400 });
    expect(follow()).toBe(true);
    setItems(makeItems(140));
    await Promise.resolve();
    expect(api.current?.offset()).toBe(140 * 20 - 200);
  });

  it("未开启选择模式时无 listbox 语义、行不参与焦点序列", () => {
    const items = makeItems(30);
    const { container } = render(() => (
      <YoVirtualList items={() => items} itemHeight={22} renderRow={TestRow} />
    ));
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("role")).toBeNull();
    expect(container.querySelector(".yohu-virtual-list__row")?.hasAttribute("tabindex")).toBe(false);
  });

  it("选择模式：listbox/option 语义 + roving tabindex（未选中时首可视行可聚焦）", () => {
    const { container } = render(() => <SelectionHarness />);
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("role")).toBe("listbox");
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("aria-label")).toBe("测试列表");
    const rows = options(container);
    expect(rows.length).toBeGreaterThan(0);
    expect(rows[0]?.getAttribute("role")).toBe("option");
    expect(rows[0]?.classList.contains("yohu-list-row")).toBe(true);
    expect(rows[0]?.classList.contains("yohu-interactive")).toBe(false);
    expect(rows[0]?.classList.contains("yohu-focus-ring--inset")).toBe(false);
    expect(rows[0]?.getAttribute("aria-selected")).toBe("false");
    expect(rows[0]?.getAttribute("data-radius")).toBe("chip");
    expect(rows[0]?.getAttribute("tabindex")).toBe("0");
    expect(rows[1]?.getAttribute("tabindex")).toBe("-1");
  });

  it("选择行暴露稳定的条目无障碍名称", () => {
    const items = ["DCIM", "Download"];
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        selectedKey={() => null}
        onSelectRow={() => undefined}
        getItemAriaLabel={(item) => item}
        renderRow={TestRow}
      />
    ));
    const rows = options(container);
    expect(rows[0]?.getAttribute("aria-label")).toBe("DCIM");
    expect(rows[1]?.getAttribute("aria-label")).toBe("Download");
  });

  it("点击行触发 onSelectRow 并更新 aria-selected 与 roving tabindex", async () => {
    const { container } = render(() => <SelectionHarness />);
    const rows = options(container);
    fireEvent.click(rows[2] as HTMLElement);
    await Promise.resolve();
    expect(rows[2]?.getAttribute("aria-selected")).toBe("true");
    expect(rows[2]?.classList.contains("yohu-list-row")).toBe(true);
    expect(rows[2]?.getAttribute("data-fill")).toBe("selected");
    expect(rows[2]?.classList.contains("yohu-interactive--selected")).toBe(false);
    expect(rows[2]?.classList.contains("yohu-virtual-list__row--selected")).toBe(false);
    expect(rows[2]?.getAttribute("tabindex")).toBe("0");
    expect(rows[0]?.getAttribute("tabindex")).toBe("-1");
    expect(rows[0]?.getAttribute("aria-selected")).toBe("false");
    expect(container.querySelector(".yohu-virtual-list .yohu-recipe-indicator--fill")).toBeNull();
    expect(container.querySelector(".yohu-virtual-list")?.hasAttribute("data-indicator")).toBe(false);
    expect(container.querySelector(".yohu-virtual-list")?.hasAttribute("data-indicator-hot")).toBe(false);
    expect(container.querySelector(".yohu-virtual-list")?.classList.contains("yohu-indicator-host")).toBe(false);
    expect(container.querySelector(".yohu-virtual-list__inner")?.classList.contains("yohu-indicator-host")).toBe(
      false,
    );
  });

  it("键盘 ArrowDown/ArrowUp 移动选中并聚焦目标行", async () => {
    const { container } = render(() => <SelectionHarness />);
    const rows = options(container);
    fireEvent.keyDown(rows[0] as HTMLElement, { key: "ArrowDown" });
    await Promise.resolve();
    expect(rows[1]?.getAttribute("aria-selected")).toBe("true");
    expect(rows[1]?.getAttribute("tabindex")).toBe("0");
    expect(document.activeElement).toBe(rows[1]);
    fireEvent.keyDown(rows[1] as HTMLElement, { key: "ArrowUp" });
    await Promise.resolve();
    expect(rows[0]?.getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(rows[0]);
  });

  it("Enter/Space 选中当前行", async () => {
    const { container } = render(() => <SelectionHarness />);
    const rows = options(container);
    fireEvent.keyDown(rows[0] as HTMLElement, { key: "Enter" });
    await Promise.resolve();
    expect(rows[0]?.getAttribute("aria-selected")).toBe("true");
    fireEvent.keyDown(rows[1] as HTMLElement, { key: " " });
    await Promise.resolve();
    expect(rows[1]?.getAttribute("aria-selected")).toBe("true");
  });

  it("Home/End 跳到首尾行：目标行在虚拟化外时滚动渲染后聚焦", async () => {
    const api = captureHandle();
    const { container } = render(() => <SelectionHarness count={60} handle={api.bind} />);
    const list = scroller(container);
    const inner = container.querySelector(".yohu-virtual-list__inner") as HTMLElement;
    Object.defineProperty(list, "clientHeight", { value: 200, configurable: true });
    Object.defineProperty(inner, "offsetHeight", { value: 60 * 22, configurable: true });
    const rows = options(container);
    fireEvent.keyDown(rows[0] as HTMLElement, { key: "End" });
    await Promise.resolve();
    await Promise.resolve();
    const last = container.querySelector('[data-key="59"]');
    expect(last?.getAttribute("aria-selected")).toBe("true");
    expect(api.current?.offset()).toBe(virtualNearestScrollTop(59 * 22, 22, 200, 0));
    expect(list.scrollTop).toBe(0);
    expect(document.activeElement).toBe(last);
    fireEvent.keyDown(last as HTMLElement, { key: "Home" });
    await Promise.resolve();
    await Promise.resolve();
    const first = container.querySelector('[data-key="0"]');
    expect(first?.getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(first);
  });

  it("中间视口键盘落到视口外：已滚过再 nearest，且无 scrollIntoView", async () => {
    Object.defineProperty(HTMLElement.prototype, "scrollIntoView", {
      value: () => undefined,
      writable: true,
      configurable: true,
    });
    const intoView = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
    const api = captureHandle();
    const { container } = render(() => <SelectionHarness count={60} handle={api.bind} />);
    const list = scroller(container);
    const inner = container.querySelector(".yohu-virtual-list__inner") as HTMLElement;
    const itemHeight = 22;
    const view = 200;
    const mid = 20 * itemHeight;
    Object.defineProperty(list, "clientHeight", { value: view, configurable: true });
    Object.defineProperty(inner, "offsetHeight", { value: 60 * itemHeight, configurable: true });
    api.current?.scrollTo(mid);
    await Promise.resolve();
    const inView = container.querySelector('[data-key="20"]') as HTMLElement;
    fireEvent.click(inView);
    await Promise.resolve();
    expect(inView.getAttribute("aria-selected")).toBe("true");
    fireEvent.keyDown(inView, { key: "ArrowUp" });
    await Promise.resolve();
    await Promise.resolve();
    const above = container.querySelector('[data-key="19"]');
    const expected = virtualNearestScrollTop(19 * itemHeight, itemHeight, view, mid);
    expect(expected).not.toBe(virtualNearestScrollTop(19 * itemHeight, itemHeight, view, 0));
    expect(api.current?.offset()).toBe(expected);
    expect(list.scrollTop).toBe(0);
    expect(above?.getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(above);
    expect(intoView).not.toHaveBeenCalled();
    intoView.mockRestore();
  });

  it("多选行自绘直角底，不挂 chip 邻接 class，也不挂滑块", () => {
    const items = makeItems(8);
    const selected = new Set<string | number>(["row-1", "row-2", "row-3", "row-5"]);
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        getItemKey={(item) => item}
        selectedKeys={() => selected}
        onSelectRow={() => undefined}
        renderRow={TestRow}
      />
    ));
    const row = (key: string): HTMLElement | null => container.querySelector(`[data-key="${key}"]`);
    expect(row("row-1")?.getAttribute("data-fill")).toBe("selected");
    expect(row("row-5")?.getAttribute("data-fill")).toBe("selected");
    expect(row("row-0")?.hasAttribute("data-fill")).toBe(false);
    expect(row("row-1")?.hasAttribute("data-radius")).toBe(false);
    expect(row("row-1")?.classList.contains("yohu-interactive--sel-start")).toBe(false);
    expect(row("row-1")?.classList.contains("yohu-focus-ring--inset")).toBe(false);
    expect(container.querySelector(".yohu-recipe-indicator")).toBeNull();
    expect(container.querySelector(".yohu-virtual-list")?.classList.contains("yohu-indicator-host")).toBe(false);
    expect(container.querySelector(".yohu-virtual-list__inner")?.classList.contains("yohu-indicator-host")).toBe(
      false,
    );
  });

  it("rowRadius=chip 时 list 与多选每项仍是圆角片", () => {
    const items = makeItems(4);
    const selected = new Set<string | number>(["row-1", "row-2"]);
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        tone="list"
        rowRadius="chip"
        getItemKey={(item) => item}
        selectedKeys={() => selected}
        onSelectRow={() => undefined}
        renderRow={TestRow}
      />
    ));
    const row = (key: string): HTMLElement | null => container.querySelector(`[data-key="${key}"]`);
    expect(row("row-0")?.getAttribute("data-radius")).toBe("chip");
    expect(row("row-1")?.getAttribute("data-radius")).toBe("chip");
    expect(row("row-1")?.getAttribute("data-fill")).toBe("selected");
  });

  it("tone=list 自绘选中底，hotKey 走 list-frame 叠加层", () => {
    const items = makeItems(4);
    const selected = new Set<string | number>(["row-1"]);
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        tone="list"
        getItemKey={(item) => item}
        selectedKeys={() => selected}
        hotKey={() => "row-2"}
        onSelectRow={() => undefined}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const list = scroller(container);
    Object.defineProperty(list, "clientWidth", { value: 400, configurable: true });
    Object.defineProperty(list, "clientHeight", { value: 200, configurable: true });
    api.current?.scrollTo(0);
    const row = (key: string): HTMLElement | null => container.querySelector(`[data-key="${key}"]`);
    expect(row("row-1")?.getAttribute("data-fill")).toBe("selected");
    expect(row("row-1")?.hasAttribute("data-radius")).toBe(false);
    expect(row("row-2")?.getAttribute("data-fill")).toBe("hot");
    expect(row("row-2")?.hasAttribute("data-ring")).toBe(false);
    expect(container.querySelector(".yohu-list-frame")).toBeTruthy();
    expect(container.querySelector(".yohu-recipe-indicator--fill")).toBeNull();
    expect(container.querySelector(".yohu-virtual-list")?.getAttribute("data-indicator")).toBeNull();
  });

  it("选中行自绘底，hover 叠在行上，不挂滑块热态", async () => {
    const rowCss = readFileSync(
      resolve(dirname(fileURLToPath(import.meta.url)), "../list-row/ListRow.css"),
      "utf-8",
    );
    expect(rowCss).toContain('.yohu-list-row[data-fill="selected"]:hover');
    expect(rowCss).toContain(".yohu-list-row[data-fill=\"selected\"]:active");
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf-8");
    expect(src).not.toContain("createVirtualIndicatorHotBinder");
    expect(src).not.toContain("data-indicator-hot");
    expect(src).not.toContain('from "../motion/engines/indicator"');

    const { container } = render(() => <SelectionHarness />);
    const rows = options(container);
    fireEvent.click(rows[2] as HTMLElement);
    await Promise.resolve();
    expect(rows[2]?.getAttribute("data-fill")).toBe("selected");
    const host = container.querySelector(".yohu-virtual-list") as HTMLElement;
    expect(host.hasAttribute("data-indicator")).toBe(false);
    expect(host.hasAttribute("data-indicator-hot")).toBe(false);
    expect(container.querySelector(".yohu-recipe-indicator")).toBeNull();
  });

  it("未提供 onReorder 时不挂拖拽条", () => {
    const items = makeItems(4);
    const { container } = render(() => (
      <YoVirtualList items={() => items} itemHeight={22} renderRow={TestRow} />
    ));
    expect(container.querySelector(".yohu-recipe-reorder-bar")).toBeNull();
  });

  it("onReorder：过臂距才抬浮层，缝间插条，松手提交 from/to", () => {
    const onReorder = vi.fn();
    const items = ["a", "b", "c"];
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        getItemKey={(item) => item}
        selectedKey={() => "a"}
        onSelectRow={() => undefined}
        onReorder={onReorder}
        renderRow={TestRow}
      />
    ));
    const host = container.querySelector(".yohu-virtual-list") as HTMLElement;
    const list = scroller(container);
    vi.spyOn(list, "getBoundingClientRect").mockReturnValue({
      top: 0,
      left: 0,
      bottom: 66,
      right: 100,
      width: 100,
      height: 66,
      x: 0,
      y: 0,
      toJSON() {
        return {};
      },
    });
    Object.defineProperty(list, "scrollTop", { value: 0, configurable: true, writable: true });
    const bar = container.querySelector(".yohu-recipe-reorder-bar");
    expect(bar).toBeTruthy();
    expect(bar?.hasAttribute("data-open")).toBe(false);
    const row = container.querySelector('[data-key="a"]') as HTMLElement;
    firePointer(row, "pointerdown", 4);
    expect(bar?.hasAttribute("data-open")).toBe(false);
    firePointer(window, "pointermove", 12);
    expect(host.hasAttribute("data-reordering")).toBe(true);
    expect(row.getAttribute("data-reorder")).toBe("source");
    expect(row.getAttribute("data-slot")).toBe("placeholder");
    expect(row.textContent).toBe("");
    expect(container.querySelector(".yohu-recipe-reorder-overlay")?.textContent).toBe("a");
    expect(container.querySelector(".yohu-recipe-reorder-overlay")?.hasAttribute("data-open")).toBe(
      true,
    );
    expect(bar?.hasAttribute("data-open")).toBe(false);
    firePointer(window, "pointermove", 60);
    expect(bar?.hasAttribute("data-open")).toBe(true);
    expect(row.style.transform).toBe("translate3d(0, 0px, 0)");
    expect((container.querySelector('[data-key="b"]') as HTMLElement).style.transform).toBe(
      "translate3d(0, 0px, 0)",
    );
    expect((container.querySelector('[data-key="c"]') as HTMLElement).style.transform).toBe(
      "translate3d(0, 22px, 0)",
    );
    firePointer(window, "pointerup", 60);
    expect(onReorder).toHaveBeenCalledWith(0, 2);
    expect(host.hasAttribute("data-reordering")).toBe(false);
    expect(bar?.hasAttribute("data-open")).toBe(false);
    expect(container.querySelector(".yohu-recipe-reorder-overlay")).toBeNull();
  });

  it("换位：viewTop≠0 / 会话偏移≠0 时插缝与 overlay 走视口代数", () => {
    const onReorder = vi.fn();
    const items = ["a", "b", "c"];
    const api = captureHandle();
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        getItemKey={(item) => item}
        selectedKey={() => "a"}
        onSelectRow={() => undefined}
        onReorder={onReorder}
        handle={api.bind}
        renderRow={TestRow}
      />
    ));
    const host = container.querySelector(".yohu-virtual-list") as HTMLElement;
    const list = scroller(container);
    vi.spyOn(list, "getBoundingClientRect").mockReturnValue({
      top: 80,
      left: 0,
      bottom: 146,
      right: 100,
      width: 100,
      height: 66,
      x: 0,
      y: 80,
      toJSON() {
        return {};
      },
    });
    Object.defineProperty(list, "clientHeight", { value: 26, configurable: true });
    api.current?.scrollTo(40);
    const bar = container.querySelector(".yohu-recipe-reorder-bar") as HTMLElement;
    const row = container.querySelector('[data-key="a"]') as HTMLElement;
    firePointer(row, "pointerdown", 44);
    firePointer(window, "pointermove", 52);
    expect(host.hasAttribute("data-reordering")).toBe(true);
    firePointer(window, "pointermove", 100);
    const overlay = container.querySelector(".yohu-recipe-reorder-overlay") as HTMLElement;
    const viewTop = 80;
    const scrollTop = 40;
    const itemHeight = 22;
    const viewportHeight = 26;
    const startY = 44;
    const grabOffset = startY - rowTopInViewport(viewTop, scrollTop, 0, itemHeight);
    const overlayTopAt = (pointerY: number): { viewport: string; content: string } => ({
      viewport: `${overlayOffset(pointerY, viewTop, grabOffset, itemHeight, viewportHeight)}px`,
      content: `${pointerContentY(viewTop, scrollTop, pointerY) - grabOffset}px`,
    });
    expect(overlay.closest(".yohu-scroller__view")).toBeNull();
    expect(overlay.closest(".yohu-virtual-list")).toBe(host);
    expect(bar.hasAttribute("data-open")).toBe(true);
    expect(bar.style.top).toBe("66px");
    const at100 = overlayTopAt(100);
    expect(at100.viewport).not.toBe(at100.content);
    expect(overlay.style.top).toBe(at100.viewport);
    expect(overlay.style.top).not.toBe(at100.content);
    firePointer(window, "pointerup", 100);
    expect(onReorder).toHaveBeenCalledWith(0, 2);
  });

  it("未过臂距不换位，点击仍选中", async () => {
    const onReorder = vi.fn();
    const onSelect = vi.fn();
    const items = ["a", "b", "c"];
    const { container } = render(() => (
      <YoVirtualList
        items={() => items}
        itemHeight={22}
        getItemKey={(item) => item}
        selectedKey={() => null}
        onSelectRow={(_, key) => onSelect(key)}
        onReorder={onReorder}
        renderRow={TestRow}
      />
    ));
    const row = container.querySelector('[data-key="b"]') as HTMLElement;
    firePointer(row, "pointerdown", 30, 2);
    firePointer(window, "pointermove", 33, 2);
    firePointer(window, "pointerup", 33, 2);
    fireEvent.click(row);
    await Promise.resolve();
    expect(onReorder).not.toHaveBeenCalled();
    expect(onSelect).toHaveBeenCalledWith("b");
  });

  it("Ctrl/方向键换位；Win 键不换位", () => {
    const onReorder = vi.fn();
    const { container } = render(() => (
      <YoVirtualList
        items={() => ["a", "b", "c"]}
        itemHeight={22}
        getItemKey={(item) => item}
        selectedKey={() => "a"}
        onSelectRow={() => undefined}
        onReorder={onReorder}
        renderRow={TestRow}
      />
    ));
    const row = container.querySelector('[data-key="a"]') as HTMLElement;
    fireEvent.keyDown(row, { key: "ArrowDown" });
    expect(onReorder).not.toHaveBeenCalled();
    fireEvent.keyDown(row, { key: "ArrowDown", ctrlKey: true });
    expect(onReorder).toHaveBeenCalledWith(0, 1);
    const next = container.querySelector('[data-key="b"]') as HTMLElement;
    fireEvent.keyDown(next, { key: "ArrowUp", metaKey: true });
    expect(onReorder).toHaveBeenCalledTimes(1);
  });

  it("Escape 取消换位", () => {
    const onReorder = vi.fn();
    const { container } = render(() => (
      <YoVirtualList
        items={() => ["a", "b", "c"]}
        itemHeight={22}
        getItemKey={(item) => item}
        selectedKey={() => "a"}
        onSelectRow={() => undefined}
        onReorder={onReorder}
        renderRow={TestRow}
      />
    ));
    const host = container.querySelector(".yohu-virtual-list") as HTMLElement;
    const list = scroller(container);
    vi.spyOn(list, "getBoundingClientRect").mockReturnValue({
      top: 0,
      left: 0,
      bottom: 66,
      right: 100,
      width: 100,
      height: 66,
      x: 0,
      y: 0,
      toJSON() {
        return {};
      },
    });
    const row = container.querySelector('[data-key="a"]') as HTMLElement;
    firePointer(row, "pointerdown", 4);
    firePointer(window, "pointermove", 60);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(onReorder).not.toHaveBeenCalled();
    expect(host.hasAttribute("data-reordering")).toBe(false);
  });

  it("没有滚轴句柄时偏移收口为 scrollerOffset", () => {
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf-8");
    expect(src.split("scrollerHandle?.offset() " + "?? 0").length - 1).toBe(1);
    expect(src).toContain("scrollerOffset()");
  });

  it("热点键收口为 currentHotKey", () => {
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf-8");
    const needle = "hotKey?.() " + "?? null";
    expect(src.split(needle).length - 1).toBe(1);
    expect(src).toContain("const key = currentHotKey()");
    expect(src).toContain('isListRowHot(attrs()["data-key"], currentHotKey())');
    expect(src).toContain("selectedKey() ?? null");
  });
});

describe("虚拟列表待焦", () => {
  it("点击、放弃和聚焦完成都清掉待焦", () => {
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf8");
    const times = (needle: string) => src.split(needle).length - 1;
    expect(times("pendingFocusKey " + "= null")).toBe(1);
    expect(times("function clearPendingFocus")).toBe(1);
    expect(times("export function clearPendingFocus")).toBe(0);
    expect(times("clearPendingFocus()")).toBe(5);
  });
});

describe("虚拟列表缺行", () => {
  it("选择、换位、移焦和槽位都问这一行在不在", () => {
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf8");
    const times = (needle: string) => src.split(needle).length - 1;
    expect(times("item " + "=== undefined")).toBe(1);
    expect(times("function rowMissing")).toBe(1);
    expect(times("export function rowMissing")).toBe(0);
    expect(times("rowMissing(item)")).toBe(4);
  });
});

describe("虚拟列表视口高", () => {
  it("挂上和尺寸变化都记下客户区高度", () => {
    const src = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "VirtualList.tsx"), "utf8");
    const times = (needle: string) => src.split(needle).length - 1;
    expect(times("setViewportHeight(container." + "clientHeight)")).toBe(1);
    expect(times("function noteViewport")).toBe(1);
    expect(times("export function noteViewport")).toBe(0);
    expect(times("noteViewport(container)")).toBe(2);
    expect(times("setViewportHeight(" + "view)")).toBe(1);
  });
});
