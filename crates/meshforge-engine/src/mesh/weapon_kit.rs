// Layer-1 Parametric Weapon & Handle Craft Primitives:
// - `blade`: watertight katana/broad/rapier/naginata with sharp shinogi ridge, crisp kissaki tip,
//            optional bo-hi fuller groove, and automatic wavy `hamon` temper-line vertex color mask.
// - `wrap_handle`: tight flat braided/helical/ring wrap (`hineri|spiral|ring`) hugging oval handles.

use std::f32::consts::{PI, TAU};

use crate::math::{Vec2, Vec3};
use super::bevel::compute_weighted_normals;
use super::primitives::parse_points_3d_raw;
use super::shapes::resample_catmull;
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

/// Parametric watertight anime blade (`blade <id> len=0.86 w=0.032 thick=0.006 curve=0.025 profile=katana|broad|rapier|naginata yokote=0.88 fuller=0|1`).
/// Extends along `+Y` from `0` (tang shoulder) to `len` (tip); cutting edge faces `+Z`, spine `-Z`, thickness along `±X`.
pub fn make_blade(params: &[String]) -> Mesh {
    let len = kv_f(params, &["len", "l", "length", "h"], 0.86).clamp(0.08, 6.0);
    let width = kv_f(params, &["w", "width"], 0.032).clamp(0.004, 0.5);
    let thick = kv_f(params, &["thick", "t", "thickness"], 0.006).clamp(0.001, 0.15);
    let curve = kv_f(params, &["curve", "sori", "bend"], 0.025).clamp(-0.6, 0.6);
    let profile = kv_str(params, &["profile", "prof", "style", "type"], "katana").to_ascii_lowercase();
    let yokote = kv_f(params, &["yokote", "tip_u"], 0.88).clamp(0.55, 0.97);
    let fuller = kv_f(params, &["fuller", "bohi", "groove"], 0.0) > 0.5;
    let segs = (kv_f(params, &["seg", "segs", "steps"], 36.0).round() as usize).clamp(12, 96);

    // Build longitudinal u samples guaranteeing an exact ring at `yokote` for a razor-sharp geometric break
    let mut us: Vec<f32> = Vec::with_capacity(segs + 4);
    let body_segs = ((segs as f32 * yokote).round() as usize).max(6);
    let tip_segs = (segs - body_segs).max(4);
    for i in 0..=body_segs {
        us.push(yokote * (i as f32 / body_segs as f32));
    }
    for i in 1..=tip_segs {
        let ku = i as f32 / tip_segs as f32;
        us.push(yokote + (1.0 - yokote) * ku);
    }

    // 8-vertex closed cross-section (CCW around +Y):
    // 0: spine center (-Z)
    // 1: spine-right shoulder (+X, -Z)
    // 2: fuller/mid-back right (+X, -Z_mid)
    // 3: shinogi ridge right (+X, +Z_shinogi)
    // 4: cutting edge ha (0, +Z_edge)
    // 5: shinogi ridge left (-X, +Z_shinogi)
    // 6: fuller/mid-back left (-X, -Z_mid)
    // 7: spine-left shoulder (-X, -Z)
    const RING_N: usize = 8;
    let mut m = Mesh::new();
    let n_rings = us.len();

    for (ri, &u) in us.iter().enumerate() {
        let y = u * len;
        let is_tip = ri + 1 == n_rings;

        // Sori curvature along -Z (katana/naginata bow gracefully toward spine)
        let sori_k = match profile.as_str() {
            "broad" | "greatsword" => curve * 0.15,
            "rapier" => curve * 0.05,
            "naginata" => curve * 1.45,
            _ => curve,
        };
        let z_sori = -sori_k * u.powf(1.85);

        // Width & thickness envelopes by blade archetype
        let (w_here, t_here) = if u <= yokote {
            let bu = (u / yokote).clamp(0.0, 1.0);
            match profile.as_str() {
                "broad" | "greatsword" => {
                    let wt = 1.0 - 0.16 * bu;
                    let tt = 1.0 - 0.25 * bu;
                    (width * wt, thick * tt)
                }
                "rapier" => {
                    let wt = 1.0 - 0.62 * bu.powf(0.85);
                    let tt = 1.0 - 0.55 * bu;
                    (width * wt, thick * tt)
                }
                "naginata" => {
                    // Widens cleanly into sweeping bellied curve near yokote
                    let belly = 1.0 + 0.42 * (bu * PI * 0.85).sin();
                    let tt = 1.0 - 0.22 * bu;
                    (width * belly, thick * tt)
                }
                // Classic katana distal taper (funbari)
                _ => {
                    let wt = 1.0 - 0.24 * bu.powf(1.1);
                    let tt = 1.0 - 0.30 * bu;
                    (width * wt, thick * tt)
                }
            }
        } else {
            let ku = ((u - yokote) / (1.0 - yokote).max(1e-4)).clamp(0.0, 1.0);
            // Smooth curved fukura kissaki convergence to crisp point
            let fukura = (1.0 - ku * ku).max(0.0).sqrt();
            let base_w = match profile.as_str() {
                "broad" | "greatsword" => width * 0.84,
                "rapier" => width * 0.38,
                "naginata" => width * 1.19,
                _ => width * 0.76,
            };
            let base_t = match profile.as_str() {
                "rapier" => thick * 0.45,
                _ => thick * 0.70,
            };
            let tip_floor = if is_tip { 0.0010 } else { 0.0012 };
            ((base_w * fukura).max(tip_floor), (base_t * (1.0 - ku * 0.92)).max(tip_floor * 0.65))
        };

        let ht = t_here * 0.5;
        let hw = w_here * 0.5;
        let groove_fade = if fuller && u > 0.04 && u < yokote * 0.94 {
            let e0 = ((u - 0.04) / 0.04).min(1.0);
            let e1 = ((yokote * 0.94 - u) / 0.05).min(1.0);
            0.52 * e0 * e1
        } else {
            0.0
        };
        let ht_groove = ht * (1.0 - groove_fade);

        // Cross-section local (x, z) coordinates before sori shift
        let ring_xz: [(f32, f32); RING_N] = match profile.as_str() {
            "broad" | "greatsword" => {
                // Symmetric double-edged diamond/hexagonal cross-section
                let z_back = -hw;
                let z_mid = -hw * 0.35;
                let z_fwd = hw * 0.35;
                let z_edge = hw;
                let ridge_x = ht;
                let mid_x = ht * (0.62 - groove_fade * 0.45);
                [
                    (0.0, z_back),
                    (mid_x, z_mid),
                    (ridge_x, 0.0),
                    (mid_x, z_fwd),
                    (0.0, z_edge),
                    (-mid_x, z_fwd),
                    (-ridge_x, 0.0),
                    (-mid_x, z_mid),
                ]
            }
            "rapier" => {
                // Hollow-ground slender diamond profile
                let hollow = ht * 0.42;
                [
                    (0.0, -hw),
                    (hollow, -hw * 0.45),
                    (ht, 0.0),
                    (hollow, hw * 0.45),
                    (0.0, hw),
                    (-hollow, hw * 0.45),
                    (-ht, 0.0),
                    (-hollow, -hw * 0.45),
                ]
            }
            // Katana & Naginata: authentic shinogi-zukuri geometry (peaked iori-mune spine + sharp shinogi ridge + flat ha)
            _ => {
                let z_mune_peak = -hw * 0.96;
                let z_mune_sh = -hw * 0.80;
                let z_bohi = -hw * 0.45;
                let z_shinogi = -hw * 0.08;
                let z_ha = hw;
                let x_mune = ht * 0.72;
                let x_shinogi = ht * 1.05;
                [
                    (0.0, z_mune_peak),
                    (x_mune, z_mune_sh),
                    (ht_groove * 0.88, z_bohi),
                    (x_shinogi, z_shinogi),
                    (0.0, z_ha),
                    (-x_shinogi, z_shinogi),
                    (-ht_groove * 0.88, z_bohi),
                    (-x_mune, z_mune_sh),
                ]
            }
        };

        // Wavy gunome/notare hamon temper-line modulation along blade length
        let hamon_wave = 0.5
            + 0.28 * (u * 26.0 * PI).sin()
            + 0.14 * (u * 54.0 * PI + 0.9).cos()
            + 0.08 * (u * 11.0 * PI).sin();
        let hamon_z_thresh = -hw * 0.08 + hw * (0.38 + 0.24 * hamon_wave);

        for (vi, &(lx, lz)) in ring_xz.iter().enumerate() {
            let p = Vec3::new(lx, y, lz + z_sori);
            let n = Vec3::new(lx, 0.0, lz).norm();
            let v_uv = vi as f32 / RING_N as f32;
            m.push_vert(p, n, Vec2::new(v_uv, u));

            // Automatic `hamon` vertex color mask (frosted silvery temper zone along cutting edge)
            let in_hamon = u > 0.03
                && (vi == 4 || (matches!(vi, 3 | 5) && lz >= hamon_z_thresh * 0.25) || lz >= hamon_z_thresh);
            let col = if vi == 4 && u > 0.02 {
                // Bright razor ha edge + hamon frost
                [0.98, 0.99, 1.0, 1.0]
            } else if in_hamon {
                let blend = ((lz - hamon_z_thresh) / (hw * 0.5).max(1e-4)).clamp(0.25, 1.0);
                [
                    0.76 + 0.21 * blend,
                    0.79 + 0.19 * blend,
                    0.84 + 0.16 * blend,
                    1.0,
                ]
            } else if matches!(vi, 3 | 5) {
                // Crisp shinogi ridge highlight
                [0.86, 0.88, 0.92, 1.0]
            } else {
                // Darker forged ji steel
                [0.68, 0.71, 0.76, 1.0]
            };
            m.colors.push(col);
        }
    }

    // Side quads between rings
    for ri in 0..(n_rings - 1) {
        let r0 = (ri * RING_N) as u32;
        let r1 = ((ri + 1) * RING_N) as u32;
        for vi in 0..RING_N {
            let vn = (vi + 1) % RING_N;
            m.push_quad(r0 + vi as u32, r0 + vn as u32, r1 + vn as u32, r1 + vi as u32);
        }
    }

    // Watertight base cap (y = 0)
    let base_c = m.push_vert(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec2::new(0.5, 0.0));
    m.colors.push([0.68, 0.71, 0.76, 1.0]);
    for vi in 0..RING_N {
        let vn = (vi + 1) % RING_N;
        m.push_tri(base_c, vn as u32, vi as u32);
    }

    // Watertight apex tip cap (kissaki point)
    let last_r = ((n_rings - 1) * RING_N) as u32;
    let tip_z = -match profile.as_str() {
        "broad" | "greatsword" => curve * 0.15,
        "rapier" => curve * 0.05,
        "naginata" => curve * 1.45,
        _ => curve,
    };
    let tip_c = m.push_vert(Vec3::new(0.0, len + 0.0012, tip_z), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5, 1.0));
    m.colors.push([0.98, 0.99, 1.0, 1.0]);
    for vi in 0..RING_N {
        let vn = (vi + 1) % RING_N;
        m.push_tri(tip_c, last_r + vi as u32, last_r + vn as u32);
    }

    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 28.0);
    m
}

