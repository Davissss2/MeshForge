// Pure-Rust Freeform UI Layer & Rich Game Widget Renderer
// Supports: panel, button, bar, radial, divider, badge, text, icon3d, image,
//           icon2d, slot, input, toggle, slider, tooltip, dialogue, minimap, skill_node

use crate::textures::hex_to_rgb;

use super::draw::{
    composite_9slice_rect, composite_icon_rect, draw_bevel_button, draw_styled_rect,
    y0_center_styled, Canvas, RectStyle, RenderedIcon,
};
use super::font::{draw_styled_text, draw_styled_text_fit, styled_text_width};
use super::fx::{draw_soft_shadow, lerp_rgb};
use super::icons2d::draw_vector_icon;
use super::types::{UiLayer, UiTheme};

fn draw_radial_gauge(
    canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32,
    val: f32, track: [u8; 3], accent: [u8; 3], fg: [u8; 3], label: &str, sc: i32, font_style: &str,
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
        let tw = styled_text_width(label, sc, font_style);
        draw_styled_text(canvas, x0 + (rw - tw) / 2, y0_center_styled(y0, rh, sc, font_style), label, sc, font_style, fg, [6, 8, 14]);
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
    if layer.shadow_blur > 0 && layer.skew_px == 0 {
        draw_soft_shadow(canvas, layer.x + 2, layer.y + 6, layer.w, layer.h, layer.radius_px as i32, layer.shadow_blur as i32, 0.44 * layer.opacity.clamp(0.1, 1.0));
    } else if layer.skew_px != 0 {
        let st = RectStyle {
            top: [4, 8, 4], bot: [4, 8, 4], border: [4, 8, 4], corner: [4, 8, 4],
            cut: 0, radius: 0, stroke_px: 2, skew_px: layer.skew_px, pattern: "", anim_t,
            show_glow: false, glossy: false, opacity: 0.45, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false,
        };
        draw_styled_rect(canvas, layer.x + 5, layer.y + 6, layer.w, layer.h, &st);
    } else if layer.radius_px == 0 {
        canvas.fill_rect_alpha(layer.x + 4, layer.y + 6, layer.w, layer.h, [0, 0, 0], 0.36 * layer.opacity.clamp(0.1, 1.0));
    } else {
        draw_soft_shadow(canvas, layer.x + 2, layer.y + 5, layer.w, layer.h, layer.radius_px as i32, 6, 0.32 * layer.opacity.clamp(0.1, 1.0));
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

pub(super) fn draw_freeform_layer(
    canvas: &mut Canvas, layer: &UiLayer, icon_opt: Option<&RenderedIcon>, theme: &UiTheme, anim_t: f32,
) {
    if !layer.visible || layer.w <= 0 || layer.h <= 0 { return; }
    let fg = if layer.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&layer.fg) };
    let raw_top = if layer.bg_top.is_empty() { hex_to_rgb(&theme.card_bg_top) } else { hex_to_rgb(&layer.bg_top) };
    let raw_bot = if layer.bg_bot.is_empty() { hex_to_rgb(&theme.card_bg_bot) } else { hex_to_rgb(&layer.bg_bot) };
    let (top, bot, state_alpha) = apply_state_tint(raw_top, raw_bot, &layer.state);
    let border = if layer.border.is_empty() { hex_to_rgb(&theme.card_border) } else { hex_to_rgb(&layer.border) };
    let accent = if layer.accent.is_empty() { border } else { hex_to_rgb(&layer.accent) };
    let sc = layer.font_scale.clamp(1, 6) as i32;
    let stroke = if layer.stroke_px > 0 { layer.stroke_px as i32 } else { 2 };
    let phase = (anim_t * std::f32::consts::TAU).sin();
    let bob_y = if layer.anim == "bob" { (phase * 4.5).round() as i32 } else { 0 };
    let pulse = if layer.anim == "pulse" { (phase * 0.5 + 0.5) * 0.14 } else { 0.0 };
    let invisible = layer.opacity <= 0.001;
    let eff_opacity = if invisible { 0.0 } else { (layer.opacity.clamp(0.05, 1.0) * state_alpha).clamp(0.05, 1.0) };
    let fstyle = layer.font_path.as_deref().unwrap_or(layer.font_style.as_str());
    let shine = layer.anim == "shine";

    let base_rect = |t_c: [u8; 3], b_c: [u8; 3], glossy: bool, glow: bool, brackets: bool| RectStyle {
        top: t_c, bot: b_c, border, corner: accent,
        cut: layer.cut_px as i32, radius: layer.radius_px as i32, stroke_px: stroke,
        skew_px: layer.skew_px, pattern: &layer.pattern, anim_t, show_glow: glow,
        glossy, opacity: eff_opacity, blur_px: layer.blur_px, grad_angle: layer.grad_angle,
        shine, brackets,
    };

    match layer.kind.as_str() {
        "panel" => {
            let has_img = icon_opt.is_some() && (layer.image_path.is_some() || layer.image_b64.is_some());
            if let (true, Some(icon)) = (has_img, icon_opt) {
                if let Some(sl) = layer.slice_center {
                    composite_9slice_rect(canvas, layer.x, layer.y, layer.w, layer.h, icon, sl, eff_opacity.max(0.01));
                } else {
                    composite_icon_rect(canvas, layer.x, layer.y, layer.w, layer.h, icon, 1.0, 0.0, 0.0, 0.0, 0.0);
                }
            } else if !invisible {
                draw_layer_shadow(canvas, layer, anim_t);
                let glow_box = theme.show_glow || layer.id.starts_with("ibox_");
                draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &base_rect(top, bot, false, glow_box, layer.extra == "brackets"));
                if layer.id.starts_with("ibox_") {
                    let (cx, cy) = (layer.x + layer.w / 2, layer.y + layer.h / 2);
                    let mr = (layer.w.min(layer.h) as f32 * 0.44).max(8.0);
                    for ly in 4..(layer.h - 4) {
                        for lx in 4..(layer.w - 4) {
                            let d = ((layer.x + lx - cx) as f32).hypot((layer.y + ly - cy) as f32) / mr;
                            if d < 1.0 {
                                canvas.blend(layer.x + lx, layer.y + ly, [215, 255, 220], (1.0 - d).powf(1.8) * 0.42);
                            }
                        }
                    }
                }
            }
            if !layer.icon.is_empty() {
                let ir = (layer.h / 3).clamp(8, 20);
                draw_vector_icon(canvas, &layer.icon, layer.x + 14 + ir, layer.y + 14 + ir, ir, accent, [10, 12, 18]);
            }
            if !layer.text.is_empty() {
                let ix_off = if layer.icon.is_empty() { 0 } else { (layer.h / 3).clamp(8, 20) * 2 + 12 };
                let lines: Vec<&str> = layer.text.split('\n').collect();
                let line_step = (super::font::ttf_px_h(sc) * 1.24).round() as i32;
                let pad_x = if layer.skew_px != 0 { 22 } else { 20 };
                let single_bar = lines.len() == 1 && (layer.skew_px != 0 || layer.h <= 108);
                for (li, line) in lines.iter().enumerate() {
                    let ly = if single_bar {
                        y0_center_styled(layer.y, layer.h, sc, fstyle)
                    } else {
                        layer.y + 18 + li as i32 * line_step
                    };
                    let tw = styled_text_width(line, sc, fstyle);
                    let lx = align_x(layer.x + ix_off, layer.w - ix_off, tw, pad_x, &layer.align, false);
                    draw_styled_text(canvas, lx, ly, line, sc, fstyle, fg, [12, 8, 6]);
                }
            }
            if !layer.sub_text.is_empty() {
                let ssc = (sc - 1).max(2);
                let sw = styled_text_width(&layer.sub_text, ssc, fstyle);
                draw_styled_text(canvas, layer.x + layer.w - sw - 14, layer.y + 12, &layer.sub_text, ssc, fstyle, fg, [10, 8, 6]);
            }
        }
        "button" => {
            let btop = if pulse > 0.001 { lerp_rgb(top, [255, 255, 255], pulse) } else { top };
            let bbot = if pulse > 0.001 { lerp_rgb(bot, [255, 255, 255], pulse * 0.5) } else { bot };
            let press_dy = if layer.state == "pressed" { 2 } else { 0 };
            let has_img = icon_opt.is_some() && (layer.image_path.is_some() || layer.image_b64.is_some());
            if let (true, Some(icon)) = (has_img, icon_opt) {
                if let Some(sl) = layer.slice_center {
                    composite_9slice_rect(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, icon, sl, eff_opacity);
                } else {
                    composite_icon_rect(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, icon, 1.0, 0.0, 0.0, 0.0, 0.0);
                }
                if !layer.text.is_empty() {
                    let bsc = if layer.font_scale > 0 { sc.min((layer.h / 11).max(2)) } else { (layer.h / 18).clamp(2, 4) };
                    let tw = styled_text_width(&layer.text, bsc, fstyle);
                    let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                    draw_styled_text(canvas, tx, y0_center_styled(layer.y + press_dy, layer.h, bsc, fstyle), &layer.text, bsc, fstyle, fg, [12, 8, 6]);
                }
                return;
            }
            draw_layer_shadow(canvas, layer, anim_t);
            let use_styled = layer.radius_px > 0 || layer.stroke_px > 2 || !layer.pattern.is_empty()
                || layer.skew_px != 0 || !layer.icon.is_empty() || layer.blur_px > 0 || shine || layer.grad_angle.abs() > 0.5;
            if use_styled {
                draw_styled_rect(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, &base_rect(btop, bbot, true, false, false));
                let bsc = if layer.font_scale > 0 { sc.min((layer.h / 11).max(2)) } else { (layer.h / 18).clamp(2, 4) };
                if let Some(rest) = layer.text.strip_prefix("⏣ ") {
                    let coin_r = (layer.h / 4).clamp(7, 13);
                    let tw = styled_text_width(rest, bsc, fstyle);
                    let sx = layer.x + (layer.w - (coin_r * 2 + 10 + tw)) / 2;
                    draw_robux_coin(canvas, sx + coin_r, layer.y + press_dy + layer.h / 2, coin_r);
                    draw_styled_text(canvas, sx + coin_r * 2 + 10, y0_center_styled(layer.y + press_dy, layer.h, bsc, fstyle), rest, bsc, fstyle, fg, [12, 8, 6]);
                } else if !layer.icon.is_empty() {
                    let ir = (layer.h / 4).clamp(7, 14);
                    let tw = styled_text_width(&layer.text, bsc, fstyle);
                    let gap = if layer.text.is_empty() { 0 } else { 10 };
                    let sx = layer.x + (layer.w - (ir * 2 + gap + tw)) / 2;
                    draw_vector_icon(canvas, &layer.icon, sx + ir, layer.y + press_dy + layer.h / 2, ir, fg, [12, 8, 6]);
                    if !layer.text.is_empty() {
                        draw_styled_text(canvas, sx + ir * 2 + gap, y0_center_styled(layer.y + press_dy, layer.h, bsc, fstyle), &layer.text, bsc, fstyle, fg, [12, 8, 6]);
                    }
                } else {
                    let tw = styled_text_width(&layer.text, bsc, fstyle);
                    let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                    draw_styled_text(canvas, tx, y0_center_styled(layer.y + press_dy, layer.h, bsc, fstyle), &layer.text, bsc, fstyle, fg, [12, 8, 6]);
                }
            } else {
                draw_bevel_button(canvas, layer.x, layer.y + press_dy, layer.w, layer.h, btop, bbot, border, &layer.text, fg, fstyle);
            }
        }
        "bar" => {
            let track_top = if layer.bg_top.is_empty() { [24, 18, 16] } else { top };
            let track_bot = if layer.bg_bot.is_empty() { lerp_rgb(track_top, [0, 0, 0], 0.25) } else { bot };
            let bar_rad = layer.radius_px as i32;
            let bar_st = RectStyle {
                top: track_top, bot: track_bot, border, corner: accent,
                cut: layer.cut_px as i32, radius: bar_rad, stroke_px: stroke, skew_px: layer.skew_px,
                pattern: "", anim_t, show_glow: false, glossy: false, opacity: eff_opacity,
                blur_px: 0, grad_angle: 0.0, shine: false, brackets: false,
            };
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &bar_st);
            let inset = (stroke + 1).clamp(2, 4);
            let inner_w = (layer.w - inset * 2).max(0);
            let inner_h = (layer.h - inset * 2).max(2);
            let fill_w = (inner_w as f32 * layer.value.clamp(0.0, 1.0)).round() as i32;
            if fill_w > 2 {
                let fill_st = RectStyle {
                    top: lerp_rgb(accent, [255, 255, 255], 0.22),
                    bot: lerp_rgb(accent, [0, 0, 0], 0.16),
                    border: accent, corner: accent, cut: 0,
                    radius: (bar_rad - inset).max(0), stroke_px: 0, skew_px: layer.skew_px,
                    pattern: "", anim_t, show_glow: false, glossy: true, opacity: eff_opacity,
                    blur_px: 0, grad_angle: 0.0, shine, brackets: false,
                };
                draw_styled_rect(canvas, layer.x + inset, layer.y + inset, fill_w, inner_h, &fill_st);
            }
            if !layer.text.is_empty() {
                let bsc = if layer.font_scale > 0 { sc.min((layer.h / 12).max(1)) } else { (layer.h / 16).clamp(1, 3) };
                let tw = styled_text_width(&layer.text, bsc, fstyle);
                let tx = align_x(layer.x, layer.w, tw, 12, &layer.align, true);
                draw_styled_text(canvas, tx, y0_center_styled(layer.y, layer.h, bsc, fstyle), &layer.text, bsc, fstyle, fg, [8, 6, 4]);
            }
        }
        "radial" => {
            draw_radial_gauge(canvas, layer.x, layer.y, layer.w, layer.h, layer.value, [18, 28, 44], accent, fg, &layer.text, sc, fstyle);
        }
        "divider" => {
            canvas.fill_rect_alpha(layer.x, layer.y, layer.w, layer.h.max(2), border, eff_opacity);
            if layer.h >= 3 {
                canvas.fill_rect_alpha(layer.x, layer.y, layer.w, 1, lerp_rgb(border, [255, 255, 255], 0.4), eff_opacity);
            }
        }
        "badge" => {
            let mut bsc = layer.font_scale.clamp(1, 5) as i32;
            while bsc > 1 && styled_text_width(&layer.text, bsc, fstyle) > layer.w - 16 { bsc -= 1; }
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &base_rect(top, bot, true, false, false));
            let tw = styled_text_width(&layer.text, bsc, fstyle);
            draw_styled_text(canvas, layer.x + (layer.w - tw) / 2, y0_center_styled(layer.y, layer.h, bsc, fstyle), &layer.text, bsc, fstyle, fg, [10, 8, 6]);
        }
        "text" => {
            let out = if layer.accent.is_empty() { [12, 8, 6] } else { accent };
            if layer.text == "✦" {
                let r = (layer.w.min(layer.h) / 2).clamp(12, 34);
                draw_four_point_star(canvas, layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y, r, fg, out);
                return;
            }
            let lines: Vec<&str> = layer.text.split('\n').collect();
            let lh = super::font::text_visual_h(sc, fstyle);
            let step = (lh as f32 * 1.28).round() as i32;
            let block_h = lh + (lines.len().saturating_sub(1) as i32) * step;
            let start_y = if layer.h > block_h { layer.y + (layer.h - block_h) / 2 } else { layer.y };
            for (li, line) in lines.iter().enumerate() {
                let ly = start_y + li as i32 * step;
                draw_styled_text_fit(canvas, layer.x, ly, layer.w, &layer.align, line, sc, fstyle, fg, out);
            }
        }
        "icon3d" | "image" => {
            if let Some(icon) = icon_opt {
                if let Some(sl) = layer.slice_center {
                    composite_9slice_rect(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, sl, eff_opacity);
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
                let ir = (layer.w.min(layer.h) / 3).clamp(10, 42);
                draw_vector_icon(canvas, &layer.icon, layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y, ir, fg, [10, 12, 18]);
            }
            // Cooldown overlay when extra starts with "CD:" (e.g. "CD:0.45")
            if let Some(cd_s) = layer.extra.strip_prefix("CD:").or_else(|| layer.extra.strip_prefix("cd:")) {
                if let Ok(frac) = cd_s.trim().parse::<f32>() {
                    let f = frac.clamp(0.0, 1.0);
                    let fh = ((layer.h - 6) as f32 * f).round() as i32;
                    let cy = layer.y + layer.h - fh - 3;
                    canvas.fill_rect_alpha(layer.x + 3, cy, layer.w - 6, fh, [2, 6, 16], 0.74);
                    canvas.fill_rect(layer.x + 3, cy, layer.w - 6, 2, accent);
                    let lbl = format!("{}%", (f * 100.0).round() as i32);
                    let lw = styled_text_width(&lbl, 2, fstyle);
                    draw_styled_text(canvas, layer.x + (layer.w - lw) / 2, y0_center_styled(layer.y, layer.h, 2, fstyle), &lbl, 2, fstyle, [255, 255, 255], [4, 8, 16]);
                }
            }
            if !layer.text.is_empty() {
                draw_styled_text(canvas, layer.x + 8, layer.y + 6, &layer.text, 2, fstyle, fg, [8, 10, 16]);
            }
            let qty = if !layer.sub_text.is_empty() { layer.sub_text.as_str() } else if !layer.extra.starts_with("CD:") && !layer.extra.starts_with("cd:") { layer.extra.as_str() } else { "" };
            if !qty.is_empty() {
                let qw = styled_text_width(qty, 2, fstyle);
                draw_styled_text(canvas, layer.x + layer.w - qw - 8, layer.y + layer.h - 20, qty, 2, fstyle, accent, [6, 8, 14]);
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
            let isc = sc.min((layer.h / 12).max(2));
            draw_styled_text(canvas, tx, y0_center_styled(layer.y, layer.h, isc, fstyle), shown, isc, fstyle, tcol, [8, 10, 16]);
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
                show_glow: on, glossy: true, opacity: eff_opacity, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false,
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
                draw_styled_text(canvas, layer.x, y0_center_styled(layer.y, layer.h, sc.min(3), fstyle), &layer.text, sc.min(3), fstyle, fg, [8, 10, 16]);
            }
        }
        "slider" => {
            let track_h = 10.min(layer.h / 2).max(6);
            let lsc = sc.min(2);
            let lh = if layer.text.is_empty() { 0 } else { super::font::text_visual_h(lsc, fstyle) };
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
                show_glow: false, glossy: false, opacity: eff_opacity, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false,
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
                draw_styled_text_fit(canvas, layer.x, top_y, layer.w, "left", &layer.text, lsc, fstyle, fg, [8, 10, 16]);
            }
        }
        "tooltip" | "dialogue" => {
            draw_layer_shadow(canvas, layer, anim_t);
            let mut st = base_rect(top, bot, false, true, layer.kind == "dialogue");
            st.border = accent;
            draw_styled_rect(canvas, layer.x, layer.y, layer.w, layer.h, &st);
            if !layer.sub_text.is_empty() {
                // Speaker nameplate or rarity tag at top
                let tag_w = styled_text_width(&layer.sub_text, 2, fstyle) + 22;
                let tag_st = RectStyle {
                    top: accent, bot: lerp_rgb(accent, [0, 0, 0], 0.25), border: [16, 18, 26], corner: accent,
                    cut: 0, radius: 6, stroke_px: 2, skew_px: 0, pattern: "", anim_t,
                    show_glow: false, glossy: true, opacity: eff_opacity, blur_px: 0, grad_angle: 0.0, shine: false, brackets: false,
                };
                draw_styled_rect(canvas, layer.x + 14, layer.y - 16, tag_w, 28, &tag_st);
                draw_styled_text(canvas, layer.x + 25, layer.y - 9, &layer.sub_text, 2, fstyle, [255, 255, 255], [10, 12, 16]);
            }
            let tsc = sc.min(3);
            let max_w = (layer.w - 32).max(48);
            let mut wrapped: Vec<String> = Vec::new();
            for para in layer.text.split('\n') {
                let mut cur = String::new();
                for word in para.split_whitespace() {
                    let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
                    if !cur.is_empty() && styled_text_width(&cand, tsc, fstyle) > max_w {
                        wrapped.push(cur);
                        cur = word.to_string();
                    } else {
                        cur = cand;
                    }
                }
                if !cur.is_empty() { wrapped.push(cur); }
            }
            for (li, line) in wrapped.iter().enumerate() {
                let ly = layer.y + 18 + li as i32 * (7 * tsc + 7);
                if ly + 7 * tsc > layer.y + layer.h - 6 { break; }
                draw_styled_text(canvas, layer.x + 16, ly, line, tsc, fstyle, fg, [8, 10, 16]);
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
            draw_styled_text(canvas, cx - 5, layer.y + 6, "N", 2, fstyle, fg, [6, 8, 14]);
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
                let tw = styled_text_width(&layer.text, 2, fstyle);
                draw_styled_text(canvas, layer.x + (layer.w - tw) / 2, layer.y + layer.h + 4, &layer.text, 2, fstyle, fg, [8, 10, 16]);
            }
        }
        _ => {}
    }
}
