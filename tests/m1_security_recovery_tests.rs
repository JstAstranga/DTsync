use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

static JOURNAL_TEST_MUTEX: Mutex<()> = Mutex::new(());

#[test]
fn test_unified_journal_roundtrip_hw_id_alias_and_clear_semantics() {
    use dtsync::adb::recovery;

    let _guard = JOURNAL_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let jpath = recovery::journal_path();
    let _ = std::fs::remove_file(&jpath);

    let usb_serial = "M1_TEST_USB_001";
    let wifi_serial = "192.0.2.77:5555";
    let hw_id = "M1_HW_ANDROID_999";

    // Record half the state while connected over USB (before hw_id is known),
    // and half over Wi-Fi (before hw_id is known).
    recovery::record_stay_on(usb_serial, "3");
    recovery::record_auto_dnd(wifi_serial, "2", "0");
    recovery::record_bypass_charging(wifi_serial, "0");
    recovery::set_learned_prev_protect_mode(usb_serial, "3");

    // Now device identity links both endpoints to hw_id -> atomic merge!
    recovery::register_device_identity(hw_id, usb_serial);
    recovery::register_device_identity(hw_id, wifi_serial);

    for lookup_key in [hw_id, usb_serial, wifi_serial] {
        assert_eq!(recovery::get_stay_on(lookup_key).as_deref(), Some("3"));
        assert_eq!(
            recovery::get_auto_dnd(lookup_key),
            Some(("2".to_string(), "0".to_string()))
        );
        assert_eq!(
            recovery::get_bypass_charging(lookup_key).as_deref(),
            Some("0")
        );
        assert_eq!(
            recovery::get_learned_prev_protect_mode(lookup_key).as_deref(),
            Some("3")
        );
    }

    assert!(recovery::has_any_pending_actionable_recovery());

    // Clear items individually via different aliases and confirm sibling fields survive
    recovery::clear_stay_on(wifi_serial);
    assert_eq!(recovery::get_stay_on(hw_id), None);
    assert_eq!(
        recovery::get_auto_dnd(usb_serial),
        Some(("2".to_string(), "0".to_string()))
    );

    recovery::clear_auto_dnd(hw_id);
    assert_eq!(recovery::get_auto_dnd(wifi_serial), None);

    recovery::clear_bypass_charging(usb_serial);
    assert_eq!(recovery::get_bypass_charging(hw_id), None);
    assert!(!recovery::has_any_pending_actionable_recovery());

    recovery::clear_learned_prev_protect_mode(wifi_serial);
    assert_eq!(recovery::get_learned_prev_protect_mode(hw_id), None);

    // Corrupt journal must be archived cleanly without panicking
    std::fs::write(&jpath, "{not valid json!!!").expect("write corrupt journal");
    let loaded = recovery::load_journal();
    assert!(loaded.records.is_empty());
    assert!(!jpath.exists());
    let corrupt_backup = jpath.with_extension("json.corrupt");
    assert!(corrupt_backup.exists());
    let _ = std::fs::remove_file(&corrupt_backup);
}

#[test]
fn test_tablet_dnd_injection_rejected_and_falls_back_cleanly() {
    use dtsync::adb::vitals::{build_tablet_dnd_restore_command, sanitize_tablet_dnd_values};

    assert_eq!(
        sanitize_tablet_dnd_values("2", "0"),
        ("2".to_string(), "0".to_string())
    );
    assert_eq!(
        sanitize_tablet_dnd_values("0; rm -rf /", "$(id)"),
        ("0".to_string(), "1".to_string())
    );
    assert_eq!(
        sanitize_tablet_dnd_values("null", "99"),
        ("0".to_string(), "1".to_string())
    );

    let cmd = build_tablet_dnd_restore_command("0; rm -rf /", "1 && reboot");
    assert!(cmd.contains("cmd notification set_dnd off"));
    assert!(cmd.contains("zen_mode 0"));
    assert!(cmd.contains("heads_up_notifications_enabled 1"));
    assert!(!cmd.contains("rm -rf"));
    assert!(!cmd.contains("reboot"));
}

