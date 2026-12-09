use serde::{Deserialize, Serialize};
use std::sync::Mutex;

use super::lan_scan::is_valid_ipv4;

static SAVED_DEVICES_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedDevice {
    pub id: String,
    pub name: String,
    pub model: String,
    pub ip: String,
    pub port: u16,
    pub connection_type: String,
    pub last_seen: u64,
    #[serde(default)]
    pub auto_connect: bool,
    #[serde(default)]
    pub hw_serial: String,
}

fn is_generic_device_label(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("android")
        || trimmed.eq_ignore_ascii_case("tablette android")
        || trimmed.eq_ignore_ascii_case("tablette wi-fi")
        || trimmed.eq_ignore_ascii_case("appareil android")
}

fn is_real_hw_serial(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && !t.contains(':') && !t.contains("_adb-tls-connect") && !is_valid_ipv4(t)
}

fn is_same_saved_device(a: &SavedDevice, b: &SavedDevice) -> bool {
    if is_real_hw_serial(&a.hw_serial) && is_real_hw_serial(&b.hw_serial) {
        return a.hw_serial == b.hw_serial;
    }
    if (!a.ip.is_empty() && a.ip == b.ip) || a.id == b.id {
        return true;
    }
    if !is_generic_device_label(&a.model)
        && !is_generic_device_label(&b.model)
        && a.model.eq_ignore_ascii_case(&b.model)
        && (is_generic_device_label(&a.name)
            || is_generic_device_label(&b.name)
            || a.name.eq_ignore_ascii_case(&b.name))
    {
        return true;
    }
    false
}

fn merge_saved_device(existing: &mut SavedDevice, dev: SavedDevice) {
    if !is_real_hw_serial(&existing.hw_serial) {
        existing.hw_serial.clear();
    }

    let ip_changed = !dev.ip.is_empty() && dev.ip != existing.ip;
    let is_newer = dev.last_seen >= existing.last_seen || existing.ip.is_empty();

    if ip_changed && is_newer {
        existing.ip = dev.ip.clone();
        existing.port = if dev.port != 0 { dev.port } else { 5555 };
        existing.id = format!("{}:{}", existing.ip, existing.port);
    } else if is_newer && dev.port != 0 {
        existing.port = dev.port;
        if !existing.ip.is_empty() {
            existing.id = format!("{}:{}", existing.ip, existing.port);
        }
    } else if existing.port == 0 {
        existing.port = if dev.port != 0 { dev.port } else { 5555 };
        if !existing.ip.is_empty() {
            existing.id = format!("{}:{}", existing.ip, existing.port);
        }
    }

    if is_real_hw_serial(&dev.hw_serial) && !is_real_hw_serial(&existing.hw_serial) {
        existing.hw_serial = dev.hw_serial;
    }
    if (!is_generic_device_label(&dev.name) && dev.name != existing.name)
        || (is_generic_device_label(&existing.name) && !dev.name.trim().is_empty())
    {
        existing.name = dev.name;
    }
    if (!is_generic_device_label(&dev.model) && dev.model != existing.model)
        || (is_generic_device_label(&existing.model) && !dev.model.trim().is_empty())
    {
        existing.model = dev.model;
    }
    if !dev.connection_type.is_empty() {
        existing.connection_type = dev.connection_type;
    }
    if dev.auto_connect {
        existing.auto_connect = true;
    }
    if dev.last_seen > existing.last_seen {
        existing.last_seen = dev.last_seen;
    }
}

pub fn deduplicate_saved_devices(devices: Vec<SavedDevice>) -> (Vec<SavedDevice>, bool) {
    let mut deduped: Vec<SavedDevice> = Vec::new();
    let mut needed_dedup = false;
    for dev in devices {
        if let Some(existing) = deduped.iter_mut().find(|d| is_same_saved_device(d, &dev)) {
            needed_dedup = true;
            merge_saved_device(existing, dev);
        } else {
            deduped.push(dev);
        }
    }
    (deduped, needed_dedup)
}

