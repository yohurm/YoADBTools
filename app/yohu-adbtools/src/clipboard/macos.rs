//! macOS 剪贴板：`NSPasteboard`。v1 先物化再写（Finder 只认真路径）。
//!
//! 与 Windows 的差异：macOS 没有「延迟文件」的等价机制，`NSPasteboardTypeFileURL`
//! 指向的必须是已存在的文件。所以 [`super::prepare`] 在 macOS 侧总会物化
//! （`should_write_direct` 之外再走 `materialize`），退出后 Finder 仍能粘。
//!
//! 正文与路径都不进 JS；这里只搬字节。

#![allow(non_snake_case)]

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, ProtocolObject};
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString, NSURL};

use yohu_protocol::ClipboardSnapshot;

use super::ClipboardError;
use crate::vfiles::VFilePayload;

/// 私有格式 UTI（应用内粘贴）。
pub(super) const DEVICE_LIST_UTI: &str = "com.yohu.devicelist";

/// 写系统剪贴板：文件 URL + 文本 + 私有 JSON。
///
/// 前置条件：调用方已物化（[`super::prepare`] 在 macOS 分支保证）。
pub(super) fn set_clipboard(
    payload: VFilePayload,
    text: String,
    device_json: String,
) -> Result<(), ClipboardError> {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();

    let locals = payload.top_locals();
    let urls: Vec<Retained<NSURL>> = locals
        .iter()
        .map(|path| NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy())))
        .collect();
    // 文件必须走 `writeObjects:`：`public.file-url` 的 plist 是**单个** NSURL，
    // 用 `setPropertyList_forType` 塞数组 Finder 不认（会当成一个怪 plist 而不是文件列表）。
    if !urls.is_empty() {
        let objects: Vec<ProtocolObject<dyn NSPasteboardWriting>> = urls
            .into_iter()
            .map(ProtocolObject::from_retained)
            .collect();
        let array: Retained<NSArray<ProtocolObject<dyn NSPasteboardWriting>>> =
            NSArray::from_retained_slice(&objects);
        pasteboard.writeObjects(&array);
    }

    let text_ns = NSString::from_str(&text);
    unsafe {
        pasteboard.setString_forType(&text_ns, NSPasteboardTypeString);
    }

    // 私有 JSON（`NSData`，UTF-8）。文本与私有格式不冲突：Finder 只认前者里的文件项。
    let uti = NSString::from_str(DEVICE_LIST_UTI);
    let data = NSData::with_bytes(device_json.as_bytes());
    unsafe {
        pasteboard.setData_forType(&data, &uti);
    }
    Ok(())
}

/// 写纯文本（`clipboard::write_text` 的 macOS 落点）。
pub(super) fn write_text(text: &str) -> Result<(), ClipboardError> {
    set_text_only(text.to_string())
}

/// 只写 `NSPasteboardTypeString`。清空原有内容（文件 URL 与文本不同时存在）。
fn set_text_only(text: String) -> Result<(), ClipboardError> {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    let text_ns = NSString::from_str(&text);
    unsafe {
        pasteboard.setString_forType(&text_ns, NSPasteboardTypeString);
    }
    Ok(())
}

/// 读纯文本（`clipboard::read_text` 的 macOS 落点）。只读 `NSPasteboardTypeString`。
pub(super) fn read_text() -> Result<Option<String>, ClipboardError> {
    let pasteboard = NSPasteboard::generalPasteboard();
    Ok(unsafe { pasteboard.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string()))
}

/// 读系统剪贴板：私有 JSON > 文件 URL > 文本。
pub(super) fn read_clipboard() -> Result<ClipboardSnapshot, ClipboardError> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let mut snapshot = ClipboardSnapshot::default();

    let uti = NSString::from_str(DEVICE_LIST_UTI);
    if let Some(data) = unsafe { pasteboard.dataForType(&uti) } {
        let bytes = data.to_vec();
        if let Ok(device) = serde_json::from_slice(&bytes) {
            snapshot.device = Some(device);
        }
    }

    // 文件 URL：与写入对称，走 `readObjectsForClasses:options:`（`propertyListForType`
    // 对 `writeObjects:` 写出的条目不可靠）。
    let classes: [&AnyClass; 1] = [NSURL::class()];
    let class_array = NSArray::from_slice(&classes);
    if let Some(objects) = unsafe { pasteboard.readObjectsForClasses_options(&class_array, None) } {
        for item in objects.iter() {
            if let Some(url) = item.downcast_ref::<NSURL>() {
                if let Some(path) = unsafe { url.path() } {
                    snapshot.host_paths.push(path.to_string());
                }
            }
        }
    }

    if let Some(text) = unsafe { pasteboard.stringForType(NSPasteboardTypeString) } {
        snapshot.text = Some(text.to_string());
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    #[test]
    fn device_list_uti_is_namespaced() {
        assert!(DEVICE_LIST_UTI.starts_with("com.yohu."));
    }

    #[test]
    fn macos_materializes_before_writing() {
        // Finder 只认真路径：写之前必须物化。
        let src = include_str!("macos.rs");
        let set_body = src
            .split_once("pub(super) fn set_clipboard")
            .and_then(|(_, rest)| rest.split_once("pub(super) fn read_clipboard"))
            .map(|(body, _)| body)
            .expect("set_clipboard body");
        assert!(set_body.contains("top_locals"));
    }

    /// 文件必须走 `writeObjects:`（ADR-v6-051 §7 macOS）。
    ///
    /// `public.file-url` 的 plist 是**单个** NSURL；用 `setPropertyList_forType` 塞数组
    /// Finder 不认。这条测试挡的是「看起来能编译、但粘出来没有文件」的静默回退。
    #[test]
    fn files_are_written_with_write_objects_not_a_property_list() {
        let src = include_str!("macos.rs");
        let production = src
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(src);
        assert!(production.contains("writeObjects"));
        assert!(
            !production.contains("setPropertyList_forType"),
            "文件写入不得退回 setPropertyList_forType（Finder 不认数组）"
        );
    }

    /// 读侧与写侧对称：`writeObjects:` 写出的条目要用 `readObjectsForClasses:options:` 读。
    #[test]
    fn files_are_read_with_read_objects_for_classes() {
        let src = include_str!("macos.rs");
        let production = src
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(src);
        assert!(production.contains("readObjectsForClasses_options"));
        assert!(
            !production.contains("propertyListForType"),
            "读文件不得用 propertyListForType（与 writeObjects 不对称）"
        );
    }

    /// 正文与私有格式共存：文本仍走 `setString_forType`。
    #[test]
    fn text_still_uses_string_format() {
        let src = include_str!("macos.rs");
        let production = src
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(src);
        assert!(production.contains("setString_forType"));
        assert!(production.contains("setData_forType"));
    }
}
