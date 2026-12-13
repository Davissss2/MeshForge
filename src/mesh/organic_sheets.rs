// Universal Parametric Organic Sheets & Hair Cluster Primitives (Clean-Room MIT, 0 external deps)
//   - `membrane` (`wing_sheet`, `cape_sheet`): 3D cambered, ribbed, double-sided wing / tattered cloak / feathered wing / banner
//   - `hair_crown` (`hair_cluster`): Sculpted anime hair crown with scalp base, radiating diamond locks, bangs & optional two-tone split

use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

fn param_f(params: &[String], keys: &[&str], def: f32) -> f32 {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                if let Ok(x) = v.parse::<f32>() {
                    return x;
                }
            }
        }
    }
    def
}

fn param_s<'a>(params: &'a [String], keys: &[&str]) -> Option<&'a str> {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                return Some(v);
            }
        }
    }
    None
}

#[inline]
fn hash_f(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn srgb_lin(c: [f32; 3]) -> [f32; 3] {
    [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2)]
}

#[inline]
fn hex_lin(hex: &str) -> [f32; 3] {
    srgb_lin(hex_to_rgb_f32(hex))
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp_f32(a[0], b[0], t), lerp_f32(a[1], b[1], t), lerp_f32(a[2], b[2], t)]
}

fn build_half_membrane(
    m: &mut Mesh,
    dir_x: f32,
    span: f32,
    height: f32,
    arch: f32,
    droop: f32,
    camber: f32,
    edge: &str,
    ribs: usize,
    tatter: f32,
    rib_h: f32,
    cols: usize,
    rows: usize,
    c1: [f32; 3],
    c2: [f32; 3],
    seed: u32,
) {
    let mut grid_pos = vec![Vec3::ZERO; (rows + 1) * (cols + 1)];
    let mut grid_col = vec![[1.0f32; 4]; (rows + 1) * (cols + 1)];
    let mut grid_uv = vec![[0.0f32; 2]; (rows + 1) * (cols + 1)];

    let rf = ribs.max(1) as f32;
    let is_cape = matches!(edge, "tatter" | "smooth" | "cape" | "cloth");
    let is_feather = matches!(edge, "feather" | "plume" | "angel");

    for ci in 0..=cols {
        let u = ci as f32 / cols as f32;

        // Leading edge curve (top spar for wings, shoulder curve for capes)
        let (x_top, y_top, z_top) = if is_cape {
            let centered = u * 2.0 - 1.0; // -1..+1 across shoulders
            let x = centered * span * 0.5;
            let y = (1.0 - centered * centered) * arch * 0.35;
            let z = -(1.0 - centered * centered) * camber * 0.45;
            (x, y, z)
        } else {
            let x = dir_x * u * span;
            let arch_curve = (u * PI * 0.85).sin().powf(0.75) * arch - u * u * droop;
            let z = -(u * PI).sin() * camber * 0.65 - u * u * camber * 0.35;
            (x, arch_curve, z)
        };

        // Trailing edge drop & structural rib profile
        let bay_pos = (u * rf).fract();
        let rib_dist = (bay_pos.min(1.0 - bay_pos) * 2.0).clamp(0.0, 1.0);
        let rib_ridge = (1.0 - (rib_dist / 0.22).clamp(0.0, 1.0)).powi(2);

        // Multi-frequency deterministic jagged tear noise along u
        let n1 = (u * 23.0 + hash_f(seed + 3) * TAU).sin();
        let n2 = (u * 51.0 + hash_f(seed + 11) * TAU).cos();
        let n3 = (u * 97.0 + hash_f(seed + 19) * TAU).sin();
        let tear_noise = (n1 * 0.50 + n2 * 0.32 + n3 * 0.18).clamp(-1.0, 1.0);

        let drop_scale = if is_feather {
            // Sweeping feathered silhouette with discrete notched feather tips
            let wing_env = (0.38 + 0.68 * (u * PI * 0.92).sin().powf(0.55)) * (1.0 - 0.22 * u * u);
            let f_notch = (bay_pos * PI).sin().powf(0.45);
            let notch_depth = 0.28 + 0.24 * u;
            (wing_env * (1.0 - notch_depth * (1.0 - f_notch)) + tear_noise * tatter * 0.08).clamp(0.08, 1.35)
        } else if is_cape {
            let centered = u * 2.0 - 1.0;
            let hem_env = 0.88 + 0.18 * (1.0 - centered * centered * 0.5);
            let jagged = if edge == "smooth" { 0.0 } else { tear_noise * tatter * 0.32 - (n2.abs() * tatter * 0.14) };
            (hem_env + jagged).clamp(0.18, 1.35)
        } else {
            // Scalloped bat/demon/dragon membrane: deep concave scallops between bony finger ribs!
            let wing_env = (0.28 + 0.82 * (u.powf(0.42) * (1.0 - u * 0.82).powf(0.32))) * (1.0 - u * 0.18);
            let scallop = 1.0 - 0.44 * (bay_pos * PI).sin().powf(0.85);
            let tear = tear_noise * tatter * 0.24 * (1.0 - rib_ridge * 0.75);
            (wing_env * scallop + tear).clamp(0.08, 1.35)
        };

        let drop_h = height * drop_scale;

        for ri in 0..=rows {
            let v = ri as f32 / rows as f32;
            let idx = ri * (cols + 1) + ci;

            let (px, py, pz) = if is_cape {
                let _centered = u * 2.0 - 1.0;
                // Capes flare gently outward & billow back with cloth folds
                let flare = 1.0 + v * 0.32;
                let fold = (u * rf * PI + v * 0.6).sin() * rib_h * (0.35 + 1.6 * v);
                let billow = (v * PI * 0.75).sin() * camber * 0.65 + v * v * droop;
                (
                    x_top * flare,
                    y_top - v * drop_h,
                    z_top - billow + fold,
                )
            } else if is_feather {
                // Feather vanes sweep gracefully outward & slightly back with central rachis ridge
                let sweep_x = dir_x * v * height * 0.28 * (0.2 + 0.8 * u);
                let plume_bow = (v * PI).sin() * camber * 0.35;
                let feather_ridge = ((bay_pos - 0.5).abs() * 2.0).clamp(0.0, 1.0);
                let rachis = (1.0 - feather_ridge) * rib_h * (1.0 - v * 0.55);
                let flutter = (u * 14.0 + v * 5.0).sin() * rib_h * 0.35 * v;
                (
                    x_top + sweep_x,
                    y_top - v * drop_h,
                    z_top - plume_bow + rachis + flutter,
                )
            } else {
                // Bat/demon wing: taut membrane bowing smoothly backward between raised finger ribs
                let rib_z = rib_ridge * rib_h * (1.0 - v * 0.45);
                let web_billow = -(v * PI).sin() * (1.0 - rib_ridge) * camber * 0.42;
                let leading_spar = (1.0 - (v / 0.14).clamp(0.0, 1.0)).powi(2) * rib_h * 1.45;
                let sweep_x = dir_x * v * span * 0.06 * (u - 0.3);
                (
                    x_top + sweep_x,
                    y_top - v * drop_h,
                    z_top + web_billow + rib_z + leading_spar,
                )
            };

            grid_pos[idx] = Vec3::new(px, py, pz);
            grid_uv[idx] = [u, v];

            // Color gradient: root/top (c1) -> tip/trailing edge (c2), darkened slightly in structural folds
            let grad_t = (u * 0.55 + v * 0.60).clamp(0.0, 1.0);
            let mut rgb = lerp3(c1, c2, grad_t);
            let shade_k = if is_feather {
                0.86 + 0.24 * (1.0 - (bay_pos - 0.5).abs() * 2.0) + 0.18 * v
            } else {
                0.82 + 0.22 * (1.0 - rib_ridge * 0.5)
            };
            rgb = [rgb[0] * shade_k, rgb[1] * shade_k, rgb[2] * shade_k];
            grid_col[idx] = [rgb[0], rgb[1], rgb[2], 1.0];
        }
    }

    // Compute smooth front normals from grid
    let mut grid_nrm = vec![Vec3::new(0.0, 0.0, 1.0); (rows + 1) * (cols + 1)];
    for ri in 0..=rows {
        for ci in 0..=cols {
            let cl = ci.saturating_sub(1);
            let cr = (ci + 1).min(cols);
            let ru = ri.saturating_sub(1);
            let rd = (ri + 1).min(rows);
            let du = grid_pos[ri * (cols + 1) + cr] - grid_pos[ri * (cols + 1) + cl];
            let dv = grid_pos[rd * (cols + 1) + ci] - grid_pos[ru * (cols + 1) + ci];
            let n = du.cross(dv) * dir_x.signum();
            grid_nrm[ri * (cols + 1) + ci] = if n.len_sq() > 1e-8 { n.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
        }
    }

    // Emit front side + back side (double-sided so sheets never vanish from back/rim views!)
    let stride = (cols + 1) as u32;
    let front_base = m.positions.len() as u32;
    for i in 0..grid_pos.len() {
        m.positions.push(grid_pos[i].to_arr());
        m.normals.push(grid_nrm[i].to_arr());
        m.uvs.push(grid_uv[i]);
        m.colors.push(grid_col[i]);
    }
    let back_base = m.positions.len() as u32;
    for i in 0..grid_pos.len() {
        let n = grid_nrm[i];
        m.positions.push((grid_pos[i] - n * 0.004).to_arr());
        m.normals.push([-n.x, -n.y, -n.z]);
        m.uvs.push(grid_uv[i]);
        m.colors.push(grid_col[i]);
    }

    for ri in 0..rows {
        for ci in 0..cols {
            let a = ri as u32 * stride + ci as u32;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            if dir_x >= 0.0 {
                m.indices.extend_from_slice(&[front_base + a, front_base + d, front_base + c, front_base + a, front_base + c, front_base + b]);
                m.indices.extend_from_slice(&[back_base + a, back_base + b, back_base + c, back_base + a, back_base + c, back_base + d]);
            } else {
                m.indices.extend_from_slice(&[front_base + a, front_base + b, front_base + c, front_base + a, front_base + c, front_base + d]);
                m.indices.extend_from_slice(&[back_base + a, back_base + d, back_base + c, back_base + a, back_base + c, back_base + b]);
            }
        }
    }
}

/// Universal curved organic wing / feathered wing / tattered cape / cloth membrane primitive.
/// DSL: `membrane <id> [span=1.6] [h=0.9] [arch=0.35] [droop=0.12] [camber=0.22] [edge=scallop|feather|tatter|smooth] [ribs=4] [tatter=0.35] [rib_h=0.03] [side=l|r|both] [c1=#161018] [c2=#3a141c] [seg=36] [rows=10] [seed=7]`
pub fn make_membrane(params: &[String]) -> Mesh {
    let span = param_f(params, &["span", "w", "width"], 1.55).clamp(0.1, 20.0);
    let height = param_f(params, &["h", "height", "drop"], 0.85).clamp(0.05, 16.0);
    let arch = param_f(params, &["arch", "lift"], 0.34).clamp(-4.0, 6.0);
    let droop = param_f(params, &["droop", "fall"], 0.14).clamp(-4.0, 6.0);
    let camber = param_f(params, &["camber", "bow", "depth"], 0.22).clamp(-4.0, 4.0);
    let edge = param_s(params, &["edge", "style", "kind"]).unwrap_or("scallop").to_lowercase();
    let ribs = param_f(params, &["ribs", "folds", "feathers", "n"], if edge == "feather" { 9.0 } else { 4.0 })
        .round()
        .clamp(1.0, 24.0) as usize;
    let tatter = param_f(params, &["tatter", "tear", "jagged"], if edge == "smooth" { 0.0 } else { 0.32 }).clamp(0.0, 1.5);
    let rib_h = param_f(params, &["rib_h", "thick", "relief"], 0.032).clamp(0.0, 0.5);
    let cols = param_f(params, &["seg", "segs", "cols"], 40.0).round().clamp(8.0, 96.0) as usize;
    let rows = param_f(params, &["rows", "vseg"], 10.0).round().clamp(3.0, 32.0) as usize;
    let side = param_s(params, &["side", "dir"]).unwrap_or("r").to_lowercase();
    let seed = param_f(params, &["seed"], 7.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "color", "root"]).unwrap_or("#1a141c"));
    let c2 = hex_lin(param_s(params, &["c2", "tip", "accent"]).unwrap_or("#3c1822"));

    let mut m = Mesh::new();
    let is_cape = matches!(edge.as_str(), "tatter" | "smooth" | "cape" | "cloth");
    if is_cape {
        build_half_membrane(&mut m, 1.0, span, height, arch, droop, camber, &edge, ribs, tatter, rib_h, cols, rows, c1, c2, seed);
    } else if side == "both" || side == "pair" {
        build_half_membrane(&mut m, 1.0, span, height, arch, droop, camber, &edge, ribs, tatter, rib_h, cols, rows, c1, c2, seed);
        build_half_membrane(&mut m, -1.0, span, height, arch, droop, camber, &edge, ribs, tatter, rib_h, cols, rows, c1, c2, seed + 17);
    } else {
        let dir_x = if side == "l" || side == "left" || side == "+" { 1.0 } else { -1.0 };
        build_half_membrane(&mut m, dir_x, span, height, arch, droop, camber, &edge, ribs, tatter, rib_h, cols, rows, c1, c2, seed);
    }
    m
}

