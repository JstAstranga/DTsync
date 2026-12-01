use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::time::{sleep, Duration};
use super::users::{parse_users, AndroidUserAccount, DetectedAccountStatus};
use super::AdbClient;

static PENDING_PP_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PendingPlayProtectState {
    prev_verify: Option<String>,
    prev_consent: Option<String>,
}

fn pending_play_protect_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|d| PathBuf::from(d).join("DTSync").join("pending_play_protect.json"))
}

fn record_pending_play_protect(serial: &str, prev_verify: Option<&str>, prev_consent: Option<&str>) {
    if serial.is_empty() {
        return;
    }
    let Some(path) = pending_play_protect_path() else {
        return;
    };
    let _g = PENDING_PP_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut map: HashMap<String, PendingPlayProtectState> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    map.insert(
        serial.to_string(),
        PendingPlayProtectState {
            prev_verify: prev_verify.map(str::to_string),
            prev_consent: prev_consent.map(str::to_string),
        },
    );
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = crate::storage::atomic_write_str(&path, &json);
    }
}

fn clear_pending_play_protect(serial: &str) {
    let Some(path) = pending_play_protect_path() else {
        return;
    };
    let _g = PENDING_PP_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    if !path.exists() {
        return;
    }
    let mut map: HashMap<String, PendingPlayProtectState> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if map.remove(serial).is_some() {
        if map.is_empty() {
            let _ = std::fs::remove_file(&path);
        } else if let Ok(json) = serde_json::to_string_pretty(&map) {
            let _ = crate::storage::atomic_write_str(&path, &json);
        }
    }
}

impl AdbClient {
    pub async fn get_users(&self, serial: &str) -> Vec<AndroidUserAccount> {
        if let Ok(out) = self.shell_async(serial, &["pm", "list", "users"]).await {
            let users = parse_users(&out);
            if !users.is_empty() {
                return users;
            }
        }
        parse_users("")
    }

    pub async fn get_installed_dofus_users(&self, serial: &str) -> Vec<u32> {
        let mut installed = Vec::new();
        if let Ok(out) = self.shell_async(serial, &["dumpsys", "package", "com.ankama.dofustouch"]).await {
            for line in out.lines() {
                let trimmed = line.trim();
                if let Some(u_idx) = trimmed.find("User ") {
                    let rem = &trimmed[u_idx + 5..];
                    if let Some(colon) = rem.find(':')
                        && let Ok(uid) = rem[..colon].trim().parse::<u32>()
                            && trimmed.contains("installed=true")
                                && !installed.contains(&uid) {
                                    installed.push(uid);
                                }
                }
            }
        }
        if installed.is_empty() {
            let mut candidate_uids = vec![0];
            if let Ok(out) = self.shell_async(serial, &["pm", "list", "users"]).await {
                for u in parse_users(&out) {
                    if !candidate_uids.contains(&u.id) {
                        candidate_uids.push(u.id);
                    }
                }
            }
            for uid in candidate_uids {
                if self.is_package_installed(serial, uid, "com.ankama.dofustouch").await
                    && !installed.contains(&uid) {
                        installed.push(uid);
                    }
            }
        }
        installed
    }

    pub async fn detect_accounts_detailed(&self, serial: &str, manufacturer: &str) -> Vec<DetectedAccountStatus> {
        let (pm_res, installed_uids, installed_packages, pkg_versions) = tokio::join!(
            self.shell_async(serial, &["pm", "list", "users"]),
            self.get_installed_dofus_users(serial),
            self.get_installed_dtsync_packages(serial),
            self.get_installed_package_version_codes(serial),
        );
        let pm_out = pm_res.unwrap_or_default();
        let mut accounts = super::users::classify_detected_accounts_with_clones(&pm_out, &installed_uids, &installed_packages, manufacturer);
        if let Some(&official_ver) = pkg_versions.get("com.ankama.dofustouch") {
            for acc in &mut accounts {
                if acc.slot >= 2
                    && acc.state == super::users::AccountDetectionState::Ready
                    && let Some(uid) = acc.user_id
                    && (2..=4).contains(&uid)
                {
                    let clone_idx = uid - 1;
                    let primary_pkg = format!("com.ankama.dofustouc{}", clone_idx);
                    let legacy_pkg = format!("com.ankama.dofustouch.dtsync{}", clone_idx);
                    let clone_ver = pkg_versions.get(&primary_pkg).or_else(|| pkg_versions.get(&legacy_pkg));
                    if let Some(&cv) = clone_ver
                        && cv < official_ver
                    {
                        acc.needs_update = true;
                    }
                }
            }
        }
        accounts
    }

