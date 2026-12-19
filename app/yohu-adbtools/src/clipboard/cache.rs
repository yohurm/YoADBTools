//! 启动时只回收本应用创建、所属进程已退出的剪贴板缓存。
//! 未识别的历史目录与其它实例的中转作业不参与清理。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn owner_pid(name: &str) -> Option<u32> {
    let mut parts = name.split('-');
    if !matches!(parts.next()?, "copy" | "relay" | "mirror") {
        return None;
    }
    let pid = parts.next()?.parse::<u32>().ok()?;
    parts.next()?.parse::<u64>().ok()?;
    (pid != 0 && parts.next().is_none()).then_some(pid)
}

pub(crate) fn cleanup_stale(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let candidates: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let pid = owner_pid(entry.file_name().to_str()?)?;
            Some((pid, entry.path()))
        })
        .collect();
    if candidates.is_empty() {
        return;
    }
    // 先枚举候选，后取进程快照，避免把扫描期间刚启动的新实例当残留。
    let live = crate::exit::snapshot_processes()
        .into_iter()
        .map(|row| row.pid)
        .collect();
    remove_stale(candidates, &live);
}

fn remove_stale(candidates: Vec<(u32, PathBuf)>, live: &HashSet<u32>) {
    // 快照失败或缺失当前进程时，保留全部缓存。
    if !live.contains(&std::process::id()) {
        return;
    }
    for (pid, path) in candidates {
        if !live.contains(&pid) {
            if let Err(err) = std::fs::remove_dir_all(&path) {
                tracing::warn!(error = %err, "清理残留剪贴板缓存失败");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_known_session_names_are_candidates() {
        assert_eq!(owner_pid("copy-12-34"), Some(12));
        assert_eq!(owner_pid("relay-21-43"), Some(21));
        assert_eq!(owner_pid("mirror-13-4"), Some(13));
        for name in [
            "1234",
            "history-3-1",
            "relay-S1",
            "relay-0-0",
            "copy-4-2-extra",
        ] {
            assert_eq!(owner_pid(name), None);
        }
    }

    #[test]
    fn cleanup_preserves_other_instances_and_fails_closed_without_a_snapshot() {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("yohu-cache-test-{pid}"));
        fs::create_dir(&root).unwrap();
        let active = root.join("copy-8-2");
        let stale = root.join("relay-9-4");
        fs::create_dir(&active).unwrap();
        fs::create_dir(&stale).unwrap();
        let candidates = vec![(8, active.clone()), (9, stale.clone())];
        remove_stale(candidates.clone(), &HashSet::new());
        assert!(stale.is_dir());
        remove_stale(candidates, &HashSet::from([pid, 8]));
        assert!(!stale.exists());
        fs::remove_dir(active).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
