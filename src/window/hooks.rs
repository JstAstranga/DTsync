use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Condvar, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW,
    PeekMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    WindowFromPoint, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN, WM_USER, WM_XBUTTONDOWN,
};

use super::focus::{
    cycle_next, cycle_prev, cycle_prev_keep_shift, focus_account, is_game_or_dashboard_active,
    is_dtsync_window, is_mirror_window,
};

static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static HOOK_STARTING: AtomicBool = AtomicBool::new(false);
static HOOK_STOPPING: AtomicBool = AtomicBool::new(false);
static HOOK_DONE_SYNC: OnceLock<(Mutex<bool>, Condvar)> = OnceLock::new();

fn hook_done_pair() -> &'static (Mutex<bool>, Condvar) {
    HOOK_DONE_SYNC.get_or_init(|| (Mutex::new(true), Condvar::new()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    TogglePip,
    ScreenshotClipboard,
}

type QuickActionHandler = Box<dyn Fn(QuickAction) + Send + Sync + 'static>;
static QUICK_ACTION_HANDLER: OnceLock<Mutex<Option<QuickActionHandler>>> = OnceLock::new();

pub fn set_quick_action_handler<F>(handler: F)
where
    F: Fn(QuickAction) + Send + Sync + 'static,
{
    let cell = QUICK_ACTION_HANDLER.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(Box::new(handler));
    }
}

pub fn is_quick_shortcut_match(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<QuickAction> {
    if !ctrl || !shift || alt {
        return None;
    }
    match vk {
        0x50 => Some(QuickAction::TogglePip),           // Ctrl+Shift+P
        0x53 => Some(QuickAction::ScreenshotClipboard), // Ctrl+Shift+S
        _ => None,
    }
}

enum HookAction {
    CycleNext,
    CyclePrev,
    CyclePrevKeepShift,
    FocusSlot(u32),
    Quick(QuickAction),
}

static HOOK_WORKER_TX: OnceLock<SyncSender<HookAction>> = OnceLock::new();

fn ensure_hook_worker() -> &'static SyncSender<HookAction> {
    HOOK_WORKER_TX.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel::<HookAction>(16);
        let _ = std::thread::Builder::new()
            .name("dtsync-hook-focus-worker".to_string())
            .spawn(move || {
                while let Ok(act) = receiver.recv() {
                    match act {
                        HookAction::CycleNext => cycle_next(),
                        HookAction::CyclePrev => cycle_prev(),
                        HookAction::CyclePrevKeepShift => cycle_prev_keep_shift(),
                        HookAction::FocusSlot(slot) => focus_account(slot),
                        HookAction::Quick(qa) => {
                            if let Some(cell) = QUICK_ACTION_HANDLER.get()
                                && let Ok(guard) = cell.lock()
                                && let Some(ref handler) = *guard
                            {
                                handler(qa);
                            }
                        }
                    }
                }
            });
        sender
    })
}

fn dispatch_hook_action(action: HookAction) {
    let _ = ensure_hook_worker().try_send(action);
}

// Customizable cycle hotkey VK code (default: 0xDE = '²' on French AZERTY)
static CYCLE_HOTKEY_VK: AtomicU32 = AtomicU32::new(0xDE);

// Customizable direct slot hotkeys (default: F1=0x70 .. F8=0x77)
static SLOT_HOTKEYS_VK: [AtomicU32; 8] = [
    AtomicU32::new(0x70),
    AtomicU32::new(0x71),
    AtomicU32::new(0x72),
    AtomicU32::new(0x73),
    AtomicU32::new(0x74),
    AtomicU32::new(0x75),
    AtomicU32::new(0x76),
    AtomicU32::new(0x77),
];

pub fn set_cycle_hotkey_vk(vk: u32) {
    CYCLE_HOTKEY_VK.store(vk, Ordering::Relaxed);
}

pub fn get_cycle_hotkey_vk() -> u32 {
    CYCLE_HOTKEY_VK.load(Ordering::Relaxed)
}

