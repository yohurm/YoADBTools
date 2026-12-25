//! 每设备环存储：`serial → Arc<RingBuffer>` + 容量。
//!
//! 槽位、窗口、导出都只借用环句柄；环本身不持产品状态。
//!
//! **容量唯一 owner 是本类型**：`set_capacity` 立即向所有已存在环下推，
//! 因此任一时刻 `ring.capacity() == store.capacity()` 恒成立（`debug_assert` 锁住）。
//!
//! 读路径不产生副作用：`try_ring` 只查不建，`ensure_ring` 只在采集侧调用。

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use yohu_protocol::LogLine;

use crate::ring::{ring_capacity, RingBuffer};

pub struct RingStore {
    capacity: AtomicUsize,
    archives: Mutex<HashMap<u64, (String, Arc<RingBuffer>)>>,
    next_archive: std::sync::atomic::AtomicU64,
    rings: Mutex<HashMap<String, Arc<RingBuffer>>>,
}

impl RingStore {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: AtomicUsize::new(ring_capacity(capacity)),
            rings: Mutex::new(HashMap::new()),
            archives: Mutex::new(HashMap::new()),
            next_archive: std::sync::atomic::AtomicU64::new(1),
        }
    }

    /// 改容量：唯一 owner 的写入口。已存在的环**全部**立即跟随（不只下次 `start` 的那个）。
    pub fn set_capacity(&self, capacity: usize) {
        let capacity = ring_capacity(capacity);
        self.capacity.store(capacity, Ordering::Relaxed);
        let rings = self.rings.lock().expect("ring store lock poisoned");
        for ring in rings.values() {
            ring.install_capacity(capacity);
            debug_assert_eq!(
                ring.capacity(),
                capacity,
                "容量下推后每个环必须等于 store 容量"
            );
        }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.capacity.load(Ordering::Relaxed)
    }

    /// 只读：该 serial 是否已有环（= 是否登记过采集）。读路径不得创建。
    pub(crate) fn try_ring(&self, serial: &str) -> Option<Arc<RingBuffer>> {
        let rings = self.rings.lock().expect("ring store lock poisoned");
        rings.get(serial).map(Arc::clone)
    }

    /// 仅采集侧调用：按**当前** store 容量建立该 serial 的环（已存在则复用并同步容量）。
    pub(crate) fn ensure_ring(&self, serial: &str) -> Arc<RingBuffer> {
        let cap = self.capacity();
        let mut rings = self.rings.lock().expect("ring store lock poisoned");
        let ring = rings
            .entry(serial.to_string())
            .or_insert_with(|| Arc::new(RingBuffer::new(cap)))
            .clone();
        drop(rings);
        ring.install_capacity(cap);
        debug_assert_eq!(
            ring.capacity(),
            self.capacity(),
            "ensure_ring 后环容量必须等于 store 容量"
        );
        ring
    }

    pub(crate) fn clear(&self, serial: &str) {
        if let Some(ring) = self.try_ring(serial) {
            ring.clear();
        }
    }

    pub(crate) fn last_seq(&self, serial: &str) -> u64 {
        self.try_ring(serial)
            .map(|ring| ring.last_seq())
            .unwrap_or(0)
    }

    /// 只读快照：未登记的 serial 返回空（不建环）。
    pub(crate) fn snapshot(&self, serial: &str, from_seq: u64, limit: usize) -> Vec<LogLine> {
        match self.try_ring(serial) {
            Some(ring) => ring.snapshot(from_seq, limit),
            None => Vec::new(),
        }
    }

    /// 列式二进制快照（P0-3，低层诊断范围读取）。
    pub(crate) fn range_bytes(&self, serial: &str, from_seq: u64, limit: usize) -> Vec<u8> {
        match self.try_ring(serial) {
            Some(ring) => ring.encode_range(from_seq, limit),
            None => {
                let mut out = Vec::with_capacity(8);
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out
            }
        }
    }

    /// 归档与采集环分开持有。撤销归档后不得回退到同设备的新一轮采集。
    pub fn freeze(&self, serial: &str) -> Option<u64> {
        let snapshot = self.try_ring(serial)?.freeze()?;
        let id = self.next_archive.fetch_add(1, Ordering::Relaxed);
        self.archives
            .lock()
            .expect("archive lock poisoned")
            .insert(id, (serial.to_owned(), Arc::new(snapshot)));
        Some(id)
    }

    pub fn release(&self, id: u64) {
        let removed = self
            .archives
            .lock()
            .expect("archive lock poisoned")
            .remove(&id);
        drop(removed);
    }

    pub(crate) fn source(&self, serial: &str, id: Option<u64>) -> Option<Arc<RingBuffer>> {
        let Some(id) = id else {
            return self.try_ring(serial);
        };
        let archives = self.archives.lock().expect("archive lock poisoned");
        let (owner, source) = archives.get(&id)?;
        (owner == serial).then(|| Arc::clone(source))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(msg: &str) -> LogLine {
        LogLine {
            ts: "2026-01-01 00:00:00.000".into(),
            pid: 1,
            tid: 1,
            level: 'I',
            tag: "T".into(),
            msg: msg.into(),
            ..LogLine::default()
        }
    }

    #[test]
    fn stopped_history_survives_eviction_clear_and_device_reuse() {
        use yohu_protocol::{LogFilter, LogQueryDirection, LogQueryRequest};
        let store = RingStore::new(4000);
        let ring = store.ensure_ring("A");
        assert_eq!(store.freeze("A"), None);
        for i in 0..4000 {
            let mut row = line("history");
            if i == 1 || i == 2100 {
                row.level = 'E';
            }
            ring.push(row);
        }
        let id = store.freeze("A").unwrap();
        store.set_capacity(10);
        store.clear("A");
        ring.push(line("new run"));
        assert!(store.source("B", Some(id)).is_none());
        let history = store.source("A", Some(id)).unwrap();
        let mut req = LogQueryRequest {
            serial: "A".into(),
            snapshot_id: Some(id),
            filter: LogFilter {
                levels: vec!['E'],
                ..Default::default()
            },
            direction: LogQueryDirection::Backward,
            from_seq: u64::MAX,
            to_seq: 0,
            limit: 1,
        };
        let page = history.page(req.clone());
        assert_eq!(page.lines[0].seq, 2100);
        assert!(page.has_more);
        assert_eq!(page.ring_last_seq, 3999);
        req.from_seq = 2099;
        assert_eq!(history.page(req.clone()).lines[0].seq, 1);
        req.to_seq = 2;
        assert!(history.page(req.clone()).lines.is_empty());
        req.to_seq = 4000;
        req.from_seq = 0;
        req.direction = LogQueryDirection::Forward;
        assert_eq!(history.page(req).lines[0].seq, 1);
        store.release(id);
        assert!(store.source("A", Some(id)).is_none());
        assert_eq!(
            store.source("A", None).unwrap().snapshot(0, 1)[0].msg,
            "new run"
        );
    }

    #[test]
    fn backward_query_never_lowers_a_clear_boundary_above_the_tail() {
        use yohu_protocol::{LogFilter, LogQueryDirection, LogQueryRequest};
        let store = RingStore::new(10);
        let ring = store.ensure_ring("A");
        ring.push(line("zero"));
        let mut req = LogQueryRequest {
            serial: "A".into(),
            snapshot_id: None,
            filter: LogFilter::default(),
            direction: LogQueryDirection::Backward,
            from_seq: u64::MAX,
            to_seq: 1,
            limit: 100,
        };
        let page = ring.page(req.clone());
        assert!(!page.ring_empty);
        assert!(page.lines.is_empty());
        req.to_seq = 0;
        assert_eq!(ring.page(req.clone()).lines.len(), 1);
        ring.clear();
        assert!(ring.page(req).ring_empty);
    }

    /// 读路径不得懒创建：`try_ring` / `snapshot` / `last_seq` / `clear` 都不建环。
    #[test]
    fn read_paths_do_not_create_rings() {
        let store = RingStore::new(64);
        assert!(store.try_ring("S1").is_none());
        assert!(store.snapshot("S1", 0, 10).is_empty());
        assert_eq!(store.last_seq("S1"), 0);
        store.clear("S1");
        assert!(
            store.try_ring("S1").is_none(),
            "读路径与 clear 都不得为未采集的 serial 建环"
        );
    }

    /// `set_capacity` 必须把新容量下推到**所有**已存在环，不只下次 start 的那个。
    #[test]
    fn set_capacity_reaches_every_existing_ring() {
        let store = RingStore::new(100);
        let a = store.ensure_ring("A");
        let b = store.ensure_ring("B");
        let c = store.ensure_ring("C");
        assert_eq!(a.capacity(), 100);

        store.set_capacity(7);
        for (name, ring) in [("A", &a), ("B", &b), ("C", &c)] {
            assert_eq!(ring.capacity(), store.capacity(), "{name} 必须跟随 store");
            assert_eq!(ring.capacity(), 7);
        }

        // 缩容立即淘汰超出部分
        for i in 0..20 {
            a.push(line(&format!("a{i}")));
            b.push(line(&format!("b{i}")));
        }
        assert_eq!(a.len(), 7);
        assert_eq!(b.len(), 7);

        // 新建的环也按当前 store 容量
        let d = store.ensure_ring("D");
        assert_eq!(d.capacity(), 7);
    }

    /// 容量钳制单点：store 收 0 也归一为 1，并下推到环。
    #[test]
    fn capacity_clamped_at_store_and_pushed_down() {
        let store = RingStore::new(0);
        assert_eq!(store.capacity(), 1);
        let ring = store.ensure_ring("S1");
        assert_eq!(ring.capacity(), 1);
        store.set_capacity(0);
        assert_eq!(store.capacity(), 1);
        assert_eq!(ring.capacity(), 1);
    }

    /// 已存在的环在 `ensure_ring` 时同步到当前 store 容量（start 复用的路径）。
    #[test]
    fn ensure_ring_resyncs_existing_ring_capacity() {
        let store = RingStore::new(10);
        let first = store.ensure_ring("S1");
        store.set_capacity(3);
        let again = store.ensure_ring("S1");
        assert!(Arc::ptr_eq(&first, &again), "同一 serial 复用同一环");
        assert_eq!(again.capacity(), 3);
    }
}
