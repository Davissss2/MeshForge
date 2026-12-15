// Layer-1 Universal Architectural Facade, Storefront, Balcony, Shutter & Rooftop Detail Builders.
// Composes real 3D recessed openings, deep shadow reveals, frames, sills, mullions, recessed doors
// (never overlapping windows), storefront glass/awning, Japanese amado shutters, corrugated warehouse
// shutters + recessed clerestory windows, projecting balconies, louvered HVAC units & gable pediments.

use crate::math::{Vec2, Vec3};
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
/// deeply recessed dark glass panes (zero z-fighting against recessed inner core), 3D frames & mullions,
/// projecting sills/lintels, symmetric Japanese amado louvered shutter boxes, and clean center door alcove.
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
    front_center_door: bool,
    shutters: bool,
    seed: u32,
    uv_s: f32,
) {
    let rec = recess.clamp(0.22, (fw.min(fd) * 0.15).min(0.36));
    let cy = cur_y + fh * 0.5;
    // Recess structural core 12cm behind outer reveal so deeply recessed glass never z-fights with wall
    let inner_w = (fw - rec * 2.0 - 0.12).max(0.4);
    let inner_d = (fd - rec * 2.0 - 0.12).max(0.4);
    append_box_at(t.wall, Vec3::new(0.0, cy, 0.0), Vec3::new(inner_w, fh, inner_d), uv_s);

    // Match exact entrance door half-width (`dw * 0.5`) so flanking walls seal watertight against door jambs (zero gap!)
    let door_clear_half = if front_center_door { (fw * 0.18).clamp(1.10, 1.54) * 0.5 } else { 0.0 };

    let mut build_x_face = |sign_z: f32, is_balcony_doors: bool, has_door: bool, bays: u32| {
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

        append_box_at(t.wall, Vec3::new(0.0, y_top + top_h * 0.5, z_mid), Vec3::new(fw, top_h, rec), uv_s);
        if has_door {
            let side_w = (fw * 0.5 - door_clear_half + 0.04).max(0.2);
            for &sx in &[-1.0f32, 1.0f32] {
                append_box_at(
                    t.wall,
                    Vec3::new(sx * (fw * 0.5 - side_w * 0.5), cur_y + bot_h * 0.5, z_mid),
                    Vec3::new(side_w, bot_h, rec),
                    uv_s,
                );
            }
        } else {
            append_box_at(t.wall, Vec3::new(0.0, cur_y + bot_h * 0.5, z_mid), Vec3::new(fw, bot_h, rec), uv_s);
        }

        let n = bays.clamp(1, 10) as usize;
        let bay_span = fw / n as f32;
        let pier_w = (bay_span * 0.26).clamp(0.22, 0.80);
        let win_w = (bay_span - pier_w).max(0.38);

        for i in 0..=n {
            let px = -fw * 0.5 + i as f32 * bay_span;
            if has_door && px.abs() < door_clear_half - 0.02 {
                continue;
            }
            let pw = if i == 0 || i == n { pier_w * 0.80 } else { pier_w };
            let adj_x = if i == 0 { px + pw * 0.5 } else if i == n { px - pw * 0.5 } else { px };
            append_box_at(t.wall, Vec3::new(adj_x, y_bot + win_h * 0.5, z_mid), Vec3::new(pw, win_h, rec), uv_s);
        }

        let frame_t = (win_w.min(win_h) * 0.065).clamp(0.055, 0.10);
        for i in 0..n {
            let cx = -fw * 0.5 + (i as f32 + 0.5) * bay_span;
            if has_door && (cx.abs() < door_clear_half + win_w * 0.35) {
                let b_lo = cx - bay_span * 0.5;
                let b_hi = cx + bay_span * 0.5;
                if b_lo < -door_clear_half + 0.02 {
                    let w_l = (-door_clear_half + 0.02 - b_lo).max(0.04);
                    append_box_at(t.wall, Vec3::new(b_lo + w_l * 0.5, y_bot + win_h * 0.5, z_mid), Vec3::new(w_l, win_h, rec), uv_s);
                }
                if b_hi > door_clear_half - 0.02 {
                    let w_r = (b_hi - (door_clear_half - 0.02)).max(0.04);
                    append_box_at(t.wall, Vec3::new((door_clear_half - 0.02) + w_r * 0.5, y_bot + win_h * 0.5, z_mid), Vec3::new(w_r, win_h, rec), uv_s);
                }
                continue;
            }
            let wy = y_bot + win_h * 0.5;
            // Deeply recessed glass pane with clean shadow cavity in front
            append_box_at(t.win, Vec3::new(cx, wy, z_glass), Vec3::new(win_w - frame_t, win_h - frame_t, 0.04), uv_s);
            // Perimeter reveal jambs lining the deep opening
            append_box_at(t.trim, Vec3::new(cx, y_top - frame_t * 0.5, z_mid), Vec3::new(win_w, frame_t, rec * 0.96), uv_s);
            append_box_at(t.trim, Vec3::new(cx, y_bot + frame_t * 0.5, z_mid), Vec3::new(win_w, frame_t, rec * 0.96), uv_s);
            append_box_at(t.trim, Vec3::new(cx - win_w * 0.5 + frame_t * 0.5, wy, z_mid), Vec3::new(frame_t, win_h, rec * 0.96), uv_s);
            append_box_at(t.trim, Vec3::new(cx + win_w * 0.5 - frame_t * 0.5, wy, z_mid), Vec3::new(frame_t, win_h, rec * 0.96), uv_s);
            // Proud 3D mullions inside reveal
            append_box_at(t.trim, Vec3::new(cx, wy, z_glass + sign_z * 0.05), Vec3::new(frame_t * 0.85, win_h - frame_t, 0.08), uv_s);
            if !is_balcony_doors && win_h > 0.80 {
                append_box_at(t.trim, Vec3::new(cx, y_bot + win_h * 0.62, z_glass + sign_z * 0.05), Vec3::new(win_w - frame_t, frame_t * 0.78, 0.08), uv_s);
            }
            if !is_balcony_doors {
                append_box_at(
                    t.trim,
                    Vec3::new(cx, y_bot - 0.025, z_outer + sign_z * 0.07),
                    Vec3::new(win_w + 0.16, 0.085, rec * 0.65 + 0.16),
                    uv_s,
                );
                append_box_at(
                    t.trim,
                    Vec3::new(cx, y_top + 0.03, z_outer + sign_z * 0.05),
                    Vec3::new(win_w + 0.14, 0.075, 0.12),
                    uv_s,
                );
            }
            // Symmetric Japanese `amado` exterior shutter cassette + slatted tobukuro side pocket (seed varies open/closed!)
            if shutters {
                let h_sh = seed.wrapping_add(i as u32 * 17).wrapping_mul(2654435761);
                let is_closed = seed > 0 && (h_sh & 7) == 0;
                append_box_at(
                    t.accent,
                    Vec3::new(cx, y_top + 0.13, z_outer + sign_z * 0.09),
                    Vec3::new(win_w + 0.22, 0.22, 0.18),
                    uv_s,
                );
                if is_closed {
                    append_box_at(t.accent, Vec3::new(cx, wy, z_glass + sign_z * 0.08), Vec3::new(win_w - frame_t * 0.6, win_h - frame_t * 0.6, 0.06), uv_s);
                } else {
                    let sb_w = (win_w * 0.24).clamp(0.24, 0.40);
                    let right_x = cx + win_w * 0.5 + sb_w * 0.42;
                    let left_x = cx - win_w * 0.5 - sb_w * 0.42;
                    let sb_x = if right_x + sb_w * 0.5 <= fw * 0.485 {
                        Some(right_x)
                    } else if left_x - sb_w * 0.5 >= -fw * 0.485 {
                        Some(left_x)
                    } else {
                        None
                    };
                    if let Some(sx_box) = sb_x {
                        append_box_at(t.accent, Vec3::new(sx_box, wy, z_outer + sign_z * 0.065), Vec3::new(sb_w, win_h + 0.06, 0.13), uv_s);
                        let n_slat = 6usize;
                        for si in 0..n_slat {
                            let sy = y_bot + (si as f32 + 0.5) * (win_h / n_slat as f32);
                            append_box_at(t.trim, Vec3::new(sx_box, sy, z_outer + sign_z * 0.135), Vec3::new(sb_w - 0.05, 0.036, 0.03), uv_s);
                        }
                    }
                }
            }
        }
    };

    if !skip_front {
        build_x_face(1.0, front_full_balcony_doors, front_center_door, bays_x);
    }
    build_x_face(-1.0, false, false, bays_x);

    // Side walls (+X and -X) with deeply recessed window bays
    for &sign_x in &[-1.0f32, 1.0f32] {
        let x_mid = sign_x * (fw * 0.5 - rec * 0.5);
        let x_outer = sign_x * (fw * 0.5);
        let x_glass = sign_x * (fw * 0.5 - rec * 0.72);
        let y_bot = cur_y + fh * win_bot_frac;
        let y_top = cur_y + fh * win_top_frac;
        let bot_h = (y_bot - cur_y).max(0.06);
        let top_h = (cur_y + fh - y_top).max(0.08);
        let win_h = (y_top - y_bot).max(0.25);

        let side_span = (fd - rec * 2.0).max(0.4);
        append_box_at(t.wall, Vec3::new(x_mid, cur_y + bot_h * 0.5, 0.0), Vec3::new(rec, bot_h, side_span), uv_s);
        append_box_at(t.wall, Vec3::new(x_mid, y_top + top_h * 0.5, 0.0), Vec3::new(rec, top_h, side_span), uv_s);

        let n = bays_z.clamp(1, 8) as usize;
        let bay_span = side_span / n as f32;
        let pier_w = (bay_span * 0.28).clamp(0.22, 0.78);
        let win_w = (bay_span - pier_w).max(0.32);

        for i in 0..=n {
            let pz = -side_span * 0.5 + i as f32 * bay_span;
            let pw = if i == 0 || i == n { pier_w * 0.80 } else { pier_w };
            let adj_z = if i == 0 { pz + pw * 0.5 } else if i == n { pz - pw * 0.5 } else { pz };
            append_box_at(t.wall, Vec3::new(x_mid, y_bot + win_h * 0.5, adj_z), Vec3::new(rec, win_h, pw), uv_s);
        }

        let frame_t = (win_w.min(win_h) * 0.065).clamp(0.055, 0.10);
        for i in 0..n {
            let cz = -side_span * 0.5 + (i as f32 + 0.5) * bay_span;
            let wy = y_bot + win_h * 0.5;
            append_box_at(t.win, Vec3::new(x_glass, wy, cz), Vec3::new(0.04, win_h - frame_t, win_w - frame_t), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, y_top - frame_t * 0.5, cz), Vec3::new(rec * 0.96, frame_t, win_w), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, y_bot + frame_t * 0.5, cz), Vec3::new(rec * 0.96, frame_t, win_w), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, wy, cz - win_w * 0.5 + frame_t * 0.5), Vec3::new(rec * 0.96, win_h, frame_t), uv_s);
            append_box_at(t.trim, Vec3::new(x_mid, wy, cz + win_w * 0.5 - frame_t * 0.5), Vec3::new(rec * 0.96, win_h, frame_t), uv_s);
            append_box_at(t.trim, Vec3::new(x_glass + sign_x * 0.05, wy, cz), Vec3::new(0.08, win_h - frame_t, frame_t * 0.85), uv_s);
            append_box_at(
                t.trim,
                Vec3::new(x_outer + sign_x * 0.07, y_bot - 0.025, cz),
                Vec3::new(rec * 0.65 + 0.16, 0.085, win_w + 0.14),
                uv_s,
            );
        }
    }
}

