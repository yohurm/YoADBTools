//! HWND 宿主：交换链 + [`Stage`] + 输入。不持有解码座。
//!
//! Host 锁只护 Stage 与 Gpu 所有权。`wndproc` 不进这把锁。
//! `SetWindowPos` / `ShowWindow` / `ResizeBuffers` / DComp Commit / DXGI Present
//! 在锁外跑：它们会泵消息，`Mutex` 不能重入。

#![cfg(windows)]

use std::sync::{Arc, Mutex};

use tokio::sync::mpsc as tokio_mpsc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowLongPtrW, SetWindowLongPtrW, ShowWindow, GWLP_USERDATA,
    SW_SHOWNOACTIVATE,
};
use yohu_mirror::{content_size_usable, MirrorService};
use yohu_protocol::{layout_is_presentable, AppEvent, MirrorLayout};

use super::follow::GeomHost;
use super::gpu::Gpu;
use super::mf::DecodedPicture;
use crate::mirror_present::input::InputMachine;
use crate::mirror_present::present_beat::{
    open_pipe, present_miss, release_pipe, settle_presented_frame, PresentBeat,
};
use crate::mirror_present::stage::{OccupancyMotion, PictureAdmit, Stage};
use crate::mirror_present::{screenshot_sampled, PresentError};

struct ClipJob {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    radius: u32,
    motion: OccupancyMotion,
}

struct GpuJob {
    gpu: Gpu,
    resize: Option<(u32, u32)>,
    clip: Option<ClipJob>,
    replay: Option<(crate::mirror_present::scale::Letterbox, u32)>,
}

struct Slot {
    host: Mutex<Host>,
}

pub struct Host {
    pub stage: Stage,
    gpu: Option<Gpu>,
    hand: InputMachine,
    beat: PresentBeat,
    skip_logged: Option<(bool, u32, u32)>,
    event_tx: tokio_mpsc::Sender<AppEvent>,
    geom: Arc<GeomHost>,
}

impl Host {
    pub fn new(
        serial: String,
        gpu: Gpu,
        mirror: Arc<MirrorService>,
        event_tx: tokio_mpsc::Sender<AppEvent>,
        geom: Arc<GeomHost>,
    ) -> Self {
        Self {
            stage: Stage::new(serial),
            gpu: Some(gpu),
            hand: InputMachine::new(mirror),
            beat: PresentBeat::new(),
            skip_logged: None,
            event_tx,
            geom,
        }
    }

    pub fn apply_layout(&mut self, hwnd: HWND, layout: &MirrorLayout) {
        let prev = self.stage.serial.clone();
        self.stage.apply_layout(layout);
        if self.stage.serial != prev {
            self.geom.unregister(&prev);
            self.geom.register(&self.stage.serial, hwnd.0 as isize);
        }
        tracing::info!(
            serial = %self.stage.serial,
            x = layout.x,
            y = layout.y,
            w = layout.width,
            h = layout.height,
            visible = layout.visible,
            dpr = layout.dpr,
            fullscreen = layout.fullscreen,
            paused = layout.paused,
            bound = self.stage.bound(),
            video_w = self.stage.video_size().0,
            video_h = self.stage.video_size().1,
            "投屏可用区已交给几何宿主"
        );
        self.hand.lift_without_control(&self.stage);
    }

    pub fn bind(&mut self, hwnd: HWND, serial: String, generation: u64) {
        if self.stage.serial != serial {
            self.geom.unregister(&self.stage.serial);
            self.geom.register(&serial, hwnd.0 as isize);
        }
        open_pipe(&mut self.beat, &mut self.stage, serial, generation);
    }

    /// 表面重建时槽里已有同代画面：直接进 Video，禁止再走 Loading→Fill。
    pub fn resume_live_frame(&mut self, content_w: u32, content_h: u32) {
        self.stage.adopt_encoded_size(content_w, content_h);
        if self.stage.bound() && content_size_usable(content_w, content_h) {
            self.stage.mark_frame();
        }
    }

    pub fn unbind(&mut self, target: &str) -> bool {
        release_pipe(&mut self.stage, &mut self.hand, target)
    }

    /// 一批语义输入（`mirror.input` 的落点）。
    ///
    /// **世代对账在这里**（唯一处）：`serial` 不符或 `generation` 为 0 / 与 `Stage`
    /// 不符，整批丢弃并记 debug——不拆分、不重排、不跨批搬移。
    pub fn handle_input(
        &mut self,
        serial: &str,
        generation: u64,
        events: &[yohu_protocol::MirrorInputEvent],
    ) {
        if self.stage.serial != serial {
            tracing::debug!(serial, stage = %self.stage.serial, "输入批次 serial 不符，整批丢弃");
            return;
        }
        if generation == 0 || generation != self.stage.generation {
            tracing::debug!(
                serial,
                generation,
                stage_generation = self.stage.generation,
                "输入批次世代不符，整批丢弃"
            );
            return;
        }
        let target = InputMachine::target_of(&self.stage);
        self.hand.apply_batch(serial, events, target);
    }

