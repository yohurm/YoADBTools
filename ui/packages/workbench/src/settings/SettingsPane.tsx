/**
 * 设置分区内容（一区一屏）。
 *
 * 设计要点（不把信息全堆在一页）：
 * - 每个分区只画自己那几条；页眉一行给出「标题 + 立即生效」，行内不再重复同一句。
 * - 分区内按用途再分小段（`YoSubheader`）：连接 / 鼠标 / 键盘与剪贴板、显示 / 采集 / 导出。
 * - 行内只保留**判断需要**的一句话说明；能靠标题说清的不写说明。
 */

import { For, Show, createEffect, createSignal, type JSX } from "solid-js";

import { APP_ICON_SRC } from "../app-identity";
import {
  LIBRARY_EXPAND_CATALOG,
  LOG_COLOR_SCHEME_CATALOG,
  LOG_DISPLAY_COLUMN_CATALOG,
  LOG_LINE_LAYOUT_CATALOG,
  errorText,
  isLibraryExpandMode,
  libraryExpandGroupsLabel,
  libraryExpandIsGroups,
  libraryExpandWithMode,
  mirrorOpenh264Acquire,
  mirrorOpenh264Status,
  type Density,
  type DialogPick,
  type LibraryExpand,
  type MirrorMiddleClick,
  type MirrorRightClick,
  type PasteConflict,
  type SettingKey,
  type TerminalTimeFormat,
  type Theme,
} from "@yohu/api";
import {
  Layout,
  YoButton,
  YoCheckbox,
  YoFormRow,
  YoPanel,
  YoSelect,
  YoSubheader,
  YoSwitch,
  YoTextField,
  type ToastTone,
} from "@yohu/ui";

import { EffectBadge, ImmediateBadge } from "./EffectBadge";
import { OPENH264_BINARY_LICENSE } from "./openh264-license";
import { settingsStore, updateStore } from "../stores";
import { LibraryExpandGroups } from "./LibraryExpandGroups";
import { PathChrome } from "./PathChrome";
import { effectivePath } from "./path-display";
import {
  adbPathCopy,
  appLogsCopy,
  askExportCopy,
  autoRefreshCopy,
  browseAction,
  bufferRowsCopy,
  clearLogCopy,
  dataRootCopy,
  dropFolderCopy,
  exportPathCopy,
  openAction,
  panelOverflow,
  prependAdbCopy,
  savedAck,
  savedNow,
} from "./settings-copy";
import type { SettingsSection } from "./settings-sections";

const THEME_OPTIONS: { value: Theme; label: string }[] = [
  { value: "system", label: "跟随系统" },
  { value: "light", label: "浅色" },
  { value: "dark", label: "深色" },
];

const DENSITY_OPTIONS: { value: Density; label: string }[] = [
  { value: "comfortable", label: "舒适" },
  { value: "compact", label: "紧凑" },
];

/** 右键策略。`back` = 灭屏则点亮，否则返回。 */
const RIGHT_CLICK_OPTIONS: { value: MirrorRightClick; label: string }[] = [
  { value: "back", label: "返回" },
  { value: "forward", label: "次级按钮" },
  { value: "none", label: "忽略" },
];

/** 中键策略。 */
const MIDDLE_CLICK_OPTIONS: { value: MirrorMiddleClick; label: string }[] = [
  { value: "home", label: "Home" },
  { value: "forward", label: "次级按钮" },
  { value: "none", label: "忽略" },
];

/** 粘贴落点同名时的策略。两种都不覆盖。 */
const PASTE_CONFLICT_OPTIONS: { value: PasteConflict; label: string }[] = [
  { value: "rename", label: "改名" },
  { value: "skip", label: "跳过" },
];

const CLOCK_FORMAT_LABEL: Record<TerminalTimeFormat, string> = {
  time_millis: "时分秒.毫秒",
  time: "时分秒",
  datetime_millis: "日期 + 时分秒.毫秒",
  datetime: "日期 + 时分秒",
};

