// Layer-1 Universal Parametric Architectural Extensions:
// Arched ground-floor arcades (soportales), projecting glazed galleries (galerías acristaladas),
// wrought-iron balconies (balcones de forja), and pitched roof dormers + chimneys.
// Composable by ANY style (coastal European, harbor, Mediterranean, classical, medieval, fantasy).

use std::f32::consts::PI;

use crate::math::{Vec2, Vec3};
use super::arch_env::append_box_at;
use super::arch_facade::FacadeTargets;
use super::Mesh;

fn append_oriented_box(
    mesh: &mut Mesh,
    p0: Vec3,
    p1: Vec3,
    thick_xy: f32,
    depth_z: f32,
    uv_s: f32,
) {
    let d = p1 - p0;
    let len = d.len();
    if len < 1e-4 {
        return;
    }
    let dir = d * (1.0 / len);
    let n_xy = Vec3::new(-dir.y, dir.x, 0.0).norm();
    let ctr = (p0 + p1) * 0.5;
    let hl = len * 0.5;
    let ht = thick_xy * 0.5;
    let hz = depth_z * 0.5;
    let vz = Vec3::new(0.0, 0.0, 1.0);
    let corners = [
        ctr - dir * hl - n_xy * ht - vz * hz,
        ctr + dir * hl - n_xy * ht - vz * hz,
        ctr + dir * hl + n_xy * ht - vz * hz,
        ctr - dir * hl + n_xy * ht - vz * hz,
        ctr - dir * hl - n_xy * ht + vz * hz,
        ctr + dir * hl - n_xy * ht + vz * hz,
        ctr + dir * hl + n_xy * ht + vz * hz,
        ctr - dir * hl + n_xy * ht + vz * hz,
    ];
    let faces: [([usize; 4], Vec3, f32, f32); 6] = [
        ([4, 5, 6, 7], vz, len, thick_xy),
        ([1, 0, 3, 2], -vz, len, thick_xy),
        ([5, 1, 2, 6], dir, depth_z, thick_xy),
        ([0, 4, 7, 3], -dir, depth_z, thick_xy),
        ([7, 6, 2, 3], n_xy, len, depth_z),
        ([0, 1, 5, 4], -n_xy, len, depth_z),
    ];
    for (idx, nrm, wu, wv) in faces {
        let base = mesh.positions.len() as u32;
        let uvs = [
            Vec2::new(0.0, 0.0),
            Vec2::new(wu * uv_s, 0.0),
            Vec2::new(wu * uv_s, wv * uv_s),
            Vec2::new(0.0, wv * uv_s),
        ];
        for (k, &ci) in idx.iter().enumerate() {
            mesh.push_vert(corners[ci], nrm, uvs[k]);
        }
        mesh.push_tri(base, base + 1, base + 2);
        mesh.push_tri(base, base + 2, base + 3);
    }
}

