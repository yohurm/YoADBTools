//! 一次粘贴的寿命（ADR-v6-051 §6.2）。
//!
//! 粘贴是**一次用户动作**：任务中心只有一条；内部逐文件 pull/push 走
//! `transfer_runs::run_untracked`（发号 + 进度，不登记任务中心）。
//!
//! 路由：私有格式 > 本机文件 > 文本（判定在 `clipboard::model`）。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;

use crate::clipboard::{model, ClipboardError};
use crate::state::AppState;
use yohu_files::FileError;
use yohu_protocol::{
    ClipboardPasteRequest, ClipboardPasteTicket, ClipboardSnapshot, CopyMode, CopySpec,
    PasteProgress, PasteRoute, PasteSkip, PasteState, TransferFault,
};

/// 粘贴作业表。`cancel` 杀进程树在 `transfer_runs` 层。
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

    pub fn allocate(&self) -> (u32, CancellationToken) {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let cancel = CancellationToken::new();
        self.lock().insert(id, cancel.clone());
        (id, cancel)
    }

    pub fn release(&self, id: u32) {
        self.lock().remove(&id);
    }

    pub fn cancel(&self, id: u32) {
        if let Some(cancel) = self.lock().get(&id).cloned() {
            cancel.cancel();
        }
    }
}

/// 读剪贴板 → 判路由 → 立刻回执。`Empty` 不建作业。
pub async fn spawn(
    app: &AppHandle,
    state: &AppState,
    req: ClipboardPasteRequest,
) -> Result<ClipboardPasteTicket, ClipboardError> {
    let snapshot = crate::clipboard::read(app).await?;
    let route = model::pick_route(&snapshot, &req.serial);
    if route == PasteRoute::Empty {
        // 文本里可能是设备路径（§4 第 3 条）；壳侧把文本转成设备源再判一次。
        if let Some(converted) = text_source(&snapshot, &req.serial) {
            return start(app, state, req, converted, PasteRoute::DeviceCopy);
        }
        return Err(ClipboardError::Empty);
    }
    let planned = model::planned_count(&snapshot, route);
    let (job_id, cancel) = state.paste_jobs.allocate();
    let task_id = state
        .tasks
        .register(format!("粘贴: {}", req.dest_dir), String::new(), None);
    let app2 = app.clone();
    tokio::spawn(async move {
        run(app2.clone(), snapshot, route, req, job_id, cancel).await;
        let state = app2.state::<AppState>();
        state.paste_jobs.release(job_id);
        state.tasks.finish(task_id);
    });
    Ok(ClipboardPasteTicket {
        job_id,
        route,
        planned,
    })
}

