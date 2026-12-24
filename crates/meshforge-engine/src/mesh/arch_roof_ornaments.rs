// Layer-1 Universal Architectural Roof Geometry & Ornament Helpers (0 theme hardcodes)
// Provides swept kawara/barrel tile ribs with circular eave end-caps, mitered fascia/beam strips,
// sculpted multi-tier ridge finials (`onigawara`), carved gable filigree pendants (`gegyo`),
// corner hanging wind-bells (`furin`), and beveled metallic end-caps (`kiguchikanagu`).

use std::f32::consts::{PI, TAU};

use crate::math::{Vec2, Vec3};
use super::Mesh;

#[inline]
pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(super) fn curve_frame(pts: &[Vec3], i: usize) -> (Vec3, Vec3, Vec3) {
    let tan = if i == 0 {
        pts[1] - pts[0]
    } else if i + 1 == pts.len() {
        pts[i] - pts[i - 1]
    } else {
        pts[i + 1] - pts[i - 1]
    }
    .norm();
    let up_ref = if tan.y.abs() > 0.94 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let right = tan.cross(up_ref).norm();
    let up = right.cross(tan).norm();
    (right, up, tan)
}

/// Sweeps a cylindrical or half-cylindrical barrel/kawara tile rib along `pts` with optional
/// circular eave end-cap (`nokimarugawara`) and subtle recessed center boss.
pub(super) fn append_tile_rib(out: &mut Mesh, pts: &[Vec3], rad: f32, half_top: bool, cap_end: bool) {
    if pts.len() < 2 {
        return;
    }
    let segs: usize = if half_top { 7 } else { 8 };
    let base = out.positions.len() as u32;
    let ring_verts = segs + 1;
    let mut dist = 0.0f32;
    for i in 0..pts.len() {
        if i > 0 {
            dist += (pts[i] - pts[i - 1]).len();
        }
        let (right, up, _) = curve_frame(pts, i);
        // Distinct stepped ceramic tile-course overlap along slope length (`kawara` horizontal joints)
        let course = (dist * 5.6).fract();
        let step_swell = 0.84 + 0.25 * course;
        let r_i = rad * step_swell;
        for s in 0..=segs {
            let f = s as f32 / segs as f32;
            let ang = if half_top { -0.22 + f * (PI + 0.44) } else { f * TAU };
            let off = right * (ang.cos() * r_i) + up * (ang.sin() * r_i);
            let n = off.norm();
            out.push_vert(pts[i] + off, n, Vec2::new(f, dist * 1.45));
        }
    }
    let stride = ring_verts as u32;
    for i in 0..(pts.len() - 1) as u32 {
        for s in 0..segs as u32 {
            let a = base + i * stride + s;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            out.push_tri(a, c, b);
            out.push_tri(b, c, d);
        }
    }
    if cap_end {
        let last = pts.len() - 1;
        let (right, up, tan) = curve_frame(pts, last);
        let center = pts[last] + tan * (rad * 0.55) + up * (rad * 0.06);
        let cap_r = rad * 1.32;
        let cap_segs = 12usize;
        // Distinct cylindrical eave tile collar (`nokimarugawara`) protruding cleanly past fascia
        let rim_back = center - tan * (rad * 0.45);
        let rim_front = center + tan * (rad * 0.24);
        let rb = out.positions.len() as u32;
        for s in 0..=cap_segs {
            let ang = (s as f32 / cap_segs as f32) * TAU;
            let dir = right * ang.cos() + up * ang.sin();
            out.push_vert(rim_back + dir * cap_r, dir, Vec2::new(s as f32 / cap_segs as f32, 0.0));
            out.push_vert(rim_front + dir * cap_r, dir, Vec2::new(s as f32 / cap_segs as f32, 1.0));
        }
        for s in 0..cap_segs as u32 {
            let a = rb + s * 2;
            out.push_tri(a, a + 1, a + 2);
            out.push_tri(a + 2, a + 1, a + 3);
        }
        // Front circular face with subtle raised relief center
        let c_idx = out.positions.len() as u32;
        out.push_vert(rim_front + tan * (rad * 0.14), tan, Vec2::new(0.5, 0.5));
        for s in 0..=cap_segs {
            let ang = (s as f32 / cap_segs as f32) * TAU;
            let p = rim_front + right * (ang.cos() * cap_r) + up * (ang.sin() * cap_r);
            out.push_vert(p, tan, Vec2::new(0.5 + 0.5 * ang.cos(), 0.5 + 0.5 * ang.sin()));
        }
        for s in 0..cap_segs as u32 {
            out.push_tri(c_idx, c_idx + 2 + s, c_idx + 1 + s);
        }
    }
}

