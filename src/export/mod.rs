pub mod fbx;
mod glb;
mod glb_aux;
#[cfg(any(feature = "web-ui", test))]
mod viewport;

pub use fbx::{export_fbx, export_fbx_binary, FbxExportOptions};
pub use glb::export_glb_ex;
#[cfg(any(feature = "web-ui", test))]
pub use viewport::pack_viewport_binary;

use serde_json::{json, Value};
use std::fmt::Write as FmtWrite;

use crate::math::{Mat4, Vec3};
use crate::scene::SceneEngine;

#[derive(Clone, Debug)]
pub struct GlbExportOptions {
    pub target_engine: String, // "generic" | "godot" | "unreal" | "roblox"
    pub lod_ratio: f32,        // 1.0 = full LOD0, 0.5 = LOD1, 0.25 = LOD2
    pub max_tris: usize,       // 0 = unlimited; e.g. 18000 for Roblox Studio
    pub embed_textures: bool,  // false on LOD1/LOD2 packs to avoid duplicating PNGs
}

impl Default for GlbExportOptions {
    fn default() -> Self {
        Self {
            target_engine: "generic".into(),
            lod_ratio: 1.0,
            max_tris: 0,
            embed_textures: true,
        }
    }
}

pub fn export_obj(engine: &SceneEngine) -> String {
    let built = engine.build_all_meshes();
    let est_verts: usize = built.iter().map(|(_, m, _)| m.positions.len()).sum();
    let est_tris: usize = built.iter().map(|(_, m, _)| m.indices.len() / 3).sum();
    let mut out = String::with_capacity(64 + est_verts * 72 + est_tris * 32);
    out.push_str("# Exported by MeshForge (Rust)\n");
    let mut v_off = 1usize;

    for (obj, mesh_arc, wm) in built {
        if obj.is_ref || obj.is_local_helper() { continue; }
        let fixed_opt = if crate::mesh::is_mostly_closed(&mesh_arc) && crate::mesh::signed_volume(&mesh_arc) < -1e-6 {
            let mut c = (*mesh_arc).clone();
            crate::mesh::ensure_outward_winding(&mut c);
            Some(c)
        } else { None };
        let mesh_ref = fixed_opt.as_ref().unwrap_or(&*mesh_arc);
        let nm = wm.normal_matrix();
        let _ = writeln!(out, "\no {}\nusemtl {}", obj.id, obj.material);
        for &p in &mesh_ref.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            let _ = writeln!(out, "v {:.5} {:.5} {:.5}", wp.x, wp.y, wp.z);
        }
        for uv in &mesh_ref.uvs {
            let _ = writeln!(out, "vt {:.5} {:.5}", uv[0], uv[1]);
        }
        for &n in &mesh_ref.normals {
            let wn = Mat4::transform_normal_with(&nm, Vec3::from_arr(n));
            let _ = writeln!(out, "vn {:.5} {:.5} {:.5}", wn.x, wn.y, wn.z);
        }
        if obj.face_mats.is_empty() {
            for tri in mesh_ref.indices.chunks_exact(3) {
                let a = tri[0] as usize + v_off;
                let b = tri[1] as usize + v_off;
                let c = tri[2] as usize + v_off;
                let _ = writeln!(out, "f {0}/{0}/{0} {1}/{1}/{1} {2}/{2}/{2}", a, b, c);
            }
        } else {
            let n_tri = mesh_ref.indices.len() / 3;
            let mut tri_mats: Vec<&str> = vec![obj.material.as_str(); n_tri];
            for (sel, mid) in &obj.face_mats {
                for ti in crate::mesh::select_triangles(mesh_ref, sel) {
                    if ti < n_tri { tri_mats[ti] = mid.as_str(); }
                }
            }
            let mut cur_mat = obj.material.as_str();
            for (ti, tri) in mesh_ref.indices.chunks_exact(3).enumerate() {
                if tri_mats[ti] != cur_mat {
                    cur_mat = tri_mats[ti];
                    let _ = writeln!(out, "usemtl {}", cur_mat);
                }
                let a = tri[0] as usize + v_off;
                let b = tri[1] as usize + v_off;
                let c = tri[2] as usize + v_off;
                let _ = writeln!(out, "f {0}/{0}/{0} {1}/{1}/{1} {2}/{2}/{2}", a, b, c);
            }
        }
        v_off += mesh_ref.positions.len();
    }
    out
}