/// Sweep a thin closed flat rectangular ribbon along a 3D centerline with explicit outward surface normals.
fn append_flat_ribbon(m: &mut Mesh, pts: &[Vec3], out_nrms: &[Vec3], band_w: f32, thick: f32) {
    let n = pts.len();
    if n < 2 || out_nrms.len() != n {
        return;
    }
    let hw = band_w * 0.5;
    let ht = thick * 0.5;
    let base = m.positions.len() as u32;

    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        let tan = if i == 0 {
            (pts[1] - pts[0]).norm()
        } else if i + 1 == n {
            (pts[n - 1] - pts[n - 2]).norm()
        } else {
            (pts[i + 1] - pts[i - 1]).norm()
        };
        let nrm = out_nrms[i].norm();
        let side = nrm.cross(tan);
        let side = if side.len_sq() > 1e-8 {
            side.norm()
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };

        // 4 corners: outer-left, outer-right, inner-right, inner-left
        let p0 = pts[i] - side * hw + nrm * ht;
        let p1 = pts[i] + side * hw + nrm * ht;
        let p2 = pts[i] + side * hw - nrm * ht;
        let p3 = pts[i] - side * hw - nrm * ht;
        m.push_vert(p0, nrm, Vec2::new(u * 4.0, 0.0));
        m.push_vert(p1, nrm, Vec2::new(u * 4.0, 1.0));
        m.push_vert(p2, -nrm, Vec2::new(u * 4.0, 1.0));
        m.push_vert(p3, -nrm, Vec2::new(u * 4.0, 0.0));
    }

    for i in 0..(n - 1) as u32 {
        let a = base + i * 4;
        let b = a + 4;
        for s in 0..4u32 {
            let sn = (s + 1) % 4;
            m.push_quad(a + s, b + s, b + sn, a + sn);
        }
    }
    // Seal start & end caps
    m.push_quad(base, base + 1, base + 2, base + 3);
    let end = base + ((n - 1) as u32) * 4;
    m.push_quad(end + 3, end + 2, end + 1, end);
}

