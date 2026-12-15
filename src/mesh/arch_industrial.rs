// Layer-1 Industrial Warehouse Facades, Loading Docks, Urban Kanban Signboards & Eave/Base Vertex AO.

use crate::math::Vec3;
use super::arch_env::append_box_at;
use super::arch_facade::FacadeTargets;
use super::Mesh;

#[inline]
pub(crate) fn seed_hash(seed: u32, salt: u32) -> u32 {
    seed.wrapping_add(salt).wrapping_mul(2654435761) ^ (seed >> 11)
}

/// Build solid corrugated-wall industrial side & rear facades (structural steel I-beam ribs,
/// high narrow clerestory transom vents near roofline, exterior utility conduit pipes — zero office window rows!).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_industrial_sides(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    recess: f32,
    bays_x: u32,
    bays_z: u32,
    seed: u32,
    uv_s: f32,
) {
    let rec = recess.clamp(0.22, 0.36);
    let cy = cur_y + fh * 0.5;
    let inner_w = (fw - rec * 2.0 - 0.10).max(0.4);
    let inner_d = (fd - rec * 2.0 - 0.10).max(0.4);
    append_box_at(t.wall, Vec3::new(0.0, cy, 0.0), Vec3::new(inner_w, fh, inner_d), uv_s);

    // Rear wall (-Z): solid corrugated cladding + structural steel pilasters + high clerestory vents
    let z_outer = -fd * 0.5;
    let z_mid = z_outer + rec * 0.5;
    append_box_at(t.wall, Vec3::new(0.0, cy, z_mid), Vec3::new(fw, fh, rec), uv_s);
    let n_back = bays_x.clamp(2, 6) as usize;
    let back_span = fw / n_back as f32;
    for i in 0..=n_back {
        let px = -fw * 0.5 + i as f32 * back_span;
        append_box_at(t.trim, Vec3::new(px, cy, z_outer - 0.05), Vec3::new(0.16, fh, 0.12), uv_s);
    }
    // High transom clerestory strip near roofline on rear wall
    let vy = cur_y + fh * 0.84;
    let vh = (fh * 0.13).clamp(0.32, 0.62);
    for i in 0..n_back {
        let cx = -fw * 0.5 + (i as f32 + 0.5) * back_span;
        append_box_at(t.win, Vec3::new(cx, vy, z_outer - 0.025), Vec3::new(back_span * 0.68, vh, 0.05), uv_s);
        append_box_at(t.trim, Vec3::new(cx, vy + vh * 0.5, z_outer - 0.045), Vec3::new(back_span * 0.72, 0.06, 0.08), uv_s);
        append_box_at(t.trim, Vec3::new(cx, vy - vh * 0.5, z_outer - 0.045), Vec3::new(back_span * 0.72, 0.06, 0.08), uv_s);
    }

    // Side walls (+X / -X): solid corrugated cladding + vertical steel I-beams + high vent louver strip + exterior pipes
    let side_span = (fd - rec * 2.0).max(0.4);
    let n_side = bays_z.clamp(2, 6) as usize;
    let bay_z = side_span / n_side as f32;
    for &sign_x in &[-1.0f32, 1.0f32] {
        let x_outer = sign_x * (fw * 0.5);
        let x_mid = sign_x * (fw * 0.5 - rec * 0.5);
        append_box_at(t.wall, Vec3::new(x_mid, cy, 0.0), Vec3::new(rec, fh, side_span), uv_s);
        // Horizontal dado crash rail along industrial side wall
        append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.04, cur_y + 1.05, 0.0), Vec3::new(0.08, 0.14, side_span), uv_s);
        for i in 0..=n_side {
            let pz = -side_span * 0.5 + i as f32 * bay_z;
            // Flanged structural steel I-beam column (web + protruding outer flange plate)
            append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.06, cy, pz), Vec3::new(0.14, fh, 0.10), uv_s);
            append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.13, cy, pz), Vec3::new(0.04, fh, 0.22), uv_s);
        }
        // High industrial vent louvers (no office window rows!)
        for i in 0..n_side {
            let cz = -side_span * 0.5 + (i as f32 + 0.5) * bay_z;
            let show_vent = ((seed_hash(seed, i as u32 + if sign_x > 0.0 { 11 } else { 29 }) & 3) != 0) || i % 2 == 0;
            if show_vent {
                append_box_at(t.accent, Vec3::new(x_outer + sign_x * 0.04, vy, cz), Vec3::new(0.08, vh, bay_z * 0.62), uv_s);
                append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.075, vy + vh * 0.5, cz), Vec3::new(0.12, 0.06, bay_z * 0.66), uv_s);
                append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.075, vy - vh * 0.5, cz), Vec3::new(0.12, 0.06, bay_z * 0.66), uv_s);
            }
        }
        // Exterior vertical industrial exhaust/utility pipes anchored beside an I-beam pier (never crossing vents!)
        let pier_idx = if (seed_hash(seed, if sign_x > 0.0 { 5 } else { 19 }) & 1) == 0 {
            1usize.min(n_side.saturating_sub(1))
        } else {
            (n_side.saturating_sub(1)).max(1)
        };
        let pipe_z = (-side_span * 0.5 + pier_idx as f32 * bay_z + 0.20)
            .clamp(-side_span * 0.46, side_span * 0.44);
        let p_top = cur_y + fh - 0.24;
        let p_bot = cur_y + 0.18;
        let p_h = (p_top - p_bot).max(0.5);
        append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.18, (p_top + p_bot) * 0.5, pipe_z), Vec3::new(0.14, p_h, 0.14), uv_s);
        // Top & bottom 90-deg horizontal elbows returning cleanly into wall cladding
        append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.09, p_top - 0.06, pipe_z), Vec3::new(0.24, 0.14, 0.14), uv_s);
        append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.09, p_bot + 0.06, pipe_z), Vec3::new(0.24, 0.14, 0.14), uv_s);
        // Secondary thinner conduit running parallel beside the same pier
        let p2_top = cur_y + fh * 0.72;
        let p2_h = (p2_top - p_bot).max(0.5);
        append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.16, (p2_top + p_bot) * 0.5, pipe_z + 0.22), Vec3::new(0.08, p2_h, 0.08), uv_s);
        append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.08, p2_top - 0.04, pipe_z + 0.22), Vec3::new(0.20, 0.08, 0.08), uv_s);
        for bh in [0.24f32, 0.50, 0.72] {
            append_box_at(t.trim, Vec3::new(x_outer + sign_x * 0.09, cur_y + fh * bh, pipe_z + 0.11), Vec3::new(0.20, 0.07, 0.42), uv_s);
        }
    }
}

