mod eval;
mod noise;
mod prep_vfx;
mod templates;

pub use prep_vfx::{run_prep_vfx, PrepVfxOptions};
pub use templates::vfx_template_stack;
use eval::{eval_bolt_row, eval_prepared_pixel, prepare_vfx_layers, srgb_lut, tonemap_u8_lut, BoltRowCache, PreparedVfxLayer, VfxPattern};

use serde::{Deserialize, Serialize};
use std::thread;
use crate::textures::encode_png;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VfxLayer {
    pub id: String,
    pub pattern: String, // fbm|voronoi|cracks|ridged|ring|radial|slash|swirl|flames|sparks|bolt|rune|trail|smoke|caustic|plasma|starburst|hex|gradient|scanline
    pub blend: String,   // add|alpha|mul|screen|erode|distort
    pub c1: String,
    pub c2: String,
    #[serde(default)]
    pub c3: Option<String>, // optional 3rd high-energy color stop
    #[serde(default)]
    pub blackbody: bool,    // physical temperature color ramp (ember -> orange -> yellow -> white)
    #[serde(default)]
    pub tile: bool,         // seamless periodic U tiling (zero seam on domes/cones/beams)
    pub scale: [f32; 2],
    pub pan: [f32; 2],
    pub rot: f32, // degrees/sec
    pub polar: bool,
    pub warp: f32,
    pub start: f32,     // start delay in seconds
    pub dur: f32,       // active duration in seconds (0 = always on)
    pub interval: f32,  // repeat interval in seconds (0 = continuous / stack loop)
    pub fade_in: f32,   // 0..0.5 fraction of dur
    pub fade_out: f32,  // 0..0.5 fraction of dur
    pub erode: f32,     // 0..1 animated dissolve over lifetime
    pub edge_glow: f32, // 0..2 bright HDR rim along dissolve cutoff
    pub intensity: f32, // HDR emission multiplier
    pub opacity: f32,   // 0..1 layer weight
    pub seed: i32,
    pub enabled: bool,
}

impl VfxLayer {
    pub fn default_for(id: &str, pattern: &str) -> Self {
        let p = pattern.to_lowercase();
        let (c1, c2, blend, pan, scale, polar, erode, edge_glow, intensity) = match p.as_str() {
            "flames" | "fire" => ("#ff3300", "#ffee77", "add", [0.0, -0.85], [3.0, 2.0], false, 0.35, 0.9, 2.4),
            "voronoi" | "cells" => ("#0055ff", "#66ffff", "add", [0.2, -0.35], [4.0, 4.0], false, 0.2, 0.6, 2.2),
            "ridged" | "lightning" => ("#3388ff", "#ffffff", "add", [0.4, -0.6], [4.0, 3.0], false, 0.25, 1.0, 3.0),
            "ring" | "shockwave" => ("#ff6600", "#fff4bb", "add", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.5, 2.8),
            "radial" | "glow" => ("#ff5500", "#ffffff", "mul", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.0, 1.4),
            "slash" | "arc" => ("#00aaff", "#e0ffff", "add", [0.85, 0.0], [2.0, 1.0], false, 0.55, 1.2, 2.8),
            "swirl" | "vortex" => ("#7722ff", "#00f0ff", "add", [0.0, -0.5], [3.0, 2.0], true, 0.15, 0.4, 2.4),
            "sparks" | "stars" => ("#ff8800", "#ffffdd", "add", [0.15, -0.9], [6.0, 6.0], false, 0.25, 0.5, 3.2),
            "bolt" | "arc_bolt" => ("#2266ff", "#ffffff", "add", [0.2, -1.8], [3.0, 2.0], false, 0.15, 1.4, 3.8),
            "rune" | "magic_circle" => ("#6622ff", "#66ffff", "add", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.8, 2.8),
            "trail" => ("#0088ff", "#ffffff", "add", [1.4, 0.0], [3.0, 1.5], false, 0.65, 1.6, 3.4),
            "smoke" | "cloud" => ("#181822", "#686278", "alpha", [0.15, -0.55], [3.2, 3.2], false, 0.45, 0.0, 1.1),
            "caustic" => ("#0066cc", "#88ffff", "add", [0.3, -0.5], [5.0, 5.0], false, 0.2, 0.7, 2.5),
            "cracks" | "shatter" => ("#ff3300", "#ffee88", "add", [0.0, 0.0], [5.0, 5.0], false, 0.3, 1.2, 2.9),
            "plasma" => ("#4400ff", "#00f4ff", "add", [0.35, -0.65], [3.5, 3.5], false, 0.2, 0.8, 2.8),
            "starburst" | "nova" => ("#ffaa22", "#ffffff", "add", [0.0, 0.0], [8.0, 1.0], false, 0.15, 0.9, 3.2),
            "hex" => ("#00aaff", "#88ffff", "add", [0.0, 0.0], [6.0, 6.0], false, 0.0, 0.4, 2.2),
            "scanline" => ("#00ffaa", "#ffffff", "mul", [0.0, -0.4], [1.0, 16.0], false, 0.0, 0.0, 1.2),
            "gradient" => ("#000000", "#ffffff", "mul", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.0, 1.0),
            _ => ("#ff4400", "#ffdd66", "add", [0.25, -0.45], [3.0, 3.0], false, 0.2, 0.5, 2.0),
        };
        let is_fire = matches!(p.as_str(), "flames" | "fire");
        Self {
            id: id.to_string(),
            pattern: p,
            blend: blend.to_string(),
            c1: c1.to_string(),
            c2: c2.to_string(),
            c3: None,
            blackbody: is_fire,
            tile: false,
            scale: scale,
            pan,
            rot: 0.0,
            polar,
            warp: 0.15,
            start: 0.0,
            dur: 0.0,
            interval: 0.0,
            fade_in: 0.12,
            fade_out: 0.25,
            erode,
            edge_glow,
            intensity,
            opacity: 1.0,
            seed: 1,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VfxStack {
    pub id: String,
    pub blend: String, // "add" | "alpha"
    pub duration: f32,
    pub layers: Vec<VfxLayer>,
}

impl VfxStack {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            blend: "add".to_string(),
            duration: 2.4,
            layers: Vec::new(),
        }
    }
}

pub struct VfxFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub hdr_emissive: Vec<[f32; 3]>,
}


