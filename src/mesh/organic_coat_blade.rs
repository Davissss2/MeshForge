//! Layer-1 3D Curved Ovate-Almond Leaf, Sleek Grass Ribbon & Botanical Rosette Emitter for `organic_coat`.
//! Emits smooth 6-station rounded ovate-teardrop leaves (or tapering arched grass ribbons for `orient=up`)
//! (`14 verts`, `18 tris/side`) arranged singly or in radiating 3D botanical rosettes (`rosette=1..5`).

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::organic_coat::{CoatOrient, CoatParams};
use super::Mesh;

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[inline]
fn rand01(seed: u32) -> f32 {
    (hash_u32(seed) & 0x00ff_ffff) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn scale4(c: [f32; 4], k: f32) -> [f32; 4] {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0), 1.0]
}

// 14 verts: root(0), ring1(1,2,3), ring2(4,5,6), ring3(7,8,9), ring4(10,11,12), tip(13) -> 18 tris
const BLADE_TRIS: [(u32, u32, u32); 18] = [
    (0, 1, 2), (0, 2, 3),
    (1, 4, 5), (1, 5, 2), (2, 5, 6), (2, 6, 3),
    (4, 7, 8), (4, 8, 5), (5, 8, 9), (5, 9, 6),
    (7, 10, 11), (7, 11, 8), (8, 11, 12), (8, 12, 9),
    (10, 13, 11), (11, 13, 12),
    (0, 1, 2), (0, 2, 3), // unused; sliced to 16 below
];

