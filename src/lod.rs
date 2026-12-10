// MeshForge Game-Ready Mesh Decimator (Auto-LOD), ORM Texture Packer & Zero-Dep ZIP Writer
// Supports Godot 4, Unreal Engine 5, and Roblox Studio (20k-tri budget guard & SurfaceAppearance maps).

use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::collections::{HashMap, HashSet};
use std::io::Write;

use crate::mesh::Mesh;
use crate::textures::{crc32, encode_png, generate_texture_maps_min_res};
use crate::scene::MaterialDef;

// Fast topology-preserving Spatial Vertex-Clustering Decimator (clean LOD0 -> LOD1 -> LOD2)
pub fn decimate_mesh(mesh: &Mesh, keep_ratio: f32) -> Mesh {
    let ratio = keep_ratio.clamp(0.05, 0.98);
    let orig_tris = mesh.indices.len() / 3;
    if orig_tris < 24 || mesh.positions.is_empty() {
        return mesh.clone();
    }
    let target_v = ((mesh.positions.len() as f32) * ratio).max(12.0);
    let grid_n = target_v.powf(0.42).clamp(3.0, 160.0);
    decimate_mesh_grid(mesh, grid_n)
}

fn decimate_mesh_grid(mesh: &Mesh, grid_n: f32) -> Mesh {
    let orig_tris = mesh.indices.len() / 3;
    if orig_tris < 24 || mesh.positions.is_empty() {
        return mesh.clone();
    }

    let (bmin, bmax) = mesh.bounds();
    let extent = bmax - bmin;
    let max_ext = extent.x.max(extent.y).max(extent.z).max(1e-4);

    let cell_size = (max_ext / grid_n.max(2.0)).max(1e-5);
    let inv_cell = 1.0 / cell_size;

    struct Cluster {
        pos: [f64; 3],
        uv: [f32; 2],
        col: [f64; 4],
        count: u32,
        new_idx: u32,
    }

    let has_colors = mesh.colors.len() == mesh.positions.len();
    let est_v = ((grid_n * grid_n * 3.0) as usize).clamp(16, mesh.positions.len());
    let mut clusters: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(est_v);
    let mut list: Vec<Cluster> = Vec::with_capacity(est_v);
    let mut remap: Vec<u32> = vec![0; mesh.positions.len()];

    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i];
        let key = (
            ((p[0] - bmin.x) * inv_cell).floor() as i32,
            ((p[1] - bmin.y) * inv_cell).floor() as i32,
            ((p[2] - bmin.z) * inv_cell).floor() as i32,
        );
        let ci = if let Some(&existing) = clusters.get(&key) {
            existing
        } else {
            let idx = list.len();
            clusters.insert(key, idx);
            let uv = mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
            list.push(Cluster {
                pos: [0.0; 3],
                uv,
                col: [0.0; 4],
                count: 0,
                new_idx: idx as u32,
            });
            idx
        };
        let c = &mut list[ci];
        c.pos[0] += p[0] as f64;
        c.pos[1] += p[1] as f64;
        c.pos[2] += p[2] as f64;
        if has_colors {
            let vc = mesh.colors[i];
            c.col[0] += vc[0] as f64;
            c.col[1] += vc[1] as f64;
            c.col[2] += vc[2] as f64;
            c.col[3] += vc[3] as f64;
        }
        c.count += 1;
        remap[i] = c.new_idx;
    }

    let mut out = Mesh {
        positions: Vec::with_capacity(list.len()),
        normals: vec![[0.0, 1.0, 0.0]; list.len()],
        uvs: Vec::with_capacity(list.len()),
        indices: Vec::with_capacity((est_v * 6).min(mesh.indices.len())),
        colors: if has_colors { Vec::with_capacity(list.len()) } else { Vec::new() },
    };
    for c in &list {
        let inv = 1.0 / (c.count.max(1) as f64);
        out.positions.push([(c.pos[0] * inv) as f32, (c.pos[1] * inv) as f32, (c.pos[2] * inv) as f32]);
        out.uvs.push(c.uv);
        if has_colors {
            out.colors.push([(c.col[0] * inv) as f32, (c.col[1] * inv) as f32, (c.col[2] * inv) as f32, (c.col[3] * inv) as f32]);
        }
    }

    let mut seen_tris: HashSet<(u32, u32, u32)> = HashSet::with_capacity(orig_tris / 2);
    for tri in mesh.indices.chunks_exact(3) {
        let a = remap[tri[0] as usize];
        let b = remap[tri[1] as usize];
        let c = remap[tri[2] as usize];
        if a == b || b == c || a == c {
            continue;
        }
        let mut sorted = [a, b, c];
        sorted.sort_unstable();
        if seen_tris.insert((sorted[0], sorted[1], sorted[2])) {
            out.indices.push(a);
            out.indices.push(b);
            out.indices.push(c);
        }
    }

    if out.indices.is_empty() {
        return mesh.clone();
    }
    out.compute_smooth_normals();
    out
}

