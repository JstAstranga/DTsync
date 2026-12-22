use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use super::AdbClient;

static JOURNAL_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static IDENTITY_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceRecoveryRecord {
    pub hw_id: String,
    #[serde(default)]
    pub endpoints: Vec<String>,
    #[serde(default)]
    pub auto_dnd_prev: Option<(String, String)>,
    #[serde(default)]
    pub bypass_charging_prev: Option<String>,
    #[serde(default)]
    pub stay_on_prev: Option<String>,
    #[serde(default)]
    pub learned_prev_protect_mode: Option<String>,
    #[serde(default)]
    pub doze_added: bool,
}

impl DeviceRecoveryRecord {
    pub fn has_pending_state(&self) -> bool {
        self.auto_dnd_prev.is_some()
            || self.bypass_charging_prev.is_some()
            || self.stay_on_prev.is_some()
            || self.learned_prev_protect_mode.is_some()
            || self.doze_added
    }

    fn matches_key(&self, key: &str) -> bool {
        !key.is_empty() && (self.hw_id == key || self.endpoints.iter().any(|e| e == key))
    }

    fn add_endpoint(&mut self, ep: &str) {
        let trimmed = ep.trim();
        if !trimmed.is_empty() && !self.endpoints.iter().any(|e| e == trimmed) {
            self.endpoints.push(trimmed.to_string());
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecoveryJournalFile {
    #[serde(default = "default_journal_version")]
    pub version: u32,
    #[serde(default)]
    pub records: Vec<DeviceRecoveryRecord>,
}

fn default_journal_version() -> u32 {
    1
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecoveryReplaySummary {
    pub stay_on_restored: bool,
    pub auto_dnd_restored: bool,
    pub bypass_charging_restored: bool,
}

pub fn journal_path() -> PathBuf {
    crate::storage::dtsync_config_path("crash_recovery_journal.json", true)
}

fn read_journal_unlocked() -> RecoveryJournalFile {
    let path = journal_path();
    if !path.exists() {
        return RecoveryJournalFile {
            version: 1,
            records: Vec::new(),
        };
    }
    let mut journal: RecoveryJournalFile =
        crate::storage::read_json_or_archive(&path).unwrap_or(RecoveryJournalFile {
            version: 1,
            records: Vec::new(),
        });
    if journal.version == 0 {
        journal.version = 1;
    }
    journal
}

fn write_journal_unlocked(journal: &RecoveryJournalFile) {
    let path = journal_path();
    if journal.records.is_empty() {
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        return;
    }
    match serde_json::to_string_pretty(journal) {
        Ok(json) => {
            if let Err(e) = crate::storage::atomic_write_str(&path, &json) {
                eprintln!("[WARN] Échec écriture crash_recovery_journal.json : {}", e);
            }
        }
        Err(e) => {
            eprintln!("[WARN] Échec sérialisation crash_recovery_journal.json : {}", e);
        }
    }
}

fn resolved_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    IDENTITY_CACHE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(trimmed)
        .cloned()
        .unwrap_or_else(|| trimmed.to_string())
}

fn find_or_create_record_idx(records: &mut Vec<DeviceRecoveryRecord>, key: &str) -> usize {
    let alt_key = resolved_key(key);
    if let Some(idx) = records
        .iter()
        .position(|r| r.matches_key(key) || (!alt_key.is_empty() && r.matches_key(&alt_key)))
    {
        records[idx].add_endpoint(key);
        return idx;
    }
    let hw_id = if !alt_key.is_empty() && alt_key != key {
        alt_key
    } else {
        key.to_string()
    };
    let mut rec = DeviceRecoveryRecord {
        hw_id,
        ..Default::default()
    };
    rec.add_endpoint(key);
    records.push(rec);
    records.len() - 1
}

fn prune_if_unlinked_empty(records: &mut Vec<DeviceRecoveryRecord>, idx: usize) {
    if idx >= records.len() {
        return;
    }
    let rec = &records[idx];
    let is_single_fallback = rec.endpoints.len() <= 1
        && rec
            .endpoints
            .first()
            .is_none_or(|e| e == &rec.hw_id);
    if !rec.has_pending_state() && is_single_fallback {
        records.remove(idx);
    }
}

pub fn load_journal() -> RecoveryJournalFile {
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    read_journal_unlocked()
}

pub fn all_records() -> Vec<DeviceRecoveryRecord> {
    load_journal().records
}

pub fn get_record(key: &str) -> Option<DeviceRecoveryRecord> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return None;
    }
    let alt = resolved_key(trimmed);
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let journal = read_journal_unlocked();
    journal
        .records
        .into_iter()
        .find(|r| r.matches_key(trimmed) || (!alt.is_empty() && r.matches_key(&alt)))
}

/// Links a stable hardware ID (`hw_serial` / `android_id`) with an ADB transport serial
/// (`USB` serial or `IP:port`), atomically merging any existing split records.
pub fn register_device_identity(hw_id: &str, serial: &str) {
    let hw = hw_id.trim();
    let ser = serial.trim();
    if hw.is_empty() && ser.is_empty() {
        return;
    }

    if !hw.is_empty() && !ser.is_empty() {
        IDENTITY_CACHE
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(ser.to_string(), hw.to_string());
    }

    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();

    if hw.is_empty() {
        // Only register endpoint if a record does not exist yet
        if !journal.records.iter().any(|r| r.matches_key(ser)) {
            let mut rec = DeviceRecoveryRecord {
                hw_id: ser.to_string(),
                ..Default::default()
            };
            rec.add_endpoint(ser);
            journal.records.push(rec);
            write_journal_unlocked(&journal);
        }
        return;
    }

    let mut matching_indices: Vec<usize> = journal
        .records
        .iter()
        .enumerate()
        .filter_map(|(idx, r)| {
            if r.matches_key(hw) || (!ser.is_empty() && r.matches_key(ser)) {
                Some(idx)
            } else {
                None
            }
        })
        .collect();

    if matching_indices.is_empty() {
        let mut rec = DeviceRecoveryRecord {
            hw_id: hw.to_string(),
            ..Default::default()
        };
        if !ser.is_empty() {
            rec.add_endpoint(ser);
        }
        journal.records.push(rec);
        write_journal_unlocked(&journal);
        return;
    }

    matching_indices.sort_unstable();
    let primary_idx = matching_indices[0];
    let mut merged = journal.records[primary_idx].clone();
    let old_hw = merged.hw_id.clone();
    merged.hw_id = hw.to_string();
    if !old_hw.is_empty() && old_hw != hw {
        merged.add_endpoint(&old_hw);
    }
    if !ser.is_empty() {
        merged.add_endpoint(ser);
    }

    for &idx in matching_indices.iter().skip(1).rev() {
        let other = journal.records.remove(idx);
        if !other.hw_id.is_empty() && other.hw_id != hw {
            merged.add_endpoint(&other.hw_id);
        }
        for ep in &other.endpoints {
            merged.add_endpoint(ep);
        }
        if merged.auto_dnd_prev.is_none() {
            merged.auto_dnd_prev = other.auto_dnd_prev;
        }
        if merged.bypass_charging_prev.is_none() {
            merged.bypass_charging_prev = other.bypass_charging_prev;
        }
        if merged.stay_on_prev.is_none() {
            merged.stay_on_prev = other.stay_on_prev;
        }
        if merged.learned_prev_protect_mode.is_none() {
            merged.learned_prev_protect_mode = other.learned_prev_protect_mode;
        }
    }

    if journal.records[primary_idx] != merged {
        journal.records[primary_idx] = merged;
        write_journal_unlocked(&journal);
    }
}

pub fn validate_dnd_value(raw: &str, default_val: &str) -> String {
    let trimmed = raw.trim();
    if matches!(trimmed, "0" | "1" | "2" | "3") {
        trimmed.to_string()
    } else {
        default_val.to_string()
    }
}

pub fn validate_stay_on_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if matches!(trimmed, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

pub fn record_auto_dnd(key: &str, prev_zen: &str, prev_heads: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let zen = validate_dnd_value(prev_zen, "0");
    let heads = validate_dnd_value(prev_heads, "1");
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let idx = find_or_create_record_idx(&mut journal.records, k);
    if journal.records[idx].auto_dnd_prev.is_none() {
        journal.records[idx].auto_dnd_prev = Some((zen, heads));
        write_journal_unlocked(&journal);
    }
}

pub fn get_auto_dnd(key: &str) -> Option<(String, String)> {
    get_record(key)
        .and_then(|r| r.auto_dnd_prev)
        .map(|(z, h)| (validate_dnd_value(&z, "0"), validate_dnd_value(&h, "1")))
}

pub fn clear_auto_dnd(key: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let alt = resolved_key(k);
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let mut changed = false;
    for rec in &mut journal.records {
        if (rec.matches_key(k) || (!alt.is_empty() && rec.matches_key(&alt)))
            && rec.auto_dnd_prev.take().is_some()
        {
            changed = true;
        }
    }
    if changed {
        for idx in (0..journal.records.len()).rev() {
            prune_if_unlinked_empty(&mut journal.records, idx);
        }
        write_journal_unlocked(&journal);
    }
}

pub fn list_serials_with_pending_auto_dnd() -> Vec<String> {
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let journal = read_journal_unlocked();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for rec in journal.records {
        if rec.auto_dnd_prev.is_some() {
            if let Some(ep) = rec.endpoints.last() {
                if seen.insert(ep.clone()) {
                    out.push(ep.clone());
                }
            } else if !rec.hw_id.is_empty() && seen.insert(rec.hw_id.clone()) {
                out.push(rec.hw_id);
            }
        }
    }
    out
}

pub fn record_bypass_charging(key: &str, prev_val: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let clean = if prev_val.trim() == "1" { "1" } else { "0" };
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let idx = find_or_create_record_idx(&mut journal.records, k);
    let target = Some(clean.to_string());
    if journal.records[idx].bypass_charging_prev != target {
        journal.records[idx].bypass_charging_prev = target;
        write_journal_unlocked(&journal);
    }
}

pub fn get_bypass_charging(key: &str) -> Option<String> {
    get_record(key).and_then(|r| r.bypass_charging_prev)
}

pub fn clear_bypass_charging(key: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let alt = resolved_key(k);
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let mut changed = false;
    for rec in &mut journal.records {
        if (rec.matches_key(k) || (!alt.is_empty() && rec.matches_key(&alt)))
            && rec.bypass_charging_prev.take().is_some()
        {
            changed = true;
        }
    }
    if changed {
        for idx in (0..journal.records.len()).rev() {
            prune_if_unlinked_empty(&mut journal.records, idx);
        }
        write_journal_unlocked(&journal);
    }
}

pub fn has_any_pending_actionable_recovery() -> bool {
    all_records().into_iter().any(|r| {
        r.auto_dnd_prev.is_some()
            || r.bypass_charging_prev.is_some()
            || r.stay_on_prev.is_some()
    })
}

pub fn list_serials_with_pending_bypass_charging() -> Vec<String> {
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let journal = read_journal_unlocked();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for rec in journal.records {
        if rec.bypass_charging_prev.is_some() {
            if let Some(ep) = rec.endpoints.last() {
                if seen.insert(ep.clone()) {
                    out.push(ep.clone());
                }
            } else if !rec.hw_id.is_empty() && seen.insert(rec.hw_id.clone()) {
                out.push(rec.hw_id);
            }
        }
    }
    out
}

pub fn record_stay_on(key: &str, prior_stayon: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let val = validate_stay_on_value(prior_stayon).unwrap_or_else(|| "0".to_string());
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let idx = find_or_create_record_idx(&mut journal.records, k);
    if journal.records[idx].stay_on_prev.as_deref() == Some(val.as_str()) {
        return;
    }
    journal.records[idx].stay_on_prev = Some(val);
    write_journal_unlocked(&journal);
}

pub fn get_stay_on(key: &str) -> Option<String> {
    get_record(key)
        .and_then(|r| r.stay_on_prev)
        .and_then(|v| validate_stay_on_value(&v))
}

pub fn clear_stay_on(key: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let alt = resolved_key(k);
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let mut changed = false;
    for rec in &mut journal.records {
        if (rec.matches_key(k) || (!alt.is_empty() && rec.matches_key(&alt)))
            && rec.stay_on_prev.take().is_some()
        {
            changed = true;
        }
    }
    if changed {
        for idx in (0..journal.records.len()).rev() {
            prune_if_unlinked_empty(&mut journal.records, idx);
        }
        write_journal_unlocked(&journal);
    }
}

pub fn set_learned_prev_protect_mode(key: &str, mode: &str) {
    let k = key.trim();
    let m = mode.trim();
    if k.is_empty() || m.is_empty() || m == "null" || !m.chars().all(|c| c.is_ascii_digit()) {
        return;
    }
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let idx = find_or_create_record_idx(&mut journal.records, k);
    if journal.records[idx].learned_prev_protect_mode.as_deref() != Some(m) {
        journal.records[idx].learned_prev_protect_mode = Some(m.to_string());
        write_journal_unlocked(&journal);
    }
}

pub fn get_learned_prev_protect_mode(key: &str) -> Option<String> {
    get_record(key).and_then(|r| r.learned_prev_protect_mode)
}

pub fn clear_learned_prev_protect_mode(key: &str) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let alt = resolved_key(k);
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let mut changed = false;
    for rec in &mut journal.records {
        if (rec.matches_key(k) || (!alt.is_empty() && rec.matches_key(&alt)))
            && rec.learned_prev_protect_mode.take().is_some()
        {
            changed = true;
        }
    }
    if changed {
        for idx in (0..journal.records.len()).rev() {
            prune_if_unlinked_empty(&mut journal.records, idx);
        }
        write_journal_unlocked(&journal);
    }
}

pub fn set_doze_added(key: &str, added: bool) {
    let k = key.trim();
    if k.is_empty() {
        return;
    }
    let _g = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut journal = read_journal_unlocked();
    let idx = find_or_create_record_idx(&mut journal.records, k);
    if journal.records[idx].doze_added != added {
        journal.records[idx].doze_added = added;
        prune_if_unlinked_empty(&mut journal.records, idx);
        write_journal_unlocked(&journal);
    }
}

pub fn is_doze_added(key: &str) -> bool {
    get_record(key).is_some_and(|r| r.doze_added)
}

/// Replays all pending crash-recovery entries for `serial` (mapped to `hw_id`) in safe deterministic order:
/// stay_on -> Auto-DND -> Bypass Charging.
pub async fn replay_pending_recovery_for_device(
    adb: &AdbClient,
    serial: &str,
    hw_id: &str,
) -> RecoveryReplaySummary {
    register_device_identity(hw_id, serial);

    let stay_on_restored =
        crate::scrcpy::screen::recover_pending_session_cleanup(adb, serial).await;
    let auto_dnd_restored = adb.restore_tablet_dnd_if_saved(serial).await;
    let bypass_charging_restored = adb.restore_bypass_charging_if_saved(serial).await;

    RecoveryReplaySummary {
        stay_on_restored,
        auto_dnd_restored,
        bypass_charging_restored,
    }
}
