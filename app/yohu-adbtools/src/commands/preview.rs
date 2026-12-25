//! 文件预览命令。只负责鉴权、作业转发和系统打开副作用。

use tauri::{AppHandle, State};

use crate::commands::{ipc_preview, ipc_session};
use crate::state::AppState;
use yohu_protocol::{IpcError, IpcErrorCode, PreviewDescriptor, PreviewRequest, PreviewTicket};

fn preview_not_found() -> IpcError {
    crate::ipc_map::ipc_code(IpcErrorCode::NotFound, "预览结果不存在")
}

#[tauri::command(rename = "files.preview.open")]
pub fn files_preview_open(
    state: State<'_, AppState>,
    app: AppHandle,
    req: PreviewRequest,
) -> Result<PreviewTicket, IpcError> {
    state.require_online(&req.serial).map_err(ipc_session)?;
    Ok(state.jobs.preview_runs.start(app, req))
}

#[tauri::command(rename = "files.preview.get")]
pub fn files_preview_get(
    state: State<'_, AppState>,
    id: u32,
) -> Result<PreviewDescriptor, IpcError> {
    state
        .jobs
        .preview_runs
        .get(id)
        .ok_or_else(preview_not_found)
}

#[tauri::command(rename = "files.preview.cancel")]
pub fn files_preview_cancel(state: State<'_, AppState>, id: u32) -> Result<(), IpcError> {
    crate::preview_runs::cancel(&state, id);
    Ok(())
}

#[tauri::command(rename = "files.preview.openExternal")]
pub fn files_preview_open_external(state: State<'_, AppState>, id: u32) -> Result<(), IpcError> {
    let descriptor = state
        .jobs
        .preview_runs
        .get(id)
        .ok_or_else(preview_not_found)?;
    let path = descriptor
        .asset_path
        .ok_or_else(|| crate::ipc_map::ipc_code(IpcErrorCode::InvalidArgs, "预览文件不存在"))?;
    crate::system_service::open_system_path(std::path::Path::new(&path))
        .map_err(|error| crate::ipc_map::ipc_open_path(&error))
}

#[tauri::command(rename = "files.preview.clear")]
pub async fn files_preview_clear(state: State<'_, AppState>, id: u32) -> Result<(), IpcError> {
    crate::preview_runs::cancel(&state, id);
    let descriptor = state.jobs.preview_runs.clear_descriptor(id);
    if let Some(descriptor) = descriptor {
        if let Some(path) = descriptor.asset_path {
            state
                .services
                .preview
                .clear(std::path::Path::new(&path))
                .await
                .map_err(ipc_preview)?;
        }
    }
    Ok(())
}
