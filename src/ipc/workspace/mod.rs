use crate::scrcpy::{self, CameraZoomMode, DisplayModePreset};
use crate::window;

use super::{emit_vitals_snapshot, IpcContext, IpcMessage, UserEvent};

pub mod almanax_sync;
pub mod config_io;
pub mod updater;

pub use almanax_sync::next_almanax_dates;
pub use config_io::{
    is_safe_local_capture_dir, is_safe_setting_key, parse_newer_github_release,
    resolve_external_url, sanitize_settings_map,
};
pub use updater::{
    build_update_swap_script, extract_zip_safe, is_allowed_redirect_final_url,
    is_allowed_release_url, is_safe_version_label, parse_sha256_for_asset,
};

pub fn handle_workspace_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "set_video_codec" => {
            if let Some(c) = &msg.codec {
                ctx.scrcpy.set_video_codec(c);
                let _ = window::save_app_setting("dtsync_video_codec", c);
                let label =
                    match scrcpy::builder::normalize_video_codec(&ctx.scrcpy.get_video_codec()) {
                        "h265" => "H.265 (HEVC)",
                        "av1" => "AV1",
                        _ => "H.264 (AVC)",
                    };
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Codec vidéo réglé sur {}.",
                    label
                )));
                let serial = ctx
                    .active_serial
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone();
                let adb = ctx.adb.clone();
                let scrcpy = ctx.scrcpy.clone();
                let proxy = ctx.proxy.clone();
                ctx.rt_handle.spawn(async move {
                    emit_vitals_snapshot(&adb, &scrcpy, &proxy, &serial).await;
                });
            }
            true
        }
        "set_preset" => {
            if let Some(p) = &msg.preset {
                let preset_enum = parse_quality_preset(p);
                ctx.scrcpy.set_preset(preset_enum);
                let _ = window::save_app_setting("dtsync_quality_preset", p);
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Profil de fluidité appliqué : {:?}",
                    preset_enum
                )));
                let serial = ctx
                    .active_serial
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone();
                let adb = ctx.adb.clone();
                let scrcpy = ctx.scrcpy.clone();
                let proxy = ctx.proxy.clone();
                ctx.rt_handle.spawn(async move {
                    emit_vitals_snapshot(&adb, &scrcpy, &proxy, &serial).await;
                });
            }
            true
        }
        "set_display_mode" => {
            if let Some(m) = &msg.mode {
                let preset = parse_display_mode(m);
                ctx.scrcpy.set_display_preset(preset);
                let _ = window::save_app_setting("dtsync_display_mode", m);
                let desc = match preset {
                    DisplayModePreset::Tablet2K => "Tablette 2K (2960x1848)",
                    DisplayModePreset::Tablet1080p => "Full HD 1080p",
                    DisplayModePreset::Tablet4_3 => "Format 16:10 (1728x1080)",
                    DisplayModePreset::Phone900p => "Équilibré 900p",
                    DisplayModePreset::Phone720p => "Compact 720p",
                };
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Format d'affichage réglé : {}.",
                    desc
                )));
            }
            true
        }
        "set_camera_zoom" => {
            if let Some(z) = &msg.zoom {
                let zoom_mode = parse_camera_zoom(z);
                ctx.scrcpy.set_camera_zoom(zoom_mode);
                let _ = window::save_app_setting("dtsync_camera_zoom", z);
                let desc = match zoom_mode {
                    CameraZoomMode::WideBlackBars => "Grand angle",
                    CameraZoomMode::Normal => "Standard",
                    CameraZoomMode::Close => "Rapproché",
                };
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Cadrage configuré : {}.",
                    desc
                )));
            }
            true
        }
        "save_app_setting" => {
            if let Some(k) = &msg.key {
                if !is_safe_setting_key(k) {
                    return true;
                }
                let raw_v = msg.value.as_deref().unwrap_or_default();
                if k == "dtsync_capture_dir" && !is_safe_local_capture_dir(raw_v) {
                    return true;
                }
                let v = if k == "dtsync_battery_unrestricted" {
                    if raw_v == "true" { "true" } else { "false" }
                } else {
                    raw_v
                };
                let _ = window::save_app_setting(k, v);
                apply_live_setting(ctx, k, v);
            }
            true
        }
        "save_app_settings" => {
            if let Some(settings) = &msg.settings {
                let sanitized = sanitize_settings_map(settings, false);
                let prev_battery_unrestricted = sanitized
                    .contains_key("dtsync_battery_unrestricted")
                    .then(|| {
                        window::load_app_settings()
                            .get("dtsync_battery_unrestricted")
                            .is_some_and(|v| v == "true")
                    });
                let _ = window::save_app_settings_bulk(&sanitized);
                for (k, v) in &sanitized {
                    apply_live_setting(ctx, k, v);
                }
                if let Some(raw_val) = sanitized.get("dtsync_battery_unrestricted") {
                    let target_enabled = raw_val == "true";
                    if prev_battery_unrestricted != Some(target_enabled) {
                        sync_battery_unrestricted_if_connected(ctx, target_enabled);
                    }
                }
            }
            true
        }
        "get_app_settings" => {
            let current = window::load_app_settings();
            if let Ok(json) = serde_json::to_string(&current) {
                let _ = ctx.proxy.send_event(UserEvent::AppSettings(json));
            }
            true
        }
        "set_cycle_hotkey" => {
            if let Some(vk) = msg.vk {
                window::hooks::set_cycle_hotkey_vk(vk);
                let key_name = msg
                    .key_name
                    .clone()
                    .unwrap_or_else(|| format!("VK_{:#X}", vk));
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Touche de défilement : [{}] (Shift+[{}] pour reculer).",
                    key_name, key_name
                )));
            }
            true
        }
        "set_slot_hotkey" => {
            if let (Some(slot), Some(vk)) = (msg.slot, msg.vk) {
                window::hooks::set_slot_hotkey_vk(slot as u32, vk);
                let key_name = msg
                    .key_name
                    .clone()
                    .unwrap_or_else(|| format!("VK_{:#X}", vk));
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Raccourci Compte {} : [{}].",
                    slot, key_name
                )));
            }
            true
        }
        "set_background_throttling" | "toggle_background_throttling" => {
            let new_state = if let Some(en) = msg.enabled {
                window::focus::set_background_throttling(en);
                en
            } else {
                let cur = window::focus::is_background_throttling_enabled();
                window::focus::set_background_throttling(!cur);
                !cur
            };
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[INFO] Éco arrière-plan : {}.",
                if new_state { "Activé" } else { "Désactivé" }
            )));
            true
        }
        "paste_to_active_window" => {
            window::focus::send_paste_to_foreground();
            true
        }
        "toggle_layout_persistence" | "toggle_persistence" | "layout_persistence_toggle" => {
            let is_enabled = window::placement::toggle_layout_persistence();
            let _ = ctx
                .proxy
                .send_event(UserEvent::LayoutPersistenceState(is_enabled));
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[INFO] Mémorisation des positions : {}.",
                if is_enabled { "Activée" } else { "Désactivée" }
            )));
            true
        }
        "set_layout_persistence" | "set_persistence" => {
            let target = msg
                .enabled
                .unwrap_or_else(|| !window::placement::is_layout_persistence_enabled());
            window::placement::set_layout_persistence_enabled(target);
            let _ = ctx
                .proxy
                .send_event(UserEvent::LayoutPersistenceState(target));
            true
        }
        "toggle_auto_maximize" | "auto_maximize_toggle" => {
            let is_enabled = window::placement::toggle_auto_maximize();
            let _ = ctx
                .proxy
                .send_event(UserEvent::AutoMaximizeState(is_enabled));
            true
        }
        "set_auto_maximize" => {
            let target = msg
                .enabled
                .unwrap_or_else(|| !window::placement::is_auto_maximize_enabled());
            window::placement::set_auto_maximize_enabled(target);
            let _ = ctx.proxy.send_event(UserEvent::AutoMaximizeState(target));
            true
        }
        "tile_windows" | "auto_tile" | "arrange_grid" | "tile_grid" | "tile_focus" => {
            let is_focus = action_norm == "tile_focus"
                || msg
                    .mode
                    .as_deref()
                    .is_some_and(|m| m.eq_ignore_ascii_case("focus"));
            let count = if is_focus {
                window::tiling::tile_focus_vignettes()
            } else {
                window::tile_all_game_windows()
            };
            if count == 0 {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[INFO] Aucune fenêtre de jeu active à agencer.".into(),
                ));
            } else {
                let label = if is_focus {
                    "mode Focus + Vignettes"
                } else {
                    "grille équilibrée"
                };
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] {} fenêtre(s) agencée(s) ({}).",
                    count, label
                )));
            }
            true
        }
        "reset_window_placements" | "reset_placements" | "reset_layout" => {
            if let Err(e) = window::placement::reset_window_placements() {
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[ERROR] Réinitialisation positions : {}",
                    e
                )));
            } else {
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[SUCCESS] Positions et tailles des fenêtres réinitialisées.".into(),
                ));
                let is_enabled = window::placement::is_layout_persistence_enabled();
                let _ = ctx
                    .proxy
                    .send_event(UserEvent::LayoutPersistenceState(is_enabled));
            }
            true
        }
        "toggle_physical_keyboard" | "physical_keyboard_toggle" | "toggle_keyboard" => {
            let new_state = !ctx.scrcpy.is_physical_keyboard_enabled();
            ctx.scrcpy.set_physical_keyboard(new_state);
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[INFO] Clavier PC direct (UHID) : {}.",
                if new_state { "Activé" } else { "Désactivé" }
            )));
            true
        }
        "set_physical_keyboard" => {
            let target = msg.enabled.unwrap_or(true);
            ctx.scrcpy.set_physical_keyboard(target);
            true
        }
        "toggle_ime_policy_local" => {
            let next = !ctx.scrcpy.get_comfort_options().ime_policy_local;
            let val = if next { "true" } else { "false" };
            ctx.scrcpy.apply_comfort_setting("dtsync_ime_policy_local", val);
            let _ = window::settings::save_app_setting("dtsync_ime_policy_local", val);
            let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                "[INFO] Clavier virtuel Android local dans la fenêtre : {}.",
                if next { "Activé" } else { "Désactivé" }
            )));
            true
        }
        "set_ime_policy_local" => {
            let target = msg.enabled.unwrap_or(true);
            let val = if target { "true" } else { "false" };
            ctx.scrcpy.apply_comfort_setting("dtsync_ime_policy_local", val);
            let _ = window::settings::save_app_setting("dtsync_ime_policy_local", val);
            true
        }
        "set_hover_focus" | "toggle_hover_focus" => {
            let target = msg
                .enabled
                .unwrap_or_else(|| !window::hooks::is_hover_focus_enabled());
            window::hooks::set_hover_focus_enabled(target);
            let _ = window::settings::save_app_setting(
                "dtsync_hover_focus",
                if target { "true" } else { "false" },
            );
            true
        }
        "set_swap_xbuttons" | "toggle_swap_xbuttons" => {
            let target = msg
                .enabled
                .unwrap_or_else(|| !window::hooks::is_swap_mouse_xbuttons_enabled());
            window::hooks::set_swap_mouse_xbuttons(target);
            let _ = window::settings::save_app_setting(
                "dtsync_swap_xbuttons",
                if target { "true" } else { "false" },
            );
            true
        }
        "set_multi_monitor_tiling" | "toggle_multi_monitor_tiling" => {
            let target = msg
                .enabled
                .unwrap_or_else(|| !window::tiling::is_multi_monitor_tiling_enabled());
            window::tiling::set_multi_monitor_tiling_enabled(target);
            let _ = window::settings::save_app_setting(
                "dtsync_multi_monitor_tiling",
                if target { "true" } else { "false" },
            );
            true
        }
        "fetch_almanax" | "get_almanax" | "refresh_almanax" => {
            almanax_sync::handle(ctx, action_norm, msg)
        }
        "apply_config_all_devices" => {
            let mut bulk = std::collections::HashMap::new();
            if let Some(ref q) = msg.preset {
                ctx.scrcpy.set_preset(parse_quality_preset(q));
                bulk.insert("dtsync_quality_preset".to_string(), q.clone());
            }
            if let Some(ref c) = msg.codec {
                ctx.scrcpy.set_video_codec(c);
                bulk.insert("dtsync_video_codec".to_string(), c.clone());
            }
            if let Some(ref m) = msg.mode {
                ctx.scrcpy.set_display_preset(parse_display_mode(m));
                bulk.insert("dtsync_display_mode".to_string(), m.clone());
            }
            if let Some(ref z) = msg.zoom {
                ctx.scrcpy.set_camera_zoom(parse_camera_zoom(z));
                bulk.insert("dtsync_camera_zoom".to_string(), z.clone());
            }
            if !bulk.is_empty() {
                let _ = window::save_app_settings_bulk(&bulk);
            }
            let _ = ctx.proxy.send_event(UserEvent::Log(
                "[SUCCESS] Configuration appliquée à tous les appareils.".into(),
            ));
            true
        }
        "get_custom_presets"
        | "save_custom_preset"
        | "delete_custom_preset"
        | "get_teams"
        | "save_team"
        | "delete_team"
        | "set_active_team"
        | "export_config"
        | "import_config"
        | "open_external_url" => config_io::handle(ctx, action_norm, msg),
        "check_for_update" | "download_app_update" | "install_app_update" => {
            updater::handle(ctx, action_norm, msg)
        }
        "set_mini_hud_mode" | "toggle_mini_hud" => {
            let enabled = msg.enabled.unwrap_or(false);
            let _ = ctx.proxy.send_event(UserEvent::MiniHudResize(enabled));
            true
        }
        _ => false,
    }
}

