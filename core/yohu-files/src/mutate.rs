//! 危险操作（删除/新建/重命名/复制移动）：core 侧 SafetyRoot + 末段名强制校验。
//!
//! 变更超时只在本文件。`readlink -f` 超时在运输层。
//!
//! 复制/移动（[`FileMutator::copy_batch`]）与删除/新建共用同一把守卫与同一套
//! `finish_shell`：守卫、超时、错误分类只有一个主人（ADR-v6-051 §7.1）。

use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use crate::fault::{file_error_from_adb, FileError};
use crate::guard::{normalize_mut, resolve_and_recheck, sibling_rename, RecheckKind};
use yohu_adb::shell_quote;
use yohu_adb::AdbClient;
use yohu_domain::{join_path, RemotePath, SafetyRoot};
use yohu_protocol::{CopyMode, CopyOutcome, CopySpec, PasteConflict, TransferFault};

const DELETE_TIMEOUT_MS: u64 = 30_000;
const MUTATE_TIMEOUT_MS: u64 = 15_000;
/// `cp -R` 没有字节进度，只能靠超时与取消兜底。
const COPY_TIMEOUT_MS: u64 = 30 * 60 * 1000;
/// 改名冲突的编号上限（`a (1).txt` … `a (64).txt`）。
pub const RENAME_ATTEMPT_LIMIT: u32 = 64;

/// 设备文件变更器。
pub struct FileMutator {
    adb: Arc<AdbClient>,
    safety: SafetyRoot,
}

impl FileMutator {
    pub fn new(adb: Arc<AdbClient>) -> Self {
        Self {
            adb,
            safety: SafetyRoot::default(),
        }
    }

    /// 删除（递归）。**必须通过安全根校验**，用户确认由 UI 负责、core 二次强制。
    pub async fn delete(
        &self,
        serial: &str,
        path: &str,
        cancel: CancellationToken,
    ) -> Result<(), FileError> {
        let normalized = normalize_mut(&self.safety, path)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &normalized,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        finish_shell_ok(
            &self.adb,
            serial,
            &[
                "shell".into(),
                "rm".into(),
                "-rf".into(),
                shell_quote(normalized.as_str()),
            ],
            DELETE_TIMEOUT_MS,
            normalized.as_str(),
            cancel,
        )
        .await
    }

    /// 新建目录（`mkdir -p`）。
    pub async fn mkdir(
        &self,
        serial: &str,
        path: &str,
        cancel: CancellationToken,
    ) -> Result<(), FileError> {
        let normalized = normalize_mut(&self.safety, path)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &normalized,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        finish_shell_ok(
            &self.adb,
            serial,
            &[
                "shell".into(),
                "mkdir".into(),
                "-p".into(),
                shell_quote(normalized.as_str()),
            ],
            MUTATE_TIMEOUT_MS,
            normalized.as_str(),
            cancel,
        )
        .await
    }

    /// 新建空文件（`touch`；已存在则只更新时间）。
    pub async fn create_file(
        &self,
        serial: &str,
        path: &str,
        cancel: CancellationToken,
    ) -> Result<(), FileError> {
        let normalized = normalize_mut(&self.safety, path)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &normalized,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        finish_shell_ok(
            &self.adb,
            serial,
            &[
                "shell".into(),
                "touch".into(),
                shell_quote(normalized.as_str()),
            ],
            MUTATE_TIMEOUT_MS,
            normalized.as_str(),
            cancel,
        )
        .await
    }

    /// 重命名（同目录换名，`mv`）。落点由本方法拼，源与落点各自过安全根。
    /// 设备 `mv` 静默覆盖同名条目，所以落点先问一次占用，不覆盖。
    pub async fn rename(
        &self,
        serial: &str,
        path: &str,
        name: &str,
        cancel: CancellationToken,
    ) -> Result<(), FileError> {
        let source = normalize_mut(&self.safety, path)?;
        let target = sibling_rename(&self.safety, &source, name)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &source,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &target,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        reject_taken(&self.adb, serial, &target, cancel.clone()).await?;
        finish_shell_ok(
            &self.adb,
            serial,
            &[
                "shell".into(),
                "mv".into(),
                shell_quote(source.as_str()),
                shell_quote(target.as_str()),
            ],
            MUTATE_TIMEOUT_MS,
            source.as_str(),
            cancel,
        )
        .await
    }

