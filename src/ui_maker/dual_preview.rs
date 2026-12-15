// Dual-Viewport Roblox UI Previewer (Desktop 1920x1080 + Mobile 844x390) with Roblox TopBar Chrome & Collision Overlays

use serde_json::{json, Value};

use crate::textures::encode_png;

use super::audit::{audit_ui_safe_areas, audit_ui_spec};
use super::draw::Canvas;
use super::font::draw_styled_text_px;
use super::layout::resolve_retained_layouts;
use super::types::UiGridSpec;
use super::{compute_ui_dimensions, render_ui_grid_rgba};

/// Clone `spec` adapted proportionally + responsively to target `(tw, th)` viewport.
pub fn adapt_spec_to_viewport(spec: &UiGridSpec, tw: u32, th: u32, format_name: &str) -> UiGridSpec {
    let (ow, oh) = compute_ui_dimensions(spec);
    let sx = tw as f32 / ow.max(1) as f32;
    let sy = th as f32 / oh.max(1) as f32;
    let sc = sx.min(sy);

    let mut out = spec.clone();
    out.canvas_w = Some(tw);
    out.canvas_h = Some(th);
    out.format = Some(format_name.to_string());

    for l in &mut out.layers {
        l.x = (l.x as f32 * sx).round() as i32;
        l.y = (l.y as f32 * sy).round() as i32;
        l.w = ((l.w as f32 * sx).round() as i32).max(8);
        l.h = ((l.h as f32 * sy).round() as i32).max(8);
        if l.font_px > 0.5 {
            l.font_px = (l.font_px * sc).clamp(8.0, 120.0);
        }
        l.radius_px = (l.radius_px as f32 * sc).round().max(0.0) as u32;
        l.layout_gap = (l.layout_gap as f32 * sc).round().max(0.0) as u32;
        l.layout_pad = (l.layout_pad as f32 * sc).round().max(0.0) as u32;
    }
    resolve_retained_layouts(&mut out);
    out
}

fn fill_pill_alpha(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: i32, rgb: [u8; 3], a: f32) {
    let rad = r.min(w / 2).min(h / 2).max(1) as f32;
    for py in y..(y + h) {
        let dy = if (py - y) < rad as i32 {
            (y as f32 + rad) - (py as f32 + 0.5)
        } else if (py - y) >= h - rad as i32 {
            (py as f32 + 0.5) - ((y + h) as f32 - rad)
        } else {
            0.0
        };
        for px in x..(x + w) {
            let dx = if (px - x) < rad as i32 {
                (x as f32 + rad) - (px as f32 + 0.5)
            } else if (px - x) >= w - rad as i32 {
                (px as f32 + 0.5) - ((x + w) as f32 - rad)
            } else {
                0.0
            };
            if dx * dx + dy * dy <= rad * rad {
                c.blend(px, py, rgb, a);
            }
        }
    }
}

