// Clean-room zero-dependency glTF 2.0 Binary (`.glb`) Full Scene / Rig / Skin / Animation / PBR Importer.
// Parses meshes, PBR materials, skins (skeleton + JOINTS_0/WEIGHTS_0), and keyframed animations end-to-end.

use std::collections::{HashMap, HashSet};

use crate::anim::{AnimClip, AnimTrack, Keyframe};
use crate::math::{quat_mul, quat_norm, quat_to_euler_deg, Mat4, Vec3};
use crate::mesh::Mesh;
use crate::rig::{BoneDef, RigDef};

#[derive(Clone, Debug)]
pub struct ImportedGlbMaterial {
    pub name: String,
    pub color_hex: String,
    pub roughness: f32,
    pub metallic: f32,
    pub emissive_hex: String,
    pub emissive_intensity: f32,
    pub opacity: f32,
    pub blend: String,
}

#[derive(Clone, Debug)]
pub struct ImportedGlbObject {
    pub name: String,
    pub mesh: Mesh,
    pub material_idx: Option<usize>,
    pub skin_idx: Option<usize>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

#[derive(Clone, Debug)]
pub struct ImportedGlbScene {
    pub objects: Vec<ImportedGlbObject>,
    pub materials: Vec<ImportedGlbMaterial>,
    pub rigs: Vec<RigDef>,
    pub clips: Vec<AnimClip>,
}

fn sanitize_ident(raw: &str, fallback: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn lin_to_srgb_u8(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn lin_rgb_to_hex(rgb: [f32; 3]) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        lin_to_srgb_u8(rgb[0]),
        lin_to_srgb_u8(rgb[1]),
        lin_to_srgb_u8(rgb[2])
    )
}

fn quat_conj(q: [f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

fn node_local_trs(node: &serde_json::Value) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let t = node
        .get("translation")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() == 3)
        .map(|a| [
            a[0].as_f64().unwrap_or(0.0) as f32,
            a[1].as_f64().unwrap_or(0.0) as f32,
            a[2].as_f64().unwrap_or(0.0) as f32,
        ])
        .unwrap_or([0.0, 0.0, 0.0]);
    let q = node
        .get("rotation")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() == 4)
        .map(|a| quat_norm([
            a[0].as_f64().unwrap_or(0.0) as f32,
            a[1].as_f64().unwrap_or(0.0) as f32,
            a[2].as_f64().unwrap_or(0.0) as f32,
            a[3].as_f64().unwrap_or(1.0) as f32,
        ]))
        .unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let s = node
        .get("scale")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() == 3)
        .map(|a| [
            a[0].as_f64().unwrap_or(1.0) as f32,
            a[1].as_f64().unwrap_or(1.0) as f32,
            a[2].as_f64().unwrap_or(1.0) as f32,
        ])
        .unwrap_or([1.0, 1.0, 1.0]);
    (t, q, s)
}

fn node_local_mat(node: &serde_json::Value) -> Mat4 {
    if let Some(arr) = node.get("matrix").and_then(|v| v.as_array()) {
        if arr.len() == 16 {
            let mut m = [0.0f32; 16];
            for (i, v) in arr.iter().enumerate() {
                m[i] = v.as_f64().unwrap_or(0.0) as f32;
            }
            return Mat4 { m };
        }
    }
    let (t, [qx, qy, qz, qw], s) = node_local_trs(node);
    let (x2, y2, z2) = (qx + qx, qy + qy, qz + qz);
    let (xx, xy, xz) = (qx * x2, qx * y2, qx * z2);
    let (yy, yz, zz) = (qy * y2, qy * z2, qz * z2);
    let (wx, wy, wz) = (qw * x2, qw * y2, qw * z2);
    Mat4 {
        m: [
            (1.0 - (yy + zz)) * s[0], (xy + wz) * s[0], (xz - wy) * s[0], 0.0,
            (xy - wz) * s[1], (1.0 - (xx + zz)) * s[1], (yz + wx) * s[1], 0.0,
            (xz + wy) * s[2], (yz - wx) * s[2], (1.0 - (xx + yy)) * s[2], 0.0,
            t[0], t[1], t[2], 1.0,
        ],
    }
}

struct GlbAccessor<'a> {
    data: &'a [u8],
    count: usize,
    ctype: u64,
    stride: usize,
    atype: &'a str,
    normalized: bool,
}