    /// 设备内批量复制 / 移动（ADR-v6-051 §7.1）。零本机字节。
    ///
    /// 每条独立复核、独立探测落点、独立执行；单条失败不中断整批。
    /// 冲突策略由调用方从设置读入 `spec.conflict`，本层不读设置。
    pub async fn copy_batch(
        &self,
        spec: &CopySpec,
        cancel: CancellationToken,
    ) -> Result<CopyOutcome, FileError> {
        if spec.sources.is_empty() {
            return Err(FileError::EmptyTree(spec.dest_dir.clone()));
        }
        let dest = normalize_mut(&self.safety, &spec.dest_dir)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            &spec.serial,
            &dest,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;

        let mut outcome = CopyOutcome::default();
        for raw in &spec.sources {
            if cancel.is_cancelled() {
                return Err(FileError::Adb(yohu_adb::AdbError::Cancelled));
            }
            match self
                .copy_one(
                    &spec.serial,
                    raw,
                    &dest,
                    spec.mode,
                    spec.conflict,
                    cancel.clone(),
                )
                .await
            {
                Ok(target) => outcome.copied.push(target),
                Err(FileError::AlreadyExists(_)) => {
                    outcome.skipped.push((
                        raw.clone(),
                        TransferFault::AlreadyExists { path: raw.clone() },
                    ));
                }
                Err(other) => outcome
                    .failed
                    .push((raw.clone(), crate::transfer::wire_fault(&other).unwrap_or(
                        TransferFault::RemoteFailed { path: raw.clone() },
                    ))),
            }
        }
        Ok(outcome)
    }

    /// 解析一个粘贴/上传落点，遵守 `files_paste_conflict`（ADR-v6-051 §6.3）。
    ///
    /// 与 [`Self::copy_batch`] 共用同一套探测：设备内 `cp`/`mv` 与跨机 `push`
    /// 的落点规则必须一致，否则「粘贴不覆盖」在跨机路径上就破了。
    ///
    /// - `Rename`：`a (1).txt` … `a (64).txt` 第一个空位
    /// - `Skip`：原落点空闲则原样返回，占用则 `AlreadyExists`
    pub async fn resolve_drop_target(
        &self,
        serial: &str,
        dest_dir: &str,
        name: &str,
        conflict: PasteConflict,
        cancel: CancellationToken,
    ) -> Result<RemotePath, FileError> {
        let dest = normalize_mut(&self.safety, dest_dir)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &dest,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        match conflict {
            PasteConflict::Rename => {
                probe_free_name(&self.adb, serial, &self.safety, &dest, name, cancel).await
            }
            PasteConflict::Skip => {
                let naive = join_path(dest.as_str(), name);
                let candidate = normalize_mut(&self.safety, &naive)?;
                reject_taken(&self.adb, serial, &candidate, cancel).await?;
                Ok(candidate)
            }
        }
    }

    /// 单条复制/移动。返回落点绝对路径。
    async fn copy_one(
        &self,
        serial: &str,
        raw_source: &str,
        dest: &RemotePath,
        mode: CopyMode,
        conflict: PasteConflict,
        cancel: CancellationToken,
    ) -> Result<String, FileError> {
        let source = normalize_mut(&self.safety, raw_source)?;
        resolve_and_recheck(
            &self.adb,
            &self.safety,
            serial,
            &source,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;
        let name = source.file_name();
        let target = match conflict {
            PasteConflict::Rename => {
                probe_free_name(&self.adb, serial, &self.safety, dest, name, cancel.clone()).await?
            }
            PasteConflict::Skip => {
                let naive = join_path(dest.as_str(), name);
                let candidate = normalize_mut(&self.safety, &naive)?;
                reject_taken(&self.adb, serial, &candidate, cancel.clone()).await?;
                candidate
            }
        };
        let argv = match mode {
            CopyMode::Copy => vec![
                "shell".into(),
                "cp".into(),
                "-R".into(),
                shell_quote(source.as_str()),
                shell_quote(target.as_str()),
            ],
            CopyMode::Move => vec![
                "shell".into(),
                "mv".into(),
                shell_quote(source.as_str()),
                shell_quote(target.as_str()),
            ],
        };
        finish_shell_ok(
            &self.adb,
            serial,
            &argv,
            COPY_TIMEOUT_MS,
            source.as_str(),
            cancel,
        )
        .await?;
        Ok(target.as_str().to_string())
    }
}

/// 一次设备侧脚本探到第一个空位（ADR-v6-051 §6.3）。
///
/// 不用逐次 `ls -d`：`a (1).txt` … `a (64).txt` 的探测在一次 exec 内完成。
/// `[ -e ]` 走 shell 内建，不依赖 toybox `test` 的可选位。
/// 找不到空位 → `FileError::AlreadyExists(原始落点)`。
async fn probe_free_name(
    adb: &AdbClient,
    serial: &str,
    safety: &SafetyRoot,
    dest: &RemotePath,
    name: &str,
    cancel: CancellationToken,
) -> Result<RemotePath, FileError> {
    let naive = join_path(dest.as_str(), name);
    let (stem, ext) = split_stem_ext(name);
    let script = format!(
        "c={naive_q}; s={stem_q}; e={ext_q}; d={dest_q}; n=0; \
         while [ $n -lt {limit} ]; do \
           if [ ! -e \"$c\" ]; then printf '%s\\n' \"$c\"; exit 0; fi; \
           n=$((n+1)); c=\"$d/$s ($n)$e\"; \
         done; exit 3",
        naive_q = shell_quote(&naive),
        stem_q = shell_quote(stem),
        ext_q = shell_quote(ext),
        dest_q = shell_quote(dest.as_str()),
        limit = RENAME_ATTEMPT_LIMIT,
    );
    let out = finish_shell(
        adb,
        serial,
        &["shell".into(), script],
        MUTATE_TIMEOUT_MS,
        &naive,
        cancel,
    )
    .await;
    let stdout = match out {
        Ok(stdout) => stdout,
        // 脚本 `exit 3`：编号用尽。按「落点已存在」处理，不覆盖。
        Err(FileError::RemoteFailed(_)) => return Err(FileError::AlreadyExists(naive)),
        Err(other) => return Err(other),
    };
    let chosen = stdout.trim();
    if chosen.is_empty() {
        return Err(FileError::AlreadyExists(naive));
    }
    normalize_mut(safety, chosen)
}

/// `name` → (`stem`, `ext`)。`ext` 含点；无扩展名时为空串。
///
/// 以最后一个 `.` 切分，且该点不在首位（`.gitignore` 视为无扩展名）。
fn split_stem_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(0) | None => (name, ""),
        Some(i) => (&name[..i], &name[i..]),
    }
}

