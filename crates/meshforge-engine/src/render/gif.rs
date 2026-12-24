// Pure-Rust GIF89a Animated Encoder (0 external deps: Adaptive Median-Cut 256-color palette, Bayer 4x4 dither, LZW, Motion Blur)

use crate::math::Vec3;
use crate::scene::SceneEngine;
use super::{
    apply_impact_frame_rgba, apply_preview_env, compute_timeline_camera, has_scene_vfx,
    is_scene_static_for_turntable, parse_impact_event_arg, prepare_render_scene,
    render_rgba_from_scene, render_rgba_motion_blur_cam, render_rgba_motion_blur_static_scene,
    render_rgba_with_cam_ex,
};

const BAYER4: [[i16; 4]; 4] = [
    [-8, 0, -6, 2],
    [4, -4, 6, -2],
    [-5, 3, -7, 1],
    [7, -1, 5, -3],
];

struct ColorBox {
    cols: Vec<[u8; 3]>,
}

impl ColorBox {
    fn bounds(&self) -> ([u8; 3], [u8; 3]) {
        let mut mn = [255u8; 3];
        let mut mx = [0u8; 3];
        for c in &self.cols {
            for k in 0..3 {
                if c[k] < mn[k] { mn[k] = c[k]; }
                if c[k] > mx[k] { mx[k] = c[k]; }
            }
        }
        (mn, mx)
    }

    fn longest_axis(&self) -> (usize, u8) {
        let (mn, mx) = self.bounds();
        let dr = mx[0] - mn[0];
        let dg = mx[1] - mn[1];
        let db = mx[2] - mn[2];
        if dg >= dr && dg >= db {
            (1, dg)
        } else if dr >= db {
            (0, dr)
        } else {
            (2, db)
        }
    }

    fn average(&self) -> [u8; 3] {
        if self.cols.is_empty() {
            return [0, 0, 0];
        }
        let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
        for c in &self.cols {
            r += c[0] as u64;
            g += c[1] as u64;
            b += c[2] as u64;
        }
        let n = self.cols.len() as u64;
        [(r / n) as u8, (g / n) as u8, (b / n) as u8]
    }
}

/// Build an adaptive 256-color palette via Median-Cut across all rendered frames (dramatically less banding than 6x6x6!).
fn build_adaptive_palette(frames_rgba: &[Vec<u8>]) -> ([u8; 768], Vec<[u8; 3]>) {
    let mut samples: Vec<[u8; 3]> = Vec::with_capacity(32768);
    let total_px: usize = frames_rgba.iter().map(|f| f.len() / 4).sum();
    let step = (total_px / 28000).max(1);
    let mut counter = 0usize;
    for rgba in frames_rgba {
        for px in rgba.chunks_exact(4) {
            if counter % step == 0 {
                samples.push([px[0], px[1], px[2]]);
            }
            counter += 1;
        }
    }

    let mut boxes: Vec<ColorBox> = if samples.is_empty() {
        vec![ColorBox { cols: vec![[0, 0, 0], [255, 255, 255]] }]
    } else {
        vec![ColorBox { cols: samples }]
    };

    while boxes.len() < 256 {
        // Pick box with largest (range * log_count) priority so both vivid accents & smooth gradients get buckets
        let mut best_i = None;
        let mut best_score = 0u64;
        for (i, bx) in boxes.iter().enumerate() {
            if bx.cols.len() < 2 { continue; }
            let (_, span) = bx.longest_axis();
            if span == 0 { continue; }
            let score = (span as u64) * (bx.cols.len() as u64 + 64);
            if score > best_score {
                best_score = score;
                best_i = Some(i);
            }
        }
        let Some(bi) = best_i else { break; };
        let mut bx = boxes.swap_remove(bi);
        let (axis, _) = bx.longest_axis();
        bx.cols.sort_unstable_by_key(|c| c[axis]);
        let mid = bx.cols.len() / 2;
        let right = bx.cols.split_off(mid);
        boxes.push(ColorBox { cols: bx.cols });
        boxes.push(ColorBox { cols: right });
    }

    let mut pal = [0u8; 768];
    let mut entries: Vec<[u8; 3]> = Vec::with_capacity(256);
    for (i, bx) in boxes.iter().take(256).enumerate() {
        let c = bx.average();
        pal[i * 3] = c[0];
        pal[i * 3 + 1] = c[1];
        pal[i * 3 + 2] = c[2];
        entries.push(c);
    }
    while entries.len() < 256 {
        entries.push([0, 0, 0]);
    }
    (pal, entries)
}

