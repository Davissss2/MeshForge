mod eval;
mod flipbook;
pub mod fluid;
mod noise;
mod prep_vfx;
mod templates;

#[allow(unused_imports)]
pub use flipbook::{
    apply_flipbook_ink_outline, render_vfx_flipbook_maps, render_vfx_flipbook_maps_ex,
    render_vfx_flipbook_maps_masked, render_vfx_flipbook_maps_styled, render_vfx_flipbook_png,
    render_vfx_flipbook_png_ex, render_vfx_flipbook_png_masked, render_vfx_flipbook_png_styled,
    render_vfx_flipbook_rgba_ex, render_vfx_flipbook_rgba_masked, FlipbookMask, FlipbookMode,
    FlipbookStyle,
};
#[allow(unused_imports)]
pub use fluid::render_fluid_flipbook_maps;
pub use prep_vfx::{run_prep_vfx, PrepVfxOptions};
pub use templates::vfx_template_stack;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use crate::textures::encode_png;
use eval::{eval_bolt_row, eval_prepared_pixel, prepare_vfx_layers, srgb_lut, tonemap_u8_lut, BoltRowCache};

fn default_contrast() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VfxLayer {
    pub id: String,
    pub pattern: String, // fbm|voronoi|cracks|ridged|ring|radial|slash|swirl|flames|sparks|bolt|rune|trail|smoke|caustic|plasma|starburst|hex|gradient|scanline|ink|wisps|crescent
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
    #[serde(default)]
    pub cel: u8,        // 0=smooth HDR, 2..8=Sakuga anime cel-stepped bands
    #[serde(default = "default_contrast")]
    pub contrast: f32,  // 0.2..4.0 density contrast curve
    #[serde(default)]
    pub rim: f32,       // 0..2.0 2D directional light-shaded smoke/cloud rim
    #[serde(default)]
    pub curl: f32,      // 0..2.0 divergence-free 2D curl-noise flow advection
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
            "crescent" | "anime_slash" => ("#00b4ff", "#ffffff", "add", [1.35, 0.0], [3.0, 1.5], false, 0.45, 1.6, 3.4),
            "wisps" | "tendrils" | "aura_flow" => ("#7722ff", "#66f8ff", "add", [1.8, 0.0], [4.0, 2.0], false, 0.35, 1.1, 2.9),
            "ink" | "splatter" | "sakuga_ink" => ("#0a0812", "#281838", "alpha", [0.4, -0.5], [4.0, 4.0], false, 0.30, 0.0, 1.0),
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
        let is_smoke = matches!(p.as_str(), "smoke" | "cloud");
        let is_ink = matches!(p.as_str(), "ink" | "splatter" | "sakuga_ink");
        let is_wisps = matches!(p.as_str(), "wisps" | "tendrils" | "aura_flow");
        Self {
            id: id.to_string(),
            pattern: p,
            blend: blend.to_string(),
            c1: c1.to_string(),
            c2: c2.to_string(),
            c3: None,
            blackbody: is_fire,
            tile: is_wisps,
            scale,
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
            cel: if is_ink { 2 } else { 0 },
            contrast: if is_ink { 1.8 } else { 1.0 },
            rim: if is_smoke { 0.85 } else { 0.0 },
            curl: if is_fire || is_smoke || is_wisps { 0.45 } else { 0.0 },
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

fn hash_vfx_request(stack: &VfxStack, t_ms: i32, res: u32) -> u64 {
    let mut h = DefaultHasher::new();
    stack.id.hash(&mut h);
    stack.blend.hash(&mut h);
    stack.duration.to_bits().hash(&mut h);
    t_ms.hash(&mut h);
    res.hash(&mut h);
    stack.layers.len().hash(&mut h);
    for l in &stack.layers {
        l.enabled.hash(&mut h);
        if !l.enabled { continue; }
        l.pattern.hash(&mut h);
        l.blend.hash(&mut h);
        l.c1.hash(&mut h);
        l.c2.hash(&mut h);
        l.c3.hash(&mut h);
        l.blackbody.hash(&mut h);
        l.tile.hash(&mut h);
        l.polar.hash(&mut h);
        l.seed.hash(&mut h);
        l.cel.hash(&mut h);
        for f in [
            l.scale[0], l.scale[1], l.pan[0], l.pan[1], l.rot, l.warp,
            l.start, l.dur, l.interval, l.fade_in, l.fade_out,
            l.erode, l.edge_glow, l.intensity, l.opacity, l.contrast, l.rim, l.curl,
        ] {
            f.to_bits().hash(&mut h);
        }
    }
    h.finish()
}

/// Thread-safe byte-budgeted LRU VFX frame evaluator (default cap 32 MB, avoids 1 GB spikes at 1024px).
pub fn evaluate_vfx_frame_cached(stack: &VfxStack, t: f32, res: u32) -> Arc<VfxFrame> {
    struct VfxLru {
        entries: Vec<(u64, Arc<VfxFrame>, usize)>,
        total_bytes: usize,
        max_bytes: usize,
    }
    static CACHE: OnceLock<Mutex<VfxLru>> = OnceLock::new();
    let t_ms = (t * 1000.0).round() as i32;
    let key = hash_vfx_request(stack, t_ms, res);
    let cache = CACHE.get_or_init(|| {
        let mb = std::env::var("MESHFORGE_VFX_CACHE_MB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(12)
            .clamp(4, 256);
        Mutex::new(VfxLru {
            entries: Vec::with_capacity(24),
            total_bytes: 0,
            max_bytes: mb * 1024 * 1024,
        })
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.entries.iter().position(|(k, _, _)| *k == key) {
            let entry = guard.entries.remove(pos);
            let arc = Arc::clone(&entry.1);
            guard.entries.push(entry);
            return arc;
        }
    }
    let arc = Arc::new(evaluate_vfx_frame(stack, t, res));
    let bytes = arc.rgba.len() + arc.hdr_emissive.len() * std::mem::size_of::<[f32; 3]>();
    if let Ok(mut guard) = cache.lock() {
        while !guard.entries.is_empty() && (guard.entries.len() >= 48 || guard.total_bytes + bytes > guard.max_bytes) {
            let removed = guard.entries.remove(0);
            guard.total_bytes = guard.total_bytes.saturating_sub(removed.2);
        }
        if bytes <= guard.max_bytes {
            guard.total_bytes += bytes;
            guard.entries.push((key, Arc::clone(&arc), bytes));
        }
    }
    arc
}

pub fn evaluate_vfx_frame(stack: &VfxStack, t: f32, res: u32) -> VfxFrame {
    let size = res.clamp(32, 1024) as usize;
    let layers = prepare_vfx_layers(stack, t);
    let layers_ref = &layers;
    let lut = srgb_lut();
    let inv_size = 1.0 / size as f32;
    let rows_per = (size / 16).clamp(8, 32);
    let num_bands = (size + rows_per - 1) / rows_per;
    let band_slots: Vec<Mutex<Option<(Vec<u8>, Vec<[f32; 3]>)>>> = (0..num_bands).map(|_| Mutex::new(None)).collect();

    crate::pool::parallel_for(num_bands, |bi| {
        let start_y = bi * rows_per;
        let end_y = (start_y + rows_per).min(size);
        let band_h = end_y - start_y;
        let mut rgba_band = vec![0u8; band_h * size * 4];
        let mut hdr_band = vec![[0.0f32; 3]; band_h * size];
        let mut bolt_rows: Vec<Option<BoltRowCache>> = vec![None; layers_ref.len()];
        for ly in 0..band_h {
            let y = start_y + ly;
            let v = (y as f32 + 0.5) * inv_size;
            for (li, l) in layers_ref.iter().enumerate() {
                if l.can_cache_bolt_row() {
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
        *band_slots[bi].lock().unwrap() = Some((rgba_band, hdr_band));
    });

    let mut rgba = Vec::with_capacity(size * size * 4);
    let mut hdr = Vec::with_capacity(size * size);
    for slot in band_slots {
        let (rb, hb) = slot.into_inner().unwrap().unwrap();
        rgba.extend_from_slice(&rb);
        hdr.extend_from_slice(&hb);
    }

    VfxFrame {
        width: size as u32,
        height: size as u32,
        rgba,
        hdr_emissive: hdr,
    }
}

pub fn render_vfx_preview_png(stack: &VfxStack, t: f32, res: u32) -> Vec<u8> {
    let frame = evaluate_vfx_frame_cached(stack, t, res);
    encode_png(frame.width, frame.height, &frame.rgba)
}

#[allow(dead_code)]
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
