use std::time::Duration;

use crate::adb::users::AccountDetectionState;
use crate::window;

use super::super::{
    default_account_label, report_no_device_reason, resolve_serial_async,
    spawn_scrcpy_log_forwarder, IpcContext, IpcMessage, UserEvent,
};

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "launch" | "launch_all" | "launch_account" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let serial_inner = ctx.active_serial.clone();
            let uid_opt = msg.user_id;
            let slot_opt = msg.slot;
            let name_opt = msg.name.clone();
            let auto_tile = super::resolve_auto_tile(msg);

            ctx.rt_handle.spawn(async move {
                let active_codec =
                    crate::scrcpy::builder::format_codec_label(&scrcpy_ref.get_video_codec());

                if let Some(uid) = uid_opt {
                    let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                    if serial.is_empty() {
                        report_no_device_reason(
                            &adb_ref,
                            &proxy_ref,
                            "[WARN] Aucun appareil connecté via USB ou Wi-Fi.",
                        )
                        .await;
                        return;
                    }
                    let slot = slot_opt
                        .unwrap_or_else(|| scrcpy_ref.get_account_slot_for_device(&serial, uid));
                    let aliases = window::load_account_aliases();
                    let acc_name = name_opt
                        .or_else(|| aliases.get(&uid).cloned())
                        .unwrap_or_else(|| default_account_label(uid));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ACTION] Lancement {} ({}) sur {}...",
                        acc_name, active_codec, serial
                    )));
                    let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                    if let Err(e) = scrcpy_ref
                        .launch_instance_with_slot(&serial, uid, &acc_name, slot, Some(log_tx))
                        .await
                    {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec lancement {} : {}",
                            acc_name, e
                        )));
                        let _ = proxy_ref
                            .send_event(UserEvent::DeviceAccountState(serial, uid, false));
                    } else if window::load_app_settings()
                        .get("dtsync_auto_dnd")
                        .is_some_and(|v| v == "true")
                    {
                        let _ = adb_ref.set_tablet_dnd_mode(&serial, true).await;
                    }
                    return;
                }

                let all_devs = adb_ref.list_devices_async().await.unwrap_or_default();
                if all_devs.is_empty() {
                    report_no_device_reason(
                        &adb_ref,
                        &proxy_ref,
                        "[WARN] Aucun appareil connecté via USB ou Wi-Fi.",
                    )
                    .await;
                    return;
                }

                let paused_set = paused_ref.lock().unwrap_or_else(|p| p.into_inner()).clone();
                let mut dedup = crate::adb::DeviceDeduplicator::default();
                let mut unique_devs = Vec::new();
                for d in all_devs {
                    if scrcpy_ref.is_device_hidden(&d.serial) {
                        continue;
                    }
                    let info = adb_ref.get_device_info(&d.serial).await;
                    if (!info.hw_serial.is_empty() && scrcpy_ref.is_device_hidden(&info.hw_serial))
                        || (!info.wifi_ip.is_empty() && scrcpy_ref.is_device_hidden(&info.wifi_ip))
                    {
                        continue;
                    }
                    if !dedup.accept(&d.serial, &info.hw_serial, &info.wifi_ip) {
                        continue;
                    }
                    if paused_set.contains(&d.serial) {
                        continue;
                    }
                    unique_devs.push((d.serial, info.manufacturer));
                }

                let aliases = window::load_account_aliases();
                let target_explicit =
                    explicit_ser.filter(|s| !s.trim().is_empty() && s.trim() != "all");
                let mut global_slot: u8 = 1;
                let mut launched_any = false;

                for (dev_serial, manufacturer) in unique_devs {
                    let detected = adb_ref
                        .detect_accounts_detailed(&dev_serial, &manufacturer)
                        .await;
                    let launch_targets: Vec<(u32, String)> = detected
                        .into_iter()
                        .filter_map(|d| {
                            if d.state == AccountDetectionState::Ready {
                                d.user_id.map(|uid| {
                                    let label = aliases.get(&uid).cloned().unwrap_or(d.display_name);
                                    (uid, label)
                                })
                            } else {
                                None
                            }
                        })
                        .collect();
                    if launch_targets.is_empty() {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[WARN] Aucun compte prêt détecté sur {} : lancement ignoré.",
                            dev_serial
                        )));
                        continue;
                    }

                    let should_launch_dev = target_explicit
                        .as_ref()
                        .is_none_or(|exp| exp == &dev_serial);
                    if !should_launch_dev {
                        global_slot = global_slot.saturating_add(launch_targets.len() as u8);
                        continue;
                    }

                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ACTION] Lancement des comptes prêts ({}) sur {}...",
                        active_codec, dev_serial
                    )));

                    let batch_guard = scrcpy_ref.acquire_batch_launch_guard(&dev_serial);
                    let total_targets = launch_targets.len();
                    for (idx, (uid, name)) in launch_targets.into_iter().enumerate() {
                        let slot = global_slot;
                        global_slot = global_slot.saturating_add(1);
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ACTION] Ouverture {} (F{}) sur {}...",
                            name, slot, dev_serial
                        )));
                        let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                        if let Err(e) = scrcpy_ref
                            .launch_instance_with_slot(&dev_serial, uid, &name, slot, Some(log_tx))
                            .await
                        {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec lancement {} : {}",
                                name, e
                            )));
                            let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(
                                dev_serial.clone(),
                                uid,
                                false,
                            ));
                        } else {
                            launched_any = true;
                        }
                        if idx + 1 < total_targets {
                            tokio::time::sleep(Duration::from_millis(1200)).await;
                        }
                    }
                    drop(batch_guard);
                    let rearm_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                    scrcpy_ref
                        .rearm_screen_off_if_needed(&dev_serial, Some(rearm_tx))
                        .await;
                    if launched_any
                        && window::load_app_settings()
                            .get("dtsync_auto_dnd")
                            .is_some_and(|v| v == "true")
                    {
                        let _ = adb_ref.set_tablet_dnd_mode(&dev_serial, true).await;
                    }
                }

                if auto_tile && launched_any {
                    tokio::time::sleep(Duration::from_millis(900)).await;
                    window::tile_all_game_windows();
                }
            });
            true
        }
        "restart_account" => {
            if let Some(uid) = msg.user_id {
                let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
                let name_opt = msg.name.clone();
                let adb_ref = ctx.adb.clone();
                let scrcpy_ref = ctx.scrcpy.clone();
                let proxy_ref = ctx.proxy.clone();
                let serial_inner = ctx.active_serial.clone();

                ctx.rt_handle.spawn(async move {
                    let aliases = window::load_account_aliases();
                    let acc_name = name_opt
                        .or_else(|| aliases.get(&uid).cloned())
                        .unwrap_or_else(|| default_account_label(uid));
                    let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                    if serial.is_empty() {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[WARN] Aucun appareil connecté pour relancer {}.",
                            acc_name
                        )));
                        return;
                    }
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[INFO] Relance de {}...",
                        acc_name
                    )));
                    match scrcpy_ref.restart_game(&serial, uid).await {
                        Ok(true) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] {} relancé en jeu.",
                                acc_name
                            )));
                        }
                        Ok(false) => {
                            let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                            match scrcpy_ref
                                .launch_instance(&serial, uid, &acc_name, Some(log_tx))
                                .await
                            {
                                Ok(()) => {
                                    let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(
                                        serial.clone(),
                                        uid,
                                        true,
                                    ));
                                }
                                Err(e) => {
                                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                        "[ERROR] Échec relance {} : {}",
                                        acc_name, e
                                    )));
                                    let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(
                                        serial.clone(),
                                        uid,
                                        false,
                                    ));
                                }
                            }
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec relance {} : {}",
                                acc_name, e
                            )));
                        }
                    }
                });
            }
            true
        }
        "restart_all" => {
            let explicit_ser = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .filter(|s| !s.trim().is_empty() && s.trim() != "all");
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();

            ctx.rt_handle.spawn(async move {
                let mut active_pairs: Vec<(String, u32)> = super::active_device_pairs(&scrcpy_ref)
                    .into_iter()
                    .filter(|(s, _)| explicit_ser.as_ref().is_none_or(|exp| s == exp))
                    .collect();

                if active_pairs.is_empty()
                    && let Some(ref exp) = explicit_ser
                {
                    let serial =
                        resolve_serial_async(&adb_ref, &serial_inner, Some(exp.clone())).await;
                    active_pairs = super::active_device_pairs(&scrcpy_ref)
                        .into_iter()
                        .filter(|(s, _)| s == &serial)
                        .collect();
                }

                if active_pairs.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun compte actif à relancer.".into(),
                    ));
                    return;
                }
                let aliases = window::load_account_aliases();
                active_pairs.sort_by_key(|(s, uid)| {
                    (s.clone(), scrcpy_ref.get_account_slot_for_device(s, *uid))
                });

                for (ser, uid) in active_pairs {
                    let name = aliases
                        .get(&uid)
                        .cloned()
                        .unwrap_or_else(|| default_account_label(uid));
                    if let Ok(true) = scrcpy_ref.restart_game(&ser, uid).await {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] {} relancé en jeu ({}).",
                            name, ser
                        )));
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            });
            true
        }
        "apply_and_relaunch" => {
            let explicit_ser = msg
                .device_serial
                .clone()
                .or_else(|| msg.serial.clone())
                .filter(|s| !s.trim().is_empty() && s.trim() != "all");
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();

            ctx.rt_handle.spawn(async move {
                let target_serial = if let Some(ref exp) = explicit_ser {
                    let active_pairs = super::active_device_pairs(&scrcpy_ref);
                    if active_pairs.iter().any(|(s, _)| s == exp) {
                        Some(exp.clone())
                    } else {
                        let resolved =
                            resolve_serial_async(&adb_ref, &serial_inner, Some(exp.clone())).await;
                        if resolved.is_empty() {
                            Some(exp.clone())
                        } else {
                            Some(resolved)
                        }
                    }
                } else {
                    None
                };

                let aliases = window::load_account_aliases();
                let accounts_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                let relaunched_accounts = scrcpy_ref
                    .restart_active_accounts(
                        target_serial.as_deref(),
                        |uid| {
                            aliases
                                .get(&uid)
                                .cloned()
                                .unwrap_or_else(|| default_account_label(uid))
                        },
                        Some(accounts_tx),
                    )
                    .await;
                for (ser, uid) in &relaunched_accounts {
                    let name = aliases
                        .get(uid)
                        .cloned()
                        .unwrap_or_else(|| default_account_label(*uid));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[SUCCESS] {} relancé avec les nouveaux réglages ({}).",
                        name, ser
                    )));
                }

                let mirror_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                let relaunched_mirrors = scrcpy_ref.restart_active_mirrors(Some(mirror_tx)).await;
                if !relaunched_mirrors.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::MirrorState(true));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[SUCCESS] {} miroir(s) relancé(s) avec les nouveaux réglages.",
                        relaunched_mirrors.len()
                    )));
                }

                if relaunched_accounts.is_empty() && relaunched_mirrors.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[INFO] Aucun compte ni miroir actif à relancer.".into(),
                    ));
                }
            });
            true
        }
        "stop_account" => {
            if let Some(uid) = msg.user_id {
                let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
                if let Some(ref ser) = explicit_ser {
                    ctx.scrcpy.stop_device_instance(ser, uid);
                    let _ = ctx
                        .proxy
                        .send_event(UserEvent::DeviceAccountState(ser.clone(), uid, false));
                } else {
                    ctx.scrcpy.stop_instance(uid);
                    let _ = ctx.proxy.send_event(UserEvent::AccountState(uid, false));
                }
                let _ = ctx
                    .proxy
                    .send_event(UserEvent::Log(format!("{} fermé.", default_account_label(uid))));

                let ser = explicit_ser.unwrap_or_else(|| {
                    ctx.active_serial
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .clone()
                });
                if !ser.is_empty()
                    && !ctx.scrcpy.has_active_instance_on(&ser)
                    && !ctx.scrcpy.is_device_mirror_active(&ser)
                {
                    let adb_ref = ctx.adb.clone();
                    let ser_c = ser.clone();
                    ctx.rt_handle.spawn(async move {
                        let _ = adb_ref.restore_tablet_dnd_if_saved(&ser_c).await;
                    });
                }
                if !ctx.scrcpy.has_any_active_instance() && !ctx.scrcpy.is_mirror_active() {
                    let _ = ctx.scrcpy.power_off_tablet(&ser);
                    let _ = ctx.proxy.send_event(UserEvent::TabletScreenState(true));
                }
            }
            true
        }
        "stop_all" => {
            let active_pairs = super::active_device_pairs(&ctx.scrcpy);
            ctx.scrcpy.stop_all();
            let active_ser = ctx
                .active_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                super::restore_dnd_and_power_off_for_all(
                    &adb_ref,
                    &scrcpy_ref,
                    &proxy_ref,
                    active_pairs,
                    active_ser,
                    true,
                )
                .await;
                for uid in [0u32, 2, 3, 4, 10, 13, 150, 999] {
                    let _ = proxy_ref.send_event(UserEvent::AccountState(uid, false));
                }
                let _ = proxy_ref.send_event(UserEvent::TabletScreenState(true));
                let _ = proxy_ref.send_event(UserEvent::MirrorState(false));
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "Toutes les sessions ont été arrêtées proprement.".into(),
                ));
            });
            true
        }
        _ => false,
    }
}