    pub async fn get_installed_package_version_codes(&self, serial: &str) -> std::collections::HashMap<String, u64> {
        type VersionCacheMap = std::collections::HashMap<
            String,
            (std::time::Instant, std::collections::HashMap<String, u64>),
        >;
        static VERSION_CODE_CACHE: std::sync::Mutex<Option<VersionCacheMap>> =
            std::sync::Mutex::new(None);
        {
            let guard = VERSION_CODE_CACHE.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(ref map) = *guard
                && let Some((ts, cached)) = map.get(serial)
                && ts.elapsed() < Duration::from_secs(30)
            {
                return cached.clone();
            }
        }
        let cmd = "for p in com.ankama.dofustouch com.ankama.dofustouc1 com.ankama.dofustouc2 com.ankama.dofustouc3 com.ankama.dofustouch.dtsync1 com.ankama.dofustouch.dtsync2 com.ankama.dofustouch.dtsync3; do \
                   vc=$(dumpsys package \"$p\" 2>/dev/null | grep -m1 'versionCode='); \
                   if [ -n \"$vc\" ]; then echo \"$p|$vc\"; fi; done";
        let Ok(out) = self.shell_async(serial, &[cmd]).await else {
            return std::collections::HashMap::new();
        };
        let parsed = parse_version_code_lines(&out);
        let mut guard = VERSION_CODE_CACHE.lock().unwrap_or_else(|p| p.into_inner());
        guard
            .get_or_insert_with(std::collections::HashMap::new)
            .insert(serial.to_string(), (std::time::Instant::now(), parsed.clone()));
        parsed
    }

    pub async fn set_battery_optimization_whitelist(&self, serial: &str, enabled: bool) -> Result<usize> {
        let mut pkgs = self.get_installed_dtsync_packages(serial).await;
        if !pkgs.iter().any(|p| p == "com.ankama.dofustouch") {
            pkgs.insert(0, "com.ankama.dofustouch".to_string());
        }
        let (batch, count) = build_battery_optimization_batch_cmd(&pkgs, enabled);
        if !batch.is_empty() {
            self.shell_async(serial, &[&batch]).await?;
        }
        Ok(count)
    }

    pub async fn whitelist_battery_optimization(&self, serial: &str) -> Result<usize> {
        self.set_battery_optimization_whitelist(serial, true).await
    }

    pub async fn get_installed_dtsync_packages(&self, serial: &str) -> Vec<String> {
        let mut pkgs = Vec::new();
        if let Ok(out) = self
            .shell_async(serial, &["pm", "list", "packages", "--user", "0", "com.ankama.dofustouc"])
            .await
        {
            for line in out.lines() {
                let trimmed = line.trim();
                if let Some(pkg) = trimmed.strip_prefix("package:")
                    && (pkg.starts_with("com.ankama.dofustouch") || pkg.starts_with("com.ankama.dofustouc")) {
                        pkgs.push(pkg.to_string());
                }
            }
        }
        pkgs
    }

    pub async fn is_package_installed(&self, serial: &str, user_id: u32, package: &str) -> bool {
        let user_str = user_id.to_string();
        if let Ok(out) = self.shell_async(serial, &["pm", "list", "packages", "--user", &user_str, package]).await {
            parse_package_installed_output(&out, package)
        } else {
            false
        }
    }

    pub async fn install_existing_package(&self, serial: &str, user_id: u32, package: &str) -> Result<String> {
        let user_str = user_id.to_string();
        let out = self.shell_async(serial, &["pm", "install-existing", "--user", &user_str, package]).await?;
        if out.contains("Error:") || out.contains("Exception") {
            anyhow::bail!("pm install-existing failed for user {} pkg {}: {}", user_id, package, out.trim());
        }
        Ok(out)
    }

    pub async fn install_existing_dofus(&self, serial: &str, user_id: u32) -> Result<String> {
        self.install_existing_package(serial, user_id, "com.ankama.dofustouch").await
    }

