// Layer-1 Universal Mesh Winding & Normals Tool (Blender `Shift+N` Recalculate Outside / Inside / Flip)
// Fixes inside-out meshes, mixed-winding faces, mirrored negative-scale shells, and multi-shell
// character/prop meshes before export to Roblox, Blender, Godot, Unity, or Unreal.

use std::collections::{HashMap, VecDeque};

use crate::math::Vec3;
use super::Mesh;

#[derive(Clone, Copy, Debug, Default)]
pub struct RecalcNormalsStats {
    pub components: usize,
    pub flipped_faces: usize,
    pub flipped_components: usize,
}

#[inline]
fn quant_pos(p: [f32; 3]) -> [i32; 3] {
    [
        (p[0] * 2000.0).round() as i32,
        (p[1] * 2000.0).round() as i32,
        (p[2] * 2000.0).round() as i32,
    ]
}

#[inline]
fn tri_normal_area(mesh: &Mesh, a: usize, b: usize, c: usize) -> (Vec3, f32) {
    let pa = Vec3::from_arr(mesh.positions[a]);
    let pb = Vec3::from_arr(mesh.positions[b]);
    let pc = Vec3::from_arr(mesh.positions[c]);
    let cr = (pb - pa).cross(pc - pa);
    let len = cr.len();
    if len > 1e-12 {
        (cr * (1.0 / len), len * 0.5)
    } else {
        (Vec3::new(0.0, 1.0, 0.0), 0.0)
    }
}

/// Reverses every triangle winding (`(i0, i1, i2) -> (i0, i2, i1)`) and negates vertex normals
/// (equivalent to Blender `Mesh -> Normals -> Flip`).
pub fn flip_normals(mesh: &mut Mesh) {
    for tri in mesh.indices.chunks_exact_mut(3) {
        tri.swap(1, 2);
    }
    for n in &mut mesh.normals {
        n[0] = -n[0];
        n[1] = -n[1];
        n[2] = -n[2];
    }
}

