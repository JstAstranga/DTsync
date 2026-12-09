mod common;


#[test]
fn test_portable_discovery_zero_machine_leakage() {
    let adb_src = include_str!("../src/adb/discovery.rs");
    let scrcpy_src = include_str!("../src/scrcpy/mod.rs");
    let scrcpy_ports_src = include_str!("../src/scrcpy/ports.rs");
    let scrcpy_lifecycle_src = include_str!("../src/scrcpy/lifecycle.rs");
    let wifi_mod_src = include_str!("../src/adb/wifi/mod.rs");
    let wifi_lan_src = include_str!("../src/adb/wifi/lan_scan.rs");
    let wifi_pairing_src = include_str!("../src/adb/wifi/pairing.rs");
    let wifi_saved_src = include_str!("../src/adb/wifi/saved_devices.rs");
    let main_src = include_str!("../src/main.rs");
    let bootstrap_src = include_str!("../src/app_bootstrap.rs");
    let event_loop_src = include_str!("../src/event_loop.rs");
    let pkg_script = include_str!("../package_dtsync.ps1");
    let readme = include_str!("../README.md");
    let readme_en = include_str!("../README.en.md");
    let changelog = include_str!("../CHANGELOG.md");

    let forbidden_user = concat!("A ", "stranger");
    let forbidden_serial = concat!("R52X", "B01KFAE");
    let forbidden_serial_2 = concat!("R9PW", "10M4VHB");

    for (label, content) in [
        ("src/adb/discovery.rs", adb_src),
        ("src/scrcpy/mod.rs", scrcpy_src),
        ("src/scrcpy/ports.rs", scrcpy_ports_src),
        ("src/scrcpy/lifecycle.rs", scrcpy_lifecycle_src),
        ("src/adb/wifi/mod.rs", wifi_mod_src),
        ("src/adb/wifi/lan_scan.rs", wifi_lan_src),
        ("src/adb/wifi/pairing.rs", wifi_pairing_src),
        ("src/adb/wifi/saved_devices.rs", wifi_saved_src),
        ("src/main.rs", main_src),
        ("src/app_bootstrap.rs", bootstrap_src),
        ("src/event_loop.rs", event_loop_src),
        ("package_dtsync.ps1", pkg_script),
        ("README.md", readme),
        ("README.en.md", readme_en),
        ("CHANGELOG.md", changelog),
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
fn test_zero_footprint_legacy_cloner_apps() {
    let html = include_str!("../src/ui/index.html").to_lowercase();
    let cloner_files = [
        ("src/cloner/mod.rs", include_str!("../src/cloner/mod.rs").to_lowercase()),
        ("src/cloner/arsc.rs", include_str!("../src/cloner/arsc.rs").to_lowercase()),
        ("src/cloner/axml.rs", include_str!("../src/cloner/axml.rs").to_lowercase()),
        ("src/cloner/checksums.rs", include_str!("../src/cloner/checksums.rs").to_lowercase()),
        ("src/cloner/signer.rs", include_str!("../src/cloner/signer.rs").to_lowercase()),
    ];
    let banned_legacy_a = String::from_utf8(vec![100, 116, 99, 108, 111, 110, 101, 114]).unwrap();
    let banned_legacy_b = String::from_utf8(vec![108, 111, 109, 105, 116, 97, 108, 108]).unwrap();
    let banned_legacy_c = String::from_utf8(vec![100, 116, 32, 99, 108, 111, 110, 101]).unwrap();
    let banned_legacy_d = String::from_utf8(vec![100, 116, 99, 108, 111, 110, 101]).unwrap();

    for token in [&banned_legacy_a, &banned_legacy_b, &banned_legacy_c, &banned_legacy_d] {
        assert!(!html.contains(token), "UI HTML must contain zero legacy cloner references");
        for (label, src) in &cloner_files {
            assert!(!src.contains(token), "{} must contain zero legacy cloner references", label);
        }
    }
    assert!(!html.contains("virtualapp"), "Must contain no references to virtualapp");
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
fn test_parse_java_major_version_accepts_17_plus_and_rejects_old() {
    use dtsync::cloner::parse_java_major_version;

    assert_eq!(parse_java_major_version("java version \"1.8.0_402\""), Some(8));
    assert_eq!(parse_java_major_version("openjdk version \"11.0.22\" 2024-01-16"), Some(11));
    assert_eq!(parse_java_major_version("openjdk version \"17.0.10\" 2024-01-16"), Some(17));
    assert_eq!(parse_java_major_version("openjdk version \"21.0.3\" 2024-04-16"), Some(21));
    assert!(parse_java_major_version("java invalid").is_none());
}

#[test]
fn test_find_java_executable_prefers_bundled_tools_jre() {
    use dtsync::cloner::find_java_executable;

    let tmp_dir = std::env::temp_dir().join(format!("dtsync_jre_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let bin_dir = tmp_dir.join("jre").join("bin");
    std::fs::create_dir_all(&bin_dir).expect("create temp jre bin");
    let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
    let bundled_java = bin_dir.join(exe_name);
    std::fs::write(&bundled_java, b"stub").expect("write stub java");

    let resolved = find_java_executable(&tmp_dir).expect("bundled jre must resolve");
    assert_eq!(resolved, bundled_java);

    let _ = std::fs::remove_dir_all(&tmp_dir);
    assert!(
        find_java_executable(&tmp_dir).is_err(),
        "Missing bundled tools/jre must return Err without bare PATH fallback"
    );
}

#[test]
fn test_keystore_dpapi_roundtrip_and_legacy_plaintext_migration() {
    use dtsync::cloner::{load_or_migrate_keystore_password_at, save_keystore_password_at};

    let dir = std::env::temp_dir().join(format!("dtsync_dpapi_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let pass_path = dir.join("clone_keystore.pass");

    // 1. Fresh DPAPI save + load roundtrip
    let secret = "AbCdEf123456_TestKeystorePass_99";
    save_keystore_password_at(&pass_path, secret).expect("save DPAPI password");
    let raw = std::fs::read(&pass_path).expect("read DPAPI file");
    assert!(raw.starts_with(b"DTSYNC_DPAPI_V1\0"), "DPAPI header must be present");
    assert!(
        !raw.windows(secret.len()).any(|w| w == secret.as_bytes()),
        "Plaintext password must not appear on disk"
    );
    let loaded = load_or_migrate_keystore_password_at(&pass_path).expect("load DPAPI password");
    assert_eq!(loaded, secret);

    // 2. Legacy plaintext file silently migrates to DPAPI on first load
    let legacy_pass_path = dir.join("legacy_clone_keystore.pass");
    std::fs::write(&legacy_pass_path, b"LegacyPlainPassword42\n").expect("write legacy pass");
    let migrated =
        load_or_migrate_keystore_password_at(&legacy_pass_path).expect("migrate legacy pass");
    assert_eq!(migrated, "LegacyPlainPassword42");
    let migrated_raw = std::fs::read(&legacy_pass_path).expect("read migrated file");
    assert!(migrated_raw.starts_with(b"DTSYNC_DPAPI_V1\0"));
    assert_eq!(
        load_or_migrate_keystore_password_at(&legacy_pass_path).expect("reload migrated"),
        "LegacyPlainPassword42"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_lazy_companion_dll_tamper_detection() {
    use dtsync::storage::{
        sha256_hex, verify_adb_companions, verify_jre_companions, verify_scrcpy_companions,
        ADB_COMPANION_DLLS, JRE_COMPANION_DLLS, SCRCPY_COMPANION_DLLS,
    };

    let dir = std::env::temp_dir().join(format!("dtsync_dll_tamper_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp tools dir");

    let mut manifest_lines = Vec::new();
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
        let content = format!("valid-dll-{}", rel);
        std::fs::write(&p, content.as_bytes()).expect("write valid dll");
        manifest_lines.push(format!("{} *{}", sha256_hex(content.as_bytes()), rel));
    }
    std::fs::write(dir.join("manifest.sha256"), manifest_lines.join("\n")).expect("write manifest");

    assert!(verify_adb_companions(&dir, true).is_ok());
    assert!(verify_scrcpy_companions(&dir, true).is_ok());
    assert!(verify_jre_companions(&dir, true).is_ok());

    // Tamper SDL3.dll and jli.dll
    std::fs::write(dir.join("SDL3.dll"), b"evil-sdl3").expect("tamper sdl3");
    assert!(verify_scrcpy_companions(&dir, true).is_err());
    assert!(verify_adb_companions(&dir, true).is_ok());

    std::fs::write(dir.join("jre").join("bin").join("jli.dll"), b"evil-jli").expect("tamper jli");
    assert!(verify_jre_companions(&dir, true).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_uber_apk_signer_stdin_password_smoke() {
    use dtsync::cloner::{
        find_verified_keytool_executable, sign_apk_with_keystore,
    };
    use dtsync::storage::resolve_exe_tools_dir;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let Ok(tools_dir) = resolve_exe_tools_dir() else {
        return;
    };
    if !tools_dir.join("uber-apk-signer.jar").is_file()
        || !tools_dir.join("jre").join("bin").join("java.exe").is_file()
    {
        return;
    }

    let dir = std::env::temp_dir().join(format!("dtsync_signer_smoke_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp signer dir");

    let jks_path = dir.join("test_ks.jks");
    let pw = "SmokeTestPass_98765";
    let keytool = find_verified_keytool_executable(&tools_dir).expect("keytool");
    let mut kt_cmd = std::process::Command::new(&keytool);
    kt_cmd
        .env("DTSYNC_KS_PASS", pw)
        .args(["-genkeypair", "-keystore"])
        .arg(&jks_path)
        .args([
            "-storetype",
            "PKCS12",
            "-alias",
            "dtsync_clone",
            "-keyalg",
            "RSA",
            "-keysize",
            "2048",
            "-validity",
            "365",
            "-storepass:env",
            "DTSYNC_KS_PASS",
            "-keypass:env",
            "DTSYNC_KS_PASS",
            "-dname",
            "CN=Test, O=DTSync, C=FR",
        ]);
    let kt_out = dtsync::storage::run_sync_command_with_timeout(
        &mut kt_cmd,
        std::time::Duration::from_secs(30),
        true,
    )
    .expect("run keytool");
    assert!(kt_out.status.success(), "keytool failed: {}", String::from_utf8_lossy(&kt_out.stderr));

    // Create minimal valid binary AndroidManifest.xml so apksig/uber-apk-signer parses minSdkVersion=21
    let manifest_bytes = {
        let strings = [
            "minSdkVersion",
            "http://schemas.android.com/apk/res/android",
            "manifest",
            "uses-sdk",
            "package",
            "com.dtsync.smoke",
        ];
        let mut sp_data = Vec::new();
        let mut offsets = Vec::new();
        for s in strings {
            offsets.push(sp_data.len() as u32);
            let u16s: Vec<u16> = s.encode_utf16().collect();
            sp_data.extend_from_slice(&(u16s.len() as u16).to_le_bytes());
            for c in u16s {
                sp_data.extend_from_slice(&c.to_le_bytes());
            }
            sp_data.extend_from_slice(&[0, 0]);
        }
        while sp_data.len() % 4 != 0 {
            sp_data.push(0);
        }
        let strings_start = 28 + offsets.len() * 4;
        let sp_size = strings_start + sp_data.len();
        let mut sp = Vec::new();
        sp.extend_from_slice(&0x0001u16.to_le_bytes());
        sp.extend_from_slice(&28u16.to_le_bytes());
        sp.extend_from_slice(&(sp_size as u32).to_le_bytes());
        sp.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        sp.extend_from_slice(&0u32.to_le_bytes());
        sp.extend_from_slice(&0u32.to_le_bytes());
        sp.extend_from_slice(&(strings_start as u32).to_le_bytes());
        sp.extend_from_slice(&0u32.to_le_bytes());
        for off in offsets {
            sp.extend_from_slice(&off.to_le_bytes());
        }
        sp.extend_from_slice(&sp_data);

        // XML ResourceMap (0x0180): maps string 0 ("minSdkVersion") -> 0x0101020c
        let mut rmap = Vec::new();
        rmap.extend_from_slice(&0x0180u16.to_le_bytes());
        rmap.extend_from_slice(&8u16.to_le_bytes());
        rmap.extend_from_slice(&12u32.to_le_bytes());
        rmap.extend_from_slice(&0x0101_020Cu32.to_le_bytes());

        let push_start = |out: &mut Vec<u8>, name_idx: u32, attrs: &[(u32, u32, u32, u8, u32)]| {
            let chunk_size = 36 + attrs.len() * 20;
            out.extend_from_slice(&0x0102u16.to_le_bytes());
            out.extend_from_slice(&16u16.to_le_bytes());
            out.extend_from_slice(&(chunk_size as u32).to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes()); // line
            out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // comment
            out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // ns
            out.extend_from_slice(&name_idx.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // attrStart
            out.extend_from_slice(&20u16.to_le_bytes()); // attrSize
            out.extend_from_slice(&(attrs.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            for &(ns, name, raw_val, val_type, data) in attrs {
                out.extend_from_slice(&ns.to_le_bytes());
                out.extend_from_slice(&name.to_le_bytes());
                out.extend_from_slice(&raw_val.to_le_bytes());
                out.extend_from_slice(&8u16.to_le_bytes());
                out.push(0);
                out.push(val_type);
                out.extend_from_slice(&data.to_le_bytes());
            }
        };
        let push_end = |out: &mut Vec<u8>, name_idx: u32| {
            out.extend_from_slice(&0x0103u16.to_le_bytes());
            out.extend_from_slice(&16u16.to_le_bytes());
            out.extend_from_slice(&24u32.to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes());
            out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            out.extend_from_slice(&name_idx.to_le_bytes());
        };

        let mut body = Vec::new();
        body.extend_from_slice(&sp);
        body.extend_from_slice(&rmap);
        // <manifest package="com.dtsync.smoke">
        push_start(&mut body, 2, &[(0xFFFF_FFFF, 4, 5, 0x03, 5)]);
        // <uses-sdk android:minSdkVersion="21"/>
        push_start(&mut body, 3, &[(1, 0, 0xFFFF_FFFF, 0x10, 21)]);
        push_end(&mut body, 3);
        push_end(&mut body, 2);

        let total = 8 + body.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&0x0003u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    };

    // Create minimal unsigned APK zip
    let unsigned_apk = dir.join("unsigned_test.apk");
    {
        let f = std::fs::File::create(&unsigned_apk).expect("create unsigned apk");
        let mut zw = zip::ZipWriter::new(f);
        zw.start_file("AndroidManifest.xml", SimpleFileOptions::default())
            .expect("start entry");
        zw.write_all(&manifest_bytes).expect("write entry");
        zw.finish().expect("finish zip");
    }

    let out_dir = dir.join("signed_out");
    let signed = sign_apk_with_keystore(&unsigned_apk, &out_dir, &tools_dir, &jks_path, pw)
        .await
        .expect("uber-apk-signer stdin password signing must succeed");
    assert!(signed.is_file(), "Signed APK output must exist");

    let _ = std::fs::remove_dir_all(&dir);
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
    let curl_path = resolve_system32_curl().expect("System32 curl.exe must resolve");
    assert!(curl_path.is_file());
    assert!(curl_path.is_absolute());
}

#[test]
fn test_resolve_system32_exe_never_returns_bare_filename() {
    use dtsync::storage::{
        resolve_system32_curl, resolve_system32_exe, resolve_system32_exe_checked,
    };

    let missing = resolve_system32_exe("nonexistent_dtsync_probe_xyz.exe");
    assert!(
        missing.is_absolute(),
        "resolve_system32_exe must never fall back to a bare PATH filename: {:?}",
        missing
    );
    assert!(
        missing.parent().is_some_and(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("System32"))
        }),
        "resolve_system32_exe must always target System32: {:?}",
        missing
    );
    assert!(
        resolve_system32_exe_checked("nonexistent_dtsync_probe_xyz.exe").is_err(),
        "resolve_system32_exe_checked must fail closed when binary is absent"
    );
    let curl = resolve_system32_curl().expect("System32 curl.exe must exist on Windows");
    assert!(curl.is_absolute() && curl.is_file());
}

#[test]
fn test_wave1_security_hardening_invariants() {
    let polling_auto_src = include_str!("../src/polling/auto_connect.rs");
    let cap_mod_src = include_str!("../src/capture/mod.rs");
    let cap_png_src = include_str!("../src/capture/png_clipboard.rs");
    let cap_shell_src = include_str!("../src/capture/shell_dialogs.rs");
    let pkg_src = include_str!("../src/adb/packages.rs").replace("\r\n", "\n");
    let oauth_src = include_str!("../src/adb/oauth.rs");

    assert!(
        polling_auto_src.contains("resolve_system32_exe_checked(\"curl.exe\")")
            || polling_auto_src.contains("resolve_system32_curl()")
    );
    assert!(polling_auto_src.contains("\"--proto-redir\""));
    assert!(cap_shell_src.contains("0x0000_0008"));
    assert!(cap_png_src.contains("GdiCaptureGuard"));
    assert!(cap_shell_src.contains("ComUninitGuard"));
    assert!(cap_mod_src.contains("starting_recording"));
    assert!(pkg_src.contains("if ok1 && ok2 {\n                        clear_pending_play_protect(&ser);"));
    assert!(oauth_src.contains("replace_pending_oauth_restore"));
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

    let polling_src = include_str!("../src/polling/mod.rs");
    let main_src = include_str!("../src/main.rs");
    let cargo_src = include_str!("../Cargo.toml");
    assert!(polling_src.contains("if refresh_accs_cache"));
    assert!(polling_src.contains("tokio::task::JoinSet::new()"));
    assert!(polling_src.contains("auto_connect_in_flight"));
    assert!(main_src.contains("with_additional_browser_args"));
    assert!(cargo_src.contains("lto = true"));
}

#[test]
fn test_v131_security_validators_utf8_and_png_bounds() {
    use dtsync::adb::packages::parse_created_user_id;
    use dtsync::adb::wifi::identify_vendor_from_mac;
    use dtsync::almanax::is_allowed_ankama_icon_url;
    use dtsync::capture::decode_png_to_bgra;
    use dtsync::cloner::patch_axml;
    use dtsync::ipc::workspace::{
        is_safe_local_capture_dir, is_safe_setting_key, sanitize_settings_map,
    };
    use std::collections::HashMap;

    // 1. Setting key & local capture dir sanitization blocks UNC/SMB and traversal attacks
    assert!(is_safe_setting_key("dtsync_theme"));
    assert!(!is_safe_setting_key(""));
    assert!(!is_safe_setting_key("../evil"));
    assert!(!is_safe_setting_key("bad key!"));

    assert!(is_safe_local_capture_dir("C:\\Users\\Player\\Captures"));
    assert!(!is_safe_local_capture_dir("\\\\attacker\\share\\loot"));
    assert!(!is_safe_local_capture_dir("//attacker/share"));
    assert!(!is_safe_local_capture_dir("C:\\Users\\..\\Windows"));
    assert!(!is_safe_local_capture_dir("relative\\path"));

    let mut imported = HashMap::new();
    imported.insert("dtsync_capture_dir".to_string(), "\\\\evil\\share".to_string());
    imported.insert("dtsync_battery_unrestricted".to_string(), "true".to_string());
    imported.insert("dtsync_theme".to_string(), "ivoire-jour".to_string());
    let sanitized = sanitize_settings_map(&imported, true);
    assert!(!sanitized.contains_key("dtsync_capture_dir"));
    assert!(!sanitized.contains_key("dtsync_battery_unrestricted"));
    assert_eq!(sanitized.get("dtsync_theme").map(String::as_str), Some("ivoire-jour"));

    // 2. Ankama icon URL allowlist blocks backslash & userinfo host-confusion bypasses
    assert!(is_allowed_ankama_icon_url("https://static.ankama.com/dofus/www/game/items/200/123.png"));
    assert!(!is_allowed_ankama_icon_url("https://evil.com\\static.ankama.com/x.png"));
    assert!(!is_allowed_ankama_icon_url("https://static.ankama.com@evil.com/x.png"));
    assert!(!is_allowed_ankama_icon_url("http://static.ankama.com/x.png"));

    // 3. UTF-8 byte-index panic regressions (Turkish dotted 'İ' expands under to_lowercase)
    assert_eq!(parse_created_user_id("İİSuccess: created user id 13"), Some(13));
    let _vendor = identify_vendor_from_mac("éé:éé:éé:éé");

    // 4. PNG decoder rejects oversized dimensions (>16384) cleanly without OOM
    let mut oversized_png = Vec::new();
    oversized_png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG signature
    oversized_png.extend_from_slice(&13u32.to_be_bytes()); // IHDR length
    oversized_png.extend_from_slice(b"IHDR");
    oversized_png.extend_from_slice(&30000u32.to_be_bytes()); // width > 16384
    oversized_png.extend_from_slice(&30000u32.to_be_bytes()); // height > 16384
    oversized_png.extend_from_slice(&[8, 6, 0, 0, 0]);
    oversized_png.extend_from_slice(&0u32.to_be_bytes()); // dummy CRC
    assert!(decode_png_to_bgra(&oversized_png).is_err());

    // 5. AXML patcher rejects overflowing string_count without panic/OOM
    let mut bad_axml = vec![0u8; 40];
    bad_axml[0..2].copy_from_slice(&0x0003u16.to_le_bytes());
    bad_axml[8..10].copy_from_slice(&0x0001u16.to_le_bytes());
    bad_axml[12..16].copy_from_slice(&32u32.to_le_bytes());
    bad_axml[16..20].copy_from_slice(&0x4000_0000u32.to_le_bytes()); // huge string_count
    assert!(patch_axml(&bad_axml, "com.ankama.dofustouch", "com.ankama.dofustouc1", None).is_err());
}

#[test]
fn test_round2_pc_recorder_rgb565_and_live_mf_mp4_encoding() {
    use dtsync::capture::pc_recorder::{bgra_to_rgb565, rgb565_to_bgra, MfMp4Writer};

    // 1. RGB565 roundtrip accuracy for ring buffer
    let sample_bgra = vec![240u8, 120, 32, 255, 16, 200, 248, 255];
    let packed = bgra_to_rgb565(&sample_bgra);
    assert_eq!(packed.len(), 4);
    let mut unpacked = Vec::new();
    rgb565_to_bgra(&packed, &mut unpacked);
    assert_eq!(unpacked.len(), 8);
    assert_eq!(unpacked[3], 255);
    assert!((unpacked[0] as i32 - 240).abs() <= 8);
    assert!((unpacked[1] as i32 - 120).abs() <= 8);
    assert!((unpacked[2] as i32 - 32).abs() <= 8);

    // 2. Live Windows Media Foundation hardware/software H.264 MP4 encoding check
    let out_path = std::env::temp_dir().join(format!("dtsync_test_mf_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&out_path);
    struct CleanMp4(std::path::PathBuf);
    impl Drop for CleanMp4 {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _clean = CleanMp4(out_path.clone());

    let w = 320u32;
    let h = 180u32;
    let mut writer = MfMp4Writer::new(&out_path, w, h, 30, 2_000_000)
        .expect("Windows Media Foundation MfMp4Writer must initialize");
    let mut frame = vec![0u8; (w as usize) * (h as usize) * 4];
    for i in 0u8..10 {
        for px in frame.as_chunks_mut::<4>().0 {
            px[0] = i.wrapping_mul(20);
            px[1] = 80;
            px[2] = 180u8.saturating_sub(i * 15);
            px[3] = 255;
        }
        writer.write_bgra_frame(&frame).expect("write_bgra_frame");
    }
    writer.finalize().expect("finalize MP4");

    let bytes = std::fs::read(&out_path).expect("read encoded MP4");
    assert!(bytes.len() > 512, "Encoded MP4 must be non-empty (got {} bytes)", bytes.len());
    assert!(
        bytes.windows(4).any(|w| w == b"ftyp"),
        "Encoded file must contain ISO BMFF ftyp box"
    );
}
