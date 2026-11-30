use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::process::Command;

use crate::adb::AdbClient;
use crate::scrcpy::process::terminate_process_gracefully;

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
}

#[derive(Clone, Debug)]
struct ActiveRecording {
    pid: u32,
    serial: String,
    file_path: String,
    started_epoch_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct CaptureManager {
    active_recording: Arc<Mutex<Option<ActiveRecording>>>,
    starting_recording: Arc<AtomicBool>,
    last_screenshot_file: Arc<Mutex<Option<String>>>,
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

    pub fn status_payload(&self) -> CaptureStatusPayload {
        let mut rec_guard = self.active_recording.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ref rec) = *rec_guard
            && !crate::scrcpy::process::is_pid_alive(rec.pid)
        {
            *rec_guard = None;
        }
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
            is_recording: rec_guard.is_some(),
            recording_file: rec_guard.as_ref().map(|r| r.file_path.clone()),
            recording_serial: rec_guard.as_ref().map(|r| r.serial.clone()),
            recording_started_epoch_ms: rec_guard.as_ref().map(|r| r.started_epoch_ms),
            last_screenshot_file: last_shot,
        }
    }

    pub fn is_recording(&self) -> bool {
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

        let stamp = format_timestamp();
        let target_tag = match target_slot {
            Some(s) if s > 0 => format!("Compte{}", s),
            _ => "Ecran".to_string(),
        };
        let filename = format!("DTSync_Capture_{}_{}.png", target_tag, stamp);
        let out_path = dir.join(filename);

        let target_hwnd = crate::window::focus::find_window_for_capture(target_slot);
        let png_bytes = if let Some((hwnd, _title)) = target_hwnd {
            match tokio::task::spawn_blocking(move || capture_hwnd_client_png(hwnd)).await {
                Ok(Ok(bytes)) => bytes,
                _ => adb_screencap_png(adb, serial).await?,
            }
        } else {
            adb_screencap_png(adb, serial).await?
        };

        tokio::fs::write(&out_path, &png_bytes)
            .await
            .with_context(|| format!("Échec écriture capture {}", out_path.display()))?;

        let out_str = out_path.to_string_lossy().to_string();
        *self.last_screenshot_file.lock().unwrap_or_else(|p| p.into_inner()) = Some(out_str);
        Ok(Some(out_path))
    }

    pub async fn take_screenshot_to_clipboard(
        &self,
        adb: &AdbClient,
        serial: &str,
        target_slot: Option<u8>,
    ) -> Result<()> {
        let target_hwnd = crate::window::focus::find_window_for_capture(target_slot);
        let png_bytes = if let Some((hwnd, _title)) = target_hwnd {
            match tokio::task::spawn_blocking(move || capture_hwnd_client_png(hwnd)).await {
                Ok(Ok(bytes)) => bytes,
                _ => adb_screencap_png(adb, serial).await?,
            }
        } else {
            adb_screencap_png(adb, serial).await?
        };
        tokio::task::spawn_blocking(move || copy_png_to_clipboard(&png_bytes))
            .await
            .map_err(|e| anyhow::anyhow!("Erreur thread presse-papiers : {}", e))?
    }

    pub async fn start_recording(
        &self,
        scrcpy_path: &Path,
        adb: &AdbClient,
        serial: &str,
        ask_new_folder: bool,
    ) -> Result<Option<PathBuf>> {
        self.start_recording_with_options(scrcpy_path, adb, serial, ask_new_folder, None, false)
            .await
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
        let out_path = dir.join(format!("DTSync_Video_{}_{}.mkv", safe_serial, stamp));

        let mut cmd = Command::new(scrcpy_path);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Some(parent) = scrcpy_path.parent() {
            cmd.current_dir(parent);
            let srv = parent.join("scrcpy-server");
            if srv.exists() {
                cmd.env("SCRCPY_SERVER_PATH", &srv);
            }
        }
        cmd.arg(format!("--serial={}", serial));
        if let Some(did) = display_id
            && did > 0
        {
            cmd.arg(format!("--display-id={}", did));
        }
        cmd.arg("--no-window");
        if with_audio {
            cmd.arg("--audio-source=playback")
                .arg("--audio-buffer=30");
        } else {
            cmd.arg("--no-audio");
        }
        cmd.arg("--no-control")
            .arg("--max-fps=60")
            .arg("--video-codec=h264")
            .arg("--video-bit-rate=8M")
            .arg("--record-format=mkv")
            .arg(format!("--record={}", out_path.to_string_lossy()))
            .env("ADB", adb.absolute_adb_path())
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
            let mut guard = rec_watch.lock().unwrap_or_else(|p| p.into_inner());
            if guard.as_ref().is_some_and(|r| r.pid == pid) {
                *guard = None;
            }
        });

        Ok(Some(out_path))
    }

    pub fn stop_recording(&self) -> Option<String> {
        let rec = self.active_recording.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(r) = rec {
            terminate_process_gracefully(r.pid, 250);
            Some(r.file_path)
        } else {
            None
        }
    }
}

