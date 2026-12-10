// MeshForge -> Roblox Responsive UI Transformer / Compiler
// Converts ANY flat MeshForge UiGridSpec into a true nested, responsive, animated Roblox ScreenGui
// (Spatial Containment Tree Inference + CanvasGroup + ScrollingFrame/UIGridLayout + TweenService UIAnimator)

use serde::Serialize;
use std::collections::HashMap;

use crate::textures::hex_to_rgb_f32;
use super::engine_export::grid_start_y;
use super::roblox_runtime::UI_ANIMATOR_LUAU;
use super::types::{UiGridSpec, UiLayer};

pub use super::roblox_runtime::build_roblox_studio_plugin_luau;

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
struct TreeNode {
    layer_idx: usize,
    children: Vec<usize>,
    depth: usize,
    is_scroll: bool,
}

fn luau_str(s: &str) -> String {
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

fn xml_esc(s: &str) -> String {
    s.replace('⏣', "R$")
        .replace('¤', "R$")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn luau_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("Color3.fromRGB({}, {}, {})", (r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}

fn rbx_xml_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("<R>{:.3}</R><G>{:.3}</G><B>{:.3}</B>", r, g, b)
}

fn rbx_scale_udim2(xs: f32, ys: f32) -> String {
    format!("<XS>{:.5}</XS><XO>0</XO><YS>{:.5}</YS><YO>0</YO>", xs, ys)
}

fn safe_ident(s: &str, idx: usize) -> String {
    let clean: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if clean.is_empty() { format!("Layer_{}", idx + 1) } else { clean }
}

fn contains_ratio(outer: &UiLayer, inner: &UiLayer) -> f32 {
    if inner.w <= 0 || inner.h <= 0 || outer.w <= 0 || outer.h <= 0 { return 0.0; }
    let ox0 = outer.x;
    let oy0 = outer.y;
    let ox1 = outer.x + outer.w;
    let oy1 = outer.y + outer.h;
    let ix0 = inner.x;
    let iy0 = inner.y;
    let ix1 = inner.x + inner.w;
    let iy1 = inner.y + inner.h;
    let iw = (ox1.min(ix1) - ox0.max(ix0)).max(0) as f32;
    let ih = (oy1.min(iy1) - oy0.max(iy0)).max(0) as f32;
    (iw * ih) / (inner.w as f32 * inner.h as f32).max(1.0)
}

// Spatial Containment Tree Inference: automatically nests flat MeshForge layers into real Roblox components!
fn build_spatial_tree(layers: &[UiLayer]) -> (Vec<TreeNode>, Vec<usize>, RobloxTransformStats) {
    let mut nodes: Vec<TreeNode> = Vec::new();
    let mut layer_to_node: HashMap<usize, usize> = HashMap::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut stats = RobloxTransformStats::default();

    for (li, l) in layers.iter().enumerate() {
        if !l.visible || l.w <= 0 || l.h <= 0 { continue; }
        let area = (l.w as i64) * (l.h as i64);
        let mut best_parent: Option<(usize, i64)> = None;

        for (ni, cand) in nodes.iter().enumerate() {
            let cl = &layers[cand.layer_idx];
            if cl.kind != "panel" && cl.kind != "badge" { continue; }
            if cl.id.to_lowercase().contains("search") || cl.id.starts_with("back_") { continue; }
            let carea = (cl.w as i64) * (cl.h as i64);
            if carea <= area { continue; }
            if contains_ratio(cl, l) >= 0.88 {
                if best_parent.map(|(_, ba)| carea < ba).unwrap_or(true) {
                    best_parent = Some((ni, carea));
                }
            }
        }

        let ni = nodes.len();
        let (parent_idx, depth) = match best_parent {
            Some((pi, _)) => (Some(pi), nodes[pi].depth + 1),
            None => (None, 1),
        };
        nodes.push(TreeNode {
            layer_idx: li,
            children: Vec::new(),
            depth,
            is_scroll: false,
        });
        layer_to_node.insert(li, ni);
        if let Some(pi) = parent_idx {
            nodes[pi].children.push(ni);
            stats.nested_nodes += 1;
        } else {
            roots.push(ni);
        }
        stats.total_nodes += 1;
        stats.max_depth = stats.max_depth.max(depth);
        if !l.anim.is_empty() || l.pattern == "rainbow" {
            stats.animated_nodes += 1;
        }
        if l.kind == "button" || l.id.to_lowercase().contains("search") {
            stats.interactive_controls += 1;
        }
    }

    // Detect scrollable inventory/offer trays (containers holding >= 6 slots/cards)
    for ni in 0..nodes.len() {
        let l = &layers[nodes[ni].layer_idx];
        let idl = l.id.to_lowercase();
        let slot_children = nodes[ni].children.iter().filter(|&&ci| {
            let cid = layers[nodes[ci].layer_idx].id.to_lowercase();
            cid.starts_with("slot_") || cid.starts_with("card_")
        }).count();
        if (idl.contains("grid_tray") || idl.contains("scroll")) && slot_children >= 6 {
            nodes[ni].is_scroll = true;
            stats.scroll_frames += 1;
        }
    }

    let _ = layer_to_node;
    (nodes, roots, stats)
}

pub fn analyze_roblox_transform(spec: &UiGridSpec) -> RobloxTransformStats {
    let (_, _, mut stats) = build_spatial_tree(&spec.layers);
    if !spec.cards.is_empty() {
        stats.total_nodes += spec.cards.len() + 1;
        stats.nested_nodes += spec.cards.len();
        stats.scroll_frames += 1;
        stats.max_depth = stats.max_depth.max(2);
    }
    if spec.header.is_some() { stats.total_nodes += 2; }
    if spec.tab_bar.is_some() {
        let n = spec.tab_bar.as_ref().map(|t| t.tabs.len()).unwrap_or(0);
        stats.total_nodes += n + 1;
        stats.interactive_controls += n;
    }
    if spec.footer.is_some() { stats.total_nodes += 3; }
    stats
}

fn emit_luau_node(
    out: &mut String,
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    ni: usize,
    parent_var: &str,
    parent_rect: (f32, f32, f32, f32),
    asset_map: &HashMap<String, String>,
    indent: &str,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    let lname = safe_ident(&l.id, node.layer_idx);
    let var = format!("n_{}", ni);
    let (px, py, pw, ph) = parent_rect;
    let xs = (l.x as f32 - px) / pw.max(1.0);
    let ys = (l.y as f32 - py) / ph.max(1.0);
    let ws = l.w as f32 / pw.max(1.0);
    let hs = l.h as f32 / ph.max(1.0);
    let z = node.depth * 10 + (node.layer_idx % 20);
    let stroke = if l.stroke_px > 0 { l.stroke_px } else { 3 };
    let rad = if l.radius_px > 0 { l.radius_px } else { 4 };
    let is_rb = l.pattern == "rainbow";

    out.push_str(&format!("{}do\n", indent));
    let sub_ind = format!("{}  ", indent);

    match l.kind.as_str() {
        "panel" if l.id.to_lowercase().contains("search") => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextBox\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = {bg}\n\
                 {ind}{var}.PlaceholderText = {txt}\n\
                 {ind}{var}.Text = \"\"\n\
                 {ind}{var}.Font = Enum.Font.FredokaOne\n\
                 {ind}{var}.TextColor3 = Color3.fromRGB(238, 255, 238)\n\
                 {ind}{var}.PlaceholderColor3 = {fg}\n\
                 {ind}{var}.TextScaled = true\n\
                 {ind}{var}.TextXAlignment = Enum.TextXAlignment.Left\n\
                 {ind}{var}.ClearTextOnFocus = false\n\
                 {ind}addCorner({var}, {rad})\n\
                 {ind}addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}addPad({var}, 10, 4)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                bg = luau_c3(&l.bg_top, "#082208"), txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#749c74"),
                rad = rad, brd = luau_c3(&l.border, "#28881e"), stroke = stroke,
            ));
        }
        "panel" => {
            let cls = if node.is_scroll { "ScrollingFrame" } else { "Frame" };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"{cls}\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255)\n\
                 {ind}addCorner({var}, {rad})\n\
                 {ind}addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}addGrad({var}, {top}, {bot}, {rb})\n",
                ind = sub_ind, var = var, cls = cls, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, rad = rad,
                brd = luau_c3(&l.border, &spec.theme.card_border), stroke = stroke,
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                rb = if is_rb { "true" } else { "false" },
            ));
            if node.is_scroll {
                out.push_str(&format!(
                    "{ind}{var}.CanvasSize = UDim2.fromScale(0, 1.15)\n\
                     {ind}{var}.ScrollBarThickness = 6\n\
                     {ind}{var}.ScrollBarImageColor3 = {brd}\n\
                     {ind}{var}.ClipsDescendants = true\n",
                    ind = sub_ind, var = var, brd = luau_c3(&l.border, "#58f52c")
                ));
            }
            if l.pattern == "studs" {
                out.push_str(&format!("{ind}addStudOverlay({var})\n", ind = sub_ind, var = var));
            }
            if !l.pattern.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Pattern\", {pat})\n", ind = sub_ind, var = var, pat = luau_str(&l.pattern)));
            }
            if !l.anim.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {an})\n", ind = sub_ind, var = var, an = luau_str(&l.anim)));
            }
            if !l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}local lbl = makeEl(\"TextLabel\", \"Label\", {var}, 0.05, 0.14, 0.90, 0.72, {z2})\n\
                     {ind}lbl.BackgroundTransparency = 1; lbl.Text = {txt}; lbl.Font = Enum.Font.FredokaOne\n\
                     {ind}lbl.TextColor3 = {fg}; lbl.TextScaled = true; lbl.TextXAlignment = Enum.TextXAlignment.Left\n\
                     {ind}addStroke(lbl, Color3.fromRGB(16,8,4), 2)\n",
                    ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff")
                ));
            }
            if !l.sub_text.is_empty() {
                out.push_str(&format!(
                    "{ind}local st = makeEl(\"TextLabel\", \"SubTag\", {var}, 0.62, 0.08, 0.34, 0.30, {z2})\n\
                     {ind}st.BackgroundTransparency = 1; st.Text = {txt}; st.Font = Enum.Font.FredokaOne\n\
                     {ind}st.TextColor3 = {fg}; st.TextScaled = true; st.TextXAlignment = Enum.TextXAlignment.Right\n\
                     {ind}addStroke(st, Color3.fromRGB(16,8,4), 2)\n",
                    ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&l.sub_text), fg = luau_c3(&l.fg, "#ffffff")
                ));
            }
            for &ci in &node.children {
                emit_luau_node(out, spec, nodes, ci, &var, (l.x as f32, l.y as f32, l.w as f32, l.h as f32), asset_map, &sub_ind);
            }
        }
        "button" => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255)\n\
                 {ind}{var}.AutoButtonColor = false\n\
                 {ind}{var}.ClipsDescendants = true\n\
                 {ind}{var}.Text = {txt}\n\
                 {ind}{var}.Font = Enum.Font.FredokaOne\n\
                 {ind}{var}.TextColor3 = {fg}\n\
                 {ind}{var}.TextScaled = true\n\
                 {ind}addCorner({var}, {rad})\n\
                 {ind}addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}addGrad({var}, {top}, {bot}, {rb})\n\
                 {ind}addGloss({var})\n\
                 {ind}addShine({var})\n\
                 {ind}addPad({var}, 6, 4)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"), rad = rad,
                brd = luau_c3(&l.border, "#140b06"), stroke = stroke,
                top = luau_c3(&l.bg_top, "#ffe033"), bot = luau_c3(&l.bg_bot, "#ef8608"),
                rb = if is_rb { "true" } else { "false" },
            ));
            if !l.anim.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {an})\n", ind = sub_ind, var = var, an = luau_str(&l.anim)));
            }
        }
        "bar" => {
            let pct = l.value.clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(16, 22, 34); {var}.ClipsDescendants = true\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"bar\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                 {ind}addCorner({var}, {rad}); addStroke({var}, {brd}, 2, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local fl = makeEl(\"Frame\", \"Fill\", {var}, 0, 0, {pct:.3}, 1, {z2})\n\
                 {ind}fl.BackgroundColor3 = {acc}; addCorner(fl, {rad})\n\
                 {ind}local lb = makeEl(\"TextLabel\", \"Label\", {var}, 0.04, 0.1, 0.92, 0.8, {z3})\n\
                 {ind}lb.BackgroundTransparency = 1; lb.Text = {txt}; lb.Font = Enum.Font.FredokaOne; lb.TextColor3 = {fg}; lb.TextScaled = true; lb.TextXAlignment = Enum.TextXAlignment.Left\n\
                 {ind}addStroke(lb, Color3.fromRGB(10,12,18), 1.5)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2,
                pct = pct, rad = rad, brd = luau_c3(&l.border, "#334155"),
                acc = luau_c3(&l.accent, "#22d3ee"), txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
            ));
        }
        "radial" => {
            let pct = l.value.clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(18, 28, 44)\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"radial\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1\n\
                 {ind}addCorner({var}, 999); addStroke({var}, {acc}, 4, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local lb = makeEl(\"TextLabel\", \"Label\", {var}, 0.14, 0.25, 0.72, 0.50, {z2})\n\
                 {ind}lb.BackgroundTransparency = 1; lb.Text = {txt}; lb.Font = Enum.Font.FredokaOne; lb.TextColor3 = {fg}; lb.TextScaled = true\n\
                 {ind}addStroke(lb, Color3.fromRGB(8,10,16), 2)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1,
                pct = pct, acc = luau_c3(&l.accent, "#22d3ee"), txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
            ));
        }
        "divider" => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = {brd}\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, brd = luau_c3(&l.border, "#4cc0ff"),
            ));
        }
        "text" | "badge" => {
            let is_badge = l.kind == "badge";
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextLabel\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundTransparency = {tr}\n\
                 {ind}{var}.Text = {txt}\n\
                 {ind}{var}.Font = Enum.Font.FredokaOne\n\
                 {ind}{var}.TextColor3 = {fg}\n\
                 {ind}{var}.TextScaled = true\n\
                 {ind}{var}.TextXAlignment = Enum.TextXAlignment.{al}\n\
                 {ind}addStroke({var}, {outc}, 2.2)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                tr = if is_badge { "0" } else { "1" },
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
                al = if is_badge { "Center" } else { "Left" },
                outc = luau_c3(&l.accent, "#140b06"),
            ));
            if is_badge {
                out.push_str(&format!(
                    "{ind}{var}.BackgroundColor3 = Color3.fromRGB(255,255,255)\n\
                     {ind}addCorner({var}, {rad}); addGrad({var}, {top}, {bot}, false)\n",
                    ind = sub_ind, var = var, rad = rad,
                    top = luau_c3(&l.bg_top, "#0ea5e9"), bot = luau_c3(&l.bg_bot, "#0369a1")
                ));
            }
            if !l.anim.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {an})\n", ind = sub_ind, var = var, an = luau_str(&l.anim)));
            }
        }
        "icon3d" | "image" => {
            let preset_name = l.preset.as_deref().unwrap_or("icon");
            let icon_file = format!("icons/layer_{:02}_{}.png", node.layer_idx + 1, lname);
            let live_rbx = asset_map.get(&l.id).or_else(|| asset_map.get(preset_name)).map(|s| s.as_str()).unwrap_or("");
            let fallback_col = if preset_name.contains("clover") { "Color3.fromRGB(72, 245, 38)" } else if preset_name.contains("basket") { "Color3.fromRGB(239, 32, 44)" } else { "Color3.fromRGB(56, 189, 248)" };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"ImageLabel\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundTransparency = 1; {var}.ScaleType = Enum.ScaleType.Fit\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1\n\
                 {ind}{var}:SetAttribute(\"MeshForgePreset\", {pr}); {var}:SetAttribute(\"MeshForgeIconFile\", {icf})\n\
                 {ind}{var}.Image = {img}\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                pr = luau_str(preset_name), icf = luau_str(&icon_file), img = luau_str(live_rbx),
            ));
            if live_rbx.is_empty() {
                out.push_str(&format!(
                    "{ind}local dot = makeEl(\"Frame\", \"IconPlaceholder\", {var}, 0.14, 0.14, 0.72, 0.72, {z})\n\
                     {ind}dot.BackgroundColor3 = {fc}; addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)\n",
                    ind = sub_ind, var = var, z = z, fc = fallback_col
                ));
            }
            if !l.anim.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {an})\n", ind = sub_ind, var = var, an = luau_str(&l.anim)));
            }
        }
        _ => {}
    }

    out.push_str(&format!("{}end\n", indent));
}

