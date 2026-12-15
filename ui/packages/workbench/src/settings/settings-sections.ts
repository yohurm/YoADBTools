/**
 * 设置分区（单一源）：分区 id / 标题 / 分组 / 图标。
 *
 * 设置页不是一条长表单：左侧分区导航，右侧只画当前分区。分组沿用工作台侧栏
 * 「偏好 / 模块 / 系统」三段，与导航同形（ADR-v6-019 只收菜单，不收导航）。
 */

import type { IconName } from "@yohu/ui";

/** 设置分区 id。顺序即导航顺序。 */
export type SettingsSection =
  | "general"
  | "toolchain"
  | "terminal"
  | "files"
  | "logs"
  | "mirror"
  | "about";

/** 导航分组。`preferences` = 偏好；`modules` = 模块；`system` = 系统。 */
export type SettingsGroup = "preferences" | "modules" | "system";

export interface SettingsSectionDescriptor {
  id: SettingsSection;
  title: string;
  group: SettingsGroup;
  icon: IconName;
}

/** 分组标题（导航子标题单源）。 */
export const SETTINGS_GROUP_TITLES: Readonly<Record<SettingsGroup, string>> = {
  preferences: "偏好",
  modules: "模块",
  system: "系统",
};

export const SETTINGS_SECTIONS: readonly SettingsSectionDescriptor[] = [
  { id: "general", title: "通用", group: "preferences", icon: "settings" },
  { id: "toolchain", title: "工具链", group: "preferences", icon: "block" },
  { id: "terminal", title: "命令终端", group: "modules", icon: "terminal" },
  { id: "files", title: "文件管理", group: "modules", icon: "folder" },
  { id: "logs", title: "日志分析", group: "modules", icon: "log" },
  { id: "mirror", title: "投屏显示", group: "modules", icon: "mirror" },
  { id: "about", title: "关于", group: "system", icon: "info" },
] as const;

/** 打开设置页时落在哪一区。 */
export const SETTINGS_DEFAULT_SECTION: SettingsSection = "general";

/** 分区 id 合法化（UI 只在这里判一次）。 */
export function isSettingsSection(value: string): value is SettingsSection {
  return SETTINGS_SECTIONS.some((section) => section.id === value);
}

/** 某分组下的分区（导航按分组画）。 */
export function settingsSectionsOf(group: SettingsGroup): SettingsSectionDescriptor[] {
  return SETTINGS_SECTIONS.filter((section) => section.group === group);
}

/** 分组顺序（导航子标题顺序）。 */
export const SETTINGS_GROUP_ORDER: readonly SettingsGroup[] = ["preferences", "modules", "system"];
