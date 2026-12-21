//! 全量物化：把描述符条目全部拉到会话目录。
//!
//! 三个调用方：
//! - macOS 拖出（Finder 只能拿真路径）
//! - 小数据直写（ADR-v6-051 §5.4，`CF_HDROP` 需要真路径）
//! - 退出提交（ADR-v6-051 §5.3，UDMF 规范要求退出前把延迟数据落盘）

#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use std::fs;
use std::path::Path;

use yohu_files::FileError;

use super::{host_relative, VFilePayload};

/// 逐条拉齐。目录只建目录，文件走 `transfer_runs::run`（任务中心可见、可取消）。
pub(crate) async fn materialize(payload: &VFilePayload) -> Result<(), FileError> {
    let items = payload.snapshot();
    for item in &items {
        let local = payload.session_dir.join(host_relative(&item.relative));
        if item.is_dir {
            fs::create_dir_all(&local).map_err(|_| local_fail(&local))?;
            continue;
        }
        if let Some(parent) = local.parent() {
            fs::create_dir_all(parent).map_err(|_| local_fail(parent))?;
        }
        payload.pull(&local, &item.remote).await?;
    }
    Ok(())
}

fn local_fail(path: &Path) -> FileError {
    FileError::Local(path.display().to_string())
}

/// 直写判据（ADR-v6-051 §5.4）：条目少、全是文件、总量小。
///
/// 纯函数，零 IO。阈值理由见架构文档：8 MB 在 USB 上约 1 秒，用户感受不到「复制卡了」；
/// 16 项是因为 `CF_HDROP` 要一次 `GlobalAlloc` 装下所有路径。
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) const DIRECT_MAX_ITEMS: usize = 16;
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) const DIRECT_MAX_BYTES: u64 = 8 * 1024 * 1024;

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn should_write_direct(entries: &[yohu_files::TreeEntry]) -> bool {
    if entries.is_empty() || entries.len() > DIRECT_MAX_ITEMS {
        return false;
    }
    let mut total: u64 = 0;
    for entry in entries {
        if entry.is_dir {
            return false;
        }
        total = total.saturating_add(entry.size);
    }
    total <= DIRECT_MAX_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;
    use yohu_files::TreeEntry;

    fn file(size: u64) -> TreeEntry {
        TreeEntry {
            remote: "/sdcard/a.bin".into(),
            relative: "a.bin".into(),
            is_dir: false,
            size,
        }
    }

    fn dir() -> TreeEntry {
        TreeEntry {
            remote: "/sdcard/DCIM".into(),
            relative: "DCIM".into(),
            is_dir: true,
            size: 0,
        }
    }

    #[test]
    fn small_files_are_written_direct() {
        assert!(should_write_direct(&[file(1024)]));
        assert!(should_write_direct(&[file(1), file(2), file(3)]));
    }

    #[test]
    fn empty_selection_is_not_direct() {
        assert!(!should_write_direct(&[]));
    }

    #[test]
    fn directories_force_delayed() {
        assert!(!should_write_direct(&[dir()]));
        assert!(!should_write_direct(&[file(1), dir()]));
    }

    #[test]
    fn too_many_items_force_delayed() {
        let items: Vec<TreeEntry> = (0..=DIRECT_MAX_ITEMS).map(|_| file(1)).collect();
        assert!(!should_write_direct(&items));
        let at_limit: Vec<TreeEntry> = (0..DIRECT_MAX_ITEMS).map(|_| file(1)).collect();
        assert!(should_write_direct(&at_limit));
    }

    #[test]
    fn oversized_total_forces_delayed() {
        assert!(should_write_direct(&[file(DIRECT_MAX_BYTES)]));
        assert!(!should_write_direct(&[file(DIRECT_MAX_BYTES + 1)]));
    }

    #[test]
    fn overflow_does_not_wrap_to_small() {
        // 极端体积不能因 saturating 回绕成「小」而误判直写。
        assert!(!should_write_direct(&[file(u64::MAX), file(u64::MAX)]));
    }
}
