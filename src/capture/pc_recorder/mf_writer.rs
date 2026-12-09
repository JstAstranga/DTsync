use anyhow::{Context, Result};
use std::path::Path;
use std::time::{Duration, Instant};

/// Computes strictly monotonic Media Foundation sample `(pts_hns, duration_hns)` in 100ns units
/// from real wall-clock `elapsed` duration so output MP4s always play at 1.0x real-time speed.
pub fn compute_monotonic_sample_timing(
    elapsed: Duration,
    last_pts_hns: Option<i64>,
    default_frame_duration_hns: i64,
) -> (i64, i64) {
    const MIN_STEP_HNS: i64 = 10_000; // 1 ms strict monotonicity floor
    let floor_dur = default_frame_duration_hns.max(MIN_STEP_HNS);
    let raw_hns = i64::try_from(elapsed.as_nanos() / 100).unwrap_or(i64::MAX);
    match last_pts_hns {
        None => (raw_hns.max(0), floor_dur),
        Some(prev) => {
            let pts_hns = raw_hns.max(prev.saturating_add(MIN_STEP_HNS));
            let dur_hns = (pts_hns.saturating_sub(prev)).max(floor_dur);
            (pts_hns, dur_hns)
        }
    }
}

// ============================================================================
// Pure Windows Media Foundation Hardware-Accelerated H.264 + AAC MP4 Writer
// Dynamically loads `mfplat.dll` & `mfreadwrite.dll` once per process (OnceLock)
// ============================================================================

#[cfg(windows)]
pub struct MfMp4Writer {
    api: &'static MfApi,
    sink_writer: MfComPtr,
    video_stream_index: u32,
    audio_stream_index: Option<u32>,
    width: u32,
    height: u32,
    frame_duration_hns: i64,
    recording_start: Instant,
    last_video_pts_hns: Option<i64>,
    last_audio_pts_hns: Option<i64>,
    finalized: bool,
    co_inited: bool,
}

#[cfg(windows)]
struct MfComPtr(*mut core::ffi::c_void);

#[cfg(windows)]
impl MfComPtr {
    #[inline]
    unsafe fn vtable_entry(&self, idx: usize) -> *const core::ffi::c_void {
        unsafe {
            let vtbl = *(self.0 as *const *const *const core::ffi::c_void);
            *vtbl.add(idx)
        }
    }
}

