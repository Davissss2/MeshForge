// AAA Voxel-Art 3D VFX Primitives (Clean-Room MIT, 0 external deps)
// Single-command procedural volumetric voxel energy meshes with internal face culling & per-voxel HDR vertex colors:
//   - `vfx_vox_orb`: Concentric fractured voxel energy sphere (incandescent white core + porous neon shell + orbiting motes/frames)
//   - `vfx_vox_spiral`: 3D swirling volumetric voxel energy ribbon along helix with hot core spine, wispy trailing voxels & floating frames
//   - `vfx_vox_plume`: Turbulent erupting 3D voxel energy/fire plume with radial+vertical heat ramp
//   - `vfx_vox_debris`: Floating jagged multi-voxel rock slabs tilted around hero with subtle fracture glow

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Mat4, Vec3};
use crate::textures::hex_to_rgb_f32;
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
fn hash3(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ (z as u32).wrapping_mul(2_147_483_647)
        ^ seed.wrapping_mul(1_442_695_041);
    hash_u32(h)
}

#[inline]
fn srgb_lin(c: [f32; 3]) -> [f32; 3] {
    [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2)]
}

#[inline]
fn hex_lin(hex: &str) -> [f32; 3] {
    srgb_lin(hex_to_rgb_f32(hex))
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp_f32(a[0], b[0], t), lerp_f32(a[1], b[1], t), lerp_f32(a[2], b[2], t)]
}

/// Emit a single crisp axis-aligned voxel cube at `center` with half-size `h` and RGBA color (alpha = emissive weight).
fn push_cube(m: &mut Mesh, center: Vec3, half: [f32; 3], col: [f32; 4]) {
    let (cx, cy, cz) = (center.x, center.y, center.z);
    let (hx, hy, hz) = (half[0], half[1], half[2]);
    const FACES: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]),
        ([0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]]),
        ([1.0, 0.0, 0.0], [[1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]]),
        ([-1.0, 0.0, 0.0], [[-1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]]),
        ([0.0, 1.0, 0.0], [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]]),
        ([0.0, -1.0, 0.0], [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]]),
    ];
    for &(n, corners) in &FACES {
        // Subtle directional face shading baked cleanly so voxel faces remain crisp even in unlit HDR mode
        let fshade = if n[1] > 0.5 { 1.05 } else if n[1] < -0.5 { 0.80 } else if n[2].abs() > 0.5 { 0.96 } else { 0.88 };
        let fc = [col[0] * fshade, col[1] * fshade, col[2] * fshade, col[3]];
        let b = m.positions.len() as u32;
        for (ci, c) in corners.iter().enumerate() {
            m.positions.push([cx + c[0] * hx, cy + c[1] * hy, cz + c[2] * hz]);
            m.normals.push(n);
            m.uvs.push(match ci { 0 => [0.0, 0.0], 1 => [1.0, 0.0], 2 => [1.0, 1.0], _ => [0.0, 1.0] });
            m.colors.push(fc);
        }
        m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
}

/// Emit a crisp 3D hollow glowing voxel square frame (`□`) made of 4 thin bars.
fn push_hollow_frame(m: &mut Mesh, center: Vec3, radius: f32, thickness: f32, col: [f32; 4]) {
    let t = thickness.max(0.005);
    let r = radius.max(t * 2.0);
    push_cube(m, Vec3::new(center.x, center.y + r, center.z), [r + t, t, t], col);
    push_cube(m, Vec3::new(center.x, center.y - r, center.z), [r + t, t, t], col);
    push_cube(m, Vec3::new(center.x - r, center.y, center.z), [t, r - t, t], col);
    push_cube(m, Vec3::new(center.x + r, center.y, center.z), [t, r - t, t], col);
}

