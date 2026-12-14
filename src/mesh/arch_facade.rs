// Layer-1 Universal Architectural Facade, Storefront, Balcony, Shutter & Rooftop Detail Builders.
// Composes real 3D recessed openings, mullions, sills, storefront doors, awnings, ribbed shutters,
// projecting balconies with railings, rooftop parapets/HVAC units, and exterior AC/conduit details.

use crate::math::Vec3;
use super::arch_env::append_box_at;
use super::Mesh;

pub(crate) struct FacadeTargets<'a> {
    pub plinth: &'a mut Mesh,
    pub wall: &'a mut Mesh,
    pub trim: &'a mut Mesh,
    pub win: &'a mut Mesh,
    pub roof: &'a mut Mesh,
    pub accent: &'a mut Mesh,
}

/// Build a 4-sided story wall with TRUE 3D recessed window bays (outer piers + spandrels + lintels),
/// recessed glass panes, frames, projecting sills, mullions, and optional exterior shutter boxes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_recessed_story(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    recess: f32,
    bays_x: u32,
    bays_z: u32,
    win_bot_frac: f32,
    win_top_frac: f32,
    skip_front: bool,
    front_full_balcony_doors: bool,
    shutters: bool,
    uv_s: f32,
) {
    let rec = recess.clamp(0.08, (fw.min(fd) * 0.14).min(0.32));
    let cy = cur_y + fh * 0.5;
    let inner_w = (fw - rec * 2.0).max(0.4);
    let inner_d = (fd - rec * 2.0).max(0.4);
    // Solid inner structural core behind recessed openings
    append_box_at(t.wall, Vec3::new(0.0, cy, 0.0), Vec3::new(inner_w, fh, inner_d), uv_s);

    // Helper closure for one facade side along X (front +Z or back -Z)
    let mut build_x_face = |sign_z: f32, is_balcony_doors: bool, bays: u32| {
        let z_mid = sign_z * (fd * 0.5 - rec * 0.5);
        let z_outer = sign_z * (fd * 0.5);
        let z_glass = sign_z * (fd * 0.5 - rec * 0.72);
        let w_bot_f = if is_balcony_doors { 0.04 } else { win_bot_frac };
        let w_top_f = if is_balcony_doors { 0.84 } else { win_top_frac };
        let y_bot = cur_y + fh * w_bot_f;
        let y_top = cur_y + fh * w_top_f;
        let bot_h = (y_bot - cur_y).max(0.06);
        let top_h = (cur_y + fh - y_top).max(0.08);
        let win_h = (y_top - y_bot).max(0.25);

        // Lower spandrel + upper lintel bands
        append_box_at(t.wall, Vec3::new(0.0, cur_y + bot_h * 0.5, z_mid), Vec3::new(fw, bot_h, rec), uv_s);
        append_box_at(t.wall, Vec3::new(0.0, y_top + top_h * 0.5, z_mid), Vec3::new(fw, top_h, rec), uv_s);

        let n = bays.clamp(1, 10) as usize;
        let bay_span = fw / n as f32;
        let pier_w = (bay_span * 0.24).clamp(0.18, 0.72);
        let win_w = (bay_span - pier_w).max(0.32);

        // Vertical wall piers between & flanking window bays
        for i in 0..=n {
            let px = -fw * 0.5 + i as f32 * bay_span;
            let pw = if i == 0 || i == n { pier_w * 0.75 } else { pier_w };
            let adj_x = if i == 0 { px + pw * 0.5 } else if i == n { px - pw * 0.5 } else { px };
            append_box_at(t.wall, Vec3::new(adj_x, y_bot + win_h * 0.5, z_mid), Vec3::new(pw, win_h, rec), uv_s);
        }

        // Window glass, 4-sided frame, projecting sill, lintel drip, mullions & optional shutter box
        let frame_t = (win_w.min(win_h) * 0.055).clamp(0.04, 0.09);
        for i in 0..n {
            let cx = -fw * 0.5 + (i as f32 + 0.5) * bay_span;
            let wy = y_bot + win_h * 0.5;
            append_box_at(t.win, Vec3::new(cx, wy, z_glass), Vec3::new(win_w - frame_t, win_h - frame_t, 0.05), uv_s);
            // Perimeter window frame jambs
            append_box_at(t.trim, Vec3::new(cx, y_top - frame_t * 0.5, z_mid), Vec3::new(win_w, frame_t, rec * 0.92), uv_s);
            append_box_at(t.trim, Vec3::new(cx, y_bot + frame_t * 0.5, z_mid), Vec3::new(win_w, frame_t, rec * 0.92), uv_s);
            append_box_at(t.trim, Vec3::new(cx - win_w * 0.5 + frame_t * 0.5, wy, z_mid), Vec3::new(frame_t, win_h, rec * 0.92), uv_s);
            append_box_at(t.trim, Vec3::new(cx + win_w * 0.5 - frame_t * 0.5, wy, z_mid), Vec3::new(frame_t, win_h, rec * 0.92), uv_s);
            // Center vertical mullion + horizontal transom bar
            append_box_at(t.trim, Vec3::new(cx, wy, z_glass + sign_z * 0.03), Vec3::new(frame_t * 0.72, win_h - frame_t, 0.06), uv_s);
            if !is_balcony_doors && win_h > 0.85 {
                append_box_at(t.trim, Vec3::new(cx, y_bot + win_h * 0.62, z_glass + sign_z * 0.03), Vec3::new(win_w - frame_t, frame_t * 0.65, 0.06), uv_s);
            }
            // Projecting windowsill ledge
            if !is_balcony_doors {
                append_box_at(
                    t.trim,
                    Vec3::new(cx, y_bot - 0.02, z_outer + sign_z * 0.045),
                    Vec3::new(win_w + 0.14, 0.075, rec * 0.6 + 0.12),
                    uv_s,
                );
            }
            // Optional exterior roller shutter box (amado/shutter cassette) above lintel
            if shutters {
                append_box_at(
                    t.accent,
                    Vec3::new(cx, y_top + 0.08, z_outer + sign_z * 0.05),
                    Vec3::new(win_w + 0.10, 0.16, 0.14),
                    uv_s,
                );
            }
        }
    };

    if !skip_front {
        build_x_face(1.0, front_full_balcony_doors, bays_x);
    }
    build_x_face(-1.0, false, bays_x);

    // Side walls (+X and -X) with recessed window bays
    for &sign_x in &[-1.0f32, 1.0f32] {
        let x_mid = sign_x * (fw * 0.5 - rec * 0.5);
        let x_outer = sign_x * (fw * 0.5);
        let x_glass = sign_x * (fw * 0.5 - rec * 0.72);
        let y_bot = cur_y + fh * win_bot_frac;
        let y_top = cur_y + fh * win_top_frac;
        let bot_h = (y_bot - cur_y).max(0.06);
        let top_h = (cur_y + fh - y_top).max(0.08);
        let win_h = (y_top - y_bot).max(0.25);

        append_box_at(t.wall, Vec3::new(x_mid, cur_y + bot_h * 0.5, 0.0), Vec3::new(rec, bot_h, inner_d), uv_s);
        append_box_at(t.wall, Vec3::new(x_mid, y_top + top_h * 0.5, 0.0), Vec3::new(rec, top_h, inner_d), uv_s);

        let n = bays_z.clamp(1, 8) as usize;
        let bay_span = inner_d / n as f32;
        let pier_w = (bay_span * 0.28).clamp(0.18, 0.75);
        let win_w = (bay_span - pier_w).max(0.28);

        for i in 0..=n {
            let pz = -inner_d * 0.5 + i as f32 * bay_span;
            let pw = if i == 0 || i == n { pier_w * 0.75 } else { pier_w };
            let adj_z = if i == 0 { pz + pw * 0.5 } else if i == n { pz - pw * 0.5 } else { pz };
            append_box_at(t.wall, Vec3::new(x_mid, y_bot + win_h * 0.5, adj_z), Vec3::new(rec, win_h, pw), uv_s);
        }

        let frame_t = (win_w.min(win_h) * 0.055).clamp(0.04, 0.09);
        for i in 0..n {
            let cz = -inner_d * 0.5 + (i as f32 + 0.5) * bay_span;
            let wy = y_bot + win_h * 0.5;
            append_box_at(t.win, Vec3::new(x_glass, wy, cz), Vec3::new(0.05, win_h - frame_t, win_w - frame_t), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, y_top - frame_t * 0.5, cz), Vec3::new(rec * 0.92, frame_t, win_w), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, y_bot + frame_t * 0.5, cz), Vec3::new(rec * 0.92, frame_t, win_w), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, wy, cz - win_w * 0.5 + frame_t * 0.5), Vec3::new(rec * 0.92, win_h, frame_t), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, wy, cz + win_w * 0.5 - frame_t * 0.5), Vec3::new(rec * 0.92, win_h, frame_t), uv_s);
            append_box_at(t.trim, Vec3::new(x_glass + sign_x * 0.03, wy, cz), Vec3::new(0.06, win_h - frame_t, frame_t * 0.72), uv_s);
            append_box_at(
                t.trim,
                Vec3::new(x_outer + sign_x * 0.045, y_bot - 0.02, cz),
                Vec3::new(rec * 0.6 + 0.12, 0.075, win_w + 0.12),
                uv_s,
            );
        }
    }
}

