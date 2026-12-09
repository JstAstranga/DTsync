use anyhow::Result;

/// Computes an aspect-ratio-preserving centered destination rectangle `(x, y, w, h)` inside `(dst_w, dst_h)`.
pub fn fit_aspect_rect(src_w: i32, src_h: i32, dst_w: i32, dst_h: i32) -> (i32, i32, i32, i32) {
    if src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0 {
        return (0, 0, dst_w.max(0), dst_h.max(0));
    }
    let sw = src_w as i64;
    let sh = src_h as i64;
    let dw = dst_w as i64;
    let dh = dst_h as i64;

    if sw * dh >= dw * sh {
        let w = dst_w;
        let h = ((dw * sh + sw / 2) / sw).clamp(1, dh) as i32;
        let x = 0;
        let y = (dst_h - h) / 2;
        (x, y, w, h)
    } else {
        let h = dst_h;
        let w = ((dh * sw + sh / 2) / sh).clamp(1, dw) as i32;
        let x = (dst_w - w) / 2;
        let y = 0;
        (x, y, w, h)
    }
}

/// Reusable Win32 GDI capture buffers (`mem_dc`, `read_dc`, `read_bmp`, `old_bmp`, `BITMAPINFO`, `bgra_buf`),
/// obeying the Win32 `GetDIBits` contract (bitmap deselected via `SelectObject(..., old_bmp)` before `GetDIBits`)
/// and eliminating per-frame heap allocations (~250 MB/s at 1080p30).
#[cfg(windows)]
pub struct ReusableGdiCapture {
    mem_dc: windows_sys::Win32::Graphics::Gdi::HDC,
    src_bmp: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    src_dims: (i32, i32),
    read_dc: windows_sys::Win32::Graphics::Gdi::HDC,
    read_bmp: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    old_bmp: windows_sys::Win32::Graphics::Gdi::HGDIOBJ,
    cached_dims: (u32, u32),
    bmi: windows_sys::Win32::Graphics::Gdi::BITMAPINFO,
    bgra_buf: Vec<u8>,
}

#[cfg(windows)]
impl Default for ReusableGdiCapture {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
impl ReusableGdiCapture {
    pub fn new() -> Self {
        Self {
            mem_dc: std::ptr::null_mut(),
            src_bmp: std::ptr::null_mut(),
            src_dims: (0, 0),
            read_dc: std::ptr::null_mut(),
            read_bmp: std::ptr::null_mut(),
            old_bmp: std::ptr::null_mut(),
            cached_dims: (0, 0),
            bmi: unsafe { std::mem::zeroed() },
            bgra_buf: Vec::new(),
        }
    }

    pub fn new_with_seed(w: u32, h: u32, seed_bgra: Vec<u8>) -> Self {
        let mut cap = Self::new();
        cap.configure_dst_metadata(w, h, Some(seed_bgra));
        cap
    }

    pub fn bgra(&self) -> &[u8] {
        &self.bgra_buf
    }

    fn configure_dst_metadata(&mut self, dst_w: u32, dst_h: u32, seed: Option<Vec<u8>>) {
        use windows_sys::Win32::Graphics::Gdi::{DeleteObject, BITMAPINFOHEADER, BI_RGB};

        let expected_len = (dst_w as usize) * (dst_h as usize) * 4;
        if self.cached_dims != (dst_w, dst_h) || self.bgra_buf.len() != expected_len {
            self.bmi = unsafe { std::mem::zeroed() };
            self.bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            self.bmi.bmiHeader.biWidth = dst_w as i32;
            self.bmi.bmiHeader.biHeight = -(dst_h as i32); // top-down BGRA32
            self.bmi.bmiHeader.biPlanes = 1;
            self.bmi.bmiHeader.biBitCount = 32;
            self.bmi.bmiHeader.biCompression = BI_RGB;

            if let Some(buf) = seed
                && buf.len() == expected_len
            {
                self.bgra_buf = buf;
            } else {
                self.bgra_buf.resize(expected_len, 0);
            }

            if !self.read_bmp.is_null() {
                unsafe {
                    DeleteObject(self.read_bmp);
                }
                self.read_bmp = std::ptr::null_mut();
            }
            self.cached_dims = (dst_w, dst_h);
        } else if let Some(buf) = seed
            && buf.len() == expected_len
        {
            self.bgra_buf = buf;
        }
    }