/// Ground-floor arched colonnade / arcade (soportales con arcos reales) along the +Z facade.
/// Builds granite/masonry piers, capitals, segmented stone arches with keystones, vaulted soffit,
/// and a deeply recessed sheltered inner arcade wall with shopfront windows & doorway.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_arched_arcade_facade(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let n_arches = bays.clamp(2, 6) as usize;
    let span = fw / n_arches as f32;
    let pier_w = (span * 0.24).clamp(0.36, 0.68);
    let open_w = (span - pier_w).max(0.90);
    let arch_r = (open_w * 0.5).min(fh * 0.36);
    let spring_y = cur_y + (fh - arch_r - 0.36).max(fh * 0.52);
    let arcade_d = (fd * 0.24).clamp(0.95, 1.85);
    let pier_d = 0.42f32;
    let z_outer = fd * 0.5;
    let z_pier = z_outer - pier_d * 0.5;
    let z_inner = z_outer - arcade_d;

    // Arcade floor paving & vaulted soffit ceiling
    append_box_at(t.plinth, Vec3::new(0.0, cur_y + 0.06, z_outer - arcade_d * 0.5), Vec3::new(fw, 0.12, arcade_d), uv_s);
    append_box_at(t.wall, Vec3::new(0.0, cur_y + fh - 0.14, z_outer - arcade_d * 0.5), Vec3::new(fw, 0.28, arcade_d), uv_s);

    // Upper spandrel frieze above arches
    let arch_top = spring_y + arch_r;
    let spandrel_h = (cur_y + fh - arch_top).max(0.24);
    append_box_at(t.wall, Vec3::new(0.0, cur_y + fh - spandrel_h * 0.5, z_pier), Vec3::new(fw, spandrel_h, pier_d), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + fh - 0.08, z_outer + 0.05), Vec3::new(fw + 0.18, 0.16, 0.14), uv_s);

    // Stone piers with plinth bases and impost capitals
    for i in 0..=n_arches {
        let px = -fw * 0.5 + i as f32 * span;
        let pw = if i == 0 || i == n_arches { pier_w * 0.78 } else { pier_w };
        let adj_x = if i == 0 { px + pw * 0.5 } else if i == n_arches { px - pw * 0.5 } else { px };
        let pier_h = spring_y - cur_y;
        append_box_at(t.plinth, Vec3::new(adj_x, cur_y + 0.24, z_pier), Vec3::new(pw + 0.08, 0.48, pier_d + 0.08), uv_s);
        append_box_at(t.plinth, Vec3::new(adj_x, cur_y + pier_h * 0.5, z_pier), Vec3::new(pw, pier_h, pier_d), uv_s);
        append_box_at(t.trim, Vec3::new(adj_x, spring_y + 0.05, z_pier), Vec3::new(pw + 0.12, 0.14, pier_d + 0.10), uv_s);
        // Spandrel vertical filler between neighboring arches
        append_box_at(t.wall, Vec3::new(adj_x, spring_y + arch_r * 0.5, z_pier), Vec3::new(pw, arch_r, pier_d), uv_s);
    }

    // Real segmented semicircular arches + voussoir arch rings + keystones + recessed inner bays
    let arch_segs = 10usize;
    let ring_thick = (arch_r * 0.20).clamp(0.14, 0.26);
    for i in 0..n_arches {
        let cx = -fw * 0.5 + (i as f32 + 0.5) * span;
        for si in 0..arch_segs {
            let a0 = PI * (si as f32 / arch_segs as f32);
            let a1 = PI * ((si + 1) as f32 / arch_segs as f32);
            let p0 = Vec3::new(cx + (arch_r + ring_thick * 0.45) * a0.cos(), spring_y + (arch_r + ring_thick * 0.45) * a0.sin(), z_pier);
            let p1 = Vec3::new(cx + (arch_r + ring_thick * 0.45) * a1.cos(), spring_y + (arch_r + ring_thick * 0.45) * a1.sin(), z_pier);
            append_oriented_box(t.plinth, p0, p1, ring_thick, pier_d + 0.05, uv_s);
            // Spandrel corner infill above extrados so no triangular gaps exist
            let mid_a = 0.5 * (a0 + a1);
            let ex_x = cx + (arch_r + ring_thick * 0.7) * mid_a.cos();
            let ex_y = spring_y + (arch_r + ring_thick * 0.7) * mid_a.sin();
            let fill_h = (arch_top - ex_y).max(0.0);
            if fill_h > 0.04 {
                let seg_w = ((a1 - a0).abs() * (arch_r + ring_thick)).max(0.14);
                append_box_at(t.wall, Vec3::new(ex_x, ex_y + fill_h * 0.5, z_pier), Vec3::new(seg_w, fill_h + 0.06, pier_d * 0.94), uv_s);
            }
        }
        // Carved keystone at crown of arch
        append_box_at(t.trim, Vec3::new(cx, spring_y + arch_r + ring_thick * 0.52, z_outer + 0.04), Vec3::new(0.20, ring_thick * 1.25, 0.12), uv_s);

        // Sheltered recessed inner wall: center bay = arched timber door, flanking bays = shopfront windows
        let is_door_bay = i == n_arches / 2;
        if is_door_bay {
            let dw = (open_w * 0.58).clamp(1.0, 1.5);
            let dh = (fh * 0.74).clamp(1.9, 2.4);
            append_box_at(t.trim, Vec3::new(cx, cur_y + dh * 0.5, z_inner + 0.06), Vec3::new(dw + 0.16, dh + 0.12, 0.14), uv_s);
            append_box_at(t.accent, Vec3::new(cx, cur_y + dh * 0.5, z_inner + 0.04), Vec3::new(dw, dh, 0.08), uv_s);
            append_box_at(t.win, Vec3::new(cx, cur_y + dh * 0.68, z_inner + 0.09), Vec3::new(dw * 0.56, dh * 0.34, 0.03), uv_s);
        } else {
            let ww = (open_w * 0.76).clamp(1.0, 2.2);
            let wh = (fh * 0.58).clamp(1.2, 2.0);
            let wy = cur_y + 0.58 + wh * 0.5;
            append_box_at(t.trim, Vec3::new(cx, wy, z_inner + 0.06), Vec3::new(ww + 0.16, wh + 0.16, 0.14), uv_s);
            append_box_at(t.win, Vec3::new(cx, wy, z_inner + 0.04), Vec3::new(ww, wh, 0.05), uv_s);
            append_box_at(t.trim, Vec3::new(cx, wy, z_inner + 0.08), Vec3::new(0.06, wh, 0.06), uv_s);
        }
    }
    // Recessed solid back-of-arcade wall closing the sheltered gallery
    append_box_at(t.wall, Vec3::new(0.0, cur_y + fh * 0.5, z_inner - 0.12), Vec3::new(fw, fh, 0.24), uv_s);
}

