// Layer-1 Universal Parametric Vegetation Extras:
// bush, grass_patch, bamboo_cluster, vines (with optional surface shrinkwrap), lilypad (+ lotus blossom).

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::botanical::{build_foliage_cards, FoliageClusterParams};
use super::{ensure_outward_winding, Mesh};

#[inline]
fn lcg(state: &mut u64) -> f32 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (((*state >> 32) as u32) as f32) / (u32::MAX as f32)
}

/// Dense low multi-cluster shrub grounded cleanly at y = 0.
pub fn build_bush_mesh(rx: f32, ry: f32, rz: f32, cards: u32, card_sz: f32, leaf_style: &str, seed: u64) -> Mesh {
    let fp = FoliageClusterParams {
        cards: cards.clamp(8, 120),
        card_w: card_sz.clamp(0.15, 2.5),
        card_h: card_sz.clamp(0.15, 2.5),
        spread: [rx.clamp(0.2, 8.0), ry.clamp(0.2, 6.0), rz.clamp(0.2, 8.0)],
        bend: 0.22,
        cross: true,
        double_sided: true,
        normal_blend: 0.88,
        seed,
        leaf_style: leaf_style.to_string(),
        wind_vcol: true,
        ..Default::default()
    };
    let mut m = build_foliage_cards(&fp, None);
    // Ground shrub cleanly so its base sits at y = 0
    let min_y = m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    if min_y.is_finite() {
        for p in &mut m.positions {
            p[1] -= min_y;
        }
    }
    m
}

/// Curved tapered grass tuft patch grounded at y = 0 with root-to-tip AO & wind sway weight in vertex alpha.
pub fn build_grass_patch_mesh(w: f32, d: f32, blades: u32, h: f32, bend: f32, seed: u64) -> Mesh {
    let mut m = Mesh::new();
    let w = w.clamp(0.2, 20.0);
    let d = d.clamp(0.2, 20.0);
    let n = blades.clamp(6, 220);
    let h_base = h.clamp(0.08, 3.0);
    let bend = bend.clamp(0.0, 1.0);
    let mut rng = seed.wrapping_mul(2654435761) ^ 0xA5A5_1337;

    for _ in 0..n {
        let bx = (lcg(&mut rng) - 0.5) * w;
        let bz = (lcg(&mut rng) - 0.5) * d;
        let yaw = lcg(&mut rng) * TAU;
        let (sy, cy) = yaw.sin_cos();
        let right = Vec3::new(cy, 0.0, -sy);
        let fwd = Vec3::new(sy, 0.0, cy);
        let bh = h_base * (0.65 + lcg(&mut rng) * 0.70);
        let bw = (bh * 0.14).clamp(0.015, 0.10);
        let lean = bend * bh * (0.35 + lcg(&mut rng) * 0.55);

        let base_idx = m.positions.len() as u32;
        for seg in 0..=3usize {
            let f = seg as f32 / 3.0;
            let y = bh * f * (1.0 - 0.12 * bend * f * f);
            let fwd_off = lean * f * f;
            let hw = bw * (1.0 - f * 0.92) * 0.5;
            let center = Vec3::new(bx, y, bz) + fwd * fwd_off;
            let ao = 0.62 + 0.38 * f;
            let wind_a = (f * f).clamp(0.0, 1.0);
            let nrm = (Vec3::new(0.0, 0.75, 0.0) + fwd * 0.35).norm();
            if seg == 3 {
                m.push_vert(center, nrm, Vec2::new(0.5, 1.0));
                m.colors.push([ao, ao, ao, wind_a]);
            } else {
                m.push_vert(center - right * hw, nrm, Vec2::new(0.0, f));
                m.colors.push([ao, ao, ao, wind_a]);
                m.push_vert(center + right * hw, nrm, Vec2::new(1.0, f));
                m.colors.push([ao, ao, ao, wind_a]);
            }
        }
        // Quads for lower 2 segments + tip triangle (double-sided for thin blades)
        for seg in 0..2u32 {
            let a = base_idx + seg * 2;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            m.push_tri(a, b, d);
            m.push_tri(a, d, c);
            m.push_tri(a, d, b);
            m.push_tri(a, c, d);
        }
        let a = base_idx + 4;
        let b = base_idx + 5;
        let tip = base_idx + 6;
        m.push_tri(a, b, tip);
        m.push_tri(a, tip, b);
    }
    m
}

