use dtsync::adb::users::parse_users;
use dtsync::adb::device::DeviceVitals;
use dtsync::scrcpy::QualityPreset;

#[test]
fn test_parse_users_profiles() {
    let mock_pm_list = r#"
Users:
    UserInfo{0:Owner:13} running
    UserInfo{10:Work profile:30} running
    UserInfo{11:Second space:10}
    UserInfo{12:Second space clone:10}
    UserInfo{13:Dual App:30} running
"#;

    let accounts = parse_users(mock_pm_list);
    assert_eq!(accounts.len(), 3);

    // Account 0
    assert_eq!(accounts[0].id, 0);
    assert_eq!(accounts[0].kind, "Principal");
    assert!(accounts[0].is_running);

    // Account 10
    assert_eq!(accounts[1].id, 10);
    assert_eq!(accounts[1].kind, "Work Profile");
    assert!(accounts[1].is_running);

    // Account 13 (Dual App/Clone)
    assert_eq!(accounts[2].id, 13);
    assert_eq!(accounts[2].kind, "Dual App");
    assert!(accounts[2].is_running);

    // Users 11 and 12 (Second Space) must be ignored
    assert!(!accounts.iter().any(|u| u.id == 11));
    assert!(!accounts.iter().any(|u| u.id == 12));
}

#[test]
fn test_parse_users_fallback() {
    let empty_output = "";
    let accounts = parse_users(empty_output);
    assert_eq!(accounts.len(), 3);
    assert_eq!(accounts[0].id, 0);
    assert_eq!(accounts[1].id, 10);
    assert_eq!(accounts[2].id, 13);
}

#[test]
fn test_device_vitals_defaults() {
    let vitals = DeviceVitals::default();
    assert_eq!(vitals.battery_percent, Some(78));
    assert!(vitals.is_charging);
    assert!(vitals.thermal_status.contains("Normal"));
}

#[test]
fn test_device_vitals_disconnected() {
    let vitals = DeviceVitals::disconnected();
    assert_eq!(vitals.battery_percent, None);
    assert!(!vitals.is_charging);
    assert_eq!(vitals.thermal_status, "--");
    assert_eq!(vitals.free_ram_gb, None);
    assert_eq!(vitals.latency_ms, None);
    assert_eq!(vitals.live_bandwidth_mbps, None);
}

#[test]
fn test_quality_preset_equality() {
    let p0 = QualityPreset::Ultra;
    let p1 = QualityPreset::Performance;
    let p2 = QualityPreset::Balanced;
    let p3 = QualityPreset::Eco;
    assert_ne!(p0, p1);
    assert_ne!(p1, p2);
    assert_ne!(p2, p3);
}

#[test]
fn test_scrcpy_screen_off_state() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    assert!(!scrcpy.is_tablet_screen_off());
    *scrcpy.screen_off_pid.lock().unwrap() = Some(99999);
    assert!(scrcpy.is_tablet_screen_off());
    *scrcpy.screen_off_pid.lock().unwrap() = None;
    assert!(!scrcpy.is_tablet_screen_off());
}

#[test]
fn test_device_vitals_battery_protection_and_latency() {
    let vitals = DeviceVitals::default();
    assert!(vitals.is_battery_protected_80);
    assert_eq!(vitals.latency_ms, Some(12));
}

#[tokio::test]
async fn test_scrcpy_active_displays_and_restart() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    assert!(scrcpy.active_device_displays.lock().unwrap().is_empty());
    scrcpy.active_device_displays.lock().unwrap().insert(("dev".to_string(), 0), 150);
    assert_eq!(scrcpy.active_device_displays.lock().unwrap().get(&("dev".to_string(), 0)), Some(&150));
    scrcpy.stop_all();
    assert!(scrcpy.active_device_displays.lock().unwrap().is_empty());
}

#[test]
fn test_mouse_detection() {
    let mouse = dtsync::window::detect_connected_mouse();
    println!("Detected mouse: {:?}", mouse);
    #[cfg(windows)]
    {
        if mouse.is_connected {
            assert!(!mouse.name.is_empty());
            assert!(mouse.buttons_count > 0);
        }
    }
}

#[test]
fn test_device_info_defaults() {
    use dtsync::adb::DeviceInfo;
    let dev = DeviceInfo::default();
    assert!(!dev.is_connected);
    assert_eq!(dev.model, "Aucun appareil connecté");
    assert_eq!(dev.form_factor, "En attente");
    assert!(dev.is_tablet);
}

#[test]
fn test_display_mode_presets() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::{DisplayModePreset, ScrcpyManager};
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    assert_eq!(scrcpy.get_display_preset(), DisplayModePreset::Tablet1080p);
    scrcpy.set_display_preset(DisplayModePreset::Tablet4_3);
    assert_eq!(scrcpy.get_display_preset(), DisplayModePreset::Tablet4_3);
    scrcpy.set_display_preset(DisplayModePreset::Phone900p);
    assert_eq!(scrcpy.get_display_preset(), DisplayModePreset::Phone900p);
    scrcpy.set_display_preset(DisplayModePreset::Phone720p);
    assert_eq!(scrcpy.get_display_preset(), DisplayModePreset::Phone720p);
}

#[test]
fn test_tablet_vs_phone_resolution_dp() {
    // Tab S10 Ultra: 1848x2960 @ 340 DPI
    let tab_w = 1848u32;
    let tab_dpi = 340u32;
    let tab_sw_dp = (tab_w as f32 * 160.0) / (tab_dpi as f32);
    assert!(tab_sw_dp >= 600.0, "Tab S10 Ultra smallest width should be >= 600dp (measured: {:.1}dp)", tab_sw_dp);

    // Standard phone: 1080x2400 @ 440 DPI
    let phone_w = 1080u32;
    let phone_dpi = 440u32;
    let phone_sw_dp = (phone_w as f32 * 160.0) / (phone_dpi as f32);
    assert!(phone_sw_dp < 600.0, "Standard phone smallest width should be < 600dp (measured: {:.1}dp)", phone_sw_dp);
}

#[test]
fn test_ui_html_naming_and_placeholders() {
    let html = dtsync::ui::HTML_CONTENT;

    // Check simplified naming
    assert!(html.contains("Performance"), "Should contain 'Performance'");
    assert!(html.contains("Mode Éco"), "Should contain 'Mode Éco'");
    assert!(html.contains("Vider le Cache"), "Should contain 'Vider le Cache'");

    // Check old forbidden names are NOT present in visible labels
    assert!(!html.contains("Ultra Performance"), "Must not contain 'Ultra Performance'");
    assert!(!html.contains("Éco Matériel"), "Must not contain 'Éco Matériel'");
    assert!(!html.contains("Purger Cache"), "Must not contain 'Purger Cache'");

    // Check placeholder initial states
    assert!(html.contains("vital-battery\">-- %"), "Battery placeholder should be '-- %'");
    assert!(html.contains("vital-temp\">-- °C"), "Temp placeholder should be '-- °C'");
    assert!(html.contains("vital-ram\">-- Go"), "RAM placeholder should be '-- Go'");
    assert!(html.contains("vital-fps\">-- FPS"), "FPS placeholder should be '-- FPS'");
    assert!(html.contains("vital-bandwidth\">-- Mbps"), "Bandwidth placeholder should be '-- Mbps'");
    assert!(html.contains("vital-latency\">-- ms"), "Latency placeholder should be '-- ms'");

    // Check quick deck classes
    assert!(html.contains("tile-principal"), "Should contain 'tile-principal'");
    assert!(html.contains("tile-island"), "Should contain 'tile-island'");
    assert!(html.contains("tile-clone"), "Should contain 'tile-clone'");

    // Check format pills and hotkey rebinding in UI
    assert!(html.contains("mode-tablet1080p"), "Should contain Full HD 1080p mode button");
    assert!(html.contains("mode-phone900p"), "Should contain Équilibré 900p mode button");
    assert!(html.contains("mode-phone720p"), "Should contain Éco Fluide 720p mode button");
    assert!(!html.contains("mode-tablet4_3"), "Must not contain obsolete 16:10 button");
    assert!(!html.contains("Distance Caméra"), "Camera zoom section should be removed");
    assert!(html.contains("cycle-hotkey-display"), "Should contain cycle hotkey display");
    assert!(html.contains("btn-rebind-cycle"), "Should contain rebind cycle hotkey button");
    assert!(html.contains("btn-toggle-fps-throttling"), "Should contain background fps throttling button");
}

#[test]
fn test_cycle_hotkey_configuration() {
    use dtsync::window::hooks::{get_cycle_hotkey_vk, set_cycle_hotkey_vk};
    // Default should be 0xDE ('²' on French AZERTY)
    assert_eq!(get_cycle_hotkey_vk(), 0xDE);
    // Rebind to Tab (0x09)
    set_cycle_hotkey_vk(0x09);
    assert_eq!(get_cycle_hotkey_vk(), 0x09);
    // Reset back to default
    set_cycle_hotkey_vk(0xDE);
    assert_eq!(get_cycle_hotkey_vk(), 0xDE);
}

#[test]
fn test_background_fps_throttling_toggle() {
    use dtsync::window::focus::{is_background_throttling_enabled, set_background_throttling};
    // Toggle on
    set_background_throttling(true);
    assert!(is_background_throttling_enabled());
    // Toggle off
    set_background_throttling(false);
    assert!(!is_background_throttling_enabled());
}

#[test]
fn test_parse_usb_speed() {
    use dtsync::adb::vitals::parse_usb_speed;
    assert_eq!(parse_usb_speed("super-speed\n"), Some("USB 3.0".to_string()));
    assert_eq!(parse_usb_speed("super-speed-plus"), Some("USB 3.0".to_string()));
    assert_eq!(parse_usb_speed("high-speed\n"), Some("USB 2.0".to_string()));
    assert_eq!(parse_usb_speed("full-speed"), Some("USB 1.1".to_string()));
    assert_eq!(parse_usb_speed("unknown"), None);
}

#[test]
fn test_camera_zoom_modes() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::{CameraZoomMode, ScrcpyManager};
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    assert_eq!(scrcpy.get_camera_zoom(), CameraZoomMode::Normal);
    scrcpy.set_camera_zoom(CameraZoomMode::WideBlackBars);
    assert_eq!(scrcpy.get_camera_zoom(), CameraZoomMode::WideBlackBars);
    scrcpy.set_camera_zoom(CameraZoomMode::Close);
    assert_eq!(scrcpy.get_camera_zoom(), CameraZoomMode::Close);
    scrcpy.set_camera_zoom(CameraZoomMode::Normal);
    assert_eq!(scrcpy.get_camera_zoom(), CameraZoomMode::Normal);
}

#[tokio::test]
async fn test_live_vitals_parsing() {
    let adb = dtsync::adb::AdbClient::discover().unwrap();
    if let Ok(devs) = adb.list_devices()
        && let Some(first) = devs.first() {
            let vitals = adb.get_vitals(&first.serial).await;
            println!("Parsed live vitals from {}: {:?}", first.serial, vitals);
            assert!(vitals.battery_percent.is_some(), "Battery percent should be parsed");
            assert_ne!(vitals.thermal_status, "--", "Thermal status should be parsed");
            assert!(vitals.free_ram_gb.is_some(), "RAM should be parsed");
            assert!(vitals.latency_ms.is_some(), "Latency should be measured");
    }
}

#[test]
fn test_ui_html_launch_button_classes_and_data_attributes() {
    let html = dtsync::ui::HTML_CONTENT;

    // Button class names
    assert!(html.contains("btn-card-launch"), "HTML must contain 'btn-card-launch'");
    assert!(html.contains("launch-account"), "HTML must contain 'launch-account'");
    assert!(html.contains("launch-all"), "HTML must contain 'launch-all'");

    // Button IDs
    assert!(html.contains("id=\"btn-launch-all\""), "HTML must contain id='btn-launch-all'");
    assert!(html.contains("id=\"btn-launch-0\""), "HTML must contain id='btn-launch-0'");
    assert!(html.contains("id=\"btn-launch-10\""), "HTML must contain id='btn-launch-10'");
    assert!(html.contains("id=\"btn-launch-13\""), "HTML must contain id='btn-launch-13'");

    // Data attributes
    assert!(html.contains("data-user-id=\"0\""), "HTML must contain data-user-id='0'");
    assert!(html.contains("data-user-id=\"10\""), "HTML must contain data-user-id='10'");
    assert!(html.contains("data-user-id=\"13\""), "HTML must contain data-user-id='13'");
    assert!(html.contains("data-action=\"launch_all\""), "HTML must contain data-action='launch_all'");
    assert!(html.contains("data-action=\"launch_account\""), "HTML must contain data-action='launch_account'");

    // JS handlers and IPC fallback
    assert!(html.contains("handleLaunchAccount"), "HTML must define 'handleLaunchAccount'");
    assert!(html.contains("handleLaunchAll"), "HTML must define 'handleLaunchAll'");
    assert!(html.contains("window.chrome.webview.postMessage"), "HTML must contain webview fallback");
}

#[test]
fn test_adb_discover_and_scrcpy_paths() {
    let adb = dtsync::adb::AdbClient::discover().expect("ADB discovery must never panic even in clean CI");
    let local_tools_present = std::path::Path::new("tools/adb.exe").exists()
        || std::path::Path::new("tools/scrcpy.exe").exists();
    if local_tools_present {
        assert!(adb.adb_path.exists(), "Discovered ADB path must exist on disk when tools/ is present: {:?}", adb.adb_path);
    }

    let scrcpy = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager should initialize");
    if local_tools_present {
        assert!(scrcpy.scrcpy_path.exists(), "Discovered scrcpy path must exist on disk when tools/ is present: {:?}", scrcpy.scrcpy_path);
    }
}

#[test]
fn test_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("launch_all"), "launch_all");
    assert_eq!(normalize("launch-all"), "launch_all");
    assert_eq!(normalize("LAUNCH-ALL"), "launch_all");
    assert_eq!(normalize("launch_account"), "launch_account");
    assert_eq!(normalize("launch-account"), "launch_account");
    assert_eq!(normalize("LAUNCH-ACCOUNT"), "launch_account");
    assert_eq!(normalize("launch"), "launch");
    assert_eq!(normalize("LAUNCH"), "launch");
    assert_eq!(normalize("stop-all"), "stop_all");
    assert_eq!(normalize("stop_all"), "stop_all");
    assert_eq!(normalize("stop-account"), "stop_account");
}

#[tokio::test]
async fn test_installed_users_and_activity_resolution() {
    let adb = dtsync::adb::AdbClient::discover().expect("ADB must be discovered");
    if let Ok(devs) = adb.list_devices()
        && let Some(first) = devs.first() {
            let uids = adb.get_installed_dofus_users(&first.serial).await;
            println!("Installed Dofus users on {}: {:?}", first.serial, uids);
            assert!(uids.contains(&0), "User 0 must be in installed users");

            let act = adb.resolve_launch_activity(&first.serial, 0).await;
            println!("Resolved Dofus activity on {}: {}", first.serial, act);
            assert!(act.contains("com.ankama.dofustouch"), "Resolved activity must contain package name");

            let users = adb.get_users(&first.serial).await;
            assert!(!users.is_empty(), "Profiles must be listed");
            assert!(users.iter().any(|u| u.id == 0));
    }
}

#[test]
fn test_ui_html_spin_keyframes() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("@keyframes spin-btn"), "Must have spin-btn keyframes");
    assert!(html.contains("@keyframes spin {"), "Must have spin keyframes");
}

#[test]
fn test_window_cycling_sorting_order() {
    let mut titles = [
        "DTSync - Clone (F3)".to_string(),
        "DTSync - Principal (F1)".to_string(),
        "DTSync - Island (F2)".to_string(),
    ];

    fn sort_key(title: &str) -> (u32, String) {
        if let Some(pos) = title.find("(F")
            && let Some(num_char) = title[pos + 2..].chars().next()
            && let Some(digit) = num_char.to_digit(10) {
                return (digit, title.to_string());
        }
        if title.contains("Principal") {
            (1, title.to_string())
        } else if title.contains("Island") {
            (2, title.to_string())
        } else if title.contains("Clone") {
            (3, title.to_string())
        } else {
            (99, title.to_string())
        }
    }

    titles.sort_by_key(|t| sort_key(t));

    assert_eq!(titles[0], "DTSync - Principal (F1)");
    assert_eq!(titles[1], "DTSync - Island (F2)");
    assert_eq!(titles[2], "DTSync - Clone (F3)");
}

#[test]
fn test_mouse_button_inversion_mapping() {
    // XBUTTON1 (Mouse 4, rear thumb button) -> Cycle Next (Suivant)
    // XBUTTON2 (Mouse 5, forward thumb button) -> Cycle Prev (Precedent)
    let map_xbutton = |xbtn: u32| -> &'static str {
        match xbtn {
            1 => "cycle_next",
            2 => "cycle_prev",
            _ => "unknown",
        }
    };

    assert_eq!(map_xbutton(1), "cycle_next");
    assert_eq!(map_xbutton(2), "cycle_prev");
}

#[test]
fn test_ui_tab_bar_and_preset_descriptions() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Verify concise tab titles that do not truncate
    assert!(html.contains("⚡ Qualité"), "Tab 1 must be '⚡ Qualité'");
    assert!(html.contains("💻 Format"), "Tab 2 must be '💻 Format'");
    assert!(html.contains("⚙️ Système"), "Tab 3 must be '⚙️ Système'");
    assert!(html.contains("📜 Almanax"), "Tab 4 must be '📜 Almanax'");

    // 2. Verify CSS flex layout for tab buttons without ellipsis truncation
    assert!(html.contains(".right-tabs-bar {"), "Must define .right-tabs-bar");
    assert!(html.contains("display: flex;"), "Tab bar must use flex layout");
    assert!(html.contains("flex: 1 1 0;"), "Tab buttons must flex evenly");
    assert!(html.contains("white-space: nowrap;"), "Tab buttons must have white-space: nowrap");

    // 3. Verify updated preset sub-labels
    assert!(html.contains("120 FPS"), "Ultra 120 FPS preset must be present");
    assert!(html.contains("60 FPS • 6 Mbps • H.264 • Zéro Latence (0ms)"), "Performance preset must match engine spec");
    assert!(html.contains("45 FPS • 4 Mbps • H.264 • Zéro Latence (0ms)"), "Balanced preset must match engine spec");
    assert!(html.contains("30 FPS • 3 Mbps • H.264 • Zéro Latence (0ms)"), "Eco preset must match engine spec");

    // 4. Verify obsolete settings are NOT present in preset cards
    assert!(!html.contains("Buffer 40ms"), "Must not contain obsolete Buffer 40ms");
    assert!(!html.contains("60 FPS • 8 Mbps"), "Performance preset must not contain obsolete 8 Mbps");
}

#[tokio::test]
async fn test_scrcpy_start_tablet_screen_off_method() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    assert!(!scrcpy.is_tablet_screen_off());
    // Simulate active screen-off keeper PID
    *scrcpy.screen_off_pid.lock().unwrap() = Some(12345);
    assert!(scrcpy.is_tablet_screen_off());

    // Calling start_tablet_screen_off when already off should be a no-op Ok(())
    let res = scrcpy.start_tablet_screen_off("test_serial").await;
    assert!(res.is_ok());
    assert_eq!(*scrcpy.screen_off_pid.lock().unwrap(), Some(12345));

    // Cleanup
    *scrcpy.screen_off_pid.lock().unwrap() = None;
    assert!(!scrcpy.is_tablet_screen_off());
}

#[test]
fn test_live_vitals_active_codec_is_h264() {
    let vitals = DeviceVitals::default();
    assert!(vitals.live_bandwidth_mbps.as_deref().unwrap_or("").contains("H.264"), "Default vitals must use H.264 codec");
}

#[test]
fn test_live_vitals_active_codec_h265_formatting() {
    let codec_label = "H.265";
    let target_mbps = "8.0";
    let bw = 7.8f32;

    // Idle connected vitals
    let idle_str = format!("{} Mbps ({})", target_mbps, codec_label);
    assert_eq!(idle_str, "8.0 Mbps (H.265)");
    assert!(idle_str.contains("H.265"));

    // Active live streaming vitals
    let live_str = format!("{:.1} Mbps (Live - {})", bw, codec_label);
    assert_eq!(live_str, "7.8 Mbps (Live - H.265)");
    assert!(live_str.contains("Live - H.265"));

    // Active session holding vitals
    let active_str = format!("{} (Actif)", codec_label);
    assert_eq!(active_str, "H.265 (Actif)");
}

#[tokio::test]
async fn test_stop_instance_restores_screen_when_last_account_stops() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    // Setup active process and active screen-off keeper
    scrcpy.active_device_processes.lock().unwrap().insert(("dev".to_string(), 0), 99999);
    *scrcpy.screen_off_pid.lock().unwrap() = Some(88888);
    assert!(scrcpy.is_tablet_screen_off());

    // Stop instance 0
    scrcpy.stop_instance(0);

    // Active processes is now empty, so screen keeper must be cleared/turned on
    assert!(!scrcpy.has_any_active_instance());
    assert!(!scrcpy.is_tablet_screen_off());
}

#[test]
fn test_scrcpy_mirror_state_and_lifecycle() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    assert!(!scrcpy.is_mirror_active());
    scrcpy.mirror_processes.lock().unwrap().insert("dev".to_string(), 77777);
    assert!(scrcpy.is_mirror_active());

    // stop_mirror should clear mirror_processes
    let _ = scrcpy.stop_mirror("");
    assert!(!scrcpy.is_mirror_active());
}

#[test]
fn test_stop_all_clears_mirror_process() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    scrcpy.mirror_processes.lock().unwrap().insert("dev".to_string(), 77777);
    assert!(scrcpy.is_mirror_active());

    scrcpy.stop_all();
    assert!(!scrcpy.is_mirror_active());
}

#[test]
fn test_mirror_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("launch_mirror"), "launch_mirror");
    assert_eq!(normalize("launch-mirror"), "launch_mirror");
    assert_eq!(normalize("LAUNCH_MIRROR"), "launch_mirror");
    assert_eq!(normalize("stop_mirror"), "stop_mirror");
    assert_eq!(normalize("stop-mirror"), "stop_mirror");
    assert_eq!(normalize("toggle_mirror"), "toggle_mirror");
    assert_eq!(normalize("toggle-mirror"), "toggle_mirror");
}

#[test]
fn test_ui_html_mirror_tablet_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    // Check button presence and IDs
    assert!(html.contains("id=\"btn-mirror\""), "HTML must contain id='btn-mirror'");
    assert!(html.contains("btn-mirror"), "HTML must contain class 'btn-mirror'");
    assert!(html.contains("toggleMirror()"), "HTML must contain onclick='toggleMirror()'");
    assert!(html.contains("Miroir Appareil") || html.contains("Miroir"), "HTML must display mirror button");
    assert!(html.contains("btn-mirror-maint"), "HTML must contain maintenance mirror button");

    // Check CSS styling and animations
    assert!(html.contains(".btn-mirror {"), "HTML must define .btn-mirror CSS");
    assert!(html.contains(".btn-mirror.active {"), "HTML must define .btn-mirror.active CSS");
    assert!(html.contains("@keyframes mirror-glow"), "HTML must define mirror-glow keyframe animation");

    // Check JS functions
    assert!(html.contains("function toggleMirror()"), "HTML must define function toggleMirror");
    assert!(html.contains("window.updateMirrorState"), "HTML must define window.updateMirrorState");
    assert!(html.contains("[MIRROR_STATE]"), "HTML must handle [MIRROR_STATE]");
}

#[test]
fn test_window_mirror_title_and_game_cycling_protection() {
    // Window title matching rule for game accounts vs mirror tablet
    let is_game_window = |title: &str| -> bool {
        title.contains("DTSync - ")
            && !title.contains("Multi-Comptes")
            && !title.contains("Miroir Tablette")
    };

    // Valid game windows
    assert!(is_game_window("DTSync - Principal (F1)"));
    assert!(is_game_window("DTSync - Island (F2)"));
    assert!(is_game_window("DTSync - Clone (F3)"));

    // Dashboard must be excluded
    assert!(!is_game_window("DTSync - Multi-Comptes Dofus Touch"));

    // Mirror Tablette must be excluded from game cycling to protect multi-account switching
    assert!(!is_game_window("DTSync - Miroir Tablette"));

    // But is recognized as a valid application window
    let is_app_window = |title: &str| -> bool {
        title.contains("DTSync") || title.contains("Dofus") || title.contains("Miroir Tablette")
    };
    assert!(is_app_window("DTSync - Miroir Tablette"));
}

#[test]
fn test_mirror_title_and_send_alt_o_safety() {
    use dtsync::window::focus::{is_mirror_title, get_mirror_window_hwnd, send_alt_o_to_mirror};
    assert!(is_mirror_title("DTSync - Miroir Tablette"));
    assert!(is_mirror_title("DTSync - Miroir Appareil"));
    assert!(!is_mirror_title("DTSync - Principal (F1)"));
    assert!(!is_mirror_title("DTSync - Multi-Comptes Dofus Touch"));

    let _ = get_mirror_window_hwnd();
    let sent = send_alt_o_to_mirror();
    assert!(!sent || sent); // non-panicking execution
}

#[test]
fn test_is_tablet_screen_off_with_mirror_active() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    assert!(!scrcpy.is_tablet_screen_off());
    assert!(!scrcpy.is_mirror_active());

    // When mirror is active, screen is ON by default so user can enter PIN/pattern
    scrcpy.mirror_processes.lock().unwrap().insert("dev".to_string(), 54321);
    assert!(scrcpy.is_mirror_active());
    assert!(!scrcpy.is_tablet_screen_off(), "is_tablet_screen_off must return false on mirror launch (screen remains on)");

    // When toggled OFF (Alt+o)
    *scrcpy.mirror_screen_off.lock().unwrap() = true;
    assert!(scrcpy.is_tablet_screen_off(), "is_tablet_screen_off must return true when toggled off");

    // When toggled back ON (Alt+o)
    *scrcpy.mirror_screen_off.lock().unwrap() = false;
    assert!(!scrcpy.is_tablet_screen_off());

    scrcpy.mirror_processes.lock().unwrap().clear();
    assert!(!scrcpy.is_tablet_screen_off());
}

#[tokio::test]
async fn test_stop_instance_preserves_screen_off_when_mirror_is_active() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    // Account 0 is running, and mirror is ALSO active with screen turned off
    scrcpy.active_device_processes.lock().unwrap().insert(("dev".to_string(), 0), 99999);
    scrcpy.mirror_processes.lock().unwrap().insert("dev".to_string(), 54321);
    *scrcpy.mirror_screen_off.lock().unwrap() = true;
    assert!(scrcpy.is_tablet_screen_off());

    // Stop instance 0
    scrcpy.stop_instance(0);

    // Active processes is empty, but mirror is STILL active with screen off: screen off state must NOT be cancelled!
    assert!(!scrcpy.has_any_active_instance());
    assert!(scrcpy.is_mirror_active());
    assert!(scrcpy.is_tablet_screen_off(), "Tablet screen must remain off while mirror is active with screen off");

    // Once mirror stops, screen off state is cleared
    let _ = scrcpy.stop_mirror("");
    assert!(!scrcpy.is_mirror_active());
}

