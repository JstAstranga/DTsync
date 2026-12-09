use std::time::{SystemTime, UNIX_EPOCH};

use crate::adb::AdbClient;
use crate::scrcpy::ScrcpyManager;
use std::sync::{Arc, Mutex};
use tao::event_loop::EventLoopProxy;

use super::{IpcContext, IpcMessage, UserEvent};

pub mod diagnostics;
pub mod lifecycle;
pub mod power_display;
pub mod wifi_pairing;
pub mod wifi_saved;

pub use diagnostics::check_usb_debug_status;

pub fn handle_device_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        // Power, battery, RAM, DND, screen, audio, rotation
        "toggle_battery_protect"
        | "toggle_bypass_charging"
        | "flush_tablet_ram"
        | "toggle_auto_dnd"
        | "purge_cache"
        | "toggle_tablet_screen"
        | "turn_screen_off"
        | "turn_tablet_screen_off"
        | "toggle_power_button"
        | "power_menu"
        | "power_button"
        | "toggle_power"
        | "power"
        | "toggle_mute"
        | "toggle_auto_rotation"
        | "rotate_screen" => power_display::handle(ctx, action_norm, msg),

        // Device connection lifecycle, mirror, rename, ADB reset
        "disconnect_all"
        | "disconnect_all_devices"
        | "disconnect_device"
        | "pause_device"
        | "resume_device"
        | "remove_device"
        | "forget_device"
        | "delete_device"
        | "refresh_devices"
        | "refresh_accounts"
        | "set_active_device"
        | "select_device"
        | "launch_mirror"
        | "toggle_mirror"
        | "focus_mirror"
        | "stop_mirror"
        | "rename_device"
        | "reset_adb" => lifecycle::handle(ctx, action_norm, msg),

        // Screen capture, recording & instant replay
        "get_capture_status"
        | "choose_capture_dir"
        | "open_capture_file"
        | "open_capture_dir"
        | "screenshot_clipboard"
        | "take_screenshot_clipboard"
        | "take_screenshot"
        | "take_team_screenshots"
        | "start_recording"
        | "stop_recording"
        | "toggle_recording"
        | "set_pc_rec_audio"
        | "toggle_instant_replay"
        | "save_instant_replay" => super::capture::handle_capture_action(ctx, action_norm, msg),

        // 1-click hardware diagnostic
        "run_hardware_diagnostic" => diagnostics::handle(ctx, action_norm, msg),

        // Wi-Fi, QR pairing, LAN scan
        "toggle_wifi_mode"
        | "enable_wifi_mode"
        | "connect_wifi"
        | "wifi_mode"
        | "disconnect_wifi"
        | "disable_wifi_mode"
        | "open_wifi_modal"
        | "detect_wifi_ip"
        | "check_usb_debugging"
        | "test_usb_debugging"
        | "scan_lan_devices"
        | "start_lan_scan"
        | "connect_wifi_direct"
        | "pair_wireless_debugging"
        | "start_qr_pairing"
        | "cancel_qr_pairing" => wifi_pairing::handle(ctx, action_norm, msg),

        // Saved Wi-Fi devices
        "get_saved_devices"
        | "connect_saved_device"
        | "delete_saved_device"
        | "set_device_auto_connect"
        | "toggle_device_auto_connect" => wifi_saved::handle(ctx, action_norm, msg),

        _ => false,
    }
}

pub(super) fn msg_serial(msg: &IpcMessage) -> Option<String> {
    msg.device_serial.clone().or_else(|| msg.serial.clone())
}

pub(super) fn is_wifi_serial(serial: &str) -> bool {
    serial.contains(':') || serial.contains("_adb-tls-connect")
}

pub(super) fn is_usb_serial(serial: &str) -> bool {
    !is_wifi_serial(serial)
}

pub(super) fn split_ip_port(serial: &str) -> (String, u16) {
    let mut parts = serial.split(':');
    let clean_ip = parts.next().unwrap_or_default().trim().to_string();
    let clean_port = parts
        .next()
        .and_then(|p| p.trim().parse::<u16>().ok())
        .unwrap_or(5555);
    (clean_ip, clean_port)
}

pub(super) fn save_wifi_device_record(
    id: &str,
    model: &str,
    ip: String,
    port: u16,
    hw_serial: &str,
) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    crate::adb::wifi::save_or_update_device(crate::adb::wifi::SavedDevice {
        id: id.to_string(),
        name: if model.is_empty() {
            "Tablette Wi-Fi".to_string()
        } else {
            model.to_string()
        },
        model: model.to_string(),
        ip,
        port,
        connection_type: "Wi-Fi".to_string(),
        last_seen: now,
        auto_connect: false,
        hw_serial: hw_serial.to_string(),
    });
}

pub(super) fn emit_saved_devices_list(proxy: &EventLoopProxy<UserEvent>) {
    let saved = crate::adb::wifi::load_saved_devices();
    if let Ok(json) = serde_json::to_string(&saved) {
        let _ = proxy.send_event(UserEvent::SavedDevicesList(json));
    }
}

pub(super) async fn emit_usb_debug_status(
    adb: &AdbClient,
    proxy: &EventLoopProxy<UserEvent>,
) -> super::UsbDebugStatus {
    let status = check_usb_debug_status(adb).await;
    if let Ok(json) = serde_json::to_string(&status) {
        let _ = proxy.send_event(UserEvent::UsbDebugStatus(json));
    }
    status
}

pub(super) async fn finalize_wifi_connected(
    adb: &AdbClient,
    scrcpy: &ScrcpyManager,
    proxy: &EventLoopProxy<UserEvent>,
    serial_target: &Arc<Mutex<String>>,
    wifi_serial: &str,
    paused_devices: Option<&Arc<Mutex<std::collections::HashSet<String>>>>,
) -> crate::adb::device::DeviceInfo {
    scrcpy.unhide_device(wifi_serial);
    let (clean_ip, clean_port) = split_ip_port(wifi_serial);
    if let Some(paused_ref) = paused_devices {
        let mut p = paused_ref.lock().unwrap_or_else(|e| e.into_inner());
        p.remove(wifi_serial);
        p.remove(&clean_ip);
    }
    *serial_target.lock().unwrap_or_else(|e| e.into_inner()) = wifi_serial.to_string();
    let dev_info = adb.get_device_info(wifi_serial).await;
    let _ = proxy.send_event(UserEvent::DeviceInfo(dev_info.clone()));
    save_wifi_device_record(
        wifi_serial,
        &dev_info.model,
        clean_ip,
        clean_port,
        &dev_info.hw_serial,
    );
    emit_saved_devices_list(proxy);
    dev_info
}
