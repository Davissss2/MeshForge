//! Per-vertex MikkTSpace-style Gram-Schmidt tangent generator for glTF (`TANGENT`) & FBX (`LayerElementTangent`).
//! Ensures Roblox Studio / Unity / Unreal tangent-space NormalMaps match MeshForge seamlessly across UV island rotations.

use crate::math::Vec3;
use super::Mesh;

/// Compute per-vertex tangent vectors `[tx, ty, tz, handedness]` (`+1.0` or `-1.0`).
/// Orthogonalizes against each vertex normal and handles mirrored UVs accurately.
pub fn compute_mesh_tangents(mesh: &Mesh) -> Vec<[f32; 4]> {
    let n = mesh.positions.len();
    if n == 0 || mesh.uvs.len() != n || mesh.normals.len() != n {
        return vec![[1.0, 0.0, 0.0, 1.0]; n];
    }
    let mut tan1 = vec![Vec3::ZERO; n];
    let mut tan2 = vec![Vec3::ZERO; n];

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= n || i1 >= n || i2 >= n {
            continue;
        }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let uv0 = mesh.uvs[i0];
        let uv1 = mesh.uvs[i1];
        let uv2 = mesh.uvs[i2];

        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let du1 = uv1[0] - uv0[0];
        let dv1 = uv1[1] - uv0[1];
        let du2 = uv2[0] - uv0[0];
        let dv2 = uv2[1] - uv0[1];

        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-10 {
            continue;
        }
        let inv_det = 1.0 / det;
        // Weight by triangle area (implicit in e1 x e2 magnitude) for smooth vertex tangents
        let sdir = Vec3::new(
            (dv2 * e1.x - dv1 * e2.x) * inv_det,
            (dv2 * e1.y - dv1 * e2.y) * inv_det,
            (dv2 * e1.z - dv1 * e2.z) * inv_det,
        );
        let tdir = Vec3::new(
            (du1 * e2.x - du2 * e1.x) * inv_det,
            (du1 * e2.y - du2 * e1.y) * inv_det,
            (du1 * e2.z - du2 * e1.z) * inv_det,
        );
        let area_w = e1.cross(e2).len().max(1e-6);
        let s_w = sdir * area_w;
        let t_w = tdir * area_w;

        tan1[i0] = tan1[i0] + s_w;
        tan1[i1] = tan1[i1] + s_w;
        tan1[i2] = tan1[i2] + s_w;
        tan2[i0] = tan2[i0] + t_w;
        tan2[i1] = tan2[i1] + t_w;
        tan2[i2] = tan2[i2] + t_w;
    }

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let nv = Vec3::from_arr(mesh.normals[i]).norm();
        let t_raw = tan1[i];
        // Gram-Schmidt orthogonalization: t = normalize(t - n * dot(n, t))
        let mut t = t_raw - nv * nv.dot(t_raw);
        if t.len_sq() < 1e-10 {
            let fallback = if nv.y.abs() < 0.92 {
                Vec3::new(0.0, 1.0, 0.0)
            } else {
                Vec3::new(1.0, 0.0, 0.0)
            };
            t = fallback.cross(nv).norm();
            out.push([t.x, t.y, t.z, 1.0]);
        } else {
            t = t.norm();
            let w = if nv.cross(t_raw).dot(tan2[i]) < 0.0 { -1.0 } else { 1.0 };
            out.push([t.x, t.y, t.z, w]);
        }
    }
    out
}
