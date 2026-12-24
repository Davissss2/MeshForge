//! 3D-Aware AAA PBR Map Baker for Roblox `SurfaceAppearance` & Multi-Engine Export.
//! Supports:
//! - Per-pixel `MetalnessMap` (from `TextureMaps.metallic`, `tex=graph:` Metal channel, dual-phase patterns)
//! - Seamless 3D Triplanar bake-to-UV (`mat.triplanar = true`) -> zero UV seams on sculpted/organic meshes
//! - Real 3D BVH Hemisphere AO + 3D Mesh Curvature composited in linear light (Jimenez multi-bounce AO)
//! - Bilinear / normal-preserving resampling (never nearest-neighbor blur/aliasing unless `filter=nearest`)
//! - Alpha-preserving RGB bleed on transparent cutouts (foliage/hair) + 12px opaque gutter dilation

use crate::math::{Mat4, Vec3};
use crate::scene::MaterialDef;
use crate::textures::pbr_ops::{
    apply_linear_ao_and_curvature, apply_top_layer_rgba, bleed_rgb_preserving_alpha,
    renormalize_normal_rgba, resample_normal_bilinear, resample_r8_to_rgba_bilinear,
    resample_rgba_bilinear, sample_bilinear_normal, sample_bilinear_r8, sample_bilinear_rgba,
};
use crate::textures::{
    encode_png, generate_texture_maps_for_mesh, generate_texture_maps_min_res, hex_to_rgb_f32,
    texture_needs_mesh_geo, TextureMaps,
};
use super::bvh_bake::bake_curvature_rgba;
use super::uv_bake::{apply_uv_seam_bleed_rgba, bake_mesh_ao_rgba, has_degenerate_uvs};
use super::Mesh;

