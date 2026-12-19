/**
 * YoVirtualList —— 定高行虚拟列表（L4 视图）。
 * 只做槽位池、滚动、选区与换位。行盒铬走独立模块 list-row（YoListRow）。
 * HarmonyOS 对照：长列表虚拟化；背板透明贴合 canvas。
 *
 * 滚动拆三拍：像素滚动只改会话偏移并写平面 transform；原点过行高才换窗；条铬吃声明尺。
 * 泛型组件：`.yohu-virtual-list` 只裁切；纵滚与产品条内组合 YoScroller
 *（视口 overflow hidden，滚轮改会话偏移）。声明尺时视口 scrollTop 恒 0，`__inner` 撑总高并由 transform 平移。
 * 文件清单 YoColFrame 表头跟 data-gutter 对齐；日志表头同 Frame（cellPad=none），clip 横滑靠 contentWidth + axis=both。
 * 溢出让出侧轨，禁止 scrollbar-gutter。
 * fill / 投放框宽走 measureVirtualViewContentWidth（clientWidth 减 gutter padding），不进侧轨。
 * 总高变化后 handle.sync() 再量侧轨，过滤变短必须收回 gutter。
 * pool：For 身份只有槽位 0..poolSize-1，环形绑数，origin 步进只换一条。
 * flow：For 身份是可视下标；簇钉 origin 行顶，禁止 lead/tail gap 改 spacer。
 * 几何走 L2 `virtualRowBoxStyle`（absolute + translate3d）/ `virtualFlowRowStyle`。
 * 行宿主是 YoListRow，不挂 yohu-interactive / focus-ring。
 * 滚动改 transform / data-key / 行 props，不拆行节点。
 * renderRow 是 Component<{item, index}>：同一组件实例就地换绑。禁止函数快照返回新 JSX
 *（Solid 会当新树卸载，文件行 ColTrack 整行重挂，WebView2 闪白）。
 * 禁止按文件名 / seq 把进出窗口的行交给 For。
 *
 * 选择模式：传入 `selectedKey` + `onSelectRow` 时开启单选——
 * roving tabindex、↑/↓/Home/End 移动、Enter/Space 选中、目标行滚入视野并聚焦、
 * `role=listbox/option` + `aria-selected`（对齐 UI设计系统-v6.md §5）。
 * 行自绘选中底（`YoListRow`）；投放框是 list-frame 叠加层。禁止挂 YoIndicator fill。
 * 选中片行级禁动（不挂配方 selected）。
 * `onReorder` 开启整行按住拖动换位：过臂距后浮层跟指针、源行占位、邻行让位、缝上插条；松手提交 from/to。
 * 未开启选择模式时行不参与焦点序列（日志列表性能优先）。槽位回收时原生 Selection 不跨原点保留。
 * `tone` 默认 document（无分割线）；文件清单显式 list。`hotKey` 是行热态，不是模块 class。
 *
 * 注意：`itemHeight` / `overscan` / `rowHeight` 为功能性配置项（非主题 token），
 * 由调用方指定，仅用于定位计算；所有配色/字号/间距仍走 tokens。
 */
