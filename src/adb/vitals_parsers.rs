/// Parses raw `/sys/class/power_supply/battery/current_now` (in µA or mA depending on kernel) into milliamps.
pub fn parse_battery_current_ma(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val = trimmed.parse::<i64>().ok()?;
    let ma = if val.abs() > 25_000 { val / 1000 } else { val };
    Some(ma.clamp(-20_000, 20_000) as i32)
}

/// Fallback parser for SELinux-hardened Android 14-16 devices (e.g. Samsung One UI 7/8) where
/// `/sys/class/power_supply/battery/current_now` returns `Permission denied`. Reads `current now:` /
/// `current avg:` or the latest Samsung `ACTION_BATTERY_CHANGED ... current_avg:<uA>` entry in `dumpsys battery`.
pub fn parse_dumpsys_battery_current_ma(dumpsys_out: &str) -> Option<i32> {
    let mut latest_event_ma: Option<i32> = None;
    for line in dumpsys_out.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        for prefix in ["current now:", "current avg:", "current_now:", "current_avg:"] {
            if let Some(rest) = lower.strip_prefix(prefix)
                && let Some(ma) = parse_battery_current_ma(rest)
            {
                return Some(ma);
            }
        }
        if let Some(pos) = lower.find("current_avg:") {
            let after = &trimmed[pos + "current_avg:".len()..];
            let token = after.split([',', ' ', '\t']).next().unwrap_or("");
            if let Some(ma) = parse_battery_current_ma(token) {
                latest_event_ma = Some(ma);
            }
        }
    }
    latest_event_ma
}

pub fn parse_meminfo_mb(mem_out: &str) -> (u32, u32) {
    let mut avail_mb = 0u32;
    let mut total_mb = 0u32;
    for line in mem_out.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("MemAvailable:") {
            let num_str = val.trim().trim_end_matches("kB").trim();
            if let Ok(kb) = num_str.parse::<u64>() {
                avail_mb = (kb / 1024) as u32;
            }
        } else if let Some(val) = trimmed.strip_prefix("MemTotal:") {
            let num_str = val.trim().trim_end_matches("kB").trim();
            if let Ok(kb) = num_str.parse::<u64>() {
                total_mb = (kb / 1024) as u32;
            }
        }
    }
    (avail_mb, total_mb)
}

/// Parses `ps -A -o UID,NAME` / `ps -A` output for running Dofus Touch packages and their Android user IDs.
pub fn parse_running_dofus_processes(ps_output: &str) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in ps_output.lines() {
        let trimmed = line.trim();
        if !trimmed.contains("com.ankama.dofustouch") {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let raw_uid = parts[0];
        let android_user_id: u32 = if let Some(rest) = raw_uid.strip_prefix('u') {
            rest.split('_')
                .next()
                .and_then(|u| u.parse::<u32>().ok())
                .unwrap_or(0)
        } else if let Ok(numeric_uid) = raw_uid.parse::<u32>() {
            numeric_uid / 100_000
        } else {
            0
        };
        let Some(pkg) = parts
            .iter()
            .rev()
            .find(|tok| tok.starts_with("com.ankama.dofustouch"))
        else {
            continue;
        };
        let clean_pkg = pkg.split(':').next().unwrap_or(pkg).trim();
        if !clean_pkg.is_empty()
            && clean_pkg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            && seen.insert((android_user_id, clean_pkg.to_string()))
        {
            found.push((android_user_id, clean_pkg.to_string()));
        }
    }
    found
}

pub fn parse_sysfs_battery(raw: &str) -> Option<(Option<u8>, Option<f32>, bool)> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("SYSFS_BAT:")?;
    let mut parts = rest.splitn(3, ':');
    let cap_str = parts.next()?.trim();
    let temp_str = parts.next()?.trim();
    let status_str = parts.next().unwrap_or_default().trim();

    let pct = cap_str.parse::<u8>().ok().filter(|&v| v <= 100);
    // Reject missing/out-of-range percentage so dumpsys fallback still runs on corrupt sysfs capacity.
    pct?;

    let temp_c = temp_str.parse::<f32>().ok().and_then(|raw_temp| {
        let c = if raw_temp > 1000.0 {
            raw_temp / 1000.0
        } else {
            raw_temp / 10.0
        };
        if (10.0..80.0).contains(&c) {
            Some(c)
        } else {
            None
        }
    });

    let s_lower = status_str.to_ascii_lowercase();
    let is_charging = s_lower == "charging" || s_lower == "full";
    Some((pct, temp_c, is_charging))
}

