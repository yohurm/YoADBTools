/**
 * 投屏主视图：只量 `.yohu-mirror__avail`；会话旗标与 invoke 在 store。
 */

import { For, Show, createEffect, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { boundSerial, connectionOrUsb, DIALOG_FAILED, deviceNightWord, errorText, mirrorIsLive, mirrorIsStarting, type ClipKind, mirrorProtocolOf, ModuleTitle, saveFailedText, type DeviceSession, type MirrorDeviceKey, type MirrorInputEvent, type MirrorProtocol } from "@yohu/api";
import { screenshotOutcomeIsFailed, screenshotOutcomeIsSaved } from "./screenshot";
import {
  dismissKey,
  YoBadge,
  YoButton,
  documentIsVisible,
  hostPixelRatio,
  YoChrome,
  YoFormRow,
  YoIconButton,
  YoPage,
  YoPanel,
  YoScroller,
  YoSelect,
  YoToaster,
  createToaster,
  getTheme,
  themeIsDark,
  matchesChord,
  onResolvedThemeChange,
  openContextMenu,
  type IconName,
} from "@yohu/ui";

import { clientPointerPx, clientZoneRect, type ViewportOffset } from "./layout";
import {
  FPS_OPTIONS,
  PROTOCOL_OPTIONS,
  RATE_OPTIONS,
  SIZE_OPTIONS,
  fpsLabel,
  rateLabel,
  sizeLabel,
  withCurrentOption,
  type QualityOption,
} from "./quality";
import { mirrorControlReady, mirrorHoleCopy, mirrorPictureReady, mirrorPlaybackReady, mirrorSetupEnabled } from "./control-ready";
import { mirrorStore, type MirrorPhase } from "./store";
import { buttonOf, mirrorPointerCaptures, mirrorPointerReleases, pointerEvent } from "./input/attach";
import { bindingApplies, MIRROR_BINDINGS, mirrorShortcutMatches } from "./input/bindings";
import { classifyText } from "./input/classify";
import { mirrorFocusMode, stageHasFocus } from "./input/focus";
import { InputPump } from "./input/pump";
import { TextBuffer, TEXT_FLUSH_IDLE_MS } from "./input/text";
import { wheelUnits } from "./input/wheel";
import { mirrorStageMenu, type MirrorStageMenuCtx } from "./menu";
import "./mirror.css";

type DeviceOp = { icon: IconName; title: string; key: MirrorDeviceKey };

const DEVICE_NIGHT_CONTROL = "设备深浅色";

/** 设备深浅色已经从状态里读到。标题、禁用和切换都问这一把。 */
function nightKnown(night: boolean | null): night is boolean {
  return night !== null;
}

function nightToggleTarget(
  serial: string | null,
  night: boolean | null,
): { serial: string; night: boolean } | null {
  if (serial === null || !nightKnown(night)) return null;
  return { serial, night };
}

function nightIsOn(night: boolean | null): boolean {
  return nightKnown(night) && night;
}

function deviceNightControlTitle(night: boolean | null): string {
  return nightKnown(night) ? `设备${deviceNightWord(night)}` : DEVICE_NIGHT_CONTROL;
}

const NAV_OPS: DeviceOp[] = [
  { icon: "nav-back", title: "返回", key: "back" },
  { icon: "nav-home", title: "Home", key: "home" },
  { icon: "nav-recent", title: "多任务", key: "app_switch" },
  { icon: "volume-down", title: "音量-", key: "volume_down" },
  { icon: "volume-up", title: "音量+", key: "volume_up" },
  { icon: "nav-power", title: "电源", key: "power" },
];

const BRIGHTNESS_OPS: DeviceOp[] = [
  { icon: "brightness-down", title: "亮度-", key: "brightness_down" },
  { icon: "brightness-up", title: "亮度+", key: "brightness_up" },
];

function viewportAxis(value: number | undefined): number {
  return value ?? 0;
}

function qualityNumber(v: string): number {
  return Number.parseInt(v, 10);
}

function selectValue(n: number): string {
  return String(n);
}

function caughtText(e: unknown): string {
  return errorText(e);
}

/** 页头两颗文字钮都是小号。操作栏中号和图标间隔不并。 */
function headerButtonSize(): "sm" {
  return "sm";
}

/** 操作栏图标钮都是中号。质量栏 padding 不并。 */
function opsIconSize(): "md" {
  return "md";
}

function QualityRow(props: { title: string; children: JSX.Element }): JSX.Element {
  return (
    <YoFormRow title={props.title} layout="stacked">
      {props.children}
    </YoFormRow>
  );
}

export function MirrorView(props: DeviceSession) {
  const toaster = createToaster();
  onCleanup(() => toaster.destroy());
  let avail: HTMLDivElement | undefined;
  let zoneObserver: ResizeObserver | undefined;
  let stopTheme: (() => void) | undefined;
  let layoutRaf = 0;

  function applySessionSettings(): void {
    mirrorStore.applySettings(props.settings);
  }

  function chosenSerials(): string[] {
    return props.selectedSerials;
  }

  function selectedSerial(): string | null {
    return boundSerial(chosenSerials());
  }

  function sessionPhase(): MirrorPhase {
    return mirrorStore.state.phase;
  }

  function nightNow(): boolean | null {
    return mirrorStore.state.night;
  }

  function fullscreenOn(): boolean {
    return mirrorStore.state.fullscreen;
  }

  function pausedOn(): boolean {
    return mirrorStore.state.paused;
  }

  function readOnlyOn(): boolean {
    return mirrorStore.state.readOnly;
  }

  function sizeNow(): number {
    return mirrorStore.state.maxSize;
  }

  function rateNow(): number {
    return mirrorStore.state.videoBitRate;
  }

  function fpsNow(): number {
    return mirrorStore.state.maxFps;
  }

  function showFailure(text: string): void {
    toaster.show(text, "error");
  }

  function readClientFrame(): { dpr: number; offset: ViewportOffset } {
    const vv = window.visualViewport;
    return {
      dpr: hostPixelRatio(),
      offset: { left: viewportAxis(vv?.offsetLeft), top: viewportAxis(vv?.offsetTop) },
    };
  }

  const pushLayout = (): void => {
    if (layoutRaf !== 0) return;
    layoutRaf = window.requestAnimationFrame(() => {
      layoutRaf = 0;
      if (!avail) return;
      const zone = avail.getBoundingClientRect();
      const frame = readClientFrame();
      const rect = clientZoneRect(zone, frame.dpr, frame.offset);
      mirrorStore.reportAvail({
        ...rect,
        visible: documentIsVisible(),
        dpr: frame.dpr,
        dark: themeIsDark(getTheme()),
      });
    });
  };

  let stopScroll: (() => void) | undefined;
  let stopVisibility: (() => void) | undefined;
  let stopBlur: (() => void) | undefined;

  function listen<K extends keyof WindowEventMap>(
    target: Window,
    type: K,
    handler: (event: WindowEventMap[K]) => void,
    capture?: boolean,
  ): () => void;
  function listen<K extends keyof DocumentEventMap>(
    target: Document,
    type: K,
    handler: (event: DocumentEventMap[K]) => void,
    capture?: boolean,
  ): () => void;
  function listen(
    target: Window | Document,
    type: string,
    handler: (event: Event) => void,
    capture?: boolean,
  ): () => void {
    target.addEventListener(type, handler, capture);
    return () => target.removeEventListener(type, handler, capture);
  }

  // 输入状态机（UI 侧）：队列 + 焦点 + IME 缓冲。语义事件由壳翻译成控制字节。
  const pump = new InputPump(submitBatch);
  const textBuf = new TextBuffer();
  const [capturing, setCapturing] = createSignal(false);
  let inputRaf = 0;
  let idleTimer = 0;

  /** 键盘归属的 stage 半：唯一真源是 document.activeElement（在舞台 / 其 IME sink 内）。 */
  function stageFocusedNow(): boolean {
    return stageHasFocus(document.activeElement, avail ?? null);
  }

  /** 「投屏快捷键」设置（`mirror_shortcuts`）：舞台焦点态把整组编辑快捷键转发给设备。 */
  function shortcutsEnabled(): boolean {
    return props.settings.mirror_shortcuts;
  }

  function reportInputFailure(e: unknown): void {
    showFailure(caughtText(e));
  }

  function submitBatch(events: MirrorInputEvent[]): void {
    if (events.length > 0) void mirrorStore.sendInput(events).catch(reportInputFailure);
  }

  /** rAF 一帧一包。 */
  function scheduleFlush(): void {
    if (inputRaf !== 0) return;
    inputRaf = window.requestAnimationFrame(() => {
      inputRaf = 0;
      submitBatch(pump.takeBatch());
      if (pump.size > 0) scheduleFlush();
    });
  }

  function enqueue(events: MirrorInputEvent[]): void {
    if (events.length === 0) return;
    pump.pushAll(events);
    scheduleFlush();
  }

  function toPhysical(event: PointerEvent | WheelEvent): { x: number; y: number } {
    const frame = readClientFrame();
    return clientPointerPx(event.clientX, event.clientY, frame.dpr, frame.offset);
  }

  function onStagePointerDown(event: PointerEvent): void {
    if (controlLocked()) return;
    const target = event.currentTarget;
    if (!(target instanceof HTMLElement)) return;
    const button = buttonOf(event.button);
    if (!button) return;
    // 舞台收键盘：拖出舞台仍收 move/up，且不因聚焦而滚动页面。
    target.focus({ preventScroll: true });
    if (mirrorPointerCaptures("down")) target.setPointerCapture(event.pointerId);
    const pt = toPhysical(event);
    enqueue([pointerEvent("down", button, pt.x, pt.y, event.shiftKey)]);
  }

  function onStagePointerMove(event: PointerEvent): void {
    if (controlLocked()) return;
    const button = buttonOf(event.button);
    const pt = toPhysical(event);
    enqueue([pointerEvent("move", button ?? "primary", pt.x, pt.y, event.shiftKey)]);
  }

  function onStagePointerUp(event: PointerEvent): void {
    const target = event.currentTarget;
    if (target instanceof HTMLElement && mirrorPointerReleases("up") && target.hasPointerCapture(event.pointerId)) {
      target.releasePointerCapture(event.pointerId);
    }
    if (controlLocked()) return;
    const button = buttonOf(event.button);
    if (!button) return;
    const pt = toPhysical(event);
    enqueue([pointerEvent("up", button, pt.x, pt.y, event.shiftKey)]);
  }

  function cancelPointers(): void {
    const pt = { x: 0, y: 0 };
    enqueue([pointerEvent("cancel", "primary", pt.x, pt.y, false)]);
  }

  function onStageWheel(event: WheelEvent): void {
    if (controlLocked()) return;
    event.preventDefault();
    const { h, v } = wheelUnits(event);
    const pt = toPhysical(event);
    enqueue([{ kind: "wheel", x: pt.x, y: pt.y, h, v }]);
  }

  function onStageContextMenu(event: MouseEvent): void {
    // 控制开：右键已注入设备，抑制原生菜单；控制关：开本页菜单。
    event.preventDefault();
    if (canControl()) return;
    openStageMenu(event.clientX, event.clientY);
  }

  let menuRequest = 0;
  async function openStageMenu(x: number, y: number): Promise<void> {
    const request = ++menuRequest;
    const { serial, generation } = mirrorStore.state;
    let kinds: ClipKind[] = [];
    if (canControl()) {
      try {
        kinds = await mirrorStore.pasteKinds();
      } catch (error) {
        if (request === menuRequest) reportInputFailure(error);
      }
    }
    if (request !== menuRequest || serial !== mirrorStore.state.serial || generation !== mirrorStore.state.generation) return;
    const ctx: MirrorStageMenuCtx = {
      kinds,
      control: canControl(),
      pictureReady: mirrorPictureReady(mirrorStore.state),
      playbackReady: !playbackLocked(),
      keyboardCapture: capturing(),
      back: () => void sendDeviceKey("back"),
      home: () => void sendDeviceKey("home"),
      appSwitch: () => void sendDeviceKey("app_switch"),
      copy: () => void sendDeviceCommand({ kind: "clipboard_copy" }),
      cut: () => void sendDeviceCommand({ kind: "clipboard_cut" }),
      paste: (intent) => void mirrorStore.pasteWithIntent(intent).catch(reportInputFailure),
      screenshot: () => void takeScreenshot(),
      fullscreen: () => mirrorStore.setFullscreen(!fullscreenOn()),
      toggleKeyboard: () => toggleKeyboardCapture(),
    };
    openContextMenu(mirrorStageMenu, { x, y, ctx });
  }

  function toggleKeyboardCapture(): void {
    if (controlLocked()) return;
    const on = !capturing();
    setCapturing(on);
    // 进入捕获聚焦可编辑 sink；退出清空。
    if (on) {
      sink?.focus();
    } else {
      sink?.blur();
      // 退回舞台焦点：DOM 焦点还回 avail（键盘归属从 activeElement 推出）。
      avail?.focus({ preventScroll: true });
      const pt = { x: 0, y: 0 };
      enqueue([pointerEvent("cancel", "primary", pt.x, pt.y, false)]);
    }
  }

  let sink: HTMLElement | undefined;

  function onStageKeyDown(event: KeyboardEvent): void {
    // Esc：先关捕获，无捕获则退全屏。
    if (dismissKey(event.key)) {
      if (capturing()) {
        event.preventDefault();
        toggleKeyboardCapture();
        return;
      }
      if (fullscreenOn()) {
        event.preventDefault();
        mirrorStore.setFullscreen(false);
      }
      return;
    }
    // 绑定表按焦点态生效（§7.1 三级表，唯一判据 bindingApplies）：
    // 舞台焦点只有 Ctrl+V 归设备；捕获开时整张表生效；其余一律不拦截
    // （Ctrl+T / Ctrl+W 等必须能穿过去，P3-i）。
    const mode = mirrorFocusMode(stageFocusedNow(), capturing());
    if (mode !== "none") {
      for (const b of MIRROR_BINDINGS) {
        if (b.action === "escape") continue;
        if (!bindingApplies(b, mode)) continue;
        if (!matchesChord(event, b.chord)) continue;
        event.preventDefault();
        event.stopPropagation();
        switch (b.action) {
          case "injectPaste":
          case "paste":
            void mirrorStore.pasteWithIntent("auto").catch(reportInputFailure);
            return;
          case "copy":
            void sendDeviceCommand({ kind: "clipboard_copy" });
            return;
          case "cut":
            void sendDeviceCommand({ kind: "clipboard_cut" });
            return;
        }
      }
    }
    // 「投屏快捷键」设置开：舞台焦点态把编辑类 chord 作为 Key{metaState} 转发给设备
    // （撤销/重做/全选/复制/剪切/按词移动/选区）。Ctrl+V 走上方的 paste 语义。
    if (mode === "stage" && shortcutsEnabled() && mirrorShortcutMatches(event)) {
      event.preventDefault();
      event.stopPropagation();
      const meta = { ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey };
      enqueue([
        { kind: "key", code: event.code, down: true, repeat: event.repeat, meta },
        { kind: "key", code: event.code, down: false, repeat: false, meta },
      ]);
      return;
    }
    // 捕获中：除 Esc 外全部进设备（含修饰键 metaState）。
    if (!capturing()) return;
    if (event.isComposing) {
      // 组合期不发 Key；文本由 composition 事件收集。
      return;
    }
    event.preventDefault();
    enqueue([
      {
        kind: "key",
        code: event.code,
        down: true,
        repeat: event.repeat,
        meta: { ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey },
      },
    ]);
  }

  function onStageKeyUp(event: KeyboardEvent): void {
    if (!capturing()) return;
    if (event.isComposing) return;
    event.preventDefault();
    enqueue([
      {
        kind: "key",
        code: event.code,
        down: false,
        repeat: false,
        meta: { ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey },
      },
    ]);
  }

  function onCompositionStart(): void {
    if (!capturing()) return;
    textBuf.begin();
    cancelIdleFlush();
  }

  function onCompositionUpdate(event: CompositionEvent): void {
    if (!capturing()) return;
    textBuf.update(event.data);
    // 组合期不产出，但仍续命空闲计时：若浏览器不发 compositionend，flush 也不该抢跑。
    cancelIdleFlush();
  }

  function onCompositionEnd(event: CompositionEvent): void {
    if (!capturing()) return;
    cancelIdleFlush();
    emitText(textBuf.end(event.data));
  }

  /** 普通键入（非组合）：进缓冲并立即产出。 */
  function onSinkInput(event: InputEvent): void {
    if (!capturing()) return;
    // 组合期的 input 由 composition* 事件覆盖，这里跳过。
    if (event.isComposing) return;
    const data = event.data;
    if (!data) return;
    emitText(textBuf.type(data));
    scheduleIdleFlush();
  }

  /** 空闲 flush 定时器：浏览器不发 compositionend 时兜底。 */
  function scheduleIdleFlush(): void {
    cancelIdleFlush();
    if (!textBuf.pending) return;
    idleTimer = window.setTimeout(() => {
      idleTimer = 0;
      emitText(textBuf.flush());
    }, TEXT_FLUSH_IDLE_MS);
  }

  function cancelIdleFlush(): void {
    if (idleTimer !== 0) window.clearTimeout(idleTimer);
    idleTimer = 0;
  }

  /** ASCII 走 Text；CJK/emoji 走剪贴板粘贴（无法观测服务端丢字，故按策略分流）。 */
  function emitText(chunks: string[]): void {
    for (const chunk of chunks) {
      const cls = classifyText(chunk);
      if (cls === "text") {
        enqueue([{ kind: "text", text: chunk }]);
      } else if (cls === "clipboard") {
        // 非 ASCII：把**这段字**送进设备剪贴板再粘贴。不能读本机剪贴板——
        // 用户刚敲的字不在里面，读出来的只会是上一次复制的内容。
        void mirrorStore.sendTextToDevice(chunk).catch(reportInputFailure);
      }
    }
  }

  function sendDeviceKey(key: MirrorDeviceKey): void {
    enqueue([{ kind: "device_key", key }]);
  }

  function sendDeviceCommand(command: Extract<MirrorInputEvent, { kind: "device_command" }>["command"]): void {
    enqueue([{ kind: "device_command", command }]);
  }

  async function takeScreenshot(): Promise<void> {
    await screenshot();
  }

  /** 切走 / 失焦：抬全部按下的键与按钮，并关捕获（§9 表：`blur` / `visibilitychange`）。 */
  function dropAllInput(): void {
    cancelIdleFlush();
    textBuf.begin();
    textBuf.end("");
    setCapturing(false);
    if (inputRaf !== 0) window.cancelAnimationFrame(inputRaf);
    inputRaf = 0;
    void mirrorStore.sendInput(pump.release()).catch(reportInputFailure);
  }

  function onVisibilityChange(): void {
    pushLayout();
    if (!documentIsVisible()) dropAllInput();
  }

  function onWindowBlur(): void {
    dropAllInput();
  }

  onMount(() => {
    applySessionSettings();
    pushLayout();
    if (avail) {
      zoneObserver = new ResizeObserver(pushLayout);
      zoneObserver.observe(avail);
    }
    stopTheme = onResolvedThemeChange(pushLayout);
    stopScroll = listen(window, "scroll", pushLayout, true);
    stopVisibility = listen(document, "visibilitychange", onVisibilityChange);
    stopBlur = listen(window, "blur", onWindowBlur);
    onCleanup(mirrorStore.bindClipboardToast((toast) =>
      toaster.show(toast.text, toast.tone === "danger" ? "error" : "info"),
    ));
  });
  onCleanup(() => {
    ++menuRequest;
    if (layoutRaf !== 0) window.cancelAnimationFrame(layoutRaf);
    layoutRaf = 0;
    dropAllInput();
    zoneObserver?.disconnect();
    stopTheme?.();
    stopScroll?.();
    stopVisibility?.();
    stopBlur?.();
    mirrorStore.leaveAvail();
  });

  function reportPointerLeave(): void {
    cancelPointers();
  }

  /** DOM 焦点真的离开舞台才关捕获；舞台内的 IME sink / 同页按钮不算（按钮自己的点击要生效）。 */
  function onStageFocusOut(event: FocusEvent): void {
    const next = event.relatedTarget;
    if (next instanceof Node) {
      if (avail?.contains(next)) return;
      if (next instanceof Element && avail?.closest(".yohu-mirror")?.contains(next)) return;
    }
    dropAllInput();
  }

  createEffect(() => {
    const serial = selectedSerial();
    void mirrorStore.bindSerial(serial);
    mirrorStore.bindConnection(connectionOrUsb(props.selectedDevices[0]?.connection));
  });

  createEffect(() => {
    const serial = selectedSerial();
    if (!serial) {
      mirrorStore.bindNight(null);
      return;
    }
    mirrorStore.bindNight(props.deviceStatuses[serial]?.night ?? null);
  });

  createEffect(() => {
    applySessionSettings();
  });

  const live = () => mirrorIsLive(sessionPhase());
  const canControl = () => mirrorControlReady(mirrorStore.state);
  const starting = () => mirrorIsStarting(sessionPhase());
  const qualityDisabled = () => starting();

  function controlLocked(): boolean {
    return !canControl();
  }

  function setupEnabled(): boolean {
    return mirrorSetupEnabled(chosenSerials(), sessionPhase());
  }

  function playbackLocked(): boolean {
    return !mirrorPlaybackReady(mirrorStore.state);
  }

  const [openh264Ready, setOpenh264Ready] = createSignal(false);
  const [openh264Busy, setOpenh264Busy] = createSignal(false);

  function stageHole(): { title: string; body: string } | null {
    return mirrorHoleCopy(mirrorStore.state);
  }

  function showOpenh264Download(): boolean {
    return mirrorStore.state.presentAction === "download_openh264" && !openh264Ready();
  }

  async function downloadOpenh264(): Promise<void> {
    if (openh264Busy()) return;
    setOpenh264Busy(true);
    try {
      const status = await mirrorStore.acquireOpenh264();
      setOpenh264Ready(status.ready);
      toaster.show("OpenH264 已下载到数据目录。若正在投屏，请先停止，再点「开始」。", "success");
    } catch (e) {
      showFailure(caughtText(e));
    } finally {
      setOpenh264Busy(false);
    }
  }

  function nightTarget(): { serial: string; night: boolean } | null {
    return nightToggleTarget(selectedSerial(), nightNow());
  }

  function nightOn(): boolean {
    return nightIsOn(nightNow());
  }

  function runOp(op: DeviceOp): void {
    sendDeviceKey(op.key);
  }

  function DeviceOpButton(props: { op: DeviceOp }): JSX.Element {
    return (
      <YoIconButton
        icon={props.op.icon}
        title={props.op.title}
        size={opsIconSize()}
        disabled={controlLocked()}
        onClick={() => void runOp(props.op)}
      />
    );
  }

  function QualitySelect(props: {
    options: QualityOption[];
    value: string;
    onChange: (value: string) => void;
  }): JSX.Element {
    return (
      <YoSelect
        block
        options={props.options}
        value={props.value}
        disabled={qualityDisabled()}
        onChange={props.onChange}
      />
    );
  }

  async function toggleDeviceNight(): Promise<void> {
    const target = nightTarget();
    if (!target) return;
    try {
      await mirrorStore.setDeviceNight(target.serial, !target.night);
    } catch (e) {
      showFailure(`切换${DEVICE_NIGHT_CONTROL}失败: ${caughtText(e)}`);
    }
  }

  async function screenshot(): Promise<void> {
    try {
      const outcome = await mirrorStore.saveScreenshot();
      if (screenshotOutcomeIsSaved(outcome)) toaster.show("截图已保存", "success");
      else if (screenshotOutcomeIsFailed(outcome)) showFailure(DIALOG_FAILED);
    } catch (e) {
      showFailure(saveFailedText(caughtText(e)));
    }
  }

  async function persistQuality(
    key: "mirror_protocol" | "mirror_max_size" | "mirror_video_bit_rate" | "mirror_max_fps",
    value: number | MirrorProtocol,
  ): Promise<void> {
    try {
      await mirrorStore.persistQuality(key, value);
    } catch (e) {
      showFailure(`质量写入失败: ${caughtText(e)}`);
    }
  }

  return (
    <YoPage class={`yohu-mirror${fullscreenOn() ? " yohu-mirror--full" : ""}`}>
      <YoChrome
        title={ModuleTitle.Mirror}
        leading={props.selectedLabel ? <YoBadge text={props.selectedLabel} tone="neutral" /> : undefined}
        actions={[
          {
            key: "capture",
            node: (
              <YoButton
                size={headerButtonSize()}
                buttonStyle="emphasized"
                disabled={!setupEnabled()}
                loading={starting()}
                onClick={() => {
                  if (live()) void mirrorStore.stop();
                  else void mirrorStore.start();
                }}
              >
                {live() ? "停止" : "开始"}
              </YoButton>
            ),
          },
          {
            key: "pause",
            node: (
              <YoIconButton
                icon={pausedOn() ? "play" : "pause"}
                title={pausedOn() ? "继续" : "暂停画面"}
                disabled={playbackLocked()}
                onClick={() => mirrorStore.setPaused(!pausedOn())}
              />
            ),
          },
          {
            key: "screenshot",
            node: (
              <YoIconButton
                icon="export"
                title="截图"
                disabled={!mirrorPictureReady(mirrorStore.state)}
                onClick={() => void screenshot()}
              />
            ),
          },
          {
            key: "fullscreen",
            node: (
              <YoIconButton
                icon={fullscreenOn() ? "window-restore" : "window-max"}
                title={fullscreenOn() ? "退出全屏" : "面板内全屏"}
                disabled={playbackLocked()}
                onClick={() => mirrorStore.setFullscreen(!fullscreenOn())}
              />
            ),
          },
          {
            key: "readonly",
            node: (
              <YoButton
                size={headerButtonSize()}
                buttonStyle={readOnlyOn() ? "emphasized" : "normal"}
                tone={readOnlyOn() ? "accent" : "neutral"}
                aria-pressed={readOnlyOn()}
                disabled={!setupEnabled()}
                onClick={() => void mirrorStore.setReadOnly(!readOnlyOn())}
              >
                仅显示
              </YoButton>
            ),
          },
          {
            key: "keyboard",
            node: (
              <YoButton
                size={headerButtonSize()}
                buttonStyle={capturing() ? "emphasized" : "normal"}
                tone={capturing() ? "accent" : "neutral"}
                aria-pressed={capturing()}
                disabled={controlLocked()}
                onClick={toggleKeyboardCapture}
              >
                键盘
              </YoButton>
            ),
          },
          {
            key: "more",
            node: (
              <YoIconButton
                icon="list"
                title="更多"
                onClick={(event) => {
                  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                  openStageMenu(rect.left, rect.bottom);
                }}
              />
            ),
          },
        ]}
      />

      <div class="yohu-mirror__body">
        <div class="yohu-mirror__stage" aria-label="投屏画面">
          <div
            ref={(el) => {
              avail = el;
            }}
            class="yohu-mirror__avail"
            tabindex="0"
            draggable={false}
            onPointerDown={onStagePointerDown}
            onPointerMove={onStagePointerMove}
            onPointerUp={onStagePointerUp}
            onPointerCancel={reportPointerLeave}
            onLostPointerCapture={reportPointerLeave}
            onPointerLeave={reportPointerLeave}
            onWheel={onStageWheel}
            onContextMenu={onStageContextMenu}
            onKeyDown={onStageKeyDown}
            onKeyUp={onStageKeyUp}
            onFocusOut={onStageFocusOut}
          >
            {/* 可编辑 sink：捕获开启时承接 IME composition 事件（非可编辑元素的 composition 行为不可依赖）。 */}
            <div
              ref={(el) => {
                sink = el;
              }}
              class="yohu-mirror__ime-sink"
              contentEditable={capturing()}
              aria-hidden="true"
              onCompositionStart={onCompositionStart}
              onCompositionUpdate={onCompositionUpdate}
              onCompositionEnd={onCompositionEnd}
              onInput={onSinkInput}
            />
            <div class="yohu-mirror__hole" aria-hidden={stageHole() ? undefined : "true"}>
              <Show when={stageHole()}>
                {(copy) => (
                  <div class="yohu-mirror__hole-copy">
                    <p class="yohu-mirror__hole-title">{copy().title}</p>
                    <p class="yohu-mirror__hole-body">{copy().body}</p>
                    <Show when={showOpenh264Download()}>
                      <span onPointerDown={(event) => event.stopPropagation()}>
                        <YoButton
                          size={headerButtonSize()}
                          buttonStyle="normal"
                          tone="neutral"
                          loading={openh264Busy()}
                          disabled={openh264Busy()}
                          onClick={() => void downloadOpenh264()}
                        >
                          下载 OpenH264
                        </YoButton>
                      </span>
                    </Show>
                  </div>
                )}
              </Show>
            </div>
          </div>
        </div>

        <YoPanel
          class="yohu-mirror__ops"
          variant="pane"
          padding="none"
          paddingBlock="xs"
          align="center"
          gap="2xs"
          aria-label="设备操作"
        >
          <YoScroller>
            <div class="yohu-mirror__ops-stack">
              <For each={NAV_OPS}>
                {(op) => <DeviceOpButton op={op} />}
              </For>
              <YoIconButton
                icon={nightOn() ? "display-off" : "display-on"}
                title={deviceNightControlTitle(nightNow())}
                size={opsIconSize()}
                pressed={nightOn()}
                disabled={nightTarget() === null}
                onClick={() => void toggleDeviceNight()}
              />
              <For each={BRIGHTNESS_OPS}>
                {(op) => <DeviceOpButton op={op} />}
              </For>
            </div>
          </YoScroller>
        </YoPanel>

        <YoPanel
          class="yohu-mirror__func"
          variant="pane"
          title="质量"
          actions={<YoBadge text="下次开始生效" tone="neutral" />}
          padding="md"
          gap="sm"
          overflow="hidden"
          aria-label="投屏功能栏"
        >
          <YoScroller>
            <QualityRow title="投屏协议">
              <QualitySelect
                options={PROTOCOL_OPTIONS}
                value={mirrorStore.state.protocol}
                onChange={(v) => {
                  const protocol = mirrorProtocolOf(v);
                  if (!protocol) return;
                  void persistQuality("mirror_protocol", protocol);
                }}
              />
            </QualityRow>
            <QualityRow title="长边">
              <QualitySelect
                options={withCurrentOption(SIZE_OPTIONS, sizeNow(), sizeLabel)}
                value={selectValue(sizeNow())}
                onChange={(v) => void persistQuality("mirror_max_size", qualityNumber(v))}
              />
            </QualityRow>
            <QualityRow title="码率">
              <QualitySelect
                options={withCurrentOption(RATE_OPTIONS, rateNow(), rateLabel)}
                value={selectValue(rateNow())}
                onChange={(v) => void persistQuality("mirror_video_bit_rate", qualityNumber(v))}
              />
            </QualityRow>
            <QualityRow title="帧率">
              <QualitySelect
                options={withCurrentOption(FPS_OPTIONS, fpsNow(), fpsLabel)}
                value={selectValue(fpsNow())}
                onChange={(v) => void persistQuality("mirror_max_fps", qualityNumber(v))}
              />
            </QualityRow>
          </YoScroller>
        </YoPanel>
      </div>
      <YoToaster toaster={toaster} />
    </YoPage>
  );
}
