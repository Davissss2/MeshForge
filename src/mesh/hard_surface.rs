// AAA Hard-Surface & Sculpting Tools:
// - Multi-segment rounded bevel (`bevel_round`)
// - Panel-line groove cutter (`panel_cut`)
// - Symmetry clip + center weld (`symmetry_clip`)
// - 3D Spline Curve Deform (`curve_deform`)
// - Surface Shrinkwrap projection (`shrinkwrap_onto`)
// - Continuous 3D Sculpt Stroke (`sculpt_stroke`: clay/crease/flatten/pinch/inflate/smooth)

use std::collections::HashMap;

use crate::math::{Mat4, Vec2, Vec3};
use super::Mesh;

#[inline]
fn q3(p: [f32; 3], scale: f32) -> (i32, i32, i32) {
    ((p[0] * scale).round() as i32, (p[1] * scale).round() as i32, (p[2] * scale).round() as i32)
}

/// Multi-segment rounded hard-surface bevel: delegates to smooth mitered circular-arc profile bevel + weighted normals.
pub fn bevel_round(mesh: &mut Mesh, width: f32, segments: u32, crease_deg: f32) {
    super::bevel::bevel_mesh_edges_round(mesh, width, segments, crease_deg);
}

/// Splits all triangles straddling the axis-aligned plane `p[ax] == plane_c` cleanly,
/// caching edge-intersection vertices so adjacent faces remain watertight with zero T-junctions.
fn slice_mesh_by_axis_plane(mesh: &mut Mesh, ax: usize, plane_c: f32) {
    if mesh.indices.len() < 3 { return; }
    let eps = 1e-5f32;
    let has_col = mesh.colors.len() == mesh.positions.len();
    let mut out_pos = mesh.positions.clone();
    let mut out_nrm = mesh.normals.clone();
    if out_nrm.len() != out_pos.len() {
        out_nrm.resize(out_pos.len(), [0.0, 1.0, 0.0]);
    }
    let mut out_uv = mesh.uvs.clone();
    if out_uv.len() != out_pos.len() {
        out_uv.resize(out_pos.len(), [0.0, 0.0]);
    }
    let mut out_col = if has_col { mesh.colors.clone() } else { Vec::new() };
    let mut out_idx: Vec<u32> = Vec::with_capacity(mesh.indices.len() + 64);
    let mut split_cache: HashMap<(u32, u32), u32> = HashMap::new();

    for tri in mesh.indices.chunks_exact(3) {
        let idx = [tri[0], tri[1], tri[2]];
        let i0 = idx[0] as usize;
        let i1 = idx[1] as usize;
        let i2 = idx[2] as usize;
        if i0 >= out_pos.len() || i1 >= out_pos.len() || i2 >= out_pos.len() { continue; }
        let s = [
            out_pos[i0][ax] - plane_c,
            out_pos[i1][ax] - plane_c,
            out_pos[i2][ax] - plane_c,
        ];
        let cls = [
            if s[0] < -eps { -1i8 } else if s[0] > eps { 1 } else { 0 },
            if s[1] < -eps { -1i8 } else if s[1] > eps { 1 } else { 0 },
            if s[2] < -eps { -1i8 } else if s[2] > eps { 1 } else { 0 },
        ];
        let has_neg = cls[0] < 0 || cls[1] < 0 || cls[2] < 0;
        let has_pos = cls[0] > 0 || cls[1] > 0 || cls[2] > 0;
        if !has_neg || !has_pos {
            out_idx.extend_from_slice(&idx);
            continue;
        }

        let mut neg_poly = [0u32; 4];
        let mut pos_poly = [0u32; 4];
        let mut n_neg = 0usize;
        let mut n_pos = 0usize;

        for k in 0..3 {
            let kn = (k + 1) % 3;
            let vi = idx[k];
            let vj = idx[kn];
            if cls[k] <= 0 && n_neg < 4 {
                neg_poly[n_neg] = vi;
                n_neg += 1;
            }
            if cls[k] >= 0 && n_pos < 4 {
                pos_poly[n_pos] = vi;
                n_pos += 1;
            }
            if cls[k] * cls[kn] < 0 {
                let (lo, hi) = if vi < vj { (vi, vj) } else { (vj, vi) };
                let mid = *split_cache.entry((lo, hi)).or_insert_with(|| {
                    let u = lo as usize;
                    let v = hi as usize;
                    let su = out_pos[u][ax] - plane_c;
                    let sv = out_pos[v][ax] - plane_c;
                    let t = (su / (su - sv)).clamp(0.0, 1.0);
                    let mut ip = [
                        out_pos[u][0] + (out_pos[v][0] - out_pos[u][0]) * t,
                        out_pos[u][1] + (out_pos[v][1] - out_pos[u][1]) * t,
                        out_pos[u][2] + (out_pos[v][2] - out_pos[u][2]) * t,
                    ];
                    ip[ax] = plane_c;
                    let nu = Vec3::from_arr(out_nrm[u]);
                    let nv = Vec3::from_arr(out_nrm[v]);
                    let inrm = (nu * (1.0 - t) + nv * t).norm().to_arr();
                    let iuv = [
                        out_uv[u][0] + (out_uv[v][0] - out_uv[u][0]) * t,
                        out_uv[u][1] + (out_uv[v][1] - out_uv[u][1]) * t,
                    ];
                    let new_id = out_pos.len() as u32;
                    out_pos.push(ip);
                    out_nrm.push(inrm);
                    out_uv.push(iuv);
                    if has_col {
                        let cu = out_col[u];
                        let cv = out_col[v];
                        out_col.push([
                            cu[0] + (cv[0] - cu[0]) * t,
                            cu[1] + (cv[1] - cu[1]) * t,
                            cu[2] + (cv[2] - cu[2]) * t,
                            cu[3] + (cv[3] - cu[3]) * t,
                        ]);
                    }
                    new_id
                });
                if n_neg < 4 { neg_poly[n_neg] = mid; n_neg += 1; }
                if n_pos < 4 { pos_poly[n_pos] = mid; n_pos += 1; }
            }
        }

        if n_neg >= 3 {
            out_idx.extend_from_slice(&[neg_poly[0], neg_poly[1], neg_poly[2]]);
            if n_neg == 4 {
                out_idx.extend_from_slice(&[neg_poly[0], neg_poly[2], neg_poly[3]]);
            }
        }
        if n_pos >= 3 {
            out_idx.extend_from_slice(&[pos_poly[0], pos_poly[1], pos_poly[2]]);
            if n_pos == 4 {
                out_idx.extend_from_slice(&[pos_poly[0], pos_poly[2], pos_poly[3]]);
            }
        }
    }

    mesh.positions = out_pos;
    mesh.normals = out_nrm;
    mesh.uvs = out_uv;
    mesh.indices = out_idx;
    if has_col {
        mesh.colors = out_col;
    }
}

