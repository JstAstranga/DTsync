use anyhow::{Context, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::adb::AdbClient;

fn decode_axml_utf8_len(slice: &[u8], mut idx: usize) -> (usize, usize) {
    if idx >= slice.len() {
        return (0, idx);
    }
    let first = slice[idx];
    idx += 1;
    if (first & 0x80) != 0 {
        if idx >= slice.len() {
            return (0, idx);
        }
        let second = slice[idx];
        idx += 1;
        let len = (((first & 0x7f) as usize) << 8) | (second as usize);
        (len, idx)
    } else {
        (first as usize, idx)
    }
}

fn encode_axml_utf8_len(out: &mut Vec<u8>, len: usize) {
    if len > 0x7f {
        out.push((((len >> 8) as u8) & 0x7f) | 0x80);
        out.push((len & 0xff) as u8);
    } else {
        out.push(len as u8);
    }
}

/// Pure Rust SHA-1 implementation (FIPS 180-1) streaming 64-byte blocks with zero heap copy.
#[allow(clippy::needless_range_loop)]
pub fn compute_sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let mut compress = |block: &[u8; 64]| {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;

        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    };

    let (full_blocks, tail) = data.as_chunks::<64>();
    for block in full_blocks {
        compress(block);
    }

    let bit_len = (data.len() as u64) * 8;
    let mut final_block = [0u8; 64];
    final_block[..tail.len()].copy_from_slice(tail);
    final_block[tail.len()] = 0x80;
    if tail.len() >= 56 {
        compress(&final_block);
        final_block = [0u8; 64];
    }
    final_block[56..64].copy_from_slice(&bit_len.to_be_bytes());
    compress(&final_block);

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

/// Pure Rust Adler-32 implementation with 5552-byte modulo batching.
pub fn compute_adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += byte as u32;
            b += a;
        }
        a %= MOD_ADLER;
        b %= MOD_ADLER;
    }
    (b << 16) | a
}

fn replace_all_bytes(data: &mut [u8], target: &[u8], replacement: &[u8]) {
    assert_eq!(target.len(), replacement.len(), "Target and replacement lengths must match");
    let t_len = target.len();
    if t_len == 0 || data.len() < t_len {
        return;
    }
    let first = target[0];
    let mut i = 0;
    let limit = data.len() - t_len;
    while i <= limit {
        if data[i] == first && &data[i..i + t_len] == target {
            data[i..i + t_len].copy_from_slice(replacement);
            i += t_len;
        } else {
            i += 1;
        }
    }
}