#[cfg(windows)]
impl Drop for MfComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            type ReleaseFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;
            unsafe {
                let f: ReleaseFn = std::mem::transmute(self.vtable_entry(2));
                f(self.0);
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

#[cfg(windows)]
struct MfApi {
    _mfplat: usize,
    _mfreadwrite: usize,
    mf_startup: unsafe extern "system" fn(u32, u32) -> i32,
    mf_shutdown: unsafe extern "system" fn() -> i32,
    mf_create_attributes: unsafe extern "system" fn(*mut *mut core::ffi::c_void, u32) -> i32,
    mf_create_media_type: unsafe extern "system" fn(*mut *mut core::ffi::c_void) -> i32,
    mf_create_sample: unsafe extern "system" fn(*mut *mut core::ffi::c_void) -> i32,
    mf_create_memory_buffer: unsafe extern "system" fn(u32, *mut *mut core::ffi::c_void) -> i32,
    mf_create_sink_writer_from_url: unsafe extern "system" fn(
        *const u16,
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> i32,
}

#[cfg(windows)]
// SAFETY: MfApi holds immutable function pointers and process-wide DLL handles cached once in OnceLock.
unsafe impl Send for MfApi {}
#[cfg(windows)]
unsafe impl Sync for MfApi {}

#[cfg(windows)]
static MF_API: std::sync::OnceLock<std::result::Result<MfApi, String>> = std::sync::OnceLock::new();

#[cfg(windows)]
impl MfApi {
    fn get() -> Result<&'static Self> {
        let cached = MF_API.get_or_init(|| Self::load_uncached().map_err(|e| format!("{}", e)));
        match cached {
            Ok(api) => Ok(api),
            Err(msg) => anyhow::bail!("{}", msg),
        }
    }

    fn load_uncached() -> Result<Self> {
        use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        struct DllGuard(HMODULE);
        impl Drop for DllGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe {
                        let _ = FreeLibrary(self.0);
                    }
                }
            }
        }

        let mfplat_w: Vec<u16> = "mfplat.dll\0".encode_utf16().collect();
        let mfrw_w: Vec<u16> = "mfreadwrite.dll\0".encode_utf16().collect();
        unsafe {
            let mut mfplat = DllGuard(LoadLibraryW(mfplat_w.as_ptr()));
            let mut mfreadwrite = DllGuard(LoadLibraryW(mfrw_w.as_ptr()));
            if mfplat.0.is_null() || mfreadwrite.0.is_null() {
                anyhow::bail!("Media Foundation indisponible (mfplat.dll / mfreadwrite.dll).");
            }
            let p_startup = GetProcAddress(mfplat.0, c"MFStartup".as_ptr() as *const u8)
                .context("MFStartup introuvable")?;
            let p_shutdown = GetProcAddress(mfplat.0, c"MFShutdown".as_ptr() as *const u8)
                .context("MFShutdown introuvable")?;
            let p_attrs = GetProcAddress(mfplat.0, c"MFCreateAttributes".as_ptr() as *const u8)
                .context("MFCreateAttributes introuvable")?;
            let p_mt = GetProcAddress(mfplat.0, c"MFCreateMediaType".as_ptr() as *const u8)
                .context("MFCreateMediaType introuvable")?;
            let p_sample = GetProcAddress(mfplat.0, c"MFCreateSample".as_ptr() as *const u8)
                .context("MFCreateSample introuvable")?;
            let p_buf = GetProcAddress(mfplat.0, c"MFCreateMemoryBuffer".as_ptr() as *const u8)
                .context("MFCreateMemoryBuffer introuvable")?;
            let p_sw = GetProcAddress(
                mfreadwrite.0,
                c"MFCreateSinkWriterFromURL".as_ptr() as *const u8,
            )
            .context("MFCreateSinkWriterFromURL introuvable")?;

            let plat_handle = mfplat.0 as usize;
            let rw_handle = mfreadwrite.0 as usize;
            mfplat.0 = std::ptr::null_mut();
            mfreadwrite.0 = std::ptr::null_mut();

            Ok(Self {
                _mfplat: plat_handle,
                _mfreadwrite: rw_handle,
                mf_startup: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(u32, u32) -> i32,
                >(p_startup),
                mf_shutdown: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn() -> i32,
                >(p_shutdown),
                mf_create_attributes: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(*mut *mut std::ffi::c_void, u32) -> i32,
                >(p_attrs),
                mf_create_media_type: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(*mut *mut std::ffi::c_void) -> i32,
                >(p_mt),
                mf_create_sample: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(*mut *mut std::ffi::c_void) -> i32,
                >(p_sample),
                mf_create_memory_buffer: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(u32, *mut *mut std::ffi::c_void) -> i32,
                >(p_buf),
                mf_create_sink_writer_from_url: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(
                        *const u16,
                        *mut std::ffi::c_void,
                        *mut std::ffi::c_void,
                        *mut *mut std::ffi::c_void,
                    ) -> i32,
                >(p_sw),
            })
        }
    }
}

#[cfg(windows)]
impl MfMp4Writer {
    pub fn new(out_path: &Path, width: u32, height: u32, fps: u32, bitrate_bps: u32) -> Result<Self> {
        Self::new_with_audio(out_path, width, height, fps, bitrate_bps, false)
    }

    pub fn new_with_audio(
        out_path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        bitrate_bps: u32,
        enable_audio: bool,
    ) -> Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::core::GUID;
        use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