pub fn set_slot_hotkey_vk(slot: u32, vk: u32) {
    if (1..=8).contains(&slot) {
        SLOT_HOTKEYS_VK[(slot - 1) as usize].store(vk, Ordering::Relaxed);
    }
}

pub fn get_slot_hotkey_vk(slot: u32) -> u32 {
    if (1..=8).contains(&slot) {
        SLOT_HOTKEYS_VK[(slot - 1) as usize].load(Ordering::Relaxed)
    } else {
        0
    }
}

// Low-level mouse hook for Logitech G305 side buttons
unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if HOOK_STOPPING.load(Ordering::Relaxed) || lparam == 0 {
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
    }

    if code >= 0 && wparam == WM_XBUTTONDOWN as usize {
        let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let xbutton = (ms.mouseData >> 16) & 0xFFFF;

        let hwnd_under_cursor = unsafe { WindowFromPoint(ms.pt) };

        // If the focused or hovered window is the Mirror Tablette window, let side buttons pass through to Android!
        let fg = unsafe { GetForegroundWindow() };
        let is_mirror = is_mirror_window(fg) || is_mirror_window(hwnd_under_cursor);

        if !is_mirror && is_dtsync_window(hwnd_under_cursor) {
            if xbutton == 1 {
                // XBUTTON1 (Mouse 4, rear thumb button) -> Cycle Suivant (Next)
                dispatch_hook_action(HookAction::CycleNext);
                return 1; // Consume so scrcpy doesn't trigger Android back/app-switch
            } else if xbutton == 2 {
                // XBUTTON2 (Mouse 5, forward thumb button) -> Cycle Precedent (Prev)
                dispatch_hook_action(HookAction::CyclePrev);
                return 1; // Consume so scrcpy doesn't trigger Android notification
            }
        } else if !is_mirror && is_game_or_dashboard_active() {
            if xbutton == 1 {
                dispatch_hook_action(HookAction::CycleNext);
                return 1;
            } else if xbutton == 2 {
                dispatch_hook_action(HookAction::CyclePrev);
                return 1;
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

// Low-level keyboard hook for F1-F8 and customizable Cycle Hotkey
unsafe extern "system" fn keyboard_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if HOOK_STOPPING.load(Ordering::Relaxed) || lparam == 0 {
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
    }

    if code >= 0 && (wparam == WM_KEYDOWN as usize || wparam == WM_SYSKEYDOWN as usize) {
        let kbd = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let vk = kbd.vkCode;

        let ctrl_down = unsafe {
            (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) as u16 & 0x8000) != 0
        };
        let shift_down = unsafe {
            (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) as u16 & 0x8000) != 0
        };
        let alt_down = unsafe {
            (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x12) as u16 & 0x8000) != 0
        };

        if let Some(qa) = is_quick_shortcut_match(vk, ctrl_down, shift_down, alt_down) {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut pt) };
            let hwnd_under_cursor = unsafe { WindowFromPoint(pt) };
            let fg = unsafe { GetForegroundWindow() };
            let is_mirror = is_mirror_window(fg) || is_mirror_window(hwnd_under_cursor);
            if is_mirror || is_game_or_dashboard_active() || is_dtsync_window(hwnd_under_cursor) {
                dispatch_hook_action(HookAction::Quick(qa));
                return 1;
            }
        }

        let cycle_vk = get_cycle_hotkey_vk();
        let is_cycle = cycle_vk > 0 && (vk == cycle_vk || (cycle_vk == 0xDE && vk == 0xC0));

        let mut target_slot: Option<u32> = None;
        for slot in 1..=8u32 {
            let s_vk = get_slot_hotkey_vk(slot);
            if s_vk > 0 && vk == s_vk {
                target_slot = Some(slot);
                break;
            }
        }

        if is_cycle || target_slot.is_some() {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut pt) };
            let hwnd_under_cursor = unsafe { WindowFromPoint(pt) };
            let fg = unsafe { GetForegroundWindow() };

            // If the focused or hovered window is the Mirror Tablette window, let keys pass through to Android!
            let is_mirror = is_mirror_window(fg) || is_mirror_window(hwnd_under_cursor);

            if !is_mirror && (is_game_or_dashboard_active() || is_dtsync_window(hwnd_under_cursor)) {
                if is_cycle {
                    let shift_down = unsafe {
                        (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) as u16 & 0x8000) != 0
                    };
                    if shift_down {
                        dispatch_hook_action(HookAction::CyclePrevKeepShift);
                    } else {
                        dispatch_hook_action(HookAction::CycleNext);
                    }
                    return 1;
                }

                if let Some(slot) = target_slot {
                    dispatch_hook_action(HookAction::FocusSlot(slot));
                    return 1;
                }
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