/// Build an internal-face-culled mesh from a sparse 3D voxel grid `(ix, iy, iz) -> [r, g, b, em_weight]`.
fn build_culled_voxels(cells: &HashMap<(i32, i32, i32), [f32; 4]>, cell_size: f32, gap_shrink: f32) -> Mesh {
    let mut m = Mesh::new();
    let h = cell_size * 0.5 * (1.0 - gap_shrink.clamp(0.0, 0.35));
    const DIRS: [((i32, i32, i32), [f32; 3], [[f32; 3]; 4], f32); 6] = [
        ((0, 0, 1), [0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]], 0.98),
        ((0, 0, -1), [0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]], 0.90),
        ((1, 0, 0), [1.0, 0.0, 0.0], [[1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]], 0.92),
        ((-1, 0, 0), [-1.0, 0.0, 0.0], [[-1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]], 0.86),
        ((0, 1, 0), [0.0, 1.0, 0.0], [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]], 1.06),
        ((0, -1, 0), [0.0, -1.0, 0.0], [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]], 0.78),
    ];
    for (&(ix, iy, iz), &col) in cells {
        let cx = ix as f32 * cell_size;
        let cy = iy as f32 * cell_size;
        let cz = iz as f32 * cell_size;
        for &((dx, dy, dz), n, corners, fshade) in &DIRS {
            if gap_shrink <= 0.001 && cells.contains_key(&(ix + dx, iy + dy, iz + dz)) {
                continue;
            }
            let fc = [col[0] * fshade, col[1] * fshade, col[2] * fshade, col[3]];
            let b = m.positions.len() as u32;
            for (ci, c) in corners.iter().enumerate() {
                m.positions.push([cx + c[0] * h, cy + c[1] * h, cz + c[2] * h]);
                m.normals.push(n);
                m.uvs.push(match ci { 0 => [0.0, 0.0], 1 => [1.0, 0.0], 2 => [1.0, 1.0], _ => [0.0, 1.0] });
                m.colors.push(fc);
            }
            m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }
    m
}

/// Hollow Purple / Anime Voxel Energy Sphere (`vfx_vox_orb r=0.38 vox=0.044 c1=#ffffff c2=#df55ff c3=#6a10ff`).
/// Concentric incandescent voxel core + porous fractured neon lattice shell + orbiting spark cubes & hollow frames!
pub fn make_vfx_vox_orb(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 0.38).clamp(0.08, 6.0);
    let vox = param_f(params, &["vox", "cell"], (r * 0.115).clamp(0.025, 0.16)).clamp(0.015, 0.5);
    let density = param_f(params, &["density", "fill"], 0.62).clamp(0.2, 1.0);
    let motes = param_f(params, &["motes", "sparks"], 26.0).round().clamp(0.0, 80.0) as u32;
    let seed = param_f(params, &["seed"], 7.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ffffff"));
    let c2 = hex_lin(param_s(params, &["c2", "mid"]).unwrap_or("#df58ff"));
    let c3 = hex_lin(param_s(params, &["c3", "edge"]).unwrap_or("#6812ff"));

    let n = ((r * 1.08) / vox).ceil() as i32;
    let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
    for iz in -n..=n {
        for iy in -n..=n {
            for ix in -n..=n {
                let fx = ix as f32 * vox;
                let fy = iy as f32 * vox;
                let fz = iz as f32 * vox;
                let dist = (fx * fx + fy * fy + fz * fz).sqrt() / r;
                if dist > 1.06 { continue; }
                let h = hash3(ix, iy, iz, seed);
                let ang = fz.atan2(fx);
                let swirl_wave = ((ang * 4.0 + fy * 14.0).sin() * 0.5 + 0.5) * 0.35;
                if dist <= 0.44 {
                    // Solid blazing white-lavender incandescent core
                    let k = (dist / 0.44).powf(1.5);
                    let rgb = lerp3(c1, c2, k * 0.35);
                    cells.insert((ix, iy, iz), [rgb[0] * 1.85, rgb[1] * 1.85, rgb[2] * 1.85, 1.0]);
                } else if dist >= 0.54 && dist <= 0.78 {
                    // Porous inner energy ring shell (gaps let blinding core shine through!)
                    if h + swirl_wave > (1.0 - density * 0.85) {
                        let k = ((dist - 0.54) / 0.24).clamp(0.0, 1.0);
                        let rgb = lerp3(c1, c2, 0.35 + k * 0.55);
                        let boost = 1.25 + h * 0.45;
                        cells.insert((ix, iy, iz), [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0]);
                    }
                } else if dist >= 0.84 && dist <= 1.05 {
                    // Fractured outer voxel shell with jagged anime silhouette & energy gaps
                    if h + swirl_wave > (1.0 - density * 0.78) {
                        let k = ((dist - 0.84) / 0.21).clamp(0.0, 1.0);
                        let rgb = lerp3(c2, c3, 0.25 + k * 0.75);
                        let boost = 0.85 + h * 0.65;
                        cells.insert((ix, iy, iz), [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0]);
                    }
                }
            }
        }
    }

    let mut m = build_culled_voxels(&cells, vox, 0.08);

    // Orbiting glowing voxel spark cubes & hollow neon square frames around the orb!
    for i in 0..motes {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223) + 17);
        let theta = hash_u32(s + 1) * TAU;
        let phi = (hash_u32(s + 2) * 2.0 - 1.0).acos();
        let rad = r * (1.22 + hash_u32(s + 3) * 0.72);
        let p = Vec3::new(rad * phi.sin() * theta.cos(), rad * phi.cos(), rad * phi.sin() * theta.sin());
        let is_frame = i % 3 == 0;
        let hot = hash_u32(s + 4);
        let rgb = if hot > 0.65 { lerp3(c1, c2, 0.3) } else { lerp3(c2, c3, hot) };
        let col = [rgb[0] * 1.45, rgb[1] * 1.45, rgb[2] * 1.45, 1.0];
        if is_frame {
            push_hollow_frame(&mut m, p, vox * (0.75 + hash_u32(s + 5) * 0.65), vox * 0.22, col);
        } else {
            let hs = vox * (0.35 + hash_u32(s + 5) * 0.45);
            push_cube(&mut m, p, [hs, hs, hs], col);
        }
    }
    m
}

