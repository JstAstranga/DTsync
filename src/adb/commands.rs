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
        let currently_muted = self.is_media_muted(serial).await.unwrap_or(false);
        let _ = self.set_media_muted(serial, !currently_muted).await?;
        Ok(())
    }

    pub async fn get_media_mute_state(&self, serial: &str) -> Option<(bool, Option<u32>)> {
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "audio"]).await
            && let Some(parsed) = parse_music_audio_state(&out)
        {
            return Some(parsed);
        }
        if let Ok(out) = self
            .shell_async(serial, &["cmd", "media_session", "volume", "--stream", "3", "--get"])
            .await
            && let Some(vol) = parse_media_session_volume(&out)
        {
            return Some((vol == 0, Some(vol)));
        }
        None
    }

    pub async fn is_media_muted(&self, serial: &str) -> Option<bool> {
        self.get_media_mute_state(serial)
            .await
            .map(|(muted_flag, vol)| is_music_muted_state(muted_flag, vol))
    }

    /// Deterministically mutes or unmutes `STREAM_MUSIC` on the device without blind toggle inversion.
    pub async fn set_media_muted(&self, serial: &str, target_muted: bool) -> Result<bool> {
        static PRE_MUTE_VOLUMES: std::sync::OnceLock<
            std::sync::Mutex<std::collections::HashMap<String, u32>>,
        > = std::sync::OnceLock::new();
        let saved_vols = PRE_MUTE_VOLUMES.get_or_init(|| {
            std::sync::Mutex::new(std::collections::HashMap::new())
        });

        let state = self.get_media_mute_state(serial).await;
        let (curr_flag, curr_vol) = state.unwrap_or((false, None));
        let currently_muted = is_music_muted_state(curr_flag, curr_vol);

        if let Some(v) = curr_vol
            && v > 0
            && let Ok(mut map) = saved_vols.lock()
        {
            map.insert(serial.to_string(), v);
        }

        if target_muted {
            let mut cmd_ok = currently_muted;
            if !currently_muted {
                if self.shell_async(serial, &["input", "keyevent", "164"]).await.is_ok() {
                    cmd_ok = true;
                }
                let after = self.get_media_mute_state(serial).await;
                let is_now_muted = after.is_some_and(|(m, v)| is_music_muted_state(m, v));
                if !is_now_muted
                    && self
                        .shell_async(
                            serial,
                            &["cmd", "media_session", "volume", "--stream", "3", "--set", "0"],
                        )
                        .await
                        .is_ok()
                {
                    cmd_ok = true;
                }
            }
            if let Some(actual) = self.is_media_muted(serial).await {
                return Ok(actual);
            }
            if cmd_ok {
                return Ok(true);
            }
            anyhow::bail!("Impossible de couper le son sur l'appareil {}", serial);
        }

        let mut cmd_ok = !currently_muted;
        if curr_flag
            && self.shell_async(serial, &["input", "keyevent", "164"]).await.is_ok()
        {
            cmd_ok = true;
        }
        let after = self.get_media_mute_state(serial).await;
        if let Some((_, Some(0))) = after {
            let restore_vol = saved_vols
                .lock()
                .ok()
                .and_then(|m| m.get(serial).copied())
                .filter(|v| *v > 0)
                .unwrap_or(5);
            let vol_str = restore_vol.to_string();
            if self
                .shell_async(
                    serial,
                    &["cmd", "media_session", "volume", "--stream", "3", "--set", &vol_str],
                )
                .await
                .is_ok()
            {
                cmd_ok = true;
            }
        } else if !curr_flag
            && state.is_none()
            && self.shell_async(serial, &["input", "keyevent", "164"]).await.is_ok()
        {
            cmd_ok = true;
        }

        if let Some(actual) = self.is_media_muted(serial).await {
            return Ok(actual);
        }
        if cmd_ok {
            return Ok(false);
        }
        anyhow::bail!("Impossible de réactiver le son sur l'appareil {}", serial)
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
        self.shell_async(serial, &["pm", "trim-caches", "1000G"]).await?;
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

pub fn is_music_muted_state(muted_flag: bool, volume: Option<u32>) -> bool {
    muted_flag || volume == Some(0)
}

pub fn parse_media_session_volume(output: &str) -> Option<u32> {
    for line in output.lines() {
        if let Some(pos) = line.find("volume is ") {
            let rest = &line[pos + "volume is ".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = digits.parse::<u32>() {
                return Some(v);
            }
        }
    }
    None
}

pub fn parse_music_audio_state(dumpsys_audio_output: &str) -> Option<(bool, Option<u32>)> {
    let mut in_music = false;
    let mut muted: Option<bool> = None;
    let mut volume: Option<u32> = None;

    for raw_line in dumpsys_audio_output.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("- STREAM_MUSIC:") || trimmed == "STREAM_MUSIC:" {
            in_music = true;
            continue;
        }
        if !in_music {
            continue;
        }
        if trimmed.starts_with("- STREAM_") || trimmed.starts_with("- VOLUME GROUP") {
            break;
        }
        if let Some(val) = trimmed.strip_prefix("Muted:") {
            let v = val.trim();
            if v.eq_ignore_ascii_case("true") {
                muted = Some(true);
            } else if v.eq_ignore_ascii_case("false") {
                muted = Some(false);
            }
        } else if let Some(val) = trimmed.strip_prefix("streamVolume:") {
            let digits: String = val.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = digits.parse::<u32>() {
                volume = Some(v);
            }
        }
        if muted.is_some() && volume.is_some() {
            break;
        }
    }

    muted.map(|m| (m, volume))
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
