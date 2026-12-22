use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tokio::time::{sleep, Duration};
use super::users::{parse_users, AndroidUserAccount, DetectedAccountStatus};
use super::AdbClient;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumedEntry {
    pub user_id: u32,
    pub package: String,
    pub component: String,
    pub is_top: bool,
}

pub fn parse_resumed_entries(dumpsys_output: &str) -> Vec<ResumedEntry> {
    let mut entries = Vec::new();

    for raw_line in dumpsys_output.lines() {
        let trimmed = raw_line.trim();
        let is_top = trimmed.starts_with("topResumedActivity=");
        let is_resumed = is_top
            || trimmed.starts_with("mResumedActivity=")
            || trimmed.starts_with("ResumedActivity:");
        if !is_resumed {
            continue;
        }

        let Some(rec_start) = trimmed.find("ActivityRecord{") else {
            continue;
        };
        let inside = &trimmed[rec_start + "ActivityRecord{".len()..];
        let parts: Vec<&str> = inside.split_whitespace().collect();
        // Format: <hash> u<user_id> <pkg>/<component> [t<task>}]
        let mut user_id: Option<u32> = None;
        let mut pkg_comp: Option<&str> = None;

        for token in parts {
            if user_id.is_none()
                && let Some(u_str) = token.strip_prefix('u')
                && !u_str.is_empty()
                && u_str.chars().all(|c| c.is_ascii_digit())
            {
                user_id = u_str.parse::<u32>().ok();
                continue;
            }
            if pkg_comp.is_none() && token.contains('/') {
                pkg_comp = Some(token.trim_end_matches('}'));
            }
        }

        if let (Some(uid), Some(pc)) = (user_id, pkg_comp)
            && let Some((pkg, comp)) = pc.split_once('/')
            && !pkg.is_empty()
        {
            entries.push(ResumedEntry {
                user_id: uid,
                package: pkg.to_string(),
                component: comp.to_string(),
                is_top,
            });
        }
    }

    // Prioritize topResumedActivity entries before deduplicating by (user_id, package)
    entries.sort_by_key(|e| !e.is_top);
    let mut seen: HashSet<(u32, String)> = HashSet::new();
    entries.retain(|e| seen.insert((e.user_id, e.package.clone())));
    entries
}

