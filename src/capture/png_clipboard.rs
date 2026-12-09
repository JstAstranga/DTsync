use anyhow::{Context, Result};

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
    let mut row_buf = vec![0u8; 1 + stride];
    row_buf[0] = 0u8; // Filter type 0 (None)
    let mut encoder = ZlibEncoder::new(Vec::with_capacity(stride * 8), Compression::fast());
    for y in 0..(height as usize) {
        let row = &bgra[(y * stride)..((y + 1) * stride)];
        for (px, dst) in row
            .as_chunks::<4>()
            .0
            .iter()
            .zip(row_buf[1..].as_chunks_mut::<4>().0)
        {
            // Convert BGRA (Win32 DIB) to opaque RGBA
            dst[0] = px[2];
            dst[1] = px[1];
            dst[2] = px[0];
            dst[3] = 255;
        }
        encoder.write_all(&row_buf)?;
    }
    let idat = encoder.finish()?;

    let mut png = Vec::with_capacity(idat.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    crate::storage::append_png_chunk(&mut png, b"IHDR", &ihdr);
    crate::storage::append_png_chunk(&mut png, b"IDAT", &idat);
    crate::storage::append_png_chunk(&mut png, b"IEND", &[]);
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
        let len = u32::from_be_bytes([
            png_bytes[pos],
            png_bytes[pos + 1],
            png_bytes[pos + 2],
            png_bytes[pos + 3],
        ]) as usize;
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

    const MAX_PNG_DIM: u32 = 16_384;
    if width == 0 || height == 0 || width > MAX_PNG_DIM || height > MAX_PNG_DIM || bit_depth != 8 {
        anyhow::bail!("Format PNG non supporté ({}x{}, {} bits)", width, height, bit_depth);
    }
    let bpp: usize = match color_type {
        2 => 3, // RGB
        6 => 4, // RGBA
        _ => anyhow::bail!("Type de couleur PNG non supporté ({})", color_type),
    };

    let stride = (width as usize)
        .checked_mul(bpp)
        .ok_or_else(|| anyhow::anyhow!("Dimensions PNG invalides"))?;
    let row_bytes = stride
        .checked_add(1)
        .ok_or_else(|| anyhow::anyhow!("Dimensions PNG invalides"))?;
    let expected_raw = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| anyhow::anyhow!("Dimensions PNG invalides"))?;
    let bgra_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| anyhow::anyhow!("Dimensions PNG invalides"))?;
    let decoder = flate2::read::ZlibDecoder::new(idat.as_slice());
    let mut raw = Vec::with_capacity(expected_raw.min(16 * 1024 * 1024));
    decoder
        .take((expected_raw as u64).saturating_add(1))
        .read_to_end(&mut raw)
        .context("Décompression IDAT PNG impossible")?;
    if raw.len() < expected_raw {
        anyhow::bail!("Données décompressées PNG incomplètes");
    }

    let mut prev_line = vec![0u8; stride];
    let mut curr_line = vec![0u8; stride];
    let mut bgra = Vec::with_capacity(bgra_len);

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

/// Builds a Windows CF_DIB (`BITMAPINFOHEADER` + top-down 32-bit BGRA) directly from raw pixels.
pub fn bgra_to_cf_dib(width: u32, height: u32, bgra: &[u8]) -> Vec<u8> {
    let mut dib = Vec::with_capacity(40 + bgra.len());
    let w_i32 = i32::try_from(width).unwrap_or(0);
    let h_i32 = i32::try_from(height).unwrap_or(0).saturating_neg();
    dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
    dib.extend_from_slice(&w_i32.to_le_bytes()); // biWidth
    dib.extend_from_slice(&h_i32.to_le_bytes()); // biHeight (negative = top-down)
    dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    dib.extend_from_slice(&(bgra.len() as u32).to_le_bytes()); // biSizeImage
    dib.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    dib.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    dib.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    dib.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
    dib.extend_from_slice(bgra);
    dib
}

/// Converts PNG bytes into a Windows CF_DIB (`BITMAPINFOHEADER` + top-down 32-bit BGRA pixel buffer).
pub fn png_to_cf_dib(png_bytes: &[u8]) -> Result<Vec<u8>> {
    let (width, height, bgra) = decode_png_to_bgra(png_bytes)?;
    Ok(bgra_to_cf_dib(width, height, &bgra))
}

#[cfg(windows)]
fn copy_dib_to_clipboard(dib: &[u8]) -> Result<()> {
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

#[cfg(windows)]
pub fn copy_bgra_to_clipboard(width: u32, height: u32, bgra: &[u8]) -> Result<()> {
    let dib = bgra_to_cf_dib(width, height, bgra);
    copy_dib_to_clipboard(&dib)
}

#[cfg(not(windows))]
pub fn copy_bgra_to_clipboard(_width: u32, _height: u32, _bgra: &[u8]) -> Result<()> {
    anyhow::bail!("Presse-papiers image disponible sous Windows uniquement")
}

#[cfg(windows)]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<()> {
    let dib = png_to_cf_dib(png_bytes)?;
    copy_dib_to_clipboard(&dib)
}

#[cfg(not(windows))]
pub fn copy_png_to_clipboard(_png_bytes: &[u8]) -> Result<()> {
    anyhow::bail!("Presse-papiers image disponible sous Windows uniquement")
}

#[cfg(windows)]
pub(super) fn capture_hwnd_client_bgra(hwnd_val: isize) -> Result<(u32, u32, Vec<u8>)> {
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

        // Deselect hbitmap from hdc_mem before calling GetDIBits per Win32 contract
        if !gdi.old.is_null() {
            SelectObject(hdc_mem, gdi.old);
            gdi.old = std::ptr::null_mut();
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
        Ok((width, height, buf))
    }
}

#[cfg(not(windows))]
pub(super) fn capture_hwnd_client_bgra(_hwnd_val: isize) -> Result<(u32, u32, Vec<u8>)> {
    anyhow::bail!("Capture fenêtre Windows uniquement")
}

#[cfg(windows)]
pub(super) fn capture_hwnd_client_png(hwnd_val: isize) -> Result<Vec<u8>> {
    let (width, height, buf) = capture_hwnd_client_bgra(hwnd_val)?;
    encode_bgra_to_png(width, height, &buf)
}

#[cfg(not(windows))]
pub(super) fn capture_hwnd_client_png(_hwnd_val: isize) -> Result<Vec<u8>> {
    anyhow::bail!("Capture fenêtre Windows uniquement")
}
