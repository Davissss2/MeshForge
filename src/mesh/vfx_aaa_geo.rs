// AAA Procedural Lightweight 3D VFX Meshes (<450 tris, double-sided, vertex-color edge/heat fades, UV-scrolling ready)
// + Environmental Impact Primitives (`vfx_debris`, `vfx_ground_crack`, `vfx_pillar`):
//   - `vfx_mesh_slash`: Crescent sword/energy slash blade with serrated crest, vertex fade & polar scrolling UVs
//   - `vfx_vortex_cone`: Mach shock cone / spiral tornado funnel with twist UVs & soft end fades
//   - `vfx_dome`: Domain Expansion double-sided hemisphere with inward+outward normals & skirt fade
//   - `vfx_pillar`: Concentric dual-shell energy pillar / awakening column with spiraling outer aura
//   - `vfx_mesh`: Generic dispatcher (`shape=slash|cone|funnel|dome|pillar`)
//   - `vfx_debris`: Fractured angular rock shards on parabolic gravity trajectories with bounce & tumble spin
//   - `vfx_ground_crack`: Branched jagged floor fracture star with glowing hot core & forked fissures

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

#[allow(clippy::too_many_arguments)]
fn push_double_sided_quad_rgba(
    m: &mut Mesh,
    p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3,
    uv0: [f32; 2], uv1: [f32; 2], uv2: [f32; 2], uv3: [f32; 2],
    c0: [f32; 4], c1: [f32; 4], c2: [f32; 4], c3: [f32; 4],
) {
    let b = m.positions.len() as u32;
    let n = (p1 - p0).cross(p2 - p0).norm();
    let na = [n.x, n.y, n.z];
    let nb = [-n.x, -n.y, -n.z];
    for &(p, uv, c) in &[(p0, uv0, c0), (p1, uv1, c1), (p2, uv2, c2), (p3, uv3, c3)] {
        m.positions.push([p.x, p.y, p.z]);
        m.normals.push(na);
        m.uvs.push(uv);
        m.colors.push(c);
    }
    m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    let b2 = m.positions.len() as u32;
    for &(p, uv, c) in &[(p0, uv0, c0), (p1, uv1, c1), (p2, uv2, c2), (p3, uv3, c3)] {
        m.positions.push([p.x, p.y, p.z]);
        m.normals.push(nb);
        m.uvs.push(uv);
        m.colors.push(c);
    }
    m.indices.extend_from_slice(&[b2, b2 + 2, b2 + 1, b2, b2 + 3, b2 + 2]);
}

/// Crescent slash blade mesh (<240 tris, double-sided, serrated Sakuga crest, hot leading edge + soft tail fade).
pub fn make_vfx_mesh_slash(params: &[String], t: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 1.35).clamp(0.1, 20.0);
    let w = param_f(params, &["w", "width"], r * 0.42).clamp(0.03, 10.0);
    let arc_deg = param_f(params, &["arc", "angle"], 175.0).clamp(30.0, 340.0);
    let thickness = param_f(params, &["thick", "h"], w * 0.18).clamp(0.01, 2.0);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 1.8);
    let segs = param_f(params, &["seg", "segs"], 24.0).round().clamp(8.0, 36.0) as usize;

    let mut m = Mesh::new();
    let half_arc = arc_deg.to_radians() * 0.5;
    let u_off = t * uv_scroll;
    for i in 0..segs {
        let f0 = i as f32 / segs as f32;
        let f1 = (i + 1) as f32 / segs as f32;
        let a0 = -half_arc + f0 * 2.0 * half_arc;
        let a1 = -half_arc + f1 * 2.0 * half_arc;
        // Sharp asymmetric crescent taper: sweeping narrow tail -> bold leading blade tip
        let tp0 = (f0 * PI).sin().powf(0.55) * (0.45 + 0.55 * f0.sqrt());
        let tp1 = (f1 * PI).sin().powf(0.55) * (0.45 + 0.55 * f1.sqrt());
        let tip_fade0 = ((f0 / 0.14).min(1.0) * ((1.0 - f0) / 0.12).min(1.0)).clamp(0.0, 1.0);
        let tip_fade1 = ((f1 / 0.14).min(1.0) * ((1.0 - f1) / 0.12).min(1.0)).clamp(0.0, 1.0);
        // Subtle serrated outer shock crest
        let jag0 = 1.0 + (f0 * 18.0 + t * 9.0).sin() * 0.028 * tp0;
        let jag1 = 1.0 + (f1 * 18.0 + t * 9.0).sin() * 0.028 * tp1;
        let ro0 = r * jag0;
        let ri0 = (r - w * tp0).max(0.02);
        let ro1 = r * jag1;
        let ri1 = (r - w * tp1).max(0.02);
        let y_mid0 = thickness * tp0;
        let y_mid1 = thickness * tp1;
        let outer0 = Vec3::new(a0.sin() * ro0, 0.0, a0.cos() * ro0);
        let inner0 = Vec3::new(a0.sin() * ri0, y_mid0, a0.cos() * ri0);
        let outer1 = Vec3::new(a1.sin() * ro1, 0.0, a1.cos() * ro1);
        let inner1 = Vec3::new(a1.sin() * ri1, y_mid1, a1.cos() * ri1);
        let c_in0 = [0.68, 0.68, 0.68, tip_fade0 * 0.35];
        let c_out0 = [1.45, 1.45, 1.45, tip_fade0];
        let c_out1 = [1.45, 1.45, 1.45, tip_fade1];
        let c_in1 = [0.68, 0.68, 0.68, tip_fade1 * 0.35];
        push_double_sided_quad_rgba(
            &mut m,
            inner0, outer0, outer1, inner1,
            [f0 + u_off, 0.0], [f0 + u_off, 1.0], [f1 + u_off, 1.0], [f1 + u_off, 0.0],
            c_in0, c_out0, c_out1, c_in1,
        );
    }
    m.compute_smooth_normals();
    m
}