    pub fn capture_scaled_even_bgra(&mut self, hwnd: isize, max_dim: u32) -> Result<(u32, u32, &[u8])> {
        use windows_sys::Win32::Foundation::{HWND, RECT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, IsIconic, IsWindow};

        unsafe {
            if IsWindow(hwnd as HWND) == 0 || IsIconic(hwnd as HWND) != 0 {
                anyhow::bail!("Fenêtre de jeu réduite ou fermée.");
            }
            let mut rc: RECT = std::mem::zeroed();
            if GetClientRect(hwnd as HWND, &mut rc) == 0 {
                anyhow::bail!("GetClientRect échoué.");
            }
            let raw_w = (rc.right - rc.left).max(0) as u32;
            let raw_h = (rc.bottom - rc.top).max(0) as u32;
            if raw_w < 64 || raw_h < 64 {
                anyhow::bail!("Zone client trop petite ({}x{}).", raw_w, raw_h);
            }
            let (mut dst_w, mut dst_h) = if raw_w > max_dim || raw_h > max_dim {
                let scale = (max_dim as f64 / raw_w as f64).min(max_dim as f64 / raw_h as f64);
                (
                    ((raw_w as f64 * scale).round() as u32).max(64),
                    ((raw_h as f64 * scale).round() as u32).max(64),
                )
            } else {
                (raw_w, raw_h)
            };
            // H.264 YUV420 requires even width and even height
            dst_w = (dst_w & !1).max(64);
            dst_h = (dst_h & !1).max(64);
            let _ = self.capture_fixed_bgra(hwnd, dst_w, dst_h)?;
            Ok((dst_w, dst_h, &self.bgra_buf))
        }
    }

    pub fn capture_fixed_bgra(&mut self, hwnd: isize, dst_w: u32, dst_h: u32) -> Result<&[u8]> {
        use windows_sys::Win32::Foundation::{HWND, RECT};
        use windows_sys::Win32::Graphics::Gdi::{
            CreateCompatibleBitmap, CreateCompatibleDC, DeleteObject, GetDC, GetDIBits, PatBlt,
            ReleaseDC, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt, BLACKNESS,
            DIB_RGB_COLORS, HALFTONE, HDC, SRCCOPY,
        };
        use windows_sys::Win32::Storage::Xps::PrintWindow;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, IsIconic, IsWindow};

        const PW_CLIENTONLY: u32 = 0x1;
        const PW_RENDERFULLCONTENT: u32 = 0x2;

        if dst_w < 2 || dst_h < 2 {
            anyhow::bail!("Dimensions de capture invalides ({}x{}).", dst_w, dst_h);
        }

        struct WndDcGuard(HWND, HDC);
        impl Drop for WndDcGuard {
            fn drop(&mut self) {
                if !self.1.is_null() {
                    unsafe {
                        ReleaseDC(self.0, self.1);
                    }
                }
            }
        }

        unsafe {
            let h = hwnd as HWND;
            if IsWindow(h) == 0 || IsIconic(h) != 0 {
                anyhow::bail!("Fenêtre de jeu indisponible.");
            }
            let mut rc: RECT = std::mem::zeroed();
            if GetClientRect(h, &mut rc) == 0 {
                anyhow::bail!("GetClientRect échoué.");
            }
            let src_w = (rc.right - rc.left).max(1);
            let src_h = (rc.bottom - rc.top).max(1);

            let wnd_dc = GetDC(h);
            if wnd_dc.is_null() {
                anyhow::bail!("GetDC échoué.");
            }
            let _wnd_dc_guard = WndDcGuard(h, wnd_dc);

            if self.mem_dc.is_null() {
                self.mem_dc = CreateCompatibleDC(wnd_dc);
                if self.mem_dc.is_null() {
                    anyhow::bail!("CreateCompatibleDC source échoué.");
                }
            }
            if self.src_bmp.is_null() || self.src_dims != (src_w, src_h) {
                if !self.src_bmp.is_null() {
                    DeleteObject(self.src_bmp);
                    self.src_bmp = std::ptr::null_mut();
                }
                self.src_bmp = CreateCompatibleBitmap(wnd_dc, src_w, src_h);
                if self.src_bmp.is_null() {
                    self.src_dims = (0, 0);
                    anyhow::bail!("Allocation bitmap source échouée.");
                }
                self.src_dims = (src_w, src_h);
            }

            self.configure_dst_metadata(dst_w, dst_h, None);

            if src_w as u32 == dst_w && src_h as u32 == dst_h {
                let old_src = SelectObject(self.mem_dc, self.src_bmp);
                let ok = PrintWindow(h, self.mem_dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT) != 0
                    || PrintWindow(h, self.mem_dc, PW_CLIENTONLY) != 0;
                // Win32 GetDIBits contract: bitmap MUST NOT be selected into any DC during GetDIBits
                SelectObject(self.mem_dc, old_src);
                if !ok {
                    anyhow::bail!("PrintWindow a échoué.");
                }

                let lines = GetDIBits(
                    self.mem_dc,
                    self.src_bmp,
                    0,
                    dst_h,
                    self.bgra_buf.as_mut_ptr() as *mut core::ffi::c_void,
                    &mut self.bmi,
                    DIB_RGB_COLORS,
                );
                if lines == 0 {
                    anyhow::bail!("GetDIBits a échoué.");
                }
                Ok(&self.bgra_buf)
            } else {
                if self.read_dc.is_null() {
                    self.read_dc = CreateCompatibleDC(wnd_dc);
                    if self.read_dc.is_null() {
                        anyhow::bail!("CreateCompatibleDC destination échoué.");
                    }
                }
                if self.read_bmp.is_null() {
                    self.read_bmp = CreateCompatibleBitmap(wnd_dc, dst_w as i32, dst_h as i32);
                    if self.read_bmp.is_null() {
                        anyhow::bail!("Allocation bitmap redimensionné échouée.");
                    }
                }

                let old_src = SelectObject(self.mem_dc, self.src_bmp);
                let ok = PrintWindow(h, self.mem_dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT) != 0
                    || PrintWindow(h, self.mem_dc, PW_CLIENTONLY) != 0;
                if ok {
                    self.old_bmp = SelectObject(self.read_dc, self.read_bmp);
                    // Fill black letterbox/pillarbox margin before aspect-preserving StretchBlt
                    PatBlt(self.read_dc, 0, 0, dst_w as i32, dst_h as i32, BLACKNESS);
                    SetStretchBltMode(self.read_dc, HALFTONE);
                    // Win32 contract: call SetBrushOrgEx immediately after SetStretchBltMode(HALFTONE)
                    SetBrushOrgEx(self.read_dc, 0, 0, std::ptr::null_mut());
                    let (rx, ry, rw, rh) = fit_aspect_rect(src_w, src_h, dst_w as i32, dst_h as i32);
                    StretchBlt(
                        self.read_dc,
                        rx,
                        ry,
                        rw,
                        rh,
                        self.mem_dc,
                        0,
                        0,
                        src_w,
                        src_h,
                        SRCCOPY,
                    );
                    // Win32 GetDIBits contract: deselect read_bmp via SelectObject(read_dc, old_bmp) BEFORE GetDIBits
                    SelectObject(self.read_dc, self.old_bmp);
                    self.old_bmp = std::ptr::null_mut();
                }
                SelectObject(self.mem_dc, old_src);

                if !ok {
                    anyhow::bail!("PrintWindow a échoué.");
                }

                let lines = GetDIBits(
                    self.read_dc,
                    self.read_bmp,
                    0,
                    dst_h,
                    self.bgra_buf.as_mut_ptr() as *mut core::ffi::c_void,
                    &mut self.bmi,
                    DIB_RGB_COLORS,
                );
                if lines == 0 {
                    anyhow::bail!("GetDIBits a échoué.");
                }
                Ok(&self.bgra_buf)
            }
        }
    }
}

