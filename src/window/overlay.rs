//! Native Win32 click-through hollow border overlay for active game windows & passive audio-ping glow.
//!
//! Windows blocks `DwmSetWindowAttribute(DWMWA_BORDER_COLOR)` on foreign-process HWNDs (`scrcpy.exe`),
//! returning `E_ACCESSDENIED`. This module renders crisp, 100% click-through (`WS_EX_TRANSPARENT`)
//! hollow border frames using a Win32 hollow `HRGN` (`SetWindowRgn`) + `SetLayeredWindowAttributes`
//! (`LWA_ALPHA`) - **0 bytes of DIB allocation** even at 4K, 0 idle timer wakes when no border is
//! visible, occlusion-aware audio-ping placement, and Streamer Privacy (`WDA_EXCLUDEFROMCAPTURE`).

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OverlayTarget {
    hwnd: isize,
    rgb: u32, // 0x00RRGGBB
    thickness: u32,
}

static OVERLAY_ENABLED: AtomicBool = AtomicBool::new(true);
static ACTIVE_TARGET: OnceLock<Mutex<OverlayTarget>> = OnceLock::new();
static PING_TARGET: OnceLock<Mutex<(OverlayTarget, Option<std::time::Instant>)>> = OnceLock::new();
static OVERLAY_THREAD_STARTED: AtomicBool = AtomicBool::new(false);
static OVERLAY_SHUTDOWN: AtomicBool = AtomicBool::new(false);
static OVERLAY_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static LAST_ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);
static ACTIVE_FRAME_COLORREF: AtomicU32 = AtomicU32::new(0x0090_C92C);
static PING_FRAME_COLORREF: AtomicU32 = AtomicU32::new(0x0024_BFFF);
static ACTIVE_OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static PING_OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);

fn active_target_cell() -> &'static Mutex<OverlayTarget> {
    ACTIVE_TARGET.get_or_init(|| Mutex::new(OverlayTarget::default()))
}

fn ping_target_cell() -> &'static Mutex<(OverlayTarget, Option<std::time::Instant>)> {
    PING_TARGET.get_or_init(|| Mutex::new((OverlayTarget::default(), None)))
}

/// Converts a `0x00BBGGRR` Win32 COLORREF into `0x00RRGGBB`.
pub fn colorref_to_rgb(colorref: u32) -> u32 {
    let r = colorref & 0xFF;
    let g = (colorref >> 8) & 0xFF;
    let b = (colorref >> 16) & 0xFF;
    (r << 16) | (g << 8) | b
}

fn rgb_to_colorref(rgb: u32) -> u32 {
    let r = (rgb >> 16) & 0xFF;
    let g = (rgb >> 8) & 0xFF;
    let b = rgb & 0xFF;
    (b << 16) | (g << 8) | r
}

pub fn set_border_overlay_enabled(enabled: bool) {
    OVERLAY_ENABLED.store(enabled, Ordering::Release);
    if !enabled {
        if let Ok(mut g) = active_target_cell().lock() {
            *g = OverlayTarget::default();
        }
        if let Ok(mut g) = ping_target_cell().lock() {
            *g = (OverlayTarget::default(), None);
        }
        LAST_ACTIVE_HWND.store(0, Ordering::Release);
    } else {
        ensure_overlay_thread();
    }
    notify_overlay_thread();
}

pub fn is_border_overlay_enabled() -> bool {
    OVERLAY_ENABLED.load(Ordering::Acquire)
}

/// Refreshes `WDA_EXCLUDEFROMCAPTURE` affinity on live overlay windows when Streamer Privacy toggles.
pub fn refresh_overlay_privacy_affinity() {
    notify_overlay_thread();
}

/// Updates the active-window border highlight target (`hwnd == 0` hides the active frame).
pub fn set_active_border_target(hwnd: isize, colorref: u32) {
    if !OVERLAY_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let next = if hwnd == 0 {
        OverlayTarget::default()
    } else {
        OverlayTarget {
            hwnd,
            rgb: colorref_to_rgb(colorref),
            thickness: 3,
        }
    };
    if let Ok(mut g) = active_target_cell().lock() {
        if *g == next && LAST_ACTIVE_HWND.load(Ordering::Relaxed) == hwnd {
            return;
        }
        *g = next;
    }
    LAST_ACTIVE_HWND.store(hwnd, Ordering::Release);
    ensure_overlay_thread();
    notify_overlay_thread();
}

