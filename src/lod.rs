// MeshForge Game-Ready QEM (Quadric Error Metrics) Decimator, Auto-LOD,
// ORM Texture Packer & Zero-Dep ZIP Writer.
// Supports Godot 4, Unreal Engine 5, and Roblox Studio (20k-tri budget guard & SurfaceAppearance maps).

use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::io::Write;

use crate::mesh::Mesh;
use crate::scene::MaterialDef;
use crate::textures::{crc32, encode_png, generate_texture_maps_min_res};

/// Compact 4x4 symmetric error quadric (10 unique f64 entries).
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    #[inline]
    fn from_plane(a: f64, b: f64, c: f64, d: f64) -> Self {
        Self([
            a * a, a * b, a * c, a * d,
            b * b, b * c, b * d,
            c * c, c * d,
            d * d,
        ])
    }
    #[inline]
    fn add(self, o: Self) -> Self {
        let mut r = [0.0f64; 10];
        for i in 0..10 { r[i] = self.0[i] + o.0[i]; }
        Self(r)
    }
    #[inline]
    fn scale(self, s: f64) -> Self {
        let mut r = [0.0f64; 10];
        for i in 0..10 { r[i] = self.0[i] * s; }
        Self(r)
    }
    #[inline]
    fn eval(&self, p: [f64; 3]) -> f64 {
        let (x, y, z) = (p[0], p[1], p[2]);
        let q = &self.0;
        (q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x
            + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y
            + q[7] * z * z + 2.0 * q[8] * z + q[9]).max(0.0)
    }
    /// Solve 3x3 linear system for optimal vertex position; falls back to best endpoint/midpoint if singular.
    fn optimal_pos(&self, p0: [f64; 3], p1: [f64; 3]) -> ([f64; 3], f64, f64) {
        let q = &self.0;
        let m00 = q[0]; let m01 = q[1]; let m02 = q[2];
        let m11 = q[4]; let m12 = q[5]; let m22 = q[7];
        let det = m00 * (m11 * m22 - m12 * m12)
            - m01 * (m01 * m22 - m12 * m02)
            + m02 * (m01 * m12 - m11 * m02);
        let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5, (p0[2] + p1[2]) * 0.5];
        let mut best_p = mid;
        let mut best_t = 0.5f64;
        let mut best_e = self.eval(mid);
        let e0 = self.eval(p0);
        if e0 < best_e { best_e = e0; best_p = p0; best_t = 0.0; }
        let e1 = self.eval(p1);
        if e1 < best_e { best_e = e1; best_p = p1; best_t = 1.0; }

        if det.abs() > 1e-10 {
            let inv = 1.0 / det;
            let b0 = -q[3]; let b1 = -q[6]; let b2 = -q[8];
            let x = (b0 * (m11 * m22 - m12 * m12) - m01 * (b1 * m22 - m12 * b2) + m02 * (b1 * m12 - m11 * b2)) * inv;
            let y = (m00 * (b1 * m22 - m12 * b2) - b0 * (m01 * m22 - m12 * m02) + m02 * (m01 * b2 - b1 * m02)) * inv;
            let z = (m00 * (m11 * b2 - b1 * m12) - m01 * (m01 * b2 - b1 * m02) + b0 * (m01 * m12 - m11 * m02)) * inv;
            let cand = [x, y, z];
            // Bound solution near segment so near-degenerate quadrics never shoot spikes
            let dx = p1[0] - p0[0]; let dy = p1[1] - p0[1]; let dz = p1[2] - p0[2];
            let seg2 = (dx * dx + dy * dy + dz * dz).max(1e-12);
            let dmid2 = (x - mid[0]).powi(2) + (y - mid[1]).powi(2) + (z - mid[2]).powi(2);
            if dmid2 <= seg2 * 1.25 {
                let ec = self.eval(cand);
                if ec < best_e {
                    best_e = ec;
                    best_p = cand;
                    let proj = ((x - p0[0]) * dx + (y - p0[1]) * dy + (z - p0[2]) * dz) / seg2;
                    best_t = proj.clamp(0.0, 1.0);
                }
            }
        }
        (best_p, best_e, best_t)
    }
}

#[derive(Clone, Copy)]
struct EdgeCand {
    cost: f64,
    u: usize,
    v: usize,
    u_ver: u32,
    v_ver: u32,
}
impl PartialEq for EdgeCand { fn eq(&self, o: &Self) -> bool { self.cost == o.cost } }
impl Eq for EdgeCand {}
impl PartialOrd for EdgeCand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) }
}
impl Ord for EdgeCand {
    fn cmp(&self, o: &Self) -> Ordering { o.cost.total_cmp(&self.cost) }
}

