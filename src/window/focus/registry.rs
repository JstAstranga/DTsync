use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetAncestor, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, GA_ROOT,
};

#[cfg(windows)]
pub async fn wait_visible_hwnd_by_pid(pid: u32, max_attempts: usize) -> Option<isize> {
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

    for _ in 0..max_attempts {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        if !crate::scrcpy::process::is_pid_alive(pid) {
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
static REGISTRY_POPULATED: AtomicBool = AtomicBool::new(false);
static ENUM_WINDOWS_CALL_COUNT: AtomicU64 = AtomicU64::new(0);
static MAIN_WINDOW_HWND: AtomicIsize = AtomicIsize::new(0);
static MIRROR_PIDS: OnceLock<Mutex<std::collections::HashSet<u32>>> = OnceLock::new();

fn window_registry() -> &'static Mutex<HashMap<isize, TrackedWindowEntry>> {
    WINDOW_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn update_tracked_window_title(hwnd: isize, new_title: String) {
    if let Some(reg) = WINDOW_REGISTRY.get()
        && let Ok(mut g) = reg.lock()
        && let Some(entry) = g.get_mut(&hwnd)
    {
        entry.title = new_title;
    }
}

pub(super) fn main_window_hwnd() -> isize {
    MAIN_WINDOW_HWND.load(Ordering::Acquire)
}

pub fn mark_window_registry_dirty() {
    REGISTRY_DIRTY.store(true, Ordering::Release);
}

pub fn is_window_registry_populated() -> bool {
    REGISTRY_POPULATED.load(Ordering::Acquire)
}

pub fn is_window_registry_dirty() -> bool {
    REGISTRY_DIRTY.load(Ordering::Acquire)
}

pub fn debug_enum_windows_call_count() -> u64 {
    ENUM_WINDOWS_CALL_COUNT.load(Ordering::Acquire)
}

#[doc(hidden)]
pub fn reset_window_registry_for_test() {
    if let Some(reg) = WINDOW_REGISTRY.get() {
        reg.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }
    REGISTRY_POPULATED.store(false, Ordering::Release);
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
        drop(reg);
        REGISTRY_POPULATED.store(true, Ordering::Release);
        super::super::audio::invalidate_audio_focus_cache();
        super::super::hooks::update_mouse_hook_demand(true);
        super::super::preview_dock::notify_preview_dock();
    }
    #[cfg(not(windows))]
    let _ = (pid, is_mirror);
}

pub fn unregister_tracked_hwnd(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    if let Some(reg) = WINDOW_REGISTRY.get() {
        let is_empty = {
            let mut g = reg.lock().unwrap_or_else(|p| p.into_inner());
            g.remove(&hwnd);
            g.is_empty()
        };
        if is_empty {
            super::super::hooks::update_mouse_hook_demand(false);
        }
        super::super::preview_dock::notify_preview_dock();
    }
    super::effects::remove_pip_saved_rect(hwnd);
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
        // Quick UTF-16 ASCII pre-check for "DTSync" ('D','T','S') or standalone "Miroir Tablette"/"Miroir Appareil"
        let slice = &stack_buf[..read as usize];
        let maybe_ours = slice.windows(3).any(|w| {
            (w[0] == b'D' as u16 && w[1] == b'T' as u16 && w[2] == b'S' as u16)
                || (w[0] == b'M' as u16 && w[1] == b'i' as u16 && w[2] == b'r' as u16)
        });
        if !maybe_ours {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let title = String::from_utf16_lossy(slice);
        let is_mirror = is_registered_mirror_pid(pid) || is_mirror_title(&title);
        let is_game = !is_mirror && title.contains("DTSync - ") && !title.contains("Multi-Comptes");
        if is_game || is_mirror {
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

    if !REGISTRY_DIRTY.swap(false, Ordering::AcqRel) && REGISTRY_POPULATED.load(Ordering::Acquire) {
        let mut reg = window_registry().lock().unwrap_or_else(|p| p.into_inner());
        reg.retain(|&h, entry| {
            let hwnd = h as HWND;
            if unsafe { IsWindow(hwnd) == 0 } {
                return false;
            }
            if let Some(fresh_title) = read_window_title_stack(hwnd) {
                entry.title = fresh_title;
            }
            true
        });
        for (&h, entry) in reg.iter() {
            if entry.is_mirror {
                mirrors.push((h, entry.title.clone(), entry.pid));
            } else {
                games.push((h, entry.title.clone(), entry.pid));
            }
        }
        drop(reg);
        games.sort_by_key(|(_, title, _)| get_window_sort_key(title));
        super::super::hooks::update_mouse_hook_demand(!games.is_empty() || !mirrors.is_empty());
        return (games, mirrors);
    }

    let mut discovered: Vec<(isize, TrackedWindowEntry)> = Vec::new();
    ENUM_WINDOWS_CALL_COUNT.fetch_add(1, Ordering::AcqRel);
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
    REGISTRY_POPULATED.store(true, Ordering::Release);
    for (h, entry) in discovered {
        if entry.is_mirror {
            mirrors.push((h, entry.title, entry.pid));
        } else {
            games.push((h, entry.title, entry.pid));
        }
    }
    games.sort_by_key(|(_, title, _)| get_window_sort_key(title));
    super::super::hooks::update_mouse_hook_demand(!games.is_empty() || !mirrors.is_empty());
    (games, mirrors)
}

pub fn get_window_sort_key(title: &str) -> (u32, String) {
    if let Some(pos) = title.find("(F") {
        let digits: String = title[pos + 2..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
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
    let is_slot_game = title.starts_with("DTSync - ")
        && (1..=12).any(|n| title.ends_with(&format!("(F{})", n)));
    if is_slot_game {
        return false;
    }
    title.starts_with("DTSync - Miroir")
        || title == "Miroir Tablette"
        || title == "Miroir Appareil"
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

pub fn register_mirror_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    MIRROR_PIDS
        .get_or_init(|| Mutex::new(std::collections::HashSet::new()))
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
            && super::super::placement::is_registered_game_pid(pid)
    }
}

pub fn set_main_window_hwnd(hwnd: isize) {
    MAIN_WINDOW_HWND.store(hwnd, Ordering::Relaxed);
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_dtsync_window(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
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
                || super::super::placement::is_registered_game_pid(pid)
                || is_registered_mirror_pid(pid))
    }
}

pub fn is_game_or_dashboard_active() -> bool {
    unsafe { is_dtsync_window(GetForegroundWindow()) }
}
