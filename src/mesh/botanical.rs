//! Universal Layer-1 Parametric Botanical Geometry:
//! - `build_branch_skeleton`: recursive curved tapered branching skeleton with root flares & cylindrical bark UVs.
//! - `build_foliage_cards`: bent crossed foliage cards with `[0,1]^2` alpha-cutout UVs and outward-smoothed canopy normals.
//! Zero hardcoded tree species — express any style (sakura, pine, oak, willow, alien, bush) purely via DSL parameters + materials.

use std::f32::consts::{PI, TAU};

use crate::math::{Vec2, Vec3};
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
pub struct TreeParams {
    pub height: f32,
    pub radius: f32,
    pub taper: f32,
    pub levels: u32,
    pub splits: u32,
    pub spread_deg: f32,
    pub gnarl: f32,
    pub droop: f32,
    pub roots: u32,
    pub radial_segs: u32,
    pub seed: u64,
}

impl Default for TreeParams {
    fn default() -> Self {
        Self {
            height: 4.5,
            radius: 0.24,
            taper: 0.66,
            levels: 3,
            splits: 3,
            spread_deg: 36.0,
            gnarl: 0.22,
            droop: 0.12,
            roots: 4,
            radial_segs: 8,
            seed: 42,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BranchTip {
    pub pos: Vec3,
    pub dir: Vec3,
    pub radius: f32,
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
    pub leaf_style: String, // "card" | "cross3" | "blossom" | "hemi" | "cluster"
    pub wind_vcol: bool,    // paint subtle canopy AO + wind sway weight in vertex alpha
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
        }
    }
}

/// Appends a smooth multi-ring tapered curved branch tube along control points `pts` with radii `rads`.
fn append_spline_tube(out: &mut Mesh, pts: &[Vec3], rads: &[f32], segs: usize, v_start: f32, v_scale: f32) {
    if pts.len() < 2 || pts.len() != rads.len() {
        return;
    }
    let s = segs.clamp(4, 24);
    let base = out.positions.len() as u32;
    let first_dir = (pts[1] - pts[0]).norm();
    let (mut prev_u, _) = basis_from_dir(first_dir);
    let mut accum_len = 0.0f32;

    for i in 0..pts.len() {
        if i > 0 {
            accum_len += (pts[i] - pts[i - 1]).len();
        }
        let tang = if i == 0 {
            (pts[1] - pts[0]).norm()
        } else if i + 1 == pts.len() {
            (pts[i] - pts[i - 1]).norm()
        } else {
            (pts[i + 1] - pts[i - 1]).norm()
        };
        let u_raw = prev_u - tang * prev_u.dot(tang);
        let u = if u_raw.len() > 1e-5 { u_raw.norm() } else { basis_from_dir(tang).0 };
        let v = tang.cross(u).norm();
        prev_u = u;

        let r = rads[i].max(0.004);
        let uv_v = v_start + accum_len * v_scale;
        for k in 0..=s {
            let frac = k as f32 / s as f32;
            let ang = frac * TAU;
            let (sa, ca) = ang.sin_cos();
            let n = (u * ca + v * sa).norm();
            let p = pts[i] + n * r;
            out.push_vert(p, n, Vec2::new(frac, uv_v));
        }
    }
    let stride = (s + 1) as u32;
    // Cap branch base cleanly so every tube is closed with positive outward winding
    let base_c = out.push_vert(pts[0], -first_dir, Vec2::new(0.5, v_start));
    for k in 0..s as u32 {
        out.push_tri(base_c, base + k + 1, base + k);
    }
    for i in 0..(pts.len() - 1) as u32 {
        for k in 0..s as u32 {
            let a = base + i * stride + k;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            out.push_tri(a, b, c);
            out.push_tri(b, d, c);
        }
    }
    // Cap branch tip cleanly so tips are watertight with positive outward winding
    let tip_p = *pts.last().unwrap();
    let tip_dir = (tip_p - pts[pts.len() - 2]).norm();
    let tip_c = out.push_vert(tip_p + tip_dir * (rads.last().copied().unwrap_or(0.01) * 0.4), tip_dir, Vec2::new(0.5, v_start + accum_len * v_scale));
    let last_ring = base + (pts.len() as u32 - 1) * stride;
    for k in 0..s as u32 {
        out.push_tri(last_ring + k, last_ring + k + 1, tip_c);
    }
}

/// Builds a universal parametric recursive branching skeleton grounded cleanly at `y = 0`,
/// returning `(skeleton_mesh, branch_tips)` ready to pair with `build_foliage_cards`.
pub fn build_branch_skeleton(params: &TreeParams) -> (Mesh, Vec<BranchTip>) {
    let mut out = Mesh::new();
    let mut tips: Vec<BranchTip> = Vec::new();
    let mut rng = params.seed.wrapping_mul(2654435761) ^ 0x9E37_79B9_7F4A_7C15;

    let h = params.height.clamp(0.8, 30.0);
    let r0 = params.radius.clamp(0.03, h * 0.25);
    let taper = params.taper.clamp(0.35, 0.92);
    let levels = params.levels.clamp(1, 4);
    let splits = params.splits.clamp(2, 5);
    let spread_rad = params.spread_deg.clamp(10.0, 75.0).to_radians();
    let gnarl = params.gnarl.clamp(0.0, 0.85);
    let droop = params.droop.clamp(-0.4, 0.65);
    let base_segs = params.radial_segs.clamp(5, 16) as usize;
    let v_scale = 1.0 / (r0 * TAU).max(0.35);

    // 1. Grounded root flares seated strictly at y = 0
    let root_cnt = params.roots.min(8);
    for rk in 0..root_cnt {
        let ang = (rk as f32 / root_cnt.max(1) as f32) * TAU + (lcg(&mut rng) - 0.5) * 0.45;
        let reach = r0 * (2.1 + lcg(&mut rng) * 1.1);
        let p0 = Vec3::new(ang.cos() * r0 * 0.35, r0 * 1.65, ang.sin() * r0 * 0.35);
        let p1 = Vec3::new(ang.cos() * reach * 0.55, r0 * 0.55, ang.sin() * reach * 0.55);
        let p2 = Vec3::new(ang.cos() * reach, 0.0, ang.sin() * reach);
        append_spline_tube(&mut out, &[p0, p1, p2], &[r0 * 0.52, r0 * 0.34, r0 * 0.14], 5, 0.0, v_scale);
    }

    // 2. Recursive curved branches: (start, dir, len, radius, depth, v_offset)
    let trunk_len = h * (0.36 + (4u32.saturating_sub(levels) as f32) * 0.06).min(0.55);
    let mut stack = vec![(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), trunk_len, r0, 0u32, 0.0f32)];

