mod img_tex;
mod noise;
mod patterns;
mod pixel_png;

pub use img_tex::generate_pbr_from_albedo_png;
pub use noise::{hex_to_rgb, hex_to_rgb_f32};
pub use pixel_png::{crc32, encode_png};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::math::{clamp01, lerp_f32};
use patterns::{eval_pattern, TexPattern};
use pixel_png::generate_pixel_art_maps;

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
            res: 1024,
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
        if r.kind == "img" || r.kind == "image" || r.kind == "file" {
            r.kind = "img".into();
            r.bump = 0.45;
            r.res = 0;
            if let Some(params) = rest {
                r.data = params.trim().to_string();
                for part in params.split(',') {
                    if let Some((k, v)) = part.split_once('=') {
                        match k.trim().to_lowercase().as_str() {
                            "b" | "bump" => r.bump = v.parse().unwrap_or(0.45),
                            "filter" => r.nearest = v.trim().eq_ignore_ascii_case("nearest"),
                            "nearest" => r.nearest = v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"),
                            _ => {}
                        }
                    }
                }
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
                        "res" => r.res = v.parse::<u32>().unwrap_or(1024).clamp(16, 2048),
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
        if self.kind == "px" || self.kind == "img" {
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
        if self.kind == "img" {
            return format!("img:{}", self.data);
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
        if self.res != 1024 {
            out.push_str(&format!(",res={}", self.res));
        }
        if self.nearest {
            out.push_str(",filter=nearest");
        }
        out
    }

    pub fn cache_key(&self) -> String {
        if self.kind == "px" || self.kind == "img" {
            return format!("{}|{}|{:.3}|{}", self.kind, self.data, self.bump, self.nearest);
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

struct ByteLruCache<V> {
    map: HashMap<String, (Arc<V>, usize, u64)>,
    total_bytes: usize,
    tick: u64,
    max_entries: usize,
    max_bytes: usize,
}

impl<V> ByteLruCache<V> {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self { map: HashMap::new(), total_bytes: 0, tick: 0, max_entries, max_bytes }
    }

    fn get(&mut self, key: &str) -> Option<Arc<V>> {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        self.map.get_mut(key).map(|(v, _, ts)| {
            *ts = t;
            Arc::clone(v)
        })
    }

    fn insert(&mut self, key: String, val: Arc<V>, bytes: usize) {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        if let Some((_, old_b, _)) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old_b);
        }
        while !self.map.is_empty()
            && (self.map.len() >= self.max_entries || self.total_bytes + bytes > self.max_bytes)
        {
            if let Some(oldest_k) = self.map.iter().min_by_key(|(_, (_, _, ts))| *ts).map(|(k, _)| k.clone()) {
                if let Some((_, b, _)) = self.map.remove(&oldest_k) {
                    self.total_bytes = self.total_bytes.saturating_sub(b);
                }
            } else {
                break;
            }
        }
        self.total_bytes += bytes;
        self.map.insert(key, (val, bytes, t));
    }
}

static TEX_CACHE: OnceLock<Mutex<ByteLruCache<TextureMaps>>> = OnceLock::new();
static PNG_CACHE: OnceLock<Mutex<ByteLruCache<Vec<u8>>>> = OnceLock::new();

fn cache_budget_mb(env_key: &str, default_mb: usize) -> usize {
    std::env::var(env_key)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(default_mb)
        .clamp(4, 512)
}

pub fn get_cached_texture_maps(recipe: &TextureRecipe) -> Arc<TextureMaps> {
    let key = recipe.cache_key();
    let cache = TEX_CACHE.get_or_init(|| {
        let mb = cache_budget_mb("MESHFORGE_TEX_CACHE_MB", 48);
        Mutex::new(ByteLruCache::new(24, mb * 1024 * 1024))
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return hit;
        }
    }
    let built = Arc::new(generate_texture_maps_uncached(recipe));
    let bytes = built.albedo.len() + built.roughness.len() + built.normal.len()
        + built.emissive.as_ref().map(|e| e.len()).unwrap_or(0);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, Arc::clone(&built), bytes);
    }
    built
}

