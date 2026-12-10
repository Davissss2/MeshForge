// Game-Engine Native UI Exporters: Godot 4 (.tscn Control tree) & Roblox Studio (.rbxmx ScreenGui)

use crate::textures::hex_to_rgb_f32;
use super::types::UiGridSpec;

fn gd_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn gd_color(hex: &str, a: f32) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { "#167ad0" } else { hex });
    format!("Color({:.3}, {:.3}, {:.3}, {:.2})", r, g, b, a)
}

pub(super) fn grid_start_y(spec: &UiGridSpec) -> u32 {
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let mut y = pad;
    if spec.header.is_some() { y += 64 + gap; }
    if spec.tab_bar.is_some() { y += 44 + gap; }
    y
}

pub(super) fn build_godot_ui_tscn(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32, card_files: &[String], layer_files: &[(usize, String)]) -> String {
    let mut ext_res = String::new();
    let mut nodes = String::new();
    let mut rid = 1usize;

    let mut add_tex = |path: &str| -> usize {
        let id = rid;
        rid += 1;
        ext_res.push_str(&format!("[ext_resource type=\"Texture2D\" path=\"res://{}\" id=\"{}\"]\n", gd_esc(path), id));
        id
    };

    let sheet_id = add_tex("ui_sheet.png");
    let card_ids: Vec<usize> = card_files.iter().map(|f| add_tex(f)).collect();
    let layer_tex: std::collections::HashMap<usize, usize> = layer_files.iter().map(|(i, f)| (*i, add_tex(f))).collect();

    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let gy0 = grid_start_y(spec);

    nodes.push_str(&format!(
        "[node name=\"MeshForgeUI\" type=\"Control\"]\noffset_right = {:.1}\noffset_bottom = {:.1}\n\n",
        sheet_w as f32, sheet_h as f32
    ));
    nodes.push_str(&format!(
        "[node name=\"Backdrop\" type=\"ColorRect\" parent=\".\"]\nlayout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ncolor = {}\n\n",
        gd_color(&spec.theme.outer_bg, 1.0)
    ));
    nodes.push_str(&format!(
        "[node name=\"SheetReference\" type=\"TextureRect\" parent=\".\"]\nvisible = false\noffset_right = {:.1}\noffset_bottom = {:.1}\ntexture = ExtResource(\"{}\")\n\n",
        sheet_w as f32, sheet_h as f32, sheet_id
    ));

    if let Some(ref hdr) = spec.header {
        nodes.push_str(&format!(
            "[node name=\"Header\" type=\"ColorRect\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {r}.0\noffset_bottom = {b}.0\ncolor = {col}\n\n",
            x = pad, y = pad, r = sheet_w.saturating_sub(pad), b = pad + 64, col = gd_color(&hdr.bg_top, 1.0)
        ));
        nodes.push_str(&format!(
            "[node name=\"Title\" type=\"Label\" parent=\"Header\"]\noffset_left = 18.0\noffset_top = 18.0\noffset_right = 420.0\noffset_bottom = 48.0\ntext = \"{}\"\n\n",
            gd_esc(&hdr.title)
        ));
    }

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = (idx as u32 % cols, idx as u32 / cols);
        let x = pad + c * (cw + gap);
        let y = gy0 + r * (ch + gap);
        let cname = format!("Card_{:02}", idx + 1);
        nodes.push_str(&format!(
            "[node name=\"{cname}\" type=\"Panel\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {xr}.0\noffset_bottom = {yb}.0\n\n",
            cname = cname, x = x, y = y, xr = x + cw, yb = y + ch
        ));
        if let Some(&tid) = card_ids.get(idx) {
            nodes.push_str(&format!(
                "[node name=\"Icon\" type=\"TextureRect\" parent=\"{cname}\"]\noffset_left = 12.0\noffset_top = 24.0\noffset_right = {iw}.0\noffset_bottom = {ih}.0\ntexture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n",
                cname = cname, iw = cw.saturating_sub(12), ih = ch.saturating_sub(12), tid = tid
            ));
        }
        nodes.push_str(&format!(
            "[node name=\"Badge\" type=\"Label\" parent=\"{cname}\"]\noffset_left = 8.0\noffset_top = 6.0\noffset_right = 140.0\noffset_bottom = 32.0\ntext = \"{}\"\n\n",
            gd_esc(&card.badge)
        ));
    }

    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let lname: String = l.id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
        let lname = if lname.is_empty() { format!("Layer_{}", idx + 1) } else { lname };
        let (x, y, xr, yb) = (l.x, l.y, l.x + l.w, l.y + l.h);
        match l.kind.as_str() {
            "button" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"Button\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {xr}.0\noffset_bottom = {yb}.0\ntext = \"{}\"\n\n",
                gd_esc(&l.text)
            )),
            "bar" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"ProgressBar\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {xr}.0\noffset_bottom = {yb}.0\nmax_value = 100.0\nvalue = {:.1}\n\n",
                l.value.clamp(0.0, 1.0) * 100.0
            )),
            "text" | "badge" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"Label\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {xr}.0\noffset_bottom = {yb}.0\ntext = \"{}\"\n\n",
                gd_esc(&l.text)
            )),
            "icon3d" => {
                if let Some(&tid) = layer_tex.get(&idx) {
                    nodes.push_str(&format!(
                        "[node name=\"{lname}\" type=\"TextureRect\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {xr}.0\noffset_bottom = {yb}.0\ntexture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n"
                    ));
                }
            }
            _ => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"ColorRect\" parent=\".\"]\noffset_left = {x}.0\noffset_top = {y}.0\noffset_right = {xr}.0\noffset_bottom = {yb}.0\ncolor = {}\n\n",
                gd_color(&l.bg_top, 1.0)
            )),
        }
    }

    format!("[gd_scene load_steps={} format=3]\n\n{}\n{}", rid, ext_res, nodes)
}

