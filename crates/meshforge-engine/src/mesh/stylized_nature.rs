//! Layer-1 Universal Parametric Stylized Nature & Vegetation Primitives:
//! - `build_stylized_tree_parts`: tapered root-flared branching trunk + soft sculpted cluster canopy
//!   with unified ellipsoid normals, vertical/radial color+AO gradient, and optional alpha `leaf_cards`.
//! - `build_bush_cluster_parts`: grounded multi-lobe sculpted shrub + optional blossoms/berries & leaf cards.
//! - `build_stylized_rock_mesh`: smooth-beveled planar-faceted rock cluster with vertical gradient, AO & moss.
//! - `build_flower_patch_parts`: grounded meadow flower patch (curved stems, broad basal leaves, cupped blooms).
//! Zero hardcoded themes: every biome/style is controlled purely via DSL parameters & deterministic `seed`.

use std::f32::consts::{PI, TAU};

use crate::math::{clamp01, lerp_f32, Vec2, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::arch_env::fbm3;
use super::botanical::{build_branch_skeleton, BranchTip, TreeParams};
use super::botanical_foliage::{build_foliage_cards, FoliageClusterParams};
use super::vcolor::bake_vertex_ao;
use super::{ensure_outward_winding, Mesh};

#[inline]
fn lcg(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*rng >> 40) as u32) as f32 / 16_777_216.0
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = clamp01(t);
    [lerp_f32(a[0], b[0], k), lerp_f32(a[1], b[1], k), lerp_f32(a[2], b[2], k)]
}

#[inline]
fn eval_3stop(bot: [f32; 3], mid: [f32; 3], top: [f32; 3], t: f32) -> [f32; 3] {
    let k = clamp01(t);
    if k < 0.5 {
        lerp_rgb(bot, mid, k * 2.0)
    } else {
        lerp_rgb(mid, top, (k - 0.5) * 2.0)
    }
}

fn mid_hex_rgb(bot: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    lerp_rgb(bot, top, 0.52)
}

/// Appends one smoothly sculpted plump ellipsoid lobe with low-frequency organic fBm silhouette waves.
#[allow(clippy::too_many_arguments)]
fn append_sculpted_lobe(
    out: &mut Mesh,
    center: Vec3,
    radii: Vec3,
    seg_u: usize,
    seg_v: usize,
    noise_amp: f32,
    noise_freq: f32,
    seed: u64,
    lobe_id: usize,
) -> (usize, usize) {
    let su = seg_u.clamp(8, 28);
    let sv = seg_v.clamp(6, 20);
    let start_v = out.positions.len();
    let base = start_v as u32;
    let lobe_seed = seed.wrapping_add((lobe_id as u64).wrapping_mul(7919));

    for iv in 0..=sv {
        let fv = iv as f32 / sv as f32;
        let phi = fv * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        for iu in 0..=su {
            let fu = iu as f32 / su as f32;
            let theta = fu * TAU;
            let (st, ct) = theta.sin_cos();
            let dir = Vec3::new(sp * ct, cp, sp * st);
            // Smooth 2-octave fBm creates hand-sculpted puffy clusters instead of sterile spheres
            let n_disp = if noise_amp > 1e-4 {
                let n1 = fbm3(dir * noise_freq + Vec3::new(1.7, -0.9, 2.3), lobe_seed, 2);
                1.0 + n1 * noise_amp
            } else {
                1.0
            };
            // Subtle bottom flattening makes clusters sit plump and cozy
            let squash = if dir.y < 0.0 { 1.0 - (-dir.y) * 0.14 } else { 1.0 };
            let local = Vec3::new(
                dir.x * radii.x * n_disp,
                dir.y * radii.y * n_disp * squash,
                dir.z * radii.z * n_disp,
            );
            let p = center + local;
            let n = Vec3::new(
                local.x / (radii.x * radii.x).max(1e-4),
                local.y / (radii.y * radii.y).max(1e-4),
                local.z / (radii.z * radii.z).max(1e-4),
            )
            .norm();
            out.push_vert(p, n, Vec2::new(fu, fv));
            out.colors.push([1.0, 1.0, 1.0, 1.0]);
        }
    }

    let stride = (su + 1) as u32;
    for iv in 0..sv as u32 {
        for iu in 0..su as u32 {
            let a = base + iv * stride + iu;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            out.push_tri(a, b, d);
            out.push_tri(a, d, c);
        }
    }
    (start_v, out.positions.len())
}

