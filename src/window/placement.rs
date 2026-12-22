use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub is_maximized: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowPlacements {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub auto_maximize: bool,
    #[serde(default)]
    pub placements: HashMap<String, WindowPlacement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_window: Option<WindowPlacement>,
}

impl Default for WindowPlacements {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_maximize: false,
            placements: HashMap::new(),
            main_window: None,
        }
    }
}

static LAYOUT_PERSISTENCE_ENABLED: AtomicBool = AtomicBool::new(true);
static AUTO_MAXIMIZE_ENABLED: AtomicBool = AtomicBool::new(false);
static RESET_COOLDOWN: AtomicBool = AtomicBool::new(false);
static PLACEMENT_RECORDER_STOP: AtomicBool = AtomicBool::new(false);
static CACHED_PLACEMENTS: Mutex<Option<WindowPlacements>> = Mutex::new(None);
static PLACEMENT_WRITE_LOCK: Mutex<()> = Mutex::new(());
static PID_TO_DEVICE_USER: std::sync::OnceLock<Mutex<HashMap<u32, (String, u32)>>> =
    std::sync::OnceLock::new();

pub fn register_pid_user(pid: u32, serial: &str, user_id: u32) {
    if pid == 0 {
        return;
    }
    let map = PID_TO_DEVICE_USER.get_or_init(|| Mutex::new(HashMap::new()));
    map.lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(pid, (serial.to_string(), user_id));
    super::audio::invalidate_audio_focus_cache();
}

pub fn unregister_pid_user(pid: u32) {
    if let Some(map) = PID_TO_DEVICE_USER.get() {
        map.lock().unwrap_or_else(|p| p.into_inner()).remove(&pid);
    }
}

/// Lock-free / non-blocking check for low-level Win32 hook callbacks (`WH_MOUSE_LL`/`WH_KEYBOARD_LL`).
pub fn is_registered_game_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    PID_TO_DEVICE_USER
        .get()
        .and_then(|m| m.try_lock().ok().map(|guard| guard.contains_key(&pid)))
        .unwrap_or(false)
}

pub(crate) fn lookup_pid_user(pid: u32) -> Option<(String, u32)> {
    if pid == 0 {
        return None;
    }
    PID_TO_DEVICE_USER
        .get()
        .and_then(|m| m.lock().unwrap_or_else(|p| p.into_inner()).get(&pid).cloned())
}

pub fn device_user_placement_key(serial: &str, user_id: u32) -> String {
    if serial.is_empty() {
        format!("user_{}", user_id)
    } else {
        let clean: String = serial
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        format!("dev_{}__user_{}", clean, user_id)
    }
}

pub fn get_placement_for_device_user(serial: &str, user_id: u32) -> Option<WindowPlacement> {
    if !serial.is_empty()
        && let Some(p) = get_placement_for_account(&device_user_placement_key(serial, user_id))
    {
        return Some(p);
    }
    get_placement_for_user(user_id)
}

pub fn init_layout_persistence() -> bool {
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let placements = load_placements_unlocked();
    LAYOUT_PERSISTENCE_ENABLED.store(placements.enabled, Ordering::Relaxed);
    AUTO_MAXIMIZE_ENABLED.store(placements.auto_maximize, Ordering::Relaxed);
    placements.enabled
}

pub fn is_layout_persistence_enabled() -> bool {
    LAYOUT_PERSISTENCE_ENABLED.load(Ordering::Relaxed)
}

pub fn is_auto_maximize_enabled() -> bool {
    AUTO_MAXIMIZE_ENABLED.load(Ordering::Relaxed)
}

pub fn set_auto_maximize_enabled(enabled: bool) {
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut data = load_placements_unlocked();
    data.auto_maximize = enabled;
    AUTO_MAXIMIZE_ENABLED.store(enabled, Ordering::Relaxed);
    let _ = save_placements_unlocked(&data);
}

pub fn toggle_auto_maximize() -> bool {
    let new_val = !is_auto_maximize_enabled();
    set_auto_maximize_enabled(new_val);
    new_val
}

pub fn set_layout_persistence_enabled(enabled: bool) {
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut data = load_placements_unlocked();
    data.enabled = enabled;
    LAYOUT_PERSISTENCE_ENABLED.store(enabled, Ordering::Relaxed);
    let _ = save_placements_unlocked(&data);
}

