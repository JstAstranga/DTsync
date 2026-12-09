use serde::{Deserialize, Serialize};
use tokio::time::Duration;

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
        && let Ok(first_byte) = u8::from_str_radix(first_byte_str, 16)
    {
        return (first_byte & 0x02) != 0;
    }
    false
}

pub async fn is_host_alive(ip: &str) -> bool {
    let Ok(ping_exe) = crate::storage::resolve_system32_exe_checked("ping.exe") else {
        return false;
    };
    let mut cmd = tokio::process::Command::new(ping_exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdin(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    cmd.arg("-n").arg("1").arg("-w").arg("250").arg(ip);
    if let Ok(Ok(output)) = tokio::time::timeout(Duration::from_millis(1200), cmd.output()).await
        && output.status.success()
    {
        let out = String::from_utf8_lossy(&output.stdout);
        return out.contains("TTL=") || out.contains("ttl=");
    }
    false
}

pub fn identify_vendor_from_mac(mac: &str) -> String {
    let clean = mac.replace(':', "-").to_lowercase();
    let prefix = clean.get(..8).unwrap_or(&clean);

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
                && let Ok(port) = port_str.parse::<u16>()
            {
                let name = parts
                    .first()
                    .copied()
                    .unwrap_or("Appareil Android")
                    .to_string();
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

fn extract_ip_after_marker(output: &str, marker: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(pos) = trimmed.find(marker) {
            let rem = &trimmed[pos + marker.len()..];
            let ip: String = rem
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if is_valid_ipv4(&ip) {
                return Some(ip);
            }
        }
    }
    None
}

pub fn extract_ip_from_route(route_output: &str) -> Option<String> {
    extract_ip_after_marker(route_output, "src ")
}

pub fn extract_ip_from_ip_addr(addr_output: &str) -> Option<String> {
    extract_ip_after_marker(addr_output, "inet ")
}