pub fn start_global_input_hook() {
    let _ = ensure_hook_worker();
    let pair = hook_done_pair();
    if let Ok(mut done) = pair.0.lock() {
        let deadline = std::time::Duration::from_millis(150);
        while !*done && HOOK_THREAD_ID.load(Ordering::Acquire) == 0 {
            let (guard, timeout_res) = pair
                .1
                .wait_timeout(done, deadline)
                .unwrap_or_else(|p| p.into_inner());
            done = guard;
            if timeout_res.timed_out() {
                break;
            }
        }
    }

    HOOK_STOPPING.store(false, Ordering::Release);
    if HOOK_THREAD_ID.load(Ordering::Acquire) != 0
        || HOOK_STARTING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
    {
        return;
    }
    if HOOK_THREAD_ID.load(Ordering::Acquire) != 0 {
        HOOK_STARTING.store(false, Ordering::Release);
        return;
    }

    if let Ok(mut done) = pair.0.lock() {
        *done = false;
    }

    let spawn_res = std::thread::Builder::new()
        .name("dtsync-global-input-hook".to_string())
        .spawn(|| unsafe {
            let mut msg = std::mem::zeroed();
            // Ensure this thread's Win32 message queue exists before exposing its thread ID
            PeekMessageW(&mut msg, std::ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
            let tid = GetCurrentThreadId();
            HOOK_THREAD_ID.store(tid, Ordering::Release);
            HOOK_STARTING.store(false, Ordering::Release);

            let mouse_hook = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(mouse_hook_proc),
                std::ptr::null_mut(),
                0,
            );

            let kbd_hook = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard_hook_proc),
                std::ptr::null_mut(),
                0,
            );

            while !HOOK_STOPPING.load(Ordering::Acquire)
                && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
            {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if !mouse_hook.is_null() {
                UnhookWindowsHookEx(mouse_hook);
            }
            if !kbd_hook.is_null() {
                UnhookWindowsHookEx(kbd_hook);
            }

            HOOK_THREAD_ID.store(0, Ordering::Release);
            HOOK_STARTING.store(false, Ordering::Release);
            let pair = hook_done_pair();
            if let Ok(mut done) = pair.0.lock() {
                *done = true;
                pair.1.notify_all();
            }
        });
    if spawn_res.is_err() {
        HOOK_STARTING.store(false, Ordering::Release);
    }
}

/// Immediately unregisters `WH_MOUSE_LL` and `WH_KEYBOARD_LL` before process teardown so
/// Windows mouse movement never stalls waiting on an exiting hook thread.
pub fn stop_global_input_hook() {
    HOOK_STOPPING.store(true, Ordering::SeqCst);
    let tid = HOOK_THREAD_ID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            PostThreadMessageW(tid, WM_QUIT, 0, 0);
        }
        let pair = hook_done_pair();
        if let Ok(mut done) = pair.0.lock() {
            let deadline = std::time::Duration::from_millis(150);
            while !*done {
                let (guard, timeout_res) = pair
                    .1
                    .wait_timeout(done, deadline)
                    .unwrap_or_else(|p| p.into_inner());
                done = guard;
                if timeout_res.timed_out() {
                    break;
                }
            }
        }
    }
}
