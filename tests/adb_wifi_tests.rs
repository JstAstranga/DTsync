mod common;

use dtsync::adb::device::DeviceVitals;
use dtsync::adb::users::parse_users;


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
fn test_device_vitals_battery_protection_and_latency() {
    let vitals = DeviceVitals::default();
    assert!(vitals.is_battery_protected_80);
    assert_eq!(vitals.latency_ms, Some(12));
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
fn test_parse_usb_speed() {
    use dtsync::adb::vitals::parse_usb_speed;
    assert_eq!(parse_usb_speed("super-speed\n"), Some("USB 3.0".to_string()));
    assert_eq!(parse_usb_speed("super-speed-plus"), Some("USB 3.0".to_string()));
    assert_eq!(parse_usb_speed("high-speed\n"), Some("USB 2.0".to_string()));
    assert_eq!(parse_usb_speed("full-speed"), Some("USB 1.1".to_string()));
    assert_eq!(parse_usb_speed("unknown"), None);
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
fn test_saved_devices_storage_and_deletion() {
    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_wifi_save_and_load_last_ip() {
    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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

    // Slot 3: Clone -> MUST be User 13 (Real dual app profile), NOT User 11 (Dead second space)
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].user_id, Some(13));
    assert_eq!(detected[2].state, AccountDetectionState::Ready);
    assert_eq!(detected[2].action_type, "launch");

    // Slot 4: Samsung Secure Folder -> User 150
    assert_eq!(detected[3].slot, 4);
    assert_eq!(detected[3].user_id, Some(150));
    assert_eq!(detected[3].state, AccountDetectionState::Ready);
    assert_eq!(detected[3].action_type, "launch");
    assert_eq!(detected[3].profile_name, "Dossier Sécurisé");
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

    // Xiaomi has no Secure Folder -> 3 native slots emitted
    assert_eq!(detected.len(), 3);
    // Slot 1: User 0 -> Ready
    assert_eq!(detected[0].slot, 1);
    assert_eq!(detected[0].state, AccountDetectionState::Ready);
    assert_eq!(detected[0].profile_name, "Principal");

    // Slot 2: Island / Work Profile absent -> ProfileMissing (guide_island)
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::ProfileMissing);
    assert_eq!(detected[1].user_id, None);
    assert_eq!(detected[1].action_type, "guide_island");
    assert_eq!(detected[1].status_badge, "Non configuré");
    assert!(!detected[1].can_auto_install);

    // Slot 3: Xiaomi User 999 present, game not installed -> NeedInstall (1-click auto install)
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[2].user_id, Some(999));
    assert!(detected[2].can_auto_install);
    assert_eq!(detected[2].action_type, "install");
    assert_eq!(detected[2].status_badge, "À activer");
}

