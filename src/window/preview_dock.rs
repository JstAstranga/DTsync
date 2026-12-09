//! Opt-in Live Zero-CPU Miniature Switcher Dock (EVE-O Preview style) using Windows DWM Thumbnails.
//!
//! Uses `DwmRegisterThumbnail` + `DwmQueryThumbnailSourceSize` + `DwmUpdateThumbnailProperties`
//! to composite live 60 FPS GPU miniatures of every open `scrcpy` DOFUS Touch window at 0% extra
//! CPU, preserving true aspect ratio, DPI scaling, work-area clamping, double-buffered zero-flicker
//! painting, zero GDI churn, zero reentrant mutex risk, and Streamer Privacy (`WDA_EXCLUDEFROMCAPTURE`).
//! Strictly opt-in (`dtsync_live_preview_dock = false` by default). 1 human click = 1 window focus.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

static PREVIEW_DOCK_ENABLED: AtomicBool = AtomicBool::new(false);
static PREVIEW_DOCK_STARTED: AtomicBool = AtomicBool::new(false);
static PREVIEW_DOCK_SHUTDOWN: AtomicBool = AtomicBool::new(false);
static PREVIEW_DOCK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static PINGED_PID_UNTIL: OnceLock<Mutex<(u32, Option<std::time::Instant>)>> = OnceLock::new();

fn pinged_pid_cell() -> &'static Mutex<(u32, Option<std::time::Instant>)> {
    PINGED_PID_UNTIL.get_or_init(|| Mutex::new((0, None)))
}

pub fn is_preview_dock_enabled() -> bool {
    PREVIEW_DOCK_ENABLED.load(Ordering::Acquire)
}

pub fn set_preview_dock_enabled(enabled: bool) {
    PREVIEW_DOCK_ENABLED.store(enabled, Ordering::Release);
    if enabled {
        PREVIEW_DOCK_SHUTDOWN.store(false, Ordering::Release);
        ensure_preview_dock_thread();
    }
    notify_dock_thread();
}

pub fn refresh_preview_dock_privacy_affinity() {
    notify_dock_thread();
}

/// Highlights a thumbnail card in the live dock briefly when passive WASAPI audio metering
/// detects a sound spike on `pid`.
pub fn pulse_audio_ping_for_pid(pid: u32, duration_ms: u64) {
    if !PREVIEW_DOCK_ENABLED.load(Ordering::Acquire) || pid == 0 {
        return;
    }
    let until = std::time::Instant::now() + std::time::Duration::from_millis(duration_ms.clamp(400, 5000));
    if let Ok(mut g) = pinged_pid_cell().lock() {
        *g = (pid, Some(until));
    }
    notify_dock_thread();
}

pub fn shutdown_preview_dock() {
    PREVIEW_DOCK_SHUTDOWN.store(true, Ordering::SeqCst);
    PREVIEW_DOCK_ENABLED.store(false, Ordering::Release);
    #[cfg(windows)]
    {
        let tid = PREVIEW_DOCK_THREAD_ID.load(Ordering::Acquire);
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
fn notify_dock_thread() {
    let tid = PREVIEW_DOCK_THREAD_ID.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                tid,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_USER + 21,
                0,
                0,
            );
        }
    }
}

#[cfg(not(windows))]
fn notify_dock_thread() {}

pub fn notify_preview_dock() {
    if is_preview_dock_enabled() {
        notify_dock_thread();
    }
}

#[cfg(not(windows))]
fn ensure_preview_dock_thread() {}

#[cfg(windows)]
fn ensure_preview_dock_thread() {
    if PREVIEW_DOCK_SHUTDOWN.load(Ordering::Acquire) {
        return;
    }
    if PREVIEW_DOCK_STARTED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let res = std::thread::Builder::new()
        .name("dtsync-dwm-preview-dock".to_string())
        .spawn(run_preview_dock_loop);
    if res.is_err() {
        PREVIEW_DOCK_STARTED.store(false, Ordering::Release);
    }
}

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct DockMetrics {
    thumb_w: i32,
    thumb_h: i32,
    header_h: i32,
    label_h: i32,
    pad: i32,
    font_px: i32,
}

