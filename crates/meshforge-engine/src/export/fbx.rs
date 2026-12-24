// Clean-Room MIT Binary FBX 7.4 Exporter (Autodesk FBX SDK / Roblox Open Cloud Assets API v1 / Blender / UE5 / Unity)
// Exact 16-byte aligned FBX 7.4 binary footer, parent-child Model hierarchy, Vertex Colors, Skeleton + Skin/Cluster + BindPose,
// BlendShapes/Morph Targets, and AnimationStack/Layer/CurveNode/Curve keyframe animation.

#[path = "fbx_anim.rs"]
mod fbx_anim;

use std::collections::{HashMap, HashSet};
use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::math::{mat4_to_quat_trans, quat_to_euler_deg, Mat4, Vec3};
use crate::rig::mat4_extract_scale;
use crate::scene::SceneEngine;
use crate::textures::hex_to_rgb_f32;
use fbx_anim::{
    build_fbx_animations, build_fbx_bind_pose, build_fbx_blendshapes, build_fbx_skin_deformer,
    FbxExtraCounts, FBX_KTIME_PER_SEC,
};

const FBX_MAGIC: &[u8; 23] = b"Kaydara FBX Binary  \x00\x1a\x00";
const FBX_VERSION: u32 = 7400;
const FBX_CREATION_TIME: &str = "1970-01-01 10:00:00:000";
const FBX_FILE_ID: [u8; 16] = [
    0x28, 0xb3, 0x2a, 0xeb, 0xb6, 0x24, 0xcc, 0xc2,
    0xbf, 0xc8, 0xb0, 0x2a, 0xa9, 0x2b, 0xfc, 0xf1,
];
const FBX_FOOTER_ID: [u8; 16] = [
    0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66,
    0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e,
];
const FBX_FOOTER_MAGIC: [u8; 16] = [
    0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e,
    0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29, 0x0b,
];

#[derive(Clone, Debug)]
pub struct FbxExportOptions {
    /// Merge all visible non-reference meshes into 1 unified MeshPart (ideal for single-material or atlas-baked Roblox Open Cloud v1)
    pub merge_meshes: bool,
    /// Group and merge visible non-reference meshes by material into 1 sub-mesh per material (`{model}_{material}`),
    /// preserving multi-material SurfaceAppearance PBR in Roblox Studio / Open Cloud without part bloat.
    pub merge_by_material: bool,
    /// Convert MeshForge (+Z front, +Y up) -> Roblox (-Z front, +Y up) via 180-deg Y rotation (det=+1)
    pub roblox_axes: bool,
    /// Unified model name when `merge_meshes = true` or prefix when `merge_by_material = true`
    pub model_name: String,
    /// Include rig skeleton LimbNodes (disable when exporting static prop/accessory to Roblox)
    pub include_rigs: bool,
    /// Optional default world-space box UV projection scale (tiles per scene unit; 0 = use mesh/material UVs).
    /// Useful with `merge_by_material=true` + seamless `tex=img:...` textures so walls/roofs tile at real world scale.
    pub uv_world_scale: f32,
}

impl Default for FbxExportOptions {
    fn default() -> Self {
        Self {
            merge_meshes: false,
            merge_by_material: false,
            roblox_axes: true,
            model_name: "MeshForgeModel".into(),
            include_rigs: true,
            uv_world_scale: 0.0,
        }
    }
}

/// Project right-handed, non-mirrored world-space box UVs (top-down PNG V convention)
/// from vertex position and triangle face normal so all 6 faces have +1 tangent handedness.
#[inline]
pub fn project_world_box_uv(wp: Vec3, fnrm: Vec3, scale: f32) -> [f32; 2] {
    let ax = fnrm.x.abs();
    let ay = fnrm.y.abs();
    let az = fnrm.z.abs();
    if ay >= ax && ay >= az {
        // Top (+Y): +X right, +Z down (v_fbx = 1 - z = -Z up -> T x B = +X x -Z = +Y)
        // Bottom (-Y): +X right, -Z down (T x B = +X x +Z = -Y)
        let v = if fnrm.y >= 0.0 { wp.z * scale } else { -wp.z * scale };
        [wp.x * scale, v]
    } else if ax >= az {
        // +X face: looking at +X from outside, right is -Z, up is +Y (v_png = -Y)
        // -X face: looking at -X from outside, right is +Z, up is +Y (v_png = -Y)
        let u = if fnrm.x >= 0.0 { -wp.z * scale } else { wp.z * scale };
        [u, -wp.y * scale]
    } else {
        // +Z face: right is +X, up is +Y; -Z face: right is -X, up is +Y
        let u = if fnrm.z >= 0.0 { wp.x * scale } else { -wp.x * scale };
        [u, -wp.y * scale]
    }
}

fn fbx_mat_is_alpha_foliage(engine: &SceneEngine, mat_name: &str) -> bool {
    engine.state.materials.get(mat_name).map(|m| {
        m.opacity < 0.99
            || m.blend == "alpha"
            || m.alpha_cut[0] > 0.0
            || m.texture.as_ref().map(|t| {
                t.kind.contains("leaf") || t.kind.contains("foliage_card") || t.kind.contains("blossom") || t.kind.contains("pine")
            }).unwrap_or(false)
    }).unwrap_or(false)
}

fn fbx_mat_uv_params(engine: &SceneEngine, mat_name: &str, opts: &FbxExportOptions) -> (f32, [f32; 2]) {
    let mat = engine.state.materials.get(mat_name);
    let mat_world = mat.map(|m| m.uv_world_scale).unwrap_or(0.0);
    let needs_geo = mat.and_then(|md| md.texture.as_ref()).map(crate::textures::texture_needs_mesh_geo).unwrap_or(false);
    let is_alpha_card = fbx_mat_is_alpha_foliage(engine, mat_name);
    let eff_world = if mat_world > 1e-4 {
        mat_world
    } else if !is_alpha_card && !needs_geo && mat_name != "atlas" && opts.uv_world_scale > 1e-4 {
        opts.uv_world_scale
    } else if !is_alpha_card && !needs_geo && mat_name != "atlas" && mat.map(|m| m.triplanar).unwrap_or(false) {
        // Auto world-space tile density for triplanar materials when exporting non-baked tiling meshes
        let uv_avg = mat.map(|m| (m.uv_scale[0].abs() + m.uv_scale[1].abs()) * 0.5).unwrap_or(1.0);
        (uv_avg * 0.5).max(0.125)
    } else {
        0.0
    };
    let uv_scale = mat
        .filter(|md| !md.triplanar && !needs_geo)
        .map(|md| md.uv_scale)
        .unwrap_or([1.0, 1.0]);
    (eff_world, uv_scale)
}

enum FbxProp {
    Bool(u8),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Raw(Vec<u8>),
    ArrF32(Vec<f32>),
    ArrF64(Vec<f64>),
    ArrI32(Vec<i32>),
    ArrI64(Vec<i64>),
}

struct FbxNode {
    name: String,
    props: Vec<FbxProp>,
    children: Vec<FbxNode>,
    force_block: bool,
}

