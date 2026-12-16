// Layer-1 Universal Parametric Structural Truss / Lattice Beam (`truss_beam`)
// Generates watertight 3D lattice trusses with chords + diagonal/vertical web struts
// for harbor cranes, steel bridges, radio towers, roof rafters, stage gantries & sci-fi structures.

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::{ensure_outward_winding, Mesh};

fn ortho_basis(dir: Vec3) -> (Vec3, Vec3) {
    let up = if dir.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let u = dir.cross(up).norm();
    let v = dir.cross(u).norm();
    (u, v)
}

/// Append a watertight cylindrical or square-section structural bar from `p0` to `p1`.
fn append_strut(mesh: &mut Mesh, p0: Vec3, p1: Vec3, radius: f32, segs: usize, square: bool) {
    let delta = p1 - p0;
    let len = delta.len();
    if len < 1e-4 || radius < 1e-4 {
        return;
    }
    let dir = delta * (1.0 / len);
    let (u, v) = ortho_basis(dir);
    let n = if square { 4 } else { segs.clamp(4, 24) };
    let angle_off = if square { std::f32::consts::FRAC_PI_4 } else { 0.0 };
    let r_eff = if square { radius * std::f32::consts::SQRT_2 } else { radius };

    let base_side = mesh.positions.len() as u32;
    let ring_pts = n + 1;
    for end_i in 0..2 {
        let ctr = if end_i == 0 { p0 } else { p1 };
        let v_uv = if end_i == 0 { 0.0 } else { len };
        for si in 0..=n {
            let a = (si % n) as f32 / n as f32 * TAU + angle_off;
            let nrm = (u * a.cos() + v * a.sin()).norm();
            let pos = ctr + (u * a.cos() + v * a.sin()) * r_eff;
            mesh.push_vert(pos, nrm, Vec2::new(si as f32 / n as f32, v_uv));
        }
    }
    for si in 0..n as u32 {
        let a = base_side + si;
        let b = base_side + si + 1;
        let c = base_side + ring_pts as u32 + si;
        let d = base_side + ring_pts as u32 + si + 1;
        mesh.push_tri(a, b, d);
        mesh.push_tri(a, d, c);
    }

    // End caps (keeps every strut strictly watertight!)
    for (ctr, cap_n, flip) in [(p0, -dir, true), (p1, dir, false)] {
        let c_idx = mesh.positions.len() as u32;
        mesh.push_vert(ctr, cap_n, Vec2::new(0.5, 0.5));
        let rim0 = mesh.positions.len() as u32;
        for si in 0..n {
            let a = si as f32 / n as f32 * TAU + angle_off;
            let pos = ctr + (u * a.cos() + v * a.sin()) * r_eff;
            mesh.push_vert(pos, cap_n, Vec2::new(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()));
        }
        for si in 0..n as u32 {
            let next = (si + 1) % n as u32;
            if flip {
                mesh.push_tri(c_idx, rim0 + next, rim0 + si);
            } else {
                mesh.push_tri(c_idx, rim0 + si, rim0 + next);
            }
        }
    }
}

