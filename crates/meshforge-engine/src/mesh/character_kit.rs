// Layer-1 Parametric Character, Wing, Garment & Hand Primitives:
// - `wing_kit`: multi-layered feathered/seraphic/demonic wings in 1 line (zero gaps!).
// - `garment` / `sleeve` / `hakama`: solidified pleated anime clothing shells.
// - `hand_l` / `hand_r`: sculpted stylized anime hand with 5 articulated multi-phalanx fingers & poses.

use std::f32::consts::{PI, TAU};

use crate::math::{Vec2, Vec3};
use super::bevel::compute_weighted_normals;
use super::Mesh;

fn kv_f(params: &[String], keys: &[&str], def: f32) -> f32 {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if keys.iter().any(|&w| kl == w) {
                if let Ok(x) = v.parse::<f32>() {
                    return x;
                }
            }
        }
    }
    def
}

fn kv_str<'a>(params: &'a [String], keys: &[&str], def: &'a str) -> &'a str {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if keys.iter().any(|&w| kl == w) {
                return v;
            }
        }
    }
    def
}

/// Append a single watertight sculpted airfoil-cambered feather blade (with central rachis ridge).
fn append_feather(
    m: &mut Mesh,
    root: Vec3,
    dir: Vec3,
    normal_hint: Vec3,
    length: f32,
    width: f32,
    thick: f32,
    droop: f32,
    col_root: [f32; 4],
    col_tip: [f32; 4],
) {
    let fwd = dir.norm();
    let side = fwd.cross(normal_hint);
    let side = if side.len_sq() > 1e-8 { side.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
    let nrm = side.cross(fwd).norm();

    let steps = 7usize;
    let base = m.positions.len() as u32;
    // 6-vertex airfoil ring: left edge, upper-mid-L, rachis ridge, upper-mid-R, right edge, lower belly
    const RN: usize = 6;
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let w_env = (u * PI).sin().max(0.0).powf(0.45) * (1.0 - 0.18 * u) + 0.04 * (1.0 - u);
        let hw = width * 0.5 * w_env.max(0.015);
        let ht = thick * 0.5 * (1.0 - 0.78 * u).max(0.15);
        let camber = hw * 0.12 * (1.0 - u * 0.5);
        let bend = -droop * length * u * u;
        let c = root + fwd * (u * length) + Vec3::new(0.0, bend, 0.0) + nrm * (u * u * length * 0.05);

        let ring = [
            c - side * hw - nrm * camber,
            c - side * (hw * 0.45) + nrm * (ht * 0.7),
            c + nrm * (ht * 1.25),
            c + side * (hw * 0.45) + nrm * (ht * 0.7),
            c + side * hw - nrm * camber,
            c - nrm * (ht * 0.55),
        ];
        let col = [
            col_root[0] + (col_tip[0] - col_root[0]) * u,
            col_root[1] + (col_tip[1] - col_root[1]) * u,
            col_root[2] + (col_tip[2] - col_root[2]) * u,
            1.0,
        ];
        for (j, &p) in ring.iter().enumerate() {
            let vn = if j == 5 { -nrm } else { nrm };
            m.push_vert(p, vn, Vec2::new(j as f32 / RN as f32, u));
            m.colors.push(col);
        }
    }
    for i in 0..steps as u32 {
        let r0 = base + i * RN as u32;
        let r1 = r0 + RN as u32;
        for j in 0..RN as u32 {
            let jn = (j + 1) % RN as u32;
            m.push_quad(r0 + j, r0 + jn, r1 + jn, r1 + j);
        }
    }
    // Root & tip caps
    let rc = m.push_vert(root, -fwd, Vec2::new(0.5, 0.0));
    m.colors.push(col_root);
    for j in 0..RN as u32 {
        let jn = (j + 1) % RN as u32;
        m.push_tri(rc, base + jn, base + j);
    }
    let last_r = base + (steps as u32) * RN as u32;
    let tip_p = root + fwd * (length * 1.01) + Vec3::new(0.0, -droop * length, 0.0);
    let tc = m.push_vert(tip_p, fwd, Vec2::new(0.5, 1.0));
    m.colors.push(col_tip);
    for j in 0..RN as u32 {
        let jn = (j + 1) % RN as u32;
        m.push_tri(tc, last_r + j, last_r + jn);
    }
}

