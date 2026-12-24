// Real Hard-Surface Crease Edge Bevel (1-seg chamfer & mitered multi-segment circular arc profile),
// Area-Weighted Face Normals, and Parallel True-SDF Watertight Surface-Nets Remesh / Boolean.

use std::collections::HashMap;

use crate::math::{Vec2, Vec3};
use super::Mesh;

#[derive(Clone, Copy)]
struct SyncF32Ptr(*mut f32);
unsafe impl Send for SyncF32Ptr {}
unsafe impl Sync for SyncF32Ptr {}
impl SyncF32Ptr {
    #[inline]
    fn ptr(self) -> *mut f32 {
        self.0
    }
}

#[inline]
fn qpos(p: [f32; 3]) -> (i32, i32, i32) {
    (
        (p[0] * 2000.0).round() as i32,
        (p[1] * 2000.0).round() as i32,
        (p[2] * 2000.0).round() as i32,
    )
}

/// Area-Weighted Auto-Smooth Normals (AAA hard-surface shading: flat large faces stay 100% crisp,
/// chamfer/bevel strips catch silky highlights without curved shading leaks!). Preserves vertex colors.
pub fn compute_weighted_normals(mesh: &mut Mesh, crease_deg: f32) {
    let cos_thresh = crease_deg.clamp(5.0, 175.0).to_radians().cos();
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt == 0 { return; }
    let has_col = mesh.colors.len() == mesh.positions.len();

    let mut face_n = Vec::with_capacity(tri_cnt);
    let mut face_area = Vec::with_capacity(tri_cnt);
    let mut vert_faces: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::with_capacity(mesh.positions.len());

    for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
        let a = Vec3::from_arr(mesh.positions[t[0] as usize]);
        let b = Vec3::from_arr(mesh.positions[t[1] as usize]);
        let c = Vec3::from_arr(mesh.positions[t[2] as usize]);
        let cr = (b - a).cross(c - a);
        let len = cr.len();
        let n = if len > 1e-8 { cr * (1.0 / len) } else { Vec3::new(0.0, 1.0, 0.0) };
        face_n.push(n);
        face_area.push((len * 0.5).max(1e-7));
        for &vi in t {
            vert_faces.entry(qpos(mesh.positions[vi as usize])).or_default().push(ti);
        }
    }

    let mut out = Mesh {
        positions: Vec::with_capacity(mesh.positions.len()),
        normals: Vec::with_capacity(mesh.positions.len()),
        uvs: Vec::with_capacity(mesh.positions.len()),
        indices: Vec::with_capacity(mesh.indices.len()),
        colors: if has_col { Vec::with_capacity(mesh.positions.len()) } else { Vec::new() },
    };
    let mut dedup: HashMap<((i32, i32, i32), (i32, i32, i32), (i32, i32)), u32> = HashMap::with_capacity(mesh.positions.len());
    let qn = |v: Vec3| ((v.x * 500.0).round() as i32, (v.y * 500.0).round() as i32, (v.z * 500.0).round() as i32);
    let qu = |u: [f32; 2]| ((u[0] * 2000.0).round() as i32, (u[1] * 2000.0).round() as i32);

    for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
        let fn_cur = face_n[ti];
        let mut idx = [0u32; 3];
        for (k, &vi) in t.iter().enumerate() {
            let p = mesh.positions[vi as usize];
            let uv = mesh.uvs.get(vi as usize).copied().unwrap_or([0.0, 0.0]);
            let mut acc = fn_cur * (face_area[ti] * face_area[ti]);
            if let Some(adj) = vert_faces.get(&qpos(p)) {
                for &oti in adj {
                    if oti != ti && face_n[oti].dot(fn_cur) >= cos_thresh {
                        let w = face_area[oti] * face_area[oti];
                        acc = acc + face_n[oti] * w;
                    }
                }
            }
            let n = if acc.len_sq() > 1e-12 { acc.norm() } else { fn_cur };
            let key = (qpos(p), qn(n), qu(uv));
            idx[k] = *dedup.entry(key).or_insert_with(|| {
                let id = out.positions.len() as u32;
                out.push_vert(Vec3::from_arr(p), n, Vec2::new(uv[0], uv[1]));
                if has_col {
                    out.colors.push(mesh.colors[vi as usize]);
                }
                id
            });
        }
        out.push_tri(idx[0], idx[1], idx[2]);
    }
    *mesh = out;
}

