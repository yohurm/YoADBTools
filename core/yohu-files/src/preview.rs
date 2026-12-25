//! 受控文件预览服务。
//!
//! 预览复用文件浏览会话的世代校验、`readlink -f` 复核与传输引擎。它只把文件拉到
//! 应用缓存目录，调用方得到的本地路径永远不是设备原始路径。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use thiserror::Error;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::guard::{normalize_mut, resolve_and_recheck, RecheckKind};
use crate::{FileBrowser, FileError, TransferRunner, TransferSpec};
use yohu_adb::AdbError;
use yohu_domain::{parent_of, RemotePath, SafetyRoot};
use yohu_protocol::{AppEvent, Direction, EntryKind, PreviewKind, PreviewTextFormat, RemoteEntry};

/// 文本预览最大读取量。
pub const PREVIEW_TEXT_LIMIT: u64 = 2 * 1024 * 1024;
/// 图片最大缓存量。
pub const PREVIEW_IMAGE_LIMIT: u64 = 64 * 1024 * 1024;
/// 音频最大缓存量。
pub const PREVIEW_AUDIO_LIMIT: u64 = 256 * 1024 * 1024;
/// 视频最大缓存量。
pub const PREVIEW_VIDEO_LIMIT: u64 = 512 * 1024 * 1024;
/// 完成预览缓存的最长保留时间。
pub const PREVIEW_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// 预览缓存总容量上限。
pub const PREVIEW_CACHE_QUOTA: u64 = 2 * 1024 * 1024 * 1024;

/// 启动时清除未完成文件、过期完成文件，并按修改时间淘汰旧缓存。
pub fn cleanup_preview_cache(cache_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(cache_dir)?;
    for entry in std::fs::read_dir(cache_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("part") {
            remove_if_present(&path)?;
        }
    }
    prune_preview_cache(cache_dir, 0)
}

/// 为即将写入的文件预留空间，保留最新访问的完成缓存。
pub fn prune_preview_cache(cache_dir: &Path, reserve_bytes: u64) -> std::io::Result<()> {
    prune_preview_cache_with_policy(
        cache_dir,
        reserve_bytes,
        PREVIEW_CACHE_TTL,
        PREVIEW_CACHE_QUOTA,
    )
}

fn prune_preview_cache_with_policy(
    cache_dir: &Path,
    reserve_bytes: u64,
    ttl: Duration,
    quota: u64,
) -> std::io::Result<()> {
    std::fs::create_dir_all(cache_dir)?;
    let now = SystemTime::now();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(cache_dir)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = entry.metadata()?;
        if !metadata.is_file() || path.extension().and_then(|ext| ext.to_str()) == Some("part") {
            continue;
        }
        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if now.duration_since(modified).unwrap_or_default() > ttl {
            remove_if_present(&path)?;
            continue;
        }
        files.push((path, metadata.len(), modified));
    }

    let target = quota.saturating_sub(reserve_bytes);
    let mut total = files.iter().map(|(_, size, _)| *size).sum::<u64>();
    files.sort_by_key(|(_, _, modified)| *modified);
    for (path, size, _) in files {
        if total <= target {
            break;
        }
        remove_if_present(&path)?;
        total = total.saturating_sub(size);
    }
    Ok(())
}

fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// 文件在预览链路中的静态信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFile {
    pub serial: String,
    pub path: String,
    pub name: String,
    pub kind: PreviewKind,
    pub mime: Option<String>,
    pub text_format: Option<PreviewTextFormat>,
    pub size: u64,
    pub cache_path: PathBuf,
}

/// 文件预览服务错误。`File` 保留已有安全分类，其余是稳定预览分类。
#[derive(Debug, Error)]
pub enum PreviewError {
    #[error("文件服务错误: {0}")]
    File(#[from] FileError),
    #[error("预览文件超过 {limit} 字节")]
    TooLarge { limit: u64 },
    #[error("文件不是普通文件: {0}")]
    NotAFile(String),
    #[error("不支持预览此文件")]
    Unsupported,
    #[error("预览缓存操作失败: {0}")]
    Cache(String),
    #[error("预览文件编码无法识别")]
    Encoding,
}

impl PreviewError {
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::File(FileError::Adb(AdbError::Cancelled)))
    }
}

/// 预览服务。缓存根由组合根传入，避免 core 依赖 Tauri 路径 API。
#[derive(Clone)]
pub struct PreviewService {
    browser: FileBrowser,
    transfers: TransferRunner,
    cache_dir: Arc<PathBuf>,
    safety: SafetyRoot,
}

