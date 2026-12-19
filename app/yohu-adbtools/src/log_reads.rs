//! 离线日志读任务。空环是有效数据，后台任务失败必须单独回报。
use std::sync::Arc;
use yohu_logsrv::CaptureService;
use yohu_protocol::{LogQueryPage, LogQueryRequest, LogRangeRequest};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReadError {
    Cancelled,
    Failed,
}

async fn read<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ReadError> {
    tokio::task::spawn_blocking(work).await.map_err(|err| {
        if err.is_cancelled() {
            ReadError::Cancelled
        } else {
            tracing::error!(error = %err, "日志读任务失败");
            ReadError::Failed
        }
    })
}

pub(crate) async fn range(
    capture: &Arc<CaptureService>,
    req: LogRangeRequest,
) -> Result<Vec<u8>, ReadError> {
    let capture = capture.clone();
    read(move || capture.range_bytes(&req.serial, req.from_seq, req.limit as usize)).await
}

pub(crate) async fn query(
    capture: &Arc<CaptureService>,
    req: LogQueryRequest,
) -> Result<LogQueryPage, ReadError> {
    let capture = capture.clone();
    read(move || capture.query(req)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn worker_failure_is_neither_empty_data_nor_a_raw_panic() {
        assert_eq!(read(Vec::<u8>::new).await, Ok(vec![]));
        let error = read(|| -> Vec<u8> { panic!("private runtime detail") })
            .await
            .unwrap_err();
        let ipc = crate::ipc_map::ipc_log_read(error);
        assert_eq!(ipc.code, yohu_protocol::IpcErrorCode::Internal);
        assert_eq!(ipc.message, "日志读取失败");
    }
}
