//! Universal Layer-1 Parametric Foliage Card Cluster Builder.
//! Generates curved, outward-normal-blended foliage card canopies with natural horizontal/drooping
//! broadleaf pad orientation (`card_droop`), 3D directional canopy AO, and sunlit crown tinting.

use std::f32::consts::{PI, TAU};

use crate::math::{Vec2, Vec3};
use super::botanical::BranchTip;
use super::Mesh;

#[inline]
fn lcg(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*rng >> 40) as u32) as f32 / 16_777_216.0
}

fn basis_from_dir(d: Vec3) -> (Vec3, Vec3) {
    let n = d.norm();
    let up = if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let u = up.cross(n).norm();
    let v = n.cross(u).norm();
    (u, v)
}

#[derive(Clone, Debug)]
pub struct FoliageClusterParams {
    pub cards: u32,
    pub card_w: f32,
    pub card_h: f32,
    pub spread: [f32; 3],
    pub bend: f32,
    pub cross: bool,
    pub double_sided: bool,
    pub normal_blend: f32,
    pub seed: u64,
    pub leaf_style: String,  // "card" | "cross3" | "blossom" | "hemi" | "cluster"
    pub wind_vcol: bool,     // paint canopy AO + wind sway weight in vertex RGBA
    pub cluster_spread: f32, // radial scatter tightness around branch tips (0.2..2.5)
    pub twig_align: f32,     // 0=random orientation, 1=aligned radially outward from canopy/branch
    pub card_droop: f32,     // -0.5..1.0 tilts leaf sprays horizontal/gently weeping instead of upright spikes
    pub canopy_ao: f32,      // 0..0.85 radial+vertical interior canopy occlusion depth
    pub sun_tint: f32,       // 0..0.45 warm sunlit highlight tint on outer upper crown tips
    pub atlas_grid: [u32; 2], // [cols, rows] sprite atlas tiling (e.g. [2, 2] for 2x2 leaf_atlas sprays)
    pub ellipsoid_normals: bool, // transfer smooth outward normals from enclosing canopy ellipsoid proxy
}

impl Default for FoliageClusterParams {
    fn default() -> Self {
        Self {
            cards: 48,
            card_w: 0.90,
            card_h: 0.90,
            spread: [1.5, 1.0, 1.5],
            bend: 0.18,
            cross: true,
            double_sided: true,
            normal_blend: 0.85,
            seed: 42,
            leaf_style: "card".into(),
            wind_vcol: true,
            cluster_spread: 0.85,
            twig_align: 0.45,
            card_droop: 0.35,
            canopy_ao: 0.42,
            sun_tint: 0.14,
            atlas_grid: [1, 1],
            ellipsoid_normals: true,
        }
    }
}

/// Appends one bent 2x2 quad foliage card with atlas-tile UV coordinates (`uv_rect = [u0, v0, u1, v1]`).
#[allow(clippy::too_many_arguments)]
fn append_leaf_card(
    out: &mut Mesh,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    w: f32,
    h: f32,
    bend: f32,
    uv_rect: [f32; 4],
    double_sided: bool,
) {
    let face_n = right.cross(up).norm();
    let hw = w * 0.5;
    let hh = h * 0.5;
    let base = out.positions.len() as u32;
    let [u0, v0, u1, v1] = uv_rect;

    for iy in 0..3 {
        let fv = iy as f32 * 0.5;
        let ly = (fv - 0.5) * 2.0;
        let tv = v0 + (1.0 - fv) * (v1 - v0);
        for ix in 0..3 {
            let fu = ix as f32 * 0.5;
            let lx = (fu - 0.5) * 2.0;
            let tu = u0 + fu * (u1 - u0);
            let arch = -(lx * lx * 0.55 + ly * ly * 0.45) * bend * w.max(h);
            let p = center + right * (lx * hw) + up * (ly * hh) + face_n * arch;
            out.push_vert(p, face_n, Vec2::new(tu, tv));
        }
    }
    for iy in 0..2u32 {
        for ix in 0..2u32 {
            let a = base + iy * 3 + ix;
            let b = a + 1;
            let c = a + 3;
            let d = c + 1;
            out.push_tri(a, b, d);
            out.push_tri(a, d, c);
        }
    }

    if double_sided {
        let back_base = out.positions.len() as u32;
        for i in 0..9usize {
            let p = out.positions[base as usize + i];
            let n = out.normals[base as usize + i];
            let uv = out.uvs[base as usize + i];
            out.positions.push(p);
            out.normals.push(n);
            out.uvs.push(uv);
        }
        for iy in 0..2u32 {
            for ix in 0..2u32 {
                let a = back_base + iy * 3 + ix;
                let b = a + 1;
                let c = a + 3;
                let d = c + 1;
                out.push_tri(a, d, b);
                out.push_tri(a, c, d);
            }
        }
    }
}

