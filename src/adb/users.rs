use serde::{Deserialize, Serialize};

#[allow(dead_code)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AndroidUserAccount {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub is_running: bool,
    pub color_hex: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum AccountDetectionState {
    Ready,          // Profil/Clone présent & Dofus Touch installé -> Vert "Prêt"
    NeedInstall,    // Clone non installé / Profil sans jeu -> Ambre "À cloner (1 clic)"
    MissingClone,   // Clone profile non configuré -> Gris "Non configuré"
    SamsungNoClone, // Samsung One UI natif -> Ambre/Gris
    NotInstalled,   // Dofus Touch non installé sur User 0 -> Rouge
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedAccountStatus {
    pub slot: u8,               // 1 = Principal, 2 = Clone 1, 3 = Clone 2, 4 = Clone 3
    pub user_id: Option<u32>,   // ex: Some(0), Some(2), Some(3), Some(4), Some(999) ou None
    pub display_name: String,   // "Compte 1 (Principal)", "Compte 2 (Clone 1)", "Compte 3 (Clone 2)"
    pub kind_desc: String,      // "User 0 • Profil Maître", etc.
    pub color_hex: String,      // "#00f5d4", "#10b981", "#f59e0b", "#a855f7"
    pub state: AccountDetectionState,
    pub status_badge: String,   // "Prêt", "À cloner", "Non configuré", "Non installé"
    pub can_auto_install: bool,
    pub action_type: String,    // "launch", "clone", "install", "playstore"
    #[serde(default)]
    pub needs_update: bool,
}

#[derive(Clone, Debug)]
pub struct RawParsedUser {
    pub id: u32,
    pub raw_name: String,
    pub flags: u32,
    pub is_running: bool,
}

pub fn parse_raw_users(output: &str) -> Vec<RawParsedUser> {
    let mut users = Vec::new();

    for line in output.lines() {
        let line = line.trim();
        if let Some(start) = line.find("UserInfo{") {
            let rest = &line[start + 9..];
            if let Some(end_rel) = rest.find('}') {
                let inner = &rest[..end_rel];
                let parts: Vec<&str> = inner.split(':').collect();
                if parts.len() >= 3
                    && let Ok(id) = parts[0].parse::<u32>() {
                        let raw_name = parts[1].trim().to_string();
                        // Flags are hex or decimal in parts[2]
                        let flags_str = parts[2].trim().trim_start_matches("0x");
                        let flags = u32::from_str_radix(flags_str, 16)
                            .or_else(|_| parts[2].trim().parse::<u32>())
                            .unwrap_or(0);
                        let is_running = line.contains("running");

                        users.push(RawParsedUser {
                            id,
                            raw_name,
                            flags,
                            is_running,
                        });
                    }
            }
        }
    }

    users
}

#[allow(dead_code)]
pub fn parse_users(output: &str) -> Vec<AndroidUserAccount> {
    let mut users = Vec::new();

    for u in parse_raw_users(output) {
        let (display_name, kind, color) = match u.id {
            0 => ("Principal (User 0)", "Principal", "#00f5d4"), // Cyan
            2 => ("Clone 1 (User 2)", "DTSync Clone 1", "#10b981"),
            3 => ("Clone 2 (User 3)", "DTSync Clone 2", "#f59e0b"),
            4 => ("Clone 3 (User 4)", "DTSync Clone 3", "#a855f7"),
            13 => ("Clone (User 13)", "Dual App", "#f59e0b"), // Ambre
            999 => ("Dual App (User 999)", "Xiaomi Clone", "#f59e0b"), // Xiaomi Dual App
            150 => ("Dossier Sécurisé (User 150)", "Secure Folder", "#8b5cf6"), // Samsung Secure Folder
            10 => ("Secondaire (User 10)", "Work Profile", "#f59e0b"),
            11 | 12 => continue, // Second Space - skip per requirements
            _ if (u.flags & 0x00000400) != 0 || u.raw_name.to_lowercase().contains("space") => continue,
            _ => (u.raw_name.as_str(), "Utilisateur", "#4CC9F0"),
        };

        users.push(AndroidUserAccount {
            id: u.id,
            name: display_name.to_string(),
            kind: kind.to_string(),
            is_running: u.is_running,
            color_hex: color.to_string(),
        });
    }

    if users.is_empty() {
        // Fallback default setup for multi-account display
        users = vec![
            AndroidUserAccount {
                id: 0,
                name: "Compte 1".to_string(),
                kind: "Principal".to_string(),
                is_running: true,
                color_hex: "#00f5d4".to_string(),
            },
            AndroidUserAccount {
                id: 10,
                name: "Compte 2".to_string(),
                kind: "Work Profile".to_string(),
                is_running: true,
                color_hex: "#f59e0b".to_string(),
            },
            AndroidUserAccount {
                id: 13,
                name: "Compte 3".to_string(),
                kind: "Dual App".to_string(),
                is_running: true,
                color_hex: "#f59e0b".to_string(),
            },
        ];
    }

    users
}

/// Intelligently identify and rank the best clone / dual app profile among Android users.
///
/// Priority criteria:
/// 1. True Android attached profiles (FLAG_PROFILE 0x1000) or vendor clone IDs (13 on Samsung, 999 on Xiaomi).
/// 2. Profiles where Dofus Touch is installed and ready.
/// 3. Profiles currently running.
/// 4. Heavy penalties against Full Secondary Users (FLAG_FULL 0x400 / Second Space)
///    which cannot share a display with User 0 and cause grey screen deadlocks.
pub fn identify_clone_user<'a>(
    raw_users: &'a [RawParsedUser],
    secondary_user_id: Option<u32>,
    installed_uids: &[u32],
) -> Option<&'a RawParsedUser> {
    raw_users
        .iter()
        .filter(|u| {
            u.id != 0
                && secondary_user_id.map(|id| id != u.id).unwrap_or(true)
        })
        .max_by_key(|u| {
            let mut score: i32 = 0;

            // True attached profile flag in Android UserManager (0x00001000 = FLAG_PROFILE)
            if (u.flags & 0x00001000) != 0 {
                score += 1000;
            }

            // Vendor standard dual app / clone profile IDs (13 for Samsung One UI, 999 for Xiaomi)
            if u.id == 13 || u.id == 999 {
                score += 800;
            }

            // Name indicators
            let name_lower = u.raw_name.to_lowercase();
            if name_lower.contains("clone")
                || name_lower.contains("dual")
                || name_lower.contains("twin")
                || name_lower.contains("parallel")
            {
                score += 300;
            } else if name_lower.contains("dofus") && (u.flags & 0x00000400) == 0 {
                score += 150;
            }

            // Game installation and running state
            if installed_uids.contains(&u.id) {
                score += 400;
            }
            if u.is_running {
                score += 200;
            }

            // HEAVY PENALTIES FOR SECOND SPACES (FLAG_FULL = 0x00000400)
            // A full user replaces the screen and cannot run as an attached clone
            if (u.flags & 0x00000400) != 0 {
                score -= 3000;
            }
            if name_lower.contains("space") || name_lower.contains("espace") {
                score -= 1500;
            }
            if !u.is_running {
                score -= 500;
            }

            score
        })
        .filter(|u| {
            let name_lower = u.raw_name.to_lowercase();
            // Must have at least one valid profile characteristic or positive score
            (u.flags & 0x00001000) != 0
                || u.id == 13
                || u.id == 999
                || ((u.flags & 0x00000400) == 0 && (name_lower.contains("clone") || name_lower.contains("dual") || name_lower.contains("dofus")))
        })
}

