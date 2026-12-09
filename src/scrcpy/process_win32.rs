#[cfg(windows)]
unsafe extern "system" fn ignore_ctrl_break_handler(ctrl_type: u32) -> i32 {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    if ctrl_type == CTRL_BREAK_EVENT || ctrl_type == CTRL_C_EVENT {
        1
    } else {
        0
    }
}

/// Owned Win32 process kernel `HANDLE` (`OpenProcess` with query/terminate/sync rights)
/// that guarantees `WaitForSingleObject` liveness checks and `TerminateProcess` target
/// the exact spawned OS process object rather than a reused PID.
#[derive(Debug)]
pub struct OwnedProcessHandle(isize);

impl OwnedProcessHandle {
    #[cfg(windows)]
    pub fn open(pid: u32) -> Option<Self> {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            PROCESS_TERMINATE,
        };
        if pid <= 1 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                0,
                pid,
            );
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                None
            } else {
                Some(Self(handle as isize))
            }
        }
    }

    #[cfg(not(windows))]
    pub fn open(_pid: u32) -> Option<Self> {
        None
    }

    /// Creates a handle wrapper for unit tests without `OpenProcess` (closed on `Drop` if non-zero).
    #[doc(hidden)]
    pub fn from_raw_for_test(raw: isize) -> Self {
        Self(raw)
    }

    pub fn as_raw(&self) -> isize {
        self.0
    }

    #[cfg(windows)]
    pub fn is_alive(&self) -> bool {
        use windows_sys::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        if self.0 == 0 {
            return false;
        }
        unsafe { WaitForSingleObject(self.0 as HANDLE, 0) == WAIT_TIMEOUT }
    }

    #[cfg(not(windows))]
    pub fn is_alive(&self) -> bool {
        false
    }

    #[cfg(windows)]
    pub fn terminate(&self, exit_code: u32) -> bool {
        use windows_sys::Win32::Foundation::HANDLE;
        use windows_sys::Win32::System::Threading::TerminateProcess;
        if self.0 == 0 {
            return false;
        }
        unsafe { TerminateProcess(self.0 as HANDLE, exit_code) != 0 }
    }

    #[cfg(not(windows))]
    pub fn terminate(&self, _exit_code: u32) -> bool {
        false
    }
}

impl Drop for OwnedProcessHandle {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.0 != 0 {
            use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
            unsafe {
                CloseHandle(self.0 as HANDLE);
            }
            self.0 = 0;
        }
    }
}

/// Serializes Win32 process-global `AttachConsole` / `FreeConsole`
/// calls shared between headless `scrcpy` screen-off keepers and headless MKV recorders.
pub static CONSOLE_CTRL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(windows)]
static CTRL_HANDLER_REFCOUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
#[cfg(windows)]
static CTRL_HANDLER_REG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(windows)]
struct CtrlBreakHandlerGuard {
    free_console_at: Option<std::time::Instant>,
}

#[cfg(windows)]
impl CtrlBreakHandlerGuard {
    fn acquire() -> Self {
        use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
        let _reg = CTRL_HANDLER_REG_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let prev = CTRL_HANDLER_REFCOUNT.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        if prev == 0 {
            unsafe {
                let _ = SetConsoleCtrlHandler(Some(ignore_ctrl_break_handler), 1);
            }
        }
        Self {
            free_console_at: None,
        }
    }

    fn mark_signaled(&mut self) {
        self.free_console_at = Some(std::time::Instant::now());
    }
}

#[cfg(windows)]
impl Drop for CtrlBreakHandlerGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
        if let Some(t) = self.free_console_at {
            // Keep ignore_ctrl_break_handler armed across CSRSS's async CTRL_BREAK_EVENT
            // delivery window so FreeConsole never races an in-flight CtrlRoutine in dtsync.exe.
            let remaining = std::time::Duration::from_millis(100).saturating_sub(t.elapsed());
            if !remaining.is_zero() {
                std::thread::sleep(remaining);
            }
        }
        let _reg = CTRL_HANDLER_REG_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let prev = CTRL_HANDLER_REFCOUNT.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
        if prev == 1 {
            unsafe {
                let _ = SetConsoleCtrlHandler(Some(ignore_ctrl_break_handler), 0);
            }
        }
    }
}

fn open_tracked_handles(pids: Vec<u32>) -> Vec<(u32, Option<OwnedProcessHandle>)> {
    pids.into_iter()
        .filter(|&p| p > 1)
        .map(|p| (p, OwnedProcessHandle::open(p)))
        .collect()
}