#[cfg(windows)]
impl DockMetrics {
    fn for_dpi(dpi: u32) -> Self {
        let scale = (dpi.clamp(96, 288) as f32) / 96.0;
        let s = |v: i32| ((v as f32) * scale).round() as i32;
        Self {
            thumb_w: s(168),
            thumb_h: s(96),
            header_h: s(24),
            label_h: s(22),
            pad: s(8),
            font_px: s(12),
        }
    }

    fn fit_to_width(self, count: usize, max_w: i32) -> Self {
        let n = count.clamp(1, 8) as i32;
        let raw_w = self.pad + n * (self.thumb_w + self.pad);
        if max_w <= 0 || raw_w <= max_w {
            return self;
        }
        let ratio = (max_w as f32) / (raw_w as f32);
        let pad = (((self.pad as f32) * ratio).floor() as i32).max(2);
        let avail_cards = (max_w - (n + 1) * pad).max(n * 32);
        let thumb_w = (avail_cards / n).max(32).min(self.thumb_w);
        let thumb_h = ((thumb_w * self.thumb_h) / self.thumb_w.max(1)).max(24);
        Self {
            thumb_w,
            thumb_h,
            header_h: self.header_h,
            label_h: self.label_h,
            pad,
            font_px: self.font_px,
        }
    }

    fn dock_dimensions(self, count: usize, max_w: i32) -> (i32, i32) {
        let m = self.fit_to_width(count, max_w);
        let n = count.clamp(1, 8) as i32;
        let width = m.pad + n * (m.thumb_w + m.pad);
        let clamped_w = if max_w > 0 { width.min(max_w) } else { width };
        let height = m.header_h + m.pad + m.thumb_h + m.label_h + m.pad;
        (clamped_w, height)
    }
}

#[cfg(windows)]
#[derive(Clone, PartialEq, Eq)]
struct DockSlot {
    source_hwnd: isize,
    label: String,
    thumb: isize,
    card_left: i32,
    card_right: i32,
    is_foreground: bool,
    is_pinged: bool,
}

#[cfg(windows)]
static DOCK_SLOTS: OnceLock<Mutex<(DockMetrics, Vec<DockSlot>)>> = OnceLock::new();

#[cfg(windows)]
fn dock_slots_cell() -> &'static Mutex<(DockMetrics, Vec<DockSlot>)> {
    DOCK_SLOTS.get_or_init(|| Mutex::new((DockMetrics::for_dpi(96), Vec::new())))
}

#[cfg(windows)]
struct CachedGdi {
    bg_brush: isize,
    header_brush: isize,
    border_brush: isize,
    active_brush: isize,
    ping_brush: isize,
    card_bg: isize,
    font: isize,
    font_px: i32,
}

#[cfg(windows)]
std::thread_local! {
    static DOCK_GDI: std::cell::RefCell<Option<CachedGdi>> = const { std::cell::RefCell::new(None) };
}

#[cfg(windows)]
fn ensure_dock_gdi(font_px: i32) {
    use windows_sys::Win32::Graphics::Gdi::{CreateFontW, CreateSolidBrush, DeleteObject};
    DOCK_GDI.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(ref existing) = *borrow {
            if existing.font_px == font_px {
                return;
            }
            unsafe {
                if existing.font != 0 {
                    DeleteObject(existing.font as _);
                }
            }
        }
        unsafe {
            let font_face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
            let hfont = CreateFontW(
                -font_px,
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                font_face.as_ptr(),
            );
            if let Some(ref mut existing) = *borrow {
                existing.font = hfont as isize;
                existing.font_px = font_px;
            } else {
                *borrow = Some(CachedGdi {
                    bg_brush: CreateSolidBrush(0x001B_1411) as isize,
                    header_brush: CreateSolidBrush(0x0024_1C17) as isize,
                    border_brush: CreateSolidBrush(0x003D_3028) as isize,
                    active_brush: CreateSolidBrush(0x0090_C92C) as isize,
                    ping_brush: CreateSolidBrush(0x0024_BFFF) as isize,
                    card_bg: CreateSolidBrush(0x0014_100D) as isize,
                    font: hfont as isize,
                    font_px,
                });
            }
        }
    });
}

#[cfg(windows)]
fn destroy_dock_gdi() {
    use windows_sys::Win32::Graphics::Gdi::DeleteObject;
    DOCK_GDI.with(|cell| {
        if let Some(g) = cell.borrow_mut().take() {
            unsafe {
                for h in [
                    g.bg_brush,
                    g.header_brush,
                    g.border_brush,
                    g.active_brush,
                    g.ping_brush,
                    g.card_bg,
                    g.font,
                ] {
                    if h != 0 {
                        DeleteObject(h as _);
                    }
                }
            }
        }
    });
}