/// Commercial ground-floor storefront (+Z facade): deep recessed shop windows, double sliding
/// glass entrance doors, fascia signboard box, kickplate, and optional sloped striped awning.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_storefront_facade(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    recess: f32,
    awning: bool,
    uv_s: f32,
) {
    let rec = recess.clamp(0.14, 0.34);
    let z_outer = fd * 0.5;
    let z_mid = z_outer - rec * 0.5;
    let z_glass = z_outer - rec * 0.78;

    let fascia_h = (fh * 0.24).clamp(0.45, 0.95);
    let open_h = (fh - fascia_h).max(1.6);
    let kick_h = (open_h * 0.14).clamp(0.24, 0.48);
    let side_pier = (fw * 0.075).clamp(0.24, 0.60);
    let door_w = (fw * 0.28).clamp(1.35, 2.5);
    let door_h = (open_h * 0.90).clamp(1.8, 2.55);

    // Side piers + upper fascia wall behind signboard
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.wall, Vec3::new(sx * (fw * 0.5 - side_pier * 0.5), cur_y + open_h * 0.5, z_mid), Vec3::new(side_pier, open_h, rec), uv_s);
    }
    append_box_at(t.wall, Vec3::new(0.0, cur_y + open_h + fascia_h * 0.5, z_mid), Vec3::new(fw, fascia_h, rec), uv_s);

    // Illuminated commercial fascia signboard band (proud of wall face with trim frame)
    append_box_at(
        t.accent,
        Vec3::new(0.0, cur_y + open_h + fascia_h * 0.52, z_outer + 0.08),
        Vec3::new(fw + 0.08, fascia_h * 0.76, 0.16),
        uv_s,
    );
    append_box_at(
        t.trim,
        Vec3::new(0.0, cur_y + open_h + fascia_h * 0.94, z_outer + 0.11),
        Vec3::new(fw + 0.14, 0.08, 0.22),
        uv_s,
    );
    append_box_at(
        t.trim,
        Vec3::new(0.0, cur_y + open_h + 0.04, z_outer + 0.11),
        Vec3::new(fw + 0.14, 0.08, 0.22),
        uv_s,
    );

    // Recessed wide display glass across storefront + lower kickplate wall beside entrance doors
    let inner_span = (fw - side_pier * 2.0).max(door_w + 0.4);
    let side_win_w = ((inner_span - door_w) * 0.5).max(0.2);
    for &sx in &[-1.0f32, 1.0f32] {
        let wx = sx * (door_w * 0.5 + side_win_w * 0.5);
        append_box_at(t.wall, Vec3::new(wx, cur_y + kick_h * 0.5, z_mid), Vec3::new(side_win_w, kick_h, rec * 0.85), uv_s);
        let gh = (open_h - kick_h).max(0.8);
        append_box_at(t.win, Vec3::new(wx, cur_y + kick_h + gh * 0.5, z_glass), Vec3::new(side_win_w - 0.08, gh - 0.08, 0.05), uv_s);
        append_box_at(t.trim, Vec3::new(wx, cur_y + kick_h + 0.04, z_mid), Vec3::new(side_win_w, 0.07, rec * 0.9), uv_s);
        if side_win_w > 1.4 {
            append_box_at(t.trim, Vec3::new(wx, cur_y + kick_h + gh * 0.5, z_glass + 0.04), Vec3::new(0.06, gh, 0.08), uv_s);
        }
    }

    // Central double sliding automatic glass doors + aluminum stiles + handles + transom
    let z_door = z_glass - 0.05;
    append_box_at(t.win, Vec3::new(0.0, cur_y + door_h * 0.5, z_door), Vec3::new(door_w - 0.12, door_h - 0.08, 0.05), uv_s);
    // Door jambs, center meeting stile, horizontal push-bar, handles
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.trim, Vec3::new(sx * door_w * 0.5, cur_y + open_h * 0.5, z_mid), Vec3::new(0.09, open_h, rec), uv_s);
        append_box_at(t.trim, Vec3::new(sx * 0.12, cur_y + door_h * 0.46, z_door + 0.06), Vec3::new(0.035, 0.42, 0.05), uv_s);
    }
    append_box_at(t.trim, Vec3::new(0.0, cur_y + door_h * 0.5, z_door + 0.03), Vec3::new(0.07, door_h, 0.07), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + door_h, z_mid), Vec3::new(door_w, 0.09, rec), uv_s);
    if open_h > door_h + 0.18 {
        let tr_h = open_h - door_h - 0.08;
        append_box_at(t.win, Vec3::new(0.0, cur_y + door_h + 0.04 + tr_h * 0.5, z_glass), Vec3::new(door_w - 0.1, tr_h, 0.05), uv_s);
    }

    // Sloped projecting storefront awning canopy with front valance & side brackets
    if awning {
        let awn_w = (fw - 0.24).max(1.8);
        let awn_d = (fd * 0.20).clamp(0.75, 1.35);
        let awn_y = cur_y + open_h - 0.02;
        let steps = 4usize;
        let step_d = awn_d / steps as f32;
        for si in 0..steps {
            let f = (si as f32 + 0.5) / steps as f32;
            let sy = awn_y - f * 0.28;
            let sz = z_outer + (si as f32 + 0.5) * step_d;
            append_box_at(t.accent, Vec3::new(0.0, sy, sz), Vec3::new(awn_w, 0.08, step_d + 0.04), uv_s);
        }
        // Front vertical scalloped valance flap + side support struts
        append_box_at(t.accent, Vec3::new(0.0, awn_y - 0.36, z_outer + awn_d), Vec3::new(awn_w, 0.18, 0.06), uv_s);
        for &sx in &[-1.0f32, 1.0f32] {
            append_box_at(t.trim, Vec3::new(sx * (awn_w * 0.48), awn_y - 0.22, z_outer + awn_d * 0.5), Vec3::new(0.06, 0.06, awn_d), uv_s);
        }
    }
}

