mod anime_face;
mod geo_mask;
mod graph;
pub mod img_decode;
mod img_tex;
mod jpeg_decode;
mod leaf_card;
mod nebula;
mod noise;
mod paint3d;
mod patterns;
mod patterns_stylized;
pub mod pbr_ops;
mod pixel_png;
mod webp_decode;
mod webp_vp8;
mod webp_vp8_tables;

#[allow(unused_imports)]
pub use img_decode::{decode_base64, decode_image_rgba, decode_png_rgba, encode_base64, probe_image_dimensions};
#[allow(unused_imports)]
pub use img_tex::{generate_pbr_from_albedo_ex, generate_pbr_from_albedo_png, PbrFromAlbedoOptions};
pub use noise::{hex_to_rgb, hex_to_rgb_f32};
pub use pixel_png::{crc32, encode_png};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::math::{clamp01, lerp_f32};
use patterns::{default_pattern_palette, eval_layer_mask, eval_pattern, LayerMaskKind, TexPattern};
use pixel_png::generate_pixel_art_maps;

static NEXT_TEXTURE_UID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_texture_uid() -> u64 {
    NEXT_TEXTURE_UID.fetch_add(1, Ordering::Relaxed)
}

/// Validate a parsed `TextureRecipe` against known procedural patterns, smart-layers, and special kinds.
/// Never allows unknown `tex=` kinds to silently fall back to corrupt defaults.
pub fn validate_texture_recipe(recipe: &TextureRecipe) -> Result<(), String> {
    let k = recipe.kind.trim().to_ascii_lowercase();
    if k.is_empty() {
        return Err("empty texture kind".into());
    }
    if matches!(
        k.as_str(),
        "px" | "img"
            | "anime_face"
            | "graph"
            | "leaf_card"
            | "foliage_card"
            | "blossom_cluster"
            | "sakura_cluster_alpha"
            | "pine_needles"
            | "pine_needles_alpha"
    ) {
        return Ok(());
    }
    if k.contains('+') && k.contains('@') {
        let Some((base_s, after_plus)) = k.split_once('+') else {
            return Err(format!("invalid smart-layer texture '{}'", recipe.kind));
        };
        let Some((over_s, after_at)) = after_plus.split_once('@') else {
            return Err(format!("invalid smart-layer texture '{}'", recipe.kind));
        };
        let mask_s = after_at.split(':').next().unwrap_or(after_at).trim();
        if TexPattern::try_from_str(base_s.trim()).is_none() {
            return Err(format!("unknown smart-layer base texture '{}' in '{}'", base_s.trim(), recipe.kind));
        }
        if TexPattern::try_from_str(over_s.trim()).is_none() {
            return Err(format!("unknown smart-layer overlay texture '{}' in '{}'", over_s.trim(), recipe.kind));
        }
        if LayerMaskKind::try_from_str(mask_s).is_none() {
            return Err(format!(
                "unknown smart-layer mask '{}' in '{}' (valid masks: noise, top, cavity, curv, edge, grad)",
                mask_s, recipe.kind
            ));
        }
        return Ok(());
    }
    if TexPattern::try_from_str(&k).is_some() {
        return Ok(());
    }
    Err(format!(
        "unknown tex= kind '{}' (valid: noise, wood, bark, stone, rock, brick, marble, cobble, plaster, brushed, metal, forged_steel, rust, circuit, carbon, fabric, tiles, scales, fur, foliage, water, lava, ice, checker, grid, stripes, voronoi, hex_armor, voxcube, nebula, roof_tiles, lattice_screen, woven_mat, ashlar_stone, bark_striated, diamond_wrap, window, corrugated, gradient, solid, leaf_card, graph:<...>, img:<path>, px:<...>, anime_face:<...>)",
        recipe.kind
    ))
}

#[derive(Clone, Copy)]
struct SmartLayerSpec {
    base_pat: TexPattern,
    over_pat: TexPattern,
    mask: LayerMaskKind,
    lo: f32,
    hi: f32,
    over_c1: [u8; 3],
    over_c2: [u8; 3],
}

