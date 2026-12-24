//! Universal Layer-1 Interlocking 3D Chain Primitive (`chain <id> "x,y,z|..." [len=0.26 w=0.13 r=0.025 seg=8 count=0]`).
//! Generates physically interlocking beveled stadium/oblong links aligned along any 3D Catmull-Rom
//! spline with parallel-transport framing and alternating 0/90-degree axial roll (`0-0-0-0`).

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::Mesh;

fn parse_pts(spec: &str) -> Vec<Vec3> {
    let sep = if spec.contains('|') { '|' } else { ';' };
    let mut out = Vec::new();
    for raw in spec.split(sep) {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        let nums: Vec<f32> = s
            .split(',')
            .filter_map(|v| v.trim().parse::<f32>().ok())
            .collect();
        if nums.len() >= 3 {
            out.push(Vec3::new(nums[0], nums[1], nums[2]));
        }
    }
    out
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    (p1 * 2.0
        + (p2 - p0) * t
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
        + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3)
        * 0.5
}

fn sample_dense_curve(ctrl: &[Vec3], subdiv: usize) -> (Vec<Vec3>, Vec<f32>) {
    let n = ctrl.len();
    let mut pts = Vec::with_capacity((n - 1) * subdiv + 1);
    for i in 0..(n - 1) {
        let p0 = ctrl[i.saturating_sub(1)];
        let p1 = ctrl[i];
        let p2 = ctrl[i + 1];
        let p3 = ctrl[(i + 2).min(n - 1)];
        let steps = if i + 1 == n - 1 { subdiv + 1 } else { subdiv };
        for s in 0..steps {
            let t = s as f32 / subdiv as f32;
            pts.push(catmull(p0, p1, p2, p3, t));
        }
    }
    let mut cum = vec![0.0f32; pts.len()];
    for i in 1..pts.len() {
        cum[i] = cum[i - 1] + (pts[i] - pts[i - 1]).len();
    }
    (pts, cum)
}

fn eval_arc(pts: &[Vec3], cum: &[f32], dist: f32) -> (Vec3, Vec3) {
    let total = *cum.last().unwrap_or(&0.0);
    let d = dist.clamp(0.0, total);
    let idx = match cum.binary_search_by(|v| v.total_cmp(&d)) {
        Ok(i) => i.min(pts.len().saturating_sub(2)),
        Err(i) => i.saturating_sub(1).min(pts.len().saturating_sub(2)),
    };
    let seg_len = (cum[idx + 1] - cum[idx]).max(1e-6);
    let f = ((d - cum[idx]) / seg_len).clamp(0.0, 1.0);
    let pos = pts[idx] + (pts[idx + 1] - pts[idx]) * f;
    let p_prev = pts[idx.saturating_sub(1)];
    let p_next = pts[(idx + 2).min(pts.len() - 1)];
    let tan = (p_next - p_prev).norm();
    (pos, if tan.len() > 1e-4 { tan } else { Vec3::new(1.0, 0.0, 0.0) })
}

/// Build one stadium (oblong) link in local frame: major axis along `tan`, loop width along `side`, thickness along `binorm`.
fn push_stadium_link(
    mesh: &mut Mesh,
    center: Vec3,
    tan: Vec3,
    side: Vec3,
    binorm: Vec3,
    len: f32,
    width: f32,
    tube_r: f32,
    tube_seg: usize,
) {
    let ry = (width * 0.5).max(tube_r * 1.45);
    let half_straight = ((len * 0.5) - ry).max(tube_r * 0.5);
    let loop_pts = 16usize;
    let mut ring_c = Vec::with_capacity(loop_pts);
    let mut ring_t = Vec::with_capacity(loop_pts);

    // 4 quarters: +tan semicircle (6 pts), -side straight (2 pts), -tan semicircle (6 pts), +side straight (2 pts)
    for k in 0..=6 {
        let a = -std::f32::consts::FRAC_PI_2 + (k as f32 / 6.0) * std::f32::consts::PI;
        let (sa, ca) = a.sin_cos();
        ring_c.push((half_straight + ca * ry, sa * ry));
        ring_t.push((-sa, ca));
    }
    ring_c.push((0.0, ry));
    ring_t.push((-1.0, 0.0));
    for k in 0..=6 {
        let a = std::f32::consts::FRAC_PI_2 + (k as f32 / 6.0) * std::f32::consts::PI;
        let (sa, ca) = a.sin_cos();
        ring_c.push((-half_straight + ca * ry, sa * ry));
        ring_t.push((-sa, ca));
    }
    ring_c.push((0.0, -ry));
    ring_t.push((1.0, 0.0));

    let n_loop = ring_c.len();
    let base_v = mesh.positions.len() as u32;
    for (li, &(lx, ly)) in ring_c.iter().enumerate() {
        let (tx, ty) = ring_t[li];
        // Outward normal in the stadium plane is perpendicular to 2D tangent (tx, ty) -> (ty, -tx)
        let out_2d = (ty, -tx);
        let p_c = center + tan * lx + side * ly;
        let n_inplane = (tan * out_2d.0 + side * out_2d.1).norm();
        let u = li as f32 / n_loop as f32;
        for si in 0..tube_seg {
            let ph = (si as f32 / tube_seg as f32) * TAU;
            let (sp, cp) = ph.sin_cos();
            let nrm = (n_inplane * cp + binorm * sp).norm();
            let pos = p_c + nrm * tube_r;
            mesh.push_vert(pos, nrm, Vec2::new(u, si as f32 / tube_seg as f32));
        }
    }

    for li in 0..n_loop {
        let nl = (li + 1) % n_loop;
        for si in 0..tube_seg {
            let ns = (si + 1) % tube_seg;
            let a = base_v + (li * tube_seg + si) as u32;
            let b = base_v + (nl * tube_seg + si) as u32;
            let c = base_v + (nl * tube_seg + ns) as u32;
            let d = base_v + (li * tube_seg + ns) as u32;
            mesh.push_tri(a, b, c);
            mesh.push_tri(a, c, d);
        }
    }
}

