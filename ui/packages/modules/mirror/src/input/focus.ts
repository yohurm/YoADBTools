/**
 * 键盘捕获 / 焦点状态（纯状态，无 DOM）。
 *
 * 三级（ADR-v6-052 §7.1）：
 * - `none`：无焦点，全归工作台。
 * - `stage`：舞台焦点，仅命令修饰键 + V 归设备（由绑定表判）。
 * - `capture`：键盘捕获，除 `Esc` 外全部进设备。
 */

export type MirrorFocusMode = "none" | "stage" | "capture";

export class FocusState {
  private mode: MirrorFocusMode = "none";

  get current(): MirrorFocusMode {
    return this.mode;
  }

  /** 点击舞台进入 `stage`。 */
  focusStage(): void {
    if (this.mode !== "capture") this.mode = "stage";
  }

  /** 焦点离开舞台：退回 `none`。 */
  blur(): void {
    this.mode = "none";
  }

  /** 开关捕获。开捕获要求已在舞台焦点。 */
  setCapture(on: boolean): boolean {
    if (on) {
      if (this.mode === "none") return false;
      this.mode = "capture";
      return true;
    }
    this.mode = "stage";
    return true;
  }

  /** 捕获中。此时按键默认进设备。 */
  get capturing(): boolean {
    return this.mode === "capture";
  }
}
