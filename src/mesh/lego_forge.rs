// Reusable Clean-Room LEGO / Studded-Brick Geometry Engine (`lego_merge`, `lego_leaf`, `lego_floor`).
// Supports world-grid-aligned interlocking bricks, plate height aspect ratios, beveled ABS micro-seams,
// running-bond brick joints, cylindrical chamfered studs (top + SNOT directional masks), and 4-corner Brick AO.

use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;

use crate::math::Vec3;
use crate::textures::hex_to_rgb_f32;
use super::voxel_forge::{hash_cell, voxel_corner_ao, VoxelCell, VOX_FACES};
use super::Mesh;

pub const STUD_POS_Y: u8 = 1 << 0;
pub const STUD_POS_Z: u8 = 1 << 1;
pub const STUD_NEG_Z: u8 = 1 << 2;
pub const STUD_POS_X: u8 = 1 << 3;
pub const STUD_NEG_X: u8 = 1 << 4;

pub fn parse_stud_mask(spec: &str) -> u8 {
    let s = spec.trim().to_lowercase();
    match s.as_str() {
        "none" | "0" | "off" => 0,
        "top" | "y" | "+y" => STUD_POS_Y,
        "front" | "+z" => STUD_POS_Z,
        "back" | "-z" => STUD_NEG_Z,
        "sides" => STUD_POS_X | STUD_NEG_X | STUD_POS_Z | STUD_NEG_Z,
        "snot" => STUD_POS_Y | STUD_POS_Z | STUD_POS_X | STUD_NEG_X,
        "front_top" | "top_front" => STUD_POS_Y | STUD_POS_Z,
        "all" => STUD_POS_Y | STUD_POS_Z | STUD_NEG_Z | STUD_POS_X | STUD_NEG_X,
        _ => {
            let mut m = 0u8;
            for tok in s.split(|c| c == ',' || c == '|') {
                match tok.trim() {
                    "+y" | "y" | "top" => m |= STUD_POS_Y,
                    "+z" | "z" | "front" => m |= STUD_POS_Z,
                    "-z" | "back" => m |= STUD_NEG_Z,
                    "+x" | "x" | "right" => m |= STUD_POS_X,
                    "-x" | "left" => m |= STUD_NEG_X,
                    _ => {}
                }
            }
            m
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LegoMergeOpts {
    pub cell_x: f32,
    pub plate_y: f32,
    pub stud_mask: u8,
    pub stud_r: f32,
    pub stud_h: f32,
    pub stud_seg: u32,
    pub seam: f32,
    pub ao_strength: f32,
    pub jitter: f32,
    pub solid_fill: bool,
    pub brick_joints: bool,
    pub seed: u32,
    pub max_cells: usize,
}

impl Default for LegoMergeOpts {
    fn default() -> Self {
        Self {
            cell_x: 0.12,
            plate_y: 0.72,
            stud_mask: STUD_POS_Y,
            stud_r: 0.305,
            stud_h: 0.215,
            stud_seg: 10,
            seam: 0.032,
            ao_strength: 0.48,
            jitter: 0.032,
            solid_fill: true,
            brick_joints: true,
            seed: 7,
            max_cells: 36_000,
        }
    }
}

#[inline]
fn srgb_vcol(rgb: [f32; 3], ao: f32) -> [f32; 4] {
    [
        (rgb[0] * ao).clamp(0.0, 1.5),
        (rgb[1] * ao).clamp(0.0, 1.5),
        (rgb[2] * ao).clamp(0.0, 1.5),
        1.0,
    ]
}

fn push_quad_vc(
    out: &mut Mesh,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    p3: Vec3,
    n: Vec3,
    c0: [f32; 4],
    c1: [f32; 4],
    c2: [f32; 4],
    c3: [f32; 4],
) {
    let base = out.positions.len() as u32;
    let na = n.to_arr();
    for (p, uv, c) in [
        (p0, [0.0, 0.0], c0),
        (p1, [1.0, 0.0], c1),
        (p2, [1.0, 1.0], c2),
        (p3, [0.0, 1.0], c3),
    ] {
        out.positions.push(p.to_arr());
        out.normals.push(na);
        out.uvs.push(uv);
        out.colors.push(c);
    }
    out.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Emit a cylindrical beveled LEGO stud oriented along `axis_n` (unit normal of face).
fn push_lego_stud(
    out: &mut Mesh,
    base_center: Vec3,
    axis_n: Vec3,
    rad: f32,
    height: f32,
    seg: u32,
    rgb: [f32; 3],
    base_ao: f32,
) {
    let up_ref = if axis_n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let u_ax = up_ref.cross(axis_n).norm();
    let v_ax = axis_n.cross(u_ax).norm();
    let seg = seg.clamp(6, 16) as usize;
    let bev = (height * 0.22).min(rad * 0.22);
    let r_top = (rad - bev * 0.82).max(rad * 0.65);
    let h_mid = (height - bev).max(height * 0.55);

    let c_base = srgb_vcol(rgb, (base_ao * 0.84).clamp(0.2, 1.15));
    let c_mid = srgb_vcol(rgb, (base_ao * 1.02).clamp(0.2, 1.18));
    let c_top = srgb_vcol(rgb, (base_ao * 1.05).clamp(0.2, 1.2));

    let ring_base = out.positions.len() as u32;
    for i in 0..seg {
        let a = (i as f32 / seg as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let dir = u_ax * ca + v_ax * sa;
        // 0: base ring (radial normal), 1: mid ring (radial normal), 2: top bevel ring (tilted normal)
        let p0 = base_center + dir * rad;
        let p1 = base_center + dir * rad + axis_n * h_mid;
        let p2 = base_center + dir * r_top + axis_n * height;
        let n_bev = (dir * 0.62 + axis_n * 0.78).norm();

        out.positions.push(p0.to_arr());
        out.normals.push(dir.to_arr());
        out.uvs.push([i as f32 / seg as f32, 0.0]);
        out.colors.push(c_base);

        out.positions.push(p1.to_arr());
        out.normals.push(dir.to_arr());
        out.uvs.push([i as f32 / seg as f32, 0.7]);
        out.colors.push(c_mid);

        out.positions.push(p2.to_arr());
        out.normals.push(n_bev.to_arr());
        out.uvs.push([i as f32 / seg as f32, 1.0]);
        out.colors.push(c_top);
    }

    for i in 0..seg {
        let nxt = (i + 1) % seg;
        let i0 = ring_base + (i * 3) as u32;
        let n0 = ring_base + (nxt * 3) as u32;
        // Barrel quad
        out.indices.extend_from_slice(&[i0, n0, n0 + 1, i0, n0 + 1, i0 + 1]);
        // Top chamfer ring
        out.indices.extend_from_slice(&[i0 + 1, n0 + 1, n0 + 2, i0 + 1, n0 + 2, i0 + 2]);
    }

    // Separate flat cap vertices so top highlight is crisp and flat (zero star-pinching)
    let cap_center = out.positions.len() as u32;
    let top_ctr = base_center + axis_n * height;
    out.positions.push(top_ctr.to_arr());
    out.normals.push(axis_n.to_arr());
    out.uvs.push([0.5, 0.5]);
    out.colors.push(c_top);
    for i in 0..seg {
        let a = (i as f32 / seg as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let dir = u_ax * ca + v_ax * sa;
        let p = top_ctr + dir * r_top;
        out.positions.push(p.to_arr());
        out.normals.push(axis_n.to_arr());
        out.uvs.push([0.5 + 0.5 * ca, 0.5 + 0.5 * sa]);
        out.colors.push(c_top);
    }
    for i in 0..seg {
        let nxt = (i + 1) % seg;
        out.indices.extend_from_slice(&[cap_center, cap_center + 1 + i as u32, cap_center + 1 + nxt as u32]);
    }
}

/// Emit a single brick face with subtle beveled perimeter micro-seams so every LEGO plate/brick edge catches light.
fn push_beveled_brick_face(
    out: &mut Mesh,
    center: Vec3,
    scale_xyz: Vec3,
    n_vec: Vec3,
    corners: [[f32; 3]; 4],
    aos: [f32; 4],
    rgb: [f32; 3],
    seam: f32,
    edge_seam_mask: [bool; 4], // which of the 4 face edges have a visible brick seam
) {
    let mut world_c = [Vec3::ZERO; 4];
    for k in 0..4 {
        world_c[k] = Vec3::new(
            center.x + corners[k][0] * scale_xyz.x,
            center.y + corners[k][1] * scale_xyz.y,
            center.z + corners[k][2] * scale_xyz.z,
        );
    }
    if seam <= 0.002 {
        let cols = [
            srgb_vcol(rgb, aos[0]),
            srgb_vcol(rgb, aos[1]),
            srgb_vcol(rgb, aos[2]),
            srgb_vcol(rgb, aos[3]),
        ];
        push_quad_vc(out, world_c[0], world_c[1], world_c[2], world_c[3], n_vec, cols[0], cols[1], cols[2], cols[3]);
        return;
    }

    let face_ctr = (world_c[0] + world_c[1] + world_c[2] + world_c[3]) * 0.25;
    let bev_inset = seam.clamp(0.004, 0.14);
    let bev_drop = scale_xyz.x.min(scale_xyz.y).min(scale_xyz.z) * (bev_inset * 0.72);
    let mut inner_c = [Vec3::ZERO; 4];
    let mut outer_c = [Vec3::ZERO; 4];
    for k in 0..4 {
        let prev_e = (k + 3) % 4;
        let has_s = edge_seam_mask[k] || edge_seam_mask[prev_e];
        let ins = if has_s { bev_inset } else { bev_inset * 0.32 };
        let drp = if has_s { bev_drop } else { bev_drop * 0.22 };
        inner_c[k] = world_c[k] + (face_ctr - world_c[k]) * ins;
        outer_c[k] = world_c[k] - n_vec * drp;
    }

    let c_in = [
        srgb_vcol(rgb, aos[0]),
        srgb_vcol(rgb, aos[1]),
        srgb_vcol(rgb, aos[2]),
        srgb_vcol(rgb, aos[3]),
    ];
    // Flat central face
    push_quad_vc(out, inner_c[0], inner_c[1], inner_c[2], inner_c[3], n_vec, c_in[0], c_in[1], c_in[2], c_in[3]);

    // 4 subtle chamfer strips around perimeter (catches realistic ABS specular seam lines!)
    for k in 0..4 {
        let nxt = (k + 1) % 4;
        let e_vec = outer_c[nxt] - outer_c[k];
        let side_dir = (inner_c[k] - outer_c[k]).norm();
        let raw_n = e_vec.cross(side_dir);
        let bn = if raw_n.dot(n_vec) >= 0.0 { raw_n.norm() } else { (-raw_n).norm() };
        let seam_k = if edge_seam_mask[k] { 0.80 } else { 0.93 };
        let co0 = srgb_vcol(rgb, (aos[k] * seam_k).clamp(0.18, 1.1));
        let co1 = srgb_vcol(rgb, (aos[nxt] * seam_k).clamp(0.18, 1.1));
        push_quad_vc(out, outer_c[k], outer_c[nxt], inner_c[nxt], inner_c[k], bn, co0, co1, c_in[nxt], c_in[k]);
    }
}

fn rasterize_lego_cells(
    sources: &[(Mesh, [f32; 3], f32, f32, bool)],
    px: f32,
    py: f32,
) -> HashMap<(i32, i32, i32), VoxelCell> {
    let mut cells: HashMap<(i32, i32, i32), VoxelCell> = HashMap::new();
    let min_step = px.min(py);
    for (mesh, base_rgb, rough, metal, is_emissive) in sources {
        let has_vc = mesh.colors.len() == mesh.positions.len();
        for tri in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let p0 = Vec3::from_arr(mesh.positions[i0]);
            let p1 = Vec3::from_arr(mesh.positions[i1]);
            let p2 = Vec3::from_arr(mesh.positions[i2]);
            let c0 = if has_vc { mesh.colors[i0] } else { [1.0, 1.0, 1.0, 1.0] };
            let c1 = if has_vc { mesh.colors[i1] } else { [1.0, 1.0, 1.0, 1.0] };
            let c2 = if has_vc { mesh.colors[i2] } else { [1.0, 1.0, 1.0, 1.0] };
            let e_max = (p1 - p0).len().max((p2 - p0).len()).max((p2 - p1).len());
            let steps = ((e_max / (min_step * 0.45)).ceil() as usize).clamp(1, 36);
            for a in 0..=steps {
                let fa = a as f32 / steps as f32;
                for b in 0..=(steps - a) {
                    let fb = b as f32 / steps as f32;
                    let fc = (1.0 - fa - fb).max(0.0);
                    let p = p0 * fc + p1 * fa + p2 * fb;
                    let gx = (p.x / px).floor() as i32;
                    let gy = (p.y / py).floor() as i32;
                    let gz = (p.z / px).floor() as i32;
                    let rgb = [
                        (base_rgb[0] * (c0[0] * fc + c1[0] * fa + c2[0] * fb)).clamp(0.0, 1.5),
                        (base_rgb[1] * (c0[1] * fc + c1[1] * fa + c2[1] * fb)).clamp(0.0, 1.5),
                        (base_rgb[2] * (c0[2] * fc + c1[2] * fa + c2[2] * fb)).clamp(0.0, 1.5),
                    ];
                    cells.insert((gx, gy, gz), VoxelCell { rgb, rough: *rough, metal: *metal, is_emissive: *is_emissive });
                }
            }
        }
    }
    cells
}

fn solid_fill_lego_cells(cells: &mut HashMap<(i32, i32, i32), VoxelCell>, max_total: usize) {
    if cells.is_empty() || cells.len() >= max_total {
        return;
    }
    let (mut min_x, mut min_y, mut min_z) = (i32::MAX, i32::MAX, i32::MAX);
    let (mut max_x, mut max_y, mut max_z) = (i32::MIN, i32::MIN, i32::MIN);
    for &(x, y, z) in cells.keys() {
        min_x = min_x.min(x); min_y = min_y.min(y); min_z = min_z.min(z);
        max_x = max_x.max(x); max_y = max_y.max(y); max_z = max_z.max(z);
    }
    let (sx, sy, sz) = ((max_x - min_x + 3) as usize, (max_y - min_y + 3) as usize, (max_z - min_z + 3) as usize);
    if sx.saturating_mul(sy).saturating_mul(sz) > 650_000 {
        return;
    }
    let mut outside = vec![false; sx * sy * sz];
    let idx = |x: i32, y: i32, z: i32| -> usize {
        ((x - (min_x - 1)) as usize) + ((y - (min_y - 1)) as usize) * sx + ((z - (min_z - 1)) as usize) * sx * sy
    };
    let mut q = VecDeque::new();
    let start = (min_x - 1, min_y - 1, min_z - 1);
    outside[idx(start.0, start.1, start.2)] = true;
    q.push_back(start);
    let dirs = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    while let Some((cx, cy, cz)) = q.pop_front() {
        for d in dirs {
            let (nx, ny, nz) = (cx + d[0], cy + d[1], cz + d[2]);
            if nx < min_x - 1 || nx > max_x + 1 || ny < min_y - 1 || ny > max_y + 1 || nz < min_z - 1 || nz > max_z + 1 {
                continue;
            }
            let ni = idx(nx, ny, nz);
            if outside[ni] || cells.contains_key(&(nx, ny, nz)) {
                continue;
            }
            outside[ni] = true;
            q.push_back((nx, ny, nz));
        }
    }
    let sample_cell = *cells.values().next().unwrap();
    let mut added = Vec::new();
    for z in min_z..=max_z {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if !outside[idx(x, y, z)] && !cells.contains_key(&(x, y, z)) {
                    let mut chosen = sample_cell;
                    for d in dirs {
                        if let Some(&nb) = cells.get(&(x + d[0], y + d[1], z + d[2])) {
                            chosen = nb;
                            break;
                        }
                    }
                    added.push(((x, y, z), chosen));
                }
            }
        }
    }
    if cells.len() + added.len() <= max_total {
        for (k, v) in added {
            cells.insert(k, v);
        }
    }
}

/// Convert sculpted meshes into an authentic interlocking LEGO brick mesh aligned to the global world stud grid.
pub fn lego_merge_colored(
    sources: &[(Mesh, [f32; 3], f32, f32, bool)],
    opts: LegoMergeOpts,
) -> (Mesh, usize) {
    let mut px = opts.cell_x.clamp(0.025, 0.8);
    let plate_y = opts.plate_y.clamp(0.32, 1.25);
    let mut py = px * plate_y;
    let mut cells = rasterize_lego_cells(sources, px, py);
    if opts.solid_fill {
        solid_fill_lego_cells(&mut cells, opts.max_cells);
    }
    if cells.len() > opts.max_cells && opts.max_cells >= 256 {
        let ratio = (cells.len() as f32 / opts.max_cells as f32).cbrt();
        px = (px * ratio * 1.06).min(0.8);
        py = px * plate_y;
        cells = rasterize_lego_cells(sources, px, py);
        if opts.solid_fill {
            solid_fill_lego_cells(&mut cells, opts.max_cells);
        }
    }
    let cell_count = cells.len();
    let mesh = build_lego_mesh_from_cells(&cells, px, py, opts);
    (mesh, cell_count)
}

pub fn build_lego_mesh_from_cells(
    cells: &HashMap<(i32, i32, i32), VoxelCell>,
    px: f32,
    py: f32,
    opts: LegoMergeOpts,
) -> Mesh {
    let mut out = Mesh::new();
    if cells.is_empty() {
        return out;
    }
    let occ: HashSet<(i32, i32, i32)> = cells.keys().copied().collect();
    let has = |x: i32, y: i32, z: i32| occ.contains(&(x, y, z));
    let scale_xyz = Vec3::new(px, py, px);
    let stud_r = (px * opts.stud_r.clamp(0.20, 0.42)).max(0.005);
    let stud_h = (px * opts.stud_h.clamp(0.08, 0.45)).max(0.004);

    // Deterministic running-bond brick grouping ID per horizontal row so vertical joints stagger realistically
    let brick_id = |x: i32, y: i32, z: i32| -> i32 {
        let shift = (y & 1) + ((z & 1) * 2);
        let run_x = (x + shift).div_euclid(2);
        let run_z = if (y & 1) == 0 { z } else { (z + (x & 1)).div_euclid(2) };
        run_x.wrapping_mul(374761393) ^ run_z.wrapping_mul(668265263) ^ y.wrapping_mul(2147483647)
    };

    for (&(gx, gy, gz), cell) in cells {
        let h = hash_cell(gx, gy, gz, opts.seed);
        let j = ((h & 0xff) as f32 / 255.0 - 0.5) * 2.0 * opts.jitter.clamp(0.0, 0.14);
        let rgb = [
            (cell.rgb[0] * (1.0 + j)).clamp(0.0, 1.4),
            (cell.rgb[1] * (1.0 + j)).clamp(0.0, 1.4),
            (cell.rgb[2] * (1.0 + j)).clamp(0.0, 1.4),
        ];
        let center = Vec3::new((gx as f32 + 0.5) * px, (gy as f32 + 0.5) * py, (gz as f32 + 0.5) * px);
        let my_bid = brick_id(gx, gy, gz);

        for (fi, &(dir, n_arr, corners)) in VOX_FACES.iter().enumerate() {
            let (nx, ny, nz) = (gx + dir[0], gy + dir[1], gz + dir[2]);
            if has(nx, ny, nz) {
                continue;
            }
            let n_vec = Vec3::from_arr(n_arr);
            let mut aos = [1.0f32; 4];
            for k in 0..4 {
                aos[k] = voxel_corner_ao(&has, gx, gy, gz, dir, corners[k], opts.ao_strength);
            }

            // Horizontal plate seams are ALWAYS visible between Y layers; vertical seams follow running-bond brick spans
            let edge_seams = if opts.brick_joints {
                match fi {
                    2 | 3 => [
                        brick_id(gx, gy, gz + 1) != my_bid,
                        brick_id(gx + 1, gy, gz) != my_bid,
                        brick_id(gx, gy, gz - 1) != my_bid,
                        brick_id(gx - 1, gy, gz) != my_bid,
                    ],
                    0 | 1 => [true, brick_id(gx, gy, gz - dir[0]) != my_bid, true, brick_id(gx, gy, gz + dir[0]) != my_bid],
                    _ => [true, brick_id(gx + dir[2], gy, gz) != my_bid, true, brick_id(gx - dir[2], gy, gz) != my_bid],
                }
            } else {
                [true; 4]
            };

            push_beveled_brick_face(&mut out, center, scale_xyz, n_vec, corners, aos, rgb, opts.seam, edge_seams);

            // Stud placement on exposed faces matching stud_mask
            let face_bit = match fi {
                2 => STUD_POS_Y,
                4 => STUD_POS_Z,
                5 => STUD_NEG_Z,
                0 => STUD_POS_X,
                1 => STUD_NEG_X,
                _ => 0,
            };
            if (opts.stud_mask & face_bit) != 0 {
                let avg_ao = (aos[0] + aos[1] + aos[2] + aos[3]) * 0.25;
                let half_ext = if dir[1] != 0 { py * 0.5 } else { px * 0.5 };
                let s_base = center + n_vec * (half_ext - 0.001);
                // On SNOT side faces, clamp stud radius to fit comfortably inside plate height
                let eff_r = if dir[1] == 0 { stud_r.min(py * 0.42) } else { stud_r };
                push_lego_stud(&mut out, s_base, n_vec, eff_r, stud_h, opts.stud_seg, rgb, avg_ao);
            }
        }
    }
    out
}

/// Faceted classic LEGO plant leaf cluster (`lego_leaf [scale=1] [fronds=4] [droop=0.25] [stalk=0.35] [stud=1] [col=#3d8a22]`).
pub fn make_lego_leaf(params: &[String]) -> Mesh {
    let mut scale = 1.0f32;
    let mut fronds = 4usize;
    let mut droop = 0.28f32;
    let mut stalk_h = 0.36f32;
    let mut has_stud = true;
    let mut col_main = hex_to_rgb_f32("#458c24");
    let mut col_dark = hex_to_rgb_f32("#2c6115");

    for (idx, p) in params.iter().enumerate() {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "scale" | "sz" => scale = v.parse().unwrap_or(scale),
                "fronds" | "n" | "leaves" => fronds = v.parse::<usize>().unwrap_or(fronds).clamp(1, 8),
                "droop" | "tilt" => droop = v.parse().unwrap_or(droop).clamp(-0.3, 1.1),
                "stalk" | "stem" => stalk_h = v.parse().unwrap_or(stalk_h).clamp(0.0, 2.0),
                "stud" => has_stud = v != "0" && !v.eq_ignore_ascii_case("false"),
                "c" | "col" | "color" => col_main = hex_to_rgb_f32(v),
                "c2" | "col2" => col_dark = hex_to_rgb_f32(v),
                _ => {}
            }
        } else if idx == 0 {
            if let Ok(v) = p.parse::<f32>() { scale = v; }
        } else if idx == 1 {
            if let Ok(v) = p.parse::<usize>() { fronds = v.clamp(1, 8); }
        }
    }

    let mut out = Mesh::new();
    let s = scale.clamp(0.15, 6.0);
    let stem_r = 0.08 * s;
    let sh = stalk_h * s;

    // Cylindrical LEGO stalk
    if sh > 0.01 {
        push_lego_stud(&mut out, Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), stem_r, sh, 8, col_dark, 0.92);
    }
    if has_stud {
        push_lego_stud(&mut out, Vec3::new(0.0, sh, 0.0), Vec3::new(0.0, 1.0, 0.0), stem_r * 1.15, 0.09 * s, 10, col_main, 1.0);
    }

    // Thick beveled diamond/chevron LEGO foliage blades radiating outward
    let leaf_len = 0.68 * s;
    let leaf_w = 0.25 * s;
    let thick = 0.048 * s;
    let c_top = srgb_vcol(col_main, 1.04);
    let c_edge = srgb_vcol(col_main, 0.90);
    let c_bot = srgb_vcol(col_dark, 0.78);

    for i in 0..fronds {
        let ang = (i as f32 / fronds as f32) * TAU + 0.35;
        let (sa, ca) = ang.sin_cos();
        let fwd = Vec3::new(ca, -droop, sa).norm();
        let side = Vec3::new(-sa, 0.0, ca).norm();
        let up = side.cross(fwd).norm();

        let root = Vec3::new(0.0, sh + 0.01 * s, 0.0) + Vec3::new(ca, 0.0, sa) * (stem_r * 0.7);
        let mid_l = root + fwd * (leaf_len * 0.44) - side * leaf_w + up * (0.025 * s);
        let mid_r = root + fwd * (leaf_len * 0.44) + side * leaf_w + up * (0.025 * s);
        let ridge = root + fwd * (leaf_len * 0.46) + up * (thick * 0.95);
        let tip = root + fwd * leaf_len - up * (0.06 * s);

        let root_b = root - up * thick;
        let mid_lb = mid_l - up * (thick * 0.75);
        let mid_rb = mid_r - up * (thick * 0.75);
        let tip_b = tip - up * (thick * 0.35);

        let push_tri_flat = |m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, col: [f32; 4]| {
            let n = (b - a).cross(c - a).norm();
            let base = m.positions.len() as u32;
            for p in [a, b, c] {
                m.positions.push(p.to_arr());
                m.normals.push(n.to_arr());
                m.uvs.push([0.5, 0.5]);
                m.colors.push(col);
            }
            m.indices.extend_from_slice(&[base, base + 1, base + 2]);
        };

        // Top faceted 4-triangle diamond crown (catches crisp LEGO plastic bevel highlights!)
        push_tri_flat(&mut out, root, mid_r, ridge, c_top);
        push_tri_flat(&mut out, root, ridge, mid_l, c_top);
        push_tri_flat(&mut out, ridge, mid_r, tip, c_edge);
        push_tri_flat(&mut out, ridge, tip, mid_l, c_edge);

        // Bottom surface
        push_tri_flat(&mut out, root_b, mid_lb, tip_b, c_bot);
        push_tri_flat(&mut out, root_b, tip_b, mid_rb, c_bot);

        // Side beveled thickness walls
        for (t0, t1, b0, b1) in [
            (root, mid_r, root_b, mid_rb),
            (mid_r, tip, mid_rb, tip_b),
            (tip, mid_l, tip_b, mid_lb),
            (mid_l, root, mid_lb, root_b),
        ] {
            let n = (t1 - t0).cross(b0 - t0).norm();
            push_quad_vc(&mut out, t0, t1, b1, b0, n, c_edge, c_edge, c_bot, c_bot);
        }
    }
    out
}

