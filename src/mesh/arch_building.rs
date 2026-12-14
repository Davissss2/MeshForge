// Layer-1 Universal Parametric Building & Styled Cliff/Mountain Generators (0 theme hardcodes)
// Provides: `building` (multi-material architectural generator for Edo/timber/stone/modern/scifi)
// and `build_cliff_mesh_styled` (`strata` | `basalt` | `crag` | `mesa` | `mountain`).

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::arch_env::{append_box_at, build_roof_mesh, fbm3, RoofParams};
use super::{ensure_outward_winding, Mesh};

/// Parameters for the universal parametric `building` primitive.
#[derive(Clone, Debug)]
pub struct BuildingParams {
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub floors: u32,
    pub roof_style: String,
    pub style: String,
    pub eaves: f32,
    pub veranda: bool,
    pub roof_h: f32,
}

impl Default for BuildingParams {
    fn default() -> Self {
        Self {
            w: 6.0,
            h: 2.8,
            d: 4.4,
            floors: 1,
            roof_style: "irimoya".into(),
            style: "edo".into(),
            eaves: 0.48,
            veranda: true,
            roof_h: 0.0,
        }
    }
}

fn append_mesh_translated(dst: &mut Mesh, src: &Mesh, off: Vec3) {
    let base = dst.positions.len() as u32;
    for i in 0..src.positions.len() {
        let p = src.positions[i];
        let n = src.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
        let uv = src.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
        dst.push_vert(
            Vec3::new(p[0] + off.x, p[1] + off.y, p[2] + off.z),
            Vec3::from_arr(n),
            Vec2::new(uv[0], uv[1]),
        );
    }
    for &idx in &src.indices {
        dst.indices.push(base + idx);
    }
}

