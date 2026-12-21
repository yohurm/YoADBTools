use std::sync::{Arc, Mutex};

use yohu_adb::{AdbClient, DeviceStatusHub, ToolResolver};
use yohu_domain::{AppLog, CommandLibrary};
use yohu_files::{FileBrowser, FileMutator, PreviewService, TransferRunner};
use yohu_logsrv::CaptureService;
use yohu_mirror::MirrorService;

use crate::mirror_present::PresentHost;
use crate::paths::AppPaths;
use crate::settings_store::SettingsStore;
use crate::tasks::TaskCenter;

pub(crate) struct AppServices {
    pub client: Arc<AdbClient>,
    pub tool: Arc<ToolResolver>,
    pub capture: Arc<CaptureService>,
    pub status: Arc<DeviceStatusHub>,
    pub mirror: Arc<MirrorService>,
    pub present: Arc<PresentHost>,
    pub browser: FileBrowser,
    pub mutator: FileMutator,
    pub transfers: TransferRunner,
    pub preview: PreviewService,
    pub settings: SettingsStore,
    pub paths: AppPaths,
    pub app_log: AppLog,
    pub tasks: Arc<TaskCenter>,
    pub library: Mutex<CommandLibrary>,
}