/// Ground-floor industrial corrugated rolling shutter bays (+Z facade, e.g. jp_warehouse).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_shutter_ground_facade(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    recess: f32,
    bays: u32,
    uv_s: f32,
) {
    let rec = recess.clamp(0.16, 0.36);
    let z_outer = fd * 0.5;
    let z_mid = z_outer - rec * 0.5;
    let z_shut = z_outer - rec * 0.72;
    let door_h = (fh * 0.68).clamp(2.2, 3.6);
    let upper_h = (fh - door_h).max(0.45);
    let n_bays = (bays / 2).clamp(1, 3) as usize;
    let span = fw / n_bays as f32;
    let pier_w = (span * 0.22).clamp(0.32, 0.90);
    let bay_w = (span - pier_w).max(1.5);

    // Upper clerestory wall band + high transom windows
    append_box_at(t.wall, Vec3::new(0.0, cur_y + door_h + upper_h * 0.5, z_mid), Vec3::new(fw, upper_h, rec), uv_s);
    if upper_h >= 0.75 {
        let th = (upper_h * 0.42).clamp(0.32, 0.70);
        let ty = cur_y + door_h + upper_h * 0.56;
        for i in 0..n_bays {
            let cx = -fw * 0.5 + (i as f32 + 0.5) * span;
            append_box_at(t.win, Vec3::new(cx, ty, z_outer + 0.01), Vec3::new(bay_w * 0.85, th, 0.06), uv_s);
            append_box_at(t.trim, Vec3::new(cx, ty + th * 0.5, z_outer + 0.03), Vec3::new(bay_w * 0.88, 0.06, 0.08), uv_s);
            append_box_at(t.trim, Vec3::new(cx, ty - th * 0.5, z_outer + 0.03), Vec3::new(bay_w * 0.88, 0.06, 0.08), uv_s);
        }
    }

    // Steel I-beam pilasters & masonry piers between shutter bays
    for i in 0..=n_bays {
        let px = -fw * 0.5 + i as f32 * span;
        let pw = if i == 0 || i == n_bays { pier_w * 0.75 } else { pier_w };
        let adj_x = if i == 0 { px + pw * 0.5 } else if i == n_bays { px - pw * 0.5 } else { px };
        append_box_at(t.wall, Vec3::new(adj_x, cur_y + door_h * 0.5, z_mid), Vec3::new(pw, door_h, rec), uv_s);
        append_box_at(t.trim, Vec3::new(adj_x, cur_y + fh * 0.5, z_outer + 0.05), Vec3::new(0.16, fh, 0.12), uv_s);
    }

    // Corrugated ribbed rolling shutters + top housing + guide tracks
    let slats = 9usize;
    let slat_h = door_h / slats as f32;
    for i in 0..n_bays {
        let cx = -fw * 0.5 + (i as f32 + 0.5) * span;
        // Backing shutter plate
        append_box_at(t.accent, Vec3::new(cx, cur_y + door_h * 0.5, z_shut), Vec3::new(bay_w - 0.08, door_h, 0.07), uv_s);
        // Horizontal corrugated ribs
        for si in 0..slats {
            let sy = cur_y + (si as f32 + 0.5) * slat_h;
            append_box_at(t.accent, Vec3::new(cx, sy, z_shut + 0.055), Vec3::new(bay_w - 0.12, slat_h * 0.52, 0.05), uv_s);
        }
        // Shutter roller hood box + side steel guide channels + bottom handle bar
        append_box_at(t.trim, Vec3::new(cx, cur_y + door_h + 0.12, z_outer + 0.10), Vec3::new(bay_w + 0.14, 0.28, 0.26), uv_s);
        append_box_at(t.trim, Vec3::new(cx - bay_w * 0.5 + 0.04, cur_y + door_h * 0.5, z_mid), Vec3::new(0.08, door_h, rec * 0.9), uv_s);
        append_box_at(t.trim, Vec3::new(cx + bay_w * 0.5 - 0.04, cur_y + door_h * 0.5, z_mid), Vec3::new(0.08, door_h, rec * 0.9), uv_s);
        append_box_at(t.trim, Vec3::new(cx, cur_y + 0.10, z_shut + 0.09), Vec3::new(bay_w * 0.35, 0.06, 0.07), uv_s);
    }
}

