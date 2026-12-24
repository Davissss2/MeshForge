// Multi-Format Web & Vector UI Exporters:
// 1) Editable SVG (.svg) for Figma / Illustrator / Inkscape / Web
// 2) Production Responsive HTML+CSS (.html) with all freeform layers, glassmorphism & animations
// 3) W3C Design Tokens (tokens.json + tokens.css)

use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

use meshforge_engine::textures::encode_png;

use super::draw::RenderedIcon;
use super::engine_export::grid_start_y;
use super::font::{rich_to_html, strip_rich_markup};
use super::icons2d::svg_icon_path;
use super::img_decode::encode_base64;
use super::types::{UiGridSpec, UiLayer};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn non_empty<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if s.trim().is_empty() { fallback } else { s }
}

fn icon_data_uri(icon: &RenderedIcon) -> String {
    let png = encode_png(icon.w, icon.h, &icon.rgba);
    format!("data:image/png;base64,{}", encode_base64(&png))
}

fn svg_layer_fill(defs: &mut String, id: &str, top: &str, bot: &str, angle: f32) -> String {
    if top == bot && angle >= 0.0 {
        return top.to_string();
    }
    let gid = format!("g_{}", id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>());
    if angle < -0.5 {
        defs.push_str(&format!(
            "  <radialGradient id=\"{gid}\" cx=\"50%\" cy=\"50%\" r=\"65%\"><stop offset=\"0%\" stop-color=\"{top}\"/><stop offset=\"100%\" stop-color=\"{bot}\"/></radialGradient>\n"
        ));
    } else {
        let rad = angle.to_radians();
        let (x2, y2) = ((50.0 + rad.sin() * 50.0).round(), (50.0 + rad.cos() * 50.0).round());
        let (x1, y1) = (100.0 - x2, 100.0 - y2);
        defs.push_str(&format!(
            "  <linearGradient id=\"{gid}\" x1=\"{x1}%\" y1=\"{y1}%\" x2=\"{x2}%\" y2=\"{y2}%\"><stop offset=\"0%\" stop-color=\"{top}\"/><stop offset=\"100%\" stop-color=\"{bot}\"/></linearGradient>\n"
        ));
    }
    format!("url(#{})", gid)
}