const BLADE_UVS: [Vec2; 14] = [
    Vec2 { x: 0.5, y: 0.0 },
    Vec2 { x: 0.18, y: 0.14 }, Vec2 { x: 0.5, y: 0.14 }, Vec2 { x: 0.82, y: 0.14 },
    Vec2 { x: 0.02, y: 0.36 }, Vec2 { x: 0.5, y: 0.36 }, Vec2 { x: 0.98, y: 0.36 },
    Vec2 { x: 0.06, y: 0.62 }, Vec2 { x: 0.5, y: 0.62 }, Vec2 { x: 0.94, y: 0.62 },
    Vec2 { x: 0.24, y: 0.84 }, Vec2 { x: 0.5, y: 0.84 }, Vec2 { x: 0.76, y: 0.84 },
    Vec2 { x: 0.5, y: 1.0 },
];

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_folded_blade_rosette(
    out: &mut Mesh,
    pos: Vec3,
    n: Vec3,
    tx: Vec3,
    ty: Vec3,
    ang0: f32,
    h: u32,
    len: f32,
    wid: f32,
    droop_f: f32,
    root_c: [f32; 4],
    mid_c: [f32; 4],
    tip_c: [f32; 4],
    params: &CoatParams,
) {
    let rosette = params.rosette.clamp(1, 5);
    let is_grass = matches!(params.orient, CoatOrient::Up);
    let hub_off = if matches!(params.orient, CoatOrient::Shingle) {
        let proj = if rosette > 1 { 0.02 + 0.22 * rand01(h ^ 0x9191_2323) } else { -0.04 + 0.20 * rand01(h ^ 0x9191_2323) };
        len * proj
    } else {
        0.0
    };
    let hub = pos + n * hub_off;
    let grav = Vec3::new(0.0, -1.0, 0.0) - n * (-n.y);
    let has_grav = grav.len() > 0.12;
    let grav_n = if has_grav { grav.norm() } else { tx };

    for ri in 0..rosette {
        let hr = h.wrapping_add((ri + 1).wrapping_mul(0x9e37_79b1));
        let ang = if rosette == 1 {
            ang0
        } else {
            ang0 + (ri as f32 / rosette as f32) * TAU + (rand01(hr ^ 0x1357_9bdf) - 0.5) * 0.50
        };
        let tang_rand = (tx * ang.cos() + ty * ang.sin()).norm();
        let l_sc = if rosette == 1 { 1.0 } else { 0.80 + 0.32 * rand01(hr ^ 0x2468_1357) };
        let blen = len * l_sc;
        let bwid = wid * (0.88 + 0.24 * rand01(hr ^ 0x8642_7531));

        let fwd = match params.orient {
            CoatOrient::Shingle => {
                // Lower perimeter hangs softly downward into scalloped leaf tips; upper dome fans softly outward
                let lower_k = (0.20 - n.y).clamp(0.0, 1.0);
                let flow_w = if rosette > 1 { 0.28 + 0.56 * lower_k } else { 0.42 + 0.44 * lower_k };
                let flow = if has_grav {
                    (grav_n * flow_w + tang_rand * (1.0 - flow_w)).norm()
                } else {
                    tang_rand
                };
                let up_zone = (n.y * 0.5 + 0.5).clamp(0.0, 1.0);
                let lift_k = 0.12 + 0.20 * up_zone + 0.14 * rand01(hr ^ 0x4242_1111);
                (flow * 0.88 + n * lift_k).norm()
            }
            CoatOrient::Up => {
                // Sleek outward-arching anime grass / reed blades fanning gracefully from ground
                let splay = 0.36 + 0.48 * rand01(hr ^ 0x4242_1111);
                (Vec3::new(0.0, 0.90, 0.0) + tang_rand * splay).norm()
            }
            CoatOrient::Radial => (n * 0.78 + tang_rand * 0.54).norm(),
            CoatOrient::Normal => (n * 0.58 + tang_rand * 0.82).norm(),
        };

        let side0 = {
            let s = fwd.cross(n);
            if s.len_sq() > 1e-5 { s.norm() } else { tx }
        };
        let up0 = side0.cross(fwd).norm();
        let roll = if is_grass {
            (rand01(hr ^ 0x6262_9999) - 0.5) * 0.24
        } else {
            (rand01(hr ^ 0x6262_9999) - 0.5) * 0.44
        };
        let (sr, cr) = roll.sin_cos();
        let side = (side0 * cr + up0 * sr).norm();
        let b_up = (up0 * cr - side0 * sr).norm();

        let p_root = if rosette > 1 && !is_grass {
            let hang_out = if n.y < 0.05 { blen * 0.14 } else { 0.0 };
            hub + tang_rand * (blen * 0.10) + n * (blen * (ri as f32 * 0.032 - 0.03) + hang_out)
        } else {
            hub
        };

        // Sleek almond-ovate bay-leaf profile vs sleek tapering grass ribbon profile
        let hw = bwid * 0.54;
        let (w1, w2, w3, w4) = if is_grass {
            (hw * 0.98, hw * 0.84, hw * 0.56, hw * 0.22)
        } else {
            // Silky rounded almond-ovate broadleaf (narrow basal stem -> rounded mid-belly -> crisp tip!)
            (hw * 0.44, hw * 0.94, hw * 0.88, hw * 0.44)
        };
        let fold_h = params.fold * bwid * if is_grass { 0.20 } else { 0.24 };
        let extra_dr = if !is_grass && n.y < 0.08 { droop_f * 1.48 } else { droop_f };
        let arch = if is_grass { 0.06 } else { 0.10 };
        let st = |t: f32, a: f32, d: f32| -> Vec3 {
            p_root + fwd * (blen * t) + b_up * (blen * a) + Vec3::new(0.0, -extra_dr * blen * d, 0.0)
        };
        let s1 = st(0.14, arch * 0.65, 0.01);
        let s2 = st(0.38, arch * 1.15, 0.06);
        let s3 = st(0.64, arch * 1.02, 0.20);
        let s4 = st(0.84, arch * 0.42, 0.36);
        let p_tip = st(1.00, -0.04, 0.56);

        let pts14 = [
            p_root,
            s1 + side * w1 + b_up * (fold_h * 0.55), s1, s1 - side * w1 + b_up * (fold_h * 0.55),
            s2 + side * w2 + b_up * fold_h,          s2, s2 - side * w2 + b_up * fold_h,
            s3 + side * w3 + b_up * (fold_h * 0.90), s3, s3 - side * w3 + b_up * (fold_h * 0.90),
            s4 + side * w4 + b_up * (fold_h * 0.48), s4, s4 - side * w4 + b_up * (fold_h * 0.48),
            p_tip,
        ];

        // Soft painterly broadleaf normals (gentle central vein modulation, zero origami hardness!)
        let nb = params.nblend;
        let f_nrm = params.fold * 0.38;
        let n_l = ((b_up - side * f_nrm).norm() * (1.0 - nb) + n * nb).norm();
        let n_c = (b_up * (1.0 - nb) + n * nb).norm();
        let n_r = ((b_up + side * f_nrm).norm() * (1.0 - nb) + n * nb).norm();
        let nrms = [n_c, n_l, n_c, n_r, n_l, n_c, n_r, n_l, n_c, n_r, n_l, n_c, n_r, n_c];

        // Crisp inter-leaf stem AO & per-leaf value separation so sunlit yellow-chartreuse leaves pop!
        let lv = 0.86 + 0.28 * rand01(hr ^ 0x55aa_1234);
        let rc = scale4(root_c, 0.64 * lv);
        let m1 = scale4(mid_c, 0.84 * lv);
        let mc = scale4(mid_c, 0.80 * lv);
        let m2 = scale4(mid_c, 0.98 * lv);
        let m3 = scale4(tip_c, 0.98 * lv);
        let tc = scale4(tip_c, 1.06 * lv);
        let cols = [rc, m1, mc, m1, m2, mc, m2, m3, m2, m3, tc, m3, tc, tc];

        let b0 = out.positions.len() as u32;
        for j in 0..14 {
            out.push_vert(pts14[j], nrms[j], BLADE_UVS[j]);
            out.colors.push(cols[j]);
        }
        for &(ia, ib, ic) in &BLADE_TRIS[..16] {
            out.push_tri(b0 + ia, b0 + ib, b0 + ic);
        }
        if params.double_sided {
            let bb = out.positions.len() as u32;
            for j in 0..14 {
                let bn = ((-nrms[j]) * (1.0 - nb) + n * nb).norm();
                out.push_vert(pts14[j], bn, BLADE_UVS[j]);
                out.colors.push(scale4(cols[j], 0.64));
            }
            for &(ia, ib, ic) in &BLADE_TRIS[..16] {
                out.push_tri(bb + ia, bb + ic, bb + ib);
            }
        }
    }
}
