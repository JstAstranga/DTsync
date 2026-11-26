use anyhow::Result;

use super::process::kill_process_by_pid;
use super::ScrcpyManager;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn screen_off_port_for_serial(serial: &str) -> u16 {
    if serial.is_empty() {
        return 27197;
    }
    let mut hash: u32 = 0;
    for b in serial.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(b as u32);
    }
    27197 + (hash % 40) as u16
}

fn spawn_child_reaper(mut child: std::process::Child) {
    let _ = std::thread::Builder::new()
        .name("dtsync-scrcpy-screen-reaper".to_string())
        .spawn(move || {
            let _ = child.wait();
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

    pub async fn start_tablet_screen_off(&self, serial: &str) -> Result<()> {
        self.turn_tablet_screen_off(serial).await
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
            if !already_off
                && tokio::task::spawn_blocking(crate::window::focus::send_alt_o_to_mirror)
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
        for arg in super::builder::build_screen_off_args_with_port(&ser, screen_off_port_for_serial(&ser)) {
            cmd.arg(arg);
        }
        cmd.env("ADB", self.adb.absolute_adb_path());
        cmd.stdin(std::process::Stdio::null());
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::null());

        match cmd.spawn() {
            Ok(child) => {
                let pid = child.id();
                self.screen_off_serials
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(ser.clone(), pid);
                self.adb_screen_off_serials
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(ser);
                *self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()) = Some(pid);
                *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = true;
                self.assign_to_job(pid);
                spawn_child_reaper(child);
                Ok(())
            }
            Err(e) => {
                anyhow::bail!("Échec extinction écran scrcpy: {}", e);
            }
        }
    }

    pub fn turn_tablet_screen_on(&self, serial: &str) -> Result<()> {
        let ser = self.resolve_screen_serial(serial);
        let removed_pid = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);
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

        let legacy_pid = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(pid) = removed_pid.or(legacy_pid)
            && pid > 1
        {
            kill_process_by_pid(pid);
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
                if tokio::runtime::Handle::try_current().is_ok() {
                    tokio::task::spawn_blocking(crate::window::focus::send_alt_o_to_mirror);
                } else {
                    let _ = crate::window::focus::send_alt_o_to_mirror();
                }
            }
        }

        // Wake up device gently and dismiss keyguard off async workers
        let adb_path = self.adb.adb_path.clone();
        let run_wake = move || {
            let mut c = std::process::Command::new(&adb_path);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(CREATE_NO_WINDOW);
            }
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            let _ = c.args(["shell", "input keyevent 224 && wm dismiss-keyguard"]).output();
        };

        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_wake);
        } else {
            std::thread::spawn(run_wake);
        }
        Ok(())
    }

    pub fn power_off_tablet(&self, serial: &str) -> Result<()> {
        let ser = self.resolve_screen_serial(serial);
        let removed_pid = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&ser);
        let legacy_pid = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(pid) = removed_pid.or(legacy_pid)
            && pid > 1
        {
            kill_process_by_pid(pid);
        }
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

        let adb_path = self.adb.adb_path.clone();
        let run_sleep = move || {
            let mut c = std::process::Command::new(&adb_path);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(CREATE_NO_WINDOW);
            }
            if !ser.is_empty() {
                c.args(["-s", &ser]);
            }
            let _ = c.args(["shell", "svc power stayon false && input keyevent 223"]).output();
        };

        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::spawn_blocking(run_sleep);
        } else {
            std::thread::spawn(run_sleep);
        }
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
            let triggered = tokio::task::spawn_blocking(crate::window::focus::send_alt_o_to_mirror)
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
                kill_process_by_pid(pid);
            }
            let _ = self.turn_tablet_screen_on(&ser);
            Ok(false) // Écran rallumé
        } else {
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
            for arg in super::builder::build_screen_off_args_with_port(&ser, screen_off_port_for_serial(&ser)) {
                cmd.arg(arg);
            }
            cmd.env("ADB", self.adb.absolute_adb_path());
            cmd.stdin(std::process::Stdio::null());
            cmd.stdout(std::process::Stdio::null());
            cmd.stderr(std::process::Stdio::null());

            match cmd.spawn() {
                Ok(child) => {
                    let pid = child.id();
                    self.screen_off_serials
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(ser.clone(), pid);
                    self.adb_screen_off_serials
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(ser);
                    *self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()) = Some(pid);
                    *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = true;
                    self.assign_to_job(pid);
                    spawn_child_reaper(child);
                    Ok(true) // Écran éteint
                }
                Err(e) => {
                    anyhow::bail!("Échec bascule écran scrcpy: {}", e);
                }
            }
        }
    }
}
