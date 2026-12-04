//! 剪贴板平台无关层：格式优先级、路由决策、文本→远端路径。纯函数，零 IO，可单测。
//!
//! 平台层（`win.rs` / `macos.rs`）只负责读写系统剪贴板，判定全在这里（ADR-v6-051 §4）。

use yohu_domain::SafetyRoot;
use yohu_protocol::{ClipboardDeviceSource, ClipboardSnapshot, PasteRoute};

/// 远端路径判据：整段都像安全根内的绝对路径才认（§4 第 3 条）。
///
/// 用 [`SafetyRoot::check`]（含安全根本身）而不是 `check_descendant`：
/// 复制源可以是 `/sdcard` 这个目录本身；危险操作（删除/落点）才用 `Descendant`。
///
/// 理由：用户从文档复制一段话再按 `Ctrl+V`，不该被当成路径去 `cp`。
/// 空行容忍；任一行不成立就整段否掉。
pub fn text_as_remote_paths(text: &str, safety: &SafetyRoot) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if safety.check(line).is_err() {
            return Vec::new();
        }
        out.push(line.to_string());
    }
    out
}

/// 路由判定（§4 / §6.2）：私有格式 > 本机文件 > 文本。
///
/// `dest_serial` 是当前焦点设备。私有格式的 serial 与它不同 → `HostRelay`。
pub fn pick_route(snapshot: &ClipboardSnapshot, dest_serial: &str) -> PasteRoute {
    if let Some(device) = &snapshot.device {
        if device.items.is_empty() {
            // 私有格式存在但空：当作没有，继续看下一优先级。
        } else if device.serial == dest_serial {
            return if device.cut {
                PasteRoute::DeviceMove
            } else {
                PasteRoute::DeviceCopy
            };
        } else {
            return PasteRoute::HostRelay;
        }
    }
    if !snapshot.host_paths.is_empty() {
        return PasteRoute::HostPush;
    }
    PasteRoute::Empty
}

/// 计划条数（`ClipboardPasteTicket.planned`）。
pub fn planned_count(snapshot: &ClipboardSnapshot, route: PasteRoute) -> u32 {
    let n = match route {
        PasteRoute::DeviceCopy | PasteRoute::DeviceMove | PasteRoute::HostRelay => snapshot
            .device
            .as_ref()
            .map(|device| device.items.len())
            .unwrap_or(0),
        PasteRoute::HostPush => snapshot.host_paths.len(),
        PasteRoute::Empty => 0,
    };
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// 私有格式来源（`DeviceCopy` / `DeviceMove` / `HostRelay` 用）。
pub fn device_source(snapshot: &ClipboardSnapshot) -> Option<&ClipboardDeviceSource> {
    snapshot.device.as_ref().filter(|d| !d.items.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use yohu_protocol::{ClipboardItem, EntryKind};

    fn safety() -> SafetyRoot {
        SafetyRoot::default()
    }

    fn item(remote: &str) -> ClipboardItem {
        ClipboardItem {
            remote: remote.into(),
            name: remote.rsplit('/').next().unwrap_or(remote).into(),
            kind: EntryKind::File,
            size: 1,
        }
    }

    fn device(serial: &str, cut: bool, items: Vec<ClipboardItem>) -> ClipboardDeviceSource {
        ClipboardDeviceSource {
            serial: serial.into(),
            generation: 1,
            cut,
            items,
        }
    }

    #[test]
    fn all_lines_must_be_remote_paths() {
        let paths = text_as_remote_paths("/sdcard/a.txt\n/sdcard/DCIM\n", &safety());
        assert_eq!(paths, vec!["/sdcard/a.txt", "/sdcard/DCIM"]);
    }

    #[test]
    fn blank_lines_are_tolerated() {
        let paths = text_as_remote_paths("\n/sdcard/a.txt\n\n", &safety());
        assert_eq!(paths, vec!["/sdcard/a.txt"]);
    }

    #[test]
    fn prose_text_is_not_a_path_list() {
        assert!(text_as_remote_paths("这是一段说明文字", &safety()).is_empty());
        assert!(text_as_remote_paths("/sdcard/a.txt\n还有一句话", &safety()).is_empty());
    }

    #[test]
    fn safety_root_itself_is_a_valid_source() {
        // 复制源可以是 `/sdcard` 目录本身；只有落点才要求真子路径。
        let paths = text_as_remote_paths("/sdcard", &safety());
        assert_eq!(paths, vec!["/sdcard"]);
    }

    #[test]
    fn paths_outside_safety_root_are_rejected() {
        assert!(text_as_remote_paths("/etc/passwd", &safety()).is_empty());
        assert!(text_as_remote_paths("/sdcard/../etc/passwd", &safety()).is_empty());
        assert!(text_as_remote_paths("sdcard/a.txt", &safety()).is_empty());
    }

    #[test]
    fn private_format_wins_over_host_files() {
        let snapshot = ClipboardSnapshot {
            device: Some(device("S1", false, vec![item("/sdcard/a.txt")])),
            host_paths: vec!["C:/tmp/a.txt".into()],
            text: Some("x".into()),
        };
        assert_eq!(pick_route(&snapshot, "S1"), PasteRoute::DeviceCopy);
    }

    #[test]
    fn cut_maps_to_move_on_the_same_device() {
        let snapshot = ClipboardSnapshot {
            device: Some(device("S1", true, vec![item("/sdcard/a.txt")])),
            ..Default::default()
        };
        assert_eq!(pick_route(&snapshot, "S1"), PasteRoute::DeviceMove);
    }

    #[test]
    fn other_device_maps_to_host_relay() {
        let snapshot = ClipboardSnapshot {
            device: Some(device("S1", false, vec![item("/sdcard/a.txt")])),
            ..Default::default()
        };
        assert_eq!(pick_route(&snapshot, "S2"), PasteRoute::HostRelay);
    }

    #[test]
    fn empty_private_format_falls_through_to_host_files() {
        let snapshot = ClipboardSnapshot {
            device: Some(device("S1", false, Vec::new())),
            host_paths: vec!["C:/tmp/a.txt".into()],
            text: None,
        };
        assert_eq!(pick_route(&snapshot, "S1"), PasteRoute::HostPush);
    }

    #[test]
    fn text_only_has_no_route() {
        // 文本路径要壳侧先转成 device source 才会路由；纯文本快照本身不建作业。
        let snapshot = ClipboardSnapshot {
            text: Some("/sdcard/a.txt".into()),
            ..Default::default()
        };
        assert_eq!(pick_route(&snapshot, "S1"), PasteRoute::Empty);
    }

    #[test]
    fn planned_count_matches_route_source() {
        let device_snapshot = ClipboardSnapshot {
            device: Some(device(
                "S1",
                false,
                vec![item("/sdcard/a.txt"), item("/sdcard/b")],
            )),
            ..Default::default()
        };
        assert_eq!(planned_count(&device_snapshot, PasteRoute::DeviceCopy), 2);

        let host_snapshot = ClipboardSnapshot {
            host_paths: vec!["C:/a".into(), "C:/b".into(), "C:/c".into()],
            ..Default::default()
        };
        assert_eq!(planned_count(&host_snapshot, PasteRoute::HostPush), 3);
        assert_eq!(planned_count(&host_snapshot, PasteRoute::Empty), 0);
    }

    #[test]
    fn device_source_filters_empty() {
        let empty = ClipboardSnapshot {
            device: Some(device("S1", false, Vec::new())),
            ..Default::default()
        };
        assert!(device_source(&empty).is_none());
    }
}
