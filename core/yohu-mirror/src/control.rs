//! 控制消息序列化与控制通道写入。

use tokio::io::AsyncWriteExt;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use yohu_protocol::scrcpy;
use yohu_protocol::MirrorControlMessage;

use crate::consts::CONTROL_WRITE;
use crate::devicemsg::{self, DeviceMessage, ReadEnd};
use crate::error::{MirrorError, ProtocolFault};
use crate::text_chan::{DeviceText, DeviceTextSink};

pub enum ControlCmd {
    Send(Vec<u8>),
    Close,
}

/// 把语义控制消息编成 server 可读的字节。
///
/// 字段布局按 scrcpy-server 4.1 `Controller` / `ControlMessage` 的字节序，
/// 大端、无长度前缀（`SET_CLIPBOARD` 的文本长度除外）。
pub fn encode(message: &MirrorControlMessage) -> Vec<u8> {
    match message {
        MirrorControlMessage::Touch {
            action,
            x,
            y,
            width,
            height,
            pressure,
            action_button,
            buttons,
        } => encode_touch(
            *action,
            *x,
            *y,
            *width,
            *height,
            *pressure,
            *action_button,
            *buttons,
        ),
        MirrorControlMessage::Scroll {
            x,
            y,
            width,
            height,
            h,
            v,
            buttons,
        } => encode_scroll(*x, *y, *width, *height, *h, *v, *buttons),
        MirrorControlMessage::Key {
            keycode,
            down,
            repeat,
            meta_state,
        } => encode_key(
            if *down {
                scrcpy::ACTION_DOWN
            } else {
                scrcpy::ACTION_UP
            },
            *keycode,
            *repeat,
            *meta_state,
        ),
        MirrorControlMessage::Text { text } => encode_text(text),
        MirrorControlMessage::SetClipboard { text, paste } => encode_set_clipboard(text, *paste),
        MirrorControlMessage::GetClipboard { copy_key } => {
            vec![scrcpy::CTRL_GET_CLIPBOARD, *copy_key]
        }
        MirrorControlMessage::DisplayPower { on } => {
            vec![scrcpy::CTRL_SET_DISPLAY_POWER, u8::from(*on)]
        }
        MirrorControlMessage::BackOrScreenOn => {
            let mut bytes = encode_back_or_screen_on(scrcpy::ACTION_DOWN);
            bytes.extend_from_slice(&encode_back_or_screen_on(scrcpy::ACTION_UP));
            bytes
        }
        MirrorControlMessage::ExpandNotification => vec![scrcpy::CTRL_EXPAND_NOTIFICATION],
        MirrorControlMessage::ExpandSettings => vec![scrcpy::CTRL_EXPAND_SETTINGS],
        MirrorControlMessage::CollapsePanels => vec![scrcpy::CTRL_COLLAPSE_PANELS],
        MirrorControlMessage::RotateDevice => vec![scrcpy::CTRL_ROTATE_DEVICE],
    }
}

/// `INJECT_KEYCODE`：action + keycode + repeat + metaState（各 4 字节大端）。
fn encode_key(action: u8, keycode: u32, repeat: u32, meta_state: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + 1 + 12);
    out.push(scrcpy::CTRL_INJECT_KEYCODE);
    out.push(action);
    out.extend_from_slice(&(keycode as i32).to_be_bytes());
    out.extend_from_slice(&(repeat as i32).to_be_bytes());
    out.extend_from_slice(&(meta_state as i32).to_be_bytes());
    out
}

