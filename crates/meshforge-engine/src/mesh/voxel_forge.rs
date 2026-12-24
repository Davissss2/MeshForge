// Multi-Color Unified Voxel Engine with Greedy Meshing, Exterior-BFS Solid Fill,
// Auto-Cell Budget Scaling, Multi-PBR Bucket Split, Micro-Bevel Chamfers,
// True 4-Corner Voxel AO, 2D Emblem Stamping, and Crisp Voxel ColorMap Baking.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::math::{Vec2, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

// 6 voxel faces: (outward neighbor dir, normal, 4 CCW corners)
pub(crate) const VOX_FACES: [([i32; 3], [f32; 3], [[f32; 3]; 4]); 6] = [
    ([1, 0, 0],  [1.0, 0.0, 0.0],  [[0.5, -0.5, 0.5],  [0.5, -0.5, -0.5], [0.5, 0.5, -0.5],  [0.5, 0.5, 0.5]]),
    ([-1, 0, 0], [-1.0, 0.0, 0.0], [[-0.5, -0.5, -0.5],[-0.5, -0.5, 0.5], [-0.5, 0.5, 0.5],  [-0.5, 0.5, -0.5]]),
    ([0, 1, 0],  [0.0, 1.0, 0.0],  [[-0.5, 0.5, 0.5],  [0.5, 0.5, 0.5],   [0.5, 0.5, -0.5],  [-0.5, 0.5, -0.5]]),
    ([0, -1, 0], [0.0, -1.0, 0.0], [[-0.5, -0.5, -0.5],[0.5, -0.5, -0.5], [0.5, -0.5, 0.5],  [-0.5, -0.5, 0.5]]),
    ([0, 0, 1],  [0.0, 0.0, 1.0],  [[-0.5, -0.5, 0.5], [0.5, -0.5, 0.5],  [0.5, 0.5, 0.5],   [-0.5, 0.5, 0.5]]),
    ([0, 0, -1], [0.0, 0.0, -1.0], [[0.5, -0.5, -0.5], [-0.5, -0.5, -0.5],[-0.5, 0.5, -0.5], [0.5, 0.5, -0.5]]),
];

#[derive(Clone, Copy, Debug)]
pub struct VoxelCell {
    pub rgb: [f32; 3],
    pub rough: f32,
    pub metal: f32,
    pub is_emissive: bool,
}

