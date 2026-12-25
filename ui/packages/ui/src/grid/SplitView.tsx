import { createEffect, createSignal, onCleanup, type JSX } from "solid-js";

import { presenceAttr } from "../dom/flag";
import { horizontalListDelta, listEdgeIsStart, listEdgeKey } from "../keymap/list-index";
import { nudgeColWidth, resolveColExtentPx, type ColResizePhase, type YoColSpec } from "./col-model";
import "./SplitView.css";

export type YoSplitSide = "start" | "end";

export interface YoSplitViewProps {
  open: boolean;
  size: number;
  minSize: number;
  maxSize?: number;
  side?: YoSplitSide;
  label?: string;
  /** 拖动开始和提交时通知宿主。中间帧只更新本组件的轨道。 */
  onSizeChange?: (size: number, phase: ColResizePhase) => void;
  main: JSX.Element;
  aside: JSX.Element;
}

export function clampSize(value: number, minSize: number, maxSize?: number): number {
  return Math.min(maxSize ?? Number.POSITIVE_INFINITY, Math.max(minSize, Math.round(value)));
}

export function deltaFor(side: YoSplitSide, startX: number, clientX: number): number {
  return side === "end" ? startX - clientX : clientX - startX;
}

function lockSelection(locked: boolean): void {
  if (typeof document === "undefined") return;
  if (locked) document.documentElement.dataset.yohuSplitResizing = "";
  else delete document.documentElement.dataset.yohuSplitResizing;
}

interface SplitDividerProps {
  value: number;
  minSize: number;
  maxSize?: number;
  side: YoSplitSide;
  label: string;
  onResize: (size: number, phase: ColResizePhase) => void;
}

function SplitDivider(props: SplitDividerProps): JSX.Element {
  const [active, setActive] = createSignal(false);
  let element: HTMLDivElement | undefined;
  let dragging = false;
  let pointerId: number | undefined;
  let startX = 0;
  let startSize = 0;
  let pendingSize: number | undefined;
  let frame = 0;

  const currentSize = (): number => resolveColExtentPx(props.value);
  const clamp = (value: number): number => clampSize(value, props.minSize, props.maxSize);
  const publish = (value: number, phase: ColResizePhase): void => props.onResize(clamp(value), phase);
  const cancelFrame = (): void => {
    if (frame === 0) return;
    if (typeof cancelAnimationFrame === "function") cancelAnimationFrame(frame);
    frame = 0;
  };
  const flush = (): void => {
    frame = 0;
    if (pendingSize === undefined) return;
    const next = pendingSize;
    pendingSize = undefined;
    publish(next, "move");
  };
  const schedule = (value: number): void => {
    pendingSize = clamp(value);
    if (frame !== 0) return;
    if (typeof requestAnimationFrame !== "function") {
      flush();
      return;
    }
    frame = requestAnimationFrame(flush);
  };
  const releaseCapture = (capturedPointer = pointerId): void => {
    if (capturedPointer === undefined) return;
    try {
      element?.releasePointerCapture(capturedPointer);
    } catch {
      // 测试环境和部分触控实现可能没有捕获句柄。
    }
  };
  const finish = (clientX?: number, cancelled = false): void => {
    if (!dragging) return;
    const finalSize = clamp(clientX === undefined ? startSize : startSize + deltaFor(props.side, startX, clientX));
    cancelFrame();
    pendingSize = undefined;
    dragging = false;
    const capturedPointer = pointerId;
    pointerId = undefined;
    setActive(false);
    lockSelection(false);
    releaseCapture(capturedPointer);
    publish(cancelled ? startSize : finalSize, "end");
  };
  const onPointerDown = (event: PointerEvent): void => {
    if (event.button !== 0 || dragging) return;
    event.preventDefault();
    event.stopPropagation();
    dragging = true;
    pointerId = event.pointerId;
    startX = event.clientX;
    startSize = currentSize();
    pendingSize = undefined;
    setActive(true);
    lockSelection(true);
    publish(startSize, "start");
    try {
      element?.setPointerCapture(event.pointerId);
    } catch {
      // 没有原生捕获时仍由当前元素事件完成测试和鼠标会话。
    }
  };
  const onPointerMove = (event: PointerEvent): void => {
    if (!dragging || event.pointerId !== pointerId) return;
    schedule(startSize + deltaFor(props.side, startX, event.clientX));
  };
  const onPointerUp = (event: PointerEvent): void => {
    if (event.pointerId !== pointerId) return;
    finish(event.clientX);
  };
  const onPointerCancel = (event: PointerEvent): void => {
    if (event.pointerId !== pointerId) return;
    finish(undefined, true);
  };
  const onKeyDown = (event: KeyboardEvent): void => {
    const spec: YoColSpec = {
      key: "split",
      defaultWidth: currentSize(),
      minWidth: props.minSize,
      maxWidth: props.maxSize,
    };
    const delta = horizontalListDelta(event.key);
    let next: number | undefined;
    if (delta !== null) next = nudgeColWidth(currentSize(), spec, props.side === "end" ? -delta : delta);
    else {
      const edge = listEdgeKey(event.key);
      if (edge && listEdgeIsStart(edge)) next = spec.minWidth;
      else if (edge && spec.maxWidth !== undefined) next = spec.maxWidth;
    }
    if (next === undefined || next === currentSize()) return;
    event.preventDefault();
    publish(next, "end");
  };

  onCleanup(() => {
    cancelFrame();
    if (dragging) {
      dragging = false;
      releaseCapture();
      lockSelection(false);
    }
  });

  return (
    <div
      ref={(node) => { element = node; }}
      class="yohu-split-view__divider"
      role="separator"
      aria-orientation="vertical"
      aria-label={props.label}
      aria-valuemin={Math.round(props.minSize)}
      aria-valuenow={Math.round(currentSize())}
      aria-valuemax={props.maxSize === undefined ? undefined : Math.round(props.maxSize)}
      tabindex="0"
      data-side={props.side}
      data-active={presenceAttr(active())}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerCancel}
      onLostPointerCapture={() => finish()}
      onKeyDown={onKeyDown}
    />
  );
}

