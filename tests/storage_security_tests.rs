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
fn test_zero_apk_cloner_footprint_in_src_and_cargo() {
    use std::path::Path;

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        !manifest_dir.join("src").join("cloner").exists(),
        "src/cloner directory must be completely removed"
    );
    assert!(
        !manifest_dir.join("src").join("adb").join("oauth.rs").exists(),
        "src/adb/oauth.rs must be completely removed"
    );
    assert!(
        !manifest_dir.join("src").join("ipc").join("accounts").join("clones.rs").exists(),
        "src/ipc/accounts/clones.rs must be completely removed"
    );

    let cargo_toml = include_str!("../Cargo.toml");
    assert!(
        !cargo_toml.contains("Win32_Security_Cryptography"),
        "Cargo.toml must not depend on Win32_Security_Cryptography after DPAPI keystore removal"
    );

    fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    collect_rs_files(&p, out);
                } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    out.push(p);
                }
            }
        }
    }

    let mut rs_files = Vec::new();
    collect_rs_files(&manifest_dir.join("src"), &mut rs_files);
    assert!(!rs_files.is_empty(), "src/ must contain Rust sources");

    let banned_legacy_a = String::from_utf8(vec![100, 116, 99, 108, 111, 110, 101, 114]).unwrap();
    let banned_legacy_b = String::from_utf8(vec![108, 111, 109, 105, 116, 97, 108, 108]).unwrap();
    let banned_tokens = [
        "dofustouc1",
        "dofustouc2",
        "dofustouc3",
        "com.ankama.dofustouch.dtsync",
        "MissingClone",
        "SamsungNoClone",
        "JRE_COMPANION_DLLS",
        "verify_jre_companions",
        "PlayProtectPrevState",
        "OAuthRouterState",
        "CloneProgress",
    ];

    for file_path in rs_files {
        let content = std::fs::read_to_string(&file_path).expect("read src rs file");
        let lower = content.to_lowercase();
        let rel = file_path
            .strip_prefix(manifest_dir)
            .unwrap_or(&file_path)
            .to_string_lossy()
            .replace('\\', "/");

        assert!(!lower.contains(&banned_legacy_a), "{} must not reference legacy cloner", rel);
        assert!(!lower.contains(&banned_legacy_b), "{} must not reference legacy cloner", rel);
        for tok in banned_tokens {
            assert!(
                !content.contains(tok),
                "{} must not contain removed APK cloner/OAuth token '{}'",
                rel,
                tok
            );
        }

        // Only updater.rs is allowed to mention APKEditor/uber-apk-signer, strictly for Remove-Item legacy cleanup
        if rel != "src/ipc/workspace/updater.rs" {
            assert!(
                !content.contains("uber-apk-signer") && !content.contains("APKEditor"),
                "{} must contain zero uber-apk-signer / APKEditor references",
                rel
            );
        } else {
            assert!(
                content.contains("Remove-Item -Path $legacyPath"),
                "updater.rs must only reference legacy JARs for Remove-Item cleanup"
            );
        }
    }

    let html = include_str!("../src/ui/index.html").to_lowercase();
    assert!(!html.contains(&banned_legacy_a), "UI HTML must contain zero legacy cloner references");
    assert!(!html.contains(&banned_legacy_b), "UI HTML must contain zero legacy cloner references");
    assert!(!html.contains("virtualapp"), "UI HTML must contain no references to virtualapp");
}

