use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static TEAM_WRITE_LOCK: Mutex<()> = Mutex::new(());
static CACHED_TEAMS: Mutex<Option<Vec<TeamPreset>>> = Mutex::new(None);
static CACHED_ACTIVE_TEAM: Mutex<Option<String>> = Mutex::new(None);

fn atomic_write_team_file(path: &std::path::Path, content: &str) -> Result<()> {
    crate::storage::atomic_write_str(path, content)?;
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TeamMember {
    pub device_serial: String,
    pub user_id: u32,
    pub slot: u8,
    #[serde(default)]
    pub account_name: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TeamPreset {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub members: Vec<TeamMember>,
    #[serde(default)]
    pub layout_mode: Option<String>,
    #[serde(default)]
    pub quality_preset: Option<String>,
    #[serde(default)]
    pub audio_focus_mode: Option<String>,
    #[serde(default)]
    pub auto_comfort: Option<bool>,
}

pub fn get_teams_path() -> PathBuf {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = fs::create_dir_all(&dir);
        dir.join("teams.json")
    } else {
        let tools_dir = PathBuf::from("tools");
        if tools_dir.exists() {
            tools_dir.join("teams.json")
        } else {
            PathBuf::from("teams.json")
        }
    }
}

pub fn get_active_team_path() -> PathBuf {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = fs::create_dir_all(&dir);
        dir.join("active_team.txt")
    } else {
        PathBuf::from("active_team.txt")
    }
}

pub fn get_default_teams() -> Vec<TeamPreset> {
    vec![
        TeamPreset {
            id: "team_pvm".to_string(),
            name: "PvM Principal".to_string(),
            icon: "⭐".to_string(),
            members: vec![
                TeamMember {
                    device_serial: String::new(),
                    user_id: 0,
                    slot: 1,
                    account_name: Some("Principal".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 2,
                    slot: 2,
                    account_name: Some("Clone 1".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 3,
                    slot: 3,
                    account_name: Some("Clone 2".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 4,
                    slot: 4,
                    account_name: Some("Clone 3".to_string()),
                },
            ],
            layout_mode: None,
            quality_preset: None,
            audio_focus_mode: None,
            auto_comfort: None,
        },
        TeamPreset {
            id: "team_pvp".to_string(),
            name: "Duo PvP".to_string(),
            icon: "⚔️".to_string(),
            members: vec![
                TeamMember {
                    device_serial: String::new(),
                    user_id: 0,
                    slot: 1,
                    account_name: Some("Principal".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 2,
                    slot: 2,
                    account_name: Some("Clone 1".to_string()),
                },
            ],
            layout_mode: None,
            quality_preset: None,
            audio_focus_mode: None,
            auto_comfort: None,
        },
        TeamPreset {
            id: "team_drop".to_string(),
            name: "Team Drop".to_string(),
            icon: "🌾".to_string(),
            members: vec![
                TeamMember {
                    device_serial: String::new(),
                    user_id: 0,
                    slot: 1,
                    account_name: Some("Principal".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 2,
                    slot: 2,
                    account_name: Some("Clone 1".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 3,
                    slot: 3,
                    account_name: Some("Clone 2".to_string()),
                },
                TeamMember {
                    device_serial: String::new(),
                    user_id: 4,
                    slot: 4,
                    account_name: Some("Clone 3".to_string()),
                },
            ],
            layout_mode: None,
            quality_preset: None,
            audio_focus_mode: None,
            auto_comfort: None,
        },
    ]
}

pub fn load_teams() -> Vec<TeamPreset> {
    {
        let cached = CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref teams) = *cached {
            return teams.clone();
        }
    }
    let _guard = TEAM_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut cache = CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref teams) = *cache {
        return teams.clone();
    }
    let path = get_teams_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<Vec<TeamPreset>>(&content) {
            Ok(teams) => {
                *cache = Some(teams.clone());
                return teams;
            }
            Err(_) => {
                crate::storage::archive_corrupt_file(&path);
            }
        }
    }
    let defaults = get_default_teams();
    if let Ok(json) = serde_json::to_string_pretty(&defaults) {
        let _ = atomic_write_team_file(&path, &json);
    }
    *cache = Some(defaults.clone());
    defaults
}

pub fn save_all_teams(teams: &[TeamPreset]) -> Result<()> {
    let _guard = TEAM_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_teams_path();
    let json = serde_json::to_string_pretty(teams)?;
    atomic_write_team_file(&path, &json)?;
    *CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner()) = Some(teams.to_vec());
    Ok(())
}

pub fn save_team(preset: TeamPreset) -> Result<Vec<TeamPreset>> {
    let _guard = TEAM_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_teams_path();
    let mut teams = {
        let cached = CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref t) = *cached {
            t.clone()
        } else if path.exists()
            && let Ok(content) = fs::read_to_string(&path)
            && let Ok(parsed) = serde_json::from_str::<Vec<TeamPreset>>(&content)
        {
            parsed
        } else {
            get_default_teams()
        }
    };
    if let Some(pos) = teams.iter().position(|t| t.id == preset.id) {
        teams[pos] = preset;
    } else {
        teams.push(preset);
    }
    let json = serde_json::to_string_pretty(&teams)?;
    atomic_write_team_file(&path, &json)?;
    *CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner()) = Some(teams.clone());
    Ok(teams)
}