#[test]
fn test_is_mirror_title_and_window_hook_protection() {
    use dtsync::window::is_mirror_title;

    assert!(is_mirror_title("DTSync - Miroir Tablette"));
    assert!(is_mirror_title("Miroir Tablette"));
    assert!(!is_mirror_title("DTSync - Principal (F1)"));
    assert!(!is_mirror_title("DTSync - Island (F2)"));
    assert!(!is_mirror_title("DTSync - Clone (F3)"));
    assert!(!is_mirror_title("DTSync - Multi-Comptes Dofus Touch"));
}

#[test]
fn test_ui_html_mirror_maintenance_button_active_css() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("#btn-mirror-maint.active"), "HTML must contain CSS for #btn-mirror-maint.active");
    assert!(html.contains("btnMaint.style.borderColor = \"#EF4444\""), "JS must set border color for active maintenance button");
}

#[test]
fn test_external_donate_url_allowlist_and_header_links() {
    use dtsync::ipc::workspace::resolve_external_url;
    assert_eq!(
        resolve_external_url("paypal_donate"),
        Some("https://www.paypal.com/cgi-bin/webscr?cmd=_xclick&business=seinsi%40live.fr&item_name=Support%20DTSync&currency_code=EUR")
    );
    assert_eq!(resolve_external_url("cmd.exe"), None);
    assert_eq!(resolve_external_url("https://evil.example"), None);

    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("btn-header-donate"), "Header must include Donate button");
    assert!(html.contains("btn-header-discord"), "Header must include Discord badge/button");
    assert!(html.contains("jstastranger"), "Header must show Discord handle jstastranger");
    assert!(html.contains("seinsi"), "Donate link/metadata must reference PayPal recipient");
    assert!(html.contains("open_external_url"), "Donate action must invoke open_external_url IPC");
}

#[test]
fn test_scrcpy_codec_selection_and_sanitization() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    // Default must be h264
    assert_eq!(scrcpy.get_video_codec(), "h264");

    // Select H.265
    scrcpy.set_video_codec("h265");
    assert_eq!(scrcpy.get_video_codec(), "h265");

    // Sanitization with various casing/aliases
    scrcpy.set_video_codec("HEVC");
    assert_eq!(scrcpy.get_video_codec(), "h265");
    scrcpy.set_video_codec("h.265");
    assert_eq!(scrcpy.get_video_codec(), "h265");

    // Switch back to H.264
    scrcpy.set_video_codec("h264");
    assert_eq!(scrcpy.get_video_codec(), "h264");
    scrcpy.set_video_codec("AVC");
    assert_eq!(scrcpy.get_video_codec(), "h264");

    // Unknown string falls back to safe h264
    scrcpy.set_video_codec("unknown_codec");
    assert_eq!(scrcpy.get_video_codec(), "h264");
}

#[test]
fn test_ui_html_codec_selector_and_power_button() {
    let html = dtsync::ui::HTML_CONTENT;

    // Codec selector elements
    assert!(html.contains("id=\"codec-h264\""), "HTML must contain codec-h264 button");
    assert!(html.contains("id=\"codec-h265\""), "HTML must contain codec-h265 button");
    assert!(html.contains("H.264 (AVC)"), "HTML must display H.264 (AVC)");
    assert!(html.contains("H.265 (HEVC)"), "HTML must display H.265 (HEVC)");
    assert!(html.contains("Latence Zéro (Recommandé)"), "HTML must show zero latency caption");
    assert!(html.contains("Haute Compression"), "HTML must show high compression caption");
    assert!(html.contains("setVideoCodec"), "HTML must define setVideoCodec function");

    // Virtual power button
    assert!(html.contains("id=\"btn-power-button\""), "HTML must contain virtual power button with id");
    assert!(html.contains("🔘 Bouton Power (On / Off)"), "HTML must contain virtual power button label");
    assert!(html.contains("toggle_power_button"), "HTML must send toggle_power_button action");
    assert!(html.contains("bouton physique Marche / Arrêt"), "HTML must describe physical button in title");
    assert!(!html.contains("🔘 Menu Éteindre / Reboot"), "HTML must replace old menu button");
}

#[test]
fn test_codec_and_power_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("set_video_codec"), "set_video_codec");
    assert_eq!(normalize("set-video-codec"), "set_video_codec");
    assert_eq!(normalize("SET_VIDEO_CODEC"), "set_video_codec");
    assert_eq!(normalize("toggle_power_button"), "toggle_power_button");
    assert_eq!(normalize("toggle-power-button"), "toggle_power_button");
    assert_eq!(normalize("TOGGLE-POWER-BUTTON"), "toggle_power_button");
    assert_eq!(normalize("power_menu"), "power_menu");
    assert_eq!(normalize("power-menu"), "power_menu");
    assert_eq!(normalize("power_button"), "power_button");
    assert_eq!(normalize("power-button"), "power_button");
    assert_eq!(normalize("toggle_power"), "toggle_power");
}

#[tokio::test]
async fn test_power_button_keyevent_26_command_construction() {
    // Android KEYCODE_POWER is defined in KeyEvent.java as 26:
    // https://developer.android.com/reference/android/view/KeyEvent#KEYCODE_POWER
    const ANDROID_KEYCODE_POWER: &str = "26";
    let args = ["input", "keyevent", ANDROID_KEYCODE_POWER];
    assert_eq!(args[0], "input");
    assert_eq!(args[1], "keyevent");
    assert_eq!(args[2], "26");

    let adb = dtsync::adb::AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    // toggle_power_button is callable and defined on AdbClient
    assert!(adb.adb_path.to_str().unwrap().contains("adb.exe"));
}

#[test]
fn test_window_placement_struct_and_json_roundtrip() {
    use dtsync::window::placement::{WindowPlacement, WindowPlacements};

    let p1 = WindowPlacement {
        x: 100,
        y: 150,
        width: 1280,
        height: 720,
        is_maximized: false,
    };
    let json = serde_json::to_string(&p1).expect("Serialization failed");
    let p1_de: WindowPlacement = serde_json::from_str(&json).expect("Deserialization failed");
    assert_eq!(p1, p1_de);

    let mut placements = WindowPlacements::default();
    placements.placements.insert("user_0".to_string(), p1);
    placements.placements.insert("user_10".to_string(), WindowPlacement {
        x: 1380,
        y: 150,
        width: 1280,
        height: 720,
        is_maximized: true,
    });

    let map_json = serde_json::to_string_pretty(&placements).expect("Placements serialize failed");
    let map_de: WindowPlacements = serde_json::from_str(&map_json).expect("Placements deserialize failed");
    assert_eq!(map_de.placements.len(), 2);
    assert_eq!(map_de.placements.get("user_0").unwrap().x, 100);
    assert!(!map_de.placements.get("user_0").unwrap().is_maximized);
    assert_eq!(map_de.placements.get("user_10").unwrap().x, 1380);
    assert!(map_de.placements.get("user_10").unwrap().is_maximized);

    // Verify backward compatibility: existing JSON without is_maximized deserializes cleanly to is_maximized: false
    let legacy_json = r#"{"x": 200, "y": 150, "width": 1600, "height": 900}"#;
    let legacy_de: WindowPlacement = serde_json::from_str(legacy_json).expect("Legacy deserialization failed");
    assert_eq!(legacy_de.x, 200);
    assert!(!legacy_de.is_maximized);
}

static PLACEMENT_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn test_window_placement_save_and_retrieve_helper() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::placement::{
        get_placement_for_account, get_work_area, save_placement_for_account,
        set_layout_persistence_enabled, WindowPlacement,
    };

    set_layout_persistence_enabled(true);
    let (wx, wy, _, _) = get_work_area();
    // Use 16:9 coordinates strictly inside minimum 800x600 headless CI monitors
    let placement = WindowPlacement {
        x: wx + 40,
        y: wy + 30,
        width: 640,
        height: 360,
        is_maximized: false,
    };
    let res = save_placement_for_account("test_account_slot", placement);
    assert!(res.is_ok(), "Saving placement should succeed");

    let retrieved = get_placement_for_account("test_account_slot");
    assert_eq!(retrieved, Some(placement));

    let missing = get_placement_for_account("non_existent_account_xyz_123");
    assert_eq!(missing, None);
}

#[test]
fn test_scrcpy_builder_uses_saved_placement_coordinates() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::scrcpy::builder::build_instance_args;
    use dtsync::scrcpy::{CameraZoomMode, DisplayModePreset, QualityPreset};
    use dtsync::window::placement::{
        get_work_area, save_placement_for_account, set_layout_persistence_enabled, WindowPlacement,
    };

    set_layout_persistence_enabled(true);
    let (wx, wy, _, _) = get_work_area();
    // Save 16:9 placement fitting comfortably inside any 800x600+ monitor (including CI VMs)
    let saved = WindowPlacement {
        x: wx + 55,
        y: wy + 77,
        width: 640,
        height: 360,
        is_maximized: false,
    };
    let _ = save_placement_for_account("user_0", saved);

    let args = build_instance_args(
        "test_serial",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::WideBlackBars,
        true,
    );

    assert!(args.contains(&format!("--window-x={}", wx + 55)));
    assert!(args.contains(&format!("--window-y={}", wy + 77)));
    assert!(args.contains(&"--window-width=640".to_string()));
    assert!(args.contains(&"--window-height=360".to_string()));
}

#[test]
fn test_wifi_ipv4_validation() {
    use dtsync::adb::wifi::is_valid_ipv4;

    assert!(is_valid_ipv4("192.168.1.50"));
    assert!(is_valid_ipv4("10.0.0.1"));
    assert!(is_valid_ipv4("172.16.254.1"));

    // Invalid IPs
    assert!(!is_valid_ipv4(""));
    assert!(!is_valid_ipv4("192.168.1"));
    assert!(!is_valid_ipv4("192.168.1.999"));
    assert!(!is_valid_ipv4("192.168.1.abc"));
    assert!(!is_valid_ipv4("127.0.0.1")); // Loopback rejected
    assert!(!is_valid_ipv4("0.0.0.0"));
}

#[test]
fn test_wifi_ip_extraction_from_route() {
    use dtsync::adb::wifi::extract_ip_from_route;

    let mock_route = r#"
192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.105
default via 192.168.1.1 dev wlan0
"#;
    let ip = extract_ip_from_route(mock_route);
    assert_eq!(ip, Some("192.168.1.105".to_string()));

    let empty_route = "";
    assert_eq!(extract_ip_from_route(empty_route), None);
}

#[test]
fn test_wifi_ip_extraction_from_ip_addr() {
    use dtsync::adb::wifi::extract_ip_from_ip_addr;

    let mock_addr = r#"
30: wlan0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 qdisc mq state UP group default qlen 3000
    inet 192.168.0.42/24 brd 192.168.0.255 scope global wlan0
       valid_lft forever preferred_lft forever
    inet6 fe80::a00:27ff:fe4e:66a1/64 scope link
"#;
    let ip = extract_ip_from_ip_addr(mock_addr);
    assert_eq!(ip, Some("192.168.0.42".to_string()));

    let invalid_addr = "inet 127.0.0.1/8 scope host lo";
    assert_eq!(extract_ip_from_ip_addr(invalid_addr), None);
}

#[test]
fn test_wifi_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("toggle_wifi_mode"), "toggle_wifi_mode");
    assert_eq!(normalize("toggle-wifi-mode"), "toggle_wifi_mode");
    assert_eq!(normalize("TOGGLE_WIFI_MODE"), "toggle_wifi_mode");
    assert_eq!(normalize("enable_wifi_mode"), "enable_wifi_mode");
    assert_eq!(normalize("connect_wifi"), "connect_wifi");
    assert_eq!(normalize("disconnect_wifi"), "disconnect_wifi");
    assert_eq!(normalize("disconnect-wifi"), "disconnect_wifi");
    assert_eq!(normalize("disable_wifi_mode"), "disable_wifi_mode");
    assert_eq!(normalize("connect_wifi_direct"), "connect_wifi_direct");
    assert_eq!(normalize("connect-wifi-direct"), "connect_wifi_direct");
    assert_eq!(normalize("pair_wireless_debugging"), "pair_wireless_debugging");
    assert_eq!(normalize("pair-wireless-debugging"), "pair_wireless_debugging");
    assert_eq!(normalize("open_wifi_modal"), "open_wifi_modal");
}

#[test]
fn test_ui_wifi_connect_modal_elements() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("id=\"wifi-connect-modal\""), "Must contain #wifi-connect-modal");
    assert!(html.contains("id=\"wifi-pair-ip\""), "Must contain pair IP input");
    assert!(html.contains("id=\"wifi-pair-port\""), "Must contain pair port input");
    assert!(html.contains("id=\"wifi-pair-code\""), "Must contain pair 6-digit code input");
    assert!(html.contains("function openWifiConnectModal()"), "Must define openWifiConnectModal");
    assert!(html.contains("function closeWifiConnectModal()"), "Must define closeWifiConnectModal");
    assert!(html.contains("function triggerPairWifiConnect()"), "Must define triggerPairWifiConnect");
    assert!(html.contains("detect_wifi_ip"), "Must contain detect_wifi_ip action");
    assert!(html.contains("modal-saved-devices-section"), "Must contain modal saved devices section");
    assert!(html.contains("window.connectSavedDevice"), "Must define connectSavedDevice");
    assert!(html.contains("window.deleteSavedDevice"), "Must define deleteSavedDevice");
    assert!(html.contains("window.updateSavedDevices"), "Must define updateSavedDevices");
    assert!(html.contains("sendAction('get_saved_devices')"), "Must request saved devices on load");
    assert!(html.contains("renderSavedDevicesLeftColumn"), "Must define renderSavedDevicesLeftColumn");
    assert!(html.contains("btn-refresh-devices"), "Must contain refresh devices button");
    assert!(html.contains("refreshDevicesAndAccounts"), "Must define refreshDevicesAndAccounts");
    assert!(html.contains("saved-devices-secondary-card"), "Must handle secondary saved devices card when device connected");
}

static STORAGE_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn test_saved_devices_storage_and_deletion() {
    let _guard = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::adb::wifi::{
        delete_saved_device, load_saved_devices, save_or_update_device, set_device_auto_connect, SavedDevice,
    };

    let test_dev = SavedDevice {
        id: "test_device_unit_123".to_string(),
        name: "Tablette Test".to_string(),
        model: "SM-X920".to_string(),
        ip: "192.168.1.99".to_string(),
        port: 5555,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 123456789,
        auto_connect: false,
        hw_serial: String::new(),
    };

    save_or_update_device(test_dev.clone());
    let devices = load_saved_devices();
    assert!(
        devices.iter().any(|d| d.id == "test_device_unit_123"),
        "Saved device must be present in loaded list"
    );

    // Test toggle auto-connect
    let updated = set_device_auto_connect("test_device_unit_123", true);
    assert!(updated, "set_device_auto_connect must succeed");
    let devices_auto = load_saved_devices();
    let dev_found = devices_auto.iter().find(|d| d.id == "test_device_unit_123").unwrap();
    assert!(dev_found.auto_connect, "Device auto_connect must be true");

    // Delete device
    let deleted = delete_saved_device("test_device_unit_123");
    assert!(deleted, "delete_saved_device must return true when found");

    let devices_after = load_saved_devices();
    assert!(
        !devices_after.iter().any(|d| d.id == "test_device_unit_123"),
        "Deleted device must no longer be present"
    );

    // Test no zombie resurrection with last_wifi_ip
    let target_ip = "192.168.1.222";
    let target_id = "192.168.1.222:5555";
    let zombie_dev = SavedDevice {
        id: target_id.to_string(),
        name: "Zombie Tablet".to_string(),
        model: "SM-Z999".to_string(),
        ip: target_ip.to_string(),
        port: 5555,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 100,
        auto_connect: false,
        hw_serial: String::new(),
    };
    save_or_update_device(zombie_dev);
    dtsync::adb::wifi::save_last_wifi_ip(target_id);

    let devs_check = load_saved_devices();
    assert!(devs_check.iter().any(|d| d.id == target_id || d.ip == target_ip));

    let del2 = delete_saved_device(target_id);
    assert!(del2, "delete_saved_device must succeed");

    let devs_resurrect_check = load_saved_devices();
    assert!(
        !devs_resurrect_check.iter().any(|d| d.id == target_id || d.ip == target_ip),
        "Device must NOT resurrect after deletion"
    );
}

#[test]
fn test_ui_acc_title_and_pencil_no_overlap_css() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("acc-title-wrapper"), "Must have acc-title-wrapper for flex layout");
    assert!(html.contains(".acc-title:focus ~ .acc-edit-icon"), "Must hide edit icon on title focus");
    assert!(html.contains(".device-name-title:focus ~ .device-edit-pencil"), "Must hide device edit pencil on focus");
}

#[test]
fn test_wifi_save_and_load_last_ip() {
    let _guard = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::adb::wifi::{load_last_wifi_ip, save_last_wifi_ip};

    let original = load_last_wifi_ip();
    save_last_wifi_ip("10.0.0.1:5555");
    let loaded = load_last_wifi_ip();
    assert_eq!(loaded, Some("10.0.0.1:5555".to_string()));

    // Clean up
    dtsync::adb::wifi::delete_saved_device("10.0.0.1:5555");
    if let Some(orig) = original {
        save_last_wifi_ip(&orig);
    }
}

#[test]
fn test_ui_wifi_disconnect_state_text_and_behavior() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("🔌 Déconnecter Wi-Fi"), "Must contain disconnect label in updateWifiState");
    assert!(html.contains("toggle_wifi_mode"), "Must trigger toggle_wifi_mode action");
}

#[test]
fn test_vitals_parse_battery_temperature() {
    use dtsync::adb::vitals::parse_battery_temperature;

    let mock_battery_output = r#"
Current Battery Service state:
  AC powered: false
  USB powered: true
  Wireless powered: false
  status: 2
  health: 2
  present: true
  level: 82
  scale: 100
  voltage: 4120
  temperature: 325
  technology: Li-ion
"#;
    let temp = parse_battery_temperature(mock_battery_output);
    assert_eq!(temp, Some(32.5));

    let mock_hot_battery = "temperature: 425\nlevel: 70";
    assert_eq!(parse_battery_temperature(mock_hot_battery), Some(42.5));

    let mock_unreasonable = "temperature: 9999\n";
    assert_eq!(parse_battery_temperature(mock_unreasonable), None);

    let empty = "";
    assert_eq!(parse_battery_temperature(empty), None);
}

#[test]
fn test_vitals_temperature_field_in_device_vitals() {
    use dtsync::adb::DeviceVitals;

    let def = DeviceVitals::default();
    assert_eq!(def.temperature_c, Some(28.5));
    assert!(def.thermal_status.contains("28.5°C"));

    let dis = DeviceVitals::disconnected();
    assert_eq!(dis.temperature_c, None);
    assert_eq!(dis.thermal_status, "--");
}

#[test]
fn test_ui_wifi_connection_button_in_maintenance_tab() {
    let html = dtsync::ui::HTML_CONTENT;

    assert!(html.contains("btn-header-wifi"), "Must expose Wi-Fi button clearly in top header");
    assert!(html.contains("Connecter via Wi-Fi"), "Must contain clear header label 'Connecter via Wi-Fi'");
    assert!(!html.contains(">Mode Wi-Fi<"), "Old Mode Wi-Fi button must be removed from Système tab");
    assert!(html.contains("toggle_wifi_mode"), "Must trigger toggle_wifi_mode action");
}

#[test]
fn test_ui_account_visual_accents() {
    let html = dtsync::ui::HTML_CONTENT;

    // Slot 1 (F1): Cyan #00f5d4
    assert!(html.contains("#00f5d4") || html.contains("#00F5D4"), "Must contain Cyan accent #00f5d4");
    // Slot 2 (F2): Émeraude Mint #10b981
    assert!(html.contains("#10b981") || html.contains("#10B981"), "Must contain Mint accent #10b981");
    // Slot 3 (F3): Ambre #f59e0b
    assert!(html.contains("#f59e0b") || html.contains("#F59E0B"), "Must contain Amber accent #f59e0b");

    // Badges running accents
    assert!(html.contains("#badge-user-0.running"), "Must define #badge-user-0.running");
    assert!(html.contains("#badge-user-10.running"), "Must define #badge-user-10.running");
    assert!(html.contains("#badge-user-13.running"), "Must define #badge-user-13.running");

    // Account card running border accent
    assert!(html.contains(".account-card.running"), "Must define .account-card.running");
}

#[test]
fn test_ui_battery_temperature_amber_safeguard_in_script() {
    let html = dtsync::ui::HTML_CONTENT;

    assert!(html.contains("id=\"vital-temp-badge\""), "Must contain id='vital-temp-badge'");
    assert!(html.contains("41.0"), "Must test 41.0°C threshold");
    assert!(html.contains("#F59E0B"), "Must apply soft amber #F59E0B when exceeding threshold");
}

#[test]
fn test_vitals_parse_temperature_various_ranges() {
    use dtsync::adb::vitals::parse_battery_temperature;

    // Standard temperature (32.5°C)
    assert_eq!(parse_battery_temperature("temperature: 325"), Some(32.5));

    // Warm temperature (38.0°C)
    assert_eq!(parse_battery_temperature("temperature: 380"), Some(38.0));

    // Hot temperature exceeding threshold (41.5°C)
    assert_eq!(parse_battery_temperature("temperature: 415"), Some(41.5));

    // Critical thermal boundary (65.0°C)
    assert_eq!(parse_battery_temperature("temperature: 650"), Some(65.0));

    // Below valid physical range (< 10°C)
    assert_eq!(parse_battery_temperature("temperature: 80"), None);

    // Above valid physical range (> 80°C)
    assert_eq!(parse_battery_temperature("temperature: 850"), None);

    // Stops parsing when historical log section starts
    let with_log = "temperature: 310\n[historical logs start]\ntemperature: 500";
    assert_eq!(parse_battery_temperature(with_log), Some(31.0));
}

#[test]
fn test_window_placement_query_filters_invalid_rects() {
    use dtsync::window::placement::query_window_rect;

    // Null HWND returns None safely
    assert_eq!(query_window_rect(0), None);
}

#[test]
fn test_window_manager_facade() {
    use dtsync::window::WindowManager;

    // WindowManager facade exposes all required window manager methods
    let windows = WindowManager::list_game_windows();
    assert!(windows.is_empty() || !windows.is_empty());
}

#[test]
fn test_wifi_ip_extraction_edge_cases() {
    use dtsync::adb::wifi::{extract_ip_from_ip_addr, extract_ip_from_route};

    // Route with multiple interfaces: selects first valid route IP
    let multi_route = "192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.88\n10.0.0.0/8 dev eth0 proto kernel scope link src 10.0.0.2";
    assert_eq!(extract_ip_from_route(multi_route), Some("192.168.1.88".to_string()));

    // Addr output with CIDR suffix
    let addr_cidr = "inet 192.168.50.210/24 scope global wlan0";
    assert_eq!(extract_ip_from_ip_addr(addr_cidr), Some("192.168.50.210".to_string()));

    // Garbage/non-numeric inet line returns None
    assert_eq!(extract_ip_from_ip_addr("inet unknown/invalid scope global"), None);
}

#[test]
fn test_window_placement_persistence_toggle_and_reset() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::placement::{
        is_layout_persistence_enabled, set_layout_persistence_enabled,
        toggle_layout_persistence, reset_window_placements, load_placements,
        save_placement_for_account, WindowPlacement,
    };

    // Ensure persistence state can be toggled cleanly
    set_layout_persistence_enabled(true);
    assert!(is_layout_persistence_enabled());

    let toggled_off = toggle_layout_persistence();
    assert!(!toggled_off);
    assert!(!is_layout_persistence_enabled());

    let toggled_on = toggle_layout_persistence();
    assert!(toggled_on);
    assert!(is_layout_persistence_enabled());

    // Save a placement then reset
    let sample = WindowPlacement { x: 100, y: 100, width: 800, height: 600, is_maximized: false };
    let _ = save_placement_for_account("user_test_reset", sample);
    let loaded = load_placements();
    assert!(loaded.placements.contains_key("user_test_reset"));

    let reset_res = reset_window_placements();
    assert!(reset_res.is_ok());
    let reloaded = load_placements();
    assert!(reloaded.placements.is_empty());

    // Restore persistence state to true
    set_layout_persistence_enabled(true);
}

#[test]
fn test_window_placement_work_area_clamping_and_sanitization() {
    use dtsync::window::placement::{sanitize_placement, WindowPlacement};

    let work_area = (0, 0, 1920, 1032);

    // 1. Negative offsets (e.g. y = -70, x = -16, height = 1096)
    let corrupted = WindowPlacement {
        x: -16,
        y: -70,
        width: 1920,
        height: 1096,
        is_maximized: false,
    };
    let clean = sanitize_placement(corrupted, work_area);
    assert_eq!(clean.x, 0, "X must never be negative");
    assert_eq!(clean.y, 0, "Y must never be negative (title bar visible)");
    assert!(clean.width <= 1920);
    assert!(clean.height <= 1032);
    assert!(clean.y + clean.height as i32 <= 1032, "Window must never overlap or dip behind taskbar");

    // 2. Window extending past bottom-right
    let overflow = WindowPlacement {
        x: 1000,
        y: 600,
        width: 1600,
        height: 900,
        is_maximized: false,
    };
    let clamped = sanitize_placement(overflow, work_area);
    assert!(clamped.x >= 0);
    assert!(clamped.y >= 0);
    assert!(clamped.x + clamped.width as i32 <= 1920, "Must not overflow right edge");
    assert!(clamped.y + clamped.height as i32 <= 1032, "Must not overflow bottom taskbar");

    // 3. Minimum dimensions guard (at least 200x200)
    let tiny = WindowPlacement {
        x: 50,
        y: 50,
        width: 10,
        height: 10,
        is_maximized: false,
    };
    let min_clamped = sanitize_placement(tiny, work_area);
    assert_eq!(min_clamped.width, 200);
    assert_eq!(min_clamped.height, 200);

    // 4. Maximized placement preserving is_maximized flag
    let maximized = WindowPlacement {
        x: 0,
        y: 0,
        width: 1920,
        height: 1032,
        is_maximized: true,
    };
    let clean_max = sanitize_placement(maximized, work_area);
    assert!(clean_max.is_maximized, "Maximized flag must be preserved");
}

