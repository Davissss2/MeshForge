// MeshForge v0.5 — Multithreaded 2K Procedural PBR Texture Engine (0 external deps)
// Generates tileable Albedo, Tangent-Space Sobel Normal, and Roughness maps up to 2048x2048
// with domain-warped FBM, micro-grain, rich organic foliage/bark, beveled masonry, and Carrara marble.

use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::math::{clamp01, lerp_f32};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextureRecipe {
    pub kind: String,
    pub c1: String,
    pub c2: String,
    pub scale: f32,
    pub bump: f32,
    pub seed: i32,
    pub res: u32,
    #[serde(default)]
    pub data: String,
    #[serde(default)]
    pub nearest: bool,
}

impl Default for TextureRecipe {
    fn default() -> Self {
        Self {
            kind: "noise".into(),
            c1: "#cccccc".into(),
            c2: "#444444".into(),
            scale: 4.0,
            bump: 0.6,
            seed: 1,
            res: 512,
            data: String::new(),
            nearest: false,
        }
    }
}

impl TextureRecipe {
    pub fn parse(input: &str) -> Self {
        let mut r = Self::default();
        let trimmed = input.trim();
        let (kind_part, rest) = match trimmed.split_once(':') {
            Some((k, v)) => (k, Some(v)),
            None => (trimmed, None),
        };
        if !kind_part.is_empty() {
            r.kind = kind_part.to_lowercase();
        }
        if r.kind == "px" || r.kind == "pixel" {
            r.kind = "px".into();
            r.nearest = true;
            r.bump = 0.0;
            r.res = 0;
            if let Some(params) = rest {
                r.data = params.trim().to_string();
            }
            return r;
        }
        if let Some(params) = rest {
            let mut color_idx = 0;
            for part in params.split(',').filter(|s| !s.is_empty()) {
                if let Some((k, v)) = part.split_once('=') {
                    match k.trim().to_lowercase().as_str() {
                        "s" | "scale" => r.scale = v.parse().unwrap_or(4.0),
                        "b" | "bump" => r.bump = v.parse().unwrap_or(0.6),
                        "seed" => r.seed = v.parse().unwrap_or(1),
                        "res" => r.res = v.parse::<u32>().unwrap_or(512).clamp(16, 2048),
                        "c1" => r.c1 = v.trim().to_string(),
                        "c2" => r.c2 = v.trim().to_string(),
                        "filter" => r.nearest = v.trim().eq_ignore_ascii_case("nearest"),
                        "nearest" | "px" => r.nearest = v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"),
                        _ => {}
                    }
                } else {
                    if color_idx == 0 {
                        r.c1 = part.trim().to_string();
                    } else if color_idx == 1 {
                        r.c2 = part.trim().to_string();
                    }
                    color_idx += 1;
                }
            }
        }
        r
    }

    pub fn with_min_res(&self, min_res: u32) -> Self {
        if self.kind == "px" {
            return self.clone();
        }
        let mut c = self.clone();
        c.res = c.res.max(min_res).clamp(16, 2048);
        c
    }

    pub fn format_compact(&self) -> String {
        if self.kind == "px" {
            return format!("px:{}", self.data);
        }
        let mut out = format!("{}:{},{}", self.kind, self.c1, self.c2);
        if (self.scale - 4.0).abs() > 1e-3 {
            out.push_str(&format!(",s={}", fmt_num(self.scale)));
        }
        if (self.bump - 0.6).abs() > 1e-3 {
            out.push_str(&format!(",b={}", fmt_num(self.bump)));
        }
        if self.seed != 1 {
            out.push_str(&format!(",seed={}", self.seed));
        }
        if self.res != 512 {
            out.push_str(&format!(",res={}", self.res));
        }
        if self.nearest {
            out.push_str(",filter=nearest");
        }
        out
    }

    pub fn cache_key(&self) -> String {
        if self.kind == "px" {
            return format!("px|{}", self.data);
        }
        format!(
            "{}|{}|{}|{:.3}|{:.3}|{}|{}|{}",
            self.kind, self.c1, self.c2, self.scale, self.bump, self.seed, self.res, self.nearest
        )
    }
}

