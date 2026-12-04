//! 文件页剪贴板编排（ADR-v6-051）。
//!
//! 分层：
//! - [`model`] 平台无关：格式优先级、路由、文本→远端路径（纯函数）
//! - [`win`] / [`macos`] 平台剪贴板 API（OLE / `NSPasteboard`）
//!
//! 本文件只做编排：写哪种格式、走哪条路由、何时提交。OLE / ObjC 只在
//! `app/yohu-adbtools`，不进 core、不进 `commands/*` 业务分支、不进 Solid。

#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub(crate) mod model;
#[cfg(windows)]
pub(crate) mod win;

use std::sync::Arc;

use tauri::AppHandle;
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
    #[error("剪贴板操作失败")]
    Host,
    /// 文本超出协议上限，已按 UTF-8 边界截断。
    #[error("文本超出上限，已截断到 {kept_bytes} 字节")]
    TooLong { kept_bytes: usize },
}

/// 写入后返回给调用方的落点信息（壳内部）。
pub(crate) struct WriteOutcome {
    pub result: ClipboardWriteResult,
    /// 剪贴板对象持有者（Windows 需要保活；其它平台 `None`）。
    pub owner: Option<ClipboardOwner>,
}

/// 剪贴板对象持有者。
///
/// **不持 COM 接口**：`IDataObject` 不是 `Send`，而 `AppState` 要求 `Send + Sync`。
/// 这里只存载荷 + 接口指针（`usize`）；需要接口时在主线程用
/// [`win::object_from_raw`] 重建（OLE 自己也持有引用，对象不会提前消失）。
#[cfg(windows)]
pub(crate) struct ClipboardOwner {
    pub payload: VFilePayload,
    /// `IDataObject` 的原始指针（`Arc<VirtualFiles>` 的 COM 身份）。
    pub raw: usize,
}

#[cfg(not(windows))]
pub(crate) struct ClipboardOwner {
    /// macOS 已物化到会话目录，退出后仍需保留给 Finder。
    pub session_dir: std::path::PathBuf,
}

/// `ClipboardOwner` 只需 `Send + Sync` 的字段。
#[cfg(windows)]
unsafe impl Send for ClipboardOwner {}
#[cfg(windows)]
unsafe impl Sync for ClipboardOwner {}

/// 一次复制的会话目录 + 载荷。
pub(crate) struct Prepared {
    pub payload: VFilePayload,
    pub formats: Vec<ClipboardFormat>,
    pub expanding: bool,
    pub tree_fault: Option<yohu_protocol::TransferFault>,
}

