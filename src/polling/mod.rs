use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::event_loop::EventLoopProxy;

use dtsync::adb::{AdbClient, DeviceInfo, DeviceVitals};
use dtsync::ipc::{IpcContext, MultiDeviceItem, UsbDebugStatus, UserEvent};
use dtsync::window;

mod auto_connect;
mod recovery;

pub use auto_connect::spawn_update_checker;

use recovery::PollCaches;

pub(super) fn emit_usb_status_if_changed(
    proxy: &EventLoopProxy<UserEvent>,
    last_usb_status: &mut Option<UsbDebugStatus>,
    next_status: UsbDebugStatus,
) {
    if last_usb_status.as_ref() != Some(&next_status) {
        if let Ok(u_json) = serde_json::to_string(&next_status) {
            let _ = proxy.send_event(UserEvent::UsbDebugStatus(u_json));
        }
        *last_usb_status = Some(next_status);
    }
}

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

        let mut caches = PollCaches::default();
        let mut last_vitals_epoch: u64 = dtsync::adb::vitals::vitals_cache_epoch();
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
        let mut last_vitals: Option<DeviceVitals> = None;
        let mut last_multi_cmp: Vec<MultiDeviceItem> = Vec::new();
        let mut last_multi_empty_sent = false;
        let mut last_dev_info: Option<DeviceInfo> = None;
        let mut last_usb_status: Option<UsbDebugStatus> = None;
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
        let (track_tx, mut track_rx) = tokio::sync::mpsc::channel::<String>(16);
        let track_stop = Arc::new(AtomicBool::new(false));
        struct TrackStopGuard(Arc<AtomicBool>);
        impl Drop for TrackStopGuard {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let _track_stop_guard = TrackStopGuard(track_stop.clone());
        tokio::spawn(AdbClient::run_track_devices_l_reconnect_loop_addr(
            dtsync::adb::ADB_TCP_ADDR,
            track_tx,
            Some(usb_notify.clone()),
            track_stop,
        ));
        let mut pending_pushed_payload: Option<String> = None;

        loop {
            poll_tick = poll_tick.wrapping_add(1);
            let cur_epoch = accounts_cache_epoch.load(Ordering::Relaxed);
            if cur_epoch != last_seen_epoch {
                caches.accounts.clear();
                last_seen_epoch = cur_epoch;
            }

            if poll_tick % 5 == 1
                && let Ok(mouse) =
                    tokio::task::spawn_blocking(window::detect_connected_mouse).await
                && let Ok(m_json) = serde_json::to_string(&mouse)
                && m_json != last_mouse_json
            {
                last_mouse_json = m_json;
                let _ = proxy.send_event(UserEvent::MouseInfo(mouse));
            }

            let mut pushed_payload = pending_pushed_payload.take();
            while let Ok(frame) = track_rx.try_recv() {
                pushed_payload = Some(frame);
            }
            let (mut raw_devices, mut all_statuses) = if let Some(ref payload) = pushed_payload {
                AdbClient::parse_devices_and_statuses_text(payload)
            } else {
                adb.list_devices_and_statuses_tcp_or_fallback_async()
                    .await
                    .unwrap_or_default()
            };
            recovery::recover_usb_if_needed(
                &adb,
                &scrcpy,
                &proxy,
                poll_tick,
                &mut raw_devices,
                &mut all_statuses,
                &mut last_usb_hw_probe,
                &mut last_usb_server_recovery,
                &mut usb_missing_ticks,
            )
            .await;

            {
                let mut hidden = scrcpy.hidden_devices.lock().unwrap_or_else(|p| p.into_inner());
                hidden.retain(|h| raw_devices.iter().any(|d| d.serial == *h));
            }
            let has_any_adb_status = !all_statuses.is_empty();
            let paused_set = paused_devices.lock().unwrap_or_else(|p| p.into_inner()).clone();
            let devices: Vec<_> = raw_devices
                .into_iter()
                .filter(|d| !scrcpy.is_device_hidden(&d.serial))
                .collect();
            let mut connected_keys: HashSet<String> = HashSet::new();
            for d in &devices {
                connected_keys.insert(d.serial.clone());
                if let Some((ip, _)) = d.serial.split_once(':') {
                    connected_keys.insert(ip.to_string());
                }
            }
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

            if !devices.is_empty() {
                idle_state_sent = false;
                disconnect_debounce_count = 0;

                let unpaused_devices: Vec<_> = devices
                    .iter()
                    .filter(|d| !paused_set.contains(&d.serial))
                    .collect();

                for dev in &devices {
                    if paused_set.contains(&dev.serial) {
                        continue;
                    }
                    if !tracked_connected_serials.contains(&dev.serial) {
                        tracked_connected_serials.insert(dev.serial.clone());
                        let info = match caches.fresh_info(&dev.serial) {
                            Some(info) => info.clone(),
                            None => {
                                let info = adb.get_device_info(&dev.serial).await;
                                caches
                                    .dev_infos
                                    .insert(dev.serial.clone(), (Instant::now(), info.clone()));
                                info
                            }
                        };

                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] {} connecté : {} ({} - {})",
                            info.form_factor, info.model, info.android_version, info.connection_type
                        )));

                        let hw_id = if !info.hw_serial.is_empty() {
                            info.hw_serial.clone()
                        } else {
                            dev.serial.clone()
                        };
                        dtsync::adb::recovery::register_device_identity(&hw_id, &dev.serial);
                        recovery::spawn_device_recovery_replay(
                            adb.clone(),
                            scrcpy.clone(),
                            proxy.clone(),
                            dev.serial.clone(),
                            hw_id,
                        );
                    }
                }

                tracked_connected_serials.retain(|s| {
                    devices.iter().any(|d| d.serial == *s) && !paused_set.contains(s)
                });

                let live_usb_status =
                    recovery::build_live_usb_status(&devices, &unpaused_devices);
                emit_usb_status_if_changed(&proxy, &mut last_usb_status, live_usb_status);

                let active_fallback = unpaused_devices.first().copied();
                let mut current_serial = {
                    let mut s = active_serial.lock().unwrap_or_else(|p| p.into_inner());
                    if s.is_empty()
                        || paused_set.contains(s.as_str())
                        || !unpaused_devices.iter().any(|d| d.serial == *s)
                    {
                        *s = active_fallback.map(|d| d.serial.clone()).unwrap_or_default();
                    }
                    s.clone()
                };

                // Parallel Multi-Device Polling across connected devices while preserving device order.
                // Paused devices are skipped completely (zero ADB/dumpsys traffic); idle devices throttle
                // vitals to every ~10s and accounts to 60s so Android can sleep cleanly without battery drain.
                let custom_names = tokio::task::spawn_blocking(window::load_device_names)
                    .await
                    .unwrap_or_default();
                let cur_vitals_epoch = dtsync::adb::vitals::vitals_cache_epoch();
                if cur_vitals_epoch != last_vitals_epoch {
                    let dirty = dtsync::adb::vitals::drain_invalidated_vitals_serials();
                    if dirty.is_empty() {
                        caches.vitals.clear();
                    } else {
                        for ser in dirty {
                            caches.vitals.remove(&ser);
                        }
                    }
                    last_vitals_epoch = cur_vitals_epoch;
                }
                let mut join_set = tokio::task::JoinSet::new();
                for (idx, dev) in devices.iter().enumerate() {
                    let dev_clone = dev.clone();
                    let adb_c = adb.clone();
                    let cached_info = caches.fresh_info(&dev.serial).cloned();
                    if paused_set.contains(&dev.serial) {
                    let fallback_info = cached_info.unwrap_or_else(|| DeviceInfo {
                        model: if dev_clone.model.is_empty() { dev_clone.serial.clone() } else { dev_clone.model.clone() },
                        ..DeviceInfo::default()
                    });
                    let fallback_accs = caches.accounts.get(&dev.serial).map(|(_, a)| a.clone()).unwrap_or_default();
                    let fallback_vitals = caches.vitals.get(&dev.serial).map(|(_, v)| v.clone()).unwrap_or_else(DeviceVitals::disconnected);
                    join_set.spawn(async move {
                        (idx, dev_clone, fallback_info, fallback_accs, fallback_vitals, false, false)
                    });
                    continue;
                }
                let dev_has_active_session = scrcpy.has_any_active_instance_on_device(&dev.serial)
                    || scrcpy.is_device_mirror_active(&dev.serial);
                let accs_ttl = Duration::from_secs(if dev_has_active_session { 20 } else { 60 });
                let cached_accs = caches
                    .accounts
                    .get(&dev.serial)
                    .filter(|(ts, _)| ts.elapsed() < accs_ttl)
                    .map(|(_, a)| a.clone());
                let cached_vit = (!dev_has_active_session).then(|| {
                    caches
                        .vitals
                        .get(&dev.serial)
                        .filter(|(ts, _)| ts.elapsed() < Duration::from_secs(10))
                        .map(|(_, v)| v.clone())
                }).flatten();
                join_set.spawn(async move {
                    let was_accs_cached = cached_accs.is_some();
                    let was_vitals_cached = cached_vit.is_some();
                    let fallback_info_t = cached_info.clone().unwrap_or_else(|| DeviceInfo {
                        serial: dev_clone.serial.clone(),
                        model: if dev_clone.model.is_empty() {
                            dev_clone.serial.clone()
                        } else {
                            dev_clone.model.clone()
                        },
                        ..DeviceInfo::default()
                    });
                    let fallback_accs_t = cached_accs.clone().unwrap_or_default();
                    let fallback_vit_t = cached_vit
                        .clone()
                        .unwrap_or_else(DeviceVitals::disconnected);
                    let res = tokio::time::timeout(Duration::from_secs(12), async {
                        let info = match cached_info {
                            Some(i) => i,
                            None => adb_c.get_device_info(&dev_clone.serial).await,
                        };
                        let mfg_hint = if info.manufacturer.is_empty() {
                            "samsung"
                        } else {
                            &info.manufacturer
                        };
                        let (accounts, vitals) = tokio::join!(
                            async {
                                match cached_accs {
                                    Some(a) => a,
                                    None => {
                                        adb_c
                                            .detect_accounts_detailed(&dev_clone.serial, mfg_hint)
                                            .await
                                    }
                                }
                            },
                            async {
                                match cached_vit {
                                    Some(v) => v,
                                    None => adb_c.get_vitals(&dev_clone.serial).await,
                                }
                            },
                        );
                        (info, accounts, vitals, !was_accs_cached, !was_vitals_cached)
                    })
                    .await;
                    match res {
                        Ok((info, accounts, vitals, ra, rv)) => {
                            (idx, dev_clone, info, accounts, vitals, ra, rv)
                        }
                        Err(_) => (
                            idx,
                            dev_clone,
                            fallback_info_t,
                            fallback_accs_t,
                            fallback_vit_t,
                            false,
                            false,
                        ),
                    }
                });
                }

                let mut collected = Vec::with_capacity(devices.len());
                while let Some(res) = join_set.join_next().await {
                    if let Ok(row) = res {
                        collected.push(row);
                    }
                }
                collected.sort_by_key(|(idx, _, _, _, _, _, _)| *idx);

                let mut multi_device_items = Vec::new();
                let mut dedup = dtsync::adb::DeviceDeduplicator::default();
                let mut active_vitals: Option<DeviceVitals> = None;
                let mut accepted_vitals: HashMap<String, DeviceVitals> = HashMap::new();

                for (_idx, dev, info, accounts, vitals, refresh_accs_cache, refresh_vitals_cache) in collected {
                    if refresh_vitals_cache {
                        caches.vitals.insert(dev.serial.clone(), (Instant::now(), vitals.clone()));
                    }
                    caches.dev_infos.insert(dev.serial.clone(), (Instant::now(), info.clone()));
                    if !info.hw_serial.is_empty() {
                        connected_keys.insert(info.hw_serial.clone());
                    }
                    if !info.wifi_ip.is_empty() {
                        connected_keys.insert(info.wifi_ip.clone());
                    }
                    if refresh_accs_cache {
                        caches
                            .accounts
                            .insert(dev.serial.clone(), (tokio::time::Instant::now(), accounts.clone()));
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

                    if dev.serial == current_serial {
                        active_vitals = Some(vitals.clone());
                    }
                    accepted_vitals.insert(dev.serial.clone(), vitals.clone());

                    let fallback_model = if !dev.model.is_empty() { &dev.model } else { &info.model };
                    let custom_name = custom_names
                        .get(&dev.serial)
                        .cloned()
                        .unwrap_or_else(|| fallback_model.clone());

                    if !ip.is_empty() && dtsync::adb::wifi::is_valid_ipv4(&ip) {
                        let real_name = if !custom_name.is_empty() { &custom_name } else { fallback_model };
                        let model_tuple = (ip.clone(), real_name.clone(), fallback_model.clone());
                        if caches.synced_saved_models.get(&dev.serial) != Some(&model_tuple) {
                            caches.synced_saved_models.insert(dev.serial.clone(), model_tuple);
                            if dtsync::adb::wifi::update_existing_saved_device_model(
                                &ip,
                                real_name,
                                fallback_model,
                            ) && let Ok(s_json) =
                                serde_json::to_string(&dtsync::adb::wifi::load_saved_devices())
                            {
                                let _ = proxy.send_event(UserEvent::SavedDevicesList(s_json));
                            }
                        }
                    }

                    if !paused_set.contains(&dev.serial)
                        && let Some(temp) = vitals.temperature_c
                        && temp >= 41.5
                        && caches
                            .last_thermal_warn
                            .get(&dev.serial)
                            .is_none_or(|ts| ts.elapsed() >= Duration::from_secs(120))
                    {
                        caches.last_thermal_warn.insert(dev.serial.clone(), Instant::now());
                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[WARN] Température élevée sur {} ({:.1}°C) : activez le mode Éco / Confort Session ou éteignez la dalle.",
                            dev.serial, temp
                        )));
                    }

                    multi_device_items.push(MultiDeviceItem {
                        serial: dev.serial.clone(),
                        model: dev.model.clone(),
                        custom_name,
                        manufacturer: info.manufacturer,
                        form_factor: info.form_factor,
                        connection_type: info.connection_type,
                        is_connected: true,
                        is_mirror_active: scrcpy.is_device_mirror_active(&dev.serial),
                        is_paused: paused_set.contains(&dev.serial),
                        battery_percent: vitals.battery_percent,
                        temperature_c: vitals.temperature_c,
                        latency_ms: vitals.latency_ms,
                        accounts,
                    });
                }

                // Re-resolve active_serial after deduplication (e.g. dropped Wi-Fi serial when USB remains)
                if active_vitals.is_none()
                    && !unpaused_devices.is_empty()
                    && let Some(canon) = multi_device_items.iter().find(|m| !m.is_paused)
                {
                    current_serial = canon.serial.clone();
                    *active_serial.lock().unwrap_or_else(|p| p.into_inner()) = current_serial.clone();
                    active_vitals = accepted_vitals.get(&current_serial).cloned();
                }

                let dev_info = if current_serial.is_empty() {
                    DeviceInfo::default()
                } else {
                    caches.dev_infos.get(&current_serial).map(|(_, i)| i.clone()).unwrap_or_default()
                };
                if last_dev_info.as_ref() != Some(&dev_info) {
                    last_dev_info = Some(dev_info.clone());
                    let _ = proxy.send_event(UserEvent::DeviceInfo(dev_info));
                }

                caches.retain_connected(&devices);

                let mut vitals = active_vitals.unwrap_or_else(DeviceVitals::disconnected);
                let any_active_session_global =
                    scrcpy.has_any_active_instance() || scrcpy.is_mirror_active();
                if !current_serial.is_empty() {
                    vitals.live_bandwidth_mbps = Some(dtsync::ipc::format_live_bandwidth_label(
                        &scrcpy,
                        &current_serial,
                    ));
                    let screen_poll_due = if any_active_session_global {
                        poll_tick % 3 == 1
                    } else {
                        poll_tick % 15 == 1
                    };
                    if !scrcpy.is_device_mirror_active(&current_serial) && screen_poll_due {
                        let awake = adb.is_screen_awake(&current_serial).await;
                        scrcpy.sync_polled_adb_screen_state(&current_serial, awake);
                    }
                }
                let is_screen_off =
                    !current_serial.is_empty() && scrcpy.is_device_screen_off(&current_serial);
                if !current_serial.is_empty() && !scrcpy.is_device_mirror_active(&current_serial) {
                    *scrcpy.adb_screen_is_off.lock().unwrap_or_else(|p| p.into_inner()) = is_screen_off;
                }

                let mirror_now = scrcpy.is_mirror_active();
                if last_vitals.as_ref() != Some(&vitals) {
                    last_vitals = Some(vitals.clone());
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
                let mute_poll_due = last_mute_state.is_none()
                    || if any_active_session_global {
                        poll_tick % 3 == 1
                    } else {
                        poll_tick % 15 == 1
                    };
                if !current_serial.is_empty() && mute_poll_due {
                    let recent_manual_toggle = last_mute_toggle_at
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                    if !recent_manual_toggle
                        && let Some(real_muted) = adb.is_media_muted(&current_serial).await
                        && last_mute_state != Some(real_muted)
                    {
                        last_mute_state = Some(real_muted);
                        let _ = proxy.send_event(UserEvent::MuteState(real_muted));
                    }
                }

                let mut multi_cmp = multi_device_items.clone();
                for m in &mut multi_cmp {
                    m.latency_ms = m.latency_ms.map(|ms| if ms <= 15 { 10 } else { (ms / 10) * 10 });
                    m.temperature_c = m.temperature_c.map(|t| (t * 2.0).round() / 2.0);
                }
                if (multi_cmp != last_multi_cmp || last_multi_empty_sent)
                    && let Ok(json) = serde_json::to_string(&multi_device_items)
                {
                    last_multi_cmp = multi_cmp;
                    last_multi_empty_sent = false;
                    let _ = proxy.send_event(UserEvent::MultiDevicesList(json));
                }
            } else if recovery::handle_empty_devices_tick(
                &adb,
                &scrcpy,
                &proxy,
                &active_serial,
                &all_statuses,
                &usb_notify,
                &mut last_offline_reconnect,
                &mut disconnect_debounce_count,
                &mut idle_state_sent,
                &mut last_dev_info,
                &mut last_vitals,
                &mut last_usb_status,
                &mut last_mirror_state,
                &mut last_screen_state,
                &mut last_mute_state,
                &mut last_multi_cmp,
                &mut last_multi_empty_sent,
                &mut tracked_connected_serials,
                &mut caches,
            )
            .await
            {
                continue;
            }

            if !scrcpy.is_auto_connect_suppressed()
                && (poll_tick == 1
                    || last_auto_connect_attempt.is_none_or(|t| t.elapsed() >= Duration::from_secs(20)))
                && auto_connect_in_flight
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            {
                last_auto_connect_attempt = Some(Instant::now());
                auto_connect::spawn_auto_connect_pass(
                    auto_connect_in_flight.clone(),
                    paused_set.clone(),
                    connected_keys.clone(),
                    scrcpy.clone(),
                    adb.clone(),
                    proxy.clone(),
                    usb_notify.clone(),
                );
            }

            let wait_ms = if devices.is_empty() && !has_any_adb_status { 10_000 } else { 2_000 };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {},
                Some(frame) = track_rx.recv() => {
                    pending_pushed_payload = Some(frame);
                },
                _ = usb_notify.notified() => {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
            }
        }
    });
}
