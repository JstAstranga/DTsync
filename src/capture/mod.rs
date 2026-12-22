use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::process::Command;

use crate::adb::AdbClient;

pub mod pc_recorder;
pub mod png_clipboard;
pub mod shell_dialogs;

pub use png_clipboard::{
    bgra_to_cf_dib, copy_bgra_to_clipboard, copy_png_to_clipboard, decode_png_to_bgra,
    encode_bgra_to_png, png_to_cf_dib,
};
pub use shell_dialogs::{
    open_external_url, open_file_in_viewer, open_folder_in_explorer, pick_folder_dialog,
    pick_open_json_dialog, pick_save_json_dialog,
};

const SETTING_CAPTURE_DIR: &str = "dtsync_capture_dir";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CaptureStatusPayload {
    pub capture_dir: String,
    pub is_recording: bool,
    pub recording_file: Option<String>,
    pub recording_serial: Option<String>,
    pub recording_started_epoch_ms: Option<u64>,
    pub last_screenshot_file: Option<String>,
    #[serde(default)]
    pub replay_enabled: bool,
    #[serde(default)]
    pub replay_buffered_secs: u32,
    #[serde(default)]
    pub pc_rec_audio_enabled: bool,
}

#[derive(Clone, Debug)]
struct ActiveRecording {
    pid: u32,
    serial: String,
    file_path: String,
    started_epoch_ms: u64,
}

#[derive(Clone, Default)]
pub struct CaptureManager {
    active_recording: Arc<Mutex<Option<ActiveRecording>>>,
    pc_recording: Arc<Mutex<Option<pc_recorder::ActivePcRecording>>>,
    replay_buffer: pc_recorder::InstantReplayBuffer,
    starting_recording: Arc<AtomicBool>,
    last_screenshot_file: Arc<Mutex<Option<String>>>,
}

impl std::fmt::Debug for CaptureManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureManager")
            .field("is_recording", &self.is_recording())
            .field("replay_enabled", &self.replay_buffer.is_enabled())
            .finish()
    }
}

impl CaptureManager {
    pub fn get_saved_capture_dir() -> Option<PathBuf> {
        let settings = crate::window::settings::load_app_settings();
        settings
            .get(SETTING_CAPTURE_DIR)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    }

    pub fn set_saved_capture_dir(path: &Path) -> Result<()> {
        let _ = std::fs::create_dir_all(path);
        crate::window::settings::save_app_setting(SETTING_CAPTURE_DIR, &path.to_string_lossy())
    }

    pub fn set_instant_replay_enabled(&self, enabled: bool) {
        if enabled {
            self.replay_buffer
                .set_audio_enabled(self.is_pc_rec_audio_enabled());
        }
        self.replay_buffer.set_enabled(enabled);
    }

    pub fn is_instant_replay_enabled(&self) -> bool {
        self.replay_buffer.is_enabled()
    }

    pub fn set_pc_rec_audio_enabled(&self, enabled: bool) {
        self.replay_buffer.set_audio_enabled(enabled);
    }

    pub fn is_pc_rec_audio_enabled(&self) -> bool {
        crate::window::settings::load_app_settings()
            .get("dtsync_pc_rec_audio")
            .is_some_and(|v| v == "true")
    }

