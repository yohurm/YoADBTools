//! 设备目录：最近一次成功的 `adb devices -l` 就是唯一存在性快照。
//! 扫描失败不改目录；扫描成功（含空列表）整表替换。
//! 目录与状态 Hub 先广播/开采，掉线收敛不挡 UI。
//! 启动预热与 UI `device.refresh` 共用一趟扫描，禁止并行抢 adb daemon。

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::state::AppState;
use yohu_adb::AdbError;
use yohu_domain::{catalog_after_scan, device_is_online, start_force_forward};
use yohu_protocol::{AppEvent, DeviceInfo};
use yohu_runtime::atomic_write;

/// 设备目录自动刷新周期。用户只开关，不设间隔。与 DeviceStatusHub 采样同拍。
pub const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, thiserror::Error)]
pub enum CatalogError {
    #[error("扫描中断")]
    Interrupted,
    #[error(transparent)]
    Adb(Arc<AdbError>),
}

impl From<AdbError> for CatalogError {
    fn from(e: AdbError) -> Self {
        Self::Adb(Arc::new(e))
    }
}

type CatalogResult = Result<Vec<DeviceInfo>, CatalogError>;

/// 读目录快照，不触发扫描。
pub fn snapshot(state: &AppState) -> Vec<DeviceInfo> {
    state.lock_devices().clone()
}

/// 启动时恢复上次目录，UI `device.list` 能马上画出卡片；随后扫描会整表替换。
pub fn restore(state: &AppState) {
    let path = state.services.paths.devices_catalog_file();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return,
    };
    let devices: Vec<DeviceInfo> = match serde_json::from_str(&text) {
        Ok(devices) => devices,
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "上次设备目录损坏，忽略");
            return;
        }
    };
    if devices.is_empty() {
        return;
    }
    tracing::info!(n = devices.len(), "已恢复上次设备目录，等待扫描对账");
    *state.lock_devices() = devices;
}

fn persist_catalog(state: &AppState, devices: &[DeviceInfo]) {
    let path = state.services.paths.devices_catalog_file();
    match serde_json::to_vec(devices) {
        Ok(bytes) => {
            if let Err(e) = atomic_write(&path, bytes) {
                tracing::warn!(path = %path.display(), error = %e, "写入设备目录缓存失败");
            }
        }
        Err(e) => tracing::warn!(error = %e, "序列化设备目录缓存失败"),
    }
}

/// 立即 `adb start-server` + `devices -l`。并发调用合并为同一趟，禁止双开 daemon。
pub async fn refresh(state: &AppState) -> CatalogResult {
    let mut gate = state.shared.catalog_gate.lock().await;
    if let Some(rx) = gate.as_ref() {
        let mut rx = rx.clone();
        drop(gate);
        tracing::info!("目录扫描已在进行，等待同一趟结果");
        loop {
            if let Some(result) = rx.borrow().clone() {
                return result;
            }
            if rx.changed().await.is_err() {
                return Err(CatalogError::Interrupted);
            }
        }
    }
    let (tx, rx) = tokio::sync::watch::channel(None);
    *gate = Some(rx);
    drop(gate);
    let result = refresh_inner(state).await;
    let _ = tx.send(Some(result.clone()));
    *state.shared.catalog_gate.lock().await = None;
    result
}

async fn refresh_inner(state: &AppState) -> CatalogResult {
    let t0 = Instant::now();
    let (scanned, adb_used) = state
        .services
        .client
        .devices_resilient(state.shared.root_cancel.child_token())
        .await?;
    let previous = snapshot(state);
    let (devices, went_offline) = catalog_after_scan(&previous, scanned);

    tracing::info!(
        ms = t0.elapsed().as_millis(),
        adb = %adb_used.display(),
        n = devices.len(),
        "设备扫描成功"
    );

    {
        let mut cache = state.lock_devices();
        *cache = devices.clone();
    }
    persist_catalog(state, &devices);

    let online: Vec<String> = devices
        .iter()
        .filter(|d| device_is_online(d.state))
        .map(|d| d.serial.clone())
        .collect();

    state.services.status.sync_online(&online);

    if let Err(e) = state
        .shared
        .event_tx
        .send(AppEvent::DevicesChanged {
            devices: devices.clone(),
        })
        .await
    {
        tracing::warn!("devices/changed 发送失败: {e}");
    }

    for serial in &went_offline {
        tracing::info!("设备掉线: {}", serial);
        let _ = state
            .shared
            .event_tx
            .send(AppEvent::DeviceOffline {
                serial: serial.clone(),
            })
            .await;
    }

    let settings = state.services.settings.snapshot();
    for device in &devices {
        if device_is_online(device.state) {
            let serial = device.serial.clone();
            let force = start_force_forward(&settings, &device.connection);
            let mirror = Arc::clone(&state.services.mirror);
            tokio::spawn(async move {
                mirror.warmup(&serial, force).await;
            });
        }
    }

    if !went_offline.is_empty() {
        // 浏览关当时的槽（同拍）。采集/投屏 join 在后台；采集有世代门。
        crate::browse_runs::went_offline(state, &went_offline).await;
        let capture = Arc::clone(&state.services.capture);
        let mirror = Arc::clone(&state.services.mirror);
        let tasks = Arc::clone(&state.services.tasks);
        let ledger = state.jobs.capture_runs.ledger();
        tokio::spawn(async move {
            for serial in went_offline {
                capture.detach_device(&serial).await;
                mirror.stop(&serial).await;
                mirror.drop_warm(&serial).await;
                // 自愈点（P1-7）：detach 收敛后清扫「槽位已不再持有、账本仍 Active」的世代。
                crate::capture_runs::sweep_with(&ledger, &capture, &tasks, &serial);
            }
        });
    }

    Ok(devices)
}

#[cfg(test)]
mod tests {
    use crate::ipc_map::{ipc_adb, ipc_catalog};
    use yohu_adb::AdbError;

    #[test]
    fn catalog_adb_uses_the_transport_ipc() {
        let via = ipc_catalog(AdbError::Cancelled.into());
        let direct = ipc_adb(&AdbError::Cancelled);
        assert_eq!(via.code, direct.code);
        assert_eq!(via.message, direct.message);
        let ipc = include_str!("ipc_map.rs");
        assert!(!ipc.contains("message: adb.to_string()"));
    }

    #[test]
    fn devices_lock_sentence_once() {
        let owner_line =
            "self.shared\n            .last_devices\n            .lock()\n            .expect(\"devices lock poisoned\")";
        let needle = "devices lock poisoned";
        let files = [
            include_str!("state/mod.rs"),
            include_str!("device_catalog.rs"),
        ]
        .map(|src| src.replace("\r\n", "\n"));
        assert_eq!(files[0].matches(owner_line).count(), 1);
        assert_eq!(files[1].matches(owner_line).count(), 0);
        for src in files {
            let scanned = match src.split_once("fn devices_lock_sentence_once") {
                Some((head, tail)) => format!("{head}{}", tail.replace(needle, "")),
                None => src.to_string(),
            };
            let scanned = scanned.replace(owner_line, "");
            assert!(!scanned.contains(needle), "{needle}");
        }
    }
}
