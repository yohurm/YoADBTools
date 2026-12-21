//! 文件页剪贴板编排（ADR-v6-051）。
//!
//! 分层：
//! - [`model`] 平台无关：格式优先级、路由、文本→远端路径（纯函数）
//! - [`win`] / [`macos`] 平台剪贴板 API（OLE / `NSPasteboard`）
//!
//! 本文件只做编排：写哪种格式、走哪条路由、何时提交。OLE / ObjC 只在
//! `app/yohu-adbtools`，不进 core、不进 `commands/*` 业务分支、不进 Solid。

mod cache;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub(crate) mod model;
pub(crate) use cache::cleanup_stale;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod selection;
pub(crate) use selection::FileSnapshot;
#[cfg(any(windows, target_os = "macos"))]
use selection::{checked_snapshot, Selection};
#[cfg(windows)]
pub(crate) mod win;

use std::sync::Arc;

use tauri::AppHandle;
#[cfg(any(windows, target_os = "macos"))]
use tauri::Manager;
use yohu_files::FileError;
use yohu_protocol::{
    ClipboardFormat, ClipboardItem, ClipboardMode, ClipboardSnapshot, ClipboardWriteRequest,
    ClipboardWriteResult,
};

use crate::state::AppState;
use crate::vfiles::VFilePayload;

/// 剪贴板错误。变体只分类；用户句子在 `ipc_map::ipc_clipboard`。
#[derive(Debug, thiserror::Error)]
pub enum ClipboardError {
    #[error(transparent)]
    Files(#[from] FileError),
    /// `OpenClipboard` 被别的进程占住。
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    #[error("剪贴板被占用")]
    Busy,
    /// 当前平台没有剪贴板实现。
    #[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
    #[error("剪贴板仅支持 Windows 与 macOS")]
    Unsupported,
    /// 剪贴板里没有可粘贴内容。
    #[error("剪贴板里没有可粘贴的内容")]
    Empty,
    /// 系统剪贴板调用失败（不装 stderr / HRESULT 文本）。
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    #[error("剪贴板操作失败")]
    Host,
}

/// 平台主线程写入和持有者登记在同一闭包中完成。COM 引用只留在 Windows STA。
pub(crate) struct ClipboardOwner {
    #[cfg(windows)]
    payload: VFilePayload,
    #[cfg(windows)]
    tree_ready: Option<tokio::sync::oneshot::Receiver<bool>>,
    #[cfg(windows)]
    files_enabled: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(target_os = "macos")]
    change_count: isize,
    #[cfg(any(windows, target_os = "macos"))]
    selection: Arc<Selection>,
}

/// 一次复制的会话目录 + 载荷。
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) struct Prepared {
    pub payload: VFilePayload,
    pub formats: Vec<ClipboardFormat>,
    pub expanding: bool,
    pub tree_fault: Option<yohu_protocol::TransferFault>,
}