/// True Garland-Heckbert Quadric Error Metrics (QEM) Mesh Decimator:
/// Preserves sharp silhouettes, open boundaries, UVs, and vertex colors!
pub fn decimate_mesh(mesh: &Mesh, keep_ratio: f32) -> Mesh {
    let ratio = keep_ratio.clamp(0.05, 0.98);
    let orig_tris = mesh.indices.len() / 3;
    if orig_tris < 24 || mesh.positions.is_empty() {
        return mesh.clone();
    }
    let target_tris = ((orig_tris as f32) * ratio).round().max(12.0) as usize;
    decimate_mesh_qem(mesh, target_tris)
}

pub fn decimate_to_budget(mesh: &Mesh, max_tris: usize) -> Mesh {
    let cur = mesh.indices.len() / 3;
    if cur <= max_tris || max_tris < 12 {
        return mesh.clone();
    }
    decimate_mesh_qem(mesh, max_tris)
}

pub fn decimate_mesh_qem(mesh: &Mesh, target_tris: usize) -> Mesh {
    let orig_tris = mesh.indices.len() / 3;
    if orig_tris <= target_tris || orig_tris < 16 || mesh.positions.is_empty() {
        return mesh.clone();
    }
    let has_colors = mesh.colors.len() == mesh.positions.len();

    // 1. Seam-aware spatial weld: preserve UV seams as boundary edges so decimation never tears textures!
    let (mn, mx) = mesh.bounds();
    let diag = ((mx - mn).len() as f64).max(1e-4);
    let inv_eps = 1.0 / (diag * 1e-4).max(1e-6);
    let mut wmap: HashMap<((i32, i32, i32), (i32, i32)), usize> = HashMap::with_capacity(mesh.positions.len());
    let mut kp_counts: HashMap<(i32, i32, i32), u32> = HashMap::with_capacity(mesh.positions.len());
    let mut vpos: Vec<[f64; 3]> = Vec::with_capacity(mesh.positions.len());
    let mut vuv: Vec<[f32; 2]> = Vec::with_capacity(mesh.positions.len());
    let mut vcol: Vec<[f32; 4]> = Vec::with_capacity(mesh.positions.len());
    let mut v_kp: Vec<(i32, i32, i32)> = Vec::with_capacity(mesh.positions.len());
    let mut remap = vec![0usize; mesh.positions.len()];
    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i];
        let uv = mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
        let kp = ((p[0] as f64 * inv_eps).round() as i32, (p[1] as f64 * inv_eps).round() as i32, (p[2] as f64 * inv_eps).round() as i32);
        let ku = ((uv[0] * 100.0).round() as i32, (uv[1] * 100.0).round() as i32);
        let wi = *wmap.entry((kp, ku)).or_insert_with(|| {
            let id = vpos.len();
            vpos.push([p[0] as f64, p[1] as f64, p[2] as f64]);
            vuv.push(uv);
            vcol.push(if has_colors { mesh.colors[i] } else { [1.0; 4] });
            v_kp.push(kp);
            *kp_counts.entry(kp).or_insert(0) += 1;
            id
        });
        remap[i] = wi;
    }

    let vn = vpos.len();
    // Detect UV-seam vertices (shared spatial position with >1 distinct UV coordinate)
    let mut v_seam: Vec<bool> = v_kp
        .iter()
        .map(|kp| kp_counts.get(kp).copied().unwrap_or(0) > 1)
        .collect();
    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(orig_tris);
    let mut tri_alive: Vec<bool> = Vec::with_capacity(orig_tris);
    let mut v_tris: Vec<Vec<usize>> = vec![Vec::new(); vn];
    let mut edge_cnt: HashMap<(usize, usize), u32> = HashMap::with_capacity(orig_tris * 2);

    for t in mesh.indices.chunks_exact(3) {
        let a = remap[t[0] as usize];
        let b = remap[t[1] as usize];
        let c = remap[t[2] as usize];
        if a == b || b == c || c == a { continue; }
        let ti = tris.len();
        tris.push([a, b, c]);
        tri_alive.push(true);
        v_tris[a].push(ti);
        v_tris[b].push(ti);
        v_tris[c].push(ti);
        for &(u, v) in &[(a, b), (b, c), (c, a)] {
            *edge_cnt.entry(if u < v { (u, v) } else { (v, u) }).or_insert(0) += 1;
        }
    }
    let mut alive_tris = tris.len();
    if alive_tris <= target_tris {
        return mesh.clone();
    }

    // 2. Accumulate face plane quadrics + strong boundary preservation planes
    let mut quadrics = vec![Quadric::default(); vn];
    let mut v_boundary = vec![false; vn];
    for &[a, b, c] in &tris {
        let (pa, pb, pc) = (vpos[a], vpos[b], vpos[c]);
        let e1 = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let e2 = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if len < 1e-12 { continue; }
        let (na, nb, nc) = (nx / len, ny / len, nz / len);
        let d = -(na * pa[0] + nb * pa[1] + nc * pa[2]);
        let q = Quadric::from_plane(na, nb, nc, d).scale((len * 0.5).max(1e-6));
        quadrics[a] = quadrics[a].add(q);
        quadrics[b] = quadrics[b].add(q);
        quadrics[c] = quadrics[c].add(q);

        // Add orthogonal boundary/UV-seam preservation wall quadrics so borders & UV seams hold exact shape!
        for &(u, v) in &[(a, b), (b, c), (c, a)] {
            let ek = if u < v { (u, v) } else { (v, u) };
            let is_open = edge_cnt.get(&ek).copied().unwrap_or(0) == 1;
            let is_uv_seam_edge = v_seam[u] && v_seam[v];
            if is_open || is_uv_seam_edge {
                v_boundary[u] = true;
                v_boundary[v] = true;
                let ed = [vpos[v][0] - vpos[u][0], vpos[v][1] - vpos[u][1], vpos[v][2] - vpos[u][2]];
                let bx = ed[1] * nc - ed[2] * nb;
                let by = ed[2] * na - ed[0] * nc;
                let bz = ed[0] * nb - ed[1] * na;
                let bl = (bx * bx + by * by + bz * bz).sqrt();
                if bl > 1e-10 {
                    let (ba, bb, bc) = (bx / bl, by / bl, bz / bl);
                    let bd = -(ba * vpos[u][0] + bb * vpos[u][1] + bc * vpos[u][2]);
                    let weight = if is_uv_seam_edge { diag * 8.0 } else { diag * 0.8 };
                    let bq = Quadric::from_plane(ba, bb, bc, bd).scale(weight);
                    quadrics[u] = quadrics[u].add(bq);
                    quadrics[v] = quadrics[v].add(bq);
                }
            }
        }
    }

    let eval_edge_collapse = |u: usize, v: usize, quadrics: &[Quadric], vpos: &[[f64; 3]], v_boundary: &[bool], v_seam: &[bool]| -> ([f64; 3], f64, f64) {
        let qsum = quadrics[u].add(quadrics[v]);
        // Pin interior->seam collapses directly onto the seam vertex so twins across UV seams never separate!
        if v_seam[u] && !v_seam[v] {
            return (vpos[u], qsum.eval(vpos[u]) + diag * 0.15, 0.0);
        }
        if !v_seam[u] && v_seam[v] {
            return (vpos[v], qsum.eval(vpos[v]) + diag * 0.15, 1.0);
        }
        let (p, mut cost, t) = qsum.optimal_pos(vpos[u], vpos[v]);
        if v_seam[u] && v_seam[v] {
            // Lock UV-seam edges strongly so interior edges always decimate first without tearing seams open
            cost = cost * 100.0 + diag * 100.0 + 1e4;
        } else if v_boundary[u] != v_boundary[v] {
            cost += diag * 0.05;
        }
        (p, cost, t)
    };

    // 3. Seed min-heap with all unique edges
    let mut v_alive = vec![true; vn];
    let mut v_ver = vec![0u32; vn];
    let mut heap: BinaryHeap<EdgeCand> = BinaryHeap::with_capacity(edge_cnt.len());
    for &(u, v) in edge_cnt.keys() {
        let (_, cost, _) = eval_edge_collapse(u, v, &quadrics, &vpos, &v_boundary, &v_seam);
        heap.push(EdgeCand { cost, u, v, u_ver: 0, v_ver: 0 });
    }

    // 4. Iteratively collapse lowest-error edges while guarding against normal flips
    while alive_tris > target_tris {
        let Some(cand) = heap.pop() else { break };
        if !v_alive[cand.u] || !v_alive[cand.v] || cand.u == cand.v { continue; }
        if v_ver[cand.u] != cand.u_ver || v_ver[cand.v] != cand.v_ver { continue; }

        let qsum = quadrics[cand.u].add(quadrics[cand.v]);
        let (new_p, _, t) = eval_edge_collapse(cand.u, cand.v, &quadrics, &vpos, &v_boundary, &v_seam);

        // Fold-over check: reject collapse if any surviving incident triangle flips normal
        let mut flipped = false;
        for &ti in v_tris[cand.u].iter().chain(v_tris[cand.v].iter()) {
            if !tri_alive[ti] { continue; }
            let tr = tris[ti];
            if (tr[0] == cand.u || tr[1] == cand.u || tr[2] == cand.u)
                && (tr[0] == cand.v || tr[1] == cand.v || tr[2] == cand.v)
            {
                continue;
            }
            let p0 = vpos[tr[0]]; let p1 = vpos[tr[1]]; let p2 = vpos[tr[2]];
            let on = [
                (p1[1] - p0[1]) * (p2[2] - p0[2]) - (p1[2] - p0[2]) * (p2[1] - p0[1]),
                (p1[2] - p0[2]) * (p2[0] - p0[0]) - (p1[0] - p0[0]) * (p2[2] - p0[2]),
                (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]),
            ];
            let np0 = if tr[0] == cand.u || tr[0] == cand.v { new_p } else { p0 };
            let np1 = if tr[1] == cand.u || tr[1] == cand.v { new_p } else { p1 };
            let np2 = if tr[2] == cand.u || tr[2] == cand.v { new_p } else { p2 };
            let nn = [
                (np1[1] - np0[1]) * (np2[2] - np0[2]) - (np1[2] - np0[2]) * (np2[1] - np0[1]),
                (np1[2] - np0[2]) * (np2[0] - np0[0]) - (np1[0] - np0[0]) * (np2[2] - np0[2]),
                (np1[0] - np0[0]) * (np2[1] - np0[1]) - (np1[1] - np0[1]) * (np2[0] - np0[0]),
            ];
            if on[0] * nn[0] + on[1] * nn[1] + on[2] * nn[2] < -1e-12 {
                flipped = true;
                break;
            }
        }
        if flipped { continue; }

        // Merge v -> u
        let (u, v) = (cand.u, cand.v);
        v_alive[v] = false;
        vpos[u] = new_p;
        let tf = t as f32;
        vuv[u] = [vuv[u][0] + (vuv[v][0] - vuv[u][0]) * tf, vuv[u][1] + (vuv[v][1] - vuv[u][1]) * tf];
        if has_colors {
            for k in 0..4 { vcol[u][k] = vcol[u][k] + (vcol[v][k] - vcol[u][k]) * tf; }
        }
        quadrics[u] = qsum;
        v_boundary[u] |= v_boundary[v];
        v_seam[u] |= v_seam[v];
        v_ver[u] = v_ver[u].wrapping_add(1);

        let moved_tris = std::mem::take(&mut v_tris[v]);
        for ti in moved_tris {
            if !tri_alive[ti] { continue; }
            for slot in &mut tris[ti] {
                if *slot == v { *slot = u; }
            }
            let [a, b, c] = tris[ti];
            if a == b || b == c || c == a {
                tri_alive[ti] = false;
                alive_tris -= 1;
            } else {
                v_tris[u].push(ti);
            }
        }
        // Prune dead triangles on u and collect unique neighbor vertices for re-scoring
        let mut nbrs: Vec<usize> = Vec::new();
        v_tris[u].retain(|&ti| {
            if !tri_alive[ti] { return false; }
            let [a, b, c] = tris[ti];
            if a == b || b == c || c == a {
                tri_alive[ti] = false;
                alive_tris -= 1;
                return false;
            }
            for &nv in &[a, b, c] {
                if nv != u && v_alive[nv] && !nbrs.contains(&nv) {
                    nbrs.push(nv);
                }
            }
            true
        });
        for nb in nbrs {
            let (_, cost, _) = eval_edge_collapse(u, nb, &quadrics, &vpos, &v_boundary, &v_seam);
            heap.push(EdgeCand { cost, u, v: nb, u_ver: v_ver[u], v_ver: v_ver[nb] });
        }
    }

    // 5. Compact surviving vertices and triangles into output Mesh
    let mut out_map = vec![u32::MAX; vn];
    let mut out = Mesh::new();
    for (ti, &[a, b, c]) in tris.iter().enumerate() {
        if !tri_alive[ti] || a == b || b == c || c == a { continue; }
        let mut idx = [0u32; 3];
        for (k, &vi) in [a, b, c].iter().enumerate() {
            if out_map[vi] == u32::MAX {
                let ni = out.positions.len() as u32;
                out.positions.push([vpos[vi][0] as f32, vpos[vi][1] as f32, vpos[vi][2] as f32]);
                out.normals.push([0.0, 1.0, 0.0]);
                out.uvs.push(vuv[vi]);
                if has_colors { out.colors.push(vcol[vi]); }
                out_map[vi] = ni;
            }
            idx[k] = out_map[vi];
        }
        out.push_tri(idx[0], idx[1], idx[2]);
    }
    if out.indices.is_empty() {
        return mesh.clone();
    }
    out.compute_autosmooth_normals(42.0);
    out
}