/// Core Blender `Shift+N` / `Shift+Ctrl+N` engine:
/// 1. Splits triangles into connected shell components across position-welded edges (survives UV seams).
/// 2. Runs BFS half-edge consistency propagation per component so adjacent faces never conflict.
/// 3. Orients EACH shell component independently outward (or inward when `outward == false`):
///    - Closed shells (`>= 80%` paired edges): exact signed volume sign.
///    - Open shells (capes, hair, cloth, partial meshes): area-weighted centroid-to-face dot score.
/// 4. Repairs inverted vertex normals so vertex normals agree with face winding.
pub fn recalculate_normals_oriented(mesh: &mut Mesh, outward: bool) -> RecalcNormalsStats {
    let n_tris = mesh.indices.len() / 3;
    let mut stats = RecalcNormalsStats::default();
    if n_tris == 0 || mesh.positions.is_empty() {
        return stats;
    }

    // Map quantized positions -> canonical welded vertex IDs so UV seams & hard edges still connect
    let mut pos_id_map: HashMap<[i32; 3], u32> = HashMap::with_capacity(mesh.positions.len());
    let mut v_canon: Vec<u32> = Vec::with_capacity(mesh.positions.len());
    for &p in &mesh.positions {
        let q = quant_pos(p);
        let next_id = pos_id_map.len() as u32;
        let cid = *pos_id_map.entry(q).or_insert(next_id);
        v_canon.push(cid);
    }

    // Build undirected edge -> list of `(tri_idx, directed_forward)` adjacency
    // `directed_forward == true` means the triangle traverses `(lo -> hi)` where `lo < hi`.
    let mut edge_tris: HashMap<(u32, u32), Vec<(usize, bool)>> = HashMap::with_capacity(n_tris * 2);
    let mut tri_edges: Vec<[(u32, u32, bool); 3]> = Vec::with_capacity(n_tris);
    let mut tri_areas: Vec<f32> = Vec::with_capacity(n_tris);

    for ti in 0..n_tris {
        let i0 = mesh.indices[ti * 3] as usize;
        let i1 = mesh.indices[ti * 3 + 1] as usize;
        let i2 = mesh.indices[ti * 3 + 2] as usize;
        if i0 >= v_canon.len() || i1 >= v_canon.len() || i2 >= v_canon.len() {
            tri_edges.push([(0, 0, true); 3]);
            tri_areas.push(0.0);
            continue;
        }
        let (_, area) = tri_normal_area(mesh, i0, i1, i2);
        tri_areas.push(area);
        let c = [v_canon[i0], v_canon[i1], v_canon[i2]];
        let mut te = [(0u32, 0u32, true); 3];
        for (ei, &(u, v)) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])].iter().enumerate() {
            if u == v {
                te[ei] = (u, v, true);
                continue;
            }
            let (lo, hi, fwd) = if u < v { (u, v, true) } else { (v, u, false) };
            te[ei] = (lo, hi, fwd);
            edge_tris.entry((lo, hi)).or_default().push((ti, fwd));
        }
        tri_edges.push(te);
    }

    let mut visited = vec![false; n_tris];
    let mut tri_flipped = vec![false; n_tris];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut any_geo_changed = false;

    for seed in 0..n_tris {
        if visited[seed] {
            continue;
        }
        stats.components += 1;

        // Collect component via BFS while propagating consistent half-edge winding across manifold edges
        let mut comp: Vec<usize> = Vec::new();
        visited[seed] = true;
        queue.push_back(seed);
        while let Some(t) = queue.pop_front() {
            comp.push(t);
            let t_is_flipped = tri_flipped[t];
            for &(lo, hi, orig_fwd) in &tri_edges[t] {
                if lo == hi {
                    continue;
                }
                let Some(list) = edge_tris.get(&(lo, hi)) else {
                    continue;
                };
                // Only propagate winding across clean 2-face manifold edges (skip T-junctions)
                let manifold = list.len() == 2;
                let cur_fwd = orig_fwd ^ t_is_flipped;
                for &(nb, nb_orig_fwd) in list {
                    if visited[nb] {
                        continue;
                    }
                    visited[nb] = true;
                    if manifold && nb_orig_fwd == cur_fwd {
                        // Neighbor traverses same half-edge direction -> flip neighbor to match opposite half-edge!
                        tri_flipped[nb] = true;
                    }
                    queue.push_back(nb);
                }
            }
        }

        // Apply per-face consistency flips for this component
        let mut local_flipped = 0usize;
        for &ti in &comp {
            if tri_flipped[ti] {
                mesh.indices.swap(ti * 3 + 1, ti * 3 + 2);
                local_flipped += 1;
            }
        }
        stats.flipped_faces += local_flipped;
        if local_flipped > 0 {
            any_geo_changed = true;
        }

        // Measure closedness, exact signed volume, and area-weighted centroid outwardness for THIS component
        let mut comp_edges: HashMap<(u32, u32), u32> = HashMap::with_capacity(comp.len() * 2);
        let mut vol6 = 0.0f64;
        let mut centroid = Vec3::ZERO;
        let mut area_sum = 0.0f32;
        for &ti in &comp {
            let i0 = mesh.indices[ti * 3] as usize;
            let i1 = mesh.indices[ti * 3 + 1] as usize;
            let i2 = mesh.indices[ti * 3 + 2] as usize;
            if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
                continue;
            }
            let a = mesh.positions[i0];
            let b = mesh.positions[i1];
            let c = mesh.positions[i2];
            let cx = (b[1] as f64) * (c[2] as f64) - (b[2] as f64) * (c[1] as f64);
            let cy = (b[2] as f64) * (c[0] as f64) - (b[0] as f64) * (c[2] as f64);
            let cz = (b[0] as f64) * (c[1] as f64) - (b[1] as f64) * (c[0] as f64);
            vol6 += (a[0] as f64) * cx + (a[1] as f64) * cy + (a[2] as f64) * cz;

            let area = tri_areas[ti];
            let fc = (Vec3::from_arr(a) + Vec3::from_arr(b) + Vec3::from_arr(c)) * (1.0 / 3.0);
            centroid = centroid + fc * area;
            area_sum += area;

            for &(lo, hi, _) in &tri_edges[ti] {
                if lo != hi {
                    *comp_edges.entry((lo, hi)).or_insert(0) += 1;
                }
            }
        }
        let paired = comp_edges.values().filter(|&&cnt| cnt >= 2).count();
        let closed_ratio = if comp_edges.is_empty() {
            0.0
        } else {
            paired as f32 / comp_edges.len() as f32
        };

        let is_inverted = if comp.len() >= 4 && closed_ratio >= 0.80 {
            let vol = (vol6 / 6.0) as f32;
            if outward { vol < -1e-7 } else { vol > 1e-7 }
        } else if area_sum > 1e-7 && comp.len() >= 2 {
            // Open shell orientation heuristic (e.g. curved cape, hair lock, helmet shell, hollow cup)
            let ctr = centroid * (1.0 / area_sum);
            let mut out_dot = 0.0f32;
            for &ti in &comp {
                let i0 = mesh.indices[ti * 3] as usize;
                let i1 = mesh.indices[ti * 3 + 1] as usize;
                let i2 = mesh.indices[ti * 3 + 2] as usize;
                if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
                    continue;
                }
                let (fnrm, area) = tri_normal_area(mesh, i0, i1, i2);
                let fc = (Vec3::from_arr(mesh.positions[i0])
                    + Vec3::from_arr(mesh.positions[i1])
                    + Vec3::from_arr(mesh.positions[i2]))
                    * (1.0 / 3.0);
                let radial = fc - ctr;
                if radial.len_sq() > 1e-8 {
                    out_dot += radial.norm().dot(fnrm) * area;
                }
            }
            let norm_score = out_dot / area_sum;
            // Only flip clearly concave/inside-out open shells (avoid flipping flat ground/wall planes!)
            if outward { norm_score < -0.18 } else { norm_score > 0.18 }
        } else {
            false
        };

        if is_inverted {
            for &ti in &comp {
                mesh.indices.swap(ti * 3 + 1, ti * 3 + 2);
            }
            stats.flipped_components += 1;
            stats.flipped_faces += comp.len();
            any_geo_changed = true;
        }
    }

    // Recompute clean crease-preserving normals when winding changed, OR repair vertex normals disagreeing with face winding
    if any_geo_changed || mesh.normals.len() != mesh.positions.len() {
        mesh.compute_autosmooth_normals(48.0);
    } else {
        let mut v_face_n = vec![Vec3::ZERO; mesh.positions.len()];
        for tri in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
                continue;
            }
            let (fnrm, area) = tri_normal_area(mesh, i0, i1, i2);
            let w = fnrm * area.max(1e-6);
            v_face_n[i0] = v_face_n[i0] + w;
            v_face_n[i1] = v_face_n[i1] + w;
            v_face_n[i2] = v_face_n[i2] + w;
        }
        let mut fixed_n = 0usize;
        for (i, n) in mesh.normals.iter_mut().enumerate() {
            let fn_avg = v_face_n[i];
            if fn_avg.len_sq() > 1e-10 {
                let vn = Vec3::from_arr(*n);
                if vn.len_sq() < 1e-6 || vn.dot(fn_avg) < 0.0 {
                    let good = fn_avg.norm();
                    *n = [good.x, good.y, good.z];
                    fixed_n += 1;
                }
            }
        }
        if fixed_n > 0 {
            stats.flipped_faces = stats.flipped_faces.max(1);
        }
    }
    stats
}

