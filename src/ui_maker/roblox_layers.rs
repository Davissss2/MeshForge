use std::collections::HashMap;

use super::font::rich_to_roblox_richtext;
use super::roblox_script::{
    layer_corner_scale, layer_grad_rot_deg, layer_stroke_scale, layer_text_stroke_scale,
    luau_c3, luau_str, safe_ident, RobloxTransformStats, TreeNode,
};
use super::types::{UiGridSpec, UiLayer};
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

        // Priority 1: ALWAYS honor explicit DSL container `parent_id` (even when `rpath` is set)
        // so children inside `hstack`/`vstack`/`grid` stay under their native UIListLayout/UIGridLayout!
        if let Some(pid) = l.parent_id.as_deref() {
            if let Some((ni, _)) = nodes
                .iter()
                .enumerate()
                .rev()
                .find(|(_, cand)| layers[cand.layer_idx].id == pid)
            {
                best_parent = Some((ni, 0));
            }
        }
        if best_parent.is_none() && l.roblox_path.is_none() {
            // Priority 2: dot-scoped ID (`Slot_1.Icon` -> parent `Slot_1`)
            if let Some((scope, _)) = l.id.rsplit_once('.') {
                if let Some((ni, _)) = nodes
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, cand)| layers[cand.layer_idx].id == scope)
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
                        || (cl.rot_deg.abs() > 0.5 && (l.rot_deg - cl.rot_deg).abs() > 0.5)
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