/// Commercial ground-floor storefront (+Z facade): deep recessed dark reflective shop glass,
/// double sliding glass doors, clean fascia signboard box & sloped awning.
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
    let rec = recess.clamp(0.24, 0.38);
    let z_outer = fd * 0.5;
    let z_mid = z_outer - rec * 0.5;
    let z_glass = z_outer - rec * 0.70;

    let fascia_h = (fh * 0.26).clamp(0.58, 1.05);
    let open_h = (fh - fascia_h).max(1.8);
    let kick_h = (open_h * 0.15).clamp(0.26, 0.50);
    let side_pier = (fw * 0.075).clamp(0.28, 0.62);
    let door_w = (fw * 0.28).clamp(1.45, 2.6);
    let door_h = (open_h * 0.88).clamp(1.9, 2.55);

    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.wall, Vec3::new(sx * (fw * 0.5 - side_pier * 0.5), cur_y + open_h * 0.5, z_mid), Vec3::new(side_pier, open_h, rec), uv_s);
    }
    append_box_at(t.wall, Vec3::new(0.0, cur_y + open_h + fascia_h * 0.5, z_mid), Vec3::new(fw, fascia_h, rec), uv_s);

    // Flush-mounted konbini signboard box with crisp twin-stripe fascia bands & steel channel frame
    append_box_at(t.accent, Vec3::new(0.0, cur_y + open_h + fascia_h * 0.50, z_outer + 0.09), Vec3::new(fw + 0.08, fascia_h * 0.86, 0.18), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + open_h + fascia_h - 0.03, z_outer + 0.12), Vec3::new(fw + 0.16, 0.08, 0.24), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + open_h + 0.03, z_outer + 0.12), Vec3::new(fw + 0.16, 0.08, 0.24), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + open_h + fascia_h * 0.72, z_outer + 0.205), Vec3::new(fw + 0.10, 0.055, 0.03), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + open_h + fascia_h * 0.26, z_outer + 0.205), Vec3::new(fw + 0.10, 0.065, 0.03), uv_s);

    let inner_span = (fw - side_pier * 2.0).max(door_w + 0.4);
    let side_win_w = ((inner_span - door_w) * 0.5).max(0.2);
    for &sx in &[-1.0f32, 1.0f32] {
        let wx = sx * (door_w * 0.5 + side_win_w * 0.5);
        append_box_at(t.wall, Vec3::new(wx, cur_y + kick_h * 0.5, z_mid), Vec3::new(side_win_w, kick_h, rec * 0.88), uv_s);
        let gh = (open_h - kick_h).max(0.8);
        append_box_at(t.win, Vec3::new(wx, cur_y + kick_h + gh * 0.5, z_glass), Vec3::new(side_win_w - 0.08, gh - 0.08, 0.04), uv_s);
        append_box_at(t.trim, Vec3::new(wx, cur_y + kick_h + 0.04, z_mid), Vec3::new(side_win_w, 0.08, rec * 0.96), uv_s);
        if side_win_w > 1.3 {
            append_box_at(t.trim, Vec3::new(wx, cur_y + kick_h + gh * 0.5, z_glass + 0.05), Vec3::new(0.075, gh, 0.09), uv_s);
        }
    }

    // Recessed double sliding automatic glass doors + stiles + push handles + transom
    let z_door = z_glass - 0.05;
    append_box_at(t.win, Vec3::new(0.0, cur_y + door_h * 0.5, z_door), Vec3::new(door_w - 0.14, door_h - 0.08, 0.04), uv_s);
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.trim, Vec3::new(sx * door_w * 0.5, cur_y + open_h * 0.5, z_mid), Vec3::new(0.11, open_h, rec), uv_s);
        append_box_at(t.trim, Vec3::new(sx * 0.14, cur_y + door_h * 0.46, z_door + 0.065), Vec3::new(0.045, 0.46, 0.06), uv_s);
    }
    append_box_at(t.trim, Vec3::new(0.0, cur_y + door_h * 0.5, z_door + 0.04), Vec3::new(0.085, door_h, 0.08), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + door_h, z_mid), Vec3::new(door_w, 0.10, rec), uv_s);
    if open_h > door_h + 0.18 {
        let tr_h = open_h - door_h - 0.08;
        append_box_at(t.win, Vec3::new(0.0, cur_y + door_h + 0.04 + tr_h * 0.5, z_glass), Vec3::new(door_w - 0.1, tr_h, 0.04), uv_s);
    }

    if awning {
        let awn_w = (fw - 0.28).max(1.8);
        let awn_d = (fd * 0.19).clamp(0.76, 1.24);
        let awn_y = cur_y + open_h - 0.02;
        let steps = 8usize;
        let step_d = awn_d / steps as f32;
        for si in 0..steps {
            let f = (si as f32 + 0.5) / steps as f32;
            let sy = awn_y - f * 0.26;
            let sz = z_outer + (si as f32 + 0.5) * step_d;
            append_box_at(t.accent, Vec3::new(0.0, sy, sz), Vec3::new(awn_w, 0.055, step_d + 0.025), uv_s);
        }
        // Crisp front valence + metallic lip trim + wall-anchored side bracket gussets
        append_box_at(t.accent, Vec3::new(0.0, awn_y - 0.35, z_outer + awn_d - 0.015), Vec3::new(awn_w, 0.15, 0.045), uv_s);
        append_box_at(t.trim, Vec3::new(0.0, awn_y - 0.43, z_outer + awn_d - 0.015), Vec3::new(awn_w + 0.04, 0.035, 0.055), uv_s);
        for &sx in &[-1.0f32, 1.0f32] {
            let bx = sx * (awn_w * 0.47);
            append_box_at(t.trim, Vec3::new(bx, awn_y - 0.32, z_outer + awn_d * 0.44), Vec3::new(0.06, 0.06, awn_d * 0.86), uv_s);
            append_box_at(t.trim, Vec3::new(bx, awn_y - 0.42, z_outer + 0.16), Vec3::new(0.06, 0.24, 0.26), uv_s);
        }
    }
}

