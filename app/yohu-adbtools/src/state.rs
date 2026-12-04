//! 应用状态容器：core 服务实例 + 运行期可变状态。
//!
//! 组合根装配在 lib.rs；commands 层只经 State<AppState> 访问，不触碰 Tauri 之外的全局。

use std::sync::{Arc, Mutex};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use yohu_adb::{AdbClient, DeviceStatusHub, ToolResolver};
use yohu_domain::{
    assert_device_online, assert_targets_online, AppLog, CommandLibrary, DeviceSessionError,
};
use yohu_files::{FileBrowser, FileMutator, TransferRunner};
use yohu_logsrv::CaptureService;
use yohu_mirror::MirrorService;
use yohu_protocol::{AppEvent, DeviceInfo};

use crate::browse_runs::BrowseRuns;
use crate::capture_runs::CaptureRuns;
use crate::group_runs::GroupRuns;
use crate::mirror_present::PresentHost;
use crate::mirror_sessions::MirrorSessions;
use crate::paths::AppPaths;
use crate::settings_store::SettingsStore;
use crate::tasks::TaskCenter;
use crate::transfer_runs::TransferRuns;
use crate::update_runs::UpdateRuns;

type CatalogWatch = tokio::sync::watch::Receiver<
    Option<Result<Vec<DeviceInfo>, crate::device_catalog::CatalogError>>,
>;

/// 应用状态（Tauri managed state）。
pub struct AppState {
    pub client: Arc<AdbClient>,
    pub tool: Arc<ToolResolver>,
    pub capture: Arc<CaptureService>,
    pub status: Arc<DeviceStatusHub>,
    pub mirror: Arc<MirrorService>,
    pub present: Arc<PresentHost>,
    pub browser: FileBrowser,
    pub mutator: FileMutator,
    pub transfers: TransferRunner,
    pub settings: SettingsStore,
    pub paths: AppPaths,
    pub app_log: AppLog,
    pub tasks: Arc<TaskCenter>,

    pub event_tx: mpsc::Sender<AppEvent>,
    pub root_cancel: CancellationToken,

    pub last_devices: Mutex<Vec<DeviceInfo>>,
    pub group_runs: GroupRuns,
    pub library: Mutex<CommandLibrary>,
    pub capture_runs: CaptureRuns,
    pub mirror_sessions: MirrorSessions,
    pub transfer_runs: TransferRuns,
    pub update_runs: UpdateRuns,
    pub browse_runs: BrowseRuns,
    pub paste_jobs: crate::paste_runs::PasteJobs,
    pub catalog_gate: tokio::sync::Mutex<Option<CatalogWatch>>,
    /// 进行中的 OpenH264 下载。关掉开关时取走并取消。启动时不会往这里放任务。
    pub openh264_acquire: tokio::sync::Mutex<Option<Arc<CancellationToken>>>,
    /// 当前剪贴板对象持有者（ADR-v6-051 §5.1）。新复制替换旧的；退出提交时取走。
    pub clipboard_owner: Mutex<Option<crate::clipboard::ClipboardOwner>>,
}

impl AppState {
    pub(crate) fn lock_devices(&self) -> std::sync::MutexGuard<'_, Vec<yohu_protocol::DeviceInfo>> {
        self.last_devices.lock().expect("devices lock poisoned")
    }

    /// commands 鉴权。只许 invoke 边界调用，服务禁止再验。
    /// 失败是领域 `DeviceSessionError`；`?` 在命令层经 `ipc_map` 收成 `IpcError`。
    pub fn require_online(&self, serial: &str) -> Result<(), DeviceSessionError> {
        let devices = self.lock_devices();
        assert_device_online(serial, &devices)
    }

    pub fn require_online_many(&self, serials: &[String]) -> Result<(), DeviceSessionError> {
        let devices = self.lock_devices();
        assert_targets_online(serials, &devices)
    }

    /// 取当前设置快照（调用方只读）。
    pub fn settings_snapshot(&self) -> yohu_protocol::AppSettings {
        self.settings.snapshot()
    }

    /// 尽力投递一条 AppEvent（不阻塞：下游队列满就丢，事件不是真相源）。
    pub fn emit_event(&self, event: yohu_protocol::AppEvent) {
        let _ = self.event_tx.try_send(event);
    }

    /// 替换剪贴板持有者，返回旧对象（调用方决定是否清理）。
    ///
    /// 同一时间只能有一个复制（UDMF 规范），所以是单槽。
    pub fn swap_clipboard_owner(
        &self,
        next: crate::clipboard::ClipboardOwner,
    ) -> Option<crate::clipboard::ClipboardOwner> {
        self.clipboard_owner
            .lock()
            .expect("clipboard lock poisoned")
            .replace(next)
    }

    /// 取走持有者（退出提交用）。取走后不再持有，`Drop` 时按平台决定清目录。
    pub fn take_clipboard_owner(&self) -> Option<crate::clipboard::ClipboardOwner> {
        self.clipboard_owner
            .lock()
            .expect("clipboard lock poisoned")
            .take()
    }
}
