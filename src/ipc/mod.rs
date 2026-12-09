use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tao::event_loop::EventLoopProxy;

use crate::adb::{AdbClient, DeviceInfo, DeviceVitals};
use crate::capture::CaptureManager;
use crate::scrcpy::{self, ScrcpyManager};
use crate::window;

pub mod accounts;
pub mod capture;
pub mod devices;
pub mod workspace;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MultiDeviceItem {
    pub serial: String,
    pub model: String,
    pub custom_name: String,
    pub manufacturer: String,
    pub form_factor: String,
    pub connection_type: String,
    pub is_connected: bool,
    #[serde(default)]
    pub is_mirror_active: bool,
    #[serde(default)]
    pub is_paused: bool,
    pub battery_percent: Option<u8>,
    pub temperature_c: Option<f32>,
    pub latency_ms: Option<u32>,
    #[serde(default)]
    pub oauth_active: bool,
    pub accounts: Vec<crate::adb::users::DetectedAccountStatus>,
}

#[derive(Debug, Clone)]
pub enum UserEvent {
    Log(String),
    Vitals(DeviceVitals),
    AccountState(u32, bool),
    DeviceAccountState(String, u32, bool),
    LiveFps(String),
    TabletScreenState(bool),
    MuteState(bool),
    DeviceInfo(DeviceInfo),
    MouseInfo(crate::window::MouseInfo),
    MirrorState(bool),
    LayoutPersistenceState(bool),
    AutoMaximizeState(bool),
    AlmanaxData(String),
    AccountsDetected(Vec<crate::adb::users::DetectedAccountStatus>),
    AutoRotationState(bool),
    AccountAliases(std::collections::HashMap<u32, String>),
    AccountOrder(Vec<u32>),
    MultiDevicesList(String),
    CustomPresets(String),
    LanScanResults(String),
    SavedDevicesList(String),
    TeamsList(String),
    ActiveTeamId(String),
    AppSettings(String),
    QrPairingSvg {
        service: String,
        password: String,
        svg: String,
    },
    QrPairingStatus(String),
    CloneProgress {
        slot: u8,
        serial: String,
        percent: u8,
        label: String,
        completed: bool,
        failed: bool,
    },
    CaptureStatus(String),
    DiagnosticResult(String),
    UsbDebugStatus(String),
    UpdateAvailable(String),
    UpdateCheckResult(String),
    UpdateProgress(String),
    ActiveWindows(String),
    QuickScreenshotClipboard,
    QuickToggleMute,
    QuickToggleMiniHud,
    InstanceCrashed {
        serial: String,
        user_id: u32,
        slot: u8,
        name: String,
    },
    CaptureSaved {
        path: String,
        count: usize,
    },
    TrayCommand(crate::window::TrayCommand),
    MiniHudResize(bool),
    UiReady,
}

