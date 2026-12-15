// Universal Layer-1 Cinematic VFX Geometry Primitives (0 external deps):
// - `vfx_cloud`: Multi-lobe billowing volumetric explosion / smoke / dust / nebula mesh with crevice core-heat vertex colors
// - `vfx_impact_lines`: 3D radiating tapered sakuga / shockwave / energy focus streaks (crossed quads for any camera angle)

use std::f32::consts::{PI, TAU};

use crate::math::{Vec2, Vec3};
use super::Mesh;

#[inline]
fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

#[inline]
fn parse_kv_f32(params: &[String], keys: &[&str], def: f32) -> f32 {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.trim().to_lowercase();
            if keys.iter().any(|&kk| kk == kl) {
                if let Ok(val) = v.trim().parse::<f32>() {
                    return val;
                }
            }
        }
    }
    def
}

/// 3D organic cauliflower billow displacement (4-octave turbulent ridge + curl folds).
#[inline]
fn billow_disp(p: Vec3, seed_off: f32) -> f32 {
    let x = p.x * 2.1 + seed_off;
    let y = p.y * 2.1 - seed_off * 0.7;
    let z = p.z * 2.1 + seed_off * 1.1;
    // Domain warp to destroy any spherical regularity
    let wx = x + (y * 1.7 + z * 1.3).sin() * 0.55;
    let wy = y + (z * 1.9 - x * 1.4).cos() * 0.55;
    let wz = z + (x * 1.6 + y * 1.8).sin() * 0.55;
    let n1 = (wx.sin() * wy.cos() + wy.sin() * wz.cos() + wz.sin() * wx.cos()) * (1.0 / 3.0);
    let n2 = ((wx * 2.2 + 1.7).sin() * (wz * 2.2 - 0.9).cos() + (wy * 2.3 + 2.3).cos() * (wx * 2.0).sin()) * 0.5;
    let n3 = ((wx * 4.5 - wy * 3.9).sin() * (wz * 4.3 + 1.3).cos()).abs();
    let n4 = ((wx * 8.1 + wz * 7.3).cos() * (wy * 7.7 - 2.1).sin()).abs();
    let puff = (1.0 - n1.abs() * 0.85).powf(1.2);
    (puff * 0.48 + (1.0 - n2.abs()) * 0.28 + n3 * 0.16 + n4 * 0.08).clamp(0.0, 1.0)
}

/// `vfx_cloud <id> [r=1.2 lobes=14 detail=12 seed=7 stretch=1.0 ring=0]`
/// Generates a billowing multi-lobe volumetric smoke/explosion/cloud mesh.
/// Vertex colors encode `[1.0, crevice_heat, 1.0, 1.0]` so `mat ... blend=alpha vol=0.95 e=#ff6a14 ei=3.5`
/// renders lit 3D smoke billows with glowing incandescent fire deep in the crevices!
pub fn make_vfx_cloud(params: &[String]) -> Mesh {
    let radius = parse_kv_f32(params, &["r", "rad", "radius"], 1.2).clamp(0.15, 25.0);
    let lobes = (parse_kv_f32(params, &["lobes", "count", "n"], 16.0).round() as usize).clamp(3, 40);
    let detail = (parse_kv_f32(params, &["detail", "seg", "segs"], 12.0).round() as usize).clamp(6, 20);
    let seed = (parse_kv_f32(params, &["seed"], 7.0).round() as u32).max(1);
    let stretch_y = parse_kv_f32(params, &["stretch", "sy", "h"], 1.0).clamp(0.25, 4.0);
    let ring_mode = parse_kv_f32(params, &["ring"], 0.0) > 0.5;
    let disp_amt = parse_kv_f32(params, &["disp", "billow"], 0.38).clamp(0.0, 0.65);

    let mut mesh = Mesh::new();
    let rings = detail;
    let segs = detail * 2;
    let seed_off = (seed % 997) as f32 * 0.37;

    // Precompute organically clustered lobe centers & varied radii (main billows + smaller satellite puffs)
    let mut lobe_specs: Vec<(Vec3, f32)> = Vec::with_capacity(lobes);
    for li in 0..lobes {
        let s = seed.wrapping_mul(131).wrapping_add(li as u32 * 977 + 17);
        let r1 = hash_u32(s + 1);
        let r2 = hash_u32(s + 2);
        let r3 = hash_u32(s + 3);
        let r4 = hash_u32(s + 4);
        let (center, lr) = if ring_mode {
            let ang = (li as f32 / lobes as f32) * TAU + (r1 - 0.5) * 0.65;
            let rad_c = radius * (0.72 + 0.44 * r2);
            let y_c = (r3 - 0.25) * radius * 0.42 * stretch_y;
            let scale_k = if li % 3 == 0 { 0.36 + 0.16 * r4 } else { 0.18 + 0.14 * r4 };
            (Vec3::new(ang.cos() * rad_c, y_c, ang.sin() * rad_c), radius * scale_k)
        } else if li == 0 {
            (Vec3::new(0.0, radius * 0.08 * stretch_y, 0.0), radius * 0.58)
        } else {
            let u = (li as f32) / (lobes as f32);
            let phi = (1.0 - 2.0 * (u * 0.88 + 0.06)).acos();
            let theta = li as f32 * 2.399_963_2 + (r1 - 0.5) * 0.85;
            let dist = radius * (0.28 + 0.48 * r2);
            let cx = dist * phi.sin() * theta.cos();
            let cy = dist * phi.cos() * stretch_y;
            let cz = dist * phi.sin() * theta.sin();
            let scale_k = if li % 3 == 0 { 0.38 + 0.20 * r3 } else { 0.22 + 0.18 * r3 };
            (Vec3::new(cx, cy, cz), radius * scale_k)
        };
        lobe_specs.push((center, lr));
    }

    for (li, &(center, lr)) in lobe_specs.iter().enumerate() {
        let base_v = mesh.positions.len() as u32;
        let lobe_seed = seed_off + li as f32 * 1.91;
        for ry in 0..=rings {
            let v = ry as f32 / rings as f32;
            let phi = v * PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for sx in 0..=segs {
                let u = sx as f32 / segs as f32;
                let theta = u * TAU;
                let dir = Vec3::new(sp * theta.cos(), cp, sp * theta.sin());
                let sample_p = (center + dir * lr) * (1.0 / radius.max(0.1));
                let b = billow_disp(sample_p, lobe_seed);
                let eff_r = lr * (1.0 - disp_amt * 0.45 + b * disp_amt);
                let pos = Vec3::new(
                    center.x + dir.x * eff_r,
                    center.y + dir.y * eff_r * (0.85 + 0.15 * stretch_y),
                    center.z + dir.z * eff_r,
                );
                // Crevice heat: inner core & pinched valleys glow brightest (vc.g = heat)
                let radial_norm = (pos.len() / (radius * 1.15).max(0.1)).clamp(0.0, 1.0);
                let crevice = (1.0 - b).clamp(0.0, 1.0);
                let heat = ((1.0 - radial_norm * 0.72) * 0.65 + crevice * 0.55).clamp(0.0, 1.0);
                mesh.push_vert(pos, dir, Vec2::new(u, v));
                mesh.colors.push([1.0, heat, 1.0, 1.0]);
            }
        }
        let stride = (segs + 1) as u32;
        for ry in 0..rings as u32 {
            for sx in 0..segs as u32 {
                let a = base_v + ry * stride + sx;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                mesh.push_tri(a, c, b);
                mesh.push_tri(b, c, d);
            }
        }
    }
    mesh.compute_smooth_normals();
    mesh
}