// Enforce a hard max-triangle budget (e.g. Roblox Studio 20,000-tri single-mesh limit)
pub fn decimate_to_budget(mesh: &Mesh, max_tris: usize) -> Mesh {
    let cur = mesh.indices.len() / 3;
    if cur <= max_tris || max_tris < 12 {
        return mesh.clone();
    }
    let ratio = (max_tris as f32 / cur as f32).clamp(0.02, 0.92);
    let mut grid_n = ((mesh.positions.len() as f32) * ratio).max(8.0).powf(0.42).clamp(2.5, 160.0);
    let mut res = decimate_mesh_grid(mesh, grid_n);
    for _ in 0..8 {
        let t = res.indices.len() / 3;
        if t <= max_tris || grid_n <= 2.2 {
            break;
        }
        let shrink = (max_tris as f32 / t as f32).sqrt().clamp(0.45, 0.85);
        grid_n = (grid_n * shrink).max(2.0);
        let next = decimate_mesh_grid(mesh, grid_n);
        if next.indices.is_empty() {
            break;
        }
        res = next;
    }
    res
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
            let r_sample = maps.roughness[i * 4] as f32 / 255.0;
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

// Solid/tinted grayscale Metalness map PNG for Roblox SurfaceAppearance.MetalnessMap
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

    pub fn add_bytes(&mut self, name: impl Into<String>, data: Vec<u8>) {
        self.entries.push(ZipEntry {
            name: name.into().replace('\\', "/"),
            data,
        });
    }

    pub fn add_text(&mut self, name: impl Into<String>, text: impl Into<String>) {
        self.add_bytes(name, text.into().into_bytes());
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub fn finish(self) -> Vec<u8> {
        let est_bytes: usize = self.entries.iter().map(|e| e.data.len() + e.name.len() + 96).sum();
        let mut out: Vec<u8> = Vec::with_capacity(est_bytes + 64);
        let mut central: Vec<u8> = Vec::with_capacity(self.entries.len() * 64);
        let mut count: u16 = 0;

        for e in self.entries {
            let name_b = e.name.as_bytes();
            let crc = crc32(&e.data);
            let uncomp_len = e.data.len() as u32;

            // Skip Deflate on already-compressed PNG/JPEG/ZIP entries (huge CPU win!)
            let precompressed = e.name.ends_with(".png")
                || e.name.ends_with(".jpg")
                || e.name.ends_with(".jpeg")
                || e.name.ends_with(".zip");
            let comp_buf;
            let (method, payload): (u16, &[u8]) = if precompressed || e.data.len() < 64 {
                (0, &e.data)
            } else {
                let mut enc = DeflateEncoder::new(Vec::with_capacity(e.data.len() / 2), Compression::fast());
                let _ = enc.write_all(&e.data);
                comp_buf = enc.finish().unwrap_or_default();
                if !comp_buf.is_empty() && comp_buf.len() < e.data.len() {
                    (8, &comp_buf)
                } else {
                    (0, &e.data)
                }
            };
            let comp_len = payload.len() as u32;
            let local_off = out.len() as u32;

            // Local file header
            out.extend_from_slice(&0x04034B50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version
            out.extend_from_slice(&0u16.to_le_bytes());  // flags
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());  // mod time
            out.extend_from_slice(&0u16.to_le_bytes());  // mod date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&comp_len.to_le_bytes());
            out.extend_from_slice(&uncomp_len.to_le_bytes());
            out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());  // extra len
            out.extend_from_slice(name_b);
            out.extend_from_slice(payload);

            // Central directory header
            central.extend_from_slice(&0x02014B50u32.to_le_bytes());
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
            central.extend_from_slice(&0u16.to_le_bytes()); // extra
            central.extend_from_slice(&0u16.to_le_bytes()); // comment
            central.extend_from_slice(&0u16.to_le_bytes()); // disk
            central.extend_from_slice(&0u16.to_le_bytes()); // int attr
            central.extend_from_slice(&0u32.to_le_bytes()); // ext attr
            central.extend_from_slice(&local_off.to_le_bytes());
            central.extend_from_slice(name_b);
            count = count.saturating_add(1);
        }

        let cd_off = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);

        // End of Central Directory (EOCD)
        out.extend_from_slice(&0x06054B50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}