#[cfg(windows)]
fn short_slot_label(title: &str, idx: usize) -> String {
    let clean = title.strip_prefix("DTSync - ").unwrap_or(title).trim();
    if clean.is_empty() {
        format!("F{}", idx + 1)
    } else if clean.chars().count() > 22 {
        let mut s: String = clean.chars().take(21).collect();
        s.push('…');
        s
    } else {
        clean.to_string()
    }
}

/// Computes an aspect-ratio-preserving destination rectangle centered inside `(left, top, right, bottom)`.
pub fn fit_rect_preserving_aspect(
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    src_w: i32,
    src_h: i32,
) -> (i32, i32, i32, i32) {
    let box_w = (right - left).max(1);
    let box_h = (bottom - top).max(1);
    if src_w <= 0 || src_h <= 0 {
        return (left, top, right, bottom);
    }
    let scale = (box_w as f64 / src_w as f64).min(box_h as f64 / src_h as f64);
    let fit_w = ((src_w as f64 * scale).round() as i32).clamp(1, box_w);
    let fit_h = ((src_h as f64 * scale).round() as i32).clamp(1, box_h);
    let dx = (box_w - fit_w) / 2;
    let dy = (box_h - fit_h) / 2;
    (left + dx, top + dy, left + dx + fit_w, top + dy + fit_h)
}

#[cfg(windows)]
static DOCK_CLICK_FOCUS_TX: OnceLock<std::sync::mpsc::SyncSender<isize>> = OnceLock::new();

#[cfg(windows)]
fn dispatch_dock_click_focus(target_hwnd: isize) {
    let tx = DOCK_CLICK_FOCUS_TX.get_or_init(|| {
        let (sender, receiver) = std::sync::mpsc::sync_channel::<isize>(8);
        let _ = std::thread::Builder::new()
            .name("dtsync-dock-click-focus".to_string())
            .spawn(move || {
                while let Ok(mut hwnd) = receiver.recv() {
                    while let Ok(newer) = receiver.try_recv() {
                        hwnd = newer;
                    }
                    super::focus::focus_window(hwnd);
                }
            });
        sender
    });
    let _ = tx.try_send(target_hwnd);
}