/// Mach shock cone / spiral tornado funnel (<320 tris, double-sided, spiral twist UVs & soft end fades).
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
        // Soft opacity fade at entry nose and trailing skirt
        let a0 = ((v0 / 0.18).min(1.0) * ((1.0 - v0) / 0.28).min(1.0)).clamp(0.0, 1.0);
        let a1 = ((v1 / 0.18).min(1.0) * ((1.0 - v1) / 0.28).min(1.0)).clamp(0.0, 1.0);
        let hot0 = 1.25 - v0 * 0.35;
        let hot1 = 1.25 - v1 * 0.35;
        let c0 = [hot0, hot0, hot0, a0];
        let c1 = [hot1, hot1, hot1, a1];
        for si in 0..segs {
            let u0 = si as f32 / segs as f32;
            let u1 = (si + 1) as f32 / segs as f32;
            let a00 = u0 * 2.0 * PI + tw0;
            let a10 = u1 * 2.0 * PI + tw0;
            let a01 = u0 * 2.0 * PI + tw1;
            let a11 = u1 * 2.0 * PI + tw1;
            let p00 = Vec3::new(a00.cos() * rad0, a00.sin() * rad0, z0);
            let p10 = Vec3::new(a10.cos() * rad0, a10.sin() * rad0, z0);
            let p11 = Vec3::new(a11.cos() * rad1, a11.sin() * rad1, z1);
            let p01 = Vec3::new(a01.cos() * rad1, a01.sin() * rad1, z1);
            push_double_sided_quad_rgba(
                &mut m,
                p00, p10, p11, p01,
                [u0 * 2.0, v0 + v_off], [u1 * 2.0, v0 + v_off],
                [u1 * 2.0, v1 + v_off], [u0 * 2.0, v1 + v_off],
                c0, c0, c1, c1,
            );
        }
    }
    m.compute_smooth_normals();
    m
}

/// Domain Expansion double-sided hemisphere dome (<320 tris, inward + outward normals + UV scroll + ground skirt fade).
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
        let a0 = (0.35 + (v0 / 0.25).min(1.0) * 0.65).clamp(0.0, 1.0);
        let a1 = (0.35 + (v1 / 0.25).min(1.0) * 0.65).clamp(0.0, 1.0);
        let c0 = [1.15 - v0 * 0.2, 1.15 - v0 * 0.2, 1.15 - v0 * 0.2, a0];
        let c1 = [1.15 - v1 * 0.2, 1.15 - v1 * 0.2, 1.15 - v1 * 0.2, a1];
        for si in 0..segs {
            let u0 = si as f32 / segs as f32;
            let u1 = (si + 1) as f32 / segs as f32;
            let th0 = u0 * 2.0 * PI;
            let th1 = u1 * 2.0 * PI;
            let p00 = Vec3::new(th0.cos() * rr0, y0, th0.sin() * rr0);
            let p10 = Vec3::new(th1.cos() * rr0, y0, th1.sin() * rr0);
            let p11 = Vec3::new(th1.cos() * rr1, y1, th1.sin() * rr1);
            let p01 = Vec3::new(th0.cos() * rr1, y1, th0.sin() * rr1);
            push_double_sided_quad_rgba(
                &mut m,
                p00, p10, p11, p01,
                [u0 * 2.0 + u_off, v0], [u1 * 2.0 + u_off, v0],
                [u1 * 2.0 + u_off, v1], [u0 * 2.0 + u_off, v1],
                c0, c0, c1, c1,
            );
        }
    }
    m.compute_smooth_normals();
    m
}