/// Sweeps a rectangular timber/ridge beam along `pts` with crisp flat face normals and end caps.
pub(super) fn append_beam_strip(out: &mut Mesh, pts: &[Vec3], w: f32, h: f32) {
    if pts.len() < 2 {
        return;
    }
    let hw = w * 0.5;
    let hh = h * 0.5;
    let prof = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    let mut rings: Vec<[Vec3; 4]> = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        let (right, up, _) = curve_frame(pts, i);
        let mut r = [Vec3::ZERO; 4];
        for k in 0..4 {
            r[k] = pts[i] + right * prof[k].0 + up * prof[k].1;
        }
        rings.push(r);
    }
    for i in 0..(rings.len() - 1) {
        for side in 0..4 {
            let next = (side + 1) % 4;
            let p0 = rings[i][side];
            let p1 = rings[i][next];
            let p2 = rings[i + 1][next];
            let p3 = rings[i + 1][side];
            let n = (p3 - p0).cross(p1 - p0).norm();
            let b = out.positions.len() as u32;
            out.push_vert(p0, n, Vec2::new(0.0, i as f32 * 0.25));
            out.push_vert(p1, n, Vec2::new(1.0, i as f32 * 0.25));
            out.push_vert(p2, n, Vec2::new(1.0, (i + 1) as f32 * 0.25));
            out.push_vert(p3, n, Vec2::new(0.0, (i + 1) as f32 * 0.25));
            out.push_tri(b, b + 2, b + 1);
            out.push_tri(b, b + 3, b + 2);
        }
    }
    for &(idx, flip) in &[(0usize, false), (rings.len() - 1, true)] {
        let r = rings[idx];
        let n = (r[1] - r[0]).cross(r[3] - r[0]).norm() * if flip { -1.0 } else { 1.0 };
        let b = out.positions.len() as u32;
        for k in 0..4 {
            out.push_vert(r[k], n, Vec2::new((k & 1) as f32, (k >> 1) as f32));
        }
        if flip {
            out.push_tri(b, b + 2, b + 1);
            out.push_tri(b, b + 3, b + 2);
        } else {
            out.push_tri(b, b + 1, b + 2);
            out.push_tri(b, b + 2, b + 3);
        }
    }
}

/// Appends a parametric surface grid `(nu+1) x (nv+1)` with top tile skin & bottom trim soffit.
pub(super) fn append_quad_shell<F: Fn(f32, f32) -> Vec3>(
    tiles: &mut Mesh,
    trim: &mut Mesh,
    nu: usize,
    nv: usize,
    thick: f32,
    flip_winding: bool,
    eval: F,
) {
    let mut top_pts = Vec::with_capacity((nu + 1) * (nv + 1));
    for iv in 0..=nv {
        let fv = iv as f32 / nv as f32;
        for iu in 0..=nu {
            let fu = iu as f32 / nu as f32;
            top_pts.push(eval(fu, fv));
        }
    }
    let stride = (nu + 1) as u32;
    let tb = tiles.positions.len() as u32;
    for iv in 0..=nv {
        let fv = iv as f32 / nv as f32;
        for iu in 0..=nu {
            let fu = iu as f32 / nu as f32;
            let p = top_pts[iv * (nu + 1) + iu];
            tiles.push_vert(p, Vec3::new(0.0, 1.0, 0.0), Vec2::new(fu * 4.5, fv * 2.8));
        }
    }
    let bb = trim.positions.len() as u32;
    for iv in 0..=nv {
        let fv = iv as f32 / nv as f32;
        for iu in 0..=nu {
            let fu = iu as f32 / nu as f32;
            let p = top_pts[iv * (nu + 1) + iu] - Vec3::new(0.0, thick, 0.0);
            trim.push_vert(p, Vec3::new(0.0, -1.0, 0.0), Vec2::new(fu * 4.5, fv * 2.8));
        }
    }
    for iv in 0..nv as u32 {
        for iu in 0..nu as u32 {
            let a = tb + iv * stride + iu;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            let ba = bb + iv * stride + iu;
            let bb1 = ba + 1;
            let bc = ba + stride;
            let bd = bc + 1;
            if flip_winding {
                tiles.push_tri(a, b, c);
                tiles.push_tri(b, d, c);
                trim.push_tri(ba, bc, bb1);
                trim.push_tri(bb1, bc, bd);
            } else {
                tiles.push_tri(a, c, b);
                tiles.push_tri(b, c, d);
                trim.push_tri(ba, bb1, bc);
                trim.push_tri(bb1, bd, bc);
            }
        }
    }
}