/// Patch Android Binary XML (AXML) in pure Rust without external decompiler tools.
/// Modifies package identity, custom permissions, provider authorities, and disables Google Play split requirements.
pub fn patch_axml(
    data: &[u8],
    target_pkg: &str,
    new_pkg: &str,
    new_app_label: Option<&str>,
) -> Result<Vec<u8>> {
    if data.len() < 36 {
        anyhow::bail!("AXML data too small (len: {})", data.len());
    }

    let root_type = u16::from_le_bytes([data[0], data[1]]);
    let root_header_size = u16::from_le_bytes([data[2], data[3]]);
    if root_type != 0x0003 {
        anyhow::bail!("Invalid AXML root chunk type: 0x{:04x}", root_type);
    }
    let sp_start = root_header_size as usize;
    if sp_start < 8 || sp_start + 28 > data.len() {
        anyhow::bail!("Invalid AXML root header size: {}", root_header_size);
    }

    let sp_type = u16::from_le_bytes([data[sp_start], data[sp_start + 1]]);
    let sp_header_size = u16::from_le_bytes([data[sp_start + 2], data[sp_start + 3]]);
    let sp_header = sp_header_size as usize;
    let sp_chunk_size = u32::from_le_bytes([
        data[sp_start + 4],
        data[sp_start + 5],
        data[sp_start + 6],
        data[sp_start + 7],
    ]) as usize;
    if sp_type != 0x0001 {
        anyhow::bail!("Invalid StringPool chunk type: 0x{:04x}", sp_type);
    }
    if sp_header < 28 || sp_start + sp_header > data.len() {
        anyhow::bail!("Invalid StringPool header size: {}", sp_header_size);
    }

    let string_count = u32::from_le_bytes([
        data[sp_start + 8],
        data[sp_start + 9],
        data[sp_start + 10],
        data[sp_start + 11],
    ]) as usize;
    let style_count = u32::from_le_bytes([
        data[sp_start + 12],
        data[sp_start + 13],
        data[sp_start + 14],
        data[sp_start + 15],
    ]) as usize;
    let flags = u32::from_le_bytes([
        data[sp_start + 16],
        data[sp_start + 17],
        data[sp_start + 18],
        data[sp_start + 19],
    ]);
    let strings_start = u32::from_le_bytes([
        data[sp_start + 20],
        data[sp_start + 21],
        data[sp_start + 22],
        data[sp_start + 23],
    ]) as usize;
    let styles_start = u32::from_le_bytes([
        data[sp_start + 24],
        data[sp_start + 25],
        data[sp_start + 26],
        data[sp_start + 27],
    ]) as usize;

    let is_utf8 = (flags & (1 << 8)) != 0;

    let mut offsets = Vec::with_capacity(string_count);
    for i in 0..string_count {
        let off_pos = sp_start + sp_header + i * 4;
        if off_pos + 4 > data.len() {
            anyhow::bail!("Unexpected EOF reading string offsets at index {}", i);
        }
        let off = u32::from_le_bytes([data[off_pos], data[off_pos + 1], data[off_pos + 2], data[off_pos + 3]]) as usize;
        offsets.push(off);
    }

    let pool_raw_start = sp_start + strings_start;
    let pool_raw_end = sp_start + sp_chunk_size;
    if strings_start < sp_header || pool_raw_start > pool_raw_end || pool_raw_end > data.len() {
        anyhow::bail!("Invalid AXML StringPool bounds (strings_start={}, chunk_size={}, len={})", strings_start, sp_chunk_size, data.len());
    }
    let style_payload_end = if style_count > 0 && styles_start > strings_start && styles_start <= sp_chunk_size {
        sp_start + styles_start
    } else {
        pool_raw_end
    };
    let pool_raw = &data[pool_raw_start..style_payload_end];

    let mut strings = Vec::with_capacity(string_count);
    for &off in &offsets {
        if is_utf8 {
            let idx = off;
            if idx >= pool_raw.len() {
                strings.push(String::new());
                continue;
            }
            let (_char_len, next_idx) = decode_axml_utf8_len(pool_raw, idx);
            let (byte_len, str_start_idx) = decode_axml_utf8_len(pool_raw, next_idx);
            let str_end_idx = (str_start_idx + byte_len).min(pool_raw.len());
            let s = String::from_utf8_lossy(&pool_raw[str_start_idx..str_end_idx]).to_string();
            strings.push(s);
        } else {
            let idx = off;
            if idx + 2 > pool_raw.len() {
                strings.push(String::new());
                continue;
            }
            let u16len_raw = u16::from_le_bytes([pool_raw[idx], pool_raw[idx + 1]]);
            let (char_count, str_start_idx) = if (u16len_raw & 0x8000) != 0 {
                if idx + 4 > pool_raw.len() {
                    strings.push(String::new());
                    continue;
                }
                let high = (u16len_raw & 0x7fff) as usize;
                let low = u16::from_le_bytes([pool_raw[idx + 2], pool_raw[idx + 3]]) as usize;
                ((high << 16) | low, idx + 4)
            } else {
                (u16len_raw as usize, idx + 2)
            };

            let byte_count = char_count * 2;
            let str_end_idx = (str_start_idx + byte_count).min(pool_raw.len());
            let u16_slice: Vec<u16> = pool_raw[str_start_idx..str_end_idx]
                .as_chunks::<2>().0.iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let s = String::from_utf16_lossy(&u16_slice);
            strings.push(s);
        }
    }

    // Mutate identity strings
    for s in &mut strings {
        if s == "com.android.vending.splits.required" {
            *s = "com.android.vending.splits.disabled".to_string();
        } else if s == target_pkg {
            *s = new_pkg.to_string();
        } else if s.starts_with(target_pkg) {
            let suffix = &s[target_pkg.len()..];
            if suffix.starts_with('.') || suffix.starts_with(':') {
                *s = format!("{}{}", new_pkg, suffix);
            }
        } else if let Some(label) = new_app_label
            && (s == "DOFUS Touch" || s == "Dofus Touch") {
                *s = label.to_string();
            }
    }

    // Re-encode StringPool
    let mut new_pool_data = Vec::new();
    let mut new_offsets = Vec::with_capacity(strings.len());

    for s in &strings {
        new_offsets.push(new_pool_data.len() as u32);
        if is_utf8 {
            let u16_char_count = s.encode_utf16().count();
            let bytes = s.as_bytes();
            encode_axml_utf8_len(&mut new_pool_data, u16_char_count);
            encode_axml_utf8_len(&mut new_pool_data, bytes.len());
            new_pool_data.extend_from_slice(bytes);
            new_pool_data.push(0);
        } else {
            let u16_chars: Vec<u16> = s.encode_utf16().collect();
            let u16len = u16_chars.len();
            if u16len > 0x7fff {
                let first = (((u16len >> 16) as u16) & 0x7fff) | 0x8000;
                let second = (u16len & 0xffff) as u16;
                new_pool_data.extend_from_slice(&first.to_le_bytes());
                new_pool_data.extend_from_slice(&second.to_le_bytes());
            } else {
                new_pool_data.extend_from_slice(&(u16len as u16).to_le_bytes());
            }
            for ch in u16_chars {
                new_pool_data.extend_from_slice(&ch.to_le_bytes());
            }
            new_pool_data.extend_from_slice(&[0, 0]);
        }
    }

    while new_pool_data.len() % 4 != 0 {
        new_pool_data.push(0);
    }

    let style_offsets_start = sp_start + sp_header + string_count * 4;
    let style_offsets_len = style_count * 4;
    let has_styles = style_count > 0
        && styles_start > strings_start
        && styles_start <= sp_chunk_size
        && style_offsets_start + style_offsets_len <= data.len();

    let style_offsets_bytes: &[u8] = if has_styles {
        &data[style_offsets_start..style_offsets_start + style_offsets_len]
    } else {
        &[]
    };
    let style_payload_bytes: &[u8] = if has_styles {
        &data[sp_start + styles_start..pool_raw_end]
    } else {
        &[]
    };
    let effective_style_count = if has_styles { style_count } else { 0 };
    let new_strings_start = sp_header + (new_offsets.len() * 4) + style_offsets_bytes.len();
    let new_styles_start = if has_styles {
        new_strings_start + new_pool_data.len()
    } else {
        0
    };
    let new_sp_chunk_size = new_strings_start + new_pool_data.len() + style_payload_bytes.len();

    let mut new_sp = Vec::with_capacity(new_sp_chunk_size);
    new_sp.extend_from_slice(&sp_type.to_le_bytes());
    new_sp.extend_from_slice(&sp_header_size.to_le_bytes());
    new_sp.extend_from_slice(&(new_sp_chunk_size as u32).to_le_bytes());
    new_sp.extend_from_slice(&(string_count as u32).to_le_bytes());
    new_sp.extend_from_slice(&(effective_style_count as u32).to_le_bytes());
    new_sp.extend_from_slice(&flags.to_le_bytes());
    new_sp.extend_from_slice(&(new_strings_start as u32).to_le_bytes());
    new_sp.extend_from_slice(&(new_styles_start as u32).to_le_bytes());
    if sp_header > 28 {
        new_sp.extend_from_slice(&data[sp_start + 28..sp_start + sp_header]);
    }

    for off in new_offsets {
        new_sp.extend_from_slice(&off.to_le_bytes());
    }
    new_sp.extend_from_slice(style_offsets_bytes);
    new_sp.extend_from_slice(&new_pool_data);
    new_sp.extend_from_slice(style_payload_bytes);

    let remainder = &data[sp_start + sp_chunk_size..];
    let new_file_size = sp_start + new_sp.len() + remainder.len();

    let mut result = Vec::with_capacity(new_file_size);
    result.extend_from_slice(&root_type.to_le_bytes());
    result.extend_from_slice(&root_header_size.to_le_bytes());
    result.extend_from_slice(&(new_file_size as u32).to_le_bytes());
    if sp_start > 8 {
        result.extend_from_slice(&data[8..sp_start]);
    }
    result.extend_from_slice(&new_sp);
    result.extend_from_slice(remainder);

    Ok(result)
}

fn append_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(payload);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(chunk_type);
    hasher.update(payload);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

