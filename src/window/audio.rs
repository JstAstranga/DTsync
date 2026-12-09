use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

static AUDIO_FOCUS_MODE: Mutex<String> = Mutex::new(String::new());
static AUDIO_DUCK_LEVEL_PCT: AtomicU32 = AtomicU32::new(20);
static HAS_DUCKED_AUDIO: AtomicBool = AtomicBool::new(false);
static AUDIO_GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn invalidate_audio_focus_cache() {
    AUDIO_GENERATION.fetch_add(1, Ordering::AcqRel);
}

pub fn set_audio_focus_mode(mode: &str) {
    let norm = crate::scrcpy::builder::normalize_audio_focus_mode(mode);
    *AUDIO_FOCUS_MODE.lock().unwrap_or_else(|p| p.into_inner()) = norm.to_string();
    if norm == "off" {
        restore_all_game_audio_volumes();
    } else {
        #[cfg(windows)]
        let fg = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize;
        #[cfg(not(windows))]
        let fg = 0isize;
        sync_game_audio_focus(fg);
    }
}

pub fn get_audio_focus_mode() -> String {
    let guard = AUDIO_FOCUS_MODE.lock().unwrap_or_else(|p| p.into_inner());
    if guard.is_empty() {
        "off".to_string()
    } else {
        guard.clone()
    }
}

pub fn set_audio_duck_level(raw: &str) {
    if let Ok(parsed) = raw.trim().parse::<f32>() {
        let clamped = parsed.clamp(0.0, 1.0);
        let pct = (clamped * 100.0).round() as u32;
        AUDIO_DUCK_LEVEL_PCT.store(pct, Ordering::Relaxed);
        if get_audio_focus_mode() != "off" {
            #[cfg(windows)]
            let fg = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize;
            #[cfg(not(windows))]
            let fg = 0isize;
            sync_game_audio_focus(fg);
        }
    }
}

#[cfg(windows)]
struct CoInitGuard {
    needs_uninit: bool,
}

#[cfg(windows)]
impl CoInitGuard {
    fn enter_mta() -> Self {
        use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
        // S_OK (0) or S_FALSE (1) require matching CoUninitialize()
        Self {
            needs_uninit: hr == 0 || hr == 1,
        }
    }
}

