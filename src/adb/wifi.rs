use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tokio::time::{sleep, Duration};
use super::AdbClient;

static SAVED_DEVICES_LOCK: Mutex<()> = Mutex::new(());

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscoveredLanDevice {
    pub ip: String,
    pub mac: String,
    pub vendor: String,
    pub is_adb_open: bool,
    pub adb_port: u16,
    pub mdns_name: Option<String>,
    pub latency_ms: Option<u64>,
    pub status: String,
}

pub fn parse_arp_table(output: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            let ip = parts[0];
            let mac = parts[1].replace(':', "-").to_lowercase();
            if is_valid_ipv4(ip)
                && !ip.ends_with(".255")
                && !ip.starts_with("224.")
                && !ip.starts_with("239.")
                && !ip.starts_with("255.")
                && !mac.starts_with("ff-ff-ff")
                && !mac.starts_with("01-00-5e")
            {
                entries.push((ip.to_string(), mac));
            }
        }
    }
    entries
}

pub fn is_randomized_mac(mac: &str) -> bool {
    let clean = mac.replace(':', "-").to_lowercase();
    if let Some(first_byte_str) = clean.split('-').next()
        && let Ok(first_byte) = u8::from_str_radix(first_byte_str, 16) {
            return (first_byte & 0x02) != 0;
        }
    false
}

