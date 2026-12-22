use anyhow::{Context, Result};
use tokio::time::{sleep, Duration};

use super::AdbClient;

pub mod lan_scan;
pub mod pairing;
pub mod saved_devices;

pub use lan_scan::*;
pub use pairing::*;
pub use saved_devices::*;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn is_adb_connect_success(combined_lower: &str) -> bool {
    (combined_lower.contains("connected to") || combined_lower.contains("already connected"))
        && !combined_lower.contains("unable to connect")
        && !combined_lower.contains("failed")
}

impl AdbClient {
    async fn detect_wlan0_ip(&self, target_serial: &str) -> Option<String> {
        if let Ok(route_out) = self.shell_async(target_serial, &["ip", "route"]).await
            && let Some(ip) = extract_ip_from_route(&route_out)
        {
            return Some(ip);
        }
        if let Ok(addr_out) = self
            .shell_async(target_serial, &["ip", "-f", "inet", "addr", "show", "wlan0"])
            .await
            && let Some(ip) = extract_ip_from_ip_addr(&addr_out)
        {
            return Some(ip);
        }
        if let Ok(prop_out) = self
            .shell_async(target_serial, &["getprop", "dhcp.wlan0.ipaddress"])
            .await
        {
            let trimmed = prop_out.trim();
            if is_valid_ipv4(trimmed) {
                return Some(trimmed.to_string());
            }
        }
        None
    }

    async fn try_adb_connect_raw(
        &self,
        endpoint: &str,
        timeout_secs: u64,
    ) -> std::result::Result<Result<String, String>, anyhow::Error> {
        super::verify_adb_before_spawn()?;
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        super::configure_adb_tokio_cmd(&mut cmd, false);
        cmd.arg("connect").arg(endpoint);
        match tokio::time::timeout(Duration::from_secs(timeout_secs), cmd.output()).await {
            Ok(Ok(out)) => {
                let stdout_str = String::from_utf8_lossy(&out.stdout);
                let stderr_str = String::from_utf8_lossy(&out.stderr);
                let combined = format!("{} {}", stdout_str.trim(), stderr_str.trim());
                if is_adb_connect_success(&combined.to_lowercase()) {
                    Ok(Ok(combined))
                } else {
                    Ok(Err(combined))
                }
            }
            Ok(Err(e)) => Err(e.into()),
            Err(_) => Ok(Err(format!(
                "Délai dépassé ({}s) : l'appareil {} ne répond pas sur ce port Wi-Fi.",
                timeout_secs, endpoint
            ))),
        }
    }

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

        let ip = match self.detect_wlan0_ip(&target_serial).await {
            Some(ip) => ip,
            None => anyhow::bail!(
                "Impossible de détecter l'adresse IP Wi-Fi de la tablette. Vérifiez que la tablette est connectée au même réseau Wi-Fi."
            ),
        };

