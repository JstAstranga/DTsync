use anyhow::Result;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[cfg(windows)]
use super::gdi::ReusableGdiCapture;
use super::mf_writer::MfMp4Writer;
use super::wasapi_audio;
use super::{PC_AV_NOTICE, PC_VIDEO_ONLY_NOTICE};

pub const REPLAY_FPS: u32 = 20;
pub const REPLAY_SECONDS: usize = 30;
pub const REPLAY_MAX_FRAMES: usize = (REPLAY_FPS as usize) * REPLAY_SECONDS; // 600 frames
pub const REPLAY_KEYFRAME_INTERVAL: usize = (REPLAY_FPS as usize) * 2; // keyframe every 2s
pub const REPLAY_MAX_BYTES: usize = 64 * 1024 * 1024; // 64 MB hard RAM cap
pub const MAX_REPLAY_AUDIO_BYTES: usize = 8 * 1024 * 1024; // 8 MB RAM cap (~30s 48kHz stereo PCM)

/// Converts top-down BGRA32 into compact RGB565 (2 bytes/pixel, little-endian) for ring buffering.
pub fn bgra_to_rgb565(bgra: &[u8]) -> Vec<u8> {
    let px_count = bgra.len() / 4;
    let mut out = Vec::with_capacity(px_count * 2);
    for chunk in bgra.as_chunks::<4>().0 {
        let b = chunk[0] as u16;
        let g = chunk[1] as u16;
        let r = chunk[2] as u16;
        let v: u16 = ((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3);
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Converts compact RGB565 (little-endian) back to top-down BGRA32 for Media Foundation encoding.
pub fn rgb565_to_bgra(rgb565: &[u8], out_bgra: &mut Vec<u8>) {
    out_bgra.clear();
    out_bgra.reserve(rgb565.len() * 2);
    for chunk in rgb565.as_chunks::<2>().0 {
        let v = u16::from_le_bytes([chunk[0], chunk[1]]);
        let r = ((v >> 8) & 0xF8) as u8;
        let g = ((v >> 3) & 0xFC) as u8;
        let b = ((v << 3) & 0xF8) as u8;
        out_bgra.push(b | (b >> 5));
        out_bgra.push(g | (g >> 6));
        out_bgra.push(r | (r >> 5));
        out_bgra.push(255);
    }
}

fn compress_bytes_fast(raw: &[u8]) -> Vec<u8> {
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;
    let mut enc = DeflateEncoder::new(Vec::with_capacity(raw.len() / 6), Compression::fast());
    let _ = enc.write_all(raw);
    enc.finish().unwrap_or_default()
}

fn decompress_bytes(compressed: &[u8], expected_len: usize) -> Option<Vec<u8>> {
    use flate2::read::DeflateDecoder;
    use std::io::Read;
    let mut dec = DeflateDecoder::new(compressed);
    let mut out = Vec::with_capacity(expected_len);
    dec.read_to_end(&mut out).ok()?;
    if out.len() != expected_len {
        return None;
    }
    Some(out)
}

#[derive(Clone)]
struct BufferedReplayFrame {
    width: u32,
    height: u32,
    is_keyframe: bool,
    captured_at: Instant,
    compressed_rgb565: Vec<u8>,
}

#[derive(Clone)]
struct AudioReplayChunk {
    captured_at: Instant,
    samples: Vec<i16>,
}

struct ReplayEncoderState {
    last_rgb565: Vec<u8>,
    last_dims: (u32, u32),
    since_keyframe: usize,
}

impl ReplayEncoderState {
    fn new() -> Self {
        Self {
            last_rgb565: Vec::new(),
            last_dims: (0, 0),
            since_keyframe: REPLAY_KEYFRAME_INTERVAL,
        }
    }

    fn reset(&mut self) {
        self.last_rgb565.clear();
        self.last_dims = (0, 0);
        self.since_keyframe = REPLAY_KEYFRAME_INTERVAL;
    }

    /// Prepares the raw payload to deflate (either full RGB565 keyframe or XOR delta),
    /// returning `(dims_changed, is_keyframe, raw_bytes_to_compress)`.
    fn prepare_raw_payload(
        &mut self,
        width: u32,
        height: u32,
        rgb565: Vec<u8>,
    ) -> (bool, bool, Vec<u8>) {
        let dims_changed = self.last_dims != (width, height);
        if dims_changed {
            self.reset();
        }
        let is_keyframe = dims_changed
            || self.last_rgb565.len() != rgb565.len()
            || self.since_keyframe >= REPLAY_KEYFRAME_INTERVAL;

        let raw_to_compress = if is_keyframe {
            self.since_keyframe = 1;
            rgb565.clone()
        } else {
            self.since_keyframe += 1;
            let mut delta = vec![0u8; rgb565.len()];
            for ((d, &cur), &prev) in delta
                .iter_mut()
                .zip(rgb565.iter())
                .zip(self.last_rgb565.iter())
            {
                *d = cur ^ prev;
            }
            delta
        };

        self.last_rgb565 = rgb565;
        self.last_dims = (width, height);
        (dims_changed, is_keyframe, raw_to_compress)
    }
}

struct ReplayRingState {
    frames: VecDeque<BufferedReplayFrame>,
    total_bytes: usize,
    audio_chunks: VecDeque<AudioReplayChunk>,
    audio_bytes: usize,
}

impl ReplayRingState {
    fn new() -> Self {
        Self {
            frames: VecDeque::new(),
            total_bytes: 0,
            audio_chunks: VecDeque::new(),
            audio_bytes: 0,
        }
    }

    fn clear(&mut self) {
        self.frames.clear();
        self.frames.shrink_to_fit();
        self.total_bytes = 0;
        self.audio_chunks.clear();
        self.audio_chunks.shrink_to_fit();
        self.audio_bytes = 0;
    }

    fn clear_audio(&mut self) {
        self.audio_chunks.clear();
        self.audio_bytes = 0;
    }

    fn trim_audio_before_front(&mut self) {
        if let Some(front_ts) = self.frames.front().map(|f| f.captured_at) {
            while let Some(a_front) = self.audio_chunks.front() {
                if a_front.captured_at >= front_ts {
                    break;
                }
                if let Some(removed) = self.audio_chunks.pop_front() {
                    self.audio_bytes = self
                        .audio_bytes
                        .saturating_sub(removed.samples.len() * std::mem::size_of::<i16>());
                }
            }
        }
    }

    fn push_compressed(&mut self, dims_changed: bool, frame: BufferedReplayFrame) {
        if dims_changed {
            self.clear();
        }
        self.total_bytes += frame.compressed_rgb565.len();
        self.frames.push_back(frame);

        // Evict oldest GOP chunks while over frame or byte budget so front always starts on a keyframe
        while self.frames.len() > REPLAY_MAX_FRAMES || self.total_bytes > REPLAY_MAX_BYTES {
            if let Some(removed) = self.frames.pop_front() {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(removed.compressed_rgb565.len());
            } else {
                break;
            }
            while let Some(front) = self.frames.front() {
                if front.is_keyframe {
                    break;
                }
                if let Some(removed) = self.frames.pop_front() {
                    self.total_bytes = self
                        .total_bytes
                        .saturating_sub(removed.compressed_rgb565.len());
                }
            }
        }
        self.trim_audio_before_front();
    }

    fn push_audio(&mut self, chunk: AudioReplayChunk) {
        let byte_len = chunk.samples.len() * std::mem::size_of::<i16>();
        self.audio_bytes += byte_len;
        self.audio_chunks.push_back(chunk);
        while self.audio_bytes > MAX_REPLAY_AUDIO_BYTES {
            if let Some(removed) = self.audio_chunks.pop_front() {
                self.audio_bytes = self
                    .audio_bytes
                    .saturating_sub(removed.samples.len() * std::mem::size_of::<i16>());
            } else {
                break;
            }
        }
        self.trim_audio_before_front();
    }

    fn snapshot(&self) -> (Vec<BufferedReplayFrame>, Vec<AudioReplayChunk>) {
        (
            self.frames.iter().cloned().collect(),
            self.audio_chunks.iter().cloned().collect(),
        )
    }
}

/// Manages the opt-in 30-second Instant Replay PC ring buffer (0% tablet load, <= 64 MB RAM + <= 8 MB audio).
#[derive(Clone)]
pub struct InstantReplayBuffer {
    enabled: Arc<AtomicBool>,
    audio_enabled: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    worker_handle: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    stop_cv: Arc<(Mutex<bool>, Condvar)>,
    encoder: Arc<Mutex<ReplayEncoderState>>,
    ring: Arc<Mutex<ReplayRingState>>,
}

impl Default for InstantReplayBuffer {
    fn default() -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(false)),
            audio_enabled: Arc::new(AtomicBool::new(false)),
            generation: Arc::new(AtomicU64::new(0)),
            worker_handle: Arc::new(Mutex::new(None)),
            stop_cv: Arc::new((Mutex::new(false), Condvar::new())),
            encoder: Arc::new(Mutex::new(ReplayEncoderState::new())),
            ring: Arc::new(Mutex::new(ReplayRingState::new())),
        }
    }
}

