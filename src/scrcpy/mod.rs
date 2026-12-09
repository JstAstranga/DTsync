use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::mpsc;

use crate::adb::AdbClient;

pub mod builder;
pub mod lifecycle;
pub mod mirror;
pub mod ports;
pub mod process;
pub mod process_win32;
pub mod screen;

pub use builder::*;
pub use lifecycle::BatchLaunchGuard;
pub use process::*;

type SessionTargetsMap = HashMap<String, std::collections::HashSet<(u32, String)>>;

#[inline]
pub(super) fn lock_unpoison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(Clone, Debug)]
pub struct ScrcpyManager {
    pub scrcpy_path: PathBuf,
    pub adb: AdbClient,
    pub active_device_processes: Arc<Mutex<HashMap<(String, u32), u32>>>, // (serial, user_id) -> OS PID
    pub allocated_device_ports: Arc<Mutex<HashMap<(String, u32), u16>>>, // (serial, user_id) -> scrcpy port
    pub active_device_displays: Arc<Mutex<HashMap<(String, u32), u32>>>, // (serial, user_id) -> display_id
    pub default_serial: Arc<Mutex<Option<String>>>,
    pub screen_off_pid: Arc<Mutex<Option<u32>>>,         // PID of scrcpy keeper holding tablet screen off
    pub adb_screen_is_off: Arc<Mutex<bool>>,             // Screen off observed via ADB power state (without keeper PID)
    pub mirror_processes: Arc<Mutex<HashMap<String, u32>>>, // Serial -> PID of device mirror process
    pub allocated_mirror_ports: Arc<Mutex<HashMap<String, u16>>>, // Serial -> mirror port (27220..=27250)
    pub mirror_screen_off: Arc<Mutex<bool>>,             // Track if physical screen was turned off while mirror is active
    pub screen_off_serials: Arc<Mutex<HashMap<String, u32>>>, // Serial -> keeper PID
    pub allocated_screen_off_ports: Arc<Mutex<HashMap<String, u16>>>, // Serial -> keeper port (27197..=27216)
    pub adb_screen_off_serials: Arc<Mutex<std::collections::HashSet<String>>>, // Per-serial ADB screen off state
    pub mirror_screen_off_serials: Arc<Mutex<std::collections::HashSet<String>>>, // Per-serial mirror screen off state
    pub rearm_screen_off_serials: Arc<Mutex<std::collections::HashSet<String>>>, // Serials that had physical screen off prior to virtual display launch
    pub in_flight_launches: Arc<Mutex<std::collections::HashSet<(String, u32)>>>, // Guard against double-click concurrent launches
    pub user_stopped_instances: Arc<Mutex<std::collections::HashSet<(String, u32)>>>, // (serial, uid) intentionally stopped by user
    pub user_stopped_mirrors: Arc<Mutex<std::collections::HashSet<String>>>, // Serials intentionally stopped by user
    pub mirror_retry_state: Arc<Mutex<HashMap<String, mirror::MirrorRetryTracker>>>, // Per-serial mirror crash backoff state
    pub hidden_devices: Arc<Mutex<std::collections::HashSet<String>>>, // Serials removed/hidden by user while USB remains plugged
    pub preset: Arc<Mutex<QualityPreset>>,
    pub video_codec: Arc<Mutex<String>>,
    pub display_preset: Arc<Mutex<DisplayModePreset>>,
    pub camera_zoom: Arc<Mutex<CameraZoomMode>>,
    pub physical_keyboard: Arc<Mutex<bool>>,
    pub account_slots: Arc<Mutex<HashMap<u32, u8>>>,
    pub device_account_slots: Arc<Mutex<HashMap<(String, u32), u8>>>,
    pub account_packages: Arc<Mutex<HashMap<(String, u32), String>>>,
    pub last_io_bytes: Arc<Mutex<(std::time::Instant, u64)>>,
    pub job_handle: Arc<Mutex<Option<isize>>>,
    pub auto_oauth_routing: Arc<Mutex<bool>>,
    pub oauth_registry: Arc<Mutex<crate::adb::oauth::OAuthRouterRegistry>>,
    pub auto_connect_cooldown_until: Arc<Mutex<Option<std::time::Instant>>>,
    pub comfort_options: Arc<Mutex<ScrcpyComfortOptions>>,
    pub device_unsupported_codecs: Arc<Mutex<HashMap<String, std::collections::HashSet<String>>>>,
    pub runtime_handle: Arc<Mutex<Option<tokio::runtime::Handle>>>,
    pub in_flight_mirrors: Arc<Mutex<std::collections::HashSet<String>>>,
    pub in_flight_screen_off: Arc<Mutex<std::collections::HashSet<String>>>,
    pub batch_launching_serials: Arc<Mutex<std::collections::HashSet<String>>>,
    pub session_seen_targets: Arc<Mutex<SessionTargetsMap>>,
    pub process_handles: Arc<Mutex<HashMap<u32, process::OwnedProcessHandle>>>,
}

