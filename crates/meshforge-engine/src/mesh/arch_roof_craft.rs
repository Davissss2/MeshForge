// Layer-1 Universal Parametric Craft Roof Generator (0 theme hardcodes)
// Builds high-craft multi-part roofs (`tiles`, `trim`, `wall`, `gold`) with real 3D cylindrical
// kawara/barrel tile ribs, circular eave end-caps, upturned corner eaves, diagonal hip ridges,
// double-tier underside rafters, true irimoya hip-and-gable pediments, mokoshi skirt roofs,
// karahafu undulating wave canopies, sculpted finials, gold rafter end-caps, and corner bells.

use std::f32::consts::PI;

use crate::math::{Vec2, Vec3};
use super::arch_env::append_box_at;
use super::arch_roof_ornaments::{
    append_beam_strip, append_corner_bell, append_gegyo_pendant, append_gold_cap,
    append_quad_shell, append_ridge_finial, append_scalloped_verge, append_tile_rib, lerp,
};
use super::Mesh;

#[derive(Clone, Debug)]
pub struct CraftRoofParams {
    pub style: String,
    pub span: f32,
    pub depth: f32,
    pub height: f32,
    pub curve: f32,
    pub eaves: f32,
    pub corner_lift: f32,
    pub tiles: u32,
    pub ridge: f32,
    pub gable_h: f32,
    pub cutout_w: f32,
    pub cutout_d: f32,
    pub notch_w: f32,
    pub rafters: bool,
    pub finials: bool,
    pub bells: bool,
    pub gold_caps: bool,
}

impl Default for CraftRoofParams {
    fn default() -> Self {
        Self {
            style: "irimoya".into(),
            span: 6.0,
            depth: 4.5,
            height: 2.0,
            curve: 0.38,
            eaves: 0.72,
            corner_lift: 0.45,
            tiles: 22,
            ridge: 0.20,
            gable_h: 0.54,
            cutout_w: 3.4,
            cutout_d: 2.6,
            notch_w: 0.0,
            rafters: true,
            finials: true,
            bells: true,
            gold_caps: true,
        }
    }
}

fn build_karahafu_parts(p: &CraftRoofParams, tiles: &mut Mesh, trim: &mut Mesh, gold: &mut Mesh) {
    let hx = (p.span * 0.5).clamp(0.4, 12.0);
    let depth = p.depth.clamp(0.4, 12.0);
    let arch_h = p.height.clamp(0.25, 4.0);
    let thick = (arch_h * 0.14).clamp(0.06, 0.16);
    let slope_rise = depth * 0.40;

    // Classic sweeping S-curve karahafu profile: proud central bell arch tapering to upturned wings
    let wave = |u: f32| -> f32 {
        let base = (0.5 + 0.5 * (u * PI).cos()).powf(1.32);
        let wing_flare = 0.08 * u.abs().powf(3.2);
        base + wing_flare
    };
    let eval = |fu: f32, fv: f32| -> Vec3 {
        let u = fu * 2.0 - 1.0;
        let x = u * hx;
        let z = fv * depth;
        let w = wave(u);
        let y = arch_h * w * (0.64 + 0.36 * fv) + (1.0 - fv) * slope_rise + 0.03 * fv.powi(3);
        Vec3::new(x, y, z)
    };

    append_quad_shell(tiles, trim, 30, 10, thick, false, eval);

    let n_ribs = (p.tiles.clamp(8, 36) as usize).max(12);
    let rib_r = ((2.0 * hx) / (n_ribs as f32 * 3.05)).clamp(0.028, 0.075);
    for i in 0..=n_ribs {
        let fu = i as f32 / n_ribs as f32;
        let pts: Vec<Vec3> = (0..=10)
            .map(|k| eval(fu, k as f32 / 10.0) + Vec3::new(0.0, rib_r * 0.35, 0.0))
            .collect();
        append_tile_rib(tiles, &pts, rib_r, true, true);
    }

    // Segmented dark ceramic scalloped verge (`minokō`) + sweeping vermilion bargeboard
    let front_edge: Vec<Vec3> = (0..=24).map(|i| eval(i as f32 / 24.0, 1.0)).collect();
    let verge_pts: Vec<Vec3> = front_edge
        .iter()
        .map(|&v| v + Vec3::new(0.0, rib_r * 0.90, 0.03))
        .collect();
    append_scalloped_verge(tiles, &verge_pts, 0.12, 0.085);
    let barge_pts: Vec<Vec3> = front_edge
        .iter()
        .map(|&v| v + Vec3::new(0.0, -thick * 0.68, 0.03))
        .collect();
    append_beam_strip(trim, &barge_pts, 0.12, thick * 1.48);
    let inner_arch: Vec<Vec3> = front_edge
        .iter()
        .map(|&v| v + Vec3::new(0.0, -thick * 1.25, -0.06))
        .collect();
    append_beam_strip(trim, &inner_arch, 0.09, thick * 0.72);

    if p.rafters {
        let nr = (n_ribs / 2).max(8);
        for i in 1..nr {
            let fu = i as f32 / nr as f32;
            let pts: Vec<Vec3> = (0..=6)
                .map(|k| eval(fu, k as f32 / 6.0) - Vec3::new(0.0, thick + 0.045, 0.0))
                .collect();
            append_beam_strip(trim, &pts, 0.055, 0.075);
        }
    }

    // Ornate carved golden gegyo filigree apron nestled flush inside the karahafu arch peak
    if p.finials {
        let crest = eval(0.5, 1.0);
        append_gegyo_pendant(
            gold,
            Vec3::new(0.0, crest.y - thick - arch_h * 0.25, depth - 0.01),
            Vec3::new(0.0, 0.0, 1.0),
            (hx * 0.44).clamp(0.42, 0.92),
            (arch_h * 0.50).clamp(0.32, 0.62),
        );
    }
}

