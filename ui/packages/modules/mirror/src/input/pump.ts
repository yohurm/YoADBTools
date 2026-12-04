/**
 * 输入队列 + 组包（背压）。
 *
 * 规则（ADR-v6-052 §10）：
 * - 队列上限 `INPUT_QUEUE_MAX`；溢出**只丢最旧的 `move`**，含离散事件的条目不丢。
 * - 每包 ≤ `INPUT_BATCH_MAX` 条；rAF 一帧一包（rAF 在 `attach.ts`，这里只做取包）。
 */

import type { MirrorInputEvent } from "@yohu/api";
import { MIRROR_INPUT_BATCH_MAX } from "@yohu/api";

import { mergeBatch } from "./model";

/** 队列上限。 */
export const INPUT_QUEUE_MAX = 64;
/** 每包事件数上限（值来自 `yohu-protocol::mirror::INPUT_BATCH_MAX`，不另立字面量）。 */
export const INPUT_BATCH_MAX = MIRROR_INPUT_BATCH_MAX;
/** 每秒包数上限（诊断用；rAF 自然约 60）。 */
export const INPUT_BATCH_RATE_MAX = 60;

function isMove(ev: MirrorInputEvent): boolean {
  return ev.kind === "pointer" && ev.phase === "move";
}

export class InputPump {
  private queue: MirrorInputEvent[] = [];

  get size(): number {
    return this.queue.length;
  }

  /** 入队一条。溢出时丢最旧 `move`；没有可丢的 `move` 才丢最旧一条。 */
  push(ev: MirrorInputEvent): void {
    this.queue.push(ev);
    while (this.queue.length > INPUT_QUEUE_MAX) {
      const idx = this.queue.findIndex(isMove);
      this.queue.splice(idx === -1 ? 0 : idx, 1);
    }
  }

  pushAll(events: readonly MirrorInputEvent[]): void {
    for (const ev of events) this.push(ev);
  }

  /** 取一包：最多 `INPUT_BATCH_MAX` 条，批内合并后返回；队列相应缩短。 */
  takeBatch(): MirrorInputEvent[] {
    if (this.queue.length === 0) return [];
    const slice = this.queue.splice(0, INPUT_BATCH_MAX);
    return mergeBatch(slice);
  }

  /** 丢弃全部（失焦 / 失控制）。 */
  clear(): void {
    this.queue = [];
  }
}