/// Dynamic classifier detecting real account readiness, one-click auto-install viability,
/// and contextual multi-account guidance tailored to the connected device manufacturer.
/// Dynamic classifier detecting real account readiness, one-click auto-install viability,
/// and contextual multi-account guidance tailored to the connected device.
pub fn classify_detected_accounts(
    pm_users_output: &str,
    installed_uids: &[u32],
    manufacturer: &str,
) -> Vec<DetectedAccountStatus> {
    classify_detected_accounts_with_clones(pm_users_output, installed_uids, &[], manufacturer)
}

/// Extended classifier inspecting both Android user profiles and installed DTSync clone packages.
pub fn classify_detected_accounts_with_clones(
    pm_users_output: &str,
    installed_uids: &[u32],
    installed_packages: &[String],
    _manufacturer: &str,
) -> Vec<DetectedAccountStatus> {
    let raw_users = parse_raw_users(pm_users_output);

    // If no real Android users output, return empty so UI doesn't fake ready accounts
    if raw_users.is_empty() {
        return Vec::new();
    }

    let is_main_dofus_installed = installed_uids.contains(&0)
        || installed_packages.iter().any(|p| p == "com.ankama.dofustouch");

    let has_clone_1 = installed_packages.iter().any(|p| p == "com.ankama.dofustouc1" || p == "com.ankama.dofustouch.dtsync1");
    let has_clone_2 = installed_packages.iter().any(|p| p == "com.ankama.dofustouc2" || p == "com.ankama.dofustouch.dtsync2");
    let has_clone_3 = installed_packages.iter().any(|p| p == "com.ankama.dofustouc3" || p == "com.ankama.dofustouch.dtsync3");

    // 1. Check for attached secondary profile (e.g. user 10 or work profile), excluding Xiaomi Second Space (11/12/FLAG_FULL)
    let secondary_user = raw_users.iter().find(|u| {
        let lower = u.raw_name.to_lowercase();
        let is_second_space = lower.contains("space") || lower.contains("espace");
        u.id != 0
            && (u.flags & 0x00000400) == 0
            && !is_second_space
            && ((u.flags & 0x00000020) != 0
                || u.id == 10
                || ((10..=99).contains(&u.id) && u.id != 11 && u.id != 12 && u.id != 13))
    });

    // 2. Identify Clone / Dual App Profile (e.g. User 13 or 999)
    let clone_user = identify_clone_user(&raw_users, secondary_user.map(|i| i.id), installed_uids);

    let mut result = Vec::with_capacity(4);

    // Slot 1: Main profile (User 0)
    if is_main_dofus_installed {
        result.push(DetectedAccountStatus {
            slot: 1,
            user_id: Some(0),
            display_name: "Compte 1".to_string(),
            kind_desc: "Profil principal".to_string(),
            color_hex: "#00f5d4".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
            needs_update: false,
        });
    } else {
        result.push(DetectedAccountStatus {
            slot: 1,
            user_id: Some(0),
            display_name: "Compte 1".to_string(),
            kind_desc: "Dofus Touch non installé".to_string(),
            color_hex: "#00f5d4".to_string(),
            state: AccountDetectionState::NotInstalled,
            status_badge: "Non installé".to_string(),
            can_auto_install: false,
            action_type: "playstore".to_string(),
            needs_update: false,
        });
    }

    // Slot 2: Secondary or Isolated #1
    if has_clone_1 {
        result.push(DetectedAccountStatus {
            slot: 2,
            user_id: Some(2),
            display_name: "Compte 2".to_string(),
            kind_desc: "Application isolée #1".to_string(),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
            needs_update: false,
        });
    } else if let Some(su) = secondary_user && installed_uids.contains(&su.id) {
        result.push(DetectedAccountStatus {
            slot: 2,
            user_id: Some(su.id),
            display_name: "Compte 2".to_string(),
            kind_desc: format!("Profil {}", su.id),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
            needs_update: false,
        });
    } else if let Some(su) = secondary_user {
        result.push(DetectedAccountStatus {
            slot: 2,
            user_id: Some(su.id),
            display_name: "Compte 2".to_string(),
            kind_desc: format!("Profil {}", su.id),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::NeedInstall,
            status_badge: "À activer".to_string(),
            can_auto_install: true,
            action_type: "install".to_string(),
            needs_update: false,
        });
    } else {
        result.push(DetectedAccountStatus {
            slot: 2,
            user_id: Some(2),
            display_name: "Compte 2".to_string(),
            kind_desc: "Emplacement disponible".to_string(),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::NeedInstall,
            status_badge: "À cloner".to_string(),
            can_auto_install: true,
            action_type: "clone".to_string(),
            needs_update: false,
        });
    }

    // Slot 3: Isolated #2 or Dual App profile
    if has_clone_2 {
        result.push(DetectedAccountStatus {
            slot: 3,
            user_id: Some(3),
            display_name: "Compte 3".to_string(),
            kind_desc: "Application isolée #2".to_string(),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
            needs_update: false,
        });
    } else if let Some(cu) = clone_user && installed_uids.contains(&cu.id) {
        result.push(DetectedAccountStatus {
            slot: 3,
            user_id: Some(cu.id),
            display_name: "Compte 3".to_string(),
            kind_desc: format!("Profil {}", cu.id),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
            needs_update: false,
        });
    } else if let Some(cu) = clone_user {
        result.push(DetectedAccountStatus {
            slot: 3,
            user_id: Some(cu.id),
            display_name: "Compte 3".to_string(),
            kind_desc: format!("Profil {}", cu.id),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::NeedInstall,
            status_badge: "À activer".to_string(),
            can_auto_install: true,
            action_type: "install".to_string(),
            needs_update: false,
        });
    } else {
        result.push(DetectedAccountStatus {
            slot: 3,
            user_id: Some(3),
            display_name: "Compte 3".to_string(),
            kind_desc: "Emplacement disponible".to_string(),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::NeedInstall,
            status_badge: "À cloner".to_string(),
            can_auto_install: true,
            action_type: "clone".to_string(),
            needs_update: false,
        });
    }

    // Slot 4: Isolated #3
    if has_clone_3 {
        result.push(DetectedAccountStatus {
            slot: 4,
            user_id: Some(4),
            display_name: "Compte 4".to_string(),
            kind_desc: "Application isolée #3".to_string(),
            color_hex: "#a855f7".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
            needs_update: false,
        });
    } else {
        result.push(DetectedAccountStatus {
            slot: 4,
            user_id: Some(4),
            display_name: "Compte 4".to_string(),
            kind_desc: "Emplacement disponible".to_string(),
            color_hex: "#a855f7".to_string(),
            state: AccountDetectionState::NeedInstall,
            status_badge: "À cloner".to_string(),
            can_auto_install: true,
            action_type: "clone".to_string(),
            needs_update: false,
        });
    }

    result
}