/// Textured LEGO forest-floor baseplate with multi-tone brown/earth plates, moss studs, and soil crumbs.
pub fn make_lego_floor(params: &[String]) -> Mesh {
    let mut width = 7.2f32;
    let mut depth = 6.4f32;
    let mut cell = 0.16f32;
    let mut plate_y = 0.42f32;
    let mut moss_prob = 0.085f32;
    let mut crumbs = 0.35f32;
    let mut clear_r = 1.15f32;
    let mut seed = 17u32;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "w" | "width" => width = v.parse().unwrap_or(width).clamp(1.0, 20.0),
                "d" | "depth" => depth = v.parse().unwrap_or(depth).clamp(1.0, 20.0),
                "cell" | "c" => cell = v.parse().unwrap_or(cell).clamp(0.06, 0.5),
                "plate_y" | "py" => plate_y = v.parse().unwrap_or(plate_y).clamp(0.25, 0.9),
                "moss" => moss_prob = v.parse().unwrap_or(moss_prob).clamp(0.0, 0.5),
                "crumbs" | "dirt" => crumbs = v.parse().unwrap_or(crumbs).clamp(0.0, 1.0),
                "clear" | "clear_r" => clear_r = v.parse().unwrap_or(clear_r).clamp(0.0, 4.0),
                "seed" => seed = v.parse().unwrap_or(seed),
                _ => {}
            }
        }
    }

    let palette_earth = [
        hex_to_rgb_f32("#6b3c1c"), // reddish brown
        hex_to_rgb_f32("#5a3217"), // dark earth brown
        hex_to_rgb_f32("#7d4924"), // medium warm brown
        hex_to_rgb_f32("#8f5a2e"), // sunlit ochre brown
        hex_to_rgb_f32("#4a2914"), // deep soil shadow
        hex_to_rgb_f32("#724424"), // clay brown
    ];
    let palette_moss = [
        hex_to_rgb_f32("#6ea628"),
        hex_to_rgb_f32("#568f20"),
        hex_to_rgb_f32("#84ba32"),
    ];

    let nx = ((width / cell).round() as i32).clamp(6, 56);
    let nz = ((depth / cell).round() as i32).clamp(6, 56);
    let hx = nx / 2;
    let hz = nz / 2;
    let py = cell * plate_y;

    let mut cells: HashMap<(i32, i32, i32), VoxelCell> = HashMap::new();
    for gz in -hz..hz {
        for gx in -hx..hx {
            let wx = (gx as f32 + 0.5) * cell;
            let wz = (gz as f32 + 0.5) * cell;
            let dist = wx.hypot(wz);
            // Smooth radial mounding outside hero pad
            let h = hash_cell(gx, 0, gz, seed);
            let patch = hash_cell(gx.div_euclid(2), 3, gz.div_euclid(2), seed + 9);
            let col = palette_earth[(patch as usize) % palette_earth.len()];
            // Base plate always at gy = -1 (top at y = 0.0!)
            cells.insert((gx, -1, gz), VoxelCell { rgb: col, rough: 0.34, metal: 0.0, is_emissive: false });
            let r01 = (h & 0xffff) as f32 / 65535.0;
            // Subtle stepped terrain plates outside the flat toad footprint
            if dist > clear_r {
                let mound = ((wx * 0.55).sin() * (wz * 0.45).cos() + 0.35) * 0.5;
                if r01 < 0.34 + mound * 0.28 {
                    let c2 = palette_earth[((h >> 8) as usize) % palette_earth.len()];
                    cells.insert((gx, 0, gz), VoxelCell { rgb: c2, rough: 0.34, metal: 0.0, is_emissive: false });
                    if dist > clear_r + 1.1 && r01 < 0.14 {
                        cells.insert((gx, 1, gz), VoxelCell { rgb: c2, rough: 0.36, metal: 0.0, is_emissive: false });
                    }
                }
                // Scattered green 1x1 LEGO moss studs in foreground & midground
                let hm = hash_cell(gx, 19, gz, seed + 41);
                let m01 = (hm & 0xffff) as f32 / 65535.0;
                let edge_boost = if wz > 0.7 || wx.abs() > 1.3 { 1.45 } else { 0.85 };
                if m01 < moss_prob * edge_boost {
                    let top_y = if cells.contains_key(&(gx, 1, gz)) { 2 } else if cells.contains_key(&(gx, 0, gz)) { 1 } else { 0 };
                    let mc = palette_moss[(hm as usize) % palette_moss.len()];
                    cells.insert((gx, top_y, gz), VoxelCell { rgb: mc, rough: 0.28, metal: 0.0, is_emissive: false });
                }
            }
        }
    }

    let mut mesh = build_lego_mesh_from_cells(
        &cells,
        cell,
        py,
        LegoMergeOpts {
            cell_x: cell,
            plate_y,
            stud_mask: STUD_POS_Y,
            stud_r: 0.30,
            stud_h: 0.20,
            stud_seg: 8,
            seam: 0.036,
            ao_strength: 0.48,
            jitter: 0.045,
            solid_fill: false,
            brick_joints: true,
            seed,
            max_cells: 24_000,
        },
    );

    // Add tiny organic dirt crumbs / soil granules tucked on top of foreground & mid ground plates
    if crumbs > 0.01 {
        let crumb_n = ((nx * nz) as f32 * crumbs * 0.45) as usize;
        for i in 0..crumb_n.min(900) {
            let h = hash_cell(i as i32, 71, (i as i32) * 3, seed + 103);
            let fx = (((h & 0xfff) as f32 / 4095.0) - 0.5) * width * 0.86;
            let fz = ((((h >> 12) & 0xfff) as f32 / 4095.0) - 0.5) * depth * 0.86;
            let gx = (fx / cell).floor() as i32;
            let gz = (fz / cell).floor() as i32;
            let top_gy = if cells.contains_key(&(gx, 1, gz)) { 2 } else if cells.contains_key(&(gx, 0, gz)) { 1 } else { 0 };
            let wy = top_gy as f32 * py;
            let sz = cell * (0.10 + ((h >> 24) as f32 / 255.0) * 0.14);
            let col = palette_earth[(h as usize) % palette_earth.len()];
            let c_top = srgb_vcol(col, 0.92);
            let c_side = srgb_vcol(col, 0.72);
            let ctr = Vec3::new(fx, wy + sz * 0.45, fz);
            let hs = Vec3::new(sz, sz * 0.65, sz);
            for &(dir, n_arr, corners) in &VOX_FACES {
                if dir[1] < 0 { continue; }
                let n = Vec3::from_arr(n_arr);
                let vc = if dir[1] > 0 { c_top } else { c_side };
                let p0 = Vec3::new(ctr.x + corners[0][0] * hs.x, ctr.y + corners[0][1] * hs.y, ctr.z + corners[0][2] * hs.z);
                let p1 = Vec3::new(ctr.x + corners[1][0] * hs.x, ctr.y + corners[1][1] * hs.y, ctr.z + corners[1][2] * hs.z);
                let p2 = Vec3::new(ctr.x + corners[2][0] * hs.x, ctr.y + corners[2][1] * hs.y, ctr.z + corners[2][2] * hs.z);
                let p3 = Vec3::new(ctr.x + corners[3][0] * hs.x, ctr.y + corners[3][1] * hs.y, ctr.z + corners[3][2] * hs.z);
                push_quad_vc(&mut mesh, p0, p1, p2, p3, n, vc, vc, vc, vc);
            }
        }
    }
    mesh
}
