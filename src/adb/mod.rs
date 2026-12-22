use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const ADB_TCP_ADDR: &str = "127.0.0.1:5037";
pub const ADB_SHELL_TCP_MAX_BYTES: usize = 1_048_576;

pub fn shell_output_has_error(out: &str) -> bool {
    out.contains("Failure")
        || out.contains("Error:")
        || out.contains("Exception")
        || out.contains("SecurityException")
}

pub(crate) fn verify_adb_before_spawn() -> Result<()> {
    crate::storage::verify_adb_companions_once()
}

pub(crate) fn configure_adb_tokio_cmd(
    cmd: &mut tokio::process::Command,
    allow_mdns_openscreen: bool,
) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.env("ADB_LIBUSB", "0");
    }
    cmd.stdin(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
    if allow_mdns_openscreen {
        cmd.env_remove("ADB_MDNS_OPENSCREEN");
    } else {
        cmd.env("ADB_MDNS_OPENSCREEN", "0");
    }
}

pub(crate) fn configure_adb_sync_cmd(cmd: &mut Command, allow_mdns_openscreen: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.env("ADB_LIBUSB", "0");
    }
    cmd.stdin(std::process::Stdio::null());
    cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
    if allow_mdns_openscreen {
        cmd.env_remove("ADB_MDNS_OPENSCREEN");
    } else {
        cmd.env("ADB_MDNS_OPENSCREEN", "0");
    }
}

pub(crate) async fn write_adb_tcp_packet(
    stream: &mut tokio::net::TcpStream,
    msg: &str,
) -> Result<()> {
    use tokio::io::AsyncWriteExt;
    if msg.len() > 0xffff {
        anyhow::bail!("ADB TCP packet too large: {} bytes", msg.len());
    }
    let pkt = format!("{:04x}{}", msg.len(), msg);
    stream.write_all(pkt.as_bytes()).await?;
    stream.flush().await?;
    Ok(())
}

pub(crate) async fn read_adb_tcp_status(stream: &mut tokio::net::TcpStream) -> Result<()> {
    use tokio::io::AsyncReadExt;
    let mut status = [0u8; 4];
    stream.read_exact(&mut status).await?;
    if &status == b"OKAY" {
        return Ok(());
    }
    if &status == b"FAIL" {
        let mut len_hex = [0u8; 4];
        stream.read_exact(&mut len_hex).await?;
        let len_str = std::str::from_utf8(&len_hex)
            .map_err(|_| anyhow::anyhow!("Invalid non-UTF8 ADB FAIL length header"))?;
        let err_len = usize::from_str_radix(len_str, 16)
            .map_err(|_| anyhow::anyhow!("Invalid hex ADB FAIL length: '{}'", len_str))?;
        let bounded = err_len.min(64 * 1024);
        let mut err_buf = vec![0u8; bounded];
        if bounded > 0 {
            stream.read_exact(&mut err_buf).await?;
        }
        anyhow::bail!(
            "ADB server returned FAIL: {}",
            String::from_utf8_lossy(&err_buf).trim()
        );
    }
    anyhow::bail!(
        "Unexpected ADB server status: {:?}",
        String::from_utf8_lossy(&status)
    );
}

pub mod commands;
pub mod device;
pub mod discovery;
pub mod packages;
pub mod recovery;
pub mod users;
pub mod vitals;
pub mod wifi;

pub use device::*;
pub use discovery::*;
pub use packages::*;
pub use users::*;
pub use vitals::*;
pub use wifi::*;

#[derive(Clone, Debug)]
pub struct AdbClient {
    pub adb_path: PathBuf,
}

/// Validates an Android application package name (`[a-zA-Z0-9._]`, starts with ASCII alphanumeric,
/// contains `.`, length 1..=192, no `..`, no `$`, no whitespace/shell metacharacters).
pub fn validate_package_name(package: &str) -> Result<()> {
    if package.is_empty() || package.len() > 192 {
        anyhow::bail!("Nom de package Android invalide (longueur) : '{}'", package);
    }
    if !package.contains('.') || package.contains("..") {
        anyhow::bail!("Nom de package Android invalide : '{}'", package);
    }
    let bytes = package.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        anyhow::bail!(
            "Nom de package Android invalide (premier caractère) : '{}'",
            package
        );
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'_')
    {
        anyhow::bail!(
            "Nom de package Android invalide (caractères interdits) : '{}'",
            package
        );
    }
    Ok(())
}

impl AdbClient {
    pub fn discover() -> Result<Self> {
        let adb_path = discovery::discover_adb_path()?;
        Ok(Self { adb_path })
    }

    pub fn absolute_adb_path(&self) -> std::path::PathBuf {
        if self.adb_path.is_absolute() {
            self.adb_path.clone()
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(&self.adb_path)
        } else {
            self.adb_path.clone()
        }
    }

