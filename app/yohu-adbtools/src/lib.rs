//! yohu-adbtools — Tauri 桌面壳（组合根）。
//!
//! 架构边界（ADR-v6-005）：
//! - 本 crate 是**唯一**引用 Tauri 的地方；
//! - `commands/` 是薄命令层：参数反序列化 → core API → 结果序列化，**禁止业务逻辑**；
//! - 所有业务能力在 core crates（domain/adb/logsrv/files/update）。

mod browse_runs;
mod capture_runs;
mod clipboard;
mod commands;
mod device_catalog;
mod dnd;
mod events;
mod exit;
mod group_runs;
mod ipc_map;
mod ipc_update;
mod library_store;
mod limits;
mod log_reads;
mod mirror_clipboard;
mod mirror_plan;
mod mirror_present;
mod mirror_sessions;
mod paste_service;
#[cfg(windows)]
pub use mirror_present::MfDecoder;
#[cfg(windows)]
mod native_splash;
mod openh264_acquire;
mod panic_hook;
mod paste_runs;
mod paths;
mod preview_runs;
mod run_ledger;
mod settings_apply;
mod settings_store;
mod sidecar;
mod state;
mod system_service;
mod tasks;
mod terminal_eval;
mod theme_spec;
mod tokens;
mod transfer_runs;
mod update_runs;
mod vfiles;
mod window_boot;
mod yolog;

use tauri::{Manager, RunEvent};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use yohu_adb::{AdbClient, DeviceStatusHub, ToolResolver};
use yohu_domain::AppLog;
use yohu_files::{FileBrowser, FileMutator, PreviewService, TransferRunner};
use yohu_logsrv::CaptureService;
use yohu_mirror::MirrorService;
use yohu_protocol::AppEvent;

use crate::mirror_present::PresentHost;
use crate::paths::AppPaths;
use crate::settings_store::SettingsStore;
use crate::state::AppState;
use crate::tasks::TaskCenter;

/// Gtk 主窗指针。投屏占位只记下宿主，不在这里建表面。
#[cfg(target_os = "linux")]
fn gtk_owner_ptr(window: &impl GtkWindowPtr) -> isize {
    window.as_ptr() as isize
}

#[cfg(target_os = "linux")]
trait GtkWindowPtr {
    fn as_ptr(&self) -> *mut std::ffi::c_void;
}

#[cfg(target_os = "linux")]
impl<T: glib_object_ptr::ObjectType> GtkWindowPtr for T {
    fn as_ptr(&self) -> *mut std::ffi::c_void {
        glib_object_ptr::ObjectType::as_ptr(self) as *mut std::ffi::c_void
    }
}