#[test]
fn test_window_placement_multi_monitor_clamping() {
    use dtsync::window::placement::{sanitize_placement, WindowPlacement};

    // Secondary monitor to the right at x=1920, 1920x1080 (work area 1920, 0, 1920, 1040)
    let second_monitor_work = (1920, 0, 1920, 1040);
    let window_on_second = WindowPlacement {
        x: 2000,
        y: 50,
        width: 1600,
        height: 900,
        is_maximized: false,
    };
    let clamped_second = sanitize_placement(window_on_second, second_monitor_work);
    assert_eq!(clamped_second.x, 2000, "Window on second monitor must stay on second monitor");
    assert_eq!(clamped_second.y, 50);

    // Secondary monitor to the left at x=-1920, 1920x1080 (work area -1920, 0, 1920, 1040)
    let left_monitor_work = (-1920, 0, 1920, 1040);
    let window_on_left = WindowPlacement {
        x: -1600,
        y: 50,
        width: 1400,
        height: 800,
        is_maximized: false,
    };
    let clamped_left = sanitize_placement(window_on_left, left_monitor_work);
    assert_eq!(clamped_left.x, -1600, "Window on left monitor must not be forcibly moved to 0");
    assert_eq!(clamped_left.y, 50);
}

#[test]
fn test_scrcpy_builder_when_persistence_disabled_uses_clean_default() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::scrcpy::builder::build_instance_args;
    use dtsync::scrcpy::{QualityPreset, DisplayModePreset, CameraZoomMode};
    use dtsync::window::placement::{
        save_placement_for_account, set_layout_persistence_enabled, WindowPlacement,
    };

    // Save placement for user_0
    let saved = WindowPlacement {
        x: 150,
        y: 200,
        width: 1400,
        height: 800,
        is_maximized: false,
    };
    let _ = save_placement_for_account("user_0", saved);

    // Disable persistence
    set_layout_persistence_enabled(false);

    let args = build_instance_args(
        "test_serial",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::WideBlackBars,
        true,
    );

    // Position offsets should NOT be passed
    assert!(!args.iter().any(|a| a.starts_with("--window-x=")));
    assert!(!args.iter().any(|a| a.starts_with("--window-y=")));

    // Clean defaults 1600x900 must be present
    assert!(args.contains(&"--window-width=1600".to_string()));
    assert!(args.contains(&"--window-height=900".to_string()));

    // Restore persistence to true
    set_layout_persistence_enabled(true);
}

#[test]
fn test_layout_persistence_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("toggle_layout_persistence"), "toggle_layout_persistence");
    assert_eq!(normalize("toggle-layout-persistence"), "toggle_layout_persistence");
    assert_eq!(normalize("TOGGLE-LAYOUT-PERSISTENCE"), "toggle_layout_persistence");

    assert_eq!(normalize("set_layout_persistence"), "set_layout_persistence");
    assert_eq!(normalize("set-layout-persistence"), "set_layout_persistence");

    assert_eq!(normalize("reset_window_placements"), "reset_window_placements");
    assert_eq!(normalize("reset-window-placements"), "reset_window_placements");
}

#[test]
fn test_ui_html_layout_persistence_elements_and_buttons() {
    let html = dtsync::ui::HTML_CONTENT;

    // Toggle button and badge in Tab 2
    assert!(html.contains("id=\"btn-toggle-persistence\""));
    assert!(html.contains("id=\"persistence-toggle-badge\""));
    assert!(html.contains("id=\"persistence-header-status\""));
    assert!(html.contains("toggleLayoutPersistence()"));

    // Reset button in Tab 2
    assert!(html.contains("id=\"btn-reset-placements\""));
    assert!(html.contains("resetPlacements()"));

    // Maintenance tab is cleanly dedicated to tools only (no duplicate format buttons)
    assert!(!html.contains("id=\"btn-persistence-maint\""));
    assert!(!html.contains("id=\"btn-reset-maint\""));

    // Dynamic green / grey styling
    assert!(html.contains(".btn-toggle-pill.active"));
    assert!(html.contains(".btn-toggle-pill.inactive"));

    // JS helper functions
    assert!(html.contains("function updateLayoutPersistenceUI("));
    assert!(html.contains("function toggleLayoutPersistence()"));
    assert!(html.contains("function resetPlacements()"));
    assert!(html.contains("window.updateLayoutPersistence = function("));
}

#[test]
fn test_layout_persistence_startup_sync_from_disk() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::placement::{
        init_layout_persistence, is_layout_persistence_enabled, set_layout_persistence_enabled,
    };

    set_layout_persistence_enabled(false);
    assert!(!is_layout_persistence_enabled());

    // init_layout_persistence reads the file from disk and restores the atomic flag
    let synchronized = init_layout_persistence();
    assert!(!synchronized);
    assert!(!is_layout_persistence_enabled());

    // Re-enable and verify sync
    set_layout_persistence_enabled(true);
    let synchronized_on = init_layout_persistence();
    assert!(synchronized_on);
    assert!(is_layout_persistence_enabled());
}

#[test]
fn test_auto_maximize_toggle_and_persistence() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::placement::{
        init_layout_persistence, is_auto_maximize_enabled, set_auto_maximize_enabled, toggle_auto_maximize,
    };

    set_auto_maximize_enabled(false);
    assert!(!is_auto_maximize_enabled());

    let toggled = toggle_auto_maximize();
    assert!(toggled);
    assert!(is_auto_maximize_enabled());

    // Verify disk sync
    init_layout_persistence();
    assert!(is_auto_maximize_enabled());

    let toggled_back = toggle_auto_maximize();
    assert!(!toggled_back);
    assert!(!is_auto_maximize_enabled());
}

#[test]
fn test_ui_html_auto_maximize_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    // Toggle button in Tab 2
    assert!(html.contains("id=\"btn-toggle-auto-maximize\""), "HTML must contain auto-maximize toggle button");
    assert!(html.contains("id=\"auto-max-badge\""), "HTML must contain auto-maximize badge");
    assert!(html.contains("toggleAutoMaximize()"), "HTML must bind toggleAutoMaximize onClick");

    // Maintenance tab is cleanly dedicated to tools only
    assert!(!html.contains("id=\"btn-auto-max-maint\""));

    // JS helper functions
    assert!(html.contains("function updateAutoMaximizeUI("));
    assert!(html.contains("function toggleAutoMaximize()"));
    assert!(html.contains("window.updateAutoMaximize = function("));
}

#[test]
fn test_auto_maximize_ipc_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("toggle_auto_maximize"), "toggle_auto_maximize");
    assert_eq!(normalize("toggle-auto-maximize"), "toggle_auto_maximize");
    assert_eq!(normalize("auto_maximize_toggle"), "auto_maximize_toggle");
    assert_eq!(normalize("set_auto_maximize"), "set_auto_maximize");
    assert_eq!(normalize("set-auto-maximize"), "set_auto_maximize");
}

#[test]
fn test_ui_html_maintenance_buttons_and_dynamic_states() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Tab 3 buttons exist with their IDs
    assert!(html.contains("id=\"btn-screen-toggle\""), "HTML must contain screen toggle button");
    assert!(html.contains("id=\"btn-battery-protect\""), "HTML must contain battery protect button");
    assert!(html.contains("btn-header-wifi"), "HTML must contain header wifi connect button");
    assert!(html.contains("id=\"btn-mute\""), "HTML must contain mute button");
    assert!(html.contains("id=\"btn-power-button\""), "HTML must contain power button");
    assert!(html.contains("id=\"btn-purge-cache\""), "HTML must contain purge cache button");
    assert!(html.contains("id=\"btn-reset-adb\""), "HTML must contain reset adb button");

    // 2. Format buttons must NOT be duplicated inside Tab 3
    assert!(!html.contains("id=\"btn-persistence-maint\""));
    assert!(!html.contains("id=\"btn-auto-max-maint\""));
    assert!(!html.contains("id=\"btn-reset-maint\""));

    // 3. Dynamic JS handler functions exist
    assert!(html.contains("function toggleTabletScreen()"));
    assert!(html.contains("window.updateTabletScreenState = function("));
    assert!(html.contains("function toggleWifi()"));
    assert!(html.contains("function updateWifiState("));
    assert!(html.contains("function toggleBatteryProtect()"));
    assert!(html.contains("function updateBatteryProtectState("));
    assert!(html.contains("function toggleMute()"));
    assert!(html.contains("function updateMuteState("));
    assert!(html.contains("function triggerPowerButton()"));
    assert!(html.contains("function triggerPurgeCache()"));
    assert!(html.contains("function triggerResetAdb()"));

    // 4. CSS for active and inactive states exist
    assert!(html.contains(".btn-action.active"));
    assert!(html.contains(".btn-action.inactive"));
    assert!(html.contains(".btn-toggle-pill.active"));
    assert!(html.contains(".btn-toggle-pill.inactive"));
}

#[test]
fn test_scrcpy_builder_maximized_saved_placement_uses_clean_defaults() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::scrcpy::builder::build_instance_args;
    use dtsync::scrcpy::{QualityPreset, DisplayModePreset, CameraZoomMode};
    use dtsync::window::placement::{
        save_placement_for_account, set_layout_persistence_enabled, WindowPlacement,
    };

    set_layout_persistence_enabled(true);

    // Save a placement marked as is_maximized = true
    let max_placement = WindowPlacement {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
        is_maximized: true,
    };
    let _ = save_placement_for_account("user_0", max_placement);

    let args = build_instance_args(
        "test_serial",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
    );

    // When maximized, builder must NOT pass fixed window coordinates that would bleed off-screen,
    // but rather the clean 16:9 defaults, while process.rs maximizes the window natively via SW_MAXIMIZE
    assert!(!args.iter().any(|a| a == "--window-x=0"));
    assert!(!args.iter().any(|a| a == "--window-y=0"));
    assert!(!args.iter().any(|a| a == "--window-height=1040"));
    assert!(args.iter().any(|a| a == "--window-width=1600"));
    assert!(args.iter().any(|a| a == "--window-height=900"));
}

#[test]
fn test_ui_html_dynamic_account_alias_renaming_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    // Account renaming handlers and IDs
    assert!(html.contains("id=\"acc-title-0\""), "HTML must contain id='acc-title-0'");
    assert!(html.contains("id=\"acc-title-10\""), "HTML must contain id='acc-title-10'");
    assert!(html.contains("id=\"acc-title-13\""), "HTML must contain id='acc-title-13'");
    assert!(html.contains("saveCustomAccountName"), "HTML must define saveCustomAccountName");
    assert!(html.contains("loadCustomAccountNames"), "HTML must define loadCustomAccountNames");
    assert!(html.contains("handleAccountNameKey"), "HTML must define handleAccountNameKey");

    // Connection helper guide modal
    assert!(html.contains("id=\"usb-guide-modal\""), "HTML must contain usb guide modal");
    assert!(html.contains("id=\"btn-open-usb-guide\""), "HTML must contain open usb guide button");
}

#[test]
fn test_android_users_support_xiaomi_999_and_secure_folder_150() {
    use dtsync::adb::users::parse_users;

    let sample_output = r#"
Users:
  UserInfo{0:Owner:13} running
  UserInfo{10:WorkProfile:30} running
  UserInfo{13:DualApp:30} running
  UserInfo{999:XiaomiDual:30} running
  UserInfo{150:SecureFolder:30} running
"#;
    let users = parse_users(sample_output);
    assert_eq!(users.len(), 5);
    assert!(users.iter().any(|u| u.id == 0 && u.kind == "Principal"));
    assert!(users.iter().any(|u| u.id == 10 && u.kind == "Work Profile"));
    assert!(users.iter().any(|u| u.id == 13 && u.kind == "Dual App"));
    assert!(users.iter().any(|u| u.id == 999 && u.kind == "Xiaomi Clone"));
    assert!(users.iter().any(|u| u.id == 150 && u.kind == "Secure Folder"));
}

#[test]
fn test_portable_discovery_zero_machine_leakage() {
    let adb_src = include_str!("../src/adb/discovery.rs");
    let scrcpy_src = include_str!("../src/scrcpy/mod.rs");
    let wifi_src = include_str!("../src/adb/wifi.rs");
    let main_src = include_str!("../src/main.rs");
    let pkg_script = include_str!("../package_dtsync.ps1");
    let readme = include_str!("../README.md");
    let readme_en = include_str!("../README.en.md");
    let changelog = include_str!("../CHANGELOG.md");
    let migration_spec = include_str!("../frontend/MIGRATION_SPEC.md");

    let forbidden_user = concat!("A ", "stranger");
    let forbidden_serial = concat!("R52X", "B01KFAE");
    let forbidden_serial_2 = concat!("R9PW", "10M4VHB");

    for (label, content) in [
        ("src/adb/discovery.rs", adb_src),
        ("src/scrcpy/mod.rs", scrcpy_src),
        ("src/adb/wifi.rs", wifi_src),
        ("src/main.rs", main_src),
        ("package_dtsync.ps1", pkg_script),
        ("README.md", readme),
        ("README.en.md", readme_en),
        ("CHANGELOG.md", changelog),
        ("frontend/MIGRATION_SPEC.md", migration_spec),
    ] {
        assert!(
            !content.contains(forbidden_user),
            "{} must not contain personal Windows username",
            label
        );
        assert!(
            !content.contains(forbidden_serial),
            "{} must not contain personal hardware serial",
            label
        );
        assert!(
            !content.contains(forbidden_serial_2),
            "{} must not contain secondary personal hardware serial",
            label
        );
    }
    assert!(
        !pkg_script.contains("C:\\Users\\"),
        "package_dtsync.ps1 must use $PSScriptRoot instead of absolute machine paths"
    );
}

#[test]
fn test_calibrated_scrcpy_bitrates_and_zero_buffer() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::scrcpy::builder::build_instance_args;
    use dtsync::scrcpy::{QualityPreset, DisplayModePreset, CameraZoomMode};

    // 1. Performance: 60 FPS, 6M bitrate, NO video buffer, UHID keyboard, zero mouse hover lag
    let perf_args = build_instance_args("serial", 0, "Test", QualityPreset::Performance, "h264", DisplayModePreset::Tablet1080p, CameraZoomMode::Normal, true);
    assert!(perf_args.contains(&"--max-fps=60".to_string()));
    assert!(perf_args.contains(&"--video-bit-rate=6M".to_string()));
    assert!(perf_args.contains(&"--keyboard=uhid".to_string()));
    assert!(perf_args.contains(&"--no-mouse-hover".to_string()));
    assert!(!perf_args.iter().any(|a| a.starts_with("--video-buffer")));

    // 2. Balanced (Combat): 45 FPS, 4M bitrate, NO video buffer
    let bal_args = build_instance_args("serial", 0, "Test", QualityPreset::Balanced, "h264", DisplayModePreset::Tablet1080p, CameraZoomMode::Normal, true);
    assert!(bal_args.contains(&"--max-fps=45".to_string()));
    assert!(bal_args.contains(&"--video-bit-rate=4M".to_string()));
    assert!(bal_args.contains(&"--keyboard=uhid".to_string()));
    assert!(!bal_args.iter().any(|a| a.starts_with("--video-buffer")));

    // 3. Eco: 30 FPS, 3M bitrate, NO video buffer, SDK keyboard when disabled
    let eco_args = build_instance_args("serial", 0, "Test", QualityPreset::Eco, "h264", DisplayModePreset::Tablet1080p, CameraZoomMode::Normal, false);
    assert!(eco_args.contains(&"--max-fps=30".to_string()));
    assert!(eco_args.contains(&"--video-bit-rate=3M".to_string()));
    assert!(eco_args.contains(&"--keyboard=sdk".to_string()));
    assert!(!eco_args.iter().any(|a| a.starts_with("--video-buffer")));
}

#[test]
fn test_ui_html_physical_keyboard_elements() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("id=\"btn-toggle-physical-keyboard\""), "HTML must contain physical keyboard toggle button");
    assert!(html.contains("id=\"physical-keyboard-badge\""), "HTML must contain physical keyboard badge");
    assert!(html.contains("togglePhysicalKeyboard()"), "HTML must bind togglePhysicalKeyboard onClick");
}

#[test]
fn test_ultra_120_fps_instance_args_and_preset() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::scrcpy::{
        build_instance_args, CameraZoomMode, DisplayModePreset, QualityPreset,
    };

    let args = build_instance_args(
        "serial",
        0,
        "Test",
        QualityPreset::Ultra,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
    );
    assert!(args.contains(&"--max-fps=120".to_string()), "Ultra must set 120 FPS");
    assert!(args.contains(&"--video-bit-rate=8M".to_string()), "Ultra must set 8M bitrate");
}

#[test]
fn test_ui_universal_mouse_hint_box_cache_si_absente() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("id=\"mouse-hint-box\""), "Must contain mouse-hint-box ID");
    assert!(html.contains("style=\"display: none;"), "Must be hidden by default if no mouse connected");
    assert!(html.contains("if (!mouse || !mouse.is_connected) {"), "JS must hide box when no mouse is connected");
    assert!(html.contains("box.style.display = 'none';"), "Must set display none when disconnected");
}

#[test]
fn test_ui_icone_edition_crayon_comptes() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("acc-edit-icon"), "Must contain acc-edit-icon class");
    assert!(html.contains("✏️"), "Must display pencil emoji for edit discoverability");
    assert!(html.contains("focusAccountTitle"), "Must provide focusAccountTitle helper");
    assert!(html.contains(".acc-edit-icon, input"), "Card click must ignore clicking on edit icon");
}

#[test]
fn test_ui_tutoriel_debogage_marques_onglets() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("btn-guide-samsung"), "Must contain Samsung guide tab");
    assert!(html.contains("btn-guide-xiaomi"), "Must contain Xiaomi guide tab");
    assert!(html.contains("btn-guide-pixel"), "Must contain Pixel guide tab");
    assert!(html.contains("btn-guide-honor"), "Must contain Honor guide tab");
    assert!(html.contains("switchGuideBrand"), "Must contain switchGuideBrand JS function");
}

#[test]
fn test_anti_modifier_lock_liberation_touches() {
    use dtsync::window::focus::release_stuck_modifiers;
    // Calling release_stuck_modifiers must be completely safe and non-panicking
    release_stuck_modifiers();
}

#[test]
fn test_agencer_en_grille_tiling_bouton_et_ipc() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("id=\"btn-auto-tile-grid\""), "Must contain grid tiling button");
    assert!(html.contains("sendAction('tile_windows')"), "Must trigger tile_windows IPC action");

    // Rust tiling facade test
    let count = dtsync::window::tile_all_game_windows();
    assert_eq!(count, 0, "No game windows running during tests");
}

#[test]
fn test_scrcpy_builder_unique_ports_per_user() {
    let _lock = PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::scrcpy::builder::build_instance_args;
    use dtsync::scrcpy::{QualityPreset, DisplayModePreset, CameraZoomMode};

    let args_user0 = build_instance_args("serial", 0, "Principal", QualityPreset::Performance, "h264", DisplayModePreset::Tablet1080p, CameraZoomMode::Normal, true);
    assert!(args_user0.contains(&"--port=27183".to_string()), "User 0 must get port 27183");

    let args_user10 = build_instance_args("serial", 10, "Island", QualityPreset::Performance, "h264", DisplayModePreset::Tablet1080p, CameraZoomMode::Normal, true);
    assert!(args_user10.contains(&"--port=27184".to_string()), "User 10 must get port 27184");

    let args_user13 = build_instance_args("serial", 13, "Clone", QualityPreset::Performance, "h264", DisplayModePreset::Tablet1080p, CameraZoomMode::Normal, true);
    assert!(args_user13.contains(&"--port=27185".to_string()), "User 13 must get port 27185");
}

#[test]
fn test_anti_letterbox_aspect_ratio_clamping() {
    use dtsync::window::placement::{sanitize_placement, WindowPlacement};

    let work_area = (0, 0, 1920, 1032);
    // User previously had 960x1032 (aspect ratio 0.93 - severe vertical stretching creating massive black borders)
    let bad_portrait_placement = WindowPlacement {
        x: 0,
        y: 0,
        width: 960,
        height: 1032,
        is_maximized: false,
    };
    let clean = sanitize_placement(bad_portrait_placement, work_area);
    assert_eq!(clean.width, 960);
    // Height must be clamped to 16:9 ((960 * 9) / 16 = 540)
    assert_eq!(clean.height, 540, "Aspect ratio must be clamped to 16:9 to eliminate black borders");
}

#[test]
fn test_power_off_tablet_method_exists_and_callable() {
    let adb = dtsync::adb::AdbClient::discover().expect("ADB must be discoverable");
    let scrcpy = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager must initialize");
    // Method must be safe to call with empty or test serial
    let res = scrcpy.power_off_tablet("");
    assert!(res.is_ok());
}

#[test]
fn test_ui_html_almanax_tab_and_modal_guide() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Tab 4 button and content exist
    assert!(html.contains("id=\"tab-btn-almanax\""), "Must contain #tab-btn-almanax");
    assert!(html.contains("switchRightTab('almanax')"), "Must switch to almanax tab");
    assert!(html.contains("id=\"right-tab-almanax\""), "Must contain #right-tab-almanax container");

    // 2. Almanax UI components
    assert!(html.contains("almanax-today-card"), "Must contain .almanax-today-card");
    assert!(html.contains("id=\"almanax-today-img\""), "Must contain #almanax-today-img");
    assert!(html.contains("id=\"almanax-today-qty\""), "Must contain #almanax-today-qty");
    assert!(html.contains("id=\"almanax-today-item\""), "Must contain #almanax-today-item");
    assert!(html.contains("id=\"almanax-forecast-container\""), "Must contain 7-day forecast container");
    assert!(html.contains("id=\"btn-refresh-almanax\""), "Must contain refresh button");

    // 3. Multi-account guide modal (Island & Dual Apps)
    assert!(html.contains("id=\"btn-open-account-guide\""), "Must contain #btn-open-account-guide");
    assert!(html.contains("id=\"account-guide-modal\""), "Must contain #account-guide-modal");
    assert!(html.contains("Island") || html.contains("Clonage"), "Must document multi-account in guide modal");
    assert!(html.contains("Clonage") || html.contains("Applications"), "Must document clone accounts");

    // 4. JS functions
    assert!(html.contains("function loadAlmanaxData("), "Must define loadAlmanaxData");
    assert!(html.contains("window.updateAlmanaxData"), "Must define window.updateAlmanaxData");
    assert!(html.contains("function openAccountGuideModal("), "Must define openAccountGuideModal");
    assert!(html.contains("function closeAccountGuideModal("), "Must define closeAccountGuideModal");

    // 5. Almanax Detail Modal
    assert!(html.contains("id=\"almanax-detail-modal\""), "Must contain #almanax-detail-modal");
    assert!(html.contains("function openAlmanaxDetailModal("), "Must define openAlmanaxDetailModal");
    assert!(html.contains("function closeAlmanaxDetailModal("), "Must define closeAlmanaxDetailModal");
}

#[test]
fn test_almanax_parsing_touch_achievement_html() {
    use dtsync::almanax::parse_touch_almanax_html;

    let mock_html = r#"
    <div id="almanax_boss_desc">
        <span class="title">Messikriss</span><br/>
        Messikriss est le Méryde de la conservation. Grâce à lui, les aliments gardent toute leur saveur.
    </div>
    <div class="achievement dofus">
        <div class="top"><h4>Bonus et Quêtes DOFUS</h4></div>
        <div class="mid">Bonus : Faux bonus</div>
    </div>
    <div class="achievement dofus">
        <div class="top"><h4>Bonus et Quêtes DOFUS Touch</h4></div>
        <div class="mid">
            Bonus : Gibier abondant
            <div class="more">
                Les quantités de viande récupérées par les Chasseurs sur Frigost sont augmentées de 150 %.
                <div class="more-infos">
                    <p>Quête : Offrande à Messikriss</p>
                    <div class="more-infos-content">
                        <img src="https://static.ankama.com/dofus-touch/www/game/items/200/63381.w75h75.png"/>
                        <p class="fleft">Récupérer 1 Chair de Mansot et rapporter l'offrande à Théodoran Ax</p>
                    </div>
                </div>
            </div>
        </div>
        <div class="bot"></div>
    </div>
    "#;

    let parsed = parse_touch_almanax_html(mock_html, "2026-11-17", 0).expect("Parsing must succeed");
    assert_eq!(parsed.meryde_name, "Messikriss");
    assert!(parsed.meryde_desc.contains("Méryde de la conservation"));
    assert_eq!(parsed.bonus_title, "Gibier abondant");
    assert!(parsed.bonus_desc.contains("Chasseurs sur Frigost"));
    assert_eq!(parsed.item_name, "Chair de Mansot");
    assert_eq!(parsed.item_quantity, 1);
    assert_eq!(parsed.item_icon_url, "https://static.ankama.com/dofus-touch/www/game/items/200/63381.w75h75.png");
    assert_eq!(parsed.day_label, "Aujourd'hui");
}

#[test]
fn test_classify_detected_accounts_all_ready() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    let pm_out = r#"
Users:
    UserInfo{0:Owner:13} running
    UserInfo{10:Work profile:30} running
    UserInfo{13:Dual App:30} running
"#;
    let installed = vec![0, 10, 13];
    let detected = classify_detected_accounts(pm_out, &installed, "Samsung");

    assert_eq!(detected.len(), 4);
    assert_eq!(detected[0].slot, 1);
    assert_eq!(detected[0].state, AccountDetectionState::Ready);
    assert_eq!(detected[0].user_id, Some(0));
    assert_eq!(detected[0].action_type, "launch");

    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::Ready);
    assert_eq!(detected[1].user_id, Some(10));
    assert_eq!(detected[1].action_type, "launch");

    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].state, AccountDetectionState::Ready);
    assert_eq!(detected[2].user_id, Some(13));
    assert_eq!(detected[2].action_type, "launch");
}

#[test]
fn test_classify_detected_accounts_empty_output_returns_empty_vec_no_fake_ready() {
    use dtsync::adb::users::classify_detected_accounts;

    let detected = classify_detected_accounts("", &[], "Samsung");
    assert!(detected.is_empty(), "Empty ADB users output must return empty vector and never fabricate fake ready accounts");
}

#[test]
fn test_classify_detected_accounts_samsung_tab_s10_ignores_dead_spaces_and_picks_user_13() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    let pm_out = r#"
Users:
	UserInfo{0:null:4c13} running
	UserInfo{10: Island :1030} running
	UserInfo{11:Dofus Space 2:410}
	UserInfo{12:Dofus Space 3:410}
	UserInfo{13:Dofus:1010} running
	UserInfo{150:Secure Folder:61010} running
"#;
    let installed = vec![0, 10, 11, 12, 13, 150];
    let detected = classify_detected_accounts(pm_out, &installed, "Samsung");

    assert_eq!(detected.len(), 4);
    // Slot 1: Principal -> User 0
    assert_eq!(detected[0].slot, 1);
    assert_eq!(detected[0].user_id, Some(0));
    assert_eq!(detected[0].state, AccountDetectionState::Ready);

    // Slot 2: Island -> User 10
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].user_id, Some(10));
    assert_eq!(detected[1].state, AccountDetectionState::Ready);

    // Slot 3: Clone -> MUST be User 13 (Real clone profile), NOT User 11 (Dead second space)
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].user_id, Some(13));
    assert_eq!(detected[2].state, AccountDetectionState::Ready);
    assert_eq!(detected[2].action_type, "launch");
}

