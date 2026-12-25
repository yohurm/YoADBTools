/** 阅读意图和采集生命周期正交。只有手势、明确操作或生命周期事件能改变阅读模式。 */
export type ReadingMode = "tail" | "reading" | "paused-tail" | "paused-reading" | "history" | "history-tail";
export type ReadingEvent = "start" | "leave" | "follow" | "pause" | "unpause" | "stop" | "clear";

export function transition(mode: ReadingMode, event: ReadingEvent): ReadingMode {
  if (event === "start") return "tail";
  if (event === "stop") return pinsEnd(mode) ? "history-tail" : "history";
  if (isHistory(mode)) {
    if (event === "leave") return "history";
    return event === "follow" ? "history-tail" : mode;
  }
  switch (event) {
    case "pause":
      return isFollowing(mode) ? "paused-tail" : "paused-reading";
    case "unpause":
      return isFollowing(mode) ? "tail" : "reading";
    case "leave":
      return isPaused(mode) ? "paused-reading" : "reading";
    case "follow":
    case "clear":
      return isPaused(mode) ? "paused-tail" : "tail";
  }
}

export const isFollowing = (mode: ReadingMode) => mode === "tail" || mode === "paused-tail";
export const isPaused = (mode: ReadingMode) => mode === "paused-tail" || mode === "paused-reading";

export const isHistory = (mode: ReadingMode) => mode === "history" || mode === "history-tail";
export const pinsEnd = (mode: ReadingMode) => mode === "tail" || mode === "history-tail";