fn push_colored_spike_lock(
    m: &mut Mesh,
    pts: &[Vec3],
    width: f32,
    thick: f32,
    c_root: [f32; 3],
    c_tip: [f32; 3],
) {
    let n = pts.len();
    if n < 2 { return; }
    let hw = width * 0.5;
    let ht = thick * 0.5;
    let profile = [(hw, 0.0), (0.0, ht), (-hw, 0.0), (0.0, -ht * 0.72)];
    let p_len = profile.len();
    let base_v = m.positions.len() as u32;

    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        let tg = if i == 0 {
            (pts[1] - pts[0]).norm()
        } else if i + 1 == n {
            (pts[n - 1] - pts[n - 2]).norm()
        } else {
            (pts[i + 1] - pts[i - 1]).norm()
        };
        let up_r = if tg.y.abs() < 0.88 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let side = tg.cross(up_r).norm();
        let nrm_up = side.cross(tg).norm();
        let swell = if u < 0.22 {
            0.80 + 0.20 * (u / 0.22).sin()
        } else {
            let k = ((u - 0.22) / 0.78).clamp(0.0, 1.0);
            (1.0 - k * k * 0.96).max(0.02)
        };
        let rgb = lerp3(c_root, c_tip, u.powf(0.85));
        let col4 = [rgb[0], rgb[1], rgb[2], 1.0];
        for (j, &(px, py)) in profile.iter().enumerate() {
            let off = side * (px * swell) + nrm_up * (py * swell);
            let nrm = if off.len_sq() > 1e-8 { off.norm() } else { nrm_up };
            m.positions.push((pts[i] + off).to_arr());
            m.normals.push(nrm.to_arr());
            m.uvs.push([j as f32 / p_len as f32, u]);
            m.colors.push(col4);
        }
    }
    for i in 0..(n - 1) {
        let r0 = base_v + (i * p_len) as u32;
        let r1 = base_v + ((i + 1) * p_len) as u32;
        for j in 0..p_len as u32 {
            let jn = (j + 1) % p_len as u32;
            m.indices.extend_from_slice(&[r0 + j, r0 + jn, r1 + jn, r0 + j, r1 + jn, r1 + j]);
        }
    }
    // Cap apex tip cleanly
    let tip_dir = (pts[n - 1] - pts[n - 2]).norm();
    let tip_pos = pts[n - 1] + tip_dir * (width * 0.24);
    let tip_v = m.positions.len() as u32;
    m.positions.push(tip_pos.to_arr());
    m.normals.push(tip_dir.to_arr());
    m.uvs.push([0.5, 1.0]);
    m.colors.push([c_tip[0], c_tip[1], c_tip[2], 1.0]);
    let last_r = base_v + ((n - 1) * p_len) as u32;
    for j in 0..p_len as u32 {
        let jn = (j + 1) % p_len as u32;
        m.indices.extend_from_slice(&[tip_v, last_r + j, last_r + jn]);
    }
}