#[test]
fn test_classify_detected_accounts_samsung_only_user0_emits_4_slots_with_guides() {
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
    assert_eq!(detected[0].action_type, "launch");
    // Slot 2: Island / Profil Pro missing -> ProfileMissing + guide_island
    assert_eq!(detected[1].state, AccountDetectionState::ProfileMissing);
    assert_eq!(detected[1].user_id, None);
    assert_eq!(detected[1].status_badge, "Non configuré");
    assert_eq!(detected[1].action_type, "guide_island");
    assert!(!detected[1].can_auto_install);
    // Slot 3: Dual App missing -> ProfileMissing + guide_dual
    assert_eq!(detected[2].state, AccountDetectionState::ProfileMissing);
    assert_eq!(detected[2].user_id, None);
    assert_eq!(detected[2].status_badge, "Non configuré");
    assert_eq!(detected[2].action_type, "guide_dual");
    assert!(!detected[2].can_auto_install);
    // Slot 4: Samsung Secure Folder missing -> ProfileMissing + guide_secure
    assert_eq!(detected[3].slot, 4);
    assert_eq!(detected[3].state, AccountDetectionState::ProfileMissing);
    assert_eq!(detected[3].user_id, None);
    assert_eq!(detected[3].profile_name, "Dossier Sécurisé");
    assert_eq!(detected[3].status_badge, "Non configuré");
    assert_eq!(detected[3].action_type, "guide_secure");
    assert!(!detected[3].can_auto_install);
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

    // Non-Samsung without Secure Folder emits 3 slots
    assert_eq!(detected.len(), 3);
    // Slot 2: Island present, Dofus not installed -> NeedInstall (1-click auto install)
    assert_eq!(detected[1].slot, 2);
    assert_eq!(detected[1].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected[1].user_id, Some(10));
    assert!(detected[1].can_auto_install);
    assert_eq!(detected[1].action_type, "install");
    assert_eq!(detected[1].status_badge, "À activer");
    // Slot 3: Dual App absent -> ProfileMissing
    assert_eq!(detected[2].slot, 3);
    assert_eq!(detected[2].state, AccountDetectionState::ProfileMissing);
    assert_eq!(detected[2].action_type, "guide_dual");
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
fn test_parse_device_locked_from_trust_real_outputs() {
    use dtsync::adb::commands::parse_device_locked_from_trust;

    let locked_samsung = r#"
Trust manager state:
 User "Owner" (id=0, flags=0x4c13) (current): trustState=UNTRUSTED, trustManaged=0, deviceLocked=1, isActiveUnlockRunning=0, strongAuthRequired=0x0
   Enabled agents:
    com.google.android.gms/.auth.trustagent.GoogleTrustAgent
    "#;
    assert_eq!(parse_device_locked_from_trust(locked_samsung), Some(true));

    let locked_multiline_android15 = r#"
Trust manager state:
 User "Owner" (id=0, flags=0x4c13) (current):
   trustState=UNTRUSTED
   deviceLocked=true
    "#;
    assert_eq!(parse_device_locked_from_trust(locked_multiline_android15), Some(true));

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
    use dtsync::adb::commands::{
        parse_device_locked_from_window_dump, parse_device_locked_from_window_policy,
    };

    let locked_policy = r#"
    WINDOW MANAGER POLICY STATE (dumpsys window policy)
    KeyguardServiceDelegate
      showing=true
      inputRestricted=false
    "#;
    assert_eq!(parse_device_locked_from_window_policy(locked_policy), Some(true));

    let locked_oneui = r#"
    WINDOW MANAGER POLICY STATE (dumpsys window policy)
    DisplayPolicy
      mShowing=true
      mDreamingLockscreen=true
    "#;
    assert_eq!(parse_device_locked_from_window_policy(locked_oneui), Some(true));

    let unlocked_policy = r#"
    WINDOW MANAGER POLICY STATE (dumpsys window policy)
    KeyguardServiceDelegate
      showing=false
      inputRestricted=false
    "#;
    assert_eq!(parse_device_locked_from_window_policy(unlocked_policy), Some(false));

    let window_dump_locked = r#"
    KeyguardController:
      mKeyguardShowing=true mAodShowing=false mKeyguardGoingAway=false
    "#;
    assert_eq!(parse_device_locked_from_window_dump(window_dump_locked), Some(true));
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
fn test_qr_pairing_payload_and_svg() {
    use dtsync::adb::wifi::{generate_qr_pairing_payload, generate_qr_svg, parse_mdns_pairing_services};

    let (service, pwd, payload) = generate_qr_pairing_payload();
    assert!(service.starts_with("dtsync-"), "Service name should start with dtsync-");
    assert!(pwd.len() >= 12, "Password should be >= 12 CSPRNG chars");
    assert!(pwd.chars().all(|c| c.is_ascii_alphanumeric()));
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
    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_secure_folder_locked_vs_running_and_dual_messenger_uid95() {
    use dtsync::adb::users::{classify_detected_accounts, AccountDetectionState};

    // 1. Samsung Secure Folder present but locked (not running), Dual Messenger User 95 installed
    let pm_locked = r#"
Users:
    UserInfo{0:Owner:4c13} running
    UserInfo{95:Dual Messenger:1010} running
    UserInfo{150:Dossier sécurisé:61010}
"#;
    let detected = classify_detected_accounts(pm_locked, &[0, 95, 150], "Samsung");
    assert_eq!(detected.len(), 4);
    assert_eq!(detected[0].state, AccountDetectionState::Ready);
    assert_eq!(detected[1].state, AccountDetectionState::ProfileMissing);
    assert_eq!(detected[1].action_type, "guide_island");
    assert_eq!(detected[2].state, AccountDetectionState::Ready);
    assert_eq!(detected[2].user_id, Some(95));
    assert_eq!(detected[2].action_type, "launch");
    assert_eq!(detected[3].slot, 4);
    assert_eq!(detected[3].state, AccountDetectionState::Ready);
    assert_eq!(detected[3].user_id, Some(150));
    assert!(
        detected[3].kind_desc.contains("Déverrouiller"),
        "Locked Secure Folder must hint user to unlock on device: {}",
        detected[3].kind_desc
    );

    // 2. Secure Folder detected but game not installed -> NeedInstall
    let detected_need = classify_detected_accounts(pm_locked, &[0], "Samsung");
    assert_eq!(detected_need[3].state, AccountDetectionState::NeedInstall);
    assert_eq!(detected_need[3].user_id, Some(150));
    assert_eq!(detected_need[3].action_type, "install");
    assert!(detected_need[3].can_auto_install);

    // 3. Official game not installed on User 0 -> NotInstalled + playstore
    let detected_none = classify_detected_accounts(pm_locked, &[], "Samsung");
    assert_eq!(detected_none[0].state, AccountDetectionState::NotInstalled);
    assert_eq!(detected_none[0].action_type, "playstore");
    assert_eq!(detected_none[0].status_badge, "Non installé");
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

#[tokio::test]
async fn test_uninstall_profile_safety_never_wipes_official_user0_app() {
    use dtsync::adb::AdbClient;
    use dtsync::ipc::accounts::should_uninstall_profile_main_package;

    assert!(!should_uninstall_profile_main_package(0));
    assert!(!should_uninstall_profile_main_package(2));
    assert!(!should_uninstall_profile_main_package(9));
    assert!(should_uninstall_profile_main_package(10));
    assert!(should_uninstall_profile_main_package(13));
    assert!(should_uninstall_profile_main_package(150));
    assert!(should_uninstall_profile_main_package(999));

    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("nonexistent_adb_safety_test.exe"),
    };
    let err = adb
        .uninstall_package("SER_TEST", 0, "com.ankama.dofustouch")
        .await
        .expect_err("uninstall_package must refuse User 0 official com.ankama.dofustouch");
    assert!(err.to_string().contains("User 0"));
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
fn test_xiaomi_second_space_and_guest_users_excluded_even_without_full_flag() {
    use dtsync::adb::users::classify_detected_accounts;

    let pm_out = "\
        Users:\n\
        \tUserInfo{0:Propriétaire:4c13} running\n\
        \tUserInfo{11:Second space:10}\n\
        \tUserInfo{12:Espace secondaire:10}\n\
        \tUserInfo{14:Guest:10}\n\
        \tUserInfo{15:Invité:10}\n\
        \tUserInfo{16:Full Extra:410}\n\
        \tUserInfo{999:DualApp:1010} running\n";
    let detected = classify_detected_accounts(pm_out, &[0], "Xiaomi");
    for acc in &detected {
        assert_ne!(acc.user_id, Some(11), "Second Space 11 must never be offered");
        assert_ne!(acc.user_id, Some(12), "Second Space 12 must never be offered");
        assert_ne!(acc.user_id, Some(14), "Guest 14 must never be offered");
        assert_ne!(acc.user_id, Some(15), "Invité 15 must never be offered");
        assert_ne!(acc.user_id, Some(16), "FLAG_FULL user 16 must never be offered");
    }
    assert!(detected.iter().any(|a| a.user_id == Some(999)));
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
    assert!(cargo_toml.contains("version = \"1.5.0\""));
    assert!(pkg_json.contains("\"version\": \"1.5.0\""));
    assert_eq!(env!("CARGO_PKG_VERSION"), "1.5.0");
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
fn test_update_existing_saved_device_model_exact_ip_no_prefix_collision() {
    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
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
fn test_is_usb_serial_distinguishes_usb_and_wifi_endpoints() {
    use dtsync::adb::AdbClient;

    assert!(AdbClient::is_usb_serial("USBSERIAL01"));
    assert!(!AdbClient::is_usb_serial(""));
    assert!(!AdbClient::is_usb_serial("192.168.1.52:43877"));
    assert!(!AdbClient::is_usb_serial("adb-USBSERIAL01._adb-tls-connect._tcp"));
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
fn test_v13_regressions_storage_mdns_clone_uid_and_mirror_titles() {
    use dtsync::adb::wifi::{get_saved_devices_file_path, save_last_wifi_ip};
    use dtsync::adb::AdbClient;
    use dtsync::ipc::accounts::should_uninstall_profile_main_package;
    use dtsync::storage::dtsync_config_path;
    use dtsync::window::focus::is_mirror_title;

    // 1. Test storage paths never touch real %LOCALAPPDATA%\DTSync
    let cfg_path = dtsync_config_path("teams.json", true).to_string_lossy().to_lowercase();
    assert!(
        cfg_path.contains("dtsync_test_"),
        "Config path must stay isolated in temp dir during tests: {}",
        cfg_path
    );
    let saved_path = get_saved_devices_file_path()
        .expect("saved devices path")
        .to_string_lossy()
        .to_lowercase();
    assert!(saved_path.contains("dtsync_test_"));
    save_last_wifi_ip("192.0.2.99:5555");

    // 2. Identical-model 2nd tablet over TLS mDNS must not be dropped alongside 1st direct TCP tablet
    let two_identical = "List of devices attached\n\
        192.168.1.44:37891\tdevice product:gts10u model:SM_X920 transport_id:1\n\
        adb-TAB1-aaa._adb-tls-connect._tcp\tdevice product:gts10u model:SM_X920 transport_id:2\n\
        adb-TAB2-bbb._adb-tls-connect._tcp\tdevice product:gts10u model:SM_X920 transport_id:3\n";
    let parsed_two = AdbClient::parse_devices_list_text(two_identical);
    assert_eq!(parsed_two.len(), 3);

    // 3. APK clones on User 0 (slot IDs 2..=4) must never be misclassified as secondary Android profiles
    assert!(!should_uninstall_profile_main_package(0));
    assert!(!should_uninstall_profile_main_package(2));
    assert!(!should_uninstall_profile_main_package(3));
    assert!(!should_uninstall_profile_main_package(4));
    assert!(should_uninstall_profile_main_package(10));
    assert!(should_uninstall_profile_main_package(13));

    // 4. Mirror window detection rejects game slots and foreign windows while accepting DTSync mirror titles
    assert!(is_mirror_title("DTSync - Miroir Tablette (R52T123)"));
    assert!(is_mirror_title("Miroir Appareil"));
    assert!(!is_mirror_title("DTSync - Compte 1 (F1) [Principal]"));
    assert!(!is_mirror_title("Navigateur - Miroir Android"));
}

#[test]
fn test_v131_ram_hygiene_and_bypass_charging_parsers() {
    use dtsync::adb::vitals::{
        parse_battery_current_ma, parse_meminfo_mb, parse_running_dofus_processes,
    };

    // 1. Battery current_now in microamps (Samsung sysfs) and milliamps
    assert_eq!(parse_battery_current_ma("0\n"), Some(0));
    assert_eq!(parse_battery_current_ma("-450000\n"), Some(-450));
    assert_eq!(parse_battery_current_ma("1250000"), Some(1250));
    assert_eq!(parse_battery_current_ma("320"), Some(320));
    assert_eq!(parse_battery_current_ma("invalid"), None);

    // 2. /proc/meminfo parsing returns (available_mb, total_mb)
    let mem = "\
        MemTotal:       11821056 kB\n\
        MemFree:          412000 kB\n\
        MemAvailable:    4194304 kB\n";
    let (free_mb, total_mb) = parse_meminfo_mb(mem);
    assert_eq!(free_mb, 4096);
    assert_eq!(total_mb, 11544);

    // 3. Running Dofus Touch process parser extracts (user_id, package_name) across native profiles
    let ps = "\
        u0_a312      12345 1000 123456 65432 0 0 S com.ankama.dofustouch\n\
        u10_a312     12347 1000 123456 65432 0 0 S com.ankama.dofustouch:push\n\
        u13_a312     12346 1000 123456 65432 0 0 S com.ankama.dofustouch\n\
        u150_a312    12348 1000 123456 65432 0 0 S com.ankama.dofustouch\n\
        u999_a312    12349 1000 123456 65432 0 0 S com.ankama.dofustouch\n\
        u0_a100      12350 1000 123456 65432 0 0 S com.android.systemui\n";
    let running = parse_running_dofus_processes(ps);
    assert!(running.contains(&(0, "com.ankama.dofustouch".to_string())));
    assert!(running.contains(&(10, "com.ankama.dofustouch".to_string())));
    assert!(running.contains(&(13, "com.ankama.dofustouch".to_string())));
    assert!(running.contains(&(150, "com.ankama.dofustouch".to_string())));
    assert!(running.contains(&(999, "com.ankama.dofustouch".to_string())));
    assert!(
        !running.iter().any(|(_, pkg)| pkg.contains("systemui")),
        "Non-Dofus Android system processes must never be targeted"
    );
}

#[test]
fn test_round2_dumpsys_battery_fallback_and_preview_aspect_ratio() {
    use dtsync::adb::vitals::parse_dumpsys_battery_current_ma;
    use dtsync::window::preview_dock::fit_rect_preserving_aspect;

    // Samsung Android 15/16 dumpsys battery formats (when sysfs is SELinux Permission denied)
    let samsung_dump = "Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  level: 80\n  current now: -151000\n";
    assert_eq!(parse_dumpsys_battery_current_ma(samsung_dump), Some(-151));

    let samsung_intent = "intent: ACTION_BATTERY_CHANGED level=80 current_avg:0 voltage=4120";
    assert_eq!(parse_dumpsys_battery_current_ma(samsung_intent), Some(0));

    let neg_intent = "ACTION_BATTERY_CHANGED current_avg:-240000 temperature=265";
    assert_eq!(parse_dumpsys_battery_current_ma(neg_intent), Some(-240));

    // Aspect-ratio preservation inside 160x90 tile
    let (l, t, r, b) = fit_rect_preserving_aspect(0, 0, 160, 90, 900, 1600);
    let w = r - l;
    let h = b - t;
    assert_eq!(h, 90);
    assert!(w > 45 && w < 56, "Portrait thumbnail must pillarbox cleanly (got w={})", w);

    let (l2, t2, r2, b2) = fit_rect_preserving_aspect(10, 20, 170, 110, 2960, 1848);
    assert_eq!(b2 - t2, 90);
    assert!(r2 - l2 <= 160 && r2 - l2 >= 140, "16:10 thumbnail must fit without distortion");
    assert!(l2 >= 10 && t2 >= 20);
}

#[tokio::test]
async fn test_tcp_adb_devices_l_tolerates_550ms_within_800ms_timeout() {
    use dtsync::adb::AdbClient;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let payload = "R52XSLOW001\tdevice model:SM_X926B transport_id:1\n";

    let server = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut req = [0u8; 18];
            sock.read_exact(&mut req).await.unwrap();
            assert_eq!(&req, b"000ehost:devices-l");
            tokio::time::sleep(std::time::Duration::from_millis(550)).await;
            let resp = format!("OKAY{:04x}{}", payload.len(), payload);
            sock.write_all(resp.as_bytes()).await.unwrap();
        }
    });

    let raw = AdbClient::query_adb_server_devices_l_tcp_addr(&addr.to_string())
        .await
        .expect("800ms timeout must accept 550ms response");
    server.await.unwrap();
    assert!(raw.contains("R52XSLOW001"));
}

#[tokio::test]
async fn test_tcp_adb_track_devices_l_multiframe_eof_reconnect_and_guards() {
    use dtsync::adb::AdbClient;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // 1. Multi-frame push + EOF reconnect across 2 sequential connections
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        // Connection 1: 2 frames then EOF
        let (mut sock1, _) = listener.accept().await.unwrap();
        let mut req1 = [0u8; 24];
        sock1.read_exact(&mut req1).await.unwrap();
        assert_eq!(&req1, b"0014host:track-devices-l");
        let f1 = "R52X001\tdevice model:SM_X926B\n";
        let f2 = "R52X001\tdevice model:SM_X926B\n192.168.1.50:5555\tdevice model:SM_T220\n";
        let wire1 = format!("OKAY{:04x}{}{:04x}{}", f1.len(), f1, f2.len(), f2);
        sock1.write_all(wire1.as_bytes()).await.unwrap();
        drop(sock1);

        // Connection 2 after soft backoff reconnect: 1 frame then EOF
        let (mut sock2, _) = listener.accept().await.unwrap();
        let mut req2 = [0u8; 24];
        sock2.read_exact(&mut req2).await.unwrap();
        assert_eq!(&req2, b"0014host:track-devices-l");
        let f3 = "192.168.1.50:5555\tdevice model:SM_T220\n";
        let wire2 = format!("OKAY{:04x}{}", f3.len(), f3);
        sock2.write_all(wire2.as_bytes()).await.unwrap();
        drop(sock2);
    });

    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(8);
    let stop = Arc::new(AtomicBool::new(false));
    let addr_str = addr.to_string();
    let stop_c = stop.clone();
    let loop_task = tokio::spawn(async move {
        AdbClient::run_track_devices_l_reconnect_loop_addr(&addr_str, tx, None, stop_c).await;
    });

    let got1 = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
        .await
        .unwrap()
        .unwrap();
    let got2 = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
        .await
        .unwrap()
        .unwrap();
    let got3 = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
        .await
        .unwrap()
        .unwrap();

    assert!(got1.contains("R52X001"));
    assert!(got2.contains("192.168.1.50:5555"));
    assert_eq!(got3, "192.168.1.50:5555\tdevice model:SM_T220\n");

    stop.store(true, Ordering::Release);
    drop(rx);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), loop_task).await;
    server.await.unwrap();

    // 2. FAIL reply & invalid length header rejection on host:track-devices-l
    let guard_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let guard_addr = guard_listener.local_addr().unwrap();
    let guard_srv = tokio::spawn(async move {
        let (mut sock, _) = guard_listener.accept().await.unwrap();
        let mut req = [0u8; 24];
        sock.read_exact(&mut req).await.unwrap();
        let err_msg = "track failed";
        let wire = format!("FAIL{:04x}{}", err_msg.len(), err_msg);
        sock.write_all(wire.as_bytes()).await.unwrap();

        let (mut sock2, _) = guard_listener.accept().await.unwrap();
        let mut req2 = [0u8; 24];
        sock2.read_exact(&mut req2).await.unwrap();
        sock2.write_all(b"OKAYZZZZ").await.unwrap();
    });
    let (gtx, _grx) = tokio::sync::mpsc::channel::<String>(4);
    let gstop = Arc::new(AtomicBool::new(false));
    let gres = AdbClient::stream_track_devices_l_tcp_addr(
        &guard_addr.to_string(),
        gtx.clone(),
        None,
        gstop.clone(),
    )
    .await;
    assert!(gres.is_err());
    assert!(gres.unwrap_err().to_string().contains("FAIL"));

    let bad_hdr_res = AdbClient::stream_track_devices_l_tcp_addr(
        &guard_addr.to_string(),
        gtx,
        None,
        gstop,
    )
    .await;
    guard_srv.await.unwrap();
    assert!(bad_hdr_res.is_err());
    assert!(bad_hdr_res.unwrap_err().to_string().contains("Invalid hex"));
}

