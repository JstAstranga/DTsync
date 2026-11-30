use anyhow::{Context, Result};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

use super::builder::{self, extract_fps_value, DisplayModePreset, QualityPreset};
use super::process::{spawn_terminate_pids_gracefully, terminate_pids_gracefully};
use super::ScrcpyManager;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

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
            self.adb_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&target_serial);
            pids
        };
        if !keeper_pids.is_empty() {
            let _ = tokio::task::spawn_blocking(move || terminate_pids_gracefully(keeper_pids, 150)).await;
        }

        if !target_serial.is_empty() {
            *self.default_serial.lock().unwrap_or_else(|p| p.into_inner()) = Some(target_serial.clone());
        }

        let is_locked = if !target_serial.is_empty() {
            self.adb.is_device_locked(&target_serial).await
        } else {
            false
        };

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
        let comfort = self.get_comfort_options();

        let mirror_port = self.allocate_mirror_port_for_device(&target_serial);
        let args = builder::build_mirror_args_with_options_and_port(
            &target_serial,
            preset,
            &video_codec,
            display_preset,
            physical_keyboard,
            is_locked,
            &comfort,
            Some(mirror_port),
        );

        let mut cmd = Command::new(&self.scrcpy_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Some(parent) = self.scrcpy_path.parent() {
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
        for a in args {
            cmd.arg(a);
        }

        cmd.env("ADB", self.adb.absolute_adb_path());
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child: Child = cmd.spawn().context("Failed to spawn scrcpy mirror process")?;
        let started_at = std::time::Instant::now();
        let pid = match child.id() {
            Some(id) => id,
            None => anyhow::bail!("Failed to get process ID of scrcpy mirror"),
        };

        self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).insert(target_serial.clone(), pid);
        crate::window::focus::register_mirror_pid(pid);
        crate::window::focus::mark_window_registry_dirty();
        self.assign_to_job(pid);
        tokio::spawn(async move {
            if let Some(hwnd) = crate::window::focus::wait_visible_hwnd_by_pid(pid, 80).await {
                crate::window::focus::register_tracked_window(hwnd, pid, true);
                crate::window::focus::sync_foreground_effects(hwnd);
            }
        });
        *self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()) = None;
        self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&target_serial);
        if !is_locked {
            self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).insert(target_serial.clone());
        } else {
            self.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&target_serial);
        }
        *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = !is_locked;

        let fps_val = match preset {
            QualityPreset::Ultra => 120,
            QualityPreset::Performance => 60,
            QualityPreset::Balanced => 45,
            QualityPreset::Eco => 30,
        };
        let res_label = if display_preset == DisplayModePreset::Tablet2K { "2K (Tablette Haut de Gamme)" } else if display_preset == DisplayModePreset::Tablet1080p { "Full HD 1080p" } else if display_preset == DisplayModePreset::Tablet4_3 { "16:10" } else if display_preset == DisplayModePreset::Phone900p { "900p" } else if display_preset == DisplayModePreset::Phone720p { "720p" } else { "1080p" };
        let codec_display = match video_codec.as_str() {
            "h265" => "H.265",
            "av1" => "AV1",
            _ => "H.264",
        };
        let dev_label = if target_serial.is_empty() { "Tablette".to_string() } else { target_serial.clone() };

        if let Some(ref tx) = log_tx {
            let _ = tx.try_send(format!("[DEVICE_MIRROR_STATE] {}:true", target_serial));
            let _ = tx.try_send("[MIRROR_STATE] true".to_string());
            if !is_locked {
                let _ = tx.try_send("[SCREEN_STATE] true".to_string());
                let _ = tx.try_send(format!("[SUCCESS] Miroir ({}) lancé à {} FPS {} {} (Écran physique éteint) !", dev_label, fps_val, codec_display, res_label));
            } else {
                let _ = tx.try_send("[SCREEN_STATE] false".to_string());
                let _ = tx.try_send(format!("[SUCCESS] Miroir ({}) lancé à {} FPS {} {} (Écran allumé pour déverrouillage)", dev_label, fps_val, codec_display, res_label));
            }
        }

        // Automatic screen turn-off upon passcode / pattern unlock
        let adb_unlock_watcher = self.adb.clone();
        let scrcpy_unlock_watcher = self.clone();
        let serial_unlock = target_serial.clone();
        let tx_unlock = log_tx.clone();

        tokio::spawn(async move {
            if is_locked {
                if let Some(ref tx) = tx_unlock {
                    let _ = tx.send("[INFO] Tablette verrouillée : l'écran reste allumé. Dès votre code/schéma saisi, l'écran s'éteindra automatiquement.".to_string()).await;
                }

                // Poll every 350ms while mirror is active (up to 3 minutes)
                for _ in 0..500 {
                    tokio::time::sleep(tokio::time::Duration::from_millis(350)).await;
                    if !scrcpy_unlock_watcher.is_device_mirror_active(&serial_unlock) {
                        break;
                    }
                    let locked = adb_unlock_watcher.is_device_locked(&serial_unlock).await;
                    if !locked {
                        // User has unlocked device!
                        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                        for _ in 0..3 {
                            let _ = scrcpy_unlock_watcher.turn_tablet_screen_off(&serial_unlock).await;
                            if scrcpy_unlock_watcher.is_device_screen_off(&serial_unlock) {
                                break;
                            }
                            tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                        }
                        if let Some(ref tx) = tx_unlock {
                            let _ = tx.send("[SCREEN_STATE] true".to_string()).await;
                            let _ = tx.send("[SUCCESS] Code/schéma validé ! Écran physique éteint automatiquement (Miroir actif sur PC).".to_string()).await;
                        }
                        break;
                    }
                }
            } else {
                // Device was already unlocked: allow 600ms for scrcpy window to initialize, then verify screen is truly off
                tokio::time::sleep(tokio::time::Duration::from_millis(600)).await;
                if scrcpy_unlock_watcher.is_device_mirror_active(&serial_unlock)
                    && adb_unlock_watcher.is_screen_awake(&serial_unlock).await {
                        let s_alt = serial_unlock.clone();
                        let _ = tokio::task::spawn_blocking(move || crate::window::focus::send_alt_o_to_mirror_for(&s_alt)).await;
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
                            && let Some(ref tx) = log_tx_err {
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
                while let Ok(Some(line)) = reader.next_line().await {
                    let is_fps = line.contains(" fps") || line.contains("fps=");
                    if is_fps {
                        if let Some(fps_val) = extract_fps_value(&line)
                            && let Some(ref tx) = log_tx_out {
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
            crate::window::focus::unregister_mirror_pid(mirror_pid_watcher);
            mirror_procs_watcher.lock().unwrap_or_else(|p| p.into_inner()).remove(&serial_watcher);
            scrcpy_mgr_watcher
                .allocated_mirror_ports
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&serial_watcher);
            scrcpy_mgr_watcher.mirror_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&serial_watcher);
            let is_empty = mirror_procs_watcher.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
            if is_empty {
                *scrcpy_mgr_watcher.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = false;
            }
            if let Some(h) = stderr_handle {
                let _ = tokio::time::timeout(tokio::time::Duration::from_millis(250), h).await;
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
                if !stopped_during_wait
                    && !scrcpy_mgr_watcher.is_device_mirror_active(&serial_watcher)
                    && still_connected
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

            let _ = scrcpy_mgr_watcher.turn_tablet_screen_on(&serial_watcher);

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
        let ser = if serial.is_empty() {
            self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
        } else {
            serial.to_string()
        };

        if !ser.is_empty() {
            self.user_stopped_mirrors.lock().unwrap_or_else(|p| p.into_inner()).insert(ser.clone());
            self.mirror_retry_state.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser);
            if let Some(pid) = self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser) {
                crate::window::focus::unregister_mirror_pid(pid);
                spawn_terminate_pids_gracefully(vec![pid], 220);
            }
            let is_empty = self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
            if is_empty {
                *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = false;
            }
            self.turn_tablet_screen_on(&ser)?;
        } else {
            let drained: Vec<(String, u32)> = self
                .mirror_processes
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .drain()
                .collect();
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
            spawn_terminate_pids_gracefully(mirror_pids, 220);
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
}
