/**
 * 剪贴板同步的 toast 判定（纯函数）。只处理 `mirror/clipboard` 事件，不重复错误句
 * （错误句由 `IpcError.message` 承担）。
 */

import type { MirrorClipboardDirection } from "@yohu/api";

export interface MirrorClipboardEvent {
  direction: MirrorClipboardDirection;
  chars: number;
  ok: boolean;
  truncated: boolean;
}

export interface MirrorToast {
  text: string;
  tone: "neutral" | "danger";
}

/** 事件 → toast。返回 `null` 表示不弹（例如本机 → 设备成功，有即时反馈）。 */
export function clipboardToast(event: MirrorClipboardEvent): MirrorToast | null {
  if (event.direction === "device_to_host") {
    if (!event.ok) {
      return { text: "剪贴板被占用，未同步", tone: "danger" };
    }
    const tail = event.truncated ? "，已截断" : "";
    return { text: `已同步设备剪贴板（${event.chars} 字${tail}）`, tone: "neutral" };
  }
  // host_to_device
  if (!event.ok) {
    // 人工方向失败已走 IpcError 提示，事件不再弹。
    return null;
  }
  if (event.truncated) {
    return { text: `已粘贴（已截断到 ${event.chars} 字）`, tone: "neutral" };
  }
  return null;
}
