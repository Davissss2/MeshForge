use std::sync::OnceLock;

use crate::math::{clamp01, lerp_f32};
use crate::textures::hex_to_rgb_f32;
use super::{VfxLayer, VfxStack};
use super::noise::*;

// Compute active state, normalized lifetime [0..1], and fade envelope for a layer at time `t`
pub fn eval_layer_envelope(layer: &VfxLayer, t: f32, stack_dur: f32) -> (bool, f32, f32) {
    if !layer.enabled || layer.opacity <= 1e-4 {
        return (false, 0.0, 0.0);
    }
    if t < layer.start {
        return (false, 0.0, 0.0);
    }
    let elapsed = t - layer.start;
    if layer.interval > 0.001 {
        let local_t = elapsed % layer.interval;
        let active_dur = if layer.dur > 0.001 { layer.dur } else { layer.interval };
        if local_t > active_dur {
            return (false, 1.0, 0.0);
        }
        let u = (local_t / active_dur).clamp(0.0, 1.0);
        let fin = if layer.fade_in > 1e-4 { smoothstep(0.0, layer.fade_in, u) } else { 1.0 };
        let fout = if layer.fade_out > 1e-4 { 1.0 - smoothstep(1.0 - layer.fade_out, 1.0, u) } else { 1.0 };
        (true, u, fin * fout)
    } else if layer.dur > 0.001 {
        let cycle = stack_dur.max(layer.dur);
        let local_t = elapsed % cycle;
        if local_t > layer.dur {
            return (false, 1.0, 0.0);
        }
        let u = (local_t / layer.dur).clamp(0.0, 1.0);
        let fin = if layer.fade_in > 1e-4 { smoothstep(0.0, layer.fade_in, u) } else { 1.0 };
        let fout = if layer.fade_out > 1e-4 { 1.0 - smoothstep(1.0 - layer.fade_out, 1.0, u) } else { 1.0 };
        (true, u, fin * fout)
    } else {
        let cycle = stack_dur.max(1.0);
        let u = (elapsed % cycle) / cycle;
        (true, u, 1.0)
    }
}

