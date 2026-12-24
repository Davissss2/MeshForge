use std::collections::HashMap;
use crate::math::{mat4_from_tqs, Mat4, Vec2, Vec3};
use super::Mesh;

#[inline]
fn cross2d(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

#[inline]
fn point_in_tri_2d(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2], orient: f32) -> bool {
    let d2 = |u: [f32; 2], v: [f32; 2]| (u[0] - v[0]) * (u[0] - v[0]) + (u[1] - v[1]) * (u[1] - v[1]);
    if d2(p, a) < 1e-12 || d2(p, b) < 1e-12 || d2(p, c) < 1e-12 {
        return false;
    }
    let c0 = cross2d(a, b, p) * orient;
    let c1 = cross2d(b, c, p) * orient;
    let c2 = cross2d(c, a, p) * orient;
    c0 >= -1e-6 && c1 >= -1e-6 && c2 >= -1e-6
}

/// Triangulate an arbitrary (possibly concave) 3D polygon face using Newell plane projection + earclipping.
fn earclip_polygon(m: &mut Mesh, fverts: &[u32]) {
    let n = fverts.len();
    if n < 3 { return; }
    if n == 3 {
        m.push_tri(fverts[0], fverts[1], fverts[2]);
        return;
    }
    // Newell normal handles concave & slightly non-planar N-gons reliably
    let mut fnrm = Vec3::ZERO;
    for i in 0..n {
        let cur = Vec3::from_arr(m.positions[fverts[i] as usize]);
        let nxt = Vec3::from_arr(m.positions[fverts[(i + 1) % n] as usize]);
        fnrm.x += (cur.y - nxt.y) * (cur.z + nxt.z);
        fnrm.y += (cur.z - nxt.z) * (cur.x + nxt.x);
        fnrm.z += (cur.x - nxt.x) * (cur.y + nxt.y);
    }
    if fnrm.len_sq() < 1e-12 {
        for i in 1..(n - 1) {
            m.push_tri(fverts[0], fverts[i], fverts[i + 1]);
        }
        return;
    }
    fnrm = fnrm.norm();
    let up = if fnrm.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let u_ax = up.cross(fnrm).norm();
    let v_ax = fnrm.cross(u_ax);

    let mut pts2d = Vec::with_capacity(n);
    for &vi in fverts {
        let p = Vec3::from_arr(m.positions[vi as usize]);
        pts2d.push([p.dot(u_ax), p.dot(v_ax)]);
    }
    let mut area2 = 0.0f32;
    for i in 0..n {
        let a = pts2d[i];
        let b = pts2d[(i + 1) % n];
        area2 += a[0] * b[1] - b[0] * a[1];
    }
    let orient = if area2 < 0.0 { -1.0f32 } else { 1.0f32 };

    let mut poly: Vec<usize> = (0..n).collect();
    while poly.len() > 3 {
        let len = poly.len();
        let mut clipped = false;
        for i in 0..len {
            let ia = poly[(i + len - 1) % len];
            let ib = poly[i];
            let ic = poly[(i + 1) % len];
            let (pa, pb, pc) = (pts2d[ia], pts2d[ib], pts2d[ic]);
            if cross2d(pa, pb, pc) * orient <= 1e-7 {
                continue;
            }
            let mut has_inside = false;
            for &ik in &poly {
                if ik == ia || ik == ib || ik == ic { continue; }
                if point_in_tri_2d(pts2d[ik], pa, pb, pc, orient) {
                    has_inside = true;
                    break;
                }
            }
            if !has_inside {
                m.push_tri(fverts[ia], fverts[ib], fverts[ic]);
                poly.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Degenerate/self-intersecting fallback: clip the most convex remaining corner to guarantee termination
            let mut best_i = 0usize;
            let mut best_c = f32::NEG_INFINITY;
            for i in 0..len {
                let ia = poly[(i + len - 1) % len];
                let ib = poly[i];
                let ic = poly[(i + 1) % len];
                let c = cross2d(pts2d[ia], pts2d[ib], pts2d[ic]) * orient;
                if c > best_c {
                    best_c = c;
                    best_i = i;
                }
            }
            let ia = poly[(best_i + len - 1) % len];
            let ib = poly[best_i];
            let ic = poly[(best_i + 1) % len];
            m.push_tri(fverts[ia], fverts[ib], fverts[ic]);
            poly.remove(best_i);
        }
    }
    if poly.len() == 3 {
        m.push_tri(fverts[poly[0]], fverts[poly[1]], fverts[poly[2]]);
    }
}

fn gltf_node_local_mat(node: &serde_json::Value) -> Mat4 {
    if let Some(arr) = node.get("matrix").and_then(|v| v.as_array()) {
        if arr.len() == 16 {
            let mut m = [0.0f32; 16];
            for i in 0..16 {
                m[i] = arr[i].as_f64().unwrap_or(if i % 5 == 0 { 1.0 } else { 0.0 }) as f32;
            }
            return Mat4 { m };
        }
    }
    let read_arr3 = |key: &str, def: [f32; 3]| -> [f32; 3] {
        node.get(key)
            .and_then(|v| v.as_array())
            .filter(|a| a.len() >= 3)
            .map(|a| [
                a[0].as_f64().unwrap_or(def[0] as f64) as f32,
                a[1].as_f64().unwrap_or(def[1] as f64) as f32,
                a[2].as_f64().unwrap_or(def[2] as f64) as f32,
            ])
            .unwrap_or(def)
    };
    let t = read_arr3("translation", [0.0, 0.0, 0.0]);
    let s = read_arr3("scale", [1.0, 1.0, 1.0]);
    let r = node
        .get("rotation")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() >= 4)
        .map(|a| [
            a[0].as_f64().unwrap_or(0.0) as f32,
            a[1].as_f64().unwrap_or(0.0) as f32,
            a[2].as_f64().unwrap_or(0.0) as f32,
            a[3].as_f64().unwrap_or(1.0) as f32,
        ])
        .unwrap_or([0.0, 0.0, 0.0, 1.0]);
    mat4_from_tqs(t, r, s)
}

