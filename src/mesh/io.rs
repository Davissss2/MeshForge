use std::collections::HashMap;
use crate::math::{Vec2, Vec3};
use super::Mesh;

impl Mesh {
    // Parse external Wavefront .OBJ file (deduplicates shared (v, vt, vn) corners for smooth normals & 3-6x smaller meshes)
    pub fn from_obj(content: &str) -> Self {
        let mut raw_v: Vec<[f32; 3]> = Vec::new();
        let mut raw_vt: Vec<[f32; 2]> = Vec::new();
        let mut raw_vn: Vec<[f32; 3]> = Vec::new();
        let mut corner_map: HashMap<(usize, usize, usize), u32> = HashMap::new();
        let mut m = Mesh::new();

        for line in content.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') { continue; }
            let mut parts = l.split_whitespace();
            match parts.next() {
                Some("v") => {
                    let x = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let y = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let z = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    raw_v.push([x, y, z]);
                }
                Some("vt") => {
                    let u = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let v = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    raw_vt.push([u, v]);
                }
                Some("vn") => {
                    let x = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let y = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
                    let z = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    raw_vn.push([x, y, z]);
                }
                Some("f") => {
                    let mut fverts = Vec::with_capacity(4);
                    for tok in parts {
                        let mut comps = tok.split('/');
                        let vi: isize = comps.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        let ti: isize = comps.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        let ni: isize = comps.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        let v_idx = if vi < 0 { (raw_v.len() as isize + vi).max(0) as usize } else { (vi - 1).max(0) as usize };
                        let t_idx = if ti == 0 {
                            usize::MAX
                        } else if ti < 0 {
                            (raw_vt.len() as isize + ti).max(0) as usize
                        } else {
                            (ti - 1).max(0) as usize
                        };
                        let n_idx = if ni == 0 {
                            usize::MAX
                        } else if ni < 0 {
                            (raw_vn.len() as isize + ni).max(0) as usize
                        } else {
                            (ni - 1).max(0) as usize
                        };
                        let idx = *corner_map.entry((v_idx, t_idx, n_idx)).or_insert_with(|| {
                            let p = raw_v.get(v_idx).copied().unwrap_or([0.0; 3]);
                            let uv = if t_idx != usize::MAX { raw_vt.get(t_idx).copied().unwrap_or([0.0, 0.0]) } else { [0.0, 0.0] };
                            let n = if n_idx != usize::MAX { raw_vn.get(n_idx).copied().unwrap_or([0.0, 1.0, 0.0]) } else { [0.0, 1.0, 0.0] };
                            m.push_vert(Vec3::from_arr(p), Vec3::from_arr(n), Vec2::new(uv[0], uv[1]))
                        });
                        fverts.push(idx);
                    }
                    for i in 1..fverts.len().saturating_sub(1) {
                        m.push_tri(fverts[0], fverts[i], fverts[i + 1]);
                    }
                }
                _ => {}
            }
        }
        if raw_vn.is_empty() {
            m.compute_smooth_normals();
        }
        if raw_vt.is_empty() {
            m.project_uv("box", 1.0);
        }
        m
    }

    // Zero-dependency glTF 2.0 Binary (`.glb`) Importer (Meshy / Tripo3D / Sketchfab / Mixamo)
    pub fn from_glb(bytes: &[u8]) -> Result<Mesh, String> {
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
            let blen = u32::from_le_bytes([bytes[bin_hdr], bytes[bin_hdr + 1], bytes[bin_hdr + 2], bytes[bin_hdr + 3]]) as usize;
            let start = bin_hdr + 8;
            &bytes[start..(start + blen).min(bytes.len())]
        } else {
            return Err("GLB missing BIN chunk".into());
        };

        let accessors = gltf.get("accessors").and_then(|v| v.as_array()).ok_or("GLB missing accessors")?;
        let bvs = gltf.get("bufferViews").and_then(|v| v.as_array()).ok_or("GLB missing bufferViews")?;
        let meshes = gltf.get("meshes").and_then(|v| v.as_array()).ok_or("GLB missing meshes")?;

        let read_acc = |acc_idx: usize| -> Option<(&[u8], usize, u64, usize)> {
            let acc = accessors.get(acc_idx)?;
            let bv = bvs.get(acc.get("bufferView")?.as_u64()? as usize)?;
            let start = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize
                + acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let count = acc.get("count")?.as_u64()? as usize;
            let ctype = acc.get("componentType")?.as_u64()?;
            let stride = bv.get("byteStride").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            if start >= bin.len() { return None; }
            Some((&bin[start..], count, ctype, stride))
        };

        let mut combined = Mesh::new();
        for m in meshes {
            let Some(prims) = m.get("primitives").and_then(|v| v.as_array()) else { continue };
            for prim in prims {
                let Some(attrs) = prim.get("attributes") else { continue };
                let Some(pos_acc) = attrs.get("POSITION").and_then(|v| v.as_u64()) else { continue };
                let Some((pb, vc, pct, ps)) = read_acc(pos_acc as usize) else { continue };
                if pct != 5126 || vc == 0 { continue; }
                let pstep = if ps >= 12 { ps } else { 12 };

                let mut sub = Mesh::new();
                for i in 0..vc {
                    let o = i * pstep;
                    if o + 12 > pb.len() { break; }
                    sub.positions.push([
                        f32::from_le_bytes([pb[o], pb[o+1], pb[o+2], pb[o+3]]),
                        f32::from_le_bytes([pb[o+4], pb[o+5], pb[o+6], pb[o+7]]),
                        f32::from_le_bytes([pb[o+8], pb[o+9], pb[o+10], pb[o+11]]),
                    ]);
                    sub.normals.push([0.0, 1.0, 0.0]);
                    sub.uvs.push([0.0, 0.0]);
                }
                if let Some(na) = attrs.get("NORMAL").and_then(|v| v.as_u64()) {
                    if let Some((nb, nc, 5126, ns)) = read_acc(na as usize) {
                        let step = if ns >= 12 { ns } else { 12 };
                        for i in 0..nc.min(sub.normals.len()) {
                            let o = i * step;
                            if o + 12 > nb.len() { break; }
                            sub.normals[i] = [
                                f32::from_le_bytes([nb[o], nb[o+1], nb[o+2], nb[o+3]]),
                                f32::from_le_bytes([nb[o+4], nb[o+5], nb[o+6], nb[o+7]]),
                                f32::from_le_bytes([nb[o+8], nb[o+9], nb[o+10], nb[o+11]]),
                            ];
                        }
                    }
                }
                if let Some(ua) = attrs.get("TEXCOORD_0").and_then(|v| v.as_u64()) {
                    if let Some((ub, uc, 5126, us)) = read_acc(ua as usize) {
                        let step = if us >= 8 { us } else { 8 };
                        for i in 0..uc.min(sub.uvs.len()) {
                            let o = i * step;
                            if o + 8 > ub.len() { break; }
                            sub.uvs[i] = [
                                f32::from_le_bytes([ub[o], ub[o+1], ub[o+2], ub[o+3]]),
                                f32::from_le_bytes([ub[o+4], ub[o+5], ub[o+6], ub[o+7]]),
                            ];
                        }
                    }
                }
                if let Some(ia) = prim.get("indices").and_then(|v| v.as_u64()) {
                    if let Some((ib, ic, ict, _)) = read_acc(ia as usize) {
                        for k in 0..ic {
                            let idx = match ict {
                                5121 if k < ib.len() => ib[k] as u32,
                                5123 if k * 2 + 2 <= ib.len() => u16::from_le_bytes([ib[k*2], ib[k*2+1]]) as u32,
                                5125 if k * 4 + 4 <= ib.len() => u32::from_le_bytes([ib[k*4], ib[k*4+1], ib[k*4+2], ib[k*4+3]]),
                                _ => continue,
                            };
                            if (idx as usize) < sub.positions.len() { sub.indices.push(idx); }
                        }
                    }
                } else {
                    for k in 0..sub.positions.len() { sub.indices.push(k as u32); }
                }
                if attrs.get("NORMAL").is_none() { sub.compute_smooth_normals(); }
                if attrs.get("TEXCOORD_0").is_none() { sub.project_uv("box", 1.0); }
                combined.merge(&sub);
            }
        }
        if combined.positions.is_empty() {
            return Err("GLB contained no valid mesh primitives".into());
        }
        Ok(combined)
    }
}
