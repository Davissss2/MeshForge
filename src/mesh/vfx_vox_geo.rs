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
    let mut core_cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
    let mut shell_cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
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
                let lat = (fy / r).clamp(-1.0, 1.0).asin();
                let band = ((ang * 3.0 + lat * 4.5).sin() * 0.5 + 0.5) * 0.28;
                if dist <= 0.36 {
                    // Tight blazing pure-white incandescent voxel core shining through dark lattice pores!
                    let k = (dist / 0.36).powf(1.8);
                    let rgb = lerp3(c1, c2, k * 0.14);
                    core_cells.insert((ix, iy, iz), [rgb[0] * 2.75, rgb[1] * 2.75, rgb[2] * 2.75, 1.0]);
                } else if dist >= 0.58 && dist <= 0.72 {
                    // Ultra-sparse porous inner sparkle ring (~20% fill) preserving dark void contrast around core
                    let thresh = 1.0 - (density * 0.32).clamp(0.12, 0.34);
                    if h + band * 0.55 > thresh {
                        let k = ((dist - 0.58) / 0.14).clamp(0.0, 1.0);
                        let rgb = lerp3(c1, c2, 0.32 + k * 0.48);
                        let boost = 1.35 + h * 0.50;
                        shell_cells.insert((ix, iy, iz), [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0]);
                    }
                } else if dist >= 0.80 && dist <= 1.03 {
                    // Crisp porous fractured outer voxel lattice (~32-40% fill) with real dark see-through void pores!
                    let thresh = 1.0 - (density * 0.44).clamp(0.18, 0.44);
                    if h + band * 0.78 > thresh {
                        let k = ((dist - 0.80) / 0.23).clamp(0.0, 1.0);
                        let rgb = lerp3(c2, c3, 0.20 + k * 0.80);
                        let boost = 0.85 + h * 0.75;
                        shell_cells.insert((ix, iy, iz), [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0]);
                    }
                }
            }
        }
    }

    let mut m = build_culled_voxels(&core_cells, vox, 0.0);
    let shell_m = build_culled_voxels(&shell_cells, vox, 0.22);
    m.merge(&shell_m);

    // Close orbiting ring of delicate glowing micro-sparks & tiny hollow neon pixel frames!
    for i in 0..motes {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223) + 17);
        let theta = hash_u32(s + 1) * TAU;
        let phi = (hash_u32(s + 2) * 2.0 - 1.0).acos();
        let rad = r * (1.10 + hash_u32(s + 3) * 0.48);
        let p = Vec3::new(rad * phi.sin() * theta.cos(), rad * phi.cos(), rad * phi.sin() * theta.sin());
        let is_frame = i % 2 == 0;
        let hot = hash_u32(s + 4);
        let rgb = if hot > 0.62 { lerp3(c1, c2, 0.22) } else { lerp3(c2, c3, hot) };
        let col = [rgb[0] * 1.45, rgb[1] * 1.45, rgb[2] * 1.45, 1.0];
        if is_frame {
            push_hollow_frame(&mut m, p, vox * (0.42 + hash_u32(s + 5) * 0.28), vox * 0.13, col);
        } else {
            let hs = vox * (0.24 + hash_u32(s + 5) * 0.26);
            push_cube(&mut m, p, [hs, hs, hs], col);
        }
    }
    m
}

fn parse_pts_3d(spec: &str) -> Vec<Vec3> {
    spec.split('|')
        .filter_map(|seg| {
            let nums: Vec<f32> = seg.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
            if nums.len() >= 3 { Some(Vec3::new(nums[0], nums[1], nums[2])) } else { None }
        })
        .collect()
}

