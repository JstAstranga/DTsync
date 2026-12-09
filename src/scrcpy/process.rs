use anyhow::{Context, Result};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

use super::{builder, lock_unpoison, ScrcpyManager};
pub use super::process_win32::*;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Shared scrcpy `Command` builder so process, mirror, screen-off, and capture launchers
/// stay 100% consistent (no console window, `SCRCPY_SERVER_PATH`, `SCRCPY_ICON_PATH`, `ADB`).
pub fn build_scrcpy_base_command(
    scrcpy_path: &std::path::Path,
    adb_path: &std::path::Path,
    new_process_group: bool,
) -> Command {
    let mut cmd = Command::new(scrcpy_path);
    #[cfg(windows)]
    {
        let flags = if new_process_group {
            CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP
        } else {
            CREATE_NO_WINDOW
        };
        cmd.creation_flags(flags);
    }
    #[cfg(not(windows))]
    let _ = new_process_group;
    if let Some(parent) = scrcpy_path.parent() {
        cmd.current_dir(parent);
        let srv = parent.join("scrcpy-server");
        if srv.exists() {
            cmd.env("SCRCPY_SERVER_PATH", &srv);
        }
        let icon = parent.join("scrcpy.png");
        if icon.exists() {
            cmd.env("SCRCPY_ICON_PATH", &icon);
        }
    }
    cmd.env("ADB", adb_path)
        .env("ADB_MDNS_AUTO_CONNECT", "0")
        .env("ADB_MDNS_OPENSCREEN", "0");
    cmd
}

struct InFlightLaunchGuard {
    set: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<(String, u32)>>>,
    key: (String, u32),
}

impl Drop for InFlightLaunchGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.set.lock() {
            guard.remove(&self.key);
        }
    }
}

struct StreamReaderCfg {
    mgr: ScrcpyManager,
    user_id: u32,
    serial: String,
    codec_display: &'static str,
    tx: Option<mpsc::Sender<String>>,
    is_err: bool,
    encoder_unsupported: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

fn spawn_scrcpy_stream_reader<R: AsyncRead + Unpin + Send + 'static>(
    stream: R,
    cfg: StreamReaderCfg,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut reader = BufReader::new(stream).lines();
        let mut last_fps_sent: Option<(String, std::time::Instant)> = None;
        while let Ok(Some(line)) = reader.next_line().await {
            if let Some(ref enc_flag) = cfg.encoder_unsupported
                && cfg
                    .mgr
                    .check_and_mark_unsupported_encoder(&line, &cfg.serial, &cfg.tx)
                    .await
                    .is_some()
            {
                enc_flag.store(true, std::sync::atomic::Ordering::Release);
            }
            if (line.contains(" fps") || line.contains("fps="))
                && let Some(fps_val) = builder::extract_fps_value(&line)
            {
                let should_send = last_fps_sent.as_ref().is_none_or(|(prev, ts)| {
                    prev != &fps_val && ts.elapsed() >= std::time::Duration::from_millis(500)
                });
                if should_send {
                    last_fps_sent = Some((fps_val, std::time::Instant::now()));
                    cfg.mgr
                        .handle_scrcpy_output_line(
                            &line,
                            cfg.user_id,
                            &cfg.serial,
                            cfg.codec_display,
                            &cfg.tx,
                            cfg.is_err,
                        )
                        .await;
                }
                continue;
            }
            cfg.mgr
                .handle_scrcpy_output_line(
                    &line,
                    cfg.user_id,
                    &cfg.serial,
                    cfg.codec_display,
                    &cfg.tx,
                    cfg.is_err,
                )
                .await;
        }
    })
}

impl ScrcpyManager {

