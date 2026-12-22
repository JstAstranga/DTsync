use anyhow::{Context, Result};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use super::super::{IpcContext, IpcMessage, UserEvent};
use super::config_io::parse_newer_github_release;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;

const GITHUB_RELEASES_PREFIX: &str = "https://github.com/JstAstranga/DTsync/releases/";
const GITHUB_API_LATEST_URL: &str =
    "https://api.github.com/repos/JstAstranga/DTsync/releases/latest";

/// Validates that an initial update asset/checksum URL stays strictly inside the official
/// `JstAstranga/DTsync` GitHub Releases HTTPS namespace.
pub fn is_allowed_release_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 512
        && !trimmed.contains('\\')
        && !trimmed.contains('@')
        && !trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
        && trimmed.starts_with(GITHUB_RELEASES_PREFIX)
}

/// Validates that a post-redirect `curl.exe` effective URL stays on HTTPS and resolves strictly
/// to `github.com`, `objects.githubusercontent.com`, or `release-assets.githubusercontent.com`.
pub fn is_allowed_redirect_final_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\\')
        || trimmed.contains('@')
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let Some(after_scheme) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = authority
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        host.as_str(),
        "github.com" | "api.github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

pub fn is_safe_version_label(raw: &str) -> bool {
    let v = raw.trim().trim_start_matches(['v', 'V']);
    !v.is_empty()
        && v.len() <= 32
        && !v.contains("..")
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Parses `SHA256SUMS.txt` lines (`<64-hex>  [*|./]<filename>` across CRLF/LF, case-insensitive)
/// and returns the lowercase 64-char SHA-256 hex matching `asset_filename` exactly.
pub fn parse_sha256_for_asset(sums_txt: &str, asset_filename: &str) -> Option<String> {
    let target = asset_filename.trim();
    if target.is_empty() || target.contains(['/', '\\']) {
        return None;
    }
    for line in sums_txt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (hash_part, rest) = trimmed.split_once(char::is_whitespace)?;
        let hash_clean = hash_part.trim();
        if hash_clean.len() != 64 || !hash_clean.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let mut fname = rest.trim_start();
        if let Some(stripped) = fname.strip_prefix('*') {
            fname = stripped;
        }
        if let Some(stripped) = fname.strip_prefix("./") {
            fname = stripped;
        }
        let fname_base = fname.trim().rsplit(['/', '\\']).next().unwrap_or("");
        if fname_base.eq_ignore_ascii_case(target) {
            return Some(hash_clean.to_ascii_lowercase());
        }
    }
    None
}

/// Safely extracts a `.zip` archive into `dest_dir`, blocking Zip-Slip path traversal,
/// drive-prefixed entries, and archives exceeding 512 MB uncompressed.
pub fn extract_zip_safe(zip_path: &Path, dest_dir: &Path) -> Result<usize> {
    const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
    const MAX_ENTRIES: usize = 4096;

    let file = std::fs::File::open(zip_path)
        .with_context(|| format!("Impossible d'ouvrir l'archive {:?}", zip_path))?;
    let mut archive =
        zip::ZipArchive::new(file).context("Archive ZIP de mise à jour invalide ou corrompue")?;
    if archive.len() > MAX_ENTRIES {
        anyhow::bail!("Archive ZIP trop volumineuse ({} entrées).", archive.len());
    }

    if dest_dir.exists() {
        let _ = std::fs::remove_dir_all(dest_dir);
    }
    std::fs::create_dir_all(dest_dir)?;

    let mut total_written: u64 = 0;
    let mut file_count = 0usize;

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx)?;
        let raw_name = entry.name().replace('\\', "/");
        if raw_name.is_empty()
            || raw_name.starts_with('/')
            || raw_name.contains(':')
            || raw_name.contains('\0')
        {
            anyhow::bail!("Chemin ZIP interdit détecté : '{}'", entry.name());
        }
        let rel_path = Path::new(&raw_name);
        for comp in rel_path.components() {
            match comp {
                Component::Normal(_) => {}
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    anyhow::bail!("Tentative de sortie de dossier (Zip-Slip) : '{}'", entry.name());
                }
            }
        }

        if entry.is_symlink() {
            anyhow::bail!("Lien symbolique interdit dans le ZIP : '{}'", entry.name());
        }
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode()
            && (mode & 0o170000) == 0o120000
        {
            anyhow::bail!("Lien symbolique interdit dans le ZIP : '{}'", entry.name());
        }
        let target_path = dest_dir.join(rel_path);
        if entry.is_dir() {
            std::fs::create_dir_all(&target_path)?;
            continue;
        }
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out_file = std::fs::File::create(&target_path)?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total_written = total_written.saturating_add(n as u64);
            if total_written > MAX_UNPACKED_BYTES {
                drop(out_file);
                let _ = std::fs::remove_file(&target_path);
                anyhow::bail!("Taille décompressée maximale dépassée (> 512 Mo).");
            }
            use std::io::Write;
            out_file.write_all(&buf[..n])?;
        }
        file_count += 1;
    }

    Ok(file_count)
}