function clockFormatOptions(
  order: TerminalTimeFormat[],
): { value: TerminalTimeFormat; label: string }[] {
  return order.map((value) => ({ value, label: CLOCK_FORMAT_LABEL[value] }));
}

function timeMillisValue(): TerminalTimeFormat {
  return "time_millis";
}

function timeValue(): TerminalTimeFormat {
  return "time";
}

function dateTimeMillisValue(): TerminalTimeFormat {
  return "datetime_millis";
}

function dateTimeValue(): TerminalTimeFormat {
  return "datetime";
}

const TERMINAL_TIME_FORMAT_OPTIONS = clockFormatOptions([
  timeMillisValue(),
  timeValue(),
  dateTimeMillisValue(),
  dateTimeValue(),
]);

const LOG_TIME_FORMAT_OPTIONS = clockFormatOptions([
  dateTimeMillisValue(),
  dateTimeValue(),
  timeMillisValue(),
  timeValue(),
]);

const LOG_COLOR_SCHEME_OPTIONS = LOG_COLOR_SCHEME_CATALOG.map(({ value, label }) => ({
  value,
  label,
}));

const LOG_LINE_LAYOUT_OPTIONS = LOG_LINE_LAYOUT_CATALOG.map(({ value, label }) => ({
  value,
  label,
}));

const LIBRARY_EXPAND_OPTIONS = LIBRARY_EXPAND_CATALOG.map(({ value, label }) => ({
  value,
  label,
}));

function libraryExpand(): LibraryExpand {
  return settingsStore.state.terminal_library_expand;
}

function logColumns() {
  return settingsStore.state.log_display_columns;
}

function updateChecking(): boolean {
  return updateStore.checking();
}

function channelRemote(): string {
  return updateStore.channel()?.remote ?? "";
}

function aboutIconSize(): number {
  return Layout.TitlebarCaption;
}

/** 分区页眉：标题 + 整区「立即生效」。行内不再重复这一句。 */
function SectionHeader(props: { title: string; immediate?: boolean }): JSX.Element {
  return (
    <div class="yohu-settings__section-head">
      <h2 class="yohu-settings__section-title">{props.title}</h2>
      <Show when={props.immediate}>
        <ImmediateBadge />
      </Show>
    </div>
  );
}

export interface SettingsPaneProps {
  section: SettingsSection;
  save: (key: SettingKey, value: unknown, okText: string) => void;
  savedBrowse: (run: () => Promise<DialogPick>, okText: string) => void;
  onCheckUpdate: () => void;
  showToast: (text: string, tone: ToastTone) => void;
}

