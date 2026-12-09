use anyhow::Result;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static CACHED_SETTINGS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static SETTINGS_WRITE_LOCK: Mutex<()> = Mutex::new(());
static TEST_SETTINGS_PATH_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

#[doc(hidden)]
pub fn set_test_settings_path_override(path: Option<PathBuf>) {
    let _wg = SETTINGS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    *TEST_SETTINGS_PATH_OVERRIDE
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = path;
    *CACHED_SETTINGS.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

pub fn get_settings_path() -> PathBuf {
    if let Some(ref custom) = *TEST_SETTINGS_PATH_OVERRIDE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
    {
        return custom.clone();
    }
    if crate::storage::is_test_binary_process() {
        return std::env::temp_dir().join(format!("DTSync_test_settings_{}.json", std::process::id()));
    }
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local_appdata).join("DTSync").join("app_settings.json")
    } else {
        std::env::temp_dir().join("DTSync_app_settings.json")
    }
}

fn load_app_settings_unlocked() -> HashMap<String, String> {
    let path = get_settings_path();
    let mut map: HashMap<String, String> = if path.exists() {
        match fs::read_to_string(&path) {
            Ok(s) => match serde_json::from_str::<HashMap<String, String>>(&s) {
                Ok(parsed) => parsed,
                Err(_) => {
                    crate::storage::archive_corrupt_file(&path);
                    HashMap::new()
                }
            },
            Err(_) => HashMap::new(),
        }
    } else {
        HashMap::new()
    };

    // Clean stray test keys if an earlier build leaked test data into user settings
    map.remove("test_key_temp");
    map.remove("dtsync_test_persist_key");
    map.remove("dtsync_bulk_1");
    map.remove("dtsync_bulk_2");

    // Sensible persistent defaults (1080p / 60 FPS avoids default thermal overload on multi-account sessions)
    map.entry("dtsync_display_mode".to_string()).or_insert_with(|| "tablet1080p".to_string());
    map.entry("dtsync_quality_preset".to_string()).or_insert_with(|| "performance".to_string());
    map.entry("dtsync_video_codec".to_string()).or_insert_with(|| "h264".to_string());
    map.entry("dtsync_theme".to_string()).or_insert_with(|| "obsidian".to_string());
    map.entry("dtsync_lang".to_string()).or_insert_with(|| "fr".to_string());
    map.entry("dtsync_layout_persistence".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_auto_maximize".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_auto_rotation".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_physical_keyboard".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_ime_policy_local".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_battery_protect".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_battery_unrestricted".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_fps_throttling".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_auto_oauth_routing".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_audio_focus_mode".to_string()).or_insert_with(|| "off".to_string());
    map.entry("dtsync_mirror_audio_dup".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_audio_duck_level".to_string()).or_insert_with(|| "0.20".to_string());
    map.entry("dtsync_low_latency_idr".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_render_driver_d3d11".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_low_latency_encoder".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_flex_display".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_bypass_charging".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_live_preview_dock".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_audio_ping_glow".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_anti_right_click_back".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_auto_dnd".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_streamer_privacy".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_isolate_clipboard".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_instant_replay".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_pc_rec_audio".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_mirror_crop".to_string()).or_default();
    map.entry("dtsync_mirror_orientation".to_string()).or_default();
    map.entry("dtsync_gamepad_uhid".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_keep_game_on_close".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_mirror_screen_policy".to_string()).or_insert_with(|| "keep_on".to_string());
    map.entry("dtsync_win11_colored_borders".to_string()).or_insert_with(|| "true".to_string());
    map.entry("dtsync_hover_focus".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_swap_xbuttons".to_string()).or_insert_with(|| "false".to_string());
    map.entry("dtsync_multi_monitor_tiling".to_string()).or_insert_with(|| "false".to_string());

    map
}

pub fn load_app_settings() -> HashMap<String, String> {
    {
        let guard = CACHED_SETTINGS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref map) = *guard {
            return map.clone();
        }
    }
    let _wg = SETTINGS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut guard = CACHED_SETTINGS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref map) = *guard {
        return map.clone();
    }
    let map = load_app_settings_unlocked();
    *guard = Some(map.clone());
    map
}

fn load_or_cached_settings_unlocked() -> HashMap<String, String> {
    let guard = CACHED_SETTINGS.lock().unwrap_or_else(|p| p.into_inner());
    match guard.as_ref() {
        Some(m) => m.clone(),
        None => load_app_settings_unlocked(),
    }
}

pub fn save_app_setting(key: &str, value: &str) -> Result<()> {
    let _wg = SETTINGS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut map = load_or_cached_settings_unlocked();
    map.insert(key.to_string(), value.to_string());

    let path = get_settings_path();
    let json = serde_json::to_string_pretty(&map)?;
    crate::storage::atomic_write_str(&path, &json)?;
    *CACHED_SETTINGS.lock().unwrap_or_else(|p| p.into_inner()) = Some(map);
    Ok(())
}

pub fn save_app_settings_bulk(updates: &HashMap<String, String>) -> Result<()> {
    let _wg = SETTINGS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut map = load_or_cached_settings_unlocked();
    for (k, v) in updates {
        map.insert(k.clone(), v.clone());
    }

    let path = get_settings_path();
    let json = serde_json::to_string_pretty(&map)?;
    crate::storage::atomic_write_str(&path, &json)?;
    *CACHED_SETTINGS.lock().unwrap_or_else(|p| p.into_inner()) = Some(map);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_settings_defaults_and_roundtrip() {
        let settings = load_app_settings();
        assert!(settings.contains_key("dtsync_display_mode"));
        assert!(settings.contains_key("dtsync_quality_preset"));
        assert!(settings.contains_key("dtsync_theme"));
        assert!(settings.contains_key("dtsync_battery_unrestricted"));
        assert_eq!(settings.get("dtsync_pc_rec_audio").map(String::as_str), Some("false"));

        let _ = save_app_setting("test_key_temp", "val_123");
        let updated = load_app_settings();
        assert_eq!(updated.get("test_key_temp").map(|s| s.as_str()), Some("val_123"));
    }
}
