//! yohu-mirror — 官方 scrcpy-server 4.1 + 自写桌面客户端。
//!
//! 依赖方向：yohu-mirror → yohu-adb / yohu-runtime → yohu-protocol。
//! 零 Tauri。编码包经 [`FramePipe`] 交给壳内呈现（ADR-v6-024）。

mod argv;
mod codec;
mod consts;
mod control;
mod demux;
mod devicemsg;
mod emit;
mod error;
mod frame;
mod pump;
mod service;
mod session;
mod slot;
mod text_chan;
mod tunnel;
mod warm;

pub use codec::{PIPE_H264, PIPE_H265};
pub use devicemsg::{DeviceMessage, ReadEnd};
pub use error::MirrorError;
pub use frame::{content_size_usable, EncodedFrame, FramePipe};
pub use service::{MirrorService, SessionRow};
pub use session::MirrorSessionRequest;
pub use text_chan::{
    channel as device_text_channel, DeviceText, DeviceTextReceiver, DeviceTextSink,
};
