use anyhow::{Context, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use tokio::sync::mpsc;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::adb::AdbClient;

pub mod arsc;
pub mod axml;
pub mod checksums;
pub mod signer;

pub use arsc::{build_solid_rgb_png, make_clone_label, patch_resources_arsc_label};
pub use axml::patch_axml;
pub use checksums::{compute_adler32, compute_sha1};
pub use signer::{
    check_java_runtime, clone_keystore_paths, ensure_machine_keystore, find_apk_editor,
    find_java_executable, find_uber_apk_signer, find_verified_java_executable,
    find_verified_keytool_executable, load_or_migrate_keystore_password_at,
    parse_java_major_version, save_keystore_password_at, sign_apk, sign_apk_with_keystore,
};

use arsc::clone_badge_rgb;
use checksums::replace_all_bytes;

/// Mutates a source Dofus Touch APK into a cleanly branded DTSync clone.
/// Retains native .so and resources.arsc uncompressed for 4K mmap alignment.
pub fn clone_apk(
    source_apk_path: &Path,
    target_pkg: &str,
    new_label: &str,
    output_apk_path: &Path,
) -> Result<()> {
    let src_file = File::open(source_apk_path)
        .with_context(|| format!("Failed to open source APK at {:?}", source_apk_path))?;
    let mut zip_in = ZipArchive::new(src_file)
        .with_context(|| format!("Failed to parse zip archive from {:?}", source_apk_path))?;

    let out_file = File::create(output_apk_path)
        .with_context(|| format!("Failed to create output APK at {:?}", output_apk_path))?;
    let buffered_out = std::io::BufWriter::with_capacity(512 * 1024, out_file);
    let mut zip_out = ZipWriter::new(buffered_out);

    for i in 0..zip_in.len() {
        let mut entry = zip_in.by_index(i)?;
        let name = entry.name().to_string();

        // Strip previous signature blocks
        if name.starts_with("META-INF/") || name == "stamp-cert-sha256" {
            let is_sig = name.ends_with(".SF")
                || name.ends_with(".RSA")
                || name.ends_with(".DSA")
                || name.ends_with(".EC")
                || name.ends_with(".MF")
                || name.contains("SIG");
            if is_sig || name == "stamp-cert-sha256" {
                continue;
            }
        }

        let needs_patch = name == "AndroidManifest.xml"
            || name == "res/xml/config.xml"
            || name == "resources.arsc"
            || name.ends_with("ic_launcher_background.png")
            || name.ends_with(".dex");
        if !needs_patch {
            zip_out.raw_copy_file(entry)?;
            continue;
        }

        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf)?;

        if name == "AndroidManifest.xml" {
            buf = patch_axml(&buf, "com.ankama.dofustouch", target_pkg, Some(new_label))
                .context("Échec du patch AndroidManifest.xml lors du clonage")?;
        } else if name == "res/xml/config.xml"
            && buf.len() >= 2
            && u16::from_le_bytes([buf[0], buf[1]]) == 0x0003
        {
            if let Ok(patched) =
                patch_axml(&buf, "com.ankama.dofustouch", target_pkg, Some(new_label))
            {
                buf = patched;
            }
        } else if name == "resources.arsc" {
            let orig_utf16: Vec<u8> = "com.ankama.dofustouch"
                .encode_utf16()
                .flat_map(|u| u.to_le_bytes())
                .collect();
            let new_utf16: Vec<u8> = target_pkg
                .encode_utf16()
                .flat_map(|u| u.to_le_bytes())
                .collect();
            if orig_utf16.len() == new_utf16.len() {
                replace_all_bytes(&mut buf, &orig_utf16, &new_utf16);
            }
            buf = patch_resources_arsc_label(&buf, new_label)?;
        } else if name.ends_with("ic_launcher_background.png")
            && buf.len() >= 24
            && &buf[0..8] == b"\x89PNG\r\n\x1a\n"
        {
            let w = u32::from_be_bytes([buf[16], buf[17], buf[18], buf[19]]);
            let h = u32::from_be_bytes([buf[20], buf[21], buf[22], buf[23]]);
            buf = build_solid_rgb_png(w, h, clone_badge_rgb(target_pkg));
        } else if name.ends_with(".dex") {
            let orig_slash = b"com/ankama/dofustouch";
            let new_slash = target_pkg.replace('.', "/");
            let new_slash_bytes = new_slash.as_bytes();
            if orig_slash.len() == new_slash_bytes.len() {
                replace_all_bytes(&mut buf, orig_slash, new_slash_bytes);
            }
            let orig_dot = b"com.ankama.dofustouch";
            let new_dot_bytes = target_pkg.as_bytes();
            if orig_dot.len() == new_dot_bytes.len() {
                replace_all_bytes(&mut buf, orig_dot, new_dot_bytes);
            }
            if buf.len() > 32 {
                let sha1_digest = compute_sha1(&buf[32..]);
                buf[12..32].copy_from_slice(&sha1_digest);
                let adler = compute_adler32(&buf[12..]);
                buf[8..12].copy_from_slice(&adler.to_le_bytes());
            }
        }

        // Keep native libraries and resources.arsc stored (uncompressed) for 4K alignment
        let compression = if name.ends_with(".so") || name == "resources.arsc" {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };

        let options = SimpleFileOptions::default()
            .compression_method(compression)
            .unix_permissions(0o644);

        zip_out.start_file(name, options)?;
        zip_out.write_all(&buf)?;
    }

    zip_out.finish()?;
    Ok(())
}