#[derive(serde::Deserialize, Clone, Debug, Default)]
pub struct IpcMessage {
    pub action: String,
    pub id: Option<String>,
    pub user_id: Option<u32>,
    pub name: Option<String>,
    pub class_id: Option<String>,
    pub alias: Option<String>,
    pub preset: Option<String>,
    pub mode: Option<String>,
    pub zoom: Option<String>,
    pub codec: Option<String>,
    pub enabled: Option<bool>,
    pub dates: Option<Vec<String>>,
    pub rotation: Option<u32>,
    pub order: Option<Vec<u32>>,
    pub slot: Option<u8>,
    pub package: Option<String>,
    pub endpoint: Option<String>,
    pub ip: Option<String>,
    pub port: Option<u16>,
    pub code: Option<String>,
    pub pair_port: Option<u16>,
    pub force: Option<bool>,
    pub serial: Option<String>,
    pub device_serial: Option<String>,
    pub custom_name: Option<String>,
    pub preset_name: Option<String>,
    pub preset_data: Option<serde_json::Value>,
    pub team: Option<crate::window::team::TeamPreset>,
    pub team_id: Option<String>,
    pub vk: Option<u32>,
    pub key_name: Option<String>,
    pub key: Option<String>,
    pub value: Option<String>,
    pub settings: Option<std::collections::HashMap<String, String>>,
    pub ask_folder: Option<bool>,
    pub apply_all: Option<bool>,
    pub apply_to_all: Option<bool>,
    pub auto_tile: Option<bool>,
    pub version: Option<String>,
    pub download_url: Option<String>,
    pub sha256_url: Option<String>,
    pub confirm_close_sessions: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct UsbDebugStatus {
    pub state: String,
    pub model: String,
    pub usb_serial: String,
    pub wifi_serial: String,
    pub detail: String,
}

#[derive(Clone)]
pub struct IpcContext {
    pub adb: AdbClient,
    pub scrcpy: ScrcpyManager,
    pub capture: CaptureManager,
    pub proxy: EventLoopProxy<UserEvent>,
    pub rt_handle: tokio::runtime::Handle,
    pub active_serial: Arc<Mutex<String>>,
    pub qr_pairing_active: Arc<AtomicBool>,
    pub qr_pairing_seq: Arc<std::sync::atomic::AtomicU64>,
    pub paused_devices: Arc<Mutex<std::collections::HashSet<String>>>,
    pub accounts_cache_epoch: Arc<std::sync::atomic::AtomicU64>,
    pub last_mute_toggle_at: Arc<Mutex<Option<std::time::Instant>>>,
}

pub(crate) fn is_valid_android_package(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 128
        && pkg.contains('.')
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

pub(crate) fn default_account_label(uid: u32) -> String {
    match uid {
        0 | 1 => "Compte 1".to_string(),
        2 | 10 => "Compte 2".to_string(),
        3 | 13 | 999 => "Compte 3".to_string(),
        4 | 150 => "Compte 4".to_string(),
        other => format!("Compte {}", other),
    }
}

pub(crate) fn resolve_cache_dir() -> std::path::PathBuf {
    crate::storage::dtsync_config_path("cache", false)
}

pub(crate) fn resolve_tools_dir() -> anyhow::Result<std::path::PathBuf> {
    crate::storage::resolve_exe_tools_dir()
}

pub(crate) fn emit_clone_progress_from_log(
    proxy: &EventLoopProxy<UserEvent>,
    slot: u8,
    serial: &str,
    line: &str,
) {
    let progress = if line.contains("Démarrage du clonage") {
        Some((10, "Initialisation du clonage...".to_string()))
    } else if line.contains("Étape 1/4")
        || line.contains("Extraction")
        || line.contains("Téléchargement")
    {
        Some((25, "Étape 1/4 · Extraction APK...".to_string()))
    } else if line.contains("Étape 2/4") || line.contains("Mutation") {
        Some((50, "Étape 2/4 · Mutation profil...".to_string()))
    } else if line.contains("Étape 3/4") || line.contains("Signature") {
        Some((75, "Étape 3/4 · Signature APK...".to_string()))
    } else if line.contains("Étape 4/4") || line.contains("Déploiement") {
        Some((90, "Étape 4/4 · Déploiement ADB...".to_string()))
    } else {
        None
    };

    if let Some((percent, label)) = progress {
        let _ = proxy.send_event(UserEvent::CloneProgress {
            slot,
            serial: serial.to_string(),
            percent,
            label,
            completed: false,
            failed: false,
        });
    }
}

pub(crate) async fn resolve_target_serials_async(
    adb: &AdbClient,
    scrcpy: &ScrcpyManager,
    active_serial: &Arc<Mutex<String>>,
    msg: &IpcMessage,
) -> Vec<String> {
    let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
    let wants_all = msg.apply_all == Some(true)
        || msg.apply_to_all == Some(true)
        || explicit_ser.as_deref() == Some("all");
    if wants_all {
        if let Ok(devs) = adb.list_devices_async().await {
            let mut list: Vec<String> = Vec::new();
            let mut seen_hw: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut seen_ip: std::collections::HashSet<String> = std::collections::HashSet::new();
            for dev in devs {
                if scrcpy.is_device_hidden(&dev.serial) {
                    continue;
                }
                let info = adb.get_device_info(&dev.serial).await;
                if (!info.hw_serial.is_empty() && scrcpy.is_device_hidden(&info.hw_serial))
                    || (!info.wifi_ip.is_empty() && scrcpy.is_device_hidden(&info.wifi_ip))
                {
                    continue;
                }
                let hw_id = if !info.hw_serial.is_empty() {
                    info.hw_serial.clone()
                } else {
                    dev.serial.clone()
                };
                let ip = if !info.wifi_ip.is_empty() {
                    info.wifi_ip.clone()
                } else if dev.serial.contains(':') {
                    dev.serial.split(':').next().unwrap_or_default().to_string()
                } else {
                    String::new()
                };
                if seen_hw.contains(&hw_id) || (!ip.is_empty() && seen_ip.contains(&ip)) {
                    continue;
                }
                seen_hw.insert(hw_id);
                if !ip.is_empty() {
                    seen_ip.insert(ip);
                }
                list.push(dev.serial);
            }
            if !list.is_empty() {
                return list;
            }
        }
        let s = resolve_serial_async(adb, active_serial, None).await;
        return if s.is_empty() { vec![] } else { vec![s] };
    }

    let s = resolve_serial_async(adb, active_serial, explicit_ser).await;
    if s.is_empty() { vec![] } else { vec![s] }
}

pub fn is_valid_adb_serial(serial: &str) -> bool {
    let trimmed = serial.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && !trimmed.starts_with('-')
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

pub(crate) async fn resolve_serial_async(
    adb: &AdbClient,
    active_serial: &Arc<Mutex<String>>,
    explicit: Option<String>,
) -> String {
    if let Some(s) = explicit
        .map(|v| v.trim().to_string())
        .filter(|s| !s.is_empty() && is_valid_adb_serial(s))
    {
        return s;
    }
    let current = active_serial.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if !current.is_empty() {
        return current;
    }
    if let Ok(devs) = adb.list_devices_async().await
        && let Some(first) = devs.first()
    {
        *active_serial.lock().unwrap_or_else(|p| p.into_inner()) = first.serial.clone();
        return first.serial.clone();
    }
    String::new()
}

pub(crate) async fn report_no_device_reason(
    adb: &AdbClient,
    proxy: &EventLoopProxy<UserEvent>,
    fallback_msg: &str,
) {
    if let Ok(statuses) = adb.list_device_statuses_async().await
        && let Some((ser, status)) = statuses.first()
    {
        if status == "unauthorized" {
            let _ = proxy.send_event(UserEvent::Log(format!(
                "[WARN] Appareil {} détecté mais non autorisé : déverrouillez l'écran et acceptez « Autoriser le débogage USB ».",
                ser
            )));
            return;
        } else if status == "offline" {
            let _ = proxy.send_event(UserEvent::Log(format!(
                "[WARN] Appareil {} hors-ligne : rebranchez le câble USB.",
                ser
            )));
            return;
        }
    }
    let _ = proxy.send_event(UserEvent::Log(fallback_msg.to_string()));
}

pub(crate) fn spawn_scrcpy_log_forwarder(
    proxy: EventLoopProxy<UserEvent>,
    mirror_serial: Option<String>,
) -> tokio::sync::mpsc::Sender<String> {
    let (log_tx, mut log_rx) = tokio::sync::mpsc::channel::<String>(128);
    tokio::spawn(async move {
        let mut last_fps: Option<(String, std::time::Instant)> = None;
        while let Some(line) = log_rx.recv().await {
            if let Some(fps) = line.strip_prefix("[LIVE_FPS] ") {
                let fps_trimmed = fps.trim();
                let is_reset = fps_trimmed == "--";
                let should_send = is_reset
                    || last_fps.as_ref().is_none_or(|(prev, ts)| {
                        prev != fps_trimmed && ts.elapsed() >= std::time::Duration::from_millis(500)
                    });
                if should_send {
                    if is_reset {
                        last_fps = None;
                    } else {
                        last_fps = Some((fps_trimmed.to_string(), std::time::Instant::now()));
                    }
                    let _ = proxy.send_event(UserEvent::LiveFps(fps_trimmed.to_string()));
                }
            } else if let Some(crash_payload) = line.strip_prefix("[INSTANCE_CRASHED] ") {
                let parts: Vec<&str> = crash_payload.splitn(4, '|').collect();
                if parts.len() == 4
                    && let (Ok(uid), Ok(slot)) = (parts[1].parse::<u32>(), parts[2].parse::<u8>())
                {
                    let _ = proxy.send_event(UserEvent::InstanceCrashed {
                        serial: parts[0].to_string(),
                        user_id: uid,
                        slot,
                        name: parts[3].to_string(),
                    });
                }
            } else if let Some(uid_str) = line.strip_prefix("[SESSION_CLOSED] ") {
                if let Ok(uid) = uid_str.trim().parse::<u32>() {
                    let _ = proxy.send_event(UserEvent::AccountState(uid, false));
                }
            } else if let Some(rest) = line.strip_prefix("[DEVICE_ACCOUNT_STATE] ") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() >= 3
                    && let (Ok(uid), Ok(state)) = (parts[1].parse::<u32>(), parts[2].parse::<bool>())
                {
                    let _ = proxy.send_event(UserEvent::DeviceAccountState(
                        parts[0].to_string(),
                        uid,
                        state,
                    ));
                }
            } else if let Some(rest) = line.strip_prefix("[ACCOUNT_STATE] ") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() >= 2
                    && let (Ok(uid), Ok(state)) = (parts[0].parse::<u32>(), parts[1].parse::<bool>())
                {
                    let _ = proxy.send_event(UserEvent::AccountState(uid, state));
                }
            } else if let Some(state_str) = line.strip_prefix("[SCREEN_STATE] ") {
                if let Ok(st) = state_str.trim().parse::<bool>() {
                    let _ = proxy.send_event(UserEvent::TabletScreenState(st));
                }
            } else if let Some(state_str) = line.strip_prefix("[MIRROR_STATE] ") {
                if let Ok(st) = state_str.trim().parse::<bool>() {
                    let _ = proxy.send_event(UserEvent::MirrorState(st));
                    if let Some(ref ser) = mirror_serial {
                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[DEVICE_MIRROR_STATE] {}:{}",
                            ser, st
                        )));
                    }
                }
            } else {
                let _ = proxy.send_event(UserEvent::Log(line));
            }
        }
    });
    log_tx
}

