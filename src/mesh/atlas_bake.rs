//! Multi-Material PBR Texture Atlas Baker (Layer-1 Universal Primitive).
//! Packs all visible scene materials into one unified `res x res` RGBA Color/Normal/Roughness/Metalness
//! atlas with mipmap gutters and remaps every object's UVs into its material's atlas tile so engines
//! with 1-SurfaceAppearance-per-MeshPart limits (e.g. Roblox) preserve exact multi-material PBR in 1 mesh.

use std::collections::HashMap;

use crate::math::{Mat4, Vec3};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32};

use super::{ensure_outward_winding, has_degenerate_uvs, has_nonwhite_vcolors, is_mostly_closed, signed_volume, smart_uv_unwrap, Mesh};

#[derive(Clone, Debug)]
pub struct AtlasTileInfo {
    pub material: String,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub tri_count: usize,
    pub has_alpha: bool,
}

pub struct BakedAtlasResult {
    pub mesh: Mesh,
    pub color_png: Vec<u8>,
    pub normal_png: Vec<u8>,
    pub roughness_png: Vec<u8>,
    pub metalness_png: Vec<u8>,
    pub has_alpha: bool,
    pub tiles: Vec<AtlasTileInfo>,
}

struct MatTexData {
    w: usize,
    h: usize,
    albedo: Vec<u8>,    // RGBA
    normal: Vec<u8>,    // RGBA
    roughness: Vec<u8>, // R8
    metallic: u8,
    has_alpha: bool,
}

