/**
 * 文件管理模块：设备文件浏览 / push-pull 传输 / 删除 / 新建。
 * 只导出 descriptor；注册由 apps/shell 完成（模块不依赖 @yohu/workbench）。
 */

import { ModuleId, ModuleTitle } from "@yohu/api";

import { FileView } from "./FileView";

export { PreviewWindow } from "./preview/PreviewWindow";

export const descriptor = {
  id: ModuleId.Files,
  title: ModuleTitle.Files,
  icon: "folder" as const,
  selectionMode: "singleRequired" as const,
  Component: FileView,
};
