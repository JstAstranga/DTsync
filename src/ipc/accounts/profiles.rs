use super::super::{
    broadcast_devices_and_accounts, resolve_serial_async, IpcContext, IpcMessage, UserEvent,
};

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "install_account" | "auto_install_dofus" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let epoch_ref = ctx.accounts_cache_epoch.clone();
            let serial_inner = ctx.active_serial.clone();
            let uid = msg.user_id.unwrap_or(0);

            if !super::should_uninstall_profile_main_package(uid) {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Sélectionnez un profil secondaire Android valide (ID >= 10) pour activer DOFUS Touch."
                        .into(),
                ));
                return true;
            }

            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour activer DOFUS Touch sur ce profil."
                            .into(),
                    ));
                    return;
                }

                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[ACTION] Activation de DOFUS Touch officiel sur le profil {}...",
                    uid
                )));

                let user_str = uid.to_string();
                let _ = adb_ref
                    .shell_async(&serial, &["am", "start-user", &user_str])
                    .await;

                if !adb_ref
                    .is_package_installed(&serial, uid, "com.ankama.dofustouch")
                    .await
                {
                    if let Err(e) = adb_ref.install_existing_dofus(&serial, uid).await {
                        if uid == 150 {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[WARN] Profil Dossier Sécurisé Samsung protégé par Knox : ouvrez le Dossier Sécurisé sur la tablette, appuyez sur + et ajoutez DOFUS Touch. ({})",
                                e
                            )));
                        } else {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec activation profil {} : {}",
                                uid, e
                            )));
                        }
                    } else {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] DOFUS Touch officiel activé sur le profil {} !",
                            uid
                        )));
                    }
                } else {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[INFO] DOFUS Touch est déjà actif sur le profil {}.",
                        uid
                    )));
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
            });
            true
        }
        "uninstall_account" | "remove_profile_app" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let epoch_ref = ctx.accounts_cache_epoch.clone();
            let serial_inner = ctx.active_serial.clone();
            let uid = msg.user_id.unwrap_or(0);

            if !super::should_uninstall_profile_main_package(uid) {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Impossible de retirer DOFUS Touch du profil principal (User 0) depuis DTSync."
                        .into(),
                ));
                return true;
            }

            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&adb_ref, &serial_inner, explicit_ser).await;
                if serial.is_empty() {
                    let _ = proxy_ref.send_event(UserEvent::Log(
                        "[WARN] Aucun appareil connecté pour retirer DOFUS Touch de ce profil."
                            .into(),
                    ));
                    return;
                }

                scrcpy_ref.stop_device_instance(&serial, uid);
                let _ = proxy_ref.send_event(UserEvent::DeviceAccountState(
                    serial.clone(),
                    uid,
                    false,
                ));
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[ACTION] Retrait de DOFUS Touch sur le profil {} (le profil Android reste intact)...",
                    uid
                )));

                match adb_ref
                    .uninstall_package(&serial, uid, "com.ankama.dofustouch")
                    .await
                {
                    Ok(_) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] DOFUS Touch retiré du profil {}.",
                            uid
                        )));
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec retrait sur le profil {} : {}",
                            uid, e
                        )));
                    }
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
            });
            true
        }
        _ => false,
    }
}
