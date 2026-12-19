//! 设备环水位聚合器（ADR-v6-049）：把「环前进到 seq」以 100–200ms 聚合后作为
//! **不含正文的水位信号** `log/appended` 推送。环形缓冲是唯一数据源，UI 按 seq 游标
//! 从环拉取；推送丢失只影响延迟（下一次水位更高即可补齐），不影响正确性。
//!
//! 背压：下游事件队列有界（try_send）——丢信号不丢环。

use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use yohu_protocol::{AppEvent, LogAppended};

use crate::limits::HIT_CHANNEL_CAP;

/// ADR-v6-007：定时 100–200ms 内取 150ms。
pub(crate) const BATCH_FLUSH_INTERVAL: Duration = Duration::from_millis(150);
pub(crate) const BATCH_MAX_LINES: usize = 1000;

/// 水位聚合器句柄（feed 一条入环 seq）。
#[derive(Clone)]
pub(crate) struct Batcher {
    seq_tx: mpsc::Sender<u64>,
}

impl Batcher {
    pub(crate) fn spawn(
        serial: String,
        sink: mpsc::Sender<AppEvent>,
        flush_interval: Duration,
        max_lines: usize,
        cancel: CancellationToken,
    ) -> (Self, tokio::task::JoinHandle<()>) {
        let (seq_tx, seq_rx) = mpsc::channel::<u64>(HIT_CHANNEL_CAP);
        let handle = tokio::spawn(aggregate_loop(
            serial,
            seq_rx,
            sink,
            flush_interval,
            max_lines,
            cancel,
        ));
        (Self { seq_tx }, handle)
    }

    pub(crate) async fn note(&self, seq: u64) -> Result<(), ()> {
        self.seq_tx.send(seq).await.map_err(|_| ())
    }
}

async fn aggregate_loop(
    serial: String,
    mut seq_rx: mpsc::Receiver<u64>,
    sink: mpsc::Sender<AppEvent>,
    flush_interval: Duration,
    max_lines: usize,
    cancel: CancellationToken,
) {
    let mut interval = tokio::time::interval(flush_interval);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut pending_last: Option<u64> = None;
    let mut pending_count: usize = 0;
    let mut stopping = false;

    loop {
        if stopping {
            // capture worker 可能仍在收尾 assembler，并在取消后才把最后一条写入环、
            // note 到 batcher。先等所有发送端关闭，再发最终水位，避免并发 join 时
            // batcher 先退导致最后一条 note 丢失。
            while let Some(seq) = seq_rx.recv().await {
                pending_last = Some(match pending_last {
                    Some(prev) => prev.max(seq),
                    None => seq,
                });
            }
            if let Some(last) = pending_last.take() {
                emit_final(&sink, &serial, last).await;
            }
            break;
        }
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                // stop 可能早于 capture worker 的 assembler 收尾。下一轮会排空所有
                // 仍在途的 seq，再发最终水位，避免正文已在环中但 UI 看不到末尾日志。
                stopping = true;
            }
            seq = seq_rx.recv() => {
                let Some(seq) = seq else {
                    if let Some(last) = pending_last {
                        emit(&sink, &serial, last);
                    }
                    break;
                };
                pending_last = Some(match pending_last {
                    Some(prev) => prev.max(seq),
                    None => seq,
                });
                pending_count += 1;
                if pending_count >= max_lines {
                    if let Some(last) = pending_last.take() {
                        emit(&sink, &serial, last);
                    }
                    pending_count = 0;
                }
            }
            _ = interval.tick() => {
                if let Some(last) = pending_last.take() {
                    emit(&sink, &serial, last);
                }
                pending_count = 0;
            }
        }
    }
}

fn emit(sink: &mpsc::Sender<AppEvent>, serial: &str, last_seq: u64) {
    // 丢信号不丢环：下一次水位更高即可补齐（无需 overflow 恢复事件）。
    let _ = sink.try_send(AppEvent::LogAppended(LogAppended {
        serial: serial.to_string(),
        last_seq,
    }));
}