#[cfg(windows)]
impl Drop for CoInitGuard {
    fn drop(&mut self) {
        if self.needs_uninit {
            unsafe {
                windows_sys::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
struct ComPtr(*mut c_void);

#[cfg(windows)]
impl ComPtr {
    unsafe fn vtable_entry(&self, index: usize) -> *const c_void {
        let vtbl = unsafe { *(self.0 as *const *const *const c_void) };
        unsafe { *vtbl.add(index) }
    }

    fn query_interface(&self, iid: &windows_sys::core::GUID) -> Option<ComPtr> {
        type QueryInterfaceFn =
            unsafe extern "system" fn(*mut c_void, *const windows_sys::core::GUID, *mut *mut c_void) -> i32;
        let mut out: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let func: QueryInterfaceFn = std::mem::transmute(self.vtable_entry(0));
            func(self.0, iid, &mut out)
        };
        if hr >= 0 && !out.is_null() {
            Some(ComPtr(out))
        } else {
            None
        }
    }
}

#[cfg(windows)]
impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
            unsafe {
                let func: ReleaseFn = std::mem::transmute(self.vtable_entry(2));
                let _ = func(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn create_device_enumerator() -> Option<ComPtr> {
    use windows_sys::core::GUID;
    use windows_sys::Win32::Media::Audio::MMDeviceEnumerator;
    use windows_sys::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    const IID_IMMDEVICE_ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);

    let mut enum_raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &MMDeviceEnumerator,
            std::ptr::null_mut(),
            CLSCTX_ALL,
            &IID_IMMDEVICE_ENUMERATOR,
            &mut enum_raw,
        )
    };
    if hr >= 0 && !enum_raw.is_null() {
        Some(ComPtr(enum_raw))
    } else {
        None
    }
}

/// Shared Core Audio WASAPI session traversal helper (`IMMDeviceEnumerator` -> `IAudioSessionManager2`
/// -> `IAudioSessionEnumerator`), calling `visitor(pid, &ctrl)` for every session whose PID is in `target_pids`.
/// Returns `Ok(())` if COM traversal succeeded (even if zero matching sessions existed, e.g. `--no-audio` PIDs),
/// and `Err(())` only on an actual COM endpoint/service failure so callers know when to recreate the enumerator.
#[cfg(windows)]
fn visit_matching_audio_sessions<F>(
    enumerator: &ComPtr,
    target_pids: &HashSet<u32>,
    mut visitor: F,
) -> Result<(), ()>
where
    F: FnMut(u32, &ComPtr),
{
    use windows_sys::core::GUID;
    use windows_sys::Win32::Media::Audio::{eMultimedia, eRender};
    use windows_sys::Win32::System::Com::CLSCTX_ALL;

    if target_pids.is_empty() {
        return Ok(());
    }

    const IID_IAUDIO_SESSION_MANAGER2: GUID = GUID::from_u128(0x77aa99a0_1bd6_484f_8bc7_2c654c9a9b6f);
    const IID_IAUDIO_SESSION_CONTROL2: GUID = GUID::from_u128(0xbfb7ff88_7239_4fc9_8fa2_07c950be9c6d);

    type GetDefaultEndpointFn =
        unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
    type ActivateFn = unsafe extern "system" fn(
        *mut c_void,
        *const GUID,
        u32,
        *mut c_void,
        *mut *mut c_void,
    ) -> i32;
    type GetSessionEnumeratorFn = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type GetCountFn = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    type GetSessionFn = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
    type GetProcessIdFn = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;

    let mut device_raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        let f: GetDefaultEndpointFn = std::mem::transmute(enumerator.vtable_entry(4));
        f(enumerator.0, eRender, eMultimedia, &mut device_raw)
    };
    if hr < 0 || device_raw.is_null() {
        return Err(());
    }
    let device = ComPtr(device_raw);

    let mut mgr_raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        let f: ActivateFn = std::mem::transmute(device.vtable_entry(3));
        f(
            device.0,
            &IID_IAUDIO_SESSION_MANAGER2,
            CLSCTX_ALL,
            std::ptr::null_mut(),
            &mut mgr_raw,
        )
    };
    if hr < 0 || mgr_raw.is_null() {
        return Err(());
    }
    let session_mgr = ComPtr(mgr_raw);

    let mut sess_enum_raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        let f: GetSessionEnumeratorFn = std::mem::transmute(session_mgr.vtable_entry(5));
        f(session_mgr.0, &mut sess_enum_raw)
    };
    if hr < 0 || sess_enum_raw.is_null() {
        return Err(());
    }
    let session_enum = ComPtr(sess_enum_raw);

    let mut count: i32 = 0;
    let hr = unsafe {
        let f: GetCountFn = std::mem::transmute(session_enum.vtable_entry(3));
        f(session_enum.0, &mut count)
    };
    if hr < 0 {
        return Err(());
    }

    for idx in 0..count {
        let mut ctrl_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: GetSessionFn = std::mem::transmute(session_enum.vtable_entry(4));
            f(session_enum.0, idx, &mut ctrl_raw)
        };
        if hr < 0 || ctrl_raw.is_null() {
            continue;
        }
        let ctrl = ComPtr(ctrl_raw);
        let Some(ctrl2) = ctrl.query_interface(&IID_IAUDIO_SESSION_CONTROL2) else {
            continue;
        };
        let mut pid: u32 = 0;
        let hr_pid = unsafe {
            let f: GetProcessIdFn = std::mem::transmute(ctrl2.vtable_entry(14));
            f(ctrl2.0, &mut pid)
        };
        if hr_pid < 0 || !target_pids.contains(&pid) {
            continue;
        }
        visitor(pid, &ctrl);
    }
    Ok(())
}

#[cfg(windows)]
fn apply_volumes_to_pids(
    enumerator: &ComPtr,
    target_pids: &HashSet<u32>,
    active_pid: Option<u32>,
    duck_level: f32,
) -> Result<bool, ()> {
    use windows_sys::core::GUID;

    const IID_ISIMPLE_AUDIO_VOLUME: GUID = GUID::from_u128(0x87ce5498_68d6_44e5_9215_6da47ef883d8);
    type SetMasterVolumeFn = unsafe extern "system" fn(*mut c_void, f32, *const GUID) -> i32;

    let mut touched_any = false;
    visit_matching_audio_sessions(enumerator, target_pids, |pid, ctrl| {
        let Some(vol) = ctrl.query_interface(&IID_ISIMPLE_AUDIO_VOLUME) else {
            return;
        };
        let target_vol = match active_pid {
            None => 1.0,
            Some(fg) if fg == pid => 1.0,
            Some(_) => duck_level.clamp(0.0, 1.0),
        };
        let hr_vol = unsafe {
            let f: SetMasterVolumeFn = std::mem::transmute(vol.vtable_entry(3));
            f(vol.0, target_vol, std::ptr::null())
        };
        if hr_vol >= 0 {
            touched_any = true;
        }
    })?;
    Ok(touched_any)
}

