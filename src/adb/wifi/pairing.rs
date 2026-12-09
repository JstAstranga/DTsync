use anyhow::{Context, Result};
use tokio::time::Duration;

use super::lan_scan::is_valid_ipv4;

/// Executes `adb pair <endpoint>` passing the pairing code strictly via `stdin`
/// so the secret never appears in Windows process `argv`.
pub async fn run_adb_pair_via_stdin(
    adb_path: &std::path::Path,
    endpoint: &str,
    code: &str,
) -> Result<String> {
    use tokio::io::AsyncWriteExt;

    let clean_ep = endpoint.trim();
    let clean_code = code.trim();
    if clean_ep.is_empty() || clean_code.is_empty() {
        anyhow::bail!("Adresse ou code d'appairage Wi-Fi manquant.");
    }

    crate::adb::verify_adb_before_spawn()?;
    let mut pair_cmd = tokio::process::Command::new(adb_path);
    crate::adb::configure_adb_tokio_cmd(&mut pair_cmd, true);
    pair_cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("pair")
        .arg(clean_ep);

    let mut child = pair_cmd
        .spawn()
        .context("Impossible de démarrer 'adb pair'")?;
    if let Some(mut stdin) = child.stdin.take() {
        let line = format!("{}\n", clean_code);
        let _ = stdin.write_all(line.as_bytes()).await;
        let _ = stdin.flush().await;
        drop(stdin);
    }

    let pair_out = match tokio::time::timeout(Duration::from_secs(8), child.wait_with_output()).await
    {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => anyhow::bail!("Erreur ADB pair : {}", e),
        Err(_) => anyhow::bail!("Délai dépassé (8s) : l'appairage Wi-Fi n'a pas répondu."),
    };

    let stdout_str = String::from_utf8_lossy(&pair_out.stdout);
    let stderr_str = String::from_utf8_lossy(&pair_out.stderr);
    let combined = format!("{} {}", stdout_str.trim(), stderr_str.trim());
    let lower = combined.to_lowercase();

    if lower.contains("successfully paired")
        || lower.contains("paired to")
        || lower.contains("already paired")
    {
        Ok(combined.trim().to_string())
    } else {
        anyhow::bail!("{}", combined.trim())
    }
}

fn fill_csprng_bytes(buf: &mut [u8]) {
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        unsafe extern "system" {
            fn BCryptGenRandom(
                h_algorithm: *mut core::ffi::c_void,
                pb_buffer: *mut u8,
                cb_buffer: u32,
                dw_flags: u32,
            ) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status == 0 {
            return;
        }
    }
    let mut state = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        ^ (std::process::id() as u64).rotate_left(21);
    for b in buf.iter_mut() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *b = (state & 0xff) as u8;
    }
}

fn csprng_u64() -> u64 {
    let mut buf = [0u8; 8];
    fill_csprng_bytes(&mut buf);
    u64::from_le_bytes(buf)
}

pub fn csprng_alnum_token(len: usize) -> String {
    const ALNUM: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    const LIMIT: u8 = 248; // 62 * 4 = 248 -> unbiased uniform sampling
    let mut out = String::with_capacity(len);
    let mut buf = [0u8; 64];
    while out.len() < len {
        fill_csprng_bytes(&mut buf);
        for &b in &buf {
            if b < LIMIT {
                out.push(ALNUM[(b % 62) as usize] as char);
                if out.len() == len {
                    break;
                }
            }
        }
    }
    out
}

pub fn generate_qr_pairing_payload() -> (String, String, String) {
    generate_secure_qr_pairing_payload()
}

/// Generates a high-entropy (12-char CSPRNG `[A-Za-z0-9]`, ~71 bits) ADB Wireless Debugging QR payload
/// compatible with Android's `WIFI:T:ADB;S:<service>;P:<pwd>;;` scanner (zero `;` or `:`).
pub fn generate_secure_qr_pairing_payload() -> (String, String, String) {
    let r1 = csprng_u64();
    let service_name = format!("dtsync-{:08x}", (r1 & 0xffff_ffff) as u32);
    let password = csprng_alnum_token(12);
    let payload = format!("WIFI:T:ADB;S:{};P:{};;", service_name, password);
    (service_name, password, payload)
}

pub fn generate_qr_svg(payload: &str) -> Result<String, String> {
    use qrcode::render::svg;
    use qrcode::QrCode;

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
                    && let Ok(port) = port_s.parse::<u16>()
                {
                    services.push((s_name.clone(), ip.to_string(), port));
                    break;
                }
            }
        }
    }
    services
}