impl AdbClient {
    pub async fn get_resumed_entries(&self, serial: &str) -> Vec<ResumedEntry> {
        let Ok(out) = self
            .shell_async(
                serial,
                &["dumpsys activity activities 2>/dev/null | grep -E 'topResumedActivity=|mResumedActivity=|ResumedActivity:' || true"],
            )
            .await
        else {
            return Vec::new();
        };
        parse_resumed_entries(&out)
    }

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
        self.get_installed_dofus_users_with_pm(serial, None).await
    }

    pub(crate) async fn get_installed_dofus_users_with_pm(
        &self,
        serial: &str,
        prefetched_pm_users: Option<&str>,
    ) -> Vec<u32> {
        let mut installed = Vec::new();
        if let Ok(out) = self
            .shell_async(serial, &["dumpsys", "package", "com.ankama.dofustouch"])
            .await
        {
            for line in out.lines() {
                let trimmed = line.trim();
                if let Some(u_idx) = trimmed.find("User ") {
                    let rem = &trimmed[u_idx + 5..];
                    if let Some(colon) = rem.find(':')
                        && let Ok(uid) = rem[..colon].trim().parse::<u32>()
                        && trimmed.contains("installed=true")
                        && !installed.contains(&uid)
                    {
                        installed.push(uid);
                    }
                }
            }
        }
        if installed.is_empty() {
            let mut candidate_uids = vec![0];
            let pm_owned;
            let pm_text = match prefetched_pm_users {
                Some(txt) => txt,
                None => {
                    pm_owned = self
                        .shell_async(serial, &["pm", "list", "users"])
                        .await
                        .unwrap_or_default();
                    &pm_owned
                }
            };
            for u in parse_users(pm_text) {
                if !candidate_uids.contains(&u.id) {
                    candidate_uids.push(u.id);
                }
            }
            for uid in candidate_uids {
                if self
                    .is_package_installed(serial, uid, "com.ankama.dofustouch")
                    .await
                    && !installed.contains(&uid)
                {
                    installed.push(uid);
                }
            }
        }
        installed
    }

    pub async fn detect_accounts_detailed(
        &self,
        serial: &str,
        manufacturer: &str,
    ) -> Vec<DetectedAccountStatus> {
        let (pm_res, dumpsys_res) = tokio::join!(
            self.shell_async(serial, &["pm", "list", "users"]),
            self.shell_async(serial, &["dumpsys", "package", "com.ankama.dofustouch"]),
        );
        let pm_out = pm_res.unwrap_or_default();
        let mut installed_uids = Vec::new();
        if let Ok(out) = dumpsys_res {
            for line in out.lines() {
                let trimmed = line.trim();
                if let Some(u_idx) = trimmed.find("User ") {
                    let rem = &trimmed[u_idx + 5..];
                    if let Some(colon) = rem.find(':')
                        && let Ok(uid) = rem[..colon].trim().parse::<u32>()
                        && trimmed.contains("installed=true")
                        && !installed_uids.contains(&uid)
                    {
                        installed_uids.push(uid);
                    }
                }
            }
        }
        if installed_uids.is_empty() {
            let mut candidate_uids = vec![0];
            for u in parse_users(&pm_out) {
                if !candidate_uids.contains(&u.id) {
                    candidate_uids.push(u.id);
                }
            }
            for uid in candidate_uids {
                if self
                    .is_package_installed(serial, uid, "com.ankama.dofustouch")
                    .await
                    && !installed_uids.contains(&uid)
                {
                    installed_uids.push(uid);
                }
            }
        }
        super::users::classify_detected_accounts(&pm_out, &installed_uids, manufacturer)
    }

    pub async fn set_battery_optimization_whitelist(
        &self,
        serial: &str,
        enabled: bool,
    ) -> Result<usize> {
        let mut uids = self.get_installed_dofus_users(serial).await;
        if !uids.contains(&0) {
            uids.insert(0, 0);
        }
        let (batch, count) = build_battery_optimization_batch_cmd(&uids, enabled);
        if !batch.is_empty() {
            self.shell_async(serial, &[&batch]).await?;
        }
        Ok(count)
    }

    pub async fn is_package_installed(&self, serial: &str, user_id: u32, package: &str) -> bool {
        if super::validate_package_name(package).is_err() {
            return false;
        }
        let user_str = user_id.to_string();
        if let Ok(out) = self
            .shell_async(serial, &["pm", "list", "packages", "--user", &user_str, package])
            .await
        {
            parse_package_installed_output(&out, package)
        } else {
            false
        }
    }

    pub async fn install_existing_package_with_tcp_addr(
        &self,
        tcp_addr: &str,
        serial: &str,
        user_id: u32,
        package: &str,
    ) -> Result<String> {
        super::validate_package_name(package)?;
        let user_str = user_id.to_string();
        let out = self
            .shell_with_tcp_addr_or_fallback(
                tcp_addr,
                serial,
                &["pm", "install-existing", "--user", &user_str, package],
            )
            .await?;
        if super::shell_output_has_error(&out) {
            anyhow::bail!(
                "pm install-existing failed for user {} pkg {}: {}",
                user_id,
                package,
                out.trim()
            );
        }
        Ok(out)
    }

    pub async fn install_existing_package(
        &self,
        serial: &str,
        user_id: u32,
        package: &str,
    ) -> Result<String> {
        self.install_existing_package_with_tcp_addr(super::ADB_TCP_ADDR, serial, user_id, package)
            .await
    }

    pub async fn install_existing_dofus(&self, serial: &str, user_id: u32) -> Result<String> {
        self.install_existing_package(serial, user_id, "com.ankama.dofustouch")
            .await
    }

    pub async fn uninstall_package(
        &self,
        serial: &str,
        user_id: u32,
        package: &str,
    ) -> Result<String> {
        super::validate_package_name(package)?;
        if user_id == 0 && package.eq_ignore_ascii_case("com.ankama.dofustouch") {
            anyhow::bail!(
                "Refus de désinstaller le jeu officiel com.ankama.dofustouch sur le profil principal (User 0)."
            );
        }
        let user_str = user_id.to_string();
        let out = self
            .shell_async(serial, &["pm", "uninstall", "--user", &user_str, package])
            .await?;
        if super::shell_output_has_error(&out) {
            anyhow::bail!(
                "Échec de la désinstallation de {} (user {}) : {}",
                package,
                user_id,
                out.trim()
            );
        }
        Ok(out)
    }

    pub async fn set_auto_rotation(&self, serial: &str, enabled: bool) -> Result<()> {
        let val = if enabled { "1" } else { "0" };
        self.shell_checked_async(
            serial,
            &["settings", "put", "system", "accelerometer_rotation", val],
        )
        .await?;
        Ok(())
    }

    pub async fn rotate_screen(&self, serial: &str, rotation: u32) -> Result<()> {
        let rot_str = rotation.to_string();
        let _ = self
            .shell_checked_async(
                serial,
                &["settings", "put", "system", "accelerometer_rotation", "0"],
            )
            .await;
        self.shell_checked_async(
            serial,
            &["settings", "put", "system", "user_rotation", &rot_str],
        )
        .await?;
        Ok(())
    }

    pub async fn get_screen_rotation(&self, serial: &str) -> (bool, u32) {
        let auto_rot = self
            .shell_async(serial, &["settings", "get", "system", "accelerometer_rotation"])
            .await
            .unwrap_or_default()
            .trim()
            == "1";
        let user_rot: u32 = self
            .shell_async(serial, &["settings", "get", "system", "user_rotation"])
            .await
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(0);
        (auto_rot, user_rot)
    }

    pub async fn resolve_launch_activity_for_package(
        &self,
        serial: &str,
        user_id: u32,
        package: &str,
    ) -> String {
        if super::validate_package_name(package).is_err() {
            return String::new();
        }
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
        if let Ok(out) = self
            .shell_async(
                serial,
                &[
                    "cmd",
                    "package",
                    "resolve-activity",
                    "--brief",
                    "--user",
                    &user_str,
                    "-c",
                    "android.intent.category.LAUNCHER",
                    package,
                ],
            )
            .await
        {
            for line in out.lines() {
                let line = line.trim();
                if line.contains('/')
                    && !line.starts_with("priority=")
                    && line.len() <= 200
                    && line
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-'))
                {
                    let resolved = line.to_string();
                    cache
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(key, resolved.clone());
                    return resolved;
                }
            }
        }
        if package == "com.ankama.dofustouch" {
            "com.ankama.dofustouch/com.ankama.dofustouch.MainActivity".to_string()
        } else {
            format!("{}/.MainActivity", package)
        }
    }

    pub async fn resolve_launch_activity(&self, serial: &str, user_id: u32) -> String {
        self.resolve_launch_activity_for_package(serial, user_id, "com.ankama.dofustouch")
            .await
    }

    pub async fn launch_package(
        &self,
        serial: &str,
        user_id: u32,
        display_id: Option<u32>,
        package: &str,
    ) -> Result<()> {
        super::validate_package_name(package)?;
        let user_str = user_id.to_string();

        // Ensure device is awake and keyguard is dismissed when launching without an already-prepared virtual display
        if display_id.is_none() {
            let _ = self.shell_async(serial, &["input", "keyevent", "224"]).await;
            let _ = self.shell_async(serial, &["wm", "dismiss-keyguard"]).await;
        }

        // 1. Ensure target user profile is active in background if not User 0
        if user_id != 0 {
            let _ = self
                .shell_async(serial, &["am", "start-user", &user_str])
                .await;
        }

        // 2. Force stop prior lingering instance so Android restarts it on target display
        let _ = self
            .shell_async(serial, &["am", "force-stop", "--user", &user_str, package])
            .await;

        // 3. Stabilization delay
        sleep(Duration::from_millis(250)).await;

        // 4. Resolve exact activity component dynamically
        let resolved_act = self
            .resolve_launch_activity_for_package(serial, user_id, package)
            .await;
        let act = if !resolved_act.is_empty() {
            resolved_act.as_str()
        } else {
            &format!("{}/.MainActivity", package)
        };

        // 5. Launch on target virtual display in Fullscreen (WindowingMode 1)
        if let Some(disp) = display_id {
            let disp_str = disp.to_string();
            let res = self
                .shell_async(
                    serial,
                    &[
                        "am",
                        "start",
                        "--user",
                        &user_str,
                        "--display",
                        &disp_str,
                        "--windowingMode",
                        "1",
                        "--activity-exclude-from-recents",
                        "-n",
                        act,
                    ],
                )
                .await;

            let need_fallback = match &res {
                Ok(out) => out.contains("Error:") || out.contains("Exception"),
                Err(_) => true,
            };

            if need_fallback {
                let fallback_out = self
                    .shell_async(
                        serial,
                        &[
                            "am",
                            "start",
                            "--user",
                            &user_str,
                            "--display",
                            &disp_str,
                            "--windowingMode",
                            "1",
                            "--activity-exclude-from-recents",
                            "-a",
                            "android.intent.action.MAIN",
                            "-c",
                            "android.intent.category.LAUNCHER",
                            "-p",
                            package,
                        ],
                    )
                    .await?;

                if fallback_out.contains("Error:") || fallback_out.contains("Exception") {
                    anyhow::bail!(
                        "am start failed for User {} on display {}: {}",
                        user_id,
                        disp,
                        fallback_out.trim()
                    );
                }
            }
        } else {
            let res = self
                .shell_async(serial, &["am", "start", "--user", &user_str, "-n", act])
                .await;
            let need_fallback = match &res {
                Ok(out) => out.contains("Error:") || out.contains("Exception"),
                Err(_) => true,
            };
            if need_fallback {
                let fallback_out = self
                    .shell_async(
                        serial,
                        &[
                            "am",
                            "start",
                            "--user",
                            &user_str,
                            "-a",
                            "android.intent.action.MAIN",
                            "-c",
                            "android.intent.category.LAUNCHER",
                            "-p",
                            package,
                        ],
                    )
                    .await?;
                if fallback_out.contains("Error:") || fallback_out.contains("Exception") {
                    anyhow::bail!("am start failed for User {}: {}", user_id, fallback_out.trim());
                }
            }
        }

        Ok(())
    }

    pub async fn stop_package(&self, serial: &str, user_id: u32, package: &str) -> Result<()> {
        super::validate_package_name(package)?;
        let user_str = user_id.to_string();
        self.shell_checked_async(serial, &["am", "force-stop", "--user", &user_str, package])
            .await?;
        Ok(())
    }

    /// Force-stops multiple `(user_id, package)` targets in a single batched `adb shell` call
    /// so closing 3-4 accounts or disconnecting over Wi-Fi finishes in one round-trip.
    pub async fn stop_packages_batch(&self, serial: &str, targets: &[(u32, String)]) -> Result<usize> {
        let mut seen = HashSet::new();
        let mut cmds = Vec::new();
        for (uid, pkg) in targets {
            let clean = pkg.trim();
            if clean.is_empty()
                || !clean
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            {
                continue;
            }
            if seen.insert((*uid, clean.to_string())) {
                cmds.push(format!("am force-stop --user {} {} 2>/dev/null", uid, clean));
            }
        }
        if cmds.is_empty() {
            return Ok(0);
        }
        let batch = format!("{}; true", cmds.join("; "));
        let _ = self.shell_async(serial, &[&batch]).await;
        Ok(cmds.len())
    }

    pub fn stop_package_sync(&self, serial: &str, user_id: u32, package: &str) -> Result<()> {
        super::validate_package_name(package)?;
        let user_str = user_id.to_string();
        let _ = self.shell(serial, &["am", "force-stop", "--user", &user_str, package]);
        Ok(())
    }
}

