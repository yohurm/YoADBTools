import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

import { Density } from "@yohu/ui";
import {
  DEFAULT_LOG_DISPLAY_COLUMNS,
  formatColumns,
} from "./editor/format";
import { ALL_LOG_DISPLAY_COLUMNS, defaultFormatOptions, headerWidth } from "./editor/format-columns";
import { dataRowHeight, logClipContentWidth } from "./layout";
import { logsChromeActions } from "./logs-chrome-actions";

function loadSrc(name: string): string {
  const candidates = [
    resolve(process.cwd(), `src/${name}`),
    resolve(process.cwd(), `packages/modules/logs/src/${name}`),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const logsCss = loadSrc("logs.css");

describe("日志清单布局契约", () => {
  it("清单壳自持滚轴，状态行不跟列表滚", () => {
    expect(logsCss).toMatch(/\.yohu-logs__list\s*\{[^}]*display:\s*flex/);
    expect(logsCss).not.toContain("yohu-logs__cols--head");
    expect(logsCss).toContain("yohu-logs__head");
    expect(logsCss).not.toMatch(/\.yohu-logs__head\s*\{[^}]*height:/);
    expect(logsCss).not.toContain("yohu-logs__head-line");
    expect(logsCss).toMatch(/\.yohu-logs__list-body\s*\{[^}]*overflow:\s*hidden/);
    expect(logsCss).toMatch(/\.yohu-logs__status\s*\{[^}]*flex-shrink:\s*0/);
    expect(logsCss).not.toMatch(/overflow-y:\s*(auto|scroll)/);
    expect(logsCss).not.toMatch(/overflow:\s*(auto|scroll)/);
  });

  it("列轨道不在模块 CSS 写死，行是文档不是格子", () => {
    expect(logsCss).not.toMatch(/\.yohu-logs__cols\s*\{[^}]*grid-template-columns:/);
    expect(logsCss).not.toMatch(/\.yohu-logs__row\s*\{[^}]*grid-template-columns:/);
    expect(logsCss).toMatch(/\.yohu-logs__row\s*\{[^}]*user-select:\s*text/);
    expect(logsCss).toMatch(/\.yohu-logs__row\s*\{[^}]*white-space:\s*pre/);
    expect(logsCss).not.toContain("::highlight(yohu-log-sel)");
    expect(logsCss).not.toContain("::highlight");
    expect(logsCss).not.toContain("yohu-logs__sel-layer");
    expect(logsCss).not.toMatch(/\.yohu-logs__row\s+\.yohu-col-cell/);
    expect(logsCss).toContain("--yohu-doc-sel");
    expect(logsCss).not.toContain("var(--yohu-text-sel-fg)");
    expect(logsCss).toMatch(
      /\.yohu-logs__view \*::selection\s*\{\s*background-color:\s*var\(--yohu-doc-sel\);/,
    );
    expect(logsCss).not.toMatch(/::selection[^{]*\{[^}]*[\s;{]color:/);
    expect(logsCss).not.toMatch(/\.yohu-logs__view \*::selection\s*\{\s*background-color:\s*transparent/);
    expect(logsCss).not.toContain("yohu-logs__row--picked");
    expect(logsCss).not.toContain("isolation: isolate");
    expect(logsCss).not.toContain('[data-select="cell"]');
    expect(logsCss).not.toContain(".yohu-logs__cell");
    expect(logsCss).not.toContain("yohu-logs__list-body--picking");
    expect(logsCss).not.toContain("yohu-col-header");
    expect(logsCss).not.toContain("--yohu-col-tracks");
    expect(logsCss).not.toContain("--yohu-col-cell-pad");
    expect(logsCss).not.toMatch(/\.yohu-logs__row\s*\{[^}]*border-bottom:/);
    expect(logsCss).not.toMatch(/\.yohu-virtual-list__row\s*\{[^}]*border-bottom:/);
    expect(logsCss).not.toContain(".yohu-dialog__body");
    expect(logsCss).not.toContain(".yohu-button");
    expect(logsCss).not.toContain(".yohu-text-field");
    expect(logsCss).not.toContain(".yohu-tooltip__anchor");
    const dialogCandidates = [
      resolve(process.cwd(), "src/NewSessionDialog.tsx"),
      resolve(process.cwd(), "packages/modules/logs/src/NewSessionDialog.tsx"),
    ];
    const dialog =
      dialogCandidates.map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : "")).find(Boolean) ??
      "";
    expect(dialog).toContain('bodyOverflow="hidden"');
    expect(dialog).toContain("YoVirtualList");
    expect(dialog).not.toContain('state="on"');
    expect(dialog).not.toMatch(/<YoScroller[\s>/]/);
    expect(dialog).toContain("YoEmptyState");
    expect(dialog).toContain("YoLoading");
    expect(dialog).toContain("block");
    expect(dialog).toContain("yohu-logs__new-bar");
    expect(dialog).toContain("devicePickerFields");
    expect(dialog).toContain('flex="fill"');
    expect(dialog).not.toContain("yohu-logs__new-list-chrome");
    expect(logsCss).not.toContain(".yohu-logs__new-list-chrome");
    expect(dialog).not.toContain("<YoIndicator");
    expect(dialog).not.toContain('tone="list"');
    expect(dialog).not.toContain("YoFormRow");
    expect(dialog).not.toMatch(/<YoSegmentedButton[\s\S]*?\bblock\b/);
    expect(logsCss).toMatch(/\.yohu-logs__new-list\s*\{[^}]*flex-direction:\s*column/);
    expect(logsCss).not.toMatch(/\.yohu-logs__new-item\s*\{[^}]*height:/);
    expect(logsCss).not.toMatch(/\.yohu-logs__new-item\s*\{[^}]*width:/);
    expect(dialog).toContain("onSubmit");
    expect(dialog).toContain("onCreated");
    expect(dialog).not.toContain("yohu-logs__new-empty");
    expect(dialog).not.toContain("yohu-logs__new-hint");
    expect(dialog).not.toContain("yohu-logs__new-error");
    expect(logsCss).not.toContain(".yohu-logs__new-empty");
    expect(logsCss).not.toContain(".yohu-logs__status-signal");
    expect(logsCss).not.toContain(".yohu-logs__status-lag");
    expect(logsCss).not.toContain(".yohu-logs__status-dot");
    expect(logsCss).not.toContain(".yohu-logs__row--raw");
    expect(dialog).not.toContain("__body");
    expect(logsCss).toMatch(/\.yohu-logs__ch-probe\s*\{[^}]*display:\s*inline/);
    expect(logsCss).not.toMatch(/\.yohu-logs__ch-probe\s*\{[^}]*display:\s*block/);
  });
});

describe("日志显示列", () => {
  it("默认 STANDARD：时间/BOTH/Tag/App/级别，headerWidth=100", () => {
    const options = defaultFormatOptions(DEFAULT_LOG_DISPLAY_COLUMNS);
    expect(headerWidth(options)).toBe(100);
    expect(formatColumns(options).map((c) => c.key)).toEqual([
      "ts",
      "pid",
      "tag",
      "app",
      "level",
      "msg",
    ]);
  });

  it("PID+TID 合成 ProcessThread BOTH，打开 UID 后 header 加 9", () => {
    const options = defaultFormatOptions(ALL_LOG_DISPLAY_COLUMNS);
    expect(formatColumns(options).map((c) => c.key)).toEqual([
      "ts",
      "uid",
      "pid",
      "tag",
      "app",
      "level",
      "msg",
    ]);
    expect(headerWidth(options)).toBe(109);
  });

  it("关闭元数据列后消息仍在", () => {
    const display = { ...DEFAULT_LOG_DISPLAY_COLUMNS, ts: false, uid: false, tag: false, app: false };
    const options = defaultFormatOptions(display);
    expect(formatColumns(options).map((c) => c.key)).toEqual(["pid", "level", "msg"]);
    expect(headerWidth(options)).toBe(12 + 4);
  });

  it("全部元数据关闭只剩消息", () => {
    const display = { ts: false, uid: false, pid: false, tid: false, tag: false, app: false, level: false };
    const options = defaultFormatOptions(display);
    expect(headerWidth(options)).toBe(0);
    expect(formatColumns(options).map((c) => c.key)).toEqual(["msg"]);
  });

  it("数据行高等于密度 token", () => {
    expect(dataRowHeight()).toBe(Density.Comfortable.rowHeight);
    expect(loadSrc("layout.ts")).not.toContain("function controlRowHeight");
    expect(loadSrc("NewSessionDialog.tsx")).toContain("controlRowHeight");
    expect(loadSrc("NewSessionDialog.tsx")).not.toContain("controlRowHeight, NEW_SESSION");
  });

  it("页眉功能栏按采集态增删，不直切 Show", () => {
    expect(logsChromeActions({ capturing: false, overflowed: false })).toEqual([
      "capture",
      "clear",
      "clear-device",
      "export",
    ]);
    expect(logsChromeActions({ capturing: true, overflowed: false })).toEqual([
      "capture",
      "pause",
      "clear",
      "clear-device",
      "export",
    ]);
    expect(logsChromeActions({ capturing: true, overflowed: true })).toEqual([
      "capture",
      "pause",
      "clear",
      "clear-device",
      "export",
      "overflow",
    ]);
  });

  it("清单标题栏走 YoCol 列架，行仍是文档", () => {
    const load = (name: string): string => {
      const candidates = [
        resolve(process.cwd(), `src/${name}`),
        resolve(process.cwd(), `packages/modules/logs/src/${name}`),
      ];
      return candidates.map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : "")).find(Boolean) ?? "";
    };
    const view = load("LogAnalyzerView.tsx");
    expect(view).not.toContain("data-scheme");
    expect(view).not.toContain("logcat.css");
    const filter = load("LogFilterBar.tsx");
    const editorView = load("editor/view.tsx");
    const editorBoard = load("editor/board.ts");
    const formatter = ["format-columns.ts", "format-paint.ts", "format-text.ts"]
      .map((name) => load(`editor/${name}`))
      .join("\n");
    const documentSrc = load("editor/document.ts");
    expect(view).toContain('overflow="hidden"');
    expect(view).toContain('variant="pane"');
    expect(view).toContain("YoScroller");
    expect(view).toContain('title="重命名会话"');
    expect(view.slice(view.indexOf('title="重命名会话"'))).toMatch(
      /<YoScroller state="on">\s*<YoTextField/,
    );
    expect(view).not.toMatch(/<YoScroller[\s\S]*?<YoVirtualList/);
    expect(view).not.toContain("visibleLogColumns");
    expect(view).toContain("LogColumnHeader");
    expect(view).toContain("logDocTrackTemplate");
    expect(view).toContain("YoColFrame");
    expect(view).not.toContain('class="yohu-logs__table"');
    expect(logsCss).not.toContain(".yohu-logs__table");
    expect(view).toContain('cellPad="none"');
    expect(view).toContain('tone="document"');
    expect(view).toContain("logDocTrackTemplate(headerOpts(), chPx())");
    expect(view).not.toContain("formatHeader");
    expect(view).not.toContain("yohu-logs__head-line");
    expect(view).toContain("onInlineScroll");
    expect(view).toContain("--yohu-log-head-shift");
    expect(view).not.toContain("headShift: left");
    expect(logsCss).toContain("--yohu-log-head-shift");
    const header = load("LogColumnHeader.tsx");
    expect(header).toContain("YoColHeader");
    expect(header).toContain("YoColRow");
    expect(header).toContain('pad="none"');
    expect(header).toContain('tone="document"');
    expect(header).toContain("split={");
    expect(header).toContain("onWidthChange");
    expect(header).toContain("YoColHead");
    expect(header).toContain("yohu-logs__head");
    expect(logsCss).not.toContain(".yohu-scroller");
    expect(view).toContain("writeColumns");
    expect(view).toContain("actions={");
    expect(view).toContain("logs-chrome-actions");
    expect(view).toContain("logsChromeActions");
    expect(view).not.toContain("YoPresence");
    expect(view).not.toContain("<YoListPresence");
    expect(view).not.toContain("<Show when={active()?.capturing}");
    expect(logsCss).not.toContain("yohu-logs__head-level");
    expect(filter).toContain("YoListPresence");
    expect(filter).toContain('recipe="chip"');
    expect(filter).toContain("YoChip");
    expect(filter).toContain("onDismiss");
    expect(filter).not.toContain("DismissMark");
    expect(filter).not.toContain("yohu-recipe-dismiss");
    expect(logsCss).not.toContain("yohu-recipe-dismiss");
    expect(logsCss).not.toContain("yohu-chip__remove");
    expect(filter).toContain("YoTextField");
    expect(filter).toContain("YoSearch");
    expect(filter).not.toMatch(/<(input|select|textarea)\b/);
    expect(filter).not.toContain("__body");
    expect(editorView).not.toMatch(/<(input|select|textarea|button)\b/);
    expect(editorView).not.toContain("__body");
    expect(editorView).not.toContain("formatMessage");
    expect(editorView).not.toContain("data-tone");
    expect(editorView).not.toContain("data-box");
    expect(editorView).not.toMatch(/\bFieldSpan\b/);
    expect(editorView).not.toContain("highlightMessage");
    expect(editorView).toContain("yohu-logs__text");
    expect(editorView).toContain("bindMarkupRuns");
    expect(editorView).toContain("bindWashPaint");
    expect(editorView).not.toContain("bindWashCells");
    expect(editorView).not.toContain("yohu-logs__wash");
    expect(editorView).toContain("data-bar");
    expect(view).not.toContain("contentColor");
    expect(formatter).toContain("levelKey");
    expect(formatter).not.toContain("parseLevelLetter");
    expect(formatter).not.toContain("../filter");
    expect(view).not.toContain("__body");
    expect(filter).toContain("scopeBadge");
    const scopeSrc = loadSrc("filter.ts");
    const deviceProj = loadSrc("device-projection.ts");
    expect(scopeSrc).toContain("scopeIsPackage");
    expect(deviceProj).toContain("scopeIsPackage");
    expect(deviceProj).not.toContain('kind === "package"');
    expect(deviceProj).not.toContain('kind !== "package"');
    const scopeBody = scopeSrc.replace('return scope.kind === "package"', "");
    expect(scopeBody).not.toContain('kind === "package"');
    expect(filter).not.toContain('return "System"');
    expect(filter).toContain('type="capsule"');
    expect(filter).toContain("multiple");
    expect(filter).toContain("fill:");
    expect(filter).toContain("ink:");
    expect(filter).toContain("yohuLevelVar(");
    expect(filter.split("var(--" + "yohu-level-").length - 1).toBe(0);
    expect(filter).not.toContain("YoButton");
    expect(view).toContain("action=");
    expect(view).toContain("text={`信号 ${live().signalCount}`}");
    expect(view).toContain("EditorView");
    expect(view).not.toContain("YoVirtualList");
    expect(editorView).toContain("YoVirtualList");
    expect(editorView).toContain('state="on"');
    expect(editorView).toContain("itemHeight={props.itemHeight}");
    expect(editorView).not.toContain("yohu-doc-sel");
    expect(editorView).not.toContain("docSelBandStyle");
    expect(editorView).not.toContain("selSlice");
    expect(editorView).not.toContain("visualLineBoxes");
    expect(editorView).not.toContain("data-box={props.range.box");
    expect(editorView).not.toContain("selectionchange");
    expect(editorView).not.toContain("pickAll");
    expect(editorView).toContain("selectAllChildren");
    expect(view).toContain("viewRef");
    expect(view).not.toContain('querySelector(".yohu-logs__view")');
    expect(view).not.toContain("yohu-virtual-list__inner");
    expect(load("copy-gesture.ts")).toContain("copyScopeIsAll(opts.pick())");
    expect(load("copy-gesture.ts")).not.toContain('kind === "all"');
    expect(load("copy-gesture.ts")).not.toContain('kind !== "all"');
    expect(load("copy-gesture.ts")).not.toContain('kind !== "none"');
    expect(view).toContain("itemHeight={dataRowHeight()}");
    expect(view).not.toContain("hangChars");
    expect(editorView).not.toMatch(/\bhang:\s/);
    expect(load("editor/selection.ts")).not.toContain("hang");
    expect(editorView).not.toContain("wrapBody");
    expect(editorView).not.toContain("VisualBoard");
    expect(editorView).toContain("LineBoard");
    expect(editorView).not.toContain("clipMessage");
    expect(editorView).not.toContain("wrapMessage");
    expect(editorBoard).not.toContain("clipMessage");
    expect(editorBoard).toContain("wrapMessage");
    expect(editorBoard).not.toContain("formatMessage");
    expect(editorView).toContain("data-layout");
    expect(editorView).not.toContain("log_line_layout");
    expect(formatter).not.toContain("log_line_layout");
    expect(formatter).toContain("formatWraps");
    expect(formatter).not.toContain("clipMessage");
    expect(formatter).not.toContain("wrapMessage");
    expect(documentSrc).not.toContain("log_line_layout");
    expect(documentSrc).not.toContain("clipMessage");
    expect(documentSrc).not.toContain("wrapMessage");
    expect(view).toContain("layout={() => props.settings.log_line_layout}");
    expect(view).toContain("logLineWraps");
    expect(view).not.toContain('log_line_layout === "wrap"');
    expect(view).not.toContain('log_line_layout !== "wrap"');
    expect(editorBoard).toContain("logLineWraps");
    expect(editorBoard).not.toContain('layout === "wrap"');
    expect(editorView).toContain("logClipContentWidth");
    expect(editorView).not.toContain('!== "clip"');
    expect(formatter).not.toContain("log-line-layout");
    expect(documentSrc).not.toContain("log-line-layout");
    expect(logsCss).not.toContain("--yohu-log-hang");
    expect(logsCss).not.toContain("--yohu-log-board");
    expect(logsCss).toContain('[data-layout="clip"]');
    expect(editorView).not.toContain("--yohu-log-board");
    expect(editorView).toContain("contentWidth");
    expect(editorView).toContain("onOffset");
    expect(editorView).toContain("onInlineScroll");
    expect(editorView).not.toContain("scrollLeft");
    expect(editorView).not.toContain("hostRef");
    expect(editorView).toContain("chPx");
    expect(view).not.toContain("onInlineOffset");
    expect(view).toContain("chPx={chPx}");
    expect(view).toContain("log_line_layout");
    expect(logsCss).not.toMatch(/\.yohu-logs__row\s*\{[^}]*pre-wrap/);
    expect(view).toContain("onCreated={beginCapture}");
    expect(view).toContain("onCleanup(() => toaster.destroy())");
    expect(view).not.toContain("Toast.success");
  });

  it("重命名窗 open 独立于载荷，出场后再清 target", () => {
    const load = (name: string): string => {
      const candidates = [
        resolve(process.cwd(), `src/${name}`),
        resolve(process.cwd(), `packages/modules/logs/src/${name}`),
      ];
      return candidates.map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : "")).find(Boolean) ?? "";
    };
    const view = load("LogAnalyzerView.tsx");
    expect(view).not.toContain("data-scheme");
    expect(view).not.toContain("logcat.css");
    expect(view).toContain("renameOpen");
    expect(view).toContain("onExitComplete");
    expect(view).toContain("open={renameOpen}");
    expect(view).not.toContain("open={() => renameTarget() !== null}");
    expect(view).not.toContain("onClose={() => setRenameTarget(null)}");
    const confirm = view.slice(view.indexOf("logStore.renameSession"), view.indexOf("确定"));
    expect(confirm).toContain("setRenameOpen(false)");
    expect(confirm).not.toContain("setRenameTarget(null)");
  });
});

