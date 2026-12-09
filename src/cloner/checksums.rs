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
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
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
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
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

pub(super) fn replace_all_bytes(data: &mut [u8], target: &[u8], replacement: &[u8]) {
    assert_eq!(
        target.len(),
        replacement.len(),
        "Target and replacement lengths must match"
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha1_and_adler32_correctness() {
        let data = b"The quick brown fox jumps over the lazy dog";
        let sha1 = compute_sha1(data);
        let sha1_hex = sha1.iter().map(|b| format!("{:02x}", b)).collect::<String>();
        assert_eq!(sha1_hex, "2fd4e1c67a2d28fced849ee1bb76e7391b93eb12");

        let adler = compute_adler32(b"Wikipedia");
        assert_eq!(adler, 0x11E60398);
    }
}