fn transform_mesh_world(mesh: &mut Mesh, wm: Mat4) {
    let nm = wm.normal_matrix();
    let m = wm.m;
    let det3 = m[0] * (m[5] * m[10] - m[9] * m[6])
        - m[4] * (m[1] * m[10] - m[9] * m[2])
        + m[8] * (m[1] * m[6] - m[5] * m[2]);
    let flipped = det3 < 0.0;
    for p in &mut mesh.positions {
        *p = wm.transform_point(Vec3::from_arr(*p)).to_arr();
    }
    for n in &mut mesh.normals {
        let mut nn = Mat4::transform_normal_with(&nm, Vec3::from_arr(*n));
        if flipped {
            nn = -nn;
        }
        *n = nn.to_arr();
    }
    if flipped {
        for tri in mesh.indices.chunks_exact_mut(3) {
            tri.swap(1, 2);
        }
    }
}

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
                    earclip_polygon(&mut m, &fverts);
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

        let read_acc = |acc_idx: usize| -> Option<(&[u8], usize, u64, usize, &str)> {
            let acc = accessors.get(acc_idx)?;
            let bv = bvs.get(acc.get("bufferView")?.as_u64()? as usize)?;
            let start = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize
                + acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let count = acc.get("count")?.as_u64()? as usize;
            let ctype = acc.get("componentType")?.as_u64()?;
            let stride = bv.get("byteStride").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let atype = acc.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if start >= bin.len() { return None; }
            Some((&bin[start..], count, ctype, stride, atype))
        };

        let parse_gltf_mesh = |m: &serde_json::Value| -> Mesh {
            let mut out = Mesh::new();
            let Some(prims) = m.get("primitives").and_then(|v| v.as_array()) else { return out };
            for prim in prims {
                let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
                if mode != 4 && mode != 5 && mode != 6 { continue; }
                let Some(attrs) = prim.get("attributes") else { continue };
                let Some(pos_acc) = attrs.get("POSITION").and_then(|v| v.as_u64()) else { continue };
                let Some((pb, vc, pct, ps, _)) = read_acc(pos_acc as usize) else { continue };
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
                    if let Some((nb, nc, 5126, ns, _)) = read_acc(na as usize) {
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
                    if let Some((ub, uc, 5126, us, _)) = read_acc(ua as usize) {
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
                if let Some(ca) = attrs.get("COLOR_0").and_then(|v| v.as_u64()) {
                    if let Some((cb, cc, cct, cs, ctype_str)) = read_acc(ca as usize) {
                        let comps: usize = if ctype_str == "VEC3" { 3 } else { 4 };
                        let elem_sz: usize = match cct { 5121 => 1, 5123 => 2, 5126 => 4, _ => 0 };
                        if elem_sz > 0 {
                            let min_step = comps * elem_sz;
                            let step = if cs >= min_step { cs } else { min_step };
                            sub.colors.resize(sub.positions.len(), [1.0, 1.0, 1.0, 1.0]);
                            for i in 0..cc.min(sub.colors.len()) {
                                let o = i * step;
                                if o + min_step > cb.len() { break; }
                                let mut col = [1.0f32; 4];
                                for k in 0..comps {
                                    let ko = o + k * elem_sz;
                                    col[k] = match cct {
                                        5121 => cb[ko] as f32 / 255.0,
                                        5123 => u16::from_le_bytes([cb[ko], cb[ko + 1]]) as f32 / 65535.0,
                                        5126 => f32::from_le_bytes([cb[ko], cb[ko + 1], cb[ko + 2], cb[ko + 3]]),
                                        _ => 1.0,
                                    };
                                }
                                sub.colors[i] = col;
                            }
                        }
                    }
                }
                let mut raw_idx: Vec<u32> = Vec::new();
                if let Some(ia) = prim.get("indices").and_then(|v| v.as_u64()) {
                    if let Some((ib, ic, ict, _, _)) = read_acc(ia as usize) {
                        raw_idx.reserve(ic);
                        for k in 0..ic {
                            let idx = match ict {
                                5121 if k < ib.len() => ib[k] as u32,
                                5123 if k * 2 + 2 <= ib.len() => u16::from_le_bytes([ib[k*2], ib[k*2+1]]) as u32,
                                5125 if k * 4 + 4 <= ib.len() => u32::from_le_bytes([ib[k*4], ib[k*4+1], ib[k*4+2], ib[k*4+3]]),
                                _ => continue,
                            };
                            if (idx as usize) < sub.positions.len() { raw_idx.push(idx); }
                        }
                    }
                } else {
                    raw_idx = (0..sub.positions.len() as u32).collect();
                }
                match mode {
                    4 => sub.indices.extend_from_slice(&raw_idx),
                    5 => {
                        for k in 0..raw_idx.len().saturating_sub(2) {
                            if k % 2 == 0 {
                                sub.push_tri(raw_idx[k], raw_idx[k + 1], raw_idx[k + 2]);
                            } else {
                                sub.push_tri(raw_idx[k], raw_idx[k + 2], raw_idx[k + 1]);
                            }
                        }
                    }
                    6 => {
                        for k in 1..raw_idx.len().saturating_sub(1) {
                            sub.push_tri(raw_idx[0], raw_idx[k], raw_idx[k + 1]);
                        }
                    }
                    _ => {}
                }
                if attrs.get("NORMAL").is_none() { sub.compute_smooth_normals(); }
                if attrs.get("TEXCOORD_0").is_none() { sub.project_uv("box", 1.0); }
                out.merge(&sub);
            }
            out
        };

        let mut mesh_cache: Vec<Option<Mesh>> = vec![None; meshes.len()];
        let mut combined = Mesh::new();
        let mut used_scene_graph = false;

        if let Some(nodes) = gltf.get("nodes").and_then(|v| v.as_array()) {
            if !nodes.is_empty() {
                let mut roots: Vec<usize> = Vec::new();
                if let Some(scenes) = gltf.get("scenes").and_then(|v| v.as_array()) {
                    let sidx = gltf.get("scene").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    if let Some(sc) = scenes.get(sidx).or_else(|| scenes.first()) {
                        if let Some(snodes) = sc.get("nodes").and_then(|v| v.as_array()) {
                            for v in snodes {
                                if let Some(ni) = v.as_u64() {
                                    let u = ni as usize;
                                    if u < nodes.len() { roots.push(u); }
                                }
                            }
                        }
                    }
                }
                if roots.is_empty() {
                    let mut is_child = vec![false; nodes.len()];
                    for nd in nodes {
                        if let Some(ch) = nd.get("children").and_then(|v| v.as_array()) {
                            for c in ch {
                                if let Some(ci) = c.as_u64() {
                                    if (ci as usize) < nodes.len() { is_child[ci as usize] = true; }
                                }
                            }
                        }
                    }
                    for (i, &c) in is_child.iter().enumerate() {
                        if !c { roots.push(i); }
                    }
                }

                // Iterative DFS hierarchy traversal computing exact world matrices
                let mut stack: Vec<(usize, Mat4, usize)> = Vec::with_capacity(roots.len() * 2);
                for &ri in roots.iter().rev() {
                    stack.push((ri, Mat4::identity(), 0));
                }
                while let Some((ni, parent_m, depth)) = stack.pop() {
                    if depth >= 64 || ni >= nodes.len() { continue; }
                    let nd = &nodes[ni];
                    let world_m = parent_m.mul(gltf_node_local_mat(nd));
                    if let Some(mi) = nd.get("mesh").and_then(|v| v.as_u64()).map(|v| v as usize) {
                        if mi < meshes.len() {
                            if mesh_cache[mi].is_none() {
                                mesh_cache[mi] = Some(parse_gltf_mesh(&meshes[mi]));
                            }
                            if let Some(ref base_m) = mesh_cache[mi] {
                                if !base_m.positions.is_empty() {
                                    let mut inst = base_m.clone();
                                    transform_mesh_world(&mut inst, world_m);
                                    combined.merge(&inst);
                                    used_scene_graph = true;
                                }
                            }
                        }
                    }
                    if let Some(ch) = nd.get("children").and_then(|v| v.as_array()) {
                        for c in ch.iter().rev() {
                            if let Some(ci) = c.as_u64() {
                                stack.push((ci as usize, world_m, depth + 1));
                            }
                        }
                    }
                }
            }
        }

        if !used_scene_graph {
            for m in meshes {
                let parsed = parse_gltf_mesh(m);
                if !parsed.positions.is_empty() {
                    combined.merge(&parsed);
                }
            }
        }
        if combined.positions.is_empty() {
            return Err("GLB contained no valid mesh primitives".into());
        }
        Ok(combined)
    }
}