/// Transfers unified outward canopy ellipsoid normals & paints vertical+radial warm-shadow-to-sunlit color/AO gradient.
fn shade_foliage_cluster_mesh(
    mesh: &mut Mesh,
    lobe_ranges: &[(usize, usize, Vec3, Vec3)],
    bot_rgb: [f32; 3],
    mid_rgb: [f32; 3],
    top_rgb: [f32; 3],
    normal_blend: f32,
    ao_depth: f32,
) {
    if mesh.positions.is_empty() {
        return;
    }
    mesh.compute_smooth_normals();
    let (mn, mx) = mesh.bounds();
    let mid = (mn + mx) * 0.5;
    let center = Vec3::new(mid.x, mid.y - (mx.y - mn.y) * 0.08, mid.z);
    let rx = ((mx.x - mn.x) * 0.5).max(0.15);
    let ry = ((mx.y - mn.y) * 0.5).max(0.15);
    let rz = ((mx.z - mn.z) * 0.5).max(0.15);
    let inv_rx2 = 1.0 / (rx * rx);
    let inv_ry2 = 1.0 / (ry * ry);
    let inv_rz2 = 1.0 / (rz * rz);
    let span_y = (mx.y - mn.y).max(1e-4);
    let nb = clamp01(normal_blend);
    let ao_d = ao_depth.clamp(0.0, 0.75);

    if mesh.colors.len() != mesh.positions.len() {
        mesh.colors.resize(mesh.positions.len(), [1.0, 1.0, 1.0, 1.0]);
    }

    for &(v0, v1, l_ctr, l_rad) in lobe_ranges {
        for i in v0..v1.min(mesh.positions.len()) {
            let p = Vec3::from_arr(mesh.positions[i]);
            let d = p - center;
            let proxy_raw = Vec3::new(d.x * inv_rx2, d.y * inv_ry2 + 0.16 / ry, d.z * inv_rz2);
            let proxy_n = if proxy_raw.len() > 1e-5 { proxy_raw.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
            let cur_n = Vec3::from_arr(mesh.normals[i]);
            let blended_n = (cur_n * (1.0 - nb) + proxy_n * nb).norm();
            mesh.normals[i] = blended_n.to_arr();

            // Vertical crown gradient + subtle local-lobe height + radial depth AO
            let ty = clamp01((p.y - mn.y) / span_y);
            let ly = clamp01(((p.y - l_ctr.y) / l_rad.y.max(0.1)) * 0.5 + 0.5);
            let rad_norm = ((d.x / rx).powi(2) + (d.y / ry).powi(2) + (d.z / rz).powi(2)).sqrt();
            let outer = clamp01(rad_norm * 0.85);
            let sun_n = clamp01(blended_n.y * 0.5 + 0.5);

            // Smooth vertical + sunlit gradient
            let t_col = clamp01(ty * 0.58 + ly * 0.22 + sun_n * 0.15 + outer * 0.08);
            let base_c = eval_3stop(bot_rgb, mid_rgb, top_rgb, t_col);

            // Warm interior crevice AO (never turns muddy black; slightly warms shadow underside)
            let cavity_occ = (1.0 - outer) * (1.0 - ty * 0.65);
            let under_occ = (1.0 - sun_n) * (1.0 - ty) * 0.55;
            let ao = (1.0 - (cavity_occ * 0.65 + under_occ * 0.55) * ao_d).clamp(0.56, 1.0);
            let sun_lift = 1.0 + (ty * sun_n).powf(1.6) * 0.10;
            mesh.colors[i] = [
                (base_c[0] * (ao + (1.0 - ao) * 0.14) * sun_lift).clamp(0.0, 1.25),
                (base_c[1] * ao * sun_lift).clamp(0.0, 1.25),
                (base_c[2] * (ao * 0.96) * sun_lift).clamp(0.0, 1.25),
                1.0,
            ];
        }
    }
}

#[derive(Clone, Debug)]
pub struct StylizedTreeParams {
    pub height: f32,
    pub radius: f32,
    pub taper: f32,
    pub levels: u32,
    pub splits: u32,
    pub roots: u32,
    pub flare: f32,
    pub clusters: u32,
    pub crown_r: f32,
    pub crown_h: f32,
    pub puff_seg: u32,
    pub leaf_cards: bool,
    pub cards_only: bool,
    pub cards: u32,
    pub card_sz: f32,
    pub bark_bot: String,
    pub bark_top: String,
    pub leaf_bot: String,
    pub leaf_mid: Option<String>,
    pub leaf_top: String,
    pub seed: u64,
    pub bake_ao: bool,
}

impl Default for StylizedTreeParams {
    fn default() -> Self {
        Self {
            height: 4.6,
            radius: 0.28,
            taper: 0.58,
            levels: 2,
            splits: 3,
            roots: 4,
            flare: 0.68,
            clusters: 7,
            crown_r: 1.85,
            crown_h: 1.55,
            puff_seg: 14,
            leaf_cards: false,
            cards_only: false,
            cards: 42,
            card_sz: 0.88,
            bark_bot: "#4d2f1d".into(),
            bark_top: "#8a5a3a".into(),
            leaf_bot: "#256632".into(),
            leaf_mid: None,
            leaf_top: "#84e35c".into(),
            seed: 42,
            bake_ao: true,
        }
    }
}

/// Builds `(trunk_mesh, cluster_canopy_mesh, optional_leaf_cards_mesh)` for `tree_stylized`.
pub fn build_stylized_tree_parts(p: &StylizedTreeParams) -> (Mesh, Mesh, Option<Mesh>) {
    let mut rng = p.seed.wrapping_mul(6364136223846793005) ^ 0x9E37_79B9_7F4A_7C15;
    // Harmonious seed variation (±10% height/crown) so seed=1..5 form a cohesive grove immediately
    let h_var = 0.91 + lcg(&mut rng) * 0.18;
    let r_var = 0.92 + lcg(&mut rng) * 0.16;
    let eff_h = (p.height * h_var).clamp(1.2, 24.0);
    let eff_r = (p.radius * r_var).clamp(0.06, 2.0);
    let eff_cr = (p.crown_r * r_var).clamp(0.5, 12.0);
    let eff_ch = (p.crown_h * h_var).clamp(0.4, 10.0);

    let tp = TreeParams {
        height: eff_h * 0.82,
        radius: eff_r,
        taper: p.taper.clamp(0.35, 0.85),
        levels: p.levels.clamp(1, 3),
        splits: p.splits.clamp(2, 5),
        spread_deg: 34.0 + lcg(&mut rng) * 10.0,
        gnarl: 0.16 + lcg(&mut rng) * 0.08,
        droop: 0.04,
        roots: p.roots.clamp(3, 7),
        radial_segs: 10,
        seed: p.seed,
        trunk_frac: 0.46,
        flare: p.flare.clamp(0.15, 1.25),
        bark_bump: 0.022,
        up_bias: 0.42,
        crown_aspect: (eff_cr / eff_ch).clamp(0.65, 1.85),
    };
    let (mut trunk, tips) = build_branch_skeleton(&tp);

    // Apply warm bottom-to-top trunk color gradient while preserving root buttress AO
    let bb = hex_to_rgb_f32(&p.bark_bot);
    let bt = hex_to_rgb_f32(&p.bark_top);
    let (tmn, tmx) = trunk.bounds();
    let t_span = (tmx.y - tmn.y).max(1e-4);
    if trunk.colors.len() != trunk.positions.len() {
        trunk.colors.resize(trunk.positions.len(), [1.0, 1.0, 1.0, 1.0]);
    }
    for i in 0..trunk.positions.len() {
        let ty = clamp01((trunk.positions[i][1] - tmn.y) / t_span);
        let grad = lerp_rgb(bb, bt, ty.powf(0.75));
        let prev_ao = trunk.colors[i][0].clamp(0.60, 1.0);
        trunk.colors[i] = [grad[0] * prev_ao, grad[1] * prev_ao, grad[2] * prev_ao, 1.0];
    }
    if p.bake_ao {
        bake_vertex_ao(&mut trunk, 0.28);
    }

    let lb = hex_to_rgb_f32(&p.leaf_bot);
    let lt = hex_to_rgb_f32(&p.leaf_top);
    let lm = p.leaf_mid.as_deref().map(hex_to_rgb_f32).unwrap_or_else(|| mid_hex_rgb(lb, lt));

    // Anchor crown around upper branch tips
    let crown_anchor = if !tips.is_empty() {
        let mut sum = Vec3::ZERO;
        let mut max_y = f32::MIN;
        for t in &tips {
            sum = sum + t.pos;
            max_y = max_y.max(t.pos.y);
        }
        let avg = sum * (1.0 / tips.len() as f32);
        Vec3::new(avg.x, lerp_f32(avg.y, max_y, 0.45), avg.z)
    } else {
        Vec3::new(0.0, eff_h * 0.72, 0.0)
    };

    let mut canopy = Mesh::new();
    let mut lobe_tips: Vec<BranchTip> = Vec::new();
    if !p.cards_only {
        let n_clusters = p.clusters.clamp(3, 16) as usize;
        let su = p.puff_seg.clamp(8, 24) as usize;
        let sv = ((su as f32) * 0.72).round() as usize;
        let mut ranges: Vec<(usize, usize, Vec3, Vec3)> = Vec::with_capacity(n_clusters);

        // Dominant upper-center hero canopy cloud
        let hero_c = crown_anchor + Vec3::new(0.0, eff_ch * 0.30, 0.0);
        let hero_r = Vec3::new(eff_cr * 0.68, eff_ch * 0.56, eff_cr * 0.68);
        let (v0, v1) = append_sculpted_lobe(&mut canopy, hero_c, hero_r, su, sv, 0.11, 1.85, p.seed, 0);
        ranges.push((v0, v1, hero_c, hero_r));
        lobe_tips.push(BranchTip { pos: hero_c, dir: Vec3::new(0.0, 1.0, 0.0), radius: hero_r.x * 0.9, order: 2, crown_frac: 1.0 });

        // Surrounding golden-angle organic clusters tied to branch tips so silhouette is plump & natural
        let ring_n = n_clusters.saturating_sub(1);
        for ci in 0..ring_n {
            let frac = ci as f32 / ring_n.max(1) as f32;
            let ang = ci as f32 * 2.3999632 + lcg(&mut rng) * 0.45;
            let tier_up: f32 = if ci % 3 == 0 { 0.34 } else if ci % 3 == 1 { -0.10 } else { 0.08 };
            let rad_dist = eff_cr * (0.44 + 0.24 * (1.0 - tier_up.abs()) + lcg(&mut rng) * 0.10);
            let mut l_ctr = crown_anchor + Vec3::new(
                ang.cos() * rad_dist,
                tier_up * eff_ch + (lcg(&mut rng) - 0.5) * eff_ch * 0.18,
                ang.sin() * rad_dist,
            );
            // Pull gently toward actual branch tip so clusters hug forks cleanly
            if !tips.is_empty() {
                let tip = tips[ci % tips.len()];
                l_ctr = l_ctr * 0.68 + (tip.pos + Vec3::new(0.0, eff_ch * 0.16, 0.0)) * 0.32;
            }
            let sz_f = 0.44 + (1.0 - frac * 0.28) * 0.18 + lcg(&mut rng) * 0.12;
            let l_rad = Vec3::new(
                eff_cr * sz_f * (0.94 + lcg(&mut rng) * 0.18),
                eff_ch * sz_f * (0.76 + lcg(&mut rng) * 0.18),
                eff_cr * sz_f * (0.94 + lcg(&mut rng) * 0.18),
            );
            let (a, b) = append_sculpted_lobe(&mut canopy, l_ctr, l_rad, su, sv, 0.12, 2.0, p.seed, ci + 1);
            ranges.push((a, b, l_ctr, l_rad));
            lobe_tips.push(BranchTip {
                pos: l_ctr + (l_ctr - crown_anchor).norm() * (l_rad.x * 0.72),
                dir: (l_ctr - crown_anchor).norm(),
                radius: l_rad.x * 0.85,
                order: 3,
                crown_frac: clamp01(0.5 + tier_up),
            });
        }

        ensure_outward_winding(&mut canopy);
        shade_foliage_cluster_mesh(&mut canopy, &ranges, lb, lm, lt, 0.68, 0.36);
        if p.bake_ao {
            bake_vertex_ao(&mut canopy, 0.24);
        }
    }

    let cards_opt = if p.leaf_cards || p.cards_only {
        let anchors: &[BranchTip] = if !lobe_tips.is_empty() && !p.cards_only { &lobe_tips } else { &tips };
        let fp = FoliageClusterParams {
            cards: p.cards.clamp(12, 240),
            card_w: p.card_sz.clamp(0.25, 2.6),
            card_h: p.card_sz.clamp(0.25, 2.6),
            spread: [eff_cr, eff_ch, eff_cr],
            bend: 0.20,
            cross: true,
            double_sided: true,
            normal_blend: 0.90,
            seed: p.seed.wrapping_add(503),
            leaf_style: "card".into(),
            wind_vcol: true,
            cluster_spread: if p.cards_only { 0.95 } else { 0.85 },
            twig_align: 0.45,
            card_droop: 0.28,
            canopy_ao: 0.35,
            sun_tint: 0.18,
            atlas_grid: [1, 1],
            ellipsoid_normals: true,
        };
        let mut cm = build_foliage_cards(&fp, Some(anchors));
        // Tint leaf cards with the same vertical bottom->top gradient for cohesive lighting
        let (cmn, cmx) = cm.bounds();
        let cspan = (cmx.y - cmn.y).max(1e-4);
        if cm.colors.len() != cm.positions.len() {
            cm.colors.resize(cm.positions.len(), [1.0, 1.0, 1.0, 1.0]);
        }
        for i in 0..cm.positions.len() {
            let ty = clamp01((cm.positions[i][1] - cmn.y) / cspan);
            let tint = lerp_rgb([0.78, 0.80, 0.74], [1.10, 1.12, 1.02], ty);
            cm.colors[i][0] = (cm.colors[i][0] * tint[0]).clamp(0.0, 1.25);
            cm.colors[i][1] = (cm.colors[i][1] * tint[1]).clamp(0.0, 1.25);
            cm.colors[i][2] = (cm.colors[i][2] * tint[2]).clamp(0.0, 1.25);
        }
        Some(cm)
    } else {
        None
    };

    (trunk, canopy, cards_opt)
}

#[derive(Clone, Debug)]
pub struct BushClusterParams {
    pub radius: f32,
    pub height: f32,
    pub lobes: u32,
    pub puff_seg: u32,
    pub flowers: bool,
    pub berries: bool,
    pub leaf_cards: bool,
    pub cards: u32,
    pub c_bot: String,
    pub c_mid: Option<String>,
    pub c_top: String,
    pub c_accent: String,
    pub seed: u64,
    pub bake_ao: bool,
}

impl Default for BushClusterParams {
    fn default() -> Self {
        Self {
            radius: 1.05,
            height: 0.88,
            lobes: 6,
            puff_seg: 12,
            flowers: false,
            berries: false,
            leaf_cards: false,
            cards: 20,
            c_bot: "#215a2d".into(),
            c_mid: None,
            c_top: "#76d956".into(),
            c_accent: "#ff72a6".into(),
            seed: 42,
            bake_ao: true,
        }
    }
}

/// Builds `(bush_mesh, optional_accents_mesh, optional_leaf_cards_mesh)` grounded cleanly at `y = 0`.
pub fn build_bush_cluster_parts(p: &BushClusterParams) -> (Mesh, Option<Mesh>, Option<Mesh>) {
    let mut rng = p.seed.wrapping_mul(1664525) ^ 0x517C_C1B7_2722_0A95;
    let r = p.radius.clamp(0.25, 6.0);
    let h = p.height.clamp(0.20, 4.5);
    let n_lobes = p.lobes.clamp(3, 12) as usize;
    let su = p.puff_seg.clamp(8, 22) as usize;
    let sv = ((su as f32) * 0.72).round() as usize;

    let mut bush = Mesh::new();
    let mut ranges: Vec<(usize, usize, Vec3, Vec3)> = Vec::with_capacity(n_lobes);

    // Central hero lobe
    let c0 = Vec3::new(0.0, h * 0.48, 0.0);
    let r0 = Vec3::new(r * 0.64, h * 0.56, r * 0.64);
    let (v0, v1) = append_sculpted_lobe(&mut bush, c0, r0, su, sv, 0.11, 1.9, p.seed, 0);
    ranges.push((v0, v1, c0, r0));

    let ring = n_lobes.saturating_sub(1);
    for i in 0..ring {
        let ang = (i as f32 / ring.max(1) as f32) * TAU + (lcg(&mut rng) - 0.5) * 0.55;
        let dist = r * (0.42 + lcg(&mut rng) * 0.24);
        let lr_h = h * (0.34 + lcg(&mut rng) * 0.18);
        let lr_xz = r * (0.38 + lcg(&mut rng) * 0.18);
        let lc = Vec3::new(ang.cos() * dist, lr_h * 0.85, ang.sin() * dist);
        let lrad = Vec3::new(lr_xz, lr_h, lr_xz * (0.9 + lcg(&mut rng) * 0.2));
        let (a, b) = append_sculpted_lobe(&mut bush, lc, lrad, su, sv, 0.12, 2.1, p.seed, i + 1);
        ranges.push((a, b, lc, lrad));
    }

    // Ground cleanly so base rests flush at y = 0
    let min_y = bush.positions.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
    if min_y.is_finite() {
        for v in &mut bush.positions {
            v[1] -= min_y;
        }
        for r_item in &mut ranges {
            r_item.2.y -= min_y;
        }
    }

    ensure_outward_winding(&mut bush);
    let lb = hex_to_rgb_f32(&p.c_bot);
    let lt = hex_to_rgb_f32(&p.c_top);
    let lm = p.c_mid.as_deref().map(hex_to_rgb_f32).unwrap_or_else(|| mid_hex_rgb(lb, lt));
    shade_foliage_cluster_mesh(&mut bush, &ranges, lb, lm, lt, 0.65, 0.34);
    if p.bake_ao {
        bake_vertex_ao(&mut bush, 0.26);
    }

    // Optional blossoms or berries nestled on upper-outer surface
    let accents = if p.flowers || p.berries {
        let mut am = Mesh::new();
        let ac = hex_to_rgb_f32(&p.c_accent);
        let n_acc = (n_lobes * 2).clamp(6, 18);
        for ai in 0..n_acc {
            let &(_, _, lc, lrad) = &ranges[ai % ranges.len()];
            let ang = lcg(&mut rng) * TAU;
            let elev = 0.28 + lcg(&mut rng) * 0.55;
            let dir = Vec3::new(ang.cos() * (1.0 - elev * elev).sqrt(), elev, ang.sin() * (1.0 - elev * elev).sqrt()).norm();
            let pos = lc + Vec3::new(dir.x * lrad.x * 0.96, dir.y * lrad.y * 0.96, dir.z * lrad.z * 0.96);
            if p.flowers {
                append_blossom_cup(&mut am, pos, dir, (r * 0.11).clamp(0.06, 0.22), 5, ac, [1.0, 0.85, 0.28]);
            } else {
                let br = (r * 0.055).clamp(0.03, 0.10);
                let (s0, s1) = append_sculpted_lobe(&mut am, pos, Vec3::new(br, br, br), 8, 6, 0.0, 1.0, p.seed, 100 + ai);
                for vi in s0..s1 {
                    let lift = 0.82 + 0.24 * clamp01(am.normals[vi][1] * 0.5 + 0.5);
                    am.colors[vi] = [ac[0] * lift, ac[1] * lift, ac[2] * lift, 1.0];
                }
            }
        }
        Some(am)
    } else {
        None
    };

    let cards = if p.leaf_cards {
        let fp = FoliageClusterParams {
            cards: p.cards.clamp(8, 96),
            card_w: (r * 0.55).clamp(0.28, 1.2),
            card_h: (r * 0.55).clamp(0.28, 1.2),
            spread: [r * 0.95, h * 0.55, r * 0.95],
            bend: 0.22,
            cross: true,
            double_sided: true,
            normal_blend: 0.88,
            seed: p.seed.wrapping_add(777),
            leaf_style: "card".into(),
            wind_vcol: true,
            ..Default::default()
        };
        let mut cm = build_foliage_cards(&fp, None);
        let cmin_y = cm.positions.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
        if cmin_y.is_finite() {
            for v in &mut cm.positions {
                v[1] -= cmin_y;
            }
        }
        Some(cm)
    } else {
        None
    };

    (bush, accents, cards)
}

#[derive(Clone, Debug)]
pub struct StylizedRockParams {
    pub radius: f32,
    pub height: f32,
    pub facets: u32,
    pub bevel: f32,
    pub layers: u32,
    pub moss: f32,
    pub c_bot: String,
    pub c_top: String,
    pub c_moss: String,
    pub seed: u64,
    pub bake_ao: bool,
}

impl Default for StylizedRockParams {
    fn default() -> Self {
        Self {
            radius: 1.15,
            height: 0.88,
            facets: 9,
            bevel: 0.34,
            layers: 2,
            moss: 0.0,
            c_bot: "#58606d".into(),
            c_top: "#aeb7c4".into(),
            c_moss: "#59bd4b".into(),
            seed: 42,
            bake_ao: true,
        }
    }
}

/// Smooth-min planar-faceted stylized stone builder (hand-sculpted planes + soft beveled ridges, flat seated base).
fn append_faceted_stone(
    out: &mut Mesh,
    offset: Vec3,
    rad_xz: f32,
    rad_y: f32,
    facets: usize,
    bevel: f32,
    seed: u64,
) {
    let mut rng = seed.wrapping_mul(2654435761) ^ 0xA341_316C;
    let nf = facets.clamp(5, 16);
    let mut planes: Vec<(Vec3, f32)> = Vec::with_capacity(nf);
    for i in 0..nf {
        let u = (i as f32 + 0.5) / nf as f32;
        let phi = (1.0 - 1.55 * u).clamp(-0.85, 0.95).acos();
        let theta = i as f32 * 2.3999632 + (lcg(&mut rng) - 0.5) * 0.55;
        let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()).norm();
        let d = 0.72 + lcg(&mut rng) * 0.24;
        planes.push((n, d));
    }

    let su = 20usize;
    let sv = 14usize;
    let base = out.positions.len() as u32;
    let k_smooth = bevel.clamp(0.08, 0.75) * 0.32;

    for iv in 0..=sv {
        let fv = iv as f32 / sv as f32;
        let phi = fv * PI;
        let sp = phi.sin();
        let cp = phi.cos();
        for iu in 0..=su {
            let fu = iu as f32 / su as f32;
            let theta = fu * TAU;
            let dir = Vec3::new(sp * theta.cos(), cp, sp * theta.sin());

            // Compute smooth-min radial distance against all facet cutting planes (log-sum-exp smooth min!)
            let mut sum_exp = 0.0f32;
            let mut min_r = 1.15f32;
            for &(pn, pd) in &planes {
                let dot = dir.dot(pn);
                if dot > 0.15 {
                    let r_plane = (pd / dot).min(1.35);
                    min_r = min_r.min(r_plane);
                }
            }
            for &(pn, pd) in &planes {
                let dot = dir.dot(pn);
                let r_plane = if dot > 0.15 { (pd / dot).min(1.35) } else { 1.35 };
                sum_exp += (-(r_plane - min_r) / k_smooth).exp();
            }
            let r_smooth = (min_r - k_smooth * sum_exp.max(1.0).ln()).clamp(0.45, 1.12);
            // Subtle macro warp for organic asymmetry
            let warp = 1.0 + fbm3(dir * 1.4, seed.wrapping_add(31), 2) * 0.08;
            let mut local = Vec3::new(
                dir.x * rad_xz * r_smooth * warp,
                dir.y * rad_y * r_smooth * warp,
                dir.z * rad_xz * r_smooth * warp,
            );
            // Seat base cleanly on flat ground plane
            let floor_y = -rad_y * 0.42;
            if local.y < floor_y {
                local.y = floor_y + (local.y - floor_y) * 0.12;
            }
            let p = offset + Vec3::new(local.x, local.y - floor_y, local.z);
            out.push_vert(p, dir, Vec2::new(fu * 2.0, fv));
            out.colors.push([1.0, 1.0, 1.0, 1.0]);
        }
    }

    let stride = (su + 1) as u32;
    for iv in 0..sv as u32 {
        for iu in 0..su as u32 {
            let a = base + iv * stride + iu;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            out.push_tri(a, b, d);
            out.push_tri(a, d, c);
        }
    }
}

