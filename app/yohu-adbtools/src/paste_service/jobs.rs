//! 每台设备串行执行粘贴，后来的快照取消同一设备尚未完成的操作。
use super::PasteError;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{Mutex as Lane, MutexGuard};
use tokio_util::sync::CancellationToken;

struct Entry {
    active: usize,
    generation: u64,
    cancel: CancellationToken,
    lane: Arc<Lane<()>>,
}

#[derive(Default)]
pub(crate) struct PasteJobs(Mutex<HashMap<String, Entry>>);

pub(super) struct Job<'a> {
    jobs: &'a PasteJobs,
    pub serial: &'a str,
    generation: u64,
    cancel: CancellationToken,
    lane: Arc<Lane<()>>,
}

impl PasteJobs {
    pub(super) fn begin<'a>(
        &'a self,
        serial: &'a str,
        generation: u64,
        root: &CancellationToken,
    ) -> Job<'a> {
        let mut map = self.0.lock().expect("paste jobs poisoned");
        let cancel = root.child_token();
        let entry = map.entry(serial.to_owned()).or_insert_with(|| Entry {
            active: 0,
            generation,
            cancel: cancel.clone(),
            lane: Arc::default(),
        });
        if entry.active > 0 {
            if entry.generation > generation {
                cancel.cancel();
            } else if !cancel.is_cancelled() {
                entry.cancel.cancel();
                entry.cancel = cancel.clone();
                entry.generation = generation;
            }
        }
        entry.active += 1;
        Job {
            jobs: self,
            serial,
            generation,
            cancel,
            lane: entry.lane.clone(),
        }
    }

    pub(crate) fn stop(&self, serial: &str, generation: u64) {
        if let Some(entry) = self.0.lock().expect("paste jobs poisoned").get(serial) {
            if entry.generation == generation {
                entry.cancel.cancel();
            }
        }
    }
}

impl Job<'_> {
    pub fn token(&self) -> &CancellationToken {
        &self.cancel
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub async fn turn(&self) -> Result<MutexGuard<'_, ()>, PasteError> {
        tokio::select! {
            biased;
            _ = self.token().cancelled() => Err(PasteError::Cancelled),
            guard = self.lane.lock() => Ok(guard),
        }
    }
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        let mut map = self.jobs.0.lock().expect("paste jobs poisoned");
        // 最新请求可能在读剪贴板时失败。旧任务清理完之前不能为该设备另建互斥锁。
        let entry = map.get_mut(self.serial).expect("registered paste job");
        entry.active -= 1;
        if entry.active == 0 {
            map.remove(self.serial);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn aborted_waiter_does_not_bypass_previous_cleanup() {
        let jobs = PasteJobs::default();
        let root = CancellationToken::new();
        let first = jobs.begin("a", 1, &root);
        let guard = first.turn().await.unwrap();
        drop(jobs.begin("a", 2, &root));
        let late = jobs.begin("a", 1, &root);
        assert!(late.token().is_cancelled());
        let next = jobs.begin("a", 2, &root);
        assert!(next.lane.try_lock().is_err());
        drop(guard);
        assert!(next.turn().await.is_ok());
        drop((first, late, next));
        assert!(jobs.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn newest_waits_for_cleanup_and_isolated_by_device_and_generation() {
        let jobs = PasteJobs::default();
        let root = CancellationToken::new();
        let first = jobs.begin("a", 1, &root);
        let guard = first.turn().await.unwrap();
        let second = jobs.begin("a", 2, &root);
        let other = jobs.begin("b", 1, &root);
        assert!(first.token().is_cancelled());
        assert!(second.lane.try_lock().is_err());
        jobs.stop("a", 1);
        assert!(!second.token().is_cancelled());
        assert!(!other.token().is_cancelled());
        drop(guard);
        drop(first);
        jobs.stop("a", 2);
        assert!(matches!(second.turn().await, Err(PasteError::Cancelled)));
        root.cancel();
        assert!(other.token().is_cancelled());
        drop((second, other));
        assert!(jobs.0.lock().unwrap().is_empty());
    }
}