    while let Some((start, dir, len, rad, depth, v_off)) = stack.pop() {
        let (u_ax, v_ax) = basis_from_dir(dir);
        let g1 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * 0.24;
        let g2 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * 0.24;
        let g3 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * 0.30;
        let g4 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * 0.30;
        let droop_y = if depth == 0 { 0.0 } else { -droop * len * (0.28 + 0.18 * depth as f32) };

        let p0 = start;
        let p1 = start + dir * (len * 0.35) + u_ax * g1 + v_ax * g2;
        let p2 = start + dir * (len * 0.72) + u_ax * g3 + v_ax * g4 + Vec3::new(0.0, droop_y * 0.55, 0.0);
        let p3 = start + dir * len + u_ax * (g3 * 0.85) + v_ax * (g4 * 0.85) + Vec3::new(0.0, droop_y, 0.0);
        let p3 = Vec3::new(p3.x, p3.y.max(0.08), p3.z);

        let r_end = (rad * taper).max(0.012);
        let r1 = rad * (1.0 - (1.0 - taper) * 0.33);
        let r2 = rad * (1.0 - (1.0 - taper) * 0.68);
        let segs = base_segs.saturating_sub(depth as usize * 2).max(4);
        append_spline_tube(&mut out, &[p0, p1, p2, p3], &[rad, r1, r2, r_end], segs, v_off, v_scale);

        let end_dir = (p3 - p2).norm();
        let next_v = v_off + len * v_scale;

        if depth >= levels {
            tips.push(BranchTip { pos: p3, dir: end_dir, radius: (h * 0.18).max(0.45) });
            continue;
        }
        // Sub-terminal branches also carry inner foliage volume for rich layered canopies
        if depth + 1 == levels && levels >= 2 {
            tips.push(BranchTip { pos: p3, dir: end_dir, radius: (h * 0.16).max(0.40) });
        }

        let n_children = if depth == 0 {
            splits
        } else {
            (splits - if lcg(&mut rng) > 0.65 && splits > 2 { 1 } else { 0 }).max(2)
        };
        let child_r = (r_end / (n_children as f32).sqrt()).clamp(0.012, r_end * 0.86);
        let yaw_base = lcg(&mut rng) * TAU;
        for ci in 0..n_children {
            let yaw = yaw_base + (ci as f32 / n_children as f32) * TAU + (lcg(&mut rng) - 0.5) * 0.55;
            let pitch = spread_rad * (0.72 + lcg(&mut rng) * 0.52);
            let (bu, bv) = basis_from_dir(end_dir);
            let radial = (bu * yaw.cos() + bv * yaw.sin()).norm();
            let mut cdir = (end_dir * pitch.cos() + radial * pitch.sin()).norm();
            // Gently bias branches upward so trees don't dive into the ground unless droop is high
            cdir = (cdir + Vec3::new(0.0, (0.28 - droop * 0.35).max(-0.15), 0.0)).norm();
            let clen = len * (0.64 + lcg(&mut rng) * 0.22);
            // Spawn primary children near branch end, with slight stagger along upper 20% for organic forks
            let spawn_t = if ci == 0 { 1.0 } else { 0.82 + lcg(&mut rng) * 0.18 };
            let spawn_p = p2 * (1.0 - spawn_t) + p3 * spawn_t;
            stack.push((spawn_p, cdir, clen, child_r, depth + 1, next_v));
        }
    }