/// Recessed residential/lobby entrance door with frame, threshold step, canopy hood & handle on +Z facade.
pub(crate) fn build_entrance_door(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    uv_s: f32,
) {
    let dw = (fw * 0.20).clamp(0.95, 1.45);
    let dh = (fh * 0.78).clamp(1.90, 2.35);
    let z_outer = fd * 0.5;
    // Frame surround + door panel + glass lite + handle
    append_box_at(t.trim, Vec3::new(0.0, cur_y + dh * 0.5, z_outer + 0.04), Vec3::new(dw + 0.16, dh + 0.08, 0.12), uv_s);
    append_box_at(t.accent, Vec3::new(0.0, cur_y + dh * 0.5, z_outer + 0.06), Vec3::new(dw - 0.04, dh - 0.04, 0.09), uv_s);
    append_box_at(t.win, Vec3::new(0.0, cur_y + dh * 0.68, z_outer + 0.10), Vec3::new(dw * 0.42, dh * 0.32, 0.04), uv_s);
    append_box_at(t.trim, Vec3::new(dw * 0.34, cur_y + dh * 0.46, z_outer + 0.13), Vec3::new(0.04, 0.24, 0.06), uv_s);
    // Entrance overhang canopy + threshold step
    append_box_at(t.trim, Vec3::new(0.0, cur_y + dh + 0.14, z_outer + 0.42), Vec3::new(dw + 0.65, 0.10, 0.85), uv_s);
    append_box_at(t.plinth, Vec3::new(0.0, cur_y - 0.04, z_outer + 0.34), Vec3::new(dw + 0.55, 0.16, 0.68), uv_s);
}

