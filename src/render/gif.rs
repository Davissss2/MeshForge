// Pure-Rust GIF89a Animated Encoder (0 external deps: 6x6x6+gray palette, Bayer 4x4 dither, LZW)

use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;

use crate::math::Vec3;
use crate::scene::SceneEngine;
use super::render_rgba_with_cam_ex;

const BAYER4: [[i16; 4]; 4] = [
    [-8, 0, -6, 2],
    [4, -4, 6, -2],
    [-5, 3, -7, 1],
    [7, -1, 5, -3],
];

fn build_global_palette() -> [u8; 768] {
    let mut pal = [0u8; 768];
    // 0..215: 6x6x6 uniform RGB cube (levels 0, 51, 102, 153, 204, 255)
    let mut idx = 0usize;
    for r in 0..6u8 {
        for g in 0..6u8 {
            for b in 0..6u8 {
                pal[idx * 3] = r * 51;
                pal[idx * 3 + 1] = g * 51;
                pal[idx * 3 + 2] = b * 51;
                idx += 1;
            }
        }
    }
    // 216..255: 40-step smooth grayscale ramp
    for i in 0..40usize {
        let v = ((i * 255) / 39) as u8;
        pal[(216 + i) * 3] = v;
        pal[(216 + i) * 3 + 1] = v;
        pal[(216 + i) * 3 + 2] = v;
    }
    pal
}

#[inline]
fn quantize_pixel(r: u8, g: u8, b: u8, x: usize, y: usize) -> u8 {
    let d = BAYER4[y & 3][x & 3] as i32;
    // Use smooth grayscale ramp when pixel is nearly achromatic
    let mx = r.max(g).max(b) as i32;
    let mn = r.min(g).min(b) as i32;
    if mx - mn <= 8 {
        let lum = ((r as i32 * 77 + g as i32 * 150 + b as i32 * 29) >> 8) + (d >> 2);
        let gi = ((lum.clamp(0, 255) * 39 + 127) / 255) as u8;
        return 216 + gi;
    }
    let qr = (((r as i32 + d * 2).clamp(0, 255) * 5 + 127) / 255) as u8;
    let qg = (((g as i32 + d * 2).clamp(0, 255) * 5 + 127) / 255) as u8;
    let qb = (((b as i32 + d * 2).clamp(0, 255) * 5 + 127) / 255) as u8;
    qr * 36 + qg * 6 + qb
}

fn lzw_encode_gif(indices: &[u8]) -> Vec<u8> {
    const MIN_CODE_SIZE: u8 = 8;
    const CLEAR_CODE: u16 = 256;
    const EOI_CODE: u16 = 257;

    let mut out_bytes: Vec<u8> = Vec::with_capacity(indices.len() / 2 + 32);
    let mut bit_buf: u32 = 0;
    let mut bit_cnt: u32 = 0;

    let mut push_code = |code: u16, size: u32, buf: &mut Vec<u8>| {
        bit_buf |= (code as u32) << bit_cnt;
        bit_cnt += size;
        while bit_cnt >= 8 {
            buf.push((bit_buf & 0xFF) as u8);
            bit_buf >>= 8;
            bit_cnt -= 8;
        }
    };

    let mut dict: HashMap<u32, u16> = HashMap::with_capacity(4096);
    let mut next_code: u16 = 258;
    let mut code_size: u32 = (MIN_CODE_SIZE + 1) as u32;

    push_code(CLEAR_CODE, code_size, &mut out_bytes);
    if let Some(&first) = indices.first() {
        let mut prefix = first as u16;
        for &k in &indices[1..] {
            let key = ((prefix as u32) << 8) | (k as u32);
            if let Some(&code) = dict.get(&key) {
                prefix = code;
            } else {
                push_code(prefix, code_size, &mut out_bytes);
                if next_code < 4096 {
                    dict.insert(key, next_code);
                    if next_code == (1u16 << code_size) && code_size < 12 {
                        code_size += 1;
                    }
                    next_code += 1;
                } else {
                    push_code(CLEAR_CODE, code_size, &mut out_bytes);
                    dict.clear();
                    next_code = 258;
                    code_size = (MIN_CODE_SIZE + 1) as u32;
                }
                prefix = k as u16;
            }
        }
        push_code(prefix, code_size, &mut out_bytes);
    }
    push_code(EOI_CODE, code_size, &mut out_bytes);
    if bit_cnt > 0 {
        out_bytes.push((bit_buf & 0xFF) as u8);
    }

    // Wrap into GIF sub-blocks (max 255 bytes each)
    let mut sub = Vec::with_capacity(out_bytes.len() + out_bytes.len() / 255 + 4);
    sub.push(MIN_CODE_SIZE);
    for chunk in out_bytes.chunks(255) {
        sub.push(chunk.len() as u8);
        sub.extend_from_slice(chunk);
    }
    sub.push(0); // block terminator
    sub
}

