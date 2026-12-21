//! 应用状态容器：core 服务实例、运行期作业和进程级协调状态。
//!
//! 组合根装配在 lib.rs。命令层只经 State<AppState> 访问，能力实现不触碰 Tauri 全局。

mod jobs;
mod services;
mod shared;

pub(crate) use jobs::AppJobs;
pub(crate) use services::AppServices;
pub(crate) use shared::AppShared;

use std::sync::MutexGuard;

use yohu_domain::{assert_device_online, assert_targets_online, DeviceSessionError};
use yohu_protocol::DeviceInfo;

/// 应用状态（Tauri managed state）。
pub struct AppState {
    pub(crate) services: AppServices,
    pub(crate) jobs: AppJobs,
    pub(crate) shared: AppShared,
}

impl AppState {
    pub(crate) fn lock_devices(&self) -> MutexGuard<'_, Vec<DeviceInfo>> {
        self.shared
            .last_devices
            .lock()
            .expect("devices lock poisoned")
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
        self.services.settings.snapshot()
    }

    /// 尽力投递一条 AppEvent（不阻塞：下游队列满就丢，事件不是真相源）。
    pub fn emit_event(&self, event: yohu_protocol::AppEvent) {
        let _ = self.shared.event_tx.try_send(event);
    }

    /// 仅在主线程读写文件剪贴板时持有，禁止跨 await。
    pub(crate) fn lock_clipboard_owner(
        &self,
    ) -> MutexGuard<'_, Option<crate::clipboard::ClipboardOwner>> {
        self.shared
            .clipboard_owner
            .lock()
            .expect("clipboard lock poisoned")
    }
}
