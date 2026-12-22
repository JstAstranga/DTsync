use std::path::PathBuf;

#[test]
fn m4_polling_uses_tcp_discovery_and_unified_recovery_without_kill_server() {
    let polling_mod = include_str!("../src/polling/mod.rs");
    let polling_recovery = include_str!("../src/polling/recovery.rs");
    let polling_auto = include_str!("../src/polling/auto_connect.rs");

    assert!(
        polling_mod.contains("list_devices_and_statuses_tcp_or_fallback_async"),
        "polling loop must use TCP 127.0.0.1:5037 with clean fallback"
    );
    assert!(
        !polling_mod.contains("restart_adb_server_async")
            && !polling_recovery.contains("restart_adb_server_async")
            && !polling_auto.contains("restart_adb_server_async"),
        "polling loop must never automatically run restart_adb_server_async (adb kill-server)"
    );
    assert!(
        polling_recovery.contains("ensure_adb_server_started_async")
            && polling_recovery.contains("reconnect_offline_async"),
        "USB recovery in polling/recovery.rs must use non-destructive start-server + reconnect offline"
    );
    assert!(
        polling_mod.contains("register_device_identity")
            && polling_recovery.contains("replay_pending_recovery_for_device"),
        "Device discovery in polling must register hw_id and replay unified recovery journal"
    );
    let has_active_pos = polling_recovery
        .find("heal_scrcpy.has_active_instance_on(&heal_serial)")
        .expect("has_active_instance_on guard in polling/recovery.rs");
    let mirror_active_pos = polling_recovery
        .find("heal_scrcpy.is_device_mirror_active(&heal_serial)")
        .expect("is_device_mirror_active guard in polling/recovery.rs");
    let replay_pos = polling_recovery
        .find("replay_pending_recovery_for_device")
        .expect("replay_pending_recovery_for_device call in polling/recovery.rs");
    assert!(
        has_active_pos < replay_pos && mirror_active_pos < replay_pos,
        "Recovery replay must gate strictly on no active instance or mirror on the device"
    );
    assert!(
        polling_recovery.contains("summary.bypass_charging_restored")
            && polling_recovery.contains("\"dtsync_bypass_charging\", \"false\""),
        "Replaying bypass_charging must reset dtsync_bypass_charging app_setting to false"
    );
}

#[test]
fn m4_main_rs_eval_js_hardening_startup_buffer_and_single_instance_guard() {
    let main_src = include_str!("../src/main.rs");
    let bootstrap_src = include_str!("../src/app_bootstrap.rs");
    let event_loop_src = include_str!("../src/event_loop.rs");

    // 1. Single-instance: EnumWindows without IsWindowVisible, IsIconic guard, foregrounding helpers
    assert!(bootstrap_src.contains("EnumWindows"));
    assert!(bootstrap_src.contains("GW_OWNER"));
    assert!(bootstrap_src.contains("WS_EX_TOOLWINDOW"));
    assert!(bootstrap_src.contains("IsIconic(existing) != 0"));
    assert!(bootstrap_src.contains("AllowSetForegroundWindow(ASFW_ANY)"));
    assert!(bootstrap_src.contains("AttachThreadInput"));
    assert!(
        !bootstrap_src.contains("FindWindowW(") && !main_src.contains("FindWindowW("),
        "Single-instance must not rely on FindWindowW with hardcoded title"
    );

    // 2. Startup script buffer + failsafe timer + eval_js hardening
    assert!(bootstrap_src.contains("StartupScriptBuffer"));
    assert!(event_loop_src.contains("UserEvent::UiReady"));
    assert!(bootstrap_src.contains("eval_js_args"));
    assert!(bootstrap_src.contains("eval_js_pre_json"));
    assert!(main_src.contains("Duration::from_secs(2)"));
    assert!(
        !main_src.contains("webview.evaluate_script(&format!")
            && !bootstrap_src.contains("webview.evaluate_script(&format!")
            && !event_loop_src.contains("webview.evaluate_script(&format!"),
        "Raw format! scripts must never bypass eval_js_args / eval_js_pre_json"
    );
    for src in [main_src, bootstrap_src, event_loop_src] {
        assert!(
            !src.contains("to_string(&msg).unwrap_or_default()")
                && !src.contains("to_string(&fps).unwrap_or_default()")
                && !src.contains("to_string(&id).unwrap_or_default()")
                && !src.contains("to_string(&status).unwrap_or_default()"),
            "Silent unwrap_or_default() JSON serialization must not remain in main/bootstrap/event_loop"
        );
    }

    // 3. Last-window close Auto-DND restoration
    let acc_state_pos = event_loop_src
        .find("UserEvent::AccountState")
        .expect("UserEvent::AccountState handler");
    let dev_acc_pos = event_loop_src
        .find("UserEvent::DeviceAccountState")
        .expect("UserEvent::DeviceAccountState handler");
    let live_fps_pos = event_loop_src
        .find("UserEvent::LiveFps")
        .expect("UserEvent::LiveFps handler");
    assert!(
        event_loop_src[acc_state_pos..dev_acc_pos].contains("restore_tablet_dnd_if_saved"),
        "AccountState last-window close must restore Auto-DND"
    );
    assert!(
        event_loop_src[dev_acc_pos..live_fps_pos].contains("restore_tablet_dnd_if_saved"),
        "DeviceAccountState last-window close must restore Auto-DND"
    );
}