fn read_accessor<'a>(
    gltf: &'a serde_json::Value,
    bin: &'a [u8],
    acc_idx: usize,
) -> Option<GlbAccessor<'a>> {
    let acc = gltf.get("accessors")?.as_array()?.get(acc_idx)?;
    let bv = gltf
        .get("bufferViews")?
        .as_array()?
        .get(acc.get("bufferView")?.as_u64()? as usize)?;
    let start = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize
        + acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let count = acc.get("count")?.as_u64()? as usize;
    let ctype = acc.get("componentType")?.as_u64()?;
    let stride = bv.get("byteStride").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let atype = acc.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let normalized = acc.get("normalized").and_then(|v| v.as_bool()).unwrap_or(false);
    if start >= bin.len() {
        return None;
    }
    Some(GlbAccessor {
        data: &bin[start..],
        count,
        ctype,
        stride,
        atype,
        normalized,
    })
}

fn read_f32_le(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn component_byte_size(ctype: u64) -> Option<usize> {
    match ctype {
        5120 | 5121 => Some(1), // BYTE (i8) | UNSIGNED_BYTE (u8)
        5122 | 5123 => Some(2), // SHORT (i16) | UNSIGNED_SHORT (u16)
        5125 | 5126 => Some(4), // UNSIGNED_INT (u32) | FLOAT (f32)
        _ => None,
    }
}

#[inline]
fn read_component_f32(b: &[u8], off: usize, ctype: u64, normalized: bool) -> f32 {
    match ctype {
        5126 => read_f32_le(b, off),
        5120 => {
            let v = b[off] as i8 as f32;
            if normalized { (v / 127.0).max(-1.0) } else { v }
        }
        5121 => {
            let v = b[off] as f32;
            if normalized { v / 255.0 } else { v }
        }
        5122 => {
            let v = i16::from_le_bytes([b[off], b[off + 1]]) as f32;
            if normalized { (v / 32767.0).max(-1.0) } else { v }
        }
        5123 => {
            let v = u16::from_le_bytes([b[off], b[off + 1]]) as f32;
            if normalized { v / 65535.0 } else { v }
        }
        5125 => u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]) as f32,
        _ => 0.0,
    }
}

fn read_scalars_f32(acc: &GlbAccessor<'_>) -> Vec<f32> {
    let Some(elem_sz) = component_byte_size(acc.ctype) else {
        return Vec::new();
    };
    let step = acc.stride.max(elem_sz);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let o = i * step;
        if o + elem_sz > acc.data.len() {
            break;
        }
        out.push(read_component_f32(acc.data, o, acc.ctype, acc.normalized));
    }
    out
}

fn read_vec2s_f32(acc: &GlbAccessor<'_>) -> Vec<[f32; 2]> {
    let Some(elem_sz) = component_byte_size(acc.ctype) else {
        return Vec::new();
    };
    let min_sz = elem_sz * 2;
    let step = acc.stride.max(min_sz);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let o = i * step;
        if o + min_sz > acc.data.len() {
            break;
        }
        out.push([
            read_component_f32(acc.data, o, acc.ctype, acc.normalized),
            read_component_f32(acc.data, o + elem_sz, acc.ctype, acc.normalized),
        ]);
    }
    out
}

fn read_vec3s_f32(acc: &GlbAccessor<'_>) -> Vec<[f32; 3]> {
    let Some(elem_sz) = component_byte_size(acc.ctype) else {
        return Vec::new();
    };
    let min_sz = elem_sz * 3;
    let step = acc.stride.max(min_sz);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let o = i * step;
        if o + min_sz > acc.data.len() {
            break;
        }
        out.push([
            read_component_f32(acc.data, o, acc.ctype, acc.normalized),
            read_component_f32(acc.data, o + elem_sz, acc.ctype, acc.normalized),
            read_component_f32(acc.data, o + elem_sz * 2, acc.ctype, acc.normalized),
        ]);
    }
    out
}

fn read_vec4s_f32(acc: &GlbAccessor<'_>) -> Vec<[f32; 4]> {
    let Some(elem_sz) = component_byte_size(acc.ctype) else {
        return Vec::new();
    };
    let min_sz = elem_sz * 4;
    let step = acc.stride.max(min_sz);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let o = i * step;
        if o + min_sz > acc.data.len() {
            break;
        }
        out.push([
            read_component_f32(acc.data, o, acc.ctype, acc.normalized),
            read_component_f32(acc.data, o + elem_sz, acc.ctype, acc.normalized),
            read_component_f32(acc.data, o + elem_sz * 2, acc.ctype, acc.normalized),
            read_component_f32(acc.data, o + elem_sz * 3, acc.ctype, acc.normalized),
        ]);
    }
    out
}

fn read_mat4s_f32(acc: &GlbAccessor<'_>) -> Vec<Mat4> {
    if acc.ctype != 5126 {
        return Vec::new();
    }
    let step = acc.stride.max(64);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let o = i * step;
        if o + 64 > acc.data.len() {
            break;
        }
        let mut m = [0.0f32; 16];
        for k in 0..16 {
            m[k] = read_f32_le(acc.data, o + k * 4);
        }
        out.push(Mat4 { m });
    }
    out
}

