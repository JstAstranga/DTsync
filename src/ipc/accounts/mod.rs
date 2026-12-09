use crate::window;

use super::{resolve_serial_async, IpcContext, IpcMessage, UserEvent};

pub mod clones;
pub mod launch;
pub mod teams;

pub fn handle_account_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "launch" | "launch_all" | "launch_account" | "restart_account" | "restart_all"
        | "apply_and_relaunch" | "stop_account" | "stop_all" => launch::handle(ctx, action_norm, msg),

        "install_account" | "auto_install_dofus" | "create_clone" | "auto_clone_account"
        | "clone_account" | "delete_clone" | "uninstall_clone" => clones::handle(ctx, action_norm, msg),

        "launch_team" | "stop_team" | "restart_team" => teams::handle(ctx, action_norm, msg),

        "focus_account" => {
            if let Some(s) = msg.slot {
                window::focus_account(s as u32);
            } else if let Some(uid) = msg.user_id {
                let explicit_ser = msg
                    .device_serial
                    .as_deref()
                    .or(msg.serial.as_deref())
                    .unwrap_or_default();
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
            let class_id = msg
                .class_id
                .as_deref()
                .or(msg.name.as_deref())
                .unwrap_or_default()
                .trim();
            if let Some(uid) = msg.user_id {
                let aliases = window::load_account_aliases();
                let order = window::load_account_order();
                let pids = ctx.scrcpy.active_user_pids();
                let mut class_map: std::collections::HashMap<String, String> =
                    window::settings::load_app_settings()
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
                    class_map.remove(&uid.to_string());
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
        "open_playstore" => {
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let pkg = msg
                .package
                .clone()
                .unwrap_or_else(|| "com.ankama.dofustouch".to_string());
            if !super::is_valid_android_package(&pkg) {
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
        "whitelist_battery_apps"
        | "set_battery_unrestricted"
        | "toggle_battery_unrestricted" => {
            let current_setting = window::settings::load_app_settings()
                .get("dtsync_battery_unrestricted")
                .is_some_and(|v| v == "true");
            let enabled =
                resolve_battery_unrestricted_enabled(action_norm, msg.enabled, current_setting);
            let _ = window::settings::save_app_setting(
                "dtsync_battery_unrestricted",
                if enabled { "true" } else { "false" },
            );

            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_inner = ctx.active_serial.clone();
            let msg_clone = msg.clone();
            ctx.rt_handle.spawn(async move {
                let serials = super::resolve_target_serials_async(
                    &adb_ref,
                    &scrcpy_ref,
                    &serial_inner,
                    &msg_clone,
                )
                .await;
                if serials.is_empty() {
                    super::report_no_device_reason(
                        &adb_ref,
                        &proxy_ref,
                        "[WARN] Aucun appareil connecté pour la liste blanche batterie.",
                    )
                    .await;
                    return;
                }
                for serial in serials {
                    match adb_ref.set_battery_optimization_whitelist(&serial, enabled).await {
                        Ok(count) => {
                            let status_txt = if enabled { "activée" } else { "désactivée" };
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Liste blanche batterie Android (Doze) {} pour {} paquet(s) sur {}.",
                                status_txt, count, serial
                            )));
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[WARN] Liste blanche batterie impossible sur {} : {}",
                                serial, e
                            )));
                        }
                    }
                }
            });
            true
        }
        _ => false,
    }
}

pub(super) fn resolve_auto_tile(msg: &IpcMessage) -> bool {
    msg.auto_tile.unwrap_or_else(|| {
        window::settings::load_app_settings()
            .get("dtsync_auto_tile_after_launch")
            .is_some_and(|v| v == "true")
    })
}

pub(super) fn active_device_pairs(scrcpy: &crate::scrcpy::ScrcpyManager) -> Vec<(String, u32)> {
    scrcpy
        .active_device_processes
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .keys()
        .cloned()
        .collect()
}

pub(super) async fn restore_dnd_and_power_off_for_all(
    adb: &crate::adb::AdbClient,
    scrcpy: &crate::scrcpy::ScrcpyManager,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
    active_pairs: Vec<(String, u32)>,
    active_ser: String,
    emit_account_state_reset: bool,
) {
    let devs = adb.list_devices_async().await.unwrap_or_default();
    let mut cleared = std::collections::HashSet::new();
    let mut dnd_serials = std::collections::HashSet::new();
    for (ser, uid) in active_pairs {
        cleared.insert((ser.clone(), uid));
        if !ser.is_empty() {
            dnd_serials.insert(ser.clone());
        }
        let _ = proxy.send_event(UserEvent::DeviceAccountState(ser, uid, false));
    }
    for dev in &devs {
        if !dev.serial.is_empty() {
            dnd_serials.insert(dev.serial.clone());
        }
        let _ = scrcpy.power_off_tablet(&dev.serial);
        if emit_account_state_reset {
            for uid in [0u32, 2, 3, 4, 10, 13, 150, 999] {
                if cleared.insert((dev.serial.clone(), uid)) {
                    let _ = proxy.send_event(UserEvent::DeviceAccountState(
                        dev.serial.clone(),
                        uid,
                        false,
                    ));
                }
            }
        }
    }
    if !active_ser.is_empty() {
        dnd_serials.insert(active_ser.clone());
        if emit_account_state_reset && !devs.iter().any(|d| d.serial == active_ser) {
            let _ = scrcpy.power_off_tablet(&active_ser);
        }
    }
    for pending_ser in crate::adb::recovery::list_serials_with_pending_auto_dnd() {
        if !pending_ser.is_empty() {
            dnd_serials.insert(pending_ser);
        }
    }
    for ser in dnd_serials {
        let _ = adb.restore_tablet_dnd_if_saved(&ser).await;
    }
}

/// Returns true only for true secondary Android profiles (Work/Island/Clone >= 10),
/// never for User 0 APK clone slot numbers (2..=4).
pub fn should_uninstall_profile_main_package(user_id: u32) -> bool {
    user_id >= 10
}

pub fn resolve_battery_unrestricted_enabled(
    action_norm: &str,
    msg_enabled: Option<bool>,
    current_setting: bool,
) -> bool {
    msg_enabled.unwrap_or_else(|| {
        if action_norm == "toggle_battery_unrestricted" {
            !current_setting
        } else {
            true
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_battery_unrestricted_enabled_modes() {
        assert!(resolve_battery_unrestricted_enabled("whitelist_battery_apps", None, false));
        assert!(resolve_battery_unrestricted_enabled("whitelist_battery_apps", Some(true), false));
        assert!(!resolve_battery_unrestricted_enabled("whitelist_battery_apps", Some(false), true));
        assert!(!resolve_battery_unrestricted_enabled("set_battery_unrestricted", Some(false), true));
        assert!(resolve_battery_unrestricted_enabled("toggle_battery_unrestricted", None, false));
        assert!(!resolve_battery_unrestricted_enabled("toggle_battery_unrestricted", None, true));
    }
}