    #[allow(dead_code)]
    pub fn shell(&self, serial: &str, args: &[&str]) -> Result<String> {
        verify_adb_before_spawn()?;
        let mut cmd = Command::new(&self.adb_path);
        configure_adb_sync_cmd(&mut cmd, false);
        if !serial.is_empty() {
            cmd.arg("-s").arg(serial);
        }
        cmd.arg("shell");
        for a in args {
            cmd.arg(a);
        }
        let output = crate::storage::run_sync_command_with_timeout(
            &mut cmd,
            std::time::Duration::from_secs(15),
            true,
        )
        .with_context(|| format!("Failed to execute adb shell for serial {}", serial))?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let msg = if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else if !stdout.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                format!("Exit code: {:?}", output.status.code())
            };
            anyhow::bail!("adb shell failed: {}", msg);
        }
        Ok(stdout)
    }

    pub async fn shell_tcp_addr(
        addr: &str,
        serial: &str,
        cmd: &str,
        timeout: std::time::Duration,
        max_bytes: usize,
    ) -> Result<String> {
        use tokio::io::AsyncReadExt;

        let ser = serial.trim();
        if ser.is_empty() {
            anyhow::bail!("ADB TCP shell requires a non-empty serial");
        }
        if cmd.trim().is_empty() {
            anyhow::bail!("ADB TCP shell requires a non-empty command");
        }

        let fut = async {
            let mut stream = tokio::net::TcpStream::connect(addr).await?;
            let _ = stream.set_nodelay(true);
            write_adb_tcp_packet(&mut stream, &format!("host:transport:{}", ser)).await?;
            read_adb_tcp_status(&mut stream).await?;
            write_adb_tcp_packet(&mut stream, &format!("shell:{}", cmd)).await?;
            read_adb_tcp_status(&mut stream).await?;

            let mut out = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let n = stream.read(&mut chunk).await?;
                if n == 0 {
                    break;
                }
                if out.len().saturating_add(n) > max_bytes {
                    anyhow::bail!(
                        "ADB TCP shell output exceeded {} bytes limit",
                        max_bytes
                    );
                }
                out.extend_from_slice(&chunk[..n]);
            }
            Ok::<String, anyhow::Error>(String::from_utf8_lossy(&out).into_owned())
        };

        tokio::time::timeout(timeout, fut)
            .await
            .map_err(|_| anyhow::anyhow!("Timeout executing adb TCP shell for serial {}", ser))?
    }

    pub async fn shell_with_tcp_addr_or_fallback(
        &self,
        tcp_addr: &str,
        serial: &str,
        args: &[&str],
    ) -> Result<String> {
        if !serial.trim().is_empty() && !args.is_empty() {
            // Match exact `adb shell` wire semantics: join args with spaces so single-arg
            // batched shell scripts (`&["cmd1; cmd2"]`) execute through `/system/bin/sh -c`.
            let cmd_str = args.join(" ");
            match Self::shell_tcp_addr(
                tcp_addr,
                serial,
                &cmd_str,
                std::time::Duration::from_secs(15),
                ADB_SHELL_TCP_MAX_BYTES,
            )
            .await
            {
                Ok(out) => return Ok(out),
                Err(e) => {
                    let msg = e.to_string();
                    // Never double a 15s timeout or retry oversized/offline failures via subprocess
                    if msg.starts_with("Timeout ")
                        || msg.contains("exceeded ")
                        || msg.contains("offline")
                        || msg.contains("not found")
                    {
                        return Err(e);
                    }
                }
            }
        }
        self.shell_subprocess_async(serial, args).await
    }

    pub(crate) async fn shell_subprocess_async(&self, serial: &str, args: &[&str]) -> Result<String> {
        verify_adb_before_spawn()?;
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        configure_adb_tokio_cmd(&mut cmd, false);
        if !serial.is_empty() {
            cmd.arg("-s").arg(serial);
        }
        cmd.arg("shell");
        for a in args {
            cmd.arg(a);
        }
        let output = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
            .await
            .map_err(|_| anyhow::anyhow!("Timeout executing adb shell for serial {}", serial))?
            .with_context(|| format!("Failed to execute adb shell async for serial {}", serial))?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();

        if !output.status.success() {
            let msg = if !stderr.is_empty() {
                stderr.trim().to_string()
            } else if !stdout.is_empty() {
                stdout.trim().to_string()
            } else {
                format!("Exit code: {:?}", output.status.code())
            };
            anyhow::bail!("adb shell failed: {}", msg);
        }

        Ok(stdout)
    }

    pub async fn shell_checked_async(&self, serial: &str, args: &[&str]) -> Result<String> {
        let out = self.shell_subprocess_async(serial, args).await?;
        if shell_output_has_error(&out) {
            anyhow::bail!("adb shell failed: {}", out.trim());
        }
        Ok(out)
    }

    pub async fn shell_async(&self, serial: &str, args: &[&str]) -> Result<String> {
        self.shell_with_tcp_addr_or_fallback(ADB_TCP_ADDR, serial, args).await
    }

    pub async fn run_async_with_timeout(&self, args: &[&str], timeout_dur: std::time::Duration) -> Result<String> {
        verify_adb_before_spawn()?;
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        configure_adb_tokio_cmd(&mut cmd, false);
        for a in args {
            cmd.arg(a);
        }
        let output = tokio::time::timeout(timeout_dur, cmd.output())
            .await
            .map_err(|_| anyhow::anyhow!("Timeout executing adb async ({:?})", timeout_dur))?
            .with_context(|| "Failed to execute adb async")?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();

        if !output.status.success() {
            let msg = if !stderr.is_empty() {
                stderr.trim().to_string()
            } else if !stdout.is_empty() {
                stdout.trim().to_string()
            } else {
                format!("Exit code: {:?}", output.status.code())
            };
            anyhow::bail!("adb command failed: {}", msg);
        }

        Ok(stdout)
    }
}