#[test]
fn m4_ipc_ui_ready_tools_resolution_and_capture_error_propagation() {
    let ipc_mod = include_str!("../src/ipc/mod.rs");
    let ipc_capture = include_str!("../src/ipc/capture.rs");
    let scrcpy_mod = include_str!("../src/scrcpy/mod.rs");
    let adb_discovery = include_str!("../src/adb/discovery.rs");
    let hook_ts = include_str!("../frontend/src/hooks/useDtsyncIpc.ts");

    assert!(ipc_mod.contains("UiReady,"));
    assert!(ipc_mod.contains("action_norm == \"ui_ready\""));
    assert!(scrcpy_mod.contains("crate::storage::resolve_exe_tools_dir()"));
    assert!(adb_discovery.contains("crate::storage::resolve_exe_tools_dir()"));
    assert!(
        !ipc_mod.contains("std::path::PathBuf::from(\"tools\")"),
        "ipc/mod.rs must never fall back to ambient cwd/tools"
    );
    assert!(hook_ts.contains("postIpcAction('ui_ready')"));

    assert!(
        ipc_capture.contains("stop_recording_result()"),
        "ipc/capture.rs must use stop_recording_result() to propagate finalize() errors"
    );
    assert!(
        !ipc_capture.contains("cap_stop.stop_recording()"),
        "ipc/capture.rs must not swallow stop_recording() errors"
    );

    // Also verify runtime tools resolver works cleanly in test process
    let tools_dir = dtsync::storage::resolve_exe_tools_dir()
        .expect("resolve_exe_tools_dir must succeed in test binary process");
    assert!(
        tools_dir.is_dir(),
        "Resolved tools_dir must exist: {:?}",
        tools_dir
    );
}