/// Builds a grounded stylized rock / boulder cluster with planar-beveled facets, vertical gradient, AO & optional moss.
pub fn build_stylized_rock_mesh(p: &StylizedRockParams) -> Mesh {
    let mut rng = p.seed.wrapping_mul(1103515245) ^ 0x243F_6A88;
    let r = p.radius.clamp(0.2, 12.0);
    let h = p.height.clamp(0.15, 10.0);
    let layers = p.layers.clamp(1, 5) as usize;
    let facets = p.facets.clamp(5, 16) as usize;

    let mut m = Mesh::new();
    append_faceted_stone(&mut m, Vec3::ZERO, r, h, facets, p.bevel, p.seed);
    for li in 1..layers {
        let ang = (li as f32) * 2.3999632 + lcg(&mut rng) * 0.9;
        let sc = 0.42 + lcg(&mut rng) * 0.24;
        let dist = r * (0.58 + lcg(&mut rng) * 0.22);
        let off = Vec3::new(ang.cos() * dist, 0.0, ang.sin() * dist);
        append_faceted_stone(
            &mut m,
            off,
            r * sc,
            h * sc * (0.78 + lcg(&mut rng) * 0.28),
            facets.saturating_sub(1).max(6),
            p.bevel,
            p.seed.wrapping_add(li as u64 * 997),
        );
    }

    // Ground exactly at y = 0
    let min_y = m.positions.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
    if min_y.is_finite() {
        for v in &mut m.positions {
            v[1] -= min_y;
        }
    }
    ensure_outward_winding(&mut m);
    m.compute_autosmooth_normals(36.0);

    let cb = hex_to_rgb_f32(&p.c_bot);
    let ct = hex_to_rgb_f32(&p.c_top);
    let cm = hex_to_rgb_f32(&p.c_moss);
    let (mn, mx) = m.bounds();
    let span_y = (mx.y - mn.y).max(1e-4);
    let moss = clamp01(p.moss);

    for i in 0..m.positions.len() {
        let ty = clamp01((m.positions[i][1] - mn.y) / span_y);
        let ny = m.normals[i][1];
        let mut col = lerp_rgb(cb, ct, clamp01(ty * 0.72 + (ny * 0.5 + 0.5) * 0.28));
        if moss > 0.01 && ny > 0.48 {
            let mf = clamp01((ny - 0.48) / 0.38) * moss * (0.45 + 0.55 * ty);
            col = lerp_rgb(col, cm, mf);
        }
        m.colors[i] = [col[0], col[1], col[2], 1.0];
    }
    if p.bake_ao {
        bake_vertex_ao(&mut m, 0.48);
    }
    m
}