pub fn encode_animated_gif(w: u16, h: u16, frames_rgba: &[Vec<u8>], delay_cs: u16) -> Vec<u8> {
    let pal = build_global_palette();
    let mut gif = Vec::with_capacity(w as usize * h as usize * frames_rgba.len() / 3 + 1024);

    // Header + Logical Screen Descriptor (Global Color Table 256 colors)
    gif.extend_from_slice(b"GIF89a");
    gif.extend_from_slice(&w.to_le_bytes());
    gif.extend_from_slice(&h.to_le_bytes());
    gif.push(0b1111_0111); // GCT=1, color res=7, sort=0, size=7 (256)
    gif.push(0);           // bg index
    gif.push(0);           // pixel aspect ratio
    gif.extend_from_slice(&pal);

    // Netscape 2.0 Application Extension (infinite loop)
    gif.extend_from_slice(&[
        0x21, 0xFF, 0x0B,
        b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0',
        0x03, 0x01, 0x00, 0x00, 0x00,
    ]);

    let (wu, hu) = (w as usize, h as usize);
    let mut idx_buf = vec![0u8; wu * hu];
    for rgba in frames_rgba {
        if rgba.len() < wu * hu * 4 { continue; }
        for y in 0..hu {
            let row = y * wu;
            for x in 0..wu {
                let p = (row + x) * 4;
                idx_buf[row + x] = quantize_pixel(rgba[p], rgba[p + 1], rgba[p + 2], x, y);
            }
        }
        // Graphic Control Extension
        gif.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04]);
        gif.extend_from_slice(&delay_cs.to_le_bytes());
        gif.extend_from_slice(&[0x00, 0x00]);
        // Image Descriptor
        gif.push(0x2C);
        gif.extend_from_slice(&0u16.to_le_bytes());
        gif.extend_from_slice(&0u16.to_le_bytes());
        gif.extend_from_slice(&w.to_le_bytes());
        gif.extend_from_slice(&h.to_le_bytes());
        gif.push(0x00); // no local color table
        // LZW Data
        let lzw = lzw_encode_gif(&idx_buf);
        gif.extend_from_slice(&lzw);
    }

    gif.push(0x3B); // GIF trailer
    gif
}

pub fn render_anim_gif(
    engine: &SceneEngine,
    width: u32,
    height: u32,
    frames: u32,
    fps: u32,
    turntable: bool,
) -> Vec<u8> {
    let w = width.clamp(96, 720);
    let h = height.clamp(96, 720);
    let n = frames.clamp(2, 60) as usize;
    let delay_cs = (100 / fps.clamp(4, 30)).max(2) as u16;
    let dur = engine.state.timeline.duration.max(0.1);
    let base_eye = Vec3::from_arr(engine.state.camera.pos);
    let base_tgt = Vec3::from_arr(engine.state.camera.target);
    let rel = base_eye - base_tgt;
    let horiz = (rel.x * rel.x + rel.z * rel.z).sqrt().max(0.2);
    let base_ang = rel.z.atan2(rel.x);

    let slots: Mutex<Vec<Option<Vec<u8>>>> = Mutex::new((0..n).map(|_| None).collect());
    let next_i = std::sync::atomic::AtomicUsize::new(0);
    let threads = thread::available_parallelism().map(|t| t.get()).unwrap_or(4).clamp(1, n.min(12));
    thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let idx = next_i.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if idx >= n { break; }
                let mut snap = engine.snapshot_for_read();
                let u = idx as f32 / n as f32;
                let t = u * dur;
                snap.state.timeline.time = t;
                let (mut eye, tgt, fov) = snap.resolved_camera_at(t);
                if turntable {
                    let ang = base_ang + u * std::f32::consts::TAU;
                    eye = Vec3::new(tgt.x + ang.cos() * horiz, eye.y, tgt.z + ang.sin() * horiz);
                }
                let rgba = render_rgba_with_cam_ex(&snap, w, h, eye, tgt, fov, false, 256, 384);
                if let Ok(mut g) = slots.lock() { g[idx] = Some(rgba); }
            });
        }
    });

    let rendered: Vec<Vec<u8>> = slots.into_inner().unwrap_or_default().into_iter().flatten().collect();
    encode_animated_gif(w as u16, h as u16, &rendered, delay_cs)
}
