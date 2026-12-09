use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use dtsync::capture::pc_recorder::{
    compute_monotonic_sample_timing, fit_aspect_rect, ActivePcRecording, InstantReplayBuffer,
    MfMp4Writer, PC_VIDEO_ONLY_NOTICE,
};
use dtsync::capture::CaptureManager;

#[test]
fn m2_fit_aspect_rect_preserves_aspect_on_wider_and_taller_resizes() {
    // 1. Exact match
    assert_eq!(fit_aspect_rect(1920, 1080, 1920, 1080), (0, 0, 1920, 1080));

    // 2. Wider source (21:9 -> 16:9): fits width=1920, letterboxes vertically
    let (x, y, w, h) = fit_aspect_rect(2560, 1080, 1920, 1080);
    assert_eq!(x, 0);
    assert_eq!(w, 1920);
    assert!(h > 800 && h < 820, "Expected ~810px height, got {}", h);
    assert_eq!(y, (1080 - h) / 2);
    let src_ratio = 2560.0 / 1080.0;
    let dst_ratio = w as f64 / h as f64;
    assert!((src_ratio - dst_ratio).abs() < 0.01);

    // 3. Taller source (portrait 9:16 -> 16:9): fits height=1080, pillarboxes horizontally
    let (x2, y2, w2, h2) = fit_aspect_rect(900, 1600, 1920, 1080);
    assert_eq!(y2, 0);
    assert_eq!(h2, 1080);
    assert!(w2 > 600 && w2 < 616, "Expected ~608px width, got {}", w2);
    assert_eq!(x2, (1920 - w2) / 2);
    let src_ratio2 = 900.0 / 1600.0;
    let dst_ratio2 = w2 as f64 / h2 as f64;
    assert!((src_ratio2 - dst_ratio2).abs() < 0.01);

    // 4. Tablet 16:10 (2960x1848) resized into 1280x720
    let (x3, y3, w3, h3) = fit_aspect_rect(2960, 1848, 1280, 720);
    assert_eq!(h3, 720);
    assert_eq!(y3, 0);
    assert!(x3 > 0 && x3 + w3 <= 1280);
    let src_ratio3 = 2960.0 / 1848.0;
    let dst_ratio3 = w3 as f64 / h3 as f64;
    assert!((src_ratio3 - dst_ratio3).abs() < 0.01);

    // 5. Zero/negative defensive guard
    assert_eq!(fit_aspect_rect(0, 100, 640, 480), (0, 0, 640, 480));
    assert_eq!(fit_aspect_rect(100, -5, 640, 480), (0, 0, 640, 480));
}

#[test]
fn m2_wall_clock_monotonic_hns_prevents_speedup() {
    let default_30fps_dur = 10_000_000i64 / 30; // 333_333 HNS (~33.3 ms)

    // Frame 0 at t=0
    let (pts0, dur0) = compute_monotonic_sample_timing(Duration::ZERO, None, default_30fps_dur);
    assert_eq!(pts0, 0);
    assert_eq!(dur0, default_30fps_dur);

    // Frame 1 arrives 100ms later (e.g. 10 FPS slow capture, NOT 33ms):
    // PTS must reflect real 100ms (1_000_000 HNS) and duration must match gap (1_000_000 HNS),
    // preventing the 3x speedup bug that fixed +333_333 increments caused.
    let (pts1, dur1) =
        compute_monotonic_sample_timing(Duration::from_millis(100), Some(pts0), default_30fps_dur);
    assert_eq!(pts1, 1_000_000);
    assert_eq!(dur1, 1_000_000);

    // Duplicate/jitter timestamp (e.g. 100ms again or backwards): must stay strictly monotonic (+10_000 HNS = 1ms)
    let (pts2, dur2) =
        compute_monotonic_sample_timing(Duration::from_millis(100), Some(pts1), default_30fps_dur);
    assert_eq!(pts2, pts1 + 10_000);
    assert_eq!(dur2, default_30fps_dur);

    // Frame 3 at 2.0s elapsed
    let (pts3, dur3) =
        compute_monotonic_sample_timing(Duration::from_secs(2), Some(pts2), default_30fps_dur);
    assert_eq!(pts3, 20_000_000);
    assert_eq!(dur3, 20_000_000 - pts2);
}

