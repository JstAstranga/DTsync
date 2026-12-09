use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

fn find_tool_relative(tools_dir: &Path, relative_path: &Path) -> Option<(PathBuf, PathBuf)> {
    let direct = tools_dir.join(relative_path);
    if direct.is_file() {
        return Some((tools_dir.to_path_buf(), direct));
    }

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        let exe_tools = exe_dir.join("tools");
        let cand = exe_tools.join(relative_path);
        if cand.is_file() {
            return Some((exe_tools, cand));
        }
    }

    if cfg!(debug_assertions) || crate::storage::is_test_binary_process() {
        let repo_tools = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools");
        let cand = repo_tools.join(relative_path);
        if cand.is_file() {
            return Some((repo_tools, cand));
        }
    }

    None
}

/// Locates and SHA-256-verifies APKEditor.jar inside the trusted tools directory.
pub fn find_apk_editor(tools_dir: &Path) -> Result<PathBuf> {
    let (base_dir, jar_path) = find_tool_relative(tools_dir, Path::new("APKEditor.jar")).ok_or_else(|| {
        anyhow::anyhow!("APKEditor.jar introuvable dans {:?} ni dans le dossier tools/", tools_dir)
    })?;
    crate::storage::verify_tool_sha256(&base_dir, &jar_path)?;
    Ok(jar_path)
}

/// Locates and SHA-256-verifies uber-apk-signer.jar inside the trusted tools directory.
pub fn find_uber_apk_signer(tools_dir: &Path) -> Result<PathBuf> {
    let (base_dir, jar_path) = find_tool_relative(tools_dir, Path::new("uber-apk-signer.jar")).ok_or_else(|| {
        anyhow::anyhow!("uber-apk-signer.jar introuvable dans {:?} ni dans le dossier tools/", tools_dir)
    })?;
    crate::storage::verify_tool_sha256(&base_dir, &jar_path)?;
    Ok(jar_path)
}

/// Strictly resolves `<tools_dir>/jre/bin/java.exe` (zero `JAVA_HOME` / `PATH` fallback) and verifies SHA-256.
pub fn find_java_executable(tools_dir: &Path) -> Result<PathBuf> {
    find_verified_java_executable(tools_dir)
}

fn find_verified_jre_tool(tools_dir: &Path, exe_name: &str, err_label: &str) -> Result<PathBuf> {
    let rel = Path::new("jre").join("bin").join(exe_name);
    let direct = tools_dir.join(&rel);
    if !direct.is_file() {
        anyhow::bail!(
            "{} introuvable dans {:?}. Conservez le dossier tools/jre complet à côté de DTSync.exe.",
            err_label,
            tools_dir
        );
    }
    crate::storage::verify_tool_sha256(tools_dir, &direct)?;
    Ok(direct)
}

/// Strictly resolves `<tools_dir>/jre/bin/java.exe` (zero `JAVA_HOME` / `PATH` fallback) and verifies SHA-256.
pub fn find_verified_java_executable(tools_dir: &Path) -> Result<PathBuf> {
    let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
    find_verified_jre_tool(tools_dir, exe_name, "Moteur Java portable")
}

/// Strictly resolves `<tools_dir>/jre/bin/keytool.exe` (zero `JAVA_HOME` / `PATH` fallback) and verifies SHA-256.
pub fn find_verified_keytool_executable(tools_dir: &Path) -> Result<PathBuf> {
    let exe_name = if cfg!(windows) { "keytool.exe" } else { "keytool" };
    find_verified_jre_tool(tools_dir, exe_name, "Outil keytool portable")
}

static KEYSTORE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn clone_keystore_paths() -> (PathBuf, PathBuf) {
    (
        crate::storage::dtsync_config_path("clone_keystore.jks", false),
        crate::storage::dtsync_config_path("clone_keystore.pass", false),
    )
}

const DPAPI_MAGIC: &[u8; 16] = b"DTSYNC_DPAPI_V1\0";

#[cfg(windows)]
fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plaintext.len()).context("Mot de passe trop long pour DPAPI")?,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        anyhow::bail!("Échec du chiffrement DPAPI (CryptProtectData).");
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let out = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Ok(out)
}

#[cfg(not(windows))]
fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>> {
    Ok(plaintext.to_vec())
}

#[cfg(windows)]
fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(ciphertext.len()).context("Données DPAPI invalides")?,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        anyhow::bail!("Échec du déchiffrement DPAPI (CryptUnprotectData).");
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let out = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Ok(out)
}

#[cfg(not(windows))]
fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>> {
    Ok(ciphertext.to_vec())
}