/// Append a smooth tapered structural tube along `pts` with per-point radius `rads`.
fn append_tapered_tube(m: &mut Mesh, pts: &[Vec3], rads: &[f32], rseg: usize, col: [f32; 4]) {
    let n = pts.len();
    if n < 2 || rads.len() != n {
        return;
    }
    let base = m.positions.len() as u32;
    let stride = rseg as u32;
    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        let tan = if i == 0 {
            (pts[1] - pts[0]).norm()
        } else if i + 1 == n {
            (pts[n - 1] - pts[n - 2]).norm()
        } else {
            (pts[i + 1] - pts[i - 1]).norm()
        };
        let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let side = tan.cross(up).norm();
        let bin = side.cross(tan).norm();
        let r = rads[i].max(0.002);
        for j in 0..rseg {
            let th = (j as f32 / rseg as f32) * TAU;
            let (st, ct) = th.sin_cos();
            let dir = (side * ct + bin * st).norm();
            m.push_vert(pts[i] + dir * r, dir, Vec2::new(j as f32 / rseg as f32, u));
            m.colors.push(col);
        }
    }
    for i in 0..(n - 1) as u32 {
        let r0 = base + i * stride;
        let r1 = r0 + stride;
        for j in 0..stride {
            let jn = (j + 1) % stride;
            m.push_quad(r0 + j, r0 + jn, r1 + jn, r1 + j);
        }
    }
    let c0 = m.push_vert(pts[0], (pts[0] - pts[1]).norm(), Vec2::new(0.5, 0.0));
    m.colors.push(col);
    for j in 0..stride {
        let jn = (j + 1) % stride;
        m.push_tri(c0, base + jn, base + j);
    }
    let lr = base + ((n - 1) as u32) * stride;
    let c1 = m.push_vert(pts[n - 1], (pts[n - 1] - pts[n - 2]).norm(), Vec2::new(0.5, 1.0));
    m.colors.push(col);
    for j in 0..stride {
        let jn = (j + 1) % stride;
        m.push_tri(c1, lr + j, lr + jn);
    }
}

