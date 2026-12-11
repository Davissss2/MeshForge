use std::thread;

use crate::textures::encode_png;
use super::eval::{
    eval_bolt_row, eval_prepared_pixel, prepare_vfx_layers, srgb_lut, tonemap_u8_lut,
    BoltRowCache, PreparedVfxLayer, VfxPattern,
};
use super::VfxStack;

/// Flipbook output format:
/// - `NeutralRgba` (default): Pure neutral `#FFFFFF` mask on true transparent RGBA (ideal for Roblox ParticleEmitter tinting).
/// - `NeutralBlack`: Pure neutral `#FFFFFF` luminance over pure `#000000` black (ideal for additive shaders).
/// - `ColorRgba`: HDR colored VFX over true transparent RGBA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipbookMode {
    NeutralRgba,
    NeutralBlack,
    ColorRgba,
}

impl FlipbookMode {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "neutral_black" | "black" | "additive_black" => Self::NeutralBlack,
            "color_rgba" | "color" | "colored" => Self::ColorRgba,
            _ => Self::NeutralRgba,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipbookStyle {
    Default,
    AnimeSakuga,
}

impl FlipbookStyle {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "anime_sakuga" | "sakuga" | "anime" | "clean" => Self::AnimeSakuga,
            _ => Self::Default,
        }
    }
}

/// Cell edge-masking mode for flipbooks:
/// - `Radial` (default): circular feather reaching 0 before all 4 cell borders (ideal for particles/fireballs/rings).
/// - `Linear`: soft top/bottom V-feather keeping full horizontal U reach (ideal for beams, trails, ribbons, slashes).
/// - `None`: unmasked cell (ideal for seamless tiling sheets).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipbookMask {
    Radial,
    Linear,
    None,
}

#[allow(dead_code)]
impl FlipbookMask {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "linear" | "beam" | "ribbon" | "trail" | "slash" => Self::Linear,
            "none" | "tile" | "off" => Self::None,
            _ => Self::Radial,
        }
    }
}

#[inline]
fn cell_edge_mask(u: f32, v: f32, mask: FlipbookMask) -> f32 {
    match mask {
        FlipbookMask::None => 1.0,
        FlipbookMask::Linear => {
            let dv = (v - 0.5).abs() * 2.0;
            let e = 1.0 - ((dv - 0.72) / 0.24).clamp(0.0, 1.0);
            e * e * (3.0 - 2.0 * e)
        }
        FlipbookMask::Radial => {
            let rad = ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.0);
            let e_lin = 1.0 - ((rad - 0.68) / 0.25).clamp(0.0, 1.0);
            e_lin * e_lin * (3.0 - 2.0 * e_lin)
        }
    }
}

#[inline]
fn write_flipbook_pixel(
    dst: &mut [u8],
    rgb: [f32; 3],
    a: f32,
    edge_mask: f32,
    mode: FlipbookMode,
    style: FlipbookStyle,
    lut: &[u8; 4097],
) {
    let lum = (rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114).max(0.0);
    let lum_boost = (lum * 1.18).max(0.0);
    let lum_tm = ((lum_boost * (2.51 * lum_boost + 0.03)) / (lum_boost * (2.43 * lum_boost + 0.59) + 0.14)).clamp(0.0, 1.0);
    let mut mask = (lum_tm.powf(0.86).max(a * 0.90) * edge_mask).clamp(0.0, 1.0);
    if style == FlipbookStyle::AnimeSakuga {
        let t = ((mask - 0.16) / 0.42).clamp(0.0, 1.0);
        mask = t * t * (3.0 - 2.0 * t);
    }
    let mask_u8 = (mask * 255.0).round() as u8;
    match mode {
        FlipbookMode::NeutralRgba => {
            if mask_u8 == 0 {
                dst[0] = 0; dst[1] = 0; dst[2] = 0; dst[3] = 0;
            } else {
                dst[0] = 255; dst[1] = 255; dst[2] = 255; dst[3] = mask_u8;
            }
        }
        FlipbookMode::NeutralBlack => {
            dst[0] = mask_u8; dst[1] = mask_u8; dst[2] = mask_u8; dst[3] = 255;
        }
        FlipbookMode::ColorRgba => {
            if mask_u8 == 0 {
                dst[0] = 0; dst[1] = 0; dst[2] = 0; dst[3] = 0;
            } else {
                dst[0] = tonemap_u8_lut(rgb[0], lut);
                dst[1] = tonemap_u8_lut(rgb[1], lut);
                dst[2] = tonemap_u8_lut(rgb[2], lut);
                dst[3] = mask_u8;
            }
        }
    }
}