/// Solves exact mitered planar inset displacement for a vertex given one or more inward edge normals.
fn solve_miter_offset(constraints: &[(Vec3, f32)], patch_norm: Vec3, max_step: f32) -> Vec3 {
    let mut uniq: Vec<(Vec3, f32)> = Vec::with_capacity(constraints.len());
    for &(dir, dist) in constraints {
        let proj = dir - patch_norm * dir.dot(patch_norm);
        let plen = proj.len();
        if plen < 1e-5 { continue; }
        let d = proj * (1.0 / plen);
        if let Some(ex) = uniq.iter_mut().find(|(ed, _)| ed.dot(d) > 0.992) {
            if dist > ex.1 { ex.1 = dist; }
        } else {
            uniq.push((d, dist));
        }
    }
    let raw = match uniq.len() {
        0 => Vec3::ZERO,
        1 => uniq[0].0 * uniq[0].1,
        2 => {
            let (d0, w0) = uniq[0];
            let (d1, w1) = uniq[1];
            let c = d0.dot(d1);
            let denom = 1.0 - c * c;
            if denom > 0.04 {
                let a = (w0 - c * w1) / denom;
                let b = (w1 - c * w0) / denom;
                d0 * a + d1 * b
            } else if c > 0.0 {
                (d0 + d1).norm() * ((w0 + w1) * 0.5)
            } else {
                Vec3::ZERO
            }
        }
        _ => {
            let mut sum = Vec3::ZERO;
            let mut w_avg = 0.0f32;
            for &(d, wi) in &uniq {
                sum = sum + d;
                w_avg += wi;
            }
            w_avg /= uniq.len() as f32;
            if sum.len_sq() > 1e-6 {
                let dir = sum.norm();
                let mut proj_min = 1.0f32;
                for &(d, _) in &uniq {
                    proj_min = proj_min.min(dir.dot(d).max(0.45));
                }
                dir * (w_avg / proj_min)
            } else {
                Vec3::ZERO
            }
        }
    };
    let on_plane = raw - patch_norm * raw.dot(patch_norm);
    let len = on_plane.len();
    if len > max_step {
        on_plane * (max_step / len)
    } else {
        on_plane
    }
}

/// Evaluates a smooth circular fillet arc connecting `p0` (patch normal `na`) to `p2` (patch normal `nb`)
/// using an exact rational quadratic Bezier arc (`w_mid = cos(theta / 2)`).
fn eval_circular_arc(p0: Vec3, p2: Vec3, na: Vec3, nb: Vec3, segs: usize) -> Vec<Vec3> {
    let mut pts = Vec::with_capacity(segs + 1);
    let m = (p0 + p2) * 0.5;
    let d = p2 - p0;
    let chord = d.len();
    let c = na.dot(nb).clamp(-0.998, 0.998);
    let denom = 1.0 - c * c;
    let p1 = if denom > 1e-4 && chord > 1e-6 {
        let rhs0 = -0.5 * d.dot(na);
        let rhs1 = 0.5 * d.dot(nb);
        let alpha = (rhs0 - c * rhs1) / denom;
        let beta = (rhs1 - c * rhs0) / denom;
        let raw = na * alpha + nb * beta;
        let max_off = chord * 1.35;
        let rlen = raw.len();
        if rlen > max_off {
            m + raw * (max_off / rlen)
        } else {
            m + raw
        }
    } else {
        m
    };
    let w_mid = ((1.0 + c) * 0.5).max(0.05).sqrt();
    for k in 0..=segs {
        let t = k as f32 / segs as f32;
        let omt = 1.0 - t;
        let b0 = omt * omt;
        let b1 = 2.0 * omt * t * w_mid;
        let b2 = t * t;
        pts.push((p0 * b0 + p1 * b1 + p2 * b2) * (1.0 / (b0 + b1 + b2)));
    }
    pts
}

/// Real Hard-Surface Crease Edge Bevel (1-segment chamfer).
pub fn bevel_mesh_edges(mesh: &mut Mesh, width: f32, crease_deg: f32) {
    bevel_mesh_edges_round(mesh, width, 1, crease_deg);
}

/// Selective Semantic Edge Bevel (`vertical`, `horizontal`, `top_rim`, `bottom_rim`, `outer_rim`, `sharp`, `all`)
/// with mitered circular-arc fillets and watertight planar-cap reconstruction.
pub fn bevel_mesh_edges_selected(
    mesh: &mut Mesh,
    selector: &str,
    width: f32,
    segments: u32,
    crease_deg: f32,
) {
    let sel = selector.trim().to_ascii_lowercase();
    if sel.is_empty() || sel == "sharp" || sel == "all" {
        bevel_mesh_edges_round_filtered(mesh, width, segments, crease_deg, None);
    } else {
        let allowed = super::invariants::select_bevel_edges(mesh, &sel, crease_deg);
        if allowed.is_empty() {
            return;
        }
        bevel_mesh_edges_round_filtered(mesh, width, segments, crease_deg, Some(&allowed));
    }
}

/// Mitered Multi-Segment Circular-Arc Hard-Surface Bevel (`segments` in `1..=6`).
/// Detects sharp crease edges between planar patches, computes exact mitered planar insets,
/// bridges every sharp edge with a smooth `segments`-strip circular fillet arc (no chamfer-of-chamfer bloat!),
/// and stitches rounded 3+ patch corners seamlessly.
pub fn bevel_mesh_edges_round(mesh: &mut Mesh, width: f32, segments: u32, crease_deg: f32) {
    bevel_mesh_edges_round_filtered(mesh, width, segments, crease_deg, None);
}

