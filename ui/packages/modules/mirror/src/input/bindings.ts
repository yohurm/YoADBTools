/**
 * 绑定表数据：每条 chord 对应的动作，以及它在哪个焦点态生效。
 *
 * 匹配与平台命令修饰键判定在 `@yohu/ui`（`KeyChord` / `matchesChord` / `isModKey`），
 * 不自建匹配器。`Ctrl` 在 macOS 上是命令修饰键（Cmd），由 `isModKey` 决定，不写死键名。
 *
 * **焦点态资格（ADR-v6-052 §7.1 三级表）是这张表的一部分，不是 View 里的一句 if。**
 * - 舞台焦点（`stage`）：**只有 `Ctrl+V`** 归设备，其余不拦截（必须能穿到工作台）；
 * - 键盘捕获（`capture`）：整张表生效，除 `Esc` 外全部进设备。
 * 判据只有 `bindingApplies` 一把；`MirrorView` 问 `focus.current`，不问布尔 `capturing`。
 */

import { matchesChord, type KeyChord } from "@yohu/ui";

import type { MirrorFocusMode } from "./focus";

/** 本页键盘动作。 */
export type MirrorKeyAction =
  | "paste" // Ctrl+V：同步剪贴板并粘贴
  | "copy" // Ctrl+Alt+C：注入 COPY
  | "cut" // Ctrl+Alt+X：注入 CUT
  | "injectPaste" // Ctrl+Alt+V：仅注入 PASTE 键
  | "escape"; // Esc：先关捕获，无捕获则退全屏

/** 绑定生效的焦点态（`none` 一律不生效，不入表）。 */
export type MirrorBindingMode = Exclude<MirrorFocusMode, "none">;

export interface MirrorBinding {
  action: MirrorKeyAction;
  chord: KeyChord;
  /** 该绑定在哪些焦点态生效（§7.1）。缺省不是「处处生效」——必须显式列。 */
  modes: readonly MirrorBindingMode[];
}

/**
 * 绑定表。`KeyChord.ctrl` 是**命令修饰键**（macOS = Cmd，其余 = Ctrl，由 `isModKey` 判定）。
 * `Ctrl+Alt` 是本产品对上游 `MOD` 的显式偏离（见 ADR-v6-052）：
 * `MOD` 在 WebView 内与工作台快捷键冲突。
 *
 * 只有 `paste` 声明了 `stage`：舞台焦点（未开键盘捕获）时按 `Ctrl+V` 也能把
 * 本机剪贴板内容送进设备输入框（§7.1「仅 Ctrl+V 归设备；其余不拦截」）。
 */
export const MIRROR_BINDINGS: readonly MirrorBinding[] = [
  { action: "paste", chord: { key: "v", ctrl: true }, modes: ["stage", "capture"] },
  { action: "copy", chord: { key: "c", ctrl: true, alt: true }, modes: ["capture"] },
  { action: "cut", chord: { key: "x", ctrl: true, alt: true }, modes: ["capture"] },
  { action: "injectPaste", chord: { key: "v", ctrl: true, alt: true }, modes: ["capture"] },
  { action: "escape", chord: { key: "escape" }, modes: ["stage", "capture"] },
] as const;

/**
 * 该绑定在该焦点态下是否生效（唯一判据，纯函数，可单测）。
 * `none` 一律 false：没焦点时全部让给工作台。
 */
export function bindingApplies(binding: MirrorBinding, mode: MirrorFocusMode): boolean {
  if (mode === "none") return false;
  return binding.modes.includes(mode);
}

/**
 * 「投屏快捷键」(`mirror_shortcuts` 设置，默认开) 在舞台焦点态生效的编辑类快捷键。
 *
 * 这些**不是**本页动作（不做新语义）：只把 DOM chord 以 `Key{metaState}` 转发给设备，
 * 由 Android 输入框自己执行（撤销/重做/全选/复制/剪切/按词移动/选区…）。
 * `Ctrl+V` 不在此表：它有剪贴板同步语义，走 MIRROR_BINDINGS 的 `paste`。
 * 设置关 → 全部不拦（穿回工作台）。
 */
export const MIRROR_SHORTCUT_CHORDS: readonly KeyChord[] = [
  { key: "a", ctrl: true }, // 全选
  { key: "c", ctrl: true }, // 复制
  { key: "x", ctrl: true }, // 剪切
  { key: "z", ctrl: true }, // 撤销
  { key: "y", ctrl: true }, // 重做
  { key: "z", ctrl: true, shift: true }, // 重做（另一惯例）
  { key: "backspace", ctrl: true }, // 删前一词
  { key: "delete", ctrl: true }, // 删后一词
  { key: "arrowleft", ctrl: true }, // 按词左移
  { key: "arrowright", ctrl: true }, // 按词右移
  { key: "home", ctrl: true }, // 文档首
  { key: "end", ctrl: true }, // 文档尾
  { key: "arrowleft", ctrl: true, shift: true }, // 按词选区
  { key: "arrowright", ctrl: true, shift: true },
  { key: "home", ctrl: true, shift: true },
  { key: "end", ctrl: true, shift: true },
] as const;

/** `mirror_shortcuts` 设置开、舞台焦点时，这条 event 是否命中一条编辑类快捷键。 */
export function mirrorShortcutMatches(event: KeyboardEvent): boolean {
  return MIRROR_SHORTCUT_CHORDS.some((chord) => matchesChord(event, chord));
}
