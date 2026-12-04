//! 壳内投屏呈现：编译期系统硬解（ADR-v6-024/026/027/028/030/032）。
//!
//! Windows = Media Foundation → D3D11 YUV → HWND。
//! macOS = VideoToolbox → NSView。Linux 预留，禁止 FFmpeg。
//! UI 上报稳定可用区；表面独占像素。解码会话跟 `mirror.start`/`stop` 走，表面跟舞台可见性走。
//!
//! Linux 的 Convert / Present 在 `linux/`（ADR-v6-042）：有 H.264 VLD 用 libva，
//! 否则 `dlopen` Cisco OpenH264，画进已记下的 `GtkWindow` 子窗口。`Caps.id` 仍是 `vaapi`。
#![cfg_attr(target_os = "linux", allow(dead_code))]

mod annexb;
mod backend;
pub(crate) mod input;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod png;
mod present_beat;
mod scale;
mod stage;
mod stage_copy;
mod stage_palette;
#[cfg(windows)]
mod windows;

pub use backend::{AnnexBDecoder, Caps};
pub(crate) use stage_copy::session_failure_hole;
#[cfg(windows)]
pub use windows::MfDecoder;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use backend::PresentBind;

use tokio::sync::mpsc as tokio_mpsc;
use yohu_mirror::{content_size_usable, FramePipe, MirrorService};
use yohu_protocol::{layout_is_presentable, AppEvent, MirrorLayout};

use backend::Cmd;

#[cfg(windows)]
use windows::{D3dDevice, DecodeSeat, GeomHost, PictureBank};

/// 呈现侧可映射错误。IPC 码由 `ipc_present` 按变体判定，禁止扫字符串。
#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum PresentError {
    #[error("当前没有投屏画面")]
    Empty,
    #[error("截图设备与当前舞台不一致")]
    SerialMismatch,
    #[error("呈现线程已退出")]
    Exited,
    #[error("截图超时")]
    Timeout,
    #[error("当前平台没有投屏硬解")]
    Unimplemented,
    /// 没有 VLD，并且用户关掉了 Cisco 二进制。洞标题仍是「没有画面」。
    #[cfg(target_os = "linux")]
    #[error(
        "已关闭 OpenH264 Video Codec provided by Cisco Systems, Inc.。没有硬解时，请在设置里重新打开这份单独下载的二进制"
    )]
    OpenH264Disabled,
    /// 没有 VLD，机器上也还没有那份单独下载的 .so。
    #[cfg(target_os = "linux")]
    #[error(
        "还没有单独下载的 OpenH264 二进制。请放到数据目录的 openh264/ 下（libopenh264.so.7），或让 YOHU_OPENH264 指向该文件。设置里可以关闭再打开 OpenH264 Video Codec provided by Cisco Systems, Inc."
    )]
    OpenH264Missing,
    #[error("截图写入失败")]
    ScreenshotWrite,
    #[error("截图读取失败")]
    ScreenshotRead,
}

/// 缺文件说明里的这一句。洞上的下载按钮和「让网页盖住 GTK 子窗口」都认它。
#[cfg(target_os = "linux")]
pub(crate) fn openh264_download_hole(body: &str) -> bool {
    body.contains("还没有单独下载的 OpenH264")
}

pub struct PresentHost {
    hevc_ok: AtomicBool,
    event_tx: tokio_mpsc::Sender<AppEvent>,
    mirror: Arc<MirrorService>,
    present_bind: Arc<Mutex<PresentBind>>,
    inner: Mutex<Inner>,
    #[cfg(windows)]
    geom: Arc<GeomHost>,
    #[cfg(windows)]
    d3d: Mutex<Option<Arc<D3dDevice>>>,
    #[cfg(windows)]
    pictures: Arc<PictureBank>,
    /// 用户可以关掉 Cisco 二进制。默认开。只在 Linux 读取。
    #[cfg(target_os = "linux")]
    openh264_on: Arc<AtomicBool>,
    /// 数据目录下的 `openh264/`。二进制不进安装包。
    #[cfg(target_os = "linux")]
    openh264_dir: Mutex<std::path::PathBuf>,
}