export function SettingsPane(props: SettingsPaneProps): JSX.Element {
  const [openh264Ready, setOpenh264Ready] = createSignal(true);
  const [openh264Busy, setOpenh264Busy] = createSignal(false);
  let askedOpenh264 = false;

  createEffect(() => {
    if (!settingsStore.linuxHost() || askedOpenh264) return;
    askedOpenh264 = true;
    void mirrorOpenh264Status()
      .then((status) => setOpenh264Ready(status.ready))
      .catch(() => setOpenh264Ready(true));
  });

  async function downloadOpenh264(): Promise<void> {
    if (openh264Busy()) return;
    setOpenh264Busy(true);
    try {
      const status = await mirrorOpenh264Acquire();
      setOpenh264Ready(status.ready);
      props.showToast("OpenH264 已下载到数据目录。若正在投屏，请先停止，再点「开始」。", "success");
    } catch (e) {
      props.showToast(errorText(e), "error");
    } finally {
      setOpenh264Busy(false);
    }
  }

  function saveLibraryExpand(next: LibraryExpand): void {
    props.save("terminal_library_expand", next, savedNow());
  }

  function GeneralSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="通用" immediate />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title="主题">
            <YoSelect
              options={THEME_OPTIONS}
              value={settingsStore.state.theme}
              onChange={(v) => props.save("theme", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow title="密度">
            <YoSelect
              options={DENSITY_OPTIONS}
              value={settingsStore.state.density}
              onChange={(v) => props.save("density", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow
            title={autoRefreshCopy()}
            description="目录每 2 秒自动对账一次。关掉后只在点刷新时扫描。"
          >
            <YoSwitch
              ariaLabel={autoRefreshCopy()}
              checked={settingsStore.state.devices_auto_refresh}
              onChange={(v) => props.save("devices_auto_refresh", v, savedNow())}
            />
          </YoFormRow>
        </YoPanel>
      </>
    );
  }

  function ToolchainSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="工具链" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title={adbPathCopy()} note={<ImmediateBadge />}>
            <PathChrome
              label={adbPathCopy()}
              path={effectivePath(settingsStore.state.adb_path, settingsStore.resolved.adb_path)}
              actionLabel={browseAction()}
              onAction={() =>
                props.savedBrowse(() => settingsStore.browseAdbPath(), savedNow())
              }
            />
          </YoFormRow>
          <YoFormRow title={dataRootCopy()} note={<EffectBadge kind="restart" />}>
            <PathChrome
              label={dataRootCopy()}
              path={effectivePath(settingsStore.state.data_root, settingsStore.resolved.data_root)}
              actionLabel={browseAction()}
              onAction={() => props.savedBrowse(() => settingsStore.browseDataRoot(), savedAck())}
            />
          </YoFormRow>
        </YoPanel>
      </>
    );
  }

  function TerminalSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="命令终端" immediate />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title={prependAdbCopy()}>
            <YoSwitch
              ariaLabel={prependAdbCopy()}
              checked={settingsStore.state.terminal_prepend_adb}
              onChange={(v) => props.save("terminal_prepend_adb", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow
            title="结果显示时间格式"
            description="每条输入/输出块左上角的时间形状。"
          >
            <YoSelect
              options={TERMINAL_TIME_FORMAT_OPTIONS}
              value={settingsStore.state.terminal_time_format}
              onChange={(v) => props.save("terminal_time_format", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow
            title="命令库默认展开"
            subTitle={libraryExpandGroupsLabel()}
            subOpen={libraryExpandIsGroups(libraryExpand())}
            sub={<LibraryExpandGroups policy={libraryExpand()} onChange={saveLibraryExpand} />}
          >
            <YoSelect
              options={LIBRARY_EXPAND_OPTIONS}
              value={libraryExpand().mode}
              onChange={(value) => {
                if (!isLibraryExpandMode(value)) return;
                saveLibraryExpand(libraryExpandWithMode(libraryExpand(), value));
              }}
            />
          </YoFormRow>
        </YoPanel>
      </>
    );
  }

  function FilesSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="文件管理" immediate />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title={dropFolderCopy()}>
            <YoSwitch
              ariaLabel={dropFolderCopy()}
              checked={settingsStore.state.files_drop_into_folder}
              onChange={(v) => props.save("files_drop_into_folder", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow
            title="粘贴同名时"
            description="设备里已有同名条目。两种策略都不覆盖原文件。"
          >
            <YoSelect
              options={PASTE_CONFLICT_OPTIONS}
              value={settingsStore.state.files_paste_conflict}
              onChange={(v) => props.save("files_paste_conflict", v, savedNow())}
            />
          </YoFormRow>
        </YoPanel>
      </>
    );
  }

  function LogsSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="日志分析" />
        <YoSubheader title="显示" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title="清单时间显示">
            <YoSelect
              options={LOG_TIME_FORMAT_OPTIONS}
              value={settingsStore.state.log_time_format}
              onChange={(v) => props.save("log_time_format", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow title="内容配色">
            <YoSelect
              options={LOG_COLOR_SCHEME_OPTIONS}
              value={settingsStore.state.log_color_scheme}
              onChange={(v) => props.save("log_color_scheme", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow title="长文本">
            <YoSelect
              options={LOG_LINE_LAYOUT_OPTIONS}
              value={settingsStore.state.log_line_layout}
              onChange={(v) => props.save("log_line_layout", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow title="显示列">
            <div class="yohu-settings__checks">
              <For each={LOG_DISPLAY_COLUMN_CATALOG}>
                {(opt) => (
                  <YoCheckbox
                    label={opt.label}
                    checked={logColumns()[opt.key]}
                    onChange={(v) =>
                      props.save(
                        "log_display_columns",
                        { ...logColumns(), [opt.key]: v },
                        savedNow(),
                      )
                    }
                  />
                )}
              </For>
            </div>
          </YoFormRow>
        </YoPanel>

        <YoSubheader title="采集" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow
            title={bufferRowsCopy()}
            description="窗口立即按新上限裁剪；采集环下次启动时换容量。"
          >
            <YoTextField
              type="number"
              min={1}
              value={String(settingsStore.state.buffer_capacity)}
              ariaLabel={bufferRowsCopy()}
              onInput={(v) => props.save("buffer_capacity", v, savedAck())}
            />
          </YoFormRow>
          <YoFormRow
            title={clearLogCopy()}
            description="开始采集时先执行 adb logcat -c。"
            note={<EffectBadge kind="nextCapture" />}
          >
            <YoSwitch
              ariaLabel={clearLogCopy()}
              checked={settingsStore.state.clear_device_on_start}
              onChange={(v) => props.save("clear_device_on_start", v, savedAck())}
            />
          </YoFormRow>
        </YoPanel>

        <YoSubheader title="导出" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title={exportPathCopy()}>
            <PathChrome
              label={exportPathCopy()}
              path={effectivePath(
                settingsStore.state.export_default_path,
                settingsStore.resolved.export_default_path,
              )}
              actionLabel={browseAction()}
              onAction={() => props.savedBrowse(() => settingsStore.browseExportPath(), savedNow())}
            />
          </YoFormRow>
          <YoFormRow title={askExportCopy()}>
            <YoSwitch
              ariaLabel={askExportCopy()}
              checked={settingsStore.state.export_ask_every_time}
              onChange={(v) => props.save("export_ask_every_time", v, savedNow())}
            />
          </YoFormRow>
        </YoPanel>
      </>
    );
  }

  function MirrorSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="投屏显示" />
        <YoSubheader title="连接" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow
            title="强制 ADB forward"
            description="跳过 reverse 直连。协议与画质在投屏页调。"
            note={<EffectBadge kind="nextStart" />}
          >
            <YoSwitch
              ariaLabel="强制 ADB forward（跳过 reverse）"
              checked={settingsStore.state.mirror_force_forward}
              onChange={(v) => props.save("mirror_force_forward", v, savedAck())}
            />
          </YoFormRow>
          <YoFormRow title="OpenH264 软解" note={<ImmediateBadge />}>
            <Show when={settingsStore.linuxHost() && !openh264Ready()}>
              <YoButton
                size={settingsStore.smSize()}
                buttonStyle={settingsStore.normalStyle()}
                tone={settingsStore.neutralTone()}
                loading={openh264Busy()}
                disabled={openh264Busy()}
                onClick={() => void downloadOpenh264()}
              >
                下载
              </YoButton>
            </Show>
            <YoSwitch
              ariaLabel="OpenH264 Video Codec provided by Cisco Systems, Inc."
              checked={settingsStore.state.mirror_openh264}
              onChange={(v) => props.save("mirror_openh264", v, savedNow())}
            />
          </YoFormRow>
        </YoPanel>

        <YoSubheader title="鼠标" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow title="右键" description="Shift+右键恒转发次级按钮。">
            <YoSelect
              options={RIGHT_CLICK_OPTIONS}
              value={settingsStore.state.mirror_right_click}
              onChange={(v) => props.save("mirror_right_click", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow title="中键">
            <YoSelect
              options={MIDDLE_CLICK_OPTIONS}
              value={settingsStore.state.mirror_middle_click}
              onChange={(v) => props.save("mirror_middle_click", v, savedNow())}
            />
          </YoFormRow>
        </YoPanel>

        <YoSubheader title="键盘与剪贴板" />
        <YoPanel overflow={panelOverflow()}>
          <YoFormRow
            title="投屏快捷键"
            description="舞台焦点时转发 Ctrl+Z/Y/A/C/X 等编辑键。Ctrl+V 始终可用。"
          >
            <YoSwitch
              ariaLabel="投屏快捷键"
              checked={settingsStore.state.mirror_shortcuts}
              onChange={(v) => props.save("mirror_shortcuts", v, savedNow())}
            />
          </YoFormRow>
          <YoFormRow
            title="同步设备文本剪贴板"
            description="设备复制时写入本机；只在舞台激活时同步。"
          >
            <YoSwitch
              ariaLabel="同步设备文本剪贴板"
              checked={settingsStore.state.mirror_clipboard_sync}
              onChange={(v) => props.save("mirror_clipboard_sync", v, savedNow())}
            />
          </YoFormRow>
        </YoPanel>
      </>
    );
  }

  function AboutSection(): JSX.Element {
    return (
      <>
        <SectionHeader title="关于" />
        <YoPanel overflow={panelOverflow()}>
          <div class="yohu-settings__about">
            <img
              class="yohu-settings__about-icon"
              src={APP_ICON_SRC}
              alt=""
              width={aboutIconSize()}
              height={aboutIconSize()}
            />
            <div class="yohu-settings__about-copy">
              <div class="yohu-settings__about-name">{settingsStore.displayName()}</div>
              <div class="yohu-settings__about-desc">{settingsStore.identity.description}</div>
            </div>
          </div>
          <YoFormRow title="版本">
            {settingsStore.identity.version}
            <YoButton
              size={settingsStore.smSize()}
              buttonStyle={settingsStore.normalStyle()}
              tone={settingsStore.neutralTone()}
              loading={updateChecking()}
              disabled={updateChecking()}
              onClick={() => props.onCheckUpdate()}
            >
              检查更新
            </YoButton>
          </YoFormRow>
          <Show when={channelRemote()}>
            <YoFormRow title="发布仓库">{channelRemote()}</YoFormRow>
          </Show>
          <YoFormRow title="标识">{settingsStore.identity.identifier}</YoFormRow>
          <YoFormRow title="安装根">{settingsStore.paths.install_dir}</YoFormRow>
          <YoFormRow title="本次程序">{settingsStore.paths.executable}</YoFormRow>
          <YoFormRow title="版权">{settingsStore.identity.copyright}</YoFormRow>
          <YoFormRow title={appLogsCopy()}>
            <PathChrome
              label={appLogsCopy()}
              path={settingsStore.logsDirectory()}
              actionLabel={openAction()}
              disabled={!settingsStore.logsDirectory()}
              onAction={() => void settingsStore.openLogsDir()}
            />
          </YoFormRow>
        </YoPanel>

        <YoPanel title="OpenH264" overflow={panelOverflow()}>
          <pre class="yohu-settings__license">{OPENH264_BINARY_LICENSE}</pre>
        </YoPanel>
      </>
    );
  }

  return (
    <div class="yohu-settings__pane">
      <Show when={props.section === "general"}>
        <GeneralSection />
      </Show>
      <Show when={props.section === "toolchain"}>
        <ToolchainSection />
      </Show>
      <Show when={props.section === "terminal"}>
        <TerminalSection />
      </Show>
      <Show when={props.section === "files"}>
        <FilesSection />
      </Show>
      <Show when={props.section === "logs"}>
        <LogsSection />
      </Show>
      <Show when={props.section === "mirror"}>
        <MirrorSection />
      </Show>
      <Show when={props.section === "about"}>
        <AboutSection />
      </Show>
    </div>
  );
}
