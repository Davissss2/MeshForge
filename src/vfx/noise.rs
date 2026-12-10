use crate::math::{clamp01, lerp_f32};


pub(super) fn hash2(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) as u32) as f32 / u32::MAX as f32
}

#[inline]
pub(super) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0).max(1e-6));
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(super) fn vnoise(x: f32, y: f32, seed: i32) -> f32 {
    let fx0 = x.floor();
    let fy0 = y.floor();
    let xi = fx0 as i32;
    let yi = fy0 as i32;
    let xf = x - fx0;
    let yf = y - fy0;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi, seed);
    let b = hash2(xi + 1, yi, seed);
    let c = hash2(xi, yi + 1, seed);
    let d = hash2(xi + 1, yi + 1, seed);
    lerp_f32(lerp_f32(a, b, u), lerp_f32(c, d, u), v)
}

#[inline]
pub(super) fn fbm(mut x: f32, mut y: f32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    for o in 0..octaves {
        sum += vnoise(x, y, seed + o as i32 * 31) * amp;
        x = x * 2.03 + 11.7;
        y = y * 2.03 - 7.3;
        amp *= 0.5;
    }
    let inv_norm = match octaves {
        1 => 2.0,
        2 => 1.0 / 0.75,
        3 => 1.0 / 0.875,
        4 => 1.0 / 0.9375,
        _ => 1.0 / (1.0 - 0.5f32.powi(octaves as i32)).max(1e-5),
    };
    sum * inv_norm
}

#[inline]
pub(super) fn ridged(mut x: f32, mut y: f32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.55;
    for o in 0..octaves {
        let n = 1.0 - (vnoise(x, y, seed + o as i32 * 43) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        x = x * 2.1 + 5.3;
        y = y * 2.1 + 9.1;
        amp *= 0.5;
    }
    let inv_norm = match octaves {
        1 => 1.0 / 0.55,
        2 => 1.0 / 0.825,
        3 => 1.0 / 0.9625,
        4 => 1.0 / 1.03125,
        _ => 1.0 / (1.1 * (1.0 - 0.5f32.powi(octaves as i32))).max(1e-5),
    };
    sum * inv_norm
}

#[inline]
pub(super) fn vnoise_tile(x: f32, y: f32, px: i32, py: i32, seed: i32) -> f32 {
    let fx0 = x.floor();
    let fy0 = y.floor();
    let xi = fx0 as i32;
    let yi = fy0 as i32;
    let xf = x - fx0;
    let yf = y - fy0;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let wx = |k: i32| if px > 0 { k.rem_euclid(px) } else { k };
    let wy = |k: i32| if py > 0 { k.rem_euclid(py) } else { k };
    let (x0, x1) = (wx(xi), wx(xi + 1));
    let (y0, y1) = (wy(yi), wy(yi + 1));
    let a = hash2(x0, y0, seed);
    let b = hash2(x1, y0, seed);
    let c = hash2(x0, y1, seed);
    let d = hash2(x1, y1, seed);
    lerp_f32(lerp_f32(a, b, u), lerp_f32(c, d, u), v)
}

#[inline]
pub(super) fn fbm_tile(mut x: f32, mut y: f32, mut px: i32, mut py: i32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    for o in 0..octaves {
        sum += vnoise_tile(x, y, px, py, seed + o as i32 * 31) * amp;
        x *= 2.0;
        y *= 2.0;
        if px > 0 { px *= 2; }
        if py > 0 { py *= 2; }
        amp *= 0.5;
    }
    let inv_norm = match octaves {
        1 => 2.0,
        2 => 1.0 / 0.75,
        3 => 1.0 / 0.875,
        4 => 1.0 / 0.9375,
        _ => 1.0 / (1.0 - 0.5f32.powi(octaves as i32)).max(1e-5),
    };
    sum * inv_norm
}

#[inline]
pub(super) fn ridged_tile(mut x: f32, mut y: f32, mut px: i32, mut py: i32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.55;
    for o in 0..octaves {
        let n = 1.0 - (vnoise_tile(x, y, px, py, seed + o as i32 * 43) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        x *= 2.0;
        y *= 2.0;
        if px > 0 { px *= 2; }
        if py > 0 { py *= 2; }
        amp *= 0.5;
    }
    let inv_norm = match octaves {
        1 => 1.0 / 0.55,
        2 => 1.0 / 0.825,
        3 => 1.0 / 0.9625,
        4 => 1.0 / 1.03125,
        _ => 1.0 / (1.1 * (1.0 - 0.5f32.powi(octaves as i32))).max(1e-5),
    };
    sum * inv_norm
}

#[inline]
pub(super) fn voronoi_tile(x: f32, y: f32, px: i32, py: i32, seed: i32) -> (f32, f32) {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut d1_sq = 81.0f32;
    let mut d2_sq = 81.0f32;
    for dy in -1..=1 {
        let cy = yi + dy;
        let wy = if py > 0 { cy.rem_euclid(py) } else { cy };
        for dx in -1..=1 {
            let cx = xi + dx;
            let wx = if px > 0 { cx.rem_euclid(px) } else { cx };
            let ddx = cx as f32 + hash2(wx, wy, seed) - x;
            let ddy = cy as f32 + hash2(wx, wy, seed + 17) - y;
            let d2 = ddx * ddx + ddy * ddy;
            if d2 < d1_sq {
                d2_sq = d1_sq;
                d1_sq = d2;
            } else if d2 < d2_sq {
                d2_sq = d2;
            }
        }
    }
    let d1 = d1_sq.sqrt();
    (d1, d2_sq.sqrt() - d1)
}

#[inline]
#[allow(dead_code)]
pub(super) fn voronoi(x: f32, y: f32, seed: i32) -> (f32, f32) {
    voronoi_tile(x, y, 0, 0, seed)
}