    pub async fn create_and_install_clone(&self, serial: &str) -> Result<u32> {
        // 1. Check if a clone profile already exists
        let pm_out = self.shell_async(serial, &["pm", "list", "users"]).await.unwrap_or_default();
        let raw_users = super::users::parse_raw_users(&pm_out);

        let secondary_user = raw_users.iter().find(|u| {
            u.id != 0
                && ((u.flags & 0x00000020) != 0
                    || u.id == 10
                    || u.raw_name.to_lowercase().contains("work"))
        });

        let existing_clone = raw_users.iter().find(|u| {
            u.id != 0
                && secondary_user.map(|i| i.id != u.id).unwrap_or(true)
                && (u.id == 999
                    || u.id == 13
                    || (u.flags & 0x00001000) != 0
                    || u.raw_name.to_lowercase().contains("dual")
                    || u.raw_name.to_lowercase().contains("clone")
                    || u.raw_name.to_lowercase().contains("twin")
                    || u.raw_name.to_lowercase().contains("parallel"))
        });

        if let Some(cu) = existing_clone {
            let user_id = cu.id;
            let user_str = user_id.to_string();
            let _ = self.shell_async(serial, &["am", "start-user", &user_str]).await;
            if !self.is_package_installed(serial, user_id, "com.ankama.dofustouch").await {
                self.install_existing_package(serial, user_id, "com.ankama.dofustouch").await?;
            }
            return Ok(user_id);
        }

        // 2. Attempt creation of clone profile via standard Android ADB commands (cmd package first, then pm fallback)
        let create_res = self.shell_async(
            serial,
            &[
                "cmd", "package", "create-user",
                "--profileOf", "0",
                "--user-type", "android.os.usertype.profile.CLONE",
                "Clone",
            ],
        ).await;

        let out_str = match create_res {
            Ok(ref s) if s.contains("created user id") || s.contains("Success") => s.clone(),
            _ => {
                self.shell_async(
                    serial,
                    &[
                        "pm", "create-user",
                        "--profileOf", "0",
                        "--userType", "android.os.usertype.profile.CLONE",
                        "Clone",
                    ],
                ).await.unwrap_or_else(|e| e.to_string())
            }
        };

        if out_str.contains("SecurityException") && (out_str.contains("MANAGE_USERS") || out_str.contains("permission")) {
            anyhow::bail!(
                "Erreur de sécurité Xiaomi/MIUI : veuillez activer 'Débogage USB (paramètres de sécurité)' dans les Options pour les développeurs pour autoriser la création de profils."
            );
        }

        if out_str.to_lowercase().contains("knox") || out_str.contains("SecurityException: Knox") {
            anyhow::bail!(
                "Restriction Knox : Samsung One UI bloque la création de profils secondaires via ADB."
            );
        }

        let created_user_id = if let Some(id) = parse_created_user_id(&out_str) {
            id
        } else {
            let new_pm_out = self.shell_async(serial, &["pm", "list", "users"]).await.unwrap_or_default();
            let new_users = super::users::parse_raw_users(&new_pm_out);
            let newly_created = new_users.into_iter().find(|u| {
                u.id != 0
                    && secondary_user.map(|i| i.id != u.id).unwrap_or(true)
                    && !raw_users.iter().any(|old| old.id == u.id)
            });

            if let Some(nu) = newly_created {
                nu.id
            } else {
                anyhow::bail!("Échec de création du profil clone: {}", out_str.trim());
            }
        };

        // 3. Initialize/wake user in background
        let user_str = created_user_id.to_string();
        let _ = self.shell_async(serial, &["am", "start-user", &user_str]).await;

        // 4. Install Dofus Touch in the newly created clone profile
        let install_res = self.install_existing_package(serial, created_user_id, "com.ankama.dofustouch").await;
        if let Err(e) = install_res {
            anyhow::bail!(
                "Profil clone {} créé avec succès, mais échec de l'activation du jeu: {}",
                created_user_id, e
            );
        }

        Ok(created_user_id)
    }

