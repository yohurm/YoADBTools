/**
 * LineBoard：Document.text → 可视行。
 * clip = Soft-Wrap 关：文档已含 hang 空格，超长行不按视口拆。
 * wrap = Soft-Wrap 开：文档无 hang 空格；超长行按视口切到第 0 列。
 * 禁止视口预切进文档、禁止 CSS hang、禁止回调 Formatter。
 */

import { logLineWraps, type LogLine, type LogLineLayout, type SignalKind } from "@yohu/api";

import { extendStored, type ContentBar, type DocMessage, type FormatRange } from "./document";
import { findHeadOverlap } from "../stream/seq";

export type VisualLine = {
  seq: number;
  wrapIndex: number;
  docFrom: number;
  text: string;
  /** 等宽显示列（CJK / 全角 / emoji 记 2，组合符记 0）。clip 横滑宽按它算。 */
  columns: number;
  ranges: FormatRange[];
  bar: ContentBar;
  barInk?: string;
  signal?: SignalKind;
  collapsedAfter?: number;
  line: LogLine;
};

const EMPTY_VISUAL: VisualLine[] = [];

function sliceRanges(ranges: readonly FormatRange[], from: number, to: number): FormatRange[] {
  const out: FormatRange[] = [];
  for (const range of ranges) {
    const start = Math.max(range.start, from);
    const end = Math.min(range.end, to);
    if (end <= start) {
      continue;
    }
    out.push({ ...range, start: start - from, end: end - from });
  }
  return out;
}

function lineOf(
  message: DocMessage,
  wrapIndex: number,
  docFrom: number,
  text: string,
  last: boolean,
): VisualLine {
  return {
    seq: message.seq,
    wrapIndex,
    docFrom,
    text,
    columns: displayColumns(text),
    ranges: sliceRanges(message.ranges, docFrom, docFrom + text.length),
    bar: message.bar,
    barInk: message.barInk,
    signal: message.signal,
    collapsedAfter: last ? message.collapsedAfter : undefined,
    line: message.line,
  };
}

function hardBreaks(text: string): { text: string; from: number }[] {
  const parts = text.split("\n");
  let offset = 0;
  const last = parts.length - 1;
  return parts.map((part, index) => {
    const from = offset;
    offset += part.length + (index === last ? 0 : 1);
    return { text: part, from };
  });
}

/** 只按文档硬 \\n 切开。hang 已在 Document 空格里。 */
export function documentLines(message: DocMessage): VisualLine[] {
  const parts = hardBreaks(message.text);
  const last = parts.length - 1;
  return parts.map((part, wrapIndex) =>
    lineOf(message, wrapIndex, part.from, part.text, wrapIndex === last),
  );
}

function wrapDocumentLine(text: string, from: number, width: number): { text: string; from: number }[] {
  const w = Math.max(1, Math.floor(width));
  if (text.length === 0) {
    return [{ text: "", from }];
  }
  if (!(w < text.length)) {
    return [{ text, from }];
  }
  const out: { text: string; from: number }[] = [];
  for (let i = 0; i < text.length; i += w) {
    out.push({ text: text.slice(i, i + w), from: from + i });
  }
  return out;
}

/** Soft-Wrap 开：文档行再按视口切，续行第 0 列。 */
export function wrapMessage(message: DocMessage, rowChars: number): VisualLine[] {
  const width = Math.max(1, Math.floor(rowChars) || Number.MAX_SAFE_INTEGER);
  const slices = hardBreaks(message.text).flatMap((part) => wrapDocumentLine(part.text, part.from, width));
  const last = slices.length - 1;
  return slices.length > 0
    ? slices.map((slice, wrapIndex) => lineOf(message, wrapIndex, slice.from, slice.text, wrapIndex === last))
    : [lineOf(message, 0, 0, "", true)];
}

function documentLineChars(line: VisualLine): number {
  return line.text.length;
}

export function documentMaxChars(lines: readonly VisualLine[]): number {
  let max = 0;
  for (const line of lines) {
    max = Math.max(max, documentLineChars(line));
  }
  return max;
}

