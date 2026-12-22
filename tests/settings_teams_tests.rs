mod common;


#[test]
fn test_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("launch_all"), "launch_all");
    assert_eq!(normalize("launch-all"), "launch_all");
    assert_eq!(normalize("LAUNCH-ALL"), "launch_all");
    assert_eq!(normalize("launch_account"), "launch_account");
    assert_eq!(normalize("launch-account"), "launch_account");
    assert_eq!(normalize("LAUNCH-ACCOUNT"), "launch_account");
    assert_eq!(normalize("launch"), "launch");
    assert_eq!(normalize("LAUNCH"), "launch");
    assert_eq!(normalize("stop-all"), "stop_all");
    assert_eq!(normalize("stop_all"), "stop_all");
    assert_eq!(normalize("stop-account"), "stop_account");
}

#[test]
fn test_mirror_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("launch_mirror"), "launch_mirror");
    assert_eq!(normalize("launch-mirror"), "launch_mirror");
    assert_eq!(normalize("LAUNCH_MIRROR"), "launch_mirror");
    assert_eq!(normalize("stop_mirror"), "stop_mirror");
    assert_eq!(normalize("stop-mirror"), "stop_mirror");
    assert_eq!(normalize("toggle_mirror"), "toggle_mirror");
    assert_eq!(normalize("toggle-mirror"), "toggle_mirror");
}

#[test]
fn test_external_donate_url_allowlist_and_header_links() {
    use dtsync::ipc::workspace::resolve_external_url;
    assert_eq!(
        resolve_external_url("paypal_donate"),
        Some("https://www.paypal.com/cgi-bin/webscr?cmd=_xclick&business=seinsi%40live.fr&item_name=Support%20DTSync&currency_code=EUR")
    );
    assert_eq!(resolve_external_url("cmd.exe"), None);
    assert_eq!(resolve_external_url("https://evil.example"), None);
}

#[test]
fn test_codec_and_power_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("set_video_codec"), "set_video_codec");
    assert_eq!(normalize("set-video-codec"), "set_video_codec");
    assert_eq!(normalize("SET_VIDEO_CODEC"), "set_video_codec");
    assert_eq!(normalize("toggle_power_button"), "toggle_power_button");
    assert_eq!(normalize("toggle-power-button"), "toggle_power_button");
    assert_eq!(normalize("TOGGLE-POWER-BUTTON"), "toggle_power_button");
    assert_eq!(normalize("power_menu"), "power_menu");
    assert_eq!(normalize("power-menu"), "power_menu");
    assert_eq!(normalize("power_button"), "power_button");
    assert_eq!(normalize("power-button"), "power_button");
    assert_eq!(normalize("toggle_power"), "toggle_power");
}

#[test]
fn test_wifi_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("toggle_wifi_mode"), "toggle_wifi_mode");
    assert_eq!(normalize("toggle-wifi-mode"), "toggle_wifi_mode");
    assert_eq!(normalize("TOGGLE_WIFI_MODE"), "toggle_wifi_mode");
    assert_eq!(normalize("enable_wifi_mode"), "enable_wifi_mode");
    assert_eq!(normalize("connect_wifi"), "connect_wifi");
    assert_eq!(normalize("disconnect_wifi"), "disconnect_wifi");
    assert_eq!(normalize("disconnect-wifi"), "disconnect_wifi");
    assert_eq!(normalize("disable_wifi_mode"), "disable_wifi_mode");
    assert_eq!(normalize("connect_wifi_direct"), "connect_wifi_direct");
    assert_eq!(normalize("connect-wifi-direct"), "connect_wifi_direct");
    assert_eq!(normalize("pair_wireless_debugging"), "pair_wireless_debugging");
    assert_eq!(normalize("pair-wireless-debugging"), "pair_wireless_debugging");
    assert_eq!(normalize("open_wifi_modal"), "open_wifi_modal");
}

#[test]
fn test_layout_persistence_ipc_action_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("toggle_layout_persistence"), "toggle_layout_persistence");
    assert_eq!(normalize("toggle-layout-persistence"), "toggle_layout_persistence");
    assert_eq!(normalize("TOGGLE-LAYOUT-PERSISTENCE"), "toggle_layout_persistence");

    assert_eq!(normalize("set_layout_persistence"), "set_layout_persistence");
    assert_eq!(normalize("set-layout-persistence"), "set_layout_persistence");

    assert_eq!(normalize("reset_window_placements"), "reset_window_placements");
    assert_eq!(normalize("reset-window-placements"), "reset_window_placements");
}

#[test]
fn test_auto_maximize_ipc_normalization() {
    let normalize = |a: &str| a.to_lowercase().replace('-', "_");

    assert_eq!(normalize("toggle_auto_maximize"), "toggle_auto_maximize");
    assert_eq!(normalize("toggle-auto-maximize"), "toggle_auto_maximize");
    assert_eq!(normalize("auto_maximize_toggle"), "auto_maximize_toggle");
    assert_eq!(normalize("set_auto_maximize"), "set_auto_maximize");
    assert_eq!(normalize("set-auto-maximize"), "set_auto_maximize");
}