#[test]
fn m4_accounts_and_devices_ipc_wire_auto_dnd_stdin_qr_and_non_destructive_reset() {
    let accounts_mod = include_str!("../src/ipc/accounts/mod.rs");
    let accounts_launch = include_str!("../src/ipc/accounts/launch.rs");
    let accounts_teams = include_str!("../src/ipc/accounts/teams.rs");
    let devices_lifecycle = include_str!("../src/ipc/devices/lifecycle.rs");
    let devices_wifi_pairing = include_str!("../src/ipc/devices/wifi_pairing.rs");

    // 1. accounts immediate Auto-DND restore on stop_account, stop_all, stop_team
    let stop_acc = accounts_launch
        .find("\"stop_account\"")
        .expect("stop_account handler");
    let stop_all = accounts_launch
        .find("\"stop_all\"")
        .expect("stop_all handler");
    assert!(accounts_mod.contains("\"focus_account\""));
    let stop_team = accounts_teams
        .find("\"stop_team\"")
        .expect("stop_team handler");
    let restart_team = accounts_teams
        .find("\"restart_team\"")
        .expect("restart_team handler");

    assert!(accounts_launch[stop_acc..stop_all].contains("restore_tablet_dnd_if_saved"));
    assert!(accounts_launch[stop_all..].contains("restore_dnd_and_power_off_for_all"));
    assert!(accounts_mod.contains("restore_tablet_dnd_if_saved"));
    assert!(accounts_mod.contains("list_serials_with_pending_auto_dnd"));
    assert!(accounts_teams[stop_team..restart_team].contains("restore_tablet_dnd_if_saved"));
    assert!(accounts_teams[stop_team..restart_team].contains("restore_dnd_and_power_off_for_all"));

    // 2. devices Auto-DND restore before disable_wifi_mode in disconnect_all, disconnect_device, remove_device
    let disc_all = devices_lifecycle
        .find("\"disconnect_all\"")
        .expect("disconnect_all");
    let disc_dev = devices_lifecycle
        .find("\"disconnect_device\"")
        .expect("disconnect_device");
    let resume_dev = devices_lifecycle
        .find("\"resume_device\"")
        .expect("resume_device");
    let rem_dev = devices_lifecycle
        .find("\"remove_device\"")
        .expect("remove_device");
    let refresh_dev = devices_lifecycle
        .find("\"refresh_devices\"")
        .expect("refresh_devices");

    for (name, slice) in [
        ("disconnect_all", &devices_lifecycle[disc_all..disc_dev]),
        ("disconnect_device", &devices_lifecycle[disc_dev..resume_dev]),
        ("remove_device", &devices_lifecycle[rem_dev..refresh_dev]),
    ] {
        let dnd_pos = slice
            .find("restore_tablet_dnd_if_saved")
            .unwrap_or_else(|| panic!("{} must restore Auto-DND", name));
        let wifi_pos = slice
            .find("disable_wifi_mode")
            .unwrap_or_else(|| panic!("{} must call disable_wifi_mode", name));
        assert!(
            dnd_pos < wifi_pos,
            "{} must restore Auto-DND BEFORE disable_wifi_mode",
            name
        );
    }

    // 3. devices toggle_mirror stop branch & stop_mirror Auto-DND restore + default_serial fallback
    let launch_mirror = devices_lifecycle
        .find("\"launch_mirror\"")
        .expect("launch_mirror");
    let focus_mirror = devices_lifecycle
        .find("\"focus_mirror\"")
        .expect("focus_mirror");
    let stop_mirror = devices_lifecycle
        .find("\"stop_mirror\"")
        .expect("stop_mirror");
    let rename_device = devices_lifecycle
        .find("\"rename_device\"")
        .expect("rename_device");
    assert!(devices_lifecycle[launch_mirror..focus_mirror].contains("restore_tablet_dnd_if_saved"));
    assert!(devices_lifecycle[stop_mirror..rename_device].contains("restore_tablet_dnd_if_saved"));
    assert!(devices_lifecycle[stop_mirror..rename_device].contains("default_serial"));

    // 4. devices reset_adb non-destructive path
    let reset_adb = devices_lifecycle.find("\"reset_adb\"").expect("reset_adb");
    let reset_slice = &devices_lifecycle[reset_adb..];
    assert!(reset_slice.contains("reconnect_offline_async"));
    assert!(reset_slice.contains("ensure_adb_server_started_async"));
    assert!(reset_slice.contains("is_adb_server_listening"));

    // 5. devices start_qr_pairing uses secure 12-char payload + stdin pairing
    let qr_start = devices_wifi_pairing
        .find("\"start_qr_pairing\"")
        .expect("start_qr_pairing");
    let qr_cancel = devices_wifi_pairing
        .find("\"cancel_qr_pairing\"")
        .expect("cancel_qr_pairing");
    let qr_slice = &devices_wifi_pairing[qr_start..qr_cancel];
    assert!(qr_slice.contains("generate_secure_qr_pairing_payload"));
    assert!(qr_slice.contains("pair_wireless_device"));
    assert!(
        !qr_slice.contains(".arg(&pwd)"),
        "QR pairing password must never be passed on process argv"
    );

    let (svc, pwd, payload) = dtsync::adb::wifi::generate_secure_qr_pairing_payload();
    assert!(svc.starts_with("dtsync-"));
    assert_eq!(pwd.len(), 12);
    assert!(pwd.chars().all(|c| c.is_ascii_alphanumeric()));
    assert!(payload.starts_with("WIFI:T:ADB;S:"));
}