/// AAA Dual-Shell Vertical Energy Pillar / Awakening Column (`vfx_pillar r=0.65 h=3.8 twist=1.8`).
pub fn make_vfx_pillar(params: &[String], t: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 0.65).clamp(0.05, 20.0);
    let h = param_f(params, &["h", "height", "len"], 3.8).clamp(0.2, 50.0);
    let twist = param_f(params, &["twist", "spiral"], 1.8);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 2.4);
    let segs = param_f(params, &["seg", "segs"], 16.0).round().clamp(8.0, 28.0) as usize;
    let rings = 10usize;

    let mut m = Mesh::new();
    let v_off = -t * uv_scroll;
    // Shell 0: tight hot inner core; Shell 1: wider flared twisting outer aura (tapers smoothly to 0 at top!)
    for &(rad_mul, tw_mul, hot, alpha_mul) in &[(0.40f32, 0.35f32, 1.15f32, 0.78f32), (1.0f32, 1.0f32, 0.58f32, 0.42f32)] {
        let spin = t * twist * tw_mul * 1.6;
        for ri in 0..rings {
            let v0 = ri as f32 / rings as f32;
            let v1 = (ri + 1) as f32 / rings as f32;
            // Flared ground base + smooth inward flame taper at top (zero hard horizontal cylinder cutoff!)
            let flare0 = (1.0 + (1.0 - v0).powf(2.6) * 0.45) * (1.0 - v0.powf(2.6) * 0.52);
            let flare1 = (1.0 + (1.0 - v1).powf(2.6) * 0.45) * (1.0 - v1.powf(2.6) * 0.52);
            let rad0 = r * rad_mul * flare0;
            let rad1 = r * rad_mul * flare1;
            let y0 = v0 * h;
            let y1 = v1 * h;
            let tw0 = v0 * twist * tw_mul + spin;
            let tw1 = v1 * twist * tw_mul + spin;
            let top_fade0 = ((1.0 - v0) / 0.42).clamp(0.0, 1.0);
            let top_fade1 = ((1.0 - v1) / 0.42).clamp(0.0, 1.0);
            let a0 = ((v0 / 0.08).min(1.0) * top_fade0 * top_fade0).clamp(0.0, 1.0) * alpha_mul;
            let a1 = ((v1 / 0.08).min(1.0) * top_fade1 * top_fade1).clamp(0.0, 1.0) * alpha_mul;
            let c0 = [hot, hot, hot, a0];
            let c1 = [hot, hot, hot, a1];
            for si in 0..segs {
                let u0 = si as f32 / segs as f32;
                let u1 = (si + 1) as f32 / segs as f32;
                let th00 = u0 * 2.0 * PI + tw0;
                let th10 = u1 * 2.0 * PI + tw0;
                let th01 = u0 * 2.0 * PI + tw1;
                let th11 = u1 * 2.0 * PI + tw1;
                let p00 = Vec3::new(th00.cos() * rad0, y0, th00.sin() * rad0);
                let p10 = Vec3::new(th10.cos() * rad0, y0, th10.sin() * rad0);
                let p11 = Vec3::new(th11.cos() * rad1, y1, th11.sin() * rad1);
                let p01 = Vec3::new(th01.cos() * rad1, y1, th01.sin() * rad1);
                push_double_sided_quad_rgba(
                    &mut m,
                    p00, p10, p11, p01,
                    [u0 * 2.0, v0 + v_off], [u1 * 2.0, v0 + v_off],
                    [u1 * 2.0, v1 + v_off], [u0 * 2.0, v1 + v_off],
                    c0, c0, c1, c1,
                );
            }
        }
    }
    m.compute_smooth_normals();
    m
}

/// Apply live UV scroll + Sakuga alpha erosion to any VFX mesh (including imported Blender meshes).
pub fn apply_vfx_uv_and_erosion(m: &mut Mesh, uv_scroll: f32, erode: f32, t: f32) {
    let shift = t * uv_scroll;
    if shift.abs() > 1e-5 {
        for uv in &mut m.uvs {
            uv[0] += shift;
        }
    }
    let er = erode.clamp(0.0, 1.0);
    if er > 1e-4 {
        if m.colors.len() != m.positions.len() {
            m.colors = vec![[1.0, 1.0, 1.0, 1.0]; m.positions.len()];
        }
        for i in 0..m.positions.len() {
            let uv = m.uvs.get(i).copied().unwrap_or([0.5, 0.5]);
            let p = m.positions[i];
            // Deterministic procedural edge noise for crisp anime dissolve/erosion mask
            let n = ((p[0] * 7.3 + uv[0] * 11.0).sin() * (p[1] * 6.1 + uv[1] * 9.0).cos() * 0.5 + 0.5).clamp(0.0, 1.0);
            let mask = (1.0 - uv[0].rem_euclid(1.0) * 0.35) * (0.55 + 0.45 * n);
            let edge = ((mask - er) / 0.14).clamp(0.0, 1.0);
            m.colors[i][3] *= edge * edge * (3.0 - 2.0 * edge);
        }
    }
}