fn asset_filename_from_url(url: &str) -> Option<String> {
    let without_query = url.split(['?', '#']).next()?;
    let seg = without_query.rsplit('/').next()?.trim();
    if seg.is_empty() || seg.contains(['\\', ':']) || seg.contains("..") {
        None
    } else {
        Some(seg.to_string())
    }
}

fn emit_update_progress(
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
    state: &str,
    percent: u8,
    version: Option<&str>,
    staged_dir: Option<&Path>,
    error: Option<&str>,
) {
    let payload = serde_json::json!({
        "state": state,
        "percent": percent,
        "version": version,
        "staged_dir": staged_dir.map(|p| p.to_string_lossy().to_string()),
        "error": error,
    });
    let _ = proxy.send_event(UserEvent::UpdateProgress(payload.to_string()));
}

async fn curl_fetch_text_allowlisted(url: &str, accept_json: bool) -> Result<String> {
    let curl = crate::storage::resolve_system32_exe_checked("curl.exe")?;
    let mut cmd = tokio::process::Command::new(&curl);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdin(std::process::Stdio::null()).kill_on_drop(true);
    cmd.args([
        "-fsSL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "12",
        "--max-time",
        "20",
        "-H",
        "User-Agent: DTSync",
        "-w",
        "\n__DTSYNC_FINAL_URL__:%{url_effective}",
    ]);
    if accept_json {
        cmd.args(["-H", "Accept: application/vnd.github+json"]);
    }
    cmd.arg(url);

    let out = tokio::time::timeout(Duration::from_secs(25), cmd.output())
        .await
        .map_err(|_| anyhow::anyhow!("Délai réseau dépassé lors du contact avec GitHub."))?
        .context("Impossible d'exécuter curl.exe")?;
    if !out.status.success() {
        anyhow::bail!(
            "Téléchargement impossible (code {:?}). Vérifiez votre connexion Internet.",
            out.status.code()
        );
    }
    let full = String::from_utf8_lossy(&out.stdout);
    let Some((body, final_url)) = full.rsplit_once("\n__DTSYNC_FINAL_URL__:") else {
        anyhow::bail!("Réponse curl incomplète lors du contrôle d'URL.");
    };
    let final_clean = final_url.trim();
    if !is_allowed_redirect_final_url(final_clean) {
        anyhow::bail!("Redirection vers un hôte non autorisé refusée : {}", final_clean);
    }
    Ok(body.to_string())
}

async fn curl_download_file_allowlisted(url: &str, dest_path: &Path) -> Result<()> {
    if !is_allowed_release_url(url) {
        anyhow::bail!("URL de téléchargement refusée (hors GitHub Releases DTSync).");
    }
    let curl = crate::storage::resolve_system32_exe_checked("curl.exe")?;
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut cmd = tokio::process::Command::new(&curl);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdin(std::process::Stdio::null()).kill_on_drop(true);
    cmd.args([
        "-fsSL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "15",
        "--max-time",
        "120",
        "-H",
        "User-Agent: DTSync",
        "-w",
        "%{url_effective}",
        "-o",
    ])
    .arg(dest_path)
    .arg(url);

    let out = tokio::time::timeout(Duration::from_secs(125), cmd.output())
        .await
        .map_err(|_| anyhow::anyhow!("Délai dépassé (120 s) pendant le téléchargement."))?
        .context("Impossible d'exécuter curl.exe pour le téléchargement")?;
    if !out.status.success() {
        let _ = tokio::fs::remove_file(dest_path).await;
        anyhow::bail!(
            "Échec du téléchargement de la mise à jour (code {:?}).",
            out.status.code()
        );
    }
    let effective = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !is_allowed_redirect_final_url(&effective) {
        let _ = tokio::fs::remove_file(dest_path).await;
        anyhow::bail!(
            "Redirection de téléchargement non autorisée refusée : {}",
            effective
        );
    }
    Ok(())
}