/// 5x5x5 RGB lookup cube accelerating nearest-palette mapping to O(1) per pixel.
fn build_palette_lut(entries: &[[u8; 3]]) -> Vec<u8> {
    let mut lut = vec![0u8; 32 * 32 * 32];
    for r5 in 0..32usize {
        let r = (r5 * 255 / 31) as i32;
        for g5 in 0..32usize {
            let g = (g5 * 255 / 31) as i32;
            for b5 in 0..32usize {
                let b = (b5 * 255 / 31) as i32;
                let mut best_i = 0u8;
                let mut best_d = i32::MAX;
                for (i, c) in entries.iter().enumerate() {
                    let dr = r - c[0] as i32;
                    let dg = g - c[1] as i32;
                    let db = b - c[2] as i32;
                    // Perceptual luma-weighted distance
                    let d = dr * dr * 3 + dg * dg * 6 + db * db * 2;
                    if d < best_d {
                        best_d = d;
                        best_i = i as u8;
                    }
                }
                lut[(r5 << 10) | (g5 << 5) | b5] = best_i;
            }
        }
    }
    lut
}

#[inline]
fn quantize_pixel_lut(lut: &[u8], r: u8, g: u8, b: u8, x: usize, y: usize) -> u8 {
    let d = BAYER4[y & 3][x & 3] as i32;
    let qr = ((r as i32 + d).clamp(0, 255) >> 3) as usize;
    let qg = ((g as i32 + d).clamp(0, 255) >> 3) as usize;
    let qb = ((b as i32 + d).clamp(0, 255) >> 3) as usize;
    lut[(qr << 10) | (qg << 5) | qb]
}

fn lzw_encode_gif(indices: &[u8]) -> Vec<u8> {
    const MIN_CODE_SIZE: u8 = 8;
    const CLEAR_CODE: u16 = 256;
    const EOI_CODE: u16 = 257;
    const TABLE_SIZE: usize = 8192;
    const TABLE_MASK: usize = TABLE_SIZE - 1;
    const EMPTY: u32 = u32::MAX;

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

    let mut keys = [EMPTY; TABLE_SIZE];
    let mut vals = [0u16; TABLE_SIZE];
    let mut next_code: u16 = 258;
    let mut code_size: u32 = (MIN_CODE_SIZE + 1) as u32;

    push_code(CLEAR_CODE, code_size, &mut out_bytes);
    if let Some(&first) = indices.first() {
        let mut prefix = first as u16;
        for &k in &indices[1..] {
            let key = ((prefix as u32) << 8) | (k as u32);
            let mut slot = ((key.wrapping_mul(0x9E37_79B1)) >> 19) as usize & TABLE_MASK;
            let mut found = None;
            loop {
                let tk = keys[slot];
                if tk == key {
                    found = Some(vals[slot]);
                    break;
                }
                if tk == EMPTY {
                    break;
                }
                slot = (slot + 1) & TABLE_MASK;
            }
            if let Some(code) = found {
                prefix = code;
            } else {
                push_code(prefix, code_size, &mut out_bytes);
                if next_code < 4096 {
                    keys[slot] = key;
                    vals[slot] = next_code;
                    if next_code == (1u16 << code_size) && code_size < 12 {
                        code_size += 1;
                    }
                    next_code += 1;
                } else {
                    push_code(CLEAR_CODE, code_size, &mut out_bytes);
                    keys.fill(EMPTY);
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

    let mut sub = Vec::with_capacity(out_bytes.len() + out_bytes.len() / 255 + 4);
    sub.push(MIN_CODE_SIZE);
    for chunk in out_bytes.chunks(255) {
        sub.push(chunk.len() as u8);
        sub.extend_from_slice(chunk);
    }
    sub.push(0);
    sub
}

pub fn encode_animated_gif(w: u16, h: u16, frames_rgba: &[Vec<u8>], delay_cs: u16) -> Vec<u8> {
    let (pal, entries) = build_adaptive_palette(frames_rgba);
    let lut = build_palette_lut(&entries);
    let mut gif = Vec::with_capacity(w as usize * h as usize * frames_rgba.len() / 3 + 1024);

    // Header + Logical Screen Descriptor (Global Color Table 256 adaptive colors)
    gif.extend_from_slice(b"GIF89a");
    gif.extend_from_slice(&w.to_le_bytes());
    gif.extend_from_slice(&h.to_le_bytes());
    gif.push(0b1111_0111); // GCT=1, color res=7, sort=0, size=7 (256)
    gif.push(0);
    gif.push(0);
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
                idx_buf[row + x] = quantize_pixel_lut(&lut, rgba[p], rgba[p + 1], rgba[p + 2], x, y);
            }
        }
        gif.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04]);
        gif.extend_from_slice(&delay_cs.to_le_bytes());
        gif.extend_from_slice(&[0x00, 0x00]);
        gif.push(0x2C);
        gif.extend_from_slice(&0u16.to_le_bytes());
        gif.extend_from_slice(&0u16.to_le_bytes());
        gif.extend_from_slice(&w.to_le_bytes());
        gif.extend_from_slice(&h.to_le_bytes());
        gif.push(0x00);
        let lzw = lzw_encode_gif(&idx_buf);
        gif.extend_from_slice(&lzw);
    }

    gif.push(0x3B);
    gif
}

