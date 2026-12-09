use std::collections::HashMap;
use std::path::Path;

use dtsync::capture::CaptureManager;
use dtsync::scrcpy::{self, DisplayModePreset, ScrcpyManager};
use dtsync::window;

#[cfg(windows)]
pub struct SingleInstanceMutex(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceMutex {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct SingleInstanceMutex;

#[cfg(windows)]
unsafe fn find_existing_dtsync_window(
    current_pid: u32,
) -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, GWL_EXSTYLE, GW_OWNER, WS_EX_TOOLWINDOW,
    };

    struct SearchState {
        current_pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            let state = &mut *(lparam as *mut SearchState);
            if !GetWindow(hwnd, GW_OWNER).is_null() {
                return 1;
            }
            if (GetWindowLongW(hwnd, GWL_EXSTYLE) & (WS_EX_TOOLWINDOW as i32)) != 0 {
                return 1;
            }
            let text_len = GetWindowTextLengthW(hwnd);
            if text_len <= 0 {
                return 1;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 || pid == state.current_pid {
                return 1;
            }
            let mut buf = vec![0u16; (text_len as usize) + 2];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if copied > 0 {
                let title = String::from_utf16_lossy(&buf[..copied as usize]);
                if title.starts_with("DTSync") {
                    state.found = hwnd;
                    return 0;
                }
            }
            1
        }
    }

    let mut state = SearchState {
        current_pid,
        found: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(enum_cb), &mut state as *mut SearchState as LPARAM);
    }
    if state.found.is_null() {
        None
    } else {
        Some(state.found)
    }
}

#[cfg(windows)]
unsafe fn bring_existing_window_to_front(existing: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, GetForegroundWindow,
        GetWindowThreadProcessId, IsIconic, SetForegroundWindow, ShowWindow, ASFW_ANY, SW_RESTORE,
        SW_SHOW,
    };

    unsafe {
        ShowWindow(existing, SW_SHOW);
        if IsIconic(existing) != 0 {
            ShowWindow(existing, SW_RESTORE);
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        SetForegroundWindow(existing);
        if GetForegroundWindow() != existing {
            let fg = GetForegroundWindow();
            let fg_thread = if !fg.is_null() {
                GetWindowThreadProcessId(fg, std::ptr::null_mut())
            } else {
                0
            };
            let cur_thread = GetCurrentThreadId();
            let target_thread = GetWindowThreadProcessId(existing, std::ptr::null_mut());
            let attach_fg = fg_thread != 0 && fg_thread != cur_thread;
            let attach_target =
                target_thread != 0 && target_thread != cur_thread && target_thread != fg_thread;
            if attach_fg {
                AttachThreadInput(cur_thread, fg_thread, 1);
            }
            if attach_target {
                AttachThreadInput(cur_thread, target_thread, 1);
            }
            BringWindowToTop(existing);
            SetForegroundWindow(existing);
            if attach_target {
                AttachThreadInput(cur_thread, target_thread, 0);
            }
            if attach_fg {
                AttachThreadInput(cur_thread, fg_thread, 0);
            }
        }
    }
}

/// Acquires the single-instance Win32 mutex; returns `None` if an existing instance
/// was detected and brought to the foreground so the caller should exit immediately.
pub fn acquire_single_instance_guard(trace: &dyn Fn(&str)) -> Option<SingleInstanceMutex> {
    #[cfg(windows)]
    unsafe {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let mutex_name: Vec<u16> = OsStr::new("Local\\DTSync_SingleInstance_Mutex")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let hmutex = CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr());
        if !hmutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            if let Some(existing) = find_existing_dtsync_window(std::process::id()) {
                bring_existing_window_to_front(existing);
            }
            trace("Instance DTSync déjà active : fenêtre existante ramenée au premier plan.");
            windows_sys::Win32::Foundation::CloseHandle(hmutex);
            return None;
        }
        Some(SingleInstanceMutex(hmutex))
    }
    #[cfg(not(windows))]
    {
        let _ = trace;
        Some(SingleInstanceMutex)
    }
}

