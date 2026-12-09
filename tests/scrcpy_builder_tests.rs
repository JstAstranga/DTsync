mod common;

use dtsync::scrcpy::QualityPreset;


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
fn test_scrcpy_builder_uses_saved_placement_coordinates() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_scrcpy_builder_when_persistence_disabled_uses_clean_default() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_scrcpy_builder_maximized_saved_placement_uses_clean_defaults() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_calibrated_scrcpy_bitrates_and_zero_buffer() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_ultra_120_fps_instance_args_and_preset() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_scrcpy_builder_unique_ports_per_user() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_power_off_tablet_method_exists_and_callable() {
    let adb = dtsync::adb::AdbClient::discover().expect("ADB must be discoverable");
    let scrcpy = dtsync::scrcpy::ScrcpyManager::new(adb).expect("ScrcpyManager must initialize");
    // Method must be safe to call with empty or test serial
    let res = scrcpy.power_off_tablet("");
    assert!(res.is_ok());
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
        ..ScrcpyComfortOptions::default()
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
        ..ScrcpyComfortOptions::default()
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
    let polling_src = include_str!("../src/polling/mod.rs");
    let polling_recovery_src = include_str!("../src/polling/recovery.rs");
    let storage_src = include_str!("../src/storage.rs");
    assert!(adb_mod.contains("ADB_MDNS_AUTO_CONNECT"));
    assert!(storage_src.contains("pub fn resolve_system32_exe"));
    assert!(!mirror_src.contains("send_alt_o_to_mirror_for"));
    assert!(
        !polling_src.contains("scrcpy.is_tablet_screen_off()")
            && !polling_recovery_src.contains("scrcpy.is_tablet_screen_off()")
    );
    assert!(process_src.contains("capture_prior_stayon_if_unset"));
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
fn test_v13_mirror_policy_hotkey_settings_isolation_and_serial_validation() {
    use dtsync::ipc::is_valid_adb_serial;
    use dtsync::scrcpy::builder::{
        build_mirror_args_with_options_and_port, normalize_mirror_screen_policy,
        DisplayModePreset, QualityPreset, ScrcpyComfortOptions,
    };
    use dtsync::window::hooks::{resolve_cycle_or_slot_vk, CycleOrSlotHotkey};
    use dtsync::window::settings::get_settings_path;

    // 1. Mirror screen policy normalization and --turn-screen-off gating
    assert_eq!(normalize_mirror_screen_policy("keep_on"), "keep_on");
    assert_eq!(normalize_mirror_screen_policy("after_unlock"), "after_unlock");
    assert_eq!(normalize_mirror_screen_policy("immediate"), "immediate");
    assert_eq!(normalize_mirror_screen_policy("unknown_mode"), "keep_on");

    let keep_on_comfort = ScrcpyComfortOptions {
        mirror_screen_policy: "keep_on".to_string(),
        ..ScrcpyComfortOptions::default()
    };
    let args_keep = build_mirror_args_with_options_and_port(
        "R9WT30ABCDE",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        true,
        false,
        &keep_on_comfort,
        None,
    );
    assert!(!args_keep.contains(&"--turn-screen-off".to_string()));

    let after_unlock_comfort = ScrcpyComfortOptions {
        mirror_screen_policy: "after_unlock".to_string(),
        ..ScrcpyComfortOptions::default()
    };
    let args_after = build_mirror_args_with_options_and_port(
        "R9WT30ABCDE",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        true,
        false,
        &after_unlock_comfort,
        None,
    );
    assert!(!args_after.contains(&"--turn-screen-off".to_string()));

    let immediate_comfort = ScrcpyComfortOptions {
        mirror_screen_policy: "immediate".to_string(),
        ..ScrcpyComfortOptions::default()
    };
    let args_imm_unlocked = build_mirror_args_with_options_and_port(
        "R9WT30ABCDE",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        true,
        false,
        &immediate_comfort,
        None,
    );
    assert!(args_imm_unlocked.contains(&"--turn-screen-off".to_string()));

    let args_imm_locked = build_mirror_args_with_options_and_port(
        "R9WT30ABCDE",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        true,
        true,
        &immediate_comfort,
        None,
    );
    assert!(!args_imm_locked.contains(&"--turn-screen-off".to_string()));

    // 2. Alt+F4 and Alt+Cycle never get hijacked as slot switches or cycle hotkeys
    assert_eq!(resolve_cycle_or_slot_vk(0x73, false), Some(CycleOrSlotHotkey::Slot(4)));
    assert_eq!(resolve_cycle_or_slot_vk(0x73, true), None);
    assert_eq!(resolve_cycle_or_slot_vk(0xDE, false), Some(CycleOrSlotHotkey::Cycle));
    assert_eq!(resolve_cycle_or_slot_vk(0xDE, true), None);

    // 3. Test runner binary never writes into user %LOCALAPPDATA%\DTSync\app_settings.json
    let settings_path = get_settings_path();
    let settings_str = settings_path.to_string_lossy().to_lowercase();
    assert!(
        settings_str.contains("dtsync_test_settings_"),
        "Test settings must stay isolated in temp dir, got: {}",
        settings_path.display()
    );

    // 4. ADB serial IPC validator accepts legitimate transports and rejects shell/flag injection
    assert!(is_valid_adb_serial("R9WT30ABCDE"));
    assert!(is_valid_adb_serial("192.168.1.40:5555"));
    assert!(is_valid_adb_serial("adb-R9WT30-123._adb-tls-connect._tcp"));
    assert!(is_valid_adb_serial("all"));
    assert!(!is_valid_adb_serial(""));
    assert!(!is_valid_adb_serial("-H 127.0.0.1"));
    assert!(!is_valid_adb_serial("dev;calc.exe"));
    assert!(!is_valid_adb_serial("dev|whoami"));
    assert!(!is_valid_adb_serial("dev space"));
    assert!(!is_valid_adb_serial("dev\nevil"));
}

#[test]
fn test_v131_opt_in_defaults_gpu_decode_and_overlay_colorref() {
    use dtsync::scrcpy::builder::{build_instance_args_with_options, ScrcpyComfortOptions};
    use dtsync::scrcpy::{CameraZoomMode, DisplayModePreset, QualityPreset};
    use dtsync::window::audio::is_audio_ping_glow_enabled;
    use dtsync::window::overlay::colorref_to_rgb;
    use dtsync::window::preview_dock::is_preview_dock_enabled;

    // 1. Preview dock and audio ping glow default strictly OFF (opt-in)
    assert!(!is_preview_dock_enabled());
    assert!(!is_audio_ping_glow_enabled());

    // 2. COLORREF (0x00BBGGRR) converts accurately to 0x00RRGGBB
    assert_eq!(colorref_to_rgb(0x0090C92C), 0x002CC990);

    // 3. Default ScrcpyComfortOptions enables D3D11VA zero-copy GPU decode and keeps MediaTek/flex opt-in OFF
    let defaults = ScrcpyComfortOptions::default();
    assert!(defaults.render_driver_d3d11);
    assert!(!defaults.low_latency_encoder);
    assert!(!defaults.flex_display);

    let args = build_instance_args_with_options(
        "R52T123",
        0,
        "Compte 1",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &defaults,
    );
    assert!(args.contains(&"--render-driver=direct3d11".to_string()));
    assert!(args.contains(&"--hwdec=auto".to_string()));
    assert!(!args.contains(&"--flex-display".to_string()));

    // 4. WebView2 NavigateToString passes `data:text/html;charset=utf-8;base64,...` to navigation handler
    let main_src = include_str!("../src/main.rs");
    assert!(
        main_src.contains("data:text/html;"),
        "WebView2 navigation allowlist must allow data:text/html; for NavigateToString"
    );
}

#[test]
fn test_round2_opt_in_features_scrcpy_flags_and_security_bounds() {
    use dtsync::scrcpy::builder::{
        build_instance_args_with_options, build_mirror_args_with_options_and_port,
        ScrcpyComfortOptions,
    };
    use dtsync::scrcpy::{CameraZoomMode, DisplayModePreset, QualityPreset};
    use dtsync::window::focus::is_streamer_privacy_enabled;

    // 1. All Round 2 optional features default strictly OFF
    let defaults = ScrcpyComfortOptions::default();
    assert!(!defaults.anti_right_click_back);
    assert!(!defaults.isolate_clipboard);
    assert!(!is_streamer_privacy_enabled());

    // 2. Opt-in anti-right-click-back + isolate-clipboard emit exact scrcpy flags
    let opted = ScrcpyComfortOptions {
        anti_right_click_back: true,
        isolate_clipboard: true,
        ..ScrcpyComfortOptions::default()
    };
    let inst_args = build_instance_args_with_options(
        "R52XB01KFAE",
        0,
        "Compte 1",
        QualityPreset::Performance,
        "h264",
        DisplayModePreset::Tablet1080p,
        CameraZoomMode::Normal,
        true,
        Some(1),
        Some(27183),
        &opted,
    );
    assert!(inst_args.contains(&"--mouse-bind=----:bhsn".to_string()));
    assert!(inst_args.contains(&"--no-clipboard-autosync".to_string()));

    let mirror_args = build_mirror_args_with_options_and_port(
        "R52XB01KFAE",
        QualityPreset::Performance,
        "h265",
        DisplayModePreset::Tablet2K,
        true,
        false,
        &opted,
        Some(27220),
    );
    assert!(mirror_args.contains(&"--mouse-bind=----:bhsn".to_string()));
    assert!(mirror_args.contains(&"--no-clipboard-autosync".to_string()));

    // 3. Security & lifecycle invariants
    let ws_config_src = include_str!("../src/ipc/workspace/config_io.rs");
    let ws_almanax_src = include_str!("../src/ipc/workspace/almanax_sync.rs");
    let bootstrap_src = include_str!("../src/app_bootstrap.rs");
    let event_loop_src = include_str!("../src/event_loop.rs");
    let proc_win32_src = include_str!("../src/scrcpy/process_win32.rs");
    assert!(ws_config_src.contains("MAX_IMPORT_BYTES"));
    assert!(ws_almanax_src.contains("atomic_write_str"));
    assert!(event_loop_src.contains("restore_tablet_dnd_if_saved"));
    assert!(bootstrap_src.contains("DTSync_SingleInstance_Mutex"));
    assert!(proc_win32_src.contains("ignore_ctrl_break_handler"));
    assert!(!proc_win32_src.contains("GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, 0)"));
}

#[tokio::test]
async fn test_m2_lifecycle_mirror_relaunch_and_win32_invariants() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;

    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("adb.exe"),
    };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    let relaunched = scrcpy.restart_active_mirrors(None).await;
    assert!(relaunched.is_empty());

    let proc_win32_src = include_str!("../src/scrcpy/process_win32.rs");
    let proc_src = include_str!("../src/scrcpy/process.rs");
    let event_loop_src = include_str!("../src/event_loop.rs");
    let wifi_pair_src = include_str!("../src/ipc/devices/wifi_pairing.rs");
    let launch_src = include_str!("../src/ipc/accounts/launch.rs");
    let capture_src = include_str!("../src/capture/mod.rs");

    assert!(proc_win32_src.contains("SW_MAXIMIZE"));
    assert!(proc_src.contains("restore_tablet_dnd_if_saved"));
    assert!(event_loop_src.contains("restore_bypass_charging_if_saved"));
    assert!(wifi_pair_src.contains("env_remove(\"ADB_MDNS_OPENSCREEN\")"));
    assert!(launch_src.contains("apply_and_relaunch"));
    assert!(launch_src.contains("restart_active_mirrors"));
    assert!(capture_src.contains("27290u16..=27299u16"));
    assert!(!capture_src.contains("--port=27255"));
}

