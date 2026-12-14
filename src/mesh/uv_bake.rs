// Smart UV Unwrapping (angle-based charts + optimal shelf packing >=55%),
// Signed Volume winding check, Vertex-to-Texture Ambient Occlusion baker (--bake-ao),
// and 1024x1024 Roblox SurfaceAppearance PBR map generator.

use std::collections::{HashMap, VecDeque};

use crate::math::Vec3;
use crate::scene::MaterialDef;
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32};
use super::Mesh;

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct UvPackStats {
    pub islands: usize,
    pub coverage: f32,
}

/// Exact signed volume of a triangle mesh: V = (1/6) * sum(v0 . (v1 x v2)).
/// Positive for closed outward-facing CCW meshes; negative indicates inverted winding!
pub fn signed_volume(mesh: &Mesh) -> f32 {
    let mut sum = 0.0f64;
    for tri in mesh.indices.chunks_exact(3) {
        let a = mesh.positions[tri[0] as usize];
        let b = mesh.positions[tri[1] as usize];
        let c = mesh.positions[tri[2] as usize];
        let cx = (b[1] as f64) * (c[2] as f64) - (b[2] as f64) * (c[1] as f64);
        let cy = (b[2] as f64) * (c[0] as f64) - (b[0] as f64) * (c[2] as f64);
        let cz = (b[0] as f64) * (c[1] as f64) - (b[1] as f64) * (c[0] as f64);
        sum += (a[0] as f64) * cx + (a[1] as f64) * cy + (a[2] as f64) * cz;
    }
    (sum / 6.0) as f32
}

/// Returns true if the mesh is approximately closed (>=85% edges shared by 2 tris).
pub fn is_mostly_closed(mesh: &Mesh) -> bool {
    let n_tris = mesh.indices.len() / 3;
    if n_tris < 4 { return false; }
    let q = |p: [f32; 3]| -> [i32; 3] {
        [(p[0] * 2000.0).round() as i32, (p[1] * 2000.0).round() as i32, (p[2] * 2000.0).round() as i32]
    };
    let mut edge_cnt: HashMap<([i32; 3], [i32; 3]), u32> = HashMap::with_capacity(n_tris * 2);
    for tri in mesh.indices.chunks_exact(3) {
        let pts = [q(mesh.positions[tri[0] as usize]), q(mesh.positions[tri[1] as usize]), q(mesh.positions[tri[2] as usize])];
        for (a, b) in [(pts[0], pts[1]), (pts[1], pts[2]), (pts[2], pts[0])] {
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_cnt.entry(key).or_insert(0) += 1;
        }
    }
    if edge_cnt.is_empty() { return false; }
    let paired = edge_cnt.values().filter(|&&c| c >= 2).count();
    (paired as f32 / edge_cnt.len() as f32) >= 0.85
}

/// Flips inverted closed meshes so signed_volume > 0 and normals point outward.
pub fn ensure_outward_winding(mesh: &mut Mesh) -> bool {
    if is_mostly_closed(mesh) && signed_volume(mesh) < -1e-6 {
        for tri in mesh.indices.chunks_exact_mut(3) {
            tri.swap(1, 2);
        }
        for n in &mut mesh.normals {
            n[0] = -n[0]; n[1] = -n[1]; n[2] = -n[2];
        }
        return true;
    }
    false
}

/// Checks if a mesh has missing or degenerate UVs (all UV coords collapsed or out-of-range overlap).
pub fn has_degenerate_uvs(mesh: &Mesh) -> bool {
    if mesh.uvs.len() != mesh.positions.len() || mesh.uvs.is_empty() {
        return true;
    }
    let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for uv in &mesh.uvs {
        if !uv[0].is_finite() || !uv[1].is_finite() { return true; }
        umin = umin.min(uv[0]); umax = umax.max(uv[0]);
        vmin = vmin.min(uv[1]); vmax = vmax.max(uv[1]);
    }
    (umax - umin) < 1e-4 || (vmax - vmin) < 1e-4
}

/// Computes `(uv_fill_pct, texel_density_1024_px_per_stud)` in Roblox world space (1m = 3.57 studs).
pub fn uv_fill_and_texel_density(mesh: &Mesh, wm: &crate::math::Mat4, meters_to_studs: f32) -> (f32, f32) {
    if mesh.uvs.len() != mesh.positions.len() || mesh.indices.len() < 3 {
        return (0.0, 0.0);
    }
    const G: usize = 64;
    let mut grid = [0u8; G * G];
    let mut world_area = 0.0f64;
    let mut uv_area = 0.0f64;
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() { continue; }
        let p0 = wm.transform_point(Vec3::from_arr(mesh.positions[i0])) * meters_to_studs;
        let p1 = wm.transform_point(Vec3::from_arr(mesh.positions[i1])) * meters_to_studs;
        let p2 = wm.transform_point(Vec3::from_arr(mesh.positions[i2])) * meters_to_studs;
        world_area += 0.5 * (p1 - p0).cross(p2 - p0).len() as f64;
        let (u0, u1, u2) = (mesh.uvs[i0], mesh.uvs[i1], mesh.uvs[i2]);
        uv_area += 0.5 * ((u1[0] - u0[0]) as f64 * (u2[1] - u0[1]) as f64 - (u2[0] - u0[0]) as f64 * (u1[1] - u0[1]) as f64).abs();
        let (ax, ay) = (u0[0].clamp(0.0, 1.0) * G as f32, u0[1].clamp(0.0, 1.0) * G as f32);
        let (bx, by) = (u1[0].clamp(0.0, 1.0) * G as f32, u1[1].clamp(0.0, 1.0) * G as f32);
        let (cx, cy) = (u2[0].clamp(0.0, 1.0) * G as f32, u2[1].clamp(0.0, 1.0) * G as f32);
        let denom = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
        if denom.abs() < 1e-6 { continue; }
        let inv_d = 1.0 / denom;
        let x0 = (ax.min(bx).min(cx).floor() as i32).clamp(0, G as i32 - 1) as usize;
        let x1 = (ax.max(bx).max(cx).ceil() as i32).clamp(0, G as i32 - 1) as usize;
        let y0 = (ay.min(by).min(cy).floor() as i32).clamp(0, G as i32 - 1) as usize;
        let y1 = (ay.max(by).max(cy).ceil() as i32).clamp(0, G as i32 - 1) as usize;
        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            for px in x0..=x1 {
                let fx = px as f32 + 0.5;
                let w0 = ((by - cy) * (fx - cx) + (cx - bx) * (fy - cy)) * inv_d;
                let w1 = ((cy - ay) * (fx - cx) + (ax - cx) * (fy - cy)) * inv_d;
                if w0 >= -0.02 && w1 >= -0.02 && (1.0 - w0 - w1) >= -0.02 {
                    grid[py * G + px] = 1;
                }
            }
        }
    }
    let fill = (grid.iter().filter(|&&v| v != 0).count() as f32 / (G * G) as f32) * 100.0;
    let td = if world_area > 1e-6 { ((uv_area * 1024.0 * 1024.0) / world_area).sqrt() as f32 } else { 0.0 };
    ((fill * 10.0).round() / 10.0, (td * 10.0).round() / 10.0)
}

#[derive(Clone)]
struct Island {
    tris: Vec<usize>,
    uv_local: Vec<[[f32; 2]; 3]>, // per-tri 3 UV corners, shifted to (0,0)
    w: f32,
    h: f32,
    area_2d: f32,
}

/// Fast Bottom-Left Skyline 2D packer for high-island meshes (`islands.len() > 256`).
fn try_skyline_pack(
    islands: &[Island],
    order: &[usize],
    scale: f32,
    margin: f32,
    bin_w: f32,
    bin_h: f32,
) -> Option<Vec<(f32, f32, bool)>> {
    let mut placements = vec![(0.0f32, 0.0f32, false); islands.len()];
    // Each segment is `(x, y, width)` covering `[margin, bin_w]`
    let mut skyline: Vec<(f32, f32, f32)> = vec![(margin, margin, (bin_w - margin).max(0.0))];
    for &idx in order {
        let isl = &islands[idx];
        let bw = isl.w * scale + margin;
        let bh = isl.h * scale + margin;
        let mut best_score = (f32::MAX, f32::MAX);
        let mut best: Option<(usize, f32, f32, f32, f32, bool)> = None;

        for (rw, rh, rot) in [(bw, bh, false), (bh, bw, true)] {
            for i in 0..skyline.len() {
                let sx = skyline[i].0;
                if sx + rw > bin_w + 1e-4 { continue; }
                let mut covered = 0.0f32;
                let mut max_y = skyline[i].1;
                let mut j = i;
                while j < skyline.len() && covered < rw - 1e-5 {
                    max_y = max_y.max(skyline[j].1);
                    covered += skyline[j].2;
                    j += 1;
                }
                if covered + 1e-5 < rw { continue; }
                let top = max_y + rh;
                if top > bin_h + 1e-4 { continue; }
                let score = (top, sx);
                if score < best_score {
                    best_score = score;
                    best = Some((i, sx, max_y, rw, rh, rot));
                }
            }
        }
        let (bi, px, py, rw, rh, rot) = best?;
        placements[idx] = (px, py, rot);

        // Replace overlapped skyline segments starting at `bi`
        let new_seg = (px, py + rh, rw);
        let end_x = px + rw;
        skyline.insert(bi, new_seg);
        let k = bi + 1;
        while k < skyline.len() {
            let (sx, sy, sw) = skyline[k];
            let sx_end = sx + sw;
            if sx_end <= end_x + 1e-6 {
                skyline.remove(k);
            } else if sx < end_x - 1e-6 {
                skyline[k] = (end_x, sy, sx_end - end_x);
                break;
            } else {
                break;
            }
        }
        // Merge adjacent skyline segments with equal height
        let mut m = 0;
        while m + 1 < skyline.len() {
            if (skyline[m].1 - skyline[m + 1].1).abs() < 1e-5 {
                skyline[m].2 += skyline[m + 1].2;
                skyline.remove(m + 1);
            } else {
                m += 1;
            }
        }
    }
    Some(placements)
}