/// Builds a clean, editable Figma-ready SVG document of the complete UI (including embedded 3D icons).
pub(super) fn build_ui_svg(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    card_icons: &[Arc<RenderedIcon>],
    layer_icons: &[Option<Arc<RenderedIcon>>],
) -> String {
    let mut defs = String::from(
        "  <filter id=\"mf_shadow\" x=\"-15%\" y=\"-15%\" width=\"130%\" height=\"140%\"><feDropShadow dx=\"0\" dy=\"5\" stdDeviation=\"5\" flood-color=\"#040814\" flood-opacity=\"0.45\"/></filter>\n",
    );
    let mut body = String::new();

    // Canvas background
    body.push_str(&format!(
        "  <rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{bg}\" stroke=\"{brd}\" stroke-width=\"4\"/>\n",
        w = sheet_w, h = sheet_h, bg = esc(&spec.theme.outer_bg), brd = esc(&spec.theme.outer_border_hi)
    ));

    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let inner_w = sheet_w.saturating_sub(pad * 2);
    let mut cur_y = pad;

    if let Some(ref hdr) = spec.header {
        let fill = svg_layer_fill(&mut defs, "hdr", non_empty(&hdr.bg_top, &spec.theme.card_bg_top), non_empty(&hdr.bg_bot, &spec.theme.card_bg_bot), 0.0);
        body.push_str(&format!(
            "  <g id=\"Header\"><rect x=\"{pad}\" y=\"{cur_y}\" width=\"{inner_w}\" height=\"64\" rx=\"6\" fill=\"{fill}\" stroke=\"{b}\" stroke-width=\"2\"/>\
            <text x=\"{tx}\" y=\"{ty}\" fill=\"#ffffff\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"800\" font-size=\"24\">{title}</text></g>\n",
            b = esc(&spec.theme.outer_border_hi), tx = pad + 18, ty = cur_y + 40, title = esc(&hdr.title)
        ));
        cur_y += 64 + gap;
    }

    if let Some(ref tb) = spec.tab_bar {
        if !tb.tabs.is_empty() {
            let n = tb.tabs.len() as u32;
            let tw = (inner_w.saturating_sub((n - 1) * 6)) / n;
            body.push_str("  <g id=\"TabBar\">\n");
            for (i, label) in tb.tabs.iter().enumerate() {
                let tx = pad + i as u32 * (tw + 6);
                let fill = if i == tb.active { &spec.theme.outer_border_hi } else { &spec.theme.card_bg_top };
                body.push_str(&format!(
                    "    <rect x=\"{tx}\" y=\"{cur_y}\" width=\"{tw}\" height=\"44\" rx=\"6\" fill=\"{fill}\" stroke=\"{b}\" stroke-width=\"2\"/>\
                    <text x=\"{cx}\" y=\"{cy}\" text-anchor=\"middle\" fill=\"#ffffff\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"700\" font-size=\"16\">{lbl}</text>\n",
                    fill = esc(fill), b = esc(&spec.theme.card_border), cx = tx + tw / 2, cy = cur_y + 28, lbl = esc(label)
                ));
            }
            body.push_str("  </g>\n");
        }
    }

    let gy0 = grid_start_y(spec);
    if !spec.cards.is_empty() {
        let card_fill = svg_layer_fill(&mut defs, "card_base", &spec.theme.card_bg_top, &spec.theme.card_bg_bot, 0.0);
        body.push_str("  <g id=\"CardGrid\">\n");
        for (idx, card) in spec.cards.iter().enumerate() {
            let (c, r) = (idx as u32 % cols, idx as u32 / cols);
            let x = pad + c * (cw + gap);
            let y = gy0 + r * (ch + gap);
            let brd = card.rarity.as_deref().unwrap_or(&spec.theme.card_border);
            body.push_str(&format!(
                "    <g id=\"Card_{:02}\"><rect x=\"{x}\" y=\"{y}\" width=\"{cw}\" height=\"{ch}\" rx=\"6\" fill=\"{card_fill}\" stroke=\"{brd}\" stroke-width=\"3\"/>",
                idx + 1, brd = esc(brd)
            ));
            if let Some(icon) = card_icons.get(idx) {
                let uri = icon_data_uri(icon);
                body.push_str(&format!(
                    "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"{}\" preserveAspectRatio=\"xMidYMid meet\"/>",
                    x + 12, y + 20, cw.saturating_sub(24), ch.saturating_sub(28), uri
                ));
            }
            body.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"3\" paint-order=\"stroke\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"900\" font-size=\"22\">{}</text></g>\n",
                x + 12, y + 30, esc(&spec.theme.badge_fg), esc(&spec.theme.badge_outline), esc(&card.badge)
            ));
        }
        body.push_str("  </g>\n");
    }

    // Skill-tree connectors behind nodes
    for l in &spec.layers {
        if l.visible && l.kind == "skill_node" && !l.extra.is_empty() {
            for pid in l.extra.split(',') {
                if let Some(p) = spec.layers.iter().find(|o| o.id == pid.trim()) {
                    let col = non_empty(&l.accent, &spec.theme.card_corner_accent);
                    body.push_str(&format!(
                        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"4\" stroke-linecap=\"round\"/>\n",
                        p.x + p.w / 2, p.y + p.h / 2, l.x + l.w / 2, l.y + l.h / 2, esc(col)
                    ));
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
    for (idx, l) in spec.layers.iter().enumerate() {
        if l.visible && l.clip_children {
            defs.push_str(&format!(
                "  <clipPath id=\"cp_{idx}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"/></clipPath>\n",
                l.x, l.y, l.w, l.h, l.radius_px
            ));
        }
    }

    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let top = non_empty(&l.bg_top, &spec.theme.card_bg_top);
        let bot = non_empty(&l.bg_bot, &spec.theme.card_bg_bot);
        let brd = non_empty(&l.border, &spec.theme.card_border);
        let acc = non_empty(&l.accent, brd);
        let fg = non_empty(&l.fg, "#ffffff");
        let fill = svg_layer_fill(&mut defs, &format!("l{}_{}", idx, l.id), top, bot, l.grad_angle);
        let sw = l.stroke_px.max(2);
        let op = l.opacity.clamp(0.05, 1.0);
        let filt = if l.shadow { " filter=\"url(#mf_shadow)\"" } else { "" };
        let tf = if l.skew_px != 0 {
            let deg = (-(l.skew_px as f32) / l.h.max(1) as f32).atan().to_degrees();
            format!(" transform=\"skewX({:.1})\"", deg)
        } else {
            String::new()
        };
        let mut clip_attr = String::new();
        let mut cur_pid = l.parent_id.as_deref();
        for _ in 0..16 {
            let Some(pid) = cur_pid else { break; };
            let Some(&pidx) = id_to_idx.get(pid) else { break; };
            if spec.layers[pidx].clip_children {
                clip_attr = format!(" clip-path=\"url(#cp_{pidx})\"");
                break;
            }
            cur_pid = spec.layers[pidx].parent_id.as_deref();
        }
        let fsize = if l.font_px > 0.5 {
            l.font_px.round().clamp(6.0, 240.0) as i32
        } else {
            (l.font_scale.clamp(1, 6) * 7) as i32
        };
        let lid = esc(&l.id);

        body.push_str(&format!("  <g id=\"{lid}\" opacity=\"{op:.2}\"{tf}{clip_attr}>\n"));
        match l.kind.as_str() {
            "icon3d" | "image" => {
                if let Some(Some(icon)) = layer_icons.get(idx) {
                    body.push_str(&format!(
                        "    <image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"{}\" preserveAspectRatio=\"xMidYMid meet\"{filt}/>\n",
                        l.x, l.y, l.w, l.h, icon_data_uri(icon)
                    ));
                }
            }
            "icon2d" => {
                let s = (l.w.min(l.h) as f32) / 24.0;
                let ox = l.x as f32 + (l.w as f32 - 24.0 * s) * 0.5;
                let oy = l.y as f32 + (l.h as f32 - 24.0 * s) * 0.5;
                let path = svg_icon_path(if l.icon.is_empty() { &l.text } else { &l.icon });
                body.push_str(&format!(
                    "    <path d=\"{path}\" fill=\"{fg}\" stroke=\"{brd}\" stroke-width=\"1.2\" transform=\"translate({ox:.1},{oy:.1}) scale({s:.3})\"/>\n",
                    fg = esc(fg), brd = esc(brd)
                ));
            }
            "path" => {
                let d = if !l.path_data.is_empty() { l.path_data.as_str() } else { l.text.as_str() };
                if !d.is_empty() {
                    body.push_str(&format!(
                        "    <path d=\"{}\" transform=\"translate({},{})\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{sw}\"{filt}/>\n",
                        esc(d), l.x, l.y, esc(brd)
                    ));
                }
            }
            "text" => {
                for (li, line) in strip_rich_markup(&l.text).split('\n').enumerate() {
                    body.push_str(&format!(
                        "    <text x=\"{}\" y=\"{}\" fill=\"{}\" stroke=\"#0b0d14\" stroke-width=\"3\" paint-order=\"stroke\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"800\" font-size=\"{fsize}\">{}</text>\n",
                        l.x, l.y + fsize + li as i32 * (fsize + 6), esc(fg), esc(line)
                    ));
                }
            }
            "bar" => {
                let fw = ((l.w - 6) as f32 * l.value.clamp(0.0, 1.0)).round() as i32;
                body.push_str(&format!(
                    "    <rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{r}\" fill=\"#0c1422\" stroke=\"{brd}\" stroke-width=\"2\"/>\n\
                     <rect x=\"{fx}\" y=\"{fy}\" width=\"{fw}\" height=\"{fh}\" rx=\"{r2}\" fill=\"{acc}\"/>\n\
                     <text x=\"{tx}\" y=\"{ty}\" fill=\"{fg}\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"700\" font-size=\"{fs}\">{txt}</text>\n",
                    x = l.x, y = l.y, w = l.w, h = l.h, r = l.radius_px.min(12), brd = esc(brd),
                    fx = l.x + 3, fy = l.y + 3, fw = fw.max(0), fh = (l.h - 6).max(4), r2 = l.radius_px.saturating_sub(2).min(10),
                    acc = esc(acc), tx = l.x + 10, ty = l.y + l.h / 2 + 5, fg = esc(fg), fs = (l.h / 2).clamp(11, 20), txt = esc(&strip_rich_markup(&l.text))
                ));
            }
            "radial" => {
                let cx = l.x + l.w / 2;
                let cy = l.y + l.h / 2;
                let r = (l.w.min(l.h) / 2 - 8).max(8) as f32;
                let circ = std::f32::consts::TAU * r;
                let dash = circ * l.value.clamp(0.0, 1.0);
                body.push_str(&format!(
                    "    <circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r:.1}\" fill=\"none\" stroke=\"#141e30\" stroke-width=\"10\"/>\n\
                     <circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{acc}\" stroke-width=\"10\" stroke-dasharray=\"{dash:.1} {circ:.1}\" transform=\"rotate(-90 {cx} {cy})\" stroke-linecap=\"round\"/>\n\
                     <text x=\"{cx}\" y=\"{ty}\" text-anchor=\"middle\" fill=\"{fg}\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"800\" font-size=\"{fsize}\">{txt}</text>\n",
                    acc = esc(acc), ty = cy + fsize / 3, fg = esc(fg), txt = esc(&strip_rich_markup(&l.text))
                ));
            }
            "divider" => {
                body.push_str(&format!("    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n", l.x, l.y, l.w, l.h.max(2), esc(brd)));
            }
            _ => {
                if !l.path_data.is_empty() {
                    body.push_str(&format!(
                        "    <path d=\"{}\" transform=\"translate({},{})\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{sw}\"{filt}/>\n",
                        esc(&l.path_data), l.x, l.y, esc(brd)
                    ));
                } else {
                    let rx = if l.kind == "skill_node" || l.kind == "minimap" { (l.w.min(l.h) / 2) as u32 } else { l.radius_px };
                    body.push_str(&format!(
                        "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{rx}\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{sw}\"{filt}/>\n",
                        l.x, l.y, l.w, l.h, esc(if l.kind == "slot" || l.kind == "tooltip" || l.kind == "dialogue" || l.kind == "skill_node" { acc } else { brd })
                    ));
                }
                if let Some(Some(icon)) = layer_icons.get(idx) {
                    body.push_str(&format!(
                        "    <image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"{}\" preserveAspectRatio=\"xMidYMid meet\"/>\n",
                        l.x + 6, l.y + 6, (l.w - 12).max(8), (l.h - 12).max(8), icon_data_uri(icon)
                    ));
                } else if !l.icon.is_empty() {
                    let s = ((l.h.min(l.w) as f32) * 0.42) / 24.0;
                    let ox = l.x as f32 + 12.0;
                    let oy = l.y as f32 + (l.h as f32 - 24.0 * s) * 0.5;
                    body.push_str(&format!(
                        "    <path d=\"{}\" fill=\"{}\" transform=\"translate({ox:.1},{oy:.1}) scale({s:.3})\"/>\n",
                        svg_icon_path(&l.icon), esc(fg)
                    ));
                }
                if !l.text.is_empty() {
                    let is_center = matches!(l.kind.as_str(), "button" | "badge");
                    let tx = if is_center { l.x + l.w / 2 } else { l.x + 14 };
                    let ty = if is_center { l.y + l.h / 2 + fsize / 3 } else { l.y + fsize + 12 };
                    let ta = if is_center { " text-anchor=\"middle\"" } else { "" };
                    let plain = strip_rich_markup(&l.text);
                    body.push_str(&format!(
                        "    <text x=\"{tx}\" y=\"{ty}\"{ta} fill=\"{}\" stroke=\"#0a0c12\" stroke-width=\"2.5\" paint-order=\"stroke\" font-family=\"Inter,Segoe UI,sans-serif\" font-weight=\"800\" font-size=\"{fsize}\">{}</text>\n",
                        esc(fg), esc(plain.lines().next().unwrap_or(""))
                    ));
                }
            }
        }
        body.push_str("  </g>\n");
    }

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n<defs>\n{defs}</defs>\n{body}</svg>\n",
        w = sheet_w, h = sheet_h
    )
}

fn layer_css_bg(l: &UiLayer, def_top: &str, def_bot: &str) -> String {
    let top = non_empty(&l.bg_top, def_top);
    let bot = non_empty(&l.bg_bot, def_bot);
    if l.pattern == "rainbow" {
        "linear-gradient(90deg,#ff2a80,#7c3aed,#2563eb,#00ecff,#34f54c,#ffe024,#ff2a80)".into()
    } else if l.grad_angle < -0.5 {
        format!("radial-gradient(circle,{},{})", top, bot)
    } else {
        format!("linear-gradient({:.0}deg,{},{})", 180.0 - l.grad_angle, top, bot)
    }
}

/// Builds a production-ready responsive HTML+CSS UI rendering ALL cards, chrome, freeform layers, glassmorphism & animations.
pub(super) fn build_ui_responsive_html(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    card_srcs: &[String],
    layer_srcs: &HashMap<usize, String>,
) -> String {
    let mut nodes = String::new();
    let pct_x = |v: i32| (v as f32 / sheet_w.max(1) as f32) * 100.0;
    let pct_y = |v: i32| (v as f32 / sheet_h.max(1) as f32) * 100.0;

    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let gy0 = grid_start_y(spec);

    if let Some(ref hdr) = spec.header {
        nodes.push_str(&format!(
            "  <header class=\"mf-hdr\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;background:linear-gradient(180deg,{},{});border-color:{}\"><span>{}</span><small>{}</small></header>\n",
            pct_x(pad as i32), pct_y(pad as i32), pct_x(sheet_w.saturating_sub(pad * 2) as i32), pct_y(64),
            esc(non_empty(&hdr.bg_top, &spec.theme.card_bg_top)), esc(non_empty(&hdr.bg_bot, &spec.theme.card_bg_bot)),
            esc(&spec.theme.outer_border_hi), esc(&hdr.title), esc(&hdr.subtitle)
        ));
    }

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = (idx as u32 % cols, idx as u32 / cols);
        let x = (pad + c * (cw + gap)) as i32;
        let y = (gy0 + r * (ch + gap)) as i32;
        let img = card_srcs.get(idx).map(|s| format!("<img src=\"{}\" alt=\"{}\">", esc(s), esc(&card.title))).unwrap_or_default();
        nodes.push_str(&format!(
            "  <div class=\"mf-card\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;border-color:{}\"><span class=\"mf-badge\">{}</span>{}</div>\n",
            pct_x(x), pct_y(y), pct_x(cw as i32), pct_y(ch as i32),
            esc(card.rarity.as_deref().unwrap_or(&spec.theme.card_border)), esc(&card.badge), img
        ));
    }

    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let bg = layer_css_bg(l, &spec.theme.card_bg_top, &spec.theme.card_bg_bot);
        let brd = non_empty(&l.border, &spec.theme.card_border);
        let acc = non_empty(&l.accent, brd);
        let fg = non_empty(&l.fg, "#ffffff");
        let blur = if l.blur_px > 0 { format!("backdrop-filter:blur({}px);-webkit-backdrop-filter:blur({}px);", l.blur_px, l.blur_px) } else { String::new() };
        let skew = if l.skew_px != 0 {
            format!("transform:skewX({:.1}deg);", (-(l.skew_px as f32) / l.h.max(1) as f32).atan().to_degrees())
        } else {
            String::new()
        };
        let anim_cls = match l.anim.as_str() {
            "bob" => " anim-bob",
            "pulse" => " anim-pulse",
            "rainbow" => " anim-rainbow",
            "shine" => " anim-shine",
            _ => "",
        };
        let fsize = if l.font_px > 0.5 {
            l.font_px.round().clamp(6.0, 240.0) as i32
        } else {
            (l.font_scale.clamp(1, 6) * 7) as i32
        };
        let font_css = if l.font_px > 0.5 { format!("font-size:{}px;", fsize) } else { String::new() };
        let clip_css = if l.clip_children { "overflow:hidden;" } else { "" };
        let base_style = format!(
            "left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;opacity:{:.2};border-radius:{}px;border:{}px solid {};color:{};background:{};{}{}{}{}",
            pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), l.opacity.clamp(0.05, 1.0),
            l.radius_px, l.stroke_px.max(2), esc(brd), esc(fg), bg, blur, skew, font_css, clip_css
        );
        let icon_html = layer_srcs.get(&idx).map(|s| format!("<img class=\"mf-ic\" src=\"{}\" alt=\"{}\">", esc(s), esc(&l.id))).unwrap_or_default();
        let vec_html = if !l.icon.is_empty() {
            format!("<svg class=\"mf-svgic\" viewBox=\"0 0 24 24\"><path d=\"{}\" fill=\"currentColor\"/></svg>", svg_icon_path(&l.icon))
        } else {
            String::new()
        };

        match l.kind.as_str() {
            "path" => {
                let d = if !l.path_data.is_empty() { l.path_data.as_str() } else { l.text.as_str() };
                let top_c = non_empty(&l.bg_top, &spec.theme.card_bg_top);
                nodes.push_str(&format!(
                    "  <div class=\"mf-el mf-path{anim_cls}\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;opacity:{:.2};{clip_css}\"><svg viewBox=\"0 0 {} {}\" width=\"100%\" height=\"100%\"><path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/></svg></div>\n",
                    pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), l.opacity.clamp(0.05, 1.0),
                    l.w.max(1), l.h.max(1), esc(d), esc(top_c), esc(brd), l.stroke_px
                ));
            }
            "panel" if !l.path_data.is_empty() => {
                let top_c = non_empty(&l.bg_top, &spec.theme.card_bg_top);
                nodes.push_str(&format!(
                    "  <div class=\"mf-el mf-path{anim_cls}\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;opacity:{:.2};{clip_css}\"><svg viewBox=\"0 0 {} {}\" width=\"100%\" height=\"100%\"><path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/></svg></div>\n",
                    pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), l.opacity.clamp(0.05, 1.0),
                    l.w.max(1), l.h.max(1), esc(&l.path_data), esc(top_c), esc(brd), l.stroke_px
                ));
            }
            "button" => nodes.push_str(&format!("  <button class=\"mf-el mf-btn{anim_cls}\" style=\"{base_style}\">{vec_html}{}</button>\n", rich_to_html(&l.text))),
            "input" => nodes.push_str(&format!("  <input class=\"mf-el mf-input\" style=\"{base_style}\" value=\"{}\" placeholder=\"{}\"/>\n", esc(&strip_rich_markup(&l.text)), esc(&l.extra))),
            "toggle" => nodes.push_str(&format!("  <label class=\"mf-el mf-toggle\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;color:{};{font_css}{clip_css}\"><span>{}</span><input type=\"checkbox\" {}/></label>\n", pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), esc(fg), rich_to_html(&l.text), if l.value >= 0.5 { "checked" } else { "" })),
            "slider" => nodes.push_str(&format!("  <label class=\"mf-el mf-slider\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;color:{};{font_css}{clip_css}\"><span>{}</span><input type=\"range\" min=\"0\" max=\"100\" value=\"{:.0}\" style=\"accent-color:{}\"/></label>\n", pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), esc(fg), rich_to_html(&l.text), l.value * 100.0, esc(acc))),
            "bar" => nodes.push_str(&format!("  <div class=\"mf-el mf-bar\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;border-radius:{}px;{font_css}\"><div class=\"mf-bar-fill\" style=\"width:{:.1}%;background:{}\"></div><span>{}</span></div>\n", pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), l.radius_px, l.value.clamp(0.0, 1.0) * 100.0, esc(acc), rich_to_html(&l.text))),
            "text" => nodes.push_str(&format!("  <div class=\"mf-el mf-text{anim_cls}\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;color:{};font-size:{}px;{clip_css}\">{}</div>\n", pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), esc(fg), fsize, rich_to_html(&l.text))),
            "icon3d" | "image" => nodes.push_str(&format!("  <div class=\"mf-el mf-icon3d{anim_cls}\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;{clip_css}\">{icon_html}</div>\n", pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h))),
            "icon2d" => nodes.push_str(&format!("  <div class=\"mf-el mf-icon2d{anim_cls}\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;color:{};{clip_css}\"><svg viewBox=\"0 0 24 24\" width=\"100%\" height=\"100%\"><path d=\"{}\" fill=\"currentColor\"/></svg></div>\n", pct_x(l.x), pct_y(l.y), pct_x(l.w), pct_y(l.h), esc(fg), svg_icon_path(if l.icon.is_empty() { &l.text } else { &l.icon }))),
            _ => nodes.push_str(&format!("  <div class=\"mf-el mf-{}{anim_cls}\" style=\"{base_style}\">{vec_html}{icon_html}<span>{}</span></div>\n", esc(&l.kind), rich_to_html(&l.text))),
        }
    }

    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title>