    pub async fn install_apk_file(&self, serial: &str, apk_path: &Path) -> Result<String> {
        let prev_verify = self
            .shell_async(serial, &["settings", "get", "global", "verifier_verify_adb_installs"])
            .await
            .ok()
            .map(|s| s.trim().to_string());
        let prev_consent = self
            .shell_async(serial, &["settings", "get", "global", "package_verifier_user_consent"])
            .await
            .ok()
            .map(|s| s.trim().to_string());

        record_pending_play_protect(serial, prev_verify.as_deref(), prev_consent.as_deref());
        let _ = self.shell_async(serial, &["settings", "put", "global", "verifier_verify_adb_installs", "0"]).await;
        let _ = self.shell_async(serial, &["settings", "put", "global", "package_verifier_user_consent", "-1"]).await;

        struct PlayProtectRestoreGuard {
            adb_path: std::path::PathBuf,
            serial: String,
            prev_verify: Option<String>,
            prev_consent: Option<String>,
            armed: bool,
        }
        impl Drop for PlayProtectRestoreGuard {
            fn drop(&mut self) {
                if !self.armed {
                    return;
                }
                let adb = self.adb_path.clone();
                let ser = self.serial.clone();
                let pv = self.prev_verify.clone();
                let pc = self.prev_consent.clone();
                let restore = move || {
                    let run_setting = |key: &str, val: Option<&str>| -> bool {
                        let mut c = std::process::Command::new(&adb);
                        if !ser.is_empty() {
                            c.args(["-s", &ser]);
                        }
                        c.arg("shell");
                        c.args(play_protect_restore_args(key, val));
                        crate::storage::run_sync_command_with_timeout(
                            &mut c,
                            std::time::Duration::from_secs(8),
                            false,
                        )
                        .is_ok_and(|o| o.status.success())
                    };
                    let ok1 = run_setting("verifier_verify_adb_installs", pv.as_deref());
                    let ok2 = run_setting("package_verifier_user_consent", pc.as_deref());
                    if ok1 && ok2 {
                        clear_pending_play_protect(&ser);
                    }
                };
                if tokio::runtime::Handle::try_current().is_ok() {
                    tokio::task::spawn_blocking(restore);
                } else {
                    std::thread::spawn(restore);
                }
            }
        }

        let mut pp_guard = PlayProtectRestoreGuard {
            adb_path: self.adb_path.clone(),
            serial: serial.to_string(),
            prev_verify: prev_verify.clone(),
            prev_consent: prev_consent.clone(),
            armed: true,
        };

        let path_str = apk_path.to_string_lossy().to_string();
        let install_res = self
            .run_async_with_timeout(&["-s", serial, "install", "--user", "0", "-r", "-d", "-g", "-t", &path_str], Duration::from_secs(120))
            .await;

        pp_guard.armed = false;

        // Always restore Android Play Protect ADB verifier settings regardless of install outcome
        if self
            .restore_play_protect_settings(serial, prev_verify.as_deref(), prev_consent.as_deref())
            .await
        {
            clear_pending_play_protect(serial);
        }

        install_res
    }

    async fn restore_play_protect_settings(
        &self,
        serial: &str,
        prev_verify: Option<&str>,
        prev_consent: Option<&str>,
    ) -> bool {
        let mut all_ok = true;
        for (key, prev) in [
            ("verifier_verify_adb_installs", prev_verify),
            ("package_verifier_user_consent", prev_consent),
        ] {
            let args = play_protect_restore_args(key, prev);
            if self.shell_async(serial, &args).await.is_err() {
                all_ok = false;
            }
        }
        all_ok
    }