pub fn build_roblox_import_luau(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    build_roblox_import_luau_with_assets(spec, sheet_w, sheet_h, &HashMap::new())
}

pub fn build_roblox_import_luau_with_assets(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
) -> String {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let (nodes, roots, stats) = build_spatial_tree(&spec.layers);
    let mut out = String::with_capacity(11000);

    out.push_str(&format!(
        r#"-- =====================================================================
-- MeshForge -> Roblox Responsive UI Transformer (Nested Component Tree)
-- UI: {title} ({w}x{h}) | Nodes: {tot} (Nested: {nst}, MaxDepth: {md}, Scrolls: {scr})
-- Paste in Roblox Studio Command Bar & press Enter -> Press Play (F5) + G!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Transform") end)

local GUI_NAME = {gui_name}
local existing = StarterGui:FindFirstChild(GUI_NAME)
if existing then existing:Destroy() end

local gui = Instance.new("ScreenGui")
gui.Name = GUI_NAME
gui.ResetOnSpawn = false
gui.IgnoreGuiInset = true
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
gui.Parent = StarterGui

local root = Instance.new("CanvasGroup")
root.Name = "RootCanvas"
root.AnchorPoint = Vector2.new(0.5, 0.5)
root.Position = UDim2.fromScale(0.5, 0.5)
root.Size = UDim2.fromScale(0.80, 0.85)
root.BackgroundColor3 = {root_bg}
root.BackgroundTransparency = {root_trans}
root.BorderSizePixel = 0
root.Parent = gui

Instance.new("UIAspectRatioConstraint", root).AspectRatio = {aspect:.4}
local sizeLim = Instance.new("UISizeConstraint", root)
sizeLim.MinSize = Vector2.new(340, 220)
sizeLim.MaxSize = Vector2.new(1260, 840)
Instance.new("UICorner", root).CornerRadius = UDim.new(0, 10)

local function addCorner(parent, px)
    if px and px > 0 then Instance.new("UICorner", parent).CornerRadius = UDim.new(0, px) end
end
local function addStroke(parent, col, thick, mode)
    local s = Instance.new("UIStroke", parent)
    s.Color = col; s.Thickness = thick or 3; s.LineJoinMode = Enum.LineJoinMode.Round
    if mode then s.ApplyStrokeMode = mode end
end
local function addPad(parent, px, py)
    local p = Instance.new("UIPadding", parent)
    p.PaddingLeft = UDim.new(0, px); p.PaddingRight = UDim.new(0, px)
    p.PaddingTop = UDim.new(0, py); p.PaddingBottom = UDim.new(0, py)
end
local function addStudOverlay(parent)
    local ov = Instance.new("ImageLabel", parent)
    ov.Name = "StudTexture"; ov.Size = UDim2.fromScale(1, 1); ov.BackgroundTransparency = 1
    ov.Image = "rbxassetid://6372755229"; ov.ImageTransparency = 0.85
    ov.ScaleType = Enum.ScaleType.Tile; ov.TileSize = UDim2.fromOffset(22, 22); ov.ZIndex = parent.ZIndex
end
local function addGloss(parent)
    local gl = Instance.new("Frame", parent)
    gl.Name = "TopGloss"; gl.Size = UDim2.fromScale(1, 0.28); gl.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    gl.BackgroundTransparency = 0.82; gl.BorderSizePixel = 0; gl.ZIndex = parent.ZIndex; addCorner(gl, 5)
end
local function addShine(parent)
    local sh = Instance.new("Frame", parent)
    sh.Name = "ShineSweep"; sh.Position = UDim2.fromScale(-0.6, 0); sh.Size = UDim2.fromScale(0.32, 1.4)
    sh.AnchorPoint = Vector2.new(0, 0.15); sh.Rotation = 18; sh.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    sh.BackgroundTransparency = 0.65; sh.BorderSizePixel = 0; sh.ZIndex = parent.ZIndex + 1
    local g = Instance.new("UIGradient", sh)
    g.Transparency = NumberSequence.new({{ NumberSequenceKeypoint.new(0, 1), NumberSequenceKeypoint.new(0.5, 0.35), NumberSequenceKeypoint.new(1, 1) }})
end
local function addGrad(parent, topCol, botCol, isRainbow)
    local g = Instance.new("UIGradient", parent)
    if isRainbow then
        g.Rotation = 12
        g.Color = ColorSequence.new({{
            ColorSequenceKeypoint.new(0.00, Color3.fromRGB(255, 42, 128)),
            ColorSequenceKeypoint.new(0.20, Color3.fromRGB(124, 58, 237)),
            ColorSequenceKeypoint.new(0.40, Color3.fromRGB(37, 99, 235)),
            ColorSequenceKeypoint.new(0.60, Color3.fromRGB(0, 236, 255)),
            ColorSequenceKeypoint.new(0.80, Color3.fromRGB(52, 245, 76)),
            ColorSequenceKeypoint.new(1.00, Color3.fromRGB(255, 224, 36)),
        }})
    else
        g.Rotation = 90; g.Color = ColorSequence.new(topCol, botCol)
    end
end
local function makeEl(cls, name, parent, x, y, w, h, z)
    local el = Instance.new(cls)
    el.Name = name; el.Position = UDim2.fromScale(x, y); el.Size = UDim2.fromScale(w, h)
    el.BorderSizePixel = 0; el.ZIndex = z; el.Parent = parent
    return el
end

"#,
        title = spec.title, w = sheet_w, h = sheet_h,
        tot = stats.total_nodes + spec.cards.len(), nst = stats.nested_nodes + spec.cards.len(),
        md = stats.max_depth, scr = stats.scroll_frames + if spec.cards.is_empty() { 0 } else { 1 },
        gui_name = luau_str(&spec.title),
        root_bg = luau_c3(&spec.theme.outer_bg, "#111318"),
        root_trans = if matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald") { "1" } else { "0" },
        aspect = aspect,
    ));

    // Chrome Header, TabBar, Responsive UIGridLayout Cards, Footer
    let pad = spec.padding.clamp(6, 48) as f32;
    let gap = spec.gap.clamp(2, 32) as f32;
    let gy0 = grid_start_y(spec) as f32;

    if let Some(ref hdr) = spec.header {
        out.push_str(&format!(
            "do\n  local h = makeEl(\"Frame\", \"HeaderBar\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5)\n  h.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  addCorner(h, 6); addStroke(h, {}, 3, Enum.ApplyStrokeMode.Border)\n  addGrad(h, {}, {}, false)\n  local t = makeEl(\"TextLabel\", \"Title\", h, 0.02, 0.14, 0.50, 0.72, 6)\n  t.BackgroundTransparency = 1; t.Text = {}; t.Font = Enum.Font.FredokaOne; t.TextColor3 = Color3.fromRGB(255,255,255); t.TextScaled = true; t.TextXAlignment = Enum.TextXAlignment.Left\n  addStroke(t, Color3.fromRGB(8,10,16), 2)\nend\n",
            pad / sw, pad / sh, (sw - pad * 2.0) / sw, 64.0 / sh,
            luau_c3(&spec.theme.outer_border_hi, "#ffd43b"),
            luau_c3(&hdr.bg_top, &spec.theme.card_bg_top), luau_c3(&hdr.bg_bot, &spec.theme.card_bg_bot),
            luau_str(&hdr.title),
        ));
    }

    if let Some(ref tb) = spec.tab_bar {
        if !tb.tabs.is_empty() {
            let ty = pad + if spec.header.is_some() { 64.0 + gap } else { 0.0 };
            out.push_str(&format!(
                "do\n  local bar = makeEl(\"Frame\", \"TabBar\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5)\n  bar.BackgroundTransparency = 1\n  local hl = Instance.new(\"UIListLayout\", bar); hl.FillDirection = Enum.FillDirection.Horizontal; hl.Padding = UDim.new(0, 6)\n",
                pad / sw, ty / sh, (sw - pad * 2.0) / sw, 44.0 / sh
            ));
            let w_each = 1.0 / tb.tabs.len() as f32;
            for (i, label) in tb.tabs.iter().enumerate() {
                out.push_str(&format!(
                    "  local tb = makeEl(\"TextButton\", \"tab_{}\", bar, 0, 0, {:.4}, 1, 6)\n  tb.Text = {}; tb.Font = Enum.Font.FredokaOne; tb.TextColor3 = Color3.fromRGB(255,255,255); tb.TextScaled = true; tb.AutoButtonColor = false; tb.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  addCorner(tb, 6); addStroke(tb, {}, 2, Enum.ApplyStrokeMode.Border); addGrad(tb, {}, {}, false)\n",
                    i + 1, (w_each - 0.008).max(0.08), luau_str(label),
                    luau_c3(if i == tb.active { &spec.theme.outer_border_hi } else { &spec.theme.card_border }, "#4cc0ff"),
                    luau_c3(if i == tb.active { &spec.theme.outer_border_hi } else { &spec.theme.card_bg_top }, "#167ad0"),
                    luau_c3(if i == tb.active { &spec.theme.outer_border } else { &spec.theme.card_bg_bot }, "#084b96"),
                ));
            }
            out.push_str("end\n");
        }
    }

    if !spec.cards.is_empty() {
        let cols = spec.cols.clamp(1, 12);
        let foot_h = if spec.footer.is_some() { 96.0 + gap } else { 0.0 };
        let grid_h = (sh - gy0 - pad - foot_h).max(120.0);
        let cell_xs = (1.0 / cols as f32) - 0.012;
        out.push_str(&format!(
            "do\n  local grid = makeEl(\"ScrollingFrame\", \"CardGrid\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5)\n  grid.BackgroundTransparency = 1; grid.AutomaticCanvasSize = Enum.AutomaticSize.Y; grid.ScrollBarThickness = 6\n  local gl = Instance.new(\"UIGridLayout\", grid)\n  gl.CellSize = UDim2.fromScale({:.4}, {:.4}); gl.CellPadding = UDim2.fromOffset({}, {})\n",
            pad / sw, gy0 / sh, (sw - pad * 2.0) / sw, grid_h / sh,
            cell_xs.max(0.10), (spec.cell_h as f32 / grid_h).clamp(0.18, 0.96),
            spec.gap, spec.gap
        ));
        for (idx, card) in spec.cards.iter().enumerate() {
            let brd = card.rarity.as_deref().unwrap_or(&spec.theme.card_border);
            let pkey = card.preset.as_deref().unwrap_or("");
            let live_rbx = asset_map.get(pkey).map(|s| s.as_str()).unwrap_or("");
            out.push_str(&format!(
                "  do\n    local c = makeEl(\"Frame\", \"card_{:02}\", grid, 0, 0, 1, 1, 6)\n    c.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(c, 8)\n    addStroke(c, {}, 2, Enum.ApplyStrokeMode.Border); addGrad(c, {}, {}, false)\n    local ic = makeEl(\"ImageLabel\", \"Icon\", c, 0.08, 0.14, 0.84, 0.78, 7)\n    ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit; ic.Image = {}; ic:SetAttribute(\"MeshForgePreset\", {})\n    local b = makeEl(\"TextLabel\", \"Badge\", c, 0.06, 0.04, 0.65, 0.22, 8)\n    b.BackgroundTransparency = 1; b.Text = {}; b.Font = Enum.Font.FredokaOne; b.TextColor3 = {}; b.TextScaled = true; b.TextXAlignment = Enum.TextXAlignment.Left; addStroke(b, Color3.fromRGB(8,10,16), 2)\n  end\n",
                idx + 1, luau_c3(brd, "#4cc0ff"),
                luau_c3(&spec.theme.card_bg_top, "#167ad0"), luau_c3(&spec.theme.card_bg_bot, "#084b96"),
                luau_str(live_rbx), luau_str(pkey), luau_str(&card.badge), luau_c3(&spec.theme.badge_fg, "#ffffff"),
            ));
        }
        out.push_str("end\n");
    }

    // Emit true nested freeform layer tree!
    for &ri in &roots {
        emit_luau_node(&mut out, spec, &nodes, ri, "root", (0.0, 0.0, sw, sh), asset_map, "");
    }

    out.push_str("\nlocal animator = Instance.new(\"LocalScript\")\nanimator.Name = \"UIAnimator\"\nanimator.Source = [[\n");
    out.push_str(UI_ANIMATOR_LUAU);
    out.push_str("]]\nanimator.Parent = gui\n\npcall(function() ChangeHistoryService:SetWaypoint(\"After MeshForge UI Transform\") end)\nprint(\"[MeshForge Transformer] Built responsive animated UI -> StarterGui.\" .. GUI_NAME)\n");
    out
}

