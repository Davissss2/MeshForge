// Scale-Only (Offset = 0) Roblox XML (.rbxmx) ScreenGui Exporter
// Supports mode=hud (transparent 1.0x1.0 full-screen root) & mode=modal (ModalBackdrop + centered window)

use std::collections::HashMap;

use crate::textures::hex_to_rgb_f32;
use super::font::rich_to_roblox_richtext;
use super::roblox_runtime::build_ui_animator_luau;
use super::roblox_script::{
    build_rpath_rect_map, build_spatial_tree, is_modal_spec, layer_corner_scale, layer_stroke_scale,
    resolve_rpath_parent_rect, safe_ident, TreeNode,
};
use super::types::UiGridSpec;

fn xml_esc(s: &str) -> String {
    s.replace('⏣', "R$")
        .replace('¤', "R$")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn rbx_xml_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("<R>{:.3}</R><G>{:.3}</G><B>{:.3}</B>", r, g, b)
}

fn rbx_scale_udim2(xs: f32, ys: f32) -> String {
    format!("<XS>{:.5}</XS><XO>0</XO><YS>{:.5}</YS><YO>0</YO>", xs, ys)
}

fn emit_rbxmx_node(
    out: &mut String,
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    ni: usize,
    parent_rect: (f32, f32, f32, f32),
    rpath_rects: &HashMap<String, (f32, f32, f32, f32)>,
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
        "viewport" => "ViewportFrame",
        _ => "Frame",
    };
    let (px, py, pw, ph) = resolve_rpath_parent_rect(l.roblox_path.as_deref(), rpath_rects, parent_rect);
    let ws = l.w as f32 / pw.max(1.0);
    let hs = l.h as f32 / ph.max(1.0);
    // AnchorPoint = (0.5, 0.5) center-aligned Scale-only Position
    let cx = (l.x as f32 - px) / pw.max(1.0) + ws * 0.5;
    let cy = (l.y as f32 - py) / ph.max(1.0) + hs * 0.5;
    let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
    let brd = if l.border.is_empty() { spec.theme.harmonic_stroke_hex() } else { &l.border };
    let fg = if l.fg.is_empty() { "#ffffff" } else { &l.fg };
    let r_scale = layer_corner_scale(l);
    let st_scale = layer_stroke_scale(l);
    let invisible = l.opacity <= 0.001;
    let bg_trans = if invisible || matches!(l.kind.as_str(), "text" | "icon3d" | "image" | "icon2d") {
        1.0
    } else {
        1.0 - l.opacity.clamp(0.0, 1.0)
    };
    let is_active = l.active.unwrap_or(matches!(cls, "TextButton" | "TextBox" | "ScrollingFrame"));

    let bg_bot = if l.bg_bot.is_empty() { bg } else { &l.bg_bot };
    let split_btn_grad = cls == "TextButton" && !invisible && !bg_bot.eq_ignore_ascii_case(bg);
    let eff_bg_trans = if split_btn_grad { 1.0 } else { bg_trans };

    let mut extra_props = String::new();
    if cls == "TextButton" {
        extra_props.push_str("<bool name=\"AutoButtonColor\">false</bool>");
    }
    if split_btn_grad {
        // Isolate UIGradient onto BgFill + Text onto child Label so UIGradient NEVER multiplies TextColor3 in Roblox!
        extra_props.push_str("<string name=\"Text\"></string>");
    } else if matches!(cls, "TextButton" | "TextLabel" | "TextBox") {
        let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
        let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
        if l.font_px > 0.5 {
            extra_props.push_str(&format!(
                "<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3>{}<bool name=\"TextScaled\">false</bool><float name=\"TextSize\">{:.1}</float>",
                xml_esc(&rtxt), rbx_xml_c3(fg, "#ffffff"), rich_xml, l.font_px.clamp(6.0, 240.0)
            ));
        } else {
            extra_props.push_str(&format!(
                "<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3>{}<bool name=\"TextScaled\">true</bool>",
                xml_esc(&rtxt), rbx_xml_c3(fg, "#ffffff"), rich_xml
            ));
        }
    }
    if cls == "ScrollingFrame" {
        extra_props.push_str("<UDim2 name=\"CanvasSize\"><XS>0</XS><XO>0</XO><YS>0</YS><YO>0</YO></UDim2><token name=\"AutomaticCanvasSize\">2</token>");
    }
    if cls == "ImageLabel" {
        let preset_name = l.preset.as_deref().unwrap_or("");
        let live_rbx = l.asset_id.as_deref()
            .or_else(|| asset_map.get(&l.id).map(|s| s.as_str()))
            .or_else(|| asset_map.get(preset_name).map(|s| s.as_str()))
            .unwrap_or("");
        let scale_tok = if l.slice_center.is_some() { 1 } else { 3 };
        extra_props.push_str(&format!(
            "<Content name=\"Image\"><url>{}</url></Content><token name=\"ScaleType\">{}</token>",
            xml_esc(live_rbx), scale_tok
        ));
    }
    if cls == "ViewportFrame" {
        extra_props.push_str("<Color3 name=\"Ambient\"><R>0.8</R><G>0.84</G><B>0.91</B></Color3><Color3 name=\"LightColor\"><R>1</R><G>0.97</G><B>0.92</B></Color3><bool name=\"ClipsDescendants\">true</bool>");
    }
    if l.clip_children || matches!(cls, "TextButton" | "ScrollingFrame") || l.kind == "bar" || l.kind == "minimap" {
        extra_props.push_str("<bool name=\"ClipsDescendants\">true</bool>");
    }

    out.push_str(&format!(
        "{ind}<Item class=\"{cls}\"><Properties>\
         <string name=\"Name\">{name}</string>\
         <Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2>\
         <UDim2 name=\"Position\">{pos}</UDim2>\
         <UDim2 name=\"Size\">{sz}</UDim2>\
         <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
         <float name=\"BackgroundTransparency\">{bt}</float>\
         <bool name=\"Active\">{act}</bool>\
         <int name=\"BorderSizePixel\">0</int>\
         <int name=\"ZIndex\">{z}</int>{tp}</Properties>\n",
        ind = indent, cls = cls, name = xml_esc(&safe_ident(&l.id, node.layer_idx)),
        pos = rbx_scale_udim2(cx, cy), sz = rbx_scale_udim2(ws, hs),
        bg = rbx_xml_c3(bg, "#167ad0"), bt = eff_bg_trans,
        act = if is_active { "true" } else { "false" },
        z = node.layer_idx + 1, tp = extra_props,
    ));
    if !split_btn_grad && matches!(cls, "TextButton" | "TextLabel" | "TextBox") && l.font_px <= 0.5 {
        out.push_str(&format!(
            "{ind}  <Item class=\"UITextSizeConstraint\"><Properties><int name=\"MinTextSize\">8</int><int name=\"MaxTextSize\">48</int></Properties></Item>\n",
            ind = indent
        ));
    }
    if !invisible && matches!(l.kind.as_str(), "panel" | "button" | "badge" | "slot" | "input" | "tooltip" | "dialogue" | "bar" | "toggle" | "slider" | "minimap" | "skill_node") {
        out.push_str(&format!(
            "{ind}  <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item>\n\
             {ind}  <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{st:.4}</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token></Properties></Item>\n",
            ind = indent, cs = r_scale, bc = rbx_xml_c3(brd, "#2c150b"), st = st_scale
        ));
    }
    if split_btn_grad {
        let [tr, tg, tb] = hex_to_rgb_f32(bg);
        let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">BgFill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">{bt}</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int></Properties>\n\
             {ind}    <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item>\n\
             {ind}    <Item class=\"UIGradient\"><Properties><float name=\"Rotation\">90</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item>\n\
             {ind}  </Item>\n",
            ind = indent, bt = bg_trans, z = node.layer_idx + 1, cs = r_scale,
            tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
        ));
        if !l.text.is_empty() {
            let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
            let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
            let txt_sz_xml = if l.font_px > 0.5 {
                format!("<bool name=\"TextScaled\">false</bool><float name=\"TextSize\">{:.1}</float>", l.font_px.clamp(6.0, 240.0))
            } else {
                "<bool name=\"TextScaled\">true</bool>".to_string()
            };
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.88</XS><XO>0</XO><YS>0.74</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{rich}{tsz}</Properties>\n",
                ind = indent, z2 = node.layer_idx + 3, txt = xml_esc(&rtxt), fgc = rbx_xml_c3(fg, "#ffffff"), rich = rich_xml, tsz = txt_sz_xml,
            ));
            if l.font_px <= 0.5 {
                out.push_str(&format!(
                    "{ind}    <Item class=\"UITextSizeConstraint\"><Properties><int name=\"MinTextSize\">8</int><int name=\"MaxTextSize\">48</int></Properties></Item>\n",
                    ind = indent
                ));
            }
            out.push_str(&format!("{ind}  </Item>\n", ind = indent));
        }
    }
    let child_ind = format!("{}  ", indent);
    for &ci in &node.children {
        emit_rbxmx_node(out, spec, nodes, ci, (l.x as f32, l.y as f32, l.w as f32, l.h as f32), rpath_rects, asset_map, &child_ind);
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
    build_roblox_ui_rbxmx_with_options(spec, sheet_w, sheet_h, asset_map, &super::roblox_script::RobloxUiExportOptions::default())
}

