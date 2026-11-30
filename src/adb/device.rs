use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use super::AdbClient;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceSummary {
    pub serial: String,
    pub model: String,
    pub is_connected: bool,
}

#[derive(Default, Debug)]
pub struct DeviceDeduplicator {
    seen_hw_ids: std::collections::HashSet<String>,
    seen_ips: std::collections::HashSet<String>,
}

impl DeviceDeduplicator {
    /// Registers a device and returns true if it represents a newly seen physical tablet/phone.
    /// Prevents showing both USB and Wi-Fi endpoints for the same device simultaneously.
    pub fn accept(&mut self, serial: &str, hw_serial: &str, wifi_ip: &str) -> bool {
        let hw_id = if !hw_serial.is_empty() {
            hw_serial.to_string()
        } else {
            serial.to_string()
        };
        let ip = if !wifi_ip.is_empty() {
            wifi_ip.to_string()
        } else if serial.contains(':') {
            serial.split(':').next().unwrap_or_default().to_string()
        } else {
            String::new()
        };
        if self.seen_hw_ids.contains(&hw_id) || (!ip.is_empty() && self.seen_ips.contains(&ip)) {
            return false;
        }
        self.seen_hw_ids.insert(hw_id);
        if !ip.is_empty() {
            self.seen_ips.insert(ip);
        }
        true
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub is_connected: bool,
    pub serial: String,
    pub model: String,
    pub manufacturer: String,
    pub android_version: String,
    pub form_factor: String,
    pub connection_type: String,
    pub resolution_summary: String,
    pub is_tablet: bool,
    #[serde(default)]
    pub hw_serial: String,
    #[serde(default)]
    pub wifi_ip: String,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            is_connected: false,
            serial: String::new(),
            model: "Aucun appareil connecté".to_string(),
            manufacturer: "".to_string(),
            android_version: "".to_string(),
            form_factor: "En attente".to_string(),
            connection_type: "USB / Wi-Fi".to_string(),
            resolution_summary: "".to_string(),
            is_tablet: true,
            hw_serial: String::new(),
            wifi_ip: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceVitals {
    pub battery_percent: Option<u8>,
    pub is_charging: bool,
    pub is_battery_protected_80: bool,
    pub thermal_status: String,
    pub temperature_c: Option<f32>,
    pub free_ram_gb: Option<String>,
    pub cpu_load_percent: Option<u8>,
    pub gpu_load_percent: Option<u8>,
    pub latency_ms: Option<u32>,
    pub live_bandwidth_mbps: Option<String>,
    #[serde(default)]
    pub is_layout_persistence_enabled: Option<bool>,
    #[serde(default)]
    pub connection_type: Option<String>,
    #[serde(default)]
    pub usb_speed: Option<String>,
}

impl DeviceVitals {
    pub fn disconnected() -> Self {
        Self {
            battery_percent: None,
            is_charging: false,
            is_battery_protected_80: false,
            thermal_status: "--".to_string(),
            temperature_c: None,
            free_ram_gb: None,
            cpu_load_percent: None,
            gpu_load_percent: None,
            latency_ms: None,
            live_bandwidth_mbps: None,
            is_layout_persistence_enabled: Some(crate::window::placement::is_layout_persistence_enabled()),
            connection_type: None,
            usb_speed: None,
        }
    }
}

impl Default for DeviceVitals {
    fn default() -> Self {
        Self {
            battery_percent: Some(78),
            is_charging: true,
            is_battery_protected_80: true,
            thermal_status: "28.5°C (Normal)".to_string(),
            temperature_c: Some(28.5),
            free_ram_gb: Some("4.2 Go".to_string()),
            cpu_load_percent: Some(22),
            gpu_load_percent: Some(15),
            latency_ms: Some(12),
            live_bandwidth_mbps: Some("8.0 Mbps (H.264)".to_string()),
            is_layout_persistence_enabled: Some(true),
            connection_type: Some("USB".to_string()),
            usb_speed: Some("USB 3.0".to_string()),
        }
    }
}

impl AdbClient {
    pub fn list_device_statuses(&self) -> Result<Vec<(String, String)>> {
        let mut cmd = Command::new(&self.adb_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let output = cmd.arg("devices").output().context("Failed to execute adb devices")?;
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(Self::parse_device_statuses_text(&text))
    }

    pub async fn list_device_statuses_async(&self) -> Result<Vec<(String, String)>> {
        let (_, statuses) = self.list_devices_and_statuses_async().await?;
        Ok(statuses)
    }

    pub fn parse_devices_and_statuses_text(text: &str) -> (Vec<DeviceSummary>, Vec<(String, String)>) {
        (
            Self::parse_devices_list_text(text),
            Self::parse_device_statuses_text(text),
        )
    }

    pub async fn list_devices_and_statuses_async(&self) -> Result<(Vec<DeviceSummary>, Vec<(String, String)>)> {
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdin(std::process::Stdio::null());
        cmd.kill_on_drop(true);
        let output = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            cmd.arg("devices").arg("-l").output(),
        )
        .await
        .context("Timeout adb devices -l")??;
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(Self::parse_devices_and_statuses_text(&text))
    }

    fn parse_device_statuses_text(text: &str) -> Vec<(String, String)> {
        let mut results = Vec::new();
        for line in text.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('*')) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                results.push((parts[0].to_string(), parts[1].to_string()));
            }
        }
        results
    }

    pub fn is_usb_serial(serial: &str) -> bool {
        !serial.is_empty() && !serial.contains(':') && !serial.contains("_adb-tls-connect")
    }

    #[cfg(windows)]
    pub fn has_present_windows_usb_adb_device() -> bool {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
            HDEVINFO, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
            SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW, DIGCF_ALLCLASSES,
            DIGCF_PRESENT, SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
        };
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;

        struct DevInfoGuard(HDEVINFO);
        impl Drop for DevInfoGuard {
            fn drop(&mut self) {
                if self.0 != 0 && self.0 != INVALID_HANDLE_VALUE as isize {
                    unsafe {
                        SetupDiDestroyDeviceInfoList(self.0);
                    }
                }
            }
        }

        let enumerator: Vec<u16> = "USB\0".encode_utf16().collect();
        let hdev = unsafe {
            SetupDiGetClassDevsW(
                std::ptr::null(),
                enumerator.as_ptr(),
                std::ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_ALLCLASSES,
            )
        };
        if hdev == 0 || hdev == INVALID_HANDLE_VALUE as isize {
            return false;
        }
        let _guard = DevInfoGuard(hdev);

        let read_str_prop = |dev_info: &mut SP_DEVINFO_DATA, prop: u32| -> String {
            let mut buf = [0u16; 256];
            let mut req = 0u32;
            let ok = unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    hdev,
                    dev_info,
                    prop,
                    std::ptr::null_mut(),
                    buf.as_mut_ptr() as *mut u8,
                    (buf.len() * 2) as u32,
                    &mut req,
                )
            };
            if ok == 0 {
                return String::new();
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            OsString::from_wide(&buf[..len]).to_string_lossy().to_string()
        };

        let mut idx = 0u32;
        loop {
            let mut dev_info: SP_DEVINFO_DATA = unsafe { std::mem::zeroed() };
            dev_info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if unsafe { SetupDiEnumDeviceInfo(hdev, idx, &mut dev_info) } == 0 {
                break;
            }
            idx += 1;

            let mut inst_buf = [0u16; 256];
            let mut req = 0u32;
            let has_id = unsafe {
                SetupDiGetDeviceInstanceIdW(
                    hdev,
                    &dev_info,
                    inst_buf.as_mut_ptr(),
                    inst_buf.len() as u32,
                    &mut req,
                )
            } != 0;
            if has_id {
                let len = inst_buf.iter().position(|&c| c == 0).unwrap_or(inst_buf.len());
                let inst = OsString::from_wide(&inst_buf[..len]).to_string_lossy().to_uppercase();
                if inst.contains("&ADB\\") {
                    return true;
                }
            }

            let desc = read_str_prop(&mut dev_info, SPDRP_DEVICEDESC).to_lowercase();
            let friendly = read_str_prop(&mut dev_info, SPDRP_FRIENDLYNAME).to_lowercase();
            if desc.contains("adb interface") || friendly.contains("adb interface") {
                return true;
            }
        }
        false
    }

    #[cfg(not(windows))]
    pub fn has_present_windows_usb_adb_device() -> bool {
        false
    }

    pub async fn recover_usb_and_preserve_wifi_async(&self, active_wifi_serials: &[String]) -> Result<()> {
        self.restart_adb_server_async().await?;
        let mut tls_services: Vec<(String, String, u16)> = Vec::new();
        let needs_mdns = active_wifi_serials.iter().any(|s| s.contains("_adb-tls-connect"));
        if needs_mdns {
            let mut mdns_cmd = tokio::process::Command::new(&self.adb_path);
            #[cfg(windows)]
            mdns_cmd.creation_flags(CREATE_NO_WINDOW);
            mdns_cmd.stdin(std::process::Stdio::null());
            mdns_cmd.kill_on_drop(true);
            mdns_cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
            mdns_cmd.args(["mdns", "services"]);
            if let Ok(Ok(out)) = tokio::time::timeout(
                std::time::Duration::from_secs(3),
                mdns_cmd.output(),
            )
            .await
            {
                let txt = String::from_utf8_lossy(&out.stdout);
                for line in txt.lines() {
                    if line.contains("_adb-tls-connect") {
                        let mut toks = line.split_whitespace();
                        if let Some(svc_name) = toks.next() {
                            for tok in toks {
                                if let Some((ip, port_s)) = tok.split_once(':')
                                    && let Ok(port) = port_s.parse::<u16>()
                                {
                                    tls_services.push((svc_name.to_string(), ip.to_string(), port));
                                }
                            }
                        }
                    }
                }
            }
        }
        for ser in active_wifi_serials {
            if ser.contains("_adb-tls-connect") {
                if let Some((_, ip, port)) = tls_services.iter().find(|(svc, _, _)| ser.contains(svc.as_str())) {
                    let ep = format!("{}:{}", ip, port);
                    let _ = self.connect_wifi_endpoint(&ep).await;
                }
            } else if ser.contains(':') {
                let _ = self.connect_wifi_endpoint(ser).await;
            }
        }
        Ok(())
    }

    pub fn find_offline_serial(statuses: &[(String, String)]) -> Option<String> {
        statuses
            .iter()
            .filter(|(_, status)| status == "offline")
            .find(|(ser, _)| !ser.contains(':') && !ser.contains("_adb-tls-connect"))
            .or_else(|| statuses.iter().find(|(_, status)| status == "offline"))
            .map(|(ser, _)| ser.clone())
    }

    pub async fn reconnect_offline_async(&self) -> Result<String> {
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdin(std::process::Stdio::null());
        cmd.kill_on_drop(true);
        let output = tokio::time::timeout(
            std::time::Duration::from_secs(6),
            cmd.args(["reconnect", "offline"]).output(),
        )
        .await
        .context("Timeout adb reconnect offline")??;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Ok(if !stdout.is_empty() { stdout } else { stderr })
    }

    pub async fn restart_adb_server_async(&self) -> Result<()> {
        let mut kill_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        kill_cmd.creation_flags(CREATE_NO_WINDOW);
        kill_cmd.stdin(std::process::Stdio::null());
        kill_cmd.kill_on_drop(true);
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(4),
            kill_cmd.arg("kill-server").output(),
        )
        .await;

        tokio::time::sleep(std::time::Duration::from_millis(300)).await;

        let mut start_cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        start_cmd.creation_flags(CREATE_NO_WINDOW);
        start_cmd.stdin(std::process::Stdio::null());
        start_cmd.kill_on_drop(true);
        start_cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(8),
            start_cmd.arg("start-server").output(),
        )
        .await;
        Ok(())
    }

    pub fn is_device_connected(&self, serial: &str) -> bool {
        if serial.trim().is_empty() {
            return false;
        }
        if let Ok(devs) = self.list_devices() {
            devs.iter().any(|d| d.serial == serial || d.serial.starts_with(serial) || serial.starts_with(&d.serial))
        } else {
            false
        }
    }

    pub async fn list_devices_async(&self) -> Result<Vec<DeviceSummary>> {
        let (devices, _) = self.list_devices_and_statuses_async().await?;
        Ok(devices)
    }

    pub fn list_devices(&self) -> Result<Vec<DeviceSummary>> {
        let mut cmd = Command::new(&self.adb_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdin(std::process::Stdio::null());
        let output = cmd.arg("devices").arg("-l").output().context("Failed to execute adb devices")?;
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(Self::parse_devices_list_text(&text))
    }

    pub fn parse_devices_list_text(text: &str) -> Vec<DeviceSummary> {
        let mut devices = Vec::new();
        for line in text.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('*')) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[1] == "device" {
                let serial = parts[0].to_string();
                let model = parts[2..].iter().find_map(|p| p.strip_prefix("model:")).map(|m| m.replace('_', " ")).unwrap_or_else(|| "Android Device".to_string());
                devices.push(DeviceSummary { serial, model, is_connected: true });
            }
        }
        let direct_tcp_models: std::collections::HashSet<String> = devices
            .iter()
            .filter(|d| !d.serial.contains("_adb-tls-connect._tcp") && d.serial.contains(':'))
            .map(|d| d.model.to_lowercase())
            .collect();
        let has_single_direct_match = devices
            .iter()
            .filter(|d| !d.serial.contains("_adb-tls-connect._tcp"))
            .count()
            == 1
            && devices
                .iter()
                .filter(|d| d.serial.contains("_adb-tls-connect._tcp"))
                .count()
                == 1
            && devices
                .iter()
                .map(|d| d.model.to_lowercase())
                .collect::<std::collections::HashSet<_>>()
                .len()
                == 1;
        if !direct_tcp_models.is_empty() || has_single_direct_match {
            devices.retain(|d| {
                if !d.serial.contains("_adb-tls-connect._tcp") {
                    return true;
                }
                if has_single_direct_match {
                    return false;
                }
                !direct_tcp_models.contains(&d.model.to_lowercase())
            });
        }
        devices.sort_by_key(|d| {
            if d.serial.contains(':') || d.serial.contains('.') { 1 } else { 0 }
        });
        devices
    }

    pub async fn get_device_info(&self, serial: &str) -> DeviceInfo {
        let mut info = DeviceInfo { is_connected: true, serial: serial.to_string(), ..Default::default() };

        // Requête groupée haute performance : "; true" garantit que les sysfs absents (Wi-Fi, Android 15+)
        // ne provoquent jamais d'exit code 1 qui annulerait getprop / wm size / android_id.
        let batch_cmd = "getprop; echo '===DTSYNC_SPLIT==='; wm size; echo '===DTSYNC_SPLIT==='; wm density; echo '===DTSYNC_SPLIT==='; settings get secure android_id; echo '===DTSYNC_SPLIT==='; cat /sys/class/android_usb/android0/speed 2>/dev/null; true";
        let batch_out = self.shell_async(serial, &[batch_cmd]).await.unwrap_or_default();
        let sections: Vec<&str> = batch_out.split("===DTSYNC_SPLIT===").collect();

        // Section 0 : propriétés getprop
        let mut props = std::collections::HashMap::new();
        if let Some(prop_text) = sections.first() {
            for line in prop_text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('[') && trimmed.ends_with(']')
                    && let Some(sep) = trimmed.find("]: [") {
                        let k = &trimmed[1..sep];
                        let v = &trimmed[sep + 4..trimmed.len() - 1];
                        props.insert(k, v);
                }
            }
        }

        // Section 3 : Identifiant matériel unique persistant
        let android_id = sections.get(3).map(|s| s.trim()).unwrap_or_default();
        let hw_prop = props.get("ro.serialno").copied().unwrap_or_default();
        let boot_prop = props.get("ro.boot.serialno").copied().unwrap_or_default();
        let hw_serial = if !android_id.is_empty() && android_id != "null" && android_id != "unknown" {
            android_id.to_string()
        } else if !hw_prop.is_empty() && hw_prop != "unknown" {
            hw_prop.to_string()
        } else if !boot_prop.is_empty() && boot_prop != "unknown" {
            boot_prop.to_string()
        } else if !serial.contains(':') && !serial.contains("_adb-tls-connect") {
            serial.to_string()
        } else {
            String::new()
        };
        info.hw_serial = hw_serial;

        // Détection de l'adresse IP Wi-Fi
        let detected_ip = if serial.contains(':') {
            serial.split(':').next().unwrap_or_default().to_string()
        } else {
            self.detect_wifi_ip(serial).await.unwrap_or_default()
        };
        info.wifi_ip = detected_ip;

        let mfg = props.get("ro.product.manufacturer").copied().unwrap_or_default();
        let brand = props.get("ro.product.brand").copied().unwrap_or_default();
        info.manufacturer = normalize_manufacturer(mfg, brand);

        let raw_m = props.get("ro.product.model").copied().unwrap_or("Appareil").trim().replace('_', " ");
        info.model = match raw_m.as_str() {
            "SM-X920" | "SM-X926B" | "SM-X926N" => "Galaxy Tab S10 Ultra",
            "SM-X910" | "SM-X916B" => "Galaxy Tab S9 Ultra",
            "SM-X820" | "SM-X826B" => "Galaxy Tab S10+", "SM-X810" | "SM-X816B" => "Galaxy Tab S9+",
            "SM-X720" | "SM-X726B" => "Galaxy Tab S10", "SM-X710" | "SM-X716B" => "Galaxy Tab S9",
            "SM-S928B" | "SM-S928U" => "Galaxy S24 Ultra", "SM-S918B" | "SM-S918U" => "Galaxy S23 Ultra",
            "23078PND5G" => "Xiaomi 13T Pro",
            _ => raw_m.as_str(),
        }.to_string();

        if let Some(ver) = props.get("ro.build.version.release") {
            let v = ver.trim();
            if !v.is_empty() { info.android_version = format!("Android {}", v); }
        }

        let mut is_tab = props.get("ro.build.characteristics").map(|c| c.to_lowercase().contains("tablet")).unwrap_or(false);
        let mut w: u32 = 0; let mut h: u32 = 0; let mut dpi: u32 = 0;

        // Section 1 : wm size
        if let Some(wm_size) = sections.get(1) {
            for line in wm_size.lines().filter_map(|l| l.find("Physical size:").map(|i| l[i + 14..].trim())) {
                let p: Vec<&str> = line.split('x').collect();
                if p.len() == 2 { w = p[0].trim().parse().unwrap_or(0); h = p[1].trim().parse().unwrap_or(0); }
            }
        }

        // Section 2 : wm density
        if let Some(wm_d) = sections.get(2)
            && let Some(d_str) = wm_d.lines().find_map(|l| l.find("Physical density:").map(|i| l[i + 17..].trim())) {
                dpi = d_str.parse().unwrap_or(0);
        }

        if dpi > 0 && w > 0 && h > 0 {
            if (w.min(h) as f32 * 160.0) / (dpi as f32) >= 600.0 { is_tab = true; }
            info.resolution_summary = format!("{}x{} ({} DPI)", w, h, dpi);
        } else if w > 0 && h > 0 {
            info.resolution_summary = format!("{}x{}", w, h);
        }
        let lower_m = info.model.to_lowercase();
        if lower_m.contains("tab") || lower_m.contains("pad") { is_tab = true; }
        info.is_tablet = is_tab;
        info.form_factor = if is_tab { "Tablette" } else { "Téléphone" }.to_string();

        if serial.contains('.') || serial.contains(':') {
            info.connection_type = "Wi-Fi ADB".to_string();
        } else {
            let mut usb_type = "USB 3.0".to_string();
            // Section 4 : vitesse USB
            if let Some(s) = sections.get(4) {
                let sl = s.trim().to_lowercase();
                if sl.contains("high") { usb_type = "USB 2.0".to_string(); }
                else if sl.contains("super") { usb_type = "USB 3.0 (SuperSpeed)".to_string(); }
            }
            info.connection_type = usb_type;
        }
        info
    }
}