/// Build a universal Layer-1 parametric structural lattice truss beam (`truss_beam`).
/// DSL: `truss_beam <id> [len=6.0] [w=0.8] [h=0.8] [bays=6] [r=0.045] [strut_r=0.028] [shape=box|tri|flat] [pattern=warren|pratt|howe|x|k] [taper=1.0] [axis=x|y|z] [profile=round|square] [segs=8] [end_plates=0|1]`
pub fn make_truss_beam(params: &[String]) -> Mesh {
    let mut len = 6.0f32;
    let mut w = 0.8f32;
    let mut h = 0.8f32;
    let mut bays = 6usize;
    let mut chord_r = 0.045f32;
    let mut strut_r: Option<f32> = None;
    let mut shape = "box".to_string();
    let mut pattern = "warren".to_string();
    let mut taper = 1.0f32;
    let mut axis = "x".to_string();
    let mut square = false;
    let mut segs = 8usize;
    let mut end_plates = false;

    let mut pos_idx = 0usize;
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "len" | "length" | "l" | "span" => if let Ok(x) = v.parse::<f32>() { len = x.clamp(0.2, 120.0); },
                "w" | "width" => if let Ok(x) = v.parse::<f32>() { w = x.clamp(0.08, 24.0); },
                "h" | "height" | "d" | "depth" => if let Ok(x) = v.parse::<f32>() { h = x.clamp(0.08, 24.0); },
                "bays" | "n" | "count" | "cells" => if let Ok(x) = v.parse::<usize>() { bays = x.clamp(1, 64); },
                "r" | "rad" | "radius" | "chord_r" => if let Ok(x) = v.parse::<f32>() { chord_r = x.clamp(0.005, 1.0); },
                "strut_r" | "web_r" | "brace_r" => if let Ok(x) = v.parse::<f32>() { strut_r = Some(x.clamp(0.004, 0.8)); },
                "shape" | "section" | "type" => shape = v.to_ascii_lowercase(),
                "pattern" | "lacing" | "web" => pattern = v.to_ascii_lowercase(),
                "taper" | "tip_scale" => if let Ok(x) = v.parse::<f32>() { taper = x.clamp(0.15, 3.0); },
                "axis" | "dir" => axis = v.to_ascii_lowercase(),
                "profile" => square = matches!(v.to_ascii_lowercase().as_str(), "square" | "box" | "angle" | "i"),
                "seg" | "segs" => if let Ok(x) = v.parse::<usize>() { segs = x.clamp(4, 24); },
                "end_plates" | "flange" | "flanges" => end_plates = v != "0" && !v.eq_ignore_ascii_case("false"),
                _ => {}
            }
        } else {
            if let Ok(x) = p.parse::<f32>() {
                match pos_idx {
                    0 => len = x.clamp(0.2, 120.0),
                    1 => w = x.clamp(0.08, 24.0),
                    2 => h = x.clamp(0.08, 24.0),
                    3 => bays = (x.round() as usize).clamp(1, 64),
                    _ => {}
                }
            }
            pos_idx += 1;
        }
    }

    let web_r = strut_r.unwrap_or_else(|| (chord_r * 0.68).max(0.005));

    // Local cross-section chord offsets (u_off, v_off) in normalized width/height space
    let chords_2d: Vec<(f32, f32)> = match shape.as_str() {
        "tri" | "triangle" | "triangular" | "3" => vec![
            (-0.5 * w, -0.35 * h),
            (0.5 * w, -0.35 * h),
            (0.0, 0.65 * h),
        ],
        "flat" | "planar" | "2" => vec![
            (0.0, -0.5 * h),
            (0.0, 0.5 * h),
        ],
        _ => vec![
            (-0.5 * w, -0.5 * h),
            (0.5 * w, -0.5 * h),
            (0.5 * w, 0.5 * h),
            (-0.5 * w, 0.5 * h),
        ],
    };

    // Faces connecting consecutive chords around the cross-section perimeter
    let edges: Vec<(usize, usize)> = if chords_2d.len() == 2 {
        vec![(0, 1)]
    } else {
        (0..chords_2d.len()).map(|i| (i, (i + 1) % chords_2d.len())).collect()
    };

    // Map local (along_s in 0..1, lat_u, lat_v) to world coordinates based on axis
    let to_world = |t: f32, u_lat: f32, v_lat: f32| -> Vec3 {
        let sc = 1.0 + (taper - 1.0) * t;
        let uu = u_lat * sc;
        let vv = v_lat * sc;
        match axis.as_str() {
            "y" | "up" | "tower" => Vec3::new(uu, t * len, vv),
            "z" => Vec3::new(uu, vv, (t - 0.5) * len),
            _ => Vec3::new((t - 0.5) * len, vv, uu),
        }
    };

    let mut mesh = Mesh::new();

    // 1. Longitudinal chords (full continuous bars from t=0 to t=1)
    for &(cu, cv) in &chords_2d {
        let p0 = to_world(0.0, cu, cv);
        let p1 = to_world(1.0, cu, cv);
        append_strut(&mut mesh, p0, p1, chord_r, segs, square);
    }

    // 2. Transverse batten rings at every bay boundary (including both ends)
    for bi in 0..=bays {
        let t = bi as f32 / bays as f32;
        let is_end = bi == 0 || bi == bays;
        let br = if is_end && end_plates { chord_r * 1.15 } else { web_r };
        for &(i0, i1) in &edges {
            let (u0, v0) = chords_2d[i0];
            let (u1, v1) = chords_2d[i1];
            append_strut(&mut mesh, to_world(t, u0, v0), to_world(t, u1, v1), br, segs, square);
        }
        // Internal diagonal tie on box end-frames for torsional rigidity
        if is_end && chords_2d.len() == 4 && end_plates {
            let (u0, v0) = chords_2d[0];
            let (u2, v2) = chords_2d[2];
            append_strut(&mut mesh, to_world(t, u0, v0), to_world(t, u2, v2), web_r, segs, square);
        }
    }

    // 3. Diagonal web bracing on every face of every bay
    for bi in 0..bays {
        let t0 = bi as f32 / bays as f32;
        let t1 = (bi + 1) as f32 / bays as f32;
        let tm = (t0 + t1) * 0.5;
        let first_half = bi * 2 < bays;
        for &(i0, i1) in &edges {
            let (u0, v0) = chords_2d[i0];
            let (u1, v1) = chords_2d[i1];
            let a0 = to_world(t0, u0, v0);
            let a1 = to_world(t1, u0, v0);
            let b0 = to_world(t0, u1, v1);
            let b1 = to_world(t1, u1, v1);
            match pattern.as_str() {
                "x" | "cross" | "lattice" => {
                    append_strut(&mut mesh, a0, b1, web_r, segs, square);
                    append_strut(&mut mesh, b0, a1, web_r, segs, square);
                }
                "k" | "k_brace" => {
                    let mid_a = to_world(tm, u0, v0);
                    append_strut(&mut mesh, b0, mid_a, web_r, segs, square);
                    append_strut(&mut mesh, b1, mid_a, web_r, segs, square);
                }
                "pratt" => {
                    if first_half {
                        append_strut(&mut mesh, b0, a1, web_r, segs, square);
                    } else {
                        append_strut(&mut mesh, a0, b1, web_r, segs, square);
                    }
                }
                "howe" => {
                    if first_half {
                        append_strut(&mut mesh, a0, b1, web_r, segs, square);
                    } else {
                        append_strut(&mut mesh, b0, a1, web_r, segs, square);
                    }
                }
                _ => {
                    // "warren" alternating zigzag
                    if bi % 2 == 0 {
                        append_strut(&mut mesh, a0, b1, web_r, segs, square);
                    } else {
                        append_strut(&mut mesh, b0, a1, web_r, segs, square);
                    }
                }
            }
        }
    }

    mesh.compute_autosmooth_normals(if square { 25.0 } else { 42.0 });
    ensure_outward_winding(&mut mesh);
    mesh
}