/// 准备载荷：`drag_roots` → 会话目录 → 直写判据 → 描述符树（按需后台展开）。
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) async fn prepare(
    app: &AppHandle,
    state: &AppState,
    req: &ClipboardWriteRequest,
) -> Result<Prepared, ClipboardError> {
    if req.items.is_empty() {
        return Err(ClipboardError::Empty);
    }
    // SafetyRoot 复核（与拖出同一把）。UI 传来的 remote 一律当不可信。
    let roots = state
        .services
        .browser
        .drag_roots(&to_tree_items(&req.items))?;
    if roots.is_empty() {
        return Err(ClipboardError::Empty);
    }

    let root = state.services.paths.clipboard_dir();
    std::fs::create_dir_all(&root).map_err(|_| FileError::Local(root.display().to_string()))?;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let session_dir = root.join(format!("copy-{}-{id}", std::process::id()));
    std::fs::create_dir(&session_dir)
        .map_err(|_| FileError::Local(session_dir.display().to_string()))?;

    let payload = VFilePayload {
        items: Arc::new(std::sync::Mutex::new(roots)),
        serial: req.serial.clone(),
        session_dir,
        app: app.clone(),
        rt: tokio::runtime::Handle::current(),
        materialized: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };

    let mut formats = vec![ClipboardFormat::PlainText, ClipboardFormat::DeviceList];
    let has_dirs = payload.snapshot().iter().any(|entry| entry.is_dir);
    #[cfg(target_os = "macos")]
    {
        // Finder 只接受已物化的路径。树触顶时仅保留内存格式。
        let mut tree_fault = None;
        if has_dirs {
            if let Err(err) = expand_tree(state, &payload, req.generation).await {
                tree_fault = crate::ipc_map::tree_fault_of(&err);
                if tree_fault.is_none() {
                    return Err(err.into());
                }
            }
        }
        if tree_fault.is_none() {
            crate::vfiles::materialize::materialize(&payload).await?;
            formats.push(ClipboardFormat::HostFileUrls);
        }
        Ok(Prepared {
            payload,
            formats,
            expanding: false,
            tree_fault,
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        formats.push(ClipboardFormat::PreferredDropEffect);
        if crate::vfiles::materialize::should_write_direct(&payload.snapshot()) {
            crate::vfiles::materialize::materialize(&payload).await?;
            formats.push(ClipboardFormat::FileDrop);
        } else {
            formats.push(ClipboardFormat::FileGroupDescriptor);
            formats.push(ClipboardFormat::FileContents);
        }
        Ok(Prepared {
            payload,
            formats,
            expanding: has_dirs,
            tree_fault: None,
        })
    }
}

#[cfg(any(windows, target_os = "macos"))]
async fn expand_tree(
    state: &AppState,
    payload: &VFilePayload,
    generation: u64,
) -> Result<(), FileError> {
    let remotes: Vec<_> = payload
        .snapshot()
        .into_iter()
        .map(|item| item.remote)
        .collect();
    let tree = state
        .services
        .browser
        .list_tree(
            &payload.serial,
            &remotes,
            generation,
            state.shared.root_cancel.child_token(),
        )
        .await?;
    let items = crate::vfiles::host_tree(tree);
    if items.is_empty() {
        return Err(FileError::EmptyTree(
            remotes.first().cloned().unwrap_or_default(),
        ));
    }
    payload.replace_items(items);
    Ok(())
}

#[cfg(windows)]
fn expand_on_owner(
    payload: VFilePayload,
    generation: u64,
    mut formats: Vec<ClipboardFormat>,
    ready: tokio::sync::oneshot::Sender<bool>,
) {
    tokio::spawn(async move {
        use tauri::Emitter;
        let state = payload.app.state::<AppState>();
        let result = expand_tree(&state, &payload, generation).await;
        let _ = ready.send(result.is_ok());
        let current = state
            .lock_clipboard_owner()
            .as_ref()
            .filter(|owner| Arc::ptr_eq(&owner.payload.items, &payload.items))
            .map(|owner| Arc::clone(&owner.files_enabled));
        if let Some(enabled) = current {
            if let Err(err) = &result {
                tracing::warn!(error = %err, "剪贴板目录展开失败");
                enabled.store(false, std::sync::atomic::Ordering::Release);
                formats.retain(|f| {
                    matches!(f, ClipboardFormat::PlainText | ClipboardFormat::DeviceList)
                });
            }
            let _ = payload.app.emit(
                "clipboard/ready",
                ClipboardWriteResult {
                    formats,
                    expanding: false,
                    tree_fault: result
                        .err()
                        .as_ref()
                        .and_then(crate::ipc_map::tree_fault_of),
                },
            );
        }
    });
}

/// `ClipboardItem` → `DragOutItem`（`drag_roots` 的入参）。
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn to_tree_items(items: &[ClipboardItem]) -> Vec<yohu_protocol::DragOutItem> {
    items
        .iter()
        .map(|item| yohu_protocol::DragOutItem {
            remote: item.remote.clone(),
            is_dir: matches!(item.kind, yohu_protocol::EntryKind::Dir),
            size: item.size,
        })
        .collect()
}

/// 私有格式与进程内选择取自同一份清单。
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn device_source(
    serial: &str,
    generation: u64,
    mode: ClipboardMode,
    items: &[ClipboardItem],
) -> yohu_protocol::ClipboardDeviceSource {
    yohu_protocol::ClipboardDeviceSource {
        serial: serial.to_string(),
        generation,
        cut: matches!(mode, ClipboardMode::Cut),
        items: items.to_vec(),
    }
}

/// `PlainText` 内容：每行一条设备绝对路径（与旧 `copyRemotePaths` 一致）。
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn plain_text_of(items: &[ClipboardItem]) -> String {
    let mut out = String::new();
    for item in items {
        out.push_str(&item.remote);
        out.push('\n');
    }
    out
}

/// 写系统剪贴板。平台层只搬字节，判定在 [`model`]。
pub(crate) async fn write(
    app: &AppHandle,
    state: &AppState,
    req: ClipboardWriteRequest,
) -> Result<ClipboardWriteResult, ClipboardError> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        let Prepared {
            payload,
            formats,
            expanding,
            tree_fault,
        } = prepare(app, state, &req).await?;
        let text = plain_text_of(&req.items);
        let source = device_source(&req.serial, req.generation, req.mode, &req.items);
        let device_json = serde_json::to_string(&source).map_err(|_| ClipboardError::Host)?;
        #[cfg(windows)]
        let direct = formats.contains(&ClipboardFormat::FileDrop);
        #[cfg(windows)]
        let (tree_tx, tree_rx) = tokio::sync::oneshot::channel();
        #[cfg(windows)]
        let tree_payload = expanding.then(|| payload.clone());
        #[cfg(target_os = "macos")]
        let payload = formats
            .contains(&ClipboardFormat::HostFileUrls)
            .then_some(payload);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            let install = || -> Result<(), ClipboardError> {
                #[cfg(windows)]
                let files_enabled = Arc::new(std::sync::atomic::AtomicBool::new(true));
                #[cfg(windows)]
                win::set_clipboard(
                    payload.clone(),
                    text,
                    device_json,
                    direct,
                    files_enabled.clone(),
                )?;
                #[cfg(target_os = "macos")]
                let change_count = macos::set_clipboard(payload, text, device_json)?;
                let owner = ClipboardOwner {
                    #[cfg(windows)]
                    payload,
                    #[cfg(windows)]
                    tree_ready: expanding.then_some(tree_rx),
                    #[cfg(windows)]
                    files_enabled,
                    #[cfg(target_os = "macos")]
                    change_count,
                    selection: Arc::new(Selection::new(source)),
                };
                let state = handle.state::<AppState>();
                let previous = state.lock_clipboard_owner().replace(owner);
                #[cfg(windows)]
                if let Some(previous) = previous {
                    previous
                        .files_enabled
                        .store(false, std::sync::atomic::Ordering::Release);
                    previous.payload.clear_session_dir();
                }
                #[cfg(target_os = "macos")]
                drop(previous);
                Ok(())
            };
            let _ = tx.send(install());
        })
        .map_err(|_| ClipboardError::Host)?;
        rx.await.map_err(|_| ClipboardError::Host)??;
        #[cfg(windows)]
        if let Some(payload) = tree_payload {
            expand_on_owner(payload, req.generation, formats.clone(), tree_tx);
        }
        Ok(ClipboardWriteResult {
            formats,
            expanding,
            tree_fault,
        })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, state, req);
        Err(ClipboardError::Unsupported)
    }
}

