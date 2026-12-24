// Pure-Rust 2D Figma-Style Game UI Canvas & Core Compositor (0 external deps)

use std::collections::HashMap;
use std::sync::Arc;

use meshforge_engine::math::lerp_f32;
use meshforge_engine::textures::hex_to_rgb;

use super::draw_widgets::draw_freeform_layer;
use super::font::{draw_styled_text, text_px_width, ui_glyph_5x7};
use super::fx::{apply_pattern_rgb, apply_shine_rgb, blur_region, draw_corner_brackets, lerp_rgb, sample_gradient};
use super::types::{UiFooterSpec, UiGridSpec, UiHeaderSpec, UiTabBarSpec, UiTheme};

pub(super) struct RenderedIcon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub bbox: Option<(usize, usize, usize, usize)>,
}

impl RenderedIcon {
    pub(super) fn from_rgba(w: u32, h: u32, rgba: Vec<u8>) -> Self {
        let (iw, ih) = (w as usize, h as usize);
        let mut bbox = None;
        if iw > 0 && ih > 0 && rgba.len() >= iw * ih * 4 {
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (iw, ih, 0usize, 0usize);
            for y in 0..ih {
                let row = y * iw;
                for x in 0..iw {
                    if rgba[(row + x) * 4 + 3] > 16 {
                        if x < min_x { min_x = x; }
                        if y < min_y { min_y = y; }
                        if x > max_x { max_x = x; }
                        if y > max_y { max_y = y; }
                    }
                }
            }
            if min_x <= max_x && min_y <= max_y {
                bbox = Some((min_x, min_y, max_x, max_y));
            }
        }
        Self { w, h, rgba, bbox }
    }

    pub(super) fn empty() -> Self {
        Self { w: 1, h: 1, rgba: vec![0, 0, 0, 0], bbox: None }
    }
}

pub(super) struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    pub clip: Option<(i32, i32, i32, i32)>,
}

