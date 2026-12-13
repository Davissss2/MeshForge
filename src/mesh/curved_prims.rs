// Universal Parametric Curved Shell (`plate`) & Draped/Pleated Cloth (`drape`) Primitives.
// Clean-room MIT, zero-dep, watertight solidified meshes with optional matching perimeter trim (`rim_only=1`).

use std::f32::consts::PI;

use crate::math::{Vec2, Vec3};
use super::bevel::compute_weighted_normals;
use super::Mesh;

fn parse_kv_f32(params: &[String], keys: &[&str], default: f32) -> f32 {
    for tok in params {
        if let Some((k, v)) = tok.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if keys.iter().any(|&want| kl == want) {
                if let Ok(val) = v.parse::<f32>() {
                    return val;
                }
            }
        }
    }
    default
}

fn parse_kv_bool(params: &[String], keys: &[&str], default: bool) -> bool {
    for tok in params {
        if let Some((k, v)) = tok.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if keys.iter().any(|&want| kl == want) {
                return v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes");
            }
        }
    }
    default
}

/// Evaluate a double-curved parametric surface point `(u in [-1,1], v in [-1,1])` + outward unit normal.
/// - `w`, `h`: nominal arc width (X) and height (Y)
/// - `wt`, `wb`: width multipliers at top (`v=+1`) and bottom (`v=-1`)
/// - `curve_x_rad`: horizontal wrap angle around Y (curving toward `-Z` at edges)
/// - `curve_y_rad`: vertical dome/camber angle around X (curving toward `-Z` at top/bottom; negative = outward flare)
/// - `ridge`: central vertical spine ridge depth along `+Z` (peaks smoothly at `u=0`)
/// - `point`: downward V-point extension at bottom center (`v=-1, u=0`)
/// - `pleats`, `fold_amp`: optional cloth wave folds across `u`
#[allow(clippy::too_many_arguments)]
fn eval_curved_surface(
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    wt: f32,
    wb: f32,
    curve_x_rad: f32,
    curve_y_rad: f32,
    ridge: f32,
    point: f32,
    pleats: f32,
    fold_amp: f32,
) -> Vec3 {
    let tv = (v * 0.5 + 0.5).clamp(0.0, 1.0); // 0 at bottom, 1 at top
    let width_scale = wb + (wt - wb) * tv;
    let half_w = 0.5 * w * width_scale;
    let half_h = 0.5 * h;

    // Horizontal bend along circular arc (exact flat limit when |curve_x| < 1e-3)
    let (x, z_x) = if curve_x_rad.abs() > 1e-3 {
        let r = (w * width_scale).max(0.01) / curve_x_rad;
        let a = u * curve_x_rad * 0.5;
        (r * a.sin(), r * (a.cos() - 1.0))
    } else {
        (u * half_w, 0.0)
    };

    // Vertical camber/dome bend (exact flat limit when |curve_y| < 1e-3)
    let v_ext = if point.abs() > 1e-4 && v < 0.0 {
        let bot_weight = (-v).clamp(0.0, 1.0);
        let tip_profile = (1.0 - u.abs()).clamp(0.0, 1.0);
        -point * bot_weight * tip_profile
    } else {
        0.0
    };
    let (y_base, z_y) = if curve_y_rad.abs() > 1e-3 {
        let r = h.max(0.01) / curve_y_rad;
        let a = v * curve_y_rad * 0.5;
        (r * a.sin(), r * (a.cos() - 1.0))
    } else {
        (v * half_h, 0.0)
    };

    // Smooth central spine ridge + optional cloth pleats
    let ridge_z = if ridge.abs() > 1e-5 {
        let c = (1.0 - u.abs()).clamp(0.0, 1.0);
        ridge * c * c
    } else {
        0.0
    };
    let fold_z = if pleats > 0.25 && fold_amp.abs() > 1e-5 {
        // Taper folds near top waist attachment for realistic draped fabric
        let drape_k = 0.35 + 0.65 * (1.0 - tv * 0.65);
        fold_amp * drape_k * (u * PI * pleats).cos()
    } else {
        0.0
    };

    Vec3::new(x, y_base + v_ext, z_x + z_y + ridge_z + fold_z)
}