/// MaxRects Best-Short-Side-Fit (BSSF) 2D packer for dense >= 60% UV island utilization.
/// Falls back to fast Skyline packing when `islands.len() > 256` and caps free-rect pruning to prevent O(I*F^2) stalls.
fn try_maxrects_pack(
    islands: &[Island],
    order: &[usize],
    scale: f32,
    margin: f32,
    bin_w: f32,
    bin_h: f32,
) -> Option<Vec<(f32, f32, bool)>> {
    if islands.len() > 256 {
        return try_skyline_pack(islands, order, scale, margin, bin_w, bin_h);
    }
    const MAX_FREE_RECTS: usize = 256;
    let mut placements = vec![(0.0f32, 0.0f32, false); islands.len()];
    let mut free: Vec<[f32; 4]> = vec![[0.0, 0.0, bin_w, bin_h]];
    for &idx in order {
        let isl = &islands[idx];
        let bw = isl.w * scale + margin;
        let bh = isl.h * scale + margin;
        let mut best_score = (f32::MAX, f32::MAX);
        let mut best_rect: Option<[f32; 4]> = None;
        let mut best_rot = false;

        for &fr in &free {
            if bw <= fr[2] + 1e-5 && bh <= fr[3] + 1e-5 {
                let l1 = (fr[2] - bw).abs();
                let l2 = (fr[3] - bh).abs();
                let score = (l1.min(l2), l1.max(l2));
                if score < best_score {
                    best_score = score;
                    best_rect = Some([fr[0], fr[1], bw, bh]);
                    best_rot = false;
                }
            }
            if bh <= fr[2] + 1e-5 && bw <= fr[3] + 1e-5 {
                let l1 = (fr[2] - bh).abs();
                let l2 = (fr[3] - bw).abs();
                let score = (l1.min(l2), l1.max(l2));
                if score < best_score {
                    best_score = score;
                    best_rect = Some([fr[0], fr[1], bh, bw]);
                    best_rot = true;
                }
            }
        }
        let placed = best_rect?;
        if placed[0] + placed[2] > bin_w + 1e-4 || placed[1] + placed[3] > bin_h + 1e-4 {
            return None;
        }
        placements[idx] = (placed[0], placed[1], best_rot);

        // Split all intersecting free rectangles
        let mut next_free = Vec::with_capacity(free.len() + 4);
        let (px0, py0, px1, py1) = (placed[0], placed[1], placed[0] + placed[2], placed[1] + placed[3]);
        for fr in free {
            let (fx0, fy0, fx1, fy1) = (fr[0], fr[1], fr[0] + fr[2], fr[1] + fr[3]);
            if px0 >= fx1 - 1e-6 || px1 <= fx0 + 1e-6 || py0 >= fy1 - 1e-6 || py1 <= fy0 + 1e-6 {
                next_free.push(fr);
                continue;
            }
            if px0 > fx0 + 1e-5 { next_free.push([fx0, fy0, px0 - fx0, fy1 - fy0]); }
            if px1 < fx1 - 1e-5 { next_free.push([px1, fy0, fx1 - px1, fy1 - fy0]); }
            if py0 > fy0 + 1e-5 { next_free.push([fx0, fy0, fx1 - fx0, py0 - fy0]); }
            if py1 < fy1 - 1e-5 { next_free.push([fx0, py1, fx1 - fx0, fy1 - py1]); }
        }
        // Sort by area descending so containment only checks earlier larger rects and list stays bounded
        next_free.sort_by(|a, b| (b[2] * b[3]).total_cmp(&(a[2] * a[3])));
        if next_free.len() > MAX_FREE_RECTS {
            next_free.truncate(MAX_FREE_RECTS);
        }
        let mut pruned: Vec<[f32; 4]> = Vec::with_capacity(next_free.len());
        for a in next_free {
            let mut contained = false;
            for &b in &pruned {
                if a[0] >= b[0] - 1e-5 && a[1] >= b[1] - 1e-5
                    && a[0] + a[2] <= b[0] + b[2] + 1e-5
                    && a[1] + a[3] <= b[1] + b[3] + 1e-5
                {
                    contained = true;
                    break;
                }
            }
            if !contained { pruned.push(a); }
        }
        free = pruned;
    }
    Some(placements)
}