pub async fn is_host_alive(ip: &str) -> bool {
    let mut cmd = tokio::process::Command::new(crate::storage::resolve_system32_exe("ping.exe"));
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdin(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    cmd.arg("-n").arg("1").arg("-w").arg("250").arg(ip);
    if let Ok(Ok(output)) = tokio::time::timeout(Duration::from_millis(1200), cmd.output()).await
        && output.status.success() {
            let out = String::from_utf8_lossy(&output.stdout);
            return out.contains("TTL=") || out.contains("ttl=");
        }
    false
}

pub fn identify_vendor_from_mac(mac: &str) -> String {
    let clean = mac.replace(':', "-").to_lowercase();
    let prefix = if clean.len() >= 8 { &clean[0..8] } else { &clean[..] };

    // Détection Apple (iPhone, iPad, Mac)
    match prefix {
        "00-03-93" | "00-05-02" | "00-0a-27" | "00-0a-95" | "00-11-24" | "00-17-f2"
        | "00-19-e3" | "00-1c-b3" | "00-1e-52" | "00-1e-c2" | "00-23-12" | "00-25-00"
        | "00-25-4b" | "00-26-bb" | "18-65-90" | "28-cf-e9" | "34-ab-37" | "3c-07-54"
        | "40-6c-8f" | "44-fb-42" | "58-55-ca" | "60-f4-45" | "68-fe-f7" | "70-de-e2"
        | "78-4f-43" | "88-66-5a" | "8c-85-90" | "98-01-a7" | "a4-83-e7" | "ac-29-3a"
        | "b8-c7-5d" | "bc-52-b7" | "c8-2a-14" | "cc-29-f0" | "d0-25-98" | "d4-90-9c"
        | "dc-2b-2a" | "e0-b9-ba" | "f0-98-9d" | "f4-37-b7" => {
            return "Appareil Apple (iOS / macOS)".to_string();
        }
        _ => {}
    }

    if is_randomized_mac(&clean) {
        // Adresse MAC privée / aléatoire générée par Android 10+ (tous constructeurs confondus)
        return "Appareil Android (MAC privée)".to_string();
    }
    match prefix {
        "48-5c-2c" | "50-01-d9" | "bc-d1-d3" | "94-e6-f7" | "34-79-16" | "90-f1-aa"
        | "a8-9c-ed" | "2c-29-97" | "e4-58-b8" | "cc-07-ab" | "f0-ee-10" | "78-47-1d"
        | "38-01-95" | "18-83-bf" | "c4-73-1e" => "Tablette Samsung".to_string(),
        "e8-78-65" | "7c-1c-f1" | "64-cc-2e" | "50-8f-4c" | "0c-98-38"
        | "28-6c-07" | "14-ab-c5" | "58-41-20" | "ac-c1-ee" | "b0-e2-35" => {
            "Appareil Xiaomi".to_string()
        }
        "d0-03-df" | "00-0c-e7" | "a4-b8-05" | "3c-5a-b4" | "24-f5-aa" => {
            "Google Pixel".to_string()
        }
        "94-65-2d" | "a4-3b-b4" | "c8-3d-d4" | "ac-e3-42" => "OnePlus".to_string(),
        "48-dc-2d" | "00-1a-2b" | "c8-d7-19" | "f4-ca-e5" => "Routeur Wi-Fi".to_string(),
        _ => "Tablette Android".to_string(),
    }
}

pub fn parse_mdns_services(output: &str) -> Vec<(String, String, u16)> {
    let mut services = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("List of") {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        for p in &parts {
            if let Some((ip, port_str)) = p.split_once(':')
                && is_valid_ipv4(ip)
                && let Ok(port) = port_str.parse::<u16>() {
                    let name = parts.first().copied().unwrap_or("Appareil Android").to_string();
                    services.push((name, ip.to_string(), port));
                    break;
                }
        }
    }
    services
}

pub fn is_valid_ipv4(ip: &str) -> bool {
    let parts: Vec<&str> = ip.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    for p in parts {
        if p.parse::<u8>().is_err() {
            return false;
        }
    }
    !ip.starts_with("127.") && ip != "0.0.0.0"
}

pub fn extract_ip_from_route(route_output: &str) -> Option<String> {
    for line in route_output.lines() {
        let trimmed = line.trim();
        if let Some(pos) = trimmed.find("src ") {
            let rem = &trimmed[pos + 4..];
            let ip: String = rem.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if is_valid_ipv4(&ip) {
                return Some(ip);
            }
        }
    }
    None
}

pub fn extract_ip_from_ip_addr(addr_output: &str) -> Option<String> {
    for line in addr_output.lines() {
        let trimmed = line.trim();
        if let Some(pos) = trimmed.find("inet ") {
            let rem = &trimmed[pos + 5..];
            let ip: String = rem.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if is_valid_ipv4(&ip) {
                return Some(ip);
            }
        }
    }
    None
}

impl AdbClient {
    pub async fn enable_wifi_mode(&self, serial: &str) -> Result<String> {
        let target_serial = if serial.is_empty() {
            let devs = self.list_devices_async().await?;
            devs.first().map(|d| d.serial.clone()).unwrap_or_default()
        } else {
            serial.to_string()
        };

        if target_serial.contains(':') {
            return Ok(target_serial);
        }

        let mut ip_opt: Option<String> = None;
        if let Ok(route_out) = self.shell_async(&target_serial, &["ip", "route"]).await {
            ip_opt = extract_ip_from_route(&route_out);
        }
        if ip_opt.is_none()
            && let Ok(addr_out) = self.shell_async(&target_serial, &["ip", "-f", "inet", "addr", "show", "wlan0"]).await {
                ip_opt = extract_ip_from_ip_addr(&addr_out);
            }
        if ip_opt.is_none()
            && let Ok(prop_out) = self.shell_async(&target_serial, &["getprop", "dhcp.wlan0.ipaddress"]).await {
                let trimmed = prop_out.trim();
                if is_valid_ipv4(trimmed) {
                    ip_opt = Some(trimmed.to_string());
                }
            }

        let ip = match ip_opt {
            Some(ip) => ip,
            None => anyhow::bail!("Impossible de détecter l'adresse IP Wi-Fi de la tablette. Vérifiez que la tablette est connectée au même réseau Wi-Fi."),
        };

        let mut tcpip_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        tcpip_cmd.creation_flags(CREATE_NO_WINDOW);
        tcpip_cmd.stdin(std::process::Stdio::null());
        tcpip_cmd.kill_on_drop(true);
        if !target_serial.is_empty() {
            tcpip_cmd.arg("-s").arg(&target_serial);
        }
        tcpip_cmd.arg("tcpip").arg("5555");
        let output = tokio::time::timeout(Duration::from_secs(6), tcpip_cmd.output())
            .await
            .context("Timeout de la commande 'adb tcpip 5555'")?
            .context("Échec de la commande 'adb tcpip 5555'")?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("'adb tcpip 5555' a échoué: {}", err.trim());
        }

        let target_endpoint = format!("{}:5555", ip);
        let mut last_err = String::new();

        for attempt in 1..=3 {
            sleep(Duration::from_millis(if attempt == 1 { 1000 } else { 800 })).await;
            let mut conn_cmd = tokio::process::Command::new(&self.adb_path);
            #[cfg(windows)]
            conn_cmd.creation_flags(CREATE_NO_WINDOW);
            conn_cmd.stdin(std::process::Stdio::null());
            conn_cmd.kill_on_drop(true);
            conn_cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
            conn_cmd.arg("connect").arg(&target_endpoint);
            let conn_out = tokio::time::timeout(Duration::from_secs(6), conn_cmd.output())
                .await
                .context("Timeout de la commande 'adb connect'")?
                .context("Échec de la commande 'adb connect'")?;

            let stdout_str = String::from_utf8_lossy(&conn_out.stdout);
            let stderr_str = String::from_utf8_lossy(&conn_out.stderr);
            let combined = format!("{} {}", stdout_str.trim(), stderr_str.trim()).to_lowercase();

            if (combined.contains("connected to") || combined.contains("already connected"))
                && !combined.contains("unable to connect") && !combined.contains("failed") {
                save_last_wifi_ip(&target_endpoint);
                return Ok(target_endpoint);
            }
            last_err = format!("{} {}", stdout_str.trim(), stderr_str.trim());
        }

        anyhow::bail!("Échec de connexion Wi-Fi à {} : {}", target_endpoint, last_err.trim())
    }
}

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
    // Si l'IP DHCP et le port ont changé mais que le modèle matériel et le nom sont identiques
    // (ex. Tablette mémorisée sur 192.0.2.10 puis reconnectée sur 192.0.2.20), fusionner.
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
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = std::path::PathBuf::from(local_appdata).join("DTSync");
        let _ = std::fs::create_dir_all(&dir);
        return Some(dir.join("saved_devices.json"));
    }
    None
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
    // Si saved_devices.json existe (même s'il est vide [] suite à une suppression de l'utilisateur),
    // on ne réinjecte JAMAIS les appareils supprimés !
    if !file_existed {
        let mut modified = false;
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(local_appdata).join("DTSync");
            let dev_names_path = dir.join("device_names.json");
            if let Ok(content) = std::fs::read_to_string(&dev_names_path)
                && let Ok(map) = serde_json::from_str::<std::collections::HashMap<String, String>>(&content) {
                    for (serial, custom_name) in &map {
                        if serial.contains('.') && serial.contains(':') {
                            let parts: Vec<&str> = serial.split(':').collect();
                            let ip = parts[0].trim().to_string();
                            let port: u16 = if parts.len() > 1 { parts[1].trim().parse().unwrap_or(5555) } else { 5555 };
                            if is_valid_ipv4(&ip)
                                && !devices.iter().any(|d| d.id == *serial || (d.ip == ip && d.port == port)) {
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
        }

        if devices.is_empty()
            && let Some(last_ip_str) = load_last_wifi_ip() {
                let parts: Vec<&str> = last_ip_str.split(':').collect();
                let ip = parts[0].trim().to_string();
                let port: u16 = if parts.len() > 1 { parts[1].trim().parse().unwrap_or(5555) } else { 5555 };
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
            if !real_name.is_empty() && real_name != "Tablette Wi-Fi" && real_name != "Android" && d.name != real_name {
                d.name = real_name.to_string();
                changed = true;
            }
            if !real_model.is_empty() && real_model != "Android" && real_model != "Tablette Android" && d.model != real_model {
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
    // Persister systématiquement la nouvelle liste, même vide, pour que saved_devices.json existe toujours
    persist_saved_devices_unlocked(&devices);

    // Supprimer également de device_names.json pour empêcher toute résurrection fantôme
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = std::path::PathBuf::from(local_appdata).join("DTSync");
        let dev_names_path = dir.join("device_names.json");
        if let Ok(content) = std::fs::read_to_string(&dev_names_path)
            && let Ok(mut map) = serde_json::from_str::<std::collections::HashMap<String, String>>(&content) {
                let mut changed = false;
                map.retain(|k, _| {
                    let k_bare = k.split(':').next().unwrap_or(k).trim();
                    let matches = k == target_trimmed
                        || k == bare_ip
                        || k_bare == bare_ip;
                    if matches {
                        changed = true;
                    }
                    !matches
                });
                if changed
                    && let Ok(new_json) = serde_json::to_string_pretty(&map) {
                        let _ = crate::storage::atomic_write_str(&dev_names_path, &new_json);
                        crate::window::aliases::invalidate_device_names_cache();
                    }
            }

        // Supprimer également last_wifi_ip.txt si elle correspondait à cet appareil
        let last_ip_path = dir.join("last_wifi_ip.txt");
        if let Ok(content) = std::fs::read_to_string(&last_ip_path) {
            let trimmed = content.trim();
            let last_bare = trimmed.split(':').next().unwrap_or(trimmed).trim();
            if trimmed == target_trimmed || trimmed == bare_ip || last_bare == bare_ip {
                let _ = std::fs::remove_file(&last_ip_path);
            }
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
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let p = std::path::PathBuf::from(local_appdata).join("DTSync").join("last_wifi_ip.txt");
        if let Ok(content) = std::fs::read_to_string(p) {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn save_last_wifi_ip(endpoint: &str) {
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = std::path::PathBuf::from(local_appdata).join("DTSync");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("last_wifi_ip.txt");
        let _ = std::fs::write(p, endpoint.trim());
    }
}

impl AdbClient {
    pub async fn connect_wifi_endpoint(&self, endpoint: &str) -> Result<String> {
        let ep = endpoint.trim();
        let target = if ep.contains(':') {
            ep.to_string()
        } else {
            format!("{}:5555", ep)
        };

        let mut conn_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        conn_cmd.creation_flags(CREATE_NO_WINDOW);
        conn_cmd.stdin(std::process::Stdio::null());
        conn_cmd.kill_on_drop(true);
        conn_cmd.arg("connect").arg(&target);
        let initial_err: String;
        let conn_out_opt = match tokio::time::timeout(std::time::Duration::from_secs(4), conn_cmd.output()).await {
            Ok(Ok(out)) => {
                initial_err = String::new();
                Some(out)
            }
            Ok(Err(e)) => anyhow::bail!("Erreur ADB connect : {}", e),
            Err(_) => {
                initial_err = format!("Délai dépassé (4s) : l'appareil {} ne répond pas sur ce port Wi-Fi.", target);
                None
            }
        };

        let combined = if let Some(conn_out) = conn_out_opt {
            let stdout_str = String::from_utf8_lossy(&conn_out.stdout);
            let stderr_str = String::from_utf8_lossy(&conn_out.stderr);
            format!("{} {}", stdout_str.trim(), stderr_str.trim())
        } else {
            initial_err
        };
        let lower = combined.to_lowercase();

        if (lower.contains("connected to") || lower.contains("already connected"))
            && !lower.contains("unable to connect")
            && !lower.contains("failed")
        {
            save_last_wifi_ip(&target);
            Ok(target)
        } else {
            // Tenter une résolution automatique via mDNS ou :5555 si le port dynamique a changé ou expiré (Android 11+)
            let target_ip = target.split(':').next().unwrap_or(&target).trim();
            let failed_port = target.split(':').nth(1).and_then(|p| p.parse::<u16>().ok());

            if is_valid_ipv4(target_ip) {
                let mut mdns_cmd = tokio::process::Command::new(&self.adb_path);
                #[cfg(windows)]
                mdns_cmd.creation_flags(CREATE_NO_WINDOW);
                mdns_cmd.stdin(std::process::Stdio::null());
                mdns_cmd.kill_on_drop(true);
                mdns_cmd.arg("mdns").arg("services");
                if let Ok(Ok(m_out)) = tokio::time::timeout(std::time::Duration::from_secs(3), mdns_cmd.output()).await {
                    let m_txt = String::from_utf8_lossy(&m_out.stdout);
                    let mut candidate_ports: Vec<u16> = Vec::new();

                    // 1. Collecter tous les ports découverts pour cette IP en ordre inverse (les entrées récentes ou avec (2) sont en bas)
                    for line in m_txt.lines().rev() {
                        if line.contains(target_ip) && (line.contains("_adb-tls-connect") || line.contains("_adb.")) {
                            for part in line.split_whitespace() {
                                if let Some((ip, p_str)) = part.split_once(':')
                                    && ip == target_ip
                                        && let Ok(p_num) = p_str.parse::<u16>()
                                            && !candidate_ports.contains(&p_num) && Some(p_num) != failed_port {
                                                candidate_ports.push(p_num);
                                            }
                            }
                        }
                    }

                    // 2. Toujours ajouter le port standard 5555 si pas encore testé
                    if failed_port != Some(5555) && !candidate_ports.contains(&5555) {
                        candidate_ports.push(5555);
                    }

                    // 3. Tester chaque port candidat uniquement pour l'IP demandée (jamais un autre appareil LAN)
                    for cand_port in candidate_ports {
                        let new_target = format!("{}:{}", target_ip, cand_port);
                        let mut retry_cmd = tokio::process::Command::new(&self.adb_path);
                        #[cfg(windows)]
                        retry_cmd.creation_flags(CREATE_NO_WINDOW);
                        retry_cmd.stdin(std::process::Stdio::null());
                        retry_cmd.kill_on_drop(true);
                        retry_cmd.arg("connect").arg(&new_target);
                        if let Ok(Ok(r_out)) = tokio::time::timeout(std::time::Duration::from_secs(3), retry_cmd.output()).await {
                            let r_comb = format!("{} {}", String::from_utf8_lossy(&r_out.stdout), String::from_utf8_lossy(&r_out.stderr)).to_lowercase();
                            if (r_comb.contains("connected to") || r_comb.contains("already connected"))
                                && !r_comb.contains("unable to connect")
                                && !r_comb.contains("failed")
                            {
                                save_last_wifi_ip(&new_target);
                                return Ok(new_target);
                            }
                        }
                    }
                }
            }

            anyhow::bail!("{}", combined.trim())
        }
    }

    pub async fn pair_wireless_device(&self, endpoint: &str, code: &str) -> Result<String> {
        let mut pair_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        pair_cmd.creation_flags(CREATE_NO_WINDOW);
        pair_cmd.stdin(std::process::Stdio::null());
        pair_cmd.kill_on_drop(true);
        pair_cmd.arg("pair").arg(endpoint.trim()).arg(code.trim());
        let pair_out = match tokio::time::timeout(std::time::Duration::from_secs(8), pair_cmd.output()).await {
            Ok(Ok(out)) => out,
            Ok(Err(e)) => anyhow::bail!("Erreur ADB pair : {}", e),
            Err(_) => anyhow::bail!("Délai dépassé (8s) : l'appairage Wi-Fi n'a pas répondu."),
        };

        let stdout_str = String::from_utf8_lossy(&pair_out.stdout);
        let stderr_str = String::from_utf8_lossy(&pair_out.stderr);
        let combined = format!("{} {}", stdout_str.trim(), stderr_str.trim());
        let lower = combined.to_lowercase();

        if lower.contains("successfully paired") || lower.contains("paired to") {
            Ok(combined.trim().to_string())
        } else {
            anyhow::bail!("{}", combined.trim())
        }
    }

    pub async fn try_auto_reconnect(&self) -> Option<String> {
        if let Some(last_ip) = load_last_wifi_ip()
            && let Ok(ep) = self.connect_wifi_endpoint(&last_ip).await {
                return Some(ep);
            }

        None
    }

    pub async fn disable_wifi_mode(&self, endpoint: Option<&str>) -> Result<String> {
        let mut disc_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        disc_cmd.creation_flags(CREATE_NO_WINDOW);
        disc_cmd.stdin(std::process::Stdio::null());
        disc_cmd.kill_on_drop(true);
        disc_cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
        disc_cmd.arg("disconnect");
        if let Some(ep) = endpoint {
            let trimmed = ep.trim();
            if !trimmed.is_empty() {
                disc_cmd.arg(trimmed);
            }
        }
        let output = tokio::time::timeout(Duration::from_secs(4), disc_cmd.output())
            .await
            .map_err(|_| anyhow::anyhow!("Délai dépassé lors de 'adb disconnect'"))?
            .context("Échec de la commande 'adb disconnect'")?;
        let stdout_str = String::from_utf8_lossy(&output.stdout);
        let stderr_str = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{} {}", stdout_str.trim(), stderr_str.trim()).trim().to_string();

        if let Some(ep) = endpoint
            && let Some(ip) = ep.split(':').next() {
                let trimmed_ip = ip.trim();
                if is_valid_ipv4(trimmed_ip) && trimmed_ip != ep.trim() {
                    let mut bare_cmd = tokio::process::Command::new(&self.adb_path);
                    #[cfg(windows)]
                    bare_cmd.creation_flags(CREATE_NO_WINDOW);
                    bare_cmd.stdin(std::process::Stdio::null());
                    bare_cmd.kill_on_drop(true);
                    bare_cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
                    bare_cmd.arg("disconnect").arg(trimmed_ip);
                    let _ = tokio::time::timeout(Duration::from_secs(3), bare_cmd.output()).await;
                }
            }

        Ok(if combined.is_empty() {
            "Déconnexion Wi-Fi effectuée".to_string()
        } else {
            combined
        })
    }

    pub async fn detect_wifi_ip(&self, serial: &str) -> Option<String> {
        // 1. Si un appareil est déjà connecté (Wi-Fi ou USB)
        let target_serial = if serial.is_empty() {
            let devs = self.list_devices_async().await.unwrap_or_default();
            devs.first().map(|d| d.serial.clone()).unwrap_or_default()
        } else {
            serial.to_string()
        };

        if target_serial.contains(':') {
            return target_serial.split(':').next().map(|s| s.to_string());
        }

        if !target_serial.is_empty() {
            if let Ok(route_out) = self.shell_async(&target_serial, &["ip", "route"]).await
                && let Some(ip) = extract_ip_from_route(&route_out) {
                    return Some(ip);
                }
            if let Ok(addr_out) = self.shell_async(&target_serial, &["ip", "-f", "inet", "addr", "show", "wlan0"]).await
                && let Some(ip) = extract_ip_from_ip_addr(&addr_out) {
                    return Some(ip);
                }
            if let Ok(prop_out) = self.shell_async(&target_serial, &["getprop", "dhcp.wlan0.ipaddress"]).await {
                let trimmed = prop_out.trim();
                if is_valid_ipv4(trimmed) {
                    return Some(trimmed.to_string());
                }
            }
        }

        // 2. Si aucun appareil n'est actuellement connecté, lire la dernière IP mémorisée (sans initier de connexion)
        if let Some(saved) = load_last_wifi_ip() {
            let bare_ip = saved.split(':').next().unwrap_or(&saved).trim().to_string();
            if is_valid_ipv4(&bare_ip) {
                return Some(bare_ip);
            }
        }

        None
    }

    pub async fn scan_lan_devices(&self) -> Vec<DiscoveredLanDevice> {
        let mut candidates: Vec<(String, String, String)> = Vec::new();

        // 1. Interroger la table ARP locale
        let mut arp_cmd = tokio::process::Command::new(crate::storage::resolve_system32_exe("arp.exe"));
        #[cfg(windows)]
        arp_cmd.creation_flags(CREATE_NO_WINDOW);
        arp_cmd.stdin(std::process::Stdio::null());
        arp_cmd.kill_on_drop(true);
        arp_cmd.arg("-a");
        if let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), arp_cmd.output()).await {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for (ip, mac) in parse_arp_table(&stdout) {
                let vendor = identify_vendor_from_mac(&mac);
                candidates.push((ip, mac, vendor));
            }
        }

        // 2. Interroger adb mdns services (détection ZeroConf des appareils Android 11+)
        let mut mdns_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        mdns_cmd.creation_flags(CREATE_NO_WINDOW);
        mdns_cmd.stdin(std::process::Stdio::null());
        mdns_cmd.kill_on_drop(true);
        mdns_cmd.arg("mdns").arg("services");
        let mdns_list = if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(3), mdns_cmd.output()).await {
            let stdout = String::from_utf8_lossy(&out.stdout);
            parse_mdns_services(&stdout)
        } else {
            Vec::new()
        };

        // 3. Garantir la présence de la dernière IP Wi-Fi connue ou des IPs mDNS
        let mut extra_ips = Vec::new();
        if let Some(last) = load_last_wifi_ip() {
            let ip = last.split(':').next().unwrap_or(&last).trim().to_string();
            if is_valid_ipv4(&ip) {
                extra_ips.push(ip);
            }
        }
        for (_, m_ip, _) in &mdns_list {
            extra_ips.push(m_ip.clone());
        }

        for extra in &extra_ips {
            if !candidates.iter().any(|(ip, _, _)| ip == extra) {
                candidates.push((extra.clone(), "Wi-Fi (Direct)".to_string(), "Appareil Android".to_string()));
            }
        }

        // 4. Sondes asynchrones concurrentes : TCP 5555, mDNS et Ping de vivacité temps réel
        let mut tasks = Vec::new();
        for (ip, mac, vendor) in candidates {
            // Ignorer immédiatement les routeurs, passerelles et appareils Apple
            if vendor.contains("Routeur") || vendor.contains("Apple") || ip.ends_with(".1") || ip.ends_with(".254") {
                continue;
            }

            let mdns_match = mdns_list.iter().find(|(_, m_ip, _)| m_ip == &ip).cloned();
            tasks.push(tokio::spawn(async move {
                let probe_target_5555 = format!("{}:5555", ip);
                let start = tokio::time::Instant::now();
                let port_5555_res = tokio::time::timeout(
                    Duration::from_millis(400),
                    tokio::net::TcpStream::connect(&probe_target_5555),
                ).await;

                let latency = start.elapsed().as_millis() as u64;

                let (is_alive, is_adb_open, adb_port, status_text, mdns_name) = match port_5555_res {
                    Ok(Ok(_stream)) => (
                        true,
                        true,
                        5555,
                        "🟢 Port ADB 5555 Ouvert (Prêt à lier)".to_string(),
                        mdns_match.map(|(n, _, _)| n),
                    ),
                    _ => {
                        if let Some((m_name, _, m_port)) = mdns_match {
                            let probe_m = format!("{}:{}", ip, m_port);
                            let m_res = tokio::time::timeout(
                                Duration::from_millis(400),
                                tokio::net::TcpStream::connect(&probe_m),
                            ).await;
                            if let Ok(Ok(_stream)) = m_res {
                                (
                                    true,
                                    true,
                                    m_port,
                                    format!("🟢 Débogage sans fil actif (Port {})", m_port),
                                    Some(m_name),
                                )
                            } else {
                                // Port mDNS fermé : vérifier si l'appareil est réellement allumé sur le Wi-Fi par ping
                                let alive = is_host_alive(&ip).await;
                                (
                                    alive,
                                    false,
                                    m_port,
                                    format!("⚠️ En ligne sur le Wi-Fi (Port {} fermé)", m_port),
                                    Some(m_name),
                                )
                            }
                        } else {
                            // Port 5555 fermé : tester si l'appareil est RÉELLEMENT EN LIGNE par ping
                            // Si le Wi-Fi de la tablette a été coupé ou si l'appareil est éteint, le ping échoue immédiatement !
                            let alive = is_host_alive(&ip).await;
                            (
                                alive,
                                false,
                                5555,
                                "⚠️ En ligne sur le Wi-Fi (Port 5555 fermé • Branchez 1s en USB ou Débogage sans fil)".to_string(),
                                None,
                            )
                        }
                    }
                };

                let display_vendor = if let Some(ref m_name) = mdns_name {
                    let clean = m_name
                        .replace("._adb-tls-connect._tcp.", "")
                        .replace("._adb-tls-connect._tcp", "")
                        .replace("._adb._tcp.", "")
                        .replace("._adb._tcp", "");
                    if clean.to_lowercase().contains("samsung") || clean.to_lowercase().contains("galaxy") || clean.starts_with("SM-") {
                        format!("Tablette Samsung ({})", clean)
                    } else if clean.to_lowercase().contains("pixel") {
                        format!("Google Pixel ({})", clean)
                    } else if !clean.is_empty() && !clean.starts_with("adb-") {
                        clean
                    } else {
                        vendor
                    }
                } else if is_adb_open && vendor == "Tablette Android" {
                    "Appareil Android".to_string()
                } else {
                    vendor
                };

                DiscoveredLanDevice {
                    ip,
                    mac,
                    vendor: display_vendor,
                    is_adb_open,
                    adb_port,
                    mdns_name,
                    latency_ms: if is_alive { Some(latency.clamp(4, 999)) } else { None },
                    status: status_text,
                }
            }));
        }

        let mut results = Vec::new();
        for t in tasks {
            if let Ok(res) = t.await {
                // FILTRE STRICT TEMPS RÉEL :
                // On n'affiche QUE les appareils RÉELLEMENT EN LIGNE (vivants au ping ou port ouvert).
                // Dès que le Wi-Fi est coupé, le ping échoue et l'appareil disparaît immédiatement !
                if res.latency_ms.is_some() && !res.vendor.contains("Routeur") && !res.vendor.contains("Apple") && !res.vendor.contains("Passerelle") {
                    results.push(res);
                }
            }
        }

        results.sort_by(|a, b| {
            b.is_adb_open.cmp(&a.is_adb_open)
                .then_with(|| {
                    let a_prio = a.vendor.contains("Samsung") || a.mdns_name.is_some();
                    let b_prio = b.vendor.contains("Samsung") || b.mdns_name.is_some();
                    b_prio.cmp(&a_prio)
                })
        });

        results
    }
}

fn csprng_u64() -> u64 {
    #[cfg(windows)]
    {
        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn SystemFunction036(random_buffer: *mut u8, random_buffer_length: u32) -> u8;
        }
        let mut buf = [0u8; 8];
        let ok = unsafe { SystemFunction036(buf.as_mut_ptr(), buf.len() as u32) };
        if ok != 0 {
            return u64::from_le_bytes(buf);
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    nanos ^ (std::process::id() as u64).rotate_left(21)
}

pub fn generate_qr_pairing_payload() -> (String, String, String) {
    let r1 = csprng_u64();
    let r2 = csprng_u64();
    let service_name = format!("dtsync-{:04x}", (r1 & 0xffff) as u16);
    let password = format!("{:06}", (r2 % 900_000 + 100_000) as u32);
    let payload = format!("WIFI:T:ADB;S:{};P:{};;", service_name, password);
    (service_name, password, payload)
}

pub fn generate_qr_svg(payload: &str) -> Result<String, String> {
    use qrcode::QrCode;
    use qrcode::render::svg;

    let code = QrCode::new(payload).map_err(|e| e.to_string())?;
    let image = code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#FFFFFF"))
        .build();
    Ok(image)
}

pub fn parse_mdns_pairing_services(output: &str) -> Vec<(String, String, u16)> {
    let mut services = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.contains("_adb-tls-pairing") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            let s_name = parts.first().copied().unwrap_or("").to_string();
            for p in &parts {
                if let Some((ip, port_s)) = p.split_once(':')
                    && is_valid_ipv4(ip)
                        && let Ok(port) = port_s.parse::<u16>() {
                            services.push((s_name.clone(), ip.to_string(), port));
                            break;
                        }
            }
        }
    }
    services
}

