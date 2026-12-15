// Universal Layer-1 Parametric Jagged Flame / Energy Spike / Starburst Crown Primitive (Clean-Room MIT)
// Supports 50+ styles/genres purely via DSL params (fire crowns, dark shadow/void flame curtains,
// radial anime starburst impacts, crystal/ice bursts, vertical eruption pillars, jump shockwave fans).
// Syntax:
//   vfx_flares <id> [mode=ring|curtain|radial|column|fan count=24 r=1.4 r_in=0.15 h=2.2 w=0.22
//                    jag=0.30 curve=0.26 arc=360 core=ink|bright rim=1.22 fade_tip=0 base_hot=0
//                    ink_cut=0 c1=#ffffff c2=#ff1226 c3=#080004 seed=7]

use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Vec2, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

fn param_f(params: &[String], keys: &[&str], def: f32) -> f32 {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&w| kl == w) {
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
            if keys.iter().any(|&w| kl == w) {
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
fn hex_lin(hex: &str) -> [f32; 3] {
    let c = hex_to_rgb_f32(hex);
    [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2)]
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp_f32(a[0], b[0], t), lerp_f32(a[1], b[1], t), lerp_f32(a[2], b[2], t)]
}

/// Push a single-surface coplanar stepped-color ink-core + razor-thin glowing rim flame tongue!
/// Because core and rim share ONE exact surface with duplicated hard-step boundary vertices,
/// overlapping flames cleanly depth-occlude with their jet-black ink core (ZERO inverted white/red soup!).
#[allow(clippy::too_many_arguments)]
fn push_ink_tongue(
    m: &mut Mesh,
    origin: Vec3,
    up_dir: Vec3,
    side_dir: Vec3,
    nrm_dir: Vec3,
    len: f32,
    half_w: f32,
    curve_s: f32,
    curve_n: f32,
    jag: f32,
    core_frac: f32,
    fade_tip: f32,
    base_hot: f32,
    soft_base: f32,
    c1: [f32; 3],
    c2: [f32; 3],
    c3: [f32; 3],
    seed: u32,
    segs: usize,
) {
    let segs = segs.max(5);
    let ph1 = hash_u32(seed + 11) * TAU;
    let ph2 = hash_u32(seed + 23) * TAU;
    let f1 = 2.4 + hash_u32(seed + 37) * 2.4;
    let f2 = 5.8 + hash_u32(seed + 53) * 3.8;
    let cf = core_frac.clamp(0.45, 0.88);

    // 6 vertices per ring: [L_out(rim), L_in(rim), L_in(ink), R_in(ink), R_in(rim), R_out(rim)]
    let base_v = m.positions.len() as u32;
    let ink4 = [0.0f32, 0.0, 0.0, 1.0];

    for i in 0..segs {
        let v = i as f32 / segs as f32;
        let s_off = (v * PI * 1.15 + ph1 * 0.25).sin() * curve_s * len * (0.22 + 0.78 * v)
            + (v * v) * curve_s * 0.32 * len;
        let n_off = (v * v) * curve_n * len;
        let center = origin + up_dir * (v * len) + side_dir * s_off + nrm_dir * n_off;

        // Organic pinched flame root (eliminates flat horizontal cardboard cutout bottom!) + razor tip taper
        let root_taper = if soft_base > 0.01 && v < 0.18 {
            let t = (v / 0.18).clamp(0.0, 1.0);
            lerp_f32(1.0, 0.12 + 0.88 * (t * PI * 0.5).sin(), soft_base)
        } else {
            1.0
        };
        let taper = (1.0 - v).powf(1.22) * root_taper;
        let notch_l = 1.0 + jag * (0.58 * (v * f1 * PI + ph1).sin() + 0.42 * (v * f2 * PI + ph2).cos());
        let notch_r = 1.0 + jag * (0.58 * (v * f1 * PI + ph1 + 1.9).sin() + 0.42 * (v * f2 * PI + ph2 + 2.4).cos());
        let wl = half_w * taper * notch_l.max(0.16);
        let wr = half_w * taper * notch_r.max(0.16);
        let local_cf = (cf * (1.0 - v * 0.16)).clamp(0.32, 0.88);
        let cwl = wl * local_cf;
        let cwr = wr * local_cf;

        // Saturated rim color (fades softly at root when soft_base > 0 so flames rise seamlessly from dark void!)
        let base_mix = if base_hot > 0.01 && v < 0.20 { (1.0 - v / 0.20) * base_hot } else { 0.0 };
        let root_fade = if soft_base > 0.01 && v < 0.16 {
            lerp_f32(1.0, (v / 0.16).powf(0.8), soft_base * 0.85)
        } else {
            1.0
        };
        let tip_fade = if fade_tip > 0.01 && v > 0.40 {
            1.0 - ((v - 0.40) / 0.60).powf(1.2) * fade_tip
        } else {
            1.0
        };
        let rim_base = lerp3(c2, c1, base_mix);
        let rim_c = lerp3(c3, [rim_base[0] * 1.80, rim_base[1] * 1.80, rim_base[2] * 1.80], (tip_fade * root_fade).clamp(0.0, 1.0));
        let rim4 = [rim_c[0], rim_c[1], rim_c[2], 1.0];

        let p_lo = center - side_dir * wl;
        let p_li = center - side_dir * cwl;
        let p_ri = center + side_dir * cwr;
        let p_ro = center + side_dir * wr;

        m.push_vert(p_lo, nrm_dir, Vec2::new(0.0, v)); m.colors.push(rim4);
        m.push_vert(p_li, nrm_dir, Vec2::new(0.15, v)); m.colors.push(rim4);
        m.push_vert(p_li, nrm_dir, Vec2::new(0.15, v)); m.colors.push(ink4);
        m.push_vert(p_ri, nrm_dir, Vec2::new(0.85, v)); m.colors.push(ink4);
        m.push_vert(p_ri, nrm_dir, Vec2::new(0.85, v)); m.colors.push(rim4);
        m.push_vert(p_ro, nrm_dir, Vec2::new(1.0, v)); m.colors.push(rim4);
    }

    // Razor-sharp tip vertex (in rim color, faded by fade_tip)
    let tip_s = (PI * 1.15 + ph1 * 0.25).sin() * curve_s * len + curve_s * 0.32 * len;
    let tip_p = origin + up_dir * len + side_dir * tip_s + nrm_dir * (curve_n * len);
    let tip_k = (1.0 - fade_tip).clamp(0.0, 1.0);
    let tip_c = lerp3(c3, [c2[0] * 1.65, c2[1] * 1.65, c2[2] * 1.65], tip_k);
    let tip_v = m.positions.len() as u32;
    m.push_vert(tip_p, nrm_dir, Vec2::new(0.5, 1.0));
    m.colors.push([tip_c[0], tip_c[1], tip_c[2], 1.0]);

    let push_quad_ds = |m: &mut Mesh, a: u32, b: u32, c: u32, d: u32| {
        m.push_tri(a, b, c);
        m.push_tri(a, c, d);
        m.push_tri(b, a, c);
        m.push_tri(c, a, d);
    };

    for i in 0..(segs - 1) {
        let r0 = base_v + (i * 6) as u32;
        let r1 = r0 + 6;
        // Left rim band (0..1), Center pure-black ink core (2..3), Right rim band (4..5)
        push_quad_ds(m, r0, r0 + 1, r1 + 1, r1);
        push_quad_ds(m, r0 + 2, r0 + 3, r1 + 3, r1 + 2);
        push_quad_ds(m, r0 + 4, r0 + 5, r1 + 5, r1 + 4);
    }
    // Cap top ring to razor tip (outer left/right rim + center tip in rim color so tip closes sharply!)
    let rt = base_v + ((segs - 1) * 6) as u32;
    m.push_tri(rt, rt + 1, tip_v); m.push_tri(rt + 1, rt, tip_v);
    m.push_tri(rt + 1, rt + 4, tip_v); m.push_tri(rt + 4, rt + 1, tip_v);
    m.push_tri(rt + 4, rt + 5, tip_v); m.push_tri(rt + 5, rt + 4, tip_v);
}

