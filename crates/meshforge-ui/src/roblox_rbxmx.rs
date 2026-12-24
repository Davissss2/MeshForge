// Scale-Only (Offset = 0) Roblox XML (.rbxmx) ScreenGui Exporter
// Supports mode=hud (transparent 1.0x1.0 full-screen root) & mode=modal (ModalBackdrop + centered/fullscreen window)
// 1:1 visual parity with `ui_exec`: ImageTransparency, ImageColor3 (tint), FontFace, TextScaled/TextWrapped,
// TextXAlignment, contextual Text UIStroke, Rotation, 2-stop UIGradient, proportional panel UIStroke/UICorner,
// start_hidden (ModalBackdrop + UIAnimator), clickable ImageButton/TextButton, and fullscreen_modal.

use std::collections::HashMap;

use meshforge_engine::textures::hex_to_rgb_f32;
use super::font::rich_to_roblox_richtext;
use super::roblox_layers::resolve_layer_image;
use super::roblox_runtime::build_ui_animator_luau_ex;
use super::roblox_script::{
    build_rpath_rect_map, build_spatial_tree, is_modal_spec, layer_corner_scale, layer_grad_rot_deg,
    layer_stroke_scale, layer_text_stroke_scale, resolve_rpath_parent_rect, resolve_view_root_name,
    safe_ident, TreeNode,
};
use super::types::{UiGridSpec, UiLayer, UiTheme};