fn bevel_mesh_edges_round_filtered(
    mesh: &mut Mesh,
    width: f32,
    segments: u32,
    crease_deg: f32,
    allowed_edges: Option<&std::collections::HashSet<((i32, i32, i32), (i32, i32, i32))>>,
) {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt < 4 || mesh.positions.is_empty() { return; }
    let segs = segments.clamp(1, 6) as usize;
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(0.05);
    let w = width.clamp(0.002, diag * 0.14);
    let cos_lim = crease_deg.clamp(12.0, 85.0).to_radians().cos();
    let has_col = mesh.colors.len() == mesh.positions.len();

    // 1. Weld spatial vertices so split-normal boxes/cylinders share topological edges
    let mut q_to_vid: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(mesh.positions.len());
    let mut v_pos: Vec<Vec3> = Vec::new();
    let mut v_uv: Vec<[f32; 2]> = Vec::new();
    let mut v_col: Vec<[f32; 4]> = Vec::new();
    let mut orig_to_vid = vec![0usize; mesh.positions.len()];
    for i in 0..mesh.positions.len() {
        let k = qpos(mesh.positions[i]);
        let vid = *q_to_vid.entry(k).or_insert_with(|| {
            let id = v_pos.len();
            v_pos.push(Vec3::from_arr(mesh.positions[i]));
            v_uv.push(mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
            v_col.push(if has_col { mesh.colors[i] } else { [1.0; 4] });
            id
        });
        orig_to_vid[i] = vid;
    }

    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(tri_cnt);
    let mut fnorm: Vec<Vec3> = Vec::with_capacity(tri_cnt);
    let mut fcenter: Vec<Vec3> = Vec::with_capacity(tri_cnt);
    let mut edge_faces: HashMap<(usize, usize), Vec<usize>> = HashMap::with_capacity(tri_cnt * 2);

    for t in mesh.indices.chunks_exact(3) {
        let a = orig_to_vid[t[0] as usize];
        let b = orig_to_vid[t[1] as usize];
        let c = orig_to_vid[t[2] as usize];
        if a == b || b == c || c == a { continue; }
        let ti = tris.len();
        let (pa, pb, pc) = (v_pos[a], v_pos[b], v_pos[c]);
        let cr = (pb - pa).cross(pc - pa);
        let len = cr.len();
        if len < 1e-8 { continue; }
        tris.push([a, b, c]);
        fnorm.push(cr * (1.0 / len));
        fcenter.push((pa + pb + pc) * (1.0 / 3.0));
        for &(u, v) in &[(a, b), (b, c), (c, a)] {
            let ek = if u < v { (u, v) } else { (v, u) };
            edge_faces.entry(ek).or_default().push(ti);
        }
    }
    if tris.is_empty() { return; }

    // 2. Group smooth-connected faces into planar patches so coplanar diagonals never bevel
    let n_t = tris.len();
    let mut patch_id = vec![usize::MAX; n_t];
    let mut patch_norm: Vec<Vec3> = Vec::new();
    let mut patch_center: Vec<Vec3> = Vec::new();
    let mut face_adj: Vec<Vec<usize>> = vec![Vec::new(); n_t];
    let mut sharp_edges: Vec<(usize, usize, usize, usize)> = Vec::new();

    for (&(u, v), flist) in &edge_faces {
        if flist.len() == 2 {
            let (ta, tb) = (flist[0], flist[1]);
            if fnorm[ta].dot(fnorm[tb]) >= cos_lim {
                face_adj[ta].push(tb);
                face_adj[tb].push(ta);
            } else {
                let allow = match allowed_edges {
                    None => true,
                    Some(set) => {
                        let qa = qpos(v_pos[u].to_arr());
                        let qb = qpos(v_pos[v].to_arr());
                        let k = if qa <= qb { (qa, qb) } else { (qb, qa) };
                        set.contains(&k)
                    }
                };
                if allow {
                    sharp_edges.push((u, v, ta, tb));
                }
            }
        }
    }
    if sharp_edges.is_empty() {
        compute_weighted_normals(mesh, crease_deg.max(38.0));
        return;
    }

    for seed in 0..n_t {
        if patch_id[seed] != usize::MAX { continue; }
        let pid = patch_norm.len();
        let mut q = vec![seed];
        patch_id[seed] = pid;
        let mut nsum = Vec3::ZERO;
        let mut csum = Vec3::ZERO;
        let mut cnt = 0.0f32;
        while let Some(u) = q.pop() {
            nsum = nsum + fnorm[u];
            csum = csum + fcenter[u];
            cnt += 1.0;
            for &nb in &face_adj[u] {
                if patch_id[nb] == usize::MAX && fnorm[nb].dot(fnorm[seed]) >= cos_lim * 0.9 {
                    patch_id[nb] = pid;
                    q.push(nb);
                }
            }
        }
        patch_norm.push(if nsum.len_sq() > 1e-8 { nsum.norm() } else { fnorm[seed] });
        patch_center.push(csum / cnt.max(1.0));
    }

    // 3. Compute exact mitered planar inset for every (patch, vertex) touching a sharp edge
    let mut pv_constraints: HashMap<(usize, usize), Vec<(Vec3, f32)>> = HashMap::new();
    let mut vert_sharp_patches: Vec<Vec<(usize, Vec3)>> = vec![Vec::new(); v_pos.len()];

    for &(u, v, ta, tb) in &sharp_edges {
        let pa = patch_id[ta];
        let pb = patch_id[tb];
        if pa == pb { continue; }
        let edge_vec = v_pos[v] - v_pos[u];
        let edge_len = edge_vec.len();
        if edge_len < 1e-6 { continue; }
        let edge_dir = edge_vec * (1.0 / edge_len);
        let clamped_w = w.min(edge_len * 0.34);
        for &(pid, other_pid) in &[(pa, pb), (pb, pa)] {
            let pn = patch_norm[pid];
            let on = patch_norm[other_pid];
            let mut in_dir = on - pn * on.dot(pn);
            if in_dir.len_sq() < 1e-6 {
                in_dir = pn.cross(edge_dir);
            }
            in_dir = -in_dir.norm();
            for &vid in &[u, v] {
                pv_constraints.entry((pid, vid)).or_default().push((in_dir, clamped_w));
            }
        }
    }

    let mut pv_pos: HashMap<(usize, usize), Vec3> = HashMap::with_capacity(pv_constraints.len());
    for (&(pid, vid), list) in &pv_constraints {
        let pn = patch_norm[pid];
        let off = solve_miter_offset(list, pn, w * 1.55);
        let to_c = patch_center[pid] - v_pos[vid];
        let p_new = if off.dot(to_c) < 0.0 {
            v_pos[vid] - off * 0.5
        } else {
            v_pos[vid] + off
        };
        pv_pos.insert((pid, vid), p_new);
        vert_sharp_patches[vid].push((pid, p_new));
    }

    let get_p = |pid: usize, vid: usize| -> Vec3 {
        pv_pos.get(&(pid, vid)).copied().unwrap_or(v_pos[vid])
    };

    let mut out = Mesh::new();
    let push_v = |m: &mut Mesh, p: Vec3, n: Vec3, vid: usize| -> u32 {
        let i = m.push_vert(p, n, Vec2::new(v_uv[vid][0], v_uv[vid][1]));
        if has_col { m.colors.push(v_col[vid]); }
        i
    };

    // 4. Emit inset planar triangles (with watertight arc-trimmed cap reconstruction for selective bevels)
    let mut reconstructed_patches: std::collections::HashSet<usize> = std::collections::HashSet::new();
    if allowed_edges.is_some() {
        let mut patch_tris: Vec<Vec<[usize; 3]>> = vec![Vec::new(); patch_norm.len()];
        for (ti, &t) in tris.iter().enumerate() {
            patch_tris[patch_id[ti]].push(t);
        }
        for (pid, ptris) in patch_tris.iter().enumerate() {
            if ptris.is_empty() { continue; }
            let pn = patch_norm[pid];
            let has_own_inset = ptris.iter().any(|&[a, b, c]| {
                pv_pos.contains_key(&(pid, a)) || pv_pos.contains_key(&(pid, b)) || pv_pos.contains_key(&(pid, c))
            });
            if has_own_inset { continue; }
            let touches_beveled = ptris.iter().any(|&[a, b, c]| {
                vert_sharp_patches[a].len() >= 2 || vert_sharp_patches[b].len() >= 2 || vert_sharp_patches[c].len() >= 2
            });
            if !touches_beveled { continue; }
            // Extract boundary directed edges of this planar cap patch
            let mut pedges: HashMap<(usize, usize), u32> = HashMap::new();
            for &[a, b, c] in ptris {
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    *pedges.entry((u, v)).or_insert(0) += 1;
                }
            }
            let mut next_v: HashMap<usize, usize> = HashMap::new();
            let mut start_v = None;
            for (&(u, v), &cnt) in &pedges {
                if cnt == 1 && !pedges.contains_key(&(v, u)) {
                    next_v.insert(u, v);
                    if start_v.is_none() { start_v = Some(u); }
                }
            }
            let Some(sv) = start_v else { continue; };
            let mut loop_v = vec![sv];
            let mut cur = sv;
            for _ in 0..next_v.len() {
                if let Some(&nx) = next_v.get(&cur) {
                    if nx == sv { break; }
                    loop_v.push(nx);
                    cur = nx;
                } else {
                    break;
                }
            }
            if loop_v.len() < 3 { continue; }
            // Replace any corner vertex touched by a beveled edge with the exact arc lying in this cap's plane
            let m = loop_v.len();
            let mut poly_3d: Vec<(Vec3, usize)> = Vec::with_capacity(m * (segs + 1));
            for i in 0..m {
                let prev = loop_v[(i + m - 1) % m];
                let vid = loop_v[i];
                let next = loop_v[(i + 1) % m];
                let list = &vert_sharp_patches[vid];
                if list.len() >= 2 {
                    let (pa_id, pt_a) = list[0];
                    let (pb_id, pt_b) = list[1];
                    let in_plane = (pt_a - v_pos[vid]).dot(pn).abs() < w * 0.25
                        && (pt_b - v_pos[vid]).dot(pn).abs() < w * 0.25;
                    if in_plane {
                        let d_prev = (v_pos[prev] - v_pos[vid]).norm();
                        let d_next = (v_pos[next] - v_pos[vid]).norm();
                        let da = (pt_a - v_pos[vid]).norm();
                        let db = (pt_b - v_pos[vid]).norm();
                        let (first_id, first_pt, second_id, second_pt) =
                            if da.dot(d_prev) + db.dot(d_next) >= db.dot(d_prev) + da.dot(d_next) {
                                (pa_id, pt_a, pb_id, pt_b)
                            } else {
                                (pb_id, pt_b, pa_id, pt_a)
                            };
                        let arc = eval_circular_arc(first_pt, second_pt, patch_norm[first_id], patch_norm[second_id], segs);
                        for pt in arc {
                            poly_3d.push((pt, vid));
                        }
                        continue;
                    }
                }
                poly_3d.push((v_pos[vid], vid));
            }
            if poly_3d.len() >= 3 {
                let up = if pn.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                let tx = up.cross(pn).norm();
                let ty = pn.cross(tx).norm();
                let orig = patch_center[pid];
                let p2d: Vec<[f64; 2]> = poly_3d
                    .iter()
                    .map(|&(p, _)| {
                        let r = p - orig;
                        [r.dot(tx) as f64, r.dot(ty) as f64]
                    })
                    .collect();
                let etris = super::poly_ops::earclip_polygon_2d(&p2d);
                let mut v_out = Vec::with_capacity(poly_3d.len());
                for &(p, vid) in &poly_3d {
                    v_out.push(push_v(&mut out, p, pn, vid));
                }
                for [a, b, c] in etris {
                    let fn_t = (poly_3d[b].0 - poly_3d[a].0).cross(poly_3d[c].0 - poly_3d[a].0);
                    if fn_t.dot(pn) >= 0.0 {
                        out.push_tri(v_out[a], v_out[b], v_out[c]);
                    } else {
                        out.push_tri(v_out[a], v_out[c], v_out[b]);
                    }
                }
                reconstructed_patches.insert(pid);
            }
        }
    }

    for (ti, &[a, b, c]) in tris.iter().enumerate() {
        let pid = patch_id[ti];
        if reconstructed_patches.contains(&pid) { continue; }
        let n = fnorm[ti];
        let ia = push_v(&mut out, get_p(pid, a), n, a);
        let ib = push_v(&mut out, get_p(pid, b), n, b);
        let ic = push_v(&mut out, get_p(pid, c), n, c);
        out.push_tri(ia, ib, ic);
    }

    // 5. Emit smooth multi-segment circular arc strips along every sharp edge
    for &(u, v, ta, tb) in &sharp_edges {
        let pa = patch_id[ta];
        let pb = patch_id[tb];
        if pa == pb { continue; }
        let na = patch_norm[pa];
        let nb = patch_norm[pb];
        let arc_u = eval_circular_arc(get_p(pa, u), get_p(pb, u), na, nb, segs);
        let arc_v = eval_circular_arc(get_p(pa, v), get_p(pb, v), na, nb, segs);
        let avg_n = (na + nb).norm();
        // Determine consistent outward quad winding once for the whole strip
        let flip = (arc_v[0] - arc_u[0]).cross(arc_u[segs] - arc_u[0]).dot(avg_n) < 0.0;

        for s in 0..segs {
            let (q0, q1, q2, q3) = if !flip {
                (arc_u[s], arc_v[s], arc_v[s + 1], arc_u[s + 1])
            } else {
                (arc_u[s], arc_u[s + 1], arc_v[s + 1], arc_v[s])
            };
            let vids = if !flip { [u, v, v, u] } else { [u, u, v, v] };
            let fn_q = (q1 - q0).cross(q2 - q0);
            let n = if fn_q.len_sq() > 1e-10 { fn_q.norm() } else { avg_n };
            let i0 = push_v(&mut out, q0, n, vids[0]);
            let i1 = push_v(&mut out, q1, n, vids[1]);
            let i2 = push_v(&mut out, q2, n, vids[2]);
            let i3 = push_v(&mut out, q3, n, vids[3]);
            out.push_quad(i0, i1, i2, i3);
        }
    }

    // 6. Stitch 3+ patch corners seamlessly onto exact incident circular-arc boundary loops
    for (vid, list) in vert_sharp_patches.iter().enumerate() {
        if list.len() < 3 { continue; }
        let mut uniq: Vec<(usize, Vec3)> = Vec::new();
        for &(pid, pt) in list {
            if !uniq.iter().any(|x| x.0 == pid) {
                uniq.push((pid, pt));
            }
        }
        if uniq.len() < 3 { continue; }
        let mut avg_n = Vec3::ZERO;
        let mut avg_p = Vec3::ZERO;
        for &(pid, pt) in &uniq {
            avg_n = avg_n + patch_norm[pid];
            avg_p = avg_p + pt;
        }
        avg_n = if avg_n.len_sq() > 1e-8 { avg_n.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
        avg_p = avg_p / uniq.len() as f32;
        let up = if avg_n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let tx = up.cross(avg_n).norm();
        let ty = avg_n.cross(tx).norm();
        uniq.sort_by(|a, b| {
            let da = a.1 - avg_p;
            let db = b.1 - avg_p;
            let ang_a = da.dot(ty).atan2(da.dot(tx));
            let ang_b = db.dot(ty).atan2(db.dot(tx));
            ang_a.total_cmp(&ang_b)
        });

        if segs == 1 {
            let p0 = uniq[0].1;
            for k in 1..(uniq.len() - 1) {
                let p1 = uniq[k].1;
                let p2 = uniq[k + 1].1;
                let fn_c = (p1 - p0).cross(p2 - p0);
                let flip = fn_c.dot(avg_n) < 0.0;
                let n = if fn_c.len_sq() > 1e-10 {
                    if flip { -fn_c.norm() } else { fn_c.norm() }
                } else {
                    avg_n
                };
                let i0 = push_v(&mut out, p0, n, vid);
                let i1 = push_v(&mut out, if flip { p2 } else { p1 }, n, vid);
                let i2 = push_v(&mut out, if flip { p1 } else { p2 }, n, vid);
                out.push_tri(i0, i1, i2);
            }
        } else {
            // Walk exact arc boundary loop around corner and fan smoothly to spherical dome apex
            let mut ring: Vec<Vec3> = Vec::with_capacity(uniq.len() * segs);
            let k_cnt = uniq.len();
            for i in 0..k_cnt {
                let (pid_a, pt_a) = uniq[i];
                let (pid_b, pt_b) = uniq[(i + 1) % k_cnt];
                let arc = eval_circular_arc(pt_a, pt_b, patch_norm[pid_a], patch_norm[pid_b], segs);
                ring.extend_from_slice(&arc[..segs]);
            }
            let n_ring = ring.len();
            if n_ring < 3 { continue; }
            let mut ring_c = Vec3::ZERO;
            for &p in &ring { ring_c = ring_c + p; }
            ring_c = ring_c * (1.0 / n_ring as f32);
            // Spherical corner dome apex: matches exact radius-w rounded corner on 90 deg corners
            let apex = ring_c + (v_pos[vid] - ring_c) * 0.25;
            for j in 0..n_ring {
                let p1 = ring[j];
                let p2 = ring[(j + 1) % n_ring];
                let fn_c = (p1 - apex).cross(p2 - apex);
                let flip = fn_c.dot(avg_n) < 0.0;
                let n = if fn_c.len_sq() > 1e-10 {
                    if flip { -fn_c.norm() } else { fn_c.norm() }
                } else {
                    avg_n
                };
                let i0 = push_v(&mut out, apex, n, vid);
                let i1 = push_v(&mut out, if flip { p2 } else { p1 }, n, vid);
                let i2 = push_v(&mut out, if flip { p1 } else { p2 }, n, vid);
                out.push_tri(i0, i1, i2);
            }
        }
    }

    let normal_deg = if segs > 1 { crease_deg.max(46.0) } else { crease_deg.max(38.0) };
    compute_weighted_normals(&mut out, normal_deg);
    *mesh = out;
}

/// Shared true-SDF Surface Nets extractor with sub-voxel zero-crossing placement + optional Taubin smoothing.
fn extract_surface_nets_sdf(
    field: &[f32],
    bmin: Vec3,
    step: f32,
    nx: usize,
    ny: usize,
    nz: usize,
    smooth_iters: u32,
    autosmooth_deg: Option<f32>,
) -> Mesh {
    const CORNERS: [(usize, usize, usize); 8] = [
        (0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0),
        (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1),
    ];
    const CELL_EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7),
        (0, 2), (1, 3), (4, 6), (5, 7),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];

    let (sx, sy) = (nx + 1, ny + 1);
    let idx3 = |x: usize, y: usize, z: usize| (z * sy + y) * sx + x;
    let cidx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    let mut cell_vert = vec![u32::MAX; nx * ny * nz];
    let mut out = Mesh::new();

    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let mut vals = [0.0f32; 8];
                let mut mask = 0u8;
                for (ci, &(dx, dy, dz)) in CORNERS.iter().enumerate() {
                    let v = field[idx3(x + dx, y + dy, z + dz)];
                    vals[ci] = v;
                    if v < 0.0 { mask |= 1 << ci; }
                }
                if mask == 0 || mask == 255 { continue; }

                // Place dual vertex at average of exact linear zero-crossings along sign-changing cell edges
                let mut sum = Vec3::ZERO;
                let mut cnt = 0u32;
                for &(e0, e1) in &CELL_EDGES {
                    let v0 = vals[e0];
                    let v1 = vals[e1];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        let t = (v0 / (v0 - v1)).clamp(0.0, 1.0);
                        let (x0, y0, z0) = CORNERS[e0];
                        let (x1, y1, z1) = CORNERS[e1];
                        let px = bmin.x + (x as f32 + x0 as f32 + (x1 as f32 - x0 as f32) * t) * step;
                        let py = bmin.y + (y as f32 + y0 as f32 + (y1 as f32 - y0 as f32) * t) * step;
                        let pz = bmin.z + (z as f32 + z0 as f32 + (z1 as f32 - z0 as f32) * t) * step;
                        sum = sum + Vec3::new(px, py, pz);
                        cnt += 1;
                    }
                }
                let p = if cnt > 0 {
                    sum * (1.0 / cnt as f32)
                } else {
                    Vec3::new(
                        bmin.x + (x as f32 + 0.5) * step,
                        bmin.y + (y as f32 + 0.5) * step,
                        bmin.z + (z as f32 + 0.5) * step,
                    )
                };
                cell_vert[cidx(x, y, z)] = out.push_vert(p, Vec3::new(0.0, 1.0, 0.0), Vec2::new(p.x * 0.5, p.y * 0.5));
            }
        }
    }

    for z in 1..nz {
        for y in 1..ny {
            for x in 1..nx {
                let v0_neg = field[idx3(x, y, z)] < 0.0;
                if v0_neg != (field[idx3(x + 1, y, z)] < 0.0) {
                    let (a, b, c, d) = (
                        cell_vert[cidx(x, y - 1, z - 1)],
                        cell_vert[cidx(x, y, z - 1)],
                        cell_vert[cidx(x, y, z)],
                        cell_vert[cidx(x, y - 1, z)],
                    );
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { out.push_quad(a, b, c, d); } else { out.push_quad(a, d, c, b); }
                    }
                }
                if v0_neg != (field[idx3(x, y + 1, z)] < 0.0) {
                    let (a, b, c, d) = (
                        cell_vert[cidx(x - 1, y, z - 1)],
                        cell_vert[cidx(x - 1, y, z)],
                        cell_vert[cidx(x, y, z)],
                        cell_vert[cidx(x, y, z - 1)],
                    );
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { out.push_quad(a, b, c, d); } else { out.push_quad(a, d, c, b); }
                    }
                }
                if v0_neg != (field[idx3(x, y, z + 1)] < 0.0) {
                    let (a, b, c, d) = (
                        cell_vert[cidx(x - 1, y - 1, z)],
                        cell_vert[cidx(x, y - 1, z)],
                        cell_vert[cidx(x, y, z)],
                        cell_vert[cidx(x - 1, y, z)],
                    );
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { out.push_quad(a, b, c, d); } else { out.push_quad(a, d, c, b); }
                    }
                }
            }
        }
    }

    let vn = out.positions.len();
    if vn > 0 {
        let iters = smooth_iters.min(10);
        if iters > 0 {
            let mut adj: Vec<Vec<usize>> = vec![Vec::new(); vn];
            for tri in out.indices.chunks_exact(3) {
                let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    if !adj[u].contains(&v) { adj[u].push(v); }
                    if !adj[v].contains(&u) { adj[v].push(u); }
                }
            }
            let mut tmp = vec![Vec3::ZERO; vn];
            for _ in 0..iters {
                for &lam in &[0.34f32, -0.35f32] {
                    for i in 0..vn {
                        if adj[i].is_empty() {
                            tmp[i] = Vec3::from_arr(out.positions[i]);
                            continue;
                        }
                        let mut s = Vec3::ZERO;
                        for &nb in &adj[i] { s = s + Vec3::from_arr(out.positions[nb]); }
                        let avg = s / adj[i].len() as f32;
                        let cur = Vec3::from_arr(out.positions[i]);
                        tmp[i] = cur + (avg - cur) * lam;
                    }
                    for i in 0..vn { out.positions[i] = tmp[i].to_arr(); }
                }
            }
        }
        if let Some(deg) = autosmooth_deg {
            out.compute_autosmooth_normals(deg);
        } else {
            out.compute_smooth_normals();
        }
        super::ensure_outward_winding(&mut out);
        super::smart_uv_unwrap(&mut out, 66.0, 0.01);
    }
    out
}

