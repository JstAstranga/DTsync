use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Resolves a DTSync configuration file path inside `%LOCALAPPDATA%\DTSync` (creating the folder),
/// using an isolated PID-scoped temp directory during test execution.
pub fn is_test_binary_process() -> bool {
    cfg!(test)
        || std::env::current_exe().ok().is_some_and(|p| {
            let file_match = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .is_some_and(|n| {
                    n.starts_with("unit_tests")
                        || n.starts_with("dtsync-")
                        || n.starts_with("m1_")
                        || n.starts_with("m2_")
                        || n.starts_with("m3_")
                        || n.starts_with("m4_")
                        || n.starts_with("m5_")
                        || n.starts_with("adb_wifi_tests")
                        || n.starts_with("scrcpy_builder_tests")
                        || n.starts_with("window_focus_tiling_tests")
                        || n.starts_with("storage_security_tests")
                        || n.starts_with("settings_teams_tests")
                });
            let in_deps = p
                .parent()
                .and_then(|d| d.file_name())
                .is_some_and(|d| d == "deps");
            file_match || in_deps
        })
}

pub fn dtsync_config_path(file_name: &str, use_tools_fallback: bool) -> PathBuf {
    if is_test_binary_process() {
        let dir = std::env::temp_dir().join(format!("DTSync_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        return dir.join(file_name);
    }
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_appdata).join("DTSync");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join(file_name);
    }
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        if use_tools_fallback {
            let exe_tools = exe_dir.join("tools");
            if exe_tools.is_dir() {
                return exe_tools.join(file_name);
            }
        }
        return exe_dir.join(file_name);
    }
    PathBuf::from(file_name)
}

pub fn clean_windows_extended_path(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

/// Appends a length-prefixed PNG chunk with CRC32 checksum to `out`.
pub fn append_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(payload);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(chunk_type);
    hasher.update(payload);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

/// Converts days since 1970-01-01 to proleptic Gregorian `(year, month, day)`.
pub fn civil_from_days(z_in: i64) -> (i64, u32, u32) {
    let z = z_in + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    (y, m as u32, d as u32)
}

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

/// Reads and deserializes a JSON file, archiving it to `.corrupt` if malformed.
pub fn read_json_or_archive<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = std::fs::read_to_string(path).ok()?;
    match serde_json::from_str::<T>(&raw) {
        Ok(val) => Some(val),
        Err(_) => {
            archive_corrupt_file(path);
            None
        }
    }
}

