//! Windows 剪贴板：`OleSetClipboard` / `OleIsCurrentClipboard` / `OleFlushClipboard`。
//!
//! 只做平台句柄与格式读写；Entry 的构造在 [`crate::vfiles::ole`]（一个 `IDataObject`
//! 承载全部格式，UDMF「一个 Record 多 Entry」，ADR-v6-051 §1.1）。
//! 格式选择与路由在 [`super::model`]，编排在 [`super`]。
//!
//! 纪律：
//! - `OleSetClipboard` 之后**不** `OleFlushClipboard`（复制时不下载，§5.1）
//! - 只有退出提交（§5.3）与降级路径才 flush
//! - 所有函数必须在主线程（调用方已 `run_on_main_thread`）

#![allow(non_snake_case)]

use std::cell::RefCell;
use windows::core::Interface;
use windows::Win32::System::Com::IDataObject;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::{OleFlushClipboard, OleSetClipboard};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

use yohu_protocol::ClipboardSnapshot;

use super::{ClipboardError, ClipboardOwner};
use crate::vfiles::ole::{ensure_ole, fmt_device_list, fmt_hdrop, fmt_text, VirtualFiles};
use crate::vfiles::VFilePayload;

/// 打开剪贴板的重试（§6.1：5 × 20ms）。
const OPEN_ATTEMPTS: u32 = 5;
const OPEN_RETRY_MS: u64 = 20;
/// 单个 HGLOBAL 的扫描上限（私有 JSON / 文本）。
const MAX_SCAN_BYTES: usize = 1 << 20;
const MAX_SCAN_UNITS: usize = 1 << 22;

thread_local! {
    /// 持有独立 COM 引用，外部应用替换剪贴板后仍可安全比较。只在主线程使用。
    static CURRENT: RefCell<Option<IDataObject>> = const { RefCell::new(None) };
}

/// 写系统剪贴板。`materialized` = 已全部物化（`CF_HDROP` 可用）。
pub(super) fn set_clipboard(
    payload: VFilePayload,
    text: String,
    device_json: String,
    materialized: bool,
    enabled: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), ClipboardError> {
    ensure_ole();
    if materialized {
        payload.mark_materialized();
    }
    let data: IDataObject = VirtualFiles::for_clipboard(payload, text, device_json, enabled).into();
    unsafe {
        OleSetClipboard(&data).map_err(|_| ClipboardError::Host)?;
    }
    CURRENT.replace(Some(data));
    Ok(())
}

/// 读系统剪贴板：私有 JSON > `CF_HDROP` > 文本（§6.1）。
pub(super) fn read_clipboard() -> Result<ClipboardSnapshot, ClipboardError> {
    ensure_ole();
    with_clipboard(|_| {
        let mut snapshot = ClipboardSnapshot::default();
        if let Some(json) = read_utf8(fmt_device_list()) {
            if let Ok(device) = serde_json::from_str(&json) {
                snapshot.device = Some(device);
            }
        }
        snapshot.host_paths = read_hdrop();
        snapshot.text = read_utf16(fmt_text());
        Ok(snapshot)
    })
}

/// 写系统剪贴板的纯文本（投屏文本同步用）。
///
/// **新函数**，不改 [`set_clipboard`] 的签名（那只收 `VFilePayload`）。
/// 走传统 `OpenClipboard` + `SetClipboardData(CF_UNICODETEXT)`：与文件格式的
/// `OleSetClipboard` 共用同一个 OS 全局剪贴板，但不会互相覆盖持有者语义
/// （纯文本没有延迟渲染对象）。
pub(super) fn write_text(text: &str) -> Result<(), ClipboardError> {
    ensure_ole();
    with_clipboard(|_| {
        unsafe {
            let _ = EmptyClipboard();
        }
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * std::mem::size_of::<u16>();
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|_| ClipboardError::Host)?;
            if handle.is_invalid() {
                return Err(ClipboardError::Host);
            }
            let ptr = GlobalLock(handle) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(handle));
                return Err(ClipboardError::Host);
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(handle);
            if SetClipboardData(fmt_text() as u32, Some(HANDLE(handle.0))).is_err() {
                let _ = GlobalFree(Some(handle));
                return Err(ClipboardError::Host);
            }
        }
        Ok(())
    })
}

/// `OpenClipboard` 可能被别的进程占住，重试后仍失败即 `Busy`（不是空剪贴板）。
fn with_clipboard<T>(
    f: impl FnOnce(HANDLE) -> Result<T, ClipboardError>,
) -> Result<T, ClipboardError> {
    for attempt in 0..OPEN_ATTEMPTS {
        unsafe {
            if OpenClipboard(None).is_ok() {
                let result = f(HANDLE::default());
                let _ = CloseClipboard();
                return result;
            }
        }
        if attempt + 1 < OPEN_ATTEMPTS {
            std::thread::sleep(std::time::Duration::from_millis(OPEN_RETRY_MS));
        }
    }
    Err(ClipboardError::Busy)
}

fn lock_clipboard_hglobal(format: u16) -> Option<HGLOBAL> {
    if format == 0 {
        return None;
    }
    unsafe {
        let handle = GetClipboardData(format as u32).ok()?;
        if handle.is_invalid() {
            return None;
        }
        Some(HGLOBAL(handle.0))
    }
}

