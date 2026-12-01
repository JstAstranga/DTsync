use anyhow::Result;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use super::process::{spawn_terminate_pids_gracefully, terminate_process_gracefully};
use super::ScrcpyManager;

static SAVED_STAY_ON: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Captures `settings get global stay_on_while_plugged_in` before DTSync enables `svc power stayon true`,
/// so closing all windows restores the user's prior tablet setting rather than clobbering it.
pub async fn capture_prior_stayon_if_unset(adb: &crate::adb::AdbClient, serial: &str) {
    let key = serial.trim().to_string();
    if SAVED_STAY_ON
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .contains_key(&key)
    {
        return;
    }
    if let Ok(out) = adb
        .shell_async(serial, &["settings", "get", "global", "stay_on_while_plugged_in"])
        .await
    {
        let trimmed = out.trim();
        if matches!(trimmed, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7") {
            SAVED_STAY_ON
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .entry(key)
                .or_insert_with(|| trimmed.to_string());
        }
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn screen_off_port_for_serial(serial: &str) -> u16 {
    if serial.is_empty() {
        return 27197;
    }
    let mut hash: u32 = 0;
    for b in serial.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(b as u32);
    }
    27197 + (hash % 20) as u16
}

fn spawn_child_reaper(
    mut child: std::process::Child,
    ser: String,
    expected_pid: u32,
    screen_off_serials: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, u32>>>,
    adb_screen_off_serials: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    adb_screen_is_off: std::sync::Arc<std::sync::Mutex<bool>>,
    screen_off_pid: std::sync::Arc<std::sync::Mutex<Option<u32>>>,
) {
    let _ = std::thread::Builder::new()
        .name("dtsync-scrcpy-screen-reaper".to_string())
        .spawn(move || {
            use std::io::Read;

            let started = std::time::Instant::now();
            let mut err_buf = Vec::new();
            if let Some(stderr) = child.stderr.take() {
                let mut limited = stderr.take(4096);
                let _ = limited.read_to_end(&mut err_buf);
            }
            let status = child.wait();
            let was_expected_active = {
                let mut off_guard = screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
                let removed = if off_guard.get(&ser).copied() == Some(expected_pid) {
                    off_guard.remove(&ser);
                    adb_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(&ser);
                    true
                } else {
                    false
                };
                let still_off = !off_guard.is_empty();
                *adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = still_off;
                let mut legacy = screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
                if *legacy == Some(expected_pid) {
                    *legacy = None;
                }
                removed
            };

            if was_expected_active
                && started.elapsed() < std::time::Duration::from_secs(5)
                && let Ok(st) = status
                && !st.success()
            {
                let err_txt = String::from_utf8_lossy(&err_buf).trim().to_string();
                if !err_txt.is_empty() {
                    eprintln!(
                        "[WARN] [scrcpy-screen-off] ({}) terminé prématurément ({:?}): {}",
                        ser,
                        st.code(),
                        err_txt.lines().take(4).collect::<Vec<_>>().join(" | ")
                    );
                }
            }
        });
}

impl ScrcpyManager {
    fn resolve_screen_serial(&self, serial: &str) -> String {
        if serial.is_empty() {
            self.default_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
                .unwrap_or_default()
        } else {
            serial.to_string()
        }
    }

    pub fn is_device_screen_off(&self, serial: &str) -> bool {
        let ser = self.resolve_screen_serial(serial);
        if self.is_device_mirror_active(&ser) {
            return self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&ser);
        }
        self.screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(&ser)
            || self
                .adb_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&ser)
    }

    /// Synchronizes hardware sleep state detected via `dumpsys power` into per-serial tracking
    /// so intermediate poll ticks (`poll_tick % 3 != 1`) never flip-flop `Dalle OFF` back to false.
    pub fn sync_polled_adb_screen_state(&self, serial: &str, is_awake: bool) {
        let ser = self.resolve_screen_serial(serial);
        if ser.is_empty() || self.is_device_mirror_active(&ser) {
            return;
        }
        let has_keeper = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(&ser);
        let mut adb_set = self
            .adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if !is_awake {
            adb_set.insert(ser);
        } else if !has_keeper {
            adb_set.remove(&ser);
        }
    }

    pub async fn start_tablet_screen_off(&self, serial: &str) -> Result<()> {
        self.turn_tablet_screen_off(serial).await
    }

    fn spawn_screen_off_keeper(&self, ser: &str) -> Result<u32> {
        let mut cmd = std::process::Command::new(&self.scrcpy_path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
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
        let port = self.allocate_screen_off_port_for_device(ser);
        for arg in super::builder::build_screen_off_args_with_port(ser, port) {
            cmd.arg(arg);
        }
        cmd.env("ADB", self.adb.absolute_adb_path());
        cmd.stdin(std::process::Stdio::null());
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::piped());

        let child = cmd.spawn()?;
        let pid = child.id();
        self.screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(ser.to_string(), pid);
        self.adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(ser.to_string());
        *self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()) = Some(pid);
        *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = true;
        self.assign_to_job(pid);
        spawn_child_reaper(
            child,
            ser.to_string(),
            pid,
            self.screen_off_serials.clone(),
            self.adb_screen_off_serials.clone(),
            self.adb_screen_is_off.clone(),
            self.screen_off_pid.clone(),
        );
        Ok(pid)
    }

    pub async fn turn_tablet_screen_off(&self, serial: &str) -> Result<()> {
        let ser = self.resolve_screen_serial(serial);
        {
            let guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            let legacy_active = guard.is_empty()
                && self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).is_some();
            if guard.contains_key(&ser) || legacy_active {
                return Ok(()); // Already off for this device
            }
        }

        // If mirror is active on this device, send Alt+o off the async worker thread
        if self.is_device_mirror_active(&ser) {
            let already_off = self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&ser);
            let s_alt = ser.clone();
            if !already_off
                && tokio::task::spawn_blocking(move || crate::window::focus::send_alt_o_to_mirror_for(&s_alt))
                    .await
                    .unwrap_or(false)
            {
                self.mirror_screen_off_serials
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(ser);
                *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = true;
            }
            return Ok(());
        }

        self.spawn_screen_off_keeper(&ser)
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!("Échec extinction écran scrcpy: {}", e))
    }

    pub fn turn_tablet_screen_on(&self, serial: &str) -> Result<()> {
        let ser = self.resolve_screen_serial(serial);
        let (removed_pid, is_remaining_empty) = {
            let mut guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            let r = guard.remove(&ser);
            (r, guard.is_empty())
        };
        self.adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);
        let any_adb_off = !self
            .adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty();
        *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = any_adb_off;

        let legacy_pid = if removed_pid.is_none() && is_remaining_empty {
            self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take()
        } else {
            let mut lp = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
            if *lp == removed_pid && removed_pid.is_some() {
                *lp = None;
            }
            None
        };
        if let Some(pid) = removed_pid.or(legacy_pid)
            && pid > 1
        {
            spawn_terminate_pids_gracefully(vec![pid], 150);
        }

        // If mirror is active on this device, trigger Alt+o if screen is currently off
        if self.is_device_mirror_active(&ser) {
            let was_off = self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&ser);
            let any_mirror_off = !self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_empty();
            *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = any_mirror_off;
            if was_off {
                let s_alt = ser.clone();
                if tokio::runtime::Handle::try_current().is_ok() {
                    tokio::task::spawn_blocking(move || crate::window::focus::send_alt_o_to_mirror_for(&s_alt));
                } else {
                    let _ = crate::window::focus::send_alt_o_to_mirror_for(&s_alt);
                }
            }
        }

        // Wake up device gently and dismiss keyguard off async workers
        let adb_path = self.adb.adb_path.clone();
        let run_wake = move || {
            let mut c = std::process::Command::new(&adb_path);
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            c.args([
                "shell",
                "svc power stayon true && input keyevent 224 && wm dismiss-keyguard",
            ]);
            let _ = crate::storage::run_sync_command_with_timeout(
                &mut c,
                std::time::Duration::from_secs(6),
                false,
            );
        };

        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_wake);
        } else {
            std::thread::spawn(run_wake);
        }
        Ok(())
    }

    fn prepare_power_off_task(&self, serial: &str) -> impl FnOnce() + Send + 'static {
        let ser = self.resolve_screen_serial(serial);
        let (removed_pid, is_remaining_empty) = {
            let mut guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            let r = guard.remove(&ser);
            (r, guard.is_empty())
        };
        let legacy_pid = if removed_pid.is_none() && is_remaining_empty {
            self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take()
        } else {
            let mut lp = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
            if *lp == removed_pid && removed_pid.is_some() {
                *lp = None;
            }
            None
        };
        let keeper_pid = removed_pid.or(legacy_pid).filter(|&p| p > 1);
        self.adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);
        let any_adb_off = !self
            .adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty();
        *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = any_adb_off;

        let saved_stayon = SAVED_STAY_ON
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);
        let adb_path = self.adb.adb_path.clone();
        move || {
            if let Some(pid) = keeper_pid {
                terminate_process_gracefully(pid, 150);
            }
            let mut c = std::process::Command::new(&adb_path);
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            let restore_cmd = match saved_stayon.as_deref() {
                Some(prev) if prev != "0" && prev.chars().all(|ch| ch.is_ascii_digit()) => {
                    format!("settings put global stay_on_while_plugged_in {} && input keyevent 223", prev)
                }
                _ => "svc power stayon false && input keyevent 223".to_string(),
            };
            c.args(["shell", &restore_cmd]);
            let _ = crate::storage::run_sync_command_with_timeout(
                &mut c,
                std::time::Duration::from_secs(6),
                false,
            );
        }
    }

    pub fn power_off_tablet(&self, serial: &str) -> Result<()> {
        let run_sleep = self.prepare_power_off_task(serial);
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_sleep);
        } else {
            std::thread::spawn(run_sleep);
        }
        Ok(())
    }

    pub async fn power_off_tablet_async(&self, serial: &str) -> Result<()> {
        let run_sleep = self.prepare_power_off_task(serial);
        let _ = tokio::task::spawn_blocking(run_sleep).await;
        Ok(())
    }

    pub fn is_tablet_screen_off(&self) -> bool {
        if self.is_mirror_active() {
            return !self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_empty()
                || *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner());
        }
        !self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty()
            || !self
                .adb_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_empty()
            || self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).is_some()
            || *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub async fn toggle_tablet_screen(&self, serial: &str) -> Result<bool> {
        let ser = self.resolve_screen_serial(serial);
        // 1. Si le miroir est actif sur cet appareil, basculer directement via Alt+o sans bloquer Tokio
        if self.is_device_mirror_active(&ser) {
            let s_alt = ser.clone();
            let triggered = tokio::task::spawn_blocking(move || crate::window::focus::send_alt_o_to_mirror_for(&s_alt))
                .await
                .unwrap_or(false);
            if triggered {
                let is_now_off = {
                    let mut set = self
                        .mirror_screen_off_serials
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    if set.contains(&ser) {
                        set.remove(&ser);
                        false
                    } else {
                        set.insert(ser.clone());
                        true
                    }
                };
                let any_off = !self
                    .mirror_screen_off_serials
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .is_empty();
                *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = any_off;
                return Ok(is_now_off);
            }
        }

        // 2. Hors miroir : basculer via le gardien scrcpy headless (--turn-screen-off) par appareil
        let had_pid = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);
        let was_adb_off = self
            .adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);

        if had_pid.is_some() || was_adb_off {
            if let Some(pid) = had_pid
                && pid > 1
            {
                spawn_terminate_pids_gracefully(vec![pid], 150);
            }
            let _ = self.turn_tablet_screen_on(&ser);
            Ok(false) // Écran rallumé
        } else {
            self.spawn_screen_off_keeper(&ser)
                .map(|_| true)
                .map_err(|e| anyhow::anyhow!("Échec bascule écran scrcpy: {}", e))
        }
    }
}