/// Razor-sharp curved anime crescent blade (`vfx_crescent r=1.8 w=0.55 arc=210 uv_scroll=2.0 erode=0.0`).
/// Longitudinal UV: `u = 0..1` tail->tip (+ `uv_scroll*t`), `v = 0..1` inner horn -> outer razor edge.
pub fn make_vfx_crescent(params: &[String], t: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 1.8).clamp(0.15, 25.0);
    let w = param_f(params, &["w", "width"], r * 0.36).clamp(0.03, 12.0);
    let arc_deg = param_f(params, &["arc", "angle"], 205.0).clamp(40.0, 330.0);
    let camber = param_f(params, &["camber", "thick", "h"], w * 0.22).clamp(0.0, 3.0);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 2.0);
    let erode = param_f(params, &["erode", "alpha_cut", "dissolve"], 0.0);
    let segs = param_f(params, &["seg", "segs"], 28.0).round().clamp(10.0, 48.0) as usize;

    let mut m = Mesh::new();
    let half_arc = arc_deg.to_radians() * 0.5;
    let u_off = t * uv_scroll;
    for i in 0..segs {
        let f0 = i as f32 / segs as f32;
        let f1 = (i + 1) as f32 / segs as f32;
        let a0 = -half_arc + f0 * 2.0 * half_arc;
        let a1 = -half_arc + f1 * 2.0 * half_arc;
        // Sharp pointed crescent horns at both ends (sin^0.75) with deeper inner bite
        let env0 = (f0 * PI).sin().powf(0.75);
        let env1 = (f1 * PI).sin().powf(0.75);
        let ro0 = r;
        let rm0 = r - w * 0.38 * env0;
        let ri0 = (r - w * env0).max(0.02);
        let ro1 = r;
        let rm1 = r - w * 0.38 * env1;
        let ri1 = (r - w * env1).max(0.02);

        let p_in0 = Vec3::new(a0.sin() * ri0, 0.0, a0.cos() * ri0);
        let p_mid0 = Vec3::new(a0.sin() * rm0, camber * env0, a0.cos() * rm0);
        let p_out0 = Vec3::new(a0.sin() * ro0, 0.0, a0.cos() * ro0);
        let p_in1 = Vec3::new(a1.sin() * ri1, 0.0, a1.cos() * ri1);
        let p_mid1 = Vec3::new(a1.sin() * rm1, camber * env1, a1.cos() * rm1);
        let p_out1 = Vec3::new(a1.sin() * ro1, 0.0, a1.cos() * ro1);

        let fade0 = env0.powf(0.6).clamp(0.0, 1.0);
        let fade1 = env1.powf(0.6).clamp(0.0, 1.0);
        let c_in0 = [0.55, 0.55, 0.55, fade0 * 0.15];
        let c_mid0 = [1.55, 1.55, 1.55, fade0];
        let c_out0 = [1.25, 1.25, 1.25, fade0 * 0.85];
        let c_in1 = [0.55, 0.55, 0.55, fade1 * 0.15];
        let c_mid1 = [1.55, 1.55, 1.55, fade1];
        let c_out1 = [1.25, 1.25, 1.25, fade1 * 0.85];

        push_double_sided_quad_rgba(
            &mut m, p_in0, p_mid0, p_mid1, p_in1,
            [f0 + u_off, 0.0], [f0 + u_off, 0.5], [f1 + u_off, 0.5], [f1 + u_off, 0.0],
            c_in0, c_mid0, c_mid1, c_in1,
        );
        push_double_sided_quad_rgba(
            &mut m, p_mid0, p_out0, p_out1, p_mid1,
            [f0 + u_off, 0.5], [f0 + u_off, 1.0], [f1 + u_off, 1.0], [f1 + u_off, 0.5],
            c_mid0, c_out0, c_out1, c_mid1,
        );
    }
    if erode > 1e-4 {
        apply_vfx_uv_and_erosion(&mut m, 0.0, erode, t);
    }
    m.compute_smooth_normals();
    m
}