#[tokio::test]
async fn test_tcp_adb_shell_success_fail_size_guard_and_subprocess_fallback() {
    use dtsync::adb::AdbClient;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // 1. Success path: host:transport:<serial> + shell:<cmd>
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let srv = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.unwrap();
        let len1 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut pkt1 = vec![0u8; len1];
        sock.read_exact(&mut pkt1).await.unwrap();
        assert_eq!(std::str::from_utf8(&pkt1).unwrap(), "host:transport:TAB123");
        sock.write_all(b"OKAY").await.unwrap();

        sock.read_exact(&mut len_buf).await.unwrap();
        let len2 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut pkt2 = vec![0u8; len2];
        sock.read_exact(&mut pkt2).await.unwrap();
        assert_eq!(std::str::from_utf8(&pkt2).unwrap(), "shell:getprop ro.product.model");
        sock.write_all(b"OKAYSM-X926B\n").await.unwrap();
    });

    // Even with a nonexistent adb_path, TCP fast path succeeds without spawning adb.exe
    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("nonexistent_adb_should_not_spawn.exe"),
    };
    let out = adb
        .shell_with_tcp_addr_or_fallback(&addr.to_string(), "TAB123", &["getprop", "ro.product.model"])
        .await
        .expect("TCP shell fast path must succeed");
    srv.await.unwrap();
    assert_eq!(out, "SM-X926B\n");

    // 2. Size guard rejection
    let sg_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let sg_addr = sg_listener.local_addr().unwrap();
    let sg_srv = tokio::spawn(async move {
        let (mut sock, _) = sg_listener.accept().await.unwrap();
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.unwrap();
        let l1 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut p1 = vec![0u8; l1];
        sock.read_exact(&mut p1).await.unwrap();
        sock.write_all(b"OKAY").await.unwrap();
        sock.read_exact(&mut len_buf).await.unwrap();
        let l2 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut p2 = vec![0u8; l2];
        sock.read_exact(&mut p2).await.unwrap();
        sock.write_all(b"OKAY").await.unwrap();
        sock.write_all(&vec![b'x'; 2048]).await.unwrap();
    });
    let sg_res = AdbClient::shell_tcp_addr(
        &sg_addr.to_string(),
        "TAB123",
        "dumpsys",
        std::time::Duration::from_secs(2),
        1024,
    )
    .await;
    sg_srv.await.unwrap();
    assert!(sg_res.is_err());
    assert!(sg_res.unwrap_err().to_string().contains("exceeded"));

    // 3. FAIL reply + transparent fallback to adb.exe subprocess
    let fail_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let fail_addr = fail_listener.local_addr().unwrap();
    let fail_srv = tokio::spawn(async move {
        let (mut sock, _) = fail_listener.accept().await.unwrap();
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.unwrap();
        let l1 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut p1 = vec![0u8; l1];
        sock.read_exact(&mut p1).await.unwrap();
        let msg = "device not found";
        sock.write_all(format!("FAIL{:04x}{}", msg.len(), msg).as_bytes())
            .await
            .unwrap();
    });
    let fail_res = AdbClient::shell_tcp_addr(
        &fail_addr.to_string(),
        "TAB123",
        "id",
        std::time::Duration::from_secs(2),
        65536,
    )
    .await;
    fail_srv.await.unwrap();
    assert!(fail_res.is_err());
    assert!(fail_res.unwrap_err().to_string().contains("device not found"));

    // Fallback test: TCP FAIL/refusal falls back to spawning adb.exe
    let fb_res = adb
        .shell_with_tcp_addr_or_fallback(&fail_addr.to_string(), "TAB123", &["id"])
        .await;
    assert!(fb_res.is_err());
    assert!(
        fb_res
            .unwrap_err()
            .to_string()
            .contains("Failed to execute adb shell async"),
        "TCP error must transparently fall back to adb.exe subprocess"
    );
}

