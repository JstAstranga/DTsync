use anyhow::Result;
use super::AdbClient;

impl AdbClient {
    pub async fn is_screen_awake(&self, serial: &str) -> bool {
        if let Ok(out) = self
            .shell_async(serial, &["dumpsys power 2>/dev/null | grep -m1 mWakefulness= || true"])
            .await
        {
            for line in out.lines() {
                if line.contains("mWakefulness=") {
                    return line.contains("Awake");
                }
            }
        }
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
        let prior = super::recovery::get_stay_on(serial);
        let cmd = match prior.as_deref() {
            Some(p) if p != "0" && p.chars().all(|c| c.is_ascii_digit()) => {
                format!(
                    "settings put global stay_on_while_plugged_in {}; input keyevent 223",
                    p
                )
            }
            _ => "svc power stayon false; input keyevent 223".to_string(),
        };
        if let Ok(out) = self.shell_subprocess_async(serial, &[&cmd]).await
            && !super::shell_output_has_error(&out)
        {
            super::recovery::clear_stay_on(serial);
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        if self.is_screen_awake(serial).await {
            let _ = self.shell_async(serial, &["input", "keyevent", "26"]).await;
        }
        Ok(true)
    }

    pub async fn turn_screen_on_hardware(&self, serial: &str) -> Result<bool> {
        if super::recovery::get_stay_on(serial).is_none() {
            let prior = self
                .shell_async(
                    serial,
                    &["settings", "get", "global", "stay_on_while_plugged_in"],
                )
                .await
                .ok()
                .and_then(|out| super::recovery::validate_stay_on_value(&out))
                .unwrap_or_else(|| "0".to_string());
            super::recovery::record_stay_on(serial, &prior);
        }
        let _ = self
            .shell_async(
                serial,
                &["svc power stayon true; input keyevent 224; wm dismiss-keyguard; input keyevent 82"],
            )
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        if !self.is_screen_awake(serial).await {
            let _ = self
                .shell_async(serial, &["input keyevent 26; wm dismiss-keyguard; input keyevent 82"])
                .await;
        }
        Ok(false)
    }

    pub async fn toggle_power_button(&self, serial: &str) -> Result<()> {
        self.shell_checked_async(serial, &["input", "keyevent", "26"]).await?;
        Ok(())
    }

    pub async fn toggle_mute(&self, serial: &str) -> Result<()> {
        let currently_muted = self.is_media_muted(serial).await.unwrap_or(false);
        let _ = self.set_media_muted(serial, !currently_muted).await?;
        Ok(())
    }

    pub async fn get_media_mute_state(&self, serial: &str) -> Option<(bool, Option<u32>)> {
        // Filter STREAM_MUSIC directly on-device (~10 lines instead of 100+ KB full AudioService dump)
        if let Ok(out) = self
            .shell_async(
                serial,
                &["dumpsys audio 2>/dev/null | grep -A 10 -m 1 'STREAM_MUSIC' || true"],
            )
            .await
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
                if self.shell_checked_async(serial, &["input", "keyevent", "164"]).await.is_ok() {
                    cmd_ok = true;
                }
                let after = self.get_media_mute_state(serial).await;
                let is_now_muted = after.is_some_and(|(m, v)| is_music_muted_state(m, v));
                if !is_now_muted
                    && self
                        .shell_checked_async(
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
            && self.shell_checked_async(serial, &["input", "keyevent", "164"]).await.is_ok()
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
                .shell_checked_async(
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
            && self.shell_checked_async(serial, &["input", "keyevent", "164"]).await.is_ok()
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
        let cache_dir = crate::storage::dtsync_config_path("cache", false);
        let _ = purge_expired_almanax_cache_in(
            &cache_dir,
            std::time::Duration::from_secs(14 * 86_400),
        );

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
        self.shell_checked_async(serial, &["pm", "trim-caches", "1000G"]).await?;
        let after = get_avail_kb().await;

        Ok(compute_freed_cache_mb(before, after))
    }

    pub async fn is_device_locked(&self, serial: &str) -> bool {
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "trust"]).await
            && let Some(locked) = parse_device_locked_from_trust(&out)
        {
            return locked;
        }
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "window", "policy"]).await
            && let Some(locked) = parse_device_locked_from_window_policy(&out)
        {
            return locked;
        }
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "window"]).await
            && let Some(locked) = parse_device_locked_from_window_dump(&out)
        {
            return locked;
        }
        false
    }
}

