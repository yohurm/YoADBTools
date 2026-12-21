//! macOS 后端：VideoToolbox + 嵌入 NSView（ADR-v6-028/030）。
//!
//! 禁止用 FFmpeg 或 libavcodec 的 videotoolbox 封装填这个模块。

mod decode;
mod host;
mod scale;
mod surface;
mod view;
mod vt;

use super::backend::Caps;
pub use surface::spawn_surface;

pub const ID: &str = "videotoolbox";

pub fn probe() -> Caps {
    Caps {
        id: ID,
        hevc: vt::hevc_available(),
    }
}
