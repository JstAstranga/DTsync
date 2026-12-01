use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Moves an unreadable JSON configuration file aside so the caller can recover cleanly.
pub fn archive_corrupt_file(path: &Path) {
    let bak = if path.extension().and_then(|e| e.to_str()) == Some("json") {
        path.with_extension("json.corrupt")
    } else {
        let mut s = OsString::from(path.as_os_str());
        s.push(".corrupt");
        PathBuf::from(s)
    };
    let _ = std::fs::rename(path, bak);
}

/// Atomically writes text to `path` via a sibling `.tmp` file in the same directory.
pub fn atomic_write_str(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut tmp_os = OsString::from(path.as_os_str());
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);
    std::fs::write(&tmp_path, content)?;
    if std::fs::rename(&tmp_path, path).is_err() {
        std::fs::write(path, content)?;
        let _ = std::fs::remove_file(&tmp_path);
    }
    Ok(())
}

/// Resolves `%SystemRoot%\System32\<exe_name>` so Windows system tools never hit a hijacked PATH binary.
pub fn resolve_system32_exe(exe_name: &str) -> PathBuf {
    std::env::var("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join(exe_name))
        .ok()
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(exe_name))
}

/// Resolves and caches `%SystemRoot%\System32\curl.exe` so network calls never hit a hijacked PATH binary.
pub fn resolve_system32_curl() -> &'static PathBuf {
    static CURL_PATH: OnceLock<PathBuf> = OnceLock::new();
    CURL_PATH.get_or_init(|| resolve_system32_exe("curl.exe"))
}

/// Executes a synchronous `Command` hidden (`CREATE_NO_WINDOW`, `stdin=null`) with a strict wall-clock timeout.
pub fn run_sync_command_with_timeout(
    cmd: &mut Command,
    timeout: Duration,
    capture_stdout: bool,
) -> std::io::Result<Output> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(Stdio::null());
    if capture_stdout {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }

    let mut child = cmd.spawn()?;
    let stdout_handle = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = stdout_handle {
                let _ = h.join();
            }
            if let Some(h) = stderr_handle {
                let _ = h.join();
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("Command timed out after {:?}", timeout),
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let stdout = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    Ok(Output {
        status,
        stdout,
        stderr,
    })
}