/// Parametric handle wrap (`wrap_handle`) hugging an oval cross-section `(rx, rz)` along a curve or vertical centerline.
pub fn make_wrap_handle(params: &[String]) -> Mesh {
    let crossings = (kv_f(params, &["crossings", "cross", "turns", "n"], 12.0).round() as usize).clamp(2, 64);
    let style = kv_str(params, &["style", "mode", "type"], "hineri").to_ascii_lowercase();
    let thick = kv_f(params, &["thick", "t", "thickness"], 0.002).clamp(0.0005, 0.04);
    let rx = kv_f(params, &["rx", "rad_x", "r"], 0.013).clamp(0.003, 0.5);
    let rz = kv_f(params, &["rz", "rad_z"], rx * 1.38).clamp(0.003, 0.5);
    let len = kv_f(params, &["len", "l", "h", "height"], 0.26).clamp(0.04, 3.0);
    let y0 = kv_f(params, &["y0", "ymin"], -len * 0.5);

    let curve_spec = params
        .iter()
        .find_map(|p| p.strip_prefix("curve=").or_else(|| p.strip_prefix("along=")))
        .or_else(|| params.first().filter(|p| p.contains('|') || p.contains(';')).map(|s| s.as_str()));

    let center_pts: Vec<Vec3> = if let Some(cs) = curve_spec {
        let raw = parse_points_3d_raw(cs);
        if raw.len() >= 2 {
            resample_catmull(&raw, 6, false)
        } else {
            vec![Vec3::new(0.0, y0, 0.0), Vec3::new(0.0, y0 + len, 0.0)]
        }
    } else {
        vec![Vec3::new(0.0, y0, 0.0), Vec3::new(0.0, y0 + len, 0.0)]
    };

    // Arc-length parameterization along centerline
    let mut cum = vec![0.0f32; center_pts.len()];
    for i in 1..center_pts.len() {
        cum[i] = cum[i - 1] + (center_pts[i] - center_pts[i - 1]).len();
    }
    let total_len = cum.last().copied().unwrap_or(len).max(1e-4);
    let sample_center = |u: f32| -> (Vec3, Vec3, Vec3, Vec3) {
        let d = u.clamp(0.0, 1.0) * total_len;
        let mut idx = 0usize;
        while idx + 2 < center_pts.len() && cum[idx + 1] < d {
            idx += 1;
        }
        let span = (cum[idx + 1] - cum[idx]).max(1e-6);
        let f = ((d - cum[idx]) / span).clamp(0.0, 1.0);
        let pos = center_pts[idx] * (1.0 - f) + center_pts[idx + 1] * f;
        let tan = (center_pts[idx + 1] - center_pts[idx]).norm();
        let ref_x = if tan.x.abs() < 0.9 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let z_ax = ref_x.cross(tan).norm();
        let x_ax = tan.cross(z_ax).norm();
        (pos, tan, x_ax, z_ax)
    };

    let pitch = total_len / crossings as f32;
    let band_w = kv_f(params, &["w", "band_w", "width"], (pitch * 0.46).clamp(0.003, 0.08));
    let mut m = Mesh::new();

    match style.as_str() {
        "ring" | "rings" | "band" | "bands" => {
            let segs = 24usize;
            for c in 0..crossings {
                let u = (c as f32 + 0.5) / crossings as f32;
                let (cp, _, x_ax, z_ax) = sample_center(u);
                let mut pts = Vec::with_capacity(segs + 1);
                let mut nrms = Vec::with_capacity(segs + 1);
                for s in 0..=segs {
                    let th = (s as f32 / segs as f32) * TAU;
                    let (st, ct) = th.sin_cos();
                    let n = (x_ax * (ct / rx) + z_ax * (st / rz)).norm();
                    let p = cp + x_ax * (ct * rx) + z_ax * (st * rz) + n * (thick * 0.55);
                    pts.push(p);
                    nrms.push(n);
                }
                append_flat_ribbon(&mut m, &pts, &nrms, band_w, thick);
            }
        }
        "spiral" | "helix" => {
            let steps = (crossings * 20).clamp(48, 960);
            let mut pts = Vec::with_capacity(steps + 1);
            let mut nrms = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let u = i as f32 / steps as f32;
                let th = u * crossings as f32 * TAU;
                let (st, ct) = th.sin_cos();
                let (cp, _, x_ax, z_ax) = sample_center(u);
                let n = (x_ax * (ct / rx) + z_ax * (st / rz)).norm();
                let p = cp + x_ax * (ct * rx) + z_ax * (st * rz) + n * (thick * 0.55);
                pts.push(p);
                nrms.push(n);
            }
            append_flat_ribbon(&mut m, &pts, &nrms, band_w * 1.15, thick);
        }
        // Default `hineri`: authentic katana tsuka-ito diamond criss-cross braid (2 counter-wound woven ribbons)
        _ => {
            let steps = (crossings * 18).clamp(48, 720);
            for &(dir, phase, lift_sign) in &[(1.0f32, 0.0f32, 1.0f32), (-1.0f32, PI, -1.0f32)] {
                let mut pts = Vec::with_capacity(steps + 1);
                let mut nrms = Vec::with_capacity(steps + 1);
                for i in 0..=steps {
                    let u = i as f32 / steps as f32;
                    let th = dir * u * crossings as f32 * TAU + phase;
                    let (st, ct) = th.sin_cos();
                    let (cp, _, x_ax, z_ax) = sample_center(u);
                    let n = (x_ax * (ct / rx) + z_ax * (st / rz)).norm();
                    // Over-under diamond weave relief on the flat sides (x-faces) so ribbons interlock without Z-fighting
                    let weave = (0.5 + 0.5 * lift_sign * (u * crossings as f32 * TAU).cos()) * thick * 0.55;
                    let p = cp + x_ax * (ct * rx) + z_ax * (st * rz) + n * (thick * 0.52 + weave);
                    pts.push(p);
                    nrms.push(n);
                }
                append_flat_ribbon(&mut m, &pts, &nrms, band_w, thick);
            }
        }
    }

    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 36.0);
    m
}
