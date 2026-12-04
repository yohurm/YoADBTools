//! 虚拟文件源：`FILEDESCRIPTORW` + `FILECONTENTS`，`GetData` 才 `adb pull`。
//!
//! 两个消费者共用同一份实现（ADR-v6-051 §7）：
//! - [`crate::dnd`] 拖出手势（`DoDragDrop`，松手后立刻渲染）
//! - [`crate::clipboard`] 系统剪贴板（`OleSetClipboard`，直到被替换或退出提交）
//!
//! 唯一主人：`FILEDESCRIPTOR` 构造、`GetData` 分派、会话目录、名字过滤都只在这里。
//! OLE 只在 `app/yohu-adbtools`，不进 core、不进 `commands/*` 业务分支、不进 Solid。
//!
//! ```text
//! vfiles/
//! ├── mod.rs         VFilePayload（条目 + 会话目录 + pull 通道）
//! ├── names.rs       Windows 非法名 / 相对路径过滤（POSIX → `\`）
//! ├── ole.rs         ensure_ole() + VirtualFiles（IDataObject + IDataObjectAsyncCapability）
//! └── materialize.rs 全量物化（macOS 拖出 / 小数据直写 / 退出提交）
//! ```

pub(crate) mod materialize;
pub(crate) mod names;
#[cfg(windows)]
pub(crate) mod ole;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::AppHandle;
use yohu_files::TreeEntry;
use yohu_protocol::{Direction, TransferRequest};

pub(crate) use self::names::{host_relative, posix_to_win_relative, relative_ok};

/// 一份虚拟文件载荷。`items` 可在描述符树展开后替换（`lock_items`）。
///
/// `materialized` 与载荷同寿命：`CF_HDROP` 是否可用由它决定，
/// 剪贴板持有者（[`crate::clipboard::ClipboardOwner`]）也要读它。
#[derive(Clone)]
pub(crate) struct VFilePayload {
    pub items: Arc<Mutex<Vec<TreeEntry>>>,
    pub serial: String,
    pub session_dir: PathBuf,
    pub app: AppHandle,
    /// Windows `GetData` 在主线程同步 `block_on`，必须持运行时句柄。
    pub rt: tokio::runtime::Handle,
    /// 已全部物化（直写 / 退出提交成功）。
    pub materialized: Arc<std::sync::atomic::AtomicBool>,
}

impl VFilePayload {
    pub(crate) fn lock_items(&self) -> std::sync::MutexGuard<'_, Vec<TreeEntry>> {
        self.items.lock().expect("vfiles live")
    }

    /// 标记已全部物化：`CF_HDROP` 从此可用。
    pub(crate) fn mark_materialized(&self) {
        self.materialized
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub(crate) fn is_materialized(&self) -> bool {
        self.materialized.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(crate) fn snapshot(&self) -> Vec<TreeEntry> {
        self.lock_items().clone()
    }

    /// 替换条目集（描述符树后台展开完成时）。空集不覆盖，避免把可用描述符清掉。
    pub(crate) fn replace_items(&self, next: Vec<TreeEntry>) {
        if next.is_empty() {
            return;
        }
        *self.lock_items() = next;
    }

    /// 顶层本机路径（macOS 拖出 / 小数据直写用）。按首段去重。
    pub(crate) fn top_locals(&self) -> Vec<PathBuf> {
        let items = self.snapshot();
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for item in &items {
            let first = item
                .relative
                .split(names::RELATIVE_SEP)
                .next()
                .unwrap_or(&item.relative);
            if seen.insert(first.to_string()) {
                out.push(self.session_dir.join(first));
            }
        }
        out
    }

    fn pull_request(&self, local: &Path, remote: &str) -> TransferRequest {
        TransferRequest {
            serial: self.serial.clone(),
            local: local.to_string_lossy().into_owned(),
            remote: remote.to_string(),
            expected_bytes: None,
        }
    }

    /// 同步拉一条（Windows `GetData` 在主线程，不能 `.await`）。
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn pull_blocking(
        &self,
        local: &Path,
        remote: &str,
    ) -> Result<u32, yohu_files::FileError> {
        self.rt.block_on(crate::transfer_runs::run(
            self.app.clone(),
            self.pull_request(local, remote),
            Direction::Pull,
        ))
    }

    /// 异步拉一条。
    pub(crate) async fn pull(
        &self,
        local: &Path,
        remote: &str,
    ) -> Result<u32, yohu_files::FileError> {
        crate::transfer_runs::run(
            self.app.clone(),
            self.pull_request(local, remote),
            Direction::Pull,
        )
        .await
    }

    /// 逐条拉齐所有文件条目（退出提交 / 小数据直写）。返回已落盘顶层路径。
    ///
    /// 目录条目只建目录，不递归——`list_tree` 已把子树展开成条目。
    pub(crate) fn pull_all_blocking(&self) -> Result<(), yohu_files::FileError> {
        let items = self.snapshot();
        for item in &items {
            let local = self.session_dir.join(host_relative(&item.relative));
            if item.is_dir {
                std::fs::create_dir_all(&local)
                    .map_err(|_| yohu_files::FileError::Local(local.display().to_string()))?;
                continue;
            }
            if let Some(parent) = local.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|_| yohu_files::FileError::Local(parent.display().to_string()))?;
            }
            self.pull_blocking(&local, &item.remote)?;
        }
        Ok(())
    }

    /// 清会话目录。`Drop` 之外也可能主动调用（退出提交后）。
    pub(crate) fn clear_session_dir(&self) {
        if self.session_dir.exists() {
            let _ = std::fs::remove_dir_all(&self.session_dir);
        }
    }
}

/// POSIX 相对路径 → 当前 OS 落盘路径。目录树展开后统一走这里。
pub(crate) fn host_tree(entries: Vec<TreeEntry>) -> Vec<TreeEntry> {
    entries
        .into_iter()
        .map(|mut e| {
            e.relative = posix_to_win_relative(&e.relative);
            e
        })
        .filter(|e| relative_ok(&e.relative))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_sentence_once() {
        let src = include_str!("mod.rs");
        let production = src
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(src);
        assert_eq!(production.matches("vfiles live").count(), 1);
    }

    #[test]
    fn host_tree_rejects_illegal_and_converts_separators() {
        let entry = |relative: &str| TreeEntry {
            remote: format!("/sdcard/{relative}"),
            relative: relative.into(),
            is_dir: false,
            size: 1,
        };
        let mapped = host_tree(vec![entry("DCIM/Camera/x.png"), entry("DCIM/a<b.txt")]);
        assert_eq!(mapped.len(), 1, "非法名被过滤");
        assert_eq!(
            mapped[0].relative,
            format!("DCIM{sep}Camera{sep}x.png", sep = names::RELATIVE_SEP)
        );
    }
}
