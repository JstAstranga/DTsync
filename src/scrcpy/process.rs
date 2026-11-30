use anyhow::{Context, Result};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

use super::{builder, ScrcpyManager};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[cfg(windows)]
pub fn get_total_process_read_bytes(pids: &[u32]) -> u64 {
    use windows_sys::Win32::System::Threading::{OpenProcess, GetProcessIoCounters, PROCESS_QUERY_INFORMATION, IO_COUNTERS};
    use windows_sys::Win32::Foundation::CloseHandle;

    let mut total: u64 = 0;
    for &pid in pids {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
            if !handle.is_null() {
                let mut counters: IO_COUNTERS = std::mem::zeroed();
                if GetProcessIoCounters(handle, &mut counters) != 0 {
                    total += counters.ReadTransferCount;
                }
                CloseHandle(handle);
            }
        }
    }
    total
}

#[cfg(not(windows))]
pub fn get_total_process_read_bytes(_pids: &[u32]) -> u64 { 0 }

#[cfg(windows)]
pub fn kill_process_by_pid(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !handle.is_null() {
            let _ = TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
pub fn kill_process_by_pid(_pid: u32) {}

#[cfg(windows)]
pub fn terminate_process_gracefully(pid: u32, max_wait_ms: u64) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    if pid == 0 || !is_pid_alive(pid) {
        return;
    }

    struct CloseCtx {
        target_pid: u32,
        posted: bool,
    }

    unsafe extern "system" fn post_close_for_pid(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            let ctx = &mut *(lparam as *mut CloseCtx);
            let mut proc_id = 0u32;
            GetWindowThreadProcessId(hwnd, &mut proc_id);
            if proc_id == ctx.target_pid && PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 {
                ctx.posted = true;
            }
            1
        }
    }

    let mut ctx = CloseCtx {
        target_pid: pid,
        posted: false,
    };
    unsafe {
        EnumWindows(Some(post_close_for_pid), &mut ctx as *mut _ as LPARAM);
    }

    if ctx.posted {
        let steps = (max_wait_ms / 25).max(1);
        for _ in 0..steps {
            std::thread::sleep(std::time::Duration::from_millis(25));
            if !is_pid_alive(pid) {
                return;
            }
        }
    }

    if is_pid_alive(pid) {
        kill_process_by_pid(pid);
    }
}

#[cfg(not(windows))]
pub fn terminate_process_gracefully(_pid: u32, _max_wait_ms: u64) {}

#[cfg(windows)]
pub fn terminate_pids_gracefully(pids: Vec<u32>, max_wait_ms: u64) {
    use std::collections::HashSet;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    let targets: HashSet<u32> = pids.into_iter().filter(|&p| p > 1 && is_pid_alive(p)).collect();
    if targets.is_empty() {
        return;
    }

    struct BatchCloseCtx {
        targets: HashSet<u32>,
        posted_pids: HashSet<u32>,
    }

    unsafe extern "system" fn post_close_batch(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            let ctx = &mut *(lparam as *mut BatchCloseCtx);
            let mut proc_id = 0u32;
            GetWindowThreadProcessId(hwnd, &mut proc_id);
            if ctx.targets.contains(&proc_id) && PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 {
                ctx.posted_pids.insert(proc_id);
            }
            1
        }
    }

    let mut ctx = BatchCloseCtx {
        targets: targets.clone(),
        posted_pids: HashSet::new(),
    };
    unsafe {
        EnumWindows(Some(post_close_batch), &mut ctx as *mut _ as LPARAM);
    }

    for &pid in &targets {
        if !ctx.posted_pids.contains(&pid) {
            kill_process_by_pid(pid);
        }
    }

    if !ctx.posted_pids.is_empty() && max_wait_ms > 0 {
        let steps = (max_wait_ms / 25).max(1);
        for _ in 0..steps {
            if ctx.posted_pids.iter().all(|&pid| !is_pid_alive(pid)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }

    for pid in ctx.posted_pids {
        if is_pid_alive(pid) {
            kill_process_by_pid(pid);
        }
    }
}

#[cfg(not(windows))]
pub fn terminate_pids_gracefully(_pids: Vec<u32>, _max_wait_ms: u64) {}

pub fn spawn_terminate_pids_gracefully(pids: Vec<u32>, max_wait_ms: u64) {
    let valid: Vec<u32> = pids.into_iter().filter(|&p| p > 1).collect();
    if valid.is_empty() {
        return;
    }
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn_blocking(move || terminate_pids_gracefully(valid, max_wait_ms));
    } else {
        std::thread::spawn(move || terminate_pids_gracefully(valid, max_wait_ms));
    }
}

