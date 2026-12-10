mod eval;
mod noise;
mod templates;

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

// Game-engine-ready Flipbook / Spritesheet PNG atlas (parallelized per atlas row-band, 0 intermediate buffers!)
pub fn render_vfx_flipbook_png(stack: &VfxStack, cols: u32, rows: u32, cell_res: u32, duration: f32) -> Vec<u8> {
    let cols = cols.clamp(1, 8) as usize;
    let rows = rows.clamp(1, 8) as usize;
    let cell = cell_res.clamp(32, 256) as usize;
    let total_w = cols * cell;
    let total_h = rows * cell;
    let total_frames = (cols * rows).max(1);
    let dur = duration.max(0.2);

    let is_add = stack.blend != "alpha";
    let lut = srgb_lut();
    let inv_cell = 1.0 / cell as f32;
    let mut atlas = vec![0u8; total_w * total_h * 4];

    // Precompile layers for every frame once on main thread
    let frame_layers: Vec<(f32, Vec<PreparedVfxLayer>)> = (0..total_frames)
        .map(|f| {
            let t = (f as f32 / total_frames as f32) * dur;
            (t, prepare_vfx_layers(stack, t))
        })
        .collect();
    let fl_ref = &frame_layers;

    // Parallelize across row-strips of cells (one cell-row per chunk, zero per-frame Vec allocs!)
    let cell_row_bytes = cell * total_w * 4;
    thread::scope(|scope| {
        for (ry, strip) in atlas.chunks_mut(cell_row_bytes).enumerate() {
            scope.spawn(move || {
                for cx_idx in 0..cols {
                    let f = ry * cols + cx_idx;
                    let (t, ref layers) = fl_ref[f];
                    let cx = cx_idx * cell;
                    let mut bolt_rows: Vec<Option<BoltRowCache>> = vec![None; layers.len()];
                    for y in 0..cell {
                        let v = (y as f32 + 0.5) * inv_cell;
                        for (li, l) in layers.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) {
                                bolt_rows[li] = Some(eval_bolt_row(l, v, t));
                            }
                        }
                        let row_off = y * total_w;
                        for x in 0..cell {
                            let u = (x as f32 + 0.5) * inv_cell;
                            let (rgb, a) = eval_prepared_pixel(layers, &bolt_rows, u, v, t);
                            let dst = (row_off + cx + x) * 4;
                            if is_add {
                                strip[dst] = tonemap_u8_lut(rgb[0] * a, lut);
                                strip[dst + 1] = tonemap_u8_lut(rgb[1] * a, lut);
                                strip[dst + 2] = tonemap_u8_lut(rgb[2] * a, lut);
                                strip[dst + 3] = 255;
                            } else {
                                strip[dst] = tonemap_u8_lut(rgb[0], lut);
                                strip[dst + 1] = tonemap_u8_lut(rgb[1], lut);
                                strip[dst + 2] = tonemap_u8_lut(rgb[2], lut);
                                strip[dst + 3] = (a * 255.0).round() as u8;
                            }
                        }
                    }
                }
            });
        }
    });
    encode_png(total_w as u32, total_h as u32, &atlas)
}

/// Export a complete VFX flipbook suite: (albedo_png, normal_png, motion_vector_png)
/// for engine-lit smoke/fire + smooth optical-flow frame blending in Godot 4 / UE5 / Roblox.
pub fn render_vfx_flipbook_maps(
    stack: &VfxStack,
    cols: u32,
    rows: u32,
    cell_res: u32,
    duration: f32,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let cols = cols.clamp(1, 8) as usize;
    let rows = rows.clamp(1, 8) as usize;
    let cell = cell_res.clamp(32, 256) as usize;
    let total_w = cols * cell;
    let total_h = rows * cell;
    let total_frames = (cols * rows).max(1);
    let dur = duration.max(0.2);
    let dt = dur / total_frames as f32;
    let is_add = stack.blend != "alpha";
    let lut = srgb_lut();
    let inv_cell = 1.0 / cell as f32;

    let mut albedo = vec![0u8; total_w * total_h * 4];
    let mut normal = vec![0u8; total_w * total_h * 4];
    let mut motion = vec![0u8; total_w * total_h * 4];

    let frame_layers: Vec<(f32, Vec<PreparedVfxLayer>)> = (0..total_frames)
        .map(|f| {
            let t = (f as f32 / total_frames as f32) * dur;
            (t, prepare_vfx_layers(stack, t))
        })
        .collect();
    let fl_ref = &frame_layers;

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
                    let (t, ref layers) = fl_ref[f];
                    let (t_next, ref layers_next) = fl_ref[f_next];
                    let cx = cx_idx * cell;
                    let mut bolt_rows: Vec<Option<BoltRowCache>> = vec![None; layers.len()];
                    let mut bolt_rows_next: Vec<Option<BoltRowCache>> = vec![None; layers_next.len()];

                    for y in 0..cell {
                        let v = (y as f32 + 0.5) * inv_cell;
                        for (li, l) in layers.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolt_rows[li] = Some(eval_bolt_row(l, v, t)); }
                        }
                        for (li, l) in layers_next.iter().enumerate() {
                            if matches!(l.pattern, VfxPattern::Bolt) { bolt_rows_next[li] = Some(eval_bolt_row(l, v, t_next)); }
                        }
                        let row_off = y * total_w;
                        for x in 0..cell {
                            let u = (x as f32 + 0.5) * inv_cell;
                            let (rgb, a) = eval_prepared_pixel(layers, &bolt_rows, u, v, t);
                            let (rgb2, a2) = eval_prepared_pixel(layers_next, &bolt_rows_next, u, v, t_next);
                            let lum = (rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114).clamp(0.0, 2.5) * 0.5 + a * 0.5;
                            let lum2 = (rgb2[0] * 0.299 + rgb2[1] * 0.587 + rgb2[2] * 0.114).clamp(0.0, 2.5) * 0.5 + a2 * 0.5;
                            height_buf[y * cell + x] = lum;
                            next_h_buf[y * cell + x] = lum2;

                            let dst = (row_off + cx + x) * 4;
                            let rad = ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.0);
                            let e_lin = 1.0 - ((rad - 0.66) / 0.30).clamp(0.0, 1.0);
                            let edge_mask = e_lin * e_lin * (3.0 - 2.0 * e_lin);
                            let out_a = (a * edge_mask).clamp(0.0, 1.0);
                            if is_add {
                                alb_strip[dst] = tonemap_u8_lut(rgb[0] * out_a, lut);
                                alb_strip[dst + 1] = tonemap_u8_lut(rgb[1] * out_a, lut);
                                alb_strip[dst + 2] = tonemap_u8_lut(rgb[2] * out_a, lut);
                                alb_strip[dst + 3] = (out_a * 255.0).round() as u8;
                            } else {
                                alb_strip[dst] = tonemap_u8_lut(rgb[0], lut);
                                alb_strip[dst + 1] = tonemap_u8_lut(rgb[1], lut);
                                alb_strip[dst + 2] = tonemap_u8_lut(rgb[2], lut);
                                alb_strip[dst + 3] = (out_a * 255.0).round() as u8;
                            }
                        }
                    }

                    // Average pan hint from active non-mask layers for optical-flow regularization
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

                    // Derive tangent-space Sobel normal + Horn-Schunck-style gradient motion vector per cell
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

