// Layer-1 Universal Parametric Architecture, Terrain-Cliff & Rock Generators (0 theme hardcodes)
// Provides: roof, stairs, wall_kit, bridge, cliff, rock — all grounded cleanly with outward CCW winding & UVs.

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::{ensure_outward_winding, Mesh};

#[inline]
fn hash3(x: i32, y: i32, z: i32, seed: u64) -> f32 {
    let mut h = (x as u64).wrapping_mul(374761393)
        ^ (y as u64).wrapping_mul(668265263)
        ^ (z as u64).wrapping_mul(2147483647)
        ^ seed.wrapping_mul(2654435761);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn value_noise3(p: Vec3, seed: u64) -> f32 {
    let ix = p.x.floor() as i32;
    let iy = p.y.floor() as i32;
    let iz = p.z.floor() as i32;
    let fx = p.x - ix as f32;
    let fy = p.y - iy as f32;
    let fz = p.z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let mut acc = 0.0f32;
    for dz in 0..=1 {
        let wz = if dz == 0 { 1.0 - uz } else { uz };
        for dy in 0..=1 {
            let wy = if dy == 0 { 1.0 - uy } else { uy };
            for dx in 0..=1 {
                let wx = if dx == 0 { 1.0 - ux } else { ux };
                acc += hash3(ix + dx, iy + dy, iz + dz, seed) * wx * wy * wz;
            }
        }
    }
    acc * 2.0 - 1.0
}

pub(super) fn fbm3(p: Vec3, seed: u64, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0f32, 0.5f32, 1.0f32, 0.0f32);
    for o in 0..octaves {
        sum += value_noise3(p * freq, seed.wrapping_add(o as u64 * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.05;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

pub(super) fn append_box_at(out: &mut Mesh, center: Vec3, size: Vec3, uv_scale: f32) {
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let hz = size.z * 0.5;
    let faces: [([Vec3; 4], Vec3, f32, f32); 6] = [
        ([Vec3::new(-hx, -hy, hz), Vec3::new(hx, -hy, hz), Vec3::new(hx, hy, hz), Vec3::new(-hx, hy, hz)], Vec3::new(0.0, 0.0, 1.0), size.x, size.y),
        ([Vec3::new(hx, -hy, -hz), Vec3::new(-hx, -hy, -hz), Vec3::new(-hx, hy, -hz), Vec3::new(hx, hy, -hz)], Vec3::new(0.0, 0.0, -1.0), size.x, size.y),
        ([Vec3::new(hx, -hy, hz), Vec3::new(hx, -hy, -hz), Vec3::new(hx, hy, -hz), Vec3::new(hx, hy, hz)], Vec3::new(1.0, 0.0, 0.0), size.z, size.y),
        ([Vec3::new(-hx, -hy, -hz), Vec3::new(-hx, -hy, hz), Vec3::new(-hx, hy, hz), Vec3::new(-hx, hy, -hz)], Vec3::new(-1.0, 0.0, 0.0), size.z, size.y),
        ([Vec3::new(-hx, hy, hz), Vec3::new(hx, hy, hz), Vec3::new(hx, hy, -hz), Vec3::new(-hx, hy, -hz)], Vec3::new(0.0, 1.0, 0.0), size.x, size.z),
        ([Vec3::new(-hx, -hy, -hz), Vec3::new(hx, -hy, -hz), Vec3::new(hx, -hy, hz), Vec3::new(-hx, -hy, hz)], Vec3::new(0.0, -1.0, 0.0), size.x, size.z),
    ];
    for (pts, n, uw, vh) in faces {
        let b = out.positions.len() as u32;
        let uvs = [[0.0, 0.0], [uw * uv_scale, 0.0], [uw * uv_scale, vh * uv_scale], [0.0, vh * uv_scale]];
        for k in 0..4 {
            out.push_vert(center + pts[k], n, Vec2::new(uvs[k][0], uvs[k][1]));
        }
        out.push_tri(b, b + 1, b + 2);
        out.push_tri(b, b + 2, b + 3);
    }
}

/// Parametric architectural roof (`style=gable|hip|curved|irimoya|pagoda|dome`).
/// Produces curved slopes, upturned corner eaves, ribbed roof-tile relief, soffit thickness & ridge beam.
#[derive(Clone, Debug)]
pub struct RoofParams {
    pub style: String,
    pub span: f32,
    pub depth: f32,
    pub height: f32,
    pub curve: f32,
    pub eaves: f32,
    pub tiles: u32,
    pub ridge: f32,
}

impl Default for RoofParams {
    fn default() -> Self {
        Self {
            style: "curved".into(),
            span: 6.0,
            depth: 4.5,
            height: 2.0,
            curve: 0.35,
            eaves: 0.45,
            tiles: 14,
            ridge: 0.22,
        }
    }
}

pub fn build_roof_mesh(p: &RoofParams) -> Mesh {
    let mut m = Mesh::new();
    let style = p.style.to_lowercase();
    let span = p.span.clamp(0.6, 40.0);
    let depth = p.depth.clamp(0.6, 40.0);
    let height = p.height.clamp(0.25, 20.0);
    let curve = p.curve.clamp(0.0, 1.2);
    let eaves = p.eaves.clamp(0.0, 2.0);
    let thick = (height * 0.075).clamp(0.06, 0.24);

    if style == "dome" {
        let seg_u = 28usize;
        let seg_v = 12usize;
        let rx = span * 0.5;
        let rz = depth * 0.5;
        for iv in 0..=seg_v {
            let fv = iv as f32 / seg_v as f32;
            let phi = fv * std::f32::consts::FRAC_PI_2;
            let y = phi.sin() * height;
            let rad_s = phi.cos();
            for iu in 0..=seg_u {
                let fu = iu as f32 / seg_u as f32;
                let ang = fu * TAU;
                let rib = if p.tiles > 0 { 1.0 + 0.015 * (ang * p.tiles as f32).cos().abs() } else { 1.0 };
                let x = ang.cos() * rx * rad_s * rib;
                let z = ang.sin() * rz * rad_s * rib;
                let n = Vec3::new(ang.cos() * rad_s, phi.sin().max(0.1), ang.sin() * rad_s).norm();
                m.push_vert(Vec3::new(x, y, z), n, Vec2::new(fu * 4.0, fv * 2.0));
            }
        }
        let stride = (seg_u + 1) as u32;
        for iv in 0..seg_v as u32 {
            for iu in 0..seg_u as u32 {
                let a = iv * stride + iu;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                m.push_tri(a, c, b);
                m.push_tri(b, c, d);
            }
        }
        if p.ridge > 0.01 {
            append_box_at(&mut m, Vec3::new(0.0, height + p.ridge * 0.4, 0.0), Vec3::new(p.ridge * 0.7, p.ridge * 0.9, p.ridge * 0.7), 1.0);
        }
        m.compute_autosmooth_normals(42.0);
        ensure_outward_winding(&mut m);
        return m;
    }

    let is_hip = matches!(style.as_str(), "hip" | "irimoya" | "pagoda" | "curved");
    let nx = (p.tiles.clamp(4, 36) as usize).max(8);
    let nz = 10usize;
    let hx = span * 0.5 + eaves;
    let hz = depth * 0.5 + eaves;
    let ridge_half_x = if style == "pagoda" {
        (span * 0.14).max(0.15)
    } else if style == "irimoya" {
        span * 0.28
    } else if is_hip {
        (span * 0.5 - depth * 0.35).max(0.15)
    } else {
        hx
    };

    let eval_surface = |fx: f32, fz: f32, top: bool| -> Vec3 {
        let sx = (fx * 2.0 - 1.0) * hx;
        let sz = (fz * 2.0 - 1.0) * hz;
        let ax = sx.abs();
        let az = sz.abs();
        let t_z = (az / hz).clamp(0.0, 1.0);
        let t_x = if is_hip && ax > ridge_half_x {
            ((ax - ridge_half_x) / (hx - ridge_half_x).max(0.1)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = t_z.max(t_x);
        // Concave architectural droop + upturned corner eaves
        let droop = (1.0 - t) - curve * (t * (1.0 - t) * 1.65);
        let corner_lift = if matches!(style.as_str(), "curved" | "irimoya" | "pagoda") {
            let corner_f = (t_x * t_z).powf(1.2) + (t.powi(3) * (ax / hx).powi(2) * 0.55);
            eaves * 0.65 * corner_f.clamp(0.0, 1.4)
        } else {
            0.0
        };
        // Subtle corrugated tile rib relief on top skin
        let tile_rib = if top && p.tiles > 0 {
            let wave = (fx * p.tiles as f32 * TAU).cos();
            0.018 * (0.5 + 0.5 * wave) * (1.0 - (1.0 - t).powi(4) * 0.5)
        } else {
            0.0
        };
        let y = (droop.max(0.0) * height + corner_lift + tile_rib) - if top { 0.0 } else { thick };
        Vec3::new(sx, y, sz)
    };

    let build_skin = |out: &mut Mesh, top: bool| {
        let base = out.positions.len() as u32;
        for iz in 0..=nz {
            let fz = iz as f32 / nz as f32;
            for ix in 0..=nx {
                let fx = ix as f32 / nx as f32;
                let pos = eval_surface(fx, fz, top);
                let n = if top { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, -1.0, 0.0) };
                out.push_vert(pos, n, Vec2::new(fx * span * 0.5, fz * depth * 0.5));
            }
        }
        let stride = (nx + 1) as u32;
        for iz in 0..nz as u32 {
            for ix in 0..nx as u32 {
                let a = base + iz * stride + ix;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                if top {
                    out.push_tri(a, c, b);
                    out.push_tri(b, c, d);
                } else {
                    out.push_tri(a, b, c);
                    out.push_tri(b, d, c);
                }
            }
        }
        base
    };

    let top_base = build_skin(&mut m, true);
    let bot_base = build_skin(&mut m, false);
    let stride = (nx + 1) as u32;
    // Stitch 4 perimeter fascia edges with dedicated non-degenerate edge UVs (zero-area UV fix!)
    let mut push_fascia_quad = |t0i: u32, t1i: u32, b0i: u32, b1i: u32, u0: f32, u1: f32, nrm: Vec3, flip: bool| {
        let pt0 = Vec3::from_arr(m.positions[t0i as usize]);
        let pt1 = Vec3::from_arr(m.positions[t1i as usize]);
        let pb0 = Vec3::from_arr(m.positions[b0i as usize]);
        let pb1 = Vec3::from_arr(m.positions[b1i as usize]);
        let v_top = thick.max(0.05);
        let base = m.positions.len() as u32;
        m.push_vert(pt0, nrm, Vec2::new(u0, v_top));
        m.push_vert(pt1, nrm, Vec2::new(u1, v_top));
        m.push_vert(pb1, nrm, Vec2::new(u1, 0.0));
        m.push_vert(pb0, nrm, Vec2::new(u0, 0.0));
        if flip {
            m.push_tri(base, base + 2, base + 1);
            m.push_tri(base, base + 3, base + 2);
        } else {
            m.push_tri(base, base + 1, base + 2);
            m.push_tri(base, base + 2, base + 3);
        }
    };
    let u_span = (span + eaves * 2.0) * 0.5;
    let u_depth = (depth + eaves * 2.0) * 0.5;
    for ix in 0..nx as u32 {
        let u0 = (ix as f32 / nx as f32) * u_span;
        let u1 = ((ix + 1) as f32 / nx as f32) * u_span;
        let t0 = top_base + ix;
        let t1 = t0 + 1;
        let b0 = bot_base + ix;
        let b1 = b0 + 1;
        push_fascia_quad(t0, t1, b0, b1, u0, u1, Vec3::new(0.0, 0.0, -1.0), false);

        let rt0 = top_base + nz as u32 * stride + ix;
        let rt1 = rt0 + 1;
        let rb0 = bot_base + nz as u32 * stride + ix;
        let rb1 = rb0 + 1;
        push_fascia_quad(rt0, rt1, rb0, rb1, u0, u1, Vec3::new(0.0, 0.0, 1.0), true);
    }
    for iz in 0..nz as u32 {
        let u0 = (iz as f32 / nz as f32) * u_depth;
        let u1 = ((iz + 1) as f32 / nz as f32) * u_depth;
        let t0 = top_base + iz * stride;
        let t1 = t0 + stride;
        let b0 = bot_base + iz * stride;
        let b1 = b0 + stride;
        push_fascia_quad(t0, t1, b0, b1, u0, u1, Vec3::new(-1.0, 0.0, 0.0), true);

        let rt0 = top_base + iz * stride + nx as u32;
        let rt1 = rt0 + stride;
        let rb0 = bot_base + iz * stride + nx as u32;
        let rb1 = rb0 + stride;
        push_fascia_quad(rt0, rt1, rb0, rb1, u0, u1, Vec3::new(1.0, 0.0, 0.0), false);
    }

    // Ornamental ridge beam + end finials
    if p.ridge > 0.01 {
        let rlen = (ridge_half_x * 2.0 + p.ridge * 0.6).max(p.ridge * 2.0);
        append_box_at(&mut m, Vec3::new(0.0, height + p.ridge * 0.35, 0.0), Vec3::new(rlen, p.ridge, p.ridge * 0.9), 1.0);
        if matches!(style.as_str(), "curved" | "irimoya" | "pagoda") {
            let fin_h = p.ridge * 1.45;
            append_box_at(&mut m, Vec3::new(-rlen * 0.48, height + p.ridge * 0.85, 0.0), Vec3::new(p.ridge * 0.55, fin_h, p.ridge * 0.75), 1.0);
            append_box_at(&mut m, Vec3::new(rlen * 0.48, height + p.ridge * 0.85, 0.0), Vec3::new(p.ridge * 0.55, fin_h, p.ridge * 0.75), 1.0);
        }
    }

    m.compute_autosmooth_normals(38.0);
    ensure_outward_winding(&mut m);
    m
}

/// Parametric staircase grounded at y=0, ascending from -Z to +Z with optional handrails & solid cheek parapets.
#[allow(dead_code)]
pub fn build_stairs_mesh(w: f32, h: f32, d: f32, steps: u32, rail: bool) -> Mesh {
    build_stairs_mesh_ex(w, h, d, steps, rail, false)
}

pub fn build_stairs_mesh_ex(w: f32, h: f32, d: f32, steps: u32, rail: bool, cheek: bool) -> Mesh {
    let mut m = Mesh::new();
    let w = w.clamp(0.4, 20.0);
    let h = h.clamp(0.2, 16.0);
    let d = d.clamp(0.4, 30.0);
    let n = steps.clamp(2, 48);
    let step_h = h / n as f32;
    let step_d = d / n as f32;

    for i in 0..n {
        let cur_h = step_h * (i + 1) as f32;
        let cz = -d * 0.5 + step_d * (i as f32 + 0.5);
        append_box_at(&mut m, Vec3::new(0.0, cur_h * 0.5, cz), Vec3::new(w, cur_h, step_d + 0.004), 0.5);
        // Subtle overhanging stone tread nosing slab for crisp shadow lines between steps
        if cheek {
            let nos_h = (step_h * 0.34).clamp(0.03, 0.09);
            append_box_at(
                &mut m,
                Vec3::new(0.0, cur_h - nos_h * 0.5, cz - 0.025),
                Vec3::new(w + 0.02, nos_h, step_d + 0.055),
                0.5,
            );
        }
    }
    if cheek {
        // Monumental continuous smooth sloped stone stringers (cheek walls) with beveled cap & front pedestal
        let cw = (w * 0.095).clamp(0.20, 0.42);
        let par_add = (step_h * 0.65).clamp(0.10, 0.24);
        let z0 = -d * 0.5 - cw * 0.42;
        let z1 = d * 0.5 + 0.02;
        let y0 = (step_h + par_add * 0.85).max(0.24);
        let y1 = h + par_add;
        let push_quad = |mesh: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
            let n = (b - a).cross(d - a).norm();
            let base = mesh.positions.len() as u32;
            mesh.push_vert(a, n, Vec2::new(0.0, 0.0));
            mesh.push_vert(b, n, Vec2::new(1.0, 0.0));
            mesh.push_vert(c, n, Vec2::new(1.0, 1.0));
            mesh.push_vert(d, n, Vec2::new(0.0, 1.0));
            mesh.push_tri(base, base + 1, base + 2);
            mesh.push_tri(base, base + 2, base + 3);
        };
        for &sx in &[-w * 0.5 - cw * 0.46, w * 0.5 + cw * 0.46] {
            let xl = sx - cw * 0.5;
            let xr = sx + cw * 0.5;
            let p_blf = Vec3::new(xl, 0.0, z0);
            let p_brf = Vec3::new(xr, 0.0, z0);
            let p_blb = Vec3::new(xl, 0.0, z1);
            let p_brb = Vec3::new(xr, 0.0, z1);
            let p_tlf = Vec3::new(xl, y0, z0);
            let p_trf = Vec3::new(xr, y0, z0);
            let p_tlb = Vec3::new(xl, y1, z1);
            let p_trb = Vec3::new(xr, y1, z1);
            // Continuous sloped top, outer/inner sides, front & back caps, bottom
            push_quad(&mut m, p_tlf, p_trf, p_trb, p_tlb);
            push_quad(&mut m, p_blf, p_blb, p_tlb, p_tlf);
            push_quad(&mut m, p_brb, p_brf, p_trf, p_trb);
            push_quad(&mut m, p_brf, p_blf, p_tlf, p_trf);
            push_quad(&mut m, p_blb, p_brb, p_trb, p_tlb);
            push_quad(&mut m, p_blb, p_blf, p_brf, p_brb);
        }
    }
    if rail {
        let rh = 0.88f32;
        let post_w = (w * 0.055).clamp(0.06, 0.14);
        for &sx in &[-w * 0.5 + post_w * 0.5, w * 0.5 - post_w * 0.5] {
            let n_posts = (n / 3).clamp(2, 8);
            for pi in 0..=n_posts {
                let f = pi as f32 / n_posts as f32;
                let py = f * h;
                let pz = -d * 0.5 + f * d;
                append_box_at(&mut m, Vec3::new(sx, py + rh * 0.5, pz), Vec3::new(post_w, rh, post_w), 1.0);
            }
            // Sloped continuous handrail segments
            let segs = n.min(12);
            let seg_dz = d / segs as f32;
            for si in 0..segs {
                let f = (si as f32 + 0.5) / segs as f32;
                let py = f * h + rh;
                let pz = -d * 0.5 + f * d;
                append_box_at(&mut m, Vec3::new(sx, py, pz), Vec3::new(post_w * 1.15, post_w * 0.85, seg_dz + post_w * 0.6), 1.0);
            }
        }
    }
    m.compute_autosmooth_normals(42.0);
    ensure_outward_winding(&mut m);
    m
}

/// Parametric modular wall kit returning `(main_wall, plinth, pillars, coping)` for clean multi-material separation.
pub fn build_wall_kit_parts(len: f32, h: f32, thick: f32, pillars: u32, coping: f32) -> (Mesh, Mesh, Mesh, Mesh) {
    let len = len.clamp(0.8, 40.0);
    let h = h.clamp(0.6, 16.0);
    let thick = thick.clamp(0.12, 2.5);
    let plinth_h = (h * 0.20).clamp(0.18, 0.90);
    let coping_h = coping.clamp(0.0, 0.80);

    let mut m_wall = Mesh::new();
    let mut m_plinth = Mesh::new();
    let mut m_pillars = Mesh::new();
    let mut m_coping = Mesh::new();

    let body_h = (h - plinth_h - coping_h).max(0.2);
    append_box_at(&mut m_plinth, Vec3::new(0.0, plinth_h * 0.5, 0.0), Vec3::new(len + 0.06, plinth_h, thick + 0.08), 0.5);
    append_box_at(&mut m_wall, Vec3::new(0.0, plinth_h + body_h * 0.5, 0.0), Vec3::new(len, body_h, thick), 0.5);

    let p_cnt = pillars.clamp(2, 16);
    let pw = (thick * 1.25).clamp(0.20, 0.85);
    for i in 0..p_cnt {
        let f = if p_cnt > 1 { i as f32 / (p_cnt - 1) as f32 } else { 0.5 };
        let px = (f - 0.5) * len;
        append_box_at(&mut m_pillars, Vec3::new(px, h * 0.5, 0.0), Vec3::new(pw, h + 0.04, thick + 0.12), 0.5);
    }

    if coping_h > 0.02 {
        append_box_at(&mut m_coping, Vec3::new(0.0, h - coping_h * 0.5 + 0.02, 0.0), Vec3::new(len + pw + 0.16, coping_h, thick + 0.28), 0.5);
    }

    for m in [&mut m_wall, &mut m_plinth, &mut m_pillars, &mut m_coping] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(42.0);
            ensure_outward_winding(m);
        }
    }
    (m_wall, m_plinth, m_pillars, m_coping)
}

/// Parametric bridge returning `(deck, rails, posts)` with smooth parabolic arch along X (`[-span/2, span/2]`).
pub fn build_bridge_parts(span: f32, w: f32, arch: f32, rails: bool, posts: u32) -> (Mesh, Mesh, Mesh) {
    let span = span.clamp(1.5, 40.0);
    let w = w.clamp(0.8, 12.0);
    let arch = arch.clamp(0.0, span * 0.45);
    let segs = 14usize;
    let deck_t = 0.18f32;
    let rail_h = 0.92f32;

    let mut m_deck = Mesh::new();
    let mut m_rails = Mesh::new();
    let mut m_posts = Mesh::new();

    let arch_y = |f: f32| -> f32 {
        let u = (f * 2.0 - 1.0).clamp(-1.0, 1.0);
        arch * (1.0 - u * u)
    };

    // Build curved deck ribbon box-extrusion
    for i in 0..segs {
        let f0 = i as f32 / segs as f32;
        let f1 = (i + 1) as f32 / segs as f32;
        let fm = (f0 + f1) * 0.5;
        let x0 = (f0 - 0.5) * span;
        let x1 = (f1 - 0.5) * span;
        let y0 = arch_y(f0);
        let y1 = arch_y(f1);
        let seg_len = ((x1 - x0).hypot(y1 - y0)) + 0.04;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let ang = (y1 - y0).atan2(x1 - x0);
        let (sa, ca) = ang.sin_cos();

        let base = m_deck.positions.len() as u32;
        let mut tmp = Mesh::new();
        append_box_at(&mut tmp, Vec3::ZERO, Vec3::new(seg_len, deck_t, w), 0.5);
        for (vp, vn) in tmp.positions.iter().zip(tmp.normals.iter()) {
            let rx = vp[0] * ca - vp[1] * sa + cx;
            let ry = vp[0] * sa + vp[1] * ca + cy;
            let nx = vn[0] * ca - vn[1] * sa;
            let ny = vn[0] * sa + vn[1] * ca;
            m_deck.push_vert(Vec3::new(rx, ry, vp[2]), Vec3::new(nx, ny, vn[2]), Vec2::new(fm * 4.0, (vp[2] / w) + 0.5));
        }
        for &idx in &tmp.indices {
            m_deck.indices.push(base + idx);
        }

        if rails {
            for &sz in &[-w * 0.5 + 0.08, w * 0.5 - 0.08] {
                for &ry_off in &[rail_h * 0.48, rail_h] {
                    let rbase = m_rails.positions.len() as u32;
                    let mut rtmp = Mesh::new();
                    append_box_at(&mut rtmp, Vec3::ZERO, Vec3::new(seg_len + 0.02, 0.09, 0.10), 1.0);
                    for (vp, vn) in rtmp.positions.iter().zip(rtmp.normals.iter()) {
                        let rx = vp[0] * ca - vp[1] * sa + cx;
                        let ry = vp[0] * sa + vp[1] * ca + cy + ry_off;
                        let nx = vn[0] * ca - vn[1] * sa;
                        let ny = vn[0] * sa + vn[1] * ca;
                        m_rails.push_vert(Vec3::new(rx, ry, vp[2] + sz), Vec3::new(nx, ny, vn[2]), Vec2::new(fm * 4.0, 0.5));
                    }
                    for &idx in &rtmp.indices {
                        m_rails.indices.push(rbase + idx);
                    }
                }
            }
        }
    }

    if rails {
        let p_cnt = posts.clamp(2, 16);
        for i in 0..p_cnt {
            let f = if p_cnt > 1 { i as f32 / (p_cnt - 1) as f32 } else { 0.5 };
            let px = (f - 0.5) * span;
            let py = arch_y(f);
            for &sz in &[-w * 0.5 + 0.08, w * 0.5 - 0.08] {
                append_box_at(&mut m_posts, Vec3::new(px, py + rail_h * 0.55, sz), Vec3::new(0.14, rail_h * 1.15, 0.14), 1.0);
                // Decorative post cap finial
                append_box_at(&mut m_posts, Vec3::new(px, py + rail_h * 1.16, sz), Vec3::new(0.18, 0.12, 0.18), 1.0);
            }
        }
    }

    for m in [&mut m_deck, &mut m_rails, &mut m_posts] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(42.0);
            ensure_outward_winding(m);
        }
    }
    (m_deck, m_rails, m_posts)
}

