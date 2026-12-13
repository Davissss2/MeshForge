// Reusable AAA Voxel Hero & Architecture Generators (Clean-Room MIT, 0 external deps)
//   - `anime_head`: Sharp angular sculpted anime head (crisp jawline, pointed chin, flat front face + ortho UVs)
//   - `vox_hair`: Tall flame-swept spiky voxel hair crown with UNIFORM dusty-rose shading (ZERO polka-dot tips!),
//                 deep plum crevice AO, narrow temples exposing black undercut, and jagged overhanging bangs
//   - `vox_pagoda`: Authentic varied Japanese voxel shrine/pagoda (ZERO uniform checkerboard! Varied room bays,
//                   recessed wooden shoji lattice muntins, dark rooms, weathered stone & sweeping upturned eaves)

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

/// Sharp angular sculpted anime head (crisp jawline, pointed chin, flat-front plane, ORTHOGRAPHIC front UVs).
/// DSL: `anime_head <id> [r=0.35 h=0.45 jaw=0.52 seg=36 rings=24]`
pub fn make_anime_head(params: &[String]) -> Mesh {
    let rx = param_f(params, &["r", "rx", "rad", "w", "size"], 0.35).clamp(0.04, 10.0);
    let ry = param_f(params, &["h", "ry"], rx * 1.26).clamp(0.04, 12.0);
    let rz = param_f(params, &["d", "rz"], rx * 1.02).clamp(0.04, 10.0);
    let jaw_taper = param_f(params, &["jaw", "chin"], 0.50).clamp(0.35, 0.90);
    let seg = param_f(params, &["seg", "segs"], 36.0).round().clamp(16.0, 48.0) as usize;
    let rings = param_f(params, &["rings"], 24.0).round().clamp(12.0, 32.0) as usize;

    let mut m = Mesh::new();
    for ri in 0..=rings {
        let vf = ri as f32 / rings as f32;
        let phi = (vf - 0.5) * PI;
        let y_unit = phi.sin();
        let ring_r = phi.cos().max(0.001);

        // Sharp angular JJK anime jaw: strong cheekbone line tapering cleanly down to a crisp pointed chin!
        let lower_t = ((-y_unit - 0.05).clamp(0.0, 0.95) / 0.95).powf(1.22);
        let x_taper = lerp_f32(1.0, jaw_taper, lower_t);
        let z_taper = lerp_f32(1.0, 0.86, lower_t);

        for si in 0..=seg {
            let uf = si as f32 / seg as f32;
            let theta = (uf - 0.5) * TAU;
            let sin_t = theta.sin();
            let cos_t = theta.cos();

            // Faceted superellipse cross-section: flat front face plane + crisp angled jaw planes (NOT egg/balloon!)
            let sx_s = sin_t.signum() * sin_t.abs().powf(0.78);
            let cz_s = cos_t.signum() * cos_t.abs().powf(0.76);

            let x = sx_s * ring_r * rx * x_taper;
            let mut y = y_unit * ry;
            let mut z = cz_s * ring_r * rz * z_taper;

            let front = cos_t.max(0.0);
            if front > 0.05 {
                // Sculpted flat front mask plane so eyes never bow outward
                let face_mask = front.powi(2) * (1.0 - y_unit.abs()).powf(0.55);
                z = lerp_f32(z, rz * 0.88 * z_taper, face_mask * 0.45);
                // Crisp pointed anime chin jutting cleanly forward & down
                if y_unit < -0.45 {
                    let ct = ((-y_unit - 0.45) / 0.55).clamp(0.0, 1.0);
                    z += ct * front.powi(2) * rz * 0.14;
                    y -= ct * front * ry * 0.06;
                }
                // Delicate nose ridge
                let nose_x = (-(sin_t / 0.11).powi(2)).exp();
                let nose_y = (-((y_unit + 0.12) / 0.14).powi(2)).exp();
                z += nose_x * nose_y * front.powi(2) * rz * 0.055;
            }

            let u_face = if cos_t > -0.15 {
                (0.5 + x / (rx * 1.84)).clamp(0.03, 0.97)
            } else if x < 0.0 {
                0.03
            } else {
                0.97
            };
            let v_face = (0.50 + y / (ry * 1.94)).clamp(0.03, 0.97);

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

/// Tall bold chunky spiky voxel hair crown calibrated directly to `anime_head` center (`y=0`).
/// Features ~26 distinct wide pyramidal voxel spikes with deep plum crevice valleys, crisp cubic
/// silhouettes, tight nape undercut (zero ear horns), and forehead bangs stopping cleanly at brows!
pub fn make_vox_hair(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 0.56).clamp(0.18, 4.0);
    let h = param_f(params, &["h", "height"], r * 1.16).clamp(0.18, 5.0);
    let vox = param_f(params, &["vox", "cell"], (r * 0.050).clamp(0.022, 0.08)).clamp(0.018, 0.15);
    let spikes = param_f(params, &["spikes", "count", "n"], 26.0).round().clamp(14.0, 64.0) as u32;
    let bevel = param_f(params, &["bevel", "bev"], 0.0).clamp(0.0, 0.16);
    let ao = param_f(params, &["ao"], 0.84).clamp(0.0, 0.90);
    let jitter = param_f(params, &["jitter", "jit"], 0.06).clamp(0.0, 0.25);
    let seed = param_f(params, &["seed"], 7.0).round() as u32;

    // Dusty-rose body + deep plum-maroon crevice roots (let real moonlight sculpt silver-pink rim!)
    let c_body = hex_to_rgb_f32(param_s(params, &["c1", "top", "color"]).unwrap_or("#b86876"));
    let c_root = hex_to_rgb_f32(param_s(params, &["c2", "base", "shadow"]).unwrap_or("#4a1d2c"));
    let c_under = hex_to_rgb_f32(param_s(params, &["undercut", "c3", "dark"]).unwrap_or("#120d16"));

    let mut cells: HashMap<(i32, i32, i32), VoxelCell> = HashMap::new();
    let put = |cells: &mut HashMap<(i32, i32, i32), VoxelCell>, p: Vec3, rgb: [f32; 3], overwrite: bool| {
        let key = ((p.x / vox).round() as i32, (p.y / vox).round() as i32, (p.z / vox).round() as i32);
        let cell = VoxelCell { rgb, rough: 0.64, metal: 0.04, is_emissive: false };
        if overwrite {
            cells.insert(key, cell);
        } else {
            cells.entry(key).or_insert(cell);
        }
    };

    // 1. Tight dark undercut strictly along nape & behind ears (ZERO floating spikes near ear/face!)
    let nx = (r * 1.15 / vox).ceil() as i32;
    let ny = (h * 1.15 / vox).ceil() as i32;
    for iz in -nx..=nx {
        for iy in (-ny / 2)..=(ny / 2) {
            for ix in -nx..=nx {
                let fx = ix as f32 * vox;
                let fy = iy as f32 * vox;
                let fz = iz as f32 * vox;
                let e = (fx / (r * 0.66)).powi(2) + ((fy - h * 0.02) / (h * 0.50)).powi(2) + (fz / (r * 0.66)).powi(2);
                if e >= 0.68 && e <= 1.02 && fy > -h * 0.30 && fy < h * 0.28 {
                    // Strictly behind face plane & above jaw so it hugs temples/nape cleanly
                    if fz < r * 0.06 {
                        put(&mut cells, Vec3::new(fx, fy, fz), c_under, false);
                    }
                }
            }
        }
    }

    // 2. Solid arched upper-skull pink hair cap (CURVED hairline — ZERO flat horizontal box shelf!)
    for iz in -nx..=nx {
        for iy in 0..=ny {
            for ix in -nx..=nx {
                let fx = ix as f32 * vox;
                let fy = iy as f32 * vox;
                let fz = iz as f32 * vox;
                let cy = h * 0.44;
                let h_u = ((fy - h * 0.18) / (h * 0.68)).clamp(0.0, 1.0);
                let flare = 0.88 + h_u * 0.22;
                let rx_l = r * 0.82 * flare;
                let rz_l = r * 0.84 * flare;
                let e = (fx / rx_l).powi(2) + ((fy - cy) / (h * 0.40)).powi(2) + (fz / rz_l).powi(2);
                if e <= 1.0 && fy >= h * 0.10 {
                    // Arched forehead hairline cutout (higher in center, curves softly down at temples!)
                    let arch = (1.0 - (fx / (r * 0.66)).powi(2)).clamp(0.0, 1.0);
                    let cut_y = h * (0.20 + 0.14 * arch);
                    if fz > r * 0.08 && fy < cut_y && fx.abs() < r * 0.64 { continue; }
                    let rgb = lerp3(c_root, c_body, 0.22 + h_u * 0.68);
                    put(&mut cells, Vec3::new(fx, fy, fz), rgb, true);
                }
            }
        }
    }

    // Crisp FAT-BASED chunky stepped PYRAMIDAL voxel hair clump + STRONG cool silver-white moonlight rim on crown silhouette!
    let c_moon_rim = [0.94f32, 0.88, 0.98];
    let mut emit_spike = |origin: Vec3, dir: Vec3, len: f32, base_rad: f32| {
        let d = dir.norm();
        let steps = ((len / (vox * 0.48)).ceil() as usize).clamp(6, 32);
        let up_ref = if d.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = d.cross(up_ref).norm();
        let perp = side.cross(d).norm();
        // Crisp cool silver-white moonlight catching top-right, top-center & top-left outer crown tips!
        let rim_k = (d.x.abs() * 0.52 + d.x.max(0.0) * 0.38 + d.y.max(0.0) * 0.78 - d.z.max(0.0) * 0.40).clamp(0.0, 1.0);
        for si in 0..=steps {
            let t = si as f32 / steps as f32;
            let rad = base_rad * (1.0 - t.powf(1.18)).max(0.0);
            let center = origin + d * (t * len);
            let rn = (rad / vox).ceil() as i32;
            let mut rgb = lerp3(c_root, c_body, (0.08 + t * 0.90).clamp(0.0, 1.0));
            if t > 0.52 && rim_k > 0.34 {
                let rk = ((t - 0.52) / 0.48).powf(0.85) * ((rim_k - 0.34) / 0.66);
                rgb = lerp3(rgb, c_moon_rim, (rk * 0.92).clamp(0.0, 0.92));
            }
            for du in -rn..=rn {
                for dv in -rn..=rn {
                    let df = (du.abs().max(dv.abs()) as f32 * 0.62 + ((du * du + dv * dv) as f32).sqrt() * 0.38) * vox;
                    if df <= rad + vox * 0.18 {
                        let p = center + side * (du as f32 * vox) + perp * (dv as f32 * vox);
                        put(&mut cells, p, rgb, true);
                    }
                }
            }
        }
    };

    // 3. Bold sculpted crown starburst: ~28 FAT wide-based pyramidal voxel clumps (2:1 proportion, deep plum valleys!)
    let golden = PI * (3.0 - 5.0f32.sqrt());
    for i in 0..spikes {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223) + 19);
        let u = (i as f32 + 0.5) / spikes as f32;
        let elev = lerp_f32(0.12, 1.38, u.powf(0.84)) + (hash_u32(s + 1) - 0.5) * 0.10;
        let az = i as f32 * golden + (hash_u32(s + 2) - 0.5) * 0.14;
        let dir = Vec3::new(elev.cos() * az.cos(), elev.sin(), elev.cos() * az.sin()).norm();

        let spike_dir = Vec3::new(dir.x * 1.08, (dir.y + 0.38).max(0.20), dir.z * 0.96).norm();
        let origin = Vec3::new(
            dir.x * r * 0.54,
            h * 0.42 + dir.y * h * 0.24,
            dir.z * r * 0.54,
        );
        // Chunky 2:1 pyramid ratio: fat base (`0.25..0.32*r`) + compact bold height (`0.42..0.64*r`)!
        let len = r * (0.42 + hash_u32(s + 4) * 0.24) * (0.94 + 0.14 * dir.y.max(0.0));
        let base_rad = r * (0.24 + hash_u32(s + 5) * 0.08);
        emit_spike(origin, spike_dir, len, base_rad);
    }

    // 4. Sculpted side-crown volume spikes framing right & left temples cleanly (zero bald dome, zero ear icicle!)
    let temple_specs: [(f32, f32, f32, f32); 6] = [
        (-0.92, 0.30, 0.42, 0.22),
        (-0.78, 0.50, 0.46, 0.23),
        (0.76, 0.30, 0.44, 0.23),
        (0.92, 0.44, 0.48, 0.24),
        (1.04, 0.24, 0.42, 0.21),
        (0.54, 0.62, 0.46, 0.23),
    ];
    for &(tx, ty, lk, rk) in &temple_specs {
        let origin = Vec3::new(tx * r * 0.60, h * (0.30 + ty * 0.22), r * 0.24);
        let dir = Vec3::new(tx * 0.85, 0.36 + ty * 0.28, 0.32).norm();
        emit_spike(origin, dir, r * lk, r * rk);
    }

    // Break any flat brow slab with 3 sculpted forward-swept frontal spiky tufts right above the bang line!
    let brow_tufts: [(f32, f32, f32, f32); 3] = [
        (-0.42, 0.42, 0.36, 0.17),
        (-0.08, 0.46, 0.38, 0.18),
        (0.32, 0.44, 0.36, 0.17),
    ];
    for &(bx, by, lk, rk) in &brow_tufts {
        let origin = Vec3::new(bx * r * 0.72, h * by, r * 0.52);
        let dir = Vec3::new(bx * 0.45, 0.32, 0.84).norm();
        emit_spike(origin, dir, r * lk, r * rk);
    }

    // 5. Seven individual tapered jagged forehead bangs draping DOWN from arched hairline JUST to upper eyebrow line!
    // Breaks the straight horizontal hairline shelf 100% while leaving 100% of eyes & brows crisp & unobstructed!
    let bang_specs: [(f32, f32, f32); 7] = [
        (-0.72, 0.34, 0.14),
        (-0.46, 0.40, 0.16),
        (-0.20, 0.35, 0.14),
        (0.04, 0.42, 0.16),
        (0.28, 0.36, 0.15),
        (0.52, 0.41, 0.16),
        (0.76, 0.36, 0.14),
    ];
    for (bi, &(frac, len_k, rad_k)) in bang_specs.iter().enumerate() {
        let ang = frac * 0.90;
        let bx = ang.sin() * r * 0.58;
        let bz = ang.cos() * r * 0.60;
        let by = h * (0.37 + (bi % 2) as f32 * 0.03);
        let bdir = Vec3::new(ang.sin() * 0.20, -0.84 - (bi % 2) as f32 * 0.06, ang.cos() * 0.54).norm();
        emit_spike(Vec3::new(bx, by, bz), bdir, r * len_k, r * rad_k);
    }

    build_voxel_mesh_from_cells(
        &cells,
        VoxelMergeOpts {
            cell_size: vox,
            ao_strength: ao,
            jitter,
            seed,
            solid_fill: false,
            greedy: false,
            bevel,
            max_cells: 120_000,
        },
        None,
    )
}

