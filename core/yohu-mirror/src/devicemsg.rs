//! 设备 → 客户端消息（`DeviceMessage`）解析。
//!
//! 4.1 `DeviceMessageWriter.write` 只有三个分支，长度都已知：
//!
//! | type | 布局 |
//! |---|---|
//! | `0` clipboard text | `u8 type` + `u32 len` + UTF-8（`len ≤ DEVICE_CLIPBOARD_TEXT_MAX_LENGTH`） |
//! | `1` ack clipboard | `u8 type` + `i64 sequence` |
//! | `2` uhid output | `u8 type` + `u16 id` + `u16 len` + data |
//!
//! 只有这三者之外的 type 才是未知：此时**停止读取**并报
//! [`ProtocolFault::UnknownDeviceMessage`]——猜长度必然错位。

use tokio::io::{AsyncRead, AsyncReadExt};
use yohu_protocol::scrcpy;

use crate::error::ProtocolFault;

/// 一条已解析的设备消息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceMessage {
    /// 设备剪贴板文本（正文；不进 `AppEvent`）。
    Clipboard(String),
    /// 剪贴板 ack。本设计 `sequence` 恒 0、不请求 ack，识别后丢弃。
    AckClipboard { sequence: u64 },
    /// UHID 输出。本期不启 UHID，识别后丢弃。
    UhidOutput { id: u16, data: Vec<u8> },
}

/// 读循环的退出原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadEnd {
    /// 取消令牌触发。
    Cancelled,
    /// 对端关闭或 IO 错误（设备掉线）。
    Closed,
    /// 协议错误：未知类型或长度超限。
    Fault(ProtocolFault),
}

