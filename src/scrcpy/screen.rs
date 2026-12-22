use anyhow::Result;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use super::process::{
    spawn_stop_headless_pids_gracefully, stop_headless_process_gracefully,
};
use super::ScrcpyManager;

static SAVED_STAY_ON: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static POWER_OFF_GEN: LazyLock<Mutex<HashMap<String, u64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static LAST_POWER_OFF_TRIGGER: LazyLock<Mutex<HashMap<(usize, String), std::time::Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn record_pending_stayon_cleanup(serial: &str, prior_stayon: &str) {
    crate::adb::recovery::record_stay_on(serial, prior_stayon);
}

pub fn clear_pending_stayon_cleanup(serial: &str) {
    crate::adb::recovery::clear_stay_on(serial);
}

/// Restores `stay_on_while_plugged_in` on reconnect if DTSync crashed or USB unplugged mid-session.
pub async fn recover_pending_session_cleanup(adb: &crate::adb::AdbClient, serial: &str) -> bool {
    let key = serial.trim().to_string();
    if key.is_empty() {
        return false;
    }
    let Some(prior) = crate::adb::recovery::get_stay_on(&key) else {
        return false;
    };
    let cmd = if prior != "0" && prior.chars().all(|c| c.is_ascii_digit()) {
        format!("settings put global stay_on_while_plugged_in {}", prior)
    } else {
        "svc power stayon false".to_string()
    };
    if adb.shell_async(&key, &[&cmd]).await.is_ok() {
        clear_pending_stayon_cleanup(&key);
        true
    } else {
        false
    }
}

/// Invalidates any queued `power_off_tablet` work for `serial` when a Mirror or game session starts.
pub fn cancel_pending_power_off(serial: &str) {
    let key = serial.trim().to_string();
    let mut gens = POWER_OFF_GEN.lock().unwrap_or_else(|p| p.into_inner());
    let next = gens.get(&key).copied().unwrap_or(0).wrapping_add(1);
    gens.insert(key.clone(), next);
    LAST_POWER_OFF_TRIGGER
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .retain(|(_, s), _| s != &key);
}

fn current_power_off_gen(serial: &str) -> u64 {
    POWER_OFF_GEN
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(serial.trim())
        .copied()
        .unwrap_or(0)
}