/// Multi-band vertical anime tornado funnel with ascending spiral ribbons & longitudinal 0..1 UVs.
pub fn make_vfx_tornado(params: &[String], t: f32) -> Mesh {
    let r0 = param_f(params, &["r0", "base", "r_bot"], 0.35).clamp(0.05, 15.0);
    let r1 = param_f(params, &["r1", "r", "rad", "radius"], 1.85).clamp(0.1, 30.0);
    let h = param_f(params, &["h", "height"], 4.2).clamp(0.3, 40.0);
    let twist = param_f(params, &["twist", "turns"], 2.4);
    let uv_scroll = param_f(params, &["uv_scroll", "tex_speed", "scroll"], 2.4);
    let erode = param_f(params, &["erode", "alpha_cut", "dissolve"], 0.0);
    let segs = param_f(params, &["seg", "segs"], 20.0).round().clamp(10.0, 32.0) as usize;
    let rings = param_f(params, &["rings"], 10.0).round().clamp(4.0, 18.0) as usize;

    let mut m = Mesh::new();
    let u_off = t * uv_scroll;
    let spin = t * 4.5;
    // Inner funnel core (vertical Y axis, expanding exponentially upward with organic sway)
    for ri in 0..rings {
        let v0 = ri as f32 / rings as f32;
        let v1 = (ri + 1) as f32 / rings as f32;
        let rad0 = r0 + (r1 - r0) * v0.powf(1.35);
        let rad1 = r0 + (r1 - r0) * v1.powf(1.35);
        let y0 = v0 * h;
        let y1 = v1 * h;
        let sway0 = (v0 * PI * 2.0 + spin * 0.4).sin() * 0.08 * r1 * v0;
        let sway1 = (v1 * PI * 2.0 + spin * 0.4).sin() * 0.08 * r1 * v1;
        let tw0 = v0 * twist * 2.0 * PI + spin;
        let tw1 = v1 * twist * 2.0 * PI + spin;
        let a0 = ((v0 / 0.14).min(1.0) * ((1.0 - v0) / 0.22).min(1.0)).clamp(0.0, 1.0);
        let a1 = ((v1 / 0.14).min(1.0) * ((1.0 - v1) / 0.22).min(1.0)).clamp(0.0, 1.0);
        let c0 = [1.2 - v0 * 0.2, 1.2 - v0 * 0.2, 1.2 - v0 * 0.2, a0 * 0.85];
        let c1 = [1.2 - v1 * 0.2, 1.2 - v1 * 0.2, 1.2 - v1 * 0.2, a1 * 0.85];
        for si in 0..segs {
            let s0 = si as f32 / segs as f32;
            let s1 = (si + 1) as f32 / segs as f32;
            let a00 = s0 * 2.0 * PI + tw0;
            let a10 = s1 * 2.0 * PI + tw0;
            let a01 = s0 * 2.0 * PI + tw1;
            let a11 = s1 * 2.0 * PI + tw1;
            let p00 = Vec3::new(a00.cos() * rad0 + sway0, y0, a00.sin() * rad0);
            let p10 = Vec3::new(a10.cos() * rad0 + sway0, y0, a10.sin() * rad0);
            let p11 = Vec3::new(a11.cos() * rad1 + sway1, y1, a11.sin() * rad1);
            let p01 = Vec3::new(a01.cos() * rad1 + sway1, y1, a01.sin() * rad1);
            push_double_sided_quad_rgba(
                &mut m, p00, p10, p11, p01,
                [v0 + u_off, s0], [v0 + u_off, s1], [v1 + u_off, s1], [v1 + u_off, s0],
                c0, c0, c1, c1,
            );
        }
    }
    // Two ascending outer anime wind-band ribbons with longitudinal 0..1 UV
    for band in 0..2 {
        let phase = band as f32 * PI;
        let bsegs = 28usize;
        let bw = (r1 * 0.16).max(0.08);
        for i in 0..bsegs {
            let f0 = i as f32 / bsegs as f32;
            let f1 = (i + 1) as f32 / bsegs as f32;
            let rr0 = (r0 + (r1 - r0) * f0.powf(1.2)) * 1.24;
            let rr1 = (r0 + (r1 - r0) * f1.powf(1.2)) * 1.24;
            let ang0 = f0 * twist * 2.0 * PI + spin * 1.25 + phase;
            let ang1 = f1 * twist * 2.0 * PI + spin * 1.25 + phase;
            let w0 = bw * (f0 * PI).sin().powf(0.5);
            let w1 = bw * (f1 * PI).sin().powf(0.5);
            let y0 = f0 * h;
            let y1 = f1 * h;
            let p0b = Vec3::new(ang0.cos() * rr0, (y0 - w0).max(0.0), ang0.sin() * rr0);
            let p0t = Vec3::new(ang0.cos() * rr0, y0 + w0, ang0.sin() * rr0);
            let p1t = Vec3::new(ang1.cos() * rr1, y1 + w1, ang1.sin() * rr1);
            let p1b = Vec3::new(ang1.cos() * rr1, (y1 - w1).max(0.0), ang1.sin() * rr1);
            let a0 = (f0 * PI).sin().clamp(0.0, 1.0);
            let a1 = (f1 * PI).sin().clamp(0.0, 1.0);
            let c0 = [1.45, 1.45, 1.45, a0];
            let c1 = [1.45, 1.45, 1.45, a1];
            push_double_sided_quad_rgba(
                &mut m, p0b, p0t, p1t, p1b,
                [f0 + u_off, 0.0], [f0 + u_off, 1.0], [f1 + u_off, 1.0], [f1 + u_off, 0.0],
                c0, c0, c1, c1,
            );
        }
    }
    if erode > 1e-4 {
        apply_vfx_uv_and_erosion(&mut m, 0.0, erode, t);
    }
    m.compute_smooth_normals();
    m
}