pub fn parse_sysfs_battery_with_plugged(raw: &str) -> Option<(Option<u8>, Option<f32>, bool, bool)> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("SYSFS_BAT:")?;
    let mut parts = rest.splitn(4, ':');
    let cap_str = parts.next()?.trim();
    let temp_str = parts.next()?.trim();
    let status_str = parts.next().unwrap_or_default().trim();
    let plugged_str = parts.next().unwrap_or_default().trim();
    let reconstructed = format!("SYSFS_BAT:{}:{}:{}", cap_str, temp_str, status_str);
    let (pct, temp_c, is_charging) = parse_sysfs_battery(&reconstructed)?;
    let is_plugged = is_charging || plugged_str == "1";
    Some((pct, temp_c, is_charging, is_plugged))
}

/// Evaluates `(is_plugged_now, is_charging_now)` for Bypass Charging verification,
/// rejecting `"Discharging"` / `"Not charging"` sysfs strings and combining `dumpsys battery`
/// powered flags (`AC/USB/Wireless powered: true`) with explicit plugged sysfs states.
pub fn parse_bypass_charging_power_state(sysfs_status: &str, dumpsys_raw: &str) -> (bool, bool) {
    let status_lower = sysfs_status.trim().to_ascii_lowercase();
    let sysfs_not_unplugged =
        !status_lower.eq_ignore_ascii_case("discharging") && !status_lower.eq_ignore_ascii_case("not charging");
    let sysfs_explicit_plugged = status_lower == "charging" || status_lower == "full";
    let dumpsys_powered = dumpsys_raw.lines().any(|l| {
        let t = l.trim();
        t.eq_ignore_ascii_case("AC powered: true")
            || t.eq_ignore_ascii_case("USB powered: true")
            || t.eq_ignore_ascii_case("Wireless powered: true")
    });
    let is_plugged_now = dumpsys_powered || (sysfs_not_unplugged && sysfs_explicit_plugged);
    let is_charging_now = if status_lower == "charging" {
        true
    } else if status_lower == "discharging"
        || status_lower == "not charging"
        || status_lower == "full"
    {
        false
    } else {
        dumpsys_raw
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case("status: 2"))
    };
    (is_plugged_now, is_charging_now)
}

pub fn parse_battery_temperature(battery_output: &str) -> Option<f32> {
    for line in battery_output.lines() {
        let trimmed = line.trim();
        // Stop before the historical logs section to only parse current live state
        if trimmed.starts_with('[') {
            break;
        }
        if let Some(val) = trimmed.strip_prefix("temperature:")
            && let Ok(raw_temp) = val.trim().parse::<f32>()
        {
            let c = raw_temp / 10.0;
            if (10.0..80.0).contains(&c) {
                return Some(c);
            }
        }
    }
    None
}

pub fn parse_cpu_stat(stat_output: &str) -> Option<(u64, u64)> {
    for line in stat_output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("cpu ") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            // parts[0] is "cpu"
            // parts[1]=user, parts[2]=nice, parts[3]=system, parts[4]=idle
            // parts[5]=iowait, parts[6]=irq, parts[7]=softirq, parts[8]=steal
            if parts.len() >= 5 {
                let user: u64 = parts.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                let nice: u64 = parts.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
                let system: u64 = parts.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
                let idle: u64 = parts.get(4).and_then(|v| v.parse().ok()).unwrap_or(0);
                let iowait: u64 = parts.get(5).and_then(|v| v.parse().ok()).unwrap_or(0);
                let irq: u64 = parts.get(6).and_then(|v| v.parse().ok()).unwrap_or(0);
                let softirq: u64 = parts.get(7).and_then(|v| v.parse().ok()).unwrap_or(0);
                let steal: u64 = parts.get(8).and_then(|v| v.parse().ok()).unwrap_or(0);

                let total = user + nice + system + idle + iowait + irq + softirq + steal;
                let idle_all = idle + iowait;
                return Some((total, idle_all));
            }
        }
    }
    None
}

