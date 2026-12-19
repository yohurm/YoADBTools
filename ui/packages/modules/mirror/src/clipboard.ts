/**
 * 剪贴板同步的 toast 判定（纯函数）。处理 `mirror/clipboard` 事件和手动粘贴回执，不重复错误句
 * （错误句由 `IpcError.message` 承担）。
 */

import type { MirrorClipboardDirection, MirrorPasteOutcome } from "@yohu/api";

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

const refusalText: Record<NonNullable<MirrorPasteOutcome["refusal"]>, string> = {
  empty: "剪贴板没有可粘贴的内容",
  control_off: "投屏控制已关闭或会话已变更",
  no_route: "当前剪贴板内容不适用于此操作",
  too_large: "内容超过投屏暂存上限，请使用文件管理",
  no_file_stage: "设备暂存目录不可用",
  unsupported: "当前平台不支持此操作",
};

export function pasteToast(result: MirrorPasteOutcome): MirrorToast | null {
  if (!result.ok) {
    return { text: result.refusal ? refusalText[result.refusal] : "粘贴失败", tone: "danger" };
  }
  if (result.kind === "files" || result.kind === "image") {
    return { text: `已暂存到 ${result.note}，请在设备上选择文件`, tone: "neutral" };
  }
  if (result.truncated) return { text: `文本已截断到 ${result.chars} 字`, tone: "neutral" };
  return null;
}
