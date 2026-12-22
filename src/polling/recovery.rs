use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::event_loop::EventLoopProxy;

use dtsync::adb::{AdbClient, DetectedAccountStatus, DeviceInfo, DeviceSummary, DeviceVitals};
use dtsync::ipc::{MultiDeviceItem, UsbDebugStatus, UserEvent};
use dtsync::scrcpy::ScrcpyManager;
use dtsync::window;

use super::emit_usb_status_if_changed;

#[derive(Default)]
pub(super) struct PollCaches {
    pub dev_infos: HashMap<String, (Instant, DeviceInfo)>,
    pub accounts: HashMap<String, (tokio::time::Instant, Vec<DetectedAccountStatus>)>,
    pub vitals: HashMap<String, (Instant, DeviceVitals)>,
    pub synced_saved_models: HashMap<String, (String, String, String)>,
    pub last_thermal_warn: HashMap<String, Instant>,
}

fn is_complete_device_info(info: &DeviceInfo) -> bool {
    !info.hw_serial.is_empty()
        && !info.hw_serial.eq_ignore_ascii_case("unknown")
        && !info.model.is_empty()
        && info.model != "Appareil"
}

impl PollCaches {
    pub fn fresh_info(&self, serial: &str) -> Option<&DeviceInfo> {
        self.dev_infos.get(serial).and_then(|(ts, info)| {
            if is_complete_device_info(info) || ts.elapsed() < Duration::from_secs(4) {
                Some(info)
            } else {
                None
            }
        })
    }

    pub fn clear(&mut self) {
        self.dev_infos.clear();
        self.accounts.clear();
        self.synced_saved_models.clear();
        self.last_thermal_warn.clear();
    }

    pub fn retain_connected(&mut self, devices: &[DeviceSummary]) {
        self.dev_infos.retain(|k, _| devices.iter().any(|d| d.serial == *k));
        self.accounts.retain(|k, _| devices.iter().any(|d| d.serial == *k));
        self.vitals.retain(|k, _| devices.iter().any(|d| d.serial == *k));
        self.synced_saved_models.retain(|k, _| devices.iter().any(|d| d.serial == *k));
        self.last_thermal_warn.retain(|k, _| devices.iter().any(|d| d.serial == *k));
    }
}