struct Inner {
    owner: isize,
    /// 主窗至多一块舞台表面（本期否决多设备同时投屏）。
    surface: Option<Sender<Cmd>>,
    /// 输入专道（有界，见 `backend::CMD_INPUT_CAP`）。与 `surface` 同生共死。
    input_chan: Option<backend::InputChan>,
    /// 当前舞台 serial；与 `screenshot` 参数对账。
    stage_serial: Option<String>,
    /// 仅工作台在 `screen-mirror` 为当前模块时为 true。淡出中的 View 报 layout 也不得建窗。
    active: bool,
    /// 解码座身份。跟 start/stop，不跟 HWND。
    live_bind: Option<(String, u64, Arc<FramePipe>)>,
    /// 舞台可见时最后一次 avail。`setActive(true)` 用它建窗。
    last_layout: Option<MirrorLayout>,
    /// 当前会话的 session 内容尺寸。Live 即可记下，不必等首帧。
    last_content: Option<(String, u32, u32)>,
    /// 已出画与上一拍 fps。跟呈现服务，不跟 HWND。
    paint: Option<PaintNote>,
    /// 从开到关调用 shutdown 的次数。已经关闭再关不加。
    closes: u32,
    /// 最近一次下发的输入映射位（右键 2 bit + 中键 2 bit）。新表面创建后按它补推。
    input_bits: Option<u8>,
    #[cfg(windows)]
    decode: Option<DecodeSeat>,
}

struct PaintNote {
    serial: String,
    generation: u64,
    painted_fps: u32,
}

pub fn probe() -> Caps {
    #[cfg(windows)]
    {
        Caps {
            id: windows::ID,
            hevc: windows::hevc_available(),
        }
    }
    #[cfg(target_os = "macos")]
    {
        macos::probe()
    }
    #[cfg(target_os = "linux")]
    {
        linux::probe()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        Caps {
            id: "none",
            hevc: false,
        }
    }
}

pub(crate) fn lock_present<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("present lock poisoned")
}

pub(crate) fn present_thread_name(serial: &str) -> String {
    format!("mirror-present-{serial}")
}

pub(crate) fn spawn_present_thread(name: String, body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .name(name)
        .spawn(body)
        .expect("spawn present thread");
}

impl PresentHost {
    fn assemble(event_tx: tokio_mpsc::Sender<AppEvent>, mirror: Arc<MirrorService>) -> Arc<Self> {
        #[cfg(windows)]
        let geom = GeomHost::new();
        Arc::new(Self {
            hevc_ok: AtomicBool::new(false),
            event_tx,
            mirror,
            present_bind: Arc::new(Mutex::new(PresentBind::Idle)),
            inner: Mutex::new(Inner {
                owner: 0,
                surface: None,
                input_chan: None,
                stage_serial: None,
                active: false,
                live_bind: None,
                last_layout: None,
                last_content: None,
                paint: None,
                closes: 0,
                input_bits: None,
                #[cfg(windows)]
                decode: None,
            }),
            #[cfg(windows)]
            geom,
            #[cfg(windows)]
            d3d: Mutex::new(None),
            #[cfg(windows)]
            pictures: Arc::new(PictureBank::new()),
            #[cfg(target_os = "linux")]
            openh264_on: Arc::new(AtomicBool::new(true)),
            #[cfg(target_os = "linux")]
            openh264_dir: Mutex::new(std::path::PathBuf::new()),
        })
    }

    /// 设置里的 OpenH264 开关。关掉之后，没有 VLD 的机器停在许可说明。
    #[cfg(target_os = "linux")]
    pub fn set_openh264_enabled(&self, on: bool) {
        self.openh264_on.store(on, Ordering::SeqCst);
    }

    /// 单独下载的 Cisco 二进制目录。不是安装包里的路径。
    #[cfg(target_os = "linux")]
    pub fn set_openh264_dir(&self, dir: std::path::PathBuf) {
        *lock_present(&self.openh264_dir) = dir;
    }

    /// `locate` 已经能找到一份 .so（环境变量或数据目录）。其他系统没有这条下载。
    #[cfg(target_os = "linux")]
    pub fn openh264_located(&self) -> bool {
        let dir = lock_present(&self.openh264_dir).clone();
        linux::locate_openh264(&dir).is_some()
    }

    #[cfg(not(target_os = "linux"))]
    pub fn openh264_located(&self) -> bool {
        true
    }

    pub fn new(event_tx: tokio_mpsc::Sender<AppEvent>, mirror: Arc<MirrorService>) -> Arc<Self> {
        // HEVC 探测会走 Media Foundation，冷启动可达数秒；禁止挡 setup / 首屏。
        let host = Self::assemble(event_tx, mirror);
        let probe_host = Arc::clone(&host);
        tauri::async_runtime::spawn(async move {
            match tokio::task::spawn_blocking(probe).await {
                Ok(caps) => {
                    probe_host.hevc_ok.store(caps.hevc, Ordering::SeqCst);
                    tracing::info!(backend = caps.id, hevc_ok = caps.hevc, "投屏后端探测");
                }
                Err(e) => tracing::warn!("投屏后端探测失败: {e}"),
            }
        });
        host
    }

    pub fn hevc_ok(&self) -> bool {
        self.hevc_ok.load(Ordering::SeqCst)
    }