/// Briefly pulses a click-through border frame around `hwnd` when passive WASAPI audio metering
/// detects a sound spike (e.g., combat turn chime or PM ping) on a background account window.
pub fn pulse_audio_ping_for_hwnd(hwnd: isize, rgb: u32, duration_ms: u64) {
    if hwnd == 0 {
        return;
    }
    let until = std::time::Instant::now() + std::time::Duration::from_millis(duration_ms.clamp(400, 5000));
    if let Ok(mut g) = ping_target_cell().lock() {
        *g = (
            OverlayTarget {
                hwnd,
                rgb,
                thickness: 4,
            },
            Some(until),
        );
    }
    ensure_overlay_thread();
    notify_overlay_thread();
}

pub fn shutdown_overlays() {
    OVERLAY_SHUTDOWN.store(true, Ordering::SeqCst);
    #[cfg(windows)]
    {
        let tid = OVERLAY_THREAD_ID.load(Ordering::Acquire);
        if tid != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    tid,
                    windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                    0,
                    0,
                );
            }
        }
    }
}

#[cfg(windows)]
fn notify_overlay_thread() {
    let tid = OVERLAY_THREAD_ID.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                tid,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_USER + 11,
                0,
                0,
            );
        }
    }
}

#[cfg(not(windows))]
fn notify_overlay_thread() {}

#[cfg(not(windows))]
fn ensure_overlay_thread() {}

#[cfg(windows)]
fn ensure_overlay_thread() {
    if OVERLAY_SHUTDOWN.load(Ordering::Acquire) {
        return;
    }
    if OVERLAY_THREAD_STARTED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let res = std::thread::Builder::new()
        .name("dtsync-border-overlay".to_string())
        .spawn(run_overlay_loop);
    if res.is_err() {
        OVERLAY_THREAD_STARTED.store(false, Ordering::Release);
    }
}

#[cfg(windows)]
fn get_visible_window_rect(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindow, IsWindowVisible};

    unsafe {
        if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }
        let mut r: RECT = std::mem::zeroed();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut RECT as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        );
        if hr != 0 && GetWindowRect(hwnd, &mut r) == 0 {
            return None;
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w < 120 || h < 80 || r.left <= -20_000 || r.top <= -20_000 {
            return None;
        }
        Some((r.left, r.top, w, h))
    }
}

/// Returns true if a different foreground window completely covers `(x, y, w, h)` so we never bleed
/// a background audio-ping border on top of a maximized/fullscreen foreground application.
#[cfg(windows)]
fn is_rect_occluded_by_foreground(target_hwnd: isize, x: i32, y: i32, w: i32, h: i32) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() || fg as isize == target_hwnd {
        return false;
    }
    if let Some((fx, fy, fw, fh)) = get_visible_window_rect(fg) {
        fx <= x + 8 && fy <= y + 8 && (fx + fw) >= (x + w - 8) && (fy + fh) >= (y + h - 8)
    } else {
        false
    }
}

#[cfg(windows)]
fn find_target_z_order(
    target_hwnd: windows_sys::Win32::Foundation::HWND,
    overlay_hwnd: windows_sys::Win32::Foundation::HWND,
    active_hwnd: windows_sys::Win32::Foundation::HWND,
    ping_hwnd: windows_sys::Win32::Foundation::HWND,
) -> (isize, bool, bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindow, GetWindowLongW, GWL_EXSTYLE, GW_HWNDPREV, WS_EX_TOPMOST,
    };

    unsafe {
        let ex_style = GetWindowLongW(target_hwnd, GWL_EXSTYLE);
        let target_is_topmost = (ex_style & WS_EX_TOPMOST as i32) != 0;
        let mut prev = GetWindow(target_hwnd, GW_HWNDPREV);
        let mut overlay_already_above = false;
        let mut steps = 0usize;
        while !prev.is_null() && (prev == active_hwnd || prev == ping_hwnd) && steps < 32 {
            if prev == overlay_hwnd {
                overlay_already_above = true;
            }
            prev = GetWindow(prev, GW_HWNDPREV);
            steps += 1;
        }
        (prev as isize, target_is_topmost, overlay_already_above)
    }
}