impl VoxelCell {
    pub fn pbr_bucket(&self) -> u8 {
        if self.is_emissive {
            return 0;
        }
        if self.metal >= 0.65 {
            if self.rough <= 0.32 { 1 } else { 2 }
        } else if self.rough <= 0.30 {
            3
        } else if self.rough <= 0.65 {
            4
        } else {
            5
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VoxelMergeOpts {
    pub cell_size: f32,
    pub ao_strength: f32,
    pub jitter: f32,
    pub seed: u32,
    pub solid_fill: bool,
    pub greedy: bool,
    pub bevel: f32,
    pub max_cells: usize,
}

impl Default for VoxelMergeOpts {
    fn default() -> Self {
        Self {
            cell_size: 0.05,
            ao_strength: 0.52,
            jitter: 0.03,
            seed: 7,
            solid_fill: false,
            greedy: true,
            bevel: 0.0,
            max_cells: 36_000,
        }
    }
}

#[allow(dead_code)]
pub struct VoxelPbrBucketMesh {
    pub suffix: &'static str,
    pub roughness: f32,
    pub metallic: f32,
    pub is_emissive: bool,
    pub emissive_rgb: [f32; 3],
    pub mesh: Mesh,
}

#[inline]
pub(crate) fn hash_cell(gx: i32, gy: i32, gz: i32, seed: u32) -> u32 {
    let mut h = (gx.wrapping_mul(73856093)
        ^ gy.wrapping_mul(19349663)
        ^ gz.wrapping_mul(83492791)
        ^ (seed as i32).wrapping_mul(265443576)) as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    h
}

/// True 4-corner MagicaVoxel / Minecraft ambient occlusion for a single quad corner.
#[inline]
pub fn voxel_corner_ao<F: Fn(i32, i32, i32) -> bool>(
    has: &F,
    gx: i32,
    gy: i32,
    gz: i32,
    dir: [i32; 3],
    corner: [f32; 3],
    strength: f32,
) -> f32 {
    let bx = gx + dir[0];
    let by = gy + dir[1];
    let bz = gz + dir[2];
    let sx = if dir[0] != 0 { 0 } else if corner[0] > 0.0 { 1 } else { -1 };
    let sy = if dir[1] != 0 { 0 } else if corner[1] > 0.0 { 1 } else { -1 };
    let sz = if dir[2] != 0 { 0 } else if corner[2] > 0.0 { 1 } else { -1 };

    let (s1, s2, diag) = if dir[0] != 0 {
        (has(bx, by + sy, bz), has(bx, by, bz + sz), has(bx, by + sy, bz + sz))
    } else if dir[1] != 0 {
        (has(bx + sx, by, bz), has(bx, by, bz + sz), has(bx + sx, by, bz + sz))
    } else {
        (has(bx + sx, by, bz), has(bx, by + sy, bz), has(bx + sx, by + sy, bz))
    };

    let occ = if s1 && s2 {
        3.0
    } else {
        (s1 as u8 + s2 as u8 + diag as u8) as f32
    };
    let directional = if dir[1] > 0 { 1.04 } else if dir[1] < 0 { 0.88 } else { 0.98 };
    ((1.0 - (occ / 3.0) * strength.clamp(0.0, 0.85)) * directional).clamp(0.24, 1.06)
}

/// Compute crisp 4-corner Voxel AO for an existing occupied cell set (used by `Mesh::voxelize_ex`).
pub fn apply_voxel_face_ao(
    cells: &HashSet<(i32, i32, i32)>,
    gx: i32,
    gy: i32,
    gz: i32,
    dir: [i32; 3],
    corners: [[f32; 3]; 4],
    ao_strength: f32,
) -> [f32; 4] {
    let has = |x: i32, y: i32, z: i32| cells.contains(&(x, y, z));
    [
        voxel_corner_ao(&has, gx, gy, gz, dir, corners[0], ao_strength),
        voxel_corner_ao(&has, gx, gy, gz, dir, corners[1], ao_strength),
        voxel_corner_ao(&has, gx, gy, gz, dir, corners[2], ao_strength),
        voxel_corner_ao(&has, gx, gy, gz, dir, corners[3], ao_strength),
    ]
}

fn rasterize_sources_into_cells(
    sources: &[(Mesh, [f32; 3], f32, f32, bool)],
    cs: f32,
) -> HashMap<(i32, i32, i32), VoxelCell> {
    let mut cells: HashMap<(i32, i32, i32), VoxelCell> = HashMap::new();
    for (mesh, base_rgb, rough, metal, is_emissive) in sources {
        let has_vc = mesh.colors.len() == mesh.positions.len();
        for tri in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let p0 = Vec3::from_arr(mesh.positions[i0]);
            let p1 = Vec3::from_arr(mesh.positions[i1]);
            let p2 = Vec3::from_arr(mesh.positions[i2]);
            let e = (p1 - p0).len().max((p2 - p0).len()).max((p2 - p1).len());
            let steps = ((e / (cs * 0.55)).ceil() as i32).clamp(1, 256);
            let c0 = if has_vc { mesh.colors[i0] } else { [1.0; 4] };
            let c1 = if has_vc { mesh.colors[i1] } else { [1.0; 4] };
            let c2 = if has_vc { mesh.colors[i2] } else { [1.0; 4] };
            for iu in 0..=steps {
                for iv in 0..=(steps - iu) {
                    let u = iu as f32 / steps as f32;
                    let v = iv as f32 / steps as f32;
                    let w = 1.0 - u - v;
                    let p = p0 * w + p1 * u + p2 * v;
                    let rgb = [
                        (base_rgb[0] * (c0[0] * w + c1[0] * u + c2[0] * v)).clamp(0.0, 2.0),
                        (base_rgb[1] * (c0[1] * w + c1[1] * u + c2[1] * v)).clamp(0.0, 2.0),
                        (base_rgb[2] * (c0[2] * w + c1[2] * u + c2[2] * v)).clamp(0.0, 2.0),
                    ];
                    let key = (
                        (p.x / cs).round() as i32,
                        (p.y / cs).round() as i32,
                        (p.z / cs).round() as i32,
                    );
                    cells.insert(key, VoxelCell { rgb, rough: *rough, metal: *metal, is_emissive: *is_emissive });
                }
            }
        }
    }
    cells
}

/// Exterior 3D flood-fill to seal interior cavities of closed voxelized shells (watertight solid fill!).
pub fn solid_fill_cells(cells: &mut HashMap<(i32, i32, i32), VoxelCell>, max_grid_vol: usize) {
    if cells.is_empty() { return; }
    let (mut min_x, mut min_y, mut min_z) = (i32::MAX, i32::MAX, i32::MAX);
    let (mut max_x, mut max_y, mut max_z) = (i32::MIN, i32::MIN, i32::MIN);
    for &(x, y, z) in cells.keys() {
        min_x = min_x.min(x); min_y = min_y.min(y); min_z = min_z.min(z);
        max_x = max_x.max(x); max_y = max_y.max(y); max_z = max_z.max(z);
    }
    let sx = (max_x - min_x + 3) as usize;
    let sy = (max_y - min_y + 3) as usize;
    let sz = (max_z - min_z + 3) as usize;
    let vol = sx.saturating_mul(sy).saturating_mul(sz);
    if vol == 0 || vol > max_grid_vol { return; }

    // 0 = unknown/interior, 1 = occupied surface, 2 = exterior air
    let mut grid = vec![0u8; vol];
    let idx = |x: usize, y: usize, z: usize| (z * sy + y) * sx + x;
    for &(x, y, z) in cells.keys() {
        let lx = (x - min_x + 1) as usize;
        let ly = (y - min_y + 1) as usize;
        let lz = (z - min_z + 1) as usize;
        grid[idx(lx, ly, lz)] = 1;
    }

    let mut q = VecDeque::new();
    grid[0] = 2;
    q.push_back((0usize, 0usize, 0usize));
    while let Some((x, y, z)) = q.pop_front() {
        let nbrs = [
            (x.wrapping_sub(1), y, z, x > 0),
            (x + 1, y, z, x + 1 < sx),
            (x, y.wrapping_sub(1), z, y > 0),
            (x, y + 1, z, y + 1 < sy),
            (x, y, z.wrapping_sub(1), z > 0),
            (x, y, z + 1, z + 1 < sz),
        ];
        for (nx, ny, nz, ok) in nbrs {
            if !ok { continue; }
            let ni = idx(nx, ny, nz);
            if grid[ni] == 0 {
                grid[ni] = 2;
                q.push_back((nx, ny, nz));
            }
        }
    }

    let fallback = *cells.values().next().unwrap();
    for z in 1..(sz - 1) {
        let gz = min_z + z as i32 - 1;
        for y in 1..(sy - 1) {
            let gy = min_y + y as i32 - 1;
            for x in 1..(sx - 1) {
                if grid[idx(x, y, z)] != 0 { continue; }
                let gx = min_x + x as i32 - 1;
                let fill_cell = [
                    (gx - 1, gy, gz), (gx + 1, gy, gz), (gx, gy - 1, gz),
                    (gx, gy + 1, gz), (gx, gy, gz - 1), (gx, gy, gz + 1),
                ].iter().find_map(|k| cells.get(k).copied()).unwrap_or(fallback);
                cells.insert((gx, gy, gz), fill_cell);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GreedyCellKey {
    rgb_q: [u8; 3],
    ao_q: u8,
    em: bool,
    bucket: u8,
}

struct QuadEmit {
    p: [Vec3; 4],
    n: Vec3,
    rgb: [f32; 3],
    aos: [f32; 4],
    is_em: bool,
    w_cells: u32,
    h_cells: u32,
}

/// Core greedy + micro-bevel mesher over an arbitrary voxel cell map.
/// `bucket_filter`: `Some(b)` restricts emission to cells of PBR bucket `b` while still using ALL cells for culling & AO!
pub fn build_voxel_mesh_from_cells(
    cells: &HashMap<(i32, i32, i32), VoxelCell>,
    opts: VoxelMergeOpts,
    bucket_filter: Option<u8>,
) -> Mesh {
    if cells.is_empty() { return Mesh::new(); }
    let cs = opts.cell_size.clamp(0.015, 1.0);
    let ao_s = opts.ao_strength.clamp(0.0, 0.85);
    let jit = opts.jitter.clamp(0.0, 0.25);
    let bevel = opts.bevel.clamp(0.0, 0.22);

    let (mut min_x, mut min_y, mut min_z) = (i32::MAX, i32::MAX, i32::MAX);
    let (mut max_x, mut max_y, mut max_z) = (i32::MIN, i32::MIN, i32::MIN);
    for &(x, y, z) in cells.keys() {
        min_x = min_x.min(x); min_y = min_y.min(y); min_z = min_z.min(z);
        max_x = max_x.max(x); max_y = max_y.max(y); max_z = max_z.max(z);
    }

    // Build flat occupancy bitset for O(1) AO & neighbor queries!
    let sx = (max_x - min_x + 1) as usize;
    let sy = (max_y - min_y + 1) as usize;
    let sz = (max_z - min_z + 1) as usize;
    let use_dense = sx.saturating_mul(sy).saturating_mul(sz) <= 12_000_000;
    let occ_dense: Vec<u8> = if use_dense {
        let mut v = vec![0u8; sx * sy * sz];
        for &(x, y, z) in cells.keys() {
            let i = ((z - min_z) as usize * sy + (y - min_y) as usize) * sx + (x - min_x) as usize;
            v[i] = 1;
        }
        v
    } else {
        Vec::new()
    };

    let has = |x: i32, y: i32, z: i32| -> bool {
        if use_dense {
            if x < min_x || x > max_x || y < min_y || y > max_y || z < min_z || z > max_z {
                return false;
            }
            let i = ((z - min_z) as usize * sy + (y - min_y) as usize) * sx + (x - min_x) as usize;
            occ_dense[i] != 0
        } else {
            cells.contains_key(&(x, y, z))
        }
    };

    let mut quads: Vec<QuadEmit> = Vec::with_capacity(cells.len());

    // Use greedy 2D slice merging when greedy is enabled and bevel == 0 (for beveled voxels emit chamfered faces)
    if opts.greedy && bevel <= 1e-4 {
        // 6 face orientations: (axis_n, sign, axis_u, axis_v, face_idx)
        let dims = [sx, sy, sz];
        let mins = [min_x, min_y, min_z];
        let planes: [(usize, i32, usize, usize, usize); 6] = [
            (0,  1, 2, 1, 0), // +X: u=Z, v=Y
            (0, -1, 2, 1, 1), // -X
            (1,  1, 0, 2, 2), // +Y: u=X, v=Z
            (1, -1, 0, 2, 3), // -Y
            (2,  1, 0, 1, 4), // +Z: u=X, v=Y
            (2, -1, 0, 1, 5), // -Z
        ];

        for (ax_n, sign, ax_u, ax_v, fi) in planes {
            let (dir, n_arr, corners) = VOX_FACES[fi];
            let nv = Vec3::from_arr(n_arr);
            let du_len = dims[ax_u];
            let dv_len = dims[ax_v];
            let dn_len = dims[ax_n];

            // Pre-bucket cells by slice along ax_n so sparse grids stay fast
            let mut slice_lists: Vec<Vec<(usize, usize, i32, i32, i32, VoxelCell)>> = vec![Vec::new(); dn_len];
            for (&(gx, gy, gz), &cell) in cells {
                if let Some(bf) = bucket_filter {
                    if cell.pbr_bucket() != bf { continue; }
                }
                if has(gx + dir[0], gy + dir[1], gz + dir[2]) { continue; }
                let g = [gx, gy, gz];
                let sn = (g[ax_n] - mins[ax_n]) as usize;
                let su = (g[ax_u] - mins[ax_u]) as usize;
                let sv = (g[ax_v] - mins[ax_v]) as usize;
                slice_lists[sn].push((su, sv, gx, gy, gz, cell));
            }

            let mut mask: Vec<Option<(GreedyCellKey, [f32; 3], f32)>> = vec![None; du_len * dv_len];
            for (sn, list) in slice_lists.iter().enumerate() {
                if list.is_empty() { continue; }
                let mut touched: Vec<usize> = Vec::with_capacity(list.len());
                for &(su, sv, gx, gy, gz, cell) in list {
                    let mut aos = [1.0f32; 4];
                    if !cell.is_emissive {
                        for ci in 0..4 {
                            aos[ci] = voxel_corner_ao(&has, gx, gy, gz, dir, corners[ci], ao_s);
                        }
                    }
                    let uniform_ao = (aos[0] - aos[1]).abs() < 0.015
                        && (aos[1] - aos[2]).abs() < 0.015
                        && (aos[2] - aos[3]).abs() < 0.015;
                    let h = hash_cell(gx, gy, gz, opts.seed);
                    let jv = if jit > 0.0 && !cell.is_emissive {
                        1.0 + (((h & 0xFF) as f32 / 255.0) * 2.0 - 1.0) * jit
                    } else {
                        1.0
                    };

                    // Emit varying-AO faces immediately as 1x1 quads (keeps razor-sharp 4-corner AO + diagonal flip!)
                    if !uniform_ao || jit > 0.045 {
                        let c = Vec3::new(gx as f32 * cs, gy as f32 * cs, gz as f32 * cs);
                        let p = [
                            c + Vec3::from_arr(corners[0]) * cs,
                            c + Vec3::from_arr(corners[1]) * cs,
                            c + Vec3::from_arr(corners[2]) * cs,
                            c + Vec3::from_arr(corners[3]) * cs,
                        ];
                        let rgb = [cell.rgb[0] * jv, cell.rgb[1] * jv, cell.rgb[2] * jv];
                        quads.push(QuadEmit { p, n: nv, rgb, aos, is_em: cell.is_emissive, w_cells: 1, h_cells: 1 });
                    } else {
                        let key = GreedyCellKey {
                            rgb_q: [
                                (cell.rgb[0].clamp(0.0, 2.0) * 120.0).round() as u8,
                                (cell.rgb[1].clamp(0.0, 2.0) * 120.0).round() as u8,
                                (cell.rgb[2].clamp(0.0, 2.0) * 120.0).round() as u8,
                            ],
                            ao_q: (aos[0].clamp(0.0, 1.2) * 120.0).round() as u8,
                            em: cell.is_emissive,
                            bucket: cell.pbr_bucket(),
                        };
                        let mi = sv * du_len + su;
                        mask[mi] = Some((key, cell.rgb, aos[0]));
                        touched.push(mi);
                    }
                }

                // Greedy 2D rectangle sweep over uniform-AO exposed faces in this slice!
                let n_coord = (mins[ax_n] + sn as i32) as f32 + (sign as f32) * 0.5;
                for v in 0..dv_len {
                    let mut u = 0usize;
                    while u < du_len {
                        let Some((key, rgb, ao_val)) = mask[v * du_len + u] else {
                            u += 1;
                            continue;
                        };
                        let mut w = 1usize;
                        while u + w < du_len {
                            if mask[v * du_len + u + w].map(|x| x.0 == key).unwrap_or(false) {
                                w += 1;
                            } else {
                                break;
                            }
                        }
                        let mut h = 1usize;
                        'grow_h: while v + h < dv_len {
                            for du in 0..w {
                                if !mask[(v + h) * du_len + u + du].map(|x| x.0 == key).unwrap_or(false) {
                                    break 'grow_h;
                                }
                            }
                            h += 1;
                        }
                        for dv in 0..h {
                            for du in 0..w {
                                mask[(v + dv) * du_len + u + du] = None;
                            }
                        }
                        let u0 = (mins[ax_u] + u as i32) as f32 - 0.5;
                        let u1 = u0 + w as f32;
                        let v0 = (mins[ax_v] + v as i32) as f32 - 0.5;
                        let v1 = v0 + h as f32;

                        let mk = |uc: f32, vc: f32| -> Vec3 {
                            let mut c = [0.0f32; 3];
                            c[ax_n] = n_coord * cs;
                            c[ax_u] = uc * cs;
                            c[ax_v] = vc * cs;
                            Vec3::from_arr(c)
                        };
                        let mut p = [mk(u0, v0), mk(u1, v0), mk(u1, v1), mk(u0, v1)];
                        // Ensure CCW outward winding matches nv
                        let face_n = (p[1] - p[0]).cross(p[2] - p[0]);
                        if face_n.dot(nv) < 0.0 {
                            p.swap(1, 3);
                        }
                        let jit_g = if jit > 0.0 && !key.em {
                            let hh = hash_cell(mins[ax_u] + u as i32, mins[ax_v] + v as i32, mins[ax_n] + sn as i32, opts.seed);
                            1.0 + (((hh & 0xFF) as f32 / 255.0) * 2.0 - 1.0) * (jit * 0.6)
                        } else {
                            1.0
                        };
                        quads.push(QuadEmit {
                            p,
                            n: nv,
                            rgb: [rgb[0] * jit_g, rgb[1] * jit_g, rgb[2] * jit_g],
                            aos: [ao_val; 4],
                            is_em: key.em,
                            w_cells: w as u32,
                            h_cells: h as u32,
                        });
                        u += w;
                    }
                }
                for mi in touched { mask[mi] = None; }
            }
        }
    } else {
        // Per-cell emission (supports micro-bevel chamfers OR exact 1:1 non-greedy quads for `vox_stamp`)
        let mut keys: Vec<(i32, i32, i32)> = cells.keys().copied().collect();
        keys.sort_unstable();
        for (gx, gy, gz) in keys {
            let cell = cells[&(gx, gy, gz)];
            if let Some(bf) = bucket_filter {
                if cell.pbr_bucket() != bf { continue; }
            }
            let c = Vec3::new(gx as f32 * cs, gy as f32 * cs, gz as f32 * cs);
            let h = hash_cell(gx, gy, gz, opts.seed);
            let jv = if jit > 0.0 && !cell.is_emissive {
                1.0 + (((h & 0xFF) as f32 / 255.0) * 2.0 - 1.0) * jit
            } else {
                1.0
            };
            let rgb = [cell.rgb[0] * jv, cell.rgb[1] * jv, cell.rgb[2] * jv];
            for &(dir, n_arr, corners) in &VOX_FACES {
                if has(gx + dir[0], gy + dir[1], gz + dir[2]) { continue; }
                let nv = Vec3::from_arr(n_arr);
                let mut aos = [1.0f32; 4];
                if !cell.is_emissive {
                    for ci in 0..4 {
                        aos[ci] = voxel_corner_ao(&has, gx, gy, gz, dir, corners[ci], ao_s);
                    }
                }
                let outer = [
                    c + Vec3::from_arr(corners[0]) * cs,
                    c + Vec3::from_arr(corners[1]) * cs,
                    c + Vec3::from_arr(corners[2]) * cs,
                    c + Vec3::from_arr(corners[3]) * cs,
                ];
                if bevel > 1e-4 {
                    let fcenter = (outer[0] + outer[1] + outer[2] + outer[3]) * 0.25;
                    let inset = (bevel * 1.4).clamp(0.02, 0.34);
                    let lift = bevel * cs * 0.45;
                    let inner = [
                        outer[0].lerp(fcenter, inset) + nv * lift,
                        outer[1].lerp(fcenter, inset) + nv * lift,
                        outer[2].lerp(fcenter, inset) + nv * lift,
                        outer[3].lerp(fcenter, inset) + nv * lift,
                    ];
                    // Main raised flat plateau
                    quads.push(QuadEmit { p: inner, n: nv, rgb, aos, is_em: cell.is_emissive, w_cells: 1, h_cells: 1 });
                    // 4 crisp chamfer bevel skirts catching specular highlights!
                    for e in 0..4 {
                        let e2 = (e + 1) % 4;
                        let bp = [outer[e], outer[e2], inner[e2], inner[e]];
                        let bn = (bp[1] - bp[0]).cross(bp[2] - bp[0]).norm();
                        let b_aos = [aos[e], aos[e2], aos[e2], aos[e]];
                        quads.push(QuadEmit { p: bp, n: if bn.len_sq() > 1e-6 { bn } else { nv }, rgb, aos: b_aos, is_em: cell.is_emissive, w_cells: 1, h_cells: 1 });
                    }
                } else {
                    quads.push(QuadEmit { p: outer, n: nv, rgb, aos, is_em: cell.is_emissive, w_cells: 1, h_cells: 1 });
                }
            }
        }
    }

    // Allocate crisp non-overlapping square UV atlas tiles (fewer quads via greedy -> 4-8x sharper ColorMap!)
    let total_q = quads.len().max(1);
    let grid_dim = (total_q as f32).sqrt().ceil().max(1.0) as usize;
    let tile_step = 1.0 / grid_dim as f32;
    let tile_pad = tile_step * 0.14;

    let mut out = Mesh {
        positions: Vec::with_capacity(quads.len() * 4),
        normals: Vec::with_capacity(quads.len() * 4),
        uvs: Vec::with_capacity(quads.len() * 4),
        indices: Vec::with_capacity(quads.len() * 6),
        colors: Vec::with_capacity(quads.len() * 4),
    };

    for (idx, q) in quads.iter().enumerate() {
        let tx = (idx % grid_dim) as f32 * tile_step;
        let ty = (idx / grid_dim) as f32 * tile_step;
        let uvs = [
            [tx + tile_pad, ty + tile_pad],
            [tx + tile_step - tile_pad, ty + tile_pad],
            [tx + tile_step - tile_pad, ty + tile_step - tile_pad],
            [tx + tile_pad, ty + tile_step - tile_pad],
        ];
        let base = out.positions.len() as u32;
        for ci in 0..4 {
            out.push_vert(q.p[ci], q.n, Vec2::new(uvs[ci][0], uvs[ci][1]));
            let k = if q.is_em { 1.0 } else { q.aos[ci] };
            out.colors.push([
                (q.rgb[0] * k).clamp(0.0, 2.0),
                (q.rgb[1] * k).clamp(0.0, 2.0),
                (q.rgb[2] * k).clamp(0.0, 2.0),
                1.0,
            ]);
        }
        let _ = (q.w_cells, q.h_cells);
        if q.aos[0] + q.aos[2] < q.aos[1] + q.aos[3] {
            out.indices.extend_from_slice(&[base + 1, base + 2, base + 3, base + 1, base + 3, base]);
        } else {
            out.push_quad(base, base + 1, base + 2, base + 3);
        }
    }
    out
}

/// Rasterize multi-material world meshes into one unified voxel grid with auto-cell budget scaling + optional solid fill.
pub fn vox_rasterize_cells(
    sources: &[(Mesh, [f32; 3], f32, f32, bool)],
    opts: &mut VoxelMergeOpts,
) -> HashMap<(i32, i32, i32), VoxelCell> {
    let mut cs = opts.cell_size.clamp(0.015, 1.0);
    let max_cells = opts.max_cells.clamp(2_000, 120_000);
    let mut cells = rasterize_sources_into_cells(sources, cs);
    // Auto-scale cell_size if budget exceeded instead of slicing off half the model!
    if cells.len() > max_cells {
        let ratio = (cells.len() as f32 / max_cells as f32).cbrt().max(1.05);
        cs = (cs * ratio * 1.04).min(1.0);
        opts.cell_size = cs;
        cells = rasterize_sources_into_cells(sources, cs);
    }
    if opts.solid_fill {
        solid_fill_cells(&mut cells, 4_000_000);
    }
    cells
}

/// Unified multi-material voxelizer (`vox_merge`) with Greedy Meshing, Solid Fill, Auto-Cell Scaling & Micro-Bevel.
pub fn vox_merge_colored_ex(
    sources: &[(Mesh, [f32; 3], f32, f32, bool)],
    mut opts: VoxelMergeOpts,
) -> (Mesh, HashMap<(i32, i32, i32), VoxelCell>, f32) {
    let cells = vox_rasterize_cells(sources, &mut opts);
    let mesh = build_voxel_mesh_from_cells(&cells, opts, None);
    (mesh, cells, opts.cell_size)
}

/// Split unified voxel grid into distinct PBR material buckets (metal_shiny, metal_satin, gloss, satin, matte, glow)
/// while sharing ONE grid for zero internal faces & cross-material 4-corner Voxel AO!
#[allow(dead_code)]
pub fn vox_merge_split_pbr(
    sources: &[(Mesh, [f32; 3], f32, f32, bool)],
    mut opts: VoxelMergeOpts,
) -> (Vec<VoxelPbrBucketMesh>, HashMap<(i32, i32, i32), VoxelCell>, f32) {
    let cells = vox_rasterize_cells(sources, &mut opts);
    let mut bucket_stats: [(usize, f32, f32, [f32; 3]); 6] = [(0, 0.0, 0.0, [0.0; 3]); 6];
    for c in cells.values() {
        let b = c.pbr_bucket() as usize;
        bucket_stats[b].0 += 1;
        bucket_stats[b].1 += c.rough;
        bucket_stats[b].2 += c.metal;
        bucket_stats[b].3[0] += c.rgb[0];
        bucket_stats[b].3[1] += c.rgb[1];
        bucket_stats[b].3[2] += c.rgb[2];
    }
    let names = ["glow", "metal_hi", "metal", "gloss", "satin", "matte"];
    let mut out = Vec::new();
    for b in 0..6u8 {
        let (cnt, sr, sm, srgb) = bucket_stats[b as usize];
        if cnt == 0 { continue; }
        let mesh = build_voxel_mesh_from_cells(&cells, opts, Some(b));
        if mesh.positions.is_empty() { continue; }
        let inv = 1.0 / cnt as f32;
        out.push(VoxelPbrBucketMesh {
            suffix: names[b as usize],
            roughness: (sr * inv).clamp(0.05, 0.98),
            metallic: (sm * inv).clamp(0.0, 1.0),
            is_emissive: b == 0,
            emissive_rgb: [srgb[0] * inv, srgb[1] * inv, srgb[2] * inv],
            mesh,
        });
    }
    (out, cells, opts.cell_size)
}

/// Legacy signature kept for existing callers/tests.
#[allow(dead_code)]
pub fn vox_merge_colored(
    sources: &[(Mesh, [f32; 3], bool)],
    cell_size: f32,
    ao_strength: f32,
    jitter: f32,
    seed: u32,
) -> Mesh {
    let expanded: Vec<(Mesh, [f32; 3], f32, f32, bool)> = sources
        .iter()
        .map(|(m, rgb, em)| (m.clone(), *rgb, 0.55, 0.1, *em))
        .collect();
    vox_merge_colored_ex(&expanded, VoxelMergeOpts { cell_size, ao_strength, jitter, seed, ..Default::default() }).0
}

/// Stamp a 2D pixel-art pattern directly onto exposed faces of a voxel mesh.
/// Supports both 1x1 voxel quads AND greedy-merged quads (subdivides hit greedy quads cleanly if needed).
pub fn vox_stamp_pattern(
    mesh: &mut Mesh,
    face: &str,
    palette_str: &str,
    rows: &[&str],
    pad: f32,
) -> Result<usize, String> {
    if rows.is_empty() {
        return Err("vox_stamp requires at least 1 pixel row".into());
    }
    let mut pal: HashMap<char, [f32; 3]> = HashMap::new();
    for entry in palette_str.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Some((k, hex)) = entry.split_once('=') {
            if let Some(ch) = k.trim().chars().next() {
                pal.insert(ch, hex_to_rgb_f32(hex.trim()));
            }
        }
    }
    if pal.is_empty() {
        return Err("vox_stamp palette empty (expected e.g. G=#f0c038,C=#50f0ff)".into());
    }

    let n_verts = mesh.positions.len();
    if n_verts == 0 || mesh.indices.len() < 6 {
        return Err("target mesh has no faces".into());
    }
    if mesh.colors.len() != n_verts {
        mesh.colors.resize(n_verts, [1.0, 1.0, 1.0, 1.0]);
    }

    let f = face.to_ascii_lowercase();
    let matches_normal = |n: [f32; 3]| -> bool {
        match f.as_str() {
            "front" | "+z" => n[2] > 0.7,
            "back" | "-z" => n[2] < -0.7,
            "both_z" | "z" => n[2].abs() > 0.7,
            "right" | "+x" => n[0] > 0.7,
            "left" | "-x" => n[0] < -0.7,
            "both_x" | "x" => n[0].abs() > 0.7,
            "top" | "+y" => n[1] > 0.7,
            "bottom" | "-y" => n[1] < -0.7,
            _ => n[2] > 0.7,
        }
    };
    let project_uv = |p: [f32; 3]| -> (f32, f32) {
        match f.as_str() {
            "right" | "+x" | "left" | "-x" | "both_x" | "x" => (p[2], p[1]),
            "top" | "+y" | "bottom" | "-y" => (p[0], p[2]),
            _ => (p[0], p[1]),
        }
    };

    let (mut u_min, mut u_max, mut v_min, mut v_max) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    let mut matching_tris: Vec<usize> = Vec::new();
    for (ti, tri) in mesh.indices.chunks_exact(3).enumerate() {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let n = mesh.normals.get(i0).copied().unwrap_or([0.0, 0.0, 1.0]);
        if !matches_normal(n) { continue; }
        let c = [
            (mesh.positions[i0][0] + mesh.positions[i1][0] + mesh.positions[i2][0]) / 3.0,
            (mesh.positions[i0][1] + mesh.positions[i1][1] + mesh.positions[i2][1]) / 3.0,
            (mesh.positions[i0][2] + mesh.positions[i1][2] + mesh.positions[i2][2]) / 3.0,
        ];
        let (u, v) = project_uv(c);
        u_min = u_min.min(u); u_max = u_max.max(u);
        v_min = v_min.min(v); v_max = v_max.max(v);
        matching_tris.push(ti);
    }
    if matching_tris.is_empty() { return Ok(0); }

    let u_span = (u_max - u_min).max(1e-4);
    let v_span = (v_max - v_min).max(1e-4);
    let pad = pad.clamp(0.0, 0.42);
    let h_rows = rows.len();
    let mut painted_verts = 0usize;
    let mut vert_done = vec![false; n_verts];

    for &ti in &matching_tris {
        let tri = &mesh.indices[ti * 3..ti * 3 + 3];
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let qbase = (i0.min(i1).min(i2) / 4) * 4;
        let is_vox_quad = qbase + 3 < n_verts
            && i0 >= qbase && i0 < qbase + 4
            && i1 >= qbase && i1 < qbase + 4
            && i2 >= qbase && i2 < qbase + 4;

        let (cu, cv) = if is_vox_quad {
            let (mut sx, mut sy, mut sz) = (0.0, 0.0, 0.0);
            for k in 0..4 {
                sx += mesh.positions[qbase + k][0];
                sy += mesh.positions[qbase + k][1];
                sz += mesh.positions[qbase + k][2];
            }
            project_uv([sx * 0.25, sy * 0.25, sz * 0.25])
        } else {
            project_uv([
                (mesh.positions[i0][0] + mesh.positions[i1][0] + mesh.positions[i2][0]) / 3.0,
                (mesh.positions[i0][1] + mesh.positions[i1][1] + mesh.positions[i2][1]) / 3.0,
                (mesh.positions[i0][2] + mesh.positions[i1][2] + mesh.positions[i2][2]) / 3.0,
            ])
        };

        let nu = ((cu - u_min) / u_span - pad) / (1.0 - 2.0 * pad).max(0.05);
        let nv = ((cv - v_min) / v_span - pad) / (1.0 - 2.0 * pad).max(0.05);
        if nu < 0.0 || nu > 1.0 || nv < 0.0 || nv > 1.0 { continue; }
        let ry = (((1.0 - nv) * h_rows as f32).floor() as usize).min(h_rows - 1);
        let row = rows[ry];
        let w_cols = row.chars().count();
        if w_cols == 0 { continue; }
        let rx = ((nu * w_cols as f32).floor() as usize).min(w_cols - 1);
        let ch = row.chars().nth(rx).unwrap_or('.');
        if ch == '.' || ch == ' ' || ch == '_' { continue; }
        let Some(&rgb) = pal.get(&ch) else { continue };

        let targets: &[usize] = if is_vox_quad {
            &[qbase, qbase + 1, qbase + 2, qbase + 3]
        } else {
            &[i0, i1, i2]
        };

        let mut max_lum = 0.01f32;
        for &vi in targets {
            let c = mesh.colors[vi];
            let lum = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
            if lum > max_lum { max_lum = lum; }
        }
        for &vi in targets {
            if vert_done[vi] { continue; }
            vert_done[vi] = true;
            let c = mesh.colors[vi];
            let lum = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
            let ao_ratio = (lum / max_lum).clamp(0.42, 1.0);
            mesh.colors[vi] = [rgb[0] * ao_ratio, rgb[1] * ao_ratio, rgb[2] * ao_ratio, 1.0];
            painted_verts += 1;
        }
    }
    Ok(painted_verts)
}

pub fn has_nonwhite_vcolors(mesh: &Mesh) -> bool {
    if mesh.colors.len() != mesh.positions.len() || mesh.colors.is_empty() {
        return false;
    }
    mesh.colors.iter().any(|c| (c[0] - 1.0).abs() > 0.02 || (c[1] - 1.0).abs() > 0.02 || (c[2] - 1.0).abs() > 0.02)
}

/// Bake per-vertex colors into a crisp `res x res` RGBA ColorMap with 4-pass UV gutter dilation.
pub fn bake_mesh_vcolor_rgba(mesh: &Mesh, base_rgb: [f32; 3], res: u32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let n_verts = mesh.positions.len();
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    if n_verts == 0 || mesh.uvs.len() != n_verts || mesh.colors.len() != n_verts {
        let c0 = (base_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let c1 = (base_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let c2 = (base_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        for px in buf.chunks_exact_mut(4) {
            px[0] = c0; px[1] = c1; px[2] = c2; px[3] = 255;
        }
        return buf;
    }

    let rf = (r - 1) as f32;
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (u0, v0) = (mesh.uvs[i0][0].clamp(0.0, 1.0) * rf, mesh.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (mesh.uvs[i1][0].clamp(0.0, 1.0) * rf, mesh.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (mesh.uvs[i2][0].clamp(0.0, 1.0) * rf, mesh.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let inv_d = 1.0 / denom;
        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;
        let (c0, c1, c2) = (mesh.colors[i0], mesh.colors[i1], mesh.colors[i2]);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) * inv_d;
                let w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) * inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                    let rr = ((w0 * c0[0] + w1 * c1[0] + w2 * c2[0]) * base_rgb[0]).clamp(0.0, 1.0);
                    let gg = ((w0 * c0[1] + w1 * c1[1] + w2 * c2[1]) * base_rgb[1]).clamp(0.0, 1.0);
                    let bb = ((w0 * c0[2] + w1 * c1[2] + w2 * c2[2]) * base_rgb[2]).clamp(0.0, 1.0);
                    let idx = y * r + x;
                    buf[idx * 4] = (rr * 255.0).round() as u8;
                    buf[idx * 4 + 1] = (gg * 255.0).round() as u8;
                    buf[idx * 4 + 2] = (bb * 255.0).round() as u8;
                    buf[idx * 4 + 3] = 255;
                    mask[idx] = true;
                }
            }
        }
    }

    for _ in 0..4 {
        let prev_buf = buf.clone();
        let prev_mask = mask.clone();
        for y in 0..r {
            for x in 0..r {
                let idx = y * r + x;
                if prev_mask[idx] { continue; }
                let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && nx < r as isize && ny >= 0 && ny < r as isize {
                        let ni = ny as usize * r + nx as usize;
                        if prev_mask[ni] {
                            sr += prev_buf[ni * 4] as u32;
                            sg += prev_buf[ni * 4 + 1] as u32;
                            sb += prev_buf[ni * 4 + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    buf[idx * 4] = (sr / cnt) as u8;
                    buf[idx * 4 + 1] = (sg / cnt) as u8;
                    buf[idx * 4 + 2] = (sb / cnt) as u8;
                    buf[idx * 4 + 3] = 255;
                    mask[idx] = true;
                }
            }
        }
    }
    let f0 = (base_rgb[0].clamp(0.0, 1.0) * 200.0).round() as u8;
    let f1 = (base_rgb[1].clamp(0.0, 1.0) * 200.0).round() as u8;
    let f2 = (base_rgb[2].clamp(0.0, 1.0) * 200.0).round() as u8;
    for i in 0..(r * r) {
        if !mask[i] {
            buf[i * 4] = f0; buf[i * 4 + 1] = f1; buf[i * 4 + 2] = f2; buf[i * 4 + 3] = 255;
        }
    }
    buf
}
