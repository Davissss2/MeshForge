use crate::math::{lerp_f32, Vec2, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

fn parse_sigil_color(hex: &str) -> [f32; 3] {
    let c = hex_to_rgb_f32(hex);
    // Keep vivid linear-like vertex colors for unlit/additive VFX sigils
    [c[0].powf(1.8), c[1].powf(1.8), c[2].powf(1.8)]
}

fn eval_sigil_color(x: f32, z: f32, r_max: f32, c1: [f32; 3], c2: [f32; 3], c3: [f32; 3], radial: bool) -> [f32; 4] {
    let t = if radial {
        (x.hypot(z) / r_max.max(0.01)).clamp(0.0, 1.0)
    } else {
        ((x / r_max.max(0.01)) * 0.5 + 0.5).clamp(0.0, 1.0)
    };
    let col = if t < 0.5 {
        let k = t * 2.0;
        [lerp_f32(c1[0], c3[0], k), lerp_f32(c1[1], c3[1], k), lerp_f32(c1[2], c3[2], k)]
    } else {
        let k = (t - 0.5) * 2.0;
        [lerp_f32(c3[0], c2[0], k), lerp_f32(c3[1], c2[1], k), lerp_f32(c3[2], c2[2], k)]
    };
    [col[0], col[1], col[2], 1.0]
}

fn push_colored_vert(m: &mut Mesh, p: Vec3, uv: Vec2, col: [f32; 4]) -> u32 {
    let idx = m.push_vert(p, Vec3::new(0.0, 1.0, 0.0), uv);
    m.colors.push(col);
    idx
}

fn add_ring(
    m: &mut Mesh,
    r_mid: f32,
    half_w: f32,
    y: f32,
    segs: usize,
    r_max: f32,
    c1: [f32; 3],
    c2: [f32; 3],
    c3: [f32; 3],
    radial: bool,
) {
    let r0 = (r_mid - half_w).max(0.004);
    let r1 = r_mid + half_w;
    let base = m.positions.len() as u32;
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let th = u * std::f32::consts::TAU;
        let (st, ct) = th.sin_cos();
        let p0 = Vec3::new(ct * r0, y, st * r0);
        let p1 = Vec3::new(ct * r1, y, st * r1);
        let uv0 = Vec2::new(0.5 + ct * (r0 / r_max) * 0.5, 0.5 + st * (r0 / r_max) * 0.5);
        let uv1 = Vec2::new(0.5 + ct * (r1 / r_max) * 0.5, 0.5 + st * (r1 / r_max) * 0.5);
        let col0 = eval_sigil_color(p0.x, p0.z, r_max, c1, c2, c3, radial);
        let col1 = eval_sigil_color(p1.x, p1.z, r_max, c1, c2, c3, radial);
        push_colored_vert(m, p0, uv0, col0);
        push_colored_vert(m, p1, uv1, col1);
    }
    for i in 0..segs {
        let b = base + (i * 2) as u32;
        m.push_quad(b, b + 1, b + 3, b + 2);
    }
}

fn add_line_seg(
    m: &mut Mesh,
    a: Vec3,
    b: Vec3,
    half_w: f32,
    r_max: f32,
    c1: [f32; 3],
    c2: [f32; 3],
    c3: [f32; 3],
    radial: bool,
) {
    let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
    let len = d.len();
    if len < 1e-5 {
        return;
    }
    let dir = d * (1.0 / len);
    let perp = Vec3::new(-dir.z, 0.0, dir.x) * half_w;
    let pts = [a - perp, a + perp, b + perp, b - perp];
    let mut ids = [0u32; 4];
    for (i, &p) in pts.iter().enumerate() {
        let uv = Vec2::new(0.5 + (p.x / r_max) * 0.5, 0.5 + (p.z / r_max) * 0.5);
        let col = eval_sigil_color(p.x, p.z, r_max, c1, c2, c3, radial);
        ids[i] = push_colored_vert(m, p, uv, col);
    }
    m.push_quad(ids[0], ids[1], ids[2], ids[3]);
}