async fn emit_final(sink: &mpsc::Sender<AppEvent>, serial: &str, last_seq: u64) {
    // stop 后没有下一次水位可兜底。正常生产环境由事件分发器持续消费队列，
    // 这里等待一个槽位，避免队列短暂拥塞再次丢掉最终水位。
    let _ = sink
        .send(AppEvent::LogAppended(LogAppended {
            serial: serial.to_string(),
            last_seq,
        }))
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn aggregates_to_one_watermark() {
        let (sink, mut sink_rx) = mpsc::channel::<AppEvent>(16);
        let (batcher, handle) = Batcher::spawn(
            "s1".into(),
            sink,
            Duration::from_millis(10),
            BATCH_MAX_LINES,
            CancellationToken::new(),
        );
        batcher.note(0).await.unwrap();
        batcher.note(1).await.unwrap();
        let event = tokio::time::timeout(Duration::from_secs(2), sink_rx.recv())
            .await
            .expect("聚合超时")
            .expect("channel closed");
        match event {
            AppEvent::LogAppended(a) => {
                assert_eq!(a.serial, "s1");
                assert_eq!(a.last_seq, 1, "水位是本批最大 seq");
            }
            other => panic!("unexpected event: {other:?}"),
        }
        drop(batcher);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn flushes_early_on_line_threshold() {
        let (sink, mut sink_rx) = mpsc::channel::<AppEvent>(16);
        let (batcher, handle) = Batcher::spawn(
            "s1".into(),
            sink,
            Duration::from_secs(60),
            3,
            CancellationToken::new(),
        );
        for i in 0..3 {
            batcher.note(i).await.unwrap();
        }
        let event = tokio::time::timeout(Duration::from_secs(2), sink_rx.recv())
            .await
            .expect("条数阈值未触发")
            .expect("channel closed");
        match event {
            AppEvent::LogAppended(a) => assert_eq!(a.last_seq, 2),
            other => panic!("unexpected event: {other:?}"),
        }
        drop(batcher);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn cancellation_flushes_pending_watermark() {
        let (sink, mut sink_rx) = mpsc::channel::<AppEvent>(16);
        let cancel = CancellationToken::new();
        let (batcher, handle) = Batcher::spawn(
            "s1".into(),
            sink,
            Duration::from_secs(60),
            BATCH_MAX_LINES,
            cancel.clone(),
        );
        batcher.note(7).await.unwrap();
        // 让聚合任务先消费发送端，确保测试覆盖「pending 已存在时取消」的分支。
        tokio::time::sleep(Duration::from_millis(1)).await;
        cancel.cancel();
        drop(batcher);
        handle.await.unwrap();

        match sink_rx.recv().await {
            Some(AppEvent::LogAppended(a)) => assert_eq!(a.last_seq, 7),
            other => panic!("expected final watermark, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn cancellation_drains_late_watermark() {
        let (sink, mut sink_rx) = mpsc::channel::<AppEvent>(16);
        let cancel = CancellationToken::new();
        let (batcher, handle) = Batcher::spawn(
            "s1".into(),
            sink,
            Duration::from_secs(60),
            BATCH_MAX_LINES,
            cancel.clone(),
        );
        cancel.cancel();
        batcher.note(9).await.unwrap();
        drop(batcher);
        handle.await.unwrap();

        match sink_rx.recv().await {
            Some(AppEvent::LogAppended(a)) => assert_eq!(a.last_seq, 9),
            other => panic!("expected drained final watermark, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn perf_50k_signals_within_budget() {
        const TOTAL: u64 = 50_000;
        let (sink, mut sink_rx) = mpsc::channel::<AppEvent>(64);
        let (batcher, handle) = Batcher::spawn(
            "s1".into(),
            sink,
            BATCH_FLUSH_INTERVAL,
            BATCH_MAX_LINES,
            CancellationToken::new(),
        );
        let started = std::time::Instant::now();
        for i in 0..TOTAL {
            batcher.note(i).await.unwrap();
        }
        drop(batcher);
        let _ = handle.await;
        let elapsed = started.elapsed();
        let mut batches = 0u32;
        let mut last = 0u64;
        while let Ok(event) = sink_rx.try_recv() {
            if let AppEvent::LogAppended(a) = event {
                batches += 1;
                last = a.last_seq;
            }
        }
        assert_eq!(batches, (TOTAL as usize / BATCH_MAX_LINES) as u32);
        assert_eq!(last, TOTAL - 1, "水位最终追平");
        assert!(elapsed.as_millis() < 2000, "聚合超预算: {elapsed:?}");
    }
}
