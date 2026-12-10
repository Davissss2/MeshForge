// Pure-Rust 2D Figma-Style Game UI Canvas & Layer Compositor (0 external deps)

use crate::math::lerp_f32;
use crate::textures::hex_to_rgb;

use super::font::{text_px_width, ui_glyph_5x7};
use super::types::{UiFooterSpec, UiGridSpec, UiHeaderSpec, UiLayer, UiTabBarSpec, UiTheme};

pub(super) struct RenderedIcon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        let mut px = vec![0u8; w * h * 4];
        for i in 0..(w * h) {
            let p = i * 4;
            px[p] = bg[0];
            px[p + 1] = bg[1];
            px[p + 2] = bg[2];
            px[p + 3] = 255;
        }
        Self { w, h, px }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        self.px[i] = rgb[0]; self.px[i + 1] = rgb[1]; self.px[i + 2] = rgb[2]; self.px[i + 3] = 255;
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if a <= 0.001 || x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        let aa = a.clamp(0.0, 1.0);
        let inv = 1.0 - aa;
        self.px[i] = (rgb[0] as f32 * aa + self.px[i] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        self.px[i + 1] = (rgb[1] as f32 * aa + self.px[i + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        self.px[i + 2] = (rgb[2] as f32 * aa + self.px[i + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        self.px[i + 3] = 255;
    }

    fn fill_rect(&mut self, x0: i32, y0: i32, rw: i32, rh: i32, rgb: [u8; 3]) {
        let (sx, sy) = (x0.max(0), y0.max(0));
        let (ex, ey) = ((x0 + rw).min(self.w as i32), (y0 + rh).min(self.h as i32));
        for y in sy..ey {
            let row = y as usize * self.w;
            for x in sx..ex {
                let i = (row + x as usize) * 4;
                self.px[i] = rgb[0]; self.px[i + 1] = rgb[1]; self.px[i + 2] = rgb[2]; self.px[i + 3] = 255;
            }
        }
    }

    fn fill_rect_alpha(&mut self, x0: i32, y0: i32, rw: i32, rh: i32, rgb: [u8; 3], a: f32) {
        let (sx, sy) = (x0.max(0), y0.max(0));
        let (ex, ey) = ((x0 + rw).min(self.w as i32), (y0 + rh).min(self.h as i32));
        for y in sy..ey {
            for x in sx..ex { self.blend(x, y, rgb, a); }
        }
    }

    fn draw_border(&mut self, x0: i32, y0: i32, rw: i32, rh: i32, thick: i32, rgb: [u8; 3]) {
        self.fill_rect(x0, y0, rw, thick, rgb);
        self.fill_rect(x0, y0 + rh - thick, rw, thick, rgb);
        self.fill_rect(x0, y0, thick, rh, rgb);
        self.fill_rect(x0 + rw - thick, y0, thick, rh, rgb);
    }
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        lerp_f32(a[0] as f32, b[0] as f32, k).round() as u8,
        lerp_f32(a[1] as f32, b[1] as f32, k).round() as u8,
        lerp_f32(a[2] as f32, b[2] as f32, k).round() as u8,
    ]
}

fn y0_center(y: i32, h: i32, sc: i32) -> i32 { y + (h - 7 * sc) / 2 }

fn draw_pixel_text(canvas: &mut Canvas, x0: i32, y0: i32, text: &str, scale: i32, fg: [u8; 3], outline: [u8; 3]) {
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

fn draw_panel_box(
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

fn draw_bevel_button(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, top: [u8; 3], bot: [u8; 3], border: [u8; 3], label: &str, fg: [u8; 3]) {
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
    let tw = text_px_width(label, sc);
    draw_pixel_text(canvas, x0 + (rw - tw) / 2, y0 + (rh - 7 * sc) / 2, label, sc, fg, [8, 10, 16]);
}

fn draw_stat_bar(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, label: &str, val: f32, fill_col: [u8; 3], fg: [u8; 3]) {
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
        let sc = (rh / 12).clamp(1, 3);
        draw_pixel_text(canvas, x0 + 8, y0 + (rh - 7 * sc) / 2, label, sc, fg, [6, 8, 14]);
    }
}

fn composite_icon_rect(
    canvas: &mut Canvas, rx: i32, ry: i32, rw: i32, rh: i32,
    icon: &RenderedIcon, scale: f32, off_x: f32, off_y: f32, shadow_alpha: f32, top_pad_ratio: f32,
) {
    let (iw, ih) = (icon.w as usize, icon.h as usize);
    if iw == 0 || ih == 0 || icon.rgba.len() < iw * ih * 4 { return; }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (iw, ih, 0usize, 0usize);
    for y in 0..ih {
        for x in 0..iw {
            if icon.rgba[(y * iw + x) * 4 + 3] > 16 {
                min_x = min_x.min(x); min_y = min_y.min(y); max_x = max_x.max(x); max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x || min_y > max_y { return; }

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
        draw_stat_bar(canvas, x0 + 14, by, bar_area_w - 20, bh, lbl, *val, hex_to_rgb(hex), [255, 255, 255]);
    }
    let mut bx = x0 + rw - 14;
    if !ft.cta_label.is_empty() {
        let bw = 188;
        bx -= bw;
        let c = if ft.cta_color.is_empty() { [34, 197, 94] } else { hex_to_rgb(&ft.cta_color) };
        draw_bevel_button(canvas, bx, y0 + 14, bw, rh - 28, c, lerp_rgb(c, [0, 0, 0], 0.35), lerp_rgb(c, [255, 255, 255], 0.4), &ft.cta_label, [255, 255, 255]);
        bx -= 12;
    }
    if !ft.sec_label.is_empty() {
        let bw = 176;
        bx -= bw;
        let c = if ft.sec_color.is_empty() { [245, 158, 11] } else { hex_to_rgb(&ft.sec_color) };
        draw_bevel_button(canvas, bx, y0 + 14, bw, rh - 28, c, lerp_rgb(c, [0, 0, 0], 0.35), lerp_rgb(c, [255, 255, 255], 0.4), &ft.sec_label, [255, 255, 255]);
    }
}

fn draw_radial_gauge(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, val: f32, track: [u8; 3], accent: [u8; 3], fg: [u8; 3], label: &str, sc: i32) {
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
            // Angle clockwise starting from 12 o'clock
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
        let tw = text_px_width(label, sc);
        draw_pixel_text(canvas, x0 + (rw - tw) / 2, y0_center(y0, rh, sc), label, sc, fg, [6, 8, 14]);
    }
}

fn sample_rainbow(u: f32) -> [u8; 3] {
    const STOPS: [[u8; 3]; 7] = [
        [255, 42, 128],  // magenta-pink
        [124, 58, 237],  // violet
        [37, 99, 235],   // royal blue
        [0, 236, 255],   // neon cyan
        [52, 245, 76],   // bright lime
        [255, 224, 36],  // sunny yellow
        [255, 42, 128],  // wrap magenta
    ];
    let t = u.rem_euclid(1.0) * 6.0;
    let i = (t.floor() as usize).min(5);
    lerp_rgb(STOPS[i], STOPS[i + 1], t - i as f32)
}

fn apply_pattern_rgb(base: [u8; 3], pattern: &str, lx: i32, ly: i32, rw: i32, ty: f32, anim_t: f32) -> [u8; 3] {
    match pattern {
        "rainbow" => {
            let u = (lx as f32 / rw.max(1) as f32) + ty * 0.14 - anim_t;
            let mut c = sample_rainbow(u);
            if ty < 0.22 {
                c = lerp_rgb(c, [255, 255, 255], (0.22 - ty) * 0.9);
            } else if ty > 0.78 {
                c = lerp_rgb(c, [0, 0, 0], (ty - 0.78) * 0.85);
            }
            c
        }
        "studs" => {
            const TILE: i32 = 22;
            let (tx, ty_i) = (lx.rem_euclid(TILE), ly.rem_euclid(TILE));
            let dx = tx as f32 + 0.5 - TILE as f32 * 0.5;
            let dy = ty_i as f32 + 0.5 - TILE as f32 * 0.5;
            let r = dx.hypot(dy);
            if tx == 0 || ty_i == 0 {
                lerp_rgb(base, [0, 0, 0], 0.06)
            } else if (r - 6.2).abs() <= 1.1 {
                if dy < 0.0 { lerp_rgb(base, [255, 255, 255], 0.07) } else { lerp_rgb(base, [0, 0, 0], 0.08) }
            } else if r < 5.0 {
                lerp_rgb(base, [255, 255, 255], 0.03)
            } else {
                base
            }
        }
        "stripes" => {
            let phase = (lx + ly + (anim_t * 28.0) as i32).rem_euclid(26);
            if phase < 12 { lerp_rgb(base, [255, 255, 255], 0.16) } else { lerp_rgb(base, [0, 0, 0], 0.06) }
        }
        "halftone" => {
            let gx = (lx % 10) - 5;
            let gy = (ly % 10) - 5;
            let r = (gx * gx + gy * gy) as f32;
            if r < 6.0 { lerp_rgb(base, [255, 255, 255], 0.12) } else { base }
        }
        _ => base,
    }
}

fn draw_styled_rect(
    canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32,
    top: [u8; 3], bot: [u8; 3], border: [u8; 3], corner: [u8; 3],
    cut: i32, radius: i32, stroke_px: i32, skew_px: i32, pattern: &str, anim_t: f32,
    show_glow: bool, glossy: bool,
) {
    let bw = stroke_px.max(2);
    if radius <= 0 && pattern.is_empty() && stroke_px <= 2 && skew_px == 0 && !glossy {
        draw_panel_box(canvas, x0, y0, rw, rh, top, bot, border, corner, cut, show_glow, false);
        return;
    }
    let rad = if skew_px != 0 { 0.0 } else { radius.min(rw / 2).min(rh / 2).max(0) as f32 };
    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let c = cut.min(rw.min(rh) / 3).max(0);
    let sk_abs = skew_px.abs();
    for ly in 0..rh {
        let ty = ly as f32 / (rh - 1).max(1) as f32;
        let row_shift = ((0.5 - ty) * skew_px as f32).round() as i32;
        let py = (ly as f32 + 0.5 - hh).abs() - (hh - rad);
        for lx in 0..rw {
            let px = (lx as f32 + 0.5 - hw).abs() - (hw - rad);
            let sd = if rad > 0.0 {
                px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad
            } else {
                -((lx.min(rw - 1 - lx).min(ly).min(rh - 1 - ly)) as f32) - 0.5
            };
            if sd > 0.5 { continue; }
            let col = if sd > -(bw as f32) {
                border
            } else {
                let mut base = lerp_rgb(top, bot, ty);
                if show_glow {
                    let tx = lx as f32 / (rw - 1).max(1) as f32;
                    let rad_g = (1.0 - (((tx - 0.5) * 2.0).hypot((ty - 0.5) * 2.0)) * 0.72).clamp(0.0, 1.0);
                    base = lerp_rgb(base, [255, 255, 255], rad_g * 0.18);
                }
                if glossy {
                    if ly < bw + (rh - bw * 2) / 5 {
                        base = lerp_rgb(base, [255, 255, 255], 0.24);
                    } else if ly > rh - bw - 5 {
                        base = lerp_rgb(base, [0, 0, 0], 0.26);
                    }
                }
                base = apply_pattern_rgb(base, pattern, lx + sk_abs, ly, rw, ty, anim_t);
                if sd > -(bw as f32 + 2.0) && ly < rh / 2 {
                    base = lerp_rgb(base, [255, 255, 255], 0.24);
                }
                let (fr, fb) = (rw - 1 - lx, rh - 1 - ly);
                if c > 0 && fr + fb < c { corner } else { base }
            };
            let cov = (0.5 - sd).clamp(0.0, 1.0);
            if cov >= 0.99 { canvas.put(x0 + lx + row_shift, y0 + ly, col); }
            else { canvas.blend(x0 + lx + row_shift, y0 + ly, col, cov); }
        }
    }
}

fn draw_robux_coin(canvas: &mut Canvas, cx: i32, cy: i32, r: i32) {
    let rf = r as f32;
    for dy in -(r + 3)..=(r + 3) {
        for dx in -(r + 3)..=(r + 3) {
            let d = (dx as f32).hypot(dy as f32);
            if d <= rf + 2.2 {
                let col = if d > rf {
                    [16, 10, 6]
                } else if d > rf * 0.62 {
                    [255, 255, 255]
                } else if d > rf * 0.34 {
                    [58, 48, 34]
                } else {
                    [255, 255, 255]
                };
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

fn draw_freeform_layer(canvas: &mut Canvas, layer: &UiLayer, icon_opt: Option<&RenderedIcon>, theme: &UiTheme, anim_t: f32) {
    if !layer.visible || layer.w <= 0 || layer.h <= 0 { return; }
    let fg = if layer.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&layer.fg) };
    let top = if layer.bg_top.is_empty() { hex_to_rgb(&theme.card_bg_top) } else { hex_to_rgb(&layer.bg_top) };
    let bot = if layer.bg_bot.is_empty() { hex_to_rgb(&theme.card_bg_bot) } else { hex_to_rgb(&layer.bg_bot) };
    let border = if layer.border.is_empty() { hex_to_rgb(&theme.card_border) } else { hex_to_rgb(&layer.border) };
    let accent = if layer.accent.is_empty() { border } else { hex_to_rgb(&layer.accent) };
    let sc = layer.font_scale.clamp(1, 5) as i32;
    let stroke = if layer.stroke_px > 0 { layer.stroke_px as i32 } else { 2 };
    let phase = (anim_t * std::f32::consts::TAU).sin();
    let bob_y = if layer.anim == "bob" { (phase * 4.5).round() as i32 } else { 0 };
    let pulse = if layer.anim == "pulse" { (phase * 0.5 + 0.5) * 0.14 } else { 0.0 };

    match layer.kind.as_str() {
        "panel" => {
            if layer.shadow && layer.radius_px == 0 && layer.skew_px == 0 { canvas.fill_rect_alpha(layer.x + 4, layer.y + 6, layer.w, layer.h, [0, 0, 0], 0.36); }
            if layer.shadow && layer.skew_px != 0 {
                draw_styled_rect(canvas, layer.x + 5, layer.y + 6, layer.w, layer.h, [4, 8, 4], [4, 8, 4], [4, 8, 4], [4, 8, 4], 0, 0, 2, layer.skew_px, "", anim_t, false, false);
            }
            let glow_box = theme.show_glow || layer.id.starts_with("ibox_");
            draw_styled_rect(
                canvas, layer.x, layer.y, layer.w, layer.h, top, bot, border, accent,
                layer.cut_px as i32, layer.radius_px as i32, stroke, layer.skew_px, &layer.pattern, anim_t, glow_box, false,
            );
            if layer.id.starts_with("ibox_") {
                let (cx, cy) = (layer.x + layer.w / 2, layer.y + layer.h / 2);
                let mr = (layer.w.min(layer.h) as f32 * 0.44).max(8.0);
                for ly in 4..(layer.h - 4) {
                    for lx in 4..(layer.w - 4) {
                        let d = ((layer.x + lx - cx) as f32).hypot((layer.y + ly - cy) as f32) / mr;
                        if d < 1.0 {
                            let a = (1.0 - d).powf(1.8) * 0.42;
                            canvas.blend(layer.x + lx, layer.y + ly, [215, 255, 220], a);
                        }
                    }
                }
            }
            if !layer.text.is_empty() {
                for (li, line) in layer.text.split('\n').enumerate() {
                    let ly = if layer.skew_px != 0 && !layer.text.contains('\n') {
                        y0_center(layer.y, layer.h, sc)
                    } else {
                        layer.y + 10 + li as i32 * (7 * sc + 6)
                    };
                    let lx = if layer.skew_px != 0 && !layer.text.contains('\n') {
                        layer.x + 18
                    } else {
                        layer.x + 12
                    };
                    draw_pixel_text(canvas, lx, ly, line, sc, fg, [12, 8, 6]);
                    if layer.font_style == "bold" {
                        draw_pixel_text(canvas, lx + (sc / 2).max(1), ly, line, sc, fg, [12, 8, 6]);
                    }
                }
            }
            if !layer.sub_text.is_empty() {
                let ssc = (sc - 1).max(2);
                let sw = text_px_width(&layer.sub_text, ssc);
                draw_pixel_text(canvas, layer.x + layer.w - sw - 14, layer.y + 12, &layer.sub_text, ssc, fg, [10, 8, 6]);
            }
        }
        "button" => {
            let btop = if pulse > 0.001 { lerp_rgb(top, [255, 255, 255], pulse) } else { top };
            let bbot = if pulse > 0.001 { lerp_rgb(bot, [255, 255, 255], pulse * 0.5) } else { bot };
            if layer.shadow && layer.skew_px == 0 {
                canvas.fill_rect_alpha(layer.x + 2, layer.y + 4, layer.w, layer.h, [0, 0, 0], 0.35);
            } else if layer.shadow && layer.skew_px != 0 {
                draw_styled_rect(canvas, layer.x + 4, layer.y + 5, layer.w, layer.h, [6, 10, 6], [6, 10, 6], [6, 10, 6], [6, 10, 6], 0, 0, 2, layer.skew_px, "", anim_t, false, false);
            }
            if layer.radius_px > 0 || layer.stroke_px > 2 || !layer.pattern.is_empty() || layer.skew_px != 0 {
                draw_styled_rect(
                    canvas, layer.x, layer.y, layer.w, layer.h, btop, bbot, border, accent,
                    0, layer.radius_px as i32, stroke, layer.skew_px, &layer.pattern, anim_t, false, true,
                );
                let bsc = if layer.font_scale > 0 { sc.min((layer.h / 12).max(2)) } else { (layer.h / 18).clamp(2, 4) };
                if let Some(rest) = layer.text.strip_prefix("⏣ ") {
                    let coin_r = (layer.h / 4).clamp(7, 13);
                    let tw = text_px_width(rest, bsc);
                    let total_w = coin_r * 2 + 10 + tw;
                    let sx = layer.x + (layer.w - total_w) / 2;
                    draw_robux_coin(canvas, sx + coin_r, layer.y + layer.h / 2, coin_r);
                    let tx = sx + coin_r * 2 + 10;
                    let ty = y0_center(layer.y, layer.h, bsc);
                    draw_pixel_text(canvas, tx, ty, rest, bsc, fg, [12, 8, 6]);
                    if layer.font_style == "bold" {
                        draw_pixel_text(canvas, tx + (bsc / 2).max(1), ty, rest, bsc, fg, [12, 8, 6]);
                    }
                } else {
                    let tw = text_px_width(&layer.text, bsc);
                    let tx = layer.x + (layer.w - tw) / 2;
                    let ty = y0_center(layer.y, layer.h, bsc);
                    draw_pixel_text(canvas, tx, ty, &layer.text, bsc, fg, [12, 8, 6]);
                    if layer.font_style == "bold" {
                        draw_pixel_text(canvas, tx + (bsc / 2).max(1), ty, &layer.text, bsc, fg, [12, 8, 6]);
                    }
                }
            } else {
                draw_bevel_button(canvas, layer.x, layer.y, layer.w, layer.h, btop, bbot, border, &layer.text, fg);
            }
        }
        "bar" => {
            draw_stat_bar(canvas, layer.x, layer.y, layer.w, layer.h, &layer.text, layer.value, accent, fg);
        }
        "radial" => {
            draw_radial_gauge(canvas, layer.x, layer.y, layer.w, layer.h, layer.value, [18, 28, 44], accent, fg, &layer.text, sc);
        }
        "divider" => {
            canvas.fill_rect(layer.x, layer.y, layer.w, layer.h.max(2), border);
            if layer.h >= 3 { canvas.fill_rect(layer.x, layer.y, layer.w, 1, lerp_rgb(border, [255, 255, 255], 0.4)); }
        }
        "badge" => {
            let mut bsc = layer.font_scale.clamp(1, 5) as i32;
            while bsc > 1 && text_px_width(&layer.text, bsc) > layer.w - 16 { bsc -= 1; }
            draw_styled_rect(
                canvas, layer.x, layer.y, layer.w, layer.h, top, bot, border, accent,
                layer.cut_px as i32, layer.radius_px as i32, stroke, layer.skew_px, &layer.pattern, anim_t, false, true,
            );
            let tw = text_px_width(&layer.text, bsc);
            draw_pixel_text(canvas, layer.x + (layer.w - tw) / 2, y0_center(layer.y, layer.h, bsc), &layer.text, bsc, fg, [10, 8, 6]);
        }
        "text" => {
            let out = if layer.accent.is_empty() { [12, 8, 6] } else { accent };
            if layer.text == "✦" {
                let r = (layer.w.min(layer.h) / 2).clamp(12, 34);
                draw_four_point_star(canvas, layer.x + layer.w / 2, layer.y + layer.h / 2 + bob_y, r, fg, out);
                return;
            }
            for (li, line) in layer.text.split('\n').enumerate() {
                let ly = layer.y + li as i32 * (7 * sc + 6);
                draw_pixel_text(canvas, layer.x, ly, line, sc, fg, out);
                if layer.font_style == "bold" {
                    draw_pixel_text(canvas, layer.x + (sc / 2).max(1), ly, line, sc, fg, out);
                }
            }
        }
        "icon3d" | "image" => {
            if let Some(icon) = icon_opt {
                let sh = if layer.shadow { theme.shadow_alpha } else { 0.0 };
                composite_icon_rect(canvas, layer.x, layer.y + bob_y, layer.w, layer.h, icon, 1.0, 0.0, 0.0, sh, 0.02);
            }
        }
        _ => {}
    }
}

pub(super) fn compose_ui_document(
    spec: &UiGridSpec,
    card_icons: &[RenderedIcon],
    layer_icons: &[Option<RenderedIcon>],
) -> (u32, u32, Vec<u8>) {
    compose_ui_document_at(spec, card_icons, layer_icons, 0.0)
}

pub(super) fn compose_ui_document_at(
    spec: &UiGridSpec,
    card_icons: &[RenderedIcon],
    layer_icons: &[Option<RenderedIcon>],
    anim_t: f32,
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
    if spec.theme.name == "roblox_sim" {
        for y in 0..total_h {
            let ty = y as f32 / (total_h - 1).max(1) as f32;
            let sky = lerp_rgb([38, 198, 224], [62, 212, 232], ty);
            for x in 0..total_w { canvas.put(x, y, sky); }
        }
    } else if spec.theme.name == "anime_emerald" {
        let dark_bg = hex_to_rgb(&spec.theme.outer_border);
        for y in 0..total_h {
            let ty = y as f32 / (total_h - 1).max(1) as f32;
            let row_c = lerp_rgb([46, 134, 206], [110, 178, 224], ty);
            for x in 0..total_w {
                let c = if y > total_h * 72 / 100 { lerp_rgb([138, 146, 160], [108, 114, 128], (ty - 0.72) * 3.5) } else { row_c };
                let _ = dark_bg;
                canvas.put(x, y, c);
            }
        }
    } else {
        canvas.draw_border(0, 0, total_w, total_h, 2, [6, 8, 14]);
        canvas.draw_border(2, 2, total_w - 4, total_h - 4, 3, hex_to_rgb(&spec.theme.outer_border_hi));
        canvas.draw_border(5, 5, total_w - 10, total_h - 10, 2, hex_to_rgb(&spec.theme.outer_border));
        canvas.draw_border(7, 7, total_w - 14, total_h - 14, 2, [5, 10, 18]);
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

    for (idx, layer) in spec.layers.iter().enumerate() {
        let icon_opt = layer_icons.get(idx).and_then(|o| o.as_ref());
        draw_freeform_layer(&mut canvas, layer, icon_opt, &spec.theme, anim_t);
    }

    (total_w as u32, total_h as u32, canvas.px)
}
