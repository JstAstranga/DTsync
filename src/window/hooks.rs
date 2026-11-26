use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetCursorPos, GetForegroundWindow, GetMessageW, SetWindowsHookExW,
    WindowFromPoint, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

use super::focus::{
    cycle_next, cycle_prev, focus_account, is_game_or_dashboard_active,
    is_dtsync_window, is_mirror_window,
};

// Customizable cycle hotkey VK code (default: 0xDE = '²' on French AZERTY)
static CYCLE_HOTKEY_VK: AtomicU32 = AtomicU32::new(0xDE);

// Customizable direct slot hotkeys (default: F1=0x70, F2=0x71, F3=0x72, F4=0x73)
static SLOT_1_HOTKEY_VK: AtomicU32 = AtomicU32::new(0x70);
static SLOT_2_HOTKEY_VK: AtomicU32 = AtomicU32::new(0x71);
static SLOT_3_HOTKEY_VK: AtomicU32 = AtomicU32::new(0x72);
static SLOT_4_HOTKEY_VK: AtomicU32 = AtomicU32::new(0x73);

pub fn set_cycle_hotkey_vk(vk: u32) {
    CYCLE_HOTKEY_VK.store(vk, Ordering::Relaxed);
}

pub fn get_cycle_hotkey_vk() -> u32 {
    CYCLE_HOTKEY_VK.load(Ordering::Relaxed)
}

pub fn set_slot_hotkey_vk(slot: u32, vk: u32) {
    match slot {
        1 => SLOT_1_HOTKEY_VK.store(vk, Ordering::Relaxed),
        2 => SLOT_2_HOTKEY_VK.store(vk, Ordering::Relaxed),
        3 => SLOT_3_HOTKEY_VK.store(vk, Ordering::Relaxed),
        4 => SLOT_4_HOTKEY_VK.store(vk, Ordering::Relaxed),
        _ => {}
    }
}

pub fn get_slot_hotkey_vk(slot: u32) -> u32 {
    match slot {
        1 => SLOT_1_HOTKEY_VK.load(Ordering::Relaxed),
        2 => SLOT_2_HOTKEY_VK.load(Ordering::Relaxed),
        3 => SLOT_3_HOTKEY_VK.load(Ordering::Relaxed),
        4 => SLOT_4_HOTKEY_VK.load(Ordering::Relaxed),
        _ => 0,
    }
}

// Low-level mouse hook for Logitech G305 side buttons
unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if lparam == 0 {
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
                cycle_next();
                return 1; // Consume so scrcpy doesn't trigger Android back/app-switch
            } else if xbutton == 2 {
                // XBUTTON2 (Mouse 5, forward thumb button) -> Cycle Precedent (Prev)
                cycle_prev();
                return 1; // Consume so scrcpy doesn't trigger Android notification
            }
        } else if !is_mirror && is_game_or_dashboard_active() {
            if xbutton == 1 {
                cycle_next();
                return 1;
            } else if xbutton == 2 {
                cycle_prev();
                return 1;
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

// Low-level keyboard hook for F1, F2, F3 and customizable Cycle Hotkey
unsafe extern "system" fn keyboard_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if lparam == 0 {
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
    }

    if code >= 0 && (wparam == WM_KEYDOWN as usize || wparam == WM_SYSKEYDOWN as usize) {
        let kbd = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let vk = kbd.vkCode;

        let cycle_vk = get_cycle_hotkey_vk();
        let is_cycle = cycle_vk > 0 && (vk == cycle_vk || (cycle_vk == 0xDE && vk == 0xC0));

        let s1_vk = get_slot_hotkey_vk(1);
        let s2_vk = get_slot_hotkey_vk(2);
        let s3_vk = get_slot_hotkey_vk(3);
        let s4_vk = get_slot_hotkey_vk(4);

        let target_slot = if s1_vk > 0 && vk == s1_vk {
            Some(1)
        } else if s2_vk > 0 && vk == s2_vk {
            Some(2)
        } else if s3_vk > 0 && vk == s3_vk {
            Some(3)
        } else if s4_vk > 0 && vk == s4_vk {
            Some(4)
        } else {
            None
        };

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
                        (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) as u16 & 0x8000) != 0
                    };
                    if shift_down {
                        cycle_prev();
                    } else {
                        cycle_next();
                    }
                    return 1;
                }

                if let Some(slot) = target_slot {
                    focus_account(slot);
                    return 1;
                }
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

pub fn start_global_input_hook() {
    std::thread::spawn(|| unsafe {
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

        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            // Keep the hook thread pumping messages
        }

        if !mouse_hook.is_null() {
            windows_sys::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(mouse_hook);
        }
        if !kbd_hook.is_null() {
            windows_sys::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(kbd_hook);
        }
    });
}