#[test]
fn test_lazy_companion_dll_tamper_detection() {
    use dtsync::storage::{
        sha256_hex, verify_adb_companions, verify_scrcpy_companions, ADB_COMPANION_DLLS,
        SCRCPY_COMPANION_DLLS,
    };

    let dir = std::env::temp_dir().join(format!("dtsync_dll_tamper_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp tools dir");

    let mut manifest_lines = Vec::new();
    for rel in ADB_COMPANION_DLLS.iter().chain(SCRCPY_COMPANION_DLLS.iter()) {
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

    // Tamper SDL3.dll -> scrcpy check fails while adb stays valid
    std::fs::write(dir.join("SDL3.dll"), b"evil-sdl3").expect("tamper sdl3");
    assert!(verify_scrcpy_companions(&dir, true).is_err());
    assert!(verify_adb_companions(&dir, true).is_ok());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_png_to_cf_dib_roundtrip() {
    use dtsync::capture::{encode_bgra_to_png, png_to_cf_dib};

    let bgra = vec![
        10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255,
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
    let pkg_src = include_str!("../src/adb/packages.rs");

    assert!(
        polling_auto_src.contains("resolve_system32_exe_checked(\"curl.exe\")")
            || polling_auto_src.contains("resolve_system32_curl()")
    );
    assert!(polling_auto_src.contains("\"--proto-redir\""));
    assert!(cap_shell_src.contains("0x0000_0008"));
    assert!(cap_png_src.contains("GdiCaptureGuard"));
    assert!(cap_shell_src.contains("ComUninitGuard"));
    assert!(cap_mod_src.contains("starting_recording"));
    assert!(
        pkg_src.contains("user_id == 0 && package.eq_ignore_ascii_case(\"com.ankama.dofustouch\")"),
        "uninstall_package must strictly block removing official DOFUS Touch on User 0"
    );
    assert!(
        !pkg_src.contains("&[\"pm\", \"uninstall\", package]"),
        "packages.rs must never execute bare pm uninstall without --user"
    );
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
fn test_wave3_perf_png_and_polling_invariants() {
    use dtsync::capture::encode_bgra_to_png;

    let bgra = vec![
        10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255,
    ];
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
    assert_eq!(
        sanitized.get("dtsync_theme").map(String::as_str),
        Some("ivoire-jour")
    );

    // 2. Ankama icon URL allowlist blocks backslash & userinfo host-confusion bypasses
    assert!(is_allowed_ankama_icon_url(
        "https://static.ankama.com/dofus/www/game/items/200/123.png"
    ));
    assert!(!is_allowed_ankama_icon_url(
        "https://evil.com\\static.ankama.com/x.png"
    ));
    assert!(!is_allowed_ankama_icon_url(
        "https://static.ankama.com@evil.com/x.png"
    ));
    assert!(!is_allowed_ankama_icon_url(
        "http://static.ankama.com/x.png"
    ));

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
}

#[test]
fn test_round2_pc_recorder_rgb565_and_live_mf_mp4_encoding() {
    use dtsync::capture::pc_recorder::{bgra_to_rgb565, rgb565_to_bgra, MfMp4Writer};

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
    assert!(
        bytes.len() > 512,
        "Encoded MP4 must be non-empty (got {} bytes)",
        bytes.len()
    );
    assert!(
        bytes.windows(4).any(|w| w == b"ftyp"),
        "Encoded file must contain ISO BMFF ftyp box"
    );
}

#[test]
fn test_pinned_tools_manifest_sha2_and_scoped_aliases_isolation() {
    use dtsync::storage::{pinned_tools_manifest_entries, sha256_hex};
    use dtsync::window::aliases::{
        resolve_scoped_account_alias, save_scoped_account_alias, scoped_alias_key,
    };

    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let pinned = pinned_tools_manifest_entries();
    assert_eq!(pinned.len(), 12, "Expected 12 compile-time pinned runtime tools");
    for required in ["adb.exe", "scrcpy.exe", "SDL3.dll", "scrcpy-server", "AdbWinApi.dll"] {
        assert!(
            pinned.iter().any(|(_, rel)| rel.eq_ignore_ascii_case(required)),
            "Missing pinned hash for {}",
            required
        );
    }

    assert_eq!(scoped_alias_key("TAB_A", 0), "TAB_A:0");
    assert_eq!(scoped_alias_key("", 10), "10");

    save_scoped_account_alias("TAB_ISOL_A", 0, "Cra-A").expect("save TAB_ISOL_A");
    save_scoped_account_alias("TAB_ISOL_B", 0, "Iop-B").expect("save TAB_ISOL_B");
    assert_eq!(
        resolve_scoped_account_alias("TAB_ISOL_A", 0).as_deref(),
        Some("Cra-A")
    );
    assert_eq!(
        resolve_scoped_account_alias("TAB_ISOL_B", 0).as_deref(),
        Some("Iop-B")
    );
    save_scoped_account_alias("TAB_ISOL_A", 0, "").expect("clear TAB_ISOL_A");
    assert_eq!(
        resolve_scoped_account_alias("TAB_ISOL_B", 0).as_deref(),
        Some("Iop-B")
    );
    save_scoped_account_alias("TAB_ISOL_B", 0, "").expect("clear TAB_ISOL_B");
}
