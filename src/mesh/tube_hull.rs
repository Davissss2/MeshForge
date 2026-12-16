// Universal Layer-1 Parametric Primitives:
// 1. `tube_path`: smooth filleted tubular paths (chairs, railings, cranes, roll cages, pipes, conduits)
// 2. `loft_hull`: sectioned parametric hulls/fuselages/open boats (solid or watertight hollow shell)

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::math::{Vec2, Vec3};
use super::{ensure_outward_winding, Mesh};

#[derive(Clone, Copy)]
struct Waypoint {
    p: Vec3,
    r: f32,
}

fn parse_tube_waypoints(spec: &str, default_r: f32) -> Vec<Waypoint> {
    let mut out = Vec::new();
    for part in spec.split(['|', ';']) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        let nums: Vec<f32> = t.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
        if nums.len() >= 3 {
            let r = nums.get(3).copied().filter(|&v| v > 1e-4).unwrap_or(default_r);
            out.push(Waypoint { p: Vec3::new(nums[0], nums[1], nums[2]), r });
        }
    }
    out
}

/// Replace sharp corners of a 3D polyline with exact circular fillet arcs (clamped safely to avoid overlap).
fn fillet_waypoints(pts: &[Waypoint], bend: f32, corner_segs: usize, closed: bool) -> Vec<Waypoint> {
    let n = pts.len();
    if n < 3 || bend <= 1e-5 || corner_segs == 0 {
        return pts.to_vec();
    }
    let mut res = Vec::with_capacity(n * (corner_segs + 2));
    for i in 0..n {
        if !closed && (i == 0 || i == n - 1) {
            res.push(pts[i]);
            continue;
        }
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];

        let vin = prev.p - curr.p;
        let vout = next.p - curr.p;
        let len_in = vin.len();
        let len_out = vout.len();
        if len_in < 1e-5 || len_out < 1e-5 {
            res.push(curr);
            continue;
        }
        let din = vin * (1.0 / len_in);
        let dout = vout * (1.0 / len_out);
        let cos_a = din.dot(dout).clamp(-1.0, 1.0);
        let angle = cos_a.acos();
        if angle > PI - 0.03 || angle < 0.05 {
            res.push(curr);
            continue;
        }

        let half = angle * 0.5;
        let tan_h = half.tan().max(1e-4);
        let max_t = (len_in * 0.45).min(len_out * 0.45);
        let t_dist = (bend / tan_h).min(max_t);
        if t_dist <= 1e-5 {
            res.push(curr);
            continue;
        }
        let eff_r = t_dist * tan_h;
        let p_start = curr.p + din * t_dist;
        let p_end = curr.p + dout * t_dist;
        let r_start = curr.r + (prev.r - curr.r) * (t_dist / len_in);
        let r_end = curr.r + (next.r - curr.r) * (t_dist / len_out);

        let bis = (din + dout).norm();
        let center = curr.p + bis * (eff_r / half.sin().max(1e-4));
        let u_vec = p_start - center;
        let u_len = u_vec.len().max(1e-5);
        let u_dir = u_vec * (1.0 / u_len);
        let end_dir = (p_end - center).norm();
        let sweep_angle = u_dir.dot(end_dir).clamp(-1.0, 1.0).acos();
        let ortho = end_dir - u_dir * u_dir.dot(end_dir);
        let v_dir = if ortho.len() > 1e-5 {
            ortho.norm()
        } else {
            res.push(curr);
            continue;
        };

        for s in 0..=corner_segs {
            let f = s as f32 / corner_segs as f32;
            let a = f * sweep_angle;
            let pt = center + (u_dir * a.cos() + v_dir * a.sin()) * u_len;
            let rad = r_start + (r_end - r_start) * f;
            res.push(Waypoint { p: pt, r: rad });
        }
    }
    res
}

fn rotate_vec_around_axis(v: Vec3, axis: Vec3, angle: f32) -> Vec3 {
    let c = angle.cos();
    let s = angle.sin();
    v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1.0 - c))
}

