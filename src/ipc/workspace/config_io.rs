use crate::window;

use super::super::{IpcContext, IpcMessage, UserEvent};

fn truncate_chars(s: &mut String, max_chars: usize) {
    if let Some((idx, _)) = s.char_indices().nth(max_chars) {
        s.truncate(idx);
    }
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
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
            if let Some(mut t) = msg.team.clone() {
                if t.members.iter().any(|m| {
                    let s = m.device_serial.trim();
                    !s.is_empty() && !super::super::is_valid_adb_serial(s)
                }) {
                    let _ = ctx.proxy.send_event(UserEvent::Log(
                        "[WARN] Identifiant d'appareil invalide dans l'équipe ignoré.".into(),
                    ));
                    return true;
                }
                for m in &mut t.members {
                    m.device_serial = m.device_serial.trim().to_string();
                }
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
                    "version": 2,
                    "settings": window::load_app_settings(),
                    "teams": window::team::load_teams(),
                    "presets": window::load_custom_presets(),
                    "aliases": window::load_account_aliases(),
                    "order": window::load_account_order(),
                    "device_names": window::load_device_names(),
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
                const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024;
                if let Ok(meta) = tokio::fs::metadata(&src).await
                    && meta.len() > MAX_IMPORT_BYTES
                {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[ERROR] Fichier de configuration trop volumineux (max 2 Mo).".into(),
                    ));
                    return;
                }
                let Ok(raw) = tokio::fs::read_to_string(&src).await else {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[ERROR] Impossible de lire le fichier de configuration.".into(),
                    ));
                    return;
                };
                if raw.len() > MAX_IMPORT_BYTES as usize {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[ERROR] Fichier de configuration trop volumineux (max 2 Mo).".into(),
                    ));
                    return;
                }
                let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[ERROR] Fichier JSON invalide.".into(),
                    ));
                    return;
                };

                let backup = serde_json::json!({
                    "app": "DTSync",
                    "version": 2,
                    "settings": window::load_app_settings(),
                    "teams": window::team::load_teams(),
                    "presets": window::load_custom_presets(),
                    "aliases": window::load_account_aliases(),
                    "order": window::load_account_order(),
                    "device_names": window::load_device_names(),
                });
                if let Ok(backup_json) = serde_json::to_string_pretty(&backup) {
                    let backup_path = crate::storage::dtsync_config_path("avant-import.json", false);
                    let _ = crate::storage::atomic_write_str(&backup_path, &backup_json);
                }

                if let Some(settings) = val.get("settings").and_then(|v| {
                    serde_json::from_value::<std::collections::HashMap<String, String>>(v.clone())
                        .ok()
                }) {
                    // Reject untrusted keys, UNC/remote capture directories, and avoid silently flipping
                    // persistent Android Doze exemption on external config import.
                    let sanitized = sanitize_settings_map(&settings, true);
                    let _ = window::save_app_settings_bulk(&sanitized);
                    for (k, v) in &sanitized {
                        super::apply_live_setting(&ctx_c, k, v);
                    }
                    if let Ok(json) = serde_json::to_string(&window::load_app_settings()) {
                        let _ = ctx_c.proxy.send_event(UserEvent::AppSettings(json));
                    }
                }
                if let Some(teams) = val.get("teams").and_then(|v| {
                    serde_json::from_value::<Vec<window::team::TeamPreset>>(v.clone()).ok()
                }) {
                    let mut merged = window::team::load_teams();
                    for mut t in teams.into_iter().take(64) {
                        truncate_chars(&mut t.name, 80);
                        t.members.truncate(16);
                        t.members.retain(|m| {
                            m.device_serial.is_empty()
                                || super::super::is_valid_adb_serial(&m.device_serial)
                        });
                        if let Some(pos) = merged.iter().position(|x| x.id == t.id) {
                            merged[pos] = t;
                        } else if merged.len() < 64 {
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
                        .take(64)
                        .filter(|(k, _)| !k.trim().is_empty() && k.len() <= 80)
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
                    let bounded_aliases: std::collections::HashMap<u32, String> = aliases
                        .into_iter()
                        .take(64)
                        .map(|(k, mut v)| {
                            truncate_chars(&mut v, 64);
                            (k, v)
                        })
                        .collect();
                    let _ = window::save_all_account_aliases(&bounded_aliases);
                    let all_aliases = window::load_account_aliases();
                    let _ = ctx_c.proxy.send_event(UserEvent::AccountAliases(all_aliases));
                }
                if let Some(names) = val.get("device_names").and_then(|v| {
                    serde_json::from_value::<std::collections::HashMap<String, String>>(v.clone())
                        .ok()
                }) {
                    let bounded_names: std::collections::HashMap<String, String> = names
                        .into_iter()
                        .take(64)
                        .filter(|(k, _)| !k.trim().is_empty() && k.len() <= 128)
                        .map(|(k, mut v)| {
                            truncate_chars(&mut v, 64);
                            (k, v)
                        })
                        .collect();
                    if let Ok(json) = serde_json::to_string_pretty(&bounded_names) {
                        let path = crate::storage::dtsync_config_path("device_names.json", false);
                        let _ = crate::storage::atomic_write_str(&path, &json);
                    }
                }
                if let Some(order) = val
                    .get("order")
                    .and_then(|v| serde_json::from_value::<Vec<u32>>(v.clone()).ok())
                {
                    let bounded_order: Vec<u32> = order.into_iter().take(32).collect();
                    let _ = window::save_account_order(&bounded_order);
                    ctx_c.scrcpy.set_account_order(&bounded_order);
                    let _ = ctx_c.proxy.send_event(UserEvent::AccountOrder(bounded_order));
                }
                super::super::emit_capture_status(&ctx_c);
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

    let mut download_url: Option<String> = None;
    let mut sha256_url: Option<String> = None;
    if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let dl = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if !super::updater::is_allowed_release_url(dl) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if download_url.is_none() && lower.ends_with(".zip") {
                download_url = Some(dl.to_string());
            } else if sha256_url.is_none()
                && (lower == "sha256sums.txt" || lower.ends_with(".sha256"))
            {
                sha256_url = Some(dl.to_string());
            }
        }
    }

    let mut obj = serde_json::Map::new();
    obj.insert(
        "version".to_string(),
        serde_json::Value::String(tag.trim_start_matches(['v', 'V']).to_string()),
    );
    obj.insert(
        "url".to_string(),
        serde_json::Value::String(html_url.to_string()),
    );
    obj.insert(
        "notes_url".to_string(),
        serde_json::Value::String(html_url.to_string()),
    );
    if let Some(dl) = download_url {
        obj.insert("download_url".to_string(), serde_json::Value::String(dl));
    }
    if let Some(s_url) = sha256_url {
        obj.insert("sha256_url".to_string(), serde_json::Value::String(s_url));
    }
    if let Some(pub_at) = val.get("published_at").and_then(|v| v.as_str()) {
        obj.insert(
            "published_at".to_string(),
            serde_json::Value::String(pub_at.to_string()),
        );
    }
    Some(serde_json::Value::Object(obj).to_string())
}

pub fn is_safe_setting_key(key: &str) -> bool {
    let k = key.trim();
    !k.is_empty()
        && k.len() <= 80
        && k.starts_with("dtsync_")
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub fn is_safe_local_capture_dir(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        return false; // Reject UNC/SMB remote paths (prevents NTLM leak)
    }
    let path = std::path::Path::new(trimmed);
    if !path.is_absolute() {
        return false;
    }
    for comp in path.components() {
        if matches!(comp, std::path::Component::ParentDir) {
            return false;
        }
    }
    true
}

pub fn sanitize_settings_map(
    raw: &std::collections::HashMap<String, String>,
    is_external_import: bool,
) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for (k, v) in raw {
        if !is_safe_setting_key(k) || v.len() > 16_384 {
            continue;
        }
        if k == "dtsync_capture_dir"
            && (is_external_import || !is_safe_local_capture_dir(v))
        {
            continue;
        }
        if is_external_import && k == "dtsync_battery_unrestricted" {
            continue;
        }
        let clean_v = if k == "dtsync_battery_unrestricted" {
            if v == "true" { "true".to_string() } else { "false".to_string() }
        } else {
            v.clone()
        };
        out.insert(k.clone(), clean_v);
    }
    out
}