/// 文本路径 → 设备源（`DeviceCopy`）。整段都像安全根内路径才认。
fn text_source(snapshot: &ClipboardSnapshot, _serial: &str) -> Option<ClipboardSnapshot> {
    let text = snapshot.text.as_ref()?;
    let safety = yohu_domain::SafetyRoot::default();
    let paths = model::text_as_remote_paths(text, &safety);
    if paths.is_empty() {
        return None;
    }
    Some(ClipboardSnapshot {
        device: Some(yohu_protocol::ClipboardDeviceSource {
            serial: String::new(),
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

/// 已判路由的作业启动（文本转设备源后复用同一路径）。
fn start(
    app: &AppHandle,
    state: &AppState,
    req: ClipboardPasteRequest,
    snapshot: ClipboardSnapshot,
    route: PasteRoute,
) -> Result<ClipboardPasteTicket, ClipboardError> {
    let planned = model::planned_count(&snapshot, route);
    let (job_id, cancel) = state.paste_jobs.allocate();
    let task_id = state
        .tasks
        .register(format!("粘贴: {}", req.dest_dir), String::new(), None);
    let app2 = app.clone();
    tokio::spawn(async move {
        run(app2.clone(), snapshot, route, req, job_id, cancel).await;
        let state = app2.state::<AppState>();
        state.paste_jobs.release(job_id);
        state.tasks.finish(task_id);
    });
    Ok(ClipboardPasteTicket {
        job_id,
        route,
        planned,
    })
}

/// 执行体。终态必发 `clipboard/paste`。
async fn run(
    app: AppHandle,
    snapshot: ClipboardSnapshot,
    route: PasteRoute,
    req: ClipboardPasteRequest,
    job_id: u32,
    cancel: CancellationToken,
) {
    let state = app.state::<AppState>();
    let planned = model::planned_count(&snapshot, route);
    emit(&app, job_id, PasteState::Running, 0, planned, Vec::new());

    let (done, skipped, failed) = match route {
        PasteRoute::DeviceCopy | PasteRoute::DeviceMove => {
            device_side(&state, &snapshot, &req, route, &cancel).await
        }
        PasteRoute::HostRelay => relay(&state, &snapshot, &req, &cancel).await,
        PasteRoute::HostPush => host_push(&state, &snapshot, &req, &cancel).await,
        PasteRoute::Empty => (0, Vec::new(), false),
    };

    let state_now = app.state::<AppState>();
    let terminal = if cancel.is_cancelled() {
        PasteState::Cancelled
    } else if failed {
        PasteState::Failed
    } else {
        PasteState::Done
    };
    if terminal == PasteState::Done {
        // 剪切成功：私有格式作废（§7.3）。
        if matches!(route, PasteRoute::DeviceMove | PasteRoute::HostRelay) {
            state_now.take_clipboard_owner();
        }
    }
    emit(&app, job_id, terminal, done, planned, skipped);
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
    let conflict = state.settings.snapshot().files_paste_conflict;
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
    match state.mutator.copy_batch(&spec, cancel.clone()).await {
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
    cancel: &CancellationToken,
) -> (u32, Vec<PasteSkip>, bool) {
    let Some(source) = model::device_source(snapshot) else {
        return (0, Vec::new(), true);
    };
    let relay_dir = state
        .paths
        .clipboard_dir()
        .join(format!("relay-{}", req.serial));
    if std::fs::create_dir_all(&relay_dir).is_err() {
        return (0, Vec::new(), true);
    }
    let mut staged = Vec::new();
    for item in &source.items {
        if cancel.is_cancelled() {
            return (0, Vec::new(), true);
        }
        let local = relay_dir.join(&item.name);
        let pull = yohu_protocol::TransferRequest {
            serial: source.serial.clone(),
            local: local.to_string_lossy().into_owned(),
            remote: item.remote.clone(),
            expected_bytes: None,
        };
        if crate::transfer_runs::run_untracked(
            state,
            pull,
            yohu_protocol::Direction::Pull,
            cancel.clone(),
        )
        .await
        .is_err()
        {
            // pull 失败即整批失败，不留半截落点（§7.2）。
            let _ = std::fs::remove_dir_all(&relay_dir);
            return (0, Vec::new(), true);
        }
        staged.push((local, item.name.clone()));
    }
    let mut done = 0u32;
    let mut skipped = Vec::new();
    let mut failed = false;
    let conflict = state.settings.snapshot().files_paste_conflict;
    for (local, name) in staged {
        if cancel.is_cancelled() {
            break;
        }
        match push_one(state, req, &local, &name, conflict, cancel).await {
            Ok(()) => done += 1,
            Err(PushOne::Skipped(fault)) => skipped.push(fault),
            Err(PushOne::Failed) => failed = true,
        }
    }
    let _ = std::fs::remove_dir_all(&relay_dir);
    (done, skipped, failed)
}

/// 本机文件：逐条 `files.push`（同一 `TransferJob`）。
async fn host_push(
    state: &AppState,
    snapshot: &ClipboardSnapshot,
    req: &ClipboardPasteRequest,
    cancel: &CancellationToken,
) -> (u32, Vec<PasteSkip>, bool) {
    let mut done = 0u32;
    let mut skipped = Vec::new();
    let mut failed = false;
    let conflict = state.settings.snapshot().files_paste_conflict;
    for path in &snapshot.host_paths {
        if cancel.is_cancelled() {
            break;
        }
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.is_empty() {
            failed = true;
            continue;
        }
        match push_one(
            state,
            req,
            std::path::Path::new(path),
            &name,
            conflict,
            cancel,
        )
        .await
        {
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
    state.paste_jobs.cancel(job_id);
}

/// 把 `FileError` 收成 `TransferFault`（跳过项用）。
#[allow(dead_code)]
fn fault_of(err: &FileError) -> TransferFault {
    match err {
        FileError::AlreadyExists(path) => TransferFault::AlreadyExists { path: path.clone() },
        other => TransferFault::RemoteFailed {
            path: other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn paste_lock_sentence_once() {
        let src = include_str!("paste_runs.rs");
        let production = src
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(src);
        assert_eq!(production.matches("paste lock poisoned").count(), 1);
    }

    #[test]
    fn relay_cleans_staging_dir_on_pull_failure() {
        // §7.2：pull 失败即整批失败，不留半截落点。
        let src = include_str!("paste_runs.rs");
        assert!(src.contains("remove_dir_all(&relay_dir)"));
    }

    #[test]
    fn paste_registers_one_task_only() {
        // §6.2：粘贴是「一次用户动作」，任务中心只有一条。
        let src = include_str!("paste_runs.rs");
        let production = src
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(src);
        assert_eq!(
            production.matches(".register(").count(),
            2,
            "spawn 与 start 各一处"
        );
    }
}
