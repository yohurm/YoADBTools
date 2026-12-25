//! 投屏模块命令：薄转发 Present / MirrorService。

use tauri::State;

use crate::commands::{ipc_mirror, ipc_present, ipc_session};
use crate::state::AppState;
use yohu_protocol::{
    ClipSummary, IpcError, MirrorInputBatch, MirrorLayout, MirrorPasteOutcome, MirrorPasteRequest,
    MirrorScreenshotRequest, MirrorSessionSnapshot, MirrorStart, MirrorStartRequest,
};

#[tauri::command(rename = "mirror.start")]
pub async fn mirror_start(
    state: State<'_, AppState>,
    req: MirrorStartRequest,
) -> Result<MirrorStart, IpcError> {
    state.require_online(&req.serial).map_err(ipc_session)?;
    crate::mirror_sessions::start(&state, req)
        .await
        .map_err(ipc_mirror)
}

#[tauri::command(rename = "mirror.stop")]
pub async fn mirror_stop(state: State<'_, AppState>, serial: String) -> Result<(), IpcError> {
    tracing::info!(serial = %serial, "mirror.stop");
    state.services.mirror.stop(&serial).await;
    Ok(())
}

/// 唯一输入入口（ADR-v6-052）：一帧一包，语义事件由壳翻译成控制字节。
///
/// 世代不符或 `0` → 整批丢弃并回 `Ok`（UI 的帧必然迟到，报错只会刷屏）。
#[tauri::command(rename = "mirror.input")]
pub async fn mirror_input(
    state: State<'_, AppState>,
    req: MirrorInputBatch,
) -> Result<(), IpcError> {
    // 契约守卫（P0-g）：空批与超长批都不注入、不 panic，只记 warn。
    if req.events.is_empty() {
        tracing::warn!(serial = %req.serial, "空输入批次，已丢弃");
        return Ok(());
    }
    if req.events.len() > yohu_protocol::mirror::INPUT_BATCH_MAX {
        tracing::warn!(
            serial = %req.serial,
            len = req.events.len(),
            max = yohu_protocol::mirror::INPUT_BATCH_MAX,
            "输入批次超过上限，整批丢弃"
        );
        return Ok(());
    }
    state.require_online(&req.serial).map_err(ipc_session)?;
    crate::mirror_sessions::input(&state, req);
    Ok(())
}

#[tauri::command(rename = "mirror.closeControl")]
pub async fn mirror_close_control(
    state: State<'_, AppState>,
    serial: String,
) -> Result<(), IpcError> {
    state
        .services
        .mirror
        .close_control(&serial)
        .map_err(ipc_mirror)?;
    state.services.mirror.republish(&serial).await;
    Ok(())
}

/// 把**指定文本**送进设备并粘贴一次（ADR-v6-052）。
///
/// UI 捕获到非 ASCII（CJK / emoji）时走这条：`INJECT_TEXT` 送不了这些字形，
/// 而读本机剪贴板会粘出上一次复制的东西——所以正文由调用方带来。
#[tauri::command(rename = "mirror.clipboard.send")]
pub async fn mirror_clipboard_send(
    state: State<'_, AppState>,
    serial: String,
    generation: u64,
    text: String,
) -> Result<MirrorPasteOutcome, IpcError> {
    state.require_online(&serial).map_err(ipc_session)?;
    crate::paste_service::send(&state, &serial, generation, text).map_err(crate::ipc_map::ipc_paste)
}

/// v7 唯一粘贴入口：意图（Auto / Text / Files / Image / PasteAndSend / ClipboardOnly）。
#[tauri::command(rename = "mirror.paste")]
pub async fn mirror_paste(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    req: MirrorPasteRequest,
) -> Result<MirrorPasteOutcome, IpcError> {
    state.require_online(&req.serial).map_err(ipc_session)?;
    crate::paste_service::paste(&app, &state, req)
        .await
        .map_err(crate::ipc_map::ipc_paste)
}

/// 剪贴板摘要（无正文）：菜单据此显示 `Text` / `Files` / `Image` 意图。
#[tauri::command(rename = "mirror.clipboard.peek")]
pub async fn mirror_clipboard_peek(app: tauri::AppHandle) -> Result<ClipSummary, IpcError> {
    crate::paste_service::peek(&app)
        .await
        .map_err(crate::ipc_map::ipc_clipboard)
}

#[tauri::command(rename = "mirror.present.setActive")]
pub fn mirror_present_set_active(
    state: State<'_, AppState>,
    active: bool,
    dark: bool,
) -> Result<(), IpcError> {
    state.services.present.set_active(active, dark);
    Ok(())
}

#[tauri::command(rename = "mirror.layout")]
pub async fn mirror_layout(state: State<'_, AppState>, req: MirrorLayout) -> Result<(), IpcError> {
    state.services.present.layout(req);
    Ok(())
}

/// 当前投屏投影。hydrate 读一次；之后只信 `mirror/state` 与 `mirror/painted`。
#[tauri::command(rename = "mirror.session")]
pub fn mirror_session(state: State<'_, AppState>) -> Result<Vec<MirrorSessionSnapshot>, IpcError> {
    Ok(crate::mirror_sessions::snapshot(&state))
}

#[tauri::command(rename = "mirror.screenshot")]
pub fn mirror_screenshot(
    state: State<'_, AppState>,
    req: MirrorScreenshotRequest,
) -> Result<(), IpcError> {
    crate::mirror_sessions::screenshot(&state, &req.serial, &req.path).map_err(ipc_present)
}

#[tauri::command(rename = "mirror.openh264.status")]
pub fn mirror_openh264_status(
    state: State<'_, AppState>,
) -> crate::openh264_acquire::Openh264Status {
    crate::openh264_acquire::status(&state)
}

#[tauri::command(rename = "mirror.openh264.acquire")]
pub async fn mirror_openh264_acquire(
    state: State<'_, AppState>,
) -> Result<crate::openh264_acquire::Openh264Status, IpcError> {
    crate::openh264_acquire::acquire(&state).await
}