pub fn get_saved_devices_file_path() -> Option<std::path::PathBuf> {
    Some(crate::storage::dtsync_config_path("saved_devices.json", false))
}

pub fn load_saved_devices() -> Vec<SavedDevice> {
    let _guard = SAVED_DEVICES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    load_saved_devices_unlocked()
}

fn load_saved_devices_unlocked() -> Vec<SavedDevice> {
    let mut devices = Vec::new();
    let mut file_existed = false;
    if let Some(p) = get_saved_devices_file_path()
        && p.exists()
    {
        file_existed = true;
        if let Ok(content) = std::fs::read_to_string(&p) {
            match serde_json::from_str::<Vec<SavedDevice>>(&content) {
                Ok(loaded) => devices = loaded,
                Err(_) if !content.trim().is_empty() => {
                    crate::storage::archive_corrupt_file(&p);
                }
                Err(_) => {}
            }
        }
    }

    // Auto-migration & enrichissement automatique UNIQUEMENT lors du tout premier démarrage
    // quand saved_devices.json n'existait pas encore sur le disque.
    if !file_existed {
        let mut modified = false;
        let dev_names_path = crate::storage::dtsync_config_path("device_names.json", false);
        if let Ok(content) = std::fs::read_to_string(&dev_names_path)
            && let Ok(map) = serde_json::from_str::<std::collections::HashMap<String, String>>(&content)
        {
            for (serial, custom_name) in &map {
                if serial.contains('.') && serial.contains(':') {
                    let parts: Vec<&str> = serial.split(':').collect();
                    let ip = parts[0].trim().to_string();
                    let port: u16 = if parts.len() > 1 {
                        parts[1].trim().parse().unwrap_or(5555)
                    } else {
                        5555
                    };
                    if is_valid_ipv4(&ip)
                        && !devices
                            .iter()
                            .any(|d| d.id == *serial || (d.ip == ip && d.port == port))
                    {
                        devices.push(SavedDevice {
                            id: serial.clone(),
                            name: custom_name.clone(),
                            model: custom_name.clone(),
                            ip,
                            port,
                            connection_type: "Wi-Fi".to_string(),
                            last_seen: 0,
                            auto_connect: false,
                            hw_serial: String::new(),
                        });
                        modified = true;
                    }
                }
            }
        }

        if devices.is_empty()
            && let Some(last_ip_str) = load_last_wifi_ip()
        {
            let parts: Vec<&str> = last_ip_str.split(':').collect();
            let ip = parts[0].trim().to_string();
            let port: u16 = if parts.len() > 1 {
                parts[1].trim().parse().unwrap_or(5555)
            } else {
                5555
            };
            if is_valid_ipv4(&ip) {
                let id = format!("{}:{}", ip, port);
                devices.push(SavedDevice {
                    id,
                    name: "Tablette Wi-Fi".to_string(),
                    model: "Tablette Android".to_string(),
                    ip,
                    port,
                    connection_type: "Wi-Fi".to_string(),
                    last_seen: 0,
                    auto_connect: false,
                    hw_serial: String::new(),
                });
                modified = true;
            }
        }

        if modified {
            persist_saved_devices_unlocked(&devices);
        }
    }

    let (deduped, needed_dedup) = deduplicate_saved_devices(devices);

    if needed_dedup {
        persist_saved_devices_unlocked(&deduped);
    }

    deduped
}

pub fn save_or_update_device(dev: SavedDevice) {
    let _guard = SAVED_DEVICES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut devices = load_saved_devices_unlocked();
    if let Some(existing) = devices.iter_mut().find(|d| is_same_saved_device(d, &dev)) {
        merge_saved_device(existing, dev);
    } else {
        devices.push(dev);
    }
    persist_saved_devices_unlocked(&devices);
}