/// Builds a standards-compliant uncompressed zlib RGB PNG for adaptive icon backgrounds.
pub fn build_solid_rgb_png(width: u32, height: u32, rgb: (u8, u8, u8)) -> Vec<u8> {
    let w = width.clamp(1, 1024) as usize;
    let h = height.clamp(1, 1024) as usize;
    let stride = 1 + w * 3;
    let mut row = Vec::with_capacity(stride);
    row.push(0); // filter type None
    for _ in 0..w {
        row.extend_from_slice(&[rgb.0, rgb.1, rgb.2]);
    }
    let mut raw = Vec::with_capacity(stride * h);
    for _ in 0..h {
        raw.extend_from_slice(&row);
    }

    let mut zlib = Vec::with_capacity(raw.len() + 32);
    zlib.extend_from_slice(&[0x78, 0x01]); // zlib CMF/FLG (no compression)
    for (idx, chunk) in raw.chunks(65_535).enumerate() {
        let is_last = (idx + 1) * 65_535 >= raw.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        let nlen = !len;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&nlen.to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&compute_adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // RGB color type
    append_png_chunk(&mut png, b"IHDR", &ihdr);
    append_png_chunk(&mut png, b"IDAT", &zlib);
    append_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn clone_badge_rgb(target_pkg: &str) -> (u8, u8, u8) {
    match target_pkg.chars().last() {
        Some('1') => (0, 184, 148),   // Emerald Teal
        Some('2') => (37, 99, 235),   // Royal Blue
        Some('3') => (124, 58, 237),  // Vibrant Violet
        _ => (217, 119, 6),           // Amber
    }
}

/// Builds the visible Android launcher label for a cloned package (e.g. `DOFUS Touch #1`).
pub fn make_clone_label(target_pkg: &str) -> String {
    let idx: u32 = target_pkg
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>()
        .parse()
        .ok()
        .filter(|&n: &u32| n > 0)
        .unwrap_or(1);
    format!("DOFUS Touch #{}", idx)
}

/// Mutates `@string/app_name` ("DOFUS Touch") in resources.arsc by decoding and re-encoding
/// the global `ResStringPool` chunk so variable-length labels (e.g. `DOFUS Touch #1`) keep
/// chunk sizes, offsets, and trailing `ResTable_package` chunks valid.
pub fn patch_resources_arsc_label(data: &[u8], new_app_label: &str) -> Result<Vec<u8>> {
    if data.len() < 12 {
        anyhow::bail!("resources.arsc data too small (len: {})", data.len());
    }

    let root_type = u16::from_le_bytes([data[0], data[1]]);
    let root_header_size = u16::from_le_bytes([data[2], data[3]]) as usize;
    if root_type != 0x0002 {
        anyhow::bail!("Invalid resources.arsc root chunk type: 0x{:04x}", root_type);
    }
    if root_header_size < 12 || root_header_size > data.len() {
        anyhow::bail!("Invalid resources.arsc root header size: {}", root_header_size);
    }

    let sp_offset = root_header_size;
    if sp_offset + 28 > data.len() {
        anyhow::bail!("resources.arsc truncated before ResStringPool header");
    }

    let sp_type = u16::from_le_bytes([data[sp_offset], data[sp_offset + 1]]);
    let sp_header_size = u16::from_le_bytes([data[sp_offset + 2], data[sp_offset + 3]]) as usize;
    let sp_chunk_size = u32::from_le_bytes([
        data[sp_offset + 4],
        data[sp_offset + 5],
        data[sp_offset + 6],
        data[sp_offset + 7],
    ]) as usize;
    if sp_type != 0x0001 {
        anyhow::bail!("Invalid resources.arsc ResStringPool chunk type: 0x{:04x}", sp_type);
    }
    if sp_header_size < 28 || sp_chunk_size < sp_header_size || sp_offset + sp_chunk_size > data.len() {
        anyhow::bail!(
            "Invalid ResStringPool bounds (header_size={}, chunk_size={}, data_len={})",
            sp_header_size,
            sp_chunk_size,
            data.len()
        );
    }

    let string_count = u32::from_le_bytes([
        data[sp_offset + 8],
        data[sp_offset + 9],
        data[sp_offset + 10],
        data[sp_offset + 11],
    ]) as usize;
    let style_count = u32::from_le_bytes([
        data[sp_offset + 12],
        data[sp_offset + 13],
        data[sp_offset + 14],
        data[sp_offset + 15],
    ]) as usize;
    let flags = u32::from_le_bytes([
        data[sp_offset + 16],
        data[sp_offset + 17],
        data[sp_offset + 18],
        data[sp_offset + 19],
    ]);
    let strings_start = u32::from_le_bytes([
        data[sp_offset + 20],
        data[sp_offset + 21],
        data[sp_offset + 22],
        data[sp_offset + 23],
    ]) as usize;
    let styles_start = u32::from_le_bytes([
        data[sp_offset + 24],
        data[sp_offset + 25],
        data[sp_offset + 26],
        data[sp_offset + 27],
    ]) as usize;

    let is_utf8 = (flags & 0x0100) != 0;

    let offsets_table_bytes = string_count
        .checked_add(style_count)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| anyhow::anyhow!("ResStringPool offset table size overflow"))?;
    if sp_header_size + offsets_table_bytes > sp_chunk_size {
        anyhow::bail!("ResStringPool offset table exceeds chunk size");
    }
    if strings_start > sp_chunk_size {
        anyhow::bail!("ResStringPool stringsStart ({}) exceeds chunk size ({})", strings_start, sp_chunk_size);
    }

    let mut offsets = Vec::with_capacity(string_count);
    for i in 0..string_count {
        let off_pos = sp_offset + sp_header_size + i * 4;
        let off = u32::from_le_bytes([
            data[off_pos],
            data[off_pos + 1],
            data[off_pos + 2],
            data[off_pos + 3],
        ]) as usize;
        offsets.push(off);
    }

    let style_offsets_start = sp_offset + sp_header_size + string_count * 4;
    let style_offsets_end = style_offsets_start + style_count * 4;
    let style_offsets_bytes = &data[style_offsets_start..style_offsets_end];

    let pool_raw_start = sp_offset + strings_start;
    let pool_raw_end = if style_count > 0 && styles_start >= strings_start && styles_start <= sp_chunk_size {
        sp_offset + styles_start
    } else {
        sp_offset + sp_chunk_size
    };
    let pool_raw = &data[pool_raw_start..pool_raw_end];

    let mut strings = Vec::with_capacity(string_count);
    for &off in &offsets {
        if is_utf8 {
            let idx = off;
            if idx >= pool_raw.len() {
                strings.push(String::new());
                continue;
            }
            let (_char_len, next_idx) = decode_axml_utf8_len(pool_raw, idx);
            let (byte_len, str_start_idx) = decode_axml_utf8_len(pool_raw, next_idx);
            let str_end_idx = str_start_idx.saturating_add(byte_len).min(pool_raw.len());
            let s = String::from_utf8_lossy(&pool_raw[str_start_idx..str_end_idx]).to_string();
            strings.push(s);
        } else {
            let idx = off;
            if idx + 2 > pool_raw.len() {
                strings.push(String::new());
                continue;
            }
            let u16len_raw = u16::from_le_bytes([pool_raw[idx], pool_raw[idx + 1]]);
            let (char_count, str_start_idx) = if (u16len_raw & 0x8000) != 0 {
                if idx + 4 > pool_raw.len() {
                    strings.push(String::new());
                    continue;
                }
                let high = (u16len_raw & 0x7fff) as usize;
                let low = u16::from_le_bytes([pool_raw[idx + 2], pool_raw[idx + 3]]) as usize;
                ((high << 16) | low, idx + 4)
            } else {
                (u16len_raw as usize, idx + 2)
            };

            let byte_count = char_count.saturating_mul(2);
            let str_end_idx = str_start_idx.saturating_add(byte_count).min(pool_raw.len());
            let u16_slice: Vec<u16> = pool_raw[str_start_idx..str_end_idx]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            strings.push(String::from_utf16_lossy(&u16_slice));
        }
    }

    for s in &mut strings {
        if s == "DOFUS Touch" || s == "Dofus Touch" {
            *s = new_app_label.to_string();
        }
    }

    let mut new_pool_data = Vec::new();
    let mut new_offsets = Vec::with_capacity(strings.len());

    for s in &strings {
        new_offsets.push(new_pool_data.len() as u32);
        if is_utf8 {
            let u16_char_count = s.encode_utf16().count();
            let bytes = s.as_bytes();
            encode_axml_utf8_len(&mut new_pool_data, u16_char_count);
            encode_axml_utf8_len(&mut new_pool_data, bytes.len());
            new_pool_data.extend_from_slice(bytes);
            new_pool_data.push(0);
        } else {
            let u16_chars: Vec<u16> = s.encode_utf16().collect();
            let u16len = u16_chars.len();
            if u16len > 0x7fff {
                let first = (((u16len >> 16) as u16) & 0x7fff) | 0x8000;
                let second = (u16len & 0xffff) as u16;
                new_pool_data.extend_from_slice(&first.to_le_bytes());
                new_pool_data.extend_from_slice(&second.to_le_bytes());
            } else {
                new_pool_data.extend_from_slice(&(u16len as u16).to_le_bytes());
            }
            for ch in u16_chars {
                new_pool_data.extend_from_slice(&ch.to_le_bytes());
            }
            new_pool_data.extend_from_slice(&[0, 0]);
        }
    }

    while new_pool_data.len() % 4 != 0 {
        new_pool_data.push(0);
    }

    let new_strings_start = sp_header_size + (new_offsets.len() * 4) + (style_count * 4);
    let (new_styles_start, styles_slice) = if style_count > 0 && styles_start >= strings_start && styles_start <= sp_chunk_size {
        (
            new_strings_start + new_pool_data.len(),
            &data[sp_offset + styles_start..sp_offset + sp_chunk_size],
        )
    } else {
        (0usize, &[][..])
    };
    let unpadded_sp_size = new_strings_start + new_pool_data.len() + styles_slice.len();
    let pad_after_styles = (4 - (unpadded_sp_size % 4)) % 4;
    let new_sp_chunk_size = unpadded_sp_size + pad_after_styles;

    let mut new_sp = Vec::with_capacity(new_sp_chunk_size);
    new_sp.extend_from_slice(&sp_type.to_le_bytes());
    new_sp.extend_from_slice(&(sp_header_size as u16).to_le_bytes());
    new_sp.extend_from_slice(&(new_sp_chunk_size as u32).to_le_bytes());
    new_sp.extend_from_slice(&(string_count as u32).to_le_bytes());
    new_sp.extend_from_slice(&(style_count as u32).to_le_bytes());
    new_sp.extend_from_slice(&flags.to_le_bytes());
    new_sp.extend_from_slice(&(new_strings_start as u32).to_le_bytes());
    new_sp.extend_from_slice(&(new_styles_start as u32).to_le_bytes());
    if sp_header_size > 28 {
        new_sp.extend_from_slice(&data[sp_offset + 28..sp_offset + sp_header_size]);
    }
    for off in new_offsets {
        new_sp.extend_from_slice(&off.to_le_bytes());
    }
    new_sp.extend_from_slice(style_offsets_bytes);
    new_sp.extend_from_slice(&new_pool_data);
    new_sp.extend_from_slice(styles_slice);
    new_sp.resize(new_sp_chunk_size, 0);

    let remainder = &data[sp_offset + sp_chunk_size..];
    let new_total_size = sp_offset + new_sp.len() + remainder.len();

    let mut result = Vec::with_capacity(new_total_size);
    result.extend_from_slice(&data[0..sp_offset]);
    result[4..8].copy_from_slice(&(new_total_size as u32).to_le_bytes());
    result.extend_from_slice(&new_sp);
    result.extend_from_slice(remainder);

    Ok(result)
}

/// Mutates a source Dofus Touch APK into a cleanly branded DTSync clone.
/// Retains native .so and resources.arsc uncompressed for 4K mmap alignment.
pub fn clone_apk(
    source_apk_path: &Path,
    target_pkg: &str,
    new_label: &str,
    output_apk_path: &Path,
) -> Result<()> {
    let src_file = File::open(source_apk_path)
        .with_context(|| format!("Failed to open source APK at {:?}", source_apk_path))?;
    let mut zip_in = ZipArchive::new(src_file)
        .with_context(|| format!("Failed to parse zip archive from {:?}", source_apk_path))?;

    let out_file = File::create(output_apk_path)
        .with_context(|| format!("Failed to create output APK at {:?}", output_apk_path))?;
    let buffered_out = std::io::BufWriter::with_capacity(512 * 1024, out_file);
    let mut zip_out = ZipWriter::new(buffered_out);

    for i in 0..zip_in.len() {
        let mut entry = zip_in.by_index(i)?;
        let name = entry.name().to_string();

        // Strip previous signature blocks
        if name.starts_with("META-INF/") || name == "stamp-cert-sha256" {
            let is_sig = name.ends_with(".SF")
                || name.ends_with(".RSA")
                || name.ends_with(".DSA")
                || name.ends_with(".EC")
                || name.ends_with(".MF")
                || name.contains("SIG");
            if is_sig || name == "stamp-cert-sha256" {
                continue;
            }
        }

        let needs_patch = name == "AndroidManifest.xml"
            || name == "res/xml/config.xml"
            || name == "resources.arsc"
            || name.ends_with("ic_launcher_background.png")
            || name.ends_with(".dex");
        if !needs_patch {
            zip_out.raw_copy_file(entry)?;
            continue;
        }

        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf)?;

        if name == "AndroidManifest.xml" {
            buf = patch_axml(&buf, "com.ankama.dofustouch", target_pkg, Some(new_label))
                .context("Échec du patch AndroidManifest.xml lors du clonage")?;
        } else if name == "res/xml/config.xml" && buf.len() >= 2 && u16::from_le_bytes([buf[0], buf[1]]) == 0x0003 {
            if let Ok(patched) = patch_axml(&buf, "com.ankama.dofustouch", target_pkg, Some(new_label)) {
                buf = patched;
            }
        } else if name == "resources.arsc" {
            let orig_utf16: Vec<u8> = "com.ankama.dofustouch".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
            let new_utf16: Vec<u8> = target_pkg.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
            if orig_utf16.len() == new_utf16.len() {
                replace_all_bytes(&mut buf, &orig_utf16, &new_utf16);
            }
            buf = patch_resources_arsc_label(&buf, new_label)?;
        } else if name.ends_with("ic_launcher_background.png") && buf.len() >= 24 && &buf[0..8] == b"\x89PNG\r\n\x1a\n" {
            let w = u32::from_be_bytes([buf[16], buf[17], buf[18], buf[19]]);
            let h = u32::from_be_bytes([buf[20], buf[21], buf[22], buf[23]]);
            buf = build_solid_rgb_png(w, h, clone_badge_rgb(target_pkg));
        } else if name.ends_with(".dex") {
            let orig_slash = b"com/ankama/dofustouch";
            let new_slash = target_pkg.replace('.', "/");
            let new_slash_bytes = new_slash.as_bytes();
            if orig_slash.len() == new_slash_bytes.len() {
                replace_all_bytes(&mut buf, orig_slash, new_slash_bytes);
            }
            let orig_dot = b"com.ankama.dofustouch";
            let new_dot_bytes = target_pkg.as_bytes();
            if orig_dot.len() == new_dot_bytes.len() {
                replace_all_bytes(&mut buf, orig_dot, new_dot_bytes);
            }
            if buf.len() > 32 {
                let sha1_digest = compute_sha1(&buf[32..]);
                buf[12..32].copy_from_slice(&sha1_digest);
                let adler = compute_adler32(&buf[12..]);
                buf[8..12].copy_from_slice(&adler.to_le_bytes());
            }
        }

        // Keep native libraries and resources.arsc stored (uncompressed) for 4K alignment
        let compression = if name.ends_with(".so") || name == "resources.arsc" {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };

        let options = SimpleFileOptions::default()
            .compression_method(compression)
            .unix_permissions(0o644);

        zip_out.start_file(name, options)?;
        zip_out.write_all(&buf)?;
    }

    zip_out.finish()?;
    Ok(())
}

