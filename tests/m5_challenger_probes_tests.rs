use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

static CHALLENGER_JOURNAL_LOCK: Mutex<()> = Mutex::new(());
static CHALLENGER_HOOK_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn m5_probe1_journal_out_of_order_dual_key_merge_and_corrupt_variants() {
    use dtsync::adb::recovery;

    let _g = CHALLENGER_JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let jpath = recovery::journal_path();
    let corrupt_path = jpath.with_extension("json.corrupt");
    let _ = std::fs::remove_file(&jpath);
    let _ = std::fs::remove_file(&corrupt_path);

    let usb = "M5_USB_OO_001";
    let wifi = "198.51.100.42:5555";
    let hw = "M5_HW_OO_999";

    // Out-of-order registration:
    // 1. hw_id linked to Wi-Fi first
    recovery::register_device_identity(hw, wifi);
    // 2. USB endpoint records stay_on + play_protect BEFORE USB is linked to hw_id
    recovery::record_stay_on(usb, "7");
    recovery::record_play_protect(usb, Some("1"), Some("0"));
    // 3. Wi-Fi endpoint records auto_dnd + bypass + oauth + learned_mode
    recovery::record_auto_dnd(wifi, "3", "0");
    recovery::record_bypass_charging(wifi, "0");
    recovery::record_oauth_packages(
        wifi,
        &[
            "com.ankama.dofustouch".to_string(),
            "com.ankama.dofustouc1".to_string(),
            "com.evil;id".to_string(),
            "com..bad".to_string(),
        ],
    );
    recovery::set_learned_prev_protect_mode(usb, "3");

    // 4. Now link USB to hw_id -> must merge BOTH records without losing any field
    recovery::register_device_identity(hw, usb);

    let recs = recovery::all_records();
    let matching: Vec<_> = recs.iter().filter(|r| r.hw_id == hw).collect();
    assert_eq!(matching.len(), 1, "Merged hw_id must collapse to 1 record");
    let rec = matching[0];
    assert!(rec.endpoints.contains(&usb.to_string()));
    assert!(rec.endpoints.contains(&wifi.to_string()));
    assert_eq!(rec.stay_on_prev.as_deref(), Some("7"));
    assert_eq!(rec.auto_dnd_prev, Some(("3".to_string(), "0".to_string())));
    assert_eq!(rec.bypass_charging_prev.as_deref(), Some("0"));
    assert_eq!(
        rec.oauth_packages,
        vec![
            "com.ankama.dofustouch".to_string(),
            "com.ankama.dofustouc1".to_string(),
        ]
    );
    assert_eq!(rec.learned_prev_protect_mode.as_deref(), Some("3"));

    // Clear all fields via mixed aliases
    recovery::clear_stay_on(wifi);
    recovery::clear_auto_dnd(usb);
    recovery::clear_bypass_charging(hw);
    recovery::clear_play_protect(usb);
    recovery::clear_oauth_packages(wifi);
    recovery::clear_learned_prev_protect_mode(hw);
    assert_eq!(recovery::get_stay_on(hw), None);
    assert_eq!(recovery::get_auto_dnd(hw), None);
    assert_eq!(recovery::get_bypass_charging(hw), None);
    assert_eq!(recovery::get_play_protect(hw), None);
    assert!(recovery::get_oauth_packages(hw).is_empty());
    assert_eq!(recovery::get_learned_prev_protect_mode(hw), None);

    // Corrupted JSON variants: truncated, wrong type, empty string
    for bad_json in ["{\"version\":1,\"records\":[", "{\"version\":\"bad\"}", ""] {
        std::fs::write(&jpath, bad_json).expect("write corrupt variant");
        let loaded = recovery::load_journal();
        assert!(loaded.records.is_empty());
        assert!(!jpath.exists(), "Corrupt journal '{}' must be archived", bad_json);
        assert!(corrupt_path.exists());
        let _ = std::fs::remove_file(&corrupt_path);
    }

    let _ = std::fs::remove_file(&jpath);
}

#[test]
fn m5_probe1_partial_adb_failure_retains_all_pending_recovery_flags() {
    use dtsync::adb::{recovery, AdbClient};

    let _g = CHALLENGER_JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let jpath = recovery::journal_path();
    let _ = std::fs::remove_file(&jpath);

    let ser = "M5_FAIL_RETENTION_SER";
    let hw = "M5_FAIL_RETENTION_HW";
    recovery::register_device_identity(hw, ser);
    recovery::record_stay_on(ser, "3");
    recovery::record_auto_dnd(ser, "2", "0");
    recovery::record_bypass_charging(ser, "0");
    recovery::record_play_protect(ser, Some("1"), Some("0"));
    recovery::record_oauth_packages(ser, &["com.ankama.dofustouch".to_string()]);

    let failing_adb = AdbClient {
        adb_path: PathBuf::from("nonexistent_adb_challenger_m5.exe"),
    };

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    rt.block_on(async {
        assert!(!dtsync::scrcpy::screen::recover_pending_session_cleanup(&failing_adb, ser).await);
        assert!(!failing_adb.restore_tablet_dnd_if_saved(ser).await);
        assert!(!failing_adb.restore_bypass_charging_if_saved(ser).await);
        assert!(!failing_adb.recover_pending_play_protect(ser).await);
        assert!(failing_adb.recover_pending_oauth(ser).await.is_empty());
    });

    // Every single flag MUST remain intact on disk after ADB failure
    assert_eq!(recovery::get_stay_on(hw).as_deref(), Some("3"));
    assert_eq!(recovery::get_auto_dnd(hw), Some(("2".to_string(), "0".to_string())));
    assert_eq!(recovery::get_bypass_charging(hw).as_deref(), Some("0"));
    assert!(recovery::get_play_protect(hw).is_some());
    assert_eq!(
        recovery::get_oauth_packages(hw),
        vec!["com.ankama.dofustouch".to_string()]
    );

    let _ = std::fs::remove_file(&jpath);
}

#[test]
fn m5_probe1_concurrent_journal_mutations_stress() {
    use dtsync::adb::recovery;

    let _g = CHALLENGER_JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let jpath = recovery::journal_path();
    let _ = std::fs::remove_file(&jpath);

    let mut handles = Vec::new();
    for tid in 0..8usize {
        handles.push(std::thread::spawn(move || {
            let usb = format!("M5_CONC_USB_{}", tid % 3);
            let wifi = format!("198.51.100.{}:5555", 10 + (tid % 3));
            let hw = format!("M5_CONC_HW_{}", tid % 3);
            for iter in 0..20usize {
                recovery::register_device_identity(&hw, &usb);
                recovery::record_stay_on(&usb, if iter % 2 == 0 { "3" } else { "0" });
                recovery::record_auto_dnd(&wifi, "2", "0");
                recovery::record_bypass_charging(&usb, "0");
                recovery::register_device_identity(&hw, &wifi);
                let _ = recovery::get_record(&hw);
                if iter % 5 == 0 {
                    recovery::clear_stay_on(&wifi);
                    recovery::clear_auto_dnd(&usb);
                }
            }
        }));
    }
    for h in handles {
        h.join().expect("Concurrent journal mutation thread panicked");
    }

    // Journal file must remain valid JSON after concurrent churn
    let loaded = recovery::load_journal();
    assert!(!loaded.records.is_empty());
    let _ = std::fs::remove_file(&jpath);
}