    pub async fn recover_pending_play_protect(&self, serial: &str) -> bool {
        let Some(path) = pending_play_protect_path() else {
            return false;
        };
        if !path.exists() {
            return false;
        }
        let pending = {
            let _g = PENDING_PP_LOCK.lock().unwrap_or_else(|p| p.into_inner());
            std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<HashMap<String, PendingPlayProtectState>>(&s).ok())
                .and_then(|mut map| map.remove(serial))
        };
        if let Some(st) = pending {
            let ok = self
                .restore_play_protect_settings(
                    serial,
                    st.prev_verify.as_deref(),
                    st.prev_consent.as_deref(),
                )
                .await;
            if ok {
                clear_pending_play_protect(serial);
            }
            return ok;
        }
        false
    }

    pub async fn uninstall_package(&self, serial: &str, user_id: u32, package: &str) -> Result<String> {
        let user_str = user_id.to_string();
        let out = self.shell_async(serial, &["pm", "uninstall", "--user", &user_str, package]).await?;
        if out.contains("Failure") || out.contains("Error") {
            // Only retry bare uninstall on User 0 for non-official clone packages;
            // never risk wiping official User 0 DOFUS Touch when uninstalling a secondary slot/profile.
            if should_allow_bare_uninstall_fallback(user_id, package) {
                let full_out = self.shell_async(serial, &["pm", "uninstall", package]).await.unwrap_or_default();
                if full_out.contains("Success") {
                    return Ok(full_out);
                }
            }
            anyhow::bail!("Échec de la désinstallation de {} (user {}) : {}", package, user_id, out.trim());
        }
        Ok(out)
    }

    pub async fn set_auto_rotation(&self, serial: &str, enabled: bool) -> Result<()> {
        let val = if enabled { "1" } else { "0" };
        self.shell_async(serial, &["settings", "put", "system", "accelerometer_rotation", val]).await?;
        Ok(())
    }

    pub async fn rotate_screen(&self, serial: &str, rotation: u32) -> Result<()> {
        let rot_str = rotation.to_string();
        let _ = self.shell_async(serial, &["settings", "put", "system", "accelerometer_rotation", "0"]).await;
        self.shell_async(serial, &["settings", "put", "system", "user_rotation", &rot_str]).await?;
        Ok(())
    }

    pub async fn get_screen_rotation(&self, serial: &str) -> (bool, u32) {
        let auto_rot = self.shell_async(serial, &["settings", "get", "system", "accelerometer_rotation"])
            .await.unwrap_or_default().trim() == "1";
        let user_rot: u32 = self.shell_async(serial, &["settings", "get", "system", "user_rotation"])
            .await.unwrap_or_default().trim().parse().unwrap_or(0);
        (auto_rot, user_rot)
    }

    pub async fn resolve_launch_activity_for_package(&self, serial: &str, user_id: u32, package: &str) -> String {
        type LaunchActivityMap = HashMap<(String, u32, String), String>;
        static LAUNCH_ACTIVITY_CACHE: std::sync::OnceLock<Mutex<LaunchActivityMap>> =
            std::sync::OnceLock::new();
        let cache = LAUNCH_ACTIVITY_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let key = (serial.to_string(), user_id, package.to_string());
        if let Some(cached) = cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&key)
            .cloned()
        {
            return cached;
        }

        let user_str = user_id.to_string();
        if let Ok(out) = self.shell_async(
            serial,
            &[
                "cmd", "package", "resolve-activity", "--brief",
                "--user", &user_str,
                "-c", "android.intent.category.LAUNCHER",
                package,
            ],
        ).await {
            for line in out.lines() {
                let line = line.trim();
                if line.contains('/') && !line.starts_with("priority=") {
                    let resolved = line.to_string();
                    cache
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(key, resolved.clone());
                    return resolved;
                }
            }
        }
        if package.starts_with("com.ankama.dofustouch") {
            format!("{}/com.ankama.dofustouch.MainActivity", package)
        } else if package.starts_with("com.ankama.dofustouc") {
            format!("{}/{}.MainActivity", package, package)
        } else {
            format!("{}/.MainActivity", package)
        }
    }

    pub async fn resolve_launch_activity(&self, serial: &str, user_id: u32) -> String {
        self.resolve_launch_activity_for_package(serial, user_id, "com.ankama.dofustouch").await
    }

    pub async fn launch_package(&self, serial: &str, user_id: u32, display_id: Option<u32>, package: &str) -> Result<()> {
        let user_str = user_id.to_string();

        // Ensure device is awake and keyguard is dismissed when launching without an already-prepared virtual display
        if display_id.is_none() {
            let _ = self.shell_async(serial, &["input", "keyevent", "224"]).await;
            let _ = self.shell_async(serial, &["wm", "dismiss-keyguard"]).await;
        }

        // 1. Ensure target user profile is active in background if not User 0
        if user_id != 0 {
            let _ = self.shell_async(serial, &["am", "start-user", &user_str]).await;
        } else if package != "com.ankama.dofustouch" {
            // Ensure no stale "Always" default handler traps OAuth login on main app
            self.clear_dofus_preferred_activities(serial).await;
        }

        // 2. Force stop prior lingering instance so Android restarts it on target display
        let _ = self.shell_async(serial, &["am", "force-stop", "--user", &user_str, package]).await;

        // 3. Stabilization delay
        sleep(Duration::from_millis(250)).await;

        // 4. Resolve exact activity component dynamically
        let resolved_act = self.resolve_launch_activity_for_package(serial, user_id, package).await;
        let act = if !resolved_act.is_empty() {
            resolved_act.as_str()
        } else {
            &format!("{}/.MainActivity", package)
        };

        // 5. Launch on target virtual display in Fullscreen (WindowingMode 1)
        if let Some(disp) = display_id {
            let disp_str = disp.to_string();
            let res = self.shell_async(
                serial,
                &[
                    "am", "start",
                    "--user", &user_str,
                    "--display", &disp_str,
                    "--windowingMode", "1",
                    "--activity-exclude-from-recents",
                    "-n", act,
                ],
            ).await;

            let need_fallback = match &res {
                Ok(out) => out.contains("Error:") || out.contains("Exception"),
                Err(_) => true,
            };

            if need_fallback {
                // Fallback: launch using standard launcher intent with package filter
                let fallback_out = self.shell_async(
                    serial,
                    &[
                        "am", "start",
                        "--user", &user_str,
                        "--display", &disp_str,
                        "--windowingMode", "1",
                        "--activity-exclude-from-recents",
                        "-a", "android.intent.action.MAIN",
                        "-c", "android.intent.category.LAUNCHER",
                        "-p", package,
                    ],
                ).await?;

                if fallback_out.contains("Error:") || fallback_out.contains("Exception") {
                    anyhow::bail!("am start failed for User {} on display {}: {}", user_id, disp, fallback_out.trim());
                }
            }
        } else {
            let res = self.shell_async(
                serial,
                &[
                    "am", "start",
                    "--user", &user_str,
                    "-n", act,
                ],
            ).await;
            let need_fallback = match &res {
                Ok(out) => out.contains("Error:") || out.contains("Exception"),
                Err(_) => true,
            };
            if need_fallback {
                let fallback_out = self.shell_async(
                    serial,
                    &[
                        "am", "start",
                        "--user", &user_str,
                        "-a", "android.intent.action.MAIN",
                        "-c", "android.intent.category.LAUNCHER",
                        "-p", package,
                    ],
                ).await?;
                if fallback_out.contains("Error:") || fallback_out.contains("Exception") {
                    anyhow::bail!("am start failed for User {}: {}", user_id, fallback_out.trim());
                }
            }
        }

        Ok(())
    }

    pub async fn launch_dofus(&self, serial: &str, user_id: u32, display_id: Option<u32>) -> Result<()> {
        self.launch_package(serial, user_id, display_id, "com.ankama.dofustouch").await
    }

    pub async fn stop_package(&self, serial: &str, user_id: u32, package: &str) -> Result<()> {
        let user_str = user_id.to_string();
        self.shell_async(serial, &["am", "force-stop", "--user", &user_str, package]).await?;
        Ok(())
    }

    pub async fn stop_dofus(&self, serial: &str, user_id: u32) -> Result<()> {
        self.stop_package(serial, user_id, "com.ankama.dofustouch").await
    }

    pub fn stop_package_sync(&self, serial: &str, user_id: u32, package: &str) -> Result<()> {
        let user_str = user_id.to_string();
        let _ = self.shell(serial, &["am", "force-stop", "--user", &user_str, package]);
        Ok(())
    }

    pub fn stop_dofus_sync(&self, serial: &str, user_id: u32) -> Result<()> {
        self.stop_package_sync(serial, user_id, "com.ankama.dofustouch")
    }
}

