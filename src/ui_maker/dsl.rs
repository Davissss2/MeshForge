// MeshForge UI Micro-DSL Parser, Auto-Layout Solver (hstack/vstack/grid/anchor) & Incremental Patcher

use std::collections::{HashMap, HashSet};

use super::compute_ui_dimensions;
use super::templates::get_ui_template;
use super::types::{
    get_ui_format, UiCardSpec, UiComponentDef, UiFooterSpec, UiGridSpec, UiHeaderSpec, UiLayer,
    UiTabBarSpec, UiTheme,
};

pub const UI_COMPACT_SPEC: &str = r#"MeshForge UI Micro-DSL (AI-first, newline or ';' separated, supports auto-layout, tokens, multi-node components, rich text, vector paths & 9-slice PNG art):
INIT/GLOBAL:
  ui [WxH] [mode=hud|modal|prompt|surface_gui] [format=desktop_16_9|hd_720|mobile_portrait|mobile_landscape|tablet_4_3|square_card|steam_capsule|roblox_thumb] [theme=cozy_choco|cartoon_sim|anime_jjs|horror_diegetic|cyber_hud|roblox_sim|anime_emerald|pixel_armory|rpg_bronze|tactical_dark|pastel_arcade|clean_pro] [font=nunito|montserrat|fredoka|buildersans|gotham|serif|pixel] [title="..."]
  template <name> | theme <name> | font <name> | format <fmt> | mode hud|modal|prompt|surface_gui | clear
  token $<name> <value>  # live design token (`token?` / `param` sets default only if unset by --var)
  include "tokens.uidsl" # modular file import (`include?` skips silently if missing)
  comp <Name> [k=def ...] { <widgets...> } | use <Name> [id=..] [k=val ...] [x=.. y=.. w=.. h=..]
  header "Title" [sub="..."] [pills="12k:#ffd43b,45:#22d3ee"]
  tabs "Tab1,Tab2,Tab3" [active=0]
  footer [cta="EQUIP"] [sec="SELL"] [stats="ATK:0.8:#ef4444,DEF:0.6:#38bdf8"]
  card "<badge>" "<title>" preset=<p> [rarity=#hex] [sub="..."]
  component <Name> ["Title"] [sub="..."] [bg=#top,#bot] [border=#hex] [fg=#hex]
AUTO-LAYOUT CONTAINERS (native Roblox UIListLayout/UIGridLayout/ScrollingFrame via scroll=y|x|xy or dynamic=true):
  hstack|vstack <id> [scroll=y|x|xy] [dynamic=true] [anchor=tl|tc|tr|ml|c|mr|bl|bc|br|fill] [off=dx,dy] [size=w,h|50%,30%] [w=auto] [rect=x,y,w,h] [gap=10] [pad=12] [justify=start|center|end|between|stretch] [align=start|center|end|stretch] [aspect=16:9] [bg=#top,#bot] [border=#hex] [rad=12] [gloss=true] [lip=#hex] [pat=stripes] [blur=8] { ... }
  zstack|overlay <id> [anchor=...] [off=dx,dy] [size=w,h] [w=auto] [bg=#top,#bot] [rad=12] [clip=0|1] { child anchor=tl|tr|bl|br|center off=dx,dy [hide_on_touch=true] ... }
  grid <id> cols=4 [scroll=y] [dynamic=true] [anchor=c] [size=w,h] [gap=10] [pad=12] [bg=#top,#bot] { ... }
WIDGETS (standalone with rect=/anchor= OR inside containers with optional w=/h=/w=auto/flex=):
  panel|btn|img_btn|bar|radial|divider|badge|text|image|icon3d|icon2d|slot|input|toggle|slider|tooltip|dialogue|minimap|skill_node|path <id> ["Text"|"M 0,0 L 100,20 Z"]
  attrs: w=auto h=auto aspect=W:H gloss=true lip=#hex rim=#hex hide_on_touch=true open=<Modal> toggle_modal=<Modal> close=true tab=<grp>:<page> group=<g> page=<p> action=<cmd> key=<KeyCode> hidden=true path="M..." viewbox="0 0 W H" font_px=N clip=1 img="path.png" asset="rbxassetid://..." tint=#hex clickable=true scale=fit|crop|stretch|tile|slice|1..6 slice=l,t,r,b|x0,y0,x1,y1 slice_scale=auto|<num> rpath="HUD.Coins.ValueLabel" active=false scroll=y|x|xy bg=#top[,#bot]|#RRGGBBAA|transparent border=#hex fg=#hex accent=#hex r|rad=N cut=N stroke=N skew=N rot=deg glow=#hex glow_r=N glow_op=0..1 role=backdrop|fx|glow|chrome val=0..1 font=black|extrabold|bold|semibold|regular|nunito|montserrat|buildersans|fredoka|sans|pixel font_path="font.ttf" pat=studs|studs_stripes|stripes|rainbow|halftone|grid|hex anim=bob|pulse|rainbow|shine|spin|float|shake|glow_pulse|hover blur=N sblur=N op=0..1 grad=deg|radial|radial_fade icon=close|... preset=<3d> dsl="..." yaw=N pitch=N state=normal|hover|pressed|disabled|active align=left|center|right sub="..." extra="x99|CD:0.4|parent_id"
  icon2d names: coin|coin_round|gem|star|sparkle|heart|shield|sword|slash|gear|search|close|crown|lock|check|play|bag|bolt|flame|trophy|plus|minus|arrow_r|arrow_l|volume|helmet|dice|scroll|shop|book|skull|hand|portal|user|bell|mail|map|home|refresh
  rich text inline markup in labels: [#RRGGBB]colored[/] and [ico:star|heart|coin|sword|shield|bolt|flame|gem|crown|check|play]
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
    let mut chars = src.chars().peekable();

    while let Some(ch) = chars.next() {
        if let Some(q) = in_q {
            cur.push(ch);
            if !prev_esc && ch == q {
                in_q = None;
            }
            prev_esc = !prev_esc && ch == '\\';
            continue;
        }
        prev_esc = false;
        // Strip `# ...` (only at line/statement start or followed by whitespace, NEVER `#RRGGBB` hex colors!) and `// ...` comments cleanly even inside `{ ... }` blocks!
        let at_stmt_start = cur.is_empty() || cur.ends_with('\n') || cur.ends_with('{') || cur.ends_with(';')
            || cur.rsplit(['\n', ';', '{']).next().map(|s| s.trim().is_empty()).unwrap_or(false);
        if ch == '#' && (at_stmt_start || chars.peek().map(|&nc| nc.is_whitespace() || nc == '#').unwrap_or(true)) {
            while let Some(&nc) = chars.peek() {
                if nc == '\n' { break; }
                chars.next();
            }
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'/') && !cur.ends_with(':') {
            chars.next();
            while let Some(&nc) = chars.peek() {
                if nc == '\n' { break; }
                chars.next();
            }
            continue;
        }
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

fn find_unquoted_brace(s: &str) -> Option<usize> {
    let mut in_q: Option<char> = None;
    let mut prev_esc = false;
    let mut prev = '\0';
    for (idx, ch) in s.char_indices() {
        if let Some(q) = in_q {
            if !prev_esc && ch == q { in_q = None; }
            prev_esc = !prev_esc && ch == '\\';
            prev = ch;
            continue;
        }
        prev_esc = false;
        if ch == '"' || ch == '\'' {
            in_q = Some(ch);
        } else if ch == '{' && prev != '$' {
            return Some(idx);
        }
        prev = ch;
    }
    None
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

fn default_anchor_offset(anchor: &str) -> (i32, i32) {
    match anchor.to_lowercase().as_str() {
        "c" | "cc" | "mc" | "center" | "mid" | "middle" | "fill" => (0, 0),
        "tc" | "top_center" | "top" => (0, 24),
        "bc" | "bot_center" | "bottom_center" | "bottom" => (0, -24),
        "ml" | "mid_left" | "left" => (24, 0),
        "mr" | "mid_right" | "right" => (-24, 0),
        "tl" | "top_left" => (24, 24),
        "tr" | "top_right" => (-24, 24),
        "bl" | "bot_left" | "bottom_left" => (24, -24),
        "br" | "bot_right" | "bottom_right" => (-24, -24),
        _ => (0, 0),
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
        "c" | "cc" | "mc" | "center" | "mid" | "middle" => (box_x + (box_w - w) / 2 + ox, box_y + (box_h - h) / 2 + oy, w, h),
        "mr" | "mid_right" | "right" => (box_x + box_w - w + ox, box_y + (box_h - h) / 2 + oy, w, h),
        "bl" | "bot_left" | "bottom_left" => (box_x + ox, box_y + box_h - h + oy, w, h),
        "bc" | "bot_center" | "bottom_center" | "bottom" => (box_x + (box_w - w) / 2 + ox, box_y + box_h - h + oy, w, h),
        "br" | "bot_right" | "bottom_right" => (box_x + box_w - w + ox, box_y + box_h - h + oy, w, h),
        _ => (box_x + ox, box_y + oy, w, h),
    }
}

struct ParsedAttrs {
    text: Option<String>,
    pos_rect: Option<(i32, i32, i32, i32)>,
    kv: Vec<(String, String)>,
}

fn parse_attrs(tokens: &[String]) -> ParsedAttrs {
    let mut text = None;
    let mut kv = Vec::new();
    let mut nums: Vec<i32> = Vec::new();
    for tok in tokens {
        let is_quoted = (tok.starts_with('"') && tok.ends_with('"')) || (tok.starts_with('\'') && tok.ends_with('\''));
        if !is_quoted {
            if let Some(eq) = tok.find('=') {
                let k = tok[..eq].trim().to_lowercase();
                if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                    let v = unquote(&tok[eq + 1..]);
                    kv.push((k, v));
                    continue;
                }
            }
        }
        if nums.len() < 4 && !is_quoted && tok.parse::<i32>().is_ok() {
            nums.push(tok.parse::<i32>().unwrap());
        } else if text.is_none() {
            text = Some(unquote(tok));
        }
    }
    if nums.len() == 1 && text.is_none() {
        text = Some(nums[0].to_string());
    }
    let pos_rect = if nums.len() == 4 { Some((nums[0], nums[1], nums[2], nums[3])) } else { None };
    ParsedAttrs { text, pos_rect, kv }
}

fn get_attr<'a>(kv: &'a [(String, String)], key: &str) -> Option<&'a str> {
    kv.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn apply_layer_attrs(layer: &mut UiLayer, parsed: &ParsedAttrs) {
    if let Some((x, y, w, h)) = parsed.pos_rect {
        layer.x = x; layer.y = y; layer.w = w; layer.h = h;
    }
    if let Some(ref t) = parsed.text {
        layer.text = t.clone();
    }
    for (k, v) in &parsed.kv {
        match k.as_str() {
            "text" | "label" | "title" => layer.text = v.clone(),
            "sub" | "sub_text" => layer.sub_text = v.clone(),
            "x" => if let Ok(n) = v.parse() { layer.x = n; },
            "y" => if let Ok(n) = v.parse() { layer.y = n; },
            "w" => {
                if v.eq_ignore_ascii_case("auto") {
                    layer.auto_w = true;
                } else if let Ok(n) = v.parse() {
                    layer.w = n;
                    layer.auto_w = false;
                }
            }
            "h" => {
                if v.eq_ignore_ascii_case("auto") {
                    layer.auto_h = true;
                } else if let Ok(n) = v.parse() {
                    layer.h = n;
                    layer.auto_h = false;
                }
            }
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
            "fill" => {
                if matches!(layer.kind.as_str(), "bar" | "radial" | "slider" | "toggle") {
                    layer.accent = v.clone();
                } else {
                    let mut sp = v.split(',');
                    if let Some(t) = sp.next() {
                        layer.bg_top = t.trim().into();
                        layer.bg_bot = sp.next().map(|s| s.trim().into()).unwrap_or_else(|| t.trim().into());
                    }
                }
            }
            "bg_top" => layer.bg_top = v.clone(),
            "bg_bot" => layer.bg_bot = v.clone(),
            "border" | "brd" => layer.border = v.clone(),
            "fg" | "color" => layer.fg = v.clone(),
            "accent" | "ac" | "bar_color" | "fill_color" => layer.accent = v.clone(),
            "r" | "rad" | "radius" => if let Ok(n) = v.parse() {
                layer.radius_px = n;
                layer.radius_explicit = true;
            },
            "cut" => if let Ok(n) = v.parse() { layer.cut_px = n; },
            "stroke" => if let Ok(n) = v.parse::<u32>() {
                layer.stroke_px = n;
                layer.stroke_none = n == 0;
                layer.stroke_explicit = true;
            },
            "skew" => if let Ok(n) = v.parse() { layer.skew_px = n; },
            "rot" | "rotation" | "angle" => if let Ok(f) = v.parse() { layer.rot_deg = f; },
            "glow" => layer.glow = if v == "none" || v == "0" { String::new() } else { v.clone() },
            "glow_r" | "glow_radius" => if let Ok(n) = v.parse() { layer.glow_r = n; },
            "glow_op" | "glow_alpha" => if let Ok(f) = v.parse() { layer.glow_op = f; },
            "role" => layer.role = v.to_lowercase(),
            "val" | "value" => if let Ok(f) = v.parse() { layer.value = f; },
            "checked" | "on" => {
                let lv = v.trim().to_ascii_lowercase();
                layer.value = if matches!(lv.as_str(), "1" | "true" | "yes" | "on") { 1.0 } else { 0.0 };
            }
            "scale" => {
                if let Ok(n) = v.parse::<u32>() {
                    layer.font_scale = n;
                } else {
                    let sv = v.trim().to_ascii_lowercase();
                    layer.image_scale = match sv.as_str() {
                        "fit" | "contain" => "fit".into(),
                        "crop" | "cover" => "crop".into(),
                        "stretch" => "stretch".into(),
                        "tile" => "tile".into(),
                        "slice" | "9slice" => "slice".into(),
                        _ => sv,
                    };
                }
            }
            "scale_type" | "img_scale" => {
                let sv = v.trim().to_ascii_lowercase();
                layer.image_scale = match sv.as_str() {
                    "fit" | "contain" => "fit".into(),
                    "crop" | "cover" => "crop".into(),
                    "stretch" => "stretch".into(),
                    "tile" => "tile".into(),
                    "slice" | "9slice" => "slice".into(),
                    _ => sv,
                };
            }
            "font_scale" => if let Ok(n) = v.parse() { layer.font_scale = n; },
            "font" | "font_style" => layer.font_style = v.clone(),
            "italic" => {
                if v != "0" && !v.eq_ignore_ascii_case("false") {
                    if !layer.font_style.to_ascii_lowercase().contains("italic") {
                        if layer.font_style.is_empty() {
                            layer.font_style = "bold_italic".into();
                        } else {
                            layer.font_style.push_str("_italic");
                        }
                    }
                }
            }
            "pat" | "pattern" => layer.pattern = v.clone(),
            "anim" => layer.anim = v.clone(),
            "blur" | "blur_px" => if let Ok(n) = v.parse() { layer.blur_px = n; },
            "sblur" | "shadow_blur" => if let Ok(n) = v.parse() {
                layer.shadow_blur = n;
                if n > 0 {
                    layer.shadow = true;
                    layer.shadow_explicit = true;
                }
            },
            "shadow" => {
                layer.shadow = v != "0" && v != "false" && v != "none";
                layer.shadow_explicit = true;
            }
            "op" | "opacity" => if let Ok(f) = v.parse() { layer.opacity = f; },
            "grad" | "grad_angle" => {
                let low = v.to_lowercase();
                if low == "radial" {
                    layer.grad_angle = -1.0;
                } else if low == "radial_fade" || low == "orb" || low == "spot" {
                    layer.grad_angle = -2.0;
                } else if let Ok(f) = v.parse() {
                    layer.grad_angle = f;
                }
            }
            "icon" => layer.icon = v.clone(),
            "preset" => layer.preset = if v.is_empty() { None } else { Some(v.clone()) },
            "dsl" => layer.dsl = if v.is_empty() { None } else { Some(v.clone()) },
            "yaw" => if let Ok(f) = v.parse() { layer.yaw = f; },
            "pitch" => if let Ok(f) = v.parse() { layer.pitch = f; },
            "state" => layer.state = v.clone(),
            "align" => layer.align = v.clone(),
            "extra" | "qty" | "placeholder" | "parent" => layer.extra = v.clone(),
            "img" | "image" | "src" | "image_path" => {
                if v.is_empty() || v == "none" {
                    layer.image_path = None;
                } else if v.starts_with("rbxassetid://") || v.starts_with("decal:") {
                    layer.asset_id = Some(v.clone());
                    layer.image_path = None;
                } else {
                    layer.image_path = Some(v.clone());
                }
            }
            "slice" | "slice_center" | "9slice" => {
                if let Some((x0, y0, x1, y1)) = parse_rect_i32(v) {
                    layer.slice_center = Some([x0, y0, x1, y1]);
                    layer.slice_insets = false;
                } else if let Ok(u) = v.trim().parse::<i32>() {
                    layer.slice_center = Some([u, u, u, u]);
                    layer.slice_insets = true;
                }
            }
            "slice_insets" => {
                if let Some((l, t, r, b)) = parse_rect_i32(v) {
                    layer.slice_center = Some([l, t, r, b]);
                    layer.slice_insets = true;
                } else if let Ok(u) = v.trim().parse::<i32>() {
                    layer.slice_center = Some([u, u, u, u]);
                    layer.slice_insets = true;
                }
            }
            "slice_scale" => {
                if v.trim().eq_ignore_ascii_case("auto") {
                    layer.slice_scale = 0.0;
                } else if let Ok(f) = v.parse::<f32>() {
                    layer.slice_scale = f;
                }
            }
            "font_path" | "ttf" | "otf" => {
                layer.font_path = if v.is_empty() || v == "none" { None } else { Some(v.clone()) };
            }
            "asset" | "asset_id" | "rbx" => {
                let norm = if v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() {
                    format!("rbxassetid://{}", v)
                } else {
                    v.clone()
                };
                layer.asset_id = if norm.is_empty() || norm == "none" { None } else { Some(norm) };
            }
            "rpath" | "roblox_path" | "target_path" => {
                layer.roblox_path = if v.is_empty() || v == "none" { None } else { Some(v.clone()) };
            }
            "active" => {
                layer.active = Some(v != "0" && !v.eq_ignore_ascii_case("false"));
            }
            "scroll" => {
                let sv = v.to_lowercase();
                layer.scroll = if matches!(sv.as_str(), "y" | "x" | "xy" | "true" | "1") {
                    if sv == "true" || sv == "1" { "y".into() } else { sv }
                } else { String::new() };
            }
            "component" => {
                layer.component_name = if v.is_empty() || v == "none" { None } else { Some(v.clone()) };
            }
            "parent_id" | "in" => {
                layer.parent_id = if v.is_empty() || v == "none" { None } else { Some(v.clone()) };
            }
            "layout" | "layout_kind" => layer.layout_kind = v.to_lowercase(),
            "gap" | "layout_gap" => if let Ok(n) = v.parse() { layer.layout_gap = n; },
            "pad" | "layout_pad" => if let Ok(n) = v.parse() { layer.layout_pad = n; },
            "cols" | "layout_cols" => if let Ok(n) = v.parse() { layer.layout_cols = n; },
            "justify" => layer.justify = v.to_lowercase(),
            "align_items" | "valign" => layer.align_items = v.to_lowercase(),
            "blend" | "blend_mode" => layer.blend_mode = v.to_lowercase(),
            "aspect" | "aspect_ratio" => {
                if let Some(f) = parse_aspect_val(v) {
                    layer.aspect_ratio = f;
                }
            }
            "clip" | "clip_children" => layer.clip_children = v != "0" && v != "false",
            "font_px" | "px" => if let Ok(f) = v.parse() { layer.font_px = f; },
            "tstroke" | "text_stroke" => if let Ok(f) = v.parse() { layer.text_stroke = f; },
            "tborder" | "text_border" => layer.text_border = if v == "none" { String::new() } else { v.clone() },
            "gloss" | "glossy" => layer.glossy = Some(v != "0" && !v.eq_ignore_ascii_case("false")),
            "bevel" | "inner_bevel" => layer.bevel = v != "0" && !v.eq_ignore_ascii_case("false"),
            "lip" | "lip_color" => {
                layer.lip = if v.is_empty() || v.eq_ignore_ascii_case("none") { String::new() } else { v.clone() };
            }
            "rim" | "inner_rim" | "rim_color" => {
                layer.rim = if v.is_empty() || v.eq_ignore_ascii_case("none") { String::new() } else { v.clone() };
            }
            "hide_on_touch" | "desktop_only" => {
                layer.hide_on_touch = v != "0" && !v.eq_ignore_ascii_case("false");
            }
            "clickable" | "click" => layer.clickable = v != "0" && !v.eq_ignore_ascii_case("false"),
            "tint" | "img_tint" | "image_color" => {
                layer.tint = if v.is_empty() || v.eq_ignore_ascii_case("none") { String::new() } else { v.clone() };
            }
            "path" | "d" | "path_data" => layer.path_data = v.clone(),
            "viewbox" | "vb" => {
                let nums: Vec<f32> = v
                    .split(|c: char| c == ',' || c.is_ascii_whitespace())
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| s.parse::<f32>().ok())
                    .collect();
                if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                    layer.viewbox = Some([nums[0], nums[1], nums[2], nums[3]]);
                } else if nums.len() == 2 && nums[0] > 0.0 && nums[1] > 0.0 {
                    layer.viewbox = Some([0.0, 0.0, nums[0], nums[1]]);
                }
            }
            "visible" => layer.visible = v != "0" && v != "false",
            "hidden" | "start_hidden" => {
                layer.start_hidden = v != "0" && !v.eq_ignore_ascii_case("false");
            }
            "open" | "open_modal" => {
                if !v.is_empty() && !v.eq_ignore_ascii_case("none") {
                    layer.action = format!("open:{}", v.trim());
                    layer.clickable = true;
                }
            }
            "toggle_modal" => {
                if !v.is_empty() && !v.eq_ignore_ascii_case("none") {
                    layer.action = format!("toggle:{}", v.trim());
                    layer.clickable = true;
                }
            }
            "close" | "close_modal" => {
                if v != "0" && !v.eq_ignore_ascii_case("false") {
                    layer.action = "close".into();
                    layer.clickable = true;
                }
            }
            "tab" | "switch_tab" => {
                let tv = v.trim();
                if !tv.is_empty() && !tv.eq_ignore_ascii_case("none") {
                    layer.action = format!("tab:{}", tv);
                    if let Some((grp, _)) = tv.split_once(':') {
                        if layer.tab_group.is_empty() && !grp.trim().is_empty() {
                            layer.tab_group = grp.trim().into();
                        }
                    }
                    layer.clickable = true;
                }
            }
            "action" | "onclick" | "on_click" => {
                layer.action = if v.eq_ignore_ascii_case("none") { String::new() } else { v.trim().into() };
                if !layer.action.is_empty() {
                    layer.clickable = true;
                }
            }
            "group" | "tab_group" => {
                layer.tab_group = if v.eq_ignore_ascii_case("none") { String::new() } else { v.trim().into() };
            }
            "page" | "tab_page" => {
                let pv = v.trim();
                if pv.eq_ignore_ascii_case("none") {
                    layer.tab_page.clear();
                } else if let Some((grp, pg)) = pv.split_once(':') {
                    if layer.tab_group.is_empty() && !grp.trim().is_empty() {
                        layer.tab_group = grp.trim().into();
                    }
                    layer.tab_page = pg.trim().into();
                } else {
                    layer.tab_page = pv.into();
                }
            }
            "key" | "hotkey" | "toggle_key" => {
                layer.hotkey = if v.eq_ignore_ascii_case("none") { String::new() } else { v.trim().into() };
            }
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
        "cooldown_radial" | "cd_radial" | "cooldown" => Some("cooldown_radial"),
        "divider" | "sep" => Some("divider"),
        "badge" | "pill" => Some("badge"),
        "text" | "label" => Some("text"),
        "icon3d" | "model" => Some("icon3d"),
        "icon2d" | "ico" => Some("icon2d"),
        "image" | "img" | "img_btn" | "image_button" | "imagebutton" => Some("image"),
        "slot" | "item" => Some("slot"),
        "viewport" | "viewport_frame" | "viewportframe" | "vp" => Some("viewport"),
        "viewport_card" | "vp_card" | "item_card" => Some("viewport_card"),
        "input" | "search" => Some("input"),
        "toggle" | "switch" => Some("toggle"),
        "slider" | "range" => Some("slider"),
        "tooltip" | "tip" => Some("tooltip"),
        "dialogue" | "dialog" => Some("dialogue"),
        "minimap" | "radar" => Some("minimap"),
        "skill_node" | "node" => Some("skill_node"),
        "path" | "svg_path" | "shape" => Some("path"),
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
        layout_mode: String::new(),
        tokens: HashMap::new(),
        components: HashMap::new(),
    }
}

/// Returns true only when `$name` or `${name}` appears as a complete variable identifier (not a prefix like `$yaw` for `y`).
fn uses_var(src: &str, name: &str) -> bool {
    let braced = format!("${{{}}}", name);
    if src.contains(&braced) {
        return true;
    }
    let pat = format!("${}", name);
    let mut rest = src;
    while let Some(pos) = rest.find(&pat) {
        let after = &rest[pos + pat.len()..];
        let boundary_ok = after
            .bytes()
            .next()
            .map(|b| !(b.is_ascii_alphanumeric() || b == b'_'))
            .unwrap_or(true);
        if boundary_ok {
            return true;
        }
        rest = after;
    }
    false
}

/// Substitutes `$name` and `${name}` token/parameter references without clobbering longer identifiers.
/// If a value containing `;` or whitespace is substituted into an unquoted `key=$var` position, wraps it safely in quotes.
fn substitute_vars(src: &str, vars: &HashMap<String, String>) -> String {
    if vars.is_empty() || !src.contains('$') {
        return src.to_string();
    }
    let mut keys: Vec<&String> = vars.keys().collect();
    keys.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut out = src.to_string();
    for k in keys {
        let Some(val) = vars.get(k) else { continue; };
        let needs_quote_if_unquoted = val.contains(';') || val.contains('\n') || (val.contains(' ') && !val.starts_with('"'));
        let safe_val = |prefix: &str| -> String {
            if !needs_quote_if_unquoted {
                return val.clone();
            }
            // Check if we are currently inside double/single quotes by counting unescaped quotes in `prefix`
            let mut in_q: Option<char> = None;
            let mut esc = false;
            for ch in prefix.chars() {
                if let Some(q) = in_q {
                    if !esc && ch == q { in_q = None; }
                    esc = !esc && ch == '\\';
                } else if ch == '"' || ch == '\'' {
                    in_q = Some(ch);
                    esc = false;
                }
            }
            let is_plain_text = !val.contains('=') && !val.contains('{') && !val.contains(';');
            let at_positional = prefix.is_empty() || prefix.chars().last().map(|c| c.is_whitespace()).unwrap_or(false);
            if in_q.is_none() && (prefix.ends_with('=') || (is_plain_text && at_positional)) {
                format!("\"{}\"", val.replace('\\', "\\\\").replace('"', "\\\""))
            } else {
                val.clone()
            }
        };
        let braced = format!("${{{}}}", k);
        if out.contains(&braced) {
            let mut next = String::with_capacity(out.len());
            let mut rest = out.as_str();
            while let Some(pos) = rest.find(&braced) {
                next.push_str(&rest[..pos]);
                let rep = safe_val(&next);
                next.push_str(&rep);
                rest = &rest[pos + braced.len()..];
            }
            next.push_str(rest);
            out = next;
        }
        let pat = format!("${}", k);
        if !out.contains(&pat) {
            continue;
        }
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(&pat) {
            next.push_str(&rest[..pos]);
            let after = &rest[pos + pat.len()..];
            let boundary_ok = after
                .bytes()
                .next()
                .map(|b| !(b.is_ascii_alphanumeric() || b == b'_'))
                .unwrap_or(true);
            if boundary_ok {
                let rep = safe_val(&next);
                next.push_str(&rep);
            } else {
                next.push_str(&pat);
            }
            rest = after;
        }
        next.push_str(rest);
        out = next;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn instantiate_component(
    name: &str,
    args_tokens: &[String],
    slot_override: Option<(i32, i32, i32, i32)>,
    parent_id: Option<&str>,
    depth: u8,
    spec: &mut UiGridSpec,
    warnings: &mut Vec<String>,
) {
    if depth >= 8 {
        warnings.push(format!("use {}: recursion depth limit reached", name));
        return;
    }
    let Some(comp) = spec.components.get(name).cloned() else {
        warnings.push(format!("use: component '{}' not found", name));
        return;
    };
    let pa = parse_attrs(args_tokens);
    let inst_id = get_attr(&pa.kv, "id")
        .map(|s| s.to_string())
        .or_else(|| pa.text.clone())
        .unwrap_or_else(|| format!("{}_{}", name, spec.layers.len() + 1));

    let mut vars = spec.tokens.clone();
    for (k, v) in &comp.params {
        vars.insert(k.clone(), v.clone());
    }
    for (k, v) in &pa.kv {
        vars.insert(k.clone(), v.clone());
    }
    vars.insert("id".into(), inst_id.clone());

    let (cw, ch) = compute_ui_dimensions(spec);
    let (mut dx, mut dy) = slot_override.map(|r| (r.0, r.1)).unwrap_or((0, 0));
    if let Some(r) = get_attr(&pa.kv, "rect").and_then(parse_rect_i32) {
        dx = r.0;
        dy = r.1;
        vars.insert("w".into(), r.2.to_string());
        vars.insert("h".into(), r.3.to_string());
    } else if let Some(p) = get_attr(&pa.kv, "pos").and_then(parse_pair_i32) {
        dx = p.0;
        dy = p.1;
    } else if let Some(anc) = get_attr(&pa.kv, "anchor") {
        let req_w = get_attr(&pa.kv, "w")
            .and_then(|s| s.parse().ok())
            .or_else(|| vars.get("w").and_then(|s| s.parse().ok()))
            .unwrap_or(240);
        let req_h = get_attr(&pa.kv, "h")
            .and_then(|s| s.parse().ok())
            .or_else(|| vars.get("h").and_then(|s| s.parse().ok()))
            .unwrap_or(140);
        let off = get_attr(&pa.kv, "off")
            .and_then(parse_pair_i32)
            .unwrap_or_else(|| default_anchor_offset(anc));
        let (ax, ay, _, _) = resolve_anchor(anc, off, req_w, req_h, 0, 0, cw as i32, ch as i32);
        dx = ax;
        dy = ay;
    } else {
        if let Some(x) = get_attr(&pa.kv, "x").and_then(|s| s.parse().ok()) {
            dx = x;
        }
        if let Some(y) = get_attr(&pa.kv, "y").and_then(|s| s.parse().ok()) {
            dy = y;
        }
    }
    if let Some(sr) = slot_override {
        vars.entry("w".into()).or_insert_with(|| sr.2.to_string());
        vars.entry("h".into()).or_insert_with(|| sr.3.to_string());
    }
    vars.insert("x".into(), dx.to_string());
    vars.insert("y".into(), dy.to_string());

    let expanded = substitute_vars(&comp.body, &vars);

    // Evaluate component body in an isolated child spec so repeated `use` never clobbers earlier instances
    let mut sub = default_spec();
    sub.canvas_w = spec.canvas_w;
    sub.canvas_h = spec.canvas_h;
    sub.theme = spec.theme.clone();
    sub.tokens = vars;
    sub.components = spec.components.clone();
    let _ = exec_ui_dsl_depth(&mut sub, &expanded, depth + 1, warnings);
    if let Some((_, _, sw, sh)) = slot_override {
        let mut clamped_any = false;
        for l in &mut sub.layers {
            if l.parent_id.is_none() && (l.w > sw || l.h > sh) {
                l.w = l.w.min(sw).max(16);
                l.h = l.h.min(sh).max(12);
                clamped_any = true;
            }
        }
        if clamped_any {
            super::layout::resolve_retained_layouts(&mut sub);
        }
    }

    let explicit_id = get_attr(&pa.kv, "id").is_some();
    let existing_ids: HashSet<String> = spec.layers.iter().map(|l| l.id.clone()).collect();
    let mut id_remap: HashMap<String, String> = HashMap::new();
    for l in &sub.layers {
        let should_prefix = existing_ids.contains(&l.id)
            || (explicit_id && !l.id.starts_with(&inst_id));
        if should_prefix {
            let mut cand = format!("{}_{}", inst_id, l.id);
            let mut seq = 2usize;
            while existing_ids.contains(&cand) || id_remap.values().any(|v| v == &cand) {
                cand = format!("{}_{}_{}", inst_id, l.id, seq);
                seq += 1;
            }
            id_remap.insert(l.id.clone(), cand);
        }
    }

    let explicit_parent = parent_id
        .map(|s| s.to_string())
        .or_else(|| get_attr(&pa.kv, "parent_id").or_else(|| get_attr(&pa.kv, "in")).map(|s| s.to_string()));

    let body_uses_x = uses_var(&comp.body, "x");
    let body_uses_y = uses_var(&comp.body, "y");

    for mut l in sub.layers {
        if let Some(new_id) = id_remap.get(&l.id) {
            l.id = new_id.clone();
        }
        if let Some(ref pid) = l.parent_id {
            if let Some(new_pid) = id_remap.get(pid) {
                l.parent_id = Some(new_pid.clone());
            }
        } else if let Some(ref ep) = explicit_parent {
            l.parent_id = Some(ep.clone());
        }
        if !body_uses_x {
            l.x += dx;
        }
        if !body_uses_y {
            l.y += dy;
        }
        spec.layers.push(l);
    }
}

fn parse_dim_px(raw: &str, basis: i32) -> Option<i32> {
    let t = raw.trim();
    if let Some(pct_s) = t.strip_suffix('%') {
        let pct = pct_s.trim().parse::<f32>().ok()?;
        return Some(((basis as f32 * pct / 100.0).round() as i32).max(8));
    }
    t.parse::<f32>().ok().map(|v| v.round() as i32)
}

fn parse_size_pair(raw: &str, bw: i32, bh: i32) -> Option<(i32, i32)> {
    let (a, b) = raw.split_once(',').or_else(|| raw.split_once('x'))?;
    Some((parse_dim_px(a, bw)?, parse_dim_px(b, bh)?))
}

fn parse_aspect_val(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if let Some((a, b)) = t.split_once(':').or_else(|| t.split_once('/')) {
        let af = a.trim().parse::<f32>().ok()?;
        let bf = b.trim().parse::<f32>().ok()?;
        if bf.abs() > 1e-4 && af > 0.0 {
            return Some(af / bf);
        }
        return None;
    }
    t.parse::<f32>().ok().filter(|f| *f > 0.01)
}

/// Computes snug pixel width (`w=auto`) from real font metrics + horizontal padding (+ optional icon).
pub(super) fn compute_snug_layer_w(layer: &UiLayer) -> i32 {
    let fstyle = layer.font_path.as_deref().unwrap_or(layer.font_style.as_str());
    let sc = layer.font_scale.clamp(1, 6) as i32;
    let eff_px = if layer.font_px > 0.5 {
        layer.font_px.clamp(6.0, 240.0)
    } else if fstyle == "pixel" {
        (sc * 7) as f32
    } else {
        super::font::ttf_px_h(sc)
    };
    let text_w = if layer.text.is_empty() {
        0
    } else {
        layer
            .text
            .split('\n')
            .map(|ln| super::font::styled_text_width_px(ln, eff_px, fstyle))
            .max()
            .unwrap_or(0)
    };
    let pad_x = if layer.layout_pad > 0 {
        layer.layout_pad as i32
    } else if layer.kind == "text" {
        8
    } else {
        18
    };
    let icon_extra = if layer.icon.is_empty() {
        0
    } else {
        let ir = (layer.h.max(24) / 4).clamp(7, 16);
        ir * 2 + if layer.text.is_empty() { 0 } else { 10 }
    };
    let safety = if layer.text.is_empty() { 0 } else { 6 };
    (text_w + icon_extra + pad_x * 2 + safety).max(28)
}

/// Computes snug pixel height (`h=auto`) from real font metrics + vertical padding.
pub(super) fn compute_snug_layer_h(layer: &UiLayer) -> i32 {
    let fstyle = layer.font_path.as_deref().unwrap_or(layer.font_style.as_str());
    let sc = layer.font_scale.clamp(1, 6) as i32;
    let eff_px = if layer.font_px > 0.5 {
        layer.font_px.clamp(6.0, 240.0)
    } else if fstyle == "pixel" {
        (sc * 7) as f32
    } else {
        super::font::ttf_px_h(sc)
    };
    let lines = layer.text.split('\n').count().max(1) as i32;
    let lh = super::font::text_visual_h_px(eff_px, fstyle);
    let pad_y = if layer.layout_pad > 0 { layer.layout_pad as i32 } else if layer.kind == "text" { 4 } else { 10 };
    (lh * lines + (lines - 1) * 6 + pad_y * 2).max(24)
}

fn is_container_cmd(cmd: &str) -> bool {
    matches!(cmd, "hstack" | "vstack" | "grid" | "zstack" | "overlay")
}

#[allow(clippy::too_many_arguments)]
fn layout_container(
    kind: &str,
    header_tokens: &[String],
    inner_body: &str,
    box_rect: (i32, i32, i32, i32),
    is_nested: bool,
    parent_id: Option<&str>,
    depth: u8,
    spec: &mut UiGridSpec,
    warnings: &mut Vec<String>,
) {
    let id = header_tokens.get(1).map(|s| unquote(s)).unwrap_or_else(|| format!("{}_{}", kind, spec.layers.len() + 1));
    let parsed = parse_attrs(if header_tokens.len() > 2 { &header_tokens[2..] } else { &[] });

    let is_zstack = matches!(kind, "zstack" | "overlay");
    let canonical_kind = if is_zstack { "zstack" } else { kind };
    let container_auto_w = get_attr(&parsed.kv, "w").map(|s| s.eq_ignore_ascii_case("auto")).unwrap_or(false);
    let container_auto_h = get_attr(&parsed.kv, "h").map(|s| s.eq_ignore_ascii_case("auto")).unwrap_or(false);

    let (bx, by, bw, bh) = box_rect;
    let mut rx = bx;
    let mut ry = by;
    let mut rw = get_attr(&parsed.kv, "w").and_then(|s| parse_dim_px(s, bw)).unwrap_or(bw);
    let mut rh = get_attr(&parsed.kv, "h").and_then(|s| parse_dim_px(s, bh)).unwrap_or(bh);
    if let Some(sz) = get_attr(&parsed.kv, "size").and_then(|s| parse_size_pair(s, bw, bh)) {
        rw = sz.0;
        rh = sz.1;
    }
    if is_nested {
        // Strictly stay within parent container's allocated slot so nested grid/hstack NEVER overflows or collides!
        rw = rw.min(bw).max(16);
        rh = rh.min(bh).max(12);
        rx = bx;
        ry = by;
    } else if let Some(r) = get_attr(&parsed.kv, "rect").and_then(parse_rect_i32) {
        rx = r.0; ry = r.1; rw = r.2; rh = r.3;
    } else if let Some(anc) = get_attr(&parsed.kv, "anchor") {
        let off = get_attr(&parsed.kv, "off").and_then(parse_pair_i32).unwrap_or_else(|| default_anchor_offset(anc));
        let (ax, ay, aw, ah) = resolve_anchor(anc, off, rw, rh, bx, by, bw, bh);
        rx = ax; ry = ay; rw = aw; rh = ah;
    } else if let Some(p) = get_attr(&parsed.kv, "pos").and_then(parse_pair_i32) {
        rx = p.0; ry = p.1;
    }

    let is_opaque_bg = |key: &str| -> bool {
        get_attr(&parsed.kv, key)
            .map(|raw| {
                let t = raw.trim();
                if t.is_empty()
                    || t.eq_ignore_ascii_case("transparent")
                    || t.eq_ignore_ascii_case("none")
                    || t.eq_ignore_ascii_case("clear")
                {
                    return false;
                }
                if t.starts_with('#') && t.len() == 9 && &t[7..9] == "00" {
                    return false;
                }
                true
            })
            .unwrap_or(false)
    };
    let has_visual_chrome = is_opaque_bg("bg")
        || is_opaque_bg("bg_top")
        || get_attr(&parsed.kv, "border").is_some()
        || get_attr(&parsed.kv, "blur").is_some()
        || get_attr(&parsed.kv, "asset").is_some()
        || get_attr(&parsed.kv, "img").is_some()
        || get_attr(&parsed.kv, "lip").is_some()
        || get_attr(&parsed.kv, "rim").is_some()
        || parsed.text.is_some();
    let default_pad = if !has_visual_chrome || is_zstack { 0 } else if is_nested { 4 } else { 12 };
    let pad: i32 = get_attr(&parsed.kv, "pad").and_then(|s| s.parse().ok()).unwrap_or(default_pad).clamp(0, 64);
    let gap: i32 = get_attr(&parsed.kv, "gap").and_then(|s| s.parse().ok()).unwrap_or(10).clamp(0, 64);
    let cols: i32 = get_attr(&parsed.kv, "cols").and_then(|s| s.parse().ok()).unwrap_or(3).clamp(1, 12);
    let mut top_extra = 0;
    let bg_layer_idx = spec.layers.len();
    {
        let mut bg = UiLayer::new(&id, "panel", rx, ry, rw, rh);
        if !has_visual_chrome {
            bg.opacity = 0.0;
            bg.shadow = false;
        }
        apply_layer_attrs(&mut bg, &parsed);
        bg.x = rx; bg.y = ry; bg.w = rw; bg.h = rh;
        if let Some(anc) = get_attr(&parsed.kv, "anchor") {
            bg.anchor = anc.to_lowercase();
        }
        // Always retain container layout metadata so `resolve_retained_layouts` & `apply_format` reflow DSL blocks live!
        bg.layout_kind = canonical_kind.to_string();
        bg.layout_cols = cols as u32;
        bg.layout_gap = gap as u32;
        bg.layout_pad = pad as u32;
        if bg.align_items.is_empty() {
            if let Some(al) = get_attr(&parsed.kv, "align") {
                let all = al.to_lowercase();
                if matches!(all.as_str(), "start" | "center" | "end" | "stretch" | "top" | "bottom") {
                    bg.align_items = all;
                }
            }
        }
        if canonical_kind == "hstack" && bg.align_items.is_empty() {
            bg.align_items = "center".into();
        }
        if bg.parent_id.is_none() {
            bg.parent_id = parent_id.map(|s| s.to_string());
        }
        if !bg.text.is_empty() {
            let lh = if bg.font_px > 0.5 {
                (bg.font_px * 0.72).round() as i32
            } else {
                bg.font_scale as i32 * 9
            };
            top_extra = (lh + 18).min(rh / 3);
        }
        spec.layers.push(bg);
    }

    let child_stmts = split_statements(inner_body);
    if child_stmts.is_empty() {
        if container_auto_w && !spec.layers[bg_layer_idx].text.is_empty() {
            let snug = compute_snug_layer_w(&spec.layers[bg_layer_idx]).min(bw);
            spec.layers[bg_layer_idx].w = snug;
            if !is_nested {
                if let Some(anc) = get_attr(&parsed.kv, "anchor") {
                    let off = get_attr(&parsed.kv, "off").and_then(parse_pair_i32).unwrap_or_else(|| default_anchor_offset(anc));
                    let (ax, ay, aw, ah) = resolve_anchor(anc, off, snug, rh, bx, by, bw, bh);
                    spec.layers[bg_layer_idx].x = ax; spec.layers[bg_layer_idx].y = ay;
                    spec.layers[bg_layer_idx].w = aw; spec.layers[bg_layer_idx].h = ah;
                }
            }
        }
        return;
    }

    let eff_pad_x = pad.min((rw - 12).max(0) / 2);
    let eff_pad_y = pad.min((rh - top_extra - 12).max(0) / 2);
    let mut ix = rx + eff_pad_x;
    let mut iy = ry + eff_pad_y + top_extra;
    let mut iw = (rw - eff_pad_x * 2).max(12);
    let mut ih = (rh - eff_pad_y * 2 - top_extra).max(12);

    struct ChildItem {
        is_container: bool,
        cmd: String,
        tokens: Vec<String>,
        body: String,
        req_w: Option<i32>,
        req_h: Option<i32>,
        flex: f32,
        anchor: Option<String>,
        off: Option<(i32, i32)>,
        aspect: Option<f32>,
    }
    let mut items = Vec::with_capacity(child_stmts.len());
    for st in child_stmts {
        if let Some(brace) = find_unquoted_brace(&st) {
            let head = st[..brace].trim();
            let body = st[brace + 1..].trim_end().trim_end_matches('}').trim().to_string();
            let toks = tokenize_line(head);
            if toks.is_empty() { continue; }
            let cmd = toks[0].to_lowercase();
            let pa = parse_attrs(if toks.len() > 2 { &toks[2..] } else { &[] });
            let sz_pair = get_attr(&pa.kv, "size").and_then(|s| parse_size_pair(s, iw, ih));
            let req_w = get_attr(&pa.kv, "w").and_then(|s| parse_dim_px(s, iw)).or_else(|| sz_pair.map(|p| p.0));
            let req_h = get_attr(&pa.kv, "h").and_then(|s| parse_dim_px(s, ih)).or_else(|| sz_pair.map(|p| p.1));
            let aspect = get_attr(&pa.kv, "aspect").or_else(|| get_attr(&pa.kv, "aspect_ratio")).and_then(parse_aspect_val);
            let anchor = get_attr(&pa.kv, "anchor").map(|s| s.to_string());
            let off = get_attr(&pa.kv, "off").and_then(parse_pair_i32);
            // Give nested grids generous default flex based on row count so cards don't get squeezed or overflow
            let default_flex = if cmd == "grid" {
                let gcols = get_attr(&pa.kv, "cols").and_then(|s| s.parse::<usize>().ok()).unwrap_or(2).max(1);
                let gkids = split_statements(&body).len().max(1);
                let grows = ((gkids + gcols - 1) / gcols).max(1);
                (grows as f32 * 1.6).max(2.0)
            } else {
                1.0f32
            };
            let flex = get_attr(&pa.kv, "flex").and_then(|s| s.parse().ok()).unwrap_or(default_flex).max(0.1);
            items.push(ChildItem { is_container: true, cmd, tokens: toks, body, req_w, req_h, flex, anchor, off, aspect });
        } else {
            let toks = tokenize_line(&st);
            if toks.is_empty() { continue; }
            let cmd = toks[0].to_lowercase();
            let pa = parse_attrs(if toks.len() > 2 { &toks[2..] } else { &[] });
            let sz_pair = get_attr(&pa.kv, "size").and_then(|s| parse_size_pair(s, iw, ih));
            let mut req_w = get_attr(&pa.kv, "w").and_then(|s| parse_dim_px(s, iw)).or_else(|| sz_pair.map(|p| p.0));
            let mut req_h = get_attr(&pa.kv, "h").and_then(|s| parse_dim_px(s, ih)).or_else(|| sz_pair.map(|p| p.1));
            let is_auto_w = get_attr(&pa.kv, "w").map(|s| s.eq_ignore_ascii_case("auto")).unwrap_or(false);
            let is_auto_h = get_attr(&pa.kv, "h").map(|s| s.eq_ignore_ascii_case("auto")).unwrap_or(false);
            if is_auto_w || is_auto_h {
                if let Some(wkind) = canonical_widget_kind(&cmd) {
                    let mut tmp = UiLayer::new("auto", wkind, 0, 0, req_w.unwrap_or(iw), req_h.unwrap_or(ih));
                    apply_layer_attrs(&mut tmp, &pa);
                    if is_auto_w {
                        req_w = Some(compute_snug_layer_w(&tmp));
                    }
                    if is_auto_h {
                        req_h = Some(compute_snug_layer_h(&tmp));
                    }
                }
            }
            let aspect = get_attr(&pa.kv, "aspect").or_else(|| get_attr(&pa.kv, "aspect_ratio")).and_then(parse_aspect_val);
            let anchor = get_attr(&pa.kv, "anchor").map(|s| s.to_string());
            let off = get_attr(&pa.kv, "off").and_then(parse_pair_i32);
            let flex = get_attr(&pa.kv, "flex").and_then(|s| s.parse().ok()).unwrap_or(1.0f32).max(0.1);
            items.push(ChildItem { is_container: false, cmd, tokens: toks, body: String::new(), req_w, req_h, flex, anchor, off, aspect });
        }
    }
    if items.is_empty() { return; }

    // Support `w=auto` / `h=auto` on `hstack`/`vstack`/`zstack` containers from children intrinsic widths!
    let is_fill_nested = is_nested
        && get_attr(&parsed.kv, "anchor")
            .map(|a| a.eq_ignore_ascii_case("fill"))
            .unwrap_or(false);
    if container_auto_w && !is_fill_nested && (canonical_kind == "hstack" || is_zstack) {
        let sum_children: i32 = if canonical_kind == "hstack" {
            let cw_sum: i32 = items.iter().map(|c| {
                if let Some(w) = c.req_w { w }
                else if let (Some(ar), Some(h)) = (c.aspect, c.req_h.or(Some(ih))) { (h as f32 * ar).round() as i32 }
                else { 48 }
            }).sum();
            cw_sum + gap * (items.len() as i32 - 1).max(0)
        } else {
            items.iter().filter_map(|c| c.req_w).max().unwrap_or(iw)
        };
        let target_w = (sum_children + pad * 2).clamp(32, bw);
        rw = target_w;
        if !is_nested {
            if let Some(anc) = get_attr(&parsed.kv, "anchor") {
                let off = get_attr(&parsed.kv, "off").and_then(parse_pair_i32).unwrap_or_else(|| default_anchor_offset(anc));
                let (ax, ay, aw, ah) = resolve_anchor(anc, off, rw, rh, bx, by, bw, bh);
                rx = ax; ry = ay; rw = aw; rh = ah;
            }
        }
        spec.layers[bg_layer_idx].x = rx;
        spec.layers[bg_layer_idx].y = ry;
        spec.layers[bg_layer_idx].w = rw;
        spec.layers[bg_layer_idx].h = rh;
        let px_e = pad.min((rw - 12).max(0) / 2);
        let py_e = pad.min((rh - top_extra - 12).max(0) / 2);
        ix = rx + px_e;
        iy = ry + py_e + top_extra;
        iw = (rw - px_e * 2).max(12);
        ih = (rh - py_e * 2 - top_extra).max(12);
    }
    if container_auto_h && !is_fill_nested && canonical_kind == "vstack" {
        let ch_sum: i32 = items.iter().map(|c| c.req_h.unwrap_or(36)).sum();
        let target_h = (ch_sum + gap * (items.len() as i32 - 1).max(0) + pad * 2 + top_extra).clamp(28, bh);
        rh = target_h;
        if !is_nested {
            if let Some(anc) = get_attr(&parsed.kv, "anchor") {
                let off = get_attr(&parsed.kv, "off").and_then(parse_pair_i32).unwrap_or_else(|| default_anchor_offset(anc));
                let (ax, ay, aw, ah) = resolve_anchor(anc, off, rw, rh, bx, by, bw, bh);
                rx = ax; ry = ay; rw = aw; rh = ah;
            }
        }
        spec.layers[bg_layer_idx].x = rx;
        spec.layers[bg_layer_idx].y = ry;
        spec.layers[bg_layer_idx].w = rw;
        spec.layers[bg_layer_idx].h = rh;
        let px_e = pad.min((rw - 12).max(0) / 2);
        let py_e = pad.min((rh - top_extra - 12).max(0) / 2);
        ix = rx + px_e;
        iy = ry + py_e + top_extra;
        iw = (rw - px_e * 2).max(12);
        ih = (rh - py_e * 2 - top_extra).max(12);
    }

    let n = items.len() as i32;
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(items.len());
    match canonical_kind {
        "hstack" => {
            let total_gap = gap * (n - 1).max(0);
            let avail_w = (iw - total_gap).max(n * 16);
            // Derive fixed width from aspect_ratio when w is omitted on an aspect-locked child in hstack
            let eff_req_w: Vec<Option<i32>> = items.iter().map(|c| {
                if c.req_w.is_some() {
                    c.req_w
                } else if let Some(ar) = c.aspect {
                    let ch = c.req_h.unwrap_or(ih).min(ih).max(12);
                    Some((ch as f32 * ar).round().max(12.0) as i32)
                } else {
                    None
                }
            }).collect();
            let fixed_w: i32 = eff_req_w.iter().filter_map(|w| *w).sum();
            let flex_cnt = eff_req_w.iter().filter(|w| w.is_none()).count() as i32;
            let flex_reserve = flex_cnt * 24;
            let fixed_scale = if fixed_w > 0 && fixed_w + flex_reserve > avail_w {
                ((avail_w - flex_reserve).max(16) as f32) / (fixed_w as f32)
            } else {
                1.0
            };
            let scaled_fixed: i32 = eff_req_w.iter().filter_map(|w| *w).map(|w| ((w as f32 * fixed_scale).round() as i32).max(16)).sum();
            let flex_sum: f32 = items.iter().zip(eff_req_w.iter()).filter(|(_, rw)| rw.is_none()).map(|(c, _)| c.flex).sum::<f32>().max(0.1);
            let rem_w = (avail_w - scaled_fixed).max(16);
            let mut cx = ix;
            for (idx, c) in items.iter().enumerate() {
                let mut cw = match eff_req_w[idx] {
                    Some(rw_i) => ((rw_i as f32 * fixed_scale).round() as i32).max(16),
                    None => ((rem_w as f32) * (c.flex / flex_sum)).round().max(16.0) as i32,
                };
                if idx + 1 == items.len() && cx + cw > ix + iw {
                    cw = (ix + iw - cx).max(16);
                }
                let mut ch = c.req_h.unwrap_or(ih).min(ih).max(12);
                if let Some(ar) = c.aspect {
                    let fit_w = (ch as f32 * ar).round().max(12.0) as i32;
                    if fit_w <= cw {
                        cw = fit_w;
                    } else {
                        ch = (cw as f32 / ar).round().min(ih as f32).max(12.0) as i32;
                    }
                }
                let cy = iy + (ih - ch) / 2;
                rects.push((cx, cy, cw, ch));
                cx += cw + gap;
            }
        }
        "vstack" => {
            let total_gap = gap * (n - 1).max(0);
            let avail_h = (ih - total_gap).max(n * 16);
            let eff_req_h: Vec<Option<i32>> = items.iter().map(|c| {
                if c.req_h.is_some() {
                    c.req_h
                } else if let Some(ar) = c.aspect {
                    let cw = c.req_w.unwrap_or(iw).min(iw).max(12);
                    Some((cw as f32 / ar).round().min(ih as f32).max(12.0) as i32)
                } else {
                    None
                }
            }).collect();
            let fixed_h: i32 = eff_req_h.iter().filter_map(|h| *h).sum();
            let flex_cnt = eff_req_h.iter().filter(|h| h.is_none()).count() as i32;
            let flex_reserve = flex_cnt * 32;
            let fixed_scale = if fixed_h > 0 && fixed_h + flex_reserve > avail_h {
                ((avail_h - flex_reserve).max(16) as f32) / (fixed_h as f32)
            } else {
                1.0
            };
            let scaled_fixed: i32 = eff_req_h.iter().filter_map(|h| *h).map(|h| ((h as f32 * fixed_scale).round() as i32).max(14)).sum();
            let flex_sum: f32 = items.iter().zip(eff_req_h.iter()).filter(|(_, rh)| rh.is_none()).map(|(c, _)| c.flex).sum::<f32>().max(0.1);
            let rem_h = (avail_h - scaled_fixed).max(16);
            let mut cy = iy;
            for (idx, c) in items.iter().enumerate() {
                let mut ch = match eff_req_h[idx] {
                    Some(rh_i) => ((rh_i as f32 * fixed_scale).round() as i32).max(14),
                    None => ((rem_h as f32) * (c.flex / flex_sum)).round().max(14.0) as i32,
                };
                if idx + 1 == items.len() && cy + ch > iy + ih {
                    ch = (iy + ih - cy).max(14);
                }
                let mut cw = c.req_w.unwrap_or(iw).min(iw).max(16);
                if let Some(ar) = c.aspect {
                    let fit_h = (cw as f32 / ar).round().max(12.0) as i32;
                    if fit_h <= ch {
                        ch = fit_h;
                    } else {
                        cw = (ch as f32 * ar).round().min(iw as f32).max(12.0) as i32;
                    }
                }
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
        "zstack" => {
            for c in &items {
                let mut cw = c.req_w.unwrap_or(iw).max(12);
                let mut ch = c.req_h.unwrap_or(ih).max(12);
                if let Some(ar) = c.aspect {
                    if c.req_w.is_some() && c.req_h.is_none() {
                        ch = (cw as f32 / ar).round().max(12.0) as i32;
                    } else if c.req_h.is_some() && c.req_w.is_none() {
                        cw = (ch as f32 * ar).round().max(12.0) as i32;
                    } else {
                        let fit_h = (cw as f32 / ar).round().max(12.0) as i32;
                        if fit_h <= ch {
                            ch = fit_h;
                        } else {
                            cw = (ch as f32 * ar).round().max(12.0) as i32;
                        }
                    }
                }
                let anc = c.anchor.as_deref().unwrap_or("center");
                let off = c.off.unwrap_or((0, 0));
                let (ax, ay, aw, ah) = resolve_anchor(anc, off, cw, ch, ix, iy, iw, ih);
                rects.push((ax, ay, aw, ah));
            }
        }
        _ => {}
    }

    for (item, crect) in items.into_iter().zip(rects.into_iter()) {
        let item_flex_w = item.req_w.is_none() && item.aspect.is_none();
        let item_flex_h = item.req_h.is_none() && item.aspect.is_none();
        if item.is_container && is_container_cmd(&item.cmd) {
            let before_idx = spec.layers.len();
            layout_container(&item.cmd, &item.tokens, &item.body, crect, true, Some(&id), depth, spec, warnings);
            if let Some(l) = spec.layers.get_mut(before_idx) {
                if is_zstack {
                    l.child_anchor = item.anchor.clone().unwrap_or_else(|| "center".into());
                    l.child_off = item.off.map(|(ox, oy)| [ox, oy]);
                } else {
                    l.flex_w = item_flex_w;
                    l.flex_h = item_flex_h;
                }
            }
        } else if item.cmd == "use" {
            if let Some(cname) = item.tokens.get(1).map(|s| unquote(s)) {
                let wrap_id = format!("{}_{}", cname, spec.layers.len() + 1);
                let mut wrap = UiLayer::new(&wrap_id, "panel", crect.0, crect.1, crect.2, crect.3);
                wrap.opacity = 0.0;
                wrap.shadow = false;
                wrap.parent_id = Some(id.clone());
                if is_zstack {
                    wrap.child_anchor = item.anchor.clone().unwrap_or_else(|| "center".into());
                    wrap.child_off = item.off.map(|(ox, oy)| [ox, oy]);
                } else {
                    wrap.flex_w = item_flex_w;
                    wrap.flex_h = item_flex_h;
                }
                spec.layers.push(wrap);
                instantiate_component(
                    &cname,
                    if item.tokens.len() > 2 { &item.tokens[2..] } else { &[] },
                    Some(crect),
                    Some(&wrap_id),
                    depth,
                    spec,
                    warnings,
                );
            }
        } else if let Some(wkind) = canonical_widget_kind(&item.cmd) {
            let wid = item.tokens.get(1).map(|s| unquote(s)).unwrap_or_else(|| format!("{}_{}", wkind, spec.layers.len() + 1));
            let pa = parse_attrs(if item.tokens.len() > 2 { &item.tokens[2..] } else { &[] });
            let mut layer = UiLayer::new(&wid, wkind, crect.0, crect.1, crect.2, crect.3);
            if matches!(item.cmd.as_str(), "img_btn" | "image_button" | "imagebutton") {
                layer.clickable = true;
            }
            apply_layer_attrs(&mut layer, &pa);
            if is_zstack {
                layer.child_anchor = item.anchor.clone().unwrap_or_else(|| "center".into());
                layer.child_off = item.off.map(|(ox, oy)| [ox, oy]);
            } else {
                layer.flex_w = item_flex_w && !layer.auto_w;
                layer.flex_h = item_flex_h && !layer.auto_h;
            }
            // Always honor container-allocated slot unless explicit rect/pos was set
            if get_attr(&pa.kv, "rect").is_none() && get_attr(&pa.kv, "pos").is_none() {
                layer.x = crect.0;
                layer.y = crect.1;
                if layer.parent_id.is_none() {
                    layer.parent_id = Some(id.clone());
                }
            }
            if get_attr(&pa.kv, "rect").is_none() {
                if is_zstack {
                    layer.w = crect.2;
                    layer.h = crect.3;
                } else {
                    layer.w = if get_attr(&pa.kv, "w").is_some() || get_attr(&pa.kv, "size").is_some() {
                        if layer.auto_w { crect.2 } else { layer.w.min(crect.2).max(12) }
                    } else {
                        crect.2
                    };
                    layer.h = if get_attr(&pa.kv, "h").is_some() || get_attr(&pa.kv, "size").is_some() {
                        if layer.auto_h { crect.3 } else { layer.h.min(crect.3).max(12) }
                    } else {
                        crect.3
                    };
                }
            }
            spec.layers.push(layer);
        } else {
            warnings.push(format!("Unknown child command '{}'", item.cmd));
        }
    }
}

/// Executes UI Micro-DSL commands onto `spec` (supports `include`, `token`/`token?`, `comp`/`use`, `let`/`repeat`/`macro` + retained Flexbox/Grid reflow!).
pub fn exec_ui_dsl(spec: &mut UiGridSpec, dsl: &str) -> UiDslReport {
    exec_ui_dsl_with_base(spec, dsl, None)
}

/// Executes UI Micro-DSL commands resolving relative `include` paths against `base_dir`.
pub fn exec_ui_dsl_with_base(
    spec: &mut UiGridSpec,
    dsl: &str,
    base_dir: Option<&std::path::Path>,
) -> UiDslReport {
    let mut warnings = Vec::new();
    let expanded_src = if dsl.contains("include") {
        match crate::scene::include::resolve_includes(
            dsl.trim_start_matches('\u{feff}'),
            base_dir,
            false,
        ) {
            Ok(s) => s,
            Err(e) => {
                warnings.push(e);
                return UiDslReport {
                    commands: 0,
                    layers: spec.layers.len(),
                    cards: spec.cards.len(),
                    canvas: compute_ui_dimensions(spec),
                    warnings,
                };
            }
        }
    } else {
        dsl.to_string()
    };
    let executed = exec_ui_dsl_depth(spec, &expanded_src, 0, &mut warnings);
    if let Some(bd) = base_dir {
        for layer in &mut spec.layers {
            if let Some(ref p) = layer.image_path {
                let path = std::path::Path::new(p);
                if path.is_relative() {
                    let cand = bd.join(path);
                    if cand.exists() {
                        layer.image_path = Some(cand.to_string_lossy().into_owned());
                    }
                }
            }
            if let Some(ref p) = layer.font_path {
                let path = std::path::Path::new(p);
                if path.is_relative() {
                    let cand = bd.join(path);
                    if cand.exists() {
                        layer.font_path = Some(cand.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    super::layout::resolve_retained_layouts(spec);
    UiDslReport {
        commands: executed,
        layers: spec.layers.len(),
        cards: spec.cards.len(),
        canvas: compute_ui_dimensions(spec),
        warnings,
    }
}

fn exec_ui_dsl_depth(spec: &mut UiGridSpec, dsl: &str, depth: u8, warnings: &mut Vec<String>) -> usize {
    let raw = dsl.trim_start_matches('\u{feff}');
    let has_macros = raw.lines().any(|l| {
        let h = l.trim().split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        matches!(h.as_str(), "let" | "var" | "repeat" | "for" | "macro" | "def")
    });
    let stmts = if has_macros {
        let (exp, _) = crate::scene::expand_dsl_checked(raw);
        exp
    } else {
        split_statements(raw)
    };
    let mut executed = 0usize;

    for raw_stmt in stmts {
        executed += 1;
        // Preserve `$param` placeholders verbatim inside `comp Name ... { ... }` definitions!
        let first_word = raw_stmt
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if first_word == "comp" {
            if let Some(brace) = find_unquoted_brace(&raw_stmt) {
                let head = substitute_vars(raw_stmt[..brace].trim(), &spec.tokens);
                let body = raw_stmt[brace + 1..].trim_end().trim_end_matches('}').trim();
                let toks = tokenize_line(&head);
                if let Some(name) = toks.get(1).map(|s| unquote(s)) {
                    let pa = parse_attrs(if toks.len() > 2 { &toks[2..] } else { &[] });
                    spec.components.insert(
                        name,
                        UiComponentDef {
                            params: pa.kv,
                            body: body.to_string(),
                        },
                    );
                }
                continue;
            }
        }

        let stmt = substitute_vars(&raw_stmt, &spec.tokens);
        if let Some(brace) = find_unquoted_brace(&stmt) {
            let head = stmt[..brace].trim();
            let body = stmt[brace + 1..].trim_end().trim_end_matches('}').trim();
            let toks = tokenize_line(head);
            if toks.is_empty() { continue; }
            let cmd = toks[0].to_lowercase();
            if is_container_cmd(&cmd) {
                let (cw, ch) = compute_ui_dimensions(spec);
                layout_container(&cmd, &toks, body, (0, 0, cw as i32, ch as i32), false, None, depth, spec, warnings);
                continue;
            }
        }

        let toks = tokenize_line(&stmt);
        if toks.is_empty() { continue; }
        let cmd = toks[0].to_lowercase();
        let rest = &toks[1..];

        match cmd.as_str() {
            "token" | "token?" | "param" => {
                let is_default = cmd != "token";
                if rest.len() >= 2 {
                    let key = unquote(&rest[0])
                        .trim_start_matches('$')
                        .trim_matches(|c| c == '{' || c == '}')
                        .to_string();
                    let val_tokens = if rest.len() >= 3 && rest[1] == "=" { &rest[2..] } else { &rest[1..] };
                    let val = if val_tokens.len() == 1 {
                        unquote(&val_tokens[0])
                    } else {
                        val_tokens.iter().map(|t| unquote(t)).collect::<Vec<_>>().join(" ")
                    };
                    if !key.is_empty() && (!is_default || !spec.tokens.contains_key(&key)) {
                        spec.tokens.insert(key, val);
                    }
                } else {
                    warnings.push("token: expected `token $name value`".into());
                }
            }
            "display_order" | "displayorder" => {
                if let Some(ord) = rest.first().and_then(|s| s.parse::<i32>().ok()) {
                    spec.set_display_order(ord);
                } else {
                    warnings.push("display_order: expected integer (e.g. `display_order 10`)".into());
                }
            }
            "peer_gui" | "screen_order" => {
                if let Some(pname) = rest.first().map(|s| unquote(s)) {
                    let pa = parse_attrs(if rest.len() > 1 { &rest[1..] } else { &[] });
                    let ord = get_attr(&pa.kv, "order")
                        .or_else(|| get_attr(&pa.kv, "display_order"))
                        .or_else(|| rest.get(1).map(|s| s.as_str()))
                        .and_then(|s| s.parse::<i32>().ok())
                        .unwrap_or(0);
                    spec.add_peer_gui(&pname, ord);
                }
            }
            "use" => {
                if let Some(cname) = rest.first().map(|s| unquote(s)) {
                    instantiate_component(&cname, &rest[1..], None, None, depth, spec, warnings);
                } else {
                    warnings.push("use: expected component name".into());
                }
            }
            "ui" | "canvas" => {
                let pa = parse_attrs(rest);
                let mut explicit_dim = false;
                if let Some(ref dim) = pa.text {
                    if let Some((w, h)) = parse_pair_i32(dim) {
                        spec.canvas_w = Some((w as u32).clamp(256, 3840));
                        spec.canvas_h = Some((h as u32).clamp(256, 2160));
                        explicit_dim = true;
                    }
                } else if rest.len() >= 2 {
                    if let (Ok(w), Ok(h)) = (rest[0].parse::<u32>(), rest[1].parse::<u32>()) {
                        spec.canvas_w = Some(w.clamp(256, 3840));
                        spec.canvas_h = Some(h.clamp(256, 2160));
                        explicit_dim = true;
                    }
                }
                if let Some(fmt) = get_attr(&pa.kv, "format") {
                    if let Some(fp) = get_ui_format(fmt) {
                        if !explicit_dim {
                            spec.canvas_w = Some(fp.width);
                            spec.canvas_h = Some(fp.height);
                        }
                        spec.padding = fp.safe_pad;
                        spec.format = Some(fp.id);
                    }
                }
                if let Some(th) = get_attr(&pa.kv, "theme") {
                    if let Some(t) = UiTheme::by_name(th) { spec.theme = t; }
                }
                if let Some(fnt) = get_attr(&pa.kv, "font") {
                    if !fnt.trim().is_empty() {
                        spec.tokens.insert("__font".into(), fnt.trim().to_string());
                    }
                }
                if let Some(title) = get_attr(&pa.kv, "title") {
                    spec.title = title.into();
                }
                if let Some(lm) = get_attr(&pa.kv, "layout").or_else(|| get_attr(&pa.kv, "mode")) {
                    let mut mode_s = lm.to_lowercase();
                    if let Some(fc) = get_attr(&pa.kv, "face") {
                        mode_s = format!("{}:{}", mode_s, fc.trim());
                    } else if get_attr(&pa.kv, "compact").map(|s| s == "true" || s == "1").unwrap_or(false) {
                        mode_s = format!("{}:compact", mode_s);
                    }
                    spec.layout_mode = mode_s;
                } else if let Some(fc) = get_attr(&pa.kv, "face") {
                    spec.layout_mode = format!("surface_gui:{}", fc.trim());
                }
                if let Some(cols) = get_attr(&pa.kv, "cols").and_then(|s| s.parse().ok()) {
                    spec.cols = cols;
                }
                if let Some(cell) = get_attr(&pa.kv, "cell").and_then(|s| s.parse().ok()) {
                    spec.cell_w = cell; spec.cell_h = cell;
                }
                if let Some(d_ord) = get_attr(&pa.kv, "display_order").or_else(|| get_attr(&pa.kv, "order")).and_then(|s| s.parse::<i32>().ok()) {
                    spec.set_display_order(d_ord);
                }
                if let Some(pbg) = get_attr(&pa.kv, "preview_bg") {
                    spec.set_preview_bg(Some(pbg));
                }
                if let Some(pblur) = get_attr(&pa.kv, "preview_blur").and_then(|s| s.parse::<u32>().ok()) {
                    spec.set_preview_blur(pblur);
                }
                if get_attr(&pa.kv, "clear").is_some() {
                    spec.layers.clear(); spec.cards.clear();
                }
            }
            "preview_bg" => {
                let pa = parse_attrs(rest);
                if let Some(ref p) = pa.text {
                    spec.set_preview_bg(Some(p));
                } else if let Some(p) = get_attr(&pa.kv, "path").or_else(|| get_attr(&pa.kv, "img")) {
                    spec.set_preview_bg(Some(p));
                }
                if let Some(b) = get_attr(&pa.kv, "blur").or_else(|| get_attr(&pa.kv, "preview_blur")).and_then(|s| s.parse::<u32>().ok()) {
                    spec.set_preview_blur(b);
                }
            }
            "layout" | "mode" => {
                if let Some(lm) = rest.first().map(|s| unquote(s).to_lowercase()) {
                    spec.layout_mode = lm;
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
            "font" => {
                if let Some(name) = rest.first().map(|s| unquote(s)) {
                    if !name.trim().is_empty() {
                        spec.tokens.insert("__font".into(), name.trim().to_string());
                    }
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
            "component" => {
                let comp_name = rest.first().map(|s| unquote(s)).unwrap_or_else(|| format!("Comp_{}", spec.layers.len() + 1));
                let pa = parse_attrs(if rest.len() > 1 { &rest[1..] } else { &[] });
                let mut layer = UiLayer::new(&comp_name, "panel", 0, 0, 240, 280);
                layer.visible = false; // template-only: emitted as Builder.Create<Name>(parent, opts)
                layer.component_name = Some(comp_name);
                apply_layer_attrs(&mut layer, &pa);
                spec.layers.push(layer);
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
                    let (def_x, def_y, def_w, def_h) = if wkind == "path" {
                        (0, 0, cw as i32, ch as i32)
                    } else {
                        (32, 32, 220, 64)
                    };
                    let mut layer = UiLayer::new(&wid, wkind, def_x, def_y, def_w, def_h);
                    if matches!(other, "img_btn" | "image_button" | "imagebutton") {
                        layer.clickable = true;
                    }
                    apply_layer_attrs(&mut layer, &pa);
                    if layer.auto_w {
                        layer.w = compute_snug_layer_w(&layer);
                    }
                    if layer.auto_h {
                        layer.h = compute_snug_layer_h(&layer);
                    }
                    if wkind == "icon2d" {
                        let iname = if layer.icon.is_empty() { layer.text.as_str() } else { layer.icon.as_str() };
                        if !iname.is_empty() && !super::icons2d::is_known_icon2d(iname) {
                            warnings.push(format!("icon2d '{}': unknown icon '{}' (see `ui-spec` for icon2d names)", wid, iname));
                        }
                    }
                    if let Some(anc) = get_attr(&pa.kv, "anchor") {
                        let has_explicit_pos = get_attr(&pa.kv, "rect").is_some()
                            || get_attr(&pa.kv, "x").is_some()
                            || get_attr(&pa.kv, "y").is_some();
                        if !has_explicit_pos {
                            let off = get_attr(&pa.kv, "off").and_then(parse_pair_i32).unwrap_or_else(|| default_anchor_offset(anc));
                            let (ax, ay, aw, ah) = resolve_anchor(anc, off, layer.w, layer.h, 0, 0, cw as i32, ch as i32);
                            layer.x = ax; layer.y = ay; layer.w = aw; layer.h = ah;
                        }
                        layer.anchor = anc.to_lowercase();
                    }
                    // Support dot-scoped repeated names (`Slot_1.Icon`, `Slot_2.Icon`) without colliding across scopes
                    if layer.parent_id.is_none() && layer.roblox_path.is_none() {
                        if let Some((scope, _)) = wid.rsplit_once('.') {
                            if spec.layers.iter().any(|l| l.id == scope) {
                                layer.parent_id = Some(scope.to_string());
                            }
                        }
                    }
                    if let Some(existing) = spec.layers.iter_mut().find(|l| {
                        l.id == layer.id && l.parent_id == layer.parent_id && l.roblox_path == layer.roblox_path
                    }) {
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

    executed
}

pub fn build_ui_from_dsl(dsl: &str) -> (UiGridSpec, UiDslReport) {
    let mut spec = default_spec();
    let rep = exec_ui_dsl(&mut spec, dsl);
    (spec, rep)
}