/// 准备载荷：`drag_roots` → 会话目录 → 直写判据 → 描述符树（按需后台展开）。
pub(crate) async fn prepare(
    app: &AppHandle,
    state: &AppState,
    req: &ClipboardWriteRequest,
) -> Result<Prepared, ClipboardError> {
    if req.items.is_empty() {
        return Err(ClipboardError::Empty);
    }
    // SafetyRoot 复核（与拖出同一把）。UI 传来的 remote 一律当不可信。
    let roots = state.browser.drag_roots(&to_tree_items(&req.items))?;
    if roots.is_empty() {
        return Err(ClipboardError::Empty);
    }

    let root = state.paths.clipboard_dir();
    std::fs::create_dir_all(&root).map_err(|_| FileError::Local(root.display().to_string()))?;
    let session_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let session_dir = root.join(format!("{session_id}"));
    std::fs::create_dir_all(&session_dir)
        .map_err(|_| FileError::Local(session_dir.display().to_string()))?;

    let payload = VFilePayload {
        items: Arc::new(std::sync::Mutex::new(roots)),
        serial: req.serial.clone(),
        session_dir,
        app: app.clone(),
        rt: tokio::runtime::Handle::current(),
        materialized: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };

    // 直写判据（§5.4）：小选择立刻物化，不进延迟路径。
    let direct = crate::vfiles::materialize::should_write_direct(&payload.snapshot());
    let mut formats = vec![
        ClipboardFormat::PreferredDropEffect,
        ClipboardFormat::PlainText,
        ClipboardFormat::DeviceList,
    ];
    if direct {
        crate::vfiles::materialize::materialize(&payload)
            .await
            .map_err(ClipboardError::Files)?;
        formats.push(ClipboardFormat::FileDrop);
    } else {
        formats.push(ClipboardFormat::FileGroupDescriptor);
        formats.push(ClipboardFormat::FileContents);
    }

    // 目录树后台展开（与拖出同一取舍）。触顶只丢系统文件格式，私有格式照写。
    let mut expanding = false;
    // 触顶在后台发现：`ClipboardWriteResult` 先回 `tree_fault: None` + `expanding: true`，
    // 展开结束（成功或触顶）再发 `clipboard/ready`（§5.2 / §8.2）。
    let tree_fault = None;
    if !direct && payload.snapshot().iter().any(|entry| entry.is_dir) {
        expanding = true;
        let browser = state.browser.clone();
        let serial = payload.serial.clone();
        let generation = req.generation;
        let remotes: Vec<String> = payload
            .snapshot()
            .iter()
            .map(|entry| entry.remote.clone())
            .collect();
        let live = payload.clone();
        let app_ready = app.clone();
        let formats_for_event = formats.clone();
        tokio::spawn(async move {
            use tauri::Emitter;
            let (next, fault) = match browser
                .list_tree(
                    &serial,
                    &remotes,
                    generation,
                    tokio_util::sync::CancellationToken::new(),
                )
                .await
            {
                Ok(tree) => (crate::vfiles::host_tree(tree), None),
                Err(err) => (Vec::new(), crate::ipc_map::tree_fault_of(&err)),
            };
            live.replace_items(next);
            let _ = app_ready.emit(
                "clipboard/ready",
                ClipboardWriteResult {
                    formats: formats_for_event,
                    expanding: false,
                    tree_fault: fault,
                },
            );
        });
    }

    Ok(Prepared {
        payload,
        formats,
        expanding,
        tree_fault,
    })
}

/// `ClipboardItem` → `DragOutItem`（`drag_roots` 的入参）。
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

/// 私有格式载荷 JSON（`DeviceList` Entry 与 `PlainText` 都从这里派生）。
pub(crate) fn device_list_json(
    serial: &str,
    generation: u64,
    mode: ClipboardMode,
    items: &[ClipboardItem],
) -> String {
    let source = yohu_protocol::ClipboardDeviceSource {
        serial: serial.to_string(),
        generation,
        cut: matches!(mode, ClipboardMode::Cut),
        items: items.to_vec(),
    };
    serde_json::to_string(&source).unwrap_or_else(|_| "{}".into())
}

/// `PlainText` 内容：每行一条设备绝对路径（与旧 `copyRemotePaths` 一致）。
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
) -> Result<WriteOutcome, ClipboardError> {
    let prepared = prepare(app, state, &req).await?;
    let formats = prepared.formats.clone();
    let expanding = prepared.expanding;
    let tree_fault = prepared.tree_fault.clone();
    let payload = prepared.payload.clone();
    let text = plain_text_of(&req.items);
    let device_json = device_list_json(&req.serial, req.generation, req.mode, &req.items);
    let direct = formats.contains(&ClipboardFormat::FileDrop);

    #[cfg(windows)]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let result = win::set_clipboard(payload, text, device_json, direct);
            let _ = tx.send(result);
        })
        .map_err(|_| ClipboardError::Host)?;
        let owner = rx.await.map_err(|_| ClipboardError::Host)??;
        Ok(WriteOutcome {
            result: ClipboardWriteResult {
                formats,
                expanding,
                tree_fault,
            },
            owner: Some(owner),
        })
    }
    #[cfg(target_os = "macos")]
    {
        let session_dir = payload.session_dir.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let result = macos::set_clipboard(payload, text, device_json);
            let _ = tx.send(result);
        })
        .map_err(|_| ClipboardError::Host)?;
        rx.await.map_err(|_| ClipboardError::Host)??;
        Ok(WriteOutcome {
            result: ClipboardWriteResult {
                formats,
                expanding,
                tree_fault,
            },
            owner: Some(ClipboardOwner { session_dir }),
        })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (text, device_json, direct, payload);
        Err(ClipboardError::Unsupported)
    }
}

