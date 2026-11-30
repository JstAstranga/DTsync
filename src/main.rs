#![windows_subsystem = "windows"]

use std::sync::{Arc, Mutex};
use std::time::Duration;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use dtsync::adb::{AdbClient, DeviceInfo, DeviceVitals};
use dtsync::capture::CaptureManager;
use dtsync::scrcpy::{self, DisplayModePreset, ScrcpyManager};
use dtsync::ui;
use dtsync::window;
use dtsync::ipc::{self, IpcContext, IpcMessage, MultiDeviceItem, UserEvent};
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
    let mut web_context = WebContext::new(Some(webview_data_dir));

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((10, 15, 29, 255))
        .with_browser_accelerator_keys(false)
        .with_devtools(cfg!(debug_assertions))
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
    let poll_adb = adb.clone();
    let poll_scrcpy = scrcpy.clone();
    let poll_proxy = proxy.clone();
    let poll_serial = active_serial.clone();
    let poll_paused = paused_devices.clone();
    let poll_cache_epoch = accounts_cache_epoch.clone();
    let poll_mute_ts = last_mute_toggle_at.clone();

    rt_handle.spawn(async move {
        // Initial mouse scan and vitals placeholder
        let mouse = window::detect_connected_mouse();
        let _ = poll_proxy.send_event(UserEvent::MouseInfo(mouse));
        let _ = poll_proxy.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));

        let mut cached_dev_infos: std::collections::HashMap<String, DeviceInfo> = std::collections::HashMap::new();
        let mut cached_accounts: std::collections::HashMap<String, (tokio::time::Instant, Vec<dtsync::adb::DetectedAccountStatus>)> = std::collections::HashMap::new();
        let mut cached_u0_packages: std::collections::HashMap<String, (tokio::time::Instant, Vec<String>)> = std::collections::HashMap::new();
        let mut synced_saved_models: std::collections::HashMap<String, (String, String, String)> = std::collections::HashMap::new();
        let mut last_thermal_warn: std::collections::HashMap<String, std::time::Instant> = std::collections::HashMap::new();
        let mut last_seen_epoch: u64 = 0;

        // Initial Teams List and Active Team ID broadcast
        let startup_teams = dtsync::window::team::load_teams();
        if let Ok(json) = serde_json::to_string(&startup_teams) {
            let _ = poll_proxy.send_event(UserEvent::TeamsList(json));
        }
        let startup_active_id = dtsync::window::team::get_active_team_id();
        let _ = poll_proxy.send_event(UserEvent::ActiveTeamId(startup_active_id));

        // Track connected devices to log connections/disconnections without flip-flop
        let mut tracked_connected_serials: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut disconnect_debounce_count = 0u32;
        let mut poll_tick: u64 = 0;
        let mut last_mouse_json = String::new();
        let mut last_vitals_json = String::new();
        let mut last_multi_json = String::new();
        let mut last_dev_info_json = String::new();
        let mut last_usb_status_json = String::new();
        let mut last_mirror_state: Option<bool> = None;
        let mut last_screen_state: Option<bool> = None;
        let mut last_mute_state: Option<bool> = None;
        let mut idle_state_sent = false;
        let mut last_offline_reconnect: Option<std::time::Instant> = None;
        let mut last_auto_connect_attempt: Option<std::time::Instant> = None;
        let mut last_usb_server_recovery: Option<std::time::Instant> = None;
        let mut last_usb_hw_probe: Option<std::time::Instant> = None;
        let mut usb_missing_ticks: u32 = 0;
        let usb_notify = window::tray::usb_change_notify();

        // Continuous hardware detection and vitals loop
        loop {
            poll_tick = poll_tick.wrapping_add(1);
            let cur_epoch = poll_cache_epoch.load(std::sync::atomic::Ordering::Relaxed);
            if cur_epoch != last_seen_epoch {
                cached_accounts.clear();
                cached_u0_packages.clear();
                last_seen_epoch = cur_epoch;
            }

            // Refresh mouse hardware every ~10s and emit only on change
            if poll_tick % 5 == 1 {
                let mouse = window::detect_connected_mouse();
                if let Ok(m_json) = serde_json::to_string(&mouse)
                    && m_json != last_mouse_json
                {
                    last_mouse_json = m_json;
                    let _ = poll_proxy.send_event(UserEvent::MouseInfo(mouse));
                }
            }

            // Single `adb devices -l` call parses both connected devices and offline/unauthorized statuses
            let (mut raw_devices, mut all_statuses) = poll_adb.list_devices_and_statuses_async().await.unwrap_or_default();
            let has_usb_in_adb = all_statuses
                .iter()
                .any(|(s, _)| dtsync::adb::AdbClient::is_usb_serial(s));
            let should_probe_usb = if has_usb_in_adb {
                usb_missing_ticks = 0;
                false
            } else {
                window::tray::take_usb_hardware_changed()
                    || usb_missing_ticks > 0
                    || poll_tick == 1
                    || last_usb_hw_probe.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
            };
            let has_windows_usb = if should_probe_usb {
                last_usb_hw_probe = Some(std::time::Instant::now());
                tokio::task::spawn_blocking(dtsync::adb::AdbClient::has_present_windows_usb_adb_device)
                    .await
                    .unwrap_or(false)
            } else {
                false
            };
            if !has_usb_in_adb && has_windows_usb {
                usb_missing_ticks = usb_missing_ticks.saturating_add(1);
                if usb_missing_ticks >= 2
                    && last_usb_server_recovery.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
                {
                    last_usb_server_recovery = Some(std::time::Instant::now());
                    usb_missing_ticks = 0;
                    let wifi_sers: Vec<String> = raw_devices
                        .iter()
                        .filter(|d| !dtsync::adb::AdbClient::is_usb_serial(&d.serial))
                        .map(|d| d.serial.clone())
                        .collect();
                    let _ = poll_proxy.send_event(UserEvent::Log(
                        "[INFO] Interface USB ADB détectée sous Windows : relance automatique du serveur ADB...".into(),
                    ));
                    let _ = poll_adb.recover_usb_and_preserve_wifi_async(&wifi_sers).await;
                    (raw_devices, all_statuses) = poll_adb.list_devices_and_statuses_async().await.unwrap_or_default();
                }
            } else if should_probe_usb {
                usb_missing_ticks = 0;
            }
            {
                let mut hidden = poll_scrcpy.hidden_devices.lock().unwrap_or_else(|p| p.into_inner());
                hidden.retain(|h| raw_devices.iter().any(|d| d.serial == *h));
            }
            let has_any_adb_status = !all_statuses.is_empty();
            let devices: Vec<_> = raw_devices
                .into_iter()
                .filter(|d| !poll_scrcpy.is_device_hidden(&d.serial))
                .collect();
            if !devices.is_empty() && poll_tick.is_multiple_of(3)
                && let Some(off_ser) = dtsync::adb::AdbClient::find_offline_serial(&all_statuses)
                && last_offline_reconnect.is_none_or(|t| t.elapsed() >= Duration::from_secs(10))
            {
                last_offline_reconnect = Some(std::time::Instant::now());
                let _ = poll_adb.reconnect_offline_async().await;
                let _ = poll_proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Appareil {} en état 'offline' : reconnexion ADB automatique...",
                    off_ser
                )));
            }
            if let Some(first) = devices.first() {
                idle_state_sent = false;
                disconnect_debounce_count = 0;
                // Check for genuinely new devices
                for dev in &devices {
                    if !tracked_connected_serials.contains(&dev.serial) {
                        tracked_connected_serials.insert(dev.serial.clone());
                        let info = match cached_dev_infos.get(&dev.serial) {
                            Some(info) => info.clone(),
                            None => {
                                let info = poll_adb.get_device_info(&dev.serial).await;
                                cached_dev_infos.insert(dev.serial.clone(), info.clone());
                                info
                            }
                        };

                        let _ = poll_proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] {} connecté : {} ({} - {})",
                            info.form_factor, info.model, info.android_version, info.connection_type
                        )));

                        // Run OAuth & Play Protect self-heal asynchronously so UI displays the device & accounts immediately
                        let heal_adb = poll_adb.clone();
                        let heal_proxy = poll_proxy.clone();
                        let heal_serial = dev.serial.clone();
                        tokio::spawn(async move {
                            let crash_oauth = heal_adb.recover_pending_oauth(&heal_serial).await;
                            let mut restored = heal_adb.ensure_all_dofus_packages_enabled(&heal_serial).await;
                            for p in crash_oauth {
                                if !restored.contains(&p) {
                                    restored.push(p);
                                }
                            }
                            if !restored.is_empty() {
                                let _ = heal_proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] Réactivation automatique au branchement : {}",
                                    restored.join(", ")
                                )));
                            }
                            heal_adb.clear_dofus_preferred_activities(&heal_serial).await;
                            if heal_adb.recover_pending_play_protect(&heal_serial).await {
                                let _ = heal_proxy.send_event(UserEvent::Log(format!(
                                    "[INFO] Vérification Play Protect restaurée sur {} après interruption.",
                                    heal_serial
                                )));
                            }
                        });
                    }
                }

                // Detect disconnected devices
                tracked_connected_serials.retain(|s| devices.iter().any(|d| d.serial == *s));

                let usb_dev = devices.iter().find(|d| !d.serial.contains(':') && !d.serial.contains("_adb-tls-connect"));
                let wifi_dev = devices.iter().find(|d| d.serial.contains(':') || d.serial.contains("_adb-tls-connect"));
                let live_usb_status = if let Some(u) = usb_dev {
                    let model = if u.model.is_empty() { u.serial.clone() } else { u.model.clone() };
                    dtsync::ipc::UsbDebugStatus {
                        state: "usb_ready".to_string(),
                        model: model.clone(),
                        usb_serial: u.serial.clone(),
                        wifi_serial: wifi_dev.map(|w| w.serial.clone()).unwrap_or_default(),
                        detail: format!("Débogage USB activé et prêt sur {}.", model),
                    }
                } else {
                    let w = wifi_dev.unwrap_or(first);
                    let model = if w.model.is_empty() { w.serial.clone() } else { w.model.clone() };
                    dtsync::ipc::UsbDebugStatus {
                        state: "wifi_only".to_string(),
                        model: model.clone(),
                        usb_serial: String::new(),
                        wifi_serial: w.serial.clone(),
                        detail: format!("Connecté en Wi-Fi ({}) sans câble USB branché.", model),
                    }
                };
                if let Ok(u_json) = serde_json::to_string(&live_usb_status)
                    && u_json != last_usb_status_json
                {
                    last_usb_status_json = u_json.clone();
                    let _ = poll_proxy.send_event(UserEvent::UsbDebugStatus(u_json));
                }

                // Maintain poll_serial as active target without overwriting if still valid
                {
                    let mut s = poll_serial.lock().unwrap_or_else(|p| p.into_inner());
                    if s.is_empty() || !devices.iter().any(|d| d.serial == *s) {
                        *s = first.serial.clone();
                    }
                }

                // Only query full device properties when needed
                let dev_info = match cached_dev_infos.get(&first.serial) {
                    Some(info) => info.clone(),
                    None => {
                        let info = poll_adb.get_device_info(&first.serial).await;
                        cached_dev_infos.insert(first.serial.clone(), info.clone());
                        info
                    }
                };

                if let Ok(d_json) = serde_json::to_string(&dev_info)
                    && d_json != last_dev_info_json
                {
                    last_dev_info_json = d_json;
                    let _ = poll_proxy.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                }

                // Multi-Device Registry Aggregation (cached queries eliminate background ADB CPU thrashing & tablet heating!)
                let custom_names = window::load_device_names();
                let mut multi_device_items = Vec::new();
                let mut dedup = dtsync::adb::DeviceDeduplicator::default();
                let mut first_vitals: Option<DeviceVitals> = None;

                for dev in &devices {
                    let cached_info = cached_dev_infos.get(&dev.serial).cloned();
                    let cached_accs = match cached_accounts.get(&dev.serial) {
                        Some((ts, accs)) if ts.elapsed() < Duration::from_secs(20) => Some(accs.clone()),
                        _ => None,
                    };

                    let info_fut = async {
                        match cached_info {
                            Some(i) => i,
                            None => poll_adb.get_device_info(&dev.serial).await,
                        }
                    };
                    let mfg_hint = cached_dev_infos.get(&dev.serial).map(|i| i.manufacturer.clone()).unwrap_or_else(|| "samsung".to_string());
                    let accs_fut = async {
                        match cached_accs {
                            Some(a) => a,
                            None => poll_adb.detect_accounts_detailed(&dev.serial, &mfg_hint).await,
                        }
                    };
                    let vitals_fut = poll_adb.get_vitals(&dev.serial);

                    let (info, accounts, vitals) = tokio::join!(info_fut, accs_fut, vitals_fut);
                    cached_dev_infos.insert(dev.serial.clone(), info.clone());
                    cached_accounts.insert(dev.serial.clone(), (tokio::time::Instant::now(), accounts.clone()));

                    // Même appareil physique déjà présent (USB prioritaire sur Wi-Fi pour la sélection par défaut)
                    // Ne JAMAIS déconnecter agressivement le Wi-Fi en tâche de fond !
                    if !dedup.accept(&dev.serial, &info.hw_serial, &info.wifi_ip) {
                        continue;
                    }
                    let ip = if !info.wifi_ip.is_empty() {
                        info.wifi_ip.clone()
                    } else if dev.serial.contains(':') {
                        dev.serial.split(':').next().unwrap_or_default().to_string()
                    } else {
                        String::new()
                    };

                    if dev.serial == first.serial {
                        first_vitals = Some(vitals.clone());
                    }

                    let custom_name = custom_names.get(&dev.serial).cloned().unwrap_or_else(|| {
                        if !dev.model.is_empty() { dev.model.clone() } else { info.model.clone() }
                    });

                    // Si l'appareil est déjà mémorisé, mettre à jour son vrai nom de modèle (uniquement si modifié)
                    if !ip.is_empty() && dtsync::adb::wifi::is_valid_ipv4(&ip) {
                        let real_name = if !custom_name.is_empty() { custom_name.clone() } else if !dev.model.is_empty() { dev.model.clone() } else { info.model.clone() };
                        let real_model = if !dev.model.is_empty() { dev.model.clone() } else { info.model.clone() };
                        let model_tuple = (ip.clone(), real_name.clone(), real_model.clone());
                        if synced_saved_models.get(&dev.serial) != Some(&model_tuple) {
                            synced_saved_models.insert(dev.serial.clone(), model_tuple);
                            if dtsync::adb::wifi::update_existing_saved_device_model(&ip, &real_name, &real_model)
                                && let Ok(s_json) = serde_json::to_string(&dtsync::adb::wifi::load_saved_devices())
                            {
                                let _ = poll_proxy.send_event(UserEvent::SavedDevicesList(s_json));
                            }
                        }
                    }

                    if let Some(temp) = vitals.temperature_c
                        && temp >= 41.5
                        && last_thermal_warn
                            .get(&dev.serial)
                            .is_none_or(|ts| ts.elapsed() >= Duration::from_secs(120))
                    {
                        last_thermal_warn.insert(dev.serial.clone(), std::time::Instant::now());
                        let _ = poll_proxy.send_event(UserEvent::Log(format!(
                            "[WARN] Température élevée sur {} ({:.1}°C) : activez le mode Éco / Confort Session ou éteignez la dalle.",
                            dev.serial, temp
                        )));
                    }

                    let is_paused = poll_paused.lock().unwrap_or_else(|p| p.into_inner()).contains(&dev.serial);
                    multi_device_items.push(MultiDeviceItem {
                        serial: dev.serial.clone(),
                        model: dev.model.clone(),
                        custom_name,
                        manufacturer: info.manufacturer,
                        form_factor: info.form_factor,
                        connection_type: info.connection_type,
                        is_connected: true,
                        is_mirror_active: poll_scrcpy.is_device_mirror_active(&dev.serial),
                        is_paused,
                        battery_percent: vitals.battery_percent,
                        temperature_c: vitals.temperature_c,
                        latency_ms: vitals.latency_ms,
                        accounts,
                    });
                }

                // Evict disconnected devices from caches
                cached_dev_infos.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                cached_accounts.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                cached_u0_packages.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                synced_saved_models.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                last_thermal_warn.retain(|k, _| devices.iter().any(|d| d.serial == *k));

                // Process first device vitals & screen state without repeating ADB shell queries
                let mut vitals = first_vitals.unwrap_or_else(DeviceVitals::disconnected);
                let bw = poll_scrcpy.get_live_bandwidth_mbps();
                let active_codec = poll_scrcpy.get_video_codec();
                let codec_label = match active_codec.as_str() {
                    "h265" => "H.265",
                    "av1" => "AV1",
                    _ => "H.264",
                };
                let target_mbps = scrcpy::builder::bitrate_mbps_for(
                    *poll_scrcpy.preset.lock().unwrap_or_else(|p| p.into_inner()),
                    *poll_scrcpy.display_preset.lock().unwrap_or_else(|p| p.into_inner()),
                );
                let conn_tag = if first.serial.contains('.') || first.serial.contains(':') { "Wi-Fi" } else { "USB" };
                let is_streaming = poll_scrcpy.has_any_active_instance() || poll_scrcpy.is_mirror_active();
                if bw > 0.05 {
                    vitals.live_bandwidth_mbps = Some(format!("{:.1} Mbps ({} · {})", bw, conn_tag, codec_label));
                } else if is_streaming {
                    vitals.live_bandwidth_mbps = Some(format!("{}.0 Mbps ({} · {})", target_mbps, conn_tag, codec_label));
                } else {
                    vitals.live_bandwidth_mbps = Some(format!("Prêt ({} · {})", conn_tag, codec_label));
                }
                let is_screen_off = if poll_scrcpy.is_mirror_active() {
                    poll_scrcpy.is_tablet_screen_off()
                } else if poll_tick % 3 == 1 {
                    poll_scrcpy.is_tablet_screen_off() || !poll_adb.is_screen_awake(&first.serial).await
                } else {
                    *poll_scrcpy.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner())
                };
                if !poll_scrcpy.is_mirror_active() {
                    *poll_scrcpy.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = is_screen_off;
                }

                // OAuthRouterState supervision across all active non-paused devices
                // Always enter when `has_isolated_session` is true so toggling auto_oauth off mid-login still restores packages.
                let auto_oauth = *poll_scrcpy.auto_oauth_routing.lock().unwrap_or_else(|p| p.into_inner());
                for dev_item in &multi_device_items {
                    if dev_item.is_paused {
                        continue;
                    }
                    let ser = &dev_item.serial;
                    let active_pkgs_for_dev = poll_scrcpy.get_active_packages_for_device(ser);
                    let has_active_clone = active_pkgs_for_dev
                        .iter()
                        .any(|p| dtsync::adb::oauth::is_dofus_clone_package(p));
                    let has_isolated_session = poll_scrcpy
                        .oauth_registry
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .get(ser)
                        .is_some_and(|st| st.isolated.is_some());

                    if ((auto_oauth && has_active_clone) || has_isolated_session)
                        && (has_isolated_session || poll_tick.is_multiple_of(2))
                    {
                        let resumed = poll_adb.get_resumed_entries(ser).await;
                        let mut installed_u0 = match cached_u0_packages.get(ser) {
                            Some((ts, pkgs)) if ts.elapsed() < Duration::from_secs(30) => pkgs.clone(),
                            _ => {
                                let pkgs = poll_adb.get_installed_dtsync_packages(ser).await;
                                cached_u0_packages.insert(ser.clone(), (tokio::time::Instant::now(), pkgs.clone()));
                                pkgs
                            }
                        };
                        if !installed_u0.iter().any(|p| p == "com.ankama.dofustouch") {
                            installed_u0.push("com.ankama.dofustouch".to_string());
                        }
                        let action = {
                            let mut reg = poll_scrcpy.oauth_registry.lock().unwrap_or_else(|p| p.into_inner());
                            let state = reg.entry(ser.clone()).or_default();
                            state.step(
                                &resumed,
                                &installed_u0,
                                &active_pkgs_for_dev,
                                auto_oauth,
                                std::time::Instant::now(),
                            )
                        };
                        match action {
                            dtsync::adb::oauth::OAuthAction::IsolateClone { clone_pkg, pause_packages } => {
                                dtsync::adb::oauth::record_pending_oauth_restore(ser, &pause_packages);
                                for p in &pause_packages {
                                    let _ = poll_adb.set_package_enabled_user0(ser, p, false).await;
                                }
                                let _ = poll_proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] Routage automatique activé sur {} vers {} (pause temporaire de {})",
                                    ser,
                                    clone_pkg,
                                    pause_packages.join(", ")
                                )));
                            }
                            dtsync::adb::oauth::OAuthAction::RestoreAll { clone_pkg: _, packages, reason } => {
                                for p in &packages {
                                    let _ = poll_adb.set_package_enabled_user0(ser, p, true).await;
                                }
                                dtsync::adb::oauth::clear_pending_oauth_restore(ser);
                                let _ = poll_proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] Packages DOFUS restaurés sur {} après connexion ({})",
                                    ser,
                                    reason
                                )));
                            }
                            dtsync::adb::oauth::OAuthAction::BlockedByRunningMain { clone_pkg } => {
                                let _ = poll_proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] {} : un autre compte DOFUS est déjà ouvert, sélectionnez votre icône puis « Une seule fois ».",
                                    clone_pkg
                                )));
                            }
                            dtsync::adb::oauth::OAuthAction::None => {}
                        }
                    }
                }
                let mirror_now = poll_scrcpy.is_mirror_active();
                if let Ok(v_json) = serde_json::to_string(&vitals)
                    && v_json != last_vitals_json
                {
                    last_vitals_json = v_json;
                    let _ = poll_proxy.send_event(UserEvent::Vitals(vitals));
                }
                if last_mirror_state != Some(mirror_now) {
                    last_mirror_state = Some(mirror_now);
                    let _ = poll_proxy.send_event(UserEvent::MirrorState(mirror_now));
                }
                if last_screen_state != Some(is_screen_off) {
                    last_screen_state = Some(is_screen_off);
                    let _ = poll_proxy.send_event(UserEvent::TabletScreenState(is_screen_off));
                }
                if last_mute_state.is_none() || poll_tick % 3 == 1 {
                    let recent_manual_toggle = poll_mute_ts
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                    if !recent_manual_toggle
                        && let Some(real_muted) = poll_adb.is_media_muted(&first.serial).await
                        && last_mute_state != Some(real_muted)
                    {
                        last_mute_state = Some(real_muted);
                        let _ = poll_proxy.send_event(UserEvent::MuteState(real_muted));
                    }
                }

                let mut multi_cmp = multi_device_items.clone();
                for m in &mut multi_cmp {
                    m.latency_ms = m.latency_ms.map(|ms| if ms <= 15 { 10 } else { (ms / 10) * 10 });
                }
                if let Ok(cmp_json) = serde_json::to_string(&multi_cmp)
                    && cmp_json != last_multi_json
                    && let Ok(json) = serde_json::to_string(&multi_device_items)
                {
                    last_multi_json = cmp_json;
                    let _ = poll_proxy.send_event(UserEvent::MultiDevicesList(json));
                }
            } else {
                if last_multi_json != "[]" {
                    last_multi_json = "[]".to_string();
                    idle_state_sent = false;
                    let _ = poll_proxy.send_event(UserEvent::MultiDevicesList("[]".to_string()));
                }
                let maybe_statuses = all_statuses;
                if let Some(off_serial) = dtsync::adb::AdbClient::find_offline_serial(&maybe_statuses) {
                    if last_offline_reconnect.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
                        last_offline_reconnect = Some(std::time::Instant::now());
                        let _ = poll_adb.reconnect_offline_async().await;
                        let _ = poll_proxy.send_event(UserEvent::Log(format!(
                            "[INFO] Appareil {} détecté hors ligne (offline) : tentative de reconnexion ADB...",
                            off_serial
                        )));
                    }
                    let off_usb = dtsync::ipc::UsbDebugStatus {
                        state: "offline".to_string(),
                        model: String::new(),
                        usb_serial: if !off_serial.contains(':') { off_serial.clone() } else { String::new() },
                        wifi_serial: if off_serial.contains(':') { off_serial.clone() } else { String::new() },
                        detail: "Appareil détecté en état offline : déverrouillez l'écran, reconnexion ADB en cours...".to_string(),
                    };
                    if let Ok(u_json) = serde_json::to_string(&off_usb)
                        && u_json != last_usb_status_json
                    {
                        last_usb_status_json = u_json.clone();
                        let _ = poll_proxy.send_event(UserEvent::UsbDebugStatus(u_json));
                    }
                    tokio::time::sleep(Duration::from_millis(1200)).await;
                    continue;
                }
                if let Some((unauth_serial, status)) = maybe_statuses.first()
                    && status == "unauthorized" {
                        let dev_info = DeviceInfo {
                            is_connected: false,
                            serial: unauth_serial.clone(),
                            model: "Non Autorisé (Déverrouiller l'écran)".to_string(),
                            manufacturer: String::new(),
                            form_factor: String::new(),
                            connection_type: "USB (Autorisation requise)".to_string(),
                            android_version: String::new(),
                            resolution_summary: String::new(),
                            is_tablet: false,
                            hw_serial: unauth_serial.clone(),
                            wifi_ip: String::new(),
                        };
                        disconnect_debounce_count = 0;
                        if let Ok(d_json) = serde_json::to_string(&dev_info)
                            && d_json != last_dev_info_json
                        {
                            last_dev_info_json = d_json;
                            let _ = poll_proxy.send_event(UserEvent::DeviceInfo(dev_info));
                        }
                        let unauth_usb = dtsync::ipc::UsbDebugStatus {
                            state: "unauthorized".to_string(),
                            model: String::new(),
                            usb_serial: unauth_serial.clone(),
                            wifi_serial: String::new(),
                            detail: "Câble USB détecté : déverrouillez l'écran de votre appareil et acceptez « Toujours autoriser depuis cet ordinateur ».".to_string(),
                        };
                        if let Ok(u_json) = serde_json::to_string(&unauth_usb)
                            && u_json != last_usb_status_json
                        {
                            last_usb_status_json = u_json.clone();
                            let _ = poll_proxy.send_event(UserEvent::UsbDebugStatus(u_json));
                        }
                        let _ = poll_proxy.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_millis(2000)) => {},
                            _ = usb_notify.notified() => {
                                tokio::time::sleep(Duration::from_millis(120)).await;
                            }
                        }
                        continue;
                    }
                last_dev_info_json.clear();

                disconnect_debounce_count += 1;
                if disconnect_debounce_count < 2 {
                    // Délai rapide au premier démarrage (120ms), ou 2 secondes pour éviter les faux positifs lors de micro-coupures
                    let sleep_ms = if tracked_connected_serials.is_empty() { 120 } else { 2000 };
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(sleep_ms)) => {},
                        _ = usb_notify.notified() => {
                            tokio::time::sleep(Duration::from_millis(120)).await;
                        }
                    }
                    continue;
                }

                let was_connected = {
                    let mut s = poll_serial.lock().unwrap_or_else(|p| p.into_inner());
                    if !s.is_empty() {
                        *s = String::new();
                        true
                    } else {
                        false
                    }
                };
                if was_connected {
                    cached_dev_infos.clear();
                    cached_accounts.clear();
                    cached_u0_packages.clear();
                    synced_saved_models.clear();
                    last_thermal_warn.clear();
                    last_vitals_json.clear();
                    last_mute_state = None;
                    let _ = poll_proxy.send_event(UserEvent::Log(
                        "[WARN] Appareil déconnecté. En attente de reconnexion USB / Wi-Fi...".into()
                    ));
                }
                if !poll_scrcpy.is_auto_connect_suppressed()
                    && (poll_tick == 1
                        || last_auto_connect_attempt
                            .is_none_or(|t| t.elapsed() >= Duration::from_secs(20)))
                {
                    last_auto_connect_attempt = Some(std::time::Instant::now());
                    let paused_set = poll_paused.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    let saved_auto = dtsync::adb::wifi::load_saved_devices();
                    for dev in saved_auto {
                        if !dev.auto_connect || !dtsync::adb::wifi::is_valid_ipv4(&dev.ip) {
                            continue;
                        }
                        let ep = if dev.port != 0 {
                            format!("{}:{}", dev.ip, dev.port)
                        } else {
                            format!("{}:5555", dev.ip)
                        };
                        if poll_scrcpy.is_device_hidden(&ep)
                            || poll_scrcpy.is_device_hidden(&dev.ip)
                            || paused_set.contains(&ep)
                            || paused_set.contains(&dev.id)
                            || paused_set.contains(&dev.ip)
                        {
                            continue;
                        }
                        if let Ok(connected_ep) = poll_adb.connect_wifi_endpoint(&ep).await {
                            if connected_ep != ep {
                                let (new_ip, new_port) = match connected_ep.split_once(':') {
                                    Some((ip_s, p_s)) => (ip_s.to_string(), p_s.parse::<u16>().unwrap_or(5555)),
                                    None => (dev.ip.clone(), 5555),
                                };
                                let mut updated = dev.clone();
                                updated.id = connected_ep.clone();
                                updated.ip = new_ip;
                                updated.port = new_port;
                                updated.last_seen = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(dev.last_seen);
                                dtsync::adb::wifi::save_or_update_device(updated);
                                if let Ok(s_json) = serde_json::to_string(&dtsync::adb::wifi::load_saved_devices()) {
                                    let _ = poll_proxy.send_event(UserEvent::SavedDevicesList(s_json));
                                }
                            }
                            let _ = poll_proxy.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Reconnexion Wi-Fi automatique : {}",
                                connected_ep
                            )));
                            break;
                        }
                    }
                }
                if !idle_state_sent {
                    idle_state_sent = true;
                    last_dev_info_json.clear();
                    last_vitals_json.clear();
                    let _ = poll_proxy.send_event(UserEvent::AccountsDetected(vec![]));
                    let _ = poll_proxy.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                    let _ = poll_proxy.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                }
                let no_usb = dtsync::ipc::UsbDebugStatus {
                    state: "not_detected".to_string(),
                    model: String::new(),
                    usb_serial: String::new(),
                    wifi_serial: String::new(),
                    detail: "Débogage USB non activé ou aucun câble data détecté.".to_string(),
                };
                if let Ok(u_json) = serde_json::to_string(&no_usb)
                    && u_json != last_usb_status_json
                {
                    last_usb_status_json = u_json.clone();
                    let _ = poll_proxy.send_event(UserEvent::UsbDebugStatus(u_json));
                }
                let mirror_now = poll_scrcpy.is_mirror_active();
                if last_mirror_state != Some(mirror_now) {
                    last_mirror_state = Some(mirror_now);
                    let _ = poll_proxy.send_event(UserEvent::MirrorState(mirror_now));
                }
                let screen_now = poll_scrcpy.is_tablet_screen_off();
                if last_screen_state != Some(screen_now) {
                    last_screen_state = Some(screen_now);
                    let _ = poll_proxy.send_event(UserEvent::TabletScreenState(screen_now));
                }
            }

            let wait_ms = if devices.is_empty() && !has_any_adb_status {
                10_000
            } else {
                2_000
            };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {},
                _ = usb_notify.notified() => {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
            }
        }
    });

    // Non-blocking startup GitHub Releases check (silent if offline or up-to-date)
    let update_proxy = proxy.clone();
    rt_handle.spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut cmd = tokio::process::Command::new(dtsync::storage::resolve_system32_curl());
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        cmd.stdin(std::process::Stdio::null());
        cmd.kill_on_drop(true);
        cmd.args([
            "-fsSL",
            "--max-time",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: DTSync",
            "https://api.github.com/repos/JstAstranga/DTsync/releases/latest",
        ]);
        if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(6), cmd.output()).await
            && out.status.success()
        {
            let body = String::from_utf8_lossy(&out.stdout);
            if let Some(update_json) =
                dtsync::ipc::workspace::parse_newer_github_release(&body, env!("CARGO_PKG_VERSION"))
            {
                let _ = update_proxy.send_event(UserEvent::UpdateAvailable(update_json));
            }
        }
    });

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
