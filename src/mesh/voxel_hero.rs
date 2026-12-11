// Reusable AAA Voxel Hero & Architecture Generators (Clean-Room MIT, 0 external deps)
//   - `vox_hair`: Wide lush radial spiky anime voxel hair crown with chunky overhanging forehead bangs,
//                 dark undercut sides/nape, 3-tone spike shading, 4-corner AO & micro-bevel chamfers
//   - `vox_pagoda`: Multi-story traditional Japanese voxel shrine/pagoda with sweeping dark tiled eaves,
//                   timber pillars, fine shoji lattice mullions & controlled warm amber glowing windows
//   - `anime_head`: Sculpted angular anime head mesh with undistorted front-face UVs for `tex=anime_face:...`

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Vec2, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::voxel_forge::{build_voxel_mesh_from_cells, VoxelCell, VoxelMergeOpts};
use super::Mesh;

fn param_f(params: &[String], keys: &[&str], def: f32) -> f32 {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                if let Ok(x) = v.parse::<f32>() {
                    return x;
                }
            }
        }
    }
    def
}

fn param_s<'a>(params: &'a [String], keys: &[&str]) -> Option<&'a str> {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                return Some(v);
            }
        }
    }
    None
}

#[inline]
fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp_f32(a[0], b[0], t), lerp_f32(a[1], b[1], t), lerp_f32(a[2], b[2], t)]
}

/// Sculpted angular anime head with tapered chin, subtle nose bridge, and undistorted front-face UVs.
/// DSL: `anime_head <id> [r=0.38 h=0.49 jaw=0.58 seg=32 rings=24]`
pub fn make_anime_head(params: &[String]) -> Mesh {
    let rx = param_f(params, &["r", "rx", "rad", "w"], 0.36).clamp(0.1, 10.0);
    let ry = param_f(params, &["h", "ry"], rx * 1.24).clamp(0.1, 12.0);
    let rz = param_f(params, &["d", "rz"], rx * 1.08).clamp(0.1, 10.0);
    let jaw_taper = param_f(params, &["jaw", "chin"], 0.56).clamp(0.35, 0.95);
    let seg = param_f(params, &["seg", "segs"], 32.0).round().clamp(14.0, 48.0) as usize;
    let rings = param_f(params, &["rings"], 24.0).round().clamp(10.0, 32.0) as usize;

    let mut m = Mesh::new();
    for ri in 0..=rings {
        let vf = ri as f32 / rings as f32;
        let phi = (vf - 0.5) * PI;
        let y_unit = phi.sin();
        let ring_r = phi.cos().max(0.001);

        let lower_t = ((-y_unit).clamp(0.0, 1.0)).powf(1.30);
        let x_taper = lerp_f32(1.0, jaw_taper, lower_t);
        let z_taper = lerp_f32(1.0, 0.85, lower_t);

        for si in 0..=seg {
            let uf = si as f32 / seg as f32;
            let theta = (uf - 0.5) * TAU;
            let sin_t = theta.sin();
            let cos_t = theta.cos();

            let mut x = sin_t * ring_r * rx * x_taper;
            let mut y = y_unit * ry;
            let mut z = cos_t * ring_r * rz * z_taper;

            let front = cos_t.max(0.0);
            if front > 0.05 {
                z *= 1.0 - 0.07 * front.powi(3) * (1.0 - y_unit.abs()).powf(1.2);
                let chin_k = (-y_unit - 0.52).clamp(0.0, 0.48) / 0.48;
                z += chin_k * front.powi(2) * rz * 0.10;
                y -= chin_k * front * ry * 0.06;
                let nose_x = (-(sin_t / 0.14).powi(2)).exp();
                let nose_y = (-((y_unit + 0.10) / 0.18).powi(2)).exp();
                z += nose_x * nose_y * front.powi(2) * rz * 0.08;
                if y_unit < -0.15 && y_unit > -0.82 {
                    x *= 1.0 - 0.07 * ((-y_unit - 0.15) / 0.67) * sin_t.abs();
                }
            }

            let u_face = (0.5 + (theta / 2.20)).clamp(0.02, 0.98);
            let v_face = (0.5 + y_unit * 0.52).clamp(0.02, 0.98);
            let n = Vec3::new(x / rx.max(0.01), y / ry.max(0.01), z / rz.max(0.01)).norm();
            m.push_vert(Vec3::new(x, y, z), n, Vec2::new(u_face, v_face));
        }
    }

    let row = (seg + 1) as u32;
    for ri in 0..rings {
        for si in 0..seg {
            let a = ri as u32 * row + si as u32;
            let b = a + 1;
            let c = a + row + 1;
            let d = a + row;
            m.push_quad(a, b, c, d);
        }
    }
    m.compute_smooth_normals();
    m
}