    pub fn end_press(&mut self) {
        let serial = self.stage.serial.clone();
        self.hand.lift_all(&serial);
    }

    fn write_geom_visible(&mut self) {
        self.geom
            .set_visible(&self.stage.serial, self.stage.visible());
        let (stroke_px, border) = self.stage.panel_stroke();
        let radius = self.stage.corner_radius();
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_panel_chrome(radius, stroke_px, border);
        }
    }

    fn plan_gpu(&mut self, hwnd: HWND, motion: OccupancyMotion) -> Option<GpuJob> {
        let (w, h) = client_px(hwnd)?;
        self.stage.set_host_size(w, h);
        if !layout_is_presentable(w, h) {
            return None;
        }
        let gpu = self.gpu.take()?;
        let resize = if gpu.matches_host(w, h) {
            None
        } else {
            Some((w, h))
        };
        let (cx, cy, cw, ch) = self.stage.occupancy();
        let replay = if self.stage.shows_video() {
            Some((self.stage.dest(), self.stage.letterbox_argb()))
        } else {
            None
        };
        Some(GpuJob {
            gpu,
            resize,
            clip: Some(ClipJob {
                x: cx,
                y: cy,
                w: cw,
                h: ch,
                radius: self.stage.corner_radius(),
                motion,
            }),
            replay,
        })
    }

    fn gpu_matches_host(&self) -> bool {
        let (w, h) = self.stage.host_size();
        self.gpu.as_ref().is_some_and(|g| g.matches_host(w, h))
    }

    fn prepare_video(
        &mut self,
        width: u32,
        height: u32,
    ) -> Option<(Gpu, crate::mirror_present::scale::Letterbox, u32)> {
        let _ = self.stage.set_video_size(width, height);
        if self.stage.admit_picture() == PictureAdmit::WaitingLayout {
            // 这一拍不收图只是「HWND 还没 resize 到目标尺寸」的瞬时态：表面刚重建时
            // host 还是 `PRESENT_BOOTSTRAP_PX=16`，同一拍内 `follow_host_size` 会把
            // 真实客户区写回来，下一拍 `tick_picture` 立刻补画。这里按 key 去重后记
            // debug——用 warn 会让「读日志的人」把正常启动瞬态当成故障。
            let (lw, lh) = self.stage.host_size();
            let key = (self.stage.visible(), lw, lh);
            if self.skip_logged != Some(key) {
                self.skip_logged = Some(key);
                tracing::debug!(
                    serial = %self.stage.serial,
                    visible = self.stage.visible(),
                    layout_w = lw,
                    layout_h = lh,
                    "投屏 Present 跳过：等待有效 layout"
                );
            }
            return None;
        }
        if self.stage.admit_picture() != PictureAdmit::Ready || !self.gpu_matches_host() {
            return None;
        }
        self.skip_logged = None;
        let dest = self.stage.dest();
        let letterbox = self.stage.letterbox_argb();
        let gpu = self.gpu.take()?;
        Some((gpu, dest, letterbox))
    }

    fn commit_video(
        &mut self,
        width: u32,
        height: u32,
        presented: bool,
        error: Option<&windows::core::Error>,
    ) -> bool {
        let miss = present_miss(error.map(|e| e as &dyn std::fmt::Display));
        settle_presented_frame(
            &mut self.beat,
            &mut self.stage,
            &self.event_tx,
            width,
            height,
            presented,
            miss,
        )
    }

    fn prepare_chrome(&self) -> Option<crate::mirror_present::stage::ChromeDraw> {
        if !self.gpu_matches_host() {
            return None;
        }
        self.stage.chrome_draw()
    }
}

fn client_px(hwnd: HWND) -> Option<(u32, u32)> {
    let mut rc = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rc).ok()?;
    }
    Some((
        (rc.right - rc.left).max(0) as u32,
        (rc.bottom - rc.top).max(0) as u32,
    ))
}

fn run_gpu_job(mut job: GpuJob) -> Gpu {
    if let Some((w, h)) = job.resize {
        if let Err(e) = job.gpu.resize(w, h) {
            tracing::error!(error = %e, w, h, "投屏 swapchain resize 失败");
        }
    }
    if let Some(c) = job.clip {
        match job
            .gpu
            .set_occupancy_clip(c.x, c.y, c.w, c.h, c.radius, c.motion)
        {
            Ok(true) if c.motion.interpolates() => tracing::info!(
                clip_x = c.x,
                clip_y = c.y,
                clip_w = c.w,
                clip_h = c.h,
                ?c.motion,
                spec = ?c.motion.spec(),
                "投屏占用盒 DComp clip"
            ),
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "投屏占用 clip 失败"),
        }
    }
    if let Some((dest, letterbox)) = job.replay {
        job.gpu.set_letterbox_argb(letterbox);
        if let Err(e) = job.gpu.replay_last(dest) {
            tracing::debug!(error = %e, "投屏 resize 后重画上一帧失败");
        }
    }
    job.gpu
}

fn finish_gpu(hwnd: HWND, gpu: Gpu) {
    let _ = with_host(hwnd, |h| h.gpu = Some(gpu));
}