#[cfg(windows)]
fn collect_all_scrcpy_window_pids(include_mirror: bool) -> HashSet<u32> {
    let (games, mirrors) = super::focus::snapshot_windows();
    let mut pids = HashSet::new();
    for (_, _, pid) in games {
        if pid != 0 {
            pids.insert(pid);
        }
    }
    if include_mirror {
        for (_, _, pid) in mirrors {
            if pid != 0 {
                pids.insert(pid);
            }
        }
    }
    pids
}

#[cfg(windows)]
#[derive(Clone, PartialEq, Eq)]
struct AudioWorkerRequest {
    sorted_pids: Vec<u32>,
    active_arg: Option<u32>,
    duck_pct: u32,
    generation: u64,
}

#[cfg(windows)]
struct AudioWorkerState {
    pending: Option<AudioWorkerRequest>,
    sync_waiters: Vec<std::sync::mpsc::SyncSender<()>>,
}

#[cfg(windows)]
fn audio_worker_channel() -> &'static std::sync::Arc<(Mutex<AudioWorkerState>, std::sync::Condvar)> {
    static CHAN: std::sync::OnceLock<std::sync::Arc<(Mutex<AudioWorkerState>, std::sync::Condvar)>> =
        std::sync::OnceLock::new();
    CHAN.get_or_init(|| {
        let pair = std::sync::Arc::new((
            Mutex::new(AudioWorkerState {
                pending: None,
                sync_waiters: Vec::new(),
            }),
            std::sync::Condvar::new(),
        ));
        let pair_bg = pair.clone();
        let _ = std::thread::Builder::new()
            .name("dtsync-audio-focus".to_string())
            .spawn(move || {
                // Dedicated MTA worker keeps Core Audio COM agile across default device switches without a hidden STA pump.
                let _co = CoInitGuard::enter_mta();
                let mut enumerator = create_device_enumerator();
                let mut last_applied: Option<AudioWorkerRequest> = None;
                loop {
                    let (req_opt, waiters) = {
                        let mut guard = pair_bg.0.lock().unwrap_or_else(|p| p.into_inner());
                        while guard.pending.is_none() {
                            guard = pair_bg.1.wait(guard).unwrap_or_else(|p| p.into_inner());
                        }
                        (
                            guard.pending.take(),
                            std::mem::take(&mut guard.sync_waiters),
                        )
                    };
                    if let Some(req) = req_opt
                        && last_applied.as_ref() != Some(&req)
                    {
                        if enumerator.is_none() {
                            enumerator = create_device_enumerator();
                        }
                        if let Some(ref enum_ptr) = enumerator {
                            let pid_set: HashSet<u32> = req.sorted_pids.iter().copied().collect();
                            let duck = (req.duck_pct as f32 / 100.0).clamp(0.0, 1.0);
                            match apply_volumes_to_pids(enum_ptr, &pid_set, req.active_arg, duck) {
                                Ok(touched) => {
                                    if touched {
                                        last_applied = Some(req);
                                    }
                                }
                                Err(()) => {
                                    enumerator = None;
                                }
                            }
                        }
                    }
                    for tx in waiters {
                        let _ = tx.send(());
                    }
                }
            });
        pair
    })
}

pub fn sync_game_audio_focus(fg_hwnd: isize) {
    let (games, mirrors) = super::focus::snapshot_windows();
    sync_game_audio_focus_with_windows(fg_hwnd, &games, &mirrors);
}