#[tokio::test]
async fn m5_probe2_malicious_packages_and_tcp_framing_edge_cases() {
    use dtsync::adb::{validate_package_name, AdbClient};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // Boundary valid 192 chars vs 193 chars
    let exact_192 = format!("com.{}", "a".repeat(188));
    assert_eq!(exact_192.len(), 192);
    assert!(validate_package_name(&exact_192).is_ok());
    let over_192 = format!("com.{}", "a".repeat(189));
    assert_eq!(over_192.len(), 193);
    assert!(validate_package_name(&over_192).is_err());

    let malicious = [
        "",
        "com.pkg$var",
        "com.pkg;id",
        "com..pkg",
        "com.pkg`whoami`",
        "com.pkg\nid",
        "com.pkg\rid",
        "com.pkg&&calc",
        "com.pkg|sh",
        "com.pkg$(reboot)",
        "-com.evil.flag",
    ];
    let adb = AdbClient {
        adb_path: PathBuf::from("nonexistent_adb_m5.exe"),
    };
    for bad in malicious {
        assert!(validate_package_name(bad).is_err(), "Must reject '{}'", bad);
        assert!(
            adb.resolve_launch_activity_for_package("SER", 0, bad)
                .await
                .is_empty(),
            "resolve_launch_activity_for_package must return empty for '{}'",
            bad
        );
    }

    // parse_devices_and_statuses_text edge cases
    let (d0, s0) = AdbClient::parse_devices_and_statuses_text("");
    assert!(d0.is_empty() && s0.is_empty());
    let (d0h, s0h) = AdbClient::parse_devices_and_statuses_text("List of devices attached\n\n");
    assert!(d0h.is_empty() && s0h.is_empty());

    let (d1, s1) = AdbClient::parse_devices_and_statuses_text(
        "R52X1\tdevice product:gts10u model:SM_X926B transport_id:1\n",
    );
    assert_eq!(d1.len(), 1);
    assert_eq!(d1[0].serial, "R52X1");
    assert_eq!(s1, vec![("R52X1".to_string(), "device".to_string())]);

    let (dm_h, sm_h) = AdbClient::parse_devices_and_statuses_text(
        "List of devices attached\nR52X1\tdevice model:SM_X926B\n192.168.1.9:5555\toffline\n",
    );
    assert_eq!(dm_h.len(), 1);
    assert_eq!(sm_h.len(), 2);

    let (dm_nh, sm_nh) = AdbClient::parse_devices_and_statuses_text(
        "R52X1\tdevice model:SM_X926B\n192.168.1.9:5555\tdevice model:Pixel_8\n",
    );
    assert_eq!(dm_nh.len(), 2);
    assert_eq!(sm_nh.len(), 2);

    // Mock TCP framing failure responses
    let cases: Vec<Vec<u8>> = vec![
        b"OK".to_vec(),                 // truncated status
        b"OKAY00".to_vec(),             // truncated length
        b"OKAYzzzz".to_vec(),           // invalid hex length
        b"OKAY0010short".to_vec(),      // truncated payload
        b"FAIL0009bad_frame".to_vec(),  // FAIL response
        b"NOPE0000".to_vec(),           // unknown status
    ];

    for resp_bytes in cases {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req = [0u8; 18];
                let _ = sock.read_exact(&mut req).await;
                let _ = sock.write_all(&resp_bytes).await;
            }
        });
        let res = AdbClient::query_adb_server_devices_l_tcp_addr(&addr.to_string()).await;
        assert!(res.is_err(), "Malformed/FAIL TCP response must return Err");
        let _ = srv.await;
    }

    // Valid empty 0-device TCP response
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut req = [0u8; 18];
            let _ = sock.read_exact(&mut req).await;
            let _ = sock.write_all(b"OKAY0000").await;
        }
    });
    let empty_ok = AdbClient::query_adb_server_devices_l_tcp_addr(&addr.to_string())
        .await
        .expect("OKAY0000 must succeed");
    assert_eq!(empty_ok, "");
    let _ = srv.await;
}

#[test]
fn m5_probe3_fit_aspect_timing_and_replay_concurrency_stress() {
    use dtsync::capture::pc_recorder::{
        compute_monotonic_sample_timing, fit_aspect_rect, InstantReplayBuffer,
    };

    // Extreme / zero / 1x1 dimensions
    assert_eq!(fit_aspect_rect(0, 0, 0, 0), (0, 0, 0, 0));
    assert_eq!(fit_aspect_rect(1, 1, 1, 1), (0, 0, 1, 1));
    assert_eq!(fit_aspect_rect(i32::MAX, 1, 1920, 1080), (0, 539, 1920, 1));
    assert_eq!(fit_aspect_rect(1, i32::MAX, 1920, 1080), (959, 0, 1, 1080));

    // Monotonic timing under zero / out-of-order / max Duration
    assert_eq!(compute_monotonic_sample_timing(Duration::ZERO, None, 0), (0, 10_000));
    let (p1, d1) = compute_monotonic_sample_timing(Duration::from_millis(500), Some(10_000_000), 333_333);
    assert_eq!(p1, 10_010_000);
    assert_eq!(d1, 333_333);
    let (pmax, _) = compute_monotonic_sample_timing(Duration::MAX, Some(i64::MAX - 100), 333_333);
    assert_eq!(pmax, i64::MAX);

    // Concurrent InstantReplayBuffer::set_enabled + push_bgra_at + buffered_seconds stress
    let buf = InstantReplayBuffer::default();
    let stop = Arc::new(AtomicBool::new(false));
    let mut workers = Vec::new();
    for tid in 0..6usize {
        let b = buf.clone();
        let s = stop.clone();
        workers.push(std::thread::spawn(move || {
            let bgra = vec![255u8; 64 * 64 * 4];
            let base = Instant::now();
            for iter in 0..40usize {
                if s.load(Ordering::Relaxed) {
                    break;
                }
                if tid % 2 == 0 {
                    b.set_enabled((tid + iter) % 2 == 0);
                } else {
                    b.push_bgra_at(64, 64, &bgra, base + Duration::from_millis((iter as u64) * 50));
                    let _ = b.buffered_seconds();
                }
            }
        }));
    }
    for w in workers {
        w.join().expect("InstantReplayBuffer stress thread must not panic");
    }
    stop.store(true, Ordering::Release);
    buf.set_enabled(false);
    assert!(!buf.is_enabled());
}