#[derive(Clone, Copy)]
pub(super) enum VfxPattern {
    Voronoi, Cracks, Ridged, Ring, Radial, Slash, Swirl, Flames, Sparks,
    Bolt, Rune, Trail, Smoke, Caustic, Plasma, Starburst, Hex, Scanline, Gradient,
    InkSplash, Wisps, ShockArc, Fbm,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VfxBlend {
    Add, Alpha, Mul, Erode, Screen, Distort,
}

pub(super) struct PreparedVfxLayer {
    pub(super) pattern: VfxPattern,
    blend: VfxBlend,
    c1_lin: [f32; 3],
    c2_lin: [f32; 3],
    c3_lin: Option<[f32; 3]>,
    blackbody: bool,
    tile_x: i32,
    tile_y: i32,
    scale: [f32; 2],
    pan_t: [f32; 2],
    has_rot: bool,
    sin_a: f32,
    cos_a: f32,
    polar: bool,
    warp: f32,
    curl: f32,
    cel: u8,
    contrast: f32,
    rim: f32,
    erode: f32,
    thresh: f32,
    edge_glow: f32,
    intensity: f32,
    opacity: f32,
    env_a: f32,
    seed: i32,
    needs_su_sv: bool,
    ring_radius: f32,
    slash_head: f32,
    trail_head: f32,
    rune_pulse: f32,
    bolt_sign: f32,
}

impl PreparedVfxLayer {
    #[inline]
    pub(super) fn can_cache_bolt_row(&self) -> bool {
        matches!(self.pattern, VfxPattern::Bolt) && !self.has_rot
    }
}

pub(super) fn prepare_vfx_layers(stack: &VfxStack, t: f32) -> Vec<PreparedVfxLayer> {
    let mut out = Vec::with_capacity(stack.layers.len());
    for layer in &stack.layers {
        let (active, local_u, env_a) = eval_layer_envelope(layer, t, stack.duration);
        if !active || env_a <= 1e-4 {
            continue;
        }
        let pattern = match layer.pattern.as_str() {
            "voronoi" | "cells" => VfxPattern::Voronoi,
            "cracks" | "shatter" => VfxPattern::Cracks,
            "ridged" | "lightning" => VfxPattern::Ridged,
            "ring" | "shockwave" => VfxPattern::Ring,
            "radial" | "glow" => VfxPattern::Radial,
            "slash" | "arc" => VfxPattern::Slash,
            "swirl" | "vortex" => VfxPattern::Swirl,
            "flames" | "fire" => VfxPattern::Flames,
            "sparks" | "stars" => VfxPattern::Sparks,
            "bolt" | "arc_bolt" => VfxPattern::Bolt,
            "rune" | "magic_circle" => VfxPattern::Rune,
            "trail" => VfxPattern::Trail,
            "smoke" | "cloud" => VfxPattern::Smoke,
            "caustic" => VfxPattern::Caustic,
            "plasma" => VfxPattern::Plasma,
            "starburst" | "nova" => VfxPattern::Starburst,
            "hex" => VfxPattern::Hex,
            "scanline" => VfxPattern::Scanline,
            "gradient" => VfxPattern::Gradient,
            "ink" | "splatter" | "sakuga_ink" => VfxPattern::InkSplash,
            "wisps" | "tendrils" | "aura_flow" => VfxPattern::Wisps,
            "crescent" | "anime_slash" => VfxPattern::ShockArc,
            _ => VfxPattern::Fbm,
        };
        let blend = match layer.blend.as_str() {
            "distort" => VfxBlend::Distort,
            "mul" | "mask" => VfxBlend::Mul,
            "erode" | "sub" => VfxBlend::Erode,
            "alpha" | "over" => VfxBlend::Alpha,
            "screen" => VfxBlend::Screen,
            _ => VfxBlend::Add,
        };
        let needs_su_sv = !matches!(
            pattern,
            VfxPattern::Radial | VfxPattern::Swirl | VfxPattern::Bolt | VfxPattern::Rune | VfxPattern::Gradient | VfxPattern::Starburst
        );
        let has_rot = layer.rot.abs() > 1e-4;
        let (sin_a, cos_a) = if has_rot { (layer.rot * t).to_radians().sin_cos() } else { (0.0, 1.0) };
        let has_dur = layer.dur > 0.001 || layer.interval > 0.001;
        let is_non_color = matches!(blend, VfxBlend::Distort | VfxBlend::Mul | VfxBlend::Erode);
        let c1_lin = if is_non_color { [0.0; 3] } else { srgb_to_lin_c(hex_to_rgb_f32(&layer.c1)) };
        let c2_lin = if is_non_color { [0.0; 3] } else { srgb_to_lin_c(hex_to_rgb_f32(&layer.c2)) };
        let c3_lin = if is_non_color {
            None
        } else {
            layer.c3.as_deref().map(|h| srgb_to_lin_c(hex_to_rgb_f32(h)))
        };
        let tile_x = if layer.tile || layer.polar {
            (layer.scale[0].round() as i32).max(1)
        } else {
            0
        };
        let tile_y = if layer.tile && !layer.polar {
            (layer.scale[1].round() as i32).max(1)
        } else {
            0
        };
        out.push(PreparedVfxLayer {
            pattern,
            blend,
            c1_lin,
            c2_lin,
            c3_lin,
            blackbody: layer.blackbody,
            tile_x,
            tile_y,
            scale: [
                if tile_x > 0 { tile_x as f32 } else { layer.scale[0] },
                if tile_y > 0 { tile_y as f32 } else { layer.scale[1] },
            ],
            pan_t: [layer.pan[0] * t, layer.pan[1] * t],
            has_rot,
            sin_a,
            cos_a,
            polar: layer.polar,
            warp: if blend == VfxBlend::Distort { 0.0 } else { layer.warp },
            curl: if blend == VfxBlend::Distort { 0.0 } else { layer.curl.clamp(0.0, 2.5) },
            cel: layer.cel.min(8),
            contrast: layer.contrast.clamp(0.2, 4.0),
            rim: layer.rim.clamp(0.0, 2.5),
            erode: layer.erode,
            thresh: smoothstep(0.42, 1.0, local_u) * layer.erode * 0.78,
            edge_glow: layer.edge_glow,
            intensity: layer.intensity,
            opacity: layer.opacity,
            env_a,
            seed: layer.seed,
            needs_su_sv,
            ring_radius: if has_dur { 0.14 + local_u * 0.78 } else { 0.14 + (t * 0.65).fract() * 0.78 },
            slash_head: if has_dur { local_u * 1.15 } else { (t * 0.9).fract() * 1.15 },
            trail_head: if has_dur { local_u * 1.18 } else { (t * 1.05).fract() * 1.18 },
            rune_pulse: 0.65 + 0.35 * (t * 4.5).sin(),
            bolt_sign: if layer.seed % 2 == 0 { 1.0 } else { -1.0 },
        });
    }
    out
}

#[derive(Clone, Copy)]
pub(super) struct BoltRowCache {
    main_x: f32,
    fork1_x: f32,
    fork1_mask: f32,
    fork2_x: f32,
    fork2_mask: f32,
    end_fade: f32,
}

#[inline]
fn bolt_zigzag(v: f32, segs: f32, seed: i32) -> f32 {
    let s = v * segs;
    let i0 = s.floor() as i32;
    let f = s - i0 as f32;
    let h0 = hash2(i0, 17, seed) * 2.0 - 1.0;
    let h1 = hash2(i0 + 1, 17, seed) * 2.0 - 1.0;
    h0 + (h1 - h0) * f
}

#[inline]
pub(super) fn eval_bolt_row(layer: &PreparedVfxLayer, raw_v: f32, t: f32) -> BoltRowCache {
    // Discrete per-frame flicker seed so each flipbook frame shows a crisp jagged anime bolt
    let tick = (t * 14.0).floor() as i32;
    let s_base = layer.seed.wrapping_mul(31).wrapping_add(tick.wrapping_mul(17));
    let freq_v = (layer.scale[1].abs() / 2.0).clamp(0.4, 4.0);
    let amp_u = (layer.scale[0].abs() / 3.0).clamp(0.45, 2.2);
    let vp = raw_v * freq_v + layer.pan_t[1] * 0.35;
    let zig_big = bolt_zigzag(vp, 7.0, s_base) * 0.16 * amp_u;
    let zig_mid = bolt_zigzag(vp, 17.0, s_base + 53) * 0.055 * amp_u;
    let zig_fine = bolt_zigzag(vp, 31.0, s_base + 97) * 0.018 * amp_u;
    let pin = (raw_v.clamp(0.0, 1.0) * std::f32::consts::PI).sin().clamp(0.0, 1.0);
    let pan_x = (layer.pan_t[0] * 1.2).sin() * 0.08 * pin;
    let main_x = 0.5 + pan_x + (zig_big + zig_mid + zig_fine) * (0.25 + 0.75 * pin);

    let fork1_start = 0.24 + hash2(tick, 3, layer.seed + 3) * 0.16;
    let fork1_u = ((raw_v - fork1_start) / 0.42).clamp(0.0, 1.0);
    let fork1_x = main_x + fork1_u * 0.26 * layer.bolt_sign + bolt_zigzag(vp, 19.0, s_base + 131) * 0.045 * fork1_u;
    let fork1_mask = smoothstep(fork1_start, fork1_start + 0.03, raw_v)
        * (1.0 - smoothstep(fork1_start + 0.30, fork1_start + 0.44, raw_v))
        * 0.85;

    let fork2_start = 0.46 + hash2(tick + 7, 11, layer.seed + 11) * 0.16;
    let fork2_u = ((raw_v - fork2_start) / 0.34).clamp(0.0, 1.0);
    let fork2_x = main_x - fork2_u * 0.22 * layer.bolt_sign + bolt_zigzag(vp, 23.0, s_base + 199) * 0.038 * fork2_u;
    let fork2_mask = smoothstep(fork2_start, fork2_start + 0.03, raw_v)
        * (1.0 - smoothstep(fork2_start + 0.22, fork2_start + 0.35, raw_v))
        * 0.72;

    let end_fade = smoothstep(0.04, 0.14, raw_v) * (1.0 - smoothstep(0.86, 0.96, raw_v));
    BoltRowCache { main_x, fork1_x, fork1_mask, fork2_x, fork2_mask, end_fade }
}

#[inline]
pub(super) fn eval_prepared_pattern(
    layer: &PreparedVfxLayer,
    raw_u: f32,
    raw_v: f32,
    t: f32,
    ext_warp: [f32; 2],
    bolt_row: Option<BoltRowCache>,
) -> f32 {
    if matches!(layer.pattern, VfxPattern::Gradient) {
        return clamp01(1.0 - raw_v);
    }

    let mut u = raw_u + ext_warp[0];
    let mut v = raw_v + ext_warp[1];

    if layer.has_rot {
        let dx = u - 0.5;
        let dy = v - 0.5;
        u = 0.5 + dx * layer.cos_a - dy * layer.sin_a;
        v = 0.5 + dx * layer.sin_a + dy * layer.cos_a;
    }

    let tx = layer.tile_x;
    let ty = layer.tile_y;
    let is_tiled = tx > 0 || ty > 0;

    let (su, sv) = if layer.needs_su_sv {
        let (pu, pv) = if layer.polar {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let ang = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
            let rad = (dx * dx + dy * dy).sqrt() * 2.0;
            (ang, rad)
        } else {
            (u, v)
        };
        let mut su = pu * layer.scale[0] + layer.pan_t[0];
        let mut sv = pv * layer.scale[1] + layer.pan_t[1];
        if layer.warp.abs() > 1e-4 {
            let (wx, wy) = if is_tiled {
                let wx = fbm_tile(su + 2.3, sv - 1.7, tx, ty, 3, layer.seed + 101) - 0.5;
                let wy = fbm_tile(su - 4.1, sv + 3.1, tx, ty, 3, layer.seed + 211) - 0.5;
                (wx, wy)
            } else {
                let wx = fbm(su + 2.3, sv - 1.7, 3, layer.seed + 101) - 0.5;
                let wy = fbm(su - 4.1, sv + 3.1, 3, layer.seed + 211) - 0.5;
                (wx, wy)
            };
            su += wx * layer.warp * 2.2;
            sv += wy * layer.warp * 2.2;
        }
        if layer.curl > 1e-4 {
            let (cx, cy) = if is_tiled { (su, sv - t * 0.45) } else { (su * 0.72, sv * 0.72 - t * 0.45) };
            let cv = curl2d(cx, cy, tx, ty, 2, layer.seed + 307);
            su += cv[0] * layer.curl * 0.55;
            sv += cv[1] * layer.curl * 0.55;
        }
        (su, sv)
    } else {
        (0.0, 0.0)
    };

    match layer.pattern {
        VfxPattern::Bolt => {
            let can_use_cache = !layer.has_rot && ext_warp[0].abs() < 1e-6 && ext_warp[1].abs() < 1e-6;
            let br = if can_use_cache {
                bolt_row.unwrap_or_else(|| eval_bolt_row(layer, v, t))
            } else {
                eval_bolt_row(layer, v, t)
            };
            let d_main = (u - br.main_x).abs();
            let d_fork1 = (u - br.fork1_x).abs();
            let d_fork2 = (u - br.fork2_x).abs();
            // Crisp razor-thin anime lightning core + tight electric rim (zero fat blurry vertical bands)
            let main_core = (1.0 - smoothstep(0.002, 0.015, d_main)).powf(1.6);
            let main_halo = (1.0 - smoothstep(0.008, 0.048, d_main)).powf(2.4) * 0.42;
            let fork1_val = (1.0 - smoothstep(0.002, 0.011, d_fork1)) * br.fork1_mask;
            let fork2_val = (1.0 - smoothstep(0.002, 0.009, d_fork2)) * br.fork2_mask;
            clamp01((main_core + main_halo + fork1_val + fork2_val) * br.end_fade)
        }
        VfxPattern::Voronoi => {
            let (d1, edge) = voronoi_tile(su, sv, tx, ty, layer.seed);
            let ridge = 1.0 - smoothstep(0.02, 0.24, edge);
            let c0 = (1.0 - d1).clamp(0.0, 1.0);
            clamp01(ridge * 0.85 + c0 * c0 * 0.45)
        }
        VfxPattern::Cracks => {
            // Jagged tectonic / lightning-kinked branching fracture web with tapered forks (zero blobby noodles!)
            let kx = (ridged(su * 3.6 + 1.7, sv * 3.6 - 2.3, 2, layer.seed + 71) - 0.5) * 0.24;
            let ky = (ridged(su * 3.6 - 3.1, sv * 3.6 + 1.9, 2, layer.seed + 113) - 0.5) * 0.24;
            let (_, e1) = voronoi_tile(su + kx, sv + ky, tx, ty, layer.seed);
            let (_, e2) = voronoi_tile((su + kx * 0.8) * 2.1, (sv + ky * 0.8) * 2.1 + 3.1, tx * 2, ty * 2, layer.seed + 41);
            // Variable fracture width: bright hot thick junctions tapering smoothly to hairline secondary forks
            let thick_mod = fbm(su * 1.15 + 0.7, sv * 1.15 - 1.3, 2, layer.seed + 19);
            let w1 = 0.022 + 0.050 * thick_mod;
            let primary = (1.0 - smoothstep(0.002, w1, e1)).powf(1.85);
            let fine_mask = smoothstep(0.32, 0.76, fbm(su * 1.8 - 2.1, sv * 1.8 + 4.3, 2, layer.seed + 83));
            let fine = (1.0 - smoothstep(0.001, 0.036, e2)).powf(1.9) * 0.62 * (0.35 + 0.65 * fine_mask);
            clamp01((primary + fine).powf(1.15))
        }
        VfxPattern::Ridged => {
            let r = if is_tiled { ridged_tile(su, sv, tx, ty, 4, layer.seed) } else { ridged(su, sv, 4, layer.seed) };
            smoothstep(0.42, 0.92, r).powf(1.5)
        }
        VfxPattern::Ring => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            // Clean hollow-center shockwave ring with crisp anime leading edge (zero muddy Voronoi grid)
            let ang = dy.atan2(dx);
            let w_noise = if layer.warp > 0.05 {
                ((ang * 6.0 + t * 3.0).sin() * 0.5 + (fbm(su * 2.0, sv * 2.0, 2, layer.seed) - 0.5)) * 0.032 * layer.warp
            } else {
                0.0
            };
            let rr = layer.ring_radius.clamp(0.14, 0.86);
            let delta = r + w_noise - rr;
            // Sharp outer shock front, slender inner taper, strictly hollow center
            let width = if delta >= 0.0 { 0.055 } else { 0.095 };
            let ring_val = (1.0 - smoothstep(0.006, width, delta.abs())).powf(1.35);
            let hollow = smoothstep((rr - 0.18).max(0.02), (rr - 0.04).max(0.05), r);
            let outer_cut = 1.0 - smoothstep(0.84, 0.98, r);
            clamp01(ring_val * hollow * outer_cut)
        }
        VfxPattern::Radial => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            clamp01((1.0 - smoothstep(0.08, 0.92, r)).max(0.0).powf(1.65))
        }
        VfxPattern::Slash => {
            let edge_v = 1.0 - (v - 0.52).abs() * 2.15;
            let v_mask = smoothstep(0.0, 0.75, edge_v);
            let head_pos = layer.slash_head;
            let tail = smoothstep(head_pos - 0.72, head_pos - 0.06, raw_u) * (1.0 - smoothstep(head_pos - 0.04, head_pos + 0.08, raw_u));
            let streak = ridged(su * 2.2, sv * 1.4, 3, layer.seed);
            let cl = (1.0 - (v - 0.62).abs() * 6.0).clamp(0.0, 1.0);
            clamp01((v_mask * (0.35 + 0.85 * streak) + cl * cl * 0.6) * (0.25 + 0.95 * tail))
        }
        VfxPattern::Swirl => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            let twist = layer.scale[1].max(1.0) * 2.2;
            let base_ang = dy.atan2(dx);
            let ang = base_ang + r.powf(0.84) * twist - t * 2.4;
            let arm_n = layer.scale[0].max(2.0).round();
            // Seamless rotated-polar Cartesian lookup (ZERO +-PI horizontal branch-cut seam!)
            let (sa, ca) = ang.sin_cos();
            let px = ca * r * 2.8;
            let py = sa * r * 2.8;
            let f1 = fbm(px + 1.3, py - 0.7, 3, layer.seed);
            let rd = ridged(px * 1.55 + f1 * 0.85, py * 1.55 - f1 * 0.85, 3, layer.seed + 29);
            // Bounded sinuous angular warp preserves legible grand-design spiral arms even at high warp
            let warp_scale = (0.32 + layer.warp.clamp(0.0, 1.5) * 0.52) / arm_n.max(1.0);
            let warped_ang = ang + (f1 - 0.5) * warp_scale;
            // `curl` controls arm sharpness & contrasting dark dust-lane carving (0=soft nebula, 1=crisp grand-design arms)
            let arm_sharp = 1.45 + layer.curl.clamp(0.0, 1.5) * 2.85;
            let arms = ((warped_ang * arm_n).sin() * 0.5 + 0.5).powf(arm_sharp);
            let lane_fill = (1.0 - layer.curl.clamp(0.0, 1.0) * 0.68).max(0.10);
            let inner_hole = smoothstep(0.04, 0.20, r);
            let outer_fade = 1.0 - smoothstep(0.62, 0.98, r);
            clamp01((arms * (0.54 + 0.82 * rd) + rd * 0.30 * f1 * lane_fill) * inner_hole * outer_fade * 1.28)
        }
        VfxPattern::Flames => {
            // Double-domain curl-fluid warp for organic turbulent flames from frame 0 through frame 15 (no smooth circular fallback!)
            let qx = fbm(su + 1.3, sv + 0.7 - t * 1.15, 3, layer.seed + 19) - 0.5;
            let qy = fbm(su - 2.1, sv + 1.9 - t * 1.35, 3, layer.seed + 37) - 0.5;
            let wx = su + qx * 1.85;
            let wy = sv + qy * 1.85;
            let n = if is_tiled { fbm_tile(wx, wy, tx, ty, 4, layer.seed) } else { fbm(wx, wy, 4, layer.seed) };
            let wisp = fbm(wx * 2.25 + qy * 1.25, wy * 1.85 - t * 1.65, 3, layer.seed + 7);
            let ridge = ridged(wx * 1.6 + qx * 0.8, wy * 1.5 - t * 1.25, 3, layer.seed + 53);
            let billow = smoothstep(0.14, 0.86, n * 0.50 + wisp * 0.35 + ridge * 0.32);
            // Strongly warped organic radial envelope (honoring rot + ext_warp) so erosion ALWAYS breaks into jagged flame wisps
            let dx = u - 0.5;
            let dy = v - 0.52;
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            let turb_r = r + (n - 0.5) * 0.68 + (wisp - 0.5) * 0.48 + (ridge - 0.5) * 0.30;
            let env = (1.0 - smoothstep(0.24, 0.98, turb_r)).max(0.0);
            clamp01(billow * (0.45 + 0.85 * ridge) * env * 1.55)
        }
        VfxPattern::Sparks => {
            let streak = ridged(su * 2.2, sv * 0.45 - t * 1.4, 3, layer.seed);
            let fine = ridged(su * 5.2 + 1.7, sv * 0.8 - t * 2.2, 2, layer.seed + 31);
            let mask = smoothstep(0.66, 0.96, streak) * smoothstep(0.45, 0.9, fine);
            let flicker = 0.65 + 0.35 * vnoise(su * 0.9, sv * 0.9 + t * 4.5, layer.seed + 53);
            clamp01(mask * flicker * 1.55)
        }
        VfxPattern::Rune => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            let ang = dy.atan2(dx) + t * 0.85;
            let ring_outer = 1.0 - smoothstep(0.008, 0.036, (r - 0.84).abs());
            let ring_mid = 1.0 - smoothstep(0.006, 0.028, (r - 0.62).abs());
            let ring_in = 1.0 - smoothstep(0.006, 0.026, (r - 0.34).abs());
            let ticks = smoothstep(0.68, 0.94, (ang * 12.0).cos().abs()) * smoothstep(0.62, 0.68, r) * (1.0 - smoothstep(0.79, 0.84, r));
            let star6 = 1.0 - smoothstep(0.02, 0.09, (r - 0.48 - 0.14 * (ang * 6.0).cos()).abs());
            let cp = 1.0 - smoothstep(0.0, 0.28, r);
            let core_pulse = cp * cp * layer.rune_pulse;
            clamp01((ring_outer + ring_mid * 0.85 + ring_in * 0.9 + ticks * 0.75 + star6 * 0.85 + core_pulse * 0.8) * (1.0 - smoothstep(0.92, 1.0, r)))
        }
        VfxPattern::Trail => {
            let head = layer.trail_head;
            let tail_mask = smoothstep(head - 0.78, head - 0.05, raw_u) * (1.0 - smoothstep(head - 0.03, head + 0.06, raw_u));
            let taper_w = 0.08 + 0.36 * smoothstep(head - 0.78, head - 0.08, raw_u);
            let dist_v = (raw_v - 0.56).abs();
            let blade = 1.0 - smoothstep(taper_w * 0.25, taper_w, dist_v);
            let sharp_lead = (1.0 - smoothstep(0.005, 0.055, (raw_v - (0.56 + taper_w * 0.55)).abs())).powf(1.4);
            let streaks = smoothstep(0.32, 0.82, ridged(su * 3.0, sv * 1.8, 3, layer.seed));
            clamp01((blade * (0.45 + 0.75 * streaks) + sharp_lead * 0.9) * tail_mask)
        }
        VfxPattern::Smoke => {
            let n1 = if is_tiled { fbm_tile(su, sv, tx, ty, 4, layer.seed) } else { fbm(su, sv, 4, layer.seed) };
            let n2 = if is_tiled {
                fbm_tile(su * 2.0 + n1 * 1.4, sv * 2.0 - t * 0.7, tx * 2, ty * 2, 3, layer.seed + 37)
            } else {
                fbm(su * 2.1 + n1 * 1.4, sv * 2.1 - t * 0.7, 3, layer.seed + 37)
            };
            let dx = raw_u - 0.5;
            let dy = raw_v - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0 + (n1 - 0.5) * 0.35;
            let rad = 1.0 - smoothstep(0.28, 0.94, r);
            clamp01(smoothstep(0.24, 0.76, n1 * 0.55 + n2 * 0.55) * rad)
        }
        VfxPattern::InkSplash => {
            // Sharp calligraphic sakuga ink / cursed-energy splatter with wispy filaments
            let (cx, cy) = if is_tiled { (su, sv - t * 0.6) } else { (su * 0.85, sv * 0.85 - t * 0.6) };
            let c_flow = curl2d(cx, cy, tx, ty, 2, layer.seed + 79);
            let ix = su + c_flow[0] * 0.65;
            let iy = sv + c_flow[1] * 0.65;
            let base = if is_tiled { fbm_tile(ix, iy, tx, ty, 4, layer.seed) } else { fbm(ix, iy, 4, layer.seed) };
            let (_, edge) = if is_tiled {
                voronoi_tile(ix, iy, tx, ty, layer.seed + 17)
            } else {
                voronoi_tile(ix * 1.4, iy * 1.4, 0, 0, layer.seed + 17)
            };
            let drops = 1.0 - smoothstep(0.05, 0.24, edge);
            let raw = base * 0.72 + drops * 0.42;
            smoothstep(0.46, 0.58, raw)
        }
        VfxPattern::Wisps => {
            // Elongated curl-advected anime energy streaks (seamless along U/V when tiled!)
            let n1 = if is_tiled {
                ridged_tile(su, if ty > 0 { sv } else { sv * 0.65 }, tx, ty, 4, layer.seed)
            } else {
                ridged(su, sv * 0.65, 4, layer.seed)
            };
            let n2 = if is_tiled {
                fbm_tile(su * 2.0, sv * if ty > 0 { 2.0 } else { 1.2 } - t * 1.2, tx * 2, ty * 2, 3, layer.seed + 53)
            } else {
                fbm(su * 1.8, sv * 1.2 - t * 1.2, 3, layer.seed + 53)
            };
            let v_band = 1.0 - ((raw_v - 0.5).abs() * 2.0);
            let v_mask = smoothstep(0.02, 0.58, v_band);
            let core = (1.0 - smoothstep(0.02, 0.26, (raw_v - 0.5).abs())).powf(1.8);
            let streak = smoothstep(0.28, 0.86, n1 * 0.68 + n2 * 0.45);
            clamp01((streak * v_mask + core * 0.55 * n1) * 1.25)
        }
        VfxPattern::ShockArc => {
            // Calligraphic tapered anime crescent slash with razor hot leading edge & serrated tail
            let head = layer.slash_head;
            let tail_u = smoothstep(head - 0.82, head - 0.08, raw_u) * (1.0 - smoothstep(head - 0.02, head + 0.08, raw_u));
            let arc_taper = (raw_u * std::f32::consts::PI).sin().max(0.0).powf(0.55);
            let serrate = ridged(su * 2.8, sv * 0.85, 3, layer.seed + 13);
            let v_off = raw_v - 0.56;
            let lead = (1.0 - smoothstep(0.004, 0.065, (v_off - 0.22 * arc_taper).abs())).powf(1.5);
            let body_w = (0.34 * arc_taper).max(0.04);
            let body = (1.0 - smoothstep(body_w * 0.2, body_w, v_off.abs())) * smoothstep(0.22, 0.82, serrate);
            clamp01((lead * 1.15 + body * 0.95) * (0.28 + 0.92 * tail_u))
        }
        VfxPattern::Caustic => {
            let (_, e1) = voronoi_tile(su, sv, tx, ty, layer.seed);
            let (_, e2) = voronoi_tile(su * 2.0, sv * if ty > 0 { 2.0 } else { 1.35 } - t * 0.6, tx * 2, ty * 2, layer.seed + 29);
            let web = (1.0 - smoothstep(0.01, 0.14, e1)) * 0.7 + (1.0 - smoothstep(0.01, 0.14, e2)) * 0.7;
            clamp01(web.powf(1.25))
        }
        VfxPattern::Plasma => {
            let qx = if is_tiled { fbm_tile(su, sv, tx, ty, 3, layer.seed) } else { fbm(su, sv, 3, layer.seed) };
            let qy = if is_tiled { fbm_tile(su + 2.0, sv + 1.3 - t * 0.8, tx, ty, 3, layer.seed + 19) } else { fbm(su + 2.0, sv + 1.3 - t * 0.8, 3, layer.seed + 19) };
            let p = if is_tiled { fbm_tile(su + qx * 1.8, sv + qy * 1.8 - t * 0.5, tx, ty, 4, layer.seed + 43) } else { fbm(su + qx * 1.8, sv + qy * 1.8 - t * 0.5, 4, layer.seed + 43) };
            let r = if is_tiled { ridged_tile(su + qx * 1.4, sv + qy * 1.4, tx, ty, 3, layer.seed + 71) } else { ridged(su + qx * 1.4, sv + qy * 1.4, 3, layer.seed + 71) };
            clamp01(smoothstep(0.24, 0.84, p * 0.6 + r * 0.55))
        }
        VfxPattern::Starburst => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            let ang = dy.atan2(dx) + t * 0.6;
            let spokes = layer.scale[0].max(4.0);
            let ray1 = ((ang * spokes).cos() * 0.5 + 0.5).powf(4.0);
            let ray2 = (((ang + 0.35) * (spokes * 0.5)).cos() * 0.5 + 0.5).powf(6.0);
            let core = (1.0 - smoothstep(0.0, 0.34, r)).powf(1.8);
            let falloff = (1.0 - smoothstep(0.05, 0.96, r)).powf(1.3);
            clamp01(core + (ray1 * 0.75 + ray2 * 0.55) * falloff)
        }
        VfxPattern::Hex => {
            // Exact seamless Euclidean honeycomb hexagon SDF (dual offset lattice)
            let s_x = 1.0f32;
            let s_y = 1.7320508f32;
            let ax = (su / s_x - (su / s_x + 0.5).floor()) * s_x;
            let ay = (sv / s_y - (sv / s_y + 0.5).floor()) * s_y;
            let b_u = su - 0.5 * s_x;
            let b_v = sv - 0.5 * s_y;
            let bx = (b_u / s_x - (b_u / s_x + 0.5).floor()) * s_x;
            let by = (b_v / s_y - (b_v / s_y + 0.5).floor()) * s_y;
            let (hx, hy) = if ax * ax + ay * ay < bx * bx + by * by { (ax, ay) } else { (bx, by) };
            let px = hx.abs();
            let py = hy.abs();
            let d = (px * 0.5 + py * 0.8660254).max(px);
            let border = smoothstep(0.42, 0.495, d);
            let core_glow = (1.0 - smoothstep(0.32, 0.49, d)) * 0.14;
            clamp01(border + core_glow)
        }
        VfxPattern::Scanline => {
            let s0 = (sv * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            clamp01(0.25 + 0.75 * s0 * s0)
        }
        VfxPattern::Fbm => {
            let n = if is_tiled { fbm_tile(su, sv, tx, ty, 4, layer.seed) } else { fbm(su, sv, 4, layer.seed) };
            smoothstep(0.22, 0.82, n)
        }
        VfxPattern::Gradient => 0.0,
    }
}