pub fn calculate_cpu_percent(prev: (u64, u64), current: (u64, u64)) -> u8 {
    let (prev_total, prev_idle) = prev;
    let (curr_total, curr_idle) = current;

    if curr_total <= prev_total {
        return 0;
    }
    let delta_total = curr_total - prev_total;
    let delta_idle = curr_idle.saturating_sub(prev_idle);
    if delta_total <= delta_idle {
        return 0;
    }
    let delta_busy = delta_total - delta_idle;
    (delta_busy as f64 / delta_total as f64 * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8
}

pub fn parse_gpu_busy(gpu_output: &str) -> Option<u8> {
    for line in gpu_output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Handle "81 %" or "81%"
        if let Some(pct_str) = trimmed.strip_suffix('%')
            && let Ok(val) = pct_str.trim().parse::<u8>()
        {
            return Some(val.min(100));
        }
        // Handle "81" alone
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() == 1 {
            if let Ok(val) = parts[0].parse::<u8>() {
                return Some(val.min(100));
            }
        } else if parts.len() == 2
            && let (Ok(busy), Ok(total)) = (parts[0].parse::<u64>(), parts[1].parse::<u64>())
            && total > 0
            && busy <= total
        {
            return Some(((busy as f64 / total as f64) * 100.0).round() as u8);
        }
    }
    None
}

pub fn parse_usb_speed(speed_output: &str) -> Option<String> {
    let lower = speed_output.to_lowercase();
    if lower.contains("super-speed-plus")
        || lower.contains("super-speed")
        || lower.contains("superspeed")
        || lower.contains("5000")
        || lower.contains("10000")
    {
        Some("USB 3.0".to_string())
    } else if lower.contains("high-speed") || lower.contains("highspeed") || lower.contains("480") {
        Some("USB 2.0".to_string())
    } else if lower.contains("full-speed") {
        Some("USB 1.1".to_string())
    } else {
        None
    }
}

pub fn detect_maximum_protect_value(
    sdk: Option<u32>,
    oneui: Option<u32>,
    default_val: Option<&str>,
) -> &'static str {
    // On One UI 7/8/9 (SDK >= 35, oneui >= 70000, or battery_protection_default_value == "3"),
    // Samsung swapped the Basic/Maximum enum values:
    // "1" = Maximum (80% OPTION), "2" = Adaptive, "3"/"4" = Basic (100% / recharge 95%).
    // On One UI 6.1 (SDK 34 without default_val == "3"), "3" = Maximum and "1" = Basic.
    // On One UI <= 6.0 (SDK <= 33), "1" = Protect battery (85%).
    if default_val.is_some_and(|v| v.trim() == "3")
        || oneui.is_some_and(|v| v >= 70000)
        || sdk.is_some_and(|v| v >= 35)
    {
        "1"
    } else if sdk == Some(34) {
        "3"
    } else {
        "1"
    }
}

pub fn battery_protection_target_value(sdk: Option<u32>) -> &'static str {
    detect_maximum_protect_value(sdk, None, None)
}

pub fn is_battery_protection_active_with_target(raw: &str, expected_max: &str) -> bool {
    raw.trim() == expected_max
}

pub fn is_battery_protection_active(raw: &str, sdk: Option<u32>) -> bool {
    let target = battery_protection_target_value(sdk);
    is_battery_protection_active_with_target(raw, target)
}

/// Checks whether Samsung's `dumpsys battery` [EventLogBuffer] shows that the just-applied
/// threshold was rejected because `tested_mode` is NOT the firmware's MaximumMode.
pub fn is_maximum_mode_rejected(dumpsys_out: &str, tested_mode: &str) -> bool {
    let mut in_event_buf = false;
    let mut last_event_line: Option<&str> = None;
    for line in dumpsys_out.lines() {
        let trimmed = line.trim();
        if trimmed == "[EventLogBuffer]" {
            in_event_buf = true;
            continue;
        }
        if in_event_buf {
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                break;
            }
            if !trimmed.is_empty() {
                last_event_line = Some(trimmed);
            }
        }
    }
    let marker = format!("when not MaximumMode:{}", tested_mode.trim());
    last_event_line.is_some_and(|line| line.contains(&marker))
}

pub fn sanitize_tablet_dnd_values(raw_zen: &str, raw_heads: &str) -> (String, String) {
    (
        super::super::recovery::validate_dnd_value(raw_zen, "0"),
        super::super::recovery::validate_dnd_value(raw_heads, "1"),
    )
}

pub fn build_tablet_dnd_restore_command(raw_zen: &str, raw_heads: &str) -> String {
    let (zen, heads) = sanitize_tablet_dnd_values(raw_zen, raw_heads);
    let dnd_arg = match zen.as_str() {
        "1" => "priority",
        "2" => "on",
        "3" => "alarms",
        _ => "off",
    };
    format!(
        "cmd notification set_dnd {} 2>/dev/null || settings put global zen_mode {} 2>/dev/null; settings put global heads_up_notifications_enabled {} 2>/dev/null; true",
        dnd_arg, zen, heads
    )
}