fn rbx_color(hex: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { "#167ad0" } else { hex });
    format!("<R>{:.3}</R><G>{:.3}</G><B>{:.3}</B>", r, g, b)
}

fn rbx_udim2(x: i32, y: i32) -> String {
    format!("<XS>0</XS><XO>{}</XO><YS>0</YS><YO>{}</YO>", x, y)
}

pub(super) fn build_roblox_ui_rbxmx(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    let mut children = String::new();
    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512) as i32;
    let ch = spec.cell_h.clamp(96, 512) as i32;
    let gap = spec.gap.clamp(2, 32) as i32;
    let pad = spec.padding.clamp(6, 48) as i32;
    let gy0 = grid_start_y(spec) as i32;

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = ((idx as u32 % cols) as i32, (idx as u32 / cols) as i32);
        let x = pad + c * (cw + gap);
        let y = gy0 + r * (ch + gap);
        let brd = card.rarity.as_deref().unwrap_or(&spec.theme.card_border);
        children.push_str(&format!(
            "      <Item class=\"Frame\"><Properties>\
            <string name=\"Name\">Card_{idx:02}</string>\
            <UDim2 name=\"Position\">{pos}</UDim2>\
            <UDim2 name=\"Size\">{sz}</UDim2>\
            <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
            <Color3 name=\"BorderColor3\">{bc}</Color3>\
            <int name=\"BorderSizePixel\">2</int></Properties>\
            <Item class=\"TextLabel\"><Properties>\
            <string name=\"Name\">Badge</string>\
            <UDim2 name=\"Position\">{bpos}</UDim2>\
            <UDim2 name=\"Size\">{bsz}</UDim2>\
            <float name=\"BackgroundTransparency\">1</float>\
            <string name=\"Text\">{badge}</string>\
            <Color3 name=\"TextColor3\">{fg}</Color3>\
            <bool name=\"TextScaled\">true</bool></Properties></Item>\
            </Item>\n",
            idx = idx + 1, pos = rbx_udim2(x, y), sz = rbx_udim2(cw, ch),
            bg = rbx_color(&spec.theme.card_bg_top), bc = rbx_color(brd),
            bpos = rbx_udim2(8, 6), bsz = rbx_udim2(cw / 2, 28),
            badge = xml_esc(&card.badge), fg = rbx_color(&spec.theme.badge_fg)
        ));
    }

    for l in &spec.layers {
        if !l.visible { continue; }
        let cls = match l.kind.as_str() {
            "button" => "TextButton",
            "text" | "badge" => "TextLabel",
            "icon3d" => "ImageLabel",
            _ => "Frame",
        };
        let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
        let fg = if l.fg.is_empty() { "#ffffff" } else { &l.fg };
        let text_prop = if matches!(cls, "TextButton" | "TextLabel") {
            format!("<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3><bool name=\"TextScaled\">true</bool>", xml_esc(&l.text), rbx_color(fg))
        } else {
            String::new()
        };
        children.push_str(&format!(
            "      <Item class=\"{cls}\"><Properties>\
            <string name=\"Name\">{name}</string>\
            <UDim2 name=\"Position\">{pos}</UDim2>\
            <UDim2 name=\"Size\">{sz}</UDim2>\
            <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
            {text_prop}</Properties></Item>\n",
            cls = cls, name = xml_esc(&l.id), pos = rbx_udim2(l.x, l.y),
            sz = rbx_udim2(l.w, l.h), bg = rbx_color(bg), text_prop = text_prop
        ));
    }

    format!(
        "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties>\
        <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool></Properties>\n\
        <Item class=\"Frame\"><Properties>\
        <string name=\"Name\">RootCanvas</string>\
        <UDim2 name=\"Size\">{sz}</UDim2>\
        <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
        <Color3 name=\"BorderColor3\">{bc}</Color3>\
        <int name=\"BorderSizePixel\">3</int></Properties>\n{children}    </Item>\n  </Item>\n</roblox>\n",
        title = xml_esc(&spec.title),
        sz = rbx_udim2(sheet_w as i32, sheet_h as i32),
        bg = rbx_color(&spec.theme.outer_bg),
        bc = rbx_color(&spec.theme.outer_border_hi),
        children = children
    )
}