/// Ground-floor industrial corrugated rolling shutter bays + TRUE recessed clerestory transom windows (+Z facade).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_shutter_ground_facade(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    recess: f32,
    bays: u32,
    seed: u32,
    uv_s: f32,
) {
    let rec = recess.clamp(0.24, 0.38);
    let z_outer = fd * 0.5;
    let z_mid = z_outer - rec * 0.5;
    let z_shut = z_outer - rec * 0.70;
    let door_h = (fh * 0.66).clamp(2.2, 3.4);
    let upper_h = (fh - door_h).max(0.75);
    let n_bays = (bays / 2).clamp(1, 3) as usize;
    let span = fw / n_bays as f32;
    let pier_w = (span * 0.22).clamp(0.38, 0.92);
    let bay_w = (span - pier_w).max(1.6);

    // Carve TRUE recessed clerestory openings in the upper band (lower spandrel + upper lintel + recessed glass!)
    let th = (upper_h * 0.46).clamp(0.38, 0.72);
    let bot_band = ((upper_h - th) * 0.45).max(0.16);
    let top_band = (upper_h - th - bot_band).max(0.16);
    let ty = cur_y + door_h + bot_band + th * 0.5;
    append_box_at(t.wall, Vec3::new(0.0, cur_y + door_h + bot_band * 0.5, z_mid), Vec3::new(fw, bot_band, rec), uv_s);
    append_box_at(t.wall, Vec3::new(0.0, cur_y + fh - top_band * 0.5, z_mid), Vec3::new(fw, top_band, rec), uv_s);

    for i in 0..n_bays {
        let cx = -fw * 0.5 + (i as f32 + 0.5) * span;
        // Dark reflective clerestory glass deeply recessed + steel frame connecting flush to pilasters
        append_box_at(t.win, Vec3::new(cx, ty, z_shut), Vec3::new(bay_w, th - 0.06, 0.04), uv_s);
        append_box_at(t.trim, Vec3::new(cx, ty + th * 0.5, z_mid), Vec3::new(bay_w + 0.14, 0.08, rec * 0.96), uv_s);
        append_box_at(t.trim, Vec3::new(cx, ty - th * 0.5, z_mid), Vec3::new(bay_w + 0.14, 0.08, rec * 0.96), uv_s);
        for m in -1..=1 {
            append_box_at(t.trim, Vec3::new(cx + m as f32 * bay_w * 0.26, ty, z_shut + 0.05), Vec3::new(0.065, th, 0.09), uv_s);
        }
    }

    // Full-height masonry piers & steel I-beam pilasters flanking shutters & clerestory bays
    for i in 0..=n_bays {
        let px = -fw * 0.5 + i as f32 * span;
        let pw = if i == 0 || i == n_bays { pier_w * 0.80 } else { pier_w };
        let adj_x = if i == 0 { px + pw * 0.5 } else if i == n_bays { px - pw * 0.5 } else { px };
        append_box_at(t.wall, Vec3::new(adj_x, cur_y + fh * 0.5, z_mid), Vec3::new(pw, fh, rec), uv_s);
        append_box_at(t.trim, Vec3::new(adj_x, cur_y + fh * 0.5, z_outer + 0.06), Vec3::new(0.18, fh, 0.14), uv_s);
    }

    let slats = 10usize;
    let slat_h = door_h / slats as f32;
    for i in 0..n_bays {
        let cx = -fw * 0.5 + (i as f32 + 0.5) * span;
        let bay_hash = seed.wrapping_add(i as u32 * 23).wrapping_mul(2654435761);
        let open_frac = if seed > 0 && (bay_hash & 3) == 1 { 0.42f32 } else { 0.0f32 };
        let shut_h = door_h * (1.0 - open_frac);
        let shut_bot = cur_y + door_h * open_frac;
        if open_frac > 0.05 {
            // Dark recessed loading bay interior visible under half-raised rolling shutter
            append_box_at(t.trim, Vec3::new(cx, cur_y + door_h * open_frac * 0.5, z_shut - 0.10), Vec3::new(bay_w - 0.16, door_h * open_frac, 0.06), uv_s);
        }
        append_box_at(t.accent, Vec3::new(cx, shut_bot + shut_h * 0.5, z_shut), Vec3::new(bay_w - 0.12, shut_h, 0.08), uv_s);
        let n_vis = ((slats as f32 * (1.0 - open_frac)).round() as usize).max(2);
        for si in 0..n_vis {
            let sy = shut_bot + (si as f32 + 0.5) * slat_h;
            append_box_at(t.accent, Vec3::new(cx, sy, z_shut + 0.06), Vec3::new(bay_w - 0.16, slat_h * 0.50, 0.055), uv_s);
        }
        append_box_at(t.trim, Vec3::new(cx, cur_y + door_h + 0.10, z_outer + 0.10), Vec3::new(bay_w + 0.16, 0.26, 0.24), uv_s);
        append_box_at(t.trim, Vec3::new(cx - bay_w * 0.5 + 0.04, cur_y + door_h * 0.5, z_mid), Vec3::new(0.09, door_h, rec * 0.94), uv_s);
        append_box_at(t.trim, Vec3::new(cx + bay_w * 0.5 - 0.04, cur_y + door_h * 0.5, z_mid), Vec3::new(0.09, door_h, rec * 0.94), uv_s);
        append_box_at(t.trim, Vec3::new(cx, shut_bot + 0.12, z_shut + 0.10), Vec3::new(bay_w * 0.35, 0.07, 0.07), uv_s);
    }
}