/* 等宽终端列：East Asian Wide/Fullwidth 与 emoji 占 2 格；组合符 / 零宽不占格。
 * 与 LogCat 的等宽网格一致，clip 横滑宽按显示列算，不按 UTF-16 码元数。 */
function isZeroWidthCodePoint(cp: number): boolean {
  return (
    (cp >= 0x0300 && cp <= 0x036f) ||
    (cp >= 0x1ab0 && cp <= 0x1aff) ||
    (cp >= 0x1dc0 && cp <= 0x1dff) ||
    (cp >= 0x20d0 && cp <= 0x20ff) ||
    (cp >= 0xfe00 && cp <= 0xfe0f) ||
    (cp >= 0xfe20 && cp <= 0xfe2f) ||
    cp === 0x200b ||
    cp === 0x200c ||
    cp === 0x200d ||
    cp === 0x2060
  );
}

function isWideCodePoint(cp: number): boolean {
  return (
    (cp >= 0x1100 && cp <= 0x115f) ||
    (cp >= 0x2e80 && cp <= 0x303e) ||
    (cp >= 0x3041 && cp <= 0x33ff) ||
    (cp >= 0x3400 && cp <= 0x4dbf) ||
    (cp >= 0x4e00 && cp <= 0x9fff) ||
    (cp >= 0xa000 && cp <= 0xa4cf) ||
    (cp >= 0xa960 && cp <= 0xa97f) ||
    (cp >= 0xac00 && cp <= 0xd7a3) ||
    (cp >= 0xf900 && cp <= 0xfaff) ||
    (cp >= 0xfe10 && cp <= 0xfe19) ||
    (cp >= 0xfe30 && cp <= 0xfe6f) ||
    (cp >= 0xff00 && cp <= 0xff60) ||
    (cp >= 0xffe0 && cp <= 0xffe6) ||
    (cp >= 0x1f000 && cp <= 0x1faff) ||
    (cp >= 0x20000 && cp <= 0x3fffd)
  );
}

/** 等宽列数。代理对按一个码点算；CJK / 全角 / emoji 记 2，组合符记 0。 */
export function displayColumns(text: string): number {
  let columns = 0;
  for (const ch of text) {
    const cp = ch.codePointAt(0) ?? 0;
    if (isZeroWidthCodePoint(cp)) {
      continue;
    }
    columns += isWideCodePoint(cp) ? 2 : 1;
  }
  return columns;
}

export function documentMaxColumns(lines: readonly VisualLine[]): number {
  let max = 0;
  for (const line of lines) {
    max = Math.max(max, line.columns);
  }
  return max;
}

function maxCharsOf(lines: readonly VisualLine[]): number {
  return documentMaxChars(lines);
}

function projectMessage(message: DocMessage, rowChars: number, layout: LogLineLayout): VisualLine[] {
  return logLineWraps(layout) ? wrapMessage(message, rowChars) : documentLines(message);
}

/** 头部保留尾部：新批次首行在旧批次的偏移。唯一 seq 对账原语见 `stream/seq`。 */
function headOverlap(prev: readonly DocMessage[], next: readonly DocMessage[]): number {
  return findHeadOverlap(prev, next, (message) => message.seq);
}

/** 名称补齐可能只改中间一行，首尾相同不足以证明整段可复用。 */
function sameMessages(prev: readonly DocMessage[], next: readonly DocMessage[], start: number, count: number): boolean {
  for (let i = 0; i < count; i++) if (prev[start + i] !== next[i]) return false;
  return true;
}

export class LineBoard {
  private messages: readonly DocMessage[] | null = null;
  private rowChars = -1;
  private layout: LogLineLayout = "clip";
  private items: VisualLine[] = EMPTY_VISUAL;
  private maxCharsValue = 0;
  private maxColumnsValue = 0;
  // 按不可变消息复用排版结果。已淘汰的消息不在这里延长生命周期。
  private projected = new WeakMap<DocMessage, VisualLine[]>();