pub(super) fn xml_esc(s: &str) -> String {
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
    let raw_fs = l.font_style.trim().to_ascii_lowercase();
    let is_italic = raw_fs.contains("italic");
    let fs = raw_fs
        .strip_suffix("_italic")
        .or_else(|| raw_fs.strip_suffix("-italic"))
        .unwrap_or(if raw_fs == "italic" { "bold" } else { raw_fs.as_str() });
    let (family, weight): (&str, u16) = match fs {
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
    let style_str = if is_italic { "Italic" } else { "Normal" };
    format!(
        "<Font name=\"FontFace\"><Family><url>{}</url></Family><Weight>{}</Weight><Style>{}</Style></Font>",
        family, weight, style_str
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
    let Some(raw_th) = layer_text_stroke_scale(l) else {
        return;
    };
    let stroke_hex = if !l.text_border.is_empty() {
        l.text_border.as_str()
    } else if !l.border.is_empty() {
        l.border.as_str()
    } else {
        return;
    };
    // Keep text outlines crisp and proportional in Roblox Studio ScaledSize mode:
    // explicit `text_stroke` or `text` widgets honor exact scale; box borders on btn/badge/bar/panel
    // should never bloat into heavy black blobs around small button text.
    let th = if l.text_stroke > 0.01 || l.kind == "text" {
        raw_th.min(0.088)
    } else {
        (raw_th * 0.36).clamp(0.018, 0.038)
    };
    out.push_str(&format!(
        "{ind}  <Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\">{col}</Color3><float name=\"Thickness\">{th:.4}</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item>\n",
        ind = indent,
        col = rbx_xml_c3(stroke_hex, "#1a0a00"),
        th = th,
    ));
}

fn emit_str_tag_xml(out: &mut String, name: &str, val: &str, indent: &str) {
    if val.is_empty() { return; }
    out.push_str(&format!(
        "{ind}  <Item class=\"StringValue\"><Properties><string name=\"Name\">{nm}</string><string name=\"Value\">{v}</string></Properties></Item>\n",
        ind = indent, nm = xml_esc(name), v = xml_esc(val),
    ));
}

fn emit_radial_mask_xml(out: &mut String, rot_deg: f32, indent: &str) {
    out.push_str(&format!(
        "{ind}<Item class=\"UIGradient\"><Properties><string name=\"Name\">RadialGrad</string><float name=\"Rotation\">{rot:.1}</float><NumberSequence name=\"Transparency\">0 0 0 0.499 0 0 0.501 1 0 1 1 0 </NumberSequence></Properties></Item>\n",
        ind = indent, rot = rot_deg,
    ));
}

fn emit_vector_icon_xml(out: &mut String, icon_name: &str, fg_hex: &str, zv: usize, indent: &str) {
    let [r, g, b] = hex_to_rgb_f32(if fg_hex.is_empty() { "#ffffff" } else { fg_hex });
    let c_main = format!("<R>{:.3}</R><G>{:.3}</G><B>{:.3}</B>", r, g, b);
    let c_hi = format!("<R>{:.3}</R><G>{:.3}</G><B>{:.3}</B>", r + (1.0 - r) * 0.35, g + (1.0 - g) * 0.35, b + (1.0 - b) * 0.35);
    let c_dark = "<R>0.035</R><G>0.067</G><B>0.122</B>";
    let zp = zv + 1;
    out.push_str(&format!(
        "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">VectorIcon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.92</XS><XO>0</XO><YS>0.92</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zv}</int></Properties>\n\
         {ind}    <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n",
        ind = indent, zv = zv,
    ));
    let mut part = |id: &str, cx: f32, cy: f32, w: f32, h: f32, rad: f32, rot: f32, col: &str, tr: f32, outline: bool| {
        let st_xml = if outline {
            format!("<Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{}</Color3><float name=\"Thickness\">2</float><token name=\"ApplyStrokeMode\">1</token></Properties></Item>", col)
        } else {
            String::new()
        };
        out.push_str(&format!(
            "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">IconPart_{id}</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{cx:.3}</XS><XO>0</XO><YS>{cy:.3}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{w:.3}</XS><XO>0</XO><YS>{h:.3}</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{col}</Color3><float name=\"BackgroundTransparency\">{tr:.2}</float><float name=\"Rotation\">{rot:.1}</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zp}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{rad:.2}</S><O>0</O></UDim></Properties></Item>{st}</Item>\n",
            ind = indent, id = id, cx = cx, cy = cy, w = w, h = h, col = col, tr = tr, rot = rot, zp = zp, rad = rad, st = st_xml,
        ));
    };
    match icon_name.trim().to_ascii_lowercase().as_str() {
        "shop" | "cart" | "store" => {
            part("awning", 0.5, 0.24, 0.88, 0.24, 0.24, 0.0, &c_main, 0.0, false);
            part("body", 0.5, 0.62, 0.72, 0.48, 0.14, 0.0, &c_main, 0.0, false);
            part("door", 0.5, 0.71, 0.24, 0.28, 0.12, 0.0, c_dark, 0.0, false);
        }
        "gear" | "settings" | "cog" => {
            part("t1", 0.5, 0.5, 0.24, 0.90, 0.25, 0.0, &c_main, 0.0, false);
            part("t2", 0.5, 0.5, 0.24, 0.90, 0.25, 45.0, &c_main, 0.0, false);
            part("t3", 0.5, 0.5, 0.24, 0.90, 0.25, 90.0, &c_main, 0.0, false);
            part("t4", 0.5, 0.5, 0.24, 0.90, 0.25, 135.0, &c_main, 0.0, false);
            part("ring", 0.5, 0.5, 0.66, 0.66, 0.50, 0.0, &c_main, 0.0, false);
            part("hole", 0.5, 0.5, 0.30, 0.30, 0.50, 0.0, c_dark, 0.0, false);
        }
        "bolt" | "lightning" | "energy" | "flash" => {
            part("top", 0.45, 0.34, 0.28, 0.52, 0.16, 18.0, &c_main, 0.0, false);
            part("mid", 0.50, 0.50, 0.56, 0.20, 0.16, -8.0, &c_main, 0.0, false);
            part("bot", 0.55, 0.68, 0.28, 0.50, 0.16, 18.0, &c_main, 0.0, false);
        }
        "flame" | "fire" | "nova" => {
            part("outer", 0.5, 0.60, 0.64, 0.64, 0.50, 0.0, &c_main, 0.0, false);
            part("tip", 0.52, 0.34, 0.36, 0.46, 0.45, -18.0, &c_main, 0.0, false);
            part("tip2", 0.40, 0.46, 0.28, 0.36, 0.45, 20.0, &c_main, 0.0, false);
            part("core", 0.5, 0.66, 0.28, 0.32, 0.50, 0.0, c_dark, 0.0, false);
        }
        "slash" | "axe" | "crescent" => {
            part("arc", 0.50, 0.50, 0.80, 0.80, 0.50, 0.0, &c_main, 0.0, false);
            part("cut", 0.36, 0.44, 0.68, 0.68, 0.50, 0.0, c_dark, 0.0, false);
        }
        "helmet" | "helm" => {
            part("dome", 0.5, 0.46, 0.76, 0.66, 0.46, 0.0, &c_main, 0.0, false);
            part("cheekL", 0.24, 0.68, 0.24, 0.34, 0.20, 0.0, &c_main, 0.0, false);
            part("cheekR", 0.76, 0.68, 0.24, 0.34, 0.20, 0.0, &c_main, 0.0, false);
            part("visor", 0.5, 0.54, 0.48, 0.14, 0.25, 0.0, c_dark, 0.0, false);
            part("nose", 0.5, 0.66, 0.14, 0.28, 0.25, 0.0, c_dark, 0.0, false);
        }
        "skull" | "cloak" | "death" => {
            part("cranium", 0.5, 0.42, 0.74, 0.60, 0.46, 0.0, &c_main, 0.0, false);
            part("jaw", 0.5, 0.74, 0.44, 0.26, 0.22, 0.0, &c_main, 0.0, false);
            part("eyeL", 0.36, 0.46, 0.18, 0.18, 0.50, 0.0, c_dark, 0.0, false);
            part("eyeR", 0.64, 0.46, 0.18, 0.18, 0.50, 0.0, c_dark, 0.0, false);
            part("nose", 0.50, 0.60, 0.10, 0.12, 0.30, 0.0, c_dark, 0.0, false);
        }
        "hammer" | "build" | "wrench" | "tool" => {
            part("head", 0.36, 0.28, 0.56, 0.26, 0.22, -45.0, &c_main, 0.0, false);
            part("handle", 0.62, 0.62, 0.18, 0.68, 0.30, -45.0, &c_main, 0.0, false);
        }
        "bag" | "backpack" | "inventory" => {
            part("loop", 0.5, 0.22, 0.38, 0.26, 0.50, 0.0, &c_main, 1.0, true);
            part("body", 0.5, 0.58, 0.74, 0.60, 0.24, 0.0, &c_main, 0.0, false);
            part("flap", 0.5, 0.46, 0.66, 0.14, 0.30, 0.0, &c_hi, 0.0, false);
        }
        "gem" | "diamond" | "crystal" => {
            part("top", 0.5, 0.34, 0.46, 0.46, 0.08, 45.0, &c_main, 0.0, false);
            part("bot", 0.5, 0.58, 0.46, 0.46, 0.08, 45.0, &c_main, 0.0, false);
            part("mid", 0.5, 0.46, 0.64, 0.26, 0.10, 0.0, &c_main, 0.0, false);
            part("shine", 0.44, 0.38, 0.18, 0.26, 0.20, 20.0, &c_hi, 0.0, false);
        }
        "crown" | "vip" | "king" => {
            part("band", 0.5, 0.74, 0.80, 0.22, 0.25, 0.0, &c_main, 0.0, false);
            part("pL", 0.22, 0.46, 0.18, 0.44, 0.25, -14.0, &c_main, 0.0, false);
            part("pM", 0.50, 0.40, 0.20, 0.52, 0.25, 0.0, &c_main, 0.0, false);
            part("pR", 0.78, 0.46, 0.18, 0.44, 0.25, 14.0, &c_main, 0.0, false);
            part("join", 0.50, 0.60, 0.70, 0.24, 0.12, 0.0, &c_main, 0.0, false);
        }
        "coin" | "coins" | "gold" => {
            part("outer", 0.5, 0.5, 0.84, 0.84, 0.50, 0.0, &c_main, 0.0, false);
            part("ring", 0.5, 0.5, 0.62, 0.62, 0.50, 0.0, c_dark, 0.0, false);
            part("inner", 0.5, 0.5, 0.50, 0.50, 0.50, 0.0, &c_main, 0.0, false);
            part("mark", 0.5, 0.5, 0.12, 0.34, 0.40, 0.0, c_dark, 0.0, false);
        }
        "star" | "favorite" => {
            part("v", 0.5, 0.5, 0.22, 0.86, 0.45, 0.0, &c_main, 0.0, false);
            part("h", 0.5, 0.5, 0.86, 0.22, 0.45, 0.0, &c_main, 0.0, false);
            part("d1", 0.5, 0.5, 0.20, 0.64, 0.45, 45.0, &c_main, 0.0, false);
            part("d2", 0.5, 0.5, 0.20, 0.64, 0.45, -45.0, &c_main, 0.0, false);
        }
        "heart" | "hp" | "health" => {
            part("l", 0.33, 0.37, 0.44, 0.44, 0.50, 0.0, &c_main, 0.0, false);
            part("r", 0.67, 0.37, 0.44, 0.44, 0.50, 0.0, &c_main, 0.0, false);
            part("b", 0.50, 0.54, 0.50, 0.50, 0.10, 45.0, &c_main, 0.0, false);
        }
        "shield" | "defense" => {
            part("top", 0.5, 0.36, 0.74, 0.44, 0.18, 0.0, &c_main, 0.0, false);
            part("mid", 0.5, 0.56, 0.56, 0.44, 0.22, 0.0, &c_main, 0.0, false);
            part("tip", 0.5, 0.64, 0.42, 0.42, 0.14, 45.0, &c_main, 0.0, false);
        }
        "sword" | "attack" | "weapon" => {
            part("blade", 0.58, 0.40, 0.16, 0.74, 0.24, 45.0, &c_main, 0.0, false);
            part("guard", 0.36, 0.64, 0.44, 0.13, 0.35, 45.0, &c_main, 0.0, false);
            part("hilt", 0.23, 0.77, 0.14, 0.24, 0.30, 45.0, &c_main, 0.0, false);
        }
        "search" | "find" => {
            part("lens", 0.42, 0.42, 0.56, 0.56, 0.50, 0.0, &c_main, 1.0, true);
            part("handle", 0.72, 0.72, 0.16, 0.38, 0.40, -45.0, &c_main, 0.0, false);
        }
        "lock" => {
            part("shackle", 0.5, 0.30, 0.44, 0.38, 0.50, 0.0, &c_main, 1.0, true);
            part("body", 0.5, 0.64, 0.68, 0.46, 0.18, 0.0, &c_main, 0.0, false);
            part("key", 0.5, 0.64, 0.14, 0.18, 0.40, 0.0, c_dark, 0.0, false);
        }
        "trophy" => {
            part("cup", 0.5, 0.36, 0.62, 0.46, 0.28, 0.0, &c_main, 0.0, false);
            part("stem", 0.5, 0.66, 0.18, 0.24, 0.15, 0.0, &c_main, 0.0, false);
            part("base", 0.5, 0.82, 0.56, 0.16, 0.25, 0.0, &c_main, 0.0, false);
        }
        "play" => {
            part("tri", 0.52, 0.5, 0.54, 0.54, 0.14, 45.0, &c_main, 0.0, false);
        }
        "plus" | "add" => {
            part("h", 0.5, 0.5, 0.82, 0.20, 0.40, 0.0, &c_main, 0.0, false);
            part("v", 0.5, 0.5, 0.20, 0.82, 0.40, 0.0, &c_main, 0.0, false);
        }
        "minus" => {
            part("h", 0.5, 0.5, 0.82, 0.20, 0.40, 0.0, &c_main, 0.0, false);
        }
        "check" | "ok" => {
            part("a", 0.33, 0.60, 0.34, 0.17, 0.38, 45.0, &c_main, 0.0, false);
            part("b", 0.60, 0.47, 0.58, 0.17, 0.38, -45.0, &c_main, 0.0, false);
        }
        "arrow_r" => {
            part("stem", 0.42, 0.5, 0.56, 0.18, 0.35, 0.0, &c_main, 0.0, false);
            part("u", 0.64, 0.38, 0.34, 0.18, 0.35, 45.0, &c_main, 0.0, false);
            part("d", 0.64, 0.62, 0.34, 0.18, 0.35, -45.0, &c_main, 0.0, false);
        }
        "arrow_l" => {
            part("stem", 0.58, 0.5, 0.56, 0.18, 0.35, 0.0, &c_main, 0.0, false);
            part("u", 0.36, 0.38, 0.34, 0.18, 0.35, -45.0, &c_main, 0.0, false);
            part("d", 0.36, 0.62, 0.34, 0.18, 0.35, 45.0, &c_main, 0.0, false);
        }
        "home" => {
            part("roof", 0.5, 0.38, 0.62, 0.62, 0.12, 45.0, &c_main, 0.0, false);
            part("base", 0.5, 0.64, 0.64, 0.44, 0.10, 0.0, &c_main, 0.0, false);
            part("door", 0.5, 0.72, 0.20, 0.28, 0.12, 0.0, c_dark, 0.0, false);
        }
        _ => {
            part("main", 0.5, 0.5, 0.62, 0.62, 0.24, 45.0, &c_main, 0.0, false);
        }
    }
    out.push_str(&format!("{ind}  </Item>\n", ind = indent));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_rbxmx_node(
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
    layout_order: Option<usize>,
    rasterize_shapes: bool,
    is_hud_root: bool,
    force_visible: Option<bool>,
) {
    let node = &nodes[ni];
    let l = &spec.layers[node.layer_idx];
    let is_raster_shape = super::shapes::layer_needs_shape_raster(l, rasterize_shapes);
    let (sh_pad_x, sh_pad_y) = if is_raster_shape {
        super::shapes::shape_raster_padding(l)
    } else {
        (0, 0)
    };
    let has_raster_pad = sh_pad_x > 0 || sh_pad_y > 0;
    let leaf_shape = is_raster_shape
        && node.children.is_empty()
        && l.text.is_empty()
        && l.icon.is_empty()
        && l.layout_kind.is_empty()
        && !node.is_scroll
        && !matches!(l.kind.as_str(), "bar" | "slot" | "cooldown_radial" | "radial" | "skill_node")
        && !(has_raster_pad && !parent_layout_kind.is_empty());
    let bg_alpha = l.bg_alpha();
    let transparent_bg = l.has_transparent_bg();
    let invisible = l.opacity <= 0.001;
    let is_close_vec = (l.icon.eq_ignore_ascii_case("close")
        || l.icon.eq_ignore_ascii_case("x")
        || (l.icon.is_empty() && super::types::is_close_glyph_text(&l.text)))
        && (l.text.is_empty() || super::types::is_close_glyph_text(&l.text));
    let is_vec_icon2d = l.kind == "icon2d"
        && !l.icon.is_empty()
        && !is_close_vec
        && resolve_layer_image(l, asset_map).is_empty();
    let badge_needs_label = l.kind == "badge"
        && !transparent_bg
        && !l.text.is_empty()
        && !is_close_vec
        && (layer_text_stroke_scale(l).is_some() || !l.rim.is_empty() || !l.pattern.is_empty() || l.anim == "shine");

    let cls = if leaf_shape {
        if l.clickable { "ImageButton" } else { "ImageLabel" }
    } else {
        match l.kind.as_str() {
            "panel" if l.id.to_lowercase().contains("search") => "TextBox",
            "input" => "TextBox",
            "panel" if node.is_scroll => "ScrollingFrame",
            "panel" if l.clickable => "TextButton",
            "button" | "toggle" | "skill_node" | "cooldown_radial" | "viewport_card" => "TextButton",
            "badge" if badge_needs_label && !l.clickable => "Frame",
            "icon2d" if is_vec_icon2d || is_close_vec => if l.clickable { "TextButton" } else { "Frame" },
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
    if leaf_shape && has_raster_pad {
        ws *= (l.w + sh_pad_x * 2).max(1) as f32 / (l.w.max(1) as f32);
        hs *= (l.h + sh_pad_y * 2).max(1) as f32 / (l.h.max(1) as f32);
    }
    let parent_is_zstack = matches!(parent_layout_kind, "zstack" | "overlay");
    if (!parent_layout_kind.is_empty() || parent_has_pad) && !parent_is_zstack {
        ws = ws.clamp(0.001, 1.0);
        hs = hs.clamp(0.001, 1.0);
    }
    let cx = (l.x as f32 - px) / pw.max(1.0) + (l.w as f32 / pw.max(1.0)) * 0.5;
    let cy = (l.y as f32 - py) / ph.max(1.0) + (l.h as f32 / ph.max(1.0)) * 0.5;

    let apply_hud_anchor = is_hud_root
        && l.w > 0
        && l.h > 0
        && !(ws >= 0.90 && hs >= 0.90)
        && l.role != "backdrop"
        && !l.anchor.eq_ignore_ascii_case("fill");
    let (anc_x, anc_y, pos_x, pos_y) = if apply_hud_anchor {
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
        let pad_off_x = if leaf_shape && has_raster_pad {
            if ax <= 0.01 { -(sh_pad_x as f32) } else if ax >= 0.99 { sh_pad_x as f32 } else { 0.0 }
        } else {
            0.0
        };
        let pad_off_y = if leaf_shape && has_raster_pad {
            if ay <= 0.01 { -(sh_pad_y as f32) } else if ay >= 0.99 { sh_pad_y as f32 } else { 0.0 }
        } else {
            0.0
        };
        let hpx = (l.x as f32 - px + l.w as f32 * ax + pad_off_x) / pw.max(1.0);
        let hpy = (l.y as f32 - py + l.h as f32 * ay + pad_off_y) / ph.max(1.0);
        (ax, ay, hpx, hpy)
    } else {
        (0.5, 0.5, cx, cy)
    };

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

    let toggle_has_label = l.kind == "toggle" && !l.text.is_empty();
    let slider_has_label = l.kind == "slider" && !l.text.is_empty();
    let is_radial_kind = matches!(l.kind.as_str(), "radial" | "cooldown_radial");
    let has_staged_radial = l.kind == "radial" && asset_map.contains_key(&format!("__radial:{}", l.id));
    let bg_trans = if invisible
        || transparent_bg
        || is_raster_shape
        || has_staged_radial
        || toggle_has_label
        || slider_has_label
        || matches!(l.kind.as_str(), "text" | "icon3d" | "image" | "icon2d" | "path" | "cooldown_radial" | "viewport_card")
    {
        1.0
    } else {
        (1.0 - l.opacity.clamp(0.0, 1.0) * bg_alpha).clamp(0.0, 1.0)
    };
    let is_active = l.active.unwrap_or(
        l.clickable
            || matches!(cls, "TextButton" | "ImageButton" | "TextBox" | "ScrollingFrame")
            || l.kind == "slider"
            || (l.kind == "panel" && !is_hud_root && node.depth == 1 && !transparent_bg && !invisible),
    );

    let is_studs = l.pattern == "studs" || l.pattern == "studs_stripes";
    let is_stripes = l.pattern == "stripes";
    let is_diag_stripes = l.pattern == "studs_stripes";
    let is_gloss = l.glossy == Some(true);
    let has_lip = !l.lip.is_empty();
    let has_shine_anim = l.anim == "shine";
    let has_2stop_grad = draw_box_chrome && !bg_bot.eq_ignore_ascii_case(bg);
    let has_text_stroke = layer_text_stroke_scale(l).is_some();
    let needs_bg_chrome = draw_box_chrome && !node.is_scroll && (is_studs || is_stripes || is_diag_stripes || is_gloss || has_lip || !l.rim.is_empty() || has_shine_anim);
    let split_btn_grad = ((cls == "TextButton" && has_2stop_grad && !l.text.is_empty()) || needs_bg_chrome)
        && !matches!(l.kind.as_str(), "toggle" | "slider" | "radial" | "cooldown_radial" | "viewport_card" | "divider");
    let panel_has_label = l.kind == "panel" && !l.text.is_empty() && !is_close_vec && cls != "TextBox";
    let split_label_only = !split_btn_grad
        && !transparent_bg
        && !l.text.is_empty()
        && !is_close_vec
        && !matches!(l.kind.as_str(), "toggle" | "slider" | "bar" | "radial" | "cooldown_radial" | "viewport_card" | "slot" | "tooltip" | "dialogue" | "skill_node")
        && ((cls == "TextButton" && (has_text_stroke || is_raster_shape)) || badge_needs_label || panel_has_label);
    let direct_grad = has_2stop_grad && !split_btn_grad && !toggle_has_label && !slider_has_label && !is_radial_kind && l.kind != "viewport_card" && l.kind != "divider";
    let eff_bg_trans = if split_btn_grad { 1.0 } else { bg_trans };
    let eff_bg_xml = if l.kind == "divider" {
        let lc = if !l.accent.is_empty() { &l.accent } else if !l.border.is_empty() { &l.border } else if !l.bg_top.is_empty() { &l.bg_top } else { "#475569" };
        rbx_xml_c3(lc, "#475569")
    } else if l.kind == "toggle" && !toggle_has_label {
        if l.value >= 0.5 {
            rbx_xml_c3(if l.accent.is_empty() { "#22c55e" } else { &l.accent }, "#22c55e")
        } else {
            rbx_xml_c3(bg, "#334155")
        }
    } else if direct_grad {
        "<R>1</R><G>1</G><B>1</B>".to_string()
    } else {
        rbx_xml_c3(bg, "#167ad0")
    };
    let grad_rot = layer_grad_rot_deg(l.grad_angle);
    let font_face_xml = rbx_font_face_xml(l, spec);
    let default_center = matches!(l.kind.as_str(), "button" | "badge" | "toggle" | "skill_node");
    let align_tok = rbx_text_x_align_tok(&l.align, default_center);

    let mut extra_props = String::new();
    let eff_vis = force_visible.or(if l.start_hidden { Some(false) } else { None });
    if let Some(vis) = eff_vis {
        extra_props.push_str(&format!("<bool name=\"Visible\">{}</bool>", if vis { "true" } else { "false" }));
    }
    if let Some(ord) = layout_order {
        extra_props.push_str(&format!("<int name=\"LayoutOrder\">{}</int>", ord));
    }
    if l.rot_deg.abs() > 0.001 {
        extra_props.push_str(&format!("<float name=\"Rotation\">{:.2}</float>", l.rot_deg));
    }
    if matches!(cls, "TextButton" | "ImageButton") {
        extra_props.push_str("<bool name=\"AutoButtonColor\">false</bool>");
    }
    let suppress_direct_text = split_btn_grad
        || split_label_only
        || is_close_vec
        || matches!(l.kind.as_str(), "toggle" | "cooldown_radial" | "viewport_card" | "skill_node");
    if suppress_direct_text {
        if matches!(cls, "TextButton" | "TextLabel" | "TextBox") {
            extra_props.push_str(&format!("<string name=\"Text\"></string>{}", font_face_xml));
        }
    } else if cls == "TextBox" {
        extra_props.push_str(&format!(
            "<string name=\"Text\"></string><string name=\"PlaceholderText\">{}</string><Color3 name=\"TextColor3\">{}</Color3>{}<bool name=\"TextScaled\">true</bool><bool name=\"ClearTextOnFocus\">false</bool><token name=\"TextXAlignment\">0</token>",
            xml_esc(&l.text), rbx_xml_c3(fg, "#ffffff"), font_face_xml
        ));
    } else if matches!(cls, "TextButton" | "TextLabel") {
        let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
        let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
        let txt_tr_xml = if l.opacity < 0.999 {
            format!("<float name=\"TextTransparency\">{:.3}</float>", (1.0 - l.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0))
        } else {
            String::new()
        };
        extra_props.push_str(&format!(
            "<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3>{}{}{}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">{}</token><token name=\"TextYAlignment\">2</token>",
            xml_esc(&rtxt), rbx_xml_c3(fg, "#ffffff"), font_face_xml, rich_xml, txt_tr_xml, align_tok
        ));
    }
    if cls == "ScrollingFrame" {
        let auto_tok = match l.scroll.as_str() {
            "x" => 1,
            "xy" => 3,
            _ => 2,
        };
        extra_props.push_str(&format!(
            "<UDim2 name=\"CanvasSize\"><XS>0</XS><XO>0</XO><YS>0</YS><YO>0</YO></UDim2><token name=\"AutomaticCanvasSize\">{}</token><bool name=\"ScrollingEnabled\">true</bool><int name=\"ScrollBarThickness\">6</int>",
            auto_tok
        ));
    }
    if matches!(cls, "ImageLabel" | "ImageButton") {
        let live_rbx = resolve_layer_image(l, asset_map);
        // Rasterized ShapeArt PNGs are already baked at exact widget aspect ratio -> use Stretch (0)
        // (or Fit (3) for icon2d / vector path) so studs, borders, and corner radii scale 1:1 at every resolution!
        // Only explicit user `slice=...` sprites use ScaleType.Slice (1).
        let scale_mode = l.effective_image_scale();
        let scale_tok = if leaf_shape {
            if super::shapes::layer_is_vector_path(l) || l.kind == "icon2d" {
                3 // Fit
            } else {
                0 // Stretch exact-aspect baked chrome
            }
        } else {
            match scale_mode {
                "stretch" => 0,
                "slice" => 1,
                "tile" => 2,
                "crop" => 4,
                _ => 3, // "fit" (default)
            }
        };
        extra_props.push_str(&format!(
            "<Content name=\"Image\"><url>{}</url></Content><token name=\"ScaleType\">{}</token>",
            xml_esc(live_rbx), scale_tok
        ));
        if !leaf_shape && l.slice_center.is_some() {
            let (iw, ih) = l.image_path
                .as_deref()
                .and_then(super::img_decode::probe_image_dimensions)
                .unwrap_or((0, 0));
            if let Some([x0, y0, x1, y1]) = l.resolve_slice_center(iw as i32, ih as i32) {
                let sscale = l.resolve_slice_scale(iw as i32, ih as i32);
                let ss_str = if (sscale - 1.0).abs() < 1e-4 { "1".to_string() } else { format!("{:.4}", sscale) };
                extra_props.push_str(&format!(
                    "<Rect2D name=\"SliceCenter\"><min><X>{}</X><Y>{}</Y></min><max><X>{}</X><Y>{}</Y></max></Rect2D><float name=\"SliceScale\">{}</float>",
                    x0, y0, x1, y1, ss_str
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
    let clip_ok = !(is_raster_shape && has_raster_pad);
    if l.clip_children
        || cls == "ScrollingFrame"
        || l.kind == "minimap"
        || l.kind == "cooldown_radial"
        || (clip_ok && (cls == "TextButton" || l.kind == "bar"))
    {
        extra_props.push_str("<bool name=\"ClipsDescendants\">true</bool>");
    }

    out.push_str(&format!(
        "{ind}<Item class=\"{cls}\"><Properties>\
         <string name=\"Name\">{name}</string>\
         <Vector2 name=\"AnchorPoint\"><X>{ax:.1}</X><Y>{ay:.1}</Y></Vector2>\
         <UDim2 name=\"Position\">{pos}</UDim2>\
         <UDim2 name=\"Size\">{sz}</UDim2>\
         <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
         <float name=\"BackgroundTransparency\">{bt:.3}</float>\
         <bool name=\"Active\">{act}</bool>\
         <int name=\"BorderSizePixel\">0</int>\
         <int name=\"ZIndex\">{z}</int>{tp}</Properties>\n",
        ind = indent, cls = cls, name = xml_esc(&safe_ident(&l.id, node.layer_idx)),
        ax = anc_x, ay = anc_y,
        pos = rbx_scale_udim2(pos_x, pos_y), sz = rbx_scale_udim2(ws, hs),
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
            "{ind}  <Item class=\"UIStroke\"><Properties><string name=\"Name\">BorderStroke</string><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{st:.4}</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item>\n",
            ind = indent, bc = rbx_xml_c3(brd, "#2c150b"), st = st_scale
        ));
    }
    let img_2stop_grad = matches!(cls, "ImageLabel" | "ImageButton")
        && !leaf_shape
        && !l.bg_top.is_empty()
        && !l.bg_bot.is_empty()
        && !l.bg_top.eq_ignore_ascii_case(&l.bg_bot)
        && !transparent_bg;
    if direct_grad || img_2stop_grad {
        let [tr, tg, tb] = hex_to_rgb_f32(bg);
        let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
        out.push_str(&format!(
            "{ind}  <Item class=\"UIGradient\"><Properties><float name=\"Rotation\">{rot}</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item>\n",
            ind = indent, rot = grad_rot, tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
        ));
    }
    let lk = l.layout_kind.to_lowercase();
    let this_is_zstack = matches!(lk.as_str(), "zstack" | "overlay");
    let this_has_layout = node.is_scroll || (!lk.is_empty() && !this_is_zstack);
    emit_str_tag_xml(out, "_MFKind", &l.kind, indent);
    emit_str_tag_xml(out, "_MFAnim", &l.anim, indent);
    if l.pattern == "rainbow" {
        emit_str_tag_xml(out, "_MFPattern", "rainbow", indent);
    }
    emit_str_tag_xml(out, "_MFAction", &l.action, indent);
    emit_str_tag_xml(out, "_MFTabGroup", &l.tab_group, indent);
    emit_str_tag_xml(out, "_MFTabPage", &l.tab_page, indent);
    emit_str_tag_xml(out, "_MFHotkey", &l.hotkey, indent);
    emit_str_tag_xml(out, "_MFState", &l.state, indent);
    if l.hide_on_touch {
        emit_str_tag_xml(out, "_MFHideOnTouch", "true", indent);
    }
    if matches!(l.kind.as_str(), "bar" | "slider" | "radial" | "cooldown_radial") {
        emit_str_tag_xml(out, "_MFValue", &format!("{:.4}", l.value.clamp(0.0, 1.0)), indent);
    }
    if l.kind == "toggle" {
        emit_str_tag_xml(out, "_MFChecked", if l.value >= 0.5 { "true" } else { "false" }, indent);
        emit_str_tag_xml(out, "_MFCheckedColor", if l.accent.is_empty() { "#22c55e" } else { &l.accent }, indent);
        emit_str_tag_xml(out, "_MFUncheckedColor", if l.bg_top.is_empty() { "#334155" } else { &l.bg_top }, indent);
    }
    // Contextual text stroke + Scale-only font_px vertical padding on `text` widgets (matches MeshForge font_px 1:1 in Roblox TextScaled)
    if !split_btn_grad && !split_label_only && (l.kind == "text" || (l.kind == "button" && transparent_bg)) {
        emit_text_stroke_xml(out, l, indent);
        if l.kind == "text" && l.font_px > 0.5 && !l.text.is_empty() && l.h > 8 {
            let line_cnt = l.text.lines().count().max(1) as f32;
            let target_h = if line_cnt > 1.5 {
                l.font_px * (line_cnt * 1.18)
            } else {
                l.font_px * 1.12
            };
            let py = if target_h < (l.h as f32) * 0.94 {
                ((1.0 - target_h / (l.h as f32)) * 0.5).clamp(0.02, 0.38)
            } else {
                0.0
            };
            // Prevent Roblox TextScaled from overflowing narrow diamond/badge boxes on multi-line labels
            let px_pad = if line_cnt > 1.5 { 0.08 } else { 0.0 };
            if py > 0.01 || px_pad > 0.01 {
                out.push_str(&format!(
                    "{ind}  <Item class=\"UIPadding\"><Properties><UDim name=\"PaddingTop\"><S>{py:.4}</S><O>0</O></UDim><UDim name=\"PaddingBottom\"><S>{py:.4}</S><O>0</O></UDim><UDim name=\"PaddingLeft\"><S>{px:.4}</S><O>0</O></UDim><UDim name=\"PaddingRight\"><S>{px:.4}</S><O>0</O></UDim></Properties></Item>\n",
                    ind = indent, py = py, px = px_pad,
                ));
            }
        }
    }
    if split_btn_grad {
        let [tr, tg, tb] = hex_to_rgb_f32(bg);
        let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
        if has_lip {
            out.push_str(&format!(
                "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">LipBack</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{lip}</Color3><float name=\"BackgroundTransparency\">0</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zl}</int></Properties>{lc}</Item>\n",
                ind = indent, lip = rbx_xml_c3(&l.lip, "#3a1c0e"), zl = node.layer_idx.max(1),
                lc = if emit_corner { format!("<Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{:.4}</S><O>0</O></UDim></Properties></Item>", r_scale) } else { String::new() },
            ));
        }
        let (bg_ay, bg_py, bg_sy) = if has_lip { ("0", "0", "0.88") } else { ("0.5", "0.5", "1") };
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">BgFill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>{ay}</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>{py}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>{sy}</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">{bt:.3}</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int></Properties>\n",
            ind = indent, ay = bg_ay, py = bg_py, sy = bg_sy, bt = if is_stripes { 1.0 } else { bg_trans }, z = node.layer_idx + 1,
        ));
        if emit_corner {
            out.push_str(&format!(
                "{ind}    <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item>\n",
                ind = indent, cs = r_scale,
            ));
        }
        if is_stripes {
            let scnt = ((l.w as f32 / (l.h.max(1) as f32 * 0.65)).round() as i32).clamp(6, 20);
            let sw_stripe = 1.0 / (scnt as f32);
            let c_a = rbx_xml_c3(bg, "#ffd84d");
            let c_b = rbx_xml_c3(bg_bot, "#f59e0b");
            out.push_str(&format!(
                "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">StripesClip</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int></Properties>\n",
                ind = indent, z = node.layer_idx + 1,
            ));
            for si in 0..scnt {
                out.push_str(&format!(
                    "{ind}      <Item class=\"Frame\"><Properties><string name=\"Name\">Stripe_{sn}</string><Vector2 name=\"AnchorPoint\"><X>0</X><Y>0</Y></Vector2><UDim2 name=\"Position\"><XS>{sx:.4}</XS><XO>0</XO><YS>0</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{sw:.4}</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{col}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int></Properties></Item>\n",
                    ind = indent, sn = si + 1, sx = si as f32 * sw_stripe, sw = sw_stripe + 0.002, col = if si % 2 == 0 { &c_a } else { &c_b }, z = node.layer_idx + 1,
                ));
            }
            out.push_str(&format!("{ind}    </Item>\n", ind = indent));
        } else if l.pattern == "rainbow" {
            out.push_str(&format!(
                "{ind}    <Item class=\"UIGradient\"><Properties><float name=\"Rotation\">15</float><ColorSequence name=\"Color\">0 1 0.251 0.506 0 0.33 1 0.839 0.251 0 0.66 0.220 0.910 0.502 0 1 0.220 0.741 0.973 0 </ColorSequence></Properties></Item>\n",
                ind = indent,
            ));
        } else {
            out.push_str(&format!(
                "{ind}    <Item class=\"UIGradient\"><Properties><float name=\"Rotation\">{rot}</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item>\n",
                ind = indent, rot = grad_rot, tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
            ));
        }
        if is_gloss {
            let is_round = r_scale >= 0.4;
            let gw = if is_round { 0.72 } else { 0.98 };
            let gh = if is_round { 0.28 } else { 0.36 };
            let gcy = if is_round { 0.22 } else { 0.19 };
            let grad_r = if is_round { 0.5 } else { r_scale.clamp(0.04, 0.5) };
            out.push_str(&format!(
                "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Gloss</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>{gcy:.3}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{gw:.3}</XS><XO>0</XO><YS>{gh:.3}</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">0</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zg}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{gr:.3}</S><O>0</O></UDim></Properties></Item><Item class=\"UIGradient\"><Properties><float name=\"Rotation\">90</float><NumberSequence name=\"Transparency\">0 0.78 0 0.55 0.93 0 1 1 0 </NumberSequence></Properties></Item></Item>\n",
                ind = indent, gcy = gcy, gw = gw, gh = gh, zg = node.layer_idx + 3, gr = grad_r,
            ));
        }
        if is_studs {
            let mut stud_tile = 26.0_f32;
            let mut scols = ((l.w as f32 / stud_tile).round() as i32).clamp(2, 18);
            let mut srows = ((l.h as f32 / stud_tile).round() as i32).clamp(1, 12);
            while scols * srows > 144 {
                stud_tile *= 1.25;
                scols = ((l.w as f32 / stud_tile).round() as i32).clamp(2, 18);
                srows = ((l.h as f32 / stud_tile).round() as i32).clamp(1, 12);
            }
            let cw_s = 1.0 / (scols.max(1) as f32);
            let ch_s = 1.0 / (srows.max(1) as f32);
            out.push_str(&format!(
                "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">StudsOverlay</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zs}</int></Properties>\n\
                 {ind}      <Item class=\"UIGridLayout\"><Properties><token name=\"SortOrder\">2</token><UDim2 name=\"CellSize\"><XS>{cw:.5}</XS><XO>0</XO><YS>{ch:.5}</YS><YO>0</YO></UDim2><UDim2 name=\"CellPadding\"><XS>0</XS><XO>0</XO><YS>0</YS><YO>0</YO></UDim2></Properties></Item>\n",
                ind = indent, zs = node.layer_idx + 2, cw = cw_s, ch = ch_s,
            ));
            for si in 1..=(scols * srows).min(144) {
                out.push_str(&format!(
                    "{ind}      <Item class=\"Frame\"><Properties><string name=\"Name\">Stud_{si}</string><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"LayoutOrder\">{si}</int><int name=\"ZIndex\">{zs}</int></Properties>\n\
                     {ind}        <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"Thickness\">1</float><float name=\"Transparency\">0.88</float><token name=\"ApplyStrokeMode\">1</token></Properties></Item>\n\
                     {ind}        <Item class=\"Frame\"><Properties><string name=\"Name\">Cap</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.54</XS><XO>0</XO><YS>0.54</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">0.85</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zc}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item><Item class=\"UIGradient\"><Properties><float name=\"Rotation\">135</float><ColorSequence name=\"Color\">0 1 1 1 0 1 0 0 0 0 </ColorSequence></Properties></Item><Item class=\"UIStroke\"><Properties><Color3 name=\"Color\"><R>0</R><G>0</G><B>0</B></Color3><float name=\"Thickness\">1</float><float name=\"Transparency\">0.78</float><token name=\"ApplyStrokeMode\">1</token></Properties></Item></Item>\n\
                     {ind}      </Item>\n",
                    ind = indent, si = si, zs = node.layer_idx + 2, zc = node.layer_idx + 3,
                ));
            }
            out.push_str(&format!("{ind}    </Item>\n", ind = indent));
        }
        if is_diag_stripes {
            out.push_str(&format!(
                "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">DiagStripes</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1.65</XS><XO>0</XO><YS>2.80</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><float name=\"Rotation\">-25</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zd}</int></Properties>\n",
                ind = indent, zd = node.layer_idx + 3,
            ));
            for bi in 0..7 {
                let bx = 0.06 + (bi as f32) * 0.145;
                out.push_str(&format!(
                    "{ind}      <Item class=\"Frame\"><Properties><string name=\"Name\">DiagStripe_{bn}</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{bx:.3}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.065</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">0.82</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zd}</int></Properties></Item>\n",
                    ind = indent, bn = bi + 1, bx = bx, zd = node.layer_idx + 3,
                ));
            }
            out.push_str(&format!("{ind}    </Item>\n", ind = indent));
        }
        if has_shine_anim {
            out.push_str(&format!(
                "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">ShineSweep</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>-0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.24</XS><XO>0</XO><YS>1.80</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">0.68</float><float name=\"Rotation\">22</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zsh}</int></Properties><Item class=\"UIGradient\"><Properties><float name=\"Rotation\">0</float><NumberSequence name=\"Transparency\">0 1 0 0.5 0.35 0 1 1 0 </NumberSequence></Properties></Item></Item>\n",
                ind = indent, zsh = node.layer_idx + 4,
            ));
        }
        if !l.rim.is_empty() {
            let rim_border_px = if l.stroke_none { 0.0 } else { l.stroke_px.max(1) as f32 };
            let rim_inset_px = rim_border_px + 1.8;
            let rim_w = (1.0 - (2.0 * rim_inset_px) / (l.w.max(12) as f32)).clamp(0.74, 0.992);
            let rim_h = (1.0 - (2.0 * rim_inset_px) / (l.h.max(12) as f32)).clamp(0.66, 0.992);
            let rim_th = (2.0 / (l.w.min(l.h).max(12) as f32)).clamp(0.008, 0.055);
            out.push_str(&format!(
                "{ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">InnerRim</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{rw:.4}</XS><XO>0</XO><YS>{rh:.4}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zr}</int></Properties>\n\
                 {ind}      <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{rc:.4}</S><O>0</O></UDim></Properties></Item>\n\
                 {ind}      <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{rc3}</Color3><float name=\"Thickness\">{rt:.4}</float><float name=\"Transparency\">0.080</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item>\n\
                 {ind}    </Item>\n",
                ind = indent, rw = rim_w, rh = rim_h, zr = node.layer_idx + 4, rc = (r_scale * 0.88).max(0.02), rc3 = rbx_xml_c3(&l.rim, "#ffffff"), rt = rim_th,
            ));
        }
        out.push_str(&format!("{ind}  </Item>\n", ind = indent));
    }
    if is_raster_shape && !leaf_shape {
        let live_rbx = resolve_layer_image(l, asset_map);
        let cw = (l.w + sh_pad_x * 2).max(1) as u32;
        let ch = (l.h + sh_pad_y * 2).max(1) as u32;
        // Exact-aspect baked ShapeArt scales 1:1 across all viewport resolutions with Stretch (0)
        // (no fixed-pixel 9-slice corner/border/stud distortion on non-1080p viewports!).
        let sc_tok = if !l.path_data.is_empty() { 3 } else { 0 };
        let sh_ws = if sh_pad_x > 0 { (cw as f32) / (l.w.max(1) as f32) } else { 1.0 };
        let sh_hs = if sh_pad_y > 0 { (ch as f32) / (l.h.max(1) as f32) } else { 1.0 };
        out.push_str(&format!(
            "{ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">ShapeArt</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{sw:.4}</XS><XO>0</XO><YS>{sh:.4}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">{sc}</token></Properties></Item>\n",
            ind = indent, sw = sh_ws, sh = sh_hs, z = node.layer_idx + 1, img = xml_esc(live_rbx), sc = sc_tok,
        ));
    }
    let lw_f_xml = l.w.max(16) as f32;
    let lh_f_xml = l.h.max(8) as f32;
    let has_inline_btn_icon = matches!(l.kind.as_str(), "button" | "badge") && !is_close_vec && !l.icon.is_empty();
    let eff_px_xml = if l.font_px > 0.5 { l.font_px } else { (lh_f_xml * 0.48).clamp(14.0, 28.0) };
    let target_h_xml = if l.font_px > 0.5 {
        (eff_px_xml * 2.02).clamp(18.0, lh_f_xml * 0.84)
    } else {
        (eff_px_xml * 1.82).max(lh_f_xml * 0.46).min(lh_f_xml * 0.84)
    };
    let lbl_h_xml = (target_h_xml / lh_f_xml).clamp(0.42, 0.84);
    let mut inline_lb = (0.50_f32, 0.92_f32, align_tok, true);
    let inline_icon_key = format!("__icon:{}", l.id);
    let staged_inline_icon = asset_map.get(&inline_icon_key).map(|s| s.as_str()).unwrap_or("");
    if is_vec_icon2d {
        emit_vector_icon_xml(out, &l.icon, fg, node.layer_idx + 2, indent);
    } else if has_inline_btn_icon {
        let ic_ind = format!("{}  ", indent);
        let (ic_cx, ic_w, ic_h) = if l.text.is_empty() {
            (0.50, 0.62, 0.62)
        } else {
            let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
            let icon_px = (lh_f_xml * 0.56).clamp(16.0, (lw_f_xml * 0.28).min(lh_f_xml * 0.64).max(16.0));
            let est_txt_w = ((l.text.chars().count().max(1) as f32) * target_h_xml * 0.52)
                .max(super::font::styled_text_width_px(&l.text, eff_px_xml, fstyle) as f32 * 1.32);
            let gap_px = (icon_px * 0.28).clamp(5.0, 12.0);
            let max_group_w = lw_f_xml * 0.90;
            let use_txt = est_txt_w.min((max_group_w - icon_px - gap_px).max(max_group_w * 0.56));
            let total_w = icon_px + gap_px + use_txt;
            let start_x = ((lw_f_xml - total_w) * 0.5).max(lw_f_xml * 0.05);
            let lb_left = start_x + icon_px + gap_px;
            let lb_right = (lb_left + use_txt + lw_f_xml * 0.06).min(lw_f_xml * 0.96);
            let lb_w = ((lb_right - lb_left) / lw_f_xml).clamp(0.40, 0.86);
            let lb_cx = (((lb_left + lb_right) * 0.5) / lw_f_xml).clamp(0.36, 0.86);
            inline_lb = (lb_cx, lb_w, 0, false);
            (
                ((start_x + icon_px * 0.5) / lw_f_xml).clamp(0.10, 0.42),
                (icon_px / lw_f_xml).clamp(0.10, 0.40),
                (icon_px / lh_f_xml).clamp(0.42, 0.64),
            )
        };
        if !staged_inline_icon.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">Icon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{cx:.4}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{iw:.4}</XS><XO>0</XO><YS>{ih:.4}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">3</token></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item></Item>\n",
                ind = indent, cx = ic_cx, iw = ic_w, ih = ic_h, z4 = node.layer_idx + 4, img = xml_esc(staged_inline_icon),
            ));
        } else {
            out.push_str(&format!(
                "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Icon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{cx:.4}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{iw:.4}</XS><XO>0</XO><YS>{ih:.4}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n",
                ind = indent, cx = ic_cx, iw = ic_w, ih = ic_h, z4 = node.layer_idx + 4,
            ));
            emit_vector_icon_xml(out, &l.icon, fg, node.layer_idx + 4, &ic_ind);
            out.push_str(&format!("{ind}  </Item>\n", ind = indent));
        }
    }
    if (split_btn_grad || split_label_only) && !l.text.is_empty() && !is_close_vec {
        let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
        let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
        let lbl_ind = format!("{}  ", indent);
        let (lx, lw, l_al, _l_wrap) = inline_lb;
        let lh = if l.font_px > 0.5 || has_inline_btn_icon { lbl_h_xml } else { 0.80 };
        // CRITICAL: In Roblox XML, setting TextWrapped=false after TextScaled=true silently resets TextScaled=false!
        // Always emit TextWrapped=true with TextScaled=true so button/badge labels actually scale to fill their bounds.
        out.push_str(&format!(
            "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{lx:.4}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{lw:.4}</XS><XO>0</XO><YS>{lh:.4}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}{rich}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">{al}</token></Properties>\n",
            ind = indent, lx = lx, lw = lw, lh = lh, z2 = node.layer_idx + 5, txt = xml_esc(&rtxt), fgc = rbx_xml_c3(fg, "#ffffff"),
            ff = font_face_xml, rich = rich_xml, al = l_al,
        ));
        emit_text_stroke_xml(out, l, &lbl_ind);
        out.push_str(&format!("{ind}  </Item>\n", ind = indent));
    }
    if l.aspect_ratio > 0.01 {
        let dom_tok = if matches!(parent_layout_kind, "hstack" | "flex_row" | "row") { 1 } else { 0 };
        out.push_str(&format!(
            "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{ar:.4}</float><token name=\"DominantAxis\">{dom}</token></Properties></Item>\n",
            ind = indent, ar = l.aspect_ratio, dom = dom_tok,
        ));
    } else if apply_hud_anchor {
        let hud_ar = (l.w as f32 / l.h.max(1) as f32).clamp(0.1, 20.0);
        out.push_str(&format!(
            "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{ar:.4}</float><token name=\"DominantAxis\">0</token><token name=\"AspectType\">0</token></Properties></Item>\n",
            ind = indent, ar = hud_ar,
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
        if !is_raster_shape {
            let pct = l.value.clamp(0.0, 1.0);
            let (acc_top, acc_bot_opt) = if l.accent.is_empty() {
                ("#22d3ee", None)
            } else if let Some((a1, a2)) = l.accent.split_once(',') {
                (a1.trim(), Some(a2.trim()))
            } else {
                (l.accent.as_str(), None)
            };
            let fill_bg = if acc_bot_opt.is_some() { "<R>1</R><G>1</G><B>1</B>".to_string() } else { rbx_xml_c3(acc_top, "#22d3ee") };
            let fill_grad = if let Some(ab) = acc_bot_opt {
                let [r1, g1, b1] = hex_to_rgb_f32(acc_top);
                let [r2, g2, b2] = hex_to_rgb_f32(ab);
                format!("<Item class=\"UIGradient\"><Properties><float name=\"Rotation\">{}</float><ColorSequence name=\"Color\">0 {:.3} {:.3} {:.3} 0 1 {:.3} {:.3} {:.3} 0 </ColorSequence></Properties></Item>", grad_rot, r1, g1, b1, r2, g2, b2)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "{ind}  <Item class=\"UIPadding\"><Properties><UDim name=\"PaddingLeft\"><S>0.012</S><O>0</O></UDim><UDim name=\"PaddingRight\"><S>0.012</S><O>0</O></UDim><UDim name=\"PaddingTop\"><S>0.10</S><O>0</O></UDim><UDim name=\"PaddingBottom\"><S>0.10</S><O>0</O></UDim></Properties></Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{pct:.4}</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{acc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zf}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item>{fgd}</Item>\n",
                ind = indent, pct = pct, acc = fill_bg, zf = node.layer_idx + 2, cs = r_scale, fgd = fill_grad,
            ));
        }
        if !l.text.is_empty() {
            let (rtxt, is_rich) = rich_to_roblox_richtext(&l.text);
            let rich_xml = if is_rich { "<bool name=\"RichText\">true</bool>" } else { "" };
            let lbl_ind = format!("{}  ", indent);
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.90</XS><XO>0</XO><YS>0.78</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zl}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}{rich}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">2</token></Properties>\n",
                ind = indent, zl = node.layer_idx + 3, txt = xml_esc(&rtxt), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml, rich = rich_xml,
            ));
            if layer_text_stroke_scale(l).is_some() {
                emit_text_stroke_xml(out, l, &lbl_ind);
            } else {
                out.push_str(&format!(
                    "{lbl_ind}  <Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.031</R><G>0.039</G><B>0.063</B></Color3><float name=\"Thickness\">0.0360</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item>\n"
                ));
            }
            out.push_str(&format!("{ind}  </Item>\n", ind = indent));
        }
    } else if l.kind == "toggle" {
        let checked = l.value >= 0.5;
        let kx = if checked { "0.73" } else { "0.27" };
        let trk_c = if checked {
            rbx_xml_c3(if l.accent.is_empty() { "#22c55e" } else { &l.accent }, "#22c55e")
        } else {
            rbx_xml_c3(bg, "#334155")
        };
        if l.text.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Knob</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{kx}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.42</XS><XO>0</XO><YS>0.76</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zk}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n",
                ind = indent, kx = kx, zk = node.layer_idx + 3,
            ));
        } else {
            let lbl_ind = format!("{}  ", indent);
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.34</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.66</XS><XO>0</XO><YS>0.84</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zt}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">0</token></Properties>\n",
                ind = indent, zt = node.layer_idx + 2, txt = xml_esc(&l.text), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
            emit_text_stroke_xml(out, l, &lbl_ind);
            out.push_str(&format!(
                "{ind}  </Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Track</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.84</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.30</XS><XO>0</XO><YS>0.78</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{tc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zt}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item><Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{st:.4}</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token></Properties></Item>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Knob</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{kx}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.42</XS><XO>0</XO><YS>0.76</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zk}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n\
                 {ind}  </Item>\n",
                ind = indent, tc = trk_c, bc = rbx_xml_c3(brd, "#2c150b"), st = st_scale, zt = node.layer_idx + 2, kx = kx, zk = node.layer_idx + 3,
            ));
        }
    } else if l.kind == "slider" {
        let pct = l.value.clamp(0.0, 1.0);
        let acc = if l.accent.is_empty() { "#38bdf8" } else { &l.accent };
        if l.text.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{pct:.4}</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{acc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zf}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Knob</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{pct:.4}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.08</XS><XO>0</XO><YS>1.4</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zk}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n",
                ind = indent, pct = pct, acc = rbx_xml_c3(acc, "#38bdf8"), zf = node.layer_idx + 2, zk = node.layer_idx + 3,
            ));
        } else {
            let lbl_ind = format!("{}  ", indent);
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.34</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>0.42</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zt}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">0</token></Properties>\n",
                ind = indent, zt = node.layer_idx + 2, txt = xml_esc(&l.text), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
            emit_text_stroke_xml(out, l, &lbl_ind);
            out.push_str(&format!(
                "{ind}  </Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Track</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.72</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>0.24</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{tc}</Color3><bool name=\"Active\">true</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zt}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item><Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{st:.4}</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token></Properties></Item>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{pct:.4}</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{acc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zf}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item></Item>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Knob</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{pct:.4}</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.12</XS><XO>0</XO><YS>2.20</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zk}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item><Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{acc}</Color3><float name=\"Thickness\">0.19</float><token name=\"ApplyStrokeMode\">1</token><token name=\"StrokeSizingMode\">1</token></Properties></Item></Item>\n\
                 {ind}  </Item>\n",
                ind = indent, tc = rbx_xml_c3(bg, "#1e293b"), bc = rbx_xml_c3(brd, "#2c150b"), st = st_scale, zt = node.layer_idx + 2, pct = pct, acc = rbx_xml_c3(acc, "#38bdf8"), zf = node.layer_idx + 3, zk = node.layer_idx + 4,
            ));
        }
    } else if l.kind == "radial" {
        let radial_key = format!("__radial:{}", l.id);
        let staged_radial = asset_map.get(&radial_key).map(|s| s.as_str()).unwrap_or("");
        if !staged_radial.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n\
                 {ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">RingArt</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">3</token></Properties></Item>\n\
                 {ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.52</XS><XO>0</XO><YS>0.32</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">2</token></Properties><Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.024</R><G>0.031</G><B>0.055</B></Color3><float name=\"Thickness\">0.0360</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item></Item>\n",
                ind = indent, z2 = node.layer_idx + 2, img = xml_esc(staged_radial), z4 = node.layer_idx + 4, txt = xml_esc(&l.text), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        } else {
            let pct = l.value.clamp(0.0, 1.0);
            let r_rot = (pct * 360.0).min(180.0);
            let l_rot = 180.0 + (pct * 360.0 - 180.0).clamp(0.0, 180.0);
            let r_vis = if pct > 0.001 { "true" } else { "false" };
            let l_vis = if pct > 0.5 { "true" } else { "false" };
            let acc = if l.accent.is_empty() { &spec.theme.card_corner_accent } else { &l.accent };
            let hole_c = rbx_xml_c3(bg, "#121c2c");
            let grad_ind = format!("{}      ", indent);
            out.push_str(&format!(
                "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">RightClip</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.75</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.5</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Visible\">{rv}</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int></Properties>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>2</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{acc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item>\n",
                ind = indent, rv = r_vis, z2 = node.layer_idx + 2, acc = rbx_xml_c3(acc, "#38bdf8"),
            ));
            emit_radial_mask_xml(out, r_rot, &grad_ind);
            out.push_str(&format!(
                "{ind}    </Item>\n\
                 {ind}  </Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">LeftClip</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.25</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.5</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Visible\">{lv}</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int></Properties>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>1</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>2</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{acc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item>\n",
                ind = indent, lv = l_vis, z2 = node.layer_idx + 2, acc = rbx_xml_c3(acc, "#38bdf8"),
            ));
            emit_radial_mask_xml(out, l_rot, &grad_ind);
            out.push_str(&format!(
                "{ind}    </Item>\n\
                 {ind}  </Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">CenterMask</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.68</XS><XO>0</XO><YS>0.68</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{hc}</Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0.5</S><O>0</O></UDim></Properties></Item>\n\
                 {ind}    <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.84</XS><XO>0</XO><YS>0.56</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><token name=\"TextXAlignment\">2</token></Properties><Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.024</R><G>0.031</G><B>0.055</B></Color3><float name=\"Thickness\">0.0480</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item></Item>\n\
                 {ind}  </Item>\n",
                ind = indent, hc = hole_c, z3 = node.layer_idx + 3, z4 = node.layer_idx + 4, txt = xml_esc(&l.text), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        }
    } else if l.kind == "cooldown_radial" {
        let pct = l.value.clamp(0.0, 1.0);
        let cd_txt = if !l.sub_text.is_empty() {
            l.sub_text.clone()
        } else if !l.text.is_empty() {
            l.text.clone()
        } else if pct > 0.01 {
            format!("{:.1}s", pct * 5.0)
        } else {
            String::new()
        };
        let cd_art_key = format!("__cooldown:{}", l.id);
        let staged_cd_art = asset_map.get(&cd_art_key).map(|s| s.as_str()).unwrap_or("");
        if !staged_cd_art.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n\
                 {ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">CooldownArt</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">0</token></Properties></Item>\n\
                 {ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">CooldownLabel</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.78</XS><XO>0</XO><YS>0.38</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">2</token></Properties><Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.031</R><G>0.039</G><B>0.055</B></Color3><float name=\"Thickness\">0.0380</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item></Item>\n",
                ind = indent, z2 = node.layer_idx + 2, img = xml_esc(staged_cd_art), z4 = node.layer_idx + 4, txt = xml_esc(&cd_txt), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        } else {
            let r_rot = (pct * 360.0).min(180.0);
            let l_rot = 180.0 + (pct * 360.0 - 180.0).clamp(0.0, 180.0);
            let r_vis = if pct > 0.001 { "true" } else { "false" };
            let l_vis = if pct > 0.5 { "true" } else { "false" };
            let grad_ind = format!("{}      ", indent);
            let [tr, tg, tb] = hex_to_rgb_f32(bg);
            let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
            out.push_str(&format!(
                "{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">BgFill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z1}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item><Item class=\"UIGradient\"><Properties><float name=\"Rotation\">90</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item></Item>\n",
                ind = indent, z1 = node.layer_idx + 1, cs = r_scale, tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
            ));
            let cd_icon_img = if !staged_inline_icon.is_empty() {
                staged_inline_icon
            } else if !is_raster_shape {
                resolve_layer_image(l, asset_map)
            } else {
                ""
            };
            if cd_icon_img.is_empty() && !l.icon.is_empty() {
                emit_vector_icon_xml(out, &l.icon, fg, node.layer_idx + 2, indent);
            } else if !cd_icon_img.is_empty() {
                out.push_str(&format!(
                    "{ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">Icon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.74</XS><XO>0</XO><YS>0.74</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">3</token></Properties></Item>\n",
                    ind = indent, z2 = node.layer_idx + 2, img = xml_esc(cd_icon_img),
                ));
            }
            out.push_str(&format!(
                "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">RightClip</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.748</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.504</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Visible\">{rv}</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int></Properties>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.004</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>2.8</XS><XO>0</XO><YS>1.4</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.024</R><G>0.039</G><B>0.071</B></Color3><float name=\"BackgroundTransparency\">0.28</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int></Properties>\n",
                ind = indent, rv = r_vis, z3 = node.layer_idx + 3,
            ));
            emit_radial_mask_xml(out, r_rot, &grad_ind);
            out.push_str(&format!(
                "{ind}    </Item>\n\
                 {ind}  </Item>\n\
                 {ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">LeftClip</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.252</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.504</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"ClipsDescendants\">true</bool><bool name=\"Visible\">{lv}</bool><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int></Properties>\n\
                 {ind}    <Item class=\"Frame\"><Properties><string name=\"Name\">Fill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.996</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>2.8</XS><XO>0</XO><YS>1.4</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.024</R><G>0.039</G><B>0.071</B></Color3><float name=\"BackgroundTransparency\">0.28</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int></Properties>\n",
                ind = indent, lv = l_vis, z3 = node.layer_idx + 3,
            ));
            emit_radial_mask_xml(out, l_rot, &grad_ind);
            out.push_str(&format!(
                "{ind}    </Item>\n\
                 {ind}  </Item>\n\
                 {ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">CooldownLabel</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.78</XS><XO>0</XO><YS>0.38</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">2</token></Properties><Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.031</R><G>0.039</G><B>0.055</B></Color3><float name=\"Thickness\">0.0380</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item></Item>\n",
                ind = indent, z4 = node.layer_idx + 4, txt = xml_esc(&cd_txt), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        }
    } else if l.kind == "slot" {
        let slot_icon_img = if !staged_inline_icon.is_empty() {
            staged_inline_icon
        } else if !is_raster_shape {
            resolve_layer_image(l, asset_map)
        } else {
            ""
        };
        let slot_title = l.text.as_str();
        let eff_qty = if !l.sub_text.is_empty() {
            l.sub_text.as_str()
        } else if !l.extra.is_empty() && !l.extra.starts_with("CD:") && !l.extra.starts_with("cd:") {
            l.extra.as_str()
        } else {
            ""
        };
        let is_wide_slot = !slot_title.is_empty() && l.w > l.h * 2;
        let (ic_x, ic_y, ic_s) = if is_wide_slot {
            (0.84, 0.50, 0.70)
        } else if !slot_title.is_empty() && !eff_qty.is_empty() {
            (0.50, 0.55, 0.66)
        } else if !slot_title.is_empty() {
            (0.50, 0.58, 0.68)
        } else if !eff_qty.is_empty() {
            (0.50, 0.45, 0.68)
        } else {
            (0.50, 0.50, 0.74)
        };
        if slot_icon_img.is_empty() && !l.icon.is_empty() {
            let ic_ind = format!("{}  ", indent);
            out.push_str(&format!(
                "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Icon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{ix:.2}</XS><XO>0</XO><YS>{iy:.2}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{is:.2}</XS><XO>0</XO><YS>{is:.2}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n",
                ind = indent, ix = ic_x, iy = ic_y, is = ic_s, z2 = node.layer_idx + 2,
            ));
            emit_vector_icon_xml(out, &l.icon, fg, node.layer_idx + 3, &ic_ind);
            out.push_str(&format!("{ind}  </Item>\n", ind = indent));
        } else if !slot_icon_img.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">Icon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{ix:.2}</XS><XO>0</XO><YS>{iy:.2}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{is:.2}</XS><XO>0</XO><YS>{is:.2}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">3</token></Properties><Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item></Item>\n",
                ind = indent, ix = ic_x, iy = ic_y, is = ic_s, z2 = node.layer_idx + 2, img = xml_esc(slot_icon_img),
            ));
        }
        if !slot_title.is_empty() {
            let (tx, ty, tw, th, tal) = if is_wide_slot {
                (0.38, 0.50, 0.68, 0.64, 0)
            } else {
                (0.50, 0.18, 0.82, 0.30, 0)
            };
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>{tx:.2}</XS><XO>0</XO><YS>{ty:.2}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>{tw:.2}</XS><XO>0</XO><YS>{th:.2}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">{tal}</token></Properties><Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.031</R><G>0.039</G><B>0.063</B></Color3><float name=\"Thickness\">0.0380</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item></Item>\n",
                ind = indent, tx = tx, ty = ty, tw = tw, th = th, tal = tal, z4 = node.layer_idx + 4, txt = xml_esc(slot_title), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        }
        if !eff_qty.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Qty</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.64</XS><XO>0</XO><YS>0.81</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.54</XS><XO>0</XO><YS>0.30</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z4}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">1</token></Properties><Item class=\"UIStroke\"><Properties><string name=\"Name\">TextStroke</string><Color3 name=\"Color\"><R>0.031</R><G>0.039</G><B>0.063</B></Color3><float name=\"Thickness\">0.0380</float><token name=\"ApplyStrokeMode\">0</token><token name=\"StrokeSizingMode\">1</token><token name=\"LineJoinMode\">0</token></Properties></Item></Item>\n",
                ind = indent, z4 = node.layer_idx + 4, txt = xml_esc(eff_qty), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        }
    } else if l.kind == "viewport" {
        out.push_str(&format!(
            "{ind}  <Item class=\"Camera\"><Properties><string name=\"Name\">Camera</string><float name=\"FieldOfView\">38</float></Properties></Item>\n",
            ind = indent,
        ));
    } else if l.kind == "viewport_card" {
        let [tr, tg, tb] = hex_to_rgb_f32(bg);
        let [br, bgc, bb] = hex_to_rgb_f32(bg_bot);
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">BgFill</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z1}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item><Item class=\"UIGradient\"><Properties><float name=\"Rotation\">90</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item></Item>\n\
             {ind}  <Item class=\"ViewportFrame\"><Properties><string name=\"Name\">Viewport</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.39</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.88</XS><XO>0</XO><YS>0.66</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.031</R><G>0.051</G><B>0.094</B></Color3><float name=\"BackgroundTransparency\">0.22</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int></Properties><Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>{cs:.4}</S><O>0</O></UDim></Properties></Item><Item class=\"Camera\"><Properties><string name=\"Name\">Camera</string><float name=\"FieldOfView\">38</float></Properties></Item></Item>\n\
             {ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Title</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.80</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.90</XS><XO>0</XO><YS>0.16</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><token name=\"TextXAlignment\">2</token></Properties></Item>\n\
             {ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Rarity</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.92</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.86</XS><XO>0</XO><YS>0.12</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int><string name=\"Text\">{sub}</string><Color3 name=\"TextColor3\">{acc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><token name=\"TextXAlignment\">2</token></Properties></Item>\n",
            ind = indent, z1 = node.layer_idx + 1, z2 = node.layer_idx + 2, z3 = node.layer_idx + 3,
            cs = r_scale, tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
            txt = xml_esc(&l.text), sub = xml_esc(&l.sub_text), fgc = rbx_xml_c3(fg, "#ffffff"),
            acc = rbx_xml_c3(if l.accent.is_empty() { "#38bdf8" } else { &l.accent }, "#38bdf8"), ff = font_face_xml,
        ));
    } else if l.kind == "skill_node" {
        out.push_str(&format!("{ind}  <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">1</float></Properties></Item>\n", ind = indent));
        let sk_icon_img = if !staged_inline_icon.is_empty() {
            staged_inline_icon
        } else if !is_raster_shape {
            resolve_layer_image(l, asset_map)
        } else {
            ""
        };
        if sk_icon_img.is_empty() && !l.icon.is_empty() {
            emit_vector_icon_xml(out, &l.icon, fg, node.layer_idx + 2, indent);
        } else if !sk_icon_img.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"ImageLabel\"><Properties><string name=\"Name\">Icon</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.64</XS><XO>0</XO><YS>0.64</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">3</token></Properties></Item>\n",
                ind = indent, z2 = node.layer_idx + 2, img = xml_esc(sk_icon_img),
            ));
        }
        if !l.text.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.80</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.88</XS><XO>0</XO><YS>0.28</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z3}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><token name=\"TextXAlignment\">2</token></Properties></Item>\n",
                ind = indent, z3 = node.layer_idx + 3, txt = xml_esc(&l.text), fgc = rbx_xml_c3(fg, "#ffffff"), ff = font_face_xml,
            ));
        }
    } else if matches!(l.kind.as_str(), "tooltip" | "dialogue") {
        if !l.sub_text.is_empty() {
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Title</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.24</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.90</XS><XO>0</XO><YS>0.28</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><string name=\"Text\">{sub}</string><Color3 name=\"TextColor3\">{acc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><token name=\"TextXAlignment\">0</token></Properties></Item>\n",
                ind = indent, z2 = node.layer_idx + 2, sub = xml_esc(&l.sub_text), acc = rbx_xml_c3(if l.accent.is_empty() { "#38bdf8" } else { &l.accent }, "#38bdf8"), ff = font_face_xml,
            ));
        }
        if !l.text.is_empty() {
            let (py, sy) = if !l.sub_text.is_empty() { ("0.66", "0.50") } else { ("0.5", "0.78") };
            out.push_str(&format!(
                "{ind}  <Item class=\"TextLabel\"><Properties><string name=\"Name\">Label</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>{py}</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>0.90</XS><XO>0</XO><YS>{sy}</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z2}</int><string name=\"Text\">{txt}</string><Color3 name=\"TextColor3\">{fgc}</Color3>{ff}<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">true</bool><token name=\"TextXAlignment\">0</token></Properties></Item>\n",
                ind = indent, py = py, sy = sy, z2 = node.layer_idx + 2, txt = xml_esc(&l.text), fgc = rbx_xml_c3(fg, "#f8fafc"), ff = font_face_xml,
            ));
        }
    }

    // Native UIPadding + UIListLayout/UIGridLayout on hstack/vstack/grid (with `parent_size - 2*pad` inner rect parity)
    let mut child_parent_rect = (l.x as f32, l.y as f32, l.w as f32, l.h as f32);
    let mut child_pad = false;
    let wrap_content = (split_btn_grad || (is_raster_shape && !leaf_shape)) && this_has_layout && !node.is_scroll;
    let layout_ind = if wrap_content {
        out.push_str(&format!(
            "{ind}  <Item class=\"Frame\"><Properties><string name=\"Name\">Content</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{zc}</int></Properties>\n",
            ind = indent, zc = node.layer_idx + 5,
        ));
        format!("{}    ", indent)
    } else {
        format!("{}  ", indent)
    };
    if !lk.is_empty() && !this_is_zstack && !node.children.is_empty() {
        let lw_f = l.w.max(1) as f32;
        let lh_f = l.h.max(1) as f32;
        let eff_pad_x = (l.layout_pad as i32).min((l.w - 12).max(0) / 2);
        let eff_pad_y = (l.layout_pad as i32).min((l.h - 12).max(0) / 2);
        let (px_s, py_s) = if l.layout_pad > 0 {
            let pxs = (eff_pad_x as f32 / lw_f).clamp(0.0, 0.44);
            let pys = (eff_pad_y as f32 / lh_f).clamp(0.0, 0.44);
            out.push_str(&format!(
                "{li}<Item class=\"UIPadding\"><Properties><UDim name=\"PaddingLeft\"><S>{px:.4}</S><O>0</O></UDim><UDim name=\"PaddingRight\"><S>{px:.4}</S><O>0</O></UDim><UDim name=\"PaddingTop\"><S>{py:.4}</S><O>0</O></UDim><UDim name=\"PaddingBottom\"><S>{py:.4}</S><O>0</O></UDim></Properties></Item>\n",
                li = layout_ind, px = pxs, py = pys,
            ));
            child_pad = true;
            (pxs, pys)
        } else {
            (0.0, 0.0)
        };
        let inner_w = (lw_f * (1.0 - 2.0 * px_s)).max(1.0);
        let inner_h = (lh_f * (1.0 - 2.0 * py_s)).max(1.0);
        if child_pad {
            child_parent_rect = (l.x as f32 + lw_f * px_s, l.y as f32 + lh_f * py_s, inner_w, inner_h);
        }
        match lk.as_str() {
            "hstack" | "flex_row" | "row" | "vstack" | "flex_col" | "col" | "column" => {
                let horiz = matches!(lk.as_str(), "hstack" | "flex_row" | "row");
                let dir_tok = if horiz { 0 } else { 1 };
                let gap_s = (l.layout_gap as f32 / if horiz { inner_w } else { inner_h }).clamp(0.0, 0.15);
                let j = l.justify.to_lowercase();
                let ai = l.align_items.to_lowercase();
                let (ha_tok, va_tok, flex_xml) = if horiz {
                    let ha = if node.is_scroll { 1 } else { match j.as_str() { "center" => 0, "end" | "right" => 2, _ => 1 } };
                    let va = match ai.as_str() { "start" | "top" => 1, "end" | "bottom" => 2, _ => 0 };
                    let mut fx = String::new();
                    if !node.is_scroll {
                        match j.as_str() {
                            "between" | "space_between" => fx.push_str("<token name=\"HorizontalFlex\">2</token>"),
                            "stretch" | "fill" => fx.push_str("<token name=\"HorizontalFlex\">3</token>"),
                            _ => {}
                        }
                    }
                    if ai == "stretch" || ai == "fill" {
                        fx.push_str("<token name=\"VerticalFlex\">3</token>");
                    }
                    (ha, va, fx)
                } else {
                    let va = if node.is_scroll { 1 } else { match j.as_str() { "center" => 0, "end" | "bottom" => 2, _ => 1 } };
                    let ha = match ai.as_str() { "center" => 0, "end" | "right" => 2, _ => 1 };
                    let mut fx = String::new();
                    if !node.is_scroll {
                        match j.as_str() {
                            "between" | "space_between" => fx.push_str("<token name=\"VerticalFlex\">2</token>"),
                            "stretch" | "fill" => fx.push_str("<token name=\"VerticalFlex\">3</token>"),
                            _ => {}
                        }
                    }
                    if ai == "stretch" || ai == "fill" {
                        fx.push_str("<token name=\"HorizontalFlex\">3</token>");
                    }
                    (ha, va, fx)
                };
                out.push_str(&format!(
                    "{li}<Item class=\"UIListLayout\"><Properties><token name=\"FillDirection\">{dir}</token><token name=\"SortOrder\">2</token><UDim name=\"Padding\"><S>{gp:.4}</S><O>0</O></UDim><token name=\"HorizontalAlignment\">{ha}</token><token name=\"VerticalAlignment\">{va}</token>{fx}</Properties></Item>\n",
                    li = layout_ind, dir = dir_tok, gp = gap_s, ha = ha_tok, va = va_tok, fx = flex_xml,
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
                    "{li}<Item class=\"UIGridLayout\"><Properties><token name=\"SortOrder\">2</token><UDim2 name=\"CellSize\"><XS>{cw:.4}</XS><XO>0</XO><YS>{ch:.4}</YS><YO>0</YO></UDim2><UDim2 name=\"CellPadding\"><XS>{gx:.4}</XS><XO>0</XO><YS>{gy:.4}</YS><YO>0</YO></UDim2></Properties></Item>\n",
                    li = layout_ind, cw = cell_w, ch = cell_h, gx = gx, gy = gy,
                ));
            }
            _ => {}
        }
    }

    let child_is_hud_root = is_hud_root && ws >= 0.90 && hs >= 0.90 && !this_has_layout;
    for (c_ord, &ci) in node.children.iter().enumerate() {
        let ord = if this_has_layout { Some(c_ord + 1) } else { None };
        emit_rbxmx_node(
            out, spec, nodes, ci, child_parent_rect, rpath_rects, asset_map, &layout_ind,
            &lk, child_pad, ord, rasterize_shapes, child_is_hud_root, None,
        );
    }
    if wrap_content {
        out.push_str(&format!("{ind}  </Item>\n", ind = indent));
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
    let (root_name, unwrap_full_root) = resolve_view_root_name(
        spec,
        &nodes,
        &roots,
        sw,
        sh,
        opts.patch_target.as_deref().filter(|s| !s.is_empty()),
        opts.view_module || opts.shared_gui.is_some(),
    );
    let full_bleed_root_idx = if is_modal {
        roots.iter().copied().find(|&ri| {
            let rl = &spec.layers[nodes[ri].layer_idx];
            rl.w as f32 >= sw * 0.98 && rl.h as f32 >= sh * 0.98 && !rl.has_transparent_bg() && rl.opacity > 0.90
        })
    } else {
        None
    };
    let full_bleed_layer = full_bleed_root_idx.map(|ri| &spec.layers[nodes[ri].layer_idx]);
    let is_full_bleed_screen = full_bleed_layer.is_some() || full_modal;
    let is_edge_docked = |li: usize| -> bool {
        let a = spec.layers[li].anchor.trim().to_ascii_lowercase();
        matches!(
            a.as_str(),
            "tl" | "top_left" | "ml" | "mid_left" | "left" | "bl" | "bot_left" | "bottom_left"
                | "tr" | "top_right" | "mr" | "mid_right" | "right" | "br" | "bot_right" | "bottom_right"
        )
    };
    let direct_hud_to_gui = !is_modal && !unwrap_full_root && !start_hidden;
    let mut children = String::new();
    let mut edge_docked_xml = String::new();
    let child_indent = if direct_hud_to_gui { "    " } else { "      " };
    if unwrap_full_root {
        let wrap_ni = roots[0];
        for &ci in &nodes[wrap_ni].children {
            emit_rbxmx_node(&mut children, spec, &nodes, ci, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, child_indent, "", false, None, opts.rasterize_shapes, !is_modal, None);
        }
    } else if let Some(fb_ri) = full_bleed_root_idx {
        // Full-bleed modal: `FullBleedBackdrop` already fills the ScreenGui edge-to-edge.
        // Promote edge/corner-anchored layers (`anchor=tl|ml|bl|tr|mr|br`) directly onto `ScreenGui`
        // with DominantAxis=Height UIAspectRatioConstraint so ultrawide/mobile viewports NEVER show a 16:9 cutoff seam!
        let emit_edge_node = |dest: &mut String, ni: usize| {
            let cl = &spec.layers[nodes[ni].layer_idx];
            let mut node_xml = String::new();
            emit_rbxmx_node(&mut node_xml, spec, &nodes, ni, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, "    ", "", false, None, opts.rasterize_shapes, true, None);
            if node_xml.contains("UIAspectRatioConstraint") {
                node_xml = node_xml.replace("<token name=\"DominantAxis\">0</token>", "<token name=\"DominantAxis\">1</token>");
            } else if cl.w > 0 && cl.h > 0 {
                let (px, py) = if super::shapes::layer_needs_shape_raster(cl, opts.rasterize_shapes) {
                    super::shapes::shape_raster_padding(cl)
                } else {
                    (0, 0)
                };
                let ar = (cl.w + px * 2) as f32 / (cl.h + py * 2).max(1) as f32;
                if let Some(pos) = node_xml.find("</Properties>\n") {
                    let insert_at = pos + "</Properties>\n".len();
                    node_xml.insert_str(
                        insert_at,
                        &format!(
                            "      <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{:.4}</float><token name=\"DominantAxis\">1</token></Properties></Item>\n",
                            ar
                        ),
                    );
                }
            }
            dest.push_str(&node_xml);
        };
        for &ri in &roots {
            if ri == fb_ri {
                for &ci in &nodes[ri].children {
                    if is_edge_docked(nodes[ci].layer_idx) {
                        emit_edge_node(&mut edge_docked_xml, ci);
                    } else {
                        emit_rbxmx_node(&mut children, spec, &nodes, ci, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, child_indent, "", false, None, opts.rasterize_shapes, false, None);
                    }
                }
            } else if is_edge_docked(nodes[ri].layer_idx) {
                emit_edge_node(&mut edge_docked_xml, ri);
            } else {
                emit_rbxmx_node(&mut children, spec, &nodes, ri, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, child_indent, "", false, None, opts.rasterize_shapes, false, None);
            }
        }
    } else {
        for &ri in &roots {
            emit_rbxmx_node(&mut children, spec, &nodes, ri, (0.0, 0.0, sw, sh), &rpath_rects, asset_map, child_indent, "", false, None, opts.rasterize_shapes, !is_modal, None);
        }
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
    let (root_cls, root_sz, root_trans, companion_bd_gui_xml, full_bleed_fill_xml, modal_constraints) = if is_modal {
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
        let bd_gui_xml = if is_full_bleed_screen {
            String::new()
        } else {
            format!(
                "  <Item class=\"ScreenGui\"><Properties><string name=\"Name\">{title}_Backdrop</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">true</bool><token name=\"ScreenInsets\">0</token><int name=\"DisplayOrder\">{bd_ord}</int><token name=\"ZIndexBehavior\">1</token></Properties>\n\
                 \x20   <Item class=\"Frame\"><Properties><string name=\"Name\">ModalBackdrop</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.03</R><G>0.02</G><B>0.02</B></Color3><float name=\"BackgroundTransparency\">0.45</float><bool name=\"Active\">true</bool>{vis}<int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">0</int></Properties></Item>\n\
                 \x20 </Item>\n",
                title = xml_esc(&spec.title),
                bd_ord = main_order - 1,
                vis = root_vis_xml,
            )
        };
        let fill_xml = if let Some(fl) = full_bleed_layer {
            let live_img = resolve_layer_image(fl, asset_map);
            let bg1 = if fl.bg_top.is_empty() { spec.theme.outer_bg.as_str() } else { fl.bg_top.as_str() };
            let bg2 = if fl.bg_bot.is_empty() { bg1 } else { fl.bg_bot.as_str() };
            let fl_name = xml_esc(&safe_ident(&fl.id, full_bleed_root_idx.map(|ri| nodes[ri].layer_idx).unwrap_or(0)));
            let inner_bg = if !live_img.is_empty() {
                format!(
                    "      <Item class=\"ImageLabel\"><Properties><string name=\"Name\">{nm}</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{bg}</Color3><float name=\"BackgroundTransparency\">0</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">1</int><Content name=\"Image\"><url>{img}</url></Content><token name=\"ScaleType\">4</token></Properties></Item>\n",
                    nm = fl_name,
                    bg = rbx_xml_c3(bg1, "#5b21b6"),
                    img = xml_esc(live_img),
                )
            } else {
                let [tr, tg, tb] = hex_to_rgb_f32(bg1);
                let [br, bgc, bb] = hex_to_rgb_f32(bg2);
                format!(
                    "      <Item class=\"Frame\"><Properties><string name=\"Name\">{nm}</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3><float name=\"BackgroundTransparency\">0</float><bool name=\"Active\">false</bool><int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">1</int></Properties><Item class=\"UIGradient\"><Properties><float name=\"Rotation\">{rot}</float><ColorSequence name=\"Color\">0 {tr:.3} {tg:.3} {tb:.3} 0 1 {br:.3} {bgc:.3} {bb:.3} 0 </ColorSequence></Properties></Item></Item>\n",
                    nm = fl_name,
                    rot = layer_grad_rot_deg(fl.grad_angle),
                    tr = tr, tg = tg, tb = tb, br = br, bgc = bgc, bb = bb,
                )
            };
            format!(
                "    <Item class=\"Frame\"><Properties><string name=\"Name\">ModalBackdrop</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\">{bg}</Color3><float name=\"BackgroundTransparency\">0</float><bool name=\"Active\">true</bool>{vis}<int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">0</int></Properties>\n{inner}    </Item>\n",
                bg = rbx_xml_c3(bg1, "#5b21b6"),
                vis = root_vis_xml,
                inner = inner_bg,
            )
        } else {
            String::new()
        };
        (
            "Frame",
            sz_xml,
            1.0,
            bd_gui_xml,
            fill_xml,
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

    if direct_hud_to_gui {
        return format!(
            "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties>\
             <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">false</bool><token name=\"ScreenInsets\">2</token>{main_ord}<token name=\"ZIndexBehavior\">1</token></Properties>\n\
             {children}{anim_xml}  </Item>\n</roblox>\n",
            title = xml_esc(&spec.title),
            main_ord = main_order_xml,
            children = children,
            anim_xml = anim_xml,
        );
    }

    let (ignore_inset, screen_insets) = if is_full_bleed_screen {
        ("true", 0)
    } else {
        ("false", 2)
    };

    format!(
        "<roblox version=\"4\">\n{companion_bd}  <Item class=\"ScreenGui\"><Properties>\
         <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">{ignore_inset}</bool><token name=\"ScreenInsets\">{screen_insets}</token>{main_ord}<token name=\"ZIndexBehavior\">1</token></Properties>\n\
         {full_bleed_fill}{edge_docked}\x20   <Item class=\"{root_cls}\"><Properties>\
         <string name=\"Name\">{rname}</string>\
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
        ignore_inset = ignore_inset,
        screen_insets = screen_insets,
        main_ord = main_order_xml,
        full_bleed_fill = full_bleed_fill_xml,
        edge_docked = edge_docked_xml,
        root_cls = root_cls,
        rname = xml_esc(&root_name),
        root_sz = root_sz,
        bg = rbx_xml_c3(&spec.theme.outer_bg, "#4a2515"),
        rt = root_trans,
        root_vis = root_vis_xml,
        constraints = modal_constraints,
        children = children,
        anim_xml = anim_xml,
    )
}
