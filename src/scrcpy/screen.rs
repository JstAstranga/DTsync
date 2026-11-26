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
    pub async fn start_tablet_screen_off(&self, serial: &str) -> Result<()> {
        self.turn_tablet_screen_off(serial).await
    }

    pub async fn turn_tablet_screen_off(&self, serial: &str) -> Result<()> {
        {
            let guard = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
            if guard.is_some() {
                return Ok(()); // Already off
            }
        }

        // If mirror is active, check if screen is currently ON; if so, send Alt+o to turn it off
        if self.is_mirror_active() {
            let mut screen_off = self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner());
            if !*screen_off
                && crate::window::focus::send_alt_o_to_mirror() {
                    *screen_off = true;
                }
            return Ok(());
        }

        let ser = if serial.is_empty() {
            self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
        } else {
            serial.to_string()
        };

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
        *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = false;
        let mut guard = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(pid) = guard.take()
            && pid > 1 {
                kill_process_by_pid(pid);
            }

        // If mirror is active, ensure Alt+o is triggered if screen is currently off
        if self.is_mirror_active() {
            let mut screen_off = self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner());
            if *screen_off {
                let _ = crate::window::focus::send_alt_o_to_mirror();
                *screen_off = false;
            }
        }

        // Wake up device gently and dismiss keyguard
        let adb_path = self.adb.adb_path.clone();
        let ser = if serial.is_empty() {
            self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
        } else {
            serial.to_string()
        };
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

        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                run_wake();
            });
        } else {
            std::thread::spawn(run_wake);
        }
        Ok(())
    }

    pub fn power_off_tablet(&self, serial: &str) -> Result<()> {
        let mut guard = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(pid) = guard.take()
            && pid > 1 {
                kill_process_by_pid(pid);
            }
        let adb_path = self.adb.adb_path.clone();
        let ser = if serial.is_empty() {
            self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
        } else {
            serial.to_string()
        };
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
            // 1. Cancel stay-awake so device does not stay lit while plugged in
            // 2. Put screen to sleep (KEYCODE_SLEEP 223 - if already asleep, does nothing; if awake, turns screen off)
            let _ = c.args(["shell", "svc power stayon false && input keyevent 223"]).output();
        };

        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                run_sleep();
            });
        } else {
            std::thread::spawn(run_sleep);
        }
        Ok(())
    }

    pub fn is_tablet_screen_off(&self) -> bool {
        if self.is_mirror_active() {
            return *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner());
        }
        self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).is_some()
            || *self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub async fn toggle_tablet_screen(&self, serial: &str) -> Result<bool> {
        // 1. Si le miroir tablette est actif, basculer directement l'écran physique via Alt+o scrcpy natif
        if self.is_mirror_active() {
            let triggered = crate::window::focus::send_alt_o_to_mirror();
            if triggered {
                let mut screen_off = self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner());
                *screen_off = !*screen_off;
                return Ok(*screen_off);
            }
        }

        // 2. Hors miroir : basculer via le gardien scrcpy headless (--turn-screen-off) ou état ADB
        let had_pid = {
            let mut guard = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner());
            guard.take()
        };
        let was_adb_off = {
            let mut adb_off = self.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner());
            let prev = *adb_off;
            *adb_off = false;
            prev
        };

        if had_pid.is_some() || was_adb_off {
            if let Some(pid) = had_pid
                && pid > 1 {
                    kill_process_by_pid(pid);
                }
            let _ = self.turn_tablet_screen_on(serial);
            Ok(false) // Écran rallumé
        } else {
            let ser = if serial.is_empty() {
                self.default_serial.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
            } else {
                serial.to_string()
            };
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
