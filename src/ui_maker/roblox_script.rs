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

fn clean_comment(s: &str) -> String {
    s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

fn is_modal_ui(spec: &UiGridSpec) -> bool {
    let t = spec.title.to_lowercase();
    if t.contains("hud") && !t.contains("shop") && !t.contains("store") && !t.contains("armory") {
        return false;
    }
    true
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
    let z = node.layer_idx + 1;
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
            let seamless_hdr = l.id == "store_header" && l.stroke_px == 0;
            if seamless_hdr {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z}); {var}.BackgroundTransparency = 1\n",
                    ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var, xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                ));
            } else {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"{cls}\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z}); {var}.BackgroundColor3 = Color3.fromRGB(255,255,255)\n\
                     {ind}addCorner({var}, {rad}); addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, {rb})\n",
                    ind = sub_ind, var = var, cls = cls, nm = luau_str(&lname), p = parent_var,
                    xs = xs, ys = ys, ws = ws, hs = hs, z = z, rad = rad,
                    brd = luau_c3(&l.border, &spec.theme.card_border), stroke = stroke,
                    top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                    rb = if is_rb { "true" } else { "false" },
                ));
            }
            if node.is_scroll {
                out.push_str(&format!(
                    "{ind}{var}.CanvasSize = UDim2.fromScale(0, 0)\n\
                     {ind}{var}.AutomaticCanvasSize = Enum.AutomaticSize.Y\n\
                     {ind}{var}.ScrollBarThickness = 6\n\
                     {ind}{var}.ScrollBarImageColor3 = {brd}\n\
                     {ind}{var}.ClipsDescendants = true\n",
                    ind = sub_ind, var = var, brd = luau_c3(&l.border, "#58f52c")
                ));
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
            if l.id.starts_with("hotbar_slot_") {
                out.push_str(&format!("{ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1\n", ind = sub_ind, var = var));
            }
            if l.id.starts_with("card_") || l.id == "store_modal_frame" || l.id.starts_with("hotbar_slot_") {
                out.push_str(&format!("{ind}addInnerRim({var}, {rad})\n", ind = sub_ind, var = var, rad = rad));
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
                "{ind}mkBtn({nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {top}, {bot}, {brd}, {rad}, {stroke}, {rb}, {pat}, {an})\n",
                ind = sub_ind, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                txt = luau_str(&l.text), top = luau_c3(&l.bg_top, "#ffe033"), bot = luau_c3(&l.bg_bot, "#ef8608"),
                brd = luau_c3(&l.border, "#140b06"), rad = rad, stroke = stroke,
                rb = if is_rb { "true" } else { "false" }, pat = luau_str(&l.pattern), an = luau_str(&l.anim),
            ));
        }
        "bar" => {
            let pct = l.value.clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}mkBar({nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z}, {pct:.3}, {acc}, {brd}, {rad}, {txt}, {fg})\n",
                ind = sub_ind, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, pct = pct,
                acc = luau_c3(&l.accent, "#22d3ee"), brd = luau_c3(&l.border, "#334155"),
                rad = rad, txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
            ));
        }
        "radial" => {
            let pct = l.value.clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(18, 28, 44)\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"radial\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1\n\
                 {ind}addCorner({var}, 999); addStroke({var}, {brd}, 3, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local rc = makeEl(\"Frame\", \"RightClip\", {var}, 0.5, 0, 0.5, 1, {z2}); rc.BackgroundTransparency = 1; rc.ClipsDescendants = true\n\
                 {ind}local rf = makeEl(\"Frame\", \"Fill\", rc, -1, 0, 2, 1, {z2}); rf.BackgroundColor3 = {acc}; addCorner(rf, 999)\n\
                 {ind}local rg = Instance.new(\"UIGradient\", rf); rg.Transparency = NumberSequence.new({{ NumberSequenceKeypoint.new(0, 1), NumberSequenceKeypoint.new(0.499, 1), NumberSequenceKeypoint.new(0.5, 0), NumberSequenceKeypoint.new(1, 0) }})\n\
                 {ind}local lc = makeEl(\"Frame\", \"LeftClip\", {var}, 0, 0, 0.5, 1, {z2}); lc.BackgroundTransparency = 1; lc.ClipsDescendants = true\n\
                 {ind}local lf = makeEl(\"Frame\", \"Fill\", lc, 0, 0, 2, 1, {z2}); lf.BackgroundColor3 = {acc}; addCorner(lf, 999)\n\
                 {ind}local lg = Instance.new(\"UIGradient\", lf); lg.Transparency = NumberSequence.new({{ NumberSequenceKeypoint.new(0, 0), NumberSequenceKeypoint.new(0.499, 0), NumberSequenceKeypoint.new(0.5, 1), NumberSequenceKeypoint.new(1, 1) }})\n\
                 {ind}local hole = makeEl(\"Frame\", \"CenterMask\", {var}, 0.16, 0.16, 0.68, 0.68, {z3}); hole.BackgroundColor3 = Color3.fromRGB(18, 28, 44); addCorner(hole, 999)\n\
                 {ind}local lb = makeEl(\"TextLabel\", \"Label\", hole, 0.08, 0.22, 0.84, 0.56, {z4})\n\
                 {ind}lb.BackgroundTransparency = 1; lb.Text = {txt}; lb.Font = Enum.Font.FredokaOne; lb.TextColor3 = {fg}; lb.TextScaled = true\n\
                 {ind}addStroke(lb, Color3.fromRGB(8,10,16), 2)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, z4 = z + 3,
                pct = pct, brd = luau_c3(&l.border, "#334155"), acc = luau_c3(&l.accent, "#22d3ee"),
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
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
            let al = match l.align.to_lowercase().as_str() {
                "right" => "Right",
                "center" => "Center",
                _ if is_badge => "Center",
                _ => "Left",
            };
            out.push_str(&format!(
                "{ind}mkTxt({nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {fg}, {outc}, Enum.TextXAlignment.{al}, {ib}, {top}, {bot}, {rad}, {an})\n",
                ind = sub_ind, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
                outc = luau_c3(&l.accent, "#140b06"), al = al,
                ib = if is_badge { "true" } else { "false" },
                top = luau_c3(&l.bg_top, "#0ea5e9"), bot = luau_c3(&l.bg_bot, "#0369a1"),
                rad = rad, an = luau_str(&l.anim),
            ));
        }
        "icon3d" | "image" => {
            let preset_name = l.preset.as_deref().unwrap_or("icon");
            let icon_file = format!("icons/layer_{:02}_{}.png", node.layer_idx + 1, lname);
            let live_rbx = asset_map.get(&l.id).or_else(|| asset_map.get(preset_name)).map(|s| s.as_str()).unwrap_or("");
            let fallback_col = if preset_name.contains("clover") { "Color3.fromRGB(72, 245, 38)" } else if preset_name.contains("basket") { "Color3.fromRGB(239, 32, 44)" } else { "Color3.fromRGB(56, 189, 248)" };
            out.push_str(&format!(
                "{ind}mkImg({nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z}, {pr}, {icf}, {img}, {fc}, {an})\n",
                ind = sub_ind, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                pr = luau_str(preset_name), icf = luau_str(&icon_file), img = luau_str(live_rbx),
                fc = fallback_col, an = luau_str(&l.anim),
            ));
        }
        "slot" => {
            let preset_name = l.preset.as_deref().unwrap_or("");
            let live_rbx = asset_map.get(&l.id).or_else(|| asset_map.get(preset_name)).map(|s| s.as_str()).unwrap_or("");
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255); {var}:SetAttribute(\"MFKind\", \"slot\")\n\
                 {ind}addCorner({var}, {rad}); addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, false)\n\
                 {ind}local ic = makeEl(\"ImageLabel\", \"Icon\", {var}, 0.10, 0.10, 0.80, 0.80, {z2})\n\
                 {ind}ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit; ic.Image = {img}; ic:SetAttribute(\"MeshForgePreset\", {pr})\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1, rad = rad, stroke = stroke,
                brd = luau_c3(&l.border, &spec.theme.card_border),
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                img = luau_str(live_rbx), pr = luau_str(preset_name),
            ));
            if !l.text.is_empty() || !l.sub_text.is_empty() {
                let badge_txt = if !l.sub_text.is_empty() { &l.sub_text } else { &l.text };
                out.push_str(&format!(
                    "{ind}local qty = makeEl(\"TextLabel\", \"Qty\", {var}, 0.45, 0.68, 0.50, 0.28, {z3})\n\
                     {ind}qty.BackgroundTransparency = 1; qty.Text = {txt}; qty.Font = Enum.Font.FredokaOne; qty.TextColor3 = {fg}; qty.TextScaled = true; qty.TextXAlignment = Enum.TextXAlignment.Right\n\
                     {ind}addStroke(qty, Color3.fromRGB(8,10,16), 1.6)\n",
                    ind = sub_ind, var = var, z3 = z + 2, txt = luau_str(badge_txt), fg = luau_c3(&l.fg, "#ffffff"),
                ));
            }
        }
        "input" => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextBox\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.PlaceholderText = {txt}; {var}.Text = \"\"\n\
                 {ind}{var}.Font = Enum.Font.FredokaOne; {var}.TextColor3 = {fg}; {var}.PlaceholderColor3 = Color3.fromRGB(148,163,184)\n\
                 {ind}{var}.TextScaled = true; {var}.TextXAlignment = Enum.TextXAlignment.Left; {var}.ClearTextOnFocus = false\n\
                 {ind}addCorner({var}, {rad}); addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border); addPad({var}, 8, 4)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, rad = rad, stroke = stroke,
                bg = luau_c3(&l.bg_top, "#0f172a"), txt = luau_str(&l.text),
                fg = luau_c3(&l.fg, "#f8fafc"), brd = luau_c3(&l.border, "#38bdf8"),
            ));
        }
        "toggle" => {
            let checked = l.value >= 0.5;
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.BackgroundColor3 = {bg}\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"toggle\"); {var}:SetAttribute(\"Checked\", {chk})\n\
                 {ind}addCorner({var}, 999); addStroke({var}, {brd}, 2, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local kn = makeEl(\"Frame\", \"Knob\", {var}, {kx}, 0.12, 0.42, 0.76, {z2})\n\
                 {ind}kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 999)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1,
                bg = if checked { luau_c3(&l.accent, "#22c55e") } else { luau_c3(&l.bg_top, "#334155") },
                chk = if checked { "true" } else { "false" },
                brd = luau_c3(&l.border, "#1e293b"),
                kx = if checked { "0.52" } else { "0.06" },
            ));
        }
        "slider" => {
            let pct = l.value.clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}:SetAttribute(\"MFKind\", \"slider\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                 {ind}addCorner({var}, 999); addStroke({var}, {brd}, 2, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local fl = makeEl(\"Frame\", \"Fill\", {var}, 0, 0, {pct:.3}, 1, {z2}); fl.BackgroundColor3 = {acc}; addCorner(fl, 999)\n\
                 {ind}local kn = makeEl(\"Frame\", \"Knob\", {var}, {pct:.3}, 0.5, 0.08, 1.4, {z3}); kn.AnchorPoint = Vector2.new(0.5, 0.5); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 999)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2,
                bg = luau_c3(&l.bg_top, "#1e293b"), pct = pct,
                brd = luau_c3(&l.border, "#475569"), acc = luau_c3(&l.accent, "#38bdf8"),
            ));
        }
        "tooltip" | "dialogue" => {
            let title_t = if !l.sub_text.is_empty() { &l.sub_text } else { &l.id };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255,255,255); {var}:SetAttribute(\"MFKind\", {kd})\n\
                 {ind}addCorner({var}, {rad}); addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, false)\n\
                 {ind}local hd = makeEl(\"TextLabel\", \"Speaker\", {var}, 0.05, 0.08, 0.90, 0.28, {z2})\n\
                 {ind}hd.BackgroundTransparency = 1; hd.Text = {tt}; hd.Font = Enum.Font.FredokaOne; hd.TextColor3 = {acc}; hd.TextScaled = true; hd.TextXAlignment = Enum.TextXAlignment.Left\n\
                 {ind}local bd = makeEl(\"TextLabel\", \"Body\", {var}, 0.05, 0.38, 0.90, 0.54, {z2})\n\
                 {ind}bd.BackgroundTransparency = 1; bd.Text = {txt}; bd.Font = Enum.Font.GothamMedium; bd.TextColor3 = {fg}; bd.TextScaled = true; bd.TextWrapped = true; bd.TextXAlignment = Enum.TextXAlignment.Left\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1, kd = luau_str(&l.kind),
                rad = rad, stroke = stroke, brd = luau_c3(&l.border, "#38bdf8"),
                top = luau_c3(&l.bg_top, "#0f172a"), bot = luau_c3(&l.bg_bot, "#020617"),
                tt = luau_str(title_t), acc = luau_c3(&l.accent, "#ffd43b"),
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#f1f5f9"),
            ));
        }
        "minimap" => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.ClipsDescendants = true; {var}:SetAttribute(\"MFKind\", \"minimap\")\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1\n\
                 {ind}addCorner({var}, 999); addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local dot = makeEl(\"Frame\", \"PlayerDot\", {var}, 0.5, 0.5, 0.14, 0.14, {z2}); dot.AnchorPoint = Vector2.new(0.5, 0.5); dot.BackgroundColor3 = {acc}; addCorner(dot, 999)\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1,
                bg = luau_c3(&l.bg_top, "#081420"), brd = luau_c3(&l.border, "#38bdf8"),
                stroke = stroke, acc = luau_c3(&l.accent, "#22c55e"),
            ));
        }
        "skill_node" => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.BackgroundColor3 = Color3.fromRGB(255,255,255)\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"skill_node\"); {var}:SetAttribute(\"State\", {st})\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1\n\
                 {ind}addCorner({var}, 999); addStroke({var}, {brd}, {stroke}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, false)\n\
                 {ind}local sl = makeEl(\"TextLabel\", \"Label\", {var}, 0.12, 0.22, 0.76, 0.56, {z2}); sl.BackgroundTransparency = 1; sl.Text = {txt}; sl.Font = Enum.Font.FredokaOne; sl.TextColor3 = {fg}; sl.TextScaled = true\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z, z2 = z + 1,
                st = luau_str(&l.state), brd = luau_c3(&l.border, "#ffd43b"), stroke = stroke,
                top = luau_c3(&l.bg_top, "#1e293b"), bot = luau_c3(&l.bg_bot, "#0f172a"),
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
            ));
        }
        "icon2d" => {
            let ic_name = if !l.icon.is_empty() { &l.icon } else { &l.text };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextLabel\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundTransparency = 1; {var}.Text = {txt}; {var}.Font = Enum.Font.FredokaOne; {var}.TextColor3 = {fg}; {var}.TextScaled = true\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"icon2d\"); {var}:SetAttribute(\"IconName\", {icn})\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                txt = luau_str(if l.text.is_empty() { ic_name } else { &l.text }),
                fg = luau_c3(&l.fg, "#ffffff"), icn = luau_str(ic_name),
            ));
        }
        _ => {
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {xs:.5}, {ys:.5}, {ws:.5}, {hs:.5}, {z})\n\
                 {ind}{var}.BackgroundColor3 = {bg}; addCorner({var}, {rad})\n",
                ind = sub_ind, var = var, nm = luau_str(&lname), p = parent_var,
                xs = xs, ys = ys, ws = ws, hs = hs, z = z,
                bg = luau_c3(&l.bg_top, &spec.theme.card_bg_top), rad = rad,
            ));
        }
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
gui:SetAttribute("IsModal", {is_modal})
gui.Parent = StarterGui

