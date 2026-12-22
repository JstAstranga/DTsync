use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, SetPriorityClass,
    BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_KEYUP, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, GetAncestor, GetForegroundWindow, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow,
    SetWindowPos, ShowWindow, ASFW_ANY, GA_ROOT, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE,
};

use super::registry::{
    get_mirror_window_hwnd_for, get_window_sort_key, list_game_windows, list_mirror_windows,
    main_window_hwnd, snapshot_windows,
};

type PipSavedRectMap = OnceLock<Mutex<HashMap<isize, (i32, i32, i32, i32)>>>;

static BACKGROUND_THROTTLING_ENABLED: AtomicBool = AtomicBool::new(false);
static WIN11_COLORED_BORDERS_ENABLED: AtomicBool = AtomicBool::new(true);
static LAST_SYNCED_FG_HWND: AtomicIsize = AtomicIsize::new(-1);
static PIP_SAVED_RECTS: PipSavedRectMap = OnceLock::new();
static STREAMER_PRIVACY_ENABLED: AtomicBool = AtomicBool::new(false);

pub(super) fn remove_pip_saved_rect(hwnd: isize) {
    if let Some(pip) = PIP_SAVED_RECTS.get() {
        pip.lock().unwrap_or_else(|p| p.into_inner()).remove(&hwnd);
    }
}

fn root_hwnd_or_self(hwnd: isize) -> isize {
    if hwnd == 0 {
        return 0;
    }
    unsafe {
        let r = GetAncestor(hwnd as HWND, GA_ROOT);
        if !r.is_null() { r as isize } else { hwnd }
    }
}

fn set_process_priority(pid: u32, priority: u32) {
    if pid == 0 {
        return;
    }
    unsafe {
        let proc_handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if !proc_handle.is_null() {
            SetPriorityClass(proc_handle, priority);
            CloseHandle(proc_handle);
        }
    }
}

fn send_mirror_o_shortcut_for(serial: &str, with_shift: bool) -> bool {
    if let Some(hwnd) = get_mirror_window_hwnd_for(serial) {
        focus_window(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(60));
        unsafe {
            keybd_event(VK_MENU as u8, 0, 0, 0);
            if with_shift {
                keybd_event(VK_SHIFT as u8, 0, 0, 0);
            }
            keybd_event(b'O', 0, 0, 0);
            keybd_event(b'O', 0, KEYEVENTF_KEYUP, 0);
            if with_shift {
                keybd_event(VK_SHIFT as u8, 0, KEYEVENTF_KEYUP, 0);
            }
            keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        release_stuck_modifiers();
        true
    } else {
        false
    }
}

pub fn send_alt_o_to_mirror_for(serial: &str) -> bool {
    send_mirror_o_shortcut_for(serial, false)
}

pub fn send_alt_shift_o_to_mirror_for(serial: &str) -> bool {
    send_mirror_o_shortcut_for(serial, true)
}

pub fn send_alt_o_to_mirror() -> bool {
    send_alt_o_to_mirror_for("")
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
        let priority = if (hwnd_val as HWND) == fg_hwnd {
            NORMAL_PRIORITY_CLASS
        } else {
            BELOW_NORMAL_PRIORITY_CLASS
        };
        set_process_priority(pid, priority);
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
        set_process_priority(pid, NORMAL_PRIORITY_CLASS);
    }
}

pub fn focus_window(hwnd: isize) {
    focus_window_internal(hwnd, false);
}

fn focus_window_internal(hwnd: isize, _keep_shift: bool) {
    unsafe {
        let h = hwnd as HWND;
        if h.is_null() || IsWindowVisible(h) == 0 {
            return;
        }
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }

        let _ = AllowSetForegroundWindow(ASFW_ANY);
        // Fast path: attempt direct foreground switch without AttachThreadInput queue coupling
        SetForegroundWindow(h);
        if GetForegroundWindow() != h {
            let fg = GetForegroundWindow();
            let fg_thread = if !fg.is_null() {
                GetWindowThreadProcessId(fg, std::ptr::null_mut())
            } else {
                0
            };
            let cur_thread = GetCurrentThreadId();
            let target_thread = GetWindowThreadProcessId(h, std::ptr::null_mut());
            let attach_fg = fg_thread != 0 && fg_thread != cur_thread;
            let attach_target =
                target_thread != 0 && target_thread != cur_thread && target_thread != fg_thread;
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
        }

        sync_foreground_effects_force(h as isize);
    }
}