#[cfg(windows)]
impl Drop for ReusableGdiCapture {
    fn drop(&mut self) {
        unsafe {
            if !self.read_dc.is_null() && !self.old_bmp.is_null() {
                windows_sys::Win32::Graphics::Gdi::SelectObject(self.read_dc, self.old_bmp);
                self.old_bmp = std::ptr::null_mut();
            }
            if !self.src_bmp.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(self.src_bmp);
                self.src_bmp = std::ptr::null_mut();
            }
            if !self.read_bmp.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(self.read_bmp);
                self.read_bmp = std::ptr::null_mut();
            }
            if !self.mem_dc.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteDC(self.mem_dc);
                self.mem_dc = std::ptr::null_mut();
            }
            if !self.read_dc.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteDC(self.read_dc);
                self.read_dc = std::ptr::null_mut();
            }
        }
    }
}

/// Captures `hwnd` client area scaled down (preserving aspect ratio) to even dimensions <= `max_dim`.
#[cfg(windows)]
pub fn capture_hwnd_scaled_even_bgra(hwnd: isize, max_dim: u32) -> Result<(u32, u32, Vec<u8>)> {
    let mut gdi = ReusableGdiCapture::new();
    let (w, h, buf) = gdi.capture_scaled_even_bgra(hwnd, max_dim)?;
    Ok((w, h, buf.to_vec()))
}

#[cfg(not(windows))]
pub fn capture_hwnd_scaled_even_bgra(_hwnd: isize, _max_dim: u32) -> Result<(u32, u32, Vec<u8>)> {
    anyhow::bail!("Capture PC uniquement supportée sous Windows.")
}

/// Captures `hwnd` client area directly into a fixed `(dst_w, dst_h)` top-down BGRA32 buffer.
#[cfg(windows)]
pub fn capture_hwnd_fixed_bgra(hwnd: isize, dst_w: u32, dst_h: u32) -> Result<(u32, u32, Vec<u8>)> {
    let mut gdi = ReusableGdiCapture::new();
    let buf = gdi.capture_fixed_bgra(hwnd, dst_w, dst_h)?;
    Ok((dst_w, dst_h, buf.to_vec()))
}

#[cfg(not(windows))]
pub fn capture_hwnd_fixed_bgra(_hwnd: isize, _dst_w: u32, _dst_h: u32) -> Result<(u32, u32, Vec<u8>)> {
    anyhow::bail!("Capture PC uniquement supportée sous Windows.")
}
