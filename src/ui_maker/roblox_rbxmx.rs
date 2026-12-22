// Scale-Only (Offset = 0) Roblox XML (.rbxmx) ScreenGui Exporter
// Supports mode=hud (transparent 1.0x1.0 full-screen root) & mode=modal (ModalBackdrop + centered/fullscreen window)
// 1:1 visual parity with `ui_exec`: ImageTransparency, ImageColor3 (tint), FontFace, TextScaled/TextWrapped,
// TextXAlignment, contextual Text UIStroke, Rotation, 2-stop UIGradient, proportional panel UIStroke/UICorner,
// start_hidden (ModalBackdrop + UIAnimator), clickable ImageButton/TextButton, and fullscreen_modal.

use std::collections::HashMap;

use crate::textures::hex_to_rgb_f32;
use super::font::rich_to_roblox_richtext;
use super::roblox_layers::resolve_layer_image;
use super::roblox_runtime::build_ui_animator_luau_ex;
use super::roblox_script::{
    build_rpath_rect_map, build_spatial_tree, is_modal_spec, layer_corner_scale, layer_grad_rot_deg,
    layer_stroke_scale, resolve_rpath_parent_rect, safe_ident, TreeNode,
};
use super::types::{UiGridSpec, UiLayer, UiTheme};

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

fn rbx_font_face_xml(l: &UiLayer, spec: &UiGridSpec) -> String {
    let fs = l.font_style.trim().to_ascii_lowercase();
    let (family, weight): (&str, u16) = match fs.as_str() {
        "black" | "heavy" => ("rbxasset://fonts/families/Montserrat.json", 900),
        "extrabold" | "extra_bold" => ("rbxasset://fonts/families/Montserrat.json", 800),
        "bold" => ("rbxasset://fonts/families/Montserrat.json", 700),
        "semibold" | "semi_bold" => ("rbxasset://fonts/families/Montserrat.json", 600),
        "medium" => ("rbxasset://fonts/families/Montserrat.json", 500),
        "regular" | "normal" | "light" => ("rbxasset://fonts/families/Montserrat.json", 400),
        "fredoka" | "fredokaone" => ("rbxasset://fonts/families/FredokaOne.json", 400),
        "nunito" => ("rbxasset://fonts/families/Nunito.json", 800),
        "montserrat" => ("rbxasset://fonts/families/Montserrat.json", 800),
        "buildersans" => ("rbxasset://fonts/families/BuilderSans.json", 800),
        _ => {
            if let Some((url, w)) = spec.tokens.get("__font").or_else(|| spec.tokens.get("font")).and_then(|s| UiTheme::roblox_font_face_for_name(s)) {
                let wn = if w.contains("Heavy") { 900 } else if w.contains("ExtraBold") { 800 } else if w.contains("Bold") { 700 } else if w.contains("Regular") { 400 } else { 700 };
                (url, wn)
            } else if spec.theme.name == "cartoon_sim" {
                ("rbxasset://fonts/families/FredokaOne.json", 400)
            } else {
                ("rbxasset://fonts/families/Montserrat.json", 700)
            }
        }
    };
    format!(
        "<Font name=\"FontFace\"><Family><url>{}</url></Family><Weight>{}</Weight><Style>Normal</Style></Font>",
        family, weight
    )
}

fn rbx_text_x_align_tok(align: &str, default_center: bool) -> u8 {
    match align.trim().to_ascii_lowercase().as_str() {
        "left" => 0,
        "right" => 1,
        "center" => 2,
        _ => if default_center { 2 } else { 0 },
    }
}

fn emit_text_stroke_xml(out: &mut String, l: &UiLayer, indent: &str) {
    if l.stroke_none {
        return;
    }
    let stroke_hex = if !l.text_border.is_empty() {
        l.text_border.as_str()
    } else if !l.border.is_empty() {
        l.border.as_str()
    } else {
        return;
    };
    let raw_px = if l.text_stroke > 0.0 {
        l.text_stroke
    } else if l.stroke_px > 0 {
        l.stroke_px as f32
    } else {
        return;
    };
    let min_dim = l.w.min(l.h).max(1) as f32;
    let th = (raw_px / min_dim).clamp(0.015, 0.16);
    out.push_str(&format!(
        "{ind}  <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{col}</Color3><float name=\"Thickness\">{th:.4}</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item>\n",
        ind = indent,
        col = rbx_xml_c3(stroke_hex, "#1a0a00"),
        th = th,
    ));
}

