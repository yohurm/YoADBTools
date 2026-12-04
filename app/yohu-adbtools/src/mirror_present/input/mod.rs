//! 投屏输入状态机：语义事件 → 线路消息。
//!
//! 分工（ADR-v6-052）：
//! - [`pointer`]：按钮集合、按下点、`Touch` 生成
//! - [`wheel`]：格累积、阈值、饱和
//! - [`key`]：`Key` / `Text` 分流（ASCII 判定已在 UI，此处不重复）
//! - [`mapping`]：按钮 → 语义（back / forward / home / app_switch / expand）
//!
//! 几何只在 [`super::scale::map_client_to_video`]；本模块只消费 `Stage.dest()`。

pub(crate) mod key;
pub(crate) mod mapping;
pub(crate) mod pointer;
pub(crate) mod wheel;

use std::sync::Arc;

use yohu_mirror::MirrorService;
use yohu_protocol::{MirrorControlMessage, MirrorInputEvent, MirrorPointerPhase};

use super::scale::{map_client_to_video, Letterbox};
use super::stage::Stage;
use key::KeyRoute;
use mapping::{button_action, ButtonAction, FifthClick};
use pointer::{PointerGesture, TouchOut};
use wheel::WheelAccum;

/// 输入状态机。给 Host 的唯一入口。
pub(crate) struct InputMachine {
    pointer: PointerGesture,
    wheel: WheelAccum,
    keys: KeyRoute,
    /// 第 5 键双击判定（单击 → 通知面板，窗口内第二次 → 设置面板）。
    fifth: FifthClick,
    mirror: Arc<MirrorService>,
    /// 右键 / 中键策略（设置热更新；呈现线程只读这份快照）。
    mapping: mapping::InputMapping,
}

/// 本拍从 `Stage` 取到的几何与门控。
#[derive(Clone, Copy)]
pub(crate) struct Target {
    pub control: bool,
    pub dest: Letterbox,
    pub video: (u32, u32),
}

/// 一个指针事件的语义（避免 8 参数签名；`shift` 是「转发原始按钮」的修饰位）。
#[derive(Clone, Copy)]
struct PointerInput {
    phase: MirrorPointerPhase,
    button: yohu_protocol::MirrorPointerButton,
    x: i32,
    y: i32,
    shift: bool,
}

/// 单调毫秒时钟（第 5 键双击窗口用）。单点，便于将来注入。
fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

impl InputMachine {
    pub(crate) fn new(mirror: Arc<MirrorService>) -> Self {
        Self {
            pointer: PointerGesture::default(),
            wheel: WheelAccum::default(),
            keys: KeyRoute::default(),
            fifth: FifthClick::default(),
            mirror,
            mapping: mapping::InputMapping::default(),
        }
    }

    pub(crate) fn set_mapping(&mut self, mapping: mapping::InputMapping) {
        self.mapping = mapping;
    }

    /// 本拍从 `Stage` 取几何与门控。宿主只调这个，不自己拼。
    pub(crate) fn target_of(stage: &Stage) -> Target {
        let (video_w, video_h) = stage.video_size();
        Target {
            control: stage.control(),
            dest: stage.dest(),
            video: (video_w, video_h),
        }
    }

    /// 失控制 / 解绑 / 离开舞台：抬全部按下的按钮与键。
    pub(crate) fn lift_all(&mut self, serial: &str) {
        let touches = self.pointer.release_all();
        let keys = self.keys.release_all();
        self.wheel.reset();
        for out in touches {
            self.inject_touch(serial, out);
        }
        for message in keys {
            self.inject(serial, message);
        }
    }

    /// 布局刚写完：不可操作就抬起。返回是否真的抬了东西。
    pub(crate) fn lift_without_control(&mut self, stage: &Stage) -> bool {
        if stage.control() {
            return false;
        }
        let touched = self.pointer.is_pressing() || self.keys.any_down();
        self.lift_all(&stage.serial);
        touched
    }

    /// 一批语义事件（`mirror.input` 的落点）。世代在宿主侧已核对。
    pub(crate) fn apply_batch(
        &mut self,
        serial: &str,
        events: &[MirrorInputEvent],
        target: Target,
    ) {
        for event in events {
            self.apply(serial, event, target);
        }
    }

    fn apply(&mut self, serial: &str, event: &MirrorInputEvent, target: Target) {
        match event {
            MirrorInputEvent::Pointer {
                phase,
                button,
                x,
                y,
                shift,
            } => self.apply_pointer(
                serial,
                PointerInput {
                    phase: *phase,
                    button: *button,
                    x: *x,
                    y: *y,
                    shift: *shift,
                },
                target,
            ),
            MirrorInputEvent::Wheel { x, y, h, v } => {
                self.apply_wheel(serial, *x, *y, *h, *v, target)
            }
            MirrorInputEvent::Key {
                code,
                down,
                repeat,
                meta,
            } => {
                if !target.control {
                    return;
                }
                for message in self.keys.apply(code, *down, *repeat, *meta) {
                    self.inject(serial, message);
                }
            }
            MirrorInputEvent::Text { text } => {
                if !target.control {
                    return;
                }
                for chunk in key::split_text(text) {
                    self.inject(serial, MirrorControlMessage::Text { text: chunk });
                }
            }
            MirrorInputEvent::DeviceKey { key } => {
                if !target.control {
                    return;
                }
                let code = yohu_domain::mirror_key::device_keycode(*key);
                self.inject(
                    serial,
                    MirrorControlMessage::Key {
                        keycode: code,
                        down: true,
                        repeat: 0,
                        meta_state: 0,
                    },
                );
                self.inject(
                    serial,
                    MirrorControlMessage::Key {
                        keycode: code,
                        down: false,
                        repeat: 0,
                        meta_state: 0,
                    },
                );
            }
            MirrorInputEvent::DeviceCommand { command } => {
                if !target.control {
                    return;
                }
                self.inject(serial, mapping::device_command(*command));
            }
        }
    }

