/**
 * DOM 适配层：指针捕获谓词 + 事件 → 语义事件。产品策略不在这里（在 classify/bindings）。
 *
 * 指针捕获谓词（原 `mirror-pointer.ts`）并到这里，与 `setPointerCapture` 调用同文件。
 */

import type { MirrorInputEvent, MirrorPointerButton, MirrorPointerPhase } from "@yohu/api";

/** 按下才 setPointerCapture。move 不抓。 */
export function mirrorPointerCaptures(phase: MirrorPointerPhase): boolean {
  return phase === "down";
}

/** 抬起 / 取消才 releasePointerCapture。 */
export function mirrorPointerReleases(phase: MirrorPointerPhase): boolean {
  return phase === "up" || phase === "cancel";
}

/** DOM `PointerEvent.button` → 语义按钮。认不出返回 `null`。 */
export function buttonOf(code: number): MirrorPointerButton | null {
  switch (code) {
    case 0:
      return "primary";
    case 1:
      return "middle";
    case 2:
      return "secondary";
    case 3:
      return "fourth";
    case 4:
      return "fifth";
    default:
      return null;
  }
}

/** 指针语义事件（客户区物理像素）。 */
export function pointerEvent(
  phase: MirrorPointerPhase,
  button: MirrorPointerButton,
  x: number,
  y: number,
  shift: boolean,
): MirrorInputEvent {
  return { kind: "pointer", phase, button, x, y, shift };
}
