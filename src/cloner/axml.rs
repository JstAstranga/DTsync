use anyhow::Result;

pub(super) fn decode_axml_utf8_len(slice: &[u8], mut idx: usize) -> (usize, usize) {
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

pub(super) fn encode_axml_utf8_len(out: &mut Vec<u8>, len: usize) {
    if len > 0x7f {
        out.push((((len >> 8) as u8) & 0x7f) | 0x80);
        out.push((len & 0xff) as u8);
    } else {
        out.push(len as u8);
    }
}

pub(super) fn decode_res_pool_strings(
    pool_raw: &[u8],
    offsets: &[usize],
    is_utf8: bool,
) -> Vec<String> {
    let mut strings = Vec::with_capacity(offsets.len());
    for &off in offsets {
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
    strings
}

pub(super) fn encode_res_pool_strings(strings: &[String], is_utf8: bool) -> (Vec<u8>, Vec<u32>) {
    let mut new_pool_data = Vec::new();
    let mut new_offsets = Vec::with_capacity(strings.len());

    for s in strings {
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

    (new_pool_data, new_offsets)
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

    let offsets_bytes = string_count
        .checked_mul(4)
        .and_then(|n| sp_start.checked_add(sp_header)?.checked_add(n))
        .ok_or_else(|| anyhow::anyhow!("Invalid AXML StringPool string_count overflow"))?;
    if offsets_bytes > data.len() {
        anyhow::bail!(
            "Invalid AXML StringPool string_count={} exceeds buffer len={}",
            string_count,
            data.len()
        );
    }

    let mut offsets = Vec::with_capacity(string_count);
    for i in 0..string_count {
        let off_pos = sp_start + sp_header + i * 4;
        if off_pos + 4 > data.len() {
            anyhow::bail!("Unexpected EOF reading string offsets at index {}", i);
        }
        let off = u32::from_le_bytes([
            data[off_pos],
            data[off_pos + 1],
            data[off_pos + 2],
            data[off_pos + 3],
        ]) as usize;
        offsets.push(off);
    }

    let pool_raw_start = sp_start + strings_start;
    let pool_raw_end = sp_start + sp_chunk_size;
    if strings_start < sp_header || pool_raw_start > pool_raw_end || pool_raw_end > data.len() {
        anyhow::bail!(
            "Invalid AXML StringPool bounds (strings_start={}, chunk_size={}, len={})",
            strings_start,
            sp_chunk_size,
            data.len()
        );
    }
    let style_payload_end =
        if style_count > 0 && styles_start > strings_start && styles_start <= sp_chunk_size {
            sp_start + styles_start
        } else {
            pool_raw_end
        };
    let pool_raw = &data[pool_raw_start..style_payload_end];
    let mut strings = decode_res_pool_strings(pool_raw, &offsets, is_utf8);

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
            && (s == "DOFUS Touch" || s == "Dofus Touch")
        {
            *s = label.to_string();
        }
    }

    let (new_pool_data, new_offsets) = encode_res_pool_strings(&strings, is_utf8);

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
    let style_pad = (4 - (style_payload_bytes.len() % 4)) % 4;
    let new_sp_chunk_size =
        new_strings_start + new_pool_data.len() + style_payload_bytes.len() + style_pad;

    let mut new_sp = Vec::with_capacity(new_sp_chunk_size);
    new_sp.extend_from_slice(&sp_type.to_le_bytes());
    new_sp.extend_from_slice(&sp_header_size.to_le_bytes());
    new_sp.extend_from_slice(&(new_sp_chunk_size as u32).to_le_bytes());
    new_sp.extend_from_slice(&(string_count as u32).to_le_bytes());
    new_sp.extend_from_slice(&(effective_style_count as u32).to_le_bytes());
    // Clear SORTED_FLAG (0x0001) after mutating strings so Android ResStringPool binary search never misses entries
    let out_flags = flags & !0x0001;
    new_sp.extend_from_slice(&out_flags.to_le_bytes());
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
    if style_pad > 0 {
        new_sp.extend(std::iter::repeat_n(0u8, style_pad));
    }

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
    fn test_axml_utf8_len_roundtrip() {
        let mut buf = Vec::new();
        encode_axml_utf8_len(&mut buf, 12);
        encode_axml_utf8_len(&mut buf, 300);
        let (a, next) = decode_axml_utf8_len(&buf, 0);
        let (b, end) = decode_axml_utf8_len(&buf, next);
        assert_eq!((a, b, end), (12, 300, buf.len()));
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
        let patched = patch_axml(
            &raw,
            "com.ankama.dofustouch",
            "com.ankama.dofustouc1",
            Some("DOFUS Touch (Clone 1)"),
        )
        .unwrap();

        let sp_chunk_size =
            u32::from_le_bytes([patched[12], patched[13], patched[14], patched[15]]) as usize;
        let string_count =
            u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;
        let strings_start =
            u32::from_le_bytes([patched[28], patched[29], patched[30], patched[31]]) as usize;

        let pool_raw = &patched[8 + strings_start..8 + sp_chunk_size];
        let mut decoded = Vec::new();
        for i in 0..string_count {
            let off_pos = 36 + i * 4;
            let off = u32::from_le_bytes([
                patched[off_pos],
                patched[off_pos + 1],
                patched[off_pos + 2],
                patched[off_pos + 3],
            ]) as usize;
            let u16len = u16::from_le_bytes([pool_raw[off], pool_raw[off + 1]]) as usize;
            let u16_slice: Vec<u16> = pool_raw[off + 2..off + 2 + u16len * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            decoded.push(String::from_utf16_lossy(&u16_slice));
        }

        assert_eq!(decoded[1], "com.ankama.dofustouc1");
        assert_eq!(decoded[2], "com.ankama.dofustouc1.provider");
        assert_eq!(
            decoded[3],
            "com.ankama.dofustouc1.permission.RECEIVE_ADM_MESSAGE"
        );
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
        let patched = patch_axml(
            &raw,
            "com.ankama.dofustouch",
            "com.ankama.dofustouc1",
            Some("DOFUS Touch (Clone 1)"),
        )
        .unwrap();

        let sp_chunk_size =
            u32::from_le_bytes([patched[12], patched[13], patched[14], patched[15]]) as usize;
        let string_count =
            u32::from_le_bytes([patched[16], patched[17], patched[18], patched[19]]) as usize;
        let strings_start =
            u32::from_le_bytes([patched[28], patched[29], patched[30], patched[31]]) as usize;

        let pool_raw = &patched[8 + strings_start..8 + sp_chunk_size];
        let mut decoded = Vec::new();
        for i in 0..string_count {
            let off_pos = 36 + i * 4;
            let off = u32::from_le_bytes([
                patched[off_pos],
                patched[off_pos + 1],
                patched[off_pos + 2],
                patched[off_pos + 3],
            ]) as usize;
            let u16len = u16::from_le_bytes([pool_raw[off], pool_raw[off + 1]]) as usize;
            let u16_slice: Vec<u16> = pool_raw[off + 2..off + 2 + u16len * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            decoded.push(String::from_utf16_lossy(&u16_slice));
        }

        assert_eq!(decoded[1], "com.ankama.dofustouc1");
        assert_eq!(decoded[2], "com.ankama.dofustouc1.MainActivity");
        assert_eq!(decoded[3], "com.ankama.dofustouc1.provider");
    }
}
