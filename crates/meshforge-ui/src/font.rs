// Pure-Rust Dual Typography Engine:
// 1) Crisp 5x7 Pixel Bitmap Font (retro / pixel armory)
// 2) Anti-Aliased SDF Vector Geometric Sans Font (sans | bold | black) with uppercase, lowercase & Spanish accents

use meshforge_engine::textures::hex_to_rgb;
use super::draw::Canvas;
use super::icons2d::{draw_vector_icon, svg_icon_path};

pub(super) enum RichSeg<'a> {
    Text { s: &'a str, color: Option<[u8; 3]> },
    Icon { name: &'a str, color: Option<[u8; 3]> },
}

#[inline]
pub(super) fn has_rich_markup(text: &str) -> bool {
    text.contains("[#") || text.contains("[ico:") || text.contains("[/]")
}

/// Parses inline rich text spans `[#RRGGBB]...[/]` and `[ico:name]` without breaking literal brackets like `[E]`.
pub(super) fn parse_rich_segments(text: &str) -> Vec<RichSeg<'_>> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = Vec::new();
    let mut color_stack: Vec<[u8; 3]> = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'[' {
            // Check `[/]`
            if i + 3 <= len && &bytes[i..i + 3] == b"[/]" {
                if i > start {
                    out.push(RichSeg::Text { s: &text[start..i], color: color_stack.last().copied() });
                }
                color_stack.pop();
                i += 3;
                start = i;
                continue;
            }
            // Check `[#RRGGBB]`
            if i + 9 <= len
                && bytes[i + 1] == b'#'
                && bytes[i + 8] == b']'
                && bytes[i + 2..i + 8].iter().all(|b| b.is_ascii_hexdigit())
            {
                if i > start {
                    out.push(RichSeg::Text { s: &text[start..i], color: color_stack.last().copied() });
                }
                color_stack.push(hex_to_rgb(&text[i + 1..i + 8]));
                i += 9;
                start = i;
                continue;
            }
            // Check `[ico:<name>]`
            if i + 6 < len && &bytes[i..i + 5] == b"[ico:" {
                if let Some(rel_end) = bytes[i + 5..].iter().position(|&b| b == b']') {
                    let name_end = i + 5 + rel_end;
                    if rel_end > 0
                        && bytes[i + 5..name_end]
                            .iter()
                            .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
                    {
                        if i > start {
                            out.push(RichSeg::Text { s: &text[start..i], color: color_stack.last().copied() });
                        }
                        out.push(RichSeg::Icon {
                            name: &text[i + 5..name_end],
                            color: color_stack.last().copied(),
                        });
                        i = name_end + 1;
                        start = i;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    if start < len {
        out.push(RichSeg::Text { s: &text[start..len], color: color_stack.last().copied() });
    }
    out
}

/// Strips inline `[#RRGGBB]`, `[/]`, and `[ico:name]` tags for plain-text exporters.
pub(super) fn strip_rich_markup(text: &str) -> String {
    if !has_rich_markup(text) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for seg in parse_rich_segments(text) {
        match seg {
            RichSeg::Text { s, .. } => out.push_str(s),
            RichSeg::Icon { .. } => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
        }
    }
    out
}

fn html_esc_span(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Converts inline `[#RRGGBB]...[/]` and `[ico:name]` into safe HTML `<span>` / inline `<svg>` markup.
pub(super) fn rich_to_html(text: &str) -> String {
    if !has_rich_markup(text) {
        return html_esc_span(text);
    }
    let mut out = String::with_capacity(text.len() + 32);
    for seg in parse_rich_segments(text) {
        match seg {
            RichSeg::Text { s, color: Some([r, g, b]) } => {
                out.push_str(&format!(
                    "<span style=\"color:#{:02x}{:02x}{:02x}\">{}</span>",
                    r, g, b, html_esc_span(s)
                ));
            }
            RichSeg::Text { s, color: None } => out.push_str(&html_esc_span(s)),
            RichSeg::Icon { name, color } => {
                let col = color
                    .map(|[r, g, b]| format!("#{:02x}{:02x}{:02x}", r, g, b))
                    .unwrap_or_else(|| "currentColor".to_string());
                out.push_str(&format!(
                    "<svg class=\"mf-svgic\" style=\"display:inline-block;vertical-align:-0.15em;margin:0 2px;color:{}\" viewBox=\"0 0 24 24\"><path d=\"{}\" fill=\"currentColor\"/></svg>",
                    col,
                    svg_icon_path(name)
                ));
            }
        }
    }
    out
}

/// Converts inline `[#RRGGBB]...[/]` and `[ico:name]` into Roblox RichText `<font color="#...">` markup.
/// Returns `(formatted_text, needs_richtext_true)`.
pub(super) fn rich_to_roblox_richtext(text: &str) -> (String, bool) {
    if !has_rich_markup(text) {
        return (text.to_string(), false);
    }
    let mut out = String::with_capacity(text.len() + 32);
    for seg in parse_rich_segments(text) {
        match seg {
            RichSeg::Text { s, color: Some([r, g, b]) } => {
                let esc = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                out.push_str(&format!("<font color=\"#{:02X}{:02X}{:02X}\">{}</font>", r, g, b, esc));
            }
            RichSeg::Text { s, color: None } => {
                let esc = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                out.push_str(&esc);
            }
            RichSeg::Icon { name, color } => {
                let glyph = match name.to_lowercase().as_str() {
                    "star" | "spark" => "★",
                    "heart" => "♥",
                    "bolt" | "lightning" => "⚡",
                    "check" => "✓",
                    "close" | "x" => "✕",
                    "plus" => "+",
                    "coin" | "robux" => "¤",
                    "gem" | "diamond" => "◆",
                    "play" => "▶",
                    _ => "•",
                };
                if let Some([r, g, b]) = color {
                    out.push_str(&format!("<font color=\"#{:02X}{:02X}{:02X}\">{}</font>", r, g, b, glyph));
                } else {
                    out.push_str(glyph);
                }
            }
        }
    }
    (out, true)
}

#[inline]
fn inline_icon_metrics(px_h: f32, font_style: &str) -> (i32, i32) {
    let cap_h = text_visual_h_px(px_h, font_style);
    let r = (cap_h as f32 * 0.48).round().clamp(5.0, 48.0) as i32;
    let adv = r * 2 + (px_h * 0.16).round().max(3.0) as i32;
    (r, adv)
}

fn normalize_glyph_char(ch: char) -> char {
    match ch {
        'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'A',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'E',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
        'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'O',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
        'ñ' | 'Ñ' => 'Ñ',
        c => c.to_ascii_uppercase(),
    }
}

pub(super) fn ui_glyph_5x7(ch: char) -> [u8; 7] {
    match normalize_glyph_char(ch) {
        '#' => [0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'Ñ' => [0b01110, 0b00000, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '$' => [0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '*' => [0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000],
        '\'' => [0b00100, 0b00100, 0b01000, 0b00000, 0b00000, 0b00000, 0b00000],
        '<' => [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
        '>' => [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000],
        '&' => [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101],
        '|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        '⏣' | '¤' => [0b01110, 0b11011, 0b10101, 0b10101, 0b10101, 0b11011, 0b01110],
        '🔒' => [0b01110, 0b10001, 0b10001, 0b11111, 0b11011, 0b11011, 0b11111],
        '✦' => [0b00100, 0b00100, 0b01110, 0b11111, 0b01110, 0b00100, 0b00100],
        '★' | '☆' => [0b00100, 0b00100, 0b11111, 0b01110, 0b01110, 0b10001, 0b00000],
        '•' | '·' => [0b00000, 0b00000, 0b01110, 0b01110, 0b01110, 0b00000, 0b00000],
        '¡' => [0b00100, 0b00000, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        '¿' => [0b00100, 0b00000, 0b00100, 0b01100, 0b10000, 0b10001, 0b01110],
        _ => [0; 7],
    }
}

/// Proportional advance ratio (in glyph-height units) for smooth vector font.
fn vector_advance(ch: char) -> f32 {
    match ch {
        ' ' => 0.38,
        'i' | 'l' | '!' | '¡' | '|' | '.' | ',' | ':' | '\'' | '·' => 0.36,
        '•' => 0.50,
        'I' | '1' | 't' | 'f' | 'r' | 'j' | '(' | ')' | '[' | ']' => 0.48,
        'm' | 'w' | 'M' | 'W' | '%' | '#' | '★' | '☆' => 0.88,
        _ if ch.is_ascii_lowercase() => 0.64,
        _ => 0.72,
    }
}

pub(super) fn text_px_width(text: &str, scale: i32) -> i32 {
    if text.is_empty() { 0 } else { (text.chars().count() as i32 * 6 - 1) * scale.max(1) }
}

pub(super) fn ttf_px_h(scale: i32) -> f32 {
    match scale.clamp(1, 6) {
        1 => 18.0,
        2 => 22.0,
        3 => 28.0,
        4 => 38.0,
        5 => 48.0,
        _ => 60.0,
    }
}

/// Visual glyph cap-height in pixels for exact 50% vertical centering across pixel, TTF, and vector fonts.
pub(super) fn text_visual_h(scale: i32, font_style: &str) -> i32 {
    if font_style == "pixel" {
        7 * scale.max(1)
    } else {
        (ttf_px_h(scale) * 0.72).round() as i32
    }
}

/// Visual glyph cap-height in pixels for an exact `px_h` pixel font size.
pub(super) fn text_visual_h_px(px_h: f32, font_style: &str) -> i32 {
    if font_style == "pixel" {
        let sc = (px_h / 7.0).round().clamp(1.0, 12.0) as i32;
        7 * sc
    } else {
        (px_h.clamp(5.0, 240.0) * 0.72).round().max(4.0) as i32
    }
}

pub(super) fn unicode_symbol_advance(ch: char, px_size: f32) -> f32 {
    match ch {
        '★' | '☆' | '✦' | '◆' | '♥' | '✓' | '✕' => px_size * 0.82,
        '•' | '·' => px_size * 0.46,
        '¡' => px_size * 0.36,
        '¿' => px_size * 0.56,
        _ => px_size * 0.62,
    }
}

/// Anti-aliased procedural Unicode symbol fallback (guarantees zero tofu □ for ★, •, ✦, ¡, ¿, etc.).
pub(super) fn draw_unicode_symbol_fallback(
    canvas: &mut Canvas,
    x0: f32,
    y0: f32,
    cap_h: f32,
    px_size: f32,
    ch: char,
    fg: [u8; 3],
    outline: [u8; 3],
) -> f32 {
    let adv = unicode_symbol_advance(ch, px_size);
    let cx = x0 + adv * 0.5;
    let cy = y0 + cap_h * 0.5;
    let fg_luma = (0.2126 * fg[0] as f32 + 0.7152 * fg[1] as f32 + 0.0722 * fg[2] as f32) / 255.0;
    let use_halo = fg_luma >= 0.42;
    match ch {
        '★' | '☆' => {
            let outer_r = (cap_h * 0.54).max(5.0);
            let inner_r = outer_r * 0.42;
            let mut verts = [(0.0f32, 0.0f32); 10];
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * (std::f32::consts::PI / 5.0);
                let r = if i % 2 == 0 { outer_r } else { inner_r };
                verts[i] = (cx + ang.cos() * r, cy + ang.sin() * r);
            }
            let pad = outer_r.ceil() as i32 + 3;
            for py in (cy as i32 - pad)..=(cy as i32 + pad) {
                for px in (cx as i32 - pad)..=(cx as i32 + pad) {
                    let fx = px as f32 + 0.5;
                    let fy = py as f32 + 0.5;
                    let mut inside = false;
                    let mut min_d = f32::MAX;
                    for i in 0..10 {
                        let a = verts[i];
                        let b = verts[(i + 1) % 10];
                        min_d = min_d.min(seg_dist(fx, fy, a.0, a.1, b.0, b.1));
                        if ((a.1 > fy) != (b.1 > fy))
                            && (fx < (b.0 - a.0) * (fy - a.1) / (b.1 - a.1) + a.0)
                        {
                            inside = !inside;
                        }
                    }
                    let fill_cov = if ch == '★' {
                        if inside { 1.0 } else { (1.0 - min_d).clamp(0.0, 1.0) }
                    } else {
                        (1.6 - min_d).clamp(0.0, 1.0)
                    };
                    if use_halo && !inside && min_d < 2.2 {
                        let oc = ((2.2 - min_d) / 1.4).clamp(0.0, 1.0);
                        canvas.blend(px, py, outline, oc * 0.82);
                    }
                    if fill_cov > 0.02 {
                        canvas.blend(px, py, fg, fill_cov);
                    }
                }
            }
        }
        '•' | '·' => {
            let r = if ch == '•' { (cap_h * 0.19).max(2.2) } else { (cap_h * 0.12).max(1.6) };
            let pad = r.ceil() as i32 + 3;
            for py in (cy as i32 - pad)..=(cy as i32 + pad) {
                for px in (cx as i32 - pad)..=(cx as i32 + pad) {
                    let d = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy);
                    if use_halo && d > r && d < r + 2.0 {
                        canvas.blend(px, py, outline, ((r + 2.0 - d) / 1.5).clamp(0.0, 1.0) * 0.8);
                    }
                    if d < r + 0.8 {
                        canvas.blend(px, py, fg, ((r + 0.8 - d) / 1.2).clamp(0.0, 1.0));
                    }
                }
            }
        }
        _ => {
            draw_vector_text_px(canvas, x0.round() as i32, y0.round() as i32, &ch.to_string(), px_size, 0.11, fg, outline);
        }
    }
    adv
}

pub(super) fn styled_text_width(text: &str, scale: i32, font_style: &str) -> i32 {
    if text.is_empty() { return 0; }
    if font_style == "pixel" {
        return text_px_width(text, scale);
    }
    styled_text_width_px(text, ttf_px_h(scale), font_style)
}

fn plain_text_width_px(text: &str, px_h: f32, font_style: &str) -> i32 {
    if text.is_empty() { return 0; }
    let px = px_h.clamp(5.0, 240.0);
    if font_style == "pixel" {
        let sc = (px / 7.0).round().clamp(1.0, 12.0) as i32;
        return text_px_width(text, sc);
    }
    if let Some(ttf) = super::ttf::resolve_ttf_font(font_style) {
        return ttf.measure_text(text, px);
    }
    let total: f32 = text.chars().map(|c| vector_advance(c) * px * 0.62).sum();
    total.round() as i32
}

pub(super) fn styled_text_width_px(text: &str, px_h: f32, font_style: &str) -> i32 {
    if text.is_empty() { return 0; }
    if !has_rich_markup(text) {
        return plain_text_width_px(text, px_h, font_style);
    }
    let (_, icon_adv) = inline_icon_metrics(px_h, font_style);
    let mut total = 0i32;
    for seg in parse_rich_segments(text) {
        match seg {
            RichSeg::Text { s, .. } => total += plain_text_width_px(s, px_h, font_style),
            RichSeg::Icon { .. } => total += icon_adv,
        }
    }
    total
}

/// Polyline strokes in normalized [0..1] x [0..1] glyph box for smooth AA SDF rendering.
/// Each entry is `(x0, y0, x1, y1)` in 0..10 integer coordinates (divided by 10.0).
fn glyph_strokes(ch: char) -> &'static [(u8, u8, u8, u8)] {
    match ch {
        'A' => &[(1, 9, 5, 1), (5, 1, 9, 9), (2, 6, 8, 6)],
        'B' => &[(2, 1, 2, 9), (2, 1, 7, 1), (7, 1, 8, 3), (8, 3, 7, 5), (2, 5, 7, 5), (7, 5, 8, 7), (8, 7, 7, 9), (2, 9, 7, 9)],
        'C' => &[(8, 2, 6, 1), (6, 1, 3, 1), (3, 1, 2, 3), (2, 3, 2, 7), (2, 7, 3, 9), (3, 9, 6, 9), (6, 9, 8, 8)],
        'D' => &[(2, 1, 2, 9), (2, 1, 6, 1), (6, 1, 8, 3), (8, 3, 8, 7), (8, 7, 6, 9), (2, 9, 6, 9)],
        'E' => &[(2, 1, 2, 9), (2, 1, 8, 1), (2, 5, 7, 5), (2, 9, 8, 9)],
        'F' => &[(2, 1, 2, 9), (2, 1, 8, 1), (2, 5, 7, 5)],
        'G' => &[(8, 2, 6, 1), (6, 1, 3, 1), (3, 1, 2, 3), (2, 3, 2, 7), (2, 7, 3, 9), (3, 9, 7, 9), (7, 9, 8, 7), (8, 7, 8, 5), (5, 5, 8, 5)],
        'H' => &[(2, 1, 2, 9), (8, 1, 8, 9), (2, 5, 8, 5)],
        'I' => &[(3, 1, 7, 1), (5, 1, 5, 9), (3, 9, 7, 9)],
        'J' => &[(3, 1, 8, 1), (7, 1, 7, 7), (7, 7, 5, 9), (5, 9, 3, 9), (3, 9, 2, 7)],
        'K' => &[(2, 1, 2, 9), (8, 1, 2, 5), (4, 4, 8, 9)],
        'L' => &[(2, 1, 2, 9), (2, 9, 8, 9)],
        'M' => &[(1, 9, 1, 1), (1, 1, 5, 6), (5, 6, 9, 1), (9, 1, 9, 9)],
        'N' => &[(2, 9, 2, 1), (2, 1, 8, 9), (8, 9, 8, 1)],
        'Ñ' => &[(2, 9, 2, 3), (2, 3, 8, 9), (8, 9, 8, 3), (3, 1, 5, 0), (5, 0, 7, 1)],
        'O' => &[(3, 1, 7, 1), (7, 1, 8, 3), (8, 3, 8, 7), (8, 7, 7, 9), (7, 9, 3, 9), (3, 9, 2, 7), (2, 7, 2, 3), (2, 3, 3, 1)],
        'P' => &[(2, 1, 2, 9), (2, 1, 7, 1), (7, 1, 8, 3), (8, 3, 7, 5), (2, 5, 7, 5)],
        'Q' => &[(3, 1, 7, 1), (7, 1, 8, 3), (8, 3, 8, 7), (8, 7, 7, 9), (7, 9, 3, 9), (3, 9, 2, 7), (2, 7, 2, 3), (2, 3, 3, 1), (6, 6, 9, 9)],
        'R' => &[(2, 1, 2, 9), (2, 1, 7, 1), (7, 1, 8, 3), (8, 3, 7, 5), (2, 5, 7, 5), (5, 5, 8, 9)],
        'S' => &[(8, 2, 6, 1), (6, 1, 3, 1), (3, 1, 2, 3), (2, 3, 3, 5), (3, 5, 7, 5), (7, 5, 8, 7), (8, 7, 7, 9), (7, 9, 3, 9), (3, 9, 2, 8)],
        'T' => &[(1, 1, 9, 1), (5, 1, 5, 9)],
        'U' => &[(2, 1, 2, 7), (2, 7, 4, 9), (4, 9, 6, 9), (6, 9, 8, 7), (8, 7, 8, 1)],
        'V' => &[(1, 1, 5, 9), (5, 9, 9, 1)],
        'W' => &[(1, 1, 3, 9), (3, 9, 5, 4), (5, 4, 7, 9), (7, 9, 9, 1)],
        'X' => &[(2, 1, 8, 9), (8, 1, 2, 9)],
        'Y' => &[(2, 1, 5, 5), (8, 1, 5, 5), (5, 5, 5, 9)],
        'Z' => &[(2, 1, 8, 1), (8, 1, 2, 9), (2, 9, 8, 9)],
        // Lowercase clean geometric sans
        'a' => &[(2, 4, 6, 4), (6, 4, 7, 5), (7, 5, 7, 9), (7, 6, 3, 6), (3, 6, 2, 7), (2, 7, 3, 9), (3, 9, 7, 9)],
        'b' => &[(2, 1, 2, 9), (2, 5, 6, 4), (6, 4, 7, 6), (7, 6, 7, 8), (7, 8, 6, 9), (2, 9, 6, 9)],
        'c' => &[(7, 5, 6, 4), (6, 4, 3, 4), (3, 4, 2, 6), (2, 6, 2, 8), (2, 8, 3, 9), (3, 9, 6, 9), (6, 9, 7, 8)],
        'd' => &[(7, 1, 7, 9), (7, 5, 3, 4), (3, 4, 2, 6), (2, 6, 2, 8), (2, 8, 3, 9), (3, 9, 7, 9)],
        'e' => &[(2, 6, 7, 6), (7, 6, 7, 5), (7, 5, 6, 4), (6, 4, 3, 4), (3, 4, 2, 6), (2, 6, 2, 8), (2, 8, 4, 9), (4, 9, 7, 9)],
        'f' => &[(7, 1, 5, 1), (5, 1, 4, 2), (4, 2, 4, 9), (2, 4, 7, 4)],
        'g' => &[(7, 4, 3, 4), (3, 4, 2, 6), (2, 6, 3, 8), (3, 8, 7, 8), (7, 4, 7, 9), (7, 9, 5, 10), (5, 10, 2, 10)],
        'h' => &[(2, 1, 2, 9), (2, 5, 4, 4), (4, 4, 6, 4), (6, 4, 7, 6), (7, 6, 7, 9)],
        'i' => &[(5, 1, 5, 2), (5, 4, 5, 9)],
        'j' => &[(6, 1, 6, 2), (6, 4, 6, 9), (6, 9, 4, 10), (4, 10, 2, 9)],
        'k' => &[(2, 1, 2, 9), (7, 4, 2, 7), (4, 6, 7, 9)],
        'l' => &[(5, 1, 5, 9)],
        'm' => &[(1, 4, 1, 9), (1, 5, 3, 4), (3, 4, 5, 5), (5, 5, 5, 9), (5, 5, 7, 4), (7, 4, 9, 5), (9, 5, 9, 9)],
        'n' => &[(2, 4, 2, 9), (2, 5, 4, 4), (4, 4, 6, 4), (6, 4, 7, 6), (7, 6, 7, 9)],
        'ñ' => &[(2, 4, 2, 9), (2, 5, 4, 4), (4, 4, 6, 4), (6, 4, 7, 6), (7, 6, 7, 9), (3, 2, 5, 1), (5, 1, 7, 2)],
        'o' => &[(3, 4, 6, 4), (6, 4, 7, 6), (7, 6, 7, 8), (7, 8, 6, 9), (6, 9, 3, 9), (3, 9, 2, 8), (2, 8, 2, 6), (2, 6, 3, 4)],
        'p' => &[(2, 4, 2, 10), (2, 4, 6, 4), (6, 4, 7, 6), (7, 6, 6, 8), (2, 8, 6, 8)],
        'q' => &[(7, 4, 7, 10), (7, 4, 3, 4), (3, 4, 2, 6), (2, 6, 3, 8), (3, 8, 7, 8)],
        'r' => &[(3, 4, 3, 9), (3, 6, 5, 4), (5, 4, 7, 4)],
        's' => &[(7, 4, 3, 4), (3, 4, 2, 5), (2, 5, 3, 6), (3, 6, 6, 7), (6, 7, 7, 8), (7, 8, 6, 9), (6, 9, 2, 9)],
        't' => &[(4, 2, 4, 8), (4, 8, 6, 9), (6, 9, 7, 9), (2, 4, 7, 4)],
        'u' => &[(2, 4, 2, 8), (2, 8, 4, 9), (4, 9, 7, 9), (7, 4, 7, 9)],
        'v' => &[(2, 4, 5, 9), (5, 9, 8, 4)],
        'w' => &[(1, 4, 3, 9), (3, 9, 5, 5), (5, 5, 7, 9), (7, 9, 9, 4)],
        'x' => &[(2, 4, 7, 9), (7, 4, 2, 9)],
        'y' => &[(2, 4, 5, 8), (8, 4, 4, 10)],
        'z' => &[(2, 4, 7, 4), (7, 4, 2, 9), (2, 9, 7, 9)],
        // Digits & symbols
        '0' => &[(3, 1, 7, 1), (7, 1, 8, 3), (8, 3, 8, 7), (8, 7, 7, 9), (7, 9, 3, 9), (3, 9, 2, 7), (2, 7, 2, 3), (2, 3, 3, 1), (3, 7, 7, 3)],
        '1' => &[(3, 3, 5, 1), (5, 1, 5, 9), (3, 9, 7, 9)],
        '2' => &[(2, 3, 4, 1), (4, 1, 7, 1), (7, 1, 8, 3), (8, 3, 2, 9), (2, 9, 8, 9)],
        '3' => &[(2, 1, 7, 1), (7, 1, 8, 3), (8, 3, 6, 5), (4, 5, 6, 5), (6, 5, 8, 7), (8, 7, 7, 9), (7, 9, 2, 9)],
        '4' => &[(7, 9, 7, 1), (7, 1, 2, 6), (2, 6, 8, 6)],
        '5' => &[(8, 1, 2, 1), (2, 1, 2, 5), (2, 5, 7, 5), (7, 5, 8, 7), (8, 7, 7, 9), (7, 9, 2, 9)],
        '6' => &[(7, 1, 3, 1), (3, 1, 2, 4), (2, 4, 2, 7), (2, 7, 3, 9), (3, 9, 7, 9), (7, 9, 8, 7), (8, 7, 7, 5), (7, 5, 2, 5)],
        '7' => &[(2, 1, 8, 1), (8, 1, 4, 9)],
        '8' => &[(3, 1, 7, 1), (7, 1, 8, 3), (8, 3, 7, 5), (3, 5, 7, 5), (3, 5, 2, 3), (2, 3, 3, 1), (7, 5, 8, 7), (8, 7, 7, 9), (7, 9, 3, 9), (3, 9, 2, 7), (2, 7, 3, 5)],
        '9' => &[(8, 5, 3, 5), (3, 5, 2, 3), (2, 3, 3, 1), (3, 1, 7, 1), (7, 1, 8, 3), (8, 3, 8, 7), (8, 7, 6, 9), (6, 9, 3, 9)],
        '-' => &[(2, 5, 8, 5)],
        '+' => &[(2, 5, 8, 5), (5, 2, 5, 8)],
        '.' => &[(5, 8, 5, 9)],
        ',' => &[(5, 8, 4, 10)],
        ':' => &[(5, 3, 5, 4), (5, 8, 5, 9)],
        '/' => &[(2, 9, 8, 1)],
        '!' => &[(5, 1, 5, 6), (5, 8, 5, 9)],
        '?' => &[(2, 3, 4, 1), (4, 1, 7, 1), (7, 1, 8, 3), (8, 3, 5, 5), (5, 5, 5, 6), (5, 8, 5, 9)],
        '%' => &[(2, 9, 8, 1), (2, 2, 3, 2), (7, 8, 8, 8)],
        '#' => &[(3, 1, 3, 9), (7, 1, 7, 9), (1, 4, 9, 4), (1, 6, 9, 6)],
        '$' => &[(5, 0, 5, 10), (8, 2, 3, 2), (3, 2, 2, 4), (2, 4, 8, 6), (8, 6, 7, 8), (7, 8, 2, 8)],
        '(' => &[(6, 1, 4, 4), (4, 4, 4, 6), (4, 6, 6, 9)],
        ')' => &[(4, 1, 6, 4), (6, 4, 6, 6), (6, 6, 4, 9)],
        '[' => &[(6, 1, 4, 1), (4, 1, 4, 9), (4, 9, 6, 9)],
        ']' => &[(4, 1, 6, 1), (6, 1, 6, 9), (6, 9, 4, 9)],
        '_' => &[(1, 9, 9, 9)],
        '=' => &[(2, 4, 8, 4), (2, 6, 8, 6)],
        '*' => &[(5, 2, 5, 8), (2, 3, 8, 7), (8, 3, 2, 7)],
        '\'' => &[(5, 1, 5, 3)],
        '<' => &[(7, 2, 3, 5), (3, 5, 7, 8)],
        '>' => &[(3, 2, 7, 5), (7, 5, 3, 8)],
        '|' => &[(5, 1, 5, 9)],
        '¡' => &[(5, 1, 5, 2), (5, 4, 5, 9)],
        '¿' => &[(5, 1, 5, 2), (5, 4, 5, 5), (5, 5, 2, 7), (2, 7, 3, 9), (3, 9, 6, 9), (6, 9, 8, 7)],
        '•' | '·' => &[(4, 5, 6, 5), (5, 4, 5, 6)],
        '★' | '☆' => &[(5, 1, 2, 9), (2, 9, 9, 4), (9, 4, 1, 4), (1, 4, 8, 9), (8, 9, 5, 1)],
        _ => &[],
    }
}

#[inline]
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

fn draw_vector_text_px(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    text: &str,
    px_h: f32,
    weight: f32,
    fg: [u8; 3],
    outline: [u8; 3],
) {
    let px = px_h.clamp(5.0, 240.0);
    let h = px * 0.72;
    let stroke_r = (h * weight).clamp(1.1, 6.0);
    let out_r = stroke_r + (h * 0.085).clamp(1.0, 3.2);
    let pad = (out_r + 2.5).ceil() as i32;
    let mut cursor_x = x0 as f32;

    for ch in text.chars() {
        if matches!(ch, '★' | '☆' | '•' | '·') {
            cursor_x += draw_unicode_symbol_fallback(canvas, cursor_x, y0 as f32, h, px, ch, fg, outline);
            continue;
        }
        let adv = vector_advance(ch) * h;
        let base_ch = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'Á' | 'À' | 'Ä' | 'Â' => 'A',
            'É' | 'È' | 'Ë' | 'Ê' => 'E',
            'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
            'Ó' | 'Ò' | 'Ö' | 'Ô' => 'O',
            'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
            other => other,
        };
        let strokes = glyph_strokes(base_ch);
        if strokes.is_empty() {
            cursor_x += adv;
            continue;
        }
        let gw = (adv * 0.94).max(h * 0.45);
        let gx0 = cursor_x;
        let gy0 = y0 as f32;
        let min_x = (gx0 - pad as f32).floor() as i32;
        let max_x = (gx0 + gw + pad as f32).ceil() as i32;
        let min_y = (gy0 - pad as f32).floor() as i32;
        let max_y = (gy0 + h + pad as f32).ceil() as i32;

        let fg_luma = (0.2126 * fg[0] as f32 + 0.7152 * fg[1] as f32 + 0.0722 * fg[2] as f32) / 255.0;
        let use_halo = fg_luma >= 0.42;
        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let mut d = 1e6f32;
                for &(ax, ay, bx, by) in strokes {
                    let sd = seg_dist(
                        fx, fy,
                        gx0 + ax as f32 * 0.1 * gw,
                        gy0 + ay as f32 * 0.1 * h,
                        gx0 + bx as f32 * 0.1 * gw,
                        gy0 + by as f32 * 0.1 * h,
                    );
                    if sd < d { d = sd; }
                }
                if d > out_r + 1.2 { continue; }
                if d <= stroke_r + 0.8 {
                    let cov = ((stroke_r + 0.8 - d) / 1.4).clamp(0.0, 1.0);
                    if cov >= 0.99 {
                        canvas.put(px, py, fg);
                    } else {
                        if use_halo {
                            let ocov = ((out_r + 0.8 - d) / 1.4).clamp(0.0, 1.0);
                            canvas.blend(px, py, outline, ocov * 0.85);
                        }
                        canvas.blend(px, py, fg, cov);
                    }
                } else if use_halo {
                    let ocov = ((out_r + 0.8 - d) / 1.4).clamp(0.0, 1.0);
                    canvas.blend(px, py, outline, ocov * 0.85);
                }
            }
        }
        cursor_x += adv;
    }
}

pub(super) fn draw_styled_text(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    text: &str,
    scale: i32,
    font_style: &str,
    fg: [u8; 3],
    outline: [u8; 3],
) {
    if font_style == "pixel" {
        super::draw::draw_pixel_text(canvas, x0, y0, text, scale, fg, outline);
        return;
    }
    draw_styled_text_px(canvas, x0, y0, text, ttf_px_h(scale), font_style, fg, outline);
}

fn draw_plain_text_px_ex(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    text: &str,
    px_h: f32,
    font_style: &str,
    fg: [u8; 3],
    outline: [u8; 3],
    stroke_override: f32,
) {
    if text.is_empty() { return; }
    let px = px_h.clamp(5.0, 240.0);
    if font_style.to_ascii_lowercase().contains("italic") {
        let base_style = font_style
            .trim()
            .strip_suffix("_italic")
            .or_else(|| font_style.trim().strip_suffix("-italic"))
            .unwrap_or("bold");
        let base_style = if base_style.is_empty() || base_style.eq_ignore_ascii_case("italic") { "bold" } else { base_style };
        let tw = plain_text_width_px(text, px, base_style).max(8);
        let th = text_visual_h_px(px, base_style).max(8);
        let pad_x = (px * 0.34).ceil() as i32 + stroke_override.abs().ceil() as i32 + 12;
        let pad_y = (px * 0.25).ceil() as i32 + stroke_override.abs().ceil() as i32 + 10;
        let sw = (tw + pad_x * 2).min(2048) as usize;
        let sh = (th + pad_y * 2).min(512) as usize;
        let mut scratch = Canvas::new_transparent(sw, sh);
        draw_plain_text_px_ex(&mut scratch, pad_x, pad_y, text, px, base_style, fg, outline, stroke_override);
        let mid_y = pad_y as f32 + th as f32 * 0.5;
        let slant = 0.20f32;
        let ox = x0 - pad_x;
        let oy = y0 - pad_y;
        for sy in 0..sh {
            let shift = (mid_y - sy as f32) * slant;
            let s_row = sy * sw;
            for sx in 0..sw {
                let src_xf = sx as f32 - shift;
                let ix = src_xf.floor() as i32;
                let frac = src_xf - ix as f32;
                if ix < 0 || ix + 1 >= sw as i32 {
                    continue;
                }
                let i0 = (s_row + ix as usize) * 4;
                let i1 = i0 + 4;
                let a0 = scratch.px[i0 + 3] as f32;
                let a1 = scratch.px[i1 + 3] as f32;
                let a = a0 * (1.0 - frac) + a1 * frac;
                if a <= 1.0 {
                    continue;
                }
                let inv_a = 1.0 / a;
                let r = ((scratch.px[i0] as f32 * a0 * (1.0 - frac) + scratch.px[i1] as f32 * a1 * frac) * inv_a).round().clamp(0.0, 255.0) as u8;
                let g = ((scratch.px[i0 + 1] as f32 * a0 * (1.0 - frac) + scratch.px[i1 + 1] as f32 * a1 * frac) * inv_a).round().clamp(0.0, 255.0) as u8;
                let b = ((scratch.px[i0 + 2] as f32 * a0 * (1.0 - frac) + scratch.px[i1 + 2] as f32 * a1 * frac) * inv_a).round().clamp(0.0, 255.0) as u8;
                canvas.blend(ox + sx as i32, oy + sy as i32, [r, g, b], a / 255.0);
            }
        }
        return;
    }
    if font_style == "pixel" {
        let sc = (px / 7.0).round().clamp(1.0, 12.0) as i32;
        super::draw::draw_pixel_text(canvas, x0, y0, text, sc, fg, outline);
        return;
    }
    if let Some(ttf) = super::ttf::resolve_ttf_font(font_style) {
        ttf.draw_text_ex(canvas, x0, y0, text, px, fg, outline, stroke_override);
        return;
    }
    match font_style {
        "sans" | "smooth" | "nunito" | "montserrat" | "buildersans" => {
            draw_vector_text_px(canvas, x0, y0, text, px, 0.085, fg, outline);
        }
        _ => {
            draw_vector_text_px(canvas, x0, y0, text, px, 0.135, fg, outline);
        }
    }
}

pub(super) fn draw_styled_text_px(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    text: &str,
    px_h: f32,
    font_style: &str,
    fg: [u8; 3],
    outline: [u8; 3],
) {
    draw_styled_text_px_ex(canvas, x0, y0, text, px_h, font_style, fg, outline, 0.0);
}

pub(super) fn draw_styled_text_px_ex(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    text: &str,
    px_h: f32,
    font_style: &str,
    fg: [u8; 3],
    outline: [u8; 3],
    stroke_override: f32,
) {
    if !has_rich_markup(text) {
        draw_plain_text_px_ex(canvas, x0, y0, text, px_h, font_style, fg, outline, stroke_override);
        return;
    }
    let cap_h = text_visual_h_px(px_h, font_style);
    let (icon_r, icon_adv) = inline_icon_metrics(px_h, font_style);
    let mut cur_x = x0;
    for seg in parse_rich_segments(text) {
        match seg {
            RichSeg::Text { s, color } => {
                draw_plain_text_px_ex(canvas, cur_x, y0, s, px_h, font_style, color.unwrap_or(fg), outline, stroke_override);
                cur_x += plain_text_width_px(s, px_h, font_style);
            }
            RichSeg::Icon { name, color } => {
                draw_vector_icon(canvas, name, cur_x + icon_r, y0 + cap_h / 2, icon_r, color.unwrap_or(fg), outline);
                cur_x += icon_adv;
            }
        }
    }
}

/// Word-wrap text into lines fitting within `max_w` pixels at exact font height `px_h`,
/// preserving active `[#RRGGBB]` color spans across line breaks.
pub(super) fn wrap_text_lines_px(text: &str, px_h: f32, font_style: &str, max_w: i32) -> Vec<String> {
    let limit = max_w.max(24);
    let rich = has_rich_markup(text);
    let mut wrapped: Vec<String> = Vec::new();
    for para in text.split('\n') {
        if para.trim().is_empty() {
            wrapped.push(String::new());
            continue;
        }
        let mut cur = String::new();
        let mut active_colors: Vec<String> = Vec::new();
        for word in para.split_whitespace() {
            let cand = if cur.is_empty() {
                if rich && !active_colors.is_empty() {
                    format!("{}{}", active_colors.last().unwrap(), word)
                } else {
                    word.to_string()
                }
            } else {
                format!("{} {}", cur, word)
            };
            if !cur.is_empty() && styled_text_width_px(&cand, px_h, font_style) > limit {
                wrapped.push(cur);
                cur = if rich && !active_colors.is_empty() {
                    format!("{}{}", active_colors.last().unwrap(), word)
                } else {
                    word.to_string()
                };
            } else {
                cur = cand;
            }
            if rich {
                let wb = word.as_bytes();
                let mut wi = 0usize;
                while wi < wb.len() {
                    if wi + 3 <= wb.len() && &wb[wi..wi + 3] == b"[/]" {
                        active_colors.pop();
                        wi += 3;
                    } else if wi + 9 <= wb.len()
                        && wb[wi] == b'['
                        && wb[wi + 1] == b'#'
                        && wb[wi + 8] == b']'
                        && wb[wi + 2..wi + 8].iter().all(|b| b.is_ascii_hexdigit())
                    {
                        active_colors.push(word[wi..wi + 9].to_string());
                        wi += 9;
                    } else {
                        wi += 1;
                    }
                }
            }
        }
        if !cur.is_empty() {
            wrapped.push(cur);
        }
    }
    if wrapped.is_empty() {
        wrapped.push(String::new());
    }
    wrapped
}

/// Truncate a single line with `...` ellipsis if it exceeds `max_w` pixels (markup-safe).
pub(super) fn truncate_ellipsis_px(line: &str, px_h: f32, font_style: &str, max_w: i32) -> String {
    let limit = max_w.max(16);
    if styled_text_width_px(line, px_h, font_style) <= limit {
        return line.to_string();
    }
    let dots = "...";
    if plain_text_width_px(dots, px_h, font_style) >= limit {
        return dots.to_string();
    }
    let clean = if has_rich_markup(line) { strip_rich_markup(line) } else { line.to_string() };
    let chars: Vec<char> = clean.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        let mut cand: String = chars[..mid].iter().collect();
        cand.push_str(dots);
        if plain_text_width_px(&cand, px_h, font_style) <= limit {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    while out.ends_with(' ') {
        out.pop();
    }
    out.push_str(dots);
    out
}

/// Auto-fit text inside `max_w` (proportional downscaling + ellipsis fallback if still wider at minimum readable size).
pub(super) fn draw_styled_text_fit_px(
    canvas: &mut Canvas,
    box_x: i32,
    y0: i32,
    max_w: i32,
    align: &str,
    text: &str,
    px_h: f32,
    font_style: &str,
    fg: [u8; 3],
    outline: [u8; 3],
    allow_shrink: bool,
) {
    draw_styled_text_fit_px_ex(canvas, box_x, y0, max_w, align, text, px_h, font_style, fg, outline, allow_shrink, 0.0);
}

pub(super) fn draw_styled_text_fit_px_ex(
    canvas: &mut Canvas,
    box_x: i32,
    y0: i32,
    max_w: i32,
    align: &str,
    text: &str,
    px_h: f32,
    font_style: &str,
    fg: [u8; 3],
    outline: [u8; 3],
    allow_shrink: bool,
    stroke_override: f32,
) {
    let safe_w = max_w.max(16);
    let base_px = px_h.clamp(5.0, 240.0);
    let raw_w = styled_text_width_px(text, base_px, font_style);
    if raw_w <= safe_w {
        let lx = match align {
            "right" => box_x + safe_w - raw_w,
            "center" => box_x + (safe_w - raw_w) / 2,
            _ => box_x,
        };
        draw_styled_text_px_ex(canvas, lx, y0, text, base_px, font_style, fg, outline, stroke_override);
        return;
    }
    if !allow_shrink {
        let trunc = truncate_ellipsis_px(text, base_px, font_style, safe_w);
        let tw = styled_text_width_px(&trunc, base_px, font_style);
        let lx = match align {
            "right" => box_x + safe_w - tw,
            "center" => box_x + (safe_w - tw) / 2,
            _ => box_x,
        };
        draw_styled_text_px_ex(canvas, lx, y0, &trunc, base_px, font_style, fg, outline, stroke_override);
        return;
    }
    let min_px = if font_style == "pixel" { 7.0 } else { 9.0 };
    let eff_px = (base_px * (safe_w as f32 / raw_w.max(1) as f32)).clamp(min_px, base_px);
    let eff_w = styled_text_width_px(text, eff_px, font_style);
    let dy = ((text_visual_h_px(base_px, font_style) - text_visual_h_px(eff_px, font_style)) / 2).max(0);
    if eff_w > safe_w {
        let trunc = truncate_ellipsis_px(text, eff_px, font_style, safe_w);
        let tw = styled_text_width_px(&trunc, eff_px, font_style);
        let lx = match align {
            "right" => box_x + safe_w - tw,
            "center" => box_x + (safe_w - tw) / 2,
            _ => box_x,
        };
        draw_styled_text_px_ex(canvas, lx, y0 + dy, &trunc, eff_px, font_style, fg, outline, stroke_override);
    } else {
        let lx = match align {
            "right" => box_x + safe_w - eff_w,
            "center" => box_x + (safe_w - eff_w) / 2,
            _ => box_x,
        };
        draw_styled_text_px_ex(canvas, lx, y0 + dy, text, eff_px, font_style, fg, outline, stroke_override);
    }
}
