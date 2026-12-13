// MeshForge -> Roblox Scale-Only Front-Page UI Compiler
// 100% Scale-only (Offset = 0), AnchorPoint = (0.5, 0.5), UIStroke ScaledSize (0.035..0.055),
// Dual Root Mode (mode=hud vs mode=modal), Cozy/Cartoon Double-Layer Finish (DropShadow + InnerBevel),
// External PNG/AssetId support, In-Place Patch/Restyle Mode & Polaris --!strict Module output.

use serde::Serialize;
use std::collections::HashMap;

use crate::textures::hex_to_rgb_f32;
use super::engine_export::grid_start_y;
use super::font::rich_to_roblox_richtext;
use super::roblox_runtime::build_ui_animator_luau;
use super::types::{UiGridSpec, UiLayer};

pub use super::roblox_runtime::build_roblox_studio_plugin_luau;

#[derive(Clone, Debug, Default)]
pub struct RobloxUiExportOptions {
    pub layout_mode: Option<String>, // "hud" | "modal" | "prompt" | "surface_gui" | None
    pub patch_mode: bool,            // true -> restyle existing ScreenGui in-place without destroying paths
    pub patch_target: Option<String>,// override ScreenGui name
    pub polaris_module: bool,        // true -> emit --!strict ModuleScript ready for `polaris push`
    pub surface_face: Option<String>,// SurfaceGui NormalId: Front|Back|Left|Right|Top|Bottom
    pub compact: bool,               // true -> compact single-row ProximityPrompt
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RobloxTransformStats {
    pub total_nodes: usize,
    pub nested_nodes: usize,
    pub max_depth: usize,
    pub scroll_frames: usize,
    pub animated_nodes: usize,
    pub interactive_controls: usize,
}

#[derive(Clone, Debug)]
pub(super) struct TreeNode {
    pub layer_idx: usize,
    pub children: Vec<usize>,
    pub depth: usize,
    pub is_scroll: bool,
}

pub(super) fn luau_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '⏣' | '¤' => out.push_str("R$"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(super) fn luau_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("Color3.fromRGB({}, {}, {})", (r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}

pub(super) fn safe_ident(s: &str, idx: usize) -> String {
    let clean: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if clean.is_empty() {
        format!("Layer_{}", idx + 1)
    } else if clean.as_bytes()[0].is_ascii_digit() {
        format!("_{}", clean)
    } else {
        clean
    }
}

fn clean_comment(s: &str) -> String {
    s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

pub(super) fn is_modal_spec(spec: &UiGridSpec, mode_override: Option<&str>) -> bool {
    let m = mode_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&spec.layout_mode)
        .to_lowercase();
    if m == "hud" || m == "hud_fullscreen" || m == "fullscreen" {
        return false;
    }
    if m == "modal" || m == "modal_centered" || m == "window" {
        return true;
    }
    let t = spec.title.to_lowercase();
    !(t.contains("hud") && !t.contains("shop") && !t.contains("store") && !t.contains("armory"))
}

pub(super) fn layer_corner_scale(l: &UiLayer) -> f32 {
    if matches!(l.kind.as_str(), "toggle" | "slider" | "minimap" | "skill_node" | "radial") {
        return 0.5;
    }
    if l.radius_px >= 99 {
        return 0.5;
    }
    let min_dim = l.w.min(l.h).max(16) as f32;
    let rad = if l.radius_px > 0 { l.radius_px as f32 } else { min_dim * 0.14 };
    (rad / min_dim).clamp(0.04, 0.50)
}

pub(super) fn layer_stroke_scale(l: &UiLayer) -> f32 {
    if l.stroke_none {
        return 0.0;
    }
    match l.stroke_px {
        0 => 0.042,
        1 => 0.035,
        2 => 0.040,
        3 => 0.045,
        4 => 0.050,
        _ => 0.055,
    }
}

fn layer_grad_rot_deg(grad_angle: f32) -> i32 {
    if grad_angle < -0.5 {
        90
    } else {
        (90.0 - grad_angle).rem_euclid(360.0).round() as i32
    }
}

fn contains_ratio(outer: &UiLayer, inner: &UiLayer) -> f32 {
    if inner.w <= 0 || inner.h <= 0 || outer.w <= 0 || outer.h <= 0 { return 0.0; }
    let iw = ((outer.x + outer.w).min(inner.x + inner.w) - outer.x.max(inner.x)).max(0) as f32;
    let ih = ((outer.y + outer.h).min(inner.y + inner.h) - outer.y.max(inner.y)).max(0) as f32;
    (iw * ih) / (inner.w as f32 * inner.h as f32).max(1.0)
}

pub(super) fn build_spatial_tree(layers: &[UiLayer]) -> (Vec<TreeNode>, Vec<usize>, RobloxTransformStats) {
    let mut nodes: Vec<TreeNode> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut stats = RobloxTransformStats::default();

    for (li, l) in layers.iter().enumerate() {
        if !l.visible || l.w <= 0 || l.h <= 0 { continue; }
        let area = (l.w as i64) * (l.h as i64);
        let mut best_parent: Option<(usize, i64)> = None;

        if l.roblox_path.is_none() {
            // Priority 1: honor explicit `parent_id` before falling back to 88% spatial overlap
            if let Some(ref pid) = l.parent_id {
                if let Some((ni, _)) = nodes
                    .iter()
                    .enumerate()
                    .find(|(_, cand)| layers[cand.layer_idx].id == *pid)
                {
                    best_parent = Some((ni, 0));
                }
            }
            if best_parent.is_none() {
                for (ni, cand) in nodes.iter().enumerate() {
                    let cl = &layers[cand.layer_idx];
                    if cl.kind != "panel" && cl.kind != "badge" { continue; }
                    let cl_id = cl.id.to_lowercase();
                    if cl_id.contains("search")
                        || cl_id.starts_with("back_")
                        || cl_id.starts_with("bg_")
                        || cl_id.ends_with("_glow")
                        || matches!(cl.role.as_str(), "backdrop" | "fx" | "glow")
                        || cl.grad_angle <= -1.5
                        || (cl.opacity < 0.60 && cl.layout_kind.is_empty() && cl.text.is_empty())
                    {
                        continue;
                    }
                    let carea = (cl.w as i64) * (cl.h as i64);
                    if carea <= area { continue; }
                    if contains_ratio(cl, l) >= 0.88 && best_parent.map(|(_, ba)| carea < ba).unwrap_or(true) {
                        best_parent = Some((ni, carea));
                    }
                }
            }
        }

        let ni = nodes.len();
        let (parent_idx, depth) = match best_parent {
            Some((pi, _)) => (Some(pi), nodes[pi].depth + 1),
            None => (None, 1),
        };
        nodes.push(TreeNode { layer_idx: li, children: Vec::new(), depth, is_scroll: false });
        if let Some(pi) = parent_idx {
            nodes[pi].children.push(ni);
            stats.nested_nodes += 1;
        } else {
            roots.push(ni);
        }
        stats.total_nodes += 1;
        stats.max_depth = stats.max_depth.max(depth);
        if !l.anim.is_empty() || l.pattern == "rainbow" { stats.animated_nodes += 1; }
        if l.kind == "button" || l.id.to_lowercase().contains("search") { stats.interactive_controls += 1; }
    }

    for ni in 0..nodes.len() {
        let l = &layers[nodes[ni].layer_idx];
        let idl = l.id.to_lowercase();
        let slot_children = nodes[ni].children.iter().filter(|&&ci| {
            let cid = layers[nodes[ci].layer_idx].id.to_lowercase();
            cid.starts_with("slot_") || cid.starts_with("card_")
        }).count();
        if !l.scroll.is_empty() || ((idl.contains("grid_tray") || idl.contains("scroll")) && slot_children >= 6) {
            nodes[ni].is_scroll = true;
            stats.scroll_frames += 1;
        }
    }
    (nodes, roots, stats)
}

pub fn analyze_roblox_transform(spec: &UiGridSpec) -> RobloxTransformStats {
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let spec = &resolved;
    let (_, _, mut stats) = build_spatial_tree(&spec.layers);
    if !spec.cards.is_empty() {
        stats.total_nodes += spec.cards.len() + 1;
        stats.nested_nodes += spec.cards.len();
        stats.scroll_frames += 1;
        stats.max_depth = stats.max_depth.max(2);
    }
    if spec.header.is_some() { stats.total_nodes += 2; }
    if let Some(ref tb) = spec.tab_bar {
        stats.total_nodes += tb.tabs.len() + 1;
        stats.interactive_controls += tb.tabs.len();
    }
    if spec.footer.is_some() { stats.total_nodes += 3; }
    stats
}

fn normalize_rpath(rp: &str) -> String {
    rp.trim().replace('/', ".")
}

pub(super) fn build_rpath_rect_map(layers: &[UiLayer]) -> HashMap<String, (f32, f32, f32, f32)> {
    let mut map = HashMap::new();
    for l in layers {
        if !l.visible || l.w <= 0 || l.h <= 0 { continue; }
        if let Some(ref rp) = l.roblox_path {
            let norm = normalize_rpath(rp);
            if !norm.is_empty() {
                map.insert(norm, (l.x as f32, l.y as f32, l.w as f32, l.h as f32));
            }
        }
    }
    map
}

pub(super) fn resolve_rpath_parent_rect(
    rpath: Option<&str>,
    rpath_rects: &HashMap<String, (f32, f32, f32, f32)>,
    fallback: (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    let Some(rp) = rpath else { return fallback; };
    let norm = normalize_rpath(rp);
    let mut cur = norm.as_str();
    while let Some((parent, _)) = cur.rsplit_once('.') {
        if let Some(&rect) = rpath_rects.get(parent) {
            if rect.2 > 0.0 && rect.3 > 0.0 {
                return rect;
            }
        }
        cur = parent;
    }
    fallback
}

/// Merge uploaded/manual asset map with all `asset="rbxassetid://..."` (or `img`/`icon`/`text` rbxassetid/decal) declared in the UI spec.
pub fn collect_spec_asset_map(spec: &UiGridSpec, extra: &HashMap<String, String>) -> HashMap<String, String> {
    let mut merged = extra.clone();
    let is_rbx_url = |s: &str| s.starts_with("rbxassetid://") || s.starts_with("decal:");
    for (idx, l) in spec.layers.iter().enumerate() {
        let cand = l.asset_id.as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| l.image_path.as_deref().filter(|s| is_rbx_url(s.trim())))
            .or_else(|| if is_rbx_url(l.icon.trim()) { Some(l.icon.as_str()) } else { None })
            .or_else(|| if is_rbx_url(l.text.trim()) { Some(l.text.as_str()) } else { None });
        if let Some(raw) = cand {
            let t = raw.trim();
            if !t.is_empty() {
                let norm = if t.chars().all(|c| c.is_ascii_digit()) {
                    format!("rbxassetid://{}", t)
                } else {
                    t.to_string()
                };
                let key = if !l.id.is_empty() {
                    l.id.clone()
                } else {
                    l.roblox_path.as_deref()
                        .and_then(|p| p.rsplit(['.', '/']).next())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("Asset_{}", idx + 1))
                };
                merged.entry(key).or_insert(norm);
            }
        }
    }
    merged
}

fn resolve_layer_image<'a>(l: &'a UiLayer, asset_map: &'a HashMap<String, String>) -> &'a str {
    if let Some(ref aid) = l.asset_id {
        if !aid.is_empty() { return aid.as_str(); }
    }
    if let Some(u) = asset_map.get(&l.id) { return u.as_str(); }
    if let Some(ref img_p) = l.image_path {
        if let Some(u) = asset_map.get(img_p) { return u.as_str(); }
    }
    if let Some(ref pr) = l.preset {
        if let Some(u) = asset_map.get(pr) { return u.as_str(); }
    }
    ""
}

fn emit_luau_node(
    out: &mut String,
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    ni: usize,
    parent_var: &str,
    parent_rect: (f32, f32, f32, f32),
    rpath_rects: &HashMap<String, (f32, f32, f32, f32)>,
    asset_map: &HashMap<String, String>,
    indent: &str,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    let lname = safe_ident(&l.id, node.layer_idx);
    let var = format!("n_{}", ni);
    let (px, py, pw, ph) = resolve_rpath_parent_rect(l.roblox_path.as_deref(), rpath_rects, parent_rect);
    let ws = l.w as f32 / pw.max(1.0);
    let hs = l.h as f32 / ph.max(1.0);
    let cx = (l.x as f32 - px) / pw.max(1.0) + ws * 0.5;
    let cy = (l.y as f32 - py) / ph.max(1.0) + hs * 0.5;
    let z = (node.layer_idx + 1) * 2;
    let st_s = layer_stroke_scale(l);
    let rad_s = layer_corner_scale(l);
    let is_rb = l.pattern == "rainbow";
    let stroke_hex = if l.border.is_empty() { spec.theme.harmonic_stroke_hex() } else { &l.border };
    let shadow_c3 = luau_c3(spec.theme.cartoon_shadow_hex(), "#3a1c0e");
    let img_url = resolve_layer_image(l, asset_map);
    let p_expr = if let Some(ref rp) = l.roblox_path {
        format!("resolveParent(gui, {}, {})", parent_var, luau_str(rp))
    } else {
        parent_var.to_string()
    };
    let node_name = l.roblox_path.as_deref()
        .and_then(|p| p.rsplit(['.', '/']).next())
        .filter(|s| !s.is_empty())
        .unwrap_or(&lname);

    let font_px_arg = if l.font_px > 0.5 {
        format!("{}", l.font_px.round().clamp(6.0, 240.0) as i32)
    } else {
        "nil".to_string()
    };
    let (rich_txt, _) = rich_to_roblox_richtext(&l.text);
    let grot = layer_grad_rot_deg(l.grad_angle);
    let rot_stmt = if l.rot_deg.abs() > 0.1 {
        format!("{ind}{var}.Rotation = {deg:.1}\n", ind = format!("{}  ", indent), var = var, deg = l.rot_deg)
    } else {
        String::new()
    };

    out.push_str(&format!("{}do\n", indent));
    let sub_ind = format!("{}  ", indent);

    match l.kind.as_str() {
        "panel" if l.id.to_lowercase().contains("search") => {
            let max_sz = if l.font_px > 0.5 { l.font_px.round().clamp(10.0, 64.0) as i32 } else { 32 };
            let txt_sz_code = format!("{var}.TextScaled = true; addTextLimit({var}, 8, {max_sz})");
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextBox\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.PlaceholderText = {txt}; {var}.Text = \"\"\n\
                 {ind}{var}.FontFace = THEME_FONT; {var}.TextColor3 = {fg}; {var}.PlaceholderColor3 = Color3.fromRGB(165, 175, 190)\n\
                 {ind}{txt_sz}; {var}.TextXAlignment = Enum.TextXAlignment.Left; {var}.ClearTextOnFocus = false\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addPad({var}, 0.04, 0.10)\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, txt_sz = txt_sz_code,
                bg = luau_c3(&l.bg_top, "#1e1612"), txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#fff8eb"),
                rad = rad_s, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s,
            ));
        }
        "panel" => {
            let cls = if node.is_scroll { "ScrollingFrame" } else { "Frame" };
            let active_val = l.active.unwrap_or(node.is_scroll);
            let invisible = l.opacity <= 0.001;
            let seamless = invisible || (l.id == "store_header" && l.stroke_px == 0);
            if !seamless && l.shadow && !node.is_scroll && !l.stroke_none {
                out.push_str(&format!(
                    "{ind}addDropShadow({nm} .. \"_Shadow\", {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {zs}, {rad:.4}, {shc})\n",
                    ind = sub_ind, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, zs = z.saturating_sub(1), rad = rad_s, shc = shadow_c3,
                ));
            }
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"{cls}\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {act})\n{rot_stmt}",
                ind = sub_ind, var = var, cls = cls, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, act = if active_val { "true" } else { "false" },
            ));
            if seamless {
                out.push_str(&format!("{ind}{var}.BackgroundTransparency = 1\n", ind = sub_ind, var = var));
            } else {
                let bevel_stmt = if l.stroke_none || l.opacity < 0.70 {
                    String::new()
                } else {
                    format!("{ind}addInnerBevel({var}, {rad:.4})\n", ind = sub_ind, var = var, rad = rad_s)
                };
                out.push_str(&format!(
                    "{ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255); {var}.BackgroundTransparency = {tr:.2}\n\
                     {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, {rb}, {grot})\n{bevel_stmt}",
                    ind = sub_ind, var = var, tr = (1.0 - l.opacity.clamp(0.0, 1.0)), rad = rad_s,
                    brd = luau_c3(stroke_hex, "#2c150b"), st = st_s,
                    top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                    rb = if is_rb { "true" } else { "false" }, grot = grot,
                ));
            }
            if node.is_scroll {
                let auto_sz = match l.scroll.as_str() {
                    "x" => "Enum.AutomaticSize.X",
                    "xy" => "Enum.AutomaticSize.XY",
                    _ => "Enum.AutomaticSize.Y",
                };
                out.push_str(&format!(
                    "{ind}{var}.CanvasSize = UDim2.fromScale(0, 0); {var}.AutomaticCanvasSize = {asz}\n\
                     {ind}{var}.ScrollBarThickness = 6; {var}.ScrollBarImageColor3 = {brd}; {var}.ClipsDescendants = true\n",
                    ind = sub_ind, var = var, asz = auto_sz, brd = luau_c3(stroke_hex, "#2c150b"),
                ));
            } else if l.clip_children && !l.id.starts_with("card_") {
                out.push_str(&format!("{ind}{var}.ClipsDescendants = true\n", ind = sub_ind, var = var));
            }
            if !l.layout_kind.is_empty() {
                let lw_f = l.w.max(1) as f32;
                let lh_f = l.h.max(1) as f32;
                if l.layout_pad > 0 {
                    let px_s = (l.layout_pad as f32 / lw_f).clamp(0.0, 0.20);
                    let py_s = (l.layout_pad as f32 / lh_f).clamp(0.0, 0.20);
                    out.push_str(&format!("{ind}addPad({var}, {px_s:.4}, {py_s:.4})\n", ind = sub_ind, var = var));
                }
                let lk = l.layout_kind.to_lowercase();
                match lk.as_str() {
                    "hstack" | "flex_row" | "row" | "vstack" | "flex_col" | "col" | "column" => {
                        let horiz = matches!(lk.as_str(), "hstack" | "flex_row" | "row");
                        let dir = if horiz { "Enum.FillDirection.Horizontal" } else { "Enum.FillDirection.Vertical" };
                        let pad_s = (l.layout_gap as f32 / if horiz { lw_f } else { lh_f }).clamp(0.0, 0.15);
                        let j = l.justify.to_lowercase();
                        let ai = l.align_items.to_lowercase();
                        let (h_align, v_align, flex_code) = if horiz {
                            let ha = match j.as_str() {
                                "center" => "Enum.HorizontalAlignment.Center",
                                "end" | "right" => "Enum.HorizontalAlignment.Right",
                                _ => "Enum.HorizontalAlignment.Left",
                            };
                            let va = match ai.as_str() {
                                "start" | "top" => "Enum.VerticalAlignment.Top",
                                "end" | "bottom" => "Enum.VerticalAlignment.Bottom",
                                _ => "Enum.VerticalAlignment.Center",
                            };
                            let mut fx = String::new();
                            match j.as_str() {
                                "between" | "space_between" => fx.push_str(&format!("{ind}pcall(function() {var}_ll.HorizontalFlex = Enum.UIFlexAlignment.SpaceBetween end)\n", ind = sub_ind, var = var)),
                                "stretch" | "fill" => fx.push_str(&format!("{ind}pcall(function() {var}_ll.HorizontalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var)),
                                _ => {}
                            }
                            if ai == "stretch" || ai == "fill" {
                                fx.push_str(&format!("{ind}pcall(function() {var}_ll.VerticalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var));
                            }
                            (ha, va, fx)
                        } else {
                            let va = match j.as_str() {
                                "center" => "Enum.VerticalAlignment.Center",
                                "end" | "bottom" => "Enum.VerticalAlignment.Bottom",
                                _ => "Enum.VerticalAlignment.Top",
                            };
                            let ha = match ai.as_str() {
                                "center" => "Enum.HorizontalAlignment.Center",
                                "end" | "right" => "Enum.HorizontalAlignment.Right",
                                _ => "Enum.HorizontalAlignment.Left",
                            };
                            let mut fx = String::new();
                            match j.as_str() {
                                "between" | "space_between" => fx.push_str(&format!("{ind}pcall(function() {var}_ll.VerticalFlex = Enum.UIFlexAlignment.SpaceBetween end)\n", ind = sub_ind, var = var)),
                                "stretch" | "fill" => fx.push_str(&format!("{ind}pcall(function() {var}_ll.VerticalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var)),
                                _ => {}
                            }
                            if ai == "stretch" || ai == "fill" {
                                fx.push_str(&format!("{ind}pcall(function() {var}_ll.HorizontalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var));
                            }
                            (ha, va, fx)
                        };
                        out.push_str(&format!(
                            "{ind}local {var}_ll = {var}:FindFirstChildOfClass(\"UIListLayout\") or Instance.new(\"UIListLayout\", {var})\n\
                             {ind}{var}_ll.FillDirection = {dir}; {var}_ll.SortOrder = Enum.SortOrder.LayoutOrder; {var}_ll.Padding = UDim.new({pad_s:.4}, 0)\n\
                             {ind}{var}_ll.HorizontalAlignment = {h_align}; {var}_ll.VerticalAlignment = {v_align}\n{flex_code}",
                            ind = sub_ind, var = var, dir = dir, pad_s = pad_s,
                        ));
                    }
                    "grid" => {
                        let cols = l.layout_cols.clamp(1, 12) as f32;
                        let gx = (l.layout_gap as f32 / lw_f).clamp(0.0, 0.08);
                        let gy = (l.layout_gap as f32 / lh_f).clamp(0.0, 0.08);
                        let cell_w = ((1.0 - gx * (cols - 1.0)) / cols).clamp(0.08, 0.98);
                        let rows = ((node.children.len().max(1) as f32) / cols).ceil().max(1.0);
                        let cell_h = if node.is_scroll {
                            (1.0 / rows.min(3.0) - gy).clamp(0.18, 0.48)
                        } else {
                            ((1.0 - gy * (rows - 1.0)) / rows).clamp(0.12, 0.98)
                        };
                        out.push_str(&format!(
                            "{ind}local {var}_gl = {var}:FindFirstChildOfClass(\"UIGridLayout\") or Instance.new(\"UIGridLayout\", {var})\n\
                             {ind}{var}_gl.SortOrder = Enum.SortOrder.LayoutOrder; {var}_gl.CellSize = UDim2.fromScale({cell_w:.4}, {cell_h:.4}); {var}_gl.CellPadding = UDim2.fromScale({gx:.4}, {gy:.4})\n",
                            ind = sub_ind, var = var, cell_w = cell_w, cell_h = cell_h, gx = gx, gy = gy,
                        ));
                    }
                    _ => {}
                }
            }
            if l.id.starts_with("card_") {
                out.push_str(&format!("{ind}{var}.ClipsDescendants = true\n", ind = sub_ind, var = var));
                if let Some(wm_url) = node.children.iter().find_map(|&ci| {
                    let cl = &spec.layers[nodes[ci].layer_idx];
                    if cl.kind == "icon3d" && cl.id.starts_with("icon_") {
                        let pn = cl.preset.as_deref().unwrap_or("");
                        asset_map.get(&cl.id).or_else(|| asset_map.get(pn)).map(|s| s.as_str())
                    } else { None }
                }) {
                    let wm_name = l.id.strip_prefix("card_").map(|s| format!("watermark_{}", s)).unwrap_or_else(|| format!("watermark_{}", lname));
                    out.push_str(&format!("{ind}addWatermark({var}, {wn}, {wu}, {wz})\n", ind = sub_ind, var = var, wn = luau_str(&wm_name), wu = luau_str(wm_url), wz = z + 1));
                }
            }
            if !img_url.is_empty() {
                out.push_str(&format!(
                    "{ind}attachArt({var}, {u}, {z2}, {sl})\n",
                    ind = sub_ind, var = var, u = luau_str(img_url), z2 = z + 1,
                    sl = l.slice_center.map(|s| format!("Rect.new({}, {}, {}, {})", s[0], s[1], s[2], s[3])).unwrap_or_else(|| "nil".into()),
                ));
            }
            if !l.anim.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
            }
            if !l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Label\", {var}, 0.50, 0.50, 0.90, 0.72, {z2}, {txt}, {fg}, {sc}, Enum.TextXAlignment.Left, {fpx})\n",
                    ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&rich_txt),
                    fg = luau_c3(&l.fg, &spec.theme.badge_fg), sc = luau_c3(stroke_hex, "#2c150b"),
                    fpx = font_px_arg,
                ));
            }
            for (c_ord, &ci) in node.children.iter().enumerate() {
                emit_luau_node(out, spec, nodes, ci, &var, (l.x as f32, l.y as f32, l.w as f32, l.h as f32), rpath_rects, asset_map, &sub_ind);
                if !l.layout_kind.is_empty() {
                    let cl = &spec.layers[nodes[ci].layer_idx];
                    let cname = cl.roblox_path.as_deref()
                        .and_then(|p| p.rsplit(['.', '/']).next())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| safe_ident(&cl.id, nodes[ci].layer_idx));
                    out.push_str(&format!(
                        "{ind}do local _ch = {var}:FindFirstChild({cn}); if _ch and _ch:IsA(\"GuiObject\") then _ch.LayoutOrder = {ord} end end\n",
                        ind = sub_ind, var = var, cn = luau_str(&cname), ord = c_ord + 1,
                    ));
                }
            }
        }
        "button" => {
            out.push_str(&format!(
                "{ind}local {var} = mkBtn({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {top}, {bot}, {brd}, {shc}, {rad:.4}, {st:.4}, {rb}, {an}, {img}, {fg}, {fpx}, {grot})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                txt = luau_str(&rich_txt), top = luau_c3(&l.bg_top, "#ffe033"), bot = luau_c3(&l.bg_bot, "#ef8608"),
                brd = luau_c3(stroke_hex, "#2c150b"), shc = shadow_c3,
                rad = rad_s, st = st_s, rb = if is_rb { "true" } else { "false" },
                an = luau_str(&l.anim), img = luau_str(img_url), fg = luau_c3(&l.fg, "#ffffff"), fpx = font_px_arg, grot = grot,
            ));
        }
        "bar" => {
            out.push_str(&format!(
                "{ind}local {var} = mkBar({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {pct:.3}, {acc}, {brd}, {rad:.4}, {st:.4}, {txt}, {fg}, {fpx})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, pct = l.value.clamp(0.0, 1.0),
                acc = luau_c3(&l.accent, "#22d3ee"), brd = luau_c3(stroke_hex, "#2c150b"),
                rad = rad_s, st = st_s, txt = luau_str(&rich_txt), fg = luau_c3(&l.fg, "#ffffff"), fpx = font_px_arg,
            ));
        }
        "text" | "badge" => {
            let is_badge = l.kind == "badge";
            let al = match l.align.to_lowercase().as_str() {
                "right" => "Right",
                "center" => "Center",
                _ if is_badge => "Center",
                _ => "Left",
            };
            out.push_str(&format!(
                "{ind}local {var} = mkTxt({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {fg}, {outc}, Enum.TextXAlignment.{al}, {ib}, {top}, {bot}, {rad:.4}, {st:.4}, {an}, {img}, {fpx}, {grot})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                txt = luau_str(&rich_txt), fg = luau_c3(&l.fg, "#ffffff"),
                outc = luau_c3(if l.accent.is_empty() { stroke_hex } else { &l.accent }, "#2c150b"),
                al = al, ib = if is_badge { "true" } else { "false" },
                top = luau_c3(&l.bg_top, "#ffb830"), bot = luau_c3(&l.bg_bot, "#d97706"),
                rad = rad_s, st = st_s, an = luau_str(&l.anim), img = luau_str(img_url), fpx = font_px_arg, grot = grot,
            ));
        }
        "icon3d" | "image" | "icon2d" | "path" => {
            let preset_name = l.preset.as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(if l.kind == "icon2d" && !l.icon.is_empty() { l.icon.as_str() } else { l.id.as_str() });
            let sl = l.slice_center.map(|s| format!("Rect.new({}, {}, {}, {})", s[0], s[1], s[2], s[3])).unwrap_or_else(|| "nil".into());
            out.push_str(&format!(
                "{ind}local {var} = mkImg({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {pr}, {img}, {sl}, {an})\n{ind}{var}:SetAttribute(\"MFKind\", {kd})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                pr = luau_str(preset_name), img = luau_str(img_url), sl = sl, an = luau_str(&l.anim), kd = luau_str(&l.kind),
            ));
        }
        "slot" => {
            let clip_stmt = if l.clip_children { format!("; {var}.ClipsDescendants = true") } else { String::new() };
            out.push_str(&format!(
                "{ind}addDropShadow({nm} .. \"_Shadow\", {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {zs}, {rad:.4}, {shc})\n\
                 {ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255); {var}:SetAttribute(\"MFKind\", \"slot\"){clip_stmt}\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, false); addInnerBevel({var}, {rad:.4})\n\
                 {ind}mkImg(\"Icon\", {var}, 0.5, 0.5, 0.78, 0.78, {z2}, {pr}, {img}, nil, \"\")\n",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, zs = z.saturating_sub(1), z2 = z + 1,
                rad = rad_s, st = st_s, shc = shadow_c3,
                brd = luau_c3(stroke_hex, "#2c150b"),
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                pr = luau_str(l.preset.as_deref().unwrap_or("")), img = luau_str(img_url),
            ));
            let badge_txt = if !l.sub_text.is_empty() { &l.sub_text } else { &l.text };
            if !badge_txt.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Qty\", {var}, 0.72, 0.82, 0.46, 0.28, {z3}, {txt}, {fg}, {sc}, Enum.TextXAlignment.Right, {fpx})\n",
                    ind = sub_ind, var = var, z3 = z + 2, txt = luau_str(badge_txt),
                    fg = luau_c3(&l.fg, "#ffffff"), sc = luau_c3(stroke_hex, "#2c150b"), fpx = font_px_arg,
                ));
            }
        }
        "input" => {
            let max_sz = if l.font_px > 0.5 { l.font_px.round().clamp(10.0, 64.0) as i32 } else { 32 };
            let txt_sz_code = format!("{var}.TextScaled = true; addTextLimit({var}, 8, {max_sz})");
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextBox\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.PlaceholderText = {txt}; {var}.Text = \"\"; {var}.FontFace = THEME_FONT\n\
                 {ind}{var}.TextColor3 = {fg}; {txt_sz}; {var}.TextXAlignment = Enum.TextXAlignment.Left; {var}.ClearTextOnFocus = false\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addPad({var}, 0.04, 0.10)\n",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, rad = rad_s, st = st_s, txt_sz = txt_sz_code,
                bg = luau_c3(&l.bg_top, "#1e1612"), txt = luau_str(&l.text),
                fg = luau_c3(&l.fg, "#ffffff"), brd = luau_c3(stroke_hex, "#2c150b"),
            ));
        }
        "toggle" => {
            let checked = l.value >= 0.5;
            if l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.BackgroundColor3 = {bg}; {var}:SetAttribute(\"MFKind\", \"toggle\"); {var}:SetAttribute(\"Checked\", {chk})\n\
                     {ind}addCorner({var}, 0.5); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", {var}, {kx}, 0.5, 0.42, 0.76, {z2}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5)\n",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, st = st_s,
                    bg = if checked { luau_c3(&l.accent, "#22c55e") } else { luau_c3(&l.bg_top, "#334155") },
                    chk = if checked { "true" } else { "false" },
                    brd = luau_c3(stroke_hex, "#2c150b"), kx = if checked { "0.73" } else { "0.27" },
                ));
            } else {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.BackgroundTransparency = 1; {var}:SetAttribute(\"MFKind\", \"toggle\"); {var}:SetAttribute(\"Checked\", {chk})\n\
                     {ind}mkLabel(\"Label\", {var}, 0.34, 0.5, 0.66, 0.84, {z2}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Left, {fpx})\n\
                     {ind}local trk = makeEl(\"Frame\", \"Track\", {var}, 0.84, 0.5, 0.30, 0.78, {z2}, false); trk.BackgroundColor3 = {bg}; addCorner(trk, 0.5); addStroke(trk, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", trk, {kx}, 0.5, 0.42, 0.76, {z3}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5)\n",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, st = st_s,
                    txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"), fpx = font_px_arg,
                    bg = if checked { luau_c3(&l.accent, "#22c55e") } else { luau_c3(&l.bg_top, "#334155") },
                    chk = if checked { "true" } else { "false" },
                    brd = luau_c3(stroke_hex, "#2c150b"), kx = if checked { "0.73" } else { "0.27" },
                ));
            }
        }
        "slider" => {
            let pct = l.value.clamp(0.0, 1.0);
            if l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundColor3 = {bg}; {var}:SetAttribute(\"MFKind\", \"slider\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                     {ind}addCorner({var}, 0.5); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local fl = makeEl(\"Frame\", \"Fill\", {var}, {hp:.3}, 0.5, {pct:.3}, 1, {z2}, false); fl.BackgroundColor3 = {acc}; addCorner(fl, 0.5)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", {var}, {pct:.3}, 0.5, 0.08, 1.4, {z3}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5)\n",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2,
                    bg = luau_c3(&l.bg_top, "#1e293b"), pct = pct, hp = pct * 0.5,
                    brd = luau_c3(stroke_hex, "#2c150b"), st = st_s, acc = luau_c3(&l.accent, "#38bdf8"),
                ));
            } else {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}:SetAttribute(\"MFKind\", \"slider\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                     {ind}mkLabel(\"Label\", {var}, 0.5, 0.34, 1.0, 0.42, {z2}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Left, {fpx})\n\
                     {ind}local trk = makeEl(\"Frame\", \"Track\", {var}, 0.5, 0.72, 1.0, 0.24, {z2}, true); trk.BackgroundColor3 = {bg}; addCorner(trk, 0.5); addStroke(trk, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local fl = makeEl(\"Frame\", \"Fill\", trk, {hp:.3}, 0.5, {pct:.3}, 1, {z3}, false); fl.BackgroundColor3 = {acc}; addCorner(fl, 0.5)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", trk, {pct:.3}, 0.5, 0.08, 1.5, {z4}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5)\n",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, z4 = z + 3,
                    txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"), fpx = font_px_arg,
                    bg = luau_c3(&l.bg_top, "#1e293b"), pct = pct, hp = pct * 0.5,
                    brd = luau_c3(stroke_hex, "#2c150b"), st = st_s, acc = luau_c3(&l.accent, "#38bdf8"),
                ));
            }
        }
        "radial" => {
            let pct = l.value.clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(18,28,44); {var}:SetAttribute(\"MFKind\", \"radial\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1; addCorner({var}, 0.5); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local rc = makeEl(\"Frame\", \"RightClip\", {var}, 0.75, 0.5, 0.5, 1, {z2}, false); rc.BackgroundTransparency = 1; rc.ClipsDescendants = true\n\
                 {ind}local rf = makeEl(\"Frame\", \"Fill\", rc, 0.0, 0.5, 2, 1, {z2}, false); rf.BackgroundColor3 = {acc}; addCorner(rf, 0.5)\n\
                 {ind}local lc = makeEl(\"Frame\", \"LeftClip\", {var}, 0.25, 0.5, 0.5, 1, {z2}, false); lc.BackgroundTransparency = 1; lc.ClipsDescendants = true\n\
                 {ind}local lf = makeEl(\"Frame\", \"Fill\", lc, 1.0, 0.5, 2, 1, {z2}, false); lf.BackgroundColor3 = {acc}; addCorner(lf, 0.5)\n\
                 {ind}local hole = makeEl(\"Frame\", \"CenterMask\", {var}, 0.5, 0.5, 0.68, 0.68, {z3}, false); hole.BackgroundColor3 = Color3.fromRGB(18,28,44); addCorner(hole, 0.5)\n\
                 {ind}mkLabel(\"Label\", hole, 0.5, 0.5, 0.84, 0.56, {z4}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Center, {fpx})\n",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, z4 = z + 3,
                pct = pct, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s, acc = luau_c3(&l.accent, "#22d3ee"),
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"), fpx = font_px_arg,
            ));
        }
        _ => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
            ));
            if l.clip_children {
                out.push_str(&format!("{ind}{var}.ClipsDescendants = true\n", ind = sub_ind, var = var));
            }
            if l.opacity <= 0.001 {
                out.push_str(&format!("{ind}{var}.BackgroundTransparency = 1\n", ind = sub_ind, var = var));
            } else {
                out.push_str(&format!(
                    "{ind}{var}.BackgroundColor3 = {bg}; {var}.BackgroundTransparency = {tr:.2}; addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n",
                    ind = sub_ind, var = var,
                    bg = luau_c3(&l.bg_top, &spec.theme.card_bg_top), tr = (1.0 - l.opacity.clamp(0.0, 1.0)),
                    rad = rad_s, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s,
                ));
            }
        }
    }
    out.push_str(&format!("{}end\n", indent));
}

