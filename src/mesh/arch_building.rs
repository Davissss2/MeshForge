// Layer-1 Universal Parametric Building & Styled Cliff/Mountain Generators (0 theme hardcodes)
// Provides: `building` (multi-material architectural generator for Edo/timber/stone/modern/scifi)
// and `build_cliff_mesh_styled` (`strata` | `basalt` | `crag` | `mesa` | `mountain`).

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::arch_coastal::{
    build_arched_arcade_facade, build_glazed_gallery, build_pitched_roof_dormers,
    build_wrought_iron_balcony,
};
use super::arch_env::{append_box_at, build_roof_mesh, fbm3, RoofParams};
use super::arch_facade::{
    build_balcony, build_entrance_door, build_exterior_utilities, build_flat_parapet_roof,
    build_gable_pediments, build_recessed_story, build_shutter_ground_facade,
    build_storefront_facade, FacadeTargets,
};
use super::arch_industrial::{
    apply_building_ao_vcols, build_industrial_roof_details, build_industrial_sides,
    build_jp_kanban_signs, build_loading_dock, seed_hash,
};
use super::{ensure_outward_winding, Mesh};

/// Parameters for the universal parametric `building` primitive (Layer-1).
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
    pub bays: u32,
    pub win_recess: f32,
    pub storefront: bool,
    pub awning: bool,
    pub shutters: bool,
    pub balcony: bool,
    pub door: bool,
    pub ac_units: bool,
    pub roof_detail: bool,
    pub arcade: bool,
    pub gallery: bool,
    pub balcony_style: String,
    pub uv_scale: f32,
    pub seed: u32,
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
            bays: 0,
            win_recess: 0.16,
            storefront: false,
            awning: false,
            shutters: false,
            balcony: false,
            door: true,
            ac_units: false,
            roof_detail: true,
            arcade: false,
            gallery: false,
            balcony_style: String::new(),
            uv_scale: 0.5,
            seed: 0,
        }
    }
}