/// Watertight Surface-Nets Voxel Remesh of an arbitrary triangle mesh.
/// Evaluates true signed distance via `SimpleBvh::nearest_point` + `+X` ray-parity sign in parallel
/// (`crate::pool::parallel_for`) for smooth, sub-voxel accurate, watertight manifold meshes!
pub fn remesh_watertight(mesh: &Mesh, res: u32, smooth_iters: u32) -> Mesh {
    if mesh.positions.is_empty() || mesh.indices.len() < 3 {
        return mesh.clone();
    }
    let (mn, mx) = mesh.bounds();
    let ext = mx - mn;
    let max_d = ext.x.max(ext.y).max(ext.z).max(0.05);
    let r = res.clamp(16, 72) as f32;
    let step = max_d / r;
    let pad = step * 2.5;
    let bmin = mn - Vec3::new(pad, pad, pad);
    let bmax = mx + Vec3::new(pad, pad, pad);
    let sz = bmax - bmin;
    let nx = ((sz.x / step).ceil() as usize).clamp(8, 84);
    let ny = ((sz.y / step).ceil() as usize).clamp(8, 84);
    let nz = ((sz.z / step).ceil() as usize).clamp(8, 84);
    let (sx, sy, sz_n) = (nx + 1, ny + 1, nz + 1);

    let bvh = super::bvh_bake::SimpleBvh::from_mesh(mesh);
    let mut field = vec![step; sx * sy * sz_n];
    let fptr = SyncF32Ptr(field.as_mut_ptr());
    let bvh_ref = &bvh;

    crate::pool::parallel_for(sz_n * sy, |line| {
        let z = line / sy;
        let y = line % sy;
        let py = bmin.y + y as f32 * step;
        let pz = bmin.z + z as f32 * step;
        let row = line * sx;
        let hits = bvh_ref.ray_all_x_hits(bmin.x - step, py, pz);
        let mut hit_idx = 0usize;
        let base = fptr.ptr();
        for x in 0..sx {
            let px = bmin.x + x as f32 * step;
            while hit_idx < hits.len() && hits[hit_idx] < px {
                hit_idx += 1;
            }
            let inside = (hit_idx & 1) == 1;
            let dist = bvh_ref
                .nearest_point(Vec3::new(px, py, pz))
                .map(|(_, _, d2)| d2.sqrt())
                .unwrap_or(step);
            let sdf = if inside { -dist } else { dist };
            // SAFETY: Each `line` writes strictly to its disjoint `[row .. row + sx]` slice.
            unsafe { *base.add(row + x) = sdf; }
        }
    });

    extract_surface_nets_sdf(&field, bmin, step, nx, ny, nz, smooth_iters, None)
}

