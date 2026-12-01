use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::adb::device::{DeviceInfo, DeviceVitals};
use crate::window;

use super::{
    broadcast_devices_and_accounts, emit_capture_status, report_no_device_reason,
    resolve_serial_async, spawn_scrcpy_log_forwarder, IpcContext, IpcMessage, UserEvent,
};

#[derive(serde::Serialize)]
struct DiagnosticCheckItem {
    label: String,
    status: String,
    detail: String,
}

#[derive(serde::Serialize)]
struct DiagnosticReport {
    summary: String,
    level: String,
    checks: Vec<DiagnosticCheckItem>,
}

pub fn handle_device_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "toggle_battery_protect" => {
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let msg_clone = msg.clone();
            ctx.rt_handle.spawn(async move {
                let serials =
                    super::resolve_target_serials_async(&adb_ref, &scrcpy_ref, &serial_inner, &msg_clone)
                        .await;
                if serials.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour régler la protection batterie.".into(),
                    ));
                    return;
                }
                let active_ser = serial_inner.lock().unwrap_or_else(|p| p.into_inner()).clone();
                let mut refreshed = false;
                for serial in serials {
                    let res = match msg_clone.enabled {
                        Some(target_enabled) => {
                            adb_ref.set_battery_protection_80(&serial, target_enabled).await
                        }
                        None => adb_ref.toggle_battery_protection_80(&serial).await,
                    };
                    match res {
                        Ok(enabled) => {
                            refreshed = true;
                            let msg_txt = if enabled {
                                format!(
                                    "[SUCCESS] Limite charge 80% activée sur {} (efficace câble USB ou chargeur branché ; sans effet en Wi-Fi sur batterie).",
                                    serial
                                )
                            } else {
                                format!(
                                    "[INFO] Limite charge 80% désactivée sur {} (charge normale 100%).",
                                    serial
                                )
                            };
                            let _ = proxy_ref.send_event(UserEvent::Log(msg_txt));
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Réglage batterie impossible ({}) : {}",
                                serial, e
                            )));
                        }
                    }
                }
                if refreshed {
                    super::emit_vitals_snapshot(&adb_ref, &scrcpy_ref, &proxy_ref, &active_ser)
                        .await;
                }
            });
            true
        }
        "disconnect_all" | "disconnect_all_devices" => {
            let scrcpy_ref = ctx.scrcpy.clone();
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_ref = ctx.active_serial.clone();
            scrcpy_ref.suppress_auto_connect(Duration::from_secs(60));
            ctx.rt_handle.spawn(async move {
                let devs = adb_ref.list_devices_async().await.unwrap_or_default();
                for dev in &devs {
                    scrcpy_ref.stop_all_on_device(&dev.serial);
                    if dev.serial.contains(':') || dev.serial.contains('.') {
                        let _ = adb_ref.disable_wifi_mode(Some(&dev.serial)).await;
                    }
                }
                let _ = adb_ref.disable_wifi_mode(None).await;
                *serial_ref.lock().unwrap_or_else(|p| p.into_inner()) = String::new();
                let _ = proxy_ref.send_event(UserEvent::MultiDevicesList("[]".to_string()));
                let _ = proxy_ref.send_event(UserEvent::AccountsDetected(vec![]));
                let _ = proxy_ref.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                let _ = proxy_ref.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                let saved = crate::adb::wifi::load_saved_devices();
                if let Ok(json) = serde_json::to_string(&saved) {
                    let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                }
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[SUCCESS] Tous les appareils ont été déconnectés.".into(),
                ));
            });
            true
        }
        "disconnect_device" | "pause_device" => {
            if let Some(ser) = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .or_else(|| msg.endpoint.clone())
            {
                let scrcpy_ref = ctx.scrcpy.clone();
                let adb_ref = ctx.adb.clone();
                let proxy_ref = ctx.proxy.clone();
                let serial_ref = ctx.active_serial.clone();
                let paused_ref = ctx.paused_devices.clone();
                ctx.rt_handle.spawn(async move {
                    scrcpy_ref.stop_all_on_device(&ser);
                    paused_ref
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(ser.clone());
                    if ser.contains(':') || ser.contains('.') {
                        let _ = adb_ref.disable_wifi_mode(Some(&ser)).await;
                    }
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[DISCONNECT] Appareil {} déconnecté.",
                        ser
                    )));
                    broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, "")
                        .await;
                    let saved = crate::adb::wifi::load_saved_devices();
                    if let Ok(json) = serde_json::to_string(&saved) {
                        let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                    }
                    let remaining = adb_ref.list_devices_async().await.unwrap_or_default();
                    let next_serial = {
                        let mut s = serial_ref.lock().unwrap_or_else(|p| p.into_inner());
                        if *s == ser {
                            let first = remaining
                                .iter()
                                .find(|d| d.serial != ser)
                                .map(|d| d.serial.clone())
                                .unwrap_or_default();
                            *s = first.clone();
                            Some(first)
                        } else {
                            None
                        }
                    };
                    if let Some(next) = next_serial {
                        if next.is_empty() {
                            let _ = proxy_ref.send_event(UserEvent::AccountsDetected(vec![]));
                            let _ = proxy_ref.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                            let _ = proxy_ref.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                        } else {
                            let info = adb_ref.get_device_info(&next).await;
                            let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info));
                        }
                    }
                });
            }
            true
        }
        "resume_device" => {
            if let Some(ser) = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .or_else(|| msg.endpoint.clone())
            {
                ctx.scrcpy.unhide_device(&ser);
                ctx.paused_devices
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&ser);
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Appareil {} réactivé.",
                    ser
                )));
                let adb_ref = ctx.adb.clone();
                let scrcpy_ref = ctx.scrcpy.clone();
                let proxy_ref = ctx.proxy.clone();
                let paused_ref = ctx.paused_devices.clone();
                ctx.rt_handle.spawn(async move {
                    broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &ser).await;
                });
            }
            true
        }
        "remove_device" | "forget_device" | "delete_device" => {
            let explicit_ser = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .or_else(|| msg.endpoint.clone())
                .or_else(|| msg.id.clone())
                .unwrap_or_default()
                .trim()
                .to_string();
            let saved_id = msg.id.clone().unwrap_or_default().trim().to_string();
            if explicit_ser.is_empty() && saved_id.is_empty() {
                return true;
            }
            let ser = if !explicit_ser.is_empty() {
                explicit_ser
            } else {
                saved_id.clone()
            };

            let scrcpy_ref = ctx.scrcpy.clone();
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_ref = ctx.active_serial.clone();
            let paused_ref = ctx.paused_devices.clone();

            ctx.rt_handle.spawn(async move {
                scrcpy_ref.stop_all_on_device(&ser);
                paused_ref
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&ser);

                // Si c'est un câble USB encore branché, le masquer jusqu'au débranchement
                let devs_now = adb_ref.list_devices_async().await.unwrap_or_default();
                let is_plugged_now = devs_now.iter().any(|d| d.serial == ser);
                let dev_info = if is_plugged_now {
                    Some(adb_ref.get_device_info(&ser).await)
                } else {
                    None
                };

                if is_plugged_now && !ser.contains(':') && !ser.contains('.') {
                    scrcpy_ref.hide_device(&ser);
                }

                // Supprimer des appareils Wi-Fi mémorisés + noms personnalisés
                let _ = crate::adb::wifi::delete_saved_device(&ser);
                if !saved_id.is_empty() && saved_id != ser {
                    let _ = crate::adb::wifi::delete_saved_device(&saved_id);
                }
                if let Some(ref info) = dev_info {
                    if !info.hw_serial.is_empty() {
                        let _ = crate::adb::wifi::delete_saved_device(&info.hw_serial);
                    }
                    if !info.wifi_ip.is_empty() {
                        let _ = crate::adb::wifi::delete_saved_device(&info.wifi_ip);
                    }
                }
                let _ = window::save_device_name(&ser, "");

                // Nettoyer aussi les membres d'équipes personnalisées liés à cet appareil
                let mut teams = crate::window::team::load_teams();
                let mut teams_changed = false;
                for team in &mut teams {
                    let before = team.members.len();
                    team.members.retain(|m| {
                        m.device_serial != ser
                            && (saved_id.is_empty() || m.device_serial != saved_id)
                    });
                    if team.members.len() != before {
                        teams_changed = true;
                    }
                }
                if teams_changed && crate::window::team::save_all_teams(&teams).is_ok()
                    && let Ok(t_json) = serde_json::to_string(&teams)
                {
                    let _ = proxy_ref.send_event(UserEvent::TeamsList(t_json));
                }

                if ser.contains(':') || ser.contains('.') {
                    let _ = adb_ref.disable_wifi_mode(Some(&ser)).await;
                } else if let Some(ref info) = dev_info
                    && !info.wifi_ip.is_empty()
                {
                    let _ = adb_ref.disable_wifi_mode(Some(&info.wifi_ip)).await;
                }

                let next_serial = {
                    let remaining: Vec<_> = adb_ref
                        .list_devices_async()
                        .await
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|d| !scrcpy_ref.is_device_hidden(&d.serial))
                        .collect();
                    let mut s = serial_ref.lock().unwrap_or_else(|p| p.into_inner());
                    if *s == ser || s.is_empty() {
                        let next = remaining.first().map(|d| d.serial.clone()).unwrap_or_default();
                        *s = next.clone();
                        next
                    } else {
                        s.clone()
                    }
                };

                broadcast_devices_and_accounts(
                    &adb_ref,
                    &scrcpy_ref,
                    &proxy_ref,
                    &paused_ref,
                    &next_serial,
                )
                .await;

                let saved = crate::adb::wifi::load_saved_devices();
                if let Ok(json) = serde_json::to_string(&saved) {
                    let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                }

                if next_serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                    let _ = proxy_ref.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                } else {
                    let info = adb_ref.get_device_info(&next_serial).await;
                    let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info));
                }

                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Appareil {} supprimé de DTSync.",
                    ser
                )));
            });
            true
        }
        "refresh_devices" | "refresh_accounts" => {
            ctx.accounts_cache_epoch
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let is_device_refresh = action_norm == "refresh_devices";
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                if is_device_refresh {
                    crate::window::tray::notify_usb_rescan_now();
                }
                if is_device_refresh
                    && let Ok((devs, statuses)) = adb_ref.list_devices_and_statuses_async().await
                {
                    if crate::adb::AdbClient::find_offline_serial(&statuses).is_some() {
                        let _ = adb_ref.reconnect_offline_async().await;
                    }
                    let has_usb = statuses
                        .iter()
                        .any(|(s, _)| crate::adb::AdbClient::is_usb_serial(s));
                    if !has_usb
                        && tokio::task::spawn_blocking(
                            crate::adb::AdbClient::has_present_windows_usb_adb_device,
                        )
                        .await
                        .unwrap_or(false)
                    {
                        let wifi_sers: Vec<String> = devs
                            .iter()
                            .filter(|d| !crate::adb::AdbClient::is_usb_serial(&d.serial))
                            .map(|d| d.serial.clone())
                            .collect();
                        let _ = proxy_ref.send_event(UserEvent::Log(
                            "[INFO] Interface USB ADB détectée : actualisation du serveur ADB...".into(),
                        ));
                        let _ = adb_ref.recover_usb_and_preserve_wifi_async(&wifi_sers).await;
                    }
                }
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &serial)
                    .await;
                let saved = crate::adb::wifi::load_saved_devices();
                if let Ok(json) = serde_json::to_string(&saved) {
                    let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                }
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[SUCCESS] Appareils et comptes synchronisés.".into(),
                ));
            });
            true
        }
        "set_active_device" | "select_device" => {
            if let Some(serial) = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && s != "all")
            {
                *ctx.active_serial.lock().unwrap_or_else(|p| p.into_inner()) = serial.clone();
                *ctx.scrcpy.default_serial.lock().unwrap_or_else(|p| p.into_inner()) = Some(serial);
            }
            true
        }
        "launch_mirror" | "toggle_mirror" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let toggle = action_norm == "toggle_mirror";

            ctx.rt_handle.spawn(async move {
                let has_explicit = explicit_ser
                    .as_ref()
                    .is_some_and(|s| !s.trim().is_empty());
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if has_explicit && !serial.is_empty() {
                    *serial_inner.lock().unwrap_or_else(|p| p.into_inner()) = serial.clone();
                }
                if serial.is_empty() {
                    report_no_device_reason(
                        &adb_ref,
                        &proxy_ref,
                        "[WARN] Aucun appareil connecté pour afficher le miroir.",
                    )
                    .await;
                    return;
                }
                if toggle && scrcpy_ref.is_device_mirror_active(&serial) {
                    let _ = scrcpy_ref.stop_mirror(&serial);
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[DEVICE_MIRROR_STATE] {}:false",
                        serial
                    )));
                    let _ = proxy_ref
                        .send_event(UserEvent::MirrorState(scrcpy_ref.is_mirror_active()));
                    let _ = proxy_ref.send_event(UserEvent::TabletScreenState(
                        scrcpy_ref.is_tablet_screen_off(),
                    ));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[INFO] Miroir arrêté pour {}.",
                        serial
                    )));
                    return;
                }
                let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), Some(serial.clone()));
                if let Err(e) = scrcpy_ref.launch_mirror(&serial, Some(log_tx)).await {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ERROR] Erreur lancement miroir {} : {}",
                        serial, e
                    )));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[DEVICE_MIRROR_STATE] {}:false",
                        serial
                    )));
                    let _ = proxy_ref
                        .send_event(UserEvent::MirrorState(scrcpy_ref.is_mirror_active()));
                }
            });
            true
        }
        "stop_mirror" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let serial = explicit_ser.unwrap_or_else(|| {
                ctx.active_serial
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone()
            });
            let _ = ctx.scrcpy.stop_mirror(&serial);
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[DEVICE_MIRROR_STATE] {}:false",
                serial
            )));
            let _ = ctx
                .proxy
                .send_event(UserEvent::MirrorState(ctx.scrcpy.is_mirror_active()));
            let _ = ctx.proxy.send_event(UserEvent::TabletScreenState(
                ctx.scrcpy.is_tablet_screen_off(),
            ));
            let _ = ctx.proxy.send_event(UserEvent::Log(
                "[INFO] Miroir arrêté, écran physique restauré.".into(),
            ));
            true
        }
        "purge_cache" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour vider le cache.".into(),
                    ));
                    return;
                }
                let _ = proxy_ref
                    .send_event(UserEvent::Log("[INFO] Nettoyage du cache en cours...".into()));
                match adb_ref.purge_cache(&serial).await {
                    Ok(mb) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Cache vidé : {} Mo libérés.",
                            mb
                        )));
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec nettoyage cache : {}",
                            e
                        )));
                    }
                }
            });
            true
        }
        "toggle_tablet_screen" | "turn_screen_off" | "turn_tablet_screen_off" => {
            let msg_clone = msg.clone();
            let force_off = matches!(action_norm, "turn_screen_off" | "turn_tablet_screen_off");
            let desired_off = if force_off { msg.enabled != Some(false) } else { false };
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serials =
                    super::resolve_target_serials_async(&adb_ref, &scrcpy_ref, &serial_inner, &msg_clone)
                        .await;
                if serials.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour contrôler l'écran.".into(),
                    ));
                    return;
                }
                for serial in serials {
                    let result = if force_off {
                        if desired_off {
                            scrcpy_ref.turn_tablet_screen_off(&serial).await.map(|_| true)
                        } else {
                            let _ = scrcpy_ref.turn_tablet_screen_on(&serial);
                            Ok(false)
                        }
                    } else {
                        scrcpy_ref.toggle_tablet_screen(&serial).await
                    };
                    match result {
                        Ok(is_off) => {
                            let _ = proxy_ref.send_event(UserEvent::TabletScreenState(is_off));
                            let txt = if is_off {
                                format!("[SUCCESS] Dalle de {} éteinte pendant le jeu PC.", serial)
                            } else {
                                format!("[SUCCESS] Écran de {} rallumé.", serial)
                            };
                            let _ = proxy_ref.send_event(UserEvent::Log(txt));
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Contrôle écran impossible ({}) : {}",
                                serial, e
                            )));
                        }
                    }
                }
            });
            true
        }
        "toggle_power_button" | "power_menu" | "power_button" | "toggle_power" | "power" => {
            let msg_clone = msg.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serials =
                    super::resolve_target_serials_async(&adb_ref, &scrcpy_ref, &serial_inner, &msg_clone)
                        .await;
                for serial in serials {
                    if let Err(e) = adb_ref.toggle_power_button(&serial).await {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Bouton Power ({}) : {}",
                            serial, e
                        )));
                    } else {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Signal Power envoyé à {}.",
                            serial
                        )));
                    }
                }
            });
            true
        }
        "toggle_mute" => {
            let msg_clone = msg.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let target_muted = msg.enabled.unwrap_or(true);
            let mute_ts_ref = ctx.last_mute_toggle_at.clone();
            if let Ok(mut guard) = mute_ts_ref.lock() {
                *guard = Some(std::time::Instant::now());
            }
            ctx.rt_handle.spawn(async move {
                let serials =
                    super::resolve_target_serials_async(&adb_ref, &scrcpy_ref, &serial_inner, &msg_clone)
                        .await;
                let active_ser = serial_inner.lock().unwrap_or_else(|p| p.into_inner()).clone();
                let mut ui_muted: Option<bool> = None;
                for serial in serials {
                    match adb_ref.set_media_muted(&serial, target_muted).await {
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Contrôle son ({}) : {}",
                                serial, e
                            )));
                        }
                        Ok(real_muted) => {
                            if serial == active_ser || ui_muted.is_none() {
                                ui_muted = Some(real_muted);
                            }
                            let label = if real_muted { "coupé" } else { "réactivé" };
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Son de {} {}.",
                                serial, label
                            )));
                        }
                    }
                }
                if let Ok(mut guard) = mute_ts_ref.lock() {
                    *guard = Some(std::time::Instant::now());
                }
                if let Some(muted) = ui_muted {
                    let _ = proxy_ref.send_event(UserEvent::MuteState(muted));
                }
            });
            true
        }
        "toggle_auto_rotation" => {
            let msg_clone = msg.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let enabled = msg.enabled.unwrap_or(true);
            ctx.rt_handle.spawn(async move {
                let serials =
                    super::resolve_target_serials_async(&adb_ref, &scrcpy_ref, &serial_inner, &msg_clone)
                        .await;
                for serial in serials {
                    let _ = adb_ref.set_auto_rotation(&serial, enabled).await;
                    let (auto_rot, _) = adb_ref.get_screen_rotation(&serial).await;
                    let _ = proxy_ref.send_event(UserEvent::AutoRotationState(auto_rot));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[INFO] Rotation automatique ({}) : {}.",
                        serial,
                        if auto_rot { "Activée" } else { "Désactivée" }
                    )));
                }
            });
            true
        }
        "rotate_screen" => {
            let msg_clone = msg.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let rot = msg.rotation.unwrap_or(0);
            ctx.rt_handle.spawn(async move {
                let serials =
                    super::resolve_target_serials_async(&adb_ref, &scrcpy_ref, &serial_inner, &msg_clone)
                        .await;
                let deg = match rot {
                    0 => "Portrait",
                    1 => "Paysage (90°)",
                    2 => "Portrait inversé",
                    _ => "Paysage inversé",
                };
                for serial in serials {
                    let _ = adb_ref.rotate_screen(&serial, rot).await;
                    let _ = proxy_ref.send_event(UserEvent::AutoRotationState(false));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[INFO] Orientation ({}) réglée : {}.",
                        serial, deg
                    )));
                }
            });
            true
        }
        "rename_device" => {
            let target_serial = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .unwrap_or_default();
            let custom_name = msg.custom_name.as_deref().unwrap_or_default();
            if !target_serial.is_empty() {
                let _ = window::save_device_name(&target_serial, custom_name);
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[ACTION] Appareil renommé : {}",
                    custom_name
                )));
                let adb_ref = ctx.adb.clone();
                let scrcpy_ref = ctx.scrcpy.clone();
                let proxy_ref = ctx.proxy.clone();
                let paused_ref = ctx.paused_devices.clone();
                ctx.rt_handle.spawn(async move {
                    broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &target_serial).await;
                });
            }
            true
        }
        "reset_adb" => {
            crate::window::tray::notify_usb_rescan_now();
            let _ = ctx.proxy.send_event(UserEvent::Log(
                "Relance ADB et détection des périphériques USB / souris...".into(),
            ));
            let serial_target = ctx.active_serial.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            ctx.rt_handle.spawn(async move {
                let mouse = window::detect_connected_mouse();
                let _ = proxy_ref.send_event(UserEvent::MouseInfo(mouse));
                let _ = adb_ref.reconnect_offline_async().await;
                let mut devs = adb_ref.list_devices_async().await.unwrap_or_default();
                if devs.is_empty() {
                    let _ = adb_ref.restart_adb_server_async().await;
                    devs = adb_ref.list_devices_async().await.unwrap_or_default();
                }
                if let Some(first) = devs.first() {
                    *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = first.serial.clone();
                    let dev_info = adb_ref.get_device_info(&first.serial).await;
                    let _ = proxy_ref.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                    broadcast_devices_and_accounts(
                        &adb_ref,
                        &scrcpy_ref,
                        &proxy_ref,
                        &paused_ref,
                        &first.serial,
                    )
                    .await;
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[SUCCESS] {} détecté : {} ({}).",
                        dev_info.form_factor, dev_info.model, dev_info.connection_type
                    )));
                } else {
                    *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = String::new();
                    let _ = proxy_ref.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                    let _ = proxy_ref.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil détecté via USB ou Wi-Fi.".into(),
                    ));
                }
            });
            true
        }
        // ==================== SCREEN CAPTURE & RECORDING ====================
        "get_capture_status" => {
            emit_capture_status(ctx);
            true
        }
        "choose_capture_dir" => {
            let ctx_c = ctx.clone();
            ctx.rt_handle.spawn(async move {
                match ctx_c.capture.ensure_capture_dir(true).await {
                    Ok(Some(dir)) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Dossier de sauvegarde enregistré : {}",
                            dir.display()
                        )));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Impossible de choisir le dossier : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "open_capture_file" => {
            let status = ctx.capture.status_payload();
            if let Some(ref last_file) = status.last_screenshot_file {
                crate::capture::open_file_in_viewer(std::path::Path::new(last_file));
            } else if let Some(dir) = crate::capture::CaptureManager::get_saved_capture_dir() {
                crate::capture::open_folder_in_explorer(&dir);
            }
            true
        }
        "open_capture_dir" => {
            if let Some(dir) = crate::capture::CaptureManager::get_saved_capture_dir() {
                crate::capture::open_folder_in_explorer(&dir);
            } else {
                let ctx_c = ctx.clone();
                ctx.rt_handle.spawn(async move {
                    if let Ok(Some(dir)) = ctx_c.capture.ensure_capture_dir(true).await {
                        crate::capture::open_folder_in_explorer(&dir);
                    }
                    emit_capture_status(&ctx_c);
                });
            }
            true
        }
        "screenshot_clipboard" | "take_screenshot_clipboard" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let target_slot = msg.slot;
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;
                match ctx_c
                    .capture
                    .take_screenshot_to_clipboard(&ctx_c.adb, &serial, target_slot)
                    .await
                {
                    Ok(()) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[SUCCESS] Capture copiée dans le presse-papiers (Ctrl+V).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Capture presse-papiers impossible : {}",
                            e
                        )));
                    }
                }
            });
            true
        }
        "take_screenshot" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let target_slot = msg.slot;
            let ask_folder = msg.ask_folder.unwrap_or(false);
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;
                match ctx_c
                    .capture
                    .take_screenshot(&ctx_c.adb, &serial, target_slot, ask_folder)
                    .await
                {
                    Ok(Some(path)) => {
                        let p_str = path.display().to_string();
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Capture d'écran enregistrée : {}",
                            p_str
                        )));
                        let _ = ctx_c.proxy.send_event(UserEvent::CaptureSaved {
                            path: p_str,
                            count: 1,
                        });
                    }
                    Ok(None) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[INFO] Capture annulée (aucun dossier sélectionné).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Capture impossible : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "take_team_screenshots" => {
            let ctx_c = ctx.clone();
            ctx.rt_handle.spawn(async move {
                let active_entries: Vec<(String, u8)> = {
                    let procs = ctx_c
                        .scrcpy
                        .active_device_processes
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    procs
                        .iter()
                        .filter(|(_, pid)| crate::scrcpy::process::is_pid_alive(**pid))
                        .map(|((ser, uid), _)| {
                            let slot = ctx_c.scrcpy.get_account_slot_for_device(ser, *uid);
                            (ser.clone(), slot)
                        })
                        .collect()
                };
                if active_entries.is_empty() {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[WARN] Aucune fenêtre active à capturer pour l'équipe.".into(),
                    ));
                    return;
                }
                let mut ok_count = 0usize;
                let mut last_path = String::new();
                for (ser, slot) in active_entries {
                    if let Ok(Some(path)) = ctx_c
                        .capture
                        .take_screenshot(&ctx_c.adb, &ser, Some(slot), false)
                        .await
                    {
                        ok_count += 1;
                        last_path = path.display().to_string();
                    }
                }
                if ok_count > 0 {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                        "[SUCCESS] {} capture(s) d'équipe enregistrée(s).",
                        ok_count
                    )));
                    let _ = ctx_c.proxy.send_event(UserEvent::CaptureSaved {
                        path: last_path,
                        count: ok_count,
                    });
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "start_recording" | "stop_recording" | "toggle_recording" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let ask_folder = msg.ask_folder.unwrap_or(false);
            let req_user_id = msg.user_id;
            let action = action_norm.to_string();
            ctx.rt_handle.spawn(async move {
                let want_stop = action == "stop_recording"
                    || (action == "toggle_recording" && ctx_c.capture.is_recording());
                if want_stop {
                    if let Some(saved_file) = ctx_c.capture.stop_recording() {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Vidéo enregistrée : {}",
                            saved_file
                        )));
                    }
                    emit_capture_status(&ctx_c);
                    return;
                }

                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;
                if serial.is_empty() {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[WARN] Connectez un appareil avant de démarrer un enregistrement.".into(),
                    ));
                    return;
                }
                let target_display = req_user_id.and_then(|uid| {
                    ctx_c
                        .scrcpy
                        .active_device_displays
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .get(&(serial.clone(), uid))
                        .copied()
                }).or_else(|| {
                    #[cfg(windows)]
                    {
                        let fg = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
                        if !fg.is_null() {
                            let mut fg_pid = 0u32;
                            unsafe {
                                windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, &mut fg_pid);
                            }
                            let procs = ctx_c
                                .scrcpy
                                .active_device_processes
                                .lock()
                                .unwrap_or_else(|p| p.into_inner());
                            if let Some((key, _)) = procs.iter().find(|((ser, _), pid)| ser == &serial && **pid == fg_pid) {
                                return ctx_c
                                    .scrcpy
                                    .active_device_displays
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .get(key)
                                    .copied();
                            }
                        }
                    }
                    None
                });
                let with_audio = ctx_c.scrcpy.get_comfort_options().audio_focus_mode != "off";
                match ctx_c
                    .capture
                    .start_recording_with_options(
                        &ctx_c.scrcpy.scrcpy_path,
                        &ctx_c.adb,
                        &serial,
                        ask_folder,
                        target_display,
                        with_audio,
                    )
                    .await
                {
                    Ok(Some(path)) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ACTION] Enregistrement vidéo démarré : {}",
                            path.display()
                        )));
                    }
                    Ok(None) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[INFO] Enregistrement annulé (aucun dossier sélectionné).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Impossible d'enregistrer l'écran : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        // ==================== 1-CLICK HARDWARE DIAGNOSTIC ====================
        "run_hardware_diagnostic" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            ctx.rt_handle.spawn(async move {
                let (devs, statuses) = ctx_c
                    .adb
                    .list_devices_and_statuses_async()
                    .await
                    .unwrap_or_default();
                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;

                let mut checks = Vec::new();
                let mut worst = "ok";

                if devs.is_empty() {
                    worst = if statuses.iter().any(|(_, st)| st == "unauthorized") {
                        "warn"
                    } else {
                        "err"
                    };
                    let detail = if statuses.iter().any(|(_, st)| st == "unauthorized") {
                        "Appareil branché mais en attente d'autorisation sur l'écran Android.".to_string()
                    } else {
                        "Aucun câble USB ou session Wi-Fi détectée.".to_string()
                    };
                    checks.push(DiagnosticCheckItem {
                        label: "Liaison appareil".to_string(),
                        status: worst.to_string(),
                        detail,
                    });
                } else {
                    let info = ctx_c.adb.get_device_info(&serial).await;
                    let vitals = ctx_c.adb.get_vitals(&serial).await;

                    let is_wifi = serial.contains(':') || serial.contains('.');
                    let link_status = if is_wifi {
                        if vitals.latency_ms.unwrap_or(0) > 25 {
                            worst = "warn";
                            "warn"
                        } else {
                            "ok"
                        }
                    } else if info.connection_type.contains("2.0") {
                        worst = "warn";
                        "warn"
                    } else {
                        "ok"
                    };
                    checks.push(DiagnosticCheckItem {
                        label: "Connexion & Débit".to_string(),
                        status: link_status.to_string(),
                        detail: format!(
                            "{} · Latence {}",
                            info.connection_type,
                            vitals
                                .latency_ms
                                .map(|l| format!("{} ms", l))
                                .unwrap_or_else(|| "--".to_string())
                        ),
                    });

                    let temp = vitals.temperature_c.unwrap_or(0.0);
                    let therm_status = if temp >= 41.0 {
                        worst = "warn";
                        "warn"
                    } else {
                        "ok"
                    };
                    checks.push(DiagnosticCheckItem {
                        label: "Température & Batterie".to_string(),
                        status: therm_status.to_string(),
                        detail: format!(
                            "{} · Batterie {}{}",
                            if temp > 0.0 {
                                format!("{:.1} °C", temp)
                            } else {
                                "-- °C".to_string()
                            },
                            vitals
                                .battery_percent
                                .map(|b| format!("{}%", b))
                                .unwrap_or_else(|| "--".to_string()),
                            if temp >= 40.0 {
                                " (Pensez au Bypass 80% et à éteindre la dalle)"
                            } else {
                                ""
                            }
                        ),
                    });

                    if info.manufacturer.to_lowercase().contains("xiaomi")
                        || info.manufacturer.to_lowercase().contains("poco")
                        || info.manufacturer.to_lowercase().contains("redmi")
                    {
                        checks.push(DiagnosticCheckItem {
                            label: "Réglage Xiaomi / HyperOS".to_string(),
                            status: "ok".to_string(),
                            detail: "Pensez à laisser « Débogage USB (paramètres de sécurité) » activé pour que les clics souris passent.".to_string(),
                        });
                    }
                }

                let active_count = ctx_c
                    .scrcpy
                    .active_device_processes
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .len();
                checks.push(DiagnosticCheckItem {
                    label: "Sessions ouvertes".to_string(),
                    status: "ok".to_string(),
                    detail: format!("{} fenêtre(s) de jeu active(s)", active_count),
                });

                let summary = match worst {
                    "ok" => "Système prêt pour jouer dans de bonnes conditions.",
                    "warn" => "Quelques points à surveiller ci-dessous.",
                    _ => "Aucun appareil prêt : vérifiez le câble ou le Wi-Fi.",
                }
                .to_string();

                let report = DiagnosticReport {
                    summary,
                    level: worst.to_string(),
                    checks,
                };
                if let Ok(json) = serde_json::to_string(&report) {
                    let _ = ctx_c.proxy.send_event(UserEvent::DiagnosticResult(json));
                }
            });
            true
        }
        // ==================== WI-FI, QR, LAN, SAVED DEVICES ====================
        "toggle_wifi_mode" | "enable_wifi_mode" | "connect_wifi" | "wifi_mode"
        | "disconnect_wifi" | "disable_wifi_mode" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();
            let action = action_norm.to_string();

            ctx.rt_handle.spawn(async move {
                let devs = adb_ref.list_devices_async().await.unwrap_or_default();
                let current_serial = serial_target.lock().unwrap_or_else(|p| p.into_inner()).clone();
                let preferred_serial = explicit_ser
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| current_serial.clone());
                let is_wifi_ser = |s: &str| s.contains(':') || s.contains("_adb-tls-connect");
                let active_wifi_dev = devs
                    .iter()
                    .find(|d| d.serial == preferred_serial && is_wifi_ser(&d.serial))
                    .or_else(|| devs.iter().find(|d| is_wifi_ser(&d.serial)))
                    .map(|d| d.serial.clone());
                let active_usb_dev = devs
                    .iter()
                    .find(|d| d.serial == preferred_serial && !is_wifi_ser(&d.serial))
                    .or_else(|| devs.iter().find(|d| !is_wifi_ser(&d.serial)))
                    .map(|d| d.serial.clone());
                let is_wifi_connected = if is_wifi_ser(&preferred_serial) {
                    devs.iter().any(|d| d.serial == preferred_serial) || current_serial == preferred_serial
                } else if devs.iter().any(|d| d.serial == preferred_serial && !is_wifi_ser(&d.serial)) {
                    false
                } else {
                    active_wifi_dev.is_some() || is_wifi_ser(&current_serial)
                };
                let is_explicit_disconnect =
                    action == "disconnect_wifi" || action == "disable_wifi_mode";

                if is_explicit_disconnect || (action.contains("toggle") && is_wifi_connected) {
                    let wifi_endpoint = active_wifi_dev.or_else(|| {
                        if is_wifi_ser(&current_serial) {
                            Some(current_serial.clone())
                        } else {
                            None
                        }
                    });
                    match adb_ref.disable_wifi_mode(wifi_endpoint.as_deref()).await {
                        Ok(disc_msg) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Wi-Fi déconnecté ({}).",
                                disc_msg
                            )));
                            let next_serial = adb_ref
                                .list_devices_async()
                                .await
                                .unwrap_or_default()
                                .into_iter()
                                .find(|d| !is_wifi_ser(&d.serial))
                                .map(|d| d.serial)
                                .unwrap_or_default();
                            *serial_target.lock().unwrap_or_else(|p| p.into_inner()) =
                                next_serial.clone();
                            if !next_serial.is_empty() {
                                let info = adb_ref.get_device_info(&next_serial).await;
                                let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info));
                            } else {
                                let _ = proxy_ref.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                                let _ = proxy_ref.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                            }
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec déconnexion Wi-Fi : {}",
                                e
                            )));
                        }
                    }
                    return;
                }

                if let Some(usb_serial) = active_usb_dev {
                    *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = usb_serial.clone();
                    match adb_ref.enable_wifi_mode(&usb_serial).await {
                        Ok(wifi_serial) => {
                            *serial_target.lock().unwrap_or_else(|p| p.into_inner()) =
                                wifi_serial.clone();
                            let info = adb_ref.get_device_info(&wifi_serial).await;
                            let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info.clone()));
                            let (clean_ip, clean_port) = split_ip_port(&wifi_serial);
                            save_wifi_device_record(&wifi_serial, &info.model, clean_ip, clean_port, &info.hw_serial);
                            let saved = crate::adb::wifi::load_saved_devices();
                            if let Ok(json) = serde_json::to_string(&saved) {
                                let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                            }
                            broadcast_devices_and_accounts(
                                &adb_ref,
                                &scrcpy_ref,
                                &proxy_ref,
                                &paused_ref,
                                &wifi_serial,
                            )
                            .await;
                            let status = check_usb_debug_status(&adb_ref).await;
                            if let Ok(json) = serde_json::to_string(&status) {
                                let _ = proxy_ref.send_event(UserEvent::UsbDebugStatus(json));
                            }
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Wi-Fi actif sur {} : vous pouvez débrancher le câble USB.",
                                wifi_serial
                            )));
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec activation Wi-Fi : {}",
                                e
                            )));
                        }
                    }
                } else if let Some(wifi_serial) = adb_ref.try_auto_reconnect().await {
                    *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = wifi_serial.clone();
                    let info = adb_ref.get_device_info(&wifi_serial).await;
                    let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[SUCCESS] Reconnecté en Wi-Fi à {}.",
                        wifi_serial
                    )));
                } else {
                    if let Some(ip) = adb_ref.detect_wifi_ip("").await {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!("[WIFI_IP:{}]", ip)));
                    }
                    let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_OPEN]".into()));
                }
            });
            true
        }
        "open_wifi_modal" | "detect_wifi_ip" => {
            let adb_ref = ctx.adb.clone();
            let serial_str = ctx
                .active_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let proxy_ref = ctx.proxy.clone();
            let open_after = action_norm == "open_wifi_modal";
            ctx.rt_handle.spawn(async move {
                if let Some(ip) = adb_ref.detect_wifi_ip(&serial_str).await {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!("[WIFI_IP:{}]", ip)));
                }
                let usb_status = check_usb_debug_status(&adb_ref).await;
                if let Ok(json) = serde_json::to_string(&usb_status) {
                    let _ = proxy_ref.send_event(UserEvent::UsbDebugStatus(json));
                }
                if open_after {
                    let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_OPEN]".into()));
                }
            });
            true
        }
        "check_usb_debugging" | "test_usb_debugging" => {
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                let status = check_usb_debug_status(&adb_ref).await;
                if let Ok(json) = serde_json::to_string(&status) {
                    let _ = proxy_ref.send_event(UserEvent::UsbDebugStatus(json));
                }
                let log_msg = match status.state.as_str() {
                    "usb_ready" => format!("[SUCCESS] Test USB : {}", status.detail),
                    "wifi_only" => format!("[INFO] Test USB : {}", status.detail),
                    "unauthorized" | "offline" => format!("[WARN] Test USB : {}", status.detail),
                    _ => "[WARN] Test USB : Débogage USB non détecté. Vérifiez le câble et les Options développeur.".to_string(),
                };
                let _ = proxy_ref.send_event(UserEvent::Log(log_msg));
            });
            true
        }
        "scan_lan_devices" | "start_lan_scan" => {
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[ACTION] Recherche des appareils sur le réseau Wi-Fi local...".into(),
                ));
                let devices = adb_ref.scan_lan_devices().await;
                let count = devices.len();
                let open_count = devices.iter().filter(|d| d.is_adb_open).count();
                let json = serde_json::to_string(&devices).unwrap_or_else(|_| "[]".to_string());
                let _ = proxy_ref.send_event(UserEvent::LanScanResults(json));
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Scan Wi-Fi terminé : {} appareil(s) détecté(s) ({} prêt(s)).",
                    count, open_count
                )));
            });
            true
        }
        "connect_wifi_direct" => {
            let endpoint = msg
                .endpoint
                .clone()
                .or_else(|| msg.ip.as_ref().map(|ip| format!("{}:{}", ip.trim(), msg.port.unwrap_or(5555))))
                .unwrap_or_default();
            let valid_endpoint = endpoint.trim().split_once(':').is_some_and(|(ip, p)| {
                crate::adb::wifi::is_valid_ipv4(ip) && p.parse::<u16>().is_ok_and(|port| port > 0)
            });
            if !valid_endpoint {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Saisissez une adresse IPv4 et un port valides (ex. 192.168.1.50:5555).".into(),
                ));
                return true;
            }
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                scrcpy_ref.clear_auto_connect_suppression();
                scrcpy_ref.unhide_device(&endpoint);
                match adb_ref.connect_wifi_endpoint(&endpoint).await {
                    Ok(wifi_serial) => {
                        scrcpy_ref.unhide_device(&wifi_serial);
                        *serial_target.lock().unwrap_or_else(|p| p.into_inner()) =
                            wifi_serial.clone();
                        let dev_info = adb_ref.get_device_info(&wifi_serial).await;
                        let _ = proxy_ref.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                        let (clean_ip, clean_port) = split_ip_port(&wifi_serial);
                        save_wifi_device_record(&wifi_serial, &dev_info.model, clean_ip, clean_port, &dev_info.hw_serial);
                        let saved = crate::adb::wifi::load_saved_devices();
                        if let Ok(json) = serde_json::to_string(&saved) {
                            let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                        }
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Connecté en Wi-Fi à {}.",
                            wifi_serial
                        )));
                        let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Connexion Wi-Fi échouée ({}) : {}",
                            endpoint, e
                        )));
                    }
                }
            });
            true
        }
        "pair_wireless_debugging" => {
            let ip_clean = msg.ip.clone().unwrap_or_default().trim().to_string();
            if !crate::adb::wifi::is_valid_ipv4(&ip_clean) {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Saisissez une adresse IPv4 valide.".into(),
                ));
                return true;
            }
            let pair_port = msg.pair_port.unwrap_or(5555);
            let connect_port = msg.port.unwrap_or(pair_port);
            let code = msg.code.clone().unwrap_or_default();
            if pair_port == 0 || !code.trim().chars().all(|c| c.is_ascii_digit()) || code.trim().len() < 4 {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Port ou code d'appairage invalide.".into(),
                ));
                return true;
            }
            let pair_endpoint = format!("{}:{}", ip_clean, pair_port);
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();

            ctx.rt_handle.spawn(async move {
                match adb_ref.pair_wireless_device(&pair_endpoint, &code).await {
                    Ok(_) => {
                        let mut candidates = Vec::new();
                        for _attempt in 0..4 {
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            let mut mdns_cmd = tokio::process::Command::new(&adb_ref.adb_path);
                            #[cfg(windows)]
                            mdns_cmd.creation_flags(0x08000000);
                            mdns_cmd.stdin(std::process::Stdio::null());
                            mdns_cmd.kill_on_drop(true);
                            mdns_cmd.arg("mdns").arg("services");
                            if let Ok(Ok(mdns_out)) = tokio::time::timeout(Duration::from_secs(3), mdns_cmd.output()).await {
                                let stdout = String::from_utf8_lossy(&mdns_out.stdout);
                                for (_n, m_ip, m_port) in crate::adb::wifi::parse_mdns_services(&stdout) {
                                    if m_ip == ip_clean && m_port != pair_port {
                                        let ep = format!("{}:{}", m_ip, m_port);
                                        if !candidates.contains(&ep) {
                                            candidates.push(ep);
                                        }
                                    }
                                }
                            }
                            if !candidates.is_empty() {
                                break;
                            }
                        }
                        if connect_port != 0 && connect_port != pair_port && connect_port != 5555 {
                            let custom_ep = format!("{}:{}", ip_clean, connect_port);
                            if !candidates.contains(&custom_ep) {
                                candidates.push(custom_ep);
                            }
                        }
                        let ep_5555 = format!("{}:5555", ip_clean);
                        if !candidates.contains(&ep_5555) {
                            candidates.push(ep_5555);
                        }
                        let mut connected = None;
                        for ep in &candidates {
                            if let Ok(ser) = adb_ref.connect_wifi_endpoint(ep).await {
                                connected = Some(ser);
                                break;
                            }
                        }
                        if connected.is_none()
                            && let Ok(devs) = adb_ref.list_devices_async().await
                        {
                            connected = devs.into_iter().find(|d| d.serial.contains(&ip_clean)).map(|d| d.serial);
                        }
                        if let Some(wifi_serial) = connected {
                            *serial_target.lock().unwrap_or_else(|p| p.into_inner()) =
                                wifi_serial.clone();
                            let dev_info = adb_ref.get_device_info(&wifi_serial).await;
                            let _ = proxy_ref.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                            let (clean_ip, clean_port) = split_ip_port(&wifi_serial);
                            save_wifi_device_record(&wifi_serial, &dev_info.model, clean_ip, clean_port, &dev_info.hw_serial);
                            let saved = crate::adb::wifi::load_saved_devices();
                            if let Ok(json) = serde_json::to_string(&saved) {
                                let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                            }
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Appairé et connecté en Wi-Fi à {}.",
                                wifi_serial
                            )));
                            let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                        } else {
                            let _ = proxy_ref.send_event(UserEvent::Log(
                                "[ERROR] Appairé mais port de connexion introuvable. Vérifiez que le débogage sans fil reste activé.".into(),
                            ));
                        }
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec appairage Wi-Fi : {}",
                            e
                        )));
                    }
                }
            });
            true
        }
        "start_qr_pairing" => {
            ctx.qr_pairing_active
                .store(false, std::sync::atomic::Ordering::Relaxed);
            let my_seq = ctx
                .qr_pairing_seq
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                + 1;
            let seq_flag = ctx.qr_pairing_seq.clone();
            let (service, pwd, payload) = crate::adb::wifi::generate_qr_pairing_payload();
            let svg = crate::adb::wifi::generate_qr_svg(&payload).unwrap_or_default();
            let _ = ctx.proxy.send_event(UserEvent::QrPairingSvg {
                service: service.clone(),
                password: pwd.clone(),
                svg,
            });
            let _ = ctx
                .proxy
                .send_event(UserEvent::QrPairingStatus("waiting".to_string()));
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[QR-CODE] Session d'appairage ouverte (Service : {}, Code : ******).",
                service
            )));

            let adb_path = ctx.adb.adb_path.clone();
            let proxy_task = ctx.proxy.clone();
            let adb_task = ctx.adb.clone();
            let scrcpy_task = ctx.scrcpy.clone();
            let serial_target = ctx.active_serial.clone();
            let paused_task = ctx.paused_devices.clone();
            ctx.qr_pairing_active
                .store(true, std::sync::atomic::Ordering::Relaxed);
            let run_flag = ctx.qr_pairing_active.clone();

            ctx.rt_handle.spawn(async move {
                let start = std::time::Instant::now();
                let mut found = None;
                while run_flag.load(std::sync::atomic::Ordering::Relaxed)
                    && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                    && start.elapsed().as_secs() < 120
                {
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                    if !run_flag.load(std::sync::atomic::Ordering::Relaxed)
                        || seq_flag.load(std::sync::atomic::Ordering::SeqCst) != my_seq
                    {
                        break;
                    }
                    let mut cmd = tokio::process::Command::new(&adb_path);
                    #[cfg(windows)]
                    cmd.creation_flags(0x08000000);
                    cmd.stdin(std::process::Stdio::null());
                    cmd.kill_on_drop(true);
                    cmd.arg("mdns").arg("services");
                    if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(3), cmd.output()).await {
                        let txt = String::from_utf8_lossy(&out.stdout);
                        for (s_name, ip, port) in crate::adb::wifi::parse_mdns_pairing_services(&txt) {
                            if s_name.contains(&service) {
                                found = Some((ip, port));
                                break;
                            }
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }

                if let Some((target_ip, target_port)) = found
                    && run_flag.load(std::sync::atomic::Ordering::Relaxed)
                    && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                {
                    let _ = proxy_task.send_event(UserEvent::QrPairingStatus("pairing".to_string()));
                    let mut pair_cmd = tokio::process::Command::new(&adb_path);
                    #[cfg(windows)]
                    pair_cmd.creation_flags(0x08000000);
                    pair_cmd.stdin(std::process::Stdio::null());
                    pair_cmd.kill_on_drop(true);
                    pair_cmd
                        .arg("pair")
                        .arg(format!("{}:{}", target_ip, target_port))
                        .arg(&pwd);
                    let is_paired = tokio::time::timeout(Duration::from_secs(8), pair_cmd.output())
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                        .is_some_and(|res| {
                            let combined = format!(
                                "{} {}",
                                String::from_utf8_lossy(&res.stdout),
                                String::from_utf8_lossy(&res.stderr)
                            )
                            .to_lowercase();
                            combined.contains("successfully paired") || combined.contains("already paired")
                        });

                    if is_paired
                        && run_flag.load(std::sync::atomic::Ordering::Relaxed)
                        && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                    {
                        let _ = proxy_task
                            .send_event(UserEvent::QrPairingStatus("connecting".to_string()));
                        let mut connect_port = 5555u16;
                        for _attempt in 0..4 {
                            tokio::time::sleep(Duration::from_millis(750)).await;
                            let mut mdns_cmd = tokio::process::Command::new(&adb_path);
                            #[cfg(windows)]
                            mdns_cmd.creation_flags(0x08000000);
                            mdns_cmd.stdin(std::process::Stdio::null());
                            mdns_cmd.kill_on_drop(true);
                            mdns_cmd.arg("mdns").arg("services");
                            let mut found_port = false;
                            if let Ok(Ok(m_out)) = tokio::time::timeout(Duration::from_secs(3), mdns_cmd.output()).await {
                                let m_txt = String::from_utf8_lossy(&m_out.stdout);
                                for line in m_txt.lines() {
                                    if line.contains("_adb-tls-connect") && line.contains(&target_ip) {
                                        for p in line.split_whitespace() {
                                            if let Some((ip, port_s)) = p.split_once(':')
                                                && ip == target_ip
                                                && let Ok(cp) = port_s.parse::<u16>()
                                            {
                                                connect_port = cp;
                                                found_port = true;
                                            }
                                        }
                                    }
                                }
                            }
                            if found_port {
                                break;
                            }
                        }

                        if !run_flag.load(std::sync::atomic::Ordering::Relaxed)
                            || seq_flag.load(std::sync::atomic::Ordering::SeqCst) != my_seq
                        {
                            return;
                        }
                        let endpoint = format!("{}:{}", target_ip, connect_port);
                        scrcpy_task.unhide_device(&endpoint);
                        match adb_task.connect_wifi_endpoint(&endpoint).await {
                            Ok(connected_ep) => {
                                scrcpy_task.unhide_device(&connected_ep);
                                *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = connected_ep.clone();
                                let dev_info = adb_task.get_device_info(&connected_ep).await;
                                let _ = proxy_task.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                                let (clean_ip, clean_port) = split_ip_port(&connected_ep);
                                save_wifi_device_record(&connected_ep, &dev_info.model, clean_ip, clean_port, &dev_info.hw_serial);
                                let saved = crate::adb::wifi::load_saved_devices();
                                if let Ok(json) = serde_json::to_string(&saved) {
                                    let _ = proxy_task.send_event(UserEvent::SavedDevicesList(json));
                                }
                                let _ = proxy_task.send_event(UserEvent::QrPairingStatus("success".to_string()));
                                tokio::time::sleep(Duration::from_millis(1000)).await;
                                let _ = proxy_task.send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                                broadcast_devices_and_accounts(
                                    &adb_task,
                                    &scrcpy_task,
                                    &proxy_task,
                                    &paused_task,
                                    &connected_ep,
                                )
                                .await;
                            }
                            Err(e) => {
                                let _ = proxy_task.send_event(UserEvent::Log(format!(
                                    "[ERROR] Appairage QR réussi, mais connexion Wi-Fi à {} impossible : {}",
                                    endpoint, e
                                )));
                                let _ = proxy_task.send_event(UserEvent::QrPairingStatus("error".to_string()));
                            }
                        }
                    } else if run_flag.load(std::sync::atomic::Ordering::Relaxed)
                        && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                    {
                        let _ = proxy_task.send_event(UserEvent::QrPairingStatus("error".to_string()));
                    }
                }
            });
            true
        }
        "cancel_qr_pairing" => {
            ctx.qr_pairing_active
                .store(false, std::sync::atomic::Ordering::Relaxed);
            true
        }
        "get_saved_devices" => {
            let saved = crate::adb::wifi::load_saved_devices();
            if let Ok(json) = serde_json::to_string(&saved) {
                let _ = ctx.proxy.send_event(UserEvent::SavedDevicesList(json));
            }
            true
        }
        "connect_saved_device" => {
            let ip = msg.ip.clone().unwrap_or_default();
            let port = msg.port.unwrap_or(5555);
            let trimmed = ip.trim();
            if trimmed.is_empty() {
                return true;
            }
            let (raw_host, _) = split_ip_port(trimmed);
            if !crate::adb::wifi::is_valid_ipv4(&raw_host) {
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[ERROR] Adresse IP invalide pour reconnexion Wi-Fi : '{}'",
                    trimmed
                )));
                return true;
            }
            let endpoint = if trimmed.contains(':') {
                trimmed.to_string()
            } else {
                format!("{}:{}", trimmed, port)
            };
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();
            let paused_ref = ctx.paused_devices.clone();
            let scrcpy_ref = ctx.scrcpy.clone();

            ctx.rt_handle.spawn(async move {
                scrcpy_ref.clear_auto_connect_suppression();
                scrcpy_ref.unhide_device(&endpoint);
                match adb_ref.connect_wifi_endpoint(&endpoint).await {
                    Ok(wifi_serial) => {
                        scrcpy_ref.unhide_device(&wifi_serial);
                        let (clean_ip, clean_port) = split_ip_port(&wifi_serial);
                        {
                            let mut p = paused_ref.lock().unwrap_or_else(|p| p.into_inner());
                            p.remove(&wifi_serial);
                            p.remove(&clean_ip);
                            p.remove(&endpoint);
                        }
                        *serial_target.lock().unwrap_or_else(|p| p.into_inner()) =
                            wifi_serial.clone();
                        let dev_info = adb_ref.get_device_info(&wifi_serial).await;
                        let _ = proxy_ref.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                        save_wifi_device_record(&wifi_serial, &dev_info.model, clean_ip, clean_port, &dev_info.hw_serial);

                        broadcast_devices_and_accounts(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &paused_ref,
                            &wifi_serial,
                        )
                        .await;
                        let saved = crate::adb::wifi::load_saved_devices();
                        if let Ok(json) = serde_json::to_string(&saved) {
                            let _ = proxy_ref.send_event(UserEvent::SavedDevicesList(json));
                        }
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Connecté en Wi-Fi à {}.",
                            wifi_serial
                        )));
                        let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Reconnexion {} impossible : {}",
                            endpoint, e
                        )));
                    }
                }
            });
            true
        }
        "delete_saved_device" => {
            if let Some(target) = msg
                .id
                .clone()
                .or_else(|| msg.ip.clone())
                .or_else(|| msg.endpoint.clone())
                .filter(|s| !s.is_empty())
            {
                crate::adb::wifi::delete_saved_device(&target);
                let adb_disc = ctx.adb.clone();
                let t = target.clone();
                ctx.rt_handle.spawn(async move {
                    let _ = adb_disc.disable_wifi_mode(Some(&t)).await;
                });
                let saved = crate::adb::wifi::load_saved_devices();
                if let Ok(json) = serde_json::to_string(&saved) {
                    let _ = ctx.proxy.send_event(UserEvent::SavedDevicesList(json));
                }
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Appareil {} retiré.",
                    target
                )));
            }
            true
        }
        "set_device_auto_connect" | "toggle_device_auto_connect" => {
            if let Some(target) = msg
                .id
                .clone()
                .or_else(|| msg.ip.clone())
                .or_else(|| msg.endpoint.clone())
                .filter(|s| !s.is_empty())
            {
                let enabled = msg.enabled.unwrap_or(false);
                crate::adb::wifi::set_device_auto_connect(&target, enabled);
                let saved = crate::adb::wifi::load_saved_devices();
                if let Ok(json) = serde_json::to_string(&saved) {
                    let _ = ctx.proxy.send_event(UserEvent::SavedDevicesList(json));
                }
            }
            true
        }
        _ => false,
    }
}

