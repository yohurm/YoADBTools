//! 跨设备先整批拉取。每个作业独占一个目录，每个条目使用数值路径，
//! 原名仅用于设备侧的冲突处理，绝不参与拼接主机路径。

use std::future::Future;
use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;
use yohu_files::FileError;
use yohu_protocol::{ClipboardDeviceSource, TransferRequest};

pub(super) struct Staged {
    dir: PathBuf,
    pub items: Vec<(PathBuf, String)>,
}

impl Drop for Staged {
    fn drop(&mut self) {
        if let Err(err) = std::fs::remove_dir_all(&self.dir) {
            tracing::warn!(error = %err, "清理剪贴板中转目录失败");
        }
    }
}

pub(super) async fn stage<F>(
    root: &Path,
    job_id: u32,
    source: &ClipboardDeviceSource,
    cancel: &CancellationToken,
    mut pull: impl FnMut(TransferRequest) -> F,
) -> Result<Staged, FileError>
where
    F: Future<Output = Result<u32, FileError>>,
{
    std::fs::create_dir_all(root).map_err(|_| FileError::Local(root.display().to_string()))?;
    let dir = root.join(format!("relay-{}-{job_id}", std::process::id()));
    // 独占创建，禁止接管或清理已经存在的目录。
    std::fs::create_dir(&dir).map_err(|_| FileError::Local(dir.display().to_string()))?;
    let mut staged = Staged {
        dir,
        items: Vec::with_capacity(source.items.len()),
    };
    for (index, item) in source.items.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(FileError::Adb(yohu_adb::AdbError::Cancelled));
        }
        // 叶节点必须不存在，adb pull 对目录会创建该节点，对文件会直接写内容。
        let local = staged.dir.join(index.to_string());
        pull(TransferRequest {
            serial: source.serial.clone(),
            local: local.to_string_lossy().into_owned(),
            remote: item.remote.clone(),
            expected_bytes: None,
        })
        .await?;
        staged.items.push((local, item.name.clone()));
    }
    Ok(staged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use yohu_protocol::{ClipboardItem, EntryKind};

    fn source() -> ClipboardDeviceSource {
        let item = |remote: &str, kind| ClipboardItem {
            remote: remote.into(),
            name: "same".into(),
            kind,
            size: 0,
        };
        ClipboardDeviceSource {
            serial: "source".into(),
            generation: 1,
            cut: false,
            items: vec![
                item("/sdcard/a/same", EntryKind::File),
                item("/sdcard/b/same", EntryKind::Dir),
            ],
        }
    }

    fn root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "yohu-relay-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ))
    }

    async fn fake_pull(req: TransferRequest) -> Result<u32, FileError> {
        assert_eq!(req.serial, "source");
        let local = Path::new(&req.local);
        assert!(!local.exists());
        if req.remote.contains("/b/") {
            fs::create_dir(local).unwrap();
            fs::write(local.join("child"), &req.remote).unwrap();
        } else {
            fs::write(local, &req.remote).unwrap();
        }
        Ok(1)
    }

    #[tokio::test]
    async fn same_names_and_concurrent_jobs_are_isolated_including_directories() {
        let root = root();
        let token = CancellationToken::new();
        let a = stage(&root, 1, &source(), &token, fake_pull).await.unwrap();
        let b = stage(&root, 2, &source(), &token, fake_pull).await.unwrap();
        assert_ne!(a.dir, b.dir);
        assert!(stage(&root, 2, &source(), &token, fake_pull).await.is_err());
        drop(a);
        assert_eq!(fs::read_to_string(&b.items[0].0).unwrap(), "/sdcard/a/same");
        assert_eq!(
            fs::read_to_string(b.items[1].0.join("child")).unwrap(),
            "/sdcard/b/same"
        );
        assert_eq!(b.items[0].1, b.items[1].1);
        drop(b);
        fs::remove_dir(root).unwrap();
    }

    #[tokio::test]
    async fn partial_pull_failure_or_cancellation_leaves_no_payload() {
        for cancelled in [false, true] {
            let root = root();
            let token = CancellationToken::new();
            let result = stage(&root, 3, &source(), &token, |req| {
                let child = token.clone();
                async move {
                    if req.remote.contains("/b/") {
                        return Err(FileError::ProgressJoin);
                    }
                    let id = fake_pull(req).await?;
                    if cancelled {
                        child.cancel();
                    }
                    Ok(id)
                }
            })
            .await;
            assert!(result.is_err());
            fs::remove_dir(root).unwrap();
        }
    }
}