/// Appends a smooth lathe solid of revolution around +Y centered at `base` (profile: `(radius, y)`).
pub(super) fn append_lathe_y(out: &mut Mesh, base: Vec3, prof: &[(f32, f32)], segs: usize) {
    if prof.len() < 2 || segs < 3 {
        return;
    }
    let b = out.positions.len() as u32;
    let ring = (segs + 1) as u32;
    for (pi, &(r, y)) in prof.iter().enumerate() {
        let v = pi as f32 / (prof.len() - 1) as f32;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let ang = u * TAU;
            let n = Vec3::new(ang.cos(), 0.0, ang.sin());
            out.push_vert(base + Vec3::new(n.x * r, y, n.z * r), n, Vec2::new(u, v));
        }
    }
    for pi in 0..(prof.len() - 1) as u32 {
        for s in 0..segs as u32 {
            let a = b + pi * ring + s;
            let c = a + ring;
            out.push_tri(a, a + 1, c);
            out.push_tri(a + 1, c + 1, c);
        }
    }
}

/// Appends an extruded beveled octagonal/diamond boss plate along `normal`.
fn append_bevel_medallion(out: &mut Mesh, pos: Vec3, normal: Vec3, rx: f32, ry: f32, depth: f32, sides: usize) {
    let n = normal.norm();
    let up = if n.y.abs() > 0.92 { Vec3::new(0.0, 0.0, 1.0) } else { Vec3::new(0.0, 1.0, 0.0) };
    let right = up.cross(n).norm();
    let real_up = n.cross(right).norm();
    let mut ring_back = Vec::with_capacity(sides);
    let mut ring_front = Vec::with_capacity(sides);
    let mut ring_bevel = Vec::with_capacity(sides);
    for i in 0..sides {
        let ang = (i as f32 / sides as f32) * TAU + PI / sides as f32;
        let d = right * (ang.cos() * rx) + real_up * (ang.sin() * ry);
        ring_back.push(pos - n * (depth * 0.45) + d);
        ring_front.push(pos + n * (depth * 0.25) + d);
        ring_bevel.push(pos + n * (depth * 0.55) + d * 0.72);
    }
    // Side walls + chamfered front bevel
    for i in 0..sides {
        let j = (i + 1) % sides;
        for &(a, b, c, d) in &[
            (ring_back[i], ring_back[j], ring_front[j], ring_front[i]),
            (ring_front[i], ring_front[j], ring_bevel[j], ring_bevel[i]),
        ] {
            let sn = (b - a).cross(d - a).norm();
            let base = out.positions.len() as u32;
            out.push_vert(a, sn, Vec2::new(0.0, 0.0));
            out.push_vert(b, sn, Vec2::new(1.0, 0.0));
            out.push_vert(c, sn, Vec2::new(1.0, 1.0));
            out.push_vert(d, sn, Vec2::new(0.0, 1.0));
            out.push_tri(base, base + 1, base + 2);
            out.push_tri(base, base + 2, base + 3);
        }
    }
    // Raised front face fan
    let fc = out.positions.len() as u32;
    out.push_vert(pos + n * (depth * 0.65), n, Vec2::new(0.5, 0.5));
    for i in 0..sides {
        out.push_vert(ring_bevel[i], n, Vec2::new(0.5, 0.5));
    }
    for i in 0..sides as u32 {
        let next = (i + 1) % sides as u32;
        out.push_tri(fc, fc + 1 + i, fc + 1 + next);
    }
}