pub fn toggle_layout_persistence() -> bool {
    let new_val = !is_layout_persistence_enabled();
    set_layout_persistence_enabled(new_val);
    new_val
}

pub fn reset_window_placements() -> Result<()> {
    let res = {
        let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        RESET_COOLDOWN.store(true, Ordering::Relaxed);
        let mut data = load_placements_unlocked();
        data.placements.clear();
        save_placements_unlocked(&data)
    };

    // Reposition any currently open game windows to clean standard 1600x900 defaults!
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, ShowWindow, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER,
        };

        let windows = super::focus::list_game_windows();
        let work = get_work_area();
        let def_w = 1600.min(work.2);
        let def_h = 900.min(work.3);
        let def_x = work.0 + ((work.2.saturating_sub(def_w)) / 2) as i32;
        let def_y = work.1 + ((work.3.saturating_sub(def_h)) / 2) as i32;

        for (i, (hwnd, _)) in windows.into_iter().enumerate() {
            let h = hwnd as HWND;
            unsafe {
                ShowWindow(h, SW_RESTORE);
                let offset = (i as i32 * 32).min(160);
                SetWindowPos(
                    h,
                    std::ptr::null_mut(),
                    def_x + offset,
                    def_y + offset,
                    def_w as i32,
                    def_h as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }

    res
}

pub fn get_placements_path() -> PathBuf {
    crate::storage::dtsync_config_path("window_placements.json", true)
}

#[cfg(windows)]
pub fn get_work_area() -> (i32, i32, u32, u32) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rect as *mut _ as *mut std::ffi::c_void,
            0,
        ) != 0 {
            let width = (rect.right - rect.left).max(800) as u32;
            let height = (rect.bottom - rect.top).max(600) as u32;
            (rect.left, rect.top, width, height)
        } else {
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
            let w = GetSystemMetrics(SM_CXSCREEN).max(800) as u32;
            let h = GetSystemMetrics(SM_CYSCREEN).max(600) as u32;
            (0, 0, w, h)
        }
    }
}

#[cfg(windows)]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn get_work_area_for_hwnd(hwnd: windows_sys::Win32::Foundation::HWND) -> (i32, i32, u32, u32) {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    if !hwnd.is_null() {
        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_null() {
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(hmon, &mut mi) != 0 {
                    let w = (mi.rcWork.right - mi.rcWork.left).max(800) as u32;
                    let h = (mi.rcWork.bottom - mi.rcWork.top).max(600) as u32;
                    return (mi.rcWork.left, mi.rcWork.top, w, h);
                }
            }
        }
    }
    get_work_area()
}

pub fn rect_intersection_size(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> (i32, i32) {
    let iw = (a.2.min(b.2) - a.0.max(b.0)).max(0);
    let ih = (a.3.min(b.3) - a.1.max(b.1)).max(0);
    (iw, ih)
}

#[cfg(windows)]
pub fn is_rect_on_any_monitor(x: i32, y: i32, w: u32, h: u32) -> bool {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

    struct CheckCtx {
        target: RECT,
        reachable: bool,
    }

    unsafe extern "system" fn enum_mon(
        _hmon: HMONITOR,
        _hdc: HDC,
        lprc: *mut RECT,
        lparam: LPARAM,
    ) -> i32 {
        if lprc.is_null() || lparam == 0 {
            return 1;
        }
        unsafe {
            let ctx = &mut *(lparam as *mut CheckCtx);
            let m = &*lprc;
            let (iw, ih) = rect_intersection_size(
                (ctx.target.left, ctx.target.top, ctx.target.right, ctx.target.bottom),
                (m.left, m.top, m.right, m.bottom),
            );
            // Require at least 48x48 pixels visible so a barely touching off-screen edge doesn't count
            if iw >= 48 && ih >= 48 {
                ctx.reachable = true;
                return 0;
            }
        }
        1
    }

    let mut ctx = CheckCtx {
        target: RECT {
            left: x,
            top: y,
            right: x.saturating_add(w as i32),
            bottom: y.saturating_add(h as i32),
        },
        reachable: false,
    };
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(enum_mon), &mut ctx as *mut _ as LPARAM);
    }
    ctx.reachable
}