#[test]
fn m2_instant_replay_preserves_real_wall_clock_duration() {
    let buf = InstantReplayBuffer::default();
    let w = 160u32;
    let h = 120u32;
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];

    // Push 11 frames spaced 200 ms apart (2.0 seconds total real time at ~5 FPS, instead of 20 FPS).
    // Fixed-FPS timestamping would falsely write a 0.5s video (4x speedup).
    let base = Instant::now();
    for i in 0..11u32 {
        for px in bgra.as_chunks_mut::<4>().0 {
            px[0] = (i * 20) as u8;
            px[1] = 100;
            px[2] = 200u8.saturating_sub((i * 15) as u8);
            px[3] = 255;
        }
        buf.push_bgra_at(w, h, &bgra, base + Duration::from_millis(i as u64 * 200));
    }

    assert_eq!(buf.buffered_seconds(), 2);

    let out_path = std::env::temp_dir().join(format!("dtsync_m2_replay_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&out_path);
    struct CleanFile(std::path::PathBuf);
    impl Drop for CleanFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _clean = CleanFile(out_path.clone());

    let secs = buf
        .save_replay_to_mp4(&out_path)
        .expect("save_replay_to_mp4 must succeed with real wall-clock timestamps");
    assert_eq!(secs, 2, "Replay duration must reflect true 2s wall-clock span, not frame_count/20");

    let bytes = std::fs::read(&out_path).expect("read replay mp4");
    assert!(bytes.len() > 512);
    assert!(bytes.windows(4).any(|w| w == b"ftyp"));
}

#[test]
fn m2_instant_replay_set_enabled_rapid_toggle_stress_test() {
    let buf = InstantReplayBuffer::default();

    // Rapid true -> false -> true toggles serialized without TOCTOU, deadlock, or panic
    for _ in 0..35 {
        buf.set_enabled(true);
        assert!(buf.is_enabled());
        buf.set_enabled(false);
        assert!(!buf.is_enabled());
    }

    // Idempotent enable followed by concurrent toggle stress
    buf.set_enabled(true);
    buf.set_enabled(true);
    assert!(buf.is_enabled());

    let mut threads = Vec::new();
    for i in 0..4 {
        let b = buf.clone();
        threads.push(std::thread::spawn(move || {
            for j in 0..10 {
                b.set_enabled((i + j) % 2 == 0);
            }
        }));
    }
    for t in threads {
        t.join().expect("concurrent set_enabled thread must not panic");
    }

    buf.set_enabled(false);
    assert!(!buf.is_enabled());
    assert_eq!(buf.buffered_seconds(), 0);
}

#[test]
fn m2_finalize_and_error_propagation_returns_err_instead_of_fake_ok() {
    // 1. CaptureManager::stop_recording_result propagates finalize() failure instead of returning fallback Ok(Some(path))
    let mgr = CaptureManager::default();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let exited_flag = Arc::new(AtomicBool::new(false));
    let stop_c = stop_flag.clone();
    let exited_c = exited_flag.clone();
    let handle = std::thread::spawn(move || -> anyhow::Result<()> {
        while !stop_c.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        exited_c.store(true, Ordering::Release);
        anyhow::bail!("SinkWriter::Finalize échoué (0xC00D36B2)")
    });
    let active = ActivePcRecording::from_worker(
        stop_flag,
        exited_flag,
        handle,
        "C:\\temp\\fake_broken.mp4".to_string(),
        "TESTSER".to_string(),
        12345,
    );
    mgr.set_active_pc_recording_for_test(active);
    assert!(mgr.is_recording());

    let res = mgr.stop_recording_result();
    assert!(res.is_err(), "stop_recording_result must propagate finalize() error");
    assert!(!mgr.is_recording(), "pc_recording must be cleared even when finalize() errors");

    // 2. Legacy stop_recording wrapper must return None on error (never fake fallback path)
    let stop_flag2 = Arc::new(AtomicBool::new(false));
    let exited_flag2 = Arc::new(AtomicBool::new(false));
    let stop_c2 = stop_flag2.clone();
    let exited_c2 = exited_flag2.clone();
    let handle2 = std::thread::spawn(move || -> anyhow::Result<()> {
        while !stop_c2.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        exited_c2.store(true, Ordering::Release);
        anyhow::bail!("Finalize failed")
    });
    mgr.set_active_pc_recording_for_test(ActivePcRecording::from_worker(
        stop_flag2,
        exited_flag2,
        handle2,
        "C:\\temp\\fake_broken_2.mp4".to_string(),
        "TESTSER".to_string(),
        12346,
    ));
    assert_eq!(mgr.stop_recording(), None);

    // 3. MfMp4Writer rejects invalid dimensions and wrong frame size
    let bad_path = std::env::temp_dir().join("dtsync_nonexistent_dir_xyz_999").join("out.mp4");
    assert!(MfMp4Writer::new(&bad_path, 320, 180, 30, 1_000_000).is_err());
    assert!(MfMp4Writer::new(&bad_path, 321, 180, 30, 1_000_000).is_err());

    let valid_path = std::env::temp_dir().join(format!("dtsync_m2_err_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&valid_path);
    struct CleanValid(std::path::PathBuf);
    impl Drop for CleanValid {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _clean = CleanValid(valid_path.clone());
    let mut writer = MfMp4Writer::new(&valid_path, 160, 120, 30, 1_000_000)
        .expect("valid MfMp4Writer must initialize");
    assert!(
        writer.write_bgra_frame(&[0u8; 16]).is_err(),
        "write_bgra_frame must return Err on wrong buffer length"
    );
    let _ = writer.finalize();
}

#[cfg(windows)]
#[test]
fn m2_reusable_gdi_capture_handles_invalid_hwnd_and_drops_cleanly() {
    use dtsync::capture::pc_recorder::ReusableGdiCapture;
    let mut cap = ReusableGdiCapture::new();
    assert!(cap.capture_fixed_bgra(0, 320, 180).is_err());
    assert!(cap.capture_scaled_even_bgra(0, 1280).is_err());
}

#[test]
fn m2_video_only_notice_has_no_em_dash() {
    assert!(!PC_VIDEO_ONLY_NOTICE.contains('\u{2014}'));
    assert!(!PC_VIDEO_ONLY_NOTICE.contains('\u{2013}'));
    assert!(PC_VIDEO_ONLY_NOTICE.contains("piste video seule"));
}

#[test]
fn m2_mf_mp4_writer_encodes_h264_and_aac_audio_boxes() {
    let out_path = std::env::temp_dir().join(format!("dtsync_m2_av_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&out_path);
    struct CleanAv(std::path::PathBuf);
    impl Drop for CleanAv {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _clean = CleanAv(out_path.clone());

    let w = 320u32;
    let h = 180u32;
    let mut writer = MfMp4Writer::new_with_audio(&out_path, w, h, 60, 4_000_000, true)
        .expect("MfMp4Writer::new_with_audio(..., true) must succeed on Windows");
    assert!(writer.has_audio_stream());

    let mut frame = vec![0u8; (w as usize) * (h as usize) * 4];
    // 48 kHz stereo 440 Hz sine wave in 20 ms chunks (960 frames = 1920 i16 samples)
    let mut pcm = Vec::with_capacity(960 * 2);
    for i in 0..960usize {
        let s = ((i as f64 * 440.0 * 2.0 * std::f64::consts::PI / 48_000.0).sin() * 8000.0) as i16;
        pcm.push(s);
        pcm.push(s);
    }

    for step in 0..30u64 {
        let t = Duration::from_millis(step * 17);
        for px in frame.as_chunks_mut::<4>().0 {
            px[0] = (step * 7) as u8;
            px[1] = 120;
            px[2] = 200u8.saturating_sub((step * 5) as u8);
            px[3] = 255;
        }
        writer.write_bgra_frame_at(&frame, t).expect("write video frame");
        if step % 2 == 0 {
            writer
                .write_pcm_audio_at(&pcm, Duration::from_millis((step / 2) * 20))
                .expect("write PCM audio chunk");
        }
    }
    writer.finalize().expect("finalize A/V MP4");

    let bytes = std::fs::read(&out_path).expect("read A/V MP4");
    assert!(bytes.len() > 2048, "A/V MP4 too small: {} bytes", bytes.len());
    for box_tag in [b"ftyp", b"moov", b"mdat", b"avc1", b"mp4a"] {
        assert!(
            bytes.windows(4).any(|win| win == box_tag),
            "Encoded A/V MP4 must contain '{}' box",
            std::str::from_utf8(box_tag).unwrap()
        );
    }
}

#[test]
fn m2_instant_replay_av_mux_and_missing_keyframe_err() {
    use dtsync::capture::pc_recorder::normalize_pcm_to_48k_stereo;

    let empty_buf = InstantReplayBuffer::default();
    let missing_path =
        std::env::temp_dir().join(format!("dtsync_m2_empty_replay_{}.mp4", std::process::id()));
    assert!(
        empty_buf.save_replay_to_mp4(&missing_path).is_err(),
        "Empty replay buffer must return Err"
    );

    let buf = InstantReplayBuffer::default();
    let w = 160u32;
    let h = 120u32;
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    let base = Instant::now();
    for i in 0..10u64 {
        for px in bgra.as_chunks_mut::<4>().0 {
            px[0] = (i * 22) as u8;
            px[1] = 90;
            px[2] = 180;
            px[3] = 255;
        }
        let ts = base + Duration::from_millis(i * 50);
        buf.push_bgra_at(w, h, &bgra, ts);
        buf.push_audio_chunk_at(vec![1200i16; 960 * 2], ts);
    }

    let out_path =
        std::env::temp_dir().join(format!("dtsync_m2_replay_av_{}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&out_path);
    struct CleanReplay(std::path::PathBuf);
    impl Drop for CleanReplay {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _clean = CleanReplay(out_path.clone());

    let secs = buf
        .save_replay_to_mp4(&out_path)
        .expect("save_replay_to_mp4 with A/V chunks must succeed");
    assert!(secs >= 1);
    let bytes = std::fs::read(&out_path).expect("read replay A/V mp4");
    for box_tag in [b"ftyp", b"moov", b"mdat", b"avc1", b"mp4a"] {
        assert!(
            bytes.windows(4).any(|win| win == box_tag),
            "Replay A/V MP4 must contain '{}' box",
            std::str::from_utf8(box_tag).unwrap()
        );
    }

    // Verify float32 -> 48kHz stereo i16 conversion helper
    let f32_samples: Vec<u8> = [0.5f32, -0.5f32, 0.25f32, -0.25f32]
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let conv = normalize_pcm_to_48k_stereo(&f32_samples, 48_000, 2, 32, true);
    assert_eq!(conv.len(), 4);
    assert!(conv[0] > 15_000 && conv[1] < -15_000);
}

#[test]
fn m2_wasapi_silence_scheduler_eliminates_windows_timer_drift_and_pause_clock_syncs_av() {
    use dtsync::capture::pc_recorder::wasapi_audio::{
        collect_silence_deadlines, RecordingPauseClock, AUDIO_SILENCE_STEP,
    };

    let base = Instant::now();
    let mut next_deadline = base + AUDIO_SILENCE_STEP;

    // Simulate ~15.625 ms Windows timer wakeups: 15.6 ms -> 31.25 ms -> 46.875 ms -> 62.5 ms
    assert!(collect_silence_deadlines(base + Duration::from_micros(15_625), &mut next_deadline, 8).is_empty());

    let d1 = collect_silence_deadlines(base + Duration::from_micros(31_250), &mut next_deadline, 8);
    assert_eq!(d1, vec![base + Duration::from_millis(20)]);

    let d2 = collect_silence_deadlines(base + Duration::from_micros(46_875), &mut next_deadline, 8);
    assert_eq!(d2, vec![base + Duration::from_millis(40)]);

    let d3 = collect_silence_deadlines(base + Duration::from_micros(62_500), &mut next_deadline, 8);
    assert_eq!(d3, vec![base + Duration::from_millis(60)]);

    // Catch-up cap prevents unbounded bursts after long stalls
    let d_stall = collect_silence_deadlines(base + Duration::from_millis(500), &mut next_deadline, 8);
    assert_eq!(d_stall.len(), 8);
    assert!(next_deadline > base + Duration::from_millis(500));

    // Pause clock keeps video & audio PTS aligned across minimize/restore
    let pause_clock = RecordingPauseClock::default();
    assert!(!pause_clock.is_paused());
    pause_clock.set_paused(true);
    assert!(pause_clock.is_paused());
    pause_clock.add_paused_duration(Duration::from_secs(5));
    pause_clock.set_paused(false);
    assert!(!pause_clock.is_paused());
    assert_eq!(pause_clock.paused_total(), Duration::from_secs(5));

    let post_restore_wall = Duration::from_millis(7500);
    let audio_pts = post_restore_wall.saturating_sub(pause_clock.paused_total());
    assert_eq!(audio_pts, Duration::from_millis(2500));
}
