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
    is_battery_protected_80: bool,
    usb_speed: Option<String>,
}

static VITALS_STATIC_CACHE: Mutex<Option<HashMap<String, CachedStaticVitals>>> = Mutex::new(None);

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
    if pct.is_none() || temp_c.is_none() {
        return None;
    }

    let s_lower = status_str.to_ascii_lowercase();
    let is_charging = s_lower == "charging" || s_lower == "full" || s_lower == "not charging";
    Some((pct, temp_c, is_charging))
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

pub fn is_battery_protection_active(raw: &str, sdk: Option<u32>) -> bool {
    let trimmed = raw.trim();
    if sdk.is_some_and(|v| v >= 34) {
        // Samsung One UI 6.1+ (Android 14+): "3" = Maximum (80%), "1" = Basic (95-100%)
        trimmed == "3"
    } else {
        trimmed == "1" || trimmed == "3"
    }
}

pub fn battery_protection_target_value(sdk: Option<u32>) -> &'static str {
    if sdk.is_some_and(|v| v >= 34) {
        "3"
    } else {
        "1"
    }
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
             if [ -n \"$BAT_CAP\" ] && [ -n \"$BAT_TEMP\" ]; then \
               echo \"SYSFS_BAT:$BAT_CAP:$BAT_TEMP:$BAT_STAT\"; \
             else \
               dumpsys battery 2>/dev/null; \
             fi; \
             echo '===DTSYNC_V==='; grep -m1 '^MemAvailable:' /proc/meminfo 2>/dev/null; \
             echo '===DTSYNC_V==='; head -n1 /proc/stat 2>/dev/null; \
             echo '===DTSYNC_V==='; cat /sys/kernel/gpu/gpu_busy 2>/dev/null || cat /sys/class/kgsl/kgsl-3d0/gpu_busy_percentage 2>/dev/null",
        );
        if cached_static.is_none() {
            batch_cmd.push_str(
                "; echo '===DTSYNC_V==='; settings get global protect_battery 2>/dev/null; \
                 echo '===DTSYNC_V==='; getprop ro.build.version.sdk 2>/dev/null; \
                 echo '===DTSYNC_V==='; cat /sys/class/android_usb/android0/speed 2>/dev/null",
            );
        }
        batch_cmd.push_str("; true");

        let batch_out = self.shell_async(serial, &[&batch_cmd]).await.unwrap_or_default();
        let sections: Vec<&str> = batch_out.split("===DTSYNC_V===").collect();
        let bat_res: Result<String> = Ok(sections.first().copied().unwrap_or_default().to_string());
        let mem_res: Result<String> = Ok(sections.get(1).copied().unwrap_or_default().to_string());
        let stat_res: Result<String> = Ok(sections.get(2).copied().unwrap_or_default().to_string());
        let gpu_res: Result<String> = Ok(sections.get(3).copied().unwrap_or_default().to_string());
        let (sdk_opt, is_protected_80, usb_speed_opt) = if let Some(ref c) = cached_static {
            (c.sdk, c.is_battery_protected_80, c.usb_speed.clone())
        } else {
            let prot_raw = sections.get(4).copied().unwrap_or_default();
            let sdk = sections.get(5).and_then(|s| s.trim().parse::<u32>().ok());
            let protected = is_battery_protection_active(prot_raw, sdk);
            let usb_spd = parse_usb_speed(sections.get(6).copied().unwrap_or_default());
            if !batch_out.is_empty() {
                let mut guard = VITALS_STATIC_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                guard.get_or_insert_with(HashMap::new).insert(
                    serial.to_string(),
                    CachedStaticVitals {
                        fetched_at: std::time::Instant::now(),
                        sdk,
                        is_battery_protected_80: protected,
                        usb_speed: usb_spd.clone(),
                    },
                );
            }
            (sdk, protected, usb_spd)
        };
        let _ = sdk_opt;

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
                let host = if let Some(idx) = serial.find(':') {
                    &serial[..idx]
                } else {
                    serial
                };
                let port: u16 = if let Some(idx) = serial.find(':') {
                    serial[idx + 1..].parse().unwrap_or(5555)
                } else {
                    5555
                };
                let measured_ms = if crate::adb::wifi::is_valid_ipv4(host) {
                    let addr = format!("{}:{}", host, port);
                    let t_probe = std::time::Instant::now();
                    let probe_res = tokio::time::timeout(
                        std::time::Duration::from_millis(500),
                        tokio::net::TcpStream::connect(&addr),
                    )
                    .await;
                    if let Ok(Ok(_)) = probe_res {
                        (t_probe.elapsed().as_millis() as u32).clamp(1, 999)
                    } else {
                        (t0.elapsed().as_millis() as u32).clamp(1, 999)
                    }
                } else {
                    (t0.elapsed().as_millis() as u32).clamp(1, 999)
                };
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
                        if ts.elapsed().as_secs() < 30 {
                            Some(band.clone())
                        } else {
                            None
                        }
                    })
            };
            if let Some(band) = cached_band {
                conn_label = band;
            } else if let Ok(wifi_out) = self.shell_async(serial, &["dumpsys", "wifi"]).await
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
            vitals.usb_speed = usb_speed_opt.or_else(|| Some("USB".to_string()));
        }
        vitals.connection_type = Some(conn_label);

        // 1. Battery section (sysfs fast-path with dumpsys battery fallback)
        if let Ok(battery_out) = bat_res {
            if let Some((pct, temp_opt, charging)) = parse_sysfs_battery(&battery_out) {
                vitals.battery_percent = pct;
                vitals.is_charging = charging;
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
                        // 2 = Charging, 4 = Not charging (Bypass 80%), 5 = Full
                        vitals.is_charging = s == "2" || s == "4" || s == "5";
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

        // 3. CPU section (/proc/stat differential calculation, immediate 2nd read on cold start)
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
            } else {
                tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                if let Ok(stat2_out) = self.shell_async(serial, &["head", "-n1", "/proc/stat"]).await
                    && let Some(curr2) = parse_cpu_stat(&stat2_out)
                {
                    let mut guard = LAST_CPU_STAT.lock().unwrap_or_else(|p| p.into_inner());
                    let map = guard.get_or_insert_with(HashMap::new);
                    map.insert(serial.to_string(), curr2);
                    vitals.cpu_load_percent = Some(calculate_cpu_percent(curr_cpu, curr2));
                }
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

    pub async fn set_battery_protection_80(&self, serial: &str, enabled: bool) -> Result<bool> {
        let mfg = self
            .shell_async(serial, &["getprop", "ro.product.manufacturer"])
            .await
            .unwrap_or_default();
        let mfg_trim = mfg.trim();
        if !mfg_trim.is_empty() && !mfg_trim.to_lowercase().contains("samsung") {
            anyhow::bail!(
                "La Limite Charge 80% est réservée aux appareils Samsung One UI ({} détecté). Utilisez la limite de charge dans les paramètres batterie de votre tablette.",
                mfg_trim
            );
        }
        let sdk = self
            .shell_async(serial, &["getprop", "ro.build.version.sdk"])
            .await
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        let new_val = if enabled {
            battery_protection_target_value(sdk)
        } else {
            "0"
        };
        self.shell_async(serial, &["settings", "put", "global", "protect_battery", new_val]).await?;
        let _ = self.shell_async(serial, &["settings", "put", "global", "battery_protection_threshold", "80"]).await;
        invalidate_vitals_cache(serial);
        Ok(self.get_battery_protection(serial).await)
    }

    pub async fn toggle_battery_protection_80(&self, serial: &str) -> Result<bool> {
        let current = self.get_battery_protection(serial).await;
        self.set_battery_protection_80(serial, !current).await
    }

    pub async fn get_battery_protection(&self, serial: &str) -> bool {
        let sdk = self
            .shell_async(serial, &["getprop", "ro.build.version.sdk"])
            .await
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        if let Ok(out) = self.shell_async(serial, &["settings", "get", "global", "protect_battery"]).await {
            return is_battery_protection_active(&out, sdk);
        }
        false
    }
}