/// Cuts a crisp recessed hard-surface panel groove along an axis plane (`x`, `y`, or `z` at `coord`).
/// Performs true topology-cutting plane slicing along outer rims and inner floor walls so exact
/// edge loops lie along the beveled groove walls with zero sawtooth artifacts.
pub fn panel_cut(mesh: &mut Mesh, axis: &str, coord: f32, width: f32, depth: f32) {
    if mesh.positions.is_empty() || mesh.indices.len() < 3 { return; }
    let ax = match axis { "x" => 0, "z" => 2, _ => 1 };
    let half_w = width.abs().max(0.004) * 0.5;
    let inner_w = half_w * 0.55;
    let d = depth.clamp(-0.25, 0.25);

    let (mn, mx) = mesh.bounds();
    if mx.to_arr()[ax] < coord - half_w || mn.to_arr()[ax] > coord + half_w {
        return;
    }

    // Compute spatially-welded smooth surface normals before slicing so hard corners recess coherently without tearing
    let mut welded_n: HashMap<(i32, i32, i32), Vec3> = HashMap::with_capacity(mesh.positions.len());
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() { continue; }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let fnrm = (p1 - p0).cross(p2 - p0);
        for &vi in &[i0, i1, i2] {
            let entry = welded_n.entry(q3(mesh.positions[vi], 2000.0)).or_insert(Vec3::ZERO);
            *entry = *entry + fnrm;
        }
    }
    mesh.normals.resize(mesh.positions.len(), [0.0, 1.0, 0.0]);
    for i in 0..mesh.positions.len() {
        let n = welded_n
            .get(&q3(mesh.positions[i], 2000.0))
            .copied()
            .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        mesh.normals[i] = if n.len_sq() > 1e-10 { n.norm().to_arr() } else { [0.0, 1.0, 0.0] };
    }

    // Slice exact edge loops along outer groove rims and inner beveled groove floor walls
    for plane_c in [coord - half_w, coord - inner_w, coord + inner_w, coord + half_w] {
        slice_mesh_by_axis_plane(mesh, ax, plane_c);
    }

    // Recess beveled groove wall & floor vertices smoothly along local welded normals
    let wall_span = (half_w - inner_w).max(1e-5);
    for i in 0..mesh.positions.len() {
        let dist = (mesh.positions[i][ax] - coord).abs();
        if dist < half_w - 1e-5 {
            let factor = if dist <= inner_w + 1e-5 {
                1.0
            } else {
                ((half_w - dist) / wall_span).clamp(0.0, 1.0)
            };
            let n = Vec3::from_arr(mesh.normals[i]).norm();
            mesh.positions[i][0] -= n.x * d * factor;
            mesh.positions[i][1] -= n.y * d * factor;
            mesh.positions[i][2] -= n.z * d * factor;
        }
    }
    super::bevel::compute_weighted_normals(mesh, 32.0);
}