fn fmt_num(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub struct TextureMaps {
    pub width: u32,
    pub height: u32,
    pub albedo: Vec<u8>,
    pub roughness: Vec<u8>,
    pub normal: Vec<u8>,
    pub emissive: Option<Vec<u8>>,
    pub nearest: bool,
}

static TEX_CACHE: OnceLock<Mutex<HashMap<String, Arc<TextureMaps>>>> = OnceLock::new();
static PNG_CACHE: OnceLock<Mutex<HashMap<String, Arc<Vec<u8>>>>> = OnceLock::new();

pub fn get_cached_texture_maps(recipe: &TextureRecipe) -> Arc<TextureMaps> {
    let key = recipe.cache_key();
    let cache = TEX_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Arc::clone(hit);
        }
    }
    let built = Arc::new(generate_texture_maps_uncached(recipe));
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 32 {
            if let Some(first) = guard.keys().next().cloned() {
                guard.remove(&first);
            }
        }
        guard.insert(key, Arc::clone(&built));
    }
    built
}

pub fn get_cached_texture_png(recipe: &TextureRecipe, map_kind: &str) -> Arc<Vec<u8>> {
    let key = format!("{}::{}", recipe.cache_key(), map_kind);
    let cache = PNG_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Arc::clone(hit);
        }
    }
    let maps = get_cached_texture_maps(recipe);
    let buf = match map_kind {
        "normal" => &maps.normal,
        "roughness" => &maps.roughness,
        "emissive" => maps.emissive.as_deref().unwrap_or(&maps.albedo),
        _ => &maps.albedo,
    };
    let png = Arc::new(encode_png(maps.width, maps.height, buf));
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 64 {
            if let Some(first) = guard.keys().next().cloned() {
                guard.remove(&first);
            }
        }
        guard.insert(key, Arc::clone(&png));
    }
    png
}

pub fn generate_texture_maps(recipe: &TextureRecipe) -> Arc<TextureMaps> {
    get_cached_texture_maps(recipe)
}

pub fn generate_texture_maps_min_res(recipe: &TextureRecipe, min_res: u32) -> Arc<TextureMaps> {
    let up = recipe.with_min_res(min_res);
    get_cached_texture_maps(&up)
}

pub fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let h = hex.trim().trim_start_matches('#');
    let expanded = if h.len() == 3 {
        let b = h.as_bytes();
        format!(
            "{}{}{}{}{}{}",
            b[0] as char, b[0] as char, b[1] as char, b[1] as char, b[2] as char, b[2] as char
        )
    } else {
        h.to_string()
    };
    if expanded.len() >= 6 {
        let r = u8::from_str_radix(&expanded[0..2], 16).unwrap_or(200);
        let g = u8::from_str_radix(&expanded[2..4], 16).unwrap_or(200);
        let b = u8::from_str_radix(&expanded[4..6], 16).unwrap_or(200);
        [r, g, b]
    } else {
        [200, 200, 200]
    }
}

pub fn hex_to_rgb_f32(hex: &str) -> [f32; 3] {
    let c = hex_to_rgb(hex);
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
}

#[inline]
fn hash2(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041)) as u32;
    n ^= n >> 13;
    n = n.wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    n as f32 / u32::MAX as f32
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn tile_noise_xy(u: f32, v: f32, period_x: f32, period_y: f32, seed: i32) -> f32 {
    let px = period_x.round().max(1.0) as i32;
    let py = period_y.round().max(1.0) as i32;
    let x = u * px as f32;
    let y = v * py as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = fade(x - x0 as f32);
    let fy = fade(y - y0 as f32);
    let ix0 = x0.rem_euclid(px);
    let iy0 = y0.rem_euclid(py);
    let ix1 = (ix0 + 1) % px;
    let iy1 = (iy0 + 1) % py;
    let v00 = hash2(ix0, iy0, seed);
    let v10 = hash2(ix1, iy0, seed);
    let v01 = hash2(ix0, iy1, seed);
    let v11 = hash2(ix1, iy1, seed);
    lerp_f32(lerp_f32(v00, v10, fx), lerp_f32(v01, v11, fx), fy)
}

