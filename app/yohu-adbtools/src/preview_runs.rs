//! 文件预览作业的发号、取消、缓存描述符与事件投影。

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;

use yohu_files::{cleanup_preview_cache, PreviewError, PreviewService};
use yohu_protocol::{
    AppEvent, PreviewDescriptor, PreviewFault, PreviewKind, PreviewProgress, PreviewRequest,
    PreviewState, PreviewTextFormat, PreviewTicket,
};

use crate::state::AppState;
use crate::tasks::TaskCenter;

#[derive(Clone)]
pub struct PreviewRuns {
    cancels: Arc<Mutex<HashMap<u32, CancellationToken>>>,
    descriptors: Arc<Mutex<HashMap<u32, PreviewDescriptor>>>,
    next: Arc<AtomicU32>,
}

/// 启动时清理上次进程留下的未完成预览文件。完成缓存不受影响。
pub fn cleanup_stale(cache_dir: &Path) {
    if let Err(error) = cleanup_preview_cache(cache_dir) {
        tracing::debug!(path = %cache_dir.display(), error = %error, "清理预览缓存失败");
    }
}

impl PreviewRuns {
    fn lock_cancels(&self) -> std::sync::MutexGuard<'_, HashMap<u32, CancellationToken>> {
        self.cancels.lock().expect("preview lock poisoned")
    }

    fn lock_descriptors(&self) -> std::sync::MutexGuard<'_, HashMap<u32, PreviewDescriptor>> {
        self.descriptors
            .lock()
            .expect("preview descriptor lock poisoned")
    }

    pub fn new() -> Self {
        Self {
            cancels: Arc::new(Mutex::new(HashMap::new())),
            descriptors: Arc::new(Mutex::new(HashMap::new())),
            next: Arc::new(AtomicU32::new(0)),
        }
    }

    fn allocate(
        &self,
        parent: &CancellationToken,
        task: Option<(Arc<TaskCenter>, u32)>,
    ) -> PreviewGuard {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let cancel = parent.child_token();
        self.lock_cancels().insert(id, cancel.clone());
        PreviewGuard {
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
        self.lock_descriptors().remove(&id);
    }

    pub fn get(&self, id: u32) -> Option<PreviewDescriptor> {
        self.lock_descriptors().get(&id).cloned()
    }

    pub fn clear_descriptor(&self, id: u32) -> Option<PreviewDescriptor> {
        self.lock_descriptors().remove(&id)
    }

    /// 发号并异步执行，不阻塞 invoke。调用前必须已通过设备在线检查。
    pub fn start(&self, app: AppHandle, req: PreviewRequest) -> PreviewTicket {
        let state = app.state::<AppState>();
        let task_id = state.services.tasks.register(
            format!("预览: {}", req.path),
            "读取并缓存文件".into(),
            None,
        );
        let guard = self.allocate(
            &state.shared.root_cancel,
            Some((Arc::clone(&state.services.tasks), task_id)),
        );
        let ticket = PreviewTicket {
            id: guard.id,
            serial: req.serial.clone(),
            generation: req.generation,
        };
        emit(
            &state,
            PreviewProgress {
                id: ticket.id,
                serial: ticket.serial.clone(),
                generation: ticket.generation,
                state: PreviewState::Queued,
                preview_kind: None,
                bytes: 0,
                total: None,
                fault: None,
            },
        );
        let runs = self.clone();
        let service = state.services.preview.clone();
        tauri::async_runtime::spawn(async move {
            let id = guard.id;
            let result = run_preview(
                &service,
                &req,
                id,
                guard.cancel.clone(),
                |bytes, total, kind| {
                    emit(
                        &app.state::<AppState>(),
                        PreviewProgress {
                            id,
                            serial: req.serial.clone(),
                            generation: req.generation,
                            state: PreviewState::Running,
                            preview_kind: Some(kind),
                            bytes,
                            total,
                            fault: None,
                        },
                    );
                },
            )
            .await;
            let state = app.state::<AppState>();
            match result {
                Ok(descriptor) => {
                    let kind = descriptor.kind;
                    let bytes = descriptor.size;
                    runs.lock_descriptors().insert(id, descriptor);
                    emit_reliable(
                        &state,
                        PreviewProgress {
                            id,
                            serial: req.serial.clone(),
                            generation: req.generation,
                            state: PreviewState::Ready,
                            preview_kind: Some(kind),
                            bytes,
                            total: Some(bytes),
                            fault: None,
                        },
                    )
                    .await;
                }
                Err(error) => {
                    let cancelled = guard.cancel.is_cancelled() || error_is_cancelled(&error);
                    emit_reliable(
                        &state,
                        PreviewProgress {
                            id,
                            serial: req.serial.clone(),
                            generation: req.generation,
                            state: if cancelled {
                                PreviewState::Cancelled
                            } else if matches!(&error, PreviewError::Unsupported) {
                                PreviewState::Unsupported
                            } else {
                                PreviewState::Failed
                            },
                            preview_kind: None,
                            bytes: 0,
                            total: None,
                            fault: Some(preview_fault(&req.serial, error)),
                        },
                    )
                    .await;
                }
            }
        });
        ticket
    }
}

struct PreviewGuard {
    id: u32,
    cancel: CancellationToken,
    runs: PreviewRuns,
    task: Option<(Arc<TaskCenter>, u32)>,
}

impl Drop for PreviewGuard {
    fn drop(&mut self) {
        self.runs.lock_cancels().remove(&self.id);
        self.cancel.cancel();
        if let Some((tasks, id)) = &self.task {
            tasks.finish(*id);
        }
    }
}

