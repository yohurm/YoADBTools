//! 文件页剪贴板命令：写 / 读 / 粘贴 / 取消。薄转发（ADR-v6-051 §8.2）。

use tauri::{AppHandle, State};

use crate::commands::{ipc_clipboard, ipc_session};
use crate::state::AppState;
use yohu_protocol::{
    ClipboardPasteRequest, ClipboardPasteTicket, ClipboardSnapshot, ClipboardWriteRequest,
    ClipboardWriteResult, IpcError,
};

#[tauri::command(rename = "clipboard.write")]
pub async fn clipboard_write(
    state: State<'_, AppState>,
    app: AppHandle,
    req: ClipboardWriteRequest,
) -> Result<ClipboardWriteResult, IpcError> {
    state.require_online(&req.serial).map_err(ipc_session)?;
    let outcome = crate::clipboard::write(&app, &state, req)
        .await
        .map_err(ipc_clipboard)?;
    let result = outcome.result;
    // 旧持有者被替换：Drop 时按平台清会话目录（Windows 拖出语义）。
    let _previous = outcome.owner.map(|owner| state.swap_clipboard_owner(owner));
    Ok(result)
}

#[tauri::command(rename = "clipboard.read")]
pub async fn clipboard_read(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<ClipboardSnapshot, IpcError> {
    let _ = &state;
    crate::clipboard::read(&app).await.map_err(ipc_clipboard)
}

#[tauri::command(rename = "clipboard.paste")]
pub async fn clipboard_paste(
    state: State<'_, AppState>,
    app: AppHandle,
    req: ClipboardPasteRequest,
) -> Result<ClipboardPasteTicket, IpcError> {
    state.require_online(&req.serial).map_err(ipc_session)?;
    crate::paste_runs::spawn(&app, &state, req)
        .await
        .map_err(ipc_clipboard)
}

#[tauri::command(rename = "clipboard.cancel")]
pub fn clipboard_cancel(state: State<'_, AppState>, job_id: u32) -> Result<(), IpcError> {
    crate::paste_runs::cancel(&state, job_id);
    Ok(())
}