/// Watertight True-SDF Voxel Boolean (`remesh_union`, `remesh_sub`, `remesh_inter`) — ZERO BSP T-junctions!
pub fn csg_boolean_remesh(op: &str, mesh_a: &Mesh, mesh_b: &Mesh, res: u32) -> Mesh {
    let (amn, amx) = mesh_a.bounds();
    let (bmn, bmx) = mesh_b.bounds();
    let mn = amn.min(bmn);
    let mx = amx.max(bmx);
    let max_d = (mx - mn).x.max((mx - mn).y).max((mx - mn).z).max(0.05);
    let r = res.clamp(20, 72) as f32;
    let step = max_d / r;
    let pad = step * 2.5;
    let bmin = mn - Vec3::new(pad, pad, pad);
    let bmax = mx + Vec3::new(pad, pad, pad);
    let sz = bmax - bmin;
    let nx = ((sz.x / step).ceil() as usize).clamp(8, 84);
    let ny = ((sz.y / step).ceil() as usize).clamp(8, 84);
    let nz = ((sz.z / step).ceil() as usize).clamp(8, 84);
    let (sx, sy, sz_n) = (nx + 1, ny + 1, nz + 1);

    let bvh_a = super::bvh_bake::SimpleBvh::from_mesh(mesh_a);
    let bvh_b = super::bvh_bake::SimpleBvh::from_mesh(mesh_b);
    let mut field = vec![step; sx * sy * sz_n];
    let fptr = SyncF32Ptr(field.as_mut_ptr());
    let op_code: u8 = match op.to_ascii_lowercase().as_str() {
        "remesh_sub" | "rsub" | "sub" => 1,
        "remesh_inter" | "rinter" | "inter" => 2,
        _ => 0,
    };
    let ba = &bvh_a;
    let bb = &bvh_b;

    crate::pool::parallel_for(sz_n * sy, |line| {
        let z = line / sy;
        let y = line % sy;
        let py = bmin.y + y as f32 * step;
        let pz = bmin.z + z as f32 * step;
        let row = line * sx;
        let ha = ba.ray_all_x_hits(bmin.x - step, py, pz);
        let hb = bb.ray_all_x_hits(bmin.x - step, py, pz);
        let (mut ia, mut ib) = (0usize, 0usize);
        let base = fptr.ptr();
        for x in 0..sx {
            let px = bmin.x + x as f32 * step;
            while ia < ha.len() && ha[ia] < px { ia += 1; }
            while ib < hb.len() && hb[ib] < px { ib += 1; }
            let p = Vec3::new(px, py, pz);
            let da_abs = ba.nearest_point(p).map(|(_, _, d2)| d2.sqrt()).unwrap_or(step);
            let db_abs = bb.nearest_point(p).map(|(_, _, d2)| d2.sqrt()).unwrap_or(step);
            let da = if (ia & 1) == 1 { -da_abs } else { da_abs };
            let db = if (ib & 1) == 1 { -db_abs } else { db_abs };
            let sdf = match op_code {
                1 => da.max(-db),
                2 => da.max(db),
                _ => da.min(db),
            };
            // SAFETY: Each `line` writes strictly to its disjoint `[row .. row + sx]` slice.
            unsafe { *base.add(row + x) = sdf; }
        }
    });

    extract_surface_nets_sdf(&field, bmin, step, nx, ny, nz, 2, Some(42.0))
}