/// Deeply recessed residential/lobby entrance door inside the clean center alcove on +Z facade.
pub(crate) fn build_entrance_door(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    recess: f32,
    uv_s: f32,
) {
    let rec = recess.clamp(0.22, 0.36);
    let dw = (fw * 0.18).clamp(1.10, 1.54);
    let dh = (fh * 0.78).clamp(1.95, 2.38);
    let z_outer = fd * 0.5;
    let z_mid = z_outer - rec * 0.5;
    let z_leaf = z_outer - rec * 0.72;
    // Recessed perimeter jambs + lintel overlapping flanking wall cleanly (zero vertical seam!)
    append_box_at(t.trim, Vec3::new(-dw * 0.5, cur_y + dh * 0.5, z_mid), Vec3::new(0.14, dh, rec + 0.04), uv_s);
    append_box_at(t.trim, Vec3::new(dw * 0.5, cur_y + dh * 0.5, z_mid), Vec3::new(0.14, dh, rec + 0.04), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + dh + 0.04, z_mid), Vec3::new(dw + 0.28, 0.12, rec + 0.06), uv_s);
    // Solid recessed door leaf + vertical dark glass lite + pull handle
    append_box_at(t.accent, Vec3::new(0.0, cur_y + dh * 0.5, z_leaf), Vec3::new(dw - 0.10, dh - 0.04, 0.08), uv_s);
    append_box_at(t.win, Vec3::new(-dw * 0.12, cur_y + dh * 0.62, z_leaf + 0.045), Vec3::new(dw * 0.26, dh * 0.44, 0.03), uv_s);
    append_box_at(t.trim, Vec3::new(dw * 0.32, cur_y + dh * 0.46, z_leaf + 0.08), Vec3::new(0.045, 0.34, 0.07), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + dh + 0.18, z_outer + 0.48), Vec3::new(dw + 0.76, 0.12, 0.96), uv_s);
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.trim, Vec3::new(sx * (dw * 0.5 + 0.26), cur_y + dh + 0.04, z_outer + 0.34), Vec3::new(0.07, 0.24, 0.65), uv_s);
    }
    append_box_at(t.plinth, Vec3::new(0.0, cur_y - 0.04, z_outer + 0.38), Vec3::new(dw + 0.64, 0.16, 0.76), uv_s);
}

