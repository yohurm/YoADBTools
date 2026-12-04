//! 文件页剪贴板 wire 类型（ADR-v6-051）。
//!
//! 一条载荷、两种通道：系统格式（壳写平台剪贴板）与应用私有格式 `DeviceList`。
//! 本模块只放数据结构，零 IO。冲突策略的唯一主人是设置 `files_paste_conflict`，
//! 所以 `ClipboardPasteRequest` 不收它；`cp` 不碰浏览槽位，所以也不收 `generation`。

use serde::{Deserialize, Serialize};

use crate::settings::PasteConflict;
use crate::transfer::{EntryKind, TransferFault};

/// 一次复制/剪切的一条。清单里已有这些字段，不再 ls。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardItem {
    /// 设备绝对路径。
    pub remote: String,
    /// 末段名。私有格式与 `PlainText` 都用它，避免壳再切一次路径。
    pub name: String,
    pub kind: EntryKind,
    /// 文件字节数；目录为 0。
    pub size: u64,
}

/// 复制还是剪切。剪切只在应用内生效（跨应用不删设备源）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardMode {
    Copy,
    Cut,
}

/// `clipboard.write` 请求。`generation` 服务目录描述符树（`list_tree` 走浏览会话）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipboardWriteRequest {
    pub serial: String,
    pub generation: u64,
    pub mode: ClipboardMode,
    pub items: Vec<ClipboardItem>,
}

/// 本次写进剪贴板的格式。原样报给 UI，壳不解释。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardFormat {
    /// `DROPEFFECT_COPY`。Explorer 据此判「粘贴」可用。
    PreferredDropEffect,
    /// `FILEDESCRIPTORW[]`。
    FileGroupDescriptor,
    /// 按 `lindex` 延迟渲染的内容。
    FileContents,
    /// macOS 文件 URL。
    HostFileUrls,
    /// `CF_HDROP`（全部已物化的小选择）。
    FileDrop,
    /// 每行一条设备绝对路径。
    PlainText,
    /// 应用私有格式 `YohuDeviceFiles`。
    DeviceList,
}

/// `clipboard.write` 结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipboardWriteResult {
    pub formats: Vec<ClipboardFormat>,
    /// 目录描述符树仍在后台展开。
    pub expanding: bool,
    /// 树触顶。只丢系统文件格式，私有格式照写。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree_fault: Option<TransferFault>,
}

/// 私有格式载荷。应用内粘贴只认这一份，从不枚举目录。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipboardDeviceSource {
    pub serial: String,
    pub generation: u64,
    pub cut: bool,
    pub items: Vec<ClipboardItem>,
}

/// `clipboard.read` 结果：只元数据，不回字节。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipboardSnapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<ClipboardDeviceSource>,
    /// 本机绝对路径（`CF_HDROP` / `NSPasteboardTypeFileURL`）。
    #[serde(default)]
    pub host_paths: Vec<String>,
    /// 纯文本原文。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl ClipboardSnapshot {
    /// 三种来源都没有内容。
    pub fn is_empty(&self) -> bool {
        self.device.is_none() && self.host_paths.is_empty() && self.text.is_none()
    }
}

/// `clipboard.paste` 请求。冲突策略与 `generation` 都不在这里。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipboardPasteRequest {
    pub serial: String,
    /// 落点目录（设备绝对路径）。
    pub dest_dir: String,
}

/// 粘贴路由。壳按「私有格式 > 本机文件 > 文本」判定，UI 只展示。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteRoute {
    /// 同设备 `cp -R`，零本机字节。
    DeviceCopy,
    /// 同设备 `mv`。
    DeviceMove,
    /// 跨设备：先全 pull 到 `cache/clipboard/<job>/`，再全 push。
    HostRelay,
    /// 剪贴板是本机文件：逐条 `files.push`。
    HostPush,
    /// 三种来源都没有可用内容。不建作业。
    Empty,
}

/// `clipboard.paste` 立刻回执。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardPasteTicket {
    pub job_id: u32,
    pub route: PasteRoute,
    /// 计划处理条数（`Empty` 为 0）。
    pub planned: u32,
}