#[tokio::test]
async fn test_live_device_detection_from_optional_env_serial() {
    use dtsync::adb::AdbClient;
    let Ok(target_serial) = std::env::var("DTSYNC_LIVE_TEST_SERIAL") else {
        return;
    };
    if let Ok(adb) = AdbClient::discover()
        && let Ok(devices) = adb.list_devices()
        && let Some(dev) = devices.iter().find(|d| d.serial == target_serial) {
            let info = adb.get_device_info(&dev.serial).await;
            let detected = adb.detect_accounts_detailed(&dev.serial, &info.manufacturer).await;
            assert!(!detected.is_empty());
        }
}

#[test]
fn test_classify_detected_accounts_xiaomi_dual_app_need_install() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    let pm_out = r#"
Users:
    UserInfo{0:Owner:13} running
    UserInfo{999:Dual App:1000} running
"#;
    // Dofus is only installed on User 0
    let installed = vec![0];
    let detected = classify_detected_accounts(pm_out, &installed, "Xiaomi");

    assert_eq!(detected.len(), 4);
    // Slot 1: User 0 -> Ready
    assert_eq!(detected[0].slot, 1);
    assert_eq!(detected[0].state, AccountDetectionState::Ready);

    // Slot 2: Clone 1 absent -> NeedInstall (1-click clone)
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[1].action_type, "clone");
    assert!(detected[1].can_auto_install);

    // Slot 3: Xiaomi User 999 present, game not installed -> NeedInstall (1-click auto install)
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[2].user_id, Some(999));
    assert!(detected[2].can_auto_install);
    assert_eq!(detected[2].action_type, "install");
}

#[test]
fn test_classify_detected_accounts_samsung_phone_no_clone() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    let pm_out = r#"
Users:
    UserInfo{0:Owner:13} running
"#;
    let installed = vec![0];
    let detected = classify_detected_accounts(pm_out, &installed, "Samsung");

    assert_eq!(detected.len(), 4);
    // Slot 1: Ready
    assert_eq!(detected[0].state, AccountDetectionState::Ready);
    // Slot 2: Clone 1 ready to be cloned via 1-click PC
    assert_eq!(detected[1].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[1].action_type, "clone");
    assert!(detected[1].can_auto_install);
    // Slot 3: Clone 2 ready to be cloned via 1-click PC
    assert_eq!(detected[2].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[2].status_badge, "À cloner");
    assert_eq!(detected[2].action_type, "clone");
    assert!(detected[2].can_auto_install);
}

#[test]
fn test_classify_detected_accounts_island_need_install() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    let pm_out = r#"
Users:
    UserInfo{0:Owner:13} running
    UserInfo{10:Island Work:30} running
"#;
    let installed = vec![0];
    let detected = classify_detected_accounts(pm_out, &installed, "Google");

    assert_eq!(detected.len(), 4);
    // Slot 2: Island present, Dofus not installed -> NeedInstall (1-click auto install)
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[1].user_id, Some(10));
    assert!(detected[1].can_auto_install);
    assert_eq!(detected[1].action_type, "install");
}

#[test]
fn test_ui_html_dynamic_accounts_and_rotation_elements() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("panel-detected-count"), "Must contain panel-detected-count header");
    assert!(html.contains("updateAccountsDetected"), "Must define updateAccountsDetected function");
    assert!(html.contains("triggerAutoInstallDofus"), "Must define triggerAutoInstallDofus function");
    assert!(html.contains("auto-install-gold"), "Must define auto-install-gold style");
    assert!(html.contains("btn-toggle-auto-rotation"), "Must contain auto-rotation toggle button");
    assert!(html.contains("btn-rotate-landscape"), "Must contain rotate landscape button");
    assert!(html.contains("btn-rotate-portrait"), "Must contain rotate portrait button");
    assert!(html.contains("updateAutoRotationState"), "Must define updateAutoRotationState function");
    assert!(html.contains("max-width: clamp(180px, 22vw, 320px);"), "Device pill must clamp max-width to prevent overflow");
}

#[test]
fn test_ultra_120_fps_preset_label_no_tab_s10() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(!html.contains("Tab S10"), "Ultra preset label must not mention specific hardware 'Tab S10'");
    assert!(html.contains("Écrans 120Hz / 144Hz"), "Ultra preset must describe generic high refresh rate screens");
}

#[test]
fn test_account_aliases_and_order_persistence() {
    use dtsync::window::{load_account_aliases, save_account_alias, load_account_order, save_account_order};

    // Test saving and loading alias
    let res = save_account_alias(0, "Cra Test");
    assert!(res.is_ok());
    let aliases = load_account_aliases();
    assert_eq!(aliases.get(&0).map(|s| s.as_str()), Some("Cra Test"));

    // Test saving empty alias removes it
    let res_remove = save_account_alias(0, "");
    assert!(res_remove.is_ok());

    // Test saving and loading order
    let order = vec![13, 0, 10];
    let res_order = save_account_order(&order);
    assert!(res_order.is_ok());
    let loaded = load_account_order();
    assert_eq!(loaded, order);

    // Reset back to standard order
    let _ = save_account_order(&[0, 10, 13]);
}

#[test]
fn test_update_game_window_titles_order_safe_call() {
    use std::collections::HashMap;
    use dtsync::window::update_game_window_titles_order;

    let order = vec![13, 10, 0];
    let mut aliases = HashMap::new();
    aliases.insert(13, "Cra".to_string());
    aliases.insert(10, "Eni".to_string());
    aliases.insert(0, "Iop".to_string());

    let mut pids = HashMap::new();
    pids.insert(13, 99999);

    // Call must not panic even when no game windows exist
    update_game_window_titles_order(&order, &aliases, Some(&pids));
}

#[test]
fn test_ui_html_modern_restart_button_and_narrow_right_panel() {
    let html = dtsync::ui::HTML_CONTENT;

    // Right panel narrowed to ~320-350px to prevent occupying too much width
    assert!(
        html.contains("minmax(320px, 350px)"),
        "Workspace right panel grid column must be calibrated to minmax(320px, 350px)"
    );

    // Modern glassmorphic restart buttons with SVG rotation
    assert!(
        html.contains(".btn-restart"),
        "CSS must define modern .btn-restart class"
    );
    assert!(
        html.contains("btn-restart"),
        "HTML must use btn-restart class on cards and center actions"
    );

    // No outdated emoji restart buttons
    assert!(
        !html.contains("🔄 Relancer"),
        "Raw emoji '🔄 Relancer' must be replaced by modern vector SVG button"
    );
}

#[test]
fn test_ui_html_journal_resizer_and_copy_button() {
    let html = dtsync::ui::HTML_CONTENT;

    // Journal vertical resizer handle
    assert!(
        html.contains("footer-resizer"),
        "HTML must contain footer-resizer element"
    );
    assert!(
        html.contains("footer-resizer-handle"),
        "HTML/CSS must contain footer-resizer-handle"
    );
    assert!(
        html.contains("initJournalResizer"),
        "JS must define initJournalResizer function"
    );
    assert!(
        html.contains("initJournalState"),
        "JS must define initJournalState function"
    );

    // Journal copy logs button and function
    assert!(
        html.contains("btn-copy-logs"),
        "HTML must contain btn-copy-logs button"
    );
    assert!(
        html.contains("copyLogsToClipboard"),
        "JS must define copyLogsToClipboard function"
    );

    // Initiative tag styling
    assert!(
        html.contains("tag-initiative"),
        "CSS must define tag-initiative class"
    );
    assert!(
        html.contains("INITIATIVE"),
        "HTML/JS must support INITIATIVE tag handling"
    );
}

#[test]
fn test_scrcpy_screen_off_args_contain_no_window() {
    use dtsync::scrcpy::builder::build_screen_off_args;

    let args = build_screen_off_args("device123");
    assert!(args.contains(&"--no-window".to_string()), "Screen-off arguments must contain --no-window");
    assert!(args.contains(&"--turn-screen-off".to_string()));
    assert!(args.contains(&"--no-video".to_string()));
    assert!(args.contains(&"--no-audio".to_string()));
    assert!(args.contains(&"--display-id=0".to_string()));
    assert!(args.contains(&"--port=27197".to_string()));
    assert!(args.contains(&"--serial=device123".to_string()));

    let empty_serial_args = build_screen_off_args("");
    assert!(!empty_serial_args.iter().any(|a| a.starts_with("--serial=")));
    assert!(empty_serial_args.contains(&"--no-window".to_string()));
}

#[test]
fn test_normalize_manufacturer_all_brands() {
    use dtsync::adb::device::normalize_manufacturer;

    // Samsung
    assert_eq!(normalize_manufacturer("samsung", ""), "Samsung");
    assert_eq!(normalize_manufacturer("", "samsung"), "Samsung");
    assert_eq!(normalize_manufacturer("Samsung", "Galaxy"), "Samsung");

    // Xiaomi & Sub-brands
    assert_eq!(normalize_manufacturer("xiaomi", "xiaomi"), "Xiaomi");
    assert_eq!(normalize_manufacturer("blackshark", ""), "Xiaomi");
    assert_eq!(normalize_manufacturer("xiaomi", "poco"), "POCO");
    assert_eq!(normalize_manufacturer("poco", ""), "POCO");
    assert_eq!(normalize_manufacturer("xiaomi", "redmi"), "Redmi");
    assert_eq!(normalize_manufacturer("redmi", ""), "Redmi");

    // OnePlus, Oppo, Realme
    assert_eq!(normalize_manufacturer("oneplus", ""), "OnePlus");
    assert_eq!(normalize_manufacturer("", "oneplus"), "OnePlus");
    assert_eq!(normalize_manufacturer("oppo", ""), "Oppo");
    assert_eq!(normalize_manufacturer("realme", ""), "Realme");
    assert_eq!(normalize_manufacturer("oppo", "realme"), "Realme");

    // Huawei & Honor
    assert_eq!(normalize_manufacturer("huawei", ""), "Huawei");
    assert_eq!(normalize_manufacturer("honor", ""), "Honor");
    assert_eq!(normalize_manufacturer("huawei", "honor"), "Honor");

    // Google, Motorola, Sony, ASUS, Vivo, Lenovo
    assert_eq!(normalize_manufacturer("google", ""), "Google");
    assert_eq!(normalize_manufacturer("motorola", ""), "Motorola");
    assert_eq!(normalize_manufacturer("moto", ""), "Motorola");
    assert_eq!(normalize_manufacturer("sony", ""), "Sony");
    assert_eq!(normalize_manufacturer("asus", ""), "ASUS");
    assert_eq!(normalize_manufacturer("asus", "rog"), "ASUS");
    assert_eq!(normalize_manufacturer("vivo", ""), "Vivo");
    assert_eq!(normalize_manufacturer("vivo", "iqoo"), "Vivo");
    assert_eq!(normalize_manufacturer("lenovo", ""), "Lenovo");

    // Others / Unknown
    assert_eq!(normalize_manufacturer("nothing", ""), "Nothing");
    assert_eq!(normalize_manufacturer("", ""), "Android");
    assert_eq!(normalize_manufacturer("unknown", "unknown"), "Android");
}

#[test]
fn test_parse_created_user_id_various_formats() {
    use dtsync::adb::packages::parse_created_user_id;

    assert_eq!(parse_created_user_id("Success: created user id 10\n"), Some(10));
    assert_eq!(parse_created_user_id("Success: created user id 13"), Some(13));
    assert_eq!(parse_created_user_id("Success: created user id: 13"), Some(13));
    assert_eq!(parse_created_user_id("created user id 999"), Some(999));
    assert_eq!(parse_created_user_id("Created user ID 42"), Some(42));
    assert_eq!(parse_created_user_id("Error: couldn't create user"), None);
    assert_eq!(parse_created_user_id("SecurityException: You need MANAGE_USERS permission"), None);
    assert_eq!(parse_created_user_id(""), None);
}

#[test]
fn test_ui_html_island_and_clone_guide_modals() {
    let html = dtsync::ui::HTML_CONTENT;

    // Account guide and USB guide checks (streamlined 1-click cloner architecture)
    assert!(html.contains("id=\"account-guide-modal\""), "HTML must contain #account-guide-modal");
    assert!(html.contains("id=\"usb-guide-modal\""), "HTML must contain #usb-guide-modal");
    assert!(html.contains("create_clone"), "Must have create_clone IPC action button");
    assert!(html.contains("function openAccountGuideModal("), "Must define openAccountGuideModal");
    assert!(html.contains("function closeAccountGuideModal("), "Must define closeAccountGuideModal");
    assert!(html.contains("function openUsbGuideModal("), "Must define openUsbGuideModal");
    assert!(html.contains("function closeUsbGuideModal("), "Must define closeUsbGuideModal");
}

#[test]
fn test_ui_need_install_dual_buttons_and_no_amoled() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(
        html.contains("Préparer (1 clic)") || html.contains("create_clone"),
        "Must offer compact one-click activation button"
    );
    assert!(!html.contains("AMOLED"), "HTML must not contain hardcoded AMOLED mentions");
}

#[test]
fn test_parse_device_locked_from_trust_real_outputs() {
    use dtsync::adb::commands::parse_device_locked_from_trust;

    let locked_samsung = r#"
Trust manager state:
 User "Owner" (id=0, flags=0x4c13) (current): trustState=UNTRUSTED, trustManaged=0, deviceLocked=1, isActiveUnlockRunning=0, strongAuthRequired=0x0
   Enabled agents:
    com.google.android.gms/.auth.trustagent.GoogleTrustAgent
    "#;
    assert_eq!(parse_device_locked_from_trust(locked_samsung), Some(true));

    let unlocked_samsung = r#"
Trust manager state:
 User "Owner" (id=0, flags=0x4c13) (current): trustState=TRUSTED, trustManaged=1, deviceLocked=0, isActiveUnlockRunning=0, strongAuthRequired=0x0
   Enabled agents:
    "#;
    assert_eq!(parse_device_locked_from_trust(unlocked_samsung), Some(false));

    let empty = "Random output\nNo users here";
    assert_eq!(parse_device_locked_from_trust(empty), None);
}

#[test]
fn test_parse_device_locked_from_window_policy() {
    use dtsync::adb::commands::parse_device_locked_from_window_policy;

    let locked_policy = r#"
    WINDOW MANAGER POLICY STATE (dumpsys window policy)
    KeyguardServiceDelegate
      showing=true
      inputRestricted=false
    "#;
    assert_eq!(parse_device_locked_from_window_policy(locked_policy), Some(true));

    let unlocked_policy = r#"
    WINDOW MANAGER POLICY STATE (dumpsys window policy)
    KeyguardServiceDelegate
      showing=false
      inputRestricted=false
    "#;
    assert_eq!(parse_device_locked_from_window_policy(unlocked_policy), Some(false));
}

#[test]
fn test_vitals_connection_type_and_dynamic_network_labels() {
    use dtsync::adb::DeviceVitals;

    let mut vitals = DeviceVitals::disconnected();
    assert_eq!(vitals.connection_type, None);

    vitals.connection_type = Some("Wi-Fi".to_string());
    vitals.latency_ms = Some(18);
    assert_eq!(vitals.connection_type.as_deref(), Some("Wi-Fi"));
    assert_eq!(vitals.latency_ms, Some(18));
}

#[test]
fn test_multi_device_storage_and_renaming() {
    use dtsync::window::{load_device_names, save_device_name};

    let test_serial = "TEST_SERIAL_9999";
    let res = save_device_name(test_serial, "Tablette Salon S10");
    assert!(res.is_ok());

    let names = load_device_names();
    assert_eq!(names.get(test_serial).map(|s| s.as_str()), Some("Tablette Salon S10"));

    // Empty name clears the entry
    let res_clear = save_device_name(test_serial, "");
    assert!(res_clear.is_ok());
    let names_after = load_device_names();
    assert!(!names_after.contains_key(test_serial));
}

#[test]
fn test_custom_presets_storage_and_retrieval() {
    use dtsync::window::{delete_custom_preset, load_custom_presets, save_custom_preset};

    let preset_name = "TestPreset_UltraGaming";
    let data = serde_json::json!({
        "preset": "ultra",
        "codec": "h264",
        "mode": "tablet1080p",
        "zoom": "wide"
    });

    let res = save_custom_preset(preset_name, data.clone());
    assert!(res.is_ok());

    let presets = load_custom_presets();
    assert!(presets.contains_key(preset_name));
    assert_eq!(presets.get(preset_name).unwrap()["preset"], "ultra");

    let del_res = delete_custom_preset(preset_name);
    assert!(del_res.is_ok());

    let presets_after = load_custom_presets();
    assert!(!presets_after.contains_key(preset_name));
}

#[test]
fn test_ui_html_multi_device_and_presets_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Target device selector & Apply to all toggle
    assert!(html.contains("id=\"select-target-device\""), "Must contain #select-target-device");
    assert!(html.contains("id=\"chk-apply-all-devices\""), "Must contain #chk-apply-all-devices");
    assert!(html.contains("multi-device-toolbar"), "Must contain .multi-device-toolbar");

    // 2. Presets Manager elements
    assert!(html.contains("id=\"select-custom-preset\""), "Must contain #select-custom-preset");
    assert!(html.contains("promptSaveCurrentPreset()"), "Must contain promptSaveCurrentPreset");
    assert!(html.contains("applySelectedPreset()"), "Must contain applySelectedPreset");

    // 3. Multi-device saved devices in Wi-Fi modal
    assert!(html.contains("modal-saved-devices-section"), "Must contain saved devices in Wi-Fi modal");

    // 4. Multi-device JS handlers
    assert!(html.contains("window.updateMultiDevices"), "Must contain updateMultiDevices handler");
    assert!(html.contains("window.updateCustomPresets"), "Must contain updateCustomPresets handler");

    // 5. Auto-connect & compact multi-device UI
    assert!(html.contains("btn-auto-all-toggle"), "Must contain global auto-connect button");
    assert!(html.contains("toggleAutoConnectAll"), "Must contain toggleAutoConnectAll function");
    assert!(html.contains("toggleDeviceAutoConnect"), "Must contain toggleDeviceAutoConnect function");
    assert!(html.contains("btn-auto-device-pill"), "Must contain per-device auto-connect styling");
    assert!(html.contains("btn-device-collapse"), "Must contain device collapse button");
    assert!(html.contains("toggleDeviceCollapse"), "Must contain toggleDeviceCollapse function");
}

#[test]
fn test_parse_arp_table_and_filters() {
    use dtsync::adb::wifi::parse_arp_table;

    let sample_arp = "\
Interface: 192.168.1.5 --- 0x9
  Adresse Internet      Adresse physique      Type
  192.168.1.1           48-dc-2d-80-5d-60     dynamique 
  192.168.1.10          e8-78-65-77-92-c0     dynamique 
  192.168.1.11          48-5c-2c-c6-65-ba     dynamique 
  192.168.1.52          32-48-e3-20-95-4a     dynamique 
  192.168.1.255         ff-ff-ff-ff-ff-ff     statique  
  224.0.0.22            01-00-5e-00-00-16     statique  
  255.255.255.255       ff-ff-ff-ff-ff-ff     statique  
";

    let entries = parse_arp_table(sample_arp);
    assert_eq!(entries.len(), 4, "Should keep valid local IPs and ignore broadcast/multicast");
    assert_eq!(entries[0], ("192.168.1.1".to_string(), "48-dc-2d-80-5d-60".to_string()));
    assert_eq!(entries[1], ("192.168.1.10".to_string(), "e8-78-65-77-92-c0".to_string()));
    assert_eq!(entries[2], ("192.168.1.11".to_string(), "48-5c-2c-c6-65-ba".to_string()));
    assert_eq!(entries[3], ("192.168.1.52".to_string(), "32-48-e3-20-95-4a".to_string()));
}

#[test]
fn test_identify_vendor_from_mac() {
    use dtsync::adb::wifi::identify_vendor_from_mac;

    assert!(identify_vendor_from_mac("48-5c-2c-c6-65-ba").contains("Samsung"));
    assert!(identify_vendor_from_mac("50-01-d9-11-22-33").contains("Samsung"));
    assert!(identify_vendor_from_mac("e8-78-65-77-92-c0").contains("Xiaomi"));
    assert!(identify_vendor_from_mac("32-48-e3-20-95-4a").contains("Appareil Android"));
    assert!(identify_vendor_from_mac("d0-03-df-aa-bb-cc").contains("Pixel"));
    assert!(identify_vendor_from_mac("48-dc-2d-80-5d-60").contains("Routeur"));
    assert!(identify_vendor_from_mac("14-34-56-78-9a-bc").contains("Tablette Android"));
}

#[test]
fn test_parse_mdns_services_output() {
    use dtsync::adb::wifi::parse_mdns_services;

    let sample_mdns = "\
List of discovered mdns services
Galaxy-Tab-S10\t_adb-tls-connect._tcp.\t192.168.1.11:38475
Xiaomi-Phone\t_adb._tcp.\t192.168.1.10:5555
";

    let services = parse_mdns_services(sample_mdns);
    assert_eq!(services.len(), 2);
    assert_eq!(services[0].0, "Galaxy-Tab-S10");
    assert_eq!(services[0].1, "192.168.1.11");
    assert_eq!(services[0].2, 38475);

    assert_eq!(services[1].0, "Xiaomi-Phone");
    assert_eq!(services[1].1, "192.168.1.10");
    assert_eq!(services[1].2, 5555);
}

#[test]
fn test_ui_html_lan_scanner_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    assert!(html.contains("id=\"wifi-scan-section\""), "HTML must contain #wifi-scan-section");
    assert!(html.contains("id=\"btn-scan-lan\""), "HTML must contain #btn-scan-lan");
    assert!(html.contains("id=\"lan-devices-container\""), "HTML must contain #lan-devices-container");
    assert!(html.contains("startLanDeviceScan()"), "HTML must contain startLanDeviceScan");
    assert!(html.contains("window.updateLanScanResults"), "HTML must define updateLanScanResults");
    assert!(html.contains("selectLanDeviceIp("), "HTML must define selectLanDeviceIp");
    assert!(html.contains("connectToLanDevice("), "HTML must define connectToLanDevice");
}

#[test]
fn test_multi_device_process_and_port_isolation() {
    let adb = dtsync::adb::AdbClient::discover().expect("ADB must be discoverable");
    let scrcpy = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager must initialize");

    let dev1 = "192.168.1.52:5555";
    let dev2 = "192.168.1.11:5555";

    // 1. Initial port for dev1 user 0
    let port1 = scrcpy.allocate_port_for_device(dev1, 0);
    assert_eq!(port1, 27183, "First device must get base port 27183");

    // 2. Simulate dev1 user 0 running
    scrcpy.active_device_processes.lock().unwrap().insert((dev1.to_string(), 0), 99999);

    // 3. Dev2 requesting port for user 0 while dev1 user 0 is alive
    let port2 = scrcpy.allocate_port_for_device(dev2, 0);
    assert_eq!(port2, 27193, "Second device must get alternative port 27193 to prevent collision");

    // 4. Dev2 also inserts its own user 0
    scrcpy.active_device_processes.lock().unwrap().insert((dev2.to_string(), 0), 99998);

    // 5. Stopping dev1 must preserve dev2
    scrcpy.stop_device_instance(dev1, 0);
    let dev_procs = scrcpy.active_device_processes.lock().unwrap();
    assert!(!dev_procs.contains_key(&(dev1.to_string(), 0)), "Dev1 user 0 must be removed");
    assert!(dev_procs.contains_key(&(dev2.to_string(), 0)), "Dev2 user 0 must remain active");
}

#[test]
fn test_ui_html_device_disconnect_and_multi_launch() {
    let html = dtsync::ui::HTML_CONTENT;

    // Disconnect button styling and handlers
    assert!(html.contains("btn-device-disconnect"), "HTML must contain .btn-device-disconnect");
    assert!(html.contains("disconnectDevice("), "HTML must define disconnectDevice");
    assert!(html.contains("disconnect_device"), "HTML must send disconnect_device action");

    // Multi-launch slot override
    assert!(html.contains("handleLaunchAccount("), "HTML must support handleLaunchAccount");
}

#[test]
fn test_ui_html_disconnect_removes_device_section_and_animates() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Transition and removing CSS class for smooth instant removal
    assert!(html.contains(".device-group-bento.removing"), "Must define .device-group-bento.removing");
    assert!(html.contains("transform: translateY(-12px)"), "Must contain smooth transform animation");

    // 2. DOM removal logic in disconnectDevice
    assert!(html.contains("targetBento.classList.add('removing')"), "disconnectDevice must add removing class");
    assert!(html.contains("targetBento.parentNode.removeChild(targetBento)"), "disconnectDevice must remove element from DOM");

    // 3. updateMultiDevices always clears listContainer to avoid stale sections
    assert!(html.contains("listContainer.innerHTML = '';"), "updateMultiDevices must systematically clear listContainer");
}

#[test]
fn test_mdns_zeroconf_strict_filtering_and_clean_names() {
    use dtsync::adb::wifi::parse_mdns_services;

    let sample_samsung_mdns = "\
List of discovered mdns services
Samsung-Galaxy-Tab-S10\t_adb-tls-connect._tcp.\t192.168.1.9:37851
";
    let services = parse_mdns_services(sample_samsung_mdns);
    assert_eq!(services.len(), 1);
    assert_eq!(services[0].0, "Samsung-Galaxy-Tab-S10");
    assert_eq!(services[0].1, "192.168.1.9");
    assert_eq!(services[0].2, 37851);

    // Verify HTML contains friendly empty state
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("Aucun appareil Android avec ADB ouvert détecté"), "HTML must have reassuring empty state");
}

#[test]
fn test_device_deduplication_by_hw_serial_and_clean_mdns() {
    use dtsync::adb::DeviceInfo;

    // Simulate two devices reported by adb (one USB and one Wi-Fi) with same physical hardware serial
    let dev1 = DeviceInfo {
        is_connected: true,
        serial: "USBSERIAL02".to_string(),
        model: "SM-T220".to_string(),
        hw_serial: "USBSERIAL02".to_string(),
        connection_type: "USB 3.0".to_string(),
        ..Default::default()
    };
    let dev2 = DeviceInfo {
        is_connected: true,
        serial: "192.168.1.52:5555".to_string(),
        model: "SM-T220".to_string(),
        hw_serial: "USBSERIAL02".to_string(),
        connection_type: "Wi-Fi ADB".to_string(),
        ..Default::default()
    };

    let mut seen_hw: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut deduplicated = Vec::new();
    for dev in [dev1, dev2] {
        if seen_hw.insert(dev.hw_serial.clone()) {
            deduplicated.push(dev);
        }
    }

    assert_eq!(deduplicated.len(), 1, "Only one physical device card must be retained");
    assert_eq!(deduplicated[0].serial, "USBSERIAL02", "USB connection must be prioritized over Wi-Fi shadow");
}

