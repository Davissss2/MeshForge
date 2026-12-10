// MeshForge UI Micro-DSL Parser, Auto-Layout Solver (hstack/vstack/grid/anchor) & Incremental Patcher

use super::compute_ui_dimensions;
use super::templates::get_ui_template;
use super::types::{
    get_ui_format, UiCardSpec, UiFooterSpec, UiGridSpec, UiHeaderSpec, UiLayer, UiTabBarSpec,
    UiTheme,
};

pub const UI_COMPACT_SPEC: &str = r#"MeshForge UI Micro-DSL (AI-first, newline or ';' separated, supports auto-layout):
INIT/GLOBAL:
  ui [WxH] [format=desktop_16_9|hd_720|mobile_portrait|mobile_landscape|tablet_4_3|square_card|steam_capsule|roblox_thumb] [theme=cyber_hud|roblox_sim|anime_emerald|pixel_armory|rpg_bronze|tactical_dark|pastel_arcade|clean_pro] [title="..."]
  template <name> | theme <name> | format <fmt> | clear
  header "Title" [sub="..."] [pills="12k:#ffd43b,45:#22d3ee"]
  tabs "Tab1,Tab2,Tab3" [active=0]
  footer [cta="EQUIP"] [sec="SELL"] [stats="ATK:0.8:#ef4444,DEF:0.6:#38bdf8"]
  card "<badge>" "<title>" preset=<p> [rarity=#hex] [sub="..."]
AUTO-LAYOUT CONTAINERS (no manual child pixel math needed!):
  hstack|vstack <id> [anchor=tl|tc|tr|ml|c|mr|bl|bc|br|fill] [off=dx,dy] [size=w,h] [rect=x,y,w,h] [gap=10] [pad=12] [bg=#top,#bot] [border=#hex] [rad=12] [blur=8] { ... }
  grid <id> cols=4 [anchor=c] [size=w,h] [gap=10] [pad=12] [bg=#top,#bot] { ... }
WIDGETS (standalone with rect=/anchor= OR inside containers with optional w=/h=/flex=):
  panel|btn|bar|radial|divider|badge|text|icon3d|icon2d|slot|input|toggle|slider|tooltip|dialogue|minimap|skill_node <id> ["Text"]
  attrs: bg=#top[,#bot] border=#hex fg=#hex accent=#hex rad=N cut=N stroke=N skew=N val=0..1 scale=1..6 font=sans|black|pixel|bold pat=studs|stripes|rainbow|halftone|grid|hex anim=bob|pulse|rainbow|shine blur=N sblur=N op=0..1 grad=deg icon=gem|coin|robux|star|heart|shield|sword|gear|search|close|crown|lock|check|play|bag|bolt|flame|trophy|plus|minus|arrow_r|arrow_l preset=<3d> dsl="..." yaw=N pitch=N state=normal|hover|pressed|disabled|active align=left|center|right sub="..." extra="x99|CD:0.4|parent_id"
INCREMENTAL PATCH:
  patch <id> [any attr] | move <id> dx,dy | del <id> | z <id> top|bot|up|down"#;

#[derive(Debug, Clone)]
pub struct UiDslReport {
    pub commands: usize,
    pub layers: usize,
    pub cards: usize,
    pub canvas: (u32, u32),
    pub warnings: Vec<String>,
}

fn tokenize_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = in_quote {
            if c == '\\' {
                if let Some(&n) = chars.peek() {
                    if n == 'n' { cur.push('\n'); chars.next(); continue; }
                    if n == q || n == '\\' { cur.push(n); chars.next(); continue; }
                }
            }
            if c == q {
                in_quote = None;
                cur.push(c);
            } else {
                cur.push(c);
            }
        } else if c == '"' || c == '\'' {
            in_quote = Some(c);
            cur.push(c);
        } else if c.is_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        t[1..t.len() - 1].replace("\\n", "\n")
    } else {
        t.replace("\\n", "\n")
    }
}

fn split_statements(src: &str) -> Vec<String> {
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut in_q: Option<char> = None;
    let mut depth = 0i32;
    let mut prev_esc = false;

    for ch in src.chars() {
        if let Some(q) = in_q {
            cur.push(ch);
            if !prev_esc && ch == q {
                in_q = None;
            }
            prev_esc = !prev_esc && ch == '\\';
            continue;
        }
        prev_esc = false;
        match ch {
            '"' | '\'' => {
                in_q = Some(ch);
                cur.push(ch);
            }
            '{' => {
                depth += 1;
                cur.push(ch);
            }
            '}' => {
                depth = (depth - 1).max(0);
                cur.push(ch);
                if depth == 0 {
                    let s = cur.trim().to_string();
                    if !s.is_empty() { stmts.push(s); }
                    cur.clear();
                }
            }
            ';' | '\n' if depth == 0 => {
                let s = cur.trim().to_string();
                if !s.is_empty() && !s.starts_with('#') && !s.starts_with("//") {
                    stmts.push(s);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    let s = cur.trim().to_string();
    if !s.is_empty() && !s.starts_with('#') && !s.starts_with("//") {
        stmts.push(s);
    }
    stmts
}

fn parse_pair_i32(s: &str) -> Option<(i32, i32)> {
    let p: Vec<&str> = s.split(|c| c == ',' || c == 'x' || c == 'X').collect();
    if p.len() >= 2 {
        Some((p[0].trim().parse().ok()?, p[1].trim().parse().ok()?))
    } else {
        None
    }
}

fn parse_rect_i32(s: &str) -> Option<(i32, i32, i32, i32)> {
    let p: Vec<&str> = s.split(',').collect();
    if p.len() >= 4 {
        Some((
            p[0].trim().parse().ok()?,
            p[1].trim().parse().ok()?,
            p[2].trim().parse().ok()?,
            p[3].trim().parse().ok()?,
        ))
    } else {
        None
    }
}

fn resolve_anchor(
    anchor: &str,
    off: (i32, i32),
    w: i32,
    h: i32,
    box_x: i32,
    box_y: i32,
    box_w: i32,
    box_h: i32,
) -> (i32, i32, i32, i32) {
    let (ox, oy) = off;
    match anchor.to_lowercase().as_str() {
        "fill" => (box_x + ox, box_y + oy, (box_w - ox * 2).max(16), (box_h - oy * 2).max(16)),
        "tl" | "top_left" => (box_x + ox, box_y + oy, w, h),
        "tc" | "top_center" | "top" => (box_x + (box_w - w) / 2 + ox, box_y + oy, w, h),
        "tr" | "top_right" => (box_x + box_w - w + ox, box_y + oy, w, h),
        "ml" | "mid_left" | "left" => (box_x + ox, box_y + (box_h - h) / 2 + oy, w, h),
        "c" | "center" | "mid" => (box_x + (box_w - w) / 2 + ox, box_y + (box_h - h) / 2 + oy, w, h),
        "mr" | "mid_right" | "right" => (box_x + box_w - w + ox, box_y + (box_h - h) / 2 + oy, w, h),
        "bl" | "bot_left" | "bottom_left" => (box_x + ox, box_y + box_h - h + oy, w, h),
        "bc" | "bot_center" | "bottom_center" | "bottom" => (box_x + (box_w - w) / 2 + ox, box_y + box_h - h + oy, w, h),
        "br" | "bot_right" | "bottom_right" => (box_x + box_w - w + ox, box_y + box_h - h + oy, w, h),
        _ => (box_x + ox, box_y + oy, w, h),
    }
}

struct ParsedAttrs {
    text: Option<String>,
    kv: Vec<(String, String)>,
}

fn parse_attrs(tokens: &[String]) -> ParsedAttrs {
    let mut text = None;
    let mut kv = Vec::new();
    for tok in tokens {
        if let Some(eq) = tok.find('=') {
            let k = tok[..eq].trim().to_lowercase();
            let v = unquote(&tok[eq + 1..]);
            kv.push((k, v));
        } else if text.is_none() {
            text = Some(unquote(tok));
        }
    }
    ParsedAttrs { text, kv }
}

fn get_attr<'a>(kv: &'a [(String, String)], key: &str) -> Option<&'a str> {
    kv.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn apply_layer_attrs(layer: &mut UiLayer, parsed: &ParsedAttrs) {
    if let Some(ref t) = parsed.text {
        layer.text = t.clone();
    }
    for (k, v) in &parsed.kv {
        match k.as_str() {
            "text" | "label" => layer.text = v.clone(),
            "sub" | "sub_text" => layer.sub_text = v.clone(),
            "x" => if let Ok(n) = v.parse() { layer.x = n; },
            "y" => if let Ok(n) = v.parse() { layer.y = n; },
            "w" => if let Ok(n) = v.parse() { layer.w = n; },
            "h" => if let Ok(n) = v.parse() { layer.h = n; },
            "pos" => if let Some((x, y)) = parse_pair_i32(v) { layer.x = x; layer.y = y; },
            "size" => if let Some((w, h)) = parse_pair_i32(v) { layer.w = w; layer.h = h; },
            "rect" => if let Some((x, y, w, h)) = parse_rect_i32(v) { layer.x = x; layer.y = y; layer.w = w; layer.h = h; },
            "bg" => {
                let mut sp = v.split(',');
                if let Some(t) = sp.next() {
                    layer.bg_top = t.trim().into();
                    layer.bg_bot = sp.next().map(|s| s.trim().into()).unwrap_or_else(|| t.trim().into());
                }
            }
            "bg_top" => layer.bg_top = v.clone(),
            "bg_bot" => layer.bg_bot = v.clone(),
            "border" | "brd" => layer.border = v.clone(),
            "fg" | "color" => layer.fg = v.clone(),
            "accent" | "ac" => layer.accent = v.clone(),
            "rad" | "radius" => if let Ok(n) = v.parse() { layer.radius_px = n; },
            "cut" => if let Ok(n) = v.parse() { layer.cut_px = n; },
            "stroke" => if let Ok(n) = v.parse() { layer.stroke_px = n; },
            "skew" => if let Ok(n) = v.parse() { layer.skew_px = n; },
            "val" | "value" => if let Ok(f) = v.parse() { layer.value = f; },
            "scale" | "font_scale" => if let Ok(n) = v.parse() { layer.font_scale = n; },
            "font" | "font_style" => layer.font_style = v.clone(),
            "pat" | "pattern" => layer.pattern = v.clone(),
            "anim" => layer.anim = v.clone(),
            "blur" | "blur_px" => if let Ok(n) = v.parse() { layer.blur_px = n; },
            "sblur" | "shadow_blur" => if let Ok(n) = v.parse() { layer.shadow_blur = n; },
            "shadow" => layer.shadow = v != "0" && v != "false",
            "op" | "opacity" => if let Ok(f) = v.parse() { layer.opacity = f; },
            "grad" | "grad_angle" => if let Ok(f) = v.parse() { layer.grad_angle = f; },
            "icon" => layer.icon = v.clone(),
            "preset" => layer.preset = if v.is_empty() { None } else { Some(v.clone()) },
            "dsl" => layer.dsl = if v.is_empty() { None } else { Some(v.clone()) },
            "yaw" => if let Ok(f) = v.parse() { layer.yaw = f; },
            "pitch" => if let Ok(f) = v.parse() { layer.pitch = f; },
            "state" => layer.state = v.clone(),
            "align" => layer.align = v.clone(),
            "extra" | "qty" | "placeholder" | "parent" => layer.extra = v.clone(),
            "visible" => layer.visible = v != "0" && v != "false",
            _ => {}
        }
    }
}

fn canonical_widget_kind(cmd: &str) -> Option<&'static str> {
    match cmd {
        "panel" | "box" => Some("panel"),
        "btn" | "button" => Some("button"),
        "bar" | "progress" => Some("bar"),
        "radial" | "gauge" => Some("radial"),
        "divider" | "sep" => Some("divider"),
        "badge" | "pill" => Some("badge"),
        "text" | "label" => Some("text"),
        "icon3d" | "model" => Some("icon3d"),
        "icon2d" | "ico" => Some("icon2d"),
        "image" | "img" => Some("image"),
        "slot" | "item" => Some("slot"),
        "input" | "search" => Some("input"),
        "toggle" | "switch" => Some("toggle"),
        "slider" | "range" => Some("slider"),
        "tooltip" | "tip" => Some("tooltip"),
        "dialogue" | "dialog" => Some("dialogue"),
        "minimap" | "radar" => Some("minimap"),
        "skill_node" | "node" => Some("skill_node"),
        _ => None,
    }
}

fn default_spec() -> UiGridSpec {
    UiGridSpec {
        title: "MeshForge UI".into(),
        cols: 4,
        cell_w: 200,
        cell_h: 200,
        gap: 12,
        padding: 20,
        theme: UiTheme::cyber_hud(),
        canvas_w: Some(1280),
        canvas_h: Some(720),
        header: None,
        tab_bar: None,
        footer: None,
        cards: Vec::new(),
        layers: Vec::new(),
        format: Some("hd_720".into()),
    }
}

fn layout_container(
    kind: &str,
    header_tokens: &[String],
    inner_body: &str,
    box_rect: (i32, i32, i32, i32),
    spec: &mut UiGridSpec,
    warnings: &mut Vec<String>,
) {
    let id = header_tokens.get(1).map(|s| unquote(s)).unwrap_or_else(|| format!("{}_{}", kind, spec.layers.len() + 1));
    let parsed = parse_attrs(if header_tokens.len() > 2 { &header_tokens[2..] } else { &[] });

    let (bx, by, bw, bh) = box_rect;
    let mut rx = bx;
    let mut ry = by;
    let mut rw = get_attr(&parsed.kv, "w").and_then(|s| s.parse().ok()).unwrap_or(bw);
    let mut rh = get_attr(&parsed.kv, "h").and_then(|s| s.parse().ok()).unwrap_or(bh);
    if let Some(sz) = get_attr(&parsed.kv, "size").and_then(parse_pair_i32) {
        rw = sz.0;
        rh = sz.1;
    }
    if let Some(r) = get_attr(&parsed.kv, "rect").and_then(parse_rect_i32) {
        rx = r.0; ry = r.1; rw = r.2; rh = r.3;
    } else if let Some(anc) = get_attr(&parsed.kv, "anchor") {
        let off = get_attr(&parsed.kv, "off").and_then(parse_pair_i32).unwrap_or((24, 24));
        let (ax, ay, aw, ah) = resolve_anchor(anc, off, rw, rh, bx, by, bw, bh);
        rx = ax; ry = ay; rw = aw; rh = ah;
    } else if let Some(p) = get_attr(&parsed.kv, "pos").and_then(parse_pair_i32) {
        rx = p.0; ry = p.1;
    }

    let pad: i32 = get_attr(&parsed.kv, "pad").and_then(|s| s.parse().ok()).unwrap_or(12).clamp(0, 64);
    let gap: i32 = get_attr(&parsed.kv, "gap").and_then(|s| s.parse().ok()).unwrap_or(10).clamp(0, 64);
    let cols: i32 = get_attr(&parsed.kv, "cols").and_then(|s| s.parse().ok()).unwrap_or(3).clamp(1, 12);

    // Emit container backdrop panel if bg/border/blur/text is provided
    let has_chrome = get_attr(&parsed.kv, "bg").is_some()
        || get_attr(&parsed.kv, "bg_top").is_some()
        || get_attr(&parsed.kv, "border").is_some()
        || get_attr(&parsed.kv, "blur").is_some()
        || parsed.text.is_some();
    let mut top_extra = 0;
    if has_chrome {
        let mut bg = UiLayer::new(&id, "panel", rx, ry, rw, rh);
        apply_layer_attrs(&mut bg, &parsed);
        bg.x = rx; bg.y = ry; bg.w = rw; bg.h = rh;
        if !bg.text.is_empty() {
            top_extra = (bg.font_scale as i32 * 7 + 16).min(rh / 3);
        }
        spec.layers.push(bg);
    }

    let child_stmts = split_statements(inner_body);
    if child_stmts.is_empty() { return; }

    let ix = rx + pad;
    let iy = ry + pad + top_extra;
    let iw = (rw - pad * 2).max(16);
    let ih = (rh - pad * 2 - top_extra).max(16);

    // Parse children specs (either nested container or leaf widget)
    struct ChildItem {
        is_container: bool,
        cmd: String,
        tokens: Vec<String>,
        body: String,
        req_w: Option<i32>,
        req_h: Option<i32>,
        flex: f32,
    }
    let mut items = Vec::with_capacity(child_stmts.len());
    for st in child_stmts {
        if let Some(brace) = st.find('{') {
            let head = st[..brace].trim();
            let body = st[brace + 1..].trim_end().trim_end_matches('}').trim().to_string();
            let toks = tokenize_line(head);
            if toks.is_empty() { continue; }
            let cmd = toks[0].to_lowercase();
            let pa = parse_attrs(if toks.len() > 2 { &toks[2..] } else { &[] });
            let req_w = get_attr(&pa.kv, "w").and_then(|s| s.parse().ok());
            let req_h = get_attr(&pa.kv, "h").and_then(|s| s.parse().ok());
            let flex = get_attr(&pa.kv, "flex").and_then(|s| s.parse().ok()).unwrap_or(1.0f32).max(0.1);
            items.push(ChildItem { is_container: true, cmd, tokens: toks, body, req_w, req_h, flex });
        } else {
            let toks = tokenize_line(&st);
            if toks.is_empty() { continue; }
            let cmd = toks[0].to_lowercase();
            let pa = parse_attrs(if toks.len() > 2 { &toks[2..] } else { &[] });
            let req_w = get_attr(&pa.kv, "w").and_then(|s| s.parse().ok());
            let req_h = get_attr(&pa.kv, "h").and_then(|s| s.parse().ok());
            let flex = get_attr(&pa.kv, "flex").and_then(|s| s.parse().ok()).unwrap_or(1.0f32).max(0.1);
            items.push(ChildItem { is_container: false, cmd, tokens: toks, body: String::new(), req_w, req_h, flex });
        }
    }
    if items.is_empty() { return; }

    let n = items.len() as i32;
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(items.len());
    match kind {
        "hstack" => {
            let fixed_w: i32 = items.iter().filter_map(|c| c.req_w).sum();
            let flex_sum: f32 = items.iter().filter(|c| c.req_w.is_none()).map(|c| c.flex).sum::<f32>().max(0.1);
            let rem_w = (iw - gap * (n - 1) - fixed_w).max(16);
            let mut cx = ix;
            for c in &items {
                let cw = c.req_w.unwrap_or_else(|| ((rem_w as f32) * (c.flex / flex_sum)).round() as i32).max(16);
                let ch = c.req_h.unwrap_or(ih).min(ih).max(12);
                let cy = iy + (ih - ch) / 2;
                rects.push((cx, cy, cw, ch));
                cx += cw + gap;
            }
        }
        "vstack" => {
            let fixed_h: i32 = items.iter().filter_map(|c| c.req_h).sum();
            let flex_sum: f32 = items.iter().filter(|c| c.req_h.is_none()).map(|c| c.flex).sum::<f32>().max(0.1);
            let rem_h = (ih - gap * (n - 1) - fixed_h).max(16);
            let mut cy = iy;
            for c in &items {
                let ch = c.req_h.unwrap_or_else(|| ((rem_h as f32) * (c.flex / flex_sum)).round() as i32).max(12);
                let cw = c.req_w.unwrap_or(iw).min(iw).max(16);
                rects.push((ix, cy, cw, ch));
                cy += ch + gap;
            }
        }
        "grid" => {
            let rows = ((n + cols - 1) / cols).max(1);
            let cw = ((iw - gap * (cols - 1)) / cols).max(16);
            let ch = ((ih - gap * (rows - 1)) / rows).max(16);
            for (idx, _) in items.iter().enumerate() {
                let c = idx as i32 % cols;
                let r = idx as i32 / cols;
                rects.push((ix + c * (cw + gap), iy + r * (ch + gap), cw, ch));
            }
        }
        _ => {}
    }

    for (item, crect) in items.into_iter().zip(rects.into_iter()) {
        if item.is_container && matches!(item.cmd.as_str(), "hstack" | "vstack" | "grid") {
            layout_container(&item.cmd, &item.tokens, &item.body, crect, spec, warnings);
        } else if let Some(wkind) = canonical_widget_kind(&item.cmd) {
            let wid = item.tokens.get(1).map(|s| unquote(s)).unwrap_or_else(|| format!("{}_{}", wkind, spec.layers.len() + 1));
            let pa = parse_attrs(if item.tokens.len() > 2 { &item.tokens[2..] } else { &[] });
            let mut layer = UiLayer::new(&wid, wkind, crect.0, crect.1, crect.2, crect.3);
            apply_layer_attrs(&mut layer, &pa);
            // Keep container-computed bounds unless explicit rect/pos was set
            if get_attr(&pa.kv, "rect").is_none() && get_attr(&pa.kv, "pos").is_none() {
                layer.x = crect.0;
                layer.y = crect.1;
            }
            if get_attr(&pa.kv, "rect").is_none() && get_attr(&pa.kv, "size").is_none() {
                if get_attr(&pa.kv, "w").is_none() { layer.w = crect.2; }
                if get_attr(&pa.kv, "h").is_none() { layer.h = crect.3; }
            }
            spec.layers.push(layer);
        } else {
            warnings.push(format!("Unknown child command '{}'", item.cmd));
        }
    }
}

/// Executes UI Micro-DSL commands onto `spec` (creating or incrementally patching layers).
pub fn exec_ui_dsl(spec: &mut UiGridSpec, dsl: &str) -> UiDslReport {
    let stmts = split_statements(dsl);
    let mut warnings = Vec::new();
    let mut executed = 0usize;

    for stmt in stmts {
        executed += 1;
        if let Some(brace) = stmt.find('{') {
            let head = stmt[..brace].trim();
            let body = stmt[brace + 1..].trim_end().trim_end_matches('}').trim();
            let toks = tokenize_line(head);
            if toks.is_empty() { continue; }
            let cmd = toks[0].to_lowercase();
            if matches!(cmd.as_str(), "hstack" | "vstack" | "grid") {
                let (cw, ch) = compute_ui_dimensions(spec);
                layout_container(&cmd, &toks, body, (0, 0, cw as i32, ch as i32), spec, &mut warnings);
                continue;
            }
        }

        let toks = tokenize_line(&stmt);
        if toks.is_empty() { continue; }
        let cmd = toks[0].to_lowercase();
        let rest = &toks[1..];

        match cmd.as_str() {
            "ui" | "canvas" => {
                let pa = parse_attrs(rest);
                if let Some(ref dim) = pa.text {
                    if let Some((w, h)) = parse_pair_i32(dim) {
                        spec.canvas_w = Some((w as u32).clamp(256, 3840));
                        spec.canvas_h = Some((h as u32).clamp(256, 2160));
                    }
                }
                if let Some(fmt) = get_attr(&pa.kv, "format") {
                    if let Some(fp) = get_ui_format(fmt) {
                        spec.canvas_w = Some(fp.width);
                        spec.canvas_h = Some(fp.height);
                        spec.padding = fp.safe_pad;
                        spec.format = Some(fp.id);
                    }
                }
                if let Some(th) = get_attr(&pa.kv, "theme") {
                    if let Some(t) = UiTheme::by_name(th) { spec.theme = t; }
                }
                if let Some(title) = get_attr(&pa.kv, "title") {
                    spec.title = title.into();
                }
                if let Some(cols) = get_attr(&pa.kv, "cols").and_then(|s| s.parse().ok()) {
                    spec.cols = cols;
                }
                if let Some(cell) = get_attr(&pa.kv, "cell").and_then(|s| s.parse().ok()) {
                    spec.cell_w = cell; spec.cell_h = cell;
                }
                if get_attr(&pa.kv, "clear").is_some() {
                    spec.layers.clear(); spec.cards.clear();
                }
            }
            "template" => {
                if let Some(name) = rest.first().map(|s| unquote(s)) {
                    if let Some(tpl) = get_ui_template(&name) {
                        *spec = tpl;
                    } else {
                        warnings.push(format!("Unknown template '{}'", name));
                    }
                }
            }
            "theme" => {
                if let Some(name) = rest.first().map(|s| unquote(s)) {
                    if let Some(t) = UiTheme::by_name(&name) { spec.theme = t; }
                    else { warnings.push(format!("Unknown theme '{}'", name)); }
                }
            }
            "format" => {
                if let Some(name) = rest.first().map(|s| unquote(s)) {
                    if !spec.apply_format(&name) {
                        warnings.push(format!("Unknown format '{}'", name));
                    }
                }
            }
            "clear" => {
                spec.layers.clear();
                spec.cards.clear();
                spec.header = None;
                spec.tab_bar = None;
                spec.footer = None;
            }
            "header" => {
                let pa = parse_attrs(rest);
                let title = pa.text.clone().unwrap_or_else(|| spec.title.clone());
                let subtitle = get_attr(&pa.kv, "sub").unwrap_or("").to_string();
                let mut pills = Vec::new();
                if let Some(ps) = get_attr(&pa.kv, "pills") {
                    for item in ps.split(',') {
                        let mut sp = item.split(':');
                        if let Some(lbl) = sp.next() {
                            let col = sp.next().unwrap_or("#ffd43b").trim();
                            pills.push((lbl.trim().to_string(), col.to_string()));
                        }
                    }
                }
                spec.header = Some(UiHeaderSpec {
                    title,
                    subtitle,
                    pills,
                    bg_top: get_attr(&pa.kv, "bg_top").unwrap_or("").to_string(),
                    bg_bot: get_attr(&pa.kv, "bg_bot").unwrap_or("").to_string(),
                });
            }
            "tabs" => {
                let pa = parse_attrs(rest);
                let tabs: Vec<String> = pa.text.unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                let active = get_attr(&pa.kv, "active").and_then(|s| s.parse().ok()).unwrap_or(0);
                spec.tab_bar = Some(UiTabBarSpec { tabs, active });
            }
            "footer" => {
                let pa = parse_attrs(rest);
                let mut stats = Vec::new();
                if let Some(st) = get_attr(&pa.kv, "stats") {
                    for item in st.split(',') {
                        let p: Vec<&str> = item.split(':').collect();
                        if p.len() >= 2 {
                            let val = p[1].trim().parse::<f32>().unwrap_or(0.5);
                            let col = p.get(2).copied().unwrap_or("#38bdf8").trim();
                            stats.push((p[0].trim().to_string(), val, col.to_string()));
                        }
                    }
                }
                spec.footer = Some(UiFooterSpec {
                    stats,
                    cta_label: get_attr(&pa.kv, "cta").unwrap_or("").to_string(),
                    cta_color: get_attr(&pa.kv, "cta_color").unwrap_or("#22c55e").to_string(),
                    sec_label: get_attr(&pa.kv, "sec").unwrap_or("").to_string(),
                    sec_color: get_attr(&pa.kv, "sec_color").unwrap_or("#f59e0b").to_string(),
                });
            }
            "card" => {
                let badge = rest.first().map(|s| unquote(s)).unwrap_or_default();
                let title = rest.get(1).map(|s| unquote(s)).unwrap_or_default();
                let pa = parse_attrs(if rest.len() > 2 { &rest[2..] } else { &[] });
                let mut card = UiCardSpec::preset_card(&badge, &title, get_attr(&pa.kv, "preset").unwrap_or("sword"));
                if let Some(d) = get_attr(&pa.kv, "dsl") { card.dsl = Some(d.into()); card.preset = None; }
                if let Some(r) = get_attr(&pa.kv, "rarity") { card = card.with_rarity(r); }
                if let Some(s) = get_attr(&pa.kv, "sub") { card = card.with_sub(s); }
                spec.cards.push(card);
            }
            "patch" | "set" => {
                if let Some(id) = rest.first().map(|s| unquote(s)) {
                    let pa = parse_attrs(&rest[1..]);
                    if let Some(layer) = spec.layers.iter_mut().find(|l| l.id == id) {
                        apply_layer_attrs(layer, &pa);
                    } else {
                        warnings.push(format!("patch: layer '{}' not found", id));
                    }
                }
            }
            "move" => {
                if let (Some(id), Some(d)) = (rest.first().map(|s| unquote(s)), rest.get(1).and_then(|s| parse_pair_i32(s))) {
                    if let Some(layer) = spec.layers.iter_mut().find(|l| l.id == id) {
                        layer.x += d.0;
                        layer.y += d.1;
                    } else {
                        warnings.push(format!("move: layer '{}' not found", id));
                    }
                }
            }
            "del" | "remove" => {
                if let Some(id) = rest.first().map(|s| unquote(s)) {
                    let before = spec.layers.len();
                    spec.layers.retain(|l| l.id != id);
                    if spec.layers.len() == before {
                        warnings.push(format!("del: layer '{}' not found", id));
                    }
                }
            }
            "z" => {
                if let (Some(id), Some(dir)) = (rest.first().map(|s| unquote(s)), rest.get(1)) {
                    if let Some(idx) = spec.layers.iter().position(|l| l.id == id) {
                        match dir.to_lowercase().as_str() {
                            "top" | "front" => { let item = spec.layers.remove(idx); spec.layers.push(item); }
                            "bot" | "back" => { let item = spec.layers.remove(idx); spec.layers.insert(0, item); }
                            "up" if idx + 1 < spec.layers.len() => spec.layers.swap(idx, idx + 1),
                            "down" if idx > 0 => spec.layers.swap(idx, idx - 1),
                            _ => {}
                        }
                    }
                }
            }
            other => {
                if let Some(wkind) = canonical_widget_kind(other) {
                    let wid = rest.first().map(|s| unquote(s)).unwrap_or_else(|| format!("{}_{}", wkind, spec.layers.len() + 1));
                    let pa = parse_attrs(if rest.len() > 1 { &rest[1..] } else { &[] });
                    let (cw, ch) = compute_ui_dimensions(spec);
                    let mut layer = UiLayer::new(&wid, wkind, 32, 32, 220, 64);
                    apply_layer_attrs(&mut layer, &pa);
                    if let Some(anc) = get_attr(&pa.kv, "anchor") {
                        let off = get_attr(&pa.kv, "off").and_then(parse_pair_i32).unwrap_or((24, 24));
                        let (ax, ay, aw, ah) = resolve_anchor(anc, off, layer.w, layer.h, 0, 0, cw as i32, ch as i32);
                        layer.x = ax; layer.y = ay; layer.w = aw; layer.h = ah;
                    }
                    if let Some(existing) = spec.layers.iter_mut().find(|l| l.id == wid) {
                        *existing = layer;
                    } else {
                        spec.layers.push(layer);
                    }
                } else {
                    warnings.push(format!("Unknown UI DSL command '{}'", other));
                }
            }
        }
    }

    UiDslReport {
        commands: executed,
        layers: spec.layers.len(),
        cards: spec.cards.len(),
        canvas: compute_ui_dimensions(spec),
        warnings,
    }
}

pub fn build_ui_from_dsl(dsl: &str) -> (UiGridSpec, UiDslReport) {
    let mut spec = default_spec();
    let rep = exec_ui_dsl(&mut spec, dsl);
    (spec, rep)
}
