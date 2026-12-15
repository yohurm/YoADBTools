/**
 * 设置页主体：左侧分区导航 + 右侧当前分区的表单。
 *
 * 与旧版的一整页长表单相比：一次只画一个分区，页眉只挂一颗「立即生效」，
 * 行内不重复同一句；分区内按用途分小段（见 `SettingsPane`）。
 */

import { createSignal, type JSX } from "solid-js";

import type { DialogPick, SettingKey } from "@yohu/api";
import { YoScroller, type ToastTone } from "@yohu/ui";

import { SettingsNav } from "./SettingsNav";
import { SettingsPane } from "./SettingsPane";
import { SETTINGS_DEFAULT_SECTION, type SettingsSection } from "./settings-sections";

export interface SettingsFormProps {
  save: (key: SettingKey, value: unknown, okText: string) => void;
  savedBrowse: (run: () => Promise<DialogPick>, okText: string) => void;
  onCheckUpdate: () => void;
  showToast: (text: string, tone: ToastTone) => void;
}

export function SettingsForm(props: SettingsFormProps): JSX.Element {
  const [section, setSection] = createSignal<SettingsSection>(SETTINGS_DEFAULT_SECTION);
  return (
    <div class="yohu-settings__body">
      <SettingsNav active={section()} onSelect={setSection} />
      <YoScroller class="yohu-settings__scroll">
        <SettingsPane
          section={section()}
          save={props.save}
          savedBrowse={props.savedBrowse}
          onCheckUpdate={props.onCheckUpdate}
          showToast={props.showToast}
        />
      </YoScroller>
    </div>
  );
}
