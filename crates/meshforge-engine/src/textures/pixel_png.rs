use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::Write;

use super::TextureMaps;
use super::noise::hex_to_rgb;


pub(super) fn generate_pixel_art_maps(data: &str) -> TextureMaps {
    let (pal_str, grid_str) = match data.split_once('|') {
        Some((p, g)) => (p, g),
        None => (data, "0"),
    };
    let mut palette: Vec<([u8; 3], bool)> = Vec::new();
    for tok in pal_str.split(',').filter(|s| !s.trim().is_empty()) {
        let t = tok.trim();
        let (em, hex) = if let Some(rest) = t.strip_prefix('!') {
            (true, rest)
        } else {
            (false, t)
        };
        palette.push((hex_to_rgb(hex), em));
    }
    if palette.is_empty() {
        palette.push(([180, 180, 180], false));
    }
    let has_emissive = palette.iter().any(|(_, em)| *em);

    let mut rows: Vec<Vec<usize>> = Vec::new();
    for raw_row in grid_str.split('/').filter(|s| !s.is_empty()) {
        let (row_body, repeat) = match raw_row.rsplit_once('*') {
            Some((body, cnt)) if cnt.chars().all(|c| c.is_ascii_digit()) && !cnt.is_empty() => {
                (body, cnt.parse::<usize>().unwrap_or(1).clamp(1, 128))
            }
            _ => (raw_row, 1),
        };
        let mut parsed = Vec::with_capacity(row_body.len());
        for ch in row_body.chars() {
            let idx = match ch {
                '0'..='9' => (ch as u8 - b'0') as usize,
                'a'..='z' => (ch as u8 - b'a' + 10) as usize,
                'A'..='Z' => (ch as u8 - b'A' + 10) as usize,
                _ => 0,
            };
            parsed.push(idx.min(palette.len() - 1));
        }
        if !parsed.is_empty() {
            for _ in 0..repeat {
                rows.push(parsed.clone());
            }
        }
    }
    if rows.is_empty() {
        rows.push(vec![0]);
    }
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(1).clamp(1, 512);
    let h = rows.len().clamp(1, 512);

    let mut albedo = vec![0u8; w * h * 4];
    let roughness = vec![190u8; w * h];
    let mut normal = vec![128u8; w * h * 4];
    let mut emissive = if has_emissive { Some(vec![0u8; w * h * 4]) } else { None };

    for y in 0..h {
        let row = &rows[y];
        for x in 0..w {
            let pidx = row[x.min(row.len() - 1)];
            let (rgb, is_em) = palette[pidx];
            let p4 = (y * w + x) * 4;
            albedo[p4] = rgb[0];
            albedo[p4 + 1] = rgb[1];
            albedo[p4 + 2] = rgb[2];
            albedo[p4 + 3] = 255;
            normal[p4 + 2] = 255;
            normal[p4 + 3] = 255;
            if let Some(ref mut em_buf) = emissive {
                if is_em {
                    em_buf[p4] = rgb[0];
                    em_buf[p4 + 1] = rgb[1];
                    em_buf[p4 + 2] = rgb[2];
                }
                em_buf[p4 + 3] = 255;
            }
        }
    }

    TextureMaps {
        uid: super::next_texture_uid(),
        width: w as u32,
        height: h as u32,
        albedo,
        roughness,
        normal,
        emissive,
        metallic: None,
        nearest: true,
    }
}

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if (c & 1) != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c = CRC32_TABLE[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

fn push_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

#[inline]
fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let (ai, bi, ci) = (a as i32, b as i32, c as i32);
    let p = ai + bi - ci;
    let pa = (p - ai).abs();
    let pb = (p - bi).abs();
    let pc = (p - ci).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    const BPP: usize = 4;
    let stride = (width as usize) * BPP;
    let h = height as usize;
    let mut filtered = Vec::with_capacity((stride + 1) * h);
    let mut row_sub = vec![0u8; stride];
    let mut row_up = vec![0u8; stride];
    let mut row_paeth = vec![0u8; stride];

    for y in 0..h {
        let cur = &rgba[y * stride..(y + 1) * stride];
        let prev = if y > 0 { Some(&rgba[(y - 1) * stride..y * stride]) } else { None };

        let mut s_none = 0u32;
        let mut s_sub = 0u32;
        let mut s_up = 0u32;
        let mut s_paeth = 0u32;

        for i in 0..stride {
            let x = cur[i];
            let a = if i >= BPP { cur[i - BPP] } else { 0 };
            let b = prev.map_or(0, |p| p[i]);
            let c = if i >= BPP { prev.map_or(0, |p| p[i - BPP]) } else { 0 };

            let r_sub = x.wrapping_sub(a);
            let r_up = x.wrapping_sub(b);
            let r_paeth = x.wrapping_sub(paeth_predictor(a, b, c));

            row_sub[i] = r_sub;
            row_up[i] = r_up;
            row_paeth[i] = r_paeth;

            s_none += (x as i8 as i32).unsigned_abs();
            s_sub += (r_sub as i8 as i32).unsigned_abs();
            s_up += (r_up as i8 as i32).unsigned_abs();
            s_paeth += (r_paeth as i8 as i32).unsigned_abs();
        }

        if s_paeth <= s_sub && s_paeth <= s_up && s_paeth <= s_none {
            filtered.push(4);
            filtered.extend_from_slice(&row_paeth);
        } else if s_sub <= s_up && s_sub <= s_none {
            filtered.push(1);
            filtered.extend_from_slice(&row_sub);
        } else if s_up <= s_none {
            filtered.push(2);
            filtered.extend_from_slice(&row_up);
        } else {
            filtered.push(0);
            filtered.extend_from_slice(cur);
        }
    }

    let mut enc = ZlibEncoder::new(Vec::with_capacity(filtered.len() / 3 + 64), Compression::fast());
    let _ = enc.write_all(&filtered);
    let compressed = enc.finish().unwrap_or_default();

    let mut png = Vec::with_capacity(compressed.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    push_chunk(&mut png, b"IHDR", &ihdr);
    push_chunk(&mut png, b"IDAT", &compressed);
    push_chunk(&mut png, b"IEND", &[]);
    png
}