impl Canvas {
    pub(super) fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        let mut px = vec![0u8; w * h * 4];
        for i in 0..(w * h) {
            let p = i * 4;
            px[p] = bg[0];
            px[p + 1] = bg[1];
            px[p + 2] = bg[2];
            px[p + 3] = 255;
        }
        Self { w, h, px, clip: None }
    }

    pub(super) fn new_transparent(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![0u8; w * h * 4], clip: None }
    }

    #[inline]
    pub(super) fn set_clip(&mut self, rect: Option<(i32, i32, i32, i32)>) {
        self.clip = rect;
    }

    #[inline]
    pub(super) fn effective_bounds(&self) -> (i32, i32, i32, i32) {
        let (w, h) = (self.w as i32, self.h as i32);
        match self.clip {
            Some((x0, y0, x1, y1)) => (x0.max(0), y0.max(0), x1.min(w), y1.min(h)),
            None => (0, 0, w, h),
        }
    }

    #[inline]
    pub(super) fn put(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        if x < cx0 || y < cy0 || x >= cx1 || y >= cy1 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        self.px[i] = rgb[0]; self.px[i + 1] = rgb[1]; self.px[i + 2] = rgb[2]; self.px[i + 3] = 255;
    }

    #[inline]
    pub(super) fn blend(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if a <= 0.001 { return; }
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        if x < cx0 || y < cy0 || x >= cx1 || y >= cy1 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        let sa = a.clamp(0.0, 1.0);
        let da = self.px[i + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-4 { return; }
        let inv = (1.0 - sa) * da;
        self.px[i] = ((rgb[0] as f32 * sa + self.px[i] as f32 * inv) / out_a).round().clamp(0.0, 255.0) as u8;
        self.px[i + 1] = ((rgb[1] as f32 * sa + self.px[i + 1] as f32 * inv) / out_a).round().clamp(0.0, 255.0) as u8;
        self.px[i + 2] = ((rgb[2] as f32 * sa + self.px[i + 2] as f32 * inv) / out_a).round().clamp(0.0, 255.0) as u8;
        self.px[i + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    /// Soft screen/additive blend for luminous neon outer glows without blowing out to white.
    #[inline]
    pub(super) fn blend_add_soft(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if a <= 0.001 { return; }
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        if x < cx0 || y < cy0 || x >= cx1 || y >= cy1 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        let sa = a.clamp(0.0, 1.0);
        for c in 0..3 {
            let dst = self.px[i + c] as f32 / 255.0;
            let src = rgb[c] as f32 / 255.0;
            // Screen-weighted additive blend preserves rich saturated bloom colors
            let screened = 1.0 - (1.0 - dst) * (1.0 - src * sa);
            let lifted = (dst + src * sa * 0.55).min(1.0);
            let mixed = screened * 0.65 + lifted * 0.35;
            self.px[i + c] = (mixed * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        let da = self.px[i + 3] as f32 / 255.0;
        self.px[i + 3] = ((da + sa * (1.0 - da)) * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    pub(super) fn blend_mode_px(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32, mode: &str) {
        if a <= 0.001 { return; }
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        if x < cx0 || y < cy0 || x >= cx1 || y >= cy1 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        let sa = a.clamp(0.0, 1.0);
        for c in 0..3 {
            let dst = self.px[i + c] as f32 / 255.0;
            let src = (rgb[c] as f32 / 255.0) * sa;
            let out = match mode {
                "add" => (dst + src).min(1.0),
                "lighten" | "max" => dst.max(src),
                _ => 1.0 - (1.0 - dst) * (1.0 - src), // "screen"
            };
            self.px[i + c] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        let da = self.px[i + 3] as f32 / 255.0;
        self.px[i + 3] = ((da + sa * (1.0 - da)).max(da) * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    /// Bilinearly composites transparent scratch canvas `src` rotated clockwise by `deg` around `(dst_cx, dst_cy)`.
    pub(super) fn stamp_rotated(&mut self, src: &Canvas, dst_cx: f32, dst_cy: f32, deg: f32) {
        let (sw, sh) = (src.w as f32, src.h as f32);
        if src.w == 0 || src.h == 0 { return; }
        let rad = deg.to_radians();
        let (cos_a, sin_a) = (rad.cos(), rad.sin());
        let scx = sw * 0.5;
        let scy = sh * 0.5;
        let half_diag = (scx.hypot(scy)).ceil() as i32 + 2;
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        let x_start = ((dst_cx.floor() as i32) - half_diag).max(cx0);
        let x_end = ((dst_cx.ceil() as i32) + half_diag).min(cx1);
        let y_start = ((dst_cy.floor() as i32) - half_diag).max(cy0);
        let y_end = ((dst_cy.ceil() as i32) + half_diag).min(cy1);
        let (iw, ih) = (src.w as i32, src.h as i32);

        for py in y_start..y_end {
            let dy = py as f32 + 0.5 - dst_cy;
            for px in x_start..x_end {
                let dx = px as f32 + 0.5 - dst_cx;
                let sx = dx * cos_a + dy * sin_a + scx - 0.5;
                let sy = -dx * sin_a + dy * cos_a + scy - 0.5;
                if sx < -0.5 || sy < -0.5 || sx >= sw - 0.5 || sy >= sh - 0.5 {
                    continue;
                }
                let x0 = sx.floor() as i32;
                let y0 = sy.floor() as i32;
                let fx = sx - x0 as f32;
                let fy = sy - y0 as f32;
                let samp = |ix: i32, iy: i32| -> [f32; 4] {
                    if ix < 0 || iy < 0 || ix >= iw || iy >= ih {
                        return [0.0; 4];
                    }
                    let idx = (iy as usize * src.w + ix as usize) * 4;
                    let a = src.px[idx + 3] as f32 / 255.0;
                    [src.px[idx] as f32 * a, src.px[idx + 1] as f32 * a, src.px[idx + 2] as f32 * a, a]
                };
                let (p00, p10, p01, p11) = (samp(x0, y0), samp(x0 + 1, y0), samp(x0, y0 + 1), samp(x0 + 1, y0 + 1));
                let mut o = [0.0f32; 4];
                for c in 0..4 {
                    o[c] = lerp_f32(lerp_f32(p00[c], p10[c], fx), lerp_f32(p01[c], p11[c], fx), fy);
                }
                if o[3] > 0.008 {
                    let inv = 1.0 / o[3];
                    self.blend(
                        px,
                        py,
                        [(o[0] * inv).round().clamp(0.0, 255.0) as u8, (o[1] * inv).round().clamp(0.0, 255.0) as u8, (o[2] * inv).round().clamp(0.0, 255.0) as u8],
                        o[3],
                    );
                }
            }
        }
    }

    pub(super) fn fill_rect(&mut self, x0: i32, y0: i32, rw: i32, rh: i32, rgb: [u8; 3]) {
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        let (sx, sy) = (x0.max(cx0), y0.max(cy0));
        let (ex, ey) = ((x0 + rw).min(cx1), (y0 + rh).min(cy1));
        for y in sy..ey {
            let row = y as usize * self.w;
            for x in sx..ex {
                let i = (row + x as usize) * 4;
                self.px[i] = rgb[0]; self.px[i + 1] = rgb[1]; self.px[i + 2] = rgb[2]; self.px[i + 3] = 255;
            }
        }
    }

    pub(super) fn fill_rect_alpha(&mut self, x0: i32, y0: i32, rw: i32, rh: i32, rgb: [u8; 3], a: f32) {
        let (cx0, cy0, cx1, cy1) = self.effective_bounds();
        let (sx, sy) = (x0.max(cx0), y0.max(cy0));
        let (ex, ey) = ((x0 + rw).min(cx1), (y0 + rh).min(cy1));
        for y in sy..ey {
            for x in sx..ex { self.blend(x, y, rgb, a); }
        }
    }

    pub(super) fn draw_border(&mut self, x0: i32, y0: i32, rw: i32, rh: i32, thick: i32, rgb: [u8; 3]) {
        self.fill_rect(x0, y0, rw, thick, rgb);
        self.fill_rect(x0, y0 + rh - thick, rw, thick, rgb);
        self.fill_rect(x0, y0, thick, rh, rgb);
        self.fill_rect(x0 + rw - thick, y0, thick, rh, rgb);
    }

    pub(super) fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thick: f32, rgb: [u8; 3], alpha: f32) {
        let pad = (thick + 2.0).ceil() as i32;
        let min_x = x0.min(x1) - pad;
        let max_x = x0.max(x1) + pad;
        let min_y = y0.min(y1) - pad;
        let max_y = y0.max(y1) + pad;
        let (ax, ay, bx, by) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        let (bax, bay) = (bx - ax, by - ay);
        let denom = (bax * bax + bay * bay).max(1e-6);
        let hr = thick * 0.5;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let (pax, pay) = (px as f32 - ax, py as f32 - ay);
                let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
                let d = (pax - bax * h).hypot(pay - bay * h);
                if d <= hr + 1.0 {
                    let cov = ((hr + 0.8 - d) / 1.2).clamp(0.0, 1.0);
                    self.blend(px, py, rgb, cov * alpha);
                }
            }
        }
    }
}

pub(super) fn y0_center_styled(y: i32, h: i32, sc: i32, font_style: &str) -> i32 {
    let text_h = super::font::text_visual_h(sc, font_style);
    y + (h - text_h) / 2
}

pub(super) fn y0_center_px(y: i32, h: i32, px_h: f32, font_style: &str) -> i32 {
    let text_h = super::font::text_visual_h_px(px_h, font_style);
    y + (h - text_h) / 2
}

pub(super) fn draw_pixel_text(canvas: &mut Canvas, x0: i32, y0: i32, text: &str, scale: i32, fg: [u8; 3], outline: [u8; 3]) {
    let s = scale.max(1);
    let pad = (s / 2).max(1) + 1;
    let adv = 6 * s;
    for (ci, ch) in text.chars().enumerate() {
        let g = ui_glyph_5x7(ch);
        let cx = x0 + ci as i32 * adv;
        for (ry, &row) in g.iter().enumerate() {
            for rx in 0..5 {
                if ((row >> (4 - rx)) & 1) == 0 { continue; }
                let (bx, by) = (cx + rx * s, y0 + ry as i32 * s);
                canvas.blend(bx + s, by + s + 1, [0, 0, 0], 0.45);
                for oy in -pad..=pad {
                    for ox in -pad..=pad {
                        if ox * ox + oy * oy <= pad * pad + 1 {
                            canvas.fill_rect(bx + ox, by + oy, s, s, outline);
                        }
                    }
                }
            }
        }
    }
    for (ci, ch) in text.chars().enumerate() {
        let g = ui_glyph_5x7(ch);
        let cx = x0 + ci as i32 * adv;
        for (ry, &row) in g.iter().enumerate() {
            for rx in 0..5 {
                if ((row >> (4 - rx)) & 1) == 0 { continue; }
                canvas.fill_rect(cx + rx * s, y0 + ry as i32 * s, s, s, fg);
            }
        }
    }
}

pub(super) fn draw_panel_box(
    canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32,
    top: [u8; 3], bot: [u8; 3], border: [u8; 3], corner: [u8; 3],
    cut: i32, show_glow: bool, show_ribbon: bool,
) {
    let bw = 2i32;
    let c = cut.min(rw.min(rh) / 3).max(0);
    for ly in 0..rh {
        let ty = ly as f32 / (rh - 1).max(1) as f32;
        for lx in 0..rw {
            let tx = lx as f32 / (rw - 1).max(1) as f32;
            let radial = (1.0 - (((tx - 0.5) * 2.0).hypot((ty - 0.48) * 2.0)) * 0.55).clamp(0.0, 1.0);
            let mut col = lerp_rgb(top, bot, ty * 0.82 + (1.0 - radial) * 0.25);
            if show_glow {
                let lift = radial * 14.0;
                col = [
                    (col[0] as f32 + lift).min(255.0) as u8,
                    (col[1] as f32 + lift * 1.15).min(255.0) as u8,
                    (col[2] as f32 + lift * 1.3).min(255.0) as u8,
                ];
            }
            if show_ribbon && lx + ly < (rw / 3 + 18) && ly < (rh / 4) {
                col = lerp_rgb(col, corner, 0.24);
            }
            let (fr, fb) = (rw - 1 - lx, rh - 1 - ly);
            if c > 0 && fr + fb < c {
                col = if fr + fb >= c - 3 { lerp_rgb(bot, [4, 18, 42], 0.65) } else { corner };
            }
            canvas.put(x0 + lx, y0 + ly, col);
        }
    }
    let hi = lerp_rgb(border, [255, 255, 255], 0.28);
    canvas.fill_rect(x0, y0, rw, bw, hi);
    canvas.fill_rect(x0, y0, bw, rh, hi);
    canvas.fill_rect(x0, y0 + rh - bw, rw, bw, border);
    canvas.fill_rect(x0 + rw - bw, y0, bw, rh, border);
    canvas.draw_border(x0 + bw, y0 + bw, rw - bw * 2, rh - bw * 2, 1, lerp_rgb(bot, [0, 0, 0], 0.35));
}

pub(super) fn draw_bevel_button(
    canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32,
    top: [u8; 3], bot: [u8; 3], border: [u8; 3], label: &str, fg: [u8; 3], font_style: &str,
) {
    canvas.fill_rect_alpha(x0 + 3, y0 + 5, rw, rh, [0, 0, 0], 0.42);
    for ly in 0..rh {
        let ty = ly as f32 / (rh - 1).max(1) as f32;
        let col = if ly < rh / 5 { lerp_rgb(top, [255, 255, 255], 0.22) }
            else if ly > rh - 6 { lerp_rgb(bot, [0, 0, 0], 0.32) }
            else { lerp_rgb(top, bot, ty) };
        for lx in 0..rw { canvas.put(x0 + lx, y0 + ly, col); }
    }
    canvas.draw_border(x0, y0, rw, rh, 2, border);
    let sc = (rh / 18).clamp(2, 4);
    let tw = super::font::styled_text_width(label, sc, font_style);
    draw_styled_text(canvas, x0 + (rw - tw) / 2, y0_center_styled(y0, rh, sc, font_style), label, sc, font_style, fg, [8, 10, 16]);
}

pub(super) fn draw_stat_bar(
    canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32,
    label: &str, val: f32, fill_col: [u8; 3], fg: [u8; 3], font_style: &str,
) {
    canvas.fill_rect(x0, y0, rw, rh, [10, 16, 28]);
    canvas.draw_border(x0, y0, rw, rh, 2, [40, 58, 86]);
    let fill_w = ((rw - 6) as f32 * val.clamp(0.0, 1.0)).round() as i32;
    let hi = lerp_rgb(fill_col, [255, 255, 255], 0.30);
    let lo = lerp_rgb(fill_col, [0, 0, 0], 0.25);
    for ly in 3..(rh - 3) {
        let c = if ly < 3 + (rh - 6) / 3 { hi } else { lerp_rgb(fill_col, lo, (ly as f32) / (rh as f32)) };
        for lx in 3..(3 + fill_w) {
            let tick = if lx > 6 && lx % 28 == 0 { lerp_rgb(c, [0, 0, 0], 0.28) } else { c };
            canvas.put(x0 + lx, y0 + ly, tick);
        }
    }
    if !label.is_empty() {
        let sc = (rh / 14).clamp(1, 3);
        let tw = super::font::styled_text_width(label, sc, font_style);
        draw_styled_text(canvas, x0 + (rw - tw) / 2, y0_center_styled(y0, rh, sc, font_style), label, sc, font_style, fg, [6, 8, 14]);
    }
}

pub(super) fn composite_icon_rect(
    canvas: &mut Canvas, rx: i32, ry: i32, rw: i32, rh: i32,
    icon: &RenderedIcon, scale: f32, off_x: f32, off_y: f32, shadow_alpha: f32, top_pad_ratio: f32,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let Some((min_x, min_y, max_x, max_y)) = icon.bbox else { return; };

    let bw = (max_x - min_x + 1) as f32;
    let bh = (max_y - min_y + 1) as f32;
    let mx = (rw as f32 * 0.09).max(6.0);
    let mt = (rh as f32 * top_pad_ratio).max(8.0);
    let mb = (rh as f32 * 0.08).max(6.0);
    let aw = (rw as f32 - mx * 2.0).max(16.0);
    let ah = (rh as f32 - mt - mb).max(16.0);

    let fit = (aw / bw).min(ah / bh) * scale.clamp(0.4, 1.45);
    let dst_w = (bw * fit).round().max(8.0) as i32;
    let dst_h = (bh * fit).round().max(8.0) as i32;
    let dst_x = rx + (rw - dst_w) / 2 + (off_x * rw as f32).round() as i32;
    let dst_y = ry + mt as i32 + (ah as i32 - dst_h) / 2 + (off_y * rh as f32).round() as i32;

    let sample = |u: f32, v: f32| -> [f32; 4] {
        let sx = min_x as f32 + u * (bw - 1.0).max(0.0);
        let sy = min_y as f32 + v * (bh - 1.0).max(0.0);
        let x0 = (sx.floor() as usize).min(iw - 1);
        let y0 = (sy.floor() as usize).min(ih - 1);
        let x1 = (x0 + 1).min(iw - 1);
        let y1 = (y0 + 1).min(ih - 1);
        let (fx, fy) = ((sx - x0 as f32).clamp(0.0, 1.0), (sy - y0 as f32).clamp(0.0, 1.0));
        let p = |x: usize, y: usize| {
            let i = (y * iw + x) * 4;
            let a = icon.rgba[i + 3] as f32 / 255.0;
            [icon.rgba[i] as f32 * a, icon.rgba[i + 1] as f32 * a, icon.rgba[i + 2] as f32 * a, a]
        };
        let (p00, p10, p01, p11) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        let mut o = [0.0f32; 4];
        for c in 0..4 { o[c] = lerp_f32(lerp_f32(p00[c], p10[c], fx), lerp_f32(p01[c], p11[c], fx), fy); }
        if o[3] > 1e-4 { o[0] /= o[3]; o[1] /= o[3]; o[2] /= o[3]; }
        o
    };

    if shadow_alpha > 0.01 {
        let (sdx, sdy) = ((rw / 32).max(3), (rh / 26).max(4));
        for dy in 0..dst_h {
            let v = dy as f32 / (dst_h - 1).max(1) as f32;
            for dx in 0..dst_w {
                let u = dx as f32 / (dst_w - 1).max(1) as f32;
                let a = sample(u, v)[3];
                if a > 0.05 {
                    let (px, py) = (dst_x + dx + sdx, dst_y + dy + sdy);
                    if px >= rx + 2 && px < rx + rw - 2 && py >= ry + 2 && py < ry + rh - 2 {
                        canvas.blend(px, py, [3, 14, 34], a * shadow_alpha);
                    }
                }
            }
        }
    }
    for dy in 0..dst_h {
        let v = dy as f32 / (dst_h - 1).max(1) as f32;
        for dx in 0..dst_w {
            let u = dx as f32 / (dst_w - 1).max(1) as f32;
            let s = sample(u, v);
            if s[3] > 0.01 {
                let (px, py) = (dst_x + dx, dst_y + dy);
                if px >= rx + 2 && px < rx + rw - 2 && py >= ry + 2 && py < ry + rh - 2 {
                    canvas.blend(px, py, [s[0].clamp(0.0, 255.0) as u8, s[1].clamp(0.0, 255.0) as u8, s[2].clamp(0.0, 255.0) as u8], s[3]);
                }
            }
        }
    }
}

pub(super) fn composite_icon_rect_blended(
    canvas: &mut Canvas, rx: i32, ry: i32, rw: i32, rh: i32,
    icon: &RenderedIcon, opacity: f32, blend_mode: &str,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || rw <= 0 || rh <= 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let op = opacity.clamp(0.0, 1.0);
    if op <= 0.004 { return; }
    // Aspect-preserving contain fit with zero shrink padding so VFX panels blend edge-to-edge
    let fit = (rw as f32 / iw as f32).min(rh as f32 / ih as f32);
    let dst_w = (iw as f32 * fit).round().max(1.0) as i32;
    let dst_h = (ih as f32 * fit).round().max(1.0) as i32;
    let dst_x = rx + (rw - dst_w) / 2;
    let dst_y = ry + (rh - dst_h) / 2;
    let mode = blend_mode.to_lowercase();
    for dy in 0..dst_h {
        let sy = (dy as f32 / (dst_h - 1).max(1) as f32) * (ih - 1) as f32;
        let y0 = (sy.floor() as usize).min(ih - 1);
        let y1 = (y0 + 1).min(ih - 1);
        let fy = (sy - y0 as f32).clamp(0.0, 1.0);
        for dx in 0..dst_w {
            let sx = (dx as f32 / (dst_w - 1).max(1) as f32) * (iw - 1) as f32;
            let x0 = (sx.floor() as usize).min(iw - 1);
            let x1 = (x0 + 1).min(iw - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            let p = |x: usize, y: usize| {
                let k = (y * iw + x) * 4;
                [icon.rgba[k] as f32, icon.rgba[k + 1] as f32, icon.rgba[k + 2] as f32, icon.rgba[k + 3] as f32 / 255.0]
            };
            let (p00, p10, p01, p11) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
            let mut s = [0.0f32; 4];
            for c in 0..4 { s[c] = lerp_f32(lerp_f32(p00[c], p10[c], fx), lerp_f32(p01[c], p11[c], fx), fy); }
            let a = s[3] * op;
            if a <= 0.004 { continue; }
            let rgb = [s[0].clamp(0.0, 255.0) as u8, s[1].clamp(0.0, 255.0) as u8, s[2].clamp(0.0, 255.0) as u8];
            if rgb[0] == 0 && rgb[1] == 0 && rgb[2] == 0 && matches!(mode.as_str(), "screen" | "add" | "lighten" | "max") {
                continue;
            }
            if matches!(mode.as_str(), "screen" | "add" | "lighten" | "max") {
                canvas.blend_mode_px(dst_x + dx, dst_y + dy, rgb, a, &mode);
            } else {
                canvas.blend(dst_x + dx, dst_y + dy, rgb, a);
            }
        }
    }
}

/// True 9-slice image compositor (`slice = [x0, y0, x1, y1]` in source PNG pixel coords, `slice_scale` multiplier).
/// Matches Roblox `ScaleType.Slice` + `SliceCenter = Rect.new(x0, y0, x1, y1)` + `SliceScale` 1:1.
#[allow(clippy::too_many_arguments)]
pub(super) fn composite_9slice_rect(
    canvas: &mut Canvas, rx: i32, ry: i32, rw: i32, rh: i32,
    icon: &RenderedIcon, slice: [i32; 4], slice_scale: f32, opacity: f32,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || rw <= 0 || rh <= 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let x0 = (slice[0].max(0) as usize).min(iw - 1);
    let y0 = (slice[1].max(0) as usize).min(ih - 1);
    let x1 = (slice[2].max(x0 as i32 + 1) as usize).min(iw);
    let y1 = (slice[3].max(y0 as i32 + 1) as usize).min(ih);
    let right_src = iw.saturating_sub(x1);
    let bot_src = ih.saturating_sub(y1);
    let sc = if slice_scale > 0.001 { slice_scale.clamp(0.05, 8.0) } else { 1.0 };
    let mut dl_f = x0 as f32 * sc;
    let mut dr_f = right_src as f32 * sc;
    let sum_x = dl_f + dr_f;
    if sum_x > rw as f32 && sum_x > 0.0 {
        let k = rw as f32 / sum_x;
        dl_f *= k;
        dr_f *= k;
    }
    let mut dt_f = y0 as f32 * sc;
    let mut db_f = bot_src as f32 * sc;
    let sum_y = dt_f + db_f;
    if sum_y > rh as f32 && sum_y > 0.0 {
        let k = rh as f32 / sum_y;
        dt_f *= k;
        db_f *= k;
    }
    let dl = (dl_f.round() as usize).min(rw as usize);
    let dr = (dr_f.round() as usize).min((rw as usize).saturating_sub(dl));
    let dt = (dt_f.round() as usize).min(rh as usize);
    let db = (db_f.round() as usize).min((rh as usize).saturating_sub(dt));
    let map_axis = |d: usize, dst_len: usize, l_d: usize, r_d: usize, s0: usize, s1: usize, src_len: usize| -> f32 {
        if d < l_d {
            if l_d == 0 { 0.0 } else { d as f32 * (s0 as f32 / l_d as f32) }
        } else if d >= dst_len.saturating_sub(r_d) {
            let off = d - (dst_len - r_d);
            let rs = src_len - s1;
            s1 as f32 + if r_d == 0 { 0.0 } else { off as f32 * (rs as f32 / r_d as f32) }
        } else {
            let mid_d = dst_len.saturating_sub(l_d + r_d).max(1) as f32;
            let t = (d - l_d) as f32 / mid_d;
            s0 as f32 + t * (s1.saturating_sub(s0)) as f32
        }
    };
    let op = opacity.clamp(0.0, 1.0);
    for dy in 0..(rh as usize) {
        let sy = map_axis(dy, rh as usize, dt, db, y0, y1, ih).clamp(0.0, (ih - 1) as f32);
        let sy0 = (sy.floor() as usize).min(ih - 1);
        let sy1 = (sy0 + 1).min(ih - 1);
        let fy = (sy - sy0 as f32).clamp(0.0, 1.0);
        for dx in 0..(rw as usize) {
            let sx = map_axis(dx, rw as usize, dl, dr, x0, x1, iw).clamp(0.0, (iw - 1) as f32);
            let sx0 = (sx.floor() as usize).min(iw - 1);
            let sx1 = (sx0 + 1).min(iw - 1);
            let fx = (sx - sx0 as f32).clamp(0.0, 1.0);
            let p = |x: usize, y: usize| {
                let i = (y * iw + x) * 4;
                let a = icon.rgba[i + 3] as f32 / 255.0;
                [icon.rgba[i] as f32 * a, icon.rgba[i + 1] as f32 * a, icon.rgba[i + 2] as f32 * a, a]
            };
            let (p00, p10, p01, p11) = (p(sx0, sy0), p(sx1, sy0), p(sx0, sy1), p(sx1, sy1));
            let mut o = [0.0f32; 4];
            for c in 0..4 { o[c] = lerp_f32(lerp_f32(p00[c], p10[c], fx), lerp_f32(p01[c], p11[c], fx), fy); }
            let a = o[3] * op;
            if a > 0.01 {
                let inv = if o[3] > 1e-4 { 1.0 / o[3] } else { 0.0 };
                canvas.blend(
                    rx + dx as i32,
                    ry + dy as i32,
                    [(o[0] * inv).clamp(0.0, 255.0) as u8, (o[1] * inv).clamp(0.0, 255.0) as u8, (o[2] * inv).clamp(0.0, 255.0) as u8],
                    a,
                );
            }
        }
    }
}

/// Universal image compositor for `image` / `panel(img=)` widgets:
/// supports edge-to-edge cover crop (backdrops, circular avatars, minimaps) or full-rect contain fit (transparent icons),
/// smooth AA rounded-rect / circular SDF clipping (`radius_px`), crisp border ring, optional drop shadow, and post-composite blur.
pub(super) fn composite_image_box(
    canvas: &mut Canvas,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    icon: &RenderedIcon,
    cover: bool,
    radius_px: i32,
    border: Option<([u8; 3], i32)>,
    opacity: f32,
    shadow_alpha: f32,
    blur_px: u32,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || rw <= 0 || rh <= 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let op = opacity.clamp(0.01, 1.0);
    let rad = radius_px.min(rw / 2).min(rh / 2).max(0) as f32;
    let (bw_ring, ring_col) = match border {
        Some((c, s)) if s > 0 => (s as f32, c),
        _ => (0.0, [0, 0, 0]),
    };

    let sample_uv = |u: f32, v: f32| -> [f32; 4] {
        let sx = (u.clamp(0.0, 1.0) * (iw - 1) as f32).clamp(0.0, (iw - 1) as f32);
        let sy = (v.clamp(0.0, 1.0) * (ih - 1) as f32).clamp(0.0, (ih - 1) as f32);
        let x0 = sx.floor() as usize;
        let y0 = sy.floor() as usize;
        let x1 = (x0 + 1).min(iw - 1);
        let y1 = (y0 + 1).min(ih - 1);
        let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
        let p = |x: usize, y: usize| {
            let i = (y * iw + x) * 4;
            let a = icon.rgba[i + 3] as f32 * (1.0 / 255.0);
            [icon.rgba[i] as f32 * a, icon.rgba[i + 1] as f32 * a, icon.rgba[i + 2] as f32 * a, a]
        };
        let (p00, p10, p01, p11) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        let mut o = [0.0f32; 4];
        for c in 0..4 { o[c] = lerp_f32(lerp_f32(p00[c], p10[c], fx), lerp_f32(p01[c], p11[c], fx), fy); }
        if o[3] > 1e-4 { o[0] /= o[3]; o[1] /= o[3]; o[2] /= o[3]; }
        o
    };

    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let src_asp = iw as f32 / ih.max(1) as f32;
    let dst_asp = rw as f32 / rh.max(1) as f32;

    if !cover {
        // Crisp aspect-preserving full-rect contain fit (zero artificial margin!)
        let (fit_w, fit_h) = if src_asp > dst_asp {
            (rw as f32, (rw as f32 / src_asp).max(1.0))
        } else {
            ((rh as f32 * src_asp).max(1.0), rh as f32)
        };
        let dx0 = rx + ((rw as f32 - fit_w) * 0.5).round() as i32;
        let dy0 = ry + ((rh as f32 - fit_h) * 0.5).round() as i32;
        let dw = fit_w.round().max(1.0) as i32;
        let dh = fit_h.round().max(1.0) as i32;
        if shadow_alpha > 0.01 {
            let (sdx, sdy) = ((dw / 28).clamp(2, 5), (dh / 22).clamp(3, 6));
            for ly in 0..dh {
                let v = (ly as f32 + 0.5) / dh as f32;
                for lx in 0..dw {
                    let u = (lx as f32 + 0.5) / dw as f32;
                    let a = sample_uv(u, v)[3];
                    if a > 0.06 {
                        canvas.blend(dx0 + lx + sdx, dy0 + ly + sdy, [6, 10, 22], a * shadow_alpha * op);
                    }
                }
            }
        }
        for ly in 0..dh {
            let v = (ly as f32 + 0.5) / dh as f32;
            for lx in 0..dw {
                let u = (lx as f32 + 0.5) / dw as f32;
                let s = sample_uv(u, v);
                if s[3] > 0.01 {
                    let a = s[3] * op;
                    canvas.blend(
                        dx0 + lx,
                        dy0 + ly,
                        [s[0].clamp(0.0, 255.0) as u8, s[1].clamp(0.0, 255.0) as u8, s[2].clamp(0.0, 255.0) as u8],
                        a,
                    );
                }
            }
        }
        if blur_px > 0 {
            blur_region(canvas, dx0, dy0, dw, dh, blur_px, rad);
        }
        return;
    }

    // Cover mode (center-cropped edge-to-edge) with smooth AA rounded-rect / circular SDF clip + optional border ring
    let (u_scale, v_scale) = if src_asp > dst_asp {
        (dst_asp / src_asp, 1.0)
    } else {
        (1.0, src_asp / dst_asp)
    };
    let u_off = (1.0 - u_scale) * 0.5;
    let v_off = (1.0 - v_scale) * 0.5;

    for ly in 0..rh {
        let fy = (ly as f32 + 0.5) / rh as f32;
        let v = v_off + fy * v_scale;
        let py = (ly as f32 + 0.5 - hh).abs() - (hh - rad);
        for lx in 0..rw {
            let fx = (lx as f32 + 0.5) / rw as f32;
            let sd = if rad > 0.0 {
                let px = (lx as f32 + 0.5 - hw).abs() - (hw - rad);
                px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad
            } else {
                -((lx.min(rw - 1 - lx).min(ly).min(rh - 1 - ly)) as f32) - 0.5
            };
            if sd > 0.5 { continue; }
            let cov = (0.5 - sd).clamp(0.0, 1.0);
            if bw_ring > 0.0 && sd > -bw_ring {
                let edge_t = ((sd + bw_ring) + 0.5).clamp(0.0, 1.0);
                if edge_t < 0.99 {
                    let s = sample_uv(u_off + fx * u_scale, v);
                    if s[3] > 0.01 {
                        canvas.blend(
                            rx + lx,
                            ry + ly,
                            [s[0].clamp(0.0, 255.0) as u8, s[1].clamp(0.0, 255.0) as u8, s[2].clamp(0.0, 255.0) as u8],
                            s[3] * op * cov,
                        );
                    }
                }
                canvas.blend(rx + lx, ry + ly, ring_col, cov * edge_t * op);
            } else {
                let s = sample_uv(u_off + fx * u_scale, v);
                if s[3] > 0.01 {
                    let a = s[3] * op * cov;
                    let col = [s[0].clamp(0.0, 255.0) as u8, s[1].clamp(0.0, 255.0) as u8, s[2].clamp(0.0, 255.0) as u8];
                    if a >= 0.99 {
                        canvas.put(rx + lx, ry + ly, col);
                    } else {
                        canvas.blend(rx + lx, ry + ly, col, a);
                    }
                }
            }
        }
    }
    if blur_px > 0 {
        blur_region(canvas, rx, ry, rw, rh, blur_px, rad);
    }
}

/// Bilinear full-rect stretch compositor matching Roblox `ScaleType.Stretch`.
pub(super) fn composite_image_stretch(
    canvas: &mut Canvas, rx: i32, ry: i32, rw: i32, rh: i32, icon: &RenderedIcon, opacity: f32,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || rw <= 0 || rh <= 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let op = opacity.clamp(0.0, 1.0);
    if op <= 0.004 { return; }
    for ly in 0..rh {
        let sy = ((ly as f32 + 0.5) / rh as f32 * (ih - 1) as f32).clamp(0.0, (ih - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(ih - 1);
        let fy = sy - y0 as f32;
        for lx in 0..rw {
            let sx = ((lx as f32 + 0.5) / rw as f32 * (iw - 1) as f32).clamp(0.0, (iw - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(iw - 1);
            let fx = sx - x0 as f32;
            let p = |x: usize, y: usize| {
                let i = (y * iw + x) * 4;
                let a = icon.rgba[i + 3] as f32 * (1.0 / 255.0);
                [icon.rgba[i] as f32 * a, icon.rgba[i + 1] as f32 * a, icon.rgba[i + 2] as f32 * a, a]
            };
            let (p00, p10, p01, p11) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
            let mut o = [0.0f32; 4];
            for c in 0..4 { o[c] = lerp_f32(lerp_f32(p00[c], p10[c], fx), lerp_f32(p01[c], p11[c], fx), fy); }
            let a = o[3] * op;
            if a > 0.01 {
                let inv = if o[3] > 1e-4 { 1.0 / o[3] } else { 0.0 };
                canvas.blend(
                    rx + lx, ry + ly,
                    [(o[0] * inv).clamp(0.0, 255.0) as u8, (o[1] * inv).clamp(0.0, 255.0) as u8, (o[2] * inv).clamp(0.0, 255.0) as u8],
                    a,
                );
            }
        }
    }
}

/// Repeating pixel-accurate tile compositor matching Roblox `ScaleType.Tile`.
pub(super) fn composite_image_tile(
    canvas: &mut Canvas, rx: i32, ry: i32, rw: i32, rh: i32, icon: &RenderedIcon, opacity: f32,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || rw <= 0 || rh <= 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let op = opacity.clamp(0.0, 1.0);
    if op <= 0.004 { return; }
    for ly in 0..rh {
        let sy = (ly as usize) % ih;
        let row = sy * iw;
        for lx in 0..rw {
            let sx = (lx as usize) % iw;
            let i = (row + sx) * 4;
            let a = (icon.rgba[i + 3] as f32 / 255.0) * op;
            if a > 0.01 {
                canvas.blend(rx + lx, ry + ly, [icon.rgba[i], icon.rgba[i + 1], icon.rgba[i + 2]], a);
            }
        }
    }
}

pub(super) struct RectStyle<'a> {
    pub top: [u8; 3],
    pub bot: [u8; 3],
    pub border: [u8; 3],
    pub corner: [u8; 3],
    pub cut: i32,
    pub radius: i32,
    pub stroke_px: i32,
    pub skew_px: i32,
    pub pattern: &'a str,
    pub anim_t: f32,
    pub show_glow: bool,
    pub glossy: bool,
    pub opacity: f32,
    pub fill_opacity: f32,
    pub blur_px: u32,
    pub grad_angle: f32,
    pub shine: bool,
    pub brackets: bool,
    pub lip: Option<[u8; 3]>,
    pub rim: Option<[u8; 3]>,
}

pub(super) fn draw_styled_rect(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, st: &RectStyle<'_>) {
    let bw = st.stroke_px.max(0);
    let alpha = st.opacity.clamp(0.01, 1.0);
    let radial_fade = st.grad_angle <= -1.5;
    let rad = st.radius.min(rw / 2).min(rh / 2).max(0) as f32;
    if st.blur_px > 0 {
        blur_region(canvas, x0, y0, rw, rh, st.blur_px, rad);
    }
    if st.radius <= 0 && st.pattern.is_empty() && bw == 2 && st.skew_px == 0
        && !st.glossy && st.lip.is_none() && st.rim.is_none() && alpha >= 0.99 && st.fill_opacity >= 0.99 && st.blur_px == 0 && st.grad_angle.abs() < 0.5 && !st.shine && !st.brackets
    {
        draw_panel_box(canvas, x0, y0, rw, rh, st.top, st.bot, st.border, st.corner, st.cut, st.show_glow, false);
        return;
    }
    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let c = st.cut.min(rw.min(rh) / 3).max(0);
    let sk_abs = st.skew_px.abs();
    let sk_pad = (sk_abs + 1) / 2 + 1;
    let lx_min = if st.skew_px != 0 { -sk_pad } else { 0 };
    let lx_max = if st.skew_px != 0 { rw + sk_pad } else { rw };
    let fill_alpha = (if st.blur_px > 0 && alpha >= 0.99 { 0.68 } else { alpha }) * st.fill_opacity.clamp(0.0, 1.0);
    let inner_h = (rh - bw * 2).max(4) as f32;

    for ly in 0..rh {
        let ty = ly as f32 / (rh - 1).max(1) as f32;
        let skew_shift = (0.5 - ty) * st.skew_px as f32;
        let fy = ly as f32 + 0.5;
        let py = (fy - hh).abs() - (hh - rad);
        for lx in lx_min..lx_max {
            let ux = lx as f32 + 0.5 - skew_shift;
            let sd = if rad > 0.0 {
                let px = (ux - hw).abs() - (hw - rad);
                px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad
            } else if c > 0 {
                // True 4-corner chamfered octagon SDF (crisp metallic/RPG beveled panels!)
                let d_box = -(ux.min(rw as f32 - ux).min(fy).min(rh as f32 - fy));
                let dx_c = (ux - hw).abs();
                let dy_c = (fy - hh).abs();
                let d_cham = (dx_c + dy_c - (hw + hh - c as f32)) * 0.70710677;
                d_box.max(d_cham)
            } else {
                -(ux.min(rw as f32 - ux).min(fy).min(rh as f32 - fy))
            };
            if sd > 0.5 { continue; }
            let is_border = bw > 0 && sd > -(bw as f32);
            if !is_border && fill_alpha <= 0.001 {
                continue;
            }
            let tx = (ux / rw.max(1) as f32).clamp(0.0, 1.0);
            let (col, extra_a) = if is_border {
                (st.border, 1.0f32)
            } else {
                let mut base = if st.pattern == "stripes" && st.top != st.bot {
                    // Alternating 2-tone awning stripes with vertical volume shading (1:1 parity with Roblox addStripes)
                    let band_cnt = ((rw as f32 / (rh.max(1) as f32 * 0.65)).round() as i32).clamp(6, 20);
                    let band_w = (rw as f32 / band_cnt as f32).max(4.0);
                    let idx = ((ux / band_w).floor() as i32).rem_euclid(2);
                    let stripe_col = if idx == 0 { st.top } else { st.bot };
                    lerp_rgb(stripe_col, [0, 0, 0], ty * 0.14)
                } else {
                    sample_gradient(st.top, st.bot, tx, ty, st.grad_angle)
                };
                let mut rf_a = 1.0f32;
                if radial_fade {
                    let r = ((tx - 0.5) * 2.0).hypot((ty - 0.5) * 2.0);
                    if r >= 1.0 { continue; }
                    rf_a = (1.0 - r).powf(1.85);
                }
                if st.show_glow {
                    let rad_g = (1.0 - (((tx - 0.5) * 2.0).hypot((ty - 0.5) * 2.0)) * 0.72).clamp(0.0, 1.0);
                    base = lerp_rgb(base, [255, 255, 255], rad_g * 0.18);
                }
                if st.glossy {
                    let inner_y = (fy - bw as f32) / inner_h;
                    let inner_d = -(sd + bw as f32);
                    // Smooth inset upper specular gloss band following rounded/pill contour
                    if inner_y > 0.05 && inner_y < 0.40 && inner_d > 2.2 {
                        let y_soft = ((inner_y - 0.05) / 0.08).clamp(0.0, 1.0)
                            * ((0.40 - inner_y) / 0.14).clamp(0.0, 1.0);
                        let edge_soft = ((inner_d - 2.2) / 3.0).clamp(0.0, 1.0);
                        base = lerp_rgb(base, [255, 255, 255], 0.28 * y_soft * edge_soft);
                    }
                    // Smooth 3D darker bottom lip bevel (when explicit lip color is unset)
                    if st.lip.is_none() {
                        let lip_h = (inner_h * 0.12).clamp(1.5, 8.0);
                        let dist_bot = (rh - bw) as f32 - fy;
                        if dist_bot < lip_h && inner_d > 0.5 {
                            let lip_t = ((lip_h - dist_bot) / lip_h).clamp(0.0, 1.0);
                            let edge_soft = ((inner_d - 0.5) / 2.0).clamp(0.0, 1.0);
                            let corner_fade = if rad > 1.0 {
                                let dx_c = ((ux - hw).abs() - (hw - rad)).max(0.0);
                                (1.0 - (dx_c / rad).powi(2)).clamp(0.0, 1.0)
                            } else {
                                1.0
                            };
                            base = lerp_rgb(base, [0, 0, 0], 0.20 * lip_t * edge_soft * corner_fade);
                        }
                    }
                }
                if let Some(lip_rgb) = st.lip {
                    let inner_d = -(sd + bw as f32);
                    let lip_h = (inner_h * 0.10).clamp(1.5, 10.0);
                    let dist_bot = (rh - bw) as f32 - fy;
                    if dist_bot < lip_h && inner_d > 0.5 {
                        let edge_soft = ((inner_d - 0.5) / 1.5).clamp(0.0, 1.0);
                        let top_blend = ((lip_h - dist_bot) / 1.8).clamp(0.0, 1.0);
                        base = lerp_rgb(base, lip_rgb, top_blend * edge_soft);
                    }
                }
                if !(st.pattern == "stripes" && st.top != st.bot) {
                    base = apply_pattern_rgb(base, st.pattern, (ux.round() as i32) + sk_abs, ly, rw, ty, st.anim_t);
                }
                if st.shine {
                    base = apply_shine_rgb(base, tx, ty, st.anim_t);
                }
                if let Some(rim_rgb) = st.rim {
                    let inner_d = -(sd + bw as f32);
                    let rim_w = (bw as f32).clamp(2.5, 4.5);
                    if inner_d > 0.0 && inner_d <= rim_w + 0.75 {
                        let rim_cov = if inner_d <= rim_w {
                            (inner_d / 0.75).clamp(0.0, 1.0)
                        } else {
                            (1.0 - (inner_d - rim_w) / 0.75).clamp(0.0, 1.0)
                        };
                        let rim_alpha = (0.86 + (1.0 - ty) * 0.14) * rim_cov;
                        base = lerp_rgb(base, rim_rgb, rim_alpha.clamp(0.0, 0.98));
                    }
                } else if bw > 0 && sd > -(bw as f32 + 2.0) && ly < rh / 2 {
                    base = lerp_rgb(base, [255, 255, 255], 0.20);
                }
                (base, rf_a)
            };
            let cov = (0.5 - sd).clamp(0.0, 1.0) * extra_a * if is_border { alpha } else { fill_alpha };
            if radial_fade && !is_border {
                canvas.blend_add_soft(x0 + lx, y0 + ly, col, cov);
            } else if cov >= 0.99 {
                canvas.put(x0 + lx, y0 + ly, col);
            } else {
                canvas.blend(x0 + lx, y0 + ly, col, cov);
            }
        }
    }
    if st.brackets {
        draw_corner_brackets(canvas, x0, y0, rw, rh, 14, st.corner);
    }
}

fn draw_header(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, hdr: &UiHeaderSpec, theme: &UiTheme) {
    let top = if hdr.bg_top.is_empty() { hex_to_rgb(&theme.card_bg_top) } else { hex_to_rgb(&hdr.bg_top) };
    let bot = if hdr.bg_bot.is_empty() { hex_to_rgb(&theme.card_bg_bot) } else { hex_to_rgb(&hdr.bg_bot) };
    let border = hex_to_rgb(&theme.outer_border_hi);
    draw_panel_box(canvas, x0, y0, rw, rh, top, bot, border, border, 0, false, false);
    draw_pixel_text(canvas, x0 + 18, y0 + (rh - 21) / 2, &hdr.title, 3, [255, 255, 255], [6, 10, 18]);
    if !hdr.subtitle.is_empty() {
        let sx = x0 + 28 + text_px_width(&hdr.title, 3);
        draw_pixel_text(canvas, sx, y0 + (rh - 14) / 2 + 2, &hdr.subtitle, 2, hex_to_rgb(&theme.card_corner_accent), [6, 10, 18]);
    }
    let mut px = x0 + rw - 16;
    for (label, col_hex) in hdr.pills.iter().rev() {
        let pw = text_px_width(label, 2) + 28;
        px -= pw;
        let ac = hex_to_rgb(col_hex);
        draw_panel_box(canvas, px, y0 + 10, pw, rh - 20, [14, 24, 42], [8, 14, 26], ac, ac, 0, false, false);
        draw_pixel_text(canvas, px + 14, y0 + (rh - 14) / 2, label, 2, ac, [4, 6, 12]);
        px -= 10;
    }
}

fn draw_tabs(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, tb: &UiTabBarSpec, theme: &UiTheme) {
    if tb.tabs.is_empty() { return; }
    let n = tb.tabs.len() as i32;
    let gap = 6;
    let tw = (rw - (n - 1) * gap) / n;
    for (i, label) in tb.tabs.iter().enumerate() {
        let tx = x0 + i as i32 * (tw + gap);
        let active = i == tb.active;
        let (top, bot, border) = if active {
            (hex_to_rgb(&theme.outer_border_hi), hex_to_rgb(&theme.outer_border), [255, 245, 200])
        } else {
            (hex_to_rgb(&theme.card_bg_top), hex_to_rgb(&theme.card_bg_bot), hex_to_rgb(&theme.card_border))
        };
        draw_panel_box(canvas, tx, y0, tw, rh, top, bot, border, border, 8, false, false);
        let lw = text_px_width(label, 2);
        draw_pixel_text(canvas, tx + (tw - lw) / 2, y0 + (rh - 14) / 2, label, 2, [255, 255, 255], [6, 8, 14]);
    }
}

fn draw_footer(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, ft: &UiFooterSpec, theme: &UiTheme) {
    draw_panel_box(canvas, x0, y0, rw, rh, [14, 26, 46], [8, 16, 30], hex_to_rgb(&theme.card_border), hex_to_rgb(&theme.outer_border_hi), 12, false, false);
    let bar_area_w = (rw as f32 * 0.56) as i32;
    let n = ft.stats.len().max(1) as i32;
    let bh = ((rh - 20) / n).clamp(16, 24);
    for (i, (lbl, val, hex)) in ft.stats.iter().enumerate() {
        let by = y0 + 10 + i as i32 * (bh + 4);
        draw_stat_bar(canvas, x0 + 14, by, bar_area_w - 20, bh, lbl, *val, hex_to_rgb(hex), [255, 255, 255], "pixel");
    }
    let mut bx = x0 + rw - 14;
    if !ft.cta_label.is_empty() {
        let bw = 188;
        bx -= bw;
        let c = if ft.cta_color.is_empty() { [34, 197, 94] } else { hex_to_rgb(&ft.cta_color) };
        draw_bevel_button(canvas, bx, y0 + 14, bw, rh - 28, c, lerp_rgb(c, [0, 0, 0], 0.35), lerp_rgb(c, [255, 255, 255], 0.4), &ft.cta_label, [255, 255, 255], "pixel");
        bx -= 12;
    }
    if !ft.sec_label.is_empty() {
        let bw = 176;
        bx -= bw;
        let c = if ft.sec_color.is_empty() { [245, 158, 11] } else { hex_to_rgb(&ft.sec_color) };
        draw_bevel_button(canvas, bx, y0 + 14, bw, rh - 28, c, lerp_rgb(c, [0, 0, 0], 0.35), lerp_rgb(c, [255, 255, 255], 0.4), &ft.sec_label, [255, 255, 255], "pixel");
    }
}

pub(super) fn compose_ui_document(
    spec: &UiGridSpec, card_icons: &[Arc<RenderedIcon>], layer_icons: &[Option<Arc<RenderedIcon>>],
) -> (u32, u32, Vec<u8>) {
    compose_ui_document_at(spec, card_icons, layer_icons, 0.0)
}

pub(super) fn compose_ui_document_at(
    spec: &UiGridSpec, card_icons: &[Arc<RenderedIcon>], layer_icons: &[Option<Arc<RenderedIcon>>], anim_t: f32,
) -> (u32, u32, Vec<u8>) {
    let cols = spec.cols.clamp(1, 12) as i32;
    let cw = spec.cell_w.clamp(96, 512) as i32;
    let ch = spec.cell_h.clamp(96, 512) as i32;
    let gap = spec.gap.clamp(2, 32) as i32;
    let pad = spec.padding.clamp(6, 48) as i32;

    let hdr_h = if spec.header.is_some() { 64 } else { 0 };
    let tab_h = if spec.tab_bar.is_some() { 44 } else { 0 };
    let foot_h = if spec.footer.is_some() { 96 } else { 0 };
    let grid_rows = if spec.cards.is_empty() { 0 } else { (spec.cards.len() as i32 + cols - 1) / cols };
    let grid_h = if grid_rows > 0 { grid_rows * ch + (grid_rows - 1) * gap } else { 0 };

    let auto_w = pad * 2 + cols * cw + (cols - 1) * gap;
    let mut auto_h = pad * 2 + grid_h;
    if hdr_h > 0 { auto_h += hdr_h + gap; }
    if tab_h > 0 { auto_h += tab_h + gap; }
    if foot_h > 0 { auto_h += foot_h + gap; }

    let total_w = spec.canvas_w.map(|v| v.clamp(256, 3840) as i32).unwrap_or(auto_w);
    let total_h = spec.canvas_h.map(|v| v.clamp(256, 2160) as i32).unwrap_or(auto_h.max(256));

    let bg_rgb = hex_to_rgb(&spec.theme.outer_bg);
    let mut canvas = Canvas::new(total_w as usize, total_h as usize, bg_rgb);
    let mut drew_preview_bg = false;
    if let Some(pbg_path) = spec.preview_bg() {
        if let Ok(bytes) = std::fs::read(pbg_path) {
            if let Some((bw, bh, brgba)) = super::img_decode::decode_image_rgba(&bytes) {
                let bg_icon = RenderedIcon::from_rgba(bw, bh, brgba);
                composite_image_box(
                    &mut canvas, 0, 0, total_w, total_h, &bg_icon,
                    true, 0, None, 1.0, 0.0, spec.preview_blur(),
                );
                drew_preview_bg = true;
            }
        }
    }
    if drew_preview_bg {
        // Preview-only reference world screenshot drawn; keep it unobscured behind floating modals
    } else if spec.theme.name == "roblox_sim" {
        for y in 0..total_h {
            let ty = y as f32 / (total_h - 1).max(1) as f32;
            let sky = lerp_rgb([38, 198, 224], [62, 212, 232], ty);
            for x in 0..total_w { canvas.put(x, y, sky); }
        }
    } else if spec.theme.name == "anime_emerald" {
        for y in 0..total_h {
            let ty = y as f32 / (total_h - 1).max(1) as f32;
            let row_c = lerp_rgb([46, 134, 206], [110, 178, 224], ty);
            for x in 0..total_w {
                let c = if y > total_h * 72 / 100 { lerp_rgb([138, 146, 160], [108, 114, 128], (ty - 0.72) * 3.5) } else { row_c };
                canvas.put(x, y, c);
            }
        }
    } else if !spec.layout_mode.starts_with("hud") {
        let has_full_bg = spec.layers.iter().any(|l| l.visible && l.x <= 4 && l.y <= 4 && l.w >= total_w - 8 && l.h >= total_h - 8);
        if !has_full_bg && (!spec.cards.is_empty() || spec.header.is_some()) {
            canvas.draw_border(0, 0, total_w, total_h, 2, [6, 8, 14]);
            canvas.draw_border(2, 2, total_w - 4, total_h - 4, 3, hex_to_rgb(&spec.theme.outer_border_hi));
            canvas.draw_border(5, 5, total_w - 10, total_h - 10, 2, hex_to_rgb(&spec.theme.outer_border));
            canvas.draw_border(7, 7, total_w - 14, total_h - 14, 2, [5, 10, 18]);
        }
    }

    let inner_w = total_w - pad * 2;
    let mut cur_y = pad;
    if let Some(ref hdr) = spec.header {
        draw_header(&mut canvas, pad, cur_y, inner_w, hdr_h, hdr, &spec.theme);
        cur_y += hdr_h + gap;
    }
    if let Some(ref tb) = spec.tab_bar {
        draw_tabs(&mut canvas, pad, cur_y, inner_w, tab_h, tb, &spec.theme);
        cur_y += tab_h + gap;
    }

    let badge_fg = hex_to_rgb(&spec.theme.badge_fg);
    let badge_out = hex_to_rgb(&spec.theme.badge_outline);
    let font_scale = (cw / 78).clamp(2, 5);
    let (bpx, bpy) = ((cw / 22).max(8), (ch / 24).max(8));

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = (idx as i32 % cols, idx as i32 / cols);
        let (x0, y0) = (pad + c * (cw + gap), cur_y + r * (ch + gap));
        let border = card.rarity.as_deref().map(hex_to_rgb).unwrap_or_else(|| hex_to_rgb(&spec.theme.card_border));
        let corner = card.rarity.as_deref().map(hex_to_rgb).unwrap_or_else(|| hex_to_rgb(&spec.theme.card_corner_accent));
        draw_panel_box(
            &mut canvas, x0, y0, cw, ch,
            hex_to_rgb(&spec.theme.card_bg_top), hex_to_rgb(&spec.theme.card_bg_bot),
            border, corner, spec.theme.corner_cut_px as i32, spec.theme.show_glow, true,
        );
        if let Some(icon) = card_icons.get(idx) {
            composite_icon_rect(&mut canvas, x0, y0, cw, ch, icon, card.scale, card.offset_x, card.offset_y, spec.theme.shadow_alpha, 0.14);
        }
        if !card.badge.is_empty() {
            draw_pixel_text(&mut canvas, x0 + bpx, y0 + bpy, &card.badge, font_scale, badge_fg, badge_out);
        }
        if let Some(ref sub) = card.sub_badge {
            if !sub.is_empty() {
                draw_pixel_text(&mut canvas, x0 + bpx, y0 + ch - 22, sub, 2, corner, badge_out);
            }
        }
    }
    if grid_h > 0 { cur_y += grid_h + gap; }
    if let Some(ref ft) = spec.footer {
        draw_footer(&mut canvas, pad, cur_y, inner_w, foot_h, ft, &spec.theme);
    }

    // First draw skill_node connector lines behind nodes
    for layer in &spec.layers {
        if layer.visible && layer.kind == "skill_node" && !layer.extra.is_empty() {
            for parent_id in layer.extra.split(',') {
                if let Some(p) = spec.layers.iter().find(|o| o.id == parent_id.trim()) {
                    let lc = if layer.accent.is_empty() { hex_to_rgb(&spec.theme.card_corner_accent) } else { hex_to_rgb(&layer.accent) };
                    canvas.draw_line(p.x + p.w / 2, p.y + p.h / 2, layer.x + layer.w / 2, layer.y + layer.h / 2, 4.0, lc, 0.85);
                }
            }
        }
    }

    let id_to_idx: HashMap<&str, usize> = spec
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| (l.id.as_str(), i))
        .collect();

    for (idx, layer) in spec.layers.iter().enumerate() {
        if !layer.visible || layer.start_hidden {
            continue;
        }
        // Intersect ancestor scissor rects for any parent with `clip_children == true`
        // and skip descendants of any `start_hidden` container (e.g. inactive tab pages).
        let mut clip_rect: Option<(i32, i32, i32, i32)> = None;
        let mut hidden_ancestor = false;
        let mut cur_pid = layer.parent_id.as_deref();
        for _ in 0..16 {
            let Some(pid) = cur_pid else { break; };
            let Some(&pidx) = id_to_idx.get(pid) else { break; };
            let parent = &spec.layers[pidx];
            if !parent.visible || parent.start_hidden {
                hidden_ancestor = true;
                break;
            }
            if parent.clip_children {
                let pr = (parent.x, parent.y, parent.x + parent.w, parent.y + parent.h);
                clip_rect = Some(match clip_rect {
                    Some((x0, y0, x1, y1)) => (x0.max(pr.0), y0.max(pr.1), x1.min(pr.2), y1.min(pr.3)),
                    None => pr,
                });
            }
            cur_pid = parent.parent_id.as_deref();
        }
        if hidden_ancestor {
            continue;
        }
        if let Some((x0, y0, x1, y1)) = clip_rect {
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
        }
        canvas.set_clip(clip_rect);
        let icon_opt = layer_icons.get(idx).and_then(|o| o.as_deref());
        draw_freeform_layer(&mut canvas, layer, icon_opt, &spec.theme, anim_t);
        canvas.set_clip(None);
    }

    (total_w as u32, total_h as u32, canvas.px)
}