fn find_tool_relative(tools_dir: &Path, relative_path: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(tools_dir.join(relative_path));
    if let Ok(exe_path) = std::env::current_exe() && let Some(exe_dir) = exe_path.parent() {
        candidates.push(exe_dir.join("tools").join(relative_path));
        if let Some(p) = exe_dir.parent().and_then(|p| p.parent()) {
            candidates.push(p.join("tools").join(relative_path));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("tools").join(relative_path));
    }
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(&local_appdata)
                .join("DTSync")
                .join("tools")
                .join(relative_path),
        );
    }

    candidates.into_iter().find(|p| p.exists())
}

/// Locates APKEditor.jar across trusted tools, exe directories, and AppData directories.
pub fn find_apk_editor(tools_dir: &Path) -> Result<PathBuf> {
    find_tool_relative(tools_dir, Path::new("APKEditor.jar")).ok_or_else(|| {
        anyhow::anyhow!("APKEditor.jar introuvable dans {:?} ni dans le dossier tools/", tools_dir)
    })
}

/// Locates uber-apk-signer.jar across trusted tools, exe directories, and AppData directories.
pub fn find_uber_apk_signer(tools_dir: &Path) -> Result<PathBuf> {
    find_tool_relative(tools_dir, Path::new("uber-apk-signer.jar")).ok_or_else(|| {
        anyhow::anyhow!("uber-apk-signer.jar introuvable dans {:?} ni dans le dossier tools/", tools_dir)
    })
}