/// Gracefully stops a headless `--no-window` process using an already-acquired `OwnedProcessHandle`
/// when available so liveness checks and fallback `TerminateProcess` never hit a reused PID.
#[cfg(windows)]
pub fn stop_headless_process_with_handle_gracefully(
    pid: u32,
    handle: Option<OwnedProcessHandle>,
    max_wait_ms: u64,
) {
    use windows_sys::Win32::System::Console::{
        AttachConsole, FreeConsole, GenerateConsoleCtrlEvent, CTRL_BREAK_EVENT,
    };

    if pid <= 1 {
        return;
    }
    let resolved_handle = handle.or_else(|| OwnedProcessHandle::open(pid));
    let Some(ref proc_handle) = resolved_handle else {
        return;
    };
    if !proc_handle.is_alive() {
        return;
    }

    let mut ctrl_guard = CtrlBreakHandlerGuard::acquire();
    let signaled = {
        let _guard = CONSOLE_CTRL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        unsafe {
            let _ = FreeConsole();
            if AttachConsole(pid) != 0 {
                let ok = GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid) != 0;
                let _ = FreeConsole();
                ctrl_guard.mark_signaled();
                ok
            } else {
                false
            }
        }
    };

    if signaled && max_wait_ms > 0 {
        let steps = (max_wait_ms / 25).max(1);
        for _ in 0..steps {
            if !proc_handle.is_alive() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }

    if proc_handle.is_alive() {
        let _ = proc_handle.terminate(1);
    }
}

#[cfg(not(windows))]
pub fn stop_headless_process_with_handle_gracefully(
    _pid: u32,
    _handle: Option<OwnedProcessHandle>,
    _max_wait_ms: u64,
) {
}

/// Gracefully stops a headless `--no-window` process spawned with `CREATE_NEW_PROCESS_GROUP`
/// by sending `CTRL_BREAK_EVENT` strictly to its own process group ID (`pid`, never group `0`),
/// while installing a refcounted `PHANDLER_ROUTINE` + 100ms async drain window so `dtsync.exe`
/// can never self-terminate.
#[cfg(windows)]
pub fn stop_headless_process_gracefully(pid: u32, max_wait_ms: u64) {
    let handle = OwnedProcessHandle::open(pid);
    stop_headless_process_with_handle_gracefully(pid, handle, max_wait_ms);
}

#[cfg(not(windows))]
pub fn stop_headless_process_gracefully(_pid: u32, _max_wait_ms: u64) {}

pub fn spawn_stop_headless_pids_gracefully(pids: Vec<u32>, max_wait_ms: u64) {
    spawn_stop_tracked_headless_pids_gracefully(open_tracked_handles(pids), max_wait_ms);
}

pub fn spawn_stop_tracked_headless_pids_gracefully(
    targets: Vec<(u32, Option<OwnedProcessHandle>)>,
    max_wait_ms: u64,
) {
    let valid: Vec<(u32, Option<OwnedProcessHandle>)> =
        targets.into_iter().filter(|(p, _)| *p > 1).collect();
    if valid.is_empty() {
        return;
    }
    let work = move || {
        for (pid, handle) in valid {
            stop_headless_process_with_handle_gracefully(pid, handle, max_wait_ms);
        }
    };
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn_blocking(work);
    } else {
        std::thread::spawn(work);
    }
}

#[cfg(windows)]
pub fn get_total_process_read_bytes(pids: &[u32]) -> u64 {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetProcessIoCounters, OpenProcess, IO_COUNTERS, PROCESS_QUERY_INFORMATION,
    };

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
pub fn get_total_process_read_bytes(_pids: &[u32]) -> u64 {
    0
}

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
    let handle = OwnedProcessHandle::open(pid);
    terminate_tracked_pids_gracefully(vec![(pid, handle)], max_wait_ms);
}

#[cfg(not(windows))]
pub fn terminate_process_gracefully(_pid: u32, _max_wait_ms: u64) {}

