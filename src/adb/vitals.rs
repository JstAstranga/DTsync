use anyhow::Result;
use std::collections::HashMap;
use std::sync::Mutex;
use super::{AdbClient, DeviceVitals};

static LAST_CPU_STAT: Mutex<Option<HashMap<String, (u64, u64)>>> = Mutex::new(None);
static WIFI_BAND_CACHE: Mutex<Option<HashMap<String, (std::time::Instant, String)>>> = Mutex::new(None);
static WIFI_LATENCY_CACHE: Mutex<Option<HashMap<String, (std::time::Instant, u32)>>> = Mutex::new(None);

#[derive(Clone, Debug)]
struct CachedStaticVitals {
    fetched_at: std::time::Instant,
    sdk: Option<u32>,
    target_protect_val: &'static str,
    is_battery_protected_80: bool,
    usb_speed: Option<String>,
}

static VITALS_STATIC_CACHE: Mutex<Option<HashMap<String, CachedStaticVitals>>> = Mutex::new(None);
static LEARNED_MAX_PROTECT_VALUE: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
static LEARNED_PREV_PROTECT_MODE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub fn invalidate_vitals_cache(serial: &str) {
    if let Ok(mut g) = VITALS_STATIC_CACHE.lock()
        && let Some(ref mut map) = *g
    {
        map.remove(serial);
    }
    if let Ok(mut g) = WIFI_LATENCY_CACHE.lock()
        && let Some(ref mut map) = *g
    {
        map.remove(serial);
    }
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

pub fn parse_battery_temperature(battery_output: &str) -> Option<f32> {
    for line in battery_output.lines() {
        let trimmed = line.trim();
        // Stop before the historical logs section to only parse current live state
        if trimmed.starts_with('[') {
            break;
        }
        if let Some(val) = trimmed.strip_prefix("temperature:")
            && let Ok(raw_temp) = val.trim().parse::<f32>() {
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
    (delta_busy as f64 / delta_total as f64 * 100.0).round().clamp(0.0, 100.0) as u8
}

pub fn parse_gpu_busy(gpu_output: &str) -> Option<u8> {
    for line in gpu_output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Handle "81 %" or "81%"
        if let Some(pct_str) = trimmed.strip_suffix('%')
            && let Ok(val) = pct_str.trim().parse::<u8>() {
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
            && total > 0 && busy <= total {
                return Some(((busy as f64 / total as f64) * 100.0).round() as u8);
        }
    }
    None
}

pub fn parse_usb_speed(speed_output: &str) -> Option<String> {
    let lower = speed_output.to_lowercase();
    if lower.contains("super-speed-plus") || lower.contains("super-speed") || lower.contains("superspeed") || lower.contains("5000") || lower.contains("10000") {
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

fn learned_max_protect_for(serial: &str) -> Option<&'static str> {
    LEARNED_MAX_PROTECT_VALUE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .and_then(|m| m.get(serial).copied())
}

fn record_learned_max_protect(serial: &str, val: &'static str) {
    let mut guard = LEARNED_MAX_PROTECT_VALUE
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    guard
        .get_or_insert_with(HashMap::new)
        .insert(serial.to_string(), val);
}

impl AdbClient {
    pub async fn get_vitals(&self, serial: &str) -> DeviceVitals {
        let mut vitals = DeviceVitals::disconnected();

        let t0 = std::time::Instant::now();
        let cached_static = {
            let guard = VITALS_STATIC_CACHE.lock().unwrap_or_else(|p| p.into_inner());
            guard
                .as_ref()
                .and_then(|m| m.get(serial))
                .filter(|c| c.fetched_at.elapsed().as_secs() < 20)
                .cloned()
        };

        // Single batched ADB shell: fast sysfs battery with dumpsys battery fallback + 20s TTL for static props
        let mut batch_cmd = String::from(
            "BAT_CAP=$(cat /sys/class/power_supply/battery/capacity 2>/dev/null); \
             BAT_TEMP=$(cat /sys/class/power_supply/battery/temp 2>/dev/null); \
             BAT_STAT=$(cat /sys/class/power_supply/battery/status 2>/dev/null); \
             AC_ON=$(cat /sys/class/power_supply/ac/online 2>/dev/null); \
             USB_ON=$(cat /sys/class/power_supply/usb/online 2>/dev/null); \
             PLUGGED=0; if [ \"$AC_ON\" = \"1\" ] || [ \"$USB_ON\" = \"1\" ]; then PLUGGED=1; fi; \
             if [ -n \"$BAT_CAP\" ] && [ -n \"$BAT_TEMP\" ]; then \
               echo \"SYSFS_BAT:$BAT_CAP:$BAT_TEMP:$BAT_STAT:$PLUGGED\"; \
             else \
               dumpsys battery 2>/dev/null; \
             fi; \
             echo '===DTSYNC_V==='; grep -m1 '^MemAvailable:' /proc/meminfo 2>/dev/null; \
             echo '===DTSYNC_V==='; head -n1 /proc/stat 2>/dev/null; \
             echo '===DTSYNC_V==='; cat /sys/kernel/gpu/gpu_busy 2>/dev/null || cat /sys/class/kgsl/kgsl-3d0/gpu_busy_percentage 2>/dev/null || cat /sys/devices/platform/*.mali*/utilization 2>/dev/null || cat /sys/module/ged/parameters/gpu_busy 2>/dev/null",
        );
        if cached_static.is_none() {
            batch_cmd.push_str(
                "; echo '===DTSYNC_V==='; settings get global protect_battery 2>/dev/null; \
                 echo '===DTSYNC_V==='; getprop ro.build.version.sdk 2>/dev/null; \
                 echo '===DTSYNC_V==='; cat /sys/class/android_usb/android0/speed 2>/dev/null; \
                 echo '===DTSYNC_V==='; getprop ro.build.version.oneui 2>/dev/null; \
                 echo '===DTSYNC_V==='; settings get global battery_protection_default_value 2>/dev/null",
            );
        }
        batch_cmd.push_str("; true");

        let batch_res = self.shell_async(serial, &[&batch_cmd]).await;
        let batch_ok = batch_res.is_ok();
        let batch_out = batch_res.unwrap_or_default();
        let sections: Vec<&str> = batch_out.split("===DTSYNC_V===").collect();
        let bat_res: Result<String> = if batch_ok {
            Ok(sections.first().copied().unwrap_or_default().to_string())
        } else {
            Err(anyhow::anyhow!("batch_cmd failed"))
        };
        let mem_res: Result<String> = if batch_ok {
            Ok(sections.get(1).copied().unwrap_or_default().to_string())
        } else {
            Err(anyhow::anyhow!("batch_cmd failed"))
        };
        let stat_res: Result<String> = if batch_ok {
            Ok(sections.get(2).copied().unwrap_or_default().to_string())
        } else {
            Err(anyhow::anyhow!("batch_cmd failed"))
        };
        let gpu_res: Result<String> = if batch_ok {
            Ok(sections.get(3).copied().unwrap_or_default().to_string())
        } else {
            Err(anyhow::anyhow!("batch_cmd failed"))
        };
        let (sdk_opt, is_protected_80, usb_speed_opt) = if let Some(ref c) = cached_static {
            let _ = c.target_protect_val;
            (c.sdk, c.is_battery_protected_80, c.usb_speed.clone())
        } else {
            let prot_raw = sections.get(4).copied().unwrap_or_default();
            let sdk = sections.get(5).and_then(|s| s.trim().parse::<u32>().ok());
            let usb_spd = parse_usb_speed(sections.get(6).copied().unwrap_or_default());
            let oneui = sections.get(7).and_then(|s| s.trim().parse::<u32>().ok());
            let def_val = sections.get(8).copied();
            let target_val = learned_max_protect_for(serial)
                .unwrap_or_else(|| detect_maximum_protect_value(sdk, oneui, def_val));
            let protected = is_battery_protection_active_with_target(prot_raw, target_val);
            if batch_ok && !batch_out.is_empty() {
                let mut guard = VITALS_STATIC_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                guard.get_or_insert_with(HashMap::new).insert(
                    serial.to_string(),
                    CachedStaticVitals {
                        fetched_at: std::time::Instant::now(),
                        sdk,
                        target_protect_val: target_val,
                        is_battery_protected_80: protected,
                        usb_speed: usb_spd.clone(),
                    },
                );
            }
            (sdk, protected, usb_spd)
        };
        let _ = sdk_opt;

        if !batch_ok {
            return vitals;
        }

        let is_wifi = serial.contains('.') || serial.contains(':');
        let mut conn_label = if is_wifi { "Wi-Fi".to_string() } else { "USB".to_string() };

        if is_wifi {
            let cached_lat = {
                let guard = WIFI_LATENCY_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                guard
                    .as_ref()
                    .and_then(|m| m.get(serial))
                    .and_then(|(ts, ms)| if ts.elapsed().as_secs() < 10 { Some(*ms) } else { None })
            };
            if let Some(ms) = cached_lat {
                vitals.latency_ms = Some(ms);
            } else {
                let measured_ms = (t0.elapsed().as_millis() as u32).clamp(1, 999);
                vitals.latency_ms = Some(measured_ms);
                let mut guard = WIFI_LATENCY_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                guard
                    .get_or_insert_with(HashMap::new)
                    .insert(serial.to_string(), (std::time::Instant::now(), measured_ms));
            }

            let cached_band = {
                let guard = WIFI_BAND_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                guard
                    .as_ref()
                    .and_then(|m| m.get(serial))
                    .and_then(|(ts, band)| {
                        if ts.elapsed().as_secs() < 120 {
                            Some(band.clone())
                        } else {
                            None
                        }
                    })
            };
            if let Some(band) = cached_band {
                conn_label = band;
            } else if let Ok(wifi_out) = self
                .shell_async(serial, &["dumpsys wifi | grep -m1 'Frequency:'"])
                .await
                && let Some(pos) = wifi_out.find("Frequency: ")
            {
                let sub = &wifi_out[pos + 11..];
                if let Some(end) = sub.find("MHz")
                    && let Ok(freq) = sub[..end].trim().parse::<u32>()
                {
                    if freq >= 4900 {
                        conn_label = "Wi-Fi 5GHz".to_string();
                    } else if freq >= 2400 {
                        conn_label = "Wi-Fi 2.4GHz".to_string();
                    }
                    let mut guard = WIFI_BAND_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                    guard
                        .get_or_insert_with(HashMap::new)
                        .insert(serial.to_string(), (std::time::Instant::now(), conn_label.clone()));
                }
            }
        } else {
            // Over physical USB cable: ultra-low round-trip latency & real negotiated USB speed
            vitals.latency_ms = Some(3);
            vitals.is_plugged = true;
            vitals.usb_speed = usb_speed_opt.or_else(|| Some("USB".to_string()));
        }
        vitals.connection_type = Some(conn_label);

        // 1. Battery section (sysfs fast-path with dumpsys battery fallback)
        if let Ok(battery_out) = bat_res {
            if let Some((pct, temp_opt, charging, plugged)) = parse_sysfs_battery_with_plugged(&battery_out) {
                vitals.battery_percent = pct;
                vitals.is_charging = charging;
                vitals.is_plugged = vitals.is_plugged || plugged;
                if let Some(temp) = temp_opt {
                    vitals.temperature_c = Some(temp);
                    vitals.thermal_status = format!("{:.1}°C", temp);
                }
            } else {
                for line in battery_out.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with('[') {
                        break;
                    }
                    if let Some(val) = trimmed.strip_prefix("level:") {
                        if let Ok(pct) = val.trim().parse::<u8>() {
                            vitals.battery_percent = Some(pct);
                        }
                    } else if let Some(val) = trimmed.strip_prefix("status:") {
                        let s = val.trim();
                        // 2 = Charging, 4 = Not charging (e.g. Bypass 80% or paused), 5 = Full
                        vitals.is_charging = s == "2" || s == "5";
                    } else if trimmed == "AC powered: true" || trimmed == "USB powered: true" || trimmed == "Wireless powered: true" {
                        vitals.is_plugged = true;
                    }
                }

                if let Some(temp) = parse_battery_temperature(&battery_out) {
                    vitals.temperature_c = Some(temp);
                    vitals.thermal_status = format!("{:.1}°C", temp);
                }
            }
        }

        // 2. Memory section (Accurate MemAvailable)
        if let Ok(mem_out) = mem_res {
            for line in mem_out.lines() {
                if let Some(val) = line.trim().strip_prefix("MemAvailable:") {
                    let num_str = val.trim().trim_end_matches("kB").trim();
                    if let Ok(kb) = num_str.parse::<u64>() {
                        vitals.free_ram_gb = Some(format!("{:.1} Go", (kb as f64) / 1024.0 / 1024.0));
                        break;
                    }
                }
            }
        }

        // 3. CPU section (/proc/stat differential calculation; cold start seeds baseline for tick 2 without blocking sleep)
        if let Ok(stat_out) = stat_res
            && let Some(curr_cpu) = parse_cpu_stat(&stat_out)
        {
            let prev_opt = {
                let mut guard = LAST_CPU_STAT.lock().unwrap_or_else(|p| p.into_inner());
                let map = guard.get_or_insert_with(HashMap::new);
                map.insert(serial.to_string(), curr_cpu)
            };
            if let Some(prev_cpu) = prev_opt {
                vitals.cpu_load_percent = Some(calculate_cpu_percent(prev_cpu, curr_cpu));
            }
        }

        // 4. GPU section (/sys/kernel/gpu/gpu_busy or Qualcomm kgsl — already fetched in batch_cmd)
        if let Ok(raw) = gpu_res
            && !raw.trim().is_empty()
        {
            vitals.gpu_load_percent = parse_gpu_busy(&raw);
        }

        // 5. Samsung Battery Protection 80% (cached 20s TTL)
        vitals.is_battery_protected_80 = is_protected_80;

        vitals.is_layout_persistence_enabled = Some(crate::window::placement::is_layout_persistence_enabled());

        vitals
    }

    async fn read_battery_protection_profile(
        &self,
        serial: &str,
    ) -> (String, Option<u32>, &'static str, String, String) {
        let cmd = "getprop ro.product.manufacturer 2>/dev/null; echo '===P==='; \
                   getprop ro.build.version.sdk 2>/dev/null; echo '===P==='; \
                   getprop ro.build.version.oneui 2>/dev/null; echo '===P==='; \
                   settings get global battery_protection_default_value 2>/dev/null; echo '===P==='; \
                   settings get global protect_battery 2>/dev/null; echo '===P==='; \
                   settings get global battery_protection_threshold 2>/dev/null";
        let raw = self.shell_async(serial, &[cmd]).await.unwrap_or_default();
        let parts: Vec<&str> = raw.split("===P===").collect();
        let mfg = parts.first().map(|s| s.trim().to_string()).unwrap_or_default();
        let sdk = parts.get(1).and_then(|s| s.trim().parse::<u32>().ok());
        let oneui = parts.get(2).and_then(|s| s.trim().parse::<u32>().ok());
        let def_val = parts.get(3).copied();
        let cur_prot = parts.get(4).map(|s| s.trim().to_string()).unwrap_or_default();
        let cur_thresh = parts.get(5).map(|s| s.trim().to_string()).unwrap_or_default();
        let max_target = learned_max_protect_for(serial)
            .unwrap_or_else(|| detect_maximum_protect_value(sdk, oneui, def_val));
        (mfg, sdk, max_target, cur_prot, cur_thresh)
    }

    pub async fn set_battery_protection_80(&self, serial: &str, enabled: bool) -> Result<bool> {
        let (mfg_trim, _sdk, max_target, cur_prot, cur_thresh) =
            self.read_battery_protection_profile(serial).await;
        if !mfg_trim.is_empty() && !mfg_trim.to_lowercase().contains("samsung") {
            anyhow::bail!(
                "La Limite Charge 80% est réservée aux appareils Samsung One UI ({} détecté). Utilisez la limite de charge dans les paramètres batterie de votre tablette.",
                mfg_trim
            );
        }

        if enabled {
            // Strict idempotency: never rewrite protect_battery if already in Maximum 80% mode
            if cur_prot == max_target && cur_thresh == "80" {
                invalidate_vitals_cache(serial);
                return Ok(true);
            }
            if !cur_prot.is_empty() && cur_prot != max_target && cur_prot != "null" {
                let mut guard = LEARNED_PREV_PROTECT_MODE
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                guard
                    .get_or_insert_with(HashMap::new)
                    .insert(serial.to_string(), cur_prot.clone());
            }
            self.shell_async(serial, &["settings", "put", "global", "protect_battery", max_target]).await?;
            let _ = self
                .shell_async(serial, &["settings", "put", "global", "battery_protection_threshold", "80"])
                .await;

            // Single hardware proof check: if BatteryService rejects threshold because tested_mode != MaximumMode,
            // auto-flip once between "1" and "3" and cache the verified value for this device.
            tokio::time::sleep(std::time::Duration::from_millis(120)).await;
            if let Ok(dumpsys_out) = self.shell_async(serial, &["dumpsys", "battery"]).await
                && is_maximum_mode_rejected(&dumpsys_out, max_target)
            {
                let fallback = if max_target == "1" { "3" } else { "1" };
                record_learned_max_protect(serial, fallback);
                self.shell_async(serial, &["settings", "put", "global", "protect_battery", fallback]).await?;
                let _ = self
                    .shell_async(serial, &["settings", "put", "global", "battery_protection_threshold", "80"])
                    .await;
            }
        } else {
            let restore_target = {
                let mut guard = LEARNED_PREV_PROTECT_MODE
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                guard
                    .as_mut()
                    .and_then(|m| m.remove(serial))
                    .filter(|v| !v.is_empty() && v != max_target && v != "null")
                    .unwrap_or_else(|| "0".to_string())
            };
            if cur_prot == restore_target {
                invalidate_vitals_cache(serial);
                return Ok(false);
            }
            self.shell_async(serial, &["settings", "put", "global", "protect_battery", &restore_target]).await?;
        }

        invalidate_vitals_cache(serial);
        let (_, _, verified_target, new_prot, _) = self.read_battery_protection_profile(serial).await;
        let active_target = learned_max_protect_for(serial).unwrap_or(verified_target);
        Ok(is_battery_protection_active_with_target(&new_prot, active_target))
    }

    pub async fn toggle_battery_protection_80(&self, serial: &str) -> Result<bool> {
        let current = self.get_battery_protection(serial).await;
        self.set_battery_protection_80(serial, !current).await
    }

    pub async fn get_battery_protection(&self, serial: &str) -> bool {
        let (_, _, max_target, cur_prot, _) = self.read_battery_protection_profile(serial).await;
        is_battery_protection_active_with_target(&cur_prot, max_target)
    }
}
