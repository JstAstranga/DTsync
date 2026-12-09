use std::sync::atomic::AtomicU64;

#[test]
fn test_m3_snapshot_windows_sets_populated_and_avoids_redundant_enum_on_empty_desktop() {
    use dtsync::window::focus::{
        debug_enum_windows_call_count, is_window_registry_dirty, is_window_registry_populated,
        mark_window_registry_dirty, reset_window_registry_for_test, snapshot_windows,
    };

    reset_window_registry_for_test();
    assert!(!is_window_registry_populated());
    assert!(is_window_registry_dirty());

    let before = debug_enum_windows_call_count();
    let _ = snapshot_windows();
    let after_first = debug_enum_windows_call_count();
    assert_eq!(
        after_first,
        before + 1,
        "First snapshot_windows() call must run EnumWindows once to populate registry"
    );
    assert!(is_window_registry_populated());
    assert!(!is_window_registry_dirty());

    // Even when 0 game/mirror windows are open, subsequent calls while !REGISTRY_DIRTY
    // must NOT re-run EnumWindows.
    for _ in 0..5 {
        let _ = snapshot_windows();
    }
    assert_eq!(
        debug_enum_windows_call_count(),
        after_first,
        "snapshot_windows() must not re-run EnumWindows on empty desktop while !REGISTRY_DIRTY"
    );

    mark_window_registry_dirty();
    assert!(is_window_registry_dirty());
    let _ = snapshot_windows();
    assert_eq!(
        debug_enum_windows_call_count(),
        after_first + 1,
        "mark_window_registry_dirty() must trigger exactly one fresh EnumWindows pass"
    );
}

#[test]
fn test_m3_vk_bitmap_pairs_keydown_and_keyup_without_orphan_keyup() {
    use dtsync::window::hooks::{
        clear_consumed_vks_in, get_cycle_hotkey_vk, mark_consumed_vk_in,
        process_keyboard_hook_event_in, take_consumed_vk_in, KeyHookOutcome, QuickAction,
    };

    let bits = [
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
    ];

    // 1. Direct bitmap boundary checks across all 4 u64 lanes (0..256) and out-of-range (>=256)
    for vk in [0u32, 1, 63, 64, 127, 128, 191, 192, 222, 255] {
        assert!(!take_consumed_vk_in(&bits, vk));
        mark_consumed_vk_in(&bits, vk);
        assert!(
            take_consumed_vk_in(&bits, vk),
            "First KEYUP for consumed VK {vk} must be suppressed"
        );
        assert!(
            !take_consumed_vk_in(&bits, vk),
            "Second KEYUP for VK {vk} must pass through cleanly"
        );
    }
    mark_consumed_vk_in(&bits, 256);
    assert!(!take_consumed_vk_in(&bits, 256));

    // 2. Quick shortcut Ctrl+Shift+P consumed on keydown -> matching keyup consumed once
    let kd_quick = process_keyboard_hook_event_in(
        &bits, true, false, 0x50, true, true, false, true, true, false,
    );
    assert_eq!(kd_quick, KeyHookOutcome::ConsumeQuick(QuickAction::TogglePip));

    let ku_quick = process_keyboard_hook_event_in(
        &bits, false, true, 0x50, false, false, false, false, false, false,
    );
    assert_eq!(
        ku_quick,
        KeyHookOutcome::ConsumeKeyUp,
        "Even if focus already changed before key release, matching WM_KEYUP must still be suppressed"
    );

    let ku_quick_second = process_keyboard_hook_event_in(
        &bits, false, true, 0x50, false, false, false, true, true, false,
    );
    assert_eq!(ku_quick_second, KeyHookOutcome::PassThrough);

    // 3. Cycle hotkey consumed on keydown -> matching keyup consumed, unrelated keyup passes through
    let cycle_vk = get_cycle_hotkey_vk();
    let kd_cycle = process_keyboard_hook_event_in(
        &bits, true, false, cycle_vk, false, false, false, true, true, false,
    );
    assert_eq!(kd_cycle, KeyHookOutcome::ConsumeCycleNext);

    assert_eq!(
        process_keyboard_hook_event_in(
            &bits, false, true, 0x41, false, false, false, true, true, false,
        ),
        KeyHookOutcome::PassThrough,
        "Unconsumed key 'A' WM_KEYUP must pass through"
    );
    assert_eq!(
        process_keyboard_hook_event_in(
            &bits, false, true, cycle_vk, false, false, false, false, false, false,
        ),
        KeyHookOutcome::ConsumeKeyUp
    );

    // 4. Slot hotkey F1 (0x70) consumed on game window, ignored when mirror is foreground
    let kd_mirror = process_keyboard_hook_event_in(
        &bits, true, false, 0x70, false, false, false, true, true, true,
    );
    assert_eq!(kd_mirror, KeyHookOutcome::PassThrough);
    assert_eq!(
        process_keyboard_hook_event_in(
            &bits, false, true, 0x70, false, false, false, true, true, true,
        ),
        KeyHookOutcome::PassThrough
    );

    let kd_slot = process_keyboard_hook_event_in(
        &bits, true, false, 0x70, false, false, false, true, true, false,
    );
    assert_eq!(kd_slot, KeyHookOutcome::ConsumeSlot(1));
    assert_eq!(
        process_keyboard_hook_event_in(
            &bits, false, true, 0x70, false, false, false, true, true, false,
        ),
        KeyHookOutcome::ConsumeKeyUp
    );

    clear_consumed_vks_in(&bits);
}

