// Universal Layer-1 Inverted-Hull Cel-Outline Mesh Generator.
//
// Produces a clean, single-shell inverted-winding mesh (1x triangles, 1x vertices, zero inner
// shell, zero rim) displaced outward along angle-weighted position-welded smooth normals so
// hard-edge / low-poly meshes expand uniformly with zero cracks and preserve 1:1 vertex indices
// for exact rig SkinWeights inheritance.

use std::collections::HashMap;

use crate::math::Vec3;
use super::{flip_normals, is_mostly_closed, signed_volume, Mesh};

/// Quantize a 3D position to a 1e-4 grid for logical normal welding across split hard-edge seams.
#[inline]
fn pos_weld_key(p: [f32; 3]) -> (i64, i64, i64) {
    (
        (p[0] as f64 * 10_000.0).round() as i64,
        (p[1] as f64 * 10_000.0).round() as i64,
        (p[2] as f64 * 10_000.0).round() as i64,
    )
}

/// Compute outward-facing push normals for each vertex of `src`.
///
/// When `smooth_normals` is `true`, accumulates angle-weighted unit face normals by quantized
/// 3D vertex position so faceted/low-poly meshes (boxes, bevels, split UV seams) extrude
/// smoothly without opening cracks along sharp edges or skewing diagonally-triangulated corners.
pub fn compute_welded_smooth_normals(src: &Mesh) -> Vec<Vec3> {
    let n_verts = src.positions.len();
    if n_verts == 0 {
        return Vec::new();
    }

    let mut weld_acc: HashMap<(i64, i64, i64), Vec3> = HashMap::with_capacity(n_verts);
    let keys: Vec<(i64, i64, i64)> = src.positions.iter().map(|&p| pos_weld_key(p)).collect();

    for tri in src.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= n_verts || i1 >= n_verts || i2 >= n_verts {
            continue;
        }
        let p0 = Vec3::from_arr(src.positions[i0]);
        let p1 = Vec3::from_arr(src.positions[i1]);
        let p2 = Vec3::from_arr(src.positions[i2]);

        let e01 = p1 - p0;
        let e02 = p2 - p0;
        let fn_raw = e01.cross(e02);
        let fn_len = fn_raw.len();
        if fn_len <= 1e-12 {
            continue;
        }
        let fn_unit = fn_raw * (1.0 / fn_len);

        // Angle-weighted accumulation at each corner (exact symmetric diagonals on boxes/prisms
        // AND uniform full-thickness expansion at thin wing/blade tips).
        let e12 = p2 - p1;
        let l01 = e01.len().max(1e-12);
        let l02 = e02.len().max(1e-12);
        let l12 = e12.len().max(1e-12);

        let a0 = (e01.dot(e02) / (l01 * l02)).clamp(-1.0, 1.0).acos();
        let a1 = ((-e01).dot(e12) / (l01 * l12)).clamp(-1.0, 1.0).acos();
        let a2 = ((-e02).dot(-e12) / (l02 * l12)).clamp(-1.0, 1.0).acos();

        for (vi, angle) in [(i0, a0), (i1, a1), (i2, a2)] {
            if angle.is_finite() && angle > 1e-7 {
                let entry = weld_acc.entry(keys[vi]).or_insert(Vec3::ZERO);
                *entry = *entry + fn_unit * angle;
            }
        }
    }

    let mut out = Vec::with_capacity(n_verts);
    for (vi, key) in keys.iter().enumerate() {
        let acc = weld_acc.get(key).copied().unwrap_or(Vec3::ZERO);
        let n = if acc.len_sq() > 1e-12 {
            acc.norm()
        } else if let Some(&orig) = src.normals.get(vi) {
            let v = Vec3::from_arr(orig);
            if v.len_sq() > 1e-12 { v.norm() } else { Vec3::new(0.0, 1.0, 0.0) }
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        out.push(n);
    }
    out
}