/// Universal parametric geometric sigil / magic circle / sci-fi warp gate / AoE telegraph in XZ plane.
/// Syntax: `vfx_sigil <id> [r=1.5] [points=8] [rings=3] [ticks=32] [spikes=8] [w=0.024] [c1=#22e8ff] [c2=#ff3878] [c3=#ffffff] [mode=lr|radial]`
pub fn make_vfx_sigil(params: &[String]) -> Mesh {
    let mut r = 1.5f32;
    let mut points = 8usize;
    let mut rings = 3usize;
    let mut ticks = 32usize;
    let mut spikes = 8usize;
    let mut stroke = 0.024f32;
    let mut c1_hex = "#22e8ff";
    let mut c2_hex = "#ff3878";
    let mut c3_hex = "#e6f6ff";
    let mut radial = false;

    for (idx, p) in params.iter().enumerate() {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "r" | "radius" => if let Ok(x) = v.parse::<f32>() { r = x.clamp(0.15, 25.0); },
                "points" | "star" | "pts" => if let Ok(x) = v.parse::<usize>() { points = x.clamp(0, 16); },
                "rings" => if let Ok(x) = v.parse::<usize>() { rings = x.clamp(1, 6); },
                "ticks" | "runes" => if let Ok(x) = v.parse::<usize>() { ticks = x.clamp(0, 72); },
                "spikes" => if let Ok(x) = v.parse::<usize>() { spikes = x.clamp(0, 16); },
                "w" | "width" => if let Ok(x) = v.parse::<f32>() { stroke = x.clamp(0.004, 0.25); },
                "c1" | "color1" => c1_hex = v,
                "c2" | "color2" => c2_hex = v,
                "c3" | "color3" | "mid" => c3_hex = v,
                "mode" | "grad" => radial = v.eq_ignore_ascii_case("radial"),
                _ => {}
            }
        } else if idx == 0 {
            if let Ok(x) = p.parse::<f32>() {
                r = x.clamp(0.15, 25.0);
            }
        }
    }

    let c1 = parse_sigil_color(c1_hex);
    let c2 = parse_sigil_color(c2_hex);
    let c3 = parse_sigil_color(c3_hex);
    let r_max = r * 1.18;
    let hw = stroke * 0.5;
    let mut m = Mesh::new();

    // 1. Concentric rings (outer double frame + mid rune track + inner core ring)
    let ring_fracs: &[f32] = match rings {
        1 => &[0.96],
        2 => &[0.98, 0.72],
        3 => &[0.98, 0.80, 0.56],
        4 => &[0.98, 0.85, 0.66, 0.42],
        _ => &[0.98, 0.87, 0.72, 0.54, 0.34],
    };
    for (ri, &rf) in ring_fracs.iter().enumerate() {
        let thickness = if ri == 0 { hw * 1.35 } else if ri == 1 { hw * 1.0 } else { hw * 0.82 };
        add_ring(&mut m, r * rf, thickness, (ri as f32) * 0.001, 56, r_max, c1, c2, c3, radial);
    }

    // 2. Inscribed N-point sacred/anime star polygon (interlocking chords + inner polygon)
    if points >= 3 {
        let r_star = r * ring_fracs.get(1).copied().unwrap_or(0.80);
        let step = if points >= 8 { 3 } else if points >= 5 { 2 } else { 1 };
        let pts: Vec<Vec3> = (0..points)
            .map(|i| {
                let th = (i as f32 / points as f32) * std::f32::consts::TAU;
                Vec3::new(th.cos() * r_star, 0.002, th.sin() * r_star)
            })
            .collect();
        for i in 0..points {
            let j = (i + step) % points;
            add_line_seg(&mut m, pts[i], pts[j], hw * 0.78, r_max, c1, c2, c3, radial);
        }
        if points >= 6 {
            // Secondary rotated inner polygon connecting mid-ring vertices
            let r_in = r_star * 0.68;
            let off = std::f32::consts::PI / points as f32;
            for i in 0..points {
                let a0 = (i as f32 / points as f32) * std::f32::consts::TAU + off;
                let a1 = (((i + 2) % points) as f32 / points as f32) * std::f32::consts::TAU + off;
                let pa = Vec3::new(a0.cos() * r_in, 0.003, a0.sin() * r_in);
                let pb = Vec3::new(a1.cos() * r_in, 0.003, a1.sin() * r_in);
                add_line_seg(&mut m, pa, pb, hw * 0.58, r_max, c1, c2, c3, radial);
            }
        }
    }

    // 3. Radial rune ticks / glyph bars between outer & second ring
    if ticks >= 4 && rings >= 2 {
        let r_a = r * ring_fracs[1] + hw * 1.4;
        let r_b = r * ring_fracs[0] - hw * 1.4;
        if r_b > r_a + 0.01 {
            for i in 0..ticks {
                let th = (i as f32 / ticks as f32) * std::f32::consts::TAU;
                let (st, ct) = th.sin_cos();
                let major = i % 4 == 0;
                let ra = if major { r_a } else { lerp_f32(r_a, r_b, 0.22) };
                let rb = if major { r_b } else { lerp_f32(r_a, r_b, 0.80) };
                let pa = Vec3::new(ct * ra, 0.002, st * ra);
                let pb = Vec3::new(ct * rb, 0.002, st * rb);
                add_line_seg(&mut m, pa, pb, hw * if major { 0.85 } else { 0.52 }, r_max, c1, c2, c3, radial);
            }
        }
    }

    // 4. Outer compass spikes (sharp triangular blades pointing radially outward)
    if spikes >= 3 {
        let r_base = r * (ring_fracs[0] + 0.015);
        let r_tip = r * 1.18;
        let half_ang = (std::f32::consts::PI / spikes as f32).min(0.14) * 0.45;
        for i in 0..spikes {
            let th = (i as f32 / spikes as f32) * std::f32::consts::TAU;
            let tip = Vec3::new(th.cos() * r_tip, 0.002, th.sin() * r_tip);
            let p_l = Vec3::new((th - half_ang).cos() * r_base, 0.002, (th - half_ang).sin() * r_base);
            let p_r = Vec3::new((th + half_ang).cos() * r_base, 0.002, (th + half_ang).sin() * r_base);
            let mut ids = [0u32; 3];
            for (k, &p) in [p_l, tip, p_r].iter().enumerate() {
                let uv = Vec2::new(0.5 + (p.x / r_max) * 0.5, 0.5 + (p.z / r_max) * 0.5);
                let col = eval_sigil_color(p.x, p.z, r_max, c1, c2, c3, radial);
                ids[k] = push_colored_vert(&mut m, p, uv, col);
            }
            m.indices.extend_from_slice(&[ids[0], ids[1], ids[2]]);
        }
    }

    m
}