/// Updates a click-through hollow border frame using `SetWindowRgn` (outer minus inner rect) +
/// `SetLayeredWindowAttributes(LWA_ALPHA)` -> 0 bytes DIB churn even at 4K.
#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn update_hollow_region_frame(
    overlay_hwnd: windows_sys::Win32::Foundation::HWND,
    is_ping: bool,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rgb: u32,
    thickness: u32,
    alpha: u8,
    geom_changed: bool,
    z_changed: bool,
    prev_non_overlay_hwnd: isize,
    target_is_topmost: bool,
) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, InvalidateRect, SetWindowRgn, RGN_DIFF,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetLayeredWindowAttributes, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST,
        HWND_TOP, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
        WS_EX_TOPMOST,
    };

    if w <= 0 || h <= 0 || w > 8192 || h > 8192 {
        return;
    }

    let colorref = rgb_to_colorref(rgb);
    if is_ping {
        PING_FRAME_COLORREF.store(colorref, Ordering::Release);
    } else {
        ACTIVE_FRAME_COLORREF.store(colorref, Ordering::Release);
    }

    let thick = (thickness as i32).clamp(2, 8);
    unsafe {
        if geom_changed {
            let outer = CreateRectRgn(0, 0, w, h);
            let inner = CreateRectRgn(thick, thick, (w - thick).max(thick), (h - thick).max(thick));
            if !outer.is_null() && !inner.is_null() {
                CombineRgn(outer, outer, inner, RGN_DIFF);
                DeleteObject(inner);
                // SetWindowRgn takes ownership of `outer` on success.
                if SetWindowRgn(overlay_hwnd, outer, 1) == 0 {
                    DeleteObject(outer);
                }
            } else {
                if !outer.is_null() {
                    DeleteObject(outer);
                }
                if !inner.is_null() {
                    DeleteObject(inner);
                }
            }
        }
        if geom_changed || z_changed {
            let overlay_is_topmost =
                (GetWindowLongW(overlay_hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST as i32) != 0;
            if !target_is_topmost && overlay_is_topmost {
                SetWindowPos(
                    overlay_hwnd,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            } else if target_is_topmost && !overlay_is_topmost {
                SetWindowPos(
                    overlay_hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }

            let insert_after = if target_is_topmost {
                if prev_non_overlay_hwnd != 0 {
                    prev_non_overlay_hwnd as HWND
                } else {
                    HWND_TOPMOST
                }
            } else if prev_non_overlay_hwnd == 0
                || (GetWindowLongW(prev_non_overlay_hwnd as HWND, GWL_EXSTYLE)
                    & WS_EX_TOPMOST as i32)
                    != 0
            {
                HWND_TOP
            } else {
                prev_non_overlay_hwnd as HWND
            };

            let flags = if geom_changed {
                SWP_NOACTIVATE | SWP_SHOWWINDOW
            } else {
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW
            };
            SetWindowPos(overlay_hwnd, insert_after, x, y, w, h, flags);
        }
        SetLayeredWindowAttributes(overlay_hwnd, 0, alpha, LWA_ALPHA);
        InvalidateRect(overlay_hwnd, std::ptr::null(), 0);
    }
}

#[cfg(windows)]
std::thread_local! {
    static OVERLAY_BRUSH_CACHE: std::cell::RefCell<[Option<(u32, isize)>; 2]> =
        const { std::cell::RefCell::new([None, None]) };
}

#[cfg(windows)]
fn get_or_create_overlay_brush(is_ping: bool, colorref: u32) -> isize {
    use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject};
    let slot = usize::from(is_ping);
    OVERLAY_BRUSH_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some((cached_color, cached_brush)) = cache[slot]
            && cached_color == colorref
            && cached_brush != 0
        {
            return cached_brush;
        }
        unsafe {
            if let Some((_, old_brush)) = cache[slot]
                && old_brush != 0
            {
                DeleteObject(old_brush as _);
            }
            let new_brush = CreateSolidBrush(colorref) as isize;
            cache[slot] = if new_brush != 0 {
                Some((colorref, new_brush))
            } else {
                None
            };
            new_brush
        }
    })
}

#[cfg(windows)]
fn destroy_overlay_brushes() {
    use windows_sys::Win32::Graphics::Gdi::DeleteObject;
    OVERLAY_BRUSH_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        for entry in cache.iter_mut() {
            if let Some((_, brush)) = entry.take()
                && brush != 0
            {
                unsafe {
                    DeleteObject(brush as _);
                }
            }
        }
    });
}