fn rgb_to_hex_str(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Parse 1-line layered smart-material spec `base+overlay@mask[:lo..hi]` (e.g. `metal+rust@noise:0.45..0.75`).
fn parse_smart_layer(kind: &str, data: &str) -> Option<SmartLayerSpec> {
    let (base_s, after_plus) = kind.split_once('+')?;
    let (over_s, after_at) = after_plus.split_once('@')?;
    let (mask_s, range_opt) = match after_at.split_once(':') {
        Some((m, rng)) => (m, Some(rng)),
        None => (after_at, None),
    };
    let (mut lo, mut hi) = (0.35f32, 0.68f32);
    if let Some(rng) = range_opt {
        if let Some((a, b)) = rng.split_once("..") {
            lo = a.trim().parse::<f32>().unwrap_or(0.35).clamp(0.0, 0.98);
            hi = b.trim().parse::<f32>().unwrap_or(0.68).clamp(lo + 0.01, 1.0);
        }
    }
    let (mut over_c1, mut over_c2) = default_pattern_palette(over_s);
    for part in data.split(',').filter(|s| !s.is_empty()) {
        if let Some((k, v)) = part.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "oc1" => over_c1 = hex_to_rgb(v.trim()),
                "oc2" => over_c2 = hex_to_rgb(v.trim()),
                _ => {}
            }
        }
    }
    Some(SmartLayerSpec {
        base_pat: TexPattern::from_str(base_s.trim()),
        over_pat: TexPattern::from_str(over_s.trim()),
        mask: LayerMaskKind::from_str(mask_s.trim()),
        lo,
        hi,
        over_c1,
        over_c2,
    })
}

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

        // Detect 1-line Layered Smart-Material syntax: `base+overlay@mask[:lo..hi][,params...]` or `...:#c1,#c2,...`
        let head_probe = trimmed.split(',').next().unwrap_or(trimmed);
        let is_graph_prefix = trimmed.starts_with("graph:")
            || trimmed.starts_with("shader:")
            || trimmed.starts_with("layers:");
        if !is_graph_prefix && head_probe.contains('+') && head_probe.contains('@') {
            let (kind_raw, rest_opt) = if let Some((first_seg, comma_tail)) = trimmed.split_once(',') {
                if let Some((k_before_c, c_tail)) = first_seg.split_once(":#") {
                    (k_before_c, Some(format!("#{},{}", c_tail, comma_tail)))
                } else {
                    (first_seg, Some(comma_tail.to_string()))
                }
            } else if let Some((k_before_c, c_tail)) = trimmed.split_once(":#") {
                (k_before_c, Some(format!("#{}", c_tail)))
            } else {
                (trimmed, None)
            };
            r.kind = kind_raw.trim().to_lowercase();
            let base_name = r.kind.split('+').next().unwrap_or("noise");
            let (def_c1, def_c2) = default_pattern_palette(base_name);
            r.c1 = rgb_to_hex_str(def_c1);
            r.c2 = rgb_to_hex_str(def_c2);
            let mut over_kv: Vec<String> = Vec::new();
            if let Some(params) = rest_opt {
                let mut color_idx = 0;
                for part in params.split(',').filter(|s| !s.trim().is_empty()) {
                    if let Some((k, v)) = part.split_once('=') {
                        match k.trim().to_lowercase().as_str() {
                            "s" | "scale" => r.scale = v.parse().unwrap_or(4.0),
                            "b" | "bump" => r.bump = v.parse().unwrap_or(0.6),
                            "seed" => r.seed = v.parse().unwrap_or(1),
                            "res" => r.res = v.parse::<u32>().unwrap_or(1024).clamp(16, 2048),
                            "c1" => r.c1 = v.trim().to_string(),
                            "c2" => r.c2 = v.trim().to_string(),
                            "oc1" => over_kv.push(format!("oc1={}", v.trim())),
                            "oc2" => over_kv.push(format!("oc2={}", v.trim())),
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
            if !over_kv.is_empty() {
                r.data = over_kv.join(",");
            }
            return r;
        }

        let (kind_part, rest) = match trimmed.split_once(':') {
            Some((k, v)) => (k, Some(v)),
            None => (trimmed, None),
        };
        if !kind_part.is_empty() {
            r.kind = kind_part.to_lowercase();
        }
        if r.kind == "graph" || r.kind == "shader" || r.kind == "layers" {
            r.kind = "graph".into();
            if let Some(params) = rest {
                r.data = params.trim().to_string();
            }
            return r;
        }
        if r.kind == "anime_face" || r.kind == "anime_eye" {
            r.kind = "anime_face".into();
            r.nearest = false;
            r.bump = 0.0;
            r.res = 512;
            if let Some(params) = rest {
                r.data = params.trim().to_string();
            }
            return r;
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
                        "c3" => {
                            if !r.data.is_empty() { r.data.push(','); }
                            r.data.push_str(&format!("c3={}", v.trim()));
                        }
                        "filter" => r.nearest = v.trim().eq_ignore_ascii_case("nearest"),
                        "nearest" | "px" => r.nearest = v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"),
                        other => {
                            if matches!(r.kind.as_str(), "leaf_card" | "foliage_card" | "blossom_cluster" | "sakura_cluster_alpha" | "pine_needles" | "pine_needles_alpha") {
                                if !r.data.is_empty() { r.data.push(','); }
                                r.data.push_str(&format!("{}={}", other, v.trim()));
                            }
                        }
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

    /// Parse `tex=...` and, when the caller omitted explicit `c1`/`c2` colors on a procedural pattern,
    /// derive a harmonious palette from the material's `#hex` base color instead of overwriting it with `#cccccc/#444444`.
    pub fn parse_with_base_color(input: &str, base_hex: &str) -> Self {
        let mut r = Self::parse(input);
        let trimmed = input.trim();
        let is_special = matches!(
            r.kind.as_str(),
            "px" | "img"
                | "anime_face"
                | "graph"
                | "leaf_card"
                | "foliage_card"
                | "blossom_cluster"
                | "sakura_cluster_alpha"
                | "pine_needles"
                | "pine_needles_alpha"
        ) || (r.kind.contains('+') && r.kind.contains('@'));
        if !is_special && base_hex.trim().starts_with('#') {
            let has_explicit_color = trimmed
                .split_once(':')
                .map(|(_, rest)| {
                    rest.split(',').any(|part| {
                        let p = part.trim();
                        if let Some((k, _)) = p.split_once('=') {
                            matches!(k.trim().to_ascii_lowercase().as_str(), "c1" | "c2")
                        } else {
                            p.starts_with('#')
                        }
                    })
                })
                .unwrap_or(false);
            if !has_explicit_color {
                let rgb = hex_to_rgb(base_hex);
                let dark = [
                    (rgb[0] as f32 * 0.76).round().clamp(0.0, 255.0) as u8,
                    (rgb[1] as f32 * 0.76).round().clamp(0.0, 255.0) as u8,
                    (rgb[2] as f32 * 0.76).round().clamp(0.0, 255.0) as u8,
                ];
                r.c1 = rgb_to_hex_str(rgb);
                r.c2 = rgb_to_hex_str(dark);
            }
        }
        r
    }

    pub fn with_min_res(&self, min_res: u32) -> Self {
        if self.kind == "px" || self.kind == "img" || self.kind == "anime_face" {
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
        if self.kind == "anime_face" {
            return format!("anime_face:{}", self.data);
        }
        if self.kind == "graph" {
            return format!("graph:{}", self.data);
        }
        let mut out = format!("{}:{},{}", self.kind, self.c1, self.c2);
        if !self.data.is_empty() && !self.kind.contains('+') {
            out.push(',');
            out.push_str(&self.data);
        }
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
        if self.kind == "px" || self.kind == "img" || self.kind == "anime_face" || self.kind == "graph" {
            return format!("{}|{}|{:.3}|{}|{}", self.kind, self.data, self.bump, self.res, self.nearest);
        }
        format!(
            "{}|{}|{}|{}|{:.3}|{:.3}|{}|{}|{}",
            self.kind, self.data, self.c1, self.c2, self.scale, self.bump, self.seed, self.res, self.nearest
        )
    }
}

fn fmt_num(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub struct TextureMaps {
    pub uid: u64,
    pub width: u32,
    pub height: u32,
    pub albedo: Vec<u8>,
    pub roughness: Vec<u8>,
    pub normal: Vec<u8>,
    pub emissive: Option<Vec<u8>>,
    pub metallic: Option<Vec<u8>>,
    pub nearest: bool,
}

impl TextureMaps {
    #[inline]
    pub fn roughness_u8(&self, px_idx: usize) -> u8 {
        self.roughness.get(px_idx).copied().unwrap_or(128)
    }

    #[inline]
    pub fn roughness_at(&self, px_idx: usize) -> f32 {
        self.roughness_u8(px_idx) as f32 / 255.0
    }

    pub fn roughness_rgba_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.roughness.len() * 4);
        for &v in &self.roughness {
            out.push(v);
            out.push(v);
            out.push(v);
            out.push(255);
        }
        out
    }

    #[inline]
    pub fn metallic_u8(&self, px_idx: usize, fallback: u8) -> u8 {
        self.metallic
            .as_ref()
            .and_then(|m| m.get(px_idx).copied())
            .unwrap_or(fallback)
    }

    #[inline]
    pub fn metallic_at(&self, px_idx: usize, fallback: f32) -> f32 {
        match self.metallic.as_ref().and_then(|m| m.get(px_idx).copied()) {
            Some(v) => v as f32 / 255.0,
            None => fallback,
        }
    }

    pub fn metallic_rgba_bytes(&self, fallback: u8) -> Vec<u8> {
        let n = (self.width as usize).saturating_mul(self.height as usize);
        let mut out = Vec::with_capacity(n * 4);
        if let Some(ref met) = self.metallic {
            for &v in met {
                out.push(v);
                out.push(v);
                out.push(v);
                out.push(255);
            }
        } else {
            for _ in 0..n {
                out.push(fallback);
                out.push(fallback);
                out.push(fallback);
                out.push(255);
            }
        }
        out
    }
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
        let mb = cache_budget_mb("MESHFORGE_TEX_CACHE_MB", 64);
        Mutex::new(ByteLruCache::new(64, mb * 1024 * 1024))
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return hit;
        }
    }
    let built = Arc::new(generate_texture_maps_uncached(recipe));
    let bytes = built.albedo.len() + built.roughness.len() + built.normal.len()
        + built.emissive.as_ref().map(|e| e.len()).unwrap_or(0)
        + std::mem::size_of::<TextureMaps>();
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, Arc::clone(&built), bytes);
    }
    built
}

