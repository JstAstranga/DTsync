use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub mod commands;
pub mod device;
pub mod discovery;
pub mod oauth;
pub mod packages;
pub mod users;
pub mod vitals;
pub mod wifi;

pub use device::*;
pub use discovery::*;
pub use oauth::*;
pub use packages::*;
pub use users::*;
pub use vitals::*;
pub use wifi::*;

#[derive(Clone, Debug)]
pub struct AdbClient {
    pub adb_path: PathBuf,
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
        let mut cmd = Command::new(&self.adb_path);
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

    pub async fn shell_async(&self, serial: &str, args: &[&str]) -> Result<String> {
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdin(std::process::Stdio::null());
        cmd.kill_on_drop(true);
        cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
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

    pub async fn run_async(&self, args: &[&str]) -> Result<String> {
        self.run_async_with_timeout(args, std::time::Duration::from_secs(20)).await
    }

    pub async fn run_async_with_timeout(&self, args: &[&str], timeout_dur: std::time::Duration) -> Result<String> {
        let mut cmd = tokio::process::Command::new(&self.adb_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdin(std::process::Stdio::null());
        cmd.kill_on_drop(true);
        cmd.env("ADB_MDNS_AUTO_CONNECT", "0");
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