pub fn parse_created_user_id(output: &str) -> Option<u32> {
    for line in output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if let Some(pos) = lower.find("created user id") {
            let rest = lower[pos + "created user id".len()..].trim();
            let rest = rest.strip_prefix(':').unwrap_or(rest).trim();
            let num_str: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(id) = num_str.parse::<u32>() {
                return Some(id);
            }
        }
    }
    None
}

/// Builds a batched Android Doze whitelist + per-profile `appops` command for `com.ankama.dofustouch`
/// across all native Android profile UIDs (User 0, Island/Work, Dual App, Secure Folder).
pub fn build_battery_optimization_batch_cmd(user_ids: &[u32], enabled: bool) -> (String, usize) {
    let mut unique_uids = Vec::with_capacity(user_ids.len());
    for &uid in user_ids {
        if !unique_uids.contains(&uid) {
            unique_uids.push(uid);
        }
    }
    if unique_uids.is_empty() {
        return (String::new(), 0);
    }

    let (sign, mode) = if enabled {
        ('+', "allow")
    } else {
        ('-', "default")
    };
    let pkg = "com.ankama.dofustouch";
    let mut cmds = Vec::with_capacity(unique_uids.len() + 1);
    cmds.push(format!("dumpsys deviceidle whitelist {sign}{pkg} >/dev/null 2>&1"));
    for uid in &unique_uids {
        cmds.push(format!(
            "cmd appops set --user {uid} {pkg} RUN_ANY_IN_BACKGROUND {mode} >/dev/null 2>&1; \
             cmd appops set --user {uid} {pkg} RUN_IN_BACKGROUND {mode} >/dev/null 2>&1"
        ));
    }
    (format!("{}; true", cmds.join("; ")), unique_uids.len())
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
    fn test_parse_resumed_entries_samsung_multi_display() {
        let dump = r#"
      topResumedActivity=ActivityRecord{232429246 u10 com.ankama.dofustouch/.MainActivity t587}
      topResumedActivity=ActivityRecord{151893051 u0 com.sec.android.app.launcher/.activities.LauncherActivity t519}
  ResumedActivity: ActivityRecord{232429246 u10 com.ankama.dofustouch/.MainActivity t587}
        "#;
        let parsed = parse_resumed_entries(dump);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].user_id, 10);
        assert_eq!(parsed[0].package, "com.ankama.dofustouch");
        assert!(parsed[0].is_top);
        assert_eq!(parsed[1].user_id, 0);
        assert_eq!(parsed[1].package, "com.sec.android.app.launcher");
    }

    #[test]
    fn test_build_battery_optimization_batch_cmd_enable_and_disable() {
        let uids = vec![0, 10, 13, 150, 10];

        let (enable_cmd, enable_count) = build_battery_optimization_batch_cmd(&uids, true);
        assert_eq!(enable_count, 4);
        assert!(enable_cmd.contains("dumpsys deviceidle whitelist +com.ankama.dofustouch "));
        assert!(enable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
        assert!(enable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_IN_BACKGROUND allow"));
        assert!(enable_cmd.contains("cmd appops set --user 10 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
        assert!(enable_cmd.contains("cmd appops set --user 13 com.ankama.dofustouch RUN_IN_BACKGROUND allow"));
        assert!(enable_cmd.contains("cmd appops set --user 150 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND allow"));
        assert!(enable_cmd.ends_with("; true"));

        let (disable_cmd, disable_count) = build_battery_optimization_batch_cmd(&uids, false);
        assert_eq!(disable_count, 4);
        assert!(disable_cmd.contains("dumpsys deviceidle whitelist -com.ankama.dofustouch "));
        assert!(disable_cmd.contains("cmd appops set --user 0 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND default"));
        assert!(disable_cmd.contains("cmd appops set --user 10 com.ankama.dofustouch RUN_IN_BACKGROUND default"));
        assert!(disable_cmd.contains("cmd appops set --user 150 com.ankama.dofustouch RUN_ANY_IN_BACKGROUND default"));
        assert!(disable_cmd.ends_with("; true"));
    }

    #[test]
    fn test_build_battery_optimization_batch_cmd_empty() {
        let (cmd, count) = build_battery_optimization_batch_cmd(&[], true);
        assert_eq!(count, 0);
        assert!(cmd.is_empty());
    }
}