export function YoSplitView(props: YoSplitViewProps): JSX.Element {
  const side = (): YoSplitSide => props.side ?? "end";
  const [visualSize, setVisualSize] = createSignal(clampSize(resolveColExtentPx(props.size), props.minSize, props.maxSize));
  const [resizing, setResizing] = createSignal(false);
  let root: HTMLDivElement | undefined;

  const columns = (size: number): string => {
    if (!props.open) return side() === "end" ? "minmax(0, 1fr) 0 0" : "0 0 minmax(0, 1fr)";
    const previewTrack = `${Math.max(props.minSize, Math.round(size))}px`;
    const gapTrack = "var(--yohu-layout-page-gap, 12px)";
    return side() === "end"
      ? `minmax(0, 1fr) ${gapTrack} ${previewTrack}`
      : `${previewTrack} ${gapTrack} minmax(0, 1fr)`;
  };
  const applyColumns = (size: number): void => {
    root?.style.setProperty("grid-template-columns", columns(size));
  };
  const onResize = (next: number, phase: ColResizePhase): void => {
    const size = clampSize(next, props.minSize, props.maxSize);
    if (phase === "start") {
      setResizing(true);
      setVisualSize(size);
      props.onSizeChange?.(size, phase);
      return;
    }
    if (phase === "move") {
      setVisualSize(size);
      return;
    }
    setResizing(false);
    setVisualSize(size);
    props.onSizeChange?.(size, phase);
  };

  createEffect(() => {
    const external = clampSize(resolveColExtentPx(props.size), props.minSize, props.maxSize);
    if (!resizing()) setVisualSize(external);
    applyColumns(resizing() ? visualSize() : external);
  });
  onCleanup(() => lockSelection(false));

  return (
    <div
      ref={(node) => {
        root = node;
        applyColumns(visualSize());
      }}
      class="yohu-split-view"
      data-open={presenceAttr(props.open)}
      data-side={side()}
      data-resizing={presenceAttr(resizing())}
    >
      <div class="yohu-split-view__main">{props.main}</div>
      {props.open ? (
        <SplitDivider
          value={visualSize()}
          minSize={props.minSize}
          maxSize={props.maxSize}
          side={side()}
          label={props.label ?? "调节面板宽度"}
          onResize={onResize}
        />
      ) : undefined}
      {props.open ? <aside class="yohu-split-view__aside">{props.aside}</aside> : undefined}
    </div>
  );
}
