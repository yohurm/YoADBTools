//! 设备剪贴板文本通道。
//!
//! **正文不经 `AppEvent`**：`events::spawn_dispatcher` 对所有 `AppEvent` 无条件 emit，
//! 带正文的变体必然泄漏进 JS。因此 `yohu-mirror` 解析出正文后走这条独立有界通道，
//! 由壳 `mirror_clipboard` 的自有 task 消费。

use tokio::sync::mpsc;

/// 正文通道容量。按「设备连续复制 4 次」取值——超出即丢弃并记 debug，
/// 不阻塞控制通道读循环。
pub const MIRROR_TEXT_CHAN: usize = 4;

/// 一条设备剪贴板文本（含服务端截断后的字节数）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceText {
    pub serial: String,
    pub generation: u64,
    pub text: String,
}

/// 生产者端。`try_send`：通道满即丢弃，读循环不等待。
#[derive(Debug, Clone)]
pub struct DeviceTextSink {
    tx: mpsc::Sender<DeviceText>,
}

impl DeviceTextSink {
    pub fn new(tx: mpsc::Sender<DeviceText>) -> Self {
        Self { tx }
    }

    /// 投递一条正文。通道满或接收端已关闭时返回 `false`（调用方记 debug）。
    pub fn offer(&self, item: DeviceText) -> bool {
        match self.tx.try_send(item) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(dropped)) => {
                tracing::debug!(
                    serial = %dropped.serial,
                    chars = dropped.text.chars().count(),
                    "设备剪贴板通道已满，丢弃本条"
                );
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        }
    }
}

/// 消费端。
pub type DeviceTextReceiver = mpsc::Receiver<DeviceText>;

/// 建一对通道。
pub fn channel() -> (DeviceTextSink, DeviceTextReceiver) {
    let (tx, rx) = mpsc::channel(MIRROR_TEXT_CHAN);
    (DeviceTextSink::new(tx), rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn offer_delivers_when_capacity_remains() {
        let (sink, mut rx) = channel();
        assert!(sink.offer(DeviceText {
            serial: "s".into(),
            generation: 1,
            text: "hi".into(),
        }));
        let got = rx.recv().await.expect("item");
        assert_eq!(got.text, "hi");
    }

    #[tokio::test]
    async fn offer_drops_when_full_without_blocking() {
        let (sink, _rx) = channel();
        for _ in 0..MIRROR_TEXT_CHAN {
            assert!(sink.offer(DeviceText {
                serial: "s".into(),
                generation: 1,
                text: "x".into(),
            }));
        }
        // 第 N+1 条丢弃，且立即返回（不 await）。
        assert!(!sink.offer(DeviceText {
            serial: "s".into(),
            generation: 1,
            text: "overflow".into(),
        }));
    }

    #[tokio::test]
    async fn offer_reports_closed_receiver() {
        let (sink, rx) = channel();
        drop(rx);
        assert!(!sink.offer(DeviceText {
            serial: "s".into(),
            generation: 1,
            text: "x".into(),
        }));
    }
}
