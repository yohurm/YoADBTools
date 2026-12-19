//! 系统诊断服务：聚合系统信息并写入应用操作日志。
//! 命令层只负责 Tauri 参数边界和转发。
use crate::state::AppState;
use yohu_domain::LogLevel;
use yohu_protocol::{AppIdentity, IpcError, SystemInfo};

pub(crate) fn info(state: &AppState) -> Result<SystemInfo, IpcError> {
    let adb_path = state
        .tool
        .resolve()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(SystemInfo {
        identity: AppIdentity::with_version(env!("CARGO_PKG_VERSION")),
        paths: state.paths.catalog(),
        adb_path,
        settings: state.settings.snapshot(),
        os: std::env::consts::OS.to_string(),
    })
}

pub(crate) fn report_error(state: &AppState, message: &str) {
    crate::yolog::write(&state.app_log, LogLevel::Error, "ui", message);
}

pub(crate) fn write_log(state: &AppState, level: &str, module: &str, message: &str) {
    crate::yolog::write(
        &state.app_log,
        crate::yolog::parse_level(level),
        module,
        message,
    );
}