impl ScrcpyManager {
    pub fn track_process_handle(&self, pid: u32) {
        if let Some(handle) = process::OwnedProcessHandle::open(pid) {
            lock_unpoison(&self.process_handles).insert(pid, handle);
        }
    }

    pub fn remove_process_handle(&self, pid: u32) {
        if pid != 0 {
            lock_unpoison(&self.process_handles).remove(&pid);
        }
    }

    pub fn take_process_handle(&self, pid: u32) -> Option<process::OwnedProcessHandle> {
        if pid == 0 {
            return None;
        }
        lock_unpoison(&self.process_handles).remove(&pid)
    }

    pub fn take_process_handles_for_pids(
        &self,
        pids: &[u32],
    ) -> Vec<(u32, Option<process::OwnedProcessHandle>)> {
        let mut guard = lock_unpoison(&self.process_handles);
        pids.iter()
            .map(|&pid| (pid, if pid > 1 { guard.remove(&pid) } else { None }))
            .collect()
    }

    pub fn is_tracked_pid_alive(&self, pid: u32) -> bool {
        if pid <= 1 {
            return false;
        }
        let guard = lock_unpoison(&self.process_handles);
        if let Some(handle) = guard.get(&pid) {
            return handle.is_alive();
        }
        drop(guard);
        process::is_pid_alive(pid)
    }

    pub fn assign_to_job(&self, pid: u32) {
        let handle = *lock_unpoison(&self.job_handle);
        process::assign_to_job(handle, pid);
    }