/// Authentic varied multi-story Japanese voxel shrine/pagoda (ZERO uniform apartment checkerboard!).
/// Varied room bays, recessed wooden shoji muntins, dark shadowed rooms, mossy weathered stone & sweeping upturned eaves.
pub fn make_vox_pagoda(params: &[String]) -> Mesh {
    let floors = param_f(params, &["floors", "tiers", "stories"], 3.0).round().clamp(1.0, 5.0) as i32;
    let width = param_f(params, &["w", "width"], 15.0).clamp(4.0, 40.0);
    let depth = param_f(params, &["d", "depth"], 7.0).clamp(3.0, 30.0);
    let height = param_f(params, &["h", "height"], 8.5).clamp(3.0, 36.0);
    let vox = param_f(params, &["vox", "cell"], 0.22).clamp(0.08, 1.0);
    let seed = param_f(params, &["seed"], 13.0).round() as u32;
    let glow_power = param_f(params, &["glow_i", "ei", "em"], 1.10).clamp(0.2, 6.0);

    let c_wall = hex_to_rgb_f32(param_s(params, &["wall", "c1"]).unwrap_or("#2e303a"));
    let c_stone = hex_to_rgb_f32("#3c3b42");
    let c_moss = hex_to_rgb_f32("#262f2a");
    let c_roof = hex_to_rgb_f32(param_s(params, &["roof", "c2"]).unwrap_or("#28344a"));
    let c_wood = hex_to_rgb_f32(param_s(params, &["wood", "c3"]).unwrap_or("#221b18"));
    let c_glow = hex_to_rgb_f32(param_s(params, &["glow", "win", "c4"]).unwrap_or("#f2c47c"));

    let mut cells: HashMap<(i32, i32, i32), (VoxelCell, f32)> = HashMap::new();
    let mut set_cell = |ix: i32, iy: i32, iz: i32, rgb: [f32; 3], em_boost: f32| {
        cells.insert(
            (ix, iy, iz),
            (
                VoxelCell { rgb, rough: if em_boost > 0.01 { 0.35 } else { 0.82 }, metal: 0.06, is_emissive: em_boost > 0.01 },
                em_boost,
            ),
        );
    };

    let base_hw = ((width * 0.5) / vox).round().max(8.0) as i32;
    let base_hd = ((depth * 0.5) / vox).round().max(5.0) as i32;
    let floor_h = ((height / floors as f32) / vox).round().max(10.0) as i32;

    for fl in 0..floors {
        let shrink = (fl * 3).min(base_hw / 3);
        let hw = (base_hw - shrink).max(6);
        let hd = (base_hd - (fl * 1).min(base_hd / 3)).max(4);
        let y0 = fl * floor_h;
        let wall_h = (floor_h - 3).max(7);

        // 1. Recessed timber balcony & projecting veranda railing!
        for ix in -(hw + 2)..=(hw + 2) {
            for iz in -(hd + 2)..=(hd + 2) {
                let rim = ix.abs() >= hw + 1 || iz.abs() >= hd + 1;
                if rim || fl == 0 {
                    set_cell(ix, y0, iz, c_wood, 0.0);
                    if fl > 0 && (ix.abs() == hw + 2 || iz.abs() == hd + 2) && ((ix + iz).abs() % 3 != 0) {
                        set_cell(ix, y0 + 1, iz, c_wood, 0.0);
                    }
                }
            }
        }

        // 2. Varied traditional facade: asymmetric room widths, recessed shoji lattices, dark unlit rooms & mossy stone!
        for iy in (y0 + 1)..=(y0 + wall_h) {
            let ly = iy - y0;
            for ix in -hw..=hw {
                for iz in -hd..=hd {
                    let on_x = ix.abs() == hw;
                    let on_z = iz.abs() == hd;
                    if !on_x && !on_z { continue; }

                    let is_corner = on_x && on_z;
                    let is_beam_y = ly == 1 || ly == wall_h;
                    let span_coord = if on_z { ix } else { iz };
                    let bay_w = if fl == 0 { 8 } else if fl == 1 { 7 } else { 6 };
                    let shifted = span_coord + 210 + fl * 3;
                    let bay_id = (shifted / bay_w) as u32;
                    let lx = shifted % bay_w;
                    let is_pillar = lx == 0;

                    if is_corner || is_beam_y || is_pillar {
                        set_cell(ix, iy, iz, c_wood, 0.0);
                        // Projecting exterior timber columns & bracket struts for deep 3D architectural relief!
                        if (is_corner || is_pillar) && (ly >= wall_h - 2 || fl == 0) {
                            let bx = if on_x { ix + ix.signum() } else { ix };
                            let bz = if on_z { iz + iz.signum() } else { iz };
                            set_cell(bx, iy, bz, c_wood, 0.0);
                        }
                    } else {
                        let h_bay = hash_u32(seed.wrapping_mul(73) ^ (fl as u32 * 41) ^ (bay_id * 113) ^ if on_z { 19 } else { 59 });
                        let win_bot = if fl == 0 { 2 } else { 2 };
                        let win_top = wall_h - 1;
                        let in_win = ly >= win_bot && ly <= win_top && lx >= 1 && lx <= bay_w - 1;
                        let lit_thresh = if fl == 0 { 0.18 } else if fl == 1 { 0.24 } else { 0.28 };

                        if in_win && h_bay > lit_thresh {
                            // Crisp traditional wooden shoji muntin cross (flush glowing panes -> visible at oblique angles!)
                            let is_bar = (lx == bay_w / 2) || (ly == (win_bot + win_top) / 2);
                            if is_bar {
                                set_cell(ix, iy, iz, c_wood, 0.0);
                            } else {
                                let h_pane = hash_u32(seed ^ (ix as u32 * 23) ^ (iy as u32 * 47) ^ (iz as u32 * 13));
                                let warmth = (0.45 + 0.65 * h_bay) * (0.58 + 0.52 * h_pane);
                                let pane_rgb = [
                                    (c_glow[0] * (0.82 + 0.22 * h_pane)).min(1.0),
                                    (c_glow[1] * (0.68 + 0.28 * h_pane)).min(0.95),
                                    (c_glow[2] * (0.46 + 0.34 * h_pane)).min(0.80),
                                ];
                                set_cell(ix, iy, iz, pane_rgb, glow_power * warmth);
                            }
                        } else {
                            // Weathered mossy dark stone & aged timber blocks with subtle relief depth
                            let hn = hash_u32((ix as u32 * 37) ^ (iy as u32 * 89) ^ (iz as u32 * 17) ^ seed);
                            let base_c = if hn > 0.70 { c_stone } else if hn < 0.26 { c_moss } else { c_wall };
                            let v_k = 0.65 + 0.45 * hn;
                            set_cell(ix, iy, iz, [base_c[0] * v_k, base_c[1] * v_k, base_c[2] * v_k], 0.0);
                        }
                    }
                }
            }
        }

        // 3. Dramatic sweeping upturned Japanese tiled pagoda eaves (visible curved corners & dark rafters!)
        let roof_y0 = y0 + wall_h + 1;
        let roof_steps = if fl == floors - 1 { 6 } else { 4 };
        let overhang = 6i32;
        for rs in 0..roof_steps {
            let rw = hw + overhang - rs * 2;
            let rd = hd + overhang - rs;
            if rw < 3 || rd < 2 { break; }
            for ix in -rw..=rw {
                for iz in -rd..=rd {
                    let edge_x = ix.abs() >= rw - 1;
                    let edge_z = iz.abs() >= rd - 1;
                    let is_top_cap = rs == roof_steps - 1;
                    if !edge_x && !edge_z && !is_top_cap { continue; }
                    // Sweeping gracefully upturned pagoda corners across outer 6 voxels!
                    let dx_e = (ix.abs() - (rw - 6)).max(0) as f32 / 6.0;
                    let dz_e = (iz.abs() - (rd - 5)).max(0) as f32 / 5.0;
                    let curve = (dx_e * dx_e * 0.65 + dz_e * dz_e * 0.55 + dx_e * dz_e * 1.1).clamp(0.0, 2.0);
                    let corner_lift = if rs <= 2 { (curve * 2.2).round() as i32 } else { 0 };
                    let ry = roof_y0 + rs + corner_lift;
                    let rib = if (ix & 1) == 0 { 1.24 } else { 0.76 };
                    let r_rgb = [
                        (c_roof[0] * rib).min(1.0),
                        (c_roof[1] * rib).min(1.0),
                        (c_roof[2] * rib * 1.16).min(1.0),
                    ];
                    set_cell(ix, ry, iz, r_rgb, 0.0);
                    // Underside timber rafter lip along bottom eaves
                    if rs == 0 && (edge_x || edge_z) {
                        set_cell(ix, ry - 1, iz, c_wood, 0.0);
                    }
                }
            }
        }
        if fl == floors - 1 {
            let ridge_y = roof_y0 + roof_steps;
            let ridge_w = (hw - 1).max(4);
            for ix in -ridge_w..=ridge_w {
                let d_end = (ix.abs() - (ridge_w - 3)).max(0);
                // Smooth 1-voxel stepped corner finial (ZERO floating detached sky voxels!)
                let lift = d_end.min(2);
                for ly in 0..=lift {
                    set_cell(ix, ridge_y + ly, 0, [c_roof[0] * 1.26, c_roof[1] * 1.30, c_roof[2] * 1.42], 0.0);
                }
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
            ao_strength: 0.66,
            jitter: 0.12,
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