#[test]
fn m5_probe4_keyboard_hook_bounds_repeat_and_snapshot_idle_stability() {
    use dtsync::window::focus::{
        debug_enum_windows_call_count, reset_window_registry_for_test, snapshot_windows,
    };
    use dtsync::window::hooks::{
        clear_consumed_vks_in, process_keyboard_hook_event_in, KeyHookOutcome, QuickAction,
    };

    let bits = [
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
    ];

    // 1. Alt+F4 must NEVER be consumed
    assert_eq!(
        process_keyboard_hook_event_in(&bits, true, false, 0x73, false, false, true, true, true, false),
        KeyHookOutcome::PassThrough
    );
    // Ctrl+Shift+Alt+P must pass through
    assert_eq!(
        process_keyboard_hook_event_in(&bits, true, false, 0x50, true, true, true, true, true, false),
        KeyHookOutcome::PassThrough
    );
    // Ctrl+Shift+G quick action
    assert_eq!(
        process_keyboard_hook_event_in(&bits, true, false, 0x47, true, true, false, true, false, false),
        KeyHookOutcome::ConsumeQuick(QuickAction::ToggleGridFocus)
    );
    assert_eq!(
        process_keyboard_hook_event_in(&bits, false, true, 0x47, false, false, false, false, false, false),
        KeyHookOutcome::ConsumeKeyUp
    );

    // 2. Auto-repeat (multiple keydowns) + single keyup
    for _ in 0..5 {
        assert_eq!(
            process_keyboard_hook_event_in(&bits, true, false, 0x70, false, false, false, true, true, false),
            KeyHookOutcome::ConsumeSlot(1)
        );
    }
    assert_eq!(
        process_keyboard_hook_event_in(&bits, false, true, 0x70, false, false, false, true, true, false),
        KeyHookOutcome::ConsumeKeyUp
    );
    assert_eq!(
        process_keyboard_hook_event_in(&bits, false, true, 0x70, false, false, false, true, true, false),
        KeyHookOutcome::PassThrough
    );

    // 3. VK >= 256 bounds safety
    for vk in [256u32, 512, u32::MAX] {
        assert_eq!(
            process_keyboard_hook_event_in(&bits, true, false, vk, true, true, false, true, true, false),
            KeyHookOutcome::PassThrough
        );
        assert_eq!(
            process_keyboard_hook_event_in(&bits, false, true, vk, false, false, false, true, true, false),
            KeyHookOutcome::PassThrough
        );
    }
    clear_consumed_vks_in(&bits);

    // 4. snapshot_windows idle stability
    reset_window_registry_for_test();
    let _ = snapshot_windows();
    let count_after_init = debug_enum_windows_call_count();
    for _ in 0..10 {
        let _ = snapshot_windows();
    }
    assert_eq!(debug_enum_windows_call_count(), count_after_init);
}

#[test]
fn m5_probe4_recompute_mouse_hook_demand_concurrent_consistency() {
    use dtsync::window::hooks::{
        is_hover_focus_enabled, is_mouse_hook_demanded, set_hover_focus_enabled,
        update_mouse_hook_demand,
    };

    let _g = CHALLENGER_HOOK_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    set_hover_focus_enabled(false);
    update_mouse_hook_demand(false);
    assert!(!is_mouse_hook_demanded());

    // Stress concurrent toggling from 2 threads, then settle both inputs to false
    for _ in 0..200 {
        let t1 = std::thread::spawn(|| {
            for i in 0..50 {
                update_mouse_hook_demand(i % 2 == 0);
            }
            update_mouse_hook_demand(false);
        });
        let t2 = std::thread::spawn(|| {
            for i in 0..50 {
                set_hover_focus_enabled(i % 2 == 0);
            }
            set_hover_focus_enabled(false);
        });
        t1.join().unwrap();
        t2.join().unwrap();

        assert!(!is_hover_focus_enabled());
        assert!(
            !is_mouse_hook_demanded(),
            "MOUSE_HOOK_DEMAND drifted out of sync with HAS_OPEN_WINDOWS=false && HOVER_FOCUS_ENABLED=false!"
        );
    }
}