impl PreviewService {
    pub fn new(browser: FileBrowser, transfers: TransferRunner, cache_dir: PathBuf) -> Self {
        Self {
            browser,
            transfers,
            cache_dir: Arc::new(cache_dir),
            safety: SafetyRoot::default(),
        }
    }

    pub fn cache_dir(&self) -> &Path {
        self.cache_dir.as_path()
    }

    /// 浏览父目录并确认条目仍是当前会话下的同一个文件。
    pub async fn inspect(
        &self,
        serial: &str,
        path: &str,
        generation: u64,
        cancel: CancellationToken,
    ) -> Result<PreviewFile, PreviewError> {
        let normalized = normalize_mut(&self.safety, path)?;
        resolve_and_recheck(
            &self.browser.adb,
            &self.safety,
            serial,
            &normalized,
            RecheckKind::Descendant,
            cancel.clone(),
        )
        .await?;

        self.browser.ensure_generation(serial, generation)?;
        let parent = parent_of(normalized.as_str())
            .ok_or_else(|| FileError::Path(normalized.as_str().to_string()))?;
        let entries = self
            .browser
            .list(serial, &parent, generation, cancel)
            .await?;
        let name = normalized.file_name().to_string();
        let entry = entries
            .into_iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| FileError::RemoteNotFound(normalized.as_str().to_string()))?;
        self.classify(serial, normalized, entry)
    }

    fn classify(
        &self,
        serial: &str,
        path: RemotePath,
        entry: RemoteEntry,
    ) -> Result<PreviewFile, PreviewError> {
        if entry.kind != EntryKind::File {
            return Err(PreviewError::NotAFile(path.as_str().to_string()));
        }
        let (kind, mime, text_format, limit) = classify_name(&entry.name);
        if kind == PreviewKind::Unsupported {
            return Err(PreviewError::Unsupported);
        }
        if entry.size > limit {
            return Err(PreviewError::TooLarge { limit });
        }
        let cache_path = self.cache_path(serial, path.as_str(), entry.size, &entry);
        Ok(PreviewFile {
            serial: serial.to_string(),
            path: path.as_str().to_string(),
            name: entry.name,
            kind,
            mime,
            text_format,
            size: entry.size,
            cache_path,
        })
    }

    fn cache_path(&self, serial: &str, path: &str, size: u64, entry: &RemoteEntry) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        serial.hash(&mut hasher);
        path.hash(&mut hasher);
        size.hash(&mut hasher);
        entry.mtime.hash(&mut hasher);
        entry.name.hash(&mut hasher);
        let extension = Path::new(&entry.name)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|ext| !ext.is_empty())
            .map(|ext| format!(".{ext}"))
            .unwrap_or_default();
        self.cache_dir
            .join(format!("{:016x}{extension}", hasher.finish()))
    }

    /// 拉取到应用缓存。已有完整缓存直接命中，不复用 `.part` 文件。
    pub async fn materialize<F>(
        &self,
        file: &PreviewFile,
        id: u32,
        cancel: CancellationToken,
        mut on_progress: F,
    ) -> Result<PathBuf, PreviewError>
    where
        F: FnMut(u64, Option<u64>) + Send,
    {
        if let Ok(meta) = tokio::fs::metadata(&file.cache_path).await {
            if meta.is_file() && meta.len() == file.size {
                let _ = touch_cache_file(&file.cache_path, meta.len()).await;
                on_progress(file.size, Some(file.size));
                return Ok(file.cache_path.clone());
            }
        }
        tokio::fs::create_dir_all(self.cache_dir.as_path())
            .await
            .map_err(|err| PreviewError::Cache(err.kind().to_string()))?;
        prune_preview_cache(self.cache_dir.as_path(), file.size)
            .map_err(|err| PreviewError::Cache(err.kind().to_string()))?;
        let part = file.cache_path.with_file_name(format!(
            "{}.{}.part",
            file.cache_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("preview"),
            id
        ));
        let _ = tokio::fs::remove_file(&part).await;
        let (sink, mut events) = mpsc::channel(16);
        let run = self.transfers.run(
            TransferSpec {
                id,
                serial: file.serial.clone(),
                direction: Direction::Pull,
                local: part.to_string_lossy().into_owned(),
                remote: file.path.clone(),
                expected_bytes: Some(file.size),
            },
            cancel.clone(),
            sink,
        );
        tokio::pin!(run);
        let transfer_result = loop {
            tokio::select! {
                result = &mut run => {
                    break result;
                }
                event = events.recv() => {
                    if let Some(AppEvent::TransferProgress(progress)) = event {
                        on_progress(progress.bytes, progress.total);
                    }
                }
            }
        };
        if let Err(error) = transfer_result {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(PreviewError::File(error));
        }
        if cancel.is_cancelled() {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(PreviewError::File(FileError::Adb(AdbError::Cancelled)));
        }
        match tokio::fs::metadata(&part).await {
            Ok(metadata) if metadata.is_file() && metadata.len() == file.size => {}
            Ok(_) => {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(PreviewError::Cache("缓存文件大小校验失败".into()));
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(PreviewError::Cache(error.kind().to_string()));
            }
        }
        if let Err(error) = tokio::fs::rename(&part, &file.cache_path).await {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(PreviewError::Cache(error.kind().to_string()));
        }
        if let Err(error) = prune_preview_cache(self.cache_dir.as_path(), 0) {
            tracing::debug!(error = %error, "预览缓存淘汰未完成");
        }
        Ok(file.cache_path.clone())
    }

    /// 读取已经缓存的文本，最多读取 `PREVIEW_TEXT_LIMIT` 字节。
    pub async fn read_text(&self, path: &Path) -> Result<(String, bool), PreviewError> {
        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(|err| PreviewError::Cache(err.kind().to_string()))?;
        let mut bytes = Vec::with_capacity(PREVIEW_TEXT_LIMIT as usize + 1);
        let mut chunk = [0_u8; 16 * 1024];
        while (bytes.len() as u64) <= PREVIEW_TEXT_LIMIT {
            let count = file
                .read(&mut chunk)
                .await
                .map_err(|err| PreviewError::Cache(err.kind().to_string()))?;
            if count == 0 {
                break;
            }
            bytes.extend_from_slice(&chunk[..count]);
            if bytes.len() as u64 > PREVIEW_TEXT_LIMIT {
                break;
            }
        }
        let truncated = bytes.len() as u64 > PREVIEW_TEXT_LIMIT;
        if truncated {
            bytes.truncate(PREVIEW_TEXT_LIMIT as usize);
        }
        let text = match decode_text(&bytes) {
            Ok(text) => text,
            Err(PreviewError::Encoding) if truncated => decode_truncated_utf8(&bytes)?,
            Err(error) => return Err(error),
        };
        Ok((text, truncated))
    }

    pub async fn clear(&self, path: &Path) -> Result<(), PreviewError> {
        if !path.starts_with(self.cache_dir.as_path()) {
            return Err(PreviewError::Cache("缓存路径无效".into()));
        }
        match tokio::fs::remove_file(path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(PreviewError::Cache(err.kind().to_string())),
        }
    }
}

