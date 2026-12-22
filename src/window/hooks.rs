use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Condvar, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetAncestor, GetForegroundWindow, GetMessageW,
    PeekMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    WindowFromPoint, GA_ROOT, HHOOK, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_MOUSEMOVE, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER,
    WM_XBUTTONDOWN,
};

const WM_XBUTTONUP_MSG: u32 = 0x020C;
const WM_APP_SYNC_MOUSE_HOOK: u32 = WM_USER + 25;

use super::focus::{
    cycle_next, cycle_prev, cycle_prev_keep_shift, focus_account, focus_window,
    is_dtsync_window, is_game_or_dashboard_active, is_mirror_window, is_registered_game_hwnd,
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
    ToggleGridFocus,
    ToggleMute,
    ToggleMiniHud,
    SaveInstantReplay,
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
        0x47 => Some(QuickAction::ToggleGridFocus),     // Ctrl+Shift+G
        0x48 => Some(QuickAction::ToggleMiniHud),       // Ctrl+Shift+H
        0x4D => Some(QuickAction::ToggleMute),          // Ctrl+Shift+M
        0x50 => Some(QuickAction::TogglePip),           // Ctrl+Shift+P
        0x53 => Some(QuickAction::ScreenshotClipboard), // Ctrl+Shift+S
        0x52 => Some(QuickAction::SaveInstantReplay),   // Ctrl+Shift+R
        _ => None,
    }
}

enum HookAction {
    CycleNext,
    CyclePrev,
    CyclePrevKeepShift,
    FocusSlot(u32),
    HoverWake,
    Quick(QuickAction),
}

static HOOK_WORKER_TX: OnceLock<SyncSender<HookAction>> = OnceLock::new();
static LAST_HOVER_HWND: AtomicIsize = AtomicIsize::new(0);
static LAST_HOVER_POLL_MS: AtomicU64 = AtomicU64::new(0);
static LAST_HOVER_SWITCH_MS: AtomicU64 = AtomicU64::new(0);
static HOVER_EPOCH: OnceLock<std::time::Instant> = OnceLock::new();
static PENDING_HOVER_PT: AtomicU64 = AtomicU64::new(0);
static HOVER_WAKE_QUEUED: AtomicBool = AtomicBool::new(false);

fn enqueue_coalesced_hover(pt: POINT) {
    let packed = ((pt.x as u32) as u64) | (((pt.y as u32) as u64) << 32);
    PENDING_HOVER_PT.store(packed, Ordering::Release);
    if !HOVER_WAKE_QUEUED.swap(true, Ordering::AcqRel) {
        let _ = ensure_hook_worker().try_send(HookAction::HoverWake);
    }
}