impl FbxNode {
    fn new(name: &str) -> Self {
        Self { name: name.into(), props: Vec::new(), children: Vec::new(), force_block: false }
    }
    fn block(name: &str) -> Self {
        Self { name: name.into(), props: Vec::new(), children: Vec::new(), force_block: true }
    }
    fn with_props(name: &str, props: Vec<FbxProp>) -> Self {
        Self { name: name.into(), props, children: Vec::new(), force_block: false }
    }
    fn push(&mut self, child: FbxNode) {
        self.children.push(child);
    }
    fn conn_oo(child_id: i64, parent_id: i64) -> Self {
        Self::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(child_id), FbxProp::I64(parent_id)])
    }
    fn conn_op(child_id: i64, parent_id: i64, prop: &str) -> Self {
        Self::with_props("C", vec![
            FbxProp::Str("OP".into()), FbxProp::I64(child_id), FbxProp::I64(parent_id), FbxProp::Str(prop.into()),
        ])
    }
    fn p_int(name: &str, val: i32) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("int".into()),
            FbxProp::Str("Integer".into()), FbxProp::Str(String::new()), FbxProp::I32(val),
        ])
    }
    fn p_enum(name: &str, val: i32) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("enum".into()),
            FbxProp::Str(String::new()), FbxProp::Str(String::new()), FbxProp::I32(val),
        ])
    }
    fn p_ktime(name: &str, val: i64) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("KTime".into()),
            FbxProp::Str("Time".into()), FbxProp::Str(String::new()), FbxProp::I64(val),
        ])
    }
    fn p_kstr(name: &str, subtype: &str, val: &str) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("KString".into()),
            FbxProp::Str(subtype.into()), FbxProp::Str(String::new()), FbxProp::Str(val.into()),
        ])
    }
    fn p_double(name: &str, val: f64) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("double".into()),
            FbxProp::Str("Number".into()), FbxProp::Str(String::new()), FbxProp::F64(val),
        ])
    }
    fn p_num_a(name: &str, val: f64) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("Number".into()),
            FbxProp::Str(String::new()), FbxProp::Str("A".into()), FbxProp::F64(val),
        ])
    }
    fn p_color(name: &str, r: f64, g: f64, b: f64) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("Color".into()),
            FbxProp::Str(String::new()), FbxProp::Str("A".into()),
            FbxProp::F64(r), FbxProp::F64(g), FbxProp::F64(b),
        ])
    }
    fn p_color_rgb(name: &str, r: f64, g: f64, b: f64) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str("ColorRGB".into()),
            FbxProp::Str("Color".into()), FbxProp::Str(String::new()),
            FbxProp::F64(r), FbxProp::F64(g), FbxProp::F64(b),
        ])
    }
    fn p_lcl(name: &str, x: f64, y: f64, z: f64) -> Self {
        Self::with_props("P", vec![
            FbxProp::Str(name.into()), FbxProp::Str(name.into()),
            FbxProp::Str(String::new()), FbxProp::Str("A".into()),
            FbxProp::F64(x), FbxProp::F64(y), FbxProp::F64(z),
        ])
    }

    fn write_to(&self, buf: &mut Vec<u8>) {
        let start = buf.len();
        buf.extend_from_slice(&[0u8; 12]);
        let nb = self.name.as_bytes();
        let nlen = nb.len().min(255);
        buf.push(nlen as u8);
        buf.extend_from_slice(&nb[..nlen]);

        let props_start = buf.len();
        for p in &self.props {
            write_prop(buf, p);
        }
        let prop_list_len = (buf.len() - props_start) as u32;

        if !self.children.is_empty() || self.force_block {
            for ch in &self.children {
                ch.write_to(buf);
            }
            buf.extend_from_slice(&[0u8; 13]);
        }

        let end_offset = buf.len() as u32;
        buf[start..start + 4].copy_from_slice(&end_offset.to_le_bytes());
        buf[start + 4..start + 8].copy_from_slice(&(self.props.len() as u32).to_le_bytes());
        buf[start + 8..start + 12].copy_from_slice(&prop_list_len.to_le_bytes());
    }
}

fn write_array_bytes(buf: &mut Vec<u8>, tag: u8, count: usize, raw: &[u8]) {
    buf.push(tag);
    buf.extend_from_slice(&(count as u32).to_le_bytes());
    if raw.len() > 128 {
        let mut enc = ZlibEncoder::new(Vec::with_capacity(raw.len() / 2), Compression::fast());
        if enc.write_all(raw).is_ok() {
            if let Ok(comp) = enc.finish() {
                if comp.len() < raw.len() {
                    buf.extend_from_slice(&1u32.to_le_bytes());
                    buf.extend_from_slice(&(comp.len() as u32).to_le_bytes());
                    buf.extend_from_slice(&comp);
                    return;
                }
            }
        }
    }
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    buf.extend_from_slice(raw);
}

fn write_prop(buf: &mut Vec<u8>, prop: &FbxProp) {
    match prop {
        FbxProp::Bool(v) => { buf.push(b'C'); buf.push(*v); }
        FbxProp::I32(v) => { buf.push(b'I'); buf.extend_from_slice(&v.to_le_bytes()); }
        FbxProp::I64(v) => { buf.push(b'L'); buf.extend_from_slice(&v.to_le_bytes()); }
        FbxProp::F64(v) => { buf.push(b'D'); buf.extend_from_slice(&v.to_le_bytes()); }
        FbxProp::Str(s) => {
            buf.push(b'S');
            let b = s.as_bytes();
            buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
            buf.extend_from_slice(b);
        }
        FbxProp::Raw(bytes) => {
            buf.push(b'R');
            buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            buf.extend_from_slice(bytes);
        }
        FbxProp::ArrF32(vals) => {
            let mut raw = Vec::with_capacity(vals.len() * 4);
            for v in vals { raw.extend_from_slice(&v.to_le_bytes()); }
            write_array_bytes(buf, b'f', vals.len(), &raw);
        }
        FbxProp::ArrF64(vals) => {
            let mut raw = Vec::with_capacity(vals.len() * 8);
            for v in vals { raw.extend_from_slice(&v.to_le_bytes()); }
            write_array_bytes(buf, b'd', vals.len(), &raw);
        }
        FbxProp::ArrI32(vals) => {
            let mut raw = Vec::with_capacity(vals.len() * 4);
            for v in vals { raw.extend_from_slice(&v.to_le_bytes()); }
            write_array_bytes(buf, b'i', vals.len(), &raw);
        }
        FbxProp::ArrI64(vals) => {
            let mut raw = Vec::with_capacity(vals.len() * 8);
            for v in vals { raw.extend_from_slice(&v.to_le_bytes()); }
            write_array_bytes(buf, b'l', vals.len(), &raw);
        }
    }
}

fn fbx_esc(s: &str) -> String {
    let clean: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if clean.is_empty() { "Mesh".into() } else { clean }
}

fn bin_obj_name(name: &str, class: &str) -> String {
    format!("{}\x00\x01{}", name, class)
}

#[inline]
fn fbx_pos(p: [f32; 3], cm_scale: f64, axis_sign: f64) -> [f64; 3] {
    [p[0] as f64 * cm_scale * axis_sign, p[1] as f64 * cm_scale, p[2] as f64 * cm_scale * axis_sign]
}

#[inline]
fn fbx_rot(rot_deg: [f32; 3], axis_sign: f64) -> [f64; 3] {
    // Conjugating Rz*Ry*Rx by diag(axis_sign, 1, axis_sign) flips X and Z signs while preserving Y
    [rot_deg[0] as f64 * axis_sign, rot_deg[1] as f64, rot_deg[2] as f64 * axis_sign]
}

fn build_edges_from_tris(poly_idx: &[i32]) -> Vec<i32> {
    let mut seen: HashSet<(i32, i32)> = HashSet::with_capacity(poly_idx.len());
    let mut edges: Vec<i32> = Vec::with_capacity(poly_idx.len());
    let mut i = 0usize;
    while i + 2 < poly_idx.len() {
        let v = [poly_idx[i], poly_idx[i + 1], !poly_idx[i + 2]];
        for k in 0..3 {
            let a = v[k];
            let b = v[(k + 1) % 3];
            let key = if a <= b { (a, b) } else { (b, a) };
            if seen.insert(key) {
                edges.push((i + k) as i32);
            }
        }
        i += 3;
    }
    edges
}