/// Atomically writes raw bytes to `path` via a unique per-write sibling `.tmp` file in the same directory.
pub fn atomic_write_bytes(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut tmp_os = OsString::from(path.as_os_str());
    tmp_os.push(format!(".{}.{}.tmp", std::process::id(), seq));
    let tmp_path = PathBuf::from(tmp_os);
    let write_res = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(content)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Atomically writes text to `path` via a unique per-write sibling `.tmp` file in the same directory.
pub fn atomic_write_str(path: &Path, content: &str) -> std::io::Result<()> {
    atomic_write_bytes(path, content.as_bytes())
}

/// Resolves `%SystemRoot%\System32\<exe_name>` so Windows system tools never hit a hijacked PATH binary.
pub fn resolve_system32_exe(exe_name: &str) -> PathBuf {
    let sys_dir = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map(|root| PathBuf::from(root).join("System32"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"));
    sys_dir.join(exe_name.trim())
}

/// Strictly resolves `%SystemRoot%\System32\<exe_name>` (verifying `.is_file()`, zero PATH fallback).
pub fn resolve_system32_exe_checked(exe_name: &str) -> anyhow::Result<PathBuf> {
    let trimmed = exe_name.trim();
    if trimmed.is_empty() || trimmed.contains(['\\', '/', ':']) {
        anyhow::bail!("Nom d'exécutable système invalide : '{}'", exe_name);
    }
    let sys_dir = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map(|root| PathBuf::from(root).join("System32"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"));
    let candidate = sys_dir.join(trimmed);
    if !candidate.is_file() {
        anyhow::bail!(
            "Outil système requis introuvable dans System32 : {:?}",
            candidate
        );
    }
    Ok(candidate)
}

/// Strictly resolves `%SystemRoot%\System32\curl.exe` so network calls fail closed without PATH fallback.
pub fn resolve_system32_curl() -> anyhow::Result<PathBuf> {
    resolve_system32_exe_checked("curl.exe")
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

const PINNED_TOOLS_MANIFEST: &str = include_str!("portable-tools.sha256");

/// Returns the compile-time pinned `(sha256_hex, relative_path)` list embedded inside `DTSync.exe`.
pub fn pinned_tools_manifest_entries() -> Vec<(String, String)> {
    parse_tools_manifest(PINNED_TOOLS_MANIFEST).unwrap_or_default()
}

/// Computes SHA-256 digest via audited `sha2` crate (hardware SHA-NI accelerated when available).
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn digest_to_hex(digest: [u8; 32]) -> String {
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    hex
}

/// Computes lowercase 64-character SHA-256 hex digest (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    digest_to_hex(sha256_bytes(data))
}

/// Streams `path` in 64 KB chunks and returns its lowercase 64-character SHA-256 hex digest.
pub fn sha256_file(path: &Path) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path)
        .map_err(|e| anyhow::anyhow!("Impossible d'ouvrir {:?} pour SHA-256 : {}", path, e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    Ok(digest_to_hex(out))
}

fn normalize_manifest_rel(raw: &str) -> anyhow::Result<String> {
    let norm = raw.trim().replace('\\', "/");
    let norm = norm.strip_prefix("./").unwrap_or(&norm);
    if norm.is_empty()
        || norm.starts_with('/')
        || norm.contains(':')
        || norm.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        anyhow::bail!("Chemin relatif invalide dans manifest.sha256 : '{}'", raw);
    }
    Ok(norm.to_string())
}

/// Parses `<sha256_hex> *<relative_path>` or `<sha256_hex>  <relative_path>` entries.
pub fn parse_tools_manifest(raw: &str) -> anyhow::Result<Vec<(String, String)>> {
    let mut entries = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((hash_part, path_part)) = trimmed.split_once(char::is_whitespace) else {
            anyhow::bail!("Ligne invalide dans manifest.sha256 : '{}'", trimmed);
        };
        let hash_clean = hash_part.trim();
        if hash_clean.len() != 64 || !hash_clean.bytes().all(|b| b.is_ascii_hexdigit()) {
            anyhow::bail!("Empreinte SHA-256 invalide dans manifest.sha256 : '{}'", hash_clean);
        }
        let rel_raw = path_part.trim_start().strip_prefix('*').unwrap_or(path_part.trim_start());
        let rel = normalize_manifest_rel(rel_raw)?;
        entries.push((hash_clean.to_ascii_lowercase(), rel));
    }
    Ok(entries)
}

type CachedManifestMap = std::collections::HashMap<
    PathBuf,
    (u64, Option<std::time::SystemTime>, Vec<(String, String)>),
>;

/// Loads and parses `<tools_dir>/manifest.sha256`, caching the parsed entries by
/// `(canonical_path, file_len, mtime)` so repeated tool checks avoid redundant disk reads.
fn load_cached_tools_manifest(tools_dir: &Path) -> anyhow::Result<Vec<(String, String)>> {
    static MANIFEST_CACHE: OnceLock<std::sync::Mutex<CachedManifestMap>> = OnceLock::new();

    let manifest_path = tools_dir.join("manifest.sha256");
    let canon_manifest = manifest_path
        .canonicalize()
        .map(clean_windows_extended_path)
        .unwrap_or_else(|_| manifest_path.clone());
    let meta = std::fs::metadata(&canon_manifest).map_err(|e| {
        anyhow::anyhow!(
            "Manifeste d'intégrité tools/manifest.sha256 introuvable ou illisible dans {:?} ({})",
            tools_dir,
            e
        )
    })?;
    let file_len = meta.len();
    let mtime = meta.modified().ok();

    let cache = MANIFEST_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some((cached_len, cached_mtime, cached_entries)) = guard.get(&canon_manifest)
        && *cached_len == file_len
        && *cached_mtime == mtime
    {
        return Ok(cached_entries.clone());
    }

    let raw = std::fs::read_to_string(&canon_manifest).map_err(|e| {
        anyhow::anyhow!(
            "Manifeste d'intégrité tools/manifest.sha256 introuvable ou illisible dans {:?} ({})",
            tools_dir,
            e
        )
    })?;
    let entries = parse_tools_manifest(&raw)?;
    if entries.is_empty() {
        anyhow::bail!(
            "Le manifeste d'intégrité tools/manifest.sha256 est vide dans {:?}.",
            tools_dir
        );
    }

    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 32 {
            guard.clear();
        }
        guard.insert(canon_manifest, (file_len, mtime, entries.clone()));
    }
    Ok(entries)
}

/// Fast structural validation that `<tools_dir>/manifest.sha256` exists, parses cleanly,
/// and is non-empty (< 1 ms, without hashing every tool binary on startup).
pub fn verify_tools_manifest_structure(tools_dir: &Path) -> anyhow::Result<()> {
    let _ = load_cached_tools_manifest(tools_dir)?;
    Ok(())
}

/// Verifies every file listed in `<tools_dir>/manifest.sha256` against its SHA-256 digest.
pub fn verify_tools_manifest(tools_dir: &Path) -> anyhow::Result<()> {
    let entries = load_cached_tools_manifest(tools_dir)?;
    for (expected_hex, rel) in entries {
        let mut target = tools_dir.to_path_buf();
        for seg in rel.split('/') {
            target.push(seg);
        }
        if !target.is_file() {
            anyhow::bail!(
                "Outil requis manquant dans tools/ : '{}' (attendu dans {:?}).",
                rel,
                tools_dir
            );
        }
        let actual_hex = sha256_file(&target)?;
        if !actual_hex.eq_ignore_ascii_case(&expected_hex) {
            anyhow::bail!(
                "Vérification d'intégrité SHA-256 échouée pour tools/{} (attendu {}, obtenu {}).",
                rel,
                expected_hex,
                actual_hex
            );
        }
    }
    Ok(())
}

/// Verifies a specific tool binary against `<tools_dir>/manifest.sha256` AND, in Release production
/// builds, against the compile-time pinned hashes embedded inside `DTSync.exe`.
pub fn verify_tool_sha256(tools_dir: &Path, tool_path: &Path) -> anyhow::Result<()> {
    let is_prod = !cfg!(debug_assertions) && !is_test_binary_process();
    verify_tool_sha256_mode(tools_dir, tool_path, is_prod)?;
    if is_prod {
        let canon_dir = tools_dir
            .canonicalize()
            .map(clean_windows_extended_path)
            .unwrap_or_else(|_| tools_dir.to_path_buf());
        let canon_tool = tool_path
            .canonicalize()
            .map(clean_windows_extended_path)
            .unwrap_or_else(|_| tool_path.to_path_buf());
        if let Ok(rel_path) = canon_tool.strip_prefix(&canon_dir) {
            let rel_str = rel_path.to_string_lossy().replace('\\', "/");
            let pinned = pinned_tools_manifest_entries();
            if let Some((pinned_hex, _)) = pinned
                .iter()
                .find(|(_, entry_rel)| entry_rel.eq_ignore_ascii_case(&rel_str))
            {
                let actual = sha256_file(&canon_tool)?;
                if !actual.eq_ignore_ascii_case(pinned_hex) {
                    anyhow::bail!(
                        "Intégrité SHA-256 (empreinte intégrée) invalide pour tools/{} (attendu {}, obtenu {}).",
                        rel_str,
                        pinned_hex,
                        actual
                    );
                }
            }
        }
    }
    Ok(())
}

/// Verifies a specific tool binary against `<tools_dir>/manifest.sha256` with explicit manifest enforcement.
pub fn verify_tool_sha256_mode(
    tools_dir: &Path,
    tool_path: &Path,
    require_manifest: bool,
) -> anyhow::Result<()> {
    if !tool_path.is_file() {
        anyhow::bail!("Outil introuvable : {:?}", tool_path);
    }
    let manifest_path = tools_dir.join("manifest.sha256");
    if !manifest_path.exists() {
        if require_manifest {
            anyhow::bail!(
                "Manifeste d'intégrité tools/manifest.sha256 manquant dans {:?}.",
                tools_dir
            );
        }
        return Ok(());
    }

    let canon_dir = tools_dir
        .canonicalize()
        .map(clean_windows_extended_path)
        .unwrap_or_else(|_| tools_dir.to_path_buf());
    let canon_tool = tool_path
        .canonicalize()
        .map(clean_windows_extended_path)
        .unwrap_or_else(|_| tool_path.to_path_buf());
    let rel_path = canon_tool.strip_prefix(&canon_dir).map_err(|_| {
        anyhow::anyhow!(
            "Outil {:?} en dehors du dossier tools autorisé ({:?}).",
            tool_path,
            tools_dir
        )
    })?;
    let rel_str = rel_path.to_string_lossy().replace('\\', "/");

    let entries = load_cached_tools_manifest(&canon_dir)?;
    let expected = entries
        .iter()
        .find(|(_, entry_rel)| entry_rel.eq_ignore_ascii_case(&rel_str))
        .map(|(h, _)| h.as_str())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Outil '{}' absent du manifeste d'intégrité tools/manifest.sha256.",
                rel_str
            )
        })?;
    let actual = sha256_file(&canon_tool)?;
    if !actual.eq_ignore_ascii_case(expected) {
        anyhow::bail!(
            "Intégrité SHA-256 invalide pour tools/{} (attendu {}, obtenu {}).",
            rel_str,
            expected,
            actual
        );
    }
    Ok(())
}