/// Parametric bamboo culm cluster with raised internode rings and positive outward winding.
pub fn build_bamboo_cluster_mesh(stalks: u32, h: f32, radius: f32, spread: f32, seed: u64) -> Mesh {
    let mut m = Mesh::new();
    let n_stalks = stalks.clamp(1, 24);
    let h_base = h.clamp(1.0, 20.0);
    let r_base = radius.clamp(0.02, 0.25);
    let spread = spread.clamp(0.1, 6.0);
    let segs = 8usize;
    let mut rng = seed.wrapping_mul(1664525) ^ 0x517C_C1B7;

    for si in 0..n_stalks {
        let ang = (si as f32 / n_stalks as f32) * TAU + lcg(&mut rng) * 0.7;
        let dist = if si == 0 && n_stalks > 2 { 0.0 } else { spread * (0.25 + lcg(&mut rng) * 0.75) };
        let ox = ang.cos() * dist;
        let oz = ang.sin() * dist;
        let sh = h_base * (0.72 + lcg(&mut rng) * 0.45);
        let sr = r_base * (0.80 + lcg(&mut rng) * 0.35);
        let lean_x = (lcg(&mut rng) - 0.5) * 0.22 * sh;
        let lean_z = (lcg(&mut rng) - 0.5) * 0.22 * sh;
        let nodes = (sh / 0.55).round().clamp(3.0, 14.0) as usize;

        let base = m.positions.len() as u32;
        let rings = nodes * 2 + 1;
        for ri in 0..rings {
            let f = ri as f32 / (rings - 1) as f32;
            let y = f * sh;
            let sway = f * f;
            let cx = ox + lean_x * sway;
            let cz = oz + lean_z * sway;
            let is_joint = ri > 0 && ri + 1 < rings && (ri % 2 == 0);
            let r = sr * (1.0 - f * 0.35) * if is_joint { 1.18 } else { 1.0 };
            for k in 0..=segs {
                let fk = k as f32 / segs as f32;
                let a = fk * TAU;
                let (sa, ca) = a.sin_cos();
                let nrm = Vec3::new(ca, 0.0, sa);
                m.push_vert(Vec3::new(cx + ca * r, y, cz + sa * r), nrm, Vec2::new(fk, f * nodes as f32));
            }
        }
        let stride = (segs + 1) as u32;
        for ri in 0..(rings - 1) as u32 {
            for k in 0..segs as u32 {
                let a = base + ri * stride + k;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                m.push_tri(a, c, b);
                m.push_tri(b, c, d);
            }
        }
        let top_ring = base + (rings - 1) as u32 * stride;
        let top_c = m.push_vert(Vec3::new(ox + lean_x, sh, oz + lean_z), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5, 0.5));
        let bot_c = m.push_vert(Vec3::new(ox, 0.0, oz), Vec3::new(0.0, -1.0, 0.0), Vec2::new(0.5, 0.5));
        for k in 0..segs as u32 {
            m.push_tri(top_ring + k, top_c, top_ring + k + 1);
            m.push_tri(bot_c, base + k, base + k + 1);
        }
    }
    ensure_outward_winding(&mut m);
    m
}

/// Hanging/climbing vine tendrils with small leaf cards; optionally shrinkwraps onto `target_world_pts`.
pub fn build_vines_mesh(
    len: f32,
    strands: u32,
    spread: f32,
    seed: u64,
    target_pts: Option<&[(Vec3, Vec3)]>,
) -> Mesh {
    let mut m = Mesh::new();
    let len = len.clamp(0.4, 20.0);
    let n_strands = strands.clamp(1, 20);
    let spread = spread.clamp(0.1, 8.0);
    let segs = 12usize;
    let mut rng = seed.wrapping_mul(2246822519) ^ 0xCAFE_BABE;

    for si in 0..n_strands {
        let ox = ((si as f32 + 0.5) / n_strands as f32 - 0.5) * spread;
        let oz = (lcg(&mut rng) - 0.5) * spread * 0.25;
        let slen = len * (0.68 + lcg(&mut rng) * 0.45);
        let phase = lcg(&mut rng) * TAU;
        let mut spine: Vec<Vec3> = Vec::with_capacity(segs + 1);
        for k in 0..=segs {
            let f = k as f32 / segs as f32;
            let mut p = Vec3::new(
                ox + (f * 5.0 + phase).sin() * 0.14,
                -f * slen,
                oz + (f * 4.0 + phase).cos() * 0.10,
            );
            // Shrinkwrap onto nearest target surface sample when `on=<target>` is provided
            if let Some(tpts) = target_pts {
                if !tpts.is_empty() {
                    let mut best = p;
                    let mut best_d2 = f32::MAX;
                    let mut best_n = Vec3::new(0.0, 0.0, 1.0);
                    let stride_t = (tpts.len() / 256).max(1);
                    for &(tp, tn) in tpts.iter().step_by(stride_t) {
                        let d2 = (tp - p).len_sq();
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best = tp;
                            best_n = tn;
                        }
                    }
                    if best_d2.is_finite() {
                        p = best + best_n * 0.035;
                    }
                }
            }
            spine.push(p);
        }
        // Ribbon stem + paired leaves along spine
        let stem_w = 0.022f32;
        let base = m.positions.len() as u32;
        for (k, &p) in spine.iter().enumerate() {
            let f = k as f32 / segs as f32;
            let nrm = Vec3::new(0.0, 0.2, 1.0).norm();
            m.push_vert(p - Vec3::new(stem_w, 0.0, 0.0), nrm, Vec2::new(0.0, f * 4.0));
            m.push_vert(p + Vec3::new(stem_w, 0.0, 0.0), nrm, Vec2::new(1.0, f * 4.0));
        }
        for k in 0..segs as u32 {
            let a = base + k * 2;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            m.push_tri(a, b, d); m.push_tri(a, d, c);
            m.push_tri(a, d, b); m.push_tri(a, c, d);
        }
        // Alternating diamond leaf cards along vine
        for k in 1..segs {
            let side = if k % 2 == 0 { 1.0f32 } else { -1.0f32 };
            let p = spine[k];
            let lsz = 0.14 * (0.75 + lcg(&mut rng) * 0.45);
            let lb = m.positions.len() as u32;
            let nrm = Vec3::new(side * 0.3, 0.4, 0.86).norm();
            m.push_vert(p, nrm, Vec2::new(0.5, 0.0));
            m.push_vert(p + Vec3::new(side * lsz * 0.6, -lsz * 0.3, lsz * 0.4), nrm, Vec2::new(0.0, 0.5));
            m.push_vert(p + Vec3::new(side * lsz * 1.1, -lsz * 0.8, 0.0), nrm, Vec2::new(0.5, 1.0));
            m.push_vert(p + Vec3::new(side * lsz * 0.6, -lsz * 0.3, -lsz * 0.4), nrm, Vec2::new(1.0, 0.5));
            m.push_tri(lb, lb + 1, lb + 2); m.push_tri(lb, lb + 2, lb + 3);
            m.push_tri(lb, lb + 2, lb + 1); m.push_tri(lb, lb + 3, lb + 2);
        }
    }
    m
}