async fn touch_cache_file(path: &Path, size: u64) -> Result<(), PreviewError> {
    let file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .await
        .map_err(|err| PreviewError::Cache(err.kind().to_string()))?;
    file.set_len(size)
        .await
        .map_err(|err| PreviewError::Cache(err.kind().to_string()))
}

fn classify_name(name: &str) -> (PreviewKind, Option<String>, Option<PreviewTextFormat>, u64) {
    let extension = Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let text = match extension.as_str() {
        "txt" | "log" | "csv" => Some(("text/plain", PreviewTextFormat::Plain)),
        "md" | "markdown" => Some(("text/markdown", PreviewTextFormat::Markdown)),
        "html" | "htm" => Some(("text/html", PreviewTextFormat::Html)),
        "xml" => Some(("application/xml", PreviewTextFormat::Xml)),
        "json" => Some(("application/json", PreviewTextFormat::Code)),
        "yaml" | "yml" => Some(("application/yaml", PreviewTextFormat::Code)),
        "ini" | "cfg" | "conf" | "properties" => Some(("text/plain", PreviewTextFormat::Code)),
        "rs" | "ts" | "tsx" | "js" | "jsx" | "css" | "scss" | "less" | "toml" | "sh" | "bat"
        | "ps1" | "py" | "rb" | "go" | "java" | "kt" | "c" | "h" | "cpp" | "hpp" | "cs" | "php"
        | "sql" | "swift" | "lua" | "pl" | "r" | "vb" | "mdx" => {
            Some(("text/plain", PreviewTextFormat::Code))
        }
        _ => None,
    };
    if let Some((mime, format)) = text {
        return (
            PreviewKind::Text,
            Some(mime.into()),
            Some(format),
            PREVIEW_TEXT_LIMIT,
        );
    }
    let image = match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "ico" => Some("image/x-icon"),
        _ => None,
    };
    if let Some(mime) = image {
        return (
            PreviewKind::Image,
            Some(mime.into()),
            None,
            PREVIEW_IMAGE_LIMIT,
        );
    }
    let audio = match extension.as_str() {
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "ogg" | "oga" => Some("audio/ogg"),
        "m4a" => Some("audio/mp4"),
        "flac" => Some("audio/flac"),
        _ => None,
    };
    if let Some(mime) = audio {
        return (
            PreviewKind::Audio,
            Some(mime.into()),
            None,
            PREVIEW_AUDIO_LIMIT,
        );
    }
    let video = match extension.as_str() {
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"),
        "mkv" => Some("video/x-matroska"),
        "avi" => Some("video/x-msvideo"),
        _ => None,
    };
    if let Some(mime) = video {
        return (
            PreviewKind::Video,
            Some(mime.into()),
            None,
            PREVIEW_VIDEO_LIMIT,
        );
    }
    (PreviewKind::Unsupported, None, None, 0)
}