fn build_profile_ring(segs: usize, profile: &str) -> Vec<(f32, f32)> {
    let (n, phase) = match profile {
        "square" | "rect" | "box" => (4, PI * 0.25),
        "hex" | "hexagon" => (6, 0.0),
        "oct" | "octagon" => (8, PI / 8.0),
        _ => (segs.clamp(3, 64), 0.0),
    };
    (0..n)
        .map(|j| {
            let a = (j as f32 / n as f32) * TAU + phase;
            (a.cos(), a.sin())
        })
        .collect()
}

/// Build a smooth filleted 3D tubular path with parallel-transport frames (zero gimbal twist).
/// DSL: `tube_path <id> "x0,y0,z0|x1,y1,z1|..." [r=0.04] [bend=0.12] [segs=16] [corner_segs=6] [closed=0|1] [cap=round|flat|open] [profile=circle|square|hex|oct]`
pub fn make_tube_path(params: &[String]) -> Mesh {
    let mut spec = "";
    let mut radius = 0.04f32;
    let mut bend = 0.12f32;
    let mut segs = 16usize;
    let mut corner_segs = 6usize;
    let mut closed = false;
    let mut cap_mode = "round".to_string();
    let mut profile = "circle".to_string();
    let mut pos_idx = 0usize;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "r" | "rad" | "radius" => if let Ok(x) = v.parse::<f32>() { radius = x.max(0.001); },
                "bend" | "fillet" | "elbow" | "corner_r" => if let Ok(x) = v.parse::<f32>() { bend = x.max(0.0); },
                "seg" | "segs" | "sides" => if let Ok(x) = v.parse::<usize>() { segs = x.clamp(3, 64); },
                "corner_segs" | "elbow_segs" | "arc_segs" => if let Ok(x) = v.parse::<usize>() { corner_segs = x.clamp(1, 24); },
                "closed" | "loop" => closed = v != "0" && !v.eq_ignore_ascii_case("false"),
                "cap" | "caps" => cap_mode = v.to_ascii_lowercase(),
                "profile" | "sec" | "section" => profile = v.to_ascii_lowercase(),
                "path" | "pts" | "points" => spec = v,
                _ => {}
            }
        } else {
            if pos_idx == 0 {
                spec = p;
            } else if pos_idx == 1 {
                if let Ok(x) = p.parse::<f32>() { radius = x.max(0.001); }
            } else if pos_idx == 2 {
                if let Ok(x) = p.parse::<f32>() { bend = x.max(0.0); }
            }
            pos_idx += 1;
        }
    }

    let raw_pts = if spec.is_empty() {
        vec![
            Waypoint { p: Vec3::new(0.0, 0.0, 0.0), r: radius },
            Waypoint { p: Vec3::new(0.0, 0.8, 0.0), r: radius },
            Waypoint { p: Vec3::new(0.8, 0.8, 0.0), r: radius },
        ]
    } else {
        parse_tube_waypoints(spec, radius)
    };
    if raw_pts.len() < 2 {
        return Mesh::new();
    }

    // Remove near-duplicate consecutive vertices
    let mut clean_pts: Vec<Waypoint> = Vec::with_capacity(raw_pts.len());
    for wp in raw_pts {
        if let Some(last) = clean_pts.last() {
            if (wp.p - last.p).len() < 1e-4 {
                continue;
            }
        }
        clean_pts.push(wp);
    }
    if closed && clean_pts.len() >= 2 && (clean_pts.first().unwrap().p - clean_pts.last().unwrap().p).len() < 1e-4 {
        clean_pts.pop();
    }
    if clean_pts.len() < 2 {
        return Mesh::new();
    }

    let spine = fillet_waypoints(&clean_pts, bend, corner_segs, closed);
    let m = spine.len();
    if m < 2 {
        return Mesh::new();
    }

    // Compute unit tangents along the filleted spine
    let mut tangents = Vec::with_capacity(m);
    for i in 0..m {
        let t = if closed {
            let prev = spine[(i + m - 1) % m].p;
            let next = spine[(i + 1) % m].p;
            let d = next - prev;
            if d.len() > 1e-6 { d.norm() } else { (spine[(i + 1) % m].p - spine[i].p).norm() }
        } else if i == 0 {
            (spine[1].p - spine[0].p).norm()
        } else if i == m - 1 {
            (spine[m - 1].p - spine[m - 2].p).norm()
        } else {
            let d1 = (spine[i].p - spine[i - 1].p).norm();
            let d2 = (spine[i + 1].p - spine[i].p).norm();
            let sum = d1 + d2;
            if sum.len() > 1e-5 { sum.norm() } else { d2 }
        };
        tangents.push(if t.len() > 1e-6 { t } else { Vec3::new(0.0, 1.0, 0.0) });
    }

    // Parallel-transport (Bishop) frames
    let mut normals = Vec::with_capacity(m);
    let mut binormals = Vec::with_capacity(m);
    let t0 = tangents[0];
    let ref_up = if t0.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let mut n_cur = ref_up.cross(t0).norm();
    let mut b_cur = t0.cross(n_cur).norm();
    normals.push(n_cur);
    binormals.push(b_cur);

    for i in 1..m {
        let prev_t = tangents[i - 1];
        let cur_t = tangents[i];
        let axis = prev_t.cross(cur_t);
        let axis_len = axis.len();
        if axis_len > 1e-6 {
            let ang = prev_t.dot(cur_t).clamp(-1.0, 1.0).acos();
            let k = axis * (1.0 / axis_len);
            n_cur = rotate_vec_around_axis(n_cur, k, ang).norm();
        }
        n_cur = (n_cur - cur_t * n_cur.dot(cur_t)).norm();
        b_cur = cur_t.cross(n_cur).norm();
        normals.push(n_cur);
        binormals.push(b_cur);
    }

    // Twist closure correction for closed tubular loops
    if closed && m >= 3 {
        let last_t = tangents[m - 1];
        let axis = last_t.cross(t0);
        let mut n_back = n_cur;
        if axis.len() > 1e-6 {
            let ang = last_t.dot(t0).clamp(-1.0, 1.0).acos();
            n_back = rotate_vec_around_axis(n_back, axis.norm(), ang).norm();
        }
        let cos_tw = n_back.dot(normals[0]).clamp(-1.0, 1.0);
        let sin_tw = n_back.cross(normals[0]).dot(t0);
        let twist = sin_tw.atan2(cos_tw);
        if twist.abs() > 1e-4 {
            for i in 0..m {
                let f = i as f32 / m as f32;
                let a = twist * f;
                let nr = normals[i] * a.cos() + binormals[i] * a.sin();
                normals[i] = nr.norm();
                binormals[i] = tangents[i].cross(normals[i]).norm();
            }
        }
    }

    let ring = build_profile_ring(segs, &profile);
    let r_len = ring.len();
    let ring_stride = r_len + 1;
    let mut mesh = Mesh::new();
    let mut arc_len = 0.0f32;
    let ring_uv_scale = (TAU * radius.max(0.01)).max(0.05);

    let ring_count = if closed { m + 1 } else { m };
    for ri in 0..ring_count {
        let idx = ri % m;
        if ri > 0 {
            let prev_idx = (ri - 1) % m;
            arc_len += (spine[idx].p - spine[prev_idx].p).len().max(1e-3);
        }
        let wp = spine[idx];
        let n = normals[idx];
        let b = binormals[idx];
        let v_coord = arc_len / ring_uv_scale;
        for j in 0..=r_len {
            let (cx, cy) = ring[j % r_len];
            let dir = n * cx + b * cy;
            let pos = wp.p + dir * wp.r;
            mesh.push_vert(pos, dir.norm(), Vec2::new(j as f32 / r_len as f32, v_coord));
        }
    }

    for ri in 0..(ring_count - 1) {
        let r0 = (ri * ring_stride) as u32;
        let r1 = ((ri + 1) * ring_stride) as u32;
        for j in 0..r_len as u32 {
            mesh.push_tri(r0 + j, r1 + j, r1 + j + 1);
            mesh.push_tri(r0 + j, r1 + j + 1, r0 + j + 1);
        }
    }

    // Watertight end caps for open paths with clean planar polar UVs (zero degenerate UV faces!)
    if !closed && cap_mode != "open" && cap_mode != "none" {
        let add_cap = |mesh: &mut Mesh, end_idx: usize, outward_sign: f32| {
            let wp = spine[end_idx];
            let t = tangents[end_idx] * outward_sign;
            let n = normals[end_idx];
            let b = binormals[end_idx];
            if cap_mode == "round" || cap_mode == "dome" || cap_mode == "hemisphere" {
                let dome_rings = 3usize;
                // Ring 0 sits flush with the tube end rim, with dedicated polar disc UVs
                let mut prev_base = mesh.positions.len() as u32;
                for &(cx, cy) in &ring {
                    let rad_dir = n * cx + b * cy;
                    let pos = wp.p + rad_dir * wp.r;
                    mesh.push_vert(pos, rad_dir.norm(), Vec2::new(0.5 + 0.48 * cx, 0.5 + 0.48 * cy));
                }
                for dr in 1..dome_rings {
                    let phi = (dr as f32 / dome_rings as f32) * FRAC_PI_2;
                    let cr = phi.cos() * wp.r;
                    let ax = phi.sin() * wp.r;
                    let uv_r = 0.48 * (1.0 - dr as f32 / dome_rings as f32);
                    let cur_base = mesh.positions.len() as u32;
                    for &(cx, cy) in &ring {
                        let rad_dir = n * cx + b * cy;
                        let pos = wp.p + rad_dir * cr + t * ax;
                        let nrm = (rad_dir * phi.cos() + t * phi.sin()).norm();
                        mesh.push_vert(pos, nrm, Vec2::new(0.5 + uv_r * cx, 0.5 + uv_r * cy));
                    }
                    for j in 0..r_len {
                        let jj = j as u32;
                        let jn = ((j + 1) % r_len) as u32;
                        if outward_sign > 0.0 {
                            mesh.push_tri(prev_base + jj, cur_base + jj, cur_base + jn);
                            mesh.push_tri(prev_base + jj, cur_base + jn, prev_base + jn);
                        } else {
                            mesh.push_tri(prev_base + jj, cur_base + jn, cur_base + jj);
                            mesh.push_tri(prev_base + jj, prev_base + jn, cur_base + jn);
                        }
                    }
                    prev_base = cur_base;
                }
                let pole = mesh.push_vert(wp.p + t * wp.r, t, Vec2::new(0.5, 0.5));
                for j in 0..r_len {
                    let jj = j as u32;
                    let jn = ((j + 1) % r_len) as u32;
                    if outward_sign > 0.0 {
                        mesh.push_tri(prev_base + jj, pole, prev_base + jn);
                    } else {
                        mesh.push_tri(prev_base + jj, prev_base + jn, pole);
                    }
                }
            } else {
                // Flat cap with dedicated polar disc UVs
                let rim_base = mesh.positions.len() as u32;
                for &(cx, cy) in &ring {
                    let rad_dir = n * cx + b * cy;
                    mesh.push_vert(wp.p + rad_dir * wp.r, t, Vec2::new(0.5 + 0.48 * cx, 0.5 + 0.48 * cy));
                }
                let ctr = mesh.push_vert(wp.p, t, Vec2::new(0.5, 0.5));
                for j in 0..r_len {
                    let jj = j as u32;
                    let jn = ((j + 1) % r_len) as u32;
                    if outward_sign > 0.0 {
                        mesh.push_tri(rim_base + jj, ctr, rim_base + jn);
                    } else {
                        mesh.push_tri(rim_base + jj, rim_base + jn, ctr);
                    }
                }
            }
        };
        add_cap(&mut mesh, 0, -1.0);
        add_cap(&mut mesh, m - 1, 1.0);
    }

    if closed || (cap_mode != "open" && cap_mode != "none") {
        ensure_outward_winding(&mut mesh);
    }
    mesh.compute_smooth_normals();
    mesh
}