fn process_hover_focus_at(pt: POINT) {
    if !HOVER_FOCUS_ENABLED.load(Ordering::Relaxed) || !is_game_or_dashboard_active() {
        return;
    }
    let hwnd_under = unsafe { WindowFromPoint(pt) };
    if hwnd_under.is_null() {
        return;
    }
    let root = unsafe { GetAncestor(hwnd_under, GA_ROOT) };
    let target: HWND = if !root.is_null() { root } else { hwnd_under };
    let fg = unsafe { GetForegroundWindow() };
    if target != fg && !is_mirror_window(target) && is_registered_game_hwnd(target) {
        let now_ms = HOVER_EPOCH
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_millis() as u64;
        let target_id = target as isize;
        let prev_id = LAST_HOVER_HWND.load(Ordering::Relaxed);
        let prev_ms = LAST_HOVER_SWITCH_MS.load(Ordering::Relaxed);
        if target_id != prev_id && now_ms.saturating_sub(prev_ms) >= 180 {
            LAST_HOVER_HWND.store(target_id, Ordering::Relaxed);
            LAST_HOVER_SWITCH_MS.store(now_ms, Ordering::Relaxed);
            focus_window(target_id);
        }
    } else if target == fg {
        LAST_HOVER_HWND.store(target as isize, Ordering::Relaxed);
    }
}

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
                        HookAction::HoverWake => {
                            HOVER_WAKE_QUEUED.store(false, Ordering::Release);
                            let packed = PENDING_HOVER_PT.load(Ordering::Acquire);
                            let pt = POINT {
                                x: (packed & 0xFFFF_FFFF) as u32 as i32,
                                y: ((packed >> 32) & 0xFFFF_FFFF) as u32 as i32,
                            };
                            process_hover_focus_at(pt);
                        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleOrSlotHotkey {
    Cycle,
    Slot(u32),
}

/// Resolves whether a key press maps to account cycling or a direct slot, ignoring Alt+key combos (e.g. Alt+F4).
pub fn resolve_cycle_or_slot_vk(vk: u32, alt_down: bool) -> Option<CycleOrSlotHotkey> {
    if alt_down {
        return None;
    }
    let cycle_vk = get_cycle_hotkey_vk();
    if cycle_vk > 0 && (vk == cycle_vk || (cycle_vk == 0xDE && vk == 0xC0)) {
        return Some(CycleOrSlotHotkey::Cycle);
    }
    for slot in 1..=8u32 {
        let s_vk = get_slot_hotkey_vk(slot);
        if s_vk > 0 && vk == s_vk {
            return Some(CycleOrSlotHotkey::Slot(slot));
        }
    }
    None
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

static SWAP_MOUSE_XBUTTONS: AtomicBool = AtomicBool::new(false);
static HOVER_FOCUS_ENABLED: AtomicBool = AtomicBool::new(false);
static HAS_OPEN_WINDOWS: AtomicBool = AtomicBool::new(false);
static MOUSE_HOOK_DEMAND: AtomicBool = AtomicBool::new(false);
static CONSUMED_XBUTTON_MASK: AtomicU32 = AtomicU32::new(0);
static CONSUMED_VK_BITS: [AtomicU64; 4] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

/// Marks virtual-key `vk` as consumed on `WM_KEYDOWN`/`WM_SYSKEYDOWN` in a lock-free 256-bit bitmap.
/// Returns `true` only on the initial up->down transition (`false` on Windows auto-repeat or `vk >= 256`).
pub fn mark_consumed_vk_in(bits: &[AtomicU64; 4], vk: u32) -> bool {
    if vk < 256 {
        let idx = (vk / 64) as usize;
        let mask = 1u64 << (vk % 64);
        (bits[idx].fetch_or(mask, Ordering::AcqRel) & mask) == 0
    } else {
        false
    }
}

/// Atomically tests and clears virtual-key `vk` on `WM_KEYUP`/`WM_SYSKEYUP`,
/// returning `true` iff the corresponding keydown was consumed.
pub fn take_consumed_vk_in(bits: &[AtomicU64; 4], vk: u32) -> bool {
    if vk < 256 {
        let idx = (vk / 64) as usize;
        let mask = 1u64 << (vk % 64);
        (bits[idx].fetch_and(!mask, Ordering::AcqRel) & mask) != 0
    } else {
        false
    }
}

pub fn clear_consumed_vks_in(bits: &[AtomicU64; 4]) {
    for word in bits {
        word.store(0, Ordering::Release);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyHookOutcome {
    PassThrough,
    ConsumeKeyUp,
    ConsumeQuick(QuickAction),
    ConsumeCycleNext,
    ConsumeCyclePrevKeepShift,
    ConsumeSlot(u32),
}

/// Pure, testable keyboard-hook pairing decision using a 256-bit lock-free VK bitmap
/// so consumed `WM_KEYDOWN`/`WM_SYSKEYDOWN` events suppress their matching `WM_KEYUP`/`WM_SYSKEYUP`.
#[allow(clippy::too_many_arguments)]
pub fn process_keyboard_hook_event_in(
    bits: &[AtomicU64; 4],
    is_keydown: bool,
    is_keyup: bool,
    vk: u32,
    ctrl_down: bool,
    shift_down: bool,
    alt_down: bool,
    is_game_or_dash_active: bool,
    is_dtsync_fg: bool,
    is_mirror_fg: bool,
) -> KeyHookOutcome {
    if is_keyup {
        return if take_consumed_vk_in(bits, vk) {
            KeyHookOutcome::ConsumeKeyUp
        } else {
            KeyHookOutcome::PassThrough
        };
    }
    if !is_keydown {
        return KeyHookOutcome::PassThrough;
    }
    if let Some(qa) = is_quick_shortcut_match(vk, ctrl_down, shift_down, alt_down)
        && is_game_or_dash_active
    {
        let _ = mark_consumed_vk_in(bits, vk);
        return KeyHookOutcome::ConsumeQuick(qa);
    }
    if let Some(hotkey) = resolve_cycle_or_slot_vk(vk, alt_down)
        && !is_mirror_fg
        && is_dtsync_fg
    {
        let _ = mark_consumed_vk_in(bits, vk);
        return match hotkey {
            CycleOrSlotHotkey::Cycle => {
                if shift_down {
                    KeyHookOutcome::ConsumeCyclePrevKeepShift
                } else {
                    KeyHookOutcome::ConsumeCycleNext
                }
            }
            CycleOrSlotHotkey::Slot(slot) => KeyHookOutcome::ConsumeSlot(slot),
        };
    }
    KeyHookOutcome::PassThrough
}

static MOUSE_DEMAND_LOCK: Mutex<()> = Mutex::new(());

pub fn is_mouse_hook_demanded() -> bool {
    MOUSE_HOOK_DEMAND.load(Ordering::Acquire)
}

fn update_mouse_hook_demand_locked(
    set_open_windows: Option<bool>,
    set_hover_focus: Option<bool>,
) {
    let changed = {
        let _guard = MOUSE_DEMAND_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(has_open) = set_open_windows {
            HAS_OPEN_WINDOWS.store(has_open, Ordering::Release);
        }
        if let Some(hover) = set_hover_focus {
            HOVER_FOCUS_ENABLED.store(hover, Ordering::Release);
            if !hover {
                LAST_HOVER_HWND.store(0, Ordering::Relaxed);
            }
        }
        let desired =
            HAS_OPEN_WINDOWS.load(Ordering::Acquire) || HOVER_FOCUS_ENABLED.load(Ordering::Acquire);
        let prev = MOUSE_HOOK_DEMAND.swap(desired, Ordering::AcqRel);
        prev != desired
    };
    if changed {
        let tid = HOOK_THREAD_ID.load(Ordering::Acquire);
        if tid != 0 && !HOOK_STOPPING.load(Ordering::Acquire) {
            unsafe {
                PostThreadMessageW(tid, WM_APP_SYNC_MOUSE_HOOK, 0, 0);
            }
        }
    }
}

/// Signals whether at least one game/mirror window is currently open so `WH_MOUSE_LL`
/// is installed only when needed (or while Hover-Focus is enabled) -> 0% idle mouse overhead.
pub fn update_mouse_hook_demand(has_open_windows: bool) {
    update_mouse_hook_demand_locked(Some(has_open_windows), None);
}

pub fn set_swap_mouse_xbuttons(enabled: bool) {
    SWAP_MOUSE_XBUTTONS.store(enabled, Ordering::Relaxed);
}

pub fn is_swap_mouse_xbuttons_enabled() -> bool {
    SWAP_MOUSE_XBUTTONS.load(Ordering::Relaxed)
}

pub fn set_hover_focus_enabled(enabled: bool) {
    update_mouse_hook_demand_locked(None, Some(enabled));
}

pub fn is_hover_focus_enabled() -> bool {
    HOVER_FOCUS_ENABLED.load(Ordering::Relaxed)
}

/// Maps physical mouse side buttons (`XBUTTON1 = 1`, `XBUTTON2 = 2`) to cycle direction:
/// returns `Some(true)` for Next, `Some(false)` for Prev, honoring `swapped`.
pub fn resolve_xbutton_next_prev(xbutton: u32, swapped: bool) -> Option<bool> {
    match (xbutton, swapped) {
        (1, false) | (2, true) => Some(true),
        (2, false) | (1, true) => Some(false),
        _ => None,
    }
}

// Low-level mouse hook: strictly zero WindowFromPoint / cross-process queries inside LL callback
unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if HOOK_STOPPING.load(Ordering::Relaxed) || lparam == 0 {
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
    }

    if code >= 0 && wparam == WM_MOUSEMOVE as usize {
        if HOVER_FOCUS_ENABLED.load(Ordering::Relaxed) {
            let now_ms = HOVER_EPOCH
                .get_or_init(std::time::Instant::now)
                .elapsed()
                .as_millis() as u64;
            let last_poll = LAST_HOVER_POLL_MS.load(Ordering::Relaxed);
            if now_ms.saturating_sub(last_poll) >= 32
                && LAST_HOVER_POLL_MS
                    .compare_exchange(last_poll, now_ms, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
                enqueue_coalesced_hover(ms.pt);
            }
        }
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
    }

    if code >= 0 && wparam == WM_XBUTTONDOWN as usize {
        let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let xbutton = (ms.mouseData >> 16) & 0xFFFF;
        let bit = match xbutton {
            1 => 1u32,
            2 => 2u32,
            _ => 0u32,
        };

        // Check only foreground HWND (no synchronous WindowFromPoint / WM_NCHITTEST inside WH_MOUSE_LL)
        let fg = unsafe { GetForegroundWindow() };
        if !is_mirror_window(fg)
            && is_dtsync_window(fg)
            && let Some(go_next) = resolve_xbutton_next_prev(xbutton, is_swap_mouse_xbuttons_enabled())
        {
            if bit != 0 {
                CONSUMED_XBUTTON_MASK.fetch_or(bit, Ordering::Relaxed);
            }
            dispatch_hook_action(if go_next {
                HookAction::CycleNext
            } else {
                HookAction::CyclePrev
            });
            return 1; // Consume so scrcpy doesn't trigger Android back/app-switch
        }
    }

    if code >= 0 && wparam == WM_XBUTTONUP_MSG as usize {
        let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let xbutton = (ms.mouseData >> 16) & 0xFFFF;
        let bit = match xbutton {
            1 => 1u32,
            2 => 2u32,
            _ => 0u32,
        };
        if bit != 0 && (CONSUMED_XBUTTON_MASK.fetch_and(!bit, Ordering::Relaxed) & bit) != 0 {
            return 1;
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

// Low-level keyboard hook for F1-F8 and customizable Cycle Hotkey
unsafe extern "system" fn keyboard_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if HOOK_STOPPING.load(Ordering::Relaxed) || lparam == 0 {
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
    }

    if code >= 0 && (wparam == WM_KEYUP as usize || wparam == WM_SYSKEYUP as usize) {
        let kbd = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if take_consumed_vk_in(&CONSUMED_VK_BITS, kbd.vkCode) {
            return 1;
        }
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

        if let Some(qa) = is_quick_shortcut_match(vk, ctrl_down, shift_down, alt_down)
            && is_game_or_dashboard_active()
        {
            if mark_consumed_vk_in(&CONSUMED_VK_BITS, vk) {
                dispatch_hook_action(HookAction::Quick(qa));
            }
            return 1;
        }

        if let Some(hotkey) = resolve_cycle_or_slot_vk(vk, alt_down) {
            let fg = unsafe { GetForegroundWindow() };
            let is_mirror = is_mirror_window(fg);
            if !is_mirror && is_dtsync_window(fg) {
                if mark_consumed_vk_in(&CONSUMED_VK_BITS, vk) {
                    match hotkey {
                        CycleOrSlotHotkey::Cycle => {
                            if shift_down {
                                dispatch_hook_action(HookAction::CyclePrevKeepShift);
                            } else {
                                dispatch_hook_action(HookAction::CycleNext);
                            }
                        }
                        CycleOrSlotHotkey::Slot(slot) => {
                            dispatch_hook_action(HookAction::FocusSlot(slot));
                        }
                    }
                }
                return 1;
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
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let mut msg = std::mem::zeroed();
            // Ensure this thread's Win32 message queue exists before exposing its thread ID
            PeekMessageW(&mut msg, std::ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
            let tid = GetCurrentThreadId();
            HOOK_THREAD_ID.store(tid, Ordering::Release);
            HOOK_STARTING.store(false, Ordering::Release);

            let mut mouse_hook: HHOOK = std::ptr::null_mut();
            let sync_local_mouse_hook = |mh: &mut HHOOK| {
                let want = MOUSE_HOOK_DEMAND.load(Ordering::Acquire)
                    && !HOOK_STOPPING.load(Ordering::Acquire);
                if want && mh.is_null() {
                    *mh = SetWindowsHookExW(
                        WH_MOUSE_LL,
                        Some(mouse_hook_proc),
                        std::ptr::null_mut(),
                        0,
                    );
                } else if !want && !mh.is_null() {
                    UnhookWindowsHookEx(*mh);
                    *mh = std::ptr::null_mut();
                    CONSUMED_XBUTTON_MASK.store(0, Ordering::Release);
                }
            };

            sync_local_mouse_hook(&mut mouse_hook);

            let kbd_hook = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard_hook_proc),
                std::ptr::null_mut(),
                0,
            );

            while !HOOK_STOPPING.load(Ordering::Acquire)
                && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
            {
                if msg.message == WM_APP_SYNC_MOUSE_HOOK {
                    sync_local_mouse_hook(&mut mouse_hook);
                    continue;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if !mouse_hook.is_null() {
                UnhookWindowsHookEx(mouse_hook);
            }
            if !kbd_hook.is_null() {
                UnhookWindowsHookEx(kbd_hook);
            }
            CONSUMED_XBUTTON_MASK.store(0, Ordering::Release);
            clear_consumed_vks_in(&CONSUMED_VK_BITS);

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
        let pair = hook_done_pair();
        if let Ok(mut done) = pair.0.lock() {
            *done = true;
            pair.1.notify_all();
        }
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
