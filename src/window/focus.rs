use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, SetPriorityClass,
    BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_KEYUP, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetAncestor, GetForegroundWindow,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindow, ASFW_ANY, GA_ROOT,
    HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
};

#[cfg(windows)]
pub async fn wait_visible_hwnd_by_pid(pid: u32, max_attempts: usize) -> Option<isize> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{OpenProcess, GetExitCodeProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindow, GW_OWNER};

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

    fn pid_alive(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut code = 0u32;
            let ok = GetExitCodeProcess(handle, &mut code) != 0;
            CloseHandle(handle);
            ok && code == 259 // STILL_ACTIVE
        }
    }

    for _ in 0..max_attempts {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        if !pid_alive(pid) {
            return None;
        }
        let mut data = (pid, 0isize);
        unsafe {
            EnumWindows(Some(enum_by_pid), &mut data as *mut _ as LPARAM);
        }
        if data.1 != 0 {
            return Some(data.1);
        }
    }
    None
}

#[cfg(not(windows))]
pub async fn wait_visible_hwnd_by_pid(_pid: u32, _max_attempts: usize) -> Option<isize> {
    None
}

#[allow(clippy::upper_case_acronyms)]
type BOOL = i32;

#[derive(Clone, Debug)]
struct TrackedWindowEntry {
    title: String,
    is_mirror: bool,
    pid: u32,
}

static WINDOW_REGISTRY: OnceLock<Mutex<HashMap<isize, TrackedWindowEntry>>> = OnceLock::new();
static REGISTRY_DIRTY: AtomicBool = AtomicBool::new(true);

fn window_registry() -> &'static Mutex<HashMap<isize, TrackedWindowEntry>> {
    WINDOW_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn mark_window_registry_dirty() {
    REGISTRY_DIRTY.store(true, Ordering::Release);
}

#[cfg(windows)]
fn read_window_title_stack(hwnd: HWND) -> Option<String> {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return None;
        }
        let mut stack_buf = [0u16; 256];
        let read = GetWindowTextW(hwnd, stack_buf.as_mut_ptr(), stack_buf.len() as i32);
        if read <= 0 {
            return None;
        }
        if (read as usize) >= stack_buf.len() - 1 {
            let full_len = GetWindowTextLengthW(hwnd);
            if full_len > read {
                let mut heap_buf = vec![0u16; (full_len + 1) as usize];
                let full_read = GetWindowTextW(hwnd, heap_buf.as_mut_ptr(), full_len + 1);
                if full_read > 0 {
                    return Some(String::from_utf16_lossy(&heap_buf[..full_read as usize]));
                }
            }
        }
        Some(String::from_utf16_lossy(&stack_buf[..read as usize]))
    }
}

pub fn register_tracked_window(hwnd: isize, pid: u32, is_mirror: bool) {
    if hwnd == 0 {
        return;
    }
    #[cfg(windows)]
    {
        let title = read_window_title_stack(hwnd as HWND).unwrap_or_default();
        if title.is_empty() {
            mark_window_registry_dirty();
            return;
        }
        let mut reg = window_registry().lock().unwrap_or_else(|p| p.into_inner());
        reg.insert(
            hwnd,
            TrackedWindowEntry {
                title,
                is_mirror,
                pid,
            },
        );
        super::audio::invalidate_audio_focus_cache();
    }
    #[cfg(not(windows))]
    let _ = (pid, is_mirror);
}

pub fn unregister_tracked_hwnd(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    if let Some(reg) = WINDOW_REGISTRY.get() {
        reg.lock().unwrap_or_else(|p| p.into_inner()).remove(&hwnd);
    }
    if let Some(pip) = PIP_SAVED_RECTS.get() {
        pip.lock().unwrap_or_else(|p| p.into_inner()).remove(&hwnd);
    }
}

pub fn is_tracked_hwnd(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    WINDOW_REGISTRY
        .get()
        .and_then(|reg| reg.try_lock().ok().map(|g| g.contains_key(&hwnd)))
        .unwrap_or(false)
}

unsafe extern "system" fn enum_all_dtsync_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || lparam == 0 {
            return 1;
        }
        let mut stack_buf = [0u16; 256];
        let read = GetWindowTextW(hwnd, stack_buf.as_mut_ptr(), stack_buf.len() as i32);
        if read <= 0 {
            return 1;
        }
        // Quick UTF-16 ASCII pre-check for "DTSync" ('D','T','S') or "Miroir" ('M','i','r') avoids String alloc for unrelated desktop windows
        let slice = &stack_buf[..read as usize];
        let maybe_ours = slice.windows(3).any(|w| {
            (w[0] == b'D' as u16 && w[1] == b'T' as u16 && w[2] == b'S' as u16)
                || (w[0] == b'M' as u16 && w[1] == b'i' as u16 && w[2] == b'r' as u16)
        });
        if !maybe_ours {
            return 1;
        }
        let title = String::from_utf16_lossy(slice);
        let is_mirror = is_mirror_title(&title);
        let is_game = !is_mirror && title.contains("DTSync - ") && !title.contains("Multi-Comptes");
        if is_game || is_mirror {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let list = &mut *(lparam as *mut Vec<(isize, TrackedWindowEntry)>);
            list.push((
                hwnd as isize,
                TrackedWindowEntry {
                    title,
                    is_mirror,
                    pid,
                },
            ));
        }
        1
    }
}