pub fn evaluate_vfx_frame(stack: &VfxStack, t: f32, res: u32) -> VfxFrame {
    let size = res.clamp(32, 1024) as usize;
    let mut rgba = vec![0u8; size * size * 4];
    let mut hdr = vec![[0.0f32; 3]; size * size];
    let layers = prepare_vfx_layers(stack, t);
    let layers_ref = &layers;
    let lut = srgb_lut();
    let max_t = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let threads = max_t.min((size * size / 4096).max(1));
    let rows_per = (size + threads - 1) / threads;
    let inv_size = 1.0 / size as f32;

    thread::scope(|scope| {
        let mut y0 = 0usize;
        for (rgba_band, hdr_band) in rgba.chunks_mut(rows_per * size * 4).zip(hdr.chunks_mut(rows_per * size)) {
            let start_y = y0;
            let band_h = hdr_band.len() / size;
            y0 += band_h;
            scope.spawn(move || {
                let mut bolt_rows: Vec<Option<BoltRowCache>> = vec![None; layers_ref.len()];
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let v = (y as f32 + 0.5) * inv_size;
                    for (li, l) in layers_ref.iter().enumerate() {
                        if matches!(l.pattern, VfxPattern::Bolt) {
                            bolt_rows[li] = Some(eval_bolt_row(l, v, t));
                        }
                    }
                    for x in 0..size {
                        let u = (x as f32 + 0.5) * inv_size;
                        let (rgb, a) = eval_prepared_pixel(layers_ref, &bolt_rows, u, v, t);
                        let p = ly * size + x;
                        hdr_band[p] = rgb;
                        let o = p * 4;
                        rgba_band[o] = tonemap_u8_lut(rgb[0], lut);
                        rgba_band[o + 1] = tonemap_u8_lut(rgb[1], lut);
                        rgba_band[o + 2] = tonemap_u8_lut(rgb[2], lut);
                        rgba_band[o + 3] = (a * 255.0).round() as u8;
                    }
                }
            });
        }
    });

    VfxFrame {
        width: size as u32,
        height: size as u32,
        rgba,
        hdr_emissive: hdr,
    }
}

pub fn render_vfx_preview_png(stack: &VfxStack, t: f32, res: u32) -> Vec<u8> {
    let frame = evaluate_vfx_frame(stack, t, res);
    encode_png(frame.width, frame.height, &frame.rgba)
}

pub fn render_vfx_layer_png(layer: &VfxLayer, t: f32, res: u32) -> Vec<u8> {
    let mut tmp = VfxStack::new("preview");
    let mut l = layer.clone();
    l.enabled = true;
    if l.blend == "mul" || l.blend == "mask" || l.blend == "erode" || l.blend == "distort" {
        l.blend = "alpha".into();
    }
    tmp.layers.push(l);
    render_vfx_preview_png(&tmp, t, res)
}

/// Flipbook output format:
/// - `NeutralRgba` (default): Pure neutral `#FFFFFF` mask on true transparent RGBA (0 opaque white background, ideal for Roblox ParticleEmitter tinting).
/// - `NeutralBlack`: Pure neutral `#FFFFFF` luminance over pure `#000000` black (ideal for additive shaders).
/// - `ColorRgba`: HDR colored VFX over true transparent RGBA (0 opaque background).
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