fn escape_ps_single_quoted(s: &str) -> String {
    s.replace('\'', "''")
}

/// Generates a detached PowerShell swap script waiting up to 15s for `DTSync.exe` and child
/// `msedgewebview2.exe` locks on `DTSync.exe.WebView2` to clear before copying `DTSync.exe` + `tools/`.
pub fn build_update_swap_script(pid: u32, extracted_dir: &Path, install_dir: &Path) -> String {
    let src_escaped = escape_ps_single_quoted(&extracted_dir.to_string_lossy());
    let dst_escaped = escape_ps_single_quoted(&install_dir.to_string_lossy());
    format!(
        r#"$ErrorActionPreference = 'Stop'
$parentPid = {pid}
$srcDir = '{src_escaped}'
$dstDir = '{dst_escaped}'
$deadline = (Get-Date).AddSeconds(15)
while ((Get-Date) -lt $deadline) {{
    $p = Get-Process -Id $parentPid -ErrorAction SilentlyContinue
    $wv = Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe' AND ParentProcessId = $parentPid" -ErrorAction SilentlyContinue
    if (-not $p -and -not $wv) {{ break }}
    Start-Sleep -Milliseconds 300
}}
Start-Sleep -Milliseconds 350
$srcExe = Join-Path $srcDir 'DTSync.exe'
$dstExe = Join-Path $dstDir 'DTSync.exe'
for ($i = 0; $i -lt 10; $i++) {{
    try {{
        Copy-Item -Path $srcExe -Destination $dstExe -Force
        break
    }} catch {{
        if ($i -eq 9) {{ throw }}
        Start-Sleep -Milliseconds 400
    }}
}}
$srcIco = Join-Path $srcDir 'app.ico'
if (Test-Path $srcIco) {{
    Copy-Item -Path $srcIco -Destination (Join-Path $dstDir 'app.ico') -Force -ErrorAction SilentlyContinue
}}
$srcTools = Join-Path $srcDir 'tools'
$dstTools = Join-Path $dstDir 'tools'
if (Test-Path $srcTools) {{
    New-Item -ItemType Directory -Path $dstTools -Force | Out-Null
    foreach ($legacy in @('jre', 'APKEditor.jar', 'uber-apk-signer.jar')) {{
        $legacyPath = Join-Path $dstTools $legacy
        if (Test-Path $legacyPath) {{
            Remove-Item -Path $legacyPath -Recurse -Force -ErrorAction SilentlyContinue
        }}
    }}
    Copy-Item -Path (Join-Path $srcTools '*') -Destination $dstTools -Recurse -Force
}}
Start-Process -FilePath $dstExe -WorkingDirectory $dstDir
"#,
        pid = pid,
        src_escaped = src_escaped,
        dst_escaped = dst_escaped
    )
}

fn update_staging_dir(version: &str) -> PathBuf {
    let clean_ver = version.trim().trim_start_matches(['v', 'V']);
    crate::storage::dtsync_config_path("updates", false).join(clean_ver)
}