/// Verifies every existing companion file in `parent_dir` against `<tools_dir>/manifest.sha256`.
pub fn verify_tool_companions(
    tools_dir: &Path,
    parent_dir: &Path,
    filenames: &[&str],
) -> anyhow::Result<()> {
    for name in filenames {
        let companion = parent_dir.join(name);
        if companion.is_file() {
            verify_tool_sha256(tools_dir, &companion)?;
        }
    }
    Ok(())
}

pub const ADB_COMPANION_DLLS: &[&str] = &["AdbWinApi.dll", "AdbWinUsbApi.dll"];
pub const SCRCPY_COMPANION_DLLS: &[&str] = &[
    "SDL3.dll",
    "avcodec-63.dll",
    "avformat-63.dll",
    "avutil-61.dll",
    "swresample-7.dll",
    "libusb-1.0.dll",
];

fn verify_companion_rel_paths(
    tools_dir: &Path,
    rel_paths: &[&str],
    require_manifest: bool,
) -> anyhow::Result<()> {
    if require_manifest && !tools_dir.join("manifest.sha256").is_file() {
        anyhow::bail!(
            "Manifeste d'intégrité tools/manifest.sha256 manquant dans {:?}.",
            tools_dir
        );
    }
    for rel in rel_paths {
        let mut target = tools_dir.to_path_buf();
        for seg in rel.split('/') {
            target.push(seg);
        }
        if target.is_file() || require_manifest {
            verify_tool_sha256_mode(tools_dir, &target, require_manifest)?;
        }
    }
    Ok(())
}