async fn run_preview<F>(
    service: &PreviewService,
    req: &PreviewRequest,
    id: u32,
    cancel: CancellationToken,
    mut on_progress: F,
) -> Result<PreviewDescriptor, PreviewError>
where
    F: FnMut(u64, Option<u64>, PreviewKind) + Send,
{
    let file = service
        .inspect(&req.serial, &req.path, req.generation, cancel.clone())
        .await?;
    on_progress(0, Some(file.size), file.kind);
    let cache_path = service
        .materialize(&file, id, cancel, |bytes, total| {
            on_progress(bytes, total, file.kind)
        })
        .await?;
    let text = if file.kind == PreviewKind::Text {
        let (source, truncated) = service.read_text(&cache_path).await?;
        let text = render_text(&source, file.text_format);
        Some((text, truncated))
    } else {
        None
    };
    Ok(PreviewDescriptor {
        id,
        name: file.name,
        kind: file.kind,
        mime: file.mime,
        size: file.size,
        text_format: file.text_format,
        text: text.as_ref().map(|(value, _)| value.clone()),
        truncated: text
            .as_ref()
            .map(|(_, truncated)| *truncated)
            .unwrap_or(false),
        asset_path: Some(cache_path.to_string_lossy().into_owned()),
    })
}

fn render_text(source: &str, format: Option<PreviewTextFormat>) -> String {
    match format {
        Some(PreviewTextFormat::Code | PreviewTextFormat::Xml) => preserve_code_lines(source),
        Some(PreviewTextFormat::Markdown) => {
            yohu_textparsing::to_plain(source, yohu_textparsing::TextFormat::Markdown)
        }
        Some(PreviewTextFormat::Html) => {
            yohu_textparsing::to_plain(source, yohu_textparsing::TextFormat::Html)
        }
        Some(PreviewTextFormat::Plain) | None => {
            yohu_textparsing::to_plain(source, yohu_textparsing::TextFormat::Plain)
        }
    }
}

/// 代码预览保留换行、缩进和空行，只统一平台换行符。普通文本继续使用共享规整引擎。
fn preserve_code_lines(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\r', "\n")
}

fn error_is_cancelled(error: &PreviewError) -> bool {
    error.is_cancelled()
}

fn preview_fault(serial: &str, error: PreviewError) -> PreviewFault {
    match error {
        PreviewError::File(file) => match file {
            yohu_files::FileError::NotAttached => PreviewFault::NotAttached,
            yohu_files::FileError::RemoteNotFound(_) => PreviewFault::RemoteNotFound,
            yohu_files::FileError::PermissionDenied(_) => PreviewFault::PermissionDenied,
            yohu_files::FileError::Adb(yohu_adb::AdbError::DeviceOffline(_))
            | yohu_files::FileError::Adb(yohu_adb::AdbError::NotOnline(_)) => {
                PreviewFault::DeviceOffline {
                    serial: serial.to_string(),
                }
            }
            yohu_files::FileError::Adb(yohu_adb::AdbError::Timeout) => PreviewFault::Timeout,
            yohu_files::FileError::Adb(yohu_adb::AdbError::Cancelled) => PreviewFault::Cancelled,
            _ => PreviewFault::Internal,
        },
        PreviewError::TooLarge { limit } => PreviewFault::TooLarge { limit },
        PreviewError::NotAFile(_) => PreviewFault::NotAFile,
        PreviewError::Unsupported => PreviewFault::Unsupported,
        PreviewError::Cache(_) => PreviewFault::Cache,
        PreviewError::Encoding => PreviewFault::Encoding,
    }
}

fn emit(state: &AppState, progress: PreviewProgress) {
    state.emit_event(AppEvent::PreviewProgress(progress));
}

async fn emit_reliable(state: &AppState, progress: PreviewProgress) {
    let _ = state
        .shared
        .event_tx
        .send(AppEvent::PreviewProgress(progress))
        .await;
}

pub fn cancel(state: &AppState, id: u32) {
    state.jobs.preview_runs.cancel(id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_markup_through_shared_text_engine() {
        assert_eq!(
            render_text("<p>hello</p>", Some(PreviewTextFormat::Html)),
            "hello"
        );
        assert_eq!(
            render_text("# hello", Some(PreviewTextFormat::Markdown)),
            "hello"
        );
    }

    #[test]
    fn code_preview_preserves_multiple_lines_and_indentation() {
        let source = "fn main() {\r\n    println!(\"one\");\r\n\r\n    println!(\"two\");\r\n}";
        assert_eq!(
            render_text(source, Some(PreviewTextFormat::Code)),
            "fn main() {\n    println!(\"one\");\n\n    println!(\"two\");\n}"
        );
    }

    #[test]
    fn xml_preview_keeps_entities_whitespace_and_cdata() {
        let xml =
            "<root>\r\n\t<node text=\"a  &gt; b\"/>\r\n\r\n  <![CDATA[<keep/>]]>\r</root>\r\n";
        assert_eq!(
            render_text(xml, Some(PreviewTextFormat::Xml)),
            "<root>\n\t<node text=\"a  &gt; b\"/>\n\n  <![CDATA[<keep/>]]>\n</root>\n"
        );
    }

    #[test]
    fn cancel_releases_descriptor_without_touching_cache_files() {
        let runs = PreviewRuns::new();
        runs.lock_descriptors().insert(
            9,
            PreviewDescriptor {
                id: 9,
                name: "a.txt".into(),
                kind: PreviewKind::Text,
                mime: Some("text/plain".into()),
                size: 1,
                text_format: Some(PreviewTextFormat::Plain),
                text: Some("a".into()),
                truncated: false,
                asset_path: Some("cache/previews/a.txt".into()),
            },
        );

        runs.cancel(9);

        assert!(runs.get(9).is_none());
    }
}
