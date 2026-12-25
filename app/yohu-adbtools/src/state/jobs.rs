use std::sync::Arc;

use tokio_util::sync::CancellationToken;

type OpenH264Acquire = tokio::sync::Mutex<Option<Arc<CancellationToken>>>;

use crate::browse_runs::BrowseRuns;
use crate::capture_runs::CaptureRuns;
use crate::group_runs::GroupRuns;
use crate::mirror_sessions::MirrorSessions;
use crate::paste_runs::PasteJobs;
use crate::preview_runs::PreviewRuns;
use crate::transfer_runs::TransferRuns;
use crate::update_runs::UpdateRuns;

pub(crate) struct AppJobs {
    pub group_runs: GroupRuns,
    pub capture_runs: CaptureRuns,
    pub mirror_sessions: MirrorSessions,
    pub transfer_runs: TransferRuns,
    pub update_runs: UpdateRuns,
    pub browse_runs: BrowseRuns,
    pub paste_jobs: PasteJobs,
    pub preview_runs: PreviewRuns,
    /// 进行中的 OpenH264 下载。关掉开关时取走并取消。启动时不会往这里放任务。
    pub openh264_acquire: OpenH264Acquire,
}
