//! 壳侧拖出：Windows = OLE GetData 才 pull；macOS = pull 后 NSDraggingSession。
//! 传输寿命只走 [`crate::transfer_runs::run`]，这里只做手势编排。
//!
//! 虚拟文件源在 [`crate::vfiles`]（拖出与剪贴板共用，ADR-v6-051 §7）。

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod win;

use std::fs;
use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;
#[cfg(any(windows, target_os = "macos"))]
use tokio_util::sync::CancellationToken;
use yohu_files::FileError;
use yohu_protocol::DragOutRequest;

use crate::state::AppState;
use crate::vfiles::{host_tree, VFilePayload};

/// 启动/退出时清掉上次残留的拖出临时目录。
pub fn cleanup_stale(drag_out_root: &Path) {
    if drag_out_root.exists() {
        let _ = fs::remove_dir_all(drag_out_root);
    }
}

/// 壳侧拖出错误。变体只分类；`FileError::Local` 只装路径。
#[derive(Debug, thiserror::Error)]
pub enum DndError {
    #[error(transparent)]
    Files(#[from] FileError),
    #[error("拖出已中断")]
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Interrupted,
    #[error("拖出仅支持 Windows 与 macOS")]
    #[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
    Unsupported,
    #[error("拖出必须在主线程启动")]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NeedMainThread,
    #[error("没有可用的拖动手势")]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NoGesture,
    #[error("没有可用的主窗口")]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NoWindow,
    #[error("主窗口没有 contentView")]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NoContentView,
    #[error("拖出文件尚未就绪")]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NotReady,
    #[error("拖出失败")]
    #[cfg_attr(not(windows), allow(dead_code))]
    OleFailed,
    #[error("拖出宿主调度失败")]
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Host,
}

pub(super) fn local_fail(path: &Path) -> FileError {
    FileError::Local(path.display().to_string())
}

pub async fn drag_out(
    app: &AppHandle,
    state: &AppState,
    req: DragOutRequest,
) -> Result<(), DndError> {
    if req.items.is_empty() {
        return Err(FileError::EmptyTree(String::new()).into());
    }
    let roots = host_tree(state.services.browser.drag_roots(&req.items)?);
    if roots.is_empty() {
        return Err(FileError::EmptyTree(
            req.items
                .first()
                .map(|item| item.remote.clone())
                .unwrap_or_default(),
        )
        .into());
    }

    let root = state.services.paths.drag_out_dir();
    fs::create_dir_all(&root).map_err(|_| local_fail(&root))?;
    let session_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let session_dir = root.join(format!("{session_id}"));
    fs::create_dir_all(&session_dir).map_err(|_| local_fail(&session_dir))?;

    let payload = VFilePayload {
        items: Arc::new(Mutex::new(roots)),
        serial: req.serial,
        session_dir: session_dir.clone(),
        app: app.clone(),
        rt: tokio::runtime::Handle::current(),
        materialized: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    #[cfg(windows)]
    if payload.lock_items().iter().any(|entry| entry.is_dir) {
        let browser = state.services.browser.clone();
        let serial = payload.serial.clone();
        let generation = req.generation;
        let remotes: Vec<String> = payload
            .lock_items()
            .iter()
            .map(|entry| entry.remote.clone())
            .collect();
        let live = payload.clone();
        tokio::spawn(async move {
            let Ok(tree) = browser
                .list_tree(&serial, &remotes, generation, CancellationToken::new())
                .await
            else {
                return;
            };
            live.replace_items(host_tree(tree));
        });
    }

    #[cfg(windows)]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let result = win::do_drag_drop(payload);
            let _ = tx.send(result);
        })
        .map_err(|_| DndError::Host)?;
        rx.await.map_err(|_| DndError::Interrupted)?
    }
    #[cfg(target_os = "macos")]
    {
        if payload.lock_items().iter().any(|entry| entry.is_dir) {
            let remotes: Vec<String> = req.items.iter().map(|item| item.remote.clone()).collect();
            let tree = state
                .services
                .browser
                .list_tree(
                    &payload.serial,
                    &remotes,
                    req.generation,
                    CancellationToken::new(),
                )
                .await?;
            payload.replace_items(host_tree(tree));
            if payload.lock_items().is_empty() {
                return Err(
                    FileError::EmptyTree(remotes.first().cloned().unwrap_or_default()).into(),
                );
            }
        }
        crate::vfiles::materialize::materialize(&payload).await?;
        let paths = payload.top_locals();
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let result = macos::begin_file_drag(&paths);
            let _ = tx.send(result);
        })
        .map_err(|_| DndError::Host)?;
        rx.await.map_err(|_| DndError::Interrupted)?
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, payload);
        let _ = fs::remove_dir_all(&session_dir);
        Err(DndError::Unsupported)
    }
}

/// macOS 物化后取顶层路径（`top_locals` 在 `VFilePayload`）。
#[cfg(target_os = "macos")]
#[allow(dead_code)]
fn top_locals_of(payload: &VFilePayload) -> Vec<PathBuf> {
    payload.top_locals()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_failure_text_is_decided_once() {
        let mac = include_str!("macos.rs");
        assert!(!mac.contains("FileError::Local("));
        match local_fail(Path::new("drop-a")) {
            FileError::Local(text) => assert_eq!(text, "drop-a"),
            other => panic!("expected local, got {other}"),
        }
    }

    #[test]
    fn dnd_does_not_own_the_data_object() {
        // ADR-v6-051 §7：dnd 只做手势，IDataObject 在 vfiles。
        let root = include_str!("mod.rs");
        let win = include_str!("win.rs");
        let combined = format!("{root}{win}");
        let body = combined
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(&combined);
        assert!(!body.contains("IDataObject_Impl"));
        assert!(!body.contains("FILEDESCRIPTORW"));
        assert!(!body.contains("OleInitialize"));
    }

    /// macOS 拖出的 objc2 契约（ADR-v6-051 §7）。
    ///
    /// `macos.rs` 在 Windows 上被 cfg 排除，测试跑不到；这几条放在这里挡回退：
    /// - `NSDraggingItem` 必须由 `NSPasteboardWriter`（NSURL）建，不是拼 plist；
    /// - `NSDraggingSource` 要求 `MainThreadOnly`，源类必须带 `#[thread_kind = MainThreadOnly]`；
    /// - 源对象必须活过 GetData（`mem::forget`），否则拖到一半就释放。
    mod macos_contract {
        /// 生产代码，已剥掉注释（注释里会提到被禁用的名字）。
        fn production() -> String {
            let src = include_str!("macos.rs");
            src.lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        }

        #[test]
        fn drag_items_are_built_from_a_pasteboard_writer() {
            let src = production();
            assert!(src.contains("initWithPasteboardWriter"));
            assert!(src.contains("NSURL::fileURLWithPath"));
            assert!(
                !src.contains("setPropertyList_forType"),
                "拖出不得用 plist 塞数组（Finder 不认）"
            );
        }

        #[test]
        fn drag_source_is_main_thread_only() {
            let src = production();
            assert!(
                src.contains("#[thread_kind = MainThreadOnly]"),
                "NSDraggingSource 要求 MainThreadOnly"
            );
            assert!(src.contains("MainThreadMarker::new()"));
        }

        #[test]
        fn source_outlives_the_async_session() {
            let src = production();
            assert!(
                src.contains("mem::forget"),
                "源对象必须活过 GetData，否则拖到一半被释放"
            );
        }

        #[test]
        fn drag_is_copy_only() {
            // 拖出是复制语义：设备源文件不删（§5.4）。
            let src = production();
            assert!(src.contains("NSDragOperation::Copy"));
        }
    }
}