#[inline]
fn tile_noise(u: f32, v: f32, period: f32, seed: i32) -> f32 {
    tile_noise_xy(u, v, period, period, seed)
}

#[inline]
fn fbm_xy(u: f32, v: f32, px: f32, py: f32, octaves: i32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut cx = px.max(1.0);
    let mut cy = py.max(1.0);
    for i in 0..octaves {
        sum += tile_noise_xy(u, v, cx, cy, seed + i * 31) * amp;
        norm += amp;
        amp *= 0.5;
        cx *= 2.0;
        cy *= 2.0;
    }
    sum / norm
}

#[inline]
fn fbm(u: f32, v: f32, base_period: f32, octaves: i32, seed: i32) -> f32 {
    fbm_xy(u, v, base_period, base_period, octaves, seed)
}

#[inline]
fn ridged_fbm_xy(u: f32, v: f32, px: f32, py: f32, octaves: i32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut cx = px.max(1.0);
    let mut cy = py.max(1.0);
    for i in 0..octaves {
        let n = 1.0 - (tile_noise_xy(u, v, cx, cy, seed + i * 37) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        norm += amp;
        amp *= 0.5;
        cx *= 2.0;
        cy *= 2.0;
    }
    sum / norm
}

#[inline]
#[allow(dead_code)]
fn ridged_fbm(u: f32, v: f32, base_period: f32, octaves: i32, seed: i32) -> f32 {
    ridged_fbm_xy(u, v, base_period, base_period, octaves, seed)
}

#[inline]
fn tile_voronoi(u: f32, v: f32, cells: f32, seed: i32) -> (f32, f32, f32) {
    let p = cells.round().max(2.0) as i32;
    let x = u * p as f32;
    let y = v * p as f32;
    let gx = x.floor() as i32;
    let gy = y.floor() as i32;
    let mut min_d = 999.0f32;
    let mut min_d2 = 999.0f32;
    let mut cell_id = 0.5f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = gx + dx;
            let cy = gy + dy;
            let wx = cx.rem_euclid(p);
            let wy = cy.rem_euclid(p);
            let px = cx as f32 + hash2(wx, wy, seed + 17);
            let py = cy as f32 + hash2(wx, wy, seed + 97);
            let d = (px - x).hypot(py - y);
            if d < min_d {
                min_d2 = min_d;
                min_d = d;
                cell_id = hash2(wx, wy, seed + 211);
            } else if d < min_d2 {
                min_d2 = d;
            }
        }
    }
    (clamp01(min_d), clamp01((min_d2 - min_d) * 2.2), cell_id)
}

