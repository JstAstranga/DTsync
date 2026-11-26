use anyhow::Result;
use std::path::PathBuf;

fn clean_path(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

pub fn discover_adb_path() -> Result<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("tools").join("adb.exe"));
            candidates.push(exe_dir.join("tools").join("platform-tools").join("adb.exe"));
            candidates.push(exe_dir.join("adb.exe"));
            if let Some(project_root) = exe_dir.parent().and_then(|p| p.parent()) {
                candidates.push(project_root.join("tools").join("adb.exe"));
            }
        }

    // Absolute working directory candidates
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("tools").join("adb.exe"));
        candidates.push(cwd.join("tools").join("platform-tools").join("adb.exe"));
        candidates.push(cwd.join("adb.exe"));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("tools").join("adb.exe"));
        }
    }

    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dtsync_base = PathBuf::from(&local_appdata).join("DTSync").join("tools");
        candidates.push(dtsync_base.join("adb.exe"));
        candidates.push(dtsync_base.join("platform-tools").join("adb.exe"));

        let dthub_base = PathBuf::from(&local_appdata).join("DtHub").join("tools");
        candidates.push(dthub_base.join("platform-tools-37.0.1").join("platform-tools").join("adb.exe"));
        candidates.push(dthub_base.join("scrcpy-5.0.1").join("scrcpy-win64-v5.0.1").join("adb.exe"));
    }

    for c in &candidates {
        if c.exists() {
            let canon = c.canonicalize().map(clean_path).unwrap_or_else(|_| c.clone());
            return Ok(canon);
        }
    }

    // Fallback to absolute PATH resolution or adb.exe
    Ok(PathBuf::from("adb.exe"))
}
