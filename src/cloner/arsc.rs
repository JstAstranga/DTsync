use anyhow::Result;

use super::axml::{decode_res_pool_strings, encode_res_pool_strings};
use super::checksums::compute_adler32;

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
    crate::storage::append_png_chunk(&mut png, b"IHDR", &ihdr);
    crate::storage::append_png_chunk(&mut png, b"IDAT", &zlib);
    crate::storage::append_png_chunk(&mut png, b"IEND", &[]);
    png
}

pub(super) fn clone_badge_rgb(target_pkg: &str) -> (u8, u8, u8) {
    match target_pkg.chars().last() {
        Some('1') => (0, 184, 148),  // Emerald Teal
        Some('2') => (37, 99, 235),  // Royal Blue
        Some('3') => (124, 58, 237), // Vibrant Violet
        _ => (217, 119, 6),          // Amber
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
        anyhow::bail!(
            "Invalid resources.arsc ResStringPool chunk type: 0x{:04x}",
            sp_type
        );
    }
    if sp_header_size < 28 || sp_chunk_size < sp_header_size || sp_offset + sp_chunk_size > data.len()
    {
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
        anyhow::bail!(
            "ResStringPool stringsStart ({}) exceeds chunk size ({})",
            strings_start,
            sp_chunk_size
        );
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
    let pool_raw_end =
        if style_count > 0 && styles_start >= strings_start && styles_start <= sp_chunk_size {
            sp_offset + styles_start
        } else {
            sp_offset + sp_chunk_size
        };
    let pool_raw = &data[pool_raw_start..pool_raw_end];

    let mut strings = decode_res_pool_strings(pool_raw, &offsets, is_utf8);
    for s in &mut strings {
        if s == "DOFUS Touch" || s == "Dofus Touch" {
            *s = new_app_label.to_string();
        }
    }

    let (new_pool_data, new_offsets) = encode_res_pool_strings(&strings, is_utf8);

    let new_strings_start = sp_header_size + (new_offsets.len() * 4) + (style_count * 4);
    let (new_styles_start, styles_slice) =
        if style_count > 0 && styles_start >= strings_start && styles_start <= sp_chunk_size {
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
    // Clear SORTED_FLAG (0x0001) after mutating strings so Android ResStringPool binary search never misses entries
    let out_flags = flags & !0x0001;
    new_sp.extend_from_slice(&out_flags.to_le_bytes());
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

#[cfg(test)]
#[allow(clippy::chunks_exact_to_as_chunks)]
mod tests {
    use super::super::axml::{decode_axml_utf8_len, encode_axml_utf8_len};
    use super::*;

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
        out.extend_from_slice(&12u16.to_le_bytes()); // ResTable_header size
        out.extend_from_slice(&(total_size as u32).to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes()); // packageCount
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
            let off = u32::from_le_bytes([
                sp[off_pos],
                sp[off_pos + 1],
                sp[off_pos + 2],
                sp[off_pos + 3],
            ]) as usize;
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
            let root_size =
                u32::from_le_bytes([patched[4], patched[5], patched[6], patched[7]]) as usize;
            let sp_type = u16::from_le_bytes([patched[12], patched[13]]);
            let sp_chunk_size =
                u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;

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
        assert_eq!(
            make_clone_label("com.ankama.dofustouch.clone1"),
            "DOFUS Touch #1"
        );
        assert_eq!(
            make_clone_label("com.ankama.dofustouch.clone2"),
            "DOFUS Touch #2"
        );
        assert_eq!(
            make_clone_label("com.ankama.dofustouch.clone3"),
            "DOFUS Touch #3"
        );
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
        let sp_chunk_size =
            u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;
        let new_styles_start =
            u32::from_le_bytes([patched[36], patched[37], patched[38], patched[39]]) as usize;

        assert_eq!(12 + sp_chunk_size + remainder.len(), patched.len());
        assert_eq!(
            &patched[12 + new_styles_start..12 + sp_chunk_size],
            style_bytes
        );
        assert_eq!(&patched[12 + sp_chunk_size..], remainder);
        assert_eq!(
            decode_arsc_string_pool(&patched),
            vec!["DOFUS Touch #2".to_string(), "Autre".to_string()]
        );
    }
}