/// Multi-layered feathered / seraphic / demonic wing kit:
/// `wing_kit <id> span=2.6 layers=3 feathers=14 arch=0.45 droop=0.25 overlap=0.35 side=l|r|both [style=feathered|seraph|demon]`
pub fn make_wing_kit(params: &[String]) -> Mesh {
    let span = kv_f(params, &["span", "w", "width"], 2.6).clamp(0.4, 16.0);
    let layers = (kv_f(params, &["layers", "tiers", "rows"], 3.0).round() as usize).clamp(1, 6);
    let feathers = (kv_f(params, &["feathers", "count", "n"], 14.0).round() as usize).clamp(4, 36);
    let arch = kv_f(params, &["arch", "lift", "rise"], 0.45).clamp(-0.5, 1.5);
    let droop = kv_f(params, &["droop", "curve", "sag"], 0.25).clamp(-0.4, 1.2);
    let overlap = kv_f(params, &["overlap", "pack"], 0.35).clamp(0.0, 0.85);
    let side_str = kv_str(params, &["side", "s"], "both").to_ascii_lowercase();
    let style = kv_str(params, &["style", "kind", "type"], "feathered").to_ascii_lowercase();

    let half_span = if side_str == "both" { span * 0.5 } else { span };
    let sides: Vec<f32> = match side_str.as_str() {
        "l" | "left" => vec![1.0],
        "r" | "right" => vec![-1.0],
        _ => vec![1.0, -1.0],
    };

    let mut m = Mesh::new();
    for sx in sides {
        // Leading-edge arched wing arm curve (zero root gap!)
        let arm_pts_n = 10usize;
        let mut arm_pts = Vec::with_capacity(arm_pts_n);
        let mut arm_rads = Vec::with_capacity(arm_pts_n);
        for i in 0..arm_pts_n {
            let u = i as f32 / (arm_pts_n - 1) as f32;
            let x = sx * (0.04 + u * half_span);
            let y = (u * PI * 0.78).sin() * arch * half_span - u * u * droop * half_span * 0.45;
            let z = -u * half_span * 0.22 - (u * PI).sin() * half_span * 0.08;
            arm_pts.push(Vec3::new(x, y, z));
            arm_rads.push((0.032 * half_span * (1.0 - 0.78 * u)).max(0.008));
        }
        let sample_arm = |u: f32| -> Vec3 {
            let sc = u.clamp(0.0, 1.0) * (arm_pts_n - 1) as f32;
            let idx = (sc.floor() as usize).min(arm_pts_n - 2);
            let f = sc - idx as f32;
            arm_pts[idx] * (1.0 - f) + arm_pts[idx + 1] * f
        };

        if style == "demon" || style == "bat" {
            // Structural bone arm + finger ribs + webbed membrane panels
            append_tapered_tube(&mut m, &arm_pts, &arm_rads, 8, [0.35, 0.30, 0.36, 1.0]);
            let rib_count = (feathers / 3).clamp(3, 6);
            let wrist = sample_arm(0.52);
            let mut rib_chains: Vec<Vec<Vec3>> = Vec::with_capacity(rib_count + 1);
            // Inner root chain
            rib_chains.push(vec![
                arm_pts[0],
                arm_pts[0] + Vec3::new(sx * 0.04, -half_span * 0.32, -0.04),
                arm_pts[0] + Vec3::new(sx * 0.02, -half_span * 0.62, -0.08),
            ]);
            for ri in 0..rib_count {
                let f = ri as f32 / (rib_count - 1).max(1) as f32;
                let tip_dir = Vec3::new(
                    sx * (0.25 + 0.85 * f),
                    -0.78 + 0.72 * f,
                    -0.18 - 0.15 * (1.0 - f),
                )
                .norm();
                let rlen = half_span * (0.62 + 0.42 * f);
                let p0 = if ri == rib_count - 1 { arm_pts[arm_pts_n - 1] } else { wrist };
                let p1 = p0 + tip_dir * (rlen * 0.52) + Vec3::new(0.0, arch * 0.14, 0.03);
                let p2 = p0 + tip_dir * rlen + Vec3::new(0.0, -droop * rlen * 0.25, -0.04);
                let rib = vec![p0, p1, p2];
                append_tapered_tube(&mut m, &rib, &[0.022 * half_span, 0.012 * half_span, 0.005 * half_span], 6, [0.35, 0.30, 0.36, 1.0]);
                rib_chains.push(rib);
            }
            // Scalloped thickened membrane panels between adjacent ribs
            let m_thick = 0.008 * half_span;
            for ci in 0..(rib_chains.len() - 1) {
                let a = &rib_chains[ci];
                let b = &rib_chains[ci + 1];
                let segs_u = 6usize;
                let segs_v = 5usize;
                let grid_n = (segs_u + 1) * (segs_v + 1);
                let base_f = m.positions.len() as u32;
                let mut front_pts = Vec::with_capacity(grid_n);
                for iv in 0..=segs_v {
                    let v = iv as f32 / segs_v as f32;
                    let pa = a[0] * (1.0 - v) * (1.0 - v) + a[1] * 2.0 * (1.0 - v) * v + a[2] * v * v;
                    let pb = b[0] * (1.0 - v) * (1.0 - v) + b[1] * 2.0 * (1.0 - v) * v + b[2] * v * v;
                    for iu in 0..=segs_u {
                        let u = iu as f32 / segs_u as f32;
                        let scallop = (u * PI).sin() * v * v * half_span * 0.14;
                        let billow = (u * PI).sin() * (v * PI).sin() * half_span * 0.05;
                        let p = pa * (1.0 - u) + pb * u + Vec3::new(0.0, scallop, billow);
                        front_pts.push(p);
                        m.push_vert(p + Vec3::new(0.0, 0.0, m_thick), Vec3::new(0.0, 0.0, 1.0), Vec2::new(u, v));
                        m.colors.push([0.55 + 0.15 * v, 0.28, 0.34, 1.0]);
                    }
                }
                let base_b = m.positions.len() as u32;
                for (k, &p) in front_pts.iter().enumerate() {
                    let u = (k % (segs_u + 1)) as f32 / segs_u as f32;
                    let v = (k / (segs_u + 1)) as f32 / segs_v as f32;
                    m.push_vert(p - Vec3::new(0.0, 0.0, m_thick), Vec3::new(0.0, 0.0, -1.0), Vec2::new(u, v));
                    m.colors.push([0.45, 0.22, 0.28, 1.0]);
                }
                let strd = (segs_u + 1) as u32;
                for iv in 0..segs_v as u32 {
                    for iu in 0..segs_u as u32 {
                        let q = iv * strd + iu;
                        m.push_quad(base_f + q, base_f + q + 1, base_f + q + strd + 1, base_f + q + strd);
                        m.push_quad(base_b + q, base_b + q + strd, base_b + q + strd + 1, base_b + q + 1);
                    }
                }
            }
        } else {
            // Feathered / Seraphic multi-layered wing
            let seraph_boost = if style == "seraph" || style == "angel" { 1.25 } else { 1.0 };
            append_tapered_tube(&mut m, &arm_pts, &arm_rads, 8, [0.92, 0.94, 0.98, 1.0]);

            for li in 0..layers {
                let lf = li as f32 / (layers - 1).max(1) as f32; // 0 = primaries (longest/back), 1 = upper coverts (front)
                let tier_n = (feathers as f32 * (1.0 - 0.18 * lf)).round().max(4.0) as usize;
                let z_off = lf * 0.038 * half_span;
                let y_off = lf * 0.025 * half_span;
                let len_scale = (1.0 - 0.48 * lf) * seraph_boost;
                let spacing = half_span / tier_n as f32;
                let base_fw = spacing * (1.15 + overlap * 1.1);

                for fi in 0..tier_n {
                    let u = (fi as f32 + 0.35) / tier_n as f32;
                    let root = sample_arm(u * (0.98 - 0.08 * lf)) + Vec3::new(0.0, y_off, z_off);
                    // Fan angle sweeps smoothly from downward secondary feathers to outstretched primary wingtips
                    let fan_x = sx * (0.16 + 0.92 * u.powf(0.85));
                    let fan_y = -0.92 + 1.08 * u.powf(1.15) + arch * 0.25 * u;
                    let fan_z = -0.16 - 0.14 * u;
                    let fdir = Vec3::new(fan_x, fan_y, fan_z).norm();

                    let f_len = half_span * (0.42 + 0.44 * (u * PI * 0.72).sin() + 0.14 * u) * len_scale;
                    let f_w = base_fw * (0.85 + 0.25 * (1.0 - u));
                    let f_t = (0.012 * half_span * (1.0 - 0.35 * lf)).max(0.004);
                    let col_r = [0.88 + 0.08 * lf, 0.90 + 0.07 * lf, 0.95 + 0.04 * lf, 1.0];
                    let col_t = [0.99, 0.99, 1.0, 1.0];
                    append_feather(
                        &mut m,
                        root,
                        fdir,
                        Vec3::new(0.0, 0.0, 1.0),
                        f_len,
                        f_w,
                        f_t,
                        droop * (0.65 + 0.5 * (1.0 - lf)),
                        col_r,
                        col_t,
                    );
                }
            }
        }
    }

    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 42.0);
    m
}

