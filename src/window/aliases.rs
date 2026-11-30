use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static CACHED_DEVICE_NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static ALIAS_WRITE_LOCK: Mutex<()> = Mutex::new(());

fn archive_corrupt_file(path: &std::path::Path) {
    let bak = path.with_extension("json.corrupt");
    let _ = fs::rename(path, bak);
}

fn atomic_write_json(path: &std::path::Path, json: &str) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    if fs::rename(&tmp, path).is_err() {
        fs::write(path, json)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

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
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_aliases_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<HashMap<u32, String>>(&content) {
            Ok(mut map) => {
                let before = map.len();
                map.retain(|_, v| !is_legacy_default_account_label(v));
                if map.len() != before
                    && let Ok(cleaned) = serde_json::to_string_pretty(&map)
                {
                    let _ = atomic_write_json(&path, &cleaned);
                }
                return map;
            }
            Err(_) => {
                archive_corrupt_file(&path);
            }
        }
    }
    HashMap::new()
}

pub fn save_account_alias(user_id: u32, alias: &str) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_aliases_path();
    let mut map: HashMap<u32, String> = if path.exists() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|c| serde_json::from_str(&c).ok())
            .unwrap_or_default()
    } else {
        HashMap::new()
    };
    let trimmed = alias.trim();
    if trimmed.is_empty() {
        map.remove(&user_id);
    } else {
        map.insert(user_id, trimmed.to_string());
    }
    let json = serde_json::to_string_pretty(&map)?;
    atomic_write_json(&path, &json)?;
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
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_order_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<Vec<u32>>(&content) {
            Ok(order) if !order.is_empty() => return order,
            Ok(_) => {}
            Err(_) => archive_corrupt_file(&path),
        }
    }
    vec![0, 10, 13]
}

pub fn save_account_order(order: &[u32]) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_order_path();
    let json = serde_json::to_string_pretty(&order)?;
    atomic_write_json(&path, &json)?;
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
    let _write_guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_device_names_path();
    let map = if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<HashMap<String, String>>(&content) {
            Ok(parsed) => parsed,
            Err(_) => {
                archive_corrupt_file(&path);
                HashMap::new()
            }
        }
    } else {
        HashMap::new()
    };
    *CACHED_DEVICE_NAMES.lock().unwrap_or_else(|p| p.into_inner()) = Some(map.clone());
    map
}

pub fn save_device_name(serial: &str, custom_name: &str) -> anyhow::Result<()> {
    let _write_guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_device_names_path();
    let mut map: HashMap<String, String> = {
        let mut guard = CACHED_DEVICE_NAMES.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref cached) = *guard {
            cached.clone()
        } else {
            let loaded = if path.exists() {
                fs::read_to_string(&path)
                    .ok()
                    .and_then(|c| serde_json::from_str(&c).ok())
                    .unwrap_or_default()
            } else {
                HashMap::new()
            };
            *guard = Some(loaded.clone());
            loaded
        }
    };
    let trimmed = custom_name.trim();
    if trimmed.is_empty() {
        map.remove(serial);
    } else {
        map.insert(serial.to_string(), trimmed.to_string());
    }
    let json = serde_json::to_string_pretty(&map)?;
    atomic_write_json(&path, &json)?;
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
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_presets_path();
    if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<HashMap<String, serde_json::Value>>(&content) {
            Ok(presets) => return presets,
            Err(_) => archive_corrupt_file(&path),
        }
    }
    HashMap::new()
}

pub fn save_custom_preset(name: &str, data: serde_json::Value) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_presets_path();
    let mut presets: HashMap<String, serde_json::Value> = if path.exists() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|c| serde_json::from_str(&c).ok())
            .unwrap_or_default()
    } else {
        HashMap::new()
    };
    presets.insert(name.trim().to_string(), data);
    let json = serde_json::to_string_pretty(&presets)?;
    atomic_write_json(&path, &json)?;
    Ok(())
}

pub fn delete_custom_preset(name: &str) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_presets_path();
    let mut presets: HashMap<String, serde_json::Value> = if path.exists() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|c| serde_json::from_str(&c).ok())
            .unwrap_or_default()
    } else {
        HashMap::new()
    };
    presets.remove(name.trim());
    let json = serde_json::to_string_pretty(&presets)?;
    atomic_write_json(&path, &json)?;
    Ok(())
}