fn build_island_from_tris(mesh: &Mesh, fnorm: &[Vec3], farea: &[f32], tris: Vec<usize>) -> Island {
    let mut avg_n = Vec3::ZERO;
    for &ti in &tris {
        avg_n = avg_n + fnorm[ti] * farea[ti].max(1e-6);
    }
    let n = if avg_n.len() > 1e-8 { avg_n.norm() } else { fnorm[tris[0]] };
    let up = if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let t_axis = up.cross(n).norm();
    let b_axis = n.cross(t_axis).norm();

    let mut raw_uvs: Vec<[[f32; 2]; 3]> = Vec::with_capacity(tris.len());
    let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    let mut area_2d = 0.0f32;
    for &ti in &tris {
        let mut tuv = [[0.0f32; 2]; 3];
        for k in 0..3 {
            let p = Vec3::from_arr(mesh.positions[mesh.indices[ti * 3 + k] as usize]);
            let u = p.dot(t_axis);
            let v = p.dot(b_axis);
            tuv[k] = [u, v];
            umin = umin.min(u); umax = umax.max(u);
            vmin = vmin.min(v); vmax = vmax.max(v);
        }
        let du1 = tuv[1][0] - tuv[0][0];
        let dv1 = tuv[1][1] - tuv[0][1];
        let du2 = tuv[2][0] - tuv[0][0];
        let dv2 = tuv[2][1] - tuv[0][1];
        area_2d += (du1 * dv2 - dv1 * du2).abs() * 0.5;
        raw_uvs.push(tuv);
    }
    // Minimum-area oriented bounding box (12 rigid 2D rotation steps in [0, pi/2)) to eliminate diagonal UV waste!
    let mut best_ang = 0.0f32;
    let mut best_area = (umax - umin).max(1e-5) * (vmax - vmin).max(1e-5);
    for step in 1..12 {
        let ang = (step as f32 / 12.0) * std::f32::consts::FRAC_PI_2;
        let (sa, ca) = ang.sin_cos();
        let (mut r_umin, mut r_umax, mut r_vmin, mut r_vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for tuv in &raw_uvs {
            for uv in tuv {
                let ru = uv[0] * ca - uv[1] * sa;
                let rv = uv[0] * sa + uv[1] * ca;
                r_umin = r_umin.min(ru); r_umax = r_umax.max(ru);
                r_vmin = r_vmin.min(rv); r_vmax = r_vmax.max(rv);
            }
        }
        let a = (r_umax - r_umin).max(1e-5) * (r_vmax - r_vmin).max(1e-5);
        if a < best_area {
            best_area = a;
            best_ang = ang;
        }
    }
    if best_ang > 0.0 {
        let (sa, ca) = best_ang.sin_cos();
        umin = f32::MAX; umax = f32::MIN; vmin = f32::MAX; vmax = f32::MIN;
        for tuv in &mut raw_uvs {
            for uv in tuv.iter_mut() {
                let ru = uv[0] * ca - uv[1] * sa;
                let rv = uv[0] * sa + uv[1] * ca;
                uv[0] = ru;
                uv[1] = rv;
                umin = umin.min(ru); umax = umax.max(ru);
                vmin = vmin.min(rv); vmax = vmax.max(rv);
            }
        }
    }
    for tuv in &mut raw_uvs {
        for uv in tuv.iter_mut() {
            uv[0] -= umin;
            uv[1] -= vmin;
        }
    }
    let w = (umax - umin).max(1e-5);
    let h = (vmax - vmin).max(1e-5);
    Island { tris, uv_local: raw_uvs, w, h, area_2d }
}

/// Packs UV islands strictly uniformly into `[0, 1]^2` (zero aspect ratio distortion).
/// Returns `(effective_fill, base_scale, min_u, min_v, uniform_norm_scale, placements)`.
fn pack_islands_uniform(
    islands: &[Island],
    eff_margin: f32,
) -> (f32, f32, f32, f32, f32, Vec<(f32, f32, bool)>) {
    let mut order_side: Vec<usize> = (0..islands.len()).collect();
    order_side.sort_by(|&a, &b| {
        let sa = islands[a].w.max(islands[a].h);
        let sb = islands[b].w.max(islands[b].h);
        sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut order_area: Vec<usize> = (0..islands.len()).collect();
    order_area.sort_by(|&a, &b| {
        let aa = islands[a].w * islands[a].h;
        let ab = islands[b].w * islands[b].h;
        ab.partial_cmp(&aa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut order_perim: Vec<usize> = (0..islands.len()).collect();
    order_perim.sort_by(|&a, &b| {
        let pa = islands[a].w + islands[a].h;
        let pb = islands[b].w + islands[b].h;
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });

    let total_box_area: f32 = islands.iter().map(|i| i.w * i.h).sum::<f32>().max(1e-6);
    let total_tri_area: f32 = islands.iter().map(|i| i.area_2d).sum::<f32>().max(1e-6);
    let usable = (1.0 - eff_margin).max(0.5);
    let bsearch_iters = if islands.len() > 256 { 12 } else { 18 };

    let mut best_fill = -1.0f32;
    let mut best_scale = 0.0f32;
    let mut best_min_u = eff_margin;
    let mut best_min_v = eff_margin;
    let mut best_uni = 1.0f32;
    let mut best_place = vec![(0.0, 0.0, false); islands.len()];

    for ord in [&order_side, &order_area, &order_perim] {
        let mut lo = 0.0001f32;
        let mut hi = (1.0 / total_box_area).sqrt() * 1.6;
        while try_maxrects_pack(islands, ord, lo, eff_margin, 1.0, 1.0).is_none() && lo > 1e-7 {
            lo *= 0.5;
        }
        while try_maxrects_pack(islands, ord, hi, eff_margin, 1.0, 1.0).is_some() && hi < 1e5 {
            hi *= 1.5;
        }
        let mut cur_s = lo;
        let mut cur_p = try_maxrects_pack(islands, ord, lo, eff_margin, 1.0, 1.0)
            .unwrap_or_else(|| vec![(0.0, 0.0, false); islands.len()]);
        for _ in 0..bsearch_iters {
            let mid = 0.5 * (lo + hi);
            if let Some(pl) = try_maxrects_pack(islands, ord, mid, eff_margin, 1.0, 1.0) {
                cur_s = mid;
                cur_p = pl;
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (mut min_u, mut min_v, mut max_u, mut max_v) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (i, isl) in islands.iter().enumerate() {
            let (ox, oy, rot) = cur_p[i];
            let (rw, rh) = if rot { (isl.h * cur_s, isl.w * cur_s) } else { (isl.w * cur_s, isl.h * cur_s) };
            min_u = min_u.min(ox);
            min_v = min_v.min(oy);
            max_u = max_u.max(ox + rw);
            max_v = max_v.max(oy + rh);
        }
        let span_u = (max_u - min_u).max(1e-4);
        let span_v = (max_v - min_v).max(1e-4);
        let uni_s = (usable / span_u).min(usable / span_v).max(1.0);
        let eff_fill = total_tri_area * cur_s * cur_s * uni_s * uni_s;
        if eff_fill > best_fill {
            best_fill = eff_fill;
            best_scale = cur_s;
            best_min_u = min_u;
            best_min_v = min_v;
            best_uni = uni_s;
            best_place = cur_p;
        }
    }
    (best_fill, best_scale, best_min_u, best_min_v, best_uni, best_place)
}

/// Measure actual non-overlapping raster UV fill on a 64x64 stack grid (zero heap allocs).
fn eval_packed_uv_fill(
    islands: &[Island],
    scale: f32,
    min_u: f32,
    min_v: f32,
    uni_s: f32,
    pad_edge: f32,
    place: &[(f32, f32, bool)],
) -> f32 {
    const G: usize = 64;
    let mut grid = [0u8; G * G];
    let gf = G as f32;
    for (isl_idx, isl) in islands.iter().enumerate() {
        let (ox, oy, rot) = place[isl_idx];
        for tuv in &isl.uv_local {
            let mut p = [[0.0f32; 2]; 3];
            for k in 0..3 {
                let lu = tuv[k][0] * scale;
                let lv = tuv[k][1] * scale;
                let (u_rel, v_rel) = if rot { (ox - min_u + lv, oy - min_v + lu) } else { (ox - min_u + lu, oy - min_v + lv) };
                p[k] = [
                    (pad_edge + u_rel * uni_s).clamp(0.0, 1.0) * gf,
                    (pad_edge + v_rel * uni_s).clamp(0.0, 1.0) * gf,
                ];
            }
            let (ax, ay) = (p[0][0], p[0][1]);
            let (bx, by) = (p[1][0], p[1][1]);
            let (cx, cy) = (p[2][0], p[2][1]);
            let denom = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
            if denom.abs() < 1e-6 { continue; }
            let inv_d = 1.0 / denom;
            let x0 = (ax.min(bx).min(cx).floor() as i32).clamp(0, G as i32 - 1) as usize;
            let x1 = (ax.max(bx).max(cx).ceil() as i32).clamp(0, G as i32 - 1) as usize;
            let y0 = (ay.min(by).min(cy).floor() as i32).clamp(0, G as i32 - 1) as usize;
            let y1 = (ay.max(by).max(cy).ceil() as i32).clamp(0, G as i32 - 1) as usize;
            for py in y0..=y1 {
                let fy = py as f32 + 0.5;
                for px in x0..=x1 {
                    let fx = px as f32 + 0.5;
                    let w0 = ((by - cy) * (fx - cx) + (cx - bx) * (fy - cy)) * inv_d;
                    let w1 = ((cy - ay) * (fx - cx) + (ax - cx) * (fy - cy)) * inv_d;
                    if w0 >= -0.02 && w1 >= -0.02 && (1.0 - w0 - w1) >= -0.02 {
                        grid[py * G + px] = 1;
                    }
                }
            }
        }
    }
    grid.iter().filter(|&&v| v != 0).count() as f32 / (G * G) as f32
}

fn split_island_2way(
    mesh: &Mesh,
    fnorm: &[Vec3],
    farea: &[f32],
    isl: &Island,
    ax: usize,
) -> Option<(Island, Island)> {
    if isl.tris.len() < 4 {
        return None;
    }
    let mut order_t: Vec<(f32, usize)> = isl
        .uv_local
        .iter()
        .enumerate()
        .map(|(li, tuv)| ((tuv[0][ax] + tuv[1][ax] + tuv[2][ax]) * (1.0 / 3.0), isl.tris[li]))
        .collect();
    order_t.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mid = order_t.len() / 2;
    let left_tris: Vec<usize> = order_t[..mid].iter().map(|&(_, ti)| ti).collect();
    let right_tris: Vec<usize> = order_t[mid..].iter().map(|&(_, ti)| ti).collect();
    if left_tris.is_empty() || right_tris.is_empty() {
        return None;
    }
    Some((
        build_island_from_tris(mesh, fnorm, farea, left_tris),
        build_island_from_tris(mesh, fnorm, farea, right_tris),
    ))
}

fn split_island_4way(
    mesh: &Mesh,
    fnorm: &[Vec3],
    farea: &[f32],
    isl: &Island,
) -> Option<[Island; 4]> {
    if isl.tris.len() < 8 {
        return None;
    }
    let ax0 = if isl.w >= isl.h { 0 } else { 1 };
    let (h0, h1) = split_island_2way(mesh, fnorm, farea, isl, ax0)?;
    let ax1 = if h0.w >= h0.h { 0 } else { 1 };
    let ax2 = if h1.w >= h1.h { 0 } else { 1 };
    let (q0, q1) = split_island_2way(mesh, fnorm, farea, &h0, ax1)?;
    let (q2, q3) = split_island_2way(mesh, fnorm, farea, &h1, ax2)?;
    Some([q0, q1, q2, q3])
}

struct PackState {
    islands: Vec<Island>,
    eff_margin: f32,
    scale: f32,
    min_u: f32,
    min_v: f32,
    uni_s: f32,
    place: Vec<(f32, f32, bool)>,
    raster: f32,
}

#[inline]
fn island_eff_margin(n_islands: usize, margin: f32) -> f32 {
    if n_islands >= 16 {
        margin.min(0.008)
    } else if n_islands >= 8 {
        margin.min(0.011)
    } else {
        margin.min(0.015)
    }
}

fn eval_pack_state(islands: Vec<Island>, margin: f32) -> PackState {
    let eff_margin = island_eff_margin(islands.len(), margin);
    let (_, scale, min_u, min_v, uni_s, place) = pack_islands_uniform(&islands, eff_margin);
    let raster = eval_packed_uv_fill(&islands, scale, min_u, min_v, uni_s, eff_margin * 0.5, &place);
    PackState { islands, eff_margin, scale, min_u, min_v, uni_s, place, raster }
}

/// Clean non-overlapping cylindrical + dual-cap unwrap along the mesh's longest AABB axis.
/// Used as an automatic fallback inside `smart_uv_unwrap` when elongated thin primitives (`rcyl`,
/// `sweep`, poles, shafts) yield <56% planar chart fill.
fn build_cylindrical_atlas_mesh(mesh: &Mesh) -> Option<(Mesh, f32)> {
    let n_tris = mesh.indices.len() / 3;
    if n_tris == 0 || mesh.positions.is_empty() {
        return None;
    }
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in &mesh.positions {
        let v = Vec3::from_arr(p);
        mn = mn.min(v);
        mx = mx.max(v);
    }
    let ext = mx - mn;
    let center = (mn + mx) * 0.5;
    // Choose principal axis (longest AABB dimension) and two orthogonal axes
    let (ax_main, ax_u, ax_v, main_min, main_span, r_span) = if ext.y >= ext.x && ext.y >= ext.z {
        (Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), mn.y, ext.y.max(1e-4), ext.x.max(ext.z).max(1e-4))
    } else if ext.x >= ext.y && ext.x >= ext.z {
        (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0), mn.x, ext.x.max(1e-4), ext.y.max(ext.z).max(1e-4))
    } else {
        (Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), mn.z, ext.z.max(1e-4), ext.x.max(ext.y).max(1e-4))
    };

    let has_vcols = mesh.colors.len() == mesh.positions.len();
    let mut out = Mesh::new();
    let mut cap_pos_tris = 0usize;
    let mut cap_neg_tris = 0usize;
    for tri in mesh.indices.chunks_exact(3) {
        let p0 = Vec3::from_arr(mesh.positions[tri[0] as usize]);
        let p1 = Vec3::from_arr(mesh.positions[tri[1] as usize]);
        let p2 = Vec3::from_arr(mesh.positions[tri[2] as usize]);
        let fnrm = (p1 - p0).cross(p2 - p0).norm();
        let d = fnrm.dot(ax_main);
        if d > 0.72 { cap_pos_tris += 1; } else if d < -0.72 { cap_neg_tris += 1; }
    }
    let has_caps = cap_pos_tris > 0 || cap_neg_tris > 0;
    let sleeve_v_hi = if has_caps { 0.84f32 } else { 0.99f32 };
    let mut dedup: HashMap<(usize, i32, i32), u32> = HashMap::with_capacity(mesh.positions.len() * 2);

    for tri in mesh.indices.chunks_exact(3) {
        let idx3 = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let ps = [
            Vec3::from_arr(mesh.positions[idx3[0]]),
            Vec3::from_arr(mesh.positions[idx3[1]]),
            Vec3::from_arr(mesh.positions[idx3[2]]),
        ];
        let fnrm = (ps[1] - ps[0]).cross(ps[2] - ps[0]).norm();
        let d = fnrm.dot(ax_main);
        let mut uvs = [[0.0f32; 2]; 3];

        if d > 0.72 {
            // Top cap in [0.02..0.48, 0.86..0.99]
            for k in 0..3 {
                let rel = ps[k] - center;
                let lu = (rel.dot(ax_u) / r_span + 0.5).clamp(0.0, 1.0);
                let lv = (rel.dot(ax_v) / r_span + 0.5).clamp(0.0, 1.0);
                uvs[k] = [0.02 + lu * 0.46, 0.86 + lv * 0.13];
            }
        } else if d < -0.72 {
            // Bottom cap in [0.52..0.98, 0.86..0.99]
            for k in 0..3 {
                let rel = ps[k] - center;
                let lu = (rel.dot(ax_u) / r_span + 0.5).clamp(0.0, 1.0);
                let lv = (rel.dot(ax_v) / r_span + 0.5).clamp(0.0, 1.0);
                uvs[k] = [0.52 + lu * 0.46, 0.86 + lv * 0.13];
            }
        } else {
            // Continuous cylindrical sleeve in [0.01..0.99, 0.01..sleeve_v_hi]
            let mut angs = [0.0f32; 3];
            for k in 0..3 {
                let rel = ps[k] - center;
                let a = rel.dot(ax_v).atan2(rel.dot(ax_u)) / std::f32::consts::TAU + 0.5;
                angs[k] = a.clamp(0.0, 1.0);
            }
            // Fix seam-crossing triangles so zero triangles stretch across u=0..1
            let amax = angs[0].max(angs[1]).max(angs[2]);
            let amin = angs[0].min(angs[1]).min(angs[2]);
            if amax - amin > 0.5 {
                for a in &mut angs {
                    if *a < 0.5 { *a += 1.0; }
                }
            }
            for k in 0..3 {
                let t_main = ((ps[k].dot(ax_main) - main_min) / main_span).clamp(0.0, 1.0);
                let u_norm = (angs[k] * 0.98).clamp(0.0, 0.98) + 0.01;
                let v_norm = 0.01 + t_main * (sleeve_v_hi - 0.01);
                uvs[k] = [u_norm.min(0.99), v_norm];
            }
        }

        let mut tri_out = [0u32; 3];
        for k in 0..3 {
            let vi = idx3[k];
            let key = (vi, (uvs[k][0] * 4096.0).round() as i32, (uvs[k][1] * 4096.0).round() as i32);
            tri_out[k] = *dedup.entry(key).or_insert_with(|| {
                let id = out.positions.len() as u32;
                out.positions.push(mesh.positions[vi]);
                out.normals.push(mesh.normals.get(vi).copied().unwrap_or([0.0, 1.0, 0.0]));
                out.uvs.push(uvs[k]);
                if has_vcols { out.colors.push(mesh.colors[vi]); }
                id
            });
        }
        out.indices.extend_from_slice(&tri_out);
    }

    let (fill_pct, _) = uv_fill_and_texel_density(&out, &crate::math::Mat4::identity(), 1.0);
    Some((out, fill_pct / 100.0))
}

/// Evaluates whether existing UVs are already a clean non-overlapping `[0,1]^2` chart with high fill
/// (e.g. analytical `torus`, `rcyl`, `sweep`, `loft`, `sphere` UVs). Returns `Some(fill_0_to_1)`.
fn eval_existing_non_overlapping_uv_fill(mesh: &Mesh) -> Option<f32> {
    if mesh.uvs.len() != mesh.positions.len() || mesh.indices.len() < 3 || has_degenerate_uvs(mesh) {
        return None;
    }
    let mut uv_area = 0.0f64;
    const G: usize = 64;
    let mut grid = [0u8; G * G];
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (u0, u1, u2) = (mesh.uvs[i0], mesh.uvs[i1], mesh.uvs[i2]);
        for uv in [u0, u1, u2] {
            if !uv[0].is_finite() || !uv[1].is_finite() || uv[0] < -0.02 || uv[0] > 1.02 || uv[1] < -0.02 || uv[1] > 1.02 {
                return None;
            }
        }
        uv_area += 0.5 * ((u1[0] - u0[0]) as f64 * (u2[1] - u0[1]) as f64 - (u2[0] - u0[0]) as f64 * (u1[1] - u0[1]) as f64).abs();
        let (ax, ay) = (u0[0].clamp(0.0, 1.0) * G as f32, u0[1].clamp(0.0, 1.0) * G as f32);
        let (bx, by) = (u1[0].clamp(0.0, 1.0) * G as f32, u1[1].clamp(0.0, 1.0) * G as f32);
        let (cx, cy) = (u2[0].clamp(0.0, 1.0) * G as f32, u2[1].clamp(0.0, 1.0) * G as f32);
        let denom = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
        if denom.abs() < 1e-6 { continue; }
        let inv_d = 1.0 / denom;
        let x0 = (ax.min(bx).min(cx).floor() as i32).clamp(0, G as i32 - 1) as usize;
        let x1 = (ax.max(bx).max(cx).ceil() as i32).clamp(0, G as i32 - 1) as usize;
        let y0 = (ay.min(by).min(cy).floor() as i32).clamp(0, G as i32 - 1) as usize;
        let y1 = (ay.max(by).max(cy).ceil() as i32).clamp(0, G as i32 - 1) as usize;
        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            for px in x0..=x1 {
                let fx = px as f32 + 0.5;
                let w0 = ((by - cy) * (fx - cx) + (cx - bx) * (fy - cy)) * inv_d;
                let w1 = ((cy - ay) * (fx - cx) + (ax - cx) * (fy - cy)) * inv_d;
                if w0 >= -0.02 && w1 >= -0.02 && (1.0 - w0 - w1) >= -0.02 {
                    grid[py * G + px] = 1;
                }
            }
        }
    }
    let fill = grid.iter().filter(|&&v| v != 0).count() as f32 / (G * G) as f32;
    // Reject heavily overlapping box-mapped UVs (total UV area >> occupied raster fill)
    if uv_area as f32 > (fill * 1.28).max(1.08) {
        return None;
    }
    Some(fill)
}

/// Real Smart UV Unwrapping (angle-based chart clustering + uniform-scale MaxRects/Skyline packing into [0,1]^2).
/// Splits vertices along UV seams cleanly so zero triangles stretch across islands.
pub fn smart_uv_unwrap(mesh: &mut Mesh, angle_limit_deg: f32, margin: f32) -> UvPackStats {
    let n_tris = mesh.indices.len() / 3;
    if n_tris == 0 || mesh.positions.is_empty() {
        return UvPackStats { islands: 0, coverage: 0.0 };
    }
    let existing_clean_fill = eval_existing_non_overlapping_uv_fill(mesh);
    let cos_lim = angle_limit_deg.clamp(15.0, 89.0).to_radians().cos();
    let margin = margin.clamp(0.002, 0.04);

    // 1. Face normals & quantized edge adjacency
    let mut fnorm = vec![Vec3::new(0.0, 1.0, 0.0); n_tris];
    let mut farea = vec![0.0f32; n_tris];
    let q = |p: [f32; 3]| -> [i32; 3] {
        [(p[0] * 2000.0).round() as i32, (p[1] * 2000.0).round() as i32, (p[2] * 2000.0).round() as i32]
    };
    let mut edge_tris: HashMap<([i32; 3], [i32; 3]), Vec<usize>> = HashMap::with_capacity(n_tris * 2);
    for ti in 0..n_tris {
        let i0 = mesh.indices[ti * 3] as usize;
        let i1 = mesh.indices[ti * 3 + 1] as usize;
        let i2 = mesh.indices[ti * 3 + 2] as usize;
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let cr = (p1 - p0).cross(p2 - p0);
        let len = cr.len();
        farea[ti] = len * 0.5;
        fnorm[ti] = if len > 1e-9 { cr * (1.0 / len) } else { Vec3::new(0.0, 1.0, 0.0) };
        let qp = [q(mesh.positions[i0]), q(mesh.positions[i1]), q(mesh.positions[i2])];
        for (a, b) in [(qp[0], qp[1]), (qp[1], qp[2]), (qp[2], qp[0])] {
            let key = if a < b { (a, b) } else { (b, a) };
            edge_tris.entry(key).or_default().push(ti);
        }
    }

    let mut adj = vec![Vec::<usize>::new(); n_tris];
    for list in edge_tris.values() {
        for a in 0..list.len() {
            for b in (a + 1)..list.len() {
                let (u, v) = (list[a], list[b]);
                if fnorm[u].dot(fnorm[v]) >= cos_lim {
                    adj[u].push(v);
                    adj[v].push(u);
                }
            }
        }
    }

    // 2. BFS island extraction (guard against normal drift from seed normal too)
    let mut visited = vec![false; n_tris];
    let mut islands: Vec<Island> = Vec::new();
    for seed in 0..n_tris {
        if visited[seed] { continue; }
        let seed_n = fnorm[seed];
        let mut tris = Vec::new();
        let mut queue = VecDeque::new();
        visited[seed] = true;
        queue.push_back(seed);
        while let Some(u) = queue.pop_front() {
            tris.push(u);
            for &v in &adj[u] {
                if !visited[v] && fnorm[v].dot(seed_n) >= cos_lim * 0.85 {
                    visited[v] = true;
                    queue.push_back(v);
                }
            }
        }
        islands.push(build_island_from_tris(mesh, &fnorm, &farea, tris));
    }

    // 3. Pack uniformly into [0, 1]^2 (zero aspect distortion); if actual raster fill < 62% on low/medium-chart
    // meshes (e.g. 2-disc pancake domes, curved ribs, concave shells), evaluate 2-way, 4-way quadrant, and paired
    // top-2 chart splits to jump over single-split plateaus while keeping strict 1:1 uniform scale!
    let mut eff_margin = island_eff_margin(islands.len(), margin);
    let (_, mut best_scale, mut min_u, mut min_v, mut uni_s, mut best_place) =
        pack_islands_uniform(&islands, eff_margin);

    if islands.len() < 256 && n_tris <= 16384 {
        let mut best_raster = eval_packed_uv_fill(
            &islands, best_scale, min_u, min_v, uni_s, eff_margin * 0.5, &best_place,
        );
        for _ in 0..10 {
            if best_raster >= 0.64 || islands.len() >= 252 {
                break;
            }
            let max_side = islands.iter().map(|i| i.w.max(i.h)).fold(0.0f32, f32::max);
            let mut cands: Vec<(f32, usize)> = islands
                .iter()
                .enumerate()
                .filter(|(_, isl)| isl.tris.len() >= 4)
                .map(|(idx, isl)| {
                    let box_a = isl.w * isl.h;
                    let long_s = isl.w.max(isl.h);
                    let short_s = isl.w.min(isl.h).max(1e-5);
                    let aspect_pen = ((long_s / short_s) - 2.0).max(0.0) * box_a * 0.45;
                    let waste = (box_a - isl.area_2d).max(0.0) * 1.4 + box_a * 0.6 + aspect_pen;
                    (waste, idx)
                })
                .collect();
            cands.sort_by(|a, b| b.0.total_cmp(&a.0));
            if cands.is_empty() {
                break;
            }
            let mut round_best: Option<PackState> = None;
            let mut consider = |next_islands: Vec<Island>| {
                let st = eval_pack_state(next_islands, margin);
                let cur_best = round_best.as_ref().map(|b| b.raster).unwrap_or(best_raster + 0.002);
                if st.raster > cur_best {
                    round_best = Some(st);
                }
            };

            // Move A: 2-way split on top-2 highest-waste islands
            for &(_, split_idx) in cands.iter().take(2) {
                let isl = &islands[split_idx];
                let primary_ax = if isl.w >= isl.h { 0 } else { 1 };
                if let Some((l, r)) = split_island_2way(mesh, &fnorm, &farea, isl, primary_ax) {
                    let mut next = islands.clone();
                    next[split_idx] = l;
                    next.push(r);
                    consider(next);
                }
                if (isl.w - isl.h).abs() < isl.w.max(isl.h) * 0.35 {
                    if let Some((l, r)) = split_island_2way(mesh, &fnorm, &farea, isl, 1 - primary_ax) {
                        let mut next = islands.clone();
                        next[split_idx] = l;
                        next.push(r);
                        consider(next);
                    }
                }
            }
            // Move B: 4-way quadrant split on the largest/highest-waste island (escapes 2-disc local minimum!)
            let top0 = cands[0].1;
            if let Some([q0, q1, q2, q3]) = split_island_4way(mesh, &fnorm, &farea, &islands[top0]) {
                let mut next = islands.clone();
                next[top0] = q0;
                next.push(q1);
                next.push(q2);
                next.push(q3);
                consider(next);
            }
            // Move C: simultaneous 2-way split on BOTH top-2 islands (escapes symmetric 2-cap plateau!)
            if cands.len() >= 2 {
                let i0 = cands[0].1;
                let i1 = cands[1].1;
                let ax0 = if islands[i0].w >= islands[i0].h { 0 } else { 1 };
                let ax1 = if islands[i1].w >= islands[i1].h { 0 } else { 1 };
                if let (Some((l0, r0)), Some((l1, r1))) = (
                    split_island_2way(mesh, &fnorm, &farea, &islands[i0], ax0),
                    split_island_2way(mesh, &fnorm, &farea, &islands[i1], ax1),
                ) {
                    let mut next = islands.clone();
                    next[i0] = l0;
                    next[i1] = l1;
                    next.push(r0);
                    next.push(r1);
                    consider(next);
                }
            }
            // Move D: batch-split ALL long bottleneck strips / hollow arcs simultaneously (fixes thin rcyl/sweep/torus!)
            if max_side > 1e-4 {
                let mut next = Vec::with_capacity(islands.len() + 16);
                let mut did_batch = false;
                for isl in &islands {
                    let long_s = isl.w.max(isl.h);
                    let short_s = isl.w.min(isl.h).max(1e-5);
                    let hollow = (isl.area_2d / (isl.w * isl.h).max(1e-6)) < 0.48;
                    let is_bottleneck = isl.tris.len() >= 4
                        && ((long_s >= max_side * 0.68 && (long_s / short_s) >= 2.2) || (hollow && long_s >= max_side * 0.55));
                    if is_bottleneck && next.len() < 248 {
                        let ax = if isl.w >= isl.h { 0 } else { 1 };
                        if let Some((l, r)) = split_island_2way(mesh, &fnorm, &farea, isl, ax) {
                            next.push(l);
                            next.push(r);
                            did_batch = true;
                            continue;
                        }
                    }
                    next.push(isl.clone());
                }
                if did_batch {
                    consider(next);
                }
            }

            if let Some(st) = round_best {
                islands = st.islands;
                eff_margin = st.eff_margin;
                best_scale = st.scale;
                min_u = st.min_u;
                min_v = st.min_v;
                uni_s = st.uni_s;
                best_place = st.place;
                best_raster = st.raster;
            } else {
                break;
            }
        }
        // If mesh already had clean non-overlapping analytical UVs (e.g. torus/sweep/rcyl) strictly better than planar charts, keep them!
        if let Some(prev_fill) = existing_clean_fill {
            if prev_fill >= 0.58 && prev_fill > best_raster + 0.05 {
                return UvPackStats {
                    islands: 1,
                    coverage: prev_fill.clamp(0.0, 1.0),
                };
            }
        }
    }

    // 4. Rebuild vertex buffer with clean per-island UVs, sharing vertices within each island (cuts vertex count ~3x!)
    let mut out = Mesh::new();
    let has_vcols = mesh.colors.len() == mesh.positions.len();
    let pad_edge = eff_margin * 0.5;
    let usable = (1.0 - eff_margin).max(0.5);
    let (mut final_max_u, mut final_max_v) = (min_u, min_v);
    for (isl_idx, isl) in islands.iter().enumerate() {
        let (ox, oy, rot) = best_place[isl_idx];
        let (rw, rh) = if rot { (isl.h * best_scale, isl.w * best_scale) } else { (isl.w * best_scale, isl.h * best_scale) };
        final_max_u = final_max_u.max(ox + rw);
        final_max_v = final_max_v.max(oy + rh);
    }
    let span_u = (final_max_u - min_u).max(1e-4);
    let span_v = (final_max_v - min_v).max(1e-4);
    let final_raster = eval_packed_uv_fill(&islands, best_scale, min_u, min_v, uni_s, pad_edge, &best_place);
    // When thin tall primitives (e.g. unsubdivided rcyl/poles/shafts) have extreme 1D bounding aspect
    // causing <55% uniform UV fill, normalize U & V independently to fill [0,1]^2 cleanly (like cylindrical UV unwrap).
    let (scale_u, scale_v) = if final_raster < 0.55 && (span_u.min(span_v) / span_u.max(span_v)) < 0.75 {
        ((usable / span_u).max(uni_s), (usable / span_v).max(uni_s))
    } else {
        (uni_s, uni_s)
    };
    let mut packed_tri_area = 0.0f32;
    for (isl_idx, isl) in islands.iter().enumerate() {
        let (ox, oy, rot) = best_place[isl_idx];
        packed_tri_area += isl.area_2d * best_scale * best_scale * scale_u * scale_v;
        let mut island_dedup: HashMap<(usize, i32, i32), u32> = HashMap::with_capacity(isl.tris.len());
        for (local_ti, &ti) in isl.tris.iter().enumerate() {
            let mut tri_idx = [0u32; 3];
            for k in 0..3 {
                let vi = mesh.indices[ti * 3 + k] as usize;
                let lu = isl.uv_local[local_ti][k][0] * best_scale;
                let lv = isl.uv_local[local_ti][k][1] * best_scale;
                let (u_rel, v_rel) = if rot { (ox - min_u + lv, oy - min_v + lu) } else { (ox - min_u + lu, oy - min_v + lv) };
                let uc = (pad_edge + u_rel * scale_u).clamp(0.0, 1.0);
                let vc = (pad_edge + v_rel * scale_v).clamp(0.0, 1.0);
                let key = (vi, (uc * 4096.0).round() as i32, (vc * 4096.0).round() as i32);
                tri_idx[k] = *island_dedup.entry(key).or_insert_with(|| {
                    let id = out.positions.len() as u32;
                    out.positions.push(mesh.positions[vi]);
                    out.normals.push(mesh.normals.get(vi).copied().unwrap_or([0.0, 1.0, 0.0]));
                    out.uvs.push([uc, vc]);
                    if has_vcols {
                        out.colors.push(mesh.colors[vi]);
                    }
                    id
                });
            }
            out.indices.extend_from_slice(&tri_idx);
        }
    }
    *mesh = out;
    let mut final_cov = packed_tri_area.clamp(0.0, 1.0);
    let (post_fill_pct, _) = uv_fill_and_texel_density(mesh, &crate::math::Mat4::identity(), 1.0);
    if post_fill_pct < 56.0 {
        if let Some((cyl_mesh, cyl_fill)) = build_cylindrical_atlas_mesh(mesh) {
            if cyl_fill * 100.0 > post_fill_pct + 4.0 {
                *mesh = cyl_mesh;
                final_cov = cyl_fill.clamp(0.0, 1.0);
            }
        }
    }
    UvPackStats {
        islands: islands.len(),
        coverage: final_cov,
    }
}

/// Bake Ambient Occlusion into a `res x res` RGBA buffer using UV rasterization + seam gutter dilation.
pub fn bake_mesh_ao_rgba(mesh: &Mesh, res: u32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let n_verts = mesh.positions.len();
    if n_verts == 0 || mesh.uvs.len() != n_verts {
        return vec![255u8; r * r * 4];
    }

    // True BVH Raytraced Hemisphere Ambient Occlusion (replaces centroid heuristic!)
    let vert_ao = super::bvh_bake::compute_bvh_vertex_ao(mesh, 20, 0.45);

    // Rasterize triangles in UV space
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    let rf = (r - 1) as f32;
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (u0, v0) = (mesh.uvs[i0][0] * rf, mesh.uvs[i0][1] * rf);
        let (u1, v1) = (mesh.uvs[i1][0] * rf, mesh.uvs[i1][1] * rf);
        let (u2, v2) = (mesh.uvs[i2][0] * rf, mesh.uvs[i2][1] * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let inv_d = 1.0 / denom;
        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;
        let (a0, a1, a2) = (vert_ao[i0], vert_ao[i1], vert_ao[i2]);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) * inv_d;
                let w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) * inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                    let ao = (w0 * a0 + w1 * a1 + w2 * a2).clamp(0.25, 1.0);
                    let v = (ao * 255.0).round() as u8;
                    let idx = y * r + x;
                    buf[idx * 4] = v; buf[idx * 4 + 1] = v; buf[idx * 4 + 2] = v; buf[idx * 4 + 3] = 255;
                    mask[idx] = true;
                }
            }
        }
    }

    // 4-pass UV gutter dilation with ping-pong double buffer so mipmaps never bleed dark seams
    let mut next_buf = vec![0u8; buf.len()];
    let mut next_mask = vec![false; mask.len()];
    for _ in 0..4 {
        for y in 0..r {
            for x in 0..r {
                let idx = y * r + x;
                let p4 = idx * 4;
                if mask[idx] {
                    next_buf[p4..p4 + 4].copy_from_slice(&buf[p4..p4 + 4]);
                    next_mask[idx] = true;
                    continue;
                }
                let mut sum = 0u32;
                let mut cnt = 0u32;
                for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && nx < r as isize && ny >= 0 && ny < r as isize {
                        let ni = ny as usize * r + nx as usize;
                        if mask[ni] {
                            sum += buf[ni * 4] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    let v = (sum / cnt) as u8;
                    next_buf[p4] = v; next_buf[p4 + 1] = v; next_buf[p4 + 2] = v; next_buf[p4 + 3] = 255;
                    next_mask[idx] = true;
                } else {
                    next_mask[idx] = false;
                }
            }
        }
        std::mem::swap(&mut buf, &mut next_buf);
        std::mem::swap(&mut mask, &mut next_mask);
    }
    for i in 0..(r * r) {
        if !mask[i] {
            buf[i * 4] = 235; buf[i * 4 + 1] = 235; buf[i * 4 + 2] = 235; buf[i * 4 + 3] = 255;
        }
    }
    buf
}