#[allow(clippy::too_many_arguments)]
fn build_geometry_node(
    geo_id: i64,
    safe_name: &str,
    verts: Vec<f64>,
    poly_idx: Vec<i32>,
    normals: Vec<f64>,
    uvs: Vec<f64>,
    uv_idx: Vec<i32>,
    colors: Option<(Vec<f64>, Vec<i32>)>,
    mat_indices: Vec<i32>,
    mat_all_same: bool,
) -> FbxNode {
    let edges = build_edges_from_tris(&poly_idx);

    // Compute per-polygon-vertex tangent basis BEFORE moving verts/poly_idx/normals into FbxNode!
    let mut tangents_f64: Vec<f64> = Vec::with_capacity(poly_idx.len() * 4);
    let has_tangents = !uvs.is_empty() && uv_idx.len() == poly_idx.len() && normals.len() == poly_idx.len() * 3;
    if has_tangents {
        for ti in (0..poly_idx.len()).step_by(3) {
            if ti + 2 >= poly_idx.len() { break; }
            let vi0 = poly_idx[ti].max(0) as usize;
            let vi1 = poly_idx[ti + 1].max(0) as usize;
            let vi2 = (!poly_idx[ti + 2]).max(0) as usize;
            let ui0 = uv_idx[ti].max(0) as usize;
            let ui1 = uv_idx[ti + 1].max(0) as usize;
            let ui2 = uv_idx[ti + 2].max(0) as usize;
            if vi0 * 3 + 2 >= verts.len() || vi1 * 3 + 2 >= verts.len() || vi2 * 3 + 2 >= verts.len()
                || ui0 * 2 + 1 >= uvs.len() || ui1 * 2 + 1 >= uvs.len() || ui2 * 2 + 1 >= uvs.len()
            {
                for _ in 0..3 { tangents_f64.extend_from_slice(&[1.0, 0.0, 0.0, 1.0]); }
                continue;
            }
            let e1 = Vec3::new((verts[vi1*3]-verts[vi0*3]) as f32, (verts[vi1*3+1]-verts[vi0*3+1]) as f32, (verts[vi1*3+2]-verts[vi0*3+2]) as f32);
            let e2 = Vec3::new((verts[vi2*3]-verts[vi0*3]) as f32, (verts[vi2*3+1]-verts[vi0*3+1]) as f32, (verts[vi2*3+2]-verts[vi0*3+2]) as f32);
            let du1 = (uvs[ui1*2] - uvs[ui0*2]) as f32;
            let dv1 = (uvs[ui1*2+1] - uvs[ui0*2+1]) as f32;
            let du2 = (uvs[ui2*2] - uvs[ui0*2]) as f32;
            let dv2 = (uvs[ui2*2+1] - uvs[ui0*2+1]) as f32;
            let det = du1 * dv2 - du2 * dv1;
            let (sdir, tdir) = if det.abs() > 1e-10 {
                let id = 1.0 / det;
                (
                    Vec3::new((dv2*e1.x - dv1*e2.x)*id, (dv2*e1.y - dv1*e2.y)*id, (dv2*e1.z - dv1*e2.z)*id),
                    Vec3::new((du1*e2.x - du2*e1.x)*id, (du1*e2.y - du2*e1.y)*id, (du1*e2.z - du2*e1.z)*id),
                )
            } else {
                (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0))
            };
            for k in 0..3 {
                let ni = (ti + k) * 3;
                let nv = Vec3::new(normals[ni] as f32, normals[ni+1] as f32, normals[ni+2] as f32).norm();
                let mut t = sdir - nv * nv.dot(sdir);
                let w = if t.len_sq() < 1e-10 {
                    let fb = if nv.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                    t = fb.cross(nv).norm();
                    1.0
                } else {
                    t = t.norm();
                    if nv.cross(sdir).dot(tdir) < 0.0 { -1.0 } else { 1.0 }
                };
                tangents_f64.extend_from_slice(&[t.x as f64, t.y as f64, t.z as f64, w as f64]);
            }
        }
    }

    let mut geo = FbxNode::with_props("Geometry", vec![
        FbxProp::I64(geo_id),
        FbxProp::Str(bin_obj_name(safe_name, "Geometry")),
        FbxProp::Str("Mesh".into()),
    ]);
    geo.push(FbxNode::block("Properties70"));
    geo.push(FbxNode::with_props("GeometryVersion", vec![FbxProp::I32(124)]));
    geo.push(FbxNode::with_props("Vertices", vec![FbxProp::ArrF64(verts)]));
    geo.push(FbxNode::with_props("PolygonVertexIndex", vec![FbxProp::ArrI32(poly_idx)]));
    if !edges.is_empty() {
        geo.push(FbxNode::with_props("Edges", vec![FbxProp::ArrI32(edges)]));
    }

    let mut le_n = FbxNode::with_props("LayerElementNormal", vec![FbxProp::I32(0)]);
    le_n.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
    le_n.push(FbxNode::with_props("Name", vec![FbxProp::Str(String::new())]));
    le_n.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByPolygonVertex".into())]));
    le_n.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("Direct".into())]));
    le_n.push(FbxNode::with_props("Normals", vec![FbxProp::ArrF64(normals)]));
    geo.push(le_n);

    if has_tangents {
        let mut le_t = FbxNode::with_props("LayerElementTangent", vec![FbxProp::I32(0)]);
        le_t.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
        le_t.push(FbxNode::with_props("Name", vec![FbxProp::Str("UVMap".into())]));
        le_t.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByPolygonVertex".into())]));
        le_t.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("Direct".into())]));
        le_t.push(FbxNode::with_props("Tangents", vec![FbxProp::ArrF64(tangents_f64)]));
        geo.push(le_t);
    }

    let mut le_uv = FbxNode::with_props("LayerElementUV", vec![FbxProp::I32(0)]);
    le_uv.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
    le_uv.push(FbxNode::with_props("Name", vec![FbxProp::Str("UVMap".into())]));
    le_uv.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByPolygonVertex".into())]));
    le_uv.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("IndexToDirect".into())]));
    le_uv.push(FbxNode::with_props("UV", vec![FbxProp::ArrF64(uvs)]));
    le_uv.push(FbxNode::with_props("UVIndex", vec![FbxProp::ArrI32(uv_idx)]));
    geo.push(le_uv);

    let has_colors = colors.is_some();
    if let Some((col_vals, col_idx)) = colors {
        let mut le_col = FbxNode::with_props("LayerElementColor", vec![FbxProp::I32(0)]);
        le_col.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
        le_col.push(FbxNode::with_props("Name", vec![FbxProp::Str("Col".into())]));
        le_col.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByPolygonVertex".into())]));
        le_col.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("IndexToDirect".into())]));
        le_col.push(FbxNode::with_props("Colors", vec![FbxProp::ArrF64(col_vals)]));
        le_col.push(FbxNode::with_props("ColorIndex", vec![FbxProp::ArrI32(col_idx)]));
        geo.push(le_col);
    }

    let mut le_mat = FbxNode::with_props("LayerElementMaterial", vec![FbxProp::I32(0)]);
    le_mat.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
    le_mat.push(FbxNode::with_props("Name", vec![FbxProp::Str(String::new())]));
    le_mat.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str(if mat_all_same { "AllSame" } else { "ByPolygon" }.into())]));
    le_mat.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("IndexToDirect".into())]));
    le_mat.push(FbxNode::with_props("Materials", vec![FbxProp::ArrI32(mat_indices)]));
    geo.push(le_mat);

    let mut layer = FbxNode::with_props("Layer", vec![FbxProp::I32(0)]);
    layer.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    for et in ["LayerElementNormal", "LayerElementUV", "LayerElementMaterial"] {
        let mut le = FbxNode::new("LayerElement");
        le.push(FbxNode::with_props("Type", vec![FbxProp::Str(et.into())]));
        le.push(FbxNode::with_props("TypedIndex", vec![FbxProp::I32(0)]));
        layer.push(le);
    }
    if has_tangents {
        let mut le = FbxNode::new("LayerElement");
        le.push(FbxNode::with_props("Type", vec![FbxProp::Str("LayerElementTangent".into())]));
        le.push(FbxNode::with_props("TypedIndex", vec![FbxProp::I32(0)]));
        layer.push(le);
    }
    if has_colors {
        let mut le = FbxNode::new("LayerElement");
        le.push(FbxNode::with_props("Type", vec![FbxProp::Str("LayerElementColor".into())]));
        le.push(FbxNode::with_props("TypedIndex", vec![FbxProp::I32(0)]));
        layer.push(le);
    }
    geo.push(layer);
    geo
}

fn build_model_node(model_id: i64, safe_name: &str, subclass: &str, t: [f64; 3], r: [f64; 3], s: [f64; 3]) -> FbxNode {
    let mut mdl = FbxNode::with_props("Model", vec![
        FbxProp::I64(model_id),
        FbxProp::Str(bin_obj_name(safe_name, "Model")),
        FbxProp::Str(subclass.into()),
    ]);
    mdl.push(FbxNode::with_props("Version", vec![FbxProp::I32(232)]));
    let mut p70 = FbxNode::block("Properties70");
    p70.push(FbxNode::p_lcl("Lcl Translation", t[0], t[1], t[2]));
    p70.push(FbxNode::p_lcl("Lcl Rotation", r[0], r[1], r[2]));
    p70.push(FbxNode::p_lcl("Lcl Scaling", s[0], s[1], s[2]));
    p70.push(FbxNode::p_int("DefaultAttributeIndex", 0));
    p70.push(FbxNode::p_enum("InheritType", 1));
    mdl.push(p70);
    mdl.push(FbxNode::with_props("MultiLayer", vec![FbxProp::I32(0)]));
    mdl.push(FbxNode::with_props("MultiTake", vec![FbxProp::I32(0)]));
    mdl.push(FbxNode::with_props("Shading", vec![FbxProp::Bool(1)]));
    mdl.push(FbxNode::with_props("Culling", vec![FbxProp::Str("CullingOff".into())]));
    mdl
}