pub(crate) async fn broadcast_devices_and_accounts(
    adb: &AdbClient,
    scrcpy: &ScrcpyManager,
    proxy: &EventLoopProxy<UserEvent>,
    paused_devices: &Arc<Mutex<std::collections::HashSet<String>>>,
    active_serial: &str,
) {
    let devs = adb.list_devices_async().await.unwrap_or_default();
    let custom_names = window::load_device_names();
    let mut multi_device_items = Vec::new();
    let mut dedup = crate::adb::DeviceDeduplicator::default();
    for dev in &devs {
        if scrcpy.is_device_hidden(&dev.serial) {
            continue;
        }
        let info = adb.get_device_info(&dev.serial).await;
        if (!info.hw_serial.is_empty() && scrcpy.is_device_hidden(&info.hw_serial))
            || (!info.wifi_ip.is_empty() && scrcpy.is_device_hidden(&info.wifi_ip))
        {
            continue;
        }
        if !dedup.accept(&dev.serial, &info.hw_serial, &info.wifi_ip) {
            continue;
        }
        let accounts = adb
            .detect_accounts_detailed(&dev.serial, &info.manufacturer)
            .await;
        let vitals = adb.get_vitals(&dev.serial).await;
        let custom_name = custom_names.get(&dev.serial).cloned().unwrap_or_else(|| {
            if !dev.model.is_empty() {
                dev.model.clone()
            } else {
                info.model.clone()
            }
        });
        let is_paused = paused_devices
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(&dev.serial);
        let auto_oauth = scrcpy.is_auto_oauth_routing_enabled();
        multi_device_items.push(MultiDeviceItem {
            serial: dev.serial.clone(),
            model: dev.model.clone(),
            custom_name,
            manufacturer: info.manufacturer,
            form_factor: info.form_factor,
            connection_type: info.connection_type,
            is_connected: true,
            is_mirror_active: scrcpy.is_device_mirror_active(&dev.serial),
            is_paused,
            battery_percent: vitals.battery_percent,
            temperature_c: vitals.temperature_c,
            latency_ms: vitals.latency_ms,
            oauth_active: auto_oauth,
            accounts,
        });
    }

    if let Ok(json) = serde_json::to_string(&multi_device_items) {
        let _ = proxy.send_event(UserEvent::MultiDevicesList(json));
    }

    let target_serial = if !active_serial.is_empty() && !scrcpy.is_device_hidden(active_serial) {
        active_serial.to_string()
    } else if let Some(first) = multi_device_items.first() {
        first.serial.clone()
    } else {
        String::new()
    };

    if !target_serial.is_empty() {
        if let Some(found) = multi_device_items.iter().find(|d| d.serial == target_serial) {
            let _ = proxy.send_event(UserEvent::AccountsDetected(found.accounts.clone()));
        } else {
            let dev_info = adb.get_device_info(&target_serial).await;
            let detected = adb
                .detect_accounts_detailed(&target_serial, &dev_info.manufacturer)
                .await;
            let _ = proxy.send_event(UserEvent::AccountsDetected(detected));
        }
    } else {
        let _ = proxy.send_event(UserEvent::AccountsDetected(vec![]));
    }
}

