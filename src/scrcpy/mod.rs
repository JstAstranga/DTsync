use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

use crate::adb::AdbClient;

pub mod builder;
pub mod mirror;
pub mod process;
pub mod screen;

pub use builder::*;
pub use process::*;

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
}

impl ScrcpyManager {
    pub fn assign_to_job(&self, pid: u32) {
        let handle = *self.job_handle.lock().unwrap_or_else(|p| p.into_inner());
        process::assign_to_job(handle, pid);
    }

    pub fn hide_device(&self, key: &str) {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            self.hidden_devices
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(trimmed.to_string());
        }
    }

    pub fn unhide_device(&self, key: &str) {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            let mut set = self.hidden_devices.lock().unwrap_or_else(|p| p.into_inner());
            set.remove(trimmed);
            if let Some(ip) = trimmed.split(':').next() {
                set.remove(ip.trim());
            }
        }
    }

    pub fn is_device_hidden(&self, serial: &str) -> bool {
        let set = self.hidden_devices.lock().unwrap_or_else(|p| p.into_inner());
        set.contains(serial)
            || serial
                .split(':')
                .next()
                .is_some_and(|ip| set.contains(ip.trim()))
    }

    pub fn new(adb: AdbClient) -> Result<Self> {
        let mut candidates = Vec::new();
        if let Ok(exe_path) = std::env::current_exe() && let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("tools").join("scrcpy.exe"));
            candidates.push(exe_dir.join("tools").join("scrcpy-win64-v5.0.1").join("scrcpy.exe"));
            candidates.push(exe_dir.join("scrcpy.exe"));
            if let Some(project_root) = exe_dir.parent().and_then(|p| p.parent()) {
                candidates.push(project_root.join("tools").join("scrcpy.exe"));
            }
        }

        // Absolute working directory candidates
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("tools").join("scrcpy.exe"));
            candidates.push(cwd.join("tools").join("scrcpy-win64-v5.0.1").join("scrcpy.exe"));
            if let Some(parent) = cwd.parent() {
                candidates.push(parent.join("tools").join("scrcpy.exe"));
            }
        }

        let local_fallback = if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let dtsync_base = PathBuf::from(&local_appdata).join("DTSync").join("tools");
            candidates.push(dtsync_base.join("scrcpy.exe"));
            dtsync_base.join("scrcpy.exe")
        } else if let Ok(exe_path) = std::env::current_exe()
            && let Some(dir) = exe_path.parent()
        {
            dir.join("tools").join("scrcpy.exe")
        } else {
            PathBuf::from(r"C:\DTSync\tools\scrcpy.exe")
        };

        let found = candidates.into_iter().find(|c| c.exists()).map(|c| {
            c.canonicalize().map(|p| {
                let s = p.to_string_lossy();
                if let Some(stripped) = s.strip_prefix(r"\\?\") {
                    PathBuf::from(stripped)
                } else {
                    p
                }
            }).unwrap_or(c)
        }).unwrap_or(local_fallback);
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
            comfort_options: Arc::new(Mutex::new(ScrcpyComfortOptions::default())),
            device_unsupported_codecs: Arc::new(Mutex::new(HashMap::new())),
        })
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
        let mut map = self.device_unsupported_codecs.lock().unwrap_or_else(|p| p.into_inner());
        map.entry(key).or_default().insert(norm.to_string())
    }

    pub fn resolve_codec_for_device(&self, serial: &str, requested: &str) -> (&'static str, Option<&'static str>) {
        let norm = builder::normalize_video_codec(requested);
        if norm == "h264" {
            return ("h264", None);
        }
        let key = Self::device_codec_cache_key(serial);
        let map = self.device_unsupported_codecs.lock().unwrap_or_else(|p| p.into_inner());
        let is_unsupported = map
            .get(&key)
            .or_else(|| map.get(serial.trim()))
            .is_some_and(|set| set.contains(norm));
        if is_unsupported {
            ("h264", Some(norm))
        } else {
            (norm, None)
        }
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

    pub fn set_preset(&self, preset: QualityPreset) { *self.preset.lock().unwrap_or_else(|p| p.into_inner()) = preset; }
    pub fn set_video_codec(&self, codec: &str) {
        let norm = builder::normalize_video_codec(codec);
        *self.video_codec.lock().unwrap_or_else(|p| p.into_inner()) = norm.to_string();
    }
    pub fn get_comfort_options(&self) -> ScrcpyComfortOptions {
        self.comfort_options.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
    pub fn apply_comfort_setting(&self, key: &str, value: &str) {
        let mut opts = self.comfort_options.lock().unwrap_or_else(|p| p.into_inner());
        match key {
            "dtsync_audio_focus_mode" => {
                opts.audio_focus_mode = builder::normalize_audio_focus_mode(value).to_string();
            }
            "dtsync_mirror_audio_dup" => opts.mirror_audio_dup = value == "true",
            "dtsync_low_latency_idr" => opts.low_latency_idr = value != "false",
            "dtsync_render_driver_d3d11" => opts.render_driver_d3d11 = value == "true",
            "dtsync_mirror_crop" => opts.mirror_crop = builder::validate_crop(value),
            "dtsync_mirror_orientation" => {
                opts.mirror_orientation = builder::validate_capture_orientation(value);
            }
            "dtsync_gamepad_uhid" => opts.gamepad_uhid = value == "true",
            "dtsync_keep_game_on_close" => opts.keep_game_on_close = value == "true",
            "dtsync_ime_policy_local" => opts.ime_policy_local = value != "false",
            _ => {}
        }
    }
    pub fn get_video_codec(&self) -> String { self.video_codec.lock().unwrap_or_else(|p| p.into_inner()).clone() }
    pub fn set_display_preset(&self, preset: DisplayModePreset) { *self.display_preset.lock().unwrap_or_else(|p| p.into_inner()) = preset; }
    pub fn get_display_preset(&self) -> DisplayModePreset { *self.display_preset.lock().unwrap_or_else(|p| p.into_inner()) }
    pub fn set_camera_zoom(&self, zoom: CameraZoomMode) { *self.camera_zoom.lock().unwrap_or_else(|p| p.into_inner()) = zoom; }
    pub fn get_camera_zoom(&self) -> CameraZoomMode { *self.camera_zoom.lock().unwrap_or_else(|p| p.into_inner()) }
    pub fn set_physical_keyboard(&self, enabled: bool) { *self.physical_keyboard.lock().unwrap_or_else(|p| p.into_inner()) = enabled; }
    pub fn is_physical_keyboard_enabled(&self) -> bool { *self.physical_keyboard.lock().unwrap_or_else(|p| p.into_inner()) }

    pub fn is_auto_oauth_routing_enabled(&self) -> bool {
        *self.auto_oauth_routing.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_auto_oauth_routing(&self, enabled: bool) {
        *self.auto_oauth_routing.lock().unwrap_or_else(|p| p.into_inner()) = enabled;
    }

    pub fn get_active_packages_for_device(&self, serial: &str) -> Vec<String> {
        let mut active_pkgs = Vec::new();
        let uids: Vec<u32> = {
            let map = self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner());
            map.iter()
                .filter_map(|((s, uid), &pid)| {
                    if s == serial && process::is_pid_alive(pid) {
                        Some(*uid)
                    } else {
                        None
                    }
                })
                .collect()
        };
        for uid in uids {
            let (_, pkg) = self.resolve_account_target(serial, uid);
            if !active_pkgs.iter().any(|p| p == &pkg) {
                active_pkgs.push(pkg);
            }
        }
        active_pkgs
    }

    pub fn has_any_clone_running_in_scrcpy(&self) -> bool {
        let keys: Vec<(String, u32)> = {
            let map = self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner());
            map.iter()
                .filter_map(|((s, uid), &pid)| {
                    if process::is_pid_alive(pid) {
                        Some((s.clone(), *uid))
                    } else {
                        None
                    }
                })
                .collect()
        };
        keys.into_iter().any(|(s, uid)| {
            let (_, pkg) = self.resolve_account_target(&s, uid);
            crate::adb::oauth::is_dofus_clone_package(&pkg)
        })
    }

    pub fn has_any_active_oauth_isolation(&self) -> bool {
        self.oauth_registry
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .any(|st| st.isolated.is_some())
    }

    pub fn get_account_slot(&self, user_id: u32) -> u8 {
        self.account_slots.lock().unwrap_or_else(|p| p.into_inner())
            .get(&user_id).copied()
            .unwrap_or(match user_id { 0 | 1 => 1, 2 => 2, 3 => 3, 4 => 4, 10 => 2, 13 | 999 => 3, s => s as u8 })
    }

    pub fn set_account_slot_for_device(&self, serial: &str, user_id: u32, slot: u8) {
        if !serial.is_empty() {
            self.device_account_slots
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert((serial.to_string(), user_id), slot);
        }
        self.set_account_slot(user_id, slot);
    }

    pub fn get_account_slot_for_device(&self, serial: &str, user_id: u32) -> u8 {
        if !serial.is_empty()
            && let Some(&slot) = self
                .device_account_slots
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(&(serial.to_string(), user_id))
        {
            return slot;
        }
        self.get_account_slot(user_id)
    }

    pub fn suppress_auto_connect(&self, duration: std::time::Duration) {
        *self.auto_connect_cooldown_until.lock().unwrap_or_else(|p| p.into_inner()) =
            Some(std::time::Instant::now() + duration);
    }

    pub fn clear_auto_connect_suppression(&self) {
        *self.auto_connect_cooldown_until.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    pub fn is_auto_connect_suppressed(&self) -> bool {
        self.auto_connect_cooldown_until
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some_and(|until| std::time::Instant::now() < until)
    }

    pub fn set_account_package(&self, serial: &str, user_id: u32, package: &str) {
        self.account_packages.lock().unwrap_or_else(|p| p.into_inner())
            .insert((serial.to_string(), user_id), package.to_string());
    }

    pub fn resolve_account_target(&self, serial: &str, user_id: u32) -> (u32, String) {
        if let Some(pkg) = self.account_packages.lock().unwrap_or_else(|p| p.into_inner()).get(&(serial.to_string(), user_id)) {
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
        self.account_slots.lock().unwrap_or_else(|p| p.into_inner()).insert(user_id, slot);
    }

    pub fn set_account_order(&self, order: &[u32]) {
        let mut slots = self.account_slots.lock().unwrap_or_else(|p| p.into_inner());
        for (idx, &uid) in order.iter().enumerate() {
            slots.insert(uid, (idx + 1) as u8);
        }
    }

    pub fn has_any_active_instance(&self) -> bool {
        !self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner()).is_empty()
    }

    pub fn has_active_instance_on(&self, serial: &str) -> bool {
        if serial.is_empty() {
            return self.has_any_active_instance();
        }
        self.active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .keys()
            .any(|(s, _)| s == serial)
    }

    pub fn active_user_pids(&self) -> HashMap<u32, u32> {
        self.active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .map(|((_, uid), &pid)| (*uid, pid))
            .collect()
    }

    pub fn get_live_bandwidth_mbps(&self) -> f32 {
        let mut pids: Vec<u32> = self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner()).values().copied().collect();
        for &m_pid in self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).values() {
            if !pids.contains(&m_pid) { pids.push(m_pid); }
        }
        if pids.is_empty() { return 0.0; }
        let current_bytes = process::get_total_process_read_bytes(&pids);
        let mut last_guard = self.last_io_bytes.lock().unwrap_or_else(|p| p.into_inner());
        let now = std::time::Instant::now();
        let (last_time, last_bytes) = *last_guard;
        let elapsed = now.duration_since(last_time).as_secs_f32();
        if elapsed < 0.5 { return 0.0; }
        *last_guard = (now, current_bytes);
        if current_bytes >= last_bytes && last_bytes > 0 { ((current_bytes - last_bytes) as f32 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 }
    }

    pub(crate) async fn handle_scrcpy_output_line(&self, line: &str, user_id: u32, serial: &str, codec_disp: &str, tx: &Option<mpsc::Sender<String>>, is_err: bool) {
        if line.contains(" fps") || line.contains("fps=") {
            if let Some(fps_val) = builder::extract_fps_value(line) && let Some(t) = tx { let _ = t.send(format!("[LIVE_FPS] {}", fps_val)).await; }
        } else if line.contains("New display:") && line.contains("(id=") {
            let key = (serial.to_string(), user_id);
            let already_done = self.active_device_displays.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&key);
            if !already_done && let Some(id_start) = line.find("(id=") {
                let sub = &line[id_start + 4..];
                if let Some(id_end) = sub.find(')') && let Ok(disp_id) = sub[..id_end].trim().parse::<u32>() {
                    self.active_device_displays.lock().unwrap_or_else(|p| p.into_inner()).insert(key, disp_id);
                    let slot = self.get_account_slot_for_device(serial, user_id);
                    let (target_uid, pkg) = self.resolve_account_target(serial, user_id);
                    let adb = self.adb.clone();
                    let ser = serial.to_string();
                    let tx_opt = tx.clone();
                    let codec_label = codec_disp.to_string();
                    let mgr_rearm = self.clone();
                    tokio::spawn(async move {
                        if let Some(ref t) = tx_opt {
                            let _ = t.send(format!("[AFFICHAGE] Affichage virtuel id={} créé pour Compte {} ({}). Lancement du jeu ({})...", disp_id, slot, pkg, codec_label)).await;
                        }
                        let res = adb.launch_package(&ser, target_uid, Some(disp_id), &pkg).await;
                        if let Some(ref t) = tx_opt {
                            let ok = res.is_ok();
                            if !ser.is_empty() {
                                let _ = t.send(format!("[DEVICE_ACCOUNT_STATE] {} {} {}", ser, user_id, ok)).await;
                            } else {
                                let _ = t.send(format!("[ACCOUNT_STATE] {} {}", user_id, ok)).await;
                            }
                            let msg = if ok {
                                format!("[SUCCESS] Dofus Touch lancé avec succès pour Compte {} ({}) sur affichage {} !", slot, pkg, disp_id)
                            } else {
                                format!("[ERROR] Échec lancement Dofus Touch pour Compte {} ({}): {}", slot, pkg, res.unwrap_err())
                            };
                            let _ = t.send(msg).await;
                        }

                        // Choix 1 (P1-1): Re-engage physical OLED screen-off after game launch ONLY if the user
                        // had explicitly blanked the tablet beforehand and it is unlocked (never leave stayon stuck).
                        let has_other_in_flight = mgr_rearm
                            .in_flight_launches
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .iter()
                            .any(|(s, _)| s == &ser);
                        let should_rearm = !ser.is_empty()
                            && !has_other_in_flight
                            && !mgr_rearm.is_device_mirror_active(&ser)
                            && mgr_rearm
                                .rearm_screen_off_serials
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .remove(&ser);
                        if should_rearm && !adb.is_device_locked(&ser).await {
                            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                            if mgr_rearm.turn_tablet_screen_off(&ser).await.is_ok()
                                && let Some(ref t) = tx_opt
                            {
                                let _ = t.send("[SCREEN_STATE] true".to_string()).await;
                            }
                        }
                    });
                }
            }
        } else if let Some(t) = tx {
            let trimmed = line.trim();
            if trimmed.contains("Video decoding:") {
                let _ = t.send(format!("[SCRCPY] Décodage matériel : {}", trimmed)).await;
            } else if trimmed.contains("Renderer:") {
                let _ = t.send(format!("[SCRCPY] Rendu graphique : {}", trimmed)).await;
            } else if is_err && (trimmed.contains("ERROR:") || trimmed.contains("WARN:")) {
                let _ = t.send(format!("[WARN] [scrcpy-User {}] {}", user_id, trimmed)).await;
            } else if !trimmed.is_empty()
                && !trimmed.contains("1 file pushed")
                && !trimmed.contains("scrcpy 5.0.1")
                && !trimmed.contains("FPS counter started")
                && !trimmed.contains("ADB device found")
                && !trimmed.contains("-->") {
                let prefix = if is_err { format!("[scrcpy-{}-err]", user_id) } else { format!("[scrcpy-{}]", user_id) };
                let _ = t.send(format!("{} {}", prefix, trimmed)).await;
            }
        }
    }

    pub fn allocate_port_for_device(&self, serial: &str, user_id: u32) -> u16 {
        let base_port = match user_id {
            0 | 1 => 27183,
            2 => 27184,
            3 => 27185,
            4 => 27186,
            10 => 27184,
            13 | 999 => 27185,
            150 => 27186,
            other => 27187 + (other % 5) as u16,
        };

        if serial.is_empty() || serial == "serial" {
            return base_port;
        }

        let key = (serial.to_string(), user_id);
        let procs = self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner());
        let mut ports = self.allocated_device_ports.lock().unwrap_or_else(|p| p.into_inner());
        ports.retain(|k, _| procs.get(k).is_some_and(|&pid| pid != 0));

        if let Some(&existing) = ports.get(&key) {
            return existing;
        }

        let used_ports: std::collections::HashSet<u16> = ports
            .iter()
            .filter(|(k, _)| *k != &key)
            .map(|(_, &p)| p)
            .collect();

        let mut candidate = base_port;
        let mut step = 0u16;
        let is_reserved_band = |p: u16| (27196..=27250).contains(&p);
        while used_ports.contains(&candidate)
            || is_reserved_band(candidate)
            || procs
                .iter()
                .any(|((s, u), &pid)| s != serial && *u == user_id && pid != 0 && step == 0)
        {
            step += 1;
            // First try free secondary ports 27193..=27195 (outside mirror 27196..27250), then jump above 27250
            candidate = match step {
                1 => 27193,
                2 => 27194,
                3 => 27195,
                n => 27250 + (n - 3),
            };
            if step > 100 {
                break;
            }
        }
        ports.insert(key, candidate);
        candidate
    }

    pub fn allocate_mirror_port_for_device(&self, serial: &str) -> u16 {
        let mut hash: u32 = 0;
        for b in serial.bytes() {
            hash = hash.wrapping_mul(31).wrapping_add(b as u32);
        }
        let procs = self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner());
        let mut ports = self
            .allocated_mirror_ports
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        ports.retain(|s, _| procs.get(s).is_some_and(|&pid| pid != 0));
        if let Some(&existing) = ports.get(serial) {
            return existing;
        }
        let used: std::collections::HashSet<u16> = ports
            .iter()
            .filter(|(s, _)| s.as_str() != serial)
            .map(|(_, &p)| p)
            .collect();
        let band_len = 31u16; // 27220..=27250
        let start = (hash % band_len as u32) as u16;
        let mut chosen = 27220 + start;
        for offset in 0..band_len {
            let candidate = 27220 + ((start + offset) % band_len);
            if !used.contains(&candidate) {
                chosen = candidate;
                break;
            }
        }
        ports.insert(serial.to_string(), chosen);
        chosen
    }

    pub fn allocate_screen_off_port_for_device(&self, serial: &str) -> u16 {
        let base = screen::screen_off_port_for_serial(serial);
        let procs = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut ports = self
            .allocated_screen_off_ports
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        ports.retain(|s, _| procs.get(s).is_some_and(|&pid| pid != 0));
        let used: std::collections::HashSet<u16> = ports
            .iter()
            .filter(|(s, _)| s.as_str() != serial)
            .map(|(_, &p)| p)
            .collect();
        let start = base.saturating_sub(27197);
        let mut chosen = base;
        for offset in 0..20u16 {
            let candidate = 27197 + ((start + offset) % 20);
            if !used.contains(&candidate) {
                chosen = candidate;
                break;
            }
        }
        ports.insert(serial.to_string(), chosen);
        chosen
    }

    pub async fn sync_clone_package_for_slot(&self, serial: &str, user_id: u32) {
        if serial.is_empty() || !(2..=4).contains(&user_id) {
            return;
        }
        let already_mapped = self
            .account_packages
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(&(serial.to_string(), user_id));
        if already_mapped {
            return;
        }
        let clone_idx = user_id - 1;
        let primary_pkg = format!("com.ankama.dofustouc{}", clone_idx);
        let legacy_pkg = format!("com.ankama.dofustouch.dtsync{}", clone_idx);
        let pkgs = self.adb.get_installed_dtsync_packages(serial).await;
        if !pkgs.iter().any(|p| p == &primary_pkg) && pkgs.iter().any(|p| p == &legacy_pkg) {
            self.set_account_package(serial, user_id, &legacy_pkg);
        }
    }

    pub async fn restart_game(&self, serial: &str, user_id: u32) -> Result<bool> {
        self.sync_clone_package_for_slot(serial, user_id).await;
        let key = (serial.to_string(), user_id);
        let disp_opt = self
            .active_device_displays
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&key)
            .copied()
            .or_else(|| {
                if !serial.is_empty() {
                    return None;
                }
                self.active_device_displays
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .iter()
                    .find(|((_, uid), _)| *uid == user_id)
                    .map(|(_, &d)| d)
            });
        if let Some(disp_id) = disp_opt {
            let (target_uid, pkg) = self.resolve_account_target(serial, user_id);
            self.adb.launch_package(serial, target_uid, Some(disp_id), &pkg).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn stop_device_instance_inner(
        &self,
        serial: &str,
        user_id: u32,
        record_placements: bool,
    ) -> Option<u32> {
        if record_placements {
            crate::window::placement::record_all_open_game_windows();
        }
        let key = (serial.to_string(), user_id);
        self.user_stopped_instances
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key.clone());
        self.active_device_displays
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key);
        let keep_game_on_close = self.get_comfort_options().keep_game_on_close;
        if !serial.is_empty() && !keep_game_on_close {
            let adb = self.adb.clone();
            let ser = serial.to_string();
            let (target_uid, pkg) = self.resolve_account_target(&ser, user_id);
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    let _ = adb.stop_package(&ser, target_uid, &pkg).await;
                });
            } else {
                let _ = self.adb.stop_package_sync(serial, target_uid, &pkg);
            }
        }
        if let Some(pid) = self
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key)
        {
            self.allocated_device_ports
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&key);
            crate::window::placement::unregister_pid_user(pid);
            Some(pid)
        } else {
            None
        }
    }

    pub fn stop_device_instance(&self, serial: &str, user_id: u32) {
        if let Some(pid) = self.stop_device_instance_inner(serial, user_id, true) {
            process::spawn_terminate_pids_gracefully(vec![pid], 220);
        }
    }

    pub fn stop_all_on_device(&self, serial: &str) {
        crate::window::placement::record_all_open_game_windows();
        let _ = self.stop_mirror(serial);
        let keys_to_remove: Vec<(String, u32)> = {
            let dev_procs = self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner());
            dev_procs.keys().filter(|k| k.0 == serial).cloned().collect()
        };
        let mut pids = Vec::with_capacity(keys_to_remove.len());
        for (ser, uid) in keys_to_remove {
            if let Some(pid) = self.stop_device_instance_inner(&ser, uid, false) {
                pids.push(pid);
            }
        }
        if !pids.is_empty() {
            process::spawn_terminate_pids_gracefully(pids, 220);
        }
        let _ = self.power_off_tablet(serial);
        process::trim_process_working_set();
    }

    pub fn stop_instance(&self, user_id: u32) {
        crate::window::placement::record_all_open_game_windows();
        let matching_keys: Vec<(String, u32)> = {
            self.active_device_processes
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .keys()
                .filter(|(_, uid)| *uid == user_id)
                .cloned()
                .collect()
        };
        self.active_device_displays
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|(_, uid), _| *uid != user_id);

        let fallback_serial = self
            .default_serial
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
            .unwrap_or_default();

        let keep_game_on_close = self.get_comfort_options().keep_game_on_close;
        if matching_keys.is_empty() && !fallback_serial.is_empty() {
            if !keep_game_on_close {
                let adb = self.adb.clone();
                let ser = fallback_serial.clone();
                let (target_uid, pkg) = self.resolve_account_target(&ser, user_id);
                if let Ok(handle) = tokio::runtime::Handle::try_current() {
                    handle.spawn(async move { let _ = adb.stop_package(&ser, target_uid, &pkg).await; });
                } else {
                    let _ = self.adb.stop_package_sync(&fallback_serial, target_uid, &pkg);
                }
            }
        } else {
            let mut pids = Vec::with_capacity(matching_keys.len());
            for (ser, uid) in matching_keys {
                if let Some(pid) = self.stop_device_instance_inner(&ser, uid, false) {
                    pids.push(pid);
                }
            }
            if !pids.is_empty() {
                process::spawn_terminate_pids_gracefully(pids, 220);
            }
        }

        if !self.has_any_active_instance() && !self.is_mirror_active() {
            let _ = self.power_off_tablet(&fallback_serial);
        }
    }

    pub fn stop_all(&self) {
        let (pids, _, _) = self.stop_all_internal(true);
        process::spawn_terminate_pids_gracefully(pids, 220);
    }

    pub fn stop_all_on_exit(&self) {
        let (pids, _, _) = self.stop_all_internal(true);
        process::terminate_pids_gracefully(pids, 220);
    }

    pub async fn stop_all_on_exit_async(&self) -> std::collections::HashSet<String> {
        let (pids, stop_handles, all_serials) = self.stop_all_internal(false);
        if !pids.is_empty() {
            let _ = tokio::task::spawn_blocking(move || process::terminate_pids_gracefully(pids, 220)).await;
        }
        for handle in stop_handles {
            let _ = handle.await;
        }
        all_serials
    }

    fn stop_all_internal(
        &self,
        fire_power_off: bool,
    ) -> (Vec<u32>, Vec<tokio::task::JoinHandle<()>>, std::collections::HashSet<String>) {
        crate::window::placement::record_all_open_game_windows();
        let mut all_serials: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut stop_handles: Vec<tokio::task::JoinHandle<()>> = Vec::new();
        let mut pids_to_terminate: Vec<u32> = Vec::new();
        self.rearm_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).clear();
        let mirror_entries: Vec<(String, u32)> = self
            .mirror_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .drain()
            .collect();
        if !mirror_entries.is_empty() {
            let mut stopped = self.user_stopped_mirrors.lock().unwrap_or_else(|p| p.into_inner());
            let mut retry_guard = self.mirror_retry_state.lock().unwrap_or_else(|p| p.into_inner());
            for (ser, _) in &mirror_entries {
                if !ser.is_empty() {
                    stopped.insert(ser.clone());
                    retry_guard.remove(ser);
                }
            }
        }
        for (ser, pid) in mirror_entries {
            if !ser.is_empty() {
                all_serials.insert(ser);
            }
            crate::window::focus::unregister_mirror_pid(pid);
            pids_to_terminate.push(pid);
        }
        self.active_device_displays.lock().unwrap_or_else(|p| p.into_inner()).clear();
        let serial = self
            .default_serial
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
            .unwrap_or_default();
        if !serial.is_empty() {
            all_serials.insert(serial.clone());
        }

        let dev_procs: Vec<((String, u32), u32)> = self
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .drain()
            .collect();
        let mut had_active_procs = false;
        let keep_game_on_close = self.get_comfort_options().keep_game_on_close;
        for ((ser, uid), pid) in dev_procs {
            had_active_procs = true;
            self.user_stopped_instances
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert((ser.clone(), uid));
            self.allocated_device_ports
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&(ser.clone(), uid));
            crate::window::placement::unregister_pid_user(pid);
            pids_to_terminate.push(pid);
            if !ser.is_empty() {
                all_serials.insert(ser.clone());
                if !keep_game_on_close {
                    let (target_uid, pkg) = self.resolve_account_target(&ser, uid);
                    let adb = self.adb.clone();
                    let ser_clone = ser.clone();
                    if let Ok(handle) = tokio::runtime::Handle::try_current() {
                        stop_handles.push(handle.spawn(async move {
                            let _ = adb.stop_package(&ser_clone, target_uid, &pkg).await;
                        }));
                    } else {
                        let _ = self.adb.stop_package_sync(&ser, target_uid, &pkg);
                    }
                }
            }
        }

        if !had_active_procs && !serial.is_empty() {
            for uid in [0u32, 2, 3, 4, 10, 13] {
                let (target_uid, pkg) = self.resolve_account_target(&serial, uid);
                let adb = self.adb.clone();
                let ser_clone = serial.clone();
                if let Ok(handle) = tokio::runtime::Handle::try_current() {
                    stop_handles.push(handle.spawn(async move {
                        let _ = adb.stop_package(&ser_clone, target_uid, &pkg).await;
                    }));
                } else {
                    let _ = self.adb.stop_package_sync(&serial, target_uid, &pkg);
                }
            }
        }

        let screen_off_entries: Vec<(String, u32)> = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .drain()
            .collect();
        for (ser, pid) in screen_off_entries {
            if !ser.is_empty() {
                all_serials.insert(ser);
            }
            if pid > 1 {
                pids_to_terminate.push(pid);
            }
        }
        if let Some(pid) = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take() {
            pids_to_terminate.push(pid);
        }
        if fire_power_off {
            for ser in &all_serials {
                let _ = self.power_off_tablet(ser);
            }
        }
        if self.mirror_processes.lock().unwrap_or_else(|p| p.into_inner()).is_empty() {
            *self.mirror_screen_off.lock().unwrap_or_else(|p| p.into_inner()) = false;
        }
        (pids_to_terminate, stop_handles, all_serials)
    }
}
