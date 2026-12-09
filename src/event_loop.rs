use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopProxy};

use dtsync::adb::AdbClient;
use dtsync::capture::CaptureManager;
use dtsync::ipc::UserEvent;
use dtsync::scrcpy::ScrcpyManager;
use dtsync::window;

use crate::app_bootstrap::{
    append_startup_log_line, eval_js_args, eval_js_pre_json, eval_js_serializable,
    StartupScriptBuffer,
};

pub struct EventLoopState {
    pub window: tao::window::Window,
    pub webview: wry::WebView,
    pub script_buf: StartupScriptBuffer,
    pub normal_window_bounds: Option<(
        Option<tao::dpi::PhysicalPosition<i32>>,
        tao::dpi::PhysicalSize<u32>,
    )>,
    pub last_main_placement_poll: Option<std::time::Instant>,
    pub pending_main_placement: Option<window::placement::WindowPlacement>,
    pub capture_loop: CaptureManager,
    pub serial_loop: Arc<Mutex<String>>,
    pub adb_loop: AdbClient,
    pub scrcpy_loop: ScrcpyManager,
    pub rt_handle: tokio::runtime::Handle,
    pub proxy: EventLoopProxy<UserEvent>,
    pub loop_log_path: PathBuf,
}

fn persist_main_window_if_normal(state: &mut EventLoopState) {
    if state.normal_window_bounds.is_none() {
        use tao::platform::windows::WindowExtWindows;
        if let Some(rect) = window::placement::query_main_window_rect(state.window.hwnd())
            .or(state.pending_main_placement)
        {
            state.pending_main_placement = Some(rect);
            let _ = window::placement::save_main_window_placement(rect);
        }
    }
}

fn hide_main_window_immediately(window: &tao::window::Window) {
    #[cfg(windows)]
    unsafe {
        use tao::platform::windows::WindowExtWindows;
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        ShowWindow(window.hwnd() as _, SW_HIDE);
    }
    #[cfg(not(windows))]
    window.set_visible(false);
}