#[allow(clippy::too_many_arguments)]
fn eval_surface_point_and_normal(
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    wt: f32,
    wb: f32,
    curve_x_rad: f32,
    curve_y_rad: f32,
    ridge: f32,
    point: f32,
    pleats: f32,
    fold_amp: f32,
) -> (Vec3, Vec3) {
    let eps = 0.015f32;
    let p = eval_curved_surface(u, v, w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp);
    let pu0 = eval_curved_surface((u - eps).max(-1.0), v, w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp);
    let pu1 = eval_curved_surface((u + eps).min(1.0), v, w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp);
    let pv0 = eval_curved_surface(u, (v - eps).max(-1.0), w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp);
    let pv1 = eval_curved_surface(u, (v + eps).min(1.0), w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp);
    let du = pu1 - pu0;
    let dv = pv1 - pv0;
    let n = du.cross(dv);
    let n = if n.len_sq() > 1e-10 { n.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
    (p, n)
}

/// Build a watertight solidified curved grid mesh from outer/inner point arrays `(nu+1) x (nv+1)`.
fn build_solid_curved_grid(
    outer_p: &[Vec3],
    outer_n: &[Vec3],
    inner_p: &[Vec3],
    nu: usize,
    nv: usize,
) -> Mesh {
    let mut m = Mesh::new();
    let stride = nu + 1;

    // Front (+normal) surface
    let mut f_idx = Vec::with_capacity((nu + 1) * (nv + 1));
    for iv in 0..=nv {
        let v_uv = iv as f32 / nv as f32;
        for iu in 0..=nu {
            let u_uv = iu as f32 / nu as f32;
            let k = iv * stride + iu;
            f_idx.push(m.push_vert(outer_p[k], outer_n[k], Vec2::new(u_uv, v_uv)));
        }
    }
    for iv in 0..nv {
        for iu in 0..nu {
            let a = f_idx[iv * stride + iu];
            let b = f_idx[iv * stride + iu + 1];
            let c = f_idx[(iv + 1) * stride + iu + 1];
            let d = f_idx[(iv + 1) * stride + iu];
            m.push_quad(a, b, c, d);
        }
    }

    // Back (-normal) surface (reversed winding)
    let mut b_idx = Vec::with_capacity((nu + 1) * (nv + 1));
    for iv in 0..=nv {
        let v_uv = iv as f32 / nv as f32;
        for iu in 0..=nu {
            let u_uv = iu as f32 / nu as f32;
            let k = iv * stride + iu;
            b_idx.push(m.push_vert(inner_p[k], -outer_n[k], Vec2::new(u_uv, v_uv)));
        }
    }
    for iv in 0..nv {
        for iu in 0..nu {
            let a = b_idx[iv * stride + iu];
            let b = b_idx[iv * stride + iu + 1];
            let c = b_idx[(iv + 1) * stride + iu + 1];
            let d = b_idx[(iv + 1) * stride + iu];
            m.push_quad(a, d, c, b);
        }
    }

    // Perimeter side walls connecting outer ring to inner ring (closed CCW loop around boundary)
    let mut perim: Vec<usize> = Vec::with_capacity(2 * (nu + nv));
    for iu in 0..nu { perim.push(iu); } // bottom edge left->right
    for iv in 0..nv { perim.push(iv * stride + nu); } // right edge bot->top
    for iu in (1..=nu).rev() { perim.push(nv * stride + iu); } // top edge right->left
    for iv in (1..=nv).rev() { perim.push(iv * stride); } // left edge top->bot

    let plen = perim.len();
    for i in 0..plen {
        let k0 = perim[i];
        let k1 = perim[(i + 1) % plen];
        let p0 = outer_p[k0];
        let p1 = outer_p[k1];
        let q1 = inner_p[k1];
        let q0 = inner_p[k0];
        let edge_n = (p1 - p0).cross(q0 - p0);
        let en = if edge_n.len_sq() > 1e-10 { edge_n.norm() } else { outer_n[k0] };
        let u0 = i as f32 / plen as f32;
        let u1 = (i + 1) as f32 / plen as f32;
        let a = m.push_vert(p0, en, Vec2::new(u0, 1.0));
        let b = m.push_vert(q0, en, Vec2::new(u0, 0.0));
        let c = m.push_vert(q1, en, Vec2::new(u1, 0.0));
        let d = m.push_vert(p1, en, Vec2::new(u1, 1.0));
        m.push_quad(a, b, c, d);
    }

    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 38.0);
    m
}