fn eval_catmull_point(pts: &[Vec3], u_global: f32) -> Vec3 {
    let n = pts.len();
    if n == 0 { return Vec3::ZERO; }
    if n == 1 { return pts[0]; }
    let segs = (n - 1) as f32;
    let scaled = (u_global.clamp(0.0, 1.0) * segs).min(segs - 1e-5);
    let i1 = scaled.floor() as usize;
    let t = scaled - i1 as f32;
    let p0 = pts[i1.saturating_sub(1)];
    let p1 = pts[i1];
    let p2 = pts[(i1 + 1).min(n - 1)];
    let p3 = pts[(i1 + 2).min(n - 1)];
    let t2 = t * t;
    let t3 = t2 * t;
    (p1 * 2.0
        + (p2 - p0) * t
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
        + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
        * 0.5
}

/// 3D Swirling Volumetric Voxel Energy Ribbon (`vfx_vox_spiral [pts="x,y,z|..."] [r0=1.6 r1=1.35 h0=0.35 h1=2.6 turns=1.15 w=0.06 vox=0.038]`).
pub fn make_vfx_vox_spiral(params: &[String]) -> Mesh {
    let r0 = param_f(params, &["r0", "r", "rad"], 1.55).clamp(0.15, 15.0);
    let r1 = param_f(params, &["r1", "r_end"], r0 * 0.88).clamp(0.15, 15.0);
    let h0 = param_f(params, &["h0", "y0"], 0.35);
    let h1 = param_f(params, &["h1", "y1", "h"], 2.55);
    let turns = param_f(params, &["turns", "rev"], 1.15).clamp(0.15, 4.0);
    let phase_deg = param_f(params, &["phase", "ang"], 0.0);
    let width = param_f(params, &["w", "width"], 0.065).clamp(0.015, 1.5);
    let flat = param_f(params, &["flat", "aspect"], 0.45).clamp(0.15, 1.0);
    let vox = param_f(params, &["vox", "cell"], 0.038).clamp(0.015, 0.35);
    let scatter = param_f(params, &["scatter", "motes"], 8.0).round().clamp(0.0, 90.0) as u32;
    let seed = param_f(params, &["seed"], 11.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ffffff"));
    let c2 = hex_lin(param_s(params, &["c2", "mid"]).unwrap_or("#d44eff"));
    let c3 = hex_lin(param_s(params, &["c3", "edge"]).unwrap_or("#5412c8"));
    let custom_pts = param_s(params, &["pts", "path"]).map(parse_pts_3d).filter(|v| v.len() >= 2);

    let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
    let phase = phase_deg.to_radians();

    let sample_center = |u: f32| -> Vec3 {
        if let Some(ref cp) = custom_pts {
            eval_catmull_point(cp, u)
        } else {
            let ang = phase + u * turns * TAU;
            let taper = (u * PI).sin().powf(0.45);
            let rad = lerp_f32(r0, r1, u) + (u * 9.0 + seed as f32).sin() * 0.06 * taper;
            let y = lerp_f32(h0, h1, u) + (u * 7.0).cos() * 0.05 * taper;
            Vec3::new(ang.cos() * rad, y, ang.sin() * rad)
        }
    };

    // Estimate true arc length so voxel stepping is 100% continuous (zero bead gaps!)
    let mut arc_len = 0.0f32;
    let mut prev_p = sample_center(0.0);
    for k in 1..=64 {
        let p = sample_center(k as f32 / 64.0);
        arc_len += (p - prev_p).len();
        prev_p = p;
    }
    let steps = ((arc_len / (vox * 0.30)).ceil() as usize).clamp(96, 900);

    for si in 0..=steps {
        let u = si as f32 / steps as f32;
        let taper = (u * PI).sin().powf(0.36);
        let c = sample_center(u);
        let c_next = sample_center((u + 0.006).min(1.0));
        let tg = (c_next - c).norm();
        let up_ref = if tg.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = tg.cross(up_ref).norm();
        let up = side.cross(tg).norm();

        let half_w = ((width * (0.28 + 0.88 * taper)) / vox).max(0.55);
        let half_h = (half_w * flat).max(0.50);
        let hw_i = half_w.ceil() as i32;
        let hh_i = half_h.ceil() as i32;
        for dr in -hw_i..=hw_i {
            for dy in -hh_i..=hh_i {
                let d_norm = ((dr as f32 / half_w).powi(2) + (dy as f32 / half_h).powi(2)).sqrt();
                if d_norm > 1.22 { continue; }
                let off = side * (dr as f32 * vox) + up * (dy as f32 * vox);
                let p = c + off;
                let ix = (p.x / vox).round() as i32;
                let iy = (p.y / vox).round() as i32;
                let iz = (p.z / vox).round() as i32;
                let h = hash3(ix, iy, iz, seed);
                // Core spine (d_norm <= 0.65) is 100% solid continuous stepped strip; wispy jagged edges outside!
                if d_norm > 0.65 && h < (d_norm - 0.58) * 1.15 {
                    continue;
                }
                let heat = (1.0 - d_norm * 0.78).clamp(0.0, 1.0) * (0.58 + 0.42 * taper);
                let (rgb, boost) = if heat > 0.62 {
                    (lerp3(c2, c1, (heat - 0.62) / 0.38), 1.65)
                } else if heat > 0.28 {
                    (lerp3(c3, c2, (heat - 0.28) / 0.34), 1.12)
                } else {
                    (c3, 0.62 + h * 0.30)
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

    let mut m = build_culled_voxels(&cells, vox, 0.0);

    // Delicate sparse trailing spark cubes & tiny hollow neon frames peeling off the outer ribbon edge
    for i in 0..scatter {
        let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1664525) + 31);
        let u = 0.08 + hash_u32(s + 1) * 0.84;
        let c = sample_center(u);
        let ox = (hash_u32(s + 2) - 0.5) * (width * 3.4 + 0.16);
        let oy = (hash_u32(s + 3) - 0.5) * (width * 2.8 + 0.14);
        let oz = (hash_u32(s + 6) - 0.5) * (width * 1.8 + 0.08);
        let p = Vec3::new(c.x + ox, c.y + oy, c.z + oz);
        let hot = hash_u32(s + 4);
        let rgb = if hot > 0.62 { lerp3(c2, c1, 0.65) } else { lerp3(c3, c2, hot * 1.4) };
        let col = [rgb[0] * 1.40, rgb[1] * 1.40, rgb[2] * 1.40, 1.0];
        if i % 3 == 0 {
            push_hollow_frame(&mut m, p, vox * (0.44 + hash_u32(s + 5) * 0.28), vox * 0.13, col);
        } else {
            let hs = vox * (0.28 + hash_u32(s + 5) * 0.26);
            push_cube(&mut m, p, [hs, hs, hs], col);
        }
    }
    m
}

/// Volumetric Erupting 3D Voxel Energy/Fire Plume (`vfx_vox_plume r=1.45 rz=0.38 h=2.1 vox=0.065`).
pub fn make_vfx_vox_plume(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius", "rx"], 1.45).clamp(0.2, 12.0);
    let rz = param_f(params, &["rz", "depth", "z"], r * 0.45).clamp(0.12, 12.0);
    let h = param_f(params, &["h", "height"], 2.1).clamp(0.2, 15.0);
    let vox = param_f(params, &["vox", "cell"], 0.065).clamp(0.025, 0.35);
    let seed = param_f(params, &["seed"], 19.0).round() as u32;
    let c1 = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ffffff"));
    let c2 = hex_lin(param_s(params, &["c2", "mid"]).unwrap_or("#d448ff"));
    let c3 = hex_lin(param_s(params, &["c3", "outer"]).unwrap_or("#5e14d8"));
    let c4 = hex_lin(param_s(params, &["c4", "smoke"]).unwrap_or("#1b0d32"));

    let nx = (r / vox).ceil() as i32;
    let nz = (rz / vox).ceil() as i32;
    let ny = (h / vox).ceil() as i32;
    let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();

    for iy in 0..=ny {
        let vy = iy as f32 / ny.max(1) as f32;
        let max_rx = r * (1.06 - vy * 0.42);
        let max_rz = rz * (1.0 - vy * 0.32);
        for iz in -nz..=nz {
            for ix in -nx..=nx {
                let fx = ix as f32 * vox;
                let fz = iz as f32 * vox;
                let nx_f = fx / max_rx.max(0.1);
                let nz_f = fz / max_rz.max(0.1);
                let ell = nx_f.hypot(nz_f);
                if ell > 1.15 { continue; }
                // Sculpted upward-licking anime flame tongues (wide roaring base -> jagged rising peaks on left, center & right!)
                let tongue = 0.52
                    + 0.36 * ((nx_f * 3.8 + vy * 2.2 + seed as f32 * 0.3).sin()).abs()
                    + 0.24 * ((nx_f * 7.2 - vy * 3.5).cos() * 0.5 + 0.5)
                    + 0.22 * (1.0 - (nx_f.abs() - 0.55).abs().min(0.55) / 0.55);
                let max_h_here = (tongue * (1.08 - ell * 0.55)).clamp(0.15, 1.18);
                if vy > max_h_here { continue; }
                let hval = hash3(ix, iy, iz, seed);
                let height_rel = (vy / max_h_here.max(0.05)).clamp(0.0, 1.0);
                // Solid roaring base, flickering wispy voxels near rising flame tips
                if height_rel > 0.45 && hval > (1.12 - height_rel * 0.85) { continue; }
                // Subtle internal turbulent pockets in mid-flame so dark void peeks through
                let pocket = ((fx * 3.8 + vy * 5.6).sin() * (fz * 4.4 - vy * 4.0).cos()) * 0.5 + 0.5;
                if vy > 0.22 && pocket < 0.20 + height_rel * 0.26 { continue; }

                // Fiery gradient: crisp white-hot inner core -> vibrant magenta flames -> electric violet rising wisps (no clipped white wall!)
                let center_boost = if nx_f.abs() < 0.65 && vy < 0.36 { 0.14 } else { 0.0 };
                let heat = ((1.0 - height_rel * 0.88) * 0.68 + (1.0 - ell * 0.70) * 0.30 + center_boost + (hval - 0.5) * 0.18).clamp(0.0, 1.0);
                let (rgb, boost) = if heat > 0.82 {
                    (lerp3(c2, c1, (heat - 0.82) / 0.18), 1.48)
                } else if heat > 0.46 {
                    (lerp3(c3, c2, (heat - 0.46) / 0.36), 1.12)
                } else if heat > 0.20 {
                    (lerp3(c4, c3, (heat - 0.20) / 0.26), 0.72)
                } else {
                    (c4, 0.30)
                };
                cells.insert((ix, iy, iz), [rgb[0] * boost, rgb[1] * boost, rgb[2] * boost, 1.0]);
            }
        }
    }
    build_culled_voxels(&cells, vox, 0.0)
}

/// Floating Multi-Voxel Fractured Dark Rock Slabs (`vfx_vox_debris count=10 r0=1.25 r1=2.05 h0=0.7 h1=2.3`).
pub fn make_vfx_vox_debris(params: &[String]) -> Mesh {
    let count = param_f(params, &["count", "n"], 10.0).round().clamp(2.0, 40.0) as u32;
    let r0 = param_f(params, &["r0", "r", "rad"], 1.32).clamp(0.2, 15.0);
    let r1 = param_f(params, &["r1", "r_max"], r0 * 1.48).clamp(0.2, 20.0);
    let h0 = param_f(params, &["h0", "y0"], 0.65);
    let h1 = param_f(params, &["h1", "y1"], 2.35);
    let z_max = param_f(params, &["z_max", "zmax"], 0.35);
    let vox = param_f(params, &["vox", "cell"], 0.056).clamp(0.02, 0.3);
    let seed = param_f(params, &["seed"], 23.0).round() as u32;
    // sRGB vertex colors (linearized cleanly in PBR shade.rs!)
    let c1 = hex_to_rgb_f32(param_s(params, &["c1", "color"]).unwrap_or("#3a3250"));
    let c2 = hex_to_rgb_f32(param_s(params, &["c2", "dark"]).unwrap_or("#141020"));

    let mut out = Mesh::new();
    for i in 0..count {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(2654435761) + 7);
        // Distribute on left & right periphery (avoiding direct front-center camera axis!)
        let side = if i % 2 == 0 { -1.0f32 } else { 1.0f32 };
        let local_a = (hash_u32(s + 1) - 0.5) * 1.65; // -47..+47 deg off +/-X side
        let ang = if side < 0.0 { PI + local_a } else { local_a };
        let rad = lerp_f32(r0, r1, hash_u32(s + 2));
        let y = lerp_f32(h0, h1, hash_u32(s + 3));
        let cx = ang.cos() * rad;
        let cz = (ang.sin() * rad).min(z_max);

        let sx = (4 + (hash_u32(s + 4) * 3.6) as i32).min(7);
        let sy = (2 + (hash_u32(s + 5) * 1.6) as i32).min(3);
        let sz = (3 + (hash_u32(s + 6) * 2.6) as i32).min(5);
        let mut cells: HashMap<(i32, i32, i32), [f32; 4]> = HashMap::new();
        for iz in 0..sz {
            for iy in 0..sy {
                for ix in 0..sx {
                    let is_corner = (ix == 0 || ix == sx - 1) && (iz == 0 || iz == sz - 1);
                    if is_corner && hash3(ix, iy, iz, s) < 0.48 { continue; }
                    if iy == sy - 1 && (ix == 0 || ix == sx - 1) && hash3(ix, iy, iz, s + 33) < 0.45 { continue; }
                    let shade = hash3(ix, iy, iz, s + 99);
                    let rgb = lerp3(c2, c1, shade);
                    cells.insert((ix - sx / 2, iy - sy / 2, iz - sz / 2), [rgb[0], rgb[1], rgb[2], 1.0]);
                }
            }
        }
        let mut chunk = build_culled_voxels(&cells, vox, 0.0);
        let rx = (hash_u32(s + 7) - 0.5) * 70.0;
        let ry = hash_u32(s + 8) * 360.0;
        let rz = (hash_u32(s + 9) - 0.5) * 70.0;
        let xf = Mat4::from_trs([cx, y, cz], [rx, ry, rz], [1.0, 1.0, 1.0]);
        chunk.transform(xf);
        out.merge(&chunk);
    }
    out
}