pub type WindowSnapshotList = Vec<(isize, String, u32)>;

pub fn snapshot_windows() -> (WindowSnapshotList, WindowSnapshotList) {
    let mut games: WindowSnapshotList = Vec::new();
    let mut mirrors: WindowSnapshotList = Vec::new();

    if !REGISTRY_DIRTY.swap(false, Ordering::AcqRel) {
        let mut reg = window_registry().lock().unwrap_or_else(|p| p.into_inner());
        reg.retain(|&h, entry| {
            let hwnd = h as HWND;
            if unsafe { IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 } {
                return false;
            }
            if let Some(fresh_title) = read_window_title_stack(hwnd) {
                entry.title = fresh_title;
            }
            true
        });
        if !reg.is_empty() {
            for (&h, entry) in reg.iter() {
                if entry.is_mirror {
                    mirrors.push((h, entry.title.clone(), entry.pid));
                } else {
                    games.push((h, entry.title.clone(), entry.pid));
                }
            }
            games.sort_by_key(|(_, title, _)| get_window_sort_key(title));
            return (games, mirrors);
        }
    }

    let mut discovered: Vec<(isize, TrackedWindowEntry)> = Vec::new();
    unsafe {
        EnumWindows(
            Some(enum_all_dtsync_windows),
            &mut discovered as *mut _ as LPARAM,
        );
    }
    {
        let mut reg = window_registry().lock().unwrap_or_else(|p| p.into_inner());
        reg.clear();
        for (h, entry) in &discovered {
            reg.insert(*h, entry.clone());
        }
    }
    for (h, entry) in discovered {
        if entry.is_mirror {
            mirrors.push((h, entry.title, entry.pid));
        } else {
            games.push((h, entry.title, entry.pid));
        }
    }
    games.sort_by_key(|(_, title, _)| get_window_sort_key(title));
    (games, mirrors)
}

pub fn get_window_sort_key(title: &str) -> (u32, String) {
    if let Some(pos) = title.find("(F") {
        let digits: String = title[pos + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(num) = digits.parse::<u32>() {
            return (num, title.to_string());
        }
    }
    let slot = if title.contains("Principal") || title.contains("Compte 1") {
        1
    } else if title.contains("Compte 2") || title.contains("Clone 1") || title.contains("dtsync1") {
        2
    } else if title.contains("Compte 3") || title.contains("Clone 2") || title.contains("dtsync2") {
        3
    } else if title.contains("Compte 4") || title.contains("Clone 3") || title.contains("dtsync3") {
        4
    } else if title.contains("Clone") {
        3
    } else {
        99
    };
    (slot, title.to_string())
}

pub fn find_window_for_capture(target_slot: Option<u8>) -> Option<(isize, String)> {
    let games = list_game_windows();
    if let Some(slot) = target_slot
        && slot > 0
    {
        let marker = format!("(F{})", slot);
        if let Some(found) = games.iter().find(|(_, title)| title.contains(&marker)) {
            return Some(found.clone());
        }
    }
    #[cfg(windows)]
    {
        let fg = unsafe { GetForegroundWindow() } as isize;
        if let Some(found) = games.iter().find(|(h, _)| *h == fg) {
            return Some(found.clone());
        }
    }
    if let Some(first_game) = games.into_iter().next() {
        return Some(first_game);
    }
    get_mirror_window_hwnd().map(|h| (h, "Miroir Appareil".to_string()))
}

pub fn list_game_windows() -> Vec<(isize, String)> {
    let (games, _) = snapshot_windows();
    games.into_iter().map(|(h, title, _)| (h, title)).collect()
}

pub fn is_mirror_title(title: &str) -> bool {
    title.contains("Miroir Tablette")
        || title.contains("Miroir Appareil")
        || title.contains("DTSync - Miroir")
        || title.contains("Miroir")
}

pub fn get_mirror_window_hwnd_for(serial: &str) -> Option<isize> {
    let (_, mirrors) = snapshot_windows();
    mirrors
        .into_iter()
        .find(|(_, title, _)| serial.is_empty() || title.contains(serial))
        .map(|(h, _, _)| h)
}

pub fn list_mirror_windows() -> Vec<(isize, String)> {
    let (_, mirrors) = snapshot_windows();
    mirrors.into_iter().map(|(h, title, _)| (h, title)).collect()
}

pub fn get_mirror_window_hwnd() -> Option<isize> {
    get_mirror_window_hwnd_for("")
}

pub fn send_alt_o_to_mirror_for(serial: &str) -> bool {
    if let Some(hwnd) = get_mirror_window_hwnd_for(serial) {
        focus_window(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(60));
        unsafe {
            keybd_event(VK_MENU as u8, 0, 0, 0);
            keybd_event(b'O', 0, 0, 0);
            keybd_event(b'O', 0, KEYEVENTF_KEYUP, 0);
            keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        release_stuck_modifiers();
        true
    } else {
        false
    }
}

pub fn send_alt_o_to_mirror() -> bool {
    send_alt_o_to_mirror_for("")
}

static MIRROR_PIDS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<u32>>> =
    std::sync::OnceLock::new();

pub fn register_mirror_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    MIRROR_PIDS
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(pid);
}

pub fn unregister_mirror_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    if let Some(set) = MIRROR_PIDS.get() {
        set.lock().unwrap_or_else(|p| p.into_inner()).remove(&pid);
    }
}