/// Raised concrete loading dock apron, rubber truck bumpers, canopy overhang & corner bollards (+Z warehouse front).
pub(crate) fn build_loading_dock(
    t: &mut FacadeTargets<'_>,
    plinth_h: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let z_outer = fd * 0.5;
    let dock_d = (fd * 0.16).clamp(0.95, 1.55);
    let dock_h = (plinth_h + 0.22).clamp(0.36, 0.62);
    append_box_at(
        t.plinth,
        Vec3::new(0.0, dock_h * 0.5, z_outer + dock_d * 0.5),
        Vec3::new(fw * 0.94, dock_h, dock_d),
        uv_s,
    );
    // Steel loading-bay rain canopy above rolling shutters + overhead steel tie-rod hangers & wall brackets
    let can_y = plinth_h + (fh * 0.72).clamp(2.4, 3.6);
    let can_d = (dock_d * 1.05).clamp(1.0, 1.65);
    append_box_at(t.trim, Vec3::new(0.0, can_y, z_outer + can_d * 0.5), Vec3::new(fw * 0.96, 0.12, can_d), uv_s);
    // Front rain gutter fascia lip + vertical/stepped steel hanger struts + under-canopy wall gussets
    append_box_at(t.trim, Vec3::new(0.0, can_y - 0.04, z_outer + can_d), Vec3::new(fw * 0.97, 0.18, 0.08), uv_s);
    let n_bays = (bays / 2).clamp(1, 3) as usize;
    let span = fw / n_bays as f32;
    for i in 0..=n_bays {
        let px = -fw * 0.5 + i as f32 * span;
        let bx = px.clamp(-fw * 0.45, fw * 0.45);
        // Under-canopy steel I-beam support arm + wall anchor plate
        append_box_at(t.trim, Vec3::new(bx, can_y - 0.11, z_outer + can_d * 0.48), Vec3::new(0.11, 0.12, can_d * 0.94), uv_s);
        append_box_at(t.trim, Vec3::new(bx, can_y - 0.24, z_outer + 0.20), Vec3::new(0.10, 0.22, 0.36), uv_s);
        // Stepped diagonal tension tie-rod from upper wall anchor down to outer canopy beam
        for st in 0..4usize {
            let f = (st as f32 + 0.5) / 4.0;
            let ty = can_y + 0.06 + (1.0 - f) * 0.72;
            let tz = z_outer + f * (can_d * 0.82);
            append_box_at(t.trim, Vec3::new(bx, ty, tz), Vec3::new(0.055, 0.20, can_d * 0.24), uv_s);
        }
        // Rubber dock bumpers + steel safety bollards with reflective top caps per shutter bay
        append_box_at(t.trim, Vec3::new(bx, dock_h * 0.62, z_outer + dock_d + 0.07), Vec3::new(0.24, dock_h * 0.60, 0.14), uv_s);
        append_box_at(t.accent, Vec3::new(bx, dock_h + 0.40, z_outer + dock_d - 0.14), Vec3::new(0.14, 0.80, 0.14), uv_s);
        append_box_at(t.trim, Vec3::new(bx, dock_h + 0.82, z_outer + dock_d - 0.14), Vec3::new(0.16, 0.07, 0.16), uv_s);
    }
    // Concrete access steps on right side of elevated loading dock
    let step_x = fw * 0.47 + 0.32;
    append_box_at(t.plinth, Vec3::new(step_x, dock_h * 0.50, z_outer + dock_d * 0.42), Vec3::new(0.64, dock_h, dock_d * 0.72), uv_s);
    append_box_at(t.plinth, Vec3::new(step_x + 0.44, dock_h * 0.26, z_outer + dock_d * 0.42), Vec3::new(0.32, dock_h * 0.52, dock_d * 0.72), uv_s);
}

