import { createSignal, onCleanup, type JSX } from "solid-js";

import { presenceAttr } from "../dom/flag";
import { horizontalListDelta, listEdgeIsStart, listEdgeKey } from "../keymap/list-index";
import { nudgeColWidth, resolveColExtentPx, type ColResizePhase, type YoColSpec } from "./col-model";
import { beginColResize, type ColResizeSession } from "./col-resize";
import "./PaneResizer.css";

export type PaneResizeSide = "start" | "end";

export interface YoPaneResizerProps {
  value: number;
  minWidth: number;
  maxWidth?: number;
  side?: PaneResizeSide;
  label?: string;
  onWidthChange?: (width: number, phase: ColResizePhase) => void;
}

const RESIZE_LOCK = "yohuPaneResizing";

function lockPageResize(on: boolean): void {
  if (typeof document === "undefined") return;
  if (on) document.documentElement.dataset[RESIZE_LOCK] = "";
  else delete document.documentElement.dataset[RESIZE_LOCK];
}

function resizeHost(event: PointerEvent): HTMLElement {
  return event.currentTarget as HTMLElement;
}

function paneDelta(side: PaneResizeSide, startX: number, clientX: number): number {
  return side === "end" ? startX - clientX : clientX - startX;
}

/** 面板之间的专用分隔器。value 表示相邻面板宽度，不复用表格列缝方向。 */
export function YoPaneResizer(props: YoPaneResizerProps): JSX.Element {
  const [active, setActive] = createSignal(false);
  let session: ColResizeSession | null = null;

  const widthPx = (): number => resolveColExtentPx(props.value);
  const minPx = (): number => resolveColExtentPx(props.minWidth);
  const side = (): PaneResizeSide => props.side ?? "end";
  const spec = (): YoColSpec => ({
    key: "pane",
    defaultWidth: widthPx(),
    minWidth: minPx(),
    maxWidth: props.maxWidth,
  });

  const finish = (clientX: number | null): void => {
    if (!session) return;
    const width = clientX === null
      ? widthPx()
      : Math.min(
        props.maxWidth ?? Number.POSITIVE_INFINITY,
        Math.max(props.minWidth, session.startWidth + paneDelta(side(), session.startX, clientX)),
      );
    session = null;
    setActive(false);
    lockPageResize(false);
    props.onWidthChange?.(width, "end");
  };

  const onPointerDown = (event: PointerEvent): void => {
    if (event.button > 0) return;
    event.preventDefault();
    event.stopPropagation();
    const target = resizeHost(event);
    session = beginColResize("pane", event.clientX, widthPx());
    setActive(true);
    lockPageResize(true);
    props.onWidthChange?.(widthPx(), "start");
    try {
      target.setPointerCapture?.(event.pointerId);
    } catch {
      /* jsdom / 指针未激活时 capture 会抛，会话仍跟元素上的 move/up */
    }
  };

  const onPointerMove = (event: PointerEvent): void => {
    if (!session) return;
    const next = session.startWidth + paneDelta(side(), session.startX, event.clientX);
    const width = Math.min(props.maxWidth ?? Number.POSITIVE_INFINITY, Math.max(props.minWidth, next));
    if (width === widthPx()) return;
    props.onWidthChange?.(width, "move");
  };

  const onPointerUp = (event: PointerEvent): void => {
    if (!session) return;
    const target = resizeHost(event);
    try {
      target.releasePointerCapture?.(event.pointerId);
    } catch {
      /* 没有捕获时忽略 */
    }
    finish(event.clientX);
  };

  const onLostCapture = (): void => finish(null);

  const onKeyDown = (event: KeyboardEvent): void => {
    const current = spec();
    const delta = horizontalListDelta(event.key);
    let next: number | null = null;
    if (delta !== null) {
      const signed = side() === "end" ? -delta : delta;
      next = nudgeColWidth(widthPx(), current, signed);
    } else {
      const edge = listEdgeKey(event.key);
      if (edge && listEdgeIsStart(edge)) next = current.minWidth;
      else if (edge && current.maxWidth !== undefined) next = current.maxWidth;
      else return;
    }
    event.preventDefault();
    if (next === widthPx()) return;
    props.onWidthChange?.(next, "end");
  };

  onCleanup(() => {
    if (session) lockPageResize(false);
  });

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={props.label ?? "调节面板宽度"}
      aria-valuemin={minPx()}
      aria-valuenow={Math.round(widthPx())}
      aria-valuemax={props.maxWidth ?? undefined}
      tabindex="0"
      class="yohu-pane-resizer"
      data-side={side()}
      data-active={presenceAttr(active())}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onLostPointerCapture={onLostCapture}
      onKeyDown={onKeyDown}
    />
  );
}

export { paneDelta };