pub fn get_cached_texture_png(recipe: &TextureRecipe, map_kind: &str) -> Arc<Vec<u8>> {
    let key = format!("{}::{}", recipe.cache_key(), map_kind);
    let cache = PNG_CACHE.get_or_init(|| {
        let mb = cache_budget_mb("MESHFORGE_PNG_CACHE_MB", 16);
        Mutex::new(ByteLruCache::new(48, mb * 1024 * 1024))
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return hit;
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
    let bytes = png.len();
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, Arc::clone(&png), bytes);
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



fn generate_texture_maps_uncached(recipe: &TextureRecipe) -> TextureMaps {
    if recipe.kind == "px" {
        return generate_pixel_art_maps(&recipe.data);
    }
    if recipe.kind == "img" {
        return img_tex::load_external_image_maps(recipe);
    }
    let size = recipe.res.clamp(16, 2048) as usize;
    let c1 = hex_to_rgb(&recipe.c1);
    let c2 = hex_to_rgb(&recipe.c2);
    let scale = recipe.scale.max(1.0);
    let seed = recipe.seed;
    let kind = TexPattern::from_str(recipe.kind.as_str());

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
                        if matches!(kind, TexPattern::Wood) {
                            let l1 = 0.299 * c1[0] as f32 + 0.587 * c1[1] as f32 + 0.114 * c1[2] as f32;
                            let l2 = 0.299 * c2[0] as f32 + 0.587 * c2[1] as f32 + 0.114 * c2[2] as f32;
                            let (dark_c, light_c) = if l1 <= l2 { (c1, c2) } else { (c2, c1) };
                            // Real crevice AO in recessed plank V-grooves so joints are always dark
                            let ao = 0.24 + 0.76 * clamp01((h - 0.03) / 0.30);
                            alb_c[p4] = (lerp_f32(dark_c[0] as f32, light_c[0] as f32, t) * ao).round().clamp(0.0, 255.0) as u8;
                            alb_c[p4 + 1] = (lerp_f32(dark_c[1] as f32, light_c[1] as f32, t) * ao).round().clamp(0.0, 255.0) as u8;
                            alb_c[p4 + 2] = (lerp_f32(dark_c[2] as f32, light_c[2] as f32, t) * ao).round().clamp(0.0, 255.0) as u8;
                            alb_c[p4 + 3] = 255;
                        } else {
                            alb_c[p4] = lerp_f32(c1[0] as f32, c2[0] as f32, t).round() as u8;
                            alb_c[p4 + 1] = lerp_f32(c1[1] as f32, c2[1] as f32, t).round() as u8;
                            alb_c[p4 + 2] = lerp_f32(c1[2] as f32, c2[2] as f32, t).round() as u8;
                            alb_c[p4 + 3] = 255;
                        }

                        let rv = (clamp01(rough) * 255.0).round() as u8;
                        rgh_c[p4] = rv; rgh_c[p4 + 1] = rv; rgh_c[p4 + 2] = rv; rgh_c[p4 + 3] = 255;
                    }
                }
            });
        }
    });

    // Resolution-normalized Sobel Normal Map (skip Sobel entirely when bump <= 0)
    let mut normal = vec![0u8; size * size * 4];
    let strength = recipe.bump.clamp(0.0, 1.5) * 2.1 * (size as f32 / 512.0).sqrt();
    if strength <= 1e-4 {
        for px in normal.chunks_exact_mut(4) {
            px[0] = 128; px[1] = 128; px[2] = 255; px[3] = 255;
        }
    } else {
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
                        let ym = if y == 0 { size - 1 } else { y - 1 };
                        let yp = if y + 1 == size { 0 } else { y + 1 };
                        let r_m = ym * size;
                        let r_c = y * size;
                        let r_p = yp * size;
                        for x in 0..size {
                            let xm = if x == 0 { size - 1 } else { x - 1 };
                            let xp = if x + 1 == size { 0 } else { x + 1 };
                            let tl = hm_ref[r_m + xm];
                            let tc = hm_ref[r_m + x];
                            let tr = hm_ref[r_m + xp];
                            let ml = hm_ref[r_c + xm];
                            let mr = hm_ref[r_c + xp];
                            let bl = hm_ref[r_p + xm];
                            let bc = hm_ref[r_p + x];
                            let br = hm_ref[r_p + xp];

                            let dx = (tr + 2.0 * mr + br - (tl + 2.0 * ml + bl)) * strength;
                            let dy = (bl + 2.0 * bc + br - (tl + 2.0 * tc + tr)) * strength;
                            let inv = 1.0 / (dx * dx + dy * dy + 1.0).sqrt();
                            let p4 = (ly * size + x) * 4;
                            norm_c[p4] = ((-dx * inv * 0.5 + 0.5) * 255.0).round() as u8;
                            norm_c[p4 + 1] = ((-dy * inv * 0.5 + 0.5) * 255.0).round() as u8;
                            norm_c[p4 + 2] = ((inv * 0.5 + 0.5) * 255.0).round() as u8;
                            norm_c[p4 + 3] = 255;
                        }
                    }
                });
            }
        });
    }

    let emissive = if matches!(kind, TexPattern::VoxCube) {
        let mut em = vec![0u8; size * size * 4];
        for y in 0..size {
            let vf = y as f32 / size as f32;
            let gy = (vf * 4.0).floor() as i32;
            let sv = (vf * 4.0).fract();
            for x in 0..size {
                let uf = x as f32 / size as f32;
                let gx = (uf * 4.0).floor() as i32;
                let su = (uf * 4.0).fract();
                let tile_id = ((gx.wrapping_mul(7) ^ gy.wrapping_mul(13) ^ seed) & 15) as f32 / 15.0;
                // Razor-sharp cyan internal-reflection rim + smooth sapphire-cobalt tile depth (no polka-dot spikes!)
                let edge_d = su.min(1.0 - su).min(sv).min(1.0 - sv);
                let seam_mask = ((edge_d - 0.010) / 0.014).clamp(0.0, 1.0);
                let rim = seam_mask * (1.0 - ((edge_d - 0.018) / 0.062).clamp(0.0, 1.0)).powf(1.8);
                let hi_rim = seam_mask * (1.0 - ((su.min(1.0 - sv) - 0.018) / 0.085).clamp(0.0, 1.0)).powf(1.6);
                let inner = (0.08 + (1.0 - tile_id) * 0.24) * (0.62 + 0.38 * (1.0 - sv)) * seam_mask;
                let glow_c1 = (hi_rim * 0.68 + rim * 0.42 + (1.0 - tile_id) * 0.14 * seam_mask).clamp(0.0, 1.0);
                let glow_c2 = (inner + rim * 0.22).clamp(0.0, 1.0);
                let p4 = (y * size + x) * 4;
                em[p4] = (c1[0] as f32 * glow_c1 + c2[0] as f32 * glow_c2).round().clamp(0.0, 255.0) as u8;
                em[p4 + 1] = (c1[1] as f32 * glow_c1 + c2[1] as f32 * glow_c2).round().clamp(0.0, 255.0) as u8;
                em[p4 + 2] = (c1[2] as f32 * glow_c1 + c2[2] as f32 * glow_c2).round().clamp(0.0, 255.0) as u8;
                em[p4 + 3] = 255;
            }
        }
        Some(em)
    } else {
        None
    };

    TextureMaps {
        width: size as u32,
        height: size as u32,
        albedo,
        roughness,
        normal,
        emissive,
        nearest: recipe.nearest,
    }
}