/// Projecting glazed bay gallery (galería acristalada) on upper stories (+Z facade).
/// Features cantilevered corbeled floor deck, white/painted wood mullion grid, recessed glass panes,
/// solid lower paneled wainscot apron, and projecting molded cornice hood.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_glazed_gallery(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let gal_w = (fw * 0.88).max(2.4);
    let gal_d = (fd * 0.13).clamp(0.58, 0.92);
    let z0 = fd * 0.5;
    let z_front = z0 + gal_d;
    let apron_h = (fh * 0.28).clamp(0.68, 0.96);
    let glass_h = (fh - apron_h - 0.24).max(1.1);
    let glass_y = cur_y + apron_h + glass_h * 0.5;

    // Cantilevered deck slab + supporting stone brackets underneath
    append_box_at(t.plinth, Vec3::new(0.0, cur_y + 0.08, z0 + gal_d * 0.5), Vec3::new(gal_w + 0.16, 0.16, gal_d + 0.06), uv_s);
    let n_br = (bays as usize + 1).clamp(3, 7);
    for i in 0..n_br {
        let bx = -gal_w * 0.48 + (i as f32 / (n_br - 1) as f32) * gal_w * 0.96;
        append_box_at(t.plinth, Vec3::new(bx, cur_y - 0.12, z0 + gal_d * 0.42), Vec3::new(0.14, 0.24, gal_d * 0.78), uv_s);
    }

    // Solid painted wood wainscot apron (front + side returns)
    append_box_at(t.trim, Vec3::new(0.0, cur_y + 0.16 + apron_h * 0.5, z_front - 0.05), Vec3::new(gal_w, apron_h, 0.10), uv_s);
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.trim, Vec3::new(sx * (gal_w * 0.5 - 0.05), cur_y + 0.16 + apron_h * 0.5, z0 + gal_d * 0.5), Vec3::new(0.10, apron_h, gal_d), uv_s);
        // Side return glazing + corner pilasters
        append_box_at(t.win, Vec3::new(sx * (gal_w * 0.5 - 0.05), glass_y, z0 + gal_d * 0.5), Vec3::new(0.04, glass_h, gal_d - 0.12), uv_s);
        append_box_at(t.trim, Vec3::new(sx * (gal_w * 0.5 - 0.05), cur_y + fh * 0.5, z_front - 0.05), Vec3::new(0.13, fh, 0.13), uv_s);
    }

    // Continuous recessed reflective glass sheet behind crisp mullion grid
    append_box_at(t.win, Vec3::new(0.0, glass_y, z_front - 0.07), Vec3::new(gal_w - 0.12, glass_h, 0.04), uv_s);

    // Crisp vertical mullions + horizontal glazing transoms (authentic coastal gallery rhythm)
    let n_panes = (bays as usize * 2).clamp(6, 14);
    for i in 1..n_panes {
        let mx = -gal_w * 0.5 + (i as f32 / n_panes as f32) * gal_w;
        let is_major = i % 2 == 0;
        let mw = if is_major { 0.095 } else { 0.05 };
        append_box_at(t.trim, Vec3::new(mx, glass_y, z_front - 0.03), Vec3::new(mw, glass_h + 0.04, 0.09), uv_s);
    }
    // Horizontal sill rail, mid glazing bar & upper transom rail
    append_box_at(t.trim, Vec3::new(0.0, cur_y + apron_h + 0.12, z_front - 0.01), Vec3::new(gal_w + 0.10, 0.08, 0.12), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, glass_y + glass_h * 0.24, z_front - 0.03), Vec3::new(gal_w, 0.06, 0.08), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, glass_y - glass_h * 0.12, z_front - 0.03), Vec3::new(gal_w, 0.045, 0.07), uv_s);

    // Projecting molded cornice roof hood capping the gallery
    append_box_at(t.trim, Vec3::new(0.0, cur_y + fh - 0.10, z0 + gal_d * 0.5 + 0.06), Vec3::new(gal_w + 0.26, 0.16, gal_d + 0.20), uv_s);
}