/// 读系统剪贴板（只元数据）。
pub(crate) async fn read(app: &AppHandle) -> Result<ClipboardSnapshot, ClipboardError> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            #[cfg(windows)]
            let result = win::read_clipboard();
            #[cfg(target_os = "macos")]
            let result = macos::read_clipboard();
            let _ = tx.send(result);
        })
        .map_err(|_| ClipboardError::Host)?;
        rx.await.map_err(|_| ClipboardError::Host)?
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = app;
        Err(ClipboardError::Unsupported)
    }
}

/// 读系统剪贴板里的纯文本（投屏文本同步用；不碰文件格式）。
///
/// 与 [`read`] 同一个 owner：`OleSetClipboard`（延迟渲染对象）与 `OpenClipboard`
/// （传统 API）是两套机制共用同一个 OS 全局剪贴板，不能有第二个写者。
pub(crate) async fn read_text(app: &AppHandle) -> Result<Option<String>, ClipboardError> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            #[cfg(windows)]
            let result = win::read_text();
            #[cfg(target_os = "macos")]
            let result = macos::read_text();
            let _ = tx.send(result);
        })
        .map_err(|_| ClipboardError::Host)?;
        rx.await.map_err(|_| ClipboardError::Host)?
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = app;
        Err(ClipboardError::Unsupported)
    }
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

/// 退出提交（ADR-v6-051 §5.3，UDMF 规范要求）。
///
/// 3s 预算：超时放弃渲染，只留 `PlainText` + `DeviceList`（纯内存），并记日志。
/// 异常退出（panic / 强杀）按规范无法同步。
pub(crate) fn commit_on_exit(state: &AppState) {
    let Some(owner) = state.take_clipboard_owner() else {
        return;
    };
    #[cfg(windows)]
    {
        let still_ours = win::is_current(&owner);
        if !still_ours {
            // 剪贴板已被别的应用替换：什么都不做，清会话目录即可。
            owner.payload.clear_session_dir();
            return;
        }
        if owner.payload.is_materialized() {
            // 直写：已全部物化，OLE 持有真路径，flush 即可。
            let _ = win::commit_materialized(&owner);
            return;
        }
        let payload = owner.payload.clone();
        let deadline = std::time::Duration::from_secs(3);
        let rendered = tauri::async_runtime::block_on(async {
            tokio::time::timeout(deadline, async { payload.pull_all_blocking() }).await
        });
        match rendered {
            Ok(Ok(())) => {
                if win::commit_materialized(&owner).is_err() {
                    state
                        .app_log
                        .error("clipboard_exit_partial: 退出提交失败，仅保留文本与私有格式");
                }
            }
            _ => {
                state
                    .app_log
                    .error("clipboard_exit_partial: 退出提交超时，仅保留文本与私有格式");
                let _ = win::commit_text_only(&owner);
            }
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

/// 启动时清残留会话目录（拖出与剪贴板各一个根）。
pub(crate) fn cleanup_stale(clipboard_root: &std::path::Path) {
    if clipboard_root.exists() {
        let _ = std::fs::remove_dir_all(clipboard_root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let json = device_list_json("S1", 7, ClipboardMode::Cut, &[item("/sdcard/a.txt")]);
        let back: yohu_protocol::ClipboardDeviceSource = serde_json::from_str(&json).unwrap();
        assert_eq!(back.serial, "S1");
        assert_eq!(back.generation, 7);
        assert!(back.cut);
        assert_eq!(back.items.len(), 1);
    }

    #[test]
    fn copy_mode_is_not_cut() {
        let json = device_list_json("S1", 1, ClipboardMode::Copy, &[item("/sdcard/a")]);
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