fn emit_rbxmx_node(
    out: &mut String,
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    ni: usize,
    parent_rect: (f32, f32, f32, f32),
    indent: &str,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    let cls = match l.kind.as_str() {
        "panel" if l.id.to_lowercase().contains("search") => "TextBox",
        "panel" if node.is_scroll => "ScrollingFrame",
        "button" => "TextButton",
        "text" | "badge" => "TextLabel",
        "icon3d" | "image" => "ImageLabel",
        _ => "Frame",
    };
    let (px, py, pw, ph) = parent_rect;
    let xs = (l.x as f32 - px) / pw.max(1.0);
    let ys = (l.y as f32 - py) / ph.max(1.0);
    let ws = l.w as f32 / pw.max(1.0);
    let hs = l.h as f32 / ph.max(1.0);
    let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
    let brd = if l.border.is_empty() { &spec.theme.card_border } else { &l.border };
    let fg = if l.fg.is_empty() { "#ffffff" } else { &l.fg };
    let rad = if l.radius_px > 0 { l.radius_px } else { 4 };
    let stroke = if l.stroke_px > 0 { l.stroke_px } else { 3 };
    let bg_trans = if matches!(l.kind.as_str(), "text" | "icon3d" | "image") { 1.0 } else { 0.0 };
    let text_prop = if matches!(cls, "TextButton" | "TextLabel" | "TextBox") {
        format!("<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3><bool name=\"TextScaled\">true</bool>", xml_esc(&l.text), rbx_xml_c3(fg, "#ffffff"))
    } else {
        String::new()
    };

    out.push_str(&format!(
        "{ind}<Item class=\"{cls}\"><Properties>\
         <string name=\"Name\">{name}</string>\
         <UDim2 name=\"Position\">{pos}</UDim2>\
         <UDim2 name=\"Size\">{sz}</UDim2>\
         <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
         <float name=\"BackgroundTransparency\">{bt}</float>\
         <int name=\"BorderSizePixel\">0</int>\
         <int name=\"ZIndex\">{z}</int>{tp}</Properties>\n",
        ind = indent, cls = cls, name = xml_esc(&safe_ident(&l.id, node.layer_idx)),
        pos = rbx_scale_udim2(xs, ys), sz = rbx_scale_udim2(ws, hs),
        bg = rbx_xml_c3(bg, "#167ad0"), bt = bg_trans,
        z = node.depth * 10 + (node.layer_idx % 20), tp = text_prop,
    ));
    if matches!(l.kind.as_str(), "panel" | "button" | "badge") {
        out.push_str(&format!(
            "{ind}  <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0</S><O>{rad}</O></UDim></Properties></Item>\n\
             {ind}  <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{stroke}</float></Properties></Item>\n",
            ind = indent, rad = rad, bc = rbx_xml_c3(brd, "#140b06"), stroke = stroke
        ));
    }
    let child_ind = format!("{}  ", indent);
    for &ci in &node.children {
        emit_rbxmx_node(out, spec, nodes, ci, (l.x as f32, l.y as f32, l.w as f32, l.h as f32), &child_ind);
    }
    out.push_str(&format!("{}</Item>\n", indent));
}

