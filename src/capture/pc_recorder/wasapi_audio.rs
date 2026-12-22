use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const AUDIO_CHANNELS: u16 = 2;
pub const AUDIO_SILENCE_CHUNK_FRAMES: usize = 960; // 20 ms @ 48 kHz
pub const AUDIO_SILENCE_STEP: Duration = Duration::from_millis(20);

/// Shared lock-free pause clock so audio capture pauses and subtracts the exact same
/// accumulated minimize duration as the 60 FPS video capture loop.
#[derive(Clone, Default)]
pub struct RecordingPauseClock {
    paused: Arc<AtomicBool>,
    paused_total_nanos: Arc<AtomicU64>,
}

impl RecordingPauseClock {
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub fn add_paused_duration(&self, dt: Duration) {
        let ns = u64::try_from(dt.as_nanos()).unwrap_or(u64::MAX);
        if ns > 0 {
            self.paused_total_nanos.fetch_add(ns, Ordering::AcqRel);
        }
    }

    pub fn paused_total(&self) -> Duration {
        Duration::from_nanos(self.paused_total_nanos.load(Ordering::Acquire))
    }
}

/// Advances a fixed 20 ms silence deadline without timer-wake drift (up to `max_chunks` catch-up).
pub fn collect_silence_deadlines(
    now: Instant,
    next_silence_at: &mut Instant,
    max_chunks: usize,
) -> Vec<Instant> {
    let mut deadlines = Vec::new();
    while now >= *next_silence_at && deadlines.len() < max_chunks {
        deadlines.push(*next_silence_at);
        *next_silence_at += AUDIO_SILENCE_STEP;
    }
    if now >= *next_silence_at {
        *next_silence_at = now + AUDIO_SILENCE_STEP;
    }
    deadlines
}

#[derive(Clone, Debug)]
pub struct AudioPcmChunk {
    pub elapsed: Duration,
    pub captured_at: Instant,
    pub samples: Vec<i16>, // interleaved 48 kHz stereo
}

/// Converts raw PCM (`bits == 16` signed int or `is_float && bits == 32`) from `src_rate`/`src_channels`
/// into 48 kHz stereo `i16` interleaved samples.
pub fn normalize_pcm_to_48k_stereo(
    raw: &[u8],
    src_rate: u32,
    src_channels: u16,
    bits_per_sample: u16,
    is_float: bool,
) -> Vec<i16> {
    if src_rate == 0 || src_channels == 0 || raw.is_empty() {
        return Vec::new();
    }
    let ch = src_channels as usize;
    let frame_bytes = ch * (bits_per_sample as usize / 8);
    if frame_bytes == 0 || raw.len() < frame_bytes {
        return Vec::new();
    }
    let in_frames = raw.len() / frame_bytes;

    let read_sample_i16 = |frame_idx: usize, c: usize| -> i16 {
        let bps = bits_per_sample as usize / 8;
        let off = frame_idx * frame_bytes + c * bps;
        if is_float && bits_per_sample == 32 && off + 4 <= raw.len() {
            let f = f32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]);
            (f.clamp(-1.0, 1.0) * 32767.0).round() as i16
        } else if !is_float && bits_per_sample == 32 && off + 4 <= raw.len() {
            (i32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]) >> 16) as i16
        } else if !is_float && bits_per_sample == 24 && off + 3 <= raw.len() {
            i16::from_le_bytes([raw[off + 1], raw[off + 2]])
        } else if !is_float && bits_per_sample == 16 && off + 2 <= raw.len() {
            i16::from_le_bytes([raw[off], raw[off + 1]])
        } else {
            0
        }
    };

    if src_rate == AUDIO_SAMPLE_RATE && src_channels == AUDIO_CHANNELS && !is_float && bits_per_sample == 16 {
        let mut out = Vec::with_capacity(in_frames * 2);
        for chunk in raw[..in_frames * 4].as_chunks::<2>().0 {
            out.push(i16::from_le_bytes([chunk[0], chunk[1]]));
        }
        return out;
    }

    let out_frames = ((in_frames as u64 * AUDIO_SAMPLE_RATE as u64) / src_rate as u64).max(1) as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for o in 0..out_frames {
        let src_pos = (o as f64 * (src_rate as f64 / AUDIO_SAMPLE_RATE as f64))
            .min((in_frames.saturating_sub(1)) as f64);
        let idx = src_pos as usize;
        let l = read_sample_i16(idx, 0);
        let r = if ch >= 2 { read_sample_i16(idx, 1) } else { l };
        out.push(l);
        out.push(r);
    }
    out
}