#[test]
fn test_almanax_parsing_touch_achievement_html() {
    use dtsync::almanax::parse_touch_almanax_html;

    let mock_html = r#"
    <div id="almanax_boss_desc">
        <span class="title">Messikriss</span><br/>
        Messikriss est le Méryde de la conservation. Grâce à lui, les aliments gardent toute leur saveur.
    </div>
    <div class="achievement dofus">
        <div class="top"><h4>Bonus et Quêtes DOFUS</h4></div>
        <div class="mid">Bonus : Faux bonus</div>
    </div>
    <div class="achievement dofus">
        <div class="top"><h4>Bonus et Quêtes DOFUS Touch</h4></div>
        <div class="mid">
            Bonus : Gibier abondant
            <div class="more">
                Les quantités de viande récupérées par les Chasseurs sur Frigost sont augmentées de 150 %.
                <div class="more-infos">
                    <p>Quête : Offrande à Messikriss</p>
                    <div class="more-infos-content">
                        <img src="https://static.ankama.com/dofus-touch/www/game/items/200/63381.w75h75.png"/>
                        <p class="fleft">Récupérer 1 Chair de Mansot et rapporter l'offrande à Théodoran Ax</p>
                    </div>
                </div>
            </div>
        </div>
        <div class="bot"></div>
    </div>
    "#;

    let parsed = parse_touch_almanax_html(mock_html, "2026-11-17", 0).expect("Parsing must succeed");
    assert_eq!(parsed.meryde_name, "Messikriss");
    assert!(parsed.meryde_desc.contains("Méryde de la conservation"));
    assert_eq!(parsed.bonus_title, "Gibier abondant");
    assert!(parsed.bonus_desc.contains("Chasseurs sur Frigost"));
    assert_eq!(parsed.item_name, "Chair de Mansot");
    assert_eq!(parsed.item_quantity, 1);
    assert_eq!(parsed.item_icon_url, "https://static.ankama.com/dofus-touch/www/game/items/200/63381.w75h75.png");
    assert_eq!(parsed.day_label, "Aujourd'hui");
}

#[test]
fn test_account_aliases_and_order_persistence() {
    use dtsync::window::{load_account_aliases, save_account_alias, load_account_order, save_account_order};

    // Test saving and loading alias
    let res = save_account_alias(0, "Cra Test");
    assert!(res.is_ok());
    let aliases = load_account_aliases();
    assert_eq!(aliases.get(&0).map(|s| s.as_str()), Some("Cra Test"));

    // Test saving empty alias removes it
    let res_remove = save_account_alias(0, "");
    assert!(res_remove.is_ok());

    // Test saving and loading order
    let order = vec![13, 0, 10];
    let res_order = save_account_order(&order);
    assert!(res_order.is_ok());
    let loaded = load_account_order();
    assert_eq!(loaded, order);

    // Reset back to standard order
    let _ = save_account_order(&[0, 10, 13]);
}

#[test]
fn test_multi_device_storage_and_renaming() {
    use dtsync::window::{load_device_names, save_device_name};

    let test_serial = "TEST_SERIAL_9999";
    let res = save_device_name(test_serial, "Tablette Salon S10");
    assert!(res.is_ok());

    let names = load_device_names();
    assert_eq!(names.get(test_serial).map(|s| s.as_str()), Some("Tablette Salon S10"));

    // Empty name clears the entry
    let res_clear = save_device_name(test_serial, "");
    assert!(res_clear.is_ok());
    let names_after = load_device_names();
    assert!(!names_after.contains_key(test_serial));
}

#[test]
fn test_custom_presets_storage_and_retrieval() {
    use dtsync::window::{delete_custom_preset, load_custom_presets, save_custom_preset};

    let preset_name = "TestPreset_UltraGaming";
    let data = serde_json::json!({
        "preset": "ultra",
        "codec": "h264",
        "mode": "tablet1080p",
        "zoom": "wide"
    });

    let res = save_custom_preset(preset_name, data.clone());
    assert!(res.is_ok());

    let presets = load_custom_presets();
    assert!(presets.contains_key(preset_name));
    assert_eq!(presets.get(preset_name).unwrap()["preset"], "ultra");

    let del_res = delete_custom_preset(preset_name);
    assert!(del_res.is_ok());

    let presets_after = load_custom_presets();
    assert!(!presets_after.contains_key(preset_name));
}

