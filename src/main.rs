#![windows_subsystem = "windows"]

use std::sync::{Arc, Mutex};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use dtsync::adb::AdbClient;
use dtsync::capture::CaptureManager;
use dtsync::scrcpy::{self, DisplayModePreset, ScrcpyManager};
use dtsync::ui;
use dtsync::window;
use dtsync::ipc::{self, IpcContext, IpcMessage, UserEvent};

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
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
                let _ = writeln!(f, "PANIC: {}", info);
            }
        }
    }));

    let trace_log = log_path.clone();
    let trace = move |msg: &str| {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&trace_log) {
            let _ = writeln!(f, "[LOG] {}", msg);
        }
    };
    trace("1. Démarrage DTSync...");

    // Désactiver strictement l'auto-connexion mDNS automatique du démon ADB
    unsafe {
        std::env::set_var("ADB_MDNS_AUTO_CONNECT", "0");
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let rt_handle = rt.handle().clone();
    trace("2. Tokio runtime initialisé.");

    let adb = AdbClient::discover()?;
    let scrcpy = ScrcpyManager::new(adb.clone())?;
    trace(&format!("3. ADB ({:?}) et scrcpy ({:?}) découverts.", adb.adb_path, scrcpy.scrcpy_path));

    // Start global hotkey & mouse hook thread (F1, F2, F3 & Logitech G305 side buttons)
    window::start_global_input_hook();
    trace("4. Hooks globaux clavier/souris démarrés.");

    // Initialize layout persistence state from disk (event-driven WinEventHook activates with tray loop)
    let _init_persistence = window::placement::init_layout_persistence();

    // Purge any corrupted window placements containing negative offsets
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
        .build(&event_loop) {
            Ok(w) => w,
            Err(e) => {
                let err_msg = format!("FATAL: Window creation error: {:?}\n", e);
                let _ = std::fs::write(&log_path, err_msg);
                return Err(e.into());
            }
        };

    use tao::platform::windows::WindowExtWindows;
    let hwnd = window.hwnd();
    window::focus::set_main_window_hwnd(hwnd as isize);
    trace(&format!("6. Fenêtre créée (masquée pendant l'init WebView) HWND: {:?}", hwnd));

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
    let initial_settings_json = serde_json::to_string(&initial_settings).unwrap_or_else(|_| "{}".to_string());

    if let Some(mode) = initial_settings.get("dtsync_display_mode") {
        match mode.as_str() {
            "tablet2k" | "2k" | "qhd" | "tablet_2k" => scrcpy.set_display_preset(DisplayModePreset::Tablet2K),
            "tablet4_3" | "4_3" | "tablet43" => scrcpy.set_display_preset(DisplayModePreset::Tablet4_3),
            "phone900p" => scrcpy.set_display_preset(DisplayModePreset::Phone900p),
            "phone720p" => scrcpy.set_display_preset(DisplayModePreset::Phone720p),
            _ => scrcpy.set_display_preset(DisplayModePreset::Tablet1080p),
        }
    }
    if let Some(preset) = initial_settings.get("dtsync_quality_preset") {
        match preset.as_str() {
            "ultra" | "120" | "120fps" => scrcpy.set_preset(scrcpy::QualityPreset::Ultra),
            "balanced" => scrcpy.set_preset(scrcpy::QualityPreset::Balanced),
            "eco" => scrcpy.set_preset(scrcpy::QualityPreset::Eco),
            _ => scrcpy.set_preset(scrcpy::QualityPreset::Performance),
        }
    }
    if let Some(codec) = initial_settings.get("dtsync_video_codec") {
        scrcpy.set_video_codec(codec);
    }
    if let Some(zoom) = initial_settings.get("dtsync_camera_zoom") {
        let z = match zoom.as_str() {
            "wide_black_bars" | "large" | "dezoom" => scrcpy::CameraZoomMode::WideBlackBars,
            "close" | "zoom_stretch" | "stretch" | "fill" => scrcpy::CameraZoomMode::Close,
            _ => scrcpy::CameraZoomMode::Normal,
        };
        scrcpy.set_camera_zoom(z);
    }
    if let Some(kb) = initial_settings.get("dtsync_physical_keyboard") {
        scrcpy.set_physical_keyboard(kb != "false");
    }
    if let Some(fps_t) = initial_settings
        .get("dtsync_fps_throttling")
        .or_else(|| initial_settings.get("krosmosync_fps_throttling"))
    {
        window::set_background_throttling(fps_t != "false");
    }
    if let Some(oauth) = initial_settings.get("dtsync_auto_oauth_routing") {
        *scrcpy.auto_oauth_routing.lock().unwrap_or_else(|p| p.into_inner()) = oauth != "false";
    }
    for (k, v) in &initial_settings {
        scrcpy.apply_comfort_setting(k, v);
    }
    if let Some(afm) = initial_settings.get("dtsync_audio_focus_mode") {
        window::audio::set_audio_focus_mode(afm);
    }
    if let Some(duck) = initial_settings.get("dtsync_audio_duck_level") {
        window::audio::set_audio_duck_level(duck);
    }
    if let Some(wb) = initial_settings.get("dtsync_win11_colored_borders") {
        window::focus::set_win11_colored_borders(wb != "false");
    }
    if let Some(hf) = initial_settings.get("dtsync_hover_focus") {
        window::hooks::set_hover_focus_enabled(hf == "true");
    }
    if let Some(sx) = initial_settings.get("dtsync_swap_xbuttons") {
        window::hooks::set_swap_mouse_xbuttons(sx == "true");
    }
    if let Some(mmt) = initial_settings.get("dtsync_multi_monitor_tiling") {
        window::tiling::set_multi_monitor_tiling_enabled(mmt == "true");
    }
    if let Some(mt) = initial_settings.get("dtsync_minimize_to_tray") {
        window::tray::set_minimize_to_tray_enabled(mt == "true");
    }
    if let Some(lang) = initial_settings.get("dtsync_lang") {
        window::tray::set_tray_lang(lang);
    }
    if let Some(cycle_raw) = initial_settings
        .get("dtsync_cycle_hotkey")
        .or_else(|| initial_settings.get("krosmosync_cycle_hotkey"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(cycle_raw)
        && let Some(vk) = v.get("vk").and_then(|x| x.as_u64())
    {
        window::set_cycle_hotkey_vk(vk as u32);
    }
    for slot_num in 1..=8u32 {
        let k1 = format!("dtsync_slot_hotkey_{}", slot_num);
        let k2 = format!("dtsync_slot_{}_hotkey", slot_num);
        let k3 = format!("krosmosync_slot_{}_hotkey", slot_num);
        if let Some(raw) = initial_settings
            .get(&k1)
            .or_else(|| initial_settings.get(&k2))
            .or_else(|| initial_settings.get(&k3))
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(raw)
            && let Some(vk) = v.get("vk").and_then(|x| x.as_u64())
        {
            window::set_slot_hotkey_vk(slot_num, vk as u32);
        }
    }

    let hook_proxy = proxy.clone();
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
        std::path::PathBuf::from(local_appdata).join("DTSync").join("WebView2")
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
        .with_initialization_script(format!(
            "window.__INITIAL_APP_SETTINGS__ = {};",
            initial_settings_json
        ))
        .with_html(ui::HTML_CONTENT)
        .with_ipc_handler(move |req| {
            let body = req.body().as_str();
            let parsed: Result<IpcMessage, _> = serde_json::from_str(body);
            let msg = match parsed {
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
            let err_msg = format!("FATAL: WebView build failed: {:?}\n", e);
            let _ = std::fs::write(&log_path, err_msg);
            anyhow::anyhow!("WebView build failed: {:?}", e)
        })?;

    // Window was created hidden; now show it seamlessly with dark background already loaded (0 white flash)
    window.set_visible(true);
    window.set_focus();

    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_SHOW};
        ShowWindow(hwnd as _, SW_SHOW);
        SetForegroundWindow(hwnd as _);
    }

    trace("7. WebView initialisée avec succès.");

    let init_persistence = window::placement::is_layout_persistence_enabled();
    let init_auto_max = window::placement::is_auto_maximize_enabled();
    let _ = webview.evaluate_script(&format!("window.updateLayoutPersistence({});", init_persistence));
    let _ = webview.evaluate_script(&format!("window.updateAutoMaximize({});", init_auto_max));

    let init_aliases = window::load_account_aliases();
    if let Ok(aliases_json) = serde_json::to_string(&init_aliases) {
        let _ = webview.evaluate_script(&format!("window.updateAccountAliases({});", aliases_json));
    }
    let init_order = window::load_account_order();
    if let Ok(order_json) = serde_json::to_string(&init_order) {
        let _ = webview.evaluate_script(&format!("window.updateAccountOrder({});", order_json));
    }

    let init_saved_devs = dtsync::adb::wifi::load_saved_devices();
    if let Ok(saved_json) = serde_json::to_string(&init_saved_devs) {
        let _ = webview.evaluate_script(&format!("window.updateSavedDevices({});", saved_json));
    }

    let _ = webview.evaluate_script(&format!(
        "if (window.initAppSettings) window.initAppSettings({});",
        initial_settings_json
    ));
    if let Ok(cap_json) = serde_json::to_string(&capture_mgr.status_payload()) {
        let _ = webview.evaluate_script(&format!(
            "if (window.updateCaptureStatus) window.updateCaptureStatus({});",
            cap_json
        ));
    }

    if let Ok(cap_tab) = std::env::var("DTSYNC_CAPTURE_TAB") {
        if cap_tab == "almanax" {
            let _ = webview.evaluate_script("setTimeout(() => switchRightTab('almanax'), 300);");
        } else if cap_tab == "account_guide" {
            let _ = webview.evaluate_script("setTimeout(() => openAccountGuideModal(), 300);");
        } else if cap_tab == "island_guide" {
            let _ = webview.evaluate_script("setTimeout(() => openIslandGuideModal(), 300);");
        } else if cap_tab == "clone_guide" {
            let _ = webview.evaluate_script("setTimeout(() => openCloneGuideModal(), 300);");
        } else if cap_tab == "usb_guide" {
            let _ = webview.evaluate_script("setTimeout(() => openUsbGuideModal(), 300);");
        } else if cap_tab == "wifi_modal" {
            let _ = webview.evaluate_script("setTimeout(() => openWifiConnectModal(), 300);");
        } else if cap_tab == "wifi_modal_scrolled" {
            let _ = webview.evaluate_script(r#"
                setTimeout(() => {
                    openWifiConnectModal();
                    setTimeout(() => {
                        const body = document.querySelector('#wifi-connect-modal .modal-body-content');
                        if (body) body.scrollTop = 420;
                    }, 400);
                }, 300);
            "#);
        } else if cap_tab == "journal" {
            let _ = webview.evaluate_script("setTimeout(() => toggleLogs(), 300);");
        } else if cap_tab == "journal_expanded" {
            let _ = webview.evaluate_script(r#"
                setTimeout(() => {
                    const drawer = document.getElementById('log-drawer');
                    if (drawer) {
                        drawer.classList.add('open');
                        drawer.style.height = '210px';
                        drawer.style.padding = '10px 12px';
                        drawer.style.marginTop = '8px';
                    }
                    if (window.appendLog) {
                        window.appendLog("[INITIATIVE] Ordre d'initiative et fenêtres synchronisés : [0, 10, 13]");
                        window.appendLog("[ACTION] Basculement rapide vers le Compte 1 (F1)...");
                        window.appendLog("[SUCCESS] Profil Ultra 120 FPS appliqué avec succès (8 Mbps, 0ms)");
                    }
                }, 300);
            "#);
        } else if cap_tab == "daily_journal" {
            let _ = webview.evaluate_script(r#"
                setTimeout(() => {
                    if (window.switchRightTab) window.switchRightTab('daily');
                    const drawer = document.getElementById('log-drawer');
                    if (drawer) {
                        drawer.classList.add('open');
                        drawer.style.height = '200px';
                        drawer.style.padding = '10px 12px';
                        drawer.style.marginTop = '8px';
                    }
                    if (window.appendLog) {
                        window.appendLog("[INITIATIVE] Ordre d'initiative et fenêtres synchronisés : [0, 10, 13]");
                        window.appendLog("[ACTION] Basculement rapide vers le Compte 1 (F1)...");
                        window.appendLog("[SUCCESS] Profil Performance 60 FPS appliqué avec succès (12 Mbps, 3ms)");
                    }
                }, 300);
            "#);
        } else if cap_tab == "screen" {
            let _ = webview.evaluate_script("setTimeout(() => switchRightTab('screen'), 300);");
        } else if cap_tab == "maintenance" || cap_tab == "system" {
            let _ = webview.evaluate_script("setTimeout(() => switchRightTab('maintenance'), 300);");
        } else if cap_tab == "almanax_detail" {
            let _ = webview.evaluate_script(r#"
                window._autoOpenDetail = true;
                setTimeout(() => switchRightTab('almanax'), 300);
            "#);
        } else if cap_tab == "clone_ready" {
            let _ = webview.evaluate_script("setTimeout(() => openCloneReadyModal && openCloneReadyModal(4), 300);");
        }
    }

    trace("8. Entrée dans l'EventLoop principale.");

    // 6. Initial Device Discovery and Continuous Vitals Polling
    polling::spawn_background_poll_loop(poll_ctx);

    // Non-blocking startup GitHub Releases check (silent if offline or up-to-date)
    polling::spawn_update_checker(&rt_handle, proxy.clone());
    // 7. Tao Event Loop Handling
    let adb_loop = adb.clone();
    let scrcpy_loop = scrcpy.clone();
    let capture_loop = capture_mgr.clone();
    let serial_loop = active_serial.clone();
    let loop_log_path = log_path.clone();
    let shutdown_and_exit = |window: &tao::window::Window,
                             capture_loop: &CaptureManager,
                             serial_loop: &Arc<Mutex<String>>,
                             adb_loop: &AdbClient,
                             scrcpy_loop: &ScrcpyManager,
                             rt_handle: &tokio::runtime::Handle,
                             loop_log_path: &std::path::PathBuf,
                             control_flow: &mut ControlFlow| {
        window::placement::stop_periodic_placement_recorder();
        window::stop_global_input_hook();
        window::shutdown_tray_icon();
        window::audio::restore_all_game_audio_volumes();
        window.set_visible(false);
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(loop_log_path) {
            let _ = writeln!(f, "[LOG] CloseRequested received! Exiting loop.");
        }
        let _ = capture_loop.stop_recording();
        let s = serial_loop.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let adb_exit = adb_loop.clone();
        let scrcpy_exit = scrcpy_loop.clone();
        rt_handle.block_on(async move {
            let _ = tokio::time::timeout(
                std::time::Duration::from_millis(1500),
                async move {
                    let stopped_serials = scrcpy_exit.stop_all_on_exit_async().await;
                    let mut serials: Vec<String> = adb_exit
                        .list_devices_async()
                        .await
                        .unwrap_or_default()
                        .into_iter()
                        .map(|d| d.serial)
                        .collect();
                    if !s.is_empty() && !serials.iter().any(|x| x == &s) {
                        serials.push(s);
                    }
                    for ser in stopped_serials {
                        if !ser.is_empty() && !serials.iter().any(|x| x == &ser) {
                            serials.push(ser);
                        }
                    }
                    let mut join_set = tokio::task::JoinSet::new();
                    for ser in serials {
                        let adb_c = adb_exit.clone();
                        let scrcpy_c = scrcpy_exit.clone();
                        join_set.spawn(async move {
                            let _ = adb_c.ensure_all_dofus_packages_enabled(&ser).await;
                            let _ = scrcpy_c.power_off_tablet_async(&ser).await;
                        });
                    }
                    while join_set.join_next().await.is_some() {}
                },
            )
            .await;
        });
        *control_flow = ControlFlow::Exit;
    };

    event_loop.run(move |event, _, control_flow| {
        let _ = &window;
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if window::is_minimize_to_tray_enabled() {
                    window.set_visible(false);
                    let _ = webview.evaluate_script(
                        "window.appendLog('[INFO] DTSync réduit dans la zone de notification (Systray).');",
                    );
                    return;
                }
                shutdown_and_exit(
                    &window,
                    &capture_loop,
                    &serial_loop,
                    &adb_loop,
                    &scrcpy_loop,
                    &rt_handle,
                    &loop_log_path,
                    control_flow,
                );
            }
            Event::LoopDestroyed => {
                window::stop_global_input_hook();
                window::shutdown_tray_icon();
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&loop_log_path) {
                    let _ = writeln!(f, "[LOG] LoopDestroyed event received!");
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::Log(msg) => {
                    let escaped = serde_json::to_string(&msg).unwrap_or_default();
                    let js = format!("window.appendLog({});", escaped);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::Vitals(vitals) => {
                    if let Ok(json) = serde_json::to_string(&vitals) {
                        let js = format!("window.updateVitals({});", json);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::AccountState(user_id, is_running) => {
                    let js = format!("window.updateAccountState({}, {});", user_id, is_running);
                    let _ = webview.evaluate_script(&js);
                    if !is_running 
                        && !scrcpy_loop.has_any_active_instance()
                        && !scrcpy_loop.is_mirror_active() 
                    {
                        let s = serial_loop.lock().unwrap_or_else(|p| p.into_inner()).clone();
                        let _ = scrcpy_loop.power_off_tablet(&s);
                        let _ = webview.evaluate_script("window.updateTabletScreenState(true);");
                    }
                }
                UserEvent::DeviceAccountState(serial, user_id, is_running) => {
                    let escaped_ser = serde_json::to_string(&serial).unwrap_or_else(|_| "\"\"".to_string());
                    let js = format!(
                        "window.updateAccountState({}, {}, {});",
                        user_id, is_running, escaped_ser
                    );
                    let _ = webview.evaluate_script(&js);
                    if !is_running
                        && !scrcpy_loop.has_active_instance_on(&serial)
                        && !scrcpy_loop.is_device_mirror_active(&serial)
                    {
                        let _ = scrcpy_loop.power_off_tablet(&serial);
                        if !scrcpy_loop.has_any_active_instance() && !scrcpy_loop.is_mirror_active() {
                            let _ = webview.evaluate_script("window.updateTabletScreenState(true);");
                        }
                    }
                }
                UserEvent::LiveFps(fps) => {
                    let escaped = serde_json::to_string(&fps).unwrap_or_default();
                    let js = format!("window.updateLiveFps({});", escaped);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::TabletScreenState(is_off) => {
                    let js = format!("window.updateTabletScreenState({});", is_off);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::MuteState(is_muted) => {
                    let js = format!("if (window.updateMuteState) window.updateMuteState({});", is_muted);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::DeviceInfo(info) => {
                    if let Ok(json) = serde_json::to_string(&info) {
                        let js = format!("window.updateDeviceInfo({});", json);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::MouseInfo(mouse) => {
                    if let Ok(json) = serde_json::to_string(&mouse) {
                        let js = format!("window.updateMouseInfo({});", json);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::MirrorState(is_active) => {
                    let js = format!("window.updateMirrorState({});", is_active);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::LayoutPersistenceState(is_enabled) => {
                    let js = format!("window.updateLayoutPersistence({});", is_enabled);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::AutoMaximizeState(is_enabled) => {
                    let js = format!("window.updateAutoMaximize({});", is_enabled);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::AlmanaxData(json) => {
                    let js = format!("window.updateAlmanaxData({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::AccountsDetected(accounts) => {
                    if let Ok(json) = serde_json::to_string(&accounts) {
                        let js = format!("window.updateAccountsDetected({});", json);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::AutoRotationState(is_auto) => {
                    let js = format!("window.updateAutoRotationState({});", is_auto);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::AccountAliases(aliases) => {
                    if let Ok(json) = serde_json::to_string(&aliases) {
                        let js = format!("window.updateAccountAliases({});", json);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::AccountOrder(order) => {
                    if let Ok(json) = serde_json::to_string(&order) {
                        let js = format!("window.updateAccountOrder({});", json);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::MultiDevicesList(json) => {
                    let js = format!("window.updateMultiDevices({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::CustomPresets(json) => {
                    let js = format!("window.updateCustomPresets({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::LanScanResults(json) => {
                    let js = format!("window.updateLanScanResults({}, false);", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::SavedDevicesList(json) => {
                    let js = format!("window.updateSavedDevices({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::TeamsList(json) => {
                    let js = format!("if (window.updateTeamsList) window.updateTeamsList({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::ActiveTeamId(id) => {
                    let js = format!("if (window.updateActiveTeamId) window.updateActiveTeamId({});", serde_json::to_string(&id).unwrap_or_default());
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::AppSettings(json) => {
                    let js = format!("if (window.initAppSettings) window.initAppSettings({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::QrPairingSvg { service, password, svg } => {
                    let json = serde_json::json!({
                        "service": service,
                        "password": password,
                        "svg": svg,
                    }).to_string();
                    let js = format!("if (window.updateQrPairing) window.updateQrPairing({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::QrPairingStatus(status) => {
                    let js = format!("if (window.updateQrPairingStatus) window.updateQrPairingStatus({});", serde_json::to_string(&status).unwrap_or_default());
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::CloneProgress { slot, serial, percent, label, completed, failed } => {
                    let json = serde_json::json!({
                        "slot": slot,
                        "serial": serial,
                        "percent": percent,
                        "label": label,
                        "completed": completed,
                        "failed": failed,
                    }).to_string();
                    let js = format!("if (window.updateCloneProgress) window.updateCloneProgress({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::CaptureStatus(json) => {
                    let js = format!("if (window.updateCaptureStatus) window.updateCaptureStatus({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::DiagnosticResult(json) => {
                    let js = format!("if (window.updateDiagnosticResult) window.updateDiagnosticResult({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::UsbDebugStatus(json) => {
                    let js = format!("if (window.updateUsbDebugStatus) window.updateUsbDebugStatus({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::UpdateAvailable(json) => {
                    let js = format!("if (window.updateAppUpdateAvailable) window.updateAppUpdateAvailable({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::ActiveWindows(json) => {
                    let js = format!("if (window.updateActiveWindows) window.updateActiveWindows({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::QuickScreenshotClipboard => {
                    let ser = serial_loop.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    let adb_c = adb_loop.clone();
                    let cap_c = capture_loop.clone();
                    let proxy_c = proxy.clone();
                    rt_handle.spawn(async move {
                        let target = if !ser.is_empty() {
                            ser
                        } else {
                            adb_c
                                .list_devices_async()
                                .await
                                .ok()
                                .and_then(|d| d.into_iter().next().map(|x| x.serial))
                                .unwrap_or_default()
                        };
                        match cap_c.take_screenshot_to_clipboard(&adb_c, &target, None).await {
                            Ok(_) => {
                                let _ = proxy_c.send_event(UserEvent::Log(
                                    "[SUCCESS] Capture PNG copiée dans le presse-papier (Ctrl+Shift+S) !".into(),
                                ));
                            }
                            Err(e) => {
                                let _ = proxy_c.send_event(UserEvent::Log(format!(
                                    "[ERROR] Capture presse-papier impossible : {}",
                                    e
                                )));
                            }
                        }
                    });
                }
                UserEvent::QuickToggleMute => {
                    let _ = webview.evaluate_script(
                        "if (window.toggleMute) window.toggleMute();",
                    );
                }
                UserEvent::QuickToggleMiniHud => {
                    let _ = webview.evaluate_script(
                        "if (window.toggleMiniHudFromTray) window.toggleMiniHudFromTray();",
                    );
                }
                UserEvent::InstanceCrashed { serial, user_id, slot, name } => {
                    let json = serde_json::json!({
                        "serial": serial,
                        "user_id": user_id,
                        "slot": slot,
                        "name": name,
                    })
                    .to_string();
                    let js = format!("if (window.updateInstanceCrashed) window.updateInstanceCrashed({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::CaptureSaved { path, count } => {
                    let json = serde_json::json!({
                        "path": path,
                        "count": count,
                    })
                    .to_string();
                    let js = format!("if (window.updateCaptureSaved) window.updateCaptureSaved({});", json);
                    let _ = webview.evaluate_script(&js);
                }
                UserEvent::TrayCommand(cmd) => match cmd {
                    window::TrayCommand::RestoreMain => {
                        window.set_visible(true);
                        window.set_minimized(false);
                        window.set_focus();
                    }
                    window::TrayCommand::ToggleMiniHud => {
                        window.set_visible(true);
                        window.set_minimized(false);
                        window.set_focus();
                        let _ = webview.evaluate_script(
                            "if (window.toggleMiniHudFromTray) window.toggleMiniHudFromTray();",
                        );
                    }
                    window::TrayCommand::Quit => {
                        shutdown_and_exit(
                            &window,
                            &capture_loop,
                            &serial_loop,
                            &adb_loop,
                            &scrcpy_loop,
                            &rt_handle,
                            &loop_log_path,
                            control_flow,
                        );
                    }
                },
            },
            _ => {}
        }
    });
}