  private linesOf(message: DocMessage): VisualLine[] {
    let lines = this.projected.get(message);
    if (!lines) {
      lines = projectMessage(message, this.rowChars, this.layout);
      this.projected.set(message, lines);
    }
    return lines;
  }

  /** 文档最长可视行宽（运行最大值，增删增量维护，不每次扫全表）。 */
  maxChars(): number {
    return this.maxCharsValue;
  }

  /** 文档最长显示列（等宽网格，含 CJK 双宽；clip 横滑宽按它算）。 */
  maxColumns(): number {
    return this.maxColumnsValue;
  }

  project(messages: readonly DocMessage[], rowChars: number, layout: LogLineLayout): VisualLine[] {
    const widthKey = logLineWraps(layout) ? rowChars : 0;
    if (messages === this.messages && widthKey === this.rowChars && layout === this.layout) {
      return this.items;
    }
    if (widthKey !== this.rowChars || layout !== this.layout) {
      this.rowChars = widthKey;
      this.layout = layout;
      this.projected = new WeakMap();
      this.messages = null;
    }
    if (messages === this.messages) {
      return this.items;
    }
    if (messages.length === 0) {
      this.messages = messages;
      this.items = EMPTY_VISUAL;
      this.maxCharsValue = 0;
      this.maxColumnsValue = 0;
      return this.items;
    }
    const prev = this.messages;
    if (prev && prev.length > 0) {
      const evicted = headOverlap(prev, messages);
      const keep = evicted >= 0 ? prev.length - evicted : -1;
      if (
        evicted >= 0 &&
        keep > 0 &&
        keep <= messages.length &&
        sameMessages(prev, messages, evicted, keep)
      ) {
        const removeCount = evicted > 0 ? this.countVisual(prev, evicted) : 0;
        const removedLines = evicted > 0 ? this.items.slice(0, removeCount) : EMPTY_VISUAL;
        const keptItems = evicted > 0 ? this.items.slice(removeCount) : this.items;
        const oldMax = this.maxCharsValue;
        const oldMaxColumns = this.maxColumnsValue;
        if (keep === messages.length) {
          this.items = keptItems;
          this.messages = messages;
          this.refreshMaxAfterDrop(removedLines, oldMax, oldMaxColumns);
          return this.items;
        }
        const tail = messages.slice(keep).flatMap((row) => this.linesOf(row));
        this.items = evicted > 0 ? keptItems.concat(tail) : extendStored(this.items, EMPTY_VISUAL, tail);
        this.messages = messages;
        this.refreshMaxAfterDrop(removedLines, oldMax, oldMaxColumns);
        this.maxCharsValue = Math.max(this.maxCharsValue, maxCharsOf(tail));
        this.maxColumnsValue = Math.max(this.maxColumnsValue, documentMaxColumns(tail));
        return this.items;
      }
    }
    this.items = messages.flatMap((row) => this.linesOf(row));
    this.messages = messages;
    this.maxCharsValue = maxCharsOf(this.items);
    this.maxColumnsValue = documentMaxColumns(this.items);
    return this.items;
  }

  /** 旧批次前 n 条消息占多少可视行。 */
  private countVisual(prev: readonly DocMessage[], n: number): number {
    let count = 0;
    for (let i = 0; i < n && count < this.items.length; i += 1) {
      const seq = prev[i]!.seq;
      while (count < this.items.length && this.items[count]!.seq === seq) {
        count += 1;
      }
    }
    return count;
  }

  /** 头部淘汰后更新最长行：只有丢掉的行曾达到旧最大值时才重算。 */
  private refreshMaxAfterDrop(
    removedLines: readonly VisualLine[],
    oldMax: number,
    oldMaxColumns: number,
  ): void {
    if (removedLines.length === 0) {
      return;
    }
    if (maxCharsOf(removedLines) >= oldMax) {
      this.maxCharsValue = maxCharsOf(this.items);
    }
    if (documentMaxColumns(removedLines) >= oldMaxColumns) {
      this.maxColumnsValue = documentMaxColumns(this.items);
    }
  }
}

export function visualRowKey(row: VisualLine): string {
  return `${row.seq}-${row.wrapIndex}`;
}