#[cfg(not(windows))]
pub fn is_rect_on_any_monitor(_x: i32, _y: i32, _w: u32, _h: u32) -> bool {
    true
}

#[cfg(windows)]
pub fn get_work_area_for_rect(x: i32, y: i32, w: u32, h: u32) -> (i32, i32, u32, u32) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONULL,
    };
    if is_rect_on_any_monitor(x, y, w, h) {
        unsafe {
            let rect = RECT {
                left: x,
                top: y,
                right: x.saturating_add(w as i32),
                bottom: y.saturating_add(h as i32),
            };
            let hmon = MonitorFromRect(&rect, MONITOR_DEFAULTTONULL);
            if !hmon.is_null() {
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(hmon, &mut mi) != 0 {
                    let mw = (mi.rcWork.right - mi.rcWork.left).max(800) as u32;
                    let mh = (mi.rcWork.bottom - mi.rcWork.top).max(600) as u32;
                    return (mi.rcWork.left, mi.rcWork.top, mw, mh);
                }
            }
        }
    }
    get_work_area()
}

#[cfg(not(windows))]
pub fn get_work_area() -> (i32, i32, u32, u32) {
    (0, 0, 1920, 1080)
}

#[cfg(not(windows))]
pub fn get_work_area_for_rect(_x: i32, _y: i32, _w: u32, _h: u32) -> (i32, i32, u32, u32) {
    (0, 0, 1920, 1080)
}

fn sanitize_rect_for_work_area(
    rect: WindowPlacement,
    work_area: (i32, i32, u32, u32),
    min_width: u32,
    min_height: u32,
    enforce_landscape_ratio: bool,
) -> WindowPlacement {
    let (work_x, work_y, work_w, work_h) = work_area;
    let eff_min_w = min_width.min(work_w);
    let eff_min_h = min_height.min(work_h);

    let mut width = rect.width.clamp(eff_min_w, work_w);
    let mut height = rect.height.clamp(eff_min_h, work_h);

    // Anti-Letterbox Aspect Ratio Guard for game windows: if not maximized and vertically stretched (< 1.4),
    // clamp height to 16:9 landscape aspect ratio so SDL3 never creates massive black borders.
    if enforce_landscape_ratio
        && !rect.is_maximized
        && width >= 300
        && height >= 200
        && (width as f32 / height as f32) < 1.4
    {
        height = (((width as u64 * 9) / 16) as u32).clamp(eff_min_h, work_h);
    }

    // X clamping: never before work_x, shifted left if exceeding work_w
    let mut x = rect.x.max(work_x);
    if x + width as i32 > work_x + work_w as i32 {
        x = work_x + work_w as i32 - width as i32;
    }
    x = x.max(work_x);
    if x + width as i32 > work_x + work_w as i32 {
        width = (work_x + work_w as i32 - x).max(eff_min_w as i32) as u32;
    }

    // Y clamping: keeping title bar visible inside target monitor work area
    let mut y = rect.y.max(work_y);
    if y + height as i32 > work_y + work_h as i32 {
        y = work_y + work_h as i32 - height as i32;
    }
    y = y.max(work_y);
    if y + height as i32 > work_y + work_h as i32 {
        height = (work_y + work_h as i32 - y).max(eff_min_h as i32) as u32;
    }

    WindowPlacement {
        x,
        y,
        width,
        height,
        is_maximized: rect.is_maximized,
    }
}

/// Sanitize and clamp a game window placement so it never dips behind the Windows taskbar,
/// stays strictly within the work area, and maintains landscape aspect ratio.
pub fn sanitize_placement(rect: WindowPlacement, work_area: (i32, i32, u32, u32)) -> WindowPlacement {
    sanitize_rect_for_work_area(rect, work_area, 200, 200, true)
}

/// Sanitize and clamp the DTSync main dashboard placement within the target monitor's work area.
pub fn sanitize_main_window_placement(
    rect: WindowPlacement,
    work_area: (i32, i32, u32, u32),
) -> WindowPlacement {
    sanitize_rect_for_work_area(rect, work_area, 1040, 580, false)
}