/// Universal parametric spiky/swept anime hair cluster (`hair_crown` / `hair_cluster`).
/// DSL: `hair_crown <id> [r=0.11] [n=16] [bangs=5] [len=0.19] [w=0.068] [t=0.044] [sweep=0.35] [lift=0.55] [split=0.0] [c1=#d4d0c8] [c2=#151319] [seed=7]`
pub fn make_hair_crown(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 0.115).clamp(0.03, 2.0);
    let n_crown = param_f(params, &["n", "count", "spikes"], 16.0).round().clamp(4.0, 48.0) as u32;
    let n_bangs = param_f(params, &["bangs", "front"], 5.0).round().clamp(0.0, 14.0) as u32;
    let len = param_f(params, &["len", "length"], r * 1.65).clamp(0.02, 4.0);
    let w = param_f(params, &["w", "width"], r * 0.58).clamp(0.01, 2.0);
    let t = param_f(params, &["t", "thick"], w * 0.62).clamp(0.006, 2.0);
    let sweep = param_f(params, &["sweep", "back"], 0.35).clamp(-1.0, 1.5);
    let lift = param_f(params, &["lift", "up"], 0.55).clamp(-0.6, 1.5);
    let split = param_f(params, &["split", "two_tone"], 0.0).clamp(0.0, 1.0);
    let seed = param_f(params, &["seed"], 7.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "color"]).unwrap_or("#d4d0c8"));
    let c2 = hex_lin(param_s(params, &["c2", "split_c", "tip"]).unwrap_or("#141218"));
    let c_root_k = 0.62f32;

    let mut m = Mesh::new();

    // 1. Subtle fitted inner scalp hemisphere so zero bald gaps show between locks
    let rings = 8usize;
    let segs = 18usize;
    let base_s = m.positions.len() as u32;
    for ri in 0..=rings {
        let vf = ri as f32 / rings as f32;
        let phi = -0.15 + vf * (PI * 0.5 + 0.15);
        let yr = phi.sin() * r * 1.06;
        let rr = phi.cos() * r * 1.04;
        for si in 0..=segs {
            let uf = si as f32 / segs as f32;
            let th = uf * TAU;
            let p = Vec3::new(th.cos() * rr, yr, th.sin() * rr - r * 0.06);
            let use_c2 = split > 0.01 && p.x < (split - 0.5) * r * 1.4;
            let base_c = if use_c2 { c2 } else { c1 };
            let rc = [base_c[0] * c_root_k, base_c[1] * c_root_k, base_c[2] * c_root_k, 1.0];
            m.positions.push(p.to_arr());
            m.normals.push(p.norm().to_arr());
            m.uvs.push([uf, vf]);
            m.colors.push(rc);
        }
    }
    let stride = (segs + 1) as u32;
    for ri in 0..rings as u32 {
        for si in 0..segs as u32 {
            let a = base_s + ri * stride + si;
            m.indices.extend_from_slice(&[a, a + stride, a + stride + 1, a, a + stride + 1, a + 1]);
        }
    }

    // 2. Radiating layered anime crown & side/back spikes
    for i in 0..n_crown {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223) + 19);
        let tier = if i < n_crown / 3 { 0 } else if i < (n_crown * 2) / 3 { 1 } else { 2 };
        let az = (i as f32 / n_crown as f32) * TAU + (hash_f(s + 1) - 0.5) * 0.35;
        let el = match tier {
            0 => 0.78 + hash_f(s + 2) * 0.48,  // top crest spikes
            1 => 0.25 + hash_f(s + 2) * 0.42,  // mid halo spikes
            _ => -0.10 + hash_f(s + 2) * 0.32, // lower nape & side spikes
        };
        let root_dir = Vec3::new(az.cos() * el.cos(), el.sin(), az.sin() * el.cos()).norm();
        // Skip direct front eye opening for mid/lower tiers (bangs handle front!)
        if tier > 0 && root_dir.z > 0.62 {
            continue;
        }
        let root = root_dir * (r * 0.88) + Vec3::new(0.0, r * 0.08, -r * 0.04);
        let out_dir = (root_dir + Vec3::new(0.0, lift * (0.95 - tier as f32 * 0.28), -sweep * (0.5 + tier as f32 * 0.35))).norm();
        let l_i = len * (0.72 + hash_f(s + 3) * 0.52) * if tier == 0 { 1.15 } else { 0.92 };
        let bend = Vec3::new(
            (hash_f(s + 4) - 0.5) * l_i * 0.28,
            l_i * (0.12 - tier as f32 * 0.14),
            -sweep * l_i * 0.30,
        );
        let pts = [
            root,
            root + out_dir * (l_i * 0.34),
            root + out_dir * (l_i * 0.68) + bend * 0.55,
            root + out_dir * l_i + bend,
        ];
        let use_c2 = split > 0.01 && root.x < (split - 0.5) * r * 1.4;
        let tip_c = if use_c2 { c2 } else { c1 };
        let root_c = if split > 0.01 {
            [tip_c[0] * c_root_k, tip_c[1] * c_root_k, tip_c[2] * c_root_k]
        } else {
            lerp3([tip_c[0] * c_root_k, tip_c[1] * c_root_k, tip_c[2] * c_root_k], c2, 0.22)
        };
        let lw = w * (0.80 + hash_f(s + 5) * 0.45);
        push_colored_spike_lock(&mut m, &pts, lw, t, root_c, tip_c);
    }

    // 3. Swept front bangs framing forehead & temples
    for i in 0..n_bangs {
        let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(668265263) + 7);
        let f = if n_bangs <= 1 { 0.0 } else { (i as f32 / (n_bangs - 1) as f32) * 2.0 - 1.0 };
        let root = Vec3::new(f * r * 0.72, r * 0.68, r * 0.58);
        let blen = len * (0.58 + (1.0 - f.abs()) * 0.18 + hash_f(s + 1) * 0.14);
        let sway = f * blen * 0.38;
        let pts = [
            root,
            root + Vec3::new(sway * 0.35, -blen * 0.25, r * 0.38),
            root + Vec3::new(sway * 0.75, -blen * 0.65, r * 0.32),
            root + Vec3::new(sway, -blen * 0.98, r * 0.16),
        ];
        let use_c2 = split > 0.01 && root.x < (split - 0.5) * r * 1.4;
        let tip_c = if use_c2 { c2 } else { c1 };
        let root_c = [tip_c[0] * c_root_k, tip_c[1] * c_root_k, tip_c[2] * c_root_k];
        push_colored_spike_lock(&mut m, &pts, w * 0.68, t * 0.72, root_c, tip_c);
    }

    m
}
