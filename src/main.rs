#![windows_subsystem = "windows"]

use std::sync::{Arc, Mutex};
use tao::event_loop::{EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use dtsync::adb::AdbClient;
use dtsync::capture::CaptureManager;
use dtsync::ipc::{self, IpcContext, IpcMessage, UserEvent};
use dtsync::scrcpy::ScrcpyManager;
use dtsync::ui;
use dtsync::window;

mod app_bootstrap;
mod event_loop;
mod polling;

fn main() -> anyhow::Result<()> {
    // Setup file logger and panic hook
    let log_dir = if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        std::path::PathBuf::from(local_appdata).join("DTSync").join("logs")
    } else {
        std::env::temp_dir().join("DTSync_logs")
    };
    let _ = std::fs::create_dir_all(&log_dir);
    let log_path = log_dir.join("startup.log");
    if let Ok(meta) = std::fs::metadata(&log_path)
        && meta.len() > 512 * 1024
    {
        let backup = log_dir.join("startup.log.1");
        let _ = std::fs::remove_file(&backup);
        let _ = std::fs::rename(&log_path, &backup);
    }

    std::panic::set_hook(Box::new({
        let log_path = log_path.clone();
        move |info| {
            app_bootstrap::append_startup_log_line(&log_path, &format!("PANIC: {}", info));
        }
    }));

    let startup_t0 = std::time::Instant::now();
    let trace_log = log_path.clone();
    let trace = move |msg: &str| {
        app_bootstrap::append_startup_log_line(
            &trace_log,
            &format!("[LOG +{}ms] {}", startup_t0.elapsed().as_millis(), msg),
        );
    };
    trace("1. Démarrage DTSync...");

    // Single-instance Win32 guard: prevent a second DTSync process from colliding on
    // %LOCALAPPDATA%\DTSync\WebView2 (HRESULT 0x800700AA / ERROR_BUSY).
    let Some(_single_instance_guard) = app_bootstrap::acquire_single_instance_guard(&trace) else {
        return Ok(());
    };

    // Désactiver strictement l'auto-connexion mDNS et OpenScreen du démon ADB
    // (évite le crash ucrtbase.dll 0xc0000409 d'adb.exe 37.0.1 ; retiré ponctuellement pour le QR pairing).
    unsafe {
        std::env::set_var("ADB_MDNS_AUTO_CONNECT", "0");
        std::env::set_var("ADB_MDNS_OPENSCREEN", "0");
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let rt_handle = rt.handle().clone();
    trace("2. Tokio runtime initialisé.");

    let adb = AdbClient::discover()?;
    let scrcpy = ScrcpyManager::new(adb.clone())?;
    scrcpy.set_runtime_handle(rt_handle.clone());
    trace(&format!(
        "3. ADB ({:?}) et scrcpy ({:?}) découverts.",
        adb.adb_path, scrcpy.scrcpy_path
    ));

    // Start global hotkey & mouse hook thread (F1, F2, F3 & Logitech G305 side buttons)
    window::start_global_input_hook();
    trace("4. Hooks globaux clavier/souris démarrés.");

    // Initialize layout persistence state from disk (event-driven WinEventHook activates with tray loop)
    let _init_persistence = window::placement::init_layout_persistence();
    let _ = window::placement::purge_corrupted_placements();

    trace("5. Création EventLoop Tao et Fenêtre...");
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();

    static ICON_32_RGBA: &[u8] = include_bytes!("../assets/icon_32_rgba.bin");
    let window_icon = tao::window::Icon::from_rgba(ICON_32_RGBA.to_vec(), 32, 32).ok();

    let window = match WindowBuilder::new()
        .with_title("DTSync - Multi-Comptes Dofus Touch")
        .with_window_icon(window_icon)
        .with_inner_size(tao::dpi::LogicalSize::new(1380.0, 800.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(1040.0, 580.0))
        .with_visible(false)
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            app_bootstrap::append_startup_log_line(
                &log_path,
                &format!("FATAL: Window creation error: {:?}", e),
            );
            return Err(e.into());
        }
    };

    use tao::platform::windows::WindowExtWindows;
    let hwnd = window.hwnd();
    window::focus::set_main_window_hwnd(hwnd as isize);
    let saved_main_window = window::placement::load_main_window_placement();
    #[cfg(windows)]
    if let Some(p) = saved_main_window {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER,
            };
            SetWindowPos(
                hwnd as _,
                std::ptr::null_mut(),
                p.x,
                p.y,
                p.width as i32,
                p.height as i32,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    trace(&format!(
        "6. Fenêtre créée (masquée pendant l'init WebView) HWND: {:?}",
        hwnd
    ));

    // Shared state
    let active_serial = Arc::new(Mutex::new(String::new()));
    let qr_pairing_active = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let qr_pairing_seq = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let paused_devices = Arc::new(Mutex::new(std::collections::HashSet::new()));
    let accounts_cache_epoch = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let last_mute_toggle_at: Arc<Mutex<Option<std::time::Instant>>> = Arc::new(Mutex::new(None));
    let capture_mgr = CaptureManager::default();
    let proxy_clone = proxy.clone();

    // Load persistent app settings from disk on startup and apply to scrcpy immediately
    let initial_settings = window::load_app_settings();
    let initial_settings_json =
        serde_json::to_string(&initial_settings).unwrap_or_else(|_| "{}".to_string());
    app_bootstrap::apply_initial_settings(&initial_settings, &scrcpy, &capture_mgr);
    rt_handle.spawn(async move {
        let _ = tokio::task::spawn_blocking(|| {
            let cache_dir = dtsync::storage::dtsync_config_path("cache", false);
            let _ = dtsync::adb::commands::purge_expired_almanax_cache_in(
                &cache_dir,
                std::time::Duration::from_secs(14 * 86_400),
            );
        })
        .await;
    });

    let hook_proxy = proxy.clone();
    let cap_hk = capture_mgr.clone();
    let rt_hk = rt_handle.clone();
    let grid_focus_toggle = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let gf_flag = grid_focus_toggle.clone();
    window::set_quick_action_handler(move |qa| match qa {
        window::QuickAction::TogglePip => {
            match window::toggle_active_or_account_pip(None, None) {
                Ok(enabled) => {
                    let _ = hook_proxy.send_event(UserEvent::ActiveWindows(
                        window::list_active_game_windows_json(),
                    ));
                    let msg = if enabled {
                        "[INFO] Mode PiP activé (Ctrl+Shift+P)."
                    } else {
                        "[INFO] Mode PiP désactivé (Ctrl+Shift+P)."
                    };
                    let _ = hook_proxy.send_event(UserEvent::Log(msg.to_string()));
                }
                Err(e) => {
                    let _ = hook_proxy.send_event(UserEvent::Log(format!(
                        "[WARN] Mode PiP indisponible : {}",
                        e
                    )));
                }
            }
        }
        window::QuickAction::ScreenshotClipboard => {
            let _ = hook_proxy.send_event(UserEvent::QuickScreenshotClipboard);
        }
        window::QuickAction::ToggleGridFocus => {
            let next_focus = !gf_flag.load(std::sync::atomic::Ordering::Relaxed);
            gf_flag.store(next_focus, std::sync::atomic::Ordering::Relaxed);
            let cnt = if next_focus {
                window::tiling::tile_focus_vignettes()
            } else {
                window::tile_all_game_windows()
            };
            if cnt > 0 {
                let mode_name = if next_focus { "Focus" } else { "Grille" };
                let _ = hook_proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Disposition {} appliquée ({} fenêtres) via Ctrl+Shift+G.",
                    mode_name, cnt
                )));
            }
        }
        window::QuickAction::ToggleMute => {
            let _ = hook_proxy.send_event(UserEvent::QuickToggleMute);
        }
        window::QuickAction::ToggleMiniHud => {
            let _ = hook_proxy.send_event(UserEvent::QuickToggleMiniHud);
        }
        window::QuickAction::SaveInstantReplay => {
            let cap_save = cap_hk.clone();
            let proxy_save = hook_proxy.clone();
            rt_hk.spawn(async move {
                match cap_save.save_instant_replay(false).await {
                    Ok(Some((path, secs))) => {
                        let _ = proxy_save.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Clip Instant Replay ({} s) enregistré via Ctrl+Shift+R : {}",
                            secs,
                            path.display()
                        )));
                    }
                    Ok(None) => {
                        let _ = proxy_save.send_event(UserEvent::Log(
                            "[INFO] Sauvegarde Instant Replay annulée (Ctrl+Shift+R).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = proxy_save.send_event(UserEvent::Log(format!(
                            "[WARN] Instant Replay indisponible (Ctrl+Shift+R) : {}",
                            e
                        )));
                    }
                }
            });
        }
    });
    let tray_proxy = proxy.clone();
    window::start_tray_icon(move |cmd| {
        let _ = tray_proxy.send_event(UserEvent::TrayCommand(cmd));
    });

    let ipc_ctx = IpcContext {
        adb: adb.clone(),
        scrcpy: scrcpy.clone(),
        capture: capture_mgr.clone(),
        proxy: proxy.clone(),
        rt_handle: rt_handle.clone(),
        active_serial: active_serial.clone(),
        qr_pairing_active: qr_pairing_active.clone(),
        qr_pairing_seq: qr_pairing_seq.clone(),
        paused_devices: paused_devices.clone(),
        accounts_cache_epoch: accounts_cache_epoch.clone(),
        last_mute_toggle_at: last_mute_toggle_at.clone(),
    };

    // 5. Build WebView with persistent UserDataFolder under %LOCALAPPDATA%\DTSync\WebView2
    let webview_data_dir = if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        std::path::PathBuf::from(local_appdata)
            .join("DTSync")
            .join("WebView2")
    } else {
        std::env::temp_dir().join("DTSync_WebView2")
    };
    let _ = std::fs::create_dir_all(&webview_data_dir);
    let poll_ctx = ipc_ctx.clone();
    let mut web_context = WebContext::new(Some(webview_data_dir));

    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((10, 15, 29, 255))
        .with_browser_accelerator_keys(false)
        .with_devtools(cfg!(debug_assertions));
    #[cfg(windows)]
    let builder = builder.with_additional_browser_args(
        "--disable-features=OptimizationHints,MediaRouter,EdgeFeedback",
    );
    let webview = builder
        .with_navigation_handler(|uri| {
            let lower = uri.to_ascii_lowercase();
            lower == "about:blank"
                || lower == "http://wry.localhost"
                || lower.starts_with("http://wry.localhost/")
                || lower == "https://wry.localhost"
                || lower.starts_with("https://wry.localhost/")
                || lower.starts_with("data:text/html,")
                || lower.starts_with("data:text/html;")
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_initialization_script(format!(
            "window.__INITIAL_APP_SETTINGS__ = {};",
            initial_settings_json
        ))
        .with_html(ui::HTML_CONTENT)
        .with_ipc_handler(move |req| {
            let body = req.body().as_str();
            if body.len() > 262_144 {
                let _ = proxy_clone.send_event(UserEvent::Log(
                    "[WARN] Message IPC trop volumineux ignoré.".into(),
                ));
                return;
            }
            let msg: IpcMessage = match serde_json::from_str(body) {
                Ok(m) => m,
                Err(e) => {
                    let _ = proxy_clone.send_event(UserEvent::Log(format!("Erreur parsing IPC: {}", e)));
                    return;
                }
            };
            ipc::handle_ipc_message(&ipc_ctx, msg);
        })
        .build(&window)
        .map_err(|e| {
            app_bootstrap::append_startup_log_line(
                &log_path,
                &format!("FATAL: WebView build failed: {:?}", e),
            );
            anyhow::anyhow!("WebView build failed: {:?}", e)
        })?;

    // Window was created hidden; now show it seamlessly on its saved monitor/state (0 white flash)
    #[cfg(not(windows))]
    {
        window.set_visible(true);
        if saved_main_window.is_some_and(|p| p.is_maximized) {
            window.set_maximized(true);
        }
        window.set_focus();
    }

    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetForegroundWindow, ShowWindow, SW_SHOW, SW_SHOWMAXIMIZED,
        };
        if saved_main_window.is_some_and(|p| p.is_maximized) {
            ShowWindow(hwnd as _, SW_SHOWMAXIMIZED);
        } else {
            ShowWindow(hwnd as _, SW_SHOW);
        }
        SetForegroundWindow(hwnd as _);
    }

    trace("7. WebView initialisée avec succès.");

    let mut script_buf = app_bootstrap::StartupScriptBuffer::new();
    app_bootstrap::push_startup_scripts(&mut script_buf, &webview, &initial_settings_json, &capture_mgr);

    // 2s failsafe timer to wake ControlFlow::Wait and flush startup scripts even if ui_ready IPC is delayed
    let failsafe_proxy = proxy.clone();
    rt_handle.spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let _ = failsafe_proxy.send_event(UserEvent::UiReady);
    });

    trace("8. Entrée dans l'EventLoop principale.");

    polling::spawn_background_poll_loop(poll_ctx);
    polling::spawn_update_checker(&rt_handle, proxy.clone());

    let mut loop_state = event_loop::EventLoopState {
        window,
        webview,
        script_buf,
        normal_window_bounds: None,
        last_main_placement_poll: None,
        pending_main_placement: saved_main_window,
        capture_loop: capture_mgr,
        serial_loop: active_serial,
        adb_loop: adb,
        scrcpy_loop: scrcpy,
        rt_handle,
        proxy,
        loop_log_path: log_path,
    };

    event_loop.run(move |event, _, control_flow| {
        event_loop::handle_event(&mut loop_state, event, control_flow);
    });
}