/// Industrial gable roof exhaust vents, dark steel ridge ventilators & flashed exhaust duct stack.
pub(crate) fn build_industrial_roof_details(
    t: &mut FacadeTargets<'_>,
    eave_y: f32,
    ridge_h: f32,
    fw: f32,
    fd: f32,
    seed: u32,
    uv_s: f32,
) {
    let n_vents = ((fw / 3.4).round() as usize).clamp(2, 4);
    let ridge_y = eave_y + ridge_h;
    for i in 0..n_vents {
        let f = (i as f32 + 0.5) / n_vents as f32 - 0.5;
        let vx = f * fw * 0.72;
        // Dark steel flashing curb + louvered neck + overhanging dark weather hood
        append_box_at(t.trim, Vec3::new(vx, ridge_y + 0.10, 0.0), Vec3::new(0.76, 0.22, 0.70), uv_s);
        append_box_at(t.accent, Vec3::new(vx, ridge_y + 0.32, 0.0), Vec3::new(0.56, 0.24, 0.52), uv_s);
        append_box_at(t.trim, Vec3::new(vx, ridge_y + 0.48, 0.0), Vec3::new(0.92, 0.09, 0.86), uv_s);
    }
    let duct_x = if (seed_hash(seed, 53) & 1) == 0 { fw * 0.24 } else { -fw * 0.24 };
    let slope_y = eave_y + ridge_h * 0.52;
    // Roof slope flashing collar + tall exhaust stack + overhanging steel rain cap
    append_box_at(t.trim, Vec3::new(duct_x, slope_y + 0.08, -fd * 0.22), Vec3::new(0.78, 0.24, 0.78), uv_s);
    append_box_at(t.trim, Vec3::new(duct_x, slope_y + 0.48, -fd * 0.22), Vec3::new(0.48, 0.76, 0.48), uv_s);
    append_box_at(t.accent, Vec3::new(duct_x, slope_y + 0.88, -fd * 0.22), Vec3::new(0.54, 0.08, 0.54), uv_s);
    append_box_at(t.trim, Vec3::new(duct_x, slope_y + 0.96, -fd * 0.22), Vec3::new(0.76, 0.09, 0.76), uv_s);
}