/// Build a solidified closed tubular/open-front garment shell from parameterized cross-section rings.
fn build_solidified_cloth_shell(
    rows: usize,
    cols: usize,
    closed_u: bool,
    thick: f32,
    sample_pt: &dyn Fn(f32, f32) -> (Vec3, Vec3),
) -> Mesh {
    let mut m = Mesh::new();
    let u_verts = if closed_u { cols } else { cols + 1 };
    let v_verts = rows + 1;
    let ht = thick.max(0.002) * 0.5;

    let mut outer_idx = vec![0u32; v_verts * u_verts];
    let mut inner_idx = vec![0u32; v_verts * u_verts];
    for iv in 0..v_verts {
        let v = iv as f32 / rows as f32;
        for iu in 0..u_verts {
            let u = iu as f32 / cols as f32;
            let (p, n) = sample_pt(u, v);
            let n = n.norm();
            outer_idx[iv * u_verts + iu] = m.push_vert(p + n * ht, n, Vec2::new(u, v));
            inner_idx[iv * u_verts + iu] = m.push_vert(p - n * ht, -n, Vec2::new(u, v));
        }
    }
    let u_quads = cols;
    for iv in 0..rows {
        for iu in 0..u_quads {
            let iun = if closed_u { (iu + 1) % u_verts } else { iu + 1 };
            let o00 = outer_idx[iv * u_verts + iu];
            let o10 = outer_idx[iv * u_verts + iun];
            let o11 = outer_idx[(iv + 1) * u_verts + iun];
            let o01 = outer_idx[(iv + 1) * u_verts + iu];
            m.push_quad(o00, o10, o11, o01);

            let i00 = inner_idx[iv * u_verts + iu];
            let i10 = inner_idx[iv * u_verts + iun];
            let i11 = inner_idx[(iv + 1) * u_verts + iun];
            let i01 = inner_idx[(iv + 1) * u_verts + iu];
            m.push_quad(i00, i01, i11, i10);
        }
    }
    // Top & bottom hem rims
    for iu in 0..u_quads {
        let iun = if closed_u { (iu + 1) % u_verts } else { iu + 1 };
        m.push_quad(outer_idx[iu], inner_idx[iu], inner_idx[iun], outer_idx[iun]);
        let bot = rows * u_verts;
        m.push_quad(outer_idx[bot + iu], outer_idx[bot + iun], inner_idx[bot + iun], inner_idx[bot + iu]);
    }
    // Open-front lapel seams
    if !closed_u {
        for iv in 0..rows {
            let a = iv * u_verts;
            let b = (iv + 1) * u_verts;
            m.push_quad(outer_idx[a], outer_idx[b], inner_idx[b], inner_idx[a]);
            let ra = iv * u_verts + (u_verts - 1);
            let rb = (iv + 1) * u_verts + (u_verts - 1);
            m.push_quad(outer_idx[ra], inner_idx[ra], inner_idx[rb], outer_idx[rb]);
        }
    }
    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 48.0);
    m
}