#[cfg(windows)]
fn restore_main_window_preserving_maximized(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    let h = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        ShowWindow(h, SW_SHOW);
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

#[cfg(not(windows))]
fn restore_main_window_preserving_maximized(window: &tao::window::Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

pub fn shutdown_and_exit(state: &mut EventLoopState, control_flow: &mut ControlFlow) {
    persist_main_window_if_normal(state);
    hide_main_window_immediately(&state.window);
    window::placement::stop_periodic_placement_recorder();
    window::stop_global_input_hook();
    window::overlay::shutdown_overlays();
    window::preview_dock::shutdown_preview_dock();
    window::audio::shutdown_audio_ping_monitor();
    window::shutdown_tray_icon();
    window::audio::restore_all_game_audio_volumes();
    append_startup_log_line(
        &state.loop_log_path,
        "[LOG] CloseRequested received! Exiting loop.",
    );
    let cap_exit = state.capture_loop.clone();
    cap_exit.set_instant_replay_enabled(false);
    let s = state
        .serial_loop
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let adb_exit = state.adb_loop.clone();
    let scrcpy_exit = state.scrcpy_loop.clone();
    state.rt_handle.block_on(async move {
        if cap_exit.is_recording() {
            let cap_stop = cap_exit.clone();
            let _ = tokio::time::timeout(std::time::Duration::from_millis(2500), async move {
                let _ = tokio::task::spawn_blocking(move || cap_stop.stop_recording()).await;
            })
            .await;
        }

        let _ = tokio::time::timeout(std::time::Duration::from_millis(3000), async move {
            let stopped_serials = scrcpy_exit.stop_all_on_exit_async().await;
            let restore_bypass = window::load_app_settings()
                .get("dtsync_bypass_charging")
                .is_some_and(|v| v == "true");
            if restore_bypass {
                let _ = window::save_app_setting("dtsync_bypass_charging", "false");
            }
            let has_pending_recovery =
                dtsync::adb::recovery::has_any_pending_actionable_recovery();
            let needs_adb_cleanup =
                !stopped_serials.is_empty() || restore_bypass || has_pending_recovery;

            let mut serials: Vec<String> = Vec::new();
            if needs_adb_cleanup {
                let (_, statuses) = adb_exit
                    .list_devices_and_statuses_tcp_or_fallback_async()
                    .await
                    .unwrap_or_default();
                for (ser, st) in statuses {
                    if (st == "device" || stopped_serials.contains(&ser))
                        && !serials.iter().any(|x| x == &ser)
                    {
                        serials.push(ser);
                    }
                }
                if !s.is_empty() && !serials.iter().any(|x| x == &s) {
                    serials.push(s);
                }
                for ser in &stopped_serials {
                    if !ser.is_empty() && !serials.iter().any(|x| x == ser) {
                        serials.push(ser.clone());
                    }
                }
            }

            let mut join_set = tokio::task::JoinSet::new();
            for ser in serials {
                let adb_c = adb_exit.clone();
                let scrcpy_c = scrcpy_exit.clone();
                let should_check_oauth = stopped_serials.contains(&ser)
                    || !dtsync::adb::recovery::get_oauth_packages(&ser).is_empty();
                join_set.spawn(async move {
                    if should_check_oauth {
                        let _ = tokio::join!(
                            adb_c.ensure_all_dofus_packages_enabled(&ser),
                            adb_c.restore_tablet_dnd_if_saved(&ser),
                            adb_c.restore_bypass_charging_if_saved(&ser),
                            scrcpy_c.power_off_tablet_async(&ser),
                        );
                    } else {
                        let _ = tokio::join!(
                            adb_c.restore_tablet_dnd_if_saved(&ser),
                            adb_c.restore_bypass_charging_if_saved(&ser),
                            scrcpy_c.power_off_tablet_async(&ser),
                        );
                    }
                });
            }
            while join_set.join_next().await.is_some() {}
        })
        .await;
    });
    *control_flow = ControlFlow::Exit;
}

pub fn handle_event(
    state: &mut EventLoopState,
    event: Event<'_, UserEvent>,
    control_flow: &mut ControlFlow,
) {
    *control_flow = ControlFlow::Wait;

    match event {
        Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } => {
            if window::is_minimize_to_tray_enabled() {
                persist_main_window_if_normal(state);
                hide_main_window_immediately(&state.window);
                eval_js_args(
                    &mut state.script_buf,
                    &state.webview,
                    "window.appendLog",
                    &[serde_json::Value::String(
                        "[INFO] DTSync réduit dans la zone de notification (Systray).".to_string(),
                    )],
                );
                return;
            }
            shutdown_and_exit(state, control_flow);
        }
        Event::WindowEvent {
            event: WindowEvent::Moved(_) | WindowEvent::Resized(_),
            ..
        } => {
            if state.normal_window_bounds.is_none()
                && state
                    .last_main_placement_poll
                    .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(250))
            {
                state.last_main_placement_poll = Some(std::time::Instant::now());
                use tao::platform::windows::WindowExtWindows;
                if let Some(rect) = window::placement::query_main_window_rect(state.window.hwnd()) {
                    state.pending_main_placement = Some(rect);
                }
            }
        }
        Event::LoopDestroyed => {
            window::stop_global_input_hook();
            window::overlay::shutdown_overlays();
            window::preview_dock::shutdown_preview_dock();
            window::audio::shutdown_audio_ping_monitor();
            window::shutdown_tray_icon();
            state.capture_loop.set_instant_replay_enabled(false);
            append_startup_log_line(&state.loop_log_path, "[LOG] LoopDestroyed event received!");
        }
        Event::UserEvent(user_event) => handle_user_event(state, user_event, control_flow),
        _ => {}
    }
}