#[cfg(windows)]
#[test]
fn test_m3_owned_process_handle_live_vs_exited_and_drop() {
    use dtsync::scrcpy::process::OwnedProcessHandle;
    use std::os::windows::process::CommandExt;

    assert!(OwnedProcessHandle::open(0).is_none());
    assert!(OwnedProcessHandle::open(1).is_none());

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let cmd_exe = dtsync::storage::resolve_system32_exe("cmd.exe");

    // 1. Live process detected via WaitForSingleObject(handle, 0) == WAIT_TIMEOUT,
    //    then exited process detected as !is_alive() even while Child hasn't been dropped.
    let mut short_child = std::process::Command::new(&cmd_exe)
        .args(["/C", "exit", "0"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .expect("spawn short cmd.exe");
    let short_pid = short_child.id();
    let short_handle =
        OwnedProcessHandle::open(short_pid).expect("OpenProcess should succeed for spawned child");
    assert_ne!(short_handle.as_raw(), 0);
    let _ = short_child.wait();
    assert!(
        !short_handle.is_alive(),
        "Exited process handle must report is_alive() == false"
    );
    drop(short_handle);

    // 2. Long-lived dummy child process: live -> terminate via verified HANDLE -> dead -> Drop
    let mut long_child = std::process::Command::new(&cmd_exe)
        .args(["/C", "ping -n 20 127.0.0.1 >nul"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .expect("spawn long cmd.exe");
    let long_pid = long_child.id();
    let long_handle =
        OwnedProcessHandle::open(long_pid).expect("OpenProcess should succeed for live child");
    assert!(
        long_handle.is_alive(),
        "Live child process handle must report WaitForSingleObject == WAIT_TIMEOUT"
    );
    assert!(
        long_handle.terminate(1),
        "OwnedProcessHandle::terminate must succeed on live child handle"
    );
    let _ = long_child.wait();
    assert!(
        !long_handle.is_alive(),
        "Terminated child handle must report is_alive() == false"
    );
    drop(long_handle);
}

#[test]
fn test_m3_read_window_dpi_returns_valid_scale_for_null_and_desktop_hwnd() {
    use dtsync::window::preview_dock::read_window_dpi;

    let null_dpi = read_window_dpi(0);
    assert!(
        null_dpi >= 96,
        "read_window_dpi(0) must return >= 96, got {null_dpi}"
    );

    let invalid_dpi = read_window_dpi(-1);
    assert!(
        invalid_dpi >= 96,
        "read_window_dpi(-1) must fall back safely >= 96, got {invalid_dpi}"
    );

    #[cfg(windows)]
    {
        let desktop = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow() };
        let desktop_dpi = read_window_dpi(desktop as isize);
        assert!(
            desktop_dpi >= 96,
            "read_window_dpi(GetDesktopWindow()) must return >= 96, got {desktop_dpi}"
        );
    }
}

#[test]
fn test_m3_conditional_mouse_hook_demand_and_win32_invariants() {
    use dtsync::window::hooks::{
        is_mouse_hook_demanded, set_hover_focus_enabled, update_mouse_hook_demand,
    };

    set_hover_focus_enabled(false);
    update_mouse_hook_demand(false);
    assert!(!is_mouse_hook_demanded());

    update_mouse_hook_demand(true);
    assert!(is_mouse_hook_demanded());

    update_mouse_hook_demand(false);
    assert!(!is_mouse_hook_demanded());

    set_hover_focus_enabled(true);
    assert!(is_mouse_hook_demanded());

    set_hover_focus_enabled(false);
    assert!(!is_mouse_hook_demanded());

    // Source-level regression invariants for M3
    let focus_registry_src = include_str!("../src/window/focus/registry.rs");
    let focus_effects_src = include_str!("../src/window/focus/effects.rs");
    let focus_titles_src = include_str!("../src/window/focus/titles.rs");
    let dock_src = include_str!("../src/window/preview_dock.rs");
    let overlay_src = include_str!("../src/window/overlay.rs");
    let proc_src = include_str!("../src/scrcpy/process.rs");
    let proc_win32_src = include_str!("../src/scrcpy/process_win32.rs");
    let mod_src = include_str!("../src/scrcpy/mod.rs");
    let mirror_src = include_str!("../src/scrcpy/mirror.rs");

    assert!(focus_registry_src.contains("REGISTRY_POPULATED"));
    assert!(focus_effects_src.contains("pub fn release_stuck_modifiers()"));
    assert!(!focus_registry_src.contains("release_ctrl_alt_modifiers"));
    assert!(!focus_effects_src.contains("release_ctrl_alt_modifiers"));
    assert!(!focus_titles_src.contains("release_ctrl_alt_modifiers"));
    assert!(dock_src.contains("get_work_area_for_hwnd(dock_hwnd)"));
    assert!(dock_src.contains("KillTimer(dock_hwnd, 1)"));
    assert!(dock_src.contains("DOCK_CLICK_FOCUS_TX"));
    assert!(!overlay_src.contains("WS_EX_TOPMOST,\n            class_name"));
    assert!(overlay_src.contains("GW_HWNDPREV"));
    assert!(overlay_src.contains("HWND_NOTOPMOST"));
    assert!(proc_win32_src.contains("CTRL_HANDLER_REFCOUNT"));
    assert!(proc_win32_src.contains("OwnedProcessHandle"));
    assert!(proc_src.contains("build_scrcpy_base_command"));
    assert!(mod_src.contains("resolve_exe_tools_dir"));
    assert!(mod_src.contains("verify_tool_sha256"));
    assert!(mod_src.contains("process_handles"));
    assert!(mirror_src.contains("restore_tablet_dnd_if_saved"));

    // Phase A R1.3/R1.4/R1.5 invariants
    let placement_src = include_str!("../src/window/placement.rs");
    let hooks_src = include_str!("../src/window/hooks.rs");
    let settings_src = include_str!("../src/window/settings.rs");

    assert!(placement_src.contains("sanitize_placement("));
    assert!(!hooks_src.contains("LLKHF_INJECTED"));
    assert!(dock_src.contains("IDC_ARROW"));
    assert!(dock_src.contains("DwmUpdateThumbnailProperties(thumb, &props) >= 0"));
    assert!(dock_src.contains("fit_to_width"));
    assert!(overlay_src.contains("OVERLAY_BRUSH_CACHE"));
    assert!(overlay_src.contains("DestroyWindow(ping_hwnd)"));
    assert!(settings_src.contains("dtsync_pc_rec_audio"));
}
