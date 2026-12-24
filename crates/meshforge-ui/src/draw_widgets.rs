// Pure-Rust Freeform UI Layer & Rich Game Widget Renderer
// Supports: panel, button, bar, radial, divider, badge, text, icon3d, image,
//           icon2d, slot, input, toggle, slider, tooltip, dialogue, minimap, skill_node

use meshforge_engine::textures::hex_to_rgb;

use super::draw::{
    composite_9slice_rect, composite_icon_rect, composite_icon_rect_blended, composite_image_box,
    composite_image_stretch, composite_image_tile, draw_bevel_button,
    draw_styled_rect, y0_center_px, Canvas, RectStyle, RenderedIcon,
};
use super::font::{
    draw_styled_text_fit_px, draw_styled_text_fit_px_ex, draw_styled_text_px, draw_styled_text_px_ex,
    styled_text_width_px, text_visual_h_px, truncate_ellipsis_px, ttf_px_h, wrap_text_lines_px,
};
use super::fx::{draw_colored_glow, draw_soft_shadow, lerp_rgb};
use super::icons2d::draw_vector_icon;
use super::types::{UiLayer, UiTheme};

fn draw_radial_gauge(
    canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32,
    val: f32, track: [u8; 3], accent: [u8; 3], fg: [u8; 3], label: &str, px_h: f32, font_style: &str,
) {
    let cx = rw as f32 * 0.5;
    let cy = rh as f32 * 0.5;
    let outer_r = (cx.min(cy) - 2.0).max(8.0);
    let thick = (outer_r * 0.24).clamp(6.0, 22.0);
    let inner_r = (outer_r - thick).max(2.0);
    let fill_ang = val.clamp(0.0, 1.0) * std::f32::consts::TAU;
    for ly in 0..rh {
        let dy = ly as f32 + 0.5 - cy;
        for lx in 0..rw {
            let dx = lx as f32 + 0.5 - cx;
            let r = dx.hypot(dy);
            if r < inner_r - 1.0 || r > outer_r + 1.0 { continue; }
            let cov = (r - (inner_r - 0.5)).clamp(0.0, 1.0) * (outer_r + 0.5 - r).clamp(0.0, 1.0);
            if cov <= 0.01 { continue; }
            let mut ang = dx.atan2(-dy);
            if ang < 0.0 { ang += std::f32::consts::TAU; }
            let col = if ang <= fill_ang {
                let rim = ((r - inner_r) / thick).clamp(0.0, 1.0);
                lerp_rgb(accent, [255, 255, 255], rim * 0.25)
            } else {
                track
            };
            canvas.blend(x0 + lx, y0 + ly, col, cov);
        }
    }
    if !label.is_empty() {
        let tw = styled_text_width_px(label, px_h, font_style);
        draw_styled_text_px(canvas, x0 + (rw - tw) / 2, y0_center_px(y0, rh, px_h, font_style), label, px_h, font_style, fg, [6, 8, 14]);
    }
}

fn draw_robux_coin(canvas: &mut Canvas, cx: i32, cy: i32, r: i32) {
    let rf = r as f32;
    for dy in -(r + 3)..=(r + 3) {
        for dx in -(r + 3)..=(r + 3) {
            let d = (dx as f32).hypot(dy as f32);
            if d <= rf + 2.2 {
                let col = if d > rf { [16, 10, 6] }
                    else if d > rf * 0.62 { [255, 255, 255] }
                    else if d > rf * 0.34 { [58, 48, 34] }
                    else { [255, 255, 255] };
                canvas.put(cx + dx, cy + dy, col);
            }
        }
    }
}

fn draw_four_point_star(canvas: &mut Canvas, cx: i32, cy: i32, r: i32, fg: [u8; 3], outline: [u8; 3]) {
    let rf = r.max(8) as f32;
    for dy in -(r + 3)..=(r + 3) {
        for dx in -(r + 3)..=(r + 3) {
            let ax = (dx as f32).abs() / rf;
            let ay = (dy as f32).abs() / rf;
            let k = ax.sqrt() + ay.sqrt();
            if k <= 1.05 {
                let col = if k > 0.84 { outline } else { fg };
                canvas.put(cx + dx, cy + dy, col);
            }
        }
    }
}

fn draw_layer_shadow(canvas: &mut Canvas, layer: &UiLayer, anim_t: f32) {
    if !layer.shadow { return; }
    let opaque_fg = if layer.opacity >= 0.99 && layer.blur_px == 0 && layer.cut_px == 0 && layer.skew_px == 0 {
        Some((layer.x, layer.y, layer.w, layer.h, layer.radius_px as i32))
    } else {
        None
    };
    if layer.shadow_blur > 0 && layer.skew_px == 0 {
        draw_soft_shadow(canvas, layer.x + 2, layer.y + 6, layer.w, layer.h, layer.radius_px as i32, layer.shadow_blur as i32, 0.44 * layer.opacity.clamp(0.1, 1.0), opaque_fg);
    } else if layer.skew_px != 0 {
        let st = RectStyle {
            top: [4, 8, 4], bot: [4, 8, 4], border: [4, 8, 4], corner: [4, 8, 4],
            cut: 0, radius: 0, stroke_px: 2, skew_px: layer.skew_px, pattern: "", anim_t,
            show_glow: false, glossy: false, opacity: 0.45, fill_opacity: 1.0, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false, lip: None, rim: None,
        };
        draw_styled_rect(canvas, layer.x + 5, layer.y + 6, layer.w, layer.h, &st);
    } else if layer.radius_px == 0 {
        canvas.fill_rect_alpha(layer.x + 4, layer.y + 6, layer.w, layer.h, [0, 0, 0], 0.36 * layer.opacity.clamp(0.1, 1.0));
    } else {
        draw_soft_shadow(canvas, layer.x + 2, layer.y + 5, layer.w, layer.h, layer.radius_px as i32, 6, 0.32 * layer.opacity.clamp(0.1, 1.0), opaque_fg);
    }
}

fn apply_state_tint(mut top: [u8; 3], mut bot: [u8; 3], state: &str) -> ([u8; 3], [u8; 3], f32) {
    match state {
        "hover" | "active" => {
            top = lerp_rgb(top, [255, 255, 255], 0.16);
            bot = lerp_rgb(bot, [255, 255, 255], 0.10);
            (top, bot, 1.0)
        }
        "pressed" => {
            top = lerp_rgb(top, [0, 0, 0], 0.20);
            bot = lerp_rgb(bot, [0, 0, 0], 0.25);
            (top, bot, 1.0)
        }
        "disabled" => {
            let g1 = ((top[0] as u16 + top[1] as u16 + top[2] as u16) / 3) as u8;
            let g2 = ((bot[0] as u16 + bot[1] as u16 + bot[2] as u16) / 3) as u8;
            (lerp_rgb(top, [g1, g1, g1], 0.7), lerp_rgb(bot, [g2, g2, g2], 0.7), 0.55)
        }
        _ => (top, bot, 1.0),
    }
}

fn align_x(x: i32, w: i32, tw: i32, pad: i32, align: &str, default_center: bool) -> i32 {
    match align {
        "left" => x + pad,
        "right" => x + w - tw - pad,
        "center" => x + (w - tw) / 2,
        _ => if default_center { x + (w - tw) / 2 } else { x + pad },
    }
}