/// Build a multi-material architectural building returning `(plinth, wall, trim, windows, roof)`.
/// Base sits cleanly at `y = 0.0`, centered in XZ.
pub fn build_building_parts(p: &BuildingParams) -> (Mesh, Mesh, Mesh, Mesh, Mesh) {
    let w = p.w.clamp(1.2, 48.0);
    let floor_h = p.h.clamp(1.2, 14.0);
    let d = p.d.clamp(1.2, 48.0);
    let floors = p.floors.clamp(1, 6);
    let st = p.style.to_lowercase();
    let rstyle = p.roof_style.to_lowercase();
    let is_pagoda = rstyle == "pagoda" || (st == "edo" && floors >= 2);

    let plinth_h = if st == "modern" || st == "scifi" {
        0.35
    } else {
        (floor_h * 0.20).clamp(0.32, 0.95)
    };

    let mut m_plinth = Mesh::new();
    let mut m_wall = Mesh::new();
    let mut m_trim = Mesh::new();
    let mut m_win = Mesh::new();
    let mut m_roof = Mesh::new();

    // Stone foundation plinth + optional timber/stone veranda deck
    let pad = if p.veranda { 0.72 } else { 0.32 };
    append_box_at(
        &mut m_plinth,
        Vec3::new(0.0, plinth_h * 0.5, 0.0),
        Vec3::new(w + pad, plinth_h, d + pad),
        0.5,
    );
    if p.veranda && !matches!(st.as_str(), "modern" | "scifi") {
        append_box_at(
            &mut m_trim,
            Vec3::new(0.0, plinth_h + 0.09, 0.0),
            Vec3::new(w + 0.44, 0.18, d + 0.44),
            0.5,
        );
    }

    let mut cur_y = plinth_h;
    for fi in 0..floors {
        let shrink = if is_pagoda { 0.78f32.powi(fi as i32) } else { 1.0 };
        let fw = (w * shrink).max(1.2);
        let fd = (d * shrink).max(1.2);
        let fh = floor_h * if fi == 0 { 1.0 } else { 0.88 };
        let cy = cur_y + fh * 0.5;

        // Main floor structural wall body
        append_box_at(&mut m_wall, Vec3::new(0.0, cy, 0.0), Vec3::new(fw, fh, fd), 0.5);

        // Recessed/proud window screen bands on front/back and side walls
        let win_h = fh * if matches!(st.as_str(), "modern" | "scifi") { 0.56 } else { 0.48 };
        let win_y = cur_y + fh * 0.46;
        append_box_at(
            &mut m_win,
            Vec3::new(0.0, win_y, 0.0),
            Vec3::new(fw * 0.82, win_h, fd + 0.09),
            0.5,
        );
        append_box_at(
            &mut m_win,
            Vec3::new(0.0, win_y, 0.0),
            Vec3::new(fw + 0.09, win_h, fd * 0.76),
            0.5,
        );

        // Architectural corner columns + upper eave/floor cornice beam
        let post_w = (fw.min(fd) * 0.065).clamp(0.14, 0.42);
        for &sx in &[-0.5, 0.5] {
            for &sz in &[-0.5, 0.5] {
                append_box_at(
                    &mut m_trim,
                    Vec3::new(sx * fw, cy, sz * fd),
                    Vec3::new(post_w, fh + 0.04, post_w),
                    0.5,
                );
            }
        }
        let beam_h = (fh * 0.13).clamp(0.16, 0.40);
        append_box_at(
            &mut m_trim,
            Vec3::new(0.0, cur_y + fh - beam_h * 0.5, 0.0),
            Vec3::new(fw + 0.18, beam_h, fd + 0.18),
            0.5,
        );

        let is_top = fi + 1 == floors;
        if is_top {
            if rstyle == "flat" {
                let par_h = (fh * 0.18).clamp(0.22, 0.65);
                append_box_at(
                    &mut m_roof,
                    Vec3::new(0.0, cur_y + fh + par_h * 0.5, 0.0),
                    Vec3::new(fw + 0.24, par_h, fd + 0.24),
                    0.5,
                );
            } else {
                let rh = if p.roof_h > 0.05 {
                    p.roof_h
                } else {
                    (fh * 0.72).clamp(0.65, 8.0)
                };
                let rp = RoofParams {
                    style: rstyle.clone(),
                    span: fw + 0.34,
                    depth: fd + 0.34,
                    height: rh,
                    curve: if matches!(rstyle.as_str(), "curved" | "irimoya" | "pagoda") { 0.34 } else { 0.08 },
                    eaves: p.eaves.clamp(0.0, 2.0),
                    tiles: 12,
                    ridge: 0.14,
                };
                let rm = build_roof_mesh(&rp);
                append_mesh_translated(&mut m_roof, &rm, Vec3::new(0.0, cur_y + fh - 0.04, 0.0));
            }
        } else if is_pagoda {
            // Intermediate flared tier roof skirt on multi-story pagodas/castles
            let rp = RoofParams {
                style: "irimoya".into(),
                span: fw + 0.45,
                depth: fd + 0.45,
                height: (fh * 0.48).clamp(0.55, 4.5),
                curve: 0.38,
                eaves: (p.eaves * 1.15).clamp(0.25, 2.0),
                tiles: 12,
                ridge: 0.0,
            };
            let rm = build_roof_mesh(&rp);
            append_mesh_translated(&mut m_roof, &rm, Vec3::new(0.0, cur_y + fh - 0.05, 0.0));
        }

        cur_y += fh;
    }

    for m in [&mut m_plinth, &mut m_wall, &mut m_trim, &mut m_win, &mut m_roof] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(42.0);
            ensure_outward_winding(m);
        }
    }
    (m_plinth, m_wall, m_trim, m_win, m_roof)
}