/// Projecting upper-floor balcony (+Z facade) with floor slab, railing balusters, handrail & privacy dividers.
pub(crate) fn build_balcony(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let bal_w = (fw * 0.90).max(1.8);
    let bal_d = (fd * 0.18).clamp(0.72, 1.15);
    let rail_h = (fh * 0.36).clamp(0.88, 1.12);
    let z0 = fd * 0.5;
    let z_front = z0 + bal_d;

    // Balcony concrete floor slab
    append_box_at(t.plinth, Vec3::new(0.0, cur_y + 0.08, z0 + bal_d * 0.5), Vec3::new(bal_w, 0.16, bal_d), uv_s);
    // Top handrail + bottom rail + front corner posts
    append_box_at(t.trim, Vec3::new(0.0, cur_y + rail_h, z_front - 0.04), Vec3::new(bal_w, 0.065, 0.075), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + 0.22, z_front - 0.04), Vec3::new(bal_w, 0.05, 0.055), uv_s);
    for &sx in &[-1.0f32, 1.0f32] {
        // Side rail + end privacy partition panel
        append_box_at(t.trim, Vec3::new(sx * (bal_w * 0.5 - 0.04), cur_y + rail_h, z0 + bal_d * 0.5), Vec3::new(0.065, 0.065, bal_d), uv_s);
        append_box_at(t.accent, Vec3::new(sx * (bal_w * 0.5 - 0.04), cur_y + rail_h * 0.56, z0 + bal_d * 0.5), Vec3::new(0.07, rail_h * 0.92, bal_d - 0.08), uv_s);
    }
    // Evenly spaced vertical balusters across balcony front
    let n_bars = ((bal_w / 0.28).round() as usize).clamp(6, 26);
    for i in 0..=n_bars {
        let bx = -bal_w * 0.5 + 0.05 + (i as f32 / n_bars as f32) * (bal_w - 0.10);
        append_box_at(t.trim, Vec3::new(bx, cur_y + 0.16 + (rail_h - 0.16) * 0.5, z_front - 0.04), Vec3::new(0.036, rail_h - 0.16, 0.036), uv_s);
    }
    // Unit privacy divider screen on multi-bay apartment balconies
    if bays >= 4 {
        append_box_at(t.accent, Vec3::new(0.0, cur_y + fh * 0.44, z0 + bal_d * 0.5), Vec3::new(0.07, fh * 0.78, bal_d - 0.08), uv_s);
    }
}