/// Build a closed beveled rectangular perimeter rim loop that hugs the exact curved boundary of a `plate`/`drape`.
#[allow(clippy::too_many_arguments)]
fn build_curved_perimeter_rim(
    w: f32,
    h: f32,
    wt: f32,
    wb: f32,
    curve_x_rad: f32,
    curve_y_rad: f32,
    ridge: f32,
    point: f32,
    pleats: f32,
    fold_amp: f32,
    thick: f32,
    rim_w: f32,
    rim_h: f32,
    seg: usize,
) -> Mesh {
    let n_edge = seg.clamp(6, 36);
    // Sample closed perimeter path in UV space `[-1..1] x [-1..1]`
    let mut uv_loop: Vec<(f32, f32)> = Vec::with_capacity(n_edge * 4);
    for i in 0..n_edge {
        let t = i as f32 / n_edge as f32;
        uv_loop.push((-1.0 + 2.0 * t, -1.0));
    }
    for i in 0..n_edge {
        let t = i as f32 / n_edge as f32;
        uv_loop.push((1.0, -1.0 + 2.0 * t));
    }
    for i in 0..n_edge {
        let t = i as f32 / n_edge as f32;
        uv_loop.push((1.0 - 2.0 * t, 1.0));
    }
    for i in 0..n_edge {
        let t = i as f32 / n_edge as f32;
        uv_loop.push((-1.0, 1.0 - 2.0 * t));
    }

    let n = uv_loop.len();
    let mut centers = Vec::with_capacity(n);
    let mut surf_n = Vec::with_capacity(n);
    let mut inward = Vec::with_capacity(n);
    for &(u, v) in &uv_loop {
        let (p, nrm) = eval_surface_point_and_normal(
            u, v, w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp,
        );
        // Sample slight inward point toward (0,0) to align the bevel trim flush with the plate surface
        let (pi, _) = eval_surface_point_and_normal(
            u * 0.94, v * 0.94, w, h, wt, wb, curve_x_rad, curve_y_rad, ridge, point, pleats, fold_amp,
        );
        let mut in_dir = pi - p;
        in_dir = in_dir - nrm * in_dir.dot(nrm);
        let in_dir = if in_dir.len_sq() > 1e-10 { in_dir.norm() } else { Vec3::new(-u, -v, 0.0).norm() };
        centers.push(p);
        surf_n.push(nrm);
        inward.push(in_dir);
    }

    // 6-vertex beveled trim cross-section in (inward, normal) coordinates:
    // Wraps slightly outside the plate edge (-0.22*rim_w) to +rim_w inward,
    // and extends from -thick - 0.15*rim_h (back) up to +rim_h (raised beveled front crest).
    let rw = rim_w.max(0.004);
    let rh = rim_h.max(0.003);
    let back_z = -(thick.max(0.005) + rh * 0.18);
    let out_x = -rw * 0.22;
    let bev = (rw.min(rh) * 0.35).max(0.0015);
    let prof: [(f32, f32); 6] = [
        (out_x, back_z),
        (rw, back_z),
        (rw, rh - bev),
        (rw - bev, rh),
        (out_x + bev, rh),
        (out_x, rh - bev),
    ];
    let plen = prof.len();

    let mut m = Mesh::new();
    for i in 0..=n {
        let idx = i % n;
        let c = centers[idx];
        let sn = surf_n[idx];
        let prev = centers[(idx + n - 1) % n];
        let next = centers[(idx + 1) % n];
        let tang = (next - prev).norm();
        // Smooth perpendicular inward vector orthogonal to both tangent and surface normal
        let mut bi = sn.cross(tang);
        if bi.len_sq() > 1e-10 {
            bi = bi.norm();
            if bi.dot(inward[idx]) < 0.0 {
                bi = -bi;
            }
        } else {
            bi = inward[idx];
        }
        let u_uv = i as f32 / n as f32;
        for (pi, &(px, py)) in prof.iter().enumerate() {
            let p = c + bi * px + sn * py;
            let n_est = (bi * (px - rw * 0.3) + sn * (py - back_z * 0.3)).norm();
            let v_uv = pi as f32 / plen as f32;
            m.push_vert(p, n_est, Vec2::new(u_uv, v_uv));
        }
    }
    let stride = plen as u32;
    for i in 0..n as u32 {
        for pi in 0..plen as u32 {
            let pn = (pi + 1) % plen as u32;
            let a = i * stride + pi;
            let b = (i + 1) * stride + pi;
            let c = (i + 1) * stride + pn;
            let d = i * stride + pn;
            m.push_quad(a, b, c, d);
        }
    }
    super::ensure_outward_winding(&mut m);
    compute_weighted_normals(&mut m, 36.0);
    m
}

