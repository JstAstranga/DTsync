use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TeamMember {
    pub device_serial: String,
    pub user_id: u32,
    pub slot: u8,
    #[serde(default)]
    pub account_name: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TeamPreset {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub members: Vec<TeamMember>,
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
        },
    ]
}

pub fn load_teams() -> Vec<TeamPreset> {
    let path = get_teams_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && let Ok(teams) = serde_json::from_str::<Vec<TeamPreset>>(&content) {
            return teams;
    }
    let defaults = get_default_teams();
    let _ = save_all_teams(&defaults);
    defaults
}

pub fn save_all_teams(teams: &[TeamPreset]) -> Result<()> {
    let path = get_teams_path();
    let json = serde_json::to_string_pretty(teams)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn save_team(preset: TeamPreset) -> Result<Vec<TeamPreset>> {
    let mut teams = load_teams();
    if let Some(pos) = teams.iter().position(|t| t.id == preset.id) {
        teams[pos] = preset;
    } else {
        teams.push(preset);
    }
    save_all_teams(&teams)?;
    Ok(teams)
}

pub fn delete_team(id: &str) -> Result<Vec<TeamPreset>> {
    let mut teams = load_teams();
    teams.retain(|t| t.id != id);
    save_all_teams(&teams)?;
    if get_active_team_id() == id {
        let next_id = teams.first().map(|t| t.id.as_str()).unwrap_or("all");
        let _ = set_active_team_id(next_id);
    }
    Ok(teams)
}

pub fn get_active_team_id() -> String {
    let path = get_active_team_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        let trimmed = content.trim().to_string();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    "all".to_string()
}

pub fn set_active_team_id(id: &str) -> Result<()> {
    let path = get_active_team_path();
    fs::write(path, id.trim())?;
    Ok(())
}