/// Formats the live bandwidth/codec status pill text shared by polling and on-demand vitals broadcasts.
pub fn format_live_bandwidth_label(scrcpy: &ScrcpyManager, serial: &str) -> String {
    let bw = scrcpy.get_live_bandwidth_mbps();
    let codec_label = scrcpy::builder::format_codec_label(&scrcpy.get_video_codec());
    let target_mbps = scrcpy::builder::bitrate_mbps_for(
        *scrcpy.preset.lock().unwrap_or_else(|p| p.into_inner()),
        *scrcpy.display_preset.lock().unwrap_or_else(|p| p.into_inner()),
    );
    let conn_tag = if serial.contains('.') || serial.contains(':') {
        "Wi-Fi"
    } else {
        "USB"
    };
    let is_streaming = scrcpy.has_any_active_instance() || scrcpy.is_mirror_active();
    if bw > 0.05 {
        format!("{:.1} Mbps ({} · {})", bw, conn_tag, codec_label)
    } else if is_streaming {
        format!("{}.0 Mbps ({} · {})", target_mbps, conn_tag, codec_label)
    } else {
        format!("Prêt ({} · {})", conn_tag, codec_label)
    }
}

pub(crate) async fn emit_vitals_snapshot(
    adb: &AdbClient,
    scrcpy: &ScrcpyManager,
    proxy: &EventLoopProxy<UserEvent>,
    serial: &str,
) {
    if serial.is_empty() {
        return;
    }
    let mut vitals = adb.get_vitals(serial).await;
    vitals.live_bandwidth_mbps = Some(format_live_bandwidth_label(scrcpy, serial));
    let _ = proxy.send_event(UserEvent::Vitals(vitals));
}

