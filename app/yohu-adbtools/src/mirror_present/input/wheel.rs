//! 滚轮累积：格累积、微抖阈值、饱和。
//!
//! **换算只有两处**：UI 把 `deltaMode` 归一化成格（`PIXELS_PER_NOTCH` / `LINES_PER_PAGE`），
//! core 把格换成 i16 定点（`SCROLL_FP_PER_UNIT`）。本文件只做阈值与饱和，**不重做换算**。

use yohu_protocol::scrcpy::WHEEL_MAX_UNITS;

/// 触控板微抖阈值：小于这个量不发送，继续累积。
pub(crate) const WHEEL_MIN_UNITS: f32 = 0.125;

#[derive(Debug, Default)]
pub(crate) struct WheelAccum {
    h: f32,
    v: f32,
}

impl WheelAccum {
    pub(crate) fn reset(&mut self) {
        self.h = 0.0;
        self.v = 0.0;
    }

    /// 累积一次滚轮。达到阈值就返回本次要发的 (h, v) 格数并清零；否则 `None`。
    pub(crate) fn accumulate(&mut self, h: f32, v: f32) -> Option<(f32, f32)> {
        self.h += h;
        self.v += v;
        if self.h.abs() < WHEEL_MIN_UNITS && self.v.abs() < WHEEL_MIN_UNITS {
            return None;
        }
        let out_h = self.h.clamp(-WHEEL_MAX_UNITS, WHEEL_MAX_UNITS);
        let out_v = self.v.clamp(-WHEEL_MAX_UNITS, WHEEL_MAX_UNITS);
        self.reset();
        Some((out_h, out_v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_threshold_is_held() {
        let mut w = WheelAccum::default();
        assert_eq!(w.accumulate(0.0, 0.1), None);
        // 累积到阈值以上才发。
        let out = w.accumulate(0.0, 0.1).expect("emit");
        assert!((out.1 - 0.2).abs() < 1e-6);
    }

    #[test]
    fn one_notch_passes_through() {
        let mut w = WheelAccum::default();
        let out = w.accumulate(0.0, 1.0).expect("emit");
        assert!((out.1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn saturates_at_wheel_max_units() {
        let mut w = WheelAccum::default();
        let out = w.accumulate(0.0, 20.0).expect("emit");
        assert!((out.1 - WHEEL_MAX_UNITS).abs() < 1e-6);
    }

    #[test]
    fn negative_direction_is_preserved() {
        let mut w = WheelAccum::default();
        let out = w.accumulate(0.0, -2.0).expect("emit");
        assert!(out.1 < 0.0);
    }

    #[test]
    fn reset_clears_both_axes() {
        let mut w = WheelAccum::default();
        assert_eq!(w.accumulate(0.05, 0.05), None);
        w.reset();
        // 清零后重新累积不到阈值。
        assert_eq!(w.accumulate(0.0, 0.05), None);
    }

    #[test]
    fn horizontal_axis_also_emits() {
        let mut w = WheelAccum::default();
        let out = w.accumulate(1.0, 0.0).expect("emit");
        assert!((out.0 - 1.0).abs() < 1e-6);
        assert!(out.1.abs() < 1e-6);
    }
}