    pub fn status_payload(&self) -> CaptureStatusPayload {
        let mut pc_guard = self.pc_recording.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref pc) = *pc_guard
            && !pc.is_alive()
        {
            *pc_guard = None;
        }
        let mut rec_guard = self.active_recording.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref rec) = *rec_guard
            && !crate::scrcpy::process::is_pid_alive(rec.pid)
        {
            *rec_guard = None;
        }
        let (is_recording, recording_file, recording_serial, recording_started_epoch_ms) =
            if let Some(ref pc) = *pc_guard {
                (
                    true,
                    Some(pc.file_path.clone()),
                    Some(pc.serial.clone()),
                    Some(pc.started_epoch_ms),
                )
            } else if let Some(ref r) = *rec_guard {
                (
                    true,
                    Some(r.file_path.clone()),
                    Some(r.serial.clone()),
                    Some(r.started_epoch_ms),
                )
            } else {
                (false, None, None, None)
            };
        let capture_dir = Self::get_saved_capture_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let last_shot = self
            .last_screenshot_file
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        CaptureStatusPayload {
            capture_dir,
            is_recording,
            recording_file,
            recording_serial,
            recording_started_epoch_ms,
            last_screenshot_file: last_shot,
            replay_enabled: self.replay_buffer.is_enabled(),
            replay_buffered_secs: self.replay_buffer.buffered_seconds(),
            pc_rec_audio_enabled: self.is_pc_rec_audio_enabled(),
        }
    }

    pub fn is_recording(&self) -> bool {
        let mut pc_guard = self.pc_recording.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref pc) = *pc_guard
            && !pc.is_alive()
        {
            *pc_guard = None;
        }
        if pc_guard.is_some() {
            return true;
        }
        let mut rec_guard = self.active_recording.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref rec) = *rec_guard
            && !crate::scrcpy::process::is_pid_alive(rec.pid)
        {
            *rec_guard = None;
        }
        rec_guard.is_some()
    }

    pub async fn ensure_capture_dir(&self, ask_new_folder: bool) -> Result<Option<PathBuf>> {
        let current = Self::get_saved_capture_dir();
        if !ask_new_folder && let Some(ref dir) = current {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Impossible d'accéder au dossier {}", dir.display()))?;
            return Ok(Some(dir.clone()));
        }

        let initial_hint = current
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .or_else(default_pictures_hint);
        let title = if ask_new_folder || current.is_some() {
            "Choisir un dossier de sauvegarde pour vos captures et vidéos"
        } else {
            "Où voulez-vous enregistrer vos captures d'écran et vidéos ?"
        };

        let chosen = tokio::task::spawn_blocking(move || {
            pick_folder_dialog(initial_hint.as_deref(), title)
        })
        .await
        .ok()
        .flatten();

        if let Some(dir_str) = chosen {
            let dir = PathBuf::from(dir_str);
            Self::set_saved_capture_dir(&dir)?;
            Ok(Some(dir))
        } else {
            Ok(None)
        }
    }

    pub async fn take_screenshot(
        &self,
        adb: &AdbClient,
        serial: &str,
        target_slot: Option<u8>,
        ask_new_folder: bool,
    ) -> Result<Option<PathBuf>> {
        let Some(dir) = self.ensure_capture_dir(ask_new_folder).await? else {
            return Ok(None);
        };
        self.take_screenshot_in_dir(adb, serial, target_slot, &dir, None)
            .await
            .map(Some)
    }

    pub async fn take_screenshot_in_dir(
        &self,
        adb: &AdbClient,
        serial: &str,
        target_slot: Option<u8>,
        dir: &Path,
        fallback_display_id: Option<u32>,
    ) -> Result<PathBuf> {
        let stamp = format_timestamp();
        let target_tag = match target_slot {
            Some(s) if s > 0 => format!("Compte{}", s),
            _ => "Ecran".to_string(),
        };
        let filename = format!("DTSync_Capture_{}_{}.png", target_tag, stamp);
        let out_path = dir.join(filename);

        let target_hwnd = crate::window::focus::find_window_for_capture(target_slot);
        let png_bytes = if let Some((hwnd, _title)) = target_hwnd {
            match tokio::task::spawn_blocking(move || png_clipboard::capture_hwnd_client_png(hwnd))
                .await
            {
                Ok(Ok(bytes)) => bytes,
                _ => adb_screencap_png(adb, serial, fallback_display_id).await?,
            }
        } else {
            adb_screencap_png(adb, serial, fallback_display_id).await?
        };

        tokio::fs::write(&out_path, &png_bytes)
            .await
            .with_context(|| format!("Échec écriture capture {}", out_path.display()))?;

        let out_str = out_path.to_string_lossy().to_string();
        *self.last_screenshot_file.lock().unwrap_or_else(|p| p.into_inner()) = Some(out_str);
        Ok(out_path)
    }

    pub async fn save_instant_replay(&self, ask_new_folder: bool) -> Result<Option<(PathBuf, u32)>> {
        let Some(dir) = self.ensure_capture_dir(ask_new_folder).await? else {
            return Ok(None);
        };
        let stamp = format_timestamp();
        let out_path = dir.join(format!("DTSync_Replay30s_{}.mp4", stamp));
        let replay = self.replay_buffer.clone();
        let out_clone = out_path.clone();
        let secs = tokio::task::spawn_blocking(move || replay.save_replay_to_mp4(&out_clone))
            .await
            .map_err(|e| anyhow::anyhow!("Erreur thread Instant Replay : {}", e))??;
        let out_str = out_path.to_string_lossy().to_string();
        *self.last_screenshot_file.lock().unwrap_or_else(|p| p.into_inner()) = Some(out_str);
        Ok(Some((out_path, secs)))
    }

    pub async fn take_screenshot_to_clipboard(
        &self,
        adb: &AdbClient,
        serial: &str,
        target_slot: Option<u8>,
    ) -> Result<()> {
        let target_hwnd = crate::window::focus::find_window_for_capture(target_slot);
        if let Some((hwnd, _title)) = target_hwnd
            && let Ok(Ok((w, h, bgra))) =
                tokio::task::spawn_blocking(move || png_clipboard::capture_hwnd_client_bgra(hwnd))
                    .await
        {
            return tokio::task::spawn_blocking(move || copy_bgra_to_clipboard(w, h, &bgra))
                .await
                .map_err(|e| anyhow::anyhow!("Erreur thread presse-papiers : {}", e))?;
        }
        let png_bytes = adb_screencap_png(adb, serial, None).await?;
        tokio::task::spawn_blocking(move || copy_png_to_clipboard(&png_bytes))
            .await
            .map_err(|e| anyhow::anyhow!("Erreur thread presse-papiers : {}", e))?
    }

    pub async fn start_recording_with_options(
        &self,
        scrcpy_path: &Path,
        adb: &AdbClient,
        serial: &str,
        ask_new_folder: bool,
        display_id: Option<u32>,
        with_audio: bool,
    ) -> Result<Option<PathBuf>> {
        self.start_recording_smart(
            scrcpy_path,
            adb,
            serial,
            ask_new_folder,
            display_id,
            None,
            with_audio,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_recording_smart(
        &self,
        scrcpy_path: &Path,
        adb: &AdbClient,
        serial: &str,
        ask_new_folder: bool,
        display_id: Option<u32>,
        target_slot: Option<u8>,
        with_audio: bool,
        on_headless_exit: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Option<PathBuf>> {
        if self.is_recording()
            || self
                .starting_recording
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
        {
            anyhow::bail!("Un enregistrement est déjà en cours.");
        }
        struct RecordingStartReset(Arc<AtomicBool>);
        impl Drop for RecordingStartReset {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _start_guard = RecordingStartReset(self.starting_recording.clone());

        if serial.is_empty() {
            anyhow::bail!("Aucun appareil connecté à enregistrer.");
        }

        let Some(dir) = self.ensure_capture_dir(ask_new_folder).await? else {
            return Ok(None);
        };
        if self.is_recording() {
            anyhow::bail!("Un enregistrement est déjà en cours.");
        }

        let stamp = format_timestamp();
        let safe_serial: String = serial
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();

        let exited_notified = Arc::new(AtomicBool::new(false));
        let notify_exit_once: Arc<dyn Fn() + Send + Sync> = {
            let cb_opt = on_headless_exit.clone();
            let flag = exited_notified.clone();
            Arc::new(move || {
                if !flag.swap(true, Ordering::AcqRel)
                    && let Some(ref cb) = cb_opt
                {
                    cb();
                }
            })
        };

        // Fast path: PC-side zero-tablet-load hardware H.264 `.mp4` recording directly from the
        // already-open scrcpy window HWND (0 ms start, 0% extra load on Android, zero ADB contention).
        if let Some((hwnd, _title)) = crate::window::focus::find_window_for_capture(target_slot) {
            let out_mp4 = dir.join(format!("DTSync_Video_{}_{}.mp4", safe_serial, stamp));
            let ser_owned = serial.to_string();
            let mp4_clone = out_mp4.clone();
            let pc_rec_ref = self.pc_recording.clone();
            let on_exit_cb = notify_exit_once.clone();
            let mp4_path_str = out_mp4.to_string_lossy().to_string();
            let pc_exit = Arc::new(move || {
                {
                    let mut guard = pc_rec_ref.lock().unwrap_or_else(|p| p.into_inner());
                    if guard.as_ref().is_some_and(|r| r.file_path == mp4_path_str) {
                        *guard = None;
                    }
                }
                on_exit_cb();
            });
            match tokio::task::spawn_blocking(move || {
                pc_recorder::start_pc_window_recording_with_exit_and_audio(
                    hwnd,
                    ser_owned,
                    mp4_clone,
                    with_audio,
                    Some(pc_exit),
                )
            })
            .await
            {
                Ok(Ok(active_pc)) => {
                    if active_pc.is_alive() {
                        *self.pc_recording.lock().unwrap_or_else(|p| p.into_inner()) =
                            Some(active_pc);
                    } else {
                        notify_exit_once();
                    }
                    return Ok(Some(out_mp4));
                }
                Ok(Err(e)) => {
                    eprintln!(
                        "[WARN] Enregistrement PC impossible ({}), bascule sur enregistrement scrcpy.",
                        e
                    );
                }
                Err(e) => {
                    eprintln!(
                        "[WARN] Thread enregistrement PC interrompu ({}), bascule sur enregistrement scrcpy.",
                        e
                    );
                }
            }
        }

        // Fallback path (headless / no open scrcpy window): hardened scrcpy recorder on dedicated band 27290..=27299
        crate::storage::verify_scrcpy_companions_once()?;
        let cap_port = allocate_capture_port();
        let out_path = dir.join(format!("DTSync_Video_{}_{}.mkv", safe_serial, stamp));
        let mut cmd = crate::scrcpy::process::build_scrcpy_base_command(
            scrcpy_path,
            &adb.absolute_adb_path(),
            true,
        );
        cmd.arg(format!("--serial={}", serial));
        if let Some(did) = display_id
            && did > 0
        {
            cmd.arg(format!("--display-id={}", did));
        }
        cmd.arg(format!("--port={}", cap_port))
            .arg("--no-window")
            .arg("--no-cleanup");
        if with_audio {
            cmd.arg("--audio-source=playback")
                .arg("--audio-buffer=30");
        } else {
            cmd.arg("--no-audio");
        }
        cmd.arg("--no-control")
            .arg("--max-size=1920")
            .arg("--max-fps=60")
            .arg("--video-codec=h264")
            .arg("--video-codec-options=i-frame-interval=1")
            .arg("--video-bit-rate=8M")
            .arg("--record-format=mkv")
            .arg(format!("--record={}", out_path.to_string_lossy()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let mut child = cmd
            .kill_on_drop(true)
            .spawn()
            .context("Impossible de démarrer l'enregistrement scrcpy")?;
        let pid = child.id().context("PID enregistrement scrcpy introuvable")?;
        static CAPTURE_JOB: std::sync::OnceLock<Option<isize>> = std::sync::OnceLock::new();
        let job = *CAPTURE_JOB.get_or_init(crate::scrcpy::process::init_job_object);
        crate::scrcpy::process::assign_to_job(job, pid);

        let started_epoch_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        *self.active_recording.lock().unwrap_or_else(|p| p.into_inner()) = Some(ActiveRecording {
            pid,
            serial: serial.to_string(),
            file_path: out_path.to_string_lossy().to_string(),
            started_epoch_ms,
        });

        let rec_watch = self.active_recording.clone();
        tokio::spawn(async move {
            let _ = child.wait().await;
            let was_active = {
                let mut guard = rec_watch.lock().unwrap_or_else(|p| p.into_inner());
                if guard.as_ref().is_some_and(|r| r.pid == pid) {
                    *guard = None;
                    true
                } else {
                    false
                }
            };
            if was_active {
                notify_exit_once();
            }
        });

        Ok(Some(out_path))
    }

    #[doc(hidden)]
    pub fn set_active_pc_recording_for_test(&self, rec: pc_recorder::ActivePcRecording) {
        *self.pc_recording.lock().unwrap_or_else(|p| p.into_inner()) = Some(rec);
    }

    pub fn stop_recording_result(&self) -> Result<Option<String>> {
        let pc_opt = self
            .pc_recording
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        if let Some(pc) = pc_opt {
            return pc.stop_and_finalize().map(Some);
        }
        let rec = self
            .active_recording
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        if let Some(r) = rec {
            crate::scrcpy::process::stop_headless_process_gracefully(r.pid, 2500);
            Ok(Some(r.file_path))
        } else {
            Ok(None)
        }
    }

    pub fn stop_recording(&self) -> Option<String> {
        match self.stop_recording_result() {
            Ok(path) => path,
            Err(e) => {
                eprintln!("[ERROR] Arrêt de l'enregistrement PC échoué : {}", e);
                None
            }
        }
    }
}

fn allocate_capture_port() -> u16 {
    for port in 27290u16..=27299u16 {
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
    27290
}

async fn adb_screencap_png(adb: &AdbClient, serial: &str, display_id: Option<u32>) -> Result<Vec<u8>> {
    if serial.is_empty() {
        anyhow::bail!("Aucune fenêtre active ni appareil connecté pour la capture.");
    }
    crate::storage::verify_adb_companions_once()?;
    let mut cmd = Command::new(adb.absolute_adb_path());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.env("ADB_LIBUSB", "0");
    }
    cmd.env("ADB_MDNS_AUTO_CONNECT", "0")
        .env("ADB_MDNS_OPENSCREEN", "0")
        .arg("-s")
        .arg(serial)
        .arg("exec-out")
        .arg("screencap");
    if let Some(did) = display_id
        && did > 0
    {
        cmd.arg("-d").arg(did.to_string());
    }
    cmd.arg("-p")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let out = tokio::time::timeout(std::time::Duration::from_secs(10), cmd.output())
        .await
        .map_err(|_| anyhow::anyhow!("Délai dépassé lors de la capture ADB"))?
        .context("Impossible d'exécuter adb screencap")?;

    if !out.status.success() || out.stdout.len() < 8 {
        let err = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("Échec capture ADB : {}", err.trim());
    }
    Ok(out.stdout)
}

fn default_pictures_hint() -> Option<String> {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let pics = PathBuf::from(profile).join("Pictures");
        if pics.exists() {
            return Some(pics.to_string_lossy().to_string());
        }
    }
    None
}

pub fn format_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_epoch_utc(secs)
}

pub fn format_epoch_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let h = sod / 3600;
    let m = (sod % 3600) / 60;
    let s = sod % 60;
    let (year, mo, d) = crate::storage::civil_from_days(days);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", year, mo, d, h, m, s)
}