impl InstantReplayBuffer {
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    pub fn is_audio_enabled(&self) -> bool {
        self.audio_enabled.load(Ordering::Acquire)
    }

    pub fn set_audio_enabled(&self, enabled: bool) {
        self.audio_enabled.store(enabled, Ordering::Release);
        if !enabled && let Ok(mut g) = self.ring.lock() {
            g.clear_audio();
        }
    }

    pub fn buffered_seconds(&self) -> u32 {
        let Ok(g) = self.ring.lock() else {
            return 0;
        };
        match (g.frames.front(), g.frames.back()) {
            (Some(first), Some(last)) if g.frames.len() >= 2 => {
                let dt = last.captured_at.saturating_duration_since(first.captured_at);
                if dt.as_millis() >= 500 {
                    dt.as_secs_f64().round() as u32
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    /// Converts and compresses a frame outside `self.ring.lock()`, acquiring `self.ring` solely for O(1) push.
    pub fn push_bgra_at(&self, width: u32, height: u32, bgra: &[u8], captured_at: Instant) {
        if width < 2 || height < 2 || bgra.len() != (width as usize) * (height as usize) * 4 {
            return;
        }
        let rgb565 = bgra_to_rgb565(bgra);
        let (dims_changed, is_keyframe, raw_to_compress) = {
            let mut enc = self.encoder.lock().unwrap_or_else(|p| p.into_inner());
            enc.prepare_raw_payload(width, height, rgb565)
        };
        let compressed = compress_bytes_fast(&raw_to_compress);
        if let Ok(mut guard) = self.ring.lock() {
            guard.push_compressed(
                dims_changed,
                BufferedReplayFrame {
                    width,
                    height,
                    is_keyframe,
                    captured_at,
                    compressed_rgb565: compressed,
                },
            );
        }
    }

    /// Appends a 48 kHz stereo `i16` PCM chunk stamped at `captured_at` to the replay audio ring.
    pub fn push_audio_chunk_at(&self, samples: Vec<i16>, captured_at: Instant) {
        if samples.is_empty() || !samples.len().is_multiple_of(2) {
            return;
        }
        if let Ok(mut guard) = self.ring.lock() {
            guard.push_audio(AudioReplayChunk {
                captured_at,
                samples,
            });
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut worker_guard = self.worker_handle.lock().unwrap_or_else(|p| p.into_inner());

        if !enabled {
            self.generation.fetch_add(1, Ordering::AcqRel);
            self.enabled.store(false, Ordering::SeqCst);
            {
                let mut stop_flag = self.stop_cv.0.lock().unwrap_or_else(|p| p.into_inner());
                *stop_flag = true;
                self.stop_cv.1.notify_all();
            }
            if let Some(handle) = worker_guard.take() {
                let _ = handle.join();
            }
            if let Ok(mut enc) = self.encoder.lock() {
                enc.reset();
            }
            if let Ok(mut g) = self.ring.lock() {
                g.clear();
            }
            return;
        }

        if self.enabled.load(Ordering::Acquire)
            && worker_guard.as_ref().is_some_and(|h| !h.is_finished())
        {
            return;
        }

        if let Some(old_handle) = worker_guard.take() {
            self.generation.fetch_add(1, Ordering::AcqRel);
            self.enabled.store(false, Ordering::SeqCst);
            {
                let mut stop_flag = self.stop_cv.0.lock().unwrap_or_else(|p| p.into_inner());
                *stop_flag = true;
                self.stop_cv.1.notify_all();
            }
            let _ = old_handle.join();
        }

        {
            let mut stop_flag = self.stop_cv.0.lock().unwrap_or_else(|p| p.into_inner());
            *stop_flag = false;
        }
        let my_gen = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.enabled.store(true, Ordering::SeqCst);

        let self_c = self.clone();
        let res = std::thread::Builder::new()
            .name("dtsync-instant-replay".to_string())
            .spawn(move || {
                let frame_interval = Duration::from_millis(1000 / REPLAY_FPS as u64);
                #[cfg(windows)]
                let mut gdi_capture = ReusableGdiCapture::new();
                #[cfg(windows)]
                let mut active_audio_worker: Option<(u32, Arc<AtomicBool>, std::thread::JoinHandle<()>)> =
                    None;

                while self_c.enabled.load(Ordering::Acquire)
                    && self_c.generation.load(Ordering::Acquire) == my_gen
                {
                    let tick_start = Instant::now();
                    #[cfg(windows)]
                    {
                        let want_audio = self_c.audio_enabled.load(Ordering::Acquire);
                        let cap_target = crate::window::focus::find_window_for_capture(None);
                        if let Some((hwnd, _)) = cap_target {
                            if want_audio {
                                use windows_sys::Win32::Foundation::HWND;
                                use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
                                let mut pid = 0u32;
                                unsafe {
                                    GetWindowThreadProcessId(hwnd as HWND, &mut pid);
                                }
                                let need_restart = active_audio_worker
                                    .as_ref()
                                    .is_none_or(|(p, _, h)| *p != pid || h.is_finished());
                                if need_restart && pid != 0 {
                                    if let Some((_, old_stop, old_h)) = active_audio_worker.take() {
                                        old_stop.store(true, Ordering::SeqCst);
                                        let _ = old_h.join();
                                    }
                                    let a_stop = Arc::new(AtomicBool::new(false));
                                    let replay_for_audio = self_c.clone();
                                    if let Ok(h) = wasapi_audio::spawn_wasapi_loopback_worker(
                                        pid,
                                        Instant::now(),
                                        a_stop.clone(),
                                        move |chunk| {
                                            if replay_for_audio.is_audio_enabled()
                                                && replay_for_audio.is_enabled()
                                            {
                                                replay_for_audio.push_audio_chunk_at(
                                                    chunk.samples,
                                                    chunk.captured_at,
                                                );
                                            }
                                        },
                                    ) {
                                        active_audio_worker = Some((pid, a_stop, h));
                                    }
                                }
                            } else if let Some((_, old_stop, old_h)) = active_audio_worker.take() {
                                old_stop.store(true, Ordering::SeqCst);
                                let _ = old_h.join();
                            }

                            if let Ok((w, h, bgra)) = gdi_capture.capture_scaled_even_bgra(hwnd, 1280) {
                                self_c.push_bgra_at(w, h, bgra, Instant::now());
                            }
                        } else if let Some((_, old_stop, old_h)) = active_audio_worker.take() {
                            old_stop.store(true, Ordering::SeqCst);
                            let _ = old_h.join();
                        }
                    }

                    let elapsed = tick_start.elapsed();
                    if elapsed < frame_interval {
                        let remaining = frame_interval - elapsed;
                        let guard = self_c.stop_cv.0.lock().unwrap_or_else(|p| p.into_inner());
                        if !*guard
                            && self_c.enabled.load(Ordering::Acquire)
                            && self_c.generation.load(Ordering::Acquire) == my_gen
                        {
                            let (g, _) = self_c
                                .stop_cv
                                .1
                                .wait_timeout(guard, remaining)
                                .unwrap_or_else(|p| p.into_inner());
                            if *g {
                                break;
                            }
                        } else if *guard {
                            break;
                        }
                    }
                }

                #[cfg(windows)]
                if let Some((_, old_stop, old_h)) = active_audio_worker.take() {
                    old_stop.store(true, Ordering::SeqCst);
                    let _ = old_h.join();
                }
            });

        match res {
            Ok(handle) => {
                *worker_guard = Some(handle);
            }
            Err(_) => {
                self.enabled.store(false, Ordering::Release);
            }
        }
    }

    /// Flushes the buffered last ~30s of frames (and optional AAC audio) into an `.mp4` file.
    pub fn save_replay_to_mp4(&self, out_path: &Path) -> Result<u32> {
        let (snapshot, audio_snapshot) = {
            let guard = self.ring.lock().unwrap_or_else(|p| p.into_inner());
            guard.snapshot()
        };
        if snapshot.is_empty() {
            anyhow::bail!(
                "Aucune image dans le tampon Instant Replay (activez-le puis ouvrez une fenêtre de jeu)."
            );
        }
        let first_kf_idx = snapshot.iter().position(|f| f.is_keyframe).ok_or_else(|| {
            anyhow::anyhow!(
                "Aucune image cle disponible dans le tampon Replay, reessayez dans 2 secondes."
            )
        })?;
        let usable = &snapshot[first_kf_idx..];
        let width = usable[0].width;
        let height = usable[0].height;
        let expected_rgb565_len = (width as usize) * (height as usize) * 2;
        let replay_start = usable[0].captured_at;

        let usable_audio: Vec<AudioReplayChunk> = audio_snapshot
            .into_iter()
            .filter(|c| c.captured_at >= replay_start)
            .collect();
        let want_audio = !usable_audio.is_empty();

        let mut writer = match MfMp4Writer::new_with_audio(
            out_path,
            width,
            height,
            REPLAY_FPS,
            6_000_000,
            want_audio,
        ) {
            Ok(w) => w,
            Err(e) if want_audio => {
                eprintln!(
                    "[WARN] Audio AAC indisponible pour Replay ({}), ecriture video seule.",
                    e
                );
                MfMp4Writer::new_with_audio(out_path, width, height, REPLAY_FPS, 6_000_000, false)?
            }
            Err(e) => return Err(e),
        };
        if writer.has_audio_stream() {
            eprintln!("{}", PC_AV_NOTICE);
        } else {
            eprintln!("{}", PC_VIDEO_ONLY_NOTICE);
        }

        let mut prev_rgb565 = vec![0u8; expected_rgb565_len];
        let mut bgra_scratch = Vec::with_capacity((width as usize) * (height as usize) * 4);
        let mut written_frames = 0u32;
        let mut last_elapsed = Duration::ZERO;
        let mut audio_idx = 0usize;

        for frame in usable {
            if frame.width != width || frame.height != height {
                continue;
            }
            let Some(mut raw) = decompress_bytes(&frame.compressed_rgb565, expected_rgb565_len)
            else {
                continue;
            };
            if !frame.is_keyframe {
                for (cur, &prev) in raw.iter_mut().zip(prev_rgb565.iter()) {
                    *cur ^= prev;
                }
            }
            prev_rgb565.copy_from_slice(&raw);
            rgb565_to_bgra(&raw, &mut bgra_scratch);
            let elapsed = frame.captured_at.saturating_duration_since(replay_start);

            if writer.has_audio_stream() {
                while audio_idx < usable_audio.len()
                    && usable_audio[audio_idx].captured_at <= frame.captured_at
                {
                    let a_elapsed = usable_audio[audio_idx]
                        .captured_at
                        .saturating_duration_since(replay_start);
                    let _ = writer
                        .write_pcm_audio_at(&usable_audio[audio_idx].samples, a_elapsed);
                    audio_idx += 1;
                }
            }

            last_elapsed = elapsed;
            writer.write_bgra_frame_at(&bgra_scratch, elapsed)?;
            written_frames += 1;
        }

        if writer.has_audio_stream() {
            while audio_idx < usable_audio.len() {
                let a_elapsed = usable_audio[audio_idx]
                    .captured_at
                    .saturating_duration_since(replay_start);
                let _ = writer.write_pcm_audio_at(&usable_audio[audio_idx].samples, a_elapsed);
                audio_idx += 1;
            }
        }

        writer.finalize()?;
        let secs = if written_frames > 0 {
            (last_elapsed.as_secs_f64().round() as u32).max(1)
        } else {
            0
        };
        Ok(secs)
    }
}