/// Resolves bundled portable Java inside `tools/jre` when available, otherwise falls back to system `java`.
pub fn find_java_executable(tools_dir: &Path) -> PathBuf {
    let rel = if cfg!(windows) {
        Path::new("jre").join("bin").join("java.exe")
    } else {
        Path::new("jre").join("bin").join("java")
    };
    let direct = tools_dir.join(&rel);
    if direct.exists() {
        return direct;
    }
    find_tool_relative(tools_dir, &rel).unwrap_or_else(|| PathBuf::from("java"))
}

static CLONE_PREP_LOCK: tokio::sync::OnceCell<tokio::sync::Mutex<()>> =
    tokio::sync::OnceCell::const_new();

/// Extracts the Java major version (e.g. "1.8.0_402" -> 8, "17.0.10" -> 17, "21" -> 21).
pub fn parse_java_major_version(output: &str) -> Option<u32> {
    let start_quote = output.find('"')?;
    let rest = &output[start_quote + 1..];
    let end_quote = rest.find('"').unwrap_or(rest.len());
    let ver_str = rest[..end_quote].trim();
    let mut parts = ver_str.split(['.', '_', '-', '+']);
    let first = parts.next()?.parse::<u32>().ok()?;
    if first == 1 {
        parts.next().and_then(|s| s.parse::<u32>().ok())
    } else {
        Some(first)
    }
}

/// Verifies that Java 17+ (bundled `tools/jre` or system PATH) is callable before extracting/patching an APK.
pub async fn check_java_runtime(tools_dir: &Path) -> Result<()> {
    let java_bin = find_java_executable(tools_dir);
    let mut cmd = tokio::process::Command::new(&java_bin);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .arg("-version");
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| anyhow::anyhow!("Délai dépassé lors de la vérification du moteur Java 17+."))?
        .map_err(|_| {
            anyhow::anyhow!("Moteur Java 17+ introuvable (ni dans tools/jre, ni sur ce PC). Gardez le dossier tools/ complet ou installez Java 17+.")
        })?;
    if !out.status.success() {
        anyhow::bail!("Java semble mal configuré (code {:?}). Vérifiez le dossier tools/jre ou votre installation Java 17+.", out.status.code());
    }
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if let Some(major) = parse_java_major_version(&combined)
        && major < 17
    {
        anyhow::bail!(
            "Java 17+ est requis pour cloner l'APK (Java {} détecté). Gardez le dossier tools/jre complet ou installez Java 17+.",
            major
        );
    }
    Ok(())
}

/// Signs and 4K-zipaligns the modified APK using uber-apk-signer.
pub async fn sign_apk(
    unsigned_apk: &Path,
    output_dir: &Path,
    tools_dir: &Path,
) -> Result<PathBuf> {
    if output_dir.exists() {
        let _ = tokio::fs::remove_dir_all(output_dir).await;
    }
    tokio::fs::create_dir_all(output_dir).await?;

    let signer_jar = find_uber_apk_signer(tools_dir)?;
    let java_bin = find_java_executable(tools_dir);

    let mut cmd = tokio::process::Command::new(&java_bin);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .arg("-jar")
        .arg(&signer_jar)
        .arg("-a")
        .arg(unsigned_apk)
        .arg("-o")
        .arg(output_dir)
        .arg("--allowResign");

    let output = tokio::time::timeout(std::time::Duration::from_secs(120), cmd.output())
        .await
        .map_err(|_| anyhow::anyhow!("Délai dépassé (120s) lors de la signature APK avec uber-apk-signer.jar"))?
        .context("Échec d'exécution de java -jar uber-apk-signer.jar")?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        anyhow::bail!("Échec de la signature APK: {}\n{}", err, out);
    }

    // Look for generated signed APK in output_dir
    let mut entries = tokio::fs::read_dir(output_dir).await?;
    let mut candidate = None;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if let Some(ext) = path.extension() && ext == "apk" {
            let filename = path.file_name().unwrap_or_default().to_string_lossy();
            if filename.contains("-aligned-") && filename.contains("Signed") {
                return Ok(path);
            }
            if candidate.is_none() {
                candidate = Some(path);
            }
        }
    }

    if let Some(p) = candidate {
        return Ok(p);
    }

    anyhow::bail!("Aucun APK signé trouvé dans {:?}", output_dir);
}

