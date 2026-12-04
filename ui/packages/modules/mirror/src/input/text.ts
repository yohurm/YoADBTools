/**
 * IME 文本缓冲：组合期只累积，`compositionend` 或空闲 flush 才产出。
 *
 * 服务端 `INJECT_TEXT` 按 300 字节切包（在壳侧 core），这里只管「什么时候把一段缓冲区
 * 变成一条 `text` 事件」。组合期（`compositionstart` 未 `end`）**不发**任何事件。
 */

/** 空闲多久自动 flush（毫秒）。 */
export const TEXT_FLUSH_IDLE_MS = 120;

export class TextBuffer {
  private buf = "";
  private composing = false;

  /** `compositionstart`：进入组合期。 */
  begin(): void {
    this.composing = true;
  }

  /** 组合期结束：用最终文本替换缓冲（`update` 已累积过中间态，不能重复追加）。 */
  end(text: string): string[] {
    this.composing = false;
    if (text) this.buf = text;
    return this.take();
  }

  /** 组合进行中：只更新缓冲，不产出（返回空数组）。 */
  update(text: string): string[] {
    this.buf = text;
    return [];
  }

  /** 非组合期的普通键入：直接进缓冲并 flush。 */
  type(text: string): string[] {
    if (this.composing) {
      this.buf += text;
      return [];
    }
    this.buf += text;
    return this.take();
  }

  /** 空闲 flush（定时器到点）。 */
  flush(): string[] {
    if (this.composing) return [];
    return this.take();
  }

  get isComposing(): boolean {
    return this.composing;
  }

  get pending(): string {
    return this.buf;
  }

  private take(): string[] {
    if (!this.buf) return [];
    const out = this.buf;
    this.buf = "";
    return [out];
  }
}