local root = Instance.new("{root_cls}")
root.Name = "RootCanvas"
root.AnchorPoint = Vector2.new(0.5, 0.5)
root.Position = UDim2.fromScale(0.5, 0.5)
root.Size = UDim2.fromScale({root_w}, {root_h})
root.BackgroundColor3 = {root_bg}
root.BackgroundTransparency = {root_trans}
root.BorderSizePixel = 0
root.Parent = gui

Instance.new("UIAspectRatioConstraint", root).AspectRatio = {aspect:.4}
local sizeLim = Instance.new("UISizeConstraint", root)
sizeLim.MinSize = Vector2.new(340, 220)
sizeLim.MaxSize = Vector2.new(1600, 900)
Instance.new("UICorner", root).CornerRadius = UDim.new(0, 10)

local InsertService = game:GetService("InsertService")
local _imgCache = {{}}
local function resolveImg(raw)
    if not raw or raw == "" then return "" end
    if _imgCache[raw] then return _imgCache[raw] end
    if string.sub(raw, 1, 6) == "decal:" then
        local id = tonumber(string.sub(raw, 7))
        if id then
            local ok, m = pcall(function() return InsertService:LoadAsset(id) end)
            if ok and m then
                local d = m:FindFirstChildOfClass("Decal")
                local tex = d and d.Texture or ""
                m:Destroy()
                _imgCache[raw] = tex
                return tex
            end
        end
        return ""
    end
    if string.match(raw, "^%d+$") then
        local u = "rbxassetid://" .. raw
        _imgCache[raw] = u
        return u
    end
    _imgCache[raw] = raw
    return raw
