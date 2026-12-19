//! 投屏呈现后端契约（ADR-v6-028）。
//!
//! 编译期选一个 OS 后端。禁止 FFmpeg / libavcodec / ffmpeg.exe。
//! GPU 纹理类型是关联类型，不进本模块。

use std::sync::mpsc::{RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};

use yohu_mirror::FramePipe;
use yohu_protocol::{AppEvent, MirrorLayout, PresentBindState, PresentHoleAction};

use super::stage_copy::present_unavailable_copy;
use super::PresentError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub id: &'static str,
    pub hevc: bool,
}

pub enum Cmd {
    Layout(MirrorLayout),
    BindPipe {
        serial: String,
        generation: u64,
        /// macOS 表面仍用此管道建 DecodeBind；Windows 解码座已持有同一 `Arc`。
        #[allow(dead_code)]
        pipe: std::sync::Arc<FramePipe>,
    },
    UnbindPipe {
        serial: String,
    },
    /// session 内容宽高。占用 / 描边 / dest 只认这个，不认硬解纹理。
    AdoptContent {
        width: u32,
        height: u32,
    },
    Screenshot {
        path: String,
        reply: Sender<Result<(), PresentError>>,
    },
    /// `mirror.input` 的一批语义事件。呈现线程按序翻译并注入。
    Input {
        /// 目标序列号；呈现线程与 `Stage.serial` 核对。
        serial: String,
        /// 世代；呈现线程与 `Stage.generation` 核对（唯一对账处）。
        generation: u64,
        events: Vec<yohu_protocol::MirrorInputEvent>,
    },
    /// 设置热更新：输入映射快照（右键 / 中键策略）。
    SetInputMapping(u8),
    Shutdown,
}

/// 输入通道容量（ADR-v6-052 §10）。呈现线程每拍必消费，满时的判据见 [`InputChan::send`]。
pub const CMD_INPUT_CAP: usize = 8;

/// `Cmd::Input` 的独立有界通道。
///
/// **为什么与 `Cmd` 分开：** `Cmd` 是无界的（布局 / 绑定 / 截图不能丢），
/// 输入是高频「尽力而为」的流，必须有自己的背压闸门，否则拖动时无界堆积。
///
/// **丢的判据只有一条**（§10）：该批是否**只含**可丢弃事件（`Move` / `Wheel`）。
/// 含任何离散事件（`Down`/`Up`/`Key`/`Text`/`DeviceKey`/`DeviceCommand`/`Cancel`）
/// 的批次**不得整批丢弃**——丢了 `Up` 设备就停在按下。
#[derive(Clone)]
pub struct InputChan {
    tx: std::sync::mpsc::SyncSender<InputBatch>,
    /// 通道满且批次不可丢时的降级：转投无界 `Cmd` 通道（顺序由呈现线程的双通道合流保持）。
    fallback: Sender<Cmd>,
}

/// 一条待注入的批次。
pub struct InputBatch {
    pub serial: String,
    pub generation: u64,
    pub events: Vec<yohu_protocol::MirrorInputEvent>,
}

/// 该批是否只含可丢弃事件。
pub fn droppable(events: &[yohu_protocol::MirrorInputEvent]) -> bool {
    use yohu_protocol::MirrorInputEvent;
    !events.is_empty()
        && events.iter().all(|event| {
            matches!(
                event,
                MirrorInputEvent::Wheel { .. }
                    | MirrorInputEvent::Pointer {
                        phase: yohu_protocol::MirrorPointerPhase::Move,
                        ..
                    }
            )
        })
}

impl InputChan {
    /// 有界输入通道 + 无界降级通道。
    pub fn new(fallback: Sender<Cmd>) -> (Self, std::sync::mpsc::Receiver<InputBatch>) {
        let (tx, rx) = std::sync::mpsc::sync_channel(CMD_INPUT_CAP);
        (Self { tx, fallback }, rx)
    }

