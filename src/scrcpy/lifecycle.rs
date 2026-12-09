use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

use super::{builder, lock_unpoison, process, ScrcpyManager};

pub struct BatchLaunchGuard {
    set: Arc<Mutex<HashSet<String>>>,
    serial: String,
}

impl Drop for BatchLaunchGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.set.lock() {
            guard.remove(&self.serial);
        }
    }
}

impl ScrcpyManager {
    fn notify_ui_session_state(&self, active: bool) {
        crate::window::hooks::update_mouse_hook_demand(active);
        crate::window::preview_dock::notify_preview_dock();
    }

    pub fn acquire_batch_launch_guard(&self, serial: &str) -> BatchLaunchGuard {
        let key = serial.trim().to_string();
        if !key.is_empty() {
            lock_unpoison(&self.batch_launching_serials).insert(key.clone());
        }
        BatchLaunchGuard {
            set: self.batch_launching_serials.clone(),
            serial: key,
        }
    }

    pub fn is_batch_launching(&self, serial: &str) -> bool {
        let key = serial.trim();
        !key.is_empty() && lock_unpoison(&self.batch_launching_serials).contains(key)
    }

    pub fn record_session_target(&self, serial: &str, uid: u32, pkg: &str) {
        let ser = serial.trim();
        let p = pkg.trim();
        if ser.is_empty() || p.is_empty() {
            return;
        }
        lock_unpoison(&self.session_seen_targets)
            .entry(ser.to_string())
            .or_default()
            .insert((uid, p.to_string()));
    }

    pub async fn rearm_screen_off_if_needed(
        &self,
        serial: &str,
        log_tx: Option<mpsc::Sender<String>>,
    ) {
        let ser = serial.trim().to_string();
        if ser.is_empty() || self.is_device_mirror_active(&ser) || self.is_batch_launching(&ser) {
            return;
        }
        let has_in_flight = lock_unpoison(&self.in_flight_launches)
            .iter()
            .any(|(s, _)| s == &ser);
        if has_in_flight {
            return;
        }
        let should_rearm = lock_unpoison(&self.rearm_screen_off_serials).remove(&ser);
        if should_rearm && !self.adb.is_device_locked(&ser).await {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            if self.turn_tablet_screen_off(&ser).await.is_ok()
                && let Some(ref t) = log_tx
            {
                let _ = t.send("[SCREEN_STATE] true".to_string()).await;
            }
        }
    }

    pub async fn sync_clone_package_for_slot(&self, serial: &str, user_id: u32) {
        if serial.is_empty() || !(2..=4).contains(&user_id) {
            return;
        }
        if lock_unpoison(&self.account_packages).contains_key(&(serial.to_string(), user_id)) {
            return;
        }
        let clone_idx = user_id - 1;
        let primary_pkg = format!("com.ankama.dofustouc{}", clone_idx);
        let legacy_pkg = format!("com.ankama.dofustouch.dtsync{}", clone_idx);
        let pkgs = self.adb.get_installed_dtsync_packages(serial).await;
        if !pkgs.iter().any(|p| p == &primary_pkg) && pkgs.iter().any(|p| p == &legacy_pkg) {
            self.set_account_package(serial, user_id, &legacy_pkg);
        }
    }

