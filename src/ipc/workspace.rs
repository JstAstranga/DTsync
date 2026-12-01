use crate::scrcpy::{self, CameraZoomMode, DisplayModePreset};
use crate::window;

use super::{emit_vitals_snapshot, IpcContext, IpcMessage, UserEvent};

pub fn handle_workspace_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "set_video_codec" => {
            if let Some(c) = &msg.codec {
                ctx.scrcpy.set_video_codec(c);
                let _ = window::save_app_setting("dtsync_video_codec", c);
                let label = match scrcpy::builder::normalize_video_codec(&ctx.scrcpy.get_video_codec()) {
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
                let raw_v = msg.value.as_deref().unwrap_or_default();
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
                let prev_battery_unrestricted = settings
                    .contains_key("dtsync_battery_unrestricted")
                    .then(|| {
                        window::load_app_settings()
                            .get("dtsync_battery_unrestricted")
                            .is_some_and(|v| v == "true")
                    });
                let _ = window::save_app_settings_bulk(settings);
                for (k, v) in settings {
                    apply_live_setting(ctx, k, v);
                }
                if let Some(raw_val) = settings.get("dtsync_battery_unrestricted") {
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
                || msg.mode.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("focus"));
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
            let proxy = ctx.proxy.clone();
            let dates: Vec<String> = msg
                .dates
                .clone()
                .unwrap_or_default()
                .into_iter()
                .filter(|d| crate::almanax::is_valid_almanax_date(d))
                .take(30)
                .collect();
            let force = msg.force.unwrap_or(false);
            ctx.rt_handle.spawn(async move {
                let target_dates = if dates.is_empty() {
                    next_almanax_dates(30)
                } else {
                    dates
                };
                let first_date = target_dates.first().cloned().unwrap_or_default();
                let cache_file = if crate::almanax::is_valid_almanax_date(&first_date)
                    && let Ok(local_appdata) = std::env::var("LOCALAPPDATA")
                {
                    let dir = std::path::PathBuf::from(local_appdata)
                        .join("DTSync")
                        .join("cache");
                    let _ = std::fs::create_dir_all(&dir);
                    Some(dir.join(format!("almanax_{}.json", first_date)))
                } else {
                    None
                };

                if !force
                    && let Some(ref cf) = cache_file
                    && cf.exists()
                    && let Ok(cached_json) = std::fs::read_to_string(cf)
                    && let Ok(parsed) = serde_json::from_str::<Vec<crate::almanax::AlmanaxDay>>(&cached_json)
                    && parsed.len() >= target_dates.len()
                    && parsed
                        .iter()
                        .zip(target_dates.iter())
                        .all(|(day, expected)| &day.date == expected)
                    && let Ok(safe_json) = serde_json::to_string(&parsed)
                {
                    let _ = proxy.send_event(UserEvent::AlmanaxData(safe_json));
                    return;
                }

                let dates_clone = target_dates.clone();
                match crate::almanax::fetch_almanax_days_async(&dates_clone).await {
                    Ok(days) => {
                        if let Ok(json_str) = serde_json::to_string(&days) {
                            // Never poison the daily cache with truncated/partial fetches when only 1-2 days succeeded.
                            if days.len() >= target_dates.len()
                                && let Some(ref cf) = cache_file
                            {
                                let _ = std::fs::write(cf, &json_str);
                            }
                            let _ = proxy.send_event(UserEvent::AlmanaxData(json_str));
                        }
                    }
                    Err(e) => {
                        if let Some(ref cf) = cache_file
                            && let Some(cache_dir) = cf.parent()
                            && let Some(offline_days) = load_offline_almanax_fallback(cache_dir, &target_dates)
                            && let Ok(offline_json) = serde_json::to_string(&offline_days)
                        {
                            let _ = proxy.send_event(UserEvent::AlmanaxData(offline_json));
                            let _ = proxy.send_event(UserEvent::Log(
                                "[INFO] Almanax chargé depuis le cache hors-ligne.".into(),
                            ));
                        } else {
                            let _ = proxy.send_event(UserEvent::Log(format!(
                                "[WARN] Synchronisation Almanax impossible : {}",
                                e
                            )));
                        }
                    }
                }
            });
            true
        }
        "get_custom_presets" => {
            let presets = window::load_custom_presets();
            if let Ok(json) = serde_json::to_string(&presets) {
                let _ = ctx.proxy.send_event(UserEvent::CustomPresets(json));
            }
            true
        }
        "save_custom_preset" => {
            if let (Some(p_name), Some(p_data)) = (&msg.preset_name, &msg.preset_data) {
                let clean_name = p_name.trim();
                if clean_name.is_empty() {
                    let _ = ctx.proxy.send_event(UserEvent::Log(
                        "[WARN] Saisissez un nom de preset valide.".into(),
                    ));
                    return true;
                }
                let _ = window::save_custom_preset(clean_name, p_data.clone());
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Preset '{}' enregistré.",
                    clean_name
                )));
                let presets = window::load_custom_presets();
                if let Ok(json) = serde_json::to_string(&presets) {
                    let _ = ctx.proxy.send_event(UserEvent::CustomPresets(json));
                }
            }
            true
        }
        "delete_custom_preset" => {
            if let Some(p_name) = &msg.preset_name {
                let _ = window::delete_custom_preset(p_name);
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Preset '{}' supprimé.",
                    p_name
                )));
                let presets = window::load_custom_presets();
                if let Ok(json) = serde_json::to_string(&presets) {
                    let _ = ctx.proxy.send_event(UserEvent::CustomPresets(json));
                }
            }
            true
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
        "get_teams" => {
            let teams = window::team::load_teams();
            if let Ok(json) = serde_json::to_string(&teams) {
                let _ = ctx.proxy.send_event(UserEvent::TeamsList(json));
            }
            let active_id = window::team::get_active_team_id();
            let _ = ctx.proxy.send_event(UserEvent::ActiveTeamId(active_id));
            true
        }
        "save_team" => {
            if let Some(t) = msg.team.clone() {
                let _ = window::team::save_team(t);
                let teams = window::team::load_teams();
                if let Ok(json) = serde_json::to_string(&teams) {
                    let _ = ctx.proxy.send_event(UserEvent::TeamsList(json));
                }
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[SUCCESS] Équipe enregistrée.".into(),
                ));
            }
            true
        }
        "delete_team" => {
            if let Some(target_id) = msg
                .id
                .clone()
                .or_else(|| msg.team_id.clone())
                .filter(|s| !s.is_empty())
            {
                let _ = window::team::delete_team(&target_id);
                let teams = window::team::load_teams();
                if let Ok(json) = serde_json::to_string(&teams) {
                    let _ = ctx.proxy.send_event(UserEvent::TeamsList(json));
                }
                let _ = ctx.proxy.send_event(UserEvent::Log(
                    "[INFO] Équipe supprimée.".into(),
                ));
            }
            true
        }
        "set_active_team" => {
            if let Some(target_id) = msg
                .id
                .clone()
                .or_else(|| msg.team_id.clone())
                .filter(|s| !s.is_empty())
            {
                let _ = window::team::set_active_team_id(&target_id);
                let _ = ctx.proxy.send_event(UserEvent::ActiveTeamId(target_id));
            }
            true
        }
        "export_config" => {
            let proxy = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                let bundle = serde_json::json!({
                    "app": "DTSync",
                    "version": 1,
                    "settings": window::load_app_settings(),
                    "teams": window::team::load_teams(),
                    "presets": window::load_custom_presets(),
                    "aliases": window::load_account_aliases(),
                    "order": window::load_account_order(),
                });
                let default_name = format!(
                    "DTSync_Config_{}.json",
                    crate::capture::format_timestamp()
                );
                let dest = tokio::task::spawn_blocking(move || {
                    crate::capture::pick_save_json_dialog(&default_name)
                })
                .await
                .ok()
                .flatten();

                if let Some(path) = dest
                    && let Ok(pretty) = serde_json::to_string_pretty(&bundle)
                {
                    match tokio::fs::write(&path, pretty).await {
                        Ok(_) => {
                            let _ = proxy.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Configuration exportée : {}",
                                path
                            )));
                        }
                        Err(e) => {
                            let _ = proxy.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec export configuration : {}",
                                e
                            )));
                        }
                    }
                }
            });
            true
        }
        "import_config" => {
            let ctx_c = ctx.clone();
            ctx.rt_handle.spawn(async move {
                let src_opt = tokio::task::spawn_blocking(crate::capture::pick_open_json_dialog)
                    .await
                    .ok()
                    .flatten();
                let Some(src) = src_opt else {
                    return;
                };
                let Ok(raw) = tokio::fs::read_to_string(&src).await else {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[ERROR] Impossible de lire le fichier de configuration.".into(),
                    ));
                    return;
                };
                let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[ERROR] Fichier JSON invalide.".into(),
                    ));
                    return;
                };

                if let Some(settings) = val.get("settings").and_then(|v| {
                    serde_json::from_value::<std::collections::HashMap<String, String>>(v.clone()).ok()
                }) {
                    let prev_battery_unrestricted = settings
                        .contains_key("dtsync_battery_unrestricted")
                        .then(|| {
                            window::load_app_settings()
                                .get("dtsync_battery_unrestricted")
                                .is_some_and(|v| v == "true")
                        });
                    let _ = window::save_app_settings_bulk(&settings);
                    for (k, v) in &settings {
                        apply_live_setting(&ctx_c, k, v);
                    }
                    if let Some(raw_val) = settings.get("dtsync_battery_unrestricted") {
                        let target_enabled = raw_val == "true";
                        if prev_battery_unrestricted != Some(target_enabled) {
                            sync_battery_unrestricted_if_connected(&ctx_c, target_enabled);
                        }
                    }
                    if let Ok(json) = serde_json::to_string(&window::load_app_settings()) {
                        let _ = ctx_c.proxy.send_event(UserEvent::AppSettings(json));
                    }
                }
                if let Some(teams) = val.get("teams").and_then(|v| {
                    serde_json::from_value::<Vec<window::team::TeamPreset>>(v.clone()).ok()
                }) {
                    let mut merged = window::team::load_teams();
                    for t in teams {
                        if let Some(pos) = merged.iter().position(|x| x.id == t.id) {
                            merged[pos] = t;
                        } else {
                            merged.push(t);
                        }
                    }
                    let _ = window::team::save_all_teams(&merged);
                    if let Ok(json) = serde_json::to_string(&merged) {
                        let _ = ctx_c.proxy.send_event(UserEvent::TeamsList(json));
                    }
                }
                if let Some(presets) = val.get("presets").and_then(|v| v.as_object()) {
                    let map: std::collections::HashMap<String, serde_json::Value> = presets
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    let _ = window::save_all_custom_presets(&map);
                    if let Ok(json) = serde_json::to_string(&window::load_custom_presets()) {
                        let _ = ctx_c.proxy.send_event(UserEvent::CustomPresets(json));
                    }
                }
                if let Some(aliases) = val.get("aliases").and_then(|v| {
                    serde_json::from_value::<std::collections::HashMap<u32, String>>(v.clone()).ok()
                }) {
                    let _ = window::save_all_account_aliases(&aliases);
                    let all_aliases = window::load_account_aliases();
                    let _ = ctx_c.proxy.send_event(UserEvent::AccountAliases(all_aliases));
                }
                if let Some(order) = val
                    .get("order")
                    .and_then(|v| serde_json::from_value::<Vec<u32>>(v.clone()).ok())
                {
                    let _ = window::save_account_order(&order);
                    ctx_c.scrcpy.set_account_order(&order);
                    let _ = ctx_c.proxy.send_event(UserEvent::AccountOrder(order));
                }
                super::emit_capture_status(&ctx_c);
                let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                    "[SUCCESS] Configuration importée depuis {}.",
                    src
                )));
            });
            true
        }
        "open_external_url" => {
            let target_id = msg
                .id
                .as_deref()
                .or(msg.endpoint.as_deref())
                .unwrap_or_default();
            if let Some(url) = resolve_external_url(target_id) {
                crate::capture::open_external_url(url);
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[INFO] Ouverture du lien externe : {}",
                    url
                )));
            } else {
                let _ = ctx.proxy.send_event(UserEvent::Log(format!(
                    "[WARN] Lien externe non autorisé : '{}'",
                    target_id
                )));
            }
            true
        }
        _ => false,
    }
}

