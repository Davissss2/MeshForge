//! Geometry-driven UV mask baking for `tex=graph:` (`mesh_curv`, `mesh_cav`, `mesh_ao`, `world_up`, `thickness`).
//! Evaluates per-vertex mesh curvature, BVH ambient occlusion, world-space upward normal, and local thickness,
//! then rasterizes them into UV texel buffers with seam dilation so any procedural graph layer can react to real 3D geometry.

use crate::math::{clamp01, Mat4, Vec3};
use crate::mesh::bvh_bake::{compute_bvh_vertex_ao, SimpleBvh};
use crate::mesh::Mesh;

pub(super) struct GeoMaskBuffers {
    pub curv: Vec<f32>,
    pub cav: Vec<f32>,
    pub ao: Vec<f32>,
    pub world_up: Vec<f32>,
    pub thin: Vec<f32>,
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
}

fn auto_box_uvs(positions: &[[f32; 3]], normals: &[[f32; 3]]) -> Vec<[f32; 2]> {
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in positions {
        let v = Vec3::from_arr(p);
        bmin = bmin.min(v);
        bmax = bmax.max(v);
    }
    let ext = (bmax - bmin).max(Vec3::new(1e-4, 1e-4, 1e-4));
    let scale = ext.x.max(ext.y).max(ext.z).max(1e-4);
    positions
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let n = normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
            let (ax, ay, az) = (n[0].abs(), n[1].abs(), n[2].abs());
            let (u, v) = if ax >= ay && ax >= az {
                ((p[2] - bmin.z) / scale, (p[1] - bmin.y) / scale)
            } else if ay >= az {
                ((p[0] - bmin.x) / scale, (p[2] - bmin.z) / scale)
            } else {
                ((p[0] - bmin.x) / scale, (p[1] - bmin.y) / scale)
            };
            [u.fract().abs(), v.fract().abs()]
        })
        .collect()
}

