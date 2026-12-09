use super::super::{broadcast_devices_and_accounts, IpcContext, IpcMessage, UserEvent};

fn resolve_saved_target(msg: &IpcMessage) -> Option<String> {
    msg.id
        .clone()
        .or_else(|| msg.ip.clone())
        .or_else(|| msg.endpoint.clone())
        .filter(|s| !s.is_empty() && super::super::is_valid_adb_serial(s))
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "get_saved_devices" => {
            super::emit_saved_devices_list(&ctx.proxy);
            true
        }
        "connect_saved_device" => {
            let ip = msg.ip.clone().unwrap_or_default();
            let port = msg.port.unwrap_or(5555);
            let trimmed = ip.trim();
            if trimmed.is_empty() {
                return true;
            }
            let (raw_host, _) = super::split_ip_port(trimmed);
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
                        paused_ref
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .remove(&endpoint);
                        super::finalize_wifi_connected(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &serial_target,
                            &wifi_serial,
                            Some(&paused_ref),
                        )
                        .await;
                        broadcast_devices_and_accounts(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &paused_ref,
                            &wifi_serial,
                        )
                        .await;
                        super::emit_saved_devices_list(&proxy_ref);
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
            if let Some(target) = resolve_saved_target(msg) {
                crate::adb::wifi::delete_saved_device(&target);
                let adb_disc = ctx.adb.clone();
                let t = target.clone();
                ctx.rt_handle.spawn(async move {
                    let _ = adb_disc.disable_wifi_mode(Some(&t)).await;
                });
                super::emit_saved_devices_list(&ctx.proxy);
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Appareil {} retiré.",
                    target
                )));
            }
            true
        }
        "set_device_auto_connect" | "toggle_device_auto_connect" => {
            if let Some(target) = resolve_saved_target(msg) {
                let enabled = msg.enabled.unwrap_or(false);
                crate::adb::wifi::set_device_auto_connect(&target, enabled);
                super::emit_saved_devices_list(&ctx.proxy);
            }
            true
        }
        _ => false,
    }
}