fn bake_triplanar_to_uv(
    mesh: &Mesh,
    wm: Option<&Mat4>,
    maps: &TextureMaps,
    uv_scale: [f32; 2],
    m_base: u8,
    sz: usize,
) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let n = sz * sz;
    let mut col = vec![0u8; n * 4];
    let mut nrm = vec![0u8; n * 4];
    let mut rgh = vec![140u8; n * 4];
    let mut met = vec![m_base; n * 4];
    for i in 0..n {
        let p4 = i * 4;
        col[p4 + 3] = 255;
        nrm[p4] = 128;
        nrm[p4 + 1] = 128;
        nrm[p4 + 2] = 255;
        nrm[p4 + 3] = 255;
        rgh[p4 + 3] = 255;
        met[p4 + 3] = 255;
    }

    let (mw, mh) = (maps.width as usize, maps.height as usize);
    let mut mask = vec![false; n];
    let rf = (sz - 1) as f32;
    let v_len = mesh.positions.len();
    let nm = wm.map(|m| m.normal_matrix());
    let wpos: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|&p| {
            let v = Vec3::from_arr(p);
            wm.map(|m| m.transform_point(v)).unwrap_or(v)
        })
        .collect();
    let wnrm: Vec<Vec3> = (0..v_len)
        .map(|i| {
            let nv = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            nm.as_ref()
                .map(|m| Mat4::transform_normal_with(m, nv).norm())
                .unwrap_or_else(|| nv.norm())
        })
        .collect();

    let su = uv_scale[0].abs().max(0.05) * 0.5;
    let sv = uv_scale[1].abs().max(0.05) * 0.5;

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= v_len || i1 >= v_len || i2 >= v_len {
            continue;
        }
        let (u0, v0) = (mesh.uvs[i0][0].clamp(0.0, 1.0) * rf, mesh.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (mesh.uvs[i1][0].clamp(0.0, 1.0) * rf, mesh.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (mesh.uvs[i2][0].clamp(0.0, 1.0) * rf, mesh.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 {
            continue;
        }
        let inv_d = 1.0 / denom;
        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;

        // Compute per-triangle world-space tangent basis (T along +u, B along OpenGL +Y = -v_png)
        // so triplanar normals project cleanly into the mesh's exact Roblox/glTF tangent space!
        let e1 = wpos[i1] - wpos[i0];
        let e2 = wpos[i2] - wpos[i0];
        let du1 = mesh.uvs[i1][0] - mesh.uvs[i0][0];
        // OpenGL/FBX V is bottom-up (1 - v_png), so dv_gl = -(v_png1 - v_png0)
        let dv1_gl = -(mesh.uvs[i1][1] - mesh.uvs[i0][1]);
        let du2 = mesh.uvs[i2][0] - mesh.uvs[i0][0];
        let dv2_gl = -(mesh.uvs[i2][1] - mesh.uvs[i0][1]);
        let uv_det = du1 * dv2_gl - du2 * dv1_gl;
        let (tri_t_raw, tri_b_raw) = if uv_det.abs() > 1e-8 {
            let id = 1.0 / uv_det;
            (
                (e1 * dv2_gl - e2 * dv1_gl) * id,
                (e2 * du1 - e1 * du2) * id,
            )
        } else {
            (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0))
        };

        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) * inv_d;
                let w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) * inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 {
                    continue;
                }
                let p = wpos[i0] * w0 + wpos[i1] * w1 + wpos[i2] * w2;
                let nv = (wnrm[i0] * w0 + wnrm[i1] * w1 + wnrm[i2] * w2).norm();
                // Sharp triplanar blend weights |n|^4
                let bx = nv.x.abs().powi(4);
                let by = nv.y.abs().powi(4);
                let bz = nv.z.abs().powi(4);
                let bsum = (bx + by + bz).max(1e-5);
                let (wx, wy, wz) = (bx / bsum, by / bsum, bz / bsum);

                // Project onto YZ (X-facing), XZ (Y-facing), XY (Z-facing) with consistent right-handed coords
                let (ux, vx) = (if nv.x >= 0.0 { -p.z * su } else { p.z * su }, -p.y * sv);
                let (uy, vy) = (p.x * su, if nv.y >= 0.0 { p.z * sv } else { -p.z * sv });
                let (uz, vz) = (if nv.z >= 0.0 { p.x * su } else { -p.x * su }, -p.y * sv);

                let c_x = sample_bilinear_rgba(&maps.albedo, mw, mh, ux, vx, true);
                let c_y = sample_bilinear_rgba(&maps.albedo, mw, mh, uy, vy, true);
                let c_z = sample_bilinear_rgba(&maps.albedo, mw, mh, uz, vz, true);

                let n_x = sample_bilinear_normal(&maps.normal, mw, mh, ux, vx, true);
                let n_y = sample_bilinear_normal(&maps.normal, mw, mh, uy, vy, true);
                let n_z = sample_bilinear_normal(&maps.normal, mw, mh, uz, vz, true);

                let r_x = sample_bilinear_r8(&maps.roughness, mw, mh, ux, vx, true) as f32;
                let r_y = sample_bilinear_r8(&maps.roughness, mw, mh, uy, vy, true) as f32;
                let r_z = sample_bilinear_r8(&maps.roughness, mw, mh, uz, vz, true) as f32;

                let mv = if let Some(ref mbuf) = maps.metallic {
                    let m_x = sample_bilinear_r8(mbuf, mw, mh, ux, vx, true) as f32;
                    let m_y = sample_bilinear_r8(mbuf, mw, mh, uy, vy, true) as f32;
                    let m_z = sample_bilinear_r8(mbuf, mw, mh, uz, vz, true) as f32;
                    (m_x * wx + m_y * wy + m_z * wz).round().clamp(0.0, 255.0) as u8
                } else {
                    m_base
                };

                let idx = y * sz + x;
                let p4 = idx * 4;
                for ch in 0..4 {
                    col[p4 + ch] = (c_x[ch] as f32 * wx + c_y[ch] as f32 * wy + c_z[ch] as f32 * wz)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }

                // Whiteout World-Space Triplanar Normal Blend -> Project onto Triangle OpenGL TBN!
                let dec = |b: [u8; 4]| -> (f32, f32, f32) {
                    (b[0] as f32 * (2.0 / 255.0) - 1.0, b[1] as f32 * (2.0 / 255.0) - 1.0, (b[2] as f32 * (2.0 / 255.0) - 1.0).max(0.05))
                };
                let (nx_u, nx_v, nx_z) = dec(n_x);
                let (ny_u, ny_v, ny_z) = dec(n_y);
                let (nz_u, nz_v, nz_z) = dec(n_z);
                let sx = if nv.x >= 0.0 { 1.0 } else { -1.0 };
                let sy = if nv.y >= 0.0 { 1.0 } else { -1.0 };
                let sz_s = if nv.z >= 0.0 { 1.0 } else { -1.0 };
                // World normal for each projection plane:
                // X plane: T=(0,0,-sx), B=(0,1,0), N=(sx,0,0) -> Whiteout swizzle
                let wn_x = Vec3::new(nx_z * sx + nv.x, nx_v + nv.y, -nx_u * sx + nv.z);
                // Y plane: T=(1,0,0), B=(0,0,-sy), N=(0,sy,0)
                let wn_y = Vec3::new(ny_u + nv.x, ny_z * sy + nv.y, -ny_v * sy + nv.z);
                // Z plane: T=(sz_s,0,0), B=(0,1,0), N=(0,0,sz_s)
                let wn_z = Vec3::new(nz_u * sz_s + nv.x, nz_v + nv.y, nz_z * sz_s + nv.z);
                let n_world = (wn_x * wx + wn_y * wy + wn_z * wz).norm();

                // Orthogonalize triangle TBN around interpolated vertex normal `nv`
                let mut t_vec = tri_t_raw - nv * nv.dot(tri_t_raw);
                let b_vec = if t_vec.len_sq() < 1e-10 {
                    let fb = if nv.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                    t_vec = fb.cross(nv).norm();
                    nv.cross(t_vec).norm()
                } else {
                    t_vec = t_vec.norm();
                    let hand = if nv.cross(tri_t_raw).dot(tri_b_raw) < 0.0 { -1.0 } else { 1.0 };
                    (nv.cross(t_vec) * hand).norm()
                };
                let tx = n_world.dot(t_vec).clamp(-1.0, 1.0);
                let ty = n_world.dot(b_vec).clamp(-1.0, 1.0);
                let tz = n_world.dot(nv).clamp(0.05, 1.0);
                let ninv = 1.0 / (tx * tx + ty * ty + tz * tz).sqrt().max(1e-5);
                nrm[p4] = ((tx * ninv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                nrm[p4 + 1] = ((ty * ninv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                nrm[p4 + 2] = ((tz * ninv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                nrm[p4 + 3] = 255;

                let rv = (r_x * wx + r_y * wy + r_z * wz).round().clamp(0.0, 255.0) as u8;
                rgh[p4] = rv;
                rgh[p4 + 1] = rv;
                rgh[p4 + 2] = rv;
                rgh[p4 + 3] = 255;
                met[p4] = mv;
                met[p4 + 1] = mv;
                met[p4 + 2] = mv;
                met[p4 + 3] = 255;
                mask[idx] = true;
            }
        }
    }

    // Dilate UV seams across all 4 maps & renormalize normals (prevents dark mipmap & BC5 seams on Roblox MeshParts!)
    apply_uv_seam_bleed_rgba(&mut col, &mask, sz, sz, 12);
    apply_uv_seam_bleed_rgba(&mut nrm, &mask, sz, sz, 12);
    renormalize_normal_rgba(&mut nrm);
    apply_uv_seam_bleed_rgba(&mut rgh, &mask, sz, sz, 12);
    apply_uv_seam_bleed_rgba(&mut met, &mask, sz, sz, 12);
    (col, nrm, rgh, met)
}

/// Rasterize world-space upward normal slope (`top_color` / moss / snow / dust mask) into UV space.
fn bake_world_up_mask(mesh: &Mesh, wm: Option<&Mat4>, sz: usize) -> Vec<f32> {
    let n = sz * sz;
    let mut up = vec![0.0f32; n];
    let v_len = mesh.positions.len();
    if v_len < 3 || mesh.uvs.len() != v_len {
        return up;
    }
    let nm = wm.map(|m| m.normal_matrix());
    let wy: Vec<f32> = (0..v_len)
        .map(|i| {
            let nv = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            let wn = nm
                .as_ref()
                .map(|m| Mat4::transform_normal_with(m, nv).norm())
                .unwrap_or_else(|| nv.norm());
            ((wn.y - 0.15) / 0.85).clamp(0.0, 1.0)
        })
        .collect();
    let rf = (sz - 1) as f32;
    let mut written = vec![false; n];
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= v_len || i1 >= v_len || i2 >= v_len { continue; }
        let (u0, v0) = (mesh.uvs[i0][0].clamp(0.0, 1.0) * rf, mesh.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (mesh.uvs[i1][0].clamp(0.0, 1.0) * rf, mesh.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (mesh.uvs[i2][0].clamp(0.0, 1.0) * rf, mesh.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let inv_d = 1.0 / denom;
        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) * inv_d;
                let w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) * inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                    let idx = y * sz + x;
                    up[idx] = (wy[i0] * w0 + wy[i1] * w1 + wy[i2] * w2).clamp(0.0, 1.0);
                    written[idx] = true;
                }
            }
        }
    }
    // 4-pass dilation so seam pixels inherit slope value
    let mut cur_w = written;
    let mut next_up = up.clone();
    let mut next_w = cur_w.clone();
    for _ in 0..4 {
        let mut changed = false;
        for y in 0..sz {
            for x in 0..sz {
                let idx = y * sz + x;
                if cur_w[idx] { continue; }
                let (mut sum, mut cnt) = (0.0f32, 0u32);
                for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx >= 0 && nx < sz as isize && ny >= 0 && ny < sz as isize {
                        let ni = ny as usize * sz + nx as usize;
                        if cur_w[ni] { sum += up[ni]; cnt += 1; }
                    }
                }
                if cnt > 0 {
                    next_up[idx] = sum / cnt as f32;
                    next_w[idx] = true;
                    changed = true;
                }
            }
        }
        up.copy_from_slice(&next_up);
        cur_w.copy_from_slice(&next_w);
        if !changed { break; }
    }
    up
}