fn decode_text(bytes: &[u8]) -> Result<String, PreviewError> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(bytes[3..].to_vec()).map_err(|_| PreviewError::Encoding);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], false);
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| PreviewError::Encoding)
}

fn decode_truncated_utf8(bytes: &[u8]) -> Result<String, PreviewError> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_text(bytes);
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(&bytes[3..]).into_owned());
    }
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> Result<String, PreviewError> {
    let (pairs, tail) = bytes.as_chunks::<2>();
    if !tail.is_empty() {
        return Err(PreviewError::Encoding);
    }
    let decode = if little_endian {
        u16::from_le_bytes
    } else {
        u16::from_be_bytes
    };
    let units = pairs.iter().copied().map(decode).collect::<Vec<_>>();
    String::from_utf16(&units).map_err(|_| PreviewError::Encoding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;

    #[test]
    fn classifies_preview_extensions_case_insensitively() {
        let (kind, mime, format, limit) = classify_name("README.MD");
        assert_eq!(kind, PreviewKind::Text);
        assert_eq!(mime.as_deref(), Some("text/markdown"));
        assert_eq!(format, Some(PreviewTextFormat::Markdown));
        assert_eq!(limit, PREVIEW_TEXT_LIMIT);

        let (_, _, format, _) = classify_name("main.TS");
        assert_eq!(format, Some(PreviewTextFormat::Code));

        let (kind, mime, _, _) = classify_name("clip.MP4");
        assert_eq!(kind, PreviewKind::Video);
        assert_eq!(mime.as_deref(), Some("video/mp4"));
    }

    #[test]
    fn decodes_utf8_bom_and_utf16() {
        assert_eq!(decode_text(&[0xEF, 0xBB, 0xBF, b'a']).unwrap(), "a");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'a', 0]).unwrap(), "a");
        assert_eq!(decode_text(&[0xFE, 0xFF, 0, b'a']).unwrap(), "a");
    }

    #[test]
    fn utf16_preserves_surrogate_pairs_and_rejects_partial_units() {
        for little_endian in [true, false] {
            let mut bytes = if little_endian {
                vec![0xFF, 0xFE]
            } else {
                vec![0xFE, 0xFF]
            };
            for unit in "日志📄".encode_utf16() {
                bytes.extend(if little_endian {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            assert_eq!(decode_text(&bytes).unwrap(), "日志📄");
            for missing in [1, 2] {
                assert!(matches!(
                    decode_text(&bytes[..bytes.len() - missing]),
                    Err(PreviewError::Encoding)
                ));
            }
        }
    }

    #[test]
    fn cache_cleanup_removes_parts_and_expired_files() {
        let root = std::env::temp_dir().join(format!("yohu-preview-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("cache root");
        std::fs::write(root.join("pending.1.part"), b"partial").expect("part");
        let stale = root.join("stale.txt");
        std::fs::write(&stale, b"old").expect("stale");
        let old = SystemTime::now() - PREVIEW_CACHE_TTL - Duration::from_secs(1);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&stale)
            .expect("stale file")
            .set_times(FileTimes::new().set_modified(old))
            .expect("set stale time");
        let fresh = root.join("fresh.txt");
        std::fs::write(&fresh, b"new").expect("fresh");

        cleanup_preview_cache(&root).expect("cleanup");

        assert!(!root.join("pending.1.part").exists());
        assert!(!stale.exists());
        assert!(fresh.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn cache_prune_keeps_newest_files_under_quota() {
        let root = std::env::temp_dir().join(format!("yohu-preview-quota-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("cache root");
        let old = root.join("old.bin");
        let new = root.join("new.bin");
        std::fs::write(&old, b"old").expect("old");
        std::fs::write(&new, b"new").expect("new");
        let old_time = SystemTime::now() - Duration::from_secs(10);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&old)
            .expect("old file")
            .set_times(FileTimes::new().set_modified(old_time))
            .expect("set old time");

        prune_preview_cache_with_policy(&root, 0, Duration::from_secs(60), 3).expect("prune");

        assert!(!old.exists());
        assert!(new.exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