pub fn export_stl(engine: &SceneEngine) -> Vec<u8> {
    let built = engine.build_all_meshes();
    let total_tris: usize = built
        .iter()
        .filter(|(o, _, _)| !o.is_ref && !o.is_local_helper())
        .map(|(_, m, _)| m.indices.len() / 3)
        .sum();

    let mut out = Vec::with_capacity(84 + total_tris * 50);
    let mut header = [0u8; 80];
    let tag = b"MeshForge Binary STL";
    header[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(total_tris as u32).to_le_bytes());

    for (obj, mesh_arc, wm) in built {
        if obj.is_ref || obj.is_local_helper() { continue; }
        let flip = crate::mesh::is_mostly_closed(&mesh_arc) && crate::mesh::signed_volume(&mesh_arc) < -1e-6;
        for t in mesh_arc.indices.chunks_exact(3) {
            let (i1, i2) = if flip { (t[2] as usize, t[1] as usize) } else { (t[1] as usize, t[2] as usize) };
            let p0 = wm.transform_point(Vec3::from_arr(mesh_arc.positions[t[0] as usize]));
            let p1 = wm.transform_point(Vec3::from_arr(mesh_arc.positions[i1]));
            let p2 = wm.transform_point(Vec3::from_arr(mesh_arc.positions[i2]));
            let n = (p1 - p0).cross(p2 - p0).norm();
            for v in [n, p0, p1, p2] {
                out.extend_from_slice(&v.x.to_le_bytes());
                out.extend_from_slice(&v.y.to_le_bytes());
                out.extend_from_slice(&v.z.to_le_bytes());
            }
            out.extend_from_slice(&0u16.to_le_bytes());
        }
    }
    out
}

pub(super) fn pad4(buf: &mut Vec<u8>, byte: u8) {
    while buf.len() % 4 != 0 {
        buf.push(byte);
    }
}

pub(super) fn push_f32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[f32],
    acc_type: &str,
    count: usize,
    min_max: Option<(Vec<f32>, Vec<f32>)>,
) -> usize {
    pad4(bin, 0);
    let off = bin.len();
    for &f in data {
        bin.extend_from_slice(&f.to_le_bytes());
    }
    let bv = buffer_views.len();
    buffer_views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": bin.len() - off }));
    let acc = accessors.len();
    let mut obj = json!({ "bufferView": bv, "componentType": 5126, "count": count, "type": acc_type });
    if let Some((mn, mx)) = min_max {
        obj["min"] = json!(mn);
        obj["max"] = json!(mx);
    }
    accessors.push(obj);
    acc
}

// Genuine glTF 2.0 Binary (.glb) exporter with:
// - Mesh Instancing + PBR Textures + Embedded VFX Emissive/Alpha Textures
// - Full Skeleton Hierarchy (`skins`, `JOINTS_0`, `WEIGHTS_0`, `inverseBindMatrices`)
// - Keyframe `animations` (object TRS + bone quaternion rotations & translations)
pub fn export_glb(engine: &SceneEngine) -> Vec<u8> {
    export_glb_ex(engine, &GlbExportOptions::default())
}

/// Export entire scene (or active VoxelGrid) to MagicaVoxel `.vox` binary format!
pub fn export_vox(engine: &SceneEngine, cell_size: f32) -> Vec<u8> {
    if engine.voxel_grids.len() == 1 && engine.state.objects.len() <= 8 {
        if let Some(g) = engine.voxel_grids.values().next() {
            if !g.cells.is_empty() {
                return crate::mesh::export_vox_bytes(&g.cells);
            }
        }
    }
    let built = engine.build_all_meshes();
    let mut sources = Vec::with_capacity(built.len());
    for (o, m_arc, wm) in built {
        if o.is_ref || m_arc.positions.is_empty() { continue; }
        let mut m = (*m_arc).clone();
        m.transform(wm);
        let md = engine.state.materials.get(&o.material);
        let is_em = md.map(|x| x.emissive_intensity >= 0.8 && x.emissive != "#000000").unwrap_or(false);
        let rgb = crate::textures::hex_to_rgb_f32(md.map(|x| x.color.as_str()).unwrap_or("#ffffff"));
        sources.push((m, rgb, md.map(|x| x.roughness).unwrap_or(0.5), md.map(|x| x.metallic).unwrap_or(0.1), is_em));
    }
    let mut opts = crate::mesh::VoxelMergeOpts {
        cell_size: cell_size.clamp(0.02, 0.5),
        solid_fill: false,
        max_cells: 60_000,
        ..Default::default()
    };
    let cells = crate::mesh::vox_rasterize_cells(&sources, &mut opts);
    crate::mesh::export_vox_bytes(&cells)
}

// Genuine glTF 2.0 Binary (.glb) exporter with:
// - Mesh Instancing + PBR/VFX Textures + Auto-LOD / Roblox 20k-tri Budget Guard
// - Full Skeleton Hierarchy (`skins`, `JOINTS_0`, `WEIGHTS_0`, `inverseBindMatrices`)
// - Morph Targets / Blendshapes (`targets`, `weights`, `extras.targetNames`)
// - Engine-Specific Colliders (Godot `-col`/`-convcol`/`-colonly`/`-navmesh`, UE5 `UBX_`/`UCX_`/`USP_`)