#[cfg(windows)]
unsafe extern "system" fn preview_dock_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        DrawTextW, EndPaint, FillRect, FrameRect, SelectObject, SetBkMode, SetTextColor,
        DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT, SRCCOPY,
        TRANSPARENT,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, GetClientRect, SendMessageW, HTCAPTION, MA_NOACTIVATE, WM_ERASEBKGND,
        WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_NCLBUTTONDOWN, WM_PAINT,
    };

    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_ERASEBKGND => 1,
        WM_LBUTTONDOWN => {
            let x = ((lparam as i32) & 0xFFFF) as i16 as i32;
            let y = (((lparam as i32) >> 16) & 0xFFFF) as i16 as i32;
            let (header_h, clicked_hwnd) = dock_slots_cell()
                .lock()
                .ok()
                .map(|guard| {
                    let h = guard.0.header_h;
                    let target = guard
                        .1
                        .iter()
                        .find(|s| x >= s.card_left && x <= s.card_right)
                        .map(|s| s.source_hwnd);
                    (h, target)
                })
                .unwrap_or((24, None));
            if y <= header_h {
                unsafe {
                    ReleaseCapture();
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                }
                return 0;
            }
            if let Some(target_hwnd) = clicked_hwnd {
                // Focus via persistent worker so AttachThreadInput never blocks dock UI or spawns per-click threads
                dispatch_dock_click_focus(target_hwnd);
            }
            0
        }
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_null() {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);

                // Snapshot outside painting so WndProc never holds the lock longer than a clone
                let (metrics, slots) = dock_slots_cell()
                    .lock()
                    .ok()
                    .map(|g| (g.0, g.1.clone()))
                    .unwrap_or_else(|| (DockMetrics::for_dpi(96), Vec::new()));

                ensure_dock_gdi(metrics.font_px);

                let mem_dc = CreateCompatibleDC(hdc);
                let mem_bmp = if !mem_dc.is_null() {
                    CreateCompatibleBitmap(hdc, w, h)
                } else {
                    std::ptr::null_mut()
                };
                let (paint_dc, old_bmp) = if !mem_dc.is_null() && !mem_bmp.is_null() {
                    (mem_dc, SelectObject(mem_dc, mem_bmp))
                } else {
                    (hdc, std::ptr::null_mut())
                };

                DOCK_GDI.with(|cell| {
                    let borrow = cell.borrow();
                    let Some(ref g) = *borrow else { return };

                    FillRect(paint_dc, &rc, g.bg_brush as _);
                    let hdr_rc = RECT {
                        left: 0,
                        top: 0,
                        right: rc.right,
                        bottom: metrics.header_h,
                    };
                    FillRect(paint_dc, &hdr_rc, g.header_brush as _);
                    FrameRect(paint_dc, &rc, g.border_brush as _);

                    let old_font = if g.font != 0 {
                        SelectObject(paint_dc, g.font as _)
                    } else {
                        std::ptr::null_mut()
                    };
                    SetBkMode(paint_dc, TRANSPARENT as i32);

                    SetTextColor(paint_dc, 0x00C8_B8A8);
                    let mut hdr_txt: Vec<u16> =
                        "DTSync · Aperçu Live (cliquer pour basculer)".encode_utf16().collect();
                    let mut hdr_text_rc = RECT {
                        left: metrics.pad,
                        top: 0,
                        right: rc.right - metrics.pad,
                        bottom: metrics.header_h,
                    };
                    DrawTextW(
                        paint_dc,
                        hdr_txt.as_mut_ptr(),
                        hdr_txt.len() as i32,
                        &mut hdr_text_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );

                    for slot in &slots {
                        let card_rc = RECT {
                            left: slot.card_left - 2,
                            top: metrics.header_h + metrics.pad - 2,
                            right: slot.card_right + 2,
                            bottom: metrics.header_h + metrics.pad + metrics.thumb_h + metrics.label_h + 2,
                        };
                        FillRect(paint_dc, &card_rc, g.card_bg as _);
                        let frame_b = if slot.is_pinged {
                            g.ping_brush
                        } else if slot.is_foreground {
                            g.active_brush
                        } else {
                            g.border_brush
                        };
                        FrameRect(paint_dc, &card_rc, frame_b as _);

                        let mut lbl_rc = RECT {
                            left: slot.card_left + 2,
                            top: metrics.header_h + metrics.pad + metrics.thumb_h + 1,
                            right: slot.card_right - 2,
                            bottom: metrics.header_h + metrics.pad + metrics.thumb_h + metrics.label_h,
                        };
                        SetTextColor(
                            paint_dc,
                            if slot.is_pinged {
                                0x0024_BFFF
                            } else if slot.is_foreground {
                                0x0090_C92C
                            } else {
                                0x00F2_EAE4
                            },
                        );
                        let mut lbl_w: Vec<u16> = slot.label.encode_utf16().collect();
                        DrawTextW(
                            paint_dc,
                            lbl_w.as_mut_ptr(),
                            lbl_w.len() as i32,
                            &mut lbl_rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }

                    if !old_font.is_null() {
                        SelectObject(paint_dc, old_font);
                    }
                });

                if !mem_dc.is_null() && !mem_bmp.is_null() {
                    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
                    SelectObject(mem_dc, old_bmp);
                    DeleteObject(mem_bmp);
                    DeleteDC(mem_dc);
                } else {
                    if !mem_bmp.is_null() {
                        DeleteObject(mem_bmp);
                    }
                    if !mem_dc.is_null() {
                        DeleteDC(mem_dc);
                    }
                }

                EndPaint(hwnd, &ps);
            }
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(windows)]
fn clear_all_thumbnails() {
    use windows_sys::Win32::Graphics::Dwm::DwmUnregisterThumbnail;
    // Drain thumbs under lock, unregister OUTSIDE lock to guarantee zero reentrant deadlock.
    let to_unregister: Vec<isize> = dock_slots_cell()
        .lock()
        .ok()
        .map(|mut guard| guard.1.drain(..).map(|s| s.thumb).filter(|&t| t != 0).collect())
        .unwrap_or_default();
    for thumb in to_unregister {
        unsafe {
            let _ = DwmUnregisterThumbnail(thumb);
        }
    }
}