fn build_hip_or_mokoshi_parts(p: &CraftRoofParams, tiles: &mut Mesh, trim: &mut Mesh, gold: &mut Mesh) {
    let is_mokoshi = p.style.eq_ignore_ascii_case("mokoshi");
    let hx = p.span * 0.5 + p.eaves;
    let hz = p.depth * 0.5 + p.eaves;
    let (ix, iz) = if is_mokoshi {
        (
            (p.cutout_w * 0.5).clamp(0.2, hx * 0.84),
            (p.cutout_d * 0.5).clamp(0.2, hz * 0.84),
        )
    } else if p.style.eq_ignore_ascii_case("pagoda") {
        ((p.span * 0.14).max(0.12), (p.depth * 0.14).max(0.12))
    } else {
        ((hx - hz * 0.65).max(0.12), 0.04)
    };
    let h = p.height.clamp(0.35, 14.0);
    let exp = 1.0 + p.curve.clamp(0.0, 1.0) * 1.15;
    let lift = p.corner_lift.clamp(0.0, 2.0);
    let thick = (h * 0.085).clamp(0.07, 0.18);

    let y_slope = |u: f32, v: f32| -> f32 {
        h * (1.0 - v).max(0.0).powf(exp) + lift * v.powf(2.2) * u.abs().powf(2.4)
    };

    let tile_step = ((2.0 * hx) / p.tiles.clamp(8, 44) as f32).clamp(0.12, 0.45);
    let rib_r = (tile_step * 0.32).clamp(0.028, 0.072);

    // 4 mitered trapezoidal concave slopes: +Z, -Z, +X, -X
    for &(axis_z, sign) in &[(true, 1.0f32), (true, -1.0f32), (false, 1.0f32), (false, -1.0f32)] {
        let (outer_w, inner_w, outer_d, inner_d) = if axis_z {
            (hx, ix, hz, iz)
        } else {
            (hz, iz, hx, ix)
        };
        let eval_local = |u: f32, v: f32| -> Vec3 {
            let w_at = lerp(inner_w, outer_w, v);
            let d_at = lerp(inner_d, outer_d, v);
            let y = y_slope(u, v);
            if axis_z {
                Vec3::new(u * w_at, y, sign * d_at)
            } else {
                Vec3::new(sign * d_at, y, u * w_at)
            }
        };
        let flip = (axis_z && sign < 0.0) || (!axis_z && sign > 0.0);
        // Optional universal front porch notch (`notch_w > 0`) keeps +Z eave tiles from slicing through a porch arch/karahafu!
        let notch_half = if axis_z && sign > 0.0 && p.notch_w > 0.05 {
            (p.notch_w * 0.5).min(outer_w * 0.82)
        } else {
            0.0
        };
        if notch_half > 0.05 {
            // Build upper uninterrupted band (v: 0..0.42) + left & right flanking lower eave wings (v: 0.42..1.0)
            let v_cut = 0.42f32;
            append_quad_shell(tiles, trim, 18, 4, thick, flip, |fu, fv| {
                eval_local(fu * 2.0 - 1.0, fv * v_cut)
            });
            for &side_s in &[-1.0f32, 1.0f32] {
                append_quad_shell(tiles, trim, 8, 6, thick, flip, |fu, fv| {
                    let v = lerp(v_cut, 1.0, fv);
                    let w_at = lerp(inner_w, outer_w, v).max(0.01);
                    let x_in = notch_half.min(w_at - 0.05);
                    let x = if side_s < 0.0 {
                        lerp(-w_at, -x_in, fu)
                    } else {
                        lerp(x_in, w_at, fu)
                    };
                    eval_local((x / w_at).clamp(-1.0, 1.0), v)
                });
            }
        } else {
            append_quad_shell(tiles, trim, 18, 9, thick, flip, |fu, fv| {
                eval_local(fu * 2.0 - 1.0, fv)
            });
        }

        let n_ribs = ((2.0 * outer_w) / tile_step).round().max(6.0) as usize;
        for i in 0..=n_ribs {
            let t_w = (i as f32 + 0.5) / (n_ribs as f32 + 1.0);
            let coord = (t_w * 2.0 - 1.0) * (outer_w - tile_step * 0.25);
            let v0 = ((coord.abs() - inner_w) / (outer_w - inner_w).max(0.05)).clamp(0.0, 0.94);
            let in_notch = notch_half > 0.05 && coord.abs() < notch_half;
            let v1 = if in_notch { 0.44f32.max(v0 + 0.05) } else { 1.0f32 };
            let steps = 14usize;
            let mut pts = Vec::with_capacity(steps + 1);
            for k in 0..=steps {
                let v = lerp(v0, v1, k as f32 / steps as f32);
                let w_at = lerp(inner_w, outer_w, v).max(0.01);
                let u = (coord / w_at).clamp(-1.0, 1.0);
                pts.push(eval_local(u, v) + Vec3::new(0.0, rib_r * 0.56, 0.0));
            }
            append_tile_rib(tiles, &pts, rib_r, true, !in_notch);
        }

        // Double-tier curved crimson eave fascia (split cleanly around notch if present) + underside rafters
        if notch_half > 0.05 {
            let u_cut = (notch_half / outer_w).clamp(0.05, 0.92);
            for &(ua, ub) in &[(-1.0f32, -u_cut), (u_cut, 1.0f32)] {
                let fascia: Vec<Vec3> = (0..=8)
                    .map(|i| eval_local(lerp(ua, ub, i as f32 / 8.0), 1.0) - Vec3::new(0.0, thick * 0.72, 0.0))
                    .collect();
                append_beam_strip(trim, &fascia, 0.12, thick * 1.20);
            }
        } else {
            let fascia: Vec<Vec3> = (0..=18)
                .map(|i| eval_local(i as f32 / 18.0 * 2.0 - 1.0, 1.0) - Vec3::new(0.0, thick * 0.72, 0.0))
                .collect();
            append_beam_strip(trim, &fascia, 0.12, thick * 1.20);
            let inner_fascia: Vec<Vec3> = (0..=18)
                .map(|i| eval_local(i as f32 / 18.0 * 2.0 - 1.0, 0.88) - Vec3::new(0.0, thick * 1.35, 0.0))
                .collect();
            append_beam_strip(trim, &inner_fascia, 0.09, thick * 0.85);
        }

        if p.rafters {
            let n_raf = ((2.0 * outer_w) / (tile_step * 1.08)).round().max(8.0) as usize;
            for i in 1..n_raf {
                let coord = (i as f32 / n_raf as f32 * 2.0 - 1.0) * (outer_w - 0.18);
                if notch_half > 0.05 && coord.abs() < notch_half {
                    continue;
                }
                let v0 = ((coord.abs() - inner_w) / (outer_w - inner_w).max(0.05)).clamp(0.14, 0.88);
                let pts: Vec<Vec3> = (0..=5)
                    .map(|k| {
                        let v = lerp(v0, 0.99, k as f32 / 5.0);
                        let w_at = lerp(inner_w, outer_w, v).max(0.01);
                        let u = (coord / w_at).clamp(-1.0, 1.0);
                        eval_local(u, v) - Vec3::new(0.0, thick + 0.045, 0.0)
                    })
                    .collect();
                append_beam_strip(trim, &pts, 0.052, 0.075);
                if p.gold_caps && i % 2 == 0 {
                    let tip = *pts.last().unwrap();
                    let n_out = if axis_z { Vec3::new(0.0, 0.0, sign) } else { Vec3::new(sign, 0.0, 0.0) };
                    append_gold_cap(gold, tip + n_out * 0.018, n_out, 0.062, 0.082);
                }
            }
        }
    }

    // 4 heavy curved diagonal hip ridges (`kudari-mune`), corner finials, inner mokoshi finials & wind-bells
    for &sx in &[-1.0f32, 1.0f32] {
        for &sz in &[-1.0f32, 1.0f32] {
            let mut ridge_pts = Vec::with_capacity(11);
            for k in 0..=10 {
                let v = (k as f32 / 10.0) * 0.98;
                let x = sx * lerp(ix, hx, v);
                let z = sz * lerp(iz, hz, v);
                let y = y_slope(1.0, v) + p.ridge * 0.42;
                ridge_pts.push(Vec3::new(x, y, z));
            }
            append_beam_strip(tiles, &ridge_pts, p.ridge * 0.88, p.ridge * 0.94);
            let dir = Vec3::new(sx * (hx - ix), 0.0, sz * (hz - iz)).norm();
            if p.finials && is_mokoshi {
                // Ornate dark/gold onigawara perched cleanly on the upper mokoshi hip shoulder ONLY (outer corner tips stay sleek curved tiles!)
                let shoulder = ridge_pts[2];
                append_ridge_finial(tiles, gold, shoulder + Vec3::new(0.0, 0.03, 0.0), dir, (p.ridge * 1.25).clamp(0.20, 0.36));
            }
            // Flush antique-gold corner fascia wrap fitting (`kanagu`) + delicate hanging bronze bell (`futaku`)
            let corner_under = Vec3::new(sx * (hx - 0.14), y_slope(1.0, 1.0) - thick * 1.15, sz * (hz - 0.14));
            if p.gold_caps {
                let wrap_pt = Vec3::new(sx * (hx - 0.06), y_slope(1.0, 1.0) - thick * 0.72, sz * (hz - 0.06));
                append_box_at(gold, wrap_pt, Vec3::new(0.20, thick * 1.28, 0.20), 0.5);
            }
            if p.bells {
                append_corner_bell(gold, corner_under - Vec3::new(0.0, 0.02, 0.0), 0.68);
            }
        }
    }

    if !is_mokoshi && p.ridge > 0.01 {
        let top_pts = [
            Vec3::new(-ix, h + p.ridge * 0.48, 0.0),
            Vec3::new(0.0, h + p.ridge * 0.42, 0.0),
            Vec3::new(ix, h + p.ridge * 0.48, 0.0),
        ];
        append_beam_strip(tiles, &top_pts, p.ridge * 1.18, p.ridge * 1.28);
    }
}