/// Sculpted upturned architectural ridge/corner finial (`onigawara`) + subtle embossed gold crest.
pub(super) fn append_ridge_finial(tiles: &mut Mesh, gold: &mut Mesh, pos: Vec3, dir: Vec3, sz: f32) {
    let fwd = Vec3::new(dir.x, 0.0, dir.z).norm();
    let up = Vec3::new(0.0, 1.0, 0.0);
    let right = fwd.cross(up).norm();
    // Sleek dark ceramic curved ridge shield tapering cleanly upward (no chunky blocks)
    let spine = [
        pos - fwd * (sz * 0.48) + up * (sz * 0.02),
        pos - fwd * (sz * 0.10) + up * (sz * 0.12),
        pos + fwd * (sz * 0.16) + up * (sz * 0.42),
        pos + fwd * (sz * 0.20) + up * (sz * 0.78),
        pos + fwd * (sz * 0.06) + up * (sz * 1.08),
    ];
    append_beam_strip(tiles, &spine, sz * 0.46, sz * 0.30);
    // Thin carved flare saddle & delicate side ear scrolls in dark ceramic
    let saddle = [
        pos - fwd * (sz * 0.36) + up * (sz * 0.05),
        pos + fwd * (sz * 0.12) + up * (sz * 0.15),
    ];
    append_beam_strip(tiles, &saddle, sz * 0.66, sz * 0.18);
    for &s in &[-1.0f32, 1.0f32] {
        let wing = [
            pos + right * (s * sz * 0.22) + up * (sz * 0.14),
            pos + right * (s * sz * 0.32) + fwd * (sz * 0.08) + up * (sz * 0.44),
            pos + right * (s * sz * 0.22) + fwd * (sz * 0.12) + up * (sz * 0.76),
        ];
        append_beam_strip(tiles, &wing, sz * 0.12, sz * 0.12);
    }
    // Subtle embossed antique-gold floral boss on the dark ceramic shield face (sleek, not blobby)
    let crest_c = pos + fwd * (sz * 0.28) + up * (sz * 0.50);
    append_bevel_medallion(gold, crest_c, fwd, sz * 0.16, sz * 0.19, sz * 0.06, 8);
    let tip_c = pos + fwd * (sz * 0.08) + up * (sz * 1.08);
    append_bevel_medallion(gold, tip_c, fwd, sz * 0.10, sz * 0.13, sz * 0.05, 6);
}

/// Ornate chased scalloped trefoil/floral filigree gable pendant (`gegyo`) facing `normal`.
pub(super) fn append_gegyo_pendant(gold: &mut Mesh, pos: Vec3, normal: Vec3, w: f32, h: f32) {
    let n = normal.norm();
    let up = Vec3::new(0.0, 1.0, 0.0);
    let right = up.cross(n).norm();
    let thick = (w * 0.085).clamp(0.022, 0.062);
    // 14-point cusped scalloped ornamental apron silhouette (temple/gothic trefoil arch)
    let pts = [
        pos + up * (h * 0.56),
        pos + right * (w * 0.18) + up * (h * 0.40),
        pos + right * (w * 0.36) + up * (h * 0.24),
        pos + right * (w * 0.52) + up * (h * 0.02),
        pos + right * (w * 0.46) - up * (h * 0.20),
        pos + right * (w * 0.30) - up * (h * 0.30),
        pos + right * (w * 0.15) - up * (h * 0.40),
        pos - up * (h * 0.56),
        pos - right * (w * 0.15) - up * (h * 0.40),
        pos - right * (w * 0.30) - up * (h * 0.30),
        pos - right * (w * 0.46) - up * (h * 0.20),
        pos - right * (w * 0.52) + up * (h * 0.02),
        pos - right * (w * 0.36) + up * (h * 0.24),
        pos - right * (w * 0.18) + up * (h * 0.40),
    ];
    let f_off = n * (thick * 0.5);
    let b_off = -n * (thick * 0.5);
    let sides = pts.len();
    let fc = gold.positions.len() as u32;
    gold.push_vert(pos + f_off + n * (thick * 0.10), n, Vec2::new(0.5, 0.5));
    for &p in &pts {
        gold.push_vert(p + f_off, n, Vec2::new(0.5, 0.5));
    }
    for i in 0..sides as u32 {
        gold.push_tri(fc, fc + 1 + ((i + 1) % sides as u32), fc + 1 + i);
    }
    let bc = gold.positions.len() as u32;
    gold.push_vert(pos + b_off, -n, Vec2::new(0.5, 0.5));
    for &p in &pts {
        gold.push_vert(p + b_off, -n, Vec2::new(0.5, 0.5));
    }
    for i in 0..sides as u32 {
        gold.push_tri(bc, bc + 1 + i, bc + 1 + ((i + 1) % sides as u32));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        let (p0, p1, p2, p3) = (pts[i] + b_off, pts[j] + b_off, pts[j] + f_off, pts[i] + f_off);
        let sn = (p3 - p0).cross(p1 - p0).norm();
        let b = gold.positions.len() as u32;
        gold.push_vert(p0, sn, Vec2::new(0.0, 0.0));
        gold.push_vert(p1, sn, Vec2::new(1.0, 0.0));
        gold.push_vert(p2, sn, Vec2::new(1.0, 1.0));
        gold.push_vert(p3, sn, Vec2::new(0.0, 1.0));
        gold.push_tri(b, b + 2, b + 1);
        gold.push_tri(b, b + 3, b + 2);
    }
    // Raised scalloped perimeter filigree rim + scrolled inner curls + 6-petal carved floral lotus rosette
    let rim_t = (w * 0.048).clamp(0.014, 0.032);
    let mut rim_pts: Vec<Vec3> = pts
        .iter()
        .map(|&p| pos + (p - pos) * 0.86 + n * (thick * 0.60))
        .collect();
    rim_pts.push(rim_pts[0]);
    append_beam_strip(gold, &rim_pts, rim_t, rim_t * 0.85);
    for &s in &[-1.0f32, 1.0f32] {
        let curl = [
            pos + up * (h * 0.24) + n * (thick * 0.64),
            pos + right * (s * w * 0.24) + up * (h * 0.14) + n * (thick * 0.64),
            pos + right * (s * w * 0.34) - up * (h * 0.06) + n * (thick * 0.64),
            pos + right * (s * w * 0.22) - up * (h * 0.18) + n * (thick * 0.64),
        ];
        append_beam_strip(gold, &curl, rim_t * 0.92, rim_t * 0.78);
    }
    // 6-petal carved floral rosette boss + hanging trefoil drop
    let r_pet = w * 0.13;
    for k in 0..6 {
        let a = (k as f32 / 6.0) * TAU;
        let pc = pos + right * (a.cos() * r_pet) + up * (a.sin() * r_pet * 0.92 + h * 0.02) + n * (thick * 0.56);
        append_bevel_medallion(gold, pc, n, w * 0.075, h * 0.085, thick * 0.45, 6);
    }
    append_bevel_medallion(gold, pos + up * (h * 0.02) + n * (thick * 0.72), n, w * 0.09, h * 0.09, thick * 0.42, 8);
    append_bevel_medallion(gold, pos - up * (h * 0.34) + n * (thick * 0.60), n, w * 0.085, h * 0.11, thick * 0.42, 6);
}

