use anyhow::Result;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use super::{AdbClient, DeviceVitals};

#[path = "vitals_parsers.rs"]
pub mod vitals_parsers;
pub use vitals_parsers::*;

static LAST_CPU_STAT: Mutex<Option<HashMap<String, (u64, u64)>>> = Mutex::new(None);
static WIFI_BAND_CACHE: Mutex<Option<HashMap<String, (std::time::Instant, String)>>> = Mutex::new(None);
static WIFI_LATENCY_CACHE: Mutex<Option<HashMap<String, (std::time::Instant, u32)>>> = Mutex::new(None);
static VITALS_CACHE_EPOCH: AtomicU64 = AtomicU64::new(1);
static SAVED_TABLET_DND: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);

#[derive(Clone, Debug)]
struct CachedStaticVitals {
    fetched_at: std::time::Instant,
    is_battery_protected_80: bool,
    bypass_charging_requested: bool,
    usb_speed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TabletRamFlushReport {
    pub serial: String,
    pub free_before_mb: u32,
    pub free_after_mb: u32,
    pub total_mb: u32,
    pub freed_mb: u32,
    pub ghost_accounts_killed: Vec<String>,
}

static VITALS_STATIC_CACHE: Mutex<Option<HashMap<String, CachedStaticVitals>>> = Mutex::new(None);
static INVALIDATED_VITALS_SERIALS: Mutex<Option<Vec<String>>> = Mutex::new(None);
static LEARNED_MAX_PROTECT_VALUE: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
static LEARNED_PREV_PROTECT_MODE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub fn vitals_cache_epoch() -> u64 {
    VITALS_CACHE_EPOCH.load(Ordering::Acquire)
}

pub fn drain_invalidated_vitals_serials() -> Vec<String> {
    INVALIDATED_VITALS_SERIALS
        .lock()
        .ok()
        .and_then(|mut g| g.as_mut().map(std::mem::take))
        .unwrap_or_default()
}

pub fn invalidate_vitals_cache(serial: &str) {
    VITALS_CACHE_EPOCH.fetch_add(1, Ordering::AcqRel);
    if !serial.is_empty()
        && let Ok(mut g) = INVALIDATED_VITALS_SERIALS.lock()
    {
        let list = g.get_or_insert_with(Vec::new);
        if !list.iter().any(|s| s == serial) {
            list.push(serial.to_string());
        }
    }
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
             PLUGGED=0; \
             if [ \"$AC_ON\" = \"1\" ] || [ \"$USB_ON\" = \"1\" ]; then \
               PLUGGED=1; \
             else \
               for f in /sys/class/power_supply/*/online; do \
                 case \"$f\" in *battery*|*bms*) continue;; esac; \
                 if [ \"$(cat \"$f\" 2>/dev/null)\" = \"1\" ]; then PLUGGED=1; break; fi; \
               done; \
             fi; \
             if [ -n \"$BAT_CAP\" ] && [ -n \"$BAT_TEMP\" ]; then \
               echo \"SYSFS_BAT:$BAT_CAP:$BAT_TEMP:$BAT_STAT:$PLUGGED\"; \
             else \
               dumpsys battery 2>/dev/null; \
             fi; \
             echo '===DTSYNC_V==='; grep -E '^(MemTotal|MemAvailable):' /proc/meminfo 2>/dev/null; \
             echo '===DTSYNC_V==='; head -n1 /proc/stat 2>/dev/null; \
             echo '===DTSYNC_V==='; cat /sys/kernel/gpu/gpu_busy 2>/dev/null || cat /sys/class/kgsl/kgsl-3d0/gpu_busy_percentage 2>/dev/null || cat /sys/devices/platform/*.mali*/utilization 2>/dev/null || cat /sys/module/ged/parameters/gpu_busy 2>/dev/null; \
             echo '===DTSYNC_V==='; cat /sys/class/power_supply/battery/current_now 2>/dev/null",
        );
        if cached_static.is_none() {
            batch_cmd.push_str(
                "; echo '===DTSYNC_V==='; settings get global protect_battery 2>/dev/null; \
                 echo '===DTSYNC_V==='; getprop ro.build.version.sdk 2>/dev/null; \
                 echo '===DTSYNC_V==='; cat /sys/class/android_usb/android0/speed 2>/dev/null; \
                 echo '===DTSYNC_V==='; getprop ro.build.version.oneui 2>/dev/null; \
                 echo '===DTSYNC_V==='; settings get global battery_protection_default_value 2>/dev/null; \
                 echo '===DTSYNC_V==='; settings get system pass_through 2>/dev/null",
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
        let current_ma = if batch_ok {
            parse_battery_current_ma(sections.get(4).copied().unwrap_or_default())
                .or_else(|| parse_dumpsys_battery_current_ma(sections.first().copied().unwrap_or_default()))
        } else {
            None
        };
        let (is_protected_80, bypass_req, usb_speed_opt) = if let Some(ref c) = cached_static {
            (c.is_battery_protected_80, c.bypass_charging_requested, c.usb_speed.clone())
        } else {
            let prot_raw = sections.get(5).copied().unwrap_or_default();
            let sdk = sections.get(6).and_then(|s| s.trim().parse::<u32>().ok());
            let usb_spd = parse_usb_speed(sections.get(7).copied().unwrap_or_default());
            let oneui = sections.get(8).and_then(|s| s.trim().parse::<u32>().ok());
            let def_val = sections.get(9).copied();
            let bypass_raw = sections.get(10).copied().unwrap_or_default().trim();
            let bypass_req = bypass_raw == "1";
            let target_val = learned_max_protect_for(serial)
                .unwrap_or_else(|| detect_maximum_protect_value(sdk, oneui, def_val));
            let protected = is_battery_protection_active_with_target(prot_raw, target_val);
            if batch_ok && !batch_out.is_empty() {
                let mut guard = VITALS_STATIC_CACHE.lock().unwrap_or_else(|p| p.into_inner());
                guard.get_or_insert_with(HashMap::new).insert(
                    serial.to_string(),
                    CachedStaticVitals {
                        fetched_at: std::time::Instant::now(),
                        is_battery_protected_80: protected,
                        bypass_charging_requested: bypass_req,
                        usb_speed: usb_spd.clone(),
                    },
                );
            }
            (protected, bypass_req, usb_spd)
        };

        if !batch_ok {
            return vitals;
        }

        let is_wifi = !Self::is_usb_serial(serial);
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

        // 2. Memory section (Accurate MemAvailable + MemTotal)
        if let Ok(mem_out) = mem_res {
            let (avail_mb, total_mb) = parse_meminfo_mb(&mem_out);
            if avail_mb > 0 {
                vitals.ram_free_mb = Some(avail_mb);
                vitals.free_ram_gb = Some(format!("{:.1} Go", (avail_mb as f64) / 1024.0));
            }
            if total_mb > 0 {
                vitals.ram_total_mb = Some(total_mb);
                vitals.ram_total_gb = Some(format!("{:.1} Go", (total_mb as f64) / 1024.0));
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

        // 4. GPU section (/sys/kernel/gpu/gpu_busy or Qualcomm kgsl - already fetched in batch_cmd)
        if let Ok(raw) = gpu_res
            && !raw.trim().is_empty()
        {
            vitals.gpu_load_percent = parse_gpu_busy(&raw);
        }

        // 5. Samsung Battery Protection 80% + Hardware Bypass Charging (`pass_through`, verified ~0 mA)
        vitals.is_battery_protected_80 = is_protected_80;
        vitals.battery_current_ma = current_ma;
        vitals.bypass_charging_requested = bypass_req;
        vitals.bypass_charging_active = bypass_req
            && vitals.is_plugged
            && current_ma.is_some_and(|ma| ma.abs() <= 150)
            && !vitals.is_charging;

        vitals.is_layout_persistence_enabled = Some(crate::window::placement::is_layout_persistence_enabled());

        vitals
    }

    /// Toggles Samsung hardware Bypass Charging ("Pause USB Power Delivery": `settings put system pass_through 1/0`)
    /// and verifies real hardware current (~0 mA) via sysfs with automatic `dumpsys battery` fallback for
    /// SELinux-hardened Android 14-16 devices (e.g. Samsung Tab S10 Ultra).
    pub async fn set_bypass_charging(&self, serial: &str, enabled: bool) -> Result<(bool, Option<i32>, bool)> {
        let val = if enabled { "1" } else { "0" };
        let cmd = format!(
            "PRIOR_PT=$(settings get system pass_through 2>/dev/null); \
             settings put system pass_through {}; \
             sleep 0.25; \
             echo '===BP==='; settings get system pass_through 2>/dev/null; \
             echo '===BP==='; cat /sys/class/power_supply/battery/current_now 2>/dev/null; \
             echo '===BP==='; cat /sys/class/power_supply/battery/status 2>/dev/null; \
             echo '===BP==='; dumpsys battery 2>/dev/null; \
             echo '===BP==='; echo \"$PRIOR_PT\"; true",
            val
        );
        let out = self.shell_async(serial, &[&cmd]).await?;
        invalidate_vitals_cache(serial);
        let parts: Vec<&str> = out.split("===BP===").collect();
        let confirmed_req = parts.get(1).map(|s| s.trim()) == Some("1");
        let dumpsys_raw = parts.get(4).copied().unwrap_or_default();
        let current_ma = parts
            .get(2)
            .and_then(|s| parse_battery_current_ma(s))
            .or_else(|| parse_dumpsys_battery_current_ma(dumpsys_raw));
        let sysfs_status = parts.get(3).copied().unwrap_or_default();
        let (is_plugged_now, is_charging_now) =
            parse_bypass_charging_power_state(sysfs_status, dumpsys_raw);
        let prior_pt_raw = parts.get(5).map(|s| s.trim()).unwrap_or_default();
        let hw_active = confirmed_req
            && is_plugged_now
            && current_ma.is_some_and(|ma| ma.abs() <= 150)
            && !is_charging_now;
        if enabled {
            if super::recovery::get_bypass_charging(serial).is_none() {
                let baseline = if prior_pt_raw == "1" { "1" } else { "0" };
                super::recovery::record_bypass_charging(serial, baseline);
            }
        } else if !confirmed_req {
            super::recovery::clear_bypass_charging(serial);
        }
        Ok((confirmed_req, current_ma, hw_active))
    }

    pub async fn restore_bypass_charging_if_saved(&self, serial: &str) -> bool {
        let key = serial.trim();
        if key.is_empty() {
            return false;
        }
        let Some(prev) = super::recovery::get_bypass_charging(key) else {
            return false;
        };
        let target_enabled = prev.trim() == "1";
        match self.set_bypass_charging(key, target_enabled).await {
            Ok((confirmed_req, _, _)) => {
                if confirmed_req == target_enabled {
                    super::recovery::clear_bypass_charging(key);
                    true
                } else {
                    false
                }
            }
            Err(_) => false,
        }
    }

    /// Toggles Android Do Not Disturb (`cmd notification set_dnd priority`) + hides heads-up popup banners
    /// while playing, saving prior tablet values so disabling or exiting restores the user's exact state.
    pub async fn set_tablet_dnd_mode(&self, serial: &str, enabled: bool) -> Result<bool> {
        let key = serial.trim().to_string();
        if key.is_empty() {
            return Ok(false);
        }
        if enabled {
            let mem_saved = SAVED_TABLET_DND
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .and_then(|m| m.get(&key).cloned());
            let disk_saved = super::recovery::get_auto_dnd(&key);
            if mem_saved.is_none() && disk_saved.is_none() {
                let read_out = self
                    .shell_async(
                        &key,
                        &["settings get global zen_mode 2>/dev/null; echo '===DND==='; settings get global heads_up_notifications_enabled 2>/dev/null; true"],
                    )
                    .await
                    .unwrap_or_default();
                let parts: Vec<&str> = read_out.split("===DND===").collect();
                let (prev_zen, prev_heads) = sanitize_tablet_dnd_values(
                    parts.first().copied().unwrap_or(""),
                    parts.get(1).copied().unwrap_or(""),
                );
                SAVED_TABLET_DND
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get_or_insert_with(HashMap::new)
                    .insert(key.clone(), (prev_zen.clone(), prev_heads.clone()));
                super::recovery::record_auto_dnd(&key, &prev_zen, &prev_heads);
            } else if mem_saved.is_none()
                && let Some((z, h)) = disk_saved
            {
                SAVED_TABLET_DND
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get_or_insert_with(HashMap::new)
                    .insert(key.clone(), (z, h));
            }
            let _ = self
                .shell_async(
                    &key,
                    &["cmd notification set_dnd priority 2>/dev/null || settings put global zen_mode 1 2>/dev/null; settings put global heads_up_notifications_enabled 0 2>/dev/null; true"],
                )
                .await?;
            Ok(true)
        } else {
            let mem_saved = SAVED_TABLET_DND
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .and_then(|m| m.get(&key).cloned());
            let saved = mem_saved.or_else(|| super::recovery::get_auto_dnd(&key));
            let (zen_raw, heads_raw) = saved.unwrap_or_else(|| ("0".to_string(), "1".to_string()));
            let cmd = build_tablet_dnd_restore_command(&zen_raw, &heads_raw);
            self.shell_async(&key, &[&cmd]).await?;
            if let Some(ref mut map) = *SAVED_TABLET_DND.lock().unwrap_or_else(|p| p.into_inner()) {
                map.remove(&key);
            }
            super::recovery::clear_auto_dnd(&key);
            Ok(false)
        }
    }

    pub async fn restore_tablet_dnd_if_saved(&self, serial: &str) -> bool {
        let key = serial.trim().to_string();
        if key.is_empty() {
            return false;
        }
        let has_mem = SAVED_TABLET_DND
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .is_some_and(|m| m.contains_key(&key));
        let has_disk = super::recovery::get_auto_dnd(&key).is_some();
        if has_mem || has_disk {
            self.set_tablet_dnd_mode(&key, false).await.is_ok()
        } else {
            false
        }
    }

    /// One-click Tablet RAM Hygiene:
    /// 1. Finds any ghost/closed Dofus Touch processes sitting invisibly in Android RAM (not in `active_targets`)
    ///    and `am force-stop`s them cleanly.
    /// 2. Runs `am kill-all` to flush idle non-game background bloat without touching active game accounts.
    /// 3. Measures exact `MemAvailable` freed in MB.
    pub async fn flush_tablet_ram(
        &self,
        serial: &str,
        active_targets: &[(u32, String)],
    ) -> Result<TabletRamFlushReport> {
        let probe_cmd = "grep -E '^(MemTotal|MemAvailable):' /proc/meminfo 2>/dev/null; \
                         echo '===PS==='; \
                         ps -A -o UID,NAME 2>/dev/null | grep com.ankama.dofustouch; true";
        let before_out = self.shell_async(serial, &[probe_cmd]).await?;
        let parts: Vec<&str> = before_out.split("===PS===").collect();
        let (free_before_mb, total_mb) = parse_meminfo_mb(parts.first().copied().unwrap_or_default());
        let running_dofus = parse_running_dofus_processes(parts.get(1).copied().unwrap_or_default());

        let active_set: std::collections::HashSet<(u32, String)> = active_targets
            .iter()
            .map(|(u, p)| (*u, p.trim().to_string()))
            .collect();

        let mut ghost_targets: Vec<(u32, String)> = Vec::new();
        let mut ghost_labels: Vec<String> = Vec::new();
        for (uid, pkg) in running_dofus {
            if !active_set.contains(&(uid, pkg.clone())) {
                ghost_labels.push(format!("User {} ({})", uid, pkg));
                ghost_targets.push((uid, pkg));
            }
        }

        let mut cmds: Vec<String> = Vec::new();
        for (uid, pkg) in &ghost_targets {
            cmds.push(format!("am force-stop --user {} {} 2>/dev/null", uid, pkg));
        }
        cmds.push("am kill-all 2>/dev/null".to_string());
        cmds.push("sleep 0.35".to_string());
        cmds.push("grep -E '^(MemTotal|MemAvailable):' /proc/meminfo 2>/dev/null; true".to_string());
        let flush_cmd = cmds.join("; ");
        let after_out = self.shell_async(serial, &[&flush_cmd]).await.unwrap_or_default();
        let (free_after_mb, total_after_mb) = parse_meminfo_mb(&after_out);
        let final_total = if total_after_mb > 0 { total_after_mb } else { total_mb };
        let freed_mb = free_after_mb.saturating_sub(free_before_mb);

        Ok(TabletRamFlushReport {
            serial: serial.to_string(),
            free_before_mb,
            free_after_mb,
            total_mb: final_total,
            freed_mb,
            ghost_accounts_killed: ghost_labels,
        })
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
                super::recovery::set_learned_prev_protect_mode(serial, &cur_prot);
            }
            self.shell_checked_async(serial, &["settings", "put", "global", "protect_battery", max_target]).await?;
            let _ = self
                .shell_checked_async(serial, &["settings", "put", "global", "battery_protection_threshold", "80"])
                .await;

            // Single hardware proof check: if BatteryService rejects threshold because tested_mode != MaximumMode,
            // auto-flip once between "1" and "3" and cache the verified value for this device.
            tokio::time::sleep(std::time::Duration::from_millis(120)).await;
            if let Ok(dumpsys_out) = self.shell_async(serial, &["dumpsys", "battery"]).await
                && is_maximum_mode_rejected(&dumpsys_out, max_target)
            {
                let fallback = if max_target == "1" { "3" } else { "1" };
                record_learned_max_protect(serial, fallback);
                self.shell_checked_async(serial, &["settings", "put", "global", "protect_battery", fallback]).await?;
                let _ = self
                    .shell_checked_async(serial, &["settings", "put", "global", "battery_protection_threshold", "80"])
                    .await;
            }
        } else {
            let mem_target = LEARNED_PREV_PROTECT_MODE
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .and_then(|m| m.get(serial).cloned());
            let disk_target = super::recovery::get_learned_prev_protect_mode(serial);
            let restore_target = mem_target
                .or(disk_target)
                .filter(|v| !v.is_empty() && v != max_target && v != "null")
                .unwrap_or_else(|| "0".to_string());
            if cur_prot == restore_target {
                if let Some(ref mut map) = *LEARNED_PREV_PROTECT_MODE.lock().unwrap_or_else(|p| p.into_inner()) {
                    map.remove(serial);
                }
                super::recovery::clear_learned_prev_protect_mode(serial);
                invalidate_vitals_cache(serial);
                return Ok(false);
            }
            self.shell_checked_async(serial, &["settings", "put", "global", "protect_battery", &restore_target]).await?;
            if let Some(ref mut map) = *LEARNED_PREV_PROTECT_MODE.lock().unwrap_or_else(|p| p.into_inner()) {
                map.remove(serial);
            }
            super::recovery::clear_learned_prev_protect_mode(serial);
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