    pub async fn launch_instance(
        &self,
        serial: &str,
        user_id: u32,
        account_name: &str,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> Result<()> {
        let slot = self.get_account_slot_for_device(serial, user_id);
        self.launch_instance_with_slot(serial, user_id, account_name, slot, log_tx)
            .await
    }

    pub fn launch_instance_with_slot<'a>(
        &'a self,
        serial: &'a str,
        user_id: u32,
        account_name: &'a str,
        slot: u8,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let instance_key = (serial.to_string(), user_id);
            lock_unpoison(&self.user_stopped_instances).remove(&instance_key);
            let already_running = {
                let mut dev_procs = lock_unpoison(&self.active_device_processes);
                let mut ports = lock_unpoison(&self.allocated_device_ports);
                let in_flight = lock_unpoison(&self.in_flight_launches);
                dev_procs.retain(|_, &mut pid| pid != 0 && self.is_tracked_pid_alive(pid));
                ports.retain(|k, _| dev_procs.contains_key(k) || in_flight.contains(k));
                if let Some(&existing_pid) = dev_procs.get(&instance_key) {
                    if self.is_tracked_pid_alive(existing_pid) {
                        true
                    } else {
                        dev_procs.remove(&instance_key);
                        ports.remove(&instance_key);
                        lock_unpoison(&self.active_device_displays).remove(&instance_key);
                        false
                    }
                } else {
                    false
                }
            };

            if already_running {
                if let Some(ref tx) = log_tx {
                    let _ = tx
                        .send(format!(
                            "[INFO] Compte {} ({}) est déjà actif. Activation du focus (F{})...",
                            slot, account_name, slot
                        ))
                        .await;
                    let _ = tx.send(format!("[ACCOUNT_STATE] {} true", user_id)).await;
                }
                crate::window::focus_account(slot as u32);
                return Ok(());
            }

            let _launch_guard = {
                if !lock_unpoison(&self.in_flight_launches).insert(instance_key.clone()) {
                    if let Some(ref tx) = log_tx {
                        let _ = tx
                            .send(format!(
                                "[INFO] Lancement déjà en cours pour Compte {} ({})...",
                                slot, account_name
                            ))
                            .await;
                    }
                    return Ok(());
                }
                InFlightLaunchGuard {
                    set: self.in_flight_launches.clone(),
                    key: instance_key.clone(),
                }
            };

            *lock_unpoison(&self.default_serial) = Some(serial.to_string());
            crate::storage::verify_scrcpy_companions_once()?;

            let preset = *lock_unpoison(&self.preset);
            let requested_codec = self.get_video_codec();
            let (effective_codec, fallback_from) =
                self.resolve_codec_for_device(serial, &requested_codec);
            let video_codec = effective_codec.to_string();
            let codec_display = builder::format_codec_label(&video_codec);
            if let Some(bad_codec) = fallback_from
                && let Some(ref tx) = log_tx
            {
                let dev_label = if serial.is_empty() { "Tablette" } else { serial };
                let bad_label = if bad_codec == "h265" { "H.265 (HEVC)" } else { "AV1" };
                let _ = tx
                    .send(format!(
                        "[CODEC-AUTO] Cette tablette ({}) ne supporte pas le codec {} : utilisation automatique de H.264.",
                        dev_label, bad_label
                    ))
                    .await;
            }
            let display_preset = *lock_unpoison(&self.display_preset);
            let camera_zoom = *lock_unpoison(&self.camera_zoom);
            let physical_keyboard = self.is_physical_keyboard_enabled();
            let comfort = self.get_comfort_options();

            // Terminate only this device's background screen-off keeper process to prevent resource contention,
            // remembering if the user had explicitly blanked the physical display beforehand (Choix 1).
            {
                let ser_key = if serial.is_empty() {
                    lock_unpoison(&self.default_serial).clone().unwrap_or_default()
                } else {
                    serial.to_string()
                };
                if !self.is_device_mirror_active(&ser_key)
                    && self.is_device_screen_off(&ser_key)
                    && !ser_key.is_empty()
                {
                    lock_unpoison(&self.rearm_screen_off_serials).insert(ser_key);
                }
                let mut off_guard = lock_unpoison(&self.screen_off_serials);
                let mut pids_to_stop = Vec::new();
                if let Some(pid) = off_guard.remove(serial) {
                    pids_to_stop.push(pid);
                } else if off_guard.is_empty()
                    && let Some(pid) = lock_unpoison(&self.screen_off_pid).take()
                {
                    pids_to_stop.push(pid);
                }
                drop(off_guard);
                lock_unpoison(&self.allocated_screen_off_ports).remove(serial);
                let tracked = self.take_process_handles_for_pids(&pids_to_stop);
                spawn_stop_tracked_headless_pids_gracefully(tracked, 200);
                lock_unpoison(&self.adb_screen_off_serials).remove(serial);
            }

            // Ensure device is awake and responsive only for the first instance on this device
            // (avoids 3 redundant ADB spawns on sibling accounts 2..4).
            let has_sibling_on_device = {
                let mut procs = lock_unpoison(&self.active_device_processes);
                procs.retain(|_, &mut pid| pid != 0 && self.is_tracked_pid_alive(pid));
                let active_sibling = procs.iter().any(|((s, _), _)| s == serial);
                let in_flight_sibling = lock_unpoison(&self.in_flight_launches)
                    .iter()
                    .any(|(s, uid)| s == serial && *uid != user_id);
                active_sibling || in_flight_sibling
            };
            if !has_sibling_on_device {
                crate::scrcpy::screen::cancel_pending_power_off(serial);
                if !self.adb.is_screen_awake(serial).await {
                    let _ = self.adb.turn_screen_on_hardware(serial).await;
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
                crate::scrcpy::screen::capture_prior_stayon_if_unset(&self.adb, serial).await;
                let _ = self
                    .adb
                    .shell_async(
                        serial,
                        &["svc", "power", "stayon", "true", ";", "wm", "dismiss-keyguard"],
                    )
                    .await;
            }

            // Ensure non-zero Android user profile is awake and initialized prior to scrcpy attach
            self.sync_clone_package_for_slot(serial, user_id).await;
            let (target_uid, target_pkg) = self.resolve_account_target(serial, user_id);
            self.record_session_target(serial, target_uid, &target_pkg);
            if target_uid != 0 {
                let _ = self
                    .adb
                    .shell_async(serial, &["am", "start-user", &target_uid.to_string()])
                    .await;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }

            // Multi-VD Audio Conflict Guard: Android REMOTE_SUBMIX/AudioRecord only permits
            // a single audio capture stream per physical device; sibling virtual displays on the
            // same device must use `--no-audio` to avoid IllegalStateException / audio dropouts.
            let mut effective_comfort = comfort.clone();
            if has_sibling_on_device || self.is_device_mirror_active(serial) {
                effective_comfort.audio_focus_mode = "off".to_string();
            }

            self.set_account_slot_for_device(serial, user_id, slot);
            let port = self.allocate_port_for_device(serial, user_id);
            let args = builder::build_instance_args_with_options(
                serial,
                user_id,
                account_name,
                preset,
                &video_codec,
                display_preset,
                camera_zoom,
                physical_keyboard,
                Some(slot),
                Some(port),
                &effective_comfort,
            );

            let mut cmd = build_scrcpy_base_command(
                &self.scrcpy_path,
                &self.adb.absolute_adb_path(),
                false,
            );
            for a in args {
                cmd.arg(a);
            }
            cmd.env("SDL_MOUSE_AUTO_CAPTURE", "0")
                .env("SDL_MOUSE_FOCUS_CLICKTHROUGH", "1")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);

            let mut child: Child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    lock_unpoison(&self.allocated_device_ports)
                        .remove(&(serial.to_string(), user_id));
                    return Err(e)
                        .with_context(|| format!("Failed to spawn scrcpy for {}", account_name));
                }
            };
            let child_pid_for_exit = child.id();
            if let Some(pid) = child_pid_for_exit {
                if let Some(ref tx) = log_tx {
                    let _ = tx
                        .send(format!(
                            "[SCRCPY] Processus scrcpy démarré (PID: {}) pour Compte {} ({}) sur {}. Initialisation du flux...",
                            pid,
                            slot,
                            account_name,
                            if serial.is_empty() { "USB" } else { serial }
                        ))
                        .await;
                }
                self.track_process_handle(pid);
                lock_unpoison(&self.active_device_processes)
                    .insert((serial.to_string(), user_id), pid);
                crate::window::placement::register_pid_user(pid, serial, user_id);
                crate::window::focus::mark_window_registry_dirty();
                crate::window::hooks::update_mouse_hook_demand(true);
                crate::window::preview_dock::notify_preview_dock();
                self.assign_to_job(pid);
                spawn_saved_window_layout_task(
                    pid,
                    user_id,
                    account_name.to_string(),
                    serial.to_string(),
                );
            }

            let stdout = child
                .stdout
                .take()
                .context("Failed to capture scrcpy stdout")?;
            let stderr = child.stderr.take();
            let encoder_unsupported =
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

            // Stderr monitoring spawned before exit watcher so watcher can await flush without fixed sleep
            let stderr_handle = stderr.map(|err| {
                spawn_scrcpy_stream_reader(
                    err,
                    StreamReaderCfg {
                        mgr: self.clone(),
                        user_id,
                        serial: serial.to_string(),
                        codec_display,
                        tx: log_tx.clone(),
                        is_err: true,
                        encoder_unsupported: Some(encoder_unsupported.clone()),
                    },
                )
            });
            spawn_scrcpy_stream_reader(
                stdout,
                StreamReaderCfg {
                    mgr: self.clone(),
                    user_id,
                    serial: serial.to_string(),
                    codec_display,
                    tx: log_tx.clone(),
                    is_err: false,
                    encoder_unsupported: None,
                },
            );

            // Process watcher task
            let dev_act_watch = self.active_device_processes.clone();
            let dev_disp_watch = self.active_device_displays.clone();
            let tx_watch = log_tx.clone();
            let mgr_watch = self.clone();
            let ser_watch = serial.to_string();
            let acc_watch = account_name.to_string();
            let codec_watch = video_codec.clone();
            let enc_flag_watch = encoder_unsupported;
            let target_uid_watch = target_uid;
            let target_pkg_watch = target_pkg;
            tokio::spawn(async move {
                let status = child.wait().await;
                if let Some(pid) = child_pid_for_exit {
                    mgr_watch.remove_process_handle(pid);
                    crate::window::placement::unregister_pid_user(pid);
                    crate::window::focus::mark_window_registry_dirty();
                }
                let was_current_owner = {
                    let mut procs = lock_unpoison(&dev_act_watch);
                    let key = (ser_watch.clone(), user_id);
                    match child_pid_for_exit {
                        Some(pid) if procs.get(&key).copied() == Some(pid) => {
                            procs.remove(&key);
                            true
                        }
                        None => procs.remove(&key).is_some(),
                        _ => false,
                    }
                };
                if was_current_owner {
                    lock_unpoison(&mgr_watch.allocated_device_ports)
                        .remove(&(ser_watch.clone(), user_id));
                    lock_unpoison(&dev_disp_watch).remove(&(ser_watch.clone(), user_id));
                }
                crate::window::hooks::update_mouse_hook_demand(
                    mgr_watch.has_any_active_instance() || mgr_watch.is_mirror_active(),
                );
                crate::window::preview_dock::notify_preview_dock();

                if let Some(h) = stderr_handle {
                    let _ = tokio::time::timeout(std::time::Duration::from_millis(250), h).await;
                }
                if !was_current_owner {
                    return;
                }
                let was_user_stopped = lock_unpoison(&mgr_watch.user_stopped_instances)
                    .remove(&(ser_watch.clone(), user_id));
                let exit_code = status.as_ref().ok().and_then(|s| s.code());
                if !was_user_stopped
                    && exit_code != Some(0)
                    && codec_watch != "h264"
                    && enc_flag_watch.load(std::sync::atomic::Ordering::Acquire)
                {
                    let still_connected = ser_watch.is_empty()
                        || mgr_watch
                            .adb
                            .list_devices_async()
                            .await
                            .map(|devs| devs.iter().any(|d| d.serial == ser_watch))
                            .unwrap_or(false);
                    let stopped_now = lock_unpoison(&mgr_watch.user_stopped_instances)
                        .contains(&(ser_watch.clone(), user_id));
                    if still_connected
                        && !stopped_now
                        && let Ok(()) = Box::pin(mgr_watch.launch_instance_with_slot(
                            &ser_watch,
                            user_id,
                            &acc_watch,
                            slot,
                            tx_watch.clone(),
                        ))
                        .await
                    {
                        return;
                    }
                }

                // Force-stop the Android game process when the user closes the window via X / Alt+F4
                // or after an unrecovered crash so Dofus Touch never lingers invisibly in tablet RAM.
                if !was_user_stopped
                    && !ser_watch.is_empty()
                    && !mgr_watch.get_comfort_options().keep_game_on_close
                {
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_millis(2500),
                        mgr_watch.adb.stop_package(
                            &ser_watch,
                            target_uid_watch,
                            &target_pkg_watch,
                        ),
                    )
                    .await;
                }

                if let Some(ref tx) = tx_watch {
                    if !was_user_stopped && exit_code != Some(0) {
                        let clean_name = acc_watch.replace('|', " ");
                        let _ = tx
                            .send(format!(
                                "[INSTANCE_CRASHED] {}|{}|{}|{}",
                                ser_watch, user_id, slot, clean_name
                            ))
                            .await;
                    }
                    let _ = tx.send(if !ser_watch.is_empty() {
                        format!("[DEVICE_ACCOUNT_STATE] {} {} false", ser_watch, user_id)
                    } else {
                        format!("[SESSION_CLOSED] {}", user_id)
                    }).await;
                    let code_msg = status
                        .map(|s| format!("(Code: {:?})", s.code()))
                        .unwrap_or_else(|e| format!(": {}", e));
                    let _ = tx.send(format!("[DTSync] Session terminée pour User {} {}.", user_id, code_msg)).await;
                }
                let (any_on_serial, all_procs_empty) = {
                    let procs = lock_unpoison(&dev_act_watch);
                    let any_on_ser = if ser_watch.is_empty() {
                        !procs.is_empty()
                    } else {
                        procs.keys().any(|(s, _)| s == &ser_watch)
                    };
                    (any_on_ser, procs.is_empty())
                };
                if !any_on_serial && !mgr_watch.is_device_mirror_active(&ser_watch) {
                    let _ = mgr_watch.power_off_tablet(&ser_watch);
                    if !ser_watch.is_empty() {
                        let _ = mgr_watch
                            .adb
                            .restore_tablet_dnd_if_saved(&ser_watch)
                            .await;
                    }
                    if let Some(ref tx) = tx_watch && all_procs_empty && !mgr_watch.is_mirror_active() {
                        let _ = tx.send("[SCREEN_STATE] true".to_string()).await;
                        let _ = tx.send("[LIVE_FPS] --".to_string()).await;
                    }
                }
            });

            Ok(())
        })
    }
}