/// Orchestrates 1-click extraction, split merging, DEX/AXML mutation, signing, and installation of a cloned slot.
pub async fn create_and_install_cloned_account(
    adb: &AdbClient,
    serial: &str,
    slot: u8,
    cache_dir: &Path,
    tools_dir: &Path,
    log_tx: Option<mpsc::Sender<String>>,
) -> Result<String> {
    let prep_mutex = CLONE_PREP_LOCK
        .get_or_init(|| async { tokio::sync::Mutex::new(()) })
        .await;
    let _prep_guard = prep_mutex.lock().await;

    let send_log = |msg: String| {
        let tx = log_tx.clone();
        async move {
            if let Some(t) = tx {
                let _ = t.send(msg).await;
            }
        }
    };

    let slot_num = slot.clamp(2, 10);
    let clone_idx = slot_num - 1;
    // 21-byte package name matching exact length of com.ankama.dofustouch
    let target_pkg = format!("com.ankama.dofustouc{}", clone_idx);
    let app_label = format!("DOFUS Touch #{}", clone_idx);

    send_log(format!("[CLONAGE] ⚡ Démarrage du clonage natif DTSync pour le Compte {} (package: {})...", slot_num, target_pkg)).await;

    check_java_runtime(tools_dir).await?;
    let _ = find_uber_apk_signer(tools_dir)?;

    tokio::fs::create_dir_all(cache_dir).await?;
    let raw_abi = adb
        .shell_async(serial, &["getprop", "ro.product.cpu.abi"])
        .await
        .unwrap_or_default();
    let abi_tag: String = raw_abi
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let abi_suffix = if abi_tag.is_empty() {
        "default".to_string()
    } else {
        abi_tag
    };

    let standalone_apk_path = cache_dir.join(format!("dofus_standalone_{}.apk", abi_suffix));

    // Détection de la version installée sur l'appareil pour invalider le cache lors d'une mise à jour Play Store
    let version_cache_file = cache_dir.join(format!("dofus_cached_version_{}.txt", abi_suffix));
    let current_device_version = adb.shell_async(serial, &["dumpsys", "package", "com.ankama.dofustouch"])
        .await
        .ok()
        .and_then(|out| {
            for line in out.lines() {
                let trimmed = line.trim();
                if let Some(pos) = trimmed.find("versionCode=") {
                    let sub = &trimmed[pos + 12..];
                    let v: String = sub.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if !v.is_empty() { return Some(v); }
                }
            }
            None
        });

    let cached_version = tokio::fs::read_to_string(&version_cache_file).await.ok().map(|s| s.trim().to_string());
    let version_mismatch = match (&current_device_version, &cached_version) {
        (Some(dev_ver), Some(cache_ver)) => dev_ver != cache_ver,
        (Some(_), None) => standalone_apk_path.exists(),
        _ => false,
    };

    let needs_merge = version_mismatch
        || !standalone_apk_path.exists()
        || tokio::fs::metadata(&standalone_apk_path)
            .await
            .map(|m| m.len() < 1000)
            .unwrap_or(true);

    if version_mismatch {
        send_log("[CLONAGE] 🔄 Nouvelle version détectée sur l'appareil. Actualisation du package de base...".into()).await;
    }

    if needs_merge {
        send_log("[CLONAGE] 🔍 Inspection des packages originaux DOFUS Touch sur l'appareil...".into()).await;
        let pm_path_out = adb.shell_async(serial, &["pm", "path", "com.ankama.dofustouch"]).await?;
        let mut split_paths = Vec::new();
        for line in pm_path_out.lines() {
            let trimmed = line.trim();
            if let Some(p) = trimmed.strip_prefix("package:") {
                let p = p.trim();
                if !p.is_empty() {
                    split_paths.push(p.to_string());
                }
            }
        }

        if split_paths.is_empty() {
            anyhow::bail!("DOFUS Touch n'est pas installé sur l'appareil. Veuillez l'installer avant de cloner.");
        }

        if split_paths.len() == 1 {
            send_log(format!("[CLONAGE] 📦 Étape 1/4 : Extraction de l'APK officiel (Compte {})...", slot_num)).await;
            adb.run_async_with_timeout(
                &["-s", serial, "pull", &split_paths[0], &standalone_apk_path.to_string_lossy()],
                std::time::Duration::from_secs(120),
            ).await?;
        } else {
            let splits_dir = cache_dir.join(format!("dofus_splits_{}", abi_suffix));
            if splits_dir.exists() {
                let _ = tokio::fs::remove_dir_all(&splits_dir).await;
            }
            tokio::fs::create_dir_all(&splits_dir).await?;
            send_log(format!("[CLONAGE] 📦 Étape 1/4 : Extraction de {} composants split DOFUS Touch...", split_paths.len())).await;
            for (idx, sp) in split_paths.iter().enumerate() {
                let filename = Path::new(sp).file_name().unwrap_or_default().to_string_lossy().to_string();
                let dest = splits_dir.join(&filename);
                send_log(format!("[CLONAGE] 📥 Téléchargement composant {}/{} ({})...", idx + 1, split_paths.len(), filename)).await;
                adb.run_async_with_timeout(
                    &["-s", serial, "pull", sp, &dest.to_string_lossy()],
                    std::time::Duration::from_secs(120),
                ).await?;
            }

            send_log("[CLONAGE] ⚙️ Fusion intelligente des splits en APK autonome...".into()).await;
            let apk_editor_jar = find_apk_editor(tools_dir)?;
            let java_bin = find_java_executable(tools_dir);
            let mut cmd = tokio::process::Command::new(&java_bin);
            #[cfg(windows)]
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            cmd.kill_on_drop(true)
                .stdin(std::process::Stdio::null())
                .arg("-jar")
                .arg(&apk_editor_jar)
                .arg("m")
                .arg("-i")
                .arg(&splits_dir)
                .arg("-o")
                .arg(&standalone_apk_path)
                .arg("-clean-meta")
                .arg("-extractNativeLibs")
                .arg("false")
                .arg("-f");

            let output = tokio::time::timeout(std::time::Duration::from_secs(120), cmd.output())
                .await
                .map_err(|_| anyhow::anyhow!("Délai dépassé (120s) lors de la fusion APK avec APKEditor.jar"))?
                .context("Échec d'exécution de APKEditor.jar pour la fusion des splits")?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                let out = String::from_utf8_lossy(&output.stdout);
                anyhow::bail!("Échec de fusion des splits APK: {}\n{}", err, out);
            }
            send_log("[CLONAGE] ✅ APK autonome unifié fusionné avec succès !".into()).await;
            let _ = tokio::fs::remove_dir_all(&splits_dir).await;
        }

        if let Some(ref ver) = current_device_version {
            let _ = tokio::fs::write(&version_cache_file, ver).await;
        }
    } else {
        send_log(format!("[CLONAGE] 📦 Étape 1/4 : APK de base prêt dans le cache (Compte {}) !", slot_num)).await;
    }

    // 2. Clone and mutate APK
    send_log(format!("[CLONAGE] 🧬 Étape 2/4 : Mutation d'identité ({}) & patch AXML (Compte {})...", target_pkg, slot_num)).await;
    let unsigned_apk_path = cache_dir.join(format!("unsigned_{}.apk", target_pkg));
    let base_copy = standalone_apk_path.clone();
    let unsigned_copy = unsigned_apk_path.clone();
    let tgt_copy = target_pkg.clone();
    let lbl_copy = app_label.clone();
    tokio::task::spawn_blocking(move || {
        clone_apk(&base_copy, &tgt_copy, &lbl_copy, &unsigned_copy)
    }).await.context("Le thread de clonage APK a échoué")??;

    // 3. Sign and ZipAlign 4K
    send_log(format!("[CLONAGE] 🔐 Étape 3/4 : Alignement ZipAlign 4K & Signature RSA-2048 (Compte {})...", slot_num)).await;
    let signed_dir = cache_dir.join(format!("signed_{}", target_pkg));
    let signed_apk_path = sign_apk(&unsigned_apk_path, &signed_dir, tools_dir).await?;

    // Nettoyage automatique du fichier temporaire non signé pour préserver l'espace disque
    if unsigned_apk_path.exists() {
        let _ = tokio::fs::remove_file(&unsigned_apk_path).await;
    }

    // 4. Install via ADB
    send_log(format!("[CLONAGE] 🚀 Étape 4/4 : Déploiement ADB ultra-rapide sur l'appareil (Compte {})...", slot_num)).await;
    let install_res = adb.install_apk_file(serial, &signed_apk_path).await;
    let _ = tokio::fs::remove_dir_all(&signed_dir).await;
    let install_out = install_res?;
    if install_out.contains("Failure") || install_out.contains("Error") {
        anyhow::bail!("Échec de l'installation du clone: {}", install_out.trim());
    }

    // 5. Verify installation
    let is_installed = adb.is_package_installed(serial, 0, &target_pkg).await;
    if !is_installed {
        let check = adb.shell_async(serial, &["pm", "list", "packages", "--user", "0", &target_pkg]).await.unwrap_or_default();
        if !check.contains(&target_pkg) {
            anyhow::bail!("Le package {} n'apparaît pas comme installé après le déploiement.", target_pkg);
        }
    }

    send_log(format!("[SUCCESS] ✨ Compte {} (Clone DTSync) prêt et opérationnel !", slot_num)).await;
    Ok(format!("Clone {} installé avec succès", target_pkg))
}

