//! 在本机冻结文件快照，整批通过校验后才创建设备目录。回执只包含设备路径。
use sha2::{Digest, Sha256};
use std::future::Future;
use std::io::Read;
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;
use yohu_domain::paste::{PastePlan, PasteRefusal, PasteStep};
use yohu_protocol::{Direction, MirrorPasteOutcome, PasteConflict, TransferRequest};

use super::{complete, jobs::Job, refused, PasteError};
use crate::limits::{MIRROR_STAGE_BYTES, MIRROR_STAGE_FILES, MIRROR_STAGE_ROOT};
use crate::state::AppState;
use crate::tasks::TaskCenter;

struct Task<'a>(&'a TaskCenter, u32);
impl Drop for Task<'_> {
    fn drop(&mut self) {
        self.0.finish(self.1);
    }
}

#[derive(Debug)]
struct Snapshot {
    dir: PathBuf,
    files: Vec<(PathBuf, String)>,
    remote: String,
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.dir) {
            tracing::warn!(%error, "投屏暂存清理失败");
        }
    }
}

fn freeze(
    root: &Path,
    id: u32,
    steps: &[PasteStep],
    cancel: &CancellationToken,
) -> Result<Snapshot, PasteError> {
    if steps.is_empty() {
        return Err(PasteError::Staging);
    }
    if steps.len() > MIRROR_STAGE_FILES {
        return Err(PasteError::TooLarge);
    }
    let dir = root.join(format!("mirror-{}-{id}", std::process::id()));
    std::fs::create_dir_all(root).map_err(|_| PasteError::Staging)?;
    std::fs::create_dir(&dir).map_err(|_| PasteError::Staging)?;
    let mut snapshot = Snapshot {
        dir,
        files: Vec::new(),
        remote: String::new(),
    };
    let mut hash = Sha256::new();
    let mut remaining = MIRROR_STAGE_BYTES;
    for (index, step) in steps.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(PasteError::Cancelled);
        }
        let PasteStep::StageFile { source, name } = step else {
            unreachable!("文件计划只含文件")
        };
        let source = Path::new(source);
        if !source.is_absolute() || !source.is_file() {
            return Err(PasteError::Staging);
        }
        let file = std::fs::File::open(source).map_err(|_| PasteError::Staging)?;
        let mut bytes = Vec::new();
        file.take(remaining + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| PasteError::Staging)?;
        remaining = remaining
            .checked_sub(bytes.len() as u64)
            .ok_or(PasteError::TooLarge)?;
        hash.update((name.len() as u64).to_be_bytes());
        hash.update(name.as_bytes());
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(&bytes);
        let local = snapshot.dir.join(index.to_string());
        std::fs::write(&local, bytes).map_err(|_| PasteError::Staging)?;
        snapshot.files.push((local, name.clone()));
    }
    snapshot.remote = format!("{MIRROR_STAGE_ROOT}/{:x}", hash.finalize());
    Ok(snapshot)
}

async fn upload<F: Future<Output = Result<(), PasteError>>>(
    snapshot: &Snapshot,
    check: impl Fn() -> Result<(), PasteError>,
    mut push: impl FnMut(PathBuf, String) -> F,
) -> Result<String, PasteError> {
    for (local, name) in &snapshot.files {
        check()?;
        push(local.clone(), name.clone()).await?;
    }
    check()?;
    Ok(snapshot.remote.clone())
}

pub(super) async fn run(
    state: &AppState,
    job: &Job<'_>,
    plan: PastePlan,
) -> Result<MirrorPasteOutcome, PasteError> {
    let id =
        state
            .services
            .tasks
            .register(format!("投屏暂存: {}", job.serial), String::new(), None);
    let _task = Task(&state.services.tasks, id);
    let root = state.services.paths.clipboard_dir();
    let steps = plan.steps.clone();
    let cancel = job.token().clone();
    let snapshot = match tokio::task::spawn_blocking(move || freeze(&root, id, &steps, &cancel))
        .await
        .map_err(|_| PasteError::Staging)?
    {
        Err(PasteError::TooLarge) => return Ok(refused(PasteRefusal::TooLarge)),
        result => result?,
    };
    let check = || {
        if job.token().is_cancelled()
            || !state
                .services
                .mirror
                .can_control(job.serial, job.generation())
        {
            return Err(PasteError::Cancelled);
        }
        Ok(())
    };
    check()?;
    let dir = snapshot.remote.as_str();
    state
        .services
        .mutator
        .mkdir(job.serial, dir, job.token().clone())
        .await
        .map_err(PasteError::File)?;
    let path = upload(&snapshot, check, |local, name| async move {
        let target = state
            .services
            .mutator
            .resolve_drop_target(
                job.serial,
                dir,
                &name,
                PasteConflict::Rename,
                job.token().clone(),
            )
            .await
            .map_err(PasteError::File)?;
        check()?;
        let request = TransferRequest {
            serial: job.serial.to_owned(),
            local: local.to_string_lossy().into_owned(),
            remote: target.as_str().to_owned(),
            expected_bytes: None,
        };
        crate::transfer_runs::run_untracked(state, request, Direction::Push, job.token().clone())
            .await
            .map_err(PasteError::File)?;
        Ok(())
    })
    .await?;
    Ok(complete(&plan, Some(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn source_changes_are_isolated_and_failures_never_reveal_a_path() {
        let root = std::env::temp_dir().join(format!("yo-stage-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("source");
        let step = PasteStep::StageFile {
            source: source.to_string_lossy().into_owned(),
            name: "a".into(),
        };
        let cancel = CancellationToken::new();
        let freeze_one = |id| freeze(&root, id, std::slice::from_ref(&step), &cancel);
        std::fs::write(&source, b"1").unwrap();
        let a = freeze_one(1).unwrap();
        std::fs::write(&source, b"2").unwrap();
        let b = freeze_one(2).unwrap();
        assert_ne!(a.remote, b.remote);
        let result = upload(
            &a,
            || Ok(()),
            |path, name| async move {
                assert_eq!(name, "a");
                assert_eq!(std::fs::read(path).unwrap(), b"1");
                Err(PasteError::Staging)
            },
        )
        .await;
        assert!(result.is_err());
        let path = upload(&b, || Ok(()), |_, _| async { Ok(()) })
            .await
            .unwrap();
        assert_eq!(path, b.remote);
        assert!(
            upload(&b, || Err(PasteError::Cancelled), |_, _| async { panic!() })
                .await
                .is_err()
        );
        std::fs::File::create(&source)
            .unwrap()
            .set_len(MIRROR_STAGE_BYTES + 1)
            .unwrap();
        assert!(matches!(freeze_one(3), Err(PasteError::TooLarge)));
        drop((a, b));
        std::fs::remove_file(source).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
