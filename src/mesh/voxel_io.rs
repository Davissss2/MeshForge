// Editable VoxelGrid Sculpting + Zero-Dep MagicaVoxel (.vox RIFF 150) Binary Importer & Exporter

use std::collections::HashMap;

use crate::math::Vec3;
use super::voxel_forge::{
    build_voxel_mesh_from_cells, solid_fill_cells, VoxelCell, VoxelMergeOpts,
};
use super::Mesh;

#[derive(Clone, Debug)]
pub struct VoxelGrid {
    pub cell_size: f32,
    pub cells: HashMap<(i32, i32, i32), VoxelCell>,
}

impl VoxelGrid {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size: cell_size.clamp(0.015, 1.0),
            cells: HashMap::new(),
        }
    }

    pub fn from_cells(cell_size: f32, cells: HashMap<(i32, i32, i32), VoxelCell>) -> Self {
        Self { cell_size: cell_size.clamp(0.015, 1.0), cells }
    }

    fn bounds_i(&self, min_w: Vec3, max_w: Vec3) -> ((i32, i32, i32), (i32, i32, i32)) {
        let cs = self.cell_size;
        (
            ((min_w.x / cs).floor() as i32, (min_w.y / cs).floor() as i32, (min_w.z / cs).floor() as i32),
            ((max_w.x / cs).ceil() as i32, (max_w.y / cs).ceil() as i32, (max_w.z / cs).ceil() as i32),
        )
    }

    pub fn op_shape(&mut self, shape: &str, center: Vec3, dims: [f32; 3], mode: &str, cell: VoxelCell) {
        let cs = self.cell_size;
        let hx = (dims[0] * 0.5).max(cs * 0.5);
        let hy = (dims[1] * 0.5).max(cs * 0.5);
        let hz = (dims[2] * 0.5).max(cs * 0.5);
        let (lo, hi) = self.bounds_i(
            center - Vec3::new(hx, hy, hz),
            center + Vec3::new(hx, hy, hz),
        );
        let sh = shape.to_ascii_lowercase();
        for gz in lo.2..=hi.2 {
            let pz = gz as f32 * cs - center.z;
            for gy in lo.1..=hi.1 {
                let py = gy as f32 * cs - center.y;
                for gx in lo.0..=hi.0 {
                    let px = gx as f32 * cs - center.x;
                    let inside = match sh.as_str() {
                        "sphere" | "sph" | "ell" | "ball" => {
                            let dx = px / hx;
                            let dy = py / hy;
                            let dz = pz / hz;
                            dx * dx + dy * dy + dz * dz <= 1.0
                        }
                        "cyl" | "cylinder" => {
                            let dx = px / hx;
                            let dz = pz / hz;
                            py.abs() <= hy && (dx * dx + dz * dz) <= 1.0
                        }
                        _ => px.abs() <= hx && py.abs() <= hy && pz.abs() <= hz,
                    };
                    if !inside { continue; }
                    match mode {
                        "sub" | "carve" => { self.cells.remove(&(gx, gy, gz)); }
                        "paint" => {
                            if let Some(existing) = self.cells.get_mut(&(gx, gy, gz)) {
                                existing.rgb = cell.rgb;
                                existing.rough = cell.rough;
                                existing.metal = cell.metal;
                                existing.is_emissive = cell.is_emissive;
                            }
                        }
                        _ => { self.cells.insert((gx, gy, gz), cell); }
                    }
                }
            }
        }
    }

    pub fn mirror(&mut self, axis: &str) {
        let ax = axis.to_ascii_lowercase();
        let snap: Vec<((i32, i32, i32), VoxelCell)> = self.cells.iter().map(|(&k, &v)| (k, v)).collect();
        for ((x, y, z), c) in snap {
            let mk = match ax.as_str() {
                "y" => (x, -y, z),
                "z" => (x, y, -z),
                _ => (-x, y, z),
            };
            self.cells.entry(mk).or_insert(c);
        }
    }

    pub fn solid_fill(&mut self) {
        solid_fill_cells(&mut self.cells, 4_000_000);
    }

    /// Stamp a 2D pixel emblem directly into the voxel cells (works seamlessly with Greedy Meshing!).
    pub fn stamp_cells(&mut self, face: &str, pal: &HashMap<char, [f32; 3]>, rows: &[&str], pad: f32) -> usize {
        if self.cells.is_empty() || rows.is_empty() || pal.is_empty() { return 0; }
        let f = face.to_ascii_lowercase();
        let dir: [i32; 3] = match f.as_str() {
            "back" | "-z" => [0, 0, -1],
            "right" | "+x" => [1, 0, 0],
            "left" | "-x" => [-1, 0, 0],
            "top" | "+y" => [0, 1, 0],
            "bottom" | "-y" => [0, -1, 0],
            _ => [0, 0, 1],
        };
        let both_z = f == "both_z" || f == "z";
        let both_x = f == "both_x" || f == "x";

        let proj = |gx: i32, gy: i32, gz: i32| -> (f32, f32) {
            match f.as_str() {
                "right" | "+x" | "left" | "-x" | "both_x" | "x" => (gz as f32, gy as f32),
                "top" | "+y" | "bottom" | "-y" => (gx as f32, gz as f32),
                _ => (gx as f32, gy as f32),
            }
        };

        let mut exposed: Vec<(i32, i32, i32)> = Vec::new();
        let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for &(gx, gy, gz) in self.cells.keys() {
            let hit = if both_z {
                !self.cells.contains_key(&(gx, gy, gz + 1)) || !self.cells.contains_key(&(gx, gy, gz - 1))
            } else if both_x {
                !self.cells.contains_key(&(gx + 1, gy, gz)) || !self.cells.contains_key(&(gx - 1, gy, gz))
            } else {
                !self.cells.contains_key(&(gx + dir[0], gy + dir[1], gz + dir[2]))
            };
            if !hit { continue; }
            let (u, v) = proj(gx, gy, gz);
            umin = umin.min(u); umax = umax.max(u);
            vmin = vmin.min(v); vmax = vmax.max(v);
            exposed.push((gx, gy, gz));
        }
        let uspan = (umax - umin).max(1.0);
        let vspan = (vmax - vmin).max(1.0);
        let pad = pad.clamp(0.0, 0.42);
        let h_rows = rows.len();
        let mut painted = 0usize;
        for (gx, gy, gz) in exposed {
            let (u, v) = proj(gx, gy, gz);
            let nu = ((u - umin) / uspan - pad) / (1.0 - 2.0 * pad).max(0.05);
            let nv = ((v - vmin) / vspan - pad) / (1.0 - 2.0 * pad).max(0.05);
            if !(0.0..=1.0).contains(&nu) || !(0.0..=1.0).contains(&nv) { continue; }
            let ry = (((1.0 - nv) * h_rows as f32).floor() as usize).min(h_rows - 1);
            let row = rows[ry];
            let w_cols = row.chars().count();
            if w_cols == 0 { continue; }
            let rx = ((nu * w_cols as f32).floor() as usize).min(w_cols - 1);
            let ch = row.chars().nth(rx).unwrap_or('.');
            if ch == '.' || ch == ' ' || ch == '_' { continue; }
            if let Some(&rgb) = pal.get(&ch) {
                if let Some(c) = self.cells.get_mut(&(gx, gy, gz)) {
                    c.rgb = rgb;
                    painted += 1;
                }
            }
        }
        painted
    }

    pub fn to_mesh(&self, opts: VoxelMergeOpts) -> Mesh {
        let mut o = opts;
        o.cell_size = self.cell_size;
        build_voxel_mesh_from_cells(&self.cells, o, None)
    }
}