#[tokio::test]
async fn test_validate_package_name_and_resolve_launch_activity_rejects_injection() {
    use dtsync::adb::{validate_package_name, AdbClient};

    assert!(validate_package_name("com.ankama.dofustouch").is_ok());
    assert!(validate_package_name("com.example.my_app2").is_ok());

    let long_pkg = format!("com.{}", "a".repeat(200));
    let invalid_cases = [
        "",
        "nodot",
        ".leadingdot",
        "com..double",
        "com.evil$id",
        "com.evil$(whoami)",
        "com.evil;rm",
        "com.evil space",
        "com.evil|cat",
        "com.evil\nid",
        long_pkg.as_str(),
    ];
    for bad in invalid_cases {
        assert!(
            validate_package_name(bad).is_err(),
            "Package name '{}' must be rejected",
            bad
        );
    }

    let adb = AdbClient {
        adb_path: PathBuf::from("nonexistent_adb_for_test.exe"),
    };
    assert!(
        adb.resolve_launch_activity_for_package("SER", 0, "com.evil$id")
            .await
            .is_empty()
    );
    assert!(
        !adb.is_package_installed("SER", 0, "com.evil;rm")
            .await
    );
    assert!(
        adb.install_existing_package("SER", 0, "com.evil$(id)")
            .await
            .is_err()
    );
    assert!(adb.uninstall_package("SER", 0, "com.evil space").await.is_err());
    assert!(
        adb.launch_package("SER", 0, None, "com..evil")
            .await
            .is_err()
    );
    assert!(adb.stop_package("SER", 0, "com.evil$1").await.is_err());
    assert!(adb.stop_package_sync("SER", 0, "com.evil;1").is_err());
}

#[test]
fn test_secure_qr_pairing_payload_entropy_and_format() {
    use dtsync::adb::wifi::{generate_qr_svg, generate_secure_qr_pairing_payload};

    let (service, pwd, payload) = generate_secure_qr_pairing_payload();
    assert!(service.starts_with("dtsync-"));
    assert!(pwd.len() >= 12, "Password must have >= 12 chars: {}", pwd);
    assert!(
        pwd.chars().all(|c| c.is_ascii_alphanumeric()),
        "Password must be strictly alphanumeric: {}",
        pwd
    );
    assert!(!pwd.contains(';') && !pwd.contains(':'));
    assert!(payload.starts_with("WIFI:T:ADB;S:"));
    assert!(payload.contains(&format!(";P:{};;", pwd)));
    assert!(generate_qr_svg(&payload).is_ok());

    let (_, pwd2, _) = generate_secure_qr_pairing_payload();
    assert_ne!(pwd, pwd2);
}