#[cfg(windows)]
pub fn trim_process_working_set() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
pub fn trim_process_working_set() {}

#[cfg(windows)]
pub fn init_job_object() -> Option<isize> {
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, SetInformationJobObject, JobObjectExtendedLimitInformation,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() { return None; }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            handle, JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 {
            windows_sys::Win32::Foundation::CloseHandle(handle);
            None
        } else {
            Some(handle as isize)
        }
    }
}

#[cfg(not(windows))]
pub fn init_job_object() -> Option<isize> { None }

pub fn assign_to_job(job_handle: Option<isize>, pid: u32) {
    #[cfg(windows)]
    if let Some(h) = job_handle {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

        unsafe {
            let proc_handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if !proc_handle.is_null() {
                AssignProcessToJobObject(h as _, proc_handle);
                CloseHandle(proc_handle);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (job_handle, pid);
}

#[cfg(windows)]
pub fn is_pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, GetExitCodeProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let success = GetExitCodeProcess(handle, &mut exit_code);
        CloseHandle(handle);
        success != 0 && exit_code == 259
    }
}

#[cfg(not(windows))]
pub fn is_pid_alive(_pid: u32) -> bool {
    false
}

impl ScrcpyManager {
    pub async fn launch_instance(
        &self,
        serial: &str,
        user_id: u32,
        account_name: &str,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> Result<()> {
        let slot = self.get_account_slot_for_device(serial, user_id);
        self.launch_instance_with_slot(serial, user_id, account_name, slot, log_tx).await
    }

    pub fn launch_instance_with_slot<'a>(
        &'a self,
        serial: &'a str,
        user_id: u32,
        account_name: &'a str,
        slot: u8,
        log_tx: Option<mpsc::Sender<String>>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
        let instance_key = (serial.to_string(), user_id);
        let already_running = {
            let mut dev_procs = self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner());
            let mut ports = self.allocated_device_ports.lock().unwrap_or_else(|p| p.into_inner());
            dev_procs.retain(|_, &mut pid| pid != 0 && is_pid_alive(pid));
            ports.retain(|k, _| dev_procs.contains_key(k));
            if let Some(&existing_pid) = dev_procs.get(&instance_key) {
                if is_pid_alive(existing_pid) {
                    true
                } else {
                    dev_procs.remove(&instance_key);
                    ports.remove(&instance_key);
                    self.active_device_displays.lock().unwrap_or_else(|p| p.into_inner()).remove(&instance_key);
                    false
                }
            } else {
                false
            }
        };

        if already_running {
            if let Some(ref tx) = log_tx {
                let _ = tx.send(format!("[INFO] Compte {} ({}) est déjà actif. Activation du focus (F{})...", slot, account_name, slot)).await;
                let _ = tx.send(format!("[ACCOUNT_STATE] {} true", user_id)).await;
            }
            crate::window::focus_account(slot as u32);
            let disp_opt = self.active_device_displays.lock().unwrap_or_else(|p| p.into_inner()).get(&instance_key).copied();
            let (target_uid, pkg) = self.resolve_account_target(serial, user_id);
            let res = self.adb.launch_package(serial, target_uid, disp_opt, &pkg).await;
            if let Some(ref tx) = log_tx {
                match res {
                    Ok(_) => {
                        let disp_str = disp_opt.map(|d| format!(" (Affichage {})", d)).unwrap_or_default();
                        let _ = tx.send(format!("[SUCCESS] Dofus Touch relancé pour Compte {} ({}){} !", slot, pkg, disp_str)).await;
                    }
                    Err(e) => {
                        let _ = tx.send(format!("[WARN] Relance Dofus Touch pour Compte {} ({}): {}", slot, pkg, e)).await;
                    }
                }
            }
            return Ok(());
        }

        struct InFlightLaunchGuard {
            set: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<(String, u32)>>>,
            key: (String, u32),
        }
        impl Drop for InFlightLaunchGuard {
            fn drop(&mut self) {
                if let Ok(mut guard) = self.set.lock() {
                    guard.remove(&self.key);
                }
            }
        }

        let _launch_guard = {
            let inserted = self
                .in_flight_launches
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(instance_key.clone());
            if !inserted {
                if let Some(ref tx) = log_tx {
                    let _ = tx.send(format!("[INFO] Lancement déjà en cours pour Compte {} ({})...", slot, account_name)).await;
                }
                return Ok(());
            }
            InFlightLaunchGuard {
                set: self.in_flight_launches.clone(),
                key: instance_key.clone(),
            }
        };

        *self.default_serial.lock().unwrap_or_else(|p| p.into_inner()) = Some(serial.to_string());

        let preset = *self.preset.lock().unwrap_or_else(|p| p.into_inner());
        let requested_codec = self.get_video_codec();
        let (effective_codec, fallback_from) = self.resolve_codec_for_device(serial, &requested_codec);
        let video_codec = effective_codec.to_string();
        let codec_display = match video_codec.as_str() {
            "h265" => "H.265",
            "av1" => "AV1",
            _ => "H.264",
        };
        if let Some(bad_codec) = fallback_from
            && let Some(ref tx) = log_tx
        {
            let dev_label = if serial.is_empty() { "Tablette" } else { serial };
            let bad_label = if bad_codec == "h265" { "H.265 (HEVC)" } else { "AV1" };
            let _ = tx
                .send(format!(
                    "[CODEC-AUTO] Cette tablette ({}) ne supporte pas le codec {} : utilisation automatique de H.264.",
                    dev_label, bad_label
                ))
                .await;
        }
        let display_preset = *self.display_preset.lock().unwrap_or_else(|p| p.into_inner());
        let camera_zoom = *self.camera_zoom.lock().unwrap_or_else(|p| p.into_inner());
        let physical_keyboard = self.is_physical_keyboard_enabled();
        let comfort = self.get_comfort_options();

        // Terminate only this device's background screen-off keeper process to prevent resource contention,
        // remembering if the user had explicitly blanked the physical display beforehand (Choix 1).
        {
            let ser_key = if serial.is_empty() {
                self.default_serial
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone()
                    .unwrap_or_default()
            } else {
                serial.to_string()
            };
            let was_screen_off = !self.is_device_mirror_active(&ser_key) && self.is_device_screen_off(&ser_key);
            if was_screen_off && !ser_key.is_empty() {
                self.rearm_screen_off_serials
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(ser_key);
            }
            let mut off_guard = self.screen_off_serials.lock().unwrap_or_else(|p| p.into_inner());
            let mut pids_to_stop = Vec::new();
            if let Some(pid) = off_guard.remove(serial) {
                pids_to_stop.push(pid);
            } else if off_guard.is_empty()
                && let Some(pid) = self.screen_off_pid.lock().unwrap_or_else(|p| p.into_inner()).take()
            {
                pids_to_stop.push(pid);
            }
            spawn_terminate_pids_gracefully(pids_to_stop, 150);
            self.adb_screen_off_serials.lock().unwrap_or_else(|p| p.into_inner()).remove(serial);
        }

        // Ensure device is awake and responsive (prevents black screen on Tab S10 Ultra / Android 14)
        if !self.adb.is_screen_awake(serial).await {
            let _ = self.adb.turn_screen_on_hardware(serial).await;
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        let _ = self.adb.shell_async(serial, &["svc", "power", "stayon", "true"]).await;
        let _ = self.adb.shell_async(serial, &["wm", "dismiss-keyguard"]).await;

        // Ensure non-zero Android user profile is awake and initialized prior to scrcpy attach
        self.sync_clone_package_for_slot(serial, user_id).await;
        let (target_uid, _) = self.resolve_account_target(serial, user_id);
        if target_uid != 0 {
            let _ = self.adb.shell_async(serial, &["am", "start-user", &target_uid.to_string()]).await;
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        self.set_account_slot_for_device(serial, user_id, slot);
        let port = self.allocate_port_for_device(serial, user_id);
        let args = builder::build_instance_args_with_options(
            serial, user_id, account_name, preset, &video_codec, display_preset, camera_zoom, physical_keyboard, Some(slot), Some(port), &comfort
        );

        let mut cmd = Command::new(&self.scrcpy_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Some(parent) = self.scrcpy_path.parent() {
            cmd.current_dir(parent);
            let srv = parent.join("scrcpy-server");
            if srv.exists() {
                cmd.env("SCRCPY_SERVER_PATH", &srv);
            }
            let icon = parent.join("scrcpy.png");
            if icon.exists() {
                cmd.env("SCRCPY_ICON_PATH", &icon);
            }
        }
        for a in args { cmd.arg(a); }
        cmd.env("ADB", self.adb.absolute_adb_path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child: Child = cmd.spawn().with_context(|| format!("Failed to spawn scrcpy for {}", account_name))?;
        let child_pid_for_exit = child.id();
        if let Some(pid) = child_pid_for_exit {
            if let Some(ref tx) = log_tx {
                let _ = tx.send(format!("[SCRCPY] Processus scrcpy démarré (PID: {}) pour Compte {} ({}) sur {}. Initialisation du flux...", pid, slot, account_name, if serial.is_empty() { "USB" } else { serial })).await;
            }
            self.active_device_processes.lock().unwrap_or_else(|p| p.into_inner()).insert((serial.to_string(), user_id), pid);
            crate::window::placement::register_pid_user(pid, serial, user_id);
            self.assign_to_job(pid);
        }

        // Exact Win32 Window Layout & Maximization Applicator
        if let Some(pid) = child.id() {
            let uid = user_id;
            let acc = account_name.to_string();
            let ser_for_layout = serial.to_string();
            tokio::spawn(async move {
                #[cfg(windows)]
                {
                    use windows_sys::Win32::Foundation::{HWND, LPARAM};
                    use windows_sys::Win32::UI::WindowsAndMessaging::{
                        EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId,
                        IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindow, GW_OWNER,
                        SW_MAXIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
                    };

                    unsafe extern "system" fn enum_by_pid(hwnd: HWND, lparam: LPARAM) -> i32 {
                        unsafe {
                            let mut proc_id = 0u32;
                            GetWindowThreadProcessId(hwnd, &mut proc_id);
                            let target = &mut *(lparam as *mut (u32, isize));
                            if proc_id == target.0
                                && IsWindowVisible(hwnd) != 0
                                && GetWindow(hwnd, GW_OWNER).is_null()
                                && GetWindowTextLengthW(hwnd) > 0
                            {
                                target.1 = hwnd as isize;
                                return 0;
                            }
                            1
                        }
                    }

                    let mut found_hwnd: isize = 0;
                    for _ in 0..80 {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        let mut data = (pid, 0isize);
                        unsafe {
                            EnumWindows(Some(enum_by_pid), &mut data as *mut _ as LPARAM);
                        }
                        if data.1 != 0 {
                            found_hwnd = data.1;
                            break;
                        }
                    }

                    if found_hwnd != 0 {
                        let h = found_hwnd as HWND;
                        let auto_max = crate::window::placement::is_auto_maximize_enabled();
                        let saved = if crate::window::placement::is_layout_persistence_enabled() {
                            crate::window::placement::get_placement_for_device_user(&ser_for_layout, uid)
                                .or_else(|| crate::window::placement::get_placement_for_user(uid))
                                .or_else(|| crate::window::placement::get_placement_for_account(&acc))
                        } else {
                            None
                        };

                        unsafe {
                            if auto_max || saved.map(|p| p.is_maximized).unwrap_or(false) {
                                ShowWindow(h, SW_MAXIMIZE);
                            } else if let Some(p) = saved {
                                ShowWindow(h, SW_RESTORE);
                                SetWindowPos(
                                    h,
                                    std::ptr::null_mut(),
                                    p.x,
                                    p.y,
                                    p.width as i32,
                                    p.height as i32,
                                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                                );
                            }
                            SetForegroundWindow(h);
                        }
                        crate::window::focus::focus_window(found_hwnd);
                    }
                }
                #[cfg(not(windows))]
                let _ = (uid, acc, ser_for_layout);
            });
        }

        let stdout = child.stdout.take().context("Failed to capture scrcpy stdout")?;
        let stderr = child.stderr.take();
        let encoder_unsupported = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

        // Process watcher task
        let dev_act_watch = self.active_device_processes.clone();
        let dev_disp_watch = self.active_device_displays.clone();
        let tx_watch = log_tx.clone();
        let mgr_watch = self.clone();
        let ser_watch = serial.to_string();
        let acc_watch = account_name.to_string();
        let codec_watch = video_codec.clone();
        let enc_flag_watch = encoder_unsupported.clone();
        tokio::spawn(async move {
            let status = child.wait().await;
            if let Some(pid) = child_pid_for_exit {
                crate::window::placement::unregister_pid_user(pid);
            }
            dev_act_watch.lock().unwrap_or_else(|p| p.into_inner()).remove(&(ser_watch.clone(), user_id));
            mgr_watch.allocated_device_ports.lock().unwrap_or_else(|p| p.into_inner()).remove(&(ser_watch.clone(), user_id));
            dev_disp_watch.lock().unwrap_or_else(|p| p.into_inner()).remove(&(ser_watch.clone(), user_id));

            let exit_code = status.as_ref().ok().and_then(|s| s.code());
            if exit_code != Some(0) && codec_watch != "h264" {
                // Allow stderr reader a brief moment to process the MediaCodec failure line
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                if enc_flag_watch.load(std::sync::atomic::Ordering::Acquire) {
                    let still_connected = ser_watch.is_empty()
                        || mgr_watch
                            .adb
                            .list_devices_async()
                            .await
                            .map(|devs| devs.iter().any(|d| d.serial == ser_watch))
                            .unwrap_or(false);
                    if still_connected
                        && let Ok(()) = Box::pin(mgr_watch.launch_instance_with_slot(
                            &ser_watch,
                            user_id,
                            &acc_watch,
                            slot,
                            tx_watch.clone(),
                        ))
                        .await
                    {
                        return;
                    }
                }
            }

            if let Some(ref tx) = tx_watch {
                if !ser_watch.is_empty() {
                    let _ = tx.send(format!("[DEVICE_ACCOUNT_STATE] {} {} false", ser_watch, user_id)).await;
                } else {
                    let _ = tx.send(format!("[SESSION_CLOSED] {}", user_id)).await;
                }
                let code_msg = status.map(|s| format!("(Code: {:?})", s.code())).unwrap_or_else(|e| format!(": {}", e));
                let _ = tx.send(format!("[DTSync] Session terminée pour User {} {}.", user_id, code_msg)).await;
            }
            if !mgr_watch.has_active_instance_on(&ser_watch) && !mgr_watch.is_device_mirror_active(&ser_watch) {
                let _ = mgr_watch.power_off_tablet(&ser_watch);
                if let Some(ref tx) = tx_watch && dev_act_watch.lock().unwrap_or_else(|p| p.into_inner()).is_empty() && !mgr_watch.is_mirror_active() {
                    let _ = tx.send("[SCREEN_STATE] true".to_string()).await;
                    let _ = tx.send("[LIVE_FPS] --".to_string()).await;
                }
            }
        });

        // Stderr and stdout output monitoring
        let mgr_err = self.clone();
        let ser_err = serial.to_string();
        let tx_err = log_tx.clone();
        let enc_flag_err = encoder_unsupported;
        if let Some(err) = stderr {
            tokio::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    if mgr_err
                        .check_and_mark_unsupported_encoder(&line, &ser_err, &tx_err)
                        .await
                        .is_some()
                    {
                        enc_flag_err.store(true, std::sync::atomic::Ordering::Release);
                    }
                    mgr_err.handle_scrcpy_output_line(&line, user_id, &ser_err, codec_display, &tx_err, true).await;
                }
            });
        }

        let mgr_out = self.clone();
        let ser_out = serial.to_string();
        let tx_out = log_tx;
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                mgr_out.handle_scrcpy_output_line(&line, user_id, &ser_out, codec_display, &tx_out, false).await;
            }
        });

        Ok(())
        })
    }
}