    /// 投递一批。返回 `false` 表示被丢弃（只可能发生在可丢弃批次上）。
    pub fn send(&self, batch: InputBatch) -> bool {
        match self.tx.try_send(batch) {
            Ok(()) => true,
            Err(std::sync::mpsc::TrySendError::Full(batch)) => {
                if droppable(&batch.events) {
                    // 只含 Move/Wheel：整批丢弃是安全的（下一拍还会来）。
                    tracing::debug!(
                        serial = %batch.serial,
                        len = batch.events.len(),
                        "输入通道已满，丢弃纯移动批次"
                    );
                    false
                } else {
                    // 含离散事件：不得丢。转投无界 Cmd 通道（呈现线程会按序消费）。
                    let _ = self.fallback.send(Cmd::Input {
                        serial: batch.serial,
                        generation: batch.generation,
                        events: batch.events,
                    });
                    true
                }
            }
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => false,
        }
    }
}

/// 表面轮询命令通道的结果。关闭和断开都是停，超时和空队列都是空闲。
pub enum SurfacePoll {
    Stop,
    Idle,
    Ready(Cmd),
}

/// 输入通道轮询结果。
pub enum InputPoll {
    /// 输入通道已断开（呈现线程该退）。
    Stop,
    Idle,
    Ready(InputBatch),
}

pub fn poll_input_ready(result: Result<InputBatch, TryRecvError>) -> InputPoll {
    match result {
        Ok(batch) => InputPoll::Ready(batch),
        Err(TryRecvError::Empty) => InputPoll::Idle,
        Err(TryRecvError::Disconnected) => InputPoll::Stop,
    }
}

pub fn poll_timeout(result: Result<Cmd, RecvTimeoutError>) -> SurfacePoll {
    match result {
        Ok(Cmd::Shutdown) | Err(RecvTimeoutError::Disconnected) => SurfacePoll::Stop,
        Err(RecvTimeoutError::Timeout) => SurfacePoll::Idle,
        Ok(cmd) => SurfacePoll::Ready(cmd),
    }
}

pub fn poll_ready(result: Result<Cmd, TryRecvError>) -> SurfacePoll {
    match result {
        Ok(Cmd::Shutdown) | Err(TryRecvError::Disconnected) => SurfacePoll::Stop,
        Err(TryRecvError::Empty) => SurfacePoll::Idle,
        Ok(cmd) => SurfacePoll::Ready(cmd),
    }
}

/// Annex-B 直播解码器。`Picture` / `Bind` 由后端自定，禁止在本 trait 上摊成 packed NV12。
///
/// Windows 热路径故意走 `MfDecoder` 固有方法，不为跨平台上 vtable。
#[allow(dead_code)]
pub trait AnnexBDecoder: Sized {
    type Picture;
    type Bind;

    fn open(hevc: bool, width: u32, height: u32, bind: Option<&Self::Bind>)
        -> Result<Self, String>;

    fn width(&self) -> u32;
    fn height(&self) -> u32;

    fn feed(&mut self, annexb: &[u8], keyframe: bool) -> Result<Option<Self::Picture>, String>;

    fn drain(&mut self) -> Result<Option<Self::Picture>, String>;
}

/// 壳内呈现绑定。与会话相位并列。Windows / macOS 的像素时钟仍是 `Stage.bound`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentBind {
    Idle,
    Failed(PresentError),
    Loading,
    /// 首帧之后的画面。Windows / macOS 的像素时钟仍是 `Stage.bound`，不构造这两档。
    #[cfg(target_os = "linux")]
    Video,
    #[cfg(target_os = "linux")]
    Paused,
}

impl PresentBind {
    pub fn wire(&self) -> PresentBindState {
        match self {
            Self::Idle => PresentBindState::Idle,
            Self::Failed(_) => PresentBindState::Failed,
            Self::Loading => PresentBindState::Loading,
            #[cfg(target_os = "linux")]
            Self::Video => PresentBindState::Video,
            #[cfg(target_os = "linux")]
            Self::Paused => PresentBindState::Paused,
        }
    }

