use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityPreset {
    Ultra,        // 120 FPS / 8M - Pour écrans 120Hz/144Hz & tablettes haut de gamme
    Performance,  // 60 FPS / 6M  - Standard compétitif optimal
    Balanced,     // 45 FPS / 4M  - Équilibré ressources
    Eco,          // 30 FPS / 3M  - Économie maximale
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayModePreset {
    Tablet2K,     // 2560x1440/320 - Ultra HD 2K QHD Netteté Cristalline (Tab S10+ & écrans haute résolution)
    Tablet1080p,  // 1920x1080/240 - Optimal pour tablettes (16:9 Plein Écran sans bordures)
    Tablet4_3,    // 1728x1080/240 - Format 16:10 calibré : déclenche les vraies bordures noires internes de Dofus Touch
    Phone900p,    // 1600x900/200  - Optimal pour smartphones / résolutions standards
    Phone720p,    // 1280x720/160  - Éco-ressources & petites résolutions
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraZoomMode {
    WideBlackBars, // Vue Éloignée & Dézoomée (16:9, 160 DPI - personnages éloignés, plein écran sans bordures noires latérales !)
    Normal,        // Vue Normale Équilibrée (16:9, 240 DPI - distance standard)
    Close,         // Vue Rapprochée / Gros Plan (16:9, 300 DPI - personnages agrandis)
}

pub fn extract_fps_value(line: &str) -> Option<String> {
    if let Some(pos) = line.find("fps=") {
        let rem = &line[pos + 4..];
        let val: String = rem.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if !val.is_empty() {
            return Some(val);
        }
    }
    if let Some(pos) = line.find(" fps") {
        let before = &line[..pos];
        let val: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if !val.is_empty() {
            return Some(val);
        }
    }
    None
}

pub fn bitrate_mbps_for(preset: QualityPreset, display_preset: DisplayModePreset) -> &'static str {
    match (preset, display_preset) {
        (QualityPreset::Ultra, DisplayModePreset::Tablet2K) => "16",
        (QualityPreset::Performance, DisplayModePreset::Tablet2K) => "12",
        (QualityPreset::Balanced, DisplayModePreset::Tablet2K) => "8",
        (QualityPreset::Eco, DisplayModePreset::Tablet2K) => "6",
        (QualityPreset::Ultra, _) => "8",
        (QualityPreset::Performance, _) => "6",
        (QualityPreset::Balanced, _) => "4",
        (QualityPreset::Eco, _) => "3",
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_instance_args(
    serial: &str,
    user_id: u32,
    account_name: &str,
    preset: QualityPreset,
    video_codec: &str,
    display_preset: DisplayModePreset,
    camera_zoom: CameraZoomMode,
    physical_keyboard: bool,
) -> Vec<String> {
    build_instance_args_with_slot(
        serial,
        user_id,
        account_name,
        preset,
        video_codec,
        display_preset,
        camera_zoom,
        physical_keyboard,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_instance_args_with_slot(
    serial: &str,
    user_id: u32,
    account_name: &str,
    preset: QualityPreset,
    video_codec: &str,
    display_preset: DisplayModePreset,
    camera_zoom: CameraZoomMode,
    physical_keyboard: bool,
    slot_override: Option<u8>,
) -> Vec<String> {
    build_instance_args_with_slot_and_port(
        serial,
        user_id,
        account_name,
        preset,
        video_codec,
        display_preset,
        camera_zoom,
        physical_keyboard,
        slot_override,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_instance_args_with_slot_and_port(
    serial: &str,
    user_id: u32,
    account_name: &str,
    preset: QualityPreset,
    video_codec: &str,
    display_preset: DisplayModePreset,
    camera_zoom: CameraZoomMode,
    physical_keyboard: bool,
    slot_override: Option<u8>,
    port_override: Option<u16>,
) -> Vec<String> {
    let slot = slot_override.unwrap_or(match user_id { 0 | 1 => 1, 2 => 2, 3 => 3, 4 => 4, 10 => 2, 13 | 999 => 3, s => s as u8 });
    let window_title = format!("DTSync - {} (F{})", account_name, slot);

    let (fps_arg, bitrate_arg) = match (preset, display_preset) {
        (QualityPreset::Ultra, DisplayModePreset::Tablet2K) => ("--max-fps=120", "--video-bit-rate=16M"),
        (QualityPreset::Performance, DisplayModePreset::Tablet2K) => ("--max-fps=60", "--video-bit-rate=12M"),
        (QualityPreset::Balanced, DisplayModePreset::Tablet2K) => ("--max-fps=45", "--video-bit-rate=8M"),
        (QualityPreset::Eco, DisplayModePreset::Tablet2K) => ("--max-fps=30", "--video-bit-rate=6M"),
        (QualityPreset::Ultra, _) => ("--max-fps=120", "--video-bit-rate=8M"),
        (QualityPreset::Performance, _) => ("--max-fps=60", "--video-bit-rate=6M"),
        (QualityPreset::Balanced, _) => ("--max-fps=45", "--video-bit-rate=4M"),
        (QualityPreset::Eco, _) => ("--max-fps=30", "--video-bit-rate=3M"),
    };

    let codec_arg = format!("--video-codec={}", video_codec);

    let (display_arg, def_w_arg, def_h_arg) = match (display_preset, camera_zoom) {
        (DisplayModePreset::Tablet2K, CameraZoomMode::WideBlackBars) => {
            ("--new-display=2960x1848/260", "--window-width=1600", "--window-height=1000")
        }
        (DisplayModePreset::Tablet2K, CameraZoomMode::Normal) => {
            ("--new-display=2960x1848/340", "--window-width=1600", "--window-height=1000")
        }
        (DisplayModePreset::Tablet2K, CameraZoomMode::Close) => {
            ("--new-display=2960x1848/420", "--window-width=1600", "--window-height=1000")
        }
        (DisplayModePreset::Tablet4_3, CameraZoomMode::WideBlackBars) => {
            // 16:10 ratio (1728/1080 = 1.60) at low DPI: panoramique avec bordures noires internes Dofus Touch
            ("--new-display=1728x1080/180", "--window-width=1600", "--window-height=1000")
        }
        (DisplayModePreset::Tablet4_3, CameraZoomMode::Normal) => {
            // 16:10 ratio (1728/1080 = 1.60) calibré: déclenche les bordures noires internes du jeu
            ("--new-display=1728x1080/240", "--window-width=1600", "--window-height=1000")
        }
        (DisplayModePreset::Tablet4_3, CameraZoomMode::Close) => {
            // 16:10 ratio zoomé: gros plan avec bordures noires internes
            ("--new-display=1728x1080/300", "--window-width=1600", "--window-height=1000")
        }
        (DisplayModePreset::Tablet1080p, CameraZoomMode::WideBlackBars) => {
            ("--new-display=1920x1080/200", "--window-width=1600", "--window-height=900")
        }
        (DisplayModePreset::Phone900p, CameraZoomMode::WideBlackBars) => {
            ("--new-display=1600x900/160", "--window-width=1600", "--window-height=900")
        }
        (DisplayModePreset::Phone720p, CameraZoomMode::WideBlackBars) => {
            ("--new-display=1280x720/128", "--window-width=1280", "--window-height=720")
        }
        (DisplayModePreset::Tablet1080p, CameraZoomMode::Normal) => {
            ("--new-display=1920x1080/240", "--window-width=1600", "--window-height=900")
        }
        (DisplayModePreset::Phone900p, CameraZoomMode::Normal) => {
            ("--new-display=1600x900/200", "--window-width=1600", "--window-height=900")
        }
        (DisplayModePreset::Phone720p, CameraZoomMode::Normal) => {
            ("--new-display=1280x720/160", "--window-width=1280", "--window-height=720")
        }
        (DisplayModePreset::Tablet1080p, CameraZoomMode::Close) => {
            ("--new-display=1920x1080/300", "--window-width=1600", "--window-height=900")
        }
        (DisplayModePreset::Phone900p, CameraZoomMode::Close) => {
            ("--new-display=1600x900/260", "--window-width=1600", "--window-height=900")
        }
        (DisplayModePreset::Phone720p, CameraZoomMode::Close) => {
            ("--new-display=1280x720/210", "--window-width=1280", "--window-height=720")
        }
    };

    let mut args = Vec::new();
    if !serial.is_empty() {
        args.push(format!("--serial={}", serial));
    }
    args.push(format!("--window-title={}", window_title));
    args.push(fps_arg.to_string());
    args.push(bitrate_arg.to_string());
    args.push(codec_arg);
    args.push("--no-audio".to_string());
    args.push("--keep-active".to_string());
    let keyboard_arg = if physical_keyboard { "--keyboard=uhid" } else { "--keyboard=sdk" };
    args.push(keyboard_arg.to_string());
    if physical_keyboard {
        args.push("--display-ime-policy=local".to_string());
    }
    args.push("--mouse=sdk".to_string());
    args.push("--mouse-bind=b---:bhsn".to_string());
    args.push("--no-mouse-hover".to_string());
    args.push("--legacy-paste".to_string());
    args.push("--print-fps".to_string());
    args.push(display_arg.to_string());
    args.push("--no-vd-system-decorations".to_string());

    // Dedicated deterministic port per user/device to prevent ADB forward collisions
    let port = port_override.unwrap_or_else(|| match user_id {
        0 | 1 => 27183,
        2 => 27184,
        3 => 27185,
        4 => 27186,
        10 => 27184,
        13 | 999 => 27185,
        150 => 27186,
        other => 27187 + (other % 5) as u16,
    });
    args.push(format!("--port={}", port));

    // Window Layout Persistence: check if persistence is enabled and a saved placement exists
    let saved_placement = if crate::window::placement::is_layout_persistence_enabled() {
        crate::window::placement::get_placement_for_user(user_id)
            .or_else(|| crate::window::placement::get_placement_for_account(account_name))
    } else {
        None
    };

    if let Some(p) = saved_placement {
        if !p.is_maximized {
            args.push(format!("--window-x={}", p.x));
            args.push(format!("--window-y={}", p.y));
            args.push(format!("--window-width={}", p.width));
            args.push(format!("--window-height={}", p.height));
        } else {
            args.push(def_w_arg.to_string());
            args.push(def_h_arg.to_string());
        }
    } else {
        args.push(def_w_arg.to_string());
        args.push(def_h_arg.to_string());
    }

    args
}

pub fn build_mirror_args(
    serial: &str,
    preset: QualityPreset,
    video_codec: &str,
    display_preset: DisplayModePreset,
    physical_keyboard: bool,
    is_locked: bool,
) -> Vec<String> {
    let dev_label = if serial.is_empty() { "Tablette".to_string() } else { serial.to_string() };
    let window_title = format!("DTSync - Miroir ({})", dev_label);

    let fps_arg = match preset {
        QualityPreset::Ultra => "--max-fps=120",
        QualityPreset::Performance => "--max-fps=60",
        QualityPreset::Balanced => "--max-fps=45",
        QualityPreset::Eco => "--max-fps=30",
    };

    let bitrate_arg = if display_preset == DisplayModePreset::Tablet2K || preset == QualityPreset::Ultra {
        "--video-bit-rate=12M"
    } else {
        match preset {
            QualityPreset::Ultra => "--video-bit-rate=12M",
            QualityPreset::Performance => "--video-bit-rate=8M",
            QualityPreset::Balanced => "--video-bit-rate=6M",
            QualityPreset::Eco => "--video-bit-rate=4M",
        }
    };

    let (max_size_arg, def_w_arg, def_h_arg) = match display_preset {
        DisplayModePreset::Tablet2K => (Some("--max-size=2960"), "--window-width=1600", "--window-height=1000"),
        DisplayModePreset::Tablet1080p => (Some("--max-size=1920"), "--window-width=1600", "--window-height=900"),
        DisplayModePreset::Tablet4_3 => (Some("--max-size=1728"), "--window-width=1600", "--window-height=1000"),
        DisplayModePreset::Phone900p => (Some("--max-size=1600"), "--window-width=1600", "--window-height=900"),
        DisplayModePreset::Phone720p => (Some("--max-size=1280"), "--window-width=1280", "--window-height=720"),
    };

    let codec_arg = format!("--video-codec={}", video_codec);

    let mut args = Vec::new();
    if !serial.is_empty() {
        args.push(format!("--serial={}", serial));
    }
    args.push("--display-id=0".to_string());
    args.push(format!("--window-title={}", window_title));
    if !is_locked {
        args.push("--turn-screen-off".to_string());
    }
    if let Some(ms) = max_size_arg {
        args.push(ms.to_string());
    }
    args.push(def_w_arg.to_string());
    args.push(def_h_arg.to_string());
    args.push(codec_arg);
    args.push(fps_arg.to_string());
    args.push(bitrate_arg.to_string());
    let keyboard_arg = if physical_keyboard { "--keyboard=uhid" } else { "--keyboard=sdk" };
    args.push(keyboard_arg.to_string());
    args.push("--mouse=sdk".to_string());
    args.push("--mouse-bind=b---:bhsn".to_string());
    args.push("--no-mouse-hover".to_string());
    args.push("--legacy-paste".to_string());
    args.push("--no-audio".to_string());
    args.push("--print-fps".to_string());
    args.push("--port=27196:27220".to_string());

    args
}

pub fn build_screen_off_args(serial: &str) -> Vec<String> {
    build_screen_off_args_with_port(serial, 27197)
}

pub fn build_screen_off_args_with_port(serial: &str, port: u16) -> Vec<String> {
    let mut args = Vec::new();
    if !serial.is_empty() {
        args.push(format!("--serial={}", serial));
    }
    args.push("--display-id=0".to_string());
    args.push("--no-video".to_string());
    args.push("--no-audio".to_string());
    args.push("--no-window".to_string());
    args.push("--turn-screen-off".to_string());
    args.push(format!("--port={}", port));
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_fps_from_scrcpy_fps_suffix() {
        assert_eq!(extract_fps_value("[server] INFO: 59.8 fps"), Some("59.8".to_string()));
        assert_eq!(extract_fps_value("60 fps"), Some("60".to_string()));
    }

    #[test]
    fn test_extract_fps_from_scrcpy_fps_equals_prefix() {
        assert_eq!(extract_fps_value("fps=59.4 (dropped=0)"), Some("59.4".to_string()));
        assert_eq!(extract_fps_value("stats: fps=60"), Some("60".to_string()));
    }

    #[test]
    fn test_extract_fps_returns_none_for_non_fps_lines() {
        assert_eq!(extract_fps_value("[server] INFO: Device connected"), None);
        assert_eq!(extract_fps_value("Playing game at high speed"), None);
    }
}