end

local function addCorner(parent, px)
    if px and px > 0 then
        Instance.new("UICorner", parent).CornerRadius = px >= 99 and UDim.new(0.5, 0) or UDim.new(0, px)
    end
end
local function addInnerRim(parent, rad)
    local rim = Instance.new("Frame", parent)
    rim.Name = "InnerRim"; rim.AnchorPoint = Vector2.new(0.5, 0.5); rim.Position = UDim2.fromScale(0.5, 0.5)
    rim.Size = UDim2.new(1, -5, 1, -5); rim.BackgroundTransparency = 1; rim.BorderSizePixel = 0; rim.ZIndex = parent.ZIndex + 1
    addCorner(rim, math.max(2, (rad or 6) - 2))
    local st = Instance.new("UIStroke", rim)
    st.Color = Color3.fromRGB(255, 255, 255); st.Thickness = 2.2; st.Transparency = 0.12; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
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
    ov.Image = "rbxassetid://6372755229"; ov.ImageTransparency = 0.84
    ov.ScaleType = Enum.ScaleType.Tile; ov.TileSize = UDim2.fromOffset(24, 24); ov.ZIndex = parent.ZIndex
end
local function addWatermark(parent, name, url, z)
    local u = resolveImg(url)
    if u == "" then return end
    local wm = Instance.new("ImageLabel", parent)
    wm.Name = name; wm.Position = UDim2.fromScale(-0.02, 0.34); wm.Size = UDim2.fromScale(0.30, 0.78)
    wm.BackgroundTransparency = 1; wm.ScaleType = Enum.ScaleType.Fit; wm.Image = u
    wm.ImageTransparency = 0.52; wm.ImageColor3 = Color3.fromRGB(15, 15, 25); wm.Rotation = -12; wm.ZIndex = z
    Instance.new("UIAspectRatioConstraint", wm).AspectRatio = 1
