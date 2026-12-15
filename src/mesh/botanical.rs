//! Universal Layer-1 Parametric Botanical Skeleton Geometry:
//! - `build_branch_skeleton`: recursive Catmull-Rom smoothed branching skeleton with continuous
//!   central leader continuation, flared branch-crotch collars, seamless fluted root buttresses,
//!   sharp ridged longitudinal bark displacement, phototropism & balanced crown envelopes.
//! - Re-exports `build_foliage_cards` & `FoliageClusterParams` from `botanical_foliage`.
//! Zero hardcoded tree species — express any style (oak, ash, sakura, pine, willow, alien) via DSL params.

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
pub use super::botanical_foliage::{build_foliage_cards, FoliageClusterParams};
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
    pub trunk_frac: f32,   // 0=auto; explicit 0.16..0.65 sets main fork height ratio
    pub flare: f32,        // 0..1.5 seamless fluted root buttress flare on lower trunk
    pub bark_bump: f32,    // 0..0.25 sharp ridged longitudinal bark furrow silhouette displacement
    pub up_bias: f32,      // -0.5..1.2 phototropism upward branch arc bias
    pub crown_aspect: f32, // 0.4..2.2 horizontal/vertical crown spread factor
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
            trunk_frac: 0.0,
            flare: 0.42,
            bark_bump: 0.06,
            up_bias: 0.28,
            crown_aspect: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BranchTip {
    pub pos: Vec3,
    pub dir: Vec3,
    pub radius: f32,
    pub order: u32,
    pub crown_frac: f32,
}

/// Evaluates Catmull-Rom interpolation across control points `pts` and radii `rads` at normalized `t in [0, 1]`.
fn eval_catmull(pts: &[Vec3], rads: &[f32], t: f32) -> (Vec3, f32) {
    let n = pts.len();
    let seg_f = (t.clamp(0.0, 1.0)) * (n - 1) as f32;
    let i1 = (seg_f.floor() as usize).min(n - 2);
    let u = seg_f - i1 as f32;
    let i0 = i1.saturating_sub(1);
    let i2 = (i1 + 1).min(n - 1);
    let i3 = (i1 + 2).min(n - 1);
    let u2 = u * u;
    let u3 = u2 * u;
    let p = (pts[i1] * 2.0
        + (pts[i2] - pts[i0]) * u
        + (pts[i0] * 2.0 - pts[i1] * 5.0 + pts[i2] * 4.0 - pts[i3]) * u2
        + (-pts[i0] + pts[i1] * 3.0 - pts[i2] * 3.0 + pts[i3]) * u3)
        * 0.5;
    let r = rads[i1] * (1.0 - u) + rads[i2] * u;
    (p, r)
}