/// Clips mesh to positive half-space (`p[ax] >= 0`), mirrors across `p[ax] = 0`, and welds center seam.
pub fn symmetry_clip(mesh: &mut Mesh, axis: &str) {
    if mesh.indices.len() < 3 { return; }
    let ax = match axis { "y" => 1, "z" => 2, _ => 0 };
    let has_col = mesh.colors.len() == mesh.positions.len();

    let mut pos = Vec::new();
    let mut uvs = Vec::new();
    let mut cols = Vec::new();
    let mut tris: Vec<[u32; 3]> = Vec::new();

    // Keep & clip triangles against p[ax] >= 0
    for tri in mesh.indices.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let p = [mesh.positions[i0], mesh.positions[i1], mesh.positions[i2]];
        let u = [
            mesh.uvs.get(i0).copied().unwrap_or([0.0, 0.0]),
            mesh.uvs.get(i1).copied().unwrap_or([0.0, 0.0]),
            mesh.uvs.get(i2).copied().unwrap_or([0.0, 0.0]),
        ];
        let c = [
            if has_col { mesh.colors[i0] } else { [1.0; 4] },
            if has_col { mesh.colors[i1] } else { [1.0; 4] },
            if has_col { mesh.colors[i2] } else { [1.0; 4] },
        ];
        let d = [p[0][ax], p[1][ax], p[2][ax]];
        let inside = [d[0] >= -1e-4, d[1] >= -1e-4, d[2] >= -1e-4];
        let cnt = inside.iter().filter(|&&b| b).count();
        if cnt == 0 { continue; }
        let mut poly_p: Vec<[f32; 3]> = Vec::with_capacity(4);
        let mut poly_u: Vec<[f32; 2]> = Vec::with_capacity(4);
        let mut poly_c: Vec<[f32; 4]> = Vec::with_capacity(4);
        for k in 0..3 {
            let kn = (k + 1) % 3;
            if inside[k] {
                let mut pp = p[k];
                if pp[ax].abs() < 1e-4 { pp[ax] = 0.0; }
                poly_p.push(pp);
                poly_u.push(u[k]);
                poly_c.push(c[k]);
            }
            if inside[k] != inside[kn] {
                let t = (d[k] / (d[k] - d[kn])).clamp(0.0, 1.0);
                let mut ip = [
                    p[k][0] + (p[kn][0] - p[k][0]) * t,
                    p[k][1] + (p[kn][1] - p[k][1]) * t,
                    p[k][2] + (p[kn][2] - p[k][2]) * t,
                ];
                ip[ax] = 0.0;
                let iu = [u[k][0] + (u[kn][0] - u[k][0]) * t, u[k][1] + (u[kn][1] - u[k][1]) * t];
                let ic = [
                    c[k][0] + (c[kn][0] - c[k][0]) * t,
                    c[k][1] + (c[kn][1] - c[k][1]) * t,
                    c[k][2] + (c[kn][2] - c[k][2]) * t,
                    c[k][3] + (c[kn][3] - c[k][3]) * t,
                ];
                poly_p.push(ip);
                poly_u.push(iu);
                poly_c.push(ic);
            }
        }
        if poly_p.len() >= 3 {
            let base = pos.len() as u32;
            for k in 0..poly_p.len() {
                pos.push(poly_p[k]);
                uvs.push(poly_u[k]);
                if has_col { cols.push(poly_c[k]); }
            }
            for k in 1..(poly_p.len() - 1) {
                tris.push([base, base + k as u32, base + k as u32 + 1]);
            }
        }
    }

    // Build welded positive + mirrored half
    let mut out = Mesh::new();
    let mut weld_map: HashMap<((i32, i32, i32), (i32, i32)), u32> = HashMap::new();
    let push_w = |out: &mut Mesh, weld_map: &mut HashMap<((i32, i32, i32), (i32, i32)), u32>, p: [f32; 3], uv: [f32; 2], col: Option<[f32; 4]>| -> u32 {
        let key = (q3(p, 2000.0), ((uv[0] * 1000.0).round() as i32, (uv[1] * 1000.0).round() as i32));
        if let Some(&id) = weld_map.get(&key) {
            return id;
        }
        let id = out.positions.len() as u32;
        out.push_vert(Vec3::from_arr(p), Vec3::new(0.0, 1.0, 0.0), Vec2::new(uv[0], uv[1]));
        if let Some(c) = col { out.colors.push(c); }
        weld_map.insert(key, id);
        id
    };

    for &[a, b, c] in &tris {
        let ia = push_w(&mut out, &mut weld_map, pos[a as usize], uvs[a as usize], has_col.then(|| cols[a as usize]));
        let ib = push_w(&mut out, &mut weld_map, pos[b as usize], uvs[b as usize], has_col.then(|| cols[b as usize]));
        let ic = push_w(&mut out, &mut weld_map, pos[c as usize], uvs[c as usize], has_col.then(|| cols[c as usize]));
        if ia != ib && ib != ic && ic != ia { out.push_tri(ia, ib, ic); }

        let mut ma = pos[a as usize]; ma[ax] = -ma[ax];
        let mut mb = pos[b as usize]; mb[ax] = -mb[ax];
        let mut mc = pos[c as usize]; mc[ax] = -mc[ax];
        let ima = push_w(&mut out, &mut weld_map, ma, uvs[a as usize], has_col.then(|| cols[a as usize]));
        let imb = push_w(&mut out, &mut weld_map, mb, uvs[b as usize], has_col.then(|| cols[b as usize]));
        let imc = push_w(&mut out, &mut weld_map, mc, uvs[c as usize], has_col.then(|| cols[c as usize]));
        // Flipped winding for mirrored side
        if ima != imb && imb != imc && imc != ima { out.push_tri(ima, imc, imb); }
    }
    out.compute_autosmooth_normals(40.0);
    *mesh = out;
}

