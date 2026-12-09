use std::time::Duration;

use crate::adb::users::AccountDetectionState;
use crate::window;

use super::super::{
    default_account_label, resolve_serial_async, spawn_scrcpy_log_forwarder, IpcContext,
    IpcMessage, UserEvent,
};

fn resolve_team_id(msg: &IpcMessage) -> String {
    msg.id
        .clone()
        .or_else(|| msg.team_id.clone())
        .unwrap_or_else(window::team::get_active_team_id)
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "launch_team" => {
            let team_id = resolve_team_id(msg);
            let auto_tile = super::resolve_auto_tile(msg);
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let adb_ref = ctx.adb.clone();
            let paused_ref = ctx.paused_devices.clone();
            let active_codec =
                crate::scrcpy::builder::format_codec_label(&ctx.scrcpy.get_video_codec());

            ctx.rt_handle.spawn(async move {
                if team_id == "all" {
                    let all_devs = adb_ref.list_devices_async().await.unwrap_or_default();
                    if all_devs.is_empty() {
                        let _ = proxy_ref.send_event(UserEvent::Log(
                            "[WARN] Aucun appareil connecté pour lancer l'équipe.".into(),
                        ));
                        return;
                    }
                    let paused_set = paused_ref.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    let mut dedup = crate::adb::DeviceDeduplicator::default();
                    let aliases = window::load_account_aliases();
                    let mut global_slot: u8 = 1;
                    let mut launched_any = false;
                    for dev in all_devs {
                        if paused_set.contains(&dev.serial) || scrcpy_ref.is_device_hidden(&dev.serial)
                        {
                            continue;
                        }
                        let dev_info = adb_ref.get_device_info(&dev.serial).await;
                        if (!dev_info.hw_serial.is_empty()
                            && scrcpy_ref.is_device_hidden(&dev_info.hw_serial))
                            || (!dev_info.wifi_ip.is_empty()
                                && scrcpy_ref.is_device_hidden(&dev_info.wifi_ip))
                        {
                            continue;
                        }
                        if !dedup.accept(&dev.serial, &dev_info.hw_serial, &dev_info.wifi_ip) {
                            continue;
                        }
                        let detected = adb_ref
                            .detect_accounts_detailed(&dev.serial, &dev_info.manufacturer)
                            .await;
                        let ready_accounts: Vec<_> = detected
                            .into_iter()
                            .filter_map(|d| {
                                if d.state == AccountDetectionState::Ready {
                                    d.user_id.map(|uid| (uid, d.display_name))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let ready_len = ready_accounts.len();
                        for (idx, (uid, display_name)) in ready_accounts.into_iter().enumerate() {
                            let name = aliases.get(&uid).cloned().unwrap_or(display_name);
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ACTION] Ouverture {} (F{}) sur {}...",
                                name, global_slot, dev.serial
                            )));
                            let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                            if scrcpy_ref
                                .launch_instance_with_slot(
                                    &dev.serial,
                                    uid,
                                    &name,
                                    global_slot,
                                    Some(log_tx),
                                )
                                .await
                                .is_ok()
                            {
                                launched_any = true;
                            }
                            global_slot = global_slot.saturating_add(1);
                            if idx + 1 < ready_len {
                                tokio::time::sleep(Duration::from_millis(1200)).await;
                            }
                        }
                    }
                    if auto_tile && launched_any {
                        tokio::time::sleep(Duration::from_millis(900)).await;
                        window::tile_all_game_windows();
                    }
                    return;
                }

                let teams = window::team::load_teams();
                let Some(team) = teams.into_iter().find(|t| t.id == team_id) else {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ERROR] Équipe introuvable : {}",
                        team_id
                    )));
                    return;
                };
                if team.members.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[WARN] L'équipe '{}' ne contient aucun compte.",
                        team.name
                    )));
                    return;
                }

                if let Some(ref qp) = team.quality_preset
                    && !qp.trim().is_empty()
                {
                    scrcpy_ref.set_preset(super::super::workspace::parse_quality_preset(qp));
                }
                if let Some(ref afm) = team.audio_focus_mode
                    && !afm.trim().is_empty()
                {
                    scrcpy_ref.apply_comfort_setting("dtsync_audio_focus_mode", afm.trim());
                    window::audio::set_audio_focus_mode(afm.trim());
                }
                if team.auto_comfort == Some(true) {
                    window::focus::set_background_throttling(true);
                }
                let bundle_layout = team.layout_mode.clone();
                let bundle_comfort = team.auto_comfort == Some(true);

                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[TEAM] Lancement de '{}' ({} comptes, {})...",
                    team.name,
                    team.members.len(),
                    active_codec
                )));
                let connected_devs = adb_ref.list_devices_async().await.unwrap_or_default();
                let first_serial = connected_devs
                    .first()
                    .map(|d| d.serial.clone())
                    .unwrap_or_default();
                let aliases = window::load_account_aliases();

                let mut touched_devices = std::collections::HashSet::new();
                let mut batch_guards = Vec::new();
                for d in &connected_devs {
                    batch_guards.push(scrcpy_ref.acquire_batch_launch_guard(&d.serial));
                }
                let member_count = team.members.len();
                for (idx, member) in team.members.into_iter().enumerate() {
                    let mut dev_ser = member.device_serial;
                    if dev_ser.is_empty() {
                        dev_ser = first_serial.clone();
                    } else if !connected_devs
                        .iter()
                        .any(|d| d.serial == dev_ser || d.serial.contains(&dev_ser))
                    {
                        if connected_devs.len() == 1 {
                            dev_ser = first_serial.clone();
                        } else {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[WARN] Appareil {} indisponible pour {}.",
                                dev_ser,
                                member.account_name.as_deref().unwrap_or("Compte")
                            )));
                            continue;
                        }
                    }

                    let slot = if member.slot > 0 {
                        member.slot
                    } else {
                        (idx as u8) + 1
                    };
                    let acc_name = member
                        .account_name
                        .or_else(|| aliases.get(&member.user_id).cloned())
                        .unwrap_or_else(|| default_account_label(member.user_id));

                    let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                    if let Err(e) = scrcpy_ref
                        .launch_instance_with_slot(
                            &dev_ser,
                            member.user_id,
                            &acc_name,
                            slot,
                            Some(log_tx),
                        )
                        .await
                    {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec lancement {} : {}",
                            acc_name, e
                        )));
                    } else if !dev_ser.is_empty() {
                        touched_devices.insert(dev_ser);
                    }
                    if idx + 1 < member_count {
                        tokio::time::sleep(Duration::from_millis(1200)).await;
                    }
                }
                drop(batch_guards);

                if bundle_comfort {
                    for s in &touched_devices {
                        let _ = scrcpy_ref.turn_tablet_screen_off(s).await;
                    }
                } else {
                    for s in &touched_devices {
                        let rearm_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                        scrcpy_ref.rearm_screen_off_if_needed(s, Some(rearm_tx)).await;
                    }
                }

                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Équipe '{}' lancée.",
                    team.name
                )));
                match bundle_layout.as_deref() {
                    Some("focus") => {
                        tokio::time::sleep(Duration::from_millis(900)).await;
                        window::tile_focus_vignettes();
                    }
                    Some("grid") => {
                        tokio::time::sleep(Duration::from_millis(900)).await;
                        window::tile_all_game_windows();
                    }
                    _ if auto_tile => {
                        tokio::time::sleep(Duration::from_millis(900)).await;
                        window::tile_all_game_windows();
                    }
                    _ => {}
                }
            });
            true
        }
        "stop_team" => {
            let team_id = resolve_team_id(msg);
            if team_id == "all" {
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
                        false,
                    )
                    .await;
                });
                let _ = ctx.proxy.send_event(UserEvent::MirrorState(false));
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[INFO] Tous les comptes et sessions ont été fermés.".into(),
                ));
            } else {
                let teams = window::team::load_teams();
                if let Some(team) = teams.into_iter().find(|t| t.id == team_id) {
                    let mut touched_serials = std::collections::HashSet::new();
                    for m in &team.members {
                        if !m.device_serial.is_empty() {
                            ctx.scrcpy.stop_device_instance(&m.device_serial, m.user_id);
                            touched_serials.insert(m.device_serial.clone());
                            let _ = ctx.proxy.send_event(UserEvent::DeviceAccountState(
                                m.device_serial.clone(),
                                m.user_id,
                                false,
                            ));
                        } else {
                            ctx.scrcpy.stop_instance(m.user_id);
                            let s = ctx
                                .active_serial
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .clone();
                            if !s.is_empty() {
                                touched_serials.insert(s.clone());
                                let _ = ctx.proxy.send_event(UserEvent::DeviceAccountState(
                                    s,
                                    m.user_id,
                                    false,
                                ));
                            } else {
                                let _ = ctx
                                    .proxy
                                    .send_event(UserEvent::AccountState(m.user_id, false));
                            }
                        }
                    }
                    for s in touched_serials {
                        if !ctx.scrcpy.has_active_instance_on(&s) {
                            let _ = ctx.scrcpy.stop_mirror(&s);
                            let _ = ctx.scrcpy.power_off_tablet(&s);
                        }
                        if !ctx.scrcpy.has_active_instance_on(&s)
                            && !ctx.scrcpy.is_device_mirror_active(&s)
                        {
                            let adb_ref = ctx.adb.clone();
                            let ser_c = s.clone();
                            ctx.rt_handle.spawn(async move {
                                let _ = adb_ref.restore_tablet_dnd_if_saved(&ser_c).await;
                            });
                        }
                    }
                    let _ = ctx.proxy.send_event(UserEvent::MirrorState(
                        ctx.scrcpy.is_mirror_active(),
                    ));
                    let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                        "[INFO] Équipe '{}' arrêtée.",
                        team.name
                    )));
                }
            }
            true
        }
        "restart_team" => {
            let team_id = resolve_team_id(msg);
            let proxy_ref = ctx.proxy.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                if team_id == "all" {
                    let active_pairs = super::active_device_pairs(&scrcpy_ref);
                    for (ser, uid) in active_pairs {
                        let _ = scrcpy_ref.restart_game(&ser, uid).await;
                        tokio::time::sleep(Duration::from_millis(200)).await;
                    }
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[SUCCESS] Flotte complète relancée.".into(),
                    ));
                    return;
                }
                let teams = window::team::load_teams();
                if let Some(team) = teams.into_iter().find(|t| t.id == team_id) {
                    let fallback_serial =
                        resolve_serial_async(&adb_ref, &serial_inner, None).await;
                    for m in &team.members {
                        let target_ser = if m.device_serial.is_empty() {
                            &fallback_serial
                        } else {
                            &m.device_serial
                        };
                        if !target_ser.is_empty() {
                            let _ = scrcpy_ref.restart_game(target_ser, m.user_id).await;
                        }
                    }
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[SUCCESS] Équipe '{}' relancée.",
                        team.name
                    )));
                }
            });
            true
        }
        _ => false,
    }
}