/// `INJECT_TEXT`：2 字节长度 + UTF-8 正文。
///
/// 超过 [`scrcpy::INJECT_TEXT_MAX_LENGTH`] 时**截断**：4.1 服务端按长度读满即丢剩余，
/// 截断比发一条服务端拒收的消息更可预期。调用方应改用 `SetClipboard` 送长文本。
fn encode_text(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let take = bytes.len().min(scrcpy::INJECT_TEXT_MAX_LENGTH);
    // 不切断 UTF-8 码点：退到最近的边界。
    let mut end = take;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let payload = &bytes[..end];
    let mut out = Vec::with_capacity(3 + payload.len());
    out.push(scrcpy::CTRL_INJECT_TEXT);
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// `SET_CLIPBOARD`：sequence(8) + paste(1) + len(4) + UTF-8 正文。
///
/// `sequence` 恒 [`scrcpy::SEQUENCE_INVALID`]：本设计不解析 ack，去环靠内容幂等。
fn encode_set_clipboard(text: &str, paste: bool) -> Vec<u8> {
    let bytes = text.as_bytes();
    let take = bytes.len().min(scrcpy::CLIPBOARD_TEXT_MAX_LENGTH);
    let mut end = take;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let payload = &bytes[..end];
    let mut out = Vec::with_capacity(13 + payload.len());
    out.push(scrcpy::CTRL_SET_CLIPBOARD);
    out.extend_from_slice(&scrcpy::SEQUENCE_INVALID.to_be_bytes());
    out.push(u8::from(paste));
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// `INJECT_TOUCH`：action + pointerId(8) + x/y/width/height + pressure + actionButton + buttons。
#[allow(clippy::too_many_arguments)]
fn encode_touch(
    action: u8,
    x: u32,
    y: u32,
    width: u16,
    height: u16,
    pressure: u16,
    action_button: i32,
    buttons: i32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.push(scrcpy::CTRL_INJECT_TOUCH);
    out.push(action);
    out.extend_from_slice(&scrcpy::POINTER_ID_MOUSE.to_be_bytes());
    out.extend_from_slice(&(x as i32).to_be_bytes());
    out.extend_from_slice(&(y as i32).to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&pressure.to_be_bytes());
    out.extend_from_slice(&action_button.to_be_bytes());
    out.extend_from_slice(&buttons.to_be_bytes());
    out
}

/// `INJECT_SCROLL`：x/y/width/height + hScroll/vScroll(i16 定点) + buttons。
///
/// 4.1 的滚动量是 `i16` 定点：`格 × 0xFFFF`，夹到 `i16` 范围。
fn encode_scroll(x: u32, y: u32, width: u16, height: u16, h: f32, v: f32, buttons: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(21);
    out.push(scrcpy::CTRL_INJECT_SCROLL);
    out.extend_from_slice(&(x as i32).to_be_bytes());
    out.extend_from_slice(&(y as i32).to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&scroll_fixed(h).to_be_bytes());
    out.extend_from_slice(&scroll_fixed(v).to_be_bytes());
    out.extend_from_slice(&buttons.to_be_bytes());
    out
}

/// 格 → 4.1 定点（`i16`）。NaN 与超界都夹到边界，不 panic。
fn scroll_fixed(cells: f32) -> i16 {
    let scaled = cells * f32::from(i16::MAX);
    if scaled.is_nan() {
        return 0;
    }
    scaled.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}

fn encode_back_or_screen_on(action: u8) -> Vec<u8> {
    vec![scrcpy::CTRL_BACK_OR_SCREEN_ON, action]
}

pub async fn write_all(
    stream: &mut (impl AsyncWriteExt + Unpin),
    bytes: &[u8],
    cancel: &CancellationToken,
) -> Result<(), MirrorError> {
    let write = stream.write_all(bytes);
    tokio::pin!(write);
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(MirrorError::Cancelled),
        _ = tokio::time::sleep(CONTROL_WRITE) => {
            Err(ProtocolFault::ControlWriteTimeout.into())
        }
        res = &mut write => {
            res?;
            Ok(())
        }
    }
}

pub async fn write_display_power(
    stream: &mut TcpStream,
    on: bool,
    cancel: &CancellationToken,
) -> Result<(), MirrorError> {
    let bytes = encode(&MirrorControlMessage::DisplayPower { on });
    write_all(stream, &bytes, cancel).await
}

/// 控制通道读循环：解析 `DeviceMessage`，正文交独立通道。
///
/// 退出即会话失败：未知类型 / 长度超限 → `ProtocolFault`；对端关闭 → 掉线。
/// 不再静默 `break`（现状那样会让壳完全看不到链路已断）。
pub async fn read_device_messages(
    stream: OwnedReadHalf,
    cancel: CancellationToken,
    serial: String,
    generation: u64,
    texts: DeviceTextSink,
) -> ReadEnd {
    let sink = texts;
    let end = tokio::select! {
        _ = cancel.cancelled() => ReadEnd::Cancelled,
        end = devicemsg::read_loop(stream, |message| match message {
            DeviceMessage::Clipboard(text) => {
                let chars = text.chars().count();
                if !sink.offer(DeviceText {
                    serial: serial.clone(),
                    generation,
                    text,
                }) {
                    tracing::debug!(serial = %serial, chars, "设备剪贴板正文被丢弃（通道满或已关）");
                }
            }
            DeviceMessage::AckClipboard { sequence } => {
                // 本设计 sequence 恒 0、不请求 ack；识别后丢弃，不能当未知类型。
                tracing::trace!(serial = %serial, sequence, "收到剪贴板 ack（未请求）");
            }
            DeviceMessage::UhidOutput { id, data } => {
                // 本期不启 UHID；识别后丢弃。
                tracing::trace!(serial = %serial, id, bytes = data.len(), "收到 UHID 输出（未启用）");
            }
        }) => end,
    };
    match &end {
        ReadEnd::Fault(fault) => {
            tracing::error!(serial = %serial, generation, error = %fault, "控制通道协议错误，停止读取");
        }
        ReadEnd::Closed => {
            tracing::info!(serial = %serial, generation, "控制通道关闭（设备掉线）");
        }
        ReadEnd::Cancelled => {}
    }
    end
}

pub async fn drive_writes(
    mut stream: OwnedWriteHalf,
    mut rx: mpsc::Receiver<ControlCmd>,
    cancel: CancellationToken,
) {
    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => break,
            cmd = rx.recv() => {
                match cmd {
                    Some(ControlCmd::Send(bytes)) => {
                        if write_all(&mut stream, &bytes, &cancel).await.is_err() {
                            break;
                        }
                    }
                    Some(ControlCmd::Close) | None => break,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_power_on_is_type_10_true() {
        let bytes = encode(&MirrorControlMessage::DisplayPower { on: true });
        assert_eq!(bytes, vec![scrcpy::CTRL_SET_DISPLAY_POWER, 1]);
    }

    #[test]
    fn key_down_home_be() {
        let bytes = encode(&MirrorControlMessage::Key {
            keycode: 3,
            down: true,
            repeat: 0,
            meta_state: 0,
        });
        assert_eq!(bytes[0], scrcpy::CTRL_INJECT_KEYCODE);
        assert_eq!(bytes[1], scrcpy::ACTION_DOWN);
        assert_eq!(&bytes[2..6], &3i32.to_be_bytes());
        assert_eq!(bytes.len(), 14);
    }

    #[test]
    fn key_carries_repeat_and_meta_state() {
        let bytes = encode(&MirrorControlMessage::Key {
            keycode: 29,
            down: true,
            repeat: 2,
            meta_state: 0x1000 | 0x1,
        });
        assert_eq!(&bytes[6..10], &2i32.to_be_bytes());
        assert_eq!(&bytes[10..14], &0x1001i32.to_be_bytes());
    }

    #[test]
    fn touch_down_layout() {
        let bytes = encode(&MirrorControlMessage::Touch {
            action: scrcpy::ACTION_DOWN,
            x: 10,
            y: 20,
            width: 1080,
            height: 1920,
            pressure: scrcpy::TOUCH_PRESSURE_MAX,
            action_button: scrcpy::BUTTON_PRIMARY,
            buttons: scrcpy::BUTTON_PRIMARY,
        });
        assert_eq!(bytes[0], scrcpy::CTRL_INJECT_TOUCH);
        assert_eq!(bytes[1], scrcpy::ACTION_DOWN);
        assert_eq!(&bytes[2..10], &scrcpy::POINTER_ID_MOUSE.to_be_bytes());
        assert_eq!(&bytes[10..14], &10i32.to_be_bytes());
        assert_eq!(&bytes[14..18], &20i32.to_be_bytes());
        assert_eq!(&bytes[18..20], &1080u16.to_be_bytes());
        assert_eq!(&bytes[20..22], &1920u16.to_be_bytes());
        assert_eq!(&bytes[22..24], &scrcpy::TOUCH_PRESSURE_MAX.to_be_bytes());
        assert_eq!(bytes.len(), 32);
    }

    #[test]
    fn touch_up_is_zero_pressure_and_no_buttons() {
        let bytes = encode(&MirrorControlMessage::Touch {
            action: scrcpy::ACTION_UP,
            x: 1,
            y: 2,
            width: 3,
            height: 4,
            pressure: 0,
            action_button: 0,
            buttons: 0,
        });
        assert_eq!(&bytes[22..24], &0u16.to_be_bytes());
        assert_eq!(&bytes[24..28], &0i32.to_be_bytes());
        assert_eq!(&bytes[28..32], &0i32.to_be_bytes());
    }

    #[test]
    fn scroll_uses_i16_fixed_point() {
        let bytes = encode(&MirrorControlMessage::Scroll {
            x: 5,
            y: 6,
            width: 1080,
            height: 1920,
            h: 0.0,
            v: 1.0,
            buttons: 0,
        });
        assert_eq!(bytes[0], scrcpy::CTRL_INJECT_SCROLL);
        assert_eq!(&bytes[1..5], &5i32.to_be_bytes());
        assert_eq!(&bytes[5..9], &6i32.to_be_bytes());
        assert_eq!(&bytes[9..11], &1080u16.to_be_bytes());
        assert_eq!(&bytes[11..13], &1920u16.to_be_bytes());
        assert_eq!(&bytes[13..15], &0i16.to_be_bytes());
        // 1 格 = i16::MAX 定点。
        assert_eq!(&bytes[15..17], &i16::MAX.to_be_bytes());
        assert_eq!(bytes.len(), 21);
    }

    #[test]
    fn scroll_clamps_instead_of_overflowing() {
        // 大滚动量与 NaN 都夹到边界，不 panic、不回绕。
        assert_eq!(scroll_fixed(100.0), i16::MAX);
        assert_eq!(scroll_fixed(-100.0), i16::MIN);
        assert_eq!(scroll_fixed(f32::NAN), 0);
        assert_eq!(scroll_fixed(0.0), 0);
    }

    #[test]
    fn text_is_length_prefixed_utf8() {
        let bytes = encode(&MirrorControlMessage::Text { text: "hi".into() });
        assert_eq!(bytes[0], scrcpy::CTRL_INJECT_TEXT);
        assert_eq!(&bytes[1..3], &2u16.to_be_bytes());
        assert_eq!(&bytes[3..], b"hi");
    }

    #[test]
    fn text_truncates_on_char_boundary() {
        // 300 字节上限落在多字节码点中间时必须退到边界，不能切出非法 UTF-8。
        let text = "字".repeat(200); // 3 字节/字
        let bytes = encode(&MirrorControlMessage::Text { text });
        let len = u16::from_be_bytes([bytes[1], bytes[2]]) as usize;
        assert!(len <= scrcpy::INJECT_TEXT_MAX_LENGTH);
        assert_eq!(len % 3, 0);
        assert!(std::str::from_utf8(&bytes[3..]).is_ok());
    }

    #[test]
    fn set_clipboard_layout_is_sequence_paste_len_text() {
        let bytes = encode(&MirrorControlMessage::SetClipboard {
            text: "abc".into(),
            paste: false,
        });
        assert_eq!(bytes[0], scrcpy::CTRL_SET_CLIPBOARD);
        assert_eq!(&bytes[1..9], &scrcpy::SEQUENCE_INVALID.to_be_bytes());
        assert_eq!(bytes[9], 0);
        assert_eq!(&bytes[10..14], &3u32.to_be_bytes());
        assert_eq!(&bytes[14..], b"abc");
        assert_eq!(bytes.len(), 17);
    }

    #[test]
    fn get_clipboard_is_type_8_and_copy_key() {
        assert_eq!(
            encode(&MirrorControlMessage::GetClipboard {
                copy_key: scrcpy::COPY_KEY_COPY
            }),
            vec![scrcpy::CTRL_GET_CLIPBOARD, scrcpy::COPY_KEY_COPY]
        );
    }

    #[test]
    fn empty_commands_are_single_byte() {
        assert_eq!(
            encode(&MirrorControlMessage::ExpandNotification),
            vec![scrcpy::CTRL_EXPAND_NOTIFICATION]
        );
        assert_eq!(
            encode(&MirrorControlMessage::RotateDevice),
            vec![scrcpy::CTRL_ROTATE_DEVICE]
        );
    }
}