end
local function addGloss(parent)
    local gl = Instance.new("Frame", parent)
    gl.Name = "TopGloss"; gl.Size = UDim2.fromScale(1, 0.30); gl.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    gl.BackgroundTransparency = 0.80; gl.BorderSizePixel = 0; gl.ZIndex = parent.ZIndex + 1; addCorner(gl, 5)
end
local function addShine(parent)
    local sh = Instance.new("Frame", parent)
    sh.Name = "ShineSweep"; sh.Position = UDim2.fromScale(-0.6, 0); sh.Size = UDim2.fromScale(0.32, 1.4)
    sh.AnchorPoint = Vector2.new(0, 0.15); sh.Rotation = 18; sh.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    sh.BackgroundTransparency = 0.62; sh.BorderSizePixel = 0; sh.ZIndex = parent.ZIndex + 1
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
local function mkBtn(nm, p, x, y, w, h, z, txt, c1, c2, brd, rad, sw, rb, pat, an)
    local b = makeEl("TextButton", nm, p, x, y, w, h, z)
    b.BackgroundColor3 = Color3.fromRGB(255,255,255); b.AutoButtonColor = false; b.ClipsDescendants = true; b.Text = ""
    addCorner(b, rad); addStroke(b, brd, sw, Enum.ApplyStrokeMode.Border); addGrad(b, c1, c2, rb)
    if pat == "studs" then addStudOverlay(b) end
    addGloss(b); addShine(b); addInnerRim(b, rad)
    local l = makeEl("TextLabel", "Label", b, 0.06, 0.12, 0.88, 0.76, z + 3)
    l.BackgroundTransparency = 1; l.Text = txt; l.Font = Enum.Font.FredokaOne; l.TextColor3 = Color3.fromRGB(255,255,255); l.TextScaled = true
    addStroke(l, Color3.fromRGB(11,18,32), 2.5)
    if an ~= "" then b:SetAttribute("Anim", an) end
    return b