fn split_ip_port(serial: &str) -> (String, u16) {
    let mut parts = serial.split(':');
    let clean_ip = parts.next().unwrap_or_default().trim().to_string();
    let clean_port = parts
        .next()
        .and_then(|p| p.trim().parse::<u16>().ok())
        .unwrap_or(5555);
    (clean_ip, clean_port)
}

fn save_wifi_device_record(id: &str, model: &str, ip: String, port: u16, hw_serial: &str) {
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

pub async fn check_usb_debug_status(adb_ref: &crate::adb::AdbClient) -> super::UsbDebugStatus {
    let (ready_devs, statuses) = adb_ref
        .list_devices_and_statuses_async()
        .await
        .unwrap_or_default();

    let is_usb_serial = |s: &str| !s.contains(':') && !s.contains("_adb-tls-connect");

    if let Some(usb_dev) = ready_devs.iter().find(|d| is_usb_serial(&d.serial)) {
        let model = if usb_dev.model.is_empty() {
            usb_dev.serial.clone()
        } else {
            usb_dev.model.clone()
        };
        let wifi_serial = ready_devs
            .iter()
            .find(|d| !is_usb_serial(&d.serial))
            .map(|d| d.serial.clone())
            .unwrap_or_default();
        return super::UsbDebugStatus {
            state: "usb_ready".to_string(),
            model: model.clone(),
            usb_serial: usb_dev.serial.clone(),
            wifi_serial,
            detail: format!("Débogage USB activé et prêt sur {}.", model),
        };
    }

    if let Some((ser, _)) = statuses
        .iter()
        .find(|(s, st)| is_usb_serial(s) && st == "unauthorized")
    {
        return super::UsbDebugStatus {
            state: "unauthorized".to_string(),
            model: String::new(),
            usb_serial: ser.clone(),
            wifi_serial: String::new(),
            detail: "Câble USB détecté : déverrouillez l'écran de votre appareil et acceptez « Toujours autoriser depuis cet ordinateur ».".to_string(),
        };
    }

    if let Some((ser, _)) = statuses
        .iter()
        .find(|(s, st)| is_usb_serial(s) && st == "offline")
    {
        return super::UsbDebugStatus {
            state: "offline".to_string(),
            model: String::new(),
            usb_serial: ser.clone(),
            wifi_serial: String::new(),
            detail: "Câble détecté mais connexion USB hors ligne : débranchez puis rebranchez le câble sur un autre port.".to_string(),
        };
    }

    if let Some(wifi_dev) = ready_devs.iter().find(|d| !is_usb_serial(&d.serial)) {
        let model = if wifi_dev.model.is_empty() {
            wifi_dev.serial.clone()
        } else {
            wifi_dev.model.clone()
        };
        return super::UsbDebugStatus {
            state: "wifi_only".to_string(),
            model: model.clone(),
            usb_serial: String::new(),
            wifi_serial: wifi_dev.serial.clone(),
            detail: format!("Connecté en Wi-Fi ({}) sans câble USB branché.", model),
        };
    }

    super::UsbDebugStatus {
        state: "not_detected".to_string(),
        model: String::new(),
        usb_serial: String::new(),
        wifi_serial: String::new(),
        detail: "Débogage USB non activé ou aucun câble data détecté.".to_string(),
    }
}
