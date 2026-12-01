use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::event_loop::EventLoopProxy;

use dtsync::adb::{AdbClient, DetectedAccountStatus, DeviceInfo, DeviceVitals};
use dtsync::ipc::{IpcContext, MultiDeviceItem, UsbDebugStatus, UserEvent};
use dtsync::scrcpy;
use dtsync::window;

pub fn spawn_background_poll_loop(ctx: IpcContext) {
    let rt_handle = ctx.rt_handle.clone();
    let adb = ctx.adb;
    let scrcpy = ctx.scrcpy;
    let proxy = ctx.proxy;
    let active_serial = ctx.active_serial;
    let paused_devices = ctx.paused_devices;
    let accounts_cache_epoch = ctx.accounts_cache_epoch;
    let last_mute_toggle_at = ctx.last_mute_toggle_at;

    rt_handle.spawn(async move {
        let mouse = window::detect_connected_mouse();
        let _ = proxy.send_event(UserEvent::MouseInfo(mouse));
        let _ = proxy.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));

        let mut cached_dev_infos: HashMap<String, DeviceInfo> = HashMap::new();
        let mut cached_accounts: HashMap<String, (tokio::time::Instant, Vec<DetectedAccountStatus>)> =
            HashMap::new();
        let mut cached_u0_packages: HashMap<String, (tokio::time::Instant, Vec<String>)> = HashMap::new();
        let mut synced_saved_models: HashMap<String, (String, String, String)> = HashMap::new();
        let mut last_thermal_warn: HashMap<String, Instant> = HashMap::new();
        let mut last_seen_epoch: u64 = 0;

        let startup_teams = dtsync::window::team::load_teams();
        if let Ok(json) = serde_json::to_string(&startup_teams) {
            let _ = proxy.send_event(UserEvent::TeamsList(json));
        }
        let startup_active_id = dtsync::window::team::get_active_team_id();
        let _ = proxy.send_event(UserEvent::ActiveTeamId(startup_active_id));

        let mut tracked_connected_serials: HashSet<String> = HashSet::new();
        let mut disconnect_debounce_count = 0u32;
        let mut poll_tick: u64 = 0;
        let mut last_mouse_json = String::new();
        let mut last_vitals_json = String::new();
        let mut last_multi_json = String::new();
        let mut last_dev_info_json = String::new();
        let mut last_usb_status_json = String::new();
        let mut last_mirror_state: Option<bool> = None;
        let mut last_screen_state: Option<bool> = None;
        let mut last_mute_state: Option<bool> = None;
        let mut idle_state_sent = false;
        let mut last_offline_reconnect: Option<Instant> = None;
        let mut last_auto_connect_attempt: Option<Instant> = None;
        let auto_connect_in_flight = Arc::new(AtomicBool::new(false));
        let mut last_usb_server_recovery: Option<Instant> = None;
        let mut last_usb_hw_probe: Option<Instant> = None;
        let mut usb_missing_ticks: u32 = 0;
        let usb_notify = window::tray::usb_change_notify();

        loop {
            poll_tick = poll_tick.wrapping_add(1);
            let cur_epoch = accounts_cache_epoch.load(Ordering::Relaxed);
            if cur_epoch != last_seen_epoch {
                cached_accounts.clear();
                cached_u0_packages.clear();
                last_seen_epoch = cur_epoch;
            }

            if poll_tick % 5 == 1 {
                let mouse = window::detect_connected_mouse();
                if let Ok(m_json) = serde_json::to_string(&mouse)
                    && m_json != last_mouse_json
                {
                    last_mouse_json = m_json;
                    let _ = proxy.send_event(UserEvent::MouseInfo(mouse));
                }
            }

            let (mut raw_devices, mut all_statuses) = adb.list_devices_and_statuses_async().await.unwrap_or_default();
            let has_usb_in_adb = all_statuses
                .iter()
                .any(|(s, _)| AdbClient::is_usb_serial(s));
            let should_probe_usb = if has_usb_in_adb {
                usb_missing_ticks = 0;
                false
            } else {
                window::tray::take_usb_hardware_changed()
                    || usb_missing_ticks > 0
                    || poll_tick == 1
                    || last_usb_hw_probe.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
            };
            let has_windows_usb = if should_probe_usb {
                last_usb_hw_probe = Some(Instant::now());
                tokio::task::spawn_blocking(AdbClient::has_present_windows_usb_adb_device)
                    .await
                    .unwrap_or(false)
            } else {
                false
            };
            if !has_usb_in_adb && has_windows_usb && !scrcpy.has_any_active_instance() && !scrcpy.is_mirror_active() {
                usb_missing_ticks = usb_missing_ticks.saturating_add(1);
                if usb_missing_ticks >= 2
                    && last_usb_server_recovery.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
                {
                    last_usb_server_recovery = Some(Instant::now());
                    usb_missing_ticks = 0;
                    let wifi_sers: Vec<String> = raw_devices
                        .iter()
                        .filter(|d| !AdbClient::is_usb_serial(&d.serial))
                        .map(|d| d.serial.clone())
                        .collect();
                    let _ = proxy.send_event(UserEvent::Log(
                        "[INFO] Interface USB ADB détectée sous Windows : relance automatique du serveur ADB...".into(),
                    ));
                    let _ = adb.recover_usb_and_preserve_wifi_async(&wifi_sers).await;
                    (raw_devices, all_statuses) = adb.list_devices_and_statuses_async().await.unwrap_or_default();
                }
            } else if should_probe_usb {
                usb_missing_ticks = 0;
            }
            {
                let mut hidden = scrcpy.hidden_devices.lock().unwrap_or_else(|p| p.into_inner());
                hidden.retain(|h| raw_devices.iter().any(|d| d.serial == *h));
            }
            let has_any_adb_status = !all_statuses.is_empty();
            let devices: Vec<_> = raw_devices
                .into_iter()
                .filter(|d| !scrcpy.is_device_hidden(&d.serial))
                .collect();
            if !devices.is_empty()
                && poll_tick.is_multiple_of(3)
                && let Some(off_ser) = AdbClient::find_offline_serial(&all_statuses)
                && last_offline_reconnect.is_none_or(|t| t.elapsed() >= Duration::from_secs(10))
            {
                last_offline_reconnect = Some(Instant::now());
                let _ = adb.reconnect_offline_async().await;
                let _ = proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Appareil {} en état 'offline' : reconnexion ADB automatique...",
                    off_ser
                )));
            }

            if let Some(first) = devices.first() {
                idle_state_sent = false;
                disconnect_debounce_count = 0;

                for dev in &devices {
                    if !tracked_connected_serials.contains(&dev.serial) {
                        tracked_connected_serials.insert(dev.serial.clone());
                        let info = match cached_dev_infos.get(&dev.serial) {
                            Some(info) => info.clone(),
                            None => {
                                let info = adb.get_device_info(&dev.serial).await;
                                cached_dev_infos.insert(dev.serial.clone(), info.clone());
                                info
                            }
                        };

                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] {} connecté : {} ({} - {})",
                            info.form_factor, info.model, info.android_version, info.connection_type
                        )));

                        let heal_adb = adb.clone();
                        let heal_proxy = proxy.clone();
                        let heal_serial = dev.serial.clone();
                        tokio::spawn(async move {
                            let crash_oauth = heal_adb.recover_pending_oauth(&heal_serial).await;
                            let mut restored = heal_adb.ensure_all_dofus_packages_enabled(&heal_serial).await;
                            for p in crash_oauth {
                                if !restored.contains(&p) {
                                    restored.push(p);
                                }
                            }
                            if !restored.is_empty() {
                                let _ = heal_proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] Réactivation automatique au branchement : {}",
                                    restored.join(", ")
                                )));
                            }
                            heal_adb.clear_dofus_preferred_activities(&heal_serial).await;
                            if heal_adb.recover_pending_play_protect(&heal_serial).await {
                                let _ = heal_proxy.send_event(UserEvent::Log(format!(
                                    "[INFO] Vérification Play Protect restaurée sur {} après interruption.",
                                    heal_serial
                                )));
                            }
                        });
                    }
                }

                tracked_connected_serials.retain(|s| devices.iter().any(|d| d.serial == *s));

                let usb_dev = devices
                    .iter()
                    .find(|d| !d.serial.contains(':') && !d.serial.contains("_adb-tls-connect"));
                let wifi_dev = devices
                    .iter()
                    .find(|d| d.serial.contains(':') || d.serial.contains("_adb-tls-connect"));
                let live_usb_status = if let Some(u) = usb_dev {
                    let model = if u.model.is_empty() { u.serial.clone() } else { u.model.clone() };
                    UsbDebugStatus {
                        state: "usb_ready".to_string(),
                        model: model.clone(),
                        usb_serial: u.serial.clone(),
                        wifi_serial: wifi_dev.map(|w| w.serial.clone()).unwrap_or_default(),
                        detail: format!("Débogage USB activé et prêt sur {}.", model),
                    }
                } else {
                    let w = wifi_dev.unwrap_or(first);
                    let model = if w.model.is_empty() { w.serial.clone() } else { w.model.clone() };
                    UsbDebugStatus {
                        state: "wifi_only".to_string(),
                        model: model.clone(),
                        usb_serial: String::new(),
                        wifi_serial: w.serial.clone(),
                        detail: format!("Connecté en Wi-Fi ({}) sans câble USB branché.", model),
                    }
                };
                if let Ok(u_json) = serde_json::to_string(&live_usb_status)
                    && u_json != last_usb_status_json
                {
                    last_usb_status_json = u_json;
                    let _ = proxy.send_event(UserEvent::UsbDebugStatus(last_usb_status_json.clone()));
                }

                {
                    let mut s = active_serial.lock().unwrap_or_else(|p| p.into_inner());
                    if s.is_empty() || !devices.iter().any(|d| d.serial == *s) {
                        *s = first.serial.clone();
                    }
                }

                let dev_info = match cached_dev_infos.get(&first.serial) {
                    Some(info) => info.clone(),
                    None => {
                        let info = adb.get_device_info(&first.serial).await;
                        cached_dev_infos.insert(first.serial.clone(), info.clone());
                        info
                    }
                };

                if let Ok(d_json) = serde_json::to_string(&dev_info)
                    && d_json != last_dev_info_json
                {
                    last_dev_info_json = d_json;
                    let _ = proxy.send_event(UserEvent::DeviceInfo(dev_info.clone()));
                }

                // Parallel Multi-Device Polling across connected devices while preserving device order
                let custom_names = window::load_device_names();
                let mut join_set = tokio::task::JoinSet::new();
                for (idx, dev) in devices.iter().enumerate() {
                    let dev_clone = dev.clone();
                    let adb_c = adb.clone();
                    let cached_info = cached_dev_infos.get(&dev.serial).cloned();
                    let cached_accs = match cached_accounts.get(&dev.serial) {
                        Some((ts, accs)) if ts.elapsed() < Duration::from_secs(20) => Some(accs.clone()),
                        _ => None,
                    };
                    join_set.spawn(async move {
                        let was_accs_cached = cached_accs.is_some();
                        let info = match cached_info {
                            Some(i) => i,
                            None => adb_c.get_device_info(&dev_clone.serial).await,
                        };
                        let mfg_hint = if info.manufacturer.is_empty() {
                            "samsung".to_string()
                        } else {
                            info.manufacturer.clone()
                        };
                        let (accounts, vitals) = tokio::join!(
                            async {
                                match cached_accs {
                                    Some(a) => a,
                                    None => adb_c.detect_accounts_detailed(&dev_clone.serial, &mfg_hint).await,
                                }
                            },
                            adb_c.get_vitals(&dev_clone.serial)
                        );
                        (idx, dev_clone, info, accounts, vitals, !was_accs_cached)
                    });
                }

                let mut collected = Vec::with_capacity(devices.len());
                while let Some(res) = join_set.join_next().await {
                    if let Ok(row) = res {
                        collected.push(row);
                    }
                }
                collected.sort_by_key(|(idx, _, _, _, _, _)| *idx);

                let mut multi_device_items = Vec::new();
                let mut dedup = dtsync::adb::DeviceDeduplicator::default();
                let mut first_vitals: Option<DeviceVitals> = None;

                for (_idx, dev, info, accounts, vitals, refresh_accs_cache) in collected {
                    cached_dev_infos.insert(dev.serial.clone(), info.clone());
                    if refresh_accs_cache {
                        cached_accounts.insert(dev.serial.clone(), (tokio::time::Instant::now(), accounts.clone()));
                    }

                    if !dedup.accept(&dev.serial, &info.hw_serial, &info.wifi_ip) {
                        continue;
                    }
                    let ip = if !info.wifi_ip.is_empty() {
                        info.wifi_ip.clone()
                    } else if dev.serial.contains(':') {
                        dev.serial.split(':').next().unwrap_or_default().to_string()
                    } else {
                        String::new()
                    };

                    if dev.serial == first.serial {
                        first_vitals = Some(vitals.clone());
                    }

                    let custom_name = custom_names.get(&dev.serial).cloned().unwrap_or_else(|| {
                        if !dev.model.is_empty() { dev.model.clone() } else { info.model.clone() }
                    });

                    if !ip.is_empty() && dtsync::adb::wifi::is_valid_ipv4(&ip) {
                        let real_name = if !custom_name.is_empty() {
                            custom_name.clone()
                        } else if !dev.model.is_empty() {
                            dev.model.clone()
                        } else {
                            info.model.clone()
                        };
                        let real_model = if !dev.model.is_empty() { dev.model.clone() } else { info.model.clone() };
                        let model_tuple = (ip.clone(), real_name.clone(), real_model.clone());
                        if synced_saved_models.get(&dev.serial) != Some(&model_tuple) {
                            synced_saved_models.insert(dev.serial.clone(), model_tuple);
                            if dtsync::adb::wifi::update_existing_saved_device_model(&ip, &real_name, &real_model)
                                && let Ok(s_json) = serde_json::to_string(&dtsync::adb::wifi::load_saved_devices())
                            {
                                let _ = proxy.send_event(UserEvent::SavedDevicesList(s_json));
                            }
                        }
                    }

                    if let Some(temp) = vitals.temperature_c
                        && temp >= 41.5
                        && last_thermal_warn
                            .get(&dev.serial)
                            .is_none_or(|ts| ts.elapsed() >= Duration::from_secs(120))
                    {
                        last_thermal_warn.insert(dev.serial.clone(), Instant::now());
                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[WARN] Température élevée sur {} ({:.1}°C) : activez le mode Éco / Confort Session ou éteignez la dalle.",
                            dev.serial, temp
                        )));
                    }

                    let is_paused = paused_devices.lock().unwrap_or_else(|p| p.into_inner()).contains(&dev.serial);
                    multi_device_items.push(MultiDeviceItem {
                        serial: dev.serial.clone(),
                        model: dev.model.clone(),
                        custom_name,
                        manufacturer: info.manufacturer,
                        form_factor: info.form_factor,
                        connection_type: info.connection_type,
                        is_connected: true,
                        is_mirror_active: scrcpy.is_device_mirror_active(&dev.serial),
                        is_paused,
                        battery_percent: vitals.battery_percent,
                        temperature_c: vitals.temperature_c,
                        latency_ms: vitals.latency_ms,
                        oauth_active: scrcpy.is_auto_oauth_routing_enabled(),
                        accounts,
                    });
                }

                cached_dev_infos.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                cached_accounts.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                cached_u0_packages.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                synced_saved_models.retain(|k, _| devices.iter().any(|d| d.serial == *k));
                last_thermal_warn.retain(|k, _| devices.iter().any(|d| d.serial == *k));

                let mut vitals = first_vitals.unwrap_or_else(DeviceVitals::disconnected);
                let bw = scrcpy.get_live_bandwidth_mbps();
                let active_codec = scrcpy.get_video_codec();
                let codec_label = match active_codec.as_str() {
                    "h265" => "H.265",
                    "av1" => "AV1",
                    _ => "H.264",
                };
                let target_mbps = scrcpy::builder::bitrate_mbps_for(
                    *scrcpy.preset.lock().unwrap_or_else(|p| p.into_inner()),
                    *scrcpy.display_preset.lock().unwrap_or_else(|p| p.into_inner()),
                );
                let conn_tag = if first.serial.contains('.') || first.serial.contains(':') {
                    "Wi-Fi"
                } else {
                    "USB"
                };
                let is_streaming = scrcpy.has_any_active_instance() || scrcpy.is_mirror_active();
                if bw > 0.05 {
                    vitals.live_bandwidth_mbps = Some(format!("{:.1} Mbps ({} · {})", bw, conn_tag, codec_label));
                } else if is_streaming {
                    vitals.live_bandwidth_mbps = Some(format!("{}.0 Mbps ({} · {})", target_mbps, conn_tag, codec_label));
                } else {
                    vitals.live_bandwidth_mbps = Some(format!("Prêt ({} · {})", conn_tag, codec_label));
                }
                let is_screen_off = if scrcpy.is_device_mirror_active(&first.serial) {
                    scrcpy.is_device_screen_off(&first.serial)
                } else if poll_tick % 3 == 1 {
                    scrcpy.is_device_screen_off(&first.serial) || !adb.is_screen_awake(&first.serial).await
                } else {
                    scrcpy.is_device_screen_off(&first.serial)
                };
                if !scrcpy.is_device_mirror_active(&first.serial) {
                    *scrcpy.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = is_screen_off;
                }

                let auto_oauth = *scrcpy.auto_oauth_routing.lock().unwrap_or_else(|p| p.into_inner());
                for dev_item in &multi_device_items {
                    if dev_item.is_paused {
                        continue;
                    }
                    let ser = &dev_item.serial;
                    let active_pkgs_for_dev = scrcpy.get_active_packages_for_device(ser);
                    let has_active_clone = active_pkgs_for_dev
                        .iter()
                        .any(|p| dtsync::adb::oauth::is_dofus_clone_package(p));
                    let has_isolated_session = scrcpy
                        .oauth_registry
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .get(ser)
                        .is_some_and(|st| st.isolated.is_some());

                    if ((auto_oauth && has_active_clone) || has_isolated_session)
                        && (has_isolated_session || poll_tick.is_multiple_of(2))
                    {
                        let resumed = adb.get_resumed_entries(ser).await;
                        let mut installed_u0 = match cached_u0_packages.get(ser) {
                            Some((ts, pkgs)) if ts.elapsed() < Duration::from_secs(30) => pkgs.clone(),
                            _ => {
                                let pkgs = adb.get_installed_dtsync_packages(ser).await;
                                cached_u0_packages.insert(ser.clone(), (tokio::time::Instant::now(), pkgs.clone()));
                                pkgs
                            }
                        };
                        if !installed_u0.iter().any(|p| p == "com.ankama.dofustouch") {
                            installed_u0.push("com.ankama.dofustouch".to_string());
                        }
                        let action = {
                            let mut reg = scrcpy.oauth_registry.lock().unwrap_or_else(|p| p.into_inner());
                            let state = reg.entry(ser.clone()).or_default();
                            state.step(
                                &resumed,
                                &installed_u0,
                                &active_pkgs_for_dev,
                                auto_oauth,
                                Instant::now(),
                            )
                        };
                        match action {
                            dtsync::adb::oauth::OAuthAction::IsolateClone { clone_pkg, pause_packages } => {
                                dtsync::adb::oauth::record_pending_oauth_restore(ser, &pause_packages);
                                for p in &pause_packages {
                                    let _ = adb.set_package_enabled_user0(ser, p, false).await;
                                }
                                let _ = proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] Routage automatique activé sur {} vers {} (pause temporaire de {})",
                                    ser,
                                    clone_pkg,
                                    pause_packages.join(", ")
                                )));
                            }
                            dtsync::adb::oauth::OAuthAction::RestoreAll { clone_pkg: _, packages, reason } => {
                                for p in &packages {
                                    let _ = adb.set_package_enabled_user0(ser, p, true).await;
                                }
                                dtsync::adb::oauth::clear_pending_oauth_restore(ser);
                                let _ = proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] Packages DOFUS restaurés sur {} après connexion ({})",
                                    ser, reason
                                )));
                            }
                            dtsync::adb::oauth::OAuthAction::BlockedByRunningMain { clone_pkg } => {
                                let _ = proxy.send_event(UserEvent::Log(format!(
                                    "[OAUTH] {} : un autre compte DOFUS est déjà ouvert, sélectionnez votre icône puis « Une seule fois ».",
                                    clone_pkg
                                )));
                            }
                            dtsync::adb::oauth::OAuthAction::None => {}
                        }
                    }
                }

                let mirror_now = scrcpy.is_mirror_active();
                if let Ok(v_json) = serde_json::to_string(&vitals)
                    && v_json != last_vitals_json
                {
                    last_vitals_json = v_json;
                    let _ = proxy.send_event(UserEvent::Vitals(vitals));
                }
                if last_mirror_state != Some(mirror_now) {
                    last_mirror_state = Some(mirror_now);
                    let _ = proxy.send_event(UserEvent::MirrorState(mirror_now));
                }
                if last_screen_state != Some(is_screen_off) {
                    last_screen_state = Some(is_screen_off);
                    let _ = proxy.send_event(UserEvent::TabletScreenState(is_screen_off));
                }
                if last_mute_state.is_none() || poll_tick % 3 == 1 {
                    let recent_manual_toggle = last_mute_toggle_at
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                    if !recent_manual_toggle
                        && let Some(real_muted) = adb.is_media_muted(&first.serial).await
                        && last_mute_state != Some(real_muted)
                    {
                        last_mute_state = Some(real_muted);
                        let _ = proxy.send_event(UserEvent::MuteState(real_muted));
                    }
                }

                let mut multi_cmp = multi_device_items.clone();
                for m in &mut multi_cmp {
                    m.latency_ms = m.latency_ms.map(|ms| if ms <= 15 { 10 } else { (ms / 10) * 10 });
                }
                if let Ok(cmp_json) = serde_json::to_string(&multi_cmp)
                    && cmp_json != last_multi_json
                    && let Ok(json) = serde_json::to_string(&multi_device_items)
                {
                    last_multi_json = cmp_json;
                    let _ = proxy.send_event(UserEvent::MultiDevicesList(json));
                }
            } else {
                if last_multi_json != "[]" {
                    last_multi_json = "[]".to_string();
                    idle_state_sent = false;
                    let _ = proxy.send_event(UserEvent::MultiDevicesList("[]".to_string()));
                }
                let maybe_statuses = all_statuses;
                if let Some(off_serial) = AdbClient::find_offline_serial(&maybe_statuses) {
                    if last_offline_reconnect.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
                        last_offline_reconnect = Some(Instant::now());
                        let _ = adb.reconnect_offline_async().await;
                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[INFO] Appareil {} détecté hors ligne (offline) : tentative de reconnexion ADB...",
                            off_serial
                        )));
                    }
                    let off_usb = UsbDebugStatus {
                        state: "offline".to_string(),
                        model: String::new(),
                        usb_serial: if !off_serial.contains(':') { off_serial.clone() } else { String::new() },
                        wifi_serial: if off_serial.contains(':') { off_serial.clone() } else { String::new() },
                        detail: "Appareil détecté en état offline : déverrouillez l'écran, reconnexion ADB en cours...".to_string(),
                    };
                    if let Ok(u_json) = serde_json::to_string(&off_usb)
                        && u_json != last_usb_status_json
                    {
                        last_usb_status_json = u_json;
                        let _ = proxy.send_event(UserEvent::UsbDebugStatus(last_usb_status_json.clone()));
                    }
                    tokio::time::sleep(Duration::from_millis(1200)).await;
                    continue;
                }
                if let Some((unauth_serial, status)) = maybe_statuses.first()
                    && status == "unauthorized"
                {
                    let dev_info = DeviceInfo {
                        is_connected: false,
                        serial: unauth_serial.clone(),
                        model: "Non Autorisé (Déverrouiller l'écran)".to_string(),
                        manufacturer: String::new(),
                        form_factor: String::new(),
                        connection_type: "USB (Autorisation requise)".to_string(),
                        android_version: String::new(),
                        resolution_summary: String::new(),
                        is_tablet: false,
                        hw_serial: unauth_serial.clone(),
                        wifi_ip: String::new(),
                    };
                    disconnect_debounce_count = 0;
                    if let Ok(d_json) = serde_json::to_string(&dev_info)
                        && d_json != last_dev_info_json
                    {
                        last_dev_info_json = d_json;
                        let _ = proxy.send_event(UserEvent::DeviceInfo(dev_info));
                    }
                    let unauth_usb = UsbDebugStatus {
                        state: "unauthorized".to_string(),
                        model: String::new(),
                        usb_serial: unauth_serial.clone(),
                        wifi_serial: String::new(),
                        detail: "Câble USB détecté : déverrouillez l'écran de votre appareil et acceptez « Toujours autoriser depuis cet ordinateur ».".to_string(),
                    };
                    if let Ok(u_json) = serde_json::to_string(&unauth_usb)
                        && u_json != last_usb_status_json
                    {
                        last_usb_status_json = u_json;
                        let _ = proxy.send_event(UserEvent::UsbDebugStatus(last_usb_status_json.clone()));
                    }
                    let _ = proxy.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(2000)) => {},
                        _ = usb_notify.notified() => {
                            tokio::time::sleep(Duration::from_millis(120)).await;
                        }
                    }
                    continue;
                }
                last_dev_info_json.clear();

                disconnect_debounce_count += 1;
                if disconnect_debounce_count < 2 {
                    let sleep_ms = if tracked_connected_serials.is_empty() { 120 } else { 2000 };
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(sleep_ms)) => {},
                        _ = usb_notify.notified() => {
                            tokio::time::sleep(Duration::from_millis(120)).await;
                        }
                    }
                    continue;
                }

                let was_connected = {
                    let mut s = active_serial.lock().unwrap_or_else(|p| p.into_inner());
                    if !s.is_empty() {
                        *s = String::new();
                        true
                    } else {
                        false
                    }
                };
                if was_connected {
                    cached_dev_infos.clear();
                    cached_accounts.clear();
                    cached_u0_packages.clear();
                    synced_saved_models.clear();
                    last_thermal_warn.clear();
                    last_vitals_json.clear();
                    last_mute_state = None;
                    let _ = proxy.send_event(UserEvent::Log(
                        "[WARN] Appareil déconnecté. En attente de reconnexion USB / Wi-Fi...".into(),
                    ));
                }

                if !scrcpy.is_auto_connect_suppressed()
                    && (poll_tick == 1
                        || last_auto_connect_attempt.is_none_or(|t| t.elapsed() >= Duration::from_secs(20)))
                    && auto_connect_in_flight
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    last_auto_connect_attempt = Some(Instant::now());
                    let ac_flag = auto_connect_in_flight.clone();
                    let ac_paused = paused_devices.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    let ac_scrcpy = scrcpy.clone();
                    let ac_adb = adb.clone();
                    let ac_proxy = proxy.clone();
                    let ac_notify = usb_notify.clone();
                    tokio::spawn(async move {
                        struct ResetFlag(Arc<AtomicBool>);
                        impl Drop for ResetFlag {
                            fn drop(&mut self) {
                                self.0.store(false, Ordering::Release);
                            }
                        }
                        let _reset = ResetFlag(ac_flag);
                        let saved_auto = dtsync::adb::wifi::load_saved_devices();
                        for dev in saved_auto {
                            if !dev.auto_connect || !dtsync::adb::wifi::is_valid_ipv4(&dev.ip) {
                                continue;
                            }
                            let ep = if dev.port != 0 {
                                format!("{}:{}", dev.ip, dev.port)
                            } else {
                                format!("{}:5555", dev.ip)
                            };
                            if ac_scrcpy.is_device_hidden(&ep)
                                || ac_scrcpy.is_device_hidden(&dev.ip)
                                || ac_paused.contains(&ep)
                                || ac_paused.contains(&dev.id)
                                || ac_paused.contains(&dev.ip)
                            {
                                continue;
                            }
                            if let Ok(connected_ep) = ac_adb.connect_wifi_endpoint(&ep).await {
                                if connected_ep != ep {
                                    let (new_ip, new_port) = match connected_ep.split_once(':') {
                                        Some((ip_s, p_s)) => (ip_s.to_string(), p_s.parse::<u16>().unwrap_or(5555)),
                                        None => (dev.ip.clone(), 5555),
                                    };
                                    let mut updated = dev.clone();
                                    updated.id = connected_ep.clone();
                                    updated.ip = new_ip;
                                    updated.port = new_port;
                                    updated.last_seen = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.as_secs())
                                        .unwrap_or(dev.last_seen);
                                    dtsync::adb::wifi::save_or_update_device(updated);
                                    if let Ok(s_json) = serde_json::to_string(&dtsync::adb::wifi::load_saved_devices()) {
                                        let _ = ac_proxy.send_event(UserEvent::SavedDevicesList(s_json));
                                    }
                                }
                                let _ = ac_proxy.send_event(UserEvent::Log(format!(
                                    "[SUCCESS] Reconnexion Wi-Fi automatique : {}",
                                    connected_ep
                                )));
                                ac_notify.notify_one();
                            }
                        }
                    });
                }

                if !idle_state_sent {
                    idle_state_sent = true;
                    last_dev_info_json.clear();
                    last_vitals_json.clear();
                    let _ = proxy.send_event(UserEvent::AccountsDetected(vec![]));
                    let _ = proxy.send_event(UserEvent::DeviceInfo(DeviceInfo::default()));
                    let _ = proxy.send_event(UserEvent::Vitals(DeviceVitals::disconnected()));
                }
                let no_usb = UsbDebugStatus {
                    state: "not_detected".to_string(),
                    model: String::new(),
                    usb_serial: String::new(),
                    wifi_serial: String::new(),
                    detail: "Débogage USB non activé ou aucun câble data détecté.".to_string(),
                };
                if let Ok(u_json) = serde_json::to_string(&no_usb)
                    && u_json != last_usb_status_json
                {
                    last_usb_status_json = u_json;
                    let _ = proxy.send_event(UserEvent::UsbDebugStatus(last_usb_status_json.clone()));
                }
                let mirror_now = scrcpy.is_mirror_active();
                if last_mirror_state != Some(mirror_now) {
                    last_mirror_state = Some(mirror_now);
                    let _ = proxy.send_event(UserEvent::MirrorState(mirror_now));
                }
                let screen_now = {
                    let cur_ser = active_serial.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    if cur_ser.is_empty() {
                        false
                    } else {
                        scrcpy.is_device_screen_off(&cur_ser)
                    }
                };
                if last_screen_state != Some(screen_now) {
                    last_screen_state = Some(screen_now);
                    let _ = proxy.send_event(UserEvent::TabletScreenState(screen_now));
                }
            }

            let wait_ms = if devices.is_empty() && !has_any_adb_status {
                10_000
            } else {
                2_000
            };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {},
                _ = usb_notify.notified() => {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
            }
        }
    });
}

pub fn spawn_update_checker(rt_handle: &tokio::runtime::Handle, proxy: EventLoopProxy<UserEvent>) {
    rt_handle.spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut cmd = tokio::process::Command::new(dtsync::storage::resolve_system32_curl());
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        cmd.stdin(std::process::Stdio::null());
        cmd.kill_on_drop(true);
        cmd.args([
            "-fsSL",
            "--max-time",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: DTSync",
            "https://api.github.com/repos/JstAstranga/DTsync/releases/latest",
        ]);
        if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(6), cmd.output()).await
            && out.status.success()
        {
            let body = String::from_utf8_lossy(&out.stdout);
            if let Some(update_json) =
                dtsync::ipc::workspace::parse_newer_github_release(&body, env!("CARGO_PKG_VERSION"))
            {
                let _ = proxy.send_event(UserEvent::UpdateAvailable(update_json));
            }
        }
    });
}
