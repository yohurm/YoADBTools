/**
 * 设置页文案（唯一源）。
 *
 * 整页只有这一份「立即生效 / 已保存 / 浏览」；分区与行都从这里取，
 * 禁止再在各分区里各写一遍句子。
 */

/** 立即生效。分区标题上的徽章与行内提示共用这一句。 */
export function immediateCopy(): string {
  return "立即生效";
}

/** 保存成功（立即生效）。 */
export function savedNow(): string {
  return "已保存（立即生效）";
}

/** 保存成功（不承诺立即生效的行）。 */
export function savedAck(): string {
  return "已保存";
}

/** 路径类动作钮文案。 */
export function browseAction(): string {
  return "浏览";
}

/** 打开目录的动作钮文案。 */
export function openAction(): string {
  return "打开";
}

/** 面板内容溢出：设置卡一律可见（行内下拉/子项不裁切）。 */
export function panelOverflow() {
  return "visible" as const;
}

// 行标题同时是无障碍名（同一句只写一次；不要标题一处、ariaLabel 另写一处）。

export function adbPathCopy(): string {
  return "ADB 路径";
}

export function dataRootCopy(): string {
  return "数据目录";
}

export function autoRefreshCopy(): string {
  return "设备自动刷新";
}

export function prependAdbCopy(): string {
  return "输入命令默认加上 adb";
}

export function dropFolderCopy(): string {
  return "拖入时指向文件夹";
}

export function bufferRowsCopy(): string {
  return "缓冲最大行数";
}

export function clearLogCopy(): string {
  return "开始采集前清空设备缓冲（logcat -c）";
}

export function exportPathCopy(): string {
  return "默认导出路径";
}

export function askExportCopy(): string {
  return "每次导出询问保存位置";
}

export function appLogsCopy(): string {
  return "应用日志";
}