/// Draw Roblox TopBar chrome (58px desktop / 44px mobile) + collision highlights directly onto RGBA buffer.
fn overlay_roblox_topbar_and_issues(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    topbar_h: i32,
    issue_rects: &[[i32; 4]],
) {
    let mut canvas = Canvas { w: w as usize, h: h as usize, px: rgba.to_vec(), clip: None };
    let cw = w as i32;

    // 1. Translucent TopBar safe-zone guide strip + dashed bottom boundary
    canvas.fill_rect_alpha(0, 0, cw, topbar_h, [12, 16, 26], 0.38);
    for x in (0..cw).step_by(12) {
        canvas.fill_rect_alpha(x, topbar_h - 2, 7.min(cw - x), 2, [250, 204, 21], 0.85);
    }

    // 2. Authentic Roblox TopBar Left Pills (Roblox Menu + Chat/Unibar cluster)
    let pill_h = (topbar_h - 14).clamp(24, 40);
    let pill_y = (topbar_h - pill_h) / 2;
    let pill_r = pill_h / 2;
    fill_pill_alpha(&mut canvas, 16, pill_y, pill_h, pill_h, pill_r, [18, 20, 26], 0.90);
    let ic = 16 + pill_h / 2;
    let iy = pill_y + pill_h / 2;
    let ir = (pill_h / 4).max(4);
    canvas.fill_rect_alpha(ic - ir, iy - ir, ir * 2, ir * 2, [242, 245, 250], 0.95);
    canvas.fill_rect_alpha(ic - ir / 3, iy - ir / 3, (ir * 2 / 3).max(2), (ir * 2 / 3).max(2), [18, 20, 26], 0.95);

    let chat_x = 16 + pill_h + 10;
    let chat_w = pill_h * 3 + 12;
    fill_pill_alpha(&mut canvas, chat_x, pill_y, chat_w, pill_h, pill_r, [18, 20, 26], 0.86);
    draw_styled_text_px(
        &mut canvas,
        chat_x + 12,
        pill_y + (pill_h - 14) / 2,
        "CHAT  ...",
        13.0,
        "clean",
        [226, 232, 240],
        [8, 10, 14],
    );

    // Top-right Roblox quick-bar pill
    let rw = pill_h * 2 + 16;
    let rx = (cw - rw - 16).max(chat_x + chat_w + 16);
    fill_pill_alpha(&mut canvas, rx, pill_y, rw, pill_h, pill_r, [18, 20, 26], 0.82);
    draw_styled_text_px(
        &mut canvas,
        rx + 12,
        pill_y + (pill_h - 14) / 2,
        "RBX",
        13.0,
        "clean",
        [203, 213, 225],
        [8, 10, 14],
    );

    // 3. Draw bright red warning borders around any TopBar collision / overlap rects
    for r in issue_rects {
        let [x, y, rw, rh] = *r;
        if rw <= 0 || rh <= 0 { continue; }
        canvas.fill_rect_alpha(x, y, rw, rh, [239, 68, 68], 0.22);
        canvas.fill_rect_alpha(x, y, rw, 3, [248, 113, 113], 0.95);
        canvas.fill_rect_alpha(x, y + rh - 3, rw, 3, [248, 113, 113], 0.95);
        canvas.fill_rect_alpha(x, y, 3, rh, [248, 113, 113], 0.95);
        canvas.fill_rect_alpha(x + rw - 3, y, 3, rh, [248, 113, 113], 0.95);
    }

    rgba.copy_from_slice(&canvas.px);
}