#[inline]
fn eval_pattern(kind: &str, u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    match kind {
        "checker" => {
            let cx = (u * scale * 2.0).floor() as i32 & 1;
            let cy = (v * scale * 2.0).floor() as i32 & 1;
            let tv = if (cx ^ cy) != 0 { 1.0 } else { 0.0 };
            (tv, if tv > 0.5 { 0.65 } else { 0.35 }, if tv > 0.5 { 0.3 } else { 0.6 })
        }
        "brick" => {
            // Beveled weathered masonry with per-brick hue/tone variation + pitted mortar
            let rows = scale * 2.0;
            let cols = scale;
            let w_u = u + fbm(u, v, scale * 2.0, 2, seed + 9) * 0.008;
            let w_v = v + fbm(u, v, scale * 2.0, 2, seed + 19) * 0.008;
            let ry = w_v * rows;
            let row = ry.floor() as i32;
            let rx = w_u * cols + (row & 1) as f32 * 0.5;
            let fx = rx.fract();
            let fy = ry.fract();
            let bx = smoothstep(0.035, 0.09, fx) * smoothstep(0.035, 0.09, 1.0 - fx);
            let by = smoothstep(0.06, 0.14, fy) * smoothstep(0.06, 0.14, 1.0 - fy);
            let mask = bx * by;
            let fine = fbm(u, v, scale * 8.0, 4, seed + 3);
            let micro = tile_noise(u, v, scale * 24.0, seed + 51);
            let tone = hash2((rx.floor() as i32).rem_euclid(cols.max(1.0) as i32), row.rem_euclid(rows.max(1.0) as i32), seed);
            let brick_t = clamp01(tone * 0.38 + fine * 0.28 + micro * 0.08);
            let tv = lerp_f32(0.95 - fine * 0.15, brick_t, mask);
            let h = lerp_f32(0.12 + fine * 0.14, 0.72 + fine * 0.2 + micro * 0.08, mask);
            let rough = lerp_f32(0.94, 0.62 + fine * 0.25, mask);
            (tv, h, rough)
        }
        "bark" => {
            // Crisp high-frequency vertical tree bark fissures (scales cleanly onto narrow trunks!)
            let warp = (fbm_xy(u, v, scale * 3.0, scale * 1.5, 3, seed) - 0.5) * 0.045;
            let ridge = ridged_fbm_xy(u + warp, v, scale * 20.0, (scale * 3.0).max(2.0), 5, seed + 11);
            let fine = ridged_fbm_xy(u + warp * 0.5, v, scale * 44.0, (scale * 8.0).max(4.0), 4, seed + 29);
            let crack = smoothstep(0.34, 0.62, ridge);
            let micro = smoothstep(0.30, 0.72, fine);
            let tv = clamp01((1.0 - crack) * 0.72 + (1.0 - micro) * 0.28);
            let h = clamp01(crack * 0.75 + micro * 0.25);
            let rough = clamp01(0.86 + (1.0 - crack) * 0.12);
            (tv, h, rough)
        }
        "foliage" | "leaves" => {
            // Crisp painterly Ghibli/Pixar dappled leaf-tuft clusters (zero polygon seams!)
            let wx = (fbm(u, v, scale * 4.0, 3, seed + 5) - 0.5) * 0.07;
            let wy = (fbm(u + 0.37, v + 0.19, scale * 4.0, 3, seed + 19) - 0.5) * 0.07;
            let macro_dapple = smoothstep(0.28, 0.72, fbm(u + wx, v + wy, scale * 6.0, 4, seed));
            let leaf_tufts = smoothstep(0.30, 0.70, fbm(u + wx * 0.5, v + wy * 0.5, scale * 18.0, 4, seed + 31));
            let micro_stipple = smoothstep(0.25, 0.75, tile_noise(u, v, scale * 40.0, seed + 67));
            let t = clamp01(macro_dapple * 0.35 + leaf_tufts * 0.45 + micro_stipple * 0.20);
            let h = clamp01(macro_dapple * 0.25 + leaf_tufts * 0.50 + micro_stipple * 0.25);
            let rough = clamp01(0.88 + (1.0 - leaf_tufts) * 0.10);
            (t, h, rough)
        }
        "wood" => {
            // Domain-warped organic wood rings + fine longitudinal grain fibers
            let qx = fbm(u, v, scale, 4, seed);
            let qy = fbm(u + 0.31, v + 0.17, scale, 4, seed + 13);
            let ring_coord = (u * scale * 2.2 + qx * 1.45 + qy * 0.35) * std::f32::consts::TAU;
            let ring = (ring_coord.sin() * 0.5 + 0.5).powf(0.75);
            let fiber = fbm(u * 0.4, v * 5.0, scale * 4.0, 4, seed + 5);
            let micro = tile_noise(u, v * 10.0, scale * 12.0, seed + 61) * 0.14;
            let tv = clamp01(ring * 0.68 + fiber * 0.24 + micro);
            let h = clamp01(0.35 + ring * 0.38 + fiber * 0.2 + micro);
            let rough = clamp01(0.42 + (1.0 - ring) * 0.35 + fiber * 0.12);
            (tv, h, rough)
        }
        "marble" => {
            // Double domain-warped Carrara marble with crisp natural veins + subtle clouding
            let w1 = fbm(u, v, scale, 5, seed);
            let w2 = fbm(u + w1 * 0.35, v + w1 * 0.25, scale * 2.0, 4, seed + 17);
            let vein1 = ((u * scale + v * scale * 0.55 + w1 * 2.6 + w2 * 1.2) * std::f32::consts::PI).sin().abs();
            let vein2 = ((u * scale * 2.1 - v * scale * 1.3 + w2 * 3.4) * std::f32::consts::PI).sin().abs();
            let v_sharp = clamp01((1.0 - vein1).powi(5)) * 0.72 + clamp01((1.0 - vein2).powi(7)) * 0.35;
            let cloud = fbm(u, v, scale * 2.0, 4, seed + 41) * 0.18;
            let tv = clamp01(v_sharp + cloud);
            let h = clamp01(0.62 - v_sharp * 0.24 + cloud * 0.1);
            let rough = clamp01(0.14 + v_sharp * 0.26 + cloud * 0.1);
            (tv, h, rough)
        }
        "voronoi" => {
            // Cobblestone / natural stone blocks with per-cell tint + surface micro-grain
            let (_, edge, cid) = tile_voronoi(u, v, scale * 2.0, seed);
            let grain = fbm(u, v, scale * 6.0, 4, seed + 11);
            let gap = smoothstep(0.04, 0.18, edge);
            let tv = clamp01(lerp_f32(0.92, cid * 0.45 + grain * 0.35, gap));
            let h = clamp01(lerp_f32(0.1, 0.68 + grain * 0.3, gap));
            let rough = clamp01(lerp_f32(0.95, 0.58 + grain * 0.28, gap));
            (tv, h, rough)
        }
        "grid" => {
            let gx = (u * scale).fract();
            let gy = (v * scale).fract();
            let line = gx < 0.04 || gy < 0.04 || gx > 0.96 || gy > 0.96;
            let sub = (u * scale * 4.0).fract() < 0.025 || (v * scale * 4.0).fract() < 0.025;
            let grain = fbm(u, v, scale * 4.0, 3, seed) * 0.12;
            let tv = if line { 1.0 } else if sub { 0.32 + grain } else { grain };
            let hv = if line { 0.18 } else if sub { 0.48 } else { 0.78 + grain * 0.5 };
            (clamp01(tv), clamp01(hv), if line { 0.8 } else { 0.32 + grain })
        }
        "circuit" => {
            let cells = scale * 4.0;
            let cx = (u * cells).floor() as i32;
            let cy = (v * cells).floor() as i32;
            let fx = (u * cells).fract();
            let fy = (v * cells).fract();
            let r = hash2(cx, cy, seed);
            let trace_h = r > 0.45 && (fy - 0.5).abs() < 0.1;
            let trace_v = r < 0.55 && (fx - 0.5).abs() < 0.1;
            let pad = r > 0.75 && (fx - 0.5).hypot(fy - 0.5) < 0.26;
            if pad { (1.0, 0.95, 0.22) }
            else if trace_h || trace_v { (0.82, 0.74, 0.26) }
            else { (0.05, 0.22, 0.68) }
        }
        "rust" => {
            let n1 = fbm(u, v, scale, 6, seed);
            let n2 = fbm(u + n1 * 0.2, v + n1 * 0.2, scale * 4.0, 4, seed + 41);
            let tv = clamp01((n1 - 0.32) * 2.2 + n2 * 0.3);
            let h = clamp01(0.76 - tv * 0.48 + n2 * 0.18);
            let rough = clamp01(0.28 + tv * 0.68);
            (tv, h, rough)
        }
        "fabric" => {
            let cs = scale * 14.0;
            let wx = (u * cs * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let wy = (v * cs * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let alt = (((u * cs).floor() as i32 + (v * cs).floor() as i32) & 1) != 0;
            let weave = if alt { wx } else { wy };
            let n = fbm(u, v, scale * 3.0, 3, seed) * 0.16;
            (clamp01(weave * 0.68 + n), clamp01(0.3 + weave * 0.55), 0.88)
        }
        "stripes" => {
            let tv = if ((u + v) * scale).fract() < 0.5 { 0.0 } else { 1.0 };
            (tv, 0.5, if tv > 0.5 { 0.35 } else { 0.55 })
        }
        "brushed" => {
            let streak = fbm(u * 0.25, v * 3.5, scale * 2.0, 4, seed);
            let fine = tile_noise(u * 0.5, v * 8.0, scale * 4.0, seed + 7) * 0.16;
            let tv = clamp01(streak * 0.65 + fine);
            (tv, clamp01(0.48 + tv * 0.14), clamp01(0.2 + tv * 0.18))
        }
        "carbon" => {
            let cs = (scale * 12.0).clamp(12.0, 96.0);
            let ix = (u * cs).floor() as i32;
            let iy = (v * cs).floor() as i32;
            let fx = (u * cs).fract();
            let fy = (v * cs).fract();
            let diag = ((ix + iy) & 1) != 0;
            let w = if diag { (fx * std::f32::consts::PI).sin() } else { (fy * std::f32::consts::PI).sin() };
            let tv = clamp01(0.2 + w * 0.55 + if diag { 0.12 } else { 0.0 });
            (tv, clamp01(0.45 + w * 0.14), clamp01(0.26 + (1.0 - w) * 0.24))
        }
        "tiles" => {
            let fx = (u * scale).fract();
            let fy = (v * scale).fract();
            let groove = fx < 0.035 || fx > 0.965 || fy < 0.035 || fy > 0.965;
            let bevel = fx < 0.085 || fx > 0.915 || fy < 0.085 || fy > 0.915;
            let n = fbm(u, v, scale * 3.0, 4, seed) * 0.16;
            if groove { (1.0, 0.12, 0.9) }
            else if bevel { (0.35 + n, 0.55, 0.45) }
            else { (clamp01(n), 0.85 + n * 0.1, 0.22 + n) }
        }
        "plaster" => {
            let w = fbm(u, v, scale * 2.0, 4, seed) * 0.06;
            let n1 = smoothstep(0.24, 0.76, fbm(u + w, v + w, scale * 3.0, 5, seed + 5));
            let n2 = smoothstep(0.22, 0.78, fbm(u, v, scale * 12.0, 4, seed + 23));
            let speck = tile_noise(u, v, scale * 34.0, seed + 53);
            let tv = clamp01(n1 * 0.42 + n2 * 0.36 + speck * 0.22);
            (tv, clamp01(0.25 + n1 * 0.32 + n2 * 0.28 + speck * 0.15), clamp01(0.76 + n2 * 0.2))
        }
        "scales" => {
            let cols = scale * 2.0;
            let rows = scale * 2.0;
            let ry = v * rows;
            let row = ry.floor() as i32;
            let rx = u * cols + (row & 1) as f32 * 0.5;
            let fx = rx.fract() - 0.5;
            let fy = ry.fract();
            let d = (fx * fx + fy * fy).sqrt();
            let edge = clamp01(1.0 - d * 1.45);
            let grain = fbm(u, v, scale * 4.0, 3, seed) * 0.12;
            (clamp01(edge + grain), clamp01(0.2 + edge * 0.78), clamp01(0.35 + (1.0 - edge) * 0.42))
        }
        "lava" | "magma" => {
            // Molten glowing fissures over dark cracked basalt crust (c1=basalt, c2=molten orange-yellow)
            let w = fbm(u, v, scale * 1.5, 4, seed + 13) * 0.09;
            let (_, edge, _) = tile_voronoi(u + w, v - w, scale * 1.4, seed);
            let crack = 1.0 - smoothstep(0.015, 0.16, edge);
            let rock = fbm(u, v, scale * 5.0, 4, seed + 31);
            let t = clamp01(crack * 0.92 + rock * 0.16 * (1.0 - crack));
            let h = clamp01((1.0 - crack) * (0.55 + rock * 0.42));
            let r = clamp01(0.88 - crack * 0.65);
            (t, h, r)
        }
        "ice" | "crystal" => {
            // Faceted glacial ice & crystalline Voronoi fractures (c1=deep cyan-blue, c2=bright frost)
            let w = fbm(u, v, scale * 2.0, 3, seed + 11) * 0.04;
            let (d1, edge, cid) = tile_voronoi(u + w, v + w, scale * 1.8, seed);
            let facet = 1.0 - smoothstep(0.01, 0.08, edge);
            let frost = fbm(u, v, scale * 8.0, 4, seed + 29) * 0.25;
            let t = clamp01(facet * 0.75 + cid * 0.22 + frost * 0.65);
            let h = clamp01(0.75 - facet * 0.35 + (1.0 - d1) * 0.22);
            let r = clamp01(0.08 + facet * 0.32 + frost * 0.18);
            (t, h, r)
        }
        "cobble" | "cobblestone" => {
            // Fantasy RPG rounded cobblestones with deep mossy mortar joints (c1=stone, c2=mortar)
            let (d1, edge, cid) = tile_voronoi(u, v, scale * 1.6, seed);
            let mortar = 1.0 - smoothstep(0.03, 0.14, edge);
            let dome = (1.0 - d1 * 1.15).clamp(0.0, 1.0).powf(0.65);
            let speck = fbm(u, v, scale * 8.0, 4, seed + 19) * 0.22;
            let t = clamp01(mortar * 0.95 + (1.0 - mortar) * (cid * 0.28 + speck));
            let h = clamp01((1.0 - mortar) * (0.35 + dome * 0.62) + speck * 0.08);
            let r = clamp01(0.68 + mortar * 0.28);
            (t, h, r)
        }
        "hex_armor" | "scifi_panel" => {
            // Beveled hexagonal sci-fi armor plating with metallic panel variation
            let sx = u * scale * 2.0;
            let sy = v * scale * 2.0 * 1.1547;
            let gx = sx - (sx + 0.5).floor();
            let gy = sy - (sy + 0.5).floor();
            let d = gx.abs().max(gx.abs() * 0.5 + gy.abs() * 0.866);
            let seam = smoothstep(0.42, 0.48, d);
            let bevel = smoothstep(0.35, 0.42, d) * (1.0 - seam);
            let grain = tile_noise(u, v, scale * 18.0, seed + 41) * 0.12;
            let t = clamp01(seam * 0.9 + bevel * 0.35 + grain);
            let h = clamp01((1.0 - seam) * (0.85 - bevel * 0.28));
            let r = clamp01(0.24 + seam * 0.6 + grain * 0.4);
            (t, h, r)
        }
        "gradient" => (clamp01(v), 0.5, 0.5),
        "solid" => (0.0, 0.5, 0.5),
        _ => {
            // Rich multi-octave organic stone/soil/grass noise with domain warp
            let w = fbm(u, v, scale, 3, seed + 7) * 0.1;
            let n1 = fbm(u + w, v - w, scale * 2.0, 6, seed);
            let micro = tile_noise(u, v, scale * 16.0, seed + 37) * 0.14;
            let tv = clamp01(n1 * 0.86 + micro);
            (tv, tv, clamp01(0.5 + tv * 0.45))
        }
    }
}

fn generate_pixel_art_maps(data: &str) -> TextureMaps {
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
    let mut roughness = vec![190u8; w * h * 4];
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
            roughness[p4 + 3] = 255;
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
        width: w as u32,
        height: h as u32,
        albedo,
        roughness,
        normal,
        emissive,
        nearest: true,
    }
}

fn generate_texture_maps_uncached(recipe: &TextureRecipe) -> TextureMaps {
    if recipe.kind == "px" {
        return generate_pixel_art_maps(&recipe.data);
    }
    let size = recipe.res.clamp(16, 2048) as usize;
    let c1 = hex_to_rgb(&recipe.c1);
    let c2 = hex_to_rgb(&recipe.c2);
    let scale = recipe.scale.max(1.0);
    let seed = recipe.seed;
    let kind = recipe.kind.as_str();

    let mut albedo = vec![0u8; size * size * 4];
    let mut roughness = vec![0u8; size * size * 4];
    let mut height_map = vec![0.5f32; size * size];

    // Multithreaded generation for crisp 1K/2K maps in milliseconds!
    let threads = if size >= 512 {
        thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8)
    } else {
        1
    };
    let rows_per = (size + threads - 1) / threads;

    thread::scope(|scope| {
        let mut y0 = 0usize;
        for ((alb_c, rgh_c), h_c) in albedo
            .chunks_mut(rows_per * size * 4)
            .zip(roughness.chunks_mut(rows_per * size * 4))
            .zip(height_map.chunks_mut(rows_per * size))
        {
            let start_y = y0;
            let band_h = h_c.len() / size;
            y0 += band_h;
            scope.spawn(move || {
                for ly in 0..band_h {
                    let v = (start_y + ly) as f32 / size as f32;
                    for x in 0..size {
                        let u = x as f32 / size as f32;
                        let (t, h, rough) = eval_pattern(kind, u, v, scale, seed);
                        let lidx = ly * size + x;
                        h_c[lidx] = h;
                        let p4 = lidx * 4;
                        alb_c[p4] = lerp_f32(c1[0] as f32, c2[0] as f32, t).round() as u8;
                        alb_c[p4 + 1] = lerp_f32(c1[1] as f32, c2[1] as f32, t).round() as u8;
                        alb_c[p4 + 2] = lerp_f32(c1[2] as f32, c2[2] as f32, t).round() as u8;
                        alb_c[p4 + 3] = 255;

                        let rv = (clamp01(rough) * 255.0).round() as u8;
                        rgh_c[p4] = rv; rgh_c[p4 + 1] = rv; rgh_c[p4 + 2] = rv; rgh_c[p4 + 3] = 255;
                    }
                }
            });
        }
    });

    // Resolution-normalized Sobel Normal Map (consistent bump strength across 256px, 1K, and 2K!)
    let mut normal = vec![0u8; size * size * 4];
    let strength = recipe.bump.clamp(0.0, 1.5) * 2.1 * (size as f32 / 512.0).sqrt();
    let hm_ref = &height_map;

    thread::scope(|scope| {
        let mut y0 = 0usize;
        for norm_c in normal.chunks_mut(rows_per * size * 4) {
            let start_y = y0;
            let band_h = norm_c.len() / (size * 4);
            y0 += band_h;
            scope.spawn(move || {
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let ym = (y + size - 1) % size;
                    let yp = (y + 1) % size;
                    for x in 0..size {
                        let xm = (x + size - 1) % size;
                        let xp = (x + 1) % size;
                        let tl = hm_ref[ym * size + xm];
                        let tc = hm_ref[ym * size + x];
                        let tr = hm_ref[ym * size + xp];
                        let ml = hm_ref[y * size + xm];
                        let mr = hm_ref[y * size + xp];
                        let bl = hm_ref[yp * size + xm];
                        let bc = hm_ref[yp * size + x];
                        let br = hm_ref[yp * size + xp];

                        let dx = (tr + 2.0 * mr + br - (tl + 2.0 * ml + bl)) * strength;
                        let dy = (bl + 2.0 * bc + br - (tl + 2.0 * tc + tr)) * strength;
                        let dz = 1.0f32;
                        let inv = 1.0 / (dx * dx + dy * dy + dz * dz).sqrt();
                        let p4 = (ly * size + x) * 4;
                        norm_c[p4] = ((-dx * inv * 0.5 + 0.5) * 255.0).round() as u8;
                        norm_c[p4 + 1] = ((-dy * inv * 0.5 + 0.5) * 255.0).round() as u8;
                        norm_c[p4 + 2] = ((dz * inv * 0.5 + 0.5) * 255.0).round() as u8;
                        norm_c[p4 + 3] = 255;
                    }
                }
            });
        }
    });

    TextureMaps {
        width: size as u32,
        height: size as u32,
        albedo,
        roughness,
        normal,
        emissive: None,
        nearest: recipe.nearest,
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            c = if (c & 1) != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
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

pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = (width as usize) * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    let _ = enc.write_all(&raw);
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