async fn adb_screencap_png(adb: &AdbClient, serial: &str) -> Result<Vec<u8>> {
    if serial.is_empty() {
        anyhow::bail!("Aucune fenêtre active ni appareil connecté pour la capture.");
    }
    let mut cmd = Command::new(adb.absolute_adb_path());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.arg("-s")
        .arg(serial)
        .arg("exec-out")
        .arg("screencap")
        .arg("-p")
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

    // Howard Hinnant's Euclidean civil-from-days conversion
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if mo <= 2 { y + 1 } else { y };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", year, mo, d, h, m, s)
}

pub fn encode_bgra_to_png(width: u32, height: u32, bgra: &[u8]) -> Result<Vec<u8>> {
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    if width == 0 || height == 0 {
        anyhow::bail!("Dimensions invalides pour la capture PNG");
    }
    let expected = (width as usize) * (height as usize) * 4;
    if bgra.len() < expected {
        anyhow::bail!("Tampon pixel incomplet pour l'encodage PNG");
    }

    let stride = (width as usize) * 4;
    let mut raw_scanlines = Vec::with_capacity((stride + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw_scanlines.push(0u8); // Filter type 0 (None)
        let row = &bgra[(y * stride)..((y + 1) * stride)];
        for px in row.as_chunks::<4>().0 {
            // Convert BGRA (Win32 DIB) to opaque RGBA
            raw_scanlines.push(px[2]);
            raw_scanlines.push(px[1]);
            raw_scanlines.push(px[0]);
            raw_scanlines.push(255);
        }
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&raw_scanlines)?;
    let idat = encoder.finish()?;

    let mut png = Vec::with_capacity(idat.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &idat);
    write_png_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Decodes an uncompressed/zlib-compressed 8-bit RGB or RGBA PNG into `(width, height, BGRA pixels)`.
pub fn decode_png_to_bgra(png_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    use std::io::Read;

    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if png_bytes.len() < 8 || png_bytes[..8] != PNG_SIG {
        anyhow::bail!("Signature PNG invalide");
    }

    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut idat = Vec::new();

    while pos + 12 <= png_bytes.len() {
        let len = u32::from_be_bytes([png_bytes[pos], png_bytes[pos + 1], png_bytes[pos + 2], png_bytes[pos + 3]]) as usize;
        let chunk_type = &png_bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.saturating_add(len);
        if data_end + 4 > png_bytes.len() {
            anyhow::bail!("Chunk PNG tronqué");
        }
        let data = &png_bytes[data_start..data_end];
        if chunk_type == b"IHDR" {
            if data.len() < 13 {
                anyhow::bail!("IHDR invalide");
            }
            width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
            bit_depth = data[8];
            color_type = data[9];
            if data[12] != 0 {
                anyhow::bail!("PNG entrelacé non supporté");
            }
        } else if chunk_type == b"IDAT" {
            idat.extend_from_slice(data);
        } else if chunk_type == b"IEND" {
            break;
        }
        pos = data_end + 4;
    }

    if width == 0 || height == 0 || bit_depth != 8 {
        anyhow::bail!("Format PNG non supporté ({}x{}, {} bits)", width, height, bit_depth);
    }
    let bpp: usize = match color_type {
        2 => 3, // RGB
        6 => 4, // RGBA
        _ => anyhow::bail!("Type de couleur PNG non supporté ({})", color_type),
    };

    let stride = (width as usize) * bpp;
    let expected_raw = (stride + 1) * (height as usize);
    let mut decoder = flate2::read::ZlibDecoder::new(idat.as_slice());
    let mut raw = Vec::with_capacity(expected_raw);
    decoder
        .read_to_end(&mut raw)
        .context("Décompression IDAT PNG impossible")?;
    if raw.len() < expected_raw {
        anyhow::bail!("Données décompressées PNG incomplètes");
    }

    let mut prev_line = vec![0u8; stride];
    let mut curr_line = vec![0u8; stride];
    let mut bgra = Vec::with_capacity((width as usize) * (height as usize) * 4);

    for y in 0..(height as usize) {
        let row_start = y * (stride + 1);
        let filter = raw[row_start];
        let src = &raw[row_start + 1..row_start + 1 + stride];
        for i in 0..stride {
            let x = src[i];
            let a = if i >= bpp { curr_line[i - bpp] } else { 0 };
            let b = prev_line[i];
            let c = if i >= bpp { prev_line[i - bpp] } else { 0 };
            curr_line[i] = match filter {
                0 => x,
                1 => x.wrapping_add(a),
                2 => x.wrapping_add(b),
                3 => x.wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => x.wrapping_add(paeth_predictor(a, b, c)),
                other => anyhow::bail!("Filtre PNG inconnu : {}", other),
            };
        }
        for px in curr_line.chunks_exact(bpp) {
            let (r, g, b, a) = if bpp == 4 {
                (px[0], px[1], px[2], px[3])
            } else {
                (px[0], px[1], px[2], 255)
            };
            bgra.extend_from_slice(&[b, g, r, a]);
        }
        std::mem::swap(&mut prev_line, &mut curr_line);
    }

    Ok((width, height, bgra))
}

/// Converts PNG bytes into a Windows CF_DIB (`BITMAPINFOHEADER` + top-down 32-bit BGRA pixel buffer).
pub fn png_to_cf_dib(png_bytes: &[u8]) -> Result<Vec<u8>> {
    let (width, height, bgra) = decode_png_to_bgra(png_bytes)?;
    let mut dib = Vec::with_capacity(40 + bgra.len());
    // BITMAPINFOHEADER (40 bytes)
    dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
    dib.extend_from_slice(&(width as i32).to_le_bytes()); // biWidth
    dib.extend_from_slice(&(-(height as i32)).to_le_bytes()); // biHeight (negative = top-down)
    dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    dib.extend_from_slice(&(bgra.len() as u32).to_le_bytes()); // biSizeImage
    dib.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    dib.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    dib.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    dib.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
    dib.extend_from_slice(&bgra);
    Ok(dib)
}

#[cfg(windows)]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<()> {
    use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    struct GlobalMemGuard(HGLOBAL);
    impl Drop for GlobalMemGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = GlobalFree(self.0);
                }
            }
        }
    }

    const CF_DIB: u32 = 8;
    let dib = png_to_cf_dib(png_bytes)?;

    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE, dib.len());
        if hmem.is_null() {
            anyhow::bail!("Allocation mémoire presse-papiers échouée");
        }
        let mut guard = GlobalMemGuard(hmem);

        let locked = GlobalLock(guard.0) as *mut u8;
        if locked.is_null() {
            anyhow::bail!("Verrouillage mémoire presse-papiers échoué");
        }
        std::ptr::copy_nonoverlapping(dib.as_ptr(), locked, dib.len());
        let _ = GlobalUnlock(guard.0);

        struct ClipboardGuard;
        impl Drop for ClipboardGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseClipboard();
                }
            }
        }

        let mut opened = false;
        for _ in 0..6 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        if !opened {
            anyhow::bail!("Impossible d'ouvrir le presse-papiers Windows");
        }
        let _clip_guard = ClipboardGuard;
        let _ = EmptyClipboard();
        let set_ok = SetClipboardData(CF_DIB, guard.0 as _);
        if set_ok.is_null() {
            anyhow::bail!("Échec d'écriture CF_DIB dans le presse-papiers");
        }
        // Windows owns HGLOBAL after SetClipboardData succeeds
        guard.0 = std::ptr::null_mut();
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn copy_png_to_clipboard(_png_bytes: &[u8]) -> Result<()> {
    anyhow::bail!("Presse-papiers image disponible sous Windows uniquement")
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc = crc32fast::Hasher::new();
    crc.update(tag);
    crc.update(data);
    out.extend_from_slice(&crc.finalize().to_be_bytes());
}

