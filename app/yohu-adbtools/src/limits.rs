//! 壳装配上限：事件队列、应用日志环、投屏空闲拍、截图等待、呈现节拍、任务终态回收。
//! 禁止在 lib / PresentHost / 呈现线程 / tasks 再写散落数字。

use std::time::Duration;

/// `AppEvent` 有界通道容量。溢出丢推送不丢环。
pub const EVENT_CHANNEL_CAP: usize = 8192;
/// 应用操作日志内存环（ADR-v6-010，不落盘）。
pub const APP_LOG_CAP: usize = 500;
/// 呈现线程无命令时的等待。
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub const PRESENT_IDLE: Duration = Duration::from_millis(4);
/// 呈现泵单轮最多取出的窗口消息数。
#[cfg_attr(not(windows), allow(dead_code))]
pub const PRESENT_PUMP_BATCH: u32 = 32;
/// 命令组进度事件通道容量。
pub const GROUP_EVENT_CHANNEL_CAP: usize = 64;
/// 加载环每步间隔（Win / mac 共用规格；macOS 走系统 spinner）。
#[cfg_attr(not(windows), allow(dead_code))]
pub const PRESENT_SPIN_STEP: Duration = Duration::from_millis(50);
/// 加载环每步弧度（Win / mac 共用规格；macOS 走系统 spinner）。
#[cfg_attr(not(windows), allow(dead_code))]
pub const PRESENT_SPIN_DELTA: f32 = 0.28;
/// 呈现节拍与已绘 fps 窗口（Win / mac 共用）。Linux 投屏像素未交付，本拍不用。
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub const PRESENT_BEAT: Duration = Duration::from_secs(1);
/// `mirror.screenshot` 等呈现线程回执的上限。
pub const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(5);
/// 引导 HWND / `Gpu::new` 的初始边长（首帧 layout 到达前占位，勿与 `MIRROR_MIN_LAYOUT_PX` 混用）。
#[cfg_attr(not(windows), allow(dead_code))]
pub const PRESENT_BOOTSTRAP_PX: u32 = 16;
/// 任务中心终态保留时长。超过即从列表回收（UI 不承担回收）。
pub const TASK_FINISHED_RETENTION: Duration = Duration::from_secs(60);
/// 任务中心终态保留条数上限（与保留时长先到先回收）。
pub const TASK_RETENTION_MAX: usize = 64;

/// 退出时延迟渲染的最长等待时间。
#[cfg(windows)]
pub const CLIPBOARD_EXIT_RENDER: Duration = Duration::from_secs(3);
/// 投屏暂存快照预算。文件页大文件传输不受此限制。
pub const MIRROR_STAGE_ROOT: &str = "/sdcard/Download/YohuAdbTools/clipboard";
pub const MIRROR_STAGE_BYTES: u64 = 16 * 1024 * 1024;
pub const MIRROR_STAGE_FILES: usize = 16;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_caps_are_stable() {
        assert_eq!(EVENT_CHANNEL_CAP, 8192);
        assert_eq!(APP_LOG_CAP, 500);
        assert_eq!(PRESENT_IDLE, Duration::from_millis(4));
        assert_eq!(PRESENT_PUMP_BATCH, 32);
        assert_eq!(GROUP_EVENT_CHANNEL_CAP, 64);
        assert_eq!(PRESENT_SPIN_STEP, Duration::from_millis(50));
        assert!((PRESENT_SPIN_DELTA - 0.28).abs() < f32::EPSILON);
        assert_eq!(PRESENT_BEAT, Duration::from_secs(1));
        assert_eq!(SCREENSHOT_TIMEOUT, Duration::from_secs(5));
        assert_eq!(PRESENT_BOOTSTRAP_PX, 16);
    }

    #[test]
    fn task_retention_is_bounded_and_named() {
        assert_eq!(TASK_FINISHED_RETENTION, Duration::from_secs(60));
        assert_eq!(TASK_RETENTION_MAX, 64);
    }
}