#[cfg(windows)]
mod win_wasapi {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::AtomicU32;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::Media::Audio::{
        ActivateAudioInterfaceAsync, eMultimedia, eRender, MMDeviceEnumerator,
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
        AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
    };
    use windows_sys::Win32::System::Com::StructuredStorage::{PropVariantClear, PROPVARIANT};
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, BLOB, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
    use windows_sys::Win32::System::Variant::VT_BLOB;

    const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
    const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

    const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
    const IID_IAGILE_OBJECT: GUID = GUID::from_u128(0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90);
    const IID_ICOMP_HANDLER: GUID = GUID::from_u128(0x41d949ab_9862_444a_80f6_c261334da5eb);
    const IID_IMMDEVICE_ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
    const IID_IAUDIO_CLIENT: GUID = GUID::from_u128(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2);
    const IID_IAUDIO_CAPTURE_CLIENT: GUID = GUID::from_u128(0xc8adbd64_e71e_48a0_a4de_185c395cd317);

    struct ComPtr(*mut c_void);
    impl ComPtr {
        #[inline]
        unsafe fn vtable_entry(&self, idx: usize) -> *const c_void {
            unsafe {
                let vtbl = *(self.0 as *const *const *const c_void);
                *vtbl.add(idx)
            }
        }
    }
    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
                unsafe {
                    let f: ReleaseFn = std::mem::transmute(self.vtable_entry(2));
                    let _ = f(self.0);
                }
                self.0 = std::ptr::null_mut();
            }
        }
    }

    struct SharedEventHandle(HANDLE);
    // SAFETY: Win32 event HANDLE is thread-safe for SetEvent / WaitForSingleObject / CloseHandle
    // and is closed once when the final Arc<SharedEventHandle> (held by caller + CompletionHandler) drops.
    unsafe impl Send for SharedEventHandle {}
    unsafe impl Sync for SharedEventHandle {}

    impl Drop for SharedEventHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
                self.0 = std::ptr::null_mut();
            }
        }
    }

    #[repr(C)]
    struct CompletionHandlerVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        activate_completed: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
    }

    #[repr(C)]
    struct CompletionHandler {
        vtbl: *const CompletionHandlerVtbl,
        refs: AtomicU32,
        event: Arc<SharedEventHandle>,
    }

    static HANDLER_VTBL: CompletionHandlerVtbl = CompletionHandlerVtbl {
        query_interface: handler_qi,
        add_ref: handler_add_ref,
        release: handler_release,
        activate_completed: handler_activate_completed,
    };

    fn guid_eq(a: &GUID, b: &GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    unsafe extern "system" fn handler_qi(
        this: *mut c_void,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32 {
        if ppv.is_null() || riid.is_null() {
            return -2147467261i32; // E_POINTER
        }
        let guid = unsafe { *riid };
        if guid_eq(&guid, &IID_IUNKNOWN)
            || guid_eq(&guid, &IID_ICOMP_HANDLER)
            || guid_eq(&guid, &IID_IAGILE_OBJECT)
        {
            unsafe {
                *ppv = this;
                let _ = handler_add_ref(this);
            }
            0 // S_OK
        } else {
            unsafe {
                *ppv = std::ptr::null_mut();
            }
            -2147467262i32 // E_NOINTERFACE
        }
    }

    unsafe extern "system" fn handler_add_ref(this: *mut c_void) -> u32 {
        let obj = unsafe { &*(this as *const CompletionHandler) };
        obj.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn handler_release(this: *mut c_void) -> u32 {
        let obj = unsafe { &*(this as *const CompletionHandler) };
        let prev = obj.refs.fetch_sub(1, Ordering::AcqRel);
        if prev == 1 {
            unsafe {
                drop(Box::from_raw(this as *mut CompletionHandler));
            }
        }
        prev.saturating_sub(1)
    }

    unsafe extern "system" fn handler_activate_completed(
        this: *mut c_void,
        _operation: *mut c_void,
    ) -> i32 {
        let obj = unsafe { &*(this as *const CompletionHandler) };
        if !obj.event.0.is_null() {
            unsafe {
                let _ = SetEvent(obj.event.0);
            }
        }
        0
    }

    fn target_pcm_waveformat() -> WAVEFORMATEX {
        WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM,
            nChannels: AUDIO_CHANNELS,
            nSamplesPerSec: AUDIO_SAMPLE_RATE,
            nAvgBytesPerSec: AUDIO_SAMPLE_RATE * (AUDIO_CHANNELS as u32) * 2,
            nBlockAlign: AUDIO_CHANNELS * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        }
    }

    fn activate_process_loopback_client(target_pid: u32) -> anyhow::Result<ComPtr> {
        if target_pid == 0 {
            anyhow::bail!("PID cible nul pour le loopback processus.");
        }
        let evt = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if evt.is_null() {
            anyhow::bail!("CreateEventW échoué pour WASAPI process loopback.");
        }
        let evt_arc = Arc::new(SharedEventHandle(evt));

        let handler_raw = Box::into_raw(Box::new(CompletionHandler {
            vtbl: &HANDLER_VTBL,
            refs: AtomicU32::new(1),
            event: evt_arc.clone(),
        })) as *mut c_void;
        let _handler_guard = ComPtr(handler_raw);

        let mut params: AUDIOCLIENT_ACTIVATION_PARAMS = unsafe { std::mem::zeroed() };
        params.ActivationType = AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
        params.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
            TargetProcessId: target_pid,
            ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
        };

        let mut prop: PROPVARIANT = unsafe { std::mem::zeroed() };
        prop.Anonymous.Anonymous.vt = VT_BLOB;
        prop.Anonymous.Anonymous.Anonymous.blob = BLOB {
            cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: &mut params as *mut _ as *mut u8,
        };

        let mut op_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
                &IID_IAUDIO_CLIENT,
                &prop,
                handler_raw,
                &mut op_raw,
            )
        };
        // Note: `pBlobData` points to stack `params`; do NOT call PropVariantClear on stack blob pointer.
        let _ = PropVariantClear;
        if hr < 0 || op_raw.is_null() {
            anyhow::bail!(
                "ActivateAudioInterfaceAsync indisponible (0x{:08X})",
                hr as u32
            );
        }
        let op = ComPtr(op_raw);

        let wait_res = unsafe { WaitForSingleObject(evt_arc.0, 2000) };
        if wait_res != WAIT_OBJECT_0 {
            anyhow::bail!("Délai dépassé lors de l'activation WASAPI process loopback.");
        }

        type GetActivateResultFn =
            unsafe extern "system" fn(*mut c_void, *mut i32, *mut *mut c_void) -> i32;
        let mut activate_hr: i32 = -1;
        let mut unk_raw: *mut c_void = std::ptr::null_mut();
        let hr_res = unsafe {
            let f: GetActivateResultFn = std::mem::transmute(op.vtable_entry(3));
            f(op.0, &mut activate_hr, &mut unk_raw)
        };
        if hr_res < 0 || activate_hr < 0 || unk_raw.is_null() {
            anyhow::bail!(
                "GetActivateResult process loopback échoué (0x{:08X} / 0x{:08X})",
                hr_res as u32,
                activate_hr as u32
            );
        }
        let unk = ComPtr(unk_raw);
        type QueryInterfaceFn =
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
        let mut client_raw: *mut c_void = std::ptr::null_mut();
        let hr_qi = unsafe {
            let qi: QueryInterfaceFn = std::mem::transmute(unk.vtable_entry(0));
            qi(unk.0, &IID_IAUDIO_CLIENT, &mut client_raw)
        };
        if hr_qi < 0 || client_raw.is_null() {
            anyhow::bail!("QueryInterface(IAudioClient) échoué (0x{:08X})", hr_qi as u32);
        }
        Ok(ComPtr(client_raw))
    }

    fn activate_default_loopback_client() -> anyhow::Result<ComPtr> {
        let mut enum_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &MMDeviceEnumerator,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMMDEVICE_ENUMERATOR,
                &mut enum_raw,
            )
        };
        if hr < 0 || enum_raw.is_null() {
            anyhow::bail!("MMDeviceEnumerator indisponible (0x{:08X})", hr as u32);
        }
        let enumerator = ComPtr(enum_raw);

        type GetDefaultEndpointFn =
            unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
        type ActivateFn = unsafe extern "system" fn(
            *mut c_void,
            *const GUID,
            u32,
            *mut c_void,
            *mut *mut c_void,
        ) -> i32;

        let mut dev_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: GetDefaultEndpointFn = std::mem::transmute(enumerator.vtable_entry(4));
            f(enumerator.0, eRender, eMultimedia, &mut dev_raw)
        };
        if hr < 0 || dev_raw.is_null() {
            anyhow::bail!("Aucun périphérique audio de sortie (0x{:08X})", hr as u32);
        }
        let device = ComPtr(dev_raw);

        let mut client_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: ActivateFn = std::mem::transmute(device.vtable_entry(3));
            f(
                device.0,
                &IID_IAUDIO_CLIENT,
                CLSCTX_ALL,
                std::ptr::null_mut(),
                &mut client_raw,
            )
        };
        if hr < 0 || client_raw.is_null() {
            anyhow::bail!("Activation IAudioClient loopback échouée (0x{:08X})", hr as u32);
        }
        Ok(ComPtr(client_raw))
    }

    pub fn spawn_wasapi_loopback_worker<F>(
        target_pid: u32,
        recording_start: Instant,
        stop_flag: Arc<AtomicBool>,
        on_chunk: F,
    ) -> std::io::Result<std::thread::JoinHandle<()>>
    where
        F: FnMut(AudioPcmChunk) + Send + 'static,
    {
        spawn_wasapi_loopback_worker_with_pause(
            target_pid,
            recording_start,
            stop_flag,
            RecordingPauseClock::default(),
            on_chunk,
        )
    }

    pub fn spawn_wasapi_loopback_worker_with_pause<F>(
        target_pid: u32,
        recording_start: Instant,
        stop_flag: Arc<AtomicBool>,
        pause_clock: RecordingPauseClock,
        mut on_chunk: F,
    ) -> std::io::Result<std::thread::JoinHandle<()>>
    where
        F: FnMut(AudioPcmChunk) + Send + 'static,
    {
        std::thread::Builder::new()
            .name("dtsync-wasapi-loopback".to_string())
            .spawn(move || {
                let co_hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
                let co_inited = co_hr == 0 || co_hr == 1;
                struct CoUninit(bool);
                impl Drop for CoUninit {
                    fn drop(&mut self) {
                        if self.0 {
                            unsafe { CoUninitialize() };
                        }
                    }
                }
                let _co = CoUninit(co_inited);

                type InitFn = unsafe extern "system" fn(
                    *mut c_void,
                    i32,
                    u32,
                    i64,
                    i64,
                    *const WAVEFORMATEX,
                    *const GUID,
                ) -> i32;
                type GetMixFmtFn =
                    unsafe extern "system" fn(*mut c_void, *mut *mut WAVEFORMATEX) -> i32;
                type StartFn = unsafe extern "system" fn(*mut c_void) -> i32;
                type StopFn = unsafe extern "system" fn(*mut c_void) -> i32;
                type GetServiceFn = unsafe extern "system" fn(
                    *mut c_void,
                    *const GUID,
                    *mut *mut c_void,
                ) -> i32;
                type GetNextPacketSizeFn =
                    unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
                type GetBufferFn = unsafe extern "system" fn(
                    *mut c_void,
                    *mut *mut u8,
                    *mut u32,
                    *mut u32,
                    *mut u64,
                    *mut u64,
                ) -> i32;
                type ReleaseBufferFn = unsafe extern "system" fn(*mut c_void, u32) -> i32;

                let mut client_opt = activate_process_loopback_client(target_pid).ok();
                let mut is_process_loopback = client_opt.is_some();
                if client_opt.is_none() {
                    if target_pid != 0 {
                        eprintln!(
                            "[WARN] Loopback WASAPI par PID {} indisponible, repli sur loopback audio système.",
                            target_pid
                        );
                    }
                    client_opt = activate_default_loopback_client().ok();
                    is_process_loopback = false;
                }

                let target_wfx = target_pcm_waveformat();
                let mut src_rate = AUDIO_SAMPLE_RATE;
                let mut src_channels = AUDIO_CHANNELS;
                let mut src_bits = 16u16;
                let mut src_is_float = false;
                let mut src_block_align = (AUDIO_CHANNELS as usize) * 2;
                let mut initialized = false;

                if let Some(ref client) = client_opt {
                    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
                        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
                    let hr_init = unsafe {
                        let init: InitFn = std::mem::transmute(client.vtable_entry(3));
                        init(
                            client.0,
                            AUDCLNT_SHAREMODE_SHARED,
                            flags,
                            1_000_000, // 100ms buffer
                            0,
                            &target_wfx,
                            std::ptr::null(),
                        )
                    };
                    if hr_init >= 0 {
                        initialized = true;
                    } else if is_process_loopback {
                        // Retry plain loopback flags on process loopback, or fall back to default endpoint mix format
                        let hr_plain = unsafe {
                            let init: InitFn = std::mem::transmute(client.vtable_entry(3));
                            init(
                                client.0,
                                AUDCLNT_SHAREMODE_SHARED,
                                AUDCLNT_STREAMFLAGS_LOOPBACK,
                                1_000_000,
                                0,
                                &target_wfx,
                                std::ptr::null(),
                            )
                        };
                        if hr_plain >= 0 {
                            initialized = true;
                        } else {
                            client_opt = activate_default_loopback_client().ok();
                        }
                    }

                    if !initialized
                        && let Some(ref fb_client) = client_opt
                    {
                        let mut mix_ptr: *mut WAVEFORMATEX = std::ptr::null_mut();
                        let hr_mix = unsafe {
                            let gm: GetMixFmtFn = std::mem::transmute(fb_client.vtable_entry(8));
                            gm(fb_client.0, &mut mix_ptr)
                        };
                        if hr_mix >= 0 && !mix_ptr.is_null() {
                            let wfx = unsafe { *mix_ptr };
                            let hr_fb = unsafe {
                                let init: InitFn =
                                    std::mem::transmute(fb_client.vtable_entry(3));
                                init(
                                    fb_client.0,
                                    AUDCLNT_SHAREMODE_SHARED,
                                    AUDCLNT_STREAMFLAGS_LOOPBACK,
                                    1_000_000,
                                    0,
                                    mix_ptr,
                                    std::ptr::null(),
                                )
                            };
                            let ext_is_float = if wfx.wFormatTag == WAVE_FORMAT_EXTENSIBLE && wfx.cbSize >= 22 {
                                // KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: {00000003-0000-0010-8000-00aa00389b71}
                                const SUBTYPE_IEEE_FLOAT: [u8; 16] = [
                                    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00,
                                    0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
                                ];
                                let sub_ptr = unsafe { (mix_ptr as *const u8).add(24) };
                                let sub = unsafe { std::slice::from_raw_parts(sub_ptr, 16) };
                                sub == SUBTYPE_IEEE_FLOAT
                            } else {
                                wfx.wFormatTag == WAVE_FORMAT_EXTENSIBLE && wfx.wBitsPerSample == 32
                            };
                            let block_align = wfx.nBlockAlign;
                            unsafe { CoTaskMemFree(mix_ptr as *const c_void) };
                            if hr_fb >= 0 {
                                src_rate = wfx.nSamplesPerSec;
                                src_channels = wfx.nChannels;
                                src_bits = wfx.wBitsPerSample;
                                src_is_float = wfx.wFormatTag == WAVE_FORMAT_IEEE_FLOAT || ext_is_float;
                                let computed = (wfx.nChannels as usize) * (wfx.wBitsPerSample as usize / 8).max(1);
                                src_block_align = if block_align as usize >= computed && block_align <= 64 {
                                    block_align as usize
                                } else {
                                    computed
                                };
                                initialized = true;
                            }
                        }
                    }
                }

                let capture_client: Option<ComPtr> = if initialized && let Some(ref client) = client_opt {
                    let mut cap_raw: *mut c_void = std::ptr::null_mut();
                    let hr_svc = unsafe {
                        let svc: GetServiceFn = std::mem::transmute(client.vtable_entry(14));
                        svc(client.0, &IID_IAUDIO_CAPTURE_CLIENT, &mut cap_raw)
                    };
                    let hr_start = unsafe {
                        let start: StartFn = std::mem::transmute(client.vtable_entry(10));
                        start(client.0)
                    };
                    if hr_svc >= 0 && hr_start >= 0 && !cap_raw.is_null() {
                        Some(ComPtr(cap_raw))
                    } else {
                        if !cap_raw.is_null() {
                            let _ = ComPtr(cap_raw);
                        }
                        None
                    }
                } else {
                    None
                };

                if capture_client.is_none() {
                    eprintln!(
                        "[WARN] Aucun flux WASAPI disponible : injection de silence synchronisé pour la piste AAC."
                    );
                }

                let src_frame_bytes = src_block_align.max((src_channels as usize) * (src_bits as usize / 8).max(1));
                let mut next_silence_at = Instant::now() + AUDIO_SILENCE_STEP;

                while !stop_flag.load(Ordering::Acquire) {
                    let is_paused = pause_clock.is_paused();
                    let mut emitted_any = false;
                    if let Some(ref cap) = capture_client {
                        loop {
                            let mut packet_frames: u32 = 0;
                            let hr_next = unsafe {
                                let gn: GetNextPacketSizeFn =
                                    std::mem::transmute(cap.vtable_entry(5));
                                gn(cap.0, &mut packet_frames)
                            };
                            if hr_next < 0 || packet_frames == 0 {
                                break;
                            }
                            let mut data_ptr: *mut u8 = std::ptr::null_mut();
                            let mut frames_read: u32 = 0;
                            let mut buf_flags: u32 = 0;
                            let hr_buf = unsafe {
                                let gb: GetBufferFn = std::mem::transmute(cap.vtable_entry(3));
                                gb(
                                    cap.0,
                                    &mut data_ptr,
                                    &mut frames_read,
                                    &mut buf_flags,
                                    std::ptr::null_mut(),
                                    std::ptr::null_mut(),
                                )
                            };
                            if hr_buf < 0 {
                                break;
                            }
                            let now = Instant::now();
                            let paused_dur = pause_clock.paused_total();
                            let pcm = if is_paused {
                                Vec::new()
                            } else {
                                let is_silent =
                                    (buf_flags & (AUDCLNT_BUFFERFLAGS_SILENT as u32)) != 0;
                                if is_silent || data_ptr.is_null() {
                                    let out_frames = ((frames_read as u64
                                        * AUDIO_SAMPLE_RATE as u64)
                                        / src_rate.max(1) as u64)
                                        .max(1) as usize;
                                    vec![0i16; out_frames * 2]
                                } else {
                                    let raw_len = (frames_read as usize) * src_frame_bytes;
                                    let raw_slice =
                                        unsafe { std::slice::from_raw_parts(data_ptr, raw_len) };
                                    normalize_pcm_to_48k_stereo(
                                        raw_slice,
                                        src_rate,
                                        src_channels,
                                        src_bits,
                                        src_is_float,
                                    )
                                }
                            };
                            unsafe {
                                let rb: ReleaseBufferFn = std::mem::transmute(cap.vtable_entry(4));
                                let _ = rb(cap.0, frames_read);
                            }
                            if !pcm.is_empty() {
                                let elapsed = now
                                    .saturating_duration_since(recording_start)
                                    .saturating_sub(paused_dur);
                                on_chunk(AudioPcmChunk {
                                    elapsed,
                                    captured_at: now,
                                    samples: pcm,
                                });
                                next_silence_at = now + AUDIO_SILENCE_STEP;
                                emitted_any = true;
                            }
                        }
                    }

                    if is_paused {
                        next_silence_at = Instant::now() + AUDIO_SILENCE_STEP;
                    } else if !emitted_any {
                        let now = Instant::now();
                        let paused_dur = pause_clock.paused_total();
                        for ts in collect_silence_deadlines(now, &mut next_silence_at, 8) {
                            on_chunk(AudioPcmChunk {
                                elapsed: ts
                                    .saturating_duration_since(recording_start)
                                    .saturating_sub(paused_dur),
                                captured_at: ts,
                                samples: vec![0i16; AUDIO_SILENCE_CHUNK_FRAMES * 2],
                            });
                        }
                    }

                    std::thread::sleep(Duration::from_millis(10));
                }

                if initialized && let Some(ref client) = client_opt {
                    unsafe {
                        let stop: StopFn = std::mem::transmute(client.vtable_entry(11));
                        let _ = stop(client.0);
                    }
                }
            })
    }
}