#[cfg(test)]
#[allow(clippy::chunks_exact_to_as_chunks)]
mod tests {
    use super::*;

    fn build_minimal_test_axml(strings: &[&str]) -> Vec<u8> {
        let mut sp_data = Vec::new();
        let mut offsets = Vec::new();
        for s in strings {
            offsets.push(sp_data.len() as u32);
            let u16_chars: Vec<u16> = s.encode_utf16().collect();
            let u16len = u16_chars.len() as u16;
            sp_data.extend_from_slice(&u16len.to_le_bytes());
            for c in u16_chars {
                sp_data.extend_from_slice(&c.to_le_bytes());
            }
            sp_data.extend_from_slice(&[0, 0]);
        }
        while sp_data.len() % 4 != 0 {
            sp_data.push(0);
        }

        let strings_start = 28 + (offsets.len() * 4);
        let sp_chunk_size = strings_start + sp_data.len();

        let mut sp = Vec::new();
        sp.extend_from_slice(&0x0001u16.to_le_bytes());
        sp.extend_from_slice(&28u16.to_le_bytes());
        sp.extend_from_slice(&(sp_chunk_size as u32).to_le_bytes());
        sp.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        sp.extend_from_slice(&0u32.to_le_bytes()); // style_count
        sp.extend_from_slice(&0u32.to_le_bytes()); // flags (UTF-16)
        sp.extend_from_slice(&(strings_start as u32).to_le_bytes());
        sp.extend_from_slice(&0u32.to_le_bytes()); // styles_start
        for off in offsets {
            sp.extend_from_slice(&off.to_le_bytes());
        }
        sp.extend_from_slice(&sp_data);

        let remainder = vec![0x12, 0x34, 0x56, 0x78]; // dummy remainder chunk
        let file_size = 8 + sp.len() + remainder.len();

        let mut out = Vec::new();
        out.extend_from_slice(&0x0003u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&(file_size as u32).to_le_bytes());
        out.extend_from_slice(&sp);
        out.extend_from_slice(&remainder);
        out
    }

