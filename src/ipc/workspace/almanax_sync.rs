use super::super::{IpcContext, IpcMessage, UserEvent};

pub(super) fn handle(ctx: &IpcContext, _action_norm: &str, msg: &IpcMessage) -> bool {
    let proxy = ctx.proxy.clone();
    let dates: Vec<String> = msg
        .dates
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|d| crate::almanax::is_valid_almanax_date(d))
        .take(30)
        .collect();
    let force = msg.force.unwrap_or(false);
    ctx.rt_handle.spawn(async move {
        let target_dates = if dates.is_empty() {
            next_almanax_dates(30)
        } else {
            dates
        };
        let first_date = target_dates.first().cloned().unwrap_or_default();
        let cache_file = if crate::almanax::is_valid_almanax_date(&first_date)
            && let Ok(local_appdata) = std::env::var("LOCALAPPDATA")
        {
            let dir = std::path::PathBuf::from(local_appdata)
                .join("DTSync")
                .join("cache");
            let _ = std::fs::create_dir_all(&dir);
            Some(dir.join(format!("almanax_{}.json", first_date)))
        } else {
            None
        };

        if !force
            && let Some(ref cf) = cache_file
            && cf.exists()
            && let Ok(cached_json) = std::fs::read_to_string(cf)
            && let Ok(parsed) = serde_json::from_str::<Vec<crate::almanax::AlmanaxDay>>(&cached_json)
            && parsed.len() >= target_dates.len()
            && parsed
                .iter()
                .zip(target_dates.iter())
                .all(|(day, expected)| &day.date == expected)
            && let Ok(safe_json) = serde_json::to_string(&parsed)
        {
            let _ = proxy.send_event(UserEvent::AlmanaxData(safe_json));
            return;
        }

        let dates_clone = target_dates.clone();
        match crate::almanax::fetch_almanax_days_async(&dates_clone).await {
            Ok(days) => {
                if let Ok(json_str) = serde_json::to_string(&days) {
                    // Never poison the daily cache with truncated/partial fetches when only 1-2 days succeeded.
                    if days.len() >= target_dates.len()
                        && let Some(ref cf) = cache_file
                    {
                        let _ = crate::storage::atomic_write_str(cf, &json_str);
                    }
                    let _ = proxy.send_event(UserEvent::AlmanaxData(json_str));
                }
            }
            Err(e) => {
                if let Some(ref cf) = cache_file
                    && let Some(cache_dir) = cf.parent()
                    && let Some(offline_days) =
                        load_offline_almanax_fallback(cache_dir, &target_dates)
                    && let Ok(offline_json) = serde_json::to_string(&offline_days)
                {
                    let _ = proxy.send_event(UserEvent::AlmanaxData(offline_json));
                    let _ = proxy.send_event(UserEvent::Log(
                        "[INFO] Almanax chargé depuis le cache hors-ligne.".into(),
                    ));
                } else {
                    let _ = proxy.send_event(UserEvent::Log(format!(
                        "[WARN] Synchronisation Almanax impossible : {}",
                        e
                    )));
                }
            }
        }
    });
    true
}

fn load_offline_almanax_fallback(
    cache_dir: &std::path::Path,
    target_dates: &[String],
) -> Option<Vec<crate::almanax::AlmanaxDay>> {
    let entries = std::fs::read_dir(cache_dir).ok()?;
    let mut files: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("almanax_") && n.ends_with(".json"))
        })
        .collect();
    // Try newest date caches first
    files.sort();
    files.reverse();

    for path in files {
        if let Ok(raw) = std::fs::read_to_string(&path)
            && let Ok(cached_days) = serde_json::from_str::<Vec<crate::almanax::AlmanaxDay>>(&raw)
            && let Some(reconstructed) =
                crate::almanax::reconstruct_cached_almanax(&cached_days, target_dates)
        {
            return Some(reconstructed);
        }
    }
    None
}

pub fn next_almanax_dates(count: usize) -> Vec<String> {
    let mut d_list = Vec::with_capacity(count);
    let utc_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for i in 0..count as u64 {
        d_list.push(crate::almanax::paris_date_from_unix_utc(utc_secs + i * 86_400));
    }
    d_list
}
