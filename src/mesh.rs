use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Mat4, Vec2, Vec3};

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_vert(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        let idx = self.positions.len() as u32;
        self.positions.push(p.to_arr());
        self.normals.push(n.to_arr());
        self.uvs.push([uv.x, uv.y]);
        idx
    }

    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.push(a);
        self.indices.push(b);
        self.indices.push(c);
    }

    pub fn push_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }

    pub fn merge(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        for &i in &other.indices {
            self.indices.push(base + i);
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.positions.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &self.positions {
            let v = Vec3::from_arr(p);
            mn = mn.min(v);
            mx = mx.max(v);
        }
        (mn, mx)
    }

    pub fn transform(&mut self, mat: Mat4) {
        for p in &mut self.positions {
            *p = mat.transform_point(Vec3::from_arr(*p)).to_arr();
        }
        for n in &mut self.normals {
            *n = mat.transform_normal(Vec3::from_arr(*n)).to_arr();
        }
    }

    pub fn compute_smooth_normals(&mut self) {
        let mut acc = vec![Vec3::ZERO; self.positions.len()];
        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= self.positions.len() || i1 >= self.positions.len() || i2 >= self.positions.len() {
                continue;
            }
            let p0 = Vec3::from_arr(self.positions[i0]);
            let p1 = Vec3::from_arr(self.positions[i1]);
            let p2 = Vec3::from_arr(self.positions[i2]);
            let fnrm = (p1 - p0).cross(p2 - p0);
            acc[i0] = acc[i0] + fnrm;
            acc[i1] = acc[i1] + fnrm;
            acc[i2] = acc[i2] + fnrm;
        }
        self.normals.resize(self.positions.len(), [0.0, 1.0, 0.0]);
        for (i, n) in acc.into_iter().enumerate() {
            self.normals[i] = n.norm().to_arr();
        }
    }

    pub fn make_flat(&mut self) {
        let mut out = Mesh::new();
        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= self.positions.len() || i1 >= self.positions.len() || i2 >= self.positions.len() {
                continue;
            }
            let p0 = Vec3::from_arr(self.positions[i0]);
            let p1 = Vec3::from_arr(self.positions[i1]);
            let p2 = Vec3::from_arr(self.positions[i2]);
            let n = (p1 - p0).cross(p2 - p0).norm();
            let uv0 = self.uvs.get(i0).copied().unwrap_or([0.0, 0.0]);
            let uv1 = self.uvs.get(i1).copied().unwrap_or([1.0, 0.0]);
            let uv2 = self.uvs.get(i2).copied().unwrap_or([0.5, 1.0]);
            let a = out.push_vert(p0, n, Vec2::new(uv0[0], uv0[1]));
            let b = out.push_vert(p1, n, Vec2::new(uv1[0], uv1[1]));
            let c = out.push_vert(p2, n, Vec2::new(uv2[0], uv2[1]));
            out.push_tri(a, b, c);
        }
        *self = out;
    }

    // Deduplicate vertices by quantized position (spatial weld)
    pub fn weld(&mut self, eps: f32) {
        let inv = 1.0 / eps.max(1e-6);
        let mut map: HashMap<(i32, i32, i32), u32> = HashMap::new();
        let mut remap = vec![0u32; self.positions.len()];
        let mut out = Mesh::new();

        for (i, &p) in self.positions.iter().enumerate() {
            let key = (
                (p[0] * inv).round() as i32,
                (p[1] * inv).round() as i32,
                (p[2] * inv).round() as i32,
            );
            let idx = *map.entry(key).or_insert_with(|| {
                let n = self.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                let uv = self.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                out.push_vert(Vec3::from_arr(p), Vec3::from_arr(n), Vec2::new(uv[0], uv[1]))
            });
            remap[i] = idx;
        }
        for tri in self.indices.chunks_exact(3) {
            let a = remap[tri[0] as usize];
            let b = remap[tri[1] as usize];
            let c = remap[tri[2] as usize];
            if a != b && b != c && c != a {
                out.push_tri(a, b, c);
            }
        }
        out.compute_smooth_normals();
        *self = out;
    }

    // True Volume-Preserving Loop Subdivision (C2 smooth curved surfaces, zero marshmallow shrink!)
    pub fn subdivide_smooth(&mut self, smooth_factor: f32) {
        self.weld(1e-4);
        let old_n = self.positions.len();
        if old_n == 0 || self.indices.is_empty() { return; }

        // Track opposite vertices per undirected edge for exact Loop 3/8*(a+b) + 1/8*(c+d) weights
        let mut edge_opps: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        let mut vert_nbrs: Vec<Vec<u32>> = vec![Vec::new(); old_n];
        for tri in self.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            for &(u, v, opp) in &[(a, b, c), (b, c, a), (c, a, b)] {
                let key = if u < v { (u, v) } else { (v, u) };
                edge_opps.entry(key).or_default().push(opp);
                if !vert_nbrs[u as usize].contains(&v) { vert_nbrs[u as usize].push(v); }
                if !vert_nbrs[v as usize].contains(&u) { vert_nbrs[v as usize].push(u); }
            }
        }

        let k = smooth_factor.clamp(0.0, 1.0);
        let mut out = Mesh::new();
        // 1. Even (original) vertices updated with Loop valence weights
        for i in 0..old_n {
            let cur = Vec3::from_arr(self.positions[i]);
            let nbrs = &vert_nbrs[i];
            let deg = nbrs.len();
            let pos = if deg >= 3 && k > 1e-4 {
                let mut is_boundary = false;
                let mut b_sum = Vec3::ZERO;
                let mut b_cnt = 0usize;
                for &nb in nbrs {
                    let key = if (i as u32) < nb { (i as u32, nb) } else { (nb, i as u32) };
                    if edge_opps.get(&key).map(|v| v.len()).unwrap_or(0) < 2 {
                        is_boundary = true;
                        b_sum = b_sum + Vec3::from_arr(self.positions[nb as usize]);
                        b_cnt += 1;
                    }
                }
                let target = if is_boundary && b_cnt >= 2 {
                    cur * 0.75 + (b_sum / b_cnt as f32) * 0.25
                } else {
                    let beta = if deg == 3 { 3.0 / 16.0 } else { 3.0 / (8.0 * deg as f32) };
                    let mut sum = Vec3::ZERO;
                    for &nb in nbrs { sum = sum + Vec3::from_arr(self.positions[nb as usize]); }
                    cur * (1.0 - deg as f32 * beta) + sum * beta
                };
                cur + (target - cur) * k
            } else {
                cur
            };
            let uv = self.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
            out.push_vert(pos, Vec3::new(0.0, 1.0, 0.0), Vec2::new(uv[0], uv[1]));
        }

        // 2. Odd (edge midpoint) vertices with Loop 3/8*(a+b) + 1/8*(c+d) stencil
        let mut edge_mid: HashMap<(u32, u32), u32> = HashMap::new();
        let get_mid = |a: u32, b: u32, m: &mut Mesh, em: &mut HashMap<(u32, u32), u32>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = em.get(&key) { return idx; }
            let pa = Vec3::from_arr(self.positions[a as usize]);
            let pb = Vec3::from_arr(self.positions[b as usize]);
            let mid = (pa + pb) * 0.5;
            let pos = if k > 1e-4 {
                if let Some(opps) = edge_opps.get(&key) {
                    if opps.len() == 2 {
                        let pc = Vec3::from_arr(self.positions[opps[0] as usize]);
                        let pd = Vec3::from_arr(self.positions[opps[1] as usize]);
                        let loop_p = (pa + pb) * 0.375 + (pc + pd) * 0.125;
                        mid + (loop_p - mid) * k
                    } else { mid }
                } else { mid }
            } else { mid };
            let ua = self.uvs.get(a as usize).copied().unwrap_or([0.0, 0.0]);
            let ub = self.uvs.get(b as usize).copied().unwrap_or([0.0, 0.0]);
            let idx = m.push_vert(pos, Vec3::new(0.0, 1.0, 0.0), Vec2::new((ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5));
            em.insert(key, idx);
            idx
        };

        for tri in self.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            let d = get_mid(a, b, &mut out, &mut edge_mid);
            let e = get_mid(b, c, &mut out, &mut edge_mid);
            let f = get_mid(c, a, &mut out, &mut edge_mid);
            out.push_tri(a, d, f);
            out.push_tri(d, b, e);
            out.push_tri(f, e, c);
            out.push_tri(d, e, f);
        }
        out.compute_smooth_normals();
        *self = out;
    }

    // Crease-angle Auto-Smooth (silky smooth curved panels + razor-sharp character creases!)
    pub fn compute_autosmooth_normals(&mut self, crease_deg: f32) {
        let cos_thresh = crease_deg.clamp(5.0, 175.0).to_radians().cos();
        let tri_cnt = self.indices.len() / 3;
        if tri_cnt == 0 { return; }
        let mut face_n = Vec::with_capacity(tri_cnt);
        let mut vert_faces: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        let qkey = |p: [f32; 3]| ((p[0] * 2000.0).round() as i32, (p[1] * 2000.0).round() as i32, (p[2] * 2000.0).round() as i32);
        for (ti, t) in self.indices.chunks_exact(3).enumerate() {
            let a = Vec3::from_arr(self.positions[t[0] as usize]);
            let b = Vec3::from_arr(self.positions[t[1] as usize]);
            let c = Vec3::from_arr(self.positions[t[2] as usize]);
            let n = (b - a).cross(c - a).norm();
            face_n.push(n);
            for &vi in t {
                vert_faces.entry(qkey(self.positions[vi as usize])).or_default().push(ti);
            }
        }
        let mut out = Mesh::new();
        for (ti, t) in self.indices.chunks_exact(3).enumerate() {
            let fn_cur = face_n[ti];
            let base = out.positions.len() as u32;
            for &vi in t {
                let p = self.positions[vi as usize];
                let uv = self.uvs.get(vi as usize).copied().unwrap_or([0.0, 0.0]);
                let mut acc = fn_cur;
                if let Some(adj) = vert_faces.get(&qkey(p)) {
                    for &oti in adj {
                        if oti != ti && face_n[oti].dot(fn_cur) >= cos_thresh {
                            acc = acc + face_n[oti];
                        }
                    }
                }
                out.push_vert(Vec3::from_arr(p), acc.norm(), Vec2::new(uv[0], uv[1]));
            }
            out.push_tri(base, base + 1, base + 2);
        }
        *self = out;
    }

    // Automatic UV projection (box/triplanar, cylinder, sphere)
    pub fn project_uv(&mut self, mode: &str, scale: f32) {
        let s = if scale.abs() < 1e-4 { 1.0 } else { scale };
        self.uvs.resize(self.positions.len(), [0.0, 0.0]);
        for i in 0..self.positions.len() {
            let p = Vec3::from_arr(self.positions[i]);
            let n = Vec3::from_arr(self.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            let uv = match mode {
                "cyl" | "cylinder" => {
                    let u = 0.5 + p.z.atan2(p.x) / TAU;
                    [u * s, p.y * s]
                }
                "sphere" => {
                    let d = p.norm();
                    [(0.5 + d.z.atan2(d.x) / TAU) * s, (0.5 - d.y.asin() / PI) * s]
                }
                _ => {
                    // Triplanar box projection based on dominant normal axis
                    let ax = n.x.abs();
                    let ay = n.y.abs();
                    let az = n.z.abs();
                    if ay >= ax && ay >= az {
                        [p.x * s, p.z * s]
                    } else if ax >= ay && ax >= az {
                        [p.z * s, p.y * s]
                    } else {
                        [p.x * s, p.y * s]
                    }
                }
            };
            self.uvs[i] = uv;
        }
    }

    // Solidify modifier: adds inner shell + rim walls for open/thin meshes
    pub fn solidify(&mut self, thickness: f32) {
        if self.positions.is_empty() {
            return;
        }
        let orig_n = self.positions.len() as u32;
        let orig_tris: Vec<[u32; 3]> = self.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();

        // Find boundary edges (edges appearing only once)
        let mut edge_count: HashMap<(u32, u32), u32> = HashMap::new();
        let mut dir_edges: Vec<(u32, u32)> = Vec::new();
        for &[a, b, c] in &orig_tris {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let key = if u < v { (u, v) } else { (v, u) };
                *edge_count.entry(key).or_insert(0) += 1;
                dir_edges.push((u, v));
            }
        }

        // Push inner vertices
        for i in 0..orig_n as usize {
            let p = Vec3::from_arr(self.positions[i]);
            let n = Vec3::from_arr(self.normals[i]);
            let uv = self.uvs[i];
            self.push_vert(p - n * thickness, -n, Vec2::new(uv[0], uv[1]));
        }
        // Push inner flipped triangles
        for &[a, b, c] in &orig_tris {
            self.push_tri(orig_n + a, orig_n + c, orig_n + b);
        }
        // Stitch rim on boundary edges
        for (u, v) in dir_edges {
            let key = if u < v { (u, v) } else { (v, u) };
            if edge_count.get(&key).copied().unwrap_or(0) == 1 {
                self.push_quad(u, orig_n + u, orig_n + v, v);
            }
        }
        self.compute_smooth_normals();
    }

    // Wireframe modifier: converts every unique mesh edge into a 3D strut
    pub fn to_wireframe_mesh(&mut self, thickness: f32) {
        let r = thickness.clamp(0.005, 0.5);
        let mut edges: HashSet<(u32, u32)> = HashSet::new();
        for tri in self.indices.chunks_exact(3) {
            for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                edges.insert(if a < b { (a, b) } else { (b, a) });
            }
        }
        let mut out = Mesh::new();
        let segs = 6u32;
        for (a, b) in edges {
            let p0 = Vec3::from_arr(self.positions[a as usize]);
            let p1 = Vec3::from_arr(self.positions[b as usize]);
            let dir = p1 - p0;
            let len = dir.len();
            if len < 1e-4 { continue; }
            let tan = dir / len;
            let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            let side = tan.cross(up).norm();
            let binorm = side.cross(tan).norm();
            let base = out.positions.len() as u32;
            for i in 0..=segs {
                let u = i as f32 / segs as f32;
                let (sa, ca) = (u * TAU).sin_cos();
                let n = (side * ca + binorm * sa).norm();
                out.push_vert(p0 + n * r, n, Vec2::new(u, 0.0));
                out.push_vert(p1 + n * r, n, Vec2::new(u, len));
            }
            for i in 0..segs {
                let k = base + i * 2;
                out.push_quad(k, k + 2, k + 3, k + 1);
            }
        }
        *self = out;
    }

    // Voxelize modifier: turns any mesh surface into stylized voxels
    pub fn voxelize(&mut self, cell_size: f32) {
        let cs = cell_size.clamp(0.04, 1.0);
        let mut cells: HashSet<(i32, i32, i32)> = HashSet::new();
        for tri in self.indices.chunks_exact(3) {
            let p0 = Vec3::from_arr(self.positions[tri[0] as usize]);
            let p1 = Vec3::from_arr(self.positions[tri[1] as usize]);
            let p2 = Vec3::from_arr(self.positions[tri[2] as usize]);
            let e1 = (p1 - p0).len();
            let e2 = (p2 - p0).len();
            let steps = ((e1.max(e2) / cs).ceil() as i32).clamp(1, 20);
            for iu in 0..=steps {
                for iv in 0..=(steps - iu) {
                    let u = iu as f32 / steps as f32;
                    let v = iv as f32 / steps as f32;
                    let w = 1.0 - u - v;
                    let p = p0 * w + p1 * u + p2 * v;
                    cells.insert(((p.x / cs).round() as i32, (p.y / cs).round() as i32, (p.z / cs).round() as i32));
                }
            }
        }
        let mut out = Mesh::new();
        let unit = make_box(cs * 0.98, cs * 0.98, cs * 0.98, 1);
        for (gx, gy, gz) in cells.into_iter().take(4000) {
            let mut b = unit.clone();
            b.transform(Mat4::from_trs([gx as f32 * cs, gy as f32 * cs, gz as f32 * cs], [0.0; 3], [1.0; 3]));
            out.merge(&b);
        }
        *self = out;
    }

    // Parse external Wavefront .OBJ file
    pub fn from_obj(content: &str) -> Self {
        let mut raw_v: Vec<[f32; 3]> = Vec::new();
        let mut raw_vt: Vec<[f32; 2]> = Vec::new();
        let mut raw_vn: Vec<[f32; 3]> = Vec::new();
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
                    let mut fverts = Vec::new();
                    for tok in parts {
                        let mut comps = tok.split('/');
                        let vi: isize = comps.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        let ti: isize = comps.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        let ni: isize = comps.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        let v_idx = if vi < 0 { (raw_v.len() as isize + vi) as usize } else { (vi - 1).max(0) as usize };
                        let p = raw_v.get(v_idx).copied().unwrap_or([0.0; 3]);
                        let uv = if ti != 0 {
                            let t_idx = if ti < 0 { (raw_vt.len() as isize + ti) as usize } else { (ti - 1).max(0) as usize };
                            raw_vt.get(t_idx).copied().unwrap_or([0.0, 0.0])
                        } else { [0.0, 0.0] };
                        let n = if ni != 0 {
                            let n_idx = if ni < 0 { (raw_vn.len() as isize + ni) as usize } else { (ni - 1).max(0) as usize };
                            raw_vn.get(n_idx).copied().unwrap_or([0.0, 1.0, 0.0])
                        } else { [0.0, 1.0, 0.0] };
                        fverts.push(m.push_vert(Vec3::from_arr(p), Vec3::from_arr(n), Vec2::new(uv[0], uv[1])));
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

// =========================================================================
// PURE-RUST BSP-TREE CSG BOOLEANS (Union, Subtract, Intersect)
// =========================================================================

#[derive(Clone)]
struct CsgVertex {
    pos: Vec3,
    normal: Vec3,
    uv: Vec2,
}

impl CsgVertex {
    fn interp(&self, other: &Self, t: f32) -> Self {
        Self {
            pos: self.pos + (other.pos - self.pos) * t,
            normal: (self.normal + (other.normal - self.normal) * t).norm(),
            uv: Vec2::new(lerp_f32(self.uv.x, other.uv.x, t), lerp_f32(self.uv.y, other.uv.y, t)),
        }
    }
}

#[derive(Clone)]
struct Plane {
    normal: Vec3,
    w: f32,
}

impl Plane {
    fn from_points(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let n = (b - a).cross(c - a);
        let l = n.len();
        if l < 1e-6 { return None; }
        let normal = n / l;
        Some(Self { normal, w: normal.dot(a) })
    }
    fn flip(&mut self) {
        self.normal = -self.normal;
        self.w = -self.w;
    }
}

#[derive(Clone)]
struct Polygon {
    verts: Vec<CsgVertex>,
    plane: Plane,
}

impl Polygon {
    fn flip(&mut self) {
        self.verts.reverse();
        for v in &mut self.verts {
            v.normal = -v.normal;
        }
        self.plane.flip();
    }
}

const CSG_EPS: f32 = 1e-4;

fn split_polygon(
    plane: &Plane,
    poly: Polygon,
    mut coplanar: Option<&mut Vec<Polygon>>,
    front: &mut Vec<Polygon>,
    back: &mut Vec<Polygon>,
) {
    let mut ptype = 0u8; // 1=front, 2=back
    let mut vtypes = Vec::with_capacity(poly.verts.len());
    for v in &poly.verts {
        let t = plane.normal.dot(v.pos) - plane.w;
        let vt = if t < -CSG_EPS { 2 } else if t > CSG_EPS { 1 } else { 0 };
        ptype |= vt;
        vtypes.push(vt);
    }
    match ptype {
        0 => {
            if let Some(ref mut cop) = coplanar {
                cop.push(poly);
            } else if plane.normal.dot(poly.plane.normal) > 0.0 {
                front.push(poly);
            } else {
                back.push(poly);
            }
        }
        1 => front.push(poly),
        2 => back.push(poly),
        _ => {
            let mut f = Vec::new();
            let mut b = Vec::new();
            let n = poly.verts.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let ti = vtypes[i];
                let tj = vtypes[j];
                let vi = &poly.verts[i];
                let vj = &poly.verts[j];
                if ti != 2 { f.push(vi.clone()); }
                if ti != 1 { b.push(vi.clone()); }
                if (ti | tj) == 3 {
                    let denom = plane.normal.dot(vj.pos - vi.pos);
                    if denom.abs() > 1e-7 {
                        let t = ((plane.w - plane.normal.dot(vi.pos)) / denom).clamp(0.0, 1.0);
                        let mid = vi.interp(vj, t);
                        f.push(mid.clone());
                        b.push(mid);
                    }
                }
            }
            if f.len() >= 3 {
                front.push(Polygon { verts: f, plane: poly.plane.clone() });
            }
            if b.len() >= 3 {
                back.push(Polygon { verts: b, plane: poly.plane });
            }
        }
    }
}

struct BspNode {
    plane: Option<Plane>,
    front: Option<Box<BspNode>>,
    back: Option<Box<BspNode>>,
    polygons: Vec<Polygon>,
}

impl BspNode {
    fn new(polygons: Vec<Polygon>, depth: usize) -> Self {
        let mut node = Self { plane: None, front: None, back: None, polygons: Vec::new() };
        node.build(polygons, depth);
        node
    }

    fn build(&mut self, polygons: Vec<Polygon>, depth: usize) {
        if polygons.is_empty() { return; }
        if depth > 220 {
            self.polygons.extend(polygons);
            return;
        }
        if self.plane.is_none() {
            // Choose balanced splitting plane among up to 8 sampled candidates
            let n = polygons.len();
            let step = (n / 8).max(1);
            let mut best_idx = n / 2;
            let mut best_score = usize::MAX;
            for cand in (0..n).step_by(step).take(8) {
                let pl = &polygons[cand].plane;
                let (mut fc, mut bc, mut sc) = (0usize, 0usize, 0usize);
                for other in polygons.iter().step_by((n / 24).max(1)) {
                    let mut ptype = 0u8;
                    for v in &other.verts {
                        let d = pl.normal.dot(v.pos) - pl.w;
                        if d > CSG_EPS { ptype |= 1; } else if d < -CSG_EPS { ptype |= 2; }
                    }
                    match ptype { 1 => fc += 1, 2 => bc += 1, 3 => sc += 1, _ => {} }
                }
                let score = sc * 4 + fc.abs_diff(bc);
                if score < best_score {
                    best_score = score;
                    best_idx = cand;
                }
            }
            self.plane = Some(polygons[best_idx].plane.clone());
        }
        let plane = self.plane.as_ref().unwrap().clone();
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            split_polygon(&plane, p, Some(&mut self.polygons), &mut front, &mut back);
        }
        if !front.is_empty() {
            if let Some(ref mut f) = self.front {
                f.build(front, depth + 1);
            } else {
                self.front = Some(Box::new(BspNode::new(front, depth + 1)));
            }
        }
        if !back.is_empty() {
            if let Some(ref mut b) = self.back {
                b.build(back, depth + 1);
            } else {
                self.back = Some(Box::new(BspNode::new(back, depth + 1)));
            }
        }
    }

    fn invert(&mut self) {
        for p in &mut self.polygons { p.flip(); }
        if let Some(ref mut pl) = self.plane { pl.flip(); }
        if let Some(ref mut f) = self.front { f.invert(); }
        if let Some(ref mut b) = self.back { b.invert(); }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let Some(ref plane) = self.plane else { return polygons };
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            split_polygon(plane, p, None, &mut front, &mut back);
        }
        let mut out = if let Some(ref f) = self.front { f.clip_polygons(front) } else { front };
        if let Some(ref b) = self.back {
            out.extend(b.clip_polygons(back));
        }
        out
    }

    fn clip_to(&mut self, other: &BspNode) {
        self.polygons = other.clip_polygons(std::mem::take(&mut self.polygons));
        if let Some(ref mut f) = self.front { f.clip_to(other); }
        if let Some(ref mut b) = self.back { b.clip_to(other); }
    }

    fn all_polygons(&self, out: &mut Vec<Polygon>) {
        out.extend(self.polygons.iter().cloned());
        if let Some(ref f) = self.front { f.all_polygons(out); }
        if let Some(ref b) = self.back { b.all_polygons(out); }
    }
}