describe("日志级别色单源", () => {
  it("行 --yohu-log-ink 由 Document range / barInk 写入，CSS 不再列 V–F 映射", () => {
    expect(logsCss).toContain('--yohu-log-ink: var(--yohu-fg-3)');
    expect(logsCss).not.toMatch(/\[data-level="[vdiwe]"\]/);
    expect(logsCss).not.toContain("--yohu-level-f-bg");
    expect(logsCss).not.toContain('[data-paint="invert"]');
    expect(logsCss).not.toContain("padding-inline: 0.5ch");
    expect(logsCss).not.toContain("margin-inline: -0.5ch");
    expect(logsCss).toContain("line-height: var(--yohu-font-leading-data)");
    expect(logsCss).toContain("line-height: var(--yohu-row-height)");
    expect(logsCss).not.toContain('[data-tone="ink"]');
    expect(logsCss).not.toContain('[data-tone="wash"]');
    expect(logsCss).not.toContain('[data-box="line"]');
    expect(logsCss).not.toContain("display: contents");
    expect(logsCss).not.toContain("yohu-logs__mark");
    expect(logsCss).not.toMatch(/\[data-box="line"\][^{]*\{[^}]*display:\s*inline-block/);
    expect(logsCss).not.toMatch(/\[data-box="line"\][^{]*\{[^}]*position:\s*absolute/);
    expect(logsCss).not.toContain('[data-tone="badge"]');
    expect(logsCss).not.toMatch(/\[data-tone="wash"\][^{]*\{[^}]*border-radius/);
    expect(logsCss).not.toMatch(/\[data-box="line"\][^{]*\{[^}]*border-radius/);
    expect(logsCss).not.toContain("yohu-logs__wash");
    expect(logsCss).toMatch(/\.yohu-logs__text\s*\{[^}]*--yohu-wash-image/);
    expect(logsCss).toMatch(/\.yohu-logs__text\s*\{[^}]*height:\s*100%/);
    const markupCss = loadSrc("editor/markup.css");
    expect(markupCss).toContain("::highlight(yohu-ink-level-d)");
    expect(markupCss).toContain("::highlight(yohu-wash-level-d)");
    expect(markupCss).toContain("::highlight(yohu-wash-level-i)");
    expect(markupCss).toContain("::highlight(yohu-wash-level-f)");
    expect(markupCss).toContain("::highlight(yohu-log-mark)");
    expect(markupCss).not.toMatch(/::highlight\(yohu-wash-level-d\)\s*\{[^}]*background-color/);
    expect(markupCss).not.toMatch(/::highlight\(yohu-wash-logcat-level-d-bg\)\s*\{[^}]*background-color/);
    expect(markupCss).not.toContain("::selection");
    expect(markupCss).not.toContain("data-tone");
    expect(markupCss).not.toContain("data-box");
    expect(logsCss).toContain('[data-bar="level"]');
    expect(logsCss).not.toContain(".yohu-logs__row-ts");
    expect(logsCss).not.toContain(".yohu-logs__row-uid");
    expect(logsCss).not.toContain(".yohu-logs__row-pid");
    expect(logsCss).not.toContain("--yohu-log-tag");
    expect(logsCss).toMatch(/\.yohu-logs__row\s*\{[^}]*color:\s*var\(--yohu-fg\)/);
    expect(logsCss).not.toContain("[data-tint-msg]");
    expect(logsCss).toContain("var(--yohu-log-ink)");
    expect(logsCss).not.toMatch(/\.yohu-logs__row-level\s*\{[^}]*text-align:\s*center/);
    expect(logsCss).not.toContain("[data-level] .yohu-logs__row-msg");
    expect(logsCss).not.toContain("data-scheme");
    expect(logsCss).not.toContain("var(--yohu-logcat-msg-");
    expect(loadSrc("color/logcat.css")).toBe("");
    expect(loadSrc("color/index.ts")).toBe("");
    expect(logsCss.includes(`#${"FF6B68"}`)).toBe(false);
    expect(logsCss).not.toContain(".yohu-logs__level--");
    expect(logsCss).not.toContain(".yohu-logs__row--bar-");
    expect(logsCss).toContain(".yohu-logs__levels {");
    expect(logsCss).not.toMatch(/\.yohu-logs__levels\s*\{[^}]*font-size:/);
    expect(logsCss).not.toContain(".yohu-logs__levels-chrome");
    expect(logsCss).not.toContain(".yohu-logs__level-slot");
    expect(logsCss).not.toMatch(/\.yohu-logs__levels\s*\{[^}]*overflow:\s*hidden/);
    expect(logsCss).not.toMatch(/\.yohu-logs__levels\s*\{[^}]*border:/);
    expect(logsCss).not.toContain(".yohu-logs__level-slot:not(:last-child)");
    expect(logsCss).not.toMatch(/\.yohu-logs__new-list\s*\{[^}]*border:/);
    expect(logsCss).not.toContain("color-mix");
    expect(logsCss).not.toContain("--yohu-button-ink");
    expect(logsCss).not.toContain("--yohu-button-fill");
    expect(logsCss).not.toMatch(/z-index:\s*1/);
    expect(logsCss).toContain("z-index: var(--yohu-z-overlay)");
    expect(logsCss).not.toContain(".yohu-button");
    expect(logsCss).not.toContain(".yohu-text-field");
    expect(logsCss).not.toContain("[aria-pressed]");
    expect(logsCss).not.toContain(".yohu-tooltip__anchor");
    expect(logsCss).not.toContain(".yohu-virtual-list");
    expect(logsCss).not.toMatch(/box-shadow:\s*inset 0 calc\(-1 \* var\(--yohu-stroke-accent\)\)/);
    expect(logsCss).not.toMatch(/\.yohu-logs__row-tag\s*\{\s*color:\s*var\(--yohu-accent\)/);
  });
});

describe("墙钟宽度", () => {
  it("store 测试不另写显示长度", () => {
    const src = loadSrc("store.test.ts");
    expect(src).not.toContain("clockDisplayLen:");
    expect(src).not.toContain("TIME_DISPLAY_LEN:");
  });
});

describe("标签针比较只写一处", () => {
  it("same_tag_needle_once", () => {
    const src = loadSrc("filter.ts");
    const needle = "equalsAsciiIgnoreCase(" + "item, tag)";
    expect(src.split(needle).length - 1).toBe(1);
    expect(src).toContain("sameTagNeedle(");
  });
});

describe("clip 内容宽（Soft-Wrap 关才横滑）", () => {
  it("clip 按最长行 + 1 列折 px，给 VirtualList 声明 inner 宽", () => {
    expect(logClipContentWidth("clip", 120, 8)).toBe(968);
  });

  it("wrap 吃视口软折，不声明横滑宽", () => {
    expect(logClipContentWidth("wrap", 500, 8)).toBe(0);
  });

  it("chPx 未测到（0）时不猜宽度", () => {
    expect(logClipContentWidth("clip", 120, 0)).toBe(0);
  });

  it("无行（maxChars 0 / 负）不声明横滑宽", () => {
    expect(logClipContentWidth("clip", 0, 8)).toBe(0);
    expect(logClipContentWidth("clip", -5, 10)).toBe(0);
  });
});

describe("标签间隔只写一次", () => {
  it("tag_gap_once", () => {
    const src = loadSrc("filter.ts");
    const needle = '"' + ', "';
    expect(src.split(needle).length - 1).toBe(1);
    expect(src).toContain("tagGap(");
  });
});