#[cfg(windows)]
pub use win_wasapi::{spawn_wasapi_loopback_worker, spawn_wasapi_loopback_worker_with_pause};

#[cfg(not(windows))]
pub fn spawn_wasapi_loopback_worker<F>(
    target_pid: u32,
    recording_start: Instant,
    stop_flag: Arc<AtomicBool>,
    on_chunk: F,
) -> std::io::Result<std::thread::JoinHandle<()>>
where
    F: FnMut(AudioPcmChunk) + Send + 'static,
{
    spawn_wasapi_loopback_worker_with_pause(
        target_pid,
        recording_start,
        stop_flag,
        RecordingPauseClock::default(),
        on_chunk,
    )
}

#[cfg(not(windows))]
pub fn spawn_wasapi_loopback_worker_with_pause<F>(
    _target_pid: u32,
    recording_start: Instant,
    stop_flag: Arc<AtomicBool>,
    pause_clock: RecordingPauseClock,
    mut on_chunk: F,
) -> std::io::Result<std::thread::JoinHandle<()>>
where
    F: FnMut(AudioPcmChunk) + Send + 'static,
{
    std::thread::Builder::new()
        .name("dtsync-wasapi-silence".to_string())
        .spawn(move || {
            let mut next_silence_at = Instant::now() + AUDIO_SILENCE_STEP;
            while !stop_flag.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(10));
                if pause_clock.is_paused() {
                    next_silence_at = Instant::now() + AUDIO_SILENCE_STEP;
                    continue;
                }
                let now = Instant::now();
                let paused_dur = pause_clock.paused_total();
                for ts in collect_silence_deadlines(now, &mut next_silence_at, 8) {
                    on_chunk(AudioPcmChunk {
                        elapsed: ts
                            .saturating_duration_since(recording_start)
                            .saturating_sub(paused_dur),
                        captured_at: ts,
                        samples: vec![0i16; AUDIO_SILENCE_CHUNK_FRAMES * 2],
                    });
                }
            }
        })
}