// Pack Godot 4 / Unreal Engine 5 standard ORM PNG: R = Ambient Occlusion, G = Roughness, B = Metallic
pub fn generate_orm_png(mat: &MaterialDef, res: u32) -> Vec<u8> {
    let metal_u8 = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let rough_u8 = (mat.roughness.clamp(0.04, 1.0) * 255.0).round() as u8;

    if let Some(ref recipe) = mat.texture {
        let maps = generate_texture_maps_min_res(recipe, res);
        let n = (maps.width * maps.height) as usize;
        let mut rgba = vec![255u8; n * 4];
        for i in 0..n {
            let r_sample = maps.roughness_at(i);
            let rough_final = ((mat.roughness * 0.65 + r_sample * 0.35).clamp(0.04, 1.0) * 255.0).round() as u8;
            let nz = maps.normal[i * 4 + 2] as f32 / 255.0;
            let ao = ((0.72 + 0.28 * nz).clamp(0.45, 1.0) * 255.0).round() as u8;
            rgba[i * 4] = ao;
            rgba[i * 4 + 1] = rough_final;
            rgba[i * 4 + 2] = metal_u8;
            rgba[i * 4 + 3] = 255;
        }
        encode_png(maps.width, maps.height, &rgba)
    } else {
        let sz = 4usize;
        let mut rgba = vec![255u8; sz * sz * 4];
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 255; px[1] = rough_u8; px[2] = metal_u8; px[3] = 255;
        }
        encode_png(sz as u32, sz as u32, &rgba)
    }
}