struct LoopFrameSample {
    t_a: f32,
    layers_a: Vec<PreparedVfxLayer>,
    t_b: f32,
    layers_b: Vec<PreparedVfxLayer>,
    blend_b: f32,
}

fn prepare_loop_frames(stack: &VfxStack, total_frames: usize, dur: f32, style: FlipbookStyle) -> Vec<LoopFrameSample> {
    let is_dissolve_oneshot = style != FlipbookStyle::AnimeSakuga
        && stack.layers.iter().any(|l| l.erode >= 0.65 && l.dur > 0.001 && l.fade_out >= 0.25);
    let is_progressive = stack.layers.iter().any(|l| l.start > 0.01 || (l.dur > 0.001 && l.fade_out > 0.05));
    (0..total_frames)
        .map(|f| {
            let p = f as f32 / total_frames as f32;
            if is_dissolve_oneshot {
                let last_idx = total_frames.saturating_sub(1);
                if total_frames >= 4 && f == last_idx {
                    return LoopFrameSample {
                        t_a: dur, layers_a: Vec::new(), t_b: dur, layers_b: Vec::new(), blend_b: 0.0,
                    };
                }
                let frac = f as f32 / (last_idx.max(1)) as f32;
                let t = (0.055 + frac * 0.945) * dur;
                LoopFrameSample {
                    t_a: t, layers_a: prepare_vfx_layers(stack, t), t_b: t, layers_b: Vec::new(), blend_b: 0.0,
                }
            } else if is_progressive || style == FlipbookStyle::AnimeSakuga {
                let frac = (f as f32 + 0.35) / total_frames.max(1) as f32;
                let t = (frac * 0.92 + 0.04) * dur;
                LoopFrameSample {
                    t_a: t, layers_a: prepare_vfx_layers(stack, t), t_b: t, layers_b: Vec::new(), blend_b: 0.0,
                }
            } else {
                let w = p * p * (3.0 - 2.0 * p);
                let t_a = (p + 1.0) * dur;
                let t_b = p * dur;
                LoopFrameSample {
                    t_a,
                    layers_a: prepare_vfx_layers(stack, t_a),
                    t_b,
                    layers_b: prepare_vfx_layers(stack, t_b),
                    blend_b: w,
                }
            }
        })
        .collect()
}

#[inline]
fn eval_loop_pixel(
    fr: &LoopFrameSample,
    bolts_a: &[Option<BoltRowCache>],
    bolts_b: &[Option<BoltRowCache>],
    u: f32,
    v: f32,
) -> ([f32; 3], f32) {
    let (rgb_a, a_a) = eval_prepared_pixel(&fr.layers_a, bolts_a, u, v, fr.t_a);
    if fr.blend_b <= 1e-4 || fr.layers_b.is_empty() {
        return (rgb_a, a_a);
    }
    let (rgb_b, a_b) = eval_prepared_pixel(&fr.layers_b, bolts_b, u, v, fr.t_b);
    let wb = fr.blend_b;
    let wa = 1.0 - wb;
    (
        [
            rgb_a[0] * wa + rgb_b[0] * wb,
            rgb_a[1] * wa + rgb_b[1] * wb,
            rgb_a[2] * wa + rgb_b[2] * wb,
        ],
        (a_a * wa + a_b * wb).clamp(0.0, 1.0),
    )
}

#[allow(dead_code)]
pub fn render_vfx_flipbook_png(stack: &VfxStack, cols: u32, rows: u32, cell_res: u32, duration: f32) -> Vec<u8> {
    render_vfx_flipbook_png_ex(stack, cols, rows, cell_res, duration, FlipbookMode::NeutralRgba)
}

#[allow(dead_code)]
pub fn render_vfx_flipbook_png_ex(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
) -> Vec<u8> {
    render_vfx_flipbook_png_styled(stack, cols, rows, cell_res, duration, mode, FlipbookStyle::Default)
}

pub fn render_vfx_flipbook_png_styled(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
    style: FlipbookStyle,
) -> Vec<u8> {
    render_vfx_flipbook_png_masked(stack, cols, rows, cell_res, duration, mode, style, FlipbookMask::Radial)
}

pub fn render_vfx_flipbook_rgba_ex(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
) -> (u32, u32, Vec<u8>) {
    render_vfx_flipbook_rgba_masked(stack, cols, rows, cell_res, duration, mode, FlipbookStyle::Default, FlipbookMask::Radial)
}

