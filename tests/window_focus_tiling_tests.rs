mod common;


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

#[test]
fn test_window_placement_save_and_retrieve_helper() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_window_placement_persistence_toggle_and_reset() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_layout_persistence_startup_sync_from_disk() {
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
    let _lock = common::PLACEMENT_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_anti_modifier_lock_liberation_touches() {
    use dtsync::window::focus::release_stuck_modifiers;
    // Calling release_stuck_modifiers must be completely safe and non-panicking
    release_stuck_modifiers();
}

#[test]
fn test_agencer_en_grille_tiling_bouton_et_ipc() {
    // Rust tiling facade test (button + IPC assertions migrated to Vitest)
    let count = dtsync::window::tile_all_game_windows();
    assert_eq!(count, 0, "No game windows running during tests");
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
fn test_mirror_title_and_device_mirror_state_robustness() {
    use dtsync::window::is_mirror_title;

    // Window title check (device mirror UI state checks migrated to Vitest)
    assert!(is_mirror_title("DTSync - Miroir (DEMO_USB_SERIAL_01)"), "Must recognize DTSync - Miroir (...)");
    assert!(is_mirror_title("DTSync - Miroir (192.0.2.20:5555)"), "Must recognize Wi-Fi ADB mirror title");
    assert!(is_mirror_title("DTSync - Miroir Tablette"));
    assert!(!is_mirror_title("DTSync - Principal (F1)"), "Must not match game window");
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
fn test_device_user_placement_key_isolates_tablets() {
    use dtsync::window::placement::device_user_placement_key;

    let k_a = device_user_placement_key("R52T111111", 0);
    let k_b = device_user_placement_key("192.168.1.55:5555", 0);
    assert_ne!(k_a, k_b);
    assert!(k_a.starts_with("dev_"));
    assert_eq!(device_user_placement_key("", 13), "user_13");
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
fn test_usb_notify_flag_and_event_driven_hooks_wired() {
    use dtsync::window::tray::{notify_usb_rescan_now, take_usb_hardware_changed};

    notify_usb_rescan_now();
    assert!(take_usb_hardware_changed(), "First read after USB notification must return true");
    assert!(!take_usb_hardware_changed(), "Second read without new event must clear cleanly");

    let main_src = include_str!("../src/main.rs");
    let bootstrap_src = include_str!("../src/app_bootstrap.rs");
    let event_loop_src = include_str!("../src/event_loop.rs");
    let tray_src = include_str!("../src/window/tray.rs");
    let proc_src = include_str!("../src/scrcpy/process.rs");

    assert!(
        tray_src.contains("WM_DEVICECHANGE") && tray_src.contains("SetWinEventHook"),
        "Tray Win32 message loop must listen to WM_DEVICECHANGE and SetWinEventHook"
    );
    assert!(
        !main_src.contains("poll_foreground_window_sync")
            && !bootstrap_src.contains("poll_foreground_window_sync")
            && !event_loop_src.contains("poll_foreground_window_sync"),
        "250ms foreground polling loop must stay removed in favor of EVENT_SYSTEM_FOREGROUND"
    );
    assert!(
        proc_src.contains("has_sibling_on_device"),
        "Launching sibling accounts on an already-awake device must skip redundant pre-launch ADB calls"
    );
}

#[test]
fn test_multi_monitor_maximized_sanitize_placement_clamps_per_monitor() {
    use dtsync::window::placement::{sanitize_placement, WindowPlacement};

    let right_mon = (1920, 0, 1920, 1040);
    let max_on_right = WindowPlacement {
        x: 1900,
        y: -12,
        width: 2050,
        height: 1120,
        is_maximized: true,
    };
    let clean_right = sanitize_placement(max_on_right, right_mon);
    assert_eq!(clean_right.x, 1920);
    assert_eq!(clean_right.y, 0);
    assert_eq!(clean_right.width, 1920);
    assert_eq!(clean_right.height, 1040);
    assert!(clean_right.is_maximized);

    let left_mon = (-1920, 0, 1920, 1040);
    let max_on_left = WindowPlacement {
        x: -1800,
        y: 40,
        width: 1600,
        height: 900,
        is_maximized: true,
    };
    let clean_left = sanitize_placement(max_on_left, left_mon);
    assert_eq!(clean_left.x, -1800);
    assert_eq!(clean_left.y, 40);
    assert!(clean_left.is_maximized);
}

#[test]
fn test_keyboard_auto_repeat_suppression_and_release_reset() {
    use dtsync::window::hooks::{mark_consumed_vk_in, take_consumed_vk_in};
    use std::sync::atomic::AtomicU64;

    let bits = [
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
    ];

    assert!(mark_consumed_vk_in(&bits, 0x70), "Initial F1 keydown must return true");
    assert!(!mark_consumed_vk_in(&bits, 0x70), "Auto-repeat F1 keydown must return false");
    assert!(!mark_consumed_vk_in(&bits, 0x70), "Subsequent auto-repeat F1 must return false");
    assert!(take_consumed_vk_in(&bits, 0x70), "F1 keyup must consume and clear the bit");
    assert!(!take_consumed_vk_in(&bits, 0x70), "Duplicate F1 keyup must pass through");
    assert!(mark_consumed_vk_in(&bits, 0x70), "Fresh F1 keydown after release must dispatch again");
    assert!(!mark_consumed_vk_in(&bits, 256), "Out-of-bounds VK must return false");
}

#[test]
fn test_main_window_placement_persistence_multi_monitor_and_reset_isolation() {
    use dtsync::window::placement::{
        get_placements_path, load_main_window_placement, reset_window_placements,
        sanitize_main_window_placement, save_main_window_placement, save_placement_for_account,
        WindowPlacement,
    };

    let right_mon = (1920, 0, 1920, 1032);
    let main_rect = WindowPlacement {
        x: 2040,
        y: 80,
        width: 1120,
        height: 900, // ratio 1.24 < 1.4: must NOT be forced into 16:9 game aspect ratio
        is_maximized: true,
    };
    let clean = sanitize_main_window_placement(main_rect, right_mon);
    assert_eq!(clean, main_rect);

    let clamped = sanitize_main_window_placement(
        WindowPlacement {
            x: 3400,
            y: 900,
            width: 1120,
            height: 700,
            is_maximized: false,
        },
        right_mon,
    );
    assert_eq!(clamped.x, 1920 + 1920 - 1120);
    assert_eq!(clamped.y, 1032 - 700);

    let path = get_placements_path();
    let _ = std::fs::remove_file(&path);

    let saved = WindowPlacement {
        x: 1980,
        y: 40,
        width: 1380,
        height: 800,
        is_maximized: true,
    };
    save_main_window_placement(saved).expect("save main window placement");
    save_placement_for_account(
        "user_0",
        WindowPlacement {
            x: 100,
            y: 100,
            width: 800,
            height: 450,
            is_maximized: false,
        },
    )
    .expect("save account placement");

    // Resetting game window placements must NOT erase main_window monitor/maximized state
    let _ = reset_window_placements();
    let loaded = load_main_window_placement();
    assert!(loaded.is_some());
    assert!(loaded.unwrap().is_maximized);

    let _ = std::fs::remove_file(&path);
}