/// Parametric anime clothing generator: `garment`, `sleeve`, and `hakama`.
pub fn make_garment(kind: &str, params: &[String]) -> Mesh {
    match kind.to_ascii_lowercase().as_str() {
        "sleeve" => {
            let len = kv_f(params, &["len", "l"], 0.52).clamp(0.12, 2.0);
            let r_top = kv_f(params, &["r_top", "rt", "r"], 0.085).clamp(0.02, 0.5);
            let r_cuff = kv_f(params, &["r_cuff", "rc", "cuff"], 0.14).clamp(0.02, 0.8);
            let drop = kv_f(params, &["drop", "pouch", "drape"], 0.22).clamp(0.0, 1.2);
            let pleats = kv_f(params, &["pleats", "folds"], 6.0).clamp(0.0, 24.0);
            let thick = kv_f(params, &["thick", "t"], 0.005).clamp(0.002, 0.04);
            let style = kv_str(params, &["style", "kind"], "kimono").to_ascii_lowercase();
            let sx = if kv_str(params, &["side", "s"], "l").eq_ignore_ascii_case("r") { -1.0 } else { 1.0 };

            build_solidified_cloth_shell(14, 24, true, thick, &|u, v| {
                let th = u * TAU;
                let (st, ct) = th.sin_cos();
                let x = sx * v * len;
                let r_here = match style.as_str() {
                    "puffed" => r_top + (r_cuff - r_top) * v + r_top * 0.45 * (v * PI).sin(),
                    "bell" => r_top + (r_cuff - r_top) * v * v,
                    "fitted" => r_top * (1.0 - 0.25 * v),
                    _ => r_top + (r_cuff - r_top) * v.powf(0.7),
                };
                let fold = if pleats > 0.5 {
                    (th * pleats).sin() * 0.012 * v * (r_here / 0.12)
                } else {
                    0.0
                };
                // Classic kimono sode hanging pouch along -Y when st < 0
                let pouch_y = if style == "kimono" || style == "haori" {
                    let down_w = (-st).max(0.0).powf(1.3);
                    -drop * down_w * (0.25 + 0.75 * v.powf(0.65))
                } else {
                    0.0
                };
                let ry = r_here + fold;
                let rz = r_here * (if style == "kimono" { 0.72 } else { 1.0 }) + fold * 0.7;
                let p = Vec3::new(x, st * ry + pouch_y, ct * rz);
                let n = Vec3::new(0.0, st, ct).norm();
                (p, n)
            })
        }
        "hakama" => {
            let len = kv_f(params, &["len", "l", "h"], 0.92).clamp(0.3, 2.2);
            let waist = kv_f(params, &["waist", "w", "r"], 0.20).clamp(0.08, 0.8);
            let leg_w = kv_f(params, &["leg_w", "leg", "hem"], 0.22).clamp(0.06, 0.8);
            let pleats = kv_f(params, &["pleats", "folds"], 5.0).clamp(2.0, 16.0);
            let flare = kv_f(params, &["flare", "spread"], 0.14).clamp(0.0, 0.6);
            let belt = kv_f(params, &["belt", "obi"], 1.0) > 0.5;
            let thick = kv_f(params, &["thick", "t"], 0.006).clamp(0.002, 0.04);

            let mut m = Mesh::new();
            // Obi waistband
            if belt {
                let obi_h = (len * 0.12).clamp(0.06, 0.16);
                let obi = build_solidified_cloth_shell(4, 28, true, thick * 1.4, &|u, v| {
                    let th = u * TAU;
                    let (st, ct) = th.sin_cos();
                    let rx = waist * 1.06;
                    let rz = waist * 0.78;
                    let y = -v * obi_h;
                    (Vec3::new(ct * rx, y, st * rz), Vec3::new(ct / rx, 0.0, st / rz))
                });
                m.merge(&obi);
            }
            // Bifurcated left & right wide pleated hakama legs
            let leg_top_y = if belt { -(len * 0.09).clamp(0.04, 0.12) } else { 0.0 };
            let leg_len = (len + leg_top_y).max(0.2);
            for &sx in &[-1.0f32, 1.0] {
                let leg = build_solidified_cloth_shell(14, 28, true, thick, &|u, v| {
                    let th = u * TAU;
                    let (st, ct) = th.sin_cos();
                    let y = leg_top_y - v * leg_len;
                    let cx = sx * (waist * 0.44 + v * flare * 0.65);
                    let rx = waist * 0.56 + (leg_w - waist * 0.56) * v + flare * 0.45 * v;
                    let rz = waist * 0.72 + (leg_w * 0.85 - waist * 0.72) * v + flare * 0.3 * v;
                    // Crisp architectural box-pleats along front & back panels
                    let pleat_amp = 0.018 * (0.35 + 0.65 * v);
                    let pleat = (ct * pleats * PI).cos() * st.abs() * pleat_amp;
                    let px = cx + ct * rx;
                    let pz = st * (rz + pleat);
                    (Vec3::new(px, y, pz), Vec3::new(ct / rx, 0.0, st / rz))
                });
                m.merge(&leg);
            }
            m
        }
        // Universal `garment` (haori | kimono | coat | tunic | cloak | robe | skirt)
        _ => {
            let style = kv_str(params, &["kind", "style", "type"], "haori").to_ascii_lowercase();
            let len = kv_f(params, &["len", "l", "h"], 0.75).clamp(0.15, 2.5);
            let waist = kv_f(params, &["waist", "top", "r_top", "w"], 0.21).clamp(0.06, 1.2);
            let hem = kv_f(params, &["hem", "bot", "r_bot"], 0.34).clamp(0.08, 2.0);
            let depth_ratio = kv_f(params, &["depth_ratio"], 0.74).clamp(0.4, 1.4);
            let pleats = kv_f(params, &["pleats", "folds"], 8.0).clamp(0.0, 28.0);
            let pleat_d = kv_f(params, &["pleat_depth", "fold_depth"], 0.016).clamp(0.0, 0.12);
            let default_open = matches!(style.as_str(), "haori" | "coat" | "cloak" | "jacket");
            let open = kv_f(params, &["open", "front_open"], if default_open { 1.0 } else { 0.0 }) > 0.5;
            let collar = kv_f(params, &["collar"], if matches!(style.as_str(), "haori" | "coat" | "kimono") { 1.0 } else { 0.0 }) > 0.5;
            let thick = kv_f(params, &["thick", "t"], 0.006).clamp(0.002, 0.04);

            // Open front leaves a crisp vertical lapel opening facing +Z (theta = PI/2)
            let gap_half = if open { 0.34f32 } else { 0.0 };
            let mut m = build_solidified_cloth_shell(16, 32, !open, thick, &|u, v| {
                let th = if open {
                    (PI * 0.5 + gap_half) + u * (TAU - 2.0 * gap_half)
                } else {
                    u * TAU
                };
                let (st, ct) = th.sin_cos();
                let r_lin = waist + (hem - waist) * v.powf(1.15);
                let fold = if pleats > 0.5 {
                    (th * pleats).sin() * pleat_d * v * v
                } else {
                    0.0
                };
                let rx = r_lin + fold;
                let rz = r_lin * depth_ratio + fold;
                let y = -v * len;
                (Vec3::new(ct * rx, y, st * rz), Vec3::new(ct / rx, 0.0, st / rz))
            });

            if collar {
                let col_h = (len * 0.11).clamp(0.04, 0.12);
                let col_mesh = build_solidified_cloth_shell(4, 24, !open, thick * 1.5, &|u, v| {
                    let th = if open {
                        (PI * 0.5 + gap_half * 0.75) + u * (TAU - 1.5 * gap_half)
                    } else {
                        u * TAU
                    };
                    let (st, ct) = th.sin_cos();
                    let rx = waist * (0.78 + 0.12 * v);
                    let rz = waist * depth_ratio * (0.78 + 0.12 * v);
                    let y = col_h * (1.0 - v);
                    (Vec3::new(ct * rx, y, st * rz), Vec3::new(ct / rx, 0.15, st / rz))
                });
                m.merge(&col_mesh);
            }
            m
        }
    }
}