/// 落点占用探测。`ls -d` 的退出码即答案：只有「远端不存在」算空位，其余失败原样上抛。
async fn reject_taken(
    adb: &AdbClient,
    serial: &str,
    target: &RemotePath,
    cancel: CancellationToken,
) -> Result<(), FileError> {
    let probe = finish_shell_ok(
        adb,
        serial,
        &[
            "shell".into(),
            "ls".into(),
            "-d".into(),
            shell_quote(target.as_str()),
        ],
        MUTATE_TIMEOUT_MS,
        target.as_str(),
        cancel,
    )
    .await;
    match probe {
        Ok(()) => Err(FileError::AlreadyExists(target.as_str().to_string())),
        Err(FileError::RemoteNotFound(_)) => Ok(()),
        Err(other) => Err(other),
    }
}

/// 只要成败，不要 stdout。退出码判定仍在 [`finish_shell`]。
async fn finish_shell_ok(
    adb: &AdbClient,
    serial: &str,
    argv: &[String],
    timeout_ms: u64,
    path: &str,
    cancel: CancellationToken,
) -> Result<(), FileError> {
    finish_shell(adb, serial, argv, timeout_ms, path, cancel)
        .await
        .map(|_| ())
}

/// 短 shell 的运输失败与非零退出都收成 `FileError`。传输流的退出码不走这里。
///
/// **退出码判定只在本函数**（`fault::tests::cut_file_judgments_stay_with_owner` 守护）。
/// 返回 stdout，供需要读输出的调用方（落点探测）复用同一判定。
async fn finish_shell(
    adb: &AdbClient,
    serial: &str,
    argv: &[String],
    timeout_ms: u64,
    path: &str,
    cancel: CancellationToken,
) -> Result<String, FileError> {
    let out = adb
        .run(serial, argv, Some(timeout_ms), cancel)
        .await
        .map_err(|e| file_error_from_adb(path, e))?;
    if out.exit_code != 0 {
        return Err(file_error_from_adb(
            path,
            yohu_adb::AdbError::BadExit {
                exit_code: out.exit_code,
                stderr: out.stderr,
            },
        ));
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod split_tests {
    use super::split_stem_ext;

    #[test]
    fn splits_on_last_dot_only() {
        assert_eq!(split_stem_ext("a.txt"), ("a", ".txt"));
        assert_eq!(split_stem_ext("a.b.txt"), ("a.b", ".txt"));
        assert_eq!(split_stem_ext("noext"), ("noext", ""));
        assert_eq!(split_stem_ext(".gitignore"), (".gitignore", ""));
    }

    #[test]
    fn directory_like_name_keeps_trailing_dot_segment() {
        // dir.d 会被当成有扩展名；目录名带点也按同一规则，编号落在点前。
        assert_eq!(split_stem_ext("dir.d"), ("dir", ".d"));
    }
}
