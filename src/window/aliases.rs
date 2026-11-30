use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static CACHED_DEVICE_NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static CACHED_ALIASES: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);
static CACHED_ORDER: Mutex<Option<Vec<u32>>> = Mutex::new(None);
static CACHED_PRESETS: Mutex<Option<HashMap<String, serde_json::Value>>> = Mutex::new(None);
static ALIAS_WRITE_LOCK: Mutex<()> = Mutex::new(());

fn archive_corrupt_file(path: &std::path::Path) {
    crate::storage::archive_corrupt_file(path);
}

fn atomic_write_json(path: &std::path::Path, json: &str) -> anyhow::Result<()> {
    crate::storage::atomic_write_str(path, json)?;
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
    {
        let guard = CACHED_ALIASES.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref map) = *guard {
            return map.clone();
        }
    }
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut cache = CACHED_ALIASES.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref map) = *cache {
        return map.clone();
    }
    let path = get_aliases_path();
    let map = if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<HashMap<u32, String>>(&content) {
            Ok(mut m) => {
                let before = m.len();
                m.retain(|_, v| !is_legacy_default_account_label(v));
                if m.len() != before
                    && let Ok(cleaned) = serde_json::to_string_pretty(&m)
                {
                    let _ = atomic_write_json(&path, &cleaned);
                }
                m
            }
            Err(_) => {
                archive_corrupt_file(&path);
                HashMap::new()
            }
        }
    } else {
        HashMap::new()
    };
    *cache = Some(map.clone());
    map
}

pub fn save_account_alias(user_id: u32, alias: &str) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_aliases_path();
    let mut map: HashMap<u32, String> = {
        let cached = CACHED_ALIASES.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref m) = *cached {
            m.clone()
        } else if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|c| serde_json::from_str(&c).ok())
                .unwrap_or_default()
        } else {
            HashMap::new()
        }
    };
    let trimmed = alias.trim();
    if trimmed.is_empty() {
        map.remove(&user_id);
    } else {
        map.insert(user_id, trimmed.to_string());
    }
    let json = serde_json::to_string_pretty(&map)?;
    atomic_write_json(&path, &json)?;
    *CACHED_ALIASES.lock().unwrap_or_else(|p| p.into_inner()) = Some(map);
    Ok(())
}

pub fn save_all_account_aliases(aliases: &HashMap<u32, String>) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_aliases_path();
    let mut map: HashMap<u32, String> = {
        let cached = CACHED_ALIASES.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref m) = *cached {
            m.clone()
        } else if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|c| serde_json::from_str(&c).ok())
                .unwrap_or_default()
        } else {
            HashMap::new()
        }
    };
    for (&uid, alias) in aliases {
        let trimmed = alias.trim();
        if trimmed.is_empty() {
            map.remove(&uid);
        } else {
            map.insert(uid, trimmed.to_string());
        }
    }
    let json = serde_json::to_string_pretty(&map)?;
    atomic_write_json(&path, &json)?;
    *CACHED_ALIASES.lock().unwrap_or_else(|p| p.into_inner()) = Some(map);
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
    {
        let guard = CACHED_ORDER.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref order) = *guard {
            return order.clone();
        }
    }
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut cache = CACHED_ORDER.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref order) = *cache {
        return order.clone();
    }
    let path = get_order_path();
    let order = if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<Vec<u32>>(&content) {
            Ok(ord) if !ord.is_empty() => ord,
            Ok(_) => vec![0, 10, 13],
            Err(_) => {
                archive_corrupt_file(&path);
                vec![0, 10, 13]
            }
        }
    } else {
        vec![0, 10, 13]
    };
    *cache = Some(order.clone());
    order
}

pub fn save_account_order(order: &[u32]) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_order_path();
    let json = serde_json::to_string_pretty(&order)?;
    atomic_write_json(&path, &json)?;
    *CACHED_ORDER.lock().unwrap_or_else(|p| p.into_inner()) = Some(order.to_vec());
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
    {
        let guard = CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref presets) = *guard {
            return presets.clone();
        }
    }
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut cache = CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref presets) = *cache {
        return presets.clone();
    }
    let path = get_presets_path();
    let presets = if path.exists()
        && let Ok(content) = fs::read_to_string(&path)
    {
        match serde_json::from_str::<HashMap<String, serde_json::Value>>(&content) {
            Ok(parsed) => parsed,
            Err(_) => {
                archive_corrupt_file(&path);
                HashMap::new()
            }
        }
    } else {
        HashMap::new()
    };
    *cache = Some(presets.clone());
    presets
}

pub fn save_custom_preset(name: &str, data: serde_json::Value) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_presets_path();
    let mut presets: HashMap<String, serde_json::Value> = {
        let cached = CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref p) = *cached {
            p.clone()
        } else if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|c| serde_json::from_str(&c).ok())
                .unwrap_or_default()
        } else {
            HashMap::new()
        }
    };
    presets.insert(name.trim().to_string(), data);
    let json = serde_json::to_string_pretty(&presets)?;
    atomic_write_json(&path, &json)?;
    *CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner()) = Some(presets);
    Ok(())
}

pub fn save_all_custom_presets(updates: &HashMap<String, serde_json::Value>) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_presets_path();
    let mut presets: HashMap<String, serde_json::Value> = {
        let cached = CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref p) = *cached {
            p.clone()
        } else if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|c| serde_json::from_str(&c).ok())
                .unwrap_or_default()
        } else {
            HashMap::new()
        }
    };
    for (k, v) in updates {
        presets.insert(k.trim().to_string(), v.clone());
    }
    let json = serde_json::to_string_pretty(&presets)?;
    atomic_write_json(&path, &json)?;
    *CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner()) = Some(presets);
    Ok(())
}

pub fn delete_custom_preset(name: &str) -> anyhow::Result<()> {
    let _guard = ALIAS_WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = get_presets_path();
    let mut presets: HashMap<String, serde_json::Value> = {
        let cached = CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref p) = *cached {
            p.clone()
        } else if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|c| serde_json::from_str(&c).ok())
                .unwrap_or_default()
        } else {
            HashMap::new()
        }
    };
    presets.remove(name.trim());
    let json = serde_json::to_string_pretty(&presets)?;
    atomic_write_json(&path, &json)?;
    *CACHED_PRESETS.lock().unwrap_or_else(|p| p.into_inner()) = Some(presets);
    Ok(())
}