/// Returns true only when falling back from `pm uninstall --user` to bare `pm uninstall`
/// cannot accidentally remove the official Play Store app on User 0.
fn play_protect_restore_args<'a>(key: &'a str, val: Option<&'a str>) -> Vec<&'a str> {
    match val {
        Some("null") | None | Some("") => vec!["settings", "delete", "global", key],
        Some(v) if v.chars().all(|c| c.is_ascii_digit() || c == '-') => {
            vec!["settings", "put", "global", key, v]
        }
        _ => vec!["settings", "put", "global", key, "1"],
    }
}

pub fn parse_version_code_lines(raw: &str) -> std::collections::HashMap<String, u64> {
    let mut map = std::collections::HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some((pkg, rest)) = trimmed.split_once('|') else {
            continue;
        };
        if let Some(pos) = rest.find("versionCode=") {
            let sub = &rest[pos + 12..];
            let digits: String = sub.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(vc) = digits.parse::<u64>() {
                map.insert(pkg.trim().to_string(), vc);
            }
        }
    }
    map
}

pub fn should_allow_bare_uninstall_fallback(user_id: u32, package: &str) -> bool {
    user_id == 0 && !package.eq_ignore_ascii_case("com.ankama.dofustouch")
}

pub fn parse_created_user_id(output: &str) -> Option<u32> {
    for line in output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if let Some(pos) = lower.find("created user id") {
            let rest = trimmed[pos + "created user id".len()..].trim();
            let rest = rest.strip_prefix(':').unwrap_or(rest).trim();
            let num_str: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(id) = num_str.parse::<u32>() {
                return Some(id);
            }
        }
    }
    None
}