/// `vfx_impact_lines <id> [r_in=1.1 r_out=3.6 count=36 w=0.045 seed=7 spread=0.75]`
/// Generates 3D radiating tapered anime/action/energy impact speed streaks as crossed quads
/// so they read crisply from any camera angle (UV.u = 0 at inner tip -> 1 at outer tail).
pub fn make_vfx_impact_lines(params: &[String]) -> Mesh {
    let r_in = parse_kv_f32(params, &["r_in", "r0", "inner"], 1.1).clamp(0.05, 20.0);
    let r_out = parse_kv_f32(params, &["r_out", "r1", "outer", "r"], 3.6).max(r_in + 0.2).clamp(0.25, 40.0);
    let count = (parse_kv_f32(params, &["count", "n", "lines"], 36.0).round() as usize).clamp(4, 160);
    let base_w = parse_kv_f32(params, &["w", "width"], 0.045).clamp(0.004, 1.5);
    let seed = (parse_kv_f32(params, &["seed"], 7.0).round() as u32).max(1);
    let spread_z = parse_kv_f32(params, &["spread", "depth"], 0.72).clamp(0.0, 1.0);

    let mut mesh = Mesh::new();
    for i in 0..count {
        let s = seed.wrapping_mul(313).wrapping_add(i as u32 * 1013 + 29);
        let r1 = hash_u32(s + 1);
        let r2 = hash_u32(s + 2);
        let r3 = hash_u32(s + 3);
        let r4 = hash_u32(s + 4);

        // Clustered golden-angle radial distribution around focal point
        let ang = (i as f32 / count as f32) * TAU + (r1 - 0.5) * (TAU / count as f32) * 0.85;
        let elev = (r2 * 2.0 - 1.0) * spread_z * (PI * 0.42);
        let ce = elev.cos();
        let dir = Vec3::new(ang.cos() * ce, ang.sin() * ce, elev.sin()).norm();

        let up_ref = if dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side1 = dir.cross(up_ref).norm();
        let side2 = dir.cross(side1).norm();

        let p_in = dir * (r_in * (0.78 + 0.48 * r3));
        let p_out = dir * (r_out * (0.72 + 0.52 * r4));
        let p_mid1 = p_in * 0.65 + p_out * 0.35;
        let p_mid2 = p_in * 0.28 + p_out * 0.72;
        let w_mid = base_w * (0.6 + 0.9 * r1);
        let w_mid2 = w_mid * 0.42;

        // Crossed orthogonal razor-tapered needles (sharp inner tip -> bold belly -> sleek taper -> razor needle outer tip!)
        for &(side, nrm) in &[(side1, side2), (side2, side1)] {
            let bv = mesh.positions.len() as u32;
            mesh.push_vert(p_in, nrm, Vec2::new(0.0, 0.5));
            mesh.push_vert(p_mid1 - side * w_mid, nrm, Vec2::new(0.35, 0.0));
            mesh.push_vert(p_mid1 + side * w_mid, nrm, Vec2::new(0.35, 1.0));
            mesh.push_vert(p_mid2 - side * w_mid2, nrm, Vec2::new(0.72, 0.12));
            mesh.push_vert(p_mid2 + side * w_mid2, nrm, Vec2::new(0.72, 0.88));
            mesh.push_vert(p_out, nrm, Vec2::new(1.0, 0.5));
            mesh.push_tri(bv, bv + 1, bv + 2);
            mesh.push_tri(bv + 1, bv + 3, bv + 2);
            mesh.push_tri(bv + 2, bv + 3, bv + 4);
            mesh.push_tri(bv + 3, bv + 5, bv + 4);
        }
    }
    mesh
}