/// Wide lush radial spiky voxel anime hair crown with chunky forehead bangs & dark undercut!
/// DSL: `vox_hair <id> r=0.68 h=0.68 vox=0.032 c1=#f0949e c2=#9e4254 undercut=#181218 spikes=82 bevel=0.05`
pub fn make_vox_hair(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 0.66).clamp(0.18, 4.0);
    let h = param_f(params, &["h", "height"], r * 1.02).clamp(0.18, 5.0);
    let vox = param_f(params, &["vox", "cell"], (r * 0.048).clamp(0.020, 0.08)).clamp(0.018, 0.15);
    let spikes = param_f(params, &["spikes", "count", "n"], 80.0).round().clamp(24.0, 140.0) as u32;
    let bevel = param_f(params, &["bevel", "bev"], 0.052).clamp(0.0, 0.16);
    let ao = param_f(params, &["ao"], 0.72).clamp(0.0, 0.85);
    let jitter = param_f(params, &["jitter", "jit"], 0.13).clamp(0.0, 0.25);
    let seed = param_f(params, &["seed"], 7.0).round() as u32;

    let c1 = hex_to_rgb_f32(param_s(params, &["c1", "top", "color"]).unwrap_or("#f296a0"));
    let c2 = hex_to_rgb_f32(param_s(params, &["c2", "base", "shadow"]).unwrap_or("#963c50"));
    let c_root = [c2[0] * 0.62, c2[1] * 0.56, c2[2] * 0.64];
    let c_under = hex_to_rgb_f32(param_s(params, &["undercut", "c3", "dark"]).unwrap_or("#191318"));

    let mut cells: HashMap<(i32, i32, i32), VoxelCell> = HashMap::new();
    let put = |cells: &mut HashMap<(i32, i32, i32), VoxelCell>, p: Vec3, rgb: [f32; 3], overwrite: bool| {
        let key = ((p.x / vox).round() as i32, (p.y / vox).round() as i32, (p.z / vox).round() as i32);
        let cell = VoxelCell { rgb, rough: 0.62, metal: 0.04, is_emissive: false };
        if overwrite {
            cells.insert(key, cell);
        } else {
            cells.entry(key).or_insert(cell);
        }
    };

    // 1. Dark undercut shaved back/nape (leaves front face AND side ears cleanly exposed!)
    let nx = (r * 1.15 / vox).ceil() as i32;
    let ny = (h * 0.95 / vox).ceil() as i32;
    for iz in -nx..=nx {
        for iy in (-ny * 2 / 3)..=(ny / 2) {
            for ix in -nx..=nx {
                let fx = ix as f32 * vox;
                let fy = iy as f32 * vox;
                let fz = iz as f32 * vox;
                let e = (fx / (r * 0.60)).powi(2) + ((fy + h * 0.22) / (h * 0.56)).powi(2) + (fz / (r * 0.64)).powi(2);
                if e >= 0.72 && e <= 1.02 {
                    // Open front face & ear cutout zone so left ear + cheek read cleanly!
                    let in_face_or_ear = fz > -r * 0.04 && fy < h * 0.06;
                    if !in_face_or_ear && fy > -h * 0.50 && fy < h * 0.14 {
                        put(&mut cells, Vec3::new(fx, fy, fz), c_under, false);
                    }
                }
            }
        }
    }

    // 2. Wide voluminous rounded inner pink crown shell (broad Yuji silhouette, flaring out at temples & top!)
    for iz in -nx..=nx {
        for iy in (-ny / 6)..=ny {
            for ix in -nx..=nx {
                let fx = ix as f32 * vox;
                let fy = iy as f32 * vox;
                let fz = iz as f32 * vox;
                let flare = 1.0 + ((fy + h * 0.05) / h).clamp(0.0, 1.0) * 0.22;
                let rx_l = r * 0.84 * flare;
                let rz_l = r * 0.84 * flare;
                let cy = h * 0.22;
                let e = (fx / rx_l).powi(2) + ((fy - cy) / (h * 0.42)).powi(2) + (fz / rz_l).powi(2);
                if e <= 1.0 && fy >= -h * 0.04 {
                    // Don't fill right inside the lower face cavity
                    if fz > r * 0.34 && fy < h * 0.05 && fx.abs() < r * 0.46 { continue; }
                    let t = ((fy + h * 0.04) / (h * 0.64)).clamp(0.0, 1.0);
                    let rgb = lerp3(c_root, c2, t * 0.9);
                    put(&mut cells, Vec3::new(fx, fy, fz), rgb, true);
                }
            }
        }
    }

    // Helper to voxelize a crisp tapered spiky voxel tuft
    let mut emit_spike = |origin: Vec3, dir: Vec3, len: f32, base_rad: f32, tip_bright: f32| {
        let d = dir.norm();
        let steps = ((len / (vox * 0.48)).ceil() as usize).clamp(5, 36);
        let up_ref = if d.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = d.cross(up_ref).norm();
        let perp = side.cross(d).norm();
        for si in 0..=steps {
            let t = si as f32 / steps as f32;
            let rad = base_rad * (1.0 - t.powf(0.88)).max(0.0);
            let center = origin + d * (t * len);
            let rn = (rad / vox).ceil() as i32;
            let rgb = if t < 0.35 {
                lerp3(c_root, c2, t / 0.35)
            } else {
                lerp3(c2, c1, ((t - 0.35) / 0.65 * tip_bright).clamp(0.0, 1.0))
            };
            for du in -rn..=rn {
                for dv in -rn..=rn {
                    let df = ((du * du + dv * dv) as f32).sqrt() * vox;
                    if df <= rad + vox * 0.30 {
                        let p = center + side * (du as f32 * vox) + perp * (dv as f32 * vox);
                        put(&mut cells, p, rgb, true);
                    }
                }
            }
        }
    };

    // 3. Radiating spiky voxel tufts covering wide rounded dome (full outer halo silhouette!)
    let golden = PI * (3.0 - 5.0f32.sqrt());
    for i in 0..spikes {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223) + 19);
        let u = (i as f32 + 0.5) / spikes as f32;
        let elev = lerp_f32(-0.14, 1.38, u.powf(0.76)) + (hash_u32(s + 1) - 0.5) * 0.14;
        let az = i as f32 * golden + (hash_u32(s + 2) - 0.5) * 0.22;
        let dir = Vec3::new(elev.cos() * az.cos(), elev.sin(), elev.cos() * az.sin()).norm();

        // Seamless front transition: angle front-lower crown spikes forward-outward into bangs (ZERO horizontal belt seam!)
        let is_front_brow = dir.z > 0.38 && dir.y < 0.28;
        let origin = Vec3::new(
            dir.x * r * 0.66,
            h * 0.20 + dir.y * h * 0.32,
            dir.z * r * 0.66,
        );
        let spike_dir = if is_front_brow {
            let brow_t = ((0.28 - dir.y) / 0.42).clamp(0.0, 1.0);
            Vec3::new(dir.x * 1.05, lerp_f32(0.22, -0.42, brow_t), dir.z * 1.05).norm()
        } else {
            Vec3::new(dir.x * 1.15, (dir.y + 0.24).max(-0.08), dir.z * 1.10).norm()
        };
        let len = if is_front_brow {
            r * (0.34 + hash_u32(s + 4) * 0.22)
        } else {
            r * (0.44 + hash_u32(s + 4) * 0.38) * (0.92 + 0.16 * dir.y.max(0.0))
        };
        let base_rad = r * (0.135 + hash_u32(s + 5) * 0.085);
        emit_spike(origin, spike_dir, len, base_rad, 0.88 + hash_u32(s + 6) * 0.22);
    }

    // 4. Layered Chunky Pink Voxel Forehead Bangs nested seamlessly inside the front crown spikes!
    let bang_count = 15usize;
    for bi in 0..bang_count {
        let s = seed.wrapping_mul(2654435761).wrapping_add(bi as u32 * 97531 + 7);
        let frac = (bi as f32 / (bang_count - 1) as f32) * 2.0 - 1.0;
        let ang = frac * 1.10;
        let bx = ang.sin() * r * 0.56;
        let bz = ang.cos() * r * 0.58;
        let by = h * (0.20 + (1.0 - frac.abs()) * 0.08);
        let droop = -0.52 - (1.0 - frac.abs()) * 0.22 + (hash_u32(s + 1) - 0.5) * 0.14;
        let bdir = Vec3::new(ang.sin() * 0.52 + (hash_u32(s + 2) - 0.5) * 0.12, droop, ang.cos() * 0.82).norm();
        let blen = r * (0.36 + hash_u32(s + 3) * 0.16) * (0.88 + 0.18 * frac.abs());
        let brad = r * (0.145 + hash_u32(s + 4) * 0.045);
        emit_spike(Vec3::new(bx, by, bz), bdir, blen, brad, 0.96);
    }

    build_voxel_mesh_from_cells(
        &cells,
        VoxelMergeOpts {
            cell_size: vox,
            ao_strength: ao,
            jitter,
            seed,
            solid_fill: false,
            greedy: bevel <= 1e-4,
            bevel,
            max_cells: 110_000,
        },
        None,
    )
}