/// Radial impact crater rim + depressed blast basin with radial longitudinal 0..1 UVs (`vfx_crater r=2.6 rim=0.45 depth=0.35`).
pub fn make_vfx_crater(params: &[String], t: f32, t0: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 2.5).clamp(0.25, 40.0);
    let rim_h = param_f(params, &["rim", "h", "height"], r * 0.18).clamp(0.02, 8.0);
    let depth = param_f(params, &["depth", "d"], r * 0.12).clamp(0.0, 6.0);
    let segs = param_f(params, &["seg", "segs"], 24.0).round().clamp(10.0, 48.0) as usize;
    let seed = param_f(params, &["seed"], 31.0).round() as u32;
    let dt = (t - t0).max(0.0);
    let pop = (1.0 - (-dt * 18.0).exp()).clamp(0.15, 1.0);

    let mut m = Mesh::new();
    // 4 concentric radial rings: center(0) -> inner basin(0.42) -> jagged uplifted rim(0.76) -> outer skirt(1.0)
    let r_fracs = [0.0f32, 0.42, 0.76, 1.0];
    let y_prof = [-depth * pop, -depth * 0.45 * pop, rim_h * pop, 0.01];
    let mut ring_pts: Vec<Vec<Vec3>> = Vec::with_capacity(4);
    for (ri, (&rf, &yp)) in r_fracs.iter().zip(y_prof.iter()).enumerate() {
        let mut pts = Vec::with_capacity(segs + 1);
        for si in 0..=segs {
            let k = si % segs;
            let ang = (k as f32 / segs as f32) * 2.0 * PI;
            let s = seed.wrapping_mul(1664525).wrapping_add((k as u32) * 97 + (ri as u32) * 313);
            let jag_r = if ri == 0 { 1.0 } else { 0.88 + hash_f(s + 1) * 0.26 };
            let jag_y = if ri == 2 { 0.70 + hash_f(s + 2) * 0.65 } else { 1.0 };
            let rad = r * rf * jag_r;
            pts.push(Vec3::new(ang.cos() * rad, yp * jag_y, ang.sin() * rad));
        }
        ring_pts.push(pts);
    }
    for ri in 0..3 {
        let u0 = r_fracs[ri];
        let u1 = r_fracs[ri + 1];
        let c0 = if ri == 0 { [1.35, 1.1, 0.9, 1.0] } else { [0.85, 0.85, 0.85, 1.0] };
        let c1 = if ri == 2 { [0.55, 0.55, 0.55, 0.0] } else { [0.95, 0.95, 0.95, 1.0] };
        for si in 0..segs {
            let v0 = si as f32 / segs as f32;
            let v1 = (si + 1) as f32 / segs as f32;
            let p00 = ring_pts[ri][si];
            let p01 = ring_pts[ri][si + 1];
            let p11 = ring_pts[ri + 1][si + 1];
            let p10 = ring_pts[ri + 1][si];
            push_double_sided_quad_rgba(
                &mut m, p00, p01, p11, p10,
                [u0, v0], [u0, v1], [u1, v1], [u1, v0],
                c0, c0, c1, c1,
            );
        }
    }
    m.compute_smooth_normals();
    m
}

/// Ring of uplifted angular impact slabs + flying ground rubble (`vfx_ground_debris r=2.0 count=14 size=0.32`).
pub fn make_vfx_ground_debris(params: &[String], t: f32, t0: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 2.0).clamp(0.2, 40.0);
    let count = param_f(params, &["count", "n"], 14.0).round().clamp(4.0, 32.0) as u32;
    let sz = param_f(params, &["size", "s"], 0.30).clamp(0.05, 4.0);
    let seed = param_f(params, &["seed"], 73.0).round() as u32;
    let dt = (t - t0).max(0.0);
    let pop = (1.0 - (-dt * 16.0).exp()).clamp(0.1, 1.0);

    // 1. Ring of jagged tilted ground-lip rock slabs (anchored around crater rim)
    let mut out = Mesh::new();
    let base_ico = super::primitives::make_icosahedron(0.60, 0);
    for i in 0..count {
        let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1013904223));
        let ang = (i as f32 / count as f32) * 2.0 * PI + (hash_f(s + 1) - 0.5) * 0.25;
        let rad = r * (0.78 + hash_f(s + 2) * 0.36);
        let sx = sz * (0.95 + hash_f(s + 3) * 0.75);
        let sy = sz * (0.42 + hash_f(s + 4) * 0.45) * pop;
        let szz = sz * (0.85 + hash_f(s + 5) * 0.65);
        let tilt_out = (26.0 + hash_f(s + 6) * 28.0) * pop;
        let yaw = -ang.to_degrees() + 90.0;
        let rot_m = Mat4::from_trs([ang.cos() * rad, sy * 0.32, ang.sin() * rad], [tilt_out, yaw, 0.0], [sx, sy, szz]);
        let shade = 0.72 + hash_f(s + 7) * 0.35;
        for tri in base_ico.indices.chunks_exact(3) {
            let mut wpts = [Vec3::ZERO; 3];
            let mut uvs = [[0.0f32; 2]; 3];
            for k in 0..3 {
                let vi = tri[k] as usize;
                let p = base_ico.positions[vi];
                let chip = 0.74 + hash_f(s.wrapping_add(vi as u32 * 41 + 17)) * 0.48;
                wpts[k] = rot_m.transform_point(Vec3::new(p[0] * chip, p[1] * chip, p[2] * chip));
                uvs[k] = base_ico.uvs[vi];
            }
            let fn_v = (wpts[1] - wpts[0]).cross(wpts[2] - wpts[0]).norm();
            let b = out.positions.len() as u32;
            for k in 0..3 {
                out.positions.push([wpts[k].x, wpts[k].y, wpts[k].z]);
                out.normals.push([fn_v.x, fn_v.y, fn_v.z]);
                out.uvs.push(uvs[k]);
                out.colors.push([shade, shade, shade, 1.0]);
            }
            out.indices.extend_from_slice(&[b, b + 1, b + 2]);
        }
    }
    // 2. Add airborne bouncing rubble chunks from make_vfx_debris for kinetic burst
    let flying = make_vfx_debris(params, t, t0);
    out.merge(&flying);
    out
}