    pub fn set_owner(&self, owner: isize) {
        lock_present(&self.inner).owner = owner;
        #[cfg(windows)]
        self.geom.set_owner(owner);
    }

    /// 入座解码座。未 active 只持座；建窗只走 `setActive(true)` 之后的 `layout`。
    pub fn attach(&self, serial: &str, generation: u64, pipe: Arc<FramePipe>) {
        #[cfg(windows)]
        let d3d = self.ensure_d3d();
        let (tx, last) = {
            let mut inner = lock_present(&self.inner);
            #[cfg(windows)]
            let same = inner
                .live_bind
                .as_ref()
                .is_some_and(|(s, g, _)| s == serial && *g == generation);
            inner.live_bind = Some((serial.to_string(), generation, pipe.clone()));
            #[cfg(windows)]
            if !same {
                inner.decode = None;
                if let Some(d3d) = d3d {
                    inner.decode = Some(DecodeSeat::start(
                        d3d,
                        pipe.clone(),
                        Arc::clone(&self.pictures),
                        serial.to_string(),
                        generation,
                    ));
                }
            }
            (inner.surface.clone(), inner.last_content.clone())
        };
        if let Some(tx) = tx {
            send_bind(&tx, serial, generation, pipe);
            send_last_content(&tx, &last, serial);
        }
    }

    /// 停解码座、舞台改画 chrome。表面仍在。同 serial 的 live_bind 丢掉；异 serial 保留。
    pub fn unbind(&self, serial: &str) {
        let mut inner = lock_present(&self.inner);
        #[cfg(windows)]
        let drop_seat = inner.live_bind.as_ref().is_some_and(|(s, ..)| s == serial);
        apply_pending_unbind(&mut inner.live_bind, serial);
        if inner
            .last_content
            .as_ref()
            .is_some_and(|(s, ..)| s == serial)
        {
            inner.last_content = None;
        }
        #[cfg(windows)]
        if drop_seat {
            inner.decode = None;
            self.pictures.clear();
        }
        if inner
            .paint
            .as_ref()
            .is_some_and(|note| note.serial == serial)
        {
            inner.paint = None;
        }
        if let Some(tx) = inner.surface.as_ref() {
            let _ = tx.send(Cmd::UnbindPipe {
                serial: serial.to_string(),
            });
        }
    }

    /// 首帧与 fps 节拍。拆 HWND 不清。
    pub fn note_painted(&self, serial: &str, generation: u64, painted_fps: u32) {
        let mut inner = lock_present(&self.inner);
        inner.paint = Some(PaintNote {
            serial: serial.to_string(),
            generation,
            painted_fps,
        });
    }

    /// 这一代是否已经出画，以及上一拍 fps。对不上则为没有。
    pub fn paint_for(&self, serial: &str, generation: u64) -> (bool, u32) {
        let inner = lock_present(&self.inner);
        match &inner.paint {
            Some(note) if note.serial == serial && note.generation == generation => {
                (true, note.painted_fps)
            }
            _ => (false, 0),
        }
    }

    /// 这一台的呈现绑定，以及无原生表面时洞里要画的句子。对不上舞台则为空。
    pub fn hole_for(&self, serial: &str) -> (yohu_protocol::PresentBindState, String, String) {
        let stage = lock_present(&self.inner).stage_serial.clone();
        if stage.as_deref().is_some_and(|current| current != serial) {
            return (
                yohu_protocol::PresentBindState::Idle,
                String::new(),
                String::new(),
            );
        }
        let guard = self.present_bind.lock().expect("present bind poisoned");
        let bind = guard.wire();
        let (title, body) = guard.hole();
        (bind, title, body)
    }

    /// 上次可回放 layout 上的暂停与全屏。serial 对不上则为关。
    pub fn replay_flags(&self, serial: &str) -> (bool, bool) {
        let inner = lock_present(&self.inner);
        match &inner.last_layout {
            Some(layout) if layout.serial == serial => (layout.paused, layout.fullscreen),
            _ => (false, false),
        }
    }

    #[cfg(test)]
    pub fn close_count(&self) -> u32 {
        lock_present(&self.inner).closes
    }

    /// 工作台拥有舞台开关。未激活时一切 `mirror.layout`（含 `visible=true`）丢弃。
    /// 激活时用上次 avail 建窗，铬深浅改用这次传入的已解析主题。解码座继续跑。已经是目标开闭则不再 shutdown。
    pub fn set_active(&self, active: bool, dark: bool) {
        enum Step {
            On(Option<MirrorLayout>, bool),
            Off,
        }
        let step = {
            let mut inner = lock_present(&self.inner);
            if inner.active == active {
                return;
            }
            inner.active = active;
            if active {
                Step::On(inner.last_layout.clone(), dark)
            } else {
                inner.closes += 1;
                Step::Off
            }
        };
        match step {
            Step::On(Some(layout), dark) => {
                let layout = avail_for_replay(layout, dark);
                tracing::info!(
                    serial = %layout.serial,
                    w = layout.width,
                    h = layout.height,
                    dark = layout.dark,
                    "投屏舞台激活，沿用上次 avail"
                );
                self.layout(layout);
            }
            Step::On(None, _) => {
                tracing::info!("投屏舞台激活");
            }
            Step::Off => {
                tracing::info!("投屏舞台关闭（模块不是投屏）");
                self.shutdown();
            }
        }
    }