/// Appends one cupped 3D stylized multi-petal blossom + golden center dome oriented along `axis_up`.
fn append_blossom_cup(
    out: &mut Mesh,
    center: Vec3,
    axis_up: Vec3,
    radius: f32,
    petals: u32,
    petal_rgb: [f32; 3],
    core_rgb: [f32; 3],
) {
    let up = axis_up.norm();
    let ref_v = if up.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let u_ax = ref_v.cross(up).norm();
    let v_ax = up.cross(u_ax).norm();
    let np = petals.clamp(3, 10);
    let pr = radius.clamp(0.04, 0.8);

    // Center button dome (low-poly smooth hemisphere)
    let core_r = pr * 0.28;
    let core_h = pr * 0.22;
    let core_top = out.push_vert(center + up * core_h, up, Vec2::new(0.5, 0.5));
    out.colors.push([core_rgb[0] * 1.08, core_rgb[1] * 1.05, core_rgb[2], 1.0]);
    let ring_base = out.positions.len() as u32;
    let csegs = 8u32;
    for k in 0..=csegs {
        let a = (k as f32 / csegs as f32) * TAU;
        let rad_d = (u_ax * a.cos() + v_ax * a.sin()).norm();
        let n = (rad_d * 0.55 + up * 0.84).norm();
        out.push_vert(center + rad_d * core_r + up * (core_h * 0.22), n, Vec2::new(0.5, 0.5));
        out.colors.push([core_rgb[0] * 0.86, core_rgb[1] * 0.82, core_rgb[2] * 0.78, 1.0]);
    }
    for k in 0..csegs {
        out.push_tri(core_top, ring_base + k, ring_base + k + 1);
    }

    // Cupped rounded petals with base-to-tip gradient
    let inner_rgb = [petal_rgb[0] * 0.80, petal_rgb[1] * 0.76, petal_rgb[2] * 0.78];
    let tip_rgb = [(petal_rgb[0] * 1.12).min(1.0), (petal_rgb[1] * 1.12).min(1.0), (petal_rgb[2] * 1.10).min(1.0)];
    for pi in 0..np {
        let a = (pi as f32 / np as f32) * TAU;
        let rad = (u_ax * a.cos() + v_ax * a.sin()).norm();
        let tan = (-u_ax * a.sin() + v_ax * a.cos()).norm();
        let pw = pr * (1.55 / (np as f32).sqrt()).clamp(0.28, 0.62);
        let cup_h = pr * 0.26;
        let b = out.positions.len() as u32;
        let n = (up * 0.88 + rad * 0.28).norm();
        let p0 = center + rad * (core_r * 0.75);
        let p1 = center + rad * (pr * 0.58) - tan * (pw * 0.55) + up * (cup_h * 0.55);
        let p2 = center + rad * pr + up * cup_h;
        let p3 = center + rad * (pr * 0.58) + tan * (pw * 0.55) + up * (cup_h * 0.55);
        let p_mid = center + rad * (pr * 0.56) + up * (cup_h * 0.30);

        out.push_vert(p0, n, Vec2::new(0.5, 0.0));
        out.colors.push([inner_rgb[0], inner_rgb[1], inner_rgb[2], 1.0]);
        out.push_vert(p1, n, Vec2::new(0.0, 0.55));
        out.colors.push([petal_rgb[0], petal_rgb[1], petal_rgb[2], 1.0]);
        out.push_vert(p2, n, Vec2::new(0.5, 1.0));
        out.colors.push([tip_rgb[0], tip_rgb[1], tip_rgb[2], 1.0]);
        out.push_vert(p3, n, Vec2::new(1.0, 0.55));
        out.colors.push([petal_rgb[0], petal_rgb[1], petal_rgb[2], 1.0]);
        out.push_vert(p_mid, n, Vec2::new(0.5, 0.5));
        out.colors.push([petal_rgb[0], petal_rgb[1], petal_rgb[2], 1.0]);

        // Double-sided cupped petal triangles
        for &(i0, i1, i2) in &[(b, b + 1, b + 4), (b + 1, b + 2, b + 4), (b + 2, b + 3, b + 4), (b + 3, b, b + 4)] {
            out.push_tri(i0, i1, i2);
            out.push_tri(i0, i2, i1);
        }
    }
}

