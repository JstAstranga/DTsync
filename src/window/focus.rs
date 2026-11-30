use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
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
    IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindow, ASFW_ANY, GA_ROOT,
    HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
};

#[allow(clippy::upper_case_acronyms)]
type BOOL = i32;

unsafe extern "system" fn enum_dtsync_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 { return 1; }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 { return 1; }
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
        if read > 0 {
            let title = OsString::from_wide(&buf[..read as usize]).to_string_lossy().to_string();
            if title.contains("DTSync - ")
                && !title.contains("Multi-Comptes")
                && !title.contains("Miroir")
                && lparam != 0 {
                    let list = &mut *(lparam as *mut Vec<(HWND, String)>);
                    list.push((hwnd, title));
                }
        }
        1
    }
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
    let mut windows: Vec<(HWND, String)> = Vec::new();
    unsafe { EnumWindows(Some(enum_dtsync_windows), &mut windows as *mut _ as LPARAM); }
    let mut result: Vec<(isize, String)> = windows.into_iter().map(|(h, t)| (h as isize, t)).collect();
    result.sort_by_key(|(_, title)| get_window_sort_key(title));
    result
}

pub fn is_mirror_title(title: &str) -> bool {
    title.contains("Miroir Tablette")
        || title.contains("Miroir Appareil")
        || title.contains("DTSync - Miroir")
        || title.contains("Miroir")
}

unsafe extern "system" fn enum_find_mirror(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 { return 1; }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 { return 1; }
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
        if read > 0 {
            let title = OsString::from_wide(&buf[..read as usize]).to_string_lossy().to_string();
            if is_mirror_title(&title) && lparam != 0 {
                let state = &mut *(lparam as *mut (&str, Option<HWND>));
                if state.0.is_empty() || title.contains(state.0) {
                    state.1 = Some(hwnd);
                    return 0; // stop enumeration on exact match
                }
            }
        }
        1
    }
}

pub fn get_mirror_window_hwnd_for(serial: &str) -> Option<isize> {
    let mut state: (&str, Option<HWND>) = (serial, None);
    unsafe {
        EnumWindows(Some(enum_find_mirror), &mut state as *mut _ as LPARAM);
    }
    state.1.map(|h| h as isize)
}

pub fn list_mirror_windows() -> Vec<(isize, String)> {
    unsafe extern "system" fn enum_all_mirrors(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let read = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
            if read > 0 {
                let title = OsString::from_wide(&buf[..read as usize]).to_string_lossy().to_string();
                if is_mirror_title(&title) && lparam != 0 {
                    let list = &mut *(lparam as *mut Vec<(isize, String)>);
                    list.push((hwnd as isize, title));
                }
            }
            1
        }
    }
    let mut out: Vec<(isize, String)> = Vec::new();
    unsafe {
        EnumWindows(Some(enum_all_mirrors), &mut out as *mut _ as LPARAM);
    }
    out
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