#[cfg(windows)]
fn capture_hwnd_client_png(hwnd_val: isize) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

    let hwnd = hwnd_val as HWND;
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        anyhow::bail!("GetClientRect a échoué");
    }
    let width = (rect.right - rect.left).max(0) as u32;
    let height = (rect.bottom - rect.top).max(0) as u32;
    if width < 8 || height < 8 {
        anyhow::bail!("Fenêtre trop petite ou minimisée");
    }

    unsafe {
        struct GdiCaptureGuard {
            hwnd: HWND,
            hdc_screen: windows_sys::Win32::Graphics::Gdi::HDC,
            hdc_mem: windows_sys::Win32::Graphics::Gdi::HDC,
            hbitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
            old: windows_sys::Win32::Graphics::Gdi::HGDIOBJ,
        }
        impl Drop for GdiCaptureGuard {
            fn drop(&mut self) {
                unsafe {
                    if !self.hdc_mem.is_null() && !self.old.is_null() {
                        SelectObject(self.hdc_mem, self.old);
                    }
                    if !self.hbitmap.is_null() {
                        DeleteObject(self.hbitmap);
                    }
                    if !self.hdc_mem.is_null() {
                        DeleteDC(self.hdc_mem);
                    }
                    if !self.hdc_screen.is_null() {
                        ReleaseDC(self.hwnd, self.hdc_screen);
                    }
                }
            }
        }

        let hdc_screen = GetDC(hwnd);
        if hdc_screen.is_null() {
            anyhow::bail!("GetDC a échoué");
        }
        let mut gdi = GdiCaptureGuard {
            hwnd,
            hdc_screen,
            hdc_mem: std::ptr::null_mut(),
            hbitmap: std::ptr::null_mut(),
            old: std::ptr::null_mut(),
        };
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_null() {
            anyhow::bail!("CreateCompatibleDC a échoué");
        }
        gdi.hdc_mem = hdc_mem;

        let hbitmap = CreateCompatibleBitmap(hdc_screen, width as i32, height as i32);
        if hbitmap.is_null() {
            anyhow::bail!("CreateCompatibleBitmap a échoué");
        }
        gdi.hbitmap = hbitmap;

        let old = SelectObject(hdc_mem, hbitmap);
        gdi.old = old;

        // PW_CLIENTONLY (1) | PW_RENDERFULLCONTENT (2) captures SDL/Direct3D windows cleanly
        let ok_pw = PrintWindow(hwnd, hdc_mem, 1 | 2);
        if ok_pw == 0 {
            let _ = BitBlt(
                hdc_mem,
                0,
                0,
                width as i32,
                height as i32,
                hdc_screen,
                0,
                0,
                SRCCOPY,
            );
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width as i32;
        bmi.bmiHeader.biHeight = -(height as i32); // Top-down scanlines
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut buf = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = GetDIBits(
            hdc_mem,
            hbitmap,
            0,
            height,
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        );

        drop(gdi);

        if lines == 0 {
            anyhow::bail!("GetDIBits a échoué");
        }
        encode_bgra_to_png(width, height, &buf)
    }
}