pub fn follow_host_size(hwnd: HWND) {
    let job = with_host(hwnd, |h| h.plan_gpu(hwnd, OccupancyMotion::Follow)).flatten();
    if let Some(job) = job {
        finish_gpu(hwnd, run_gpu_job(job));
    }
}

/// 侧栏只改 DComp clip；HWND 只在主窗客户区变化时 SetWindowPos。
pub fn flush_occupancy(hwnd: HWND) {
    let Some((geom, serial, motion)) = with_host(hwnd, |h| {
        let motion = h.stage.occupancy_motion();
        h.write_geom_visible();
        (Arc::clone(&h.geom), h.stage.serial.clone(), motion)
    }) else {
        return;
    };
    geom.place_owned(&serial);
    let job = with_host(hwnd, |h| h.plan_gpu(hwnd, motion)).flatten();
    if let Some(job) = job {
        finish_gpu(hwnd, run_gpu_job(job));
    }
}

pub fn apply_input(
    hwnd: HWND,
    serial: &str,
    generation: u64,
    events: &[yohu_protocol::MirrorInputEvent],
) {
    let _ = with_host(hwnd, |h| h.handle_input(serial, generation, events));
}

/// 设置热更新：右键 / 中键策略。呈现线程只读这份快照，不读设置存储。
pub fn apply_input_mapping(hwnd: HWND, bits: u8) {
    let _ = with_host(hwnd, |h| {
        h.hand
            .set_mapping(crate::mirror_present::input::mapping::InputMapping::from_bits(bits));
    });
}

pub fn screenshot_hwnd(hwnd: HWND, path: &str) -> Result<(), PresentError> {
    let gpu = with_host(hwnd, |h| h.gpu.take()).flatten();
    let Some(mut gpu) = gpu else {
        return screenshot_sampled(path, None);
    };
    let sample = match gpu.screenshot_bgra() {
        Ok(pixels) => pixels.map(Ok),
        Err(_) => Some(Err(())),
    };
    let _ = with_host(hwnd, |h| h.gpu = Some(gpu));
    screenshot_sampled(path, sample)
}

fn slot_of(hwnd: HWND) -> Option<&'static Slot> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if ptr == 0 {
            return None;
        }
        Some(&*(ptr as *const Slot))
    }
}

pub fn with_host<R>(hwnd: HWND, f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    let slot = slot_of(hwnd)?;
    let mut guard = slot.host.lock().ok()?;
    Some(f(&mut guard))
}

pub fn install(hwnd: HWND, host: Host) {
    let state = Box::new(Slot {
        host: Mutex::new(host),
    });
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
    }
}

pub fn uninstall(hwnd: HWND) -> Option<String> {
    with_host(hwnd, |h| h.end_press());
    unsafe {
        let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        if ptr == 0 {
            return None;
        }
        let boxed = Box::from_raw(ptr as *mut Slot);
        let host = boxed.host.into_inner().unwrap_or_else(|p| p.into_inner());
        Some(host.stage.serial)
    }
}

pub fn present_picture(
    hwnd: HWND,
    content_w: u32,
    content_h: u32,
    picture_w: u32,
    picture_h: u32,
    picture: DecodedPicture,
) -> bool {
    let size_changed =
        with_host(hwnd, |h| h.stage.set_video_size(content_w, content_h)).unwrap_or(false);
    if size_changed {
        flush_occupancy(hwnd);
    }
    let prepared = with_host(hwnd, |h| h.prepare_video(content_w, content_h)).flatten();
    let Some((mut gpu, dest, letterbox)) = prepared else {
        return false;
    };
    gpu.set_letterbox_argb(letterbox);
    let drawn = match &picture {
        DecodedPicture::Nv12(nv12) => {
            gpu.present_cpu_nv12(picture_w, picture_h, content_w, content_h, nv12, dest)
        }
        DecodedPicture::Gpu {
            texture,
            subresource,
            ..
        } => gpu.present_gpu_nv12(content_w, content_h, texture, *subresource, dest),
    };
    let presented = drawn.is_ok();
    let mut show = false;
    with_host(hwnd, |h| {
        h.gpu = Some(gpu);
        show = h.commit_video(content_w, content_h, presented, drawn.as_ref().err());
    });
    if show {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    presented
}

pub fn present_chrome(hwnd: HWND, spin: f32) {
    let prepared = with_host(hwnd, |h| {
        let draw = h.prepare_chrome()?;
        let gpu = h.gpu.take()?;
        Some((draw, gpu))
    })
    .flatten();
    let Some((draw, mut gpu)) = prepared else {
        return;
    };
    let spec = draw.spec(spin);
    let ok = if let Err(e) = gpu.present_chrome(&spec) {
        tracing::warn!(error = %e, "投屏 chrome Present 失败");
        false
    } else {
        true
    };
    let _ = with_host(hwnd, |h| h.gpu = Some(gpu));
    if ok {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

pub fn loading(hwnd: HWND) -> bool {
    with_host(hwnd, |h| h.stage.is_loading()).unwrap_or(false)
}
