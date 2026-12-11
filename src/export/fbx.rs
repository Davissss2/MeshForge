// Clean-Room MIT Binary FBX 7.4 Exporter (Autodesk FBX SDK / Roblox Open Cloud Assets API v1 / Blender 5.2)
// Exact 16-byte aligned FBX 7.4 binary footer, FileId/CreationTime/SceneInfo/Definitions/PropertyTemplates/Takes,
// merge_meshes (1 unified MeshPart), Transform Apply, axis_forward=-Z / axis_up=Y, zlib arrays, and LimbNode rigs.

use std::collections::{HashMap, HashSet};
use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::math::{Mat4, Vec3};
use crate::scene::SceneEngine;
use crate::textures::hex_to_rgb_f32;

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
    /// Merge all visible non-reference meshes into 1 unified MeshPart (ideal for Roblox Open Cloud v1)
    pub merge_meshes: bool,
    /// Convert MeshForge (+Z front, +Y up) -> Roblox (-Z front, +Y up) via 180-deg Y rotation (det=+1)
    pub roblox_axes: bool,
    /// Unified model name when `merge_meshes = true`
    pub model_name: String,
    /// Include rig skeleton LimbNodes (disable when exporting static prop/accessory to Roblox)
    pub include_rigs: bool,
}

impl Default for FbxExportOptions {
    fn default() -> Self {
        Self {
            merge_meshes: false,
            roblox_axes: true,
            model_name: "MeshForgeModel".into(),
            include_rigs: true,
        }
    }
}

enum FbxProp {
    Bool(u8),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Raw(Vec<u8>),
    ArrF64(Vec<f64>),
    ArrI32(Vec<i32>),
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
        buf.extend_from_slice(&[0u8; 12]); // end_offset, num_props, prop_list_len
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
                    buf.extend_from_slice(&1u32.to_le_bytes()); // encoding=1 (zlib)
                    buf.extend_from_slice(&(comp.len() as u32).to_le_bytes());
                    buf.extend_from_slice(&comp);
                    return;
                }
            }
        }
    }
    buf.extend_from_slice(&0u32.to_le_bytes()); // encoding=0 (uncompressed)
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
    }
}

fn fbx_esc(s: &str) -> String {
    let clean: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if clean.is_empty() { "Mesh".into() } else { clean }
}

fn bin_obj_name(name: &str, class: &str) -> String {
    format!("{}\x00\x01{}", name, class)
}

/// Build FBX `Edges` array (indices into `PolygonVertexIndex` identifying unique undirected mesh edges).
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

fn build_geometry_node(
    geo_id: i64,
    safe_name: &str,
    verts: Vec<f64>,
    poly_idx: Vec<i32>,
    normals: Vec<f64>,
    uvs: Vec<f64>,
    uv_idx: Vec<i32>,
    mat_indices: Vec<i32>,
    mat_all_same: bool,
) -> FbxNode {
    let edges = build_edges_from_tris(&poly_idx);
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

    let mut le_uv = FbxNode::with_props("LayerElementUV", vec![FbxProp::I32(0)]);
    le_uv.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
    le_uv.push(FbxNode::with_props("Name", vec![FbxProp::Str("UVMap".into())]));
    le_uv.push(FbxNode::with_props("MappingInformationType", vec![FbxProp::Str("ByPolygonVertex".into())]));
    le_uv.push(FbxNode::with_props("ReferenceInformationType", vec![FbxProp::Str("IndexToDirect".into())]));
    le_uv.push(FbxNode::with_props("UV", vec![FbxProp::ArrF64(uvs)]));
    le_uv.push(FbxNode::with_props("UVIndex", vec![FbxProp::ArrI32(uv_idx)]));
    geo.push(le_uv);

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
    geo.push(layer);
    geo
}