pub(super) fn build_roblox_ui_rbxmx_with_options(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
    opts: &super::roblox_script::RobloxUiExportOptions,
) -> String {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let is_modal = is_modal_spec(spec, opts.layout_mode.as_deref());
    let (nodes, roots, _) = build_spatial_tree(&spec.layers);
    let rpath_rects = build_rpath_rect_map(&spec.layers);
    let mut children = String::new();

    for &ri in &roots {
        emit_rbxmx_node(&mut children, spec, &nodes, ri, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, "      ");
    }

    let (root_cls, root_sz, root_trans, backdrop_xml, modal_constraints) = if is_modal {
        (
            "Frame",
            "<XS>0.82</XS><XO>0</XO><YS>0.84</YS><YO>0</YO>",
            if matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald" | "cozy_choco" | "cartoon_sim") { 1.0 } else { 0.0 },
            "    <Item class=\"Frame\"><Properties><string name=\"Name\">ModalBackdrop</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.03</R><G>0.02</G><B>0.02</B></Color3><float name=\"BackgroundTransparency\">0.45</float><bool name=\"Active\">true</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">0</int></Properties></Item>\n",
            format!(
                "      <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{:.4}</float></Properties></Item>\n\
                 \x20     <Item class=\"UIScale\"><Properties><float name=\"Scale\">1</float></Properties></Item>\n\
                 \x20     <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.025</S><O>0</O></UDim></Properties></Item>\n",
                aspect
            ),
        )
    } else {
        (
            "Frame",
            "<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>",
            1.0,
            "",
            String::new(),
        )
    };

    let anim_xml = if opts.embed_animator {
        format!(
            "    <Item class=\"LocalScript\"><Properties>\
         <string name=\"Name\">UIAnimator</string>\
         <ProtectedString name=\"Source\"><![CDATA[{}]]></ProtectedString></Properties></Item>\n",
            build_ui_animator_luau(spec).replace("]]>", "]]]]><![CDATA[>"),
        )
    } else {
        String::new()
    };
    let root_vis_xml = if opts.initial_visible == Some(false) {
        "<bool name=\"Visible\">false</bool>"
    } else {
        ""
    };
    format!(
        "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties>\
         <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">false</bool><token name=\"ScreenInsets\">2</token><token name=\"ZIndexBehavior\">1</token></Properties>\n\
{backdrop}    <Item class=\"{root_cls}\"><Properties>\
         <string name=\"Name\">RootCanvas</string>\
         <Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2>\
         <UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2>\
         <UDim2 name=\"Size\">{root_sz}</UDim2>\
         <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
         <float name=\"BackgroundTransparency\">{rt}</float>\
         <bool name=\"Active\">false</bool>{root_vis}\
         <int name=\"BorderSizePixel\">0</int></Properties>\n\
{constraints}{children}    </Item>\n\
{anim_xml}  </Item>\n</roblox>\n",
        title = xml_esc(&spec.title),
        backdrop = backdrop_xml,
        root_cls = root_cls,
        root_sz = root_sz,
        bg = rbx_xml_c3(&spec.theme.outer_bg, "#4a2515"),
        rt = root_trans,
        root_vis = root_vis_xml,
        constraints = modal_constraints,
        children = children,
        anim_xml = anim_xml,
    )
}