impl BuildingParams {
    /// Apply Layer-2 architectural style defaults (called BEFORE explicit user CLI/DSL overrides).
    pub fn apply_style_preset(&mut self, style_name: &str) {
        let st = style_name.trim().to_lowercase();
        self.style = st.clone();
        match st.as_str() {
            "jp_konbini" | "konbini" | "shop" => {
                self.w = 8.4; self.h = 3.5; self.d = 6.2; self.floors = 1;
                self.roof_style = "flat".into(); self.eaves = 0.0; self.veranda = false;
                self.bays = 4; self.win_recess = 0.22; self.storefront = true; self.awning = true;
                self.shutters = false; self.balcony = false; self.door = false; self.ac_units = true; self.roof_detail = true;
            }
            "jp_apartment" | "apartment" | "mansion" | "danchi" => {
                self.w = 10.0; self.h = 2.9; self.d = 6.8; self.floors = 3;
                self.roof_style = "flat".into(); self.eaves = 0.0; self.veranda = false;
                self.bays = 4; self.win_recess = 0.20; self.storefront = false; self.awning = false;
                self.shutters = false; self.balcony = true; self.door = true; self.ac_units = true; self.roof_detail = true;
            }
            "jp_house" | "house_jp" | "minka_modern" => {
                self.w = 7.2; self.h = 2.75; self.d = 5.6; self.floors = 2;
                self.roof_style = "gable".into(); self.eaves = 0.56; self.veranda = false;
                self.bays = 3; self.win_recess = 0.18; self.storefront = false; self.awning = false;
                self.shutters = true; self.balcony = true; self.door = true; self.ac_units = true; self.roof_detail = true;
            }
            "jp_warehouse" | "warehouse" | "soko" | "factory" => {
                self.w = 11.0; self.h = 4.6; self.d = 8.0; self.floors = 1;
                self.roof_style = "gable".into(); self.roof_h = 1.5; self.eaves = 0.36; self.veranda = false;
                self.bays = 4; self.win_recess = 0.22; self.storefront = false; self.awning = false;
                self.shutters = true; self.balcony = false; self.door = false; self.ac_units = true; self.roof_detail = true;
            }
            "modern" => {
                self.roof_style = "flat".into(); self.veranda = false;
                self.win_recess = 0.18; self.balcony = false; self.door = true; self.roof_detail = true;
            }
            "scifi" => {
                self.roof_style = "flat".into(); self.veranda = false;
                self.win_recess = 0.20; self.door = true; self.roof_detail = true;
            }
            "stone" => {
                self.roof_style = "hip".into(); self.veranda = false;
                self.win_recess = 0.20; self.door = true;
            }
            "coastal_eu" | "harbor" | "port" | "galician" | "mediterranean" => {
                self.w = 9.2; self.h = 3.1; self.d = 6.8; self.floors = 3;
                self.roof_style = "hip".into(); self.roof_h = 2.1; self.eaves = 0.42; self.veranda = false;
                self.bays = 4; self.win_recess = 0.22; self.storefront = false; self.awning = false;
                self.shutters = true; self.balcony = true; self.door = false; self.ac_units = false;
                self.roof_detail = true; self.arcade = true; self.gallery = true;
                self.balcony_style = "wrought_iron".into();
            }
            "timber" => {
                self.roof_style = "gable".into(); self.veranda = true;
                self.win_recess = 0.16; self.door = true;
            }
            _ => {}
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

/// Backward-compatible 5-part builder returning `(plinth, wall, trim, windows, roof)`.
#[allow(dead_code)]
#[allow(dead_code)]
pub fn build_building_parts(p: &BuildingParams) -> (Mesh, Mesh, Mesh, Mesh, Mesh) {
    let (pl, wa, mut tr, wi, rf, ac) = build_building_parts_ex(p);
    if !ac.positions.is_empty() {
        tr.merge(&ac);
    }
    (pl, wa, tr, wi, rf)
}

/// Full 6-part architectural building builder returning `(plinth, wall, trim, windows, roof, accent)`.
/// Base sits cleanly at `y = 0.0`, centered in XZ, with real recessed window/door/balcony/roof depth.
pub fn build_building_parts_ex(p: &BuildingParams) -> (Mesh, Mesh, Mesh, Mesh, Mesh, Mesh) {
    let w = p.w.clamp(1.6, 48.0);
    let floor_h = p.h.clamp(1.6, 14.0);
    let d = p.d.clamp(1.6, 48.0);
    let floors = p.floors.clamp(1, 8);
    let st = p.style.to_lowercase();
    let rstyle = p.roof_style.to_lowercase();
    let is_pagoda = rstyle == "pagoda" || (st == "edo" && floors >= 2);
    let uv_s = p.uv_scale.clamp(0.05, 8.0);
    let is_urban = matches!(
        st.as_str(),
        "modern" | "scifi" | "jp_konbini" | "konbini" | "shop"
            | "jp_apartment" | "apartment" | "mansion" | "danchi"
            | "jp_house" | "house_jp" | "minka_modern"
            | "jp_warehouse" | "warehouse" | "soko" | "factory"
            | "coastal_eu" | "harbor" | "port" | "galician" | "mediterranean"
    );

    let plinth_h = if is_urban {
        0.28
    } else {
        (floor_h * 0.20).clamp(0.32, 0.95)
    };

    let mut m_plinth = Mesh::new();
    let mut m_wall = Mesh::new();
    let mut m_trim = Mesh::new();
    let mut m_win = Mesh::new();
    let mut m_roof = Mesh::new();
    let mut m_accent = Mesh::new();

    // Stone/concrete foundation plinth + optional timber veranda deck
    let pad = if p.veranda { 0.72 } else if is_urban { 0.20 } else { 0.32 };
    append_box_at(
        &mut m_plinth,
        Vec3::new(0.0, plinth_h * 0.5, 0.0),
        Vec3::new(w + pad, plinth_h, d + pad),
        uv_s,
    );
    if p.veranda && !is_urban {
        append_box_at(
            &mut m_trim,
            Vec3::new(0.0, plinth_h + 0.09, 0.0),
            Vec3::new(w + 0.44, 0.18, d + 0.44),
            uv_s,
        );
    }

    // Dark water-table base kickplate trim at plinth junction (grounds world-tiled facades against pavement)
    if is_urban {
        append_box_at(
            &mut m_trim,
            Vec3::new(0.0, plinth_h + 0.07, 0.0),
            Vec3::new(w + 0.12, 0.14, d + 0.12),
            uv_s,
        );
    }

    let is_industrial = matches!(st.as_str(), "jp_warehouse" | "warehouse" | "soko" | "factory");
    let is_jp_signable = matches!(
        st.as_str(),
        "jp_konbini" | "konbini" | "shop" | "jp_apartment" | "apartment" | "mansion" | "danchi"
    );

    let mut cur_y = plinth_h;
    for fi in 0..floors {
        let shrink = if is_pagoda { 0.78f32.powi(fi as i32) } else { 1.0 };
        let fw = (w * shrink).max(1.6);
        let fd = (d * shrink).max(1.6);
        let fh = floor_h * if fi == 0 || is_urban { 1.0 } else { 0.90 };
        let cy = cur_y + fh * 0.5;
        let bays_x = if p.bays > 0 { p.bays } else { (fw / 2.2).round().clamp(2.0, 8.0) as u32 };
        let bays_z = (fd / 2.4).round().clamp(1.0, 6.0) as u32;

        let is_ground = fi == 0;
        let has_arcade = is_ground && p.arcade && !is_pagoda;
        let has_storefront = is_ground && p.storefront && !has_arcade;
        let has_shutter_ground = is_ground && p.shutters && !p.storefront && !has_arcade && is_industrial;
        let has_center_door = is_ground && p.door && !has_storefront && !has_shutter_ground && !has_arcade && fw >= 3.2;
        let has_gallery = !is_ground && p.gallery && !is_pagoda && (fi == floors - 1 || !p.balcony);
        let has_balcony = !is_ground && p.balcony && !has_gallery && !is_pagoda;
        let win_bot_f = if is_urban { 0.28 } else { 0.24 };
        let win_top_f = if is_urban { 0.80 } else { 0.74 };

        {
            let mut tgt = FacadeTargets {
                plinth: &mut m_plinth,
                wall: &mut m_wall,
                trim: &mut m_trim,
                win: &mut m_win,
                roof: &mut m_roof,
                accent: &mut m_accent,
            };
            if is_industrial && has_shutter_ground {
                build_industrial_sides(&mut tgt, cur_y, fw, fh, fd, p.win_recess, bays_x, bays_z, p.seed, uv_s);
            } else {
                build_recessed_story(
                    &mut tgt, cur_y, fw, fh, fd, p.win_recess, bays_x, bays_z,
                    win_bot_f, win_top_f,
                    has_storefront || has_shutter_ground || has_arcade,
                    has_balcony,
                    has_center_door,
                    p.shutters && !has_shutter_ground,
                    p.seed.wrapping_add(fi * 31),
                    uv_s,
                );
            }
            if has_arcade {
                build_arched_arcade_facade(&mut tgt, cur_y, fw, fh, fd, bays_x, uv_s);
            } else if has_storefront {
                let show_awn = p.awning && (p.seed == 0 || (seed_hash(p.seed, 7) & 7) != 0);
                build_storefront_facade(&mut tgt, cur_y, fw, fh, fd, p.win_recess, show_awn, uv_s);
            } else if has_shutter_ground {
                build_shutter_ground_facade(&mut tgt, cur_y, fw, fh, fd, p.win_recess, bays_x, p.seed, uv_s);
                build_loading_dock(&mut tgt, plinth_h, fw, fh, fd, bays_x, uv_s);
            } else if has_center_door {
                build_entrance_door(&mut tgt, cur_y, fw, fh, fd, p.win_recess, uv_s);
            }
            if has_gallery {
                build_glazed_gallery(&mut tgt, cur_y, fw, fh, fd, bays_x, uv_s);
            } else if has_balcony {
                if p.balcony_style.eq_ignore_ascii_case("wrought_iron") || p.balcony_style.eq_ignore_ascii_case("iron") || p.balcony_style.eq_ignore_ascii_case("forja") {
                    build_wrought_iron_balcony(&mut tgt, cur_y, fw, fh, fd, bays_x, uv_s);
                } else {
                    build_balcony(&mut tgt, cur_y, fw, fh, fd, bays_x, uv_s);
                }
            }
        }

        // Architectural corner columns + horizontal floor stringcourse / cornice band
        let post_w = (fw.min(fd) * 0.052).clamp(0.14, 0.36);
        for &sx in &[-0.5, 0.5] {
            for &sz in &[-0.5, 0.5] {
                append_box_at(
                    &mut m_trim,
                    Vec3::new(sx * fw, cy, sz * fd),
                    Vec3::new(post_w, fh + 0.04, post_w),
                    uv_s,
                );
            }
        }
        let beam_h = (fh * 0.09).clamp(0.14, 0.30);
        append_box_at(
            &mut m_trim,
            Vec3::new(0.0, cur_y + fh - beam_h * 0.5, 0.0),
            Vec3::new(fw + 0.16, beam_h, fd + 0.16),
            uv_s,
        );

        let is_top = fi + 1 == floors;
        if is_top {
            if rstyle == "flat" {
                let mut tgt = FacadeTargets {
                    plinth: &mut m_plinth, wall: &mut m_wall, trim: &mut m_trim,
                    win: &mut m_win, roof: &mut m_roof, accent: &mut m_accent,
                };
                let par_h = (fh * 0.22).clamp(0.36, 0.72);
                build_flat_parapet_roof(&mut tgt, cur_y + fh, fw, fd, par_h, p.roof_detail, p.seed, uv_s);
            } else {
                let rh = if p.roof_h > 0.05 {
                    p.roof_h
                } else {
                    (fh * 0.72).clamp(0.65, 8.0)
                };
                let rp = RoofParams {
                    style: rstyle.clone(),
                    span: fw + 0.36,
                    depth: fd + 0.36,
                    height: rh,
                    curve: if matches!(rstyle.as_str(), "curved" | "irimoya" | "pagoda") { 0.34 } else { 0.05 },
                    eaves: p.eaves.clamp(0.0, 2.0),
                    tiles: 18,
                    ridge: 0.16,
                };
                let rm = build_roof_mesh(&rp);
                append_mesh_translated(&mut m_roof, &rm, Vec3::new(0.0, cur_y + fh - 0.04, 0.0));
                if rstyle == "gable" {
                    build_gable_pediments(&mut m_wall, cur_y + fh, fw, fd, rh, uv_s);
                    if is_industrial && p.roof_detail {
                        let mut tgt = FacadeTargets {
                            plinth: &mut m_plinth, wall: &mut m_wall, trim: &mut m_trim,
                            win: &mut m_win, roof: &mut m_roof, accent: &mut m_accent,
                        };
                        build_industrial_roof_details(&mut tgt, cur_y + fh, rh, fw, fd, p.seed, uv_s);
                    }
                }
                if p.roof_detail && (p.arcade || p.gallery) && matches!(rstyle.as_str(), "hip" | "gable") {
                    let mut tgt = FacadeTargets {
                        plinth: &mut m_plinth, wall: &mut m_wall, trim: &mut m_trim,
                        win: &mut m_win, roof: &mut m_roof, accent: &mut m_accent,
                    };
                    build_pitched_roof_dormers(&mut tgt, cur_y + fh, rh, fw, fd, bays_x, uv_s);
                }
                // Projecting eave fascia, rain gutter lip & heavy kawara ridge cap beam
                let ev = p.eaves.clamp(0.0, 2.0);
                for &sz in &[-1.0f32, 1.0f32] {
                    append_box_at(
                        &mut m_trim,
                        Vec3::new(0.0, cur_y + fh - 0.06, sz * (fd * 0.5 + ev * 0.85)),
                        Vec3::new(fw + ev * 1.7, 0.12, 0.11),
                        uv_s,
                    );
                }
                if matches!(rstyle.as_str(), "gable" | "hip" | "irimoya" | "curved") {
                    let ridge_len = if rstyle == "hip" { (fw * 0.55).max(1.0) } else { fw + ev * 1.4 };
                    append_box_at(
                        &mut m_trim,
                        Vec3::new(0.0, cur_y + fh + rh + 0.06, 0.0),
                        Vec3::new(ridge_len, 0.20, 0.24),
                        uv_s,
                    );
                    for &sx in &[-1.0f32, 1.0f32] {
                        append_box_at(
                            &mut m_trim,
                            Vec3::new(sx * (ridge_len * 0.5), cur_y + fh + rh + 0.14, 0.0),
                            Vec3::new(0.18, 0.30, 0.28),
                            uv_s,
                        );
                    }
                }
            }
        } else if is_pagoda {
            let rp = RoofParams {
                style: "irimoya".into(),
                span: fw + 0.45,
                depth: fd + 0.45,
                height: (fh * 0.48).clamp(0.55, 4.5),
                curve: 0.38,
                eaves: (p.eaves * 1.15).clamp(0.25, 2.0),
                tiles: 16,
                ridge: 0.0,
            };
            let rm = build_roof_mesh(&rp);
            append_mesh_translated(&mut m_roof, &rm, Vec3::new(0.0, cur_y + fh - 0.05, 0.0));
        }

        cur_y += fh;
    }

    if p.ac_units && !is_pagoda {
        let mut tgt = FacadeTargets {
            plinth: &mut m_plinth, wall: &mut m_wall, trim: &mut m_trim,
            win: &mut m_win, roof: &mut m_roof, accent: &mut m_accent,
        };
        build_exterior_utilities(&mut tgt, plinth_h, cur_y - plinth_h, w, d, floors, p.seed, uv_s);
    }
    if is_jp_signable && (p.seed > 0 || matches!(st.as_str(), "jp_konbini" | "konbini" | "shop")) {
        let mut tgt = FacadeTargets {
            plinth: &mut m_plinth, wall: &mut m_wall, trim: &mut m_trim,
            win: &mut m_win, roof: &mut m_roof, accent: &mut m_accent,
        };
        build_jp_kanban_signs(&mut tgt, plinth_h, cur_y - plinth_h, w, d, p.seed, uv_s);
    }

    apply_building_ao_vcols(&mut m_wall, plinth_h, cur_y);

    for m in [&mut m_plinth, &mut m_wall, &mut m_trim, &mut m_win, &mut m_accent] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(30.0);
            ensure_outward_winding(m);
        }
    }
    if !m_roof.positions.is_empty() {
        // Sharp 16-deg crease keeps gable/hip roof slopes & tile ribs crisp (zero blurry halo!)
        m_roof.compute_autosmooth_normals(16.0);
        ensure_outward_winding(&mut m_roof);
    }
    (m_plinth, m_wall, m_trim, m_win, m_roof, m_accent)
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