/// Push a bright 3-stop HDR starburst/flame tongue (white-hot c1 -> vivid c2 -> dark/colored c3 tips).
#[allow(clippy::too_many_arguments)]
fn push_bright_tongue(
    m: &mut Mesh,
    origin: Vec3,
    up_dir: Vec3,
    side_dir: Vec3,
    nrm_dir: Vec3,
    len: f32,
    half_w: f32,
    curve_s: f32,
    curve_n: f32,
    jag: f32,
    soft_base: f32,
    col_base: [f32; 3],
    col_mid: [f32; 3],
    col_tip: [f32; 3],
    seed: u32,
    segs: usize,
) {
    let segs = segs.max(4);
    let ph1 = hash_u32(seed + 11) * TAU;
    let ph2 = hash_u32(seed + 23) * TAU;
    let f1 = 2.6 + hash_u32(seed + 37) * 2.4;
    let f2 = 6.2 + hash_u32(seed + 53) * 4.0;

    let base_v = m.positions.len() as u32;
    for i in 0..=segs {
        let v = i as f32 / segs as f32;
        let s_off = (v * PI * 1.15 + ph1 * 0.25).sin() * curve_s * len * (0.25 + 0.75 * v)
            + (v * v) * curve_s * 0.32 * len;
        let n_off = (v * v) * curve_n * len;
        let center = origin + up_dir * (v * len) + side_dir * s_off + nrm_dir * n_off;

        let root_taper = if soft_base > 0.01 && v < 0.18 {
            let t = (v / 0.18).clamp(0.0, 1.0);
            lerp_f32(1.0, 0.14 + 0.86 * (t * PI * 0.5).sin(), soft_base)
        } else {
            1.0
        };
        let env = if i == segs { 0.0 } else { (1.0 - v).powf(1.25).max(0.0) * root_taper };
        let notch_l = 1.0 + jag * (0.55 * (v * f1 * PI + ph1).sin() + 0.45 * (v * f2 * PI + ph2).cos());
        let notch_r = 1.0 + jag * (0.55 * (v * f1 * PI + ph1 + 1.8).sin() + 0.45 * (v * f2 * PI + ph2 + 2.3).cos());
        let wl = half_w * env * notch_l.max(0.15);
        let wr = half_w * env * notch_r.max(0.15);

        let root_fade = if soft_base > 0.01 && v < 0.16 {
            lerp_f32(1.0, (v / 0.16).powf(0.85), soft_base * 0.80)
        } else {
            1.0
        };
        let raw_col = if v < 0.34 {
            lerp3(col_base, col_mid, v / 0.34)
        } else {
            lerp3(col_mid, col_tip, (v - 0.34) / 0.66)
        };
        let col = [raw_col[0] * root_fade, raw_col[1] * root_fade, raw_col[2] * root_fade];
        let c4 = [col[0], col[1], col[2], 1.0];

        if i == segs {
            m.push_vert(center, nrm_dir, Vec2::new(0.5, 1.0));
            m.colors.push(c4);
        } else {
            m.push_vert(center - side_dir * wl, nrm_dir, Vec2::new(0.0, v));
            m.colors.push(c4);
            m.push_vert(center + side_dir * wr, nrm_dir, Vec2::new(1.0, v));
            m.colors.push(c4);
        }
    }

    for i in 0..segs {
        let r0 = base_v + (i * 2) as u32;
        if i + 1 == segs {
            let tip = base_v + (segs * 2) as u32;
            m.push_tri(r0, r0 + 1, tip);
            m.push_tri(r0 + 1, r0, tip);
        } else {
            let r1 = r0 + 2;
            m.push_tri(r0, r0 + 1, r1 + 1);
            m.push_tri(r0, r1 + 1, r1);
            m.push_tri(r0 + 1, r0, r1 + 1);
            m.push_tri(r1 + 1, r0, r1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_styled_tongue(
    m: &mut Mesh,
    origin: Vec3,
    up_dir: Vec3,
    side_dir: Vec3,
    nrm_dir: Vec3,
    len: f32,
    half_w: f32,
    curve_s: f32,
    curve_n: f32,
    jag: f32,
    is_ink: bool,
    rim_scale: f32,
    fade_tip: f32,
    base_hot: f32,
    soft_base: f32,
    c1: [f32; 3],
    c2: [f32; 3],
    c3: [f32; 3],
    seed: u32,
) {
    if is_ink {
        // core_frac derived cleanly from rim_scale: rim=1.18 -> ~0.82 black core, rim=1.35 -> ~0.72 black core
        let core_frac = (1.0 / rim_scale.max(1.05)).clamp(0.54, 0.86);
        push_ink_tongue(
            m, origin, up_dir, side_dir, nrm_dir,
            len, half_w, curve_s, curve_n, jag,
            core_frac, fade_tip, base_hot, soft_base, c1, c2, c3, seed, 9,
        );
    } else {
        let b_col = [c1[0] * 2.15, c1[1] * 2.15, c1[2] * 2.15];
        let m_col = [c2[0] * 1.85, c2[1] * 1.85, c2[2] * 1.85];
        let t_col = [c3[0] * 0.95, c3[1] * 0.95, c3[2] * 0.95];
        push_bright_tongue(
            m, origin, up_dir, side_dir, nrm_dir,
            len, half_w, curve_s, curve_n, jag, soft_base,
            b_col, m_col, t_col, seed, 8,
        );
    }
}

pub fn make_vfx_flares(params: &[String]) -> Mesh {
    let mode = param_s(params, &["mode", "shape", "style"]).unwrap_or("ring").to_lowercase();
    let count = (param_f(params, &["count", "n", "spikes"], 24.0).round() as usize).clamp(3, 96);
    let r = param_f(params, &["r", "rad", "radius"], 1.4).clamp(0.05, 30.0);
    let r_in = param_f(params, &["r_in", "inner"], 0.14).clamp(0.0, r * 0.95);
    let h = param_f(params, &["h", "height", "len"], 2.2).clamp(0.1, 30.0);
    let w = param_f(params, &["w", "width"], 0.22).clamp(0.015, 4.0);
    let jag = param_f(params, &["jag", "jagged", "serrate"], 0.30).clamp(0.0, 0.85);
    let curve = param_f(params, &["curve", "bend", "sway"], 0.24).clamp(-1.2, 1.2);
    let arc_deg = param_f(params, &["arc", "sweep"], if mode == "fan" { 155.0 } else { 360.0 }).clamp(20.0, 360.0);
    let core_mode = param_s(params, &["core", "core_mode"]).unwrap_or("ink").to_lowercase();
    let is_ink = core_mode != "bright" && core_mode != "solid";
    let rim_scale = param_f(params, &["rim", "rim_w"], 1.24).clamp(1.06, 2.2);
    let fade_tip = param_f(params, &["fade_tip", "fade"], 0.0).clamp(0.0, 1.0);
    let base_hot = param_f(params, &["base_hot", "hot"], 0.0).clamp(0.0, 1.0);
    let soft_base = param_f(params, &["soft_base", "root_taper"], 0.42).clamp(0.0, 1.0);
    let ink_cut = param_f(params, &["ink_cut", "cuts"], 0.0).clamp(0.0, 1.0);
    let seed = (param_f(params, &["seed"], 7.0).round() as u32).max(1);
    let c1 = hex_lin(param_s(params, &["c1", "core_c"]).unwrap_or("#ffffff"));
    let c2 = hex_lin(param_s(params, &["c2", "mid", "color"]).unwrap_or("#ff1224"));
    let c3 = hex_lin(param_s(params, &["c3", "edge", "tip"]).unwrap_or("#080004"));

    let mut m = Mesh::new();

    match mode.as_str() {
        "curtain" | "wall" => {
            for i in 0..count {
                let u = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
                let s = seed.wrapping_mul(251).wrapping_add(i as u32 * 997 + 13);
                let h1 = hash_u32(s + 1);
                let h2 = hash_u32(s + 2);
                let h3 = hash_u32(s + 3);

                let x_norm = (u - 0.5) * 2.0;
                let x = x_norm * r + (h1 - 0.5) * (r * 0.08);
                let z = -0.32 * r * (1.0 - x_norm * x_norm) + (h2 - 0.5) * 0.24;
                let edge_boost = 0.72 + 0.48 * x_norm.abs().powf(1.3);
                let alt = if i % 2 == 0 { 1.0 } else { 0.68 };
                let len_i = h * edge_boost * alt * (0.74 + 0.46 * h2);
                let w_i = w * (0.68 + 0.72 * h3) * (if i % 3 == 0 { 1.24 } else { 0.86 });
                let lean_x = -x_norm * 0.24 + (h1 - 0.5) * 0.14;
                let up_dir = Vec3::new(lean_x, 1.0, (h3 - 0.5) * 0.06).norm();
                let nrm_dir = Vec3::new(-x_norm * 0.18, 0.0, 1.0).norm();
                let side_dir = up_dir.cross(nrm_dir).norm();
                let cs = curve * (-x_norm * 0.72 + (h2 - 0.5) * 0.75);
                push_styled_tongue(
                    &mut m, Vec3::new(x, 0.0, z), up_dir, side_dir, nrm_dir,
                    len_i, w_i * 0.5, cs, 0.04, jag, is_ink, rim_scale, fade_tip, base_hot, soft_base, c1, c2, c3, s,
                );
            }
        }
        "radial" | "burst" | "star" => {
            let arc_rad = arc_deg.to_radians();
            for i in 0..count {
                let s = seed.wrapping_mul(317).wrapping_add(i as u32 * 1031 + 19);
                let h1 = hash_u32(s + 1);
                let h2 = hash_u32(s + 2);
                let h3 = hash_u32(s + 3);

                let base_ang = (i as f32 / count as f32) * arc_rad;
                let ang = base_ang + (h1 - 0.5) * (arc_rad / count as f32) * 0.65;
                let dir = Vec3::new(ang.cos(), ang.sin(), (h3 - 0.5) * 0.14).norm();
                let nrm = Vec3::new(0.0, 0.0, 1.0);
                let side = Vec3::new(-ang.sin(), ang.cos(), 0.0);
                let tier = if i % 4 == 0 { 1.26 } else if i % 2 == 0 { 0.90 } else { 0.56 };
                let len_i = h * tier * (0.76 + 0.44 * h2);
                let w_i = w * (0.62 + 0.72 * h1) * (if i % 4 == 0 { 1.22 } else { 0.85 });
                let orig = dir * (r_in * (0.85 + 0.30 * h3)) + Vec3::new(0.0, 0.0, (h2 - 0.5) * 0.06);
                let cs = curve * ((h1 - 0.5) * 1.4);
                push_styled_tongue(
                    &mut m, orig, dir, side, nrm,
                    len_i, w_i * 0.5, cs, 0.0, jag, is_ink, rim_scale, fade_tip, base_hot, soft_base, c1, c2, c3, s,
                );
                // Optional sharp pitch-black negative-space ink cuts riding inside bright radial starbursts!
                if !is_ink && ink_cut > 0.05 && i % 3 == 0 {
                    let cut_orig = dir * (r_in + len_i * 0.28) + Vec3::new(0.0, 0.0, 0.07);
                    push_bright_tongue(
                        &mut m, cut_orig, dir, side, nrm,
                        len_i * (0.48 + 0.35 * ink_cut), w_i * 0.28 * ink_cut,
                        cs * 0.6, 0.0, jag * 1.2, 0.0,
                        [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], s + 77, 6,
                    );
                }
            }
        }
        "fan" => {
            let half_arc = (arc_deg * 0.5).to_radians();
            for i in 0..count {
                let u = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
                let s = seed.wrapping_mul(271).wrapping_add(i as u32 * 947 + 7);
                let h1 = hash_u32(s + 1);
                let h2 = hash_u32(s + 2);
                let h3 = hash_u32(s + 3);

                let ang = (u - 0.5) * 2.0 * half_arc + (h1 - 0.5) * 0.09;
                let dir = Vec3::new(ang.sin(), ang.cos(), (h3 - 0.5) * 0.12).norm();
                let nrm = Vec3::new(0.0, 0.0, 1.0);
                let side = Vec3::new(ang.cos(), -ang.sin(), 0.0);
                let tier = if i % 3 == 0 { 1.22 } else { 0.78 };
                let len_i = h * tier * (0.74 + 0.46 * h2);
                let w_i = w * (0.65 + 0.65 * h1);
                let orig = dir * (r_in * (0.8 + 0.35 * h3));
                push_styled_tongue(
                    &mut m, orig, dir, side, nrm,
                    len_i, w_i * 0.5, curve * (u - 0.5), 0.0, jag, is_ink, rim_scale, fade_tip, base_hot, soft_base, c1, c2, c3, s,
                );
            }
        }
        "column" | "pillar" => {
            for i in 0..count {
                let s = seed.wrapping_mul(389).wrapping_add(i as u32 * 881 + 31);
                let h1 = hash_u32(s + 1);
                let h2 = hash_u32(s + 2);
                let h3 = hash_u32(s + 3);

                let ang = (i as f32 / count as f32) * TAU + h1 * 0.5;
                let rad_i = r * (0.16 + 0.84 * h2.sqrt());
                let x = ang.cos() * rad_i;
                let z = ang.sin() * rad_i * 0.55;
                let center_boost = 1.18 - 0.48 * (rad_i / r.max(0.05));
                let len_i = h * center_boost * (0.62 + 0.56 * h3);
                let w_i = w * (0.68 + 0.72 * h1);
                let up_dir = Vec3::new(x * 0.10, 1.0, (h2 - 0.5) * 0.06).norm();
                let nrm_dir = Vec3::new(0.0, 0.0, 1.0);
                let side_dir = Vec3::new(1.0, 0.0, 0.0);
                let cs = curve * (h1 - 0.5) * 1.4;
                push_styled_tongue(
                    &mut m, Vec3::new(x, 0.0, z), up_dir, side_dir, nrm_dir,
                    len_i, w_i * 0.5, cs, 0.0, jag, is_ink, rim_scale, fade_tip, base_hot, soft_base, c1, c2, c3, s,
                );
            }
        }
        _ => {
            let arc_rad = arc_deg.to_radians();
            let start_ang = if arc_deg < 350.0 { PI - arc_rad * 0.5 } else { 0.0 };
            for i in 0..count {
                let u = if arc_deg < 350.0 && count > 1 {
                    i as f32 / (count - 1) as f32
                } else {
                    i as f32 / count as f32
                };
                let s = seed.wrapping_mul(197).wrapping_add(i as u32 * 919 + 5);
                let h1 = hash_u32(s + 1);
                let h2 = hash_u32(s + 2);
                let h3 = hash_u32(s + 3);

                let ang = start_ang + u * arc_rad + (h1 - 0.5) * 0.14;
                let rad_i = r * (0.82 + 0.34 * h2);
                let orig = Vec3::new(ang.sin() * rad_i, 0.0, ang.cos() * rad_i);
                let radial_out = Vec3::new(ang.sin(), 0.0, ang.cos()).norm();
                let nrm_dir = (Vec3::new(0.0, 0.0, 1.0) * 0.78 + radial_out * 0.22).norm();
                // Curve flames slightly inward toward character silhouette like authentic Bankai aura!
                let up_dir = (Vec3::new(0.0, 1.0, 0.0) - radial_out * (0.06 + 0.10 * (h3 - 0.5))).norm();
                let side_dir = up_dir.cross(nrm_dir).norm();
                let tier = if i % 3 == 0 { 1.24 } else if i % 2 == 0 { 0.94 } else { 0.68 };
                let len_i = h * tier * (0.74 + 0.48 * h3);
                let w_i = w * (0.70 + 0.68 * h1);
                let cs = curve * ((h2 - 0.5) * 1.5);
                push_styled_tongue(
                    &mut m, orig, up_dir, side_dir, nrm_dir,
                    len_i, w_i * 0.5, cs, -0.05, jag, is_ink, rim_scale, fade_tip, base_hot, soft_base, c1, c2, c3, s,
                );
            }
        }
    }

    m
}