pub fn set_win11_colored_borders(enabled: bool) {
    WIN11_COLORED_BORDERS_ENABLED.store(enabled, Ordering::Relaxed);
    LAST_SYNCED_FG_HWND.store(-1, Ordering::Relaxed);
    super::super::overlay::set_border_overlay_enabled(enabled);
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

pub fn is_streamer_privacy_enabled() -> bool {
    STREAMER_PRIVACY_ENABLED.load(Ordering::Acquire)
}

/// Applies Win32 `SetWindowDisplayAffinity` (`WDA_EXCLUDEFROMCAPTURE` = 0x11) to a DTSync-owned window
/// so Discord/OBS screen-share cannot capture DTSync HUD/notes/overlays while they stay 100% visible locally.
#[cfg(windows)]
pub fn apply_capture_privacy_to_hwnd(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
    if hwnd == 0 {
        return;
    }
    const WDA_NONE: u32 = 0x0000_0000;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    let affinity = if STREAMER_PRIVACY_ENABLED.load(Ordering::Acquire) {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd as HWND, affinity);
    }
}

#[cfg(not(windows))]
pub fn apply_capture_privacy_to_hwnd(_hwnd: isize) {}

pub fn set_streamer_privacy_enabled(enabled: bool) {
    STREAMER_PRIVACY_ENABLED.store(enabled, Ordering::Release);
    apply_capture_privacy_to_hwnd(main_window_hwnd());
    super::super::overlay::refresh_overlay_privacy_affinity();
    super::super::preview_dock::refresh_preview_dock_privacy_affinity();
}