    #[cfg(test)]
    fn cached_avail(&self) -> Option<(bool, u32, u32)> {
        lock_present(&self.inner)
            .last_layout
            .as_ref()
            .map(|layout| (layout.dark, layout.width, layout.height))
    }

    pub fn layout(&self, layout: MirrorLayout) {
        let active = lock_present(&self.inner).active;
        if !active {
            tracing::info!(
                serial = %layout.serial,
                visible = layout.visible,
                "投屏 layout 丢弃：舞台未激活"
            );
            return;
        }
        if layout_replayable(&layout) {
            let mut inner = lock_present(&self.inner);
            inner.last_layout = Some(layout.clone());
        }
        if !layout_replayable(&layout) {
            tracing::info!(
                serial = %layout.serial,
                visible = layout.visible,
                w = layout.width,
                h = layout.height,
                "投屏舞台关闭（离开可用区）"
            );
            self.shutdown();
            return;
        }
        let created = match self.ensure_surface(&layout.serial) {
            SurfaceEnsure::Failed => return,
            SurfaceEnsure::Created => true,
            SurfaceEnsure::Ready => false,
        };
        let tx = {
            let mut inner = lock_present(&self.inner);
            inner.stage_serial = Some(layout.serial.clone());
            inner.surface.clone()
        };
        if let Some(tx) = tx {
            let _ = tx.send(Cmd::Layout(layout));
        }
        // 先 Layout：Stage 可呈现后再 Bind，resume 才能立刻 Present。
        if created {
            self.flush_live_bind();
        }
    }

    /// 舞台是否激活（投屏剪贴板门控用）。
    pub fn is_active(&self) -> bool {
        lock_present(&self.inner).active
    }

    /// 当前舞台的序列号是否就是 `serial`（投屏剪贴板门控用）。
    pub fn is_stage_serial(&self, serial: &str) -> bool {
        lock_present(&self.inner).stage_serial.as_deref() == Some(serial)
    }

    /// 一批语义输入（`mirror.input` 的落点）。世代校验在命令层完成。
    pub fn input(
        &self,
        serial: &str,
        generation: u64,
        events: Vec<yohu_protocol::MirrorInputEvent>,
    ) {
        let chan = {
            let inner = lock_present(&self.inner);
            if !inner.active {
                return;
            }
            if inner.stage_serial.as_deref() != Some(serial) {
                return;
            }
            inner.input_chan.clone()
        };
        // 走有界专道：满时的丢弃判据在 `InputChan::send`（只丢纯移动批次）。
        if let Some(chan) = chan {
            chan.send(backend::InputBatch {
                serial: serial.to_string(),
                generation,
                events,
            });
        }
    }

    /// 设置热更新：右键 / 中键策略位。立即下发到呈现线程，并记住供新表面补推。
    pub fn set_input_mapping(&self, bits: u8) {
        let tx = {
            let mut inner = lock_present(&self.inner);
            note_mapping(&mut inner, bits)
        };
        if let Some(tx) = tx {
            let _ = tx.send(Cmd::SetInputMapping(bits));
        }
    }

    /// 启动时把当前设置推一次（呈现线程可能在设置之前就绪）。
    pub(crate) fn prime_input_mapping(&self, settings: &yohu_protocol::AppSettings) {
        self.set_input_mapping(input_bits(settings));
    }

    /// session 内容宽高写入 Stage。Loading 即可把占用卡片收到设备比例。
    pub fn adopt_content(&self, serial: &str, width: u32, height: u32) {
        if !content_size_usable(width, height) {
            return;
        }
        let tx = {
            let mut inner = lock_present(&self.inner);
            let live = inner.live_bind.as_ref().is_some_and(|(s, ..)| s == serial);
            let stage = inner.stage_serial.as_deref() == Some(serial);
            if inner.live_bind.is_some() && !live && !stage {
                return;
            }
            inner.last_content = Some((serial.to_string(), width, height));
            inner.surface.clone()
        };
        if let Some(tx) = tx {
            let _ = tx.send(Cmd::AdoptContent { width, height });
        }
    }