/// Generate a clean `--!strict` `AssetIds.luau` module from uploaded/resolved asset map.
pub fn build_asset_ids_luau(asset_map: &HashMap<String, String>) -> String {
    let mut out = String::from("--!strict\n-- Auto-generated by MeshForge Asset Uploader (SHA-256 cached)\n\nlocal AssetIds: { [string]: string } = {\n");
    let mut keys: Vec<&String> = asset_map.keys().collect();
    keys.sort();
    for k in keys {
        if let Some(v) = asset_map.get(k) {
            out.push_str(&format!("\t{} = {},\n", safe_ident(k, 0), luau_str(v)));
        }
    }
    out.push_str("}\n\nreturn table.freeze(AssetIds)\n");
    out
}

/// Parse existing key-value pairs from a `--!strict` `AssetIds.luau` module (`Key = "val"` or `["Key"] = "val"`).
pub fn parse_asset_ids_luau(src: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw_line in src.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("--") || line.starts_with("local ") || line.starts_with("return ") || line == "}" {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else { continue; };
        let lhs = lhs.trim();
        let key = if let Some(inner) = lhs.strip_prefix("[\"").and_then(|s| s.strip_suffix("\"]")) {
            inner.to_string()
        } else if let Some(inner) = lhs.strip_prefix("['").and_then(|s| s.strip_suffix("']")) {
            inner.to_string()
        } else if !lhs.is_empty() && lhs.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            lhs.to_string()
        } else {
            continue;
        };
        let rhs = rhs.trim().trim_end_matches(',').trim_end_matches(';').trim();
        let val = if let Some(inner) = rhs.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            inner.replace("\\\"", "\"").replace("\\\\", "\\")
        } else if let Some(inner) = rhs.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            inner.to_string()
        } else {
            continue;
        };
        if !key.is_empty() && !val.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

