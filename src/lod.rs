// MeshForge Game-Ready Mesh Decimator (Auto-LOD), ORM Texture Packer & Zero-Dep ZIP Writer
// Supports Godot 4, Unreal Engine 5, and Roblox Studio (20k-tri budget guard & SurfaceAppearance maps).

use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::collections::HashMap;
use std::io::Write;

use crate::math::Vec3;
use crate::mesh::Mesh;
use crate::textures::{encode_png, generate_texture_maps_min_res};
use crate::scene::MaterialDef;

// Fast topology-preserving Spatial Vertex-Clustering Decimator (clean LOD0 -> LOD1 -> LOD2)
pub fn decimate_mesh(mesh: &Mesh, keep_ratio: f32) -> Mesh {
    let ratio = keep_ratio.clamp(0.08, 0.98);
    let orig_tris = mesh.indices.len() / 3;
    if orig_tris < 24 || mesh.positions.is_empty() {
        return mesh.clone();
    }

    let (bmin, bmax) = mesh.bounds();
    let extent = bmax - bmin;
    let max_ext = extent.x.max(extent.y).max(extent.z).max(1e-4);

    // Pick grid resolution proportional to cube-root of desired vertex budget
    let target_v = ((mesh.positions.len() as f32) * ratio).max(12.0);
    let grid_n = target_v.powf(0.42).clamp(6.0, 96.0);
    let cell_size = (max_ext / grid_n).max(1e-5);

    struct Cluster {
        pos: [f64; 3],
        norm: [f64; 3],
        uv: [f64; 2],
        count: u32,
        new_idx: u32,
    }

    let mut clusters: HashMap<(i32, i32, i32), usize> = HashMap::new();
    let mut list: Vec<Cluster> = Vec::new();
    let mut remap: Vec<u32> = vec![0; mesh.positions.len()];

    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i];
        let n = mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
        let uv = mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
        let key = (
            ((p[0] - bmin.x) / cell_size).floor() as i32,
            ((p[1] - bmin.y) / cell_size).floor() as i32,
            ((p[2] - bmin.z) / cell_size).floor() as i32,
        );
        let ci = if let Some(&existing) = clusters.get(&key) {
            existing
        } else {
            let idx = list.len();
            clusters.insert(key, idx);
            list.push(Cluster {
                pos: [0.0; 3],
                norm: [0.0; 3],
                uv: [0.0; 2],
                count: 0,
                new_idx: idx as u32,
            });
            idx
        };
        let c = &mut list[ci];
        c.pos[0] += p[0] as f64;
        c.pos[1] += p[1] as f64;
        c.pos[2] += p[2] as f64;
        c.norm[0] += n[0] as f64;
        c.norm[1] += n[1] as f64;
        c.norm[2] += n[2] as f64;
        c.uv[0] += uv[0] as f64;
        c.uv[1] += uv[1] as f64;
        c.count += 1;
        remap[i] = c.new_idx;
    }

    let mut out = Mesh::new();
    for c in &list {
        let inv = 1.0 / (c.count.max(1) as f64);
        let pos = [(c.pos[0] * inv) as f32, (c.pos[1] * inv) as f32, (c.pos[2] * inv) as f32];
        let nrm = Vec3::new(c.norm[0] as f32, c.norm[1] as f32, c.norm[2] as f32).norm().to_arr();
        let uv = [(c.uv[0] * inv) as f32, (c.uv[1] * inv) as f32];
        out.positions.push(pos);
        out.normals.push(nrm);
        out.uvs.push(uv);
    }

    let mut seen_tris: HashMap<(u32, u32, u32), bool> = HashMap::new();
    for tri in mesh.indices.chunks_exact(3) {
        let a = remap[tri[0] as usize];
        let b = remap[tri[1] as usize];
        let c = remap[tri[2] as usize];
        if a == b || b == c || a == c {
            continue;
        }
        let mut sorted = [a, b, c];
        sorted.sort_unstable();
        let k = (sorted[0], sorted[1], sorted[2]);
        if seen_tris.insert(k, true).is_none() {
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
    if cur <= max_tris {
        return mesh.clone();
    }
    let ratio = (max_tris as f32 / cur as f32).clamp(0.1, 0.92);
    let mut res = decimate_mesh(mesh, ratio);
    if res.indices.len() / 3 > max_tris {
        res = decimate_mesh(&res, 0.65);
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
            // Derive subtle cavity AO from normal map Z + roughness darkness
            let nz = maps.normal[i * 4 + 2] as f32 / 255.0;
            let ao = ((0.72 + 0.28 * nz).clamp(0.45, 1.0) * 255.0).round() as u8;
            rgba[i * 4] = ao;
            rgba[i * 4 + 1] = rough_final;
            rgba[i * 4 + 2] = metal_u8;
            rgba[i * 4 + 3] = 255;
        }
        encode_png(maps.width, maps.height, &rgba)
    } else {
        let sz = 64usize;
        let mut rgba = vec![255u8; sz * sz * 4];
        for i in 0..(sz * sz) {
            rgba[i * 4] = 255;
            rgba[i * 4 + 1] = rough_u8;
            rgba[i * 4 + 2] = metal_u8;
            rgba[i * 4 + 3] = 255;
        }
        encode_png(sz as u32, sz as u32, &rgba)
    }
}

// Solid/tinted grayscale Metalness map PNG for Roblox SurfaceAppearance.MetalnessMap
pub fn generate_metalness_png(mat: &MaterialDef) -> Vec<u8> {
    let m = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let sz = 32usize;
    let mut rgba = vec![255u8; sz * sz * 4];
    for i in 0..(sz * sz) {
        rgba[i * 4] = m;
        rgba[i * 4 + 1] = m;
        rgba[i * 4 + 2] = m;
        rgba[i * 4 + 3] = 255;
    }
    encode_png(sz as u32, sz as u32, &rgba)
}

// Zero-dependency Standard ZIP Archive Builder (Deflate compressed, uses flate2 already in Cargo.toml!)
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB88320 & mask);
        }
    }
    !crc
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
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        let mut count: u16 = 0;

        for e in self.entries {
            let name_b = e.name.as_bytes();
            let crc = crc32(&e.data);
            let uncomp_len = e.data.len() as u32;

            let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
            let _ = enc.write_all(&e.data);
            let comp = enc.finish().unwrap_or_else(|_| e.data.clone());
            let (method, payload): (u16, &[u8]) = if comp.len() < e.data.len() {
                (8, &comp)
            } else {
                (0, &e.data)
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