/// Uncached verification of ADB companion DLLs (`AdbWinApi.dll`, `AdbWinUsbApi.dll`).
pub fn verify_adb_companions(tools_dir: &Path, require_manifest: bool) -> anyhow::Result<()> {
    verify_companion_rel_paths(tools_dir, ADB_COMPANION_DLLS, require_manifest)
}

/// Uncached verification of scrcpy companion DLLs (`SDL3.dll`, FFmpeg, `libusb-1.0.dll`).
pub fn verify_scrcpy_companions(tools_dir: &Path, require_manifest: bool) -> anyhow::Result<()> {
    verify_companion_rel_paths(tools_dir, SCRCPY_COMPANION_DLLS, require_manifest)
}

fn verify_canonical_companions_once(
    lock: &OnceLock<std::result::Result<(), String>>,
    verifier: fn(&Path, bool) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let res = lock.get_or_init(|| {
        let require_manifest = !cfg!(debug_assertions) && !is_test_binary_process();
        resolve_exe_tools_dir()
            .and_then(|dir| verifier(&dir, require_manifest))
            .map_err(|e| format!("{}", e))
    });
    match res {
        Ok(()) => Ok(()),
        Err(msg) => anyhow::bail!("{}", msg),
    }
}

/// Lazy process-wide SHA-256 verification of ADB companion DLLs before first `adb.exe` spawn (0 ms at startup).
pub fn verify_adb_companions_once() -> anyhow::Result<()> {
    static ADB_ONCE: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    verify_canonical_companions_once(&ADB_ONCE, verify_adb_companions)
}

/// Lazy process-wide SHA-256 verification of scrcpy companion DLLs before first `scrcpy.exe` spawn (0 ms at startup).
pub fn verify_scrcpy_companions_once() -> anyhow::Result<()> {
    static SCRCPY_ONCE: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    verify_canonical_companions_once(&SCRCPY_ONCE, verify_scrcpy_companions)
}

/// Resolves `<exe_dir>/tools` strictly in Release builds (validating `manifest.sha256` structure,
/// while each binary is cryptographically SHA-256 verified via `verify_tool_sha256` before use),
/// allowing fallback to `<CARGO_MANIFEST_DIR>/tools` ONLY in debug/test builds.
/// Never resolves `cwd/tools` or `%LOCALAPPDATA%/DTSync/tools`.
pub fn resolve_exe_tools_dir() -> anyhow::Result<PathBuf> {
    let allow_dev_fallback = cfg!(debug_assertions) || is_test_binary_process();
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        let exe_tools = exe_dir.join("tools");
        if exe_tools.is_dir() {
            if !allow_dev_fallback || exe_tools.join("manifest.sha256").exists() {
                verify_tools_manifest_structure(&exe_tools)?;
            }
            return Ok(clean_windows_extended_path(
                exe_tools.canonicalize().unwrap_or(exe_tools),
            ));
        }
    }

    if allow_dev_fallback {
        let repo_tools = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools");
        if repo_tools.is_dir() {
            if repo_tools.join("manifest.sha256").exists() {
                verify_tools_manifest_structure(&repo_tools)?;
            }
            return Ok(clean_windows_extended_path(
                repo_tools.canonicalize().unwrap_or(repo_tools),
            ));
        }
    }

    anyhow::bail!(
        "Dossier tools/ introuvable à côté de DTSync.exe. Conservez le dossier tools/ complet dans le répertoire de l'application."
    )
}
