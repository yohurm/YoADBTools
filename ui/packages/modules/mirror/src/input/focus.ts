/**
 * 键盘归属（ADR-v6-052 §7.1 三级表）的推导——**没有私有状态机**。
 *
 * 真源只有两个：
 * - `document.activeElement` 是否在舞台里（`stageHasFocus`）→ `stage`；
 * - 页眉「键盘」开关的显式闩 → `capture`。
 * 二者合起来由 `mirrorFocusMode` 推出三级。**指针事件不写键盘归属**：
 * 指针捕获 / `lostpointercapture` / `pointerleave` 只处理指针（`reportPointerLeave`
 * 只发 Cancel），不能碰焦点态——这条是 2026-12-15 的根因（ADR-v6-054）。
 */

export type MirrorFocusMode = "none" | "stage" | "capture";

/** 焦点在舞台（含舞台内的 IME sink）里吗。`document.activeElement` 是唯一真源。 */
export function stageHasFocus(active: Element | null, stage: Element | null): boolean {
  return stage !== null && active !== null && stage.contains(active);
}

/** 三级推导：`capture` 是舞台内的显式闩；否则 DOM 焦点在舞台里即 `stage`。 */
export function mirrorFocusMode(stageFocused: boolean, capturing: boolean): MirrorFocusMode {
  if (capturing && stageFocused) return "capture";
  return stageFocused ? "stage" : "none";
}
