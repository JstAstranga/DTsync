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
                        || n.starts_with("cloner_storage_tests")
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
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut tmp_os = OsString::from(path.as_os_str());
    tmp_os.push(format!(".{}.{}.tmp", std::process::id(), seq));
    let tmp_path = PathBuf::from(tmp_os);
    std::fs::write(&tmp_path, content)?;
    if std::fs::rename(&tmp_path, path).is_err() {
        let fallback_res = std::fs::write(path, content);
        let _ = std::fs::remove_file(&tmp_path);
        fallback_res?;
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

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

struct Sha256Hasher {
    state: [u32; 8],
    total_len: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Sha256Hasher {
    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            total_len: 0,
            buf: [0u8; 64],
            buf_len: 0,
        }
    }

    #[allow(clippy::needless_range_loop)]
    fn compress_block(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress_block(&mut self.state, &block);
                self.buf_len = 0;
            }
        }
        let (chunks, rem) = data.as_chunks::<64>();
        for chunk in chunks {
            Self::compress_block(&mut self.state, chunk);
        }
        if !rem.is_empty() {
            self.buf[..rem.len()].copy_from_slice(rem);
            self.buf_len = rem.len();
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buf[self.buf_len..] {
                *b = 0;
            }
            let block = self.buf;
            Self::compress_block(&mut self.state, &block);
            self.buf = [0u8; 64];
            self.buf_len = 0;
        }
        for b in &mut self.buf[self.buf_len..56] {
            *b = 0;
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress_block(&mut self.state, &block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

/// Computes pure-Rust SHA-256 digest (FIPS 180-4).
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256Hasher::new();
    hasher.update(data);
    hasher.finalize()
}

fn digest_to_hex(digest: [u8; 32]) -> String {
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    hex
}

/// Computes pure-Rust lowercase 64-character SHA-256 hex digest (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    digest_to_hex(sha256_bytes(data))
}

/// Streams `path` in 64 KB chunks and returns its lowercase 64-character SHA-256 hex digest.
pub fn sha256_file(path: &Path) -> anyhow::Result<String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| anyhow::anyhow!("Impossible d'ouvrir {:?} pour SHA-256 : {}", path, e))?;
    let mut hasher = Sha256Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(digest_to_hex(hasher.finalize()))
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
/// and is non-empty (< 1 ms, without hashing unused tools like the 150-file JRE on startup).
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

/// Verifies a specific tool binary/JAR against `<tools_dir>/manifest.sha256`.
/// In Release production builds, a valid `manifest.sha256` entry is mandatory.
/// In debug/test builds, verification runs whenever `manifest.sha256` is present.
pub fn verify_tool_sha256(tools_dir: &Path, tool_path: &Path) -> anyhow::Result<()> {
    let require_manifest = !cfg!(debug_assertions) && !is_test_binary_process();
    verify_tool_sha256_mode(tools_dir, tool_path, require_manifest)
}

/// Verifies a specific tool binary/JAR against `<tools_dir>/manifest.sha256` with explicit manifest enforcement.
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
pub const JRE_COMPANION_DLLS: &[&str] = &[
    "jre/bin/jli.dll",
    "jre/bin/java.dll",
    "jre/bin/server/jvm.dll",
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

/// Uncached verification of portable JRE companion DLLs (`jli.dll`, `java.dll`, `jvm.dll`).
pub fn verify_jre_companions(tools_dir: &Path, require_manifest: bool) -> anyhow::Result<()> {
    verify_companion_rel_paths(tools_dir, JRE_COMPANION_DLLS, require_manifest)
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

/// Lazy process-wide SHA-256 verification of JRE companion DLLs before first `java.exe`/`keytool.exe` spawn (0 ms at startup).
pub fn verify_jre_companions_once() -> anyhow::Result<()> {
    static JRE_ONCE: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    verify_canonical_companions_once(&JRE_ONCE, verify_jre_companions)
}

/// Resolves `<exe_dir>/tools` strictly in Release builds (validating `manifest.sha256` structure,
/// while each binary/JAR is cryptographically SHA-256 verified via `verify_tool_sha256` before use),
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