#[allow(dead_code)]
pub fn generate_metalness_png(mat: &MaterialDef) -> Vec<u8> {
    let m = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let sz = 4usize;
    let mut rgba = vec![255u8; sz * sz * 4];
    for px in rgba.chunks_exact_mut(4) {
        px[0] = m; px[1] = m; px[2] = m; px[3] = 255;
    }
    encode_png(sz as u32, sz as u32, &rgba)
}

pub struct ZipEntry {
    pub name: String,
    pub data: Vec<u8>,
}

pub struct ZipBuilder {
    entries: Vec<ZipEntry>,
}

impl ZipBuilder {
    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    pub fn add(&mut self, name: impl Into<String>, data: Vec<u8>) {
        self.entries.push(ZipEntry { name: name.into(), data });
    }

    pub fn add_bytes(&mut self, name: impl Into<String>, data: Vec<u8>) {
        self.add(name, data);
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub fn add_text(&mut self, name: impl Into<String>, text: impl Into<String>) {
        self.add(name, text.into().into_bytes());
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();

        for e in &self.entries {
            let name_b = e.name.as_bytes();
            let crc = crc32(&e.data);
            let uncomp_len = e.data.len() as u32;

            let lower = e.name.to_lowercase();
            let precompressed = lower.ends_with(".png") || lower.ends_with(".gif") || lower.ends_with(".zip");
            let (method, payload): (u16, Vec<u8>) = if precompressed || e.data.len() < 64 {
                (0, e.data.clone())
            } else {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
                let _ = enc.write_all(&e.data);
                let comp = enc.finish().unwrap_or_else(|_| e.data.clone());
                if comp.len() + 8 < e.data.len() { (8, comp) } else { (0, e.data.clone()) }
            };
            let comp_len = payload.len() as u32;
            let local_off = out.len() as u32;

            out.extend_from_slice(&0x04034b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&comp_len.to_le_bytes());
            out.extend_from_slice(&uncomp_len.to_le_bytes());
            out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_b);
            out.extend_from_slice(&payload);

            central.extend_from_slice(&0x02014b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&comp_len.to_le_bytes());
            central.extend_from_slice(&uncomp_len.to_le_bytes());
            central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&local_off.to_le_bytes());
            central.extend_from_slice(name_b);
        }

        let cd_off = out.len() as u32;
        let cd_len = central.len() as u32;
        let count = self.entries.len() as u16;
        out.extend_from_slice(&central);

        out.extend_from_slice(&0x06054b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_len.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}