/// Resolves allowlisted external link IDs to fixed HTTPS URLs (prevents arbitrary URL/shell injection).
pub fn resolve_external_url(target_id: &str) -> Option<&'static str> {
    match target_id.trim().to_ascii_lowercase().as_str() {
        "paypal_donate" | "donate" => {
            Some("https://www.paypal.com/cgi-bin/webscr?cmd=_xclick&business=seinsi%40live.fr&item_name=Support%20DTSync&currency_code=EUR")
        }
        "github_releases" | "releases" => {
            Some("https://github.com/JstAstranga/DTsync/releases/latest")
        }
        _ => None,
    }
}

fn parse_semver_triple(raw: &str) -> Option<(u32, u32, u32)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

/// Parses a GitHub `/releases/latest` JSON payload and returns update JSON only if strictly newer.
pub fn parse_newer_github_release(json_body: &str, current_version: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(json_body).ok()?;
    if val.get("draft").and_then(|v| v.as_bool()).unwrap_or(false)
        || val.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false)
    {
        return None;
    }
    let tag = val.get("tag_name")?.as_str()?.trim();
    let latest_ver = parse_semver_triple(tag)?;
    let cur_ver = parse_semver_triple(current_version)?;
    if latest_ver <= cur_ver {
        return None;
    }
    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://github.com/JstAstranga/DTsync/"))
        .unwrap_or("https://github.com/JstAstranga/DTsync/releases/latest");
    Some(
        serde_json::json!({
            "version": tag.trim_start_matches(['v', 'V']),
            "url": html_url,
        })
        .to_string(),
    )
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