/// Wrought-iron balcony (balcón de forja) on upper floors (+Z facade).
/// Features stone balcony slab on carved brackets, slim dark forged-iron balusters,
/// ornamental ring/diamond ironwork band, handrail, and side return railings.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_wrought_iron_balcony(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let n_bal = bays.clamp(2, 5) as usize;
    let span = fw / n_bal as f32;
    let bal_w = (span * 0.72).clamp(1.25, 2.20);
    let bal_d = (fd * 0.12).clamp(0.55, 0.85);
    let rail_h = (fh * 0.34).clamp(0.92, 1.08);
    let z0 = fd * 0.5;
    let z_front = z0 + bal_d;

    for bi in 0..n_bal {
        let cx = -fw * 0.5 + (bi as f32 + 0.5) * span;
        // Stone deck + twin carved corbels
        append_box_at(t.plinth, Vec3::new(cx, cur_y + 0.08, z0 + bal_d * 0.5), Vec3::new(bal_w + 0.12, 0.16, bal_d + 0.04), uv_s);
        for &sx in &[-0.36f32, 0.36f32] {
            append_box_at(t.plinth, Vec3::new(cx + sx * bal_w, cur_y - 0.12, z0 + bal_d * 0.40), Vec3::new(0.14, 0.24, bal_d * 0.72), uv_s);
        }
        // Forged iron top handrail, middle decorative frieze rail & bottom rail (accent = dark forged iron)
        append_box_at(t.accent, Vec3::new(cx, cur_y + rail_h, z_front - 0.03), Vec3::new(bal_w, 0.055, 0.055), uv_s);
        append_box_at(t.accent, Vec3::new(cx, cur_y + rail_h - 0.18, z_front - 0.03), Vec3::new(bal_w, 0.035, 0.035), uv_s);
        append_box_at(t.accent, Vec3::new(cx, cur_y + 0.22, z_front - 0.03), Vec3::new(bal_w, 0.04, 0.04), uv_s);
        // Side return rails + corner iron newel posts
        for &sx in &[-1.0f32, 1.0f32] {
            let ex = cx + sx * (bal_w * 0.5 - 0.03);
            append_box_at(t.accent, Vec3::new(ex, cur_y + 0.16 + (rail_h - 0.12) * 0.5, z_front - 0.03), Vec3::new(0.05, rail_h - 0.12, 0.05), uv_s);
            append_box_at(t.accent, Vec3::new(ex, cur_y + rail_h, z0 + bal_d * 0.5), Vec3::new(0.045, 0.05, bal_d), uv_s);
            append_box_at(t.accent, Vec3::new(ex, cur_y + 0.22, z0 + bal_d * 0.5), Vec3::new(0.035, 0.04, bal_d), uv_s);
            for si in 1..3 {
                let sz = z0 + (si as f32 / 3.0) * bal_d;
                append_box_at(t.accent, Vec3::new(ex, cur_y + 0.22 + (rail_h - 0.22) * 0.5, sz), Vec3::new(0.028, rail_h - 0.22, 0.028), uv_s);
            }
        }
        // Slim vertical wrought-iron pickets + central ornamental iron scroll/crossbars
        let n_bars = ((bal_w / 0.15).round() as usize).clamp(7, 15);
        for i in 1..n_bars {
            let bx = cx - bal_w * 0.5 + (i as f32 / n_bars as f32) * bal_w;
            append_box_at(t.accent, Vec3::new(bx, cur_y + 0.22 + (rail_h - 0.22) * 0.5, z_front - 0.03), Vec3::new(0.026, rail_h - 0.22, 0.026), uv_s);
        }
        // Central forged-iron decorative X-scroll medallion in the middle of each balcony
        let mw = (bal_w * 0.26).clamp(0.28, 0.46);
        let mh = (rail_h - 0.44).max(0.30);
        let my = cur_y + 0.22 + mh * 0.5;
        append_oriented_box(
            t.accent,
            Vec3::new(cx - mw * 0.5, my - mh * 0.42, z_front - 0.02),
            Vec3::new(cx + mw * 0.5, my + mh * 0.42, z_front - 0.02),
            0.032, 0.036, uv_s,
        );
        append_oriented_box(
            t.accent,
            Vec3::new(cx - mw * 0.5, my + mh * 0.42, z_front - 0.02),
            Vec3::new(cx + mw * 0.5, my - mh * 0.42, z_front - 0.02),
            0.032, 0.036, uv_s,
        );
    }
}