    pub async fn restart_game(&self, serial: &str, user_id: u32) -> Result<bool> {
        self.sync_clone_package_for_slot(serial, user_id).await;
        let key = (serial.to_string(), user_id);
        let disp_opt = lock_unpoison(&self.active_device_displays)
            .get(&key)
            .copied()
            .or_else(|| {
                if !serial.is_empty() {
                    return None;
                }
                lock_unpoison(&self.active_device_displays)
                    .iter()
                    .find(|((_, uid), _)| *uid == user_id)
                    .map(|(_, &d)| d)
            });
        if let Some(disp_id) = disp_opt {
            let (target_uid, pkg) = self.resolve_account_target(serial, user_id);
            self.adb
                .launch_package(serial, target_uid, Some(disp_id), &pkg)
                .await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn stop_device_instance_inner(
        &self,
        serial: &str,
        user_id: u32,
        record_placements: bool,
        spawn_stop_package: bool,
    ) -> Option<u32> {
        if record_placements {
            crate::window::placement::record_all_open_game_windows();
        }
        let key = (serial.to_string(), user_id);
        lock_unpoison(&self.user_stopped_instances).insert(key.clone());
        lock_unpoison(&self.active_device_displays).remove(&key);
        // Explicit user Stop always force-stops the game on Android so no ghost process
        // lingers in tablet RAM (`keep_game_on_close` only protects unexpected/crash closes).
        if spawn_stop_package && !serial.is_empty() {
            let adb = self.adb.clone();
            let ser = serial.to_string();
            let (target_uid, pkg) = self.resolve_account_target(&ser, user_id);
            if let Some(handle) = self.resolve_runtime_handle() {
                handle.spawn(async move {
                    let _ = adb.stop_package(&ser, target_uid, &pkg).await;
                });
            } else {
                std::thread::spawn(move || {
                    let _ = adb.stop_package_sync(&ser, target_uid, &pkg);
                });
            }
        }
        if let Some(pid) = lock_unpoison(&self.active_device_processes).remove(&key) {
            lock_unpoison(&self.allocated_device_ports).remove(&key);
            crate::window::placement::unregister_pid_user(pid);
            Some(pid)
        } else {
            None
        }
    }

    pub fn stop_device_instance(&self, serial: &str, user_id: u32) {
        if let Some(pid) = self.stop_device_instance_inner(serial, user_id, true, true) {
            let tracked = self.take_process_handles_for_pids(&[pid]);
            process::spawn_terminate_tracked_pids_gracefully(tracked, 220);
        }
        self.notify_ui_session_state(self.has_any_active_instance() || self.is_mirror_active());
    }

    fn collect_stop_targets_for_serial(
        &self,
        serial: &str,
        extra_uids: &[u32],
    ) -> Vec<(u32, String)> {
        let mut targets = Vec::new();
        let mut seen = HashSet::new();
        let mut push_target = |uid: u32, pkg: String| {
            if seen.insert((uid, pkg.clone())) {
                targets.push((uid, pkg));
            }
        };
        for &uid in extra_uids {
            let (target_uid, pkg) = self.resolve_account_target(serial, uid);
            push_target(target_uid, pkg);
        }
        if let Some(recorded) = lock_unpoison(&self.session_seen_targets).remove(serial) {
            for (uid, pkg) in recorded {
                push_target(uid, pkg);
            }
        }
        // Always sweep standard Android profiles + Samsung Secure Folder (150) + Xiaomi Dual App (999)
        for uid in [0u32, 2, 3, 4, 10, 13, 150, 999] {
            let (target_uid, pkg) = self.resolve_account_target(serial, uid);
            push_target(target_uid, pkg);
        }
        targets
    }

    fn collect_device_stop_pids(&self, serial: &str) -> (Vec<u32>, Vec<u32>) {
        crate::window::placement::record_all_open_game_windows();
        let _ = self.stop_mirror_quiet(serial);
        let keys_to_remove: Vec<(String, u32)> = lock_unpoison(&self.active_device_processes)
            .keys()
            .filter(|k| k.0 == serial)
            .cloned()
            .collect();
        let mut pids = Vec::with_capacity(keys_to_remove.len());
        let mut uids = Vec::with_capacity(keys_to_remove.len());
        for (ser, uid) in keys_to_remove {
            uids.push(uid);
            if let Some(pid) = self.stop_device_instance_inner(&ser, uid, false, false) {
                pids.push(pid);
            }
        }
        (pids, uids)
    }

    pub fn stop_all_on_device(&self, serial: &str) {
        let (pids, uids) = self.collect_device_stop_pids(serial);
        if !pids.is_empty() {
            let tracked = self.take_process_handles_for_pids(&pids);
            process::spawn_terminate_tracked_pids_gracefully(tracked, 220);
        }
        self.notify_ui_session_state(self.has_any_active_instance() || self.is_mirror_active());
        if !serial.is_empty() {
            let targets = self.collect_stop_targets_for_serial(serial, &uids);
            let adb = self.adb.clone();
            let ser = serial.to_string();
            if let Some(handle) = self.resolve_runtime_handle() {
                handle.spawn(async move {
                    let _ = adb.stop_packages_batch(&ser, &targets).await;
                });
            } else {
                std::thread::spawn(move || {
                    for (uid, pkg) in targets {
                        let _ = adb.stop_package_sync(&ser, uid, &pkg);
                    }
                });
            }
        }
        let _ = self.power_off_tablet(serial);
    }

    /// Awaits clean PC scrcpy exit, batched Android `am force-stop`, and `power_off_tablet_async`
    /// BEFORE a caller tears down Wi-Fi ADB (`adb disconnect`), so zero ghost games stay in tablet RAM.
    pub async fn stop_all_on_device_async(&self, serial: &str) {
        let (pids, uids) = self.collect_device_stop_pids(serial);
        if !pids.is_empty() {
            let tracked = self.take_process_handles_for_pids(&pids);
            let _ = tokio::task::spawn_blocking(move || {
                process::terminate_tracked_pids_gracefully(tracked, 220);
            })
            .await;
        }
        self.notify_ui_session_state(self.has_any_active_instance() || self.is_mirror_active());
        if !serial.is_empty() {
            let targets = self.collect_stop_targets_for_serial(serial, &uids);
            let _ = tokio::time::timeout(
                std::time::Duration::from_millis(2500),
                self.adb.stop_packages_batch(serial, &targets),
            )
            .await;
        }
        let _ = tokio::time::timeout(
            std::time::Duration::from_millis(1500),
            self.power_off_tablet_async(serial),
        )
        .await;
    }

    /// Snapshots active account `scrcpy` instances (optionally filtered to `explicit_serial`),
    /// terminates their `scrcpy.exe` processes cleanly without firing background `am force-stop`,
    /// and relaunches each `(serial, uid, slot)` with refreshed `AppSettings` / `ScrcpyManager`
    /// flags while preserving window layout and screen-off state.
    pub async fn restart_active_accounts<F>(
        &self,
        explicit_serial: Option<&str>,
        mut resolve_name: F,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> Vec<(String, u32)>
    where
        F: FnMut(u32) -> String,
    {
        crate::window::placement::record_all_open_game_windows();

        let mut snapshot: Vec<(String, u32, u8)> = {
            let mut procs = lock_unpoison(&self.active_device_processes);
            procs.retain(|_, &mut pid| pid != 0 && self.is_tracked_pid_alive(pid));
            procs
                .iter()
                .filter(|((ser, _), _)| explicit_serial.is_none_or(|exp| ser == exp))
                .map(|((ser, uid), _)| {
                    let slot = self.get_account_slot_for_device(ser, *uid);
                    (ser.clone(), *uid, slot)
                })
                .collect()
        };
        if snapshot.is_empty() {
            return Vec::new();
        }
        snapshot.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.1.cmp(&b.1))
        });

        let mut pids = Vec::with_capacity(snapshot.len());
        for (ser, uid, _) in &snapshot {
            if let Some(pid) = self.stop_device_instance_inner(ser, *uid, false, false) {
                pids.push(pid);
            }
        }
        if !pids.is_empty() {
            let tracked = self.take_process_handles_for_pids(&pids);
            let _ = tokio::task::spawn_blocking(move || {
                process::terminate_tracked_pids_gracefully(tracked, 220);
            })
            .await;
        }
        self.notify_ui_session_state(self.has_any_active_instance() || self.is_mirror_active());
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;

        struct AccountRelaunchTarget {
            uid: u32,
            slot: u8,
            name: String,
        }
        let mut per_serial: Vec<(String, Vec<AccountRelaunchTarget>)> = Vec::new();
        for (ser, uid, slot) in snapshot {
            let target = AccountRelaunchTarget {
                uid,
                slot,
                name: resolve_name(uid),
            };
            if let Some(last) = per_serial.last_mut().filter(|(s, _)| s == &ser) {
                last.1.push(target);
            } else {
                per_serial.push((ser, vec![target]));
            }
        }

        let mut relaunched = Vec::new();
        for (ser, targets) in per_serial {
            let batch_guard = self.acquire_batch_launch_guard(&ser);
            let total = targets.len();
            for (idx, target) in targets.into_iter().enumerate() {
                match self
                    .launch_instance_with_slot(
                        &ser,
                        target.uid,
                        &target.name,
                        target.slot,
                        log_tx.clone(),
                    )
                    .await
                {
                    Ok(()) => {
                        relaunched.push((ser.clone(), target.uid));
                    }
                    Err(e) => {
                        if let Some(ref tx) = log_tx {
                            let _ = tx
                                .send(format!("[ERROR] Échec relance {} : {}", target.name, e))
                                .await;
                            if !ser.is_empty() {
                                let _ = tx
                                    .send(format!(
                                        "[DEVICE_ACCOUNT_STATE] {} {} false",
                                        ser, target.uid
                                    ))
                                    .await;
                            }
                        }
                    }
                }
                if idx + 1 < total {
                    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                }
            }
            drop(batch_guard);
            self.rearm_screen_off_if_needed(&ser, log_tx.clone()).await;
        }
        relaunched
    }