/// 从控制通道读端逐条解析设备消息。
///
/// `on_message` 每解析出一条就调用一次（正文由调用方转交独立通道，不经 `AppEvent`）。
pub async fn read_loop<R, F>(mut stream: R, mut on_message: F) -> ReadEnd
where
    R: AsyncRead + Unpin,
    F: FnMut(DeviceMessage),
{
    loop {
        let mut type_buf = [0u8; 1];
        if let Err(_e) = stream.read_exact(&mut type_buf).await {
            // 控制通道读到 EOF 或出错都视为结束；错误原文不进分类句。
            return ReadEnd::Closed;
        }
        match type_buf[0] {
            scrcpy::DEVMSG_CLIPBOARD => {
                let mut len_buf = [0u8; 4];
                if stream.read_exact(&mut len_buf).await.is_err() {
                    return ReadEnd::Closed;
                }
                let len = u32::from_be_bytes(len_buf) as usize;
                if len > scrcpy::DEVICE_CLIPBOARD_TEXT_MAX_LENGTH {
                    return ReadEnd::Fault(ProtocolFault::DeviceMessageTooLong { len });
                }
                let mut body = vec![0u8; len];
                if stream.read_exact(&mut body).await.is_err() {
                    return ReadEnd::Closed;
                }
                match String::from_utf8(body) {
                    Ok(text) => on_message(DeviceMessage::Clipboard(text)),
                    Err(_) => return ReadEnd::Fault(ProtocolFault::DeviceMessageNotUtf8),
                }
            }
            scrcpy::DEVMSG_ACK_CLIPBOARD => {
                let mut seq_buf = [0u8; 8];
                if stream.read_exact(&mut seq_buf).await.is_err() {
                    return ReadEnd::Closed;
                }
                on_message(DeviceMessage::AckClipboard {
                    sequence: u64::from_be_bytes(seq_buf),
                });
            }
            scrcpy::DEVMSG_UHID_OUTPUT => {
                let mut head = [0u8; 4];
                if stream.read_exact(&mut head).await.is_err() {
                    return ReadEnd::Closed;
                }
                let id = u16::from_be_bytes([head[0], head[1]]);
                let len = u16::from_be_bytes([head[2], head[3]]) as usize;
                let mut data = vec![0u8; len];
                if stream.read_exact(&mut data).await.is_err() {
                    return ReadEnd::Closed;
                }
                on_message(DeviceMessage::UhidOutput { id, data });
            }
            other => return ReadEnd::Fault(ProtocolFault::UnknownDeviceMessage { kind: other }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn collect(bytes: &[u8]) -> (Vec<DeviceMessage>, ReadEnd) {
        let mut out = Vec::new();
        let end = read_loop(bytes, |m| out.push(m)).await;
        (out, end)
    }

    #[tokio::test]
    async fn clipboard_text_is_type_0_with_u32_len() {
        let mut bytes = vec![scrcpy::DEVMSG_CLIPBOARD];
        bytes.extend_from_slice(&3u32.to_be_bytes());
        bytes.extend_from_slice(b"abc");
        let (msgs, end) = collect(&bytes).await;
        assert_eq!(msgs, vec![DeviceMessage::Clipboard("abc".into())]);
        assert_eq!(end, ReadEnd::Closed);
    }

    #[tokio::test]
    async fn utf8_body_is_preserved() {
        let text = "中文🙂";
        let body = text.as_bytes();
        let mut bytes = vec![scrcpy::DEVMSG_CLIPBOARD];
        bytes.extend_from_slice(&(body.len() as u32).to_be_bytes());
        bytes.extend_from_slice(body);
        let (msgs, _) = collect(&bytes).await;
        assert_eq!(msgs, vec![DeviceMessage::Clipboard(text.into())]);
    }

    #[tokio::test]
    async fn ack_is_recognized_not_treated_as_unknown() {
        let mut bytes = vec![scrcpy::DEVMSG_ACK_CLIPBOARD];
        bytes.extend_from_slice(&7u64.to_be_bytes());
        let (msgs, end) = collect(&bytes).await;
        assert_eq!(msgs, vec![DeviceMessage::AckClipboard { sequence: 7 }]);
        assert_eq!(end, ReadEnd::Closed);
    }

    #[tokio::test]
    async fn uhid_output_is_recognized() {
        let mut bytes = vec![scrcpy::DEVMSG_UHID_OUTPUT];
        bytes.extend_from_slice(&9u16.to_be_bytes());
        bytes.extend_from_slice(&2u16.to_be_bytes());
        bytes.extend_from_slice(&[0xAB, 0xCD]);
        let (msgs, end) = collect(&bytes).await;
        assert_eq!(
            msgs,
            vec![DeviceMessage::UhidOutput {
                id: 9,
                data: vec![0xAB, 0xCD]
            }]
        );
        assert_eq!(end, ReadEnd::Closed);
    }

    #[tokio::test]
    async fn several_messages_in_one_stream() {
        let mut bytes = vec![scrcpy::DEVMSG_CLIPBOARD];
        bytes.extend_from_slice(&1u32.to_be_bytes());
        bytes.push(b'x');
        bytes.push(scrcpy::DEVMSG_ACK_CLIPBOARD);
        bytes.extend_from_slice(&0u64.to_be_bytes());
        let (msgs, _) = collect(&bytes).await;
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0], DeviceMessage::Clipboard("x".into()));
    }

    #[tokio::test]
    async fn unknown_type_stops_with_fault() {
        let (_, end) = collect(&[99u8]).await;
        assert_eq!(
            end,
            ReadEnd::Fault(ProtocolFault::UnknownDeviceMessage { kind: 99 })
        );
    }

    #[tokio::test]
    async fn oversized_length_is_rejected() {
        let mut bytes = vec![scrcpy::DEVMSG_CLIPBOARD];
        bytes.extend_from_slice(
            &((scrcpy::DEVICE_CLIPBOARD_TEXT_MAX_LENGTH + 1) as u32).to_be_bytes(),
        );
        let (_, end) = collect(&bytes).await;
        assert!(matches!(
            end,
            ReadEnd::Fault(ProtocolFault::DeviceMessageTooLong { .. })
        ));
    }

    #[tokio::test]
    async fn truncated_payload_ends_as_closed() {
        let mut bytes = vec![scrcpy::DEVMSG_CLIPBOARD];
        bytes.extend_from_slice(&5u32.to_be_bytes());
        bytes.extend_from_slice(b"ab");
        let (msgs, end) = collect(&bytes).await;
        assert!(msgs.is_empty());
        assert_eq!(end, ReadEnd::Closed);
    }
}