pub fn get_cached_texture_png(recipe: &TextureRecipe, map_kind: &str) -> Arc<Vec<u8>> {
    let key = format!("{}::{}", recipe.cache_key(), map_kind);
    let cache = PNG_CACHE.get_or_init(|| {
        let mb = cache_budget_mb("MESHFORGE_PNG_CACHE_MB", 8);
        Mutex::new(ByteLruCache::new(24, mb * 1024 * 1024))
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return hit;
        }
    }
    let maps = get_cached_texture_maps(recipe);
    let rough_rgba;
    let buf: &[u8] = match map_kind {
        "normal" => &maps.normal,
        "roughness" => {
            rough_rgba = maps.roughness_rgba_bytes();
            &rough_rgba
        }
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

pub fn texture_needs_mesh_geo(recipe: &TextureRecipe) -> bool {
    graph::recipe_needs_mesh_geo(recipe)
}

pub fn generate_texture_maps_for_mesh(
    recipe: &TextureRecipe,
    mesh: &crate::mesh::Mesh,
    wm: &crate::math::Mat4,
    min_res: u32,
) -> Arc<TextureMaps> {
    let up = recipe.with_min_res(min_res);
    if graph::recipe_needs_mesh_geo(&up) {
        Arc::new(normalize_roughness_r8(graph::generate_graph_maps_for_mesh(&up, mesh, wm)))
    } else {
        get_cached_texture_maps(&up)
    }
}



#[derive(Clone, Copy)]
struct SyncMutPtr<T>(*mut T);
unsafe impl<T: Send> Send for SyncMutPtr<T> {}
unsafe impl<T: Send> Sync for SyncMutPtr<T> {}
impl<T> SyncMutPtr<T> {
    #[inline]
    fn ptr(self) -> *mut T { self.0 }
}

fn normalize_roughness_r8(mut maps: TextureMaps) -> TextureMaps {
    let px_cnt = (maps.width as usize).saturating_mul(maps.height as usize);
    if maps.roughness.len() == px_cnt * 4 {
        let mut r8 = Vec::with_capacity(px_cnt);
        for c in maps.roughness.chunks_exact(4) {
            r8.push(c[0]);
        }
        maps.roughness = r8;
    }
    maps
}

fn generate_texture_maps_uncached(recipe: &TextureRecipe) -> TextureMaps {
    if recipe.kind == "px" {
        return normalize_roughness_r8(generate_pixel_art_maps(&recipe.data));
    }
    if recipe.kind == "img" {
        return normalize_roughness_r8(img_tex::load_external_image_maps(recipe));
    }
    if recipe.kind == "anime_face" {
        return normalize_roughness_r8(anime_face::generate_anime_face_maps(&recipe.data, recipe.res));
    }
    if recipe.kind == "graph" {
        return normalize_roughness_r8(graph::generate_graph_maps(recipe));
    }
    if matches!(recipe.kind.as_str(), "leaf_card" | "foliage_card" | "blossom_cluster" | "sakura_cluster_alpha" | "pine_needles" | "pine_needles_alpha") {
        return normalize_roughness_r8(leaf_card::generate_leaf_card_maps(recipe));
    }
    let size = recipe.res.clamp(16, 2048) as usize;
    let c1 = hex_to_rgb(&recipe.c1);
    let c2 = hex_to_rgb(&recipe.c2);
    let scale = recipe.scale.max(1.0);
    let seed = recipe.seed;
    let smart_layer = parse_smart_layer(&recipe.kind, &recipe.data);
    let kind = smart_layer.map(|l| l.base_pat).unwrap_or_else(|| TexPattern::from_str(recipe.kind.as_str()));
    let is_nebula = smart_layer.is_none() && matches!(kind, TexPattern::Nebula);
    let nebula_c3 = {
        let mut c3 = [255u8, 170, 108];
        for part in recipe.data.split(',').filter(|s| !s.is_empty()) {
            if let Some((k, v)) = part.split_once('=') {
                if k.trim().eq_ignore_ascii_case("c3") {
                    c3 = hex_to_rgb(v.trim());
                }
            }
        }
        c3
    };
    let is_wood = matches!(kind, TexPattern::Wood);
    let (dark_c, light_c) = {
        let l1 = 0.299 * c1[0] as f32 + 0.587 * c1[1] as f32 + 0.114 * c1[2] as f32;
        let l2 = 0.299 * c2[0] as f32 + 0.587 * c2[1] as f32 + 0.114 * c2[2] as f32;
        if l1 <= l2 { (c1, c2) } else { (c2, c1) }
    };

    let mut albedo = vec![0u8; size * size * 4];
    let mut roughness = vec![0u8; size * size];
    let mut height_map = vec![0.5f32; size * size];
    let mut nebula_em = if is_nebula { vec![0u8; size * size * 4] } else { Vec::new() };
    let has_proc_metal = matches!(
        kind,
        TexPattern::Rust | TexPattern::Circuit | TexPattern::HexArmor | TexPattern::ForgedSteel | TexPattern::Corrugated
    );
    let mut metallic_buf = if has_proc_metal { vec![0u8; size * size] } else { Vec::new() };

    let alb_ptr = SyncMutPtr(albedo.as_mut_ptr());
    let rgh_ptr = SyncMutPtr(roughness.as_mut_ptr());
    let hm_ptr = SyncMutPtr(height_map.as_mut_ptr());
    let nem_ptr = SyncMutPtr(nebula_em.as_mut_ptr());
    let met_ptr = SyncMutPtr(metallic_buf.as_mut_ptr());
    let inv_size = 1.0 / size as f32;

    let eval_rows = |y0: usize, y1: usize| {
        let alb_base = alb_ptr.ptr();
        let rgh_base = rgh_ptr.ptr();
        let hm_base = hm_ptr.ptr();
        let nem_base = nem_ptr.ptr();
        let met_base = met_ptr.ptr();
        for y in y0..y1 {
            let v = y as f32 * inv_size;
            let row = y * size;
            for x in 0..size {
                let u = x as f32 * inv_size;
                let idx = row + x;
                let p4 = idx * 4;
                if is_nebula {
                    let (alb_f, em_f, h, rough) = nebula::eval_nebula_pixel(u, v, scale, seed, c1, c2, nebula_c3);
                    let rv = (clamp01(rough) * 255.0).round() as u8;
                    unsafe {
                        *hm_base.add(idx) = h;
                        *rgh_base.add(idx) = rv;
                        *alb_base.add(p4) = alb_f[0].round().clamp(0.0, 255.0) as u8;
                        *alb_base.add(p4 + 1) = alb_f[1].round().clamp(0.0, 255.0) as u8;
                        *alb_base.add(p4 + 2) = alb_f[2].round().clamp(0.0, 255.0) as u8;
                        *alb_base.add(p4 + 3) = 255;
                        *nem_base.add(p4) = em_f[0].round().clamp(0.0, 255.0) as u8;
                        *nem_base.add(p4 + 1) = em_f[1].round().clamp(0.0, 255.0) as u8;
                        *nem_base.add(p4 + 2) = em_f[2].round().clamp(0.0, 255.0) as u8;
                        *nem_base.add(p4 + 3) = 255;
                    }
                    continue;
                }
                let (t, mut h, mut rough) = eval_pattern(kind, u, v, scale, seed);
                let (mut rf, mut gf, mut bf) = if is_wood {
                    // Real crevice AO in recessed plank V-grooves so joints are always dark
                    let ao = 0.24 + 0.76 * clamp01((h - 0.03) / 0.30);
                    (
                        lerp_f32(dark_c[0] as f32, light_c[0] as f32, t) * ao,
                        lerp_f32(dark_c[1] as f32, light_c[1] as f32, t) * ao,
                        lerp_f32(dark_c[2] as f32, light_c[2] as f32, t) * ao,
                    )
                } else {
                    (
                        lerp_f32(c1[0] as f32, c2[0] as f32, t),
                        lerp_f32(c1[1] as f32, c2[1] as f32, t),
                        lerp_f32(c1[2] as f32, c2[2] as f32, t),
                    )
                };
                let mut met_f = match kind {
                    // Bare steel (low t) is metallic; oxidized rust patches (high t) are dielectric!
                    TexPattern::Rust => clamp01(0.92 - t * 0.88),
                    // Copper traces/pads are metallic; dark PCB substrate is dielectric!
                    TexPattern::Circuit => if t > 0.55 { 0.94 } else { 0.06 },
                    // Armor plates are metallic; recessed dark rubber seams are matte dielectric!
                    TexPattern::HexArmor => if h > 0.36 { 0.88 } else { 0.08 },
                    // Polished Damascus/hamon steel vs dark forged patina creases
                    TexPattern::ForgedSteel => clamp01(0.62 + h * 0.36),
                    // Galvanized sheet steel ridges gleam; oxidized seams & grime troughs are rougher
                    TexPattern::Corrugated => clamp01(0.78 - t * 0.46),
                    _ => 0.0,
                };
                if let Some(layer) = smart_layer {
                    let m = eval_layer_mask(layer.mask, u, v, h, scale, seed, layer.lo, layer.hi);
                    if m > 1e-4 {
                        let (ot, oh, orough) = eval_pattern(layer.over_pat, u, v, scale, seed.wrapping_add(79));
                        let or = lerp_f32(layer.over_c1[0] as f32, layer.over_c2[0] as f32, ot);
                        let og = lerp_f32(layer.over_c1[1] as f32, layer.over_c2[1] as f32, ot);
                        let ob = lerp_f32(layer.over_c1[2] as f32, layer.over_c2[2] as f32, ot);
                        rf = lerp_f32(rf, or, m);
                        gf = lerp_f32(gf, og, m);
                        bf = lerp_f32(bf, ob, m);
                        // Subtle flaking/coat lip along mask transition boosts normal micro-relief
                        h = clamp01(lerp_f32(h, oh, m) + m * (1.0 - m) * 0.08);
                        rough = lerp_f32(rough, orough, m);
                        if has_proc_metal {
                            let over_m = if matches!(layer.over_pat, TexPattern::Brushed | TexPattern::ForgedSteel | TexPattern::HexArmor) { 0.9 } else { 0.04 };
                            met_f = lerp_f32(met_f, over_m, m);
                        }
                    }
                }
                let r = rf.round().clamp(0.0, 255.0) as u8;
                let g = gf.round().clamp(0.0, 255.0) as u8;
                let b = bf.round().clamp(0.0, 255.0) as u8;
                let rv = (clamp01(rough) * 255.0).round() as u8;
                // SAFETY: Each (y0..y1) chunk covers a strictly disjoint set of rows.
                unsafe {
                    *hm_base.add(idx) = h;
                    *rgh_base.add(idx) = rv;
                    if has_proc_metal {
                        *met_base.add(idx) = (clamp01(met_f) * 255.0).round() as u8;
                    }
                    *alb_base.add(p4) = r;
                    *alb_base.add(p4 + 1) = g;
                    *alb_base.add(p4 + 2) = b;
                    *alb_base.add(p4 + 3) = 255;
                }
            }
        }
    };

    if size >= 256 {
        crate::pool::parallel_chunks(size, 16, eval_rows);
    } else {
        eval_rows(0, size);
    }

    // Substance-grade height-derived crevice micro-AO, correlated roughness breakup & subtle macro tonal variation
    if !is_nebula
        && !matches!(
            kind,
            TexPattern::Solid | TexPattern::Gradient | TexPattern::Checker | TexPattern::VoxCube | TexPattern::Lava | TexPattern::Water | TexPattern::Window
        )
    {
        let met_opt = if has_proc_metal { Some(metallic_buf.as_mut_slice()) } else { None };
        pbr_ops::enhance_pbr_from_height(&mut albedo, &mut roughness, met_opt, &height_map, size, size, seed, 0.85);
    }

    // Multi-scale Scharr Normal Map (preserves fine, meso, and macro bevels across GPU mipmaps!)
    let normal = pbr_ops::height_to_normal_multiscale(&height_map, size, size, recipe.bump, true);

    let emissive = if is_nebula {
        Some(nebula_em)
    } else if matches!(kind, TexPattern::VoxCube) {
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
    } else if matches!(kind, TexPattern::Window) {
        // Selective warm interior glow ONLY in ~35% of lit panes (zero glow on mullions or unlit panes)
        let mut em = vec![0u8; size * size * 4];
        let cols = scale.max(1.0);
        let rows = (scale * 1.25).max(1.0);
        for y in 0..size {
            let vf = y as f32 / size as f32;
            let gy = vf * rows;
            let iy = gy.floor() as i32;
            let fy = gy.fract();
            for x in 0..size {
                let uf = x as f32 / size as f32;
                let gx = uf * cols;
                let ix = gx.floor() as i32;
                let fx = gx.fract();
                let p4 = (y * size + x) * 4;
                if fx < 0.06 || fx > 0.94 || fy < 0.06 || fy > 0.94 {
                    em[p4 + 3] = 255;
                    continue;
                }
                let pane_h = ((ix.wrapping_mul(374761393) ^ iy.wrapping_mul(668265263) ^ seed.wrapping_mul(1442695041)) as u32)
                    .wrapping_mul(2654435761);
                let pane_f = (pane_h & 0xFFFF) as f32 / 65535.0;
                if pane_f > 0.64 {
                    let warm = (0.35 + fy * 0.65) * (1.0 - (fx - 0.5).abs() * 0.95).clamp(0.25, 1.0);
                    let blind = if pane_f < 0.80 && fy > 0.35 {
                        0.45 + 0.55 * (((fy * 14.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5)
                    } else {
                        1.0
                    };
                    let g = (warm * blind).clamp(0.0, 1.0);
                    em[p4] = (255.0 * g).round() as u8;
                    em[p4 + 1] = (206.0 * g).round() as u8;
                    em[p4 + 2] = (128.0 * g).round() as u8;
                }
                em[p4 + 3] = 255;
            }
        }
        Some(em)
    } else {
        None
    };

    TextureMaps {
        uid: next_texture_uid(),
        width: size as u32,
        height: size as u32,
        albedo,
        roughness,
        normal,
        emissive,
        metallic: if has_proc_metal { Some(metallic_buf) } else { None },
        nearest: recipe.nearest,
    }
}