    pub fn hole(&self) -> (String, String, PresentHoleAction) {
        match self {
            Self::Failed(err) => {
                let (title, body) = present_unavailable_copy(&err.to_string());
                let action = match err {
                    #[cfg(target_os = "linux")]
                    super::PresentError::OpenH264Missing => PresentHoleAction::DownloadOpenh264,
                    _ => PresentHoleAction::None,
                };
                (title.to_string(), body, action)
            }
            _ => (String::new(), String::new(), PresentHoleAction::None),
        }
    }
}

/// 无原生表面的 BindPipe 失败关闭。有原生表面的成功绑定进入 Loading，首帧再进 Video。
pub fn bind_after_pipe(native_surface: bool) -> PresentBind {
    if native_surface {
        PresentBind::Loading
    } else {
        PresentBind::Failed(PresentError::Unimplemented)
    }
}

#[cfg(target_os = "linux")]
pub fn bind_after_frame(paused: bool) -> PresentBind {
    if paused {
        PresentBind::Paused
    } else {
        PresentBind::Video
    }
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub(crate) fn unimplemented_screenshot_err() -> PresentError {
    PresentError::Unimplemented
}

pub(crate) fn publish_bind(
    slot: &Mutex<PresentBind>,
    next: PresentBind,
    events: &Option<tokio::sync::mpsc::Sender<AppEvent>>,
    serial: &str,
) {
    let (bind, hole_title, hole_body, present_action) = {
        let mut guard = slot.lock().expect("present bind poisoned");
        *guard = next;
        let bind = guard.wire();
        let (hole_title, hole_body, present_action) = guard.hole();
        (bind, hole_title, hole_body, present_action)
    };
    if let Some(tx) = events {
        let _ = tx.blocking_send(AppEvent::MirrorPresent {
            serial: serial.to_string(),
            bind,
            hole_title,
            hole_body,
            present_action,
        });
    }
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn spawn_unimplemented(
    id: &'static str,
    serial: &str,
    bind: Arc<Mutex<PresentBind>>,
    events: Option<tokio::sync::mpsc::Sender<AppEvent>>,
) -> (Sender<Cmd>, InputChan) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (input, input_rx) = InputChan::new(tx.clone());
    let label = format!("mirror-present-{id}-{serial}");
    let serial = serial.to_string();
    let _ = std::thread::Builder::new().name(label).spawn(move || {
        loop {
            match rx.recv() {
                Ok(Cmd::BindPipe { .. }) => {
                    publish_bind(&bind, bind_after_pipe(false), &events, &serial);
                }
                Ok(Cmd::UnbindPipe { .. }) => {
                    publish_bind(&bind, PresentBind::Idle, &events, &serial);
                }
                Ok(Cmd::Screenshot { reply, .. }) => {
                    let _ = reply.send(Err(unimplemented_screenshot_err()));
                }
                Ok(Cmd::Shutdown) | Err(_) => break,
                Ok(_) => {}
            }
        }
        // 输入道必须排空到断开，否则 `InputChan` 的发送端不报 Disconnected。
        while input_rx.try_recv().is_ok() {}
    });
    (tx, input)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::{unimplemented_screenshot_err, Cmd};
    use crate::mirror_present::PresentError;

    #[test]
    fn unimplemented_screenshot_is_its_own_category() {
        let err = unimplemented_screenshot_err();
        assert_eq!(err, PresentError::Unimplemented);
        assert_eq!(err.to_string(), "当前平台没有投屏硬解");

        let bind = Arc::new(Mutex::new(super::PresentBind::Idle));
        let (event_tx, mut event_rx) = tokio::sync::mpsc::channel(4);
        let tx = super::spawn_unimplemented("none", "S1", Arc::clone(&bind), Some(event_tx)).0;
        tx.send(Cmd::Input {
            serial: "S1".into(),
            generation: 0,
            events: vec![yohu_protocol::MirrorInputEvent::Pointer {
                phase: yohu_protocol::MirrorPointerPhase::Cancel,
                button: yohu_protocol::MirrorPointerButton::Primary,
                x: 0,
                y: 0,
                shift: false,
            }],
        })
        .expect("input");
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(
            *bind.lock().expect("present bind poisoned"),
            super::PresentBind::Idle
        );
        tx.send(Cmd::BindPipe {
            serial: "S1".into(),
            generation: 2,
            pipe: yohu_mirror::FramePipe::new(),
        })
        .expect("bind");
        let present = event_rx.blocking_recv().expect("present event");
        match present {
            yohu_protocol::AppEvent::MirrorPresent {
                serial,
                bind: wire,
                hole_title,
                hole_body,
                ..
            } => {
                assert_eq!(serial, "S1");
                assert_eq!(wire, yohu_protocol::PresentBindState::Failed);
                assert_eq!(hole_title, "没有画面");
                assert_eq!(hole_body, "当前平台没有投屏硬解");
                assert_ne!(hole_title, "未开始");
            }
            other => panic!("expected present bind, got {other:?}"),
        }
        assert_eq!(
            *bind.lock().expect("present bind poisoned"),
            super::PresentBind::Failed(PresentError::Unimplemented)
        );
        tx.send(Cmd::UnbindPipe {
            serial: "S1".into(),
        })
        .expect("unbind");
        let cleared = event_rx.blocking_recv().expect("clear");
        match cleared {
            yohu_protocol::AppEvent::MirrorPresent {
                bind: wire,
                hole_title,
                ..
            } => {
                assert_eq!(wire, yohu_protocol::PresentBindState::Idle);
                assert!(hole_title.is_empty());
            }
            other => panic!("expected idle bind, got {other:?}"),
        }
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        tx.send(Cmd::Screenshot {
            path: String::new(),
            reply: reply_tx,
        })
        .expect("unimplemented thread");
        let reply = reply_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("screenshot reply");
        let err = reply.expect_err("unimplemented must fail");
        assert_eq!(err, PresentError::Unimplemented);
        assert_eq!(super::bind_after_pipe(true), super::PresentBind::Loading);
        #[cfg(target_os = "linux")]
        {
            assert_eq!(super::bind_after_frame(false), super::PresentBind::Video);
            assert_eq!(super::bind_after_frame(true), super::PresentBind::Paused);
        }
        let _ = tx.send(Cmd::Shutdown);
    }

    #[test]
    fn command_poll_stops_on_shutdown_and_idle_is_not_a_command() {
        use super::{poll_ready, poll_timeout, SurfacePoll};
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(matches!(poll_ready(rx.try_recv()), SurfacePoll::Idle));
        tx.send(Cmd::Input {
            serial: "S1".into(),
            generation: 0,
            events: Vec::new(),
        })
        .expect("send");
        assert!(matches!(poll_ready(rx.try_recv()), SurfacePoll::Ready(_)));
        tx.send(Cmd::Shutdown).expect("shutdown");
        assert!(matches!(poll_ready(rx.try_recv()), SurfacePoll::Stop));
        drop(tx);
        assert!(matches!(poll_ready(rx.try_recv()), SurfacePoll::Stop));

        let (tx, rx) = std::sync::mpsc::channel();
        assert!(matches!(
            poll_timeout(rx.recv_timeout(std::time::Duration::from_millis(5))),
            SurfacePoll::Idle
        ));
        drop(tx);
        assert!(matches!(
            poll_timeout(rx.recv_timeout(std::time::Duration::from_millis(5))),
            SurfacePoll::Stop
        ));
        let windows = include_str!("windows/surface.rs");
        let macos = include_str!("macos/surface.rs");
        assert!(!windows.contains("RecvTimeoutError::"));
        assert!(!macos.contains("RecvTimeoutError::"));
        assert!(!windows.contains("TryRecvError::"));
        assert!(!macos.contains("TryRecvError::"));
    }

    #[test]
    fn empty_extent_only_in_content_size_usable() {
        let needles = ["width == 0 || height == 0", "cw == 0 || ch == 0"];
        let files = [
            include_str!("../../../../core/yohu-mirror/src/demux.rs"),
            include_str!("mod.rs"),
            include_str!("macos/vt.rs"),
            include_str!("windows/mf.rs"),
            include_str!("windows/gpu.rs"),
        ];
        let own = include_str!("backend.rs");
        for src in files {
            let scanned = src.replace(own, "");
            for needle in needles {
                assert!(!scanned.contains(needle), "{needle}");
            }
        }
    }

    #[test]
    fn present_lock_sentence_once() {
        let owner = "mutex.lock().expect(\"present lock poisoned\")";
        let needle = "present lock poisoned";
        let host = include_str!("mod.rs");
        let surface = include_str!("macos/surface.rs");
        let scanned = format!("{host}{surface}").replacen(owner, "", 1);
        assert!(!scanned.contains(needle), "{needle}");
        assert!(host.contains("present d3d lock poisoned"));
    }

    #[test]
    fn present_thread_spawn_once() {
        let format_needle = "format!(\"mirror-present-{serial}\")";
        let spawn_needle = "spawn present thread";
        let host = include_str!("mod.rs");
        let windows = include_str!("windows/surface.rs");
        let macos = include_str!("macos/surface.rs");
        let host_production = host
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(host);
        assert_eq!(host_production.matches(format_needle).count(), 1);
        assert_eq!(host_production.matches(spawn_needle).count(), 1);
        for src in [windows, macos] {
            let production = src
                .split_once("mod tests")
                .map(|(head, _)| head)
                .unwrap_or(src);
            assert_eq!(production.matches(format_needle).count(), 0);
            assert_eq!(production.matches(spawn_needle).count(), 0);
        }
    }

    // ── 输入专道背压（ADR-v6-052 §10 / §15） ──────────────────────────────

    fn move_event(x: i32) -> yohu_protocol::MirrorInputEvent {
        yohu_protocol::MirrorInputEvent::Pointer {
            phase: yohu_protocol::MirrorPointerPhase::Move,
            button: yohu_protocol::MirrorPointerButton::Primary,
            x,
            y: x,
            shift: false,
        }
    }

    fn up_event() -> yohu_protocol::MirrorInputEvent {
        yohu_protocol::MirrorInputEvent::Pointer {
            phase: yohu_protocol::MirrorPointerPhase::Up,
            button: yohu_protocol::MirrorPointerButton::Primary,
            x: 1,
            y: 1,
            shift: false,
        }
    }

    fn batch(events: Vec<yohu_protocol::MirrorInputEvent>) -> super::InputBatch {
        super::InputBatch {
            serial: "S1".into(),
            generation: 1,
            events,
        }
    }

    #[test]
    fn droppable_only_for_move_and_wheel() {
        assert!(super::droppable(&[move_event(1), move_event(2)]));
        assert!(super::droppable(&[
            yohu_protocol::MirrorInputEvent::Wheel {
                x: 0,
                y: 0,
                h: 0.0,
                v: 1.0,
            }
        ]));
        // 含任何离散事件都不可丢。
        assert!(!super::droppable(&[move_event(1), up_event()]));
        assert!(!super::droppable(&[up_event()]));
        assert!(!super::droppable(&[
            yohu_protocol::MirrorInputEvent::DeviceKey {
                key: yohu_protocol::MirrorDeviceKey::Home,
            }
        ]));
        // 空批不算「可丢」（调用方已在命令层挡掉，这里保守返回 false）。
        assert!(!super::droppable(&[]));
    }

    #[test]
    fn full_input_chan_drops_only_pure_move_batches() {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let (chan, input_rx) = super::InputChan::new(cmd_tx);
        // 塞满有界通道。
        for i in 0..super::CMD_INPUT_CAP {
            assert!(chan.send(batch(vec![move_event(i as i32)])));
        }
        // 满 + 纯移动：丢弃，返回 false，不落降级通道。
        assert!(!chan.send(batch(vec![move_event(99)])));
        assert!(cmd_rx.try_recv().is_err(), "纯移动不得落降级通道");
        // 满 + 含 Up：不得丢，转投无界 Cmd 通道。
        assert!(chan.send(batch(vec![move_event(100), up_event()])));
        match cmd_rx.try_recv().expect("降级通道应收到") {
            Cmd::Input {
                serial,
                generation,
                events,
            } => {
                assert_eq!(serial, "S1");
                assert_eq!(generation, 1);
                assert_eq!(events.len(), 2);
            }
            _ => panic!("降级通道必须收到 Cmd::Input"),
        }
        // 排空有界通道后恢复可用。
        for _ in 0..super::CMD_INPUT_CAP {
            assert!(input_rx.try_recv().is_ok());
        }
        assert!(chan.send(batch(vec![move_event(7)])));
    }

    #[test]
    fn input_chan_disconnect_is_reported_as_stop() {
        let (cmd_tx, _cmd_rx) = std::sync::mpsc::channel();
        let (chan, input_rx) = super::InputChan::new(cmd_tx);
        drop(chan);
        assert!(matches!(
            super::poll_input_ready(input_rx.try_recv()),
            super::InputPoll::Stop
        ));
    }

    /// `Inner` 是 `std::sync::Mutex`：同线程二次 `lock()` 是**永久死锁**，不是 panic。
    ///
    /// 回归 `ensure_surface` 曾经写过的
    /// `if let Some(bits) = lock_present(&self.inner).input_bits { self.set_input_mapping(bits) }`：
    /// `if let` 的临时 guard 活到分支结束，而 `set_input_mapping` 内部又 `lock_present`，
    /// 于是主线程卡死 → 窗口 Not Responding → `attach` 拿不到锁 → 解码座永不启动
    /// → `FramePipe` 无消费者 → 帧队列恒满、每 4.5s 丢 50 帧。
    ///
    /// 断言的是**形状**而不是行为：`Inner` 的取值与写入必须分成两次独立的锁作用域，
    /// 且取 `input_bits` 的那次不得把 guard 带进分支体。
    #[test]
    fn surface_prime_never_holds_inner_lock_across_set_input_mapping() {
        let host = include_str!("mod.rs");
        // 只看生产代码：注释里为说明死锁而引用的旧写法不算命中。
        let production = host
            .split_once("mod tests")
            .map(|(head, _)| head)
            .unwrap_or(host);
        // 旧死锁写法必须彻底消失（注释里为说明死锁而引用的那行不算）。
        let code: Vec<&str> = production
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        assert!(
            !code
                .iter()
                .any(|line| line.contains("if let Some(bits) = lock_present(&self.inner)")),
            "ensure_surface 不得用 if let 把 Inner guard 带进分支体"
        );
        // 取值与写入必须是分开的两条语句。
        assert!(production.contains("let primed = lock_present(&self.inner).input_bits;"));
        assert!(production.contains("note_mapping(&mut inner, bits)"));
        // `note_mapping` 只碰传入的 guard，自己不加锁——这是它存在的唯一理由。
        let note = production
            .split_once("fn note_mapping(")
            .map(|(_, tail)| tail)
            .and_then(|tail| tail.split_once("\n}\n"))
            .map(|(body, _)| body)
            .expect("note_mapping body");
        assert!(!note.contains("lock_present"), "note_mapping 不得自己加锁");
    }
}