/// Deform a mesh along a 3D polyline/Catmull-Rom curve using parallel-transport frames (`axis` mapped to arc length).
pub fn curve_deform(mesh: &mut Mesh, ctrl: &[Vec3], axis: &str, twist_deg: f32) {
    if ctrl.len() < 2 || mesh.positions.is_empty() { return; }
    // Sample curve densely with arc-length parameterization
    let samples = (ctrl.len() * 12).clamp(24, 256);
    let mut pts = Vec::with_capacity(samples + 1);
    let mut cum_len = Vec::with_capacity(samples + 1);
    let n_seg = ctrl.len() - 1;
    let mut acc = 0.0f32;
    for i in 0..=samples {
        let u = (i as f32 / samples as f32) * n_seg as f32;
        let seg = (u.floor() as usize).min(n_seg - 1);
        let t = (u - seg as f32).clamp(0.0, 1.0);
        let p0 = ctrl[seg.saturating_sub(1)];
        let p1 = ctrl[seg];
        let p2 = ctrl[(seg + 1).min(n_seg)];
        let p3 = ctrl[(seg + 2).min(n_seg)];
        let t2 = t * t;
        let t3 = t2 * t;
        let pt = ((p1 * 2.0) + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
            + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3) * 0.5;
        if let Some(&prev) = pts.last() {
            acc += (pt - prev).len();
        }
        pts.push(pt);
        cum_len.push(acc);
    }
    let total_len = acc.max(1e-4);

    // Build parallel-transport frames (tangent, normal, binormal)
    let mut tangents = Vec::with_capacity(pts.len());
    let mut normals = Vec::with_capacity(pts.len());
    let mut binormals = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        let a = pts[i.saturating_sub(1)];
        let b = pts[(i + 1).min(pts.len() - 1)];
        tangents.push((b - a).norm());
    }
    let up0 = if tangents[0].y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let mut n_cur = up0.cross(tangents[0]).norm();
    let mut b_cur = tangents[0].cross(n_cur).norm();
    normals.push(n_cur);
    binormals.push(b_cur);
    for i in 1..pts.len() {
        let t_prev = tangents[i - 1];
        let t_cur = tangents[i];
        let v = t_prev.cross(t_cur);
        let s = v.len();
        if s > 1e-5 {
            let ax = v * (1.0 / s);
            let ang = t_prev.dot(t_cur).clamp(-1.0, 1.0).acos();
            let (sa, ca) = ang.sin_cos();
            let rot = |w: Vec3| w * ca + ax.cross(w) * sa + ax * (ax.dot(w) * (1.0 - ca));
            n_cur = rot(n_cur).norm();
            b_cur = t_cur.cross(n_cur).norm();
        }
        normals.push(n_cur);
        binormals.push(b_cur);
    }

    let (mn, mx) = mesh.bounds();
    let c = (mn + mx) * 0.5;
    let ax = match axis { "x" => 0, "y" => 1, _ => 2 };
    let lo = mn.to_arr()[ax];
    let span = (mx.to_arr()[ax] - lo).max(1e-4);
    let twist_rad = twist_deg.to_radians();

    for p in &mut mesh.positions {
        let frac = ((p[ax] - lo) / span).clamp(0.0, 1.0);
        let target_s = frac * total_len;
        let idx = cum_len.partition_point(|&l| l < target_s).min(pts.len() - 1);
        let i0 = idx.saturating_sub(1);
        let seg_l = (cum_len[idx] - cum_len[i0]).max(1e-6);
        let f = if idx == i0 { 0.0 } else { ((target_s - cum_len[i0]) / seg_l).clamp(0.0, 1.0) };
        let origin = pts[i0] * (1.0 - f) + pts[idx] * f;
        let mut n = (normals[i0] * (1.0 - f) + normals[idx] * f).norm();
        let mut b = (binormals[i0] * (1.0 - f) + binormals[idx] * f).norm();
        if twist_rad.abs() > 1e-4 {
            let (st, ct) = (frac * twist_rad).sin_cos();
            let nn = n * ct + b * st;
            let nb = b * ct - n * st;
            n = nn;
            b = nb;
        }
        let (u_off, v_off) = match ax {
            0 => (p[2] - c.z, p[1] - c.y),
            1 => (p[0] - c.x, p[2] - c.z),
            _ => (p[0] - c.x, p[1] - c.y),
        };
        let np = origin + n * u_off + b * v_off;
        *p = np.to_arr();
    }
    mesh.compute_autosmooth_normals(42.0);
}