    pub fn hide_device(&self, key: &str) {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            lock_unpoison(&self.hidden_devices).insert(trimmed.to_string());
        }
    }

    pub fn unhide_device(&self, key: &str) {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            let mut set = lock_unpoison(&self.hidden_devices);
            set.remove(trimmed);
            if let Some(ip) = trimmed.split(':').next() {
                set.remove(ip.trim());
            }
        }
    }

    pub fn is_device_hidden(&self, serial: &str) -> bool {
        let set = lock_unpoison(&self.hidden_devices);
        set.contains(serial)
            || serial
                .split(':')
                .next()
                .is_some_and(|ip| set.contains(ip.trim()))
    }

    pub fn new(adb: AdbClient) -> Result<Self> {
        let found = match crate::storage::resolve_exe_tools_dir() {
            Ok(tools_dir) => {
                let mut resolved = None;
                for candidate in [
                    tools_dir.join("scrcpy.exe"),
                    tools_dir.join("scrcpy-win64-v5.0.1").join("scrcpy.exe"),
                ] {
                    if candidate.is_file() {
                        crate::storage::verify_tool_sha256(&tools_dir, &candidate)?;
                        if let Some(parent) = candidate.parent() {
                            crate::storage::verify_tool_companions(
                                &tools_dir,
                                parent,
                                &["scrcpy-server"],
                            )?;
                        }
                        resolved = Some(crate::storage::clean_windows_extended_path(
                            candidate.canonicalize().unwrap_or(candidate),
                        ));
                        break;
                    }
                }
                match resolved {
                    Some(p) => p,
                    None if crate::storage::is_test_binary_process() => tools_dir.join("scrcpy.exe"),
                    None => anyhow::bail!(
                        "Outil scrcpy.exe introuvable dans le dossier tools/ de l'application."
                    ),
                }
            }
            Err(e) => {
                if crate::storage::is_test_binary_process() {
                    std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|d| d.join("tools").join("scrcpy.exe")))
                        .unwrap_or_else(|| {
                            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                                .join("tools")
                                .join("scrcpy.exe")
                        })
                } else {
                    return Err(e);
                }
            }
        };
        let job_handle = Arc::new(Mutex::new(process::init_job_object()));

        Ok(Self {
            scrcpy_path: found,
            adb,
            active_device_processes: Arc::new(Mutex::new(HashMap::new())),
            allocated_device_ports: Arc::new(Mutex::new(HashMap::new())),
            active_device_displays: Arc::new(Mutex::new(HashMap::new())),
            default_serial: Arc::new(Mutex::new(None)),
            screen_off_pid: Arc::new(Mutex::new(None)),
            adb_screen_is_off: Arc::new(Mutex::new(false)),
            mirror_processes: Arc::new(Mutex::new(HashMap::new())),
            allocated_mirror_ports: Arc::new(Mutex::new(HashMap::new())),
            mirror_screen_off: Arc::new(Mutex::new(false)),
            screen_off_serials: Arc::new(Mutex::new(HashMap::new())),
            allocated_screen_off_ports: Arc::new(Mutex::new(HashMap::new())),
            adb_screen_off_serials: Arc::new(Mutex::new(std::collections::HashSet::new())),
            mirror_screen_off_serials: Arc::new(Mutex::new(std::collections::HashSet::new())),
            rearm_screen_off_serials: Arc::new(Mutex::new(std::collections::HashSet::new())),
            in_flight_launches: Arc::new(Mutex::new(std::collections::HashSet::new())),
            user_stopped_instances: Arc::new(Mutex::new(std::collections::HashSet::new())),
            user_stopped_mirrors: Arc::new(Mutex::new(std::collections::HashSet::new())),
            mirror_retry_state: Arc::new(Mutex::new(HashMap::new())),
            hidden_devices: Arc::new(Mutex::new(std::collections::HashSet::new())),
            preset: Arc::new(Mutex::new(QualityPreset::Performance)),
            video_codec: Arc::new(Mutex::new("h264".to_string())),
            display_preset: Arc::new(Mutex::new(DisplayModePreset::Tablet1080p)),
            camera_zoom: Arc::new(Mutex::new(CameraZoomMode::Normal)),
            physical_keyboard: Arc::new(Mutex::new(true)),
            account_slots: Arc::new(Mutex::new({
                let mut m = HashMap::new();
                let initial_order = crate::window::load_account_order();
                for (idx, &uid) in initial_order.iter().enumerate() {
                    m.insert(uid, (idx + 1) as u8);
                }
                m
            })),
            device_account_slots: Arc::new(Mutex::new(HashMap::new())),
            account_packages: Arc::new(Mutex::new(HashMap::new())),
            last_io_bytes: Arc::new(Mutex::new((std::time::Instant::now(), 0))),
            job_handle,
            auto_oauth_routing: Arc::new(Mutex::new(true)),
            oauth_registry: Arc::new(Mutex::new(HashMap::new())),
            auto_connect_cooldown_until: Arc::new(Mutex::new(None)),
            comfort_options: Arc::new(Mutex::new(ScrcpyComfortOptions {
                mirror_screen_policy: "keep_on".to_string(),
                ..ScrcpyComfortOptions::default()
            })),
            device_unsupported_codecs: Arc::new(Mutex::new(HashMap::new())),
            runtime_handle: Arc::new(Mutex::new(None)),
            in_flight_mirrors: Arc::new(Mutex::new(std::collections::HashSet::new())),
            in_flight_screen_off: Arc::new(Mutex::new(std::collections::HashSet::new())),
            batch_launching_serials: Arc::new(Mutex::new(std::collections::HashSet::new())),
            session_seen_targets: Arc::new(Mutex::new(HashMap::new())),
            process_handles: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn set_runtime_handle(&self, handle: tokio::runtime::Handle) {
        *lock_unpoison(&self.runtime_handle) = Some(handle);
    }

    pub fn resolve_runtime_handle(&self) -> Option<tokio::runtime::Handle> {
        tokio::runtime::Handle::try_current()
            .ok()
            .or_else(|| lock_unpoison(&self.runtime_handle).clone())
    }

    fn device_codec_cache_key(serial: &str) -> String {
        let trimmed = serial.trim();
        if trimmed.contains(':') && let Some((ip, _)) = trimmed.split_once(':') {
            return ip.trim().to_string();
        }
        trimmed.to_string()
    }

    pub fn detect_unsupported_video_encoder(line: &str) -> Option<&'static str> {
        let lower = line.to_ascii_lowercase();
        if lower.contains("could not create default video encoder for h265")
            || lower.contains("could not create default video encoder for hevc")
            || lower.contains("failed to initialize video/hevc")
        {
            return Some("h265");
        }
        if lower.contains("could not create default video encoder for av1")
            || lower.contains("failed to initialize video/av01")
        {
            return Some("av1");
        }
        None
    }

    pub fn mark_device_codec_unsupported(&self, serial: &str, codec: &str) -> bool {
        let norm = builder::normalize_video_codec(codec);
        if norm == "h264" {
            return false;
        }
        let key = Self::device_codec_cache_key(serial);
        lock_unpoison(&self.device_unsupported_codecs)
            .entry(key)
            .or_default()
            .insert(norm.to_string())
    }

    pub fn resolve_codec_for_device(
        &self,
        serial: &str,
        requested: &str,
    ) -> (&'static str, Option<&'static str>) {
        let norm = builder::normalize_video_codec(requested);
        if norm == "h264" {
            return ("h264", None);
        }
        let key = Self::device_codec_cache_key(serial);
        let map = lock_unpoison(&self.device_unsupported_codecs);
        let is_unsupported = map
            .get(&key)
            .or_else(|| map.get(serial.trim()))
            .is_some_and(|set| set.contains(norm));
        if is_unsupported { ("h264", Some(norm)) } else { (norm, None) }
    }

    pub(crate) async fn check_and_mark_unsupported_encoder(
        &self,
        line: &str,
        serial: &str,
        tx: &Option<mpsc::Sender<String>>,
    ) -> Option<&'static str> {
        let bad = Self::detect_unsupported_video_encoder(line)?;
        let newly_marked = self.mark_device_codec_unsupported(serial, bad);
        if newly_marked && let Some(t) = tx {
            let dev_label = if serial.is_empty() { "Tablette" } else { serial };
            let codec_label = if bad == "h265" { "H.265 (HEVC)" } else { "AV1" };
            let _ = t
                .send(format!(
                    "[CODEC-AUTO] Cette tablette ({}) ne supporte pas le codec {}. Bascule automatique vers H.264...",
                    dev_label, codec_label
                ))
                .await;
        }
        Some(bad)
    }

    pub fn set_preset(&self, preset: QualityPreset) {
        *lock_unpoison(&self.preset) = preset;
    }
    pub fn set_video_codec(&self, codec: &str) {
        let norm = builder::normalize_video_codec(codec);
        *lock_unpoison(&self.video_codec) = norm.to_string();
    }
    pub fn get_comfort_options(&self) -> ScrcpyComfortOptions {
        lock_unpoison(&self.comfort_options).clone()
    }
    pub fn apply_comfort_setting(&self, key: &str, value: &str) {
        let mut opts = lock_unpoison(&self.comfort_options);
        match key {
            "dtsync_audio_focus_mode" => {
                opts.audio_focus_mode = builder::normalize_audio_focus_mode(value).to_string();
            }
            "dtsync_mirror_audio_dup" => opts.mirror_audio_dup = value == "true",
            "dtsync_low_latency_idr" => opts.low_latency_idr = value != "false",
            "dtsync_render_driver_d3d11" => opts.render_driver_d3d11 = value != "false",
            "dtsync_low_latency_encoder" => opts.low_latency_encoder = value == "true",
            "dtsync_flex_display" => opts.flex_display = value == "true",
            "dtsync_anti_right_click_back" => opts.anti_right_click_back = value == "true",
            "dtsync_isolate_clipboard" => opts.isolate_clipboard = value == "true",
            "dtsync_mirror_crop" => opts.mirror_crop = builder::validate_crop(value),
            "dtsync_mirror_orientation" => {
                opts.mirror_orientation = builder::validate_capture_orientation(value);
            }
            "dtsync_gamepad_uhid" => opts.gamepad_uhid = value == "true",
            "dtsync_keep_game_on_close" => opts.keep_game_on_close = value == "true",
            "dtsync_ime_policy_local" => opts.ime_policy_local = value != "false",
            "dtsync_mirror_screen_policy" => {
                opts.mirror_screen_policy =
                    builder::normalize_mirror_screen_policy(value).to_string();
            }
            _ => {}
        }
    }
    pub fn get_video_codec(&self) -> String { lock_unpoison(&self.video_codec).clone() }
    pub fn set_display_preset(&self, preset: DisplayModePreset) {
        *lock_unpoison(&self.display_preset) = preset;
    }
    pub fn get_display_preset(&self) -> DisplayModePreset { *lock_unpoison(&self.display_preset) }
    pub fn set_camera_zoom(&self, zoom: CameraZoomMode) {
        *lock_unpoison(&self.camera_zoom) = zoom;
    }
    pub fn get_camera_zoom(&self) -> CameraZoomMode { *lock_unpoison(&self.camera_zoom) }
    pub fn set_physical_keyboard(&self, enabled: bool) {
        *lock_unpoison(&self.physical_keyboard) = enabled;
    }
    pub fn is_physical_keyboard_enabled(&self) -> bool { *lock_unpoison(&self.physical_keyboard) }
    pub fn is_auto_oauth_routing_enabled(&self) -> bool {
        *lock_unpoison(&self.auto_oauth_routing)
    }

    fn active_uids_for_device(&self, serial: &str) -> Vec<u32> {
        let map = lock_unpoison(&self.active_device_processes);
        map.iter()
            .filter_map(|((s, uid), &pid)| {
                if s == serial && self.is_tracked_pid_alive(pid) {
                    Some(*uid)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn get_active_packages_for_device(&self, serial: &str) -> Vec<String> {
        let mut active_pkgs = Vec::new();
        for uid in self.active_uids_for_device(serial) {
            let (_, pkg) = self.resolve_account_target(serial, uid);
            if !active_pkgs.iter().any(|p| p == &pkg) {
                active_pkgs.push(pkg);
            }
        }
        active_pkgs
    }

    /// Returns all currently open `(target_android_uid, package)` pairs on `serial`
    /// so `flush_tablet_ram` never touches active windows while force-stopping ghost background accounts.
    pub fn get_active_targets_for_device(&self, serial: &str) -> Vec<(u32, String)> {
        let mut active = Vec::new();
        for uid in self.active_uids_for_device(serial) {
            let (target_uid, pkg) = self.resolve_account_target(serial, uid);
            if !active.iter().any(|(u, p)| *u == target_uid && p == &pkg) {
                active.push((target_uid, pkg));
            }
        }
        active
    }

    pub fn get_account_slot(&self, user_id: u32) -> u8 {
        lock_unpoison(&self.account_slots)
            .get(&user_id)
            .copied()
            .unwrap_or(match user_id {
                0 | 1 => 1,
                2 => 2,
                3 => 3,
                4 => 4,
                10 => 2,
                13 | 999 => 3,
                s => s as u8,
            })
    }

    pub fn set_account_slot_for_device(&self, serial: &str, user_id: u32, slot: u8) {
        if !serial.is_empty() {
            lock_unpoison(&self.device_account_slots)
                .insert((serial.to_string(), user_id), slot);
        }
        self.set_account_slot(user_id, slot);
    }

    pub fn get_account_slot_for_device(&self, serial: &str, user_id: u32) -> u8 {
        if !serial.is_empty()
            && let Some(&slot) = lock_unpoison(&self.device_account_slots)
                .get(&(serial.to_string(), user_id))
        {
            return slot;
        }
        self.get_account_slot(user_id)
    }

    pub fn suppress_auto_connect(&self, duration: std::time::Duration) {
        *lock_unpoison(&self.auto_connect_cooldown_until) =
            Some(std::time::Instant::now() + duration);
    }
    pub fn clear_auto_connect_suppression(&self) {
        *lock_unpoison(&self.auto_connect_cooldown_until) = None;
    }
    pub fn is_auto_connect_suppressed(&self) -> bool {
        lock_unpoison(&self.auto_connect_cooldown_until)
            .is_some_and(|until| std::time::Instant::now() < until)
    }

    pub fn set_account_package(&self, serial: &str, user_id: u32, package: &str) {
        lock_unpoison(&self.account_packages)
            .insert((serial.to_string(), user_id), package.to_string());
    }

    pub fn resolve_account_target(&self, serial: &str, user_id: u32) -> (u32, String) {
        if let Some(pkg) = lock_unpoison(&self.account_packages).get(&(serial.to_string(), user_id))
        {
            let is_u0_clone = crate::adb::oauth::is_dofus_clone_package(pkg) || user_id <= 4;
            let uid = if is_u0_clone { 0 } else { user_id };
            return (uid, pkg.clone());
        }

        match user_id {
            0 | 1 => (0, "com.ankama.dofustouch".to_string()),
            2 => (0, "com.ankama.dofustouc1".to_string()),
            3 => (0, "com.ankama.dofustouc2".to_string()),
            4 => (0, "com.ankama.dofustouc3".to_string()),
            13 => (13, "com.ankama.dofustouch".to_string()),
            999 => (999, "com.ankama.dofustouch".to_string()),
            150 => (150, "com.ankama.dofustouch".to_string()),
            _ => (user_id, "com.ankama.dofustouch".to_string()),
        }
    }

    pub fn set_account_slot(&self, user_id: u32, slot: u8) {
        lock_unpoison(&self.account_slots).insert(user_id, slot);
    }

    pub fn set_account_order(&self, order: &[u32]) {
        let mut slots = lock_unpoison(&self.account_slots);
        for (idx, &uid) in order.iter().enumerate() {
            slots.insert(uid, (idx + 1) as u8);
        }
    }

    pub fn has_any_active_instance(&self) -> bool {
        !lock_unpoison(&self.active_device_processes).is_empty()
    }

    pub fn has_active_instance_on(&self, serial: &str) -> bool {
        if serial.is_empty() {
            return self.has_any_active_instance();
        }
        lock_unpoison(&self.active_device_processes)
            .keys()
            .any(|(s, _)| s == serial)
    }

    pub fn active_user_pids(&self) -> HashMap<u32, u32> {
        lock_unpoison(&self.active_device_processes)
            .iter()
            .map(|((_, uid), &pid)| (*uid, pid))
            .collect()
    }
}