#[inline]
fn radial_cell_mask(u: f32, v: f32) -> f32 {
    let rad = ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.0);
    // Fills 65-75% of the cell cleanly before feathering smoothly to 0 at cell border (0 hard square edges)
    let e_lin = 1.0 - ((rad - 0.72) / 0.26).clamp(0.0, 1.0);
    e_lin * e_lin * (3.0 - 2.0 * e_lin)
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
        // Calligraphic sakuga cel-threshold: strips muddy haze and sharpens linework/rings/bolts
        let t = ((mask - 0.16) / 0.42).clamp(0.0, 1.0);
        mask = t * t * (3.0 - 2.0 * t);
    }
    let mask_u8 = (mask * 255.0).round() as u8;
    match mode {
        FlipbookMode::NeutralRgba => {
            if mask_u8 == 0 {
                dst[0] = 0; dst[1] = 0; dst[2] = 0; dst[3] = 0;
            } else {
                // Pure neutral #FFFFFF straight-alpha mask with hot core ~1.0 -> clean ColorSequence tinting in Roblox
                dst[0] = 255; dst[1] = 255; dst[2] = 255; dst[3] = mask_u8;
            }
        }
        FlipbookMode::NeutralBlack => {
            let v = mask_u8;
            dst[0] = v; dst[1] = v; dst[2] = v; dst[3] = 255;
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
    blend_b: f32, // 0..1 smoothstep weight for seamless loop crossfade (0 when oneshot/progressive fade)
}

fn prepare_loop_frames(stack: &VfxStack, total_frames: usize, dur: f32, style: FlipbookStyle) -> Vec<LoopFrameSample> {
    let is_dissolve_oneshot = style != FlipbookStyle::AnimeSakuga
        && stack.layers.iter().any(|l| l.erode >= 0.65 && l.dur > 0.001 && l.fade_out >= 0.25);
    let is_progressive = stack.layers.iter().any(|l| l.start > 0.01 || (l.dur > 0.001 && l.fade_out > 0.05));
    (0..total_frames)
        .map(|f| {
            let p = f as f32 / total_frames as f32;
            if is_dissolve_oneshot {
                // Full-dissolve oneshot (e.g. fireball): frame 0 lively ignition, final frame exact alpha=0
                let last_idx = total_frames.saturating_sub(1);
                if total_frames >= 4 && f == last_idx {
                    return LoopFrameSample {
                        t_a: dur,
                        layers_a: Vec::new(),
                        t_b: dur,
                        layers_b: Vec::new(),
                        blend_b: 0.0,
                    };
                }
                let frac = f as f32 / (last_idx.max(1)) as f32;
                let t = (0.055 + frac * 0.945) * dur;
                LoopFrameSample {
                    t_a: t,
                    layers_a: prepare_vfx_layers(stack, t),
                    t_b: t,
                    layers_b: Vec::new(),
                    blend_b: 0.0,
                }
            } else if is_progressive || style == FlipbookStyle::AnimeSakuga {
                // 16/16 active frames across full duration (zero dead trailing row!)
                let frac = (f as f32 + 0.35) / total_frames.max(1) as f32;
                let t = (frac * 0.92 + 0.04) * dur;
                LoopFrameSample {
                    t_a: t,
                    layers_a: prepare_vfx_layers(stack, t),
                    t_b: t,
                    layers_b: Vec::new(),
                    blend_b: 0.0,
                }
            } else {
                // Exact mathematically seamless loop: L(p) = (1-w)*F((p+1)*D) + w*F(p*D)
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

// Game-engine-ready Flipbook / Spritesheet PNG atlas (neutral #FFFFFF RGBA + seamless loop by default)
pub fn render_vfx_flipbook_png(stack: &VfxStack, cols: u32, rows: u32, cell_res: u32, duration: f32) -> Vec<u8> {
    render_vfx_flipbook_png_ex(stack, cols, rows, cell_res, duration, FlipbookMode::NeutralRgba)
}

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
                            let edge_mask = radial_cell_mask(u, v);
                            let dst = (row_off + cx + x) * 4;
                            write_flipbook_pixel(&mut strip[dst..dst + 4], rgb, a, edge_mask, mode, style, lut);
                        }
                    }
                }
            });
        }
    });
    encode_png(total_w as u32, total_h as u32, &atlas)
}

/// Export a complete VFX flipbook suite: (albedo_png, normal_png, motion_vector_png)
/// with seamless temporal looping and neutral #FFFFFF RGBA alpha (0 opaque white background).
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
                            let edge_mask = radial_cell_mask(u, v);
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