/// Default MagicaVoxel palette fallback (256 RGBA entries) when a `.vox` omits an RGBA chunk.
fn default_vox_palette() -> [[u8; 4]; 256] {
    let mut pal = [[200u8, 200, 200, 255]; 256];
    for i in 0..256 {
        let r = ((i * 37) % 256) as u8;
        let g = ((i * 73) % 256) as u8;
        let b = ((i * 151) % 256) as u8;
        pal[i] = [r, g, b, 255];
    }
    pal[0] = [0, 0, 0, 0];
    pal
}

/// Zero-dependency MagicaVoxel `.vox` (version 150) binary importer -> VoxelGrid + Greedy Meshed Mesh!
pub fn import_vox_bytes(bytes: &[u8], cell_size: f32) -> Result<(Mesh, VoxelGrid), String> {
    if bytes.len() < 20 || &bytes[0..4] != b"VOX " {
        return Err("invalid .vox header (expected 'VOX ')".into());
    }
    let mut pos = 8usize;
    let mut raw_voxels: Vec<(u8, u8, u8, u8)> = Vec::new();
    let mut palette = default_vox_palette();
    let mut size = (0i32, 0i32, 0i32);

    fn read_u32(b: &[u8], o: usize) -> Option<u32> {
        if o + 4 > b.len() { return None; }
        Some(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]))
    }

    while pos + 12 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let content_len = read_u32(bytes, pos + 4).unwrap_or(0) as usize;
        let _children_len = read_u32(bytes, pos + 8).unwrap_or(0) as usize;
        let cstart = pos + 12;
        if id == b"MAIN" {
            pos = cstart + content_len;
            continue;
        }
        let cend = (cstart + content_len).min(bytes.len());
        match id {
            b"SIZE" if content_len >= 12 => {
                size.0 = read_u32(bytes, cstart).unwrap_or(0) as i32;
                size.1 = read_u32(bytes, cstart + 4).unwrap_or(0) as i32;
                size.2 = read_u32(bytes, cstart + 8).unwrap_or(0) as i32;
            }
            b"XYZI" if content_len >= 4 => {
                let n = read_u32(bytes, cstart).unwrap_or(0) as usize;
                let mut o = cstart + 4;
                for _ in 0..n {
                    if o + 4 > cend { break; }
                    raw_voxels.push((bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]));
                    o += 4;
                }
            }
            b"RGBA" if content_len >= 1024 => {
                for i in 0..255 {
                    let o = cstart + i * 4;
                    palette[i + 1] = [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]];
                }
            }
            _ => {}
        }
        pos = cend;
    }

    if raw_voxels.is_empty() {
        return Err(".vox file contained 0 voxels".into());
    }
    let cs = cell_size.clamp(0.015, 1.0);
    let mut grid = VoxelGrid::new(cs);
    let cx = size.0 / 2;
    let cy = size.1 / 2;
    // MagicaVoxel is Z-up; map (x, y, z) -> MeshForge Y-up (x - cx, z, -(y - cy))
    for (vx, vy, vz, ci) in raw_voxels {
        let rgba = palette[ci as usize];
        let rgb = [rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0];
        let gx = vx as i32 - cx;
        let gy = vz as i32;
        let gz = -(vy as i32 - cy);
        grid.cells.insert((gx, gy, gz), VoxelCell { rgb, rough: 0.55, metal: 0.10, is_emissive: false });
    }
    let mesh = grid.to_mesh(VoxelMergeOpts {
        cell_size: cs,
        ao_strength: 0.52,
        jitter: 0.0,
        seed: 7,
        solid_fill: false,
        greedy: true,
        bevel: 0.0,
        max_cells: 60_000,
    });
    Ok((mesh, grid))
}