/// Universal parametric curved & beveled 3D shell/plate (`plate`).
/// Supports armor plates, pauldrons, greaves, tassets, shields, car fenders, spacecraft panels, canopies.
/// Pass `rim_only=1` with identical params to generate a flush beveled border trim mesh for a second material!
pub fn make_curved_plate(params: &[String]) -> Mesh {
    let w = parse_kv_f32(params, &["w", "width"], 0.34).clamp(0.02, 20.0);
    let h = parse_kv_f32(params, &["h", "height"], 0.30).clamp(0.02, 20.0);
    let thick = parse_kv_f32(params, &["thick", "t", "depth", "d"], 0.024).clamp(0.003, 2.0);
    let curve_x = parse_kv_f32(params, &["curve_x", "cx", "wrap", "arc"], 70.0).clamp(-340.0, 340.0).to_radians();
    let curve_y = parse_kv_f32(params, &["curve_y", "cy", "dome", "camber"], 30.0).clamp(-170.0, 170.0).to_radians();
    let taper = parse_kv_f32(params, &["taper"], 1.0).clamp(0.15, 3.0);
    let wt = parse_kv_f32(params, &["wt", "top_w", "w_top"], 1.0).clamp(0.15, 3.0);
    let wb = parse_kv_f32(params, &["wb", "bot_w", "w_bot"], taper).clamp(0.15, 3.0);
    let ridge = parse_kv_f32(params, &["ridge", "crest", "spine"], 0.0).clamp(-1.0, 1.0);
    let point = parse_kv_f32(params, &["point", "tip", "vtip"], 0.0).clamp(-1.0, 2.0);
    let bev = parse_kv_f32(params, &["bev", "bevel"], (thick * 0.32).min(0.012)).clamp(0.0, thick * 0.9);
    let rim_only = parse_kv_bool(params, &["rim_only", "trim_only", "border_only", "rim"], false);
    let rim_w = parse_kv_f32(params, &["rim_w", "trim_w", "border"], 0.022).clamp(0.004, 1.0);
    let rim_h = parse_kv_f32(params, &["rim_h", "trim_h", "raise"], 0.012).clamp(0.002, 0.5);
    let center = parse_kv_bool(params, &["center", "centered"], false);
    let seg = (parse_kv_f32(params, &["seg", "segs", "res"], 14.0).round() as usize).clamp(4, 36);

    let mut mesh = if rim_only {
        build_curved_perimeter_rim(
            w, h, wt, wb, curve_x, curve_y, ridge, point, 0.0, 0.0, thick, rim_w, rim_h, seg,
        )
    } else {
        let nu = seg;
        let nv = seg;
        let mut outer_p = Vec::with_capacity((nu + 1) * (nv + 1));
        let mut outer_n = Vec::with_capacity((nu + 1) * (nv + 1));
        let mut inner_p = Vec::with_capacity((nu + 1) * (nv + 1));

        for iv in 0..=nv {
            let v = -1.0 + 2.0 * (iv as f32 / nv as f32);
            let ev = (1.0 - v.abs()).clamp(0.0, 1.0);
            for iu in 0..=nu {
                let u = -1.0 + 2.0 * (iu as f32 / nu as f32);
                let eu = (1.0 - u.abs()).clamp(0.0, 1.0);
                let edge_d = eu.min(ev);
                // Smooth chamfer tuck along the outer perimeter for crisp specular edge highlights!
                let bev_drop = if bev > 1e-4 && edge_d < 0.16 {
                    let k = 1.0 - (edge_d / 0.16);
                    bev * k * k
                } else {
                    0.0
                };
                let (p, n) = eval_surface_point_and_normal(
                    u, v, w, h, wt, wb, curve_x, curve_y, ridge, point, 0.0, 0.0,
                );
                outer_p.push(p - n * bev_drop);
                outer_n.push(n);
                inner_p.push(p - n * thick);
            }
        }
        build_solid_curved_grid(&outer_p, &outer_n, &inner_p, nu, nv)
    };
    if center {
        let (mn, mx) = mesh.bounds();
        let c = (mn + mx) * 0.5;
        for p in &mut mesh.positions {
            p[0] -= c.x;
            p[1] -= c.y;
            p[2] -= c.z;
        }
    }
    mesh
}

