//! 一次粘贴的寿命（ADR-v6-051 §6.2）。
//!
//! 粘贴是**一次用户动作**：任务中心只有一条；内部逐文件 pull/push 走
//! `transfer_runs::run_untracked`（发号 + 进度，不登记任务中心）。
//!
//! 路由：私有格式 > 本机文件 > 文本（判定在 `clipboard::model`）。

mod relay;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;

use crate::clipboard::{model, ClipboardError, FileSnapshot};
use crate::state::AppState;
use crate::tasks::TaskCenter;
use yohu_protocol::{
    ClipboardPasteRequest, ClipboardPasteTicket, ClipboardSnapshot, CopyMode, CopySpec,
    PasteProgress, PasteRoute, PasteSkip, PasteState, TransferFault,
};

/// 粘贴作业表。`cancel` 杀进程树在 `transfer_runs` 层。
#[derive(Clone)]
pub struct PasteJobs {
    cancels: Arc<Mutex<HashMap<u32, CancellationToken>>>,
    next: Arc<AtomicU32>,
}

impl PasteJobs {
    pub fn new() -> Self {
        Self {
            cancels: Arc::new(Mutex::new(HashMap::new())),
            next: Arc::new(AtomicU32::new(0)),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, CancellationToken>> {
        self.cancels.lock().expect("paste lock poisoned")
    }

    fn begin(&self, tasks: &Arc<TaskCenter>, parent: &CancellationToken, dest: &str) -> PasteGuard {
        let job_id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let cancel = parent.child_token();
        self.lock().insert(job_id, cancel.clone());
        let task_id = tasks.register(format!("粘贴: {dest}"), String::new(), None);
        PasteGuard {
            jobs: self.clone(),
            tasks: Arc::clone(tasks),
            job_id,
            task_id,
            cancel,
        }
    }

    pub fn cancel(&self, id: u32) {
        if let Some(cancel) = self.lock().get(&id).cloned() {
            cancel.cancel();
        }
    }
}

struct PasteGuard {
    jobs: PasteJobs,
    tasks: Arc<TaskCenter>,
    job_id: u32,
    task_id: u32,
    cancel: CancellationToken,
}

impl Drop for PasteGuard {
    fn drop(&mut self) {
        self.jobs.lock().remove(&self.job_id);
        self.cancel.cancel();
        self.tasks.finish(self.task_id);
    }
}

/// 读剪贴板 → 判路由 → 立刻回执。`Empty` 不建作业。
pub async fn spawn(
    app: &AppHandle,
    state: &AppState,
    req: ClipboardPasteRequest,
) -> Result<ClipboardPasteTicket, ClipboardError> {
    let mut files = crate::clipboard::read_for_paste(app).await?;
    let mut route = model::pick_route(&files.snapshot, &req.serial);
    if route == PasteRoute::Empty {
        files.snapshot = text_source(&files.snapshot, &req.serial).ok_or(ClipboardError::Empty)?;
        route = model::pick_route(&files.snapshot, &req.serial);
    }
    let job = state.jobs.paste_jobs.begin(
        &state.services.tasks,
        &state.shared.root_cancel,
        &req.dest_dir,
    );
    let ticket = ClipboardPasteTicket {
        job_id: job.job_id,
        route,
        planned: model::planned_count(&files.snapshot, route),
    };
    tokio::spawn(run(app.clone(), files, req, ticket, job));
    Ok(ticket)
}

/// 文本路径 → 设备源（`DeviceCopy`）。整段都像安全根内路径才认。
fn text_source(snapshot: &ClipboardSnapshot, serial: &str) -> Option<ClipboardSnapshot> {
    let text = snapshot.text.as_ref()?;
    let safety = yohu_domain::SafetyRoot::default();
    let paths = model::text_as_remote_paths(text, &safety);
    if paths.is_empty() {
        return None;
    }
    Some(ClipboardSnapshot {
        device: Some(yohu_protocol::ClipboardDeviceSource {
            serial: serial.to_string(),
            generation: 0,
            cut: false,
            items: paths
                .into_iter()
                .map(|remote| yohu_protocol::ClipboardItem {
                    name: remote.rsplit('/').next().unwrap_or(&remote).to_string(),
                    remote,
                    kind: yohu_protocol::EntryKind::File,
                    size: 0,
                })
                .collect(),
        }),
        host_paths: Vec::new(),
        text: None,
    })
}

/// 执行体。终态必发 `clipboard/paste`。
async fn run(
    app: AppHandle,
    files: FileSnapshot,
    req: ClipboardPasteRequest,
    ticket: ClipboardPasteTicket,
    job: PasteGuard,
) {
    let state = app.state::<AppState>();
    let FileSnapshot { snapshot, cut } = files;
    let ClipboardPasteTicket {
        job_id,
        route,
        planned,
    } = ticket;
    let cancel = &job.cancel;
    emit(&app, job_id, PasteState::Running, 0, planned, Vec::new());

    let (done, skipped, failed) = match route {
        PasteRoute::DeviceCopy | PasteRoute::DeviceMove => {
            device_side(&state, &snapshot, &req, route, cancel).await
        }
        PasteRoute::HostRelay => relay(&state, &snapshot, &req, job_id, cancel).await,
        PasteRoute::HostPush => host_push(&state, &snapshot, &req, cancel).await,
        PasteRoute::Empty => (0, Vec::new(), false),
    };

    let terminal = if cancel.is_cancelled() {
        PasteState::Cancelled
    } else if failed {
        PasteState::Failed
    } else {
        PasteState::Done
    };
    if let Some(cut) = cut {
        if completed_cut(route, terminal, done, planned, &skipped) {
            cut.consume();
        }
    }
    emit(&app, job_id, terminal, done, planned, skipped);
}

fn completed_cut(
    route: PasteRoute,
    state: PasteState,
    done: u32,
    planned: u32,
    skipped: &[PasteSkip],
) -> bool {
    matches!(route, PasteRoute::DeviceMove | PasteRoute::HostRelay)
        && state == PasteState::Done
        && planned > 0
        && done == planned
        && skipped.is_empty()
}

fn emit(
    app: &AppHandle,
    job_id: u32,
    state: PasteState,
    done: u32,
    planned: u32,
    skipped: Vec<PasteSkip>,
) {
    use tauri::Emitter;
    let _ = app.emit(
        "clipboard/paste",
        PasteProgress {
            job_id,
            state,
            done,
            planned,
            skipped,
        },
    );
}

/// 同设备 `cp -R` / `mv`，零本机字节。
async fn device_side(
    state: &AppState,
    snapshot: &ClipboardSnapshot,
    req: &ClipboardPasteRequest,
    route: PasteRoute,
    cancel: &CancellationToken,
) -> (u32, Vec<PasteSkip>, bool) {
    let Some(source) = model::device_source(snapshot) else {
        return (0, Vec::new(), true);
    };
    let conflict = state.services.settings.snapshot().files_paste_conflict;
    let spec = CopySpec {
        serial: req.serial.clone(),
        sources: source
            .items
            .iter()
            .map(|item| item.remote.clone())
            .collect(),
        dest_dir: req.dest_dir.clone(),
        mode: if route == PasteRoute::DeviceMove {
            CopyMode::Move
        } else {
            CopyMode::Copy
        },
        conflict,
    };
    match state
        .services
        .mutator
        .copy_batch(&spec, cancel.clone())
        .await
    {
        Ok(outcome) => {
            let skipped: Vec<PasteSkip> = outcome
                .skipped
                .iter()
                .map(|(source, fault)| PasteSkip {
                    name: leaf(source),
                    fault: fault.clone(),
                })
                .collect();
            let done = u32::try_from(outcome.copied.len()).unwrap_or(u32::MAX);
            let failed = !outcome.failed.is_empty();
            (done, skipped, failed)
        }
        Err(_) => (0, Vec::new(), true),
    }
}

/// 跨设备：先全 pull 到 `cache/clipboard/<job>/`，再全 push（§7.2）。
async fn relay(
    state: &AppState,
    snapshot: &ClipboardSnapshot,
    req: &ClipboardPasteRequest,
    job_id: u32,
    cancel: &CancellationToken,
) -> (u32, Vec<PasteSkip>, bool) {
    let Some(source) = model::device_source(snapshot) else {
        return (0, Vec::new(), true);
    };
    let result = relay::stage(
        &state.services.paths.clipboard_dir(),
        job_id,
        source,
        cancel,
        |pull| {
            crate::transfer_runs::run_untracked(
                state,
                pull,
                yohu_protocol::Direction::Pull,
                cancel.clone(),
            )
        },
    )
    .await;
    let staged = match result {
        Ok(staged) => staged,
        Err(err) => {
            tracing::warn!(job_id, error = %err, "粘贴中转拉取失败");
            return (0, Vec::new(), true);
        }
    };
    push_batch(state, req, &staged.items, cancel).await
}

/// 本机文件和中转文件共用冲突处理与逐项上传。
async fn host_push(
    state: &AppState,
    snapshot: &ClipboardSnapshot,
    req: &ClipboardPasteRequest,
    cancel: &CancellationToken,
) -> (u32, Vec<PasteSkip>, bool) {
    let items: Vec<_> = snapshot
        .host_paths
        .iter()
        .map(|path| {
            let path = std::path::PathBuf::from(path);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (path, name)
        })
        .collect();
    push_batch(state, req, &items, cancel).await
}

async fn push_batch(
    state: &AppState,
    req: &ClipboardPasteRequest,
    items: &[(std::path::PathBuf, String)],
    cancel: &CancellationToken,
) -> (u32, Vec<PasteSkip>, bool) {
    let mut done = 0u32;
    let mut skipped = Vec::new();
    let mut failed = false;
    let conflict = state.services.settings.snapshot().files_paste_conflict;
    for (local, name) in items {
        if cancel.is_cancelled() {
            break;
        }
        if name.is_empty() || !local.is_absolute() {
            failed = true;
            continue;
        }
        match push_one(state, req, local, name, conflict, cancel).await {
            Ok(()) => done += 1,
            Err(PushOne::Skipped(fault)) => skipped.push(fault),
            Err(PushOne::Failed) => failed = true,
        }
    }
    (done, skipped, failed)
}

/// 单条 push 的结果分类。
enum PushOne {
    /// `skip` 策略跳过（落点已占用）。
    Skipped(PasteSkip),
    /// 其它失败（不点名，整批标失败）。
    Failed,
}

/// 一条 push：先按 `files_paste_conflict` 解析落点，再 `files.push`。
///
/// 落点解析走 [`yohu_files::FileMutator::resolve_drop_target`]，与设备内
/// `cp`/`mv` 同一套探测——「粘贴不覆盖」在跨机路径上也成立（ADR-v6-051 §6.3）。
async fn push_one(
    state: &AppState,
    req: &ClipboardPasteRequest,
    local: &std::path::Path,
    name: &str,
    conflict: yohu_protocol::PasteConflict,
    cancel: &CancellationToken,
) -> Result<(), PushOne> {
    let target = state
        .services
        .mutator
        .resolve_drop_target(&req.serial, &req.dest_dir, name, conflict, cancel.clone())
        .await;
    let remote = match target {
        Ok(path) => path.as_str().to_string(),
        Err(yohu_files::FileError::AlreadyExists(_)) => {
            return Err(PushOne::Skipped(PasteSkip {
                name: name.to_string(),
                fault: TransferFault::AlreadyExists {
                    path: format!("{}/{}", req.dest_dir.trim_end_matches('/'), name),
                },
            }));
        }
        Err(_) => return Err(PushOne::Failed),
    };
    let push = yohu_protocol::TransferRequest {
        serial: req.serial.clone(),
        local: local.to_string_lossy().into_owned(),
        remote,
        expected_bytes: None,
    };
    match crate::transfer_runs::run_untracked(
        state,
        push,
        yohu_protocol::Direction::Push,
        cancel.clone(),
    )
    .await
    {
        Ok(_) => Ok(()),
        Err(_) => Err(PushOne::Failed),
    }
}

fn leaf(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

pub fn cancel(state: &AppState, job_id: u32) {
    state.jobs.paste_jobs.cancel(job_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_task_per_job_and_drop_releases_only_its_own_job() {
        let jobs = PasteJobs::new();
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let tasks = Arc::new(TaskCenter::new(tx));
        let parent = CancellationToken::new();
        let a = jobs.begin(&tasks, &parent, "dest");
        let b = jobs.begin(&tasks, &parent, "dest");
        assert_eq!(tasks.summary().len(), 2);
        jobs.cancel(a.job_id);
        assert!(a.cancel.is_cancelled());
        drop(a);
        assert_eq!(jobs.lock().len(), 1);
        assert!(!b.cancel.is_cancelled());
        assert_eq!(tasks.summary().iter().filter(|task| task.active).count(), 1);
        parent.cancel();
        assert!(b.cancel.is_cancelled());
        drop(b);
        assert!(jobs.lock().is_empty());
        assert!(tasks.summary().iter().all(|task| !task.active));
    }

    #[test]
    fn text_paths_always_belong_to_the_target_device() {
        let snapshot = ClipboardSnapshot {
            text: Some("/sdcard/file".into()),
            ..Default::default()
        };
        let source = text_source(&snapshot, "S1").unwrap();
        assert_eq!(model::pick_route(&source, "S1"), PasteRoute::DeviceCopy);
        assert_eq!(model::planned_count(&source, PasteRoute::DeviceCopy), 1);
    }

    #[test]
    fn only_complete_moves_or_relays_spend_a_cut() {
        for route in [PasteRoute::HostRelay, PasteRoute::DeviceMove] {
            assert!(completed_cut(route, PasteState::Done, 2, 2, &[]));
            assert!(!completed_cut(route, PasteState::Cancelled, 2, 2, &[]));
            assert!(!completed_cut(route, PasteState::Failed, 2, 2, &[]));
            assert!(!completed_cut(route, PasteState::Done, 1, 2, &[]));
            let skip = PasteSkip {
                name: "a".into(),
                fault: TransferFault::AlreadyExists { path: "a".into() },
            };
            assert!(!completed_cut(route, PasteState::Done, 1, 1, &[skip]));
        }
        assert!(!completed_cut(
            PasteRoute::DeviceCopy,
            PasteState::Done,
            1,
            1,
            &[]
        ));
        assert!(!completed_cut(
            PasteRoute::HostPush,
            PasteState::Done,
            1,
            1,
            &[]
        ));
    }
}