pub fn normalize_manufacturer(manufacturer: &str, brand: &str) -> String {
    let m = manufacturer.trim().to_lowercase();
    let b = brand.trim().to_lowercase();

    if b == "poco" || m == "poco" {
        return "POCO".to_string();
    }
    if b == "redmi" || m == "redmi" {
        return "Redmi".to_string();
    }
    if b == "realme" || m == "realme" {
        return "Realme".to_string();
    }
    if b == "honor" || m == "honor" {
        return "Honor".to_string();
    }

    match m.as_str() {
        "samsung" => return "Samsung".to_string(),
        "xiaomi" | "blackshark" => return "Xiaomi".to_string(),
        "oneplus" => return "OnePlus".to_string(),
        "oppo" => return "Oppo".to_string(),
        "huawei" => return "Huawei".to_string(),
        "google" => return "Google".to_string(),
        "motorola" | "moto" => return "Motorola".to_string(),
        "sony" => return "Sony".to_string(),
        "asus" | "rog" => return "ASUS".to_string(),
        "vivo" | "iqoo" => return "Vivo".to_string(),
        "lenovo" => return "Lenovo".to_string(),
        _ => {}
    }

    match b.as_str() {
        "samsung" => return "Samsung".to_string(),
        "xiaomi" | "blackshark" => return "Xiaomi".to_string(),
        "oneplus" => return "OnePlus".to_string(),
        "oppo" => return "Oppo".to_string(),
        "huawei" => return "Huawei".to_string(),
        "google" => return "Google".to_string(),
        "motorola" | "moto" => return "Motorola".to_string(),
        "sony" => return "Sony".to_string(),
        "asus" | "rog" => return "ASUS".to_string(),
        "vivo" | "iqoo" => return "Vivo".to_string(),
        "lenovo" => return "Lenovo".to_string(),
        _ => {}
    }

    if !m.is_empty() && m != "unknown" && m != "android" {
        let mut chars = m.chars();
        match chars.next() {
            None => "Android".to_string(),
            Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
        }
    } else if !b.is_empty() && b != "unknown" && b != "android" {
        let mut chars = b.chars();
        match chars.next() {
            None => "Android".to_string(),
            Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
        }
    } else {
        "Android".to_string()
    }
}