pub fn append_startup_log_line(log_path: &Path, line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = writeln!(f, "{}", line);
    }
}

pub fn apply_initial_settings(
    initial_settings: &HashMap<String, String>,
    scrcpy: &ScrcpyManager,
    capture_mgr: &CaptureManager,
) {
    if let Some(mode) = initial_settings.get("dtsync_display_mode") {
        match mode.as_str() {
            "tablet2k" | "2k" | "qhd" | "tablet_2k" => {
                scrcpy.set_display_preset(DisplayModePreset::Tablet2K)
            }
            "tablet4_3" | "4_3" | "tablet43" => {
                scrcpy.set_display_preset(DisplayModePreset::Tablet4_3)
            }
            "phone900p" => scrcpy.set_display_preset(DisplayModePreset::Phone900p),
            "phone720p" => scrcpy.set_display_preset(DisplayModePreset::Phone720p),
            _ => scrcpy.set_display_preset(DisplayModePreset::Tablet1080p),
        }
    }
    if let Some(preset) = initial_settings.get("dtsync_quality_preset") {
        match preset.as_str() {
            "ultra" | "120" | "120fps" => scrcpy.set_preset(scrcpy::QualityPreset::Ultra),
            "balanced" => scrcpy.set_preset(scrcpy::QualityPreset::Balanced),
            "eco" => scrcpy.set_preset(scrcpy::QualityPreset::Eco),
            _ => scrcpy.set_preset(scrcpy::QualityPreset::Performance),
        }
    }
    if let Some(codec) = initial_settings.get("dtsync_video_codec") {
        scrcpy.set_video_codec(codec);
    }
    if let Some(zoom) = initial_settings.get("dtsync_camera_zoom") {
        let z = match zoom.as_str() {
            "wide_black_bars" | "large" | "dezoom" => scrcpy::CameraZoomMode::WideBlackBars,
            "close" | "zoom_stretch" | "stretch" | "fill" => scrcpy::CameraZoomMode::Close,
            _ => scrcpy::CameraZoomMode::Normal,
        };
        scrcpy.set_camera_zoom(z);
    }
    if let Some(kb) = initial_settings.get("dtsync_physical_keyboard") {
        scrcpy.set_physical_keyboard(kb != "false");
    }
    if let Some(fps_t) = initial_settings
        .get("dtsync_fps_throttling")
        .or_else(|| initial_settings.get("krosmosync_fps_throttling"))
    {
        window::set_background_throttling(fps_t != "false");
    }
    if let Some(oauth) = initial_settings.get("dtsync_auto_oauth_routing") {
        *scrcpy
            .auto_oauth_routing
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = oauth != "false";
    }
    for (k, v) in initial_settings {
        scrcpy.apply_comfort_setting(k, v);
    }
    if let Some(afm) = initial_settings.get("dtsync_audio_focus_mode") {
        window::audio::set_audio_focus_mode(afm);
    }
    if let Some(duck) = initial_settings.get("dtsync_audio_duck_level") {
        window::audio::set_audio_duck_level(duck);
    }
    if let Some(wb) = initial_settings.get("dtsync_win11_colored_borders") {
        window::focus::set_win11_colored_borders(wb != "false");
    }
    if let Some(sp) = initial_settings.get("dtsync_streamer_privacy") {
        window::focus::set_streamer_privacy_enabled(sp == "true");
    }
    if let Some(pra) = initial_settings.get("dtsync_pc_rec_audio") {
        capture_mgr.set_pc_rec_audio_enabled(pra == "true");
    }
    if let Some(ir) = initial_settings.get("dtsync_instant_replay") {
        capture_mgr.set_instant_replay_enabled(ir == "true");
    }
    if let Some(dock) = initial_settings.get("dtsync_live_preview_dock") {
        window::preview_dock::set_preview_dock_enabled(dock == "true");
    }
    if let Some(ping) = initial_settings.get("dtsync_audio_ping_glow") {
        window::audio::set_audio_ping_glow_enabled(ping == "true");
    }
    if let Some(hf) = initial_settings.get("dtsync_hover_focus") {
        window::hooks::set_hover_focus_enabled(hf == "true");
    }
    if let Some(sx) = initial_settings.get("dtsync_swap_xbuttons") {
        window::hooks::set_swap_mouse_xbuttons(sx == "true");
    }
    if let Some(mmt) = initial_settings.get("dtsync_multi_monitor_tiling") {
        window::tiling::set_multi_monitor_tiling_enabled(mmt == "true");
    }
    if let Some(mt) = initial_settings.get("dtsync_minimize_to_tray") {
        window::tray::set_minimize_to_tray_enabled(mt == "true");
    }
    if let Some(lang) = initial_settings.get("dtsync_lang") {
        window::tray::set_tray_lang(lang);
    }
    if let Some(cycle_raw) = initial_settings
        .get("dtsync_cycle_hotkey")
        .or_else(|| initial_settings.get("krosmosync_cycle_hotkey"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(cycle_raw)
        && let Some(vk) = v.get("vk").and_then(|x| x.as_u64())
    {
        window::set_cycle_hotkey_vk(vk as u32);
    }
    for slot_num in 1..=8u32 {
        let k1 = format!("dtsync_slot_hotkey_{}", slot_num);
        let k2 = format!("dtsync_slot_{}_hotkey", slot_num);
        let k3 = format!("krosmosync_slot_{}_hotkey", slot_num);
        if let Some(raw) = initial_settings
            .get(&k1)
            .or_else(|| initial_settings.get(&k2))
            .or_else(|| initial_settings.get(&k3))
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(raw)
            && let Some(vk) = v.get("vk").and_then(|x| x.as_u64())
        {
            window::set_slot_hotkey_vk(slot_num, vk as u32);
        }
    }
}

pub fn push_startup_scripts(
    script_buf: &mut StartupScriptBuffer,
    webview: &wry::WebView,
    initial_settings_json: &str,
    capture_mgr: &CaptureManager,
) {
    let init_persistence = window::placement::is_layout_persistence_enabled();
    let init_auto_max = window::placement::is_auto_maximize_enabled();
    eval_js_args(
        script_buf,
        webview,
        "window.updateLayoutPersistence",
        &[serde_json::Value::Bool(init_persistence)],
    );
    eval_js_args(
        script_buf,
        webview,
        "window.updateAutoMaximize",
        &[serde_json::Value::Bool(init_auto_max)],
    );

    eval_js_serializable(
        script_buf,
        webview,
        "window.updateAccountAliases",
        &window::load_account_aliases(),
        "alias",
    );
    eval_js_serializable(
        script_buf,
        webview,
        "window.updateAccountOrder",
        &window::load_account_order(),
        "ordre comptes",
    );
    eval_js_serializable(
        script_buf,
        webview,
        "window.updateSavedDevices",
        &dtsync::adb::wifi::load_saved_devices(),
        "appareils mémorisés",
    );

    eval_js_pre_json(
        script_buf,
        webview,
        "window.initAppSettings",
        initial_settings_json,
        &[],
    );
    eval_js_serializable(
        script_buf,
        webview,
        "window.updateCaptureStatus",
        &capture_mgr.status_payload(),
        "statut capture",
    );

    #[cfg(debug_assertions)]
    if let Ok(cap_tab) = std::env::var("DTSYNC_CAPTURE_TAB") {
        let script = match cap_tab.as_str() {
            "almanax" => Some("setTimeout(() => switchRightTab('almanax'), 300);"),
            "account_guide" => Some("setTimeout(() => openAccountGuideModal(), 300);"),
            "island_guide" => Some("setTimeout(() => openIslandGuideModal(), 300);"),
            "clone_guide" => Some("setTimeout(() => openCloneGuideModal(), 300);"),
            "usb_guide" => Some("setTimeout(() => openUsbGuideModal(), 300);"),
            "wifi_modal" => Some("setTimeout(() => openWifiConnectModal(), 300);"),
            "wifi_modal_scrolled" => Some(
                "setTimeout(() => { openWifiConnectModal(); setTimeout(() => { const body = document.querySelector('#wifi-connect-modal .modal-body-content'); if (body) body.scrollTop = 420; }, 400); }, 300);",
            ),
            "journal" => Some("setTimeout(() => toggleLogs(), 300);"),
            "journal_expanded" => Some(
                r#"setTimeout(() => { const drawer = document.getElementById('log-drawer'); if (drawer) { drawer.classList.add('open'); drawer.style.height = '210px'; drawer.style.padding = '10px 12px'; drawer.style.marginTop = '8px'; } if (window.appendLog) { window.appendLog("[INITIATIVE] Ordre d'initiative et fenêtres synchronisés : [0, 10, 13]"); window.appendLog("[ACTION] Basculement rapide vers le Compte 1 (F1)..."); window.appendLog("[SUCCESS] Profil Ultra 120 FPS appliqué avec succès (8 Mbps, 0ms)"); } }, 300);"#,
            ),
            "daily_journal" => Some(
                r#"setTimeout(() => { if (window.switchRightTab) window.switchRightTab('daily'); const drawer = document.getElementById('log-drawer'); if (drawer) { drawer.classList.add('open'); drawer.style.height = '200px'; drawer.style.padding = '10px 12px'; drawer.style.marginTop = '8px'; } if (window.appendLog) { window.appendLog("[INITIATIVE] Ordre d'initiative et fenêtres synchronisés : [0, 10, 13]"); window.appendLog("[ACTION] Basculement rapide vers le Compte 1 (F1)..."); window.appendLog("[SUCCESS] Profil Performance 60 FPS appliqué avec succès (12 Mbps, 3ms)"); } }, 300);"#,
            ),
            "screen" => Some("setTimeout(() => switchRightTab('screen'), 300);"),
            "maintenance" | "system" => Some("setTimeout(() => switchRightTab('maintenance'), 300);"),
            "almanax_detail" => {
                Some("window._autoOpenDetail = true; setTimeout(() => switchRightTab('almanax'), 300);")
            }
            "clone_ready" => Some("setTimeout(() => openCloneReadyModal && openCloneReadyModal(4), 300);"),
            _ => None,
        };
        if let Some(s) = script {
            script_buf.push_or_eval(s.into(), webview);
        }
    }
}

pub struct StartupScriptBuffer {
    ui_ready: bool,
    pending: Vec<String>,
}

impl StartupScriptBuffer {
    pub fn new() -> Self {
        Self {
            ui_ready: false,
            pending: Vec::new(),
        }
    }

    pub fn push_or_eval(&mut self, script: String, webview: &wry::WebView) {
        if self.ui_ready {
            if let Err(e) = webview.evaluate_script(&script) {
                eprintln!("[WARN] evaluate_script failed: {:?}", e);
            }
        } else if self.pending.len() < 2048 {
            self.pending.push(script);
        }
    }

    pub fn mark_ready_and_flush(&mut self, webview: &wry::WebView) {
        self.ui_ready = true;
        for script in self.pending.drain(..) {
            if let Err(e) = webview.evaluate_script(&script) {
                eprintln!("[WARN] evaluate_script flush failed: {:?}", e);
            }
        }
    }
}

pub fn is_valid_js_fn_name(fn_name: &str) -> bool {
    !fn_name.is_empty()
        && fn_name.len() <= 128
        && !fn_name.starts_with('.')
        && !fn_name.ends_with('.')
        && !fn_name.contains("..")
        && fn_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

pub fn build_eval_js_call(fn_name: &str, args: &[serde_json::Value]) -> Result<String, String> {
    if !is_valid_js_fn_name(fn_name) {
        return Err(format!("Nom de fonction JS invalide : {}", fn_name));
    }
    let mut serialized = Vec::with_capacity(args.len());
    for arg in args {
        let s = serde_json::to_string(arg)
            .map_err(|e| format!("Erreur sérialisation JSON pour {} : {}", fn_name, e))?;
        serialized.push(s);
    }
    Ok(format!(
        "if (typeof {0} === 'function') {0}({1});",
        fn_name,
        serialized.join(", ")
    ))
}

pub fn build_eval_js_pre_json(
    fn_name: &str,
    raw_json: &str,
    extra_args: &[serde_json::Value],
) -> Result<String, String> {
    if !is_valid_js_fn_name(fn_name) {
        return Err(format!("Nom de fonction JS invalide : {}", fn_name));
    }
    let parsed: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| format!("Payload JSON invalide pour {} : {}", fn_name, e))?;
    let mut all_args = Vec::with_capacity(1 + extra_args.len());
    all_args.push(parsed);
    all_args.extend(extra_args.iter().cloned());
    build_eval_js_call(fn_name, &all_args)
}

pub fn eval_js_args(
    buf: &mut StartupScriptBuffer,
    webview: &wry::WebView,
    fn_name: &str,
    args: &[serde_json::Value],
) {
    match build_eval_js_call(fn_name, args) {
        Ok(script) => buf.push_or_eval(script, webview),
        Err(err) => eprintln!("[WARN] eval_js_args ignoré : {}", err),
    }
}

pub fn eval_js_pre_json(
    buf: &mut StartupScriptBuffer,
    webview: &wry::WebView,
    fn_name: &str,
    raw_json: &str,
    extra_args: &[serde_json::Value],
) {
    match build_eval_js_pre_json(fn_name, raw_json, extra_args) {
        Ok(script) => buf.push_or_eval(script, webview),
        Err(err) => eprintln!("[WARN] eval_js_pre_json ignoré : {}", err),
    }
}

pub fn eval_js_serializable<T: serde::Serialize>(
    buf: &mut StartupScriptBuffer,
    webview: &wry::WebView,
    fn_name: &str,
    value: &T,
    label: &str,
) {
    match serde_json::to_value(value) {
        Ok(val) => eval_js_args(buf, webview, fn_name, &[val]),
        Err(e) => eprintln!("[WARN] Sérialisation {} impossible : {}", label, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_js_helpers_validate_fn_names_and_json() {
        assert!(is_valid_js_fn_name("window.appendLog"));
        assert!(is_valid_js_fn_name("window.updateLanScanResults"));
        assert!(!is_valid_js_fn_name("window.appendLog(); alert(1)"));
        assert!(!is_valid_js_fn_name(""));
        assert!(!is_valid_js_fn_name("..bad"));

        let multi = build_eval_js_call(
            "window.updateAccountState",
            &[
                serde_json::json!(10),
                serde_json::json!(true),
                serde_json::json!("TAB_1"),
            ],
        )
        .expect("multi-arg JS call");
        assert_eq!(
            multi,
            "if (typeof window.updateAccountState === 'function') window.updateAccountState(10, true, \"TAB_1\");"
        );

        let pre = build_eval_js_pre_json(
            "window.updateLanScanResults",
            "[{\"ip\":\"192.0.2.10\"}]",
            &[serde_json::json!(false)],
        )
        .expect("pre-json JS call");
        assert!(pre.starts_with(
            "if (typeof window.updateLanScanResults === 'function') window.updateLanScanResults("
        ));
        assert!(pre.ends_with(", false);"));

        assert!(build_eval_js_pre_json("window.updateVitals", "{bad json", &[]).is_err());
    }
}