pub fn sync_game_audio_focus_with_windows(
    fg_hwnd: isize,
    games: &[(isize, String, u32)],
    mirrors: &[(isize, String, u32)],
) {
    let mode = get_audio_focus_mode();
    if mode == "off" {
        if HAS_DUCKED_AUDIO.swap(false, Ordering::Relaxed) {
            restore_all_game_audio_volumes();
        }
        return;
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

        let include_mirror = mode == "mirror_pc" || mode == "active_only";
        let mut target_pids: HashSet<u32> = HashSet::new();
        for &(_, _, pid) in games {
            if pid != 0 {
                target_pids.insert(pid);
            }
        }
        if include_mirror {
            for &(_, _, pid) in mirrors {
                if pid != 0 {
                    target_pids.insert(pid);
                }
            }
        }
        if target_pids.is_empty() {
            return;
        }

        let mut fg_pid: u32 = 0;
        if fg_hwnd != 0 {
            unsafe {
                GetWindowThreadProcessId(fg_hwnd as HWND, &mut fg_pid);
            }
        }
        let active_pid = if mode == "mirror_pc" {
            let mirror_pid = mirrors.iter().find_map(|&(_, _, pid)| if pid != 0 { Some(pid) } else { None });
            mirror_pid.or(if fg_pid != 0 && target_pids.contains(&fg_pid) { Some(fg_pid) } else { None })
        } else if fg_pid != 0 && target_pids.contains(&fg_pid) {
            Some(fg_pid)
        } else {
            None
        };

        let duck_pct = AUDIO_DUCK_LEVEL_PCT.load(Ordering::Relaxed);
        let active_arg = if mode == "active_only" && (fg_pid == 0 || !target_pids.contains(&fg_pid)) {
            Some(u32::MAX)
        } else {
            active_pid
        };
        let mut sorted_pids: Vec<u32> = target_pids.into_iter().collect();
        sorted_pids.sort_unstable();
        let req = AudioWorkerRequest {
            sorted_pids,
            active_arg,
            duck_pct,
            generation: AUDIO_GENERATION.load(Ordering::Acquire),
        };
        let pair = audio_worker_channel();
        {
            let mut guard = pair.0.lock().unwrap_or_else(|p| p.into_inner());
            guard.pending = Some(req);
            pair.1.notify_one();
        }
        HAS_DUCKED_AUDIO.store(true, Ordering::Relaxed);
    }

    #[cfg(not(windows))]
    let _ = fg_hwnd;
}