        // Exact Microsoft Windows SDK GUIDs (mfapi.h & mfreadwrite.h)
        const MF_MEDIA_TYPE_VIDEO: GUID = GUID {
            data1: 0x7364_6976, data2: 0x0000, data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        };
        const MF_MEDIA_TYPE_AUDIO: GUID = GUID {
            data1: 0x7364_7561, data2: 0x0000, data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        };
        const MF_VIDEO_FORMAT_H264: GUID = GUID {
            data1: 0x3436_3248, data2: 0x0000, data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        };
        const MF_VIDEO_FORMAT_RGB32: GUID = GUID {
            data1: 22, data2: 0x0000, data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        };
        const MF_AUDIO_FORMAT_PCM: GUID = GUID {
            data1: 0x0000_0001, data2: 0x0000, data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        };
        const MF_AUDIO_FORMAT_AAC: GUID = GUID {
            data1: 0x0000_1610, data2: 0x0000, data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        };
        const MF_MT_MAJOR_TYPE: GUID = GUID {
            data1: 0x48eb_a18e, data2: 0xf8c9, data3: 0x4687,
            data4: [0xbf, 0x11, 0x0a, 0x74, 0xc9, 0xf9, 0x6a, 0x8f],
        };
        const MF_MT_SUBTYPE: GUID = GUID {
            data1: 0xf7e3_4c9a, data2: 0x42e8, data3: 0x4714,
            data4: [0xb7, 0x4b, 0xcb, 0x29, 0xd7, 0x2c, 0x35, 0xe5],
        };
        const MF_MT_FRAME_SIZE: GUID = GUID {
            data1: 0x1652_c33d, data2: 0xd6b2, data3: 0x4012,
            data4: [0xb8, 0x34, 0x72, 0x03, 0x08, 0x49, 0xa3, 0x7d],
        };
        const MF_MT_FRAME_RATE: GUID = GUID {
            data1: 0xc459_a2e8, data2: 0x3d2c, data3: 0x4e44,
            data4: [0xb1, 0x32, 0xfe, 0xe5, 0x15, 0x6c, 0x7b, 0xb0],
        };
        const MF_MT_PIXEL_ASPECT_RATIO: GUID = GUID {
            data1: 0xc637_6a1e, data2: 0x8d0a, data3: 0x4027,
            data4: [0xbe, 0x45, 0x6d, 0x9a, 0x0a, 0xd3, 0x9b, 0xb6],
        };
        const MF_MT_INTERLACE_MODE: GUID = GUID {
            data1: 0xe272_4bb8, data2: 0xe676, data3: 0x4806,
            data4: [0xb4, 0xb2, 0xa8, 0xd6, 0xef, 0xb4, 0x4c, 0xcd],
        };
        const MF_MT_AVG_BITRATE: GUID = GUID {
            data1: 0x2033_2624, data2: 0xfb0d, data3: 0x4d9e,
            data4: [0xbd, 0x0d, 0xcb, 0xf6, 0x78, 0x6c, 0x10, 0x2e],
        };
        const MF_MT_DEFAULT_STRIDE: GUID = GUID {
            data1: 0x644b_4e48, data2: 0x1e02, data3: 0x4516,
            data4: [0xb0, 0xeb, 0xc0, 0x1c, 0xa9, 0xd4, 0x9a, 0xc6],
        };
        const MF_MT_AUDIO_NUM_CHANNELS: GUID = GUID {
            data1: 0x37e4_8bf5, data2: 0x645e, data3: 0x4c5b,
            data4: [0x89, 0xde, 0xad, 0xa9, 0xe2, 0x9b, 0x69, 0x6a],
        };
        const MF_MT_AUDIO_SAMPLES_PER_SECOND: GUID = GUID {
            data1: 0x5fae_eae7, data2: 0x0290, data3: 0x4c31,
            data4: [0x9e, 0x8a, 0xc5, 0x34, 0xf6, 0x8d, 0x9d, 0xba],
        };
        const MF_MT_AUDIO_AVG_BYTES_PER_SECOND: GUID = GUID {
            data1: 0x1aab_75c8, data2: 0xcfef, data3: 0x451c,
            data4: [0xab, 0x95, 0xac, 0x03, 0x4b, 0x8e, 0x17, 0x31],
        };
        const MF_MT_AUDIO_BLOCK_ALIGNMENT: GUID = GUID {
            data1: 0x322d_e230, data2: 0x9eeb, data3: 0x43bd,
            data4: [0xab, 0x7a, 0xff, 0x41, 0x22, 0x51, 0x54, 0x1d],
        };
        const MF_MT_AUDIO_BITS_PER_SAMPLE: GUID = GUID {
            data1: 0xf2de_b57f, data2: 0x40fa, data3: 0x4764,
            data4: [0xaa, 0x33, 0xed, 0x4f, 0x2d, 0x1f, 0xf6, 0x69],
        };
        const MF_MT_AAC_PAYLOAD_TYPE: GUID = GUID {
            data1: 0xbfba_be79, data2: 0x7434, data3: 0x4d1c,
            data4: [0x94, 0xf0, 0x72, 0xa3, 0xb9, 0xe1, 0x71, 0x88],
        };
        const MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION: GUID = GUID {
            data1: 0x7632_f0e6, data2: 0x95ff, data3: 0x4361,
            data4: [0xaf, 0x16, 0x78, 0x77, 0xd2, 0x5f, 0xf3, 0xeb],
        };
        const MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS: GUID = GUID {
            data1: 0xa634_a91c, data2: 0x822b, data3: 0x41b9,
            data4: [0xa4, 0x94, 0x4d, 0xe4, 0x64, 0x36, 0x12, 0xb0],
        };
        const MF_SINK_WRITER_DISABLE_THROTTLING: GUID = GUID {
            data1: 0x08b8_45d8, data2: 0x2b74, data3: 0x4afe,
            data4: [0x9d, 0x53, 0xbe, 0x16, 0xd2, 0xd5, 0xae, 0x4f],
        };

