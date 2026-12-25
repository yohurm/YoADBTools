use std::sync::Mutex;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use yohu_protocol::{AppEvent, DeviceInfo};

type CatalogWatch = tokio::sync::watch::Receiver<
    Option<Result<Vec<DeviceInfo>, crate::device_catalog::CatalogError>>,
>;

pub(crate) struct AppShared {
    pub event_tx: mpsc::Sender<AppEvent>,
    pub root_cancel: CancellationToken,
    pub last_devices: Mutex<Vec<DeviceInfo>>,
    pub catalog_gate: tokio::sync::Mutex<Option<CatalogWatch>>,
    /// 当前剪贴板对象持有者（ADR-v6-051 §5.1）。新复制替换旧的；退出提交时取走。
    pub clipboard_owner: Mutex<Option<crate::clipboard::ClipboardOwner>>,
}