    pub fn screenshot(&self, serial: &str, path: &str) -> Result<(), PresentError> {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        {
            let inner = lock_present(&self.inner);
            assert_screenshot_serial(inner.stage_serial.as_deref(), serial)?;
            let tx = inner.surface.as_ref().ok_or(PresentError::Empty)?;
            tx.send(Cmd::Screenshot {
                path: path.to_string(),
                reply: reply_tx,
            })
            .map_err(|_| PresentError::Exited)?;
        }
        reply_rx
            .recv_timeout(crate::limits::SCREENSHOT_TIMEOUT)
            .map_err(|_| PresentError::Timeout)?
    }

    /// 拆表面。只用于离开投屏页或进程退出，禁止跟 `mirror.stop` 绑在一起。
    /// 解码座与上次 avail 留下。
    pub fn shutdown(&self) {
        let (tx, chan) = {
            let mut inner = lock_present(&self.inner);
            inner.stage_serial = None;
            (inner.surface.take(), inner.input_chan.take())
        };
        // 输入道先断：呈现线程看到 `InputPoll::Stop` 即退出，随后 `Shutdown` 收尾。
        drop(chan);
        if let Some(tx) = tx {
            let _ = tx.send(Cmd::Shutdown);
        }
        *self.present_bind.lock().expect("present bind poisoned") = PresentBind::Idle;
    }

    fn ensure_surface(&self, serial: &str) -> SurfaceEnsure {
        {
            let inner = lock_present(&self.inner);
            if inner.surface.is_some() {
                return SurfaceEnsure::Ready;
            }
            if inner.owner == 0 {
                tracing::error!("投屏表面尚未绑定主窗口");
                return SurfaceEnsure::Failed;
            }
        }
        let owner = lock_present(&self.inner).owner;
        #[cfg(windows)]
        let Some(d3d) = self.ensure_d3d() else {
            return SurfaceEnsure::Failed;
        };
        let (tx, chan) = spawn_backend_surface(SurfaceLaunch {
            serial: serial.to_string(),
            owner,
            mirror: Arc::clone(&self.mirror),
            event_tx: self.event_tx.clone(),
            bind: Arc::clone(&self.present_bind),
            #[cfg(windows)]
            geom: Arc::clone(&self.geom),
            #[cfg(windows)]
            d3d,
            #[cfg(windows)]
            pictures: Arc::clone(&self.pictures),
            #[cfg(target_os = "linux")]
            openh264_on: Arc::clone(&self.openh264_on),
            #[cfg(target_os = "linux")]
            openh264_dir: lock_present(&self.openh264_dir).clone(),
        });
        {
            let mut inner = lock_present(&self.inner);
            inner.surface = Some(tx);
            inner.input_chan = Some(chan);
        }
        // 新表面不知道设置：创建后立刻推一次（`settings_apply` 之后的变更走
        // `set_input_mapping`）。呈现线程只读这份位快照。
        //
        // 这里直接调 `note_mapping(&mut inner, bits)` 而不是 `set_input_mapping`：
        // 后者自己会 `lock_present(&self.inner)`，而 `Inner` 是 `std::sync::Mutex`，
        // 同线程二次加锁是**永久死锁**（不是 panic）。旧写法
        // `if let Some(bits) = lock_present(&self.inner).input_bits { self.set_input_mapping(bits) }`
        // 让 `if let` 的临时 guard 活到分支结束，主线程就卡死在这里：
        // 窗口 Not Responding、解码座永不启动、`FramePipe` 无消费者、帧队列恒满。
        let primed = lock_present(&self.inner).input_bits;
        if let Some(bits) = primed {
            let tx = {
                let mut inner = lock_present(&self.inner);
                note_mapping(&mut inner, bits)
            };
            if let Some(tx) = tx {
                let _ = tx.send(Cmd::SetInputMapping(bits));
            }
        }
        SurfaceEnsure::Created
    }

    fn flush_live_bind(&self) {
        let bind = {
            let inner = lock_present(&self.inner);
            match (
                inner.surface.clone(),
                inner.live_bind.clone(),
                inner.last_content.clone(),
            ) {
                (Some(tx), Some((serial, generation, pipe)), last) => {
                    Some((tx, serial, generation, pipe, last))
                }
                _ => None,
            }
        };
        if let Some((tx, serial, generation, pipe, last)) = bind {
            tracing::info!(serial = %serial, generation, "投屏表面重建，舞台绑定解码座");
            send_bind(&tx, &serial, generation, pipe);
            send_last_content(&tx, &last, &serial);
        }
    }

    #[cfg(windows)]
    fn ensure_d3d(&self) -> Option<Arc<D3dDevice>> {
        let mut slot = self.d3d.lock().expect("present d3d lock poisoned");
        if let Some(d3d) = slot.as_ref() {
            return Some(Arc::clone(d3d));
        }
        let created = spawn_d3d()?;
        *slot = Some(Arc::clone(&created));
        Some(created)
    }
}