/// Segmented overlapping dark ceramic tile verge (`minokō`) eliminating flat gray bargeboard strips.
pub(super) fn append_scalloped_verge(tiles: &mut Mesh, pts: &[Vec3], w: f32, h: f32) {
    if pts.len() < 2 {
        return;
    }
    for i in 0..(pts.len() - 1) {
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let (_, up, _) = curve_frame(pts, i);
        // Overlapping stepped shingle plate rising slightly toward the back of each course
        let seg = [p0 + up * (h * 0.25), p1 - up * (h * 0.06)];
        append_beam_strip(tiles, &seg, w, h * 0.86);
    }
    let cap_pts: Vec<Vec3> = pts
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let (_, up, _) = curve_frame(pts, i);
            p + up * (h * 0.68)
        })
        .collect();
    append_tile_rib(tiles, &cap_pts, (w * 0.40).clamp(0.04, 0.095), true, false);
}

/// Delicate antique-bronze hanging corner temple wind-bell (`futaku`) on fine dark chain with leaf wind-catcher.
pub(super) fn append_corner_bell(gold: &mut Mesh, anchor: Vec3, scale: f32) {
    let s = scale.clamp(0.4, 1.6);
    let bell_prof = [
        (0.005 * s, 0.0),
        (0.005 * s, -0.18 * s),
        (0.016 * s, -0.20 * s),
        (0.032 * s, -0.23 * s),
        (0.034 * s, -0.32 * s),
        (0.048 * s, -0.40 * s),
        (0.056 * s, -0.43 * s),
        (0.040 * s, -0.44 * s),
        (0.008 * s, -0.42 * s),
        (0.008 * s, -0.50 * s),
        (0.022 * s, -0.56 * s),
        (0.014 * s, -0.64 * s),
        (0.003 * s, -0.68 * s),
    ];
    append_lathe_y(gold, anchor, &bell_prof, 12);
}

/// Crisp beveled metallic beam/rafter end-cap (`kiguchikanagu`).
pub(super) fn append_gold_cap(gold: &mut Mesh, pos: Vec3, normal: Vec3, w: f32, h: f32) {
    append_bevel_medallion(gold, pos, normal, w * 0.58, h * 0.58, (w.min(h) * 0.55).clamp(0.02, 0.07), 4);
}