/// Generate AAA full-resolution Roblox `SurfaceAppearance` PBR maps:
/// `(ColorMap, NormalMap, RoughnessMap, MetalnessMap)` with optional 3D mesh AO, 3D curvature,
/// 3D geo-masks, Triplanar bake-to-UV, per-pixel metalness, bilinear resampling, and alpha bleed.
pub fn generate_pbr_1024_maps_for_mesh(
    mat: &MaterialDef,
    res: u32,
    mesh_opt: Option<&Mesh>,
    wm_opt: Option<&Mat4>,
    ao_rgba: Option<&[u8]>,
    bake_3d: bool,
) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let sz = res.clamp(256, 2048);
    let sz_u = sz as usize;
    let n = sz_u * sz_u;
    let [cr, cg, cb] = hex_to_rgb_f32(&mat.color);
    let r_base = (mat.roughness.clamp(0.04, 1.0) * 255.0).round() as u8;
    let m_base = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let has_valid_mesh = mesh_opt
        .map(|m| !m.positions.is_empty() && m.uvs.len() == m.positions.len() && !has_degenerate_uvs(m))
        .unwrap_or(false);

    let (mut col, nrm, mut rough, mut metal) = if let Some(ref rec) = mat.texture {
        let maps = if has_valid_mesh && texture_needs_mesh_geo(rec) {
            let ident = Mat4::identity();
            generate_texture_maps_for_mesh(rec, mesh_opt.unwrap(), wm_opt.unwrap_or(&ident), sz)
        } else {
            generate_texture_maps_min_res(rec, sz)
        };
        if mat.triplanar && has_valid_mesh {
            bake_triplanar_to_uv(mesh_opt.unwrap(), wm_opt, &maps, mat.uv_scale, m_base, sz_u)
        } else if maps.width == sz && maps.height == sz {
            (
                maps.albedo.clone(),
                maps.normal.clone(),
                maps.roughness_rgba_bytes(),
                maps.metallic_rgba_bytes(m_base),
            )
        } else if maps.nearest {
            let (mw, mh) = (maps.width as usize, maps.height as usize);
            let mut c_out = vec![255u8; n * 4];
            let mut n_out = vec![255u8; n * 4];
            let mut r_out = vec![255u8; n * 4];
            let mut m_out = vec![255u8; n * 4];
            for y in 0..sz_u {
                let sy = (y * mh) / sz_u;
                for x in 0..sz_u {
                    let sx = (x * mw) / sz_u;
                    let sp = sy * mw + sx;
                    let si = sp * 4;
                    let di = (y * sz_u + x) * 4;
                    c_out[di..di + 4].copy_from_slice(&maps.albedo[si..si + 4]);
                    n_out[di..di + 4].copy_from_slice(&maps.normal[si..si + 4]);
                    let rv = maps.roughness_u8(sp);
                    let mv = maps.metallic_u8(sp, m_base);
                    r_out[di] = rv; r_out[di + 1] = rv; r_out[di + 2] = rv; r_out[di + 3] = 255;
                    m_out[di] = mv; m_out[di + 1] = mv; m_out[di + 2] = mv; m_out[di + 3] = 255;
                }
            }
            (c_out, n_out, r_out, m_out)
        } else {
            // Bilinear / normal-preserving resampling (eliminates nearest-neighbor staircasing!)
            let c_out = resample_rgba_bilinear(&maps.albedo, maps.width, maps.height, sz, sz, true);
            let n_out = resample_normal_bilinear(&maps.normal, maps.width, maps.height, sz, sz, true);
            let r_out = resample_r8_to_rgba_bilinear(&maps.roughness, maps.width, maps.height, sz, sz, true);
            let m_out = if let Some(ref mbuf) = maps.metallic {
                resample_r8_to_rgba_bilinear(mbuf, maps.width, maps.height, sz, sz, true)
            } else {
                let mut m_buf = vec![255u8; n * 4];
                for px in m_buf.chunks_exact_mut(4) {
                    px[0] = m_base; px[1] = m_base; px[2] = m_base; px[3] = 255;
                }
                m_buf
            };
            (c_out, n_out, r_out, m_out)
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
        let mut m_buf = vec![255u8; n * 4];
        for i in 0..n {
            let p4 = i * 4;
            c_buf[p4] = c0; c_buf[p4 + 1] = c1; c_buf[p4 + 2] = c2; c_buf[p4 + 3] = 255;
            n_buf[p4] = 128; n_buf[p4 + 1] = 128; n_buf[p4 + 2] = 255; n_buf[p4 + 3] = 255;
            r_buf[p4] = r_base; r_buf[p4 + 1] = r_base; r_buf[p4 + 2] = r_base; r_buf[p4 + 3] = 255;
            m_buf[p4] = m_base; m_buf[p4 + 1] = m_base; m_buf[p4 + 2] = m_base; m_buf[p4 + 3] = 255;
        }
        (c_buf, n_buf, r_buf, m_buf)
    };

    // Honor explicit `mat.roughness` tuning on standard patterns while preserving full micro-roughness contrast!
    if let Some(ref rec) = mat.texture {
        if rec.kind != "graph" && rec.kind != "img" && (mat.roughness - 0.5).abs() > 0.04 {
            let mut sum = 0.0f64;
            for px in rough.chunks_exact(4) {
                sum += px[0] as f64;
            }
            let mean_r = (sum / (n.max(1) as f64) / 255.0) as f32;
            let shift = (mat.roughness.clamp(0.06, 0.98) - mean_r) * 0.70;
            for px in rough.chunks_exact_mut(4) {
                let rv = ((px[0] as f32 / 255.0 + shift).clamp(0.06, 0.99) * 255.0).round() as u8;
                px[0] = rv;
                px[1] = rv;
                px[2] = rv;
            }
        }
    }

    let edge_rgb = mat.edge_color.as_deref().map(hex_to_rgb_f32);
    let cav_rgb = mat.cavity_color.as_deref().map(hex_to_rgb_f32);
    let top_rgb = mat.top_color.as_deref().map(hex_to_rgb_f32);
    let is_alpha_mat = mat.blend == "alpha"
        || mat.opacity < 0.99
        || mat.alpha_cut[0] > 0.0
        || mat
            .texture
            .as_ref()
            .map(|t| t.kind.contains("leaf") || t.kind.contains("foliage_card") || t.kind.contains("blossom") || t.kind.contains("pine"))
            .unwrap_or(false);

    // Real 3D BVH AO + 3D Mesh Curvature compositing in linear space (skip on leaf cards/alpha cutouts)
    if bake_3d && has_valid_mesh && !is_alpha_mat {
        let mesh = mesh_opt.unwrap();
        let bake_res = sz.clamp(256, 1024);
        let baked_ao_owned = if ao_rgba.is_none() {
            let raw = bake_mesh_ao_rgba(mesh, bake_res);
            Some(if bake_res == sz { raw } else { resample_rgba_bilinear(&raw, bake_res, bake_res, sz, sz, false) })
        } else {
            None
        };
        let eff_ao = ao_rgba.or(baked_ao_owned.as_deref());
        let raw_curv = bake_curvature_rgba(mesh, bake_res);
        let eff_curv = if bake_res == sz {
            raw_curv
        } else {
            resample_rgba_bilinear(&raw_curv, bake_res, bake_res, sz, sz, false)
        };
        let e_amt = if edge_rgb.is_some() { mat.edge_amount.clamp(0.0, 1.0) } else { 0.30 };
        let c_amt = if cav_rgb.is_some() { mat.cavity_amount.clamp(0.0, 1.0) } else { 0.32 };
        apply_linear_ao_and_curvature(
            &mut col,
            &mut rough,
            &mut metal,
            eff_ao,
            Some(&eff_curv),
            edge_rgb,
            e_amt,
            cav_rgb,
            c_amt,
            0.82,
        );
        if let Some(trgb) = top_rgb {
            let tamt = if mat.top_amount > 0.01 { mat.top_amount } else { 0.65 };
            let up_buf = bake_world_up_mask(mesh, wm_opt, sz_u);
            apply_top_layer_rgba(&mut col, &mut rough, &mut metal, &up_buf, sz_u, sz_u, trgb, tamt);
        }
    } else {
        // Fallback 2D edge/cavity + linear AO when no 3D mesh is supplied
        if edge_rgb.is_some() || cav_rgb.is_some() {
            let edge_amt = mat.edge_amount.clamp(0.0, 1.0);
            let cav_amt = mat.cavity_amount.clamp(0.0, 1.0);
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
                    let curv = (luma[i] - avg) * 6.0;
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
        if let Some(ao) = ao_rgba {
            apply_linear_ao_and_curvature(&mut col, &mut rough, &mut metal, Some(ao), None, None, 0.0, None, 0.0, 0.85);
        }
    }

    // UV seam bleed: alpha-preserving RGB bleed on transparent cutouts (eliminates mipmap halos in Roblox!)
    // and full opaque gutter bleed on opaque UV-painted textures.
    if is_alpha_mat {
        bleed_rgb_preserving_alpha(&mut col, sz_u, sz_u, 12);
    } else if mat.blend == "opaque" && mat.opacity >= 0.99 {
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
            apply_uv_seam_bleed_rgba(&mut col, &mask, sz_u, sz_u, 12);
            for px in col.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }
    }

    (
        encode_png(sz, sz, &col),
        encode_png(sz, sz, &nrm),
        encode_png(sz, sz, &rough),
        encode_png(sz, sz, &metal),
    )
}