/// Floating notched lilypad disc (+ optional multi-petal lotus blossom when `lotus=true`).
pub fn build_lilypad_mesh(radius: f32, notch_deg: f32, lotus: bool) -> Mesh {
    let mut m = Mesh::new();
    let r = radius.clamp(0.10, 4.0);
    let segs = 20usize;
    let notch = notch_deg.clamp(8.0, 75.0).to_radians();
    let start_a = notch * 0.5;
    let sweep = TAU - notch;

    let ci = m.push_vert(Vec3::new(0.0, 0.012, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5, 0.5));
    let rim_base = m.positions.len() as u32;
    for i in 0..=segs {
        let f = i as f32 / segs as f32;
        let a = start_a + f * sweep;
        let (sa, ca) = a.sin_cos();
        let ripple = 0.008 * (f * 6.0 * std::f32::consts::PI).sin().abs();
        m.push_vert(Vec3::new(ca * r, 0.02 + ripple, sa * r), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5 + ca * 0.48, 0.5 + sa * 0.48));
    }
    for i in 0..segs as u32 {
        m.push_tri(ci, rim_base + i + 1, rim_base + i);
        m.push_tri(ci, rim_base + i, rim_base + i + 1);
    }

    if lotus {
        for layer in 0..2usize {
            let petals = if layer == 0 { 8 } else { 6 };
            let pr = r * if layer == 0 { 0.44 } else { 0.28 };
            let ph = r * if layer == 0 { 0.26 } else { 0.34 };
            let a_off = layer as f32 * 0.35;
            for k in 0..petals {
                let a = a_off + (k as f32 / petals as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let rad = Vec3::new(ca, 0.0, sa);
                let tan = Vec3::new(-sa, 0.0, ca);
                let b = m.positions.len() as u32;
                let n = (rad * 0.4 + Vec3::new(0.0, 0.9, 0.0)).norm();
                m.push_vert(Vec3::new(0.0, 0.025, 0.0) + rad * (pr * 0.15), n, Vec2::new(0.5, 0.0));
                m.push_vert(Vec3::new(0.0, ph * 0.55, 0.0) + rad * (pr * 0.65) - tan * (pr * 0.32), n, Vec2::new(0.0, 0.5));
                m.push_vert(Vec3::new(0.0, ph, 0.0) + rad * pr, n, Vec2::new(0.5, 1.0));
                m.push_vert(Vec3::new(0.0, ph * 0.55, 0.0) + rad * (pr * 0.65) + tan * (pr * 0.32), n, Vec2::new(1.0, 0.5));
                m.push_tri(b, b + 1, b + 2); m.push_tri(b, b + 2, b + 3);
                m.push_tri(b, b + 2, b + 1); m.push_tri(b, b + 3, b + 2);
            }
        }
    }
    m
}