/// Universal parametric cliff/mesa/mountain generator with explicit style control:
/// - `strata`: natural uneven rocky geological ledges (noise-broken, zero uniform pancake rings)
/// - `basalt` | `crag` | `mesa`: sheer vertical faceted cliff monolith with strictly flat plateau at `y = h`
/// - `mountain` | `peak` | `ridge`: wide-base tapered multi-ridge mountain peak rooted cleanly at `y = 0`
pub fn build_cliff_mesh_styled(
    w: f32,
    h: f32,
    d: f32,
    strata: u32,
    overhang: f32,
    style: &str,
    seed: u64,
) -> Mesh {
    let mut m = Mesh::new();
    let w = w.clamp(1.0, 120.0);
    let h = h.clamp(1.0, 80.0);
    let d = d.clamp(1.0, 120.0);
    let st = style.to_lowercase();
    let strata_n = strata.clamp(2, 14) as f32;
    let ov = overhang.clamp(0.0, 0.55);

    let is_mountain = matches!(st.as_str(), "mountain" | "peak" | "ridge");
    let is_basalt = matches!(st.as_str(), "basalt" | "crag" | "mesa");

    let seg_u = if is_basalt { 20usize } else { 28usize };
    let seg_v = 16usize;

    for iv in 0..=seg_v {
        let fv = iv as f32 / seg_v as f32;
        let y = fv * h;
        for iu in 0..=seg_u {
            let fu = iu as f32 / seg_u as f32;
            let ang = fu * TAU;
            let ca = ang.cos();
            let sa = ang.sin();
            let n_dir = Vec3::new(ca, 0.0, sa);

            let rad_mul = if is_mountain {
                // Wide grounded base (1.15x at y=0) tapering smoothly with dramatic fBm ridgelines to sharp peak
                let ridge_ang = fbm3(Vec3::new(ca * 2.4, 0.35, sa * 2.4), seed, 3);
                let ridge_fin = 1.0 - fbm3(Vec3::new(ca * 4.2, fv * 1.4, sa * 4.2), seed.wrapping_add(91), 2).abs();
                let slope = (1.0 - fv).powf(1.18);
                let base_flare = 1.0 + (1.0 - fv).powi(3) * 0.28;
                (slope * base_flare * (0.92 + ridge_ang * 0.28 + (ridge_fin - 0.5) * 0.24)).max(0.015)
            } else if is_basalt {
                // Sheer vertical angular crag walls wider at base, strictly level mesa rim at fv=1
                let col_facet = (ang * 7.0 + fbm3(Vec3::new(ca * 1.8, 0.2, sa * 1.8), seed, 2) * 1.4).cos() * 0.065;
                let vert_crag = fbm3(Vec3::new(ca * 2.8, fv * 1.1, sa * 2.8), seed.wrapping_add(37), 3) * 0.16;
                let base_buttress = 1.0 + (1.0 - fv).powi(2) * 0.26;
                let ov_bulge = ov * (fv * std::f32::consts::PI).sin() * fv * 0.45;
                (base_buttress + col_facet + vert_crag + ov_bulge).clamp(0.55, 1.50)
            } else {
                // Organic irregular geological strata (phase-warped by angle so it never looks like stacked discs)
                let warp = fbm3(Vec3::new(ca * 2.0, fv * 2.2, sa * 2.0), seed.wrapping_add(19), 3);
                let ledge = ((fv * strata_n + warp * 1.35) * TAU).sin() * 0.045;
                let base_flare = 1.0 + (1.0 - fv).powi(2) * 0.18;
                let top_taper = if fv > 0.90 { 1.0 - (fv - 0.90) / 0.10 * 0.14 } else { 1.0 };
                let overhang_bulge = 1.0 + ov * ((fv * std::f32::consts::PI).sin() * fv.powf(0.7));
                let crag = fbm3(Vec3::new(ca * 2.2, fv * 2.4, sa * 2.2), seed, 4);
                (base_flare * top_taper * overhang_bulge + ledge + crag * 0.20).clamp(0.42, 1.55)
            };

            let p = Vec3::new(ca * w * 0.5 * rad_mul, y, sa * d * 0.5 * rad_mul);
            m.push_vert(p, n_dir, Vec2::new(fu * 3.0, fv * 2.0));
        }
    }

    let stride = (seg_u + 1) as u32;
    for iv in 0..seg_v as u32 {
        for iu in 0..seg_u as u32 {
            let a = iv * stride + iu;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            m.push_tri(a, b, c);
            m.push_tri(b, d, c);
        }
    }

    // Strictly flat top cap for basalt/mesa/strata; subtle peak tip for mountain
    let top_y = if is_mountain { h * 1.02 } else { h };
    let top_c = m.push_vert(Vec3::new(0.0, top_y, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5, 0.5));
    let top_ring = seg_v as u32 * stride;
    for iu in 0..seg_u as u32 {
        m.push_tri(top_ring + iu, top_ring + iu + 1, top_c);
    }
    let bot_c = m.push_vert(Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0), Vec2::new(0.5, 0.5));
    for iu in 0..seg_u as u32 {
        m.push_tri(bot_c, iu + 1, iu);
    }

    m.compute_autosmooth_normals(if is_basalt { 38.0 } else { 48.0 });
    ensure_outward_winding(&mut m);
    m
}
