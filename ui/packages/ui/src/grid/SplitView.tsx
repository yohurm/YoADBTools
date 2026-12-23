import { createSignal, onCleanup, type JSX } from "solid-js";

import { presenceAttr } from "../dom/flag";
import { horizontalListDelta, listEdgeIsStart, listEdgeKey } from "../keymap/list-index";
import { nudgeColWidth, resolveColExtentPx, type ColResizePhase, type YoColSpec } from "../grid/col-model";
import "./SplitView.css";

export type YoSplitSide = "start" | "end";

export interface YoSplitViewProps {
  open: boolean;
  size: number;
  minSize: number;
  maxSize?: number;
  side?: YoSplitSide;
  label?: string;
  onSizeChange?: (size: number, phase: ColResizePhase) => void;
  main: JSX.Element;
  aside: JSX.Element;
}

const RESIZE_LOCK = "yohuSplitResizing";

function lockPageSelection(locked: boolean): void {
  if (typeof document === "undefined") return;
  if (locked) document.documentElement.dataset[RESIZE_LOCK] = "";
  else delete document.documentElement.dataset[RESIZE_LOCK];
}

function clampSize(value: number, minSize: number, maxSize?: number): number {
  return Math.min(maxSize ?? Number.POSITIVE_INFINITY, Math.max(minSize, Math.round(value)));
}

function deltaFor(side: YoSplitSide, startX: number, clientX: number): number {
  return side === "end" ? startX - clientX : clientX - startX;
}

interface SplitDividerProps {
  value: number;
  minSize: number;
  maxSize?: number;
  side: YoSplitSide;
  label: string;
  onSizeChange?: YoSplitViewProps["onSizeChange"];
}

function SplitDivider(props: SplitDividerProps): JSX.Element {
  const [active, setActive] = createSignal(false);
  let startX = 0;
  let startSize = 0;
  let dragging = false;

  const sizePx = (): number => resolveColExtentPx(props.value);
  const minPx = (): number => resolveColExtentPx(props.minSize);
  const spec = (): YoColSpec => ({
    key: "split",
    defaultWidth: sizePx(),
    minWidth: minPx(),
    maxWidth: props.maxSize,
  });

  const emitSize = (next: number, phase: ColResizePhase): void => {
    props.onSizeChange?.(clampSize(next, props.minSize, props.maxSize), phase);
  };

  const stop = (clientX?: number): void => {
    if (!dragging) return;
    const next = clientX === undefined ? sizePx() : startSize + deltaFor(props.side, startX, clientX);
    dragging = false;
    setActive(false);
    lockPageSelection(false);
    emitSize(next, "end");
  };

  const onPointerDown = (event: PointerEvent): void => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    dragging = true;
    startX = event.clientX;
    startSize = sizePx();
    setActive(true);
    lockPageSelection(true);
    emitSize(startSize, "start");
    try {
      (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
    } catch {
      /* 测试环境没有真实指针捕获时仍保留元素事件会话。 */
    }
  };

  const onPointerMove = (event: PointerEvent): void => {
    if (!dragging) return;
    emitSize(startSize + deltaFor(props.side, startX, event.clientX), "move");
  };

  const onPointerUp = (event: PointerEvent): void => {
    try {
      (event.currentTarget as HTMLElement).releasePointerCapture?.(event.pointerId);
    } catch {
      /* 没有捕获时忽略。 */
    }
    stop(event.clientX);
  };

  const onKeyDown = (event: KeyboardEvent): void => {
    const current = spec();
    const delta = horizontalListDelta(event.key);
    let next: number | undefined;
    if (delta !== null) {
      next = nudgeColWidth(sizePx(), current, props.side === "end" ? -delta : delta);
    } else {
      const edge = listEdgeKey(event.key);
      if (edge && listEdgeIsStart(edge)) next = current.minWidth;
      else if (edge && current.maxWidth !== undefined) next = current.maxWidth;
    }
    if (next === undefined || next === sizePx()) return;
    event.preventDefault();
    emitSize(next, "end");
  };

  onCleanup(() => {
    if (dragging) lockPageSelection(false);
  });

  return (
    <div
      class="yohu-split-view__divider"
      role="separator"
      aria-orientation="vertical"
      aria-label={props.label}
      aria-valuemin={minPx()}
      aria-valuenow={Math.round(sizePx())}
      aria-valuemax={props.maxSize ?? undefined}
      tabindex="0"
      data-side={props.side}
      data-active={presenceAttr(active())}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onLostPointerCapture={() => stop()}
      onKeyDown={onKeyDown}
    />
  );
}

export function YoSplitView(props: YoSplitViewProps): JSX.Element {
  const side = (): YoSplitSide => props.side ?? "end";
  const size = (): number => resolveColExtentPx(props.size);
  const columns = (): string => {
    const sizeTrack = `var(--yohu-split-size, ${size()}px)`;
    const dividerTrack = "var(--yohu-layout-hit-splitter)";
    return side() === "end"
      ? props.open
        ? `minmax(0, 1fr) ${dividerTrack} ${sizeTrack}`
        : "minmax(0, 1fr) 0 0"
      : props.open
        ? `${sizeTrack} ${dividerTrack} minmax(0, 1fr)`
        : "0 0 minmax(0, 1fr)";
  };

  return (
    <div
      class="yohu-split-view"
      data-open={presenceAttr(props.open)}
      data-side={side()}
      style={{ "grid-template-columns": columns(), "--yohu-split-size": `${size()}px` }}
    >
      <div class="yohu-split-view__main">{props.main}</div>
      {props.open ? (
        <SplitDivider
          value={props.size}
          minSize={props.minSize}
          maxSize={props.maxSize}
          side={side()}
          label={props.label ?? "调节面板宽度"}
          onSizeChange={props.onSizeChange}
        />
      ) : undefined}
      {props.open ? <aside class="yohu-split-view__aside">{props.aside}</aside> : undefined}
    </div>
  );
}

export { clampSize, deltaFor };