/// 3D Swirling Volumetric Voxel Energy Ribbon (`vfx_vox_spiral r0=1.6 r1=1.35 h0=0.35 h1=2.6 turns=1.15 w=0.22 vox=0.055`).
pub fn make_vfx_vox_spiral(params: &[String]) -> Mesh {
    let r0 = param_f(params, &["r0", "r", "rad"], 1.55).clamp(0.15, 15.0);
    let r1 = param_f(params, &["r1", "r_end"], r0 * 0.88).clamp(0.15, 15.0);
    let h0 = param_f(params, &["h0", "y0"], 0.35);
    let h1 = param_f(params, &["h1", "y1", "h"], 2.55);
    let turns = param_f(params, &["turns", "rev"], 1.15).clamp(0.2, 4.0);
    let phase_deg = param_f(params, &["phase", "ang"], 0.0);
    let width = param_f(params, &["w", "width"], 0.22).clamp(0.04, 2.0);
    let vox = param_f(params, &["vox", "cell"], 0.055).clamp(0.02, 0.35);
    let scatter = param_f(params, &["scatter", "motes"], 26.0).round().clamp(0.0, 90.0) as u32;
    let seed = param_f(params, &["seed"], 11.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ffffff"));
    let c2 = hex_lin(param_s(params, &["c2", "mid"]).unwrap_or("#c846ff"));
    let c3 = hex_lin(param_s(params, &["c3", "edge"]).unwrap_or("#4f12b8"));

    let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
    let steps = ((turns * 110.0).max(56.0)).round() as usize;
    let phase = phase_deg.to_radians();

    for si in 0..=steps {
        let u = si as f32 / steps as f32;
        let ang = phase + u * turns * TAU;
        // Organic bulge & smooth tail/head taper
        let taper = (u * PI).sin().powf(0.45);
        let rad = lerp_f32(r0, r1, u) + (u * 9.0 + seed as f32).sin() * 0.08 * taper;
        let y = lerp_f32(h0, h1, u) + (u * 7.0).cos() * 0.06 * taper;
        let cx = ang.cos() * rad;
        let cz = ang.sin() * rad;
        let r_dir = Vec3::new(ang.cos(), 0.0, ang.sin());

        let half_w = (width * (0.28 + 0.92 * taper)) / vox;
        let hw_i = half_w.ceil() as i32;
        for dr in -hw_i..=hw_i {
            for dy in -hw_i..=hw_i {
                let d_norm = ((dr * dr + dy * dy) as f32).sqrt() / half_w.max(0.8);
                if d_norm > 1.25 { continue; }
                let px = cx + r_dir.x * (dr as f32 * vox);
                let py = y + dy as f32 * vox * 0.85;
                let pz = cz + r_dir.z * (dr as f32 * vox);
                let ix = (px / vox).round() as i32;
                let iy = (py / vox).round() as i32;
                let iz = (pz / vox).round() as i32;
                let h = hash3(ix, iy, iz, seed);
                // Solid hot inner spine, stochastically frayed wispy outer voxel edge!
                if d_norm > 0.55 && h < (d_norm - 0.45) * 0.88 {
                    continue;
                }
                let heat = (1.0 - d_norm * 0.82).clamp(0.0, 1.0) * (0.55 + 0.45 * taper);
                let (rgb, boost) = if heat > 0.68 {
                    (lerp3(c2, c1, (heat - 0.68) / 0.32), 1.55)
                } else if heat > 0.32 {
                    (lerp3(c3, c2, (heat - 0.32) / 0.36), 1.05)
                } else {
                    (c3, 0.58 + h * 0.25)
                };
                let cand = [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0];
                cells
                    .entry((ix, iy, iz))
                    .and_modify(|e| {
                        if cand[0] + cand[1] + cand[2] > e[0] + e[1] + e[2] {
                            *e = cand;
                        }
                    })
                    .or_insert(cand);
            }
        }
    }

    let mut m = build_culled_voxels(&cells, vox, 0.02);

    // Floating energy cubes & hollow neon square frames peeling off the spiral!
    for i in 0..scatter {
        let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1664525) + 31);
        let u = hash_u32(s + 1);
        let ang = phase + u * turns * TAU;
        let rad = lerp_f32(r0, r1, u) + (hash_u32(s + 2) - 0.5) * (width * 3.4);
        let y = lerp_f32(h0, h1, u) + (hash_u32(s + 3) - 0.5) * (width * 2.8);
        let p = Vec3::new(ang.cos() * rad, y, ang.sin() * rad);
        let hot = hash_u32(s + 4);
        let rgb = if hot > 0.6 { lerp3(c2, c1, 0.65) } else { lerp3(c3, c2, hot * 1.4) };
        let col = [rgb[0] * 1.35, rgb[1] * 1.35, rgb[2] * 1.35, 1.0];
        if i % 2 == 0 {
            push_hollow_frame(&mut m, p, vox * (0.7 + hash_u32(s + 5) * 0.6), vox * 0.22, col);
        } else {
            let hs = vox * (0.42 + hash_u32(s + 5) * 0.48);
            push_cube(&mut m, p, [hs, hs, hs], col);
        }
    }
    m
}

