use anyhow::{Context, Result};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Child;
use tokio::sync::mpsc;

use super::builder::{self, extract_fps_value, DisplayModePreset, QualityPreset};
use super::process::{
    spawn_terminate_tracked_pids_gracefully, stop_headless_process_with_handle_gracefully,
};
use super::ScrcpyManager;


pub const MIRROR_MAX_FAST_RETRIES: u32 = 3;
pub const MIRROR_FAST_UPTIME_SECS: u64 = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MirrorRetryTracker {
    pub consecutive_fast_failures: u32,
}

impl MirrorRetryTracker {
    /// Returns the next backoff delay in milliseconds for an unexpected mirror exit,
    /// resetting the failure counter once a session has stayed up for at least 10 seconds,
    /// and returning `None` once `MIRROR_MAX_FAST_RETRIES` consecutive fast failures are exceeded.
    pub fn next_backoff_ms(&mut self, uptime: std::time::Duration) -> Option<u64> {
        if uptime.as_secs() >= MIRROR_FAST_UPTIME_SECS {
            self.consecutive_fast_failures = 0;
        }
        self.consecutive_fast_failures += 1;
        match self.consecutive_fast_failures {
            1 => Some(1500),
            2 => Some(3000),
            3 => Some(6000),
            _ => None,
        }
    }
}

static MIRROR_UNLOCK_GEN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