fn eval_mat_maps(mat: &MaterialDef, target_res: u32) -> MatTexData {
    let m_u8 = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let op_u8 = (mat.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [cr, cg, cb] = hex_to_rgb_f32(&mat.color);

    if let Some(ref rec) = mat.texture {
        let maps = generate_texture_maps_min_res(rec, target_res.clamp(64, 1024));
        let w = maps.width as usize;
        let h = maps.height as usize;
        let mut albedo = maps.albedo.clone();
        let mut has_alpha = mat.opacity < 0.99 || mat.blend == "alpha" || mat.alpha_cut[0] > 0.0;
        for px in albedo.chunks_exact_mut(4) {
            if op_u8 < 255 {
                px[3] = ((px[3] as u32 * op_u8 as u32) / 255) as u8;
            }
            if px[3] < 250 {
                has_alpha = true;
            }
        }
        MatTexData {
            w,
            h,
            albedo,
            normal: maps.normal.clone(),
            roughness: maps.roughness.clone(),
            metallic: m_u8,
            has_alpha,
        }
    } else {
        let sz = 16usize;
        let r_u8 = (mat.roughness.clamp(0.04, 1.0) * 255.0).round() as u8;
        let c0 = (cr * 255.0).round().clamp(0.0, 255.0) as u8;
        let c1 = (cg * 255.0).round().clamp(0.0, 255.0) as u8;
        let c2 = (cb * 255.0).round().clamp(0.0, 255.0) as u8;
        let mut albedo = vec![0u8; sz * sz * 4];
        let mut normal = vec![0u8; sz * sz * 4];
        let roughness = vec![r_u8; sz * sz];
        for i in 0..(sz * sz) {
            let p = i * 4;
            albedo[p] = c0; albedo[p + 1] = c1; albedo[p + 2] = c2; albedo[p + 3] = op_u8;
            normal[p] = 128; normal[p + 1] = 128; normal[p + 2] = 255; normal[p + 3] = 255;
        }
        MatTexData {
            w: sz,
            h: sz,
            albedo,
            normal,
            roughness,
            metallic: m_u8,
            has_alpha: op_u8 < 250 || mat.blend == "alpha",
        }
    }
}

#[inline]
fn sample_nearest_rgba(buf: &[u8], w: usize, h: usize, u: f32, v: f32) -> [u8; 4] {
    let uu = u.rem_euclid(1.0);
    let vv = v.rem_euclid(1.0);
    let x = ((uu * w as f32).floor() as usize).min(w.saturating_sub(1));
    let y = ((vv * h as f32).floor() as usize).min(h.saturating_sub(1));
    let p = (y * w + x) * 4;
    [buf[p], buf[p + 1], buf[p + 2], buf[p + 3]]
}

#[inline]
fn sample_nearest_r8(buf: &[u8], w: usize, h: usize, u: f32, v: f32) -> u8 {
    let uu = u.rem_euclid(1.0);
    let vv = v.rem_euclid(1.0);
    let x = ((uu * w as f32).floor() as usize).min(w.saturating_sub(1));
    let y = ((vv * h as f32).floor() as usize).min(h.saturating_sub(1));
    buf.get(y * w + x).copied().unwrap_or(128)
}

fn dilate_tile_gutter(
    buf: &mut [u8],
    atlas_sz: usize,
    ix0: usize,
    iy0: usize,
    iw: usize,
    ih: usize,
    gutter: usize,
) {
    if iw == 0 || ih == 0 || gutter == 0 {
        return;
    }
    let ix1 = ix0 + iw - 1;
    let iy1 = iy0 + ih - 1;
    let gx0 = ix0.saturating_sub(gutter);
    let gy0 = iy0.saturating_sub(gutter);
    let gx1 = (ix1 + gutter).min(atlas_sz - 1);
    let gy1 = (iy1 + gutter).min(atlas_sz - 1);
    for y in gy0..=gy1 {
        let sy = y.clamp(iy0, iy1);
        for x in gx0..=gx1 {
            if x >= ix0 && x <= ix1 && y >= iy0 && y <= iy1 {
                continue;
            }
            let sx = x.clamp(ix0, ix1);
            let src = (sy * atlas_sz + sx) * 4;
            let dst = (y * atlas_sz + x) * 4;
            let px = [buf[src], buf[src + 1], buf[src + 2], buf[src + 3]];
            buf[dst..dst + 4].copy_from_slice(&px);
        }
    }
}

/// Bakes all visible non-reference objects in `engine` into 1 single unified `Mesh` + 4 PBR atlas PNGs.
pub fn bake_scene_pbr_atlas(engine: &SceneEngine, res: u32) -> Result<BakedAtlasResult, String> {
    let sz = res.clamp(256, 2048) as usize;
    let built = engine.build_all_meshes();

    // Group visible non-ref meshes by material name in deterministic order
    let mut mat_order: Vec<String> = Vec::new();
    let mut mat_groups: HashMap<String, Vec<(Mesh, [f32; 2])>> = HashMap::new();

    for (obj, mesh_arc, wm) in built {
        if obj.is_ref || mesh_arc.positions.is_empty() || mesh_arc.indices.is_empty() {
            continue;
        }
        let mut m = (*mesh_arc).clone();
        if is_mostly_closed(&m) && signed_volume(&m) < -1e-6 {
            ensure_outward_winding(&mut m);
        }
        // Transform into world space so the merged atlas mesh sits in exact scene coordinates
        let nm = wm.normal_matrix();
        for p in &mut m.positions {
            *p = wm.transform_point(Vec3::from_arr(*p)).to_arr();
        }
        for n in &mut m.normals {
            *n = Mat4::transform_normal_with(&nm, Vec3::from_arr(*n)).norm().to_arr();
        }
        if m.uvs.len() != m.positions.len() || has_degenerate_uvs(&m) {
            smart_uv_unwrap(&mut m, 66.0, 0.01);
        }
        let uv_rep = engine
            .state
            .materials
            .get(&obj.material)
            .map(|md| md.uv_scale)
            .unwrap_or([1.0, 1.0]);

        if !mat_groups.contains_key(&obj.material) {
            mat_order.push(obj.material.clone());
        }
        mat_groups.entry(obj.material.clone()).or_default().push((m, uv_rep));
    }

    if mat_order.is_empty() {
        return Err("bake_scene_pbr_atlas: scene has no visible meshes".into());
    }

    let n_mats = mat_order.len();
    let cols = (n_mats as f32).sqrt().ceil() as usize;
    let rows = (n_mats + cols - 1) / cols;
    let cell_w = sz / cols;
    let cell_h = sz / rows;
    let gutter = if n_mats == 1 { 0 } else { (sz / 128).clamp(4, 8).min(cell_w / 6).min(cell_h / 6) };
    let inner_w = cell_w.saturating_sub(gutter * 2).max(8);
    let inner_h = cell_h.saturating_sub(gutter * 2).max(8);

    let mut atlas_col = vec![0u8; sz * sz * 4];
    let mut atlas_nrm = vec![0u8; sz * sz * 4];
    let mut atlas_rgh = vec![0u8; sz * sz * 4];
    let mut atlas_met = vec![0u8; sz * sz * 4];
    for i in 0..(sz * sz) {
        let p = i * 4;
        atlas_col[p + 3] = 255;
        atlas_nrm[p] = 128; atlas_nrm[p + 1] = 128; atlas_nrm[p + 2] = 255; atlas_nrm[p + 3] = 255;
        atlas_rgh[p] = 180; atlas_rgh[p + 1] = 180; atlas_rgh[p + 2] = 180; atlas_rgh[p + 3] = 255;
        atlas_met[p + 3] = 255;
    }

    let mut out_mesh = Mesh::new();
    let mut any_alpha = false;
    let mut tiles: Vec<AtlasTileInfo> = Vec::with_capacity(n_mats);
    let inv_sz = 1.0 / sz as f32;

    for (mi, mat_name) in mat_order.iter().enumerate() {
        let col_idx = mi % cols;
        let row_idx = mi / cols;
        let ix0 = col_idx * cell_w + gutter;
        let iy0 = row_idx * cell_h + gutter;
        let tile_res = inner_w.max(inner_h).clamp(64, 1024) as u32;

        let default_mat = MaterialDef::default_mat(mat_name);
        let mat_def = engine.state.materials.get(mat_name).unwrap_or(&default_mat);
        let td = eval_mat_maps(mat_def, tile_res);
        if td.has_alpha {
            any_alpha = true;
        }

        let Some(group_meshes) = mat_groups.get_mut(mat_name) else { continue };
        let use_raster_bake = group_meshes.iter().any(|(m, uv_rep)| {
            has_nonwhite_vcolors(m)
                || (uv_rep[0] - 1.0).abs() > 0.02
                || (uv_rep[1] - 1.0).abs() > 0.02
                || m.uvs.iter().any(|uv| uv[0] < -0.05 || uv[0] > 1.05 || uv[1] < -0.05 || uv[1] > 1.05)
        });

        // Pre-fill tile background with the material's procedural texture (guarantees clean backdrop + non-raster case)
        for ty in 0..inner_h {
            let vf = (ty as f32 + 0.5) / inner_h as f32;
            let ay = iy0 + ty;
            for tx in 0..inner_w {
                let uf = (tx as f32 + 0.5) / inner_w as f32;
                let ax = ix0 + tx;
                let dst = (ay * sz + ax) * 4;
                let c = sample_nearest_rgba(&td.albedo, td.w, td.h, uf, vf);
                let n = sample_nearest_rgba(&td.normal, td.w, td.h, uf, vf);
                let rv = sample_nearest_r8(&td.roughness, td.w, td.h, uf, vf);
                atlas_col[dst..dst + 4].copy_from_slice(&c);
                atlas_nrm[dst..dst + 4].copy_from_slice(&n);
                atlas_rgh[dst] = rv; atlas_rgh[dst + 1] = rv; atlas_rgh[dst + 2] = rv; atlas_rgh[dst + 3] = 255;
                atlas_met[dst] = td.metallic; atlas_met[dst + 1] = td.metallic; atlas_met[dst + 2] = td.metallic; atlas_met[dst + 3] = 255;
            }
        }

        let u0 = (ix0 as f32 + 0.5) * inv_sz;
        let v0 = (iy0 as f32 + 0.5) * inv_sz;
        let du = ((inner_w as f32 - 1.0).max(1.0)) * inv_sz;
        let dv = ((inner_h as f32 - 1.0).max(1.0)) * inv_sz;

        let mut group_tris = 0usize;

        if use_raster_bake {
            // Merge all meshes in this material group, preserve original UVs for texture sampling,
            // smart-unwrap into [0,1]^2 for non-overlapping baking, and rasterize procedural tex * vcolor!
            let mut merged = Mesh::new();
            let mut orig_uvs: Vec<[f32; 2]> = Vec::new();
            for (m, uv_rep) in group_meshes.iter() {
                let vbase = merged.positions.len() as u32;
                let has_vc = m.colors.len() == m.positions.len();
                for i in 0..m.positions.len() {
                    merged.positions.push(m.positions[i]);
                    merged.normals.push(m.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
                    let uv = m.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    merged.uvs.push(uv);
                    orig_uvs.push([uv[0] * uv_rep[0], uv[1] * uv_rep[1]]);
                    merged.colors.push(if has_vc { m.colors[i] } else { [1.0, 1.0, 1.0, 1.0] });
                }
                for &idx in &m.indices {
                    merged.indices.push(vbase + idx);
                }
            }
            // If any UVs are outside [0,1] or multiple objects share this tile with vcolors, pack cleanly
            let mut packed = merged.clone();
            let needs_repack = group_meshes.len() > 1
                || packed.uvs.iter().any(|uv| uv[0] < -0.02 || uv[0] > 1.02 || uv[1] < -0.02 || uv[1] > 1.02);
            if needs_repack {
                smart_uv_unwrap(&mut packed, 66.0, 0.012);
            }

            // Rasterize into tile using `packed` UVs and sampling `td` + `packed.colors`
            let mut covered = vec![false; inner_w * inner_h];
            let wf = (inner_w - 1).max(1) as f32;
            let hf = (inner_h - 1).max(1) as f32;
            // Map triangle index -> original UV rep when not repacked, else sample packed UV * avg_rep
            let avg_rep = group_meshes.first().map(|(_, r)| *r).unwrap_or([1.0, 1.0]);
            for (ti, tri) in packed.indices.chunks_exact(3).enumerate() {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                let (pu0, pv0) = (packed.uvs[i0][0] * wf, packed.uvs[i0][1] * hf);
                let (pu1, pv1) = (packed.uvs[i1][0] * wf, packed.uvs[i1][1] * hf);
                let (pu2, pv2) = (packed.uvs[i2][0] * wf, packed.uvs[i2][1] * hf);
                let denom = (pv1 - pv2) * (pu0 - pu2) + (pu2 - pu1) * (pv0 - pv2);
                if denom.abs() < 1e-5 { continue; }
                let inv_d = 1.0 / denom;
                let x0 = pu0.min(pu1).min(pu2).floor().max(0.0) as usize;
                let x1 = pu0.max(pu1).max(pu2).ceil().min(wf) as usize;
                let y0 = pv0.min(pv1).min(pv2).floor().max(0.0) as usize;
                let y1 = pv0.max(pv1).max(pv2).ceil().min(hf) as usize;

                let (su0, sv0, su1, sv1, su2, sv2) = if !needs_repack && ti * 3 + 2 < merged.indices.len() {
                    let o0 = orig_uvs[merged.indices[ti * 3] as usize];
                    let o1 = orig_uvs[merged.indices[ti * 3 + 1] as usize];
                    let o2 = orig_uvs[merged.indices[ti * 3 + 2] as usize];
                    (o0[0], o0[1], o1[0], o1[1], o2[0], o2[1])
                } else {
                    (
                        packed.uvs[i0][0] * avg_rep[0], packed.uvs[i0][1] * avg_rep[1],
                        packed.uvs[i1][0] * avg_rep[0], packed.uvs[i1][1] * avg_rep[1],
                        packed.uvs[i2][0] * avg_rep[0], packed.uvs[i2][1] * avg_rep[1],
                    )
                };
                let c0 = packed.colors.get(i0).copied().unwrap_or([1.0; 4]);
                let c1 = packed.colors.get(i1).copied().unwrap_or([1.0; 4]);
                let c2 = packed.colors.get(i2).copied().unwrap_or([1.0; 4]);

                for y in y0..=y1 {
                    let py = y as f32 + 0.5;
                    for x in x0..=x1 {
                        let px = x as f32 + 0.5;
                        let w0 = ((pv1 - pv2) * (px - pu2) + (pu2 - pu1) * (py - pv2)) * inv_d;
                        let w1 = ((pv2 - pv0) * (px - pu2) + (pu0 - pu2) * (py - pv2)) * inv_d;
                        let w2 = 1.0 - w0 - w1;
                        if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                            let su = w0 * su0 + w1 * su1 + w2 * su2;
                            let sv = w0 * sv0 + w1 * sv1 + w2 * sv2;
                            let tc = sample_nearest_rgba(&td.albedo, td.w, td.h, su, sv);
                            let tn = sample_nearest_rgba(&td.normal, td.w, td.h, su, sv);
                            let tr = sample_nearest_r8(&td.roughness, td.w, td.h, su, sv);
                            let vr = (w0 * c0[0] + w1 * c1[0] + w2 * c2[0]).clamp(0.0, 1.0);
                            let vg = (w0 * c0[1] + w1 * c1[1] + w2 * c2[1]).clamp(0.0, 1.0);
                            let vb = (w0 * c0[2] + w1 * c1[2] + w2 * c2[2]).clamp(0.0, 1.0);
                            let va = (w0 * c0[3] + w1 * c1[3] + w2 * c2[3]).clamp(0.0, 1.0);
                            let dst = ((iy0 + y) * sz + (ix0 + x)) * 4;
                            atlas_col[dst] = (tc[0] as f32 * vr).round().clamp(0.0, 255.0) as u8;
                            atlas_col[dst + 1] = (tc[1] as f32 * vg).round().clamp(0.0, 255.0) as u8;
                            atlas_col[dst + 2] = (tc[2] as f32 * vb).round().clamp(0.0, 255.0) as u8;
                            atlas_col[dst + 3] = (tc[3] as f32 * va).round().clamp(0.0, 255.0) as u8;
                            atlas_nrm[dst..dst + 4].copy_from_slice(&tn);
                            atlas_rgh[dst] = tr; atlas_rgh[dst + 1] = tr; atlas_rgh[dst + 2] = tr; atlas_rgh[dst + 3] = 255;
                            atlas_met[dst] = td.metallic; atlas_met[dst + 1] = td.metallic; atlas_met[dst + 2] = td.metallic; atlas_met[dst + 3] = 255;
                            covered[y * inner_w + x] = true;
                        }
                    }
                }
            }

            // 3-pass inner seam dilation inside this tile so UV island seams never bleed background color
            for _ in 0..3 {
                let prev_cov = covered.clone();
                let mut writes: Vec<(usize, usize, [u8; 4], [u8; 4], u8)> = Vec::new();
                for y in 0..inner_h {
                    for x in 0..inner_w {
                        if prev_cov[y * inner_w + x] { continue; }
                        let mut cr = 0u32; let mut cg = 0u32; let mut cb = 0u32; let mut ca = 0u32;
                        let mut nr = 0u32; let mut ng = 0u32; let mut nb = 0u32;
                        let mut rr = 0u32; let mut cnt = 0u32;
                        for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                            let nx = x as isize + dx;
                            let ny = y as isize + dy;
                            if nx >= 0 && nx < inner_w as isize && ny >= 0 && ny < inner_h as isize {
                                let ni = ny as usize * inner_w + nx as usize;
                                if prev_cov[ni] {
                                    let sp = ((iy0 + ny as usize) * sz + (ix0 + nx as usize)) * 4;
                                    cr += atlas_col[sp] as u32; cg += atlas_col[sp + 1] as u32;
                                    cb += atlas_col[sp + 2] as u32; ca += atlas_col[sp + 3] as u32;
                                    nr += atlas_nrm[sp] as u32; ng += atlas_nrm[sp + 1] as u32; nb += atlas_nrm[sp + 2] as u32;
                                    rr += atlas_rgh[sp] as u32;
                                    cnt += 1;
                                }
                            }
                        }
                        if cnt > 0 {
                            writes.push((
                                x, y,
                                [(cr / cnt) as u8, (cg / cnt) as u8, (cb / cnt) as u8, (ca / cnt) as u8],
                                [(nr / cnt) as u8, (ng / cnt) as u8, (nb / cnt) as u8, 255],
                                (rr / cnt) as u8,
                            ));
                        }
                    }
                }
                for (x, y, c, n, r) in writes {
                    let dst = ((iy0 + y) * sz + (ix0 + x)) * 4;
                    atlas_col[dst..dst + 4].copy_from_slice(&c);
                    atlas_nrm[dst..dst + 4].copy_from_slice(&n);
                    atlas_rgh[dst] = r; atlas_rgh[dst + 1] = r; atlas_rgh[dst + 2] = r; atlas_rgh[dst + 3] = 255;
                    covered[y * inner_w + x] = true;
                }
            }

            // Append `packed` into `out_mesh` with UVs remapped to this atlas tile (clear vcolors since baked into ColorMap!)
            let vbase = out_mesh.positions.len() as u32;
            for i in 0..packed.positions.len() {
                out_mesh.positions.push(packed.positions[i]);
                out_mesh.normals.push(packed.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
                let uv = packed.uvs[i];
                out_mesh.uvs.push([u0 + uv[0].clamp(0.0, 1.0) * du, v0 + uv[1].clamp(0.0, 1.0) * dv]);
            }
            for &idx in &packed.indices {
                out_mesh.indices.push(vbase + idx);
            }
            group_tris = packed.indices.len() / 3;
        } else {
            // Standard [0,1]^2 UV direct tile remap (zero resampling blur, preserves exact 1:1 leaf card alpha!)
            for (m, _) in group_meshes.iter() {
                let vbase = out_mesh.positions.len() as u32;
                for i in 0..m.positions.len() {
                    out_mesh.positions.push(m.positions[i]);
                    out_mesh.normals.push(m.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
                    let uv = m.uvs.get(i).copied().unwrap_or([0.5, 0.5]);
                    out_mesh.uvs.push([u0 + uv[0].clamp(0.0, 1.0) * du, v0 + uv[1].clamp(0.0, 1.0) * dv]);
                }
                for &idx in &m.indices {
                    out_mesh.indices.push(vbase + idx);
                }
                group_tris += m.indices.len() / 3;
            }
        }

        dilate_tile_gutter(&mut atlas_col, sz, ix0, iy0, inner_w, inner_h, gutter);
        dilate_tile_gutter(&mut atlas_nrm, sz, ix0, iy0, inner_w, inner_h, gutter);
        dilate_tile_gutter(&mut atlas_rgh, sz, ix0, iy0, inner_w, inner_h, gutter);
        dilate_tile_gutter(&mut atlas_met, sz, ix0, iy0, inner_w, inner_h, gutter);

        tiles.push(AtlasTileInfo {
            material: mat_name.clone(),
            u0,
            v0,
            u1: u0 + du,
            v1: v0 + dv,
            tri_count: group_tris,
            has_alpha: td.has_alpha,
        });
    }

    Ok(BakedAtlasResult {
        mesh: out_mesh,
        color_png: encode_png(sz as u32, sz as u32, &atlas_col),
        normal_png: encode_png(sz as u32, sz as u32, &atlas_nrm),
        roughness_png: encode_png(sz as u32, sz as u32, &atlas_rgh),
        metalness_png: encode_png(sz as u32, sz as u32, &atlas_met),
        has_alpha: any_alpha,
        tiles,
    })
}