    pub fn has_any_active_instance_on_device(&self, serial: &str) -> bool {
        let mut procs = lock_unpoison(&self.active_device_processes);
        procs.retain(|_, &mut pid| pid != 0 && self.is_tracked_pid_alive(pid));
        procs.iter().any(|((s, _), _)| s == serial)
    }

    pub fn stop_instance(&self, user_id: u32) {
        crate::window::placement::record_all_open_game_windows();
        let matching_keys: Vec<(String, u32)> = lock_unpoison(&self.active_device_processes)
            .keys()
            .filter(|(_, uid)| *uid == user_id)
            .cloned()
            .collect();
        lock_unpoison(&self.active_device_displays).retain(|(_, uid), _| *uid != user_id);

        let fallback_serial = lock_unpoison(&self.default_serial).clone().unwrap_or_default();

        if matching_keys.is_empty() && !fallback_serial.is_empty() {
            let adb = self.adb.clone();
            let ser = fallback_serial.clone();
            let (target_uid, pkg) = self.resolve_account_target(&ser, user_id);
            if let Some(handle) = self.resolve_runtime_handle() {
                handle.spawn(async move {
                    let _ = adb.stop_package(&ser, target_uid, &pkg).await;
                });
            } else {
                std::thread::spawn(move || {
                    let _ = adb.stop_package_sync(&ser, target_uid, &pkg);
                });
            }
        } else {
            let mut pids = Vec::with_capacity(matching_keys.len());
            for (ser, uid) in matching_keys {
                if let Some(pid) = self.stop_device_instance_inner(&ser, uid, false, true) {
                    pids.push(pid);
                }
            }
            if !pids.is_empty() {
                let tracked = self.take_process_handles_for_pids(&pids);
                process::spawn_terminate_tracked_pids_gracefully(tracked, 220);
            }
        }
        self.notify_ui_session_state(self.has_any_active_instance() || self.is_mirror_active());

        if !self.has_any_active_instance() && !self.is_mirror_active() {
            let _ = self.power_off_tablet(&fallback_serial);
        }
    }

