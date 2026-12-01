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
            let paused_ref = ctx.paused_devices.clone();
            let serial_inner = ctx.active_serial.clone();
            let uid_opt = msg.user_id;
            let slot_opt = msg.slot;
            let name_opt = msg.name.clone();
            let auto_tile = msg.auto_tile.unwrap_or_else(|| {
                window::settings::load_app_settings()
                    .get("dtsync_auto_tile_after_launch")
                    .is_some_and(|v| v == "true")
            });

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
                    let slot = slot_opt.unwrap_or_else(|| scrcpy_ref.get_account_slot_for_device(&serial, uid));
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
                        let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(serial, uid, false));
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
                let mut seen_hw: std::collections::HashSet<String> = std::collections::HashSet::new();
                let mut seen_ip: std::collections::HashSet<String> = std::collections::HashSet::new();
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
                    let hw_id = if !info.hw_serial.is_empty() {
                        info.hw_serial.clone()
                    } else {
                        d.serial.clone()
                    };
                    let ip = if !info.wifi_ip.is_empty() {
                        info.wifi_ip.clone()
                    } else if d.serial.contains(':') {
                        d.serial.split(':').next().unwrap_or_default().to_string()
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
                    if paused_set.contains(&d.serial) {
                        continue;
                    }
                    unique_devs.push((d.serial, info.manufacturer));
                }

                let aliases = window::load_account_aliases();
                let target_explicit = explicit_ser.filter(|s| !s.trim().is_empty() && s.trim() != "all");
                let mut global_slot: u8 = 1;
                let mut launched_any = false;

                for (dev_serial, manufacturer) in unique_devs {
                    let detected = adb_ref
                        .detect_accounts_detailed(&dev_serial, &manufacturer)
                        .await;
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
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone()).filter(|s| !s.trim().is_empty() && s.trim() != "all");
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();

            ctx.rt_handle.spawn(async move {
                let mut active_pairs: Vec<(String, u32)> = scrcpy_ref
                    .active_device_processes
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .keys()
                    .filter(|(s, _)| explicit_ser.as_ref().is_none_or(|exp| s == exp))
                    .cloned()
                    .collect();

                if active_pairs.is_empty()
                    && let Some(ref exp) = explicit_ser
                {
                    let serial = resolve_serial_async(&adb_ref, &serial_inner, Some(exp.clone())).await;
                    active_pairs = scrcpy_ref
                        .active_device_processes
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .keys()
                        .filter(|(s, _)| s == &serial)
                        .cloned()
                        .collect();
                }

                if active_pairs.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun compte actif à relancer.".into(),
                    ));
                    return;
                }
                let aliases = window::load_account_aliases();
                active_pairs.sort_by_key(|(s, uid)| (s.clone(), scrcpy_ref.get_account_slot_for_device(s, *uid)));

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
            let active_ser = ctx
                .active_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                let devs = adb_ref.list_devices_async().await.unwrap_or_default();
                for dev in &devs {
                    let _ = scrcpy_ref.power_off_tablet(&dev.serial);
                    for uid in [0u32, 2, 3, 4, 10, 13, 150, 999] {
                        let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(
                            dev.serial.clone(),
                            uid,
                            false,
                        ));
                    }
                }
                if !active_ser.is_empty() && !devs.iter().any(|d| d.serial == active_ser) {
                    let _ = scrcpy_ref.power_off_tablet(&active_ser);
                }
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
        "focus_account" => {
            if let Some(s) = msg.slot {
                window::focus_account(s as u32);
            } else if let Some(uid) = msg.user_id {
                let explicit_ser = msg.device_serial.as_deref().or(msg.serial.as_deref()).unwrap_or_default();
                let slot = ctx.scrcpy.get_account_slot_for_device(explicit_ser, uid);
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
        "set_account_class" => {
            let class_id = msg.name.as_deref().unwrap_or_default().trim();
            if let Some(uid) = msg.user_id {
                let aliases = window::load_account_aliases();
                let order = window::load_account_order();
                let pids = ctx.scrcpy.active_user_pids();
                let mut class_map: std::collections::HashMap<String, String> = window::settings::load_app_settings()
                    .get("dtsync_account_classes")
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .unwrap_or_default();
                let explicit_ser = msg
                    .device_serial
                    .as_deref()
                    .or(msg.serial.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let key = match explicit_ser {
                    Some(ser) => format!("{}:{}", ser, uid),
                    None => uid.to_string(),
                };
                if class_id.is_empty() {
                    class_map.remove(&key);
                    if explicit_ser.is_none() {
                        class_map.remove(&uid.to_string());
                    }
                } else {
                    class_map.insert(key, class_id.to_string());
                }
                if let Ok(json) = serde_json::to_string(&class_map) {
                    let _ = window::save_app_setting("dtsync_account_classes", &json);
                }
                window::focus::update_game_window_titles_order_with_classes(
                    &order,
                    &aliases,
                    Some(&pids),
                    Some(&class_map),
                );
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
        "toggle_pip" => {
            let slot_override = msg.user_id.map(|uid| {
                let explicit_ser = msg
                    .device_serial
                    .as_deref()
                    .or(msg.serial.as_deref())
                    .unwrap_or_default();
                ctx.scrcpy.get_account_slot_for_device(explicit_ser, uid) as u32
            });
            match window::focus::toggle_active_or_account_pip_with_slot(
                msg.user_id,
                slot_override,
                msg.enabled,
            ) {
                Ok(is_pip) => {
                    let _ = ctx.proxy.send_event(UserEvent::Log(if is_pip {
                        "[ACTION] Mode Mini-Fenêtre (PiP) activé.".into()
                    } else {
                        "[INFO] Mode Mini-Fenêtre (PiP) désactivé.".into()
                    }));
                    let json = window::focus::list_active_game_windows_json();
                    let _ = ctx.proxy.send_event(UserEvent::ActiveWindows(json));
                }
                Err(e) => {
                    let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                        "[WARN] Mode PiP indisponible : {}",
                        e
                    )));
                }
            }
            true
        }
        "list_active_game_windows" | "get_active_windows" => {
            let json = window::focus::list_active_game_windows_json();
            let _ = ctx.proxy.send_event(UserEvent::ActiveWindows(json));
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
            let slot = msg.slot.unwrap_or(2).clamp(2, 10);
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
                        && let Err(e) = adb_ref.install_existing_dofus(&serial, uid).await
                    {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec activation profil {} : {}",
                            uid, e
                        )));
                        let _ = proxy_ref.send_event(UserEvent::CloneProgress {
                            slot,
                            serial: serial.clone(),
                            percent: 0,
                            label: format!("Échec activation profil {} : {}", uid, e),
                            completed: false,
                            failed: true,
                        });
                        epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &serial)
                            .await;
                        return;
                    }
                    epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    broadcast_devices_and_accounts(&adb_ref, &scrcpy_ref, &proxy_ref, &paused_ref, &serial)
                        .await;
                    let _ = proxy_ref.send_event(UserEvent::CloneProgress {
                        slot,
                        serial: serial.clone(),
                        percent: 100,
                        label: format!("Profil {} activé !", uid),
                        completed: true,
                        failed: false,
                    });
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
                            label: e.to_string(),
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
            let slot = msg.slot.unwrap_or(2).clamp(2, 10);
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
                let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(
                    serial.clone(),
                    user_id,
                    false,
                ));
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
            let auto_tile = msg.auto_tile.unwrap_or_else(|| {
                window::settings::load_app_settings()
                    .get("dtsync_auto_tile_after_launch")
                    .is_some_and(|v| v == "true")
            });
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
                    let mut seen_hw = std::collections::HashSet::new();
                    let mut seen_ip = std::collections::HashSet::new();
                    let aliases = window::load_account_aliases();
                    let mut global_slot: u8 = 1;
                    let mut launched_any = false;
                    for dev in all_devs {
                        if paused_set.contains(&dev.serial) || scrcpy_ref.is_device_hidden(&dev.serial) {
                            continue;
                        }
                        let dev_info = adb_ref.get_device_info(&dev.serial).await;
                        if (!dev_info.hw_serial.is_empty() && scrcpy_ref.is_device_hidden(&dev_info.hw_serial))
                            || (!dev_info.wifi_ip.is_empty() && scrcpy_ref.is_device_hidden(&dev_info.wifi_ip))
                        {
                            continue;
                        }
                        let hw_id = if !dev_info.hw_serial.is_empty() {
                            dev_info.hw_serial.clone()
                        } else {
                            dev.serial.clone()
                        };
                        let ip = if !dev_info.wifi_ip.is_empty() {
                            dev_info.wifi_ip.clone()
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
                            global_slot += 1;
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
                    let preset = match qp.trim().to_lowercase().as_str() {
                        "ultra" | "120" => crate::scrcpy::QualityPreset::Ultra,
                        "balanced" | "equilibre" | "45" => crate::scrcpy::QualityPreset::Balanced,
                        "eco" | "30" => crate::scrcpy::QualityPreset::Eco,
                        _ => crate::scrcpy::QualityPreset::Performance,
                    };
                    scrcpy_ref.set_preset(preset);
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
                        .launch_instance_with_slot(&dev_ser, member.user_id, &acc_name, slot, Some(log_tx))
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

                if bundle_comfort {
                    for s in &touched_devices {
                        let _ = scrcpy_ref.turn_tablet_screen_off(s).await;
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
                        if !ctx.scrcpy.has_active_instance_on(&s) {
                            let _ = ctx.scrcpy.stop_mirror(&s);
                            let _ = ctx.scrcpy.power_off_tablet(&s);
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
            let team_id = msg
                .id
                .clone()
                .or_else(|| msg.team_id.clone())
                .unwrap_or_else(window::team::get_active_team_id);
            let proxy_ref = ctx.proxy.clone();
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                if team_id == "all" {
                    let active_pairs: Vec<(String, u32)> = scrcpy_ref
                        .active_device_processes
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .keys()
                        .cloned()
                        .collect();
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
                    let fallback_serial = resolve_serial_async(&adb_ref, &serial_inner, None).await;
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
        "whitelist_battery_apps" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    report_no_device_reason(
                        &adb_ref,
                        &proxy_ref,
                        "[WARN] Aucun appareil connecté pour la liste blanche batterie.",
                    )
                    .await;
                    return;
                }
                match adb_ref.whitelist_battery_optimization(&serial).await {
                    Ok(count) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Liste blanche batterie Android (Doze) appliquée à {} paquet(s) sur {}.",
                            count, serial
                        )));
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[WARN] Liste blanche batterie impossible sur {} : {}",
                            serial, e
                        )));
                    }
                }
            });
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