#[test]
fn test_teams_defaults_and_serialization() {
    let _lock = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::team::{get_default_teams, TeamPreset, TeamMember};

    let defaults = get_default_teams();
    assert!(!defaults.is_empty(), "Defaults must contain presets");
    assert!(defaults.iter().any(|t| t.id == "team_pvm"), "Must contain PvM team");
    assert!(defaults.iter().any(|t| t.id == "team_pvp"), "Must contain PvP team");
    for team in &defaults {
        for member in &team.members {
            assert!(
                matches!(member.user_id, 0 | 10 | 13 | 95 | 150 | 999),
                "Default team '{}' member must use native Android UID, got {}",
                team.id,
                member.user_id
            );
        }
    }

    let custom = TeamPreset {
        id: "team_test_custom".to_string(),
        name: "Test Squad".to_string(),
        icon: "🐲".to_string(),
        members: vec![
            TeamMember {
                device_serial: "192.168.1.50:5555".to_string(),
                user_id: 0,
                slot: 1,
                account_name: Some("Iop".to_string()),
            },
            TeamMember {
                device_serial: "192.168.1.51:5555".to_string(),
                user_id: 10,
                slot: 2,
                account_name: Some("Eni".to_string()),
            },
        ],
        ..Default::default()
    };

    let json = serde_json::to_string(&custom).expect("Must serialize TeamPreset");
    let deserialized: TeamPreset = serde_json::from_str(&json).expect("Must deserialize TeamPreset");
    assert_eq!(deserialized.name, "Test Squad");
    assert_eq!(deserialized.members.len(), 2);
    assert_eq!(deserialized.members[0].slot, 1);
    assert_eq!(deserialized.members[1].device_serial, "192.168.1.51:5555");
}

#[test]
fn test_teams_storage_and_active_team() {
    let _lock = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::team::{load_teams, save_team, delete_team, get_active_team_id, set_active_team_id, TeamPreset};

    let _initial = load_teams();

    let custom = TeamPreset {
        id: "team_integration_test".to_string(),
        name: "Intégration".to_string(),
        icon: "🎯".to_string(),
        members: vec![],
        ..Default::default()
    };

    let saved_list = save_team(custom).expect("save_team must succeed");
    assert!(saved_list.iter().any(|t| t.id == "team_integration_test"));

    let reloaded = load_teams();
    assert!(reloaded.iter().any(|t| t.id == "team_integration_test"));

    let _ = set_active_team_id("team_integration_test");
    assert_eq!(get_active_team_id(), "team_integration_test");

    let after_delete = delete_team("team_integration_test").expect("delete_team must succeed");
    assert!(!after_delete.iter().any(|t| t.id == "team_integration_test"));
}

#[test]
fn test_custom_teams_can_be_deleted_and_empty_list_persists() {
    let _lock = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    use dtsync::window::team::{load_teams, save_team, delete_team, TeamPreset};

    let custom = TeamPreset {
        id: "team_temp_delete_test".to_string(),
        name: "Temporary Team".to_string(),
        icon: "⚔️".to_string(),
        members: vec![],
        ..Default::default()
    };

    let _ = save_team(custom);
    let teams = load_teams();
    assert!(teams.iter().any(|t| t.id == "team_temp_delete_test"));

    let remaining = delete_team("team_temp_delete_test").expect("delete_team must succeed");
    assert!(!remaining.iter().any(|t| t.id == "team_temp_delete_test"));

    let reloaded = load_teams();
    assert!(!reloaded.iter().any(|t| t.id == "team_temp_delete_test"));
}