#[derive(Clone, Copy)]
struct SyncPosPtr(*mut [f32; 3]);
unsafe impl Send for SyncPosPtr {}
unsafe impl Sync for SyncPosPtr {}
impl SyncPosPtr {
    #[inline]
    fn ptr(self) -> *mut [f32; 3] { self.0 }
}

/// Projects every vertex of `src_mesh` tightly onto the nearest surface triangle of `target_mesh` + outward `offset`
/// using BVH nearest-triangle acceleration.
pub fn shrinkwrap_onto(src: &mut Mesh, src_wm: Mat4, target: &Mesh, target_wm: Mat4, offset: f32) {
    if src.positions.is_empty() || target.indices.len() < 3 { return; }
    let inv_src = src_wm.inverse();
    let bvh = super::bvh_bake::SimpleBvh::from_mesh_transformed(target, target_wm);
    let vn = src.positions.len();
    let bvh_ref = &bvh;

    if vn >= 512 {
        let pos_ptr = SyncPosPtr(src.positions.as_mut_ptr());
        crate::pool::parallel_chunks(vn, 128, |start, end| {
            let base = pos_ptr.ptr();
            for i in start..end {
                // SAFETY: Each (start..end) chunk owns a strictly disjoint vertex range.
                let wp = unsafe { src_wm.transform_point(Vec3::from_arr(*base.add(i))) };
                if let Some((best_pt, best_n, _)) = bvh_ref.nearest_point(wp) {
                    let shifted = best_pt + best_n * offset;
                    unsafe { *base.add(i) = inv_src.transform_point(shifted).to_arr(); }
                }
            }
        });
    } else {
        for p in &mut src.positions {
            let wp = src_wm.transform_point(Vec3::from_arr(*p));
            if let Some((best_pt, best_n, _)) = bvh_ref.nearest_point(wp) {
                let shifted = best_pt + best_n * offset;
                *p = inv_src.transform_point(shifted).to_arr();
            }
        }
    }
    src.compute_autosmooth_normals(42.0);
}

