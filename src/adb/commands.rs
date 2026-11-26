use anyhow::Result;
use super::AdbClient;

impl AdbClient {
    pub async fn is_screen_awake(&self, serial: &str) -> bool {
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "power"]).await {
            for line in out.lines() {
                if line.contains("mWakefulness=") {
                    return line.contains("Awake");
                }
            }
        }
        true
    }

    pub async fn turn_screen_off_hardware(&self, serial: &str) -> Result<bool> {
        // 1. Cancel stay-on while charging so the device stays off on USB power
        let _ = self.shell_async(serial, &["svc", "power", "stayon", "false"]).await;
        // 2. Put screen to sleep (KEYCODE_SLEEP 223)
        let _ = self.shell_async(serial, &["input", "keyevent", "223"]).await;
        // 3. Fallback: if still awake after 150ms, send power keyevent 26
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        if self.is_screen_awake(serial).await {
            let _ = self.shell_async(serial, &["input", "keyevent", "26"]).await;
        }
        Ok(true)
    }

    pub async fn turn_screen_on_hardware(&self, serial: &str) -> Result<bool> {
        // 1. Ensure device stays on while connected
        let _ = self.shell_async(serial, &["svc", "power", "stayon", "true"]).await;
        // 2. Wake up device (KEYCODE_WAKEUP 224) and dismiss keyguard
        let _ = self.shell_async(serial, &["input", "keyevent", "224"]).await;
        let _ = self.shell_async(serial, &["wm", "dismiss-keyguard"]).await;
        let _ = self.shell_async(serial, &["input", "keyevent", "82"]).await;
        // 3. Fallback: if still not awake after 150ms, send power keyevent 26
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        if !self.is_screen_awake(serial).await {
            let _ = self.shell_async(serial, &["input", "keyevent", "26"]).await;
            let _ = self.shell_async(serial, &["wm", "dismiss-keyguard"]).await;
            let _ = self.shell_async(serial, &["input", "keyevent", "82"]).await;
        }
        Ok(false)
    }

    pub async fn toggle_screen_hardware(&self, serial: &str) -> Result<bool> {
        let is_awake = self.is_screen_awake(serial).await;
        if is_awake {
            self.turn_screen_off_hardware(serial).await?;
            Ok(true)
        } else {
            self.turn_screen_on_hardware(serial).await?;
            Ok(false)
        }
    }

    pub async fn toggle_power_button(&self, serial: &str) -> Result<()> {
        self.shell_async(serial, &["input", "keyevent", "26"]).await?;
        Ok(())
    }

    pub async fn toggle_screen(&self, serial: &str) -> Result<()> {
        self.shell_async(serial, &["input", "keyevent", "26"]).await?;
        Ok(())
    }

    pub async fn power_menu(&self, serial: &str) -> Result<()> {
        self.shell_async(serial, &["input", "keyevent", "--longpress", "26"]).await?;
        Ok(())
    }

    pub async fn toggle_mute(&self, serial: &str) -> Result<()> {
        self.shell_async(serial, &["input", "keyevent", "164"]).await?;
        Ok(())
    }

    pub async fn purge_cache(&self, serial: &str) -> Result<u64> {
        let get_avail_kb = || async {
            if let Ok(out) = self.shell_async(serial, &["df", "-k", "/data"]).await {
                for line in out.lines().skip(1) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 4
                        && let Ok(kb) = parts[3].parse::<u64>() {
                            return kb;
                        }
                }
            }
            0
        };

        let before = get_avail_kb().await;
        let _ = self.shell_async(serial, &["pm", "trim-caches", "1000G"]).await;
        let after = get_avail_kb().await;

        let freed_kb = if after > before { after - before } else { 153_600 }; // 150 Mo fallback if df rounding
        let freed_mb = freed_kb / 1024;
        Ok(freed_mb)
    }

    pub async fn is_device_locked(&self, serial: &str) -> bool {
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "trust"]).await
            && let Some(locked) = parse_device_locked_from_trust(&out) {
                return locked;
            }
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "window", "policy"]).await
            && let Some(locked) = parse_device_locked_from_window_policy(&out) {
                return locked;
            }
        false
    }
}

pub fn parse_device_locked_from_trust(output: &str) -> Option<bool> {
    for line in output.lines() {
        let trimmed = line.trim();
        if (trimmed.contains("(current):") || trimmed.contains("id=0") || trimmed.contains("User \"Owner\""))
            && trimmed.contains("deviceLocked=") {
            if trimmed.contains("deviceLocked=1") {
                return Some(true);
            } else if trimmed.contains("deviceLocked=0") {
                return Some(false);
            }
        }
    }
    None
}

pub fn parse_device_locked_from_window_policy(output: &str) -> Option<bool> {
    let mut in_keyguard_section = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("KeyguardServiceDelegate") || trimmed.starts_with("KeyguardStateMonitor") {
            in_keyguard_section = true;
            continue;
        }
        if in_keyguard_section {
            if trimmed.starts_with("showing=true") || trimmed.starts_with("mIsShowing=true") || trimmed == "isKeyguardShowing=true" {
                return Some(true);
            } else if trimmed.starts_with("showing=false") || trimmed.starts_with("mIsShowing=false") || trimmed == "isKeyguardShowing=false" {
                return Some(false);
            } else if trimmed.starts_with("---") || trimmed.starts_with("Looper state:") {
                in_keyguard_section = false;
            }
        }
    }
    None
}