#[tokio::test]
async fn m5_probe5_adb_tcp_concurrent_track_devices_reconnect_and_shell_boundaries() {
    use dtsync::adb::{AdbClient, ADB_SHELL_TCP_MAX_BYTES, ADB_TRACK_DEVICES_MAX_FRAME_BYTES};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // 1. Two concurrent host:track-devices-l reconnect loops with Notify wakeups + oversized frame drop + EOF reconnect
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind track listener");
    let track_addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        // Accept up to 4 connections across 2 concurrent clients (initial + reconnect)
        for conn_idx in 0..4usize {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut req = [0u8; 24];
                if sock.read_exact(&mut req).await.is_err() {
                    return;
                }
                assert_eq!(&req, b"0014host:track-devices-l");
                if conn_idx < 2 {
                    let f1 = format!("TAB_CONC_{}\tdevice model:SM_X926B\n", conn_idx);
                    let wire = format!("OKAY{:04x}{}", f1.len(), f1);
                    let _ = sock.write_all(wire.as_bytes()).await;
                    // Force EOF so client exercises reconnect backoff
                } else {
                    let f2 = format!("TAB_RECONN_{}\tdevice model:SM_X926B\n", conn_idx);
                    let wire = format!("OKAY{:04x}{}", f2.len(), f2);
                    let _ = sock.write_all(wire.as_bytes()).await;
                    tokio::time::sleep(Duration::from_millis(80)).await;
                }
            });
        }
    });

    let stop = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::new();
    let mut rxs = Vec::new();
    let mut notifies = Vec::new();
    for _ in 0..2 {
        let (tx, rx) = tokio::sync::mpsc::channel::<String>(8);
        let notify = Arc::new(tokio::sync::Notify::new());
        let addr_s = track_addr.to_string();
        let stop_c = stop.clone();
        let notify_c = Some(notify.clone());
        handles.push(tokio::spawn(async move {
            AdbClient::run_track_devices_l_reconnect_loop_addr(&addr_s, tx, notify_c, stop_c).await;
        }));
        rxs.push(rx);
        notifies.push(notify);
    }

    for (idx, rx) in rxs.iter_mut().enumerate() {
        let first = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .expect("first frame timeout")
            .expect("first frame");
        assert!(first.contains("TAB_CONC_"));
        let second = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("reconnected frame timeout")
            .expect("reconnected frame");
        assert!(
            second.contains("TAB_RECONN_") || second.contains("TAB_CONC_"),
            "Worker {} expected reconnected frame, got: {}",
            idx,
            second
        );
    }
    stop.store(true, Ordering::Release);
    drop(rxs);
    for h in handles {
        let _ = tokio::time::timeout(Duration::from_secs(2), h).await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(2), server).await;

    // Oversized track-devices-l frame (> ADB_TRACK_DEVICES_MAX_FRAME_BYTES) must error cleanly
    let over_track_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let over_track_addr = over_track_listener.local_addr().unwrap();
    let over_srv = tokio::spawn(async move {
        let (mut sock, _) = over_track_listener.accept().await.unwrap();
        let mut req = [0u8; 24];
        let _ = sock.read_exact(&mut req).await;
        // 0xffff = 65535 fits in 4 hex digits; test direct stream error when header > max_bytes (or invalid)
        // Actually 4 hex digits max is 0xFFFF (65535) < 256*1024; verify 0xFFFF truncated EOF returns Err!
        let _ = sock.write_all(b"OKAYffffshort").await;
    });
    let (otx, _orx) = tokio::sync::mpsc::channel::<String>(2);
    let ostop = Arc::new(AtomicBool::new(false));
    let ores = AdbClient::stream_track_devices_l_tcp_addr(
        &over_track_addr.to_string(),
        otx,
        None,
        ostop,
    )
    .await;
    assert!(ores.is_err());
    let _ = over_srv.await;
    assert_eq!(ADB_TRACK_DEVICES_MAX_FRAME_BYTES, 256 * 1024);

    // 2. shell_tcp_addr exact 1 MB (ADB_SHELL_TCP_MAX_BYTES) vs 1 MB + 1 byte rejection + timeout + fallback
    // 2a. Exact 1 MB (1_048_576 bytes) succeeds
    let exact_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let exact_addr = exact_listener.local_addr().unwrap();
    let exact_srv = tokio::spawn(async move {
        let (mut sock, _) = exact_listener.accept().await.unwrap();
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
        sock.write_all(&vec![b'A'; ADB_SHELL_TCP_MAX_BYTES])
            .await
            .unwrap();
    });
    let exact_out = AdbClient::shell_tcp_addr(
        &exact_addr.to_string(),
        "SER_EXACT",
        "cat big",
        Duration::from_secs(4),
        ADB_SHELL_TCP_MAX_BYTES,
    )
    .await
    .expect("Exact 1 MB output must be accepted");
    assert_eq!(exact_out.len(), ADB_SHELL_TCP_MAX_BYTES);
    exact_srv.await.unwrap();

    // 2b. 1 MB + 1 byte (1_048_577 bytes) is rejected
    let over_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let over_addr = over_listener.local_addr().unwrap();
    let over_shell_srv = tokio::spawn(async move {
        let (mut sock, _) = over_listener.accept().await.unwrap();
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
        let _ = sock
            .write_all(&vec![b'B'; ADB_SHELL_TCP_MAX_BYTES + 1])
            .await;
    });
    let over_err = AdbClient::shell_tcp_addr(
        &over_addr.to_string(),
        "SER_OVER",
        "dumpsys",
        Duration::from_secs(4),
        ADB_SHELL_TCP_MAX_BYTES,
    )
    .await
    .expect_err("Output > 1 MB must be rejected");
    assert!(over_err.to_string().contains("exceeded"));
    let _ = over_shell_srv.await;

    // 2c. Timeout + fallback on stall / closed port
    let stall_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stall_addr = stall_listener.local_addr().unwrap();
    let stall_srv = tokio::spawn(async move {
        let (mut sock, _) = stall_listener.accept().await.unwrap();
        let mut buf = [0u8; 64];
        let _ = sock.read(&mut buf).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    });
    let timeout_err = AdbClient::shell_tcp_addr(
        &stall_addr.to_string(),
        "SER_STALL",
        "getprop",
        Duration::from_millis(80),
        ADB_SHELL_TCP_MAX_BYTES,
    )
    .await
    .expect_err("Stalled TCP server must trigger timeout Err");
    assert!(timeout_err.to_string().contains("Timeout"));
    let _ = stall_srv.await;

    // Empty serial / empty cmd / oversized command (> 65535 bytes) rejected cleanly
    assert!(
        AdbClient::shell_tcp_addr(&exact_addr.to_string(), "", "id", Duration::from_secs(1), 1024)
            .await
            .is_err()
    );
    assert!(
        AdbClient::shell_tcp_addr(
            &exact_addr.to_string(),
            "SER",
            "   ",
            Duration::from_secs(1),
            1024
        )
        .await
        .is_err()
    );
    let huge_cmd = "x".repeat(70_000);
    assert!(
        AdbClient::shell_tcp_addr(
            &exact_addr.to_string(),
            "SER",
            &huge_cmd,
            Duration::from_secs(1),
            1024
        )
        .await
        .is_err()
    );

    // Unreachable TCP endpoint falls back transparently to adb.exe subprocess
    let dead_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_addr = dead_listener.local_addr().unwrap();
    drop(dead_listener);
    let adb = AdbClient {
        adb_path: PathBuf::from("nonexistent_adb_m5_fallback.exe"),
    };
    let fb_err = adb
        .shell_with_tcp_addr_or_fallback(&dead_addr.to_string(), "SER_FB", &["id"])
        .await
        .expect_err("TCP connect refusal must fall back to adb.exe subprocess");
    assert!(fb_err
        .to_string()
        .contains("Failed to execute adb shell async"));
}

