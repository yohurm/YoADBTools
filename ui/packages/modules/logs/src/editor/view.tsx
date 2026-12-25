/**
 * EditorView：1 可视行 = 1 条文档行（只认硬 \\n）。
 * 本文件只 Host + 组合：Document 文本、Markup 着色、关键字偏移、原生选区。
 * 禁止视口预切进文档、禁止 CSS hang、禁止回调 Formatter、禁止按 range 拆 span 盒。
 * BACKGROUND 几何在 markup-wash（文本节点 1ch 格），本文件只组合。
 */

import {
  Show,
  createContext,
  createEffect,
  createMemo,
  createSignal,
  on,
  onCleanup,
  onMount,
  useContext,
  type Accessor,
  type JSX,
} from "solid-js";

import { type LogLine, type LogLineLayout } from "@yohu/api";
import { YoVirtualList } from "@yohu/ui";

import { keywordRangesInWindows } from "../highlight";
import { logClipContentWidth } from "../layout";
import { LineBoard, visualRowKey, type VisualLine } from "./board";
import { EMPTY_MESSAGES, LogDocument, type FormatOptions } from "./document";
import type { ViewRow } from "../stack";
import "./markup.css";
import { markupRunsFromRanges, markupWashCells } from "./markup-model";
import { MARKUP_MARK_NAME, nameMarkupRuns } from "./markup-policy";
import { bindMarkupRuns } from "./markup-registry";
import { bindWashPaint } from "./markup-wash";

/** 父级通过句柄操作编辑器，不点内部 class。 */
export type EditorViewHandle = {
  selectAll: () => void;
};

const ViewBind = createContext<{
  keyword: Accessor<string>;
}>();

function VisualRow(props: { item: VisualLine; index: number }) {
  const bind = useContext(ViewBind)!;
  // 行在 flow 里按条目身份存活；同一 seq 的批次复用不得唤醒整窗着色。
  const seq = createMemo(() => props.item.seq);
  const docFrom = createMemo(() => props.item.docFrom);
  const bar = createMemo(() => props.item.bar);
  const barInk = createMemo(() => props.item.barInk);
  const signal = createMemo(() => props.item.signal);
  const collapsed = createMemo(() => props.item.collapsedAfter);
  const rowSig = createMemo(() => {
    const line = props.item;
    return [line.seq, line.wrapIndex, line.text, line.bar, line.barInk ?? "", line.signal ?? "", line.collapsedAfter ?? 0, bind.keyword()].join("\u0001");
  });
  let textEl: HTMLSpanElement | undefined;
  createEffect(
    on(rowSig, () => {
      const line = props.item;
      const keyword = bind.keyword();
      const el = textEl;
      if (!el) {
        return;
      }
      if (el.childNodes.length !== 1 || el.firstChild?.nodeType !== Node.TEXT_NODE) {
        el.textContent = line.text;
      } else if ((el.firstChild as Text).data !== line.text) {
        (el.firstChild as Text).data = line.text;
      }
      const node = el.firstChild;
      if (!node || node.nodeType !== Node.TEXT_NODE) {
        return;
      }
      const markup = markupRunsFromRanges(line.ranges);
      const runs = [
        ...nameMarkupRuns(markup),
        ...keywordRangesInWindows(line.text, line.ranges, keyword).map((hit) => ({
          from: hit.from,
          to: hit.to,
          name: MARKUP_MARK_NAME,
        })),
      ];
      const wash = markupWashCells(markup);
      const stopInk = bindMarkupRuns(node as Text, runs);
      const stopWash = bindWashPaint(el, wash);
      onCleanup(() => {
        stopInk();
        stopWash();
      });
    }),
  );
  return (
    <div
      class="yohu-logs__cols yohu-logs__row"
      data-seq={String(seq())}
      data-doc-from={String(docFrom())}
      data-bar={bar()}
      style={(barInk() ? { "--yohu-log-ink": barInk() } : {}) as JSX.CSSProperties}
      classList={{
        "yohu-logs__row--signal": signal() !== undefined,
      }}
    >
      <span class="yohu-logs__text" ref={(el) => { textEl = el; }} />
      <Show when={collapsed()}>
        <span class="yohu-logs__row-fold" data-log-chrome>
          …{collapsed()} 帧折叠
        </span>
      </Show>
    </div>
  );
}