pub fn purge_corrupted_placements() -> usize {
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_placements_path();
    if !path.exists() {
        return 0;
    }
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let mut data: WindowPlacements = match serde_json::from_str(&content) {
        Ok(d) => d,
        Err(_) => return 0,
    };

    LAYOUT_PERSISTENCE_ENABLED.store(data.enabled, Ordering::Relaxed);

    let mut purged = 0;
    for p in data.placements.values_mut() {
        #[cfg(windows)]
        let work_area = get_work_area_for_rect(p.x, p.y, p.width, p.height);
        #[cfg(not(windows))]
        let work_area = get_work_area();

        let sanitized = sanitize_placement(*p, work_area);
        if *p != sanitized {
            *p = sanitized;
            purged += 1;
        }
    }
    if let Some(ref mut main_p) = data.main_window {
        #[cfg(windows)]
        let work_area = get_work_area_for_rect(main_p.x, main_p.y, main_p.width, main_p.height);
        #[cfg(not(windows))]
        let work_area = get_work_area();
        let sanitized = sanitize_main_window_placement(*main_p, work_area);
        if *main_p != sanitized {
            *main_p = sanitized;
            purged += 1;
        }
    }

    if purged > 0 {
        let _ = save_placements_unlocked(&data);
    }
    purged
}

pub fn load_placements() -> WindowPlacements {
    {
        let guard = CACHED_PLACEMENTS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref cached) = *guard {
            return cached.clone();
        }
    }
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    load_placements_unlocked()
}

fn load_placements_unlocked() -> WindowPlacements {
    {
        let guard = CACHED_PLACEMENTS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref cached) = *guard {
            return cached.clone();
        }
    }

    let path = get_placements_path();
    if !path.exists() {
        let def = WindowPlacements::default();
        *CACHED_PLACEMENTS.lock().unwrap_or_else(|p| p.into_inner()) = Some(def.clone());
        return def;
    }
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return WindowPlacements::default(),
    };
    let mut data: WindowPlacements = match serde_json::from_str(&content) {
        Ok(parsed) => parsed,
        Err(_) => {
            crate::storage::archive_corrupt_file(&path);
            WindowPlacements::default()
        }
    };
    LAYOUT_PERSISTENCE_ENABLED.store(data.enabled, Ordering::Relaxed);
    AUTO_MAXIMIZE_ENABLED.store(data.auto_maximize, Ordering::Relaxed);

    // Sanitize any corrupted placements containing negative offsets or overflowing work area
    let mut modified = false;
    for p in data.placements.values_mut() {
        #[cfg(windows)]
        let work_area = get_work_area_for_rect(p.x, p.y, p.width, p.height);
        #[cfg(not(windows))]
        let work_area = get_work_area();

        let cleaned = sanitize_placement(*p, work_area);
        if *p != cleaned {
            *p = cleaned;
            modified = true;
        }
    }
    if let Some(ref mut main_p) = data.main_window {
        #[cfg(windows)]
        let work_area = get_work_area_for_rect(main_p.x, main_p.y, main_p.width, main_p.height);
        #[cfg(not(windows))]
        let work_area = get_work_area();
        let cleaned = sanitize_main_window_placement(*main_p, work_area);
        if *main_p != cleaned {
            *main_p = cleaned;
            modified = true;
        }
    }
    if modified {
        let _ = save_placements_unlocked(&data);
    } else {
        *CACHED_PLACEMENTS.lock().unwrap_or_else(|p| p.into_inner()) = Some(data.clone());
    }
    data
}

pub fn save_placements(placements: &WindowPlacements) -> Result<()> {
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    save_placements_unlocked(placements)
}

fn save_placements_unlocked(placements: &WindowPlacements) -> Result<()> {
    let path = get_placements_path();
    let json = serde_json::to_string_pretty(placements)?;
    crate::storage::atomic_write_str(&path, &json)?;
    *CACHED_PLACEMENTS.lock().unwrap_or_else(|p| p.into_inner()) = Some(placements.clone());
    Ok(())
}

pub fn get_placement_for_account(account_key: &str) -> Option<WindowPlacement> {
    if !is_layout_persistence_enabled() {
        return None;
    }
    load_placements()
        .placements
        .get(account_key)
        .map(|p| {
            #[cfg(windows)]
            let work_area = get_work_area_for_rect(p.x, p.y, p.width, p.height);
            #[cfg(not(windows))]
            let work_area = get_work_area();
            sanitize_placement(*p, work_area)
        })
}

