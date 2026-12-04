/**
 * 输入事件合并（纯函数，无 DOM，可单测）。
 *
 * 规则（ADR-v6-052 §4.2）：
 * - **只在同一批内合并**；不跨批搬移、不重排。
 * - 连续 `pointer move` 折叠为一条（保留最后一个位置）。
 * - 连续 `wheel` 累加（h/v 求和）。
 * - `down` / `up` / `key` / `text` / `device_key` / `device_command` 一律不合并、不丢。
 */

import type { MirrorInputEvent } from "@yohu/api";

function isMove(ev: MirrorInputEvent): boolean {
  return ev.kind === "pointer" && ev.phase === "move";
}

function isWheel(ev: MirrorInputEvent): boolean {
  return ev.kind === "wheel";
}

/** 同一批内合并。保持首次出现顺序；被合并的同类只留最后一个代表。 */
export function mergeBatch(events: readonly MirrorInputEvent[]): MirrorInputEvent[] {
  const out: MirrorInputEvent[] = [];
  for (const ev of events) {
    const prev = out[out.length - 1];
    if (prev && isMove(prev) && isMove(ev)) {
      out[out.length - 1] = ev;
      continue;
    }
    if (prev && isWheel(prev) && isWheel(ev)) {
      const a = prev as Extract<MirrorInputEvent, { kind: "wheel" }>;
      const b = ev as Extract<MirrorInputEvent, { kind: "wheel" }>;
      out[out.length - 1] = { kind: "wheel", x: b.x, y: b.y, h: a.h + b.h, v: a.v + b.v };
      continue;
    }
    out.push(ev);
  }
  return out;
}

/** 批次是否只含可丢弃事件（`move` / `wheel`）。壳侧背压判据同一条。 */
export function onlyDroppable(events: readonly MirrorInputEvent[]): boolean {
  return events.every((ev) => isMove(ev) || isWheel(ev));
}