<style>
*{{box-sizing:border-box}}body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#050912;font-family:Inter,Segoe UI,system-ui,sans-serif;color:#fff}}
.mf-stage{{position:relative;width:min(96vw,calc(92vh * {w} / {h}));aspect-ratio:{w} / {h};background:{obg};border:3px solid {ohi};border-radius:10px;overflow:hidden;box-shadow:0 24px 64px rgba(0,0,0,.6)}}
.mf-hdr,.mf-card,.mf-el{{position:absolute;display:flex;align-items:center}}
.mf-hdr{{padding:0 18px;gap:12px;border:2px solid;font-weight:900;font-size:clamp(14px,2vw,24px)}}
.mf-card{{background:linear-gradient(180deg,{ctop},{cbot});border:2px solid;justify-content:center;border-radius:6px;overflow:hidden}}
.mf-card img,.mf-ic{{max-width:86%;max-height:84%;object-fit:contain;filter:drop-shadow(0 6px 6px rgba(0,0,0,.5))}}
.mf-badge{{position:absolute;top:6px;left:8px;font-weight:900;font-size:clamp(12px,1.5vw,20px);text-shadow:0 2px 4px #000}}
.mf-btn{{justify-content:center;gap:8px;font-weight:800;cursor:pointer;transition:transform .12s,filter .12s;text-shadow:0 2px 3px rgba(0,0,0,.7)}}
.mf-btn:hover{{filter:brightness(1.12);transform:scale(1.02)}}.mf-btn:active{{transform:scale(.97)}}
.mf-panel,.mf-tooltip,.mf-dialogue{{align-items:flex-start;padding:10px 14px;font-weight:700}}
.mf-slot{{justify-content:center;padding:4px}}.mf-input{{padding:0 12px;outline:none;font-weight:700}}
.mf-toggle,.mf-slider{{justify-content:space-between;gap:10px;font-weight:700;border:none!important;background:none!important}}
.mf-bar{{background:#0c1422;border:2px solid #2b3c58;overflow:hidden}}.mf-bar-fill{{height:100%}}.mf-bar span{{position:absolute;left:10px;font-weight:800;font-size:13px;text-shadow:0 1px 3px #000}}
.mf-text{{font-weight:900;text-shadow:0 2px 4px rgba(0,0,0,.85)}}.mf-svgic{{width:1.15em;height:1.15em;flex:none}}
@keyframes mfBob{{0%,100%{{transform:translateY(0)}}50%{{transform:translateY(-6px)}}}}
@keyframes mfPulse{{0%,100%{{filter:brightness(1)}}50%{{filter:brightness(1.22)}}}}
@keyframes mfRainbow{{0%{{filter:hue-rotate(0deg)}}100%{{filter:hue-rotate(360deg)}}}}
.anim-bob{{animation:mfBob 2.2s ease-in-out infinite}}.anim-pulse{{animation:mfPulse 1.8s ease-in-out infinite}}.anim-rainbow{{animation:mfRainbow 3.5s linear infinite}}
</style></head><body><main class="mf-stage">
{nodes}</main></body></html>"#,
        title = esc(&spec.title), w = sheet_w, h = sheet_h,
        obg = esc(&spec.theme.outer_bg), ohi = esc(&spec.theme.outer_border_hi),
        ctop = esc(&spec.theme.card_bg_top), cbot = esc(&spec.theme.card_bg_bot),
        nodes = nodes
    )
}

/// W3C Design Tokens JSON (`tokens.json`) + CSS custom properties (`tokens.css`).
pub(super) fn build_design_tokens(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> (String, String) {
    let t = &spec.theme;
    let tok = json!({
        "$schema": "https://tr.designtokens.org/format/",
        "meta": { "title": spec.title, "theme": t.name, "format": spec.format, "canvas": [sheet_w, sheet_h] },
        "color": {
            "bg": { "$value": t.outer_bg, "$type": "color" },
            "border": { "$value": t.outer_border, "$type": "color" },
            "borderHighlight": { "$value": t.outer_border_hi, "$type": "color" },
            "surfaceTop": { "$value": t.card_bg_top, "$type": "color" },
            "surfaceBottom": { "$value": t.card_bg_bot, "$type": "color" },
            "surfaceBorder": { "$value": t.card_border, "$type": "color" },
            "accent": { "$value": t.card_corner_accent, "$type": "color" },
            "text": { "$value": t.badge_fg, "$type": "color" },
            "textOutline": { "$value": t.badge_outline, "$type": "color" }
        },
        "dimension": {
            "gap": { "$value": format!("{}px", spec.gap), "$type": "dimension" },
            "padding": { "$value": format!("{}px", spec.padding), "$type": "dimension" },
            "cornerCut": { "$value": format!("{}px", t.corner_cut_px), "$type": "dimension" },
            "nineSlice": { "$value": [14, 14, 14, 14], "$type": "number" }
        }
    });
    let css = format!(
        ":root {{\n  --mf-bg: {obg};\n  --mf-border: {ob};\n  --mf-border-hi: {ohi};\n  --mf-surface-top: {ct};\n  --mf-surface-bot: {cb};\n  --mf-surface-border: {cbr};\n  --mf-accent: {ac};\n  --mf-text: {fg};\n  --mf-gap: {gap}px;\n  --mf-pad: {pad}px;\n}}\n",
        obg = t.outer_bg, ob = t.outer_border, ohi = t.outer_border_hi,
        ct = t.card_bg_top, cb = t.card_bg_bot, cbr = t.card_border,
        ac = t.card_corner_accent, fg = t.badge_fg, gap = spec.gap, pad = spec.padding
    );
    (serde_json::to_string_pretty(&tok).unwrap_or_default(), css)
}
