/**
 * 设置页左侧分区导航。
 *
 * 与工作台侧栏同形：`YoSubheader` 分组 + `YoListItem` 行走。键盘走 roving tabindex，
 * `aria-current=page` 标当前分区。窄窗（< BreakpointSide）由 CSS 折成横向条。
 */

import { For, type JSX } from "solid-js";

import {
  Icon,
  Layout,
  YoListItem,
  YoSubheader,
  listActivateKey,
} from "@yohu/ui";

import {
  SETTINGS_GROUP_ORDER,
  SETTINGS_GROUP_TITLES,
  settingsSectionsOf,
  type SettingsSection,
  type SettingsSectionDescriptor,
} from "./settings-sections";

export function SettingsNav(props: {
  active: SettingsSection;
  onSelect: (id: SettingsSection) => void;
}): JSX.Element {
  function isActive(section: SettingsSectionDescriptor): boolean {
    return section.id === props.active;
  }

  function open(section: SettingsSectionDescriptor): void {
    props.onSelect(section.id);
  }

  function onKeyDown(section: SettingsSectionDescriptor, event: KeyboardEvent): void {
    if (!listActivateKey(event.key)) return;
    event.preventDefault();
    open(section);
  }

  return (
    <nav class="yohu-settings__nav" aria-label="设置分区">
      <For each={SETTINGS_GROUP_ORDER}>
        {(group) => (
          <div class="yohu-settings__nav-group">
            <YoSubheader title={SETTINGS_GROUP_TITLES[group]} />
            <ul class="yohu-settings__nav-list">
              <For each={settingsSectionsOf(group)}>
                {(section) => (
                  <li>
                    <YoListItem
                      role="button"
                      size="nav"
                      ring="inset"
                      current={isActive(section)}
                      selected={isActive(section)}
                      tabIndex={isActive(section) ? 0 : -1}
                      label={section.title}
                      title={section.title}
                      leading={<Icon name={section.icon} size={Layout.IconSm} />}
                      onClick={() => open(section)}
                      onKeyDown={(event) => onKeyDown(section, event)}
                    />
                  </li>
                )}
              </For>
            </ul>
          </div>
        )}
      </For>
    </nav>
  );
}
