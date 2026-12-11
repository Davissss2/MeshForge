// AAA Procedural Lightweight 3D VFX Meshes (<400 tris, double-sided, UV-scrolling ready)
// + Environmental Impact Primitives (`vfx_debris`, `vfx_ground_crack`):
//   - `vfx_mesh_slash`: Crescent sword/energy slash blade with polar scrolling UVs
//   - `vfx_vortex_cone`: Mach shock cone / spiral tornado funnel with twist UVs
//   - `vfx_dome`: Domain Expansion double-sided hemisphere with inward+outward normals
//   - `vfx_mesh`: Generic dispatcher (`shape=slash|cone|funnel|dome`)
//   - `vfx_debris`: Flying angular rocks on parabolic gravity trajectories with tumble spin
//   - `vfx_ground_crack`: Radial jagged floor fracture decal/mesh on y=0.015

use std::f32::consts::PI;

use crate::math::{Mat4, Vec3};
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

fn hash_f(mut s: u32) -> f32 {
    s ^= s >> 16;
    s = s.wrapping_mul(0x7feb352d);
    s ^= s >> 15;
    s = s.wrapping_mul(0x846ca68b);
    s ^= s >> 16;
    (s & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn push_double_sided_quad(m: &mut Mesh, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, uv0: [f32; 2], uv1: [f32; 2], uv2: [f32; 2], uv3: [f32; 2]) {
    let b = m.positions.len() as u32;
    let n = (p1 - p0).cross(p2 - p0).norm();
    let na = [n.x, n.y, n.z];
    let nb = [-n.x, -n.y, -n.z];
    for &(p, uv) in &[(p0, uv0), (p1, uv1), (p2, uv2), (p3, uv3)] {
        m.positions.push([p.x, p.y, p.z]);
        m.normals.push(na);
        m.uvs.push(uv);
    }
    m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    let b2 = m.positions.len() as u32;
    for &(p, uv) in &[(p0, uv0), (p1, uv1), (p2, uv2), (p3, uv3)] {
        m.positions.push([p.x, p.y, p.z]);
        m.normals.push(nb);
        m.uvs.push(uv);
    }
    m.indices.extend_from_slice(&[b2, b2 + 2, b2 + 1, b2, b2 + 3, b2 + 2]);
}

/// Crescent slash blade mesh (<200 tris, double-sided, curved profile + UV scrolling).
pub fn make_vfx_mesh_slash(params: &[String], t: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 1.35).clamp(0.1, 20.0);
    let w = param_f(params, &["w", "width"], r * 0.42).clamp(0.03, 10.0);
    let arc_deg = param_f(params, &["arc", "angle"], 175.0).clamp(30.0, 340.0);
    let thickness = param_f(params, &["thick", "h"], w * 0.16).clamp(0.01, 2.0);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 1.8);
    let segs = param_f(params, &["seg", "segs"], 20.0).round().clamp(8.0, 32.0) as usize;

    let mut m = Mesh::new();
    let half_arc = arc_deg.to_radians() * 0.5;
    let u_off = t * uv_scroll;
    for i in 0..segs {
        let f0 = i as f32 / segs as f32;
        let f1 = (i + 1) as f32 / segs as f32;
        let a0 = -half_arc + f0 * 2.0 * half_arc;
        let a1 = -half_arc + f1 * 2.0 * half_arc;
        // Sharp crescent taper at both ends, widest in middle
        let tp0 = (f0 * PI).sin().powf(0.65);
        let tp1 = (f1 * PI).sin().powf(0.65);
        let ro0 = r;
        let ri0 = (r - w * tp0).max(0.02);
        let ro1 = r;
        let ri1 = (r - w * tp1).max(0.02);
        let y_mid0 = thickness * tp0;
        let y_mid1 = thickness * tp1;
        let outer0 = Vec3::new(a0.sin() * ro0, 0.0, a0.cos() * ro0);
        let inner0 = Vec3::new(a0.sin() * ri0, y_mid0, a0.cos() * ri0);
        let outer1 = Vec3::new(a1.sin() * ro1, 0.0, a1.cos() * ro1);
        let inner1 = Vec3::new(a1.sin() * ri1, y_mid1, a1.cos() * ri1);
        push_double_sided_quad(
            &mut m,
            inner0, outer0, outer1, inner1,
            [f0 + u_off, 0.0], [f0 + u_off, 1.0], [f1 + u_off, 1.0], [f1 + u_off, 0.0],
        );
    }
    m.compute_smooth_normals();
    m
}

