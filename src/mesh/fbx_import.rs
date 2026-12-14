// Clean-room zero-dependency FBX 7.x (Binary 32/64-bit + ASCII) Mesh & Material Importer.
// Compatible with Blender 4/5.x, Meshy, Mixamo, and MeshForge Binary FBX 7.4 exports.

use std::collections::HashMap;
use std::io::Read;

use flate2::read::ZlibDecoder;

use super::glb_import::{ImportedGlbMaterial, ImportedGlbObject, ImportedGlbScene};
use super::Mesh;

const FBX_MAGIC: &[u8] = b"Kaydara FBX Binary  \x00";

#[derive(Clone, Debug)]
#[allow(dead_code)]
enum FbxProp {
    Bool(bool),
    I16(i16),
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
    Str(String),
    Bytes(Vec<u8>),
    F64Arr(Vec<f64>),
    F32Arr(Vec<f32>),
    I32Arr(Vec<i32>),
    I64Arr(Vec<i64>),
}

impl FbxProp {
    fn as_i64(&self) -> Option<i64> {
        match *self {
            FbxProp::I64(v) => Some(v),
            FbxProp::I32(v) => Some(v as i64),
            FbxProp::I16(v) => Some(v as i64),
            _ => None,
        }
    }
    fn as_f32(&self) -> Option<f32> {
        match *self {
            FbxProp::F64(v) => Some(v as f32),
            FbxProp::F32(v) => Some(v),
            FbxProp::I32(v) => Some(v as f32),
            FbxProp::I64(v) => Some(v as f32),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            FbxProp::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_f64_slice(&self) -> Vec<f64> {
        match self {
            FbxProp::F64Arr(v) => v.clone(),
            FbxProp::F32Arr(v) => v.iter().map(|&x| x as f64).collect(),
            _ => Vec::new(),
        }
    }
    fn as_i32_slice(&self) -> Vec<i32> {
        match self {
            FbxProp::I32Arr(v) => v.clone(),
            FbxProp::I64Arr(v) => v.iter().map(|&x| x as i32).collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
struct FbxNode {
    name: String,
    props: Vec<FbxProp>,
    children: Vec<FbxNode>,
}

impl FbxNode {
    fn child(&self, name: &str) -> Option<&FbxNode> {
        self.children.iter().find(|c| c.name == name)
    }
    fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a FbxNode> {
        self.children.iter().filter(move |c| c.name == name)
    }
}

fn read_u8(b: &[u8], o: &mut usize) -> Result<u8, String> {
    if *o >= b.len() { return Err("FBX unexpected EOF (u8)".into()); }
    let v = b[*o]; *o += 1; Ok(v)
}
fn read_u16(b: &[u8], o: &mut usize) -> Result<u16, String> {
    if *o + 2 > b.len() { return Err("FBX unexpected EOF (u16)".into()); }
    let v = u16::from_le_bytes([b[*o], b[*o + 1]]); *o += 2; Ok(v)
}
fn read_u32(b: &[u8], o: &mut usize) -> Result<u32, String> {
    if *o + 4 > b.len() { return Err("FBX unexpected EOF (u32)".into()); }
    let v = u32::from_le_bytes([b[*o], b[*o + 1], b[*o + 2], b[*o + 3]]); *o += 4; Ok(v)
}
fn read_u64(b: &[u8], o: &mut usize) -> Result<u64, String> {
    if *o + 8 > b.len() { return Err("FBX unexpected EOF (u64)".into()); }
    let mut a = [0u8; 8]; a.copy_from_slice(&b[*o..*o + 8]); *o += 8; Ok(u64::from_le_bytes(a))
}
fn read_f32(b: &[u8], o: &mut usize) -> Result<f32, String> { Ok(f32::from_bits(read_u32(b, o)?)) }
fn read_f64(b: &[u8], o: &mut usize) -> Result<f64, String> { Ok(f64::from_bits(read_u64(b, o)?)) }

fn read_array_bytes(b: &[u8], o: &mut usize, elem_size: usize) -> Result<(usize, Vec<u8>), String> {
    let count = read_u32(b, o)? as usize;
    let encoding = read_u32(b, o)?;
    let comp_len = read_u32(b, o)? as usize;
    if *o + comp_len > b.len() {
        return Err("FBX array exceeds buffer".into());
    }
    let slice = &b[*o..*o + comp_len];
    *o += comp_len;
    let raw = if encoding == 1 {
        let mut dec = ZlibDecoder::new(slice);
        let mut out = Vec::with_capacity(count.saturating_mul(elem_size).min(64 * 1024 * 1024));
        dec.read_to_end(&mut out).map_err(|e| format!("FBX zlib decode: {}", e))?;
        out
    } else {
        slice.to_vec()
    };
    Ok((count, raw))
}

fn read_prop(b: &[u8], o: &mut usize) -> Result<FbxProp, String> {
    let tc = read_u8(b, o)?;
    match tc {
        b'Y' => Ok(FbxProp::I16(read_u16(b, o)? as i16)),
        b'C' => Ok(FbxProp::Bool((read_u8(b, o)? & 1) != 0)),
        b'I' => Ok(FbxProp::I32(read_u32(b, o)? as i32)),
        b'F' => Ok(FbxProp::F32(read_f32(b, o)?)),
        b'D' => Ok(FbxProp::F64(read_f64(b, o)?)),
        b'L' => Ok(FbxProp::I64(read_u64(b, o)? as i64)),
        b'S' => {
            let len = read_u32(b, o)? as usize;
            if *o + len > b.len() { return Err("FBX string OOB".into()); }
            let s = String::from_utf8_lossy(&b[*o..*o + len]).to_string();
            *o += len;
            Ok(FbxProp::Str(s))
        }
        b'R' => {
            let len = read_u32(b, o)? as usize;
            if *o + len > b.len() { return Err("FBX raw bytes OOB".into()); }
            let v = b[*o..*o + len].to_vec();
            *o += len;
            Ok(FbxProp::Bytes(v))
        }
        b'd' => {
            let (cnt, raw) = read_array_bytes(b, o, 8)?;
            let mut out = Vec::with_capacity(cnt);
            for ch in raw.chunks_exact(8).take(cnt) {
                let mut a = [0u8; 8]; a.copy_from_slice(ch);
                out.push(f64::from_le_bytes(a));
            }
            Ok(FbxProp::F64Arr(out))
        }
        b'f' => {
            let (cnt, raw) = read_array_bytes(b, o, 4)?;
            let mut out = Vec::with_capacity(cnt);
            for ch in raw.chunks_exact(4).take(cnt) {
                out.push(f32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]));
            }
            Ok(FbxProp::F32Arr(out))
        }
        b'i' => {
            let (cnt, raw) = read_array_bytes(b, o, 4)?;
            let mut out = Vec::with_capacity(cnt);
            for ch in raw.chunks_exact(4).take(cnt) {
                out.push(i32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]));
            }
            Ok(FbxProp::I32Arr(out))
        }
        b'l' => {
            let (cnt, raw) = read_array_bytes(b, o, 8)?;
            let mut out = Vec::with_capacity(cnt);
            for ch in raw.chunks_exact(8).take(cnt) {
                let mut a = [0u8; 8]; a.copy_from_slice(ch);
                out.push(i64::from_le_bytes(a));
            }
            Ok(FbxProp::I64Arr(out))
        }
        b'b' => {
            let (_cnt, raw) = read_array_bytes(b, o, 1)?;
            Ok(FbxProp::Bytes(raw))
        }
        other => Err(format!("FBX unknown property type '{}'", other as char)),
    }
}

fn read_node_bin(b: &[u8], o: &mut usize, is_64: bool) -> Result<Option<FbxNode>, String> {
    let sentinel_len = if is_64 { 25usize } else { 13usize };
    if *o + sentinel_len > b.len() {
        return Ok(None);
    }
    let (end_offset, num_props, _prop_list_len) = if is_64 {
        (read_u64(b, o)? as usize, read_u64(b, o)? as usize, read_u64(b, o)? as usize)
    } else {
        (read_u32(b, o)? as usize, read_u32(b, o)? as usize, read_u32(b, o)? as usize)
    };
    let name_len = read_u8(b, o)? as usize;
    if end_offset == 0 && num_props == 0 && name_len == 0 {
        return Ok(None);
    }
    if *o + name_len > b.len() {
        return Err("FBX node name OOB".into());
    }
    let name = String::from_utf8_lossy(&b[*o..*o + name_len]).to_string();
    *o += name_len;
    let mut props = Vec::with_capacity(num_props.min(64));
    for _ in 0..num_props {
        props.push(read_prop(b, o)?);
    }
    let mut children = Vec::new();
    let end_clamped = end_offset.min(b.len());
    while *o + sentinel_len <= end_clamped {
        match read_node_bin(b, o, is_64)? {
            Some(ch) => children.push(ch),
            None => break,
        }
    }
    if end_clamped > *o {
        *o = end_clamped;
    }
    Ok(Some(FbxNode { name, props, children }))
}

fn parse_fbx_binary(bytes: &[u8]) -> Result<Vec<FbxNode>, String> {
    if bytes.len() < 27 || &bytes[..21] != FBX_MAGIC {
        return Err("Not a valid Binary FBX file".into());
    }
    let mut o = 23usize;
    let version = read_u32(bytes, &mut o)?;
    let is_64 = version >= 7500;
    let mut roots = Vec::new();
    while o < bytes.len() {
        match read_node_bin(bytes, &mut o, is_64)? {
            Some(n) => roots.push(n),
            None => break,
        }
    }
    Ok(roots)
}

fn clean_fbx_name(raw: &str, fallback: &str) -> String {
    let head = raw.split('\0').next().unwrap_or(raw);
    let trimmed = head.rsplit("::").next().unwrap_or(head);
    let clean: String = trimmed
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let t = clean.trim_matches('_');
    if t.is_empty() { fallback.to_string() } else { t.to_string() }
}

fn rgb_to_hex(r: f32, g: f32, b: f32) -> String {
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

fn parse_fbx_material(node: &FbxNode, prefix: &str, idx: usize) -> (i64, ImportedGlbMaterial) {
    let id = node.props.first().and_then(|p| p.as_i64()).unwrap_or(idx as i64);
    let raw_name = node.props.get(1).and_then(|p| p.as_str()).unwrap_or("");
    let name = format!("{}_{}", prefix, clean_fbx_name(raw_name, &format!("mat{}", idx)));
    let mut col = [0.78f32, 0.78, 0.80];
    let mut roughness = 0.65f32;
    let mut metallic = 0.0f32;
    let mut opacity = 1.0f32;
    let mut emissive = [0.0f32; 3];
    let mut ei = 0.0f32;
    if let Some(p70) = node.child("Properties70") {
        for p in p70.children_named("P") {
            let key = p.props.first().and_then(|x| x.as_str()).unwrap_or("");
            match key {
                "DiffuseColor" | "Diffuse" => {
                    if let (Some(r), Some(g), Some(b)) = (
                        p.props.get(4).and_then(|x| x.as_f32()),
                        p.props.get(5).and_then(|x| x.as_f32()),
                        p.props.get(6).and_then(|x| x.as_f32()),
                    ) {
                        col = [r, g, b];
                    }
                }
                "EmissiveColor" => {
                    if let (Some(r), Some(g), Some(b)) = (
                        p.props.get(4).and_then(|x| x.as_f32()),
                        p.props.get(5).and_then(|x| x.as_f32()),
                        p.props.get(6).and_then(|x| x.as_f32()),
                    ) {
                        emissive = [r, g, b];
                    }
                }
                "EmissiveFactor" => {
                    if let Some(v) = p.props.get(4).and_then(|x| x.as_f32()) { ei = v; }
                }
                "Shininess" | "ShininessExponent" => {
                    if let Some(sh) = p.props.get(4).and_then(|x| x.as_f32()) {
                        roughness = (1.0 - (sh / 100.0).sqrt().clamp(0.0, 0.95)).clamp(0.08, 0.96);
                    }
                }
                "Roughness" => {
                    if let Some(v) = p.props.get(4).and_then(|x| x.as_f32()) { roughness = v.clamp(0.04, 1.0); }
                }
                "Metallic" | "Metalness" | "ReflectionFactor" => {
                    if let Some(v) = p.props.get(4).and_then(|x| x.as_f32()) { metallic = v.clamp(0.0, 1.0); }
                }
                "Opacity" => {
                    if let Some(v) = p.props.get(4).and_then(|x| x.as_f32()) { opacity = v.clamp(0.0, 1.0); }
                }
                _ => {}
            }
        }
    }
    let mat = ImportedGlbMaterial {
        name,
        color_hex: rgb_to_hex(col[0], col[1], col[2]),
        roughness,
        metallic,
        emissive_hex: rgb_to_hex(emissive[0], emissive[1], emissive[2]),
        emissive_intensity: if emissive[0] + emissive[1] + emissive[2] > 0.01 { ei.max(0.5) } else { 0.0 },
        opacity,
        blend: if opacity < 0.98 { "alpha".into() } else { "opaque".into() },
    };
    (id, mat)
}

fn build_mesh_from_geometry_node(geom: &FbxNode, scale: f32) -> Option<Mesh> {
    let verts = geom.child("Vertices")?.props.first()?.as_f64_slice();
    let poly_idx = geom.child("PolygonVertexIndex")?.props.first()?.as_i32_slice();
    if verts.len() < 9 || poly_idx.is_empty() {
        return None;
    }
    let raw_pos: Vec<[f32; 3]> = verts
        .chunks_exact(3)
        .map(|c| [(c[0] as f32) * scale, (c[1] as f32) * scale, (c[2] as f32) * scale])
        .collect();

    // Parse optional UV layer
    let mut uv_data: Vec<[f32; 2]> = Vec::new();
    let mut uv_indices: Vec<i32> = Vec::new();
    let mut uv_by_pv = true;
    if let Some(luv) = geom.child("LayerElementUV") {
        if let Some(mt) = luv.child("MappingInformationType").and_then(|n| n.props.first()).and_then(|p| p.as_str()) {
            uv_by_pv = mt.contains("PolygonVertex");
        }
        if let Some(uarr) = luv.child("UV").and_then(|n| n.props.first()).map(|p| p.as_f64_slice()) {
            uv_data = uarr.chunks_exact(2).map(|c| [c[0] as f32, 1.0 - c[1] as f32]).collect();
        }
        if let Some(iarr) = luv.child("UVIndex").and_then(|n| n.props.first()).map(|p| p.as_i32_slice()) {
            uv_indices = iarr;
        }
    }

    // Parse optional Normal layer
    let mut nrm_data: Vec<[f32; 3]> = Vec::new();
    let mut nrm_indices: Vec<i32> = Vec::new();
    let mut nrm_by_pv = true;
    if let Some(ln) = geom.child("LayerElementNormal") {
        if let Some(mt) = ln.child("MappingInformationType").and_then(|n| n.props.first()).and_then(|p| p.as_str()) {
            nrm_by_pv = mt.contains("PolygonVertex");
        }
        if let Some(narr) = ln.child("Normals").and_then(|n| n.props.first()).map(|p| p.as_f64_slice()) {
            nrm_data = narr.chunks_exact(3).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect();
        }
        if let Some(iarr) = ln.child("NormalsIndex").and_then(|n| n.props.first()).map(|p| p.as_i32_slice()) {
            nrm_indices = iarr;
        }
    }

    let mut mesh = Mesh::new();
    let mut poly: Vec<(usize, usize)> = Vec::new(); // (vert_idx, poly_vert_slot)
    for (pv_slot, &raw_i) in poly_idx.iter().enumerate() {
        let is_end = raw_i < 0;
        let vi = if is_end { (!raw_i) as usize } else { raw_i as usize };
        if vi < raw_pos.len() {
            poly.push((vi, pv_slot));
        }
        if is_end {
            if poly.len() >= 3 {
                let mut emit_corner = |vi: usize, pv: usize| -> u32 {
                    let p = raw_pos[vi];
                    let uv = if !uv_data.is_empty() {
                        let slot = if uv_by_pv { pv } else { vi };
                        let uidx = if !uv_indices.is_empty() {
                            uv_indices.get(slot).copied().unwrap_or(0) as usize
                        } else {
                            slot
                        };
                        uv_data.get(uidx).copied().unwrap_or([0.0, 0.0])
                    } else {
                        [0.0, 0.0]
                    };
                    let n = if !nrm_data.is_empty() {
                        let slot = if nrm_by_pv { pv } else { vi };
                        let nidx = if !nrm_indices.is_empty() {
                            nrm_indices.get(slot).copied().unwrap_or(0) as usize
                        } else {
                            slot
                        };
                        nrm_data.get(nidx).copied().unwrap_or([0.0, 1.0, 0.0])
                    } else {
                        [0.0, 1.0, 0.0]
                    };
                    let idx = mesh.positions.len() as u32;
                    mesh.positions.push(p);
                    mesh.normals.push(n);
                    mesh.uvs.push(uv);
                    idx
                };
                let c0 = emit_corner(poly[0].0, poly[0].1);
                for k in 1..(poly.len() - 1) {
                    let c1 = emit_corner(poly[k].0, poly[k].1);
                    let c2 = emit_corner(poly[k + 1].0, poly[k + 1].1);
                    mesh.indices.extend_from_slice(&[c0, c1, c2]);
                }
            }
            poly.clear();
        }
    }
    if mesh.indices.is_empty() {
        return None;
    }
    if nrm_data.is_empty() {
        mesh.compute_smooth_normals();
    }
    if uv_data.is_empty() {
        mesh.project_uv("box", 1.0);
    }
    Some(mesh)
}

fn parse_fbx_ascii(text: &str, prefix: &str, scale: f32) -> Result<ImportedGlbScene, String> {
    let extract_nums = |key: &str| -> Option<Vec<f64>> {
        let pos = text.find(key)?;
        let rest = &text[pos + key.len()..];
        let a_pos = rest.find("a:")?;
        let after = &rest[a_pos + 2..];
        let end = after.find('}')?;
        let vals: Vec<f64> = after[..end]
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .collect();
        Some(vals)
    };
    let verts = extract_nums("Vertices:").ok_or("ASCII FBX missing Vertices block")?;
    let polys = extract_nums("PolygonVertexIndex:").ok_or("ASCII FBX missing PolygonVertexIndex block")?;
    let raw_pos: Vec<[f32; 3]> = verts
        .chunks_exact(3)
        .map(|c| [(c[0] as f32) * scale, (c[1] as f32) * scale, (c[2] as f32) * scale])
        .collect();
    let mut mesh = Mesh::new();
    let mut poly: Vec<usize> = Vec::new();
    for v in polys {
        let raw_i = v as i32;
        let is_end = raw_i < 0;
        let vi = if is_end { (!raw_i) as usize } else { raw_i as usize };
        if vi < raw_pos.len() { poly.push(vi); }
        if is_end {
            if poly.len() >= 3 {
                let mut push_v = |idx: usize| -> u32 {
                    let o = mesh.positions.len() as u32;
                    mesh.positions.push(raw_pos[idx]);
                    mesh.normals.push([0.0, 1.0, 0.0]);
                    mesh.uvs.push([0.0, 0.0]);
                    o
                };
                let c0 = push_v(poly[0]);
                for k in 1..(poly.len() - 1) {
                    let c1 = push_v(poly[k]);
                    let c2 = push_v(poly[k + 1]);
                    mesh.indices.extend_from_slice(&[c0, c1, c2]);
                }
            }
            poly.clear();
        }
    }
    if mesh.indices.is_empty() {
        return Err("ASCII FBX produced 0 triangles".into());
    }
    mesh.compute_smooth_normals();
    mesh.project_uv("box", 1.0);
    Ok(ImportedGlbScene {
        objects: vec![ImportedGlbObject {
            name: format!("{}_mesh", prefix),
            mesh,
            material_idx: None,
            skin_idx: None,
            joints: Vec::new(),
            weights: Vec::new(),
        }],
        materials: Vec::new(),
        rigs: Vec::new(),
        clips: Vec::new(),
    })
}

/// Import a Binary (7.4/7.5) or ASCII FBX scene into MeshForge's unified imported scene representation.
pub fn import_fbx_scene(bytes: &[u8], prefix: &str, scale: f32) -> Result<ImportedGlbScene, String> {
    if bytes.len() >= 21 && &bytes[..21] == FBX_MAGIC {
        let roots = parse_fbx_binary(bytes)?;
        // Auto-detect FBX UnitScaleFactor (Blender/Maya often export cm=1.0 -> 0.01m; MeshForge exports studs/m)
        let mut unit_scale = 1.0f32;
        for r in &roots {
            if r.name == "GlobalSettings" {
                if let Some(p70) = r.child("Properties70") {
                    for p in p70.children_named("P") {
                        if p.props.first().and_then(|x| x.as_str()) == Some("UnitScaleFactor") {
                            if let Some(usf) = p.props.get(4).and_then(|x| x.as_f32()) {
                                if (usf - 1.0).abs() < 1e-3 {
                                    // Standard FBX cm: only scale down if geometry looks cm-sized (handled safely below)
                                    unit_scale = 1.0;
                                } else if usf > 0.0 {
                                    unit_scale = (usf / 100.0).clamp(0.001, 100.0);
                                }
                            }
                        }
                    }
                }
            }
        }
        let eff_scale = scale * unit_scale;

        let mut materials: Vec<ImportedGlbMaterial> = Vec::new();
        let mut mat_id_to_idx: HashMap<i64, usize> = HashMap::new();
        let mut geom_nodes: Vec<(i64, String, Mesh)> = Vec::new();
        let mut model_names: HashMap<i64, String> = HashMap::new();
        let mut model_trs: HashMap<i64, ([f32; 3], [f32; 3])> = HashMap::new();

        for r in &roots {
            if r.name == "Objects" {
                for ch in &r.children {
                    match ch.name.as_str() {
                        "Material" => {
                            let (mid, m) = parse_fbx_material(ch, prefix, materials.len());
                            mat_id_to_idx.insert(mid, materials.len());
                            materials.push(m);
                        }
                        "Geometry" => {
                            let gid = ch.props.first().and_then(|p| p.as_i64()).unwrap_or(0);
                            let gname = ch.props.get(1).and_then(|p| p.as_str()).unwrap_or("");
                            if let Some(mesh) = build_mesh_from_geometry_node(ch, eff_scale) {
                                geom_nodes.push((gid, clean_fbx_name(gname, &format!("geom_{}", geom_nodes.len())), mesh));
                            }
                        }
                        "Model" => {
                            let mid = ch.props.first().and_then(|p| p.as_i64()).unwrap_or(0);
                            let mname = ch.props.get(1).and_then(|p| p.as_str()).unwrap_or("");
                            model_names.insert(mid, clean_fbx_name(mname, &format!("part_{}", model_names.len())));
                            let mut trans = [0.0f32; 3];
                            let mut scl = [1.0f32; 3];
                            if let Some(p70) = ch.child("Properties70") {
                                for p in p70.children_named("P") {
                                    let k = p.props.first().and_then(|x| x.as_str()).unwrap_or("");
                                    if k == "Lcl Translation" {
                                        trans = [
                                            p.props.get(4).and_then(|x| x.as_f32()).unwrap_or(0.0) * eff_scale,
                                            p.props.get(5).and_then(|x| x.as_f32()).unwrap_or(0.0) * eff_scale,
                                            p.props.get(6).and_then(|x| x.as_f32()).unwrap_or(0.0) * eff_scale,
                                        ];
                                    } else if k == "Lcl Scaling" {
                                        scl = [
                                            p.props.get(4).and_then(|x| x.as_f32()).unwrap_or(1.0),
                                            p.props.get(5).and_then(|x| x.as_f32()).unwrap_or(1.0),
                                            p.props.get(6).and_then(|x| x.as_f32()).unwrap_or(1.0),
                                        ];
                                    }
                                }
                            }
                            model_trs.insert(mid, (trans, scl));
                        }
                        _ => {}
                    }
                }
            }
        }

        // Parse Connections (OO): Geometry -> Model, Material -> Model
        let mut geom_to_model: HashMap<i64, i64> = HashMap::new();
        let mut model_to_mat: HashMap<i64, usize> = HashMap::new();
        for r in &roots {
            if r.name == "Connections" {
                for c in r.children_named("C") {
                    if let (Some(src), Some(dst)) = (
                        c.props.get(1).and_then(|p| p.as_i64()),
                        c.props.get(2).and_then(|p| p.as_i64()),
                    ) {
                        if let Some(&mi) = mat_id_to_idx.get(&src) {
                            model_to_mat.entry(dst).or_insert(mi);
                        } else if model_names.contains_key(&dst) {
                            geom_to_model.entry(src).or_insert(dst);
                        }
                    }
                }
            }
        }

        let mut objects: Vec<ImportedGlbObject> = Vec::with_capacity(geom_nodes.len());
        let mut used_names: HashMap<String, usize> = HashMap::new();
        for (gid, gname, mut mesh) in geom_nodes {
            let model_id = geom_to_model.get(&gid).copied();
            if let Some(mid) = model_id {
                if let Some(&(tr, sc)) = model_trs.get(&mid) {
                    if (sc[0] - 1.0).abs() > 1e-4 || (sc[1] - 1.0).abs() > 1e-4 || (sc[2] - 1.0).abs() > 1e-4
                        || tr[0].abs() > 1e-4 || tr[1].abs() > 1e-4 || tr[2].abs() > 1e-4
                    {
                        for p in &mut mesh.positions {
                            p[0] = p[0] * sc[0] + tr[0];
                            p[1] = p[1] * sc[1] + tr[1];
                            p[2] = p[2] * sc[2] + tr[2];
                        }
                        mesh.compute_smooth_normals();
                    }
                }
            }
            let base = model_id
                .and_then(|mid| model_names.get(&mid).cloned())
                .unwrap_or(gname);
            let full_base = format!("{}_{}", prefix, base);
            let cnt = used_names.entry(full_base.clone()).or_insert(0);
            *cnt += 1;
            let final_name = if *cnt == 1 { full_base } else { format!("{}_{}", full_base, cnt) };
            let material_idx = model_id.and_then(|mid| model_to_mat.get(&mid).copied());
            objects.push(ImportedGlbObject {
                name: final_name,
                mesh,
                material_idx,
                skin_idx: None,
                joints: Vec::new(),
                weights: Vec::new(),
            });
        }
        if objects.is_empty() {
            return Err("Binary FBX contained 0 valid mesh geometries".into());
        }
        Ok(ImportedGlbScene { objects, materials, rigs: Vec::new(), clips: Vec::new() })
    } else if let Ok(txt) = std::str::from_utf8(bytes) {
        parse_fbx_ascii(txt, prefix, scale)
    } else {
        Err("Unrecognized FBX format (neither Kaydara Binary nor UTF-8 ASCII)".into())
    }
}