pub(super) fn build_roblox_ui_rbxmx_animated(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let (nodes, roots, _) = build_spatial_tree(&spec.layers);
    let mut children = String::new();

    for &ri in &roots {
        emit_rbxmx_node(&mut children, spec, &nodes, ri, (0.0, 0.0, sw, sh), "      ");
    }

    format!(
        "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties>\
         <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">true</bool></Properties>\n\
         <Item class=\"CanvasGroup\"><Properties>\
         <string name=\"Name\">RootCanvas</string>\
         <Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2>\
         <UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2>\
         <UDim2 name=\"Size\"><XS>0.80</XS><XO>0</XO><YS>0.85</YS><YO>0</YO></UDim2>\
         <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
         <float name=\"BackgroundTransparency\">{rt}</float>\
         <int name=\"BorderSizePixel\">0</int></Properties>\n\
         <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{aspect:.4}</float></Properties></Item>\n\
         <Item class=\"UISizeConstraint\"><Properties><Vector2 name=\"MinSize\"><X>340</X><Y>220</Y></Vector2><Vector2 name=\"MaxSize\"><X>1260</X><Y>840</Y></Vector2></Properties></Item>\n\
         <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0</S><O>10</O></UDim></Properties></Item>\n\
{children}    </Item>\n\
         <Item class=\"LocalScript\"><Properties>\
         <string name=\"Name\">UIAnimator</string>\
         <ProtectedString name=\"Source\"><![CDATA[{anim}]]></ProtectedString></Properties></Item>\n\
  </Item>\n</roblox>\n",
        title = xml_esc(&spec.title),
        bg = rbx_xml_c3(&spec.theme.outer_bg, "#111318"),
        rt = if matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald") { 1.0 } else { 0.0 },
        aspect = aspect,
        children = children,
        anim = UI_ANIMATOR_LUAU,
    )
}
