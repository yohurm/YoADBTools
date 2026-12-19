//! 系统命令：参数边界和系统服务转发。

use tauri::State;

use crate::ipc_map::ipc_open_path;
use crate::state::AppState;
use crate::system_service;
use yohu_protocol::IpcError;
use yohu_runtime::open_path;

#[tauri::command(rename = "system.info")]
pub fn system_info(state: State<'_, AppState>) -> Result<yohu_protocol::SystemInfo, IpcError> {
    system_service::info(&state)
}

#[tauri::command(rename = "system.openPath")]
pub fn system_open_path(path: String) -> Result<(), IpcError> {
    open_path(std::path::Path::new(&path)).map_err(|e| ipc_open_path(&e))
}

#[tauri::command(rename = "system.reportError")]
pub fn system_report_error(state: State<'_, AppState>, message: String) {
    system_service::report_error(&state, &message);
}

#[tauri::command(rename = "system.log")]
pub fn system_log(state: State<'_, AppState>, level: String, module: String, message: String) {
    system_service::write_log(&state, &level, &module, &message);
}