pub fn compute_freed_cache_mb(before_kb: u64, after_kb: u64) -> u64 {
    after_kb.saturating_sub(before_kb) / 1024
}

/// Removes local `almanax_*.json` cache files older than `max_age`. Returns count removed.
pub fn purge_expired_almanax_cache_in(
    cache_dir: &std::path::Path,
    max_age: std::time::Duration,
) -> usize {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return 0;
    };
    let now = std::time::SystemTime::now();
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with("almanax_") || !name.ends_with(".json") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if let Ok(modified) = meta.modified()
            && let Ok(age) = now.duration_since(modified)
            && age > max_age
            && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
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
    let mut in_current_user = false;
    let mut saw_user_block = false;
    for line in output.lines() {
        let trimmed = line.trim();
        let is_user_header =
            trimmed.starts_with("User ") || trimmed.contains("(current)") || trimmed.contains("id=0");
        if is_user_header {
            saw_user_block = true;
            in_current_user =
                trimmed.contains("(current)") || trimmed.contains("id=0") || trimmed.contains("User \"Owner\"");
        }

        if (in_current_user || !saw_user_block) && trimmed.contains("deviceLocked=") {
            if trimmed.contains("deviceLocked=1") || trimmed.contains("deviceLocked=true") {
                return Some(true);
            }
            if trimmed.contains("deviceLocked=0") || trimmed.contains("deviceLocked=false") {
                return Some(false);
            }
        }
    }
    None
}

fn match_keyguard_bool_line(trimmed: &str) -> Option<bool> {
    for true_tok in [
        "showing=true",
        "mIsShowing=true",
        "isKeyguardShowing=true",
        "mShowing=true",
        "mKeyguardShowing=true",
        "mDreamingLockscreen=true",
        "isKeyguardLocked=true",
    ] {
        if trimmed.contains(true_tok) {
            return Some(true);
        }
    }
    for false_tok in [
        "showing=false",
        "mIsShowing=false",
        "isKeyguardShowing=false",
        "mShowing=false",
        "mKeyguardShowing=false",
    ] {
        if trimmed.contains(false_tok) {
            return Some(false);
        }
    }
    None
}

pub fn parse_device_locked_from_window_policy(output: &str) -> Option<bool> {
    let mut in_keyguard_section = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("KeyguardServiceDelegate")
            || trimmed.starts_with("KeyguardStateMonitor")
            || trimmed.starts_with("KeyguardController")
            || trimmed.starts_with("DisplayPolicy")
        {
            in_keyguard_section = true;
            continue;
        }
        if in_keyguard_section {
            if let Some(locked) = match_keyguard_bool_line(trimmed) {
                return Some(locked);
            }
            if trimmed.starts_with("---") || trimmed.starts_with("Looper state:") {
                in_keyguard_section = false;
            }
        }
    }
    None
}

pub fn parse_device_locked_from_window_dump(output: &str) -> Option<bool> {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.contains("mDreamingLockscreen=true")
            || trimmed.contains("mKeyguardShowing=true")
            || trimmed.contains("isKeyguardShowing=true")
            || trimmed.contains("isKeyguardLocked=true")
        {
            return Some(true);
        }
    }
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.contains("mDreamingLockscreen=false") && trimmed.contains("mShowing=false") {
            return Some(false);
        }
        if trimmed.contains("mKeyguardShowing=false") || trimmed.contains("isKeyguardShowing=false") {
            return Some(false);
        }
    }
    None
}