fn dilate_f32(buf: &mut [f32], mask: &[bool], size: usize, passes: usize) {
    let mut cur_mask = mask.to_vec();
    let mut next_buf = buf.to_vec();
    let mut next_mask = cur_mask.clone();
    for _ in 0..passes {
        let mut changed = false;
        for y in 0..size {
            let row = y * size;
            for x in 0..size {
                let idx = row + x;
                if cur_mask[idx] {
                    continue;
                }
                let mut sum = 0.0f32;
                let mut cnt = 0u32;
                let nbs = [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ];
                for (nx, ny) in nbs {
                    if nx < size && ny < size {
                        let ni = ny * size + nx;
                        if cur_mask[ni] {
                            sum += buf[ni];
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    next_buf[idx] = sum / cnt as f32;
                    next_mask[idx] = true;
                    changed = true;
                }
            }
        }
        buf.copy_from_slice(&next_buf);
        cur_mask.copy_from_slice(&next_mask);
        if !changed {
            break;
        }
    }
}

fn dilate_vec3(buf: &mut [[f32; 3]], mask: &[bool], size: usize, passes: usize) {
    let mut cur_mask = mask.to_vec();
    let mut next_buf = buf.to_vec();
    let mut next_mask = cur_mask.clone();
    for _ in 0..passes {
        let mut changed = false;
        for y in 0..size {
            let row = y * size;
            for x in 0..size {
                let idx = row + x;
                if cur_mask[idx] {
                    continue;
                }
                let mut sx = 0.0f32;
                let mut sy = 0.0f32;
                let mut sz = 0.0f32;
                let mut cnt = 0u32;
                let nbs = [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ];
                for (nx, ny) in nbs {
                    if nx < size && ny < size {
                        let ni = ny * size + nx;
                        if cur_mask[ni] {
                            sx += buf[ni][0];
                            sy += buf[ni][1];
                            sz += buf[ni][2];
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    let inv = 1.0 / cnt as f32;
                    next_buf[idx] = [sx * inv, sy * inv, sz * inv];
                    next_mask[idx] = true;
                    changed = true;
                }
            }
        }
        buf.copy_from_slice(&next_buf);
        cur_mask.copy_from_slice(&next_mask);
        if !changed {
            break;
        }
    }
}

pub(super) fn bake_mesh_geo_masks(
    mesh: &Mesh,
    wm: &Mat4,
    size: usize,
    need_ao: bool,
    need_thin: bool,
    need_pos: bool,
) -> GeoMaskBuffers {
    let n_px = size * size;
    let mut curv_buf = vec![0.0f32; n_px];
    let mut cav_buf = vec![0.0f32; n_px];
    let mut ao_buf = vec![0.0f32; n_px];
    let mut up_buf = vec![0.5f32; n_px];
    let mut thin_buf = vec![0.0f32; n_px];
    let mut pos_buf = if need_pos { vec![[0.0f32; 3]; n_px] } else { Vec::new() };
    let mut nrm_buf = if need_pos { vec![[0.0f32, 1.0, 0.0]; n_px] } else { Vec::new() };

    let v_len = mesh.positions.len();
    if v_len < 3 || mesh.indices.len() < 3 {
        return GeoMaskBuffers {
            curv: curv_buf,
            cav: cav_buf,
            ao: ao_buf,
            world_up: up_buf,
            thin: thin_buf,
            pos: pos_buf,
            nrm: nrm_buf,
        };
    }

    let nm = wm.normal_matrix();
    let wpos: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|&p| wm.transform_point(Vec3::from_arr(p)))
        .collect();
    let wnrm: Vec<Vec3> = if mesh.normals.len() == v_len {
        mesh.normals
            .iter()
            .map(|&n| Mat4::transform_normal_with(&nm, Vec3::from_arr(n)))
            .collect()
    } else {
        vec![Vec3::new(0.0, 1.0, 0.0); v_len]
    };

    let v_curv = crate::render::compute_vertex_curvature(&wpos, &wnrm, &mesh.indices);
    let v_ao = if need_ao {
        compute_bvh_vertex_ao(mesh, 16, 0.35)
    } else {
        vec![1.0f32; v_len]
    };
    let v_thin = if need_thin {
        let bvh = SimpleBvh::from_mesh(mesh);
        let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &mesh.positions {
            let v = Vec3::from_arr(p);
            bmin = bmin.min(v);
            bmax = bmax.max(v);
        }
        let max_d = ((bmax - bmin).len() * 0.28).max(0.05);
        (0..v_len)
            .map(|i| {
                let p = Vec3::from_arr(mesh.positions[i]);
                let n = mesh.normals.get(i).copied().map(Vec3::from_arr).unwrap_or(Vec3::new(0.0, 1.0, 0.0)).norm();
                let dir = -n;
                if let Some((t, _)) = bvh.intersect_normal(p + dir * (max_d * 0.015), dir, max_d) {
                    clamp01(1.0 - t / max_d)
                } else {
                    0.0
                }
            })
            .collect()
    } else {
        vec![0.0f32; v_len]
    };

    let uvs_owned;
    let uvs: &[[f32; 2]] = if mesh.uvs.len() == v_len && !crate::mesh::uv_bake::has_degenerate_uvs(mesh) {
        &mesh.uvs
    } else {
        uvs_owned = auto_box_uvs(&mesh.positions, &mesh.normals);
        &uvs_owned
    };

    let mut written = vec![false; n_px];
    let sf = size as f32;
    let map_uv = |uv: [f32; 2]| -> (f32, f32) {
        let u = if uv[0] >= 0.0 && uv[0] <= 1.0 { uv[0] } else { uv[0].rem_euclid(1.0) };
        let v = if uv[1] >= 0.0 && uv[1] <= 1.0 { uv[1] } else { uv[1].rem_euclid(1.0) };
        // Match MeshForge renderer/pathtrace image-row convention: y = (1.0 - v) * size
        (u * sf, (1.0 - v) * sf)
    };

    for t in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if i0 >= v_len || i1 >= v_len || i2 >= v_len {
            continue;
        }
        let uv0 = uvs[i0];
        let uv1 = uvs[i1];
        let uv2 = uvs[i2];
        let (x0, y0) = map_uv(uv0);
        let (x1, y1) = map_uv(uv1);
        let (x2, y2) = map_uv(uv2);

        let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area.abs() < 1e-5 {
            continue;
        }
        let inv_a = 1.0 / area;

        let min_x = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let max_x = (x0.max(x1).max(x2).ceil() as usize).min(size - 1);
        let min_y = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let max_y = (y0.max(y1).max(y2).ceil() as usize).min(size - 1);

        let (c0, c1, c2) = (v_curv[i0], v_curv[i1], v_curv[i2]);
        let (a0, a1, a2) = (1.0 - v_ao[i0], 1.0 - v_ao[i1], 1.0 - v_ao[i2]);
        let (u0, u1, u2) = (wnrm[i0].y, wnrm[i1].y, wnrm[i2].y);
        let (t0, t1, t2) = (v_thin[i0], v_thin[i1], v_thin[i2]);
        let (p0, p1, p2) = (wpos[i0], wpos[i1], wpos[i2]);
        let (n0, n1, n2) = (wnrm[i0], wnrm[i1], wnrm[i2]);

        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            let row = py * size;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (y1 - fy) * (x2 - fx)) * inv_a;
                let w1 = ((x2 - fx) * (y0 - fy) - (y2 - fy) * (x0 - fx)) * inv_a;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -0.015 && w1 >= -0.015 && w2 >= -0.015 {
                    let idx = row + px;
                    let cv = c0 * w0 + c1 * w1 + c2 * w2;
                    curv_buf[idx] = clamp01(cv * 1.65);
                    cav_buf[idx] = clamp01(-cv * 1.65);
                    ao_buf[idx] = clamp01(a0 * w0 + a1 * w1 + a2 * w2);
                    up_buf[idx] = clamp01(((u0 * w0 + u1 * w1 + u2 * w2) - 0.10) / 0.90);
                    thin_buf[idx] = clamp01(t0 * w0 + t1 * w1 + t2 * w2);
                    if need_pos {
                        let cw0 = w0.max(0.0);
                        let cw1 = w1.max(0.0);
                        let cw2 = w2.max(0.0);
                        let csum = (cw0 + cw1 + cw2).max(1e-6);
                        let (bw0, bw1, bw2) = (cw0 / csum, cw1 / csum, cw2 / csum);
                        let wp = p0 * bw0 + p1 * bw1 + p2 * bw2;
                        let wn = (n0 * bw0 + n1 * bw1 + n2 * bw2).norm();
                        pos_buf[idx] = [wp.x, wp.y, wp.z];
                        nrm_buf[idx] = [wn.x, wn.y, wn.z];
                    }
                    written[idx] = true;
                }
            }
        }
    }

    dilate_f32(&mut curv_buf, &written, size, 3);
    dilate_f32(&mut cav_buf, &written, size, 3);
    dilate_f32(&mut up_buf, &written, size, 3);
    if need_ao {
        dilate_f32(&mut ao_buf, &written, size, 3);
    }
    if need_thin {
        dilate_f32(&mut thin_buf, &written, size, 3);
    }
    if need_pos {
        dilate_vec3(&mut pos_buf, &written, size, 4);
        dilate_vec3(&mut nrm_buf, &written, size, 4);
    }

    GeoMaskBuffers {
        curv: curv_buf,
        cav: cav_buf,
        ao: ao_buf,
        world_up: up_buf,
        thin: thin_buf,
        pos: pos_buf,
        nrm: nrm_buf,
    }
}