/// Volumetric Erupting 3D Voxel Energy/Fire Plume (`vfx_vox_plume r=1.45 h=2.1 vox=0.075`).
pub fn make_vfx_vox_plume(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 1.45).clamp(0.2, 12.0);
    let h = param_f(params, &["h", "height"], 2.1).clamp(0.2, 15.0);
    let vox = param_f(params, &["vox", "cell"], 0.075).clamp(0.025, 0.35);
    let seed = param_f(params, &["seed"], 19.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ffffff"));
    let c2 = hex_lin(param_s(params, &["c2", "mid"]).unwrap_or("#d048ff"));
    let c3 = hex_lin(param_s(params, &["c3", "outer"]).unwrap_or("#5e14d8"));
    let c4 = hex_lin(param_s(params, &["c4", "smoke"]).unwrap_or("#1b0d32"));

    let nx = (r / vox).ceil() as i32;
    let ny = (h / vox).ceil() as i32;
    let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();

    for iy in 0..=ny {
        let vy = iy as f32 / ny.max(1) as f32;
        // Hollowed central channel slightly so plume frames a character hero standing in front/center!
        let max_r_at_y = r * (1.0 - vy * 0.42);
        for iz in -nx..=nx {
            for ix in -nx..=nx {
                let fx = ix as f32 * vox;
                let fz = iz as f32 * vox;
                let dist = fx.hypot(fz);
                if dist > max_r_at_y * 1.15 { continue; }
                let ang = fz.atan2(fx);
                // Multi-tongue rising voxel flame lobes
                let lobe = 0.68
                    + 0.28 * (ang * 5.0 - vy * 4.2 + seed as f32).sin()
                    + 0.18 * (ang * 9.0 + vy * 6.5).cos();
                let rad_norm = dist / (max_r_at_y * lobe).max(0.1);
                if rad_norm > 1.0 { continue; }
                // Bias density toward swirling outer ring + back wall so hero foreground stays super readable
                let hval = hash3(ix, iy, iz, seed);
                let edge_prob = (1.0 - vy * 0.72) * (1.0 - rad_norm * 0.65);
                if hval > edge_prob * 1.15 { continue; }
                // Carve wispy pockets
                let pocket = ((fx * 3.2 + vy * 5.0).sin() * (fz * 3.2 - vy * 4.0).cos()) * 0.5 + 0.5;
                if pocket < 0.26 + vy * 0.32 { continue; }

                let heat = ((1.0 - vy * 0.85) * 0.65 + (1.0 - rad_norm) * 0.45 + (hval - 0.5) * 0.25).clamp(0.0, 1.0);
                let (rgb, boost) = if heat > 0.76 {
                    (lerp3(c2, c1, (heat - 0.76) / 0.24), 1.55)
                } else if heat > 0.44 {
                    (lerp3(c3, c2, (heat - 0.44) / 0.32), 1.05)
                } else if heat > 0.22 {
                    (lerp3(c4, c3, (heat - 0.22) / 0.22), 0.72)
                } else {
                    (c4, 0.38)
                };
                cells.insert((ix, iy, iz), [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0]);
            }
        }
    }
    build_culled_voxels(&cells, vox, 0.02)
}

