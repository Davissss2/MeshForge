use crate::math::{clamp01, lerp_f32};

#[inline]
pub(super) fn hash2(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) as u32) as f32 / u32::MAX as f32
}

#[inline]
fn grad2(x: i32, y: i32, seed: i32) -> (f32, f32) {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    n ^= n >> 16;
    // 16 uniform unit-circle directions (fast, zero trig, isotropic Perlin gradients)
    const DIRS: [(f32, f32); 16] = [
        (1.0, 0.0), (0.9239, 0.3827), (0.7071, 0.7071), (0.3827, 0.9239),
        (0.0, 1.0), (-0.3827, 0.9239), (-0.7071, 0.7071), (-0.9239, 0.3827),
        (-1.0, 0.0), (-0.9239, -0.3827), (-0.7071, -0.7071), (-0.3827, -0.9239),
        (0.0, -1.0), (0.3827, -0.9239), (0.7071, -0.7071), (0.9239, -0.3827),
    ];
    DIRS[(n as usize) & 15]
}

#[inline]
pub(super) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0).max(1e-6));
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn quintic(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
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

/// Isotropic 2D Perlin Gradient Noise in [0..1] (zero axis-aligned square artifacts)
#[inline]
pub(super) fn gnoise(x: f32, y: f32, seed: i32) -> f32 {
    let fx0 = x.floor();
    let fy0 = y.floor();
    let xi = fx0 as i32;
    let yi = fy0 as i32;
    let xf = x - fx0;
    let yf = y - fy0;
    let u = quintic(xf);
    let v = quintic(yf);
    let (g00x, g00y) = grad2(xi, yi, seed);
    let (g10x, g10y) = grad2(xi + 1, yi, seed);
    let (g01x, g01y) = grad2(xi, yi + 1, seed);
    let (g11x, g11y) = grad2(xi + 1, yi + 1, seed);
    let n00 = g00x * xf + g00y * yf;
    let n10 = g10x * (xf - 1.0) + g10y * yf;
    let n01 = g01x * xf + g01y * (yf - 1.0);
    let n11 = g11x * (xf - 1.0) + g11y * (yf - 1.0);
    let res = lerp_f32(lerp_f32(n00, n10, u), lerp_f32(n01, n11, u), v);
    clamp01(res * 0.72 + 0.5)
}

/// Seamless tileable 2D Perlin Gradient Noise in [0..1]
#[inline]
pub(super) fn gnoise_tile(x: f32, y: f32, px: i32, py: i32, seed: i32) -> f32 {
    let fx0 = x.floor();
    let fy0 = y.floor();
    let xi = fx0 as i32;
    let yi = fy0 as i32;
    let xf = x - fx0;
    let yf = y - fy0;
    let u = quintic(xf);
    let v = quintic(yf);
    let wx = |k: i32| if px > 0 { k.rem_euclid(px) } else { k };
    let wy = |k: i32| if py > 0 { k.rem_euclid(py) } else { k };
    let (x0, x1) = (wx(xi), wx(xi + 1));
    let (y0, y1) = (wy(yi), wy(yi + 1));
    let (g00x, g00y) = grad2(x0, y0, seed);
    let (g10x, g10y) = grad2(x1, y0, seed);
    let (g01x, g01y) = grad2(x0, y1, seed);
    let (g11x, g11y) = grad2(x1, y1, seed);
    let n00 = g00x * xf + g00y * yf;
    let n10 = g10x * (xf - 1.0) + g10y * yf;
    let n01 = g01x * xf + g01y * (yf - 1.0);
    let n11 = g11x * (xf - 1.0) + g11y * (yf - 1.0);
    let res = lerp_f32(lerp_f32(n00, n10, u), lerp_f32(n01, n11, u), v);
    clamp01(res * 0.72 + 0.5)
}

/// Rotated-octave Gradient FBM (organic fluid turbulence without axis grid streaks)
#[inline]
pub(super) fn fbm(mut x: f32, mut y: f32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    for o in 0..octaves {
        sum += gnoise(x, y, seed + o as i32 * 31) * amp;
        // 36.87 deg exact orthogonal rotation (0.8, 0.6) * lacunarity 2.02
        let nx = (0.8 * x - 0.6 * y) * 2.02 + 11.7;
        let ny = (0.6 * x + 0.8 * y) * 2.02 - 7.3;
        x = nx;
        y = ny;
        amp *= 0.5;
    }
    let inv_norm = match octaves {
        1 => 2.0,
        2 => 1.0 / 0.75,
        3 => 1.0 / 0.875,
        4 => 1.0 / 0.9375,
        _ => 1.0 / (1.0 - 0.5f32.powi(octaves as i32)).max(1e-5),
    };
    let res = sum * inv_norm;
    // Compensate L1/L2 variance shrinkage from decorrelated rotated octaves so FBM keeps full contrast
    let var_boost = match octaves {
        0 | 1 => 1.0,
        2 => 1.30,
        3 => 1.45,
        _ => 1.55,
    };
    clamp01((res - 0.5) * var_boost + 0.5)
}

/// Rotated-octave Ridged Multifractal (sharp anime lightning, plasma veins & flame ridges)
#[inline]
pub(super) fn ridged(mut x: f32, mut y: f32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.55;
    for o in 0..octaves {
        let n = 1.0 - (gnoise(x, y, seed + o as i32 * 43) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        let nx = (0.8 * x - 0.6 * y) * 2.08 + 5.3;
        let ny = (0.6 * x + 0.8 * y) * 2.08 + 9.1;
        x = nx;
        y = ny;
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

/// Seamless tileable 2D Perlin Gradient Noise on a rotated integer sublattice
/// generated by `(a*p, b*p)` and `(-b*p, a*p)` with `d = a*a + b*b` (`d * p^2` unique cells, zero repetition).
#[inline]
fn gnoise_tile_rot(x: f32, y: f32, a: i32, b: i32, p: i32, seed: i32) -> f32 {
    let fx0 = x.floor();
    let fy0 = y.floor();
    let xi = fx0 as i32;
    let yi = fy0 as i32;
    let xf = x - fx0;
    let yf = y - fy0;
    let u = quintic(xf);
    let v = quintic(yf);
    let a64 = a as i64;
    let b64 = b as i64;
    let dp = (a64 * a64 + b64 * b64) * (p as i64);
    let wrap = |kx: i32, ky: i32| -> (i32, i32) {
        let kx64 = kx as i64;
        let ky64 = ky as i64;
        (
            (a64 * kx64 + b64 * ky64).rem_euclid(dp) as i32,
            (-b64 * kx64 + a64 * ky64).rem_euclid(dp) as i32,
        )
    };
    let (w00x, w00y) = wrap(xi, yi);
    let (w10x, w10y) = wrap(xi + 1, yi);
    let (w01x, w01y) = wrap(xi, yi + 1);
    let (w11x, w11y) = wrap(xi + 1, yi + 1);
    let (g00x, g00y) = grad2(w00x, w00y, seed);
    let (g10x, g10y) = grad2(w10x, w10y, seed);
    let (g01x, g01y) = grad2(w01x, w01y, seed);
    let (g11x, g11y) = grad2(w11x, w11y, seed);
    let n00 = g00x * xf + g00y * yf;
    let n10 = g10x * (xf - 1.0) + g10y * yf;
    let n01 = g01x * xf + g01y * (yf - 1.0);
    let n11 = g11x * (xf - 1.0) + g11y * (yf - 1.0);
    let res = lerp_f32(lerp_f32(n00, n10, u), lerp_f32(n01, n11, u), v);
    clamp01(res * 0.72 + 0.5)
}

#[inline]
pub(super) fn fbm_tile(x: f32, y: f32, px: i32, py: i32, octaves: u32, seed: i32) -> f32 {
    if px <= 0 && py <= 0 {
        return fbm(x, y, octaves, seed);
    }
    let mut sum = 0.0;
    let mut amp = 0.5;
    if px > 0 && py > 0 {
        // Exact seamless 2D torus octave rotation via Gaussian integer powers (2 + i)^o (~26.57 deg/octave, lacunarity sqrt(5))
        let u = x / px as f32;
        let v = y / py as f32;
        let p_base = ((px + py) / 2).max(1);
        let pf = p_base as f32;
        let mut ra = 1i32;
        let mut rb = 0i32;
        for o in 0..octaves {
            let n = if o == 0 {
                gnoise_tile(x, y, px, py, seed)
            } else {
                let af = ra as f32;
                let bf = rb as f32;
                let nx = (af * u - bf * v) * pf + o as f32 * 11.7;
                let ny = (bf * u + af * v) * pf - o as f32 * 7.3;
                gnoise_tile_rot(nx, ny, ra, rb, p_base, seed + o as i32 * 31)
            };
            sum += n * amp;
            let nra = 2 * ra - rb;
            let nrb = ra + 2 * rb;
            ra = nra;
            rb = nrb;
            amp *= 0.5;
        }
    } else if px > 0 {
        // X-tiled only: shear along non-periodic Y to break vertical grid streaks while preserving exact X period
        let mut cur_x = x;
        let mut cur_y = y;
        let mut cur_px = px;
        for o in 0..octaves {
            sum += gnoise_tile(cur_x, cur_y, cur_px, 0, seed + o as i32 * 31) * amp;
            let nx = cur_x * 2.0 + cur_y * 0.65 + 11.7;
            let ny = cur_y * 2.0 - 7.3;
            cur_x = nx;
            cur_y = ny;
            cur_px *= 2;
            amp *= 0.5;
        }
    } else {
        // Y-tiled only: shear along non-periodic X to break horizontal grid streaks while preserving exact Y period
        let mut cur_x = x;
        let mut cur_y = y;
        let mut cur_py = py;
        for o in 0..octaves {
            sum += gnoise_tile(cur_x, cur_y, 0, cur_py, seed + o as i32 * 31) * amp;
            let nx = cur_x * 2.0 + 11.7;
            let ny = cur_y * 2.0 + cur_x * 0.65 - 7.3;
            cur_x = nx;
            cur_y = ny;
            cur_py *= 2;
            amp *= 0.5;
        }
    }
    let inv_norm = match octaves {
        1 => 2.0,
        2 => 1.0 / 0.75,
        3 => 1.0 / 0.875,
        4 => 1.0 / 0.9375,
        _ => 1.0 / (1.0 - 0.5f32.powi(octaves as i32)).max(1e-5),
    };
    let res = sum * inv_norm;
    // Compensate L1/L2 variance shrinkage from decorrelated rotated octaves so FBM keeps full contrast
    let var_boost = match octaves {
        0 | 1 => 1.0,
        2 => 1.30,
        3 => 1.45,
        _ => 1.55,
    };
    clamp01((res - 0.5) * var_boost + 0.5)
}

#[inline]
pub(super) fn ridged_tile(x: f32, y: f32, px: i32, py: i32, octaves: u32, seed: i32) -> f32 {
    if px <= 0 && py <= 0 {
        return ridged(x, y, octaves, seed);
    }
    let mut sum = 0.0;
    let mut amp = 0.55;
    if px > 0 && py > 0 {
        let u = x / px as f32;
        let v = y / py as f32;
        let p_base = ((px + py) / 2).max(1);
        let pf = p_base as f32;
        let mut ra = 1i32;
        let mut rb = 0i32;
        for o in 0..octaves {
            let g = if o == 0 {
                gnoise_tile(x, y, px, py, seed)
            } else {
                let af = ra as f32;
                let bf = rb as f32;
                let nx = (af * u - bf * v) * pf + o as f32 * 5.3;
                let ny = (bf * u + af * v) * pf + o as f32 * 9.1;
                gnoise_tile_rot(nx, ny, ra, rb, p_base, seed + o as i32 * 43)
            };
            let n = 1.0 - (g * 2.0 - 1.0).abs();
            sum += n * n * amp;
            let nra = 2 * ra - rb;
            let nrb = ra + 2 * rb;
            ra = nra;
            rb = nrb;
            amp *= 0.5;
        }
    } else if px > 0 {
        let mut cur_x = x;
        let mut cur_y = y;
        let mut cur_px = px;
        for o in 0..octaves {
            let n = 1.0 - (gnoise_tile(cur_x, cur_y, cur_px, 0, seed + o as i32 * 43) * 2.0 - 1.0).abs();
            sum += n * n * amp;
            let nx = cur_x * 2.0 + cur_y * 0.65 + 5.3;
            let ny = cur_y * 2.0 + 9.1;
            cur_x = nx;
            cur_y = ny;
            cur_px *= 2;
            amp *= 0.5;
        }
    } else {
        let mut cur_x = x;
        let mut cur_y = y;
        let mut cur_py = py;
        for o in 0..octaves {
            let n = 1.0 - (gnoise_tile(cur_x, cur_y, 0, cur_py, seed + o as i32 * 43) * 2.0 - 1.0).abs();
            sum += n * n * amp;
            let nx = cur_x * 2.0 + 5.3;
            let ny = cur_y * 2.0 + cur_x * 0.65 + 9.1;
            cur_x = nx;
            cur_y = ny;
            cur_py *= 2;
            amp *= 0.5;
        }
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

/// Divergence-free 2D curl vector from scalar gradient FBM potential (AAA fluid/smoke/fire swirl)
#[inline]
pub(super) fn curl2d(x: f32, y: f32, tx: i32, ty: i32, octaves: u32, seed: i32) -> [f32; 2] {
    const EPS: f32 = 0.08;
    let eval = |px: f32, py: f32| {
        if tx > 0 || ty > 0 { fbm_tile(px, py, tx, ty, octaves, seed) } else { fbm(px, py, octaves, seed) }
    };
    let n_py = eval(x, y + EPS);
    let n_my = eval(x, y - EPS);
    let n_px = eval(x + EPS, y);
    let n_mx = eval(x - EPS, y);
    let inv = 0.5 / EPS;
    [(n_py - n_my) * inv, -(n_px - n_mx) * inv]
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