/// 读取与登记使用同一主线程，解决回执迟到与新复制交错的问题。
async fn read_files(app: &AppHandle, reserve_cut: bool) -> Result<FileSnapshot, ClipboardError> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            #[cfg(windows)]
            let result = win::read_clipboard();
            #[cfg(target_os = "macos")]
            let result = macos::read_clipboard();
            let result = result.and_then(|snapshot| {
                let state = handle.state::<AppState>();
                // OLE 可能重入主线程，平台判断不能占用状态锁。
                #[cfg(windows)]
                let current = snapshot.device.is_some() && win::is_current();
                #[cfg(windows)]
                let selection = state
                    .lock_clipboard_owner()
                    .as_ref()
                    .filter(|_| current)
                    .map(|owner| Arc::clone(&owner.selection));
                #[cfg(target_os = "macos")]
                let selection = state
                    .lock_clipboard_owner()
                    .as_ref()
                    .map(|owner| (owner.change_count, Arc::clone(&owner.selection)))
                    .filter(|(count, _)| macos::is_current(*count))
                    .map(|(_, selection)| selection);
                checked_snapshot(snapshot, selection.as_ref(), reserve_cut)
            });
            let _ = tx.send(result);
        })
        .map_err(|_| ClipboardError::Host)?;
        rx.await.map_err(|_| ClipboardError::Host)?
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, reserve_cut);
        Err(ClipboardError::Unsupported)
    }
}

pub(crate) async fn read(app: &AppHandle) -> Result<ClipboardSnapshot, ClipboardError> {
    Ok(read_files(app, false).await?.snapshot)
}

pub(crate) async fn read_for_paste(app: &AppHandle) -> Result<FileSnapshot, ClipboardError> {
    read_files(app, true).await
}

/// 写系统剪贴板的纯文本（投屏文本同步用）。
///
/// **新函数**：既有 `win::set_clipboard` 只收 `VFilePayload`，纯文本仅作为附带格式。
pub(crate) async fn write_text(app: &AppHandle, text: &str) -> Result<(), ClipboardError> {
    let owned = text.to_string();
    #[cfg(any(windows, target_os = "macos"))]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            #[cfg(windows)]
            let result = win::write_text(&owned);
            #[cfg(target_os = "macos")]
            let result = macos::write_text(&owned);
            let _ = tx.send(result);
        })
        .map_err(|_| ClipboardError::Host)?;
        rx.await.map_err(|_| ClipboardError::Host)?
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, owned);
        Err(ClipboardError::Unsupported)
    }
}

