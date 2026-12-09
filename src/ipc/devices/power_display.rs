use crate::window;

use super::super::{IpcContext, IpcMessage, UserEvent};

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "toggle_battery_protect" => {
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let msg_clone = msg.clone();
            ctx.rt_handle.spawn(async move {
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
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
                    super::super::emit_vitals_snapshot(
                        &adb_ref,
                        &scrcpy_ref,
                        &proxy_ref,
                        &active_ser,
                    )
                    .await;
                }
            });
            true
        }
        "toggle_bypass_charging" => {
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let msg_clone = msg.clone();
            ctx.rt_handle.spawn(async move {
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
                .await;
                if serials.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour activer le Bypass Charging.".into(),
                    ));
                    return;
                }
                let target_enabled = msg_clone.enabled.unwrap_or(true);
                let _ = window::save_app_setting(
                    "dtsync_bypass_charging",
                    if target_enabled { "true" } else { "false" },
                );
                let active_ser = serial_inner.lock().unwrap_or_else(|p| p.into_inner()).clone();
                for serial in serials {
                    match adb_ref.set_bypass_charging(&serial, target_enabled).await {
                        Ok((req_on, ma_opt, hw_active)) => {
                            let ma_label = ma_opt
                                .map(|m| format!("{} mA", m))
                                .unwrap_or_else(|| "N/A".to_string());
                            if !req_on {
                                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                    "[INFO] Bypass Charging désactivé sur {} ({}).",
                                    serial, ma_label
                                )));
                            } else if hw_active {
                                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                    "[SUCCESS] Bypass Charging actif sur {} ({}) : alimentation directe carte mère.",
                                    serial, ma_label
                                )));
                            } else {
                                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                    "[WARN] Bypass demandé sur {} ({}) mais chargeur USB-PD PPS (>=25W) non détecté : sur port USB PC la limite 80% reste recommandée.",
                                    serial, ma_label
                                )));
                            }
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Bypass Charging indisponible ({}) : {}",
                                serial, e
                            )));
                        }
                    }
                }
                super::super::emit_vitals_snapshot(&adb_ref, &scrcpy_ref, &proxy_ref, &active_ser)
                    .await;
            });
            true
        }
        "flush_tablet_ram" => {
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let msg_clone = msg.clone();
            ctx.rt_handle.spawn(async move {
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
                .await;
                if serials.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour purger la RAM tablette.".into(),
                    ));
                    return;
                }
                let active_ser = serial_inner.lock().unwrap_or_else(|p| p.into_inner()).clone();
                for serial in serials {
                    let mut active_targets = scrcpy_ref.get_active_targets_for_device(&serial);
                    // If Mirror is open on this device, also protect any Dofus Touch currently foreground on Display 0
                    if scrcpy_ref.is_device_mirror_active(&serial) {
                        for entry in adb_ref.get_resumed_entries(&serial).await {
                            if crate::adb::oauth::is_dofus_any_package(&entry.package)
                                && !active_targets
                                    .iter()
                                    .any(|(u, p)| *u == entry.user_id && p == &entry.package)
                            {
                                active_targets.push((entry.user_id, entry.package));
                            }
                        }
                    }
                    match adb_ref.flush_tablet_ram(&serial, &active_targets).await {
                        Ok(report) => {
                            let ghost_info = if report.ghost_accounts_killed.is_empty() {
                                "aucun compte fantôme détecté".to_string()
                            } else {
                                format!(
                                    "{} compte(s) fantôme(s) fermé(s) : {}",
                                    report.ghost_accounts_killed.len(),
                                    report.ghost_accounts_killed.join(", ")
                                )
                            };
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] RAM tablette nettoyée ({}) : +{} Mo libérés ({:.1} / {:.1} Go libres, {}).",
                                serial,
                                report.freed_mb,
                                (report.free_after_mb as f64) / 1024.0,
                                (report.total_mb as f64) / 1024.0,
                                ghost_info
                            )));
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[RAM_FLUSH_DONE] {}|{}",
                                report.freed_mb,
                                report.ghost_accounts_killed.len()
                            )));
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Purge RAM impossible ({}) : {}",
                                serial, e
                            )));
                            let _ = proxy_ref
                                .send_event(UserEvent::Log("[RAM_FLUSH_DONE] -1|0".into()));
                        }
                    }
                }
                super::super::emit_vitals_snapshot(&adb_ref, &scrcpy_ref, &proxy_ref, &active_ser)
                    .await;
            });
            true
        }
        "toggle_auto_dnd" => {
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let msg_clone = msg.clone();
            let target_enabled = msg.enabled.unwrap_or(false);
            let _ = window::save_app_setting(
                "dtsync_auto_dnd",
                if target_enabled { "true" } else { "false" },
            );
            ctx.rt_handle.spawn(async move {
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
                .await;
                if serials.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(if target_enabled {
                        "[INFO] Auto-DND Tablette activé (s'appliquera automatiquement au lancement des sessions)."
                            .into()
                    } else {
                        "[INFO] Auto-DND Tablette désactivé.".into()
                    }));
                    return;
                }
                for serial in serials {
                    if target_enabled {
                        match adb_ref.set_tablet_dnd_mode(&serial, true).await {
                            Ok(_) => {
                                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                    "[SUCCESS] Mode Ne Pas Déranger activé sur {} (notifications pop-up coupées pendant le jeu).",
                                    serial
                                )));
                            }
                            Err(e) => {
                                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                    "[WARN] Auto-DND ({}) : {}",
                                    serial, e
                                )));
                            }
                        }
                    } else {
                        let _ = adb_ref.restore_tablet_dnd_if_saved(&serial).await;
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[INFO] Notifications et mode Ne Pas Déranger restaurés sur {}.",
                            serial
                        )));
                    }
                }
            });
            true
        }
        "purge_cache" => {
            let explicit_ser = super::msg_serial(msg);
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serial =
                    super::super::resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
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
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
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
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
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
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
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
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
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
                let serials = super::super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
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
        _ => false,
    }
}