pub fn apply_background_throttling(fg_hwnd: HWND) {
    if !is_background_throttling_enabled() {
        return;
    }
    let windows = list_game_windows();
    for (hwnd_val, _) in windows {
        let h = hwnd_val as HWND;
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(h, &mut pid);
            if pid > 0 {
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

pub fn restore_all_process_priorities() {
    let windows = list_game_windows();
    for (hwnd_val, _) in windows {
        let h = hwnd_val as HWND;
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(h, &mut pid);
            if pid > 0 {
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

        if fg_thread != 0 && fg_thread != target_thread {
            AttachThreadInput(cur_thread, fg_thread, 1);
            AttachThreadInput(cur_thread, target_thread, 1);
            BringWindowToTop(h);
            SetForegroundWindow(h);
            AttachThreadInput(cur_thread, fg_thread, 0);
            AttachThreadInput(cur_thread, target_thread, 0);
        } else {
            BringWindowToTop(h);
            SetForegroundWindow(h);
        }
        SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);

        // Anti-modifier lock: release logical Ctrl/Alt (and Shift unless Shift+cycle is in progress)
        if keep_shift {
            release_ctrl_alt_modifiers();
        } else {
            release_stuck_modifiers();
        }

        if is_background_throttling_enabled() {
            apply_background_throttling(h);
        }
        sync_foreground_effects(h as isize);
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

pub fn sync_active_window_borders(fg_hwnd: isize) {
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
    for (h, title) in list_game_windows() {
        let color = if h == root_fg {
            border_colorref_for_window(&title, false)
        } else {
            DWMWA_COLOR_DEFAULT
        };
        unsafe {
            let _ = DwmSetWindowAttribute(
                h as HWND,
                DWMWA_BORDER_COLOR as u32,
                &color as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
    for (h, title) in list_mirror_windows() {
        let color = if h == root_fg {
            border_colorref_for_window(&title, true)
        } else {
            DWMWA_COLOR_DEFAULT
        };
        unsafe {
            let _ = DwmSetWindowAttribute(
                h as HWND,
                DWMWA_BORDER_COLOR as u32,
                &color as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

pub fn sync_foreground_effects(fg_hwnd: isize) {
    let root_fg = if fg_hwnd != 0 {
        unsafe {
            let r = GetAncestor(fg_hwnd as HWND, GA_ROOT);
            if !r.is_null() { r as isize } else { fg_hwnd }
        }
    } else {
        0
    };
    let prev = LAST_SYNCED_FG_HWND.swap(root_fg, Ordering::Relaxed);
    if prev == root_fg {
        return;
    }
    sync_active_window_borders(root_fg);
    super::audio::sync_game_audio_focus(root_fg);
}

pub fn poll_foreground_window_sync() {
    let fg = unsafe { GetForegroundWindow() } as isize;
    sync_foreground_effects(fg);
}

pub fn toggle_active_or_account_pip(user_id: Option<u32>, enabled: Option<bool>) -> anyhow::Result<bool> {
    let games = list_game_windows();
    let mirrors = list_mirror_windows();
    let fg = unsafe { GetForegroundWindow() } as isize;
    let target_hwnd = if let Some(uid) = user_id {
        let slot = match uid {
            0 | 1 => 1,
            2 | 10 => 2,
            3 | 13 | 999 => 3,
            4 | 150 => 4,
            other => other,
        };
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
    let pip_map = PIP_SAVED_RECTS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let pip_guard = pip_map.lock().unwrap_or_else(|p| p.into_inner());
    let mut items = Vec::new();
    for (h, title) in list_game_windows() {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h as HWND, &mut pid); }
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
    for (h, title) in list_mirror_windows() {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h as HWND, &mut pid); }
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
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible,
            SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
            GWL_EXSTYLE, HWND_TOP, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, SW_HIDE, SW_SHOWNA, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
        };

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

        // Map each user ID to its matching HWND before updating any titles
        let mut uid_to_hwnd: std::collections::HashMap<u32, HWND> = std::collections::HashMap::new();
        for &uid in order.iter() {
            let alias = aliases.get(&uid).map(|s| s.as_str()).unwrap_or("");
            if let Some(hwnd) = find_window_for_uid(uid, alias) {
                uid_to_hwnd.insert(uid, hwnd);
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
            let class_tag = classes
                .and_then(|map| map.get(&uid.to_string()))
                .map(|cid| class_display_label(cid))
                .filter(|lbl| !lbl.is_empty());
            let new_title = if let Some(c_lbl) = class_tag {
                format!("DTSync - {} · {} (F{})", alias, c_lbl, slot)
            } else {
                format!("DTSync - {} (F{})", alias, slot)
            };

            if let Some(&hwnd) = uid_to_hwnd.get(&uid) {
                let mut wide: Vec<u16> = new_title.encode_utf16().collect();
                wide.push(0);
                unsafe {
                    SetWindowTextW(hwnd, wide.as_ptr());
                }
            }
        }

        // Re-order taskbar tabs: cycle in exact slot order (Slot 1, Slot 2, Slot 3)
        // In Windows 11 Shell, stripping WS_EX_APPWINDOW and applying WS_EX_TOOLWINDOW
        // detaches the window from the Taskbar completely. Then re-applying WS_EX_APPWINDOW
        // and showing in sequence re-inserts the taskbar buttons in physical order [ F1 ] [ F2 ] [ F3 ]!
        let fg = unsafe { GetForegroundWindow() };

        struct HiddenWindowsRestoreGuard {
            entries: Vec<(HWND, isize)>,
        }
        impl Drop for HiddenWindowsRestoreGuard {
            fn drop(&mut self) {
                for &(hwnd, orig_style) in &self.entries {
                    unsafe {
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, orig_style);
                        SetWindowPos(
                            hwnd,
                            0 as _,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                        );
                        ShowWindow(hwnd, SW_SHOWNA);
                    }
                }
            }
        }

        // 1. Unregister all game windows from the taskbar (with RAII restore guard against unwinds)
        let mut hidden_guard = HiddenWindowsRestoreGuard {
            entries: Vec::with_capacity(order.len()),
        };
        for &uid in order.iter() {
            if let Some(&hwnd) = uid_to_hwnd.get(&uid) {
                unsafe {
                    let orig_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    hidden_guard.entries.push((hwnd, orig_style));
                    ShowWindow(hwnd, SW_HIDE);
                    let tool_style = (orig_style | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, tool_style);
                    SetWindowPos(hwnd, 0 as _, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                }
            }
        }

        // Short yield to allow Windows Shell message queue to process taskbar button detachment
        std::thread::sleep(std::time::Duration::from_millis(30));

        // 2. Re-register windows in exact slot order (Slot 1, Slot 2, Slot 3)
        for &uid in order.iter() {
            if let Some(&hwnd) = uid_to_hwnd.get(&uid) {
                unsafe {
                    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    let app_style = (style & !(WS_EX_TOOLWINDOW as isize)) | (WS_EX_APPWINDOW as isize);
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, app_style);
                    SetWindowPos(hwnd, 0 as _, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                    ShowWindow(hwnd, SW_SHOWNA);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        hidden_guard.entries.clear();

        // 3. Restore active foreground window so focus isn't lost
        if !fg.is_null() && unsafe { IsWindowVisible(fg) } != 0 {
            unsafe {
                SetForegroundWindow(fg);
            }
        }

        // 4. Align Z-order on desktop: apply HWND_TOP from last to first so slot 1 is top
        for &uid in order.iter().rev() {
            if let Some(&hwnd) = uid_to_hwnd.get(&uid) {
                unsafe {
                    SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub fn update_game_window_titles_order(
    _order: &[u32],
    _aliases: &std::collections::HashMap<u32, String>,
    _pids: Option<&std::collections::HashMap<u32, u32>>,
) {}
