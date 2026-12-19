/**
 * 前端契约镜像。
 *
 * 应用身份的运行时唯一来源是 `system.info.identity`。这里不再复制产品名、
 * 标识、版本或关于页文案，`APP_IDENTITY` 只提供加载失败前的空形状。
 * 模块 id、标题和设备安全根是编译期 wire 约定，值由版本门禁与 protocol 对账。
 */

import type { AppIdentity, AppPathCatalog } from "./types";

/** 设备路径安全根（与 yohu-protocol::safety_root 对齐；core SafetyRoot 强制校验）。 */
export const SAFETY_ROOTS = ["/sdcard", "/storage"] as const;

/** 文件模块默认浏览根（protocol `safety_root::SDCARD`）。 */
export const DEFAULT_BROWSE_ROOT = SAFETY_ROOTS[0];

/** 模块 id（与 ModuleDescriptor.id、data_root/modules/<id> 一致）。 */
export const ModuleId = {
  Terminal: "adb-terminal",
  Files: "file-manager",
  Logs: "log-analyzer",
  Mirror: "screen-mirror",
  Settings: "settings",
} as const;

export type ModuleId = (typeof ModuleId)[keyof typeof ModuleId];

/** 模块导航 / 页眉展示名（与 yohu-protocol::module_title 对齐）。 */
export const ModuleTitle = {
  Terminal: "命令终端",
  Files: "文件管理",
  Logs: "日志分析",
  Mirror: "投屏显示",
  Settings: "设置",
} as const;

/** 首屏兜底身份（version 等 system.info 回填）。 */
export const APP_IDENTITY: AppIdentity = {
  name: "",
  display_name: "",
  identifier: "",
  version: "",
  description: "",
  copyright: "",
};

export const EMPTY_PATH_CATALOG: AppPathCatalog = {
  local_root: "",
  install_dir: "",
  executable: "",
  config_dir: "",
  settings_file: "",
  logs_dir: "",
  data_root: "",
  cache_dir: "",
  webview_dir: "",
  update_cache_dir: "",
  adb_tools_dir: "",
  library_file: "",
  exports_dir: "",
  drag_out_dir: "",
  clipboard_dir: "",
};