pub fn is_registered_mirror_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    MIRROR_PIDS
        .get()
        .and_then(|s| s.try_lock().ok().map(|guard| guard.contains(&pid)))
        .unwrap_or(false)
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_mirror_window(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        let root = GetAncestor(hwnd, GA_ROOT);
        let target = if !root.is_null() { root } else { hwnd };
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(target, &mut pid);
        is_registered_mirror_pid(pid)
    }
}

/// Fast root-window check used by `WH_MOUSE_LL` passive hover-focus: returns `true`
/// only for visible scrcpy game windows, excluding mirror and dashboard windows.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_registered_game_hwnd(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        let root = GetAncestor(hwnd, GA_ROOT);
        let target = if !root.is_null() { root } else { hwnd };
        let main_hwnd = MAIN_WINDOW_HWND.load(Ordering::Relaxed);
        if main_hwnd != 0 && target as isize == main_hwnd {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(target, &mut pid);
        pid != 0
            && !is_registered_mirror_pid(pid)
            && crate::window::placement::is_registered_game_pid(pid)
    }
}

static MAIN_WINDOW_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn set_main_window_hwnd(hwnd: isize) {
    MAIN_WINDOW_HWND.store(hwnd, Ordering::Relaxed);
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_dtsync_window(hwnd: HWND) -> bool {
    if hwnd.is_null() { return false; }
    unsafe {
        let root = GetAncestor(hwnd, GA_ROOT);
        let target = if !root.is_null() { root } else { hwnd };
        let main_hwnd = MAIN_WINDOW_HWND.load(Ordering::Relaxed);
        if main_hwnd != 0 && target as isize == main_hwnd {
            return true;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(target, &mut pid);
        pid != 0
            && (pid == std::process::id()
                || crate::window::placement::is_registered_game_pid(pid)
                || is_registered_mirror_pid(pid))
    }
}

pub fn is_game_or_dashboard_active() -> bool {
    unsafe { is_dtsync_window(GetForegroundWindow()) }
}

pub fn release_stuck_modifiers() {
    unsafe {
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_SHIFT as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

pub fn send_paste_to_foreground() {
    unsafe {
        keybd_event(VK_CONTROL as u8, 0, 0, 0);
        keybd_event(b'V', 0, 0, 0);
        keybd_event(b'V', 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

static BACKGROUND_THROTTLING_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_background_throttling(enabled: bool) {
    BACKGROUND_THROTTLING_ENABLED.store(enabled, Ordering::Relaxed);
    if enabled {
        let fg = unsafe { GetForegroundWindow() };
        apply_background_throttling(fg);
    } else {
        restore_all_process_priorities();
    }
}

pub fn is_background_throttling_enabled() -> bool {
    BACKGROUND_THROTTLING_ENABLED.load(Ordering::Relaxed)
}

pub fn apply_background_throttling_from_list(fg_hwnd: HWND, games: &[(isize, String, u32)]) {
    if !is_background_throttling_enabled() {
        return;
    }
    for &(hwnd_val, _, pid) in games {
        let h = hwnd_val as HWND;
        if pid > 0 {
            unsafe {
                let proc_handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
                if !proc_handle.is_null() {
                    let priority = if h == fg_hwnd {
                        NORMAL_PRIORITY_CLASS
                    } else {
                        BELOW_NORMAL_PRIORITY_CLASS
                    };
                    SetPriorityClass(proc_handle, priority);
                    CloseHandle(proc_handle);
                }
            }
        }
    }
}

pub fn apply_background_throttling(fg_hwnd: HWND) {
    if !is_background_throttling_enabled() {
        return;
    }
    let (games, _) = snapshot_windows();
    apply_background_throttling_from_list(fg_hwnd, &games);
}

pub fn restore_all_process_priorities() {
    let (games, _) = snapshot_windows();
    for &(_, _, pid) in &games {
        if pid > 0 {
            unsafe {
                let proc_handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
                if !proc_handle.is_null() {
                    SetPriorityClass(proc_handle, NORMAL_PRIORITY_CLASS);
                    CloseHandle(proc_handle);
                }
            }
        }
    }
}

pub fn focus_window(hwnd: isize) {
    focus_window_internal(hwnd, false);
}

fn release_ctrl_alt_modifiers() {
    unsafe {
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

fn focus_window_internal(hwnd: isize, keep_shift: bool) {
    unsafe {
        let h = hwnd as HWND;
        if h.is_null() || IsWindowVisible(h) == 0 { return; }
        if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } else { ShowWindow(h, SW_SHOW); }

        let fg = GetForegroundWindow();
        let fg_thread = if !fg.is_null() { GetWindowThreadProcessId(fg, std::ptr::null_mut()) } else { 0 };
        let cur_thread = GetCurrentThreadId();
        let target_thread = GetWindowThreadProcessId(h, std::ptr::null_mut());

        // Never inject VK_MENU (Alt) during focus switches: Shift+cycle would otherwise synthesize Alt+Shift
        // and switch the Windows keyboard layout mid-combat.
        let _ = AllowSetForegroundWindow(ASFW_ANY);

        let attach_fg = fg_thread != 0 && fg_thread != cur_thread;
        let attach_target = target_thread != 0 && target_thread != cur_thread && target_thread != fg_thread;
        if attach_fg {
            AttachThreadInput(cur_thread, fg_thread, 1);
        }
        if attach_target {
            AttachThreadInput(cur_thread, target_thread, 1);
        }
        BringWindowToTop(h);
        SetForegroundWindow(h);
        if attach_target {
            AttachThreadInput(cur_thread, target_thread, 0);
        }
        if attach_fg {
            AttachThreadInput(cur_thread, fg_thread, 0);
        }
        SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);

        // Anti-modifier lock: release logical Ctrl/Alt (and Shift unless Shift+cycle is in progress)
        if keep_shift {
            release_ctrl_alt_modifiers();
        } else {
            release_stuck_modifiers();
        }

        sync_foreground_effects_force(h as isize);
    }
}

static WIN11_COLORED_BORDERS_ENABLED: AtomicBool = AtomicBool::new(true);
static LAST_SYNCED_FG_HWND: AtomicIsize = AtomicIsize::new(-1);
type PipSavedRectMap =
    std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<isize, (i32, i32, i32, i32)>>>;
static PIP_SAVED_RECTS: PipSavedRectMap = std::sync::OnceLock::new();

pub fn set_win11_colored_borders(enabled: bool) {
    WIN11_COLORED_BORDERS_ENABLED.store(enabled, Ordering::Relaxed);
    LAST_SYNCED_FG_HWND.store(-1, Ordering::Relaxed);
    if !enabled {
        let mut all = list_game_windows();
        all.extend(list_mirror_windows());
        for (h, _) in all {
            unsafe {
                let def_color = DWMWA_COLOR_DEFAULT;
                let _ = DwmSetWindowAttribute(
                    h as HWND,
                    DWMWA_BORDER_COLOR as u32,
                    &def_color as *const u32 as *const core::ffi::c_void,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    } else {
        let fg = unsafe { GetForegroundWindow() } as isize;
        sync_active_window_borders(fg);
    }
}

fn border_colorref_for_window(title: &str, is_mirror: bool) -> u32 {
    if is_mirror {
        // Cyan (#22D3EE -> COLORREF 0x00BBGGRR)
        return 0x00EE_D322;
    }
    let (slot, _) = get_window_sort_key(title);
    match slot {
        1 => 0x0024_BFFF, // Gold (#FFBF24)
        2 => 0x0081_B910, // Emerald (#10B981)
        3 => 0x00F6_823B, // Blue (#3B82F6)
        4 => 0x00F6_5C8B, // Violet (#8B5CF6)
        5 => 0x005E_3FF4, // Rose (#F43F5E)
        _ => 0x0024_BFFF,
    }
}

pub fn sync_active_window_borders_from_lists(
    fg_hwnd: isize,
    games: &[(isize, String, u32)],
    mirrors: &[(isize, String, u32)],
) {
    if !WIN11_COLORED_BORDERS_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let root_fg = if fg_hwnd != 0 {
        unsafe {
            let r = GetAncestor(fg_hwnd as HWND, GA_ROOT);
            if !r.is_null() { r as isize } else { fg_hwnd }
        }
    } else {
        0
    };
    for (h, title, _) in games {
        let color = if *h == root_fg {
            border_colorref_for_window(title, false)
        } else {
            DWMWA_COLOR_DEFAULT
        };
        unsafe {
            let _ = DwmSetWindowAttribute(
                *h as HWND,
                DWMWA_BORDER_COLOR as u32,
                &color as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
    for (h, title, _) in mirrors {
        let color = if *h == root_fg {
            border_colorref_for_window(title, true)
        } else {
            DWMWA_COLOR_DEFAULT
        };
        unsafe {
            let _ = DwmSetWindowAttribute(
                *h as HWND,
                DWMWA_BORDER_COLOR as u32,
                &color as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

pub fn sync_active_window_borders(fg_hwnd: isize) {
    if !WIN11_COLORED_BORDERS_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let (games, mirrors) = snapshot_windows();
    sync_active_window_borders_from_lists(fg_hwnd, &games, &mirrors);
}

fn sync_foreground_effects_inner(fg_hwnd: isize, force: bool) {
    let root_fg = if fg_hwnd != 0 {
        unsafe {
            let r = GetAncestor(fg_hwnd as HWND, GA_ROOT);
            if !r.is_null() { r as isize } else { fg_hwnd }
        }
    } else {
        0
    };
    let prev = LAST_SYNCED_FG_HWND.swap(root_fg, Ordering::Relaxed);
    if !force && prev == root_fg {
        return;
    }
    let (games, mirrors) = snapshot_windows();
    if is_background_throttling_enabled() {
        apply_background_throttling_from_list(root_fg as HWND, &games);
    }
    sync_active_window_borders_from_lists(root_fg, &games, &mirrors);
    super::audio::sync_game_audio_focus_with_windows(root_fg, &games, &mirrors);
}

pub fn sync_foreground_effects_force(fg_hwnd: isize) {
    sync_foreground_effects_inner(fg_hwnd, true);
}

pub fn sync_foreground_effects(fg_hwnd: isize) {
    sync_foreground_effects_inner(fg_hwnd, false);
}

pub fn poll_foreground_window_sync() {
    let fg = unsafe { GetForegroundWindow() } as isize;
    sync_foreground_effects(fg);
}

pub fn clear_all_pip_states() {
    if let Some(map) = PIP_SAVED_RECTS.get() {
        map.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }
}

pub fn toggle_active_or_account_pip(user_id: Option<u32>, enabled: Option<bool>) -> anyhow::Result<bool> {
    toggle_active_or_account_pip_with_slot(user_id, None, enabled)
}

pub fn toggle_active_or_account_pip_with_slot(
    user_id: Option<u32>,
    slot_override: Option<u32>,
    enabled: Option<bool>,
) -> anyhow::Result<bool> {
    let games = list_game_windows();
    let mirrors = list_mirror_windows();
    let fg = unsafe { GetForegroundWindow() } as isize;
    let target_hwnd = if let Some(uid) = user_id {
        let slot = slot_override.unwrap_or(match uid {
            0 | 1 => 1,
            2 | 10 => 2,
            3 | 13 | 999 => 3,
            4 | 150 => 4,
            other => other,
        });
        let tag = format!("(F{})", slot);
        games
            .iter()
            .find(|(_, t)| t.contains(&tag))
            .map(|(h, _)| *h)
            .ok_or_else(|| anyhow::anyhow!("Aucune fenêtre active trouvée pour ce compte."))?
    } else {
        games
            .iter()
            .chain(mirrors.iter())
            .find(|(h, _)| *h == fg)
            .or_else(|| games.first())
            .or_else(|| mirrors.first())
            .map(|(h, _)| *h)
            .ok_or_else(|| anyhow::anyhow!("Aucune fenêtre Miroir ou jeu ouverte : lancez d'abord le Miroir ou un compte."))?
    };

    let map = PIP_SAVED_RECTS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|p| p.into_inner());
    let currently_pip = guard.contains_key(&target_hwnd);
    let target_enable = enabled.unwrap_or(!currently_pip);
    let h = target_hwnd as HWND;

    if target_enable {
        if !currently_pip {
            let mut rect = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::RECT>() };
            if unsafe { GetWindowRect(h, &mut rect) } != 0 {
                let w = (rect.right - rect.left).max(320);
                let ht = (rect.bottom - rect.top).max(200);
                guard.insert(target_hwnd, (rect.left, rect.top, w, ht));
            }
        }
        let (wx, wy, ww, wh) = super::placement::get_work_area_for_hwnd(h);
        let pip_w = 480.min(ww as i32 - 32).max(320);
        let pip_h = 270.min(wh as i32 - 32).max(180);
        let pip_x = wx + ww as i32 - pip_w - 16;
        let pip_y = wy + wh as i32 - pip_h - 16;
        unsafe {
            SetWindowPos(h, HWND_TOPMOST, pip_x, pip_y, pip_w, pip_h, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        }
        Ok(true)
    } else {
        let saved = guard.remove(&target_hwnd);
        unsafe {
            if let Some((sx, sy, sw, sh)) = saved {
                SetWindowPos(h, HWND_NOTOPMOST, sx, sy, sw, sh, SWP_SHOWWINDOW | SWP_NOACTIVATE);
            } else {
                SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        Ok(false)
    }
}

pub fn list_active_game_windows_json() -> String {
    let fg = unsafe { GetForegroundWindow() } as isize;
    let (games, mirrors) = snapshot_windows();
    let pip_map = PIP_SAVED_RECTS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut pip_guard = pip_map.lock().unwrap_or_else(|p| p.into_inner());
    pip_guard.retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });
    let mut items = Vec::with_capacity(games.len() + mirrors.len());
    for (h, title, pid) in games {
        let (slot, _) = get_window_sort_key(&title);
        items.push(serde_json::json!({
            "hwnd": h,
            "title": title,
            "slot": slot,
            "is_mirror": false,
            "pid": pid,
            "is_foreground": h == fg,
            "is_pip": pip_guard.contains_key(&h),
        }));
    }
    for (h, title, pid) in mirrors {
        items.push(serde_json::json!({
            "hwnd": h,
            "title": title,
            "slot": 0,
            "is_mirror": true,
            "pid": pid,
            "is_foreground": h == fg,
            "is_pip": pip_guard.contains_key(&h),
        }));
    }
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
}

fn cycle_window(forward: bool, keep_shift: bool) {
    let windows = list_game_windows();
    if windows.is_empty() { return; }
    let fg = unsafe { GetForegroundWindow() };
    let root_fg = if !fg.is_null() { unsafe { let r = GetAncestor(fg, GA_ROOT); if !r.is_null() { r } else { fg } } } else { std::ptr::null_mut() };
    let cur_pos = windows.iter().position(|(h, _)| *h == root_fg as isize);
    let next_idx = match (cur_pos, forward) {
        (Some(pos), true) => (pos + 1) % windows.len(),
        (Some(pos), false) => if pos == 0 { windows.len() - 1 } else { pos - 1 },
        (None, true) => 0,
        (None, false) => windows.len() - 1,
    };
    focus_window_internal(windows[next_idx].0, keep_shift);
}

pub fn cycle_next() { cycle_window(true, false); }
pub fn cycle_prev() { cycle_window(false, false); }
pub fn cycle_prev_keep_shift() { cycle_window(false, true); }

pub fn focus_account(user_id: u32) {
    let windows = list_game_windows();
    if windows.is_empty() { return; }
    let (slot, f_tag) = match user_id {
        0 | 1 => (1, "(F1)"),
        10 | 2 => (2, "(F2)"),
        13 | 3 => (3, "(F3)"),
        4 => (4, "(F4)"),
        5 => (5, "(F5)"),
        6 => (6, "(F6)"),
        7 => (7, "(F7)"),
        8 => (8, "(F8)"),
        other => (other, ""),
    };
    if !f_tag.is_empty() && let Some((hwnd, _)) = windows.iter().find(|(_, t)| t.contains(f_tag)) {
        focus_window(*hwnd);
        return;
    }
    let is_role = |t: &str| match slot {
        1 => t.contains("Principal") || t.contains("User 0") || t.contains("Ctrl+1") || t.contains("(F1)"),
        2 => t.contains("Clone 1") || t.contains("dtsync1") || t.contains("User 2") || t.contains("Ctrl+2") || t.contains("(F2)"),
        3 => t.contains("Clone 2") || t.contains("dtsync2") || t.contains("User 3") || t.contains("User 13") || t.contains("Ctrl+3") || t.contains("(F3)") || t.contains("Clone"),
        4 => t.contains("Clone 3") || t.contains("dtsync3") || t.contains("User 4") || t.contains("Ctrl+4") || t.contains("(F4)"),
        _ => t.contains(&format!("User {}", slot)) || t.contains(&format!("(F{})", slot)),
    };
    if let Some((hwnd, _)) = windows.iter().find(|(_, t)| is_role(t)) {
        focus_window(*hwnd);
        return;
    }
    let idx = if slot > 0 { (slot - 1) as usize } else { 0 };
    if let Some((hwnd, _)) = windows.get(idx) { focus_window(*hwnd); }
}

pub fn update_game_window_titles_order(
    order: &[u32],
    aliases: &std::collections::HashMap<u32, String>,
    pids: Option<&std::collections::HashMap<u32, u32>>,
) {
    update_game_window_titles_order_with_classes(order, aliases, pids, None);
}

pub fn class_display_label(class_id: &str) -> &'static str {
    match class_id {
        "iop" => "Iop",
        "cra" => "Crâ",
        "eni" => "Eniripsa",
        "panda" => "Pandawa",
        "feca" => "Féca",
        "sacri" => "Sacrieur",
        "enu" => "Enutrof",
        "sram" => "Sram",
        "xel" => "Xélor",
        "eca" => "Ecaflip",
        "osa" => "Osamodas",
        "sadi" => "Sadida",
        "zob" => "Zobal",
        "roub" => "Roublard",
        "steam" => "Steamer",
        _ => "",
    }
}

pub fn update_game_window_titles_order_with_classes(
    order: &[u32],
    aliases: &std::collections::HashMap<u32, String>,
    pids: Option<&std::collections::HashMap<u32, u32>>,
    classes: Option<&std::collections::HashMap<String, String>>,
) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, SetWindowTextW};

        let windows = list_game_windows();
        if windows.is_empty() {
            return;
        }

        // Helper to find matching window HWND for a given uid
        let find_window_for_uid = |uid: u32, alias_name: &str| -> Option<HWND> {
            let target_pid = pids.and_then(|m| m.get(&uid).copied());
            windows.iter().find_map(|(h, t)| {
                let hwnd = *h as HWND;
                if let Some(expected_pid) = target_pid {
                    let mut proc_id = 0u32;
                    unsafe { GetWindowThreadProcessId(hwnd, &mut proc_id); }
                    if proc_id != 0 && proc_id == expected_pid {
                        return Some(hwnd);
                    }
                }
                let matches_name = (!alias_name.is_empty() && t.contains(alias_name))
                    || match uid {
                        0 => t.contains("Principal") || t.contains("User 0") || t.contains("Ctrl+1") || t.contains("(F1)"),
                        2 => t.contains("Clone 1") || t.contains("dtsync1") || t.contains("User 2") || t.contains("Ctrl+2") || t.contains("(F2)"),
                        3 => t.contains("Clone 2") || t.contains("dtsync2") || t.contains("User 3") || t.contains("User 13") || t.contains("Ctrl+3") || t.contains("(F3)") || t.contains("Clone ("),
                        4 => t.contains("Clone 3") || t.contains("dtsync3") || t.contains("User 4") || t.contains("Ctrl+4") || t.contains("(F4)"),
                        10 => t.contains("Clone 1") || t.contains("User 10") || t.contains("(F2)"),
                        13 => t.contains("Clone 2") || t.contains("Clone (") || t.contains("User 13") || t.contains("(F3)"),
                        other => t.contains(&format!("User {}", other)),
                    };
                if matches_name {
                    Some(hwnd)
                } else {
                    None
                }
            })
        };

        // Map each user ID to its matching HWND and PID before updating any titles
        let mut uid_to_hwnd: std::collections::HashMap<u32, (HWND, u32)> = std::collections::HashMap::new();
        for &uid in order.iter() {
            let alias = aliases.get(&uid).map(|s| s.as_str()).unwrap_or("");
            if let Some(hwnd) = find_window_for_uid(uid, alias) {
                let mut proc_id = 0u32;
                unsafe { GetWindowThreadProcessId(hwnd, &mut proc_id); }
                uid_to_hwnd.insert(uid, (hwnd, proc_id));
            }
        }

        // Update titles with new slot indices (F1, F2, F3)
        for (idx, &uid) in order.iter().enumerate() {
            let slot = (idx + 1) as u8;
            let alias = aliases.get(&uid).cloned().unwrap_or_else(|| match uid {
                0 => "Principal".to_string(),
                2 => "Clone 1".to_string(),
                3 => "Clone 2".to_string(),
                4 => "Clone 3".to_string(),
                10 => "Clone 1".to_string(),
                13 => "Clone 2".to_string(),
                other => format!("User {}", other),
            });
            let scoped_serial = uid_to_hwnd
                .get(&uid)
                .and_then(|&(_, proc_id)| super::placement::lookup_pid_user(proc_id))
                .map(|(ser, _)| ser);
            let class_tag = classes
                .and_then(|map| {
                    scoped_serial
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .and_then(|ser| map.get(&format!("{}:{}", ser, uid)))
                        .or_else(|| map.get(&uid.to_string()))
                })
                .map(|cid| class_display_label(cid))
                .filter(|lbl| !lbl.is_empty());
            let new_title = if let Some(c_lbl) = class_tag {
                format!("DTSync - {} · {} (F{})", alias, c_lbl, slot)
            } else {
                format!("DTSync - {} (F{})", alias, slot)
            };

            if let Some(&(hwnd, _)) = uid_to_hwnd.get(&uid) {
                let mut wide: Vec<u16> = new_title.encode_utf16().collect();
                wide.push(0);
                unsafe {
                    SetWindowTextW(hwnd, wide.as_ptr());
                }
                if let Some(reg) = WINDOW_REGISTRY.get()
                    && let Ok(mut g) = reg.lock()
                    && let Some(entry) = g.get_mut(&(hwnd as isize))
                {
                    entry.title = new_title;
                }
            }
        }

        let ordered_hwnds: Vec<isize> = order
            .iter()
            .filter_map(|uid| uid_to_hwnd.get(uid).map(|&(h, _)| h as isize))
            .collect();
        if ordered_hwnds.len() > 1 {
            enqueue_taskbar_reorder(ordered_hwnds);
        }
    }
}

#[cfg(windows)]
fn enqueue_taskbar_reorder(ordered_hwnds: Vec<isize>) {
    use std::sync::mpsc::{self, SyncSender};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, IsWindow, IsWindowVisible, SetForegroundWindow,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOP, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNA,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    static REORDER_TX: OnceLock<SyncSender<Vec<isize>>> = OnceLock::new();
    let tx = REORDER_TX.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel::<Vec<isize>>(4);
        let _ = std::thread::Builder::new()
            .name("dtsync-taskbar-reorder".to_string())
            .spawn(move || {
                while let Ok(mut batch) = receiver.recv() {
                    while let Ok(newer) = receiver.try_recv() {
                        batch = newer;
                    }
                    let fg = unsafe { GetForegroundWindow() };

                    struct HiddenWindowsRestoreGuard {
                        entries: Vec<(HWND, isize)>,
                    }
                    impl Drop for HiddenWindowsRestoreGuard {
                        fn drop(&mut self) {
                            for &(hwnd, orig_style) in &self.entries {
                                unsafe {
                                    if IsWindow(hwnd) == 0 {
                                        continue;
                                    }
                                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, orig_style);
                                    SetWindowPos(
                                        hwnd,
                                        0 as _,
                                        0,
                                        0,
                                        0,
                                        0,
                                        SWP_NOMOVE
                                            | SWP_NOSIZE
                                            | SWP_NOZORDER
                                            | SWP_NOACTIVATE
                                            | SWP_FRAMECHANGED,
                                    );
                                    ShowWindow(hwnd, SW_SHOWNA);
                                }
                            }
                        }
                    }

                    let mut hidden_guard = HiddenWindowsRestoreGuard {
                        entries: Vec::with_capacity(batch.len()),
                    };
                    for &h_val in &batch {
                        let hwnd = h_val as HWND;
                        if unsafe { IsWindow(hwnd) == 0 } {
                            continue;
                        }
                        unsafe {
                            let orig_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                            hidden_guard.entries.push((hwnd, orig_style));
                            ShowWindow(hwnd, SW_HIDE);
                            let tool_style = (orig_style | WS_EX_TOOLWINDOW as isize)
                                & !(WS_EX_APPWINDOW as isize);
                            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, tool_style);
                            SetWindowPos(
                                hwnd,
                                0 as _,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE
                                    | SWP_NOSIZE
                                    | SWP_NOZORDER
                                    | SWP_NOACTIVATE
                                    | SWP_FRAMECHANGED,
                            );
                        }
                    }

                    std::thread::sleep(std::time::Duration::from_millis(30));

                    for &h_val in &batch {
                        let hwnd = h_val as HWND;
                        if unsafe { IsWindow(hwnd) == 0 } {
                            continue;
                        }
                        unsafe {
                            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                            let app_style = (style & !(WS_EX_TOOLWINDOW as isize))
                                | (WS_EX_APPWINDOW as isize);
                            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, app_style);
                            SetWindowPos(
                                hwnd,
                                0 as _,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE
                                    | SWP_NOSIZE
                                    | SWP_NOZORDER
                                    | SWP_NOACTIVATE
                                    | SWP_FRAMECHANGED,
                            );
                            ShowWindow(hwnd, SW_SHOWNA);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    hidden_guard.entries.clear();

                    if !fg.is_null() && unsafe { IsWindowVisible(fg) } != 0 {
                        unsafe {
                            SetForegroundWindow(fg);
                        }
                    }

                    for &h_val in batch.iter().rev() {
                        let hwnd = h_val as HWND;
                        if unsafe { IsWindow(hwnd) == 0 } {
                            continue;
                        }
                        unsafe {
                            SetWindowPos(
                                hwnd,
                                HWND_TOP,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                        }
                    }
                }
            });
        sender
    });
    let _ = tx.try_send(ordered_hwnds);
}

#[cfg(not(windows))]
pub fn update_game_window_titles_order(
    _order: &[u32],
    _aliases: &std::collections::HashMap<u32, String>,
    _pids: Option<&std::collections::HashMap<u32, u32>>,
) {}
