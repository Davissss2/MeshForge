//! Multi-Material PBR Texture Atlas Baker (Layer-1 Universal Primitive).
//! Packs all visible scene materials into one unified `res x res` RGBA Color/Normal/Roughness/Metalness
//! atlas with scene-wide BVH Ambient Occlusion, geometric curvature edge/cavity wear, top weathering,
//! procedural micro-grain, and anti-bleed mipmap gutters so single-SurfaceAppearance engines (Roblox)
//! render rich multi-material PBR in 1 unified mesh with zero flat-plastic patches or UV tile bleed.

use std::collections::HashMap;

use crate::export::fbx::project_world_box_uv;
use crate::math::{Mat4, Vec3};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32};

use super::{
    ensure_outward_winding, has_degenerate_uvs, has_nonwhite_vcolors, is_mostly_closed,
    signed_volume, smart_uv_unwrap, Mesh,
};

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
    metallic_map: Option<Vec<u8>>, // Optional per-pixel R8
    metallic: u8,
    has_alpha: bool,
    nearest: bool,
}

struct GroupEntry {
    mesh: Mesh,
    uv_rep: [f32; 2],
    ao: Vec<f32>,
    curv: Vec<f32>,
}

#[inline]
fn hash2d_tile(ix: i32, iy: i32, period: i32, seed: u32) -> f32 {
    let x = ix.rem_euclid(period) as u32;
    let y = iy.rem_euclid(period) as u32;
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 * (1.0 / 65535.0)
}