#[cfg(target_os = "linux")]
mod glib_object_ptr {
    pub use gtk::glib::object::ObjectType;
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    crate::window_boot::mark_origin();
    // 原生小窗必须在 WebView2 / tracing 之前画出（AS / IntelliJ / keyhop）。
    #[cfg(windows)]
    {
        let pref = SettingsStore::load(AppPaths::probe_settings_file()?)?
            .snapshot()
            .theme;
        crate::native_splash::show(pref);
    }
    // WebView2 默认不挂无障碍树；UIA 联调与读屏都需要强制打开。
    // 必须在创建 WebView 之前设置（进程级环境变量）。
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--force-renderer-accessibility",
        );
    }
    #[cfg(windows)]
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
        let webview = AppPaths::default_webview_dir()?;
        let _ = std::fs::create_dir_all(&webview);
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview);
    }
    // 诊断日志：release（windows_subsystem）无控制台 → 落盘 logs/app.log（滚动 1MB×3）
    // 与设备日志严格分离（ADR-v6-010）；AppLog 内存环仍不落盘。
    let logs_dir = AppPaths::default_logs_dir()?;
    let file_appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .max_log_files(7)
        .filename_prefix("app")
        .filename_suffix("log")
        .build(&logs_dir)
        .expect("日志目录创建失败");
    let (nb_writer, _guard) = tracing_appender::non_blocking(file_appender);
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_target(true)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "yohu_adbtools_lib=info,yohu_adb=info,yohu_logsrv=info,yohu_files=info,yohu_mirror=info,yohu_update=info,yohu_runtime=info".into()
            }),
        )
        .with_writer(std::io::stdout.and(nb_writer))
        .init();
    #[cfg(windows)]
    if let Some(g) = crate::native_splash::last_geometry() {
        tracing::info!(
            ms = crate::window_boot::elapsed_ms(),
            x = g.x,
            y = g.y,
            w = g.width,
            h = g.height,
            dpi = g.dpi,
            dark = g.dark,
            work_left = g.work_left,
            work_top = g.work_top,
            work_right = g.work_right,
            work_bottom = g.work_bottom,
            "原生启动小窗已显示，开始装配壳"
        );
    }
    #[cfg(not(windows))]
    tracing::info!(ms = crate::window_boot::elapsed_ms(), "开始装配壳");

    let root_cancel = CancellationToken::new();

    let builder = tauri::Builder::default()
        .on_page_load(|webview, payload| {
            let event = payload.event();
            let started = matches!(event, tauri::webview::PageLoadEvent::Started);
            let finished = matches!(event, tauri::webview::PageLoadEvent::Finished);
            if started {
                tracing::info!(
                    ms = crate::window_boot::elapsed_ms(),
                    label = webview.label(),
                    url = %payload.url(),
                    "页面开始加载"
                );
            }
            if !finished {
                return;
            }
            tracing::info!(
                ms = crate::window_boot::elapsed_ms(),
                label = webview.label(),
                url = %payload.url(),
                "页面加载完成"
            );
            if let Some(win) = webview.app_handle().get_webview_window(webview.label()) {
                crate::window_boot::on_main_page_finished(
                    webview.label(),
                    payload.url().as_str(),
                    &win,
                );
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            // 1) 设置（先探针读取，确定 data_root 冻结快照；设置根不随数据目录迁移）
            let probe_file = AppPaths::probe_settings_file()?;
            let settings = SettingsStore::load(probe_file)?;
            let snapshot = settings.snapshot();
            // 先铺画布色。主窗保持隐藏，直到工作台 hydrate 完成再揭（关掉原生小窗）。
            if let Some(win) = app.get_webview_window("main") {
                crate::window_boot::prepare_main_window(&win, snapshot.theme);
            }
            let paths = AppPaths::resolve(&snapshot.data_root)?;
            if let Err(e) = paths.ensure_home() {
                tracing::warn!("创建产品家园失败: {e}");
            }
            crate::dnd::cleanup_stale(&paths.drag_out_dir());
            crate::clipboard::cleanup_stale(&paths.clipboard_dir());
            crate::preview_runs::cleanup_stale(&paths.preview_dir());

            // 2) 崩溃 hook（先于一切业务）
            panic_hook::install(paths.logs_dir.clone());
            tracing::info!(
                ms = crate::window_boot::elapsed_ms(),
                "数据根: {}",
                paths.data_root.display()
            );

            // 3) sidecar 资源目录：应用旁 tools/（开发与 NSIS 默认）/ resources / 仓库 tools/
            let resource_dir = sidecar::resolve_resource_dir(app);
            let server_jar = resource_dir.join(yohu_protocol::dir::SCRCPY_SERVER);

            // 4) core 服务装配
            let user_adb = crate::settings_apply::user_adb_path(&snapshot.adb_path);
            let tool = std::sync::Arc::new(ToolResolver::new(
                user_adb,
                resource_dir,
                paths.adb_tools_dir(),
            ));
            let client = std::sync::Arc::new(AdbClient::new((*tool).clone(), 8));

            let (event_tx, event_rx) = mpsc::channel::<AppEvent>(crate::limits::EVENT_CHANNEL_CAP);
            events::spawn_dispatcher(event_rx, handle.clone());
            // 任务中心唯一推送者：串行 drainer（禁止并发 spawn 发快照）。
            let tasks = std::sync::Arc::new(TaskCenter::new(event_tx.clone()));
            tasks.spawn_drainer();

            let capture = CaptureService::new(
                client.clone(),
                event_tx.clone(),
                snapshot.buffer_capacity,
                root_cancel.clone(),
            );
            let status =
                DeviceStatusHub::new(client.clone(), event_tx.clone(), root_cancel.clone());
            // 设备剪贴板正文通道（ADR-v6-052）：正文不进 AppEvent，走独立有界通道。
            let (text_sink, text_rx) = yohu_mirror::device_text_channel();
            let mirror = MirrorService::new(
                client.clone(),
                event_tx.clone(),
                server_jar,
                root_cancel.clone(),
                text_sink,
            );
            let present = PresentHost::new(event_tx.clone(), std::sync::Arc::clone(&mirror));
            let browser = FileBrowser::new(client.clone());
            let transfers = TransferRunner::new(client.clone());
            let preview =
                PreviewService::new(browser.clone(), transfers.clone(), paths.preview_dir());
            // 呈现线程可能在设置热更新之前就绪：启动时按当前设置推一次输入映射。
            present.prime_input_mapping(&snapshot);
            #[cfg(target_os = "linux")]
            {
                present.set_openh264_enabled(snapshot.mirror_openh264);
                present.set_openh264_dir(paths.data_root.join(yohu_protocol::dir::OPENH264));
            }
            tracing::info!(ms = crate::window_boot::elapsed_ms(), "投屏宿主已创建");

            let state = AppState {
                services: crate::state::AppServices {
                    client: client.clone(),
                    tool,
                    capture,
                    status,
                    mirror,
                    present: std::sync::Arc::clone(&present),
                    browser,
                    mutator: FileMutator::new(client.clone()),
                    transfers,
                    preview,
                    settings,
                    paths: paths.clone(),
                    app_log: AppLog::new(crate::limits::APP_LOG_CAP),
                    tasks,
                    library: std::sync::Mutex::new(yohu_domain::CommandLibrary::empty()),
                },
                jobs: crate::state::AppJobs {
                    group_runs: crate::group_runs::GroupRuns::new(),
                    capture_runs: crate::capture_runs::CaptureRuns::new(),
                    mirror_sessions: crate::mirror_sessions::MirrorSessions::new(),
                    transfer_runs: crate::transfer_runs::TransferRuns::new(),
                    update_runs: crate::update_runs::UpdateRuns::new(),
                    browse_runs: crate::browse_runs::BrowseRuns::new(),
                    paste_jobs: crate::paste_runs::PasteJobs::new(),
                    preview_runs: crate::preview_runs::PreviewRuns::new(),
                    openh264_acquire: tokio::sync::Mutex::new(None),
                },
                shared: crate::state::AppShared {
                    event_tx: event_tx.clone(),
                    root_cancel: root_cancel.clone(),
                    last_devices: std::sync::Mutex::new(Vec::new()),
                    catalog_gate: tokio::sync::Mutex::new(None),
                    clipboard_owner: std::sync::Mutex::new(None),
                },
            };
            app.manage(state);
            crate::device_catalog::restore(&app.state::<AppState>());
            crate::mirror_clipboard::spawn_device_text_consumer(app.handle().clone(), text_rx);

            if let Some(win) = app.get_webview_window("main") {
                #[cfg(windows)]
                match win.hwnd() {
                    Ok(hwnd) => present.set_owner(hwnd.0 as isize),
                    Err(e) => tracing::error!("无法取得主窗口 HWND: {e}"),
                }
                #[cfg(target_os = "macos")]
                match win.ns_view() {
                    Ok(view) => present.set_owner(view as isize),
                    Err(e) => tracing::error!("无法取得主窗口 NSView: {e}"),
                }
                #[cfg(target_os = "linux")]
                match win.gtk_window() {
                    Ok(gtk_win) => present.set_owner(gtk_owner_ptr(&gtk_win)),
                    Err(e) => tracing::error!("无法取得主窗口 GtkWindow: {e}"),
                }
            }

            // 5) 启动预热（异步，不阻塞窗口）：解压 sidecar 后与 UI refresh 共用一趟 start-server + 扫描
            let warm_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let state = warm_handle.state::<AppState>();
                let t0 = std::time::Instant::now();
                state.services.tool.warm_up().await;
                tracing::info!(
                    boot_ms = crate::window_boot::elapsed_ms(),
                    ms = t0.elapsed().as_millis(),
                    "adb 解压完成，开始目录扫描"
                );
                if let Err(e) = crate::device_catalog::refresh(&state).await {
                    tracing::warn!("启动设备扫描失败: {e}");
                } else {
                    tracing::info!(
                        boot_ms = crate::window_boot::elapsed_ms(),
                        ms = t0.elapsed().as_millis(),
                        "启动预热完成"
                    );
                }
            });

            // 6) 设备自动刷新：周期固定，开关读即时快照（立即生效）
            let refresh_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let cancel = refresh_handle
                    .state::<AppState>()
                    .shared
                    .root_cancel
                    .clone();
                let mut ticker =
                    tokio::time::interval(crate::device_catalog::AUTO_REFRESH_INTERVAL);
                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                // 首 tick 立即触发，会与启动预热扫描叠一次；跳过。
                ticker.tick().await;
                loop {
                    tokio::select! {
                        biased;
                        _ = cancel.cancelled() => break,
                        _ = ticker.tick() => {
                            let state = refresh_handle.state::<AppState>();
                            if !state.services.settings.snapshot().devices_auto_refresh {
                                continue;
                            }
                            if let Err(e) = crate::device_catalog::refresh(&state).await {
                                tracing::warn!("自动刷新失败: {e}");
                            }
                        }
                    }
                }
            });

            tracing::info!(
                ms = crate::window_boot::elapsed_ms(),
                "壳 setup 完成，等待启动层揭窗"
            );
            Ok(())
        });

    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::device::device_list,
            commands::device::device_refresh,
            commands::device::device_status,
            commands::device::device_set_night_mode,
            commands::adb::adb_exec,
            commands::terminal::terminal_eval,
            commands::terminal::terminal_exec,
            commands::terminal::group_run,
            commands::terminal::block_run,
            commands::terminal::group_cancel,
            commands::commandlib::commandlib_load,
            commands::commandlib::commandlib_save,
            commands::commandlib::commandlib_preview,
            commands::commandlib::commandlib_apply,
            commands::files::files_list,
            commands::files::files_session_attach,
            commands::files::files_session_detach,
            commands::files::files_push,
            commands::files::files_pull,
            commands::files::files_cancel,
            commands::files::files_delete,
            commands::files::files_mkdir,
            commands::files::files_create,
            commands::files::files_rename,
            commands::files::files_drag_out,
            commands::preview::files_preview_open,
            commands::preview::files_preview_get,
            commands::preview::files_preview_cancel,
            commands::preview::files_preview_open_external,
            commands::preview::files_preview_clear,
            commands::clipboard::clipboard_write,
            commands::clipboard::clipboard_read,
            commands::clipboard::clipboard_paste,
            commands::clipboard::clipboard_cancel,
            commands::log::log_capture_start,
            commands::log::log_capture_stop,
            commands::log::log_capture_status,
            commands::log::log_clear,
            commands::log::log_clear_device,
            commands::log::log_range,
            commands::log::log_query,
            commands::log::log_freeze,
            commands::log::log_release,
            commands::log::log_export,
            commands::log::log_process_snapshot,
            commands::log::log_package_snapshot,
            commands::mirror::mirror_start,
            commands::mirror::mirror_stop,
            commands::mirror::mirror_input,
            commands::mirror::mirror_close_control,
            commands::mirror::mirror_present_set_active,
            commands::mirror::mirror_layout,
            commands::mirror::mirror_session,
            commands::task::task_list,
            commands::mirror::mirror_clipboard_send,
            commands::mirror::mirror_paste,
            commands::mirror::mirror_clipboard_peek,
            commands::mirror::mirror_screenshot,
            commands::mirror::mirror_openh264_status,
            commands::mirror::mirror_openh264_acquire,
            commands::settings::settings_set,
            commands::system::system_info,
            commands::system::system_open_path,
            commands::system::system_report_error,
            commands::system::system_log,
            commands::boot::boot_show_main,
            commands::update::update_check,
            commands::update::update_info,
            commands::update::update_download,
            commands::update::update_install,
            commands::update::update_cancel,
            commands::update::update_open,
        ])
        .build(tauri::generate_context!())?;

    // 退出序列：根 cancel → 任务收敛，超时杀 adb 进程树 → 设置 flush
    app.run(move |app, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app.try_state::<AppState>() {
                crate::exit::shutdown(&state);
            }
        }
    });

    Ok(())
}