        super::verify_adb_before_spawn()?;
        let mut tcpip_cmd = tokio::process::Command::new(&self.adb_path);
        super::configure_adb_tokio_cmd(&mut tcpip_cmd, false);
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
            match self.try_adb_connect_raw(&target_endpoint, 6).await {
                Ok(Ok(_)) => {
                    save_last_wifi_ip(&target_endpoint);
                    return Ok(target_endpoint);
                }
                Ok(Err(err_str)) => {
                    last_err = err_str;
                }
                Err(e) => {
                    return Err(e).context("Échec de la commande 'adb connect'");
                }
            }
        }

        anyhow::bail!(
            "Échec de connexion Wi-Fi à {} : {}",
            target_endpoint,
            last_err.trim()
        )
    }

    pub async fn connect_wifi_endpoint(&self, endpoint: &str) -> Result<String> {
        let ep = endpoint.trim();
        let target = if ep.contains(':') {
            ep.to_string()
        } else {
            format!("{}:5555", ep)
        };

        let combined = match self.try_adb_connect_raw(&target, 4).await {
            Ok(Ok(_)) => {
                save_last_wifi_ip(&target);
                return Ok(target);
            }
            Ok(Err(err_str)) => err_str,
            Err(e) => anyhow::bail!("Erreur ADB connect : {}", e),
        };

        // Tenter une résolution automatique via mDNS ou :5555 si le port dynamique a changé ou expiré (Android 11+)
        let target_ip = target.split(':').next().unwrap_or(&target).trim();
        let failed_port = target.split(':').nth(1).and_then(|p| p.parse::<u16>().ok());

        if is_valid_ipv4(target_ip) {
            super::verify_adb_before_spawn()?;
            let mut mdns_cmd = tokio::process::Command::new(&self.adb_path);
            super::configure_adb_tokio_cmd(&mut mdns_cmd, true);
            mdns_cmd.arg("mdns").arg("services");
            if let Ok(Ok(m_out)) =
                tokio::time::timeout(Duration::from_secs(3), mdns_cmd.output()).await
            {
                let m_txt = String::from_utf8_lossy(&m_out.stdout);
                let mut candidate_ports: Vec<u16> = Vec::new();

                for line in m_txt.lines().rev() {
                    if line.contains(target_ip)
                        && (line.contains("_adb-tls-connect") || line.contains("_adb."))
                    {
                        for part in line.split_whitespace() {
                            if let Some((ip, p_str)) = part.split_once(':')
                                && ip == target_ip
                                && let Ok(p_num) = p_str.parse::<u16>()
                                && !candidate_ports.contains(&p_num)
                                && Some(p_num) != failed_port
                            {
                                candidate_ports.push(p_num);
                            }
                        }
                    }
                }

                if failed_port != Some(5555) && !candidate_ports.contains(&5555) {
                    candidate_ports.push(5555);
                }

                for cand_port in candidate_ports {
                    let new_target = format!("{}:{}", target_ip, cand_port);
                    if let Ok(Ok(_)) = self.try_adb_connect_raw(&new_target, 3).await {
                        save_last_wifi_ip(&new_target);
                        return Ok(new_target);
                    }
                }
            }
        }

        anyhow::bail!("{}", combined.trim())
    }

    pub async fn pair_wireless_device(&self, endpoint: &str, code: &str) -> Result<String> {
        run_adb_pair_via_stdin(&self.adb_path, endpoint, code).await
    }

    pub async fn try_auto_reconnect(&self) -> Option<String> {
        if let Some(last_ip) = load_last_wifi_ip()
            && let Ok(ep) = self.connect_wifi_endpoint(&last_ip).await
        {
            return Some(ep);
        }

        None
    }

    pub async fn disable_wifi_mode(&self, endpoint: Option<&str>) -> Result<String> {
        let ep_trimmed = endpoint.map(str::trim).filter(|s| !s.is_empty());
        let pre_statuses = self
            .list_devices_and_statuses_tcp_or_fallback_async()
            .await
            .map(|(_, s)| s)
            .unwrap_or_default();
        let has_online_usb = pre_statuses
            .iter()
            .any(|(s, st)| st == "device" && Self::is_usb_serial(s));
        if let Some(ep) = ep_trimmed
            && !has_online_usb
            && pre_statuses
                .iter()
                .any(|(s, st)| st == "device" && s == ep)
        {
            let _ = self.switch_device_to_usb_mode(ep).await;
        }

        super::verify_adb_before_spawn()?;
        let mut disc_cmd = tokio::process::Command::new(&self.adb_path);
        super::configure_adb_tokio_cmd(&mut disc_cmd, false);
        disc_cmd.arg("disconnect");
        if let Some(trimmed) = ep_trimmed {
            disc_cmd.arg(trimmed);
        }
        let output = tokio::time::timeout(Duration::from_secs(4), disc_cmd.output())
            .await
            .map_err(|_| anyhow::anyhow!("Délai dépassé lors de 'adb disconnect'"))?
            .context("Échec de la commande 'adb disconnect'")?;
        let stdout_str = String::from_utf8_lossy(&output.stdout);
        let stderr_str = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{} {}", stdout_str.trim(), stderr_str.trim())
            .trim()
            .to_string();

        if let Some(ep) = ep_trimmed
            && let Some(ip) = ep.split(':').next()
        {
            let trimmed_ip = ip.trim();
            if is_valid_ipv4(trimmed_ip) && trimmed_ip != ep {
                let mut bare_cmd = tokio::process::Command::new(&self.adb_path);
                super::configure_adb_tokio_cmd(&mut bare_cmd, false);
                bare_cmd.arg("disconnect").arg(trimmed_ip);
                let _ = tokio::time::timeout(Duration::from_secs(3), bare_cmd.output()).await;
            }
        }

        // Only force USB mode when no specific Wi-Fi endpoint was targeted, so disconnecting
        // one Wi-Fi tablet never resets `adbd` on an unrelated USB-connected tablet.
        if ep_trimmed.is_none() {
            let post_statuses = self
                .list_devices_and_statuses_tcp_or_fallback_async()
                .await
                .map(|(_, s)| s)
                .unwrap_or_default();
            let usb_targets: Vec<String> = post_statuses
                .into_iter()
                .filter(|(s, st)| st == "device" && Self::is_usb_serial(s))
                .map(|(s, _)| s)
                .collect();
            if usb_targets.len() == 1 {
                let _ = self.switch_device_to_usb_mode(&usb_targets[0]).await;
            }
        }

        Ok(if combined.is_empty() {
            "Déconnexion Wi-Fi effectuée".to_string()
        } else {
            combined
        })
    }

    async fn switch_device_to_usb_mode(&self, serial: &str) -> Result<()> {
        super::verify_adb_before_spawn()?;
        let mut usb_cmd = tokio::process::Command::new(&self.adb_path);
        super::configure_adb_tokio_cmd(&mut usb_cmd, false);
        usb_cmd.args(["-s", serial, "usb"]);
        let _ = tokio::time::timeout(Duration::from_secs(3), usb_cmd.output()).await;
        Ok(())
    }

    pub async fn detect_wifi_ip(&self, serial: &str) -> Option<String> {
        let target_serial = if serial.is_empty() {
            let devs = self.list_devices_async().await.unwrap_or_default();
            devs.first().map(|d| d.serial.clone()).unwrap_or_default()
        } else {
            serial.to_string()
        };

        if target_serial.contains(':') {
            return target_serial.split(':').next().map(|s| s.to_string());
        }

        if !target_serial.is_empty()
            && let Some(ip) = self.detect_wlan0_ip(&target_serial).await
        {
            return Some(ip);
        }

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

        if let Ok(arp_exe) = crate::storage::resolve_system32_exe_checked("arp.exe") {
            let mut arp_cmd = tokio::process::Command::new(arp_exe);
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
        }

        let mdns_list = if super::verify_adb_before_spawn().is_ok() {
            let mut mdns_cmd = tokio::process::Command::new(&self.adb_path);
            super::configure_adb_tokio_cmd(&mut mdns_cmd, true);
            mdns_cmd.arg("mdns").arg("services");
            if let Ok(Ok(out)) =
                tokio::time::timeout(Duration::from_secs(3), mdns_cmd.output()).await
            {
                let stdout = String::from_utf8_lossy(&out.stdout);
                parse_mdns_services(&stdout)
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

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
                candidates.push((
                    extra.clone(),
                    "Wi-Fi (Direct)".to_string(),
                    "Appareil Android".to_string(),
                ));
            }
        }

        let probe_sem = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
        let mut tasks = Vec::new();
        for (ip, mac, vendor) in candidates {
            if vendor.contains("Routeur")
                || vendor.contains("Apple")
                || ip.ends_with(".1")
                || ip.ends_with(".254")
            {
                continue;
            }

            let mdns_match = mdns_list.iter().find(|(_, m_ip, _)| m_ip == &ip).cloned();
            let sem_c = probe_sem.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = sem_c.acquire_owned().await.ok();
                let probe_target_5555 = format!("{}:5555", ip);
                let start = tokio::time::Instant::now();
                let port_5555_res = tokio::time::timeout(
                    Duration::from_millis(400),
                    tokio::net::TcpStream::connect(&probe_target_5555),
                )
                .await;

                let latency = start.elapsed().as_millis() as u64;

                let (is_alive, is_adb_open, adb_port, status_text, mdns_name) =
                    match port_5555_res {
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
                                )
                                .await;
                                if let Ok(Ok(_stream)) = m_res {
                                    (
                                        true,
                                        true,
                                        m_port,
                                        format!("🟢 Débogage sans fil actif (Port {})", m_port),
                                        Some(m_name),
                                    )
                                } else {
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
                    if clean.to_lowercase().contains("samsung")
                        || clean.to_lowercase().contains("galaxy")
                        || clean.starts_with("SM-")
                    {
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
                    latency_ms: if is_alive {
                        Some(latency.clamp(4, 999))
                    } else {
                        None
                    },
                    status: status_text,
                }
            }));
        }

        let mut results = Vec::new();
        for t in tasks {
            if let Ok(res) = t.await
                && res.latency_ms.is_some()
                && !res.vendor.contains("Routeur")
                && !res.vendor.contains("Apple")
                && !res.vendor.contains("Passerelle")
            {
                results.push(res);
            }
        }

        results.sort_by(|a, b| {
            b.is_adb_open.cmp(&a.is_adb_open).then_with(|| {
                let a_prio = a.vendor.contains("Samsung") || a.mdns_name.is_some();
                let b_prio = b.vendor.contains("Samsung") || b.mdns_name.is_some();
                b_prio.cmp(&a_prio)
            })
        });

        results
    }
}