#[cfg(windows)]
pub fn read_window_dpi(hwnd: isize) -> u32 {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        GetDC, GetDeviceCaps, MonitorFromWindow, ReleaseDC, HMONITOR, LOGPIXELSX,
        MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleHandleW, GetProcAddress, LoadLibraryW,
    };

    type GetDpiForWindowFn = unsafe extern "system" fn(HWND) -> u32;
    type GetDpiForMonitorFn =
        unsafe extern "system" fn(HMONITOR, i32, *mut u32, *mut u32) -> i32;

    struct DpiProcs {
        get_dpi_for_window: Option<GetDpiForWindowFn>,
        get_dpi_for_monitor: Option<GetDpiForMonitorFn>,
    }

    static DPI_PROCS: OnceLock<DpiProcs> = OnceLock::new();
    let procs = DPI_PROCS.get_or_init(|| unsafe {
        let user32_name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        let h_user32 = GetModuleHandleW(user32_name.as_ptr());
        let get_dpi_for_window = if !h_user32.is_null() {
            GetProcAddress(h_user32, c"GetDpiForWindow".as_ptr().cast())
                .map(|p| std::mem::transmute::<_, GetDpiForWindowFn>(p))
        } else {
            None
        };

        let shcore_name: Vec<u16> = "shcore.dll\0".encode_utf16().collect();
        let mut h_shcore = GetModuleHandleW(shcore_name.as_ptr());
        if h_shcore.is_null() {
            h_shcore = LoadLibraryW(shcore_name.as_ptr());
        }
        let get_dpi_for_monitor = if !h_shcore.is_null() {
            GetProcAddress(h_shcore, c"GetDpiForMonitor".as_ptr().cast())
                .map(|p| std::mem::transmute::<_, GetDpiForMonitorFn>(p))
        } else {
            None
        };

        DpiProcs {
            get_dpi_for_window,
            get_dpi_for_monitor,
        }
    });

    unsafe {
        if hwnd != 0
            && let Some(get_dpi) = procs.get_dpi_for_window
        {
            let dpi = get_dpi(hwnd as HWND);
            if dpi > 0 {
                return dpi.max(96);
            }
        }

        if let Some(get_mon_dpi) = procs.get_dpi_for_monitor {
            let hmon = MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_null() {
                let mut dpi_x: u32 = 0;
                let mut dpi_y: u32 = 0;
                if get_mon_dpi(hmon, 0, &mut dpi_x, &mut dpi_y) == 0 && dpi_x > 0 {
                    return dpi_x.max(96);
                }
            }
        }

        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return 96;
        }
        let dpi = GetDeviceCaps(dc, LOGPIXELSX as i32);
        ReleaseDC(std::ptr::null_mut(), dc);
        if dpi > 0 { (dpi as u32).max(96) } else { 96 }
    }
}

#[cfg(not(windows))]
pub fn read_window_dpi(_hwnd: isize) -> u32 {
    96
}