#[derive(Clone, Debug)]
pub struct FlowerPatchParams {
    pub radius: f32,
    pub count: u32,
    pub petals: u32,
    pub stem_h: f32,
    pub flower_r: f32,
    pub leaf_cards: bool,
    pub c_stem_bot: String,
    pub c_stem_top: String,
    pub c_petal: String,
    pub c_petal2: String,
    pub c_center: String,
    pub seed: u64,
    pub bake_ao: bool,
}

impl Default for FlowerPatchParams {
    fn default() -> Self {
        Self {
            radius: 1.05,
            count: 9,
            petals: 5,
            stem_h: 0.30,
            flower_r: 0.15,
            leaf_cards: false,
            c_stem_bot: "#25662d".into(),
            c_stem_top: "#62c74c".into(),
            c_petal: "#ff7eb6".into(),
            c_petal2: "#ffe066".into(),
            c_center: "#ffbe2e".into(),
            seed: 42,
            bake_ao: true,
        }
    }
}

/// Builds `(foliage_stems_mesh, blooms_mesh, optional_leaf_cards_mesh)` grounded cleanly at `y = 0`.
pub fn build_flower_patch_parts(p: &FlowerPatchParams) -> (Mesh, Mesh, Option<Mesh>) {
    let mut rng = p.seed.wrapping_mul(6364136223846793005) ^ 0xFEED_FACE_1234_5678;
    let patch_r = p.radius.clamp(0.25, 8.0);
    let n = p.count.clamp(2, 48) as usize;
    let stem_h = p.stem_h.clamp(0.08, 1.5);
    let fl_r = p.flower_r.clamp(0.05, 0.6);

    let sb = hex_to_rgb_f32(&p.c_stem_bot);
    let st = hex_to_rgb_f32(&p.c_stem_top);
    let pc1 = hex_to_rgb_f32(&p.c_petal);
    let pc2 = hex_to_rgb_f32(&p.c_petal2);
    let cc = hex_to_rgb_f32(&p.c_center);

    let mut foliage = Mesh::new();
    let mut blooms = Mesh::new();

    for i in 0..n {
        let frac = (i as f32 + 0.5) / n as f32;
        let dist = patch_r * frac.sqrt() * (0.80 + lcg(&mut rng) * 0.25);
        let ang = i as f32 * 2.3999632 + (lcg(&mut rng) - 0.5) * 0.45;
        let bx = ang.cos() * dist;
        let bz = ang.sin() * dist;
        let fh = stem_h * (0.72 + lcg(&mut rng) * 0.56);
        let fr = fl_r * (0.78 + lcg(&mut rng) * 0.42);
        let lean_a = lcg(&mut rng) * TAU;
        let lean_amt = fh * (0.14 + lcg(&mut rng) * 0.22);
        let lean_v = Vec3::new(lean_a.cos() * lean_amt, 0.0, lean_a.sin() * lean_amt);

        // Curved 3-segment crossed ribbon stem
        let sw = (fh * 0.055).clamp(0.008, 0.025);
        let side = Vec3::new(-lean_a.sin(), 0.0, lean_a.cos());
        let fwd = Vec3::new(lean_a.cos(), 0.0, lean_a.sin());
        for axis in [side, fwd] {
            let base = foliage.positions.len() as u32;
            for seg in 0..=3usize {
                let f = seg as f32 / 3.0;
                let c = Vec3::new(bx, fh * f, bz) + lean_v * (f * f);
                let col = lerp_rgb(sb, st, f);
                let nrm = (Vec3::new(0.0, 0.4, 0.0) + axis * 0.9).norm();
                foliage.push_vert(c - axis * sw, nrm, Vec2::new(0.0, f));
                foliage.colors.push([col[0], col[1], col[2], 1.0]);
                foliage.push_vert(c + axis * sw, nrm, Vec2::new(1.0, f));
                foliage.colors.push([col[0], col[1], col[2], 1.0]);
            }
            for seg in 0..3u32 {
                let a = base + seg * 2;
                let b = a + 1;
                let c = a + 2;
                let d = a + 3;
                foliage.push_tri(a, b, d);
                foliage.push_tri(a, d, c);
                foliage.push_tri(a, d, b);
                foliage.push_tri(a, c, d);
            }
        }

        // 2 broad stylized basal leaves radiating from stem foot
        for li in 0..2usize {
            let la = lean_a + (li as f32 * PI) + (lcg(&mut rng) - 0.5) * 0.8;
            let lrad = Vec3::new(la.cos(), 0.0, la.sin());
            let ltan = Vec3::new(-la.sin(), 0.0, la.cos());
            let llen = (fh * 0.65).clamp(0.10, 0.45);
            let lw = llen * 0.34;
            let lb = foliage.positions.len() as u32;
            let nrm = (Vec3::new(0.0, 0.86, 0.0) + lrad * 0.35).norm();
            let p0 = Vec3::new(bx, 0.015, bz);
            let p1 = p0 + lrad * (llen * 0.50) - ltan * lw + Vec3::new(0.0, llen * 0.24, 0.0);
            let p2 = p0 + lrad * llen + Vec3::new(0.0, llen * 0.14, 0.0);
            let p3 = p0 + lrad * (llen * 0.50) + ltan * lw + Vec3::new(0.0, llen * 0.24, 0.0);
            let cmid = lerp_rgb(sb, st, 0.55);
            foliage.push_vert(p0, nrm, Vec2::new(0.5, 0.0));
            foliage.colors.push([sb[0], sb[1], sb[2], 1.0]);
            foliage.push_vert(p1, nrm, Vec2::new(0.0, 0.5));
            foliage.colors.push([cmid[0], cmid[1], cmid[2], 1.0]);
            foliage.push_vert(p2, nrm, Vec2::new(0.5, 1.0));
            foliage.colors.push([st[0], st[1], st[2], 1.0]);
            foliage.push_vert(p3, nrm, Vec2::new(1.0, 0.5));
            foliage.colors.push([cmid[0], cmid[1], cmid[2], 1.0]);
            foliage.push_tri(lb, lb + 1, lb + 2);
            foliage.push_tri(lb, lb + 2, lb + 3);
            foliage.push_tri(lb, lb + 2, lb + 1);
            foliage.push_tri(lb, lb + 3, lb + 2);
        }

        // Cupped blossom seated at stem tip, tilted softly toward the sky
        let tip = Vec3::new(bx, fh, bz) + lean_v;
        let tilt = (Vec3::new(0.0, 1.0, 0.0) + lean_v * 1.15).norm();
        let petal_col = if i % 3 == 0 { pc2 } else if i % 5 == 0 { lerp_rgb(pc1, pc2, 0.5) } else { pc1 };
        append_blossom_cup(&mut blooms, tip, tilt, fr, p.petals, petal_col, cc);
    }

    if p.bake_ao {
        bake_vertex_ao(&mut foliage, 0.22);
    }

    let cards = if p.leaf_cards {
        let fp = FoliageClusterParams {
            cards: (n as u32 * 2).clamp(10, 48),
            card_w: (patch_r * 0.45).clamp(0.22, 0.9),
            card_h: (stem_h * 0.95).clamp(0.18, 0.8),
            spread: [patch_r * 0.85, stem_h * 0.35, patch_r * 0.85],
            bend: 0.16,
            cross: true,
            double_sided: true,
            normal_blend: 0.85,
            seed: p.seed.wrapping_add(313),
            leaf_style: "card".into(),
            wind_vcol: true,
            ..Default::default()
        };
        let mut cm = build_foliage_cards(&fp, None);
        let cmin_y = cm.positions.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
        if cmin_y.is_finite() {
            for v in &mut cm.positions {
                v[1] -= cmin_y;
            }
        }
        Some(cm)
    } else {
        None
    };

    (foliage, blooms, cards)
}
