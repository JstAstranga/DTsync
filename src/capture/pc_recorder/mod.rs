//! Zero-tablet-load PC-side H.264 `.mp4` recorder & 30-second Instant Replay ring buffer.
//!
//! Captures the already-open `scrcpy` window HWND directly on the PC (0% extra load on the
//! Android tablet, 0 ms startup latency, zero ADB port collision) and encodes hardware-accelerated
//! H.264 `.mp4` via Windows Media Foundation (`mfplat.dll` + `mfreadwrite.dll` with
//! `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS = 1`, automatically using RTX NVENC / QSV / AMF with
//! Microsoft H.264 software fallback) plus optional WASAPI Process Loopback AAC audio.
//!
//! The opt-in 30-second Instant Replay buffer keeps delta-XOR + fast-deflate RGB565 frames in
//! bounded RAM (<= 64 MB) and optional synchronized audio (<= 8 MB) with keyframes every 2s.

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub mod gdi;
pub mod mf_writer;
pub mod replay;
pub mod wasapi_audio;

pub use gdi::*;
pub use mf_writer::*;
pub use replay::*;
pub use wasapi_audio::*;

pub const PC_VIDEO_ONLY_NOTICE: &str = "Enregistrement PC : piste video seule (sans audio PC)";
pub const PC_AV_NOTICE: &str = "Enregistrement PC 60 FPS : video H.264 + audio du jeu (WASAPI AAC)";

/// Manages an active PC-side live H.264 `.mp4` recording thread (0 ms start, 0% tablet load).
pub struct ActivePcRecording {
    stop_flag: Arc<AtomicBool>,
    exited_flag: Arc<AtomicBool>,
    join_handle: Option<std::thread::JoinHandle<Result<()>>>,
    pub file_path: String,
    pub serial: String,
    pub started_epoch_ms: u64,
    pub has_audio: bool,
}

impl ActivePcRecording {
    #[doc(hidden)]
    pub fn from_worker(
        stop_flag: Arc<AtomicBool>,
        exited_flag: Arc<AtomicBool>,
        join_handle: std::thread::JoinHandle<Result<()>>,
        file_path: String,
        serial: String,
        started_epoch_ms: u64,
    ) -> Self {
        Self {
            stop_flag,
            exited_flag,
            join_handle: Some(join_handle),
            file_path,
            serial,
            started_epoch_ms,
            has_audio: false,
        }
    }

    pub fn is_alive(&self) -> bool {
        !self.exited_flag.load(Ordering::Acquire)
            && !self.stop_flag.load(Ordering::Acquire)
            && self.join_handle.as_ref().is_some_and(|h| !h.is_finished())
    }

    pub fn stop_and_finalize(mut self) -> Result<String> {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join_handle.take() {
            match handle.join() {
                Ok(res) => res?,
                Err(_) => anyhow::bail!("Thread d'enregistrement PC interrompu."),
            }
        }
        Ok(self.file_path)
    }
}

struct CapturedVideoFrame {
    bgra: Vec<u8>,
    elapsed: Duration,
}

/// Starts a zero-tablet-load PC-side live `.mp4` recording of `target_hwnd` (60 FPS H.264).
pub fn start_pc_window_recording(
    target_hwnd: isize,
    serial: String,
    out_path: PathBuf,
) -> Result<ActivePcRecording> {
    start_pc_window_recording_with_exit(target_hwnd, serial, out_path, None)
}

/// Starts a PC-side live `.mp4` recording (video-only default) with an optional exit callback.
pub fn start_pc_window_recording_with_exit(
    target_hwnd: isize,
    serial: String,
    out_path: PathBuf,
    on_exit: Option<Arc<dyn Fn() + Send + Sync>>,
) -> Result<ActivePcRecording> {
    start_pc_window_recording_with_exit_and_audio(target_hwnd, serial, out_path, false, on_exit)
}