fn downsample_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let fy = (y as f32 + 0.5) * (sh as f32 / dh as f32) - 0.5;
        let y0 = (fy.floor() as i32).clamp(0, sh as i32 - 1) as u32;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..dw {
            let fx = (x as f32 + 0.5) * (sw as f32 / dw as f32) - 0.5;
            let x0 = (fx.floor() as i32).clamp(0, sw as i32 - 1) as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            let i00 = ((y0 * sw + x0) * 4) as usize;
            let i10 = ((y0 * sw + x1) * 4) as usize;
            let i01 = ((y1 * sw + x0) * 4) as usize;
            let i11 = ((y1 * sw + x1) * 4) as usize;
            let di = ((y * dw + x) * 4) as usize;
            for c in 0..4 {
                let top = src[i00 + c] as f32 * (1.0 - tx) + src[i10 + c] as f32 * tx;
                let bot = src[i01 + c] as f32 * (1.0 - tx) + src[i11 + c] as f32 * tx;
                dst[di + c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    dst
}

fn blit_rgba(dst: &mut Canvas, src: &[u8], sw: u32, sh: u32, dx: i32, dy: i32) {
    let dw = dst.w as i32;
    let dh = dst.h as i32;
    for y in 0..sh as i32 {
        let ty = dy + y;
        if ty < 0 || ty >= dh { continue; }
        for x in 0..sw as i32 {
            let tx = dx + x;
            if tx < 0 || tx >= dw { continue; }
            let si = ((y as u32 * sw + x as u32) * 4) as usize;
            let di = ((ty as usize * dst.w + tx as usize) * 4) as usize;
            dst.px[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

fn collect_issue_rects(audit: &Value, safe_issues: &[super::audit::UiAuditIssue]) -> Vec<[i32; 4]> {
    let mut rects = Vec::new();
    for sa in safe_issues {
        rects.push(sa.rect);
    }
    if let Some(arr) = audit.get("issues").and_then(|v| v.as_array()) {
        for it in arr {
            if let Some(r) = it.get("rect").and_then(|v| v.as_array()) {
                if r.len() == 4 {
                    rects.push([
                        r[0].as_i64().unwrap_or(0) as i32,
                        r[1].as_i64().unwrap_or(0) as i32,
                        r[2].as_i64().unwrap_or(0) as i32,
                        r[3].as_i64().unwrap_or(0) as i32,
                    ]);
                }
            }
        }
    }
    rects
}

/// Render Desktop (1920x1080) + Mobile Landscape (844x390) dual preview sheet with Roblox TopBar chrome
/// and return `(png_bytes, dual_audit_report_json)`.
pub fn render_dual_roblox_preview_png(spec: &UiGridSpec) -> (Vec<u8>, Value) {
    // 1. Desktop 1920x1080 render + Roblox TopBar (58px) audit
    let desk_spec = adapt_spec_to_viewport(spec, 1920, 1080, "desktop_16_9");
    let desk_audit = audit_ui_spec(&desk_spec);
    let desk_safe = audit_ui_safe_areas(&desk_spec, "roblox");
    let desk_rects = collect_issue_rects(&desk_audit, &desk_safe);
    let (dw_full, dh_full, mut desk_rgba) = render_ui_grid_rgba(&desk_spec);
    overlay_roblox_topbar_and_issues(&mut desk_rgba, dw_full, dh_full, 58, &desk_rects);

    // 2. Mobile Landscape 844x390 render + Roblox + Mobile Safe-Area (44px top) audit
    let mob_spec = adapt_spec_to_viewport(spec, 844, 390, "mobile_landscape");
    let mob_audit = audit_ui_spec(&mob_spec);
    let mob_safe = audit_ui_safe_areas(&mob_spec, "roblox,mobile");
    let mob_rects = collect_issue_rects(&mob_audit, &mob_safe);
    let (mw, mh, mut mob_rgba) = render_ui_grid_rgba(&mob_spec);
    overlay_roblox_topbar_and_issues(&mut mob_rgba, mw, mh, 44, &mob_rects);

    // 3. Compose clean labeled contact sheet: Desktop (scaled 960x540) on top + Mobile (native 844x390) below
    let desk_thumb_w = 960u32;
    let desk_thumb_h = 540u32;
    let desk_thumb = downsample_bilinear(&desk_rgba, dw_full, dh_full, desk_thumb_w, desk_thumb_h);

    let pad = 20i32;
    let hdr_h = 34i32;
    let sheet_w = desk_thumb_w as i32 + pad * 2;
    let sheet_h = pad + hdr_h + desk_thumb_h as i32 + pad + hdr_h + mh as i32 + pad;
    let mut sheet = Canvas::new(sheet_w as usize, sheet_h as usize, [11, 15, 24]);

    let d_issues = desk_audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize + desk_safe.len();
    let m_issues = mob_audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize + mob_safe.len();

    let d_hdr = format!(
        "DESKTOP 1920x1080 + ROBLOX TOPBAR (58px)  |  {}",
        if d_issues == 0 { "PASS (0 issues)".into() } else { format!("{} ISSUE(S) DETECTED", d_issues) }
    );
    let d_col = if d_issues == 0 { [74, 222, 128] } else { [248, 113, 113] };
    sheet.fill_rect(pad, pad, desk_thumb_w as i32, hdr_h, [20, 27, 42]);
    draw_styled_text_px(&mut sheet, pad + 12, pad + 8, &d_hdr, 16.0, "clean", d_col, [6, 8, 12]);
    blit_rgba(&mut sheet, &desk_thumb, desk_thumb_w, desk_thumb_h, pad, pad + hdr_h);

    let my0 = pad + hdr_h + desk_thumb_h as i32 + pad;
    let mx0 = (sheet_w - mw as i32) / 2;
    let m_hdr = format!(
        "MOBILE 844x390 + ROBLOX TOPBAR (44px)  |  {}",
        if m_issues == 0 { "PASS (0 issues)".into() } else { format!("{} ISSUE(S) DETECTED", m_issues) }
    );
    let m_col = if m_issues == 0 { [74, 222, 128] } else { [248, 113, 113] };
    sheet.fill_rect(mx0, my0, mw as i32, hdr_h, [20, 27, 42]);
    draw_styled_text_px(&mut sheet, mx0 + 12, my0 + 8, &m_hdr, 16.0, "clean", m_col, [6, 8, 12]);
    blit_rgba(&mut sheet, &mob_rgba, mw, mh, mx0, my0 + hdr_h);

    let png = encode_png(sheet_w as u32, sheet_h as u32, &sheet.px);
    let report = json!({
        "pass": d_issues == 0 && m_issues == 0,
        "desktop": {
            "viewport": [1920, 1080],
            "topbar_px": 58,
            "issue_count": d_issues,
            "audit": desk_audit,
            "topbar_collisions": desk_safe
        },
        "mobile": {
            "viewport": [844, 390],
            "topbar_px": 44,
            "issue_count": m_issues,
            "audit": mob_audit,
            "topbar_collisions": mob_safe
        }
    });
    (png, report)
}