fn build_mesh_model_node(model_id: i64, safe_name: &str) -> FbxNode {
    let mut mdl = FbxNode::with_props("Model", vec![
        FbxProp::I64(model_id),
        FbxProp::Str(bin_obj_name(safe_name, "Model")),
        FbxProp::Str("Mesh".into()),
    ]);
    mdl.push(FbxNode::with_props("Version", vec![FbxProp::I32(232)]));
    let mut p70 = FbxNode::block("Properties70");
    p70.push(FbxNode::p_lcl("Lcl Translation", 0.0, 0.0, 0.0));
    p70.push(FbxNode::p_lcl("Lcl Rotation", 0.0, 0.0, 0.0));
    p70.push(FbxNode::p_lcl("Lcl Scaling", 1.0, 1.0, 1.0));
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
    // Transform Apply + cm scale (UnitScaleFactor=1.0 -> 100 cm = 1m = 3.57 Roblox studs; in `units studs`, 1 stud = 100/3.57 cm)
    let cm_scale = (engine.studs_scale() as f64 / 3.57) * 100.0;
    let xform_pt = |wp: Vec3| -> [f64; 3] {
        [wp.x as f64 * cm_scale * axis_sign, wp.y as f64 * cm_scale, wp.z as f64 * cm_scale * axis_sign]
    };
    let xform_nrm = |wn: Vec3| -> [f64; 3] {
        [wn.x as f64 * axis_sign, wn.y as f64, wn.z as f64 * axis_sign]
    };

    // 2. Meshes & Model Nodes (skip ghost ref_rig objects!)
    if opts.merge_meshes {
        let mut verts: Vec<f64> = Vec::new();
        let mut poly_idx: Vec<i32> = Vec::new();
        let mut normals: Vec<f64> = Vec::new();
        let mut uvs: Vec<f64> = Vec::new();
        let mut uv_idx: Vec<i32> = Vec::new();
        let mut mat_slots: Vec<i64> = Vec::new();
        let mut mat_slot_map: HashMap<i64, i32> = HashMap::new();
        let mut poly_mats: Vec<i32> = Vec::new();

        for (obj, mesh_arc, wm) in &built {
            if obj.is_ref { continue; }
            let fixed_opt = if crate::mesh::is_mostly_closed(mesh_arc) && crate::mesh::signed_volume(mesh_arc) < -1e-6 {
                let mut c = (**mesh_arc).clone();
                crate::mesh::ensure_outward_winding(&mut c);
                Some(c)
            } else {
                None
            };
            let mesh = fixed_opt.as_ref().unwrap_or(&**mesh_arc);
            if mesh.positions.is_empty() || mesh.indices.is_empty() { continue; }

            let v_base = (verts.len() / 3) as i32;
            let uv_base = (uvs.len() / 2) as i32;
            let nm = wm.normal_matrix();
            for &p in &mesh.positions {
                let pt = xform_pt(wm.transform_point(Vec3::from_arr(p)));
                verts.extend_from_slice(&pt);
            }
            if !mesh.uvs.is_empty() {
                for uv in &mesh.uvs {
                    uvs.push(uv[0] as f64);
                    uvs.push(uv[1] as f64);
                }
            } else {
                uvs.resize(uvs.len() + mesh.positions.len() * 2, 0.0);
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
                let i0 = v_base + tri[0] as i32;
                let i1 = v_base + tri[1] as i32;
                let i2 = v_base + tri[2] as i32;
                poly_idx.push(i0);
                poly_idx.push(i1);
                poly_idx.push(!i2);
                uv_idx.push(uv_base + tri[0] as i32);
                uv_idx.push(uv_base + tri[1] as i32);
                uv_idx.push(uv_base + tri[2] as i32);
                for &vi in tri {
                    let n = mesh.normals.get(vi as usize).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let wn = xform_nrm(Mat4::transform_normal_with(&nm, Vec3::from_arr(n)));
                    normals.extend_from_slice(&wn);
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
            objects.push(build_geometry_node(geo_id, &safe, verts, poly_idx, normals, uvs, uv_idx, mat_arr, all_same));
            objects.push(build_mesh_model_node(model_id, &safe));
            conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(model_id), FbxProp::I64(0)]));
            conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(geo_id), FbxProp::I64(model_id)]));
            for mid in mat_slots {
                conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(mid), FbxProp::I64(model_id)]));
            }
        }
    } else {
        for (obj, mesh_arc, wm) in &built {
            if obj.is_ref { continue; }
            let fixed_opt = if crate::mesh::is_mostly_closed(mesh_arc) && crate::mesh::signed_volume(mesh_arc) < -1e-6 {
                let mut c = (**mesh_arc).clone();
                crate::mesh::ensure_outward_winding(&mut c);
                Some(c)
            } else {
                None
            };
            let mesh = fixed_opt.as_ref().unwrap_or(&**mesh_arc);
            if mesh.positions.is_empty() || mesh.indices.is_empty() { continue; }

            let geo_id = alloc_id();
            let model_id = alloc_id();
            geo_count += 1;
            model_count += 1;
            let nm = wm.normal_matrix();
            let safe = fbx_esc(&obj.id);

            let mut verts = Vec::with_capacity(mesh.positions.len() * 3);
            for &p in &mesh.positions {
                let pt = xform_pt(wm.transform_point(Vec3::from_arr(p)));
                verts.extend_from_slice(&pt);
            }
            let mut poly_idx = Vec::with_capacity(mesh.indices.len());
            let mut normals = Vec::with_capacity(mesh.indices.len() * 3);
            let mut uv_idx = Vec::with_capacity(mesh.indices.len());
            for tri in mesh.indices.chunks_exact(3) {
                let (i0, i1, i2) = (tri[0] as i32, tri[1] as i32, tri[2] as i32);
                poly_idx.push(i0);
                poly_idx.push(i1);
                poly_idx.push(!i2);
                uv_idx.push(i0);
                uv_idx.push(i1);
                uv_idx.push(i2);
                for &vi in tri {
                    let n = mesh.normals.get(vi as usize).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let wn = xform_nrm(Mat4::transform_normal_with(&nm, Vec3::from_arr(n)));
                    normals.extend_from_slice(&wn);
                }
            }
            let mut uvs = Vec::with_capacity(mesh.positions.len() * 2);
            if !mesh.uvs.is_empty() {
                for uv in &mesh.uvs {
                    uvs.push(uv[0] as f64);
                    uvs.push(uv[1] as f64);
                }
            } else {
                uvs.resize(mesh.positions.len() * 2, 0.0);
            }

            objects.push(build_geometry_node(geo_id, &safe, verts, poly_idx, normals, uvs, uv_idx, vec![0], true));
            objects.push(build_mesh_model_node(model_id, &safe));
            conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(model_id), FbxProp::I64(0)]));
            conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(geo_id), FbxProp::I64(model_id)]));
            if let Some(&mat_id) = mat_ids.get(&obj.material) {
                conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(mat_id), FbxProp::I64(model_id)]));
            }
        }
    }

    // 3. Optional Skeleton LimbNodes (for Blender / Roblox Skinned Meshes)
    if opts.include_rigs {
        for (rid, rig) in &engine.state.rigs {
            let mut bone_ids: HashMap<String, i64> = HashMap::new();
            for b in &rig.bones {
                let bid = alloc_id();
                let attr_id = alloc_id();
                bone_ids.insert(b.name.clone(), bid);
                model_count += 1;
                attr_count += 1;
                let bname = fbx_esc(&b.name);
                let local_pos = if let Some(ref pn) = b.parent {
                    rig.bones.iter().find(|pb| &pb.name == pn)
                        .map(|pb| [b.head[0] - pb.head[0], b.head[1] - pb.head[1], b.head[2] - pb.head[2]])
                        .unwrap_or(b.head)
                } else {
                    // `b.head` is already in world/rig coordinates; do not double-add `rig.origin`!
                    b.head
                };

                let mut na = FbxNode::with_props("NodeAttribute", vec![
                    FbxProp::I64(attr_id),
                    FbxProp::Str(bin_obj_name(&format!("{}_{}", fbx_esc(rid), bname), "NodeAttribute")),
                    FbxProp::Str("LimbNode".into()),
                ]);
                na.push(FbxNode::with_props("TypeFlags", vec![FbxProp::Str("Skeleton".into())]));
                objects.push(na);

                let mut bm = FbxNode::with_props("Model", vec![
                    FbxProp::I64(bid),
                    FbxProp::Str(bin_obj_name(&bname, "Model")),
                    FbxProp::Str("LimbNode".into()),
                ]);
                bm.push(FbxNode::with_props("Version", vec![FbxProp::I32(232)]));
                let mut p70 = FbxNode::block("Properties70");
                p70.push(FbxNode::p_lcl(
                    "Lcl Translation",
                    local_pos[0] as f64 * cm_scale * axis_sign,
                    local_pos[1] as f64 * cm_scale,
                    local_pos[2] as f64 * cm_scale * axis_sign,
                ));
                bm.push(p70);
                bm.push(FbxNode::with_props("MultiLayer", vec![FbxProp::I32(0)]));
                bm.push(FbxNode::with_props("MultiTake", vec![FbxProp::I32(0)]));
                bm.push(FbxNode::with_props("Shading", vec![FbxProp::Bool(1)]));
                bm.push(FbxNode::with_props("Culling", vec![FbxProp::Str("CullingOff".into())]));
                objects.push(bm);
                conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(attr_id), FbxProp::I64(bid)]));
            }
            for b in &rig.bones {
                let bid = bone_ids[&b.name];
                let pid = b.parent.as_ref().and_then(|pn| bone_ids.get(pn).copied()).unwrap_or(0);
                conns.push(FbxNode::with_props("C", vec![FbxProp::Str("OO".into()), FbxProp::I64(bid), FbxProp::I64(pid)]));
            }
        }
    }

    // 4. Full Autodesk FBX SDK 7.4 Header Extension + SceneInfo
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
    header.push(FbxNode::with_props("Creator", vec![FbxProp::Str("MeshForge 0.5".into())]));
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
    sip.push(FbxNode::p_kstr("Original|ApplicationVersion", "", "0.5.0"));
    sinfo.push(sip);
    header.push(sinfo);

    let file_id = FbxNode::with_props("FileId", vec![FbxProp::Raw(FBX_FILE_ID.to_vec())]);
    let creation_time = FbxNode::with_props("CreationTime", vec![FbxProp::Str(FBX_CREATION_TIME.into())]);
    let top_creator = FbxNode::with_props("Creator", vec![FbxProp::Str("MeshForge 0.5".into())]);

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
    gsp.push(FbxNode::p_ktime("TimeSpanStop", 46_186_158_000));
    gsp.push(FbxNode::p_double("CustomFrameRate", 24.0));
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
    doc_p.push(FbxNode::p_kstr("ActiveAnimStackName", "", ""));
    doc.push(doc_p);
    doc.push(FbxNode::with_props("RootNode", vec![FbxProp::I64(0)]));
    docs.push(doc);

    let refs = FbxNode::block("References");

    let mut defs = FbxNode::new("Definitions");
    defs.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    defs.push(FbxNode::with_props("Count", vec![FbxProp::I32(1 + model_count + geo_count + mat_count + attr_count)]));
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

    let mut takes = FbxNode::new("Takes");
    takes.push(FbxNode::with_props("Current", vec![FbxProp::Str(String::new())]));

    let mut buf = Vec::with_capacity(16384);
    buf.extend_from_slice(FBX_MAGIC);
    buf.extend_from_slice(&FBX_VERSION.to_le_bytes());

    for node in [header, file_id, creation_time, top_creator, gs, docs, refs, defs, objects, conns, takes] {
        node.write_to(&mut buf);
    }

    // Root sentinel (13B) + exact Autodesk FBX 7.4 Binary footer:
    // 16B FOOTER_ID + zero padding to 16B boundary + 4B version (7400) + 120B zeros + 16B FOOTER_MAGIC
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