/// Captures `settings get global stay_on_while_plugged_in` before DTSync enables `svc power stayon true`,
/// so closing all windows restores the user's prior tablet setting rather than clobbering it.
pub async fn capture_prior_stayon_if_unset(adb: &crate::adb::AdbClient, serial: &str) {
    let key = serial.trim().to_string();
    if key.is_empty() {
        return;
    }
    if SAVED_STAY_ON
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .contains_key(&key)
        || crate::adb::recovery::get_stay_on(&key).is_some()
    {
        return;
    }
    if let Ok(out) = adb
        .shell_async(serial, &["settings", "get", "global", "stay_on_while_plugged_in"])
        .await
    {
        let trimmed = out.trim();
        let val_opt = crate::adb::recovery::validate_stay_on_value(trimmed)
            .or_else(|| (trimmed == "null" || trimmed.is_empty()).then(|| "0".to_string()));
        if let Some(val) = val_opt {
            SAVED_STAY_ON
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .entry(key.clone())
                .or_insert_with(|| val.clone());
            let k_bg = key;
            let _ = tokio::task::spawn_blocking(move || record_pending_stayon_cleanup(&k_bg, &val)).await;
        }
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;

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

#[allow(clippy::too_many_arguments)]
fn spawn_child_reaper(
    mut child: std::process::Child,
    ser: String,
    expected_pid: u32,
    screen_off_serials: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, u32>>>,
    allocated_screen_off_ports: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, u16>>>,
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
            if let Some(mut stderr) = child.stderr.take() {
                let mut chunk = [0u8; 1024];
                while let Ok(n) = stderr.read(&mut chunk) {
                    if n == 0 {
                        break;
                    }
                    let room = 4096usize.saturating_sub(err_buf.len());
                    if room > 0 {
                        err_buf.extend_from_slice(&chunk[..n.min(room)]);
                    }
                }
            }
            let status = child.wait();
            let was_expected_active = {
                let mut off_guard = screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
                let removed = if off_guard.get(&ser).copied() == Some(expected_pid) {
                    off_guard.remove(&ser);
                    allocated_screen_off_ports
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .remove(&ser);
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
        crate::storage::verify_scrcpy_companions_once()?;
        let mut cmd = std::process::Command::new(&self.scrcpy_path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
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
        cmd.env("ADB", self.adb.absolute_adb_path())
            .env("ADB_MDNS_AUTO_CONNECT", "0")
            .env("ADB_MDNS_OPENSCREEN", "0");
        cmd.stdin(std::process::Stdio::null());
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::piped());

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.allocated_screen_off_ports
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(ser);
                return Err(e.into());
            }
        };
        let pid = child.id();
        let displaced_pid = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(ser.to_string(), pid);
        if let Some(old_pid) = displaced_pid
            && old_pid != pid
            && old_pid > 1
        {
            spawn_stop_headless_pids_gracefully(vec![old_pid], 200);
        }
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
            self.allocated_screen_off_ports.clone(),
            self.adb_screen_off_serials.clone(),
            self.adb_screen_is_off.clone(),
            self.screen_off_pid.clone(),
        );
        Ok(pid)
    }

    pub async fn turn_tablet_screen_off(&self, serial: &str) -> Result<()> {
        let ser = self.resolve_screen_serial(serial);
        struct InFlightScreenOffGuard {
            set: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
            key: String,
        }
        impl Drop for InFlightScreenOffGuard {
            fn drop(&mut self) {
                if let Ok(mut guard) = self.set.lock() {
                    guard.remove(&self.key);
                }
            }
        }
        let _guard = {
            let inserted = self
                .in_flight_screen_off
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(ser.clone());
            if !inserted {
                return Ok(());
            }
            InFlightScreenOffGuard {
                set: self.in_flight_screen_off.clone(),
                key: ser.clone(),
            }
        };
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

        capture_prior_stayon_if_unset(&self.adb, &ser).await;
        self.spawn_screen_off_keeper(&ser)
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!("Échec extinction écran scrcpy: {}", e))
    }

    fn take_screen_off_keeper_pid(&self, ser: &str) -> Option<u32> {
        let (removed_pid, is_remaining_empty) = {
            let mut guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            let r = guard.remove(ser);
            (r, guard.is_empty())
        };
        self.allocated_screen_off_ports
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(ser);
        self.adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(ser);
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
        removed_pid.or(legacy_pid).filter(|&p| p > 1)
    }

    pub fn turn_tablet_screen_on(&self, serial: &str) -> Result<()> {
        self.turn_tablet_screen_on_with_restore(serial, false)
    }

    /// Wakes the tablet and optionally restores `stay_on_while_plugged_in` sequentially afterward
    /// so `stop_mirror` never races an unordered `restore_stayon_only` background task.
    pub fn turn_tablet_screen_on_with_restore(
        &self,
        serial: &str,
        restore_stayon_after: bool,
    ) -> Result<()> {
        let ser = self.resolve_screen_serial(serial);
        if let Some(pid) = self.take_screen_off_keeper_pid(&ser) {
            spawn_stop_headless_pids_gracefully(vec![pid], 250);
        }

        // If mirror is active on this device, trigger Alt+Shift+o if screen is currently off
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
                    tokio::task::spawn_blocking(move || crate::window::focus::send_alt_shift_o_to_mirror_for(&s_alt));
                } else {
                    let _ = crate::window::focus::send_alt_shift_o_to_mirror_for(&s_alt);
                }
            }
        }

        cancel_pending_power_off(&ser);
        let saved_stayon = if restore_stayon_after {
            SAVED_STAY_ON
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&ser)
                .or_else(|| crate::adb::recovery::get_stay_on(&ser))
        } else {
            None
        };
        // Wake up device gently and dismiss keyguard off async workers
        let adb_path = self.adb.adb_path.clone();
        let run_wake = move || {
            if !restore_stayon_after
                && !SAVED_STAY_ON
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .contains_key(&ser)
                && crate::adb::recovery::get_stay_on(&ser).is_none()
            {
                let mut q = std::process::Command::new(&adb_path);
                crate::adb::configure_adb_sync_cmd(&mut q, false);
                if crate::adb::verify_adb_before_spawn().is_err() {
                    return;
                }
                if !ser.is_empty() {
                    q.args(["-s", &ser]);
                }
                q.args(["shell", "settings", "get", "global", "stay_on_while_plugged_in"]);
                if let Ok(out) = crate::storage::run_sync_command_with_timeout(
                    &mut q,
                    std::time::Duration::from_secs(3),
                    true,
                ) && out.status.success()
                {
                    let raw = String::from_utf8_lossy(&out.stdout);
                    let trimmed = raw.trim();
                    let prior = crate::adb::recovery::validate_stay_on_value(trimmed)
                        .or_else(|| (trimmed == "null" || trimmed.is_empty()).then(|| "0".to_string()));
                    if let Some(val) = prior {
                        SAVED_STAY_ON
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .entry(ser.clone())
                            .or_insert_with(|| val.clone());
                        record_pending_stayon_cleanup(&ser, &val);
                    }
                }
            }
            let mut c = std::process::Command::new(&adb_path);
            crate::adb::configure_adb_sync_cmd(&mut c, false);
            if crate::adb::verify_adb_before_spawn().is_err() {
                return;
            }
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            let cmd = match saved_stayon.as_deref() {
                Some(prev) if prev != "0" && prev.chars().all(|ch| ch.is_ascii_digit()) => {
                    format!(
                        "svc power stayon true; input keyevent 224; wm dismiss-keyguard; settings put global stay_on_while_plugged_in {}",
                        prev
                    )
                }
                _ if restore_stayon_after => {
                    "input keyevent 224; wm dismiss-keyguard; svc power stayon false".to_string()
                }
                _ => "svc power stayon true; input keyevent 224; wm dismiss-keyguard".to_string(),
            };
            c.args(["shell", &cmd]);
            let res = crate::storage::run_sync_command_with_timeout(
                &mut c,
                std::time::Duration::from_secs(6),
                false,
            );
            if restore_stayon_after {
                if matches!(res, Ok(ref o) if o.status.success()) {
                    clear_pending_stayon_cleanup(&ser);
                } else if let Some(prev) = saved_stayon {
                    SAVED_STAY_ON
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .entry(ser)
                        .or_insert(prev);
                }
            }
        };

        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_wake);
        } else {
            std::thread::spawn(run_wake);
        }
        Ok(())
    }

    /// Restores the user's pre-DTSync `stay_on_while_plugged_in` setting without sending `KEYCODE_SLEEP`.
    pub fn restore_stayon_only(&self, serial: &str) {
        let ser = self.resolve_screen_serial(serial);
        let saved_stayon = SAVED_STAY_ON
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser)
            .or_else(|| crate::adb::recovery::get_stay_on(&ser));
        let Some(prev) = saved_stayon else {
            return;
        };
        let adb_path = self.adb.adb_path.clone();
        let run_restore = move || {
            let mut c = std::process::Command::new(&adb_path);
            crate::adb::configure_adb_sync_cmd(&mut c, false);
            if crate::adb::verify_adb_before_spawn().is_err() {
                return;
            }
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            let cmd = if prev != "0" && prev.chars().all(|ch| ch.is_ascii_digit()) {
                format!("settings put global stay_on_while_plugged_in {}", prev)
            } else {
                "svc power stayon false".to_string()
            };
            c.args(["shell", &cmd]);
            let res = crate::storage::run_sync_command_with_timeout(
                &mut c,
                std::time::Duration::from_secs(6),
                false,
            );
            if matches!(res, Ok(ref o) if o.status.success()) {
                clear_pending_stayon_cleanup(&ser);
            } else {
                SAVED_STAY_ON
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry(ser)
                    .or_insert(prev);
            }
        };
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_restore);
        } else {
            std::thread::spawn(run_restore);
        }
    }

    fn prepare_power_off_task(&self, serial: &str) -> Option<impl FnOnce() + Send + 'static> {
        let ser = self.resolve_screen_serial(serial);
        let keeper_pid = self.take_screen_off_keeper_pid(&ser);
        let debounced = {
            let mgr_id = std::sync::Arc::as_ptr(&self.screen_off_pid) as usize;
            let key = (mgr_id, ser.clone());
            let mut last_map = LAST_POWER_OFF_TRIGGER
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            let now = std::time::Instant::now();
            if let Some(prev) = last_map.get(&key)
                && now.duration_since(*prev) < std::time::Duration::from_millis(1200)
            {
                true
            } else {
                last_map.insert(key, now);
                false
            }
        };
        if debounced {
            if let Some(pid) = keeper_pid {
                spawn_stop_headless_pids_gracefully(vec![pid], 250);
            }
            return None;
        }
        let expected_gen = current_power_off_gen(&ser);

        let saved_stayon = SAVED_STAY_ON
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser)
            .or_else(|| crate::adb::recovery::get_stay_on(&ser));
        let adb_path = self.adb.adb_path.clone();
        Some(move || {
            if let Some(pid) = keeper_pid {
                stop_headless_process_gracefully(pid, 250);
            }
            if current_power_off_gen(&ser) != expected_gen {
                if let Some(prev) = saved_stayon {
                    SAVED_STAY_ON
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .entry(ser)
                        .or_insert(prev);
                }
                return;
            }
            let mut c = std::process::Command::new(&adb_path);
            crate::adb::configure_adb_sync_cmd(&mut c, false);
            if crate::adb::verify_adb_before_spawn().is_err() {
                return;
            }
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            let restore_cmd = match saved_stayon.as_deref() {
                Some(prev) if prev != "0" && prev.chars().all(|ch| ch.is_ascii_digit()) => {
                    format!("settings put global stay_on_while_plugged_in {}; input keyevent 223", prev)
                }
                _ => "svc power stayon false; input keyevent 223".to_string(),
            };
            c.args(["shell", &restore_cmd]);
            let res = crate::storage::run_sync_command_with_timeout(
                &mut c,
                std::time::Duration::from_secs(6),
                false,
            );
            if matches!(res, Ok(ref o) if o.status.success()) {
                clear_pending_stayon_cleanup(&ser);
            } else if let Some(prev) = saved_stayon {
                SAVED_STAY_ON
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry(ser)
                    .or_insert(prev);
            }
        })
    }

    pub fn power_off_tablet(&self, serial: &str) -> Result<()> {
        let Some(run_sleep) = self.prepare_power_off_task(serial) else {
            return Ok(());
        };
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_sleep);
        } else {
            std::thread::spawn(run_sleep);
        }
        Ok(())
    }

    pub async fn power_off_tablet_async(&self, serial: &str) -> Result<()> {
        let Some(run_sleep) = self.prepare_power_off_task(serial) else {
            return Ok(());
        };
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
            let currently_off = self
                .mirror_screen_off_serials
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&ser);
            let s_alt = ser.clone();
            let triggered = tokio::task::spawn_blocking(move || {
                if currently_off {
                    crate::window::focus::send_alt_shift_o_to_mirror_for(&s_alt)
                } else {
                    crate::window::focus::send_alt_o_to_mirror_for(&s_alt)
                }
            })
            .await
            .unwrap_or(false);
            if triggered {
                let is_now_off = {
                    let mut set = self
                        .mirror_screen_off_serials
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    if currently_off {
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
            return Ok(currently_off);
        }

        // 2. Hors miroir : basculer via le gardien scrcpy headless (--turn-screen-off) par appareil
        let is_keeper_off = {
            let guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            guard.contains_key(&ser)
                || (guard.is_empty()
                    && self
                        .screen_off_pid
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .is_some())
        };
        let is_adb_off = self
            .adb_screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(&ser);

        if is_keeper_off || is_adb_off {
            let _ = self.turn_tablet_screen_on(&ser);
            Ok(false) // Écran rallumé
        } else {
            self.turn_tablet_screen_off(&ser).await.map(|_| true)
        }
    }
}