/// Zero-dependency MagicaVoxel `.vox` (version 150) binary exporter from a VoxelCell map!
pub fn export_vox_bytes(cells: &HashMap<(i32, i32, i32), VoxelCell>) -> Vec<u8> {
    if cells.is_empty() {
        return Vec::new();
    }
    let (mut min_x, mut min_y, mut min_z) = (i32::MAX, i32::MAX, i32::MAX);
    let (mut max_x, mut max_y, mut max_z) = (i32::MIN, i32::MIN, i32::MIN);
    for &(x, y, z) in cells.keys() {
        min_x = min_x.min(x); min_y = min_y.min(y); min_z = min_z.min(z);
        max_x = max_x.max(x); max_y = max_y.max(y); max_z = max_z.max(z);
    }
    // MagicaVoxel SIZE is (X, Y_depth, Z_up), max 256 per axis
    let sx = ((max_x - min_x + 1) as u32).clamp(1, 255);
    let sy = ((max_z - min_z + 1) as u32).clamp(1, 255);
    let sz = ((max_y - min_y + 1) as u32).clamp(1, 255);

    // Build up-to-255 color palette (index 1..=255) by quantization / nearest match
    let mut palette: Vec<[u8; 4]> = Vec::with_capacity(255);
    let mut color_map: HashMap<(u8, u8, u8), u8> = HashMap::new();
    let mut xyzi_bytes: Vec<u8> = Vec::with_capacity(4 + cells.len() * 4);
    xyzi_bytes.extend_from_slice(&0u32.to_le_bytes()); // placeholder count

    let mut count = 0u32;
    for (&(gx, gy, gz), cell) in cells {
        let vx = (gx - min_x).clamp(0, 254) as u8;
        let vy = (max_z - gz).clamp(0, 254) as u8;
        let vz = (gy - min_y).clamp(0, 254) as u8;
        let r = (cell.rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (cell.rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (cell.rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let qk = (r >> 2, g >> 2, b >> 2);
        let ci = if let Some(&idx) = color_map.get(&qk) {
            idx
        } else if palette.len() < 255 {
            palette.push([r, g, b, 255]);
            let idx = palette.len() as u8;
            color_map.insert(qk, idx);
            idx
        } else {
            // Find nearest existing palette entry
            let mut best_i = 1u8;
            let mut best_d = i32::MAX;
            for (pi, p) in palette.iter().enumerate() {
                let d = (p[0] as i32 - r as i32).pow(2)
                    + (p[1] as i32 - g as i32).pow(2)
                    + (p[2] as i32 - b as i32).pow(2);
                if d < best_d {
                    best_d = d;
                    best_i = (pi + 1) as u8;
                }
            }
            best_i
        };
        xyzi_bytes.extend_from_slice(&[vx, vy, vz, ci]);
        count += 1;
    }
    xyzi_bytes[0..4].copy_from_slice(&count.to_le_bytes());

    let mut size_chunk = Vec::with_capacity(24);
    size_chunk.extend_from_slice(b"SIZE");
    size_chunk.extend_from_slice(&12u32.to_le_bytes());
    size_chunk.extend_from_slice(&0u32.to_le_bytes());
    size_chunk.extend_from_slice(&sx.to_le_bytes());
    size_chunk.extend_from_slice(&sy.to_le_bytes());
    size_chunk.extend_from_slice(&sz.to_le_bytes());

    let mut xyzi_chunk = Vec::with_capacity(12 + xyzi_bytes.len());
    xyzi_chunk.extend_from_slice(b"XYZI");
    xyzi_chunk.extend_from_slice(&(xyzi_bytes.len() as u32).to_le_bytes());
    xyzi_chunk.extend_from_slice(&0u32.to_le_bytes());
    xyzi_chunk.extend_from_slice(&xyzi_bytes);

    let mut rgba_chunk = Vec::with_capacity(12 + 1024);
    rgba_chunk.extend_from_slice(b"RGBA");
    rgba_chunk.extend_from_slice(&1024u32.to_le_bytes());
    rgba_chunk.extend_from_slice(&0u32.to_le_bytes());
    for i in 0..256 {
        let col = palette.get(i).copied().unwrap_or([0, 0, 0, 255]);
        rgba_chunk.extend_from_slice(&col);
    }

    let children_len = (size_chunk.len() + xyzi_chunk.len() + rgba_chunk.len()) as u32;
    let mut out = Vec::with_capacity(20 + children_len as usize);
    out.extend_from_slice(b"VOX ");
    out.extend_from_slice(&150u32.to_le_bytes());
    out.extend_from_slice(b"MAIN");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&children_len.to_le_bytes());
    out.extend_from_slice(&size_chunk);
    out.extend_from_slice(&xyzi_chunk);
    out.extend_from_slice(&rgba_chunk);
    out
}