/// Encrypts `password` with Windows DPAPI (`DTSYNC_DPAPI_V1\0` header) and writes it atomically.
pub fn save_keystore_password_at(pass_path: &Path, password: &str) -> Result<()> {
    let encrypted = dpapi_protect(password.as_bytes())?;
    let mut payload = Vec::with_capacity(DPAPI_MAGIC.len() + encrypted.len());
    payload.extend_from_slice(DPAPI_MAGIC);
    payload.extend_from_slice(&encrypted);
    crate::storage::atomic_write_bytes(pass_path, &payload)
        .context("Impossible d'enregistrer clone_keystore.pass")
}

/// Loads DPAPI-protected `clone_keystore.pass`, silently migrating legacy plaintext files to DPAPI.
pub fn load_or_migrate_keystore_password_at(pass_path: &Path) -> Result<String> {
    let raw = std::fs::read(pass_path).context("Impossible de lire clone_keystore.pass")?;
    if let Some(cipher) = raw.strip_prefix(DPAPI_MAGIC) {
        let plain = dpapi_unprotect(cipher)?;
        let pass = String::from_utf8(plain)
            .context("Contenu UTF-8 invalide dans clone_keystore.pass")?
            .trim()
            .to_string();
        if pass.is_empty() {
            anyhow::bail!("Mot de passe keystore vide après déchiffrement DPAPI.");
        }
        return Ok(pass);
    }

    let legacy_pass = String::from_utf8(raw)
        .context("Format invalide dans clone_keystore.pass")?
        .trim()
        .to_string();
    if legacy_pass.is_empty() {
        anyhow::bail!("Le fichier clone_keystore.pass est vide.");
    }
    save_keystore_password_at(pass_path, &legacy_pass)?;
    Ok(legacy_pass)
}

/// Ensures a unique per-machine PKCS12 RSA-2048 keystore exists for signing DTSync clones,
/// generated once with a 32-character CSPRNG password protected via DPAPI.
pub fn ensure_machine_keystore(keytool_path: &Path) -> Result<(PathBuf, String)> {
    if !keytool_path.is_file() {
        anyhow::bail!("Outil keytool introuvable : {:?}", keytool_path);
    }
    let _guard = KEYSTORE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let (jks_path, pass_path) = clone_keystore_paths();

    if jks_path.is_file() && pass_path.is_file() {
        let pass = load_or_migrate_keystore_password_at(&pass_path)?;
        return Ok((jks_path, pass));
    }

    if jks_path.is_file() && !pass_path.is_file() {
        anyhow::bail!(
            "Le fichier mot de passe {:?} est manquant pour le keystore {:?}. Supprimez {:?} si vous souhaitez générer une nouvelle clé de signature.",
            pass_path,
            jks_path,
            jks_path
        );
    }

    if let Some(parent) = jks_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let pass = crate::adb::wifi::csprng_alnum_token(32);
    let tmp_jks = jks_path.with_extension(format!("jks.{}.tmp", std::process::id()));
    if tmp_jks.exists() {
        let _ = std::fs::remove_file(&tmp_jks);
    }

    let mut cmd = std::process::Command::new(keytool_path);
    cmd.env("DTSYNC_KS_PASS", &pass)
        .args(["-genkeypair", "-v", "-keystore"])
        .arg(&tmp_jks)
        .args([
            "-storetype",
            "PKCS12",
            "-alias",
            "dtsync_clone",
            "-keyalg",
            "RSA",
            "-keysize",
            "2048",
            "-validity",
            "36500",
            "-storepass:env",
            "DTSYNC_KS_PASS",
            "-keypass:env",
            "DTSYNC_KS_PASS",
            "-dname",
            "CN=DTSync Local Cloner, O=DTSync, C=FR",
        ]);

    let out = crate::storage::run_sync_command_with_timeout(
        &mut cmd,
        std::time::Duration::from_secs(30),
        true,
    )
    .context("Échec lors de la création du keystore local avec keytool")?;

    if !out.status.success() || !tmp_jks.is_file() {
        let _ = std::fs::remove_file(&tmp_jks);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        anyhow::bail!(
            "keytool a échoué lors de la création de clone_keystore.jks : {}\n{}",
            stderr.trim(),
            stdout.trim()
        );
    }

    save_keystore_password_at(&pass_path, &pass)?;
    if let Err(e) = std::fs::rename(&tmp_jks, &jks_path) {
        let _ = std::fs::remove_file(&tmp_jks);
        return Err(e).context("Impossible de finaliser clone_keystore.jks");
    }

    Ok((jks_path, pass))
}

/// Extracts the Java major version (e.g. "1.8.0_402" -> 8, "17.0.10" -> 17, "21" -> 21).
pub fn parse_java_major_version(output: &str) -> Option<u32> {
    let start_quote = output.find('"')?;
    let rest = &output[start_quote + 1..];
    let end_quote = rest.find('"').unwrap_or(rest.len());
    let ver_str = rest[..end_quote].trim();
    let mut parts = ver_str.split(['.', '_', '-', '+']);
    let first = parts.next()?.parse::<u32>().ok()?;
    if first == 1 {
        parts.next().and_then(|s| s.parse::<u32>().ok())
    } else {
        Some(first)
    }
}