fn assert_screenshot_serial(current: Option<&str>, requested: &str) -> Result<(), PresentError> {
    match current {
        Some(serial) if serial == requested => Ok(()),
        Some(_) => Err(PresentError::SerialMismatch),
        None => Err(PresentError::Empty),
    }
}

/// 无像素 → Empty；写盘失败 → Internal。Host 截图与单测共用，禁止再包一层 Internal。
pub(crate) fn screenshot_from_pixels(
    path: &str,
    pixels: Option<(u32, u32, Vec<u8>)>,
) -> Result<(), PresentError> {
    let (w, h, bgra) = pixels.ok_or(PresentError::Empty)?;
    png::write_bgra_png(path, w, h, &bgra).map_err(|_| PresentError::ScreenshotWrite)
}

/// 没有采样是空画面。采样失败是读失败。有像素才写盘。
type ScreenshotSample = Option<Result<(u32, u32, Vec<u8>), ()>>;

pub(crate) fn screenshot_sampled(path: &str, sample: ScreenshotSample) -> Result<(), PresentError> {
    match sample {
        None => screenshot_from_pixels(path, None),
        Some(Ok(pixels)) => screenshot_from_pixels(path, Some(pixels)),
        Some(Err(())) => Err(PresentError::ScreenshotRead),
    }
}

/// `with_host` 空：线程已拆 → Exited，不是 Empty。
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn screenshot_host_reply<T>(
    host: Option<Result<T, PresentError>>,
) -> Result<T, PresentError> {
    host.unwrap_or(Err(PresentError::Exited))
}

enum SurfaceEnsure {
    Ready,
    Created,
    Failed,
}

fn layout_replayable(layout: &MirrorLayout) -> bool {
    layout.visible && layout_is_presentable(layout.width, layout.height)
}

/// 回放只留格子。铬深浅跟这次激活时的已解析主题，不跟离开页面前冻在缓存里的 `dark`。
fn avail_for_replay(mut layout: MirrorLayout, dark: bool) -> MirrorLayout {
    layout.dark = dark;
    layout
}

fn send_bind(tx: &Sender<Cmd>, serial: &str, generation: u64, pipe: Arc<FramePipe>) {
    let _ = tx.send(Cmd::BindPipe {
        serial: serial.to_string(),
        generation,
        pipe,
    });
}

fn send_last_content(tx: &Sender<Cmd>, last: &Option<(String, u32, u32)>, serial: &str) {
    let Some((s, width, height)) = last else {
        return;
    };
    if s == serial && content_size_usable(*width, *height) {
        let _ = tx.send(Cmd::AdoptContent {
            width: *width,
            height: *height,
        });
    }
}

#[cfg(windows)]
fn spawn_d3d() -> Option<Arc<D3dDevice>> {
    match D3dDevice::create() {
        Ok(d3d) => Some(d3d),
        Err(e) => {
            tracing::error!(error = %e, "投屏 D3D11 设备建立失败");
            None
        }
    }
}

/// `unbind(serial)`：同 serial 丢掉 live_bind；异 serial 保留。只看 serial。
fn apply_pending_unbind<P, G>(pending: &mut Option<(String, P, G)>, serial: &str) {
    if pending.as_ref().is_some_and(|(s, ..)| s == serial) {
        pending.take();
    }
}

/// 一次表面启动要带的东西。平台字段用 cfg，避免 Windows 上参数超过 Clippy 的 7 个。
struct SurfaceLaunch {
    serial: String,
    owner: isize,
    mirror: Arc<MirrorService>,
    event_tx: tokio_mpsc::Sender<AppEvent>,
    bind: Arc<Mutex<PresentBind>>,
    #[cfg(windows)]
    geom: Arc<GeomHost>,
    #[cfg(windows)]
    d3d: Arc<D3dDevice>,
    #[cfg(windows)]
    pictures: Arc<PictureBank>,
    #[cfg(target_os = "linux")]
    openh264_on: Arc<AtomicBool>,
    #[cfg(target_os = "linux")]
    openh264_dir: std::path::PathBuf,
}

fn spawn_backend_surface(launch: SurfaceLaunch) -> (Sender<Cmd>, backend::InputChan) {
    #[cfg(windows)]
    {
        let _ = launch.bind;
        windows::spawn_surface(
            launch.serial,
            launch.owner,
            launch.mirror,
            launch.event_tx,
            launch.geom,
            launch.d3d,
            launch.pictures,
        )
    }
    #[cfg(target_os = "macos")]
    {
        let _ = launch.bind;
        macos::spawn_surface(launch.serial, launch.owner, launch.mirror, launch.event_tx)
    }
    #[cfg(target_os = "linux")]
    {
        linux::spawn_surface(
            launch.serial,
            launch.owner,
            launch.mirror,
            launch.event_tx,
            launch.bind,
            launch.openh264_on,
            launch.openh264_dir,
        )
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = (launch.owner, launch.mirror, launch.event_tx);
        backend::spawn_unimplemented("none", &launch.serial, launch.bind, None)
    }
}