#[cfg(windows)]
unsafe extern "system" fn overlay_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, FillRect, PAINTSTRUCT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, GetClientRect, HTTRANSPARENT, MA_NOACTIVATE, WM_ERASEBKGND,
        WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT,
    };
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_ERASEBKGND => 1,
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_null() {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                let is_ping = hwnd as isize == PING_OVERLAY_HWND.load(Ordering::Acquire);
                let colorref = if is_ping {
                    PING_FRAME_COLORREF.load(Ordering::Acquire)
                } else {
                    ACTIVE_FRAME_COLORREF.load(Ordering::Acquire)
                };
                let brush = get_or_create_overlay_brush(is_ping, colorref);
                if brush != 0 {
                    FillRect(hdc, &rc, brush as _);
                }
                EndPaint(hwnd, &ps);
            }
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(windows)]
fn create_overlay_hwnd(class_name: &[u16]) -> windows_sys::Win32::Foundation::HWND {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TRANSPARENT, WS_POPUP,
    };
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    }
}

#[cfg(windows)]
fn run_overlay_loop() {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyWindow, DispatchMessageW, GetMessageW, KillTimer, PeekMessageW, RegisterClassW,
        SetTimer, ShowWindow, TranslateMessage, PM_NOREMOVE, SW_HIDE, WM_QUIT, WM_TIMER, WM_USER,
        WNDCLASSW,
    };

    unsafe {
        let mut msg = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        OVERLAY_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);

        let class_name: Vec<u16> = "DTSyncBorderOverlayClass\0".encode_utf16().collect();
        let hinst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let active_hwnd = create_overlay_hwnd(&class_name);
        let ping_hwnd = create_overlay_hwnd(&class_name);
        if active_hwnd.is_null() {
            if !ping_hwnd.is_null() {
                DestroyWindow(ping_hwnd);
            }
            OVERLAY_THREAD_ID.store(0, Ordering::Release);
            OVERLAY_THREAD_STARTED.store(false, Ordering::Release);
            return;
        }
        ACTIVE_OVERLAY_HWND.store(active_hwnd as isize, Ordering::Release);
        PING_OVERLAY_HWND.store(ping_hwnd as isize, Ordering::Release);
        super::focus::apply_capture_privacy_to_hwnd(active_hwnd as isize);
        if !ping_hwnd.is_null() {
            super::focus::apply_capture_privacy_to_hwnd(ping_hwnd as isize);
        }

        // Timer runs ONLY while at least one border is active/visible -> 0 wakes/sec when idle!
        type ActiveOverlayState = (i32, i32, i32, i32, u32, u32, isize, bool);
        type PingOverlayState = (i32, i32, i32, i32, u32, u8, isize, bool);
        let mut timer_active = false;
        let mut last_active_state: Option<ActiveOverlayState> = None;
        let mut last_ping_state: Option<PingOverlayState> = None;
        let mut last_privacy = super::focus::is_streamer_privacy_enabled();

        let sync_overlays = |last_active: &mut Option<ActiveOverlayState>,
                             last_ping: &mut Option<PingOverlayState>,
                             t_active: &mut bool,
                             prev_privacy: &mut bool| {
            let cur_privacy = super::focus::is_streamer_privacy_enabled();
            if cur_privacy != *prev_privacy {
                super::focus::apply_capture_privacy_to_hwnd(active_hwnd as isize);
                if !ping_hwnd.is_null() {
                    super::focus::apply_capture_privacy_to_hwnd(ping_hwnd as isize);
                }
                *prev_privacy = cur_privacy;
            }

            let enabled = OVERLAY_ENABLED.load(Ordering::Acquire);
            let target = active_target_cell()
                .lock()
                .map(|g| *g)
                .unwrap_or_default();
            let mut need_timer = false;

            if enabled && target.hwnd != 0 {
                if let Some((x, y, w, h)) = get_visible_window_rect(target.hwnd as HWND) {
                    need_timer = true;
                    let (prev_non_overlay, target_is_topmost, overlay_already_above) =
                        find_target_z_order(target.hwnd as HWND, active_hwnd, active_hwnd, ping_hwnd);
                    let state = (
                        x,
                        y,
                        w,
                        h,
                        target.rgb,
                        target.thickness,
                        prev_non_overlay,
                        target_is_topmost,
                    );
                    if *last_active != Some(state) || !overlay_already_above {
                        let geom_changed = last_active
                            .map(|(lx, ly, lw, lh, _, lt, _, _)| {
                                (lx, ly, lw, lh, lt) != (x, y, w, h, target.thickness)
                            })
                            .unwrap_or(true);
                        let z_changed = !overlay_already_above
                            || last_active
                                .map(|(_, _, _, _, _, _, lprev, ltop)| {
                                    (lprev, ltop) != (prev_non_overlay, target_is_topmost)
                                })
                                .unwrap_or(true);
                        update_hollow_region_frame(
                            active_hwnd,
                            false,
                            x,
                            y,
                            w,
                            h,
                            target.rgb,
                            target.thickness,
                            230,
                            geom_changed,
                            z_changed,
                            prev_non_overlay,
                            target_is_topmost,
                        );
                        *last_active = Some(state);
                    }
                } else if last_active.is_some() {
                    ShowWindow(active_hwnd, SW_HIDE);
                    *last_active = None;
                }
            } else if last_active.is_some() {
                ShowWindow(active_hwnd, SW_HIDE);
                *last_active = None;
            }

            if !ping_hwnd.is_null() {
                let now = std::time::Instant::now();
                let ping_snap = ping_target_cell().lock().ok().map(|mut g| {
                    if let Some(until) = g.1
                        && now >= until
                    {
                        g.0 = OverlayTarget::default();
                        g.1 = None;
                    }
                    *g
                });
                if let Some((ptarget, Some(until))) = ping_snap
                    && ptarget.hwnd != 0
                {
                    if let Some((x, y, w, h)) = get_visible_window_rect(ptarget.hwnd as HWND)
                        && !is_rect_occluded_by_foreground(ptarget.hwnd, x, y, w, h)
                    {
                        need_timer = true;
                        let rem_ms = until.saturating_duration_since(now).as_millis() as u64;
                        let alpha = if rem_ms < 400 {
                            ((rem_ms * 240) / 400).clamp(40, 240) as u8
                        } else {
                            240u8
                        };
                        let (prev_non_overlay, target_is_topmost, overlay_already_above) =
                            find_target_z_order(
                                ptarget.hwnd as HWND,
                                ping_hwnd,
                                active_hwnd,
                                ping_hwnd,
                            );
                        let state = (
                            x,
                            y,
                            w,
                            h,
                            ptarget.rgb,
                            alpha,
                            prev_non_overlay,
                            target_is_topmost,
                        );
                        if *last_ping != Some(state) || !overlay_already_above {
                            let geom_changed = last_ping
                                .map(|(lx, ly, lw, lh, _, _, _, _)| (lx, ly, lw, lh) != (x, y, w, h))
                                .unwrap_or(true);
                            let z_changed = !overlay_already_above
                                || last_ping
                                    .map(|(_, _, _, _, _, _, lprev, ltop)| {
                                        (lprev, ltop) != (prev_non_overlay, target_is_topmost)
                                    })
                                    .unwrap_or(true);
                            update_hollow_region_frame(
                                ping_hwnd,
                                true,
                                x,
                                y,
                                w,
                                h,
                                ptarget.rgb,
                                ptarget.thickness,
                                alpha,
                                geom_changed,
                                z_changed,
                                prev_non_overlay,
                                target_is_topmost,
                            );
                            *last_ping = Some(state);
                        }
                    } else if last_ping.is_some() {
                        ShowWindow(ping_hwnd, SW_HIDE);
                        *last_ping = None;
                    }
                } else if last_ping.is_some() {
                    ShowWindow(ping_hwnd, SW_HIDE);
                    *last_ping = None;
                }
            }

            if need_timer && !*t_active {
                SetTimer(active_hwnd, 1, 80, None);
                *t_active = true;
            } else if !need_timer && *t_active {
                KillTimer(active_hwnd, 1);
                *t_active = false;
            }
        };

        sync_overlays(
            &mut last_active_state,
            &mut last_ping_state,
            &mut timer_active,
            &mut last_privacy,
        );

        while !OVERLAY_SHUTDOWN.load(Ordering::Acquire)
            && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
        {
            if msg.message == WM_TIMER || msg.message == WM_USER + 11 {
                sync_overlays(
                    &mut last_active_state,
                    &mut last_ping_state,
                    &mut timer_active,
                    &mut last_privacy,
                );
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message == WM_QUIT {
                break;
            }
        }

        if timer_active {
            KillTimer(active_hwnd, 1);
        }
        ACTIVE_OVERLAY_HWND.store(0, Ordering::Release);
        PING_OVERLAY_HWND.store(0, Ordering::Release);
        DestroyWindow(active_hwnd);
        if !ping_hwnd.is_null() {
            DestroyWindow(ping_hwnd);
        }
        destroy_overlay_brushes();
        OVERLAY_THREAD_ID.store(0, Ordering::Release);
        OVERLAY_THREAD_STARTED.store(false, Ordering::Release);
    }
}