fn handle_user_event(
    state: &mut EventLoopState,
    user_event: UserEvent,
    control_flow: &mut ControlFlow,
) {
    let buf = &mut state.script_buf;
    let wv = &state.webview;
    match user_event {
        UserEvent::UiReady => {
            buf.mark_ready_and_flush(wv);
        }
        UserEvent::Log(msg) => {
            eval_js_args(
                buf,
                wv,
                "window.appendLog",
                &[serde_json::Value::String(msg)],
            );
        }
        UserEvent::Vitals(vitals) => {
            eval_js_serializable(buf, wv, "window.updateVitals", &vitals, "vitals");
        }
        UserEvent::AccountState(user_id, is_running) => {
            eval_js_args(
                buf,
                wv,
                "window.updateAccountState",
                &[serde_json::json!(user_id), serde_json::json!(is_running)],
            );
            if !is_running
                && !state.scrcpy_loop.has_any_active_instance()
                && !state.scrcpy_loop.is_mirror_active()
            {
                let s = state
                    .serial_loop
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone();
                let _ = state.scrcpy_loop.power_off_tablet(&s);
                if !s.is_empty() {
                    let adb_c = state.adb_loop.clone();
                    state.rt_handle.spawn(async move {
                        let _ = adb_c.restore_tablet_dnd_if_saved(&s).await;
                    });
                }
                eval_js_args(
                    buf,
                    wv,
                    "window.updateTabletScreenState",
                    &[serde_json::Value::Bool(true)],
                );
            }
        }
        UserEvent::DeviceAccountState(serial, user_id, is_running) => {
            eval_js_args(
                buf,
                wv,
                "window.updateAccountState",
                &[
                    serde_json::json!(user_id),
                    serde_json::json!(is_running),
                    serde_json::json!(serial),
                ],
            );
            if !is_running
                && !state.scrcpy_loop.has_active_instance_on(&serial)
                && !state.scrcpy_loop.is_device_mirror_active(&serial)
            {
                let _ = state.scrcpy_loop.power_off_tablet(&serial);
                if !serial.is_empty() {
                    let adb_c = state.adb_loop.clone();
                    let ser_c = serial.clone();
                    state.rt_handle.spawn(async move {
                        let _ = adb_c.restore_tablet_dnd_if_saved(&ser_c).await;
                    });
                }
                if !state.scrcpy_loop.has_any_active_instance()
                    && !state.scrcpy_loop.is_mirror_active()
                {
                    eval_js_args(
                        buf,
                        wv,
                        "window.updateTabletScreenState",
                        &[serde_json::Value::Bool(true)],
                    );
                }
            }
        }
        UserEvent::LiveFps(fps) => {
            eval_js_args(
                buf,
                wv,
                "window.updateLiveFps",
                &[serde_json::Value::String(fps)],
            );
        }
        UserEvent::TabletScreenState(is_off) => {
            eval_js_args(
                buf,
                wv,
                "window.updateTabletScreenState",
                &[serde_json::Value::Bool(is_off)],
            );
        }
        UserEvent::MuteState(is_muted) => {
            eval_js_args(
                buf,
                wv,
                "window.updateMuteState",
                &[serde_json::Value::Bool(is_muted)],
            );
        }
        UserEvent::DeviceInfo(info) => {
            eval_js_serializable(buf, wv, "window.updateDeviceInfo", &info, "DeviceInfo");
        }
        UserEvent::MouseInfo(mouse) => {
            eval_js_serializable(buf, wv, "window.updateMouseInfo", &mouse, "MouseInfo");
        }
        UserEvent::MirrorState(is_active) => {
            eval_js_args(
                buf,
                wv,
                "window.updateMirrorState",
                &[serde_json::Value::Bool(is_active)],
            );
        }
        UserEvent::LayoutPersistenceState(is_enabled) => {
            eval_js_args(
                buf,
                wv,
                "window.updateLayoutPersistence",
                &[serde_json::Value::Bool(is_enabled)],
            );
        }
        UserEvent::AutoMaximizeState(is_enabled) => {
            eval_js_args(
                buf,
                wv,
                "window.updateAutoMaximize",
                &[serde_json::Value::Bool(is_enabled)],
            );
        }
        UserEvent::AlmanaxData(json) => {
            eval_js_pre_json(buf, wv, "window.updateAlmanaxData", &json, &[]);
        }
        UserEvent::AccountsDetected(accounts) => {
            eval_js_serializable(
                buf,
                wv,
                "window.updateAccountsDetected",
                &accounts,
                "comptes détectés",
            );
        }
        UserEvent::AutoRotationState(is_auto) => {
            eval_js_args(
                buf,
                wv,
                "window.updateAutoRotationState",
                &[serde_json::Value::Bool(is_auto)],
            );
        }
        UserEvent::AccountAliases(aliases) => {
            eval_js_serializable(buf, wv, "window.updateAccountAliases", &aliases, "alias");
        }
        UserEvent::AccountOrder(order) => {
            eval_js_serializable(buf, wv, "window.updateAccountOrder", &order, "ordre");
        }
        UserEvent::MultiDevicesList(json) => {
            eval_js_pre_json(buf, wv, "window.updateMultiDevices", &json, &[]);
        }
        UserEvent::CustomPresets(json) => {
            eval_js_pre_json(buf, wv, "window.updateCustomPresets", &json, &[]);
        }
        UserEvent::LanScanResults(json) => {
            eval_js_pre_json(
                buf,
                wv,
                "window.updateLanScanResults",
                &json,
                &[serde_json::Value::Bool(false)],
            );
        }
        UserEvent::SavedDevicesList(json) => {
            eval_js_pre_json(buf, wv, "window.updateSavedDevices", &json, &[]);
        }
        UserEvent::TeamsList(json) => {
            eval_js_pre_json(buf, wv, "window.updateTeamsList", &json, &[]);
        }
        UserEvent::ActiveTeamId(id) => {
            eval_js_args(
                buf,
                wv,
                "window.updateActiveTeamId",
                &[serde_json::Value::String(id)],
            );
        }
        UserEvent::AppSettings(json) => {
            eval_js_pre_json(buf, wv, "window.initAppSettings", &json, &[]);
        }
        UserEvent::QrPairingSvg {
            service,
            password,
            svg,
        } => {
            eval_js_args(
                buf,
                wv,
                "window.updateQrPairing",
                &[serde_json::json!({
                    "service": service,
                    "password": password,
                    "svg": svg,
                })],
            );
        }
        UserEvent::QrPairingStatus(status) => {
            eval_js_args(
                buf,
                wv,
                "window.updateQrPairingStatus",
                &[serde_json::Value::String(status)],
            );
        }
        UserEvent::CloneProgress {
            slot,
            serial,
            percent,
            label,
            completed,
            failed,
        } => {
            eval_js_args(
                buf,
                wv,
                "window.updateCloneProgress",
                &[serde_json::json!({
                    "slot": slot,
                    "serial": serial,
                    "percent": percent,
                    "label": label,
                    "completed": completed,
                    "failed": failed,
                })],
            );
        }
        UserEvent::CaptureStatus(json) => {
            eval_js_pre_json(buf, wv, "window.updateCaptureStatus", &json, &[]);
        }
        UserEvent::DiagnosticResult(json) => {
            eval_js_pre_json(buf, wv, "window.updateDiagnosticResult", &json, &[]);
        }
        UserEvent::UsbDebugStatus(json) => {
            eval_js_pre_json(buf, wv, "window.updateUsbDebugStatus", &json, &[]);
        }
        UserEvent::UpdateAvailable(json) => {
            eval_js_pre_json(buf, wv, "window.updateAppUpdateAvailable", &json, &[]);
        }
        UserEvent::UpdateCheckResult(json) => {
            eval_js_pre_json(buf, wv, "window.updateAppUpdateCheckResult", &json, &[]);
        }
        UserEvent::UpdateProgress(json) => {
            eval_js_pre_json(buf, wv, "window.updateAppUpdateProgress", &json, &[]);
        }
        UserEvent::ActiveWindows(json) => {
            eval_js_pre_json(buf, wv, "window.updateActiveWindows", &json, &[]);
        }
        UserEvent::QuickScreenshotClipboard => {
            let ser = state
                .serial_loop
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let adb_c = state.adb_loop.clone();
            let cap_c = state.capture_loop.clone();
            let proxy_c = state.proxy.clone();
            state.rt_handle.spawn(async move {
                let target = if !ser.is_empty() {
                    ser
                } else {
                    adb_c
                        .list_devices_async()
                        .await
                        .ok()
                        .and_then(|d| d.into_iter().next().map(|x| x.serial))
                        .unwrap_or_default()
                };
                match cap_c.take_screenshot_to_clipboard(&adb_c, &target, None).await {
                    Ok(_) => {
                        let _ = proxy_c.send_event(UserEvent::Log(
                            "[SUCCESS] Capture PNG copiée dans le presse-papier (Ctrl+Shift+S) !"
                                .into(),
                        ));
                    }
                    Err(e) => {
                        let _ = proxy_c.send_event(UserEvent::Log(format!(
                            "[ERROR] Capture presse-papier impossible : {}",
                            e
                        )));
                    }
                }
            });
        }
        UserEvent::QuickToggleMute => {
            eval_js_args(buf, wv, "window.toggleMute", &[]);
        }
        UserEvent::QuickToggleMiniHud => {
            eval_js_args(buf, wv, "window.toggleMiniHudFromTray", &[]);
        }
        UserEvent::InstanceCrashed {
            serial,
            user_id,
            slot,
            name,
        } => {
            eval_js_args(
                buf,
                wv,
                "window.updateInstanceCrashed",
                &[serde_json::json!({
                    "serial": serial,
                    "user_id": user_id,
                    "slot": slot,
                    "name": name,
                })],
            );
        }
        UserEvent::CaptureSaved { path, count } => {
            eval_js_args(
                buf,
                wv,
                "window.updateCaptureSaved",
                &[serde_json::json!({
                    "path": path,
                    "count": count,
                })],
            );
        }
        UserEvent::TrayCommand(cmd) => match cmd {
            window::TrayCommand::RestoreMain => {
                restore_main_window_preserving_maximized(&state.window);
            }
            window::TrayCommand::ToggleMiniHud => {
                restore_main_window_preserving_maximized(&state.window);
                eval_js_args(buf, wv, "window.toggleMiniHudFromTray", &[]);
            }
            window::TrayCommand::Quit => {
                shutdown_and_exit(state, control_flow);
            }
        },
        UserEvent::MiniHudResize(enabled) => {
            if enabled {
                if state.normal_window_bounds.is_none() {
                    persist_main_window_if_normal(state);
                    state.normal_window_bounds = Some((
                        state.window.outer_position().ok(),
                        state.window.inner_size(),
                    ));
                }
                state
                    .window
                    .set_min_inner_size(Some(tao::dpi::LogicalSize::new(560.0, 116.0)));
                state
                    .window
                    .set_inner_size(tao::dpi::LogicalSize::new(820.0, 148.0));
                state.window.set_always_on_top(true);
            } else {
                state.window.set_always_on_top(false);
                state
                    .window
                    .set_min_inner_size(Some(tao::dpi::LogicalSize::new(1040.0, 580.0)));
                if let Some((pos_opt, size)) = state.normal_window_bounds.take() {
                    state.window.set_inner_size(size);
                    if let Some(pos) = pos_opt {
                        state.window.set_outer_position(pos);
                    }
                } else {
                    state
                        .window
                        .set_inner_size(tao::dpi::LogicalSize::new(1380.0, 800.0));
                }
            }
        }
    }
}