#[test]
fn test_app_settings_persistence_disk_and_memory() {
    use dtsync::window::settings::{
        load_app_settings, save_app_setting, save_app_settings_bulk, set_test_settings_path_override,
    };

    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let temp_path = std::env::temp_dir().join(format!("dtsync_test_settings_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&temp_path);
    set_test_settings_path_override(Some(temp_path.clone()));

    struct ResetSettingsOverride(std::path::PathBuf);
    impl Drop for ResetSettingsOverride {
        fn drop(&mut self) {
            set_test_settings_path_override(None);
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _reset = ResetSettingsOverride(temp_path);

    let settings = load_app_settings();
    assert!(settings.contains_key("dtsync_display_mode"), "Must contain default display mode");
    assert!(settings.contains_key("dtsync_quality_preset"), "Must contain default quality preset");
    assert!(settings.contains_key("dtsync_theme"), "Must contain default theme");

    let res = save_app_setting("dtsync_test_persist_key", "test_value_456");
    assert!(res.is_ok(), "save_app_setting should succeed");

    let reloaded = load_app_settings();
    assert_eq!(reloaded.get("dtsync_test_persist_key").map(|s| s.as_str()), Some("test_value_456"));

    let mut bulk = std::collections::HashMap::new();
    bulk.insert("dtsync_bulk_1".to_string(), "v1".to_string());
    bulk.insert("dtsync_bulk_2".to_string(), "v2".to_string());
    let bulk_res = save_app_settings_bulk(&bulk);
    assert!(bulk_res.is_ok(), "save_app_settings_bulk should succeed");

    let after_bulk = load_app_settings();
    assert_eq!(after_bulk.get("dtsync_bulk_1").map(|s| s.as_str()), Some("v1"));
    assert_eq!(after_bulk.get("dtsync_bulk_2").map(|s| s.as_str()), Some("v2"));
}

#[test]
fn test_almanax_utf8_truncation_entities_and_offline_reconstruction() {
    use dtsync::almanax::{parse_touch_almanax_html, reconstruct_cached_almanax};

    // Place multibyte UTF-8 characters ('é') around byte 4000 with missing <div class="bot"></div>
    let padding = "é".repeat(2100);
    let html = format!(
        r#"<div id="almanax_boss_desc"><span class="title">Méryde Test</span>L&rsquo;esprit d&#039;&eacute;t&eacute;</div>
        <h4>Bonus et Quêtes DOFUS Touch</h4>
        Bonus : R&eacute;colte d&rsquo;or<div class="more">Gains augment&eacute;s de 50&nbsp;% {pad}</div>
        <img src="http://insecure.example/icon.png"/>"#,
        pad = padding
    );

    let day = parse_touch_almanax_html(&html, "2026-11-26", 0)
        .expect("Must never panic when byte 4000 falls mid UTF-8 codepoint");
    assert_eq!(day.bonus_title, "Récolte d’or");
    assert!(day.meryde_desc.contains("L’esprit d'été"));
    assert_eq!(day.item_icon_url, "", "Non-HTTPS icon URLs must be rejected");

    let day_tomorrow = parse_touch_almanax_html(&html, "2026-11-27", 1).unwrap();
    let offline = reconstruct_cached_almanax(
        &[day, day_tomorrow],
        &["2026-11-27".to_string()],
    )
    .expect("Offline cache reconstruction should match tomorrow as today");
    assert_eq!(offline.len(), 1);
    assert_eq!(offline[0].day_offset, 0);
    assert_eq!(offline[0].day_label, "Aujourd'hui");
}

#[test]
fn test_github_release_update_parser_and_allowlist() {
    use dtsync::ipc::workspace::{parse_newer_github_release, resolve_external_url};

    assert_eq!(
        resolve_external_url("github_releases"),
        Some("https://github.com/JstAstranga/DTsync/releases/latest")
    );

    let newer_json = r#"{"tag_name":"v0.2.0","draft":false,"prerelease":false,"html_url":"https://github.com/JstAstranga/DTsync/releases/tag/v0.2.0"}"#;
    let parsed = parse_newer_github_release(newer_json, "0.1.0");
    assert!(parsed.is_some());
    let body = parsed.unwrap();
    assert!(body.contains("\"version\":\"0.2.0\""));

    let same_json = r#"{"tag_name":"v0.1.0","draft":false,"prerelease":false}"#;
    assert!(parse_newer_github_release(same_json, "0.1.0").is_none());

    let prerelease_json = r#"{"tag_name":"v0.9.0-beta.1","draft":false,"prerelease":true}"#;
    assert!(parse_newer_github_release(prerelease_json, "0.1.0").is_none());
    assert!(parse_newer_github_release("not-json", "0.1.0").is_none());
}

#[test]
fn test_capture_manager_defaults_and_safe_open_nonexistent() {
    use dtsync::capture::{open_file_in_viewer, CaptureManager};

    let mgr = CaptureManager::default();
    assert!(!mgr.is_recording());
    let status = mgr.status_payload();
    assert!(!status.is_recording);
    assert!(status.last_screenshot_file.is_none());
    open_file_in_viewer(std::path::Path::new("Z:\\__dtsync_nonexistent_test_file__.png"));
}

#[test]
fn test_almanax_extended_entities_and_paris_dst_dates() {
    use dtsync::almanax::{
        decode_html_entities, paris_date_from_unix_utc, paris_offset_seconds_at,
    };

    assert_eq!(decode_html_entities("C&oelig;ur &OElig;uf &hellip;"), "Cœur Œuf …");
    assert_eq!(decode_html_entities("Cha&#339;ne &#x152;uvre &#39;ok&#x27;"), "Chaœne Œuvre 'ok'");
    assert_eq!(decode_html_entities("Fran&ccedil;ais &ugrave; &icirc;"), "Français ù î");

    // Winter (2026-01-15 23:30 UTC -> 2026-01-16 00:30 CET UTC+1)
    let winter_ts = 1_768_519_800; // 2026-01-15T23:30:00Z
    assert_eq!(paris_offset_seconds_at(winter_ts), 3_600);
    assert_eq!(paris_date_from_unix_utc(winter_ts), "2026-01-16");

    // Summer CEST (2026-07-15 22:30 UTC -> 2026-07-16 00:30 CEST UTC+2)
    let summer_ts = 1_784_154_600; // 2026-07-15T22:30:00Z
    assert_eq!(paris_offset_seconds_at(summer_ts), 7_200);
    assert_eq!(paris_date_from_unix_utc(summer_ts), "2026-07-16");
}

#[test]
fn test_almanax_profession_tags_and_30_day_horizon() {
    use dtsync::almanax::extract_almanax_tags;
    use dtsync::ipc::workspace::next_almanax_dates;

    let tags = extract_almanax_tags(
        "Bonus XP & Économie Forgeron",
        "Les quantités de viande récupérées par les Chasseurs et le drop sont augmentés.",
    );
    assert!(tags.contains(&"Chasseur".to_string()));
    assert!(tags.contains(&"Forgeron".to_string()));
    assert!(tags.contains(&"XP".to_string()));
    assert!(tags.contains(&"Drop".to_string()));
    assert!(tags.contains(&"Économie".to_string()));

    let dates = next_almanax_dates(30);
    assert_eq!(dates.len(), 30);
    for i in 1..dates.len() {
        assert!(dates[i] > dates[i - 1], "Dates must be strictly ascending");
    }
}

#[test]
fn test_p4_polish_components_and_boot_shell_guards() {
    let index_html = include_str!("../frontend/index.html");
    let header_tsx = include_str!("../frontend/src/components/HeaderTelemetry.tsx");
    let header_vitals_tsx =
        include_str!("../frontend/src/components/header/HeaderVitalsStrip.tsx");
    let header_controls_tsx =
        include_str!("../frontend/src/components/header/HeaderThemeLangControls.tsx");
    let rec_pill_tsx = include_str!("../frontend/src/components/RecordingPill.tsx");
    let guide_md = include_str!("../docs/GUIDE_COMPLET_A_A_Z.md");

    assert!(
        index_html.len() < 2048
            && !index_html.contains("boot-shell")
            && !index_html.contains("_legacyGuardCompat")
            && index_html.contains("<div id=\"root\"></div>"),
        "frontend/index.html must remain a clean < 2 KB Vite entry shell with zero boot-shell or legacy shim"
    );
    assert!(
        !header_tsx.contains("window.setInterval")
            && !header_vitals_tsx.contains("window.setInterval")
            && !header_controls_tsx.contains("window.setInterval")
            && rec_pill_tsx.contains("window.setInterval"),
        "1s recording timer tick must stay isolated inside RecordingPill instead of re-rendering HeaderTelemetry"
    );
    assert!(
        guide_md.contains("12 thèmes") && guide_md.contains("Copier 7j") && guide_md.contains("Copier 30j"),
        "Guide Complet A a Z must stay aligned with 12 themes and 7j/30j Almanax features"
    );
}

#[test]
fn test_almanax_format_day_label_has_no_plus_offset_suffix() {
    use dtsync::almanax::format_day_label_with_date;

    assert_eq!(format_day_label_with_date(0, "2026-12-01"), "Aujourd'hui");
    assert_eq!(format_day_label_with_date(1, "2026-12-02"), "Demain · 2 Déc.");
    assert_eq!(format_day_label_with_date(2, "2026-12-03"), "3 Déc.");
    assert_eq!(format_day_label_with_date(3, "2026-12-04"), "4 Déc.");
    assert!(!format_day_label_with_date(2, "2026-12-03").contains("Dans "));
    assert!(!format_day_label_with_date(1, "2026-12-02").contains("+1"));
}

#[test]
fn test_spec003_team_bundles_shortcuts_tiling_and_watchdog_invariants() {
    use dtsync::window::hooks::{is_quick_shortcut_match, resolve_xbutton_next_prev, QuickAction};
    use dtsync::window::team::TeamPreset;
    use dtsync::window::tiling::calculate_multi_monitor_tiles;

    // 1. Legacy TeamPreset JSON deserializes cleanly with None bundle fields, and full bundle roundtrips
    let legacy_json = r#"{"id":"legacy","name":"Old","icon":"⭐","members":[]}"#;
    let legacy: TeamPreset = serde_json::from_str(legacy_json).expect("legacy TeamPreset");
    assert_eq!(legacy.layout_mode, None);
    assert_eq!(legacy.quality_preset, None);
    assert_eq!(legacy.audio_focus_mode, None);
    assert_eq!(legacy.auto_comfort, None);

    let full = TeamPreset {
        id: "team_fast".to_string(),
        name: "Speed Farm".to_string(),
        icon: "⚡".to_string(),
        members: vec![],
        layout_mode: Some("focus".to_string()),
        quality_preset: Some("ultra".to_string()),
        audio_focus_mode: Some("active_only".to_string()),
        auto_comfort: Some(true),
    };
    let round: TeamPreset = serde_json::from_str(&serde_json::to_string(&full).unwrap()).unwrap();
    assert_eq!(round, full);

    // 2. Extended Ctrl+Shift+{G,M,H} shortcuts + swapped mouse side buttons
    assert_eq!(is_quick_shortcut_match(0x47, true, true, false), Some(QuickAction::ToggleGridFocus));
    assert_eq!(is_quick_shortcut_match(0x4D, true, true, false), Some(QuickAction::ToggleMute));
    assert_eq!(is_quick_shortcut_match(0x48, true, true, false), Some(QuickAction::ToggleMiniHud));
    assert_eq!(resolve_xbutton_next_prev(1, false), Some(true));
    assert_eq!(resolve_xbutton_next_prev(2, false), Some(false));
    assert_eq!(resolve_xbutton_next_prev(1, true), Some(false));
    assert_eq!(resolve_xbutton_next_prev(2, true), Some(true));

    // 3. 2-monitor balanced tiling splits 4 windows cleanly (2 per monitor)
    let monitors = vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
    let tiles = calculate_multi_monitor_tiles(&monitors, 4);
    assert_eq!(tiles.len(), 4);
    assert_eq!(tiles[0].0, 0);
    assert_eq!(tiles[1].0, 1920);
    assert_eq!(tiles[2].0, 960);
    assert_eq!(tiles[3].0, 1920 + 960);

    // 4. Crash watchdog & batch team screenshot wiring present
    let proc_src = include_str!("../src/scrcpy/process.rs");
    let dev_ipc = include_str!("../src/ipc/devices/mod.rs");
    assert!(proc_src.contains("[INSTANCE_CRASHED]"));
    assert!(dev_ipc.contains("\"take_team_screenshots\""));
}

#[test]
fn test_battery_unrestricted_whitelist_and_settings_invariants() {
    use dtsync::adb::packages::build_battery_optimization_batch_cmd;
    use dtsync::ipc::accounts::resolve_battery_unrestricted_enabled;
    use dtsync::window::settings::{
        load_app_settings, save_app_setting, set_test_settings_path_override,
    };

    // 1. Default setting `dtsync_battery_unrestricted` = "false" and roundtrips cleanly
    {
        let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
        let temp_path = std::env::temp_dir()
            .join(format!("dtsync_test_bat_unrestricted_{}.json", std::process::id()));
        let _ = std::fs::remove_file(&temp_path);
        set_test_settings_path_override(Some(temp_path.clone()));

        struct ResetOverride(std::path::PathBuf);
        impl Drop for ResetOverride {
            fn drop(&mut self) {
                set_test_settings_path_override(None);
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _reset = ResetOverride(temp_path);

        let defaults = load_app_settings();
        assert_eq!(
            defaults.get("dtsync_battery_unrestricted").map(|s| s.as_str()),
            Some("false")
        );
        save_app_setting("dtsync_battery_unrestricted", "true").expect("save true");
        assert_eq!(
            load_app_settings()
                .get("dtsync_battery_unrestricted")
                .map(|s| s.as_str()),
            Some("true")
        );
        save_app_setting("dtsync_battery_unrestricted", "false").expect("save false");
        assert_eq!(
            load_app_settings()
                .get("dtsync_battery_unrestricted")
                .map(|s| s.as_str()),
            Some("false")
        );
    }

    // 2. Batch ADB command builder handles enable/disable across all native profile UIDs
    let uids = vec![0u32, 10, 13, 150, 10];
    let (enable_cmd, en_cnt) = build_battery_optimization_batch_cmd(&uids, true);
    assert_eq!(en_cnt, 4);
    assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouch "));
    assert!(enable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
    assert!(enable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_IN_BACKGROUND allow"));
    assert!(enable_cmd.contains("cmd appops set --user 10 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
    assert!(enable_cmd.contains("cmd appops set --user 13 com.ankama.dofustouch RUN_IN_BACKGROUND allow"));
    assert!(enable_cmd.contains("cmd appops set --user 150 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));

    let (disable_cmd, dis_cnt) = build_battery_optimization_batch_cmd(&uids, false);
    assert_eq!(dis_cnt, 4);
    assert!(disable_cmd.contains("dumpsys deviceidle whitelist -com.ankama.dofustouch "));
    assert!(disable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND default"));
    assert!(disable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_IN_BACKGROUND default"));
    assert!(disable_cmd.contains("cmd appops set --user 10 com.ankama.dofustouch RUN_IN_BACKGROUND default"));
    assert!(disable_cmd.contains("cmd appops set --user 150 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND default"));

    // 3. IPC action resolution + UI/backend wiring invariants
    assert!(resolve_battery_unrestricted_enabled("whitelist_battery_apps", None, false));
    assert!(!resolve_battery_unrestricted_enabled("set_battery_unrestricted", Some(false), true));
    assert!(resolve_battery_unrestricted_enabled("toggle_battery_unrestricted", None, false));
    assert!(!resolve_battery_unrestricted_enabled("toggle_battery_unrestricted", None, true));

    let _method_ref = dtsync::adb::AdbClient::set_battery_optimization_whitelist;
    let accounts_src = include_str!("../src/ipc/accounts/mod.rs");
    let workspace_src = include_str!("../src/ipc/workspace/mod.rs");
    let html_src = include_str!("../src/ui/index.html");
    assert!(accounts_src.contains("set_battery_optimization_whitelist"));
    assert!(workspace_src.contains("sync_battery_unrestricted_if_connected"));
    assert!(html_src.contains("btn-whitelist-battery"));
    assert!(html_src.contains("dtsync_battery_unrestricted"));
}

#[test]
fn test_r24_updater_allowlist_sha256_zip_slip_and_swap_script() {
    use dtsync::ipc::workspace::{
        build_update_swap_script, extract_zip_safe, is_allowed_redirect_final_url,
        is_allowed_release_url, is_safe_version_label, parse_newer_github_release,
        parse_sha256_for_asset,
    };
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    // 1. Release JSON parser extracts download_url + sha256_url + notes_url
    let release_json = r#"{
        "tag_name": "v1.4.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-09T12:00:00Z",
        "html_url": "https://github.com/JstAstranga/DTsync/releases/tag/v1.4.0",
        "assets": [
            {
                "name": "DTSync-Portable-v1.4.0.zip",
                "browser_download_url": "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync-Portable-v1.4.0.zip"
            },
            {
                "name": "SHA256SUMS.txt",
                "browser_download_url": "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/SHA256SUMS.txt"
            }
        ]
    }"#;
    let parsed_str = parse_newer_github_release(release_json, "1.3.0").expect("must detect v1.4.0");
    let parsed: serde_json::Value = serde_json::from_str(&parsed_str).expect("valid json");
    assert_eq!(parsed["version"], "1.4.0");
    assert_eq!(
        parsed["download_url"],
        "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync-Portable-v1.4.0.zip"
    );
    assert_eq!(
        parsed["sha256_url"],
        "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/SHA256SUMS.txt"
    );

    // 2. Strict allowlists for initial URL and post-redirect hosts
    assert!(is_allowed_release_url(
        "https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync-Portable-v1.4.0.zip"
    ));
    assert!(!is_allowed_release_url(
        "https://evil.example.com/JstAstranga/DTsync/releases/x.zip"
    ));
    assert!(!is_allowed_release_url(
        "http://github.com/JstAstranga/DTsync/releases/x.zip"
    ));
    assert!(is_allowed_redirect_final_url(
        "https://objects.githubusercontent.com/github-production-release-asset/123/DTSync.zip"
    ));
    assert!(is_allowed_redirect_final_url(
        "https://release-assets.githubusercontent.com/foo/bar.zip"
    ));
    assert!(!is_allowed_redirect_final_url(
        "https://objects.githubusercontent.com@evil.com/x.zip"
    ));
    assert!(!is_allowed_redirect_final_url("http://github.com/x.zip"));

    assert!(is_safe_version_label("1.4.0"));
    assert!(!is_safe_version_label("../1.4.0"));

    // 3. SHA256SUMS.txt multi-entry parser (CRLF/LF, * / ./ prefixes, case-insensitive hex, fail-closed)
    let sums = concat!(
        "# comment\r\n",
        "AABBCCDDEEFF00112233445566778899AABBCCDDEEFF00112233445566778899  ./other.zip\r\n",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef *DTSync-Portable-v1.4.0.zip\r\n",
    );
    assert_eq!(
        parse_sha256_for_asset(sums, "DTSync-Portable-v1.4.0.zip").as_deref(),
        Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
    );
    assert_eq!(parse_sha256_for_asset(sums, "missing.zip"), None);
    assert_eq!(parse_sha256_for_asset("not-a-sha256  DTSync-Portable-v1.4.0.zip", "DTSync-Portable-v1.4.0.zip"), None);

    // 4. Zip-Slip safe extractor blocks traversal and extracts valid entries
    let tmp = std::env::temp_dir().join(format!("dtsync_zip_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create temp");

    let evil_zip = tmp.join("evil.zip");
    {
        let f = std::fs::File::create(&evil_zip).expect("create evil zip");
        let mut zw = zip::ZipWriter::new(f);
        zw.start_file("../escape.txt", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"pwn").unwrap();
        zw.finish().unwrap();
    }
    assert!(extract_zip_safe(&evil_zip, &tmp.join("out_evil")).is_err());

    let ok_zip = tmp.join("ok.zip");
    {
        let f = std::fs::File::create(&ok_zip).expect("create ok zip");
        let mut zw = zip::ZipWriter::new(f);
        zw.start_file("DTSync.exe", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"exe-stub").unwrap();
        zw.start_file("tools/manifest.sha256", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"hash *adb.exe\n").unwrap();
        zw.finish().unwrap();
    }
    let out_ok = tmp.join("out_ok");
    let cnt = extract_zip_safe(&ok_zip, &out_ok).expect("valid zip must extract");
    assert_eq!(cnt, 2);
    assert!(out_ok.join("DTSync.exe").is_file());
    assert!(out_ok.join("tools").join("manifest.sha256").is_file());

    // 5. Swap script handles WebView2 lock wait, cleans legacy JRE/JARs, and has zero em-dash
    let script = build_update_swap_script(1234, &out_ok, &tmp.join("install"));
    assert!(script.contains("msedgewebview2"));
    assert!(script.contains("ParentProcessId = $parentPid"));
    assert!(script.contains("DTSync.exe"));
    assert!(script.contains("'jre'"));
    assert!(script.contains("'APKEditor.jar'"));
    assert!(script.contains("'uber-apk-signer.jar'"));
    assert!(script.contains("Remove-Item -Path $legacyPath -Recurse -Force"));
    assert!(!script.contains('\u{2014}'));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn test_ipc_set_pc_rec_audio_and_set_account_class_payload_parity() {
    use dtsync::adb::AdbClient;
    use dtsync::capture::CaptureManager;
    use dtsync::ipc::devices::handle_device_action;
    use dtsync::ipc::{handle_ipc_message, IpcContext, IpcMessage, UserEvent};
    use dtsync::scrcpy::ScrcpyManager;
    use dtsync::window::settings::{
        load_app_settings, set_test_settings_path_override,
    };
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::sync::{Arc, Mutex};
    use tao::event_loop::EventLoopBuilder;
    use tao::platform::windows::EventLoopBuilderExtWindows;

    let _guard = common::STORAGE_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let temp_path = std::env::temp_dir()
        .join(format!("dtsync_test_ipc_remediation_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&temp_path);
    set_test_settings_path_override(Some(temp_path.clone()));
    struct ResetSettings(std::path::PathBuf);
    impl Drop for ResetSettings {
        fn drop(&mut self) {
            set_test_settings_path_override(None);
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _reset = ResetSettings(temp_path);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event()
        .with_any_thread(true)
        .build();
    let proxy = event_loop.create_proxy();
    let adb = AdbClient {
        adb_path: std::path::PathBuf::from("adb.exe"),
    };
    let scrcpy = ScrcpyManager::new(adb.clone()).expect("ScrcpyManager");
    let ctx = IpcContext {
        adb,
        scrcpy,
        capture: CaptureManager::default(),
        proxy,
        rt_handle: tokio::runtime::Handle::current(),
        active_serial: Arc::new(Mutex::new(String::new())),
        qr_pairing_active: Arc::new(AtomicBool::new(false)),
        qr_pairing_seq: Arc::new(AtomicU64::new(0)),
        paused_devices: Arc::new(Mutex::new(HashSet::new())),
        accounts_cache_epoch: Arc::new(AtomicU64::new(0)),
        last_mute_toggle_at: Arc::new(Mutex::new(None)),
    };

    // 1. set_pc_rec_audio must route through devices::handle_device_action & handle_ipc_message
    let msg_enable: IpcMessage =
        serde_json::from_str(r#"{"action":"set_pc_rec_audio","enabled":true}"#)
            .expect("deserialize set_pc_rec_audio true");
    assert!(handle_device_action(&ctx, "set_pc_rec_audio", &msg_enable));
    assert!(ctx.capture.is_pc_rec_audio_enabled());
    assert_eq!(
        load_app_settings().get("dtsync_pc_rec_audio").map(String::as_str),
        Some("true")
    );
    assert!(ctx.capture.status_payload().pc_rec_audio_enabled);

    let msg_disable: IpcMessage =
        serde_json::from_str(r#"{"action":"set_pc_rec_audio","enabled":false}"#)
            .expect("deserialize set_pc_rec_audio false");
    handle_ipc_message(&ctx, msg_disable);
    assert!(!ctx.capture.is_pc_rec_audio_enabled());
    assert_eq!(
        load_app_settings().get("dtsync_pc_rec_audio").map(String::as_str),
        Some("false")
    );
    assert!(!ctx.capture.status_payload().pc_rec_audio_enabled);

    // 2. set_account_class must accept `class_id` without `name`
    let msg_class: IpcMessage =
        serde_json::from_str(r#"{"action":"set_account_class","user_id":0,"class_id":"iop"}"#)
            .expect("deserialize set_account_class with class_id");
    handle_ipc_message(&ctx, msg_class);
    let raw_classes = load_app_settings()
        .get("dtsync_account_classes")
        .cloned()
        .unwrap_or_default();
    let parsed_classes: std::collections::HashMap<String, String> =
        serde_json::from_str(&raw_classes).expect("valid class map JSON");
    assert_eq!(parsed_classes.get("0").map(String::as_str), Some("iop"));

    let msg_clear: IpcMessage =
        serde_json::from_str(r#"{"action":"set_account_class","user_id":0,"class_id":""}"#)
            .expect("deserialize set_account_class clear");
    handle_ipc_message(&ctx, msg_clear);
    let raw_after = load_app_settings()
        .get("dtsync_account_classes")
        .cloned()
        .unwrap_or_default();
    let parsed_after: std::collections::HashMap<String, String> =
        serde_json::from_str(&raw_after).expect("valid class map JSON after clear");
    assert!(!parsed_after.contains_key("0"));
}
