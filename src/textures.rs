use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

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
            res: 256,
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
        if let Some(params) = rest {
            let mut color_idx = 0;
            for part in params.split(',').filter(|s| !s.is_empty()) {
                if let Some((k, v)) = part.split_once('=') {
                    match k.trim().to_lowercase().as_str() {
                        "s" | "scale" => r.scale = v.parse().unwrap_or(4.0),
                        "b" | "bump" => r.bump = v.parse().unwrap_or(0.6),
                        "seed" => r.seed = v.parse().unwrap_or(1),
                        "res" => r.res = v.parse::<u32>().unwrap_or(256).clamp(32, 512),
                        "c1" => r.c1 = v.trim().to_string(),
                        "c2" => r.c2 = v.trim().to_string(),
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

    pub fn format_compact(&self) -> String {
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
        if self.res != 256 {
            out.push_str(&format!(",res={}", self.res));
        }
        out
    }

    pub fn cache_key(&self) -> String {
        format!(
            "{}|{}|{}|{:.3}|{:.3}|{}|{}",
            self.kind, self.c1, self.c2, self.scale, self.bump, self.seed, self.res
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
        if guard.len() >= 48 {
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
        _ => &maps.albedo,
    };
    let png = Arc::new(encode_png(maps.width, maps.height, buf));
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 96 {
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

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn tile_noise(u: f32, v: f32, period: f32, seed: i32) -> f32 {
    let p = period.round().max(1.0) as i32;
    let x = u * p as f32;
    let y = v * p as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = fade(x - x0 as f32);
    let fy = fade(y - y0 as f32);
    let ix0 = x0.rem_euclid(p);
    let iy0 = y0.rem_euclid(p);
    let ix1 = (ix0 + 1) % p;
    let iy1 = (iy0 + 1) % p;
    let v00 = hash2(ix0, iy0, seed);
    let v10 = hash2(ix1, iy0, seed);
    let v01 = hash2(ix0, iy1, seed);
    let v11 = hash2(ix1, iy1, seed);
    lerp_f32(lerp_f32(v00, v10, fx), lerp_f32(v01, v11, fx), fy)
}

fn fbm(u: f32, v: f32, base_period: f32, octaves: i32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut period = base_period.max(1.0);
    for i in 0..octaves {
        sum += tile_noise(u, v, period, seed + i * 31) * amp;
        norm += amp;
        amp *= 0.5;
        period *= 2.0;
    }
    sum / norm
}

fn tile_voronoi(u: f32, v: f32, cells: f32, seed: i32) -> (f32, f32) {
    let p = cells.round().max(2.0) as i32;
    let x = u * p as f32;
    let y = v * p as f32;
    let gx = x.floor() as i32;
    let gy = y.floor() as i32;
    let mut min_d = 999.0f32;
    let mut min_d2 = 999.0f32;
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
            } else if d < min_d2 {
                min_d2 = d;
            }
        }
    }
    (clamp01(min_d), clamp01((min_d2 - min_d) * 2.2))
}

fn generate_texture_maps_uncached(recipe: &TextureRecipe) -> TextureMaps {
    let size = recipe.res.clamp(32, 512) as usize;
    let c1 = hex_to_rgb(&recipe.c1);
    let c2 = hex_to_rgb(&recipe.c2);
    let scale = recipe.scale.max(1.0);
    let seed = recipe.seed;
    let kind = recipe.kind.as_str();

    let mut albedo = vec![0u8; size * size * 4];
    let mut roughness = vec![0u8; size * size * 4];
    let mut height_map = vec![0.5f32; size * size];

    for y in 0..size {
        let v = y as f32 / size as f32;
        for x in 0..size {
            let u = x as f32 / size as f32;
            let (t, h, rough) = match kind {
                "checker" => {
                    let cx = (u * scale * 2.0).floor() as i32 & 1;
                    let cy = (v * scale * 2.0).floor() as i32 & 1;
                    let tv = if (cx ^ cy) != 0 { 1.0 } else { 0.0 };
                    (tv, if tv > 0.5 { 0.65 } else { 0.35 }, if tv > 0.5 { 0.3 } else { 0.6 })
                }
                "brick" => {
                    let rows = scale * 2.0;
                    let cols = scale;
                    let ry = v * rows;
                    let row = ry.floor() as i32;
                    let rx = u * cols + (row & 1) as f32 * 0.5;
                    let fx = rx - rx.floor();
                    let fy = ry - row as f32;
                    let mortar = fx < 0.06 || fx > 0.94 || fy < 0.1 || fy > 0.9;
                    let grain = fbm(u, v, scale * 4.0, 3, seed) * 0.25;
                    let tone = hash2((rx.floor() as i32).rem_euclid(cols.max(1.0) as i32), row.rem_euclid(rows.max(1.0) as i32), seed) * 0.18;
                    if mortar {
                        (1.0, 0.15 + grain * 0.2, 0.92)
                    } else {
                        (clamp01(tone + grain * 0.4), 0.78 + grain * 0.2, 0.7 + grain * 0.2)
                    }
                }
                "wood" => {
                    let warp = fbm(u, v, scale, 4, seed) * 0.35;
                    let ring = ((u * scale * 2.5 + warp * 4.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                    let fiber = fbm(u * 0.5, v * 4.0, scale * 2.0, 3, seed + 5) * 0.3;
                    let tv = clamp01(ring * 0.75 + fiber);
                    (tv, clamp01(0.4 + ring * 0.35 + fiber * 0.25), clamp01(0.45 + (1.0 - ring) * 0.35))
                }
                "marble" => {
                    let turb = fbm(u, v, scale, 4, seed);
                    let vein = ((u * scale + v * scale * 0.5 + turb * 2.8) * std::f32::consts::PI).sin().abs();
                    let fine = clamp01((1.0 - vein).powi(4)) * 0.72 + fbm(u, v, scale * 2.0, 3, seed + 13) * 0.14;
                    (clamp01(fine), clamp01(0.55 - fine * 0.15), clamp01(0.18 + fine * 0.22))
                }
                "voronoi" => {
                    let (_, edge) = tile_voronoi(u, v, scale * 2.0, seed);
                    let n = fbm(u, v, scale * 2.0, 3, seed + 11) * 0.15;
                    (clamp01(edge * 0.85 + n), clamp01(edge * 0.9 + n), clamp01(0.85 - edge * 0.35))
                }
                "grid" => {
                    let gx = (u * scale).fract();
                    let gy = (v * scale).fract();
                    let line = gx < 0.05 || gy < 0.05 || gx > 0.95 || gy > 0.95;
                    let sub = (u * scale * 4.0).fract() < 0.03 || (v * scale * 4.0).fract() < 0.03;
                    let tv = if line { 1.0 } else if sub { 0.35 } else { 0.0 };
                    let hv = if line { 0.2 } else if sub { 0.45 } else { 0.75 };
                    (tv, hv, if line { 0.8 } else { 0.35 })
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
                    if pad {
                        (1.0, 0.95, 0.25)
                    } else if trace_h || trace_v {
                        (0.82, 0.72, 0.28)
                    } else {
                        (0.05, 0.25, 0.68)
                    }
                }
                "rust" => {
                    let n1 = fbm(u, v, scale, 5, seed);
                    let n2 = fbm(u, v, scale * 3.0, 3, seed + 41);
                    let tv = clamp01((n1 - 0.32) * 2.2 + n2 * 0.25);
                    (tv, clamp01(0.75 - tv * 0.45 + n2 * 0.15), clamp01(0.3 + tv * 0.65))
                }
                "fabric" => {
                    let wx = (u * scale * 16.0 * std::f32::consts::PI).sin() * 0.5 + 0.5;
                    let wy = (v * scale * 16.0 * std::f32::consts::PI).sin() * 0.5 + 0.5;
                    let alt = (((u * scale * 16.0).floor() as i32 + (v * scale * 16.0).floor() as i32) & 1) != 0;
                    let weave = if alt { wx } else { wy };
                    let n = fbm(u, v, scale * 2.0, 2, seed) * 0.15;
                    (clamp01(weave * 0.7 + n), clamp01(0.3 + weave * 0.55), 0.88)
                }
                "stripes" => {
                    let tv = if ((u + v) * scale).fract() < 0.5 { 0.0 } else { 1.0 };
                    (tv, 0.5, if tv > 0.5 { 0.35 } else { 0.55 })
                }
                "brushed" => {
                    let streak = fbm(u * 0.25, v * 3.0, scale, 3, seed);
                    let fine = tile_noise(u * 0.5, v * 6.0, scale * 3.0, seed + 7) * 0.18;
                    let tv = clamp01(streak * 0.65 + fine);
                    (tv, clamp01(0.48 + tv * 0.12), clamp01(0.22 + tv * 0.16))
                }
                "carbon" => {
                    // Satin anti-aliased twill weave (no glittery high-frequency aliasing)
                    let cs = (scale * 3.0).clamp(3.0, 14.0);
                    let ix = (u * cs).floor() as i32;
                    let iy = (v * cs).floor() as i32;
                    let fx = (u * cs).fract();
                    let fy = (v * cs).fract();
                    let diag = ((ix + iy) & 1) != 0;
                    let w = if diag { (fx * std::f32::consts::PI).sin() } else { (fy * std::f32::consts::PI).sin() };
                    let tv = clamp01(0.2 + w * 0.55 + if diag { 0.12 } else { 0.0 });
                    (tv, clamp01(0.45 + w * 0.14), clamp01(0.28 + (1.0 - w) * 0.22))
                }
                "tiles" => {
                    let fx = (u * scale).fract();
                    let fy = (v * scale).fract();
                    let groove = fx < 0.04 || fx > 0.96 || fy < 0.04 || fy > 0.96;
                    let bevel = fx < 0.09 || fx > 0.91 || fy < 0.09 || fy > 0.91;
                    let n = fbm(u, v, scale * 2.0, 3, seed) * 0.14;
                    if groove { (1.0, 0.12, 0.9) }
                    else if bevel { (0.35 + n, 0.55, 0.45) }
                    else { (clamp01(n), 0.85, 0.22 + n) }
                }
                "plaster" => {
                    let n1 = fbm(u, v, scale * 2.0, 5, seed);
                    let n2 = fbm(u, v, scale * 6.0, 3, seed + 23);
                    let tv = clamp01(n1 * 0.65 + n2 * 0.35);
                    (tv, clamp01(0.4 + tv * 0.5), clamp01(0.75 + n2 * 0.2))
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
                    (clamp01(edge), clamp01(0.2 + edge * 0.8), clamp01(0.35 + (1.0 - edge) * 0.4))
                }
                "gradient" => (clamp01(v), 0.5, 0.5),
                "solid" => (0.0, 0.5, 0.5),
                _ => {
                    let n = fbm(u, v, scale * 2.0, 5, seed);
                    (clamp01(n), n, clamp01(0.45 + n * 0.45))
                }
            };

            let idx = y * size + x;
            height_map[idx] = h;
            let p4 = idx * 4;
            albedo[p4] = lerp_f32(c1[0] as f32, c2[0] as f32, t).round() as u8;
            albedo[p4 + 1] = lerp_f32(c1[1] as f32, c2[1] as f32, t).round() as u8;
            albedo[p4 + 2] = lerp_f32(c1[2] as f32, c2[2] as f32, t).round() as u8;
            albedo[p4 + 3] = 255;

            let rv = (clamp01(rough) * 255.0).round() as u8;
            roughness[p4] = rv;
            roughness[p4 + 1] = rv;
            roughness[p4 + 2] = rv;
            roughness[p4 + 3] = 255;
        }
    }

    let mut normal = vec![0u8; size * size * 4];
    let strength = recipe.bump.clamp(0.0, 1.2) * 1.85;
    for y in 0..size {
        let ym = (y + size - 1) % size;
        let yp = (y + 1) % size;
        for x in 0..size {
            let xm = (x + size - 1) % size;
            let xp = (x + 1) % size;
            let tl = height_map[ym * size + xm];
            let tc = height_map[ym * size + x];
            let tr = height_map[ym * size + xp];
            let ml = height_map[y * size + xm];
            let mr = height_map[y * size + xp];
            let bl = height_map[yp * size + xm];
            let bc = height_map[yp * size + x];
            let br = height_map[yp * size + xp];

            let dx = (tr + 2.0 * mr + br - (tl + 2.0 * ml + bl)) * strength;
            let dy = (bl + 2.0 * bc + br - (tl + 2.0 * tc + tr)) * strength;
            let dz = 1.0f32;
            let inv = 1.0 / (dx * dx + dy * dy + dz * dz).sqrt();
            let p4 = (y * size + x) * 4;
            normal[p4] = ((-dx * inv * 0.5 + 0.5) * 255.0).round() as u8;
            normal[p4 + 1] = ((-dy * inv * 0.5 + 0.5) * 255.0).round() as u8;
            normal[p4 + 2] = ((dz * inv * 0.5 + 0.5) * 255.0).round() as u8;
            normal[p4 + 3] = 255;
        }
    }

    TextureMaps {
        width: size as u32,
        height: size as u32,
        albedo,
        roughness,
        normal,
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            c = if (c & 1) != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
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