pub(crate) fn parse_quality_preset(raw: &str) -> scrcpy::QualityPreset {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ultra" | "120" | "120fps" => scrcpy::QualityPreset::Ultra,
        "balanced" | "equilibre" | "45" => scrcpy::QualityPreset::Balanced,
        "eco" | "30" => scrcpy::QualityPreset::Eco,
        _ => scrcpy::QualityPreset::Performance,
    }
}

fn parse_display_mode(raw: &str) -> DisplayModePreset {
    match raw {
        "tablet2k" | "2k" | "qhd" | "tablet_2k" => DisplayModePreset::Tablet2K,
        "tablet4_3" | "4_3" | "tablet43" => DisplayModePreset::Tablet4_3,
        "phone900p" | "phone_900p" => DisplayModePreset::Phone900p,
        "phone720p" | "phone_720p" => DisplayModePreset::Phone720p,
        _ => DisplayModePreset::Tablet1080p,
    }
}

fn parse_camera_zoom(raw: &str) -> CameraZoomMode {
    match raw {
        "normal" => CameraZoomMode::Normal,
        "close" | "rapproche" | "zoom_stretch" | "stretch" | "fill" => CameraZoomMode::Close,
        _ => CameraZoomMode::WideBlackBars,
    }
}

fn sync_battery_unrestricted_if_connected(ctx: &IpcContext, enabled: bool) {
    let adb_ref = ctx.adb.clone();
    let scrcpy_ref = ctx.scrcpy.clone();
    let proxy_ref = ctx.proxy.clone();
    ctx.rt_handle.spawn(async move {
        let Ok(devs) = adb_ref.list_devices_async().await else {
            return;
        };
        let mut dedup = crate::adb::DeviceDeduplicator::default();
        for dev in devs {
            if scrcpy_ref.is_device_hidden(&dev.serial) {
                continue;
            }
            let info = adb_ref.get_device_info(&dev.serial).await;
            if (!info.hw_serial.is_empty() && scrcpy_ref.is_device_hidden(&info.hw_serial))
                || (!info.wifi_ip.is_empty() && scrcpy_ref.is_device_hidden(&info.wifi_ip))
                || !dedup.accept(&dev.serial, &info.hw_serial, &info.wifi_ip)
            {
                continue;
            }
            if let Ok(count) = adb_ref
                .set_battery_optimization_whitelist(&dev.serial, enabled)
                .await
            {
                let status_txt = if enabled { "activée" } else { "désactivée" };
                let _ = proxy_ref.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Liste blanche batterie (Doze) {} pour {} paquet(s) sur {}.",
                    status_txt, count, dev.serial
                )));
            }
        }
    });
}