#[cfg(windows)]
fn run_preview_dock_loop() {
    use windows_sys::Win32::Foundation::{HWND, RECT, SIZE};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
        DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY,
        DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    };
    use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, GetForegroundWindow, GetMessageW,
        GetWindowRect, KillTimer, LoadCursorW, PeekMessageW, RegisterClassW, SetTimer,
        SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, IDC_ARROW, PM_NOREMOVE,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_QUIT, WM_TIMER, WM_USER,
        WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    unsafe {
        let mut msg = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        PREVIEW_DOCK_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);

        let class_name: Vec<u16> = "DTSyncDwmPreviewDockClass\0".encode_utf16().collect();
        let hinst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(preview_dock_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let (wx, wy, ww, wh) = super::placement::get_work_area();
        let init_metrics = DockMetrics::for_dpi(read_window_dpi(0));
        let (init_w, init_h) = init_metrics.dock_dimensions(1, ww as i32);
        let init_x = wx + (ww as i32 - init_w) / 2;
        let init_y = wy + 12;

        let dock_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            init_x,
            init_y,
            init_w,
            init_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if dock_hwnd.is_null() {
            PREVIEW_DOCK_THREAD_ID.store(0, Ordering::Release);
            PREVIEW_DOCK_STARTED.store(false, Ordering::Release);
            return;
        }
        super::focus::apply_capture_privacy_to_hwnd(dock_hwnd as isize);

        let mut timer_active = false;
        let mut is_visible = false;
        let mut last_size = (init_w, init_h);
        let mut last_privacy = super::focus::is_streamer_privacy_enabled();
        let mut last_thumb_rects: std::collections::HashMap<isize, (i32, i32, i32, i32)> =
            std::collections::HashMap::new();

        let sync_dock = |visible: &mut bool,
                         prev_size: &mut (i32, i32),
                         t_active: &mut bool,
                         prev_privacy: &mut bool,
                         thumb_rects: &mut std::collections::HashMap<isize, (i32, i32, i32, i32)>| {
            let cur_privacy = super::focus::is_streamer_privacy_enabled();
            if cur_privacy != *prev_privacy {
                super::focus::apply_capture_privacy_to_hwnd(dock_hwnd as isize);
                *prev_privacy = cur_privacy;
            }

            if !PREVIEW_DOCK_ENABLED.load(Ordering::Acquire) {
                if *visible {
                    clear_all_thumbnails();
                    thumb_rects.clear();
                    ShowWindow(dock_hwnd, SW_HIDE);
                    *visible = false;
                }
                if *t_active {
                    KillTimer(dock_hwnd, 1);
                    *t_active = false;
                }
                return;
            }

            let (games, _) = super::focus::snapshot_windows();
            if games.is_empty() {
                if *visible {
                    clear_all_thumbnails();
                    thumb_rects.clear();
                    ShowWindow(dock_hwnd, SW_HIDE);
                    *visible = false;
                }
                if *t_active {
                    KillTimer(dock_hwnd, 1);
                    *t_active = false;
                }
                return;
            }

            if !*t_active {
                SetTimer(dock_hwnd, 1, 350, None);
                *t_active = true;
            }

            let (wa_x, wa_y, wa_w, wa_h) = super::placement::get_work_area_for_hwnd(dock_hwnd);
            let capped = &games[..games.len().min(8)];
            let metrics = DockMetrics::for_dpi(read_window_dpi(dock_hwnd as isize))
                .fit_to_width(capped.len(), wa_w as i32);
            let fg = GetForegroundWindow() as isize;
            let now = std::time::Instant::now();
            let active_ping_pid = pinged_pid_cell().lock().ok().and_then(|mut g| {
                if let Some(until) = g.1 {
                    if now < until {
                        return Some(g.0);
                    }
                    *g = (0, None);
                }
                None
            });

            let (target_w, target_h) = metrics.dock_dimensions(capped.len(), wa_w as i32);
            if *prev_size != (target_w, target_h) || !*visible {
                let mut cur_r: RECT = std::mem::zeroed();
                let _ = GetWindowRect(dock_hwnd, &mut cur_r);
                let max_x = wa_x + (wa_w as i32 - target_w).max(0);
                let max_y = wa_y + (wa_h as i32 - target_h).max(0);
                let clamped_x = cur_r.left.clamp(wa_x, max_x);
                let clamped_y = cur_r.top.clamp(wa_y, max_y);
                SetWindowPos(
                    dock_hwnd,
                    HWND_TOPMOST,
                    clamped_x,
                    clamped_y,
                    target_w,
                    target_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                ShowWindow(dock_hwnd, SW_SHOWNOACTIVATE);
                *prev_size = (target_w, target_h);
                *visible = true;
            }

            // Snapshot previous slots under lock, then release BEFORE any DWM IPC!
            let (prev_metrics, prev_slots) = dock_slots_cell()
                .lock()
                .ok()
                .map(|g| (g.0, g.1.clone()))
                .unwrap_or((metrics, Vec::new()));

            let mut old_thumbs: std::collections::HashMap<isize, isize> = prev_slots
                .iter()
                .map(|s| (s.source_hwnd, s.thumb))
                .collect();

            let mut next_slots = Vec::with_capacity(capped.len());
            for (idx, (src_hwnd, title, pid)) in capped.iter().enumerate() {
                let card_left = metrics.pad + (idx as i32) * (metrics.thumb_w + metrics.pad);
                let card_right = card_left + metrics.thumb_w;
                let mut thumb = match old_thumbs.remove(src_hwnd) {
                    Some(existing) if existing != 0 => existing,
                    _ => {
                        let mut h_thumb: isize = 0;
                        if DwmRegisterThumbnail(dock_hwnd, *src_hwnd as HWND, &mut h_thumb) == 0 {
                            h_thumb
                        } else {
                            0
                        }
                    }
                };
                if thumb != 0 {
                    let mut src_sz: SIZE = std::mem::zeroed();
                    let (dl, dt, dr, db) = if DwmQueryThumbnailSourceSize(thumb, &mut src_sz) == 0
                        && src_sz.cx > 0
                        && src_sz.cy > 0
                    {
                        fit_rect_preserving_aspect(
                            card_left,
                            metrics.header_h + metrics.pad,
                            card_right,
                            metrics.header_h + metrics.pad + metrics.thumb_h,
                            src_sz.cx,
                            src_sz.cy,
                        )
                    } else {
                        (
                            card_left,
                            metrics.header_h + metrics.pad,
                            card_right,
                            metrics.header_h + metrics.pad + metrics.thumb_h,
                        )
                    };
                    let rect_key = (dl, dt, dr, db);
                    if thumb_rects.get(&thumb).copied() != Some(rect_key) {
                        let props = DWM_THUMBNAIL_PROPERTIES {
                            dwFlags: DWM_TNP_RECTDESTINATION
                                | DWM_TNP_VISIBLE
                                | DWM_TNP_OPACITY
                                | DWM_TNP_SOURCECLIENTAREAONLY,
                            rcDestination: RECT {
                                left: dl,
                                top: dt,
                                right: dr,
                                bottom: db,
                            },
                            rcSource: RECT {
                                left: 0,
                                top: 0,
                                right: 0,
                                bottom: 0,
                            },
                            opacity: 255,
                            fVisible: 1,
                            fSourceClientAreaOnly: 1,
                        };
                        if DwmUpdateThumbnailProperties(thumb, &props) >= 0 {
                            thumb_rects.insert(thumb, rect_key);
                        } else {
                            thumb_rects.remove(&thumb);
                            let _ = DwmUnregisterThumbnail(thumb);
                            thumb = 0;
                        }
                    }
                }
                next_slots.push(DockSlot {
                    source_hwnd: *src_hwnd,
                    label: short_slot_label(title, idx),
                    thumb,
                    card_left,
                    card_right,
                    is_foreground: *src_hwnd == fg,
                    is_pinged: active_ping_pid == Some(*pid) && *src_hwnd != fg,
                });
            }

            // Unregister any closed-window thumbnails OUTSIDE the lock
            for (_, dead_thumb) in old_thumbs {
                if dead_thumb != 0 {
                    thumb_rects.remove(&dead_thumb);
                    let _ = DwmUnregisterThumbnail(dead_thumb);
                }
            }

            let visual_changed = prev_metrics != metrics || prev_slots != next_slots;
            if let Ok(mut guard) = dock_slots_cell().lock() {
                *guard = (metrics, next_slots);
            }
            if visual_changed {
                InvalidateRect(dock_hwnd, std::ptr::null(), 0);
            }
        };

        let _ = wh;
        sync_dock(
            &mut is_visible,
            &mut last_size,
            &mut timer_active,
            &mut last_privacy,
            &mut last_thumb_rects,
        );

        while !PREVIEW_DOCK_SHUTDOWN.load(Ordering::Acquire)
            && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
        {
            if msg.message == WM_TIMER || msg.message == WM_USER + 21 {
                sync_dock(
                    &mut is_visible,
                    &mut last_size,
                    &mut timer_active,
                    &mut last_privacy,
                    &mut last_thumb_rects,
                );
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message == WM_QUIT {
                break;
            }
        }

        clear_all_thumbnails();
        if timer_active {
            KillTimer(dock_hwnd, 1);
        }
        destroy_dock_gdi();
        DestroyWindow(dock_hwnd);
        PREVIEW_DOCK_THREAD_ID.store(0, Ordering::Release);
        PREVIEW_DOCK_STARTED.store(false, Ordering::Release);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::DockMetrics;

    #[test]
    fn test_dock_dimensions_clamp_at_150_percent_dpi_for_8_windows() {
        let base = DockMetrics::for_dpi(144);
        let (w, h) = base.dock_dimensions(8, 1920);
        assert!(w <= 1920, "dock width {w} must clamp to monitor wa_w=1920");
        assert!(w > 800 && h > 100);

        let fitted = base.fit_to_width(8, 1920);
        let last_card_right = fitted.pad + 7 * (fitted.thumb_w + fitted.pad) + fitted.thumb_w;
        assert!(
            last_card_right + fitted.pad <= w,
            "all 8 cards must fit inside clamped dock width ({last_card_right} vs {w})"
        );
    }
}