pub fn restore_all_game_audio_volumes() {
    #[cfg(windows)]
    {
        if !HAS_DUCKED_AUDIO.load(Ordering::Relaxed) {
            return;
        }
        let target_pids = collect_all_scrcpy_window_pids(true);
        if !target_pids.is_empty() {
            let mut sorted_pids: Vec<u32> = target_pids.into_iter().collect();
            sorted_pids.sort_unstable();
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let pair = audio_worker_channel();
            {
                let mut guard = pair.0.lock().unwrap_or_else(|p| p.into_inner());
                guard.pending = Some(AudioWorkerRequest {
                    sorted_pids,
                    active_arg: None,
                    duck_pct: 100,
                    generation: AUDIO_GENERATION.load(Ordering::Acquire),
                });
                guard.sync_waiters.push(tx);
                pair.1.notify_one();
            }
            let _ = rx.recv_timeout(std::time::Duration::from_millis(250));
        }
        HAS_DUCKED_AUDIO.store(false, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------
// Passive WASAPI Audio-Ping Turn Detector (`IAudioMeterInformation::GetPeakValue`)
// 100% passive OS Volume Mixer metering: zero screen reading, zero OCR, zero automation.
// ---------------------------------------------------------------------------

static AUDIO_PING_GLOW_ENABLED: AtomicBool = AtomicBool::new(false);
static AUDIO_PING_THREAD_STARTED: AtomicBool = AtomicBool::new(false);
static AUDIO_PING_SHUTDOWN: AtomicBool = AtomicBool::new(false);

pub fn is_audio_ping_glow_enabled() -> bool {
    AUDIO_PING_GLOW_ENABLED.load(Ordering::Acquire)
}

pub fn set_audio_ping_glow_enabled(enabled: bool) {
    AUDIO_PING_GLOW_ENABLED.store(enabled, Ordering::Release);
    if enabled {
        AUDIO_PING_SHUTDOWN.store(false, Ordering::Release);
        ensure_audio_ping_thread();
    }
}

pub fn shutdown_audio_ping_monitor() {
    AUDIO_PING_SHUTDOWN.store(true, Ordering::SeqCst);
    AUDIO_PING_GLOW_ENABLED.store(false, Ordering::Release);
}

#[cfg(not(windows))]
fn ensure_audio_ping_thread() {}

#[cfg(windows)]
fn ensure_audio_ping_thread() {
    if AUDIO_PING_SHUTDOWN.load(Ordering::Acquire) {
        return;
    }
    if AUDIO_PING_THREAD_STARTED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let res = std::thread::Builder::new()
        .name("dtsync-audio-ping-radar".to_string())
        .spawn(run_audio_ping_loop);
    if res.is_err() {
        AUDIO_PING_THREAD_STARTED.store(false, Ordering::Release);
    }
}

#[cfg(windows)]
fn read_peak_levels_for_pids(
    enumerator: &ComPtr,
    target_pids: &HashSet<u32>,
) -> Result<Vec<(u32, f32)>, ()> {
    use windows_sys::core::GUID;

    const IID_IAUDIO_METER_INFORMATION: GUID = GUID::from_u128(0xc02216f6_8c67_4b5b_9d00_d008e73e0064);
    type GetPeakValueFn = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;

    let mut peaks = Vec::new();
    visit_matching_audio_sessions(enumerator, target_pids, |pid, ctrl| {
        let Some(meter) = ctrl.query_interface(&IID_IAUDIO_METER_INFORMATION) else {
            return;
        };
        let mut peak: f32 = 0.0;
        let hr_peak = unsafe {
            let f: GetPeakValueFn = std::mem::transmute(meter.vtable_entry(3));
            f(meter.0, &mut peak)
        };
        if hr_peak >= 0 {
            peaks.push((pid, peak));
        }
    })?;
    Ok(peaks)
}

#[cfg(windows)]
fn run_audio_ping_loop() {
    use std::collections::HashMap;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let _com = CoInitGuard::enter_mta();
    let mut cached_enum = create_device_enumerator();
    let mut last_ping_by_pid: HashMap<u32, std::time::Instant> = HashMap::new();

    while !AUDIO_PING_SHUTDOWN.load(Ordering::Acquire) {
        if !AUDIO_PING_GLOW_ENABLED.load(Ordering::Acquire) {
            std::thread::sleep(std::time::Duration::from_millis(350));
            continue;
        }

        let (games, _) = super::focus::snapshot_windows();
        if games.len() < 2 {
            last_ping_by_pid.clear();
            std::thread::sleep(std::time::Duration::from_millis(300));
            continue;
        }

        let fg = unsafe { GetForegroundWindow() };
        let mut fg_pid = 0u32;
        if !fg.is_null() {
            unsafe {
                GetWindowThreadProcessId(fg, &mut fg_pid);
            }
        }

        let mut bg_pids: HashSet<u32> = HashSet::new();
        let mut pid_to_hwnd: HashMap<u32, isize> = HashMap::new();
        for (h, _, pid) in &games {
            if *pid != 0 && *pid != fg_pid {
                bg_pids.insert(*pid);
                pid_to_hwnd.insert(*pid, *h);
            }
        }
        last_ping_by_pid.retain(|pid, _| games.iter().any(|(_, _, p)| p == pid));

        if !bg_pids.is_empty() {
            if cached_enum.is_none() {
                cached_enum = create_device_enumerator();
            }
            if let Some(ref enumerator) = cached_enum {
                match read_peak_levels_for_pids(enumerator, &bg_pids) {
                    Ok(peaks) => {
                        let now = std::time::Instant::now();
                        for (pid, peak) in peaks {
                            if peak >= 0.08 {
                                let cooled = last_ping_by_pid
                                    .get(&pid)
                                    .is_none_or(|t| now.duration_since(*t) >= std::time::Duration::from_millis(1500));
                                if cooled {
                                    last_ping_by_pid.insert(pid, now);
                                    if let Some(&hwnd) = pid_to_hwnd.get(&pid) {
                                        // Amber turn-ready glow (#FFBF24)
                                        super::overlay::pulse_audio_ping_for_hwnd(hwnd, 0xFFBF24, 1800);
                                    }
                                    super::preview_dock::pulse_audio_ping_for_pid(pid, 1800);
                                }
                            }
                        }
                    }
                    Err(()) => {
                        cached_enum = None;
                    }
                }
            }
        }

        std::thread::sleep(std::time::Duration::from_millis(120));
    }

    AUDIO_PING_THREAD_STARTED.store(false, Ordering::Release);
}