pub(super) fn normalize_rpath(rp: &str) -> String {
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

pub(super) fn resolve_layer_image<'a>(l: &'a UiLayer, asset_map: &'a HashMap<String, String>) -> &'a str {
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

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_luau_node(
    out: &mut String,
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    ni: usize,
    parent_var: &str,
    parent_id_str: &str,
    parent_rect: (f32, f32, f32, f32),
    rpath_rects: &HashMap<String, (f32, f32, f32, f32)>,
    asset_map: &HashMap<String, String>,
    indent: &str,
    parent_has_layout: bool,
    parent_layout_kind: &str,
    parent_has_pad: bool,
    layout_order: Option<usize>,
    rasterize_shapes: bool,
    is_hud_root: bool,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    // Strip parent scope prefix for dot-scoped IDs (`Slot_1.Icon` under `Slot_1` -> child named `Icon`)
    let scoped_leaf = if !parent_id_str.is_empty() {
        l.id.strip_prefix(parent_id_str)
            .and_then(|rest| rest.strip_prefix('.'))
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let lname = safe_ident(scoped_leaf.unwrap_or(&l.id), node.layer_idx);
    let var = format!("_n_{}", ni);
    let use_rpath_parent = parent_id_str.is_empty() && l.roblox_path.is_some();
    let (px, py, pw, ph) = if use_rpath_parent {
        resolve_rpath_parent_rect(l.roblox_path.as_deref(), rpath_rects, parent_rect)
    } else {
        parent_rect
    };
    let mut ws = l.w as f32 / pw.max(1.0);
    let mut hs = l.h as f32 / ph.max(1.0);
    let parent_is_zstack = matches!(parent_layout_kind, "zstack" | "overlay");
    if (parent_has_layout || parent_has_pad) && !parent_is_zstack {
        ws = ws.clamp(0.001, 1.0);
        hs = hs.clamp(0.001, 1.0);
    }
    let cx = (l.x as f32 - px) / pw.max(1.0) + (l.w as f32 / pw.max(1.0)) * 0.5;
    let cy = (l.y as f32 - py) / ph.max(1.0) + (l.h as f32 / ph.max(1.0)) * 0.5;
    let z = (node.layer_idx + 1) * 2;
    let st_s = layer_stroke_scale(l);
    let rad_s = layer_corner_scale(l);
    let is_rb = l.pattern == "rainbow" || l.anim == "rainbow";
    let is_stripes = l.pattern == "stripes";
    let is_studs = l.pattern == "studs" || l.pattern == "studs_stripes";
    let is_diag_stripes = l.pattern == "studs_stripes";
    let has_shine_anim = l.anim == "shine";
    let is_gloss = l.glossy == Some(true);
    let has_lip = !l.lip.is_empty();
    let has_rim = !l.rim.is_empty();
    let mut stud_tile = 26.0_f32;
    let mut stud_cols = ((l.w as f32 / stud_tile).round() as i32).clamp(2, 30);
    let mut stud_rows = ((l.h as f32 / stud_tile).round() as i32).clamp(1, 18);
    while stud_cols * stud_rows > 320 {
        stud_tile *= 1.15;
        stud_cols = ((l.w as f32 / stud_tile).round() as i32).clamp(2, 30);
        stud_rows = ((l.h as f32 / stud_tile).round() as i32).clamp(1, 18);
    }
    let rim_border_px = if l.stroke_none { 0.0 } else { l.stroke_px.max(1) as f32 };
    let rim_inset_px = rim_border_px + 1.8;
    let rim_w = (1.0 - (2.0 * rim_inset_px) / (l.w.max(12) as f32)).clamp(0.74, 0.992);
    let rim_h = (1.0 - (2.0 * rim_inset_px) / (l.h.max(12) as f32)).clamp(0.66, 0.992);
    let rim_th = (2.0 / (l.w.min(l.h).max(12) as f32)).clamp(0.008, 0.055);
    let is_close_icon = l.icon.eq_ignore_ascii_case("close")
        || l.icon.eq_ignore_ascii_case("x")
        || (l.icon.is_empty() && super::types::is_close_glyph_text(&l.text));
    let stripe_cnt = ((l.w as f32 / (l.h.max(1) as f32 * 0.65)).round() as i32).clamp(6, 20);
    let stroke_hex = if l.border.is_empty() { spec.theme.harmonic_stroke_hex() } else { &l.border };
    let wants_drop_shadow = (l.shadow_explicit && l.shadow) || !l.glow.is_empty();
    let eff_glow_op = if l.glow_op > 0.005 { l.glow_op } else if !l.glow.is_empty() { 0.45 } else { 0.40 };
    let eff_glow_r_px = if l.glow_r > 0 { l.glow_r as f32 } else if l.shadow_blur > 0 { l.shadow_blur as f32 } else { 10.0 };
    let eff_glow_spread = (eff_glow_r_px / pw.min(ph).max(64.0)).clamp(0.004, 0.05);
    let mut defer_shadow = false;
    let is_square_bevel = (l.aspect_ratio >= 0.95 && l.aspect_ratio <= 1.05) || rad_s >= 0.4;
    let shadow_c3 = if !l.glow.is_empty() {
        luau_c3(&l.glow, spec.theme.cartoon_shadow_hex())
    } else {
        luau_c3(spec.theme.cartoon_shadow_hex(), "#3a1c0e")
    };
    let img_url = resolve_layer_image(l, asset_map);
    let p_expr = if use_rpath_parent {
        let rp = l.roblox_path.as_deref().unwrap_or("");
        format!("resolveParent(gui, {}, {})", parent_var, luau_str(rp))
    } else {
        parent_var.to_string()
    };
    let node_name = l.roblox_path.as_deref()
        .and_then(|p| p.rsplit(['.', '/']).next())
        .filter(|s| !s.is_empty())
        .unwrap_or(&lname);

    let t_stroke_val = layer_text_stroke_scale(l);
    let t_stroke_arg = t_stroke_val.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "nil".to_string());
    let t_stroke_hex = if !l.text_border.is_empty() {
        l.text_border.as_str()
    } else if !l.border.is_empty() {
        l.border.as_str()
    } else {
        stroke_hex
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
            let txt_sz_code = format!("{var}.TextScaled = true");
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
            let is_raster_shape = super::shapes::layer_needs_shape_raster(l, rasterize_shapes);
            let leaf_shape = is_raster_shape && node.children.is_empty() && l.text.is_empty() && l.layout_kind.is_empty() && !node.is_scroll;
            if leaf_shape {
                let shape_cls = if l.clickable { "ImageButton" } else { "ImageLabel" };
                let shape_sl = super::shapes::compute_shape_slice(l, l.w.max(1) as u32, l.h.max(1) as u32);
                let (scale_enum, slice_extra) = if let Some(([x0, y0, x1, y1], ssc)) = shape_sl {
                    (
                        "Enum.ScaleType.Slice",
                        format!("; {var}.SliceCenter = Rect.new({}, {}, {}, {}); {var}.SliceScale = {:.4}", x0, y0, x1, y1, ssc),
                    )
                } else if !l.path_data.is_empty() {
                    ("Enum.ScaleType.Fit", String::new())
                } else {
                    ("Enum.ScaleType.Stretch", String::new())
                };
                let rel_png = super::shapes::shape_rel_path(l, node.layer_idx);
                let auto_btn = if l.clickable { format!("; {var}.AutoButtonColor = false") } else { String::new() };
                let op_stmt = if l.opacity < 0.999 {
                    format!("; {var}.ImageTransparency = {:.3}", (1.0 - l.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0))
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"{cls}\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {act})\n\
                     {ind}{var}.BackgroundTransparency = 1{auto_btn}; {var}.ScaleType = {sc}{sl_ex}; {var}.Image = resolveImg({img}){op_stmt}\n\
                     {ind}{var}:SetAttribute(\"MFKind\", \"shape\"); {var}:SetAttribute(\"MFShapePng\", {spng})\n{rot_stmt}",
                    ind = sub_ind, var = var, cls = shape_cls, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, act = if l.clickable { "true" } else { "false" },
                    auto_btn = auto_btn, sc = scale_enum, sl_ex = slice_extra, img = luau_str(img_url), op_stmt = op_stmt,
                    spng = luau_str(&rel_png),
                ));
                if !l.anim.is_empty() {
                    out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
                }
            } else {
            let cls = if node.is_scroll {
                "ScrollingFrame"
            } else if l.clickable {
                "TextButton"
            } else {
                "Frame"
            };
            let invisible = l.opacity <= 0.001;
            let bg_trans = (1.0 - l.opacity.clamp(0.0, 1.0) * l.bg_alpha()).clamp(0.0, 1.0);
            let is_transparent_bg = invisible || bg_trans >= 0.99;
            // Top-level visible modal window frame gets Active = true so clicks inside a modal never bleed into ModalBackdrop.
            let active_val = l.active.unwrap_or(node.is_scroll || l.clickable || (!is_hud_root && node.depth == 1 && !is_transparent_bg));
            let has_explicit_border = !l.stroke_none && (!l.border.is_empty() || (l.stroke_explicit && l.stroke_px > 0));
            let seamless = invisible
                || is_raster_shape
                || (l.id == "store_header" && l.stroke_px == 0)
                || (is_transparent_bg && !has_explicit_border);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"{cls}\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {act})\n{rot_stmt}",
                ind = sub_ind, var = var, cls = cls, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, act = if active_val { "true" } else { "false" },
            ));
            defer_shadow = !seamless && !is_transparent_bg && wants_drop_shadow && !node.is_scroll && !parent_has_layout;
            if cls == "TextButton" {
                out.push_str(&format!("{ind}{var}.Text = \"\"; {var}.AutoButtonColor = false; {var}.FontFace = THEME_FONT\n", ind = sub_ind, var = var));
            }
            let lk_lower = l.layout_kind.to_lowercase();
            let this_is_zstack = matches!(lk_lower.as_str(), "zstack" | "overlay");
            let this_has_layout = node.is_scroll || (!lk_lower.is_empty() && !this_is_zstack);
            let emit_corner = !(l.radius_explicit && l.radius_px == 0);
            let needs_bg_layer = !seamless && !is_transparent_bg && !node.is_scroll && (is_stripes || is_studs || is_diag_stripes || is_gloss || has_lip || has_rim || has_shine_anim);
            let mut layout_target_var = var.clone();
            if seamless {
                out.push_str(&format!("{ind}{var}.BackgroundTransparency = 1\n", ind = sub_ind, var = var));
                if is_raster_shape {
                    let rel_png = super::shapes::shape_rel_path(l, node.layer_idx);
                    let shape_sl = super::shapes::compute_shape_slice(l, l.w.max(1) as u32, l.h.max(1) as u32);
                    let (scale_enum, slice_extra) = if let Some(([x0, y0, x1, y1], ssc)) = shape_sl {
                        (
                            "Enum.ScaleType.Slice",
                            format!("; {var}_sh.SliceCenter = Rect.new({}, {}, {}, {}); {var}_sh.SliceScale = {:.4}", x0, y0, x1, y1, ssc),
                        )
                    } else if !l.path_data.is_empty() {
                        ("Enum.ScaleType.Fit", String::new())
                    } else {
                        ("Enum.ScaleType.Stretch", String::new())
                    };
                    out.push_str(&format!(
                        "{ind}{var}:SetAttribute(\"MFShapePng\", {spng})\n\
                         {ind}local {var}_sh = makeEl(\"ImageLabel\", \"ShapeArt\", {var}, 0.5, 0.5, 1, 1, {z}, false)\n\
                         {ind}{var}_sh.BackgroundTransparency = 1; {var}_sh.ScaleType = {sc}{sl_ex}; {var}_sh.Image = resolveImg({img})\n",
                        ind = sub_ind, var = var, spng = luau_str(&rel_png), z = z, sc = scale_enum, sl_ex = slice_extra, img = luau_str(img_url),
                    ));
                    if this_has_layout && !node.is_scroll {
                        let ct_var = format!("{}_ct", var);
                        out.push_str(&format!(
                            "{ind}local {ct}: Frame = makeEl(\"Frame\", \"Content\", {var}, 0.5, 0.5, 1, 1, {z2}, false)\n\
                             {ind}{ct}.BackgroundTransparency = 1\n",
                            ind = sub_ind, ct = ct_var, var = var, z2 = z + 2,
                        ));
                        layout_target_var = ct_var;
                    }
                }
            } else if is_transparent_bg {
                out.push_str(&format!("{ind}{var}.BackgroundTransparency = 1\n", ind = sub_ind, var = var));
                if emit_corner {
                    out.push_str(&format!("{ind}addCorner({var}, {rad:.4})\n", ind = sub_ind, var = var, rad = rad_s));
                }
                if st_s > 0.0 {
                    out.push_str(&format!(
                        "{ind}addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n",
                        ind = sub_ind, var = var, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s,
                    ));
                }
            } else if needs_bg_layer {
                let corner_stmt = if emit_corner {
                    format!("addCorner({var}, {rad:.4}); ", var = var, rad = rad_s)
                } else {
                    String::new()
                };
                let stroke_stmt = if !l.stroke_none && st_s > 0.0 {
                    format!("addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); ", var = var, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s)
                } else {
                    String::new()
                };
                let bg_rad = if emit_corner { rad_s } else { 0.0 };
                let top_c3 = luau_c3(&l.bg_top, &spec.theme.card_bg_top);
                let bot_c3 = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot);
                out.push_str(&format!(
                    "{ind}{var}.BackgroundTransparency = 1\n\
                     {ind}{corner_stmt}{stroke_stmt}local {var}_bg: Frame = makeEl(\"Frame\", \"BgFill\", {var}, 0.5, 0.5, 1, 1, {z}, false)\n\
                     {ind}{var}_bg.ClipsDescendants = true\n",
                    ind = sub_ind, var = var, corner_stmt = corner_stmt, stroke_stmt = stroke_stmt, z = z,
                ));
                if emit_corner {
                    out.push_str(&format!("{ind}addCorner({var}_bg, {rad:.4})\n", ind = sub_ind, var = var, rad = rad_s));
                }
                if is_stripes {
                    out.push_str(&format!(
                        "{ind}{var}_bg.BackgroundTransparency = 1\n\
                         {ind}addStripes({var}_bg, {top}, {bot}, {rad:.4}, {z}, {scnt})\n",
                        ind = sub_ind, var = var, top = top_c3, bot = bot_c3, rad = bg_rad, z = z, scnt = stripe_cnt,
                    ));
                } else {
                    out.push_str(&format!(
                        "{ind}{var}_bg.BackgroundColor3 = Color3.fromRGB(255, 255, 255); {var}_bg.BackgroundTransparency = {tr:.3}\n\
                         {ind}addGrad({var}_bg, {top}, {bot}, {rb}, {grot})\n",
                        ind = sub_ind, var = var, tr = bg_trans, top = top_c3, bot = bot_c3,
                        rb = if is_rb { "true" } else { "false" }, grot = grot,
                    ));
                }
                if is_studs {
                    out.push_str(&format!("{ind}addStuds({var}_bg, {rad:.4}, {z1}, {sc}, {sr})\n", ind = sub_ind, var = var, rad = bg_rad, z1 = z + 1, sc = stud_cols, sr = stud_rows));
                }
                if is_diag_stripes {
                    out.push_str(&format!("{ind}addDiagStripes({var}_bg, {z2})\n", ind = sub_ind, var = var, z2 = z + 2));
                }
                if is_gloss {
                    out.push_str(&format!("{ind}addGloss({var}_bg, {rad:.4}, {z2})\n", ind = sub_ind, var = var, rad = bg_rad, z2 = z + 2));
                }
                if has_lip {
                    out.push_str(&format!("{ind}addLip({var}_bg, {lip}, {rad:.4}, {z2})\n", ind = sub_ind, var = var, lip = luau_c3(&l.lip, "#3a1c0e"), rad = bg_rad, z2 = z + 2));
                }
                if has_shine_anim {
                    out.push_str(&format!("{ind}addShineSweep({var}_bg, {z3})\n", ind = sub_ind, var = var, z3 = z + 3));
                }
                if has_rim {
                    out.push_str(&format!("{ind}addInnerRim({var}_bg, {rim}, {rad:.4}, {z3}, {rw:.4}, {rh:.4}, {rt:.4})\n", ind = sub_ind, var = var, rim = luau_c3(&l.rim, "#ffffff"), rad = bg_rad, z3 = z + 3, rw = rim_w, rh = rim_h, rt = rim_th));
                }
                if this_has_layout && !node.is_scroll {
                    // Isolate UIListLayout/UIGridLayout onto a separate Content frame so BgFill never enters layout or clips text!
                    let ct_var = format!("{}_ct", var);
                    out.push_str(&format!(
                        "{ind}local {ct}: Frame = makeEl(\"Frame\", \"Content\", {var}, 0.5, 0.5, 1, 1, {z4}, false)\n\
                         {ind}{ct}.BackgroundTransparency = 1\n",
                        ind = sub_ind, ct = ct_var, var = var, z4 = z + 4,
                    ));
                    layout_target_var = ct_var;
                }
            } else {
                let corner_stmt = if emit_corner {
                    format!("addCorner({var}, {rad:.4}); ", var = var, rad = rad_s)
                } else {
                    String::new()
                };
                let stroke_stmt = if !l.stroke_none && st_s > 0.0 {
                    format!("addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); ", var = var, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s)
                } else {
                    String::new()
                };
                let bevel_stmt = if l.bevel && !l.stroke_none && l.opacity >= 0.70 && !this_has_layout {
                    format!("{ind}addInnerBevel({var}, {rad:.4}, {sq})\n", ind = sub_ind, var = var, rad = rad_s, sq = if is_square_bevel { "true" } else { "false" })
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "{ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255); {var}.BackgroundTransparency = {tr:.3}\n\
                     {ind}{corner_stmt}{stroke_stmt}addGrad({var}, {top}, {bot}, {rb}, {grot})\n{bevel_stmt}",
                    ind = sub_ind, var = var, tr = bg_trans,
                    corner_stmt = corner_stmt, stroke_stmt = stroke_stmt,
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
                    "{ind}{var}.CanvasSize = UDim2.fromScale(0, 0); {var}.AutomaticCanvasSize = {asz}; {var}.ScrollingEnabled = true\n\
                     {ind}{var}.ScrollBarThickness = 6; {var}.ScrollBarImageColor3 = {brd}; {var}.ClipsDescendants = true\n",
                    ind = sub_ind, var = var, asz = auto_sz, brd = luau_c3(stroke_hex, "#2c150b"),
                ));
            } else if l.clip_children && !l.id.starts_with("card_") {
                out.push_str(&format!("{ind}{var}.ClipsDescendants = true\n", ind = sub_ind, var = var));
            }
            let mut child_parent_rect = (l.x as f32, l.y as f32, l.w as f32, l.h as f32);
            let mut child_has_pad = false;
            if !lk_lower.is_empty() {
                let lw_f = l.w.max(1) as f32;
                let lh_f = l.h.max(1) as f32;
                let eff_pad_x = (l.layout_pad as i32).min((l.w - 12).max(0) / 2);
                let eff_pad_y = (l.layout_pad as i32).min((l.h - 12).max(0) / 2);
                let (px_s, py_s) = if l.layout_pad > 0 && !this_is_zstack {
                    let px = (eff_pad_x as f32 / lw_f).clamp(0.0, 0.44);
                    let py = (eff_pad_y as f32 / lh_f).clamp(0.0, 0.44);
                    out.push_str(&format!("{ind}addPad({lt}, {px:.4}, {py:.4})\n", ind = sub_ind, lt = layout_target_var));
                    child_has_pad = true;
                    (px, py)
                } else {
                    (0.0, 0.0)
                };
                let inner_w = (lw_f * (1.0 - 2.0 * px_s)).max(1.0);
                let inner_h = (lh_f * (1.0 - 2.0 * py_s)).max(1.0);
                if child_has_pad {
                    child_parent_rect = (l.x as f32 + lw_f * px_s, l.y as f32 + lh_f * py_s, inner_w, inner_h);
                }
                match lk_lower.as_str() {
                    "hstack" | "flex_row" | "row" | "vstack" | "flex_col" | "col" | "column" => {
                        let horiz = matches!(lk_lower.as_str(), "hstack" | "flex_row" | "row");
                        let dir = if horiz { "Enum.FillDirection.Horizontal" } else { "Enum.FillDirection.Vertical" };
                        let pad_s = (l.layout_gap as f32 / if horiz { inner_w } else { inner_h }).clamp(0.0, 0.15);
                        let j = l.justify.to_lowercase();
                        let ai = l.align_items.to_lowercase();
                        let (h_align, v_align, flex_code) = if horiz {
                            let ha = if node.is_scroll {
                                "Enum.HorizontalAlignment.Left"
                            } else {
                                match j.as_str() {
                                    "center" => "Enum.HorizontalAlignment.Center",
                                    "end" | "right" => "Enum.HorizontalAlignment.Right",
                                    _ => "Enum.HorizontalAlignment.Left",
                                }
                            };
                            let va = match ai.as_str() {
                                "start" | "top" => "Enum.VerticalAlignment.Top",
                                "end" | "bottom" => "Enum.VerticalAlignment.Bottom",
                                _ => "Enum.VerticalAlignment.Center",
                            };
                            let mut fx = String::new();
                            if !node.is_scroll {
                                match j.as_str() {
                                    "between" | "space_between" => fx.push_str(&format!("{ind}pcall(function() ({var}_ll :: any).HorizontalFlex = Enum.UIFlexAlignment.SpaceBetween end)\n", ind = sub_ind, var = var)),
                                    "stretch" | "fill" => fx.push_str(&format!("{ind}pcall(function() ({var}_ll :: any).HorizontalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var)),
                                    _ => {}
                                }
                            }
                            if ai == "stretch" || ai == "fill" {
                                fx.push_str(&format!("{ind}pcall(function() ({var}_ll :: any).VerticalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var));
                            }
                            (ha, va, fx)
                        } else {
                            // Vertical ScrollingFrames MUST use VerticalAlignment.Top so scrolling never opens stuck in the middle
                            let va = if node.is_scroll {
                                "Enum.VerticalAlignment.Top"
                            } else {
                                match j.as_str() {
                                    "center" => "Enum.VerticalAlignment.Center",
                                    "end" | "bottom" => "Enum.VerticalAlignment.Bottom",
                                    _ => "Enum.VerticalAlignment.Top",
                                }
                            };
                            let ha = match ai.as_str() {
                                "center" => "Enum.HorizontalAlignment.Center",
                                "end" | "right" => "Enum.HorizontalAlignment.Right",
                                _ => "Enum.HorizontalAlignment.Left",
                            };
                            let mut fx = String::new();
                            if !node.is_scroll {
                                match j.as_str() {
                                    "between" | "space_between" => fx.push_str(&format!("{ind}pcall(function() ({var}_ll :: any).VerticalFlex = Enum.UIFlexAlignment.SpaceBetween end)\n", ind = sub_ind, var = var)),
                                    "stretch" | "fill" => fx.push_str(&format!("{ind}pcall(function() ({var}_ll :: any).VerticalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var)),
                                    _ => {}
                                }
                            }
                            if ai == "stretch" || ai == "fill" {
                                fx.push_str(&format!("{ind}pcall(function() ({var}_ll :: any).HorizontalFlex = Enum.UIFlexAlignment.Fill end)\n", ind = sub_ind, var = var));
                            }
                            (ha, va, fx)
                        };
                        out.push_str(&format!(
                            "{ind}local {var}_ll = {lt}:FindFirstChildOfClass(\"UIListLayout\") or Instance.new(\"UIListLayout\")\n\
                             {ind}{var}_ll.Parent = {lt}; {var}_ll.FillDirection = {dir}; {var}_ll.SortOrder = Enum.SortOrder.LayoutOrder; {var}_ll.Padding = UDim.new({pad_s:.4}, 0)\n\
                             {ind}{var}_ll.HorizontalAlignment = {h_align}; {var}_ll.VerticalAlignment = {v_align}\n{flex_code}",
                            ind = sub_ind, var = var, lt = layout_target_var, dir = dir, pad_s = pad_s,
                        ));
                    }
                    "grid" => {
                        let cols = l.layout_cols.clamp(1, 12) as f32;
                        let gx = (l.layout_gap as f32 / inner_w).clamp(0.0, 0.08);
                        let gy = (l.layout_gap as f32 / inner_h).clamp(0.0, 0.08);
                        let cell_w = ((1.0 - gx * (cols - 1.0)) / cols).clamp(0.08, 0.98);
                        let rows = ((node.children.len().max(1) as f32) / cols).ceil().max(1.0);
                        let cell_h = if node.is_scroll {
                            (1.0 / rows.min(3.0) - gy).clamp(0.18, 0.48)
                        } else {
                            ((1.0 - gy * (rows - 1.0)) / rows).clamp(0.12, 0.98)
                        };
                        out.push_str(&format!(
                            "{ind}local {var}_gl = {lt}:FindFirstChildOfClass(\"UIGridLayout\") or Instance.new(\"UIGridLayout\")\n\
                             {ind}{var}_gl.Parent = {lt}; {var}_gl.SortOrder = Enum.SortOrder.LayoutOrder; {var}_gl.CellSize = UDim2.fromScale({cell_w:.4}, {cell_h:.4}); {var}_gl.CellPadding = UDim2.fromScale({gx:.4}, {gy:.4})\n",
                            ind = sub_ind, var = var, lt = layout_target_var, cell_w = cell_w, cell_h = cell_h, gx = gx, gy = gy,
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
            if !img_url.is_empty() && !is_raster_shape {
                let (iw, ih) = l.image_path
                    .as_deref()
                    .and_then(super::img_decode::probe_image_dimensions)
                    .map(|(w, h)| (w as i32, h as i32))
                    .unwrap_or((0, 0));
                let sl_str = l.resolve_slice_center(iw, ih)
                    .map(|s| format!("Rect.new({}, {}, {}, {})", s[0], s[1], s[2], s[3]))
                    .unwrap_or_else(|| "nil".into());
                let sl_sc_str = if l.slice_center.is_some() {
                    format!("{:.4}", l.resolve_slice_scale(iw, ih))
                } else {
                    "nil".to_string()
                };
                out.push_str(&format!(
                    "{ind}attachArt({var}, {u}, {z2}, {sl}, {slsc})\n",
                    ind = sub_ind, var = var, u = luau_str(img_url), z2 = z + 1,
                    sl = sl_str, slsc = sl_sc_str,
                ));
            }
            if !l.anim.is_empty() {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
            }
            if is_rb {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Pattern\", \"rainbow\")\n", ind = sub_ind, var = var));
            }
            if is_close_icon && (l.text.is_empty() || super::types::is_close_glyph_text(&l.text)) {
                out.push_str(&format!(
                    "{ind}addCloseX({var}, {fg}, {z4})\n",
                    ind = sub_ind, var = var, fg = luau_c3(&l.fg, "#ffffff"), z4 = z + 4,
                ));
            } else if !l.text.is_empty() {
                let p_al = match l.align.to_lowercase().as_str() {
                    "center" => "Center",
                    "right" => "Right",
                    _ => "Left",
                };
                out.push_str(&format!(
                    "{ind}mkLabel(\"Label\", {var}, 0.50, 0.50, 0.90, 0.72, {z4}, {txt}, {fg}, {sc}, Enum.TextXAlignment.{al}, {tst})\n",
                    ind = sub_ind, var = var, z4 = z + 4, txt = luau_str(&rich_txt),
                    fg = luau_c3(&l.fg, &spec.theme.badge_fg), sc = luau_c3(t_stroke_hex, "#2c150b"),
                    al = p_al, tst = t_stroke_arg,
                ));
            }
            let child_is_hud_root = is_hud_root && ws >= 0.90 && hs >= 0.90 && !this_has_layout;
            for (c_ord, &ci) in node.children.iter().enumerate() {
                let child_ord = if this_has_layout { Some(c_ord + 1) } else { None };
                emit_luau_node(
                    out, spec, nodes, ci, &layout_target_var, &l.id, child_parent_rect, rpath_rects,
                    asset_map, &sub_ind, this_has_layout, &lk_lower, child_has_pad, child_ord, rasterize_shapes, child_is_hud_root,
                );
            }
            }
        }
        "button" => {
            let is_raster_shape = super::shapes::layer_needs_shape_raster(l, rasterize_shapes);
            let bg_trans = (1.0 - l.opacity.clamp(0.0, 1.0) * l.bg_alpha()).clamp(0.0, 1.0);
            let is_transparent_bg = l.opacity <= 0.001 || bg_trans >= 0.99;
            let has_explicit_border = !l.stroke_none && (!l.border.is_empty() || (l.stroke_explicit && l.stroke_px > 0));
            let emit_close_vec = is_close_icon && (l.text.is_empty() || super::types::is_close_glyph_text(&l.text));
            let btn_txt = if emit_close_vec { String::new() } else { rich_txt.clone() };
            if is_raster_shape {
                let rel_png = super::shapes::shape_rel_path(l, node.layer_idx);
                let shape_sl = super::shapes::compute_shape_slice(l, l.w.max(1) as u32, l.h.max(1) as u32);
                let (scale_enum, slice_extra) = if let Some(([x0, y0, x1, y1], ssc)) = shape_sl {
                    (
                        "Enum.ScaleType.Slice",
                        format!("; {var}_sh.SliceCenter = Rect.new({}, {}, {}, {}); {var}_sh.SliceScale = {:.4}", x0, y0, x1, y1, ssc),
                    )
                } else {
                    ("Enum.ScaleType.Stretch", String::new())
                };
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT\n\
                     {ind}{var}:SetAttribute(\"MFShapePng\", {spng})\n\
                     {ind}local {var}_sh = makeEl(\"ImageLabel\", \"ShapeArt\", {var}, 0.5, 0.5, 1, 1, {z}, false)\n\
                     {ind}{var}_sh.BackgroundTransparency = 1; {var}_sh.ScaleType = {sc}{sl_ex}; {var}_sh.Image = resolveImg({img})\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    spng = luau_str(&rel_png), sc = scale_enum, sl_ex = slice_extra, img = luau_str(img_url),
                ));
                if emit_close_vec {
                    out.push_str(&format!("{ind}addCloseX({var}, {fg}, {z2})\n", ind = sub_ind, var = var, fg = luau_c3(&l.fg, "#ffffff"), z2 = z + 2));
                } else if !btn_txt.is_empty() {
                    out.push_str(&format!(
                        "{ind}mkLabel(\"Label\", {var}, 0.5, 0.5, 0.86, 0.72, {z2}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Center, {tst})\n",
                        ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&btn_txt),
                        fg = luau_c3(&l.fg, "#ffffff"), brd = luau_c3(t_stroke_hex, "#2c150b"), tst = t_stroke_arg,
                    ));
                }
                if !l.anim.is_empty() {
                    out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
                }
            } else if is_transparent_bg {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                ));
                if has_explicit_border {
                    if !(l.radius_explicit && l.radius_px == 0) {
                        out.push_str(&format!("{ind}addCorner({var}, {rad:.4})\n", ind = sub_ind, var = var, rad = rad_s));
                    }
                    if st_s > 0.0 {
                        out.push_str(&format!(
                            "{ind}addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n",
                            ind = sub_ind, var = var, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s,
                        ));
                    }
                }
                if emit_close_vec {
                    out.push_str(&format!("{ind}addCloseX({var}, {fg}, {z2})\n", ind = sub_ind, var = var, fg = luau_c3(&l.fg, "#ffffff"), z2 = z + 2));
                } else if !btn_txt.is_empty() {
                    out.push_str(&format!(
                        "{ind}mkLabel(\"Label\", {var}, 0.5, 0.5, 0.86, 0.72, {z2}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Center, {tst})\n",
                        ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&btn_txt),
                        fg = luau_c3(&l.fg, "#ffffff"), brd = luau_c3(t_stroke_hex, "#2c150b"), tst = t_stroke_arg,
                    ));
                }
                if !l.anim.is_empty() {
                    out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
                }
            } else {
                let top_c3 = luau_c3(&l.bg_top, "#ffe033");
                let bot_c3 = luau_c3(&l.bg_bot, "#ef8608");
                out.push_str(&format!(
                    "{ind}local {var} = mkBtn({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {top}, {bot}, {brd}, {rad:.4}, {st:.4}, {rb}, {an}, {img}, {fg}, {tst}, {grot})\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    txt = luau_str(&btn_txt), top = top_c3, bot = bot_c3,
                    brd = luau_c3(stroke_hex, "#2c150b"),
                    rad = rad_s, st = st_s, rb = if is_rb { "true" } else { "false" },
                    an = luau_str(&l.anim), img = luau_str(img_url), fg = luau_c3(&l.fg, "#ffffff"), tst = t_stroke_arg, grot = grot,
                ));
                if l.bevel {
                    out.push_str(&format!("{ind}addInnerBevel({var}, {rad:.4}, {sq})\n", ind = sub_ind, var = var, rad = rad_s, sq = if is_square_bevel { "true" } else { "false" }));
                }
                defer_shadow = wants_drop_shadow && !parent_has_layout;
                if is_stripes || is_studs || is_diag_stripes || is_gloss || has_lip || has_rim || has_shine_anim {
                    out.push_str(&format!("{ind}local {var}_bg = {var}:FindFirstChild(\"BgFill\")\n{ind}if {var}_bg and {var}_bg:IsA(\"GuiObject\") then\n", ind = sub_ind, var = var));
                    if is_stripes {
                        out.push_str(&format!("{ind}  addStripes({var}_bg, {top}, {bot}, {rad:.4}, {z}, {scnt})\n", ind = sub_ind, var = var, top = top_c3, bot = bot_c3, rad = rad_s, z = z, scnt = stripe_cnt));
                    }
                    if is_studs {
                        out.push_str(&format!("{ind}  addStuds({var}_bg, {rad:.4}, {z1}, {sc}, {sr})\n", ind = sub_ind, var = var, rad = rad_s, z1 = z + 1, sc = stud_cols, sr = stud_rows));
                    }
                    if is_diag_stripes {
                        out.push_str(&format!("{ind}  addDiagStripes({var}_bg, {z2})\n", ind = sub_ind, var = var, z2 = z + 2));
                    }
                    if is_gloss {
                        out.push_str(&format!("{ind}  addGloss({var}_bg, {rad:.4}, {z2})\n", ind = sub_ind, var = var, rad = rad_s, z2 = z + 2));
                    }
                    if has_lip {
                        out.push_str(&format!("{ind}  addLip({var}_bg, {lip}, {rad:.4}, {z2})\n", ind = sub_ind, var = var, lip = luau_c3(&l.lip, "#3a1c0e"), rad = rad_s, z2 = z + 2));
                    }
                    if has_shine_anim {
                        out.push_str(&format!("{ind}  addShineSweep({var}_bg, {z3})\n", ind = sub_ind, var = var, z3 = z + 3));
                    }
                    if has_rim {
                        out.push_str(&format!("{ind}  addInnerRim({var}_bg, {rim}, {rad:.4}, {z3}, {rw:.4}, {rh:.4}, {rt:.4})\n", ind = sub_ind, var = var, rim = luau_c3(&l.rim, "#ffffff"), rad = rad_s, z3 = z + 3, rw = rim_w, rh = rim_h, rt = rim_th));
                    }
                    out.push_str(&format!("{ind}end\n", ind = sub_ind));
                }
                if is_rb {
                    out.push_str(&format!("{ind}{var}:SetAttribute(\"Pattern\", \"rainbow\")\n", ind = sub_ind, var = var));
                }
                if emit_close_vec {
                    out.push_str(&format!("{ind}addCloseX({var}, {fg}, {z4})\n", ind = sub_ind, var = var, fg = luau_c3(&l.fg, "#ffffff"), z4 = z + 4));
                }
            }
            let lw_f = l.w.max(16) as f32;
            let lh_f = l.h.max(8) as f32;
            let eff_px = if l.font_px > 0.5 { l.font_px } else { (lh_f * 0.44).clamp(13.0, 26.0) };
            let target_h_px = if l.font_px > 0.5 {
                (eff_px * 1.68).clamp(16.0, lh_f * 0.70)
            } else {
                (eff_px * 1.58).max(lh_f * 0.34).min(lh_f * 0.70)
            };
            let lbl_h = (target_h_px / lh_f).clamp(0.28, 0.70);
            if !emit_close_vec && !l.icon.is_empty() {
                if btn_txt.is_empty() {
                    out.push_str(&format!(
                        "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, 0.50, 0.50, 0.58, 0.58, {z4}, false)\n\
                         {ind}{var}_ic.BackgroundTransparency = 1; Instance.new(\"UIAspectRatioConstraint\", {var}_ic).AspectRatio = 1\n\
                         {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z4})\n",
                        ind = sub_ind, var = var, z4 = z + 4,
                        ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                    ));
                } else {
                    let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
                    let icon_px = (target_h_px * 0.94).clamp(14.0, (lw_f * 0.16).min(lh_f * 0.50).max(14.0));
                    let est_txt_w = ((l.text.chars().count().max(1) as f32) * target_h_px * 0.58)
                        .max(super::font::styled_text_width_px(&l.text, eff_px, fstyle) as f32 * 1.45);
                    let gap_px = (icon_px * 0.34).clamp(6.0, 12.0);
                    let max_group_w = lw_f * 0.88;
                    let use_txt = est_txt_w.min((max_group_w - icon_px - gap_px).max(max_group_w * 0.52));
                    let total_w = icon_px + gap_px + use_txt;
                    let start_x = ((lw_f - total_w) * 0.5).max(lw_f * 0.06);
                    let ic_cx = ((start_x + icon_px * 0.5) / lw_f).clamp(0.08, 0.42);
                    let ic_w = (icon_px / lw_f).clamp(0.07, 0.40);
                    let ic_h = (icon_px / lh_f).clamp(0.28, 0.52);
                    let lb_left = start_x + icon_px + gap_px;
                    let lb_right = lw_f * 0.95;
                    let lb_w = ((lb_right - lb_left) / lw_f).clamp(0.32, 0.84);
                    let lb_cx = (((lb_left + lb_right) * 0.5) / lw_f).clamp(0.36, 0.86);
                    out.push_str(&format!(
                        "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, {icx:.4}, 0.50, {icw:.4}, {ich:.4}, {z4}, false)\n\
                         {ind}{var}_ic.BackgroundTransparency = 1; Instance.new(\"UIAspectRatioConstraint\", {var}_ic).AspectRatio = 1\n\
                         {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z4})\n\
                         {ind}local {var}_lb = {var}:FindFirstChild(\"Label\"); if {var}_lb and {var}_lb:IsA(\"TextLabel\") then {var}_lb.Position = UDim2.fromScale({lcx:.4}, 0.50); {var}_lb.Size = UDim2.fromScale({lbw:.4}, {lbh:.4}); {var}_lb.TextXAlignment = Enum.TextXAlignment.Left; {var}_lb.TextWrapped = false end\n",
                        ind = sub_ind, var = var, icx = ic_cx, icw = ic_w, ich = ic_h, z4 = z + 4,
                        ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                        lcx = lb_cx, lbw = lb_w, lbh = lbl_h,
                    ));
                }
            } else if !emit_close_vec && !btn_txt.is_empty() && l.font_px > 0.5 {
                out.push_str(&format!(
                    "{ind}local {var}_lb = {var}:FindFirstChild(\"Label\"); if {var}_lb and {var}_lb:IsA(\"TextLabel\") then {var}_lb.Size = UDim2.fromScale(0.92, {lbh:.4}); {var}_lb.TextWrapped = false end\n",
                    ind = sub_ind, var = var, lbh = lbl_h,
                ));
            }
        }
        "bar" => {
            let (acc_top, acc_bot_opt) = if l.accent.is_empty() {
                (spec.theme.card_corner_accent.as_str(), None)
            } else if let Some((a1, a2)) = l.accent.split_once(',') {
                (a1.trim(), Some(a2.trim()))
            } else {
                (l.accent.as_str(), None)
            };
            let bg_c3 = luau_c3(&l.bg_top, "#201612");
            let acc_c3 = luau_c3(acc_top, &spec.theme.card_corner_accent);
            out.push_str(&format!(
                "{ind}local {var} = mkBar({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {pct:.3}, {acc}, {bg}, {brd}, {rad:.4}, {st:.4}, {txt}, {fg}, {tst})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, pct = l.value.clamp(0.0, 1.0),
                acc = acc_c3, bg = bg_c3, brd = luau_c3(stroke_hex, "#2c150b"),
                rad = rad_s, st = st_s, txt = luau_str(&rich_txt), fg = luau_c3(&l.fg, "#ffffff"), tst = t_stroke_arg,
            ));
            if !l.bg_top.is_empty() && !l.bg_bot.is_empty() && !l.bg_top.eq_ignore_ascii_case(&l.bg_bot) {
                out.push_str(&format!(
                    "{ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255); addGrad({var}, {t}, {b}, false, {grot})\n",
                    ind = sub_ind, var = var, t = luau_c3(&l.bg_top, "#201612"), b = luau_c3(&l.bg_bot, "#140c08"), grot = grot,
                ));
            }
            if let Some(ab) = acc_bot_opt {
                out.push_str(&format!(
                    "{ind}local {var}_fl = {var}:FindFirstChild(\"Fill\"); if {var}_fl and {var}_fl:IsA(\"GuiObject\") then {var}_fl.BackgroundColor3 = Color3.fromRGB(255, 255, 255); addGrad({var}_fl, {a1}, {a2}, false, {grot}) end\n",
                    ind = sub_ind, var = var, a1 = acc_c3, a2 = luau_c3(ab, acc_top), grot = grot,
                ));
            }
            if l.bevel {
                out.push_str(&format!("{ind}addInnerBevel({var}, {rad:.4}, false)\n", ind = sub_ind, var = var, rad = rad_s));
            }
            if is_gloss {
                out.push_str(&format!("{ind}local {var}_flg = {var}:FindFirstChild(\"Fill\"); if {var}_flg and {var}_flg:IsA(\"GuiObject\") then addGloss({var}_flg, {rad:.4}, {z2}) end\n", ind = sub_ind, var = var, rad = rad_s, z2 = z + 2));
            }
            if has_lip {
                out.push_str(&format!("{ind}addLip({var}, {lip}, {rad:.4}, {z1})\n", ind = sub_ind, var = var, lip = luau_c3(&l.lip, "#181d2b"), rad = rad_s, z1 = z + 1));
            }
            defer_shadow = !parent_has_layout && wants_drop_shadow;
        }
        "text" | "badge" => {
            let is_badge = l.kind == "badge";
            let al = match l.align.to_lowercase().as_str() {
                "right" => "Right",
                "center" => "Center",
                _ if is_badge => "Center",
                _ => "Left",
            };
            let emit_close_vec = is_badge && is_close_icon && (l.text.is_empty() || super::types::is_close_glyph_text(&l.text));
            let badge_txt = if emit_close_vec { String::new() } else { rich_txt.clone() };
            if l.clickable && !is_badge {
                let ts_stmt = if let Some(tsv) = t_stroke_val {
                    format!("; addTextStroke({var}, {fg}, {outc}, {tsv:.4})", var = var, fg = luau_c3(&l.fg, "#ffffff"), outc = luau_c3(t_stroke_hex, "#2c150b"), tsv = tsv)
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}.AutoButtonColor = false; {var}.Text = {txt}; {var}.FontFace = THEME_FONT; {var}.TextColor3 = {fg}; {var}.TextXAlignment = Enum.TextXAlignment.{al}\n\
                     {ind}if string.find({txt}, \"<font \", 1, true) then {var}.RichText = true end\n\
                     {ind}{var}.TextScaled = true{ts_stmt}\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    txt = luau_str(&rich_txt), fg = luau_c3(&l.fg, "#ffffff"),
                    al = al, ts_stmt = ts_stmt,
                ));
            } else if l.clickable && is_badge {
                let top_c3 = luau_c3(&l.bg_top, "#ffb830");
                let bot_c3 = luau_c3(&l.bg_bot, "#d97706");
                let out_hex = if l.accent.is_empty() { stroke_hex } else { &l.accent };
                out.push_str(&format!(
                    "{ind}local {var} = mkBtn({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {top}, {bot}, {brd}, {rad:.4}, {st:.4}, {rb}, {an}, {img}, {fg}, {tst}, {grot})\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    txt = luau_str(&badge_txt), top = top_c3, bot = bot_c3,
                    brd = luau_c3(out_hex, "#2c150b"),
                    rad = rad_s, st = st_s, rb = if is_rb { "true" } else { "false" },
                    an = luau_str(&l.anim), img = luau_str(img_url), fg = luau_c3(&l.fg, "#ffffff"), tst = t_stroke_arg, grot = grot,
                ));
                defer_shadow = wants_drop_shadow && !parent_has_layout;
                if is_stripes || is_studs || is_diag_stripes || is_gloss || has_lip || has_rim || has_shine_anim {
                    out.push_str(&format!("{ind}local {var}_bg = {var}:FindFirstChild(\"BgFill\")\n{ind}if {var}_bg and {var}_bg:IsA(\"GuiObject\") then\n", ind = sub_ind, var = var));
                    if is_stripes {
                        out.push_str(&format!("{ind}  addStripes({var}_bg, {top}, {bot}, {rad:.4}, {z}, {scnt})\n", ind = sub_ind, var = var, top = top_c3, bot = bot_c3, rad = rad_s, z = z, scnt = stripe_cnt));
                    }
                    if is_studs {
                        out.push_str(&format!("{ind}  addStuds({var}_bg, {rad:.4}, {z1}, {sc}, {sr})\n", ind = sub_ind, var = var, rad = rad_s, z1 = z + 1, sc = stud_cols, sr = stud_rows));
                    }
                    if is_diag_stripes {
                        out.push_str(&format!("{ind}  addDiagStripes({var}_bg, {z2})\n", ind = sub_ind, var = var, z2 = z + 2));
                    }
                    if is_gloss {
                        out.push_str(&format!("{ind}  addGloss({var}_bg, {rad:.4}, {z2})\n", ind = sub_ind, var = var, rad = rad_s, z2 = z + 2));
                    }
                    if has_lip {
                        out.push_str(&format!("{ind}  addLip({var}_bg, {lip}, {rad:.4}, {z2})\n", ind = sub_ind, var = var, lip = luau_c3(&l.lip, "#3a1c0e"), rad = rad_s, z2 = z + 2));
                    }
                    if has_shine_anim {
                        out.push_str(&format!("{ind}  addShineSweep({var}_bg, {z3})\n", ind = sub_ind, var = var, z3 = z + 3));
                    }
                    if has_rim {
                        out.push_str(&format!("{ind}  addInnerRim({var}_bg, {rim}, {rad:.4}, {z3}, {rw:.4}, {rh:.4}, {rt:.4})\n", ind = sub_ind, var = var, rim = luau_c3(&l.rim, "#ffffff"), rad = rad_s, z3 = z + 3, rw = rim_w, rh = rim_h, rt = rim_th));
                    }
                    out.push_str(&format!("{ind}end\n", ind = sub_ind));
                }
                if emit_close_vec {
                    out.push_str(&format!("{ind}addCloseX({var}, {fg}, {z4})\n", ind = sub_ind, var = var, fg = luau_c3(&l.fg, "#ffffff"), z4 = z + 4));
                }
            } else {
                let top_c3 = luau_c3(&l.bg_top, "#ffb830");
                let bot_c3 = luau_c3(&l.bg_bot, "#d97706");
                let out_hex = if is_badge {
                    if l.accent.is_empty() { stroke_hex } else { &l.accent }
                } else if !l.text_border.is_empty() {
                    &l.text_border
                } else if !l.accent.is_empty() {
                    &l.accent
                } else {
                    stroke_hex
                };
                out.push_str(&format!(
                    "{ind}local {var} = mkTxt({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {txt}, {fg}, {outc}, Enum.TextXAlignment.{al}, {ib}, {top}, {bot}, {rad:.4}, {st:.4}, {an}, {img}, {tst}, {grot})\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    txt = luau_str(&badge_txt), fg = luau_c3(&l.fg, "#ffffff"),
                    outc = luau_c3(out_hex, "#2c150b"),
                    al = al, ib = if is_badge { "true" } else { "false" },
                    top = top_c3, bot = bot_c3,
                    rad = rad_s, st = st_s, an = luau_str(&l.anim), img = luau_str(img_url), tst = t_stroke_arg, grot = grot,
                ));
                defer_shadow = is_badge && wants_drop_shadow && !parent_has_layout;
                if is_badge && (is_stripes || is_studs || is_diag_stripes || is_gloss || has_lip || has_rim || has_shine_anim) {
                    out.push_str(&format!("{ind}local {var}_bg = {var}:FindFirstChild(\"BgFill\")\n{ind}if {var}_bg and {var}_bg:IsA(\"GuiObject\") then\n", ind = sub_ind, var = var));
                    if is_stripes {
                        out.push_str(&format!("{ind}  addStripes({var}_bg, {top}, {bot}, {rad:.4}, {z}, {scnt})\n", ind = sub_ind, var = var, top = top_c3, bot = bot_c3, rad = rad_s, z = z, scnt = stripe_cnt));
                    }
                    if is_studs {
                        out.push_str(&format!("{ind}  addStuds({var}_bg, {rad:.4}, {z1}, {sc}, {sr})\n", ind = sub_ind, var = var, rad = rad_s, z1 = z + 1, sc = stud_cols, sr = stud_rows));
                    }
                    if is_diag_stripes {
                        out.push_str(&format!("{ind}  addDiagStripes({var}_bg, {z2})\n", ind = sub_ind, var = var, z2 = z + 2));
                    }
                    if is_gloss {
                        out.push_str(&format!("{ind}  addGloss({var}_bg, {rad:.4}, {z2})\n", ind = sub_ind, var = var, rad = rad_s, z2 = z + 2));
                    }
                    if has_lip {
                        out.push_str(&format!("{ind}  addLip({var}_bg, {lip}, {rad:.4}, {z2})\n", ind = sub_ind, var = var, lip = luau_c3(&l.lip, "#3a1c0e"), rad = rad_s, z2 = z + 2));
                    }
                    if has_shine_anim {
                        out.push_str(&format!("{ind}  addShineSweep({var}_bg, {z3})\n", ind = sub_ind, var = var, z3 = z + 3));
                    }
                    if has_rim {
                        out.push_str(&format!("{ind}  addInnerRim({var}_bg, {rim}, {rad:.4}, {z3}, {rw:.4}, {rh:.4}, {rt:.4})\n", ind = sub_ind, var = var, rim = luau_c3(&l.rim, "#ffffff"), rad = rad_s, z3 = z + 3, rw = rim_w, rh = rim_h, rt = rim_th));
                    }
                    out.push_str(&format!("{ind}end\n", ind = sub_ind));
                }
                if emit_close_vec {
                    out.push_str(&format!("{ind}addCloseX({var}, {fg}, {z4})\n", ind = sub_ind, var = var, fg = luau_c3(&l.fg, "#ffffff"), z4 = z + 4));
                }
            }
            if is_badge && !emit_close_vec {
                let lw_f = l.w.max(16) as f32;
                let lh_f = l.h.max(8) as f32;
                let eff_px = if l.font_px > 0.5 { l.font_px } else { (lh_f * 0.46).clamp(12.0, 24.0) };
                let target_h_px = (eff_px * 1.58).max(lh_f * 0.42).min(lh_f * 0.74);
                let lbl_h = (target_h_px / lh_f).clamp(0.38, 0.74);
                if !l.icon.is_empty() {
                    if badge_txt.is_empty() {
                        out.push_str(&format!(
                            "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, 0.50, 0.50, 0.58, 0.58, {z4}, false)\n\
                             {ind}{var}_ic.BackgroundTransparency = 1; Instance.new(\"UIAspectRatioConstraint\", {var}_ic).AspectRatio = 1\n\
                             {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z4})\n",
                            ind = sub_ind, var = var, z4 = z + 4,
                            ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                        ));
                    } else {
                        let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
                        let icon_px = (target_h_px * 0.90).clamp(13.0, lh_f * 0.54);
                        let est_txt_w = ((l.text.chars().count().max(1) as f32) * target_h_px * 0.58)
                            .max(super::font::styled_text_width_px(&l.text, eff_px, fstyle) as f32 * 1.45);
                        let gap_px = (icon_px * 0.34).clamp(5.0, 10.0);
                        let max_group_w = lw_f * 0.88;
                        let use_txt = est_txt_w.min((max_group_w - icon_px - gap_px).max(max_group_w * 0.52));
                        let total_w = icon_px + gap_px + use_txt;
                        let start_x = ((lw_f - total_w) * 0.5).max(lw_f * 0.05);
                        let ic_cx = ((start_x + icon_px * 0.5) / lw_f).clamp(0.08, 0.42);
                        let ic_w = (icon_px / lw_f).clamp(0.07, 0.40);
                        let ic_h = (icon_px / lh_f).clamp(0.32, 0.56);
                        let lb_left = start_x + icon_px + gap_px;
                        let lb_right = lw_f * 0.95;
                        let lb_w = ((lb_right - lb_left) / lw_f).clamp(0.34, 0.84);
                        let lb_cx = (((lb_left + lb_right) * 0.5) / lw_f).clamp(0.36, 0.86);
                        out.push_str(&format!(
                            "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, {icx:.4}, 0.50, {icw:.4}, {ich:.4}, {z4}, false)\n\
                             {ind}{var}_ic.BackgroundTransparency = 1; Instance.new(\"UIAspectRatioConstraint\", {var}_ic).AspectRatio = 1\n\
                             {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z4})\n\
                             {ind}local {var}_lb = {var}:FindFirstChild(\"Label\"); if {var}_lb and {var}_lb:IsA(\"TextLabel\") then {var}_lb.Position = UDim2.fromScale({lcx:.4}, 0.50); {var}_lb.Size = UDim2.fromScale({lbw:.4}, {lbh:.4}); {var}_lb.TextXAlignment = Enum.TextXAlignment.Left; {var}_lb.TextWrapped = false end\n",
                            ind = sub_ind, var = var, icx = ic_cx, icw = ic_w, ich = ic_h, z4 = z + 4,
                            ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                            lcx = lb_cx, lbw = lb_w, lbh = lbl_h,
                        ));
                    }
                } else if !badge_txt.is_empty() && l.font_px > 0.5 {
                    out.push_str(&format!(
                        "{ind}local {var}_lb = {var}:FindFirstChild(\"Label\"); if {var}_lb and {var}_lb:IsA(\"TextLabel\") then {var}_lb.Size = UDim2.fromScale(0.92, {lbh:.4}); {var}_lb.TextWrapped = false end\n",
                        ind = sub_ind, var = var, lbh = lbl_h,
                    ));
                }
            }
            // Scale-only font_px vertical parity: when a single-line TextLabel box is intentionally
            // much taller than its declared `font_px` (e.g. 17px label in a 36px slot), inset via Scale UIPadding
            // so `TextScaled = true` matches the 2D preview visual size without fixed-pixel UITextSizeConstraint.
            if !is_badge && l.font_px > 0.5 && !l.text.is_empty() && !l.text.contains('\n') && l.h > 8 {
                let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
                let single_line = super::font::styled_text_width_px(&l.text, l.font_px, fstyle) <= (l.w as f32 * 1.05).round() as i32;
                let target_line_h = l.font_px * 1.48;
                if single_line && target_line_h < (l.h as f32) * 0.85 {
                    let py = ((1.0 - target_line_h / (l.h as f32)) * 0.5).clamp(0.02, 0.35);
                    out.push_str(&format!("{ind}addPad({var}, 0.0000, {py:.4})\n", ind = sub_ind, var = var, py = py));
                }
            }
        }
        "icon3d" | "image" | "icon2d" | "path" => {
            let preset_name = l.preset.as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(if l.kind == "icon2d" && !l.icon.is_empty() { l.icon.as_str() } else { l.id.as_str() });
            let (iw, ih) = l.image_path
                .as_deref()
                .and_then(super::img_decode::probe_image_dimensions)
                .map(|(w, h)| (w as i32, h as i32))
                .unwrap_or((0, 0));
            let resolved_sl = l.resolve_slice_center(iw, ih);
            let sl = resolved_sl
                .map(|s| format!("Rect.new({}, {}, {}, {})", s[0], s[1], s[2], s[3]))
                .unwrap_or_else(|| "nil".into());
            let sl_scale = l.resolve_slice_scale(iw, ih);
            let sl_scale_tail = if resolved_sl.is_some() && (sl_scale - 1.0).abs() > 1e-4 {
                format!(", {:.4}", sl_scale)
            } else {
                String::new()
            };
            let mut img_extras = String::new();
            if l.opacity < 0.999 {
                img_extras.push_str(&format!("{ind}{var}.ImageTransparency = {:.3}\n", (1.0 - l.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0), ind = sub_ind, var = var));
            }
            if !l.tint.is_empty() {
                img_extras.push_str(&format!("{ind}{var}.ImageColor3 = {}\n", luau_c3(&l.tint, "#ffffff"), ind = sub_ind, var = var));
            }
            if !l.bg_top.is_empty() && !l.bg_bot.is_empty() && !l.bg_top.eq_ignore_ascii_case(&l.bg_bot) && !l.has_transparent_bg() {
                img_extras.push_str(&format!(
                    "{ind}addGrad({var}, {t}, {b}, false, {grot})\n",
                    ind = sub_ind, var = var, t = luau_c3(&l.bg_top, "#ffffff"), b = luau_c3(&l.bg_bot, "#ffffff"), grot = grot,
                ));
            }
            let shape_attr = if super::shapes::layer_is_vector_path(l) {
                format!("{ind}{var}:SetAttribute(\"MFShapePng\", {})\n", luau_str(&super::shapes::shape_rel_path(l, node.layer_idx)), ind = sub_ind, var = var)
            } else {
                String::new()
            };
            let scale_mode = l.effective_image_scale();
            if l.kind == "icon2d" && is_close_icon && img_url.is_empty() {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}:SetAttribute(\"MFKind\", \"icon2d\")\n\
                     {ind}addCloseX({var}, {fg}, {z1})\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z1 = z + 1,
                    fg = luau_c3(&l.fg, "#ffffff"),
                ));
                if !l.anim.is_empty() {
                    out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
                }
            } else if l.kind == "icon2d" && !l.icon.is_empty() && img_url.is_empty() {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}:SetAttribute(\"MFKind\", \"icon2d\"); {var}:SetAttribute(\"MeshForgePreset\", {pr})\n\
                     {ind}addVectorIcon({var}, {pr}, {fg}, {z1})\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z1 = z + 1,
                    pr = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                ));
                if !l.anim.is_empty() {
                    out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
                }
            } else if l.clickable {
                let scale_enum = match scale_mode {
                    "stretch" => "Enum.ScaleType.Stretch",
                    "crop" => "Enum.ScaleType.Crop",
                    "tile" => "Enum.ScaleType.Tile",
                    "slice" => "Enum.ScaleType.Slice",
                    _ => "Enum.ScaleType.Fit",
                };
                let slice_stmt = if scale_mode == "slice" {
                    resolved_sl
                        .map(|s| format!("; {var}.SliceCenter = Rect.new({}, {}, {}, {}); {var}.SliceScale = {:.4}", s[0], s[1], s[2], s[3], sl_scale))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"ImageButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}.AutoButtonColor = false; {var}.ScaleType = {sc}{sl_stmt}; {var}.Image = resolveImg({img})\n\
                     {ind}{var}:SetAttribute(\"MFKind\", {kd})\n{shape_attr}{img_extras}{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    sc = scale_enum, sl_stmt = slice_stmt,
                    img = luau_str(img_url), kd = luau_str(&l.kind),
                ));
            } else {
                out.push_str(&format!(
                    "{ind}local {var} = mkImg({nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {pr}, {img}, {sl}, {an}, {sm}, false{slsc})\n{ind}{var}:SetAttribute(\"MFKind\", {kd})\n{shape_attr}{img_extras}{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                    pr = luau_str(preset_name), img = luau_str(img_url), sl = sl, an = luau_str(&l.anim),
                    sm = luau_str(scale_mode), slsc = sl_scale_tail, kd = luau_str(&l.kind),
                ));
            }
        }
        "slot" => {
            let clip_stmt = if l.clip_children { format!("; {var}.ClipsDescendants = true") } else { String::new() };
            let bevel_stmt = if l.bevel { format!("; addInnerBevel({var}, {rad:.4}, {sq})", var = var, rad = rad_s, sq = if is_square_bevel { "true" } else { "false" }) } else { String::new() };
            let slot_icon_stmt = if img_url.is_empty() && !l.icon.is_empty() {
                format!(
                    "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, 0.5, 0.5, 0.68, 0.68, {z2}, false); {var}_ic.BackgroundTransparency = 1\n\
                     {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z3})\n",
                    ind = sub_ind, var = var, z2 = z + 2, z3 = z + 3,
                    ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                )
            } else {
                format!(
                    "{ind}mkImg(\"Icon\", {var}, 0.5, 0.5, 0.78, 0.78, {z2}, {pr}, {img}, nil, \"\", \"fit\", false)\n",
                    ind = sub_ind, var = var, z2 = z + 2,
                    pr = luau_str(l.preset.as_deref().unwrap_or("")), img = luau_str(img_url),
                )
            };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255, 255, 255); {var}:SetAttribute(\"MFKind\", \"slot\"){clip_stmt}\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, {rb}, {grot}){bevel_stmt}\n",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                rad = rad_s, st = st_s,
                brd = luau_c3(stroke_hex, "#2c150b"),
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                rb = if is_rb { "true" } else { "false" }, grot = grot,
            ));
            if is_studs {
                out.push_str(&format!("{ind}addStuds({var}, {rad:.4}, {z1}, {sc}, {sr})\n", ind = sub_ind, var = var, rad = rad_s, z1 = z + 1, sc = stud_cols, sr = stud_rows));
            }
            if has_rim {
                out.push_str(&format!("{ind}addInnerRim({var}, {rim}, {rad:.4}, {z2}, {rw:.4}, {rh:.4}, {rt:.4})\n", ind = sub_ind, var = var, rim = luau_c3(&l.rim, "#ffffff"), rad = rad_s, z2 = z + 2, rw = rim_w, rh = rim_h, rt = rim_th));
            }
            if is_rb {
                out.push_str(&format!("{ind}{var}:SetAttribute(\"Pattern\", \"rainbow\")\n", ind = sub_ind, var = var));
            }
            out.push_str(&slot_icon_stmt);
            defer_shadow = !parent_has_layout && wants_drop_shadow;
            let qty_txt = if !l.extra.is_empty() { &l.extra } else if !l.sub_text.is_empty() { &l.sub_text } else { "" };
            let slot_title = if !qty_txt.is_empty() { &l.text } else { "" };
            let eff_qty = if !qty_txt.is_empty() { qty_txt } else { &l.text };
            if !slot_title.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Label\", {var}, 0.50, 0.14, 0.88, 0.24, {z4}, {txt}, {fg}, {sc}, Enum.TextXAlignment.Center, {tst})\n",
                    ind = sub_ind, var = var, z4 = z + 4, txt = luau_str(slot_title),
                    fg = luau_c3(&l.fg, "#ffffff"), sc = luau_c3(t_stroke_hex, "#2c150b"), tst = t_stroke_arg,
                ));
            }
            if !eff_qty.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Qty\", {var}, 0.72, 0.82, 0.46, 0.28, {z4}, {txt}, {fg}, {sc}, Enum.TextXAlignment.Right, {tst})\n",
                    ind = sub_ind, var = var, z4 = z + 4, txt = luau_str(eff_qty),
                    fg = luau_c3(&l.fg, "#ffffff"), sc = luau_c3(t_stroke_hex, "#2c150b"), tst = t_stroke_arg,
                ));
            }
        }
        "input" => {
            let txt_sz_code = format!("{var}.TextScaled = true");
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextBox\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.PlaceholderText = {txt}; {var}.Text = \"\"; {var}.FontFace = THEME_FONT\n\
                 {ind}{var}.TextColor3 = {fg}; {var}.PlaceholderColor3 = Color3.fromRGB(203, 213, 225); {txt_sz}; {var}.TextXAlignment = Enum.TextXAlignment.Left; {var}.ClearTextOnFocus = false; {var}:SetAttribute(\"MFKind\", \"input\")\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addPad({var}, 0.04, 0.16)\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, rad = rad_s, st = st_s, txt_sz = txt_sz_code,
                bg = luau_c3(&l.bg_top, "#1e1612"), txt = luau_str(&l.text),
                fg = luau_c3(&l.fg, "#ffffff"), brd = luau_c3(stroke_hex, "#2c150b"),
            ));
        }
        "toggle" => {
            let checked = l.value >= 0.5;
            let on_c3 = luau_c3(&l.accent, "#22c55e");
            let off_c3 = luau_c3(&l.bg_top, "#334155");
            let t_lbl_h = if l.font_px > 0.5 { ((l.font_px * 1.38) / (l.h.max(8) as f32)).clamp(0.36, 0.52) } else { 0.46 };
            if l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT; {var}.BackgroundColor3 = {bg}; {var}:SetAttribute(\"MFKind\", \"toggle\"); {var}:SetAttribute(\"Checked\", {chk}); {var}:SetAttribute(\"CheckedColor\", {onc}); {var}:SetAttribute(\"UncheckedColor\", {offc})\n\
                     {ind}addCorner({var}, 0.5); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", {var}, {kx}, 0.5, 0.44, 0.82, {z2}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5)\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, st = st_s,
                    bg = if checked { &on_c3 } else { &off_c3 }, onc = &on_c3, offc = &off_c3,
                    chk = if checked { "true" } else { "false" },
                    brd = luau_c3(stroke_hex, "#2c150b"), kx = if checked { "0.73" } else { "0.27" },
                ));
            } else {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT; {var}.BackgroundTransparency = 1; {var}:SetAttribute(\"MFKind\", \"toggle\"); {var}:SetAttribute(\"Checked\", {chk}); {var}:SetAttribute(\"CheckedColor\", {onc}); {var}:SetAttribute(\"UncheckedColor\", {offc})\n\
                     {ind}mkLabel(\"Label\", {var}, 0.36, 0.5, 0.72, {tlh:.4}, {z2}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Left, {tst})\n\
                     {ind}local trk = makeEl(\"Frame\", \"Track\", {var}, 0.90, 0.5, 0.19, 0.68, {z2}, false); trk.BackgroundColor3 = {bg}; Instance.new(\"UIAspectRatioConstraint\", trk).AspectRatio = 1.9; addCorner(trk, 0.5); addStroke(trk, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", trk, {kx}, 0.5, 0.44, 0.82, {z3}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5)\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, st = st_s, tlh = t_lbl_h,
                    txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"), tst = t_stroke_arg,
                    bg = if checked { &on_c3 } else { &off_c3 }, onc = &on_c3, offc = &off_c3,
                    chk = if checked { "true" } else { "false" },
                    brd = luau_c3(stroke_hex, "#2c150b"), kx = if checked { "0.73" } else { "0.27" },
                ));
            }
        }
        "slider" => {
            let pct = l.value.clamp(0.0, 1.0);
            let s_lbl_h = if l.font_px > 0.5 { ((l.font_px * 1.44) / (l.h.max(8) as f32)).clamp(0.36, 0.48) } else { 0.42 };
            let acc_c3 = luau_c3(&l.accent, "#38bdf8");
            if l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundColor3 = {bg}; {var}:SetAttribute(\"MFKind\", \"slider\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                     {ind}addCorner({var}, 0.5); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local fl: Frame = findOrNew(\"Frame\", \"Fill\", {var}); fl.AnchorPoint = Vector2.new(0, 0.5); fl.Position = UDim2.fromScale(0, 0.5); fl.Size = UDim2.fromScale({pct:.3}, 1); fl.BorderSizePixel = 0; fl.Active = false; fl.ZIndex = {z2}; fl.BackgroundColor3 = {acc}; addCorner(fl, 0.5)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", {var}, {pct:.3}, 0.5, 0.12, 2.20, {z3}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5); addStroke(kn, {acc}, 0.19, Enum.ApplyStrokeMode.Border)\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2,
                    bg = luau_c3(&l.bg_top, "#334155"), pct = pct,
                    brd = luau_c3(stroke_hex, "#475569"), st = st_s, acc = acc_c3,
                ));
            } else {
                out.push_str(&format!(
                    "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                     {ind}{var}.BackgroundTransparency = 1; {var}:SetAttribute(\"MFKind\", \"slider\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                     {ind}mkLabel(\"Label\", {var}, 0.5, 0.30, 1.0, {slh:.4}, {z2}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Left, {tst})\n\
                     {ind}local trk = makeEl(\"Frame\", \"Track\", {var}, 0.5, 0.72, 1.0, 0.20, {z2}, true); trk.BackgroundColor3 = Color3.fromRGB(51, 65, 85); addCorner(trk, 0.5); addStroke(trk, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                     {ind}local fl: Frame = findOrNew(\"Frame\", \"Fill\", trk); fl.AnchorPoint = Vector2.new(0, 0.5); fl.Position = UDim2.fromScale(0, 0.5); fl.Size = UDim2.fromScale({pct:.3}, 1); fl.BorderSizePixel = 0; fl.Active = false; fl.ZIndex = {z3}; fl.BackgroundColor3 = {acc}; addCorner(fl, 0.5)\n\
                     {ind}local kn = makeEl(\"Frame\", \"Knob\", trk, {pct:.3}, 0.5, 0.12, 2.20, {z4}, false); kn.BackgroundColor3 = Color3.fromRGB(255,255,255); Instance.new(\"UIAspectRatioConstraint\", kn).AspectRatio = 1; addCorner(kn, 0.5); addStroke(kn, {acc}, 0.19, Enum.ApplyStrokeMode.Border)\n{rot_stmt}",
                    ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                    cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, z4 = z + 3, slh = s_lbl_h,
                    txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"), tst = t_stroke_arg,
                    pct = pct, brd = luau_c3(stroke_hex, "#475569"), st = st_s, acc = acc_c3,
                ));
            }
        }
        "radial" => {
            let pct = l.value.clamp(0.0, 1.0);
            let r_rot = (pct * 360.0).min(180.0);
            let l_rot = 180.0 + (pct * 360.0 - 180.0).clamp(0.0, 180.0);
            let r_vis = if pct > 0.001 { "true" } else { "false" };
            let l_vis = if pct > 0.5 { "true" } else { "false" };
            let bg_c3 = luau_c3(&l.bg_top, "#121c2c");
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.BackgroundTransparency = 0.25; {var}:SetAttribute(\"MFKind\", \"radial\"); {var}:SetAttribute(\"Value\", {pct:.3})\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1; addCorner({var}, 0.5)\n\
                 {ind}local rc = makeEl(\"Frame\", \"RightClip\", {var}, 0.748, 0.5, 0.504, 1, {z2}, false); rc.BackgroundTransparency = 1; rc.ClipsDescendants = true; rc.Visible = {rvis}\n\
                 {ind}local rf = makeEl(\"Frame\", \"Fill\", rc, 0.004, 0.5, 1.984, 1, {z2}, false); rf.BackgroundColor3 = {acc}; addCorner(rf, 0.5); addRadialMask(rf, {rrot:.1})\n\
                 {ind}local lc = makeEl(\"Frame\", \"LeftClip\", {var}, 0.252, 0.5, 0.504, 1, {z2}, false); lc.BackgroundTransparency = 1; lc.ClipsDescendants = true; lc.Visible = {lvis}\n\
                 {ind}local lf = makeEl(\"Frame\", \"Fill\", lc, 0.996, 0.5, 1.984, 1, {z2}, false); lf.BackgroundColor3 = {acc}; addCorner(lf, 0.5); addRadialMask(lf, {lrot:.1})\n\
                 {ind}local hole = makeEl(\"Frame\", \"CenterMask\", {var}, 0.5, 0.5, 0.70, 0.70, {z3}, false); hole.BackgroundColor3 = {bg}; addCorner(hole, 0.5)\n\
                 {ind}mkLabel(\"Label\", hole, 0.5, 0.5, 0.86, 0.52, {z4}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Center, 0.075)\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2, z4 = z + 3,
                bg = bg_c3, pct = pct, rvis = r_vis, lvis = l_vis, rrot = r_rot, lrot = l_rot,
                acc = luau_c3(&l.accent, &spec.theme.card_corner_accent),
                txt = luau_str(&l.text), fg = luau_c3(&l.fg, "#ffffff"),
            ));
        }
        "cooldown_radial" => {
            let pct = l.value.clamp(0.0, 1.0);
            let r_rot = (pct * 360.0).min(180.0);
            let l_rot = 180.0 + (pct * 360.0 - 180.0).clamp(0.0, 180.0);
            let r_vis = if pct > 0.001 { "true" } else { "false" };
            let l_vis = if pct > 0.5 { "true" } else { "false" };
            let is_dis = l.state == "disabled";
            let cd_icon_stmt = if img_url.is_empty() && !l.icon.is_empty() {
                format!(
                    "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, 0.5, 0.5, 0.62, 0.62, {z2}, false); {var}_ic.BackgroundTransparency = 1\n\
                     {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z2})\n",
                    ind = sub_ind, var = var, z2 = z + 1, ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                )
            } else {
                format!(
                    "{ind}mkImg(\"Icon\", {var}, 0.5, 0.5, 0.76, 0.76, {z2}, {pr}, {img}, nil, \"\", \"fit\", false)\n",
                    ind = sub_ind, var = var, z2 = z + 1,
                    pr = luau_str(l.preset.as_deref().unwrap_or("")), img = luau_str(img_url),
                )
            };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                 {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT; {var}.BackgroundTransparency = 1; {var}.ClipsDescendants = true\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"cooldown_radial\"); {var}:SetAttribute(\"MFState\", {stt}); {var}:SetAttribute(\"Disabled\", {dis}); {var}:SetAttribute(\"Value\", {pct:.3}); {var}:SetAttribute(\"CooldownDuration\", 0)\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1; addCorner({var}, {rad:.4}); addStroke({var}, {acc}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local {var}_bg = makeEl(\"Frame\", \"BgFill\", {var}, 0.5, 0.5, 1, 1, {z}, false); {var}_bg.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner({var}_bg, {rad:.4}); addGrad({var}_bg, {top}, {bot}, false)\n\
                 {cd_icon}\
                 {ind}local rc = makeEl(\"Frame\", \"RightClip\", {var}, 0.748, 0.5, 0.504, 1, {z3}, false); rc.BackgroundTransparency = 1; rc.ClipsDescendants = true; rc.Visible = {rvis}\n\
                 {ind}local rf = makeEl(\"Frame\", \"Fill\", rc, 0.004, 0.5, 2.8, 1.4, {z3}, false); rf.BackgroundColor3 = Color3.fromRGB(2,6,18); rf.BackgroundTransparency = 0.12; addRadialMask(rf, {rrot:.1})\n\
                 {ind}local lc = makeEl(\"Frame\", \"LeftClip\", {var}, 0.252, 0.5, 0.504, 1, {z3}, false); lc.BackgroundTransparency = 1; lc.ClipsDescendants = true; lc.Visible = {lvis}\n\
                 {ind}local lf = makeEl(\"Frame\", \"Fill\", lc, 0.996, 0.5, 2.8, 1.4, {z3}, false); lf.BackgroundColor3 = Color3.fromRGB(2,6,18); lf.BackgroundTransparency = 0.12; addRadialMask(lf, {lrot:.1})\n\
                 {ind}mkLabel(\"CooldownLabel\", {var}, 0.5, 0.5, 0.84, 0.36, {z4}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Center, 0.11)\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, z3 = z + 2, z4 = z + 3,
                stt = luau_str(&l.state), dis = if is_dis { "true" } else { "false" }, pct = pct,
                rvis = r_vis, lvis = l_vis, rrot = r_rot, lrot = l_rot,
                rad = rad_s, st = st_s, acc = luau_c3(&l.accent, "#38bdf8"),
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                cd_icon = cd_icon_stmt,
                txt = luau_str(if !l.sub_text.is_empty() { &l.sub_text } else { &l.text }),
                fg = luau_c3(&l.fg, "#ffffff"),
            ));
        }
        "viewport" => {
            let bg_tr = (1.0 - l.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"ViewportFrame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = {bg}; {var}.BackgroundTransparency = {tr:.2}; {var}.ClipsDescendants = true\n\
                 {ind}{var}.Ambient = Color3.fromRGB(205, 215, 232); {var}.LightColor = Color3.fromRGB(255, 248, 235); {var}.LightDirection = Vector3.new(-1, -1, -1)\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"viewport\"); {var}:SetAttribute(\"MeshForgePreset\", {pr})\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n\
                 {ind}local {var}_cam = Instance.new(\"Camera\"); {var}_cam.Name = \"Camera\"; {var}_cam.FieldOfView = 38; {var}_cam.Parent = {var}; {var}.CurrentCamera = {var}_cam\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                bg = luau_c3(&l.bg_top, "#080d18"), tr = bg_tr,
                pr = luau_str(l.preset.as_deref().unwrap_or("")),
                rad = rad_s, brd = luau_c3(stroke_hex, &l.accent), st = st_s,
            ));
        }
        "viewport_card" => {
            let is_dis = l.state == "disabled";
            let bevel_stmt = if l.bevel { format!("; addInnerBevel({var}, {rad:.4}, {sq})", var = var, rad = rad_s, sq = if is_square_bevel { "true" } else { "false" }) } else { String::new() };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                 {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT; {var}.BackgroundTransparency = 1; {var}.ClipsDescendants = true\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"viewport_card\"); {var}:SetAttribute(\"MFState\", {stt}); {var}:SetAttribute(\"Disabled\", {dis}); {var}:SetAttribute(\"MeshForgePreset\", {pr})\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {acc}, {st:.4}, Enum.ApplyStrokeMode.Border){bevel_stmt}\n\
                 {ind}local {var}_bg = makeEl(\"Frame\", \"BgFill\", {var}, 0.5, 0.5, 1, 1, {z}, false); {var}_bg.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner({var}_bg, {rad:.4}); addGrad({var}_bg, {top}, {bot}, false)\n\
                 {ind}local vp = makeEl(\"ViewportFrame\", \"Viewport\", {var}, 0.5, 0.39, 0.88, 0.66, {z2}, false)\n\
                 {ind}vp.BackgroundColor3 = Color3.fromRGB(8, 13, 24); vp.BackgroundTransparency = 0.22; vp.Ambient = Color3.fromRGB(200, 210, 230); vp.LightColor = Color3.fromRGB(255, 248, 235); vp:SetAttribute(\"MeshForgePreset\", {pr}); addCorner(vp, {rad:.4})\n\
                 {ind}mkLabel(\"Title\", {var}, 0.5, 0.80, 0.90, 0.16, {z3}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Center, {tst})\n\
                 {ind}mkLabel(\"Rarity\", {var}, 0.5, 0.92, 0.86, 0.12, {z3}, {sub}, {acc}, {brd}, Enum.TextXAlignment.Center, {tst})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, z2 = z + 1, z3 = z + 2,
                stt = luau_str(&l.state), dis = if is_dis { "true" } else { "false" },
                pr = luau_str(l.preset.as_deref().unwrap_or("")),
                rad = rad_s, st = st_s, acc = luau_c3(&l.accent, "#38bdf8"),
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                txt = luau_str(&l.text), sub = luau_str(&l.sub_text),
                fg = luau_c3(&l.fg, "#ffffff"), brd = luau_c3(stroke_hex, "#0b1120"), tst = t_stroke_arg,
            ));
        }
        "divider" => {
            let line_col = if !l.accent.is_empty() { &l.accent } else if !l.border.is_empty() { &l.border } else if !l.bg_top.is_empty() { &l.bg_top } else { "#475569" };
            let bg_tr = (1.0 - l.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = {col}; {var}.BackgroundTransparency = {tr:.2}; {var}:SetAttribute(\"MFKind\", \"divider\"); addCorner({var}, 0.5)\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z,
                col = luau_c3(line_col, "#475569"), tr = bg_tr,
            ));
        }
        "skill_node" => {
            let is_dis = l.state == "disabled";
            let sk_rad = if l.radius_explicit || l.radius_px > 0 { rad_s } else { 0.22 };
            let sk_icon_stmt = if img_url.is_empty() && !l.icon.is_empty() {
                format!(
                    "{ind}local {var}_ic = makeEl(\"Frame\", \"Icon\", {var}, 0.5, 0.40, 0.50, 0.50, {z2}, false); {var}_ic.BackgroundTransparency = 1\n\
                     {ind}addVectorIcon({var}_ic, {ico}, {fg}, {z2})\n",
                    ind = sub_ind, var = var, z2 = z + 1, ico = luau_str(&l.icon), fg = luau_c3(&l.fg, "#ffffff"),
                )
            } else if !img_url.is_empty() {
                format!(
                    "{ind}mkImg(\"Icon\", {var}, 0.5, 0.40, 0.58, 0.58, {z2}, {pr}, {img}, nil, \"\", \"fit\", false)\n",
                    ind = sub_ind, var = var, z2 = z + 1,
                    pr = luau_str(l.preset.as_deref().unwrap_or("")), img = luau_str(img_url),
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"TextButton\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, true)\n\
                 {ind}{var}.AutoButtonColor = false; {var}.Text = \"\"; {var}.FontFace = THEME_FONT; {var}.BackgroundColor3 = Color3.fromRGB(255,255,255)\n\
                 {ind}{var}:SetAttribute(\"MFKind\", \"skill_node\"); {var}:SetAttribute(\"Disabled\", {dis})\n\
                 {ind}Instance.new(\"UIAspectRatioConstraint\", {var}).AspectRatio = 1; addCorner({var}, {srad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, {rb}, {grot})\n{sk_icon}{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, dis = if is_dis { "true" } else { "false" },
                srad = sk_rad, brd = luau_c3(stroke_hex, "#38bdf8"), st = st_s,
                top = luau_c3(&l.bg_top, &spec.theme.card_bg_top), bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                rb = if is_rb { "true" } else { "false" }, grot = grot, sk_icon = sk_icon_stmt,
            ));
            if !l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Label\", {var}, 0.5, 0.81, 0.88, 0.24, {z3}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Center, 0.08)\n",
                    ind = sub_ind, var = var, z3 = z + 2, txt = luau_str(&rich_txt),
                    fg = luau_c3(&l.fg, "#ffffff"),
                ));
            }
        }
        "tooltip" | "dialogue" => {
            let bg_tr = (1.0 - l.opacity.clamp(0.0, 1.0) * l.bg_alpha()).clamp(0.0, 1.0);
            let tip_h = if l.font_px > 0.5 { ((l.font_px * 1.42) / (l.h.max(8) as f32)).clamp(0.36, 0.58) } else { 0.54 };
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"Frame\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, false)\n\
                 {ind}{var}.BackgroundColor3 = Color3.fromRGB(255,255,255); {var}.BackgroundTransparency = {tr:.2}; {var}:SetAttribute(\"MFKind\", {kd})\n\
                 {ind}addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border); addGrad({var}, {top}, {bot}, false, {grot})\n{rot_stmt}",
                ind = sub_ind, var = var, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, tr = bg_tr, kd = luau_str(&l.kind),
                rad = rad_s, brd = luau_c3(stroke_hex, "#38bdf8"), st = st_s,
                top = luau_c3(&l.bg_top, "#121826"), bot = luau_c3(&l.bg_bot, "#090d16"), grot = grot,
            ));
            if !l.sub_text.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Title\", {var}, 0.5, 0.24, 0.90, 0.28, {z2}, {sub}, {acc}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Left, {tst})\n",
                    ind = sub_ind, var = var, z2 = z + 1, sub = luau_str(&l.sub_text),
                    acc = luau_c3(&l.accent, "#38bdf8"), tst = t_stroke_arg,
                ));
                if !l.text.is_empty() {
                    out.push_str(&format!(
                        "{ind}mkLabel(\"Label\", {var}, 0.5, 0.66, 0.90, 0.46, {z2}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Left, {tst})\n",
                        ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&rich_txt),
                        fg = luau_c3(&l.fg, "#f8fafc"), tst = t_stroke_arg,
                    ));
                }
            } else if !l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Label\", {var}, 0.5, 0.5, 0.90, {th:.4}, {z2}, {txt}, {fg}, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Left, {tst})\n",
                    ind = sub_ind, var = var, th = tip_h, z2 = z + 1, txt = luau_str(&rich_txt),
                    fg = luau_c3(&l.fg, "#f8fafc"), tst = t_stroke_arg,
                ));
            }
        }
        _ => {
            let cls = if l.clickable { "TextButton" } else { "Frame" };
            let bg_trans = (1.0 - l.opacity.clamp(0.0, 1.0) * l.bg_alpha()).clamp(0.0, 1.0);
            let is_transparent_bg = l.opacity <= 0.001 || bg_trans >= 0.99;
            let has_explicit_border = !l.stroke_none && (!l.border.is_empty() || (l.stroke_explicit && l.stroke_px > 0));
            out.push_str(&format!(
                "{ind}local {var} = makeEl(\"{cls}\", {nm}, {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {z}, {act})\n{rot_stmt}",
                ind = sub_ind, var = var, cls = cls, nm = luau_str(node_name), p = p_expr,
                cx = cx, cy = cy, ws = ws, hs = hs, z = z, act = if l.clickable { "true" } else { "false" },
            ));
            if cls == "TextButton" {
                out.push_str(&format!("{ind}{var}.Text = \"\"; {var}.AutoButtonColor = false; {var}.FontFace = THEME_FONT\n", ind = sub_ind, var = var));
            }
            if l.clip_children {
                out.push_str(&format!("{ind}{var}.ClipsDescendants = true\n", ind = sub_ind, var = var));
            }
            if is_transparent_bg && !has_explicit_border {
                out.push_str(&format!("{ind}{var}.BackgroundTransparency = 1\n", ind = sub_ind, var = var));
            } else if is_transparent_bg {
                out.push_str(&format!("{ind}{var}.BackgroundTransparency = 1\n", ind = sub_ind, var = var));
                if !(l.radius_explicit && l.radius_px == 0) {
                    out.push_str(&format!("{ind}addCorner({var}, {rad:.4})\n", ind = sub_ind, var = var, rad = rad_s));
                }
                if st_s > 0.0 {
                    out.push_str(&format!("{ind}addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n", ind = sub_ind, var = var, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s));
                }
            } else {
                out.push_str(&format!(
                    "{ind}{var}.BackgroundColor3 = {bg}; {var}.BackgroundTransparency = {tr:.2}; addCorner({var}, {rad:.4}); addStroke({var}, {brd}, {st:.4}, Enum.ApplyStrokeMode.Border)\n",
                    ind = sub_ind, var = var,
                    bg = luau_c3(&l.bg_top, &spec.theme.card_bg_top), tr = bg_trans,
                    rad = rad_s, brd = luau_c3(stroke_hex, "#2c150b"), st = st_s,
                ));
            }
            if !l.text.is_empty() {
                out.push_str(&format!(
                    "{ind}mkLabel(\"Label\", {var}, 0.5, 0.5, 0.88, 0.74, {z2}, {txt}, {fg}, {brd}, Enum.TextXAlignment.Center, {tst})\n",
                    ind = sub_ind, var = var, z2 = z + 1, txt = luau_str(&rich_txt),
                    fg = luau_c3(&l.fg, "#ffffff"), brd = luau_c3(t_stroke_hex, "#2c150b"), tst = t_stroke_arg,
                ));
            }
        }
    }
    let rpath_parent_is_canvas = (px - parent_rect.0).abs() < 0.5
        && (py - parent_rect.1).abs() < 0.5
        && (pw - parent_rect.2).abs() < 0.5
        && (ph - parent_rect.3).abs() < 0.5;
    let apply_hud_anchor = is_hud_root
        && (l.roblox_path.is_none() || (!l.anchor.is_empty() && rpath_parent_is_canvas))
        && l.w > 0
        && l.h > 0
        && !(ws >= 0.90 && hs >= 0.90)
        && l.role != "backdrop"
        && !l.anchor.eq_ignore_ascii_case("fill");
    if apply_hud_anchor {
        let (ax, ay): (f32, f32) = match l.anchor.trim().to_ascii_lowercase().as_str() {
            "tl" | "top_left" => (0.0, 0.0),
            "tc" | "top_center" | "top" => (0.5, 0.0),
            "tr" | "top_right" => (1.0, 0.0),
            "ml" | "mid_left" | "left" => (0.0, 0.5),
            "c" | "cc" | "mc" | "center" | "mid" | "middle" => (0.5, 0.5),
            "mr" | "mid_right" | "right" => (1.0, 0.5),
            "bl" | "bot_left" | "bottom_left" => (0.0, 1.0),
            "bc" | "bot_center" | "bottom_center" | "bottom" => (0.5, 1.0),
            "br" | "bot_right" | "bottom_right" => (1.0, 1.0),
            _ => {
                let ax_i = if cx < 0.35 { 0.0 } else if cx > 0.65 { 1.0 } else { 0.5 };
                let ay_i = if cy < 0.35 { 0.0 } else if cy > 0.65 { 1.0 } else { 0.5 };
                (ax_i, ay_i)
            }
        };
        let hud_px = (l.x as f32 - px + l.w as f32 * ax) / pw.max(1.0);
        let hud_py = (l.y as f32 - py + l.h as f32 * ay) / ph.max(1.0);
        out.push_str(&format!(
            "{ind}{var}.AnchorPoint = Vector2.new({ax:.1}, {ay:.1}); {var}.Position = UDim2.fromScale({hpx:.5}, {hpy:.5})\n",
            ind = sub_ind, var = var, ax = ax, ay = ay, hpx = hud_px, hpy = hud_py,
        ));
    }
    if l.aspect_ratio > 0.01 {
        let dom_axis = if matches!(parent_layout_kind, "hstack" | "flex_row" | "row") {
            "Enum.DominantAxis.Height"
        } else {
            "Enum.DominantAxis.Width"
        };
        out.push_str(&format!(
            "{ind}addAspect({var}, {ar:.4}, {dom})\n",
            ind = sub_ind, var = var, ar = l.aspect_ratio, dom = dom_axis,
        ));
    } else if apply_hud_anchor {
        let hud_ar = (l.w as f32 / l.h.max(1) as f32).clamp(0.1, 20.0);
        out.push_str(&format!(
            "{ind}addAspect({var}, {ar:.4}, Enum.DominantAxis.Width)\n",
            ind = sub_ind, var = var, ar = hud_ar,
        ));
    }
    if defer_shadow {
        out.push_str(&format!(
            "{ind}addDropShadow({nm} .. \"_Shadow\", {p}, {cx:.5}, {cy:.5}, {ws:.5}, {hs:.5}, {zs}, {rad:.4}, {shc}, {var}, {gop:.3}, {gsp:.4})\n",
            ind = sub_ind, nm = luau_str(node_name), p = p_expr,
            cx = cx, cy = cy, ws = ws, hs = hs, zs = z.saturating_sub(1), rad = rad_s, shc = shadow_c3,
            var = var, gop = eff_glow_op, gsp = eff_glow_spread,
        ));
    }
    if !l.anim.is_empty() {
        out.push_str(&format!("{ind}{var}:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim), ind = sub_ind, var = var));
    }
    if !l.action.is_empty() {
        out.push_str(&format!("{ind}{var}:SetAttribute(\"MFAction\", {})\n", luau_str(&l.action), ind = sub_ind, var = var));
    }
    if !l.tab_group.is_empty() {
        out.push_str(&format!("{ind}{var}:SetAttribute(\"MFTabGroup\", {})\n", luau_str(&l.tab_group), ind = sub_ind, var = var));
    }
    if !l.tab_page.is_empty() {
        out.push_str(&format!("{ind}{var}:SetAttribute(\"MFTabPage\", {})\n", luau_str(&l.tab_page), ind = sub_ind, var = var));
    }
    if !l.hotkey.is_empty() {
        out.push_str(&format!("{ind}{var}:SetAttribute(\"MFHotkey\", {})\n", luau_str(&l.hotkey), ind = sub_ind, var = var));
    }
    if !l.state.is_empty() {
        out.push_str(&format!("{ind}{var}:SetAttribute(\"MFState\", {})\n", luau_str(&l.state), ind = sub_ind, var = var));
        if l.state.eq_ignore_ascii_case("disabled") {
            out.push_str(&format!("{ind}{var}:SetAttribute(\"Disabled\", true)\n", ind = sub_ind, var = var));
        }
    }
    if l.start_hidden {
        out.push_str(&format!("{ind}{var}.Visible = false\n", ind = sub_ind, var = var));
    }
    if l.hide_on_touch {
        out.push_str(&format!(
            "{ind}{var}:SetAttribute(\"HideOnTouch\", true)\n\
             {ind}if UserInputService.TouchEnabled and not UserInputService.KeyboardEnabled then {var}.Visible = false end\n",
            ind = sub_ind, var = var,
        ));
    }
    if let Some(ord) = layout_order {
        out.push_str(&format!("{ind}{var}.LayoutOrder = {ord}\n", ind = sub_ind, var = var, ord = ord));
    }
    out.push_str(&format!("{}end\n", indent));
}