/// Builds a universal parametric foliage card canopy/cluster with `[0,1]^2` leaf-card UVs,
/// layered sub-bough pad orientation, outward-smoothed normals & rich 3D canopy ambient occlusion.
pub fn build_foliage_cards(params: &FoliageClusterParams, anchors: Option<&[BranchTip]>) -> Mesh {
    let mut out = Mesh::new();
    let mut rng = params.seed.wrapping_mul(1103515245) ^ 0xA5A5_5A5A_1234_5678;
    let card_cnt = params.cards.clamp(4, 2400) as usize;
    let nblend = params.normal_blend.clamp(0.0, 1.0);
    let bend = params.bend.clamp(0.0, 0.65);
    let cspread = params.cluster_spread.clamp(0.20, 2.50);
    let align = params.twig_align.clamp(0.0, 1.0);
    let cdroop = params.card_droop.clamp(-0.5, 1.0);

    let canopy_center = if let Some(tips) = anchors.filter(|t| !t.is_empty()) {
        let mut sum = Vec3::ZERO;
        for t in tips {
            sum = sum + t.pos;
        }
        let avg = sum * (1.0 / tips.len() as f32);
        avg - Vec3::new(0.0, params.card_h * 0.42, 0.0)
    } else {
        Vec3::new(0.0, -params.spread[1] * 0.25, 0.0)
    };

    let lstyle = params.leaf_style.to_lowercase();
    let multi_3d = matches!(lstyle.as_str(), "blossom" | "cross3" | "cluster" | "hemi" | "sakura");

    for ci in 0..card_cnt {
        let (pos, scale_j, tip_dir_opt) = if let Some(tips) = anchors.filter(|t| !t.is_empty()) {
            let tip = tips[ci % tips.len()];
            // Clamp radial scatter strictly within card overlap radius so ZERO detached leaf puffs can ever float in mid-air!
            let max_attached_r = params.card_w.max(params.card_h) * 0.64;
            let r = (tip.radius * cspread).min(max_attached_r);
            let theta = (ci as f32) * 2.3999632 + lcg(&mut rng) * 0.65;
            // Flatter horizontal layered weeping spray scatter (prevents spherical pom-pom clustering!)
            let rad = (0.08 + lcg(&mut rng) * 0.92).sqrt() * r;
            let dy = (lcg(&mut rng) - 0.48) * r * 0.28;
            let along = (lcg(&mut rng) - 0.48) * r * 0.40;
            let p = tip.pos + tip.dir * along + Vec3::new(theta.cos() * rad, dy, theta.sin() * rad);
            let order_scale = 0.94_f32.powi(tip.order.saturating_sub(2).min(4) as i32);
            let sz_j = (0.76 + lcg(&mut rng) * 0.46) * (0.90 + 0.18 * tip.crown_frac) * order_scale;
            (p, sz_j, Some(tip.dir))
        } else {
            let u = (ci as f32 + 0.5) / card_cnt as f32;
            let phi = (1.0 - 2.0 * u).acos();
            let theta = ci as f32 * 2.3999632 + lcg(&mut rng) * 0.35;
            let rad = (0.35 + lcg(&mut rng) * 0.65).cbrt();
            let sx = phi.sin() * theta.cos() * rad * params.spread[0];
            let sy = phi.cos() * rad * params.spread[1];
            let sz = phi.sin() * theta.sin() * rad * params.spread[2];
            (Vec3::new(sx, sy, sz), 0.78 + lcg(&mut rng) * 0.48, None)
        };

        let cw = params.card_w * scale_j;
        let ch = params.card_h * scale_j;
        let yaw = lcg(&mut rng) * TAU;
        let pitch = (lcg(&mut rng) - 0.5) * PI * 0.55;
        let roll = (lcg(&mut rng) - 0.5) * PI * 0.55;
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();

        let rand_fwd = Vec3::new(sy * cp, sp, cy * cp).norm();
        // Horizontal radial outward vector + gentle natural downward droop (prevents upright fern spikes!)
        let horiz_raw = Vec3::new(pos.x - canopy_center.x, 0.0, pos.z - canopy_center.z);
        let horiz_out = if horiz_raw.len() > 0.05 { horiz_raw.norm() } else { Vec3::new(sy, 0.0, cy).norm() };
        let out_spray = (horiz_out + Vec3::new(0.0, 0.18 - cdroop * 0.62, 0.0)).norm();
        let base_axis = if let Some(td) = tip_dir_opt {
            let td_flat = Vec3::new(td.x, td.y * (1.0 - cdroop * 0.75) - cdroop * 0.25, td.z);
            let td_n = if td_flat.len() > 1e-4 { td_flat.norm() } else { out_spray };
            (td_n * 0.45 + out_spray * 0.55).norm()
        } else {
            out_spray
        };

        // Card face normal tilts gently upward/outward like real sun-catching broadleaf sprays
        let face_target = (Vec3::new(0.0, 0.72, 0.0) + horiz_out * 0.45 + rand_fwd * 0.45).norm();
        let fwd = (rand_fwd * (1.0 - align * 0.55) + face_target * (align * 0.55)).norm();
        let (u0, v0) = basis_from_dir(fwd);
        let mut right = (u0 * cr + v0 * sr).norm();
        let mut up = (v0 * cr - u0 * sr).norm();
        if align > 0.05 {
            // Card +Y (twig tip) points radially outward & slightly drooping, never straight vertical!
            let up_mix = up * (1.0 - align * 0.78) + base_axis * (align * 0.78);
            if up_mix.len() > 1e-4 {
                up = up_mix.norm();
                let r_raw = up.cross(fwd);
                if r_raw.len() > 1e-4 {
                    right = r_raw.norm();
                }
            }
        }

        let cols = params.atlas_grid[0].clamp(1, 8);
        let rows = params.atlas_grid[1].clamp(1, 8);
        let pick_uv_rect = |r: &mut u64| -> [f32; 4] {
            if cols == 1 && rows == 1 {
                return [0.0, 0.0, 1.0, 1.0];
            }
            let total_tiles = cols * rows;
            let tile = ((lcg(r) * total_tiles as f32) as u32).min(total_tiles - 1);
            let tc = tile % cols;
            let tr = tile / cols;
            let du = 1.0 / cols as f32;
            let dv = 1.0 / rows as f32;
            let pad = 0.004;
            [
                tc as f32 * du + pad,
                tr as f32 * dv + pad,
                (tc + 1) as f32 * du - pad,
                (tr + 1) as f32 * dv - pad,
            ]
        };

        let uv0 = pick_uv_rect(&mut rng);
        append_leaf_card(&mut out, pos, right, up, cw, ch, bend, uv0, params.double_sided);

        if params.cross || multi_3d {
            // Secondary intersecting card rotated ~68 deg around outward twig axis for crisp 3D volume
            let c_right = (right * 0.36 + fwd * 0.933).norm();
            let c_up = (up * 0.94 + right * 0.34).norm();
            let uv1 = pick_uv_rect(&mut rng);
            append_leaf_card(&mut out, pos, c_right, c_up, cw * 0.92, ch * 0.92, bend, uv1, params.double_sided);
        }
        if multi_3d {
            let h_right = (right * 0.65 - fwd * 0.76).norm();
            let h_up = (fwd * 0.65 + right * 0.76).norm();
            let top_off = Vec3::new(0.0, ch * 0.12, 0.0);
            let uv2 = pick_uv_rect(&mut rng);
            append_leaf_card(&mut out, pos + top_off, h_right, h_up, cw * 0.95, ch * 0.95, bend * 1.35, uv2, params.double_sided);
        }
    }

    // Transfer smooth canopy normals from enclosing ellipsoid proxy (eliminates flat card shading!)
    if !out.positions.is_empty() && nblend > 1e-4 {
        let mut pmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut pmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for p in &out.positions {
            let v = Vec3::from_arr(*p);
            pmin = pmin.min(v);
            pmax = pmax.max(v);
        }
        let ellip_c = if params.ellipsoid_normals {
            let mid = (pmin + pmax) * 0.5;
            Vec3::new(mid.x, mid.y - (pmax.y - pmin.y) * 0.08, mid.z)
        } else {
            canopy_center
        };
        let rx = ((pmax.x - pmin.x) * 0.5).max(0.25);
        let ry = ((pmax.y - pmin.y) * 0.5).max(0.25);
        let rz = ((pmax.z - pmin.z) * 0.5).max(0.25);
        let inv_rx2 = 1.0 / (rx * rx);
        let inv_ry2 = 1.0 / (ry * ry);
        let inv_rz2 = 1.0 / (rz * rz);
        let is_hemi = lstyle == "hemi";
        let eff_blend = if is_hemi { nblend.max(0.92) } else { nblend };
        let up_bias = if is_hemi { 0.24 } else { 0.12 };
        for i in 0..out.positions.len() {
            let p = Vec3::from_arr(out.positions[i]);
            let d = p - ellip_c;
            let raw_proxy = if params.ellipsoid_normals {
                Vec3::new(d.x * inv_rx2, d.y * inv_ry2, d.z * inv_rz2)
            } else {
                d
            };
            let proxy_n = if raw_proxy.len_sq() > 1e-8 {
                (raw_proxy.norm() + Vec3::new(0.0, up_bias, 0.0)).norm()
            } else {
                Vec3::new(0.0, 1.0, 0.0)
            };
            let face_n = Vec3::from_arr(out.normals[i]);
            let blended = (face_n * (1.0 - eff_blend) + proxy_n * eff_blend).norm();
            out.normals[i] = blended.to_arr();
        }
    }

    if params.wind_vcol && !out.positions.is_empty() {
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        let mut max_rad = 0.25f32;
        for p in &out.positions {
            min_y = min_y.min(p[1]);
            max_y = max_y.max(p[1]);
            let d = (Vec3::from_arr(*p) - canopy_center).len();
            if d > max_rad {
                max_rad = d;
            }
        }
        let span_y = (max_y - min_y).max(0.1);
        let ao_amt = params.canopy_ao.clamp(0.0, 0.85);
        let sun_t = params.sun_tint.clamp(0.0, 0.45);
        let verts_per_card = if params.double_sided { 18usize } else { 9usize };
        let mut v_rng = params.seed.wrapping_mul(6364136223846793005) ^ 0xCAFE_BABE_1337;
        let mut card_jitter = 1.0f32;
        out.colors.reserve(out.positions.len());
        for (vi, p) in out.positions.iter().enumerate() {
            if vi % verts_per_card == 0 {
                // Per-card natural micro-variation breaks up flat uniform green mass into crisp botanical layers
                card_jitter = 0.88 + lcg(&mut v_rng) * 0.24;
            }
            let pv = Vec3::from_arr(*p);
            let h_frac = ((pv.y - min_y) / span_y).clamp(0.0, 1.0);
            let r_frac = ((pv - canopy_center).len() / max_rad).clamp(0.0, 1.0);
            // Keep deep AO strictly inside the inner canopy cavity (`exposure < 0.55`);
            // outer & upper sunlit crown shell stays radiant (remember sRGB vertex colors are ^2.2 in PBR!)
            let exposure = (h_frac * 0.54 + r_frac * 0.46).clamp(0.0, 1.0);
            let exp_outer = ((exposure - 0.10) / 0.80).clamp(0.0, 1.0);
            let exp_s = exp_outer * exp_outer * (3.0 - 2.0 * exp_outer);
            let ao = ((1.0 - ao_amt * (1.0 - exp_s)) * card_jitter).clamp(0.30, 1.0);
            // Warm golden-lime sunlit crown lift across outer upper & sunlit lobes; cool deep forest inside
            let warm = ((exp_s - 0.28) * 1.65).clamp(0.0, 1.0) * sun_t;
            let vr = (ao * (1.0 + warm * 0.95)).clamp(0.24, 1.0);
            let vg = (ao * (1.0 + warm * 0.62)).clamp(0.28, 1.0);
            let vb = (ao * (1.0 - warm * 0.52)).clamp(0.18, 1.0);
            let sway = (0.20 + 0.80 * (h_frac * 0.65 + r_frac * 0.35)).clamp(0.0, 1.0);
            out.colors.push([vr, vg, vb, sway]);
        }
    }

    out
}