#[derive(Clone, Copy)]
struct HullStation {
    s: f32,     // longitudinal station position
    w: f32,     // full beam width
    h: f32,     // depth/height
    keel: f32,  // 0 = flat barge, 0.35 = round bilge, 1.0 = sharp V-keel
    deck: f32,  // deck camber crown ratio
    flare: f32, // wall flare (>0 flares outward, <0 tumblehome)
    y_off: f32, // vertical keel rocker / elevation
}

fn parse_hull_stations(spec: &str) -> Vec<HullStation> {
    let mut out = Vec::new();
    for part in spec.split(['|', ';']) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        let (s_val, rest) = if let Some((left, right)) = t.split_once(':') {
            (left.trim().parse::<f32>().ok(), right)
        } else {
            let mut it = t.splitn(2, ',');
            let first = it.next().and_then(|v| v.trim().parse::<f32>().ok());
            (first, it.next().unwrap_or(""))
        };
        let Some(s) = s_val else { continue };
        let nums: Vec<f32> = rest.split(',').filter_map(|v| v.trim().parse::<f32>().ok()).collect();
        if nums.len() >= 2 {
            out.push(HullStation {
                s,
                w: nums[0].max(0.004),
                h: nums[1].max(0.004),
                keel: nums.get(2).copied().unwrap_or(0.35).clamp(0.0, 1.0),
                deck: nums.get(3).copied().unwrap_or(0.12).clamp(-0.5, 0.8),
                flare: nums.get(4).copied().unwrap_or(0.12).clamp(-0.45, 0.65),
                y_off: nums.get(5).copied().unwrap_or(0.0),
            });
        }
    }
    out
}