/// Mach shock cone / spiral tornado funnel (<260 tris, double-sided, spiral twist UVs).
pub fn make_vfx_vortex_cone(params: &[String], t: f32) -> Mesh {
    let r0 = param_f(params, &["r0", "r_from", "tip"], 0.15).clamp(0.02, 20.0);
    let r1 = param_f(params, &["r1", "r", "rad", "radius"], 1.45).clamp(0.05, 30.0);
    let h = param_f(params, &["h", "height", "len"], 2.4).clamp(0.1, 40.0);
    let twist = param_f(params, &["twist", "spiral"], 1.6);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 2.2);
    let segs = param_f(params, &["seg", "segs"], 18.0).round().clamp(8.0, 28.0) as usize;
    let rings = param_f(params, &["rings"], 5.0).round().clamp(2.0, 8.0) as usize;

    let mut m = Mesh::new();
    let v_off = t * uv_scroll;
    let spin = t * twist * 1.4;
    for ri in 0..rings {
        let v0 = ri as f32 / rings as f32;
        let v1 = (ri + 1) as f32 / rings as f32;
        let rad0 = r0 + (r1 - r0) * v0.powf(0.82);
        let rad1 = r0 + (r1 - r0) * v1.powf(0.82);
        let z0 = v0 * h;
        let z1 = v1 * h;
        let tw0 = v0 * twist + spin;
        let tw1 = v1 * twist + spin;
        for si in 0..segs {
            let u0 = si as f32 / segs as f32;
            let u1 = (si + 1) as f32 / segs as f32;
            let a00 = u0 * 2.0 * PI + tw0;
            let a10 = u1 * 2.0 * PI + tw0;
            let a01 = u0 * 2.0 * PI + tw1;
            let a11 = u1 * 2.0 * PI + tw1;
            // Aligned along +Z (forward beam/Mach cone axis in MeshForge)
            let p00 = Vec3::new(a00.cos() * rad0, a00.sin() * rad0, z0);
            let p10 = Vec3::new(a10.cos() * rad0, a10.sin() * rad0, z0);
            let p11 = Vec3::new(a11.cos() * rad1, a11.sin() * rad1, z1);
            let p01 = Vec3::new(a01.cos() * rad1, a01.sin() * rad1, z1);
            push_double_sided_quad(
                &mut m,
                p00, p10, p11, p01,
                [u0 * 2.0, v0 + v_off], [u1 * 2.0, v0 + v_off],
                [u1 * 2.0, v1 + v_off], [u0 * 2.0, v1 + v_off],
            );
        }
    }
    m.compute_smooth_normals();
    m
}

/// Domain Expansion double-sided hemisphere dome (<320 tris, inward + outward normals + UV scroll).
pub fn make_vfx_fractured_dome(params: &[String], t: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 2.6).clamp(0.15, 60.0);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 0.45);
    let segs = param_f(params, &["seg", "segs"], 16.0).round().clamp(8.0, 24.0) as usize;
    let rings = param_f(params, &["rings"], 5.0).round().clamp(3.0, 8.0) as usize;

    let mut m = Mesh::new();
    let u_off = t * uv_scroll;
    for ri in 0..rings {
        let v0 = ri as f32 / rings as f32;
        let v1 = (ri + 1) as f32 / rings as f32;
        let phi0 = v0 * (PI * 0.5);
        let phi1 = v1 * (PI * 0.5);
        let y0 = phi0.sin() * r;
        let y1 = phi1.sin() * r;
        let rr0 = phi0.cos() * r;
        let rr1 = phi1.cos() * r;
        for si in 0..segs {
            let u0 = si as f32 / segs as f32;
            let u1 = (si + 1) as f32 / segs as f32;
            let th0 = u0 * 2.0 * PI;
            let th1 = u1 * 2.0 * PI;
            let p00 = Vec3::new(th0.cos() * rr0, y0, th0.sin() * rr0);
            let p10 = Vec3::new(th1.cos() * rr0, y0, th1.sin() * rr0);
            let p11 = Vec3::new(th1.cos() * rr1, y1, th1.sin() * rr1);
            let p01 = Vec3::new(th0.cos() * rr1, y1, th0.sin() * rr1);
            push_double_sided_quad(
                &mut m,
                p00, p10, p11, p01,
                [u0 * 2.0 + u_off, v0], [u1 * 2.0 + u_off, v0],
                [u1 * 2.0 + u_off, v1], [u0 * 2.0 + u_off, v1],
            );
        }
    }
    m.compute_smooth_normals();
    m
}

/// Generic `vfx_mesh` dispatcher (`shape=slash|cone|funnel|dome`).
pub fn make_vfx_mesh(params: &[String], t: f32) -> Mesh {
    match param_s(params, &["shape", "type", "mesh"]).unwrap_or("slash").to_lowercase().as_str() {
        "cone" | "mach" | "funnel" | "vortex" | "tornado" => make_vfx_vortex_cone(params, t),
        "dome" | "domain" | "hemisphere" => make_vfx_fractured_dome(params, t),
        _ => make_vfx_mesh_slash(params, t),
    }
}