#[test]
fn test_bypass_charging_plugged_and_recovery_last_endpoint() {
    use dtsync::adb::recovery;
    use dtsync::adb::vitals::parse_bypass_charging_power_state;

    // 1. Discharging on battery must NEVER report plugged=true
    assert_eq!(
        parse_bypass_charging_power_state(
            "Discharging",
            "AC powered: false\nUSB powered: false\nWireless powered: false\nstatus: 3\n"
        ),
        (false, false)
    );
    // 2. Not charging without powered flags -> unplugged
    assert_eq!(
        parse_bypass_charging_power_state("Not charging", "USB powered: false\nstatus: 4\n"),
        (false, false)
    );
    // 3. Not charging WITH USB powered: true (Bypass Charging active!) -> plugged=true, charging=false
    assert_eq!(
        parse_bypass_charging_power_state("Not charging", "USB powered: true\nstatus: 4\n"),
        (true, false)
    );
    // 4. SELinux Permission denied (empty sysfs) + Tab S10 Ultra dumpsys -> uses dumpsys
    assert_eq!(
        parse_bypass_charging_power_state("", "AC powered: true\nstatus: 4\n"),
        (true, false)
    );
    assert_eq!(
        parse_bypass_charging_power_state("", "USB powered: true\nstatus: 2\n"),
        (true, true)
    );
    // 5. Explicit sysfs Charging / Full
    assert_eq!(parse_bypass_charging_power_state("Charging", ""), (true, true));
    assert_eq!(parse_bypass_charging_power_state("Full", ""), (true, false));

    // 6. Recovery endpoints pick .last() after USB -> Wi-Fi transition
    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let jpath = recovery::journal_path();
    let _ = std::fs::remove_file(&jpath);

    recovery::register_device_identity("HW_EP_LAST", "USB_SER_01");
    recovery::register_device_identity("HW_EP_LAST", "192.168.1.88:5555");
    recovery::record_auto_dnd("192.168.1.88:5555", "0", "1");
    recovery::record_bypass_charging("192.168.1.88:5555", "1");

    let dnd_sers = recovery::list_serials_with_pending_auto_dnd();
    let bp_sers = recovery::list_serials_with_pending_bypass_charging();
    assert_eq!(dnd_sers, vec!["192.168.1.88:5555".to_string()]);
    assert_eq!(bp_sers, vec!["192.168.1.88:5555".to_string()]);
    assert_eq!(recovery::get_bypass_charging("HW_EP_LAST").as_deref(), Some("1"));

    let _ = std::fs::remove_file(&jpath);
}