end
local function mkTxt(nm, p, x, y, w, h, z, txt, fg, outc, al, isB, c1, c2, rad, an)
    local t = makeEl("TextLabel", nm, p, x, y, w, h, z)
    t.BackgroundTransparency = isB and 0 or 1; t.Text = txt; t.Font = Enum.Font.FredokaOne
    t.TextColor3 = fg; t.TextScaled = true; t.TextXAlignment = al
    addStroke(t, outc, 2.4)
    if isB then t.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(t, rad); addGrad(t, c1, c2, false) end
    if an ~= "" then t:SetAttribute("Anim", an) end
    return t
end
local function mkImg(nm, p, x, y, w, h, z, pr, icf, rawUrl, fc, an)
    local im = makeEl("ImageLabel", nm, p, x, y, w, h, z)
    im.BackgroundTransparency = 1; im.ScaleType = Enum.ScaleType.Fit
    Instance.new("UIAspectRatioConstraint", im).AspectRatio = 1
    im:SetAttribute("MeshForgePreset", pr); im:SetAttribute("MeshForgeIconFile", icf)
    local u = resolveImg(rawUrl)
    im.Image = u
    if u == "" then
        local dot = makeEl("Frame", "IconPlaceholder", im, 0.14, 0.14, 0.72, 0.72, z)
        dot.BackgroundColor3 = fc; addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
    end
    if an ~= "" then im:SetAttribute("Anim", an) end
    return im