#[cfg(windows)]
async fn render_before_exit(
    timeout: std::time::Duration,
    render: impl std::future::Future<Output = Result<(), FileError>>,
) -> bool {
    match tokio::time::timeout(timeout, render).await {
        Ok(Ok(())) => true,
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "剪贴板退出物化失败");
            false
        }
        Err(_) => false,
    }
}

/// 退出提交（ADR-v6-051 §5.3，UDMF 规范要求）。
///
/// 3s 预算：超时放弃渲染，只留 `PlainText` + `DeviceList`（纯内存），并记日志。
/// 异常退出（panic / 强杀）按规范无法同步。
pub(crate) fn commit_on_exit(state: &AppState) {
    let Some(owner) = state.lock_clipboard_owner().take() else {
        return;
    };
    #[cfg(windows)]
    {
        let still_ours = win::is_current();
        if !still_ours {
            // 剪贴板已被别的应用替换：什么都不做，清会话目录即可。
            owner.payload.clear_session_dir();
            return;
        }
        let mut owner = owner;
        let tree_ready = owner.tree_ready.take();
        let materialized = owner.payload.is_materialized()
            || tauri::async_runtime::block_on(render_before_exit(
                crate::limits::CLIPBOARD_EXIT_RENDER,
                async {
                    if let Some(tree) = tree_ready {
                        if !tree.await.unwrap_or(false) {
                            return Err(FileError::EmptyTree(
                                owner
                                    .payload
                                    .snapshot()
                                    .first()
                                    .map(|entry| entry.remote.clone())
                                    .unwrap_or_default(),
                            ));
                        }
                    }
                    crate::vfiles::materialize::materialize(&owner.payload).await
                },
            ));
        // 等待 ADB 期间系统剪贴板可能已易主，不得提交别的应用的对象。
        if !win::is_current() {
            owner.payload.clear_session_dir();
            return;
        }
        let result = if materialized {
            win::commit_materialized(&owner)
        } else {
            state
                .services
                .app_log
                .error("clipboard_exit_partial: 退出物化失败或超时，仅保留文本与私有格式");
            win::commit_text_only(&owner)
        };
        if result.is_err() {
            state
                .services
                .app_log
                .error("clipboard_exit_partial: 退出提交失败");
        }
    }
    #[cfg(target_os = "macos")]
    {
        // macOS 写剪贴板时已物化，`NSPasteboard` 持有真路径。
        // 会话目录跨退出保留到下次启动 `cleanup_stale`，否则 Finder 粘出会拿到已删除路径。
        let _ = &owner;
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = owner;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[tokio::test]
    async fn exit_materialization_handles_success_failure_and_pending_io() {
        let budget = std::time::Duration::from_millis(20);
        assert!(render_before_exit(budget, async { Ok(()) }).await);
        assert!(!render_before_exit(budget, async { Err(FileError::ProgressJoin) }).await);
        assert!(!render_before_exit(budget, std::future::pending()).await);
    }
    use yohu_protocol::EntryKind;

    fn item(remote: &str) -> ClipboardItem {
        ClipboardItem {
            remote: remote.into(),
            name: remote.rsplit('/').next().unwrap_or(remote).into(),
            kind: EntryKind::File,
            size: 1,
        }
    }

    #[test]
    fn plain_text_is_one_path_per_line() {
        let text = plain_text_of(&[item("/sdcard/a.txt"), item("/sdcard/DCIM/b")]);
        assert_eq!(text, "/sdcard/a.txt\n/sdcard/DCIM/b\n");
    }

    #[test]
    fn device_list_json_roundtrips_and_carries_cut() {
        let json = serde_json::to_string(&device_source(
            "S1",
            7,
            ClipboardMode::Cut,
            &[item("/sdcard/a.txt")],
        ))
        .unwrap();
        let back: yohu_protocol::ClipboardDeviceSource = serde_json::from_str(&json).unwrap();
        assert_eq!(back.serial, "S1");
        assert_eq!(back.generation, 7);
        assert!(back.cut);
        assert_eq!(back.items.len(), 1);
    }

    #[test]
    fn copy_mode_is_not_cut() {
        let json = serde_json::to_string(&device_source(
            "S1",
            1,
            ClipboardMode::Copy,
            &[item("/sdcard/a")],
        ))
        .unwrap();
        let back: yohu_protocol::ClipboardDeviceSource = serde_json::from_str(&json).unwrap();
        assert!(!back.cut);
    }

    /// macOS 平台层的源码契约（ADR-v6-051 §7）。
    ///
    /// `macos.rs` 在 Windows 上被 `#[cfg(target_os = "macos")]` 整体排除，
    /// 它的测试跑不到。这几条断言放在这里，任何平台都能挡住回退：
    /// - 文件必须走 `writeObjects:`（`public.file-url` 的 plist 是**单个** NSURL，
    ///   用 `setPropertyList_forType` 塞数组 Finder 不认，粘出来没有文件）；
    /// - 读侧必须与写侧对称（`readObjectsForClasses:options:`）；
    /// - 文本与私有格式仍走各自的 setter。
    mod macos_contract {
        /// 生产代码，已剥掉注释与文档（注释里会提到被禁用的 API 名字）。
        fn production() -> String {
            let src = include_str!("macos.rs");
            let head = src
                .split_once("mod tests")
                .map(|(head, _)| head)
                .unwrap_or(src);
            head.lines()
                .filter(|line| {
                    let t = line.trim_start();
                    !t.starts_with("//")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        #[test]
        fn files_are_written_with_write_objects() {
            let src = production();
            assert!(src.contains("writeObjects"));
            assert!(
                !src.contains("setPropertyList_forType"),
                "文件写入不得退回 setPropertyList_forType（Finder 不认数组）"
            );
        }

        #[test]
        fn files_are_read_symmetrically() {
            let src = production();
            assert!(src.contains("readObjectsForClasses_options"));
            assert!(
                !src.contains("propertyListForType"),
                "读文件不得用 propertyListForType（与 writeObjects 不对称）"
            );
        }

        #[test]
        fn text_and_private_formats_keep_their_setters() {
            let src = production();
            assert!(src.contains("setString_forType"));
            assert!(src.contains("setData_forType"));
        }

        #[test]
        fn urls_are_nsurl_objects_not_plists() {
            // `NSURL` 是 `NSPasteboardWriting` 的实现者；写文件前必须建出 NSURL。
            let src = production();
            assert!(src.contains("NSURL::fileURLWithPath"));
            assert!(src.contains("ProtocolObject"));
        }
    }

    #[test]
    fn tree_items_map_dir_kind() {
        let dir = ClipboardItem {
            remote: "/sdcard/DCIM".into(),
            name: "DCIM".into(),
            kind: EntryKind::Dir,
            size: 0,
        };
        let mapped = to_tree_items(&[item("/sdcard/a"), dir]);
        assert!(!mapped[0].is_dir);
        assert!(mapped[1].is_dir);
    }

    /// 文本读写的平台契约（ADR-v6-052 §8.5）。
    ///
    /// 真机往返属 `verify-v6-full` 的活体项；这里锁住「一个 OS 剪贴板、两套机制」的结构：
    /// 文件走 `OleSetClipboard`（延迟渲染），文本走 `OpenClipboard` + `SetClipboardData`，
    /// 两者必须共用同一把 `ensure_ole` / `with_clipboard`，否则会互相破坏。
    mod text_contract {
        fn win_src() -> String {
            let src = include_str!("win.rs");
            let head = src
                .split_once("mod tests")
                .map(|(head, _)| head)
                .unwrap_or(src);
            head.lines()
                .filter(|line| {
                    let t = line.trim_start();
                    !t.starts_with("//")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        #[test]
        fn text_write_uses_open_clipboard_and_set_clipboard_data() {
            let src = win_src();
            assert!(src.contains("OpenClipboard"), "文本写必须开剪贴板");
            assert!(
                src.contains("EmptyClipboard"),
                "写前必须清空，否则残留旧格式"
            );
            assert!(
                src.contains("SetClipboardData"),
                "文本写必须用 SetClipboardData"
            );
            assert!(
                src.contains("GlobalAlloc"),
                "HGLOBAL 是 CF_UNICODETEXT 的载体"
            );
        }

        #[test]
        fn text_read_shares_the_same_ole_gate() {
            let src = win_src();
            assert!(
                src.contains("ensure_ole"),
                "文本读必须与文件写共用 OLE 闸门"
            );
            assert!(
                src.contains("with_clipboard"),
                "文本读必须与文件写共用开/关剪贴板"
            );
        }

        #[test]
        fn unsupported_platform_reports_a_typed_error() {
            // 非 Windows/macOS 走 `Unsupported`（Linux 系统剪贴板另立 ADR）。
            let src = include_str!("mod.rs");
            let head = src
                .split_once("mod tests")
                .map(|(head, _)| head)
                .unwrap_or(src);
            assert!(head.contains("ClipboardError::Unsupported"));
        }
    }
}