#[cfg(not(windows))]
fn capture_hwnd_client_png(_hwnd_val: isize) -> Result<Vec<u8>> {
    anyhow::bail!("Capture fenêtre Windows uniquement")
}

#[cfg(windows)]
pub fn pick_folder_dialog(initial_dir: Option<&str>, title: &str) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::{
        BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW,
        SHBrowseForFolderW, SHGetPathFromIDListW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

    const BFFM_INITIALIZED: u32 = 1;
    const BFFM_SETSELECTIONW: u32 = 0x0400 + 103;

    unsafe extern "system" fn browse_cb(
        hwnd: HWND,
        msg: u32,
        _lparam: LPARAM,
        data: LPARAM,
    ) -> i32 {
        if msg == BFFM_INITIALIZED && data != 0 {
            unsafe {
                SendMessageW(hwnd, BFFM_SETSELECTIONW, 1, data);
            }
        }
        0
    }

    let mut title_w: Vec<u16> = std::ffi::OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let initial_w: Option<Vec<u16>> = initial_dir.map(|d| {
        std::ffi::OsStr::new(d)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    });
    let mut display_buf = [0u16; 260];

    unsafe {
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let should_uninit = hr == 0 || hr == 1; // S_OK or S_FALSE
        struct ComUninitGuard(bool);
        impl Drop for ComUninitGuard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe {
                        CoUninitialize();
                    }
                }
            }
        }
        let _com_guard = ComUninitGuard(should_uninit);

        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.pszDisplayName = display_buf.as_mut_ptr();
        bi.lpszTitle = title_w.as_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
        if let Some(ref init) = initial_w {
            bi.lpfn = Some(browse_cb);
            bi.lParam = init.as_ptr() as LPARAM;
        }
        // Satisfy unused_mut warning cleanly via raw pointer cast already taken
        let _ = &mut title_w;

        let pidl = SHBrowseForFolderW(&bi);
        if !pidl.is_null() {
            let mut path_buf = [0u16; 1024];
            let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
            CoTaskMemFree(pidl as *const core::ffi::c_void);
            if ok != 0 {
                let len = path_buf.iter().position(|&c| c == 0).unwrap_or(0);
                if len > 0 {
                    return Some(OsString::from_wide(&path_buf[..len]).to_string_lossy().to_string());
                }
            }
        }
        None
    }
}

