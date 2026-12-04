/**
 * 粘贴状态判定（ADR-v6-051）。唯一比较点：别处只问这些函数，不直接比字符串。
 *
 * 与 `transfer-state.ts` 分开：粘贴是**一次用户动作**（一个作业含 N 个文件传输），
 * 状态集合与传输不同（没有 `starting`/`stopping`，有 `cancelled`）。
 */

import type { PasteState } from "./types";

export function pasteIsRunning(state: PasteState): boolean {
  return state === "running";
}

export function pasteIsDone(state: PasteState): boolean {
  return state === "done";
}

export function pasteIsFailed(state: PasteState): boolean {
  return state === "failed";
}

export function pasteIsCancelled(state: PasteState): boolean {
  return state === "cancelled";
}

/** 终态。迟到的 `running` 不能覆盖它。 */
export function pasteIsTerminal(state: PasteState): boolean {
  return !pasteIsRunning(state);
}