/// Starts a 60 FPS PC-side live `.mp4` recording with optional WASAPI Process Loopback AAC audio.
pub fn start_pc_window_recording_with_exit_and_audio(
    target_hwnd: isize,
    serial: String,
    out_path: PathBuf,
    with_audio: bool,
    on_exit: Option<Arc<dyn Fn() + Send + Sync>>,
) -> Result<ActivePcRecording> {
    let (init_w, init_h, first_bgra) = capture_hwnd_scaled_even_bgra(target_hwnd, 1920)
        .context("Impossible de capturer la fenêtre de jeu PC pour l'enregistrement")?;

    if with_audio {
        eprintln!("{}", PC_AV_NOTICE);
    } else {
        eprintln!("{}", PC_VIDEO_ONLY_NOTICE);
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let exited_flag = Arc::new(AtomicBool::new(false));
    let stop_bg = stop_flag.clone();
    let exited_bg = exited_flag.clone();
    let out_str = out_path.to_string_lossy().to_string();
    let out_bg = out_path.clone();

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<bool>>();
    let join_handle = std::thread::Builder::new()
        .name("dtsync-pc-mp4-recorder".to_string())
        .spawn(move || -> Result<()> {
            const REC_FPS: u32 = 60;
            const REC_BITRATE_BPS: u32 = 12_000_000;
            let frame_byte_len = (init_w as usize) * (init_h as usize) * 4;

            let (video_tx, video_rx) = std::sync::mpsc::sync_channel::<CapturedVideoFrame>(4);
            let (pool_tx, pool_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(6);
            for _ in 0..5 {
                let _ = pool_tx.try_send(vec![0u8; frame_byte_len]);
            }
            let (audio_tx, audio_rx) = std::sync::mpsc::sync_channel::<AudioPcmChunk>(64);

            let (enc_ready_tx, enc_ready_rx) = std::sync::mpsc::channel::<Result<bool>>();
            let out_enc = out_bg.clone();
            let first_for_enc = first_bgra.clone();
            let pool_tx_enc = pool_tx.clone();
            let enc_handle = std::thread::Builder::new()
                .name("dtsync-pc-mp4-encoder".to_string())
                .spawn(move || -> Result<()> {
                    let mut writer = match MfMp4Writer::new_with_audio(
                        &out_enc,
                        init_w,
                        init_h,
                        REC_FPS,
                        REC_BITRATE_BPS,
                        with_audio,
                    ) {
                        Ok(w) => w,
                        Err(e) if with_audio => {
                            eprintln!(
                                "[WARN] Flux audio AAC indisponible ({}), repli sur piste video seule.",
                                e
                            );
                            match MfMp4Writer::new_with_audio(
                                &out_enc,
                                init_w,
                                init_h,
                                REC_FPS,
                                REC_BITRATE_BPS,
                                false,
                            ) {
                                Ok(w2) => w2,
                                Err(e2) => {
                                    let _ = enc_ready_tx.send(Err(anyhow::anyhow!("{}", e2)));
                                    return Err(e2);
                                }
                            }
                        }
                        Err(e) => {
                            let _ = enc_ready_tx.send(Err(anyhow::anyhow!("{}", e)));
                            return Err(e);
                        }
                    };

                    if let Err(e) = writer.write_bgra_frame_at(&first_for_enc, Duration::ZERO) {
                        let _ = enc_ready_tx.send(Err(anyhow::anyhow!("{}", e)));
                        return Err(e);
                    }
                    let audio_stream_ok = writer.has_audio_stream();
                    let _ = enc_ready_tx.send(Ok(audio_stream_ok));

                    let mut write_err: Option<anyhow::Error> = None;
                    loop {
                        while let Ok(chunk) = audio_rx.try_recv() {
                            if audio_stream_ok
                                && let Err(e) =
                                    writer.write_pcm_audio_at(&chunk.samples, chunk.elapsed)
                            {
                                eprintln!("[WARN] Echec ecriture audio AAC : {}", e);
                            }
                        }
                        match video_rx.recv_timeout(Duration::from_millis(20)) {
                            Ok(frame) => {
                                if write_err.is_none()
                                    && let Err(e) =
                                        writer.write_bgra_frame_at(&frame.bgra, frame.elapsed)
                                {
                                    write_err = Some(e);
                                }
                                let _ = pool_tx_enc.try_send(frame.bgra);
                                if write_err.is_some() {
                                    break;
                                }
                            }
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }

                    while let Ok(chunk) = audio_rx.try_recv() {
                        if audio_stream_ok {
                            let _ = writer.write_pcm_audio_at(&chunk.samples, chunk.elapsed);
                        }
                    }

                    let fin_res = writer.finalize();
                    match (write_err, fin_res) {
                        (Some(e), _) => Err(e),
                        (None, Err(e)) => Err(e),
                        (None, Ok(())) => Ok(()),
                    }
                })
                .context("Impossible de démarrer le thread encodeur MP4")?;

            let audio_active = match enc_ready_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(has_a)) => {
                    let _ = ready_tx.send(Ok(has_a));
                    has_a
                }
                Ok(Err(e)) => {
                    let msg = format!("{}", e);
                    let _ = ready_tx.send(Err(anyhow::anyhow!("{}", msg)));
                    drop(video_tx);
                    let _ = enc_handle.join();
                    exited_bg.store(true, Ordering::Release);
                    return Err(anyhow::anyhow!("{}", msg));
                }
                Err(_) => {
                    let msg = "Délai d'initialisation de l'encodeur vidéo PC dépassé.";
                    let _ = ready_tx.send(Err(anyhow::anyhow!("{}", msg)));
                    drop(video_tx);
                    let _ = enc_handle.join();
                    exited_bg.store(true, Ordering::Release);
                    anyhow::bail!("{}", msg);
                }
            };

            let recording_start = Instant::now();
            let audio_stop = Arc::new(AtomicBool::new(false));
            let pause_clock = RecordingPauseClock::default();
            let audio_handle = if audio_active {
                #[cfg(windows)]
                let target_pid = {
                    use windows_sys::Win32::Foundation::HWND;
                    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
                    let mut pid = 0u32;
                    unsafe {
                        GetWindowThreadProcessId(target_hwnd as HWND, &mut pid);
                    }
                    pid
                };
                #[cfg(not(windows))]
                let target_pid = 0u32;

                wasapi_audio::spawn_wasapi_loopback_worker_with_pause(
                    target_pid,
                    recording_start,
                    audio_stop.clone(),
                    pause_clock.clone(),
                    move |chunk| {
                        let _ = audio_tx.try_send(chunk);
                    },
                )
                .ok()
            } else {
                drop(audio_tx);
                None
            };

            let mut paused_total = Duration::ZERO;
            let frame_interval = Duration::from_micros(1_000_000 / REC_FPS as u64);
            let mut next_frame_due = recording_start + frame_interval;

            #[cfg(windows)]
            let mut gdi_capture = ReusableGdiCapture::new_with_seed(init_w, init_h, first_bgra);
            #[cfg(not(windows))]
            let _ = first_bgra;

            while !stop_bg.load(Ordering::Acquire) {
                #[cfg(windows)]
                {
                    use windows_sys::Win32::Foundation::HWND;
                    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow};
                    let hwnd_win = target_hwnd as HWND;
                    if unsafe { IsWindow(hwnd_win) } == 0 {
                        break;
                    }
                    if unsafe { IsIconic(hwnd_win) } != 0 {
                        pause_clock.set_paused(true);
                        let pause_t0 = Instant::now();
                        std::thread::sleep(frame_interval);
                        let pause_dt = pause_t0.elapsed();
                        paused_total += pause_dt;
                        pause_clock.add_paused_duration(pause_dt);
                        next_frame_due += pause_dt;
                        continue;
                    }
                }

                let now = Instant::now();
                if now < next_frame_due {
                    std::thread::sleep(next_frame_due - now);
                }
                next_frame_due = (next_frame_due + frame_interval).max(Instant::now());

                if stop_bg.load(Ordering::Acquire) {
                    break;
                }

                #[cfg(windows)]
                {
                    use windows_sys::Win32::Foundation::HWND;
                    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow};
                    let hwnd_win = target_hwnd as HWND;
                    if unsafe { IsWindow(hwnd_win) } == 0 {
                        break;
                    }
                    if unsafe { IsIconic(hwnd_win) } != 0 {
                        pause_clock.set_paused(true);
                        let pause_t0 = Instant::now();
                        std::thread::sleep(frame_interval);
                        let pause_dt = pause_t0.elapsed();
                        paused_total += pause_dt;
                        pause_clock.add_paused_duration(pause_dt);
                        next_frame_due += pause_dt;
                        continue;
                    }
                    pause_clock.set_paused(false);

                    let capture_res = gdi_capture.capture_fixed_bgra(target_hwnd, init_w, init_h);
                    let frame_bytes = match capture_res {
                        Ok(bytes) => bytes,
                        Err(_) => {
                            if unsafe { IsWindow(hwnd_win) } == 0 {
                                break;
                            }
                            gdi_capture.bgra()
                        }
                    };
                    let pts_elapsed = recording_start.elapsed().saturating_sub(paused_total);
                    let mut buf = pool_rx
                        .try_recv()
                        .unwrap_or_else(|_| Vec::with_capacity(frame_byte_len));
                    buf.resize(frame_bytes.len(), 0);
                    buf.copy_from_slice(frame_bytes);
                    match video_tx.try_send(CapturedVideoFrame {
                        bgra: buf,
                        elapsed: pts_elapsed,
                    }) {
                        Ok(()) => {}
                        Err(std::sync::mpsc::TrySendError::Full(dropped)) => {
                            let _ = pool_tx.try_send(dropped.bgra);
                        }
                        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break,
                    }
                }
            }

            let stopped_by_user = stop_bg.load(Ordering::Acquire);
            audio_stop.store(true, Ordering::SeqCst);
            if let Some(ah) = audio_handle {
                let _ = ah.join();
            }
            drop(video_tx);
            let final_res = match enc_handle.join() {
                Ok(r) => r,
                Err(_) => Err(anyhow::anyhow!("Thread encodeur MP4 interrompu.")),
            };
            exited_bg.store(true, Ordering::Release);

            if !stopped_by_user {
                if let Err(ref e) = final_res {
                    eprintln!("[ERROR] Enregistrement PC terminé avec erreur : {}", e);
                }
                if let Some(cb) = on_exit {
                    cb();
                }
            }

            final_res
        })
        .context("Impossible de démarrer le thread d'enregistrement PC")?;

    let has_audio = match ready_rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(has_a)) => has_a,
        Ok(Err(e)) => {
            let _ = join_handle.join();
            return Err(e);
        }
        Err(_) => {
            stop_flag.store(true, Ordering::SeqCst);
            let _ = join_handle.join();
            anyhow::bail!("Délai d'initialisation de l'encodeur vidéo PC dépassé.");
        }
    };

    let started_epoch_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    Ok(ActivePcRecording {
        stop_flag,
        exited_flag,
        join_handle: Some(join_handle),
        file_path: out_str,
        serial,
        started_epoch_ms,
        has_audio,
    })
}