pub(crate) fn emit_capture_status(ctx: &IpcContext) {
    if let Ok(json) = serde_json::to_string(&ctx.capture.status_payload()) {
        let _ = ctx.proxy.send_event(UserEvent::CaptureStatus(json));
    }
}

pub fn handle_ipc_message(ctx: &IpcContext, msg: IpcMessage) {
    for raw_ser in [
        msg.device_serial.as_deref(),
        msg.serial.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
    {
        if !is_valid_adb_serial(raw_ser) {
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[WARN] Identifiant ADB invalide ignoré : '{}'",
                raw_ser
            )));
            return;
        }
    }
    if let Some(ip) = msg.ip.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let host = ip.split(':').next().unwrap_or(ip).trim();
        if !crate::adb::wifi::is_valid_ipv4(host) {
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[WARN] Adresse IP invalide ignorée : '{}'",
                ip
            )));
            return;
        }
    }
    if let Some(ep) = msg.endpoint.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && !is_valid_adb_serial(ep)
    {
        let _ = ctx.proxy.send_event(UserEvent::Log(format!(
            "[WARN] Endpoint ADB invalide ignoré : '{}'",
            ep
        )));
        return;
    }
    let action_norm = msg.action.to_lowercase().replace('-', "_");
    if action_norm == "ui_ready" {
        let _ = ctx.proxy.send_event(UserEvent::UiReady);
        return;
    }
    if accounts::handle_account_action(ctx, &action_norm, &msg) {
        return;
    }
    if devices::handle_device_action(ctx, &action_norm, &msg) {
        return;
    }
    if workspace::handle_workspace_action(ctx, &action_norm, &msg) {
        return;
    }
    let _ = ctx.proxy.send_event(UserEvent::Log(format!(
        "[WARN] Action non reconnue : '{}'",
        action_norm
    )));
}
