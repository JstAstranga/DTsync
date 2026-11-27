use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static CACHED_DEVICE_NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub fn get_aliases_path() -> PathBuf {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = fs::create_dir_all(&dir);
        dir.join("account_aliases.json")
    } else {
        let tools_dir = PathBuf::from("tools");
        if tools_dir.exists() {
            tools_dir.join("account_aliases.json")
        } else {
            PathBuf::from("account_aliases.json")
        }
    }
}

fn is_legacy_default_account_label(name: &str) -> bool {
    matches!(
        name.trim(),
        "Compte 1 (Principal)"
            | "Compte 2 (Secondaire)"
            | "Compte 3 (Clone)"
            | "Compte 4 (Clone 3)"
            | "Principal (User 0)"
            | "Secondaire (User 10)"
            | "Clone (User 13)"
    )
}

pub fn load_account_aliases() -> HashMap<u32, String> {
    let path = get_aliases_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && let Ok(mut map) = serde_json::from_str::<HashMap<u32, String>>(&content)
    {
        let before = map.len();
        map.retain(|_, v| !is_legacy_default_account_label(v));
        if map.len() != before
            && let Ok(cleaned) = serde_json::to_string_pretty(&map)
        {
            let _ = fs::write(&path, cleaned);
        }
        return map;
    }
    HashMap::new()
}

pub fn save_account_alias(user_id: u32, alias: &str) -> anyhow::Result<()> {
    let mut map = load_account_aliases();
    let trimmed = alias.trim();
    if trimmed.is_empty() {
        map.remove(&user_id);
    } else {
        map.insert(user_id, trimmed.to_string());
    }
    let path = get_aliases_path();
    let json = serde_json::to_string_pretty(&map)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn get_order_path() -> PathBuf {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = fs::create_dir_all(&dir);
        dir.join("account_order.json")
    } else {
        let tools_dir = PathBuf::from("tools");
        if tools_dir.exists() {
            tools_dir.join("account_order.json")
        } else {
            PathBuf::from("account_order.json")
        }
    }
}

pub fn load_account_order() -> Vec<u32> {
    let path = get_order_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && let Ok(order) = serde_json::from_str::<Vec<u32>>(&content)
        && !order.is_empty()
    {
        return order;
    }
    vec![0, 10, 13]
}

pub fn save_account_order(order: &[u32]) -> anyhow::Result<()> {
    let path = get_order_path();
    let json = serde_json::to_string_pretty(&order)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn get_device_names_path() -> PathBuf {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = fs::create_dir_all(&dir);
        dir.join("device_names.json")
    } else {
        PathBuf::from("device_names.json")
    }
}

pub fn invalidate_device_names_cache() {
    *CACHED_DEVICE_NAMES.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

pub fn load_device_names() -> HashMap<String, String> {
    {
        let guard = CACHED_DEVICE_NAMES.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref map) = *guard {
            return map.clone();
        }
    }
    let path = get_device_names_path();
    let map = if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && let Ok(parsed) = serde_json::from_str::<HashMap<String, String>>(&content)
    {
        parsed
    } else {
        HashMap::new()
    };
    *CACHED_DEVICE_NAMES.lock().unwrap_or_else(|p| p.into_inner()) = Some(map.clone());
    map
}

pub fn save_device_name(serial: &str, custom_name: &str) -> anyhow::Result<()> {
    let mut map = load_device_names();
    let trimmed = custom_name.trim();
    if trimmed.is_empty() {
        map.remove(serial);
    } else {
        map.insert(serial.to_string(), trimmed.to_string());
    }
    let path = get_device_names_path();
    let json = serde_json::to_string_pretty(&map)?;
    fs::write(path, json)?;
    *CACHED_DEVICE_NAMES.lock().unwrap_or_else(|p| p.into_inner()) = Some(map);
    Ok(())
}

pub fn get_presets_path() -> PathBuf {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = fs::create_dir_all(&dir);
        dir.join("custom_presets.json")
    } else {
        PathBuf::from("custom_presets.json")
    }
}

pub fn load_custom_presets() -> HashMap<String, serde_json::Value> {
    let path = get_presets_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && let Ok(presets) = serde_json::from_str::<HashMap<String, serde_json::Value>>(&content)
    {
        return presets;
    }
    HashMap::new()
}

pub fn save_custom_preset(name: &str, data: serde_json::Value) -> anyhow::Result<()> {
    let mut presets = load_custom_presets();
    presets.insert(name.trim().to_string(), data);
    let path = get_presets_path();
    let json = serde_json::to_string_pretty(&presets)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn delete_custom_preset(name: &str) -> anyhow::Result<()> {
    let mut presets = load_custom_presets();
    presets.remove(name.trim());
    let path = get_presets_path();
    let json = serde_json::to_string_pretty(&presets)?;
    fs::write(path, json)?;
    Ok(())
}