/// Generic `vfx_mesh` dispatcher (`shape=slash|crescent|cone|funnel|tornado|dome|crater|ground_debris|pillar`).
pub fn make_vfx_mesh(params: &[String], t: f32) -> Mesh {
    let mut m = match param_s(params, &["shape", "type", "mesh"]).unwrap_or("slash").to_lowercase().as_str() {
        "crescent" => make_vfx_crescent(params, t),
        "tornado" => make_vfx_tornado(params, t),
        "cone" | "mach" | "funnel" | "vortex" => make_vfx_vortex_cone(params, t),
        "dome" | "domain" | "hemisphere" => make_vfx_fractured_dome(params, t),
        "crater" => make_vfx_crater(params, t, 0.0),
        "ground_debris" | "rubble" => make_vfx_ground_debris(params, t, 0.0),
        "pillar" | "column" | "beam_pillar" => make_vfx_pillar(params, t),
        _ => make_vfx_mesh_slash(params, t),
    };
    let erode = param_f(params, &["erode", "alpha_cut", "dissolve"], 0.0);
    if erode > 1e-4 {
        apply_vfx_uv_and_erosion(&mut m, 0.0, erode, t);
    }
    m
}

/// Parabolic flying angular fractured rock shards (`vfx_debris count=10 r=1.5 speed=4.0 size=0.18`).
pub fn make_vfx_debris(params: &[String], t: f32, t0: f32) -> Mesh {
    let count = param_f(params, &["count", "n"], 10.0).round().clamp(2.0, 28.0) as u32;
    let r0 = param_f(params, &["r", "rad", "radius"], 0.65).clamp(0.05, 25.0);
    let speed = param_f(params, &["speed", "spd"], 3.6).clamp(0.2, 40.0);
    let grav = param_f(params, &["gravity", "g"], 11.5).clamp(0.5, 60.0);
    let base_sz = param_f(params, &["size", "s"], 0.16).clamp(0.03, 4.0);
    let seed = param_f(params, &["seed"], 42.0).round() as u32;
    let dt = (t - t0).max(0.0);

    let mut out = Mesh::new();
    // Base faceted icosahedron chunk (chipped differently per shard -> real fractured rocks, zero plain cubes!)
    let base_ico = super::primitives::make_icosahedron(0.62, 0);
    for i in 0..count {
        let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1013904223));
        let ang = (i as f32 / count as f32) * 2.0 * PI + (hash_f(s + 1) - 0.5) * 0.45;
        let radial_spd = speed * (0.45 + hash_f(s + 2) * 0.75);
        let vy = speed * (0.75 + hash_f(s + 3) * 0.65);
        let sz = base_sz * (0.55 + hash_f(s + 4) * 0.95);
        let rad = r0 * (0.35 + hash_f(s + 5) * 0.65) + radial_spd * dt;
        let y0 = sz * 0.45;
        let raw_y = y0 + vy * dt - 0.5 * grav * dt * dt;
        // True parabolic multi-bounce floor reflection with restitution damping
        let floor_y = sz * 0.35;
        let y = if raw_y < floor_y {
            let disc = (vy * vy + 2.0 * grav * (y0 - floor_y)).max(0.0);
            let t_hit = ((vy + disc.sqrt()) / grav).clamp(0.0, dt);
            let v_hit = (vy - grav * t_hit).abs();
            let mut rem = (dt - t_hit).max(0.0);
            let mut v_b = v_hit * 0.38;
            let mut by = floor_y;
            for _ in 0..4 {
                if v_b < 0.05 { break; }
                let t_air = 2.0 * v_b / grav;
                if rem <= t_air {
                    by = (floor_y + v_b * rem - 0.5 * grav * rem * rem).max(floor_y);
                    break;
                }
                rem -= t_air;
                v_b *= 0.38;
            }
            by
        } else {
            raw_y
        };
        let px = ang.cos() * rad;
        let pz = ang.sin() * rad;
        let rx_deg = hash_f(s + 6) * 360.0 + dt * (220.0 + hash_f(s + 7) * 260.0);
        let ry_deg = hash_f(s + 8) * 360.0 + dt * (180.0 + hash_f(s + 9) * 260.0);
        let rz_deg = hash_f(s + 11) * 360.0 + dt * (140.0 + hash_f(s + 12) * 180.0);
        let sx = sz * (0.85 + hash_f(s + 13) * 0.55);
        let sy = sz * (0.52 + hash_f(s + 10) * 0.55);
        let szz = sz * (0.78 + hash_f(s + 14) * 0.52);
        let rot_m = Mat4::from_trs([px, y, pz], [rx_deg, ry_deg, rz_deg], [sx, sy, szz]);
        let shade = 0.78 + hash_f(s + 15) * 0.36;
        // Build flat-faceted fractured rock triangles
        for tri in base_ico.indices.chunks_exact(3) {
            let mut wpts = [Vec3::ZERO; 3];
            let mut uvs = [[0.0f32; 2]; 3];
            for k in 0..3 {
                let vi = tri[k] as usize;
                let p = base_ico.positions[vi];
                // Deterministic vertex chipping per rock seed for craggy jagged silhouettes
                let chip = 0.72 + hash_f(s.wrapping_add(vi as u32 * 53 + 29)) * 0.54;
                let lp = Vec3::new(p[0] * chip, p[1] * chip, p[2] * chip);
                wpts[k] = rot_m.transform_point(lp);
                uvs[k] = base_ico.uvs[vi];
            }
            let fn_v = (wpts[1] - wpts[0]).cross(wpts[2] - wpts[0]).norm();
            let b = out.positions.len() as u32;
            for k in 0..3 {
                out.positions.push([wpts[k].x, wpts[k].y, wpts[k].z]);
                out.normals.push([fn_v.x, fn_v.y, fn_v.z]);
                out.uvs.push(uvs[k]);
                out.colors.push([shade, shade, shade, 1.0]);
            }
            out.indices.extend_from_slice(&[b, b + 1, b + 2]);
        }
    }
    out
}