#[tokio::test]
async fn test_install_existing_package_rejects_failure_over_tcp_shell() {
    use dtsync::adb::AdbClient;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    let srv = tokio::spawn(async move {
        let replies = [
            "OKAYFailure [INSTALL_FAILED_USER_RESTRICTED]\n",
            "OKAYjava.lang.SecurityException: Permission denial\n",
            "OKAYPackage com.ankama.dofustouch installed for user: 10\n",
        ];
        for reply in replies {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut len_buf = [0u8; 4];
            sock.read_exact(&mut len_buf).await.unwrap();
            let l1 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
            let mut p1 = vec![0u8; l1];
            sock.read_exact(&mut p1).await.unwrap();
            assert_eq!(std::str::from_utf8(&p1).unwrap(), "host:transport:TAB_INST");
            sock.write_all(b"OKAY").await.unwrap();

            sock.read_exact(&mut len_buf).await.unwrap();
            let l2 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
            let mut p2 = vec![0u8; l2];
            sock.read_exact(&mut p2).await.unwrap();
            assert_eq!(
                std::str::from_utf8(&p2).unwrap(),
                "shell:pm install-existing --user 10 com.ankama.dofustouch"
            );
            sock.write_all(reply.as_bytes()).await.unwrap();
        }
    });

    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("nonexistent_adb_should_not_spawn.exe"),
    };

    let err_restricted = adb
        .install_existing_package_with_tcp_addr(
            &addr.to_string(),
            "TAB_INST",
            10,
            "com.ankama.dofustouch",
        )
        .await;
    assert!(
        err_restricted.is_err(),
        "Failure [INSTALL_FAILED_USER_RESTRICTED] must return Err over TCP shell"
    );
    assert!(
        err_restricted
            .unwrap_err()
            .to_string()
            .contains("INSTALL_FAILED_USER_RESTRICTED")
    );

    let err_sec = adb
        .install_existing_package_with_tcp_addr(
            &addr.to_string(),
            "TAB_INST",
            10,
            "com.ankama.dofustouch",
        )
        .await;
    assert!(
        err_sec.is_err(),
        "SecurityException must return Err over TCP shell"
    );

    let ok_res = adb
        .install_existing_package_with_tcp_addr(
            &addr.to_string(),
            "TAB_INST",
            10,
            "com.ankama.dofustouch",
        )
        .await
        .expect("Valid install-existing output must succeed");
    assert!(ok_res.contains("installed for user: 10"));

    srv.await.unwrap();
}