        type SetUint32Fn = unsafe extern "system" fn(*mut core::ffi::c_void, *const GUID, u32) -> i32;
        type SetUint64Fn = unsafe extern "system" fn(*mut core::ffi::c_void, *const GUID, u64) -> i32;
        type SetGuidFn = unsafe extern "system" fn(*mut core::ffi::c_void, *const GUID, *const GUID) -> i32;
        type AddStreamFn = unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, *mut u32) -> i32;
        type SetInputMtFn = unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut core::ffi::c_void, *mut core::ffi::c_void) -> i32;
        type BeginWritingFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> i32;

        if width < 64 || height < 64 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
            anyhow::bail!("Dimensions vidéo invalides ({}x{}).", width, height);
        }

        let api = MfApi::get()?;
        let co_hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
        let co_inited = co_hr == 0 || co_hr == 1;

        const MF_VERSION: u32 = 0x0002_0070;
        let hr = unsafe { (api.mf_startup)(MF_VERSION, 0) };
        if hr < 0 {
            if co_inited {
                unsafe {
                    windows_sys::Win32::System::Com::CoUninitialize();
                }
            }
            anyhow::bail!("MFStartup échoué (0x{:08X})", hr as u32);
        }

        let init_result = (|| -> Result<(MfComPtr, u32, Option<u32>)> {
            let mut attrs_raw: *mut core::ffi::c_void = std::ptr::null_mut();
            let hr = unsafe { (api.mf_create_attributes)(&mut attrs_raw, 2) };
            if hr < 0 || attrs_raw.is_null() {
                anyhow::bail!("MFCreateAttributes échoué (0x{:08X})", hr as u32);
            }
            let attrs = MfComPtr(attrs_raw);
            unsafe {
                let set_u32: SetUint32Fn = std::mem::transmute(attrs.vtable_entry(21));
                let _ = set_u32(attrs.0, &MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
                let _ = set_u32(attrs.0, &MF_SINK_WRITER_DISABLE_THROTTLING, 1);
            }

            let url_w: Vec<u16> = out_path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let mut sw_raw: *mut core::ffi::c_void = std::ptr::null_mut();
            let hr = unsafe {
                (api.mf_create_sink_writer_from_url)(
                    url_w.as_ptr(),
                    std::ptr::null_mut(),
                    attrs.0,
                    &mut sw_raw,
                )
            };
            if hr < 0 || sw_raw.is_null() {
                anyhow::bail!("MFCreateSinkWriterFromURL échoué (0x{:08X})", hr as u32);
            }
            let sink_writer = MfComPtr(sw_raw);

            let frame_size_u64 = ((width as u64) << 32) | (height as u64);
            let frame_rate_u64 = ((fps as u64) << 32) | 1u64;
            let par_u64 = (1u64 << 32) | 1u64;

            let mut out_mt_raw: *mut core::ffi::c_void = std::ptr::null_mut();
            let hr = unsafe { (api.mf_create_media_type)(&mut out_mt_raw) };
            if hr < 0 || out_mt_raw.is_null() {
                anyhow::bail!("MFCreateMediaType(out) échoué (0x{:08X})", hr as u32);
            }
            let out_mt = MfComPtr(out_mt_raw);
            unsafe {
                let set_guid: SetGuidFn = std::mem::transmute(out_mt.vtable_entry(24));
                let set_u32: SetUint32Fn = std::mem::transmute(out_mt.vtable_entry(21));
                let set_u64: SetUint64Fn = std::mem::transmute(out_mt.vtable_entry(22));
                set_guid(out_mt.0, &MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_VIDEO);
                set_guid(out_mt.0, &MF_MT_SUBTYPE, &MF_VIDEO_FORMAT_H264);
                set_u32(out_mt.0, &MF_MT_AVG_BITRATE, bitrate_bps);
                set_u32(out_mt.0, &MF_MT_INTERLACE_MODE, 2); // Progressive
                set_u64(out_mt.0, &MF_MT_FRAME_SIZE, frame_size_u64);
                set_u64(out_mt.0, &MF_MT_FRAME_RATE, frame_rate_u64);
                set_u64(out_mt.0, &MF_MT_PIXEL_ASPECT_RATIO, par_u64);
            }

            let mut video_stream_index: u32 = 0;
            let hr = unsafe {
                let add_stream: AddStreamFn = std::mem::transmute(sink_writer.vtable_entry(3));
                add_stream(sink_writer.0, out_mt.0, &mut video_stream_index)
            };
            if hr < 0 {
                anyhow::bail!("SinkWriter::AddStream(video) échoué (0x{:08X})", hr as u32);
            }

            let mut in_mt_raw: *mut core::ffi::c_void = std::ptr::null_mut();
            let hr = unsafe { (api.mf_create_media_type)(&mut in_mt_raw) };
            if hr < 0 || in_mt_raw.is_null() {
                anyhow::bail!("MFCreateMediaType(in) échoué (0x{:08X})", hr as u32);
            }
            let in_mt = MfComPtr(in_mt_raw);
            unsafe {
                let set_guid: SetGuidFn = std::mem::transmute(in_mt.vtable_entry(24));
                let set_u32: SetUint32Fn = std::mem::transmute(in_mt.vtable_entry(21));
                let set_u64: SetUint64Fn = std::mem::transmute(in_mt.vtable_entry(22));
                set_guid(in_mt.0, &MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_VIDEO);
                set_guid(in_mt.0, &MF_MT_SUBTYPE, &MF_VIDEO_FORMAT_RGB32);
                set_u32(in_mt.0, &MF_MT_INTERLACE_MODE, 2);
                set_u32(in_mt.0, &MF_MT_DEFAULT_STRIDE, width * 4);
                set_u64(in_mt.0, &MF_MT_FRAME_SIZE, frame_size_u64);
                set_u64(in_mt.0, &MF_MT_FRAME_RATE, frame_rate_u64);
                set_u64(in_mt.0, &MF_MT_PIXEL_ASPECT_RATIO, par_u64);
            }

            let hr = unsafe {
                let set_input: SetInputMtFn = std::mem::transmute(sink_writer.vtable_entry(4));
                set_input(sink_writer.0, video_stream_index, in_mt.0, std::ptr::null_mut())
            };
            if hr < 0 {
                anyhow::bail!("SinkWriter::SetInputMediaType(video) échoué (0x{:08X})", hr as u32);
            }

            let audio_stream_index = if enable_audio {
                let mut a_out_raw: *mut core::ffi::c_void = std::ptr::null_mut();
                let hr = unsafe { (api.mf_create_media_type)(&mut a_out_raw) };
                if hr < 0 || a_out_raw.is_null() {
                    anyhow::bail!("MFCreateMediaType(audio_out) échoué (0x{:08X})", hr as u32);
                }
                let a_out = MfComPtr(a_out_raw);
                unsafe {
                    let set_guid: SetGuidFn = std::mem::transmute(a_out.vtable_entry(24));
                    let set_u32: SetUint32Fn = std::mem::transmute(a_out.vtable_entry(21));
                    set_guid(a_out.0, &MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_AUDIO);
                    set_guid(a_out.0, &MF_MT_SUBTYPE, &MF_AUDIO_FORMAT_AAC);
                    set_u32(a_out.0, &MF_MT_AUDIO_BITS_PER_SAMPLE, 16);
                    set_u32(a_out.0, &MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000);
                    set_u32(a_out.0, &MF_MT_AUDIO_NUM_CHANNELS, 2);
                    set_u32(a_out.0, &MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000);
                    set_u32(a_out.0, &MF_MT_AAC_PAYLOAD_TYPE, 0);
                    set_u32(a_out.0, &MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, 0x29);
                }

                let mut audio_idx: u32 = 0;
                let hr = unsafe {
                    let add_stream: AddStreamFn = std::mem::transmute(sink_writer.vtable_entry(3));
                    add_stream(sink_writer.0, a_out.0, &mut audio_idx)
                };
                if hr < 0 {
                    anyhow::bail!("SinkWriter::AddStream(audio AAC) échoué (0x{:08X})", hr as u32);
                }

                let mut a_in_raw: *mut core::ffi::c_void = std::ptr::null_mut();
                let hr = unsafe { (api.mf_create_media_type)(&mut a_in_raw) };
                if hr < 0 || a_in_raw.is_null() {
                    anyhow::bail!("MFCreateMediaType(audio_in) échoué (0x{:08X})", hr as u32);
                }
                let a_in = MfComPtr(a_in_raw);
                unsafe {
                    let set_guid: SetGuidFn = std::mem::transmute(a_in.vtable_entry(24));
                    let set_u32: SetUint32Fn = std::mem::transmute(a_in.vtable_entry(21));
                    set_guid(a_in.0, &MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_AUDIO);
                    set_guid(a_in.0, &MF_MT_SUBTYPE, &MF_AUDIO_FORMAT_PCM);
                    set_u32(a_in.0, &MF_MT_AUDIO_BITS_PER_SAMPLE, 16);
                    set_u32(a_in.0, &MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000);
                    set_u32(a_in.0, &MF_MT_AUDIO_NUM_CHANNELS, 2);
                    set_u32(a_in.0, &MF_MT_AUDIO_BLOCK_ALIGNMENT, 4);
                    set_u32(a_in.0, &MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192_000);
                }

                let hr = unsafe {
                    let set_input: SetInputMtFn = std::mem::transmute(sink_writer.vtable_entry(4));
                    set_input(sink_writer.0, audio_idx, a_in.0, std::ptr::null_mut())
                };
                if hr < 0 {
                    anyhow::bail!(
                        "SinkWriter::SetInputMediaType(audio PCM) échoué (0x{:08X})",
                        hr as u32
                    );
                }
                Some(audio_idx)
            } else {
                None
            };

            let hr = unsafe {
                let begin: BeginWritingFn = std::mem::transmute(sink_writer.vtable_entry(5));
                begin(sink_writer.0)
            };
            if hr < 0 {
                anyhow::bail!("SinkWriter::BeginWriting échoué (0x{:08X})", hr as u32);
            }

            Ok((sink_writer, video_stream_index, audio_stream_index))
        })();

        match init_result {
            Ok((sink_writer, video_stream_index, audio_stream_index)) => Ok(Self {
                api,
                sink_writer,
                video_stream_index,
                audio_stream_index,
                width,
                height,
                frame_duration_hns: 10_000_000i64 / (fps.max(1) as i64),
                recording_start: Instant::now(),
                last_video_pts_hns: None,
                last_audio_pts_hns: None,
                finalized: false,
                co_inited,
            }),
            Err(e) => {
                unsafe {
                    (api.mf_shutdown)();
                    if co_inited {
                        windows_sys::Win32::System::Com::CoUninitialize();
                    }
                }
                Err(e)
            }
        }
    }

    pub fn has_audio_stream(&self) -> bool {
        self.audio_stream_index.is_some()
    }

    fn write_raw_sample(
        &mut self,
        stream_index: u32,
        bytes: &[u8],
        pts_hns: i64,
        dur_hns: i64,
    ) -> Result<()> {
        type LockFn =
            unsafe extern "system" fn(*mut core::ffi::c_void, *mut *mut u8, *mut u32, *mut u32) -> i32;
        type UnlockFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> i32;
        type SetCurLenFn = unsafe extern "system" fn(*mut core::ffi::c_void, u32) -> i32;
        type AddBufFn =
            unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void) -> i32;
        type SetTimeFn = unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> i32;
        type SetDurFn = unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> i32;
        type WriteSampleFn =
            unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut core::ffi::c_void) -> i32;

        let byte_len = u32::try_from(bytes.len()).context("Sample trop volumineux")?;
        let mut buf_raw: *mut core::ffi::c_void = std::ptr::null_mut();
        let hr = unsafe { (self.api.mf_create_memory_buffer)(byte_len, &mut buf_raw) };
        if hr < 0 || buf_raw.is_null() {
            anyhow::bail!("MFCreateMemoryBuffer échoué (0x{:08X})", hr as u32);
        }
        let buf = MfComPtr(buf_raw);

        let mut dst_ptr: *mut u8 = std::ptr::null_mut();
        let hr = unsafe {
            let lock: LockFn = std::mem::transmute(buf.vtable_entry(3));
            lock(buf.0, &mut dst_ptr, std::ptr::null_mut(), std::ptr::null_mut())
        };
        if hr < 0 || dst_ptr.is_null() {
            anyhow::bail!("IMFMediaBuffer::Lock échoué (0x{:08X})", hr as u32);
        }
        let set_len_hr = unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst_ptr, bytes.len());
            let unlock: UnlockFn = std::mem::transmute(buf.vtable_entry(4));
            let _ = unlock(buf.0);
            let set_len: SetCurLenFn = std::mem::transmute(buf.vtable_entry(6));
            set_len(buf.0, byte_len)
        };
        if set_len_hr < 0 {
            anyhow::bail!(
                "IMFMediaBuffer::SetCurrentLength échoué (0x{:08X})",
                set_len_hr as u32
            );
        }

        let mut sample_raw: *mut core::ffi::c_void = std::ptr::null_mut();
        let hr = unsafe { (self.api.mf_create_sample)(&mut sample_raw) };
        if hr < 0 || sample_raw.is_null() {
            anyhow::bail!("MFCreateSample échoué (0x{:08X})", hr as u32);
        }
        let sample = MfComPtr(sample_raw);

        let prep_hr = unsafe {
            let add_buf: AddBufFn = std::mem::transmute(sample.vtable_entry(42));
            let hr1 = add_buf(sample.0, buf.0);
            let set_time: SetTimeFn = std::mem::transmute(sample.vtable_entry(36));
            let hr2 = set_time(sample.0, pts_hns);
            let set_dur: SetDurFn = std::mem::transmute(sample.vtable_entry(38));
            let hr3 = set_dur(sample.0, dur_hns);
            if hr1 < 0 { hr1 } else if hr2 < 0 { hr2 } else { hr3 }
        };
        if prep_hr < 0 {
            anyhow::bail!("IMFSample preparation échouée (0x{:08X})", prep_hr as u32);
        }

        let hr = unsafe {
            let write_sample: WriteSampleFn = std::mem::transmute(self.sink_writer.vtable_entry(6));
            write_sample(self.sink_writer.0, stream_index, sample.0)
        };
        if hr < 0 {
            anyhow::bail!("SinkWriter::WriteSample échoué (0x{:08X})", hr as u32);
        }
        Ok(())
    }

    pub fn write_bgra_frame(&mut self, bgra: &[u8]) -> Result<()> {
        let elapsed = self.recording_start.elapsed();
        self.write_bgra_frame_at(bgra, elapsed)
    }

    pub fn write_bgra_frame_at(&mut self, bgra: &[u8], elapsed: Duration) -> Result<()> {
        if self.finalized {
            anyhow::bail!("Encodeur MP4 déjà finalisé.");
        }
        let expected = (self.width as usize) * (self.height as usize) * 4;
        if bgra.len() != expected {
            anyhow::bail!("Taille de trame BGRA invalide.");
        }

        let (pts_hns, dur_hns) = compute_monotonic_sample_timing(
            elapsed,
            self.last_video_pts_hns,
            self.frame_duration_hns,
        );
        self.write_raw_sample(self.video_stream_index, bgra, pts_hns, dur_hns)?;
        self.last_video_pts_hns = Some(pts_hns);
        Ok(())
    }

    /// Writes a 48 kHz stereo signed 16-bit PCM chunk onto the independent AAC audio stream clock.
    pub fn write_pcm_audio_at(&mut self, pcm_i16_stereo: &[i16], elapsed: Duration) -> Result<()> {
        if self.finalized {
            anyhow::bail!("Encodeur MP4 déjà finalisé.");
        }
        let Some(audio_idx) = self.audio_stream_index else {
            return Ok(());
        };
        if pcm_i16_stereo.is_empty() {
            return Ok(());
        }
        if !pcm_i16_stereo.len().is_multiple_of(2) {
            anyhow::bail!("Échantillons PCM stéréo impairs.");
        }

        let sample_frames = (pcm_i16_stereo.len() / 2) as i64;
        let dur_hns = ((sample_frames * 10_000_000) / 48_000).max(1);
        let raw_hns = i64::try_from(elapsed.as_nanos() / 100)
            .unwrap_or(i64::MAX)
            .max(0);
        let pts_hns = match self.last_audio_pts_hns {
            None => raw_hns,
            Some(prev) => raw_hns.max(prev.saturating_add(1)),
        };

        let raw_bytes = unsafe {
            std::slice::from_raw_parts(
                pcm_i16_stereo.as_ptr() as *const u8,
                std::mem::size_of_val(pcm_i16_stereo),
            )
        };
        self.write_raw_sample(audio_idx, raw_bytes, pts_hns, dur_hns)?;
        self.last_audio_pts_hns = Some(pts_hns.saturating_add(dur_hns));
        Ok(())
    }

    pub fn finalize(mut self) -> Result<()> {
        if !self.finalized {
            type FinalizeFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> i32;
            let hr = unsafe {
                let fin: FinalizeFn = std::mem::transmute(self.sink_writer.vtable_entry(11));
                fin(self.sink_writer.0)
            };
            self.finalized = true;
            if hr < 0 {
                anyhow::bail!("SinkWriter::Finalize échoué (0x{:08X})", hr as u32);
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for MfMp4Writer {
    fn drop(&mut self) {
        self.sink_writer = MfComPtr(std::ptr::null_mut());
        unsafe {
            (self.api.mf_shutdown)();
            if self.co_inited {
                windows_sys::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(not(windows))]
pub struct MfMp4Writer;

#[cfg(not(windows))]
impl MfMp4Writer {
    pub fn new(_out_path: &Path, _width: u32, _height: u32, _fps: u32, _bitrate_bps: u32) -> Result<Self> {
        anyhow::bail!("Media Foundation uniquement disponible sous Windows.")
    }
    pub fn new_with_audio(
        _out_path: &Path,
        _width: u32,
        _height: u32,
        _fps: u32,
        _bitrate_bps: u32,
        _enable_audio: bool,
    ) -> Result<Self> {
        anyhow::bail!("Media Foundation uniquement disponible sous Windows.")
    }
    pub fn has_audio_stream(&self) -> bool {
        false
    }
    pub fn write_bgra_frame(&mut self, _bgra: &[u8]) -> Result<()> {
        anyhow::bail!("Media Foundation uniquement disponible sous Windows.")
    }
    pub fn write_bgra_frame_at(&mut self, _bgra: &[u8], _elapsed: Duration) -> Result<()> {
        anyhow::bail!("Media Foundation uniquement disponible sous Windows.")
    }
    pub fn write_pcm_audio_at(&mut self, _pcm_i16_stereo: &[i16], _elapsed: Duration) -> Result<()> {
        anyhow::bail!("Media Foundation uniquement disponible sous Windows.")
    }
    pub fn finalize(self) -> Result<()> {
        Ok(())
    }
}
