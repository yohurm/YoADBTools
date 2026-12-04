/**
 * 绑定表数据（复用 `@yohu/ui` 的 `KeyChord` / `matchesChord` / `isModKey`，不自建匹配器）。
 *
 * 本文件只声明「哪个组合做什么」，匹配与平台命令修饰键判定在组件库。
 * `Ctrl` 在 macOS 上是命令修饰键（Cmd），由 `isModKey` 决定，不写死键名。
 */

import type { KeyChord } from "@yohu/ui";

/** 本页键盘动作。 */
export type MirrorKeyAction =
  | "paste" // Ctrl+V：同步剪贴板并粘贴
  | "copy" // Ctrl+Alt+C：注入 COPY
  | "cut" // Ctrl+Alt+X：注入 CUT
  | "injectPaste" // Ctrl+Alt+V：仅注入 PASTE 键
  | "escape"; // Esc：先关捕获，无捕获则退全屏

export interface MirrorBinding {
  action: MirrorKeyAction;
  chord: KeyChord;
}

/**
 * 绑定表。`KeyChord.ctrl` 是**命令修饰键**（macOS = Cmd，其余 = Ctrl，由 `isModKey` 判定）。
 * `Ctrl+Alt` 是本产品对上游 `MOD` 的显式偏离（见 ADR-v6-052）：
 * `MOD` 在 WebView 内与工作台快捷键冲突。
 */
export const MIRROR_BINDINGS: readonly MirrorBinding[] = [
  { action: "paste", chord: { key: "v", ctrl: true } },
  { action: "copy", chord: { key: "c", ctrl: true, alt: true } },
  { action: "cut", chord: { key: "x", ctrl: true, alt: true } },
  { action: "injectPaste", chord: { key: "v", ctrl: true, alt: true } },
  { action: "escape", chord: { key: "escape" } },
] as const;