pub fn delete_team(id: &str) -> Result<Vec<TeamPreset>> {
    let _guard = TEAM_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_teams_path();
    let mut teams = {
        let cached = CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref t) = *cached {
            t.clone()
        } else if path.exists()
            && let Ok(content) = fs::read_to_string(&path)
            && let Ok(parsed) = serde_json::from_str::<Vec<TeamPreset>>(&content)
        {
            parsed
        } else {
            get_default_teams()
        }
    };
    teams.retain(|t| t.id != id);
    let json = serde_json::to_string_pretty(&teams)?;
    atomic_write_team_file(&path, &json)?;
    *CACHED_TEAMS.lock().unwrap_or_else(|p| p.into_inner()) = Some(teams.clone());

    let cur_active = {
        let cached = CACHED_ACTIVE_TEAM.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref a) = *cached {
            a.clone()
        } else {
            let active_path = get_active_team_path();
            if active_path.exists()
                && let Ok(c) = fs::read_to_string(&active_path)
                && !c.trim().is_empty()
            {
                c.trim().to_string()
            } else {
                "all".to_string()
            }
        }
    };
    if cur_active == id {
        let next_id = teams.first().map(|t| t.id.as_str()).unwrap_or("all");
        let active_path = get_active_team_path();
        let trimmed_next = next_id.trim().to_string();
        if atomic_write_team_file(&active_path, &trimmed_next).is_ok() {
            *CACHED_ACTIVE_TEAM.lock().unwrap_or_else(|p| p.into_inner()) = Some(trimmed_next);
        }
    }
    Ok(teams)
}

pub fn get_active_team_id() -> String {
    {
        let cached = CACHED_ACTIVE_TEAM.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref a) = *cached {
            return a.clone();
        }
    }
    let _guard = TEAM_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut cache = CACHED_ACTIVE_TEAM.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref a) = *cache {
        return a.clone();
    }
    let path = get_active_team_path();
    let id = if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && !content.trim().is_empty()
    {
        content.trim().to_string()
    } else {
        "all".to_string()
    };
    *cache = Some(id.clone());
    id
}

pub fn set_active_team_id(id: &str) -> Result<()> {
    let _guard = TEAM_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_active_team_path();
    let trimmed = id.trim().to_string();
    atomic_write_team_file(&path, &trimmed)?;
    *CACHED_ACTIVE_TEAM.lock().unwrap_or_else(|p| p.into_inner()) = Some(trimmed);
    Ok(())
}