fn tile_fbm(u: f32, v: f32, base_freq: i32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.55f32;
    let mut norm = 0.0f32;
    let mut freq = base_freq.max(2);
    for oct in 0..3u32 {
        let fx = u * freq as f32;
        let fy = v * freq as f32;
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let sx = tx * tx * (3.0 - 2.0 * tx);
        let sy = ty * ty * (3.0 - 2.0 * ty);
        let s = seed.wrapping_add(oct.wrapping_mul(131));
        let a = hash2d_tile(x0, y0, freq, s);
        let b = hash2d_tile(x0 + 1, y0, freq, s);
        let c = hash2d_tile(x0, y0 + 1, freq, s);
        let d = hash2d_tile(x0 + 1, y0 + 1, freq, s);
        let n = (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy;
        sum += n * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2;
    }
    if norm > 0.0 { sum / norm } else { 0.5 }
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
        if has_alpha {
            crate::textures::pbr_ops::bleed_rgb_preserving_alpha(&mut albedo, w, h, 8);
        }
        MatTexData {
            w,
            h,
            albedo,
            normal: maps.normal.clone(),
            roughness: maps.roughness.clone(),
            metallic_map: maps.metallic.clone(),
            metallic: m_u8,
            has_alpha,
            nearest: maps.nearest,
        }
    } else {
        // Synthesize subtle seamless tactile micro-grain so untextured materials never look like dead flat plastic.
        let sz = 128usize;
        let r_base = mat.roughness.clamp(0.04, 1.0);
        let is_emissive = mat.emissive_intensity > 0.05 && mat.emissive != "#000000";
        let grain_amp = if is_emissive || r_base < 0.14 { 0.01 } else { (0.025 + r_base * 0.045).clamp(0.02, 0.075) };
        let mut seed = 2166136261u32;
        for b in mat.id.as_bytes() {
            seed = (seed ^ (*b as u32)).wrapping_mul(16777619);
        }
        let mut heights = vec![0.5f32; sz * sz];
        let mut albedo = vec![0u8; sz * sz * 4];
        let mut normal = vec![0u8; sz * sz * 4];
        let mut roughness = vec![0u8; sz * sz];
        for y in 0..sz {
            let vf = y as f32 / sz as f32;
            for x in 0..sz {
                let uf = x as f32 / sz as f32;
                let n = tile_fbm(uf, vf, 8, seed);
                let idx = y * sz + x;
                heights[idx] = n;
                let delta = (n - 0.5) * 2.0 * grain_amp;
                let p = idx * 4;
                albedo[p] = ((cr + delta) * 255.0).round().clamp(0.0, 255.0) as u8;
                albedo[p + 1] = ((cg + delta) * 255.0).round().clamp(0.0, 255.0) as u8;
                albedo[p + 2] = ((cb + delta) * 255.0).round().clamp(0.0, 255.0) as u8;
                albedo[p + 3] = op_u8;
                roughness[idx] = ((r_base - delta * 0.9) * 255.0).round().clamp(10.0, 255.0) as u8;
            }
        }
        let bump_s = if is_emissive || r_base < 0.14 { 0.0 } else { (0.4 + r_base * 1.1).clamp(0.2, 1.6) };
        for y in 0..sz {
            let ym = (y + sz - 1) % sz;
            let yp = (y + 1) % sz;
            for x in 0..sz {
                let xm = (x + sz - 1) % sz;
                let xp = (x + 1) % sz;
                let dx = (heights[y * sz + xp] - heights[y * sz + xm]) * bump_s;
                let dy = (heights[yp * sz + x] - heights[ym * sz + x]) * bump_s;
                let inv = 1.0 / (dx * dx + dy * dy + 1.0).sqrt();
                let p = (y * sz + x) * 4;
                normal[p] = ((-dx * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                normal[p + 1] = ((-dy * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                normal[p + 2] = ((inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                normal[p + 3] = 255;
            }
        }
        MatTexData {
            w: sz,
            h: sz,
            albedo,
            normal,
            roughness,
            metallic_map: None,
            metallic: m_u8,
            has_alpha: op_u8 < 250 || mat.blend == "alpha",
            nearest: false,
        }
    }
}

/// Signed geometric curvature per vertex in `[-1.0, 1.0]`: `+` = convex sharp edge, `-` = concave corner/crevice.
fn compute_vertex_curvature(mesh: &Mesh) -> Vec<f32> {
    let vn = mesh.positions.len();
    if vn == 0 || mesh.indices.len() < 3 {
        return vec![0.0; vn];
    }
    let qkey = |p: [f32; 3]| -> [i32; 3] {
        [(p[0] * 1000.0).round() as i32, (p[1] * 1000.0).round() as i32, (p[2] * 1000.0).round() as i32]
    };
    let mut nbr_sum: HashMap<[i32; 3], (Vec3, f32, u32)> = HashMap::with_capacity(vn);
    let mut nrm_sum: HashMap<[i32; 3], Vec3> = HashMap::with_capacity(vn);
    for i in 0..vn {
        let k = qkey(mesh.positions[i]);
        let n = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
        let entry = nrm_sum.entry(k).or_insert(Vec3::ZERO);
        *entry = *entry + n;
    }
    for tri in mesh.indices.chunks_exact(3) {
        let idx = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let ps = [
            Vec3::from_arr(mesh.positions[idx[0]]),
            Vec3::from_arr(mesh.positions[idx[1]]),
            Vec3::from_arr(mesh.positions[idx[2]]),
        ];
        let ks = [qkey(mesh.positions[idx[0]]), qkey(mesh.positions[idx[1]]), qkey(mesh.positions[idx[2]])];
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let elen = (ps[b] - ps[a]).len();
            if elen < 1e-6 { continue; }
            let ea = nbr_sum.entry(ks[a]).or_insert((Vec3::ZERO, 0.0, 0));
            ea.0 = ea.0 + ps[b]; ea.1 += elen; ea.2 += 1;
            let eb = nbr_sum.entry(ks[b]).or_insert((Vec3::ZERO, 0.0, 0));
            eb.0 = eb.0 + ps[a]; eb.1 += elen; eb.2 += 1;
        }
    }
    let mut out = vec![0.0f32; vn];
    for i in 0..vn {
        let k = qkey(mesh.positions[i]);
        let p = Vec3::from_arr(mesh.positions[i]);
        let avg_n = nrm_sum.get(&k).copied().unwrap_or(Vec3::new(0.0, 1.0, 0.0)).norm();
        if let Some(&(sum_p, sum_l, cnt)) = nbr_sum.get(&k) {
            if cnt > 0 && sum_l > 1e-6 {
                let avg_p = sum_p * (1.0 / cnt as f32);
                let avg_l = sum_l / cnt as f32;
                let lap = (p - avg_p).dot(avg_n) / avg_l;
                out[i] = (lap * 2.2).clamp(-1.0, 1.0);
            }
        }
    }
    out
}

#[inline]
fn sample_rgba(buf: &[u8], w: usize, h: usize, u: f32, v: f32, nearest: bool) -> [f32; 4] {
    let uu = u.rem_euclid(1.0);
    let vv = v.rem_euclid(1.0);
    if nearest || w <= 2 || h <= 2 {
        let x = ((uu * w as f32).floor() as usize).min(w - 1);
        let y = ((vv * h as f32).floor() as usize).min(h - 1);
        let p = (y * w + x) * 4;
        return [buf[p] as f32, buf[p + 1] as f32, buf[p + 2] as f32, buf[p + 3] as f32];
    }
    let fx = uu * w as f32 - 0.5;
    let fy = vv * h as f32 - 0.5;
    let x0 = (fx.floor() as isize).rem_euclid(w as isize) as usize;
    let y0 = (fy.floor() as isize).rem_euclid(h as isize) as usize;
    let x1 = (x0 + 1) % w;
    let y1 = (y0 + 1) % h;
    let tx = fx - fx.floor();
    let ty = fy - fy.floor();
    let p00 = (y0 * w + x0) * 4;
    let p10 = (y0 * w + x1) * 4;
    let p01 = (y1 * w + x0) * 4;
    let p11 = (y1 * w + x1) * 4;
    let mut res = [0.0f32; 4];
    for c in 0..4 {
        let top = buf[p00 + c] as f32 * (1.0 - tx) + buf[p10 + c] as f32 * tx;
        let bot = buf[p01 + c] as f32 * (1.0 - tx) + buf[p11 + c] as f32 * tx;
        res[c] = top * (1.0 - ty) + bot * ty;
    }
    res
}

#[inline]
fn sample_r8(buf: &[u8], w: usize, h: usize, u: f32, v: f32, nearest: bool) -> f32 {
    let uu = u.rem_euclid(1.0);
    let vv = v.rem_euclid(1.0);
    if nearest || w <= 2 || h <= 2 {
        let x = ((uu * w as f32).floor() as usize).min(w - 1);
        let y = ((vv * h as f32).floor() as usize).min(h - 1);
        return buf.get(y * w + x).copied().unwrap_or(128) as f32;
    }
    let fx = uu * w as f32 - 0.5;
    let fy = vv * h as f32 - 0.5;
    let x0 = (fx.floor() as isize).rem_euclid(w as isize) as usize;
    let y0 = (fy.floor() as isize).rem_euclid(h as isize) as usize;
    let x1 = (x0 + 1) % w;
    let y1 = (y0 + 1) % h;
    let tx = fx - fx.floor();
    let ty = fy - fy.floor();
    let r00 = buf.get(y0 * w + x0).copied().unwrap_or(128) as f32;
    let r10 = buf.get(y0 * w + x1).copied().unwrap_or(128) as f32;
    let r01 = buf.get(y1 * w + x0).copied().unwrap_or(128) as f32;
    let r11 = buf.get(y1 * w + x1).copied().unwrap_or(128) as f32;
    let top = r00 * (1.0 - tx) + r10 * tx;
    let bot = r01 * (1.0 - tx) + r11 * tx;
    top * (1.0 - ty) + bot * ty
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

#[inline]
fn vert_attr_key(p: [f32; 3], n: [f32; 3]) -> [u32; 6] {
    [p[0].to_bits(), p[1].to_bits(), p[2].to_bits(), n[0].to_bits(), n[1].to_bits(), n[2].to_bits()]
}

/// Bakes all visible non-reference objects in `engine` into 1 single unified `Mesh` + 4 PBR atlas PNGs
/// with real scene-wide BVH Ambient Occlusion, geometric curvature edge/cavity wear, and anti-bleed UVs.
#[allow(dead_code)]
#[allow(dead_code)]
pub fn bake_scene_pbr_atlas(engine: &SceneEngine, res: u32) -> Result<BakedAtlasResult, String> {
    bake_scene_pbr_atlas_ex(engine, res, true, 0.0)
}

/// Extended PBR atlas baker allowing explicit control over `bake_ao` and optional `uv_world_scale` override.
pub fn bake_scene_pbr_atlas_ex(
    engine: &SceneEngine,
    res: u32,
    bake_ao: bool,
    uv_world_scale_override: f32,
) -> Result<BakedAtlasResult, String> {
    let sz = res.clamp(256, 2048) as usize;
    let built = engine.build_all_meshes();

    // 1. Transform all visible meshes to world space and assemble unified BVH mesh for cross-object AO & curvature
    let mut prepared: Vec<(String, Mesh, [f32; 2], usize, usize)> = Vec::new();
    let mut scene_mesh = Mesh::new();

    for (obj, mesh_arc, wm) in built {
        if obj.is_ref || obj.id.starts_with("UCX_") || mesh_arc.positions.is_empty() || mesh_arc.indices.is_empty() {
            continue;
        }
        let mut m = (*mesh_arc).clone();
        if !obj.inverted_hull && is_mostly_closed(&m) && signed_volume(&m) < -1e-6 {
            ensure_outward_winding(&mut m);
        }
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
        let uv_rep = engine.state.materials.get(&obj.material).map(|md| md.uv_scale).unwrap_or([1.0, 1.0]);
        let v_start = scene_mesh.positions.len();
        let vbase = v_start as u32;
        for i in 0..m.positions.len() {
            scene_mesh.positions.push(m.positions[i]);
            scene_mesh.normals.push(m.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            scene_mesh.uvs.push(m.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
        }
        for &idx in &m.indices {
            scene_mesh.indices.push(vbase + idx);
        }
        let v_end = scene_mesh.positions.len();
        prepared.push((obj.material.clone(), m, uv_rep, v_start, v_end));
    }

    if prepared.is_empty() {
        return Err("bake_scene_pbr_atlas: scene has no visible meshes".into());
    }

    let scene_ao = if bake_ao {
        super::bvh_bake::compute_bvh_vertex_ao(&scene_mesh, 16, 0.35)
    } else {
        vec![1.0; scene_mesh.positions.len()]
    };
    let scene_curv = compute_vertex_curvature(&scene_mesh);

    let mut mat_order: Vec<String> = Vec::new();
    let mut mat_groups: HashMap<String, Vec<GroupEntry>> = HashMap::new();
    for (mat_name, m, uv_rep, v0, v1) in prepared {
        if !mat_groups.contains_key(&mat_name) {
            mat_order.push(mat_name.clone());
        }
        mat_groups.entry(mat_name).or_default().push(GroupEntry {
            mesh: m,
            uv_rep,
            ao: scene_ao[v0..v1].to_vec(),
            curv: scene_curv[v0..v1].to_vec(),
        });
    }

    let n_mats = mat_order.len();
    // Area-weighted treemap packing (damped by pow 0.65 so large walls/bodies get high texel density while small accents stay crisp!)
    fn mesh_area_3d(m: &Mesh) -> f32 {
        let mut a = 0.0f32;
        for tri in m.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 < m.positions.len() && i1 < m.positions.len() && i2 < m.positions.len() {
                let p0 = Vec3::from_arr(m.positions[i0]);
                let p1 = Vec3::from_arr(m.positions[i1]);
                let p2 = Vec3::from_arr(m.positions[i2]);
                a += (p1 - p0).cross(p2 - p0).len() * 0.5;
            }
        }
        a.max(1e-4)
    }
    fn pack_treemap_rects(
        items: &[(usize, f32)],
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        out: &mut [(usize, usize, usize, usize)],
    ) {
        if items.is_empty() || w == 0 || h == 0 { return; }
        if items.len() == 1 { out[items[0].0] = (x, y, w, h); return; }
        let total: f32 = items.iter().map(|(_, a)| *a).sum::<f32>().max(1e-6);
        let mut acc = 0.0f32;
        let mut split = 1usize;
        for (idx, (_, a)) in items.iter().enumerate() {
            acc += *a;
            if acc >= total * 0.5 || idx + 1 == items.len() - 1 {
                split = (idx + 1).clamp(1, items.len() - 1);
                break;
            }
        }
        let left_sum: f32 = items[..split].iter().map(|(_, a)| *a).sum();
        let ratio = (left_sum / total).clamp(0.18, 0.82);
        let min_cell = 32usize;
        if w >= h {
            let w1 = ((w as f32 * ratio).round() as usize).clamp(min_cell.min(w / 2), w.saturating_sub(min_cell.min(w / 2)).max(1));
            pack_treemap_rects(&items[..split], x, y, w1, h, out);
            pack_treemap_rects(&items[split..], x + w1, y, w.saturating_sub(w1), h, out);
        } else {
            let h1 = ((h as f32 * ratio).round() as usize).clamp(min_cell.min(h / 2), h.saturating_sub(min_cell.min(h / 2)).max(1));
            pack_treemap_rects(&items[..split], x, y, w, h1, out);
            pack_treemap_rects(&items[split..], x, y + h1, w, h.saturating_sub(h1), out);
        }
    }
    let mut weighted: Vec<(usize, f32)> = mat_order
        .iter()
        .enumerate()
        .map(|(i, mn)| {
            let area: f32 = mat_groups
                .get(mn)
                .map(|gs| gs.iter().map(|g| mesh_area_3d(&g.mesh)).sum::<f32>())
                .unwrap_or(1.0);
            (i, area.powf(0.65).max(0.05))
        })
        .collect();
    weighted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut cell_rects = vec![(0usize, 0usize, sz, sz); n_mats];
    pack_treemap_rects(&weighted, 0, 0, sz, sz, &mut cell_rects);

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
    let pad_px = if n_mats == 1 { 0.5f32 } else { 1.5f32 };

    for (mi, mat_name) in mat_order.iter().enumerate() {
        let (cx0, cy0, cell_w, cell_h) = cell_rects[mi];
        let gutter = if n_mats == 1 { 0 } else { (sz / 64).clamp(6, 12).min(cell_w / 6).min(cell_h / 6) };
        let ix0 = cx0 + gutter;
        let iy0 = cy0 + gutter;
        let inner_w = cell_w.saturating_sub(gutter * 2).max(8);
        let inner_h = cell_h.saturating_sub(gutter * 2).max(8);
        let tile_res = inner_w.max(inner_h).clamp(64, 1024) as u32;

        let default_mat = MaterialDef::default_mat(mat_name);
        let mat_def = engine.state.materials.get(mat_name).unwrap_or(&default_mat);
        let td = eval_mat_maps(mat_def, tile_res);
        if td.has_alpha {
            any_alpha = true;
        }
        let edge_rgb = mat_def.edge_color.as_deref().map(hex_to_rgb_f32);
        let edge_amt = mat_def.edge_amount.clamp(0.0, 1.0);
        let cav_rgb = mat_def.cavity_color.as_deref().map(hex_to_rgb_f32);
        let cav_amt = mat_def.cavity_amount.clamp(0.0, 1.0);
        let top_rgb = mat_def.top_color.as_deref().map(hex_to_rgb_f32);
        let top_amt = mat_def.top_amount.clamp(0.0, 1.2);
        let eff_world_uv = if mat_def.uv_world_scale > 1e-4 {
            mat_def.uv_world_scale
        } else if !td.has_alpha && uv_world_scale_override > 1e-4 {
            uv_world_scale_override
        } else {
            0.0
        };

        let Some(group_meshes) = mat_groups.get(mat_name) else { continue };
        let all_uvs_01 = group_meshes.iter().all(|g| {
            g.mesh.uvs.iter().all(|uv| uv[0] >= -0.005 && uv[0] <= 1.005 && uv[1] >= -0.005 && uv[1] <= 1.005)
        });
        let is_single_alpha_card = td.has_alpha
            && group_meshes.len() == 1
            && all_uvs_01
            && !has_nonwhite_vcolors(&group_meshes[0].mesh);

        // Pre-fill tile background with material texture (clean backdrop + exact 1:1 alpha card case)
        for ty in 0..inner_h {
            let vf = (ty as f32 + 0.5) / inner_h as f32;
            let ay = iy0 + ty;
            for tx in 0..inner_w {
                let uf = (tx as f32 + 0.5) / inner_w as f32;
                let ax = ix0 + tx;
                let dst = (ay * sz + ax) * 4;
                let c = sample_rgba(&td.albedo, td.w, td.h, uf, vf, td.nearest);
                let n = sample_rgba(&td.normal, td.w, td.h, uf, vf, td.nearest);
                let rv = sample_r8(&td.roughness, td.w, td.h, uf, vf, td.nearest).round().clamp(0.0, 255.0) as u8;
                atlas_col[dst] = c[0].round().clamp(0.0, 255.0) as u8;
                atlas_col[dst + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                atlas_col[dst + 2] = c[2].round().clamp(0.0, 255.0) as u8;
                atlas_col[dst + 3] = c[3].round().clamp(0.0, 255.0) as u8;
                atlas_nrm[dst] = n[0].round().clamp(0.0, 255.0) as u8;
                atlas_nrm[dst + 1] = n[1].round().clamp(0.0, 255.0) as u8;
                atlas_nrm[dst + 2] = n[2].round().clamp(0.0, 255.0) as u8;
                atlas_nrm[dst + 3] = 255;
                atlas_rgh[dst] = rv; atlas_rgh[dst + 1] = rv; atlas_rgh[dst + 2] = rv; atlas_rgh[dst + 3] = 255;
                let mv = td.metallic_map.as_deref()
                    .map(|mb| sample_r8(mb, td.w, td.h, uf, vf, td.nearest).round().clamp(0.0, 255.0) as u8)
                    .unwrap_or(td.metallic);
                atlas_met[dst] = mv; atlas_met[dst + 1] = mv; atlas_met[dst + 2] = mv; atlas_met[dst + 3] = 255;
            }
        }

        let u0 = (ix0 as f32 + pad_px) * inv_sz;
        let v0 = (iy0 as f32 + pad_px) * inv_sz;
        let du = ((inner_w as f32 - pad_px * 2.0).max(1.0)) * inv_sz;
        let dv = ((inner_h as f32 - pad_px * 2.0).max(1.0)) * inv_sz;

        let mut group_tris = 0usize;

        if !is_single_alpha_card {
            let mut merged = Mesh::new();
            let mut attr_map: HashMap<[u32; 6], (f32, f32, [f32; 2])> = HashMap::new();
            for g in group_meshes.iter() {
                let m = &g.mesh;
                let vbase = merged.positions.len() as u32;
                let has_vc = m.colors.len() == m.positions.len();
                for i in 0..m.positions.len() {
                    let pos = m.positions[i];
                    let nrm = m.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let uv = m.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    let suv = [uv[0] * g.uv_rep[0], uv[1] * g.uv_rep[1]];
                    merged.positions.push(pos);
                    merged.normals.push(nrm);
                    merged.uvs.push(uv);
                    merged.colors.push(if has_vc { m.colors[i] } else { [1.0, 1.0, 1.0, 1.0] });
                    attr_map.entry(vert_attr_key(pos, nrm)).or_insert((
                        g.ao.get(i).copied().unwrap_or(1.0),
                        g.curv.get(i).copied().unwrap_or(0.0),
                        suv,
                    ));
                }
                for &idx in &m.indices {
                    merged.indices.push(vbase + idx);
                }
            }

            let mut packed = merged;
            let needs_repack = !td.has_alpha
                || group_meshes.len() > 1
                || !all_uvs_01;
            if needs_repack {
                smart_uv_unwrap(&mut packed, 66.0, 0.015);
            }

            let mut covered = vec![false; inner_w * inner_h];
            let wf = (inner_w as f32 - pad_px * 2.0).max(1.0);
            let hf = (inner_h as f32 - pad_px * 2.0).max(1.0);
            let avg_rep = group_meshes.first().map(|g| g.uv_rep).unwrap_or([1.0, 1.0]);

            for tri in packed.indices.chunks_exact(3) {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                let (pu0, pv0) = (pad_px + packed.uvs[i0][0].clamp(0.0, 1.0) * wf, pad_px + packed.uvs[i0][1].clamp(0.0, 1.0) * hf);
                let (pu1, pv1) = (pad_px + packed.uvs[i1][0].clamp(0.0, 1.0) * wf, pad_px + packed.uvs[i1][1].clamp(0.0, 1.0) * hf);
                let (pu2, pv2) = (pad_px + packed.uvs[i2][0].clamp(0.0, 1.0) * wf, pad_px + packed.uvs[i2][1].clamp(0.0, 1.0) * hf);
                let denom = (pv1 - pv2) * (pu0 - pu2) + (pu2 - pu1) * (pv0 - pv2);
                if denom.abs() < 1e-5 { continue; }
                let inv_d = 1.0 / denom;
                let x0 = pu0.min(pu1).min(pu2).floor().max(0.0) as usize;
                let x1 = pu0.max(pu1).max(pu2).ceil().min((inner_w - 1) as f32) as usize;
                let y0 = pv0.min(pv1).min(pv2).floor().max(0.0) as usize;
                let y1 = pv0.max(pv1).max(pv2).ceil().min((inner_h - 1) as f32) as usize;

                let p0 = packed.positions[i0]; let p1 = packed.positions[i1]; let p2 = packed.positions[i2];
                let n0 = packed.normals.get(i0).copied().unwrap_or([0.0, 1.0, 0.0]);
                let n1 = packed.normals.get(i1).copied().unwrap_or([0.0, 1.0, 0.0]);
                let n2 = packed.normals.get(i2).copied().unwrap_or([0.0, 1.0, 0.0]);
                let fnrm = (Vec3::from_arr(p1) - Vec3::from_arr(p0)).cross(Vec3::from_arr(p2) - Vec3::from_arr(p0));

                let a0 = attr_map.get(&vert_attr_key(p0, n0)).copied().unwrap_or((1.0, 0.0, [packed.uvs[i0][0] * avg_rep[0], packed.uvs[i0][1] * avg_rep[1]]));
                let a1 = attr_map.get(&vert_attr_key(p1, n1)).copied().unwrap_or((1.0, 0.0, [packed.uvs[i1][0] * avg_rep[0], packed.uvs[i1][1] * avg_rep[1]]));
                let a2 = attr_map.get(&vert_attr_key(p2, n2)).copied().unwrap_or((1.0, 0.0, [packed.uvs[i2][0] * avg_rep[0], packed.uvs[i2][1] * avg_rep[1]]));

                let (su0, sv0, su1, sv1, su2, sv2) = if eff_world_uv > 1e-4 {
                    let w0 = project_world_box_uv(Vec3::from_arr(p0), fnrm, eff_world_uv);
                    let w1 = project_world_box_uv(Vec3::from_arr(p1), fnrm, eff_world_uv);
                    let w2 = project_world_box_uv(Vec3::from_arr(p2), fnrm, eff_world_uv);
                    (w0[0], w0[1], w1[0], w1[1], w2[0], w2[1])
                } else {
                    (a0.2[0], a0.2[1], a1.2[0], a1.2[1], a2.2[0], a2.2[1])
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
                        if w0 >= -0.025 && w1 >= -0.025 && w2 >= -0.025 {
                            let su = w0 * su0 + w1 * su1 + w2 * su2;
                            let sv = w0 * sv0 + w1 * sv1 + w2 * sv2;
                            let tc = sample_rgba(&td.albedo, td.w, td.h, su, sv, td.nearest);
                            let tn = sample_rgba(&td.normal, td.w, td.h, su, sv, td.nearest);
                            let mut tr = sample_r8(&td.roughness, td.w, td.h, su, sv, td.nearest);

                            let vr = (w0 * c0[0] + w1 * c1[0] + w2 * c2[0]).clamp(0.0, 1.0);
                            let vg = (w0 * c0[1] + w1 * c1[1] + w2 * c2[1]).clamp(0.0, 1.0);
                            let vb = (w0 * c0[2] + w1 * c1[2] + w2 * c2[2]).clamp(0.0, 1.0);
                            let va = (w0 * c0[3] + w1 * c1[3] + w2 * c2[3]).clamp(0.0, 1.0);

                            let ao = (w0 * a0.0 + w1 * a1.0 + w2 * a2.0).clamp(0.20, 1.0);
                            let curv = (w0 * a0.1 + w1 * a1.1 + w2 * a2.1).clamp(-1.0, 1.0);
                            let ny = (w0 * n0[1] + w1 * n1[1] + w2 * n2[1]).clamp(-1.0, 1.0);

                            // Base * vcolor * physical AO shading
                            let ao_mul = if bake_ao { 0.50 + 0.50 * ao } else { 1.0 };
                            let mut r = tc[0] * vr * ao_mul;
                            let mut g = tc[1] * vg * ao_mul;
                            let mut b = tc[2] * vb * ao_mul;
                            if bake_ao {
                                tr = (tr + (1.0 - ao) * 40.0).clamp(10.0, 255.0);
                            }

                            // Convex edge-wear highlight
                            if let Some(ec) = edge_rgb {
                                let ew = ((curv - 0.04).max(0.0) * edge_amt * 1.45).clamp(0.0, 0.85);
                                if ew > 0.005 {
                                    r = r * (1.0 - ew) + ec[0] * 255.0 * ew;
                                    g = g * (1.0 - ew) + ec[1] * 255.0 * ew;
                                    b = b * (1.0 - ew) + ec[2] * 255.0 * ew;
                                    tr = (tr * (1.0 - ew * 0.35)).clamp(10.0, 255.0);
                                }
                            } else if curv > 0.12 {
                                let lift = ((curv - 0.12) * 0.10).clamp(0.0, 0.08);
                                r = (r + 255.0 * lift).min(255.0);
                                g = (g + 255.0 * lift).min(255.0);
                                b = (b + 255.0 * lift).min(255.0);
                            }

                            // Concave cavity / crevice grime
                            let cav_sig = ((-curv).max(0.0) * 0.85 + (1.0 - ao) * 0.75).clamp(0.0, 1.0);
                            if let Some(cc) = cav_rgb {
                                let cw = (cav_sig * cav_amt * 1.25).clamp(0.0, 0.88);
                                if cw > 0.005 {
                                    r = r * (1.0 - cw) + cc[0] * 255.0 * cw;
                                    g = g * (1.0 - cw) + cc[1] * 255.0 * cw;
                                    b = b * (1.0 - cw) + cc[2] * 255.0 * cw;
                                    tr = (tr + (255.0 - tr) * cw * 0.45).clamp(10.0, 255.0);
                                }
                            }

                            // Top-facing weathering / dust / moss layer
                            if let Some(tc_top) = top_rgb {
                                let tw = (((ny - 0.50) * 2.0).clamp(0.0, 1.0) * top_amt).clamp(0.0, 0.90);
                                if tw > 0.005 {
                                    r = r * (1.0 - tw) + tc_top[0] * 255.0 * tw;
                                    g = g * (1.0 - tw) + tc_top[1] * 255.0 * tw;
                                    b = b * (1.0 - tw) + tc_top[2] * 255.0 * tw;
                                }
                            }

                            let dst = ((iy0 + y) * sz + (ix0 + x)) * 4;
                            atlas_col[dst] = r.round().clamp(0.0, 255.0) as u8;
                            atlas_col[dst + 1] = g.round().clamp(0.0, 255.0) as u8;
                            atlas_col[dst + 2] = b.round().clamp(0.0, 255.0) as u8;
                            atlas_col[dst + 3] = (tc[3] * va).round().clamp(0.0, 255.0) as u8;
                            atlas_nrm[dst] = tn[0].round().clamp(0.0, 255.0) as u8;
                            atlas_nrm[dst + 1] = tn[1].round().clamp(0.0, 255.0) as u8;
                            atlas_nrm[dst + 2] = tn[2].round().clamp(0.0, 255.0) as u8;
                            atlas_nrm[dst + 3] = 255;
                            let tr_u8 = tr.round().clamp(0.0, 255.0) as u8;
                            atlas_rgh[dst] = tr_u8; atlas_rgh[dst + 1] = tr_u8; atlas_rgh[dst + 2] = tr_u8; atlas_rgh[dst + 3] = 255;
                            let tm_u8 = td.metallic_map.as_deref()
                                .map(|mb| sample_r8(mb, td.w, td.h, su, sv, td.nearest).round().clamp(0.0, 255.0) as u8)
                                .unwrap_or(td.metallic);
                            atlas_met[dst] = tm_u8; atlas_met[dst + 1] = tm_u8; atlas_met[dst + 2] = tm_u8; atlas_met[dst + 3] = 255;
                            covered[y * inner_w + x] = true;
                        }
                    }
                }
            }

            // 5-pass inner seam dilation so mipmaps never bleed background/gutter into UV island borders
            for _ in 0..5 {
                let prev_cov = covered.clone();
                let mut writes: Vec<(usize, usize, [u8; 4], [u8; 4], u8)> = Vec::new();
                for y in 0..inner_h {
                    for x in 0..inner_w {
                        if prev_cov[y * inner_w + x] { continue; }
                        let (mut cr, mut cg, mut cb, mut ca) = (0u32, 0u32, 0u32, 0u32);
                        let (mut nr, mut ng, mut nb, mut rr, mut cnt) = (0u32, 0u32, 0u32, 0u32, 0u32);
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

            // Append `packed` into `out_mesh` with UVs strictly clamped inside anti-bleed tile bounds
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
            // Single-object [0,1]^2 alpha card direct remap (preserves razor-sharp 1:1 leaf/blossom cutout!)
            for g in group_meshes.iter() {
                let m = &g.mesh;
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

    crate::textures::pbr_ops::renormalize_normal_rgba(&mut atlas_nrm);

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
