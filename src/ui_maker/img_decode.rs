// Minimal Pure-Rust Base64 + PNG (RGB/RGBA 8-bit) Decoder for Custom UI Image Layers (0 extra deps)

use flate2::read::ZlibDecoder;
use std::io::Read;

pub(super) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let raw = input.split_once("base64,").map(|(_, b)| b).unwrap_or(input);
    let mut out = Vec::with_capacity(raw.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in raw.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

#[inline]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (a as i32, b as i32, c as i32);
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc { a as u8 } else if pb <= pc { b as u8 } else { c as u8 }
}

pub(crate) fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() < 33 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut pos = 8usize;
    let (mut w, mut h, mut depth, mut ctype) = (0u32, 0u32, 0u8, 0u8);
    let mut idat = Vec::new();
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let d0 = pos + 8;
        if d0 + len + 4 > bytes.len() { break; }
        let data = &bytes[d0..d0 + len];
        if kind == b"IHDR" && len >= 13 {
            w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            h = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
            depth = data[8];
            ctype = data[9];
        } else if kind == b"IDAT" {
            idat.extend_from_slice(data);
        } else if kind == b"IEND" {
            break;
        }
        pos = d0 + len + 4;
    }
    if w == 0 || h == 0 || w > 4096 || h > 4096 || depth != 8 {
        return None;
    }
    let bpp: usize = match ctype {
        6 => 4, // RGBA
        2 => 3, // RGB
        0 => 1, // Gray
        4 => 2, // Gray+Alpha
        _ => return None,
    };
    let mut dec = ZlibDecoder::new(&idat[..]);
    let stride = w as usize * bpp;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    dec.read_to_end(&mut raw).ok()?;
    if raw.len() < (stride + 1) * h as usize {
        return None;
    }

    let mut recon = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let f = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..y * (stride + 1) + 1 + stride];
        let row_off = y * stride;
        for x in 0..stride {
            let left = if x >= bpp { recon[row_off + x - bpp] } else { 0 };
            let up = if y > 0 { recon[(y - 1) * stride + x] } else { 0 };
            let up_left = if y > 0 && x >= bpp { recon[(y - 1) * stride + x - bpp] } else { 0 };
            let v = match f {
                0 => src[x],
                1 => src[x].wrapping_add(left),
                2 => src[x].wrapping_add(up),
                3 => src[x].wrapping_add(((left as u16 + up as u16) >> 1) as u8),
                4 => src[x].wrapping_add(paeth(left, up, up_left)),
                _ => src[x],
            };
            recon[row_off + x] = v;
        }
    }

    let mut rgba = vec![255u8; w as usize * h as usize * 4];
    for i in 0..(w as usize * h as usize) {
        let o = i * 4;
        match bpp {
            4 => { rgba[o..o + 4].copy_from_slice(&recon[i * 4..i * 4 + 4]); }
            3 => { rgba[o..o + 3].copy_from_slice(&recon[i * 3..i * 3 + 3]); }
            2 => {
                let g = recon[i * 2];
                rgba[o] = g; rgba[o + 1] = g; rgba[o + 2] = g; rgba[o + 3] = recon[i * 2 + 1];
            }
            _ => {
                let g = recon[i];
                rgba[o] = g; rgba[o + 1] = g; rgba[o + 2] = g;
            }
        }
    }
    Some((w, h, rgba))
}

/// Unified pure-Rust image decoder supporting PNG, JPEG (SOF0/SOF1/SOF2), and WebP (VP8L/VP8+ALPH).
pub(crate) fn decode_image_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return decode_png_rgba(bytes);
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return super::jpeg_decode::decode_jpeg_rgba(bytes);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return super::webp_decode::decode_webp_rgba(bytes);
    }
    None
}

/// Fast image dimensions probe: reads PNG IHDR in 24 bytes without full zlib decode; falls back to full decode for JPEG/WebP.
pub(crate) fn probe_image_dimensions(path: &str) -> Option<(u32, u32)> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = std::fs::read(trimmed).ok()?;
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 && w <= 8192 && h <= 8192 {
            return Some((w, h));
        }
    }
    let (w, h, _) = decode_image_rgba(&bytes)?;
    Some((w, h))
}

pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let trip = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((trip >> 18) & 63) as usize] as char);
        out.push(TBL[((trip >> 12) & 63) as usize] as char);
        out.push(if i + 1 < bytes.len() { TBL[((trip >> 6) & 63) as usize] as char } else { '=' });
        out.push(if i + 2 < bytes.len() { TBL[(trip & 63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}