/// Safely merge `updates` into an existing `AssetIds.luau` without clobbering unrelated game keys.
/// Returns the total merged key count written.
pub fn merge_and_write_asset_ids_luau(
    path: &std::path::Path,
    updates: &HashMap<String, String>,
) -> Result<usize, String> {
    let mut merged = if path.exists() {
        match std::fs::read_to_string(path) {
            Ok(existing) => parse_asset_ids_luau(&existing),
            Err(_) => HashMap::new(),
        }
    } else {
        HashMap::new()
    };
    for (k, v) in updates {
        if !k.trim().is_empty() && !v.trim().is_empty() {
            merged.insert(safe_ident(k, 0), v.clone());
        }
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed creating {:?}: {}", parent, e))?;
    }
    let code = build_asset_ids_luau(&merged);
    std::fs::write(path, code).map_err(|e| format!("Failed writing {:?}: {}", path, e))?;
    Ok(merged.len())
}

pub fn build_roblox_import_luau(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    build_roblox_import_luau_ex(spec, sheet_w, sheet_h, &HashMap::new(), &RobloxUiExportOptions::default())
}

pub fn build_roblox_import_luau_with_assets(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
) -> String {
    build_roblox_import_luau_ex(spec, sheet_w, sheet_h, asset_map, &RobloxUiExportOptions::default())
}