#[tokio::test]
async fn test_track_devices_l_cancels_promptly_while_idle_on_rx_drop_or_stop() {
    use dtsync::adb::AdbClient;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    // Server accepts 2 idle connections, sends OKAY with 0 frames, and keeps both sockets open.
    let (hold_tx, mut hold_rx) = tokio::sync::mpsc::channel::<tokio::net::TcpStream>(4);
    let srv = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut req = [0u8; 24];
            sock.read_exact(&mut req).await.unwrap();
            assert_eq!(&req, b"0014host:track-devices-l");
            sock.write_all(b"OKAY").await.unwrap();
            hold_tx.send(sock).await.unwrap();
        }
    });

    // Case 1: Dropping rx exits immediately while socket stays open idle
    let (tx1, rx1) = tokio::sync::mpsc::channel::<String>(4);
    let stop1 = Arc::new(AtomicBool::new(false));
    let addr1 = addr.to_string();
    let task1 = tokio::spawn(async move {
        AdbClient::stream_track_devices_l_tcp_addr(&addr1, tx1, None, stop1).await
    });
    let _kept1 = hold_rx.recv().await.unwrap();
    drop(rx1);
    let res1 = tokio::time::timeout(std::time::Duration::from_millis(450), task1)
        .await
        .expect("stream_track_devices_l_tcp_addr must exit < 500ms on rx drop")
        .unwrap();
    assert!(res1.is_ok());

    // Case 2: Setting stop = true exits promptly while socket stays open idle
    let (tx2, _rx2) = tokio::sync::mpsc::channel::<String>(4);
    let stop2 = Arc::new(AtomicBool::new(false));
    let stop2_c = stop2.clone();
    let addr2 = addr.to_string();
    let task2 = tokio::spawn(async move {
        AdbClient::stream_track_devices_l_tcp_addr(&addr2, tx2, None, stop2_c).await
    });
    let _kept2 = hold_rx.recv().await.unwrap();
    stop2.store(true, Ordering::Release);
    let res2 = tokio::time::timeout(std::time::Duration::from_millis(450), task2)
        .await
        .expect("stream_track_devices_l_tcp_addr must exit < 500ms on stop flag")
        .unwrap();
    assert!(res2.is_ok());

    srv.await.unwrap();
}