#[inline]
fn sculpt_cell(p: Vec3, inv_cell: f32) -> (i32, i32, i32) {
    (
        (p.x * inv_cell).floor() as i32,
        (p.y * inv_cell).floor() as i32,
        (p.z * inv_cell).floor() as i32,
    )
}

/// Continuous 3D Sculpt Stroke (`clay|crease|flatten|pinch|inflate|smooth`) along a polyline path with optional X symmetry.
pub fn sculpt_stroke(
    mesh: &mut Mesh,
    mode: &str,
    path: &[Vec3],
    radius: f32,
    strength: f32,
    sym_x: bool,
) {
    if path.is_empty() || mesh.positions.is_empty() { return; }
    if mesh.normals.len() != mesh.positions.len() {
        mesh.compute_smooth_normals();
    }
    let r = radius.max(0.01);
    let r2 = r * r;
    // Dense dab samples along stroke path
    let mut dabs: Vec<Vec3> = Vec::new();
    if path.len() == 1 {
        dabs.push(path[0]);
    } else {
        for w in path.windows(2) {
            let seg = (w[1] - w[0]).len();
            let steps = ((seg / (r * 0.35)).ceil() as usize).clamp(1, 32);
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                dabs.push(w[0] * (1.0 - t) + w[1] * t);
            }
        }
    }
    if sym_x {
        let orig_len = dabs.len();
        for i in 0..orig_len {
            let p = dabs[i];
            if p.x.abs() > 1e-3 {
                dabs.push(Vec3::new(-p.x, p.y, p.z));
            }
        }
    }
    let step_s = strength / (dabs.len() as f32).sqrt().max(1.0);
    let mlow = mode.to_lowercase();
    let needs_plane = matches!(mlow.as_str(), "flatten" | "clay" | "smooth");

    // 1. Stroke-wide spatial AABB pre-filter (skips vertices far outside the stroke volume!)
    let mut s_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut s_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &c in &dabs {
        s_min = s_min.min(c);
        s_max = s_max.max(c);
    }
    let pad = r + strength.abs() * 1.5;
    s_min = s_min - Vec3::new(pad, pad, pad);
    s_max = s_max + Vec3::new(pad, pad, pad);

    let mut active_verts: Vec<usize> = Vec::new();
    for (i, p) in mesh.positions.iter().enumerate() {
        if p[0] >= s_min.x && p[0] <= s_max.x
            && p[1] >= s_min.y && p[1] <= s_max.y
            && p[2] >= s_min.z && p[2] <= s_max.z
        {
            active_verts.push(i);
        }
    }
    if active_verts.is_empty() { return; }

    // 2. Uniform spatial hash grid over active vertices for O(1) amortized dab queries on dense meshes
    let use_grid = active_verts.len() > 128 && dabs.len() > 1;
    let inv_cell = 1.0 / r;
    let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    let mut active_cells: Vec<(i32, i32, i32)> = Vec::new();
    if use_grid {
        grid.reserve(active_verts.len());
        active_cells.reserve(active_verts.len());
        for (ai, &vi) in active_verts.iter().enumerate() {
            let ck = sculpt_cell(Vec3::from_arr(mesh.positions[vi]), inv_cell);
            grid.entry(ck).or_default().push(ai);
            active_cells.push(ck);
        }
    }

    let mut hit_buf: Vec<(usize, f32)> = Vec::with_capacity(128);
    for &center in &dabs {
        hit_buf.clear();
        if use_grid {
            let (cx, cy, cz) = sculpt_cell(center, inv_cell);
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if let Some(bucket) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                            for &ai in bucket {
                                let vi = active_verts[ai];
                                let vp = Vec3::from_arr(mesh.positions[vi]);
                                let d2 = (vp - center).len_sq();
                                if d2 < r2 {
                                    hit_buf.push((ai, d2));
                                }
                            }
                        }
                    }
                }
            }
        } else {
            for (ai, &vi) in active_verts.iter().enumerate() {
                let vp = Vec3::from_arr(mesh.positions[vi]);
                if (vp.x - center.x).abs() > r || (vp.y - center.y).abs() > r || (vp.z - center.z).abs() > r {
                    continue;
                }
                let d2 = (vp - center).len_sq();
                if d2 < r2 {
                    hit_buf.push((ai, d2));
                }
            }
        }
        if hit_buf.is_empty() { continue; }

        // Compute local plane for flatten/clay/smooth using only hit vertices
        let mut avg_p = Vec3::ZERO;
        let mut avg_n = Vec3::ZERO;
        let mut w_sum = 0.0f32;
        if needs_plane {
            for &(ai, d2) in &hit_buf {
                let vi = active_verts[ai];
                let vp = Vec3::from_arr(mesh.positions[vi]);
                let w = 1.0 - (d2 / r2).sqrt();
                avg_p = avg_p + vp * w;
                avg_n = avg_n + Vec3::from_arr(mesh.normals[vi]) * w;
                w_sum += w;
            }
            if w_sum > 1e-5 {
                avg_p = avg_p * (1.0 / w_sum);
                avg_n = avg_n.norm();
            }
        }
        for &(ai, d2) in &hit_buf {
            let vi = active_verts[ai];
            let vp = Vec3::from_arr(mesh.positions[vi]);
            let t = 1.0 - (d2 / r2).sqrt();
            let falloff = t * t * (3.0 - 2.0 * t);
            let vn = Vec3::from_arr(mesh.normals[vi]);
            let np = match mlow.as_str() {
                "crease" => {
                    // Pinch inward + carve sharp furrow
                    let pinch = (center - vp) * (falloff * step_s * 0.45);
                    vp + pinch - vn * (falloff * falloff * step_s * 0.9)
                }
                "pinch" => vp + (center - vp) * (falloff * step_s * 0.65),
                "flatten" => {
                    let dist_pl = (vp - avg_p).dot(avg_n);
                    vp - avg_n * (dist_pl * falloff * (step_s * 2.0).clamp(0.0, 0.95))
                }
                "clay" => {
                    // Build up toward offset plane along average normal
                    let target_plane = avg_p + avg_n * (r * 0.22);
                    let dist_pl = (target_plane - vp).dot(avg_n);
                    vp + avg_n * (dist_pl.max(0.0) * falloff * (step_s * 2.5).clamp(0.0, 0.9))
                }
                "smooth" => vp + (avg_p - vp) * (falloff * (step_s * 1.5).clamp(0.0, 0.7)),
                _ => vp + vn * (falloff * step_s), // inflate
            };
            mesh.positions[vi] = np.to_arr();
            if use_grid {
                let new_ck = sculpt_cell(np, inv_cell);
                let old_ck = active_cells[ai];
                if new_ck != old_ck {
                    if let Some(old_b) = grid.get_mut(&old_ck) {
                        if let Some(pos) = old_b.iter().position(|&x| x == ai) {
                            old_b.swap_remove(pos);
                        }
                    }
                    grid.entry(new_ck).or_default().push(ai);
                    active_cells[ai] = new_ck;
                }
            }
        }
    }
    mesh.compute_smooth_normals();
}