pub fn build_roblox_import_luau_with_options(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    build_roblox_import_luau_ex(spec, sheet_w, sheet_h, asset_map, opts)
}

pub fn build_roblox_import_luau_ex(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let spec = &resolved;
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let raw_mode = opts.layout_mode.as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&spec.layout_mode)
        .to_lowercase();
    let (base_mode, mode_arg) = raw_mode.split_once(':').unwrap_or((raw_mode.as_str(), ""));
    if matches!(base_mode, "prompt" | "proximity_prompt") {
        let mut p_opts = opts.clone();
        if mode_arg == "compact" { p_opts.compact = true; }
        return super::roblox_prod::build_roblox_prompt_luau(spec, &p_opts);
    }
    let is_surface = matches!(base_mode, "surface_gui" | "surface" | "kds" | "diegetic");
    let surface_face = {
        let raw_f = opts.surface_face.as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| if is_surface && !mode_arg.is_empty() { Some(mode_arg) } else { None })
            .unwrap_or("Front");
        match raw_f.trim().to_lowercase().as_str() {
            "back" => "Back",
            "left" => "Left",
            "right" => "Right",
            "top" => "Top",
            "bottom" => "Bottom",
            _ => "Front",
        }
    };
    let is_modal = if is_surface { false } else { is_modal_spec(spec, opts.layout_mode.as_deref()) };
    let (nodes, mut roots, stats) = build_spatial_tree(&spec.layers);
    let rpath_rects = build_rpath_rect_map(&spec.layers);
    let merged_assets = collect_spec_asset_map(spec, asset_map);
    // Emit shallower rpath ancestors before deeper children so parent frames exist first
    roots.sort_by_key(|&ri| {
        spec.layers[nodes[ri].layer_idx]
            .roblox_path
            .as_deref()
            .map(|p| normalize_rpath(p).split('.').count())
            .unwrap_or(0)
    });
    let (font_url, font_weight) = spec.theme.roblox_font_face();
    let gui_name = opts.patch_target.as_deref().filter(|s| !s.is_empty()).unwrap_or(&spec.title);
    let mut out = String::with_capacity(12000);

    // Pre-generate node body so we can tree-shake unused helper functions!
    let mut body = String::with_capacity(6000);
    if !spec.cards.is_empty() {
        let pad = spec.padding.clamp(6, 48) as f32;
        let gap = spec.gap.clamp(2, 32) as f32;
        let gy0 = grid_start_y(spec) as f32;
        let cols = spec.cols.clamp(1, 12);
        let foot_h = if spec.footer.is_some() { 96.0 + gap } else { 0.0 };
        let grid_h = (sh - gy0 - pad - foot_h).max(120.0);
        let cell_xs = (1.0 / cols as f32) - 0.015;
        let gw = (sw - pad * 2.0) / sw;
        let gh = grid_h / sh;
        let gcx = (pad / sw) + gw * 0.5;
        let gcy = (gy0 / sh) + gh * 0.5;
        body.push_str(&format!(
            "do\n  local grid = makeEl(\"ScrollingFrame\", \"CardGrid\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5, true)\n  grid.BackgroundTransparency = 1; grid.CanvasSize = UDim2.fromScale(0, 0); grid.AutomaticCanvasSize = Enum.AutomaticSize.Y; grid.ScrollBarThickness = 6\n  local gl = grid:FindFirstChildOfClass(\"UIGridLayout\") or Instance.new(\"UIGridLayout\", grid)\n  gl.SortOrder = Enum.SortOrder.LayoutOrder; gl.CellSize = UDim2.fromScale({:.4}, {:.4}); gl.CellPadding = UDim2.fromScale(0.012, 0.018)\n",
            gcx, gcy, gw, gh, cell_xs.max(0.10), (spec.cell_h as f32 / grid_h).clamp(0.18, 0.96),
        ));
        for (idx, card) in spec.cards.iter().enumerate() {
            let brd = card.rarity.as_deref().unwrap_or(spec.theme.harmonic_stroke_hex());
            let pkey = card.preset.as_deref().unwrap_or("");
            let live_rbx = merged_assets.get(pkey).map(|s| s.as_str()).unwrap_or("");
            body.push_str(&format!(
                "  do\n    local c = makeEl(\"Frame\", \"card_{:02}\", grid, 0.5, 0.5, 1, 1, 6, false); c.LayoutOrder = {}\n    c.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(c, 0.12); addStroke(c, {}, 0.042, Enum.ApplyStrokeMode.Border); addGrad(c, {}, {}, false); addInnerBevel(c, 0.12)\n    mkImg(\"Icon\", c, 0.5, 0.52, 0.80, 0.74, 7, {}, {}, nil, \"\")\n    mkLabel(\"Badge\", c, 0.5, 0.14, 0.86, 0.22, 8, {}, {}, {}, Enum.TextXAlignment.Left, nil)\n  end\n",
                idx + 1, idx + 1, luau_c3(brd, "#2c150b"),
                luau_c3(&spec.theme.card_bg_top, "#fff6e5"), luau_c3(&spec.theme.card_bg_bot, "#f3dec0"),
                luau_str(pkey), luau_str(live_rbx), luau_str(&card.badge),
                luau_c3(&spec.theme.badge_fg, "#3a1c0e"), luau_c3(spec.theme.harmonic_stroke_hex(), "#2c150b"),
            ));
        }
        body.push_str("end\n");
    }
    for &ri in &roots {
        emit_luau_node(&mut body, spec, &nodes, ri, "root", (0.0, 0.0, sw, sh), &rpath_rects, &merged_assets, "");
    }

    // Tree-shaking: compute transitive helper usage
    let need_mk_btn = body.contains("mkBtn(");
    let need_mk_txt = body.contains("mkTxt(");
    let need_mk_img = body.contains("mkImg(");
    let need_mk_bar = body.contains("mkBar(");
    let need_watermark = body.contains("addWatermark(");
    let need_attach_art = body.contains("attachArt(") || need_mk_txt;
    let need_mk_label = body.contains("mkLabel(") || need_mk_btn || need_mk_bar;
    let need_drop_shadow = body.contains("addDropShadow(") || need_mk_btn;
    let need_inner_bevel = body.contains("addInnerBevel(") || need_mk_btn || need_mk_bar;
    let need_grad = body.contains("addGrad(") || need_mk_btn || need_mk_txt;
    let need_pad = body.contains("addPad(");
    let need_text_limit = body.contains("addTextLimit(") || need_mk_label || need_mk_txt;
    let need_text_stroke = body.contains("addTextStroke(") || need_mk_label || need_mk_txt;
    let need_stroke = body.contains("addStroke(") || need_text_stroke || need_mk_btn || need_mk_txt || need_mk_bar;
    let need_corner = body.contains("addCorner(") || is_modal || need_drop_shadow || need_inner_bevel || need_mk_btn || need_mk_txt || need_mk_bar;
    let need_resolve_img = !merged_assets.is_empty() || body.contains("resolveImg(") || need_attach_art || need_watermark || need_mk_btn || need_mk_img;
    let need_resolve_parent = body.contains("resolveParent(");

    let mut helpers = String::with_capacity(4096);
    if need_resolve_parent {
        helpers.push_str(
            r#"local function resolveParent(rootGui: Instance, fallback: Instance, dottedPath: string): Instance
    local segs = string.split(string.gsub(dottedPath, "/", "."), ".")
    if #segs <= 1 then return fallback end
    local cur: Instance = rootGui
    for i = 1, #segs - 1 do
        local nextNode = cur:FindFirstChild(segs[i])
        if not nextNode then
            local f = Instance.new("Frame")
            f.Name = segs[i]; f.AnchorPoint = Vector2.new(0.5, 0.5); f.Position = UDim2.fromScale(0.5, 0.5)
            f.Size = UDim2.fromScale(1, 1); f.BackgroundTransparency = 1; f.Active = false; f.BorderSizePixel = 0
            f:SetAttribute("_MFPlaceholder", true); f.Parent = cur
            nextNode = f
        end
        cur = nextNode
    end
    return cur
end
"#,
        );
    }
    if need_resolve_img {
        helpers.push_str(
            r#"local _imgCache: { [string]: string } = {}
local function resolveImg(raw: string?): string
    if not raw or raw == "" then return "" end
    if _imgCache[raw] then return _imgCache[raw] end
    if string.sub(raw, 1, 6) == "decal:" then
        local id = tonumber(string.sub(raw, 7))
        if id then
            local ok, m = pcall(function() return InsertService:LoadAsset(id) end)
            if ok and m then
                local d = m:FindFirstChildOfClass("Decal") or m:FindFirstChildWhichIsA("Decal", true)
                local tex = d and d.Texture or ""
                m:Destroy()
                _imgCache[raw] = tex
                return tex
            end
        end
        return ""
    end
    if string.match(raw, "^%d+$") then
        local u = "rbxassetid://" .. raw; _imgCache[raw] = u; return u
    end
    _imgCache[raw] = raw
    return raw
end
"#,
        );
    }
    if need_corner {
        helpers.push_str(
            r#"local function addCorner(parent: Instance, rScale: number)
    local c = parent:FindFirstChildOfClass("UICorner") or Instance.new("UICorner", parent)
    c.CornerRadius = UDim.new(math.clamp(rScale or 0.14, 0, 0.5), 0)
end
"#,
        );
    }
    if need_stroke {
        helpers.push_str(
            r#"local function addStroke(parent: Instance, col: Color3, thickScale: number, mode: Enum.ApplyStrokeMode?)
    if not thickScale or thickScale <= 0 then return nil end
    local strokeName = if mode == Enum.ApplyStrokeMode.Contextual then "TextStroke" else "BorderStroke"
    local s = parent:FindFirstChild(strokeName) or parent:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
    s.Name = strokeName; s.Parent = parent
    s.Color = col; s.Thickness = math.clamp(thickScale, 0.02, 0.065)
    s.LineJoinMode = Enum.LineJoinMode.Round
    pcall(function() s.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
    if mode then s.ApplyStrokeMode = mode end
    return s
end
"#,
        );
    }
    if need_text_stroke {
        helpers.push_str(
            r#"local function colorLuma(c: Color3): number
    return 0.299 * c.R + 0.587 * c.G + 0.114 * c.B
end
local function addTextStroke(parent: Instance, fg: Color3, col: Color3, thickScale: number)
    if colorLuma(fg) < 0.35 then
        local ex = parent:FindFirstChild("TextStroke")
        if ex and ex:IsA("UIStroke") then ex.Transparency = 0.85 end
        return
    end
    addStroke(parent, col, thickScale, Enum.ApplyStrokeMode.Contextual)
end
"#,
        );
    }
    if need_pad {
        helpers.push_str(
            r#"local function addPad(parent: Instance, pxScale: number, pyScale: number)
    local p = parent:FindFirstChildOfClass("UIPadding") or Instance.new("UIPadding", parent)
    p.PaddingLeft = UDim.new(pxScale, 0); p.PaddingRight = UDim.new(pxScale, 0)
    p.PaddingTop = UDim.new(pyScale, 0); p.PaddingBottom = UDim.new(pyScale, 0)
end
"#,
        );
    }
    if need_text_limit {
        helpers.push_str(
            r#"local function addTextLimit(parent: Instance, minSz: number, maxSz: number)
    local lim = parent:FindFirstChildOfClass("UITextSizeConstraint") or Instance.new("UITextSizeConstraint", parent)
    lim.MinTextSize = minSz; lim.MaxTextSize = maxSz
end
"#,
        );
    }
    if need_grad {
        helpers.push_str(
            r#"local function addGrad(parent: Instance, topCol: Color3, botCol: Color3, isRainbow: boolean, rotDeg: number?)
    local g = parent:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient", parent)
    if isRainbow then
        g.Rotation = 15
        g.Color = ColorSequence.new({
            ColorSequenceKeypoint.new(0.0, Color3.fromRGB(255, 64, 129)),
            ColorSequenceKeypoint.new(0.33, Color3.fromRGB(255, 214, 64)),
            ColorSequenceKeypoint.new(0.66, Color3.fromRGB(56, 232, 128)),
            ColorSequenceKeypoint.new(1.0, Color3.fromRGB(56, 189, 248)),
        })
    else
        g.Rotation = rotDeg or 90; g.Color = ColorSequence.new(topCol, botCol)
    end
end
"#,
        );
    }
    if need_inner_bevel {
        helpers.push_str(
            r#"local function addInnerBevel(parent: GuiObject, rScale: number)
    local bv = findOrNew("Frame", "InnerBevel", parent)
    bv.AnchorPoint = Vector2.new(0.5, 0.5); bv.Position = UDim2.fromScale(0.5, 0.5)
    bv.Size = UDim2.fromScale(0.96, 0.94); bv.BackgroundTransparency = 1
    bv.BorderSizePixel = 0; bv.Active = false; bv.ZIndex = parent.ZIndex + 1
    addCorner(bv, math.max(0.03, (rScale or 0.14) * 0.85))
    local st = bv:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke", bv)
    st.Color = Color3.fromRGB(255, 255, 255); st.Thickness = 0.025; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    pcall(function() st.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
    local g = st:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient", st)
    g.Rotation = 90
    g.Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 0.25), NumberSequenceKeypoint.new(0.45, 0.82), NumberSequenceKeypoint.new(1, 1) })
end
"#,
        );
    }
    if need_drop_shadow {
        helpers.push_str(
            r#"local function addDropShadow(name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, rScale: number, col: Color3)
    local sh = findOrNew("Frame", name, parent)
    sh.AnchorPoint = Vector2.new(0.5, 0.5); sh.Position = UDim2.fromScale(cx, cy + math.min(0.018, h * 0.06))
    sh.Size = UDim2.fromScale(w, h); sh.BackgroundColor3 = col; sh.BackgroundTransparency = 0.12
    sh.BorderSizePixel = 0; sh.Active = false; sh.ZIndex = math.max(1, z)
    addCorner(sh, rScale)
end
"#,
        );
    }
    helpers.push_str(
        r#"local function makeEl(cls: string, name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, active: boolean): any
    local el = findOrNew(cls, name, parent)
    el.AnchorPoint = Vector2.new(0.5, 0.5); el.Position = UDim2.fromScale(cx, cy)
    el.Size = UDim2.fromScale(w, h); el.BorderSizePixel = 0; el.ZIndex = z
    pcall(function() el.Active = active end)
    return el
end
"#,
    );
    if need_attach_art {
        helpers.push_str(
            r#"local function attachArt(parent: GuiObject, rawUrl: string, z: number, slice: Rect?)
    local u = resolveImg(rawUrl)
    if u == "" then return end
    local im = makeEl("ImageLabel", "Art", parent, 0.5, 0.5, 1, 1, z, false)
    im.BackgroundTransparency = 1; im.Image = u
    if slice then im.ScaleType = Enum.ScaleType.Slice; im.SliceCenter = slice else im.ScaleType = Enum.ScaleType.Fit end
end
"#,
        );
    }
    if need_watermark {
        helpers.push_str(
            r#"local function addWatermark(parent: GuiObject, name: string, rawUrl: string, z: number)
    local u = resolveImg(rawUrl)
    if u == "" then return end
    local wm = makeEl("ImageLabel", name, parent, 0.14, 0.72, 0.30, 0.78, z, false)
    wm.BackgroundTransparency = 1; wm.ScaleType = Enum.ScaleType.Fit; wm.Image = u
    wm.ImageTransparency = 0.52; wm.ImageColor3 = Color3.fromRGB(15, 15, 25); wm.Rotation = -12
    local ar = wm:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint", wm)
    ar.AspectRatio = 1
end
"#,
        );
    }
    if need_mk_label {
        helpers.push_str(
            r#"local function mkLabel(name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, txt: string, fg: Color3, sc: Color3, al: Enum.TextXAlignment, fontPx: number?)
    local l = makeEl("TextLabel", name, parent, cx, cy, w, h, z, false)
    l.BackgroundTransparency = 1; l.Text = txt; l.FontFace = THEME_FONT; l.TextColor3 = fg; l.TextXAlignment = al
    if string.find(txt, "<font ", 1, true) then l.RichText = true end
    l.TextScaled = true; addTextLimit(l, 8, if fontPx and fontPx > 0 then math.clamp(fontPx, 8, 96) else 48)
    addTextStroke(l, fg, sc, 0.04)
    return l
end
"#,
        );
    }
    if need_mk_btn {
        helpers.push_str(
            r#"local function mkBtn(nm, p, cx, cy, w, h, z, txt, c1, c2, brd, shc, rad, st, rb, an, img, fg, fontPx, grot)
    addDropShadow(nm .. "_Shadow", p, cx, cy, w, h, z - 1, rad, shc)
    local b = makeEl("TextButton", nm, p, cx, cy, w, h, z, true)
    b.BackgroundColor3 = Color3.fromRGB(255, 255, 255); b.AutoButtonColor = false; b.ClipsDescendants = true; b.Text = ""
    addCorner(b, rad); addStroke(b, brd, st, Enum.ApplyStrokeMode.Border); addGrad(b, c1, c2, rb, grot); addInnerBevel(b, rad)
    local txtCol = fg or Color3.fromRGB(255, 255, 255)
    local u = resolveImg(img)
    if u ~= "" then
        local ic = makeEl("ImageLabel", "Icon", b, 0.22, 0.5, 0.30, 0.72, z + 2, false)
        ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit; ic.Image = u
        Instance.new("UIAspectRatioConstraint", ic).AspectRatio = 1
        mkLabel("Label", b, 0.64, 0.5, 0.58, 0.70, z + 2, txt, txtCol, brd, Enum.TextXAlignment.Center, fontPx)
    else
        mkLabel("Label", b, 0.5, 0.5, 0.86, 0.72, z + 2, txt, txtCol, brd, Enum.TextXAlignment.Center, fontPx)
    end
    if an ~= "" then b:SetAttribute("Anim", an) end
    return b
end
"#,
        );
    }
    if need_mk_txt {
        helpers.push_str(
            r#"local function mkTxt(nm, p, cx, cy, w, h, z, txt, fg, outc, al, isB, c1, c2, rad, st, an, img, fontPx, grot)
    local t = makeEl("TextLabel", nm, p, cx, cy, w, h, z, false)
    t.BackgroundTransparency = isB and 0 or 1; t.Text = txt; t.FontFace = THEME_FONT; t.TextColor3 = fg; t.TextXAlignment = al
    if string.find(txt, "<font ", 1, true) then t.RichText = true end
    t.TextScaled = true; addTextLimit(t, 8, if fontPx and fontPx > 0 then math.clamp(fontPx, 8, 96) else 52)
    addTextStroke(t, fg, outc, 0.04)
    if isB then
        t.BackgroundColor3 = Color3.fromRGB(255, 255, 255); addCorner(t, rad); addStroke(t, outc, st, Enum.ApplyStrokeMode.Border); addGrad(t, c1, c2, false, grot)
    end
    if resolveImg(img) ~= "" then attachArt(t, img, z + 1, nil) end
    if an ~= "" then t:SetAttribute("Anim", an) end
    return t
end
"#,
        );
    }
    if need_mk_img {
        helpers.push_str(
            r#"local function mkImg(nm, p, cx, cy, w, h, z, pr, rawUrl, slice, an)
    local im = makeEl("ImageLabel", nm, p, cx, cy, w, h, z, false)
    im.BackgroundTransparency = 1; im:SetAttribute("MeshForgePreset", pr)
    local u = resolveImg(rawUrl)
    im.Image = u
    if slice then
        im.ScaleType = Enum.ScaleType.Slice; im.SliceCenter = slice
    else
        im.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", im).AspectRatio = 1
    end
    if an ~= "" then im:SetAttribute("Anim", an) end
    return im
end
"#,
        );
    }
    if need_mk_bar {
        helpers.push_str(
            r#"local function mkBar(nm, p, cx, cy, w, h, z, pct, acc, brd, rad, st, txt, fg, fontPx)
    local b = makeEl("Frame", nm, p, cx, cy, w, h, z, false)
    b.BackgroundColor3 = Color3.fromRGB(32, 22, 18); b.ClipsDescendants = true; b:SetAttribute("MFKind", "bar"); b:SetAttribute("Value", pct)
    addCorner(b, rad); addStroke(b, brd, st, Enum.ApplyStrokeMode.Border); addInnerBevel(b, rad)
    local fl = makeEl("Frame", "Fill", b, pct * 0.5, 0.5, pct, 1, z + 1, false)
    fl.BackgroundColor3 = acc; addCorner(fl, rad)
    if txt ~= "" then mkLabel("Label", b, 0.5, 0.5, 0.90, 0.78, z + 2, txt, fg, brd, Enum.TextXAlignment.Left, fontPx) end
    return b
end
"#,
        );
    }

    let gui_class = if is_surface { "SurfaceGui" } else { "ScreenGui" };
    if opts.polaris_module {
        if is_surface {
            out.push_str("--!strict\n-- MeshForge Polaris Interactive SurfaceGui Module (PlayerGui + Adornee, 100% Scale-only)\nlocal Builder = {}\n\nfunction Builder.Mount(adorneePart: BasePart?, targetParent: Instance?): SurfaceGui\n");
        } else {
            out.push_str("--!strict\n-- MeshForge Polaris UI Module (100% Scale-only, Offset = 0)\nlocal Builder = {}\n\nfunction Builder.Mount(targetParent: Instance?): ScreenGui\n");
        }
    }

    let mount_setup = if is_surface {
        if opts.polaris_module {
            r#"local Players = game:GetService("Players")
local localPg = Players.LocalPlayer and Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
local ADORNEE_PART: BasePart? = if adorneePart and adorneePart:IsA("BasePart") then adorneePart else nil
local MOUNT_PARENT: Instance = if targetParent and not targetParent:IsA("BasePart") then targetParent else (localPg or StarterGui)"#.to_string()
        } else {
            r#"local Players = game:GetService("Players")
local localPg = Players.LocalPlayer and Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
local ADORNEE_PART: BasePart? = nil
local MOUNT_PARENT: Instance = localPg or StarterGui"#.to_string()
        }
    } else if opts.polaris_module {
        "local MOUNT_PARENT = targetParent or StarterGui".to_string()
    } else {
        "local MOUNT_PARENT = StarterGui".to_string()
    };

    let insert_svc_line = if need_resolve_img {
        "local InsertService = game:GetService(\"InsertService\")\n"
    } else {
        ""
    };

    out.push_str(&format!(
        r#"-- =====================================================================
-- MeshForge -> Roblox Front-Page UI Compiler (100% Scale-Only, Offset=0)
-- UI: {title} ({w}x{h}) | Mode: {mode_lbl} | Patch: {patch_mode} | Nodes: {tot}
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
{insert_svc}local RunService = game:GetService("RunService")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
if RunService:IsEdit() then
    pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Transform") end)
end

local GUI_NAME = {gui_name}
local PATCH_MODE = {patch_mode}
local THEME_FONT = Font.new({font_url}, {font_weight})
{mount_setup}

local existing = MOUNT_PARENT:FindFirstChild(GUI_NAME)
local gui: {gui_class}
if PATCH_MODE and existing and existing:IsA("{gui_class}") then
    gui = existing
else
    if existing then existing:Destroy() end
    gui = Instance.new("{gui_class}")
    gui.Name = GUI_NAME
    gui.Parent = MOUNT_PARENT
end
gui.ResetOnSpawn = false
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
{gui_extra}
gui:SetAttribute("IsModal", {is_modal})
gui:SetAttribute("LayoutMode", {mode_str})

local function findOrNew(cls: string, name: string, parent: Instance): any
    local ex = parent:FindFirstChild(name)
    if ex and ex:IsA(cls) and (PATCH_MODE or ex:GetAttribute("_MFPlaceholder") == true) then
        ex:SetAttribute("_MFPlaceholder", nil)
        return ex
    end
    local inst = Instance.new(cls)
    inst.Name = name
    inst.Parent = parent
    return inst
end
{helpers}
local root: GuiObject
if {is_modal} then
    local backdrop = makeEl("Frame", "ModalBackdrop", gui, 0.5, 0.5, 1, 1, 0, true)
    backdrop.BackgroundColor3 = Color3.fromRGB(14, 10, 8); backdrop.BackgroundTransparency = 0.45
    root = makeEl("Frame", "RootCanvas", gui, 0.5, 0.5, 0.82, 0.84, 1, false)
    root.BackgroundColor3 = {root_bg}; root.BackgroundTransparency = {root_trans}
    local ar = root:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint", root)
    ar.AspectRatio = {aspect:.4}
    local sc = root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)
    sc.Scale = 1
    addCorner(root, 0.03)
else
    root = makeEl("Frame", "RootCanvas", gui, 0.5, 0.5, 1, 1, 1, false)
    root.BackgroundTransparency = 1
end
{asset_attrs}
"#,
        title = clean_comment(&spec.title), w = sheet_w, h = sheet_h,
        mode_lbl = if is_surface { "surface_gui" } else if is_modal { "modal_centered" } else { "hud_fullscreen" },
        mode_str = luau_str(if is_surface { "surface_gui" } else if is_modal { "modal_centered" } else { "hud_fullscreen" }),
        insert_svc = insert_svc_line,
        gui_class = gui_class,
        mount_setup = mount_setup,
        helpers = helpers,
        gui_extra = if is_surface {
            format!(
                "gui.Face = Enum.NormalId.{face}\ngui.SizingMode = Enum.SurfaceGuiSizingMode.FixedSize\ngui.CanvasSize = Vector2.new({w}, {h})\ngui.LightInfluence = 0.15\ngui.AlwaysOnTop = false\nif ADORNEE_PART then gui.Adornee = ADORNEE_PART end",
                face = surface_face, w = sheet_w, h = sheet_h
            )
        } else {
            "gui.IgnoreGuiInset = true".to_string()
        },
        patch_mode = if opts.patch_mode { "true" } else { "false" },
        tot = stats.total_nodes + spec.cards.len(),
        gui_name = luau_str(gui_name),
        font_url = luau_str(font_url),
        font_weight = font_weight,
        is_modal = if is_modal { "true" } else { "false" },
        root_bg = luau_c3(&spec.theme.outer_bg, "#4a2515"),
        root_trans = if matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald" | "cozy_choco" | "cartoon_sim") { "1" } else { "0" },
        aspect = aspect,
        asset_attrs = {
            let mut s = String::new();
            let mut keys: Vec<&String> = merged_assets.keys().collect();
            keys.sort();
            for k in keys {
                if let Some(v) = merged_assets.get(k) {
                    s.push_str(&format!("gui:SetAttribute(\"Asset_{}\", resolveImg({}))\n", safe_ident(k, 0), luau_str(v)));
                }
            }
            s
        },
    ));

    out.push_str(&body);

    if !opts.polaris_module {
        out.push_str("\nlocal animator = gui:FindFirstChild(\"UIAnimator\") or Instance.new(\"LocalScript\")\nanimator.Name = \"UIAnimator\"\nanimator.Source = [[\n");
        out.push_str(&build_ui_animator_luau(spec));
        out.push_str("]]\nanimator.Parent = gui\n\nif RunService:IsEdit() then\n    pcall(function() ChangeHistoryService:SetWaypoint(\"After MeshForge UI Transform\") end)\nend\nprint(\"[MeshForge Transformer] Built Scale-Only UI -> StarterGui.\" .. GUI_NAME)\n");
    } else {
        out.push_str("\n\tif RunService:IsEdit() then\n\t\tpcall(function() ChangeHistoryService:SetWaypoint(\"After MeshForge UI Transform\") end)\n\tend\n\treturn gui\nend\n");
        out.push_str(&super::roblox_prod::emit_polaris_component_factory(spec));
        out.push_str("\nreturn Builder\n");
    }
    out
}