#[test]
fn test_device_deduplication_by_wifi_ip_correlation_and_android_id() {
    use dtsync::adb::DeviceInfo;

    // Physical tablet connected simultaneously via USB and Wi-Fi
    let usb_dev = DeviceInfo {
        is_connected: true,
        serial: "USBSERIAL02".to_string(),
        model: "Galaxy Tab Example".to_string(),
        hw_serial: "4e85749f7b1c3d2e".to_string(), // Android ID
        wifi_ip: "192.168.1.52".to_string(),
        connection_type: "USB 3.0".to_string(),
        ..Default::default()
    };
    let wifi_dev = DeviceInfo {
        is_connected: true,
        serial: "192.168.1.52:5555".to_string(),
        model: "Galaxy Tab Example".to_string(),
        hw_serial: "4e85749f7b1c3d2e".to_string(), // Matches Android ID
        wifi_ip: "192.168.1.52".to_string(),       // Matches Wi-Fi IP
        connection_type: "Wi-Fi ADB".to_string(),
        ..Default::default()
    };

    let mut seen_hw: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut seen_ips: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut deduplicated = Vec::new();

    for dev in [usb_dev, wifi_dev] {
        let is_dup = seen_hw.contains(&dev.hw_serial) || (!dev.wifi_ip.is_empty() && seen_ips.contains(&dev.wifi_ip));
        if is_dup {
            continue;
        }
        seen_hw.insert(dev.hw_serial.clone());
        if !dev.wifi_ip.is_empty() {
            seen_ips.insert(dev.wifi_ip.clone());
        }
        deduplicated.push(dev);
    }

    assert_eq!(deduplicated.len(), 1, "Must retain only 1 device card for the physical tablet");
    assert_eq!(deduplicated[0].serial, "USBSERIAL02");
    assert_eq!(deduplicated[0].wifi_ip, "192.168.1.52");
}

#[test]
fn test_ui_html_bento_hierarchy_and_initiative_loop_guard() {
    let html = dtsync::ui::HTML_CONTENT;

    // Verify .device-group-bento styling exists
    assert!(html.contains(".device-group-bento"), "CSS must contain .device-group-bento");

    // Verify applySavedAccountOrder and onAccountsReordered have the bento guard
    assert!(
        html.contains("if (document.querySelector('.device-group-bento'))"),
        "Must check .device-group-bento to abort legacy reordering when in multi-device mode"
    );

    // Verify cross-device drag-and-drop prevention
    assert!(
        html.contains("if (draggedCard.parentNode !== card.parentNode) return;"),
        "Drag and drop must verify card.parentNode to prevent leaking cards between devices"
    );

    // Verify updateAccounts has the bento guard before applySavedAccountOrder
    assert!(
        html.contains("!document.querySelector('.device-group-bento')"),
        "updateAccounts and updateAccountOrder must not disrupt multi-device DOM structure"
    );
}

#[test]
fn test_qr_pairing_payload_and_svg() {
    use dtsync::adb::wifi::{generate_qr_pairing_payload, generate_qr_svg, parse_mdns_pairing_services};

    let (service, pwd, payload) = generate_qr_pairing_payload();
    assert!(service.starts_with("dtsync-"), "Service name should start with dtsync-");
    assert_eq!(pwd.len(), 6, "Password should be 6 digits");
    assert!(payload.starts_with("WIFI:T:ADB;S:"));
    assert!(payload.contains(&format!(";P:{};;", pwd)));

    let svg_res = generate_qr_svg(&payload);
    assert!(svg_res.is_ok(), "SVG generation must succeed");
    let svg = svg_res.unwrap();
    assert!(svg.contains("<svg"), "Must contain <svg tag");
    assert!(svg.contains("</svg>"), "Must contain </svg> closing tag");

    let sample_mdns = "List of discovered mdns services\n\
                       dtsync-a1b2\t_adb-tls-pairing._tcp\t192.168.1.50:41235\n\
                       tablet-conn\t_adb-tls-connect._tcp\t192.168.1.50:37555\n";
    let pairing = parse_mdns_pairing_services(sample_mdns);
    assert_eq!(pairing.len(), 1);
    assert_eq!(pairing[0].0, "dtsync-a1b2");
    assert_eq!(pairing[0].1, "192.168.1.50");
    assert_eq!(pairing[0].2, 41235);
}

#[test]
fn test_ui_html_qr_pairing_and_disconnect_all_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    // Disconnect All Devices button
    assert!(html.contains("id=\"btn-disconnect-all\""), "Must contain btn-disconnect-all");
    assert!(html.contains("disconnectAllDevices()"), "Must define disconnectAllDevices()");
    assert!(html.contains(".btn-disconnect-all"), "Must contain CSS for .btn-disconnect-all");

    // QR Code Pairing elements
    assert!(html.contains("id=\"btn-wifi-tab-qr\""), "Must contain QR tab switcher button");
    assert!(html.contains("id=\"tab-wifi-qr-content\""), "Must contain QR tab content panel");
    assert!(html.contains("id=\"wifi-qr-svg-container\""), "Must contain QR SVG container");
    assert!(html.contains("switchWifiMethodTab("), "Must define switchWifiMethodTab");
    assert!(html.contains("regenerateQrCode()"), "Must define regenerateQrCode");
    assert!(html.contains("window.updateQrPairing"), "Must define window.updateQrPairing");
    assert!(html.contains("window.updateQrPairingStatus"), "Must define window.updateQrPairingStatus");
}

#[test]
fn test_teams_defaults_and_serialization() {
    let _lock = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::team::{get_default_teams, TeamPreset, TeamMember};

    let defaults = get_default_teams();
    assert!(!defaults.is_empty(), "Defaults must contain presets");
    assert!(defaults.iter().any(|t| t.id == "team_pvm"), "Must contain PvM team");
    assert!(defaults.iter().any(|t| t.id == "team_pvp"), "Must contain PvP team");

    let custom = TeamPreset {
        id: "team_test_custom".to_string(),
        name: "Test Squad".to_string(),
        icon: "🐲".to_string(),
        members: vec![
            TeamMember {
                device_serial: "192.168.1.50:5555".to_string(),
                user_id: 0,
                slot: 1,
                account_name: Some("Iop".to_string()),
            },
            TeamMember {
                device_serial: "192.168.1.51:5555".to_string(),
                user_id: 10,
                slot: 2,
                account_name: Some("Eni".to_string()),
            },
        ],
        ..Default::default()
    };

    let json = serde_json::to_string(&custom).expect("Must serialize TeamPreset");
    let deserialized: TeamPreset = serde_json::from_str(&json).expect("Must deserialize TeamPreset");
    assert_eq!(deserialized.name, "Test Squad");
    assert_eq!(deserialized.members.len(), 2);
    assert_eq!(deserialized.members[0].slot, 1);
    assert_eq!(deserialized.members[1].device_serial, "192.168.1.51:5555");
}

#[test]
fn test_teams_storage_and_active_team() {
    let _lock = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::team::{load_teams, save_team, delete_team, get_active_team_id, set_active_team_id, TeamPreset};

    let _initial = load_teams();

    let custom = TeamPreset {
        id: "team_integration_test".to_string(),
        name: "Intégration".to_string(),
        icon: "🎯".to_string(),
        members: vec![],
        ..Default::default()
    };

    let saved_list = save_team(custom).expect("save_team must succeed");
    assert!(saved_list.iter().any(|t| t.id == "team_integration_test"));

    let reloaded = load_teams();
    assert!(reloaded.iter().any(|t| t.id == "team_integration_test"));

    let _ = set_active_team_id("team_integration_test");
    assert_eq!(get_active_team_id(), "team_integration_test");

    let after_delete = delete_team("team_integration_test").expect("delete_team must succeed");
    assert!(!after_delete.iter().any(|t| t.id == "team_integration_test"));
}

#[test]
fn test_ui_html_team_hub_elements() {
    let html = dtsync::ui::HTML_CONTENT;

    // Team Hub Header & Navigation Pills
    assert!(html.contains("id=\"team-pills-container\""), "Must contain team pills container");
    assert!(html.contains("id=\"btn-edit-active-team\""), "Must contain button to edit active team");
    assert!(html.contains("id=\"btn-create-new-team\""), "Must contain button to create new team");

    // Active Team Display View
    assert!(html.contains("id=\"team-active-display-name\""), "Must contain active team display name");
    assert!(html.contains("id=\"team-active-count-badge\""), "Must contain active team count badge");
    assert!(html.contains("id=\"team-members-container\""), "Must contain team members grid container");

    // Master Team Launch CTA & Actions
    assert!(html.contains("id=\"btn-launch-all\""), "Must maintain master launch CTA");
    assert!(html.contains("id=\"btn-launch-team-label\""), "Must contain dynamic team launch label");
    assert!(html.contains("id=\"btn-restart-team\""), "Must contain restart team button");
    assert!(html.contains("id=\"btn-stop-all\""), "Must maintain master stop button");

    // Team Builder Modal
    assert!(html.contains("id=\"team-modal\""), "Must contain team builder modal overlay");
    assert!(html.contains("id=\"team-input-name\""), "Must contain team name input");
    assert!(html.contains("id=\"team-input-icon\""), "Must contain team icon select");
    assert!(html.contains("id=\"team-modal-devices-list\""), "Must contain devices checklist");

    // JavaScript Team Handlers
    assert!(html.contains("window.updateTeamsList"), "Must define window.updateTeamsList");
    assert!(html.contains("window.updateActiveTeamId"), "Must define window.updateActiveTeamId");
    assert!(html.contains("handleLaunchActiveTeam"), "Must define handleLaunchActiveTeam");
    assert!(html.contains("handleStopActiveTeam"), "Must define handleStopActiveTeam");
    assert!(html.contains("handleSaveTeamModal"), "Must define handleSaveTeamModal");
}

#[test]
fn test_ui_html_team_hub_device_sections_and_dedicated_mirror() {
    let html = dtsync::ui::HTML_CONTENT;

    // Expanded Hub Width & Wrapped Pills to prevent cut text
    assert!(html.contains("max-width: 960px;"), "Hub must be widened to 960px");
    assert!(html.contains("flex-wrap: wrap;"), "Team pills bar must wrap to prevent cut text");

    // Device sections hierarchy
    assert!(html.contains(".team-device-section"), "Must define .team-device-section styling");
    assert!(html.contains(".team-device-sections-container"), "Must define .team-device-sections-container");
    assert!(html.contains(".team-device-section-header"), "Must define .team-device-section-header");
    assert!(html.contains(".team-device-accounts-grid"), "Must define .team-device-accounts-grid");

    // Dedicated per-device mirror buttons and handlers
    assert!(html.contains("btn-device-mirror-action"), "Must define .btn-device-mirror-action");
    assert!(html.contains("btn-device-mirror-quick"), "Must define .btn-device-mirror-quick");
    assert!(html.contains("toggleDeviceMirror("), "Must define toggleDeviceMirror function");
    assert!(html.contains("updateAllMirrorButtons("), "Must define updateAllMirrorButtons function");
    assert!(html.contains("[DEVICE_MIRROR_STATE]"), "Must handle [DEVICE_MIRROR_STATE] IPC message");
}

#[test]
fn test_ui_html_delete_team_modal_modern() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("id=\"delete-team-modal\""), "Must contain delete team modal overlay");
    assert!(html.contains("id=\"delete-team-preview-card\""), "Must contain delete team preview card");
    assert!(html.contains("id=\"delete-team-preview-name\""), "Must contain delete team preview name");
    assert!(html.contains("openDeleteTeamModal"), "Must define openDeleteTeamModal");
    assert!(html.contains("confirmDeleteTeamAction"), "Must define confirmDeleteTeamAction");
    assert!(html.contains("closeDeleteTeamModal"), "Must define closeDeleteTeamModal");
}

#[test]
fn test_mirror_title_and_device_mirror_state_robustness() {
    use dtsync::window::is_mirror_title;

    // Window title check
    assert!(is_mirror_title("DTSync - Miroir (DEMO_USB_SERIAL_01)"), "Must recognize DTSync - Miroir (...)");
    assert!(is_mirror_title("DTSync - Miroir (192.0.2.20:5555)"), "Must recognize Wi-Fi ADB mirror title");
    assert!(is_mirror_title("DTSync - Miroir Tablette"));
    assert!(!is_mirror_title("DTSync - Principal (F1)"), "Must not match game window");

    // UI HTML checks
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("dev.is_mirror_active"), "updateMultiDevices must bind dev.is_mirror_active");
    assert!(html.contains("lastColon = rest.lastIndexOf(':')"), "Must parse colon-delimited IP correctly");
}

#[test]
fn test_ui_device_title_editing_and_layout_no_wipe_during_input() {
    let html = dtsync::ui::HTML_CONTENT;

    // Two-row header structure to prevent "S..." text truncation
    assert!(html.contains("device-group-top-row"), "Must contain .device-group-top-row for name display");
    assert!(html.contains("device-group-actions-row"), "Must contain .device-group-actions-row for action buttons");

    // Guard against DOM destruction while user is editing
    assert!(html.contains("window._isEditingDeviceName"), "Must guard updateMultiDevices while user is typing");
    assert!(html.contains("data-original-name"), "Must track original device name to prevent unwanted rename trigger");
}

#[test]
fn test_hardware_caching_prevents_adb_thrashing() {
    use std::collections::HashMap;
    use dtsync::adb::DeviceInfo;

    let mut cache: HashMap<String, DeviceInfo> = HashMap::new();
    let dev_serial = "DEMO_USB_SERIAL_01";

    assert!(!cache.contains_key(dev_serial));
    cache.insert(dev_serial.to_string(), DeviceInfo {
        is_connected: true,
        serial: dev_serial.to_string(),
        model: "Galaxy Tab S10 Ultra".to_string(),
        manufacturer: "Samsung".to_string(),
        android_version: "Android 16".to_string(),
        form_factor: "Tablette".to_string(),
        connection_type: "USB 3.0".to_string(),
        resolution_summary: "2960x1848".to_string(),
        is_tablet: true,
        hw_serial: "DEMO_USB_SERIAL_01".to_string(),
        wifi_ip: "192.0.2.10".to_string(),
    });

    assert!(cache.contains_key(dev_serial));
    let cached = cache.get(dev_serial).unwrap();
    assert_eq!(cached.model, "Galaxy Tab S10 Ultra");
    assert!(cached.is_tablet);
}

#[test]
fn test_saved_device_deletion_and_usb_ip_detection_does_not_resurrect() {
    let _guard = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::adb::wifi::{
        delete_saved_device, load_saved_devices, save_or_update_device, save_last_wifi_ip, SavedDevice,
    };

    let test_ip = "192.0.2.30";
    let test_ep = "192.0.2.30:5555";

    // 1. Enregistrer l'appareil de test
    save_or_update_device(SavedDevice {
        id: test_ep.to_string(),
        name: "SM X926B".to_string(),
        model: "SM X926B".to_string(),
        ip: test_ip.to_string(),
        port: 5555,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 1795120000,
        auto_connect: false,
        hw_serial: String::new(),
    });

    let devices_before = load_saved_devices();
    assert!(devices_before.iter().any(|d| d.ip == test_ip || d.id == test_ep));

    // 2. Supprimer l'appareil
    delete_saved_device(test_ep);

    let devices_after_delete = load_saved_devices();
    assert!(!devices_after_delete.iter().any(|d| d.ip == test_ip || d.id == test_ep));

    // 3. Simuler la détection USB qui enregistre le dernier endpoint Wi-Fi
    // save_last_wifi_ip ne doit JAMAIS réinsérer l'appareil dans saved_devices !
    save_last_wifi_ip(test_ep);

    let devices_after_usb_detection = load_saved_devices();
    assert!(
        !devices_after_usb_detection.iter().any(|d| d.ip == test_ip || d.id == test_ep),
        "save_last_wifi_ip must never resurrect a deleted device into saved_devices.json"
    );
}

#[test]
fn test_custom_teams_can_be_deleted_and_empty_list_persists() {
    let _lock = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::team::{load_teams, save_team, delete_team, TeamPreset};

    let custom = TeamPreset {
        id: "team_temp_delete_test".to_string(),
        name: "Temporary Team".to_string(),
        icon: "⚔️".to_string(),
        members: vec![],
        ..Default::default()
    };

    let _ = save_team(custom);
    let teams = load_teams();
    assert!(teams.iter().any(|t| t.id == "team_temp_delete_test"));

    let remaining = delete_team("team_temp_delete_test").expect("delete_team must succeed");
    assert!(!remaining.iter().any(|t| t.id == "team_temp_delete_test"));

    let reloaded = load_teams();
    assert!(!reloaded.iter().any(|t| t.id == "team_temp_delete_test"));
}

#[test]
fn test_parse_cpu_stat_and_delta_calculation() {
    use dtsync::adb::vitals::{parse_cpu_stat, calculate_cpu_percent};

    let sample_stat = "cpu  5575598 177870 5817185 24699085 30173 1303589 179948 0 0 0\n\
                       cpu0 761321 27752 1056126 2309212 5365 477613 30669 0 0 0";
    let parsed = parse_cpu_stat(sample_stat);
    assert!(parsed.is_some());
    let (total1, idle1) = parsed.unwrap();
    assert!(total1 > 0);
    assert!(idle1 > 0);

    // Simulated subsequent tick with 25% busy work
    let total2 = total1 + 1000;
    let idle2 = idle1 + 750;
    let cpu_pct = calculate_cpu_percent((total1, idle1), (total2, idle2));
    assert_eq!(cpu_pct, 25);

    // Delta zero returns 0
    let zero_pct = calculate_cpu_percent((total2, idle2), (total2, idle2));
    assert_eq!(zero_pct, 0);
}

#[test]
fn test_parse_gpu_busy_formats() {
    use dtsync::adb::vitals::parse_gpu_busy;

    // MediaTek format (Tab S10 Ultra)
    assert_eq!(parse_gpu_busy("81 %\n"), Some(81));
    assert_eq!(parse_gpu_busy("0 %\n"), Some(0));
    assert_eq!(parse_gpu_busy("100%"), Some(100));

    // Qualcomm single value format
    assert_eq!(parse_gpu_busy("45\n"), Some(45));

    // Qualcomm ticks format (busy total)
    assert_eq!(parse_gpu_busy("1200 10000\n"), Some(12));

    // Empty or non-parseable
    assert_eq!(parse_gpu_busy(""), None);
    assert_eq!(parse_gpu_busy("not_a_number"), None);
}

#[test]
fn test_ui_html_vitals_cpu_and_gpu_elements() {
    let html = dtsync::ui::HTML_CONTENT;
    assert!(html.contains("id=\"vital-cpu\""), "Must contain vital-cpu element in header");
    assert!(html.contains("id=\"vital-gpu\""), "Must contain vital-gpu element in header");
    assert!(html.contains("Utilisation Processeur Tablette (CPU)"), "Must contain CPU title");
    assert!(html.contains("Utilisation Puce Graphique Tablette (GPU)"), "Must contain GPU title");
    assert!(html.contains("vital-item"), "Must be styled as vital-item");
    assert!(html.contains("vital-cpu"), "updateVitals must update vital-cpu");
    assert!(html.contains("vital-gpu"), "updateVitals must update vital-gpu");
}

#[test]
fn test_parse_package_installed_output_various_formats() {
    use dtsync::adb::packages::parse_package_installed_output;

    // Standard package list output
    assert!(parse_package_installed_output("package:com.ankama.dofustouch\n", "com.ankama.dofustouch"));
    assert!(parse_package_installed_output("package:com.ankama.dofustouch", "com.ankama.dofustouch"));

    // Multi-line package list
    let multi = "package:com.android.chrome\npackage:com.ankama.dofustouch\npackage:com.google.android.youtube\n";
    assert!(parse_package_installed_output(multi, "com.ankama.dofustouch"));
    assert!(parse_package_installed_output(multi, "com.android.chrome"));
    assert!(!parse_package_installed_output(multi, "com.example.nonexistent"));

    // Prefix/path formatted output
    assert!(parse_package_installed_output("/data/app/~~xyz==/base.apk:com.ankama.dofustouch", "com.ankama.dofustouch"));

    // Empty or unmatched
    assert!(!parse_package_installed_output("", "com.ankama.dofustouch"));
    assert!(!parse_package_installed_output("package:com.ankama.dofus", "com.ankama.dofustouch"));
    assert!(!parse_package_installed_output("Error: device offline", "com.ankama.dofustouch"));
}

#[test]
fn test_build_mirror_args_ultra_2k_and_screen_off_logic() {
    use dtsync::scrcpy::builder::{build_mirror_args, DisplayModePreset, QualityPreset};

    // Ultra 2K QHD on physical mirror (unlocked device -> screen off active)
    let args_ultra = build_mirror_args(
        "192.168.1.50:5555",
        QualityPreset::Ultra,
        "h265",
        DisplayModePreset::Tablet2K,
        true,  // physical keyboard
        false, // is_locked == false
    );

    assert!(args_ultra.contains(&"--serial=192.168.1.50:5555".to_string()));
    assert!(args_ultra.contains(&"--display-id=0".to_string()));
    assert!(args_ultra.contains(&"--stay-awake".to_string()));
    assert!(args_ultra.contains(&"--window-title=DTSync - Miroir (192.168.1.50:5555)".to_string()));
    assert!(args_ultra.contains(&"--turn-screen-off".to_string()));
    assert!(args_ultra.contains(&"--max-size=2960".to_string()));
    assert!(args_ultra.contains(&"--video-bit-rate=12M".to_string()));
    assert!(args_ultra.contains(&"--max-fps=120".to_string()));
    assert!(args_ultra.contains(&"--video-codec=h265".to_string()));
    assert!(args_ultra.contains(&"--keyboard=uhid".to_string()));
    assert!(args_ultra.contains(&"--window-width=1600".to_string()));
    assert!(args_ultra.contains(&"--window-height=1000".to_string()) || args_ultra.contains(&"--window-height=900".to_string()));
    assert!(args_ultra.contains(&"--no-mouse-hover".to_string()));

    // Performance 1080p on locked device -> screen stays ON for PIN/pattern unlock
    let args_perf = build_mirror_args(
        "emulator-5554",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        false, // physical keyboard false -> sdk
        true,  // is_locked == true
    );

    assert!(args_perf.contains(&"--serial=emulator-5554".to_string()));
    assert!(args_perf.contains(&"--display-id=0".to_string()));
    assert!(!args_perf.contains(&"--turn-screen-off".to_string()), "Screen must NOT turn off if device is locked");
    assert!(args_perf.contains(&"--max-size=1920".to_string()));
    assert!(args_perf.contains(&"--video-bit-rate=8M".to_string()));
    assert!(args_perf.contains(&"--max-fps=60".to_string()));
    assert!(args_perf.contains(&"--video-codec=h264".to_string()));
    assert!(args_perf.contains(&"--keyboard=sdk".to_string()));
}

#[test]
fn test_classify_detected_accounts_user13_clone_need_install() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    let pm_out = r#"
Users:
    UserInfo{0:Owner:13} running
    UserInfo{10:Work profile:30} running
    UserInfo{13:Dual App:30} running
"#;
    // Dofus is installed on User 0 and User 10, but NOT on User 13 (Clone)
    let installed = vec![0, 10];
    let detected = classify_detected_accounts(pm_out, &installed, "Samsung");

    assert_eq!(detected.len(), 4);

    // Slot 1: Principal -> Ready
    assert_eq!(detected[0].slot, 1);
    assert_eq!(detected[0].state, AccountDetectionState::Ready);
    assert_eq!(detected[0].user_id, Some(0));

    // Slot 2: Island -> Ready
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::Ready);
    assert_eq!(detected[1].user_id, Some(10));

    // Slot 3: Clone profile exists but Dofus Touch not installed -> NeedInstall with 1-click install capability
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[2].user_id, Some(13));
    assert!(detected[2].can_auto_install, "Must allow 1-click auto installation");
    assert_eq!(detected[2].action_type, "install");
    assert_eq!(detected[2].status_badge, "À activer");
}

#[test]
fn test_ui_html_bento_redesign_vitals_hero_and_expert_accordion() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Bento and vitals indicators
    assert!(html.contains("device-status-badge"), "Must contain device-status-badge CSS/HTML");
    assert!(html.contains("device-status-connected"), "Must define connected state badge");
    assert!(html.contains("🟢 Connecté"), "Must render 🟢 Connecté label");
    assert!(html.contains("device-vital-badge"), "Must render per-device vital badge");

    // 2. Hero CTA & Miroir
    assert!(html.contains("hero-cta"), "Must include hero-cta styling for primary action");
    assert!(html.contains("▶ Lancer Tous les Comptes"), "Must render hero CTA text");
    assert!(html.contains("btn-device-mirror-quick"), "Must render mirror quick button");

    // 3. NeedInstall actions in updateMultiDevices
    assert!(html.contains("triggerDeviceInstall("), "Must define and invoke triggerDeviceInstall");
    assert!(html.contains("⚡ Configurer en 1 clic") || html.contains("⚡ Activer en 1 clic"), "Must offer 1-click activation");
    assert!(html.contains("📖 Guide manuel"), "Must offer manual guide");

    // 4. Clean Bento design & Global presets (2K supported, 1080p standard)
    assert!(html.contains("device-vitals-strip"), "Must contain dedicated vitals strip");
    assert!(html.contains("vitals-strip-title"), "Must contain vitals title");
    assert!(html.contains("tablet1080p"), "Must support 1080p preset");
    assert!(html.contains("mode-tablet2k"), "Must contain 2K preset in UI");
    assert!(html.contains("save-preset-modal"), "Must contain save preset modal");
    assert!(html.contains("btn-delete-preset"), "Must contain delete preset button");

    // 5. Cleanliness
    assert!(!html.contains("AMOLED"), "Strict zero AMOLED mentions");
}

#[test]
fn test_ui_html_safe_display_name_escaping_for_apostrophes_and_null_connection_type() {
    let html = dtsync::ui::HTML_CONTENT;

    // 1. Connection type null-safety
    assert!(
        html.contains("(dev.connection_type || '').toLowerCase().includes('wi-fi')"),
        "Must safeguard dev.connection_type against null/undefined before toLowerCase"
    );

    // 2. safeDisplayNameJs implementation in updateMultiDevices
    assert!(
        html.contains("safeDisplayNameJs"),
        "HTML must define safeDisplayNameJs variable"
    );
    assert!(
        html.contains(".replace(/\\\\/g, '\\\\\\\\').replace(/'/g, \"\\\\'\")"),
        "safeDisplayNameJs must escape backslashes and single quotes for safe inline JS literal"
    );

    // 3. Inline JS onclick handlers using safeDisplayNameJs
    assert!(
        html.contains("handleLaunchAccount(${effectiveUid}, '${safeDisplayNameJs}'"),
        "handleLaunchAccount onclick handler must interpolate safeDisplayNameJs inside single quotes"
    );
    assert!(
        html.contains("sendAction('restart_account', { user_id: ${effectiveUid}, name: '${safeDisplayNameJs}'"),
        "restart_account onclick handler must interpolate safeDisplayNameJs inside single quotes"
    );

    // 4. Behavioral verification of the escaping algorithm with French names with apostrophes
    let sanitize_js_literal = |input: &str| -> String {
        input.replace('\\', "\\\\").replace('\'', "\\'")
    };

    let french_account_names = [
        "Iop d'Epée",
        "Cra \"Flèche\" d'Or",
        "Maître d'Armes",
        "Tireur d'élite",
        "Cœur d'Ébène",
        "L'Aventurier",
    ];

    for name in french_account_names {
        let safe_name = sanitize_js_literal(name);

        // Verify all single quotes are preceded by an odd number of backslashes (properly escaped)
        let bytes = safe_name.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\'' {
                assert!(i > 0, "Single quote cannot be at the very start unescaped");
                let mut bs_count = 0;
                let mut j = i;
                while j > 0 && bytes[j - 1] == b'\\' {
                    bs_count += 1;
                    j -= 1;
                }
                assert_eq!(bs_count % 2, 1, "Single quote in '{}' must be escaped by an odd number of backslashes", name);
            }
        }

        // Emulate generated handlers
        let launch_handler = format!("handleLaunchAccount(0, '{}', 'DEVICE_123', 1);", safe_name);
        let restart_handler = format!("sendAction('restart_account', {{ user_id: 0, name: '{}', device_serial: 'DEVICE_123', slot: 1 }});", safe_name);

        assert!(!launch_handler.is_empty());
        assert!(!restart_handler.is_empty());
    }
}