#[test]
fn m4_frontend_video_only_notices_and_zero_em_dash_invariant() {
    let sys_tab = include_str!("../frontend/src/components/settings/SystemTab.tsx");
    let translations = include_str!("../frontend/src/i18n/translations.ts");
    let fr_locale = include_str!("../frontend/src/i18n/locales/fr.ts");
    let en_locale = include_str!("../frontend/src/i18n/locales/en.ts");
    let es_locale = include_str!("../frontend/src/i18n/locales/es.ts");
    let built_html = include_str!("../src/ui/index.html");

    assert!(sys_tab.contains("pc_rec_video_only_notice"));
    assert!(translations.contains("I18N"));
    assert!(
        !translations.contains('\u{2014}'),
        "Translations must contain zero em dashes"
    );
    for (name, locale_src) in [
        ("locales/fr.ts", fr_locale),
        ("locales/en.ts", en_locale),
        ("locales/es.ts", es_locale),
    ] {
        assert!(
            locale_src.contains("pc_rec_video_only_notice"),
            "{} must contain pc_rec_video_only_notice",
            name
        );
        assert!(
            !locale_src.contains('\u{2014}'),
            "{} must contain zero em dashes",
            name
        );
    }

    assert!(
        built_html.contains("ui_ready"),
        "Built src/ui/index.html must include ui_ready IPC handshake"
    );
    assert!(
        built_html.contains("pc_rec_video_only_notice")
            || built_html.contains("piste vidéo H.264 seule"),
        "Built src/ui/index.html must include video-only recording notice"
    );

    for (name, src) in [
        ("src/polling/mod.rs", include_str!("../src/polling/mod.rs")),
        ("src/polling/recovery.rs", include_str!("../src/polling/recovery.rs")),
        ("src/polling/auto_connect.rs", include_str!("../src/polling/auto_connect.rs")),
        ("src/ipc/mod.rs", include_str!("../src/ipc/mod.rs")),
        ("src/ipc/accounts/mod.rs", include_str!("../src/ipc/accounts/mod.rs")),
        ("src/ipc/accounts/launch.rs", include_str!("../src/ipc/accounts/launch.rs")),
        ("src/ipc/accounts/profiles.rs", include_str!("../src/ipc/accounts/profiles.rs")),
        ("src/ipc/accounts/teams.rs", include_str!("../src/ipc/accounts/teams.rs")),
        ("src/adb/users.rs", include_str!("../src/adb/users.rs")),
        ("src/adb/packages.rs", include_str!("../src/adb/packages.rs")),
        ("src/adb/recovery.rs", include_str!("../src/adb/recovery.rs")),
        ("src/ipc/devices/mod.rs", include_str!("../src/ipc/devices/mod.rs")),
        ("src/ipc/devices/power_display.rs", include_str!("../src/ipc/devices/power_display.rs")),
        ("src/ipc/devices/lifecycle.rs", include_str!("../src/ipc/devices/lifecycle.rs")),
        ("src/ipc/devices/diagnostics.rs", include_str!("../src/ipc/devices/diagnostics.rs")),
        ("src/ipc/devices/wifi_pairing.rs", include_str!("../src/ipc/devices/wifi_pairing.rs")),
        ("src/ipc/devices/wifi_saved.rs", include_str!("../src/ipc/devices/wifi_saved.rs")),
        ("src/ipc/workspace/mod.rs", include_str!("../src/ipc/workspace/mod.rs")),
        ("src/ipc/workspace/config_io.rs", include_str!("../src/ipc/workspace/config_io.rs")),
        ("src/ipc/workspace/almanax_sync.rs", include_str!("../src/ipc/workspace/almanax_sync.rs")),
        ("src/ipc/capture.rs", include_str!("../src/ipc/capture.rs")),
        ("src/scrcpy/mod.rs", include_str!("../src/scrcpy/mod.rs")),
        ("src/scrcpy/ports.rs", include_str!("../src/scrcpy/ports.rs")),
        ("src/scrcpy/lifecycle.rs", include_str!("../src/scrcpy/lifecycle.rs")),
        ("src/scrcpy/process.rs", include_str!("../src/scrcpy/process.rs")),
        ("src/scrcpy/process_win32.rs", include_str!("../src/scrcpy/process_win32.rs")),
        ("src/main.rs", include_str!("../src/main.rs")),
        ("src/app_bootstrap.rs", include_str!("../src/app_bootstrap.rs")),
        ("src/event_loop.rs", include_str!("../src/event_loop.rs")),
    ] {
        assert!(
            !src.contains('\u{2014}'),
            "{} must contain zero em dashes",
            name
        );
    }

    // Touch PathBuf to keep compiler clean on any path checks
    let _p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
}