end
local function mkBar(nm, p, x, y, w, h, z, pct, acc, brd, rad, txt, fg)
    local b = makeEl("Frame", nm, p, x, y, w, h, z)
    b.BackgroundColor3 = Color3.fromRGB(22, 30, 46); b.ClipsDescendants = true
    b:SetAttribute("MFKind", "bar"); b:SetAttribute("Value", pct)
    addCorner(b, rad); addStroke(b, brd, 3, Enum.ApplyStrokeMode.Border); addInnerRim(b, rad)
    local fl = makeEl("Frame", "Fill", b, 0, 0, pct, 1, z + 1)
    fl.BackgroundColor3 = acc; addCorner(fl, rad); addGloss(fl)
    if txt ~= "" then
        local lb = makeEl("TextLabel", "Label", b, 0.04, 0.1, 0.92, 0.8, z + 2)
        lb.BackgroundTransparency = 1; lb.Text = txt; lb.Font = Enum.Font.FredokaOne; lb.TextColor3 = fg; lb.TextScaled = true; lb.TextXAlignment = Enum.TextXAlignment.Left
        addStroke(lb, Color3.fromRGB(10,12,18), 1.6)
    end
    return b
end
{asset_attrs}
"#,
        title = clean_comment(&spec.title), w = sheet_w, h = sheet_h,
        tot = stats.total_nodes + spec.cards.len(), nst = stats.nested_nodes + spec.cards.len(),
        md = stats.max_depth, scr = stats.scroll_frames + if spec.cards.is_empty() { 0 } else { 1 },
        gui_name = luau_str(&spec.title),
        is_modal = if is_modal_ui(spec) { "true" } else { "false" },
        root_cls = if spec.layers.iter().any(|l| l.id.starts_with("hotbar_slot_")) { "Frame" } else { "CanvasGroup" },
        root_w = if !is_modal_ui(spec) || spec.layers.iter().any(|l| l.id.starts_with("hotbar_slot_")) { "0.94" } else { "0.80" },
        root_h = if !is_modal_ui(spec) || spec.layers.iter().any(|l| l.id.starts_with("hotbar_slot_")) { "0.94" } else { "0.85" },
        root_bg = luau_c3(&spec.theme.outer_bg, "#111318"),
        root_trans = if !is_modal_ui(spec) || matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald") { "1" } else { "0" },
        aspect = aspect,
        asset_attrs = {
            let mut s = String::new();
            let mut keys: Vec<&String> = asset_map.keys().collect();
            keys.sort();
            for k in keys {
                if let Some(v) = asset_map.get(k) {
                    s.push_str(&format!("gui:SetAttribute(\"Asset_{}\", resolveImg({}))\n", safe_ident(k, 0), luau_str(v)));
                }
            }
            s
        },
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
            "do\n  local grid = makeEl(\"ScrollingFrame\", \"CardGrid\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5)\n  grid.BackgroundTransparency = 1; grid.CanvasSize = UDim2.fromScale(0, 0); grid.AutomaticCanvasSize = Enum.AutomaticSize.Y; grid.ScrollBarThickness = 6\n  local gl = Instance.new(\"UIGridLayout\", grid)\n  gl.SortOrder = Enum.SortOrder.LayoutOrder; gl.CellSize = UDim2.fromScale({:.4}, {:.4}); gl.CellPadding = UDim2.fromScale(0.008, 0.014)\n",
            pad / sw, gy0 / sh, (sw - pad * 2.0) / sw, grid_h / sh,
            cell_xs.max(0.10), (spec.cell_h as f32 / grid_h).clamp(0.18, 0.96),
        ));
        for (idx, card) in spec.cards.iter().enumerate() {
            let brd = card.rarity.as_deref().unwrap_or(&spec.theme.card_border);
            let pkey = card.preset.as_deref().unwrap_or("");
            let live_rbx = asset_map.get(pkey).map(|s| s.as_str()).unwrap_or("");
            out.push_str(&format!(
                "  do\n    local c = makeEl(\"Frame\", \"card_{:02}\", grid, 0, 0, 1, 1, 6)\n    c.LayoutOrder = {}\n    c.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(c, 8)\n    addStroke(c, {}, 2, Enum.ApplyStrokeMode.Border); addGrad(c, {}, {}, false)\n    local ic = makeEl(\"ImageLabel\", \"Icon\", c, 0.08, 0.14, 0.84, 0.78, 7)\n    ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit; ic.Image = {}; ic:SetAttribute(\"MeshForgePreset\", {})\n    local b = makeEl(\"TextLabel\", \"Badge\", c, 0.06, 0.04, 0.65, 0.22, 8)\n    b.BackgroundTransparency = 1; b.Text = {}; b.Font = Enum.Font.FredokaOne; b.TextColor3 = {}; b.TextScaled = true; b.TextXAlignment = Enum.TextXAlignment.Left; addStroke(b, Color3.fromRGB(8,10,16), 2)\n  end\n",
                idx + 1, idx + 1, luau_c3(brd, "#4cc0ff"),
                luau_c3(&spec.theme.card_bg_top, "#167ad0"), luau_c3(&spec.theme.card_bg_bot, "#084b96"),
                luau_str(live_rbx), luau_str(pkey), luau_str(&card.badge), luau_c3(&spec.theme.badge_fg, "#ffffff"),
            ));
        }
        out.push_str("end\n");
    }

    if let Some(ref ft) = spec.footer {
        let fy = (sh - pad - 96.0).max(0.0);
        out.push_str(&format!(
            "do\n  local f = makeEl(\"Frame\", \"FooterBar\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5)\n  f.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(f, 6); addStroke(f, {}, 2, Enum.ApplyStrokeMode.Border); addGrad(f, {}, {}, false)\n",
            pad / sw, fy / sh, (sw - pad * 2.0) / sw, 96.0 / sh,
            luau_c3(&spec.theme.card_border, "#4cc0ff"),
            luau_c3(&spec.theme.card_bg_top, "#167ad0"), luau_c3(&spec.theme.card_bg_bot, "#084b96"),
        ));
        if !ft.stats.is_empty() {
            let row_h = (0.82 / ft.stats.len().max(1) as f32).min(0.28);
            for (si, (label, val, col)) in ft.stats.iter().enumerate() {
                let sy = 0.08 + si as f32 * (row_h + 0.03);
                let pct = val.clamp(0.0, 1.0);
                out.push_str(&format!(
                    "  local sb = makeEl(\"Frame\", \"footer_stat_{}\", f, 0.02, {:.4}, 0.46, {:.4}, 6)\n  sb.BackgroundColor3 = Color3.fromRGB(14,20,32); sb.ClipsDescendants = true; sb:SetAttribute(\"MFKind\", \"bar\"); sb:SetAttribute(\"Value\", {:.3}); addCorner(sb, 4)\n  local sf = makeEl(\"Frame\", \"Fill\", sb, 0, 0, {:.3}, 1, 7); sf.BackgroundColor3 = {}; addCorner(sf, 4)\n  local sl = makeEl(\"TextLabel\", \"Label\", sb, 0.03, 0.05, 0.94, 0.90, 8); sl.BackgroundTransparency = 1; sl.Text = {}; sl.Font = Enum.Font.FredokaOne; sl.TextColor3 = Color3.fromRGB(255,255,255); sl.TextScaled = true; sl.TextXAlignment = Enum.TextXAlignment.Left\n",
                    si + 1, sy, row_h, pct, pct, luau_c3(col, "#22d3ee"), luau_str(label),
                ));
            }
        }
        let mut foot_btns: Vec<(&str, &str, &str)> = Vec::new();
        if !ft.cta_label.is_empty() { foot_btns.push(("btn_cta", &ft.cta_label, &ft.cta_color)); }
        if !ft.sec_label.is_empty() { foot_btns.push(("btn_sec", &ft.sec_label, &ft.sec_color)); }
        if !foot_btns.is_empty() {
            let bw = (0.46 / foot_btns.len() as f32).min(0.22);
            for (bi, (bname, label, col)) in foot_btns.iter().enumerate() {
                let bx = 0.52 + bi as f32 * (bw + 0.015);
                out.push_str(&format!(
                    "  local fb = makeEl(\"TextButton\", {}, f, {:.4}, 0.18, {:.4}, 0.64, 6)\n  fb.AutoButtonColor = false; fb.ClipsDescendants = true; fb.Text = \"\"; fb.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  addCorner(fb, 6); addStroke(fb, Color3.fromRGB(20,11,6), 2, Enum.ApplyStrokeMode.Border); addGrad(fb, {}, {}, false); addGloss(fb); addShine(fb)\n  local fbl = makeEl(\"TextLabel\", \"Label\", fb, 0.06, 0.12, 0.88, 0.76, 8); fbl.BackgroundTransparency = 1; fbl.Text = {}; fbl.Font = Enum.Font.FredokaOne; fbl.TextColor3 = Color3.fromRGB(255,255,255); fbl.TextScaled = true\n",
                    luau_str(bname), bx, bw,
                    luau_c3(col, "#22c55e"), luau_c3(col, "#15803d"),
                    luau_str(label),
                ));
            }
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
    asset_map: &HashMap<String, String>,
    indent: &str,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    let cls = match l.kind.as_str() {
        "panel" if l.id.to_lowercase().contains("search") => "TextBox",
        "input" => "TextBox",
        "panel" if node.is_scroll => "ScrollingFrame",
        "button" | "toggle" | "skill_node" => "TextButton",
        "text" | "badge" | "icon2d" => "TextLabel",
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
    let bg_trans = if matches!(l.kind.as_str(), "text" | "icon3d" | "image" | "icon2d") { 1.0 } else { 0.0 };
    let mut extra_props = String::new();
    if matches!(cls, "TextButton" | "TextLabel" | "TextBox") {
        extra_props.push_str(&format!(
            "<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3><bool name=\"TextScaled\">true</bool>",
            xml_esc(&l.text), rbx_xml_c3(fg, "#ffffff")
        ));
    }
    if cls == "ImageLabel" {
        let preset_name = l.preset.as_deref().unwrap_or("");
        let live_rbx = asset_map.get(&l.id).or_else(|| asset_map.get(preset_name)).map(|s| s.as_str()).unwrap_or("");
        extra_props.push_str(&format!("<Content name=\"Image\"><url>{}</url></Content><token name=\"ScaleType\">3</token>", xml_esc(live_rbx)));
    }
    if matches!(cls, "TextButton" | "ScrollingFrame") || l.kind == "bar" || l.kind == "minimap" {
        extra_props.push_str("<bool name=\"ClipsDescendants\">true</bool>");
    }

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
        z = node.layer_idx + 1, tp = extra_props,
    ));
    if matches!(l.kind.as_str(), "panel" | "button" | "badge" | "slot" | "input" | "tooltip" | "dialogue" | "bar" | "toggle" | "slider" | "minimap" | "skill_node") {
        let corner_s = if matches!(l.kind.as_str(), "toggle" | "slider" | "minimap" | "skill_node") { "0.5" } else { "0" };
        let corner_o = if corner_s == "0.5" { 0 } else { rad };
        out.push_str(&format!(
            "{ind}  <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs}</S><O>{co}</O></UDim></Properties></Item>\n\
             {ind}  <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{stroke}</float><token name=\"ApplyStrokeMode\">1</token></Properties></Item>\n",
            ind = indent, cs = corner_s, co = corner_o, bc = rbx_xml_c3(brd, "#140b06"), stroke = stroke
        ));
    }
    let child_ind = format!("{}  ", indent);
    for &ci in &node.children {
        emit_rbxmx_node(out, spec, nodes, ci, (l.x as f32, l.y as f32, l.w as f32, l.h as f32), asset_map, &child_ind);
    }
    out.push_str(&format!("{}</Item>\n", indent));
}

pub(super) fn build_roblox_ui_rbxmx_animated(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    build_roblox_ui_rbxmx_with_assets(spec, sheet_w, sheet_h, &HashMap::new())
}

pub(super) fn build_roblox_ui_rbxmx_with_assets(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
) -> String {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let (nodes, roots, _) = build_spatial_tree(&spec.layers);
    let mut children = String::new();

    for &ri in &roots {
        emit_rbxmx_node(&mut children, spec, &nodes, ri, (0.0, 0.0, sw, sh), asset_map, "      ");
    }

    format!(
        "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties>\
         <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">true</bool><token name=\"ZIndexBehavior\">1</token></Properties>\n\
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
        rt = if !is_modal_ui(spec) || matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald") { 1.0 } else { 0.0 },
        aspect = aspect,
        children = children,
        anim = UI_ANIMATOR_LUAU.replace("]]>", "]]]]><![CDATA[>"),
    )
}