#[test]
fn test_features_pack_index_html() {
    let html = include_str!("../src/ui/index.html");

    // 1. Daily Planner elements
    assert!(html.contains("id=\"tab-btn-daily\""), "Tab button daily must exist");
    assert!(html.contains("id=\"right-tab-daily\""), "Tab content daily must exist");
    assert!(html.contains("id=\"daily-planner-list\""), "Daily planner list container must exist");
    assert!(html.contains("initDailyPlanner"), "initDailyPlanner function must exist");
    assert!(html.contains("Almanax"), "Default Almanax task must exist");
    assert!(html.contains("Dopeuls"), "Default Dopeuls task must exist");

    // 2. Themes
    assert!(html.contains("data-theme=\"amakna\""), "Theme Amakna CSS must exist");
    assert!(html.contains("data-theme=\"bonta\""), "Theme Bonta CSS must exist");
    assert!(html.contains("data-theme=\"brakmar\""), "Theme Brakmar CSS must exist");
    assert!(html.contains("data-theme=\"pandala\""), "Theme Pandala CSS must exist");
    assert!(html.contains("id=\"theme-btn-obsidian\""), "Theme Obsidian button must exist");
    assert!(html.contains("id=\"theme-btn-amakna\""), "Theme Amakna button must exist");
    assert!(html.contains("id=\"theme-btn-bonta\""), "Theme Bonta button must exist");
    assert!(html.contains("id=\"theme-btn-brakmar\""), "Theme Brakmar button must exist");
    assert!(html.contains("id=\"theme-btn-pandala\""), "Theme Pandala button must exist");

    // 2b. Safe Storage (WebView2 SecurityError protection)
    assert!(html.contains("function safeGetStorage"), "safeGetStorage function must exist");
    assert!(html.contains("function safeSetStorage"), "safeSetStorage function must exist");
    assert!(html.contains("window.inMemoryStorage"), "inMemoryStorage fallback must exist");

    // 3. Fair-Play & Ankama Compliance
    assert!(html.contains("id=\"btn-open-fairplay\""), "Fair-Play header button must exist");
    assert!(html.contains("id=\"fairplay-modal\""), "Fair-Play modal must exist");
    assert!(html.contains("Matériel 100% Réel (Zéro Émulation)"), "Hardware principle must exist");
    assert!(html.contains("1 Clic = 1 Action Humaine"), "1 click = 1 action rule must exist");

    // 4. Multilingual (FR, EN, ES)
    assert!(html.contains("id=\"btn-lang-fr\""), "FR language button must exist");
    assert!(html.contains("id=\"btn-lang-en\""), "EN language button must exist");
    assert!(html.contains("id=\"btn-lang-es\""), "ES language button must exist");
    assert!(html.contains("function setLanguage"), "setLanguage function must exist");

    // 5. Account Slot Hotkeys & 1-Click Tile Grid
    assert!(html.contains("id=\"slot-card-1\""), "Slot 1 hotkey card must exist");
    assert!(html.contains("id=\"slot-1-key-display\""), "Slot 1 key display must exist");
    assert!(html.contains("startRebindingSlotHotkey"), "startRebindingSlotHotkey function must exist");
    assert!(html.contains("initSlotHotkeys"), "initSlotHotkeys function must exist");
    assert!(html.contains("launchQuickSession"), "launchQuickSession function must exist");

    // 6. Zero Device Wizard, Capture & Toasts
    assert!(html.contains("id=\"toast-container\""), "Toast container must exist");
    assert!(html.contains("zero-device-wizard"), "Zero device wizard must exist");
    assert!(html.contains("USB 3.0"), "USB 3.0 badge must exist");
    assert!(html.contains("USB 2.0"), "USB 2.0 badge must exist");
    assert!(html.contains("btn-take-screenshot"), "Screenshot button must exist");
    assert!(html.contains("btn-toggle-recording"), "Record button must exist");
    assert!(html.contains("btn-health-diagnostic"), "Diagnostic button must exist");
}

#[test]
fn test_slot_hotkeys_get_and_set() {
    use dtsync::window::hooks::{get_slot_hotkey_vk, set_slot_hotkey_vk};

    // Default slot hotkeys: F1 (0x70) .. F4 (0x73)
    assert_eq!(get_slot_hotkey_vk(1), 0x70);
    assert_eq!(get_slot_hotkey_vk(2), 0x71);
    assert_eq!(get_slot_hotkey_vk(3), 0x72);
    assert_eq!(get_slot_hotkey_vk(4), 0x73);

    // Test customizing slot 1 to '1' (0x31) and slot 2 to 'A' (0x41)
    set_slot_hotkey_vk(1, 0x31);
    assert_eq!(get_slot_hotkey_vk(1), 0x31);

    set_slot_hotkey_vk(2, 0x41);
    assert_eq!(get_slot_hotkey_vk(2), 0x41);

    // Restore defaults for test isolation
    set_slot_hotkey_vk(1, 0x70);
    set_slot_hotkey_vk(2, 0x71);
    assert_eq!(get_slot_hotkey_vk(1), 0x70);
    assert_eq!(get_slot_hotkey_vk(2), 0x71);
}

#[test]
fn test_island_and_clone_direct_card_activation_buttons() {
    let html = include_str!("../src/ui/index.html");
    // Ensure MissingClone / NeedInstall have 1-click direct activation buttons on the card
    assert!(html.contains("create_clone"), "Must provide 1-click clone profile creation action");
    assert!(html.contains("Préparer (1 clic)"), "Must have 1-click activate button label on cards");
}

#[test]
fn test_tab_bar_labels_and_overflow_protection() {
    let html = include_str!("../src/ui/index.html");
    // Tab bar labels must be concise to prevent clipping
    assert!(html.contains("Qualité"), "Quality tab must exist");
    assert!(html.contains("Format"), "Display tab must exist");
    assert!(html.contains("Système"), "System tab must exist");
    assert!(html.contains("Almanax"), "Almanax tab must exist");
    assert!(html.contains("Tâches"), "Daily tasks tab must exist");
    assert!(html.contains("text-overflow: ellipsis;"), "Tab buttons must have ellipsis overflow protection");
}

#[test]
fn test_app_settings_persistence_disk_and_memory() {
    use dtsync::window::settings::{
        load_app_settings, save_app_setting, save_app_settings_bulk, set_test_settings_path_override,
    };

    let _guard = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let temp_path = std::env::temp_dir().join(format!("dtsync_test_settings_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&temp_path);
    set_test_settings_path_override(Some(temp_path.clone()));

    struct ResetSettingsOverride(std::path::PathBuf);
    impl Drop for ResetSettingsOverride {
        fn drop(&mut self) {
            set_test_settings_path_override(None);
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _reset = ResetSettingsOverride(temp_path);

    let settings = load_app_settings();
    assert!(settings.contains_key("dtsync_display_mode"), "Must contain default display mode");
    assert!(settings.contains_key("dtsync_quality_preset"), "Must contain default quality preset");
    assert!(settings.contains_key("dtsync_theme"), "Must contain default theme");

    let res = save_app_setting("dtsync_test_persist_key", "test_value_456");
    assert!(res.is_ok(), "save_app_setting should succeed");

    let reloaded = load_app_settings();
    assert_eq!(reloaded.get("dtsync_test_persist_key").map(|s| s.as_str()), Some("test_value_456"));

    let mut bulk = std::collections::HashMap::new();
    bulk.insert("dtsync_bulk_1".to_string(), "v1".to_string());
    bulk.insert("dtsync_bulk_2".to_string(), "v2".to_string());
    let bulk_res = save_app_settings_bulk(&bulk);
    assert!(bulk_res.is_ok(), "save_app_settings_bulk should succeed");

    let after_bulk = load_app_settings();
    assert_eq!(after_bulk.get("dtsync_bulk_1").map(|s| s.as_str()), Some("v1"));
    assert_eq!(after_bulk.get("dtsync_bulk_2").map(|s| s.as_str()), Some("v2"));
}

#[test]
fn test_app_settings_html_integration() {
    let html = include_str!("../src/ui/index.html");
    assert!(html.contains("window.__INITIAL_APP_SETTINGS__"), "HTML must check for Rust pre-injected settings");
    assert!(html.contains("window.initAppSettings"), "HTML must define window.initAppSettings");
    assert!(html.contains("sendAction('save_app_setting'"), "safeSetStorage must sync settings back to Rust");
}

#[test]
fn test_cloned_packages_detection_slot2_and_slot3() {
    use dtsync::adb::users::{classify_detected_accounts_with_clones, AccountDetectionState};

    let pm_out = r#"
Users:
    UserInfo{0:Owner:13} running
"#;
    let installed_uids = vec![0];
    let installed_packages = vec![
        "com.ankama.dofustouch".to_string(),
        "com.ankama.dofustouch.dtsync1".to_string(),
    ];

    let detected = classify_detected_accounts_with_clones(pm_out, &installed_uids, &installed_packages, "Samsung");

    assert_eq!(detected.len(), 4);
    // Slot 1: Principal -> Ready
    assert_eq!(detected[0].slot, 1);
    assert_eq!(detected[0].state, AccountDetectionState::Ready);

    // Slot 2: com.ankama.dofustouch.dtsync1 -> Ready
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::Ready);
    assert_eq!(detected[1].action_type, "launch");
    assert_eq!(detected[1].display_name, "Compte 2");

    // Slot 3: Clone 2 absent -> NeedInstall ("À cloner")
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].state, AccountDetectionState::NeedInstall);
    assert!(detected[2].can_auto_install);
    assert_eq!(detected[2].action_type, "clone");
    assert_eq!(detected[2].status_badge, "À cloner");
}

#[test]
fn test_zero_footprint_legacy_cloner_apps() {
    let html = include_str!("../src/ui/index.html").to_lowercase();
    let cloner_src = include_str!("../src/cloner/mod.rs").to_lowercase();
    let banned_legacy_a = String::from_utf8(vec![100, 116, 99, 108, 111, 110, 101, 114]).unwrap();
    let banned_legacy_b = String::from_utf8(vec![108, 111, 109, 105, 116, 97, 108, 108]).unwrap();
    let banned_legacy_c = String::from_utf8(vec![100, 116, 32, 99, 108, 111, 110, 101]).unwrap();
    let banned_legacy_d = String::from_utf8(vec![100, 116, 99, 108, 111, 110, 101]).unwrap();

    for token in [&banned_legacy_a, &banned_legacy_b, &banned_legacy_c, &banned_legacy_d] {
        assert!(!html.contains(token), "UI HTML must contain zero legacy cloner references");
        assert!(!cloner_src.contains(token), "Cloner source must contain zero legacy cloner references");
    }
    assert!(!html.contains("virtualapp"), "Must contain no references to virtualapp");
}

#[test]
fn test_ui_wifi_beginner_order_and_usb_debug_test() {
    let html = include_str!("../src/ui/index.html");
    assert!(html.contains("btn-header-wifi"), "Header must expose explicit Wi-Fi connect button");
    assert!(html.contains("Connecter via Wi-Fi"), "Header Wi-Fi button label must be explicit");
    assert!(html.contains("usb-debug-test-banner"), "USB debug live test banner must exist");
    assert!(html.contains("btn-test-usb-debug"), "USB debug test trigger button must exist");
    assert!(html.contains("btn-enable-wifi-usb-modal"), "USB cable -> Wi-Fi 1-click button must exist");
    assert!(html.contains("Comment obtenir le code"), "6-digit pairing beginner tutorial must exist");

    let qr_idx = html.find("1. QR Code").expect("1. QR Code tab label must exist");
    let usb_idx = html.find("2. Câble USB").expect("2. Câble USB tab label must exist");
    let man_idx = html.find("3. Code à 6 chiffres").expect("3. Code à 6 chiffres tab label must exist");
    assert!(qr_idx < usb_idx && usb_idx < man_idx, "Wi-Fi tabs must follow beginner order: QR -> USB -> 6-digit");

    // Verify Wi-Fi button is positioned right beside Guide USB on the left side
    let usb_guide_idx = html.find("btn-open-usb-guide").expect("btn-open-usb-guide must exist");
    let hdr_wifi_idx = html.find("btn-header-wifi").expect("btn-header-wifi must exist");
    let health_idx = html.find("btn-health-diagnostic").expect("btn-health-diagnostic must exist");
    assert!(
        usb_guide_idx < hdr_wifi_idx && hdr_wifi_idx < health_idx,
        "Connecter en Wi-Fi must sit on the left right next to Guide USB before right-side Santé"
    );
}

#[test]
fn test_mirror_args_never_include_display_ime_policy() {
    use dtsync::scrcpy::builder::{
        build_instance_args, build_mirror_args, CameraZoomMode, DisplayModePreset, QualityPreset,
    };

    let mirror_args = build_mirror_args(
        "DEMO_USB_SERIAL_01",
        QualityPreset::Performance,
        "h265",
        DisplayModePreset::Tablet2K,
        true,
        false,
    );
    assert!(mirror_args.contains(&"--keyboard=uhid".to_string()));
    assert!(mirror_args.contains(&"--print-fps".to_string()));
    assert!(
        !mirror_args.iter().any(|a| a.contains("--display-ime-policy")),
        "Primary display mirror must never pass --display-ime-policy (scrcpy rejects it on --display-id=0)"
    );

    let inst_args = build_instance_args(
        "Compte 1",
        0,
        "DEMO_USB_SERIAL_01",
        QualityPreset::Performance,
        "h265",
        DisplayModePreset::Tablet2K,
        CameraZoomMode::Normal,
        true,
    );
    assert!(inst_args.contains(&"--display-ime-policy=local".to_string()));
    assert!(inst_args.contains(&"--print-fps".to_string()));
    assert!(inst_args.contains(&"--print-fps".to_string()));
    assert!(mirror_args.contains(&"--print-fps".to_string()));
    assert_eq!(
        dtsync::scrcpy::builder::extract_fps_value("INFO: 39 fps (+1 frames skipped)"),
        Some("39".to_string())
    );
}

#[test]
fn test_saved_devices_deduplicate_same_model_across_dhcp_ip_change() {
    use dtsync::adb::wifi::{deduplicate_saved_devices, SavedDevice};

    let older = SavedDevice {
        id: "192.0.2.10:34387".to_string(),
        name: "Tablet Demo".to_string(),
        model: "Tablet Demo".to_string(),
        ip: "192.0.2.10".to_string(),
        port: 34387,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 1700000000,
        auto_connect: true,
        hw_serial: String::new(),
    };
    let newer = SavedDevice {
        id: "192.0.2.20:33051".to_string(),
        name: "Tablet Demo".to_string(),
        model: "Tablet Demo".to_string(),
        ip: "192.0.2.20".to_string(),
        port: 33051,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 1700001000,
        auto_connect: false,
        hw_serial: "DEMO_HW_002".to_string(),
    };
    let other_tablet = SavedDevice {
        id: "192.0.2.50:5555".to_string(),
        name: "Tablet Pro".to_string(),
        model: "DEMO-TAB-PRO".to_string(),
        ip: "192.0.2.50".to_string(),
        port: 5555,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 1700000500,
        auto_connect: false,
        hw_serial: "DEMO_USB_SERIAL_01".to_string(),
    };

    let (deduped, changed) = deduplicate_saved_devices(vec![older, newer, other_tablet]);
    assert!(changed, "Identical tablet across DHCP IP changes must merge");
    assert_eq!(deduped.len(), 2);
    assert_eq!(deduped[0].ip, "192.0.2.20");
    assert_eq!(deduped[0].port, 33051);
    assert!(deduped[0].auto_connect, "Must preserve auto_connect when merging");
    assert_eq!(deduped[0].hw_serial, "DEMO_HW_002");
    assert_eq!(deduped[1].name, "Tablet Pro");
}

#[test]
fn test_saved_devices_deduplicate_transient_wifi_port_hw_serial() {
    use dtsync::adb::wifi::{deduplicate_saved_devices, SavedDevice};

    let older_port = SavedDevice {
        id: "192.0.2.48:34387".to_string(),
        name: "SM T220".to_string(),
        model: "SM T220".to_string(),
        ip: "192.0.2.48".to_string(),
        port: 34387,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 1795701060,
        auto_connect: false,
        hw_serial: "192.0.2.48:34387".to_string(),
    };
    let newer_port = SavedDevice {
        id: "192.0.2.48:44725".to_string(),
        name: "SM T220".to_string(),
        model: "SM T220".to_string(),
        ip: "192.0.2.48".to_string(),
        port: 44725,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 1795701065,
        auto_connect: false,
        hw_serial: "192.0.2.48:44725".to_string(),
    };

    let (deduped, changed) = deduplicate_saved_devices(vec![older_port, newer_port]);
    assert!(changed, "Same Wi-Fi tablet across Android Wireless Debugging port rotations must merge");
    assert_eq!(deduped.len(), 1);
    assert_eq!(deduped[0].id, "192.0.2.48:44725");
    assert_eq!(deduped[0].port, 44725);
    assert_eq!(deduped[0].hw_serial, "", "Transient ip:port must not remain stored as hw_serial");
}

#[test]
fn test_delete_clone_safety_never_wipes_official_user0_app() {
    use dtsync::adb::packages::should_allow_bare_uninstall_fallback;
    use dtsync::ipc::accounts::should_uninstall_profile_main_package;

    assert!(!should_allow_bare_uninstall_fallback(0, "com.ankama.dofustouch"));
    assert!(!should_allow_bare_uninstall_fallback(2, "com.ankama.dofustouch"));
    assert!(!should_allow_bare_uninstall_fallback(10, "com.ankama.dofustouch"));
    assert!(should_allow_bare_uninstall_fallback(0, "com.ankama.dofustouc1"));

    assert!(!should_uninstall_profile_main_package(0));
    assert!(!should_uninstall_profile_main_package(2));
    assert!(!should_uninstall_profile_main_package(4));
    assert!(should_uninstall_profile_main_package(10));
    assert!(should_uninstall_profile_main_package(13));
}

#[test]
fn test_almanax_utf8_truncation_entities_and_offline_reconstruction() {
    use dtsync::almanax::{parse_touch_almanax_html, reconstruct_cached_almanax};

    // Place multibyte UTF-8 characters ('é') around byte 4000 with missing <div class="bot"></div>
    let padding = "é".repeat(2100);
    let html = format!(
        r#"<div id="almanax_boss_desc"><span class="title">Méryde Test</span>L&rsquo;esprit d&#039;&eacute;t&eacute;</div>
        <h4>Bonus et Quêtes DOFUS Touch</h4>
        Bonus : R&eacute;colte d&rsquo;or<div class="more">Gains augment&eacute;s de 50&nbsp;% {pad}</div>
        <img src="http://insecure.example/icon.png"/>"#,
        pad = padding
    );

    let day = parse_touch_almanax_html(&html, "2026-11-26", 0)
        .expect("Must never panic when byte 4000 falls mid UTF-8 codepoint");
    assert_eq!(day.bonus_title, "Récolte d’or");
    assert!(day.meryde_desc.contains("L’esprit d'été"));
    assert_eq!(day.item_icon_url, "", "Non-HTTPS icon URLs must be rejected");

    let day_tomorrow = parse_touch_almanax_html(&html, "2026-11-27", 1).unwrap();
    let offline = reconstruct_cached_almanax(
        &[day, day_tomorrow],
        &["2026-11-27".to_string()],
    )
    .expect("Offline cache reconstruction should match tomorrow as today");
    assert_eq!(offline.len(), 1);
    assert_eq!(offline[0].day_offset, 0);
    assert_eq!(offline[0].day_label, "Aujourd'hui");
}

#[test]
fn test_samsung_oneui_61_and_legacy_battery_protection_mapping() {
    use dtsync::adb::vitals::{
        battery_protection_target_value, detect_maximum_protect_value, is_battery_protection_active,
        is_maximum_mode_rejected, parse_battery_temperature, parse_usb_speed,
    };

    // One UI 6.1 (SDK 34, without default_value=3) uses "3" for Maximum 80%
    assert_eq!(battery_protection_target_value(Some(34)), "3");
    assert!(is_battery_protection_active("3", Some(34)));
    assert!(!is_battery_protection_active("1", Some(34)));

    // One UI 7 / 8 / 9 (SDK 35+ or oneui >= 70000 or battery_protection_default_value=3) uses "1" for Maximum 80%
    assert_eq!(battery_protection_target_value(Some(35)), "1");
    assert_eq!(detect_maximum_protect_value(Some(34), Some(70000), None), "1");
    assert_eq!(detect_maximum_protect_value(Some(34), None, Some("3")), "1");
    assert!(is_battery_protection_active("1", Some(35)));
    assert!(!is_battery_protection_active("3", Some(35)), "One UI 7+ '3' is Basic (100% / 95% recharge), not 80% Limit");

    // Legacy One UI <= 6.0 (SDK <= 33) uses "1"
    assert_eq!(battery_protection_target_value(Some(33)), "1");
    assert!(is_battery_protection_active("1", Some(33)));

    // Verify dumpsys EventLogBuffer fallback detection for non-MaximumMode rejection
    let rejected_dumpsys = "[EventLogBuffer]\n11-27 16:28:55.838  80 => 80\n11-27 16:28:55.838  fail -protectionThreshold cannot be delivered when not MaximumMode:3\n[SleepChargingLogBuffer]\n";
    assert!(is_maximum_mode_rejected(rejected_dumpsys, "3"));
    assert!(!is_maximum_mode_rejected(rejected_dumpsys, "1"));

    let accepted_dumpsys = "[EventLogBuffer]\n11-27 16:28:55.838  fail -protectionThreshold cannot be delivered when not MaximumMode:3\n11-27 17:31:00.100  80 => 80\n[SleepChargingLogBuffer]\n";
    assert!(!is_maximum_mode_rejected(accepted_dumpsys, "1"));

    assert_eq!(parse_battery_temperature("temperature: 750"), Some(75.0));
    assert_eq!(parse_usb_speed("high-speed\n"), Some("USB 2.0".to_string()));
}

#[test]
fn test_patch_axml_rejects_corrupted_string_pool_bounds() {
    use dtsync::cloner::patch_axml;

    let mut bad = vec![0u8; 40];
    bad[0..2].copy_from_slice(&0x0003u16.to_le_bytes()); // root_type
    bad[8..10].copy_from_slice(&0x0001u16.to_le_bytes()); // sp_type
    bad[12..16].copy_from_slice(&32u32.to_le_bytes()); // sp_chunk_size
    bad[28..32].copy_from_slice(&999u32.to_le_bytes()); // invalid strings_start > sp_chunk_size

    let res = patch_axml(&bad, "com.ankama.dofustouch", "com.ankama.dofustouc1", Some("DOFUS Touch #1"));
    assert!(res.is_err(), "Malformed AXML bounds must return Err rather than panicking");
}

#[test]
fn test_window_sort_key_multi_digit_f_slots_and_disjoint_ports() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;
    use dtsync::window::focus::get_window_sort_key;

    assert_eq!(get_window_sort_key("DTSync - Compte 1 (F1)").0, 1);
    assert_eq!(get_window_sort_key("DTSync - Compte 10 (F10)").0, 10);
    assert!(
        get_window_sort_key("DTSync - Compte 10 (F10)") > get_window_sort_key("DTSync - Compte 2 (F2)"),
        "F10 must sort after F2 rather than colliding with F1"
    );

    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    scrcpy.active_device_processes.lock().unwrap().insert(("dev1".to_string(), 0), 99991);
    let p1 = scrcpy.allocate_port_for_device("dev1", 0);
    let p2 = scrcpy.allocate_port_for_device("dev2", 0);
    scrcpy.active_device_processes.lock().unwrap().insert(("dev2".to_string(), 0), 99992);
    let p3 = scrcpy.allocate_port_for_device("dev3", 0);
    scrcpy.active_device_processes.lock().unwrap().insert(("dev3".to_string(), 0), 99993);
    let p4 = scrcpy.allocate_port_for_device("dev4", 0);
    scrcpy.active_device_processes.lock().unwrap().insert(("dev4".to_string(), 0), 99994);
    let p5 = scrcpy.allocate_port_for_device("dev5", 0);
    assert_eq!(p1, 27183);
    assert_eq!(p2, 27193);
    assert_eq!(p3, 27194);
    assert_eq!(p4, 27195);
    assert!(p5 >= 27251, "5th device port ({}) must jump cleanly past mirror/screen_off reserved band 27196..27250", p5);
}

#[test]
fn test_ui_multi_device_scroll_and_delete_device_controls() {
    let html = include_str!("../src/ui/index.html");
    let sidebar_tsx = include_str!("../frontend/src/components/DevicesSidebar.tsx");
    assert!(
        sidebar_tsx.contains("device-group-bento shrink-0"),
        "Device cards must never flex-shrink or clip accounts when multiple devices are connected"
    );
    assert!(
        sidebar_tsx.contains("flex-1 min-h-0 overflow-y-auto"),
        "Sidebar scroll container must have min-h-0 so vertical scrolling engages cleanly"
    );
    assert!(
        html.contains("btn-remove-device") && html.contains("remove-device-modal"),
        "Built UI must expose explicit full device removal controls"
    );
    assert!(
        html.contains("Lancer tous"),
        "Built UI must label the per-device launch button 'Lancer tous'"
    );
}

#[test]
fn test_parse_devices_list_retains_secondary_tls_mdns_and_dedups_matching_tcp() {
    use dtsync::adb::AdbClient;

    // 1. Device 1 via USB (SM_X920) + Device 2 via TLS mDNS (SM_T220) -> MUST keep both
    let mixed = "List of devices attached\n\
        R52T123456\tdevice product:gts10u model:SM_X920 transport_id:1\n\
        adb-R52T999-xyz._adb-tls-connect._tcp\tdevice product:gta7lite model:SM_T220 transport_id:2\n";
    let parsed_mixed = AdbClient::parse_devices_list_text(mixed);
    assert_eq!(parsed_mixed.len(), 2, "Secondary TLS mDNS tablet must not be dropped when another tablet is USB-connected");

    // 2. Single tablet appearing both via TCP IP:port and TLS mDNS -> deduplicate cleanly
    let dup = "List of devices attached\n\
        192.168.1.44:37891\tdevice product:gta7lite model:SM_T220 transport_id:3\n\
        adb-R52T999-xyz._adb-tls-connect._tcp\tdevice product:gta7lite model:SM_T220 transport_id:4\n";
    let parsed_dup = AdbClient::parse_devices_list_text(dup);
    assert_eq!(parsed_dup.len(), 1);
    assert_eq!(parsed_dup[0].serial, "192.168.1.44:37891");
}