fn tint_rendered_icon(icon: &RenderedIcon, tint_hex: &str) -> RenderedIcon {
    let [tr, tg, tb] = hex_to_rgb(tint_hex);
    let (fr, fg, fb) = (tr as f32 / 255.0, tg as f32 / 255.0, tb as f32 / 255.0);
    let mut rgba = Vec::with_capacity(icon.rgba.len());
    for px in icon.rgba.chunks_exact(4) {
        rgba.push((px[0] as f32 * fr).round().clamp(0.0, 255.0) as u8);
        rgba.push((px[1] as f32 * fg).round().clamp(0.0, 255.0) as u8);
        rgba.push((px[2] as f32 * fb).round().clamp(0.0, 255.0) as u8);
        rgba.push(px[3]);
    }
    RenderedIcon { w: icon.w, h: icon.h, rgba, bbox: icon.bbox }
}

pub(super) fn draw_freeform_layer(
    canvas: &mut Canvas, layer: &UiLayer, icon_opt: Option<&RenderedIcon>, theme: &UiTheme, anim_t: f32,
) {
    if !layer.visible || layer.w <= 0 || layer.h <= 0 { return; }
    // Universal RGB tint multiplier for sprites/icons (preserving alpha)
    let tinted_storage = if !layer.tint.is_empty() {
        icon_opt.map(|ic| tint_rendered_icon(ic, &layer.tint))
    } else {
        None
    };
    let icon_opt = tinted_storage.as_ref().or(icon_opt);
    // Universal rotation: render into a tight transparent scratch canvas and stamp rotated onto main canvas
    let eff_rot = layer.rot_deg + match layer.anim.as_str() {
        "spin" | "rotate" => anim_t * 360.0,
        "shake" => (anim_t * std::f32::consts::TAU * 3.0).sin() * 4.0,
        _ => 0.0,
    };
    if eff_rot.abs() > 0.1 {
        let glow_pad = if !layer.glow.is_empty() {
            (if layer.glow_r > 0 { layer.glow_r } else { 14 }).min(48) as i32 + 4
        } else {
            0
        };
        let pad = glow_pad.max(12) + layer.skew_px.abs() / 2;
        let sw = (layer.w + pad * 2).max(4) as usize;
        let sh = (layer.h + pad * 2).max(4) as usize;
        if sw <= 2048 && sh <= 2048 {
            let mut scratch = Canvas::new_transparent(sw, sh);
            let mut shifted = layer.clone();
            shifted.x = pad;
            shifted.y = pad;
            shifted.rot_deg = 0.0;
            if matches!(shifted.anim.as_str(), "spin" | "rotate" | "shake") {
                shifted.anim.clear();
            }
            shifted.tint.clear(); // already tinted in icon_opt
            shifted.blur_px = 0; // backdrop blur cannot sample main canvas inside scratch
            draw_freeform_layer(&mut scratch, &shifted, icon_opt, theme, anim_t);
            let dst_cx = layer.x as f32 + layer.w as f32 * 0.5;
            let dst_cy = layer.y as f32 + layer.h as f32 * 0.5;
            canvas.stamp_rotated(&scratch, dst_cx, dst_cy, eff_rot);
            return;
        }
    }
    let fg = if layer.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&layer.fg) };
    let raw_top = if layer.bg_top.is_empty() { hex_to_rgb(&theme.card_bg_top) } else { hex_to_rgb(&layer.bg_top) };
    let raw_bot = if layer.bg_bot.is_empty() { hex_to_rgb(&theme.card_bg_bot) } else { hex_to_rgb(&layer.bg_bot) };
    let (top, bot, state_alpha) = apply_state_tint(raw_top, raw_bot, &layer.state);
    let border = if layer.border.is_empty() { hex_to_rgb(&theme.card_border) } else { hex_to_rgb(&layer.border) };
    let (accent, accent_bot_opt) = if layer.accent.is_empty() {
        (hex_to_rgb(&theme.card_corner_accent), None)
    } else if let Some((a1, a2)) = layer.accent.split_once(',') {
        (hex_to_rgb(a1.trim()), Some(hex_to_rgb(a2.trim())))
    } else {
        (hex_to_rgb(&layer.accent), None)
    };
    let sc = layer.font_scale.clamp(1, 6) as i32;
    let stroke = if layer.stroke_none { 0 } else if layer.stroke_px > 0 { layer.stroke_px as i32 } else { 2 };
    let phase = (anim_t * std::f32::consts::TAU).sin();
    let bob_y = if layer.anim == "bob" || layer.anim == "float" { (phase * 4.5).round() as i32 } else { 0 };
    let pulse = if layer.anim == "pulse" || layer.anim == "glow_pulse" { (phase * 0.5 + 0.5) * 0.14 } else { 0.0 };
    let invisible = layer.opacity <= 0.001;
    let eff_opacity = if invisible { 0.0 } else { (layer.opacity.clamp(0.01, 1.0) * state_alpha).clamp(0.01, 1.0) };
    let fstyle = layer.font_path.as_deref().unwrap_or(layer.font_style.as_str());
    let has_font_px = layer.font_px > 0.5;
    let scale_to_px = |s: i32| -> f32 {
        if fstyle == "pixel" { (s.clamp(1, 12) * 7) as f32 } else { ttf_px_h(s) }
    };
    let base_px = if has_font_px { layer.font_px.clamp(5.0, 240.0) } else { scale_to_px(sc) };
    let shine = layer.anim == "shine";
    let glow_rgb = if layer.glow.is_empty() { None } else { Some(hex_to_rgb(&layer.glow)) };
    let glow_rad = if layer.glow_r > 0 { layer.glow_r as i32 } else { 14 };
    let glow_alpha = (if layer.glow_op > 0.005 { layer.glow_op } else { 0.55 }) * eff_opacity.max(0.25);

    let tstroke = layer.text_stroke;
    let tborder = if !layer.text_border.is_empty() { hex_to_rgb(&layer.text_border) } else { [12, 8, 6] };
    let bg_alpha = layer.bg_alpha();
    let lip_rgb = if layer.lip.is_empty() { None } else { Some(hex_to_rgb(&layer.lip)) };
    let rim_rgb = if layer.rim.is_empty() { None } else { Some(hex_to_rgb(&layer.rim)) };
    let (btn_tborder, btn_tstroke) = if tstroke.abs() > 0.01 {
        (if !layer.text_border.is_empty() { tborder } else if !layer.border.is_empty() { border } else { tborder }, tstroke)
    } else if !layer.text_border.is_empty() {
        (tborder, if layer.stroke_explicit && layer.stroke_px > 0 { layer.stroke_px as f32 } else { 2.0 })
    } else if !layer.stroke_none && layer.stroke_explicit && layer.stroke_px > 0 && !layer.border.is_empty() {
        (border, layer.stroke_px as f32)
    } else {
        (tborder, tstroke)
    };
    let base_rect = |t_c: [u8; 3], b_c: [u8; 3], glossy: bool, glow: bool, brackets: bool| RectStyle {
        top: t_c, bot: b_c, border, corner: accent,
        cut: layer.cut_px as i32, radius: layer.radius_px as i32, stroke_px: stroke,
        skew_px: layer.skew_px, pattern: &layer.pattern, anim_t, show_glow: glow,
        glossy: layer.glossy.unwrap_or(glossy), opacity: eff_opacity, fill_opacity: bg_alpha, blur_px: layer.blur_px, grad_angle: layer.grad_angle,
        shine, brackets, lip: lip_rgb, rim: rim_rgb,
    };

    // Universal outer neon bloom behind box-based widgets (`panel`, `button`, `bar`, `badge`, `slot`, `input`, `skill_node`)
    if let Some(gc) = glow_rgb {
        if !matches!(layer.kind.as_str(), "path" | "text" | "icon2d" | "icon3d" | "image" | "divider") && layer.path_data.is_empty() {
            let rad_eff = if matches!(layer.kind.as_str(), "skill_node" | "minimap") && layer.radius_px == 0 {
                layer.w.min(layer.h) / 2
            } else {
                layer.radius_px as i32
            };
            draw_colored_glow(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, rad_eff, layer.skew_px, glow_rad, gc, glow_alpha);
        }
    }

    match layer.kind.as_str() {
        "panel" => {
            let has_img = icon_opt.is_some() && (layer.image_path.is_some() || layer.image_b64.is_some());
            if !layer.path_data.is_empty() && !invisible {
                let st_opt = if !layer.stroke_none && layer.stroke_px > 0 && !layer.border.is_empty() { Some(border) } else { None };
                super::ttf::draw_vector_path(
                    canvas, layer.x, layer.y + bob_y, layer.w, layer.h, &layer.path_data, layer.viewbox,
                    top, bot, layer.grad_angle, st_opt, layer.stroke_px as f32,
                    glow_rgb, glow_rad as f32, glow_alpha, eff_opacity,
                );
            } else if let (true, Some(icon)) = (has_img, icon_opt) {
                if !layer.bg_top.is_empty() && !layer.bg_bot.is_empty() && !layer.bg_top.eq_ignore_ascii_case(&layer.bg_bot) && bg_alpha > 0.001 {
                    let mut bg_st = base_rect(top, bot, false, false, false);
                    bg_st.stroke_px = 0;
                    bg_st.rim = None;
                    draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &bg_st);
                }
                if let Some(sl) = layer.resolve_slice_center(icon.w as i32, icon.h as i32) {
                    let sscale = layer.resolve_slice_scale(icon.w as i32, icon.h as i32);
                    composite_9slice_rect(canvas, layer.x, layer.y, layer.w, layer.h, icon, sl, sscale, eff_opacity.max(0.01));
                } else if !layer.blend_mode.is_empty() {
                    composite_icon_rect_blended(canvas, layer.x, layer.y, layer.w, layer.h, icon, eff_opacity, &layer.blend_mode);
                } else {
                    match layer.effective_image_scale() {
                        "stretch" => composite_image_stretch(canvas, layer.x, layer.y, layer.w, layer.h, icon, eff_opacity),
                        "tile" => composite_image_tile(canvas, layer.x, layer.y, layer.w, layer.h, icon, eff_opacity),
                        mode => {
                            let cover = mode == "crop" || (layer.image_scale.is_empty() && (layer.role == "backdrop" || (layer.radius_explicit && layer.radius_px > 0)));
                            let ring = if !layer.stroke_none && stroke > 0 && !layer.border.is_empty() && (layer.radius_explicit || layer.clip_children) {
                                Some((border, stroke))
                            } else {
                                None
                            };
                            composite_image_box(
                                canvas, layer.x, layer.y, layer.w, layer.h, icon,
                                cover, layer.radius_px as i32, ring, eff_opacity, 0.0, layer.blur_px,
                            );
                        }
                    }
                }
            } else if !invisible {
                let has_explicit_border = !layer.stroke_none && stroke > 0 && (!layer.border.is_empty() || (layer.stroke_explicit && layer.stroke_px > 0));
                if bg_alpha > 0.001 || has_explicit_border {
                    if bg_alpha > 0.01 {
                        draw_layer_shadow(canvas, layer, anim_t);
                    }
                    let is_pure_dark = (top[0] as u16 + top[1] as u16 + top[2] as u16) <= 12
                        && (bot[0] as u16 + bot[1] as u16 + bot[2] as u16) <= 12;
                    let glow_box = theme.show_glow && bg_alpha > 0.01 && layer.grad_angle > -1.5 && layer.role != "backdrop" && !is_pure_dark;
                    draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &base_rect(top, bot, false, glow_box, layer.extra == "brackets"));
                }
            }
            if !layer.icon.is_empty() {
                let ir = (layer.h / 3).clamp(8, 20);
                draw_vector_icon(canvas, &layer.icon, layer.x + 14 + ir, layer.y + 14 + ir, ir, accent, [10, 12, 18]);
            }
            if !layer.text.is_empty() {
                let ix_off = if layer.icon.is_empty() { 0 } else { (layer.h / 3).clamp(8, 20) * 2 + 12 };
                let lh = text_visual_h_px(base_px, fstyle);
                let line_step = (lh as f32 * 1.32).round().max(lh as f32 + 4.0) as i32;
                let pad_x = if layer.skew_px != 0 { 22 } else { 20 };
                let avail_w = (layer.w - ix_off - pad_x * 2).max(24);
                let single_bar = !layer.text.contains('\n') && (layer.skew_px != 0 || layer.h <= 108);
                if single_bar {
                    let shown = truncate_ellipsis_px(&layer.text, base_px, fstyle, avail_w);
                    let tw = styled_text_width_px(&shown, base_px, fstyle);
                    let lx = align_x(layer.x + ix_off, layer.w - ix_off, tw, pad_x, &layer.align, false);
                    let ly = y0_center_px(layer.y, layer.h, base_px, fstyle);
                    draw_styled_text_px(canvas, lx, ly, &shown, base_px, fstyle, fg, [12, 8, 6]);
                } else {
                    let mut lines = wrap_text_lines_px(&layer.text, base_px, fstyle, avail_w);
                    let max_lines = (((layer.h - 24 - lh).max(0)) / line_step.max(1) + 1).max(1) as usize;
                    if lines.len() > max_lines {
                        let tail = lines[max_lines - 1..].join(" ");
                        lines.truncate(max_lines);
                        lines[max_lines - 1] = truncate_ellipsis_px(&tail, base_px, fstyle, avail_w);
                    }
                    for (li, line) in lines.iter().enumerate() {
                        let ly = layer.y + 18 + li as i32 * line_step;
                        let shown = truncate_ellipsis_px(line, base_px, fstyle, avail_w);
                        let tw = styled_text_width_px(&shown, base_px, fstyle);
                        let lx = align_x(layer.x + ix_off, layer.w - ix_off, tw, pad_x, &layer.align, false);
                        draw_styled_text_px(canvas, lx, ly, &shown, base_px, fstyle, fg, [12, 8, 6]);
                    }
                }
            }
            if !layer.sub_text.is_empty() {
                let sub_px = if has_font_px { (base_px * 0.78).max(10.0) } else { scale_to_px((sc - 1).max(2)) };
                let sw = styled_text_width_px(&layer.sub_text, sub_px, fstyle);
                draw_styled_text_px(canvas, layer.x + layer.w - sw - 14, layer.y + 12, &layer.sub_text, sub_px, fstyle, fg, [10, 8, 6]);
            }
        }
        "button" => {
            let btop = if pulse > 0.001 { lerp_rgb(top, [255, 255, 255], pulse) } else { top };
            let bbot = if pulse > 0.001 { lerp_rgb(bot, [255, 255, 255], pulse * 0.5) } else { bot };
            let press_dy = if layer.state == "pressed" { 2 } else { 0 };
            let bpx = if has_font_px {
                base_px
            } else {
                let bsc = if layer.font_scale > 0 { sc.min((layer.h / 11).max(2)) } else { (layer.h / 18).clamp(2, 4) };
                scale_to_px(bsc)
            };
            let has_img = icon_opt.is_some() && (layer.image_path.is_some() || layer.image_b64.is_some());
            if let (true, Some(icon)) = (has_img, icon_opt) {
                if let Some(sl) = layer.resolve_slice_center(icon.w as i32, icon.h as i32) {
                    let sscale = layer.resolve_slice_scale(icon.w as i32, icon.h as i32);
                    composite_9slice_rect(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, icon, sl, sscale, eff_opacity);
                } else {
                    composite_icon_rect(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, icon, 1.0, 0.0, 0.0, 0.0, 0.0);
                }
                if !layer.text.is_empty() {
                    let avail_w = (layer.w - 20).max(16);
                    let shown = truncate_ellipsis_px(&layer.text, bpx, fstyle, avail_w);
                    let tw = styled_text_width_px(&shown, bpx, fstyle);
                    let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                    draw_styled_text_px_ex(canvas, tx, y0_center_px(layer.y + press_dy, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, btn_tborder, btn_tstroke);
                }
                return;
            }
            let transparent_bg = invisible || layer.has_transparent_bg();
            if transparent_bg {
                if !layer.icon.is_empty() {
                    let ir = (layer.h / 4).clamp(7, 14);
                    let gap = if layer.text.is_empty() { 0 } else { 10 };
                    let avail_w = (layer.w - ir * 2 - gap - 20).max(16);
                    let shown = if layer.text.is_empty() { String::new() } else { truncate_ellipsis_px(&layer.text, bpx, fstyle, avail_w) };
                    let tw = styled_text_width_px(&shown, bpx, fstyle);
                    let sx = layer.x + (layer.w - (ir * 2 + gap + tw)) / 2;
                    draw_vector_icon(canvas, &layer.icon, sx + ir, layer.y + press_dy + layer.h / 2, ir, fg, tborder);
                    if !shown.is_empty() {
                        draw_styled_text_px_ex(canvas, sx + ir * 2 + gap, y0_center_px(layer.y + press_dy, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, tborder, tstroke);
                    }
                } else if !layer.text.is_empty() {
                    let out = if !layer.text_border.is_empty() { tborder } else if !layer.border.is_empty() { border } else { tborder };
                    let txt_st = if tstroke.abs() > 0.01 { tstroke } else if layer.stroke_none { -1.0 } else if layer.stroke_explicit && layer.stroke_px > 0 { layer.stroke_px as f32 } else { 0.0 };
                    let avail_w = (layer.w - 20).max(16);
                    let shown = truncate_ellipsis_px(&layer.text, bpx, fstyle, avail_w);
                    let tw = styled_text_width_px(&shown, bpx, fstyle);
                    let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                    draw_styled_text_px_ex(canvas, tx, y0_center_px(layer.y + press_dy, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, out, txt_st);
                }
                return;
            }
            draw_layer_shadow(canvas, layer, anim_t);
            let is_close_btn = layer.icon.eq_ignore_ascii_case("close")
                || layer.icon.eq_ignore_ascii_case("x")
                || (layer.icon.is_empty() && super::types::is_close_glyph_text(&layer.text));
            let use_styled = has_font_px || layer.stroke_none || layer.radius_px > 0 || layer.cut_px > 0 || layer.stroke_px > 2 || !layer.pattern.is_empty()
                || layer.skew_px != 0 || !layer.icon.is_empty() || is_close_btn || !layer.lip.is_empty() || !layer.rim.is_empty() || layer.blur_px > 0 || shine || layer.grad_angle.abs() > 0.5
                || tstroke.abs() > 0.01 || layer.glossy.is_some() || (layer.stroke_explicit && !layer.border.is_empty());
            if use_styled {
                draw_styled_rect(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, &base_rect(btop, bbot, true, false, false));
                if is_close_btn && (layer.text.is_empty() || super::types::is_close_glyph_text(&layer.text)) {
                    let ir = (layer.w.min(layer.h) / 3).clamp(7, 18);
                    draw_vector_icon(canvas, "close", layer.x + layer.w / 2, layer.y + press_dy + layer.h / 2, ir, fg, tborder);
                } else if let Some(rest) = layer.text.strip_prefix("⏣ ") {
                    let coin_r = (layer.h / 4).clamp(7, 13);
                    let avail_w = (layer.w - coin_r * 2 - 26).max(16);
                    let shown = truncate_ellipsis_px(rest, bpx, fstyle, avail_w);
                    let tw = styled_text_width_px(&shown, bpx, fstyle);
                    let sx = layer.x + (layer.w - (coin_r * 2 + 10 + tw)) / 2;
                    draw_robux_coin(canvas, sx + coin_r, layer.y + press_dy + layer.h / 2, coin_r);
                    draw_styled_text_px_ex(canvas, sx + coin_r * 2 + 10, y0_center_px(layer.y + press_dy, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, btn_tborder, btn_tstroke);
                } else if !layer.icon.is_empty() {
                    let ir = (layer.h / 4).clamp(7, 14);
                    let gap = if layer.text.is_empty() { 0 } else { 10 };
                    let avail_w = (layer.w - ir * 2 - gap - 20).max(16);
                    let shown = if layer.text.is_empty() { String::new() } else { truncate_ellipsis_px(&layer.text, bpx, fstyle, avail_w) };
                    let tw = styled_text_width_px(&shown, bpx, fstyle);
                    let sx = layer.x + (layer.w - (ir * 2 + gap + tw)) / 2;
                    draw_vector_icon(canvas, &layer.icon, sx + ir, layer.y + press_dy + layer.h / 2, ir, fg, tborder);
                    if !shown.is_empty() {
                        draw_styled_text_px_ex(canvas, sx + ir * 2 + gap, y0_center_px(layer.y + press_dy, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, btn_tborder, btn_tstroke);
                    }
                } else {
                    let avail_w = (layer.w - 20).max(16);
                    let shown = truncate_ellipsis_px(&layer.text, bpx, fstyle, avail_w);
                    let tw = styled_text_width_px(&shown, bpx, fstyle);
                    let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                    draw_styled_text_px_ex(canvas, tx, y0_center_px(layer.y + press_dy, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, btn_tborder, btn_tstroke);
                }
            } else {
                draw_bevel_button(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, btop, bbot, border, &layer.text, fg, fstyle);
            }
        }
        "bar" => {
            // Optional RPG stat-row layout when `sub="..."` is set: left label, center sleek bar, right value!
            let is_stat_row = !layer.sub_text.is_empty() && !layer.text.is_empty();
            let bpx = if has_font_px {
                base_px
            } else {
                let bsc = if layer.font_scale > 0 { sc.min((layer.h / 12).max(1)) } else { (layer.h / 16).clamp(1, 3) };
                scale_to_px(bsc)
            };
            let (bx, by, bw_track, bh_track) = if is_stat_row {
                let lw = (styled_text_width_px(&layer.text, bpx, fstyle) + 12).min(layer.w / 3);
                let rw_v = (styled_text_width_px(&layer.sub_text, bpx, fstyle) + 12).min(layer.w / 4);
                let th = (layer.h / 2).clamp(8, 16);
                let ty = layer.y + (layer.h - th) / 2;
                draw_styled_text_px(canvas, layer.x, y0_center_px(layer.y, layer.h, bpx, fstyle), &layer.text, bpx, fstyle, fg, [8, 6, 4]);
                let sub_w = styled_text_width_px(&layer.sub_text, bpx, fstyle);
                draw_styled_text_px(canvas, layer.x + layer.w - sub_w, y0_center_px(layer.y, layer.h, bpx, fstyle), &layer.sub_text, bpx, fstyle, fg, [8, 6, 4]);
                (layer.x + lw, ty, (layer.w - lw - rw_v).max(20), th)
            } else {
                (layer.x, layer.y, layer.w, layer.h)
            };
            let track_top = if layer.bg_top.is_empty() { [24, 18, 16] } else { top };
            let track_bot = if layer.bg_bot.is_empty() { lerp_rgb(track_top, [0, 0, 0], 0.25) } else { bot };
            let bar_rad = if is_stat_row && layer.radius_px == 0 { bh_track / 2 } else { layer.radius_px as i32 };
            let bar_st = RectStyle {
                top: track_top, bot: track_bot, border, corner: accent,
                cut: layer.cut_px as i32, radius: bar_rad, stroke_px: stroke, skew_px: layer.skew_px,
                pattern: "", anim_t, show_glow: false, glossy: false, opacity: eff_opacity, fill_opacity: 1.0,
                blur_px: 0, grad_angle: 0.0, shine: false, brackets: false, lip: None, rim: rim_rgb,
            };
            draw_styled_rect(canvas, bx, by, bw_track, bh_track, &bar_st);
            let inset = (stroke + 1).clamp(1, 3);
            let inner_w = (bw_track - inset * 2).max(0);
            let inner_h = (bh_track - inset * 2).max(2);
            let fill_w = (inner_w as f32 * layer.value.clamp(0.0, 1.0)).round() as i32;
            if fill_w > 2 {
                let horiz = layer.grad_angle.abs() > 1.0 || is_stat_row;
                let (fill_top, fill_bot) = if let Some(ab) = accent_bot_opt {
                    (accent, ab)
                } else if horiz {
                    (lerp_rgb(accent, [0, 0, 0], 0.14), lerp_rgb(accent, [255, 255, 255], 0.16))
                } else {
                    (lerp_rgb(accent, [255, 255, 255], 0.14), lerp_rgb(accent, [0, 0, 0], 0.14))
                };
                let fill_st = RectStyle {
                    top: fill_top,
                    bot: fill_bot,
                    border: accent, corner: accent, cut: 0,
                    radius: (bar_rad - inset).max(0), stroke_px: 0, skew_px: layer.skew_px,
                    pattern: "", anim_t, show_glow: false, glossy: layer.glossy.unwrap_or(!is_stat_row), opacity: eff_opacity, fill_opacity: 1.0,
                    blur_px: 0, grad_angle: if horiz { 90.0 } else { 0.0 }, shine, brackets: false, lip: lip_rgb, rim: None,
                };
                draw_styled_rect(canvas, bx + inset, by + inset, fill_w, inner_h, &fill_st);
            }
            if !is_stat_row && !layer.text.is_empty() {
                let tw = styled_text_width_px(&layer.text, bpx, fstyle);
                let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                draw_styled_text_px_ex(canvas, tx, y0_center_px(layer.y, layer.h, bpx, fstyle), &layer.text, bpx, fstyle, fg, tborder, tstroke);
            }
        }
        "radial" => {
            draw_radial_gauge(canvas, layer.x, layer.y, layer.w, layer.h, layer.value, [18, 28, 44], accent, fg, &layer.text, base_px, fstyle);
        }
        "cooldown_radial" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, false, true, layer.state == "active");
            st.border = accent;
            st.stroke_px = stroke.max(3);
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            if let Some(icon) = icon_opt {
                composite_icon_rect(canvas, layer.x + 6, layer.y + 6, layer.w - 12, layer.h - 12, icon, 0.92, 0.0, 0.0, 0.35, 0.04);
            } else if !layer.icon.is_empty() {
                let ir = (layer.w.min(layer.h) / 3).clamp(10, 36);
                draw_vector_icon(canvas, &layer.icon, layer.x + layer.w / 2, layer.y + layer.h / 2, ir, fg, [10, 12, 18]);
            }
            let frac = layer.value.clamp(0.0, 1.0);
            if frac > 0.005 {
                let cx = layer.x + layer.w / 2;
                let cy = layer.y + layer.h / 2;
                let rad_sq = ((layer.w.min(layer.h) / 2).max(4) as f32).powi(2);
                let sweep = frac * std::f32::consts::TAU;
                for py in layer.y..(layer.y + layer.h) {
                    let dy = (py - cy) as f32;
                    for px in layer.x..(layer.x + layer.w) {
                        let dx = (px - cx) as f32;
                        if dx * dx + dy * dy <= rad_sq {
                            let mut ang = dx.atan2(-dy);
                            if ang < 0.0 { ang += std::f32::consts::TAU; }
                            if ang <= sweep {
                                canvas.blend(px, py, [6, 10, 18], 0.72);
                            }
                        }
                    }
                }
            }
            let lbl = if !layer.sub_text.is_empty() {
                layer.sub_text.clone()
            } else if !layer.text.is_empty() {
                layer.text.clone()
            } else if frac > 0.01 {
                format!("{:.1}s", frac * 5.0)
            } else {
                String::new()
            };
            if !lbl.is_empty() {
                let tw = styled_text_width_px(&lbl, base_px, fstyle);
                draw_styled_text_px(canvas, layer.x + (layer.w - tw) / 2, y0_center_px(layer.y, layer.h, base_px, fstyle), &lbl, base_px, fstyle, fg, [8, 10, 14]);
            }
        }
        "viewport" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, false, true, layer.state == "active" || layer.state == "hover");
            st.border = if !layer.border.is_empty() { border } else { accent };
            st.stroke_px = stroke.max(2);
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            let pad = (layer.w.min(layer.h) / 18).clamp(4, 12);
            let iw = (layer.w - pad * 2).max(8);
            let ih = (layer.h - pad * 2).max(8);
            canvas.fill_rect_alpha(layer.x + pad, layer.y + pad, iw, ih, [10, 16, 28], 0.82 * eff_opacity);
            // Subtle 3D viewport floor horizon & corner framing ticks
            let hy = layer.y + pad + (ih * 68 / 100);
            canvas.fill_rect_alpha(layer.x + pad + 6, hy, (iw - 12).max(4), 1, accent, 0.35);
            if let Some(icon) = icon_opt {
                composite_icon_rect(canvas, layer.x + pad + 4, layer.y + pad + 4 + bob_y, (iw - 8).max(8), (ih - 8).max(8), icon, 0.96, 0.0, 0.0, 0.35, 0.04);
            } else if !layer.icon.is_empty() {
                let ir = (iw.min(ih) / 3).clamp(10, 44);
                draw_vector_icon(canvas, &layer.icon, layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y, ir, fg, [10, 12, 18]);
            }
            if !layer.text.is_empty() {
                let shown = truncate_ellipsis_px(&layer.text, base_px, fstyle, (iw - 12).max(16));
                let tw = styled_text_width_px(&shown, base_px, fstyle);
                draw_styled_text_px(canvas, layer.x + (layer.w - tw) / 2, layer.y + layer.h - pad - (base_px * 1.25).round() as i32, &shown, base_px, fstyle, fg, [8, 10, 14]);
            }
        }
        "viewport_card" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, false, true, layer.state == "active" || layer.state == "hover");
            st.border = accent;
            st.stroke_px = stroke.max(3);
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            let stage_pad = (layer.w.min(layer.h) / 14).clamp(6, 14);
            let stage_h = (layer.h * 66 / 100).max(24);
            canvas.fill_rect_alpha(layer.x + stage_pad, layer.y + stage_pad, (layer.w - stage_pad * 2).max(8), stage_h, [8, 13, 24], 0.78);
            if let Some(icon) = icon_opt {
                composite_icon_rect(canvas, layer.x + stage_pad + 4, layer.y + stage_pad + 4 + bob_y, (layer.w - stage_pad * 2 - 8).max(8), (stage_h - 8).max(8), icon, 0.96, 0.0, 0.0, 0.40, 0.04);
            } else if !layer.icon.is_empty() {
                let ir = ((layer.w.min(stage_h)) / 3).clamp(10, 38);
                draw_vector_icon(canvas, &layer.icon, layer.x + layer.w / 2, layer.y + stage_pad + stage_h / 2 + bob_y, ir, fg, [10, 12, 18]);
            }
            let title_y = layer.y + stage_pad + stage_h + 6;
            if !layer.text.is_empty() {
                let shown = truncate_ellipsis_px(&layer.text, base_px, fstyle, (layer.w - 16).max(16));
                let tw = styled_text_width_px(&shown, base_px, fstyle);
                draw_styled_text_px(canvas, layer.x + (layer.w - tw) / 2, title_y, &shown, base_px, fstyle, fg, [8, 10, 14]);
            }
            if !layer.sub_text.is_empty() {
                let sub_px = (base_px * 0.74).max(11.0);
                let shown = truncate_ellipsis_px(&layer.sub_text, sub_px, fstyle, (layer.w - 16).max(16));
                let tw = styled_text_width_px(&shown, sub_px, fstyle);
                draw_styled_text_px(canvas, layer.x + (layer.w - tw) / 2, title_y + (base_px * 1.15).round() as i32, &shown, sub_px, fstyle, accent, [8, 10, 14]);
            }
        }
        "divider" => {
            let dcol = if !layer.accent.is_empty() { accent } else { border };
            canvas.fill_rect_alpha(layer.x, layer.y, layer.w, layer.h.max(2), dcol, eff_opacity);
            if layer.h >= 3 {
                canvas.fill_rect_alpha(layer.x, layer.y, layer.w, 1, lerp_rgb(dcol, [255, 255, 255], 0.4), eff_opacity);
            }
        }
        "badge" => {
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &base_rect(top, bot, true, false, false));
            let bpx = if has_font_px {
                base_px
            } else {
                let mut bsc = layer.font_scale.clamp(1, 5) as i32;
                while bsc > 1 && styled_text_width_px(&layer.text, scale_to_px(bsc), fstyle) > layer.w - 16 { bsc -= 1; }
                scale_to_px(bsc)
            };
            if !layer.icon.is_empty() {
                let r = ((bpx * 0.56).round() as i32).clamp(6, (layer.h / 3).max(6));
                let gap = (r / 2).clamp(4, 8);
                let shown = truncate_ellipsis_px(&layer.text, bpx, fstyle, (layer.w - r * 2 - gap - 14).max(16));
                let tw = styled_text_width_px(&shown, bpx, fstyle);
                let total = r * 2 + gap + tw;
                let sx = layer.x + (layer.w - total) / 2;
                draw_vector_icon(canvas, &layer.icon, sx + r, layer.y + layer.h / 2, r, fg, [8, 12, 20]);
                draw_styled_text_px_ex(canvas, sx + r * 2 + gap, y0_center_px(layer.y, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, btn_tborder, btn_tstroke);
            } else {
                let shown = truncate_ellipsis_px(&layer.text, bpx, fstyle, (layer.w - 12).max(16));
                let tw = styled_text_width_px(&shown, bpx, fstyle);
                draw_styled_text_px_ex(canvas, layer.x + (layer.w - tw) / 2, y0_center_px(layer.y, layer.h, bpx, fstyle), &shown, bpx, fstyle, fg, btn_tborder, btn_tstroke);
            }
        }
        "text" => {
            let out = if !layer.text_border.is_empty() {
                tborder
            } else if !layer.border.is_empty() {
                border
            } else if !layer.accent.is_empty() {
                accent
            } else {
                [12, 8, 6]
            };
            let txt_stroke = if tstroke.abs() > 0.01 {
                tstroke
            } else if layer.stroke_none {
                -1.0
            } else if layer.stroke_explicit && layer.stroke_px > 0 {
                layer.stroke_px as f32
            } else if layer.stroke_px > 2 {
                layer.stroke_px as f32
            } else {
                0.0
            };
            if layer.text == "✦" {
                let r = (layer.w.min(layer.h) / 2).clamp(12, 34);
                draw_four_point_star(canvas, layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y, r, fg, out);
                return;
            }
            let lh = text_visual_h_px(base_px, fstyle);
            let step = (lh as f32 * 1.28).round().max(lh as f32 + 2.0) as i32;
            let max_lines = if layer.h >= lh + step {
                ((layer.h - lh) / step.max(1) + 1).max(1) as usize
            } else {
                1
            };
            let needs_wrap = layer.text.contains('\n')
                || (max_lines > 1 && styled_text_width_px(&layer.text, base_px, fstyle) > layer.w.max(16));
            if needs_wrap {
                let mut lines = wrap_text_lines_px(&layer.text, base_px, fstyle, layer.w.max(16));
                if lines.len() > max_lines {
                    let tail = lines[max_lines - 1..].join(" ");
                    lines.truncate(max_lines);
                    lines[max_lines - 1] = truncate_ellipsis_px(&tail, base_px, fstyle, layer.w.max(16));
                }
                let block_h = lh + (lines.len().saturating_sub(1) as i32) * step;
                let start_y = if layer.h > block_h { layer.y + (layer.h - block_h) / 2 } else { layer.y };
                for (li, line) in lines.iter().enumerate() {
                    let ly = start_y + li as i32 * step;
                    draw_styled_text_fit_px_ex(canvas, layer.x, ly, layer.w, &layer.align, line, base_px, fstyle, fg, out, !has_font_px, txt_stroke);
                }
            } else {
                let start_y = if layer.h > lh { layer.y + (layer.h - lh) / 2 } else { layer.y };
                draw_styled_text_fit_px_ex(canvas, layer.x, start_y, layer.w, &layer.align, &layer.text, base_px, fstyle, fg, out, !has_font_px, txt_stroke);
            }
        }
        "icon3d" | "image" => {
            if let Some(icon) = icon_opt {
                if !layer.bg_top.is_empty() && !layer.bg_bot.is_empty() && !layer.bg_top.eq_ignore_ascii_case(&layer.bg_bot) && bg_alpha > 0.001 {
                    let mut bg_st = base_rect(top, bot, false, false, false);
                    bg_st.stroke_px = 0;
                    bg_st.rim = None;
                    draw_styled_rect(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, &bg_st);
                }
                let scale_mode = layer.effective_image_scale();
                if let Some(sl) = layer.resolve_slice_center(icon.w as i32, icon.h as i32) {
                    let sscale = layer.resolve_slice_scale(icon.w as i32, icon.h as i32);
                    composite_9slice_rect(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, sl, sscale, eff_opacity);
                } else if !layer.blend_mode.is_empty() {
                    composite_icon_rect_blended(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, eff_opacity, &layer.blend_mode);
                } else if layer.kind == "image" && (layer.image_path.is_some() || layer.image_b64.is_some()) {
                    match scale_mode {
                        "stretch" => composite_image_stretch(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, eff_opacity),
                        "tile" => composite_image_tile(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, eff_opacity),
                        _ => {
                            let cover = scale_mode == "crop";
                            let ring = if !layer.stroke_none && stroke > 0 && !layer.border.is_empty() && (layer.radius_explicit || layer.clip_children) {
                                Some((border, stroke))
                            } else {
                                None
                            };
                            let sh = if layer.shadow && !cover { 0.34 } else { 0.0 };
                            let clip_rad = if cover && layer.radius_explicit { layer.radius_px as i32 } else { 0 };
                            composite_image_box(
                                canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon,
                                cover, clip_rad, ring, eff_opacity, sh, layer.blur_px,
                            );
                        }
                    }
                } else {
                    let sh = if layer.shadow && layer.image_path.is_none() { theme.shadow_alpha } else { 0.0 };
                    composite_icon_rect(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, 1.0, 0.0, 0.0, sh, 0.02);
                }
            }
        }
        "icon2d" => {
            let r = (layer.w.min(layer.h) / 2 - 2).clamp(8, 128);
            let name = if layer.icon.is_empty() { layer.text.as_str() } else { layer.icon.as_str() };
            let out = if layer.border.is_empty() { [10, 12, 18] } else { border };
            draw_vector_icon(canvas, name, layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y, r, fg, out);
        }
        "slot" => {
            // Inventory / hotbar item slot: rarity border, radial glow, live 3D or 2D icon, hotkey & quantity, optional cooldown sweep
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, false, true, layer.state == "active");
            st.border = accent;
            st.stroke_px = stroke.max(3);
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            if let Some(icon) = icon_opt {
                composite_icon_rect(canvas, layer.x + 4, layer.y + 4 + bob_y, layer.w - 8, layer.h - 8, icon, 0.96, 0.0, 0.0, 0.42, 0.08);
            } else if !layer.icon.is_empty() {
                let has_lbl = !layer.text.is_empty();
                let ir = if has_lbl && layer.w > layer.h * 2 {
                    (layer.h / 3).clamp(8, 22)
                } else {
                    (layer.w.min(layer.h) / 3).clamp(10, 40)
                };
                let (icx, icy) = if has_lbl && layer.w > layer.h * 2 {
                    // Wide horizontal slot bar: icon on right side so it never overlaps left text!
                    (layer.x + layer.w - ir - 14, layer.y + layer.h / 2 + bob_y)
                } else if has_lbl {
                    // Square/tall slot: icon centered cleanly below top label!
                    (layer.x + layer.w / 2, layer.y + layer.h * 58 / 100 + bob_y)
                } else {
                    (layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y)
                };
                draw_vector_icon(canvas, &layer.icon, icx, icy, ir, fg, [10, 12, 18]);
            }
            // Cooldown overlay when extra starts with "CD:" (numeric 0..1 fraction OR text like "CD:4.2s")
            let mut cd_text_fallback: Option<&str> = None;
            if let Some(cd_s) = layer.extra.strip_prefix("CD:").or_else(|| layer.extra.strip_prefix("cd:")) {
                let trimmed = cd_s.trim();
                if let Ok(frac) = trimmed.parse::<f32>() {
                    let f = frac.clamp(0.0, 1.0);
                    let fh = ((layer.h - 6) as f32 * f).round() as i32;
                    let cy = layer.y + layer.h - fh - 3;
                    canvas.fill_rect_alpha(layer.x + 3, cy, layer.w - 6, fh, [2, 6, 16], 0.74);
                    canvas.fill_rect(layer.x + 3, cy, layer.w - 6, 2, accent);
                    let lbl = format!("{}%", (f * 100.0).round() as i32);
                    let cd_px = scale_to_px(2);
                    let lw = styled_text_width_px(&lbl, cd_px, fstyle);
                    draw_styled_text_px(canvas, layer.x + (layer.w - lw) / 2, y0_center_px(layer.y, layer.h, cd_px, fstyle), &lbl, cd_px, fstyle, [255, 255, 255], [4, 8, 16]);
                } else if !trimmed.is_empty() {
                    cd_text_fallback = Some(trimmed);
                }
            }
            let slot_px = if has_font_px { base_px } else { scale_to_px(2) };
            if !layer.text.is_empty() {
                let ty = if layer.w > layer.h * 2 {
                    y0_center_px(layer.y, layer.h, slot_px, fstyle)
                } else {
                    layer.y + 6
                };
                draw_styled_text_px(canvas, layer.x + 8, ty, &layer.text, slot_px, fstyle, fg, [8, 10, 16]);
            }
            let qty = if !layer.sub_text.is_empty() {
                layer.sub_text.as_str()
            } else if let Some(ct) = cd_text_fallback {
                ct
            } else if !layer.extra.starts_with("CD:") && !layer.extra.starts_with("cd:") {
                layer.extra.as_str()
            } else {
                ""
            };
            if !qty.is_empty() {
                let qw = styled_text_width_px(qty, slot_px, fstyle);
                let qh = text_visual_h_px(slot_px, fstyle);
                let qx = if layer.w > layer.h * 2 && !layer.icon.is_empty() {
                    layer.x + layer.w - qw - (layer.h / 2) - 24
                } else {
                    layer.x + layer.w - qw - 8
                };
                let qy = if layer.w > layer.h * 2 {
                    y0_center_px(layer.y, layer.h, slot_px, fstyle)
                } else {
                    layer.y + layer.h - qh - 6
                };
                draw_styled_text_px(canvas, qx, qy, qty, slot_px, fstyle, fg, [6, 8, 14]);
            }
        }
        "input" => {
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &base_rect(top, bot, false, false, false));
            let mut tx = layer.x + 12;
            if !layer.icon.is_empty() {
                let ir = (layer.h / 4).clamp(7, 13);
                draw_vector_icon(canvas, &layer.icon, tx + ir, layer.y + layer.h / 2, ir, accent, [8, 10, 16]);
                tx += ir * 2 + 10;
            }
            let is_placeholder = layer.text.is_empty() && !layer.extra.is_empty();
            let shown = if is_placeholder { &layer.extra } else { &layer.text };
            let tcol = if is_placeholder { lerp_rgb(fg, [100, 115, 135], 0.55) } else { fg };
            let ipx = if has_font_px { base_px } else { scale_to_px(sc.min((layer.h / 12).max(2))) };
            let avail_w = (layer.x + layer.w - tx - 10).max(16);
            let fit_txt = truncate_ellipsis_px(shown, ipx, fstyle, avail_w);
            draw_styled_text_px(canvas, tx, y0_center_px(layer.y, layer.h, ipx, fstyle), &fit_txt, ipx, fstyle, tcol, [8, 10, 16]);
        }
        "toggle" => {
            let on = layer.value >= 0.5;
            let track_h = (layer.h - 4).clamp(18, 40);
            let track_w = (track_h * 2).min(layer.w);
            let tx = layer.x + layer.w - track_w;
            let ty = layer.y + (layer.h - track_h) / 2;
            let fill = if on { accent } else { [48, 58, 76] };
            let st = RectStyle {
                top: fill, bot: lerp_rgb(fill, [0, 0, 0], 0.25), border, corner: accent,
                cut: 0, radius: track_h / 2, stroke_px: 2, skew_px: 0, pattern: "", anim_t,
                show_glow: on, glossy: true, opacity: eff_opacity, fill_opacity: 1.0, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false, lip: None, rim: None,
            };
            draw_styled_rect(canvas, tx, ty, track_w, track_h, &st);
            let kr = (track_h / 2 - 4).max(5);
            let kcx = if on { tx + track_w - kr - 4 } else { tx + kr + 4 };
            let kcy = ty + track_h / 2;
            for dy in -kr..=kr {
                for dx in -kr..=kr {
                    if dx * dx + dy * dy <= kr * kr {
                        canvas.put(kcx + dx, kcy + dy, [248, 250, 255]);
                    }
                }
            }
            if !layer.text.is_empty() {
                let tpx = if has_font_px { base_px } else { scale_to_px(sc.min(3)) };
                draw_styled_text_px(canvas, layer.x, y0_center_px(layer.y, layer.h, tpx, fstyle), &layer.text, tpx, fstyle, fg, [8, 10, 16]);
            }
        }
        "slider" => {
            let track_h = 10.min(layer.h / 2).max(6);
            let lpx = if has_font_px { base_px } else { scale_to_px(sc.min(2)) };
            let lh = if layer.text.is_empty() { 0 } else { text_visual_h_px(lpx, fstyle) };
            let gap = if layer.text.is_empty() { 0 } else { 6 };
            let total_h = lh + gap + track_h;
            let top_y = layer.y + ((layer.h - total_h) / 2).max(0);
            let ty = if layer.text.is_empty() {
                layer.y + (layer.h - track_h) / 2
            } else {
                (top_y + lh + gap).min(layer.y + layer.h - track_h - 2)
            };
            let st_bg = RectStyle {
                top: [20, 28, 42], bot: [12, 18, 28], border, corner: accent,
                cut: 0, radius: track_h / 2, stroke_px: 1, skew_px: 0, pattern: "", anim_t,
                show_glow: false, glossy: false, opacity: eff_opacity, fill_opacity: 1.0, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false, lip: None, rim: None,
            };
            draw_styled_rect(canvas, layer.x, ty, layer.w, track_h, &st_bg);
            let fw = ((layer.w as f32) * layer.value.clamp(0.0, 1.0)).round() as i32;
            if fw > 4 {
                let st_f = RectStyle { top: lerp_rgb(accent, [255, 255, 255], 0.2), bot: accent, ..st_bg };
                draw_styled_rect(canvas, layer.x, ty, fw, track_h, &st_f);
            }
            let kx = layer.x + fw.clamp(8, (layer.w - 8).max(8));
            let ky = ty + track_h / 2;
            let kr = (track_h + 2).clamp(7, 13);
            for dy in -kr..=kr {
                for dx in -kr..=kr {
                    let d = (dx as f32).hypot(dy as f32);
                    if d <= kr as f32 {
                        let col = if d > kr as f32 - 2.2 { accent } else { [255, 255, 255] };
                        canvas.put(kx + dx, ky + dy, col);
                    }
                }
            }
            if !layer.text.is_empty() {
                draw_styled_text_fit_px(canvas, layer.x, top_y, layer.w, "left", &layer.text, lpx, fstyle, fg, [8, 10, 16], !has_font_px);
            }
        }
        "tooltip" | "dialogue" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, false, true, layer.kind == "dialogue");
            st.border = if !layer.border.is_empty() { border } else { accent };
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            if !layer.sub_text.is_empty() {
                // Speaker nameplate or rarity tag at top
                let tag_px = scale_to_px(2);
                let tag_w = styled_text_width_px(&layer.sub_text, tag_px, fstyle) + 22;
                let tag_st = RectStyle {
                    top: accent, bot: lerp_rgb(accent, [0, 0, 0], 0.25), border: [16, 18, 26], corner: accent,
                    cut: 0, radius: 6, stroke_px: 2, skew_px: 0, pattern: "", anim_t,
                    show_glow: false, glossy: true, opacity: eff_opacity, fill_opacity: 1.0, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false, lip: None, rim: None,
                };
                draw_styled_rect(canvas, layer.x + 14, layer.y - 16, tag_w, 28, &tag_st);
                draw_styled_text_px(canvas, layer.x + 25, y0_center_px(layer.y - 16, 28, tag_px, fstyle), &layer.sub_text, tag_px, fstyle, [255, 255, 255], [10, 12, 16]);
            }
            let tpx = if has_font_px { base_px } else { scale_to_px(sc.min(3)) };
            let lh = text_visual_h_px(tpx, fstyle);
            let step = (lh as f32 * 1.32).round().max(lh as f32 + 4.0) as i32;
            let max_w = (layer.w - 32).max(48);
            let mut wrapped = wrap_text_lines_px(&layer.text, tpx, fstyle, max_w);
            let max_lines = (((layer.h - 24 - lh).max(0)) / step.max(1) + 1).max(1) as usize;
            if wrapped.len() > max_lines {
                let tail = wrapped[max_lines - 1..].join(" ");
                wrapped.truncate(max_lines);
                wrapped[max_lines - 1] = truncate_ellipsis_px(&tail, tpx, fstyle, max_w);
            }
            for (li, line) in wrapped.iter().enumerate() {
                let ly = layer.y + 18 + li as i32 * step;
                if ly + lh > layer.y + layer.h - 4 { break; }
                let shown = truncate_ellipsis_px(line, tpx, fstyle, max_w);
                draw_styled_text_px(canvas, layer.x + 16, ly, &shown, tpx, fstyle, fg, [8, 10, 16]);
            }
        }
        "minimap" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let rad = if layer.radius_px > 0 { layer.radius_px as i32 } else { layer.w.min(layer.h) / 2 };
            let mut st = base_rect(top, bot, false, false, false);
            st.radius = rad;
            st.pattern = if layer.pattern.is_empty() { "grid" } else { &layer.pattern };
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            let (cx, cy) = (layer.x + layer.w / 2, layer.y + layer.h / 2);
            // Radar sweep cone + player marker
            let ang = anim_t * std::f32::consts::TAU;
            let r = (layer.w.min(layer.h) / 2 - 8).max(12);
            let sx = cx + (ang.sin() * r as f32) as i32;
            let sy = cy - (ang.cos() * r as f32) as i32;
            canvas.draw_line(cx, cy, sx, sy, 2.5, accent, 0.75);
            draw_vector_icon(canvas, "play", cx, cy, 8, accent, [8, 12, 18]);
            draw_styled_text_px(canvas, cx - 5, layer.y + 6, "N", scale_to_px(2), fstyle, fg, [6, 8, 14]);
        }
        "skill_node" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, true, layer.state == "active", false);
            st.radius = if layer.radius_px > 0 { layer.radius_px as i32 } else { layer.w.min(layer.h) / 2 };
            st.border = accent;
            st.stroke_px = stroke.max(3);
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            if let Some(icon) = icon_opt {
                composite_icon_rect(canvas, layer.x + 6, layer.y + 6, layer.w - 12, layer.h - 12, icon, 0.9, 0.0, 0.0, 0.3, 0.05);
            } else if !layer.icon.is_empty() {
                draw_vector_icon(canvas, &layer.icon, layer.x + layer.w / 2, layer.y + layer.h / 2, (layer.w.min(layer.h) / 3).clamp(8, 28), fg, [10, 12, 18]);
            }
            if !layer.text.is_empty() {
                let spx = if has_font_px { base_px } else { scale_to_px(2) };
                let tw = styled_text_width_px(&layer.text, spx, fstyle);
                draw_styled_text_px(canvas, layer.x + (layer.w - tw) / 2, layer.y + layer.h + 4, &layer.text, spx, fstyle, fg, [8, 10, 16]);
            }
        }
        "path" => {
            let d = if !layer.path_data.is_empty() { layer.path_data.as_str() } else { layer.text.as_str() };
            if !d.is_empty() && !invisible {
                let st_opt = if !layer.stroke_none && layer.stroke_px > 0 && !layer.border.is_empty() { Some(border) } else { None };
                super::ttf::draw_vector_path(
                    canvas, layer.x, layer.y + bob_y, layer.w, layer.h, d, layer.viewbox,
                    top, bot, layer.grad_angle, st_opt, layer.stroke_px as f32,
                    glow_rgb, glow_rad as f32, glow_alpha, eff_opacity,
                );
            }
        }
        _ => {}
    }
}