/// Verifies that bundled portable Java 17+ (`tools/jre`) and `keytool` are present and intact.
pub async fn check_java_runtime(tools_dir: &Path) -> Result<()> {
    crate::storage::verify_jre_companions_once()?;
    let java_bin = find_verified_java_executable(tools_dir)?;
    let _ = find_verified_keytool_executable(tools_dir)?;
    let mut cmd = tokio::process::Command::new(&java_bin);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .arg("-version");
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| anyhow::anyhow!("Délai dépassé lors de la vérification du moteur Java 17+."))?
        .map_err(|_| {
            anyhow::anyhow!("Moteur Java 17+ introuvable (ni dans tools/jre, ni sur ce PC). Gardez le dossier tools/ complet ou installez Java 17+.")
        })?;
    if !out.status.success() {
        anyhow::bail!(
            "Java semble mal configuré (code {:?}). Vérifiez le dossier tools/jre ou votre installation Java 17+.",
            out.status.code()
        );
    }
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if let Some(major) = parse_java_major_version(&combined)
        && major < 17
    {
        anyhow::bail!(
            "Java 17+ est requis pour cloner l'APK (Java {} détecté). Gardez le dossier tools/jre complet ou installez Java 17+.",
            major
        );
    }
    Ok(())
}

/// Signs and 4K-zipaligns `unsigned_apk` using an explicit PKCS12 keystore, feeding the
/// keystore and key passwords via stdin (never exposed in process argv).
pub async fn sign_apk_with_keystore(
    unsigned_apk: &Path,
    output_dir: &Path,
    tools_dir: &Path,
    jks_path: &Path,
    ks_pass: &str,
) -> Result<PathBuf> {
    use tokio::io::AsyncWriteExt;

    if output_dir.exists() {
        let _ = tokio::fs::remove_dir_all(output_dir).await;
    }
    tokio::fs::create_dir_all(output_dir).await?;

    crate::storage::verify_jre_companions_once()?;
    let signer_jar = find_uber_apk_signer(tools_dir)?;
    let java_bin = find_verified_java_executable(tools_dir)?;

    let mut cmd = tokio::process::Command::new(&java_bin);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.kill_on_drop(true)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("-jar")
        .arg(&signer_jar)
        .arg("-a")
        .arg(unsigned_apk)
        .arg("-o")
        .arg(output_dir)
        .arg("--ks")
        .arg(jks_path)
        .arg("--ksAlias")
        .arg("dtsync_clone")
        .arg("--allowResign");

    let mut child = cmd
        .spawn()
        .context("Échec du démarrage de java -jar uber-apk-signer.jar")?;
    if let Some(mut stdin) = child.stdin.take() {
        let stdin_payload = format!("{}\n{}\n", ks_pass, ks_pass);
        let _ = stdin.write_all(stdin_payload.as_bytes()).await;
        let _ = stdin.flush().await;
        let _ = stdin.shutdown().await;
        drop(stdin);
    }

    let output = tokio::time::timeout(std::time::Duration::from_secs(120), child.wait_with_output())
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "Délai dépassé (120s) lors de la signature APK avec uber-apk-signer.jar"
            )
        })?
        .context("Échec d'exécution de java -jar uber-apk-signer.jar")?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        anyhow::bail!("Échec de la signature APK: {}\n{}", err, out);
    }

    let mut entries = tokio::fs::read_dir(output_dir).await?;
    let mut candidate = None;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if let Some(ext) = path.extension()
            && ext == "apk"
        {
            let filename = path.file_name().unwrap_or_default().to_string_lossy();
            if filename.contains("-aligned-") && filename.contains("Signed") {
                return Ok(path);
            }
            if candidate.is_none() {
                candidate = Some(path);
            }
        }
    }

    if let Some(p) = candidate {
        return Ok(p);
    }

    anyhow::bail!("Aucun APK signé trouvé dans {:?}", output_dir);
}

/// Signs and 4K-zipaligns the modified APK using uber-apk-signer and the machine's unique PKCS12 keystore.
pub async fn sign_apk(
    unsigned_apk: &Path,
    output_dir: &Path,
    tools_dir: &Path,
) -> Result<PathBuf> {
    crate::storage::verify_jre_companions_once()?;
    let keytool_bin = find_verified_keytool_executable(tools_dir)?;
    let (jks_path, ks_pass) =
        tokio::task::spawn_blocking(move || ensure_machine_keystore(&keytool_bin))
            .await
            .context("Erreur thread lors de la préparation du keystore")??;
    sign_apk_with_keystore(unsigned_apk, output_dir, tools_dir, &jks_path, &ks_pass).await
}