pub fn render_vfx_flipbook_rgba_masked(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
    style: FlipbookStyle,
    mask: FlipbookMask,
) -> (u32, u32, Vec<u8>) {
    let cols = cols.clamp(1, 8) as usize;
    let rows = rows.clamp(1, 8) as usize;
    let cell = cell_res.clamp(32, 256) as usize;
    let total_w = cols * cell;
    let total_h = rows * cell;
    let total_frames = (cols * rows).max(1);
    let dur = duration.max(0.2);

    let lut = srgb_lut();
    let inv_cell = 1.0 / cell as f32;
    let mut atlas = vec![0u8; total_w * total_h * 4];
    let frame_samples = prepare_loop_frames(stack, total_frames, dur, style);
    let fs_ref = &frame_samples;

    let cell_row_bytes = cell * total_w * 4;
    thread::scope(|scope| {
        for (ry, strip) in atlas.chunks_mut(cell_row_bytes).enumerate() {
            scope.spawn(move || {
                for cx_idx in 0..cols {
                    let f = ry * cols + cx_idx;
                    let fr = &fs_ref[f];
                    let cx = cx_idx * cell;
                    let mut bolts_a: Vec<Option<BoltRowCache>> = vec![None; fr.layers_a.len()];
                    let mut bolts_b: Vec<Option<BoltRowCache>> = vec![None; fr.layers_b.len()];
                    for y in 0..cell {
                        let v = (y as f32 + 0.5) * inv_cell;
                        for (li, l) in fr.layers_a.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolts_a[li] = Some(eval_bolt_row(l, v, fr.t_a)); }
                        }
                        for (li, l) in fr.layers_b.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolts_b[li] = Some(eval_bolt_row(l, v, fr.t_b)); }
                        }
                        let row_off = y * total_w;
                        for x in 0..cell {
                            let u = (x as f32 + 0.5) * inv_cell;
                            let (rgb, a) = eval_loop_pixel(fr, &bolts_a, &bolts_b, u, v);
                            let edge_mask = cell_edge_mask(u, v, mask);
                            let dst = (row_off + cx + x) * 4;
                            write_flipbook_pixel(&mut strip[dst..dst + 4], rgb, a, edge_mask, mode, style, lut);
                        }
                    }
                }
            });
        }
    });
    (total_w as u32, total_h as u32, atlas)
}

pub fn render_vfx_flipbook_png_masked(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
    style: FlipbookStyle,
    mask: FlipbookMask,
) -> Vec<u8> {
    let (w, h, atlas) = render_vfx_flipbook_rgba_masked(stack, cols, rows, cell_res, duration, mode, style, mask);
    encode_png(w, h, &atlas)
}

pub fn render_vfx_flipbook_maps(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    render_vfx_flipbook_maps_ex(stack, cols, rows, cell_res, duration, FlipbookMode::NeutralRgba)
}

pub fn render_vfx_flipbook_maps_ex(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    render_vfx_flipbook_maps_styled(stack, cols, rows, cell_res, duration, mode, FlipbookStyle::Default)
}

pub fn render_vfx_flipbook_maps_styled(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
    style: FlipbookStyle,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    render_vfx_flipbook_maps_masked(stack, cols, rows, cell_res, duration, mode, style, FlipbookMask::Radial)
}