#[inline]
pub(super) fn srgb_to_lin_c(c: [f32; 3]) -> [f32; 3] {
    let f = |x: f32| x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878);
    [f(c[0]), f(c[1]), f(c[2])]
}

#[inline]
pub(super) fn eval_prepared_pixel(
    layers: &[PreparedVfxLayer],
    bolt_rows: &[Option<BoltRowCache>],
    u: f32,
    v: f32,
    t: f32,
) -> ([f32; 3], f32) {
    let mut acc_rgb = [0.0f32; 3];
    let mut acc_a = 0.0f32;
    let mut ext_warp = [0.0f32; 2];

    for (li, layer) in layers.iter().enumerate() {
        let br = bolt_rows.get(li).copied().flatten();
        let raw_val = eval_prepared_pattern(layer, u, v, t, ext_warp, br);
        let mut val = if (layer.contrast - 1.0).abs() > 1e-3 {
            clamp01((raw_val - 0.5) * layer.contrast + 0.5)
        } else {
            raw_val
        };
        if layer.cel >= 2 && !matches!(layer.blend, VfxBlend::Distort | VfxBlend::Mul | VfxBlend::Erode) {
            // Smooth-stepped Sakuga anime cel quantization (crisp bands with 0 jagged pixel aliasing)
            let steps = layer.cel as f32;
            let x = val * steps;
            let idx = x.floor();
            let f = x - idx;
            let crisp = smoothstep(0.38, 0.62, f);
            val = clamp01((idx + crisp) / steps);
        }

        if layer.blend == VfxBlend::Distort {
            let v2 = eval_prepared_pattern(layer, u + 0.17, v + 0.29, t, [0.0, 0.0], None);
            let strength = layer.opacity * layer.env_a * 0.22;
            ext_warp[0] += (val - 0.5) * strength;
            ext_warp[1] += (v2 - 0.5) * strength;
            continue;
        }

        if layer.blend == VfxBlend::Mul {
            let m = lerp_f32(1.0, val * layer.env_a, layer.opacity);
            acc_rgb[0] *= m; acc_rgb[1] *= m; acc_rgb[2] *= m; acc_a *= m;
            continue;
        }

        if layer.blend == VfxBlend::Erode {
            let sub_k = clamp01(val * layer.opacity * layer.env_a);
            acc_a = (acc_a - sub_k).max(0.0);
            let keep = 1.0 - sub_k * 0.85;
            acc_rgb[0] *= keep; acc_rgb[1] *= keep; acc_rgb[2] *= keep;
            continue;
        }

        let (mut la, edge_boost) = if layer.erode > 0.001 {
            let thresh = layer.thresh;
            let cut = smoothstep(thresh, thresh + 0.16, val);
            let edge = smoothstep(thresh - 0.03, thresh + 0.05, val) * (1.0 - smoothstep(thresh + 0.05, thresh + 0.18, val));
            (cut, edge * layer.edge_glow)
        } else {
            (val, 0.0)
        };
        la = clamp01(la * layer.opacity * layer.env_a);

        // 2D directional light self-shadowing & rim highlight for volumetric smoke/clouds
        let mut dir_shade = 1.0f32;
        if layer.rim > 0.01 && la > 0.02 {
            let vx = eval_prepared_pattern(layer, u + 0.018, v, t, ext_warp, br);
            let vy = eval_prepared_pattern(layer, u, v - 0.018, t, ext_warp, br);
            // Light from top-left (-0.7, -0.7): denser towards bottom-right = sunlit crest!
            let grad_l = ((val - vx) * 0.7 + (val - vy) * 0.7) * 6.5;
            dir_shade = (0.62 + clamp01(grad_l * 0.5 + 0.5) * (0.65 * layer.rim)).clamp(0.32, 1.85);
        }

        let c1 = layer.c1_lin;
        let c2 = layer.c2_lin;
        let heat = clamp01(val * 1.18 + edge_boost * 0.45);
        let mult = layer.intensity * (1.0 + edge_boost * 2.4) * dir_shade;
        let lrgb = if layer.blackbody {
            // 4-stop physical blackbody ramp: soot/ember -> deep c1 -> bright c2 -> incandescent white-gold
            let s1 = smoothstep(0.08, 0.42, heat);
            let s2 = smoothstep(0.38, 0.74, heat);
            let s3 = smoothstep(0.72, 0.98, heat);
            let c3 = layer.c3_lin.unwrap_or([1.45, 1.32, 1.05]);
            let mut rgb = [0.0f32; 3];
            for ch in 0..3 {
                let dark = c1[ch] * 0.14;
                let a = lerp_f32(dark, c1[ch], s1);
                let b = lerp_f32(a, c2[ch], s2);
                rgb[ch] = lerp_f32(b, c3[ch], s3) * mult;
            }
            rgb
        } else if let Some(c3) = layer.c3_lin {
            // Preserve rich saturated c1 -> c2 hues across 80% of energy body; reserve white-hot c3 strictly for filament peaks!
            let s1 = smoothstep(0.14, 0.68, heat);
            let s2 = smoothstep(0.76, 0.99, heat);
            [
                lerp_f32(lerp_f32(c1[0] * 0.65, c2[0], s1), c3[0] * 1.15, s2) * mult,
                lerp_f32(lerp_f32(c1[1] * 0.65, c2[1], s1), c3[1] * 1.15, s2) * mult,
                lerp_f32(lerp_f32(c1[2] * 0.65, c2[2], s1), c3[2] * 1.15, s2) * mult,
            ]
        } else {
            let core_hot = smoothstep(0.84, 1.0, heat);
            let mid_t = smoothstep(0.18, 0.80, heat);
            [
                lerp_f32(lerp_f32(c1[0] * 0.65, c2[0], mid_t), 1.25, core_hot * 0.45) * mult,
                lerp_f32(lerp_f32(c1[1] * 0.65, c2[1], mid_t), 1.20, core_hot * 0.45) * mult,
                lerp_f32(lerp_f32(c1[2] * 0.65, c2[2], mid_t), 1.15, core_hot * 0.45) * mult,
            ]
        };

        match layer.blend {
            VfxBlend::Alpha => {
                // True Porter-Duff premultiplied `over` compositing (eliminates dark black halos)
                let out_a = clamp01(la + acc_a * (1.0 - la));
                if out_a > 1e-5 {
                    let inv_a = 1.0 / out_a;
                    let dst_w = acc_a * (1.0 - la);
                    acc_rgb[0] = (lrgb[0] * la + acc_rgb[0] * dst_w) * inv_a;
                    acc_rgb[1] = (lrgb[1] * la + acc_rgb[1] * dst_w) * inv_a;
                    acc_rgb[2] = (lrgb[2] * la + acc_rgb[2] * dst_w) * inv_a;
                }
                acc_a = out_a;
            }
            VfxBlend::Screen => {
                let s0 = clamp01(lrgb[0] * la);
                let s1 = clamp01(lrgb[1] * la);
                let s2 = clamp01(lrgb[2] * la);
                acc_rgb[0] += s0 * (1.0 - clamp01(acc_rgb[0]));
                acc_rgb[1] += s1 * (1.0 - clamp01(acc_rgb[1]));
                acc_rgb[2] += s2 * (1.0 - clamp01(acc_rgb[2]));
                acc_a = clamp01(acc_a + la * (1.0 - acc_a));
            }
            _ => {
                acc_rgb[0] += lrgb[0] * la;
                acc_rgb[1] += lrgb[1] * la;
                acc_rgb[2] += lrgb[2] * la;
                acc_a = clamp01(acc_a + la * 0.85);
            }
        }
    }

    (acc_rgb, clamp01(acc_a))
}

// Evaluate stacked AAA VFX layers at (u, v, t) -> (linear HDR RGB, alpha 0..1)
#[allow(dead_code)]
pub fn eval_vfx_pixel(stack: &VfxStack, u: f32, v: f32, t: f32) -> ([f32; 3], f32) {
    let layers = prepare_vfx_layers(stack, t);
    eval_prepared_pixel(&layers, &[], u, v, t)
}

pub(super) fn srgb_lut() -> &'static [u8; 4097] {
    static LUT: OnceLock<[u8; 4097]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0u8; 4097];
        for i in 0..=4096 {
            t[i] = ((i as f32 / 4096.0).powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        t
    })
}

#[inline]
pub(super) fn tonemap_u8_lut(v: f32, lut: &[u8; 4097]) -> u8 {
    let x = v.max(0.0);
    let mapped = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
    lut[(mapped * 4096.0) as usize]
}