fn find_extracted_root(extract_dir: &Path) -> Option<PathBuf> {
    if extract_dir.join("DTSync.exe").is_file() {
        return Some(extract_dir.to_path_buf());
    }
    if let Ok(entries) = std::fs::read_dir(extract_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("DTSync.exe").is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "check_for_update" => {
            let proxy = ctx.proxy.clone();
            ctx.rt_handle.spawn(async move {
                match curl_fetch_text_allowlisted(GITHUB_API_LATEST_URL, true).await {
                    Ok(body) => {
                        if let Some(update_json) =
                            parse_newer_github_release(&body, env!("CARGO_PKG_VERSION"))
                        {
                            let latest_ver = serde_json::from_str::<serde_json::Value>(&update_json)
                                .ok()
                                .and_then(|v| {
                                    v.get("version").and_then(|s| s.as_str()).map(str::to_string)
                                });
                            let _ = proxy.send_event(UserEvent::UpdateAvailable(update_json));
                            let check_res = serde_json::json!({
                                "up_to_date": false,
                                "latest_version": latest_ver,
                            });
                            let _ = proxy
                                .send_event(UserEvent::UpdateCheckResult(check_res.to_string()));
                        } else {
                            let latest_ver = serde_json::from_str::<serde_json::Value>(&body)
                                .ok()
                                .and_then(|v| {
                                    v.get("tag_name")
                                        .and_then(|s| s.as_str())
                                        .map(|s| s.trim_start_matches(['v', 'V']).to_string())
                                })
                                .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
                            let check_res = serde_json::json!({
                                "up_to_date": true,
                                "latest_version": latest_ver,
                            });
                            let _ = proxy
                                .send_event(UserEvent::UpdateCheckResult(check_res.to_string()));
                        }
                    }
                    Err(e) => {
                        let check_res = serde_json::json!({
                            "up_to_date": false,
                            "error": format!("{}", e),
                        });
                        let _ =
                            proxy.send_event(UserEvent::UpdateCheckResult(check_res.to_string()));
                    }
                }
            });
            true
        }
        "download_app_update" => {
            let version = msg.version.clone().unwrap_or_default().trim().to_string();
            let download_url = msg.download_url.clone().unwrap_or_default().trim().to_string();
            let sha256_url = msg.sha256_url.clone().unwrap_or_default().trim().to_string();
            let proxy = ctx.proxy.clone();

            ctx.rt_handle.spawn(async move {
                if !is_safe_version_label(&version) {
                    emit_update_progress(
                        &proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some("Numéro de version invalide pour la mise à jour."),
                    );
                    return;
                }
                if !is_allowed_release_url(&download_url) || !is_allowed_release_url(&sha256_url) {
                    emit_update_progress(
                        &proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some("URL de mise à jour refusée : seule la source officielle GitHub Releases DTSync est autorisée."),
                    );
                    return;
                }
                let Some(asset_name) = asset_filename_from_url(&download_url) else {
                    emit_update_progress(
                        &proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some("Nom d'archive ZIP invalide dans l'URL de mise à jour."),
                    );
                    return;
                };

                let stage_dir = update_staging_dir(&version);
                let zip_path = stage_dir.join(&asset_name);
                let extract_dir = stage_dir.join("extracted");

                emit_update_progress(&proxy, "downloading", 15, Some(&version), None, None);

                let sums_txt = match curl_fetch_text_allowlisted(&sha256_url, false).await {
                    Ok(t) => t,
                    Err(e) => {
                        emit_update_progress(
                            &proxy,
                            "error",
                            0,
                            Some(&version),
                            None,
                            Some(&format!("Impossible de récupérer SHA256SUMS.txt : {}", e)),
                        );
                        return;
                    }
                };

                let Some(expected_sha256) = parse_sha256_for_asset(&sums_txt, &asset_name) else {
                    emit_update_progress(
                        &proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some("Empreinte SHA-256 introuvable ou invalide dans SHA256SUMS.txt (installation refusée par sécurité)."),
                    );
                    return;
                };

                emit_update_progress(&proxy, "downloading", 45, Some(&version), None, None);
                if let Err(e) = curl_download_file_allowlisted(&download_url, &zip_path).await {
                    emit_update_progress(
                        &proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some(&format!("{}", e)),
                    );
                    return;
                }

                emit_update_progress(&proxy, "verifying", 80, Some(&version), None, None);
                let zip_for_hash = zip_path.clone();
                let actual_res =
                    tokio::task::spawn_blocking(move || crate::storage::sha256_file(&zip_for_hash))
                        .await;
                let actual_sha256 = match actual_res {
                    Ok(Ok(h)) => h,
                    Ok(Err(e)) => {
                        let _ = tokio::fs::remove_file(&zip_path).await;
                        emit_update_progress(
                            &proxy,
                            "error",
                            0,
                            Some(&version),
                            None,
                            Some(&format!("Impossible de calculer le SHA-256 : {}", e)),
                        );
                        return;
                    }
                    Err(_) => {
                        let _ = tokio::fs::remove_file(&zip_path).await;
                        emit_update_progress(
                            &proxy,
                            "error",
                            0,
                            Some(&version),
                            None,
                            Some("Erreur interne lors de la vérification SHA-256."),
                        );
                        return;
                    }
                };

                if !actual_sha256.eq_ignore_ascii_case(&expected_sha256) {
                    let _ = tokio::fs::remove_file(&zip_path).await;
                    emit_update_progress(
                        &proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some("Vérification SHA-256 échouée : le fichier téléchargé ne correspond pas à la signature officielle."),
                    );
                    return;
                }

                let zip_for_unpack = zip_path.clone();
                let ext_for_unpack = extract_dir.clone();
                let unpack_res = tokio::task::spawn_blocking(move || {
                    extract_zip_safe(&zip_for_unpack, &ext_for_unpack)
                })
                .await;
                match unpack_res {
                    Ok(Ok(_count)) => {
                        if find_extracted_root(&extract_dir).is_none() {
                            emit_update_progress(
                                &proxy,
                                "error",
                                0,
                                Some(&version),
                                None,
                                Some("Archive vérifiée mais DTSync.exe introuvable à l'intérieur."),
                            );
                            return;
                        }
                        emit_update_progress(
                            &proxy,
                            "ready",
                            100,
                            Some(&version),
                            Some(&stage_dir),
                            None,
                        );
                        let _ = proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Mise à jour v{} téléchargée et vérifiée (SHA-256 valide).",
                            version
                        )));
                    }
                    Ok(Err(e)) => {
                        emit_update_progress(
                            &proxy,
                            "error",
                            0,
                            Some(&version),
                            None,
                            Some(&format!("Extraction ZIP refusée : {}", e)),
                        );
                    }
                    Err(_) => {
                        emit_update_progress(
                            &proxy,
                            "error",
                            0,
                            Some(&version),
                            None,
                            Some("Erreur thread lors de l'extraction de la mise à jour."),
                        );
                    }
                }
            });
            true
        }
        "install_app_update" => {
            let version = msg.version.clone().unwrap_or_default().trim().to_string();
            let confirm_close = msg.confirm_close_sessions.unwrap_or(false);
            if !is_safe_version_label(&version) {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some("Version de mise à jour invalide."),
                );
                return true;
            }
            if (ctx.scrcpy.has_any_active_instance() || ctx.scrcpy.is_mirror_active())
                && !confirm_close
            {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some("Des fenêtres de jeu ou miroirs sont actifs. Confirmez leur fermeture avant d'installer la mise à jour."),
                );
                return true;
            }

            let stage_dir = update_staging_dir(&version);
            let extract_dir = stage_dir.join("extracted");
            let Some(extracted_root) = find_extracted_root(&extract_dir) else {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some("Mise à jour non prête : téléchargez et vérifiez d'abord la version."),
                );
                return true;
            };

            let Ok(ps_exe) = crate::storage::resolve_system32_exe_checked("powershell.exe") else {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some("PowerShell système introuvable dans System32."),
                );
                return true;
            };

            let Ok(cur_exe) = std::env::current_exe() else {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some("Chemin d'installation DTSync.exe introuvable."),
                );
                return true;
            };
            let Some(install_dir) = cur_exe.parent() else {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some("Dossier d'installation invalide."),
                );
                return true;
            };

            if confirm_close {
                ctx.scrcpy.stop_all();
            }

            let script_path = stage_dir.join("apply_update.ps1");
            let script_body =
                build_update_swap_script(std::process::id(), &extracted_root, install_dir);
            if let Err(e) = crate::storage::atomic_write_str(&script_path, &script_body) {
                emit_update_progress(
                    &ctx.proxy,
                    "error",
                    0,
                    Some(&version),
                    None,
                    Some(&format!("Impossible d'écrire le script d'installation : {}", e)),
                );
                return true;
            }

            emit_update_progress(
                &ctx.proxy,
                "installing",
                100,
                Some(&version),
                Some(&stage_dir),
                None,
            );

            // Safety guard: never spawn detached self-overwrite helper during automated tests
            if !crate::storage::is_test_binary_process() {
                let mut cmd = std::process::Command::new(&ps_exe);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
                }
                cmd.args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(&script_path)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());

                if let Err(e) = cmd.spawn() {
                    emit_update_progress(
                        &ctx.proxy,
                        "error",
                        0,
                        Some(&version),
                        None,
                        Some(&format!("Impossible de lancer l'installateur : {}", e)),
                    );
                    return true;
                }
                let _ = ctx
                    .proxy
                    .send_event(UserEvent::TrayCommand(crate::window::TrayCommand::Quit));
            }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_update_swap_script_cleans_legacy_jre_and_jars() {
        let script = build_update_swap_script(
            4242,
            Path::new(r"C:\Temp\extract"),
            Path::new(r"C:\Program Files\DTSync"),
        );
        assert!(script.contains("'jre'"));
        assert!(script.contains("'APKEditor.jar'"));
        assert!(script.contains("'uber-apk-signer.jar'"));
        assert!(script.contains("Remove-Item -Path $legacyPath -Recurse -Force"));
    }
}