    (out, tips)
}

/// Appends one bent 2x2 quad foliage card with `[0,1]^2` UV coordinates and outward-smoothed canopy normals.
fn append_leaf_card(
    out: &mut Mesh,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    w: f32,
    h: f32,
    bend: f32,
    canopy_center: Vec3,
    normal_blend: f32,
    double_sided: bool,
) {
    let face_n = right.cross(up).norm();
    let hw = w * 0.5;
    let hh = h * 0.5;
    let base = out.positions.len() as u32;

    // 3x3 vertex grid -> 4 quads with gentle organic arch (`bend`)
    for iy in 0..3 {
        let fv = iy as f32 * 0.5; // 0.0, 0.5, 1.0
        let ly = (fv - 0.5) * 2.0; // -1, 0, 1
        for ix in 0..3 {
            let fu = ix as f32 * 0.5;
            let lx = (fu - 0.5) * 2.0;
            let arch = -(lx * lx * 0.55 + ly * ly * 0.45) * bend * w.max(h);
            let p = center + right * (lx * hw) + up * (ly * hh) + face_n * arch;
            let out_n = p - canopy_center;
            let sphere_n = if out_n.len() > 1e-4 { out_n.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
            let n = (face_n * (1.0 - normal_blend) + sphere_n * normal_blend).norm();
            out.push_vert(p, n, Vec2::new(fu, 1.0 - fv));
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
        // Backface copy keeping smooth outward canopy normals (never dark underside seams in Roblox!)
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

/// Builds a universal parametric foliage card canopy/cluster with `[0,1]^2` leaf-card UVs
/// and outward-smoothed normals (ready for Roblox `SurfaceAppearance.AlphaMode = Transparency`).
pub fn build_foliage_cards(params: &FoliageClusterParams, anchors: Option<&[BranchTip]>) -> Mesh {
    let mut out = Mesh::new();
    let mut rng = params.seed.wrapping_mul(1103515245) ^ 0xA5A5_5A5A_1234_5678;
    let card_cnt = params.cards.clamp(4, 240) as usize;
    let nblend = params.normal_blend.clamp(0.0, 1.0);
    let bend = params.bend.clamp(0.0, 0.6);

    // Determine canopy centroid for smooth outward spherical normal shading
    let canopy_center = if let Some(tips) = anchors.filter(|t| !t.is_empty()) {
        let mut sum = Vec3::ZERO;
        for t in tips {
            sum = sum + t.pos;
        }
        let avg = sum * (1.0 / tips.len() as f32);
        // Shift normal center slightly downward so top of canopy catches bright sky lighting
        avg - Vec3::new(0.0, params.card_h * 0.45, 0.0)
    } else {
        Vec3::new(0.0, -params.spread[1] * 0.25, 0.0)
    };

    for ci in 0..card_cnt {
        let (pos, scale_j) = if let Some(tips) = anchors.filter(|t| !t.is_empty()) {
            let tip = tips[ci % tips.len()];
            let r = tip.radius;
            // Golden-angle jitter around branch tip for even, non-clumpy coverage
            let theta = (ci as f32) * 2.3999632 + lcg(&mut rng) * 0.6;
            let rad = (0.15 + lcg(&mut rng) * 0.85).sqrt() * r * 0.85;
            let dy = (lcg(&mut rng) - 0.38) * r * 0.72;
            let p = tip.pos + tip.dir * (r * 0.12) + Vec3::new(theta.cos() * rad, dy, theta.sin() * rad);
            (p, 0.78 + lcg(&mut rng) * 0.48)
        } else {
            // Fibonacci ellipsoid scatter
            let u = (ci as f32 + 0.5) / card_cnt as f32;
            let phi = (1.0 - 2.0 * u).acos();
            let theta = ci as f32 * 2.3999632 + lcg(&mut rng) * 0.35;
            let rad = (0.35 + lcg(&mut rng) * 0.65).cbrt();
            let sx = phi.sin() * theta.cos() * rad * params.spread[0];
            let sy = phi.cos() * rad * params.spread[1];
            let sz = phi.sin() * theta.sin() * rad * params.spread[2];
            (Vec3::new(sx, sy, sz), 0.78 + lcg(&mut rng) * 0.48)
        };

        let cw = params.card_w * scale_j;
        let ch = params.card_h * scale_j;
        let yaw = lcg(&mut rng) * TAU;
        let pitch = (lcg(&mut rng) - 0.5) * PI * 0.55;
        let roll = (lcg(&mut rng) - 0.5) * PI * 0.45;
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();

        let fwd = Vec3::new(sy * cp, sp, cy * cp).norm();
        let (u0, v0) = basis_from_dir(fwd);
        let right = (u0 * cr + v0 * sr).norm();
        let up = (v0 * cr - u0 * sr).norm();

        append_leaf_card(&mut out, pos, right, up, cw, ch, bend, canopy_center, nblend, params.double_sided);

        let lstyle = params.leaf_style.to_lowercase();
        let multi_3d = matches!(lstyle.as_str(), "blossom" | "cross3" | "cluster" | "hemi" | "sakura");
        if params.cross || multi_3d {
            // Intersecting perpendicular card (~75 deg yaw) for lush volumetric silhouette from every angle
            let c_right = (right * 0.25 + fwd * 0.968).norm();
            let c_up = (up * 0.92 + right * 0.38).norm();
            append_leaf_card(&mut out, pos, c_right, c_up, cw * 0.92, ch * 0.92, bend, canopy_center, nblend, params.double_sided);
        }
        if multi_3d {
            // 3rd horizontal / hemispherical crown card so top-down views never show paper-thin edges!
            let h_right = (right * 0.65 - fwd * 0.76).norm();
            let h_up = (fwd * 0.65 + right * 0.76).norm();
            let top_off = Vec3::new(0.0, ch * 0.12, 0.0);
            append_leaf_card(&mut out, pos + top_off, h_right, h_up, cw * 0.95, ch * 0.95, bend * 1.35, canopy_center, nblend, params.double_sided);
        }
    }

    if params.wind_vcol && !out.positions.is_empty() {
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for p in &out.positions {
            min_y = min_y.min(p[1]);
            max_y = max_y.max(p[1]);
        }
        let span_y = (max_y - min_y).max(0.1);
        out.colors.reserve(out.positions.len());
        for p in &out.positions {
            let h_frac = ((p[1] - min_y) / span_y).clamp(0.0, 1.0);
            let radial = (Vec3::from_arr(*p) - canopy_center).len();
            let sway = (0.25 + 0.75 * h_frac).clamp(0.0, 1.0);
            let ao = (0.86 + 0.14 * h_frac + (radial * 0.02).min(0.05)).clamp(0.82, 1.0);
            out.colors.push([ao, ao, ao, sway]);
        }
    }

    out
}
