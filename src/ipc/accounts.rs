use std::time::Duration;

use crate::adb::users::AccountDetectionState;
use crate::window;

use super::{
    broadcast_devices_and_accounts, default_account_label, emit_clone_progress_from_log,
    is_valid_android_package, report_no_device_reason, resolve_cache_dir, resolve_serial_async,
    resolve_tools_dir, spawn_scrcpy_log_forwarder, IpcContext, IpcMessage, UserEvent,
};

pub fn handle_account_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "launch" | "launch_all" | "launch_account" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let uid_opt = msg.user_id;
            let slot_opt = msg.slot;
            let name_opt = msg.name.clone();

            ctx.rt_handle.spawn(async move {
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

                let active_codec = if scrcpy_ref.get_video_codec() == "h265" {
                    "H.265"
                } else {
                    "H.264"
                };

                if let Some(uid) = uid_opt {
                    let slot = slot_opt.unwrap_or_else(|| scrcpy_ref.get_account_slot(uid));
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
                        let _ = proxy_ref.send_event(UserEvent::AccountState(uid, false));
                    }
                } else {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ACTION] Lancement des comptes prêts ({}) sur {}...",
                        active_codec, serial
                    )));
                    let dev_info = adb_ref.get_device_info(&serial).await;
                    let detected = adb_ref
                        .detect_accounts_detailed(&serial, &dev_info.manufacturer)
                        .await;
                    let aliases = window::load_account_aliases();
                    let mut launch_targets: Vec<(u32, String)> = detected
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
                        let default_name = aliases
                            .get(&0)
                            .cloned()
                            .unwrap_or_else(|| "Compte 1".to_string());
                        launch_targets.push((0, default_name));
                    }

                    let all_devs = adb_ref.list_devices_async().await.unwrap_or_default();
                    let dev_idx = all_devs.iter().position(|d| d.serial == serial).unwrap_or(0);
                    let slot_base = (dev_idx as u8) * 3;

                    for (idx, (uid, name)) in launch_targets.into_iter().enumerate() {
                        let slot = slot_base + (idx as u8 + 1);
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ACTION] Ouverture {} (F{}) sur {}...",
                            name, slot, serial
                        )));
                        let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                        if let Err(e) = scrcpy_ref
                            .launch_instance_with_slot(&serial, uid, &name, slot, Some(log_tx))
                            .await
                        {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec lancement {} : {}",
                                name, e
                            )));
                            let _ = proxy_ref.send_event(UserEvent::AccountState(uid, false));
                        }
                        tokio::time::sleep(Duration::from_millis(1500)).await;
                    }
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
                            let _ = scrcpy_ref
                                .launch_instance(&serial, uid, &acc_name, Some(log_tx))
                                .await;
                            let _ = proxy_ref.send_event(UserEvent::AccountState(uid, true));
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
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();

            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour relancer les comptes.".into(),
                    ));
                    return;
                }
                let active_uids: Vec<u32> = scrcpy_ref
                    .active_device_processes
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .keys()
                    .filter(|(s, _)| s == &serial)
                    .map(|(_, uid)| *uid)
                    .collect();

                if active_uids.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun compte actif à relancer sur cet appareil.".into(),
                    ));
                    return;
                }
                let aliases = window::load_account_aliases();
                let mut targets: Vec<(u32, String)> = active_uids
                    .into_iter()
                    .map(|uid| {
                        let label = aliases
                            .get(&uid)
                            .cloned()
                            .unwrap_or_else(|| default_account_label(uid));
                        (uid, label)
                    })
                    .collect();
                targets.sort_by_key(|(uid, _)| scrcpy_ref.get_account_slot(*uid));

                for (uid, name) in targets {
                    if let Ok(true) = scrcpy_ref.restart_game(&serial, uid).await {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] {} relancé en jeu.",
                            name
                        )));
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            });
            true
        }
        "stop_account" => {
            if let Some(uid) = msg.user_id {
                let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
                if let Some(ref ser) = explicit_ser {
                    ctx.scrcpy.stop_device_instance(ser, uid);
                } else {
                    ctx.scrcpy.stop_instance(uid);
                }
                let _ = ctx.proxy.send_event(UserEvent::AccountState(uid, false));
                let _ = ctx
                    .proxy
                    .send_event(UserEvent::Log(format!("{} fermé.", default_account_label(uid))));

                if !ctx.scrcpy.has_any_active_instance() && !ctx.scrcpy.is_mirror_active() {
                    let serial = explicit_ser.unwrap_or_else(|| {
                        ctx.active_serial.lock().unwrap_or_else(|p| p.into_inner()).clone()
                    });
                    let _ = ctx.scrcpy.power_off_tablet(&serial);
                    let _ = ctx.proxy.send_event(UserEvent::TabletScreenState(true));
                }
            }
            true
        }
        "stop_all" => {
            ctx.scrcpy.stop_all();
            let serial = ctx
                .active_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let _ = ctx.scrcpy.power_off_tablet(&serial);
            for uid in [0u32, 2, 3, 4, 10, 13, 150, 999] {
                let _ = ctx.proxy.send_event(UserEvent::AccountState(uid, false));
            }
            let _ = ctx.proxy.send_event(UserEvent::TabletScreenState(true));
            let _ = ctx.proxy.send_event(UserEvent::MirrorState(false));
            let _ = ctx.proxy.send_event(UserEvent::Log(
                "Toutes les sessions ont été arrêtées proprement.".into(),
            ));
            true
        }
        "focus_account" => {
            if let Some(s) = msg.slot {
                window::focus_account(s as u32);
            } else if let Some(uid) = msg.user_id {
                let slot = ctx.scrcpy.get_account_slot(uid);
                window::focus_account(slot as u32);
            }
            true
        }
        "set_account_order" | "reorder_accounts" => {
            if let Some(ref order) = msg.order {
                let current_order = window::load_account_order();
                if current_order != *order {
                    let _ = window::save_account_order(order);
                    ctx.scrcpy.set_account_order(order);
                    let aliases = window::load_account_aliases();
                    let pids = ctx.scrcpy.active_user_pids();
                    window::update_game_window_titles_order(order, &aliases, Some(&pids));
                    let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                        "[INITIATIVE] Ordre des fenêtres mis à jour : {:?}",
                        order
                    )));
                }
            }
            true
        }
        "save_account_alias" | "set_account_alias" => {
            if let (Some(uid), Some(al)) = (msg.user_id, msg.name.as_ref().or(msg.alias.as_ref())) {
                let _ = window::save_account_alias(uid, al);
                let aliases = window::load_account_aliases();
                let order = window::load_account_order();
                let pids = ctx.scrcpy.active_user_pids();
                window::update_game_window_titles_order(&order, &aliases, Some(&pids));
                let _ = ctx.proxy.send_event(UserEvent::AccountAliases(aliases));
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Nom personnalisé enregistré : {}",
                    al
                )));
            }
            true
        }
        "cycle_next" => {
            window::cycle_next();
            true
        }
        "cycle_prev" => {
            window::cycle_prev();
            true
        }
        "restore_oauth_packages" | "clear_oauth_defaults" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    return;
                }
                let restored = adb_ref.ensure_all_dofus_packages_enabled(&serial).await;
                adb_ref.clear_dofus_preferred_activities(&serial).await;
                let info = if restored.is_empty() {
                    "[SUCCESS] Préférences de liens Android réinitialisées.".to_string()
                } else {
                    format!("[SUCCESS] Applications réactivées : {}", restored.join(", "))
                };
                let _ = proxy_ref.send_event(UserEvent::Log(info));
            });
            true
        }
        "install_account" | "auto_install_dofus" | "create_clone" | "auto_clone_account"
        | "clone_account" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let epoch_ref = ctx.accounts_cache_epoch.clone();
            let serial_inner = ctx.active_serial.clone();
            let slot = msg.slot.unwrap_or(2).max(2);
            let uid = msg.user_id.unwrap_or(0);
            let is_profile_install = action_norm == "install_account"
                || action_norm == "auto_install_dofus";
            let has_pkg = msg.package.is_some();

            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour configurer le compte.".into(),
                    ));
                    return;
                }

                if is_profile_install && uid != 0 && !has_pkg {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ACTION] Activation de Dofus Touch sur le profil {}...",
                        uid
                    )));
                    let user_str = uid.to_string();
                    let _ = adb_ref.shell_async(&serial, &["am", "start-user", &user_str]).await;
                    if !adb_ref
                        .is_package_installed(&serial, uid, "com.ankama.dofustouch")
                        .await
                    {
                        let _ = adb_ref.install_existing_dofus(&serial, uid).await;
                    }
                    epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &serial)
                        .await;
                    return;
                }

                let _ = proxy_ref.send_event(UserEvent::CloneProgress {
                    slot,
                    serial: serial.clone(),
                    percent: 10,
                    label: "Initialisation de la préparation...".to_string(),
                    completed: false,
                    failed: false,
                });
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[ACTION] Préparation du Compte {} en cours...",
                    slot
                )));

                let cache_dir = resolve_cache_dir();
                let tools_dir = resolve_tools_dir();
                let (log_tx, mut log_rx) = tokio::sync::mpsc::channel::<String>(64);
                let proxy_fwd = proxy_ref.clone();
                let serial_fwd = serial.clone();
                tokio::spawn(async move {
                    while let Some(log_msg) = log_rx.recv().await {
                        emit_clone_progress_from_log(&proxy_fwd, slot, &serial_fwd, &log_msg);
                        let _ = proxy_fwd.send_event(UserEvent::Log(log_msg));
                    }
                });

                match crate::cloner::create_and_install_cloned_account(
                    &adb_ref,
                    &serial,
                    slot,
                    &cache_dir,
                    &tools_dir,
                    Some(log_tx),
                )
                .await
                {
                    Ok(res) => {
                        adb_ref.clear_dofus_preferred_activities(&serial).await;
                        epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        broadcast_devices_and_accounts(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &paused_ref,
                            &serial,
                        )
                        .await;
                        let _ = proxy_ref.send_event(UserEvent::CloneProgress {
                            slot,
                            serial: serial.clone(),
                            percent: 100,
                            label: "Compte opérationnel !".to_string(),
                            completed: true,
                            failed: false,
                        });
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Compte {} prêt : {}",
                            slot, res
                        )));
                    }
                    Err(e) => {
                        epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        broadcast_devices_and_accounts(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &paused_ref,
                            &serial,
                        )
                        .await;
                        let _ = proxy_ref.send_event(UserEvent::CloneProgress {
                            slot,
                            serial: serial.clone(),
                            percent: 0,
                            label: String::new(),
                            completed: false,
                            failed: true,
                        });
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec préparation Compte {} : {}",
                            slot, e
                        )));
                    }
                }
            });
            true
        }
        "delete_clone" | "uninstall_clone" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let epoch_ref = ctx.accounts_cache_epoch.clone();
            let serial_inner = ctx.active_serial.clone();
            let slot = msg.slot.unwrap_or(2).max(2);
            let clone_num = slot - 1;
            let target_pkg = format!("com.ankama.dofustouc{}", clone_num);
            let user_id = msg.user_id.unwrap_or(slot as u32);

            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour retirer cet emplacement.".into(),
                    ));
                    return;
                }
                scrcpy_ref.stop_device_instance(&serial, user_id);
                scrcpy_ref.stop_instance(user_id);
                let _ = proxy_ref.send_event(UserEvent::AccountState(user_id, false));
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[ACTION] Désinstallation du Compte {} sur l'appareil...",
                    slot
                )));

                let _ = adb_ref.uninstall_package(&serial, 0, &target_pkg).await;
                let legacy_pkg = format!("com.ankama.dofustouch.dtsync{}", clone_num);
                let _ = adb_ref.uninstall_package(&serial, 0, &legacy_pkg).await;
                // Only touch `com.ankama.dofustouch` inside true secondary Android profiles (Work/Island/Clone >= 10),
                // never for User 0 APK clone slot IDs (2..=4).
                if should_uninstall_profile_main_package(user_id) {
                    let _ = adb_ref
                        .uninstall_package(&serial, user_id, "com.ankama.dofustouch")
                        .await;
                    if let Ok(pm_out) = adb_ref.shell_async(&serial, &["pm", "list", "users"]).await {
                        let users = crate::adb::users::parse_raw_users(&pm_out);
                        if let Some(u) = users.iter().find(|u| u.id == user_id) {
                            let lower_name = u.raw_name.to_lowercase();
                            let is_android_clone = lower_name == "clone" || (u.flags & 0x00001000) != 0;
                            if is_android_clone {
                                let uid_str = user_id.to_string();
                                let _ = adb_ref.shell_async(&serial, &["pm", "remove-user", &uid_str]).await;
                            }
                        }
                    }
                }

                let cache_dir = resolve_cache_dir();
                let signed_dir = cache_dir.join(format!("signed_{}", target_pkg));
                if signed_dir.exists() {
                    let _ = tokio::fs::remove_dir_all(&signed_dir).await;
                }
                let unsigned_apk = cache_dir.join(format!("unsigned_{}.apk", target_pkg));
                if unsigned_apk.exists() {
                    let _ = tokio::fs::remove_file(&unsigned_apk).await;
                }

                epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &serial)
                    .await;
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Compte {} désinstallé.",
                    slot
                )));
            });
            true
        }
        "open_playstore" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let pkg = msg
                .package
                .clone()
                .unwrap_or_else(|| "com.ankama.dofustouch".to_string());
            if !is_valid_android_package(&pkg) {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Identifiant de package Android invalide.".into(),
                ));
                return true;
            }
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    return;
                }
                let intent_url = format!("market://details?id={}", pkg);
                let _ = adb_ref
                    .shell_async(
                        &serial,
                        &["am", "start", "-a", "android.intent.action.VIEW", "-d", &intent_url],
                    )
                    .await;
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[ACTION] Ouverture de Google Play Store sur l'appareil.".to_string(),
                ));
            });
            true
        }
        "launch_team" => {
            let team_id = msg
                .id
                .clone()
                .or_else(|| msg.team_id.clone())
                .unwrap_or_else(window::team::get_active_team_id);
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let adb_ref = ctx.adb.clone();
            let active_codec = if ctx.scrcpy.get_video_codec() == "h265" {
                "H.265"
            } else {
                "H.264"
            };

            ctx.rt_handle.spawn(async move {
                if team_id == "all" {
                    let all_devs = adb_ref.list_devices_async().await.unwrap_or_default();
                    if all_devs.is_empty() {
                        let _ = proxy_ref.send_event(UserEvent::Log(
                            "[WARN] Aucun appareil connecté pour lancer l'équipe.".into(),
                        ));
                        return;
                    }
                    let aliases = window::load_account_aliases();
                    let mut global_slot: u8 = 1;
                    for dev in all_devs {
                        let dev_info = adb_ref.get_device_info(&dev.serial).await;
                        let detected = adb_ref
                            .detect_accounts_detailed(&dev.serial, &dev_info.manufacturer)
                            .await;
                        for d in detected {
                            if d.state == AccountDetectionState::Ready
                                && let Some(uid) = d.user_id
                            {
                                let name = aliases.get(&uid).cloned().unwrap_or(d.display_name);
                                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                    "[ACTION] Ouverture {} (F{}) sur {}...",
                                    name, global_slot, dev.serial
                                )));
                                let log_tx = spawn_scrcpy_log_forwarder(proxy_ref.clone(), None);
                                let _ = scrcpy_ref
                                    .launch_instance_with_slot(
                                        &dev.serial,
                                        uid,
                                        &name,
                                        global_slot,
                                        Some(log_tx),
                                    )
                                    .await;
                                global_slot += 1;
                                tokio::time::sleep(Duration::from_millis(1200)).await;
                            }
                        }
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
                        .launch_instance_with_slot(&dev_ser, member.user_id, &acc_name, slot, Some(log_tx))
                        .await
                    {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec lancement {} : {}",
                            acc_name, e
                        )));
                    }
                    tokio::time::sleep(Duration::from_millis(1200)).await;
                }

                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Équipe '{}' lancée.",
                    team.name
                )));
            });
            true
        }
        "stop_team" => {
            let team_id = msg
                .id
                .clone()
                .or_else(|| msg.team_id.clone())
                .unwrap_or_else(window::team::get_active_team_id);
            if team_id == "all" {
                ctx.scrcpy.stop_all();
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
                        } else {
                            ctx.scrcpy.stop_instance(m.user_id);
                            let s = ctx
                                .active_serial
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .clone();
                            if !s.is_empty() {
                                touched_serials.insert(s);
                            }
                        }
                        let _ = ctx
                            .proxy
                            .send_event(UserEvent::AccountState(m.user_id, false));
                    }
                    for s in touched_serials {
                        let _ = ctx.scrcpy.stop_mirror(&s);
                        let _ = ctx.scrcpy.power_off_tablet(&s);
                    }
                    crate::scrcpy::process::trim_process_working_set();
                    let _ = ctx.proxy.send_event(UserEvent::MirrorState(false));
                    let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                        "[INFO] Équipe '{}' arrêtée.",
                        team.name
                    )));
                }
            }
            true
        }
        "restart_team" => {
            let team_id = msg
                .id
                .clone()
                .or_else(|| msg.team_id.clone())
                .unwrap_or_else(window::team::get_active_team_id);
            let proxy_ref = ctx.proxy.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let fallback_serial = ctx
                .active_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let teams = window::team::load_teams();
            if let Some(team) = teams.into_iter().find(|t| t.id == team_id) {
                ctx.rt_handle.spawn(async move {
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
                });
            }
            true
        }
        _ => false,
    }
}

/// Returns true only for true secondary Android profiles (Work/Island/Clone >= 10),
/// never for User 0 APK clone slot numbers (2..=4).
pub fn should_uninstall_profile_main_package(user_id: u32) -> bool {
    user_id >= 10
}