/// 设置里的右键 / 中键策略 → 呈现线程的位模式（`InputMapping::to_bits` 的唯一来源）。
///
/// 这是 `yohu_protocol` 的设置枚举与呈现层私有 `InputMapping` 之间**唯一**的转换点：
/// 别处不得再手算这 2+2 位。
pub(crate) fn input_bits(settings: &yohu_protocol::AppSettings) -> u8 {
    use input::mapping::{InputMapping, MiddleClick, RightClick};
    use yohu_protocol::{MirrorMiddleClick, MirrorRightClick};
    let right = match settings.mirror_right_click {
        MirrorRightClick::Back => RightClick::Back,
        MirrorRightClick::Forward => RightClick::Forward,
        MirrorRightClick::None => RightClick::None,
    };
    let middle = match settings.mirror_middle_click {
        MirrorMiddleClick::Home => MiddleClick::Home,
        MirrorMiddleClick::Forward => MiddleClick::Forward,
        MirrorMiddleClick::None => MiddleClick::None,
    };
    InputMapping { right, middle }.to_bits()
}

/// 在已持锁的 `Inner` 上记下策略位并取出表面发送端。
///
/// **存在的理由只有一个：避免 `set_input_mapping` 与调用方各自加锁。**
/// `Inner` 是 `std::sync::Mutex`，同线程二次 `lock()` 是永久死锁而不是 panic。
/// 因此「记位 + 取 tx」必须是持锁状态下的一步，由调用方在锁内调用，
/// 发送（`tx.send`）在锁外做。
fn note_mapping(inner: &mut Inner, bits: u8) -> Option<Sender<Cmd>> {
    inner.input_bits = Some(bits);
    inner.surface.clone()
}

/// 设置热更新的入口（`settings_apply` 调）：算位并下发。
pub(crate) fn apply_settings_mapping(present: &PresentHost, settings: &yohu_protocol::AppSettings) {
    present.set_input_mapping(input_bits(settings));
}

#[cfg(test)]
mod tests {
    use super::{
        apply_pending_unbind, assert_screenshot_serial, avail_for_replay, layout_replayable, probe,
        screenshot_from_pixels, screenshot_host_reply, screenshot_sampled, PresentError,
        PresentHost,
    };
    use yohu_protocol::MirrorLayout;

    #[test]
    fn screenshot_rejects_mismatched_serial() {
        assert!(assert_screenshot_serial(Some("A"), "A").is_ok());
        let mismatch = assert_screenshot_serial(Some("A"), "B").unwrap_err();
        assert_eq!(mismatch, PresentError::SerialMismatch);
        assert_eq!(mismatch.to_string(), "截图设备与当前舞台不一致");
        let empty = assert_screenshot_serial(None, "A").unwrap_err();
        assert_eq!(empty, PresentError::Empty);
        assert_eq!(empty.to_string(), "当前没有投屏画面");
    }

    #[test]
    fn screenshot_without_frame_is_empty_not_internal() {
        let err = screenshot_from_pixels("/unused.png", None).unwrap_err();
        assert_eq!(err, PresentError::Empty);
        assert_eq!(err.to_string(), "当前没有投屏画面");
        assert!(!matches!(err, PresentError::ScreenshotWrite));
        let sampled = screenshot_sampled("/unused.png", None).unwrap_err();
        assert_eq!(sampled, PresentError::Empty);
        let read = screenshot_sampled("/unused.png", Some(Err(()))).unwrap_err();
        assert_eq!(read, PresentError::ScreenshotRead);
    }

    #[test]
    fn screenshot_write_fail_is_write_not_empty() {
        let dir = std::env::temp_dir();
        let path = dir.to_str().expect("temp utf8");
        let err = screenshot_from_pixels(path, Some((1, 1, vec![0, 0, 0, 255]))).unwrap_err();
        assert_eq!(err, PresentError::ScreenshotWrite);
        assert_eq!(err.to_string(), "截图写入失败");
    }

    #[test]
    fn screenshot_host_gone_is_exited_not_empty() {
        let err = screenshot_host_reply(None::<Result<(), PresentError>>).unwrap_err();
        assert_eq!(err, PresentError::Exited);
        assert_ne!(err, PresentError::Empty);
        let empty = screenshot_host_reply(Some(Err::<(), _>(PresentError::Empty))).unwrap_err();
        assert_eq!(empty, PresentError::Empty);
    }