#[test]
fn m5_probe6_mf_mp4_multi_second_av_mux_isobmff_and_replay_edge_cases() {
    use dtsync::capture::pc_recorder::{InstantReplayBuffer, MfMp4Writer, REPLAY_MAX_FRAMES};

    fn parse_isobmff_boxes(data: &[u8]) -> Vec<(&[u8; 4], &[u8])> {
        let mut out = Vec::new();
        let mut pos = 0usize;
        while pos + 8 <= data.len() {
            let size32 = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
            let tag: &[u8; 4] = data[pos + 4..pos + 8].try_into().unwrap();
            let (hdr_len, box_len) = if size32 == 1 {
                if pos + 16 > data.len() {
                    break;
                }
                let size64 = u64::from_be_bytes(data[pos + 8..pos + 16].try_into().unwrap());
                (16usize, usize::try_from(size64).unwrap_or(data.len() - pos))
            } else if size32 == 0 {
                (8usize, data.len() - pos)
            } else {
                (8usize, size32 as usize)
            };
            if box_len < hdr_len || pos + box_len > data.len() {
                break;
            }
            out.push((tag, &data[pos + hdr_len..pos + box_len]));
            pos += box_len;
        }
        out
    }

    fn find_box<'a>(data: &'a [u8], target: &[u8; 4]) -> Option<&'a [u8]> {
        for (tag, body) in parse_isobmff_boxes(data) {
            if tag == target {
                return Some(body);
            }
        }
        None
    }

    fn parse_stts(stts_body: &[u8]) -> Vec<(u32, u32)> {
        if stts_body.len() < 8 {
            return Vec::new();
        }
        let count = u32::from_be_bytes(stts_body[4..8].try_into().unwrap()) as usize;
        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let off = 8 + i * 8;
            if off + 8 > stts_body.len() {
                break;
            }
            let sample_count = u32::from_be_bytes(stts_body[off..off + 4].try_into().unwrap());
            let sample_delta = u32::from_be_bytes(stts_body[off + 4..off + 8].try_into().unwrap());
            entries.push((sample_count, sample_delta));
        }
        entries
    }

    // 1. Multi-second (2.2s @ 60 FPS video + 20ms AAC audio) interleaved muxing with jitter
    let out_path = std::env::temp_dir().join(format!("dtsync_m5_multi_av_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&out_path);
    struct CleanMp4(PathBuf);
    impl Drop for CleanMp4 {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _clean = CleanMp4(out_path.clone());

    let w = 320u32;
    let h = 180u32;
    let mut writer = MfMp4Writer::new_with_audio(&out_path, w, h, 60, 4_000_000, true)
        .expect("MfMp4Writer::new_with_audio(..., true) must succeed");
    assert!(writer.has_audio_stream());

    // Odd PCM stereo length must fail cleanly
    assert!(writer.write_pcm_audio_at(&[100i16, -100, 50], Duration::ZERO).is_err());

    let mut frame = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut pcm = Vec::with_capacity(960 * 2);
    for i in 0..960usize {
        let s = ((i as f64 * 440.0 * 2.0 * std::f64::consts::PI / 48_000.0).sin() * 6000.0) as i16;
        pcm.push(s);
        pcm.push(s);
    }

    // Write 132 video frames (~2.2s @ 60 FPS) interleaved with 110 audio chunks (2.2s @ 20ms),
    // intentionally injecting duplicate/jittery elapsed values to test per-stream monotonic clocks.
    let mut a_idx = 0u64;
    for v_idx in 0..132u64 {
        let v_ms = if v_idx == 10 {
            // jitter backwards slightly relative to v_idx=9 -> per-stream monotonic clock must keep increasing
            9 * 16
        } else {
            (v_idx * 1000) / 60
        };
        for px in frame.as_chunks_mut::<4>().0 {
            px[0] = ((v_idx * 5) % 255) as u8;
            px[1] = 110;
            px[2] = 220u8.saturating_sub(((v_idx * 3) % 200) as u8);
            px[3] = 255;
        }
        writer
            .write_bgra_frame_at(&frame, Duration::from_millis(v_ms))
            .expect("write multi-second video frame");

        while a_idx < 110 && a_idx * 20 <= (v_idx * 1000) / 60 {
            let a_ms = if a_idx == 15 { 14 * 20 } else { a_idx * 20 };
            writer
                .write_pcm_audio_at(&pcm, Duration::from_millis(a_ms))
                .expect("write multi-second AAC audio chunk");
            a_idx += 1;
        }
    }
    writer.finalize().expect("finalize multi-second A/V MP4");

    let bytes = std::fs::read(&out_path).expect("read multi-second A/V MP4");
    let top = parse_isobmff_boxes(&bytes);
    assert!(top.iter().any(|(t, _)| *t == b"ftyp"), "Missing ftyp box");
    assert!(top.iter().any(|(t, _)| *t == b"mdat"), "Missing mdat box");
    let moov = top
        .iter()
        .find(|(t, _)| *t == b"moov")
        .map(|(_, b)| *b)
        .expect("Missing moov box");

    let mut found_avc1_stts = false;
    let mut found_mp4a_stts = false;
    for (tag, trak_body) in parse_isobmff_boxes(moov) {
        if tag != b"trak" {
            continue;
        }
        let mdia = find_box(trak_body, b"mdia").expect("trak missing mdia");
        let mdhd = find_box(mdia, b"mdhd").expect("mdia missing mdhd");
        let timescale = if mdhd.first().copied() == Some(1) {
            u32::from_be_bytes(mdhd[20..24].try_into().unwrap())
        } else {
            u32::from_be_bytes(mdhd[12..16].try_into().unwrap())
        };
        assert!(timescale > 0);
        let minf = find_box(mdia, b"minf").expect("mdia missing minf");
        let stbl = find_box(minf, b"stbl").expect("minf missing stbl");
        let stsd = find_box(stbl, b"stsd").expect("stbl missing stsd");
        let stts = find_box(stbl, b"stts").expect("stbl missing stts");
        let entries = parse_stts(stts);
        assert!(!entries.is_empty(), "stts must have at least one timing entry");

        let total_samples: u64 = entries.iter().map(|(c, _)| *c as u64).sum();
        let total_ticks: u64 = entries.iter().map(|(c, d)| (*c as u64) * (*d as u64)).sum();
        let track_secs = (total_ticks as f64) / (timescale as f64);

        // Verify strictly non-negative/valid sample deltas (no zero-duration wraparound)
        assert!(
            entries.iter().all(|(c, d)| *c > 0 && *d > 0),
            "All stts entries must have positive sample count and non-zero monotonic delta: {:?}",
            entries
        );

        if stsd.windows(4).any(|w| w == b"avc1") {
            found_avc1_stts = true;
            assert_eq!(total_samples, 132, "Video track must contain all 132 encoded frames");
            assert!(
                (1.8..=3.0).contains(&track_secs),
                "Video track duration expected ~2.2s, got {:.3}s",
                track_secs
            );
        } else if stsd.windows(4).any(|w| w == b"mp4a") {
            found_mp4a_stts = true;
            assert!(
                total_samples >= 80,
                "Audio track must contain >= 80 AAC frames, got {}",
                total_samples
            );
            assert!(
                (1.8..=3.0).contains(&track_secs),
                "Audio track duration expected ~2.2s, got {:.3}s",
                track_secs
            );
        }
    }
    assert!(found_avc1_stts, "Valid avc1 video track stts not found in moov");
    assert!(found_mp4a_stts, "Valid mp4a audio track stts not found in moov");

    // 2. InstantReplayBuffer edge cases: audio-only (missing keyframes), pre-keyframe audio trim,
    //    dimension change reset, and REPLAY_MAX_FRAMES GOP eviction keeping leading keyframe.
    let audio_only_buf = InstantReplayBuffer::default();
    audio_only_buf.push_audio_chunk_at(vec![0i16; 960 * 2], Instant::now());
    let err_path = std::env::temp_dir().join(format!("dtsync_m5_no_kf_{}.mp4", std::process::id()));
    assert!(audio_only_buf.save_replay_to_mp4(&err_path).is_err());

    let buf = InstantReplayBuffer::default();
    let base = Instant::now();
    // Push audio BEFORE first frame (must be trimmed away)
    buf.push_audio_chunk_at(vec![500i16; 960 * 2], base);
    // Push 16x16 first (will be cleared on dim change)
    let small = vec![128u8; 16 * 16 * 4];
    buf.push_bgra_at(16, 16, &small, base + Duration::from_millis(50));

    // Dimension change to 64x64 resets ring cleanly, then push > REPLAY_MAX_FRAMES (620 frames)
    let mut bgra64 = vec![0u8; 64 * 64 * 4];
    for i in 0..(REPLAY_MAX_FRAMES as u64 + 20) {
        let ts = base + Duration::from_millis(100 + i * 50);
        for px in bgra64.as_chunks_mut::<4>().0 {
            px[0] = (i % 250) as u8;
            px[1] = 140;
            px[2] = 60;
            px[3] = 255;
        }
        buf.push_bgra_at(64, 64, &bgra64, ts);
        if i % 4 == 0 {
            buf.push_audio_chunk_at(vec![800i16; 960 * 2], ts);
        }
    }

    let replay_out =
        std::env::temp_dir().join(format!("dtsync_m5_replay_gop_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&replay_out);
    let _clean_replay = CleanMp4(replay_out.clone());
    let secs = buf
        .save_replay_to_mp4(&replay_out)
        .expect("Replay after GOP eviction & dim change must start on keyframe and succeed");
    assert!((25..=31).contains(&secs), "Expected ~30s replay after 600-frame cap, got {}s", secs);
    let r_bytes = std::fs::read(&replay_out).expect("read replay gop mp4");
    for tag in [b"ftyp", b"moov", b"mdat", b"avc1", b"mp4a"] {
        assert!(r_bytes.windows(4).any(|w| w == tag));
    }
}

#[test]
fn m5_probe7_updater_fail_closed_allowlist_downgrade_sha256_and_zip_slip() {
    use dtsync::ipc::workspace::{
        build_update_swap_script, extract_zip_safe, is_allowed_redirect_final_url,
        is_allowed_release_url, is_safe_version_label, parse_newer_github_release,
        parse_sha256_for_asset,
    };
    use dtsync::storage::sha256_file;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    // 1. Allowlist URL checks
    assert!(is_allowed_release_url(
        "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync-v1.4.0.zip"
    ));
    for bad_url in [
        "",
        "http://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync.zip",
        "https://github.com/EvilOrg/DTsync/releases/download/v1.4.0/DTSync.zip",
        "https://evil.com/JstAstranga/DTsync/releases/DTSync.zip",
        "https://github.com/JstAstranga/DTsync/releases/@evil.com/DTSync.zip",
        "https://github.com/JstAstranga/DTsync/releases/v1\\evil.zip",
        "https://github.com/JstAstranga/DTsync/releases/v1\nevil",
    ] {
        assert!(!is_allowed_release_url(bad_url), "Must reject release URL: {}", bad_url);
    }

    // 2. Redirect downgrade & host-confusion rejection
    for ok_redir in [
        "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync.zip",
        "https://objects.githubusercontent.com/github-production-release-asset-123/DTSync.zip",
        "https://release-assets.githubusercontent.com/github-production-release-asset-456/DTSync.zip",
    ] {
        assert!(is_allowed_redirect_final_url(ok_redir), "Must accept redirect: {}", ok_redir);
    }
    for bad_redir in [
        "http://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync.zip",
        "http://objects.githubusercontent.com/asset.zip",
        "http://release-assets.githubusercontent.com/asset.zip",
        "https://objects.githubusercontent.com.evil.com/asset.zip",
        "https://github.com@evil.com/asset.zip",
        "https://evil.com/asset.zip",
        "ftp://objects.githubusercontent.com/asset.zip",
        "file:///C:/Windows/System32/calc.exe",
    ] {
        assert!(!is_allowed_redirect_final_url(bad_redir), "Must reject redirect: {}", bad_redir);
    }

    // 3. Version label sanitization
    assert!(is_safe_version_label("1.4.0"));
    assert!(is_safe_version_label("v1.4.0-rc1"));
    assert!(!is_safe_version_label("../1.4.0"));
    assert!(!is_safe_version_label("1.4.0;calc"));
    assert!(!is_safe_version_label(""));

    // 4. SHA256SUMS.txt parsing + mismatch fail-closed
    let sums_txt = "\
# Official DTSync release checksums\r\n\
AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA *./DTSync-v1.4.0-win64.zip\r\n\
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  other.txt\n\
short_bad_hash  broken.zip\n";
    assert_eq!(
        parse_sha256_for_asset(sums_txt, "DTSync-v1.4.0-win64.zip").as_deref(),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    assert_eq!(parse_sha256_for_asset(sums_txt, "missing.zip"), None);
    assert_eq!(parse_sha256_for_asset(sums_txt, "broken.zip"), None);
    assert_eq!(parse_sha256_for_asset(sums_txt, "../DTSync-v1.4.0-win64.zip"), None);

    // 5. GitHub release JSON parser ignores drafts, prereleases, older/equal versions, and untrusted asset URLs
    let bad_asset_release = serde_json::json!({
        "tag_name": "v9.9.9",
        "draft": false,
        "prerelease": false,
        "html_url": "https://github.com/JstAstranga/DTsync/releases/tag/v9.9.9",
        "assets": [
            { "name": "DTSync.zip", "browser_download_url": "https://evil.com/DTSync.zip" },
            { "name": "SHA256SUMS.txt", "browser_download_url": "http://github.com/JstAstranga/DTsync/releases/download/v9.9.9/SHA256SUMS.txt" }
        ]
    })
    .to_string();
    let parsed_bad = parse_newer_github_release(&bad_asset_release, "1.3.0").unwrap();
    let parsed_val: serde_json::Value = serde_json::from_str(&parsed_bad).unwrap();
    assert!(parsed_val.get("download_url").is_none());
    assert!(parsed_val.get("sha256_url").is_none());

    let draft_rel = serde_json::json!({
        "tag_name": "v9.9.9",
        "draft": true,
        "prerelease": false
    })
    .to_string();
    assert!(parse_newer_github_release(&draft_rel, "1.3.0").is_none());

    // 6. Zip-Slip rejection + SHA-256 mismatch + clean extraction
    let dir = std::env::temp_dir().join(format!("dtsync_m5_updater_zip_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    for (idx, evil_entry) in [
        "../evil_slip.txt",
        "sub/../../evil_slip2.txt",
        "..\\evil_win_slip.txt",
        "/abs_evil.txt",
        "C:drive_evil.txt",
    ]
    .iter()
    .enumerate()
    {
        let zip_p = dir.join(format!("evil_{}.zip", idx));
        {
            let f = std::fs::File::create(&zip_p).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file(*evil_entry, SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"pwned").unwrap();
            zw.finish().unwrap();
        }
        let ext_dir = dir.join(format!("ext_evil_{}", idx));
        assert!(
            extract_zip_safe(&zip_p, &ext_dir).is_err(),
            "Zip-Slip entry '{}' must be rejected",
            evil_entry
        );
    }

    let clean_zip = dir.join("DTSync-v1.4.0-win64.zip");
    {
        let f = std::fs::File::create(&clean_zip).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        zw.start_file("DTSync.exe", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"fake-exe-bytes").unwrap();
        zw.start_file("tools/adb.exe", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"fake-adb-bytes").unwrap();
        zw.finish().unwrap();
    }
    let actual_sha = sha256_file(&clean_zip).unwrap();
    let expected_wrong = parse_sha256_for_asset(sums_txt, "DTSync-v1.4.0-win64.zip").unwrap();
    assert_ne!(actual_sha, expected_wrong);

    let ext_ok = dir.join("ext_clean");
    let count = extract_zip_safe(&clean_zip, &ext_ok).expect("clean zip must extract");
    assert_eq!(count, 2);
    assert!(ext_ok.join("DTSync.exe").is_file());
    assert!(ext_ok.join("tools").join("adb.exe").is_file());

    let ps_script = build_update_swap_script(
        1234,
        &dir.join("it's_extracted"),
        &dir.join("it's_install"),
    );
    assert!(ps_script.contains("it''s_extracted"));
    assert!(ps_script.contains("msedgewebview2"));

    let _ = std::fs::remove_dir_all(&dir);
}

static CHALLENGER_SETTINGS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn m5_probe8_remediation_ipc_relaunch_and_class_scoping_boundaries() {
    use dtsync::adb::AdbClient;
    use dtsync::capture::CaptureManager;
    use dtsync::ipc::{handle_ipc_message, IpcContext, IpcMessage, UserEvent};
    use dtsync::scrcpy::ScrcpyManager;
    use dtsync::window::settings::{
        load_app_settings, save_app_setting, set_test_settings_path_override,
    };
    use std::collections::{HashMap, HashSet};
    use tao::event_loop::EventLoopBuilder;
    use tao::platform::windows::EventLoopBuilderExtWindows;

    let _guard = CHALLENGER_SETTINGS_LOCK.lock().await;
    let temp_path = std::env::temp_dir()
        .join(format!("dtsync_m5_probe8_settings_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&temp_path);
    set_test_settings_path_override(Some(temp_path.clone()));
    struct ResetSettings(PathBuf);
    impl Drop for ResetSettings {
        fn drop(&mut self) {
            set_test_settings_path_override(None);
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _reset = ResetSettings(temp_path);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event()
        .with_any_thread(true)
        .build();
    let proxy = event_loop.create_proxy();
    let adb = AdbClient {
        adb_path: PathBuf::from("nonexistent_adb_probe8.exe"),
    };
    let scrcpy = ScrcpyManager::new(adb.clone()).expect("ScrcpyManager init");

    // 1. Stale/dead PIDs in active_device_processes & mirror_processes must be pruned cleanly
    //    without attempting to spawn scrcpy.exe.
    {
        let mut procs = scrcpy
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        procs.insert(("SER_STALE".to_string(), 0), 0);
        procs.insert(("SER_STALE".to_string(), 10), u32::MAX);
    }
    {
        let mut mirrors = scrcpy
            .mirror_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        mirrors.insert("SER_STALE".to_string(), u32::MAX);
    }
    let relaunched_accs = scrcpy
        .restart_active_accounts(None, |uid| format!("Acc {}", uid), None)
        .await;
    assert!(relaunched_accs.is_empty());
    assert!(
        scrcpy
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty(),
        "Dead account PIDs must be pruned during restart_active_accounts"
    );
    let relaunched_mirrors = scrcpy.restart_active_mirrors(None).await;
    assert!(relaunched_mirrors.is_empty());

    let ctx = IpcContext {
        adb,
        scrcpy,
        capture: CaptureManager::default(),
        proxy,
        rt_handle: tokio::runtime::Handle::current(),
        active_serial: Arc::new(Mutex::new(String::new())),
        qr_pairing_active: Arc::new(AtomicBool::new(false)),
        qr_pairing_seq: Arc::new(AtomicU64::new(0)),
        paused_devices: Arc::new(Mutex::new(HashSet::new())),
        accounts_cache_epoch: Arc::new(AtomicU64::new(0)),
        last_mute_toggle_at: Arc::new(Mutex::new(None)),
    };

    // 2. apply-and-relaunch / apply_and_relaunch IPC dispatch completes cleanly with 0 active sessions
    for act in ["apply-and-relaunch", "apply_and_relaunch"] {
        let msg: IpcMessage = serde_json::from_str(&format!(
            r#"{{"action":"{}","device_serial":"SER_NONE"}}"#,
            act
        ))
        .expect("deserialize apply_and_relaunch");
        handle_ipc_message(&ctx, msg);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 3. set_pc_rec_audio end-to-end via handle_ipc_message (explicit true, explicit false, toggle None)
    assert!(!ctx.capture.is_pc_rec_audio_enabled());
    let msg_toggle_on: IpcMessage =
        serde_json::from_str(r#"{"action":"set_pc_rec_audio"}"#).expect("toggle on");
    handle_ipc_message(&ctx, msg_toggle_on);
    assert!(ctx.capture.is_pc_rec_audio_enabled());
    assert!(ctx.capture.status_payload().pc_rec_audio_enabled);
    assert_eq!(
        load_app_settings().get("dtsync_pc_rec_audio").map(String::as_str),
        Some("true")
    );

    let msg_toggle_off: IpcMessage =
        serde_json::from_str(r#"{"action":"set-pc-rec-audio"}"#).expect("toggle off");
    handle_ipc_message(&ctx, msg_toggle_off);
    assert!(!ctx.capture.is_pc_rec_audio_enabled());
    assert!(!ctx.capture.status_payload().pc_rec_audio_enabled);
    assert_eq!(
        load_app_settings().get("dtsync_pc_rec_audio").map(String::as_str),
        Some("false")
    );

    // 4. set_account_class scoped key update + empty class_id clears BOTH scoped & legacy keys
    let mut seed_classes = HashMap::new();
    seed_classes.insert("SER_A:0".to_string(), "iop".to_string());
    seed_classes.insert("0".to_string(), "cra".to_string());
    seed_classes.insert("SER_B:0".to_string(), "eni".to_string());
    save_app_setting(
        "dtsync_account_classes",
        &serde_json::to_string(&seed_classes).expect("serialize seed classes"),
    )
    .expect("save seed classes");

    let msg_update: IpcMessage = serde_json::from_str(
        r#"{"action":"set_account_class","device_serial":"SER_A","user_id":0,"class_id":"sacrieur"}"#,
    )
    .expect("deserialize scoped update");
    handle_ipc_message(&ctx, msg_update);

    let after_update: HashMap<String, String> = serde_json::from_str(
        load_app_settings()
            .get("dtsync_account_classes")
            .map(String::as_str)
            .unwrap_or("{}"),
    )
    .expect("parse after_update");
    assert_eq!(after_update.get("SER_A:0").map(String::as_str), Some("sacrieur"));
    assert_eq!(after_update.get("SER_B:0").map(String::as_str), Some("eni"));

    let msg_clear_scoped: IpcMessage = serde_json::from_str(
        r#"{"action":"set_account_class","device_serial":"SER_A","user_id":0,"class_id":""}"#,
    )
    .expect("deserialize scoped clear");
    handle_ipc_message(&ctx, msg_clear_scoped);

    let after_clear: HashMap<String, String> = serde_json::from_str(
        load_app_settings()
            .get("dtsync_account_classes")
            .map(String::as_str)
            .unwrap_or("{}"),
    )
    .expect("parse after_clear");
    assert!(!after_clear.contains_key("SER_A:0"));
    assert!(
        !after_clear.contains_key("0"),
        "Clearing scoped class_id must also remove legacy un-scoped uid key"
    );
    assert_eq!(
        after_clear.get("SER_B:0").map(String::as_str),
        Some("eni"),
        "Clearing SER_A must not touch SER_B"
    );
}

#[tokio::test]
async fn m5_probe9_wasapi_silence_zero_drift_pause_sync_and_system32_boundaries() {
    use dtsync::adb::AdbClient;
    use dtsync::capture::pc_recorder::wasapi_audio::{
        collect_silence_deadlines, RecordingPauseClock, AUDIO_SILENCE_STEP,
    };
    use dtsync::storage::{resolve_system32_curl, resolve_system32_exe_checked};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // 1. 1,000 simulated 15.625ms Windows timer wakes (15.625s): zero cumulative silence drift
    let base = Instant::now();
    let mut next_deadline = base + AUDIO_SILENCE_STEP;
    let mut emitted_timestamps = Vec::new();
    for tick in 1..=1000u64 {
        let now = base + Duration::from_micros(tick * 15_625);
        for ts in collect_silence_deadlines(now, &mut next_deadline, 8) {
            emitted_timestamps.push(ts.duration_since(base));
        }
    }
    assert_eq!(emitted_timestamps.len(), 781);
    for (idx, ts) in emitted_timestamps.iter().enumerate() {
        assert_eq!(
            *ts,
            Duration::from_millis(((idx as u64) + 1) * 20),
            "Silence chunk {} drifted off exact 20ms grid",
            idx
        );
    }

    // 2. Multi-cycle minimize/restore A/V clock alignment
    let pause_clock = RecordingPauseClock::default();
    let mut video_paused_total = Duration::ZERO;
    for cycle_ms in [1200u64, 3450, 750] {
        pause_clock.set_paused(true);
        let dt = Duration::from_millis(cycle_ms);
        video_paused_total += dt;
        pause_clock.add_paused_duration(dt);
        pause_clock.set_paused(false);
    }
    assert_eq!(pause_clock.paused_total(), video_paused_total);
    let wall = Duration::from_millis(12_000);
    assert_eq!(
        wall.saturating_sub(video_paused_total),
        wall.saturating_sub(pause_clock.paused_total())
    );

    // 3. resolve_system32_exe_checked traversal/invalid-name rejection
    for bad_exe in [
        "",
        "   ",
        "../curl.exe",
        "sub\\curl.exe",
        "sub/curl.exe",
        "C:curl.exe",
        "nonexistent_dtsync_probe9.exe",
    ] {
        assert!(
            resolve_system32_exe_checked(bad_exe).is_err(),
            "Must reject invalid/missing System32 executable '{}'",
            bad_exe
        );
    }
    let curl = resolve_system32_curl().expect("System32 curl.exe must resolve");
    assert!(curl.is_absolute() && curl.is_file());

    // 4. run_track_devices_l_reconnect_loop_addr exits promptly while idle on rx drop / stop
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let (hold_tx, mut hold_rx) = tokio::sync::mpsc::channel::<tokio::net::TcpStream>(4);
    let srv = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut req = [0u8; 24];
            sock.read_exact(&mut req).await.expect("read req");
            assert_eq!(&req, b"0014host:track-devices-l");
            sock.write_all(b"OKAY").await.expect("write OKAY");
            let _ = hold_tx.send(sock).await;
        }
    });

    let (tx1, rx1) = tokio::sync::mpsc::channel::<String>(4);
    let stop1 = Arc::new(AtomicBool::new(false));
    let addr1 = addr.to_string();
    let t1 = tokio::spawn(async move {
        AdbClient::run_track_devices_l_reconnect_loop_addr(&addr1, tx1, None, stop1).await;
    });
    let _sock1 = hold_rx.recv().await.expect("hold1");
    drop(rx1);
    tokio::time::timeout(Duration::from_millis(450), t1)
        .await
        .expect("reconnect loop must exit < 450ms on rx drop")
        .expect("t1 join");

    let (tx2, _rx2) = tokio::sync::mpsc::channel::<String>(4);
    let stop2 = Arc::new(AtomicBool::new(false));
    let stop2_c = stop2.clone();
    let addr2 = addr.to_string();
    let t2 = tokio::spawn(async move {
        AdbClient::run_track_devices_l_reconnect_loop_addr(&addr2, tx2, None, stop2_c).await;
    });
    let _sock2 = hold_rx.recv().await.expect("hold2");
    stop2.store(true, Ordering::Release);
    tokio::time::timeout(Duration::from_millis(450), t2)
        .await
        .expect("reconnect loop must exit < 450ms on stop flag")
        .expect("t2 join");
    srv.await.expect("srv join");

    // 5. install_existing_package_with_tcp_addr rejects Error: and Exception over TCP shell
    let inst_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind inst");
    let inst_addr = inst_listener.local_addr().expect("inst addr");
    let inst_srv = tokio::spawn(async move {
        for reply in [
            "OKAYError: Unknown package com.ankama.dofustouch\n",
            "OKAYjava.lang.IllegalStateException: profile stopped\n",
        ] {
            let (mut sock, _) = inst_listener.accept().await.expect("accept inst");
            let mut len_buf = [0u8; 4];
            sock.read_exact(&mut len_buf).await.expect("len1");
            let l1 = usize::from_str_radix(std::str::from_utf8(&len_buf).expect("utf8"), 16)
                .expect("hex1");
            let mut p1 = vec![0u8; l1];
            sock.read_exact(&mut p1).await.expect("p1");
            sock.write_all(b"OKAY").await.expect("okay1");

            sock.read_exact(&mut len_buf).await.expect("len2");
            let l2 = usize::from_str_radix(std::str::from_utf8(&len_buf).expect("utf8"), 16)
                .expect("hex2");
            let mut p2 = vec![0u8; l2];
            sock.read_exact(&mut p2).await.expect("p2");
            sock.write_all(reply.as_bytes()).await.expect("reply");
        }
    });
    let adb = AdbClient {
        adb_path: PathBuf::from("nonexistent_adb_probe9.exe"),
    };
    assert!(adb
        .install_existing_package_with_tcp_addr(
            &inst_addr.to_string(),
            "TAB_P9",
            10,
            "com.ankama.dofustouch"
        )
        .await
        .is_err());
    assert!(adb
        .install_existing_package_with_tcp_addr(
            &inst_addr.to_string(),
            "TAB_P9",
            10,
            "com.ankama.dofustouch"
        )
        .await
        .is_err());
    assert!(adb
        .install_existing_package_with_tcp_addr(
            &inst_addr.to_string(),
            "TAB_P9",
            10,
            "com.bad;rm"
        )
        .await
        .is_err());
    inst_srv.await.expect("inst_srv join");
}
