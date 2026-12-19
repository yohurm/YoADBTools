//! 一次文件写入对应一个独立的选择。浏览世代和条目完全相同的两次剪切也有不同的寿命。

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use yohu_protocol::{ClipboardDeviceSource, ClipboardSnapshot};

use super::ClipboardError;

const AVAILABLE: u8 = 0;
const PASTING: u8 = 1;
const CONSUMED: u8 = 2;

pub(super) struct Selection {
    source: ClipboardDeviceSource,
    state: AtomicU8,
}

impl Selection {
    pub(super) fn new(source: ClipboardDeviceSource) -> Self {
        Self {
            source,
            state: AtomicU8::new(AVAILABLE),
        }
    }
}

/// 只有文件页粘贴取走一次剪切资格。失败、取消、回执丢失或有条目跳过时自动归还。
pub(crate) struct CutLease(Arc<Selection>);

impl CutLease {
    pub(crate) fn consume(self) {
        self.0.state.store(CONSUMED, Ordering::Release);
    }
}

impl Drop for CutLease {
    fn drop(&mut self) {
        let _ =
            self.0
                .state
                .compare_exchange(PASTING, AVAILABLE, Ordering::AcqRel, Ordering::Acquire);
    }
}

pub(crate) struct FileSnapshot {
    pub snapshot: ClipboardSnapshot,
    pub cut: Option<CutLease>,
}

/// 同一系统对象与原始写入清单均要匹配。剪切已用完时还要屏蔽派生的路径文本和本机路径，
/// 否则下一次 Ctrl+V 会把它们当成另一种来源继续复制。
pub(super) fn checked_snapshot(
    mut snapshot: ClipboardSnapshot,
    current: Option<&Arc<Selection>>,
    reserve_cut: bool,
) -> Result<FileSnapshot, ClipboardError> {
    let mut cut = None;
    if let Some(source) = snapshot.device.as_ref().filter(|s| !s.items.is_empty()) {
        match current.filter(|selection| &selection.source == source) {
            None => snapshot = ClipboardSnapshot::default(),
            Some(selection) if source.cut => {
                let state = if reserve_cut {
                    match selection.state.compare_exchange(
                        AVAILABLE,
                        PASTING,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        Ok(_) => {
                            cut = Some(CutLease(Arc::clone(selection)));
                            AVAILABLE
                        }
                        Err(PASTING) => return Err(ClipboardError::Busy),
                        Err(state) => state,
                    }
                } else {
                    selection.state.load(Ordering::Acquire)
                };
                if state == CONSUMED {
                    snapshot = ClipboardSnapshot::default();
                }
            }
            Some(_) => {}
        }
    }
    Ok(FileSnapshot { snapshot, cut })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yohu_protocol::{ClipboardItem, EntryKind};

    fn selection(cut: bool) -> Arc<Selection> {
        Arc::new(Selection::new(ClipboardDeviceSource {
            serial: "S1".into(),
            generation: 7,
            cut,
            items: vec![ClipboardItem {
                remote: "/sdcard/a".into(),
                name: "a".into(),
                kind: EntryKind::File,
                size: 1,
            }],
        }))
    }

    fn snapshot(owner: &Selection) -> ClipboardSnapshot {
        ClipboardSnapshot {
            device: Some(owner.source.clone()),
            host_paths: vec!["C:/cache/a".into()],
            text: Some("/sdcard/a".into()),
        }
    }

    #[test]
    fn only_the_original_cut_is_spent_even_after_an_identical_new_cut() {
        let old = selection(true);
        let next = selection(true);
        let read = |owner: &Arc<Selection>| checked_snapshot(snapshot(owner), Some(owner), true);
        let job = read(&old).unwrap().cut.unwrap();
        assert!(matches!(read(&old), Err(ClipboardError::Busy)));
        job.consume();
        assert!(read(&old).unwrap().snapshot.is_empty());
        assert!(read(&next).unwrap().cut.is_some());
    }

    #[test]
    fn cancelled_cut_is_retryable_and_preview_never_reserves() {
        let owner = selection(true);
        let read = |reserve| checked_snapshot(snapshot(&owner), Some(&owner), reserve).unwrap();
        assert!(read(false).cut.is_none());
        drop(read(true));
        assert!(read(true).cut.is_some());
    }

    #[test]
    fn replaced_platform_owner_and_modified_payload_cannot_authorize_move() {
        let owner = selection(true);
        let stale = checked_snapshot(snapshot(&owner), None, true).unwrap();
        assert!(stale.snapshot.is_empty());
        let mut edited = snapshot(&owner);
        edited.device.as_mut().unwrap().items[0].remote = "/sdcard/other".into();
        let changed = checked_snapshot(edited, Some(&owner), true).unwrap();
        assert!(changed.snapshot.is_empty());
        assert!(changed.cut.is_none());
    }

    #[test]
    fn copies_remain_available_and_external_host_files_still_work() {
        let owner = selection(false);
        for _ in 0..2 {
            let read = checked_snapshot(snapshot(&owner), Some(&owner), true).unwrap();
            assert_eq!(read.snapshot, snapshot(&owner));
            assert!(read.cut.is_none());
        }
        let mut host = snapshot(&owner);
        host.device = None;
        assert_eq!(
            checked_snapshot(host.clone(), None, true).unwrap().snapshot,
            host
        );
    }
}
