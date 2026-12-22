use std::time::Duration;

use crate::adb::device::{DeviceInfo, DeviceVitals};
use crate::window;

use super::super::{
    broadcast_devices_and_accounts, report_no_device_reason, resolve_serial_async,
    spawn_scrcpy_log_forwarder, IpcContext, IpcMessage, UserEvent,
};

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "disconnect_all" | "disconnect_all_devices" => {
            let scrcpy_ref = ctx.scrcpy.clone();
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_ref = ctx.active_serial.clone();
            scrcpy_ref.suppress_auto_connect(Duration::from_secs(60));
            ctx.rt_handle.spawn(async move {
                let devs = adb_ref.list_devices_async().await.unwrap_or_default();
                let mut dnd_restored = std::collections::HashSet::new();
                for dev in &devs {
                    scrcpy_ref.stop_all_on_device_async(&dev.serial).await;
                    if dnd_restored.insert(dev.serial.clone()) {
                        let _ = adb_ref.restore_tablet_dnd_if_saved(&dev.serial).await;
                    }
                    if dev.serial.contains(':') || dev.serial.contains('.') {
                        let _ = adb_ref.disable_wifi_mode(Some(&dev.serial)).await;
                    }
                }
                for pending_ser in crate::adb::recovery::list_serials_with_pending_auto_dnd() {
                    if dnd_restored.insert(pending_ser.clone()) {
                        let _ = adb_ref.restore_tablet_dnd_if_saved(&pending_ser).await;
                    }
                }
                let _ = adb_ref.disable_wifi_mode(None).await;
                *serial_ref.lock().unwrap_or_else(|p| p.into_inner()) = String::new();
                let _ = proxy_ref.send_event(UserEvent::MultiDevicesList("[]".to_string()));
                let _ = proxy_ref.send_event(UserEvent::AccountsDetected(vec![]));
                let _ = proxy_ref.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                let _ = proxy_ref.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                super::emit_saved_devices_list(&proxy_ref);
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[SUCCESS] Tous les appareils ont été déconnectés.".into(),
                ));
            });
            true
        }
        "disconnect_device" | "pause_device" => {
            if let Some(ser) = super::msg_serial(msg).or_else(|| msg.endpoint.clone()) {
                let scrcpy_ref = ctx.scrcpy.clone();
                let adb_ref = ctx.adb.clone();
                let proxy_ref = ctx.proxy.clone();
                let serial_ref = ctx.active_serial.clone();
                let paused_ref = ctx.paused_devices.clone();
                ctx.rt_handle.spawn(async move {
                    scrcpy_ref.stop_all_on_device_async(&ser).await;
                    let _ = adb_ref.restore_tablet_dnd_if_saved(&ser).await;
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
                    broadcast_devices_and_accounts(
                        &adb_ref,
                        &scrcpy_ref,
                        &proxy_ref,
                        &paused_ref,
                        "",
                    )
                    .await;
                    super::emit_saved_devices_list(&proxy_ref);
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
            if let Some(ser) = super::msg_serial(msg).or_else(|| msg.endpoint.clone()) {
                ctx.scrcpy.unhide_device(&ser);
                ctx.paused_devices
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&ser);
                *ctx.active_serial.lock().unwrap_or_else(|p| p.into_inner()) = ser.clone();
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Appareil {} réactivé.",
                    ser
                )));
                let adb_ref = ctx.adb.clone();
                let scrcpy_ref = ctx.scrcpy.clone();
                let proxy_ref = ctx.proxy.clone();
                let paused_ref = ctx.paused_devices.clone();
                ctx.rt_handle.spawn(async move {
                    broadcast_devices_and_accounts(
                        &adb_ref,
                        &scrcpy_ref,
                        &proxy_ref,
                        &paused_ref,
                        &ser,
                    )
                    .await;
                });
            }
            true
        }
        "remove_device" | "forget_device" | "delete_device" => {
            let explicit_ser = super::msg_serial(msg)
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
            if !super::super::is_valid_adb_serial(&ser) {
                return true;
            }

            let scrcpy_ref = ctx.scrcpy.clone();
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_ref = ctx.active_serial.clone();
            let paused_ref = ctx.paused_devices.clone();

            ctx.rt_handle.spawn(async move {
                scrcpy_ref.stop_all_on_device_async(&ser).await;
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
                if teams_changed
                    && crate::window::team::save_all_teams(&teams).is_ok()
                    && let Ok(t_json) = serde_json::to_string(&teams)
                {
                    let _ = proxy_ref.send_event(UserEvent::TeamsList(t_json));
                }

                let _ = adb_ref.restore_tablet_dnd_if_saved(&ser).await;
                if let Some(ref info) = dev_info
                    && !info.wifi_ip.is_empty()
                {
                    let _ = adb_ref.restore_tablet_dnd_if_saved(&info.wifi_ip).await;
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

                super::emit_saved_devices_list(&proxy_ref);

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
            let explicit_ser = super::msg_serial(msg);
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
                        let usb_recovered = adb_ref
                            .list_devices_and_statuses_async()
                            .await
                            .map(|(_, st)| {
                                st.iter()
                                    .any(|(s, _)| crate::adb::AdbClient::is_usb_serial(s))
                            })
                            .unwrap_or(false);
                        if !usb_recovered {
                            if !scrcpy_ref.has_any_active_instance()
                                && !scrcpy_ref.is_mirror_active()
                            {
                                let _ = proxy_ref.send_event(UserEvent::Log(
                                    "[INFO] Relance manuelle du serveur ADB pour réinitialiser la détection USB...".into(),
                                ));
                                let _ = adb_ref.restart_adb_server_async().await;
                                if !wifi_sers.is_empty() {
                                    let _ = adb_ref
                                        .recover_usb_and_preserve_wifi_async(&wifi_sers)
                                        .await;
                                }
                                let usb_after_restart = adb_ref
                                    .list_devices_and_statuses_async()
                                    .await
                                    .map(|(_, st)| {
                                        st.iter()
                                            .any(|(s, _)| crate::adb::AdbClient::is_usb_serial(s))
                                    })
                                    .unwrap_or(false);
                                if !usb_after_restart {
                                    let _ = proxy_ref.send_event(UserEvent::Log(
                                        "[WARN] Tablette visible sous Windows mais en veille USB : déverrouillez son écran ou rebranchez le câble.".into(),
                                    ));
                                }
                            } else {
                                let _ = proxy_ref.send_event(UserEvent::Log(
                                    "[INFO] Relance complète d'ADB ignorée car une session est active : déverrouillez la tablette ou rebranchez le câble USB.".into(),
                                ));
                            }
                        }
                    }
                }
                let serial =
                    resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                broadcast_devices_and_accounts(
                    &adb_ref,
                    &scrcpy_ref,
                    &proxy_ref,
                    &paused_ref,
                    &serial,
                )
                .await;
                super::emit_saved_devices_list(&proxy_ref);
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[SUCCESS] Appareils et comptes synchronisés.".into(),
                ));
            });
            true
        }
        "set_active_device" | "select_device" => {
            if let Some(serial) = super::msg_serial(msg)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && s != "all")
            {
                *ctx.active_serial.lock().unwrap_or_else(|p| p.into_inner()) = serial.clone();
                *ctx.scrcpy.default_serial.lock().unwrap_or_else(|p| p.into_inner()) = Some(serial);
            }
            true
        }
        "launch_mirror" | "toggle_mirror" => {
            let explicit_ser = super::msg_serial(msg);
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
                    if !scrcpy_ref.has_active_instance_on(&serial) {
                        let _ = adb_ref.restore_tablet_dnd_if_saved(&serial).await;
                    }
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
                } else if window::load_app_settings()
                    .get("dtsync_auto_dnd")
                    .is_some_and(|v| v == "true")
                {
                    let _ = adb_ref.set_tablet_dnd_mode(&serial, true).await;
                }
            });
            true
        }
        "focus_mirror" => {
            let explicit_ser = super::msg_serial(msg).filter(|s| !s.trim().is_empty());
            let serial = explicit_ser.unwrap_or_else(|| {
                ctx.active_serial
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone()
            });
            if let Some(hwnd) = window::focus::get_mirror_window_hwnd_for(&serial)
                .or_else(window::focus::get_mirror_window_hwnd)
            {
                window::focus::focus_window(hwnd);
            } else {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Aucune fenêtre miroir ouverte à focaliser.".into(),
                ));
            }
            true
        }
        "stop_mirror" => {
            let serial = super::msg_serial(msg)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    let cur = ctx.active_serial.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    if !cur.is_empty() {
                        cur
                    } else {
                        ctx.scrcpy
                            .default_serial
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .clone()
                            .unwrap_or_default()
                    }
                });
            let _ = ctx.scrcpy.stop_mirror(&serial);
            if !serial.is_empty() && !ctx.scrcpy.has_active_instance_on(&serial) {
                let adb_ref = ctx.adb.clone();
                let ser_c = serial.clone();
                ctx.rt_handle.spawn(async move {
                    let _ = adb_ref.restore_tablet_dnd_if_saved(&ser_c).await;
                });
            }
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
        "rename_device" => {
            let target_serial = super::msg_serial(msg).unwrap_or_default();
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
                    broadcast_devices_and_accounts(
                        &adb_ref,
                        &scrcpy_ref,
                        &proxy_ref,
                        &paused_ref,
                        &target_serial,
                    )
                    .await;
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
                let mouse = tokio::task::spawn_blocking(window::detect_connected_mouse)
                    .await
                    .unwrap_or_default();
                let _ = proxy_ref.send_event(UserEvent::MouseInfo(mouse));
                let _ = adb_ref.reconnect_offline_async().await;
                let _ = adb_ref.ensure_adb_server_started_async().await;
                if !crate::adb::AdbClient::is_adb_server_listening().await {
                    let _ = adb_ref.restart_adb_server_async().await;
                }
                let devs = adb_ref
                    .list_devices_and_statuses_tcp_or_fallback_async()
                    .await
                    .map(|(d, _)| d)
                    .unwrap_or_default();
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
        _ => false,
    }
}