/// Appends a Catmull-Rom subdivided curved branch tube with optional seamless fluted root buttresses,
/// flared branch-crotch collar, and ridged longitudinal bark displacement (zero polygonal kinks!).
#[allow(clippy::too_many_arguments)]
fn append_spline_tube(
    out: &mut Mesh,
    ctrl_pts: &[Vec3],
    ctrl_rads: &[f32],
    samples: usize,
    segs: usize,
    v_start: f32,
    v_scale: f32,
    flare_amt: f32,
    flare_lobes: f32,
    collar_amt: f32,
    bark_bump: f32,
    phase: f32,
    ao_start: f32,
    ao_end: f32,
) {
    if ctrl_pts.len() < 2 || ctrl_pts.len() != ctrl_rads.len() {
        return;
    }
    let n_samp = samples.clamp(4, 24);
    let mut pts = Vec::with_capacity(n_samp);
    let mut rads = Vec::with_capacity(n_samp);
    for si in 0..n_samp {
        let t = si as f32 / (n_samp - 1) as f32;
        // Pack extra rings near base when root flare is active for smooth curved buttresses
        let t_warped = if flare_amt > 0.05 { t.powf(1.28) } else { t };
        let (p, mut r) = eval_catmull(ctrl_pts, ctrl_rads, t_warped);
        if collar_amt > 0.01 {
            r *= 1.0 + collar_amt * (-t_warped * 9.5).exp();
        }
        pts.push(p);
        rads.push(r);
    }

    let s = segs.clamp(4, 24);
    let base = out.positions.len() as u32;
    let first_dir = (pts[1] - pts[0]).norm();
    let (mut prev_u, _) = basis_from_dir(first_dir);
    let mut accum_len = 0.0f32;
    let total_len: f32 = pts.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f32>().max(1e-4);

    for i in 0..pts.len() {
        if i > 0 {
            accum_len += (pts[i] - pts[i - 1]).len();
        }
        let t_frac = (accum_len / total_len).clamp(0.0, 1.0);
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

        let r_base = rads[i].max(0.004);
        let uv_v = v_start + accum_len * v_scale;
        // Steep compact root buttress flare decaying cleanly over lower ~35% of trunk
        let flare_decay = (-t_frac * 5.2).exp();
        let ao_t = ao_start + (ao_end - ao_start) * t_frac;

        for k in 0..=s {
            let frac = k as f32 / s as f32;
            let ang = frac * TAU;
            let (sa, ca) = ang.sin_cos();
            let dir_rad = (u * ca + v * sa).norm();

            let mut r_mult = 1.0f32;
            let mut groove_ao = 1.0f32;
            if flare_amt > 1e-4 {
                let l1 = (ang * flare_lobes + phase).cos() * 0.5 + 0.5;
                let l2 = (ang * (flare_lobes * 2.0 - 1.0) - phase * 0.65).cos() * 0.5 + 0.5;
                let flute = l1.powf(1.65) * 0.74 + l2 * 0.26;
                r_mult += flare_amt * flare_decay * (0.28 + 0.85 * flute);
                groove_ao -= flare_decay * (1.0 - flute) * 0.14;
            }
            if bark_bump > 1e-4 {
                let twist_a = ang + uv_v * 0.35 + phase;
                // Sharp ridged longitudinal bark fissures: raised sunlit plates + deep narrow grooves
                let r1 = 1.0 - (twist_a * 6.0 + (uv_v * 0.9).sin() * 0.45).sin().abs();
                let r2 = 1.0 - (twist_a * 11.0 - uv_v * 1.1).sin().abs();
                let ridge = r1 * 0.68 + r2 * 0.32 - 0.52;
                r_mult += bark_bump * ridge * 1.35;
                groove_ao += ridge * bark_bump * 0.95;
            }
            let r = (r_base * r_mult).max(0.003);
            let p = pts[i] + dir_rad * r;
            let ao = (ao_t * groove_ao).clamp(0.62, 1.0);
            out.push_vert(p, dir_rad, Vec2::new(frac, uv_v));
            out.colors.push([ao, ao, ao, 1.0]);
        }
    }

    let stride = (s + 1) as u32;
    let base_c = out.push_vert(pts[0], -first_dir, Vec2::new(0.5, v_start));
    out.colors.push([ao_start, ao_start, ao_start, 1.0]);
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
    let tip_p = *pts.last().unwrap();
    let tip_dir = (tip_p - pts[pts.len() - 2]).norm();
    let tip_r = rads.last().copied().unwrap_or(0.01);
    let tip_c = out.push_vert(
        tip_p + tip_dir * (tip_r * 0.25),
        tip_dir,
        Vec2::new(0.5, v_start + accum_len * v_scale),
    );
    out.colors.push([ao_end, ao_end, ao_end, 1.0]);
    let last_ring = base + (pts.len() as u32 - 1) * stride;
    for k in 0..s as u32 {
        out.push_tri(last_ring + k, last_ring + k + 1, tip_c);
    }
}