pub fn export_fbx(engine: &SceneEngine) -> Vec<u8> {
    export_fbx_binary(engine, &FbxExportOptions::default())
}

pub fn export_fbx_binary(engine: &SceneEngine, opts: &FbxExportOptions) -> Vec<u8> {
    let built = engine.build_all_meshes();
    let mut next_id = 100_000_000i64;
    let mut alloc_id = || -> i64 {
        let id = next_id;
        next_id += 1;
        id
    };

    let mut objects = FbxNode::block("Objects");
    let mut conns = FbxNode::block("Connections");
    let mut mat_ids: HashMap<String, i64> = HashMap::new();
    let mut mat_count = 0i32;
    let mut geo_count = 0i32;
    let mut model_count = 0i32;
    let mut attr_count = 0i32;
    let mut extra_counts = FbxExtraCounts::default();

    // 1. Materials
    for (mid, mat) in &engine.state.materials {
        let id = alloc_id();
        mat_ids.insert(mid.clone(), id);
        mat_count += 1;
        let [r, g, b] = hex_to_rgb_f32(&mat.color);
        let shin = ((1.0 - mat.roughness.clamp(0.05, 1.0)) * 64.0).max(2.0);
        let mut mn = FbxNode::with_props("Material", vec![
            FbxProp::I64(id),
            FbxProp::Str(bin_obj_name(&fbx_esc(mid), "Material")),
            FbxProp::Str(String::new()),
        ]);
        mn.push(FbxNode::with_props("Version", vec![FbxProp::I32(102)]));
        mn.push(FbxNode::with_props("ShadingModel", vec![FbxProp::Str("phong".into())]));
        mn.push(FbxNode::with_props("MultiLayer", vec![FbxProp::I32(0)]));
        let mut p70 = FbxNode::block("Properties70");
        p70.push(FbxNode::p_color("DiffuseColor", r as f64, g as f64, b as f64));
        p70.push(FbxNode::p_num_a("ShininessExponent", shin as f64));
        p70.push(FbxNode::p_num_a("Opacity", mat.opacity.clamp(0.0, 1.0) as f64));
        mn.push(p70);
        objects.push(mn);
    }

    let axis_sign = if opts.roblox_axes { -1.0f64 } else { 1.0f64 };
    // Roblox Open Cloud / AssetService:CreateMeshPartAsync imports raw FBX vertex coordinates 1:1 as studs
    // when UnitScaleFactor=1.0 (avoiding the ~28x cm-to-studs inflation). Non-Roblox DCC targets stay in cm.
    let cm_scale = if opts.roblox_axes {
        engine.studs_scale() as f64
    } else {
        (engine.studs_scale() as f64 / 3.57) * 100.0
    };
    let xform_pt = |wp: Vec3| -> [f64; 3] {
        [wp.x as f64 * cm_scale * axis_sign, wp.y as f64 * cm_scale, wp.z as f64 * cm_scale * axis_sign]
    };
    let xform_nrm = |wn: Vec3| -> [f64; 3] {
        [wn.x as f64 * axis_sign, wn.y as f64, wn.z as f64 * axis_sign]
    };

    // 2. Skeleton LimbNodes (emitted before meshes so Skin Clusters & rigid bone attachments can reference bone IDs)
    let mut bone_model_ids: HashMap<String, i64> = HashMap::new();
    let mut bone_local_base: HashMap<String, [f32; 3]> = HashMap::new();
    if opts.include_rigs {
        for (rid, rig) in &engine.state.rigs {
            let mut local_ids: HashMap<String, i64> = HashMap::new();
            for b in &rig.bones {
                let bid = alloc_id();
                let attr_id = alloc_id();
                let key = format!("{}:{}", rid, b.name);
                local_ids.insert(b.name.clone(), bid);
                bone_model_ids.insert(key.clone(), bid);
                model_count += 1;
                attr_count += 1;
                let bname = fbx_esc(&b.name);
                let local_pos = if let Some(ref pn) = b.parent {
                    rig.bones.iter().find(|pb| &pb.name == pn)
                        .map(|pb| [b.head[0] - pb.head[0], b.head[1] - pb.head[1], b.head[2] - pb.head[2]])
                        .unwrap_or(b.head)
                } else {
                    b.head
                };
                bone_local_base.insert(key, local_pos);

                let mut na = FbxNode::with_props("NodeAttribute", vec![
                    FbxProp::I64(attr_id),
                    FbxProp::Str(bin_obj_name(&format!("{}_{}", fbx_esc(rid), bname), "NodeAttribute")),
                    FbxProp::Str("LimbNode".into()),
                ]);
                let mut nap = FbxNode::block("Properties70");
                nap.push(FbxNode::p_double("Size", 10.0));
                na.push(nap);
                na.push(FbxNode::with_props("TypeFlags", vec![FbxProp::Str("Skeleton".into())]));
                objects.push(na);

                let bm = build_model_node(
                    bid,
                    &bname,
                    "LimbNode",
                    fbx_pos(
                        [local_pos[0] + b.pos_offset[0], local_pos[1] + b.pos_offset[1], local_pos[2] + b.pos_offset[2]],
                        cm_scale,
                        axis_sign,
                    ),
                    fbx_rot(b.rot, axis_sign),
                    [b.scale[0] as f64, b.scale[1] as f64, b.scale[2] as f64],
                );
                objects.push(bm);
                conns.push(FbxNode::conn_oo(attr_id, bid));
            }
            for b in &rig.bones {
                let bid = local_ids[&b.name];
                let pid = b.parent.as_ref().and_then(|pn| local_ids.get(pn).copied()).unwrap_or(0);
                conns.push(FbxNode::conn_oo(bid, pid));
            }
        }
    }

    // 3. Meshes, Hierarchy, Vertex Colors, Skinning & BlendShapes
    let mut obj_model_ids: HashMap<String, i64> = HashMap::new();
    let mut morph_channel_ids: HashMap<(String, String), i64> = HashMap::new();
    let mut rig_skinned_models: HashMap<String, Vec<i64>> = HashMap::new();

    if opts.merge_by_material {
        let mut mat_order: Vec<String> = Vec::new();
        let mut by_mat: HashMap<String, Vec<usize>> = HashMap::new();
        for (bi, (obj, _, _)) in built.iter().enumerate() {
            if obj.is_ref || obj.id.starts_with("UCX_") { continue; }
            if !by_mat.contains_key(&obj.material) {
                mat_order.push(obj.material.clone());
            }
            by_mat.entry(obj.material.clone()).or_default().push(bi);
        }
        let safe_prefix = fbx_esc(&opts.model_name);
        for mat_name in mat_order {
            let Some(indices_list) = by_mat.get(&mat_name) else { continue };
            let mut verts: Vec<f64> = Vec::new();
            let mut poly_idx: Vec<i32> = Vec::new();
            let mut normals: Vec<f64> = Vec::new();
            let mut uvs: Vec<f64> = Vec::new();
            let mut uv_idx: Vec<i32> = Vec::new();
            let any_colors = indices_list.iter().any(|&bi| {
                let m = &built[bi].1;
                !m.colors.is_empty() && m.colors.len() == m.positions.len()
            });
            let mut colors_f64: Vec<f64> = Vec::new();
            let mut col_idx: Vec<i32> = Vec::new();

            let (eff_world_uv, uv_sc) = fbx_mat_uv_params(engine, &mat_name, opts);
            let preserve_normals = fbx_mat_is_alpha_foliage(engine, &mat_name);
            for &bi in indices_list {
                let (obj, mesh_arc, wm) = &built[bi];
                let wm_det3 = wm.m[0] * (wm.m[5] * wm.m[10] - wm.m[6] * wm.m[9])
                    - wm.m[4] * (wm.m[1] * wm.m[10] - wm.m[2] * wm.m[9])
                    + wm.m[8] * (wm.m[1] * wm.m[6] - wm.m[2] * wm.m[5]);
                let neg_det = wm_det3 < 0.0;
                let mut fixed_mesh = (**mesh_arc).clone();
                if !preserve_normals && !obj.inverted_hull {
                    crate::mesh::recalculate_normals_outside(&mut fixed_mesh);
                }
                let mesh = &fixed_mesh;
                if mesh.positions.is_empty() || mesh.indices.is_empty() { continue; }

                let v_base = (verts.len() / 3) as i32;
                let uv_base = (uvs.len() / 2) as i32;
                let nm = wm.normal_matrix();
                let nrm_sign = if neg_det { -1.0f32 } else { 1.0f32 };
                let mut world_pts: Vec<Vec3> = Vec::with_capacity(mesh.positions.len());
                for &p in &mesh.positions {
                    let wp = wm.transform_point(Vec3::from_arr(p));
                    world_pts.push(wp);
                    verts.extend_from_slice(&xform_pt(wp));
                }
                if eff_world_uv <= 1e-4 {
                    if !mesh.uvs.is_empty() {
                        for uv in &mesh.uvs {
                            uvs.push((uv[0] * uv_sc[0]) as f64);
                            // FBX uses bottom-up V (0=bottom, 1=top), opposite of PNG/glTF top-down V
                            uvs.push(1.0 - (uv[1] * uv_sc[1]) as f64);
                        }
                    } else {
                        for _ in 0..mesh.positions.len() {
                            uvs.push(0.0);
                            uvs.push(1.0);
                        }
                    }
                }
                if any_colors {
                    if mesh.colors.len() == mesh.positions.len() {
                        for c in &mesh.colors {
                            colors_f64.extend_from_slice(&[c[0] as f64, c[1] as f64, c[2] as f64, c[3] as f64]);
                        }
                    } else {
                        for _ in 0..mesh.positions.len() {
                            colors_f64.extend_from_slice(&[1.0, 1.0, 1.0, 1.0]);
                        }
                    }
                }
                for tri in mesh.indices.chunks_exact(3) {
                    let (ta, tb, tc) = if neg_det { (tri[0], tri[2], tri[1]) } else { (tri[0], tri[1], tri[2]) };
                    let (t0, t1, t2) = (ta as usize, tb as usize, tc as usize);
                    let (i0, i1, i2) = (v_base + ta as i32, v_base + tb as i32, v_base + tc as i32);
                    poly_idx.extend_from_slice(&[i0, i1, !i2]);
                    if eff_world_uv > 1e-4 {
                        let fnrm = (world_pts[t1] - world_pts[t0]).cross(world_pts[t2] - world_pts[t0]);
                        let base_u = (uvs.len() / 2) as i32;
                        for &ti in &[t0, t1, t2] {
                            let wuv = project_world_box_uv(world_pts[ti], fnrm, eff_world_uv);
                            uvs.push(wuv[0] as f64);
                            uvs.push(1.0 - wuv[1] as f64);
                        }
                        uv_idx.extend_from_slice(&[base_u, base_u + 1, base_u + 2]);
                    } else {
                        uv_idx.extend_from_slice(&[uv_base + ta as i32, uv_base + tb as i32, uv_base + tc as i32]);
                    }
                    if any_colors {
                        col_idx.extend_from_slice(&[i0, i1, i2]);
                    }
                    for &vi in &[ta, tb, tc] {
                        let n = mesh.normals.get(vi as usize).copied().unwrap_or([0.0, 1.0, 0.0]);
                        normals.extend_from_slice(&xform_nrm(Mat4::transform_normal_with(&nm, Vec3::from_arr(n)) * nrm_sign));
                    }
                }
            }

            if !verts.is_empty() && !poly_idx.is_empty() {
                let geo_id = alloc_id();
                let model_id = alloc_id();
                geo_count += 1;
                model_count += 1;
                let safe_mat = fbx_esc(&mat_name);
                let sub_name = format!("{}_{}", safe_prefix, safe_mat);
                let col_opt = if any_colors { Some((colors_f64, col_idx)) } else { None };
                objects.push(build_geometry_node(geo_id, &sub_name, verts, poly_idx, normals, uvs, uv_idx, col_opt, vec![0], true));
                objects.push(build_model_node(model_id, &sub_name, "Mesh", [0.0; 3], [0.0; 3], [1.0; 3]));
                conns.push(FbxNode::conn_oo(model_id, 0));
                conns.push(FbxNode::conn_oo(geo_id, model_id));
                if let Some(&mid) = mat_ids.get(&mat_name) {
                    conns.push(FbxNode::conn_oo(mid, model_id));
                }
            }
        }
    } else if opts.merge_meshes {
        let mut verts: Vec<f64> = Vec::new();
        let mut poly_idx: Vec<i32> = Vec::new();
        let mut normals: Vec<f64> = Vec::new();
        let mut uvs: Vec<f64> = Vec::new();
        let mut uv_idx: Vec<i32> = Vec::new();
        let mut mat_slots: Vec<i64> = Vec::new();
        let mut mat_slot_map: HashMap<i64, i32> = HashMap::new();
        let mut poly_mats: Vec<i32> = Vec::new();
        let any_colors = built.iter().any(|(o, m, _)| !o.is_ref && !m.colors.is_empty() && m.colors.len() == m.positions.len());
        let mut colors_f64: Vec<f64> = Vec::new();
        let mut col_idx: Vec<i32> = Vec::new();

        for (obj, mesh_arc, wm) in &built {
            if obj.is_ref || obj.id.starts_with("UCX_") { continue; }
            let wm_det3 = wm.m[0] * (wm.m[5] * wm.m[10] - wm.m[6] * wm.m[9])
                - wm.m[4] * (wm.m[1] * wm.m[10] - wm.m[2] * wm.m[9])
                + wm.m[8] * (wm.m[1] * wm.m[6] - wm.m[2] * wm.m[5]);
            let neg_det = wm_det3 < 0.0;
            let mut fixed_mesh = (**mesh_arc).clone();
            if !fbx_mat_is_alpha_foliage(engine, &obj.material) && !obj.inverted_hull {
                crate::mesh::recalculate_normals_outside(&mut fixed_mesh);
            }
            let mesh = &fixed_mesh;
            if mesh.positions.is_empty() || mesh.indices.is_empty() { continue; }

            let (eff_world_uv, uv_sc) = fbx_mat_uv_params(engine, &obj.material, opts);
            let v_base = (verts.len() / 3) as i32;
            let uv_base = (uvs.len() / 2) as i32;
            let nm = wm.normal_matrix();
            let nrm_sign = if neg_det { -1.0f32 } else { 1.0f32 };
            let mut world_pts: Vec<Vec3> = Vec::with_capacity(mesh.positions.len());
            for &p in &mesh.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                world_pts.push(wp);
                verts.extend_from_slice(&xform_pt(wp));
            }
            if eff_world_uv <= 1e-4 {
                if !mesh.uvs.is_empty() {
                    for uv in &mesh.uvs {
                        uvs.push((uv[0] * uv_sc[0]) as f64);
                        // FBX bottom-up V = 1.0 - PNG top-down V (critical for Roblox Studio atlas/PBR parity!)
                        uvs.push(1.0 - (uv[1] * uv_sc[1]) as f64);
                    }
                } else {
                    for _ in 0..mesh.positions.len() {
                        uvs.push(0.0);
                        uvs.push(1.0);
                    }
                }
            }
            if any_colors {
                if mesh.colors.len() == mesh.positions.len() {
                    for c in &mesh.colors {
                        colors_f64.extend_from_slice(&[c[0] as f64, c[1] as f64, c[2] as f64, c[3] as f64]);
                    }
                } else {
                    for _ in 0..mesh.positions.len() {
                        colors_f64.extend_from_slice(&[1.0, 1.0, 1.0, 1.0]);
                    }
                }
            }
            let slot_idx = if let Some(&mid) = mat_ids.get(&obj.material) {
                *mat_slot_map.entry(mid).or_insert_with(|| {
                    let s = mat_slots.len() as i32;
                    mat_slots.push(mid);
                    s
                })
            } else {
                0
            };
            for tri in mesh.indices.chunks_exact(3) {
                let (ta, tb, tc) = if neg_det { (tri[0], tri[2], tri[1]) } else { (tri[0], tri[1], tri[2]) };
                let (t0, t1, t2) = (ta as usize, tb as usize, tc as usize);
                let (i0, i1, i2) = (v_base + ta as i32, v_base + tb as i32, v_base + tc as i32);
                poly_idx.extend_from_slice(&[i0, i1, !i2]);
                if eff_world_uv > 1e-4 {
                    let fnrm = (world_pts[t1] - world_pts[t0]).cross(world_pts[t2] - world_pts[t0]);
                    let base_u = (uvs.len() / 2) as i32;
                    for &ti in &[t0, t1, t2] {
                        let wuv = project_world_box_uv(world_pts[ti], fnrm, eff_world_uv);
                        uvs.push(wuv[0] as f64);
                        uvs.push(1.0 - wuv[1] as f64);
                    }
                    uv_idx.extend_from_slice(&[base_u, base_u + 1, base_u + 2]);
                } else {
                    uv_idx.extend_from_slice(&[uv_base + ta as i32, uv_base + tb as i32, uv_base + tc as i32]);
                }
                if any_colors {
                    col_idx.extend_from_slice(&[i0, i1, i2]);
                }
                for &vi in &[ta, tb, tc] {
                    let n = mesh.normals.get(vi as usize).copied().unwrap_or([0.0, 1.0, 0.0]);
                    normals.extend_from_slice(&xform_nrm(Mat4::transform_normal_with(&nm, Vec3::from_arr(n)) * nrm_sign));
                }
                poly_mats.push(slot_idx);
            }
        }

        if !verts.is_empty() && !poly_idx.is_empty() {
            let geo_id = alloc_id();
            let model_id = alloc_id();
            geo_count += 1;
            model_count += 1;
            let safe = fbx_esc(&opts.model_name);
            let all_same = mat_slots.len() <= 1;
            let mat_arr = if all_same { vec![0] } else { poly_mats };
            let col_opt = if any_colors { Some((colors_f64, col_idx)) } else { None };
            objects.push(build_geometry_node(geo_id, &safe, verts, poly_idx, normals, uvs, uv_idx, col_opt, mat_arr, all_same));
            objects.push(build_model_node(model_id, &safe, "Mesh", [0.0; 3], [0.0; 3], [1.0; 3]));
            conns.push(FbxNode::conn_oo(model_id, 0));
            conns.push(FbxNode::conn_oo(geo_id, model_id));
            for mid in mat_slots {
                conns.push(FbxNode::conn_oo(mid, model_id));
            }
        }
    } else {
        let built_map: HashMap<&str, (&std::sync::Arc<crate::mesh::Mesh>, Mat4)> =
            built.iter().map(|(o, m, wm)| (o.id.as_str(), (m, *wm))).collect();
        let exported_ids: HashSet<&str> = engine
            .state
            .objects
            .iter()
            .filter(|o| o.visible && !o.is_ref)
            .map(|o| o.id.as_str())
            .collect();
        let skinned_ids: HashSet<&str> = if opts.include_rigs {
            engine
                .state
                .objects
                .iter()
                .filter(|o| o.visible && !o.is_ref && engine.find_rig_for_obj(&o.id).is_some())
                .map(|o| o.id.as_str())
                .collect()
        } else {
            HashSet::new()
        };

        let mut pending_parents: Vec<(i64, Option<String>, Option<String>)> = Vec::new();

        for obj in &engine.state.objects {
            if !obj.visible || obj.is_ref { continue; }
            let safe = fbx_esc(&obj.id);
            let bound_rig = if opts.include_rigs { engine.find_rig_for_obj(&obj.id) } else { None };
            let raw_mesh = engine.get_object_mesh(obj);

            // Dynamic VFX meshes (e.g. vfx_trail / vfx_beam) may have empty static mesh but populated built mesh
            let (base_mesh_opt, use_world_built) = if !raw_mesh.positions.is_empty() && !raw_mesh.indices.is_empty() {
                (Some(raw_mesh), false)
            } else if let Some((bm, _)) = built_map.get(obj.id.as_str()) {
                if !bm.positions.is_empty() && !bm.indices.is_empty() {
                    (Some(std::sync::Arc::clone(bm)), true)
                } else {
                    (None, false)
                }
            } else {
                (None, false)
            };

            let Some(src_mesh_arc) = base_mesh_opt else {
                // Emit Null hierarchy node for empty/pivot/group objects so child transforms survive!
                let model_id = alloc_id();
                let attr_id = alloc_id();
                model_count += 1;
                attr_count += 1;
                let parent_valid = obj.parent.as_deref().map(|p| exported_ids.contains(p) && !skinned_ids.contains(p)).unwrap_or(false);
                let (lcl_t, lcl_r, lcl_s) = if obj.rig_attach.is_some() || parent_valid || obj.parent.is_none() {
                    (fbx_pos(obj.pos, cm_scale, axis_sign), fbx_rot(obj.rot, axis_sign), [obj.scale[0] as f64, obj.scale[1] as f64, obj.scale[2] as f64])
                } else {
                    let wm = engine.rest_world_matrix(&obj.id);
                    let (q, tr) = mat4_to_quat_trans(wm);
                    let sc = mat4_extract_scale(wm);
                    (fbx_pos(tr, cm_scale, axis_sign), fbx_rot(quat_to_euler_deg(q), axis_sign), [sc[0] as f64, sc[1] as f64, sc[2] as f64])
                };
                let mut na = FbxNode::with_props("NodeAttribute", vec![
                    FbxProp::I64(attr_id),
                    FbxProp::Str(bin_obj_name(&safe, "NodeAttribute")),
                    FbxProp::Str("Null".into()),
                ]);
                na.push(FbxNode::with_props("TypeFlags", vec![FbxProp::Str("Null".into())]));
                objects.push(na);
                objects.push(build_model_node(model_id, &safe, "Null", lcl_t, lcl_r, lcl_s));
                conns.push(FbxNode::conn_oo(attr_id, model_id));
                obj_model_ids.insert(obj.id.clone(), model_id);
                pending_parents.push((model_id, if parent_valid { obj.parent.clone() } else { None }, obj.rig_attach.clone()));
                continue;
            };

            let preserve_normals = fbx_mat_is_alpha_foliage(engine, &obj.material) || obj.inverted_hull;
            let mut rest_local_owned = (*src_mesh_arc).clone();
            if !preserve_normals {
                crate::mesh::recalculate_normals_outside(&mut rest_local_owned);
            }
            let rest_local_mesh = &rest_local_owned;

            let geo_id = alloc_id();
            let model_id = alloc_id();
            geo_count += 1;
            model_count += 1;

            let (export_mesh, skinned_rest_wm, lcl_t, lcl_r, lcl_s, parent_for_conn, rig_attach_for_conn) = if let Some(rig) = bound_rig {
                // Skinned mesh: bake rest_world_matrix into vertices so bind space == rig world space (Model at identity)
                let rest_wm = engine.rest_world_matrix(&obj.id);
                let mut m_world = rest_local_mesh.clone();
                m_world.transform(rest_wm);
                let wm_det3 = rest_wm.m[0] * (rest_wm.m[5] * rest_wm.m[10] - rest_wm.m[6] * rest_wm.m[9])
                    - rest_wm.m[4] * (rest_wm.m[1] * rest_wm.m[10] - rest_wm.m[2] * rest_wm.m[9])
                    + rest_wm.m[8] * (rest_wm.m[1] * rest_wm.m[6] - rest_wm.m[2] * rest_wm.m[5]);
                if wm_det3 < 0.0 {
                    crate::mesh::flip_normals(&mut m_world);
                }
                if !obj.inverted_hull {
                    crate::mesh::recalculate_normals_outside(&mut m_world);
                }
                build_fbx_skin_deformer(
                    engine, obj, rest_local_mesh, rest_wm, rig, geo_id, &safe,
                    &bone_model_ids, cm_scale, axis_sign, &mut alloc_id, &mut objects, &mut conns, &mut extra_counts,
                );
                rig_skinned_models.entry(rig.id.clone()).or_default().push(model_id);
                (std::borrow::Cow::Owned(m_world), Some(rest_wm), [0.0; 3], [0.0; 3], [1.0; 3], None, None)
            } else if use_world_built {
                let wm = built_map.get(obj.id.as_str()).map(|(_, m)| *m).unwrap_or_else(Mat4::identity);
                let (q, tr) = mat4_to_quat_trans(wm);
                let sc = mat4_extract_scale(wm);
                (
                    std::borrow::Cow::Borrowed(rest_local_mesh),
                    None,
                    fbx_pos(tr, cm_scale, axis_sign),
                    fbx_rot(quat_to_euler_deg(q), axis_sign),
                    [sc[0] as f64, sc[1] as f64, sc[2] as f64],
                    None,
                    None,
                )
            } else {
                let rig_att_ok = obj.rig_attach.as_deref().map(|a| bone_model_ids.contains_key(a)).unwrap_or(false);
                let parent_ok = !rig_att_ok && obj.parent.as_deref().map(|p| exported_ids.contains(p) && !skinned_ids.contains(p)).unwrap_or(false);
                let (t, r, s) = if rig_att_ok || parent_ok || obj.parent.is_none() {
                    (
                        fbx_pos(obj.pos, cm_scale, axis_sign),
                        fbx_rot(obj.rot, axis_sign),
                        [obj.scale[0] as f64, obj.scale[1] as f64, obj.scale[2] as f64],
                    )
                } else {
                    let wm = engine.rest_world_matrix(&obj.id);
                    let (q, tr) = mat4_to_quat_trans(wm);
                    let sc = mat4_extract_scale(wm);
                    (
                        fbx_pos(tr, cm_scale, axis_sign),
                        fbx_rot(quat_to_euler_deg(q), axis_sign),
                        [sc[0] as f64, sc[1] as f64, sc[2] as f64],
                    )
                };
                let (mesh_cow, s_clean) = if s[0] * s[1] * s[2] < 0.0 {
                    let mut mc = rest_local_mesh.clone();
                    let sx = if s[0] < 0.0 { -1.0f32 } else { 1.0 };
                    let sy = if s[1] < 0.0 { -1.0f32 } else { 1.0 };
                    let sz = if s[2] < 0.0 { -1.0f32 } else { 1.0 };
                    for p in &mut mc.positions { p[0] *= sx; p[1] *= sy; p[2] *= sz; }
                    for n in &mut mc.normals { n[0] *= sx; n[1] *= sy; n[2] *= sz; }
                    crate::mesh::flip_normals(&mut mc);
                    crate::mesh::recalculate_normals_outside(&mut mc);
                    (std::borrow::Cow::Owned(mc), [s[0].abs(), s[1].abs(), s[2].abs()])
                } else {
                    (std::borrow::Cow::Borrowed(rest_local_mesh), s)
                };
                (
                    mesh_cow,
                    None,
                    t, r, s_clean,
                    if parent_ok { obj.parent.clone() } else { None },
                    if rig_att_ok { obj.rig_attach.clone() } else { None },
                )
            };

            let mesh: &crate::mesh::Mesh = &export_mesh;
            let mut verts = Vec::with_capacity(mesh.positions.len() * 3);
            for &p in &mesh.positions {
                verts.extend_from_slice(&xform_pt(Vec3::from_arr(p)));
            }
            let mut poly_idx = Vec::with_capacity(mesh.indices.len());
            let mut normals = Vec::with_capacity(mesh.indices.len() * 3);
            let mut uv_idx = Vec::with_capacity(mesh.indices.len());
            let has_colors = !mesh.colors.is_empty() && mesh.colors.len() == mesh.positions.len();
            let mut col_idx = if has_colors { Vec::with_capacity(mesh.indices.len()) } else { Vec::new() };
            let (eff_world_uv, uv_sc) = fbx_mat_uv_params(engine, &obj.material, opts);
            let mut uvs = Vec::with_capacity(if eff_world_uv > 1e-4 { mesh.indices.len() * 2 } else { mesh.positions.len() * 2 });
            for tri in mesh.indices.chunks_exact(3) {
                let (t0, t1, t2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                let (i0, i1, i2) = (tri[0] as i32, tri[1] as i32, tri[2] as i32);
                poly_idx.extend_from_slice(&[i0, i1, !i2]);
                if eff_world_uv > 1e-4 {
                    let p0 = Vec3::from_arr(mesh.positions[t0]);
                    let p1 = Vec3::from_arr(mesh.positions[t1]);
                    let p2 = Vec3::from_arr(mesh.positions[t2]);
                    let fnrm = (p1 - p0).cross(p2 - p0);
                    let base_u = (uvs.len() / 2) as i32;
                    for p in [p0, p1, p2] {
                        let wuv = project_world_box_uv(p, fnrm, eff_world_uv);
                        uvs.push(wuv[0] as f64);
                        uvs.push(1.0 - wuv[1] as f64);
                    }
                    uv_idx.extend_from_slice(&[base_u, base_u + 1, base_u + 2]);
                } else {
                    uv_idx.extend_from_slice(&[i0, i1, i2]);
                }
                if has_colors {
                    col_idx.extend_from_slice(&[i0, i1, i2]);
                }
                for &vi in tri {
                    let n = mesh.normals.get(vi as usize).copied().unwrap_or([0.0, 1.0, 0.0]);
                    normals.extend_from_slice(&xform_nrm(Vec3::from_arr(n).norm()));
                }
            }
            if eff_world_uv <= 1e-4 {
                if !mesh.uvs.is_empty() {
                    for uv in &mesh.uvs {
                        uvs.push((uv[0] * uv_sc[0]) as f64);
                        uvs.push(1.0 - (uv[1] * uv_sc[1]) as f64);
                    }
                } else {
                    for _ in 0..mesh.positions.len() {
                        uvs.push(0.0);
                        uvs.push(1.0);
                    }
                }
            }
            let col_opt = if has_colors {
                let mut cvals = Vec::with_capacity(mesh.colors.len() * 4);
                for c in &mesh.colors {
                    cvals.extend_from_slice(&[c[0] as f64, c[1] as f64, c[2] as f64, c[3] as f64]);
                }
                Some((cvals, col_idx))
            } else {
                None
            };

            objects.push(build_geometry_node(geo_id, &safe, verts, poly_idx, normals, uvs, uv_idx, col_opt, vec![0], true));
            objects.push(build_model_node(model_id, &safe, "Mesh", lcl_t, lcl_r, lcl_s));
            conns.push(FbxNode::conn_oo(geo_id, model_id));
            if let Some(&mat_id) = mat_ids.get(&obj.material) {
                conns.push(FbxNode::conn_oo(mat_id, model_id));
            }
            if !obj.morphs.is_empty() {
                build_fbx_blendshapes(
                    obj, mesh, skinned_rest_wm, geo_id, &safe, cm_scale, axis_sign,
                    &mut alloc_id, &mut objects, &mut conns, &mut geo_count, &mut extra_counts, &mut morph_channel_ids,
                );
            }
            obj_model_ids.insert(obj.id.clone(), model_id);
            pending_parents.push((model_id, parent_for_conn, rig_attach_for_conn));
        }

        // Wire true parent-child Model hierarchy connections
        for (model_id, parent_opt, rig_att_opt) in pending_parents {
            let pid = rig_att_opt
                .as_deref()
                .and_then(|a| bone_model_ids.get(a).copied())
                .or_else(|| parent_opt.as_deref().and_then(|p| obj_model_ids.get(p).copied()))
                .filter(|&p| p != model_id)
                .unwrap_or(0);
            conns.push(FbxNode::conn_oo(model_id, pid));
        }
    }

    // 4. BindPoses for Rigs
    if opts.include_rigs {
        for (rid, rig) in &engine.state.rigs {
            let skinned = rig_skinned_models.get(rid).map(|v| v.as_slice()).unwrap_or(&[]);
            if !rig.bones.is_empty() && (!skinned.is_empty() || !rig.bindings.is_empty()) {
                build_fbx_bind_pose(
                    rid, rig, &bone_model_ids, skinned, cm_scale, axis_sign,
                    &mut alloc_id, &mut objects, &mut extra_counts,
                );
            }
        }
    }

    // 5. Keyframe Animations (Objects + Rig Bones + BlendShape Channels)
    let (takes_list, max_stop_kt) = build_fbx_animations(
        engine, &obj_model_ids, &bone_model_ids, &bone_local_base, &morph_channel_ids,
        cm_scale, axis_sign, &mut alloc_id, &mut objects, &mut conns, &mut extra_counts,
    );
    let active_stack_name = takes_list
        .iter()
        .find(|(n, _)| *n == fbx_esc(&engine.state.timeline.active_clip))
        .or_else(|| takes_list.first())
        .map(|(n, _)| n.as_str())
        .unwrap_or("");

    // 6. Full Autodesk FBX SDK 7.4 Header Extension + SceneInfo
    let mut header = FbxNode::new("FBXHeaderExtension");
    header.push(FbxNode::with_props("FBXHeaderVersion", vec![FbxProp::I32(1003)]));
    header.push(FbxNode::with_props("FBXVersion", vec![FbxProp::I32(FBX_VERSION as i32)]));
    header.push(FbxNode::with_props("EncryptionType", vec![FbxProp::I32(0)]));
    let mut ts = FbxNode::new("CreationTimeStamp");
    ts.push(FbxNode::with_props("Version", vec![FbxProp::I32(1000)]));
    ts.push(FbxNode::with_props("Year", vec![FbxProp::I32(1970)]));
    ts.push(FbxNode::with_props("Month", vec![FbxProp::I32(1)]));
    ts.push(FbxNode::with_props("Day", vec![FbxProp::I32(1)]));
    ts.push(FbxNode::with_props("Hour", vec![FbxProp::I32(10)]));
    ts.push(FbxNode::with_props("Minute", vec![FbxProp::I32(0)]));
    ts.push(FbxNode::with_props("Second", vec![FbxProp::I32(0)]));
    ts.push(FbxNode::with_props("Millisecond", vec![FbxProp::I32(0)]));
    header.push(ts);
    header.push(FbxNode::with_props("Creator", vec![FbxProp::Str("MeshForge 0.6".into())]));
    let mut sinfo = FbxNode::with_props("SceneInfo", vec![
        FbxProp::Str(bin_obj_name("GlobalInfo", "SceneInfo")),
        FbxProp::Str("UserData".into()),
    ]);
    sinfo.push(FbxNode::with_props("Type", vec![FbxProp::Str("UserData".into())]));
    sinfo.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    let mut meta = FbxNode::new("MetaData");
    meta.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    meta.push(FbxNode::with_props("Title", vec![FbxProp::Str(String::new())]));
    meta.push(FbxNode::with_props("Subject", vec![FbxProp::Str(String::new())]));
    meta.push(FbxNode::with_props("Author", vec![FbxProp::Str("MeshForge".into())]));
    meta.push(FbxNode::with_props("Keywords", vec![FbxProp::Str(String::new())]));
    meta.push(FbxNode::with_props("Revision", vec![FbxProp::Str(String::new())]));
    meta.push(FbxNode::with_props("Comment", vec![FbxProp::Str(String::new())]));
    sinfo.push(meta);
    let mut sip = FbxNode::block("Properties70");
    sip.push(FbxNode::p_kstr("DocumentUrl", "Url", "/scene.fbx"));
    sip.push(FbxNode::p_kstr("SrcDocumentUrl", "Url", "/scene.fbx"));
    sip.push(FbxNode::p_kstr("Original|ApplicationVendor", "", "MeshForge"));
    sip.push(FbxNode::p_kstr("Original|ApplicationName", "", "MeshForge"));
    sip.push(FbxNode::p_kstr("Original|ApplicationVersion", "", "0.6.0"));
    sinfo.push(sip);
    header.push(sinfo);

    let file_id = FbxNode::with_props("FileId", vec![FbxProp::Raw(FBX_FILE_ID.to_vec())]);
    let creation_time = FbxNode::with_props("CreationTime", vec![FbxProp::Str(FBX_CREATION_TIME.into())]);
    let top_creator = FbxNode::with_props("Creator", vec![FbxProp::Str("MeshForge 0.6".into())]);

    let mut gs = FbxNode::new("GlobalSettings");
    gs.push(FbxNode::with_props("Version", vec![FbxProp::I32(1000)]));
    let mut gsp = FbxNode::block("Properties70");
    gsp.push(FbxNode::p_int("UpAxis", 1));
    gsp.push(FbxNode::p_int("UpAxisSign", 1));
    gsp.push(FbxNode::p_int("FrontAxis", 2));
    gsp.push(FbxNode::p_int("FrontAxisSign", 1));
    gsp.push(FbxNode::p_int("CoordAxis", 0));
    gsp.push(FbxNode::p_int("CoordAxisSign", 1));
    gsp.push(FbxNode::p_int("OriginalUpAxis", -1));
    gsp.push(FbxNode::p_int("OriginalUpAxisSign", 1));
    gsp.push(FbxNode::p_double("UnitScaleFactor", 1.0));
    gsp.push(FbxNode::p_double("OriginalUnitScaleFactor", 1.0));
    gsp.push(FbxNode::p_color_rgb("AmbientColor", 0.0, 0.0, 0.0));
    gsp.push(FbxNode::p_kstr("DefaultCamera", "", "Producer Perspective"));
    gsp.push(FbxNode::p_enum("TimeMode", 11));
    gsp.push(FbxNode::p_ktime("TimeSpanStart", 0));
    gsp.push(FbxNode::p_ktime("TimeSpanStop", max_stop_kt.max(FBX_KTIME_PER_SEC)));
    gsp.push(FbxNode::p_double("CustomFrameRate", engine.state.timeline.fps.clamp(15.0, 60.0) as f64));
    gs.push(gsp);

    let mut docs = FbxNode::new("Documents");
    docs.push(FbxNode::with_props("Count", vec![FbxProp::I32(1)]));
    let mut doc = FbxNode::with_props("Document", vec![
        FbxProp::I64(1_000_000),
        FbxProp::Str("Scene".into()),
        FbxProp::Str("Scene".into()),
    ]);
    let mut doc_p = FbxNode::block("Properties70");
    doc_p.push(FbxNode::with_props("P", vec![
        FbxProp::Str("SourceObject".into()), FbxProp::Str("object".into()),
        FbxProp::Str(String::new()), FbxProp::Str(String::new()),
    ]));
    doc_p.push(FbxNode::p_kstr("ActiveAnimStackName", "", active_stack_name));
    doc.push(doc_p);
    doc.push(FbxNode::with_props("RootNode", vec![FbxProp::I64(0)]));
    docs.push(doc);

    let refs = FbxNode::block("References");

    let total_def_count = 1 + model_count + geo_count + mat_count + attr_count
        + extra_counts.deformer + extra_counts.pose + extra_counts.anim_stack
        + extra_counts.anim_layer + extra_counts.anim_curve_node + extra_counts.anim_curve;
    let mut defs = FbxNode::new("Definitions");
    defs.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    defs.push(FbxNode::with_props("Count", vec![FbxProp::I32(total_def_count)]));
    let mut add_def = |ot: &str, cnt: i32, tpl: Option<&str>| {
        if cnt <= 0 { return; }
        let mut n = FbxNode::with_props("ObjectType", vec![FbxProp::Str(ot.into())]);
        n.push(FbxNode::with_props("Count", vec![FbxProp::I32(cnt)]));
        if let Some(tname) = tpl {
            let mut pt = FbxNode::with_props("PropertyTemplate", vec![FbxProp::Str(tname.into())]);
            pt.push(FbxNode::block("Properties70"));
            n.push(pt);
        }
        defs.push(n);
    };
    add_def("GlobalSettings", 1, None);
    add_def("Geometry", geo_count, Some("FbxMesh"));
    add_def("Model", model_count, Some("FbxNode"));
    add_def("Material", mat_count, Some("FbxSurfacePhong"));
    add_def("NodeAttribute", attr_count, Some("FbxSkeleton"));
    add_def("Deformer", extra_counts.deformer, None);
    add_def("Pose", extra_counts.pose, None);
    add_def("AnimationStack", extra_counts.anim_stack, Some("FbxAnimStack"));
    add_def("AnimationLayer", extra_counts.anim_layer, Some("FbxAnimLayer"));
    add_def("AnimationCurveNode", extra_counts.anim_curve_node, Some("FbxAnimCurveNode"));
    add_def("AnimationCurve", extra_counts.anim_curve, None);

    let mut takes = FbxNode::new("Takes");
    takes.push(FbxNode::with_props("Current", vec![FbxProp::Str(active_stack_name.into())]));
    for (tname, stop_kt) in takes_list {
        let mut tk = FbxNode::with_props("Take", vec![FbxProp::Str(tname.clone())]);
        tk.push(FbxNode::with_props("FileName", vec![FbxProp::Str(format!("{}.tak", tname))]));
        tk.push(FbxNode::with_props("LocalTime", vec![FbxProp::I64(0), FbxProp::I64(stop_kt)]));
        tk.push(FbxNode::with_props("ReferenceTime", vec![FbxProp::I64(0), FbxProp::I64(stop_kt)]));
        takes.push(tk);
    }

    let mut buf = Vec::with_capacity(16384);
    buf.extend_from_slice(FBX_MAGIC);
    buf.extend_from_slice(&FBX_VERSION.to_le_bytes());

    for node in [header, file_id, creation_time, top_creator, gs, docs, refs, defs, objects, conns, takes] {
        node.write_to(&mut buf);
    }

    buf.extend_from_slice(&[0u8; 13]);
    buf.extend_from_slice(&FBX_FOOTER_ID);
    let pad = ((buf.len() + 15) & !15) - buf.len();
    let pad = if pad == 0 { 16 } else { pad };
    buf.resize(buf.len() + pad, 0u8);
    buf.extend_from_slice(&FBX_VERSION.to_le_bytes());
    buf.resize(buf.len() + 120, 0u8);
    buf.extend_from_slice(&FBX_FOOTER_MAGIC);
    buf
}