    pub fn stop_all(&self) {
        let (pids, headless_pids, _, _) = self.stop_all_internal(true);
        if !pids.is_empty() {
            let tracked = self.take_process_handles_for_pids(&pids);
            process::spawn_terminate_tracked_pids_gracefully(tracked, 220);
        }
        if !headless_pids.is_empty() {
            let tracked_headless = self.take_process_handles_for_pids(&headless_pids);
            process::spawn_stop_tracked_headless_pids_gracefully(tracked_headless, 300);
        }
        self.notify_ui_session_state(false);
    }

    pub async fn stop_all_on_exit_async(&self) -> HashSet<String> {
        let (pids, headless_pids, stop_handles, all_serials) = self.stop_all_internal(false);
        self.notify_ui_session_state(false);
        if !pids.is_empty() || !headless_pids.is_empty() {
            let tracked = self.take_process_handles_for_pids(&pids);
            let tracked_headless = self.take_process_handles_for_pids(&headless_pids);
            let _ = tokio::task::spawn_blocking(move || {
                if !tracked.is_empty() {
                    process::terminate_tracked_pids_gracefully(tracked, 220);
                }
                for (hp, handle) in tracked_headless {
                    process::stop_headless_process_with_handle_gracefully(hp, handle, 250);
                }
            })
            .await;
        }
        for handle in stop_handles {
            let _ = handle.await;
        }
        all_serials
    }