/// Builds a universal parametric recursive branching skeleton grounded cleanly at `y = 0`,
/// with continuous central leader continuation, blended branch crotches & seamless fluted root flare.
pub fn build_branch_skeleton(params: &TreeParams) -> (Mesh, Vec<BranchTip>) {
    let mut out = Mesh::new();
    let mut tips: Vec<BranchTip> = Vec::new();
    let mut rng = params.seed.wrapping_mul(2654435761) ^ 0x9E37_79B9_7F4A_7C15;

    let h = params.height.clamp(0.8, 30.0);
    let r0 = params.radius.clamp(0.03, h * 0.25);
    let taper = params.taper.clamp(0.35, 0.92);
    let levels = params.levels.clamp(1, 5);
    let splits = params.splits.clamp(2, 6);
    let spread_rad = params.spread_deg.clamp(10.0, 78.0).to_radians();
    let gnarl = params.gnarl.clamp(0.0, 0.85);
    let droop = params.droop.clamp(-0.4, 0.65);
    let base_segs = params.radial_segs.clamp(5, 20) as usize;
    let flare = params.flare.clamp(0.0, 1.5);
    let bark_bump = params.bark_bump.clamp(0.0, 0.25);
    let up_bias = params.up_bias.clamp(-0.5, 1.2);
    let crown_aspect = params.crown_aspect.clamp(0.4, 2.2);
    let v_scale = 1.0 / (r0 * TAU).max(0.35);

    let root_cnt = params.roots.min(10);
    let root_phase = lcg(&mut rng) * TAU;

    // 1. Optional compact buttress surface roots tightly hugging the fluted trunk base (zero spider legs!)
    for rk in 0..root_cnt {
        let ang = root_phase + (rk as f32 / root_cnt.max(1) as f32) * TAU + (lcg(&mut rng) - 0.5) * 0.32;
        let reach = r0 * (1.42 + lcg(&mut rng) * 0.52) * (0.85 + 0.25 * flare);
        let twist = (lcg(&mut rng) - 0.5) * 0.26;
        let a1 = ang + twist * 0.45;
        let a2 = ang + twist;
        let p0 = Vec3::new(ang.cos() * r0 * 0.24, r0 * 1.15, ang.sin() * r0 * 0.24);
        let p1 = Vec3::new(a1.cos() * reach * 0.54, r0 * 0.42, a1.sin() * reach * 0.54);
        let p2 = Vec3::new(a2.cos() * reach * 0.86, r0 * 0.12, a2.sin() * reach * 0.86);
        let p3 = Vec3::new(a2.cos() * reach, -0.04, a2.sin() * reach);
        append_spline_tube(
            &mut out,
            &[p0, p1, p2, p3],
            &[r0 * 0.46, r0 * 0.34, r0 * 0.20, r0 * 0.08],
            7,
            7,
            0.0,
            v_scale,
            0.0,
            0.0,
            0.18,
            bark_bump * 0.75,
            ang,
            0.82,
            0.76,
        );
    }

    // 2. Recursive curved branches: (start, dir, len, radius, depth, v_offset, is_leader)
    let fork_h = if params.trunk_frac > 0.05 {
        h * params.trunk_frac.clamp(0.16, 0.65)
    } else {
        h * (0.34 + (4u32.saturating_sub(levels) as f32) * 0.05).min(0.52)
    };
    // Main trunk sweeps CONTINUOUSLY through the main fork up into the upper crown as ONE uninterrupted
    // monotonic tube — ZERO flat cap, ZERO hourglass neck pinch, ZERO bulge seam at the crotch!
    let full_trunk_len = fork_h * 1.92;
    let mut stack = vec![(Vec3::new(0.0, -0.04, 0.0), Vec3::new(0.0, 1.0, 0.0), full_trunk_len, r0, 0u32, 0.0f32, true)];

    while let Some((start, dir, len, rad, depth, v_off, is_leader)) = stack.pop() {
        let (u_ax, v_ax) = basis_from_dir(dir);
        let g_scale = if depth == 0 { 0.11 } else if is_leader { 0.20 } else { 0.25 };
        let g1 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * g_scale;
        let g2 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * g_scale;
        let g3 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * (g_scale * 1.35);
        let g4 = (lcg(&mut rng) - 0.5) * 2.0 * gnarl * len * (g_scale * 1.35);
        let droop_mult = if depth == 0 || is_leader { 0.0 } else { -droop * len * (0.24 + 0.16 * depth as f32) };

        let p0 = start;
        let p1 = start + dir * (len * 0.26) + u_ax * (g1 * 0.55) + v_ax * (g2 * 0.55);
        let p2 = start + dir * (len * 0.52) + u_ax * g1 + v_ax * g2 + Vec3::new(0.0, droop_mult * 0.22, 0.0);
        let p3 = start + dir * (len * 0.78) + u_ax * g3 + v_ax * g4 + Vec3::new(0.0, droop_mult * 0.58, 0.0);
        let p4_raw = start + dir * len + u_ax * (g3 * 0.92) + v_ax * (g4 * 0.92) + Vec3::new(0.0, droop_mult, 0.0);
        // Soft natural dome-envelope clamp: prevents freak over-extended arms while preserving organic asymmetry
        let min_y = if depth == 0 { 0.15 } else { (h * 0.25).max(0.85) };
        let max_y = h * 1.04;
        let max_horiz = h * 0.55 * crown_aspect;
        let h_dist = (p4_raw.x * p4_raw.x + p4_raw.z * p4_raw.z).sqrt();
        let (ex, ez) = if depth >= 2 && h_dist > max_horiz {
            let k = (max_horiz + (h_dist - max_horiz) * 0.20) / h_dist;
            (p4_raw.x * k, p4_raw.z * k)
        } else {
            (p4_raw.x, p4_raw.z)
        };
        let ey = if p4_raw.y > max_y {
            max_y + (p4_raw.y - max_y) * 0.22
        } else {
            p4_raw.y.max(min_y)
        };
        let p4 = Vec3::new(ex, ey, ez);

        // Monotonic organic radius taper: on trunk (depth 0), sweeps smoothly from r0 -> fork_r -> upper crown limb
        let (r1, r2, r3, r_end) = if depth == 0 {
            (
                (rad * 0.86).max(0.01),
                (rad * 0.70).max(0.01),
                (rad * 0.44).max(0.008),
                (rad * 0.20).max(0.007),
            )
        } else {
            let re = (rad * taper).max(0.007);
            (
                rad * (1.0 - (1.0 - taper) * 0.24),
                rad * (1.0 - (1.0 - taper) * 0.50),
                rad * (1.0 - (1.0 - taper) * 0.76),
                re,
            )
        };
        let segs = base_segs.saturating_sub(depth as usize * 2).max(5);
        let samples = match depth {
            0 => 20,
            1 => 10,
            2 => 7,
            _ => 5,
        };
        let seg_flare = if depth == 0 { flare } else { 0.0 };
        // Modest collar strictly <= parent local radius so forks blend smoothly without ever bulging wider!
        let seg_collar = if depth == 0 { 0.0 } else { 0.14 };
        let seg_bump = if depth <= 1 { bark_bump * (1.0 - 0.28 * depth as f32) } else { bark_bump * 0.30 };
        let ao_s = if depth == 0 { 0.86 } else { (0.82 + depth as f32 * 0.04).min(0.95) };
        let ao_e = (0.88 + depth as f32 * 0.03).min(0.98);
        let ctrl_pts = [p0, p1, p2, p3, p4];
        let ctrl_rads = [rad, r1, r2, r3, r_end];
        append_spline_tube(
            &mut out,
            &ctrl_pts,
            &ctrl_rads,
            samples,
            segs,
            v_off,
            v_scale,
            seg_flare,
            root_cnt.max(7) as f32,
            seg_collar,
            seg_bump,
            root_phase + depth as f32 * 1.1,
            ao_s,
            ao_e,
        );

        let end_dir = (p4 - p3).norm();
        let next_v = v_off + len * v_scale;

        // Universal lower-interior crown vault clearance: keeps primary trunk fork & sweeping lower boughs
        // cleanly visible in 360 deg instead of burying them behind an inner foliage wall!
        let in_bare_fork = |pt: Vec3| -> bool {
            let horiz = (pt.x * pt.x + pt.z * pt.z).sqrt();
            (horiz < fork_h * 0.62 && pt.y < fork_h * 1.72)
                || (horiz < h * 0.38 && pt.y < fork_h * 1.46)
        };

        if depth >= levels {
            if !in_bare_fork(p4) {
                let tip_r = (h * 0.135).max(0.30);
                tips.push(BranchTip { pos: p4, dir: end_dir, radius: tip_r, order: depth, crown_frac: 1.0 });
                let mid_p = p2 * 0.35 + p3 * 0.65;
                if !in_bare_fork(mid_p) {
                    tips.push(BranchTip { pos: mid_p, dir: end_dir, radius: tip_r * 0.90, order: depth, crown_frac: 0.82 });
                }
            }
            continue;
        }
        // Penultimate limbs carry cohesive mid & outer foliage pads
        if depth + 1 == levels && levels >= 2 {
            let sub_r = (h * 0.13).max(0.28);
            if !in_bare_fork(p4) {
                tips.push(BranchTip { pos: p4, dir: end_dir, radius: sub_r, order: depth, crown_frac: 0.72 });
            }
            let mid_sub = p2 * 0.45 + p3 * 0.55;
            if !in_bare_fork(mid_sub) {
                tips.push(BranchTip { pos: mid_sub, dir: end_dir, radius: sub_r * 0.85, order: depth, crown_frac: 0.58 });
            }
        }

        // 1. On continuous trunk (depth 0), sprout 2 ascending secondary co-leaders from upper-mid flank
        // PLUS terminal crown forks at top of continuous trunk — ZERO pinch or seam at main fork!
        if depth == 0 {
            let co_yaw0 = lcg(&mut rng) * TAU;
            for ki in 0..2usize {
                let spawn_t = 0.56 + ki as f32 * 0.12 + lcg(&mut rng) * 0.05;
                let (lstart, local_r) = eval_catmull(&ctrl_pts, &ctrl_rads, spawn_t);
                let l_yaw = co_yaw0 + ki as f32 * std::f32::consts::PI + (lcg(&mut rng) - 0.5) * 0.55;
                let l_pitch = spread_rad * (0.42 + lcg(&mut rng) * 0.22);
                let (bu, bv) = basis_from_dir(end_dir);
                let radial = (bu * l_yaw.cos() + bv * l_yaw.sin()).norm();
                let mut ldir = (end_dir * l_pitch.cos() + radial * l_pitch.sin()).norm();
                ldir = (ldir + Vec3::new(0.0, 0.36 + up_bias * 0.36, 0.0)).norm();
                let llen = fork_h * (0.86 + lcg(&mut rng) * 0.14);
                let lrad = (local_r * 0.66).max(0.008);
                stack.push((lstart, ldir, llen, lrad, 1, v_off + len * spawn_t * v_scale, true));
            }
            // Upper crown terminal branches fanning smoothly out of continuous trunk top (depth 2)
            for ti in 0..3usize {
                let spawn_t = 0.86 + ti as f32 * 0.05;
                let (tstart, local_r) = eval_catmull(&ctrl_pts, &ctrl_rads, spawn_t);
                let tyaw = co_yaw0 + 0.8 + (ti as f32 / 3.0) * TAU + (lcg(&mut rng) - 0.5) * 0.4;
                let tpitch = spread_rad * (0.40 + lcg(&mut rng) * 0.25);
                let (bu, bv) = basis_from_dir(end_dir);
                let radial = (bu * tyaw.cos() + bv * tyaw.sin()).norm();
                let mut tdir = (end_dir * tpitch.cos() + radial * tpitch.sin()).norm();
                tdir = (tdir + Vec3::new(0.0, 0.28 + up_bias * 0.30, 0.0)).norm();
                let tlen = fork_h * (0.64 + lcg(&mut rng) * 0.14);
                let trad = (local_r * 0.68).max(0.007);
                stack.push((tstart, tdir, tlen, trad, 2, next_v, true));
            }
        } else if is_leader && depth == 1 {
            let l_yaw = lcg(&mut rng) * TAU;
            let l_pitch = spread_rad * (0.34 + lcg(&mut rng) * 0.22);
            let (bu, bv) = basis_from_dir(end_dir);
            let radial = (bu * l_yaw.cos() + bv * l_yaw.sin()).norm();
            let mut ldir = (end_dir * l_pitch.cos() + radial * l_pitch.sin()).norm();
            ldir = (ldir + Vec3::new(0.0, 0.26 + up_bias * 0.32, 0.0)).norm();
            let llen = len * (0.68 + lcg(&mut rng) * 0.12);
            let lrad = (r_end * 0.72).max(0.007);
            let lstart = p3 * 0.18 + p4 * 0.82;
            stack.push((lstart, ldir, llen, lrad, depth + 1, next_v, true));
        }

        // 2. Lateral spreading primary/secondary/tertiary boughs sprouting cleanly from continuous trunk flanks
        let n_lat = if depth == 0 {
            splits
        } else if depth == 1 {
            (splits - 1).clamp(2, 4)
        } else {
            let max_c = splits.min(3);
            (max_c - if lcg(&mut rng) > 0.52 && max_c > 2 { 1 } else { 0 }).max(2)
        };
        let yaw_base = lcg(&mut rng) * TAU;
        for ci in 0..n_lat {
            let yaw = yaw_base + (ci as f32 / n_lat as f32) * TAU + (lcg(&mut rng) - 0.5) * 0.32;
            let is_lower_bough = depth == 0 && ci % 2 == 0;
            let pitch_base = if depth == 0 {
                if is_lower_bough {
                    (spread_rad * (1.02 + lcg(&mut rng) * 0.18)).min(1.22)
                } else {
                    spread_rad * (0.68 + lcg(&mut rng) * 0.24)
                }
            } else {
                spread_rad * (0.56 + lcg(&mut rng) * 0.42)
            };
            let (bu, bv) = basis_from_dir(end_dir);
            let radial = (bu * yaw.cos() + bv * yaw.sin()).norm();
            let mut cdir = (end_dir * pitch_base.cos() + radial * pitch_base.sin()).norm();
            cdir = Vec3::new(cdir.x * crown_aspect, cdir.y, cdir.z * crown_aspect).norm();
            // Gentle cohesive lower drape (no isolated bobble diving far below main canopy arm!)
            let is_skirt_shoot = depth == 1 && !is_leader && ci == n_lat - 1;
            let lift = if is_skirt_shoot {
                (-0.04 - droop * 0.18).clamp(-0.18, 0.08)
            } else if is_lower_bough {
                (up_bias * 0.18 - droop * 0.28).clamp(-0.18, 0.30)
            } else {
                (up_bias * (0.46 + 0.26 * depth as f32) - droop * 0.22).clamp(-0.16, 0.78)
            };
            cdir = (cdir + Vec3::new(0.0, lift, 0.0)).norm();

            let spawn_t = if depth == 0 {
                // Sprout sweeping primary boughs smoothly along the trunk fork zone (`0.42..0.64`)
                if is_lower_bough {
                    0.42 + lcg(&mut rng) * 0.09
                } else {
                    0.50 + lcg(&mut rng) * 0.12
                }
            } else {
                0.76 + lcg(&mut rng) * 0.20
            };
            let (spawn_p, local_r) = eval_catmull(&ctrl_pts, &ctrl_rads, spawn_t);
            let base_len = if depth == 0 { fork_h } else { len };
            let len_ratio = if depth == 0 {
                0.86 + lcg(&mut rng) * 0.14
            } else if is_skirt_shoot {
                0.56 + lcg(&mut rng) * 0.12
            } else {
                0.68 + lcg(&mut rng) * 0.14
            };
            let clen = base_len * len_ratio;
            // Strictly <= 0.66 * parent local radius at attachment -> zero fork bulge!
            let child_r = if depth == 0 {
                (local_r * (0.58 + lcg(&mut rng) * 0.08)).max(0.008)
            } else {
                (r_end / (n_lat as f32 + 0.55).powf(0.45)).clamp(0.007, local_r * 0.68)
            };
            let child_v = v_off + len * spawn_t * v_scale;
            stack.push((spawn_p, cdir, clen, child_r, depth + 1, child_v, false));
        }
    }

    (out, tips)
}