pub fn get_placement_for_user(user_id: u32) -> Option<WindowPlacement> {
    get_placement_for_account(&format!("user_{}", user_id))
}

pub fn save_placement_for_account(account_key: &str, placement: WindowPlacement) -> Result<()> {
    #[cfg(windows)]
    let work_area = get_work_area_for_rect(placement.x, placement.y, placement.width, placement.height);
    #[cfg(not(windows))]
    let work_area = get_work_area();
    let sanitized = sanitize_placement(placement, work_area);
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut placements = load_placements_unlocked();
    if placements.placements.get(account_key) == Some(&sanitized) {
        return Ok(());
    }
    placements.placements.insert(account_key.to_string(), sanitized);
    save_placements_unlocked(&placements)
}

pub fn load_main_window_placement() -> Option<WindowPlacement> {
    load_placements().main_window.map(|p| {
        #[cfg(windows)]
        let work_area = get_work_area_for_rect(p.x, p.y, p.width, p.height);
        #[cfg(not(windows))]
        let work_area = get_work_area();
        sanitize_main_window_placement(p, work_area)
    })
}

pub fn save_main_window_placement(placement: WindowPlacement) -> Result<()> {
    #[cfg(windows)]
    let work_area = get_work_area_for_rect(placement.x, placement.y, placement.width, placement.height);
    #[cfg(not(windows))]
    let work_area = get_work_area();
    let sanitized = sanitize_main_window_placement(placement, work_area);
    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut placements = load_placements_unlocked();
    if placements.main_window == Some(sanitized) {
        return Ok(());
    }
    placements.main_window = Some(sanitized);
    save_placements_unlocked(&placements)
}

#[cfg(windows)]
fn query_window_rect_with_options(
    hwnd: isize,
    min_w: u32,
    min_h: u32,
    enforce_landscape_ratio: bool,
    require_visible: bool,
) -> Option<WindowPlacement> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed,
        SW_SHOWMAXIMIZED, WINDOWPLACEMENT,
    };

    let h = hwnd as HWND;
    if h.is_null() {
        return None;
    }
    unsafe {
        if require_visible && IsWindowVisible(h) == 0 {
            return None;
        }
        // Never record minimized (iconic) windows: their rects are at off-screen -32000 coords
        if IsIconic(h) != 0 {
            return None;
        }

        let work_area = get_work_area_for_hwnd(h);

        // Check if window is maximized (either IsZoomed or WINDOWPLACEMENT showCmd)
        let mut is_max = IsZoomed(h) != 0;
        let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
        wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        let has_wp = GetWindowPlacement(h, &mut wp) != 0;
        if has_wp && wp.showCmd == SW_SHOWMAXIMIZED as u32 {
            is_max = true;
        }

        if is_max {
            let (nx, ny, nw, nh) = if has_wp
                && (wp.rcNormalPosition.right - wp.rcNormalPosition.left) >= 200
            {
                // Convert WINDOWPLACEMENT workspace coordinates to virtual screen coordinates
                // using rcWork - rcMonitor offset (handles top/left taskbars across monitors).
                use windows_sys::Win32::Graphics::Gdi::{
                    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
                };
                let (dx, dy) = {
                    let hmon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
                    if !hmon.is_null() {
                        let mut mi: MONITORINFO = std::mem::zeroed();
                        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                        if GetMonitorInfoW(hmon, &mut mi) != 0 {
                            (
                                mi.rcWork.left - mi.rcMonitor.left,
                                mi.rcWork.top - mi.rcMonitor.top,
                            )
                        } else {
                            (0, 0)
                        }
                    } else {
                        (0, 0)
                    }
                };
                let w = (wp.rcNormalPosition.right - wp.rcNormalPosition.left).max(0) as u32;
                let h = (wp.rcNormalPosition.bottom - wp.rcNormalPosition.top).max(0) as u32;
                (wp.rcNormalPosition.left + dx, wp.rcNormalPosition.top + dy, w, h)
            } else {
                (work_area.0, work_area.1, work_area.2, work_area.3)
            };

            return Some(sanitize_rect_for_work_area(
                WindowPlacement {
                    x: nx,
                    y: ny,
                    width: nw,
                    height: nh,
                    is_maximized: true,
                },
                work_area,
                min_w,
                min_h,
                enforce_landscape_ratio,
            ));
        }

        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(h, &mut rect) != 0 {
            let width = (rect.right - rect.left).max(0) as u32;
            let height = (rect.bottom - rect.top).max(0) as u32;
            if rect.left > -10000 && rect.top > -10000 && width >= 200 && height >= 200 {
                let raw = WindowPlacement {
                    x: rect.left,
                    y: rect.top,
                    width,
                    height,
                    is_maximized: false,
                };
                return Some(sanitize_rect_for_work_area(
                    raw,
                    work_area,
                    min_w,
                    min_h,
                    enforce_landscape_ratio,
                ));
            }
        }
    }
    None
}