/// Projecting upper-floor balcony (+Z facade) with thick structural slab, crisp corner posts,
/// vertical railing balusters, handrail & solid privacy divider panels.
pub(crate) fn build_balcony(
    t: &mut FacadeTargets<'_>,
    cur_y: f32,
    fw: f32,
    fh: f32,
    fd: f32,
    bays: u32,
    uv_s: f32,
) {
    let bal_w = (fw * 0.90).max(2.0);
    let bal_d = (fd * 0.20).clamp(0.82, 1.25);
    let rail_h = (fh * 0.38).clamp(0.94, 1.15);
    let z0 = fd * 0.5;
    let z_front = z0 + bal_d;

    append_box_at(t.plinth, Vec3::new(0.0, cur_y + 0.11, z0 + bal_d * 0.5), Vec3::new(bal_w, 0.22, bal_d), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + 0.22, z_front - 0.02), Vec3::new(bal_w + 0.04, 0.06, 0.08), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + rail_h, z_front - 0.05), Vec3::new(bal_w, 0.075, 0.085), uv_s);
    append_box_at(t.trim, Vec3::new(0.0, cur_y + 0.30, z_front - 0.05), Vec3::new(bal_w, 0.055, 0.06), uv_s);
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.trim, Vec3::new(sx * (bal_w * 0.5 - 0.05), cur_y + rail_h * 0.54, z_front - 0.05), Vec3::new(0.09, rail_h, 0.09), uv_s);
        append_box_at(t.trim, Vec3::new(sx * (bal_w * 0.5 - 0.05), cur_y + rail_h, z0 + bal_d * 0.5), Vec3::new(0.075, 0.075, bal_d), uv_s);
        append_box_at(t.plinth, Vec3::new(sx * (bal_w * 0.5 - 0.05), cur_y + rail_h * 0.56, z0 + bal_d * 0.5), Vec3::new(0.08, rail_h * 0.88, bal_d - 0.10), uv_s);
    }
    let n_bars = ((bal_w / 0.28).round() as usize).clamp(6, 26);
    for i in 1..n_bars {
        let bx = -bal_w * 0.5 + (i as f32 / n_bars as f32) * bal_w;
        append_box_at(t.trim, Vec3::new(bx, cur_y + 0.24 + (rail_h - 0.24) * 0.5, z_front - 0.05), Vec3::new(0.04, rail_h - 0.24, 0.04), uv_s);
    }
    // Center privacy divider sits cleanly on center pier when bays is even (>=4)
    if bays >= 4 && bays % 2 == 0 {
        append_box_at(t.plinth, Vec3::new(0.0, cur_y + fh * 0.44, z0 + bal_d * 0.5), Vec3::new(0.09, fh * 0.78, bal_d - 0.12), uv_s);
    }
}