fn build_irimoya_parts(
    p: &CraftRoofParams,
    tiles: &mut Mesh,
    trim: &mut Mesh,
    wall: &mut Mesh,
    gold: &mut Mesh,
) {
    let hx = p.span * 0.5 + p.eaves;
    let hz = p.depth * 0.5 + p.eaves;
    let h = p.height.clamp(0.5, 16.0);
    let exp = 1.0 + p.curve.clamp(0.0, 1.0) * 1.12;
    let lift = p.corner_lift.clamp(0.0, 2.0);
    let thick = (h * 0.068).clamp(0.075, 0.18);

    let v_split = (1.0 - p.gable_h.clamp(0.32, 0.68)).clamp(0.32, 0.68);
    let xg = (p.span * 0.36).clamp(0.45, hx * 0.72);
    let zg = hz * v_split;
    let y_main = |v: f32| -> f32 { h * (1.0 - v).max(0.0).powf(exp) };
    let y_split = y_main(v_split);
    let y_lift = |u_x: f32, v: f32| -> f32 {
        let vf = ((v - v_split * 0.4) / (1.0 - v_split * 0.4)).clamp(0.0, 1.0);
        lift * vf.powf(2.2) * u_x.abs().powf(2.4)
    };

    let tile_step = ((2.0 * hx) / p.tiles.clamp(10, 44) as f32).clamp(0.12, 0.40);
    let rib_r = (tile_step * 0.32).clamp(0.028, 0.072);

    // 1) Front (+Z) & Back (-Z) continuous concave main slopes
    for &sz in &[1.0f32, -1.0f32] {
        let half_w_at = |v: f32| -> f32 {
            if v <= v_split {
                xg
            } else {
                lerp(xg, hx, (v - v_split) / (1.0 - v_split))
            }
        };
        let eval_main = |u: f32, v: f32| -> Vec3 {
            let x = u * half_w_at(v);
            let z = sz * (v * hz);
            let ridge_curl = 0.06 * h * (1.0 - v).powi(2) * u.abs().powi(2);
            let y = y_main(v) + y_lift(u, v) + ridge_curl;
            Vec3::new(x, y, z)
        };
        append_quad_shell(tiles, trim, 20, 12, thick, sz < 0.0, |fu, fv| {
            eval_main(fu * 2.0 - 1.0, fv)
        });

        let n_ribs = ((2.0 * hx) / tile_step).round().max(8.0) as usize;
        for i in 0..=n_ribs {
            let coord = ((i as f32 + 0.5) / (n_ribs as f32 + 1.0) * 2.0 - 1.0) * (hx - tile_step * 0.25);
            let v0 = if coord.abs() <= xg {
                0.0
            } else {
                let s = ((coord.abs() - xg) / (hx - xg).max(0.05)).clamp(0.0, 0.94);
                v_split + s * (1.0 - v_split)
            };
            let pts: Vec<Vec3> = (0..=14)
                .map(|k| {
                    let v = lerp(v0, 1.0, k as f32 / 14.0);
                    let u = (coord / half_w_at(v).max(0.01)).clamp(-1.0, 1.0);
                    eval_main(u, v) + Vec3::new(0.0, rib_r * 0.56, 0.0)
                })
                .collect();
            append_tile_rib(tiles, &pts, rib_r, true, true);
        }

        let fascia: Vec<Vec3> = (0..=20)
            .map(|i| eval_main(i as f32 / 20.0 * 2.0 - 1.0, 1.0) - Vec3::new(0.0, thick * 0.72, 0.0))
            .collect();
        append_beam_strip(trim, &fascia, 0.12, thick * 1.20);
        if p.rafters {
            let n_raf = ((2.0 * hx) / (tile_step * 1.08)).round().max(8.0) as usize;
            for i in 1..n_raf {
                let coord = (i as f32 / n_raf as f32 * 2.0 - 1.0) * (hx - 0.18);
                let v0 = if coord.abs() <= xg {
                    v_split.max(0.45)
                } else {
                    let s = ((coord.abs() - xg) / (hx - xg).max(0.05)).clamp(0.0, 0.88);
                    v_split + s * (1.0 - v_split)
                };
                let pts: Vec<Vec3> = (0..=5)
                    .map(|k| {
                        let v = lerp(v0, 0.99, k as f32 / 5.0);
                        let u = (coord / half_w_at(v).max(0.01)).clamp(-1.0, 1.0);
                        eval_main(u, v) - Vec3::new(0.0, thick + 0.045, 0.0)
                    })
                    .collect();
                append_beam_strip(trim, &pts, 0.052, 0.075);
                if p.gold_caps && i % 2 == 0 {
                    let tip = *pts.last().unwrap();
                    append_gold_cap(gold, tip + Vec3::new(0.0, 0.0, sz * 0.018), Vec3::new(0.0, 0.0, sz), 0.060, 0.080);
                }
            }
        }
    }

    // 2) Left (-X) & Right (+X) lower flared hip skirts + upper recessed gables (`tsuma`)
    let x_wall = (xg - 0.28).max(0.2);
    for &sx in &[-1.0f32, 1.0f32] {
        let eval_end = |u: f32, s: f32| -> Vec3 {
            let v = lerp(v_split, 1.0, s);
            let x = sx * lerp(xg, hx, s);
            let z = u * lerp(zg, hz, s);
            let y = y_main(v) + y_lift(1.0, v) * u.abs().powf(2.4);
            Vec3::new(x, y, z)
        };
        append_quad_shell(tiles, trim, 16, 7, thick, sx > 0.0, |fu, fs| {
            eval_end(fu * 2.0 - 1.0, fs)
        });
        append_box_at(
            tiles,
            Vec3::new(sx * (xg - 0.16), y_split - thick * 0.45, 0.0),
            Vec3::new(0.36, thick * 0.9, zg * 2.02),
            0.5,
        );

        let n_end = ((2.0 * hz) / tile_step).round().max(6.0) as usize;
        for i in 0..=n_end {
            let coord = ((i as f32 + 0.5) / (n_end as f32 + 1.0) * 2.0 - 1.0) * (hz - tile_step * 0.25);
            let s0 = ((coord.abs() - zg) / (hz - zg).max(0.05)).clamp(0.0, 0.94);
            let pts: Vec<Vec3> = (0..=7)
                .map(|k| {
                    let s = lerp(s0, 1.0, k as f32 / 7.0);
                    let w_at = lerp(zg, hz, s).max(0.01);
                    let u = (coord / w_at).clamp(-1.0, 1.0);
                    eval_end(u, s) + Vec3::new(0.0, rib_r * 0.56, 0.0)
                })
                .collect();
            append_tile_rib(tiles, &pts, rib_r, true, true);
        }

        let fascia: Vec<Vec3> = (0..=16)
            .map(|i| eval_end(i as f32 / 16.0 * 2.0 - 1.0, 1.0) - Vec3::new(0.0, thick * 0.72, 0.0))
            .collect();
        append_beam_strip(trim, &fascia, 0.12, thick * 1.20);
        if p.rafters {
            let n_raf = ((2.0 * hz) / (tile_step * 1.08)).round().max(6.0) as usize;
            for i in 1..n_raf {
                let coord = (i as f32 / n_raf as f32 * 2.0 - 1.0) * (hz - 0.18);
                let s0 = ((coord.abs() - zg) / (hz - zg).max(0.05)).clamp(0.1, 0.88);
                let pts: Vec<Vec3> = (0..=5)
                    .map(|k| {
                        let s = lerp(s0, 0.99, k as f32 / 5.0);
                        let w_at = lerp(zg, hz, s).max(0.01);
                        let u = (coord / w_at).clamp(-1.0, 1.0);
                        eval_end(u, s) - Vec3::new(0.0, thick + 0.045, 0.0)
                    })
                    .collect();
                append_beam_strip(trim, &pts, 0.052, 0.075);
                if p.gold_caps && i % 2 == 0 {
                    let tip = *pts.last().unwrap();
                    append_gold_cap(gold, tip + Vec3::new(sx * 0.018, 0.0, 0.0), Vec3::new(sx, 0.0, 0.0), 0.060, 0.080);
                }
            }
        }

        // Curved gable bargeboards (`hafu-ita`), stacked charcoal verge (`minokō`) & protruding purlins
        for &sz in &[-1.0f32, 1.0f32] {
            let barge_pts: Vec<Vec3> = (0..=10)
                .map(|k| {
                    let v = (k as f32 / 10.0) * v_split;
                    let ridge_curl = 0.06 * h * (1.0 - v).powi(2);
                    Vec3::new(sx * xg, y_main(v) + ridge_curl, sz * v * hz)
                })
                .collect();
            let verge_pts: Vec<Vec3> = barge_pts
                .iter()
                .map(|&pt| pt + Vec3::new(sx * 0.03, p.ridge * 0.36, 0.0))
                .collect();
            append_scalloped_verge(tiles, &verge_pts, p.ridge * 0.84, p.ridge * 0.62);
            let trim_pts: Vec<Vec3> = barge_pts
                .iter()
                .map(|&pt| pt - Vec3::new(0.0, thick * 0.72, 0.0))
                .collect();
            append_beam_strip(trim, &trim_pts, 0.14, thick * 1.55);
            // Protruding horizontal red purlin ends under curved gable overhang
            for &pf in &[0.32f32, 0.66f32] {
                let v = pf * v_split;
                let py = y_main(v) - thick * 1.45;
                let pz = sz * v * hz;
                append_box_at(
                    trim,
                    Vec3::new(sx * (x_wall + (xg - x_wall) * 0.55), py, pz),
                    Vec3::new((xg - x_wall) * 1.15, 0.11, 0.11),
                    0.5,
                );
                if p.gold_caps {
                    append_gold_cap(gold, Vec3::new(sx * (xg + 0.02), py, pz), Vec3::new(sx, 0.0, 0.0), 0.11, 0.11);
                }
            }
        }

        // Recessed triangular plaster gable wall (`tsuma`) + crimson timber truss
        let segs_g = 12usize;
        let wx = sx * x_wall;
        let n_out = Vec3::new(sx, 0.0, 0.0);
        let gb = wall.positions.len() as u32;
        for i in 0..=segs_g {
            let f = i as f32 / segs_g as f32;
            let z = lerp(-zg, zg, f);
            let v = (z.abs() / hz).min(v_split);
            let y_top = y_main(v) + 0.04 * h * (1.0 - v).powi(2) - thick * 0.5;
            wall.push_vert(Vec3::new(wx, y_split - 0.04, z), n_out, Vec2::new(f, 0.0));
            wall.push_vert(Vec3::new(wx, y_top, z), n_out, Vec2::new(f, 1.0));
        }
        for i in 0..segs_g as u32 {
            let a = gb + i * 2;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            if sx > 0.0 {
                wall.push_tri(a, b, c);
                wall.push_tri(b, d, c);
            } else {
                wall.push_tri(a, c, b);
                wall.push_tri(b, c, d);
            }
        }
        let gh = (h - y_split).max(0.3);
        let tx = sx * (x_wall + 0.06);
        append_box_at(trim, Vec3::new(tx, y_split + 0.07, 0.0), Vec3::new(0.15, 0.15, zg * 1.98), 0.5);
        append_box_at(trim, Vec3::new(tx, y_split + gh * 0.42, 0.0), Vec3::new(0.15, 0.14, zg * 1.08), 0.5);
        append_box_at(trim, Vec3::new(tx, y_split + gh * 0.50, 0.0), Vec3::new(0.15, gh * 0.94, 0.15), 0.5);
        for &sz in &[-1.0f32, 1.0f32] {
            append_box_at(trim, Vec3::new(tx, y_split + gh * 0.22, sz * zg * 0.44), Vec3::new(0.13, gh * 0.40, 0.13), 0.5);
            // Diagonal gable knee brace
            let br_pts = [
                Vec3::new(tx, y_split + gh * 0.44, sz * zg * 0.08),
                Vec3::new(tx, y_split + gh * 0.08, sz * zg * 0.56),
            ];
            append_beam_strip(trim, &br_pts, 0.11, 0.10);
        }
        if p.finials {
            append_gegyo_pendant(
                gold,
                Vec3::new(sx * (xg - 0.04), h - gh * 0.27, 0.0),
                Vec3::new(sx, 0.0, 0.0),
                (zg * 0.30).clamp(0.32, 0.68),
                (gh * 0.38).clamp(0.36, 0.72),
            );
        }
    }

    // 3) 4 lower diagonal hip ridges (`kudari-mune`), corner finials & hanging wind-bells
    for &sx in &[-1.0f32, 1.0f32] {
        for &sz in &[-1.0f32, 1.0f32] {
            let mut ridge_pts = Vec::with_capacity(10);
            for k in 0..=9 {
                let sc = (k as f32 / 9.0) * 0.98;
                let v = lerp(v_split, 1.0, sc);
                let x = sx * lerp(xg, hx, sc);
                let z = sz * lerp(zg, hz, sc);
                let y = y_main(v) + y_lift(1.0, v) + p.ridge * 0.42;
                ridge_pts.push(Vec3::new(x, y, z));
            }
            append_beam_strip(tiles, &ridge_pts, p.ridge * 0.86, p.ridge * 0.90);
            let dir = Vec3::new(sx * (hx - xg), 0.0, sz * (hz - zg)).norm();
            if p.finials {
                // Ornate dark/gold onigawara at inner hip elbow where gable meets hip (outer eave corners stay sleek curved tiles!)
                let hip_shoulder = ridge_pts[1];
                append_ridge_finial(tiles, gold, hip_shoulder + Vec3::new(0.0, 0.03, 0.0), dir, (p.ridge * 1.22).clamp(0.20, 0.36));
            }
            let corner_under = Vec3::new(sx * (hx - 0.14), y_main(1.0) + y_lift(1.0, 1.0) - thick * 1.15, sz * (hz - 0.14));
            if p.gold_caps {
                let wrap_pt = Vec3::new(sx * (hx - 0.06), y_main(1.0) + y_lift(1.0, 1.0) - thick * 0.72, sz * (hz - 0.06));
                append_box_at(gold, wrap_pt, Vec3::new(0.19, thick * 1.28, 0.19), 0.5);
            }
            if p.bells {
                append_corner_bell(gold, corner_under - Vec3::new(0.0, 0.02, 0.0), 0.64);
            }
        }
    }

    // 4) Heavy multi-tier main ridge (`ōmune`) + bold upturned `onigawara` end finials
    if p.ridge > 0.01 {
        let ridge_pts: Vec<Vec3> = (0..=10)
            .map(|k| {
                let u = k as f32 / 10.0 * 2.0 - 1.0;
                let x = u * (xg + 0.08);
                let y = h + p.ridge * 0.54 + 0.065 * h * u * u;
                Vec3::new(x, y, 0.0)
            })
            .collect();
        append_beam_strip(tiles, &ridge_pts, p.ridge * 1.28, p.ridge * 1.44);
        let top_cap: Vec<Vec3> = ridge_pts
            .iter()
            .map(|&v| v + Vec3::new(0.0, p.ridge * 0.72, 0.0))
            .collect();
        append_beam_strip(tiles, &top_cap, p.ridge * 0.88, p.ridge * 0.52);
        if p.finials {
            for &sx in &[-1.0f32, 1.0f32] {
                let tip = Vec3::new(sx * (xg + 0.06), h + p.ridge * 0.58 + 0.065 * h, 0.0);
                append_ridge_finial(tiles, gold, tip, Vec3::new(sx, 0.0, 0.0), (p.ridge * 1.85).clamp(0.26, 0.56));
            }
        }
    }
}

/// Builds multi-part high-craft architectural roof returning `(tiles, trim, wall, gold)`.
pub fn build_craft_roof_parts(p: &CraftRoofParams) -> (Mesh, Mesh, Mesh, Mesh) {
    let mut tiles = Mesh::new();
    let mut trim = Mesh::new();
    let mut wall = Mesh::new();
    let mut gold = Mesh::new();

    match p.style.to_lowercase().as_str() {
        "karahafu" | "wave" | "canopy" => build_karahafu_parts(p, &mut tiles, &mut trim, &mut gold),
        "irimoya" | "irimoya_craft" => build_irimoya_parts(p, &mut tiles, &mut trim, &mut wall, &mut gold),
        _ => build_hip_or_mokoshi_parts(p, &mut tiles, &mut trim, &mut gold),
    }

    for mesh in [&mut tiles, &mut trim, &mut wall, &mut gold] {
        if !mesh.positions.is_empty() {
            mesh.compute_autosmooth_normals(42.0);
        }
    }
    (tiles, trim, wall, gold)
}