pub fn format_clone_install_error_message(raw_error: &str) -> String {
    if raw_error.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE")
        || raw_error.contains("INSTALL_PARSE_FAILED_INCONSISTENT_CERTIFICATES")
    {
        return "Mise à jour du clone impossible car une version précédente avait été signée avec l'ancienne clé de test. Désinstallez cet ancien clone une seule fois sur votre tablette, puis relancez « Préparer (1 clic) ». Toutes les futures mises à jour utiliseront ensuite la clé unique de ce PC sans réinstallation.".to_string();
    }
    format!("Échec de l'installation du clone : {}", raw_error.trim())
}

static CLONE_PREP_LOCK: tokio::sync::OnceCell<tokio::sync::Mutex<()>> =
    tokio::sync::OnceCell::const_new();

/// Orchestrates 1-click extraction, split merging, DEX/AXML mutation, signing, and installation of a cloned slot.
pub async fn create_and_install_cloned_account(
    adb: &AdbClient,
    serial: &str,
    slot: u8,
    cache_dir: &Path,
    tools_dir: &Path,
    log_tx: Option<mpsc::Sender<String>>,
) -> Result<String> {
    let prep_mutex = CLONE_PREP_LOCK
        .get_or_init(|| async { tokio::sync::Mutex::new(()) })
        .await;
    let _prep_guard = prep_mutex.lock().await;

    let send_log = |msg: String| {
        let tx = log_tx.clone();
        async move {
            if let Some(t) = tx {
                let _ = t.send(msg).await;
            }
        }
    };

    let slot_num = slot.clamp(2, 10);
    let clone_idx = slot_num - 1;
    // 21-byte package name matching exact length of com.ankama.dofustouch
    let target_pkg = format!("com.ankama.dofustouc{}", clone_idx);
    let app_label = format!("DOFUS Touch #{}", clone_idx);

    send_log(format!(
        "[CLONAGE] ⚡ Démarrage du clonage natif DTSync pour le Compte {} (package: {})...",
        slot_num, target_pkg
    ))
    .await;

    check_java_runtime(tools_dir).await?;
    let _ = find_uber_apk_signer(tools_dir)?;

    tokio::fs::create_dir_all(cache_dir).await?;
    let raw_abi = adb
        .shell_async(serial, &["getprop", "ro.product.cpu.abi"])
        .await
        .unwrap_or_default();
    let abi_tag: String = raw_abi
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let abi_suffix = if abi_tag.is_empty() {
        "default".to_string()
    } else {
        abi_tag
    };

    let standalone_apk_path = cache_dir.join(format!("dofus_standalone_{}.apk", abi_suffix));

    // Détection de la version installée sur l'appareil pour invalider le cache lors d'une mise à jour Play Store
    let version_cache_file = cache_dir.join(format!("dofus_cached_version_{}.txt", abi_suffix));
    let current_device_version = adb
        .shell_async(serial, &["dumpsys", "package", "com.ankama.dofustouch"])
        .await
        .ok()
        .and_then(|out| {
            for line in out.lines() {
                let trimmed = line.trim();
                if let Some(pos) = trimmed.find("versionCode=") {
                    let sub = &trimmed[pos + 12..];
                    let v: String = sub.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if !v.is_empty() {
                        return Some(v);
                    }
                }
            }
            None
        });

    let cached_version = tokio::fs::read_to_string(&version_cache_file)
        .await
        .ok()
        .map(|s| s.trim().to_string());
    let version_mismatch = match (&current_device_version, &cached_version) {
        (Some(dev_ver), Some(cache_ver)) => dev_ver != cache_ver,
        (Some(_), None) => standalone_apk_path.exists(),
        _ => false,
    };

    let needs_merge = version_mismatch
        || !standalone_apk_path.exists()
        || tokio::fs::metadata(&standalone_apk_path)
            .await
            .map(|m| m.len() < 1000)
            .unwrap_or(true);

    if version_mismatch {
        send_log(
            "[CLONAGE] 🔄 Nouvelle version détectée sur l'appareil. Actualisation du package de base..."
                .into(),
        )
        .await;
    }

    if needs_merge {
        send_log(
            "[CLONAGE] 🔍 Inspection des packages originaux DOFUS Touch sur l'appareil...".into(),
        )
        .await;
        let pm_path_out = adb
            .shell_async(serial, &["pm", "path", "com.ankama.dofustouch"])
            .await?;
        let mut split_paths = Vec::new();
        for line in pm_path_out.lines() {
            let trimmed = line.trim();
            if let Some(p) = trimmed.strip_prefix("package:") {
                let p = p.trim();
                if !p.is_empty() {
                    split_paths.push(p.to_string());
                }
            }
        }

        if split_paths.is_empty() {
            anyhow::bail!(
                "DOFUS Touch n'est pas installé sur l'appareil. Veuillez l'installer avant de cloner."
            );
        }

        if split_paths.len() == 1 {
            send_log(format!(
                "[CLONAGE] 📦 Étape 1/4 : Extraction de l'APK officiel (Compte {})...",
                slot_num
            ))
            .await;
            adb.run_async_with_timeout(
                &[
                    "-s",
                    serial,
                    "pull",
                    &split_paths[0],
                    &standalone_apk_path.to_string_lossy(),
                ],
                std::time::Duration::from_secs(120),
            )
            .await?;
        } else {
            let splits_dir = cache_dir.join(format!("dofus_splits_{}", abi_suffix));
            if splits_dir.exists() {
                let _ = tokio::fs::remove_dir_all(&splits_dir).await;
            }
            tokio::fs::create_dir_all(&splits_dir).await?;
            send_log(format!(
                "[CLONAGE] 📦 Étape 1/4 : Extraction de {} composants split DOFUS Touch...",
                split_paths.len()
            ))
            .await;
            for (idx, sp) in split_paths.iter().enumerate() {
                let filename = Path::new(sp)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let dest = splits_dir.join(&filename);
                send_log(format!(
                    "[CLONAGE] 📥 Téléchargement composant {}/{} ({})...",
                    idx + 1,
                    split_paths.len(),
                    filename
                ))
                .await;
                adb.run_async_with_timeout(
                    &["-s", serial, "pull", sp, &dest.to_string_lossy()],
                    std::time::Duration::from_secs(120),
                )
                .await?;
            }

            send_log("[CLONAGE] ⚙️ Fusion intelligente des splits en APK autonome...".into())
                .await;
            crate::storage::verify_jre_companions_once()?;
            let apk_editor_jar = find_apk_editor(tools_dir)?;
            let java_bin = find_verified_java_executable(tools_dir)?;
            let mut cmd = tokio::process::Command::new(&java_bin);
            #[cfg(windows)]
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            cmd.kill_on_drop(true)
                .stdin(std::process::Stdio::null())
                .arg("-jar")
                .arg(&apk_editor_jar)
                .arg("m")
                .arg("-i")
                .arg(&splits_dir)
                .arg("-o")
                .arg(&standalone_apk_path)
                .arg("-clean-meta")
                .arg("-extractNativeLibs")
                .arg("false")
                .arg("-f");

            let output = tokio::time::timeout(std::time::Duration::from_secs(120), cmd.output())
                .await
                .map_err(|_| {
                    anyhow::anyhow!(
                        "Délai dépassé (120s) lors de la fusion APK avec APKEditor.jar"
                    )
                })?
                .context("Échec d'exécution de APKEditor.jar pour la fusion des splits")?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                let out = String::from_utf8_lossy(&output.stdout);
                anyhow::bail!("Échec de fusion des splits APK: {}\n{}", err, out);
            }
            send_log("[CLONAGE] ✅ APK autonome unifié fusionné avec succès !".into()).await;
            let _ = tokio::fs::remove_dir_all(&splits_dir).await;
        }

        if let Some(ref ver) = current_device_version {
            let _ = tokio::fs::write(&version_cache_file, ver).await;
        }
    } else {
        send_log(format!(
            "[CLONAGE] 📦 Étape 1/4 : APK de base prêt dans le cache (Compte {}) !",
            slot_num
        ))
        .await;
    }

    // 2. Clone and mutate APK
    send_log(format!(
        "[CLONAGE] 🧬 Étape 2/4 : Mutation d'identité ({}) & patch AXML (Compte {})...",
        target_pkg, slot_num
    ))
    .await;
    let unsigned_apk_path = cache_dir.join(format!("unsigned_{}.apk", target_pkg));
    let base_copy = standalone_apk_path.clone();
    let unsigned_copy = unsigned_apk_path.clone();
    let tgt_copy = target_pkg.clone();
    let lbl_copy = app_label.clone();
    tokio::task::spawn_blocking(move || clone_apk(&base_copy, &tgt_copy, &lbl_copy, &unsigned_copy))
        .await
        .context("Le thread de clonage APK a échoué")??;

    // 3. Sign and ZipAlign 4K
    send_log(format!(
        "[CLONAGE] 🔐 Étape 3/4 : Alignement ZipAlign 4K & Signature RSA-2048 (Compte {})...",
        slot_num
    ))
    .await;
    let signed_dir = cache_dir.join(format!("signed_{}", target_pkg));
    let signed_apk_path = sign_apk(&unsigned_apk_path, &signed_dir, tools_dir).await?;

    if unsigned_apk_path.exists() {
        let _ = tokio::fs::remove_file(&unsigned_apk_path).await;
    }

    // 4. Install via ADB
    send_log(format!(
        "[CLONAGE] 🚀 Étape 4/4 : Déploiement ADB ultra-rapide sur l'appareil (Compte {})...",
        slot_num
    ))
    .await;
    let install_res = adb.install_apk_file(serial, &signed_apk_path).await;
    let _ = tokio::fs::remove_dir_all(&signed_dir).await;
    let install_out = match install_res {
        Ok(out) => out,
        Err(e) => {
            anyhow::bail!("{}", format_clone_install_error_message(&e.to_string()));
        }
    };
    if install_out.contains("Failure") || install_out.contains("Error") {
        anyhow::bail!("{}", format_clone_install_error_message(&install_out));
    }

    // 5. Verify installation
    let is_installed = adb.is_package_installed(serial, 0, &target_pkg).await;
    if !is_installed {
        let check = adb
            .shell_async(serial, &["pm", "list", "packages", "--user", "0", &target_pkg])
            .await
            .unwrap_or_default();
        if !check.contains(&target_pkg) {
            anyhow::bail!(
                "Le package {} n'apparaît pas comme installé après le déploiement.",
                target_pkg
            );
        }
    }

    send_log(format!(
        "[SUCCESS] ✨ Compte {} (Clone DTSync) prêt et opérationnel !",
        slot_num
    ))
    .await;
    Ok(format!("Clone {} installé avec succès", target_pkg))
}
