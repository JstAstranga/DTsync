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
    recovery::record_play_protect(usb_serial, Some("1"), Some("0"));
    recovery::record_auto_dnd(wifi_serial, "2", "0");
    recovery::record_bypass_charging(wifi_serial, "0");
    recovery::record_oauth_packages(
        wifi_serial,
        &[
            "com.ankama.dofustouch".to_string(),
            "bad;pkg".to_string(),
        ],
    );
    recovery::set_learned_prev_protect_mode(usb_serial, "3");

    // Now device identity links both endpoints to hw_id -> atomic merge!
    recovery::register_device_identity(hw_id, usb_serial);
    recovery::register_device_identity(hw_id, wifi_serial);

    for lookup_key in [hw_id, usb_serial, wifi_serial] {
        assert_eq!(recovery::get_stay_on(lookup_key).as_deref(), Some("3"));
        let pp = recovery::get_play_protect(lookup_key).expect("play_protect saved");
        assert_eq!(pp.prev_verify.as_deref(), Some("1"));
        assert_eq!(pp.prev_consent.as_deref(), Some("0"));
        assert_eq!(
            recovery::get_auto_dnd(lookup_key),
            Some(("2".to_string(), "0".to_string()))
        );
        assert_eq!(
            recovery::get_bypass_charging(lookup_key).as_deref(),
            Some("0")
        );
        assert_eq!(
            recovery::get_oauth_packages(lookup_key),
            vec!["com.ankama.dofustouch".to_string()]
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

    recovery::clear_play_protect(wifi_serial);
    assert_eq!(recovery::get_play_protect(hw_id), None);

    recovery::clear_oauth_packages(hw_id);
    assert!(recovery::get_oauth_packages(usb_serial).is_empty());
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
    assert!(validate_package_name("com.ankama.dofustouc1").is_ok());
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
    assert!(
        adb.set_package_enabled_user0("SER", "com.evil|id", true)
            .await
            .is_err()
    );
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
    use dtsync::cloner::{
        find_uber_apk_signer, find_verified_java_executable, find_verified_keytool_executable,
    };
    use dtsync::storage::{
        sha256_file, verify_tool_companions, verify_tool_sha256, verify_tools_manifest,
        verify_tools_manifest_structure,
    };

    let tmp_tools = std::env::temp_dir().join(format!(
        "dtsync_m1_tools_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_tools);
    let jre_bin = tmp_tools.join("jre").join("bin");
    std::fs::create_dir_all(&jre_bin).expect("create temp jre bin");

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
    let signer_stub = tmp_tools.join("uber-apk-signer.jar");
    let java_name = if cfg!(windows) { "java.exe" } else { "java" };
    let keytool_name = if cfg!(windows) {
        "keytool.exe"
    } else {
        "keytool"
    };
    let java_stub = jre_bin.join(java_name);
    let keytool_stub = jre_bin.join(keytool_name);

    std::fs::write(&adb_stub, b"adb-stub-bytes").unwrap();
    std::fs::write(&signer_stub, b"signer-stub-bytes").unwrap();
    std::fs::write(&java_stub, b"java-stub-bytes").unwrap();
    std::fs::write(&keytool_stub, b"keytool-stub-bytes").unwrap();

    let manifest_content = format!(
        "{} *adb.exe\n{} *uber-apk-signer.jar\n{} *jre/bin/{}\n{} *jre/bin/{}\n",
        sha256_file(&adb_stub).unwrap(),
        sha256_file(&signer_stub).unwrap(),
        sha256_file(&java_stub).unwrap(),
        java_name,
        sha256_file(&keytool_stub).unwrap(),
        keytool_name
    );
    std::fs::write(tmp_tools.join("manifest.sha256"), manifest_content).unwrap();

    assert!(verify_tools_manifest_structure(&tmp_tools).is_ok());
    assert!(verify_tools_manifest(&tmp_tools).is_ok());
    assert!(verify_tool_sha256(&tmp_tools, &adb_stub).is_ok());
    assert!(verify_tool_companions(&tmp_tools, &tmp_tools, &["adb.exe", "missing_optional.dll"]).is_ok());
    assert_eq!(find_uber_apk_signer(&tmp_tools).unwrap(), signer_stub);
    assert_eq!(find_verified_java_executable(&tmp_tools).unwrap(), java_stub);
    assert_eq!(
        find_verified_keytool_executable(&tmp_tools).unwrap(),
        keytool_stub
    );

    // Tamper adb.exe and java.exe -> must be rejected
    std::fs::write(&adb_stub, b"tampered-adb").unwrap();
    assert!(verify_tool_sha256(&tmp_tools, &adb_stub).is_err());
    assert!(verify_tools_manifest(&tmp_tools).is_err());

    std::fs::write(&java_stub, b"tampered-java").unwrap();
    assert!(find_verified_java_executable(&tmp_tools).is_err());

    // Missing bundled java/keytool must return Err (no PATH fallback)
    let _ = std::fs::remove_file(&java_stub);
    let _ = std::fs::remove_file(&keytool_stub);
    assert!(find_verified_java_executable(&tmp_tools).is_err());
    assert!(find_verified_keytool_executable(&tmp_tools).is_err());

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
fn test_cloner_machine_keystore_and_migration_note() {
    use dtsync::cloner::{
        clone_keystore_paths, ensure_machine_keystore, find_verified_keytool_executable,
        format_clone_install_error_message,
    };
    use dtsync::storage::resolve_exe_tools_dir;

    let msg1 = format_clone_install_error_message("Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE]");
    assert!(msg1.contains("Désinstallez cet ancien clone une seule fois"));
    assert!(!msg1.contains('\u{2014}'));
    let msg2 = format_clone_install_error_message("INSTALL_PARSE_FAILED_INCONSISTENT_CERTIFICATES");
    assert!(msg2.contains("Désinstallez cet ancien clone une seule fois"));
    assert!(!msg2.contains('\u{2014}'));

    if let Ok(tools_dir) = resolve_exe_tools_dir()
        && let Ok(keytool) = find_verified_keytool_executable(&tools_dir)
    {
        let (jks_path, pass_path) = clone_keystore_paths();
        let _ = std::fs::remove_file(&jks_path);
        let _ = std::fs::remove_file(&pass_path);

        let (p1, pass1) = ensure_machine_keystore(&keytool).expect("create keystore");
        assert_eq!(p1, jks_path);
        assert!(jks_path.is_file());
        assert!(pass_path.is_file());
        assert_eq!(pass1.len(), 32);
        assert!(pass1.chars().all(|c| c.is_ascii_alphanumeric()));

        let (p2, pass2) = ensure_machine_keystore(&keytool).expect("reuse keystore");
        assert_eq!(p1, p2);
        assert_eq!(pass1, pass2);

        let _ = std::fs::remove_file(&jks_path);
        let _ = std::fs::remove_file(&pass_path);
    }
}

#[test]
fn test_uncached_scrcpy_and_jre_companions_tamper_and_missing_rejection() {
    use dtsync::storage::{
        sha256_hex, verify_adb_companions, verify_jre_companions, verify_scrcpy_companions,
        ADB_COMPANION_DLLS, JRE_COMPANION_DLLS, SCRCPY_COMPANION_DLLS,
    };

    let dir = std::env::temp_dir().join(format!("dtsync_m1_companions_probe_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp tools dir");

    let write_all_valid = || {
        let mut lines = Vec::new();
        for rel in ADB_COMPANION_DLLS
            .iter()
            .chain(SCRCPY_COMPANION_DLLS.iter())
            .chain(JRE_COMPANION_DLLS.iter())
        {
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
    assert!(verify_jre_companions(&dir, true).is_ok());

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

    // Tamper every single JRE companion DLL individually -> uncached check must reject
    for rel in JRE_COMPANION_DLLS {
        let mut target = dir.clone();
        for seg in rel.split('/') {
            target.push(seg);
        }
        let orig = std::fs::read(&target).expect("read orig jre dll");
        std::fs::write(&target, b"tampered-jre-dll").expect("tamper jre dll");
        assert!(
            verify_jre_companions(&dir, true).is_err(),
            "Tampering '{}' must cause uncached verify_jre_companions to fail",
            rel
        );
        std::fs::write(&target, orig).expect("restore jre dll");
        assert!(verify_jre_companions(&dir, true).is_ok());
    }

    // Delete a required scrcpy DLL when manifest is enforced -> must fail
    std::fs::remove_file(dir.join("libusb-1.0.dll")).expect("remove libusb");
    assert!(verify_scrcpy_companions(&dir, true).is_err());

    // Delete manifest.sha256 when require_manifest = true -> must fail closed for both
    std::fs::remove_file(dir.join("manifest.sha256")).expect("remove manifest");
    assert!(verify_scrcpy_companions(&dir, true).is_err());
    assert!(verify_jre_companions(&dir, true).is_err());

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

    // Build a 170-file synthetic JRE + tools tree to prove verify_tools_manifest_structure
    // only validates manifest.sha256 structure (< 50 ms) without hashing all 170 files on boot.
    let dir = std::env::temp_dir().join(format!("dtsync_m1_fast_struct_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let jre_bin = dir.join("jre").join("bin");
    std::fs::create_dir_all(&jre_bin).expect("create jre bin");

    let mut manifest_lines = Vec::new();
    let dummy_payload = vec![0x55u8; 4096];
    let dummy_hash = sha256_hex(&dummy_payload);
    for i in 0..170usize {
        let fname = format!("mod_{:03}.dll", i);
        std::fs::write(jre_bin.join(&fname), &dummy_payload).expect("write dummy jre file");
        manifest_lines.push(format!("{} *jre/bin/{}", dummy_hash, fname));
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
    std::fs::write(jre_bin.join("mod_042.dll"), b"corrupted").expect("tamper mod_042");
    assert!(verify_tools_manifest_structure(&dir).is_ok());
    assert!(verify_tools_manifest(&dir).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_dpapi_keystore_password_corrupt_truncated_and_empty_fail_closed() {
    use dtsync::cloner::{load_or_migrate_keystore_password_at, save_keystore_password_at};

    let dir = std::env::temp_dir().join(format!("dtsync_m1_dpapi_fail_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dpapi dir");

    // 1. Magic header with 0 ciphertext bytes -> fail closed
    let empty_cipher = dir.join("empty_cipher.pass");
    std::fs::write(&empty_cipher, b"DTSYNC_DPAPI_V1\0").unwrap();
    assert!(load_or_migrate_keystore_password_at(&empty_cipher).is_err());
    assert_eq!(std::fs::read(&empty_cipher).unwrap(), b"DTSYNC_DPAPI_V1\0");

    // 2. Magic header with garbage ciphertext -> fail closed
    let garbage_cipher = dir.join("garbage_cipher.pass");
    std::fs::write(&garbage_cipher, b"DTSYNC_DPAPI_V1\0\x01\x02\x03\x04\x05").unwrap();
    assert!(load_or_migrate_keystore_password_at(&garbage_cipher).is_err());

    // 3. Valid DPAPI blob truncated and bit-flipped -> both fail closed & preserve file
    let valid_path = dir.join("valid.pass");
    save_keystore_password_at(&valid_path, "SuperSecret_DPAPI_Key_2026").unwrap();
    let valid_bytes = std::fs::read(&valid_path).unwrap();
    assert!(valid_bytes.len() > 24);

    let truncated_path = dir.join("truncated.pass");
    let trunc_len = 16 + (valid_bytes.len() - 16) / 2;
    std::fs::write(&truncated_path, &valid_bytes[..trunc_len]).unwrap();
    assert!(load_or_migrate_keystore_password_at(&truncated_path).is_err());

    let flipped_path = dir.join("flipped.pass");
    let mut flipped = valid_bytes.clone();
    let last_idx = flipped.len() - 1;
    flipped[last_idx] ^= 0xFF;
    std::fs::write(&flipped_path, &flipped).unwrap();
    assert!(load_or_migrate_keystore_password_at(&flipped_path).is_err());
    assert_eq!(std::fs::read(&flipped_path).unwrap(), flipped);

    // 4. DPAPI-encrypted whitespace/empty password -> fail closed
    let blank_dpapi = dir.join("blank_dpapi.pass");
    save_keystore_password_at(&blank_dpapi, "   ").unwrap();
    assert!(load_or_migrate_keystore_password_at(&blank_dpapi).is_err());

    // 5. Legacy invalid UTF-8 and empty plaintext -> fail closed
    let bad_utf8 = dir.join("bad_utf8.pass");
    std::fs::write(&bad_utf8, [0xFFu8, 0xFE, 0x00, 0x01]).unwrap();
    assert!(load_or_migrate_keystore_password_at(&bad_utf8).is_err());

    let empty_legacy = dir.join("empty_legacy.pass");
    std::fs::write(&empty_legacy, b"   \r\n").unwrap();
    assert!(load_or_migrate_keystore_password_at(&empty_legacy).is_err());

    // 6. Missing file -> Err
    assert!(load_or_migrate_keystore_password_at(&dir.join("missing.pass")).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}