/// 一条被跳过的条目。`skip` 策略下才有。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PasteSkip {
    pub name: String,
    pub fault: TransferFault,
}

/// 粘贴状态。与 `TransferState` 同构，但不带字节（`cp -R` 没有进度）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteState {
    Running,
    Done,
    Failed,
    Cancelled,
}

/// `clipboard/paste` 事件负载。终态必达。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PasteProgress {
    pub job_id: u32,
    pub state: PasteState,
    pub done: u32,
    pub planned: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<PasteSkip>,
}

/// 设备内复制还是移动（ADR-v6-051 §7.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyMode {
    /// `cp -R`。
    Copy,
    /// `mv`（剪切后应用内粘贴）。
    Move,
}

/// `FileMutator::copy_batch` 的入参。冲突策略来自设置，不来自 UI。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopySpec {
    pub serial: String,
    /// 源条目（设备绝对路径）。
    pub sources: Vec<String>,
    /// 落点目录（设备绝对路径）。
    pub dest_dir: String,
    pub mode: CopyMode,
    pub conflict: PasteConflict,
}

/// `copy_batch` 结果。单条失败不中断整批。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CopyOutcome {
    /// 成功落点（设备绝对路径；改名策略下是实际使用的名字）。
    #[serde(default)]
    pub copied: Vec<String>,
    /// `skip` 策略跳过的条目：`(源, 原因)`。
    #[serde(default)]
    pub skipped: Vec<(String, TransferFault)>,
    /// 其它失败：`(源, 原因)`。
    #[serde(default)]
    pub failed: Vec<(String, TransferFault)>,
}

impl CopyOutcome {
    pub fn is_clean(&self) -> bool {
        self.skipped.is_empty() && self.failed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(remote: &str, kind: EntryKind, size: u64) -> ClipboardItem {
        let name = remote.rsplit('/').next().unwrap_or(remote).to_string();
        ClipboardItem {
            remote: remote.into(),
            name,
            kind,
            size,
        }
    }

    #[test]
    fn write_request_is_snake_case_and_needs_generation() {
        let json = r#"{"serial":"S","generation":7,"mode":"cut","items":[{"remote":"/sdcard/a.txt","name":"a.txt","kind":"file","size":3}]}"#;
        let parsed: ClipboardWriteRequest = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.serial, "S");
        assert_eq!(parsed.generation, 7);
        assert_eq!(parsed.mode, ClipboardMode::Cut);
        assert_eq!(parsed.items[0].kind, EntryKind::File);

        let missing = r#"{"serial":"S","mode":"copy","items":[]}"#;
        assert!(serde_json::from_str::<ClipboardWriteRequest>(missing).is_err());
    }

    #[test]
    fn paste_request_carries_no_conflict_or_generation() {
        let json = r#"{"serial":"S","dest_dir":"/sdcard/DCIM"}"#;
        let parsed: ClipboardPasteRequest = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.dest_dir, "/sdcard/DCIM");

        let with_extra = r#"{"serial":"S","dest_dir":"/sdcard","conflict":"skip","generation":3}"#;
        let loose: ClipboardPasteRequest = serde_json::from_str(with_extra).unwrap();
        assert_eq!(loose.dest_dir, "/sdcard");