fn mesh_to_polys(m: &Mesh) -> Vec<Polygon> {
    let mut polys = Vec::with_capacity(m.indices.len() / 3);
    for tri in m.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let p0 = Vec3::from_arr(m.positions[i0]);
        let p1 = Vec3::from_arr(m.positions[i1]);
        let p2 = Vec3::from_arr(m.positions[i2]);
        if let Some(plane) = Plane::from_points(p0, p1, p2) {
            polys.push(Polygon {
                verts: vec![
                    CsgVertex { pos: p0, normal: Vec3::from_arr(m.normals[i0]), uv: Vec2::new(m.uvs[i0][0], m.uvs[i0][1]) },
                    CsgVertex { pos: p1, normal: Vec3::from_arr(m.normals[i1]), uv: Vec2::new(m.uvs[i1][0], m.uvs[i1][1]) },
                    CsgVertex { pos: p2, normal: Vec3::from_arr(m.normals[i2]), uv: Vec2::new(m.uvs[i2][0], m.uvs[i2][1]) },
                ],
                plane,
            });
        }
    }
    polys
}

fn polys_to_mesh(polys: Vec<Polygon>) -> Mesh {
    let mut m = Mesh::new();
    for poly in polys {
        if poly.verts.len() < 3 { continue; }
        let base = m.positions.len() as u32;
        for v in &poly.verts {
            m.push_vert(v.pos, poly.plane.normal, v.uv);
        }
        for i in 1..(poly.verts.len() as u32 - 1) {
            m.push_tri(base, base + i, base + i + 1);
        }
    }
    // Crease-angle normal smoothing (<36 deg smooth for curved CSG bores, sharp on 90 deg corners!)
    let inv = 1000.0f32;
    let mut buckets: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    for (i, &p) in m.positions.iter().enumerate() {
        let key = ((p[0] * inv).round() as i32, (p[1] * inv).round() as i32, (p[2] * inv).round() as i32);
        buckets.entry(key).or_default().push(i);
    }
    let orig_n = m.normals.clone();
    let cos_thresh = 36.0f32.to_radians().cos();
    for indices in buckets.values() {
        if indices.len() <= 1 { continue; }
        for &i in indices {
            let ni = Vec3::from_arr(orig_n[i]);
            let mut acc = ni;
            for &j in indices {
                if i == j { continue; }
                let nj = Vec3::from_arr(orig_n[j]);
                if ni.dot(nj) >= cos_thresh {
                    acc = acc + nj;
                }
            }
            m.normals[i] = acc.norm().to_arr();
        }
    }
    m
}

