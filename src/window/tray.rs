use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    RestoreMain,
    ToggleMiniHud,
    Quit,
}

static MINIMIZE_TO_TRAY_ENABLED: AtomicBool = AtomicBool::new(false);
static TRAY_LANG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0); // 0=fr, 1=en, 2=es
static USB_CHANGE_NOTIFY: OnceLock<Arc<tokio::sync::Notify>> = OnceLock::new();
static USB_HARDWARE_CHANGED: AtomicBool = AtomicBool::new(true);

pub fn usb_change_notify() -> Arc<tokio::sync::Notify> {
    USB_CHANGE_NOTIFY
        .get_or_init(|| Arc::new(tokio::sync::Notify::new()))
        .clone()
}

pub fn notify_usb_rescan_now() {
    USB_HARDWARE_CHANGED.store(true, Ordering::Release);
    usb_change_notify().notify_one();
}

pub fn take_usb_hardware_changed() -> bool {
    USB_HARDWARE_CHANGED.swap(false, Ordering::AcqRel)
}

pub fn set_minimize_to_tray_enabled(enabled: bool) {
    MINIMIZE_TO_TRAY_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_minimize_to_tray_enabled() -> bool {
    MINIMIZE_TO_TRAY_ENABLED.load(Ordering::Relaxed)
}

pub fn set_tray_lang(lang: &str) {
    let code = match lang.trim().to_ascii_lowercase().as_str() {
        "en" => 1,
        "es" => 2,
        _ => 0,
    };
    TRAY_LANG.store(code, Ordering::Relaxed);
    #[cfg(windows)]
    win_impl::refresh_tray_tooltip();
}

fn tray_labels() -> (&'static str, &'static str, &'static str, &'static str) {
    match TRAY_LANG.load(Ordering::Relaxed) {
        1 => (
            "Show DTSync",
            "Mini-HUD Mode",
            "Quit DTSync",
            "DTSync - Multi-Account DOFUS Touch",
        ),
        2 => (
            "Mostrar DTSync",
            "Modo Mini-HUD",
            "Cerrar DTSync",
            "DTSync - Multicuenta DOFUS Touch",
        ),
        _ => (
            "Afficher DTSync",
            "Mode Mini-HUD",
            "Quitter DTSync",
            "DTSync - Multi-Comptes DOFUS Touch",
        ),
    }
}

#[cfg(windows)]
mod win_impl {
    use super::{
        notify_usb_rescan_now, tray_labels, AtomicBool, AtomicU32, Mutex, OnceLock, Ordering,
        TrayCommand,
    };
    use std::sync::mpsc::{self, SyncSender};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, RegisterClassW,
        RegisterDeviceNotificationW, SetForegroundWindow, TrackPopupMenu, TranslateMessage,
        UnregisterDeviceNotification, LoadIconW, LoadImageW, PostMessageW, PostQuitMessage,
        DBT_DEVICEARRIVAL, DBT_DEVICEREMOVECOMPLETE, DBT_DEVNODES_CHANGED,
        DBT_DEVTYP_DEVICEINTERFACE, DEVICE_NOTIFY_WINDOW_HANDLE, DEV_BROADCAST_DEVICEINTERFACE_W,
        EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND,
        HDEVNOTIFY, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING,
        TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WINEVENT_OUTOFCONTEXT, WM_CLOSE,
        WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_DEVICECHANGE, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_RBUTTONUP, WM_USER, WNDCLASSW,
    };

    const WM_TRAYICON: u32 = WM_USER + 42;
    const CMD_RESTORE: usize = 1001;
    const CMD_MINI_HUD: usize = 1002;
    const CMD_QUIT: usize = 1003;
    const GUID_DEVINTERFACE_USB_DEVICE: GUID = GUID::from_u128(0xA5DCBF10_6530_11D2_901F_00C04FB951ED);

    type TrayHandler = Box<dyn Fn(TrayCommand) + Send + Sync + 'static>;
    static TRAY_HANDLER: OnceLock<Mutex<Option<TrayHandler>>> = OnceLock::new();
    static TRAY_STARTING: AtomicBool = AtomicBool::new(false);
    static TRAY_THREAD_ID: AtomicU32 = AtomicU32::new(0);
    static TRAY_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    static TRAY_OWNED_HICON: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    static TRAY_DEV_NOTIFY: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

    enum WinEventAction {
        Foreground(isize),
        PlacementChanged,
        WindowDestroyed(isize),
    }

    static WIN_EVENT_TX: OnceLock<SyncSender<WinEventAction>> = OnceLock::new();

    fn ensure_win_event_worker() -> &'static SyncSender<WinEventAction> {
        WIN_EVENT_TX.get_or_init(|| {
            let (tx, rx) = mpsc::sync_channel::<WinEventAction>(64);
            let _ = std::thread::Builder::new()
                .name("dtsync-win-event-worker".to_string())
                .spawn(move || {
                    while let Ok(act) = rx.recv() {
                        match act {
                            WinEventAction::Foreground(hwnd) => {
                                crate::window::focus::sync_foreground_effects(hwnd);
                            }
                            WinEventAction::PlacementChanged => {
                                crate::window::placement::schedule_debounced_placement_record();
                            }
                            WinEventAction::WindowDestroyed(hwnd) => {
                                crate::window::focus::unregister_tracked_hwnd(hwnd);
                                crate::window::placement::schedule_debounced_placement_record();
                            }
                        }
                    }
                });
            tx
        })
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        id_child: i32,
        _id_event_thread: u32,
        _dw_ms_event_time: u32,
    ) {
        if id_object != 0 || id_child != 0 || hwnd.is_null() {
            return;
        }
        let h_val = hwnd as isize;
        match event {
            EVENT_SYSTEM_FOREGROUND => {
                if let Some(tx) = WIN_EVENT_TX.get() {
                    let _ = tx.try_send(WinEventAction::Foreground(h_val));
                }
            }
            EVENT_SYSTEM_MOVESIZEEND | EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => {
                if crate::window::focus::is_tracked_hwnd(h_val)
                    && let Some(tx) = WIN_EVENT_TX.get()
                {
                    let _ = tx.try_send(WinEventAction::PlacementChanged);
                }
            }
            EVENT_OBJECT_LOCATIONCHANGE => {
                if crate::window::focus::is_tracked_hwnd(h_val)
                    && let Some(tx) = WIN_EVENT_TX.get()
                {
                    let _ = tx.try_send(WinEventAction::PlacementChanged);
                }
            }
            EVENT_OBJECT_DESTROY => {
                if crate::window::focus::is_tracked_hwnd(h_val)
                    && let Some(tx) = WIN_EVENT_TX.get()
                {
                    let _ = tx.try_send(WinEventAction::WindowDestroyed(h_val));
                }
            }
            _ => {}
        }
    }

    fn emit_cmd(cmd: TrayCommand) {
        if let Some(lock) = TRAY_HANDLER.get()
            && let Ok(guard) = lock.lock()
            && let Some(ref handler) = *guard
        {
            handler(cmd);
        }
    }

    fn show_context_menu(hwnd: HWND) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let (s_open, s_hud, s_quit, _) = tray_labels();
            let lbl_open: Vec<u16> = format!("{}\0", s_open).encode_utf16().collect();
            let lbl_hud: Vec<u16> = format!("{}\0", s_hud).encode_utf16().collect();
            let lbl_quit: Vec<u16> = format!("{}\0", s_quit).encode_utf16().collect();
            AppendMenuW(menu, MF_STRING, CMD_RESTORE, lbl_open.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_MINI_HUD, lbl_hud.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, CMD_QUIT, lbl_quit.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, 0, 0, 0);
            DestroyMenu(menu);
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_DEVICECHANGE => {
                let ev = wparam as u32;
                if ev == DBT_DEVICEARRIVAL
                    || ev == DBT_DEVICEREMOVECOMPLETE
                    || ev == DBT_DEVNODES_CHANGED
                {
                    notify_usb_rescan_now();
                }
                1
            }
            WM_TRAYICON => {
                let mouse_msg = (lparam & 0xFFFF) as u32;
                if mouse_msg == WM_LBUTTONUP || mouse_msg == WM_LBUTTONDBLCLK {
                    emit_cmd(TrayCommand::RestoreMain);
                } else if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_CONTEXTMENU {
                    show_context_menu(hwnd);
                }
                0
            }
            WM_COMMAND => {
                match wparam & 0xFFFF {
                    CMD_RESTORE => emit_cmd(TrayCommand::RestoreMain),
                    CMD_MINI_HUD => emit_cmd(TrayCommand::ToggleMiniHud),
                    CMD_QUIT => emit_cmd(TrayCommand::Quit),
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                    let dev_notify = TRAY_DEV_NOTIFY.swap(0, Ordering::AcqRel);
                    if dev_notify != 0 {
                        UnregisterDeviceNotification(dev_notify as HDEVNOTIFY);
                    }
                    let owned_icon = TRAY_OWNED_HICON.swap(0, Ordering::AcqRel);
                    if owned_icon != 0 {
                        DestroyIcon(owned_icon as HICON);
                    }
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn start_tray_icon<F>(handler: F)
    where
        F: Fn(TrayCommand) + Send + Sync + 'static,
    {
        let cell = TRAY_HANDLER.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = cell.lock() {
            *guard = Some(Box::new(handler));
        }
        if TRAY_THREAD_ID.load(Ordering::Acquire) != 0
            || TRAY_STARTING
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return;
        }
        let _ = ensure_win_event_worker();
        let spawn_res = std::thread::Builder::new()
            .name("dtsync-tray".to_string())
            .spawn(move || unsafe {
                TRAY_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);
                TRAY_STARTING.store(false, Ordering::Release);
                let hinst = GetModuleHandleW(std::ptr::null());
                let class_name: Vec<u16> = "DTSyncTrayWindowClass\0".encode_utf16().collect();
                let mut wc: WNDCLASSW = std::mem::zeroed();
                wc.lpfnWndProc = Some(tray_wnd_proc);
                wc.hInstance = hinst;
                wc.lpszClassName = class_name.as_ptr();
                RegisterClassW(&wc);

                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    TRAY_THREAD_ID.store(0, Ordering::Release);
                    return;
                }
                TRAY_HWND.store(hwnd as isize, Ordering::Release);

                // Register hardware USB interface arrival/removal notifications (WM_DEVICECHANGE)
                let mut dev_filter: DEV_BROADCAST_DEVICEINTERFACE_W = std::mem::zeroed();
                dev_filter.dbcc_size = std::mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32;
                dev_filter.dbcc_devicetype = DBT_DEVTYP_DEVICEINTERFACE;
                dev_filter.dbcc_classguid = GUID_DEVINTERFACE_USB_DEVICE;
                let h_dev_notify = RegisterDeviceNotificationW(
                    hwnd as HANDLE,
                    &dev_filter as *const _ as *const core::ffi::c_void,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                );
                if !h_dev_notify.is_null() {
                    TRAY_DEV_NOTIFY.store(h_dev_notify as isize, Ordering::Release);
                }

                // Event-driven Win32 hooks for instant foreground & window placement tracking (0% idle CPU)
                let hook_fg = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                let hook_move = SetWinEventHook(
                    EVENT_SYSTEM_MOVESIZEEND,
                    EVENT_SYSTEM_MOVESIZEEND,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                let hook_min = SetWinEventHook(
                    EVENT_SYSTEM_MINIMIZESTART,
                    EVENT_SYSTEM_MINIMIZEEND,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                let hook_obj_loc = SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                let hook_obj_destroy = SetWinEventHook(
                    EVENT_OBJECT_DESTROY,
                    EVENT_OBJECT_DESTROY,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if !hook_move.is_null() && !hook_obj_loc.is_null() {
                    crate::window::placement::set_event_driven_placement_active(true);
                } else {
                    crate::window::placement::start_periodic_placement_recorder();
                }

                // MAKEINTRESOURCEW(1) targets the embedded winres application icon resource ID 1.
                let resource_id_one: *const u16 = std::ptr::without_provenance(1);
                let embedded_icon = LoadImageW(
                    hinst,
                    resource_id_one,
                    IMAGE_ICON,
                    16,
                    16,
                    LR_DEFAULTCOLOR,
                );
                let hicon = if !embedded_icon.is_null() {
                    TRAY_OWNED_HICON.store(embedded_icon as isize, Ordering::Release);
                    embedded_icon
                } else {
                    TRAY_OWNED_HICON.store(0, Ordering::Release);
                    LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
                };

                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                nid.uCallbackMessage = WM_TRAYICON;
                nid.hIcon = hicon;
                let (_, _, _, s_tip) = tray_labels();
                let tip: Vec<u16> = s_tip.encode_utf16().collect();
                for (i, ch) in tip.iter().take(nid.szTip.len().saturating_sub(1)).enumerate() {
                    nid.szTip[i] = *ch;
                }
                Shell_NotifyIconW(NIM_ADD, &nid);

                let mut msg = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                crate::window::placement::set_event_driven_placement_active(false);
                for hk in [hook_fg, hook_move, hook_min, hook_obj_loc, hook_obj_destroy] {
                    if !hk.is_null() {
                        UnhookWinEvent(hk);
                    }
                }
                let stray_notify = TRAY_DEV_NOTIFY.swap(0, Ordering::AcqRel);
                if stray_notify != 0 {
                    UnregisterDeviceNotification(stray_notify as HDEVNOTIFY);
                }
                let stray_icon = TRAY_OWNED_HICON.swap(0, Ordering::AcqRel);
                if stray_icon != 0 {
                    DestroyIcon(stray_icon as HICON);
                }
                TRAY_HWND.store(0, Ordering::Release);
                TRAY_THREAD_ID.store(0, Ordering::Release);
            });
        if spawn_res.is_err() {
            TRAY_STARTING.store(false, Ordering::Release);
        }
    }

    pub fn refresh_tray_tooltip() {
        let hwnd_val = TRAY_HWND.load(Ordering::Acquire);
        if hwnd_val == 0 {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd_val as HWND;
            nid.uID = 1;
            nid.uFlags = NIF_TIP;
            let (_, _, _, s_tip) = tray_labels();
            let tip: Vec<u16> = s_tip.encode_utf16().collect();
            for (i, ch) in tip.iter().take(nid.szTip.len().saturating_sub(1)).enumerate() {
                nid.szTip[i] = *ch;
            }
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn shutdown_tray_icon() {
        let hwnd_val = TRAY_HWND.swap(0, Ordering::AcqRel);
        if hwnd_val != 0 {
            unsafe {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd_val as HWND;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
                PostMessageW(hwnd_val as HWND, WM_CLOSE, 0, 0);
            }
        }
    }
}

#[cfg(windows)]
pub use win_impl::{shutdown_tray_icon, start_tray_icon};

#[cfg(not(windows))]
pub fn start_tray_icon<F>(_handler: F)
where
    F: Fn(TrayCommand) + Send + Sync + 'static,
{
}

#[cfg(not(windows))]
pub fn shutdown_tray_icon() {}