pub fn render_vfx_flipbook_maps_masked(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
    mode: FlipbookMode,
    style: FlipbookStyle,
    mask: FlipbookMask,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let cols = cols.clamp(1, 8) as usize;
    let rows = rows.clamp(1, 8) as usize;
    let cell = cell_res.clamp(32, 256) as usize;
    let total_w = cols * cell;
    let total_h = rows * cell;
    let total_frames = (cols * rows).max(1);
    let dur = duration.max(0.2);
    let dt = dur / total_frames as f32;
    let lut = srgb_lut();
    let inv_cell = 1.0 / cell as f32;

    let mut albedo = vec![0u8; total_w * total_h * 4];
    let mut normal = vec![0u8; total_w * total_h * 4];
    let mut motion = vec![0u8; total_w * total_h * 4];

    let frame_samples = prepare_loop_frames(stack, total_frames, dur, style);
    let fs_ref = &frame_samples;

    let cell_row_bytes = cell * total_w * 4;
    thread::scope(|scope| {
        for (ry, ((alb_strip, nrm_strip), mot_strip)) in albedo
            .chunks_mut(cell_row_bytes)
            .zip(normal.chunks_mut(cell_row_bytes))
            .zip(motion.chunks_mut(cell_row_bytes))
            .enumerate()
        {
            scope.spawn(move || {
                let mut height_buf = vec![0.0f32; cell * cell];
                let mut next_h_buf = vec![0.0f32; cell * cell];
                for cx_idx in 0..cols {
                    let f = ry * cols + cx_idx;
                    let f_next = (f + 1) % total_frames;
                    let fr = &fs_ref[f];
                    let fr_next = &fs_ref[f_next];
                    let cx = cx_idx * cell;
                    let mut bolts_a: Vec<Option<BoltRowCache>> = vec![None; fr.layers_a.len()];
                    let mut bolts_b: Vec<Option<BoltRowCache>> = vec![None; fr.layers_b.len()];
                    let mut bolts_na: Vec<Option<BoltRowCache>> = vec![None; fr_next.layers_a.len()];
                    let mut bolts_nb: Vec<Option<BoltRowCache>> = vec![None; fr_next.layers_b.len()];

                    for y in 0..cell {
                        let v = (y as f32 + 0.5) * inv_cell;
                        for (li, l) in fr.layers_a.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolts_a[li] = Some(eval_bolt_row(l, v, fr.t_a)); }
                        }
                        for (li, l) in fr.layers_b.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolts_b[li] = Some(eval_bolt_row(l, v, fr.t_b)); }
                        }
                        for (li, l) in fr_next.layers_a.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolts_na[li] = Some(eval_bolt_row(l, v, fr_next.t_a)); }
                        }
                        for (li, l) in fr_next.layers_b.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolts_nb[li] = Some(eval_bolt_row(l, v, fr_next.t_b)); }
                        }
                        let row_off = y * total_w;
                        for x in 0..cell {
                            let u = (x as f32 + 0.5) * inv_cell;
                            let (rgb, a) = eval_loop_pixel(fr, &bolts_a, &bolts_b, u, v);
                            let (rgb2, a2) = eval_loop_pixel(fr_next, &bolts_na, &bolts_nb, u, v);
                            let edge_mask = cell_edge_mask(u, v, mask);
                            let lum = (rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114).clamp(0.0, 2.5) * 0.5 + a * 0.5;
                            let lum2 = (rgb2[0] * 0.299 + rgb2[1] * 0.587 + rgb2[2] * 0.114).clamp(0.0, 2.5) * 0.5 + a2 * 0.5;
                            height_buf[y * cell + x] = lum * edge_mask;
                            next_h_buf[y * cell + x] = lum2 * edge_mask;

                            let dst = (row_off + cx + x) * 4;
                            write_flipbook_pixel(&mut alb_strip[dst..dst + 4], rgb, a, edge_mask, mode, style, lut);
                        }
                    }

                    let mut pan_hint = [0.0f32; 2];
                    let mut pan_cnt = 0.0f32;
                    for l in &stack.layers {
                        if l.enabled && l.blend != "mul" && l.blend != "distort" {
                            pan_hint[0] += l.pan[0] * dt;
                            pan_hint[1] += l.pan[1] * dt;
                            pan_cnt += 1.0;
                        }
                    }
                    if pan_cnt > 0.0 {
                        pan_hint[0] /= pan_cnt;
                        pan_hint[1] /= pan_cnt;
                    }

                    for y in 0..cell {
                        let ym = y.saturating_sub(1);
                        let yp = (y + 1).min(cell - 1);
                        let row_off = y * total_w;
                        for x in 0..cell {
                            let xm = x.saturating_sub(1);
                            let xp = (x + 1).min(cell - 1);
                            let gx = height_buf[y * cell + xp] - height_buf[y * cell + xm];
                            let gy = height_buf[yp * cell + x] - height_buf[ym * cell + x];
                            let nx = -gx * 2.4;
                            let ny = -gy * 2.4;
                            let nz = 1.0f32;
                            let inv_l = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
                            let dst = (row_off + cx + x) * 4;
                            nrm_strip[dst] = ((nx * inv_l * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                            nrm_strip[dst + 1] = ((ny * inv_l * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                            nrm_strip[dst + 2] = ((nz * inv_l * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                            nrm_strip[dst + 3] = 255;

                            let dh = next_h_buf[y * cell + x] - height_buf[y * cell + x];
                            let g2 = gx * gx + gy * gy + 0.08;
                            let vx = (-dh * gx / g2 + pan_hint[0] * 0.5).clamp(-1.0, 1.0);
                            let vy = (-dh * gy / g2 + pan_hint[1] * 0.5).clamp(-1.0, 1.0);
                            mot_strip[dst] = ((vx * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                            mot_strip[dst + 1] = ((vy * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                            mot_strip[dst + 2] = 128;
                            mot_strip[dst + 3] = 255;
                        }
                    }
                }
            });
        }
    });
    (
        encode_png(total_w as u32, total_h as u32, &albedo),
        encode_png(total_w as u32, total_h as u32, &normal),
        encode_png(total_w as u32, total_h as u32, &motion),
    )
}