pub fn build_battery_optimization_batch_cmd(pkgs: &[String], enabled: bool) -> (String, usize) {
    let (sign, mode) = if enabled { ('+', "allow") } else { ('-', "default") };
    let mut cmds = Vec::with_capacity(pkgs.len());
    for pkg in pkgs {
        if !pkg.is_empty() && pkg.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') {
            cmds.push(format!(
                "dumpsys deviceidle whitelist {sign}{pkg} >/dev/null 2>&1; \
                 cmd appops set {pkg} RUN_ANY_IN_BACKGROUND {mode} >/dev/null 2>&1; \
                 cmd appops set {pkg} RUN_IN_BACKGROUND {mode} >/dev/null 2>&1"
            ));
        }
    }
    let count = cmds.len();
    if cmds.is_empty() {
        (String::new(), 0)
    } else {
        (format!("{}; true", cmds.join("; ")), count)
    }
}

pub fn parse_package_installed_output(output: &str, package: &str) -> bool {
    let target = format!("package:{}", package);
    output.lines().any(|l| {
        let trimmed = l.trim();
        trimmed == target || trimmed.ends_with(&format!(":{}", package))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_battery_optimization_batch_cmd_enable_and_disable() {
        let pkgs = vec![
            "com.ankama.dofustouch".to_string(),
            "com.ankama.dofustouc1".to_string(),
            "bad;rm -rf /".to_string(),
            "".to_string(),
            "com.ankama.dofustouch.dtsync_2".to_string(),
        ];

        let (enable_cmd, enable_count) = build_battery_optimization_batch_cmd(&pkgs, true);
        assert_eq!(enable_count, 3);
        assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouch "));
        assert!(enable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
        assert!(enable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_IN_BACKGROUND allow"));
        assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouc1 "));
        assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouch.dtsync_2 "));
        assert!(!enable_cmd.contains("rm -rf"));
        assert!(enable_cmd.ends_with("; true"));

        let (disable_cmd, disable_count) = build_battery_optimization_batch_cmd(&pkgs, false);
        assert_eq!(disable_count, 3);
        assert!(disable_cmd.contains("dumpsys deviceidle whitelist -com.ankama.dofustouch "));
        assert!(disable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_ANY_IN_BACKGROUND default"));
        assert!(disable_cmd.contains("cmd appops set com.ankama.dofustouch RUN_IN_BACKGROUND default"));
        assert!(disable_cmd.contains("dumpsys deviceidle whitelist -com.ankama.dofustouc1 "));
        assert!(!disable_cmd.contains("rm -rf"));
        assert!(disable_cmd.ends_with("; true"));
    }

    #[test]
    fn test_build_battery_optimization_batch_cmd_empty_or_invalid() {
        let pkgs = vec!["".to_string(), "com.evil$(id)".to_string()];
        let (cmd, count) = build_battery_optimization_batch_cmd(&pkgs, true);
        assert_eq!(count, 0);
        assert!(cmd.is_empty());
    }
}