pub fn csg_boolean(op: &str, mesh_a: &Mesh, mesh_b: &Mesh) -> Mesh {
    let mut a = BspNode::new(mesh_to_polys(mesh_a), 0);
    let mut b = BspNode::new(mesh_to_polys(mesh_b), 0);

    match op {
        "sub" | "diff" | "subtract" | "cut" => {
            a.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            let mut bp = Vec::new();
            b.all_polygons(&mut bp);
            a.build(bp, 0);
            a.invert();
        }
        "inter" | "intersect" => {
            a.invert();
            b.clip_to(&a);
            b.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            let mut bp = Vec::new();
            b.all_polygons(&mut bp);
            a.build(bp, 0);
            a.invert();
        }
        _ => {
            // union
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            let mut bp = Vec::new();
            b.all_polygons(&mut bp);
            a.build(bp, 0);
        }
    }
    let mut res = Vec::new();
    a.all_polygons(&mut res);
    let mut m = polys_to_mesh(res);
    m.project_uv("box", 1.0);
    m
}

// =========================================================================
// NOISE & PRIMITIVE GENERATORS
// =========================================================================

fn hash3(x: i32, y: i32, z: i32, seed: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(z.wrapping_mul(2_147_483_647))
        .wrapping_add(seed.wrapping_mul(1_442_695_041)) as u32;
    n ^= n >> 13;
    n = n.wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    n as f32 / u32::MAX as f32
}

fn fade(t: f32) -> f32 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }

fn noise3(x: f32, y: f32, z: f32, seed: i32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let z0 = z.floor() as i32;
    let fx = fade(x - x0 as f32);
    let fy = fade(y - y0 as f32);
    let fz = fade(z - z0 as f32);
    let c000 = hash3(x0, y0, z0, seed);
    let c100 = hash3(x0 + 1, y0, z0, seed);
    let c010 = hash3(x0, y0 + 1, z0, seed);
    let c110 = hash3(x0 + 1, y0 + 1, z0, seed);
    let c001 = hash3(x0, y0, z0 + 1, seed);
    let c101 = hash3(x0 + 1, y0, z0 + 1, seed);
    let c011 = hash3(x0, y0 + 1, z0 + 1, seed);
    let c111 = hash3(x0 + 1, y0 + 1, z0 + 1, seed);
    let x00 = lerp_f32(c000, c100, fx);
    let x10 = lerp_f32(c010, c110, fx);
    let x01 = lerp_f32(c001, c101, fx);
    let x11 = lerp_f32(c011, c111, fx);
    lerp_f32(lerp_f32(x00, x10, fy), lerp_f32(x01, x11, fy), fz) * 2.0 - 1.0
}

fn fbm3(x: f32, y: f32, z: f32, seed: i32) -> f32 {
    noise3(x, y, z, seed) * 0.55
        + noise3(x * 2.03, y * 2.03, z * 2.03, seed + 19) * 0.30
        + noise3(x * 4.07, y * 4.07, z * 4.07, seed + 47) * 0.15
}

fn param_f(params: &[String], idx: usize, def: f32) -> f32 {
    params.get(idx).and_then(|s| s.parse::<f32>().ok()).unwrap_or(def)
}

fn param_u(params: &[String], idx: usize, def: u32, min: u32, max: u32) -> u32 {
    params
        .get(idx)
        .and_then(|s| s.parse::<f32>().ok())
        .map(|v| (v.round() as u32).clamp(min, max))
        .unwrap_or(def)
}

