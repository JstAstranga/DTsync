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
    Ready,          // Profil présent & DOFUS Touch installé -> Vert "Prêt"
    NeedInstall,    // Profil natif détecté mais jeu absent -> Ambre "À activer"
    ProfileMissing, // Profil Android natif non configuré -> Gris "Non configuré"
    NotInstalled,   // DOFUS Touch officiel absent sur User 0 -> Rouge "Non installé"
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedAccountStatus {
    pub slot: u8,             // 1 = Principal, 2 = Island/Pro, 3 = Dual App/Clone intégré, 4 = Dossier Sécurisé
    pub user_id: Option<u32>, // ex: Some(0), Some(10), Some(13), Some(95), Some(150), Some(999) ou None
    pub display_name: String, // "Compte 1", "Compte 2", "Compte 3", "Compte 4"
    pub profile_name: String, // "Principal", "Island / Profil Pro", "Clone intégré / Dual App", "Dossier Sécurisé"
    pub kind_desc: String,    // Description détaillée du profil natif
    pub color_hex: String,    // "#00f5d4", "#10b981", "#f59e0b", "#a855f7"
    pub state: AccountDetectionState,
    pub status_badge: String, // "Prêt", "À activer", "Non configuré", "Non installé"
    pub can_auto_install: bool,
    pub action_type: String,  // "launch", "install", "playstore", "guide_island", "guide_dual", "guide_secure"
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
                    && let Ok(id) = parts[0].parse::<u32>()
                {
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

fn is_excluded_full_or_guest_user(u: &RawParsedUser) -> bool {
    if u.id == 0 {
        return false;
    }
    if (u.flags & 0x0000_0400) != 0 {
        return true;
    }
    let lower = u.raw_name.to_lowercase();
    lower.contains("second")
        || lower.contains("space")
        || lower.contains("espace")
        || lower.contains("guest")
        || lower.contains("invité")
        || lower.contains("invite")
}

fn is_secure_folder_user(u: &RawParsedUser) -> bool {
    if u.id == 150 {
        return true;
    }
    let lower = u.raw_name.to_lowercase();
    lower.contains("secure folder")
        || lower.contains("dossier sécurisé")
        || lower.contains("dossier securise")
        || lower.contains("knox")
}

fn is_secondary_work_user(u: &RawParsedUser, secure_folder_id: Option<u32>) -> bool {
    if u.id == 0
        || secure_folder_id == Some(u.id)
        || matches!(u.id, 13 | 95 | 999)
    {
        return false;
    }
    (u.flags & 0x0000_0020) != 0
        || u.id == 10
        || ((10..=99).contains(&u.id) && !matches!(u.id, 11 | 12 | 13 | 95))
}

fn is_native_dual_app_user(
    u: &RawParsedUser,
    secondary_id: Option<u32>,
    secure_folder_id: Option<u32>,
) -> bool {
    if u.id == 0
        || secondary_id == Some(u.id)
        || secure_folder_id == Some(u.id)
    {
        return false;
    }
    matches!(u.id, 13 | 95 | 999) || (u.flags & 0x0000_1000) != 0
}

#[allow(dead_code)]
pub fn parse_users(output: &str) -> Vec<AndroidUserAccount> {
    let mut users = Vec::new();

    for u in parse_raw_users(output) {
        if is_excluded_full_or_guest_user(&u) {
            continue;
        }
        let (display_name, kind, color) = match u.id {
            0 => ("Principal (User 0)", "Principal", "#00f5d4"),
            10 => ("Island / Profil Pro (User 10)", "Work Profile", "#10b981"),
            13 => ("Dual App (User 13)", "Dual App", "#f59e0b"),
            95 => ("Dual Messenger (User 95)", "Dual App", "#f59e0b"),
            999 => ("Dual App (User 999)", "Xiaomi Clone", "#f59e0b"),
            150 => ("Dossier Sécurisé (User 150)", "Secure Folder", "#a855f7"),
            11 | 12 => continue,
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
                color_hex: "#10b981".to_string(),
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

/// Canonical classifier detecting native Android multi-profile readiness (Main User 0,
/// Island / Work Profile, Native Dual App / Clone Profile, and Samsung Secure Folder User 150)
/// while excluding Full Secondary Users / Second Space (`FLAG_FULL = 0x400`) and Guest users.
pub fn classify_detected_accounts(
    pm_users_output: &str,
    installed_uids: &[u32],
    manufacturer: &str,
) -> Vec<DetectedAccountStatus> {
    let raw_users = parse_raw_users(pm_users_output);

    if raw_users.is_empty() && installed_uids.is_empty() {
        return Vec::new();
    }

    let eligible_profiles: Vec<&RawParsedUser> = raw_users
        .iter()
        .filter(|u| u.id != 0 && !is_excluded_full_or_guest_user(u))
        .collect();

    // 1. Samsung Secure Folder / Knox (User 150 or Secure Folder / Knox name)
    let secure_folder_user = eligible_profiles
        .iter()
        .copied()
        .filter(|u| is_secure_folder_user(u))
        .max_by_key(|u| {
            (
                installed_uids.contains(&u.id) as u8,
                u.is_running as u8,
                (u.id == 150) as u8,
            )
        });
    let secure_folder_id = secure_folder_user.map(|u| u.id);

    // 2. Island / Work Profile (attached managed profile, excluding Secure Folder and Dual App IDs)
    let secondary_user = eligible_profiles
        .iter()
        .copied()
        .filter(|u| is_secondary_work_user(u, secure_folder_id))
        .max_by_key(|u| {
            (
                installed_uids.contains(&u.id) as u8,
                u.is_running as u8,
                (u.id == 10) as u8,
                ((u.flags & 0x0000_0020) != 0) as u8,
            )
        });
    let secondary_id = secondary_user.map(|u| u.id);

    // 3. Native Android Dual App / Clone App (13 / 95 / 999 / FLAG_PROFILE 0x1000)
    let clone_user = eligible_profiles
        .iter()
        .copied()
        .filter(|u| is_native_dual_app_user(u, secondary_id, secure_folder_id))
        .max_by_key(|u| {
            (
                installed_uids.contains(&u.id) as u8,
                u.is_running as u8,
                matches!(u.id, 13 | 95 | 999) as u8,
                ((u.flags & 0x0000_1000) != 0) as u8,
            )
        });

    let is_samsung = manufacturer.to_ascii_lowercase().contains("samsung");
    let mut result = Vec::with_capacity(4);

    // Slot 1: Principal (User 0)
    if installed_uids.contains(&0) {
        result.push(DetectedAccountStatus {
            slot: 1,
            user_id: Some(0),
            display_name: "Compte 1".to_string(),
            profile_name: "Principal".to_string(),
            kind_desc: "Profil Principal · APK officiel".to_string(),
            color_hex: "#00f5d4".to_string(),
            state: AccountDetectionState::Ready,
            status_badge: "Prêt".to_string(),
            can_auto_install: false,
            action_type: "launch".to_string(),
        });
    } else {
        result.push(DetectedAccountStatus {
            slot: 1,
            user_id: Some(0),
            display_name: "Compte 1".to_string(),
            profile_name: "Principal".to_string(),
            kind_desc: "Jeu officiel non installé".to_string(),
            color_hex: "#00f5d4".to_string(),
            state: AccountDetectionState::NotInstalled,
            status_badge: "Non installé".to_string(),
            can_auto_install: false,
            action_type: "playstore".to_string(),
        });
    }

    // Slot 2: Island / Profil Pro
    if let Some(su) = secondary_user {
        if installed_uids.contains(&su.id) {
            result.push(DetectedAccountStatus {
                slot: 2,
                user_id: Some(su.id),
                display_name: "Compte 2".to_string(),
                profile_name: "Island / Profil Pro".to_string(),
                kind_desc: format!("Island / Profil Pro (ID {})", su.id),
                color_hex: "#10b981".to_string(),
                state: AccountDetectionState::Ready,
                status_badge: "Prêt".to_string(),
                can_auto_install: false,
                action_type: "launch".to_string(),
            });
        } else {
            result.push(DetectedAccountStatus {
                slot: 2,
                user_id: Some(su.id),
                display_name: "Compte 2".to_string(),
                profile_name: "Island / Profil Pro".to_string(),
                kind_desc: format!("Island / Profil Pro détecté (ID {})", su.id),
                color_hex: "#10b981".to_string(),
                state: AccountDetectionState::NeedInstall,
                status_badge: "À activer".to_string(),
                can_auto_install: true,
                action_type: "install".to_string(),
            });
        }
    } else {
        result.push(DetectedAccountStatus {
            slot: 2,
            user_id: None,
            display_name: "Compte 2".to_string(),
            profile_name: "Island / Profil Pro".to_string(),
            kind_desc: "Island / Profil Pro non configuré".to_string(),
            color_hex: "#10b981".to_string(),
            state: AccountDetectionState::ProfileMissing,
            status_badge: "Non configuré".to_string(),
            can_auto_install: false,
            action_type: "guide_island".to_string(),
        });
    }

    // Slot 3: Clone intégré / Dual App Android
    if let Some(cu) = clone_user {
        if installed_uids.contains(&cu.id) {
            result.push(DetectedAccountStatus {
                slot: 3,
                user_id: Some(cu.id),
                display_name: "Compte 3".to_string(),
                profile_name: "Clone intégré / Dual App".to_string(),
                kind_desc: format!("Clone intégré / Dual App (ID {})", cu.id),
                color_hex: "#f59e0b".to_string(),
                state: AccountDetectionState::Ready,
                status_badge: "Prêt".to_string(),
                can_auto_install: false,
                action_type: "launch".to_string(),
            });
        } else {
            result.push(DetectedAccountStatus {
                slot: 3,
                user_id: Some(cu.id),
                display_name: "Compte 3".to_string(),
                profile_name: "Clone intégré / Dual App".to_string(),
                kind_desc: format!("Clone intégré détecté (ID {})", cu.id),
                color_hex: "#f59e0b".to_string(),
                state: AccountDetectionState::NeedInstall,
                status_badge: "À activer".to_string(),
                can_auto_install: true,
                action_type: "install".to_string(),
            });
        }
    } else {
        result.push(DetectedAccountStatus {
            slot: 3,
            user_id: None,
            display_name: "Compte 3".to_string(),
            profile_name: "Clone intégré / Dual App".to_string(),
            kind_desc: "Clone intégré / Dual App non configuré".to_string(),
            color_hex: "#f59e0b".to_string(),
            state: AccountDetectionState::ProfileMissing,
            status_badge: "Non configuré".to_string(),
            can_auto_install: false,
            action_type: "guide_dual".to_string(),
        });
    }

    // Slot 4: Dossier Sécurisé Samsung (emit if Secure Folder detected OR manufacturer is Samsung)
    if let Some(sf) = secure_folder_user {
        if installed_uids.contains(&sf.id) {
            let kind_desc = if sf.is_running {
                format!("Dossier Sécurisé Samsung (ID {})", sf.id)
            } else {
                format!(
                    "Dossier Sécurisé (ID {} · Déverrouiller sur l'appareil)",
                    sf.id
                )
            };
            result.push(DetectedAccountStatus {
                slot: 4,
                user_id: Some(sf.id),
                display_name: "Compte 4".to_string(),
                profile_name: "Dossier Sécurisé".to_string(),
                kind_desc,
                color_hex: "#a855f7".to_string(),
                state: AccountDetectionState::Ready,
                status_badge: "Prêt".to_string(),
                can_auto_install: false,
                action_type: "launch".to_string(),
            });
        } else {
            result.push(DetectedAccountStatus {
                slot: 4,
                user_id: Some(sf.id),
                display_name: "Compte 4".to_string(),
                profile_name: "Dossier Sécurisé".to_string(),
                kind_desc: format!("Dossier Sécurisé détecté (ID {})", sf.id),
                color_hex: "#a855f7".to_string(),
                state: AccountDetectionState::NeedInstall,
                status_badge: "À activer".to_string(),
                can_auto_install: true,
                action_type: "install".to_string(),
            });
        }
    } else if is_samsung {
        result.push(DetectedAccountStatus {
            slot: 4,
            user_id: None,
            display_name: "Compte 4".to_string(),
            profile_name: "Dossier Sécurisé".to_string(),
            kind_desc: "Dossier Sécurisé Samsung non configuré".to_string(),
            color_hex: "#a855f7".to_string(),
            state: AccountDetectionState::ProfileMissing,
            status_badge: "Non configuré".to_string(),
            can_auto_install: false,
            action_type: "guide_secure".to_string(),
        });
    }

    result
}