#[test]
fn test_purge_cache_freed_mb_and_almanax_14_day_hygiene() {
    use dtsync::adb::commands::{compute_freed_cache_mb, purge_expired_almanax_cache_in};

    assert_eq!(compute_freed_cache_mb(500_000, 500_000), 0);
    assert_eq!(compute_freed_cache_mb(500_000, 490_000), 0);
    assert_eq!(compute_freed_cache_mb(500_000, 510_240), 10);

    let tmp_cache = std::env::temp_dir().join(format!(
        "dtsync_m1_cache_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_cache);
    std::fs::create_dir_all(&tmp_cache).expect("create temp cache dir");

    let old_almanax = tmp_cache.join("almanax_2025-01-01.json");
    let fresh_almanax = tmp_cache.join("almanax_today.json");
    let other_old = tmp_cache.join("device_cache.json");

    {
        let f = std::fs::File::create(&old_almanax).expect("create old almanax");
        let old_time = SystemTime::now() - Duration::from_secs(15 * 86_400);
        f.set_modified(old_time).expect("set old mtime");
    }
    std::fs::write(&fresh_almanax, "{}").expect("create fresh almanax");
    {
        let f = std::fs::File::create(&other_old).expect("create other old json");
        let old_time = SystemTime::now() - Duration::from_secs(20 * 86_400);
        f.set_modified(old_time).expect("set old mtime");
    }

    let removed = purge_expired_almanax_cache_in(&tmp_cache, Duration::from_secs(14 * 86_400));
    assert_eq!(removed, 1);
    assert!(!old_almanax.exists(), "Old almanax cache must be deleted");
    assert!(fresh_almanax.exists(), "Fresh almanax cache must remain");
    assert!(other_old.exists(), "Non-almanax cache file must remain");

    let _ = std::fs::remove_dir_all(&tmp_cache);
}

#[test]
fn test_sha256_file_test_vector_and_tools_manifest_tamper_detection() {
    use dtsync::storage::{
        sha256_file, verify_tool_companions, verify_tool_sha256, verify_tools_manifest,
        verify_tools_manifest_structure,
    };

    let tmp_tools = std::env::temp_dir().join(format!(
        "dtsync_m1_tools_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_tools);
    std::fs::create_dir_all(&tmp_tools).expect("create temp tools dir");

    let abc_file = tmp_tools.join("abc.bin");
    std::fs::write(&abc_file, b"abc").expect("write abc");
    assert_eq!(
        sha256_file(&abc_file).expect("sha256 abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let empty_file = tmp_tools.join("empty.bin");
    std::fs::write(&empty_file, b"").expect("write empty");
    assert_eq!(
        sha256_file(&empty_file).expect("sha256 empty"),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let adb_stub = tmp_tools.join("adb.exe");
    let scrcpy_stub = tmp_tools.join("scrcpy.exe");
    let server_stub = tmp_tools.join("scrcpy-server");

    std::fs::write(&adb_stub, b"adb-stub-bytes").unwrap();
    std::fs::write(&scrcpy_stub, b"scrcpy-stub-bytes").unwrap();
    std::fs::write(&server_stub, b"scrcpy-server-bytes").unwrap();

    let manifest_content = format!(
        "{} *adb.exe\n{} *scrcpy.exe\n{} *scrcpy-server\n",
        sha256_file(&adb_stub).unwrap(),
        sha256_file(&scrcpy_stub).unwrap(),
        sha256_file(&server_stub).unwrap()
    );
    std::fs::write(tmp_tools.join("manifest.sha256"), manifest_content).unwrap();

    assert!(verify_tools_manifest_structure(&tmp_tools).is_ok());
    assert!(verify_tools_manifest(&tmp_tools).is_ok());
    assert!(verify_tool_sha256(&tmp_tools, &adb_stub).is_ok());
    assert!(verify_tool_sha256(&tmp_tools, &scrcpy_stub).is_ok());
    assert!(verify_tool_companions(&tmp_tools, &tmp_tools, &["adb.exe", "scrcpy-server", "missing_optional.dll"]).is_ok());

    // Tamper adb.exe -> must be rejected
    std::fs::write(&adb_stub, b"tampered-adb").unwrap();
    assert!(verify_tool_sha256(&tmp_tools, &adb_stub).is_err());
    assert!(verify_tools_manifest(&tmp_tools).is_err());

    let _ = std::fs::remove_dir_all(&tmp_tools);
}

#[tokio::test]
async fn test_tcp_adb_devices_l_client_and_headerless_parser() {
    use dtsync::adb::AdbClient;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock adb tcp");
    let addr = listener.local_addr().unwrap();

    let payload = "R52X0000001\tdevice product:gts10u model:SM_X926B transport_id:1\n\
                   192.168.1.44:5555\tdevice product:gts10u model:SM_X926B transport_id:2\n";
    let expected_payload = payload.to_string();

    let server = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut req = [0u8; 18];
            sock.read_exact(&mut req).await.expect("read host:devices-l");
            assert_eq!(&req, b"000ehost:devices-l");
            let resp = format!("OKAY{:04x}{}", expected_payload.len(), expected_payload);
            sock.write_all(resp.as_bytes()).await.expect("write resp");
        }
    });

    let raw = AdbClient::query_adb_server_devices_l_tcp_addr(&addr.to_string())
        .await
        .expect("query mock adb tcp");
    server.await.unwrap();

    let (devices, statuses) = AdbClient::parse_devices_and_statuses_text(&raw);
    assert_eq!(devices.len(), 2, "First device must not be dropped when header is absent");
    assert_eq!(devices[0].serial, "R52X0000001");
    assert_eq!(devices[1].serial, "192.168.1.44:5555");
    assert_eq!(statuses.len(), 2);
}

#[test]
fn test_uncached_scrcpy_and_adb_companions_tamper_and_missing_rejection() {
    use dtsync::storage::{
        sha256_hex, verify_adb_companions, verify_scrcpy_companions, ADB_COMPANION_DLLS,
        SCRCPY_COMPANION_DLLS,
    };

    let dir = std::env::temp_dir().join(format!("dtsync_m1_companions_probe_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp tools dir");

    let write_all_valid = || {
        let mut lines = Vec::new();
        for rel in ADB_COMPANION_DLLS.iter().chain(SCRCPY_COMPANION_DLLS.iter()) {
            let mut p = dir.clone();
            for seg in rel.split('/') {
                p.push(seg);
            }
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).expect("create parent");
            }
            let content = format!("authentic-binary-payload-{}", rel);
            std::fs::write(&p, content.as_bytes()).expect("write valid dll");
            lines.push(format!("{} *{}", sha256_hex(content.as_bytes()), rel));
        }
        std::fs::write(dir.join("manifest.sha256"), lines.join("\n")).expect("write manifest");
    };

    write_all_valid();
    assert!(verify_adb_companions(&dir, true).is_ok());
    assert!(verify_scrcpy_companions(&dir, true).is_ok());

    // Tamper every single scrcpy companion DLL individually -> uncached check must reject
    for rel in SCRCPY_COMPANION_DLLS {
        let target = dir.join(rel);
        let orig = std::fs::read(&target).expect("read orig scrcpy dll");
        std::fs::write(&target, b"tampered-scrcpy-dll").expect("tamper scrcpy dll");
        assert!(
            verify_scrcpy_companions(&dir, true).is_err(),
            "Tampering '{}' must cause uncached verify_scrcpy_companions to fail",
            rel
        );
        std::fs::write(&target, orig).expect("restore scrcpy dll");
        assert!(verify_scrcpy_companions(&dir, true).is_ok());
    }

    // Tamper every single ADB companion DLL individually -> uncached check must reject
    for rel in ADB_COMPANION_DLLS {
        let target = dir.join(rel);
        let orig = std::fs::read(&target).expect("read orig adb dll");
        std::fs::write(&target, b"tampered-adb-dll").expect("tamper adb dll");
        assert!(
            verify_adb_companions(&dir, true).is_err(),
            "Tampering '{}' must cause uncached verify_adb_companions to fail",
            rel
        );
        std::fs::write(&target, orig).expect("restore adb dll");
        assert!(verify_adb_companions(&dir, true).is_ok());
    }

    // Delete a required scrcpy DLL when manifest is enforced -> must fail
    std::fs::remove_file(dir.join("libusb-1.0.dll")).expect("remove libusb");
    assert!(verify_scrcpy_companions(&dir, true).is_err());

    // Delete manifest.sha256 when require_manifest = true -> must fail closed for both
    std::fs::remove_file(dir.join("manifest.sha256")).expect("remove manifest");
    assert!(verify_scrcpy_companions(&dir, true).is_err());
    assert!(verify_adb_companions(&dir, true).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_resolve_exe_tools_dir_fast_structural_startup_check() {
    use dtsync::storage::{
        resolve_exe_tools_dir, sha256_hex, verify_tools_manifest, verify_tools_manifest_structure,
    };

    let t0 = std::time::Instant::now();
    let tools_dir = resolve_exe_tools_dir().expect("resolve_exe_tools_dir must succeed");
    assert!(tools_dir.is_dir());
    let elapsed_resolve = t0.elapsed();
    assert!(
        elapsed_resolve < Duration::from_millis(100),
        "resolve_exe_tools_dir took too long at startup: {:?}",
        elapsed_resolve
    );

    // Build a 170-file synthetic tools tree to prove verify_tools_manifest_structure
    // only validates manifest.sha256 structure (< 50 ms) without hashing all 170 files on boot.
    let dir = std::env::temp_dir().join(format!("dtsync_m1_fast_struct_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mods_dir = dir.join("mods");
    std::fs::create_dir_all(&mods_dir).expect("create mods dir");

    let mut manifest_lines = Vec::new();
    let dummy_payload = vec![0x55u8; 4096];
    let dummy_hash = sha256_hex(&dummy_payload);
    for i in 0..170usize {
        let fname = format!("mod_{:03}.dll", i);
        std::fs::write(mods_dir.join(&fname), &dummy_payload).expect("write dummy tool file");
        manifest_lines.push(format!("{} *mods/{}", dummy_hash, fname));
    }
    std::fs::write(dir.join("manifest.sha256"), manifest_lines.join("\n")).expect("write manifest");

    let t1 = std::time::Instant::now();
    verify_tools_manifest_structure(&dir).expect("structural check must succeed");
    assert!(
        t1.elapsed() < Duration::from_millis(50),
        "verify_tools_manifest_structure must stay sub-50ms for 170-file manifest"
    );

    // Mutate one file without changing manifest -> structural check still passes (no eager hashing),
    // while full verify_tools_manifest detects the tamper.
    std::fs::write(mods_dir.join("mod_042.dll"), b"corrupted").expect("tamper mod_042");
    assert!(verify_tools_manifest_structure(&dir).is_ok());
    assert!(verify_tools_manifest(&dir).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}