    fn apply_pointer(&mut self, serial: &str, input: PointerInput, target: Target) {
        let PointerInput {
            phase,
            button,
            x,
            y,
            shift,
        } = input;
        if !target.control {
            // 失控制：抬全部，不注入新点。
            self.lift_all(serial);
            return;
        }
        let mapped = map_client_to_video(x, y, target.dest, target.video.0, target.video.1);
        // `Shift` + 右键/中键：转发原始按钮（官方语义，优先于设置）。
        if shift
            && matches!(
                button,
                yohu_protocol::MirrorPointerButton::Secondary
                    | yohu_protocol::MirrorPointerButton::Middle
            )
        {
            let outs = self.pointer.feed(phase, button, mapped, target.video);
            for out in outs {
                self.inject_touch(serial, out);
            }
            return;
        }
        // 先按按钮策略分流：右键 / 中键可能变成设备命令而不是触摸。
        if let Some(action) = button_action(button, self.mapping) {
            self.apply_button_action(serial, action, button, phase, mapped, target);
            return;
        }
        let outs = self.pointer.feed(phase, button, mapped, target.video);
        for out in outs {
            self.inject_touch(serial, out);
        }
    }

    fn apply_button_action(
        &mut self,
        serial: &str,
        action: ButtonAction,
        button: yohu_protocol::MirrorPointerButton,
        phase: MirrorPointerPhase,
        mapped: Option<(u32, u32)>,
        target: Target,
    ) {
        match action {
            ButtonAction::BackOrScreenOn => {
                if phase == MirrorPointerPhase::Up {
                    self.inject(serial, MirrorControlMessage::BackOrScreenOn);
                }
            }
            ButtonAction::Home => {
                if phase == MirrorPointerPhase::Up {
                    self.inject_key_tap(serial, yohu_protocol::android_key::HOME);
                }
            }
            ButtonAction::AppSwitch => {
                if phase == MirrorPointerPhase::Up {
                    self.inject_key_tap(serial, yohu_protocol::android_key::APP_SWITCH);
                }
            }
            ButtonAction::ExpandNotification => {
                if phase == MirrorPointerPhase::Up {
                    // 第 5 键：窗口内第二次点击展开设置面板（上游 `clicks >= 2`）。
                    let double = self.fifth.click(now_ms());
                    let message = if double {
                        MirrorControlMessage::ExpandSettings
                    } else {
                        MirrorControlMessage::ExpandNotification
                    };
                    self.inject(serial, message);
                }
            }
            ButtonAction::ForwardAsTouch => {
                // `Shift+右键` 等：把原始按钮转发给设备，由 Android 决定。
                let outs = self.pointer.feed(phase, button, mapped, target.video);
                for out in outs {
                    self.inject_touch(serial, out);
                }
            }
            ButtonAction::Ignore => {}
        }
    }

    fn apply_wheel(&mut self, serial: &str, x: i32, y: i32, h: f32, v: f32, target: Target) {
        if !target.control {
            return;
        }
        let Some((x, y)) = map_client_to_video(x, y, target.dest, target.video.0, target.video.1)
        else {
            return;
        };
        let Some((h_units, v_units)) = self.wheel.accumulate(h, v) else {
            return;
        };
        self.inject(
            serial,
            MirrorControlMessage::Scroll {
                x,
                y,
                width: target.video.0 as u16,
                height: target.video.1 as u16,
                h: h_units,
                v: v_units,
                buttons: self.pointer.held_buttons(),
            },
        );
    }

    fn inject_key_tap(&mut self, serial: &str, keycode: u32) {
        for down in [true, false] {
            self.inject(
                serial,
                MirrorControlMessage::Key {
                    keycode,
                    down,
                    repeat: 0,
                    meta_state: 0,
                },
            );
        }
    }

    fn inject_touch(&mut self, serial: &str, out: TouchOut) {
        self.inject(
            serial,
            MirrorControlMessage::Touch {
                action: out.action,
                x: out.x,
                y: out.y,
                width: out.width,
                height: out.height,
                pressure: out.pressure,
                action_button: out.action_button,
                buttons: out.buttons,
            },
        );
    }

    fn inject(&self, serial: &str, message: MirrorControlMessage) {
        let serial = serial.to_string();
        let mirror = Arc::clone(&self.mirror);
        tauri::async_runtime::spawn(async move {
            let _ = mirror.inject(&serial, message).await;
        });
    }
}