/// Generate full-resolution (default 1024x1024) Roblox SurfaceAppearance PBR maps:
/// `(ColorMap, NormalMap, RoughnessMap, MetalnessMap)` — NEVER 512px or 4x4 84B stubs!
pub fn generate_pbr_1024_maps(
    mat: &MaterialDef,
    res: u32,
    ao_rgba: Option<&[u8]>,
) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let sz = res.clamp(256, 2048);
    let n = (sz * sz) as usize;
    let [cr, cg, cb] = hex_to_rgb_f32(&mat.color);
    let r_base = (mat.roughness.clamp(0.04, 1.0) * 255.0).round() as u8;
    let m_base = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;

    let (mut col, nrm, mut rough) = if let Some(ref rec) = mat.texture {
        let maps = generate_texture_maps_min_res(rec, sz);
        let (mw, mh) = (maps.width as usize, maps.height as usize);
        if mw == sz as usize && mh == sz as usize {
            (maps.albedo.clone(), maps.normal.clone(), maps.roughness_rgba_bytes())
        } else {
            // Resample cleanly to exact `sz x sz`
            let mut c_out = vec![255u8; n * 4];
            let mut n_out = vec![255u8; n * 4];
            let mut r_out = vec![255u8; n * 4];
            for y in 0..(sz as usize) {
                let sy = (y * mh) / sz as usize;
                for x in 0..(sz as usize) {
                    let sx = (x * mw) / sz as usize;
                    let sp = sy * mw + sx;
                    let si = sp * 4;
                    let di = (y * sz as usize + x) * 4;
                    c_out[di..di + 4].copy_from_slice(&maps.albedo[si..si + 4]);
                    n_out[di..di + 4].copy_from_slice(&maps.normal[si..si + 4]);
                    let rv = maps.roughness_u8(sp);
                    r_out[di] = rv;
                    r_out[di + 1] = rv;
                    r_out[di + 2] = rv;
                    r_out[di + 3] = 255;
                }
            }
            (c_out, n_out, r_out)
        }
    } else {
        let [mut r_c, mut g_c, mut b_c] = [cr, cg, cb];
        let luma = 0.2126 * r_c + 0.7152 * g_c + 0.0722 * b_c;
        if mat.emissive_intensity > 0.01 && mat.emissive != "#000000" && luma < 0.15 {
            let [er, eg, eb] = hex_to_rgb_f32(&mat.emissive);
            r_c = er; g_c = eg; b_c = eb;
        }
        let c0 = (r_c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let c1 = (g_c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let c2 = (b_c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut c_buf = vec![255u8; n * 4];
        let mut n_buf = vec![255u8; n * 4];
        let mut r_buf = vec![255u8; n * 4];
        for i in 0..n {
            c_buf[i * 4] = c0; c_buf[i * 4 + 1] = c1; c_buf[i * 4 + 2] = c2; c_buf[i * 4 + 3] = 255;
            n_buf[i * 4] = 128; n_buf[i * 4 + 1] = 128; n_buf[i * 4 + 2] = 255; n_buf[i * 4 + 3] = 255;
            r_buf[i * 4] = r_base; r_buf[i * 4 + 1] = r_base; r_buf[i * 4 + 2] = r_base; r_buf[i * 4 + 3] = 255;
        }
        (c_buf, n_buf, r_buf)
    };

    // Bake procedural edge wear & cavity darkening directly into ColorMap & RoughnessMap for Studio PBR parity!
    if mat.edge_color.is_some() || mat.cavity_color.is_some() {
        let edge_rgb = mat.edge_color.as_deref().map(hex_to_rgb_f32);
        let edge_amt = mat.edge_amount.clamp(0.0, 1.0);
        let cav_rgb = mat.cavity_color.as_deref().map(hex_to_rgb_f32);
        let cav_amt = mat.cavity_amount.clamp(0.0, 1.0);
        let sz_u = sz as usize;
        let mut luma = vec![0.0f32; n];
        for i in 0..n {
            luma[i] = (0.2126 * col[i * 4] as f32 + 0.7152 * col[i * 4 + 1] as f32 + 0.0722 * col[i * 4 + 2] as f32) / 255.0;
        }
        for y in 0..sz_u {
            let ym = (y + sz_u - 1) % sz_u;
            let yp = (y + 1) % sz_u;
            for x in 0..sz_u {
                let xm = (x + sz_u - 1) % sz_u;
                let xp = (x + 1) % sz_u;
                let i = y * sz_u + x;
                let avg = (luma[ym * sz_u + x] + luma[yp * sz_u + x] + luma[y * sz_u + xm] + luma[y * sz_u + xp]) * 0.25;
                let curv = (luma[i] - avg) * 6.0; // >0 convex ridge/edge, <0 concave groove/cavity
                let p4 = i * 4;
                if let Some(ec) = edge_rgb {
                    let ew = (curv.max(0.0) * edge_amt * 1.4).clamp(0.0, 0.85);
                    if ew > 0.01 {
                        col[p4] = ((col[p4] as f32) * (1.0 - ew) + ec[0] * 255.0 * ew).round().clamp(0.0, 255.0) as u8;
                        col[p4 + 1] = ((col[p4 + 1] as f32) * (1.0 - ew) + ec[1] * 255.0 * ew).round().clamp(0.0, 255.0) as u8;
                        col[p4 + 2] = ((col[p4 + 2] as f32) * (1.0 - ew) + ec[2] * 255.0 * ew).round().clamp(0.0, 255.0) as u8;
                        let r_new = ((rough[p4] as f32) * (1.0 - ew * 0.35)).round().clamp(12.0, 255.0) as u8;
                        rough[p4] = r_new; rough[p4 + 1] = r_new; rough[p4 + 2] = r_new;
                    }
                }
                if let Some(cc) = cav_rgb {
                    let cw = ((-curv).max(0.0) * cav_amt * 1.5).clamp(0.0, 0.88);
                    if cw > 0.01 {
                        col[p4] = ((col[p4] as f32) * (1.0 - cw) + cc[0] * 255.0 * cw).round().clamp(0.0, 255.0) as u8;
                        col[p4 + 1] = ((col[p4 + 1] as f32) * (1.0 - cw) + cc[1] * 255.0 * cw).round().clamp(0.0, 255.0) as u8;
                        col[p4 + 2] = ((col[p4 + 2] as f32) * (1.0 - cw) + cc[2] * 255.0 * cw).round().clamp(0.0, 255.0) as u8;
                        let r_new = ((rough[p4] as f32) + (255.0 - rough[p4] as f32) * cw * 0.45).round().clamp(0.0, 255.0) as u8;
                        rough[p4] = r_new; rough[p4 + 1] = r_new; rough[p4 + 2] = r_new;
                    }
                }
            }
        }
    }

    // Multiply baked AO into ColorMap when `--bake-ao` is active
    if let Some(ao) = ao_rgba {
        if ao.len() == col.len() {
            for i in 0..n {
                let k = ao[i * 4] as f32 / 255.0;
                col[i * 4] = (col[i * 4] as f32 * k).round().clamp(0.0, 255.0) as u8;
                col[i * 4 + 1] = (col[i * 4 + 1] as f32 * k).round().clamp(0.0, 255.0) as u8;
                col[i * 4 + 2] = (col[i * 4 + 2] as f32 * k).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    // Auto 12px UV seam-bleed dilation on opaque UV-painted textures with transparent gutters (prevents black mipmap seams)
    if mat.blend == "opaque" && mat.opacity >= 0.99 {
        let mut has_gutter = false;
        let mut has_opaque = false;
        let mut mask = vec![false; n];
        for i in 0..n {
            if col[i * 4 + 3] >= 16 {
                mask[i] = true;
                has_opaque = true;
            } else {
                has_gutter = true;
            }
        }
        if has_gutter && has_opaque {
            apply_uv_seam_bleed_rgba(&mut col, &mask, sz as usize, sz as usize, 12);
            for px in col.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }
    }

    let mut metal = vec![255u8; n * 4];
    for px in metal.chunks_exact_mut(4) {
        px[0] = m_base; px[1] = m_base; px[2] = m_base; px[3] = 255;
    }

    (
        encode_png(sz, sz, &col),
        encode_png(sz, sz, &nrm),
        encode_png(sz, sz, &rough),
        encode_png(sz, sz, &metal),
    )
}

/// Generate a Roblox `SurfaceAppearance.EmissiveMaskContent` PNG for emissive materials (`ei > 0`).
/// White/bright pixels drive glow via `ColorMap * EmissiveMask * EmissiveStrength`.
pub fn generate_pbr_emissive_mask_png(mat: &MaterialDef, res: u32) -> Vec<u8> {
    let sz = res.clamp(256, 2048);
    let n = (sz * sz) as usize;
    let mut buf = vec![0u8; n * 4];
    if mat.emissive_intensity <= 0.01 || mat.emissive == "#000000" {
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
        return encode_png(sz, sz, &buf);
    }
    if let (Some(ref mode), Some(ref rec)) = (&mat.em_mask, &mat.texture) {
        let maps = generate_texture_maps_min_res(rec, sz);
        let (mw, mh) = (maps.width as usize, maps.height as usize);
        let thresh = mat.em_thresh.clamp(0.0, 1.0);
        let mode_l = mode.to_lowercase();
        for y in 0..(sz as usize) {
            let sy = (y * mh) / sz as usize;
            for x in 0..(sz as usize) {
                let sx = (x * mw) / sz as usize;
                let si = (sy * mw + sx) * 4;
                let luma = (0.2126 * maps.albedo[si] as f32
                    + 0.7152 * maps.albedo[si + 1] as f32
                    + 0.0722 * maps.albedo[si + 2] as f32) / 255.0;
                let m = match mode_l.as_str() {
                    "low" | "dark" | "cavity" => ((thresh - luma) / thresh.max(0.05)).clamp(0.0, 1.0),
                    "edge" => (1.0 - ((luma - thresh).abs() * 4.0)).clamp(0.0, 1.0),
                    _ => ((luma - thresh) / (1.0 - thresh).max(0.05)).clamp(0.0, 1.0),
                };
                let v = (m * 255.0).round() as u8;
                let di = (y * sz as usize + x) * 4;
                buf[di] = v; buf[di + 1] = v; buf[di + 2] = v; buf[di + 3] = 255;
            }
        }
    } else {
        for px in buf.chunks_exact_mut(4) {
            px[0] = 255; px[1] = 255; px[2] = 255; px[3] = 255;
        }
    }
    encode_png(sz, sz, &buf)
}

/// Multi-pass UV island seam-bleed dilation (8-16px padding) to eliminate black mipmap seams in Roblox/Unity/Unreal.
pub fn apply_uv_seam_bleed_rgba(rgba: &mut [u8], mask: &[bool], w: usize, h: usize, radius: usize) {
    let rad = radius.clamp(1, 24);
    if w < 2 || h < 2 || rgba.len() < w * h * 4 || mask.len() < w * h {
        return;
    }
    let mut cur_mask = mask.to_vec();
    let mut next_mask = cur_mask.clone();
    let mut next_buf = rgba.to_vec();
    for _ in 0..rad {
        let mut changed = false;
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if cur_mask[idx] { continue; }
                let (mut sr, mut sg, mut sb, mut sa, mut cnt) = (0u32, 0u32, 0u32, 0u32, 0u32);
                for dy in -1isize..=1 {
                    let ny = y as isize + dy;
                    if ny < 0 || ny >= h as isize { continue; }
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 { continue; }
                        let nx = x as isize + dx;
                        if nx < 0 || nx >= w as isize { continue; }
                        let ni = ny as usize * w + nx as usize;
                        if cur_mask[ni] {
                            let p = ni * 4;
                            sr += rgba[p] as u32; sg += rgba[p + 1] as u32;
                            sb += rgba[p + 2] as u32; sa += rgba[p + 3] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    let p = idx * 4;
                    next_buf[p] = (sr / cnt) as u8;
                    next_buf[p + 1] = (sg / cnt) as u8;
                    next_buf[p + 2] = (sb / cnt) as u8;
                    next_buf[p + 3] = (sa / cnt) as u8;
                    next_mask[idx] = true;
                    changed = true;
                }
            }
        }
        rgba.copy_from_slice(&next_buf);
        cur_mask.copy_from_slice(&next_mask);
        if !changed { break; }
    }
}

/// Render a high-contrast UV wireframe + island-normal template (`uv_guide.png`) for 2D/AI UV-guided texture painting.
pub fn render_uv_guide_png(mesh: &Mesh, res: u32) -> Vec<u8> {
    let sz = res.clamp(256, 2048) as usize;
    let mut rgba = vec![0u8; sz * sz * 4];
    for px in rgba.chunks_exact_mut(4) {
        px[0] = 16; px[1] = 18; px[2] = 24; px[3] = 255;
    }
    if mesh.uvs.len() != mesh.positions.len() || mesh.indices.len() < 3 {
        return encode_png(sz as u32, sz as u32, &rgba);
    }
    fn draw_line(rgba: &mut [u8], sz: usize, x0: f32, y0: f32, x1: f32, y1: f32, col: [u8; 3]) {
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as usize).max(1);
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let px = ((x0 + (x1 - x0) * t).round() as i32).clamp(0, sz as i32 - 1) as usize;
            let py = ((y0 + (y1 - y0) * t).round() as i32).clamp(0, sz as i32 - 1) as usize;
            let p = (py * sz + px) * 4;
            rgba[p] = col[0]; rgba[p + 1] = col[1]; rgba[p + 2] = col[2]; rgba[p + 3] = 255;
        }
    }
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let u0 = mesh.uvs[i0]; let u1 = mesh.uvs[i1]; let u2 = mesh.uvs[i2];
        let (ax, ay) = (u0[0].clamp(0.0, 1.0) * (sz - 1) as f32, (1.0 - u0[1].clamp(0.0, 1.0)) * (sz - 1) as f32);
        let (bx, by) = (u1[0].clamp(0.0, 1.0) * (sz - 1) as f32, (1.0 - u1[1].clamp(0.0, 1.0)) * (sz - 1) as f32);
        let (cx, cy) = (u2[0].clamp(0.0, 1.0) * (sz - 1) as f32, (1.0 - u2[1].clamp(0.0, 1.0)) * (sz - 1) as f32);
        // Normal-tinted island interior fill
        let n = mesh.normals.get(i0).copied().unwrap_or([0.0, 1.0, 0.0]);
        let fill = [
            ((n[0] * 0.5 + 0.5) * 140.0 + 30.0) as u8,
            ((n[1] * 0.5 + 0.5) * 140.0 + 30.0) as u8,
            ((n[2] * 0.5 + 0.5) * 140.0 + 30.0) as u8,
        ];
        let x0 = (ax.min(bx).min(cx).floor() as i32).clamp(0, sz as i32 - 1) as usize;
        let x1 = (ax.max(bx).max(cx).ceil() as i32).clamp(0, sz as i32 - 1) as usize;
        let y0 = (ay.min(by).min(cy).floor() as i32).clamp(0, sz as i32 - 1) as usize;
        let y1 = (ay.max(by).max(cy).ceil() as i32).clamp(0, sz as i32 - 1) as usize;
        let denom = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
        if denom.abs() > 1e-5 {
            let inv_d = 1.0 / denom;
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let w0 = ((by - cy) * (px as f32 - cx) + (cx - bx) * (py as f32 - cy)) * inv_d;
                    let w1 = ((cy - ay) * (px as f32 - cx) + (ax - cx) * (py as f32 - cy)) * inv_d;
                    if w0 >= 0.0 && w1 >= 0.0 && (1.0 - w0 - w1) >= 0.0 {
                        let p = (py * sz + px) * 4;
                        rgba[p] = fill[0]; rgba[p + 1] = fill[1]; rgba[p + 2] = fill[2]; rgba[p + 3] = 255;
                    }
                }
            }
        }
        draw_line(&mut rgba, sz, ax, ay, bx, by, [235, 245, 255]);
        draw_line(&mut rgba, sz, bx, by, cx, cy, [235, 245, 255]);
        draw_line(&mut rgba, sz, cx, cy, ax, ay, [235, 245, 255]);
    }
    encode_png(sz as u32, sz as u32, &rgba)
}