pub(super) fn build_live_usb_status(
    devices: &[DeviceSummary],
    unpaused_devices: &[&DeviceSummary],
) -> UsbDebugStatus {
    let status_pool = if unpaused_devices.is_empty() {
        devices.iter().collect::<Vec<_>>()
    } else {
        unpaused_devices.to_vec()
    };
    let usb_dev = status_pool
        .iter()
        .copied()
        .find(|d| !d.serial.contains(':') && !d.serial.contains("_adb-tls-connect"));
    let wifi_dev = status_pool
        .iter()
        .copied()
        .find(|d| d.serial.contains(':') || d.serial.contains("_adb-tls-connect"));
    if let Some(u) = usb_dev {
        let model = if u.model.is_empty() {
            u.serial.clone()
        } else {
            u.model.clone()
        };
        UsbDebugStatus {
            state: "usb_ready".to_string(),
            model: model.clone(),
            usb_serial: u.serial.clone(),
            wifi_serial: wifi_dev.map(|w| w.serial.clone()).unwrap_or_default(),
            detail: format!("Débogage USB activé et prêt sur {}.", model),
        }
    } else {
        let w = wifi_dev.unwrap_or(&devices[0]);
        let model = if w.model.is_empty() {
            w.serial.clone()
        } else {
            w.model.clone()
        };
        UsbDebugStatus {
            state: "wifi_only".to_string(),
            model: model.clone(),
            usb_serial: String::new(),
            wifi_serial: w.serial.clone(),
            detail: format!("Connecté en Wi-Fi ({}) sans câble USB branché.", model),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn recover_usb_if_needed(
    adb: &AdbClient,
    scrcpy: &ScrcpyManager,
    proxy: &EventLoopProxy<UserEvent>,
    poll_tick: u64,
    raw_devices: &mut Vec<DeviceSummary>,
    all_statuses: &mut Vec<(String, String)>,
    last_usb_hw_probe: &mut Option<Instant>,
    last_usb_server_recovery: &mut Option<Instant>,
    usb_missing_ticks: &mut u32,
) {
    let has_usb_in_adb = all_statuses
        .iter()
        .any(|(s, _)| AdbClient::is_usb_serial(s));
    let should_probe_usb = if has_usb_in_adb {
        *usb_missing_ticks = 0;
        false
    } else {
        window::tray::take_usb_hardware_changed()
            || *usb_missing_ticks > 0
            || poll_tick == 1
            || last_usb_hw_probe.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
    };
    let has_windows_usb = if should_probe_usb {
        *last_usb_hw_probe = Some(Instant::now());
        tokio::task::spawn_blocking(AdbClient::has_present_windows_usb_adb_device)
            .await
            .unwrap_or(false)
    } else {
        false
    };
    if !has_usb_in_adb
        && has_windows_usb
        && !scrcpy.has_any_active_instance()
        && !scrcpy.is_mirror_active()
    {
        *usb_missing_ticks = usb_missing_ticks.saturating_add(1);
        if *usb_missing_ticks >= 2
            && last_usb_server_recovery.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
        {
            *last_usb_server_recovery = Some(Instant::now());
            *usb_missing_ticks = 0;
            let wifi_sers: Vec<String> = raw_devices
                .iter()
                .filter(|d| !AdbClient::is_usb_serial(&d.serial))
                .map(|d| d.serial.clone())
                .collect();
            let _ = proxy.send_event(UserEvent::Log(
                "[INFO] Interface USB ADB détectée sous Windows : vérification non destructive du serveur ADB et reconnexion des appareils...".into(),
            ));
            if let Err(e) = adb.ensure_adb_server_started_async().await {
                let _ = proxy.send_event(UserEvent::Log(format!(
                    "[WARN] Vérification serveur ADB : {}",
                    e
                )));
            }
            if !wifi_sers.is_empty() {
                let _ = adb.recover_usb_and_preserve_wifi_async(&wifi_sers).await;
            } else {
                let _ = adb.reconnect_offline_async().await;
            }
            (*raw_devices, *all_statuses) = adb
                .list_devices_and_statuses_tcp_or_fallback_async()
                .await
                .unwrap_or_default();
        }
    } else if should_probe_usb {
        *usb_missing_ticks = 0;
    }
}

pub(super) fn spawn_device_recovery_replay(
    heal_adb: AdbClient,
    heal_scrcpy: ScrcpyManager,
    heal_proxy: EventLoopProxy<UserEvent>,
    heal_serial: String,
    heal_hw_id: String,
) {
    tokio::spawn(async move {
        if heal_scrcpy.has_active_instance_on(&heal_serial)
            || heal_scrcpy.is_device_mirror_active(&heal_serial)
        {
            return;
        }
        let summary = dtsync::adb::recovery::replay_pending_recovery_for_device(
            &heal_adb,
            &heal_serial,
            &heal_hw_id,
        )
        .await;
        if summary.stay_on_restored {
            let _ = heal_proxy.send_event(UserEvent::Log(format!(
                "[INFO] Mise en veille tablette (stayon) restaurée sur {} après arrêt imprévu.",
                heal_serial
            )));
        }
        if summary.auto_dnd_restored {
            let _ = heal_proxy.send_event(UserEvent::Log(format!(
                "[INFO] Notifications tablette (Auto-DND) restaurées sur {} après arrêt imprévu.",
                heal_serial
            )));
        }
        if summary.bypass_charging_restored {
            let _ = dtsync::window::save_app_setting("dtsync_bypass_charging", "false");
            if let Ok(s_json) = serde_json::to_string(&dtsync::window::load_app_settings()) {
                let _ = heal_proxy.send_event(UserEvent::AppSettings(s_json));
            }
            let _ = heal_proxy.send_event(UserEvent::Log(format!(
                "[INFO] Bypass Charging désactivé sur {} après arrêt imprévu.",
                heal_serial
            )));
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn handle_empty_devices_tick(
    adb: &AdbClient,
    scrcpy: &ScrcpyManager,
    proxy: &EventLoopProxy<UserEvent>,
    active_serial: &Arc<Mutex<String>>,
    all_statuses: &[(String, String)],
    usb_notify: &Arc<tokio::sync::Notify>,
    last_offline_reconnect: &mut Option<Instant>,
    disconnect_debounce_count: &mut u32,
    idle_state_sent: &mut bool,
    last_dev_info: &mut Option<DeviceInfo>,
    last_vitals: &mut Option<DeviceVitals>,
    last_usb_status: &mut Option<UsbDebugStatus>,
    last_mirror_state: &mut Option<bool>,
    last_screen_state: &mut Option<bool>,
    last_mute_state: &mut Option<bool>,
    last_multi_cmp: &mut Vec<MultiDeviceItem>,
    last_multi_empty_sent: &mut bool,
    tracked_connected_serials: &mut HashSet<String>,
    caches: &mut PollCaches,
) -> bool {
    if let Some(off_serial) = AdbClient::find_offline_serial(all_statuses) {
        if last_offline_reconnect.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
            *last_offline_reconnect = Some(Instant::now());
            let _ = adb.reconnect_offline_async().await;
            let _ = proxy.send_event(UserEvent::Log(format!(
                "[INFO] Appareil {} détecté hors ligne (offline) : tentative de reconnexion ADB...",
                off_serial
            )));
        }
        let off_usb = UsbDebugStatus {
            state: "offline".to_string(),
            model: String::new(),
            usb_serial: if AdbClient::is_usb_serial(&off_serial) {
                off_serial.clone()
            } else {
                String::new()
            },
            wifi_serial: if !AdbClient::is_usb_serial(&off_serial) {
                off_serial.clone()
            } else {
                String::new()
            },
            detail: "Appareil détecté en état offline : déverrouillez l'écran, reconnexion ADB en cours...".to_string(),
        };
        emit_usb_status_if_changed(proxy, last_usb_status, off_usb);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        return true;
    }
    if let Some((unauth_serial, _)) = all_statuses
        .iter()
        .find(|(_, status)| status == "unauthorized")
    {
        let dev_info = DeviceInfo {
            is_connected: false,
            serial: unauth_serial.clone(),
            model: "Non Autorisé (Déverrouiller l'écran)".to_string(),
            manufacturer: String::new(),
            form_factor: String::new(),
            connection_type: "USB (Autorisation requise)".to_string(),
            android_version: String::new(),
            resolution_summary: String::new(),
            is_tablet: false,
            hw_serial: unauth_serial.clone(),
            wifi_ip: String::new(),
        };
        *disconnect_debounce_count = 0;
        *idle_state_sent = false;
        if last_dev_info.as_ref() != Some(&dev_info) {
            *last_dev_info = Some(dev_info.clone());
            let _ = proxy.send_event(UserEvent::DeviceInfo(dev_info));
        }
        let unauth_usb = UsbDebugStatus {
            state: "unauthorized".to_string(),
            model: String::new(),
            usb_serial: unauth_serial.clone(),
            wifi_serial: String::new(),
            detail: "Câble USB détecté : déverrouillez l'écran de votre appareil et acceptez « Toujours autoriser depuis cet ordinateur ».".to_string(),
        };
        emit_usb_status_if_changed(proxy, last_usb_status, unauth_usb);
        let disc_v = DeviceVitals::disconnected();
        if last_vitals.as_ref() != Some(&disc_v) {
            *last_vitals = Some(disc_v.clone());
            let _ = proxy.send_event(UserEvent::Vitals(disc_v));
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(2000)) => {},
            _ = usb_notify.notified() => {
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
        }
        return true;
    }

    *disconnect_debounce_count += 1;
    if *disconnect_debounce_count < 2 {
        let sleep_ms = if tracked_connected_serials.is_empty() {
            120
        } else {
            2000
        };
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(sleep_ms)) => {},
            _ = usb_notify.notified() => {
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
        }
        return true;
    }

    if !*last_multi_empty_sent || !last_multi_cmp.is_empty() {
        last_multi_cmp.clear();
        *last_multi_empty_sent = true;
        *idle_state_sent = false;
        let _ = proxy.send_event(UserEvent::MultiDevicesList("[]".to_string()));
    }

    let was_connected = {
        let mut s = active_serial.lock().unwrap_or_else(|p| p.into_inner());
        if !s.is_empty() {
            *s = String::new();
            true
        } else {
            false
        }
    };
    if was_connected {
        tracked_connected_serials.clear();
        caches.clear();
        *last_vitals = None;
        *last_dev_info = None;
        *last_mute_state = None;
        let _ = proxy.send_event(UserEvent::Log(
            "[WARN] Appareil déconnecté. En attente de reconnexion USB / Wi-Fi...".into(),
        ));
    }

    if !*idle_state_sent {
        *idle_state_sent = true;
        *last_dev_info = None;
        *last_vitals = None;
        let _ = proxy.send_event(UserEvent::AccountsDetected(vec![]));
        let _ = proxy.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
        let disc_v = DeviceVitals::disconnected();
        if last_vitals.as_ref() != Some(&disc_v) {
            *last_vitals = Some(disc_v.clone());
            let _ = proxy.send_event(UserEvent::Vitals(disc_v));
        }
    }
    let no_usb = UsbDebugStatus {
        state: "not_detected".to_string(),
        model: String::new(),
        usb_serial: String::new(),
        wifi_serial: String::new(),
        detail: "Débogage USB non activé ou aucun câble data détecté.".to_string(),
    };
    emit_usb_status_if_changed(proxy, last_usb_status, no_usb);
    let mirror_now = scrcpy.is_mirror_active();
    if *last_mirror_state != Some(mirror_now) {
        *last_mirror_state = Some(mirror_now);
        let _ = proxy.send_event(UserEvent::MirrorState(mirror_now));
    }
    let screen_now = {
        let cur_ser = active_serial
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if cur_ser.is_empty() {
            false
        } else {
            scrcpy.is_device_screen_off(&cur_ser)
        }
    };
    if *last_screen_state != Some(screen_now) {
        *last_screen_state = Some(screen_now);
        let _ = proxy.send_event(UserEvent::TabletScreenState(screen_now));
    }
    false
}