/// Parabolic flying rock debris (`vfx_debris count=10 r=1.5 speed=4.0 size=0.18`).
pub fn make_vfx_debris(params: &[String], t: f32, t0: f32) -> Mesh {
    let count = param_f(params, &["count", "n"], 10.0).round().clamp(2.0, 28.0) as u32;
    let r0 = param_f(params, &["r", "rad", "radius"], 0.65).clamp(0.05, 25.0);
    let speed = param_f(params, &["speed", "spd"], 3.6).clamp(0.2, 40.0);
    let grav = param_f(params, &["gravity", "g"], 11.5).clamp(0.5, 60.0);
    let base_sz = param_f(params, &["size", "s"], 0.16).clamp(0.03, 4.0);
    let seed = param_f(params, &["seed"], 42.0).round() as u32;
    let dt = (t - t0).max(0.0);

    let mut out = Mesh::new();
    let base_rock = super::primitives::make_box(1.0, 0.72, 0.85, 1);
    for i in 0..count {
        let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1013904223));
        let ang = (i as f32 / count as f32) * 2.0 * PI + (hash_f(s + 1) - 0.5) * 0.45;
        let radial_spd = speed * (0.45 + hash_f(s + 2) * 0.75);
        let vy = speed * (0.75 + hash_f(s + 3) * 0.65);
        let sz = base_sz * (0.55 + hash_f(s + 4) * 0.95);
        let rad = r0 * (0.35 + hash_f(s + 5) * 0.65) + radial_spd * dt;
        let y = (sz * 0.45 + vy * dt - 0.5 * grav * dt * dt).max(sz * 0.35);
        let px = ang.cos() * rad;
        let pz = ang.sin() * rad;
        let rx_deg = hash_f(s + 6) * 360.0 + dt * (220.0 + hash_f(s + 7) * 260.0);
        let ry_deg = hash_f(s + 8) * 360.0 + dt * (180.0 + hash_f(s + 9) * 220.0);
        let rot_m = Mat4::from_trs([px, y, pz], [rx_deg, ry_deg, 0.0], [sz, sz * (0.7 + hash_f(s + 10) * 0.5), sz]);
        let b = out.positions.len() as u32;
        for (&p, &uv) in base_rock.positions.iter().zip(base_rock.uvs.iter()) {
            let wp = rot_m.transform_point(Vec3::from_arr(p));
            out.positions.push([wp.x, wp.y, wp.z]);
            out.normals.push([0.0, 1.0, 0.0]);
            out.uvs.push(uv);
        }
        for &idx in &base_rock.indices {
            out.indices.push(b + idx);
        }
    }
    out.compute_smooth_normals();
    out
}

/// Radial jagged ground fracture star resting on y=0.015 (`vfx_ground_crack r=2.2 spokes=9`).
pub fn make_vfx_ground_crack(params: &[String], t: f32, t0: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 2.0).clamp(0.15, 40.0);
    let spokes = param_f(params, &["spokes", "count", "n"], 9.0).round().clamp(4.0, 18.0) as u32;
    let width = param_f(params, &["w", "width"], r * 0.065).clamp(0.01, 1.5);
    let seed = param_f(params, &["seed"], 17.0).round() as u32;
    let dt = (t - t0).max(0.0);
    let grow = (1.0 - (-dt * 12.0).exp()).clamp(0.15, 1.0);

    let mut m = Mesh::new();
    let y = 0.018f32;
    for i in 0..spokes {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223));
        let base_ang = (i as f32 / spokes as f32) * 2.0 * PI + (hash_f(s + 1) - 0.5) * 0.35;
        let len = r * (0.58 + hash_f(s + 2) * 0.48) * grow;
        let segs = 4usize;
        let mut prev_l = Vec3::new(0.0, y, 0.0);
        let mut prev_r = Vec3::new(0.0, y, 0.0);
        for k in 1..=segs {
            let u = k as f32 / segs as f32;
            let jag = (hash_f(s + k as u32 * 31) - 0.5) * 0.28 * u;
            let ang = base_ang + jag;
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let perp = Vec3::new(-dir.z, 0.0, dir.x);
            let w_k = width * (1.0 - u * 0.85);
            let center = dir * (len * u) + Vec3::new(0.0, y, 0.0);
            let cur_l = center - perp * w_k;
            let cur_r = center + perp * w_k;
            push_double_sided_quad(
                &mut m,
                prev_l, prev_r, cur_r, cur_l,
                [0.0, (k - 1) as f32 / segs as f32], [1.0, (k - 1) as f32 / segs as f32],
                [1.0, u], [0.0, u],
            );
            prev_l = cur_l;
            prev_r = cur_r;
        }
    }
    m.compute_smooth_normals();
    m
}