export function EditorView(props: {
  rows: Accessor<readonly ViewRow[]>;
  options: Accessor<FormatOptions>;
  layout: Accessor<LogLineLayout>;
  rowChars: Accessor<number>;
  chPx: Accessor<number>;
  itemHeight: number;
  onInlineScroll?: (left: number) => void;
  keyword: Accessor<string>;
  following: Accessor<boolean>;
  onRead: () => void;
  onAtBottomChange: (atBottom: boolean) => void;
  onAtTopChange?: (atTop: boolean) => void;
  onRowContextMenu: (row: { line: LogLine }, event: MouseEvent) => void;
  /** attach / detach 成对：onCleanup 回传 null，父级据此拒绝复制。 */
  documentRef?: (doc: LogDocument | null) => void;
  /** 视图句柄：父级用 selectAll()，不再 querySelector 内部 class。 */
  viewRef?: (handle: EditorViewHandle | null) => void;
}) {
  const logDoc = new LogDocument();
  const board = new LineBoard();
  const [rev, setRev] = createSignal(0);
  let viewEl: HTMLDivElement | undefined;
  onMount(() => {
    props.documentRef?.(logDoc);
    if (viewEl) {
      props.viewRef?.({
        selectAll: () => {
          if (viewEl) {
            window.getSelection()?.selectAllChildren(viewEl);
          }
        },
      });
    }
  });
  onCleanup(() => {
    props.documentRef?.(null);
    props.viewRef?.(null);
    logDoc.clear();
  });

  createEffect(() => {
    const optChanged = logDoc.setOptions(props.options());
    const docChanged = logDoc.sync(props.rows());
    if (optChanged || docChanged) {
      setRev((n) => n + 1);
    }
  });

  // 分页补偿使用排版后的视觉行，自动换行与多行消息均计入高度。
  const visual = createMemo<{ lines: VisualLine[]; shift: number }>((previous) => {
    rev();
    const lines = board.project(
      logDoc.messages.length === 0 ? EMPTY_MESSAGES : logDoc.messages,
      props.rowChars(),
      props.layout(),
    );
    const old = previous?.lines;
    let shift = previous?.shift ?? 0;
    if (old?.length && lines.length && old[0] !== lines[0]) {
      const a = old[0]!;
      const b = lines[0]!;
      if (a.seq > b.seq) {
        const added = lines.findIndex((item) => item.line === a.line && item.wrapIndex === a.wrapIndex);
        if (added > 0) shift -= added;
      } else if (a.seq < b.seq && old.at(-1)!.seq >= b.seq) {
        const removed = old.indexOf(b);
        if (removed > 0) shift += removed;
      }
    }
    return { lines, shift };
  });
  const items = () => visual().lines;

  /** 关键字是行级着色依赖：先收成字符串 memo，日志批更新不得把每行 effect 全唤醒。 */
  const keyword = createMemo(() => props.keyword());

  const contentWidth = createMemo(() => {
    // 先读 items：确保 board 已投影（maxChars 是最新值），同时订阅 rev 让新增长行重算。
    void items();
    return logClipContentWidth(props.layout(), board.maxColumns(), props.chPx());
  });

  return (
    <ViewBind.Provider
      value={{ keyword }}
    >
      <div
        class="yohu-logs__view"
        data-layout={props.layout()}
        ref={(el) => { viewEl = el; }}
        onPointerDown={(event) => {
          if (event.target instanceof Element && event.target.closest(".yohu-logs__row")) props.onRead();
        }}
      >
        <YoVirtualList<VisualLine>
          items={items}
          itemHeight={props.itemHeight}
          getItemKey={visualRowKey}
          contentWidth={contentWidth}
          autoScrollToBottom={props.following}
          lineScale={() => ({ total: items().length, at: 0 })}
          docShift={() => visual().shift}
          onAtBottomChange={props.onAtBottomChange}
          onAtTopChange={props.onAtTopChange}
          ariaLabel="日志列表"
          onOffset={(_, inline) => props.onInlineScroll?.(inline)}
          onRowContextMenu={(row, _key, event) => props.onRowContextMenu(row, event)}
          renderRow={VisualRow}
          state="on"
        />
      </div>
    </ViewBind.Provider>
  );
}