#[tokio::test]
async fn test_apply_and_relaunch_restarts_account_scrcpy_and_mirrors_not_restart_game() {
    use dtsync::adb::AdbClient;
    use dtsync::scrcpy::ScrcpyManager;

    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("adb.exe"),
    };
    let scrcpy = ScrcpyManager::new(adb).unwrap();
    let relaunched = scrcpy
        .restart_active_accounts(None, |uid| format!("User {}", uid), None)
        .await;
    assert!(relaunched.is_empty());

    let launch_src = include_str!("../src/ipc/accounts/launch.rs");
    let apply_start = launch_src
        .find("\"apply_and_relaunch\" =>")
        .expect("apply_and_relaunch arm must exist");
    let apply_end = launch_src[apply_start..]
        .find("\"stop_account\" =>")
        .map(|off| apply_start + off)
        .expect("stop_account arm must follow apply_and_relaunch");
    let apply_arm = &launch_src[apply_start..apply_end];

    assert!(
        apply_arm.contains("restart_active_accounts"),
        "apply_and_relaunch must restart account scrcpy processes via restart_active_accounts"
    );
    assert!(
        apply_arm.contains("restart_active_mirrors"),
        "apply_and_relaunch must restart active mirrors via restart_active_mirrors"
    );
    assert!(
        !apply_arm.contains("restart_game"),
        "apply_and_relaunch must NOT merely call restart_game (adb am start without restarting scrcpy.exe)"
    );

    let lifecycle_src = include_str!("../src/scrcpy/lifecycle.rs");
    let fn_start = lifecycle_src
        .find("pub async fn restart_active_accounts")
        .expect("restart_active_accounts must exist in scrcpy/lifecycle.rs");
    let fn_body = &lifecycle_src[fn_start..];
    assert!(fn_body.contains("stop_device_instance_inner"));
    assert!(fn_body.contains("terminate_tracked_pids_gracefully"));
    assert!(fn_body.contains("launch_instance_with_slot"));
}