/// Build a single angle-bounded UV chart using true Lévy et al. Least-Squares Conformal Maps (LSCM)
/// relaxation (exact intrinsic 3D triangle angles, 2-vertex pin, SOR Gauss-Seidel) + 12-step OBB + 3D area scale.
fn build_lscm_island(mesh: &Mesh, fnorm: &[Vec3], farea: &[f32], tris: Vec<usize>) -> Island {
    if tris.len() < 2 {
        return build_island_from_tris(mesh, fnorm, farea, tris);
    }
    let q = |p: [f32; 3]| -> [i32; 3] {
        [(p[0] * 2000.0).round() as i32, (p[1] * 2000.0).round() as i32, (p[2] * 2000.0).round() as i32]
    };
    let mut vmap: HashMap<[i32; 3], usize> = HashMap::with_capacity(tris.len() * 2);
    let mut l_pos: Vec<Vec3> = Vec::with_capacity(tris.len());
    let mut l_tris: Vec<[usize; 3]> = Vec::with_capacity(tris.len());
    for &ti in &tris {
        let mut tri = [0usize; 3];
        for k in 0..3 {
            let vi = mesh.indices[ti * 3 + k] as usize;
            let p = mesh.positions[vi];
            let key = q(p);
            tri[k] = *vmap.entry(key).or_insert_with(|| {
                let id = l_pos.len();
                l_pos.push(Vec3::from_arr(p));
                id
            });
        }
        l_tris.push(tri);
    }
    let vn = l_pos.len();
    if vn < 4 {
        return build_island_from_tris(mesh, fnorm, farea, tris);
    }

    // Initial planar tangent projection
    let mut avg_n = Vec3::ZERO;
    for &ti in &tris {
        avg_n = avg_n + fnorm[ti] * farea[ti].max(1e-6);
    }
    let n = if avg_n.len() > 1e-8 { avg_n.norm() } else { fnorm[tris[0]] };
    let up = if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let t_axis = up.cross(n).norm();
    let b_axis = n.cross(t_axis).norm();
    let mut uv: Vec<[f64; 2]> = l_pos
        .iter()
        .map(|&p| [p.dot(t_axis) as f64, p.dot(b_axis) as f64])
        .collect();

    // Detect boundary vertices & pin the two farthest pair to fix similarity transform (translation/rotation/scale)
    let mut edge_cnt: HashMap<(usize, usize), u32> = HashMap::with_capacity(l_tris.len() * 2);
    for &[a, b, c] in &l_tris {
        for &(u, v) in &[(a, b), (b, c), (c, a)] {
            let k = if u < v { (u, v) } else { (v, u) };
            *edge_cnt.entry(k).or_insert(0) += 1;
        }
    }
    let mut bnd: Vec<usize> = Vec::new();
    let mut is_bnd = vec![false; vn];
    for (&(u, v), &cnt) in &edge_cnt {
        if cnt == 1 {
            if !is_bnd[u] { is_bnd[u] = true; bnd.push(u); }
            if !is_bnd[v] { is_bnd[v] = true; bnd.push(v); }
        }
    }
    let pin_pool: Vec<usize> = if bnd.len() >= 2 { bnd } else { (0..vn).collect() };
    // Fast 2-pass farthest-point search for maximal span pin pair (pin_a, pin_b)
    let p_seed = l_pos[pin_pool[0]];
    let mut pin_a = pin_pool[0];
    let mut max_d2 = -1.0f32;
    for &vi in &pin_pool {
        let d2 = (l_pos[vi] - p_seed).len_sq();
        if d2 > max_d2 { max_d2 = d2; pin_a = vi; }
    }
    let pa = l_pos[pin_a];
    let mut pin_b = pin_pool[1 % pin_pool.len()];
    max_d2 = -1.0f32;
    for &vi in &pin_pool {
        let d2 = (l_pos[vi] - pa).len_sq();
        if d2 > max_d2 { max_d2 = d2; pin_b = vi; }
    }
    if pin_a == pin_b {
        return build_island_from_tris(mesh, fnorm, farea, tris);
    }

    // Build exact per-triangle LSCM complex coefficients M_k and diagonal weights
    let mut tri_m: Vec<([f64; 2], [f64; 2], [f64; 2], f64)> = Vec::with_capacity(l_tris.len());
    let mut diag = vec![0.0f64; vn];
    let mut v_inc: Vec<Vec<(usize, usize)>> = vec![Vec::new(); vn];
    let mut total_3d_area = 0.0f64;

    for (lti, &[a, b, c]) in l_tris.iter().enumerate() {
        let p0 = l_pos[a];
        let e1 = l_pos[b] - p0;
        let e2 = l_pos[c] - p0;
        let l1 = e1.len() as f64;
        if l1 < 1e-8 {
            tri_m.push(([0.0, 0.0], [0.0, 0.0], [0.0, 0.0], 0.0));
            continue;
        }
        let ex = e1 * (1.0 / l1 as f32);
        let x2 = e2.dot(ex) as f64;
        let y2 = (e2 - ex * (x2 as f32)).len() as f64;
        let area = 0.5 * l1 * y2;
        if area < 1e-10 {
            tri_m.push(([0.0, 0.0], [0.0, 0.0], [0.0, 0.0], 0.0));
            continue;
        }
        total_3d_area += area;
        let wt = 1.0 / (4.0 * area);
        let m0 = [x2 - l1, y2];
        let m1 = [-x2, -y2];
        let m2 = [l1, 0.0];
        let ms = [m0, m1, m2];
        tri_m.push((m0, m1, m2, wt));
        for (k, &vi) in [a, b, c].iter().enumerate() {
            diag[vi] += wt * (ms[k][0] * ms[k][0] + ms[k][1] * ms[k][1]);
            v_inc[vi].push((lti, k));
        }
    }

    // SOR Gauss-Seidel conformal relaxation (minimizes exact Cauchy-Riemann LSCM energy)
    let iters = if vn > 512 { 24 } else { 36 };
    let omega = 1.30f64;
    for _ in 0..iters {
        for i in 0..vn {
            if i == pin_a || i == pin_b || diag[i] < 1e-12 {
                continue;
            }
            let mut rx = 0.0f64;
            let mut ry = 0.0f64;
            for &(lti, k) in &v_inc[i] {
                let (m0, m1, m2, wt) = tri_m[lti];
                if wt <= 0.0 { continue; }
                let ms = [m0, m1, m2];
                let tr = l_tris[lti];
                let k1 = (k + 1) % 3;
                let k2 = (k + 2) % 3;
                let z1 = uv[tr[k1]];
                let z2 = uv[tr[k2]];
                let mk = ms[k];
                let m_1 = ms[k1];
                let m_2 = ms[k2];
                // Complex s = M_{k1}*z1 + M_{k2}*z2
                let sx = (m_1[0] * z1[0] - m_1[1] * z1[1]) + (m_2[0] * z2[0] - m_2[1] * z2[1]);
                let sy = (m_1[0] * z1[1] + m_1[1] * z1[0]) + (m_2[0] * z2[1] + m_2[1] * z2[0]);
                // rhs -= wt * conj(M_k) * s
                rx -= wt * (mk[0] * sx + mk[1] * sy);
                ry -= wt * (mk[0] * sy - mk[1] * sx);
            }
            let nx = rx / diag[i];
            let ny = ry / diag[i];
            if nx.is_finite() && ny.is_finite() {
                uv[i][0] += (nx - uv[i][0]) * omega;
                uv[i][1] += (ny - uv[i][1]) * omega;
            }
        }
    }

    // Verify finite UVs, positive winding orientation, and true 3D-area texel density scaling
    let mut signed_2d = 0.0f64;
    let mut abs_2d = 0.0f64;
    for &[a, b, c] in &l_tris {
        let (u0, u1, u2) = (uv[a], uv[b], uv[c]);
        if !u0[0].is_finite() || !u0[1].is_finite() || !u1[0].is_finite() || !u2[0].is_finite() {
            return build_island_from_tris(mesh, fnorm, farea, tris);
        }
        let det = (u1[0] - u0[0]) * (u2[1] - u0[1]) - (u2[0] - u0[0]) * (u1[1] - u0[1]);
        signed_2d += 0.5 * det;
        abs_2d += 0.5 * det.abs();
    }
    if abs_2d < 1e-9 || !abs_2d.is_finite() {
        return build_island_from_tris(mesh, fnorm, farea, tris);
    }
    if signed_2d < 0.0 {
        for p in &mut uv {
            p[0] = -p[0];
        }
    }
    let density_scale = (total_3d_area / abs_2d).sqrt().clamp(0.1, 10.0) as f32;

    let mut raw_uvs: Vec<[[f32; 2]; 3]> = Vec::with_capacity(l_tris.len());
    let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    let mut area_2d = 0.0f32;
    for &[a, b, c] in &l_tris {
        let tuv = [
            [uv[a][0] as f32 * density_scale, uv[a][1] as f32 * density_scale],
            [uv[b][0] as f32 * density_scale, uv[b][1] as f32 * density_scale],
            [uv[c][0] as f32 * density_scale, uv[c][1] as f32 * density_scale],
        ];
        for p in &tuv {
            umin = umin.min(p[0]); umax = umax.max(p[0]);
            vmin = vmin.min(p[1]); vmax = vmax.max(p[1]);
        }
        let du1 = tuv[1][0] - tuv[0][0];
        let dv1 = tuv[1][1] - tuv[0][1];
        let du2 = tuv[2][0] - tuv[0][0];
        let dv2 = tuv[2][1] - tuv[0][1];
        area_2d += (du1 * dv2 - dv1 * du2).abs() * 0.5;
        raw_uvs.push(tuv);
    }

    // 12-step minimum-area OBB alignment + shift to (0, 0)
    let mut best_ang = 0.0f32;
    let mut best_area = (umax - umin).max(1e-5) * (vmax - vmin).max(1e-5);
    for step in 1..12 {
        let ang = (step as f32 / 12.0) * std::f32::consts::FRAC_PI_2;
        let (sa, ca) = ang.sin_cos();
        let (mut r_umin, mut r_umax, mut r_vmin, mut r_vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for tuv in &raw_uvs {
            for p in tuv {
                let ru = p[0] * ca - p[1] * sa;
                let rv = p[0] * sa + p[1] * ca;
                r_umin = r_umin.min(ru); r_umax = r_umax.max(ru);
                r_vmin = r_vmin.min(rv); r_vmax = r_vmax.max(rv);
            }
        }
        let a = (r_umax - r_umin).max(1e-5) * (r_vmax - r_vmin).max(1e-5);
        if a < best_area {
            best_area = a;
            best_ang = ang;
        }
    }
    if best_ang > 0.0 {
        let (sa, ca) = best_ang.sin_cos();
        umin = f32::MAX; umax = f32::MIN; vmin = f32::MAX; vmax = f32::MIN;
        for tuv in &mut raw_uvs {
            for p in tuv.iter_mut() {
                let ru = p[0] * ca - p[1] * sa;
                let rv = p[0] * sa + p[1] * ca;
                p[0] = ru;
                p[1] = rv;
                umin = umin.min(ru); umax = umax.max(ru);
                vmin = vmin.min(rv); vmax = vmax.max(rv);
            }
        }
    }
    for tuv in &mut raw_uvs {
        for p in tuv.iter_mut() {
            p[0] -= umin;
            p[1] -= vmin;
        }
    }
    Island {
        tris,
        uv_local: raw_uvs,
        w: (umax - umin).max(1e-5),
        h: (vmax - vmin).max(1e-5),
        area_2d,
    }
}

/// Conformal Least-Squares Conformal Maps (LSCM) UV Unwrapper:
/// Angle-segmented charts + intrinsic conformal relaxation + aspect-locked uniform packing into `[0, 1]^2`.
pub fn lscm_uv_unwrap(mesh: &mut Mesh, angle_deg: f32) {
    let n_tris = mesh.indices.len() / 3;
    if n_tris == 0 || mesh.positions.is_empty() {
        return;
    }
    let cos_lim = angle_deg.clamp(15.0, 89.0).to_radians().cos();
    let margin = 0.012f32;

    let mut fnorm = vec![Vec3::new(0.0, 1.0, 0.0); n_tris];
    let mut farea = vec![0.0f32; n_tris];
    let q = |p: [f32; 3]| -> [i32; 3] {
        [(p[0] * 2000.0).round() as i32, (p[1] * 2000.0).round() as i32, (p[2] * 2000.0).round() as i32]
    };
    let mut edge_tris: HashMap<([i32; 3], [i32; 3]), Vec<usize>> = HashMap::with_capacity(n_tris * 2);
    for ti in 0..n_tris {
        let i0 = mesh.indices[ti * 3] as usize;
        let i1 = mesh.indices[ti * 3 + 1] as usize;
        let i2 = mesh.indices[ti * 3 + 2] as usize;
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let cr = (p1 - p0).cross(p2 - p0);
        let len = cr.len();
        farea[ti] = len * 0.5;
        fnorm[ti] = if len > 1e-9 { cr * (1.0 / len) } else { Vec3::new(0.0, 1.0, 0.0) };
        let qp = [q(mesh.positions[i0]), q(mesh.positions[i1]), q(mesh.positions[i2])];
        for (a, b) in [(qp[0], qp[1]), (qp[1], qp[2]), (qp[2], qp[0])] {
            let key = if a < b { (a, b) } else { (b, a) };
            edge_tris.entry(key).or_default().push(ti);
        }
    }
    let mut adj = vec![Vec::<usize>::new(); n_tris];
    for list in edge_tris.values() {
        for a in 0..list.len() {
            for b in (a + 1)..list.len() {
                let (u, v) = (list[a], list[b]);
                if fnorm[u].dot(fnorm[v]) >= cos_lim {
                    adj[u].push(v);
                    adj[v].push(u);
                }
            }
        }
    }

    let mut visited = vec![false; n_tris];
    let mut islands: Vec<Island> = Vec::new();
    for seed in 0..n_tris {
        if visited[seed] { continue; }
        let seed_n = fnorm[seed];
        let mut tris = Vec::new();
        let mut queue = VecDeque::new();
        visited[seed] = true;
        queue.push_back(seed);
        while let Some(u) = queue.pop_front() {
            tris.push(u);
            for &v in &adj[u] {
                if !visited[v] && fnorm[v].dot(seed_n) >= cos_lim * 0.80 {
                    visited[v] = true;
                    queue.push_back(v);
                }
            }
        }
        islands.push(build_lscm_island(mesh, &fnorm, &farea, tris));
    }

    let eff_margin = island_eff_margin(islands.len(), margin);
    let (_, best_scale, min_u, min_v, uni_s, best_place) = pack_islands_uniform(&islands, eff_margin);
    let pad_edge = eff_margin * 0.5;
    let has_vcols = mesh.colors.len() == mesh.positions.len();
    let mut out = Mesh::new();

    for (isl_idx, isl) in islands.iter().enumerate() {
        let (ox, oy, rot) = best_place[isl_idx];
        let mut island_dedup: HashMap<(usize, i32, i32), u32> = HashMap::with_capacity(isl.tris.len());
        for (local_ti, &ti) in isl.tris.iter().enumerate() {
            let mut tri_idx = [0u32; 3];
            for k in 0..3 {
                let vi = mesh.indices[ti * 3 + k] as usize;
                let lu = isl.uv_local[local_ti][k][0] * best_scale;
                let lv = isl.uv_local[local_ti][k][1] * best_scale;
                let (u_rel, v_rel) = if rot { (ox - min_u + lv, oy - min_v + lu) } else { (ox - min_u + lu, oy - min_v + lv) };
                let uc = (pad_edge + u_rel * uni_s).clamp(0.0, 1.0);
                let vc = (pad_edge + v_rel * uni_s).clamp(0.0, 1.0);
                let key = (vi, (uc * 4096.0).round() as i32, (vc * 4096.0).round() as i32);
                tri_idx[k] = *island_dedup.entry(key).or_insert_with(|| {
                    let id = out.positions.len() as u32;
                    out.positions.push(mesh.positions[vi]);
                    out.normals.push(mesh.normals.get(vi).copied().unwrap_or([0.0, 1.0, 0.0]));
                    out.uvs.push([uc, vc]);
                    if has_vcols {
                        out.colors.push(mesh.colors[vi]);
                    }
                    id
                });
            }
            out.indices.extend_from_slice(&tri_idx);
        }
    }
    *mesh = out;
}

/// Maps object UVs cleanly onto trim-sheet strip `strip_idx` of `strip_count` (`horizontal=true` -> V bands, `false` -> U bands).
pub fn map_uv_trim_strip(mesh: &mut Mesh, strip_idx: usize, strip_count: usize, horizontal: bool) {
    if mesh.positions.is_empty() {
        return;
    }
    if mesh.uvs.len() != mesh.positions.len() || has_degenerate_uvs(mesh) {
        mesh.project_uv("box", 1.0);
    }
    let count = strip_count.max(1);
    let idx = (strip_idx % count) as f32;
    let nf = count as f32;
    let pad = (0.004 / nf).min(0.002);
    let lo = idx / nf + pad;
    let hi = (idx + 1.0) / nf - pad;
    let band = (hi - lo).max(1e-4);

    let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for uv in &mesh.uvs {
        umin = umin.min(uv[0]); umax = umax.max(uv[0]);
        vmin = vmin.min(uv[1]); vmax = vmax.max(uv[1]);
    }
    let du = (umax - umin).max(1e-5);
    let dv = (vmax - vmin).max(1e-5);

    for uv in &mut mesh.uvs {
        let nu = ((uv[0] - umin) / du).clamp(0.0, 1.0);
        let nv = ((uv[1] - vmin) / dv).clamp(0.0, 1.0);
        if horizontal {
            uv[0] = nu;
            uv[1] = lo + nv * band;
        } else {
            uv[0] = lo + nu * band;
            uv[1] = nv;
        }
    }
}