// Unity UI Toolkit (UXML + USS) exporter with absolute canvas layout & 9-slice ready classes
pub(super) fn build_unity_ui_uxml_uss(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> (String, String) {
    let mut elems = String::new();
    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let gy0 = grid_start_y(spec);

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = (idx as u32 % cols, idx as u32 / cols);
        let x = pad + c * (cw + gap);
        let y = gy0 + r * (ch + gap);
        elems.push_str(&format!(
            "    <ui:VisualElement name=\"Card_{idx:02}\" class=\"mf-card\" style=\"left:{x}px; top:{y}px; width:{cw}px; height:{ch}px;\">\n      <ui:Label text=\"{badge}\" class=\"mf-badge\" />\n    </ui:VisualElement>\n",
            idx = idx + 1, x = x, y = y, cw = cw, ch = ch, badge = xml_esc(&card.badge)
        ));
    }
    for l in &spec.layers {
        if !l.visible { continue; }
        let tag = match l.kind.as_str() {
            "button" => "ui:Button",
            "text" | "badge" => "ui:Label",
            "bar" => "ui:ProgressBar",
            _ => "ui:VisualElement",
        };
        let extra = match l.kind.as_str() {
            "button" | "text" | "badge" => format!(" text=\"{}\"", xml_esc(&l.text)),
            "bar" => format!(" title=\"{}\" value=\"{:.1}\" high-value=\"100\"", xml_esc(&l.text), l.value * 100.0),
            _ => String::new(),
        };
        elems.push_str(&format!(
            "    <{tag} name=\"{name}\" class=\"mf-{kind}\"{extra} style=\"left:{x}px; top:{y}px; width:{w}px; height:{h}px; border-radius:{rad}px;\" />\n",
            tag = tag, name = xml_esc(&l.id), kind = xml_esc(&l.kind), extra = extra,
            x = l.x, y = l.y, w = l.w, h = l.h, rad = l.radius_px
        ));
    }

    let uxml = format!(
        "<ui:UXML xmlns:ui=\"UnityEngine.UIElements\">\n  <Style src=\"unity_ui.uss\" />\n  <ui:VisualElement name=\"MeshForgeCanvas\" class=\"mf-root\" style=\"width:{w}px; height:{h}px;\">\n{elems}  </ui:VisualElement>\n</ui:UXML>\n",
        w = sheet_w, h = sheet_h, elems = elems
    );
    let uss = format!(
        ".mf-root {{ position: relative; background-color: {obg}; border-color: {ohi}; border-width: 3px; }}\n\
        .mf-card {{ position: absolute; background-color: {ctop}; border-color: {cb}; border-width: 2px; }}\n\
        .mf-badge {{ position: absolute; left: 8px; top: 6px; color: {bfg}; -unity-font-style: bold; font-size: 18px; }}\n\
        .mf-panel, .mf-button, .mf-bar, .mf-badge, .mf-text, .mf-radial, .mf-icon3d {{ position: absolute; }}\n",
        obg = spec.theme.outer_bg, ohi = spec.theme.outer_border_hi,
        ctop = spec.theme.card_bg_top, cb = spec.theme.card_border, bfg = spec.theme.badge_fg
    );
    (uxml, uss)
}