fn read_joints(acc: &GlbAccessor<'_>) -> Vec<[u16; 4]> {
    let mut out = Vec::with_capacity(acc.count);
    match acc.ctype {
        5121 => {
            let step = acc.stride.max(4);
            for i in 0..acc.count {
                let o = i * step;
                if o + 4 > acc.data.len() {
                    break;
                }
                out.push([
                    acc.data[o] as u16,
                    acc.data[o + 1] as u16,
                    acc.data[o + 2] as u16,
                    acc.data[o + 3] as u16,
                ]);
            }
        }
        5123 => {
            let step = acc.stride.max(8);
            for i in 0..acc.count {
                let o = i * step;
                if o + 8 > acc.data.len() {
                    break;
                }
                out.push([
                    u16::from_le_bytes([acc.data[o], acc.data[o + 1]]),
                    u16::from_le_bytes([acc.data[o + 2], acc.data[o + 3]]),
                    u16::from_le_bytes([acc.data[o + 4], acc.data[o + 5]]),
                    u16::from_le_bytes([acc.data[o + 6], acc.data[o + 7]]),
                ]);
            }
        }
        _ => {}
    }
    out
}

fn read_weights(acc: &GlbAccessor<'_>) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(acc.count);
    match acc.ctype {
        5126 => {
            let step = acc.stride.max(16);
            for i in 0..acc.count {
                let o = i * step;
                if o + 16 > acc.data.len() {
                    break;
                }
                out.push([
                    read_f32_le(acc.data, o),
                    read_f32_le(acc.data, o + 4),
                    read_f32_le(acc.data, o + 8),
                    read_f32_le(acc.data, o + 12),
                ]);
            }
        }
        5121 => {
            let step = acc.stride.max(4);
            for i in 0..acc.count {
                let o = i * step;
                if o + 4 > acc.data.len() {
                    break;
                }
                out.push([
                    acc.data[o] as f32 / 255.0,
                    acc.data[o + 1] as f32 / 255.0,
                    acc.data[o + 2] as f32 / 255.0,
                    acc.data[o + 3] as f32 / 255.0,
                ]);
            }
        }
        5123 => {
            let step = acc.stride.max(8);
            for i in 0..acc.count {
                let o = i * step;
                if o + 8 > acc.data.len() {
                    break;
                }
                out.push([
                    u16::from_le_bytes([acc.data[o], acc.data[o + 1]]) as f32 / 65535.0,
                    u16::from_le_bytes([acc.data[o + 2], acc.data[o + 3]]) as f32 / 65535.0,
                    u16::from_le_bytes([acc.data[o + 4], acc.data[o + 5]]) as f32 / 65535.0,
                    u16::from_le_bytes([acc.data[o + 6], acc.data[o + 7]]) as f32 / 65535.0,
                ]);
            }
        }
        _ => {}
    }
    for w in &mut out {
        let s = w[0] + w[1] + w[2] + w[3];
        if s > 1e-6 {
            w[0] /= s;
            w[1] /= s;
            w[2] /= s;
            w[3] /= s;
        } else {
            *w = [1.0, 0.0, 0.0, 0.0];
        }
    }
    out
}

fn transform_mesh_by_mat(mesh: &mut Mesh, wm: Mat4) {
    // Rescale upper 3x3 before computing cofactor so KHR_mesh_quantization tiny scales
    // (e.g. 1/32767 ~ 3e-5) never underflow cofactor^2 < 1e-8 in Vec3::norm().
    let mut upper_max = 0.0f32;
    for &idx in &[0, 1, 2, 4, 5, 6, 8, 9, 10] {
        upper_max = upper_max.max(wm.m[idx].abs());
    }
    let norm_wm = if upper_max > 0.0 && (upper_max < 1e-2 || upper_max > 1e2) {
        let inv = 1.0 / upper_max;
        let mut m = wm.m;
        for &idx in &[0, 1, 2, 4, 5, 6, 8, 9, 10] {
            m[idx] *= inv;
        }
        Mat4 { m }
    } else {
        wm
    };
    let nm = norm_wm.normal_matrix();
    for p in &mut mesh.positions {
        let wp = wm.transform_point(Vec3::from_arr(*p));
        *p = wp.to_arr();
    }
    for n in &mut mesh.normals {
        let wn = Mat4::transform_normal_with(&nm, Vec3::from_arr(*n));
        *n = wn.to_arr();
    }
}