/// Recessed flat roof: 4 distinct perimeter parapet walls, coping cap, optional stairwell penthouse & HVAC units.
pub(crate) fn build_flat_parapet_roof(
    t: &mut FacadeTargets<'_>,
    top_y: f32,
    fw: f32,
    fd: f32,
    par_h: f32,
    roof_detail: bool,
    uv_s: f32,
) {
    let thick = 0.24f32;
    let ph = par_h.clamp(0.32, 0.95);
    // Flat waterproof roof slab
    append_box_at(t.roof, Vec3::new(0.0, top_y + 0.06, 0.0), Vec3::new(fw - 0.04, 0.12, fd - 0.04), uv_s);
    // 4 perimeter parapet walls + coping caps
    for &sz in &[-1.0f32, 1.0f32] {
        append_box_at(t.wall, Vec3::new(0.0, top_y + ph * 0.5, sz * (fd * 0.5 - thick * 0.5)), Vec3::new(fw + 0.08, ph, thick), uv_s);
        append_box_at(t.trim, Vec3::new(0.0, top_y + ph + 0.04, sz * (fd * 0.5 - thick * 0.5)), Vec3::new(fw + 0.16, 0.08, thick + 0.08), uv_s);
    }
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.wall, Vec3::new(sx * (fw * 0.5 - thick * 0.5), top_y + ph * 0.5, 0.0), Vec3::new(thick, ph, (fd - thick * 2.0).max(0.2)), uv_s);
        append_box_at(t.trim, Vec3::new(sx * (fw * 0.5 - thick * 0.5), top_y + ph + 0.04, 0.0), Vec3::new(thick + 0.08, 0.08, fd + 0.08), uv_s);
    }
    if roof_detail && fw >= 4.0 && fd >= 3.2 {
        // Rooftop access stairwell penthouse
        let pw = (fw * 0.26).clamp(1.4, 3.0);
        let pd = (fd * 0.28).clamp(1.4, 2.8);
        let ph_box = 1.65f32;
        let px = -fw * 0.22;
        let pz = -fd * 0.18;
        append_box_at(t.wall, Vec3::new(px, top_y + 0.12 + ph_box * 0.5, pz), Vec3::new(pw, ph_box, pd), uv_s);
        append_box_at(t.roof, Vec3::new(px, top_y + 0.12 + ph_box + 0.06, pz), Vec3::new(pw + 0.16, 0.12, pd + 0.16), uv_s);
        append_box_at(t.trim, Vec3::new(px, top_y + 0.12 + ph_box * 0.46, pz + pd * 0.5 + 0.03), Vec3::new(0.75, 1.35, 0.07), uv_s);
        // 2 HVAC condenser boxes with dark fan grille inserts
        for hi in 0..2 {
            let hx = fw * 0.18 + hi as f32 * 1.15;
            if hx + 0.5 < fw * 0.45 {
                let hz = fd * 0.12;
                append_box_at(t.accent, Vec3::new(hx, top_y + 0.46, hz), Vec3::new(0.85, 0.68, 0.62), uv_s);
                append_box_at(t.trim, Vec3::new(hx, top_y + 0.48, hz + 0.32), Vec3::new(0.48, 0.44, 0.04), uv_s);
            }
        }
    }
}