/// Recessed flat roof: 4 distinct perimeter parapet walls, coping cap, neutral-metal stairwell penthouse
/// (with recessed framed door), and neutral-metal louvered HVAC chiller units.
pub(crate) fn build_flat_parapet_roof(
    t: &mut FacadeTargets<'_>,
    top_y: f32,
    fw: f32,
    fd: f32,
    par_h: f32,
    roof_detail: bool,
    seed: u32,
    uv_s: f32,
) {
    let thick = 0.26f32;
    let ph = par_h.clamp(0.38, 0.95);
    append_box_at(t.roof, Vec3::new(0.0, top_y + 0.06, 0.0), Vec3::new(fw - 0.04, 0.12, fd - 0.04), uv_s);
    for &sz in &[-1.0f32, 1.0f32] {
        append_box_at(t.wall, Vec3::new(0.0, top_y + ph * 0.5, sz * (fd * 0.5 - thick * 0.5)), Vec3::new(fw + 0.08, ph, thick), uv_s);
        append_box_at(t.trim, Vec3::new(0.0, top_y + ph + 0.045, sz * (fd * 0.5 - thick * 0.5)), Vec3::new(fw + 0.18, 0.09, thick + 0.10), uv_s);
    }
    for &sx in &[-1.0f32, 1.0f32] {
        append_box_at(t.wall, Vec3::new(sx * (fw * 0.5 - thick * 0.5), top_y + ph * 0.5, 0.0), Vec3::new(thick, ph, (fd - thick * 2.0).max(0.2)), uv_s);
        append_box_at(t.trim, Vec3::new(sx * (fw * 0.5 - thick * 0.5), top_y + ph + 0.045, 0.0), Vec3::new(thick + 0.10, 0.09, fd + 0.10), uv_s);
    }
    if roof_detail && fw >= 4.0 && fd >= 3.2 {
        let flip_x = if (seed & 1) == 1 { -1.0f32 } else { 1.0f32 };
        let pw = (fw * 0.26).clamp(1.6, 3.0);
        let pd = (fd * 0.28).clamp(1.6, 2.8);
        let ph_box = 1.85f32;
        let px = -fw * 0.22 * flip_x;
        let pz = -fd * 0.18;
        let base_y = top_y + 0.12;
        append_box_at(t.wall, Vec3::new(px, base_y + ph_box * 0.5, pz), Vec3::new(pw, ph_box, pd), uv_s);
        append_box_at(t.trim, Vec3::new(px, base_y + ph_box + 0.07, pz), Vec3::new(pw + 0.22, 0.14, pd + 0.22), uv_s);
        let df_z = pz + pd * 0.5;
        append_box_at(t.trim, Vec3::new(px, base_y + 0.80, df_z + 0.04), Vec3::new(0.92, 1.56, 0.10), uv_s);
        append_box_at(t.roof, Vec3::new(px, base_y + 0.80, df_z + 0.07), Vec3::new(0.76, 1.42, 0.07), uv_s);
        append_box_at(t.trim, Vec3::new(px + 0.26, base_y + 0.78, df_z + 0.12), Vec3::new(0.05, 0.18, 0.06), uv_s);

        for hi in 0..2 {
            let hx = (fw * 0.16 + hi as f32 * 1.25) * flip_x;
            if hx.abs() + 0.55 < fw * 0.45 {
                let hz = fd * 0.12;
                append_box_at(t.trim, Vec3::new(hx, base_y + 0.06, hz), Vec3::new(0.96, 0.12, 0.72), uv_s);
                append_box_at(t.roof, Vec3::new(hx, base_y + 0.48, hz), Vec3::new(0.90, 0.72, 0.66), uv_s);
                append_box_at(t.trim, Vec3::new(hx, base_y + 0.86, hz), Vec3::new(0.96, 0.07, 0.72), uv_s);
                append_box_at(t.trim, Vec3::new(hx - 0.10, base_y + 0.48, hz + 0.34), Vec3::new(0.52, 0.50, 0.05), uv_s);
                for li in 0..4 {
                    let ly = base_y + 0.30 + li as f32 * 0.12;
                    append_box_at(t.roof, Vec3::new(hx - 0.10, ly, hz + 0.37), Vec3::new(0.46, 0.03, 0.03), uv_s);
                }
            }
        }
    }
}

