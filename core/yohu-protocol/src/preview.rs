//! 文件预览协议。
//!
//! 预览只传元数据、解析后的文本或应用缓存路径。设备原始路径不会直接交给前端资源加载器。

use serde::{Deserialize, Serialize};

/// 文件预览的内容类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewKind {
    Text,
    Image,
    Audio,
    Video,
    Unsupported,
}

/// 文本预览的语义格式。解析仍由组合根调用纯文本引擎完成。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewTextFormat {
    Plain,
    Code,
    Markdown,
    Html,
    Xml,
}

/// 预览任务状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewState {
    Queued,
    Running,
    Ready,
    Unsupported,
    Failed,
    Cancelled,
}

/// 预览失败分类。错误载荷只含稳定分类与必要的数量或设备标识。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreviewFault {
    NotAttached,
    RemoteNotFound,
    NotAFile,
    PermissionDenied,
    TooLarge { limit: u64 },
    Unsupported,
    DeviceOffline { serial: String },
    Timeout,
    Io,
    Cancelled,
    Cache,
    Encoding,
    Internal,
}

/// `files.preview.open` 的请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewRequest {
    pub serial: String,
    pub generation: u64,
    pub path: String,
}

/// 预览任务句柄。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewTicket {
    pub id: u32,
    pub serial: String,
    pub generation: u64,
}

/// 预览任务进度。`id + serial + generation` 是 UI 对账键。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewProgress {
    pub id: u32,
    pub serial: String,
    pub generation: u64,
    pub state: PreviewState,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "preview_kind")]
    pub preview_kind: Option<PreviewKind>,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault: Option<PreviewFault>,
}

/// 预览成功后的描述符。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewDescriptor {
    pub id: u32,
    pub name: String,
    pub kind: PreviewKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_format: Option<PreviewTextFormat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub truncated: bool,
    /// 只允许指向应用自己的预览缓存目录，用于 Tauri asset 协议转换。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_path: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_progress_uses_stable_wire_names() {
        let value = serde_json::to_value(PreviewProgress {
            id: 7,
            serial: "S1".into(),
            generation: 3,
            state: PreviewState::Running,
            preview_kind: Some(PreviewKind::Image),
            bytes: 10,
            total: Some(20),
            fault: None,
        })
        .expect("serialize");
        assert_eq!(value["state"], "running");
        assert_eq!(value["preview_kind"], "image");
        assert_eq!(value["generation"], 3);
    }

    #[test]
    fn descriptor_omits_optional_payloads() {
        let value = serde_json::to_value(PreviewDescriptor {
            id: 1,
            name: "a.png".into(),
            kind: PreviewKind::Image,
            mime: Some("image/png".into()),
            size: 4,
            text_format: None,
            text: None,
            truncated: false,
            asset_path: Some("C:/cache/previews/a".into()),
        })
        .expect("serialize");
        assert!(value.get("text").is_none());
        assert_eq!(value["asset_path"], "C:/cache/previews/a");
    }
}