#[test]
fn m4_phase_b_ipc_actions_and_all_userevent_bridges_wired() {
    let ipc_mod = include_str!("../src/ipc/mod.rs");
    let accounts_mod = include_str!("../src/ipc/accounts/mod.rs");
    let accounts_launch = include_str!("../src/ipc/accounts/launch.rs");
    let devices_mod = include_str!("../src/ipc/devices/mod.rs");
    let ipc_capture = include_str!("../src/ipc/capture.rs");
    let workspace_mod = include_str!("../src/ipc/workspace/mod.rs");
    let updater_rs = include_str!("../src/ipc/workspace/updater.rs");
    let mirror_rs = include_str!("../src/scrcpy/mirror.rs");
    let event_loop_rs = include_str!("../src/event_loop.rs");

    let fe_settings_state = include_str!("../frontend/src/hooks/useSettingsState.ts");
    let fe_settings_panel = include_str!("../frontend/src/components/SettingsPanel.tsx");
    let fe_capture_modals = include_str!("../frontend/src/hooks/useCaptureAndModals.ts");
    let fe_teams_planner = include_str!("../frontend/src/hooks/useTeamsAndPlanner.ts");
    let fe_input_audio =
        include_str!("../frontend/src/components/settings/SystemInputAudioSection.tsx");
    let fe_info_modals = include_str!("../frontend/src/components/modals/InfoModals.tsx");
    let fe_bridge_handlers = include_str!("../frontend/src/hooks/windowBridgeHandlers.ts");
    let fe_use_bridge = include_str!("../frontend/src/hooks/useWindowBridge.ts");
    let fe_verify_contract = include_str!("../frontend/scripts/verify-contract.mjs");

    // 1. apply_and_relaunch cross-module contract
    assert!(accounts_mod.contains("\"apply_and_relaunch\""));
    assert!(accounts_launch.contains("\"apply_and_relaunch\""));
    let apply_pos = accounts_launch
        .find("\"apply_and_relaunch\"")
        .expect("apply_and_relaunch handler");
    let stop_acc_pos = accounts_launch
        .find("\"stop_account\"")
        .expect("stop_account handler");
    let apply_slice = &accounts_launch[apply_pos..stop_acc_pos];
    assert!(
        apply_slice.contains("restart_active_accounts"),
        "apply_and_relaunch must restart active account scrcpy processes via restart_active_accounts"
    );
    assert!(
        apply_slice.contains("restart_active_mirrors"),
        "apply_and_relaunch must restart active mirrors via restart_active_mirrors"
    );
    assert!(
        !apply_slice.contains("restart_game"),
        "apply_and_relaunch must NOT fall back to am-start-only restart_game"
    );
    assert!(mirror_rs.contains("pub async fn restart_active_mirrors"));
    assert!(fe_settings_state.contains("postIpcAction('apply_and_relaunch'"));
    assert!(fe_settings_panel.contains("btn-apply-relaunch-banner"));
    assert!(fe_verify_contract.contains("apply_and_relaunch"));

    // 2. set_pc_rec_audio cross-module contract (must exist in BOTH handler AND router!)
    assert!(fe_settings_state.contains("postIpcAction('set_pc_rec_audio'"));
    assert!(fe_input_audio.contains("btn-toggle-pc-rec-audio"));
    assert!(ipc_capture.contains("\"set_pc_rec_audio\""));
    let is_routed_set_pc_rec_audio = ipc_mod.contains("\"set_pc_rec_audio\"")
        || accounts_mod.contains("\"set_pc_rec_audio\"")
        || devices_mod.contains("\"set_pc_rec_audio\"")
        || workspace_mod.contains("\"set_pc_rec_audio\"");
    assert!(
        is_routed_set_pc_rec_audio,
        "set_pc_rec_audio is implemented in src/ipc/capture.rs and called by frontend, so it MUST be routed in src/ipc/devices/mod.rs (or workspace/accounts/mod)!"
    );

    // 3. Updater IPC actions
    for act in ["check_for_update", "download_app_update", "install_app_update"] {
        let quoted = format!("\"{}\"", act);
        let fe_call = format!("postIpcAction('{}'", act);
        assert!(workspace_mod.contains(&quoted), "workspace/mod.rs must route {}", act);
        assert!(updater_rs.contains(&quoted), "updater.rs must handle {}", act);
        assert!(
            fe_capture_modals.contains(&fe_call),
            "useCaptureAndModals.ts must invoke {}",
            act
        );
    }
    assert!(fe_info_modals.contains("btn-download-update"));
    assert!(fe_info_modals.contains("btn-install-update"));

    // 4. set_account_class contract (clears only scoped serial:uid so other devices keep legacy fallback)
    assert!(accounts_mod.contains("\"set_account_class\""));
    assert!(accounts_mod.contains("class_map.remove(&key)"));
    assert!(fe_teams_planner.contains("postIpcAction('set_account_class'"));
    assert!(fe_teams_planner.contains("delete next[scopedKey]"));
    assert!(!fe_teams_planner.contains("delete next[String(uid)]"));

    // 5. All UserEvent window.* bridge callbacks in event_loop.rs exist in frontend bridge hooks
    let combined_fe_bridge = format!("{}\n{}", fe_bridge_handlers, fe_use_bridge);
    for (idx, _) in event_loop_rs.match_indices("\"window.") {
        let rest = &event_loop_rs[idx + "\"window.".len()..];
        let fn_name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        assert!(!fn_name.is_empty());
        let expected_assign = format!("win.{}", fn_name);
        assert!(
            combined_fe_bridge.contains(&expected_assign),
            "event_loop.rs calls window.{}, which MUST be registered via {} in frontend bridge",
            fn_name,
            expected_assign
        );
    }

    // Also verify all Phase B UserEvent variants exist in ipc/mod.rs & event_loop.rs
    for ev in [
        "UserEvent::CaptureStatus",
        "UserEvent::UpdateAvailable",
        "UserEvent::UpdateCheckResult",
        "UserEvent::UpdateProgress",
        "UserEvent::UiReady",
    ] {
        let variant = ev.strip_prefix("UserEvent::").unwrap();
        assert!(ipc_mod.contains(variant), "src/ipc/mod.rs missing {}", ev);
        assert!(event_loop_rs.contains(ev), "src/event_loop.rs missing {}", ev);
    }
}

#[test]
fn m4_adb_uses_windows_native_winusb_and_manual_refresh_usb_recovery_is_guarded() {
    let adb_mod = include_str!("../src/adb/mod.rs");
    let lifecycle_src = include_str!("../src/ipc/devices/lifecycle.rs");

    assert_eq!(
        adb_mod.matches("cmd.env(\"ADB_LIBUSB\", \"0\")").count(),
        2,
        "Both configure_adb_tokio_cmd and configure_adb_sync_cmd must set ADB_LIBUSB=0 on Windows"
    );

    let guard_pos = lifecycle_src
        .find("!scrcpy_ref.has_any_active_instance()")
        .expect("manual refresh USB restart must check no active scrcpy instance");
    let mirror_pos = lifecycle_src
        .find("!scrcpy_ref.is_mirror_active()")
        .expect("manual refresh USB restart must check no active mirror");
    let restart_pos = lifecycle_src
        .find("adb_ref.restart_adb_server_async().await")
        .expect("manual refresh_devices must support guarded restart_adb_server_async fallback");
    assert!(
        guard_pos < restart_pos && mirror_pos < restart_pos,
        "restart_adb_server_async in manual refresh must be gated on zero active instances or mirror"
    );
}