#[allow(dead_code)]
pub fn render_anim_gif(
    engine: &SceneEngine,
    width: u32,
    height: u32,
    frames: u32,
    fps: u32,
    turntable: bool,
) -> Vec<u8> {
    render_anim_gif_ex(engine, width, height, frames, fps, turntable, false)
}

pub struct GifOptions {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub fps: u32,
    pub turntable: bool,
    pub motion_blur: bool,
    pub camera: String,
    pub bg: Option<String>,
    pub grid: bool,
}

impl Default for GifOptions {
    fn default() -> Self {
        Self {
            width: 360,
            height: 270,
            frames: 24,
            fps: 24,
            turntable: false,
            motion_blur: false,
            camera: "current".into(),
            bg: None,
            grid: false,
        }
    }
}

pub fn render_anim_gif_ex(
    engine: &SceneEngine,
    width: u32,
    height: u32,
    frames: u32,
    fps: u32,
    turntable: bool,
    motion_blur: bool,
) -> Vec<u8> {
    render_anim_gif_opts(engine, &GifOptions {
        width, height, frames, fps, turntable, motion_blur, ..Default::default()
    })
}

pub fn render_anim_gif_opts(engine: &SceneEngine, opts: &GifOptions) -> Vec<u8> {
    let w = opts.width.clamp(96, 960);
    let h = opts.height.clamp(96, 960);
    let n = opts.frames.clamp(2, 128) as usize;
    let fps_c = opts.fps.clamp(4, 30);
    let delay_cs = (100 / fps_c).max(2) as u16;
    let dur = engine.state.timeline.duration.max(0.1);
    let frame_dt = dur / n.max(1) as f32;
    let shutter_dt = (0.45 / fps_c as f32).min(dur * 0.15);
    let sample_ts = [0.0, dur * 0.35, dur * 0.7, dur];
    let cam_ov = compute_timeline_camera(engine, &opts.camera, &sample_ts);
    let base_eye = cam_ov.map(|c| c.0).unwrap_or_else(|| Vec3::from_arr(engine.state.camera.pos));
    let base_tgt = cam_ov.map(|c| c.1).unwrap_or_else(|| Vec3::from_arr(engine.state.camera.target));
    let rel = base_eye - base_tgt;
    let horiz = (rel.x * rel.x + rel.z * rel.z).sqrt().max(0.2);
    let base_ang = rel.z.atan2(rel.x);
    let show_grid = opts.grid || opts.camera != "current" || has_scene_vfx(engine);
    let bg_ref = opts.bg.as_deref();

    let mut slots: Vec<Option<Vec<u8>>> = vec![None; n];
    let static_turntable = opts.turntable && is_scene_static_for_turntable(engine);
    if static_turntable {
        let mut base_snap = engine.snapshot_for_read();
        apply_preview_env(&mut base_snap, bg_ref, show_grid);
        if let Some((oe, ot, ofov)) = cam_ov {
            base_snap.state.camera.pos = oe.to_arr();
            base_snap.state.camera.target = ot.to_arr();
            base_snap.state.camera.fov = ofov;
        }
        let fov = base_snap.state.camera.fov;
        let scene = prepare_render_scene(&base_snap, 256, 384);
        for (idx, slot) in slots.iter_mut().enumerate() {
            let u = idx as f32 / n as f32;
            let t = u * dur;
            let rgba = if opts.motion_blur {
                render_rgba_motion_blur_static_scene(
                    &base_snap, &scene, w, h, t, shutter_dt, 3, base_eye, base_tgt, fov, base_ang, horiz, dur,
                )
            } else {
                let ang = base_ang + u * std::f32::consts::TAU;
                let eye = Vec3::new(base_tgt.x + ang.cos() * horiz, base_eye.y, base_tgt.z + ang.sin() * horiz);
                render_rgba_from_scene(&base_snap, &scene, w, h, eye, base_tgt, fov, false)
            };
            *slot = Some(rgba);
        }
    } else {
        // Sequential per-frame loop (each frame already runs multi-threaded strip/post rasterization):
        // eliminates N-way PreparedRenderScene + framebuffer RAM spikes during animated GIF export!
        let mut snap = engine.snapshot_for_read();
        apply_preview_env(&mut snap, bg_ref, show_grid);
        if let Some((oe, ot, ofov)) = cam_ov {
            snap.state.camera.pos = oe.to_arr();
            snap.state.camera.target = ot.to_arr();
            snap.state.camera.fov = ofov;
        }
        let base_cam = snap.state.camera.clone();
        for (idx, slot) in slots.iter_mut().enumerate() {
            snap.state.camera = base_cam.clone();
            let u = idx as f32 / n as f32;
            let t = u * dur;
            let mut rgba = if opts.motion_blur {
                render_rgba_motion_blur_cam(&mut snap, w, h, t, shutter_dt, 3, opts.turntable, base_ang, horiz, dur, 256, 384)
            } else {
                snap.state.timeline.time = t;
                let (mut eye, tgt, fov, roll) = snap.resolved_camera_full_at(t);
                snap.state.camera.roll = roll;
                if opts.turntable {
                    let ang = base_ang + u * std::f32::consts::TAU;
                    eye = Vec3::new(tgt.x + ang.cos() * horiz, eye.y, tgt.z + ang.sin() * horiz);
                }
                render_rgba_with_cam_ex(&snap, w, h, eye, tgt, fov, false, 256, 384)
            };
            // Apply real impact_frame flash synchronized with timeline in GIF preview!
            if let Some(c) = snap.active_clip() {
                for ev in &c.events {
                    if ev.name.eq_ignore_ascii_case("impact_frame") {
                        let (hex, idur) = parse_impact_event_arg(&ev.arg);
                        let tol = idur.max(frame_dt * 0.55);
                        if t >= ev.time - frame_dt * 0.25 && t <= ev.time + tol {
                            apply_impact_frame_rgba(&mut rgba, w as usize, h as usize, hex);
                            break;
                        }
                    }
                }
            }
            *slot = Some(rgba);
        }
    }

    let rendered: Vec<Vec<u8>> = slots.into_iter().flatten().collect();
    encode_animated_gif(w as u16, h as u16, &rendered, delay_cs)
}