pub(super) fn apply_live_setting(ctx: &IpcContext, key: &str, value: &str) {
    match key {
        "dtsync_video_codec" => ctx.scrcpy.set_video_codec(value),
        "dtsync_quality_preset" => ctx.scrcpy.set_preset(parse_quality_preset(value)),
        // Persisted via save_app_setting; Android ADB whitelist is applied on explicit toggle or bulk/import sync
        "dtsync_battery_unrestricted" => {}
        "dtsync_display_mode" => ctx.scrcpy.set_display_preset(parse_display_mode(value)),
        "dtsync_camera_zoom" => ctx.scrcpy.set_camera_zoom(parse_camera_zoom(value)),
        "dtsync_physical_keyboard" => ctx.scrcpy.set_physical_keyboard(value != "false"),
        "dtsync_auto_oauth_routing" => {
            *ctx.scrcpy
                .auto_oauth_routing
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = value != "false";
        }
        "dtsync_fps_throttling" | "dtsync_background_throttling" => {
            window::focus::set_background_throttling(value != "false")
        }
        "dtsync_layout_persistence" => {
            window::placement::set_layout_persistence_enabled(value != "false")
        }
        "dtsync_auto_maximize" => window::placement::set_auto_maximize_enabled(value == "true"),
        "dtsync_audio_focus_mode" => {
            ctx.scrcpy.apply_comfort_setting(key, value);
            window::audio::set_audio_focus_mode(value);
        }
        "dtsync_audio_duck_level" => window::audio::set_audio_duck_level(value),
        "dtsync_win11_colored_borders" => {
            window::focus::set_win11_colored_borders(value != "false")
        }
        "dtsync_streamer_privacy" => window::focus::set_streamer_privacy_enabled(value == "true"),
        "dtsync_pc_rec_audio" => {
            ctx.capture.set_pc_rec_audio_enabled(value == "true");
            super::emit_capture_status(ctx);
        }
        "dtsync_instant_replay" => {
            ctx.capture.set_instant_replay_enabled(value == "true");
            super::emit_capture_status(ctx);
        }
        "dtsync_live_preview_dock" => {
            window::preview_dock::set_preview_dock_enabled(value == "true")
        }
        "dtsync_audio_ping_glow" => window::audio::set_audio_ping_glow_enabled(value == "true"),
        "dtsync_hover_focus" => window::hooks::set_hover_focus_enabled(value == "true"),
        "dtsync_swap_xbuttons" => window::hooks::set_swap_mouse_xbuttons(value == "true"),
        "dtsync_multi_monitor_tiling" => {
            window::tiling::set_multi_monitor_tiling_enabled(value == "true")
        }
        "dtsync_minimize_to_tray" => window::tray::set_minimize_to_tray_enabled(value == "true"),
        "dtsync_lang" => window::tray::set_tray_lang(value),
        "dtsync_mirror_audio_dup"
        | "dtsync_low_latency_idr"
        | "dtsync_render_driver_d3d11"
        | "dtsync_low_latency_encoder"
        | "dtsync_flex_display"
        | "dtsync_mirror_crop"
        | "dtsync_mirror_orientation"
        | "dtsync_gamepad_uhid"
        | "dtsync_keep_game_on_close"
        | "dtsync_ime_policy_local"
        | "dtsync_mirror_screen_policy"
        | "dtsync_anti_right_click_back"
        | "dtsync_isolate_clipboard" => ctx.scrcpy.apply_comfort_setting(key, value),
        "dtsync_cycle_hotkey" | "krosmosync_cycle_hotkey" => {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(value)
                && let Some(vk) = v.get("vk").and_then(|x| x.as_u64())
            {
                window::hooks::set_cycle_hotkey_vk(vk as u32);
            }
        }
        other => {
            if let Some(rest) = other
                .strip_prefix("dtsync_slot_hotkey_")
                .or_else(|| other.strip_prefix("dtsync_slot_"))
                .or_else(|| other.strip_prefix("krosmosync_slot_"))
                && let Some(slot_str) = rest.strip_suffix("_hotkey").or(Some(rest))
                && let Ok(slot_num) = slot_str.parse::<u32>()
                && (1..=8).contains(&slot_num)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(value)
                && let Some(vk) = v.get("vk").and_then(|x| x.as_u64())
            {
                window::hooks::set_slot_hotkey_vk(slot_num, vk as u32);
            }
        }
    }
}
