use crate::math::{clamp01, lerp_f32};

pub(super) fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let b = hex.trim().trim_start_matches('#').as_bytes();
    if b.len() == 3 {
        let r = hex_nibble(b[0]).map(|n| (n << 4) | n).unwrap_or(200);
        let g = hex_nibble(b[1]).map(|n| (n << 4) | n).unwrap_or(200);
        let bl = hex_nibble(b[2]).map(|n| (n << 4) | n).unwrap_or(200);
        [r, g, bl]
    } else if b.len() >= 6 {
        let byte = |hi: u8, lo: u8| match (hex_nibble(hi), hex_nibble(lo)) {
            (Some(a), Some(c)) => (a << 4) | c,
            _ => 200,
        };
        [byte(b[0], b[1]), byte(b[2], b[3]), byte(b[4], b[5])]
    } else {
        [200, 200, 200]
    }
}

pub fn hex_to_rgb_f32(hex: &str) -> [f32; 3] {
    let c = hex_to_rgb(hex);
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
}

#[inline]
pub(super) fn hash2(x: i32, y: i32, seed: i32) -> f32 {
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
pub(super) fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
pub(super) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(super) fn tile_noise_xy_i(u: f32, v: f32, px: i32, py: i32, seed: i32) -> f32 {
    let x = u * px as f32;
    let y = v * py as f32;
    let xf = x.floor();
    let yf = y.floor();
    let x0 = xf as i32;
    let y0 = yf as i32;
    let fx = fade(x - xf);
    let fy = fade(y - yf);
    let mut ix0 = x0 % px;
    if ix0 < 0 { ix0 += px; }
    let mut iy0 = y0 % py;
    if iy0 < 0 { iy0 += py; }
    let ix1 = if ix0 + 1 == px { 0 } else { ix0 + 1 };
    let iy1 = if iy0 + 1 == py { 0 } else { iy0 + 1 };
    let v00 = hash2(ix0, iy0, seed);
    let v10 = hash2(ix1, iy0, seed);
    let v01 = hash2(ix0, iy1, seed);
    let v11 = hash2(ix1, iy1, seed);
    lerp_f32(lerp_f32(v00, v10, fx), lerp_f32(v01, v11, fx), fy)
}

#[inline]
pub(super) fn tile_noise(u: f32, v: f32, period: f32, seed: i32) -> f32 {
    let p = period.round().max(1.0) as i32;
    tile_noise_xy_i(u, v, p, p, seed)
}

#[inline]
pub(super) fn fbm_xy(u: f32, v: f32, px: f32, py: f32, octaves: i32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut cx = px.round().max(1.0) as i32;
    let mut cy = py.round().max(1.0) as i32;
    for i in 0..octaves {
        sum += tile_noise_xy_i(u, v, cx, cy, seed + i * 31) * amp;
        norm += amp;
        amp *= 0.5;
        cx = cx.saturating_mul(2);
        cy = cy.saturating_mul(2);
    }
    sum / norm
}

#[inline]
pub(super) fn fbm(u: f32, v: f32, base_period: f32, octaves: i32, seed: i32) -> f32 {
    fbm_xy(u, v, base_period, base_period, octaves, seed)
}

#[inline]
pub(super) fn ridged_fbm_xy(u: f32, v: f32, px: f32, py: f32, octaves: i32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut cx = px.round().max(1.0) as i32;
    let mut cy = py.round().max(1.0) as i32;
    for i in 0..octaves {
        let n = 1.0 - (tile_noise_xy_i(u, v, cx, cy, seed + i * 37) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        norm += amp;
        amp *= 0.5;
        cx = cx.saturating_mul(2);
        cy = cy.saturating_mul(2);
    }
    sum / norm
}

#[inline]
#[allow(dead_code)]
pub(super) fn ridged_fbm(u: f32, v: f32, base_period: f32, octaves: i32, seed: i32) -> f32 {
    ridged_fbm_xy(u, v, base_period, base_period, octaves, seed)
}

#[inline]
pub(super) fn tile_voronoi(u: f32, v: f32, cells: f32, seed: i32) -> (f32, f32, f32) {
    let p = cells.round().max(2.0) as i32;
    let x = u * p as f32;
    let y = v * p as f32;
    let gx = x.floor() as i32;
    let gy = y.floor() as i32;
    let mut min_d2 = 999.0f32;
    let mut min_d2_2 = 999.0f32;
    let mut cell_id = 0.5f32;
    for dy in -1..=1 {
        let cy = gy + dy;
        let mut wy = cy % p;
        if wy < 0 { wy += p; }
        for dx in -1..=1 {
            let cx = gx + dx;
            let mut wx = cx % p;
            if wx < 0 { wx += p; }
            let ddx = cx as f32 + hash2(wx, wy, seed + 17) - x;
            let ddy = cy as f32 + hash2(wx, wy, seed + 97) - y;
            let d2 = ddx * ddx + ddy * ddy;
            if d2 < min_d2 {
                min_d2_2 = min_d2;
                min_d2 = d2;
                cell_id = hash2(wx, wy, seed + 211);
            } else if d2 < min_d2_2 {
                min_d2_2 = d2;
            }
        }
    }
    let min_d = min_d2.sqrt();
    let min_d_2 = min_d2_2.sqrt();
    (clamp01(min_d), clamp01((min_d_2 - min_d) * 2.2), cell_id)
}