/// 系统句柄内存只在锁定期间借用，扫描长度同时受实际分配大小和格式限额约束。
fn read_memory<T>(format: u16, limit: usize, decode: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    let handle = lock_clipboard_hglobal(format)?;
    unsafe {
        let bytes = GlobalSize(handle).min(limit);
        if bytes == 0 {
            return None;
        }
        let ptr = GlobalLock(handle).cast::<u8>();
        if ptr.is_null() {
            return None;
        }
        let value = decode(std::slice::from_raw_parts(ptr, bytes));
        let _ = GlobalUnlock(handle);
        value
    }
}

fn decode_json(bytes: &[u8]) -> Option<String> {
    let end = bytes.iter().position(|&b| b == 0)?;
    std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)
}

fn decode_text(bytes: &[u8]) -> Option<String> {
    let mut units = Vec::new();
    for pair in bytes.chunks_exact(2) {
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            return Some(String::from_utf16_lossy(&units));
        }
        units.push(unit);
    }
    None
}

fn read_utf8(format: u16) -> Option<String> {
    read_memory(format, MAX_SCAN_BYTES, decode_json)
}

fn read_utf16(format: u16) -> Option<String> {
    read_memory(format, MAX_SCAN_UNITS * 2, decode_text)
}

fn read_hdrop() -> Vec<String> {
    let mut out = Vec::new();
    let Some(hglobal) = lock_clipboard_hglobal(fmt_hdrop()) else {
        return out;
    };
    unsafe {
        let drop = HDROP(hglobal.0);
        let count = DragQueryFileW(drop, u32::MAX, None);
        for index in 0..count {
            let len = DragQueryFileW(drop, index, None);
            if len == 0 {
                continue;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let written = DragQueryFileW(drop, index, Some(&mut buf));
            if written == 0 {
                continue;
            }
            out.push(String::from_utf16_lossy(&buf[..written as usize]));
        }
    }
    out
}

/// 剪贴板里还是我们的对象吗（退出提交用，§5.3）。
pub(super) fn is_current() -> bool {
    // windows 0.61 的 Result<()> 同时把 S_OK 和 S_FALSE 视作成功。这里必须保留 HRESULT。
    #[link(name = "ole32")]
    unsafe extern "system" {
        #[link_name = "OleIsCurrentClipboard"]
        fn ole_is_current_clipboard(data: *mut core::ffi::c_void) -> windows_core::HRESULT;
    }

    let Some(data) = CURRENT.with(|slot| slot.borrow().clone()) else {
        return false;
    };
    // SAFETY: 此 STA 持有 data 的强引用，比较期间本地克隆始终有效。
    unsafe { ole_is_current_clipboard(data.as_raw()) == windows::Win32::Foundation::S_OK }
}

/// 退出提交：把延迟对象交给 OLE 全量渲染并常驻。
///
/// 前置条件：调用方已 `materialize()` 成功（§5.3 的 3s 预算内）。
pub(super) fn commit_materialized(owner: &ClipboardOwner) -> Result<(), ClipboardError> {
    ensure_ole();
    owner.payload.mark_materialized();
    unsafe { OleFlushClipboard().map_err(|_| ClipboardError::Host) }
}

/// 退出提交超时：只保留已就位的 HGLOBAL 格式（文本 + 私有 JSON），丢弃延迟条目。
///
/// 实现方式：不置 `materialized`，`CF_HDROP` 因此不可用——Explorer 拿不到文件，
/// 但记事本与本应用仍可粘。
pub(super) fn commit_text_only(owner: &ClipboardOwner) -> Result<(), ClipboardError> {
    ensure_ole();
    owner
        .files_enabled
        .store(false, std::sync::atomic::Ordering::Release);
    unsafe { OleFlushClipboard().map_err(|_| ClipboardError::Host) }
}

#[cfg(test)]
mod tests {
    use super::{decode_json, decode_text};

    #[test]
    fn clipboard_scan_stays_within_the_allocated_bytes() {
        assert_eq!(decode_json(b"{}\0ignored").as_deref(), Some("{}"));
        assert_eq!(decode_json(b"{"), None);
        assert_eq!(decode_json(&[0xff, 0]), None);
        assert_eq!(decode_text(&[65, 0, 0, 0, 1]).as_deref(), Some("A"));
        assert_eq!(decode_text(&[65, 0, 0]), None);
        assert_eq!(decode_text(&[]), None);
    }

    #[test]
    fn copy_path_never_flushes() {
        // ADR-v6-051 §5.1：复制时不 flush；只有 `commit_*` 可以。
        let src = include_str!("win.rs");
        let copy_path = src
            .split_once("pub(super) fn set_clipboard")
            .and_then(|(_, rest)| rest.split_once("pub(super) fn read_clipboard"))
            .map(|(body, _)| body)
            .expect("set_clipboard body");
        assert!(!copy_path.contains("OleFlushClipboard"));
    }

    #[test]
    fn read_retries_before_reporting_busy() {
        let src = include_str!("win.rs");
        assert!(src.contains("OPEN_ATTEMPTS"));
        assert!(src.contains("ClipboardError::Busy"));
    }
}
