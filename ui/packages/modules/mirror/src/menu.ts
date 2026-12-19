/**
 * 投屏舞台右键场景表（ADR-v6-019）。动作经 ctx 注入，View 不自挂宿主。
 *
 * 每项显式绑定一个谓词（`control-ready.ts`）：需要控制通道的项 `mirrorControlReady`；
 * 截图 `mirrorPictureReady`；全屏 `mirrorPlaybackReady`。
 */

import type { ClipKind, PasteIntent } from "@yohu/api";
import { defineContextMenu } from "@yohu/ui";

export type MirrorStageMenuAction =
  | "back"
  | "home"
  | "app-switch"
  | "copy"
  | "cut"
  | "paste"
  | "text"
  | "files"
  | "image"
  | "paste_and_send"
  | "clipboard_only"
  | "screenshot"
  | "fullscreen"
  | "keyboard";

export interface MirrorStageMenuCtx {
  /** 控制通道可用（`mirrorControlReady`）。 */
  control: boolean;
  /** 有画面（`mirrorPictureReady`）。 */
  pictureReady: boolean;
  /** 可播放（`mirrorPlaybackReady`）。 */
  playbackReady: boolean;
  /** 键盘捕获是否开。 */
  keyboardCapture: boolean;
  back: () => void;
  home: () => void;
  appSwitch: () => void;
  copy: () => void;
  cut: () => void;
  kinds: readonly ClipKind[];
  paste: (intent: PasteIntent) => void;
  screenshot: () => void;
  fullscreen: () => void;
  toggleKeyboard: () => void;
}

export const mirrorStageMenu = defineContextMenu<MirrorStageMenuCtx, MirrorStageMenuAction>({
  id: "mirror.stage",
  items: (ctx) => [
    { id: "back", label: "返回", disabled: !ctx.control },
    { id: "home", label: "Home", disabled: !ctx.control },
    { id: "app-switch", label: "多任务", disabled: !ctx.control },
    { id: "copy", label: "复制（注入）", disabled: !ctx.control },
    { id: "cut", label: "剪切（注入）", disabled: !ctx.control },
    // 自动粘贴即使摘要不可用也允许触发，执行时重新读取。
    { id: "paste", label: "粘贴到设备", disabled: !ctx.control },
    ...(ctx.control && ctx.kinds.includes("text") ? [
      { id: "text" as const, label: "粘贴为纯文本" },
      { id: "clipboard_only" as const, label: "只写入设备剪贴板" },
      { id: "paste_and_send" as const, label: "粘贴并发送" },
    ] : []),
    ...(ctx.control && ctx.kinds.includes("files") ? [{ id: "files" as const, label: "暂存文件到设备" }] : []),
    ...(ctx.control && ctx.kinds.includes("image") ? [{ id: "image" as const, label: "暂存图片到设备" }] : []),
    { id: "screenshot", label: "截图", disabled: !ctx.pictureReady },
    { id: "fullscreen", label: "面板内全屏", disabled: !ctx.playbackReady },
    {
      id: "keyboard",
      label: ctx.keyboardCapture ? "关闭键盘捕获" : "开启键盘捕获",
      disabled: !ctx.control,
    },
  ],
  onSelect: (id, ctx) => {
    switch (id) {
      case "back":
        return ctx.back();
      case "home":
        return ctx.home();
      case "app-switch":
        return ctx.appSwitch();
      case "copy":
        return ctx.copy();
      case "cut":
        return ctx.cut();
      case "paste":
        return ctx.paste("auto");
      case "text":
      case "clipboard_only":
      case "paste_and_send":
      case "files":
      case "image":
        return ctx.paste(id);
      case "screenshot":
        return ctx.screenshot();
      case "fullscreen":
        return ctx.fullscreen();
      case "keyboard":
        return ctx.toggleKeyboard();
      default: {
        const _gone: never = id;
        return _gone;
      }
    }
  },
});