pub fn import_glb_scene(bytes: &[u8], prefix: &str, scale: f32) -> Result<ImportedGlbScene, String> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("invalid GLB magic header".into());
    }
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    if 20 + json_len > bytes.len() {
        return Err("truncated GLB JSON chunk".into());
    }
    let gltf: serde_json::Value = serde_json::from_slice(&bytes[20..20 + json_len])
        .map_err(|e| format!("GLB JSON parse error: {}", e))?;

    let bin_hdr = 20 + json_len;
    let bin: &[u8] = if bin_hdr + 8 <= bytes.len() && &bytes[bin_hdr + 4..bin_hdr + 8] == b"BIN\0" {
        let blen = u32::from_le_bytes([
            bytes[bin_hdr],
            bytes[bin_hdr + 1],
            bytes[bin_hdr + 2],
            bytes[bin_hdr + 3],
        ]) as usize;
        let start = bin_hdr + 8;
        &bytes[start..(start + blen).min(bytes.len())]
    } else {
        return Err("GLB missing BIN chunk".into());
    };

    let scale = if scale.is_finite() && scale > 1e-5 { scale } else { 1.0 };
    let scale_mat = Mat4::from_trs([0.0; 3], [0.0; 3], [scale; 3]);

    // 1. Parse PBR Materials
    let mut materials = Vec::new();
    if let Some(mats_json) = gltf.get("materials").and_then(|v| v.as_array()) {
        for (mi, m) in mats_json.iter().enumerate() {
            let raw_name = m.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let name = format!("{}_{}", prefix, sanitize_ident(raw_name, &format!("mat_{}", mi)));
            let pbr = m.get("pbrMetallicRoughness");
            let base = pbr
                .and_then(|p| p.get("baseColorFactor"))
                .and_then(|v| v.as_array())
                .filter(|a| a.len() >= 3)
                .map(|a| [
                    a[0].as_f64().unwrap_or(0.75) as f32,
                    a[1].as_f64().unwrap_or(0.75) as f32,
                    a[2].as_f64().unwrap_or(0.75) as f32,
                    a.get(3).and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                ])
                .unwrap_or([0.75, 0.75, 0.75, 1.0]);
            let metallic = pbr
                .and_then(|p| p.get("metallicFactor"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;
            let roughness = pbr
                .and_then(|p| p.get("roughnessFactor"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.55) as f32;
            let em_arr = m
                .get("emissiveFactor")
                .and_then(|v| v.as_array())
                .filter(|a| a.len() >= 3)
                .map(|a| [
                    a[0].as_f64().unwrap_or(0.0) as f32,
                    a[1].as_f64().unwrap_or(0.0) as f32,
                    a[2].as_f64().unwrap_or(0.0) as f32,
                ])
                .unwrap_or([0.0, 0.0, 0.0]);
            let em_peak = em_arr[0].max(em_arr[1]).max(em_arr[2]);
            let (emissive_hex, emissive_intensity) = if em_peak > 0.005 {
                let norm = [em_arr[0] / em_peak.max(1.0), em_arr[1] / em_peak.max(1.0), em_arr[2] / em_peak.max(1.0)];
                (lin_rgb_to_hex(norm), em_peak.max(1.0))
            } else {
                ("#000000".into(), 0.0)
            };
            let alpha_mode = m.get("alphaMode").and_then(|v| v.as_str()).unwrap_or("OPAQUE");
            let blend = if alpha_mode == "BLEND" || base[3] < 0.99 {
                "alpha".to_string()
            } else {
                "opaque".to_string()
            };
            materials.push(ImportedGlbMaterial {
                name,
                color_hex: lin_rgb_to_hex([base[0], base[1], base[2]]),
                roughness: roughness.clamp(0.02, 1.0),
                metallic: metallic.clamp(0.0, 1.0),
                emissive_hex,
                emissive_intensity,
                opacity: base[3].clamp(0.0, 1.0),
                blend,
            });
        }
    }

    // 2. Node Hierarchy & World Matrices
    let nodes = gltf.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let n_nodes = nodes.len();
    let mut node_parent: Vec<Option<usize>> = vec![None; n_nodes];
    let mut node_children: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    for (i, n) in nodes.iter().enumerate() {
        if let Some(ch) = n.get("children").and_then(|v| v.as_array()) {
            for c in ch {
                if let Some(ci) = c.as_u64().map(|x| x as usize) {
                    if ci < n_nodes {
                        node_parent[ci] = Some(i);
                        node_children[i].push(ci);
                    }
                }
            }
        }
    }
    let mut node_world: Vec<Mat4> = vec![Mat4::identity(); n_nodes];
    fn compute_world(
        ni: usize,
        parent_m: Mat4,
        nodes: &[serde_json::Value],
        children: &[Vec<usize>],
        out: &mut [Mat4],
        depth: usize,
    ) {
        if depth > 64 || ni >= nodes.len() {
            return;
        }
        let wm = parent_m.mul(node_local_mat(&nodes[ni]));
        out[ni] = wm;
        for &c in &children[ni] {
            compute_world(c, wm, nodes, children, out, depth + 1);
        }
    }
    for i in 0..n_nodes {
        if node_parent[i].is_none() {
            compute_world(i, Mat4::identity(), &nodes, &node_children, &mut node_world, 0);
        }
    }

    // 3. Parse Skins -> Native RigDef
    let mut rigs: Vec<RigDef> = Vec::new();
    // Map glTF node_idx -> (rig_id, bone_name, rest_local_t, rest_local_q)
    let mut joint_target_map: HashMap<usize, (String, String, [f32; 3], [f32; 4])> = HashMap::new();
    if let Some(skins_json) = gltf.get("skins").and_then(|v| v.as_array()) {
        for (si, skin) in skins_json.iter().enumerate() {
            let Some(joints_arr) = skin.get("joints").and_then(|v| v.as_array()) else {
                continue;
            };
            let joint_nodes: Vec<usize> = joints_arr
                .iter()
                .filter_map(|v| v.as_u64().map(|x| x as usize))
                .filter(|&ni| ni < n_nodes)
                .collect();
            if joint_nodes.is_empty() {
                continue;
            }
            let ibms: Vec<Mat4> = skin
                .get("inverseBindMatrices")
                .and_then(|v| v.as_u64())
                .and_then(|idx| read_accessor(&gltf, bin, idx as usize))
                .map(|acc| read_mat4s_f32(&acc))
                .unwrap_or_default();

            let rig_id = if si == 0 {
                format!("{}_rig", prefix)
            } else {
                format!("{}_rig_{}", prefix, si)
            };

            let mut node_to_jidx: HashMap<usize, usize> = HashMap::new();
            for (ji, &ni) in joint_nodes.iter().enumerate() {
                node_to_jidx.insert(ni, ji);
            }

            let mut bone_names: Vec<String> = Vec::with_capacity(joint_nodes.len());
            let mut used_names: HashSet<String> = HashSet::new();
            for (ji, &ni) in joint_nodes.iter().enumerate() {
                let raw = nodes[ni].get("name").and_then(|v| v.as_str()).unwrap_or("");
                let base = sanitize_ident(raw, &format!("bone_{}", ji));
                let mut cand = base.clone();
                let mut suffix = 2usize;
                while !used_names.insert(cand.clone()) {
                    cand = format!("{}_{}", base, suffix);
                    suffix += 1;
                }
                bone_names.push(cand);
            }

            // World-space bind head positions
            let mut heads: Vec<[f32; 3]> = Vec::with_capacity(joint_nodes.len());
            for (ji, &ni) in joint_nodes.iter().enumerate() {
                let bind_m = if let Some(&ibm) = ibms.get(ji) {
                    ibm.inverse()
                } else {
                    node_world[ni]
                };
                let p = scale_mat.transform_point(Vec3::new(bind_m.m[12], bind_m.m[13], bind_m.m[14]));
                heads.push(p.to_arr());
            }

            // Parent joint index (walk up node_parent until a node in the skin is found)
            let mut parent_jidx: Vec<Option<usize>> = vec![None; joint_nodes.len()];
            let mut child_jidxs: Vec<Vec<usize>> = vec![Vec::new(); joint_nodes.len()];
            for (ji, &ni) in joint_nodes.iter().enumerate() {
                let mut cur = node_parent[ni];
                while let Some(pn) = cur {
                    if let Some(&pji) = node_to_jidx.get(&pn) {
                        parent_jidx[ji] = Some(pji);
                        child_jidxs[pji].push(ji);
                        break;
                    }
                    cur = node_parent[pn];
                }
            }

            let mut bones: Vec<BoneDef> = Vec::with_capacity(joint_nodes.len());
            for ji in 0..joint_nodes.len() {
                let h = Vec3::from_arr(heads[ji]);
                let tail_v = if !child_jidxs[ji].is_empty() {
                    let mut avg = Vec3::ZERO;
                    for &cji in &child_jidxs[ji] {
                        avg = avg + Vec3::from_arr(heads[cji]);
                    }
                    let t = avg * (1.0 / child_jidxs[ji].len() as f32);
                    if (t - h).len() > 1e-4 { t } else { h + Vec3::new(0.0, 0.12 * scale, 0.0) }
                } else if let Some(pji) = parent_jidx[ji] {
                    let d = h - Vec3::from_arr(heads[pji]);
                    let l = d.len();
                    if l > 1e-4 {
                        h + d * ((0.12 * scale).min(l * 0.6) / l)
                    } else {
                        h + Vec3::new(0.0, 0.12 * scale, 0.0)
                    }
                } else {
                    h + Vec3::new(0.0, 0.15 * scale, 0.0)
                };
                let (lt, lq, _) = node_local_trs(&nodes[joint_nodes[ji]]);
                joint_target_map.insert(joint_nodes[ji], (rig_id.clone(), bone_names[ji].clone(), lt, lq));
                bones.push(BoneDef {
                    name: bone_names[ji].clone(),
                    parent: parent_jidx[ji].map(|p| bone_names[p].clone()),
                    head: h.to_arr(),
                    tail: tail_v.to_arr(),
                    rot: [0.0; 3],
                    pos_offset: [0.0; 3],
                    scale: [1.0, 1.0, 1.0],
                });
            }

            rigs.push(RigDef {
                id: rig_id,
                origin: [0.0; 3],
                bones,
                bindings: Vec::new(),
                smooth_power: 2.8,
                skin_mode: "dqs".into(),
                ik_chains: Vec::new(),
                springs: Vec::new(),
                look_ats: Vec::new(),
                weight_overrides: HashMap::new(),
            });
        }
    }

    // 4. Parse Meshes & Primitives per Node (preserving JOINTS_0, WEIGHTS_0, material)
    let meshes_json = gltf.get("meshes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut objects: Vec<ImportedGlbObject> = Vec::new();
    let mut node_to_obj_id: HashMap<usize, (String, [f32; 3], [f32; 4])> = HashMap::new();
    let mut used_obj_ids: HashSet<String> = HashSet::new();

    let parse_prim = |prim: &serde_json::Value| -> Option<(Mesh, Option<usize>, Vec<[u16; 4]>, Vec<[f32; 4]>)> {
        let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
        if mode != 4 && mode != 5 && mode != 6 {
            return None;
        }
        let attrs = prim.get("attributes")?;
        let pos_acc = attrs.get("POSITION")?.as_u64()? as usize;
        let pacc = read_accessor(&gltf, bin, pos_acc)?;
        let positions = read_vec3s_f32(&pacc);
        if positions.is_empty() {
            return None;
        }
        let vc = positions.len();
        let mut mesh = Mesh::new();
        mesh.positions = positions;
        mesh.normals = vec![[0.0, 1.0, 0.0]; vc];
        mesh.uvs = vec![[0.0, 0.0]; vc];

        let mut has_normals = false;
        if let Some(na) = attrs.get("NORMAL").and_then(|v| v.as_u64()) {
            if let Some(nacc) = read_accessor(&gltf, bin, na as usize) {
                let ns = read_vec3s_f32(&nacc);
                for (i, n) in ns.into_iter().take(vc).enumerate() {
                    let nv = Vec3::from_arr(n);
                    mesh.normals[i] = if nv.len_sq() > 1e-10 { nv.norm().to_arr() } else { [0.0, 1.0, 0.0] };
                    has_normals = true;
                }
            }
        }
        if let Some(ua) = attrs.get("TEXCOORD_0").and_then(|v| v.as_u64()) {
            if let Some(uacc) = read_accessor(&gltf, bin, ua as usize) {
                let uvs = read_vec2s_f32(&uacc);
                for (i, uv) in uvs.into_iter().take(vc).enumerate() {
                    mesh.uvs[i] = uv;
                }
            }
        }
        if let Some(ca) = attrs.get("COLOR_0").and_then(|v| v.as_u64()) {
            if let Some(cacc) = read_accessor(&gltf, bin, ca as usize) {
                let comps: usize = if cacc.atype == "VEC3" { 3 } else { 4 };
                let elem_sz: usize = match cacc.ctype { 5121 => 1, 5123 => 2, 5126 => 4, _ => 0 };
                if elem_sz > 0 {
                    let min_step = comps * elem_sz;
                    let step = cacc.stride.max(min_step);
                    mesh.colors = vec![[1.0, 1.0, 1.0, 1.0]; vc];
                    for i in 0..cacc.count.min(vc) {
                        let o = i * step;
                        if o + min_step > cacc.data.len() { break; }
                        let mut col = [1.0f32; 4];
                        for k in 0..comps {
                            let ko = o + k * elem_sz;
                            col[k] = match cacc.ctype {
                                5121 => cacc.data[ko] as f32 / 255.0,
                                5123 => u16::from_le_bytes([cacc.data[ko], cacc.data[ko + 1]]) as f32 / 65535.0,
                                5126 => read_f32_le(cacc.data, ko),
                                _ => 1.0,
                            };
                        }
                        mesh.colors[i] = col;
                    }
                }
            }
        }
        let joints = attrs
            .get("JOINTS_0")
            .and_then(|v| v.as_u64())
            .and_then(|idx| read_accessor(&gltf, bin, idx as usize))
            .map(|a| read_joints(&a))
            .unwrap_or_default();
        let weights = attrs
            .get("WEIGHTS_0")
            .and_then(|v| v.as_u64())
            .and_then(|idx| read_accessor(&gltf, bin, idx as usize))
            .map(|a| read_weights(&a))
            .unwrap_or_default();

        let mut raw_idx: Vec<u32> = Vec::new();
        if let Some(ia) = prim.get("indices").and_then(|v| v.as_u64()) {
            if let Some(iacc) = read_accessor(&gltf, bin, ia as usize) {
                raw_idx.reserve(iacc.count);
                for k in 0..iacc.count {
                    let idx = match iacc.ctype {
                        5121 if k < iacc.data.len() => iacc.data[k] as u32,
                        5123 if k * 2 + 2 <= iacc.data.len() => u16::from_le_bytes([iacc.data[k * 2], iacc.data[k * 2 + 1]]) as u32,
                        5125 if k * 4 + 4 <= iacc.data.len() => u32::from_le_bytes([iacc.data[k * 4], iacc.data[k * 4 + 1], iacc.data[k * 4 + 2], iacc.data[k * 4 + 3]]),
                        _ => continue,
                    };
                    if (idx as usize) < vc {
                        raw_idx.push(idx);
                    }
                }
            }
        } else {
            raw_idx = (0..vc as u32).collect();
        }
        match mode {
            4 => mesh.indices.extend_from_slice(&raw_idx),
            5 => {
                for k in 0..raw_idx.len().saturating_sub(2) {
                    if k % 2 == 0 {
                        mesh.push_tri(raw_idx[k], raw_idx[k + 1], raw_idx[k + 2]);
                    } else {
                        mesh.push_tri(raw_idx[k], raw_idx[k + 2], raw_idx[k + 1]);
                    }
                }
            }
            6 => {
                for k in 1..raw_idx.len().saturating_sub(1) {
                    mesh.push_tri(raw_idx[0], raw_idx[k], raw_idx[k + 1]);
                }
            }
            _ => {}
        }
        if !has_normals && !mesh.indices.is_empty() {
            mesh.compute_smooth_normals();
        }
        let mat_idx = prim.get("material").and_then(|v| v.as_u64()).map(|x| x as usize);
        Some((mesh, mat_idx, joints, weights))
    };

    let mut mesh_node_visited = false;
    for (ni, node) in nodes.iter().enumerate() {
        let Some(mi) = node.get("mesh").and_then(|v| v.as_u64()).map(|x| x as usize) else {
            continue;
        };
        let Some(m_json) = meshes_json.get(mi) else {
            continue;
        };
        mesh_node_visited = true;
        let skin_idx = node
            .get("skin")
            .and_then(|v| v.as_u64())
            .map(|x| x as usize)
            .filter(|&si| si < rigs.len());
        let raw_node_name = node
            .get("name")
            .and_then(|v| v.as_str())
            .or_else(|| m_json.get("name").and_then(|v| v.as_str()))
            .unwrap_or("");
        let base_name = format!("{}_{}", prefix, sanitize_ident(raw_node_name, &format!("part_{}", ni)));
        let prims = m_json.get("primitives").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let multi_prim = prims.len() > 1;
        let wm = if skin_idx.is_some() {
            scale_mat
        } else {
            scale_mat.mul(node_world[ni])
        };
        let (lt, lq, _) = node_local_trs(node);

        for (pi, prim) in prims.iter().enumerate() {
            let Some((mut mesh, mat_idx, joints, weights)) = parse_prim(prim) else {
                continue;
            };
            transform_mesh_by_mat(&mut mesh, wm);
            let mut oid = if multi_prim {
                format!("{}_{}", base_name, pi)
            } else {
                base_name.clone()
            };
            let mut suf = 2usize;
            while !used_obj_ids.insert(oid.clone()) {
                oid = format!("{}_{}", base_name, suf);
                suf += 1;
            }
            if pi == 0 {
                node_to_obj_id.insert(ni, (oid.clone(), lt, lq));
            }
            if let Some(si) = skin_idx {
                if let Some(rig) = rigs.get_mut(si) {
                    rig.bindings.push(oid.clone());
                }
            }
            objects.push(ImportedGlbObject {
                name: oid,
                mesh,
                material_idx: mat_idx.filter(|&m| m < materials.len()),
                skin_idx,
                joints,
                weights,
            });
        }
    }

    if !mesh_node_visited {
        for (mi, m_json) in meshes_json.iter().enumerate() {
            let prims = m_json.get("primitives").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            for (pi, prim) in prims.iter().enumerate() {
                let Some((mut mesh, mat_idx, joints, weights)) = parse_prim(prim) else {
                    continue;
                };
                transform_mesh_by_mat(&mut mesh, scale_mat);
                let oid = format!("{}_mesh_{}_{}", prefix, mi, pi);
                objects.push(ImportedGlbObject {
                    name: oid,
                    mesh,
                    material_idx: mat_idx.filter(|&m| m < materials.len()),
                    skin_idx: None,
                    joints,
                    weights,
                });
            }
        }
    }

    if objects.is_empty() {
        return Err("GLB contained no valid mesh geometry".into());
    }

    // 5. Parse Animations -> Native AnimClip tracks
    let mut clips: Vec<AnimClip> = Vec::new();
    if let Some(anims_json) = gltf.get("animations").and_then(|v| v.as_array()) {
        for (ai, anim) in anims_json.iter().enumerate() {
            let raw_name = anim.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let clip_name = sanitize_ident(raw_name, &format!("{}_clip_{}", prefix, ai));
            let Some(samplers) = anim.get("samplers").and_then(|v| v.as_array()) else {
                continue;
            };
            let Some(channels) = anim.get("channels").and_then(|v| v.as_array()) else {
                continue;
            };
            let mut tracks: Vec<AnimTrack> = Vec::new();
            let mut max_time = 0.1f32;

            for ch in channels {
                let Some(s_idx) = ch.get("sampler").and_then(|v| v.as_u64()).map(|x| x as usize) else {
                    continue;
                };
                let Some(sampler) = samplers.get(s_idx) else {
                    continue;
                };
                let Some(target) = ch.get("target") else {
                    continue;
                };
                let Some(node_idx) = target.get("node").and_then(|v| v.as_u64()).map(|x| x as usize) else {
                    continue;
                };
                let Some(path) = target.get("path").and_then(|v| v.as_str()) else {
                    continue;
                };
                let (track_target, rest_t, rest_q) = if let Some((rid, bname, rt, rq)) = joint_target_map.get(&node_idx) {
                    (format!("{}:{}", rid, bname), *rt, *rq)
                } else if let Some((oid, rt, rq)) = node_to_obj_id.get(&node_idx) {
                    (oid.clone(), *rt, *rq)
                } else {
                    continue;
                };

                let Some(in_acc_idx) = sampler.get("input").and_then(|v| v.as_u64()).map(|x| x as usize) else {
                    continue;
                };
                let Some(out_acc_idx) = sampler.get("output").and_then(|v| v.as_u64()).map(|x| x as usize) else {
                    continue;
                };
                let Some(in_acc) = read_accessor(&gltf, bin, in_acc_idx) else { continue; };
                let Some(out_acc) = read_accessor(&gltf, bin, out_acc_idx) else { continue; };
                let times = read_scalars_f32(&in_acc);
                if times.is_empty() {
                    continue;
                }
                let interp = sampler.get("interpolation").and_then(|v| v.as_str()).unwrap_or("LINEAR");
                let is_cubic = interp == "CUBICSPLINE";
                let ease = if interp == "STEP" { "step" } else { "linear" };

                let prop = match path {
                    "rotation" => "rot",
                    "translation" => "pos",
                    "scale" => "scale",
                    _ => continue,
                };

                let mut keys: Vec<Keyframe> = Vec::with_capacity(times.len());
                if path == "rotation" {
                    let vals = read_vec4s_f32(&out_acc);
                    let rest_inv = quat_conj(rest_q);
                    for (k, &t) in times.iter().enumerate() {
                        let vi = if is_cubic { k * 3 + 1 } else { k };
                        let Some(&q) = vals.get(vi) else { break; };
                        let rel_q = quat_norm(quat_mul(rest_inv, quat_norm(q)));
                        let euler = quat_to_euler_deg(rel_q);
                        max_time = max_time.max(t);
                        keys.push(Keyframe {
                            time: t.max(0.0),
                            value: euler,
                            ease: ease.into(),
                            tangents: None,
                        });
                    }
                } else {
                    let vals = read_vec3s_f32(&out_acc);
                    for (k, &t) in times.iter().enumerate() {
                        let vi = if is_cubic { k * 3 + 1 } else { k };
                        let Some(&v) = vals.get(vi) else { break; };
                        let out_v = if path == "translation" {
                            [
                                (v[0] - rest_t[0]) * scale,
                                (v[1] - rest_t[1]) * scale,
                                (v[2] - rest_t[2]) * scale,
                            ]
                        } else {
                            v
                        };
                        max_time = max_time.max(t);
                        keys.push(Keyframe {
                            time: t.max(0.0),
                            value: out_v,
                            ease: ease.into(),
                            tangents: None,
                        });
                    }
                }
                if !keys.is_empty() {
                    tracks.push(AnimTrack {
                        target: track_target,
                        prop: prop.into(),
                        keys,
                    });
                }
            }
            if !tracks.is_empty() {
                clips.push(AnimClip {
                    name: clip_name,
                    duration: max_time.max(0.1),
                    tracks,
                    events: Vec::new(),
                    hitstops: Vec::new(),
                });
            }
        }
    }

    Ok(ImportedGlbScene {
        objects,
        materials,
        rigs,
        clips,
    })
}
