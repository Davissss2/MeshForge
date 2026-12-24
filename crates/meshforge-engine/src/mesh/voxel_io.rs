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

#[derive(Clone, Copy, Debug)]
struct VoxMatl {
    rough: f32,
    metal: f32,
    is_emissive: bool,
}

impl Default for VoxMatl {
    fn default() -> Self {
        Self { rough: 0.55, metal: 0.10, is_emissive: false }
    }
}

struct VoxModel {
    size: (i32, i32, i32),
    voxels: Vec<(u8, u8, u8, u8)>,
}

enum VoxNode {
    Trn { child: i32, trans: [i32; 3], rot: [[i32; 3]; 3] },
    Grp { children: Vec<i32> },
    Shp { model_id: i32 },
}

const VOX_ROT_ID: [[i32; 3]; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

fn decode_vox_rot(byte: u8) -> [[i32; 3]; 3] {
    let r0 = (byte & 0x03) as usize;
    let r1 = ((byte >> 2) & 0x03) as usize;
    if r0 >= 3 || r1 >= 3 || r0 == r1 {
        return VOX_ROT_ID;
    }
    let r2 = 3 - r0 - r1;
    let s0 = if (byte & 0x10) != 0 { -1 } else { 1 };
    let s1 = if (byte & 0x20) != 0 { -1 } else { 1 };
    let s2 = if (byte & 0x40) != 0 { -1 } else { 1 };
    let mut m = [[0i32; 3]; 3];
    m[0][r0] = s0;
    m[1][r1] = s1;
    m[2][r2] = s2;
    m
}

fn rot_mul(a: [[i32; 3]; 3], b: [[i32; 3]; 3]) -> [[i32; 3]; 3] {
    let mut out = [[0i32; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

fn rot_vec(r: [[i32; 3]; 3], v: [i32; 3]) -> [i32; 3] {
    [
        r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
        r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
        r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
    ]
}

fn read_u32_le(b: &[u8], o: usize) -> Option<u32> {
    if o + 4 > b.len() { return None; }
    Some(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]))
}

fn read_i32_le(b: &[u8], o: &mut usize, end: usize) -> Option<i32> {
    if *o + 4 > end { return None; }
    let v = i32::from_le_bytes([b[*o], b[*o + 1], b[*o + 2], b[*o + 3]]);
    *o += 4;
    Some(v)
}

fn read_vox_string(b: &[u8], o: &mut usize, end: usize) -> Option<String> {
    let len = read_i32_le(b, o, end)?;
    if len < 0 { return None; }
    let n = len as usize;
    if *o + n > end { return None; }
    let s = String::from_utf8_lossy(&b[*o..*o + n]).into_owned();
    *o += n;
    Some(s)
}

fn read_vox_dict(b: &[u8], o: &mut usize, end: usize) -> Option<Vec<(String, String)>> {
    let cnt = read_i32_le(b, o, end)?;
    if cnt < 0 || cnt > 4096 { return None; }
    let mut pairs = Vec::with_capacity(cnt as usize);
    for _ in 0..cnt {
        let k = read_vox_string(b, o, end)?;
        let v = read_vox_string(b, o, end)?;
        pairs.push((k, v));
    }
    Some(pairs)
}

fn write_vox_string(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as i32).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn write_vox_dict(buf: &mut Vec<u8>, pairs: &[(&str, String)]) {
    buf.extend_from_slice(&(pairs.len() as i32).to_le_bytes());
    for (k, v) in pairs {
        write_vox_string(buf, k);
        write_vox_string(buf, v);
    }
}

fn traverse_vox_graph(
    node_id: i32,
    parent_rot: [[i32; 3]; 3],
    parent_trans: [i32; 3],
    nodes: &HashMap<i32, VoxNode>,
    models: &[VoxModel],
    palette: &[[u8; 4]; 256],
    matls: &[VoxMatl; 256],
    grid: &mut VoxelGrid,
    depth: u32,
) {
    if depth > 64 { return; }
    let Some(node) = nodes.get(&node_id) else { return };
    match node {
        VoxNode::Trn { child, trans, rot } => {
            let r_world = rot_mul(parent_rot, *rot);
            let t_off = rot_vec(parent_rot, *trans);
            let t_world = [
                parent_trans[0] + t_off[0],
                parent_trans[1] + t_off[1],
                parent_trans[2] + t_off[2],
            ];
            traverse_vox_graph(*child, r_world, t_world, nodes, models, palette, matls, grid, depth + 1);
        }
        VoxNode::Grp { children } => {
            for &cid in children {
                traverse_vox_graph(cid, parent_rot, parent_trans, nodes, models, palette, matls, grid, depth + 1);
            }
        }
        VoxNode::Shp { model_id } => {
            let mid = *model_id;
            if mid < 0 || (mid as usize) >= models.len() { return; }
            let mdl = &models[mid as usize];
            let (sx, sy, sz) = mdl.size;
            for &(vx, vy, vz, ci) in &mdl.voxels {
                let hx = 2 * vx as i32 - sx + 1;
                let hy = 2 * vy as i32 - sy + 1;
                let hz = 2 * vz as i32 - sz + 1;
                let r = rot_vec(parent_rot, [hx, hy, hz]);
                let wx = r[0].div_euclid(2) + parent_trans[0];
                let wy = r[1].div_euclid(2) + parent_trans[1];
                let wz = r[2].div_euclid(2) + parent_trans[2];
                let rgba = palette[ci as usize];
                let rgb = [rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0];
                let m = matls[ci as usize];
                // MagicaVoxel Z-up -> MeshForge Y-up: (wx, wz, -wy)
                grid.cells.insert(
                    (wx, wz, -wy),
                    VoxelCell { rgb, rough: m.rough, metal: m.metal, is_emissive: m.is_emissive },
                );
            }
        }
    }
}

/// Zero-dependency MagicaVoxel `.vox` (version 150+) binary importer with full
/// `nTRN`/`nGRP`/`nSHP` multi-model scene graph transforms & `MATL` PBR material support!
pub fn import_vox_bytes(bytes: &[u8], cell_size: f32) -> Result<(Mesh, VoxelGrid), String> {
    if bytes.len() < 20 || &bytes[0..4] != b"VOX " {
        return Err("invalid .vox header (expected 'VOX ')".into());
    }
    let mut pos = 8usize;
    let mut models: Vec<VoxModel> = Vec::new();
    let mut pending_size = (0i32, 0i32, 0i32);
    let mut palette = default_vox_palette();
    let mut matls = [VoxMatl::default(); 256];
    let mut nodes: HashMap<i32, VoxNode> = HashMap::new();
    let mut referenced_children: std::collections::HashSet<i32> = std::collections::HashSet::new();

    while pos + 12 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let content_len = read_u32_le(bytes, pos + 4).unwrap_or(0) as usize;
        let _children_len = read_u32_le(bytes, pos + 8).unwrap_or(0) as usize;
        let cstart = pos + 12;
        if id == b"MAIN" {
            pos = cstart + content_len;
            continue;
        }
        let cend = (cstart + content_len).min(bytes.len());
        match id {
            b"SIZE" if content_len >= 12 => {
                pending_size.0 = read_u32_le(bytes, cstart).unwrap_or(0) as i32;
                pending_size.1 = read_u32_le(bytes, cstart + 4).unwrap_or(0) as i32;
                pending_size.2 = read_u32_le(bytes, cstart + 8).unwrap_or(0) as i32;
            }
            b"XYZI" if content_len >= 4 => {
                let n = read_u32_le(bytes, cstart).unwrap_or(0) as usize;
                let mut voxels = Vec::with_capacity(n.min((cend - cstart) / 4));
                let mut o = cstart + 4;
                for _ in 0..n {
                    if o + 4 > cend { break; }
                    voxels.push((bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]));
                    o += 4;
                }
                models.push(VoxModel { size: pending_size, voxels });
            }
            b"RGBA" if content_len >= 1024 => {
                for i in 0..255 {
                    let o = cstart + i * 4;
                    palette[i + 1] = [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]];
                }
            }
            b"MATL" => {
                let mut o = cstart;
                if let (Some(mat_id), Some(dict)) = (read_i32_le(bytes, &mut o, cend), read_vox_dict(bytes, &mut o, cend)) {
                    if (1..=255).contains(&mat_id) {
                        let mut m = matls[mat_id as usize];
                        let mut mtype = String::new();
                        let mut weight: Option<f32> = None;
                        let mut metal_explicit: Option<f32> = None;
                        let mut emit_val: f32 = 0.0;
                        for (k, v) in dict {
                            match k.as_str() {
                                "_type" => mtype = v,
                                "_rough" => {
                                    if let Ok(val) = v.parse::<f32>() {
                                        m.rough = val.clamp(0.04, 1.0);
                                    }
                                }
                                "_metal" => {
                                    if let Ok(val) = v.parse::<f32>() {
                                        metal_explicit = Some(val.clamp(0.0, 1.0));
                                    }
                                }
                                "_weight" => {
                                    if let Ok(val) = v.parse::<f32>() {
                                        weight = Some(val.clamp(0.0, 1.0));
                                    }
                                }
                                "_emit" => {
                                    if let Ok(val) = v.parse::<f32>() {
                                        emit_val = val.max(0.0);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(mv) = metal_explicit {
                            m.metal = mv;
                        } else if mtype == "_metal" {
                            m.metal = weight.unwrap_or(0.92);
                        } else if mtype == "_diffuse" || mtype == "_emit" {
                            m.metal = 0.05;
                        }
                        m.is_emissive = mtype == "_emit" || emit_val > 0.05;
                        matls[mat_id as usize] = m;
                    }
                }
            }
            b"nTRN" => {
                let mut o = cstart;
                if let Some(node_id) = read_i32_le(bytes, &mut o, cend) {
                    let _attrs = read_vox_dict(bytes, &mut o, cend);
                    if let (Some(child), Some(_reserved), Some(_layer), Some(num_frames)) = (
                        read_i32_le(bytes, &mut o, cend),
                        read_i32_le(bytes, &mut o, cend),
                        read_i32_le(bytes, &mut o, cend),
                        read_i32_le(bytes, &mut o, cend),
                    ) {
                        let mut trans = [0i32; 3];
                        let mut rot = VOX_ROT_ID;
                        if num_frames > 0 {
                            if let Some(frame0) = read_vox_dict(bytes, &mut o, cend) {
                                for (k, v) in frame0 {
                                    if k == "_t" {
                                        let parts: Vec<i32> = v
                                            .split_whitespace()
                                            .filter_map(|s| s.parse::<i32>().ok())
                                            .collect();
                                        if parts.len() >= 3 {
                                            trans = [parts[0], parts[1], parts[2]];
                                        }
                                    } else if k == "_r" {
                                        if let Ok(rb) = v.trim().parse::<u8>() {
                                            rot = decode_vox_rot(rb);
                                        }
                                    }
                                }
                            }
                        }
                        referenced_children.insert(child);
                        nodes.insert(node_id, VoxNode::Trn { child, trans, rot });
                    }
                }
            }
            b"nGRP" => {
                let mut o = cstart;
                if let Some(node_id) = read_i32_le(bytes, &mut o, cend) {
                    let _attrs = read_vox_dict(bytes, &mut o, cend);
                    if let Some(num_children) = read_i32_le(bytes, &mut o, cend) {
                        let cnt = num_children.clamp(0, 4096) as usize;
                        let mut children = Vec::with_capacity(cnt);
                        for _ in 0..cnt {
                            if let Some(cid) = read_i32_le(bytes, &mut o, cend) {
                                referenced_children.insert(cid);
                                children.push(cid);
                            }
                        }
                        nodes.insert(node_id, VoxNode::Grp { children });
                    }
                }
            }
            b"nSHP" => {
                let mut o = cstart;
                if let Some(node_id) = read_i32_le(bytes, &mut o, cend) {
                    let _attrs = read_vox_dict(bytes, &mut o, cend);
                    if let Some(num_models) = read_i32_le(bytes, &mut o, cend) {
                        if num_models > 0 {
                            if let Some(model_id) = read_i32_le(bytes, &mut o, cend) {
                                let _mattrs = read_vox_dict(bytes, &mut o, cend);
                                nodes.insert(node_id, VoxNode::Shp { model_id });
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        pos = cend;
    }

    if models.is_empty() || models.iter().all(|m| m.voxels.is_empty()) {
        return Err(".vox file contained 0 voxels".into());
    }
    let cs = cell_size.clamp(0.015, 1.0);
    let mut grid = VoxelGrid::new(cs);

    if !nodes.is_empty() {
        // Traverse scene graph from root node(s) so multi-model translations & rotations are applied accurately
        let mut roots: Vec<i32> = nodes
            .keys()
            .copied()
            .filter(|id| !referenced_children.contains(id))
            .collect();
        if roots.is_empty() && nodes.contains_key(&0) {
            roots.push(0);
        }
        roots.sort_unstable();
        for root_id in roots {
            traverse_vox_graph(root_id, VOX_ROT_ID, [0, 0, 0], &nodes, &models, &palette, &matls, &mut grid, 0);
        }
    }

    // Fallback for legacy `.vox` files without scene graph chunks (or empty traversal)
    if grid.cells.is_empty() {
        for mdl in &models {
            let cx = mdl.size.0 / 2;
            let cy = mdl.size.1 / 2;
            for &(vx, vy, vz, ci) in &mdl.voxels {
                let rgba = palette[ci as usize];
                let rgb = [rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0];
                let m = matls[ci as usize];
                let gx = vx as i32 - cx;
                let gy = vz as i32;
                let gz = -(vy as i32 - cy);
                grid.cells.insert(
                    (gx, gy, gz),
                    VoxelCell { rgb, rough: m.rough, metal: m.metal, is_emissive: m.is_emissive },
                );
            }
        }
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

/// Zero-dependency MagicaVoxel `.vox` (version 150) binary exporter with `MATL` PBR material chunks!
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

    // Build up-to-255 color+PBR palette (index 1..=255) by quantization / nearest match
    let mut palette: Vec<[u8; 4]> = Vec::with_capacity(255);
    let mut pal_matls: Vec<VoxMatl> = Vec::with_capacity(255);
    let mut color_map: HashMap<(u8, u8, u8, u8, u8, bool), u8> = HashMap::new();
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
        let rq = (cell.rough.clamp(0.0, 1.0) * 15.0).round() as u8;
        let mq = (cell.metal.clamp(0.0, 1.0) * 15.0).round() as u8;
        let qk = (r >> 2, g >> 2, b >> 2, rq, mq, cell.is_emissive);
        let ci = if let Some(&idx) = color_map.get(&qk) {
            idx
        } else if palette.len() < 255 {
            palette.push([r, g, b, 255]);
            pal_matls.push(VoxMatl {
                rough: cell.rough.clamp(0.04, 1.0),
                metal: cell.metal.clamp(0.0, 1.0),
                is_emissive: cell.is_emissive,
            });
            let idx = palette.len() as u8;
            color_map.insert(qk, idx);
            idx
        } else {
            let mut best_i = 1u8;
            let mut best_d = i32::MAX;
            for (pi, p) in palette.iter().enumerate() {
                let d = (p[0] as i32 - r as i32).pow(2)
                    + (p[1] as i32 - g as i32).pow(2)
                    + (p[2] as i32 - b as i32).pow(2)
                    + if pal_matls[pi].is_emissive != cell.is_emissive { 20000 } else { 0 };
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

    // Emit MATL PBR chunks for every used palette entry
    let mut matl_chunks = Vec::with_capacity(pal_matls.len() * 64);
    for (pi, m) in pal_matls.iter().enumerate() {
        let mat_id = (pi + 1) as i32;
        let mtype = if m.is_emissive {
            "_emit"
        } else if m.metal >= 0.5 {
            "_metal"
        } else {
            "_diffuse"
        };
        let mut pairs: Vec<(&str, String)> = vec![
            ("_type", mtype.to_string()),
            ("_rough", format!("{:.3}", m.rough)),
            ("_metal", format!("{:.3}", m.metal)),
        ];
        if m.metal >= 0.5 {
            pairs.push(("_weight", format!("{:.3}", m.metal)));
        }
        if m.is_emissive {
            pairs.push(("_emit", "1.000".to_string()));
        }
        let mut body = Vec::with_capacity(64);
        body.extend_from_slice(&mat_id.to_le_bytes());
        write_vox_dict(&mut body, &pairs);
        matl_chunks.extend_from_slice(b"MATL");
        matl_chunks.extend_from_slice(&(body.len() as u32).to_le_bytes());
        matl_chunks.extend_from_slice(&0u32.to_le_bytes());
        matl_chunks.extend_from_slice(&body);
    }

    let children_len = (size_chunk.len() + xyzi_chunk.len() + rgba_chunk.len() + matl_chunks.len()) as u32;
    let mut out = Vec::with_capacity(20 + children_len as usize);
    out.extend_from_slice(b"VOX ");
    out.extend_from_slice(&150u32.to_le_bytes());
    out.extend_from_slice(b"MAIN");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&children_len.to_le_bytes());
    out.extend_from_slice(&size_chunk);
    out.extend_from_slice(&xyzi_chunk);
    out.extend_from_slice(&rgba_chunk);
    out.extend_from_slice(&matl_chunks);
    out
}