#[cfg(windows)]
pub fn query_window_rect(hwnd: isize) -> Option<WindowPlacement> {
    query_window_rect_with_options(hwnd, 200, 200, true, false)
}

#[cfg(not(windows))]
pub fn query_window_rect(_hwnd: isize) -> Option<WindowPlacement> { None }

#[cfg(windows)]
pub fn query_main_window_rect(hwnd: isize) -> Option<WindowPlacement> {
    query_window_rect_with_options(hwnd, 1040, 580, false, true)
}

#[cfg(not(windows))]
pub fn query_main_window_rect(_hwnd: isize) -> Option<WindowPlacement> { None }

pub fn record_main_window_hwnd(hwnd: isize) {
    if let Some(rect) = query_main_window_rect(hwnd) {
        let _ = save_main_window_placement(rect);
    }
}

pub fn record_all_open_game_windows() {
    if !is_layout_persistence_enabled() {
        return;
    }
    let has_tracked_pids = PID_TO_DEVICE_USER
        .get()
        .is_some_and(|m| !m.lock().unwrap_or_else(|p| p.into_inner()).is_empty());
    if !has_tracked_pids {
        return;
    }
    let windows = super::focus::list_game_windows();
    if windows.is_empty() { return; }

    let _write_guard = PLACEMENT_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    if RESET_COOLDOWN.swap(false, Ordering::Relaxed) {
        // Cooldown after reset: skip this tick under write lock to let restored windows settle
        return;
    }
    let mut placements = load_placements_unlocked();
    let mut changed = false;

    type ResolvedWindowEntry = (isize, String, Option<(String, u32)>);
    let mut uid_counts: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    let mut resolved_windows: Vec<ResolvedWindowEntry> = Vec::with_capacity(windows.len());
    for (hwnd, title) in windows {
        let pid_info = {
            #[cfg(windows)]
            {
                let mut proc_id = 0u32;
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                        hwnd as windows_sys::Win32::Foundation::HWND,
                        &mut proc_id,
                    );
                }
                lookup_pid_user(proc_id)
            }
            #[cfg(not(windows))]
            {
                None
            }
        };
        if let Some((_, uid)) = pid_info {
            *uid_counts.entry(uid).or_insert(0) += 1;
        }
        resolved_windows.push((hwnd, title, pid_info));
    }

    for (hwnd, title, pid_info) in resolved_windows {
        let mut keys_to_save: Vec<String> = Vec::new();
        if let Some((ser, uid)) = pid_info {
            if !ser.is_empty() {
                keys_to_save.push(device_user_placement_key(&ser, uid));
            }
            // Only update the shared legacy `user_{uid}` key when this UID isn't shared by 2+ tablets
            if ser.is_empty() || uid_counts.get(&uid).copied().unwrap_or(0) <= 1 {
                keys_to_save.push(format!("user_{}", uid));
            }
        }

        if keys_to_save.is_empty() {
            if let Some(pos) = title.find("(User ")
                && let Some(end) = title[pos + 6..].find(')')
            {
                keys_to_save.push(format!("user_{}", title[pos + 6..pos + 6 + end].trim()));
            } else if title.contains("(F1)") || title.contains("Principal") {
                keys_to_save.push("user_0".to_string());
            } else if title.contains("(F2)") || title.contains("Island") || title.contains("Profil Pro") {
                keys_to_save.push("user_10".to_string());
            } else if title.contains("(F3)") || title.contains("Dual App") {
                keys_to_save.push("user_13".to_string());
            } else if title.contains("(F4)") || title.contains("Dossier Sécurisé") || title.contains("Secure Folder") {
                keys_to_save.push("user_150".to_string());
            } else if let Some(pos) = title.find("(F") {
                let digits: String = title[pos + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(slot_n) = digits.parse::<u32>() {
                    keys_to_save.push(format!("slot_{}", slot_n));
                } else {
                    continue;
                }
            } else {
                continue;
            }
        }

        if let Some(rect) = query_window_rect(hwnd) {
            for key in keys_to_save {
                let current = placements.placements.get(&key);
                if current != Some(&rect) {
                    placements.placements.insert(key, rect);
                    changed = true;
                }
            }
        }
    }

    if changed {
        let _ = save_placements_unlocked(&placements);
    }
}