    #[test]
    fn test_patch_axml_replaces_package_and_authorities() {
        let input_strings = [
            "manifest",
            "com.ankama.dofustouch",
            "com.ankama.dofustouch.provider",
            "com.ankama.dofustouch.permission.RECEIVE_ADM_MESSAGE",
            "com.android.vending.splits.required",
            "DOFUS Touch",
        ];
        let raw = build_minimal_test_axml(&input_strings);
        let patched = patch_axml(&raw, "com.ankama.dofustouch", "com.ankama.dofustouc1", Some("DOFUS Touch (Clone 1)")).unwrap();

        // Decode patched strings
        let sp_chunk_size = u32::from_le_bytes([patched[12], patched[13], patched[14], patched[15]]) as usize;
        let string_count = u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;
        let strings_start = u32::from_le_bytes([patched[28], patched[29], patched[30], patched[31]]) as usize;

        let pool_raw = &patched[8 + strings_start .. 8 + sp_chunk_size];
        let mut decoded = Vec::new();
        for i in 0..string_count {
            let off_pos = 36 + i * 4;
            let off = u32::from_le_bytes([patched[off_pos], patched[off_pos+1], patched[off_pos+2], patched[off_pos+3]]) as usize;
            let u16len = u16::from_le_bytes([pool_raw[off], pool_raw[off+1]]) as usize;
            let u16_slice: Vec<u16> = pool_raw[off+2 .. off+2+u16len*2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            decoded.push(String::from_utf16_lossy(&u16_slice));
        }

        assert_eq!(decoded[1], "com.ankama.dofustouc1");
        assert_eq!(decoded[2], "com.ankama.dofustouc1.provider");
        assert_eq!(decoded[3], "com.ankama.dofustouc1.permission.RECEIVE_ADM_MESSAGE");
        assert_eq!(decoded[4], "com.android.vending.splits.disabled");
        assert_eq!(decoded[5], "DOFUS Touch (Clone 1)");
    }

    #[test]
    fn test_patch_axml_renames_main_activity_class_name() {
        let input_strings = [
            "manifest",
            "com.ankama.dofustouch",
            "com.ankama.dofustouch.MainActivity",
            "com.ankama.dofustouch.provider",
        ];
        let raw = build_minimal_test_axml(&input_strings);
        let patched = patch_axml(&raw, "com.ankama.dofustouch", "com.ankama.dofustouc1", Some("DOFUS Touch (Clone 1)")).unwrap();

        let sp_chunk_size = u32::from_le_bytes([patched[12], patched[13], patched[14], patched[15]]) as usize;
        let string_count = u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;
        let strings_start = u32::from_le_bytes([patched[28], patched[29], patched[30], patched[31]]) as usize;

        let pool_raw = &patched[8 + strings_start .. 8 + sp_chunk_size];
        let mut decoded = Vec::new();
        for i in 0..string_count {
            let off_pos = 36 + i * 4;
            let off = u32::from_le_bytes([patched[off_pos], patched[off_pos+1], patched[off_pos+2], patched[off_pos+3]]) as usize;
            let u16len = u16::from_le_bytes([pool_raw[off], pool_raw[off+1]]) as usize;
            let u16_slice: Vec<u16> = pool_raw[off+2 .. off+2+u16len*2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            decoded.push(String::from_utf16_lossy(&u16_slice));
        }

        assert_eq!(decoded[1], "com.ankama.dofustouc1");
        assert_eq!(decoded[2], "com.ankama.dofustouc1.MainActivity");
        assert_eq!(decoded[3], "com.ankama.dofustouc1.provider");
    }

    #[test]
    fn test_sha1_and_adler32_correctness() {
        let data = b"The quick brown fox jumps over the lazy dog";
        let sha1 = compute_sha1(data);
        let sha1_hex = sha1.iter().map(|b| format!("{:02x}", b)).collect::<String>();
        assert_eq!(sha1_hex, "2fd4e1c67a2d28fced849ee1bb76e7391b93eb12");

        let adler = compute_adler32(b"Wikipedia");
        assert_eq!(adler, 0x11E60398);
    }

    fn build_minimal_test_arsc(
        strings: &[&str],
        utf8: bool,
        style_count: usize,
        styles_bytes: &[u8],
        remainder: &[u8],
    ) -> Vec<u8> {
        let mut sp_data = Vec::new();
        let mut offsets = Vec::with_capacity(strings.len());
        for s in strings {
            offsets.push(sp_data.len() as u32);
            if utf8 {
                let u16_len = s.encode_utf16().count();
                let bytes = s.as_bytes();
                encode_axml_utf8_len(&mut sp_data, u16_len);
                encode_axml_utf8_len(&mut sp_data, bytes.len());
                sp_data.extend_from_slice(bytes);
                sp_data.push(0);
            } else {
                let u16_chars: Vec<u16> = s.encode_utf16().collect();
                let u16len = u16_chars.len() as u16;
                sp_data.extend_from_slice(&u16len.to_le_bytes());
                for c in u16_chars {
                    sp_data.extend_from_slice(&c.to_le_bytes());
                }
                sp_data.extend_from_slice(&[0, 0]);
            }
        }
        while sp_data.len() % 4 != 0 {
            sp_data.push(0);
        }

        let strings_start = 28 + (offsets.len() * 4) + (style_count * 4);
        let styles_start = if style_count > 0 {
            strings_start + sp_data.len()
        } else {
            0
        };
        let sp_chunk_size = strings_start + sp_data.len() + styles_bytes.len();
        let flags: u32 = if utf8 { 0x0100 } else { 0 };

        let mut sp = Vec::with_capacity(sp_chunk_size);
        sp.extend_from_slice(&0x0001u16.to_le_bytes());
        sp.extend_from_slice(&28u16.to_le_bytes());
        sp.extend_from_slice(&(sp_chunk_size as u32).to_le_bytes());
        sp.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        sp.extend_from_slice(&(style_count as u32).to_le_bytes());
        sp.extend_from_slice(&flags.to_le_bytes());
        sp.extend_from_slice(&(strings_start as u32).to_le_bytes());
        sp.extend_from_slice(&(styles_start as u32).to_le_bytes());
        for off in offsets {
            sp.extend_from_slice(&off.to_le_bytes());
        }
        for i in 0..style_count {
            sp.extend_from_slice(&((i * 4) as u32).to_le_bytes());
        }
        sp.extend_from_slice(&sp_data);
        sp.extend_from_slice(styles_bytes);

        let total_size = 12 + sp.len() + remainder.len();
        let mut out = Vec::with_capacity(total_size);
        out.extend_from_slice(&0x0002u16.to_le_bytes()); // RES_TABLE_TYPE
        out.extend_from_slice(&12u16.to_le_bytes());     // ResTable_header size
        out.extend_from_slice(&(total_size as u32).to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());      // packageCount
        out.extend_from_slice(&sp);
        out.extend_from_slice(remainder);
        out
    }

    fn decode_arsc_string_pool(arsc: &[u8]) -> Vec<String> {
        let root_header_size = u16::from_le_bytes([arsc[2], arsc[3]]) as usize;
        let sp = &arsc[root_header_size..];
        let sp_header_size = u16::from_le_bytes([sp[2], sp[3]]) as usize;
        let sp_chunk_size = u32::from_le_bytes([sp[4], sp[5], sp[6], sp[7]]) as usize;
        let string_count = u32::from_le_bytes([sp[8], sp[9], sp[10], sp[11]]) as usize;
        let style_count = u32::from_le_bytes([sp[12], sp[13], sp[14], sp[15]]) as usize;
        let flags = u32::from_le_bytes([sp[16], sp[17], sp[18], sp[19]]);
        let strings_start = u32::from_le_bytes([sp[20], sp[21], sp[22], sp[23]]) as usize;
        let styles_start = u32::from_le_bytes([sp[24], sp[25], sp[26], sp[27]]) as usize;
        let is_utf8 = (flags & 0x0100) != 0;

        let pool_end = if style_count > 0 && styles_start >= strings_start {
            styles_start
        } else {
            sp_chunk_size
        };
        let pool_raw = &sp[strings_start..pool_end];
        let mut out = Vec::with_capacity(string_count);
        for i in 0..string_count {
            let off_pos = sp_header_size + i * 4;
            let off = u32::from_le_bytes([sp[off_pos], sp[off_pos + 1], sp[off_pos + 2], sp[off_pos + 3]]) as usize;
            if is_utf8 {
                let (_c, next) = decode_axml_utf8_len(pool_raw, off);
                let (b, start) = decode_axml_utf8_len(pool_raw, next);
                out.push(String::from_utf8_lossy(&pool_raw[start..start + b]).to_string());
            } else {
                let u16len = u16::from_le_bytes([pool_raw[off], pool_raw[off + 1]]) as usize;
                let u16_slice: Vec<u16> = pool_raw[off + 2..off + 2 + u16len * 2]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                out.push(String::from_utf16_lossy(&u16_slice));
            }
        }
        out
    }

    #[test]
    fn test_patch_resources_arsc_label_and_solid_icon_png() {
        let remainder = b"\x00\x02\x20\x01\x10\x00\x00\x00PACKAGE!";
        let raw_arsc = build_minimal_test_arsc(
            &["app_name", "DOFUS Touch", "com.ankama.dofustouch", "Connexion"],
            true,
            0,
            &[],
            remainder,
        );

        for idx in 1..=3 {
            let label = format!("DOFUS Touch #{}", idx);
            let patched = patch_resources_arsc_label(&raw_arsc, &label).unwrap();

            let root_type = u16::from_le_bytes([patched[0], patched[1]]);
            let root_size = u32::from_le_bytes([patched[4], patched[5], patched[6], patched[7]]) as usize;
            let sp_type = u16::from_le_bytes([patched[12], patched[13]]);
            let sp_chunk_size = u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;

            assert_eq!(root_type, 0x0002);
            assert_eq!(sp_type, 0x0001);
            assert_eq!(sp_chunk_size % 4, 0);
            assert_eq!(root_size, patched.len());
            assert_eq!(12 + sp_chunk_size + remainder.len(), patched.len());
            assert_eq!(&patched[12 + sp_chunk_size..], remainder);

            let decoded = decode_arsc_string_pool(&patched);
            assert_eq!(
                decoded,
                vec![
                    "app_name".to_string(),
                    label,
                    "com.ankama.dofustouch".to_string(),
                    "Connexion".to_string(),
                ]
            );
        }

        let png = build_solid_rgb_png(192, 192, (124, 58, 237));
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
        let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        assert_eq!((w, h), (192, 192));
        assert!(png.ends_with(b"IEND\xaeB`\x82"));
    }

    #[test]
    fn test_make_clone_label_formats_dofus_touch_numbers() {
        assert_eq!(make_clone_label("com.ankama.dofustouch.clone1"), "DOFUS Touch #1");
        assert_eq!(make_clone_label("com.ankama.dofustouch.clone2"), "DOFUS Touch #2");
        assert_eq!(make_clone_label("com.ankama.dofustouch.clone3"), "DOFUS Touch #3");
        assert_eq!(make_clone_label("com.ankama.dofustouc1"), "DOFUS Touch #1");
        assert_eq!(make_clone_label("com.ankama.dofustouc2"), "DOFUS Touch #2");
        assert_eq!(make_clone_label("com.ankama.dofustouc3"), "DOFUS Touch #3");
        assert_eq!(make_clone_label("com.ankama.dofustouc12"), "DOFUS Touch #12");
        assert_eq!(make_clone_label("com.ankama.dofustouch"), "DOFUS Touch #1");
    }

    #[test]
    fn test_patch_resources_arsc_label_utf16_and_styles_preserved() {
        let remainder = b"PKG_TAIL";
        let style_bytes = b"\xff\xff\xff\xff\xff\xff\xff\xff";
        let raw_arsc = build_minimal_test_arsc(
            &["Dofus Touch", "Autre"],
            false,
            1,
            style_bytes,
            remainder,
        );

        let patched = patch_resources_arsc_label(&raw_arsc, "DOFUS Touch #2").unwrap();
        let sp_chunk_size = u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;
        let new_styles_start = u32::from_le_bytes([patched[36], patched[37], patched[38], patched[39]]) as usize;

        assert_eq!(12 + sp_chunk_size + remainder.len(), patched.len());
        assert_eq!(&patched[12 + new_styles_start..12 + sp_chunk_size], style_bytes);
        assert_eq!(&patched[12 + sp_chunk_size..], remainder);
        assert_eq!(
            decode_arsc_string_pool(&patched),
            vec!["DOFUS Touch #2".to_string(), "Autre".to_string()]
        );
    }
}