/// DSL: `chain <id> "x0,y0,z0|x1,y1,z1|..." [len=0.26] [w=0.13] [r=0.025] [seg=8] [count=0]`
pub fn make_chain(params: &[String]) -> Mesh {
    let mut ctrl = Vec::new();
    let mut len = 0.26f32;
    let mut width = 0.13f32;
    let mut tube_r = 0.025f32;
    let mut tube_seg = 8usize;
    let mut count_ov = 0usize;

    for (idx, p) in params.iter().enumerate() {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "pts" | "path" | "along" => ctrl = parse_pts(v),
                "len" | "link_len" | "l" => len = v.parse::<f32>().unwrap_or(0.26).clamp(0.04, 4.0),
                "w" | "width" => width = v.parse::<f32>().unwrap_or(0.13).clamp(0.02, 2.0),
                "r" | "thick" | "rad" => tube_r = v.parse::<f32>().unwrap_or(0.025).clamp(0.004, 0.5),
                "seg" | "segs" => tube_seg = v.parse::<usize>().unwrap_or(8).clamp(5, 16),
                "count" | "n" => count_ov = v.parse().unwrap_or(0),
                _ => {}
            }
        } else if idx == 0 {
            ctrl = parse_pts(p);
        }
    }

    if ctrl.len() < 2 {
        ctrl = vec![Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
    }

    let (dense, cum) = sample_dense_curve(&ctrl, 16);
    let total = (*cum.last().unwrap_or(&1.0)).max(1e-4);
    let pitch = (len * 0.66).max(tube_r * 2.4);
    let n_links = if count_ov >= 2 {
        count_ov.min(260)
    } else {
        ((total / pitch).round() as usize).clamp(2, 260)
    };

    let mut mesh = Mesh::new();
    let mut prev_tan = Vec3::new(1.0, 0.0, 0.0);
    let mut prev_side = Vec3::new(0.0, 1.0, 0.0);

    for i in 0..n_links {
        let d = if n_links == 1 {
            total * 0.5
        } else {
            (i as f32 + 0.5) / n_links as f32 * total
        };
        let (pos, tan) = eval_arc(&dense, &cum, d);
        let side = if i == 0 {
            let ref_up = if tan.y.abs() < 0.92 {
                Vec3::new(0.0, 1.0, 0.0)
            } else {
                Vec3::new(1.0, 0.0, 0.0)
            };
            tan.cross(ref_up).norm()
        } else {
            // Parallel-transport previous side vector across tangent change (zero Frenet flip!)
            let axis = prev_tan.cross(tan);
            let sin_a = axis.len();
            let s_rot = if sin_a > 1e-5 {
                let k = axis * (1.0 / sin_a);
                let cos_a = prev_tan.dot(tan).clamp(-1.0, 1.0);
                prev_side * cos_a + k.cross(prev_side) * sin_a + k * (k.dot(prev_side) * (1.0 - cos_a))
            } else {
                prev_side
            };
            (s_rot - tan * s_rot.dot(tan)).norm()
        };
        let binorm = tan.cross(side).norm();
        prev_tan = tan;
        prev_side = side;

        // Alternate 0 / 90 degrees axial roll per consecutive link so links physically interlock!
        let (l_side, l_bin) = if (i & 1) == 0 {
            (side, binorm)
        } else {
            (binorm, -side)
        };
        push_stadium_link(&mut mesh, pos, tan, l_side, l_bin, len, width, tube_r, tube_seg);
    }

    mesh
}