static EVENT_DRIVEN_PLACEMENT_ACTIVE: AtomicBool = AtomicBool::new(false);
static PLACEMENT_DEBOUNCE_SIGNAL: std::sync::OnceLock<(Mutex<bool>, std::sync::Condvar)> =
    std::sync::OnceLock::new();
static PLACEMENT_DEBOUNCER_STARTED: AtomicBool = AtomicBool::new(false);

fn placement_debounce_signal() -> &'static (Mutex<bool>, std::sync::Condvar) {
    PLACEMENT_DEBOUNCE_SIGNAL.get_or_init(|| (Mutex::new(false), std::sync::Condvar::new()))
}

pub fn set_event_driven_placement_active(active: bool) {
    EVENT_DRIVEN_PLACEMENT_ACTIVE.store(active, Ordering::Release);
}

pub fn schedule_debounced_placement_record() {
    if !is_layout_persistence_enabled() || PLACEMENT_RECORDER_STOP.load(Ordering::Acquire) {
        return;
    }
    if !PLACEMENT_DEBOUNCER_STARTED.swap(true, Ordering::AcqRel) {
        let _ = std::thread::Builder::new()
            .name("dtsync-placement-debouncer".to_string())
            .spawn(|| {
                let (lock, cv) = placement_debounce_signal();
                loop {
                    let mut pending = lock.lock().unwrap_or_else(|p| p.into_inner());
                    while !*pending && !PLACEMENT_RECORDER_STOP.load(Ordering::Acquire) {
                        pending = cv.wait(pending).unwrap_or_else(|p| p.into_inner());
                    }
                    if PLACEMENT_RECORDER_STOP.load(Ordering::Acquire) {
                        break;
                    }
                    // Coalesce burst drag/resize/maximize WinEvents over 150ms into a single flush
                    loop {
                        *pending = false;
                        drop(pending);
                        std::thread::sleep(std::time::Duration::from_millis(150));
                        if PLACEMENT_RECORDER_STOP.load(Ordering::Acquire) {
                            PLACEMENT_DEBOUNCER_STARTED.store(false, Ordering::Release);
                            return;
                        }
                        pending = lock.lock().unwrap_or_else(|p| p.into_inner());
                        if !*pending {
                            break;
                        }
                    }
                    drop(pending);
                    record_all_open_game_windows();
                }
                PLACEMENT_DEBOUNCER_STARTED.store(false, Ordering::Release);
            });
    }
    let (lock, cv) = placement_debounce_signal();
    let mut pending = lock.lock().unwrap_or_else(|p| p.into_inner());
    *pending = true;
    cv.notify_one();
}

pub fn stop_periodic_placement_recorder() {
    PLACEMENT_RECORDER_STOP.store(true, Ordering::Release);
    if let Some((lock, cv)) = PLACEMENT_DEBOUNCE_SIGNAL.get() {
        if let Ok(mut pending) = lock.lock() {
            *pending = true;
        }
        cv.notify_all();
    }
}

pub fn start_periodic_placement_recorder() {
    PLACEMENT_RECORDER_STOP.store(false, Ordering::Release);
    if EVENT_DRIVEN_PLACEMENT_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    if let Err(e) = std::thread::Builder::new()
        .name("dtsync-window-placement-recorder".to_string())
        .spawn(|| {
            while !PLACEMENT_RECORDER_STOP.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if PLACEMENT_RECORDER_STOP.load(Ordering::Acquire)
                    || EVENT_DRIVEN_PLACEMENT_ACTIVE.load(Ordering::Acquire)
                {
                    break;
                }
                record_all_open_game_windows();
            }
        })
    {
        eprintln!("[WARN] Impossible de démarrer le thread d'enregistrement de placement: {}", e);
    }
}