/// Branched radial jagged ground fracture star with hot core & forked fissures resting on y=0.018.
pub fn make_vfx_ground_crack(params: &[String], t: f32, t0: f32) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 2.0).clamp(0.15, 40.0);
    let inner_r = param_f(params, &["inner_r", "r0", "inner"], 0.0).clamp(0.0, (r - 0.1).max(0.0));
    let spokes = param_f(params, &["spokes", "count", "n"], 9.0).round().clamp(4.0, 18.0) as u32;
    let width = param_f(params, &["w", "width"], r * 0.068).clamp(0.01, 1.5);
    let seed = param_f(params, &["seed"], 17.0).round() as u32;
    let dt = (t - t0).max(0.0);
    let grow = (1.0 - (-dt * 12.0).exp()).clamp(0.15, 1.0);

    let mut m = Mesh::new();
    let y = 0.018f32;
    let mut emit_fissure = |start: Vec3, base_ang: f32, len: f32, w0: f32, segs: usize, fseed: u32, hot_start: f32| {
        let mut prev_l = start;
        let mut prev_r = start;
        let mut prev_c = [hot_start, hot_start, hot_start, 1.0];
        let mut prev_u = 0.0f32;
        for k in 1..=segs {
            let u = k as f32 / segs as f32;
            let jag = (hash_f(fseed + k as u32 * 31) - 0.5) * 0.34 * u;
            let ang = base_ang + jag;
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let perp = Vec3::new(-dir.z, 0.0, dir.x);
            let w_k = w0 * (1.0 - u * 0.90);
            let center = start + dir * (len * u);
            let cur_l = center - perp * w_k;
            let cur_r = center + perp * w_k;
            let hot = (hot_start * (1.0 - u * 0.62)).max(0.35);
            let a_k = (1.0 - u.powf(1.8)).max(0.0);
            let cur_c = [hot, hot, hot, a_k];
            push_double_sided_quad_rgba(
                &mut m,
                prev_l, prev_r, cur_r, cur_l,
                [0.0, prev_u], [1.0, prev_u], [1.0, u], [0.0, u],
                prev_c, prev_c, cur_c, cur_c,
            );
            prev_l = cur_l;
            prev_r = cur_r;
            prev_c = cur_c;
            prev_u = u;
        }
    };

    let span_r = (r - inner_r).max(0.15);
    for i in 0..spokes {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223));
        let base_ang = (i as f32 / spokes as f32) * 2.0 * PI + (hash_f(s + 1) - 0.5) * 0.35;
        let len = span_r * (0.58 + hash_f(s + 2) * 0.48) * grow;
        let origin = Vec3::new(base_ang.cos() * inner_r, y, base_ang.sin() * inner_r);
        emit_fissure(origin, base_ang, len, width, 6, s, 1.45);
        // Secondary forked branch halfway down each primary crack!
        let fork_t = 0.38 + hash_f(s + 97) * 0.28;
        let fork_pt = origin + Vec3::new(base_ang.cos(), 0.0, base_ang.sin()) * (len * fork_t);
        let fork_sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        let fork_ang = base_ang + fork_sign * (0.38 + hash_f(s + 101) * 0.35);
        emit_fissure(fork_pt, fork_ang, len * 0.42, width * 0.56, 3, s + 211, 1.05);
    }
    m.compute_smooth_normals();
    m
}
