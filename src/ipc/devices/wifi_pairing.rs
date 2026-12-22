use std::time::Duration;

use crate::adb::device::{DeviceInfo, DeviceVitals};

use super::super::{broadcast_devices_and_accounts, IpcContext, IpcMessage, UserEvent};

fn browse_mdns_pairing_native(
    service_prefix: &str,
    run_flag: &std::sync::atomic::AtomicBool,
    seq_flag: &std::sync::atomic::AtomicU64,
    my_seq: u64,
    timeout: Duration,
) -> Option<Option<(String, u16)>> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};

    let mdns = ServiceDaemon::new().ok()?;
    let Ok(rx) = mdns.browse("_adb-tls-pairing._tcp.local.") else {
        let _ = mdns.shutdown();
        return None;
    };
    let deadline = std::time::Instant::now() + timeout;
    let mut found = None;
    while std::time::Instant::now() < deadline
        && run_flag.load(std::sync::atomic::Ordering::Relaxed)
        && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
    {
        if let Ok(ServiceEvent::ServiceResolved(info)) = rx.recv_timeout(Duration::from_millis(250))
            && info.get_fullname().contains(service_prefix)
            && let Some(ip) = info.get_addresses_v4().into_iter().next()
        {
            found = Some((ip.to_string(), info.get_port()));
            break;
        }
    }
    let _ = mdns.shutdown();
    Some(found)
}