#[cfg(windows)]
pub fn terminate_tracked_pids_gracefully(
    targets: Vec<(u32, Option<OwnedProcessHandle>)>,
    max_wait_ms: u64,
) {
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    let mut alive_handles: HashMap<u32, OwnedProcessHandle> = HashMap::new();
    for (pid, h_opt) in targets {
        if pid <= 1 {
            continue;
        }
        if let Some(h) = h_opt.or_else(|| OwnedProcessHandle::open(pid))
            && h.is_alive()
        {
            alive_handles.insert(pid, h);
        }
    }
    if alive_handles.is_empty() {
        return;
    }

    struct BatchCloseCtx {
        targets: std::collections::HashSet<u32>,
        posted_pids: std::collections::HashSet<u32>,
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
        targets: alive_handles.keys().copied().collect(),
        posted_pids: std::collections::HashSet::new(),
    };
    unsafe {
        EnumWindows(Some(post_close_batch), &mut ctx as *mut _ as LPARAM);
    }

    for (pid, handle) in &alive_handles {
        if !ctx.posted_pids.contains(pid) {
            let _ = handle.terminate(1);
        }
    }

    if !ctx.posted_pids.is_empty() && max_wait_ms > 0 {
        let steps = (max_wait_ms / 25).max(1);
        for _ in 0..steps {
            if ctx
                .posted_pids
                .iter()
                .all(|pid| alive_handles.get(pid).is_none_or(|h| !h.is_alive()))
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }

    for pid in ctx.posted_pids {
        if let Some(handle) = alive_handles.get(&pid)
            && handle.is_alive()
        {
            let _ = handle.terminate(1);
        }
    }
}

#[cfg(not(windows))]
pub fn terminate_tracked_pids_gracefully(
    _targets: Vec<(u32, Option<OwnedProcessHandle>)>,
    _max_wait_ms: u64,
) {
}

#[cfg(windows)]
pub fn terminate_pids_gracefully(pids: Vec<u32>, max_wait_ms: u64) {
    terminate_tracked_pids_gracefully(open_tracked_handles(pids), max_wait_ms);
}

#[cfg(not(windows))]
pub fn terminate_pids_gracefully(_pids: Vec<u32>, _max_wait_ms: u64) {}

pub fn spawn_terminate_tracked_pids_gracefully(
    targets: Vec<(u32, Option<OwnedProcessHandle>)>,
    max_wait_ms: u64,
) {
    let valid: Vec<(u32, Option<OwnedProcessHandle>)> =
        targets.into_iter().filter(|(p, _)| *p > 1).collect();
    if valid.is_empty() {
        return;
    }
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn_blocking(move || terminate_tracked_pids_gracefully(valid, max_wait_ms));
    } else {
        std::thread::spawn(move || terminate_tracked_pids_gracefully(valid, max_wait_ms));
    }
}

pub fn spawn_terminate_pids_gracefully(pids: Vec<u32>, max_wait_ms: u64) {
    spawn_terminate_tracked_pids_gracefully(open_tracked_handles(pids), max_wait_ms);
}

#[cfg(windows)]
pub fn init_job_object() -> Option<isize> {
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return None;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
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
pub fn init_job_object() -> Option<isize> {
    None
}

pub fn assign_to_job(job_handle: Option<isize>, pid: u32) {
    #[cfg(windows)]
    if let Some(h) = job_handle {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };

        unsafe {
            let proc_handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if !proc_handle.is_null() {
                if AssignProcessToJobObject(h as _, proc_handle) == 0 {
                    eprintln!("[WARN] AssignProcessToJobObject failed for PID {}", pid);
                }
                CloseHandle(proc_handle);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (job_handle, pid);
}

#[cfg(windows)]
pub fn is_pid_alive(pid: u32) -> bool {
    OwnedProcessHandle::open(pid).is_some_and(|h| h.is_alive())
}

#[cfg(not(windows))]
pub fn is_pid_alive(_pid: u32) -> bool {
    false
}

pub fn spawn_saved_window_layout_task(pid: u32, uid: u32, acc: String, ser_for_layout: String) {
    tokio::spawn(async move {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::HWND;
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, ShowWindow, SW_MAXIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER,
                SWP_SHOWWINDOW,
            };

            if let Some(found_hwnd) =
                crate::window::focus::wait_visible_hwnd_by_pid(pid, 80).await
            {
                crate::window::focus::register_tracked_window(found_hwnd, pid, false);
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
                        if let Some(p) = saved {
                            SetWindowPos(
                                h,
                                std::ptr::null_mut(),
                                p.x,
                                p.y,
                                (p.width as i32).max(400),
                                (p.height as i32).max(300),
                                SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                        ShowWindow(h, SW_MAXIMIZE);
                    } else if let Some(p) = saved {
                        ShowWindow(h, SW_RESTORE);
                        SetWindowPos(h, std::ptr::null_mut(), p.x, p.y, p.width as i32, p.height as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    }
                }
                crate::window::focus::focus_window(found_hwnd);
            }
        }
        #[cfg(not(windows))]
        let _ = (uid, acc, ser_for_layout, pid);
    });
}