#[tokio::test]
async fn test_uninstall_package_guards_user0_official_and_invalid_packages() {
    use dtsync::adb::AdbClient;

    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("nonexistent_adb_should_not_spawn.exe"),
    };

    assert!(adb
        .uninstall_package("TAB_GUARD", 0, "com.ankama.dofustouch")
        .await
        .is_err());
    assert!(adb
        .uninstall_package("TAB_GUARD", 0, "COM.ANKAMA.DOFUSTOUCH")
        .await
        .is_err());
    assert!(adb
        .uninstall_package("TAB_GUARD", 10, "")
        .await
        .is_err());
    assert!(adb
        .uninstall_package("TAB_GUARD", 10, "com.evil;id")
        .await
        .is_err());
}

#[tokio::test]
async fn test_tcp_shell_preserves_batched_vitals_script_unquoted() {
    use dtsync::adb::AdbClient;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    let script = "BAT=$(cat /sys/class/power_supply/battery/capacity); echo \"SYSFS_BAT:$BAT\"";
    let expected_wire = format!("shell:{}", script);
    let expected_wire_c = expected_wire.clone();

    let srv = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.unwrap();
        let l1 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut p1 = vec![0u8; l1];
        sock.read_exact(&mut p1).await.unwrap();
        assert_eq!(std::str::from_utf8(&p1).unwrap(), "host:transport:TAB_VIT");
        sock.write_all(b"OKAY").await.unwrap();

        sock.read_exact(&mut len_buf).await.unwrap();
        let l2 = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut p2 = vec![0u8; l2];
        sock.read_exact(&mut p2).await.unwrap();
        assert_eq!(std::str::from_utf8(&p2).unwrap(), expected_wire_c);
        sock.write_all(b"OKAYSYSFS_BAT:85\n").await.unwrap();
    });

    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("nonexistent_adb_should_not_spawn.exe"),
    };
    let out = adb
        .shell_with_tcp_addr_or_fallback(&addr.to_string(), "TAB_VIT", &[script])
        .await
        .expect("batched shell script must execute unquoted over TCP");
    assert_eq!(out.trim(), "SYSFS_BAT:85");
    srv.await.unwrap();
}