#[cfg(not(windows))]
pub fn pick_folder_dialog(_initial_dir: Option<&str>, _title: &str) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn pick_save_json_dialog(default_name: &str) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter: Vec<u16> = "Fichier JSON (*.json)\0*.json\0Tous (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = std::ffi::OsStr::new("Exporter la configuration DTSync")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let def_ext: Vec<u16> = "json\0".encode_utf16().collect();
    let mut file_buf = [0u16; 1024];
    for (i, ch) in default_name.encode_utf16().take(file_buf.len() - 1).enumerate() {
        file_buf[i] = ch;
    }

    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = def_ext.as_ptr();
        ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | 0x0000_0008; // OFN_NOCHANGEDIR
        if GetSaveFileNameW(&mut ofn) != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
            if len > 0 {
                return Some(OsString::from_wide(&file_buf[..len]).to_string_lossy().to_string());
            }
        }
        None
    }
}

#[cfg(not(windows))]
pub fn pick_save_json_dialog(_default_name: &str) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn pick_open_json_dialog() -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter: Vec<u16> = "Fichier JSON (*.json)\0*.json\0Tous (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = std::ffi::OsStr::new("Importer une configuration DTSync")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut file_buf = [0u16; 1024];

    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | 0x0000_0008; // OFN_NOCHANGEDIR
        if GetOpenFileNameW(&mut ofn) != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
            if len > 0 {
                return Some(OsString::from_wide(&file_buf[..len]).to_string_lossy().to_string());
            }
        }
        None
    }
}

#[cfg(not(windows))]
pub fn pick_open_json_dialog() -> Option<String> {
    None
}

pub fn open_folder_in_explorer(dir: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = dir;
}

/// Opens a captured screenshot or video file with the default system viewer.
pub fn open_file_in_viewer(file_path: &Path) {
    if !file_path.exists() {
        return;
    }
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = file_path.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = file_path;
}

/// Opens an HTTPS URL in the user's default system browser without spawning a shell.
pub fn open_external_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = OsStr::new(url).encode_wide().chain(Some(0)).collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = url;
}
