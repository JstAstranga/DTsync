use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    RestoreMain,
    ToggleMiniHud,
    Quit,
}

static MINIMIZE_TO_TRAY_ENABLED: AtomicBool = AtomicBool::new(false);
static TRAY_LANG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0); // 0=fr, 1=en, 2=es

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
    use super::{tray_labels, TrayCommand};
    use super::{AtomicU32, Mutex, OnceLock, Ordering};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON, IDI_APPLICATION,
        IMAGE_ICON, LoadIconW, LoadImageW, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, PostMessageW,
        PostQuitMessage, RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU,
        WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_USER, WNDCLASSW,
    };

    const WM_TRAYICON: u32 = WM_USER + 42;
    const CMD_RESTORE: usize = 1001;
    const CMD_MINI_HUD: usize = 1002;
    const CMD_QUIT: usize = 1003;

    type TrayHandler = Box<dyn Fn(TrayCommand) + Send + Sync + 'static>;
    static TRAY_HANDLER: OnceLock<Mutex<Option<TrayHandler>>> = OnceLock::new();
    static TRAY_THREAD_ID: AtomicU32 = AtomicU32::new(0);
    static TRAY_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    static TRAY_OWNED_HICON: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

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
        if TRAY_THREAD_ID.load(Ordering::Acquire) != 0 {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("dtsync-tray".to_string())
            .spawn(move || unsafe {
                TRAY_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);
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
                let stray_icon = TRAY_OWNED_HICON.swap(0, Ordering::AcqRel);
                if stray_icon != 0 {
                    DestroyIcon(stray_icon as HICON);
                }
                TRAY_HWND.store(0, Ordering::Release);
                TRAY_THREAD_ID.store(0, Ordering::Release);
            });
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