pub fn make_box(w: f32, h: f32, d: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let faces = [
        (Vec3::new(-hw, -hh, hd), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, h, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        (Vec3::new(hw, -hh, -hd), Vec3::new(-w, 0.0, 0.0), Vec3::new(0.0, h, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        (Vec3::new(hw, -hh, hd), Vec3::new(0.0, 0.0, -d), Vec3::new(0.0, h, 0.0), Vec3::new(1.0, 0.0, 0.0)),
        (Vec3::new(-hw, -hh, -hd), Vec3::new(0.0, 0.0, d), Vec3::new(0.0, h, 0.0), Vec3::new(-1.0, 0.0, 0.0)),
        (Vec3::new(-hw, hh, hd), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, 0.0, -d), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(-hw, -hh, -hd), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, 0.0, d), Vec3::new(0.0, -1.0, 0.0)),
    ];
    for (orig, du, dv, n) in faces {
        let base = m.positions.len() as u32;
        for iy in 0..=seg {
            let v = iy as f32 / seg as f32;
            for ix in 0..=seg {
                let u = ix as f32 / seg as f32;
                m.push_vert(orig + du * u + dv * v, n, Vec2::new(u, v));
            }
        }
        let stride = seg + 1;
        for iy in 0..seg {
            for ix in 0..seg {
                let a = base + iy * stride + ix;
                m.push_quad(a, a + 1, a + stride + 1, a + stride);
            }
        }
    }
    m
}

fn make_sphere(r: f32, ws: u32, hs: u32) -> Mesh {
    let mut m = Mesh::new();
    for iy in 0..=hs {
        let v = iy as f32 / hs as f32;
        let phi = v * PI;
        for ix in 0..=ws {
            let u = ix as f32 / ws as f32;
            let theta = u * TAU;
            let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            m.push_vert(n * r, n, Vec2::new(u, 1.0 - v));
        }
    }
    let stride = ws + 1;
    for iy in 0..hs {
        for ix in 0..ws {
            let a = iy * stride + ix;
            let b = a + stride;
            let c = b + 1;
            let d = a + 1;
            if iy != 0 { m.push_tri(a, b, d); }
            if iy != hs - 1 { m.push_tri(b, c, d); }
        }
    }
    m
}

fn make_cylinder(rt: f32, rb: f32, h: f32, seg: u32, hseg: u32) -> Mesh {
    let mut m = Mesh::new();
    let hh = h * 0.5;
    let slope = (rb - rt) / h.max(1e-5);
    let base = m.positions.len() as u32;
    for iy in 0..=hseg {
        let v = iy as f32 / hseg as f32;
        let y = -hh + v * h;
        let rad = lerp_f32(rb, rt, v);
        for ix in 0..=seg {
            let u = ix as f32 / seg as f32;
            let (s, c) = (u * TAU).sin_cos();
            m.push_vert(Vec3::new(c * rad, y, s * rad), Vec3::new(c, slope, s).norm(), Vec2::new(u, v));
        }
    }
    let stride = seg + 1;
    for iy in 0..hseg {
        for ix in 0..seg {
            let a = base + iy * stride + ix;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    if rt > 1e-5 {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let center = m.push_vert(Vec3::new(0.0, hh, 0.0), n, Vec2::new(0.5, 0.5));
        let start = m.positions.len() as u32;
        for ix in 0..=seg {
            let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
            m.push_vert(Vec3::new(c * rt, hh, s * rt), n, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
        }
        for ix in 0..seg { m.push_tri(center, start + ix + 1, start + ix); }
    }
    if rb > 1e-5 {
        let n = Vec3::new(0.0, -1.0, 0.0);
        let center = m.push_vert(Vec3::new(0.0, -hh, 0.0), n, Vec2::new(0.5, 0.5));
        let start = m.positions.len() as u32;
        for ix in 0..=seg {
            let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
            m.push_vert(Vec3::new(c * rb, -hh, s * rb), n, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
        }
        for ix in 0..seg { m.push_tri(center, start + ix, start + ix + 1); }
    }
    m
}

fn make_torus(r: f32, tube: f32, rseg: u32, tseg: u32) -> Mesh {
    let mut m = Mesh::new();
    for j in 0..=rseg {
        let v = j as f32 / rseg as f32;
        let (sp, cp) = (v * TAU).sin_cos();
        for i in 0..=tseg {
            let u = i as f32 / tseg as f32;
            let (st, ct) = (u * TAU).sin_cos();
            let rad = r + tube * cp;
            let p = Vec3::new(rad * ct, tube * sp, rad * st);
            let center = Vec3::new(r * ct, 0.0, r * st);
            m.push_vert(p, (p - center).norm(), Vec2::new(u, v));
        }
    }
    let stride = tseg + 1;
    for j in 0..rseg {
        for i in 0..tseg {
            let a = j * stride + i;
            m.push_quad(a, a + 1, a + stride + 1, a + stride);
        }
    }
    m
}

fn make_torus_knot(r: f32, tube: f32, p_val: f32, q_val: f32) -> Mesh {
    let segs = 96u32;
    let mut pts = Vec::with_capacity(segs as usize);
    for i in 0..segs {
        let t = (i as f32 / segs as f32) * TAU;
        let rad = r * (0.65 + 0.35 * (q_val * t).cos());
        pts.push(Vec3::new(rad * (p_val * t).cos(), r * 0.35 * (q_val * t).sin(), rad * (p_val * t).sin()));
    }
    make_tube_from_points(&pts, tube, 12, true)
}

fn make_plane(w: f32, d: f32, ws: u32, ds: u32) -> Mesh {
    let mut m = Mesh::new();
    let (hw, hd) = (w * 0.5, d * 0.5);
    let n = Vec3::new(0.0, 1.0, 0.0);
    for iz in 0..=ds {
        let v = iz as f32 / ds as f32;
        for ix in 0..=ws {
            let u = ix as f32 / ws as f32;
            m.push_vert(Vec3::new(-hw + u * w, 0.0, -hd + v * d), n, Vec2::new(u, v));
        }
    }
    let stride = ws + 1;
    for iz in 0..ds {
        for ix in 0..ws {
            let a = iz * stride + ix;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    m
}

fn make_capsule(r: f32, len: f32, seg: u32) -> Mesh {
    let mut pts = Vec::new();
    let hemi = 6;
    let hh = len * 0.5;
    for i in 0..=hemi {
        let a = -PI * 0.5 + (i as f32 / hemi as f32) * (PI * 0.5);
        pts.push(Vec2::new(a.cos() * r, -hh + a.sin() * r));
    }
    for i in 0..=hemi {
        let a = (i as f32 / hemi as f32) * (PI * 0.5);
        pts.push(Vec2::new(a.cos() * r, hh + a.sin() * r));
    }
    make_lathe(&pts, seg)
}

fn make_icosahedron(r: f32, detail: u32) -> Mesh {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let raw_v = [
        Vec3::new(-1.0, t, 0.0), Vec3::new(1.0, t, 0.0), Vec3::new(-1.0, -t, 0.0), Vec3::new(1.0, -t, 0.0),
        Vec3::new(0.0, -1.0, t), Vec3::new(0.0, 1.0, t), Vec3::new(0.0, -1.0, -t), Vec3::new(0.0, 1.0, -t),
        Vec3::new(t, 0.0, -1.0), Vec3::new(t, 0.0, 1.0), Vec3::new(-t, 0.0, -1.0), Vec3::new(-t, 0.0, 1.0),
    ];
    let faces = [
        [0,11,5],[0,5,1],[0,1,7],[0,7,10],[0,10,11],
        [1,5,9],[5,11,4],[11,10,2],[10,7,6],[7,1,8],
        [3,9,4],[3,4,2],[3,2,6],[3,6,8],[3,8,9],
        [4,9,5],[2,4,11],[6,2,10],[8,6,7],[9,8,1],
    ];
    let mut m = Mesh::new();
    for v in raw_v {
        let n = v.norm();
        m.push_vert(n * r, n, Vec2::new(0.5 + n.z.atan2(n.x) / TAU, 0.5 - n.y.asin() / PI));
    }
    for f in faces { m.push_tri(f[0], f[1], f[2]); }
    for _ in 0..detail.min(3) {
        m.subdivide_smooth(0.0);
        for i in 0..m.positions.len() {
            let n = Vec3::from_arr(m.positions[i]).norm();
            m.positions[i] = (n * r).to_arr();
            m.normals[i] = n.to_arr();
        }
    }
    m
}

fn make_ring(ri: f32, ro: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let n = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=seg {
        let u = i as f32 / seg as f32;
        let (s, c) = (u * TAU).sin_cos();
        m.push_vert(Vec3::new(c * ri, 0.0, s * ri), n, Vec2::new(u, 0.0));
        m.push_vert(Vec3::new(c * ro, 0.0, s * ro), n, Vec2::new(u, 1.0));
    }
    for i in 0..seg {
        let b = i * 2;
        m.push_quad(b, b + 1, b + 3, b + 2);
    }
    m
}

fn parse_points_2d(s: &str) -> Vec<Vec2> {
    let mut pts = Vec::new();
    for pair in s.split(';').filter(|p| !p.trim().is_empty()) {
        let mut it = pair.split(',');
        let x = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        let y = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        pts.push(Vec2::new(x, y));
    }
    if pts.len() < 2 {
        pts = vec![Vec2::new(0.0, 0.0), Vec2::new(0.45, 0.0), Vec2::new(0.35, 0.5), Vec2::new(0.5, 1.0), Vec2::new(0.0, 1.0)];
    }
    pts
}

fn parse_points_3d(s: &str) -> Vec<Vec3> {
    let mut pts = Vec::new();
    for trip in s.split(';').filter(|p| !p.trim().is_empty()) {
        let mut it = trip.split(',');
        let x = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        let y = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        let z = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        pts.push(Vec3::new(x, y, z));
    }
    if pts.len() < 2 {
        pts = vec![Vec3::new(-0.8, 0.0, 0.0), Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.8, 0.0, 0.0)];
    }
    pts
}

fn make_lathe(pts: &[Vec2], seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let rows = pts.len();
    for (r_idx, pt) in pts.iter().enumerate() {
        let v = r_idx as f32 / (rows.saturating_sub(1).max(1)) as f32;
        for ix in 0..=seg {
            let u = ix as f32 / seg as f32;
            let (s, c) = (u * TAU).sin_cos();
            m.push_vert(Vec3::new(pt.x * c, pt.y, pt.x * s), Vec3::new(c, 0.0, s).norm(), Vec2::new(u, v));
        }
    }
    let stride = seg + 1;
    for r in 0..(rows.saturating_sub(1)) as u32 {
        for ix in 0..seg {
            let a = r * stride + ix;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    m.compute_smooth_normals();
    m
}

// Ear-clipping 2D triangulation (handles both convex and concave polygons!)
fn signed_area_2d(pts: &[Vec2]) -> f32 {
    let mut area = 0.0;
    for i in 0..pts.len() {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % pts.len()];
        area += p0.x * p1.y - p1.x * p0.y;
    }
    area * 0.5
}

fn cross_2d(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_in_tri_2d(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let c1 = cross_2d(a, b, p);
    let c2 = cross_2d(b, c, p);
    let c3 = cross_2d(c, a, p);
    c1 >= -1e-6 && c2 >= -1e-6 && c3 >= -1e-6
}

fn earclip_2d(pts: &[Vec2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 { return Vec::new(); }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area_2d(pts) < 0.0 {
        idx.reverse();
    }
    let mut tris = Vec::new();
    let mut guard = n * n + 8;
    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let len = idx.len();
        let mut clipped = false;
        for i in 0..len {
            let ia = idx[(i + len - 1) % len];
            let ib = idx[i];
            let ic = idx[(i + 1) % len];
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross_2d(a, b, c) <= 1e-6 { continue; }
            let mut has_inside = false;
            for &k in &idx {
                if k == ia || k == ib || k == ic { continue; }
                if point_in_tri_2d(pts[k], a, b, c) {
                    has_inside = true;
                    break;
                }
            }
            if !has_inside {
                tris.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped { break; }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

fn make_extrude(pts: &[Vec2], depth: f32) -> Mesh {
    let mut m = Mesh::new();
    let n = pts.len();
    if n < 3 {
        return make_box(1.0, 1.0, depth.max(0.1), 1);
    }
    let hd = depth * 0.5;
    let tris = earclip_2d(pts);

    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let inv_dx = 1.0 / (max_x - min_x).max(1e-5);
    let inv_dy = 1.0 / (max_y - min_y).max(1e-5);

    // Front cap (+Z) — normalized [0..1] UV across polygon bounds
    let nf = Vec3::new(0.0, 0.0, 1.0);
    let sf = m.positions.len() as u32;
    for p in pts {
        m.push_vert(
            Vec3::new(p.x, p.y, hd),
            nf,
            Vec2::new((p.x - min_x) * inv_dx, (p.y - min_y) * inv_dy),
        );
    }
    for [a, b, c] in &tris {
        m.push_tri(sf + *a as u32, sf + *b as u32, sf + *c as u32);
    }

    // Back cap (-Z) — normalized [0..1] UV across polygon bounds
    let nb = Vec3::new(0.0, 0.0, -1.0);
    let sb = m.positions.len() as u32;
    for p in pts {
        m.push_vert(
            Vec3::new(p.x, p.y, -hd),
            nb,
            Vec2::new((p.x - min_x) * inv_dx, (p.y - min_y) * inv_dy),
        );
    }
    for [a, b, c] in &tris {
        m.push_tri(sb + *a as u32, sb + *c as u32, sb + *b as u32);
    }

    // Side walls — each face gets clean [0..1] U along edge, [0..1] V along depth (-hd..+hd)
    let ccw = signed_area_2d(pts) >= 0.0;
    for i in 0..n {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % n];
        let edge = Vec2::new(p1.x - p0.x, p1.y - p0.y);
        let sn = if ccw { Vec3::new(edge.y, -edge.x, 0.0).norm() } else { Vec3::new(-edge.y, edge.x, 0.0).norm() };
        let a = m.push_vert(Vec3::new(p0.x, p0.y, -hd), sn, Vec2::new(0.0, 0.0));
        let b = m.push_vert(Vec3::new(p1.x, p1.y, -hd), sn, Vec2::new(1.0, 0.0));
        let c = m.push_vert(Vec3::new(p1.x, p1.y, hd), sn, Vec2::new(1.0, 1.0));
        let d = m.push_vert(Vec3::new(p0.x, p0.y, hd), sn, Vec2::new(0.0, 1.0));
        if ccw { m.push_quad(a, b, c, d); } else { m.push_quad(a, d, c, b); }
    }
    m
}

fn catmull_rom(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    let c0 = p1 * 2.0;
    let c1 = p2 - p0;
    let c2 = p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3;
    let c3 = -p0 + p1 * 3.0 - p2 * 3.0 + p3;
    (c0 + c1 * t + c2 * t2 + c3 * t3) * 0.5
}

fn resample_catmull(pts: &[Vec3], steps_per_seg: usize, closed: bool) -> Vec<Vec3> {
    let n = pts.len();
    if n < 3 { return pts.to_vec(); }
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segs * steps_per_seg + 1);
    for i in 0..segs {
        let p0 = if closed { pts[(i + n - 1) % n] } else { pts[i.saturating_sub(1)] };
        let p1 = pts[i % n];
        let p2 = pts[(i + 1) % n];
        let p3 = if closed { pts[(i + 2) % n] } else { pts[(i + 2).min(n - 1)] };
        for s in 0..steps_per_seg {
            out.push(catmull_rom(p0, p1, p2, p3, s as f32 / steps_per_seg as f32));
        }
    }
    if !closed { out.push(pts[n - 1]); }
    out
}

fn make_rounded_box(w: f32, h: f32, d: f32, bevel: f32, seg: u32) -> Mesh {
    let r = bevel.clamp(0.005, w.min(h).min(d) * 0.45);
    let s = seg.clamp(2, 6);
    let mut m = make_box(w, h, d, s * 2);
    let ix = (w * 0.5 - r).max(0.0);
    let iy = (h * 0.5 - r).max(0.0);
    let iz = (d * 0.5 - r).max(0.0);
    for i in 0..m.positions.len() {
        let p = Vec3::from_arr(m.positions[i]);
        let clamped = Vec3::new(p.x.clamp(-ix, ix), p.y.clamp(-iy, iy), p.z.clamp(-iz, iz));
        let diff = p - clamped;
        let len = diff.len();
        if len > 1e-6 {
            let n = diff / len;
            m.positions[i] = (clamped + n * r).to_arr();
            m.normals[i] = n.to_arr();
        }
    }
    m.weld(1e-4);
    m.project_uv("box", 1.0);
    m
}

// Beveled Cylinder — separate crisp flat caps (ZERO radial star-pinching!) + smooth chamfered rim
fn make_rounded_cylinder(rt: f32, rb: f32, h: f32, bevel: f32, seg: u32) -> Mesh {
    let b = bevel.clamp(0.004, (rt.min(rb) * 0.45).min(h * 0.35));
    let hh = h * 0.5;
    let r_top_in = (rt - b).max(0.001);
    let r_bot_in = (rb - b).max(0.001);

    // Side wall + beveled rings only (no flat center poles in lathe)
    let pts = vec![
        Vec2::new(r_bot_in, -hh),
        Vec2::new((rb - b * 0.29).max(0.001), -hh + b * 0.29),
        Vec2::new(rb, -hh + b),
        Vec2::new(rt, hh - b),
        Vec2::new((rt - b * 0.29).max(0.001), hh - b * 0.29),
        Vec2::new(r_top_in, hh),
    ];
    let mut m = make_lathe(&pts, seg);

    // Clean separate top flat cap with exact (0,1,0) normals
    let nt = Vec3::new(0.0, 1.0, 0.0);
    let ct = m.push_vert(Vec3::new(0.0, hh, 0.0), nt, Vec2::new(0.5, 0.5));
    let st = m.positions.len() as u32;
    for ix in 0..=seg {
        let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
        m.push_vert(Vec3::new(c * r_top_in, hh, s * r_top_in), nt, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
    }
    for ix in 0..seg { m.push_tri(ct, st + ix + 1, st + ix); }

    // Clean separate bottom flat cap with exact (0,-1,0) normals
    let nb = Vec3::new(0.0, -1.0, 0.0);
    let cb = m.push_vert(Vec3::new(0.0, -hh, 0.0), nb, Vec2::new(0.5, 0.5));
    let sb = m.positions.len() as u32;
    for ix in 0..=seg {
        let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
        m.push_vert(Vec3::new(c * r_bot_in, -hh, s * r_bot_in), nb, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
    }
    for ix in 0..seg { m.push_tri(cb, sb + ix, sb + ix + 1); }

    m
}

fn make_spring(r: f32, tube: f32, turns: f32, height: f32) -> Mesh {
    let steps = ((turns.max(0.5) * 24.0) as usize).clamp(16, 240);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = t * turns * TAU;
        pts.push(Vec3::new(a.cos() * r, (t - 0.5) * height, a.sin() * r));
    }
    make_tube_from_points(&pts, tube, 10, false)
}

// Smooth Bi-Cubic Catmull-Rom Multi-Section Loft (smooth around rings AND along Z + '!' crease support!)
// Format: "z0:x0,y0;x1,y1!;...|z1:x0,y0;..." — every cross-section has matching ring vertex count
fn make_loft(spec: &str, subdiv_z: u32) -> Mesh {
    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    let mut creases: Vec<Vec<bool>> = Vec::new();
    for sec in spec.split('|').filter(|s| !s.trim().is_empty()) {
        let Some((z_str, pts_str)) = sec.trim().split_once(':') else { continue };
        let z: f32 = z_str.trim().parse().unwrap_or(0.0);
        let mut ring = Vec::new();
        let mut cr = Vec::new();
        for pair in pts_str.split(';').filter(|p| !p.trim().is_empty()) {
            let p_clean = pair.trim();
            let is_crease = p_clean.ends_with('!');
            let p_body = p_clean.trim_end_matches('!');
            let mut it = p_body.split(',');
            let x: f32 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
            let y: f32 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
            ring.push(Vec3::new(x, y, z));
            cr.push(is_crease);
        }
        if ring.len() >= 3 {
            rings.push(ring);
            creases.push(cr);
        }
    }
    if rings.len() < 2 {
        return make_box(1.0, 1.0, 2.0, 2);
    }
    let raw_ring_len = rings[0].len();
    let mut filtered_rings = Vec::new();
    let mut filtered_creases = Vec::new();
    for (r, c) in rings.into_iter().zip(creases.into_iter()) {
        if r.len() == raw_ring_len {
            filtered_rings.push(r);
            filtered_creases.push(c);
        }
    }
    let rings = filtered_rings;
    if rings.len() < 2 {
        return make_box(1.0, 1.0, 2.0, 2);
    }

    // 1. Closed Catmull-Rom resampling AROUND each cross-section ring (eliminates faceted polygons!)
    let ring_steps: usize = if raw_ring_len <= 14 && subdiv_z >= 3 { 3 } else if raw_ring_len <= 20 && subdiv_z >= 2 { 2 } else { 1 };
    let resampled_rings: Vec<Vec<Vec3>> = rings
        .iter()
        .enumerate()
        .map(|(ri, ring)| {
            if ring_steps == 1 {
                return ring.clone();
            }
            let n = ring.len();
            let cr = &filtered_creases[ri];
            let mut out = Vec::with_capacity(n * ring_steps);
            for i in 0..n {
                let p1 = ring[i];
                let p2 = ring[(i + 1) % n];
                let p0 = if cr[i] { p1 } else { ring[(i + n - 1) % n] };
                let p3 = if cr[(i + 1) % n] { p2 } else { ring[(i + 2) % n] };
                for k in 0..ring_steps {
                    let t = k as f32 / ring_steps as f32;
                    if cr[i] && cr[(i + 1) % n] {
                        out.push(p1 + (p2 - p1) * t);
                    } else {
                        out.push(catmull_rom(p0, p1, p2, p3, t));
                    }
                }
            }
            out
        })
        .collect();
    let ring_len = resampled_rings[0].len();

    // 2. Smoothly interpolate rings along Z using Catmull-Rom splines
    let steps = subdiv_z.clamp(1, 8) as usize;
    let n_sec = resampled_rings.len();
    let mut smooth_rings: Vec<Vec<Vec3>> = Vec::new();
    for s in 0..(n_sec - 1) {
        let r0 = &resampled_rings[s.saturating_sub(1)];
        let r1 = &resampled_rings[s];
        let r2 = &resampled_rings[s + 1];
        let r3 = &resampled_rings[(s + 2).min(n_sec - 1)];
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            let mut interp = Vec::with_capacity(ring_len);
            for vi in 0..ring_len {
                interp.push(catmull_rom(r0[vi], r1[vi], r2[vi], r3[vi], t));
            }
            smooth_rings.push(interp);
        }
    }
    smooth_rings.push(resampled_rings[n_sec - 1].clone());

    let mut m = Mesh::new();
    let nr = smooth_rings.len();
    for (ri, ring) in smooth_rings.iter().enumerate() {
        let v = ri as f32 / (nr - 1).max(1) as f32;
        for (vi, &p) in ring.iter().enumerate() {
            let u = vi as f32 / ring_len as f32;
            m.push_vert(p, Vec3::new(0.0, 1.0, 0.0), Vec2::new(u, v));
        }
        // Duplicate seam vertex for clean UV wrap
        m.push_vert(ring[0], Vec3::new(0.0, 1.0, 0.0), Vec2::new(1.0, v));
    }
    let stride = (ring_len + 1) as u32;
    for ri in 0..(nr - 1) as u32 {
        for vi in 0..ring_len as u32 {
            let a = ri * stride + vi;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            m.push_quad(a, b, c, d);
        }
    }

    // Front & back end caps
    for &(ring_idx, flip) in &[(0usize, true), (nr - 1, false)] {
        let ring = &smooth_rings[ring_idx];
        let mut c = Vec3::ZERO;
        for &p in ring { c = c + p; }
        c = c / ring_len as f32;
        let cn = if flip { Vec3::new(0.0, 0.0, -1.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let ci = m.push_vert(c, cn, Vec2::new(0.5, 0.5));
        let base = m.positions.len() as u32;
        for &p in ring { m.push_vert(p, cn, Vec2::new(p.x * 0.5 + 0.5, p.y * 0.5 + 0.5)); }
        for vi in 0..ring_len as u32 {
            let nxt = (vi + 1) % ring_len as u32;
            if flip { m.push_tri(ci, base + nxt, base + vi); }
            else { m.push_tri(ci, base + vi, base + nxt); }
        }
    }

    m.compute_smooth_normals();
    m.project_uv("box", 0.5);
    m
}

fn make_tube_from_points(pts: &[Vec3], radius: f32, rseg: u32, closed: bool) -> Mesh {
    let mut m = Mesh::new();
    let n = pts.len();
    if n < 2 { return make_cylinder(radius, radius, 1.0, rseg, 1); }
    let total = if closed { n + 1 } else { n };
    for i in 0..total {
        let idx = i % n;
        let prev = if i == 0 { if closed { pts[n - 1] } else { pts[0] } } else { pts[(i - 1) % n] };
        let next = if i + 1 >= total { if closed { pts[0] } else { pts[n - 1] } } else { pts[(i + 1) % n] };
        let tan = (next - prev).norm();
        let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = tan.cross(up).norm();
        let binorm = side.cross(tan).norm();
        let v = i as f32 / (total - 1).max(1) as f32;
        for j in 0..=rseg {
            let u = j as f32 / rseg as f32;
            let (sa, ca) = (u * TAU).sin_cos();
            let dir = (side * ca + binorm * sa).norm();
            m.push_vert(pts[idx] + dir * radius, dir, Vec2::new(u, v * 4.0));
        }
    }
    let stride = rseg + 1;
    for i in 0..(total - 1) as u32 {
        for j in 0..rseg {
            let a = i * stride + j;
            m.push_quad(a, a + 1, a + stride + 1, a + stride);
        }
    }
    m
}

fn make_terrain(w: f32, d: f32, amp: f32, scale: f32, seg: u32, seed: i32) -> Mesh {
    let mut m = make_plane(w, d, seg, seg);
    for p in &mut m.positions {
        p[1] = fbm3(p[0] * scale, 0.5, p[2] * scale, seed) * amp;
    }
    m.compute_smooth_normals();
    m
}

fn make_gear(teeth: u32, radius: f32, height: f32) -> Mesh {
    let n = teeth.clamp(4, 48);
    let inner = radius * 0.78;
    let mut pts = Vec::with_capacity((n * 4) as usize);
    for i in 0..n {
        let a0 = (i as f32 / n as f32) * TAU;
        let a1 = ((i as f32 + 0.25) / n as f32) * TAU;
        let a2 = ((i as f32 + 0.45) / n as f32) * TAU;
        let a3 = ((i as f32 + 0.75) / n as f32) * TAU;
        pts.push(Vec2::new(a0.cos() * inner, a0.sin() * inner));
        pts.push(Vec2::new(a1.cos() * radius, a1.sin() * radius));
        pts.push(Vec2::new(a2.cos() * radius, a2.sin() * radius));
        pts.push(Vec2::new(a3.cos() * inner, a3.sin() * inner));
    }
    make_extrude(&pts, height)
}

fn make_arch(w: f32, h: f32, d: f32, thick: f32) -> Mesh {
    let mut m = Mesh::new();
    let hw = w * 0.5;
    let t = thick.clamp(0.05, hw * 0.8);
    let r_out = hw;
    let r_in = (hw - t).max(0.05);
    let wall_h = (h - r_out).max(0.1);
    let mut lp = make_box(t, wall_h, d, 1);
    lp.transform(Mat4::from_trs([-hw + t * 0.5, wall_h * 0.5, 0.0], [0.0; 3], [1.0; 3]));
    m.merge(&lp);
    let mut rp = make_box(t, wall_h, d, 1);
    rp.transform(Mat4::from_trs([hw - t * 0.5, wall_h * 0.5, 0.0], [0.0; 3], [1.0; 3]));
    m.merge(&rp);
    let segs = 12u32;
    let r_mid = (r_out + r_in) * 0.5;
    let seg_len = (PI * r_out / segs as f32) * 1.08;
    for i in 0..segs {
        let ang = ((i as f32 + 0.5) / segs as f32) * PI;
        let x = ang.cos() * r_mid;
        let y = wall_h + ang.sin() * r_mid;
        let mut blk = make_box(seg_len, t, d, 1);
        blk.transform(Mat4::from_trs([x, y, 0.0], [0.0, 0.0, (ang - PI * 0.5).to_degrees()], [1.0; 3]));
        m.merge(&blk);
    }
    m
}

fn make_stairs(steps: u32, w: f32, h: f32, d: f32) -> Mesh {
    let n = steps.clamp(2, 32);
    let step_h = h / n as f32;
    let step_d = d / n as f32;
    let mut m = Mesh::new();
    for i in 0..n {
        let ch = step_h * (i + 1) as f32;
        let mut blk = make_box(w, ch, step_d, 1);
        blk.transform(Mat4::from_trs([0.0, ch * 0.5, -d * 0.5 + step_d * (i as f32 + 0.5)], [0.0; 3], [1.0; 3]));
        m.merge(&blk);
    }
    m
}

// Compact 5x7 bitmap 3D typography (zero font files needed!)
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110,0b10001,0b10001,0b11111,0b10001,0b10001,0b10001],
        'B' => [0b11110,0b10001,0b10001,0b11110,0b10001,0b10001,0b11110],
        'C' => [0b01110,0b10001,0b10000,0b10000,0b10000,0b10001,0b01110],
        'D' => [0b11100,0b10010,0b10001,0b10001,0b10001,0b10010,0b11100],
        'E' => [0b11111,0b10000,0b10000,0b11110,0b10000,0b10000,0b11111],
        'F' => [0b11111,0b10000,0b10000,0b11110,0b10000,0b10000,0b10000],
        'G' => [0b01110,0b10001,0b10000,0b10111,0b10001,0b10001,0b01110],
        'H' => [0b10001,0b10001,0b10001,0b11111,0b10001,0b10001,0b10001],
        'I' => [0b01110,0b00100,0b00100,0b00100,0b00100,0b00100,0b01110],
        'J' => [0b00111,0b00010,0b00010,0b00010,0b10010,0b10010,0b01100],
        'K' => [0b10001,0b10010,0b10100,0b11000,0b10100,0b10010,0b10001],
        'L' => [0b10000,0b10000,0b10000,0b10000,0b10000,0b10000,0b11111],
        'M' => [0b10001,0b11011,0b10101,0b10101,0b10001,0b10001,0b10001],
        'N' => [0b10001,0b11001,0b10101,0b10011,0b10001,0b10001,0b10001],
        'O' | '0' => [0b01110,0b10001,0b10001,0b10001,0b10001,0b10001,0b01110],
        'P' => [0b11110,0b10001,0b10001,0b11110,0b10000,0b10000,0b10000],
        'Q' => [0b01110,0b10001,0b10001,0b10001,0b10101,0b10010,0b01101],
        'R' => [0b11110,0b10001,0b10001,0b11110,0b10100,0b10010,0b10001],
        'S' => [0b01111,0b10000,0b10000,0b01110,0b00001,0b00001,0b11110],
        'T' => [0b11111,0b00100,0b00100,0b00100,0b00100,0b00100,0b00100],
        'U' => [0b10001,0b10001,0b10001,0b10001,0b10001,0b10001,0b01110],
        'V' => [0b10001,0b10001,0b10001,0b10001,0b10001,0b01010,0b00100],
        'W' => [0b10001,0b10001,0b10001,0b10101,0b10101,0b11011,0b10001],
        'X' => [0b10001,0b10001,0b01010,0b00100,0b01010,0b10001,0b10001],
        'Y' => [0b10001,0b10001,0b01010,0b00100,0b00100,0b00100,0b00100],
        'Z' => [0b11111,0b00001,0b00010,0b00100,0b01000,0b10000,0b11111],
        '1' => [0b00100,0b01100,0b00100,0b00100,0b00100,0b00100,0b01110],
        '2' => [0b01110,0b10001,0b00001,0b00110,0b01000,0b10000,0b11111],
        '3' => [0b11110,0b00001,0b00001,0b01110,0b00001,0b00001,0b11110],
        '4' => [0b10010,0b10010,0b10010,0b11111,0b00010,0b00010,0b00010],
        '5' => [0b11111,0b10000,0b11110,0b00001,0b00001,0b10001,0b01110],
        '6' => [0b01110,0b10000,0b11110,0b10001,0b10001,0b10001,0b01110],
        '7' => [0b11111,0b00001,0b00010,0b00100,0b01000,0b01000,0b01000],
        '8' => [0b01110,0b10001,0b10001,0b01110,0b10001,0b10001,0b01110],
        '9' => [0b01110,0b10001,0b10001,0b01111,0b00001,0b00001,0b01110],
        '-' => [0,0,0,0b11111,0,0,0],
        '!' => [0b00100,0b00100,0b00100,0b00100,0b00100,0,0b00100],
        '.' => [0,0,0,0,0,0,0b00100],
        _ => [0; 7],
    }
}

fn make_text3d(text: &str, depth: f32, size: f32) -> Mesh {
    let mut m = Mesh::new();
    let s = (size / 7.0).max(0.04);
    let chars: Vec<char> = text.chars().take(32).collect();
    let total_w = chars.len() as f32 * 6.0 * s;
    let start_x = -total_w * 0.5;
    let cell = make_box(s * 1.02, s * 1.02, depth.max(0.05), 1);

    for (ci, ch) in chars.into_iter().enumerate() {
        let rows = glyph_5x7(ch);
        let cx = start_x + ci as f32 * 6.0 * s;
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits & (1 << (4 - rx))) != 0 {
                    let mut b = cell.clone();
                    b.transform(Mat4::from_trs(
                        [cx + rx as f32 * s, (6 - ry) as f32 * s, 0.0],
                        [0.0; 3],
                        [1.0; 3],
                    ));
                    m.merge(&b);
                }
            }
        }
    }
    m
}

// --- AAA VFX Geometry Primitives (clean continuous UVs for scrolling/polar shaders) ---

pub fn make_vfx_quad(w: f32, h: f32) -> Mesh {
    let mut m = Mesh::new();
    let hw = w * 0.5;
    let hh = h * 0.5;
    let n = Vec3::new(0.0, 0.0, 1.0);
    let a = m.push_vert(Vec3::new(-hw, -hh, 0.0), n, Vec2::new(0.0, 0.0));
    let b = m.push_vert(Vec3::new(hw, -hh, 0.0), n, Vec2::new(1.0, 0.0));
    let c = m.push_vert(Vec3::new(hw, hh, 0.0), n, Vec2::new(1.0, 1.0));
    let d = m.push_vert(Vec3::new(-hw, hh, 0.0), n, Vec2::new(0.0, 1.0));
    m.push_quad(a, b, c, d);
    m
}

// Curved tapered 3D sword-slash ribbon mesh (U along arc 0..1, V inner->outer 0..1)
pub fn make_vfx_arc(inner_r: f32, outer_r: f32, sweep_deg: f32, twist_deg: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(8) as usize;
    let sweep = sweep_deg.to_radians();
    let twist = twist_deg.to_radians();
    let start = -sweep * 0.5;
    let up = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=s {
        let u = i as f32 / s as f32;
        let ang = start + u * sweep;
        let (sa, ca) = ang.sin_cos();
        let taper = (u * std::f32::consts::PI).sin().max(0.0).powf(0.45);
        let r0 = inner_r + (outer_r - inner_r) * (1.0 - taper) * 0.35;
        let r1 = outer_r;
        let lift = (u - 0.5) * twist * (outer_r - inner_r) * 0.6;
        m.push_vert(Vec3::new(ca * r0, -lift * 0.35, sa * r0), up, Vec2::new(u, 0.0));
        m.push_vert(Vec3::new(ca * r1, lift, sa * r1), up, Vec2::new(u, 1.0));
    }
    for i in 0..s {
        let base = (i * 2) as u32;
        m.push_quad(base, base + 1, base + 3, base + 2);
    }
    m.compute_smooth_normals();
    m
}

// Energy dome / forcefield hemisphere (open bottom, clean spherical UVs)
pub fn make_vfx_dome(radius: f32, height: f32, seg: u32, rings: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(12) as usize;
    let r = rings.max(6) as usize;
    for j in 0..=r {
        let v = j as f32 / r as f32;
        let phi = v * std::f32::consts::FRAC_PI_2;
        let ring_r = radius * phi.cos();
        let y = height * phi.sin();
        for i in 0..=s {
            let u = i as f32 / s as f32;
            let theta = u * std::f32::consts::TAU;
            let (st, ct) = theta.sin_cos();
            let p = Vec3::new(ct * ring_r, y, st * ring_r);
            let n = Vec3::new(ct * phi.cos(), phi.sin(), st * phi.cos()).norm();
            m.push_vert(p, n, Vec2::new(u, v));
        }
    }
    let row = (s + 1) as u32;
    for j in 0..r {
        for i in 0..s {
            let a = j as u32 * row + i as u32;
            let b = a + 1;
            let c = a + row + 1;
            let d = a + row;
            m.push_quad(a, b, c, d);
        }
    }
    m
}

// Hollow open-ended tapered cone/beam/vortex funnel (continuous wrap U, bottom->top V)
pub fn make_vfx_cone(r_bot: f32, r_top: f32, height: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(12) as usize;
    let rings = 6usize;
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        let rad = r_bot + (r_top - r_bot) * v;
        let y = (v - 0.5) * height;
        for i in 0..=s {
            let u = i as f32 / s as f32;
            let theta = u * std::f32::consts::TAU;
            let (st, ct) = theta.sin_cos();
            let n = Vec3::new(ct, (r_bot - r_top) / height.max(0.01), st).norm();
            m.push_vert(Vec3::new(ct * rad, y, st * rad), n, Vec2::new(u, v));
        }
    }
    let row = (s + 1) as u32;
    for j in 0..rings {
        for i in 0..s {
            let a = j as u32 * row + i as u32;
            let b = a + 1;
            let c = a + row + 1;
            let d = a + row;
            m.push_quad(a, b, c, d);
        }
    }
    m
}

// Flat radial disc/ring for ground AoE, magic circles, shockwaves (centered UV 0..1)
pub fn make_vfx_ring(inner_r: f32, outer_r: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(16) as usize;
    let up = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=s {
        let u = i as f32 / s as f32;
        let theta = u * std::f32::consts::TAU;
        let (st, ct) = theta.sin_cos();
        let r0 = inner_r.max(0.0);
        let r1 = outer_r.max(r0 + 0.01);
        let uv0 = Vec2::new(0.5 + ct * (r0 / r1) * 0.5, 0.5 + st * (r0 / r1) * 0.5);
        let uv1 = Vec2::new(0.5 + ct * 0.5, 0.5 + st * 0.5);
        m.push_vert(Vec3::new(ct * r0, 0.0, st * r0), up, uv0);
        m.push_vert(Vec3::new(ct * r1, 0.0, st * r1), up, uv1);
    }
    for i in 0..s {
        let base = (i * 2) as u32;
        m.push_quad(base, base + 1, base + 3, base + 2);
    }
    m
}

pub fn create_primitive(kind: &str, params: &[String]) -> Mesh {
    match kind.to_lowercase().as_str() {
        "box" | "cube" => {
            let w = param_f(params, 0, 1.0);
            let h = param_f(params, 1, w);
            let d = param_f(params, 2, w);
            let seg = param_u(params, 3, 1, 1, 16);
            make_box(w, h, d, seg)
        }
        "rbox" | "bbox" => {
            let w = param_f(params, 0, 1.0);
            let h = param_f(params, 1, w);
            let d = param_f(params, 2, w);
            let bev = param_f(params, 3, w.min(h).min(d) * 0.12);
            let seg = param_u(params, 4, 3, 2, 6);
            make_rounded_box(w, h, d, bev, seg)
        }
        "rcyl" | "bcyl" => {
            let rt = param_f(params, 0, 0.5);
            let rb = param_f(params, 1, rt);
            let h = param_f(params, 2, 1.0);
            let bev = param_f(params, 3, rt.min(rb).min(h) * 0.1);
            let seg = param_u(params, 4, 28, 8, 64);
            make_rounded_cylinder(rt, rb, h, bev, seg)
        }
        "spring" | "helix" => {
            make_spring(param_f(params, 0, 0.5), param_f(params, 1, 0.08), param_f(params, 2, 4.0), param_f(params, 3, 1.6))
        }
        "loft" => {
            make_loft(params.first().map(|s| s.as_str()).unwrap_or(""), param_u(params, 1, 4, 1, 8))
        }
        "sdf" | "sculpt" | "meta" => {
            crate::sdf::build_sdf_mesh(params.first().map(|s| s.as_str()).unwrap_or(""), param_u(params, 1, 42, 16, 72))
        }
        "sphere" | "ball" => make_sphere(param_f(params, 0, 0.5), param_u(params, 1, 24, 6, 48), param_u(params, 2, 16, 4, 32)),
        "cyl" | "cylinder" => {
            let rt = param_f(params, 0, 0.5);
            make_cylinder(rt, param_f(params, 1, rt), param_f(params, 2, 1.0), param_u(params, 3, 20, 3, 48), param_u(params, 4, 1, 1, 16))
        }
        "cone" => make_cylinder(0.0, param_f(params, 0, 0.5), param_f(params, 1, 1.0), param_u(params, 2, 20, 3, 48), 1),
        "pyramid" => {
            let mut m = make_cylinder(0.0, param_f(params, 0, 0.6), param_f(params, 1, 1.0), param_u(params, 2, 4, 3, 16), 1);
            m.make_flat();
            m
        }
        "torus" | "donut" => make_torus(param_f(params, 0, 0.6), param_f(params, 1, 0.2), param_u(params, 2, 14, 6, 32), param_u(params, 3, 28, 8, 48)),
        "knot" => make_torus_knot(param_f(params, 0, 0.6), param_f(params, 1, 0.16), param_f(params, 2, 2.0), param_f(params, 3, 3.0)),
        "plane" | "floor" => {
            let w = param_f(params, 0, 4.0);
            let ws = param_u(params, 2, 1, 1, 48);
            make_plane(w, param_f(params, 1, w), ws, param_u(params, 3, ws, 1, 48))
        }
        "capsule" => make_capsule(param_f(params, 0, 0.35), param_f(params, 1, 0.8), param_u(params, 2, 18, 6, 36)),
        "ico" => make_icosahedron(param_f(params, 0, 0.6), param_u(params, 1, 1, 0, 3)),
        "dodeca" => {
            let mut m = make_icosahedron(param_f(params, 0, 0.6), 0);
            m.make_flat();
            m
        }
        "ring" => make_ring(param_f(params, 0, 0.3), param_f(params, 1, 0.6), param_u(params, 2, 24, 6, 48)),
        "lathe" => make_lathe(&parse_points_2d(params.first().map(|s| s.as_str()).unwrap_or("")), param_u(params, 1, 24, 6, 48)),
        "extrude" => make_extrude(&parse_points_2d(params.first().map(|s| s.as_str()).unwrap_or("")), param_f(params, 1, 0.4)),
        "tube" => {
            let raw = parse_points_3d(params.first().map(|s| s.as_str()).unwrap_or(""));
            let smooth = resample_catmull(&raw, 6, false);
            make_tube_from_points(&smooth, param_f(params, 1, 0.1), param_u(params, 2, 14, 4, 24), false)
        }
        "terrain" => make_terrain(
            param_f(params, 0, 8.0), param_f(params, 1, param_f(params, 0, 8.0)),
            param_f(params, 2, 1.2), param_f(params, 3, 0.45), param_u(params, 4, 32, 4, 64), param_f(params, 5, 1.0) as i32
        ),
        "gear" => make_gear(param_u(params, 0, 12, 4, 48), param_f(params, 1, 0.8), param_f(params, 2, 0.25)),
        "arch" => make_arch(param_f(params, 0, 2.0), param_f(params, 1, 2.4), param_f(params, 2, 0.5), param_f(params, 3, 0.35)),
        "stairs" => make_stairs(param_u(params, 0, 8, 2, 32), param_f(params, 1, 1.4), param_f(params, 2, 2.0), param_f(params, 3, 2.4)),
        "text" => make_text3d(params.first().map(|s| s.as_str()).unwrap_or("MESHFORGE"), param_f(params, 1, 0.25), param_f(params, 2, 1.0)),
        "vfx_quad" | "billboard" | "quad" => make_vfx_quad(param_f(params, 0, 1.6), param_f(params, 1, param_f(params, 0, 1.6))),
        "empty" | "pivot" | "group" => Mesh::new(),
        "vfx_arc" | "slash" => make_vfx_arc(param_f(params, 0, 0.65), param_f(params, 1, 1.65), param_f(params, 2, 210.0), param_f(params, 3, 25.0), param_u(params, 4, 32, 8, 64)),
        "vfx_dome" | "dome" => make_vfx_dome(param_f(params, 0, 1.2), param_f(params, 1, param_f(params, 0, 1.2)), param_u(params, 2, 28, 12, 48), param_u(params, 3, 14, 6, 24)),
        "vfx_cone" | "beam" => make_vfx_cone(param_f(params, 0, 0.45), param_f(params, 1, 1.1), param_f(params, 2, 2.2), param_u(params, 3, 28, 12, 48)),
        "vfx_ring" | "disc" => make_vfx_ring(param_f(params, 0, 0.0), param_f(params, 1, 1.6), param_u(params, 2, 36, 12, 64)),
        _ => make_box(1.0, 1.0, 1.0, 1),
    }
}

pub fn apply_modifiers(mesh: &mut Mesh, mods: &[String]) {
    for raw in mods {
        let (kind, arg_str) = match raw.split_once(':') {
            Some((k, a)) => (k.trim().to_lowercase(), a),
            None => (raw.trim().to_lowercase(), ""),
        };
        let args: Vec<&str> = arg_str.split(',').filter(|s| !s.is_empty()).collect();
        let arg_f = |i: usize, def: f32| args.get(i).and_then(|s| s.trim().parse().ok()).unwrap_or(def);

        match kind.as_str() {
            "subdiv" => {
                let iters = (arg_f(0, 1.0).round() as u32).clamp(1, 3);
                let smooth = arg_f(1, 0.35);
                for _ in 0..iters {
                    mesh.subdivide_smooth(smooth);
                }
            }
            "solidify" | "shell" => mesh.solidify(arg_f(0, 0.08)),
            "bevel" => {
                let amt = arg_f(0, 0.35).clamp(0.05, 0.85);
                mesh.subdivide_smooth(amt);
                mesh.compute_autosmooth_normals(38.0);
            }
            "autosmooth" | "crease" => {
                mesh.compute_autosmooth_normals(arg_f(0, 35.0));
            }
            "wireframe" => mesh.to_wireframe_mesh(arg_f(0, 0.03)),
            "voxelize" | "voxel" => mesh.voxelize(arg_f(0, 0.14)),
            "uv" => {
                let mode = args.first().copied().unwrap_or("box");
                let scale = arg_f(1, 1.0);
                mesh.project_uv(mode, scale);
            }
            "twist" => {
                let deg = arg_f(0, 90.0);
                let (mn, mx) = mesh.bounds();
                let h = (mx.y - mn.y).max(1e-4);
                for p in &mut mesh.positions {
                    let (s, c) = (((p[1] - mn.y) / h - 0.5) * deg.to_radians()).sin_cos();
                    let (x, z) = (p[0], p[2]);
                    p[0] = x * c - z * s;
                    p[2] = x * s + z * c;
                }
                mesh.compute_smooth_normals();
            }
            "bend" => {
                let rad = arg_f(0, 45.0).to_radians();
                if rad.abs() > 1e-3 {
                    let (mn, mx) = mesh.bounds();
                    let h = (mx.y - mn.y).max(1e-4);
                    let r = h / rad;
                    for p in &mut mesh.positions {
                        let theta = ((p[1] - mn.y) / h) * rad;
                        let x = p[0];
                        p[0] = r - theta.cos() * (r - x);
                        p[1] = mn.y + theta.sin() * (r - x);
                    }
                    mesh.compute_smooth_normals();
                }
            }
            "taper" => {
                let factor = arg_f(0, 0.5);
                let (mn, mx) = mesh.bounds();
                let h = (mx.y - mn.y).max(1e-4);
                for p in &mut mesh.positions {
                    let sc = lerp_f32(1.0, factor, (p[1] - mn.y) / h);
                    p[0] *= sc;
                    p[2] *= sc;
                }
                mesh.compute_smooth_normals();
            }
            "noise" | "displace" => {
                let (amp, freq, seed) = (arg_f(0, 0.12), arg_f(1, 2.2), arg_f(2, 1.0) as i32);
                for i in 0..mesh.positions.len() {
                    let (p, n) = (mesh.positions[i], mesh.normals[i]);
                    let d = fbm3(p[0] * freq, p[1] * freq, p[2] * freq, seed) * amp;
                    mesh.positions[i] = [p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d];
                }
                mesh.compute_smooth_normals();
            }
            "inflate" => {
                let amt = arg_f(0, 0.08);
                for i in 0..mesh.positions.len() {
                    let (p, n) = (mesh.positions[i], mesh.normals[i]);
                    mesh.positions[i] = [p[0] + n[0] * amt, p[1] + n[1] * amt, p[2] + n[2] * amt];
                }
                mesh.compute_smooth_normals();
            }
            "spherify" => {
                let amt = arg_f(0, 0.5).clamp(0.0, 1.0);
                let (mn, mx) = mesh.bounds();
                let center = (mn + mx) * 0.5;
                let rad = ((mx - mn).len() * 0.5).max(1e-4);
                for p in &mut mesh.positions {
                    let v = Vec3::from_arr(*p) - center;
                    let l = v.len().max(1e-5);
                    *p = (center + v * (lerp_f32(l, rad, amt) / l)).to_arr();
                }
                mesh.compute_smooth_normals();
            }
            "flatten" => {
                let axis = args.first().copied().unwrap_or("y").trim().to_lowercase();
                let lim = arg_f(1, 0.0);
                for p in &mut mesh.positions {
                    match axis.as_str() {
                        "y" => if p[1] < lim { p[1] = lim; },
                        "-y" => if p[1] > lim { p[1] = lim; },
                        "x" => if p[0] < lim { p[0] = lim; },
                        "z" => if p[2] < lim { p[2] = lim; },
                        _ => {}
                    }
                }
                mesh.compute_smooth_normals();
            }
            "mirror" => {
                let axis = args.first().copied().unwrap_or("x").trim().to_lowercase();
                let off = arg_f(1, 0.0);
                let mut clone = mesh.clone();
                for p in &mut clone.positions {
                    match axis.as_str() {
                        "y" => p[1] = -p[1] + off * 2.0,
                        "z" => p[2] = -p[2] + off * 2.0,
                        _ => p[0] = -p[0] + off * 2.0,
                    }
                }
                for n in &mut clone.normals {
                    match axis.as_str() {
                        "y" => n[1] = -n[1],
                        "z" => n[2] = -n[2],
                        _ => n[0] = -n[0],
                    }
                }
                for tri in clone.indices.chunks_exact_mut(3) { tri.swap(1, 2); }
                mesh.merge(&clone);
            }
            "array" => {
                let count = (arg_f(0, 3.0).round() as usize).clamp(2, 32);
                let (dx, dy, dz) = (arg_f(1, 1.2), arg_f(2, 0.0), arg_f(3, 0.0));
                let (rx, ry, rz) = (arg_f(4, 0.0), arg_f(5, 0.0), arg_f(6, 0.0));
                let orig = mesh.clone();
                let mut combined = Mesh::new();
                for i in 0..count {
                    let f = i as f32;
                    let mut inst = orig.clone();
                    inst.transform(Mat4::from_trs([dx * f, dy * f, dz * f], [rx * f, ry * f, rz * f], [1.0; 3]));
                    combined.merge(&inst);
                }
                *mesh = combined;
            }
            "decimate" | "lod" => {
                let ratio = arg_f(0, 0.5).clamp(0.08, 0.98);
                *mesh = crate::lod::decimate_mesh(mesh, ratio);
            }
            "cloth" | "drape" => {
                let wind = arg_f(0, 1.4);
                let grav = arg_f(1, 9.8);
                let steps = (arg_f(2, 28.0).round() as usize).clamp(4, 80);
                let phase = arg_f(3, 0.0);
                simulate_cloth_pbd(mesh, wind, grav, steps, phase);
            }
            "flat" => mesh.make_flat(),
            "smooth" => mesh.compute_smooth_normals(),
            _ => {}
        }
    }
}

// Compute vertex POSITION deltas for glTF 2.0 Morph Targets / Blendshapes (Godot / UE5 / Roblox)
pub fn compute_morph_deltas(mesh: &Mesh, kind: &str, amount: f32) -> Vec<[f32; 3]> {
    let (bmin, bmax) = mesh.bounds();
    let center = (bmin + bmax) * 0.5;
    let size = (bmax - bmin).max(Vec3::new(0.01, 0.01, 0.01));
    let k = kind.to_lowercase();
    let mut out = Vec::with_capacity(mesh.positions.len());

    for (i, &p) in mesh.positions.iter().enumerate() {
        let v = Vec3::from_arr(p);
        let n = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
        let rel = v - center;
        let d = match k.as_str() {
            "inflate" | "puff" => n * amount,
            "squash" => Vec3::new(rel.x * amount * 0.65, -rel.y * amount * 0.65, rel.z * amount * 0.65),
            "stretch" => Vec3::new(-rel.x * amount * 0.45, rel.y * amount * 0.75, -rel.z * amount * 0.45),
            "twist" => {
                let ang = (rel.y / size.y) * amount * 1.8;
                let (sa, ca) = ang.sin_cos();
                let nx = rel.x * ca - rel.z * sa;
                let nz = rel.x * sa + rel.z * ca;
                Vec3::new(nx - rel.x, 0.0, nz - rel.z)
            }
            "smile" | "expr" => {
                // Pulls upper front cheek/mouth region smoothly upward & outward
                let front = ((rel.z / (size.z * 0.5)).clamp(0.0, 1.0)).powi(2);
                let side = (rel.x.abs() / (size.x * 0.5)).clamp(0.0, 1.0);
                Vec3::new(rel.x.signum() * side * front * amount * 0.3, side * front * amount * 0.45, front * amount * 0.2)
            }
            "damage" | "dent" => {
                let h = fbm3(v.x * 5.0 + 1.3, v.y * 5.0 - 2.1, v.z * 5.0 + 0.7, 19) - 0.5;
                let side = if rel.x > 0.0 { 1.0 } else { 0.25 };
                -n * (h.abs() * amount * 1.8 * side)
            }
            _ => {
                // noise / organic pulse
                let h = fbm3(v.x * 3.5, v.y * 3.5, v.z * 3.5, 7) - 0.5;
                n * (h * amount * 2.0)
            }
        };
        out.push(d.to_arr());
    }
    out
}

// Fast Position-Based Verlet Cloth Physics (zero-dep, <2ms, pins top-most edge!)
pub fn simulate_cloth_pbd(mesh: &mut Mesh, wind: f32, grav: f32, steps: usize, phase: f32) {
    let n = mesh.positions.len();
    if n < 4 || mesh.indices.len() < 6 {
        return;
    }
    let (bmin, bmax) = mesh.bounds();
    let height = bmax.y - bmin.y;
    let depth = (bmax.z - bmin.z).max(0.05);
    let is_xz_plane = height < 0.02;

    let mut pos: Vec<Vec3> = mesh.positions.iter().map(|&p| Vec3::from_arr(p)).collect();
    let mut prev = pos.clone();
    let pinned: Vec<bool> = if is_xz_plane {
        let pin_z = bmin.z + depth * 0.04;
        pos.iter().map(|p| p.z <= pin_z).collect()
    } else {
        let pin_y = bmax.y - height.max(0.05) * 0.04;
        pos.iter().map(|p| p.y >= pin_y).collect()
    };

    let mut edge_set = std::collections::HashSet::new();
    let mut edges: Vec<(usize, usize, f32)> = Vec::new();
    for tri in mesh.indices.chunks_exact(3) {
        let pairs = [(tri[0] as usize, tri[1] as usize), (tri[1] as usize, tri[2] as usize), (tri[2] as usize, tri[0] as usize)];
        for (a, b) in pairs {
            let k = if a < b { (a, b) } else { (b, a) };
            if edge_set.insert(k) {
                let rest = (pos[a] - pos[b]).len().max(1e-4);
                edges.push((a, b, rest));
            }
        }
    }

    let dt = 0.024f32;
    let dt2 = dt * dt;
    let damp = 0.965f32;

    for step in 0..steps {
        let t = phase + step as f32 * dt * 4.5;
        for i in 0..n {
            if pinned[i] { continue; }
            let vel = (pos[i] - prev[i]) * damp;
            prev[i] = pos[i];
            let acc = if is_xz_plane {
                let wave = (pos[i].x * 3.2 + pos[i].z * 2.4 + t).sin() * 0.55 + (pos[i].x * 6.0 - t * 1.4).cos() * 0.45;
                let fy = wind * (0.55 + 0.65 * wave);
                let fx = wind * 0.18 * (pos[i].z * 3.0 + t * 0.8).cos();
                Vec3::new(fx, fy, grav * 0.18)
            } else {
                let wave = (pos[i].x * 3.2 + pos[i].y * 2.1 + t).sin() * 0.55 + (pos[i].x * 6.5 - t * 1.4).cos() * 0.45;
                let fz = wind * (0.65 + 0.55 * wave);
                let fx = wind * 0.18 * (pos[i].y * 3.0 + t * 0.8).cos();
                Vec3::new(fx, -grav * 0.18, fz)
            };
            pos[i] = pos[i] + vel + acc * dt2;
        }
        for _ in 0..4 {
            for &(a, b, rest) in &edges {
                let diff = pos[b] - pos[a];
                let d = diff.len();
                if d < 1e-6 { continue; }
                let corr = diff * ((d - rest) / d);
                match (pinned[a], pinned[b]) {
                    (true, true) => {}
                    (true, false) => pos[b] = pos[b] - corr,
                    (false, true) => pos[a] = pos[a] + corr,
                    (false, false) => {
                        pos[a] = pos[a] + corr * 0.5;
                        pos[b] = pos[b] - corr * 0.5;
                    }
                }
            }
        }
    }

    for i in 0..n {
        mesh.positions[i] = pos[i].to_arr();
    }
    mesh.compute_smooth_normals();
}

// Fast Local 3D Sculpt Brush (Grab / Inflate / Dent / Smooth) for both AI DSL & Interactive Studio!
pub fn apply_sculpt_brush(mesh: &mut Mesh, brush: &str, center_local: Vec3, radius: f32, strength: f32, dir_local: Vec3) {
    let r = radius.max(0.02);
    let r2 = r * r;
    let b = brush.to_lowercase();
    if b == "smooth" {
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); mesh.positions.len()];
        for tri in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            adj[i0].push(i1); adj[i0].push(i2);
            adj[i1].push(i0); adj[i1].push(i2);
            adj[i2].push(i0); adj[i2].push(i1);
        }
        let orig = mesh.positions.clone();
        for i in 0..mesh.positions.len() {
            let p = Vec3::from_arr(orig[i]);
            let d2 = (p - center_local).len_sq();
            if d2 >= r2 || adj[i].is_empty() { continue; }
            let fall = (1.0 - (d2 / r2).sqrt()).powi(2) * strength.clamp(0.0, 1.0);
            let mut avg = Vec3::ZERO;
            for &nb in &adj[i] { avg = avg + Vec3::from_arr(orig[nb]); }
            avg = avg / (adj[i].len() as f32);
            mesh.positions[i] = p.lerp(avg, fall).to_arr();
        }
    } else {
        for i in 0..mesh.positions.len() {
            let p = Vec3::from_arr(mesh.positions[i]);
            let d2 = (p - center_local).len_sq();
            if d2 >= r2 { continue; }
            let u = 1.0 - (d2 / r2).sqrt();
            let fall = u * u * (3.0 - 2.0 * u);
            let n = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            let delta = match b.as_str() {
                "dent" | "carve" | "pinch" => -n * (strength * fall),
                "grab" | "pull" => dir_local * (strength * fall),
                _ => n * (strength * fall),
            };
            mesh.positions[i] = (p + delta).to_arr();
        }
    }
    mesh.compute_smooth_normals();
}