/// Solid triangular gable pediment infill walls closing both ends (`x = ±fw/2`) under pitched gable roofs.
pub(crate) fn build_gable_pediments(
    wall: &mut Mesh,
    top_y: f32,
    fw: f32,
    fd: f32,
    roof_h: f32,
    uv_s: f32,
) {
    let hz = fd * 0.5;
    let y0 = top_y - 0.06;
    let y1 = top_y + roof_h - 0.04;
    for &sx in &[-1.0f32, 1.0f32] {
        let x = sx * (fw * 0.5 - 0.02);
        let n = Vec3::new(sx, 0.0, 0.0);
        let b = wall.positions.len() as u32;
        let p_a = Vec3::new(x, y0, -hz);
        let p_b = Vec3::new(x, y0, hz);
        let p_c = Vec3::new(x, y1, 0.0);
        wall.push_vert(p_a, n, Vec2::new(0.0, 0.0));
        wall.push_vert(p_b, n, Vec2::new(fd * uv_s, 0.0));
        wall.push_vert(p_c, n, Vec2::new(hz * uv_s, roof_h * uv_s));
        if sx > 0.0 {
            wall.push_tri(b, b + 2, b + 1);
        } else {
            wall.push_tri(b, b + 1, b + 2);
        }
    }
}

/// Exterior neutral-metal split-AC condenser units + mounting brackets + conduit & rain downspouts (seed-varied side/offset).
pub(crate) fn build_exterior_utilities(
    t: &mut FacadeTargets<'_>,
    plinth_h: f32,
    total_h: f32,
    fw: f32,
    fd: f32,
    floors: u32,
    seed: u32,
    uv_s: f32,
) {
    let side = if (seed & 2) == 2 { -1.0f32 } else { 1.0f32 };
    let pipe_x = side * (fw * 0.5 + 0.09);
    let pipe_z = fd * 0.5 - 0.20;
    append_box_at(t.trim, Vec3::new(pipe_x, plinth_h + total_h * 0.5, pipe_z), Vec3::new(0.09, total_h, 0.09), uv_s);
    let fl_h = total_h / floors.max(1) as f32;
    let z_shift = if (seed & 4) == 4 { 0.14 } else { -0.22 };
    for fi in 0..floors.min(4) {
        let ay = plinth_h + fi as f32 * fl_h + 0.48;
        let az = fd * z_shift;
        append_box_at(t.trim, Vec3::new(side * (fw * 0.5 + 0.22), ay - 0.32, az), Vec3::new(0.42, 0.06, 0.76), uv_s);
        append_box_at(t.plinth, Vec3::new(side * (fw * 0.5 + 0.23), ay, az), Vec3::new(0.38, 0.58, 0.80), uv_s);
        append_box_at(t.trim, Vec3::new(side * (fw * 0.5 + 0.43), ay, az + 0.10), Vec3::new(0.04, 0.42, 0.42), uv_s);
        for li in 0..3 {
            let ly = ay - 0.12 + li as f32 * 0.12;
            append_box_at(t.plinth, Vec3::new(side * (fw * 0.5 + 0.455), ly, az + 0.10), Vec3::new(0.025, 0.03, 0.38), uv_s);
        }
        append_box_at(t.trim, Vec3::new(side * (fw * 0.5 + 0.07), ay + 0.44, az - 0.44), Vec3::new(0.07, 0.96, 0.07), uv_s);
    }
}
