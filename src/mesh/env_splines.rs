// Living-Map Environment Splines: `road_spline`, `wall_spline`, `fence_spline`
// Smooth Catmull-Rom curves with continuous arc-length longitudinal UVs (zero stretched/boxy maps).

use crate::math::{Mat4, Vec3};
use super::Mesh;

fn eval_catmull_rom(pts: &[Vec3], segs_per_span: usize) -> Vec<Vec3> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let sub = segs_per_span.max(2);
    let mut out = Vec::with_capacity((n - 1) * sub + 1);
    for i in 0..(n - 1) {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(n - 1)];
        for s in 0..sub {
            let t = s as f32 / sub as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let v = (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                * 0.5;
            out.push(v);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn resample_spline_with_arc(pts: &[Vec3], total_segs: usize) -> (Vec<Vec3>, Vec<f32>) {
    if pts.len() < 2 {
        return (pts.to_vec(), vec![0.0; pts.len()]);
    }
    let dense = eval_catmull_rom(pts, 12);
    let mut cum = vec![0.0f32; dense.len()];
    for i in 1..dense.len() {
        cum[i] = cum[i - 1] + (dense[i] - dense[i - 1]).len();
    }
    let total = cum[dense.len() - 1].max(1e-4);
    let n = total_segs.clamp(2, 256);
    let mut out_pts = Vec::with_capacity(n + 1);
    let mut out_arc = Vec::with_capacity(n + 1);
    let mut cursor = 0usize;
    for k in 0..=n {
        let target = total * (k as f32 / n as f32);
        while cursor + 1 < cum.len() && cum[cursor + 1] < target {
            cursor += 1;
        }
        let next = (cursor + 1).min(dense.len() - 1);
        let span = (cum[next] - cum[cursor]).max(1e-6);
        let alpha = ((target - cum[cursor]) / span).clamp(0.0, 1.0);
        out_pts.push(dense[cursor] + (dense[next] - dense[cursor]) * alpha);
        out_arc.push(target);
    }
    (out_pts, out_arc)
}

fn spline_frame(pts: &[Vec3], i: usize) -> (Vec3, Vec3) {
    let prev = pts[i.saturating_sub(1)];
    let next = pts[(i + 1).min(pts.len() - 1)];
    let mut fwd = next - prev;
    fwd.y = 0.0;
    if fwd.len_sq() < 1e-6 {
        fwd = Vec3::new(0.0, 0.0, 1.0);
    } else {
        fwd = fwd.norm();
    }
    let right = Vec3::new(fwd.z, 0.0, -fwd.x).norm();
    (fwd, right)
}

fn push_quad(m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3, uva: [f32; 2], uvb: [f32; 2], uvc: [f32; 2], uvd: [f32; 2]) {
    let n = (b - a).cross(c - a).norm();
    let na = [n.x, n.y, n.z];
    let base = m.positions.len() as u32;
    for &(p, uv) in &[(a, uva), (b, uvb), (c, uvc), (d, uvd)] {
        m.positions.push(p.to_arr());
        m.normals.push(na);
        m.uvs.push(uv);
    }
    m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Build a curved road + optional raised sidewalks/curbs along a Catmull-Rom spline with continuous arc-length UVs.
/// Returns `(road_mesh, optional_curbs_mesh)`.
#[allow(clippy::too_many_arguments)]
pub fn build_road_spline_meshes(
    ctrl_pts: &[Vec3],
    width: f32,
    curb_w: f32,
    curb_h: f32,
    crown: f32,
    segs: usize,
    uv_tile: f32,
    height_fn: Option<&dyn Fn(f32, f32) -> f32>,
) -> (Mesh, Option<Mesh>) {
    let (mut pts, arcs) = resample_spline_with_arc(ctrl_pts, segs);
    if let Some(hf) = height_fn {
        for p in &mut pts {
            p.y = hf(p.x, p.z);
        }
    }
    let hw = (width * 0.5).max(0.2);
    let tile = uv_tile.max(0.25);
    let mut road = Mesh::new();
    let mut curbs = if curb_w > 0.02 && curb_h > 0.01 { Some(Mesh::new()) } else { None };
    let y_lift = 0.025f32;

    for i in 0..pts.len().saturating_sub(1) {
        let (_, r0) = spline_frame(&pts, i);
        let (_, r1) = spline_frame(&pts, i + 1);
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let u0 = arcs[i] / tile;
        let u1 = arcs[i + 1] / tile;

        // 2-strip crowned carriageway (left edge -> center crown -> right edge)
        let l0 = p0 - r0 * hw + Vec3::new(0.0, y_lift, 0.0);
        let c0 = p0 + Vec3::new(0.0, y_lift + crown, 0.0);
        let rt0 = p0 + r0 * hw + Vec3::new(0.0, y_lift, 0.0);
        let l1 = p1 - r1 * hw + Vec3::new(0.0, y_lift, 0.0);
        let c1 = p1 + Vec3::new(0.0, y_lift + crown, 0.0);
        let rt1 = p1 + r1 * hw + Vec3::new(0.0, y_lift, 0.0);

        push_quad(&mut road, l0, l1, c1, c0, [u0, 0.0], [u1, 0.0], [u1, 0.5], [u0, 0.5]);
        push_quad(&mut road, c0, c1, rt1, rt0, [u0, 0.5], [u1, 0.5], [u1, 1.0], [u0, 1.0]);

        // Optional raised curbs/sidewalks on left & right shoulders
        if let Some(ref mut cm) = curbs {
            for sign in [-1.0f32, 1.0] {
                let in0 = p0 + r0 * (sign * hw);
                let out0 = p0 + r0 * (sign * (hw + curb_w));
                let in1 = p1 + r1 * (sign * hw);
                let out1 = p1 + r1 * (sign * (hw + curb_w));
                let up = Vec3::new(0.0, y_lift + curb_h, 0.0);
                let base_y = Vec3::new(0.0, y_lift - 0.04, 0.0);
                let (a0, b0, a1, b1) = if sign > 0.0 {
                    (in0 + up, out0 + up, in1 + up, out1 + up)
                } else {
                    (out0 + up, in0 + up, out1 + up, in1 + up)
                };
                // Top sidewalk face
                push_quad(cm, a0, a1, b1, b0, [u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]);
                // Inner curb vertical riser
                if sign > 0.0 {
                    push_quad(cm, in0 + base_y, in1 + base_y, in1 + up, in0 + up, [u0, 0.0], [u1, 0.0], [u1, 0.3], [u0, 0.3]);
                    push_quad(cm, out0 + up, out1 + up, out1 + base_y, out0 + base_y, [u0, 0.3], [u1, 0.3], [u1, 0.0], [u0, 0.0]);
                } else {
                    push_quad(cm, in0 + up, in1 + up, in1 + base_y, in0 + base_y, [u0, 0.3], [u1, 0.3], [u1, 0.0], [u0, 0.0]);
                    push_quad(cm, out0 + base_y, out1 + base_y, out1 + up, out0 + up, [u0, 0.0], [u1, 0.0], [u1, 0.3], [u0, 0.3]);
                }
            }
        }
    }
    road.compute_smooth_normals();
    if let Some(ref mut cm) = curbs {
        cm.compute_smooth_normals();
    }
    (road, curbs)
}

/// Build a curved solid wall along a Catmull-Rom spline with continuous arc-length UVs + optional coping & pillars.
#[allow(clippy::too_many_arguments)]
pub fn build_wall_spline_mesh(
    ctrl_pts: &[Vec3],
    height: f32,
    thick: f32,
    cap_overhang: f32,
    pillars: usize,
    segs: usize,
    uv_tile: f32,
    height_fn: Option<&dyn Fn(f32, f32) -> f32>,
) -> Mesh {
    let (mut pts, arcs) = resample_spline_with_arc(ctrl_pts, segs);
    if let Some(hf) = height_fn {
        for p in &mut pts {
            p.y = hf(p.x, p.z);
        }
    }
    let ht = (thick * 0.5).max(0.05);
    let h = height.max(0.2);
    let tile = uv_tile.max(0.25);
    let v_top = h / tile;
    let mut m = Mesh::new();

    for i in 0..pts.len().saturating_sub(1) {
        let (_, r0) = spline_frame(&pts, i);
        let (_, r1) = spline_frame(&pts, i + 1);
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let u0 = arcs[i] / tile;
        let u1 = arcs[i + 1] / tile;

        let l0b = p0 - r0 * ht;
        let r0b = p0 + r0 * ht;
        let l0t = l0b + Vec3::new(0.0, h, 0.0);
        let r0t = r0b + Vec3::new(0.0, h, 0.0);
        let l1b = p1 - r1 * ht;
        let r1b = p1 + r1 * ht;
        let l1t = l1b + Vec3::new(0.0, h, 0.0);
        let r1t = r1b + Vec3::new(0.0, h, 0.0);

        // Left wall face, Right wall face, Top face
        push_quad(&mut m, l0b, l0t, l1t, l1b, [u0, 0.0], [u0, v_top], [u1, v_top], [u1, 0.0]);
        push_quad(&mut m, r0b, r1b, r1t, r0t, [u0, 0.0], [u1, 0.0], [u1, v_top], [u0, v_top]);
        if cap_overhang > 0.01 {
            let cw = ht + cap_overhang;
            let ch = (cap_overhang * 0.9).clamp(0.06, 0.32);
            let cl0b = p0 - r0 * cw + Vec3::new(0.0, h, 0.0);
            let cr0b = p0 + r0 * cw + Vec3::new(0.0, h, 0.0);
            let cl0t = cl0b + Vec3::new(0.0, ch, 0.0);
            let cr0t = cr0b + Vec3::new(0.0, ch, 0.0);
            let cl1b = p1 - r1 * cw + Vec3::new(0.0, h, 0.0);
            let cr1b = p1 + r1 * cw + Vec3::new(0.0, h, 0.0);
            let cl1t = cl1b + Vec3::new(0.0, ch, 0.0);
            let cr1t = cr1b + Vec3::new(0.0, ch, 0.0);
            push_quad(&mut m, cl0t, cl1t, cr1t, cr0t, [u0, 0.0], [u1, 0.0], [u1, 0.4], [u0, 0.4]);
            push_quad(&mut m, cl0b, cl0t, cl1t, cl1b, [u0, 0.0], [u0, 0.2], [u1, 0.2], [u1, 0.0]);
            push_quad(&mut m, cr0b, cr1b, cr1t, cr0t, [u0, 0.0], [u1, 0.0], [u1, 0.2], [u0, 0.2]);
        } else {
            push_quad(&mut m, l0t, l1t, r1t, r0t, [u0, 0.0], [u1, 0.0], [u1, 0.3], [u0, 0.3]);
        }
    }
    // End caps
    if pts.len() >= 2 {
        let (_, r_first) = spline_frame(&pts, 0);
        let p = pts[0];
        push_quad(
            &mut m,
            p - r_first * ht,
            p + r_first * ht,
            p + r_first * ht + Vec3::new(0.0, h, 0.0),
            p - r_first * ht + Vec3::new(0.0, h, 0.0),
            [0.0, 0.0], [0.3, 0.0], [0.3, v_top], [0.0, v_top],
        );
        let last = pts.len() - 1;
        let (_, r_last) = spline_frame(&pts, last);
        let pe = pts[last];
        push_quad(
            &mut m,
            pe + r_last * ht,
            pe - r_last * ht,
            pe - r_last * ht + Vec3::new(0.0, h, 0.0),
            pe + r_last * ht + Vec3::new(0.0, h, 0.0),
            [0.0, 0.0], [0.3, 0.0], [0.3, v_top], [0.0, v_top],
        );
    }
    // Optional evenly spaced buttress pillars along the wall spline
    if pillars >= 2 && pts.len() >= 2 {
        let pw = thick * 1.45;
        let ph = h + cap_overhang.max(0.12) * 1.5;
        let base_post = super::primitives::make_box(pw, ph, pw, 1);
        for k in 0..pillars {
            let frac = k as f32 / (pillars - 1) as f32;
            let idx = ((frac * (pts.len() - 1) as f32).round() as usize).min(pts.len() - 1);
            let (fwd, _) = spline_frame(&pts, idx);
            let yaw = fwd.x.atan2(fwd.z).to_degrees();
            let p = pts[idx];
            let mut post = base_post.clone();
            post.transform(Mat4::from_trs([p.x, p.y + ph * 0.5, p.z], [0.0, yaw, 0.0], [1.0, 1.0, 1.0]));
            m.merge(&post);
        }
    }
    m.compute_smooth_normals();
    m
}

/// Build a curved fence/railing along a Catmull-Rom spline with evenly spaced posts & continuous rails.
#[allow(clippy::too_many_arguments)]
pub fn build_fence_spline_mesh(
    ctrl_pts: &[Vec3],
    height: f32,
    post_step: f32,
    rails: usize,
    post_r: f32,
    rail_h: f32,
    segs: usize,
    uv_tile: f32,
    height_fn: Option<&dyn Fn(f32, f32) -> f32>,
) -> Mesh {
    let (mut pts, arcs) = resample_spline_with_arc(ctrl_pts, segs);
    if let Some(hf) = height_fn {
        for p in &mut pts {
            p.y = hf(p.x, p.z);
        }
    }
    let h = height.max(0.3);
    let pr = post_r.clamp(0.02, 0.5);
    let rh = rail_h.clamp(0.02, 0.4);
    let rw = (pr * 0.65).max(0.02);
    let tile = uv_tile.max(0.25);
    let n_rails = rails.clamp(1, 5);
    let mut m = Mesh::new();

    // 1. Horizontal curved rails with continuous arc-length UVs
    for ri in 0..n_rails {
        let frac = if n_rails == 1 { 0.72 } else { 0.34 + 0.54 * (ri as f32 / (n_rails - 1) as f32) };
        let ry = h * frac;
        for i in 0..pts.len().saturating_sub(1) {
            let (_, r0) = spline_frame(&pts, i);
            let (_, r1) = spline_frame(&pts, i + 1);
            let p0 = pts[i] + Vec3::new(0.0, ry, 0.0);
            let p1 = pts[i + 1] + Vec3::new(0.0, ry, 0.0);
            let u0 = arcs[i] / tile;
            let u1 = arcs[i + 1] / tile;
            let hy = rh * 0.5;
            let l0b = p0 - r0 * rw - Vec3::new(0.0, hy, 0.0);
            let l0t = p0 - r0 * rw + Vec3::new(0.0, hy, 0.0);
            let r0b = p0 + r0 * rw - Vec3::new(0.0, hy, 0.0);
            let r0t = p0 + r0 * rw + Vec3::new(0.0, hy, 0.0);
            let l1b = p1 - r1 * rw - Vec3::new(0.0, hy, 0.0);
            let l1t = p1 - r1 * rw + Vec3::new(0.0, hy, 0.0);
            let r1b = p1 + r1 * rw - Vec3::new(0.0, hy, 0.0);
            let r1t = p1 + r1 * rw + Vec3::new(0.0, hy, 0.0);
            push_quad(&mut m, l0b, l0t, l1t, l1b, [u0, 0.0], [u0, 1.0], [u1, 1.0], [u1, 0.0]);
            push_quad(&mut m, r0b, r1b, r1t, r0t, [u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]);
            push_quad(&mut m, l0t, l1t, r1t, r0t, [u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]);
            push_quad(&mut m, r0b, r1b, l1b, l0b, [u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]);
        }
    }

    // 2. Vertical posts placed every `post_step` along arc length
    let total_arc = arcs.last().copied().unwrap_or(0.0);
    let step = post_step.max(0.35);
    let post_cnt = ((total_arc / step).ceil() as usize + 1).clamp(2, 128);
    let base_post = super::primitives::make_box(pr * 2.0, h * 1.04, pr * 2.0, 1);
    for k in 0..post_cnt {
        let target_a = if post_cnt <= 1 { 0.0 } else { total_arc * (k as f32 / (post_cnt - 1) as f32) };
        let idx = arcs.partition_point(|&a| a < target_a).min(pts.len() - 1);
        let (fwd, _) = spline_frame(&pts, idx);
        let yaw = fwd.x.atan2(fwd.z).to_degrees();
        let p = pts[idx];
        let mut post = base_post.clone();
        post.transform(Mat4::from_trs([p.x, p.y + h * 0.52, p.z], [0.0, yaw, 0.0], [1.0, 1.0, 1.0]));
        m.merge(&post);
    }

    m.compute_smooth_normals();
    m
}