fn apply_live_setting(ctx: &IpcContext, key: &str, value: &str) {
    match key {
        "dtsync_video_codec" => ctx.scrcpy.set_video_codec(value),
        "dtsync_quality_preset" => ctx.scrcpy.set_preset(parse_quality_preset(value)),
        // Persisted via save_app_setting; Android ADB whitelist is applied on explicit toggle or bulk/import sync
        "dtsync_battery_unrestricted" => {}
        "dtsync_display_mode" => ctx.scrcpy.set_display_preset(parse_display_mode(value)),
        "dtsync_camera_zoom" => ctx.scrcpy.set_camera_zoom(parse_camera_zoom(value)),
        "dtsync_physical_keyboard" => ctx.scrcpy.set_physical_keyboard(value != "false"),
        "dtsync_auto_oauth_routing" => {
            *ctx.scrcpy.auto_oauth_routing.lock().unwrap_or_else(|p| p.into_inner()) = value != "false";
        }
        "dtsync_fps_throttling" | "dtsync_background_throttling" => {
            window::focus::set_background_throttling(value != "false")
        }
        "dtsync_layout_persistence" => window::placement::set_layout_persistence_enabled(value != "false"),
        "dtsync_auto_maximize" => window::placement::set_auto_maximize_enabled(value == "true"),
        "dtsync_audio_focus_mode" => {
            ctx.scrcpy.apply_comfort_setting(key, value);
            window::audio::set_audio_focus_mode(value);
        }
        "dtsync_audio_duck_level" => window::audio::set_audio_duck_level(value),
        "dtsync_win11_colored_borders" => window::focus::set_win11_colored_borders(value != "false"),
        "dtsync_hover_focus" => window::hooks::set_hover_focus_enabled(value == "true"),
        "dtsync_swap_xbuttons" => window::hooks::set_swap_mouse_xbuttons(value == "true"),
        "dtsync_multi_monitor_tiling" => window::tiling::set_multi_monitor_tiling_enabled(value == "true"),
        "dtsync_minimize_to_tray" => window::tray::set_minimize_to_tray_enabled(value == "true"),
        "dtsync_lang" => window::tray::set_tray_lang(value),
        "dtsync_mirror_audio_dup"
        | "dtsync_low_latency_idr"
        | "dtsync_render_driver_d3d11"
        | "dtsync_mirror_crop"
        | "dtsync_mirror_orientation"
        | "dtsync_gamepad_uhid"
        | "dtsync_keep_game_on_close"
        | "dtsync_ime_policy_local" => ctx.scrcpy.apply_comfort_setting(key, value),
        _ => {}
    }
}

fn load_offline_almanax_fallback(
    cache_dir: &std::path::Path,
    target_dates: &[String],
) -> Option<Vec<crate::almanax::AlmanaxDay>> {
    let entries = std::fs::read_dir(cache_dir).ok()?;
    let mut files: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("almanax_") && n.ends_with(".json"))
        })
        .collect();
    // Try newest date caches first
    files.sort();
    files.reverse();

    for path in files {
        if let Ok(raw) = std::fs::read_to_string(&path)
            && let Ok(cached_days) = serde_json::from_str::<Vec<crate::almanax::AlmanaxDay>>(&raw)
            && let Some(reconstructed) =
                crate::almanax::reconstruct_cached_almanax(&cached_days, target_dates)
        {
            return Some(reconstructed);
        }
    }
    None
}

pub fn next_almanax_dates(count: usize) -> Vec<String> {
    let mut d_list = Vec::with_capacity(count);
    let utc_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for i in 0..count as u64 {
        d_list.push(crate::almanax::paris_date_from_unix_utc(utc_secs + i * 86_400));
    }
    d_list
}