pub fn sync_active_window_borders_from_lists(
    fg_hwnd: isize,
    games: &[(isize, String, u32)],
    mirrors: &[(isize, String, u32)],
) {
    if !WIN11_COLORED_BORDERS_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let root_fg = root_hwnd_or_self(fg_hwnd);
    let mut active_overlay: Option<(isize, u32)> = None;
    for (h, title, is_mirror) in games
        .iter()
        .map(|(h, t, _)| (*h, t.as_str(), false))
        .chain(mirrors.iter().map(|(h, t, _)| (*h, t.as_str(), true)))
    {
        if h == root_fg {
            let c = border_colorref_for_window(title, is_mirror);
            active_overlay = Some((h, c));
            break;
        }
    }
    match active_overlay {
        Some((h, color)) => super::super::overlay::set_active_border_target(h, color),
        None => super::super::overlay::set_active_border_target(0, 0),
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
    let root_fg = root_hwnd_or_self(fg_hwnd);
    let prev = LAST_SYNCED_FG_HWND.swap(root_fg, Ordering::Relaxed);
    if !force && prev == root_fg {
        return;
    }
    let (games, mirrors) = snapshot_windows();
    if is_background_throttling_enabled() {
        apply_background_throttling_from_list(root_fg as HWND, &games);
    }
    sync_active_window_borders_from_lists(root_fg, &games, &mirrors);
    super::super::audio::sync_game_audio_focus_with_windows(root_fg, &games, &mirrors);
}

pub fn sync_foreground_effects_force(fg_hwnd: isize) {
    sync_foreground_effects_inner(fg_hwnd, true);
}

pub fn sync_foreground_effects(fg_hwnd: isize) {
    sync_foreground_effects_inner(fg_hwnd, false);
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
            10 => 2,
            13 | 95 | 999 => 3,
            150 => 4,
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
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Aucune fenêtre Miroir ou jeu ouverte : lancez d'abord le Miroir ou un compte."
                )
            })?
    };

    let map = PIP_SAVED_RECTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|p| p.into_inner());
    let currently_pip = guard.contains_key(&target_hwnd);
    let target_enable = enabled.unwrap_or(!currently_pip);
    let h = target_hwnd as HWND;

    if target_enable {
        if unsafe { IsIconic(h) } != 0 {
            unsafe {
                ShowWindow(h, SW_RESTORE);
            }
        }
        if !currently_pip {
            let mut rect = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::RECT>() };
            if unsafe { IsIconic(h) } == 0
                && unsafe { GetWindowRect(h, &mut rect) } != 0
                && rect.left > -10_000
                && rect.top > -10_000
            {
                let w = (rect.right - rect.left).max(320);
                let ht = (rect.bottom - rect.top).max(200);
                guard.insert(target_hwnd, (rect.left, rect.top, w, ht));
            }
        }
        let (wx, wy, ww, wh) = super::super::placement::get_work_area_for_hwnd(h);
        let pip_w = 480.min(ww as i32 - 32).max(320);
        let pip_h = 270.min(wh as i32 - 32).max(180);
        let pip_x = wx + ww as i32 - pip_w - 16;
        let pip_y = wy + wh as i32 - pip_h - 16;
        unsafe {
            SetWindowPos(
                h,
                HWND_TOPMOST,
                pip_x,
                pip_y,
                pip_w,
                pip_h,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
        Ok(true)
    } else {
        let saved = guard.remove(&target_hwnd);
        unsafe {
            if let Some((sx, sy, sw, sh)) = saved {
                SetWindowPos(
                    h,
                    HWND_NOTOPMOST,
                    sx,
                    sy,
                    sw,
                    sh,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
            } else {
                SetWindowPos(
                    h,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        Ok(false)
    }
}

pub fn list_active_game_windows_json() -> String {
    let fg = unsafe { GetForegroundWindow() } as isize;
    let (games, mirrors) = snapshot_windows();
    let pip_map = PIP_SAVED_RECTS.get_or_init(|| Mutex::new(HashMap::new()));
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
    if windows.is_empty() {
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    let root_fg = root_hwnd_or_self(fg as isize);
    let cur_pos = windows.iter().position(|(h, _)| *h == root_fg);
    let next_idx = match (cur_pos, forward) {
        (Some(pos), true) => (pos + 1) % windows.len(),
        (Some(pos), false) => if pos == 0 { windows.len() - 1 } else { pos - 1 },
        (None, true) => 0,
        (None, false) => windows.len() - 1,
    };
    focus_window_internal(windows[next_idx].0, keep_shift);
}

pub fn cycle_next() {
    cycle_window(true, false);
}

pub fn cycle_prev() {
    cycle_window(false, false);
}

pub fn cycle_prev_keep_shift() {
    cycle_window(false, true);
}

pub fn focus_account(user_id: u32) {
    let windows = list_game_windows();
    if windows.is_empty() {
        return;
    }
    let (slot, f_tag) = match user_id {
        0 | 1 => (1, "(F1)"),
        10 | 2 => (2, "(F2)"),
        13 | 95 | 999 | 3 => (3, "(F3)"),
        150 | 4 => (4, "(F4)"),
        5 => (5, "(F5)"),
        6 => (6, "(F6)"),
        7 => (7, "(F7)"),
        8 => (8, "(F8)"),
        other => (other, ""),
    };
    if !f_tag.is_empty()
        && let Some((hwnd, _)) = windows.iter().find(|(_, t)| t.contains(f_tag))
    {
        focus_window(*hwnd);
        return;
    }
    let is_role = |t: &str| match slot {
        1 => t.contains("Principal") || t.contains("User 0") || t.contains("Ctrl+1") || t.contains("(F1)"),
        2 => t.contains("Island") || t.contains("Profil Pro") || t.contains("User 10") || t.contains("Ctrl+2") || t.contains("(F2)"),
        3 => t.contains("Dual App") || t.contains("User 13") || t.contains("User 95") || t.contains("User 999") || t.contains("Ctrl+3") || t.contains("(F3)"),
        4 => t.contains("Dossier Sécurisé") || t.contains("Secure Folder") || t.contains("User 150") || t.contains("Ctrl+4") || t.contains("(F4)"),
        _ => t.contains(&format!("User {}", slot)) || t.contains(&format!("(F{})", slot)),
    };
    if let Some((hwnd, _)) = windows.iter().find(|(_, t)| is_role(t)) {
        focus_window(*hwnd);
        return;
    }
    let idx = if slot > 0 { (slot - 1) as usize } else { 0 };
    if let Some((hwnd, _)) = windows.get(idx) {
        focus_window(*hwnd);
    }
}