/// Universal parametric stratified rock cliff (wrapper over `build_cliff_mesh_styled(..., "strata", seed)`).
#[allow(dead_code)]
pub fn build_cliff_mesh(w: f32, h: f32, d: f32, strata: u32, overhang: f32, seed: u64) -> Mesh {
    super::arch_building::build_cliff_mesh_styled(w, h, d, strata, overhang, "strata", seed)
}

/// Universal parametric stylized rock (`style=boulder|granite|basalt|crystal|pillar|mound`).
#[allow(dead_code)]
pub fn build_rock_mesh(radius: f32, style: &str, seed: u64) -> Mesh {
    build_rock_mesh_ex(radius, style, 0.0, seed)
}

/// Parametric stylized rock or terrain mound with optional flared grounding skirt (`skirt > 0` extends below `Y=0`
/// so rocks/mounds seat cleanly on sloped Terrain with zero floating gaps or undercut shadows).
pub fn build_rock_mesh_ex(radius: f32, style: &str, skirt: f32, seed: u64) -> Mesh {
    let r = radius.clamp(0.15, 25.0);
    let st = style.to_lowercase();
    let eff_skirt = skirt.clamp(0.0, r * 3.0);
    let is_mound = matches!(st.as_str(), "mound" | "berm" | "hillock");
    let (seg_u, seg_v, y_stretch, facet_sharpness) = match st.as_str() {
        "basalt" | "pillar" => (6usize, 8usize, 2.2f32, 0.05f32),
        "crystal" => (6usize, 4usize, 2.5f32, 0.02f32),
        "granite" => (14usize, 10usize, 0.92f32, 0.28f32),
        "mound" | "berm" | "hillock" => (18usize, 10usize, 0.44f32, 0.14f32),
        _ => (16usize, 11usize, 0.78f32, 0.22f32), // boulder
    };
    let use_seated_base = eff_skirt > 1e-4 || is_mound;
    let has_skirt_rings = eff_skirt > 1e-4;
    let skirt_ring_cnt: usize = if has_skirt_rings { 2 } else { 0 };
    let mut m = Mesh::new();

    let push_ring = |m: &mut Mesh, y_fixed: Option<f32>, ring_r: f32, phi_sin: f32, y_raw: f32, v_coord: f32, rad_mult: f32| {
        for iu in 0..=seg_u {
            let fu = iu as f32 / seg_u as f32;
            let ang = fu * TAU;
            let dir = Vec3::new(ang.cos() * ring_r, phi_sin, ang.sin() * ring_r);
            let n1 = fbm3(dir * 1.9, seed, 3);
            let ridge = 1.0 - (fbm3(dir * 3.4, seed.wrapping_add(313), 2)).abs();
            let disp = 1.0 + n1 * facet_sharpness + (ridge - 0.5) * facet_sharpness * 0.7;
            let x = ang.cos() * ring_r * r * disp * rad_mult;
            let z = ang.sin() * ring_r * r * disp * rad_mult;
            let y = match y_fixed {
                Some(yf) => yf,
                None => (y_raw * (0.94 + n1 * 0.08)).max(0.0),
            };
            m.push_vert(Vec3::new(x, y, z), dir.norm(), Vec2::new(fu * 2.0, v_coord));
        }
    };

    let base_phi = if use_seated_base { -0.14 * std::f32::consts::PI } else { -0.5 * std::f32::consts::PI };
    let base_ring_r = if st == "crystal" {
        0.85
    } else if st == "basalt" || st == "pillar" {
        0.92
    } else if is_mound {
        1.0
    } else {
        base_phi.cos().max(0.02)
    };

    if has_skirt_rings {
        // Two flared grounding skirt rings below Y=0 (`-eff_skirt` -> `-0.42*eff_skirt`) so sloped terrain never exposes gaps
        push_ring(&mut m, Some(-eff_skirt), base_ring_r, base_phi.sin(), 0.0, -0.35, 1.22);
        push_ring(&mut m, Some(-eff_skirt * 0.42), base_ring_r, base_phi.sin(), 0.0, -0.15, 1.09);
    }

    let sin0 = base_phi.sin();
    let sin_span = (1.0 - sin0).max(1e-4);
    for iv in 0..=seg_v {
        let fv = iv as f32 / seg_v as f32;
        let phi = if use_seated_base {
            base_phi + fv * (0.5 * std::f32::consts::PI - base_phi)
        } else {
            (fv - 0.5) * std::f32::consts::PI
        };
        let ring_r = if st == "crystal" {
            if fv > 0.78 { (1.0 - (fv - 0.78) / 0.22).max(0.02) } else if fv < 0.08 { 0.85 } else { 1.0 }
        } else if st == "basalt" || st == "pillar" {
            if fv < 0.06 || fv > 0.94 { 0.88 } else { 1.0 + 0.05 * (fv * 12.0).sin() }
        } else if is_mound {
            // Smooth broad cosine bell profile for natural terrain mounds
            (fv * 0.5 * std::f32::consts::PI).cos().max(0.02)
        } else {
            phi.cos().max(0.02)
        };
        let y_raw = if matches!(st.as_str(), "basalt" | "pillar" | "crystal") {
            fv * r * y_stretch
        } else if is_mound {
            (fv * 0.5 * std::f32::consts::PI).sin() * r * 2.0 * y_stretch
        } else if use_seated_base {
            ((phi.sin() - sin0) / sin_span) * r * 1.75 * y_stretch
        } else {
            (phi.sin() * 0.5 + 0.5) * r * 2.0 * y_stretch
        };
        push_ring(&mut m, None, ring_r, phi.sin(), y_raw, fv * 2.0, 1.0);
    }

    let total_v_rings = seg_v + skirt_ring_cnt;
    let stride = (seg_u + 1) as u32;
    for iv in 0..total_v_rings as u32 {
        for iu in 0..seg_u as u32 {
            let a = iv * stride + iu;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            m.push_tri(a, b, c);
            m.push_tri(b, d, c);
        }
    }
    let bot_y = if has_skirt_rings { -eff_skirt } else { 0.0 };
    let bot_c = m.push_vert(Vec3::new(0.0, bot_y, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec2::new(0.5, 0.5));
    for iu in 0..seg_u as u32 {
        m.push_tri(bot_c, iu + 1, iu);
    }
    let top_ring = total_v_rings as u32 * stride;
    let top_y = m.positions[top_ring as usize][1];
    let top_c = m.push_vert(
        Vec3::new(0.0, top_y + if st == "crystal" { r * 0.45 } else { 0.02 }, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec2::new(0.5, 0.5),
    );
    for iu in 0..seg_u as u32 {
        m.push_tri(top_ring + iu, top_ring + iu + 1, top_c);
    }
    let crease = if matches!(st.as_str(), "basalt" | "crystal" | "pillar" | "granite") {
        32.0
    } else if is_mound {
        65.0
    } else {
        52.0
    };
    m.compute_autosmooth_normals(crease);
    ensure_outward_winding(&mut m);
    m
}