async fn query_mdns_services_stdout(adb_path: &std::path::Path) -> Option<String> {
    crate::storage::verify_adb_companions_once().ok()?;
    let mut cmd = tokio::process::Command::new(adb_path);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x08000000);
        cmd.env("ADB_LIBUSB", "0");
    }
    cmd.stdin(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
    cmd.env_remove("ADB_MDNS_OPENSCREEN");
    cmd.arg("mdns").arg("services");
    let out = tokio::time::timeout(Duration::from_secs(3), cmd.output())
        .await
        .ok()?
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "toggle_wifi_mode" | "enable_wifi_mode" | "connect_wifi" | "wifi_mode"
        | "disconnect_wifi" | "disable_wifi_mode" => {
            let explicit_ser = super::msg_serial(msg);
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let paused_ref = ctx.paused_devices.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();
            let action = action_norm.to_string();

            ctx.rt_handle.spawn(async move {
                let devs = adb_ref.list_devices_async().await.unwrap_or_default();
                let current_serial = serial_target.lock().unwrap_or_else(|p| p.into_inner()).clone();
                let preferred_serial = explicit_ser
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| current_serial.clone());
                let active_wifi_dev = devs
                    .iter()
                    .find(|d| d.serial == preferred_serial && super::is_wifi_serial(&d.serial))
                    .or_else(|| {
                        if super::is_wifi_serial(&preferred_serial) || preferred_serial.is_empty() {
                            devs.iter().find(|d| super::is_wifi_serial(&d.serial))
                        } else {
                            None
                        }
                    })
                    .map(|d| d.serial.clone());
                let active_usb_dev = devs
                    .iter()
                    .find(|d| d.serial == preferred_serial && !super::is_wifi_serial(&d.serial))
                    .or_else(|| devs.iter().find(|d| !super::is_wifi_serial(&d.serial)))
                    .map(|d| d.serial.clone());
                let is_wifi_connected = if super::is_wifi_serial(&preferred_serial) {
                    devs.iter().any(|d| d.serial == preferred_serial)
                        || current_serial == preferred_serial
                } else if devs
                    .iter()
                    .any(|d| d.serial == preferred_serial && !super::is_wifi_serial(&d.serial))
                {
                    false
                } else {
                    active_wifi_dev.is_some() || super::is_wifi_serial(&current_serial)
                };
                let is_explicit_disconnect =
                    action == "disconnect_wifi" || action == "disable_wifi_mode";

                if is_explicit_disconnect || (action.contains("toggle") && is_wifi_connected) {
                    let wifi_endpoint = active_wifi_dev.or_else(|| {
                        if super::is_wifi_serial(&current_serial) {
                            Some(current_serial.clone())
                        } else {
                            None
                        }
                    });
                    match adb_ref.disable_wifi_mode(wifi_endpoint.as_deref()).await {
                        Ok(disc_msg) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Wi-Fi déconnecté ({}).",
                                disc_msg
                            )));
                            let next_serial = adb_ref
                                .list_devices_async()
                                .await
                                .unwrap_or_default()
                                .into_iter()
                                .find(|d| !super::is_wifi_serial(&d.serial))
                                .map(|d| d.serial)
                                .unwrap_or_default();
                            *serial_target.lock().unwrap_or_else(|p| p.into_inner()) =
                                next_serial.clone();
                            if !next_serial.is_empty() {
                                let info = adb_ref.get_device_info(&next_serial).await;
                                let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info));
                            } else {
                                let _ = proxy_ref
                                    .send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                                let _ = proxy_ref
                                    .send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                            }
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec déconnexion Wi-Fi : {}",
                                e
                            )));
                        }
                    }
                    return;
                }

                if let Some(usb_serial) = active_usb_dev {
                    *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = usb_serial.clone();
                    match adb_ref.enable_wifi_mode(&usb_serial).await {
                        Ok(wifi_serial) => {
                            super::finalize_wifi_connected(
                                &adb_ref,
                                &scrcpy_ref,
                                &proxy_ref,
                                &serial_target,
                                &wifi_serial,
                                None,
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
                            let _ = super::emit_usb_debug_status(&adb_ref, &proxy_ref).await;
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Wi-Fi actif sur {} : vous pouvez débrancher le câble USB.",
                                wifi_serial
                            )));
                        }
                        Err(e) => {
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec activation Wi-Fi : {}",
                                e
                            )));
                        }
                    }
                } else if let Some(wifi_serial) = adb_ref.try_auto_reconnect().await {
                    *serial_target.lock().unwrap_or_else(|p| p.into_inner()) = wifi_serial.clone();
                    let info = adb_ref.get_device_info(&wifi_serial).await;
                    let _ = proxy_ref.send_event(UserEvent::DeviceInfo(info));
                    let _ = proxy_ref.send_event(UserEvent::Log(format!(
                        "[SUCCESS] Reconnecté en Wi-Fi à {}.",
                        wifi_serial
                    )));
                } else {
                    if let Some(ip) = adb_ref.detect_wifi_ip("").await {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!("[WIFI_IP:{}]", ip)));
                    }
                    let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_OPEN]".into()));
                }
            });
            true
        }
        "open_wifi_modal" | "detect_wifi_ip" => {
            let adb_ref = ctx.adb.clone();
            let serial_str = ctx
                .active_serial
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let proxy_ref = ctx.proxy.clone();
            let open_after = action_norm == "open_wifi_modal";
            ctx.rt_handle.spawn(async move {
                if let Some(ip) = adb_ref.detect_wifi_ip(&serial_str).await {
                    let _ = proxy_ref.send_event(UserEvent::Log(format!("[WIFI_IP:{}]", ip)));
                }
                let _ = super::emit_usb_debug_status(&adb_ref, &proxy_ref).await;
                if open_after {
                    let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_OPEN]".into()));
                }
            });
            true
        }
        "check_usb_debugging" | "test_usb_debugging" => {
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                let status = super::emit_usb_debug_status(&adb_ref, &proxy_ref).await;
                let log_msg = match status.state.as_str() {
                    "usb_ready" => format!("[SUCCESS] Test USB : {}", status.detail),
                    "wifi_only" => format!("[INFO] Test USB : {}", status.detail),
                    "unauthorized" | "offline" => format!("[WARN] Test USB : {}", status.detail),
                    _ => "[WARN] Test USB : Débogage USB non détecté. Vérifiez le câble et les Options développeur.".to_string(),
                };
                let _ = proxy_ref.send_event(UserEvent::Log(log_msg));
            });
            true
        }
        "scan_lan_devices" | "start_lan_scan" => {
            let adb_ref = ctx.adb.clone();
            let proxy_ref = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                let _ = proxy_ref.send_event(UserEvent::Log(
                    "[ACTION] Recherche des appareils sur le réseau Wi-Fi local...".into(),
                ));
                let devices = adb_ref.scan_lan_devices().await;
                let count = devices.len();
                let open_count = devices.iter().filter(|d| d.is_adb_open).count();
                let json = serde_json::to_string(&devices).unwrap_or_else(|_| "[]".to_string());
                let _ = proxy_ref.send_event(UserEvent::LanScanResults(json));
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Scan Wi-Fi terminé : {} appareil(s) détecté(s) ({} prêt(s)).",
                    count, open_count
                )));
            });
            true
        }
        "connect_wifi_direct" => {
            let endpoint = msg
                .endpoint
                .clone()
                .or_else(|| {
                    msg.ip
                        .as_ref()
                        .map(|ip| format!("{}:{}", ip.trim(), msg.port.unwrap_or(5555)))
                })
                .unwrap_or_default();
            let valid_endpoint = endpoint.trim().split_once(':').is_some_and(|(ip, p)| {
                crate::adb::wifi::is_valid_ipv4(ip) && p.parse::<u16>().is_ok_and(|port| port > 0)
            });
            if !valid_endpoint {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Saisissez une adresse IPv4 et un port valides (ex. 192.168.1.50:5555).".into(),
                ));
                return true;
            }
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();
            ctx.rt_handle.spawn(async move {
                scrcpy_ref.clear_auto_connect_suppression();
                scrcpy_ref.unhide_device(&endpoint);
                match adb_ref.connect_wifi_endpoint(&endpoint).await {
                    Ok(wifi_serial) => {
                        super::finalize_wifi_connected(
                            &adb_ref,
                            &scrcpy_ref,
                            &proxy_ref,
                            &serial_target,
                            &wifi_serial,
                            None,
                        )
                        .await;
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Connecté en Wi-Fi à {}.",
                            wifi_serial
                        )));
                        let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Connexion Wi-Fi échouée ({}) : {}",
                            endpoint, e
                        )));
                    }
                }
            });
            true
        }
        "pair_wireless_debugging" => {
            let ip_clean = msg.ip.clone().unwrap_or_default().trim().to_string();
            if !crate::adb::wifi::is_valid_ipv4(&ip_clean) {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Saisissez une adresse IPv4 valide.".into(),
                ));
                return true;
            }
            let pair_port = msg.pair_port.unwrap_or(5555);
            let connect_port = msg.port.unwrap_or(pair_port);
            let code = msg.code.clone().unwrap_or_default();
            if pair_port == 0
                || !code.trim().chars().all(|c| c.is_ascii_digit())
                || code.trim().len() < 4
            {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[WARN] Port ou code d'appairage invalide.".into(),
                ));
                return true;
            }
            let pair_endpoint = format!("{}:{}", ip_clean, pair_port);
            let adb_ref = ctx.adb.clone();
            let scrcpy_ref = ctx.scrcpy.clone();
            let proxy_ref = ctx.proxy.clone();
            let serial_target = ctx.active_serial.clone();

            ctx.rt_handle.spawn(async move {
                match adb_ref.pair_wireless_device(&pair_endpoint, &code).await {
                    Ok(_) => {
                        let mut candidates = Vec::new();
                        for _attempt in 0..4 {
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            if let Some(stdout) = query_mdns_services_stdout(&adb_ref.adb_path).await {
                                for (_n, m_ip, m_port) in
                                    crate::adb::wifi::parse_mdns_services(&stdout)
                                {
                                    if m_ip == ip_clean && m_port != pair_port {
                                        let ep = format!("{}:{}", m_ip, m_port);
                                        if !candidates.contains(&ep) {
                                            candidates.push(ep);
                                        }
                                    }
                                }
                            }
                            if !candidates.is_empty() {
                                break;
                            }
                        }
                        if connect_port != 0 && connect_port != pair_port && connect_port != 5555 {
                            let custom_ep = format!("{}:{}", ip_clean, connect_port);
                            if !candidates.contains(&custom_ep) {
                                candidates.push(custom_ep);
                            }
                        }
                        let ep_5555 = format!("{}:5555", ip_clean);
                        if !candidates.contains(&ep_5555) {
                            candidates.push(ep_5555);
                        }
                        let mut connected = None;
                        for ep in &candidates {
                            if let Ok(ser) = adb_ref.connect_wifi_endpoint(ep).await {
                                connected = Some(ser);
                                break;
                            }
                        }
                        if connected.is_none()
                            && let Ok(devs) = adb_ref.list_devices_async().await
                        {
                            connected = devs
                                .into_iter()
                                .find(|d| d.serial.contains(&ip_clean))
                                .map(|d| d.serial);
                        }
                        if let Some(wifi_serial) = connected {
                            super::finalize_wifi_connected(
                                &adb_ref,
                                &scrcpy_ref,
                                &proxy_ref,
                                &serial_target,
                                &wifi_serial,
                                None,
                            )
                            .await;
                            let _ = proxy_ref.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Appairé et connecté en Wi-Fi à {}.",
                                wifi_serial
                            )));
                            let _ = proxy_ref.send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                        } else {
                            let _ = proxy_ref.send_event(UserEvent::Log(
                                "[ERROR] Appairé mais port de connexion introuvable. Vérifiez que le débogage sans fil reste activé.".into(),
                            ));
                        }
                    }
                    Err(e) => {
                        let _ = proxy_ref.send_event(UserEvent::Log(format!(
                            "[ERROR] Échec appairage Wi-Fi : {}",
                            e
                        )));
                    }
                }
            });
            true
        }
        "start_qr_pairing" => {
            ctx.qr_pairing_active
                .store(false, std::sync::atomic::Ordering::Relaxed);
            let my_seq = ctx
                .qr_pairing_seq
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                + 1;
            let seq_flag = ctx.qr_pairing_seq.clone();
            let (service, pwd, payload) = crate::adb::wifi::generate_secure_qr_pairing_payload();
            let svg = crate::adb::wifi::generate_qr_svg(&payload).unwrap_or_default();
            let _ = ctx.proxy.send_event(UserEvent::QrPairingSvg {
                service: service.clone(),
                password: pwd.clone(),
                svg,
            });
            let _ = ctx
                .proxy
                .send_event(UserEvent::QrPairingStatus("waiting".to_string()));
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[QR-CODE] Session d'appairage ouverte (Service : {}, Code : ******).",
                service
            )));

            let adb_path = ctx.adb.adb_path.clone();
            let proxy_task = ctx.proxy.clone();
            let adb_task = ctx.adb.clone();
            let scrcpy_task = ctx.scrcpy.clone();
            let serial_target = ctx.active_serial.clone();
            let paused_task = ctx.paused_devices.clone();
            ctx.qr_pairing_active
                .store(true, std::sync::atomic::Ordering::Relaxed);
            let run_flag = ctx.qr_pairing_active.clone();

            ctx.rt_handle.spawn(async move {
                let native_service = service.clone();
                let native_run = run_flag.clone();
                let native_seq = seq_flag.clone();
                let native_res = tokio::task::spawn_blocking(move || {
                    browse_mdns_pairing_native(
                        &native_service,
                        &native_run,
                        &native_seq,
                        my_seq,
                        Duration::from_secs(120),
                    )
                })
                .await
                .ok()
                .flatten();

                let mut found = if let Some(res) = native_res {
                    res
                } else {
                    let start = std::time::Instant::now();
                    let mut fallback_found = None;
                    while run_flag.load(std::sync::atomic::Ordering::Relaxed)
                        && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                        && start.elapsed().as_secs() < 120
                    {
                        tokio::time::sleep(Duration::from_millis(1000)).await;
                        if !run_flag.load(std::sync::atomic::Ordering::Relaxed)
                            || seq_flag.load(std::sync::atomic::Ordering::SeqCst) != my_seq
                        {
                            break;
                        }
                        if let Some(txt) = query_mdns_services_stdout(&adb_path).await {
                            for (s_name, ip, port) in
                                crate::adb::wifi::parse_mdns_pairing_services(&txt)
                            {
                                if s_name.contains(&service) {
                                    fallback_found = Some((ip, port));
                                    break;
                                }
                            }
                        }
                        if fallback_found.is_some() {
                            break;
                        }
                    }
                    fallback_found
                };
                let _ = &mut found;

                if let Some((target_ip, target_port)) = found
                    && run_flag.load(std::sync::atomic::Ordering::Relaxed)
                    && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                {
                    let _ = proxy_task.send_event(UserEvent::QrPairingStatus("pairing".to_string()));
                    let pair_endpoint = format!("{}:{}", target_ip, target_port);
                    let is_paired = adb_task
                        .pair_wireless_device(&pair_endpoint, &pwd)
                        .await
                        .is_ok();

                    if is_paired
                        && run_flag.load(std::sync::atomic::Ordering::Relaxed)
                        && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                    {
                        let _ = proxy_task
                            .send_event(UserEvent::QrPairingStatus("connecting".to_string()));
                        let mut connect_port = 5555u16;
                        for _attempt in 0..4 {
                            tokio::time::sleep(Duration::from_millis(750)).await;
                            if !run_flag.load(std::sync::atomic::Ordering::Relaxed)
                                || seq_flag.load(std::sync::atomic::Ordering::SeqCst) != my_seq
                            {
                                return;
                            }
                            let mut found_port = false;
                            if let Some(m_txt) = query_mdns_services_stdout(&adb_path).await {
                                for line in m_txt.lines() {
                                    if line.contains("_adb-tls-connect") && line.contains(&target_ip)
                                    {
                                        for p in line.split_whitespace() {
                                            if let Some((ip, port_s)) = p.split_once(':')
                                                && ip == target_ip
                                                && let Ok(cp) = port_s.parse::<u16>()
                                            {
                                                connect_port = cp;
                                                found_port = true;
                                            }
                                        }
                                    }
                                }
                            }
                            if found_port {
                                break;
                            }
                        }

                        if !run_flag.load(std::sync::atomic::Ordering::Relaxed)
                            || seq_flag.load(std::sync::atomic::Ordering::SeqCst) != my_seq
                        {
                            return;
                        }
                        let endpoint = format!("{}:{}", target_ip, connect_port);
                        scrcpy_task.unhide_device(&endpoint);
                        match adb_task.connect_wifi_endpoint(&endpoint).await {
                            Ok(connected_ep) => {
                                super::finalize_wifi_connected(
                                    &adb_task,
                                    &scrcpy_task,
                                    &proxy_task,
                                    &serial_target,
                                    &connected_ep,
                                    None,
                                )
                                .await;
                                let _ = proxy_task
                                    .send_event(UserEvent::QrPairingStatus("success".to_string()));
                                tokio::time::sleep(Duration::from_millis(1000)).await;
                                let _ = proxy_task
                                    .send_event(UserEvent::Log("[WIFI_MODAL_CLOSE]".into()));
                                broadcast_devices_and_accounts(
                                    &adb_task,
                                    &scrcpy_task,
                                    &proxy_task,
                                    &paused_task,
                                    &connected_ep,
                                )
                                .await;
                            }
                            Err(e) => {
                                let _ = proxy_task.send_event(UserEvent::Log(format!(
                                    "[ERROR] Appairage QR réussi, mais connexion Wi-Fi à {} impossible : {}",
                                    endpoint, e
                                )));
                                let _ = proxy_task
                                    .send_event(UserEvent::QrPairingStatus("error".to_string()));
                            }
                        }
                    } else if run_flag.load(std::sync::atomic::Ordering::Relaxed)
                        && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                    {
                        let _ =
                            proxy_task.send_event(UserEvent::QrPairingStatus("error".to_string()));
                    }
                } else if run_flag.load(std::sync::atomic::Ordering::Relaxed)
                    && seq_flag.load(std::sync::atomic::Ordering::SeqCst) == my_seq
                {
                    run_flag.store(false, std::sync::atomic::Ordering::Relaxed);
                    let _ = proxy_task.send_event(UserEvent::Log(
                        "[WARN] Appairage QR expiré après 120 s sans appareil détecté.".into(),
                    ));
                    let _ =
                        proxy_task.send_event(UserEvent::QrPairingStatus("timeout".to_string()));
                }
            });
            true
        }
        "cancel_qr_pairing" => {
            ctx.qr_pairing_active
                .store(false, std::sync::atomic::Ordering::Relaxed);
            ctx.qr_pairing_seq
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            true
        }
        _ => false,
    }
}