/// Universal parametric draped & pleated cloth panel (`drape` / `banner`).
/// Supports tabards, waist sashes (`wrap=200..360`), capes, banners, curtains, flags, robes.
/// Pass `rim_only=1` with identical params to generate a flush embroidered border trim!
pub fn make_drape_cloth(params: &[String]) -> Mesh {
    let wt_abs = parse_kv_f32(params, &["wt", "w_top", "w", "width"], 0.24).clamp(0.02, 20.0);
    let wb_abs = parse_kv_f32(params, &["wb", "w_bot"], wt_abs * 1.15).clamp(0.02, 20.0);
    let w = wt_abs.max(wb_abs);
    let wt = (wt_abs / w).clamp(0.1, 2.0);
    let wb = (wb_abs / w).clamp(0.1, 2.0);
    let h = parse_kv_f32(params, &["h", "height", "len"], 0.42).clamp(0.02, 20.0);
    let thick = parse_kv_f32(params, &["thick", "t"], 0.014).clamp(0.002, 0.5);
    let wrap = parse_kv_f32(params, &["wrap", "curve_x", "cx"], 18.0).clamp(-355.0, 355.0).to_radians();
    let billow = parse_kv_f32(params, &["billow", "curve_y", "cy", "sag"], 16.0).clamp(-150.0, 150.0).to_radians();
    let pleats = parse_kv_f32(params, &["pleats", "folds", "waves"], 4.0).clamp(0.0, 24.0);
    let fold_amp = parse_kv_f32(params, &["fold", "fold_amp", "amp"], 0.010).clamp(0.0, 0.5);
    let point = parse_kv_f32(params, &["point", "tip", "vtip"], 0.0).clamp(-1.0, 2.0);
    let rim_only = parse_kv_bool(params, &["rim_only", "trim_only", "border_only", "rim"], false);
    let rim_w = parse_kv_f32(params, &["rim_w", "trim_w", "border"], 0.016).clamp(0.003, 0.5);
    let rim_h = parse_kv_f32(params, &["rim_h", "trim_h", "raise"], 0.005).clamp(0.001, 0.2);
    let center = parse_kv_bool(params, &["center", "centered"], false);
    let seg = (parse_kv_f32(params, &["seg", "segs", "res"], 18.0).round() as usize).clamp(6, 40);

    let mut mesh = if rim_only {
        build_curved_perimeter_rim(
            w, h, wt, wb, wrap, billow, 0.0, point, pleats, fold_amp, thick, rim_w, rim_h, seg,
        )
    } else {
        let nu = seg;
        let nv = seg;
        let mut outer_p = Vec::with_capacity((nu + 1) * (nv + 1));
        let mut outer_n = Vec::with_capacity((nu + 1) * (nv + 1));
        let mut inner_p = Vec::with_capacity((nu + 1) * (nv + 1));

        for iv in 0..=nv {
            let v = -1.0 + 2.0 * (iv as f32 / nv as f32);
            for iu in 0..=nu {
                let u = -1.0 + 2.0 * (iu as f32 / nu as f32);
                let (p, n) = eval_surface_point_and_normal(
                    u, v, w, h, wt, wb, wrap, billow, 0.0, point, pleats, fold_amp,
                );
                outer_p.push(p);
                outer_n.push(n);
                inner_p.push(p - n * thick);
            }
        }
        build_solid_curved_grid(&outer_p, &outer_n, &inner_p, nu, nv)
    };
    if center {
        let (mn, mx) = mesh.bounds();
        let c = (mn + mx) * 0.5;
        for p in &mut mesh.positions {
            p[0] -= c.x;
            p[1] -= c.y;
            p[2] -= c.z;
        }
    }
    mesh
}
