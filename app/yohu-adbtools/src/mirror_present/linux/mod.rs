//! Linux 呈现（ADR-v6-042）。
//!
//! 有 H.264 VLD 时 Convert 走 libva。否则在本目录 `dlopen` Cisco OpenH264。
//! 两种画面都画进已记下的 `GtkWindow` 的 GDK 子窗口。`Caps.id` 仍是 `vaapi`。
//! 不链 FFmpeg、libavcodec，也不使用 FFmpeg 的 vaapi 封装。

mod color;
mod h264;
mod host;
mod openh264;
pub(super) use openh264::locate as locate_openh264;
mod surface;
mod vaapi;
mod widget;

use super::backend::Caps;
pub use surface::spawn_surface;

pub const ID: &str = "vaapi";

pub fn probe() -> Caps {
    let found = vaapi::probe_caps();
    if found.h264 {
        tracing::info!("VA-API 有 H.264 VLD");
    }
    if found.hevc {
        tracing::info!("VA-API 有 HEVC Main VLD。本版还不能提交 HEVC 画面，会话仍用 H.264");
    }
    Caps {
        id: ID,
        hevc: false,
    }
}