    #[test]
    fn unbind_clears_same_serial_pending() {
        let mut pending = Some(("A".to_string(), 1u64, ()));
        apply_pending_unbind(&mut pending, "A");
        assert!(pending.is_none());
    }

    #[test]
    fn unbind_keeps_other_serial_pending() {
        let mut pending = Some(("A".to_string(), 1u64, ()));
        apply_pending_unbind(&mut pending, "B");
        assert_eq!(pending.as_ref().map(|(s, ..)| s.as_str()), Some("A"));
    }

    #[test]
    fn unbind_does_not_clear_other_and_surface_drop_keeps_bind() {
        let mut live = Some(("A".to_string(), 1u64, ()));
        apply_pending_unbind(&mut live, "B");
        assert_eq!(live.as_ref().map(|(s, ..)| s.as_str()), Some("A"));
    }

    #[test]
    fn hidden_layout_is_not_replayable() {
        let mut layout = MirrorLayout {
            serial: "S1".into(),
            x: 10,
            y: 20,
            width: 800,
            height: 600,
            visible: true,
            dpr: 1.5,
            fullscreen: false,
            paused: false,
            control: true,
            has_device: true,
            failed: false,
            error: String::new(),
            dark: false,
        };
        assert!(layout_replayable(&layout));
        layout.visible = false;
        assert!(!layout_replayable(&layout));
        layout.visible = true;
        layout.width = 1;
        layout.height = 1;
        assert!(!layout_replayable(&layout));
    }

    #[test]
    fn probe_id_is_stable() {
        let caps = probe();
        #[cfg(windows)]
        assert_eq!(caps.id, "media-foundation");
        #[cfg(target_os = "macos")]
        assert_eq!(caps.id, "videotoolbox");
        #[cfg(target_os = "linux")]
        assert_eq!(caps.id, "vaapi");
        assert!(!caps.id.is_empty());
    }

    #[test]
    fn repeated_inactive_does_not_shutdown_and_hwnd_drop_keeps_paint() {
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let mirror = yohu_mirror::MirrorService::new(
            std::sync::Arc::new(yohu_adb::AdbClient::new(
                yohu_adb::ToolResolver::new(None, std::env::temp_dir(), std::env::temp_dir()),
                1,
            )),
            tx.clone(),
            std::env::temp_dir(),
            tokio_util::sync::CancellationToken::new(),
            yohu_mirror::device_text_channel().0,
        );
        let host = PresentHost::assemble(tx, mirror);
        host.set_active(false, false);
        assert_eq!(host.close_count(), 0);
        host.note_painted("S1", 4, 12);
        host.set_active(true, false);
        host.set_active(true, true);
        assert_eq!(host.close_count(), 0);
        host.set_active(false, false);
        host.set_active(false, false);
        assert_eq!(host.close_count(), 1);
        assert_eq!(host.paint_for("S1", 4), (true, 12));
        host.unbind("S1");
        assert_eq!(host.paint_for("S1", 4), (false, 0));
    }

    fn presentable_avail(dark: bool) -> MirrorLayout {
        MirrorLayout {
            serial: "S1".into(),
            x: 10,
            y: 20,
            width: 800,
            height: 600,
            visible: true,
            dpr: 1.5,
            fullscreen: false,
            paused: false,
            control: true,
            has_device: true,
            failed: false,
            error: String::new(),
            dark,
        }
    }

    #[test]
    fn replay_keeps_avail_and_replaces_cached_theme() {
        let layout = avail_for_replay(presentable_avail(false), true);
        assert!(layout.dark);
        assert_eq!((layout.width, layout.height), (800, 600));
        assert_eq!(layout.serial, "S1");
    }

    #[test]
    fn reactivate_replays_cached_avail_with_current_theme() {
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let mirror = yohu_mirror::MirrorService::new(
            std::sync::Arc::new(yohu_adb::AdbClient::new(
                yohu_adb::ToolResolver::new(None, std::env::temp_dir(), std::env::temp_dir()),
                1,
            )),
            tx.clone(),
            std::env::temp_dir(),
            tokio_util::sync::CancellationToken::new(),
            yohu_mirror::device_text_channel().0,
        );
        let host = PresentHost::assemble(tx, mirror);
        host.set_active(true, false);
        host.layout(presentable_avail(false));
        assert_eq!(host.cached_avail(), Some((false, 800, 600)));
        host.set_active(false, false);
        host.set_active(true, true);
        assert_eq!(host.cached_avail(), Some((true, 800, 600)));
        host.layout(presentable_avail(false));
        assert_eq!(host.cached_avail(), Some((false, 800, 600)));
    }
}