    fn stop_all_internal(
        &self,
        fire_power_off: bool,
    ) -> (
        Vec<u32>,
        Vec<u32>,
        Vec<tokio::task::JoinHandle<()>>,
        HashSet<String>,
    ) {
        crate::window::placement::record_all_open_game_windows();
        let mut all_serials: HashSet<String> = HashSet::new();
        let mut stop_handles: Vec<tokio::task::JoinHandle<()>> = Vec::new();
        let mut pids_to_terminate: Vec<u32> = Vec::new();
        let mut headless_pids_to_stop: Vec<u32> = Vec::new();
        lock_unpoison(&self.rearm_screen_off_serials).clear();
        let mirror_entries: Vec<(String, u32)> =
            lock_unpoison(&self.mirror_processes).drain().collect();
        if !mirror_entries.is_empty() {
            let mut stopped = lock_unpoison(&self.user_stopped_mirrors);
            let mut retry_guard = lock_unpoison(&self.mirror_retry_state);
            for (ser, _) in &mirror_entries {
                if !ser.is_empty() {
                    stopped.insert(ser.clone());
                    retry_guard.remove(ser);
                }
            }
        }
        for (ser, pid) in mirror_entries {
            if !ser.is_empty() {
                all_serials.insert(ser);
            }
            crate::window::focus::unregister_mirror_pid(pid);
            pids_to_terminate.push(pid);
        }
        lock_unpoison(&self.active_device_displays).clear();
        let serial = lock_unpoison(&self.default_serial).clone().unwrap_or_default();
        if !serial.is_empty() {
            all_serials.insert(serial);
        }

        let dev_procs: Vec<((String, u32), u32)> =
            lock_unpoison(&self.active_device_processes).drain().collect();
        let mut per_serial_uids: HashMap<String, Vec<u32>> = HashMap::new();
        for ((ser, uid), pid) in dev_procs {
            lock_unpoison(&self.user_stopped_instances).insert((ser.clone(), uid));
            lock_unpoison(&self.allocated_device_ports).remove(&(ser.clone(), uid));
            crate::window::placement::unregister_pid_user(pid);
            pids_to_terminate.push(pid);
            if !ser.is_empty() {
                all_serials.insert(ser.clone());
                per_serial_uids.entry(ser).or_default().push(uid);
            }
        }

        // Also include any serials that had games launched earlier in this session (e.g. closed via X)
        for ser in lock_unpoison(&self.session_seen_targets).keys() {
            if !ser.is_empty() {
                all_serials.insert(ser.clone());
            }
        }

        // Batch one fast `am force-stop` shell per touched serial (covers active, session-seen, and 0/2/3/4/10/13/150/999)
        for ser in &all_serials {
            let extra_uids = per_serial_uids.remove(ser).unwrap_or_default();
            let targets = self.collect_stop_targets_for_serial(ser, &extra_uids);
            if targets.is_empty() {
                continue;
            }
            let adb = self.adb.clone();
            let ser_clone = ser.clone();
            if let Some(handle) = self.resolve_runtime_handle() {
                stop_handles.push(handle.spawn(async move {
                    let _ = adb.stop_packages_batch(&ser_clone, &targets).await;
                }));
            } else {
                std::thread::spawn(move || {
                    for (uid, pkg) in targets {
                        let _ = adb.stop_package_sync(&ser_clone, uid, &pkg);
                    }
                });
            }
        }

        let screen_off_entries: Vec<(String, u32)> =
            lock_unpoison(&self.screen_off_serials).drain().collect();
        lock_unpoison(&self.allocated_screen_off_ports).clear();
        for (ser, pid) in screen_off_entries {
            if !ser.is_empty() {
                all_serials.insert(ser);
            }
            if pid > 1 {
                headless_pids_to_stop.push(pid);
            }
        }
        if let Some(pid) = lock_unpoison(&self.screen_off_pid).take()
            && pid > 1
        {
            headless_pids_to_stop.push(pid);
        }
        if fire_power_off {
            for ser in &all_serials {
                let _ = self.power_off_tablet(ser);
            }
        }
        if lock_unpoison(&self.mirror_processes).is_empty() {
            *lock_unpoison(&self.mirror_screen_off) = false;
        }
        (pids_to_terminate, headless_pids_to_stop, stop_handles, all_serials)
    }