/// Blender `Shift+N` — Recalculate Normals Outside (per-component half-edge consistent + outward oriented).
pub fn recalculate_normals_outside(mesh: &mut Mesh) -> RecalcNormalsStats {
    recalculate_normals_oriented(mesh, true)
}

/// Blender `Shift+Ctrl+N` — Recalculate Normals Inside (for inverted-hull outlines / interiors).
pub fn recalculate_normals_inside(mesh: &mut Mesh) -> RecalcNormalsStats {
    recalculate_normals_oriented(mesh, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::primitives::make_box;
    use crate::mesh::signed_volume;

    #[test]
    fn recalc_outside_fixes_inverted_and_mixed_and_multishell_meshes() {
        // 1) Completely inverted box -> fixed to positive signed volume
        let mut b = make_box(1.0, 1.0, 1.0, 1);
        flip_normals(&mut b);
        assert!(signed_volume(&b) < -0.5);
        let st = recalculate_normals_outside(&mut b);
        assert_eq!(st.components, 1);
        assert!(st.flipped_components >= 1);
        assert!(signed_volume(&b) > 0.5);

        // 2) Mixed-winding box (half the faces flipped!) -> BFS repairs consistent outward winding
        let mut mixed = make_box(1.0, 1.0, 1.0, 1);
        for ti in 0..(mixed.indices.len() / 6) {
            mixed.indices.swap(ti * 3 + 1, ti * 3 + 2);
        }
        recalculate_normals_outside(&mut mixed);
        assert!((signed_volume(&mixed) - 1.0).abs() < 1e-3);

        // 3) Compound 2-shell mesh: 1 large normal shell (vol +8) + 1 small inverted shell (vol -1)
        // Old global signed_volume (+7 > 0) MISSED the inverted second shell; Shift+N fixes it!
        let mut comp = make_box(2.0, 2.0, 2.0, 1);
        let mut small_inv = make_box(1.0, 1.0, 1.0, 1);
        for p in &mut small_inv.positions {
            p[0] += 5.0;
        }
        flip_normals(&mut small_inv);
        comp.merge(&small_inv);
        assert!((signed_volume(&comp) - 7.0).abs() < 1e-3);
        let st2 = recalculate_normals_outside(&mut comp);
        assert_eq!(st2.components, 2);
        assert_eq!(st2.flipped_components, 1);
        assert!((signed_volume(&comp) - 9.0).abs() < 1e-3);
    }

    #[test]
    fn recalc_inside_inverts_closed_shell() {
        let mut b = make_box(1.0, 1.0, 1.0, 1);
        assert!(signed_volume(&b) > 0.5);
        recalculate_normals_inside(&mut b);
        assert!(signed_volume(&b) < -0.5);
    }
}