/// Multi-story traditional Japanese voxel shrine/pagoda with dark curved roofs & fine shoji lattice windows.
/// DSL: `vox_pagoda <id> floors=3 w=14 d=7 h=10 vox=0.26 wall=#1b1720 roof=#141a28 wood=#241816 glow=#d67d2e glow_i=1.35`
pub fn make_vox_pagoda(params: &[String]) -> Mesh {
    let floors = param_f(params, &["floors", "tiers", "stories"], 3.0).round().clamp(1.0, 5.0) as i32;
    let width = param_f(params, &["w", "width"], 13.0).clamp(4.0, 40.0);
    let depth = param_f(params, &["d", "depth"], 7.0).clamp(3.0, 30.0);
    let height = param_f(params, &["h", "height"], 9.5).clamp(3.0, 36.0);
    let vox = param_f(params, &["vox", "cell"], 0.26).clamp(0.08, 1.0);
    let seed = param_f(params, &["seed"], 13.0).round() as u32;
    let glow_power = param_f(params, &["glow_i", "ei", "em"], 1.25).clamp(0.2, 6.0);

    let c_wall = hex_to_rgb_f32(param_s(params, &["wall", "c1"]).unwrap_or("#1b1720"));
    let c_roof = hex_to_rgb_f32(param_s(params, &["roof", "c2"]).unwrap_or("#141b2a"));
    let c_wood = hex_to_rgb_f32(param_s(params, &["wood", "c3"]).unwrap_or("#221716"));
    let c_glow = hex_to_rgb_f32(param_s(params, &["glow", "win", "c4"]).unwrap_or("#d47c2e"));

    let mut cells: HashMap<(i32, i32, i32), (VoxelCell, f32)> = HashMap::new();
    let mut set_cell = |ix: i32, iy: i32, iz: i32, rgb: [f32; 3], em_boost: f32| {
        cells.insert(
            (ix, iy, iz),
            (
                VoxelCell { rgb, rough: if em_boost > 0.01 { 0.35 } else { 0.84 }, metal: 0.06, is_emissive: em_boost > 0.01 },
                em_boost,
            ),
        );
    };

    let base_hw = ((width * 0.5) / vox).round().max(6.0) as i32;
    let base_hd = ((depth * 0.5) / vox).round().max(4.0) as i32;
    let floor_h = ((height / floors as f32) / vox).round().max(7.0) as i32;

    for fl in 0..floors {
        let shrink = (fl * 2).min(base_hw / 3);
        let hw = (base_hw - shrink).max(5);
        let hd = (base_hd - (fl * 1).min(base_hd / 3)).max(4);
        let y0 = fl * floor_h;
        let wall_h = (floor_h - 2).max(5);

        // 1. Dark timber veranda / balcony rim & pillars
        for ix in -(hw + 1)..=(hw + 1) {
            for iz in -(hd + 1)..=(hd + 1) {
                if ix.abs() == hw + 1 || iz.abs() == hd + 1 || fl == 0 {
                    set_cell(ix, y0, iz, c_wood, 0.0);
                }
            }
        }

        // 2. Perimeter walls: dark weathered timber & stone with fine shoji lattice grids!
        for iy in (y0 + 1)..=(y0 + wall_h) {
            let ly = iy - y0;
            for ix in -hw..=hw {
                for iz in -hd..=hd {
                    let on_x = ix.abs() == hw;
                    let on_z = iz.abs() == hd;
                    if !on_x && !on_z { continue; }

                    let is_corner = on_x && on_z;
                    let is_beam_y = ly == 1 || ly == 2 || ly == wall_h;
                    let span_coord = if on_z { ix } else { iz };
                    let is_pillar = (span_coord.abs() % 6) == 0 || (span_coord.abs() % 6) == 1;

                    if is_corner || is_beam_y || is_pillar {
                        set_cell(ix, iy, iz, c_wood, 0.0);
                    } else if ly >= 3 && ly <= wall_h - 1 {
                        let bay_id = ((span_coord + 120) / 6) as u32;
                        let h_bay = hash_u32(seed.wrapping_mul(73) ^ (fl as u32 * 31) ^ (bay_id * 97) ^ if on_z { 17 } else { 53 });
                        let local_x = (span_coord + 120) % 6;
                        // Fine dark wood shoji lattice mullions (vertical & horizontal crossbars!)
                        let is_mullion = local_x == 3 || (ly % 2 == 0);
                        if is_mullion {
                            set_cell(ix, iy, iz, c_wood, 0.0);
                        } else if h_bay > 0.36 {
                            // Warm cream-amber multi-pane shoji lantern glow (varied brightness, zero neon orange!)
                            let h_pane = hash_u32(seed ^ (ix as u32 * 19) ^ (iy as u32 * 43) ^ (iz as u32 * 11));
                            let warmth = 0.32 + 0.68 * h_pane;
                            let pane_rgb = [
                                (c_glow[0] * (0.78 + 0.22 * h_pane)).min(1.0),
                                (c_glow[1] * (0.72 + 0.28 * h_pane)).min(0.95),
                                (c_glow[2] * (0.62 + 0.36 * h_pane)).min(0.84),
                            ];
                            let em_k = glow_power * warmth * if fl == 0 { 0.88 } else { 1.0 };
                            set_cell(ix, iy, iz, pane_rgb, em_k);
                        } else {
                            set_cell(ix, iy, iz, c_wall, 0.0);
                        }
                    } else {
                        set_cell(ix, iy, iz, c_wall, 0.0);
                    }
                }
            }
        }

        // 3. Broad sweeping dark-slate tiled pagoda roofs with dramatic upturned eaves catching moonlight!
        let roof_y0 = y0 + wall_h + 1;
        let roof_steps = if fl == floors - 1 { 5 } else { 3 };
        let overhang = 5i32;
        for rs in 0..roof_steps {
            let rw = hw + overhang - rs * 2;
            let rd = hd + overhang - rs;
            if rw < 2 || rd < 1 { break; }
            for ix in -rw..=rw {
                for iz in -rd..=rd {
                    let edge_x = ix.abs() >= rw - 1;
                    let edge_z = iz.abs() >= rd - 1;
                    let is_top_cap = rs == roof_steps - 1;
                    if !edge_x && !edge_z && !is_top_cap { continue; }
                    let corner_lift = if rs == 0 && ix.abs() >= rw - 2 && iz.abs() >= rd - 2 {
                        if ix.abs() == rw && iz.abs() == rd { 2 } else { 1 }
                    } else {
                        0
                    };
                    let ry = roof_y0 + rs + corner_lift;
                    let tile_shade = if (ix + iz) & 1 == 0 { 1.14 } else { 0.86 };
                    let r_rgb = [
                        (c_roof[0] * tile_shade).min(1.0),
                        (c_roof[1] * tile_shade).min(1.0),
                        (c_roof[2] * tile_shade * 1.16).min(1.0),
                    ];
                    set_cell(ix, ry, iz, r_rgb, 0.0);
                }
            }
        }
        if fl == floors - 1 {
            let ridge_y = roof_y0 + roof_steps;
            let ridge_w = (hw - 2).max(3);
            for ix in -ridge_w..=ridge_w {
                let lift = if ix.abs() >= ridge_w - 1 { 1 } else { 0 };
                set_cell(ix, ridge_y + lift, 0, c_roof, 0.0);
            }
        }
    }

    let mut base_cells: HashMap<(i32, i32, i32), VoxelCell> = HashMap::with_capacity(cells.len());
    for (&k, &(vc, _)) in &cells {
        base_cells.insert(k, vc);
    }

    let mut mesh = build_voxel_mesh_from_cells(
        &base_cells,
        VoxelMergeOpts {
            cell_size: vox,
            ao_strength: 0.64,
            jitter: 0.10,
            seed,
            solid_fill: false,
            greedy: false,
            bevel: 0.0,
            max_cells: 120_000,
        },
        None,
    );

    let mut em_lookup: HashMap<(i32, i32, i32), f32> = HashMap::new();
    for (&k, &(_, em_b)) in &cells {
        if em_b > 0.01 {
            em_lookup.insert(k, em_b);
        }
    }
    let inv_v = 1.0 / vox;
    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i];
        let n = mesh.normals[i];
        let cx = ((p[0] - n[0] * vox * 0.25) * inv_v).round() as i32;
        let cy = ((p[1] - n[1] * vox * 0.25) * inv_v).round() as i32;
        let cz = ((p[2] - n[2] * vox * 0.25) * inv_v).round() as i32;
        if let Some(&em_b) = em_lookup.get(&(cx, cy, cz)) {
            mesh.colors[i][3] = 1.0 + em_b;
        }
    }
    mesh
}
