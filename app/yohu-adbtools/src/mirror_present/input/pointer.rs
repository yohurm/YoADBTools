//! 指针状态机：按钮集合、按下点、`Touch` 生成。
//!
//! 规则（ADR-v6-052 §5）：
//! - 左键按住期间忽略其它按钮（`PRIMARY_HOLDS_ALL`）。
//! - 未按下不发 `Move`（官方 `--no-mouse-hover` 语义）。
//! - 失控制 / 离开 / 失焦一律抬全部。
//! - 按钮位值只在这里算（`button_bits`）。

use yohu_protocol::scrcpy::{
    BUTTON_BACK, BUTTON_FORWARD, BUTTON_PRIMARY, BUTTON_SECONDARY, BUTTON_TERTIARY,
    TOUCH_PRESSURE_MAX,
};
use yohu_protocol::{MirrorPointerButton, MirrorPointerPhase};

/// 左键按住时忽略其它按钮。
pub(crate) const PRIMARY_HOLDS_ALL: bool = true;

pub(crate) const TOUCH_DOWN: u8 = 0;
pub(crate) const TOUCH_UP: u8 = 1;
pub(crate) const TOUCH_MOVE: u8 = 2;

/// 语义按钮 → Android `MotionEvent` 按钮位。
pub(crate) fn button_bits(button: MirrorPointerButton) -> i32 {
    match button {
        MirrorPointerButton::Primary => BUTTON_PRIMARY,
        MirrorPointerButton::Secondary => BUTTON_SECONDARY,
        MirrorPointerButton::Middle => BUTTON_TERTIARY,
        MirrorPointerButton::Fourth => BUTTON_BACK,
        MirrorPointerButton::Fifth => BUTTON_FORWARD,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TouchOut {
    pub action: u8,
    pub x: u32,
    pub y: u32,
    pub width: u16,
    pub height: u16,
    /// 4.1 u16 定点：down/move = 0xFFFF，up = 0。
    pub pressure: u16,
    /// 触发本次事件的按钮位；抬起为 0。
    pub action_button: i32,
    /// 当前按住的按钮位；抬起为 0。
    pub buttons: i32,
}

#[derive(Debug, Default)]
pub(crate) struct PointerGesture {
    /// 当前按住的按钮位集合。
    held: i32,
    /// 最后一次已知的视频坐标与尺寸。
    last: Option<(u32, u32, u16, u16)>,
}

impl PointerGesture {
    pub(crate) fn is_pressing(&self) -> bool {
        self.held != 0
    }

    pub(crate) fn held_buttons(&self) -> i32 {
        self.held
    }

    /// 喂一个指针阶段。返回需要注入的 `Touch` 序列（可能 0 或 1 条）。
    pub(crate) fn feed(
        &mut self,
        phase: MirrorPointerPhase,
        button: MirrorPointerButton,
        mapped: Option<(u32, u32)>,
        video: (u32, u32),
    ) -> Vec<TouchOut> {
        let size = (video.0 as u16, video.1 as u16);
        match phase {
            MirrorPointerPhase::Down => {
                let Some((x, y)) = mapped else {
                    return Vec::new();
                };
                let bits = button_bits(button);
                // 左键按住期间忽略其它按钮（避免 toolType 抖动）。
                if PRIMARY_HOLDS_ALL && self.held != 0 && self.held & BUTTON_PRIMARY != 0 {
                    return Vec::new();
                }
                self.held |= bits;
                self.last = Some((x, y, size.0, size.1));
                vec![TouchOut {
                    action: TOUCH_DOWN,
                    x,
                    y,
                    width: size.0,
                    height: size.1,
                    pressure: TOUCH_PRESSURE_MAX,
                    action_button: bits,
                    buttons: self.held,
                }]
            }
            MirrorPointerPhase::Move => {
                if self.held == 0 {
                    // 未按下不发 move。
                    return Vec::new();
                }
                match mapped {
                    Some((x, y)) => {
                        self.last = Some((x, y, size.0, size.1));
                        vec![TouchOut {
                            action: TOUCH_MOVE,
                            x,
                            y,
                            width: size.0,
                            height: size.1,
                            pressure: TOUCH_PRESSURE_MAX,
                            action_button: 0,
                            buttons: self.held,
                        }]
                    }
                    // 移出占用面：抬起，不留按下。
                    None => self.release_all(),
                }
            }
            MirrorPointerPhase::Up => {
                let bits = button_bits(button);
                if self.held & bits == 0 {
                    // 未按下的按钮不发 Up。
                    return Vec::new();
                }
                let at = match mapped {
                    Some((x, y)) => (x, y, size.0, size.1),
                    None => match self.last {
                        Some(last) => last,
                        None => return Vec::new(),
                    },
                };
                self.held &= !bits;
                vec![TouchOut {
                    action: TOUCH_UP,
                    x: at.0,
                    y: at.1,
                    width: at.2,
                    height: at.3,
                    pressure: 0,
                    action_button: 0,
                    buttons: self.held,
                }]
            }
            MirrorPointerPhase::Cancel => self.release_all(),
        }
    }

    /// 抬全部：对每个按住的按钮补一条 `Up`，位置用最后已知点。
    pub(crate) fn release_all(&mut self) -> Vec<TouchOut> {
        let Some((x, y, width, height)) = self.last else {
            self.held = 0;
            return Vec::new();
        };
        if self.held == 0 {
            return Vec::new();
        }
        self.held = 0;
        vec![TouchOut {
            action: TOUCH_UP,
            x,
            y,
            width,
            height,
            pressure: 0,
            action_button: 0,
            buttons: 0,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box100x200() -> (u32, u32) {
        (100, 200)
    }

    #[test]
    fn down_move_up() {
        let mut g = PointerGesture::default();
        let down = g.feed(
            MirrorPointerPhase::Down,
            MirrorPointerButton::Primary,
            Some((10, 20)),
            box100x200(),
        );
        assert_eq!(down.len(), 1);
        assert_eq!(down[0].action, TOUCH_DOWN);
        assert_eq!(down[0].pressure, TOUCH_PRESSURE_MAX);
        assert_eq!(down[0].action_button, BUTTON_PRIMARY);
        assert_eq!(down[0].buttons, BUTTON_PRIMARY);

        let mv = g.feed(
            MirrorPointerPhase::Move,
            MirrorPointerButton::Primary,
            Some((11, 21)),
            box100x200(),
        );
        assert_eq!(mv[0].action, TOUCH_MOVE);
        assert_eq!(mv[0].action_button, 0);
        assert_eq!(mv[0].buttons, BUTTON_PRIMARY);

        let up = g.feed(
            MirrorPointerPhase::Up,
            MirrorPointerButton::Primary,
            Some((12, 22)),
            box100x200(),
        );
        assert_eq!(up[0].action, TOUCH_UP);
        assert_eq!(up[0].pressure, 0);
        assert_eq!(up[0].buttons, 0);
        assert!(!g.is_pressing());
    }

    #[test]
    fn move_without_press_is_dropped() {
        let mut g = PointerGesture::default();
        assert!(g
            .feed(
                MirrorPointerPhase::Move,
                MirrorPointerButton::Primary,
                Some((1, 1)),
                box100x200(),
            )
            .is_empty());
    }

    #[test]
    fn down_outside_is_ignored() {
        let mut g = PointerGesture::default();
        assert!(g
            .feed(
                MirrorPointerPhase::Down,
                MirrorPointerButton::Primary,
                None,
                box100x200(),
            )
            .is_empty());
    }

    #[test]
    fn primary_holds_all() {
        let mut g = PointerGesture::default();
        let _ = g.feed(
            MirrorPointerPhase::Down,
            MirrorPointerButton::Primary,
            Some((10, 20)),
            box100x200(),
        );
        // 左键按住时右键被忽略。
        assert!(g
            .feed(
                MirrorPointerPhase::Down,
                MirrorPointerButton::Secondary,
                Some((10, 20)),
                box100x200(),
            )
            .is_empty());
        assert_eq!(g.held_buttons(), BUTTON_PRIMARY);
    }

    #[test]
    fn up_without_down_sends_nothing() {
        let mut g = PointerGesture::default();
        assert!(g
            .feed(
                MirrorPointerPhase::Up,
                MirrorPointerButton::Primary,
                Some((5, 5)),
                box100x200(),
            )
            .is_empty());
    }

    #[test]
    fn release_all_lifts_at_last_point() {
        let mut g = PointerGesture::default();
        let _ = g.feed(
            MirrorPointerPhase::Down,
            MirrorPointerButton::Primary,
            Some((10, 20)),
            box100x200(),
        );
        let _ = g.feed(
            MirrorPointerPhase::Move,
            MirrorPointerButton::Primary,
            Some((40, 50)),
            box100x200(),
        );
        let up = g.release_all();
        assert_eq!(up.len(), 1);
        assert_eq!((up[0].x, up[0].y), (40, 50));
        assert_eq!(up[0].action, TOUCH_UP);
        assert!(!g.is_pressing());
    }

    #[test]
    fn move_outside_lifts() {
        let mut g = PointerGesture::default();
        let _ = g.feed(
            MirrorPointerPhase::Down,
            MirrorPointerButton::Primary,
            Some((10, 20)),
            box100x200(),
        );
        let up = g.feed(
            MirrorPointerPhase::Move,
            MirrorPointerButton::Primary,
            None,
            box100x200(),
        );
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].action, TOUCH_UP);
        assert!(!g.is_pressing());
    }

    #[test]
    fn cancel_lifts() {
        let mut g = PointerGesture::default();
        let _ = g.feed(
            MirrorPointerPhase::Down,
            MirrorPointerButton::Primary,
            Some((10, 20)),
            box100x200(),
        );
        assert_eq!(
            g.feed(
                MirrorPointerPhase::Cancel,
                MirrorPointerButton::Primary,
                None,
                box100x200()
            )
            .len(),
            1
        );
        assert!(g.release_all().is_empty());
    }

    #[test]
    fn secondary_down_up_keeps_bits() {
        let mut g = PointerGesture::default();
        let d = g.feed(
            MirrorPointerPhase::Down,
            MirrorPointerButton::Secondary,
            Some((1, 1)),
            box100x200(),
        );
        assert_eq!(d[0].action_button, BUTTON_SECONDARY);
        let u = g.feed(
            MirrorPointerPhase::Up,
            MirrorPointerButton::Secondary,
            Some((1, 1)),
            box100x200(),
        );
        assert_eq!(u[0].buttons, 0);
    }
}