/// Generate a single-shell inverted-hull outline mesh from `src`.
///
/// Guarantees:
/// - Exact 1:1 vertex count (`out.positions.len() == src.positions.len()`) so per-vertex skin
///   weights copy 1:1 without resampling.
/// - Exact 1:1 triangle count (`out.indices.len() == src.indices.len()`, zero inner shell/rim).
/// - Each vertex displaced `+thickness * push_normal` (using welded smooth normals when
///   `smooth_normals == true`, or per-vertex normals when `false`).
/// - Triangle winding reversed `(v0, v2, v1)` and normals negated so front faces cull away under
///   `DoubleSided = false` (Roblox/glTF/FBX/MeshForge) and only the silhouette back faces render.
/// - Base-mesh vertex colors are intentionally omitted so the outline material's solid ink color
///   is never tinted by base vertex shading.
pub fn build_inverted_outline_hull(src: &Mesh, thickness: f32, smooth_normals: bool) -> Mesh {
    if src.positions.is_empty() || src.indices.len() < 3 {
        return Mesh::new();
    }

    // Normalize reference winding outward on closed meshes so +thickness always expands outward
    // and the final inverted winding always has signed_volume < 0.
    let mut normalized_owned: Option<Mesh> = None;
    if is_mostly_closed(src) && signed_volume(src) < -1e-6 {
        let mut copy = src.clone();
        flip_normals(&mut copy);
        normalized_owned = Some(copy);
    }
    let ref_mesh = normalized_owned.as_ref().unwrap_or(src);

    let push_normals: Vec<Vec3> = if smooth_normals {
        compute_welded_smooth_normals(ref_mesh)
    } else {
        let fallback = compute_welded_smooth_normals(ref_mesh);
        ref_mesh
            .positions
            .iter()
            .enumerate()
            .map(|(vi, _)| {
                let vn = ref_mesh
                    .normals
                    .get(vi)
                    .copied()
                    .map(Vec3::from_arr)
                    .unwrap_or(Vec3::ZERO);
                if vn.len_sq() > 1e-12 {
                    vn.norm()
                } else {
                    fallback[vi]
                }
            })
            .collect()
    };

    let n_verts = ref_mesh.positions.len();
    let mut positions = Vec::with_capacity(n_verts);
    let mut normals = Vec::with_capacity(n_verts);
    let mut uvs = Vec::with_capacity(n_verts);

    for vi in 0..n_verts {
        let p = Vec3::from_arr(ref_mesh.positions[vi]);
        let n = push_normals[vi];
        positions.push((p + n * thickness).to_arr());
        normals.push((-n).to_arr());
        uvs.push(ref_mesh.uvs.get(vi).copied().unwrap_or([0.0, 0.0]));
    }

    let mut indices = Vec::with_capacity(ref_mesh.indices.len());
    for tri in ref_mesh.indices.chunks_exact(3) {
        indices.push(tri[0]);
        indices.push(tri[2]);
        indices.push(tri[1]);
    }

    Mesh {
        positions,
        normals,
        uvs,
        indices,
        colors: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::create_primitive;

    #[test]
    fn outline_hull_box_zero_cracks_exact_tris_and_inverted_volume() {
        let cube = create_primitive("box", &["1".into(), "1".into(), "1".into()]);
        let orig_tris = cube.indices.len() / 3;
        assert_eq!(orig_tris, 12);
        assert!(signed_volume(&cube) > 0.99);

        let hull = build_inverted_outline_hull(&cube, 0.05, true);
        // Exact 1:1 vertex & triangle count (no inner shell, no rim)
        assert_eq!(hull.positions.len(), cube.positions.len());
        assert_eq!(hull.indices.len() / 3, orig_tris);
        // Inverted winding -> negative signed volume
        assert!(signed_volume(&hull) < -1.0, "expected negative volume, got {}", signed_volume(&hull));

        // Zero cracks at hard-edge corners: split vertices sharing an original corner MUST land on the exact same extruded point
        let mut by_orig: HashMap<(i64, i64, i64), [f32; 3]> = HashMap::new();
        for (vi, &orig_p) in cube.positions.iter().enumerate() {
            let k = pos_weld_key(orig_p);
            let hp = hull.positions[vi];
            if let Some(&prev) = by_orig.get(&k) {
                let d = (Vec3::from_arr(hp) - Vec3::from_arr(prev)).len();
                assert!(d < 1e-5, "crack detected at hard corner {:?}: dist={}", orig_p, d);
            } else {
                by_orig.insert(k, hp);
            }
        }
        assert_eq!(by_orig.len(), 8, "cube must have 8 unique welded corners");
    }
}