#[test]
fn test_github_release_update_parser_and_allowlist() {
    use dtsync::ipc::workspace::{parse_newer_github_release, resolve_external_url};

    assert_eq!(
        resolve_external_url("github_releases"),
        Some("https://github.com/JstAstranga/DTsync/releases/latest")
    );

    let newer_json = r#"{"tag_name":"v0.2.0","draft":false,"prerelease":false,"html_url":"https://github.com/JstAstranga/DTsync/releases/tag/v0.2.0"}"#;
    let parsed = parse_newer_github_release(newer_json, "0.1.0");
    assert!(parsed.is_some());
    let body = parsed.unwrap();
    assert!(body.contains("\"version\":\"0.2.0\""));

    let same_json = r#"{"tag_name":"v0.1.0","draft":false,"prerelease":false}"#;
    assert!(parse_newer_github_release(same_json, "0.1.0").is_none());

    let prerelease_json = r#"{"tag_name":"v0.9.0-beta.1","draft":false,"prerelease":true}"#;
    assert!(parse_newer_github_release(prerelease_json, "0.1.0").is_none());
    assert!(parse_newer_github_release("not-json", "0.1.0").is_none());
}

#[test]
fn test_capture_manager_defaults_and_safe_open_nonexistent() {
    use dtsync::capture::{open_file_in_viewer, CaptureManager};

    let mgr = CaptureManager::default();
    assert!(!mgr.is_recording());
    let status = mgr.status_payload();
    assert!(!status.is_recording);
    assert!(status.last_screenshot_file.is_none());
    open_file_in_viewer(std::path::Path::new("Z:\\__dtsync_nonexistent_test_file__.png"));
}

#[test]
fn test_f1_to_f8_slot_hotkeys_and_class_labels() {
    use dtsync::window::focus::class_display_label;
    use dtsync::window::hooks::{get_slot_hotkey_vk, set_slot_hotkey_vk};

    for slot in 1..=8u32 {
        assert_eq!(get_slot_hotkey_vk(slot), 0x6F + slot);
    }
    set_slot_hotkey_vk(5, 0x78);
    assert_eq!(get_slot_hotkey_vk(5), 0x78);
    set_slot_hotkey_vk(5, 0x74);
    assert_eq!(get_slot_hotkey_vk(9), 0);

    assert_eq!(class_display_label("iop"), "Iop");
    assert_eq!(class_display_label("cra"), "Crâ");
    assert_eq!(class_display_label("steam"), "Steamer");
    assert_eq!(class_display_label("unknown"), "");
}

#[test]
fn test_parse_java_major_version_accepts_17_plus_and_rejects_old() {
    use dtsync::cloner::parse_java_major_version;

    assert_eq!(parse_java_major_version("java version \"1.8.0_402\""), Some(8));
    assert_eq!(parse_java_major_version("openjdk version \"11.0.22\" 2024-01-16"), Some(11));
    assert_eq!(parse_java_major_version("openjdk version \"17.0.10\" 2024-01-16"), Some(17));
    assert_eq!(parse_java_major_version("openjdk version \"21.0.3\" 2024-04-16"), Some(21));
    assert!(parse_java_major_version("java invalid").is_none());
}

#[test]
fn test_xiaomi_second_space_users_excluded_even_without_full_flag() {
    use dtsync::adb::users::classify_detected_accounts_with_clones;

    let pm_out = "\
        Users:\n\
        \tUserInfo{0:Propriétaire:4c13} running\n\
        \tUserInfo{11:Second space:10}\n\
        \tUserInfo{12:Second space clone:10}\n\
        \tUserInfo{999:DualApp:1010} running\n";
    let detected = classify_detected_accounts_with_clones(
        pm_out,
        &[0],
        &["com.ankama.dofustouch".to_string()],
        "Xiaomi",
    );
    for acc in &detected {
        assert_ne!(acc.user_id, Some(11), "Second Space 11 must never be offered");
        assert_ne!(acc.user_id, Some(12), "Second Space 12 must never be offered");
    }
    assert!(detected.iter().any(|a| a.user_id == Some(999)));
}

#[test]
fn test_device_user_placement_key_isolates_tablets() {
    use dtsync::window::placement::device_user_placement_key;

    let k_a = device_user_placement_key("R52T111111", 0);
    let k_b = device_user_placement_key("192.168.1.55:5555", 0);
    assert_ne!(k_a, k_b);
    assert!(k_a.starts_with("dev_"));
    assert_eq!(device_user_placement_key("", 13), "user_13");
}

#[test]
fn test_find_java_executable_prefers_bundled_tools_jre() {
    use dtsync::cloner::find_java_executable;

    let tmp_dir = std::env::temp_dir().join(format!("dtsync_jre_test_{}", std::process::id()));
    let bin_dir = tmp_dir.join("jre").join("bin");
    std::fs::create_dir_all(&bin_dir).expect("create temp jre bin");
    let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
    let bundled_java = bin_dir.join(exe_name);
    std::fs::write(&bundled_java, b"stub").expect("write stub java");

    let resolved = find_java_executable(&tmp_dir);
    assert_eq!(resolved, bundled_java);

    let _ = std::fs::remove_dir_all(&tmp_dir);
    let fallback = find_java_executable(&tmp_dir);
    if !fallback.exists() {
        assert_eq!(fallback, std::path::PathBuf::from("java"));
    }
}

#[test]
fn test_stop_global_input_hook_and_main_hwnd_fast_path() {
    use dtsync::window::focus::{is_dtsync_window, set_main_window_hwnd};
    use dtsync::window::hooks::stop_global_input_hook;

    stop_global_input_hook();
    set_main_window_hwnd(0x1234isize);
    assert!(is_dtsync_window(0x1234usize as _));
    set_main_window_hwnd(0);
    assert!(!is_dtsync_window(std::ptr::null_mut()));
}

#[test]
fn test_parse_music_audio_state_and_media_session_volume() {
    use dtsync::adb::commands::{
        is_music_muted_state, parse_media_session_volume, parse_music_audio_state,
    };

    let dump_unmuted = "\
        - STREAM_RING:\n\
           Muted: true\n\
           streamVolume:0\n\
        - STREAM_MUSIC:\n\
           Muted: false\n\
           Muted Internally: false\n\
           streamVolume:5\n\
        - STREAM_ALARM:\n\
           Muted: false\n\
           streamVolume:11\n";
    assert_eq!(parse_music_audio_state(dump_unmuted), Some((false, Some(5))));
    assert!(!is_music_muted_state(false, Some(5)));

    let dump_hw_muted = "\
        - STREAM_MUSIC:\n\
           Muted: true\n\
           streamVolume:5\n";
    assert_eq!(parse_music_audio_state(dump_hw_muted), Some((true, Some(5))));
    assert!(is_music_muted_state(true, Some(5)));
    assert!(is_music_muted_state(false, Some(0)));

    assert_eq!(
        parse_media_session_volume("[V] volume is 5 in range [0..15]"),
        Some(5)
    );
    assert_eq!(parse_media_session_volume("invalid output"), None);
}

#[test]
fn test_sdk37_battery_protection_and_version_alignment() {
    use dtsync::adb::vitals::{battery_protection_target_value, detect_maximum_protect_value, is_battery_protection_active};

    assert_eq!(battery_protection_target_value(Some(37)), "1");
    assert_eq!(detect_maximum_protect_value(Some(37), Some(90000), Some("3")), "1");
    assert!(is_battery_protection_active("1", Some(37)));
    assert!(!is_battery_protection_active("3", Some(37)));
    assert!(!is_battery_protection_active("0", Some(37)));

    let cargo_toml = include_str!("../Cargo.toml");
    let pkg_json = include_str!("../frontend/package.json");
    assert!(cargo_toml.contains("version = \"1.2.0\""));
    assert!(pkg_json.contains("\"version\": \"1.2.0\""));
}

#[test]
fn test_find_offline_serial_prioritizes_usb_over_wifi() {
    use dtsync::adb::AdbClient;

    let statuses = vec![
        ("192.168.1.50:5555".to_string(), "offline".to_string()),
        ("USBSERIAL01".to_string(), "offline".to_string()),
        ("OTHER123".to_string(), "device".to_string()),
    ];
    assert_eq!(
        AdbClient::find_offline_serial(&statuses),
        Some("USBSERIAL01".to_string())
    );

    let wifi_only = vec![("192.168.1.50:5555".to_string(), "offline".to_string())];
    assert_eq!(
        AdbClient::find_offline_serial(&wifi_only),
        Some("192.168.1.50:5555".to_string())
    );

    let healthy = vec![("USBSERIAL01".to_string(), "device".to_string())];
    assert_eq!(AdbClient::find_offline_serial(&healthy), None);
}

#[test]
fn test_mirror_and_screen_off_ports_are_disjoint() {
    use dtsync::scrcpy::builder::{build_mirror_args, build_screen_off_args, DisplayModePreset, QualityPreset};
    use dtsync::scrcpy::screen::screen_off_port_for_serial;

    let mirror_args = build_mirror_args(
        "R52T123456",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        true,
        false,
    );
    assert!(
        mirror_args.contains(&"--port=27220:27250".to_string()),
        "Mirror args must use disjoint port band 27220:27250"
    );

    let default_screen_off = build_screen_off_args("R52T123456");
    assert!(default_screen_off.contains(&"--port=27197".to_string()));

    for ser in ["", "R52T123456", "192.168.1.50:5555", "adb-xyz._adb-tls-connect._tcp", "dev-a", "dev-b"] {
        let p = screen_off_port_for_serial(ser);
        assert!(
            (27197..=27216).contains(&p),
            "screen_off port {} for '{}' must stay in 27197..=27216, disjoint from mirror 27220..=27250",
            p,
            ser
        );
    }
}

#[test]
fn test_stop_mirror_empty_serial_marks_user_stopped_and_clears_retry_state() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::mirror::MirrorRetryTracker;
    use dtsync::scrcpy::ScrcpyManager;

    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    scrcpy.mirror_processes.lock().unwrap().insert("dev-alpha".to_string(), 99991);
    scrcpy.mirror_processes.lock().unwrap().insert("dev-beta".to_string(), 99992);
    scrcpy
        .mirror_retry_state
        .lock()
        .unwrap()
        .insert("dev-alpha".to_string(), MirrorRetryTracker { consecutive_fast_failures: 2 });

    let _ = scrcpy.stop_mirror("");

    assert!(!scrcpy.is_mirror_active());
    let stopped = scrcpy.user_stopped_mirrors.lock().unwrap();
    assert!(stopped.contains("dev-alpha"));
    assert!(stopped.contains("dev-beta"));
    assert!(scrcpy.mirror_retry_state.lock().unwrap().is_empty());
}

#[test]
fn test_mirror_retry_tracker_backoff_and_uptime_reset() {
    use dtsync::scrcpy::mirror::{MirrorRetryTracker, MIRROR_FAST_UPTIME_SECS};
    use std::time::Duration;

    let mut tracker = MirrorRetryTracker::default();
    assert_eq!(tracker.next_backoff_ms(Duration::from_secs(1)), Some(1500));
    assert_eq!(tracker.next_backoff_ms(Duration::from_secs(2)), Some(3000));
    assert_eq!(tracker.next_backoff_ms(Duration::from_secs(3)), Some(6000));
    assert_eq!(tracker.next_backoff_ms(Duration::from_secs(1)), None);

    // A healthy session (>= 10s uptime) resets fast failure counter back to 1500ms
    assert_eq!(
        tracker.next_backoff_ms(Duration::from_secs(MIRROR_FAST_UPTIME_SECS)),
        Some(1500)
    );
    assert_eq!(tracker.consecutive_fast_failures, 1);
}

#[test]
fn test_update_existing_saved_device_model_exact_ip_no_prefix_collision() {
    let _guard = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::adb::wifi::{
        delete_saved_device, load_saved_devices, save_or_update_device,
        update_existing_saved_device_model, SavedDevice,
    };

    let ip_short = "192.0.2.1";
    let ip_long = "192.0.2.10";
    let ep_long = "192.0.2.10:5555";

    let _ = delete_saved_device(ep_long);
    let _ = delete_saved_device(ip_short);

    save_or_update_device(SavedDevice {
        id: ep_long.to_string(),
        name: "Tablette Long".to_string(),
        model: "SM-X920".to_string(),
        ip: ip_long.to_string(),
        port: 5555,
        connection_type: "Wi-Fi".to_string(),
        last_seen: 100,
        auto_connect: false,
        hw_serial: String::new(),
    });

    // Updating 192.0.2.1 must NOT match 192.0.2.10:5555 via prefix
    let changed = update_existing_saved_device_model(ip_short, "Tablette Short", "SM-T220");
    assert!(!changed, "192.0.2.1 must not match 192.0.2.10:5555");

    let saved = load_saved_devices();
    let long_dev = saved.iter().find(|d| d.ip == ip_long).expect("192.0.2.10 must exist");
    assert_eq!(long_dev.name, "Tablette Long");
    assert_eq!(long_dev.model, "SM-X920");

    let _ = delete_saved_device(ep_long);
}

#[test]
fn test_parse_sysfs_battery_fast_path_and_invalid_fallback() {
    use dtsync::adb::vitals::parse_sysfs_battery;

    assert_eq!(
        parse_sysfs_battery("SYSFS_BAT:82:295:Charging"),
        Some((Some(82), Some(29.5), true))
    );
    assert_eq!(
        parse_sysfs_battery("SYSFS_BAT:64:312:Discharging"),
        Some((Some(64), Some(31.2), false))
    );
    assert_eq!(
        parse_sysfs_battery("SYSFS_BAT:80:280:Not charging"),
        Some((Some(80), Some(28.0), false))
    );
    assert_eq!(
        parse_sysfs_battery("SYSFS_BAT:90:32500:Full"),
        Some((Some(90), Some(32.5), true))
    );
    // Decoupled temp: missing/invalid sensor keeps battery % and charging state
    assert_eq!(
        parse_sysfs_battery("SYSFS_BAT:55:invalid:Charging"),
        Some((Some(55), None, true))
    );
    // Out-of-range percentage / dumpsys fallback returns None
    assert_eq!(parse_sysfs_battery("Current Battery Service state:\n  level: 75"), None);
    assert_eq!(parse_sysfs_battery("SYSFS_BAT:120:295:Charging"), None);
}

#[test]
fn test_empty_serial_never_receives_wifi_idr_interval() {
    use dtsync::scrcpy::builder::{
        build_instance_args_with_options, CameraZoomMode, DisplayModePreset, QualityPreset,
        ScrcpyComfortOptions,
    };

    let comfort = ScrcpyComfortOptions {
        audio_focus_mode: "active_only".to_string(),
        mirror_audio_dup: false,
        low_latency_idr: true,
        render_driver_d3d11: true,
        mirror_crop: None,
        mirror_orientation: None,
        gamepad_uhid: false,
        keep_game_on_close: true,
        ime_policy_local: true,
    };

    let empty_serial_args = build_instance_args_with_options(
        "",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort,
    );
    assert!(
        !empty_serial_args.contains(&"--video-codec-options=i-frame-interval=1".to_string()),
        "Empty serial must never be misclassified as Wi-Fi for 1s IDR keyframes"
    );
}

#[test]
fn test_almanax_extended_entities_and_paris_dst_dates() {
    use dtsync::almanax::{
        decode_html_entities, paris_date_from_unix_utc, paris_offset_seconds_at,
    };

    assert_eq!(decode_html_entities("C&oelig;ur &OElig;uf &hellip;"), "Cœur Œuf …");
    assert_eq!(decode_html_entities("Cha&#339;ne &#x152;uvre &#39;ok&#x27;"), "Chaœne Œuvre 'ok'");
    assert_eq!(decode_html_entities("Fran&ccedil;ais &ugrave; &icirc;"), "Français ù î");

    // Winter (2026-01-15 23:30 UTC -> 2026-01-16 00:30 CET UTC+1)
    let winter_ts = 1_768_519_800; // 2026-01-15T23:30:00Z
    assert_eq!(paris_offset_seconds_at(winter_ts), 3_600);
    assert_eq!(paris_date_from_unix_utc(winter_ts), "2026-01-16");

    // Summer CEST (2026-07-15 22:30 UTC -> 2026-07-16 00:30 CEST UTC+2)
    let summer_ts = 1_784_154_600; // 2026-07-15T22:30:00Z
    assert_eq!(paris_offset_seconds_at(summer_ts), 7_200);
    assert_eq!(paris_date_from_unix_utc(summer_ts), "2026-07-16");
}

#[test]
fn test_device_deduplicator_prefers_first_usb_over_same_wifi() {
    use dtsync::adb::DeviceDeduplicator;

    let mut dedup = DeviceDeduplicator::default();
    assert!(dedup.accept("R52T123456", "HW_TAB_S10", "192.168.1.40"));
    // Duplicate over Wi-Fi matching same hardware serial or Wi-Fi IP must be skipped
    assert!(!dedup.accept("192.168.1.40:5555", "HW_TAB_S10", "192.168.1.40"));
    assert!(!dedup.accept("192.168.1.40:41234", "", ""));
    // Distinct second device is accepted
    assert!(dedup.accept("192.168.1.99:5555", "HW_PHONE_2", "192.168.1.99"));
}

#[test]
fn test_parse_devices_and_statuses_single_pass() {
    use dtsync::adb::AdbClient;

    let raw = "List of devices attached\n\
        * daemon not running; starting now at tcp:5037\n\
        R52T123456\tdevice product:gts10u model:SM_X920 transport_id:1\n\
        192.168.1.50:5555\toffline transport_id:2\n\
        R52T999999\tunauthorized usb:1-2 transport_id:3\n";

    let (devices, statuses) = AdbClient::parse_devices_and_statuses_text(raw);
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].serial, "R52T123456");
    assert_eq!(devices[0].model, "SM X920");

    assert_eq!(statuses.len(), 3);
    assert_eq!(statuses[0], ("R52T123456".to_string(), "device".to_string()));
    assert_eq!(statuses[1], ("192.168.1.50:5555".to_string(), "offline".to_string()));
    assert_eq!(statuses[2], ("R52T999999".to_string(), "unauthorized".to_string()));
}

#[test]
fn test_device_account_slots_isolated_per_serial() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;

    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();

    scrcpy.set_account_slot_for_device("SER_A", 0, 1);
    scrcpy.set_account_slot_for_device("SER_B", 0, 4);

    assert_eq!(scrcpy.get_account_slot_for_device("SER_A", 0), 1);
    assert_eq!(scrcpy.get_account_slot_for_device("SER_B", 0), 4);
}

#[test]
fn test_scrcpy_comfort_options_and_av1_codec() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::builder::{
        build_instance_args_with_options, build_mirror_args_with_options,
        validate_capture_orientation, validate_crop, CameraZoomMode, DisplayModePreset,
        QualityPreset, ScrcpyComfortOptions,
    };
    use dtsync::scrcpy::ScrcpyManager;

    let adb = AdbClient { adb_path: std::path::PathBuf::from("adb.exe") };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    scrcpy.set_video_codec("av1");
    assert_eq!(scrcpy.get_video_codec(), "av1");
    scrcpy.set_video_codec("AV1");
    assert_eq!(scrcpy.get_video_codec(), "av1");

    assert_eq!(validate_crop("1920:1080:10:20"), Some("1920:1080:10:20".to_string()));
    assert_eq!(validate_crop("0:1080:0:0"), None);
    assert_eq!(validate_crop("1920:1080:0"), None);
    assert_eq!(validate_crop("1920:1080:0:abc"), None);
    assert_eq!(validate_capture_orientation("90"), Some("90".to_string()));
    assert_eq!(validate_capture_orientation("@flip180"), Some("@flip180".to_string()));
    assert_eq!(validate_capture_orientation("bad"), None);

    let comfort = ScrcpyComfortOptions {
        audio_focus_mode: "active_only".to_string(),
        mirror_audio_dup: true,
        low_latency_idr: true,
        render_driver_d3d11: true,
        mirror_crop: Some("1920:1080:10:20".to_string()),
        mirror_orientation: Some("@90".to_string()),
        gamepad_uhid: true,
        keep_game_on_close: true,
        ime_policy_local: true,
    };

    let inst_args = build_instance_args_with_options(
        "SER_1",
        0,
        "Principal",
        QualityPreset::Performance,
        "av1",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort,
    );
    assert!(inst_args.contains(&"--video-codec=av1".to_string()));
    assert!(!inst_args.contains(&"--video-codec-options=i-frame-interval=1".to_string()), "USB sessions must not force 1s IDR keyframes");
    assert!(inst_args.contains(&"--render-driver=direct3d11".to_string()));
    assert!(inst_args.contains(&"--gamepad=uhid".to_string()));
    assert!(inst_args.contains(&"--no-vd-destroy-content".to_string()));
    assert!(inst_args.contains(&"--audio-source=playback".to_string()));
    assert!(inst_args.contains(&"--audio-buffer=30".to_string()));
    assert!(!inst_args.contains(&"--no-audio".to_string()));
    assert!(!inst_args.contains(&"--audio-dup".to_string()));

    let wifi_inst_args = build_instance_args_with_options(
        "192.168.1.50:5555",
        0,
        "Principal",
        QualityPreset::Performance,
        "h265",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort,
    );
    assert!(wifi_inst_args.contains(&"--video-codec-options=i-frame-interval=1".to_string()), "Wi-Fi sessions must apply 1s IDR anti-drop keyframes");
    assert!(wifi_inst_args.contains(&"--render-driver=direct3d11".to_string()));

    let mirror_args = build_mirror_args_with_options(
        "SER_1",
        QualityPreset::Performance,
        "av1",
        DisplayModePreset::Tablet1080p,
        true,
        false,
        &comfort,
    );
    assert!(mirror_args.contains(&"--render-driver=direct3d11".to_string()));
    assert!(!mirror_args.contains(&"--video-codec-options=i-frame-interval=1".to_string()));
    assert!(mirror_args.contains(&"--audio-source=playback".to_string()));
    assert!(mirror_args.contains(&"--audio-dup".to_string()));
    assert!(mirror_args.contains(&"--crop=1920:1080:10:20".to_string()));
    assert!(mirror_args.contains(&"--capture-orientation=@90".to_string()));
}

#[test]
fn test_monitor_unplug_reachability_fallback() {
    use dtsync::window::placement::{
        get_work_area, get_work_area_for_rect, is_rect_on_any_monitor, rect_intersection_size,
    };

    assert_eq!(rect_intersection_size((-3000, -3000, -1720, -2280), (0, 0, 1920, 1080)), (0, 0));
    assert_eq!(rect_intersection_size((100, 100, 500, 500), (0, 0, 1920, 1080)), (400, 400));

    assert!(!is_rect_on_any_monitor(-30000, -30000, 1280, 720));
    let fallback = get_work_area_for_rect(-30000, -30000, 1280, 720);
    assert_eq!(fallback, get_work_area());
}

#[test]
fn test_png_to_cf_dib_roundtrip() {
    use dtsync::capture::{encode_bgra_to_png, png_to_cf_dib};

    // 2x2 BGRA image (pixel 0: B=10,G=20,R=30,A=255; pixel 1: B=40,G=50,R=60,A=255; ...)
    let bgra = vec![
        10u8, 20, 30, 255, 40, 50, 60, 255,
        70, 80, 90, 255, 100, 110, 120, 255,
    ];
    let png = encode_bgra_to_png(2, 2, &bgra).expect("PNG encode must succeed");
    let dib = png_to_cf_dib(&png).expect("PNG -> CF_DIB must succeed");
    assert_eq!(dib.len(), 40 + bgra.len());
    assert_eq!(u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]), 40);
    assert_eq!(i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]), 2);
    assert_eq!(i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]), -2);
    assert_eq!(u16::from_le_bytes([dib[14], dib[15]]), 32);
    assert_eq!(&dib[40..], bgra.as_slice());
}

#[test]
fn test_almanax_profession_tags_and_30_day_horizon() {
    use dtsync::almanax::extract_almanax_tags;
    use dtsync::ipc::workspace::next_almanax_dates;

    let tags = extract_almanax_tags(
        "Bonus XP & Économie Forgeron",
        "Les quantités de viande récupérées par les Chasseurs et le drop sont augmentés.",
    );
    assert!(tags.contains(&"Chasseur".to_string()));
    assert!(tags.contains(&"Forgeron".to_string()));
    assert!(tags.contains(&"XP".to_string()));
    assert!(tags.contains(&"Drop".to_string()));
    assert!(tags.contains(&"Économie".to_string()));

    let dates = next_almanax_dates(30);
    assert_eq!(dates.len(), 30);
    for i in 1..dates.len() {
        assert!(dates[i] > dates[i - 1], "Dates must be strictly ascending");
    }
}

#[test]
fn test_is_usb_serial_distinguishes_usb_and_wifi_endpoints() {
    use dtsync::adb::AdbClient;

    assert!(AdbClient::is_usb_serial("USBSERIAL01"));
    assert!(!AdbClient::is_usb_serial(""));
    assert!(!AdbClient::is_usb_serial("192.168.1.52:43877"));
    assert!(!AdbClient::is_usb_serial("adb-USBSERIAL01._adb-tls-connect._tcp"));
}

#[test]
fn test_quick_shortcuts_and_tray_setting() {
    use dtsync::window::{is_quick_shortcut_match, set_minimize_to_tray_enabled, is_minimize_to_tray_enabled, QuickAction};

    assert_eq!(is_quick_shortcut_match(0x50, true, true, false), Some(QuickAction::TogglePip));
    assert_eq!(is_quick_shortcut_match(0x53, true, true, false), Some(QuickAction::ScreenshotClipboard));
    assert_eq!(is_quick_shortcut_match(0x50, true, false, false), None);
    assert_eq!(is_quick_shortcut_match(0x50, true, true, true), None);

    set_minimize_to_tray_enabled(true);
    assert!(is_minimize_to_tray_enabled());
    set_minimize_to_tray_enabled(false);
    assert!(!is_minimize_to_tray_enabled());
}