import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount, untrack } from "solid-js";
import type { Accessor, Component, JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { YoListFrame, listFrameBox } from "../list-frame";
import { YoListRow, isListRowHot, type YoListRowTone } from "../list-row";
import { ReorderBar, scheduleReorderBarReady } from "./ReorderBar";
import { ReorderOverlay } from "./ReorderOverlay";
import { createReorderBinder } from "./reorder-binder";
import {
  insertIndexFromPointerY,
  overlayOffset,
  reorderBarOffset,
  reorderKeyIsSource,
  reorderSlotIsPlaceholder,
  rowTopInViewport,
  shiftForReorder,
} from "./reorder-model";
import {
  applyReorderKey,
  previewDest,
  reorderResultIsNoop,
  reorderSlotAttr,
  reorderSourceAttr,
} from "./reorder-policy";
import { isModKey } from "../keymap/chord";
import { YoScroller, type YoScrollerHandle, type ScrollerBarState } from "./Scroller";
import {
  INDEX_PAGE_MARGIN,
  indexAtTail,
  indexFetchAt,
  indexFromOffset,
  indexPageHolds,
  indexPageShift,
  indexTailOffset,
  indexViewRows,
} from "./index-model";
import { scrollerPlaneTransform, type ScrollerAxis } from "./scroller-model";
import {
  VIRTUAL_DEFAULT_ITEM_HEIGHT,
  VIRTUAL_DEFAULT_OVERSCAN,
  VIRTUAL_FOCUS_RETRY_LIMIT,
  isStuckToBottom,
  isVirtualMulti,
  isVirtualRowSelected,
  isVirtualSelectable,
  isVirtualSelectionEmpty,
  virtualActiveKey,
  virtualClusterStyle,
  virtualFlowRowStyle,
  virtualFlowWindow,
  virtualInnerWidth,
  virtualIndicatorBox,
  virtualIndexOfKey,
  virtualKeyIntentIsCommit,
  virtualListLayout,
  virtualListLayoutIsFlow,
  virtualNearestScrollTop,
  virtualPoolOrigin,
  virtualPoolBindIndex,
  virtualPoolSize,
  virtualPoolSlots,
  resolveVirtualListTone,
  virtualRowBoxStyle,
  virtualRowKey,
  virtualRowTop,
  virtualTotalHeight,
} from "./virtuallist-model";
import { measureVirtualViewContentWidth } from "./virtuallist-measure";
import {
  isPendingFocusAdopted,
  resolveVirtualListKeyAction,
  shouldEmitAtBottom,
  virtualHostAttrs,
  virtualRowAttrs,
} from "./virtuallist-policy";
import "./VirtualList.css";

export interface YoVirtualListProps<T> {
  /** 数据源（响应式访问器） */
  items: Accessor<T[]>;
  /** 行高（px），默认 22 */
  itemHeight?: number;
  /** 可视区外的预渲染行数，默认 10 */
  overscan?: number;
  /** 行 key（用于稳定定位与测试），默认取 index */
  getItemKey?: (item: T, index: number) => string | number;
  /** 行视图。必须是稳定身份的 Component，读 props.item 就地更新。禁止 (item) => JSX 快照。 */
  renderRow: Component<{ item: T; index: number }>;
  /** 是否自动跟随滚动到底部（响应式访问器） */
  autoScrollToBottom?: Accessor<boolean>;
  /**
   * 贴底状态变化（由实时滚动度量驱动，不是镜像状态）。
   * 离开底部 → false；滚回底部（阈值内）→ true。
   * 程序化滚底不会误报离开。
   */
  onAtBottomChange?: (atBottom: boolean) => void;
  /** 触顶变化：用于分页向更早命中继续取页（ADR-v6-050）。 */
  onAtTopChange?: (atTop: boolean) => void;
  /** 当前选中行 key（提供即开启单选选择模式；null = 未选中） */
  selectedKey?: Accessor<string | number | null>;
  /** 多选 key 集（提供则优先于 selectedKey，listbox 为多选） */
  selectedKeys?: Accessor<ReadonlySet<string | number>>;
  /** 选中变化回调（点击/键盘统一入口；由调用方更新 selectedKey） */
  onSelectRow?: (item: T, key: string | number, event?: MouseEvent | KeyboardEvent) => void;
  /** 行右键（统一交给 openContextMenu，页面不要自挂菜单） */
  onRowContextMenu?: (item: T, key: string | number, event: MouseEvent) => void;
  /** 选择模式下 listbox 的无障碍名称 */
  ariaLabel?: string;
  /** 选择行的无障碍名称。必须来自条目身份，不能使用可变的显示摘要。 */
  getItemAriaLabel?: (item: T, index: number) => string;
  /** 滚轴视口（YoScroller view）。投放命中读 handle.offset()，禁止模块读 view.scrollTop。 */
  hostRef?: (el: HTMLDivElement) => void;
  /** 内嵌滚轴。钉底 / 投放偏移走这里，禁止模块写 view.scrollTop。 */
  handle?: (api: YoScrollerHandle) => void;
  /** 会话偏移。像素滚动不进 Solid；表头横滑读 inline。 */
  onOffset?: (block: number, inline: number) => void;
  /**
   * 行号滚轴。`total` 是文档行数，`at` 是 `items[0]` 对应的文档行。
   * `at + items.length >= total` 时文档已在本地：内层只留视口高，拖动只改可见下标。
   * 盖不住整份文档时才经 `onLine` 补页。
   */
  lineScale?: Accessor<{ total: number; at: number } | undefined>;
  /** 文档头被裁掉的累计行数。未跟尾时滚动偏移退回同样的行。 */
  docShift?: Accessor<number>;
  /** 文档盖不住视口时，要补的文档行号。同一帧只报一次。 */
  onLine?: (index: number) => void;
  /**
   * 行铬。默认 document：虚拟化只负责视口，不画格子线。
   * Family B 文件清单显式 tone="list" 才有行间 hairline。
   * 禁止默认画线再让文档列表去关。
   */
  tone?: YoListRowTone;
  /**
   * chip：特殊铬 16。ripple：默认 Ripple 圆角，铺满行。
   * 操作清单由 opsListBindings 写入 ripple。文件清单不传，保持直角。
   */
  rowRadius?: "chip" | "ripple";
  /**
   * 行热态 key（投放命中目录等）。与选中正交。
   * 行底走 YoListRow fill=hot；框走 YoListFrame 叠加层。禁止模块 --drop。
   */
  hotKey?: Accessor<string | number | null | undefined>;
  /**
   * 提供即开启整行按住拖动换位。点选仍走 onSelectRow；按下移动过臂距才抬起浮层。
   * 松手提交 from/to；原槽或 Escape 不回调。键盘 Ctrl/Meta+↑/↓ 同一入口。
   */
  onReorder?: (from: number, to: number) => void;
  /**
   * 文档行宽（px）。abspos 行不撑 scrollWidth，inner 必须显式宽。
   * >0 时 YoScroller axis=both，溢出才出底轨。0 / 缺省 = 只纵滚。
   */
  contentWidth?: Accessor<number>;
  /**
   * 内嵌 YoScroller BarState。默认 auto（停滚淡出）。
   * 日志清单传 on：溢出常显，无法滚动仍不画条。
   */
  state?: ScrollerBarState;
  /** 调用方身份，挂在宿主上。快捷键 closest 用它，不点 `.yohu-virtual-list`。不改盒子。 */
  class?: string;
}

/**
 * 渲染一个定高行虚拟列表。
 */
export function YoVirtualList<T>(props: YoVirtualListProps<T>): JSX.Element {
  const itemHeight = (): number => props.itemHeight ?? VIRTUAL_DEFAULT_ITEM_HEIGHT;
  const overscan = (): number => props.overscan ?? VIRTUAL_DEFAULT_OVERSCAN;

  const [origin, setOrigin] = createSignal(0);
  const [viewportHeight, setViewportHeight] = createSignal(0);
  /** 视口内容盒宽缓存。渲染热路径只读信号，禁止每行/每批重新量样式。 */
  const [viewWidth, setViewWidth] = createSignal(0);
  const [focusTick, setFocusTick] = createSignal(0);
  const [focusKey, setFocusKey] = createSignal<string | number | null>(null);
  const [barReady, setBarReady] = createSignal(false);
  let container: HTMLDivElement | undefined;
  let pendingFocusKey: string | number | null = null;

  function clearPendingFocus(): void {
    pendingFocusKey = null;
  }

  function rowMissing(item: T | undefined): item is undefined {
    return item === undefined;
  }

  function noteViewport(container: HTMLElement): void {
    setViewportHeight(container.clientHeight);
  }

  /** 热路径视口高：优先缓存（RO 维护）；仅缓存未建立时回落读盒（测试/首帧）。 */
  function viewBlockSize(): number {
    const cached = viewportHeight();
    return cached > 0 ? cached : container?.clientHeight ?? 0;
  }

  /** 只在 attach / 尺寸变化 / 溢出让轨变化后量一次。 */
  function refreshViewWidth(): void {
    if (!container) return;
    const width = measureVirtualViewContentWidth(container);
    if (width !== viewWidth()) setViewWidth(width);
  }
  let focusAttempts = 0;
  let isAutoScrolling = false;
  let autoScrollReset = 0;
  let lastAtBottom = true;
  let lastAtTop = true;
  /**
   * 跟尾闸门：视口是否还在我们上一次钉尾的位置上。
   * 用户手势把视口拖离尾部后置 false —— 之后任何数据批都不得把视口拉回尾。
   * 只由三处置位：程序化钉尾 / 用户手势同步判定 / 外部重新请求跟尾。
   */
  let linePinned = true;
  /** 上一轮读到的跟滚标志。false→true 是「外部重新请求跟尾」，要重新接管视口。 */
  let lineFollowed = false;
  let slotCache: number[] = [];
  let scrollerHandle: YoScrollerHandle | undefined;
  let inner: HTMLDivElement | undefined;

  const selectable = (): boolean =>
    isVirtualSelectable(
      props.selectedKey !== undefined,
      props.selectedKeys !== undefined,
      props.onSelectRow !== undefined,
    );

  const multi = (): boolean => isVirtualMulti(props.selectedKeys !== undefined);

  const selectedKeys = (): ReadonlySet<string | number> | undefined => props.selectedKeys?.();
  const selectedKey = (): string | number | null | undefined => props.selectedKey?.();

  const activeKey = createMemo(() => virtualActiveKey(selectedKeys(), selectedKey(), focusKey()));

  let lineSync = false;
  let lineFrame = 0;
  let lineLatched = false;
  let lineSeenAt = Number.NaN;
  let lineAsked = -1;
  let lineSeenDrop = 0;
  const [lineAnchor, setLineAnchor] = createSignal(0);

  const lineScale = (): { total: number; at: number } | undefined => props.lineScale?.();

  const lineCovers = (): boolean => {
    const scale = lineScale();
    if (!scale || scale.total <= 0) return false;
    return scale.at + props.items().length >= scale.total;
  };

  const lineShift = (block: number): number => {
    const scale = lineScale();
    if (!scale) return block;
    return indexPageShift(
      block,
      scale.at,
      props.items().length,
      itemHeight(),
      viewBlockSize(),
    );
  };

  const measureAtBottom = (): boolean => {
    if (!container || !scrollerHandle) return true;
    return isStuckToBottom(extentBlockMemo(), viewBlockSize(), scrollerHandle.offset());
  };

  /**
   * 行号滚轴下的触底判据：末行是否已进视口。
   * 不能用 `measureAtBottom`：`lineCovers()` 时内层只有视口高、偏移恒 0，
   * 拿「总高 − 视口 − 偏移」算会永远判成不在底部，跟尾中的用户滚动就会被误判成冻结。
   */
  const lineAtTail = (): boolean => {
    const scale = lineScale();
    if (!scale) return measureAtBottom();
    const height = itemHeight();
    if (height <= 0) return true;
    const first = indexFromOffset(scrollerOffset(), height);
    return indexAtTail(first, indexViewRows(viewBlockSize(), height), scale.total);
  };

  /**
   * 触底状态唯一上报口：值不变不喊，变了才写 lastAtBottom 并通知调用方。
   * 跟尾（回底恢复）与冻结（离开底部）都走这一条，禁止各处自己比对 lastAtBottom。
   */
  const reportAtBottom = (atBottom: boolean): void => {
    if (!shouldEmitAtBottom(isAutoScrolling, atBottom, lastAtBottom)) return;
    lastAtBottom = atBottom;
    props.onAtBottomChange?.(atBottom);
  };

  /**
   * 程序化滚动后的触底观测（钉尾 / 尺寸变化 / 换文档后）。
   * 跟尾时只报「回到尾部」：离开底部由 `noteUserScroll` 在事件里同步判，
   * 不在这里补——否则程序化钉尾前后的短暂未对齐会被当成用户离开。
   */
  const emitAtBottom = (): void => {
    if (lineSync || isAutoScrolling) return;
    const atBottom = lineAtTail();
    if (lineScale() && props.autoScrollToBottom?.() && !atBottom) return;
    reportAtBottom(atBottom);
  };

  /**
   * 用户手势（滚轮 / 拖轨 / 翻页 / 键盘）后的同步判定。
   * 必须同步：排进 rAF 再判，下一批数据已经把视口钉回尾部，用户的滚动就被吃掉
   * ——「上滑查看被自动下滑」正是这条竞态。判定同时更新跟尾闸门。
   */
  const noteUserScroll = (): void => {
    if (lineSync || isAutoScrolling) return;
    const atBottom = lineAtTail();
    if (lineScale()) linePinned = atBottom;
    reportAtBottom(atBottom);
  };

  const snapToBottom = (): void => {
    if (!scrollerHandle) return;
    isAutoScrolling = true;
    linePinned = true;
    scrollerHandle.scrollToEnd();
    adoptWindow();
    if (typeof requestAnimationFrame === "function") {
      if (autoScrollReset !== 0) cancelAnimationFrame(autoScrollReset);
      autoScrollReset = requestAnimationFrame(() => {
        autoScrollReset = 0;
        isAutoScrolling = false;
      });
    } else {
      isAutoScrolling = false;
    }
  };

  const pageHeight = (): number => virtualTotalHeight(props.items().length, itemHeight());

  const frameHeight = (): number => {
    if (!lineCovers()) return pageHeight();
    const view = viewBlockSize();
    return Math.max(view, itemHeight());
  };

  const extentBlock = (): number => {
    const scale = lineScale();
    if (scale && scale.total > 0) return virtualTotalHeight(scale.total, itemHeight());
    return pageHeight();
  };

  const paintPlane = (block: number, inline: number): void => {
    if (!inner) return;
    const shift = lineCovers() ? 0 : lineScale() ? lineShift(block) : block;
    inner.style.transform = scrollerPlaneTransform(shift, inline);
  };

  const scrollerOffset = (): number => {
    return scrollerHandle?.offset() ?? 0;
  };

  const adoptWindow = (block = scrollerOffset()): void => {
    if (!container) return;
    const view = viewBlockSize();
    if (view !== viewportHeight()) setViewportHeight(view);
    const height = itemHeight();
    const scale = lineScale();
    let originBlock = block;
    if (scale && lineCovers()) {
      const local = Math.max(0, block - scale.at * height);
      const next = virtualPoolOrigin(local, height, overscan(), props.items().length, poolSize());
      setLineAnchor(next * height - local);
      if (next !== origin()) setOrigin(next);
      emitAtBottom();
      return;
    }
    if (scale) originBlock = lineShift(block);
    const next = virtualPoolOrigin(
      originBlock,
      height,
      overscan(),
      props.items().length,
      poolSize(),
    );
    if (next !== origin()) setOrigin(next);
    emitAtBottom();
  };

  const poolSize = createMemo(() =>
    virtualPoolSize(viewportHeight(), itemHeight(), overscan(), props.items().length),
  );

  const slots = createMemo(() => {
    const size = poolSize();
    if (slotCache.length === size) return slotCache;
    slotCache = virtualPoolSlots(size);
    return slotCache;
  });

  /** flow 按条目身份（稳定引用）给 For：追加批次只挂新行，已画行不重绑/不重算样式。 */
  const flowItems = createMemo(() => {
    const items = props.items();
    const window = virtualFlowWindow(origin(), poolSize(), items.length);
    if (window.length === 0) return [];
    const start = window[0]!;
    const end = window[window.length - 1]! + 1;
    return items.slice(start, end);
  });

  const findRowElement = (key: string | number): HTMLElement | null => {
    if (!container) return null;
    for (const el of container.querySelectorAll<HTMLElement>(".yohu-virtual-list__row")) {
      if (el.dataset.key === String(key)) return el;
    }
    return null;
  };

  const selectAt = (index: number, event?: MouseEvent | KeyboardEvent): void => {
    const item = props.items()[index];
    if (rowMissing(item) || !props.onSelectRow) return;
    const key = virtualRowKey(item, index, props.getItemKey);
    setFocusKey(key);
    props.onSelectRow(item, key, event);
  };

  const tone = (): YoListRowTone => resolveVirtualListTone(props.tone);

  const layout = createMemo(() =>
    virtualListLayout({
      tone: tone(),
      selectable: selectable(),
      reordering: props.onReorder !== undefined,
    }),
  );

  const viewContentWidth = (): number => viewWidth();

  const contentInline = createMemo(() =>
    virtualInnerWidth(props.contentWidth?.() ?? 0, viewWidth()),
  );

  const innerWidth = (): number => contentInline();

  /** 数值 memo：实时日志每批 items 引用都变，但几何值不变时不得再推 Scroller / DOM。 */
  const extentBlockMemo = createMemo(() => extentBlock());
  const frameHeightMemo = createMemo(() => frameHeight());

  createEffect(() => {
    void extentBlockMemo();
    void contentInline();
    const api = scrollerHandle;
    if (!api) return;
    queueMicrotask(() => api.sync());
  });

  const scrollerAxis = createMemo((): ScrollerAxis => (contentInline() > 0 ? "both" : "block"));

  const currentHotKey = (): string | number | null => props.hotKey?.() ?? null;

  const frameBox = (): ReturnType<typeof listFrameBox> => {
    void origin();
    void viewportHeight();
    const key = currentHotKey();
    if (key == null || !container) return null;
    const index = virtualIndexOfKey(props.items(), key, props.getItemKey);
    if (index < 0) return null;
    // 投放框是低频路径；未量到才当场补一次，不污染日志滚动热路径。
    const width = viewContentWidth() || measureVirtualViewContentWidth(container);
    return listFrameBox(virtualIndicatorBox(index, itemHeight(), width));
  };

  const rowSnapshot = (row: { index: number; key: string | number }) => {
    const selected = isVirtualRowSelected(row.key, selectable(), selectedKeys(), selectedKey());
    return virtualRowAttrs({
      key: row.key,
      selectable: selectable(),
      selected,
      active: activeKey() === row.key,
      selectionEmpty: isVirtualSelectionEmpty(selectedKeys(), selectedKey()),
      isFirstVisible: row.index === origin(),
    });
  };

  const reorder = createReorderBinder({
    enabled: () => props.onReorder !== undefined,
    count: () => props.items().length,
    captureEl: () => container,
    layout: (from) => {
      const el = container;
      if (!el) return null;
      const box = el.getBoundingClientRect();
      const height = itemHeight();
      const offset = scrollerOffset();
      return {
        listTop: box.top,
        viewportHeight: el.clientHeight,
        sourceTop: rowTopInViewport(box.top, offset, from, height),
        sourceHeight: height,
        insertIndex: (clientY) =>
          insertIndexFromPointerY(box.top, offset, height, props.items().length, clientY),
        barOffset: (insert) => reorderBarOffset(insert, height),
      };
    },
    overlayOffset,
    onCommit: (from, to) => props.onReorder?.(from, to),
    onArmed: (from, key) => {
      if (!props.onSelectRow) return;
      const item = props.items()[from];
      if (rowMissing(item)) return;
      setFocusKey(key);
      props.onSelectRow(item, key);
    },
  });

  const handleRowClick = (index: number, event: MouseEvent): void => {
    if (reorder.consumeClick()) return;
    if (!selectable()) return;
    clearPendingFocus();
    selectAt(index, event);
  };

  const handleRowPointerDown = (index: number, key: string | number, event: PointerEvent): void => {
    reorder.onPointerDown(index, key, event);
  };

  const handleRowKeyDown = (index: number, event: KeyboardEvent): void => {
    if (props.onReorder) {
      const moved = applyReorderKey(event.key, isModKey(event), index, props.items().length);
      if (reorderResultIsNoop(moved)) return;
      if (moved) {
        event.preventDefault();
        props.onReorder(moved.from, moved.to);
        return;
      }
    }
    if (!selectable()) return;
    const action = resolveVirtualListKeyAction(event.key, index, props.items().length);
    if (!action) return;
    event.preventDefault();
    if (virtualKeyIntentIsCommit(action)) {
      selectAt(index);
      return;
    }
    if (action.index === index) return;
    const item = props.items()[action.index];
    if (rowMissing(item)) return;
    pendingFocusKey = virtualRowKey(item, action.index, props.getItemKey);
    focusAttempts = 0;
    selectAt(action.index);
  };

  createEffect(() => {
    if (!selectable()) return;
    void focusTick();
    const single = selectedKey() ?? null;
    const keys = selectedKeys() ?? null;
    const pending = pendingFocusKey;
    if (pending === null || !isPendingFocusAdopted(pending, multi(), single, keys)) {
      clearPendingFocus();
      return;
    }
    const index = virtualIndexOfKey(props.items(), pending, props.getItemKey);
    if (!container || !scrollerHandle || index < 0 || focusAttempts >= VIRTUAL_FOCUS_RETRY_LIMIT) {
      clearPendingFocus();
      return;
    }
    const height = itemHeight();
    const top = virtualNearestScrollTop(
      virtualRowTop(index, height),
      height,
      viewBlockSize(),
      scrollerHandle.offset(),
    );
    if (top !== scrollerHandle.offset()) {
      scrollerHandle.scrollTo(top);
      adoptWindow();
    }
    const el = findRowElement(pending);
    if (!el) {
      focusAttempts += 1;
      setFocusTick((tick) => tick + 1);
      return;
    }
    el.focus({ preventScroll: true });
    clearPendingFocus();
  });

  createEffect(() => {
    void origin();
    if (!selectable() || !container) return;
    const focused = document.activeElement;
    if (!(focused instanceof HTMLElement) || !container.contains(focused)) return;
    if (!focused.classList.contains("yohu-virtual-list__row")) return;
    const active = activeKey();
    const key = focused.dataset.key;
    if (active != null && key === String(active)) return;
    if (active == null && focused.tabIndex === 0) return;
    if (active != null) {
      const next = findRowElement(active);
      if (next) {
        next.focus({ preventScroll: true });
        return;
      }
    }
    focused.blur();
  });

  onMount(() => {
    if (container) {
      noteViewport(container);
      refreshViewWidth();
      if (props.autoScrollToBottom?.() && !lineScale()) {
        snapToBottom();
      }
      if (typeof ResizeObserver !== "undefined") {
        const observer = new ResizeObserver(() => {
          if (container) {
            noteViewport(container);
            refreshViewWidth();
            if (props.autoScrollToBottom?.() && !lineScale()) snapToBottom();
          }
        });
        observer.observe(container);
        onCleanup(() => observer.disconnect());
      }
    }
    onCleanup(() => {
      reorder.destroy();
      if (lineFrame !== 0 && typeof cancelAnimationFrame === "function") {
        cancelAnimationFrame(lineFrame);
      }
      if (autoScrollReset !== 0 && typeof cancelAnimationFrame === "function") {
        cancelAnimationFrame(autoScrollReset);
      }
    });
    scheduleReorderBarReady(setBarReady, onCleanup);
  });

  createEffect(() => {
    const length = props.items().length;
    void poolSize();
    if (!container) return;
    if (props.autoScrollToBottom?.() && !lineScale() && length >= 0) {
      snapToBottom();
      return;
    }
    adoptWindow();
  });

  const host = () =>
    virtualHostAttrs({
      selectable: selectable(),
      multi: multi(),
      tone: props.tone,
      ariaLabel: props.ariaLabel,
      reordering: reorder.session() !== null,
      layout: layout(),
    });

  type BoundRow = { index: number; item: T; key: string | number };

  const RowView = (rowProps: { index: Accessor<number> }) => {
    const bound = (): BoundRow | undefined => {
      const index = rowProps.index();
      if (index < 0) return undefined;
      const item = props.items()[index];
      if (rowMissing(item)) return undefined;
      return { index, item, key: virtualRowKey(item, index, props.getItemKey) };
    };
    const attrs = () => {
      const current = bound();
      return current
        ? rowSnapshot(current)
        : virtualRowAttrs({
            key: "slot",
            selectable: false,
            selected: false,
            active: false,
            selectionEmpty: true,
            isFirstVisible: false,
          });
    };
    return (
      <YoListRow
        class="yohu-virtual-list__row"
        tone={tone()}
        radius={props.rowRadius}
        selected={attrs().selected}
        hot={isListRowHot(attrs()["data-key"], currentHotKey())}
        selectable={attrs().interactive}
        selectedKeys={selectedKeys()}
        dataKey={attrs()["data-key"]}
        dataReorder={reorderSourceAttr(reorderKeyIsSource(reorder.session()?.key, bound()?.key))}
        dataSlot={reorderSlotAttr(reorderKeyIsSource(reorder.session()?.key, bound()?.key))}
        role={attrs().role}
        ariaLabel={(() => {
          const current = bound();
          return current ? props.getItemAriaLabel?.(current.item, current.index) : undefined;
        })()}
        ariaSelected={attrs()["aria-selected"]}
        tabIndex={attrs().tabIndex}
        style={(() => {
          const current = bound();
          if (virtualListLayoutIsFlow(layout())) {
            return virtualFlowRowStyle(itemHeight(), current != null, 0);
          }
          const drag = reorder.session();
          const shift =
            drag && current ? shiftForReorder(current.index, drag.from, previewDest(drag)) : 0;
          return virtualRowBoxStyle(
            current?.index ?? 0,
            itemHeight(),
            shift,
            current != null,
            innerWidth(),
          );
        })()}
        onPointerDown={(event) => {
          const current = bound();
          if (current) handleRowPointerDown(current.index, current.key, event);
        }}
        onClick={(event) => {
          const current = bound();
          if (current) handleRowClick(current.index, event);
        }}
        onContextMenu={(event) => {
          const current = bound();
          if (!current || !props.onRowContextMenu) return;
          event.preventDefault();
          event.stopPropagation();
          props.onRowContextMenu(current.item, current.key, event);
        }}
        onKeyDown={(event) => {
          const current = bound();
          if (current) handleRowKeyDown(current.index, event);
        }}
      >
        <Show when={bound()}>
          {(current) => (
            <Show when={!reorderSlotIsPlaceholder(reorderKeyIsSource(reorder.session()?.key, current().key))}>
              <Dynamic
                component={props.renderRow}
                item={current().item}
                index={current().index}
              />
            </Show>
          )}
        </Show>
      </YoListRow>
    );
  };

  /**
   * flow 行：身份 = 条目本身。追加/裁头只动首尾，已挂行 Node/标记 span 全部复用，
   * 不再每批把整个可视窗口重绑（那是日志样式重算 9k 元素的根因）。
   * flow 只在 document 未选/未换位时出现，行不参与焦点选择。
   */
  const FlowRow = (rowProps: { item: T; index: number }) => {
    const key = () => virtualRowKey(rowProps.item, rowProps.index, props.getItemKey);
    const attrs = () =>
      virtualRowAttrs({
        key: key(),
        selectable: false,
        selected: false,
        active: false,
        selectionEmpty: true,
        isFirstVisible: false,
      });
    return (
      <YoListRow
        class="yohu-virtual-list__row"
        tone={tone()}
        radius={props.rowRadius}
        selected={false}
        hot={isListRowHot(key(), currentHotKey())}
        selectable={false}
        dataKey={attrs()["data-key"]}
        role={attrs().role}
        ariaLabel={props.getItemAriaLabel?.(rowProps.item, rowProps.index)}
        ariaSelected={attrs()["aria-selected"]}
        tabIndex={attrs().tabIndex}
        style={virtualFlowRowStyle(itemHeight(), true, 0)}
        onContextMenu={(event) => {
          if (!props.onRowContextMenu) return;
          event.preventDefault();
          event.stopPropagation();
          props.onRowContextMenu(rowProps.item, key(), event);
        }}
      >
        <Dynamic component={props.renderRow} item={rowProps.item} index={rowProps.index} />
      </YoListRow>
    );
  };

  const moveLine = (top: number): void => {
    const api = scrollerHandle;
    if (lineFrame !== 0 && typeof cancelAnimationFrame === "function") {
      cancelAnimationFrame(lineFrame);
      lineFrame = 0;
    }
    if (!api || Math.abs(api.offset() - top) < 1) return;
    lineSync = true;
    api.scrollTo(top);
    lineSync = false;
  };

  createEffect(() => {
    const scale = lineScale();
    const view = viewBlockSize();
    const height = itemHeight();
    const follow = props.autoScrollToBottom?.() ?? false;
    const drop = props.docShift?.() ?? 0;
    void props.items().length;
    if (!scale || !scrollerHandle) return;
    const at = scale.at;
    const delta = drop - lineSeenDrop;
    lineSeenDrop = drop;
    if (at !== lineSeenAt) lineAsked = -1;
    if (follow !== lineFollowed) {
      lineFollowed = follow;
      // 外部重新请求跟尾（回到底部 / 「N 条新日志」按钮）：重新接管视口。
      if (follow) linePinned = true;
    }
    if (follow && linePinned) {
      lineLatched = true;
      lineSeenAt = at;
      moveLine(indexTailOffset(virtualTotalHeight(scale.total, height), view));
      return;
    }
    if (follow) {
      // 用户手势已把视口拖离尾部：本批不拉回尾，当场抬跟滚（不再等帧拍）。
      lineLatched = false;
      lineSeenAt = at;
      reportAtBottom(false);
    }
    if (lineCovers() && delta !== 0) {
      lineSeenAt = at;
      // 正值=头部被裁，向上补偿；负值=向上分页前插，向下补偿保持视口锚点。
      moveLine(Math.max(0, scrollerHandle.offset() - delta * height));
    }
    const max = indexTailOffset(virtualTotalHeight(scale.total, height), view);
    if (lineCovers() && scrollerHandle.offset() > max) {
      moveLine(max);
    }
    if (lineLatched) {
      lineLatched = false;
      lineSeenAt = at;
      paintPlane(scrollerHandle.offset(), scrollerHandle.offsetInline());
      return;
    }
    if (!lineCovers() && at === lineSeenAt && delta === 0) return;
    lineSeenAt = at;
    paintPlane(scrollerHandle.offset(), scrollerHandle.offsetInline());
    adoptWindow();
  });

  const settleLine = (): void => {
    const scale = lineScale();
    if (!scale) return;
    const height = itemHeight();
    if (height <= 0) return;
    const view = viewBlockSize();
    // 偏移取实时值：帧拍带来的 block 可能已被新批次改写，旧值会把跟尾判定反过来。
    const live = scrollerOffset();
    const viewRows = indexViewRows(view, height);
    const first = indexFromOffset(live, height);
    const atTop = first <= 0;
    if (atTop !== lastAtTop) {
      lastAtTop = atTop;
      props.onAtTopChange?.(atTop);
    }
    const atTail = indexAtTail(first, viewRows, scale.total);
    const follow = props.autoScrollToBottom?.() ?? false;
    if (follow && !atTail) {
      reportAtBottom(false);
    } else if (!follow && atTail) {
      reportAtBottom(true);
    }
    if (lineCovers()) return;
    const pageRows = props.items().length;
    if (indexPageHolds(scale.at, pageRows, first, viewRows, scale.total, INDEX_PAGE_MARGIN)) {
      return;
    }
    if (!props.onLine) return;
    const fetchAt = indexFetchAt(first, Math.max(pageRows, viewRows), viewRows);
    if (fetchAt === lineAsked) return;
    lineAsked = fetchAt;
    props.onLine(fetchAt);
  };

  const reportLine = (): void => {
    if (lineSync) return;
    if (!lineScale()) return;
    if (lineFrame !== 0 && typeof cancelAnimationFrame === "function") {
      cancelAnimationFrame(lineFrame);
    }
    const emit = (): void => {
      lineFrame = 0;
      if (lineSync) return;
      settleLine();
    };
    if (typeof requestAnimationFrame === "function") {
      lineFrame = requestAnimationFrame(emit);
    } else {
      emit();
    }
  };

  return (
    <div
      class={`yohu-virtual-list${props.class ? ` ${props.class}` : ""}`}
      data-tone={host()["data-tone"]}
      data-layout={host()["data-layout"]}
      data-reordering={host()["data-reordering"]}
      role={host().role}
      aria-label={host()["aria-label"]}
      aria-multiselectable={host()["aria-multiselectable"]}
    >
      <YoScroller
        axis={scrollerAxis()}
        state={props.state}
        extent={() => ({
          block: extentBlockMemo(),
          inline: contentInline(),
        })}
        handle={(api) => {
          scrollerHandle = api;
          props.handle?.(api);
        }}
        onOffset={(block, inline) => {
          paintPlane(block, inline);
          adoptWindow(block);
          props.onOffset?.(block, inline);
          reportLine();
        }}
        onUserScroll={() => {
          // 用户手势当场判定跟尾，不等帧拍：数据批不得抢在判定前把视口钉回尾。
          noteUserScroll();
        }}
        viewRef={(el) => {
          container = el;
          props.hostRef?.(el);
          queueMicrotask(refreshViewWidth);
        }}
      >
      <div
        class="yohu-virtual-list__inner"
        ref={(el) => {
          inner = el;
        }}
        style={{
          height: `${frameHeightMemo()}px`,
          ...(contentInline() > 0 ? { width: `${contentInline()}px`, "min-width": "100%" } : {}),
        }}
      >
        <Show when={frameBox() != null && reorder.session() === null}>
          <YoListFrame box={frameBox} />
        </Show>
        <Show when={props.onReorder}>
          <ReorderBar
            open={reorder.session() !== null && !reorder.isHome()}
            y={reorder.barY()}
            ready={barReady()}
          />
        </Show>
        <Show when={virtualListLayoutIsFlow(layout())} fallback={
          <For each={slots()}>
            {(slot) => {
              const index = createMemo(() =>
                virtualPoolBindIndex(origin(), slot, poolSize(), props.items().length),
              );
              return <RowView index={index} />;
            }}
          </For>
        }>
          <div
            class="yohu-virtual-list__cluster"
            style={
              lineCovers()
                ? {
                    position: "absolute",
                    top: `${lineAnchor()}px`,
                    left: "0px",
                    ...(innerWidth() > 0
                      ? { width: `${innerWidth()}px`, right: "auto" as const }
                      : { right: "0px" as const }),
                  }
                : virtualClusterStyle(origin(), itemHeight(), innerWidth())
            }
          >
            <For each={flowItems()}>
              {(item) => {
                const index = untrack(() => props.items().indexOf(item));
                return <FlowRow item={item} index={index < 0 ? 0 : index} />;
              }}
            </For>
          </div>
        </Show>
      </div>
      </YoScroller>
      <Show when={reorder.session()}>
        {(current) => {
          const item = (): T | undefined => props.items()[current().from];
          return (
            <Show when={item()}>
              {(dragged) => (
                <ReorderOverlay
                  open
                  ready={barReady()}
                  y={reorder.overlayY()}
                  height={reorder.overlayHeight()}
                >
                  <Dynamic
                    component={props.renderRow}
                    item={dragged()}
                    index={current().from}
                  />
                </ReorderOverlay>
              )}
            </Show>
          );
        }}
      </Show>
    </div>
  );
}