fn cr_f32(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn interp_stations(st: &[HullStation], rings_per_span: usize) -> Vec<HullStation> {
    if st.len() < 2 || rings_per_span <= 1 {
        return st.to_vec();
    }
    let n = st.len();
    let mut out = Vec::with_capacity((n - 1) * rings_per_span + 1);
    for i in 0..(n - 1) {
        let p0 = st[i.saturating_sub(1)];
        let p1 = st[i];
        let p2 = st[i + 1];
        let p3 = st[(i + 2).min(n - 1)];
        let steps = if i == n - 2 { rings_per_span + 1 } else { rings_per_span };
        for k in 0..steps {
            let t = k as f32 / rings_per_span as f32;
            out.push(HullStation {
                s: p1.s + (p2.s - p1.s) * t,
                w: cr_f32(p0.w, p1.w, p2.w, p3.w, t).max(0.004),
                h: cr_f32(p0.h, p1.h, p2.h, p3.h, t).max(0.004),
                keel: cr_f32(p0.keel, p1.keel, p2.keel, p3.keel, t).clamp(0.0, 1.0),
                deck: cr_f32(p0.deck, p1.deck, p2.deck, p3.deck, t).clamp(-0.5, 0.8),
                flare: cr_f32(p0.flare, p1.flare, p2.flare, p3.flare, t).clamp(-0.45, 0.65),
                y_off: cr_f32(p0.y_off, p1.y_off, p2.y_off, p3.y_off, t),
            });
        }
    }
    out
}

/// Sample half-profile from bottom keel (`u=0`) to top gunwale (`u=1`) on the `+X` starboard side.
fn hull_half_point(st: HullStation, u: f32) -> (f32, f32) {
    let hw = st.w * 0.5;
    // Shape exponent: keel=0 -> flat-bottomed boxy bilge (exp=0.32), keel=0.35 -> round bilge, keel=1 -> sharp V-hull
    let x_base = if st.keel >= 0.85 {
        u
    } else {
        let p_x = 0.35 + st.keel * 0.65;
        u.powf(p_x)
    };
    let y_base = if st.keel >= 0.85 {
        u
    } else {
        let p_y = 2.6 - st.keel * 1.6;
        u.powf(p_y)
    };
    // Wall flare widens near gunwale (u -> 1)
    let flare_scale = 1.0 + st.flare * (u * u - 0.35);
    let x = (hw * x_base * flare_scale).max(0.001);
    let y = st.y_off + st.h * y_base;
    (x, y)
}

fn to_world_axis(x_lat: f32, y_up: f32, s_long: f32, axis_x: bool) -> Vec3 {
    if axis_x {
        Vec3::new(s_long, y_up, -x_lat)
    } else {
        Vec3::new(x_lat, y_up, s_long)
    }
}

/// Build a parametric sectioned hull/fuselage (`solid` or watertight open-top `hollow=thickness`).
/// DSL: `loft_hull <id> "s0:w0,h0[,keel,deck,flare,y_off]|..." [segs=24] [rings=4] [hollow=0.0] [cap=1|0] [axis=z|x]`
/// Also supports parametric boat-hull shorthand (`boat_hull <id> [len=6.0 beam=2.2 depth=0.95 sheer=0.28 bow=0.92 stern=0.55 hollow=0.12 segs=24 rings=4 axis=z|x]`).
pub fn make_loft_hull(params: &[String]) -> Mesh {
    let mut spec = "";
    let mut segs = 24usize;
    let mut rings = 4usize;
    let mut hollow = 0.0f32;
    let mut cap = true;
    let mut axis_x = false;
    let mut p_len: Option<f32> = None;
    let mut p_beam: Option<f32> = None;
    let mut p_depth: Option<f32> = None;
    let mut p_sheer: Option<f32> = None;
    let mut p_bow: Option<f32> = None;
    let mut p_stern: Option<f32> = None;
    let mut pos_idx = 0usize;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "seg" | "segs" => if let Ok(x) = v.parse::<usize>() { segs = x.clamp(8, 64); },
                "rings" | "subdiv" | "steps" => if let Ok(x) = v.parse::<usize>() { rings = x.clamp(1, 16); },
                "hollow" | "wall" | "shell" | "thick" | "bulwark" => if let Ok(x) = v.parse::<f32>() { hollow = x.max(0.0); },
                "cap" | "caps" | "closed" => cap = v != "0" && !v.eq_ignore_ascii_case("false"),
                "axis" => axis_x = v.eq_ignore_ascii_case("x"),
                "stations" | "spec" => spec = v,
                "len" | "length" | "l" => if let Ok(x) = v.parse::<f32>() { p_len = Some(x.clamp(0.6, 80.0)); },
                "beam" | "w" | "width" => if let Ok(x) = v.parse::<f32>() { p_beam = Some(x.clamp(0.3, 24.0)); },
                "depth" | "h" | "height" => if let Ok(x) = v.parse::<f32>() { p_depth = Some(x.clamp(0.15, 12.0)); },
                "sheer" | "arrufo" => if let Ok(x) = v.parse::<f32>() { p_sheer = Some(x.clamp(0.0, 2.5)); },
                "bow" | "bow_sharp" => if let Ok(x) = v.parse::<f32>() { p_bow = Some(x.clamp(0.1, 1.0)); },
                "stern" | "transom" => if let Ok(x) = v.parse::<f32>() { p_stern = Some(x.clamp(0.05, 1.0)); },
                _ => {}
            }
        } else {
            if pos_idx == 0 {
                spec = p;
            }
            pos_idx += 1;
        }
    }

    let raw = if !spec.is_empty() {
        parse_hull_stations(spec)
    } else if p_len.is_some() || p_beam.is_some() || p_depth.is_some() || p_sheer.is_some() || p_bow.is_some() || p_stern.is_some() {
        let hl = p_len.unwrap_or(5.6) * 0.5;
        let beam = p_beam.unwrap_or(2.1);
        let depth = p_depth.unwrap_or(0.92);
        let sheer = p_sheer.unwrap_or(depth * 0.28);
        let bow_sharp = p_bow.unwrap_or(0.92);
        let stern_w = beam * p_stern.unwrap_or(0.56);
        let bow_w = (beam * (1.0 - bow_sharp * 0.94)).max(0.06);
        let deck_camber = if hollow > 1e-4 { 0.0 } else { depth * 0.14 };
        vec![
            HullStation { s: -hl, w: stern_w, h: depth * 0.88, keel: 0.20, deck: deck_camber, flare: 0.12, y_off: sheer * 0.55 },
            HullStation { s: -hl * 0.42, w: beam * 0.98, h: depth, keel: 0.34, deck: deck_camber, flare: 0.18, y_off: 0.0 },
            HullStation { s: hl * 0.22, w: beam, h: depth * 1.02, keel: 0.42, deck: deck_camber, flare: 0.22, y_off: sheer * 0.08 },
            HullStation { s: hl * 0.72, w: beam * 0.56, h: depth * 1.08, keel: 0.72, deck: deck_camber, flare: 0.28, y_off: sheer * 0.52 },
            HullStation { s: hl, w: bow_w, h: depth * 1.16, keel: bow_sharp, deck: deck_camber, flare: 0.24, y_off: sheer },
        ]
    } else {
        vec![
            HullStation { s: -1.8, w: 0.9, h: 0.55, keel: 0.25, deck: 0.08, flare: 0.1, y_off: 0.06 },
            HullStation { s: -0.6, w: 1.6, h: 0.68, keel: 0.35, deck: 0.12, flare: 0.15, y_off: 0.0 },
            HullStation { s: 0.8, w: 1.5, h: 0.72, keel: 0.45, deck: 0.14, flare: 0.2, y_off: 0.0 },
            HullStation { s: 2.0, w: 0.12, h: 0.84, keel: 0.95, deck: 0.12, flare: 0.2, y_off: 0.14 },
        ]
    };
    if raw.len() < 2 {
        return Mesh::new();
    }

    let stations = interp_stations(&raw, rings);
    let m = stations.len();
    let s_min = stations.first().unwrap().s;
    let s_max = stations.last().unwrap().s;
    let s_span = (s_max - s_min).abs().max(1e-4);

    let mut mesh = Mesh::new();

    if hollow > 1e-4 {
        // Watertight open-top hollow hull (outer bilge + gunwale rim + inner cavity + capped bow/stern ends)
        let half_n = (segs / 2).max(4);
        // Perimeter ring per station:
        // 0..=half_n (outer starboard keel->gunwale), half_n+1..=2*half_n+1 (inner starboard gunwale->keel),
        // 2*half_n+2..=3*half_n+1 (inner port keel->gunwale), 3*half_n+2..=4*half_n+1 (outer port gunwale->keel)
        let ring_len = 4 * half_n + 2;
        for st in &stations {
            let v_uv = (st.s - s_min) / s_span;
            let wall = hollow.min(st.w * 0.35).min(st.h * 0.42).max(0.002);
            let inner_st = HullStation {
                s: st.s,
                w: (st.w - wall * 2.0).max(0.002),
                h: (st.h - wall).max(0.002),
                keel: st.keel,
                deck: st.deck,
                flare: st.flare,
                y_off: st.y_off + wall,
            };
            let mut ring_pts: Vec<Vec3> = Vec::with_capacity(ring_len);
            // Outer starboard: keel (u=0) -> gunwale (u=1)
            for k in 0..=half_n {
                let u = k as f32 / half_n as f32;
                let (x, y) = hull_half_point(*st, u);
                ring_pts.push(to_world_axis(if k == 0 { 0.0 } else { x }, y, st.s, axis_x));
            }
            // Inner starboard: gunwale (u=1) -> keel (u=0)
            for k in (0..=half_n).rev() {
                let u = k as f32 / half_n as f32;
                let (x, y) = hull_half_point(inner_st, u);
                ring_pts.push(to_world_axis(if k == 0 { 0.0 } else { x }, y, st.s, axis_x));
            }
            // Inner port: keel (u=1/half_n) -> gunwale (u=1)
            for k in 1..=half_n {
                let u = k as f32 / half_n as f32;
                let (x, y) = hull_half_point(inner_st, u);
                ring_pts.push(to_world_axis(-x, y, st.s, axis_x));
            }
            // Outer port: gunwale (u=1) -> near keel (u=1/half_n)
            for k in (1..=half_n).rev() {
                let u = k as f32 / half_n as f32;
                let (x, y) = hull_half_point(*st, u);
                ring_pts.push(to_world_axis(-x, y, st.s, axis_x));
            }
            debug_assert_eq!(ring_pts.len(), ring_len);
            for (j, &pos) in ring_pts.iter().enumerate() {
                mesh.push_vert(pos, Vec3::new(0.0, 1.0, 0.0), Vec2::new(j as f32 / ring_len as f32, v_uv));
            }
        }
        for ri in 0..(m - 1) {
            let r0 = (ri * ring_len) as u32;
            let r1 = ((ri + 1) * ring_len) as u32;
            for j in 0..ring_len {
                let jj = j as u32;
                let jn = ((j + 1) % ring_len) as u32;
                mesh.push_tri(r0 + jj, r1 + jj, r1 + jn);
                mesh.push_tri(r0 + jj, r1 + jn, r0 + jn);
            }
        }
        if cap {
            // Stitch outer-to-inner wall ribbon at both ends (keeps open U-cavity watertight!)
            for (end_ri, flip) in [(0usize, true), (m - 1, false)] {
                let base = (end_ri * ring_len) as u32;
                // Starboard wall: outer k=0..=half_n paired with inner (2*half_n + 1 - k)
                for k in 0..half_n {
                    let o0 = base + k as u32;
                    let o1 = base + (k + 1) as u32;
                    let i0 = base + (2 * half_n + 1 - k) as u32;
                    let i1 = base + (2 * half_n - k) as u32;
                    if flip {
                        mesh.push_tri(o0, i0, i1);
                        mesh.push_tri(o0, i1, o1);
                    } else {
                        mesh.push_tri(o0, i1, i0);
                        mesh.push_tri(o0, o1, i1);
                    }
                }
                // Port wall: inner (2*half_n + 1 + k) paired with outer (ring_len - 1 - k)
                for k in 0..half_n {
                    let i0 = base + (2 * half_n + 1 + k) as u32;
                    let i1 = base + (2 * half_n + 2 + k) as u32;
                    let o0 = if k == 0 { base } else { base + (ring_len - k) as u32 };
                    let o1 = base + (ring_len - 1 - k) as u32;
                    if flip {
                        mesh.push_tri(o0, o1, i1);
                        mesh.push_tri(o0, i1, i0);
                    } else {
                        mesh.push_tri(o0, i1, o1);
                        mesh.push_tri(o0, i0, i1);
                    }
                }
            }
        }
    } else {
        // Watertight solid closed-deck hull / fuselage
        let half_hull = (segs / 3).max(4);
        let deck_segs = (segs / 3).max(4);
        let ring_len = 2 * half_hull + deck_segs;
        for st in &stations {
            let v_uv = (st.s - s_min) / s_span;
            let (gx, gy) = hull_half_point(*st, 1.0);
            let mut ring_pts: Vec<Vec3> = Vec::with_capacity(ring_len);
            // 1. Starboard bottom keel -> gunwale (0..=half_hull)
            for k in 0..=half_hull {
                let u = k as f32 / half_hull as f32;
                let (x, y) = hull_half_point(*st, u);
                ring_pts.push(to_world_axis(if k == 0 { 0.0 } else { x }, y, st.s, axis_x));
            }
            // 2. Deck camber from +gx -> -gx (1..deck_segs)
            for k in 1..deck_segs {
                let f = k as f32 / deck_segs as f32;
                let ang = f * PI;
                let x = gx * ang.cos();
                let y = gy + st.deck * st.h * ang.sin();
                ring_pts.push(to_world_axis(x, y, st.s, axis_x));
            }
            // 3. Port gunwale -> near keel (half_hull..=1)
            for k in (1..=half_hull).rev() {
                let u = k as f32 / half_hull as f32;
                let (x, y) = hull_half_point(*st, u);
                ring_pts.push(to_world_axis(-x, y, st.s, axis_x));
            }
            debug_assert_eq!(ring_pts.len(), ring_len);
            for (j, &pos) in ring_pts.iter().enumerate() {
                mesh.push_vert(pos, Vec3::new(0.0, 1.0, 0.0), Vec2::new(j as f32 / ring_len as f32, v_uv));
            }
        }
        for ri in 0..(m - 1) {
            let r0 = (ri * ring_len) as u32;
            let r1 = ((ri + 1) * ring_len) as u32;
            for j in 0..ring_len {
                let jj = j as u32;
                let jn = ((j + 1) % ring_len) as u32;
                mesh.push_tri(r0 + jj, r1 + jj, r1 + jn);
                mesh.push_tri(r0 + jj, r1 + jn, r0 + jn);
            }
        }
        if cap {
            for (end_ri, flip) in [(0usize, true), (m - 1, false)] {
                let base = (end_ri * ring_len) as u32;
                let mut sum = Vec3::ZERO;
                for j in 0..ring_len {
                    sum = sum + Vec3::from_arr(mesh.positions[base as usize + j]);
                }
                let ctr_pos = sum * (1.0 / ring_len as f32);
                let nrm = to_world_axis(0.0, 0.0, if flip { -1.0 } else { 1.0 }, axis_x);
                let ctr = mesh.push_vert(ctr_pos, nrm, Vec2::new(0.5, 0.5));
                for j in 0..ring_len {
                    let jj = j as u32;
                    let jn = ((j + 1) % ring_len) as u32;
                    if flip {
                        mesh.push_tri(base + jj, base + jn, ctr);
                    } else {
                        mesh.push_tri(base + jj, ctr, base + jn);
                    }
                }
            }
        }
    }

    if cap {
        ensure_outward_winding(&mut mesh);
    }
    mesh.compute_smooth_normals();
    mesh
}