/// Append a smooth articulated finger chain (2-3 phalanges) with rounded knuckle joints and rounded tip.
fn append_finger(
    m: &mut Mesh,
    base: Vec3,
    dir: Vec3,
    curl_axis: Vec3,
    seg_lens: &[f32],
    curl_degs: &[f32],
    r_base: f32,
) {
    let mut cur_p = base;
    let mut cur_d = dir.norm();
    let ax = curl_axis.norm();
    let mut pts = vec![cur_p];
    let mut rads = vec![r_base];

    let total_segs = seg_lens.len();
    for i in 0..total_segs {
        let ang = curl_degs[i].to_radians();
        let (sa, ca) = ang.sin_cos();
        // Rodrigues rotation around curl_axis
        cur_d = (cur_d * ca + ax.cross(cur_d) * sa + ax * (ax.dot(cur_d) * (1.0 - ca))).norm();
        let mid_p = cur_p + cur_d * (seg_lens[i] * 0.5);
        let end_p = cur_p + cur_d * seg_lens[i];
        let u_mid = (i as f32 + 0.5) / total_segs as f32;
        let u_end = (i as f32 + 1.0) / total_segs as f32;
        pts.push(mid_p);
        rads.push(r_base * (1.0 - 0.42 * u_mid));
        pts.push(end_p);
        rads.push(r_base * (1.0 - 0.48 * u_end));
        cur_p = end_p;
    }
    // Rounded fingertip taper
    pts.push(cur_p + cur_d * (r_base * 0.38));
    rads.push(r_base * 0.24);
    append_tapered_tube(m, &pts, &rads, 8, [1.0, 0.96, 0.94, 1.0]);
}