/// Exterior split-AC condenser units + vertical refrigerant conduit & rain gutter downspouts.
pub(crate) fn build_exterior_utilities(
    t: &mut FacadeTargets<'_>,
    plinth_h: f32,
    total_h: f32,
    fw: f32,
    fd: f32,
    floors: u32,
    uv_s: f32,
) {
    // Vertical rain drainpipe along right-front corner
    let pipe_x = fw * 0.5 + 0.08;
    let pipe_z = fd * 0.5 - 0.18;
    append_box_at(t.trim, Vec3::new(pipe_x, plinth_h + total_h * 0.5, pipe_z), Vec3::new(0.085, total_h, 0.085), uv_s);
    // Exterior AC split-unit condenser boxes per floor on +X side wall
    let fl_h = total_h / floors.max(1) as f32;
    for fi in 0..floors.min(4) {
        let ay = plinth_h + fi as f32 * fl_h + 0.42;
        let az = -fd * 0.22;
        append_box_at(t.accent, Vec3::new(fw * 0.5 + 0.22, ay, az), Vec3::new(0.36, 0.56, 0.78), uv_s);
        append_box_at(t.trim, Vec3::new(fw * 0.5 + 0.41, ay, az + 0.08), Vec3::new(0.04, 0.38, 0.38), uv_s);
        append_box_at(t.trim, Vec3::new(fw * 0.5 + 0.06, ay + 0.42, az - 0.42), Vec3::new(0.06, 0.90, 0.06), uv_s);
    }
}