/// Seed-varied protruding vertical Japanese `kanban` shop/building signboards mounted on side/front corners.
pub(crate) fn build_jp_kanban_signs(
    t: &mut FacadeTargets<'_>,
    plinth_h: f32,
    total_h: f32,
    fw: f32,
    fd: f32,
    seed: u32,
    uv_s: f32,
) {
    let h0 = seed_hash(seed, 41);
    let sign_side = if (h0 & 1) == 0 { 1.0f32 } else { -1.0f32 };
    // Keep vertical kanban blade cleanly in upper zone so it never collides with ground-floor storefronts/awnings
    let min_bot = plinth_h + (total_h * 0.48).max(2.9);
    let max_top = plinth_h + total_h - 0.22;
    let avail_h = (max_top - min_bot).max(1.2);
    let sign_h = avail_h.min(3.4);
    let sign_w = 0.54f32;
    let sign_y = max_top - sign_h * 0.5;
    let z_front = fd * 0.5 - 0.38;
    let x_sign = sign_side * (fw * 0.5 + sign_w * 0.5 + 0.22);
    // Mounting steel brackets + crisp vertical framed signboard with horizontal graphic divider bars
    for &dy in &[-sign_h * 0.34, sign_h * 0.34] {
        append_box_at(t.trim, Vec3::new(sign_side * (fw * 0.5 + 0.14), sign_y + dy, z_front), Vec3::new(0.32, 0.08, 0.08), uv_s);
    }
    append_box_at(t.trim, Vec3::new(x_sign, sign_y, z_front), Vec3::new(sign_w + 0.08, sign_h + 0.08, 0.14), uv_s);
    append_box_at(t.accent, Vec3::new(x_sign, sign_y, z_front), Vec3::new(sign_w, sign_h, 0.18), uv_s);
    for &band in &[-0.30f32, 0.0, 0.30] {
        append_box_at(t.trim, Vec3::new(x_sign, sign_y + sign_h * band, z_front), Vec3::new(sign_w * 0.88, 0.06, 0.21), uv_s);
    }

    // Optional second smaller opposite-corner sign on higher seeds
    if (h0 & 6) == 2 && total_h >= 4.2 {
        let s2 = -sign_side;
        let h2 = (sign_h * 0.62).clamp(1.1, 2.2);
        let y2 = plinth_h + total_h * 0.55;
        let x2 = s2 * (fw * 0.5 + 0.42);
        append_box_at(t.trim, Vec3::new(s2 * (fw * 0.5 + 0.10), y2, z_front), Vec3::new(0.24, 0.07, 0.07), uv_s);
        append_box_at(t.accent, Vec3::new(x2, y2, z_front), Vec3::new(0.46, h2, 0.15), uv_s);
    }
}

/// Apply grounded contact & under-eave AO darkening to wall vertex colors so large world-tiled
/// buildings (`uv_world_scale=10`) retain rich architectural shadow depth at plinth base & roofline.
pub(crate) fn apply_building_ao_vcols(mesh: &mut Mesh, base_y: f32, top_y: f32) {
    if mesh.positions.is_empty() {
        return;
    }
    let span_y = (top_y - base_y).max(0.5);
    let bot_band = (span_y * 0.14).clamp(0.35, 0.85);
    let top_band = (span_y * 0.10).clamp(0.28, 0.65);
    mesh.colors.clear();
    mesh.colors.reserve(mesh.positions.len());
    for p in &mesh.positions {
        let dy_bot = (p[1] - base_y).max(0.0);
        let bot_ao = 0.78 + 0.22 * (dy_bot / bot_band).clamp(0.0, 1.0);
        // Subtle under-eave contact shadow right below top_y; keep gable pediments above top_y un-darkened
        let top_ao = if p[1] <= top_y + 0.05 {
            let dy_top = (top_y - p[1]).max(0.0);
            0.84 + 0.16 * (dy_top / top_band).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let ao = bot_ao.min(top_ao);
        mesh.colors.push([ao, ao, ao, 1.0]);
    }
}