/// Stylized anime hand with sculpted palm and 5 articulated fingers (`hand_l` / `hand_r`).
/// Wrist sits at origin; fingers extend along `+Y`, palm faces `-Z`, thumb points toward `+X` (left) or `-X` (right).
pub fn make_stylized_hand(default_side: &str, params: &[String]) -> Mesh {
    let size = kv_f(params, &["size", "len", "s", "scale"], 0.18).clamp(0.04, 1.5);
    let pose = kv_str(params, &["pose", "p", "style"], "relax").to_ascii_lowercase();
    let side_s = kv_str(params, &["side"], default_side).to_ascii_lowercase();
    let sx = if side_s == "r" || side_s == "right" { -1.0f32 } else { 1.0f32 };
    let curl_ov = params
        .iter()
        .find_map(|p| p.strip_prefix("curl=").and_then(|v| v.parse::<f32>().ok()));

    let mut m = Mesh::new();

    // Sculpted palm (6-ring organic tapered metacarpal block from wrist y=0 to knuckles y=0.52*size)
    let palm_l = size * 0.50;
    let palm_w = size * 0.44;
    let palm_t = size * 0.15;
    let rings = 6usize;
    let rseg = 12usize;
    let base = m.positions.len() as u32;
    for ir in 0..=rings {
        let v = ir as f32 / rings as f32;
        let y = v * palm_l;
        // Narrow wrist -> fuller palm -> slightly arched knuckle ridge
        let w_k = 0.68 + 0.36 * (v * PI * 0.62).sin();
        let t_k = 0.82 + 0.25 * (v * PI).sin() - 0.18 * v;
        let rx = palm_w * 0.5 * w_k;
        let rz = palm_t * 0.5 * t_k;
        for j in 0..rseg {
            let th = (j as f32 / rseg as f32) * TAU;
            let (st, ct) = th.sin_cos();
            // Superellipse squircle palm cross-section (crisp outer edges, smooth dorsal/palmar faces)
            let sq_x = ct.signum() * ct.abs().powf(0.75) * rx;
            let sq_z = st.signum() * st.abs().powf(0.75) * rz;
            let n = Vec3::new(ct / rx.max(1e-4), 0.0, st / rz.max(1e-4)).norm();
            m.push_vert(Vec3::new(sq_x, y, sq_z), n, Vec2::new(j as f32 / rseg as f32, v));
            m.colors.push([1.0, 0.96, 0.94, 1.0]);
        }
    }
    let strd = rseg as u32;
    for ir in 0..rings as u32 {
        let r0 = base + ir * strd;
        let r1 = r0 + strd;
        for j in 0..strd {
            let jn = (j + 1) % strd;
            m.push_quad(r0 + j, r0 + jn, r1 + jn, r1 + j);
        }
    }
    // Wrist cap & knuckle cap
    let wc = m.push_vert(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec2::new(0.5, 0.0));
    m.colors.push([1.0, 0.96, 0.94, 1.0]);
    for j in 0..strd {
        let jn = (j + 1) % strd;
        m.push_tri(wc, base + jn, base + j);
    }
    let kr = base + (rings as u32) * strd;
    let kc = m.push_vert(Vec3::new(0.0, palm_l, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5, 1.0));
    m.colors.push([1.0, 0.96, 0.94, 1.0]);
    for j in 0..strd {
        let jn = (j + 1) % strd;
        m.push_tri(kc, kr + j, kr + jn);
    }

    // Pose curl tables: [index, middle, ring, pinky] x 3 phalanges (degrees curling toward palm -Z)
    let (finger_curls, spread_k, thumb_curls): ([[f32; 3]; 4], f32, [f32; 2]) = match pose.as_str() {
        "open" | "flat" => ([[4.0, 3.0, 2.0]; 4], 0.08, [8.0, 6.0]),
        "spread" | "splay" => ([[5.0, 4.0, 2.0]; 4], 0.26, [5.0, 4.0]),
        "fist" => ([[78.0, 82.0, 58.0]; 4], 0.02, [42.0, 52.0]),
        "grip" | "hold" | "sword" => (
            [[54.0, 58.0, 38.0], [58.0, 62.0, 40.0], [62.0, 64.0, 42.0], [66.0, 66.0, 42.0]],
            0.04,
            [34.0, 36.0],
        ),
        "point" => (
            [[4.0, 3.0, 2.0], [74.0, 78.0, 52.0], [76.0, 80.0, 54.0], [78.0, 82.0, 54.0]],
            0.05,
            [36.0, 38.0],
        ),
        // Default `relax`: graceful natural anime curl
        _ => (
            [[16.0, 18.0, 12.0], [22.0, 24.0, 15.0], [28.0, 30.0, 18.0], [34.0, 34.0, 20.0]],
            0.08,
            [18.0, 16.0],
        ),
    };

    // 4 fingers (index -> pinky across X)
    let f_specs: [(f32, f32, f32); 4] = [
        (0.34, 0.44, 0.048),  // index
        (0.11, 0.49, 0.050),  // middle
        (-0.12, 0.45, 0.047), // ring
        (-0.34, 0.36, 0.040), // pinky
    ];
    let curl_axis = Vec3::new(-1.0, 0.0, 0.0); // positive angle curls +Y toward -Z (palmar flexion)
    for (fi, &(x_frac, len_frac, r_frac)) in f_specs.iter().enumerate() {
        let kx = sx * palm_w * x_frac;
        let ky = palm_l * (0.94 + 0.05 * (1.0 - x_frac.abs()));
        let flen = size * len_frac;
        let segs = [flen * 0.44, flen * 0.32, flen * 0.24];
        let mut curls = finger_curls[fi];
        if let Some(c) = curl_ov {
            let k = c.clamp(0.0, 1.0);
            curls = [78.0 * k, 82.0 * k, 58.0 * k];
        }
        let splay = sx * (x_frac * spread_k * 2.2);
        let fdir = Vec3::new(splay, 1.0, -0.04).norm();
        append_finger(&mut m, Vec3::new(kx, ky, 0.0), fdir, curl_axis, &segs, &curls, size * r_frac);
    }

    // Articulated 2-phalanx thumb emerging from lateral metacarpal base
    let t_base = Vec3::new(sx * palm_w * 0.46, palm_l * 0.34, -palm_t * 0.25);
    let t_dir = Vec3::new(sx * 0.62, 0.68, -0.38).norm();
    let t_axis = Vec3::new(0.0, sx * 0.72, 0.68).norm();
    let t_len = size * 0.35;
    let t_curls = if let Some(c) = curl_ov {
        [45.0 * c.clamp(0.0, 1.0), 50.0 * c.clamp(0.0, 1.0)]
    } else {
        thumb_curls
    };
    append_finger(
        &mut m,
        t_base,
        t_dir,
        t_axis,
        &[t_len * 0.56, t_len * 0.44],
        &t_curls,
        size * 0.056,
    );

    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 44.0);
    m
}