    pub(crate) async fn handle_scrcpy_output_line(
        &self,
        line: &str,
        user_id: u32,
        serial: &str,
        codec_disp: &str,
        tx: &Option<mpsc::Sender<String>>,
        is_err: bool,
    ) {
        if line.contains(" fps") || line.contains("fps=") {
            if let Some(fps_val) = builder::extract_fps_value(line)
                && let Some(t) = tx
            {
                let _ = t.send(format!("[LIVE_FPS] {}", fps_val)).await;
            }
        } else if line.contains("New display:") && line.contains("(id=") {
            let key = (serial.to_string(), user_id);
            let already_done = lock_unpoison(&self.active_device_displays).contains_key(&key);
            if !already_done
                && let Some(id_start) = line.find("(id=")
                && let Some(id_end) = line[id_start + 4..].find(')')
                && let Ok(disp_id) = line[id_start + 4..id_start + 4 + id_end].trim().parse::<u32>()
            {
                lock_unpoison(&self.active_device_displays).insert(key, disp_id);
                let slot = self.get_account_slot_for_device(serial, user_id);
                let (target_uid, pkg) = self.resolve_account_target(serial, user_id);
                let adb = self.adb.clone();
                let ser = serial.to_string();
                let tx_opt = tx.clone();
                let codec_label = codec_disp.to_string();
                let mgr_rearm = self.clone();
                tokio::spawn(async move {
                    if let Some(ref t) = tx_opt {
                        let _ = t.send(format!(
                            "[AFFICHAGE] Affichage virtuel id={} créé pour Compte {} ({}). Lancement du jeu ({})...",
                            disp_id, slot, pkg, codec_label
                        )).await;
                    }
                    let res = adb.launch_package(&ser, target_uid, Some(disp_id), &pkg).await;
                    if let Some(ref t) = tx_opt {
                        let ok = res.is_ok();
                        if !ser.is_empty() {
                            let _ = t.send(format!("[DEVICE_ACCOUNT_STATE] {} {} {}", ser, user_id, ok)).await;
                        } else {
                            let _ = t.send(format!("[ACCOUNT_STATE] {} {}", user_id, ok)).await;
                        }
                        let msg = if ok {
                            format!("[SUCCESS] Dofus Touch lancé avec succès pour Compte {} ({}) sur affichage {} !", slot, pkg, disp_id)
                        } else {
                            format!("[ERROR] Échec lancement Dofus Touch pour Compte {} ({}): {}", slot, pkg, res.unwrap_err())
                        };
                        let _ = t.send(msg).await;
                    }
                    mgr_rearm.rearm_screen_off_if_needed(&ser, tx_opt).await;
                });
            }
        } else if let Some(t) = tx {
            let trimmed = line.trim();
            if trimmed.contains("Video decoding:") {
                let _ = t.send(format!("[SCRCPY] Décodage matériel : {}", trimmed)).await;
            } else if trimmed.contains("Renderer:") {
                let _ = t.send(format!("[SCRCPY] Rendu graphique : {}", trimmed)).await;
            } else if is_err && (trimmed.contains("ERROR:") || trimmed.contains("WARN:")) {
                let _ = t.send(format!("[WARN] [scrcpy-User {}] {}", user_id, trimmed)).await;
            } else if !trimmed.is_empty()
                && !trimmed.contains("1 file pushed")
                && !trimmed.contains("scrcpy 5.0.1")
                && !trimmed.contains("FPS counter started")
                && !trimmed.contains("ADB device found")
                && !trimmed.contains("-->")
            {
                let prefix = if is_err { format!("[scrcpy-{}-err]", user_id) } else { format!("[scrcpy-{}]", user_id) };
                let _ = t.send(format!("{} {}", prefix, trimmed)).await;
            }
        }
    }
}
