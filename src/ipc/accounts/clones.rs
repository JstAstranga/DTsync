use tao::event_loop::EventLoopProxy;

use super::super::{
    broadcast_devices_and_accounts, emit_clone_progress_from_log, resolve_cache_dir,
    resolve_serial_async, resolve_tools_dir, IpcContext, IpcMessage, UserEvent,
};

fn send_clone_progress(
    proxy: &EventLoopProxy<UserEvent>,
    slot: u8,
    serial: &str,
    percent: u8,
    label: impl Into<String>,
    completed: bool,
    failed: bool,
) {
    let _ = proxy.send_event(UserEvent::CloneProgress {
        slot,
        serial: serial.to_string(),
        percent,
        label: label.into(),
        completed,
        failed,
    });
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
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
            let is_profile_install =
                action_norm == "install_account" || action_norm == "auto_install_dofus";
            let has_pkg = msg.package.is_some();

            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour configurer le compte.".into(),
                    ));
                    return;
                }

                if is_profile_install && super::should_uninstall_profile_main_package(uid) && !has_pkg
                {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[ACTION] Activation de Dofus Touch sur le profil {}...",
                        uid
                    )));
                    let user_str = uid.to_string();
                    let _ = adb_ref
                        .shell_async(&serial, &["am", "start-user", &user_str])
                        .await;
                    if !adb_ref
                        .is_package_installed(&serial, uid, "com.ankama.dofustouch")
                        .await
                        && let Err(e) = adb_ref.install_existing_dofus(&serial, uid).await
                    {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec activation profil {} : {}",
                            uid, e
                        )));
                        send_clone_progress(
                            &proxy_ref,
                            slot,
                            &serial,
                            0,
                            format!("Échec activation profil {} : {}", uid, e),
                            false,
                            true,
                        );
                        epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        broadcast_devices_and_accounts(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &paused_ref,
                            &serial,
                        )
                        .await;
                        return;
                    }
                    epoch_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    broadcast_devices_and_accounts(
                        &adb_ref,
                        &scrcpy_ref,
                        &proxy_ref,
                        &paused_ref,
                        &serial,
                    )
                    .await;
                    send_clone_progress(
                        &proxy_ref,
                        slot,
                        &serial,
                        100,
                        format!("Profil {} activé !", uid),
                        true,
                        false,
                    );
                    return;
                }

                send_clone_progress(
                    &proxy_ref,
                    slot,
                    &serial,
                    10,
                    "Initialisation de la préparation...",
                    false,
                    false,
                );
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[ACTION] Préparation du Compte {} en cours...",
                    slot
                )));

                let cache_dir = resolve_cache_dir();
                let tools_dir = match resolve_tools_dir() {
                    Ok(dir) => dir,
                    Err(e) => {
                        send_clone_progress(&proxy_ref, slot, &serial, 0, e.to_string(), false, true);
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Outils requis introuvables ou invalides : {}",
                            e
                        )));
                        return;
                    }
                };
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
                        send_clone_progress(
                            &proxy_ref,
                            slot,
                            &serial,
                            100,
                            "Compte opérationnel !",
                            true,
                            false,
                        );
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
                        send_clone_progress(&proxy_ref, slot, &serial, 0, e.to_string(), false, true);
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
                if super::should_uninstall_profile_main_package(user_id) {
                    let _ = adb_ref
                        .uninstall_package(&serial, user_id, "com.ankama.dofustouch")
                        .await;
                    if let Ok(pm_out) = adb_ref.shell_async(&serial, &["pm", "list", "users"]).await
                    {
                        let users = crate::adb::users::parse_raw_users(&pm_out);
                        if let Some(u) = users.iter().find(|u| u.id == user_id) {
                            let lower_name = u.raw_name.to_lowercase();
                            let is_android_clone =
                                lower_name == "clone" || (u.flags & 0x00001000) != 0;
                            if is_android_clone {
                                let uid_str = user_id.to_string();
                                let _ = adb_ref
                                    .shell_async(&serial, &["pm", "remove-user", &uid_str])
                                    .await;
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
                broadcast_devices_and_accounts(
                    &adb_ref,
                    &scrcpy_ref,
                    &proxy_ref,
                    &paused_ref,
                    &serial,
                )
                .await;
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Compte {} désinstallé.",
                    slot
                )));
            });
            true
        }
        _ => false,
    }
}