impl ScrcpyManager {
    pub fn is_mirror_active(&self) -> bool {
        !self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).is_empty()
    }

    pub fn is_device_mirror_active(&self, serial: &str) -> bool {
        if serial.is_empty() {
            return self.is_mirror_active();
        }
        self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).contains_key(serial)
    }

    pub fn launch_mirror<'a>(
        &'a self,
        serial: &'a str,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
        let target_serial = if serial.is_empty() {
            self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
        } else {
            serial.to_string()
        };

        if self.is_device_mirror_active(&target_serial) {
            if let Some(ref tx) = log_tx {
                let _ = tx.try_send(format!("[WARN] Le miroir pour l'appareil {} est déjà en cours d'exécution.", if target_serial.is_empty() { "sélectionné" } else { &target_serial }));
            }
            return Ok(());
        }

        struct InFlightMirrorGuard {
            set: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
            key: String,
        }
        impl Drop for InFlightMirrorGuard {
            fn drop(&mut self) {
                if let Ok(mut guard) = self.set.lock() {
                    guard.remove(&self.key);
                }
            }
        }
        let _mirror_guard = {
            let inserted = self
                .in_flight_mirrors
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(target_serial.clone());
            if !inserted {
                if let Some(ref tx) = log_tx {
                    let _ = tx.try_send(format!(
                        "[INFO] Ouverture du miroir déjà en cours pour {}...",
                        if target_serial.is_empty() { "l'appareil" } else { &target_serial }
                    ));
                }
                return Ok(());
            }
            InFlightMirrorGuard {
                set: self.in_flight_mirrors.clone(),
                key: target_serial.clone(),
            }
        };

        if !target_serial.is_empty() {
            self.user_stopped_mirrors.lock().unwrap_or_else(|p| p.into_inner()).remove(&target_serial);
        }

        // Terminate only this device's background screen-off keeper process to prevent dual scrcpy instances
        let keeper_pids: Vec<u32> = {
            let mut pids = Vec::new();
            let mut off_guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(pid) = off_guard.remove(&target_serial) {
                pids.push(pid);
            } else if off_guard.is_empty()
                && let Some(pid) = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take()
            {
                pids.push(pid);
            }
            self.allocated_screen_off_ports
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&target_serial);
            self.adb_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&target_serial);
            pids
        };
        if !keeper_pids.is_empty() {
            let tracked = self.take_process_handles_for_pids(&keeper_pids);
            let _ = tokio::task::spawn_blocking(move || {
                for (pid, handle) in tracked {
                    stop_headless_process_with_handle_gracefully(pid, handle, 250);
                }
            })
            .await;
        }

        if !target_serial.is_empty() {
            crate::scrcpy::screen::cancel_pending_power_off(&target_serial);
            crate::scrcpy::screen::capture_prior_stayon_if_unset(&self.adb, &target_serial).await;
            *self.default_serial.lock().unwrap_or_else(|p| p.into_inner()) = Some(target_serial.clone());
        } else {
            crate::scrcpy::screen::cancel_pending_power_off("");
        }

        let comfort = self.get_comfort_options();
        let mirror_policy = builder::normalize_mirror_screen_policy(&comfort.mirror_screen_policy);
        let is_locked = if !target_serial.is_empty() {
            self.adb.is_device_locked(&target_serial).await
        } else {
            false
        };
        let screen_off_on_start = !is_locked && mirror_policy == "immediate";

        let preset = *self.preset.lock().unwrap_or_else(|p| p.into_inner());
        let display_preset = *self.display_preset.lock().unwrap_or_else(|p| p.into_inner());
        let requested_codec = self.get_video_codec();
        let (effective_codec, fallback_from) = self.resolve_codec_for_device(&target_serial, &requested_codec);
        let video_codec = effective_codec.to_string();
        if let Some(bad_codec) = fallback_from
            && let Some(ref tx) = log_tx
        {
            let dev_label = if target_serial.is_empty() { "Tablette" } else { &target_serial };
            let bad_label = if bad_codec == "h265" { "H.265 (HEVC)" } else { "AV1" };
            let _ = tx
                .send(format!(
                    "[CODEC-AUTO] Cette tablette ({}) ne supporte pas le codec {} : utilisation automatique de H.264.",
                    dev_label, bad_label
                ))
                .await;
        }
        let physical_keyboard = self.is_physical_keyboard_enabled();

        let mut effective_comfort = comfort.clone();
        if self.has_any_active_instance_on_device(&target_serial) {
            effective_comfort.audio_focus_mode = "off".to_string();
        }
        let mirror_port = self.allocate_mirror_port_for_device(&target_serial);
        let args = builder::build_mirror_args_with_options_and_port(
            &target_serial,
            preset,
            &video_codec,
            display_preset,
            physical_keyboard,
            is_locked,
            &effective_comfort,
            Some(mirror_port),
        );

        let mut cmd = super::process::build_scrcpy_base_command(
            &self.scrcpy_path,
            &self.adb.absolute_adb_path(),
            false,
        );
        crate::storage::verify_scrcpy_companions_once()?;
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
                self.allocated_mirror_ports
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&target_serial);
                return Err(e).context("Failed to spawn scrcpy mirror process");
            }
        };
        let started_at = std::time::Instant::now();
        let pid = match child.id() {
            Some(id) => id,
            None => anyhow::bail!("Failed to get process ID of scrcpy mirror"),
        };

        self.track_process_handle(pid);
        self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).insert(target_serial.clone(), pid);
        crate::window::focus::register_mirror_pid(pid);
        crate::window::focus::mark_window_registry_dirty();
        crate::window::hooks::update_mouse_hook_demand(true);
        self.assign_to_job(pid);
        tokio::spawn(async move {
            if let Some(hwnd) = crate::window::focus::wait_visible_hwnd_by_pid(pid, 80).await {
                crate::window::focus::register_tracked_window(hwnd, pid, true);
                crate::window::focus::sync_foreground_effects(hwnd);
            }
        });
        {
            let mut off_guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            let removed = off_guard.remove(&target_serial);
            let mut legacy = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
            if off_guard.is_empty() || *legacy == removed {
                *legacy = None;
            }
        }
        if screen_off_on_start {
            self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).insert(target_serial.clone());
        } else {
            self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&target_serial);
        }
        let any_mirror_off = !self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
        *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = any_mirror_off;

        let fps_val = match preset {
            QualityPreset::Ultra => 120,
            QualityPreset::Performance => 60,
            QualityPreset::Balanced => 45,
            QualityPreset::Eco => 30,
        };
        let res_label = if display_preset == DisplayModePreset::Tablet2K { "2K (Tablette Haut de Gamme)" } else if display_preset == DisplayModePreset::Tablet1080p { "Full HD 1080p" } else if display_preset == DisplayModePreset::Tablet4_3 { "16:10" } else if display_preset == DisplayModePreset::Phone900p { "900p" } else if display_preset == DisplayModePreset::Phone720p { "720p" } else { "1080p" };
        let codec_display = builder::format_codec_label(&video_codec);
        let dev_label = if target_serial.is_empty() { "Tablette".to_string() } else { target_serial.clone() };

        if let Some(ref tx) = log_tx {
            let _ = tx.try_send(format!("[DEVICE_MIRROR_STATE] {}:true", target_serial));
            let _ = tx.try_send("[MIRROR_STATE] true".to_string());
            if screen_off_on_start {
                let _ = tx.try_send("[SCREEN_STATE] true".to_string());
                let _ = tx.try_send(format!("[SUCCESS] Miroir ({}) lancé à {} FPS {} {} (Écran physique éteint) !", dev_label, fps_val, codec_display, res_label));
            } else if is_locked {
                let _ = tx.try_send("[SCREEN_STATE] false".to_string());
                let _ = tx.try_send(format!("[SUCCESS] Miroir ({}) lancé à {} FPS {} {} (Écran allumé pour déverrouillage)", dev_label, fps_val, codec_display, res_label));
            } else {
                let _ = tx.try_send("[SCREEN_STATE] false".to_string());
                let _ = tx.try_send(format!("[SUCCESS] Miroir ({}) lancé à {} FPS {} {} (Écran tablette allumé)", dev_label, fps_val, codec_display, res_label));
            }
        }

        // Automatic screen turn-off upon passcode / pattern unlock ONLY when policy permits it
        let adb_unlock_watcher = self.adb.clone();
        let scrcpy_unlock_watcher = self.clone();
        let serial_unlock = target_serial.clone();
        let tx_unlock = log_tx.clone();
        let should_blank_after_unlock = mirror_policy != "keep_on";
        let my_unlock_gen = MIRROR_UNLOCK_GEN.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1;

        tokio::spawn(async move {
            if is_locked && should_blank_after_unlock {
                if let Some(ref tx) = tx_unlock {
                    let _ = tx.send("[INFO] Tablette verrouillée : l'écran reste allumé. Dès votre code/schéma saisi, l'écran s'éteindra automatiquement.".to_string()).await;
                }

                // Poll every 1000ms while mirror is active (up to ~3 minutes, 3x lower ADB overhead)
                for _ in 0..180 {
                    tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;
                    if MIRROR_UNLOCK_GEN.load(std::sync::atomic::Ordering::Acquire) != my_unlock_gen
                        || !scrcpy_unlock_watcher.is_device_mirror_active(&serial_unlock)
                    {
                        break;
                    }
                    let locked = adb_unlock_watcher.is_device_locked(&serial_unlock).await;
                    if !locked {
                        // User has unlocked device: refresh window discovery so Alt+O finds the mirror HWND reliably
                        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                        let mut turned_off = false;
                        for _ in 0..8 {
                            if MIRROR_UNLOCK_GEN.load(std::sync::atomic::Ordering::Acquire)
                                != my_unlock_gen
                                || !scrcpy_unlock_watcher.is_device_mirror_active(&serial_unlock)
                            {
                                break;
                            }
                            crate::window::focus::mark_window_registry_dirty();
                            let _ = scrcpy_unlock_watcher.turn_tablet_screen_off(&serial_unlock).await;
                            if scrcpy_unlock_watcher.is_device_screen_off(&serial_unlock) {
                                turned_off = true;
                                break;
                            }
                            tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                        }
                        if turned_off && let Some(ref tx) = tx_unlock {
                            let _ = tx.send("[SCREEN_STATE] true".to_string()).await;
                            let _ = tx.send("[SUCCESS] Code/schéma validé ! Écran physique éteint automatiquement (Miroir actif sur PC).".to_string()).await;
                        }
                        break;
                    }
                }
            }
        });

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let encoder_unsupported = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let log_tx_err = log_tx.clone();
        let log_tx_out = log_tx.clone();
        let mgr_err = self.clone();
        let ser_err = target_serial.clone();
        let enc_flag_err = encoder_unsupported.clone();

        let stderr_handle = stderr.map(|err| {
            tokio::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                let mut last_fps_sent: Option<(String, std::time::Instant)> = None;
                while let Ok(Some(line)) = reader.next_line().await {
                    if mgr_err
                        .check_and_mark_unsupported_encoder(&line, &ser_err, &log_tx_err)
                        .await
                        .is_some()
                    {
                        enc_flag_err.store(true, std::sync::atomic::Ordering::Release);
                    }
                    let is_fps = line.contains(" fps") || line.contains("fps=");
                    if is_fps {
                        if let Some(fps_val) = extract_fps_value(&line)
                            && last_fps_sent
                                .as_ref()
                                .is_none_or(|(prev, ts)| prev != &fps_val && ts.elapsed() >= std::time::Duration::from_millis(500))
                            && let Some(ref tx) = log_tx_err
                        {
                            last_fps_sent = Some((fps_val.clone(), std::time::Instant::now()));
                            let _ = tx.send(format!("[LIVE_FPS] {}", fps_val)).await;
                        }
                    } else if let Some(ref tx) = log_tx_err {
                        if line.contains("ERROR:") {
                            let _ = tx.send(format!("[mirror-err] [ERROR] {}", line)).await;
                        } else {
                            let _ = tx.send(format!("[mirror-err] {}", line)).await;
                        }
                    }
                }
            })
        });

        if let Some(out) = stdout {
            tokio::spawn(async move {
                let mut reader = BufReader::new(out).lines();
                let mut last_fps_sent: Option<(String, std::time::Instant)> = None;
                while let Ok(Some(line)) = reader.next_line().await {
                    let is_fps = line.contains(" fps") || line.contains("fps=");
                    if is_fps {
                        if let Some(fps_val) = extract_fps_value(&line)
                            && last_fps_sent
                                .as_ref()
                                .is_none_or(|(prev, ts)| prev != &fps_val && ts.elapsed() >= std::time::Duration::from_millis(500))
                            && let Some(ref tx) = log_tx_out
                        {
                            last_fps_sent = Some((fps_val.clone(), std::time::Instant::now()));
                            let _ = tx.send(format!("[LIVE_FPS] {}", fps_val)).await;
                        }
                    } else if let Some(ref tx) = log_tx_out
                        && !line.contains("FPS counter started")
                    {
                        let _ = tx.send(format!("[mirror] {}", line)).await;
                    }
                }
            });
        }

        let mirror_procs_watcher = self.mirror_processes.clone();
        let log_tx_watcher = log_tx.clone();
        let scrcpy_mgr_watcher = self.clone();
        let serial_watcher = target_serial.clone();
        let codec_watcher = video_codec.clone();
        let enc_flag_watch = encoder_unsupported;

        let mirror_pid_watcher = pid;
        tokio::spawn(async move {
            let status = child.wait().await;
            scrcpy_mgr_watcher.remove_process_handle(mirror_pid_watcher);
            crate::window::focus::unregister_mirror_pid(mirror_pid_watcher);
            crate::window::focus::mark_window_registry_dirty();
            let (was_current_owner, is_empty) = {
                let mut procs = mirror_procs_watcher.lock().unwrap_or_else(|p| p.into_inner());
                let owned = procs.get(&serial_watcher).copied() == Some(mirror_pid_watcher);
                if owned {
                    procs.remove(&serial_watcher);
                }
                (owned, procs.is_empty())
            };
            crate::window::hooks::update_mouse_hook_demand(
                scrcpy_mgr_watcher.has_any_active_instance() || scrcpy_mgr_watcher.is_mirror_active(),
            );
            if was_current_owner {
                scrcpy_mgr_watcher
                    .allocated_mirror_ports
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&serial_watcher);
                scrcpy_mgr_watcher.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&serial_watcher);
                if is_empty {
                    *scrcpy_mgr_watcher.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = false;
                }
            }
            if let Some(h) = stderr_handle {
                let _ = tokio::time::timeout(tokio::time::Duration::from_millis(250), h).await;
            }
            if !was_current_owner {
                return;
            }
            let was_user_stopped = scrcpy_mgr_watcher.user_stopped_mirrors.lock().unwrap_or_else(|p| p.into_inner()).remove(&serial_watcher);
            let exit_code = status.as_ref().ok().and_then(|s| s.code());
            let is_clean_exit = was_user_stopped || exit_code == Some(0);

            if !is_clean_exit && codec_watcher != "h264"
                && enc_flag_watch.load(std::sync::atomic::Ordering::Acquire)
            {
                scrcpy_mgr_watcher
                    .mirror_retry_state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&serial_watcher);
                let still_connected = serial_watcher.is_empty()
                    || scrcpy_mgr_watcher
                        .adb
                        .list_devices_async()
                        .await
                        .map(|devs| devs.iter().any(|d| d.serial == serial_watcher))
                        .unwrap_or(false);
                let stopped_now = scrcpy_mgr_watcher
                    .user_stopped_mirrors
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .contains(&serial_watcher);
                if still_connected
                    && !stopped_now
                    && let Ok(()) = Box::pin(
                        scrcpy_mgr_watcher.launch_mirror(&serial_watcher, log_tx_watcher.clone()),
                    )
                    .await
                {
                    return;
                }
            }

            let backoff_ms = if !is_clean_exit {
                scrcpy_mgr_watcher
                    .mirror_retry_state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry(serial_watcher.clone())
                    .or_default()
                    .next_backoff_ms(started_at.elapsed())
            } else {
                scrcpy_mgr_watcher
                    .mirror_retry_state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&serial_watcher);
                None
            };

            if !is_clean_exit
                && let Some(delay_ms) = backoff_ms
            {
                if let Some(ref tx) = log_tx_watcher {
                    let _ = tx.send(format!("[WARN] Coupure du flux miroir ({}) (Code: {:?}). Auto-reconnexion dans {} ms...", serial_watcher, exit_code, delay_ms)).await;
                }
                tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)).await;
                let stopped_during_wait = scrcpy_mgr_watcher
                    .user_stopped_mirrors
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&serial_watcher);
                let still_connected = !serial_watcher.is_empty()
                    && scrcpy_mgr_watcher
                        .adb
                        .list_devices_async()
                        .await
                        .map(|devs| devs.iter().any(|d| d.serial == serial_watcher))
                        .unwrap_or(false);
                if scrcpy_mgr_watcher.is_device_mirror_active(&serial_watcher) {
                    return;
                }
                if !stopped_during_wait && still_connected
                {
                    if let Some(ref tx) = log_tx_watcher {
                        let _ = tx.send(format!("[INFO] Reconnexion automatique du miroir ({})...", serial_watcher)).await;
                    }
                    match scrcpy_mgr_watcher.launch_mirror(&serial_watcher, log_tx_watcher.clone()).await {
                        Ok(()) => return,
                        Err(re) => {
                            if let Some(ref tx) = log_tx_watcher {
                                let _ = tx.send(format!("[WARN] Échec reconnexion miroir ({}) : {}", serial_watcher, re)).await;
                            }
                        }
                    }
                }
            }

            if scrcpy_mgr_watcher.is_device_mirror_active(&serial_watcher) {
                return;
            }
            let no_active_games = !scrcpy_mgr_watcher.has_any_active_instance_on_device(&serial_watcher);
            let _ = scrcpy_mgr_watcher.turn_tablet_screen_on_with_restore(&serial_watcher, no_active_games);
            if no_active_games {
                let _ = scrcpy_mgr_watcher
                    .adb
                    .restore_tablet_dnd_if_saved(&serial_watcher)
                    .await;
            }

            if let Some(ref tx) = log_tx_watcher {
                let _ = tx.send(format!("[DEVICE_MIRROR_STATE] {}:false", serial_watcher)).await;
                if !scrcpy_mgr_watcher.is_mirror_active() {
                    let _ = tx.send("[MIRROR_STATE] false".to_string()).await;
                    let _ = tx.send("[SCREEN_STATE] false".to_string()).await;
                    if !scrcpy_mgr_watcher.has_any_active_instance() {
                        let _ = tx.send("[LIVE_FPS] --".to_string()).await;
                    }
                }
                match status {
                    Ok(s) => {
                        let code = s.code();
                        if !is_clean_exit && backoff_ms.is_none() {
                            let _ = tx.send(format!("[ERROR] Miroir ({}) arrêté après {} tentatives échouées (Code: {:?}). Écran physique restauré.", serial_watcher, MIRROR_MAX_FAST_RETRIES, code)).await;
                        } else {
                            let _ = tx.send(format!("[DTSync] Miroir ({}) terminé (Code: {:?}). Écran physique restauré.", serial_watcher, code)).await;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(format!("[DTSync] Miroir ({}) terminé: {}. Écran physique restauré.", serial_watcher, e)).await;
                    }
                }
            }
        });

        Ok(())
        })
    }

    pub fn stop_mirror(&self, serial: &str) -> Result<()> {
        self.stop_mirror_inner(serial, true)
    }

    pub fn stop_mirror_quiet(&self, serial: &str) -> Result<()> {
        self.stop_mirror_inner(serial, false)
    }

    fn stop_mirror_inner(&self, serial: &str, restore_display_now: bool) -> Result<()> {
        let ser = if serial.is_empty() {
            self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
        } else {
            serial.to_string()
        };

        if !ser.is_empty() {
            self.user_stopped_mirrors.lock().unwrap_or_else(|p| p.into_inner()).insert(ser.clone());
            self.mirror_retry_state.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser);
            self.allocated_mirror_ports.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser);
            let was_screen_off = self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser);
            if let Some(pid) = self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser) {
                crate::window::focus::unregister_mirror_pid(pid);
                crate::window::focus::mark_window_registry_dirty();
                let tracked = self.take_process_handles_for_pids(&[pid]);
                spawn_terminate_tracked_pids_gracefully(tracked, 220);
            }
            crate::window::hooks::update_mouse_hook_demand(
                self.has_any_active_instance() || self.is_mirror_active(),
            );
            let any_off = !self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
            *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = any_off;
            if restore_display_now {
                let no_active_games = !self.has_any_active_instance_on_device(&ser);
                if was_screen_off {
                    let _ = self.turn_tablet_screen_on_with_restore(&ser, no_active_games);
                } else if no_active_games {
                    self.restore_stayon_only(&ser);
                }
            }
        } else {
            let drained: Vec<(String, u32)> = self
                .mirror_processes
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .drain()
                .collect();
            self.allocated_mirror_ports
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear();
            self.mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear();
            let mut stopped_serials = Vec::new();
            {
                let mut stopped_guard = self.user_stopped_mirrors.lock().unwrap_or_else(|p| p.into_inner());
                let mut retry_guard = self.mirror_retry_state.lock().unwrap_or_else(|p| p.into_inner());
                for (s, _) in &drained {
                    if !s.is_empty() {
                        stopped_guard.insert(s.clone());
                        retry_guard.remove(s);
                        stopped_serials.push(s.clone());
                    }
                }
            }
            let mirror_pids: Vec<u32> = drained
                .into_iter()
                .map(|(_, pid)| {
                    crate::window::focus::unregister_mirror_pid(pid);
                    pid
                })
                .collect();
            if !mirror_pids.is_empty() {
                crate::window::focus::mark_window_registry_dirty();
                let tracked = self.take_process_handles_for_pids(&mirror_pids);
                spawn_terminate_tracked_pids_gracefully(tracked, 220);
            }
            crate::window::hooks::update_mouse_hook_demand(
                self.has_any_active_instance() || self.is_mirror_active(),
            );
            let is_empty = self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
            if is_empty {
                *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = false;
            }
            if stopped_serials.is_empty() {
                self.turn_tablet_screen_on("")?;
            } else {
                for s in stopped_serials {
                    let _ = self.turn_tablet_screen_on(&s);
                }
            }
        }
        Ok(())
    }

    /// Snapshots active mirrors (plus screen-off state), stops them cleanly, and relaunches them
    /// with refreshed display/codec/comfort settings.
    pub async fn restart_active_mirrors(
        &self,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> Vec<String> {
        let snapshot: Vec<(String, bool)> = {
            let procs = self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner());
            let off_set = self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            procs
                .iter()
                .filter(|(_, pid)| **pid != 0 && self.is_tracked_pid_alive(**pid))
                .map(|(ser, _)| (ser.clone(), off_set.contains(ser)))
                .collect()
        };
        if snapshot.is_empty() {
            return Vec::new();
        }
        for (ser, _) in &snapshot {
            let _ = self.stop_mirror_quiet(ser);
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let mut relaunched = Vec::new();
        for (ser, was_screen_off) in snapshot {
            if self.launch_mirror(&ser, log_tx.clone()).await.is_ok() {
                if was_screen_off && !self.is_device_screen_off(&ser) {
                    let _ = self.turn_tablet_screen_off(&ser).await;
                }
                relaunched.push(ser);
            }
        }
        relaunched
    }
}