        let value = serde_json::to_value(&parsed).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 2, "只 serial + dest_dir");
        assert!(value.get("conflict").is_none());
        assert!(value.get("generation").is_none());
    }

    #[test]
    fn write_result_omits_absent_tree_fault() {
        let ok = ClipboardWriteResult {
            formats: vec![ClipboardFormat::PlainText, ClipboardFormat::DeviceList],
            expanding: false,
            tree_fault: None,
        };
        let value = serde_json::to_value(&ok).unwrap();
        assert!(value.get("tree_fault").is_none());
        assert_eq!(value["formats"][0], "plain_text");
        assert_eq!(value["formats"][1], "device_list");

        let limited = ClipboardWriteResult {
            formats: vec![ClipboardFormat::DeviceList],
            expanding: false,
            tree_fault: Some(TransferFault::TreeLimit { limit: 4096 }),
        };
        let value = serde_json::to_value(&limited).unwrap();
        assert_eq!(value["tree_fault"]["kind"], "tree_limit");
        assert_eq!(value["tree_fault"]["limit"], 4096);
    }

    #[test]
    fn snapshot_defaults_to_empty() {
        let snapshot: ClipboardSnapshot = serde_json::from_str("{}").unwrap();
        assert!(snapshot.is_empty());
        assert!(snapshot.device.is_none());
        assert!(snapshot.host_paths.is_empty());
        assert!(snapshot.text.is_none());

        let text: ClipboardSnapshot = serde_json::from_str(r#"{"text":"hello"}"#).unwrap();
        assert!(!text.is_empty());

        let paths: ClipboardSnapshot =
            serde_json::from_str(r#"{"host_paths":["C:/a.txt"]}"#).unwrap();
        assert!(!paths.is_empty());
        assert_eq!(paths.host_paths.len(), 1);
    }

    #[test]
    fn device_source_roundtrips_cut_flag() {
        let source = ClipboardDeviceSource {
            serial: "S1".into(),
            generation: 4,
            cut: true,
            items: vec![item("/sdcard/DCIM", EntryKind::Dir, 0)],
        };
        let json = serde_json::to_string(&source).unwrap();
        let back: ClipboardDeviceSource = serde_json::from_str(&json).unwrap();
        assert_eq!(back, source);
        assert!(back.cut);
        assert_eq!(back.items[0].name, "DCIM");
        assert_eq!(back.items[0].size, 0);
    }

    #[test]
    fn paste_progress_is_snake_case_and_skips_are_omitted_when_empty() {
        let running = PasteProgress {
            job_id: 3,
            state: PasteState::Running,
            done: 1,
            planned: 4,
            skipped: Vec::new(),
        };
        let value = serde_json::to_value(&running).unwrap();
        assert_eq!(value["state"], "running");
        assert!(value.get("skipped").is_none());

        let failed = PasteProgress {
            job_id: 3,
            state: PasteState::Failed,
            done: 1,
            planned: 4,
            skipped: vec![PasteSkip {
                name: "a.txt".into(),
                fault: TransferFault::AlreadyExists {
                    path: "/sdcard/a.txt".into(),
                },
            }],
        };
        let value = serde_json::to_value(&failed).unwrap();
        assert_eq!(value["skipped"][0]["name"], "a.txt");
        assert_eq!(value["skipped"][0]["fault"]["kind"], "already_exists");
    }

    #[test]
    fn routes_and_ticket_are_lowercase() {
        for (route, text) in [
            (PasteRoute::DeviceCopy, "device_copy"),
            (PasteRoute::DeviceMove, "device_move"),
            (PasteRoute::HostRelay, "host_relay"),
            (PasteRoute::HostPush, "host_push"),
            (PasteRoute::Empty, "empty"),
        ] {
            assert_eq!(serde_json::to_value(route).unwrap(), text);
        }
        let ticket = ClipboardPasteTicket {
            job_id: 9,
            route: PasteRoute::Empty,
            planned: 0,
        };
        let value = serde_json::to_value(ticket).unwrap();
        assert_eq!(value["route"], "empty");
        assert_eq!(value["planned"], 0);
    }

    #[test]
    fn every_format_has_a_wire_name() {
        let all = [
            ClipboardFormat::PreferredDropEffect,
            ClipboardFormat::FileGroupDescriptor,
            ClipboardFormat::FileContents,
            ClipboardFormat::HostFileUrls,
            ClipboardFormat::FileDrop,
            ClipboardFormat::PlainText,
            ClipboardFormat::DeviceList,
        ];
        let names: Vec<String> = all
            .iter()
            .map(|f| {
                serde_json::to_value(f)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(
            names,
            vec![
                "preferred_drop_effect",
                "file_group_descriptor",
                "file_contents",
                "host_file_urls",
                "file_drop",
                "plain_text",
                "device_list",
            ]
        );
    }
}