#[allow(clippy::too_many_arguments)]
fn emit_rbxmx_node(
    out: &mut String,
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    ni: usize,
    parent_rect: (f32, f32, f32, f32),
    rpath_rects: &HashMap<String, (f32, f32, f32, f32)>,
    asset_map: &HashMap<String, String>,
    indent: &str,
    parent_layout_kind: &str,
    parent_has_pad: bool,
    rasterize_shapes: bool,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    let is_raster_shape = super::shapes::layer_needs_shape_raster(l, rasterize_shapes);
    let leaf_shape = is_raster_shape && node.children.is_empty() && l.text.is_empty() && l.layout_kind.is_empty() && !node.is_scroll;
    let cls = if leaf_shape {
        if l.clickable { "ImageButton" } else { "ImageLabel" }
    } else {
        match l.kind.as_str() {
            "panel" if l.id.to_lowercase().contains("search") => "TextBox",
            "input" => "TextBox",
            "panel" if node.is_scroll => "ScrollingFrame",
            "panel" if l.clickable => "TextButton",
            "button" | "toggle" | "skill_node" => "TextButton",
            "text" | "badge" | "icon2d" if l.clickable => "TextButton",
            "text" | "badge" | "icon2d" => "TextLabel",
            "icon3d" | "image" | "path" if l.clickable => "ImageButton",
            "icon3d" | "image" | "path" => "ImageLabel",
            "viewport" => "ViewportFrame",
            _ => "Frame",
        }
    };
    let (px, py, pw, ph) = if parent_layout_kind.is_empty() && l.parent_id.is_none() {
        resolve_rpath_parent_rect(l.roblox_path.as_deref(), rpath_rects, parent_rect)
    } else {
        parent_rect
    };
    let mut ws = l.w as f32 / pw.max(1.0);
    let mut hs = l.h as f32 / ph.max(1.0);
    let parent_is_zstack = matches!(parent_layout_kind, "zstack" | "overlay");
    if (!parent_layout_kind.is_empty() || parent_has_pad) && !parent_is_zstack {
        ws = ws.clamp(0.001, 1.0);
        hs = hs.clamp(0.001, 1.0);
    }
    // AnchorPoint = (0.5, 0.5) center-aligned Scale-only Position
    let cx = (l.x as f32 - px) / pw.max(1.0) + (l.w as f32 / pw.max(1.0)) * 0.5;
    let cy = (l.y as f32 - py) / ph.max(1.0) + (l.h as f32 / ph.max(1.0)) * 0.5;
    let bg_alpha = l.bg_alpha();
    let transparent_bg = l.has_transparent_bg();
    let invisible = l.opacity <= 0.001;
    let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
    let bg_bot = if l.bg_bot.is_empty() { bg } else { &l.bg_bot };
    let brd = if l.border.is_empty() { spec.theme.harmonic_stroke_hex() } else { &l.border };
    let fg = if l.fg.is_empty() { "#ffffff" } else { &l.fg };
    let min_dim = l.w.min(l.h).max(1) as f32;

    let is_box_kind = matches!(
        l.kind.as_str(),
        "panel" | "button" | "badge" | "slot" | "input" | "tooltip" | "dialogue" | "bar" | "toggle" | "slider" | "minimap" | "skill_node"
    );
    let draw_box_chrome = !invisible && !transparent_bg && is_box_kind && !is_raster_shape;
    let emit_border_stroke = !invisible
        && !is_raster_shape
        && !l.stroke_none
        && is_box_kind
        && if l.kind == "panel" {
            !l.border.is_empty() || (l.stroke_explicit && l.stroke_px > 0)
        } else {
            !transparent_bg
        };
    let emit_corner = !invisible
        && !is_raster_shape
        && is_box_kind
        && (draw_box_chrome || (l.kind == "panel" && (emit_border_stroke || (l.radius_explicit && l.radius_px > 0))))
        && !(l.role == "backdrop" && !l.radius_explicit)
        && !(l.radius_explicit && l.radius_px == 0);
    let r_scale = if l.radius_explicit {
        if l.radius_px >= 99 {
            0.5
        } else {
            (l.radius_px as f32 / min_dim).clamp(0.002, 0.50)
        }
    } else {
        layer_corner_scale(l)
    };
    let st_scale = if l.stroke_explicit && l.stroke_px > 0 {
        (l.stroke_px as f32 / min_dim).clamp(0.004, 0.025)
    } else {
        layer_stroke_scale(l)
    };

    let bg_trans = if invisible || transparent_bg || is_raster_shape || matches!(l.kind.as_str(), "text" | "icon3d" | "image" | "icon2d" | "path") {
        1.0
    } else {
        (1.0 - l.opacity.clamp(0.0, 1.0) * bg_alpha).clamp(0.0, 1.0)
    };
    let is_active = l.active.unwrap_or(
        l.clickable || matches!(cls, "TextButton" | "ImageButton" | "TextBox" | "ScrollingFrame"),
    );

    let has_2stop_grad = draw_box_chrome && !bg_bot.eq_ignore_ascii_case(bg);
    let split_btn_grad = cls == "TextButton" && has_2stop_grad && !l.text.is_empty();
    let direct_grad = has_2stop_grad && !split_btn_grad;
    let eff_bg_trans = if split_btn_grad { 1.0 } else { bg_trans };
    let eff_bg_xml = if direct_grad {
        "<R>1</R><G>1</G><B>1</B>".to_string()
    } else {
        rbx_xml_c3(bg, "#167ad0")
    };
    let grad_rot = layer_grad_rot_deg(l.grad_angle);
    let font_face_xml = rbx_font_face_xml(l, spec);
    let default_center = matches!(l.kind.as_str(), "button" | "badge" | "toggle" | "skill_node");
    let align_tok = rbx_text_x_align_tok(&l.align, default_center);
    let is_close_vec = (l.icon.eq_ignore_ascii_case("close")
        || l.icon.eq_ignore_ascii_case("x")
        || (l.icon.is_empty() && super::types::is_close_glyph_text(&l.text)))
        && (l.text.is_empty() || super::types::is_close_glyph_text(&l.text));

    let mut extra_props = String::new();
    if l.rot_deg.abs() > 0.001 {
        extra_props.push_str(&format!("<float name=\"Rotation\">{:.2}</float>", l.rot_deg));
    }
    if matches!(cls, "TextButton" | "ImageButton") {
        extra_props.push_str("<bool name=\"AutoButtonColor\">false</bool>");
    }
    if split_btn_grad || is_close_vec {
        // Isolate UIGradient onto BgFill + Text onto child Label (or omit tofu close glyph for vector X)
        extra_props.push_str(&format!("<string name=\"Text\"></string>{}", font_face_xml));
    } else if matches!(cls, "TextButton" | "TextLabel" | "TextBox") {
        let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
        let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
        extra_props.push_str(&format!(
            "<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3>{}{}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">{}</token>",
            xml_esc(&rtxt), rbx_xml_c3(fg, "#ffffff"), font_face_xml, rich_xml, align_tok
        ));
    }
    if cls == "ScrollingFrame" {
        extra_props.push_str("<UDim2 name=\"CanvasSize\"><XS>0</XS><XO>0</XO><YS>0</YS><YO>0</YO></UDim2><token name=\"AutomaticCanvasSize\">2</token>");
    }
    if matches!(cls, "ImageLabel" | "ImageButton") {
        let live_rbx = resolve_layer_image(l, asset_map);
        let scale_mode = l.effective_image_scale();
        let scale_tok = match scale_mode {
            "stretch" => 0,
            "slice" => 1,
            "tile" => 2,
            "crop" => 4,
            _ => 3, // "fit" (default)
        };
        extra_props.push_str(&format!(
            "<Content name=\"Image\"><url>{}</url></Content><token name=\"ScaleType\">{}</token>",
            xml_esc(live_rbx), scale_tok
        ));
        if l.slice_center.is_some() {
            let (iw, ih) = l.image_path
                .as_deref()
                .and_then(super::img_decode::probe_image_dimensions)
                .unwrap_or((0, 0));
            if let Some([x0, y0, x1, y1]) = l.resolve_slice_center(iw as i32, ih as i32) {
                let sscale = if l.slice_scale > 0.001 { l.slice_scale } else { 1.0 };
                extra_props.push_str(&format!(
                    "<Rect2D name=\"SliceCenter\"><min><X>{}</X><Y>{}</Y></min><max><X>{}</X><Y>{}</Y></max></Rect2D><float name=\"SliceScale\">{}</float>",
                    x0, y0, x1, y1, sscale
                ));
            }
        }
        if l.opacity < 0.999 {
            let img_tr = (1.0 - l.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            extra_props.push_str(&format!("<float name=\"ImageTransparency\">{:.3}</float>", img_tr));
        }
        if !l.tint.is_empty() {
            extra_props.push_str(&format!(
                "<Color3 name=\"ImageColor3\">{}</Color3>",
                rbx_xml_c3(&l.tint, "#ffffff")
            ));
        }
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
         <float name=\"BackgroundTransparency\">{bt:.3}</float>\
         <bool name=\"Active\">{act}</bool>\
         <int name=\"BorderSizePixel\">0</int>\
         <int name=\"ZIndex\">{z}</int>{tp}</Properties>\n",
        ind = indent, cls = cls, name = xml_esc(&safe_ident(&l.id, node.layer_idx)),
        pos = rbx_scale_udim2(cx, cy), sz = rbx_scale_udim2(ws, hs),
        bg = eff_bg_xml, bt = eff_bg_trans,
        act = if is_active { "true" } else { "false" },
        z = node.layer_idx + 1, tp = extra_props,
    ));

    if emit_corner {
        out.push_str(&format!(
            "{ind}  <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item>\n",
            ind = indent, cs = r_scale
        ));
    }
    if emit_border_stroke {
        out.push_str(&format!(
            "{ind}  <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{st:.4}</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item>\n",
            ind = indent, bc = rbx_xml_c3(brd, "#2c150b"), st = st_scale
        ));
    }
    if direct_grad {
        let [tr, tg, tb] = hex_to_rgb_f32(bg);
        let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
        out.push_str(&format!(
            "{ind}  <Item class=\"UIGradient\"><Properties><float name=\"Rotation\">{rot}</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item>\n",
            ind = indent, rot = grad_rot, tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
        ));
    }
    // Contextual text stroke on `text` widgets and transparent text buttons
    if !split_btn_grad && (l.kind == "text" || (l.kind == "button" && transparent_bg)) {
        emit_text_stroke_xml(out, l, indent);
    }
    if split_btn_grad {
        let [tr, tg, tb] = hex_to_rgb_f32(bg);
        let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">BgFill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">{bt:.3}</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int></Properties>\n",
            ind = indent, bt = bg_trans, z = node.layer_idx + 1,
        ));
        if emit_corner {
            out.push_str(&format!(
                "{ind}    <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item>\n",
                ind = indent, cs = r_scale,
            ));
        }
        out.push_str(&format!(
            "{ind}    <Item class=\"UIGradient\"><Properties><float name=\"Rotation\">{rot}</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item>\n\
             {ind}  </Item>\n",
            ind = indent, rot = grad_rot, tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
        ));
        if !l.text.is_empty() && !is_close_vec {
            let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
            let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
            let lbl_ind = format!("{}  ", indent);
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.88</XS><XO>0</XO><YS>0.74</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}{rich}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">{al}</token></Properties>\n",
                ind = indent, z2 = node.layer_idx + 3, txt = xml_esc(&rtxt), fgc = rbx_xml_c3(fg, "#ffffff"),
                ff = font_face_xml, rich = rich_xml, al = align_tok,
            ));
            if !l.text_border.is_empty() {
                emit_text_stroke_xml(out, l, &lbl_ind);
            }
            out.push_str(&format!("{ind}  </Item>\n", ind = indent));
        }
    }
    if is_raster_shape && !leaf_shape {
        let live_rbx = resolve_layer_image(l, asset_map);
        let sc_tok = if !l.path_data.is_empty() { 3 } else { 0 };
        out.push_str(&format!(
            "{ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">ShapeArt</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">{sc}</token></Properties></Item>\n",
            ind = indent, z = node.layer_idx + 1, img = xml_esc(live_rbx), sc = sc_tok,
        ));
    }
    if l.aspect_ratio > 0.01 {
        let dom_tok = if matches!(parent_layout_kind, "hstack" | "flex_row" | "row") { 1 } else { 0 };
        out.push_str(&format!(
            "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{ar:.4}</float><token name=\"DominantAxis\">{dom}</token></Properties></Item>\n",
            ind = indent, ar = l.aspect_ratio, dom = dom_tok,
        ));
    }
    if is_close_vec {
        let fgc = rbx_xml_c3(fg, "#ffffff");
        let zc = node.layer_idx + 3;
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">CloseIcon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.62</XS><XO>0</XO><YS>0.62</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zc}</int></Properties>\n\
             {ind}    <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n\
             {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Bar1</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.92</XS><XO>0</XO><YS>0.20</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{fgc}</Color3><float name=\"Rotation\">45</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zb}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n\
             {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Bar2</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.92</XS><XO>0</XO><YS>0.20</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{fgc}</Color3><float name=\"Rotation\">-45</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zb}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n\
             {ind}  </Item>\n",
            ind = indent, zc = zc, zb = zc + 1, fgc = fgc,
        ));
    }
    if l.kind == "bar" {
        let pct = l.value.clamp(0.0, 1.0);
        let acc = if l.accent.is_empty() { "#22d3ee" } else { l.accent.as_str() };
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{pct:.4}</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{acc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zf}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item></Item>\n",
            ind = indent, pct = pct, acc = rbx_xml_c3(acc, "#22d3ee"), zf = node.layer_idx + 2, cs = r_scale,
        ));
    }
    let child_ind = format!("{}  ", indent);
    let lk = l.layout_kind.to_lowercase();
    let child_pad = l.layout_pad > 0 && !matches!(lk.as_str(), "zstack" | "overlay");
    for &ci in &node.children {
        emit_rbxmx_node(out, spec, nodes, ci, (l.x as f32, l.y as f32, l.w as f32, l.h as f32), rpath_rects, asset_map, &child_ind, &lk, child_pad, rasterize_shapes);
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
    let start_hidden = opts.initial_visible == Some(false);
    let full_modal = opts.fullscreen_modal || opts.canvas_scale.map(|s| s >= 0.999).unwrap_or(false);
    let (nodes, roots, _) = build_spatial_tree(&spec.layers);
    let rpath_rects = build_rpath_rect_map(&spec.layers);
    let mut children = String::new();

    for &ri in &roots {
        emit_rbxmx_node(&mut children, spec, &nodes, ri, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, "      ", "", false, opts.rasterize_shapes);
    }

    let root_vis_xml = if start_hidden {
        "<bool name=\"Visible\">false</bool>"
    } else {
        ""
    };
    let main_order = spec.display_order().unwrap_or(0);
    let main_order_xml = if spec.display_order().is_some() {
        format!("<int name=\"DisplayOrder\">{}</int>", main_order)
    } else {
        String::new()
    };

    let (root_cls, root_sz, root_trans, companion_bd_gui_xml, modal_constraints) = if is_modal {
        let sz_xml = if let Some(cs) = opts.canvas_scale {
            if cs >= 0.999 {
                "<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>".to_string()
            } else {
                let s = cs.clamp(0.2, 1.0);
                format!("<XS>{:.4}</XS><XO>0</XO><YS>{:.4}</YS><YO>0</YO>", s, s)
            }
        } else {
            "<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>".to_string()
        };
        let bd_gui_xml = format!(
            "  <Item class=\"ScreenGui\"><Properties><string name=\"Name\">{title}_Backdrop</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">true</bool><token name=\"ScreenInsets\">0</token><int name=\"DisplayOrder\">{bd_ord}</int><token name=\"ZIndexBehavior\">1</token></Properties>\n\
             \x20   <Item class=\"Frame\"><Properties><string name=\"Name\">ModalBackdrop</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.03</R><G>0.02</G><B>0.02</B></Color3><float name=\"BackgroundTransparency\">0.45</float><bool name=\"Active\">true</bool>{vis}<int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">0</int></Properties></Item>\n\
             \x20 </Item>\n",
            title = xml_esc(&spec.title),
            bd_ord = main_order - 1,
            vis = root_vis_xml,
        );
        let _ = full_modal;
        (
            "Frame",
            sz_xml,
            1.0,
            bd_gui_xml,
            format!(
                "      <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{:.4}</float></Properties></Item>\n\
                 \x20     <Item class=\"UIScale\"><Properties><float name=\"Scale\">1</float></Properties></Item>\n",
                aspect
            ),
        )
    } else {
        (
            "Frame",
            "<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>".to_string(),
            1.0,
            String::new(),
            String::new(),
        )
    };

    let anim_xml = if opts.embed_animator {
        format!(
            "    <Item class=\"LocalScript\"><Properties>\
         <string name=\"Name\">UIAnimator</string>\
         <ProtectedString name=\"Source\"><![CDATA[{}]]></ProtectedString></Properties></Item>\n",
            build_ui_animator_luau_ex(spec, start_hidden).replace("]]>", "]]]]><![CDATA[>"),
        )
    } else {
        String::new()
    };

    format!(
        "<roblox version=\"4\">\n{companion_bd}  <Item class=\"ScreenGui\"><Properties>\
         <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">false</bool><token name=\"ScreenInsets\">2</token>{main_ord}<token name=\"ZIndexBehavior\">1</token></Properties>\n\
         \x20   <Item class=\"{root_cls}\"><Properties>\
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
        companion_bd = companion_bd_gui_xml,
        title = xml_esc(&spec.title),
        main_ord = main_order_xml,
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