/// Pitched roof dormers (buhardillas) + masonry chimney stack for European slate/tile roofs.
pub(crate) fn build_pitched_roof_dormers(
    t: &mut FacadeTargets<'_>,
    top_y: f32,
    rh: f32,
    fw: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let n_dorm = (bays / 2).clamp(1, 3) as usize;
    let dw = (fw / (n_dorm as f32 * 2.4)).clamp(0.95, 1.45);
    let dh = (rh * 0.56).clamp(0.82, 1.35);
    let dd = (fd * 0.22).clamp(0.90, 1.45);
    let z_face = fd * 0.34;
    let dy = top_y + dh * 0.48;

    for i in 0..n_dorm {
        let cx = if n_dorm == 1 {
            0.0
        } else {
            -fw * 0.28 + (i as f32 / (n_dorm - 1) as f32) * fw * 0.56
        };
        // Dormer box body + recessed window + mini gable cap
        append_box_at(t.wall, Vec3::new(cx, dy, z_face - dd * 0.45), Vec3::new(dw, dh, dd), uv_s);
        append_box_at(t.trim, Vec3::new(cx, dy, z_face + 0.03), Vec3::new(dw * 0.78, dh * 0.74, 0.08), uv_s);
        append_box_at(t.win, Vec3::new(cx, dy, z_face + 0.05), Vec3::new(dw * 0.64, dh * 0.60, 0.04), uv_s);
        append_box_at(t.roof, Vec3::new(cx, dy + dh * 0.56, z_face - dd * 0.42), Vec3::new(dw + 0.24, 0.16, dd + 0.26), uv_s);
    }
    // Stone chimney stack rising cleanly above roof ridge
    let ch_x = fw * 0.30;
    let ch_z = -fd * 0.14;
    let ch_h = rh * 0.78 + 0.65;
    append_box_at(t.plinth, Vec3::new(ch_x, top_y + ch_h * 0.5, ch_z), Vec3::new(0.68, ch_h, 0.68), uv_s);
    append_box_at(t.trim, Vec3::new(ch_x, top_y + ch_h + 0.06, ch_z), Vec3::new(0.84, 0.12, 0.84), uv_s);
}