/// Met à jour le nom et modèle d'un appareil UNIQUEMENT s'il existe déjà dans la liste mémorisée.
/// Ne réinsère JAMAIS un appareil supprimé par l'utilisateur !
pub fn update_existing_saved_device_model(ip: &str, real_name: &str, real_model: &str) -> bool {
    let _guard = SAVED_DEVICES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut devices = load_saved_devices_unlocked();
    let mut changed = false;
    for d in devices.iter_mut() {
        let id_host = d.id.split(':').next().unwrap_or(&d.id).trim();
        if d.ip == ip || d.id == ip || id_host == ip {
            if !real_name.is_empty()
                && real_name != "Tablette Wi-Fi"
                && real_name != "Android"
                && d.name != real_name
            {
                d.name = real_name.to_string();
                changed = true;
            }
            if !real_model.is_empty()
                && real_model != "Android"
                && real_model != "Tablette Android"
                && d.model != real_model
            {
                d.model = real_model.to_string();
                changed = true;
            }
        }
    }
    if changed {
        persist_saved_devices_unlocked(&devices);
    }
    changed
}

pub fn set_device_auto_connect(id_or_ip: &str, auto_connect: bool) -> bool {
    let _guard = SAVED_DEVICES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut devices = load_saved_devices_unlocked();
    let mut found = false;
    for d in devices.iter_mut() {
        if d.id == id_or_ip || d.ip == id_or_ip || format!("{}:{}", d.ip, d.port) == id_or_ip {
            d.auto_connect = auto_connect;
            found = true;
        }
    }
    if found {
        persist_saved_devices_unlocked(&devices);
    }
    found
}

pub fn delete_saved_device(id_or_ip: &str) -> bool {
    let target_trimmed = id_or_ip.trim();
    if target_trimmed.is_empty() {
        return false;
    }
    let _guard = SAVED_DEVICES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut devices = load_saved_devices_unlocked();
    let initial_len = devices.len();
    let bare_ip = target_trimmed.split(':').next().unwrap_or(target_trimmed).trim();
    if bare_ip.is_empty() {
        return false;
    }

    devices.retain(|d| {
        let d_bare = d.ip.split(':').next().unwrap_or(&d.ip).trim();
        let id_bare = d.id.split(':').next().unwrap_or(&d.id).trim();

        let matches = d.id == target_trimmed
            || d.ip == target_trimmed
            || format!("{}:{}", d.ip, d.port) == target_trimmed
            || (!d.hw_serial.is_empty() && d.hw_serial == target_trimmed)
            || d.ip == bare_ip
            || d.id == bare_ip
            || d_bare == bare_ip
            || id_bare == bare_ip;

        !matches
    });
    persist_saved_devices_unlocked(&devices);

    crate::window::aliases::remove_device_names_matching(target_trimmed, bare_ip);

    let last_ip_path = crate::storage::dtsync_config_path("last_wifi_ip.txt", false);
    if let Ok(content) = std::fs::read_to_string(&last_ip_path) {
        let trimmed = content.trim();
        let last_bare = trimmed.split(':').next().unwrap_or(trimmed).trim();
        if trimmed == target_trimmed || trimmed == bare_ip || last_bare == bare_ip {
            let _ = std::fs::remove_file(&last_ip_path);
        }
    }

    devices.len() != initial_len
}

pub fn persist_saved_devices(devices: &[SavedDevice]) {
    let _guard = SAVED_DEVICES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    persist_saved_devices_unlocked(devices);
}

fn persist_saved_devices_unlocked(devices: &[SavedDevice]) {
    if let Some(p) = get_saved_devices_file_path()
        && let Ok(json) = serde_json::to_string_pretty(devices)
    {
        let _ = crate::storage::atomic_write_str(&p, &json);
    }
}

pub fn load_last_wifi_ip() -> Option<String> {
    let p = crate::storage::dtsync_config_path("last_wifi_ip.txt", false);
    if let Ok(content) = std::fs::read_to_string(p) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub fn save_last_wifi_ip(endpoint: &str) {
    let p = crate::storage::dtsync_config_path("last_wifi_ip.txt", false);
    let _ = crate::storage::atomic_write_str(&p, endpoint.trim());
}