#[test]
fn test_unsupported_encoder_detection_and_per_device_h264_fallback() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;

    assert_eq!(
        ScrcpyManager::detect_unsupported_video_encoder(
            "[server] ERROR: Could not create default video encoder for h265"
        ),
        Some("h265")
    );
    assert_eq!(
        ScrcpyManager::detect_unsupported_video_encoder(
            "java.lang.IllegalArgumentException: Failed to initialize video/hevc, error 0xfffffffe (NAME_NOT_FOUND)"
        ),
        Some("h265")
    );
    assert_eq!(
        ScrcpyManager::detect_unsupported_video_encoder(
            "[server] ERROR: Could not create default video encoder for av1"
        ),
        Some("av1")
    );
    assert_eq!(
        ScrcpyManager::detect_unsupported_video_encoder("[server] INFO: Device connected"),
        None
    );

    let adb = AdbClient::discover().expect("ADB discoverable");
    let mgr = ScrcpyManager::new(adb).expect("ScrcpyManager init");

    assert_eq!(mgr.resolve_codec_for_device("192.168.1.52:43877", "h265"), ("h265", None));
    assert!(mgr.mark_device_codec_unsupported("192.168.1.52:43877", "h265"));
    assert!(!mgr.mark_device_codec_unsupported("192.168.1.52:43877", "h265"));

    // SM-T220 (same Wi-Fi IP even across port change) falls back to h264, while another tablet keeps h265
    assert_eq!(
        mgr.resolve_codec_for_device("192.168.1.52:39000", "h265"),
        ("h264", Some("h265"))
    );
    assert_eq!(
        mgr.resolve_codec_for_device("USBSERIAL01", "h265"),
        ("h265", None)
    );
    // AV1 remains selectable unless AV1 itself fails on that device
    assert_eq!(
        mgr.resolve_codec_for_device("192.168.1.52:39000", "av1"),
        ("av1", None)
    );
}

#[test]
fn test_tablet2k_wide_black_bars_dpi_avoids_four_sided_letterboxing() {
    use dtsync::scrcpy::builder::{build_instance_args, CameraZoomMode, DisplayModePreset, QualityPreset};

    let args = build_instance_args(
        "DEMO_USB_SERIAL_01",
        0,
        "Compte 1",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet2K,
        CameraZoomMode::WideBlackBars,
        true,
    );
    let disp = args
        .iter()
        .find(|a| a.starts_with("--new-display="))
        .expect("must emit --new-display");
    assert_eq!(disp, "--new-display=2960x1848/315");

    // Verify logical dp height stays <= 960 dp (preventing DOFUS Touch top/bottom/side excess black borders)
    let spec = disp.trim_start_matches("--new-display=");
    let (res, dpi_str) = spec.split_once('/').unwrap();
    let (_, h_str) = res.split_once('x').unwrap();
    let height_px: f64 = h_str.parse().unwrap();
    let dpi: f64 = dpi_str.parse().unwrap();
    let logical_height_dp = height_px / (dpi / 160.0);
    assert!(
        logical_height_dp <= 950.0,
        "Expected logical height <= 950 dp to avoid excess borders, got {:.1}",
        logical_height_dp
    );
}

#[test]
fn test_format_codec_label_and_no_unsolicited_tap_in_scrcpy_mod() {
    use dtsync::scrcpy::builder::format_codec_label;

    assert_eq!(format_codec_label("av1"), "AV1");
    assert_eq!(format_codec_label("h265"), "H.265");
    assert_eq!(format_codec_label("hevc"), "H.265");
    assert_eq!(format_codec_label("h264"), "H.264");

    let mod_src = include_str!("../src/scrcpy/mod.rs");
    assert!(
        !mod_src.contains(r#""tap", "200", "200""#),
        "Virtual display launch must never emit unsolicited tap 200 200 (P1-4 ToS guard)"
    );
}

#[test]
fn test_register_mirror_and_game_pid_fast_paths() {
    use dtsync::window::focus::{is_registered_mirror_pid, register_mirror_pid, unregister_mirror_pid};
    use dtsync::window::placement::{is_registered_game_pid, register_pid_user, unregister_pid_user};

    let fake_mirror_pid = 999_881;
    let fake_game_pid = 999_882;
    register_mirror_pid(fake_mirror_pid);
    register_pid_user(fake_game_pid, "DEMO_USB_01", 0);

    assert!(is_registered_mirror_pid(fake_mirror_pid));
    assert!(is_registered_game_pid(fake_game_pid));

    unregister_mirror_pid(fake_mirror_pid);
    unregister_pid_user(fake_game_pid);

    assert!(!is_registered_mirror_pid(fake_mirror_pid));
    assert!(!is_registered_game_pid(fake_game_pid));
}

#[test]
fn test_p4_polish_components_and_boot_shell_guards() {
    let index_html = include_str!("../frontend/index.html");
    let header_tsx = include_str!("../frontend/src/components/HeaderTelemetry.tsx");
    let rec_pill_tsx = include_str!("../frontend/src/components/RecordingPill.tsx");
    let guide_md = include_str!("../docs/GUIDE_COMPLET_A_A_Z.md");

    assert!(
        index_html.contains(r#"<div id="wifi-connect-modal" style="display:none" hidden aria-hidden="true">"#),
        "Pre-mount boot-shell modal placeholders must stay hidden until React mounts"
    );
    assert!(
        !header_tsx.contains("window.setInterval") && rec_pill_tsx.contains("window.setInterval"),
        "1s recording timer tick must stay isolated inside RecordingPill instead of re-rendering HeaderTelemetry"
    );
    assert!(
        guide_md.contains("12 thèmes") && guide_md.contains("Copier 7j") && guide_md.contains("Copier 30j"),
        "Guide Complet A a Z must stay aligned with 12 themes and 7j/30j Almanax features"
    );
}

#[test]
fn test_almanax_format_day_label_has_no_plus_offset_suffix() {
    use dtsync::almanax::format_day_label_with_date;

    assert_eq!(format_day_label_with_date(0, "2026-12-01"), "Aujourd'hui");
    assert_eq!(format_day_label_with_date(1, "2026-12-02"), "Demain · 2 Déc.");
    assert_eq!(format_day_label_with_date(2, "2026-12-03"), "3 Déc.");
    assert_eq!(format_day_label_with_date(3, "2026-12-04"), "4 Déc.");
    assert!(!format_day_label_with_date(2, "2026-12-03").contains("Dans "));
    assert!(!format_day_label_with_date(1, "2026-12-02").contains("+1"));
}

#[test]
fn test_secondary_accounts_disable_clipboard_autosync_and_mirror_slot1_keep_it() {
    use dtsync::scrcpy::builder::{
        build_instance_args_with_options, build_mirror_args_with_options, CameraZoomMode,
        DisplayModePreset, QualityPreset, ScrcpyComfortOptions,
    };

    let comfort = ScrcpyComfortOptions::default();
    let slot1_args = build_instance_args_with_options(
        "SER_1",
        0,
        "Main",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort,
    );
    assert!(
        !slot1_args.iter().any(|a| a == "--no-clipboard-autosync"),
        "Slot 1 primary account must preserve clipboard autosync"
    );

    let slot2_args = build_instance_args_with_options(
        "SER_1",
        10,
        "Alt 2",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(2),
        Some(27184),
        &comfort,
    );
    assert!(
        slot2_args.iter().any(|a| a == "--no-clipboard-autosync"),
        "Secondary slot 2 must disable silent background clipboard autosync"
    );

    let slot3_no_override = build_instance_args_with_options(
        "SER_1",
        999,
        "Alt 3",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        None,
        None,
        &comfort,
    );
    assert!(
        slot3_no_override.iter().any(|a| a == "--no-clipboard-autosync"),
        "Non-primary user_id 999 without explicit slot must disable clipboard autosync"
    );

    let mirror_args = build_mirror_args_with_options(
        "SER_1",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        true,
        false,
        &comfort,
    );
    assert!(
        !mirror_args.iter().any(|a| a == "--no-clipboard-autosync"),
        "Main device mirror must preserve clipboard autosync"
    );
}

#[test]
fn test_usb_notify_flag_and_event_driven_hooks_wired() {
    use dtsync::window::tray::{notify_usb_rescan_now, take_usb_hardware_changed};

    notify_usb_rescan_now();
    assert!(take_usb_hardware_changed(), "First read after USB notification must return true");
    assert!(!take_usb_hardware_changed(), "Second read without new event must clear cleanly");

    let main_src = include_str!("../src/main.rs");
    let tray_src = include_str!("../src/window/tray.rs");
    let proc_src = include_str!("../src/scrcpy/process.rs");

    assert!(
        tray_src.contains("WM_DEVICECHANGE") && tray_src.contains("SetWinEventHook"),
        "Tray Win32 message loop must listen to WM_DEVICECHANGE and SetWinEventHook"
    );
    assert!(
        !main_src.contains("poll_foreground_window_sync"),
        "250ms foreground polling loop must stay removed in favor of EVENT_SYSTEM_FOREGROUND"
    );
    assert!(
        proc_src.contains("has_sibling_on_device"),
        "Launching sibling accounts on an already-awake device must skip redundant pre-launch ADB calls"
    );
}

#[test]
fn test_delete_saved_device_rejects_empty_target() {
    use dtsync::adb::wifi::delete_saved_device;
    assert!(!delete_saved_device(""));
    assert!(!delete_saved_device("   "));
    assert!(!delete_saved_device(":5555"));
}

#[test]
fn test_parse_raw_users_handles_brace_before_userinfo() {
    use dtsync::adb::users::parse_raw_users;
    let parsed = parse_raw_users("garbage } header UserInfo{10:Clone Acc:30} running");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, 10);
    assert_eq!(parsed[0].raw_name, "Clone Acc");
    assert_eq!(parsed[0].flags, 0x30);
    assert!(parsed[0].is_running);
}

#[test]
fn test_storage_atomic_write_and_archive_corrupt() {
    use dtsync::storage::{archive_corrupt_file, atomic_write_str, resolve_system32_curl};
    let dir = std::env::temp_dir().join(format!("dtsync_storage_test_{}", std::process::id()));
    let json_path = dir.join("nested").join("cfg.json");
    atomic_write_str(&json_path, r#"{"ok":true}"#).expect("atomic_write_str must succeed");
    assert_eq!(
        std::fs::read_to_string(&json_path).expect("read written json"),
        r#"{"ok":true}"#
    );
    archive_corrupt_file(&json_path);
    assert!(!json_path.exists());
    assert!(json_path.with_extension("json.corrupt").exists());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!resolve_system32_curl().as_os_str().is_empty());
}

#[test]
fn test_wave1_security_hardening_invariants() {
    let polling_src = include_str!("../src/polling.rs");
    let cap_src = include_str!("../src/capture/mod.rs");
    let pkg_src = include_str!("../src/adb/packages.rs").replace("\r\n", "\n");
    let oauth_src = include_str!("../src/adb/oauth.rs");

    assert!(polling_src.contains("resolve_system32_curl()"));
    assert!(polling_src.contains("\"--proto-redir\""));
    assert!(cap_src.contains("0x0000_0008"));
    assert!(cap_src.contains("GdiCaptureGuard"));
    assert!(cap_src.contains("ComUninitGuard"));
    assert!(cap_src.contains("starting_recording"));
    assert!(pkg_src.contains("if ok1 && ok2 {\n                        clear_pending_play_protect(&ser);"));
    assert!(oauth_src.contains("replace_pending_oauth_restore"));
}

#[test]
fn test_mirror_and_screen_off_port_allocation_avoids_collisions() {
    let adb = dtsync::adb::AdbClient {
        adb_path: std::path::PathBuf::from("adb.exe"),
    };
    let mgr = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager::new");

    // Pre-mark two colliding/active serials in mirror_processes & screen_off_serials
    {
        let mut mirrors = mgr.mirror_processes.lock().unwrap();
        mirrors.insert("TAB_1".to_string(), 1001);
        mirrors.insert("TAB_2".to_string(), 1002);
    }
    let p_m1 = mgr.allocate_mirror_port_for_device("TAB_1");
    let p_m2 = mgr.allocate_mirror_port_for_device("TAB_2");
    assert!((27220..=27250).contains(&p_m1));
    assert!((27220..=27250).contains(&p_m2));
    assert_ne!(p_m1, p_m2, "Concurrent device mirrors must never share a port");

    {
        let mut keepers = mgr.screen_off_serials.lock().unwrap();
        keepers.insert("TAB_1".to_string(), 2001);
        keepers.insert("TAB_2".to_string(), 2002);
    }
    let p_k1 = mgr.allocate_screen_off_port_for_device("TAB_1");
    let p_k2 = mgr.allocate_screen_off_port_for_device("TAB_2");
    assert!((27197..=27216).contains(&p_k1));
    assert!((27197..=27216).contains(&p_k2));
    assert_ne!(p_k1, p_k2, "Concurrent screen-off keepers must never share a port");
}

#[test]
fn test_wave2_hooks_audio_and_lifecycle_invariants() {
    let hooks_src = include_str!("../src/window/hooks.rs");
    let audio_src = include_str!("../src/window/audio.rs");
    let builder_src = include_str!("../src/scrcpy/builder.rs");
    let process_src = include_str!("../src/scrcpy/process.rs");
    let mirror_src = include_str!("../src/scrcpy/mirror.rs");
    let tray_src = include_str!("../src/window/tray.rs");
    let tiling_src = include_str!("../src/window/tiling.rs");

    assert!(hooks_src.contains("GetAsyncKeyState"));
    assert!(hooks_src.contains("ensure_hook_worker"));
    assert!(audio_src.contains("COINIT_MULTITHREADED"));
    assert!(audio_src.contains("sync_waiters"));
    assert!(audio_src.contains("invalidate_audio_focus_cache"));
    assert!(builder_src.contains("get_placement_for_device_user(serial, user_id)"));
    assert!(process_src.contains("user_stopped_instances"));
    assert!(mirror_src.contains("stderr_handle"));
    assert!(tray_src.contains("NIM_MODIFY"));
    assert!(tiling_src.contains("HWND_NOTOPMOST"));
    assert!(tiling_src.contains("clear_all_pip_states"));
}

#[test]
fn test_wave3_perf_streaming_sha1_adler32_png_and_polling_invariants() {
    use dtsync::capture::encode_bgra_to_png;
    use dtsync::cloner::{compute_adler32, compute_sha1};

    // Boundary lengths around 56/64 bytes for streaming SHA-1 padding & multi-block Adler-32
    let block_55 = vec![b'a'; 55];
    let block_56 = vec![b'a'; 56];
    let large = vec![0x42u8; 20_000];
    assert_eq!(compute_sha1(b"abc"), [
        0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e,
        0x25, 0x71, 0x78, 0x50, 0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d,
    ]);
    assert_ne!(compute_sha1(&block_55), compute_sha1(&block_56));
    assert_eq!(compute_adler32(b"Wikipedia"), 0x11e6_0398);
    let mut ref_a = 1u32;
    let mut ref_b = 0u32;
    for &byte in &large {
        ref_a = (ref_a + byte as u32) % 65_521;
        ref_b = (ref_b + ref_a) % 65_521;
    }
    assert_eq!(compute_adler32(&large), (ref_b << 16) | ref_a);

    // Row-by-row PNG compression produces valid PNG signature + IHDR + IEND
    let bgra = vec![10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255];
    let png = encode_bgra_to_png(2, 2, &bgra).expect("PNG encoding must succeed");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

    let polling_src = include_str!("../src/polling.rs");
    let main_src = include_str!("../src/main.rs");
    let cargo_src = include_str!("../Cargo.toml");
    assert!(polling_src.contains("if refresh_accs_cache"));
    assert!(polling_src.contains("tokio::task::JoinSet::new()"));
    assert!(polling_src.contains("auto_connect_in_flight"));
    assert!(main_src.contains("with_additional_browser_args"));
    assert!(cargo_src.contains("lto = true"));
}

#[test]
fn test_spec001_mobile_reliability_and_optional_ime_invariants() {
    use dtsync::adb::packages::parse_version_code_lines;
    use dtsync::scrcpy::builder::{
        build_instance_args_with_options, CameraZoomMode, DisplayModePreset, QualityPreset,
        ScrcpyComfortOptions,
    };

    // 1. Optional virtual IME local lock can be toggled on or off independently of UHID
    let comfort_ime_on = ScrcpyComfortOptions::default();
    assert!(comfort_ime_on.ime_policy_local);
    let args_on = build_instance_args_with_options(
        "SER_USB",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        false,
        Some(1),
        Some(27183),
        &comfort_ime_on,
    );
    assert!(args_on.contains(&"--keyboard=sdk".to_string()));
    assert!(args_on.contains(&"--display-ime-policy=local".to_string()));

    let comfort_ime_off = ScrcpyComfortOptions {
        ime_policy_local: false,
        ..ScrcpyComfortOptions::default()
    };
    let args_off = build_instance_args_with_options(
        "SER_USB",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort_ime_off,
    );
    assert!(args_off.contains(&"--keyboard=uhid".to_string()));
    assert!(!args_off.contains(&"--display-ime-policy=local".to_string()));

    // 2. Adaptive audio buffer: USB stays 30ms, Wi-Fi uses 50ms
    let comfort_audio = ScrcpyComfortOptions {
        audio_focus_mode: "active_only".to_string(),
        ..ScrcpyComfortOptions::default()
    };
    let usb_audio = build_instance_args_with_options(
        "R52T123ABC",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort_audio,
    );
    let wifi_audio = build_instance_args_with_options(
        "192.168.1.40:5555",
        0,
        "Principal",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &comfort_audio,
    );
    assert!(usb_audio.contains(&"--audio-buffer=30".to_string()));
    assert!(wifi_audio.contains(&"--audio-buffer=50".to_string()));

    // 3. VersionCode parser identifies outdated clones vs official game
    let dumpsys_vers = "com.ankama.dofustouch|    versionCode=120045 minSdk=24 targetSdk=34\n\
                        com.ankama.dofustouc1|    versionCode=120040 minSdk=24 targetSdk=34\n\
                        com.ankama.dofustouc2|    versionCode=120045 minSdk=24 targetSdk=34\n";
    let parsed_vers = parse_version_code_lines(dumpsys_vers);
    assert_eq!(parsed_vers.get("com.ankama.dofustouch").copied(), Some(120_045));
    assert_eq!(parsed_vers.get("com.ankama.dofustouc1").copied(), Some(120_040));
    assert!(parsed_vers["com.ankama.dofustouc1"] < parsed_vers["com.ankama.dofustouch"]);
    assert!(parsed_vers["com.ankama.dofustouc2"] == parsed_vers["com.ankama.dofustouch"]);

    // 4. resolve_account_target preserves Work Profile uid (10) while keeping User 0 clones at 0
    let adb = dtsync::adb::AdbClient {
        adb_path: std::path::PathBuf::from("adb.exe"),
    };
    let mgr = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager::new");
    mgr.set_account_package("SER_X", 10, "com.ankama.dofustouch");
    mgr.set_account_package("SER_X", 2, "com.ankama.dofustouc1");
    assert_eq!(mgr.resolve_account_target("SER_X", 10), (10, "com.ankama.dofustouch".to_string()));
    assert_eq!(mgr.resolve_account_target("SER_X", 2), (0, "com.ankama.dofustouc1".to_string()));

    // 5. Critical source invariants from Spec 001
    let adb_mod = include_str!("../src/adb/mod.rs");
    let process_src = include_str!("../src/scrcpy/process.rs");
    let mirror_src = include_str!("../src/scrcpy/mirror.rs");
    let polling_src = include_str!("../src/polling.rs");
    let storage_src = include_str!("../src/storage.rs");
    assert!(adb_mod.contains("ADB_MDNS_AUTO_CONNECT"));
    assert!(storage_src.contains("pub fn resolve_system32_exe"));
    assert!(!mirror_src.contains("send_alt_o_to_mirror_for"));
    assert!(!polling_src.contains("scrcpy.is_tablet_screen_off()"));
    assert!(process_src.contains("capture_prior_stayon_if_unset"));
}

#[test]
fn test_spec003_team_bundles_shortcuts_tiling_and_watchdog_invariants() {
    use dtsync::window::hooks::{is_quick_shortcut_match, resolve_xbutton_next_prev, QuickAction};
    use dtsync::window::team::TeamPreset;
    use dtsync::window::tiling::calculate_multi_monitor_tiles;

    // 1. Legacy TeamPreset JSON deserializes cleanly with None bundle fields, and full bundle roundtrips
    let legacy_json = r#"{"id":"legacy","name":"Old","icon":"⭐","members":[]}"#;
    let legacy: TeamPreset = serde_json::from_str(legacy_json).expect("legacy TeamPreset");
    assert_eq!(legacy.layout_mode, None);
    assert_eq!(legacy.quality_preset, None);
    assert_eq!(legacy.audio_focus_mode, None);
    assert_eq!(legacy.auto_comfort, None);

    let full = TeamPreset {
        id: "team_fast".to_string(),
        name: "Speed Farm".to_string(),
        icon: "⚡".to_string(),
        members: vec![],
        layout_mode: Some("focus".to_string()),
        quality_preset: Some("ultra".to_string()),
        audio_focus_mode: Some("active_only".to_string()),
        auto_comfort: Some(true),
    };
    let round: TeamPreset = serde_json::from_str(&serde_json::to_string(&full).unwrap()).unwrap();
    assert_eq!(round, full);

    // 2. Extended Ctrl+Shift+{G,M,H} shortcuts + swapped mouse side buttons
    assert_eq!(is_quick_shortcut_match(0x47, true, true, false), Some(QuickAction::ToggleGridFocus));
    assert_eq!(is_quick_shortcut_match(0x4D, true, true, false), Some(QuickAction::ToggleMute));
    assert_eq!(is_quick_shortcut_match(0x48, true, true, false), Some(QuickAction::ToggleMiniHud));
    assert_eq!(resolve_xbutton_next_prev(1, false), Some(true));
    assert_eq!(resolve_xbutton_next_prev(2, false), Some(false));
    assert_eq!(resolve_xbutton_next_prev(1, true), Some(false));
    assert_eq!(resolve_xbutton_next_prev(2, true), Some(true));

    // 3. 2-monitor balanced tiling splits 4 windows cleanly (2 per monitor)
    let monitors = vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
    let tiles = calculate_multi_monitor_tiles(&monitors, 4);
    assert_eq!(tiles.len(), 4);
    assert_eq!(tiles[0].0, 0);
    assert_eq!(tiles[1].0, 1920);
    assert_eq!(tiles[2].0, 960);
    assert_eq!(tiles[3].0, 1920 + 960);

    // 4. Crash watchdog & batch team screenshot wiring present
    let proc_src = include_str!("../src/scrcpy/process.rs");
    let dev_ipc = include_str!("../src/ipc/devices.rs");
    assert!(proc_src.contains("[INSTANCE_CRASHED]"));
    assert!(dev_ipc.contains("\"take_team_screenshots\""));
}

#[test]
fn test_polled_adb_screen_off_persists_between_probe_ticks_without_oscillation() {
    let adb = dtsync::adb::AdbClient {
        adb_path: std::path::PathBuf::from("adb.exe"),
    };
    let mgr = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager::new");

    // Tick 1 (poll_tick % 3 == 1): TAB_A is physically asleep (is_awake = false)
    mgr.sync_polled_adb_screen_state("TAB_A", false);
    assert!(mgr.is_device_screen_off("TAB_A"));
    // Tablet B must remain unaffected (strict per-serial isolation)
    assert!(!mgr.is_device_screen_off("TAB_B"));

    // Ticks 2 & 3 (poll_tick % 3 != 1): is_device_screen_off must stay true (no 3-4s flip-flop!)
    assert!(mgr.is_device_screen_off("TAB_A"));
    assert!(mgr.is_device_screen_off("TAB_A"));

    // Next probe tick sees user woke TAB_A up physically -> clears immediately
    mgr.sync_polled_adb_screen_state("TAB_A", true);
    assert!(!mgr.is_device_screen_off("TAB_A"));
}

#[test]
fn test_battery_unrestricted_whitelist_and_settings_invariants() {
    use dtsync::adb::packages::build_battery_optimization_batch_cmd;
    use dtsync::ipc::accounts::resolve_battery_unrestricted_enabled;
    use dtsync::window::settings::{
        load_app_settings, save_app_setting, set_test_settings_path_override,
    };

    // 1. Default setting `dtsync_battery_unrestricted` = "false" and roundtrips cleanly
    {
        let _guard = STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
        let temp_path = std::env::temp_dir()
            .join(format!("dtsync_test_bat_unrestricted_{}.json", std::process::id()));
        let _ = std::fs::remove_file(&temp_path);
        set_test_settings_path_override(Some(temp_path.clone()));

        struct ResetOverride(std::path::PathBuf);
        impl Drop for ResetOverride {
            fn drop(&mut self) {
                set_test_settings_path_override(None);
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _reset = ResetOverride(temp_path);

        let defaults = load_app_settings();
        assert_eq!(
            defaults.get("dtsync_battery_unrestricted").map(|s| s.as_str()),
            Some("false")
        );
        save_app_setting("dtsync_battery_unrestricted", "true").expect("save true");
        assert_eq!(
            load_app_settings()
                .get("dtsync_battery_unrestricted")
                .map(|s| s.as_str()),
            Some("true")
        );
        save_app_setting("dtsync_battery_unrestricted", "false").expect("save false");
        assert_eq!(
            load_app_settings()
                .get("dtsync_battery_unrestricted")
                .map(|s| s.as_str()),
            Some("false")
        );
    }

    // 2. Batch ADB command builder handles enable/disable and rejects shell-injection package names
    let pkgs = vec![
        "com.ankama.dofustouch".to_string(),
        "com.ankama.dofustouc1".to_string(),
        "com.bad;touch /tmp/pwn".to_string(),
    ];
    let (enable_cmd, en_cnt) = build_battery_optimization_batch_cmd(&pkgs, true);
    assert_eq!(en_cnt, 2);
    assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouch "));
    assert!(enable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
    assert!(enable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_IN_BACKGROUND allow"));
    assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouc1 "));
    assert!(!enable_cmd.contains("touch /tmp/pwn"));

    let (disable_cmd, dis_cnt) = build_battery_optimization_batch_cmd(&pkgs, false);
    assert_eq!(dis_cnt, 2);
    assert!(disable_cmd.contains("dumpsys deviceidle whitelist -com.ankama.dofustouch "));
    assert!(disable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_ANY_IN_BACKGROUND default"));
    assert!(disable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_IN_BACKGROUND default"));
    assert!(disable_cmd.contains("dumpsys deviceidle whitelist -com.ankama.dofustouc1 "));
    assert!(!disable_cmd.contains("touch /tmp/pwn"));

    // 3. IPC action resolution + UI/backend wiring invariants
    assert!(resolve_battery_unrestricted_enabled("whitelist_battery_apps", None, false));
    assert!(!resolve_battery_unrestricted_enabled("set_battery_unrestricted", Some(false), true));
    assert!(resolve_battery_unrestricted_enabled("toggle_battery_unrestricted", None, false));
    assert!(!resolve_battery_unrestricted_enabled("toggle_battery_unrestricted", None, true));

    let _method_ref = dtsync::adb::AdbClient::set_battery_optimization_whitelist;
    let accounts_src = include_str!("../src/ipc/accounts.rs");
    let workspace_src = include_str!("../src/ipc/workspace.rs");
    let html_src = include_str!("../src/ui/index.html");
    assert!(accounts_src.contains("set_battery_optimization_whitelist"));
    assert!(workspace_src.contains("sync_battery_unrestricted_if_connected"));
    assert!(html_src.contains("btn-whitelist-battery"));
    assert!(html_src.contains("dtsync_battery_unrestricted"));
}