/// Builds a subdivided surface-conforming decal mesh projected onto `target` via `SimpleBvh` raycasting
/// and shifted outward along the hit surface normal by `offset` (zero Z-fighting on curved geometry).
pub fn build_projected_decal_mesh(
    target: &Mesh,
    target_xform: Mat4,
    origin: Vec3,
    dir: Vec3,
    size: f32,
    offset: f32,
) -> Mesh {
    let ray_dir = if dir.len_sq() > 1e-8 { dir.norm() } else { Vec3::new(0.0, -1.0, 0.0) };
    let ref_up = if ray_dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let right = ref_up.cross(ray_dir).norm();
    let up = ray_dir.cross(right).norm();
    let half = size.abs().max(0.02) * 0.5;
    let off = offset.clamp(0.0005, 0.1);

    let segs = 12usize;
    let stride = segs + 1;
    let mut grid_pos = vec![Vec3::ZERO; stride * stride];
    let mut grid_nrm = vec![-ray_dir; stride * stride];
    let mut grid_hit = vec![false; stride * stride];

    if !target.positions.is_empty() && target.indices.len() >= 3 {
        let bvh = super::bvh_bake::SimpleBvh::from_mesh_transformed(target, target_xform);
        let back = (size.abs() * 2.0).max(1.5);
        let max_cast = (size.abs() * 8.0).max(12.0);
        for iy in 0..=segs {
            let v = iy as f32 / segs as f32;
            let dv = (v - 0.5) * 2.0 * half;
            for ix in 0..=segs {
                let u = ix as f32 / segs as f32;
                let du = (u - 0.5) * 2.0 * half;
                let gp = origin + right * du + up * dv;
                let hit = bvh
                    .intersect_normal(gp - ray_dir * back, ray_dir, back + max_cast)
                    .map(|(ht, hn)| ((gp - ray_dir * back) + ray_dir * ht, hn))
                    .or_else(|| {
                        bvh.intersect_normal(gp + ray_dir * back, -ray_dir, back + max_cast)
                            .map(|(ht, hn)| ((gp + ray_dir * back) - ray_dir * ht, hn))
                    });
                if let Some((hp, mut hn)) = hit {
                    if hn.dot(ray_dir) > 0.0 {
                        hn = -hn;
                    }
                    let idx = iy * stride + ix;
                    grid_pos[idx] = hp + hn * off;
                    grid_nrm[idx] = hn.norm();
                    grid_hit[idx] = true;
                }
            }
        }
    }

    let mut out = Mesh::new();
    let mut vert_map = vec![u32::MAX; stride * stride];
    let max_jump2 = (size.abs().max(0.05) * 0.75).powi(2);

    for iy in 0..segs {
        for ix in 0..segs {
            let i00 = iy * stride + ix;
            let i10 = iy * stride + (ix + 1);
            let i11 = (iy + 1) * stride + (ix + 1);
            let i01 = (iy + 1) * stride + ix;
            if !(grid_hit[i00] && grid_hit[i10] && grid_hit[i11] && grid_hit[i01]) {
                continue;
            }
            // Reject silhouette-spanning depth discontinuities so decals clip cleanly at object edges
            if (grid_pos[i10] - grid_pos[i00]).len_sq() > max_jump2
                || (grid_pos[i01] - grid_pos[i00]).len_sq() > max_jump2
                || (grid_pos[i11] - grid_pos[i10]).len_sq() > max_jump2
                || (grid_pos[i11] - grid_pos[i01]).len_sq() > max_jump2
            {
                continue;
            }
            let corners = [
                (i00, ix, iy),
                (i10, ix + 1, iy),
                (i11, ix + 1, iy + 1),
                (i01, ix, iy + 1),
            ];
            let mut ids = [0u32; 4];
            for (k, &(gi, cx, cy)) in corners.iter().enumerate() {
                if vert_map[gi] == u32::MAX {
                    let u = cx as f32 / segs as f32;
                    let v = cy as f32 / segs as f32;
                    vert_map[gi] = out.push_vert(grid_pos[gi], grid_nrm[gi], Vec2::new(u, v));
                }
                ids[k] = vert_map[gi];
            }
            let avg_n = (grid_nrm[i00] + grid_nrm[i10] + grid_nrm[i11] + grid_nrm[i01]).norm();
            let tri_n = (grid_pos[i10] - grid_pos[i00]).cross(grid_pos[i11] - grid_pos[i00]);
            if tri_n.dot(avg_n) >= 0.0 {
                out.push_quad(ids[0], ids[1], ids[2], ids[3]);
            } else {
                out.push_quad(ids[0], ids[3], ids[2], ids[1]);
            }
        }
    }

    // Fallback planar quad if raycast missed the target completely
    if out.indices.is_empty() {
        let n = -ray_dir;
        let base = origin + n * off;
        let p0 = base - right * half - up * half;
        let p1 = base + right * half - up * half;
        let p2 = base + right * half + up * half;
        let p3 = base - right * half + up * half;
        let v0 = out.push_vert(p0, n, Vec2::new(0.0, 0.0));
        let v1 = out.push_vert(p1, n, Vec2::new(1.0, 0.0));
        let v2 = out.push_vert(p2, n, Vec2::new(1.0, 1.0));
        let v3 = out.push_vert(p3, n, Vec2::new(0.0, 1.0));
        if (p1 - p0).cross(p2 - p0).dot(n) >= 0.0 {
            out.push_quad(v0, v1, v2, v3);
        } else {
            out.push_quad(v0, v3, v2, v1);
        }
    }
    out
}
