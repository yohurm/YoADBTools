//! 文件传输运行：id / 取消令牌 / 任务中心。commands 只校验在线并转发。
//!
//! 寿命入口只有 [`run`]（发号后可 `.await` / `block_on`）。[`spawn`] 只 `tokio::spawn` 这一层。

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;

use crate::state::AppState;
use crate::tasks::TaskCenter;
use yohu_files::FileError;
use yohu_protocol::{Direction, TransferRequest};

#[derive(Clone)]
pub struct TransferRuns {
    cancels: Arc<Mutex<HashMap<u32, CancellationToken>>>,
    next: Arc<AtomicU32>,
}

impl TransferRuns {
    fn lock_cancels(
        &self,
    ) -> std::sync::MutexGuard<'_, std::collections::HashMap<u32, CancellationToken>> {
        self.cancels.lock().expect("transfer lock poisoned")
    }

    pub fn new() -> Self {
        Self {
            cancels: Arc::new(Mutex::new(HashMap::new())),
            next: Arc::new(AtomicU32::new(0)),
        }
    }

    fn allocate(
        &self,
        parent: &CancellationToken,
        task: Option<(Arc<TaskCenter>, u32)>,
    ) -> TransferGuard {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        // 取消父作业会立即传播；单独取消该文件不会反向取消父作业或其它文件。
        let cancel = parent.child_token();
        self.lock_cancels().insert(id, cancel.clone());
        TransferGuard {
            id,
            cancel,
            runs: self.clone(),
            task,
        }
    }

    pub fn cancel(&self, id: u32) {
        if let Some(cancel) = self.lock_cancels().get(&id).cloned() {
            cancel.cancel();
        }
    }
}

/// 传输完成或 Future 被丢弃时，释放取消入口和任务条目。
struct TransferGuard {
    id: u32,
    cancel: CancellationToken,
    runs: TransferRuns,
    task: Option<(Arc<TaskCenter>, u32)>,
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        self.runs.lock_cancels().remove(&self.id);
        self.cancel.cancel();
        if let Some((tasks, id)) = &self.task {
            tasks.finish(*id);
        }
    }
}

fn transfer_spec(id: u32, req: TransferRequest, direction: Direction) -> yohu_files::TransferSpec {
    yohu_files::TransferSpec {
        id,
        serial: req.serial,
        direction,
        local: req.local,
        remote: req.remote,
        expected_bytes: req.expected_bytes,
    }
}

/// 一次传输：构造即发号登记；完成或中断均通过守卫释放。
#[must_use]
pub struct TransferRun {
    pub id: u32,
    inner: Pin<Box<dyn Future<Output = Result<u32, FileError>> + Send>>,
}

impl Future for TransferRun {
    type Output = Result<u32, FileError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.inner.as_mut().poll(cx)
    }
}

fn task_labels(direction: Direction, req: &TransferRequest) -> (String, String) {
    match direction {
        Direction::Push => (
            format!("上传: {}", req.remote),
            format!("{} → {}", req.local, req.remote),
        ),
        Direction::Pull => (
            format!("下载: {}", req.local),
            format!("{} → {}", req.remote, req.local),
        ),
    }
}

/// 完整寿命：allocate → 任务中心 → `TransferSpec` → `TransferRunner.run` → release → finish。
pub fn run(app: AppHandle, req: TransferRequest, direction: Direction) -> TransferRun {
    let state = app.state::<AppState>();
    let (name, detail) = task_labels(direction, &req);
    let task_id = state.services.tasks.register(name, detail, None);
    let transfers = state.services.transfers.clone();
    let sink = state.shared.event_tx.clone();
    let guard = state.jobs.transfer_runs.allocate(
        &state.shared.root_cancel,
        Some((Arc::clone(&state.services.tasks), task_id)),
    );
    let id = guard.id;
    let spec = transfer_spec(id, req, direction);
    let inner = Box::pin(async move {
        let result = transfers.run(spec, guard.cancel.clone(), sink).await;
        let state = app.state::<AppState>();
        match result {
            Ok(_) => Ok(id),
            Err(e) => {
                state.services.app_log.error(format!("传输失败: {e}"));
                Err(e)
            }
        }
    });
    TransferRun { id, inner }
}

/// 调用方已鉴权。只 `tokio::spawn` [`run`]，失败由 `run` 记 `FileError`。
pub fn spawn(app: AppHandle, req: TransferRequest, direction: Direction) -> u32 {
    let job = run(app, req, direction);
    let id = job.id;
    tokio::spawn(job);
    id
}

/// 不登记任务中心的传输（粘贴内部逐文件用，ADR-v6-051 §6.2）。
///
/// 共用 allocate / spec / release / finish，只少一次 `tasks.register`：
/// 粘贴是「一次用户动作」，任务中心不该被 N 条内部传输刷屏；
/// `transfer/progress` 仍按文件粒度发。
pub async fn run_untracked(
    state: &AppState,
    req: TransferRequest,
    direction: Direction,
    cancel: CancellationToken,
) -> Result<u32, FileError> {
    let guard = state.jobs.transfer_runs.allocate(&cancel, None);
    let spec = transfer_spec(guard.id, req, direction);
    state
        .services
        .transfers
        .run(spec, guard.cancel.clone(), state.shared.event_tx.clone())
        .await
        .map(|_| guard.id)
}

pub fn cancel(state: &AppState, id: u32) {
    state.jobs.transfer_runs.cancel(id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_one_file_does_not_cancel_parent_or_siblings() {
        let runs = TransferRuns::new();
        let parent = CancellationToken::new();
        let first = runs.allocate(&parent, None);
        let second = runs.allocate(&parent, None);
        runs.cancel(first.id);
        assert!(first.cancel.is_cancelled());
        assert!(!parent.is_cancelled());
        assert!(!second.cancel.is_cancelled());
        parent.cancel();
        assert!(second.cancel.is_cancelled());
        assert!(runs.allocate(&parent, None).cancel.is_cancelled());
    }

    #[test]
    fn completed_or_abandoned_transfers_release_their_registration() {
        let runs = TransferRuns::new();
        let parent = CancellationToken::new();
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let tasks = Arc::new(TaskCenter::new(tx));
        let id = tasks.register("upload".into(), String::new(), None);
        let tracked = runs.allocate(&parent, Some((tasks.clone(), id)));
        for _ in 0..100 {
            let file = runs.allocate(&parent, None);
            assert_eq!(runs.lock_cancels().len(), 2);
            drop(file);
            assert_eq!(runs.lock_cancels().len(), 1);
        }
        let token = tracked.cancel.clone();
        drop(tracked);
        assert!(runs.lock_cancels().is_empty());
        assert!(token.is_cancelled());
        assert!(!parent.is_cancelled());
        assert!(!tasks.summary()[0].active);
    }
}
