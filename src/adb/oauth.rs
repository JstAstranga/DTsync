use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::AdbClient;

static PENDING_OAUTH_LOCK: Mutex<()> = Mutex::new(());

fn pending_oauth_restore_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|d| PathBuf::from(d).join("DTSync").join("pending_oauth_restore.json"))
}

pub fn record_pending_oauth_restore(serial: &str, paused_packages: &[String]) {
    if serial.is_empty() || paused_packages.is_empty() {
        return;
    }
    let Some(path) = pending_oauth_restore_path() else {
        return;
    };
    let _g = PENDING_OAUTH_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut map: HashMap<String, Vec<String>> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let entry = map.entry(serial.to_string()).or_default();
    for pkg in paused_packages {
        if !entry.contains(pkg) {
            entry.push(pkg.clone());
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = crate::storage::atomic_write_str(&path, &json);
    }
}

pub fn clear_pending_oauth_restore(serial: &str) {
    let Some(path) = pending_oauth_restore_path() else {
        return;
    };
    let _g = PENDING_OAUTH_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    if !path.exists() {
        return;
    }
    let mut map: HashMap<String, Vec<String>> = std::fs::read_to_string(&path)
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

fn replace_pending_oauth_restore(serial: &str, remaining: &[String]) {
    let Some(path) = pending_oauth_restore_path() else {
        return;
    };
    let _g = PENDING_OAUTH_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut map: HashMap<String, Vec<String>> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if remaining.is_empty() {
        map.remove(serial);
    } else {
        map.insert(serial.to_string(), remaining.to_vec());
    }
    if map.is_empty() {
        let _ = std::fs::remove_file(&path);
    } else if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = crate::storage::atomic_write_str(&path, &json);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumedEntry {
    pub user_id: u32,
    pub package: String,
    pub component: String,
    pub is_top: bool,
}

#[derive(Clone, Debug)]
pub struct OAuthIsolationSession {
    pub clone_pkg: String,
    pub paused_packages: Vec<String>,
    pub started_at: Instant,
    pub max_duration: Duration,
    pub saw_browser: bool,
    pub left_browser_at: Option<Instant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OAuthAction {
    None,
    IsolateClone {
        clone_pkg: String,
        pause_packages: Vec<String>,
    },
    RestoreAll {
        clone_pkg: String,
        packages: Vec<String>,
        reason: &'static str,
    },
    BlockedByRunningMain {
        clone_pkg: String,
    },
}

#[derive(Clone, Debug)]
pub struct OAuthWatchRequest {
    pub clone_pkg: String,
    pub paused_packages: Vec<String>,
    pub started_at: Instant,
    pub force: bool,
}

#[derive(Default, Debug)]
pub struct OAuthRouterState {
    pub last_foreground_dofus: Option<(String, Instant)>,
    pub isolated: Option<OAuthIsolationSession>,
    pub warned_main_active_at: Option<Instant>,
}

pub fn is_dofus_clone_package(pkg: &str) -> bool {
    pkg.starts_with("com.ankama.dofustouc") && pkg != "com.ankama.dofustouch"
}

pub fn is_dofus_any_package(pkg: &str) -> bool {
    pkg == "com.ankama.dofustouch" || is_dofus_clone_package(pkg)
}

pub fn is_browser_or_resolver(entry: &ResumedEntry) -> bool {
    let pkg = entry.package.to_lowercase();
    let comp = entry.component.to_lowercase();

    if comp.contains("resolveractivity")
        || comp.contains("chooseractivity")
        || comp.contains("customtabactivity")
        || pkg.contains("intentresolver")
    {
        return true;
    }

    pkg == "com.brave.browser"
        || pkg.starts_with("com.brave.browser")
        || pkg == "com.android.chrome"
        || pkg.starts_with("com.chrome.")
        || pkg.starts_with("com.sec.android.app.sbrowser")
        || pkg.starts_with("org.mozilla.")
        || pkg.starts_with("com.microsoft.emmx")
        || pkg.starts_with("com.opera.")
        || pkg.starts_with("com.vivaldi.")
        || pkg.starts_with("com.kiwibrowser.")
        || pkg.starts_with("com.duckduckgo.")
        || pkg.starts_with("com.mi.globalbrowser")
        || pkg == "com.android.browser"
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

pub fn parse_disabled_dofus_packages(pm_list_disabled_output: &str) -> Vec<String> {
    let mut pkgs = Vec::new();
    for line in pm_list_disabled_output.lines() {
        let trimmed = line.trim();
        if let Some(pkg) = trimmed.strip_prefix("package:") {
            let pkg = pkg.trim();
            if is_dofus_any_package(pkg) && !pkgs.iter().any(|p| p == pkg) {
                pkgs.push(pkg.to_string());
            }
        }
    }
    pkgs
}

impl OAuthRouterState {
    pub fn mark_explicit_isolation(
        &mut self,
        clone_pkg: String,
        paused_packages: Vec<String>,
        now: Instant,
    ) {
        self.last_foreground_dofus = Some((clone_pkg.clone(), now));
        self.isolated = Some(OAuthIsolationSession {
            clone_pkg,
            paused_packages,
            started_at: now,
            max_duration: Duration::from_secs(120),
            saw_browser: false,
            left_browser_at: None,
        });
    }

    pub fn clear_isolation(&mut self) {
        self.isolated = None;
    }

    pub fn step(
        &mut self,
        resumed: &[ResumedEntry],
        installed_user0_pkgs: &[String],
        scrcpy_active_pkgs: &[String],
        auto_enabled: bool,
        now: Instant,
    ) -> OAuthAction {
        let user0_entries: Vec<&ResumedEntry> =
            resumed.iter().filter(|e| e.user_id == 0).collect();

        let browser_active = user0_entries.iter().any(|e| is_browser_or_resolver(e));
        let top_non_browser_pkg = user0_entries
            .iter()
            .find(|e| e.is_top && !is_browser_or_resolver(e))
            .map(|e| e.package.as_str());

        if let Some(ref mut session) = self.isolated {
            if browser_active {
                session.saw_browser = true;
                session.left_browser_at = None;
            }

            let clone_is_resumed = user0_entries
                .iter()
                .any(|e| e.package == session.clone_pkg);

            if now.duration_since(session.started_at) >= session.max_duration {
                let clone_pkg = session.clone_pkg.clone();
                let packages = session.paused_packages.clone();
                self.isolated = None;
                return OAuthAction::RestoreAll {
                    clone_pkg,
                    packages,
                    reason: "timeout",
                };
            }

            if session.saw_browser && !browser_active {
                if clone_is_resumed {
                    let clone_pkg = session.clone_pkg.clone();
                    let packages = session.paused_packages.clone();
                    self.isolated = None;
                    return OAuthAction::RestoreAll {
                        clone_pkg,
                        packages,
                        reason: "oauth_completed",
                    };
                }

                match session.left_browser_at {
                    None => session.left_browser_at = Some(now),
                    Some(left_at) if now.duration_since(left_at) >= Duration::from_secs(4) => {
                        let clone_pkg = session.clone_pkg.clone();
                        let packages = session.paused_packages.clone();
                        self.isolated = None;
                        return OAuthAction::RestoreAll {
                            clone_pkg,
                            packages,
                            reason: "browser_closed",
                        };
                    }
                    _ => {}
                }
            }

            return OAuthAction::None;
        }

        // Update most recently active User 0 DOFUS package from top/resumed entries
        if let Some(clone_entry) = user0_entries
            .iter()
            .find(|e| e.is_top && is_dofus_clone_package(&e.package))
        {
            self.last_foreground_dofus = Some((clone_entry.package.clone(), now));
        } else if let Some(top_pkg) = top_non_browser_pkg
            && top_pkg == "com.ankama.dofustouch"
        {
            self.last_foreground_dofus = Some((top_pkg.to_string(), now));
        } else if !browser_active
            && let Some(clone_entry) = user0_entries
                .iter()
                .find(|e| is_dofus_clone_package(&e.package))
        {
            self.last_foreground_dofus = Some((clone_entry.package.clone(), now));
        }

        if !auto_enabled || !browser_active {
            return OAuthAction::None;
        }

        let Some((ref active_pkg, seen_at)) = self.last_foreground_dofus else {
            return OAuthAction::None;
        };

        if !is_dofus_clone_package(active_pkg)
            || now.duration_since(seen_at) > Duration::from_secs(120)
        {
            return OAuthAction::None;
        }

        let clone_pkg = active_pkg.clone();
        let pause_packages: Vec<String> = installed_user0_pkgs
            .iter()
            .filter(|p| is_dofus_any_package(p) && p.as_str() != clone_pkg.as_str())
            .cloned()
            .collect();

        if pause_packages.is_empty() {
            return OAuthAction::None;
        }

        // Safety guard: never silently disable Main or another clone if it is actively open in scrcpy
        if pause_packages
            .iter()
            .any(|p| scrcpy_active_pkgs.iter().any(|active| active == p))
        {
            let should_warn = self
                .warned_main_active_at
                .map(|t| now.duration_since(t) >= Duration::from_secs(30))
                .unwrap_or(true);
            if should_warn {
                self.warned_main_active_at = Some(now);
                return OAuthAction::BlockedByRunningMain { clone_pkg };
            }
            return OAuthAction::None;
        }

        self.isolated = Some(OAuthIsolationSession {
            clone_pkg: clone_pkg.clone(),
            paused_packages: pause_packages.clone(),
            started_at: now,
            max_duration: Duration::from_secs(90),
            saw_browser: true,
            left_browser_at: None,
        });

        OAuthAction::IsolateClone {
            clone_pkg,
            pause_packages,
        }
    }
}

pub type OAuthRouterRegistry = HashMap<String, OAuthRouterState>;

impl AdbClient {
    pub async fn get_resumed_entries(&self, serial: &str) -> Vec<ResumedEntry> {
        let Ok(out) = self
            .shell_async(serial, &["dumpsys", "activity", "activities"])
            .await
        else {
            return Vec::new();
        };
        parse_resumed_entries(&out)
    }

    pub async fn set_package_enabled_user0(
        &self,
        serial: &str,
        package: &str,
        enabled: bool,
    ) -> Result<()> {
        let action = if enabled { "enable" } else { "disable-user" };
        let out = self
            .shell_async(serial, &["pm", action, "--user", "0", package])
            .await?;
        if out.contains("Error:") || out.contains("SecurityException") {
            anyhow::bail!("pm {} --user 0 {} failed: {}", action, package, out.trim());
        }
        Ok(())
    }

    pub async fn clear_dofus_preferred_activities(&self, serial: &str) {
        let mut pkgs = self.get_installed_dtsync_packages(serial).await;
        if !pkgs.iter().any(|p| p == "com.ankama.dofustouch") {
            pkgs.insert(0, "com.ankama.dofustouch".to_string());
        }
        for pkg in pkgs {
            let _ = self
                .shell_async(serial, &["pm", "clear-package-preferred-activities", &pkg])
                .await;
        }
    }

    pub async fn ensure_all_dofus_packages_enabled(&self, serial: &str) -> Vec<String> {
        let Ok(out) = self
            .shell_async(serial, &["pm", "list", "packages", "-d", "--user", "0"])
            .await
        else {
            return Vec::new();
        };
        let disabled = parse_disabled_dofus_packages(&out);
        let mut restored = Vec::new();
        for pkg in disabled {
            if self.set_package_enabled_user0(serial, &pkg, true).await.is_ok() {
                restored.push(pkg);
            }
        }
        restored
    }

    pub fn ensure_all_dofus_packages_enabled_sync(&self, serial: &str) {
        if serial.is_empty() {
            return;
        }
        if let Ok(out) = self.shell(serial, &["pm", "list", "packages", "-d", "--user", "0"]) {
            let mut all_ok = true;
            for pkg in parse_disabled_dofus_packages(&out) {
                if self.shell(serial, &["pm", "enable", "--user", "0", &pkg]).is_err() {
                    all_ok = false;
                }
            }
            if all_ok {
                clear_pending_oauth_restore(serial);
            }
        }
    }

    pub async fn recover_pending_oauth(&self, serial: &str) -> Vec<String> {
        let Some(path) = pending_oauth_restore_path() else {
            return Vec::new();
        };
        if !path.exists() {
            return Vec::new();
        }
        let pkgs = {
            let _g = PENDING_OAUTH_LOCK.lock().unwrap_or_else(|p| p.into_inner());
            std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<HashMap<String, Vec<String>>>(&s).ok())
                .and_then(|mut map| map.remove(serial))
                .unwrap_or_default()
        };
        if pkgs.is_empty() {
            return Vec::new();
        }
        let mut restored = Vec::new();
        let mut remaining = Vec::new();
        for pkg in pkgs {
            if self.set_package_enabled_user0(serial, &pkg, true).await.is_ok() {
                restored.push(pkg);
            } else {
                remaining.push(pkg);
            }
        }
        if remaining.is_empty() {
            clear_pending_oauth_restore(serial);
        } else {
            replace_pending_oauth_restore(serial, &remaining);
        }
        restored
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_resumed_entries_samsung_multi_display() {
        let dump = r#"
      topResumedActivity=ActivityRecord{232429246 u0 com.ankama.dofustouc3/.MainActivity t587}
      topResumedActivity=ActivityRecord{151893051 u0 com.sec.android.app.launcher/.activities.LauncherActivity t519}
  ResumedActivity: ActivityRecord{232429246 u0 com.ankama.dofustouc3/.MainActivity t587}
        "#;
        let parsed = parse_resumed_entries(dump);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].package, "com.ankama.dofustouc3");
        assert!(parsed[0].is_top);
        assert_eq!(parsed[1].package, "com.sec.android.app.launcher");
    }

    #[test]
    fn test_auto_oauth_router_isolates_clone_and_restores_after_browser() {
        let mut state = OAuthRouterState::default();
        let t0 = Instant::now();
        let installed = vec![
            "com.ankama.dofustouch".to_string(),
            "com.ankama.dofustouc3".to_string(),
        ];

        // 1. User opens clone in Mirror
        let step1 = state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.ankama.dofustouc3".to_string(),
                component: ".MainActivity".to_string(),
                is_top: true,
            }],
            &installed,
            &[],
            true,
            t0,
        );
        assert_eq!(step1, OAuthAction::None);

        // 2. User taps login -> Brave opens
        let step2 = state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.brave.browser".to_string(),
                component: "com.google.android.apps.chrome.Main".to_string(),
                is_top: true,
            }],
            &installed,
            &[],
            true,
            t0 + Duration::from_secs(2),
        );
        assert_eq!(
            step2,
            OAuthAction::IsolateClone {
                clone_pkg: "com.ankama.dofustouc3".to_string(),
                pause_packages: vec!["com.ankama.dofustouch".to_string()],
            }
        );

        // 3. User finishes login -> OAuth redirects back into clone
        let step3 = state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.ankama.dofustouc3".to_string(),
                component: ".MainActivity".to_string(),
                is_top: true,
            }],
            &installed,
            &[],
            true,
            t0 + Duration::from_secs(10),
        );
        assert_eq!(
            step3,
            OAuthAction::RestoreAll {
                clone_pkg: "com.ankama.dofustouc3".to_string(),
                packages: vec!["com.ankama.dofustouch".to_string()],
                reason: "oauth_completed",
            }
        );
    }

    #[test]
    fn test_auto_oauth_router_ignores_main_app_login_and_protects_running_scrcpy() {
        let mut state = OAuthRouterState::default();
        let t0 = Instant::now();
        let installed = vec![
            "com.ankama.dofustouch".to_string(),
            "com.ankama.dofustouc3".to_string(),
        ];

        // Case A: Main app opens Brave directly -> must NOT isolate or disable Main
        state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.ankama.dofustouch".to_string(),
                component: ".MainActivity".to_string(),
                is_top: true,
            }],
            &installed,
            &[],
            true,
            t0,
        );
        let action_a = state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.brave.browser".to_string(),
                component: ".Main".to_string(),
                is_top: true,
            }],
            &installed,
            &[],
            true,
            t0 + Duration::from_secs(1),
        );
        assert_eq!(action_a, OAuthAction::None);

        // Case B: Clone opens Brave while Main is actively playing inside a scrcpy window -> warn, don't kill Main
        state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.ankama.dofustouc3".to_string(),
                component: ".MainActivity".to_string(),
                is_top: true,
            }],
            &installed,
            &["com.ankama.dofustouch".to_string()],
            true,
            t0 + Duration::from_secs(5),
        );
        let action_b = state.step(
            &[ResumedEntry {
                user_id: 0,
                package: "com.brave.browser".to_string(),
                component: ".Main".to_string(),
                is_top: true,
            }],
            &installed,
            &["com.ankama.dofustouch".to_string()],
            true,
            t0 + Duration::from_secs(6),
        );
        assert_eq!(
            action_b,
            OAuthAction::BlockedByRunningMain {
                clone_pkg: "com.ankama.dofustouc3".to_string(),
            }
        );
    }

    #[test]
    fn test_explicit_clone_isolation_waits_for_browser_then_restores() {
        let mut state = OAuthRouterState::default();
        let t0 = Instant::now();
        let installed = vec![
            "com.ankama.dofustouch".to_string(),
            "com.ankama.dofustouc3".to_string(),
        ];

        state.mark_explicit_isolation(
            "com.ankama.dofustouc3".to_string(),
            vec!["com.ankama.dofustouch".to_string()],
            t0,
        );

        // Clone opens first before browser -> keep isolated!
        assert_eq!(
            state.step(
                &[ResumedEntry {
                    user_id: 0,
                    package: "com.ankama.dofustouc3".to_string(),
                    component: ".MainActivity".to_string(),
                    is_top: true,
                }],
                &installed,
                &[],
                true,
                t0 + Duration::from_secs(2),
            ),
            OAuthAction::None
        );

        // User enters Brave
        assert_eq!(
            state.step(
                &[ResumedEntry {
                    user_id: 0,
                    package: "com.brave.browser".to_string(),
                    component: ".Main".to_string(),
                    is_top: true,
                }],
                &installed,
                &[],
                true,
                t0 + Duration::from_secs(5),
            ),
            OAuthAction::None
        );

        // OAuth returns to clone -> immediately restore Main!
        assert_eq!(
            state.step(
                &[ResumedEntry {
                    user_id: 0,
                    package: "com.ankama.dofustouc3".to_string(),
                    component: ".MainActivity".to_string(),
                    is_top: true,
                }],
                &installed,
                &[],
                true,
                t0 + Duration::from_secs(12),
            ),
            OAuthAction::RestoreAll {
                clone_pkg: "com.ankama.dofustouc3".to_string(),
                packages: vec!["com.ankama.dofustouch".to_string()],
                reason: "oauth_completed",
            }
        );
    }

    #[test]
    fn test_parse_disabled_dofus_packages() {
        let raw = "package:com.ankama.dofustouch\npackage:com.sec.android.app\npackage:com.ankama.dofustouc3\n";
        assert_eq!(
            parse_disabled_dofus_packages(raw),
            vec![
                "com.ankama.dofustouch".to_string(),
                "com.ankama.dofustouc3".to_string(),
            ]
        );
    }
}