/// Floating Multi-Voxel Fractured Dark Rock Slabs (`vfx_vox_debris count=14 r0=1.25 r1=2.15 h0=0.4 h1=2.4`).
pub fn make_vfx_vox_debris(params: &[String]) -> Mesh {
    let count = param_f(params, &["count", "n"], 14.0).round().clamp(2.0, 40.0) as u32;
    let r0 = param_f(params, &["r0", "r", "rad"], 1.35).clamp(0.2, 15.0);
    let r1 = param_f(params, &["r1", "r_max"], r0 * 1.55).clamp(0.2, 20.0);
    let h0 = param_f(params, &["h0", "y0"], 0.45);
    let h1 = param_f(params, &["h1", "y1"], 2.45);
    let vox = param_f(params, &["vox", "cell"], 0.062).clamp(0.02, 0.3);
    let seed = param_f(params, &["seed"], 23.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "color"]).unwrap_or("#342d46"));
    let c2 = hex_lin(param_s(params, &["c2", "dark"]).unwrap_or("#181424"));

    let mut out = Mesh::new();
    for i in 0..count {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(2654435761) + 7);
        let ang = (i as f32 / count as f32) * TAU + (hash_u32(s + 1) - 0.5) * 0.42;
        let rad = lerp_f32(r0, r1, hash_u32(s + 2));
        let y = lerp_f32(h0, h1, hash_u32(s + 3));
        let cx = ang.cos() * rad;
        let cz = ang.sin() * rad;

        // Asymmetric stepped multi-voxel rock slab (elongated fractured masonry/stone blocks!)
        let sx = (2 + (hash_u32(s + 4) * 3.5) as i32).min(5);
        let sy = (1 + (hash_u32(s + 5) * 2.2) as i32).min(3);
        let sz = (2 + (hash_u32(s + 6) * 2.8) as i32).min(4);
        let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
        for iz in 0..sz {
            for iy in 0..sy {
                for ix in 0..sx {
                    // Chip corners stochastically for craggy voxel stone silhouette
                    let is_corner = (ix == 0 || ix == sx - 1) && (iz == 0 || iz == sz - 1);
                    if is_corner && hash3(ix, iy, iz, s) < 0.45 { continue; }
                    let shade = hash3(ix, iy, iz, s + 99);
                    let rgb = lerp3(c2, c1, shade);
                    cells.insert((ix - sx / 2, iy - sy / 2, iz - sz / 2), [rgb[0], rgb[1], rgb[2], 1.0]);
                }
            }
        }
        let mut chunk = build_culled_voxels(&cells, vox, 0.0);
        let rx = (hash_u32(s + 7) - 0.5) * 85.0;
        let ry = hash_u32(s + 8) * 360.0;
        let rz = (hash_u32(s + 9) - 0.5) * 75.0;
        let xf = Mat4::from_trs([cx, y, cz], [rx, ry, rz], [1.0, 1.0, 1.0]);
        chunk.transform(xf);
        out.merge(&chunk);
    }
    out
}
