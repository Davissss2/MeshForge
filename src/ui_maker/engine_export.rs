// Multi-Engine Native UI Exporters:
// 1) Godot 4 (.tscn with StyleBoxFlat, responsive percentage anchors & full widgets)
// 2) Unity UI Toolkit (UXML + USS with icon bindings, responsive % layout & controls)
// 3) Unreal Engine 5 UMG (ue5_umg.json + import_umg_ue5.py WidgetBlueprint builder)

use serde_json::json;
use std::collections::HashMap;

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

fn gd_anchors(x: i32, y: i32, w: i32, h: i32, sw: u32, sh: u32) -> String {
    let fw = sw.max(1) as f32;
    let fh = sh.max(1) as f32;
    format!(
        "layout_mode = 1\nanchor_left = {:.4}\nanchor_top = {:.4}\nanchor_right = {:.4}\nanchor_bottom = {:.4}\n",
        (x as f32 / fw).clamp(0.0, 1.0),
        (y as f32 / fh).clamp(0.0, 1.0),
        ((x + w) as f32 / fw).clamp(0.0, 1.0),
        ((y + h) as f32 / fh).clamp(0.0, 1.0),
    )
}

pub(super) fn build_godot_ui_tscn(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    card_files: &[String],
    layer_files: &[(usize, String)],
) -> String {
    let mut ext_res = String::new();
    let mut sub_res = String::new();
    let mut nodes = String::new();
    let mut rid = 1usize;
    let mut sbid = 1usize;

    let mut add_tex = |path: &str| -> usize {
        let id = rid;
        rid += 1;
        ext_res.push_str(&format!("[ext_resource type=\"Texture2D\" path=\"res://{}\" id=\"{}\"]\n", gd_esc(path), id));
        id
    };

    let mut add_stylebox = |bg: &str, brd: &str, rad: u32, stroke: u32, alpha: f32, shadow: bool| -> String {
        let sid = format!("sb_{}", sbid);
        sbid += 1;
        let bw = stroke.max(2);
        let sh = if shadow { "shadow_size = 6\nshadow_offset = Vector2(0, 4)\n" } else { "" };
        sub_res.push_str(&format!(
            "[sub_resource type=\"StyleBoxFlat\" id=\"{sid}\"]\nbg_color = {bgc}\nborder_width_left = {bw}\nborder_width_top = {bw}\nborder_width_right = {bw}\nborder_width_bottom = {bw}\nborder_color = {brdc}\ncorner_radius_top_left = {rad}\ncorner_radius_top_right = {rad}\ncorner_radius_bottom_right = {rad}\ncorner_radius_bottom_left = {rad}\n{sh}\n",
            bgc = gd_color(bg, alpha), brdc = gd_color(brd, 1.0)
        ));
        sid
    };

    let sheet_id = add_tex("ui_sheet.png");
    let card_ids: Vec<usize> = card_files.iter().map(|f| add_tex(f)).collect();
    let layer_tex: HashMap<usize, usize> = layer_files.iter().map(|(i, f)| (*i, add_tex(f))).collect();
    let card_sb = add_stylebox(&spec.theme.card_bg_top, &spec.theme.card_border, 6, 2, 1.0, true);

    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let gy0 = grid_start_y(spec);

    nodes.push_str(&format!(
        "[node name=\"MeshForgeUI\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\noffset_right = {:.1}\noffset_bottom = {:.1}\n\n",
        sheet_w as f32, sheet_h as f32
    ));
    nodes.push_str(&format!(
        "[node name=\"Backdrop\" type=\"ColorRect\" parent=\".\"]\nlayout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ncolor = {}\n\n",
        gd_color(&spec.theme.outer_bg, 1.0)
    ));
    nodes.push_str(&format!(
        "[node name=\"SheetReference\" type=\"TextureRect\" parent=\".\"]\nvisible = false\nlayout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ntexture = ExtResource(\"{}\")\n\n",
        sheet_id
    ));

    let mut cur_y = pad;
    if let Some(ref hdr) = spec.header {
        let hsb = add_stylebox(
            if hdr.bg_top.is_empty() { &spec.theme.card_bg_top } else { &hdr.bg_top },
            &spec.theme.outer_border_hi, 6, 2, 1.0, false,
        );
        nodes.push_str(&format!(
            "[node name=\"Header\" type=\"Panel\" parent=\".\"]\n{}theme_override_styles/panel = SubResource(\"{hsb}\")\n\n",
            gd_anchors(pad as i32, cur_y as i32, sheet_w.saturating_sub(pad * 2) as i32, 64, sheet_w, sheet_h)
        ));
        nodes.push_str(&format!(
            "[node name=\"Title\" type=\"Label\" parent=\"Header\"]\noffset_left = 18.0\noffset_top = 18.0\noffset_right = 520.0\noffset_bottom = 48.0\ntext = \"{}\"\n\n",
            gd_esc(&hdr.title)
        ));
        cur_y += 64 + gap;
    }

    if let Some(ref tb) = spec.tab_bar {
        if !tb.tabs.is_empty() {
            nodes.push_str(&format!(
                "[node name=\"TabBar\" type=\"HBoxContainer\" parent=\".\"]\n{}\n",
                gd_anchors(pad as i32, cur_y as i32, sheet_w.saturating_sub(pad * 2) as i32, 44, sheet_w, sheet_h)
            ));
            for (i, label) in tb.tabs.iter().enumerate() {
                nodes.push_str(&format!(
                    "[node name=\"Tab_{i}\" type=\"Button\" parent=\"TabBar\"]\nsize_flags_horizontal = 3\ntext = \"{}\"\n\n",
                    gd_esc(label)
                ));
            }
        }
    }

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = (idx as u32 % cols, idx as u32 / cols);
        let x = (pad + c * (cw + gap)) as i32;
        let y = (gy0 + r * (ch + gap)) as i32;
        let cname = format!("Card_{:02}", idx + 1);
        nodes.push_str(&format!(
            "[node name=\"{cname}\" type=\"Panel\" parent=\".\"]\n{}theme_override_styles/panel = SubResource(\"{card_sb}\")\n\n",
            gd_anchors(x, y, cw as i32, ch as i32, sheet_w, sheet_h)
        ));
        if let Some(&tid) = card_ids.get(idx) {
            nodes.push_str(&format!(
                "[node name=\"Icon\" type=\"TextureRect\" parent=\"{cname}\"]\nlayout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\noffset_left = 10.0\noffset_top = 22.0\noffset_right = -10.0\noffset_bottom = -10.0\ntexture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n"
            ));
        }
        nodes.push_str(&format!(
            "[node name=\"Badge\" type=\"Label\" parent=\"{cname}\"]\noffset_left = 8.0\noffset_top = 6.0\noffset_right = 140.0\noffset_bottom = 32.0\ntext = \"{}\"\n\n",
            gd_esc(&card.badge)
        ));
    }

    if let Some(ref ft) = spec.footer {
        let fy = sheet_h.saturating_sub(pad + 96) as i32;
        nodes.push_str(&format!(
            "[node name=\"Footer\" type=\"Panel\" parent=\".\"]\n{}theme_override_styles/panel = SubResource(\"{card_sb}\")\n\n",
            gd_anchors(pad as i32, fy, sheet_w.saturating_sub(pad * 2) as i32, 96, sheet_w, sheet_h)
        ));
        if !ft.cta_label.is_empty() {
            nodes.push_str(&format!(
                "[node name=\"CTA\" type=\"Button\" parent=\"Footer\"]\nlayout_mode = 1\nanchor_left = 0.78\nanchor_top = 0.18\nanchor_right = 0.98\nanchor_bottom = 0.82\ntext = \"{}\"\n\n",
                gd_esc(&ft.cta_label)
            ));
        }
    }

    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let lname: String = l.id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
        let lname = if lname.is_empty() { format!("Layer_{}", idx + 1) } else { lname };
        let anc = gd_anchors(l.x, l.y, l.w, l.h, sheet_w, sheet_h);
        let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
        let brd = if l.border.is_empty() { &spec.theme.card_border } else { &l.border };

        match l.kind.as_str() {
            "button" => {
                let sb = add_stylebox(bg, brd, l.radius_px, l.stroke_px, l.opacity, l.shadow);
                nodes.push_str(&format!(
                    "[node name=\"{lname}\" type=\"Button\" parent=\".\"]\n{anc}theme_override_styles/normal = SubResource(\"{sb}\")\ntext = \"{}\"\n\n",
                    gd_esc(&l.text)
                ));
            }
            "bar" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"ProgressBar\" parent=\".\"]\n{anc}max_value = 100.0\nvalue = {:.1}\n\n",
                l.value.clamp(0.0, 1.0) * 100.0
            )),
            "input" => {
                let sb = add_stylebox(bg, brd, l.radius_px, l.stroke_px, l.opacity, false);
                nodes.push_str(&format!(
                    "[node name=\"{lname}\" type=\"LineEdit\" parent=\".\"]\n{anc}theme_override_styles/normal = SubResource(\"{sb}\")\ntext = \"{}\"\nplaceholder_text = \"{}\"\n\n",
                    gd_esc(&l.text), gd_esc(&l.extra)
                ));
            }
            "toggle" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"CheckButton\" parent=\".\"]\n{anc}button_pressed = {}\ntext = \"{}\"\n\n",
                if l.value >= 0.5 { "true" } else { "false" }, gd_esc(&l.text)
            )),
            "slider" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"HSlider\" parent=\".\"]\n{anc}max_value = 100.0\nvalue = {:.1}\n\n",
                l.value.clamp(0.0, 1.0) * 100.0
            )),
            "text" | "badge" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"Label\" parent=\".\"]\n{anc}text = \"{}\"\n\n",
                gd_esc(&l.text)
            )),
            "icon3d" | "image" => {
                if let Some(&tid) = layer_tex.get(&idx) {
                    nodes.push_str(&format!(
                        "[node name=\"{lname}\" type=\"TextureRect\" parent=\".\"]\n{anc}texture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n"
                    ));
                }
            }
            _ => {
                let sb = add_stylebox(bg, brd, l.radius_px, l.stroke_px, l.opacity, l.shadow);
                nodes.push_str(&format!(
                    "[node name=\"{lname}\" type=\"Panel\" parent=\".\"]\n{anc}theme_override_styles/panel = SubResource(\"{sb}\")\n\n"
                ));
                if let Some(&tid) = layer_tex.get(&idx) {
                    nodes.push_str(&format!(
                        "[node name=\"Icon\" type=\"TextureRect\" parent=\"{lname}\"]\nlayout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ntexture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n"
                    ));
                }
            }
        }
    }

    format!("[gd_scene load_steps={} format=3]\n\n{}\n{}\n{}", rid + sbid, ext_res, sub_res, nodes)
}

/// Unity UI Toolkit (UXML + USS) exporter with responsive percentage positioning, icon bindings & controls.
pub(super) fn build_unity_ui_uxml_uss(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    card_files: &[String],
    layer_files: &[(usize, String)],
) -> (String, String) {
    let mut elems = String::new();
    let layer_map: HashMap<usize, &String> = layer_files.iter().map(|(i, f)| (*i, f)).collect();
    let px_x = |v: i32| (v as f32 / sheet_w.max(1) as f32) * 100.0;
    let px_y = |v: i32| (v as f32 / sheet_h.max(1) as f32) * 100.0;

    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let gy0 = grid_start_y(spec);

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = (idx as u32 % cols, idx as u32 / cols);
        let x = (pad + c * (cw + gap)) as i32;
        let y = (gy0 + r * (ch + gap)) as i32;
        let img_el = card_files.get(idx).map(|f| {
            format!("      <ui:VisualElement class=\"mf-icon\" style=\"background-image: resource('{}');\" />\n", xml_esc(f.trim_end_matches(".png")))
        }).unwrap_or_default();
        elems.push_str(&format!(
            "    <ui:VisualElement name=\"Card_{idx:02}\" class=\"mf-card\" style=\"left:{lx:.2}%; top:{ty:.2}%; width:{ww:.2}%; height:{hh:.2}%; border-color:{brd};\">\n{img_el}      <ui:Label text=\"{badge}\" class=\"mf-badge\" />\n    </ui:VisualElement>\n",
            idx = idx + 1, lx = px_x(x), ty = px_y(y), ww = px_x(cw as i32), hh = px_y(ch as i32),
            brd = xml_esc(card.rarity.as_deref().unwrap_or(&spec.theme.card_border)),
            badge = xml_esc(&card.badge)
        ));
    }

    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let tag = match l.kind.as_str() {
            "button" => "ui:Button",
            "text" | "badge" => "ui:Label",
            "bar" => "ui:ProgressBar",
            "input" => "ui:TextField",
            "toggle" => "ui:Toggle",
            "slider" => "ui:Slider",
            _ => "ui:VisualElement",
        };
        let extra = match l.kind.as_str() {
            "button" | "text" | "badge" => format!(" text=\"{}\"", xml_esc(&l.text)),
            "bar" => format!(" title=\"{}\" value=\"{:.1}\" high-value=\"100\"", xml_esc(&l.text), l.value * 100.0),
            "input" => format!(" value=\"{}\"", xml_esc(&l.text)),
            "toggle" => format!(" label=\"{}\" value=\"{}\"", xml_esc(&l.text), if l.value >= 0.5 { "true" } else { "false" }),
            "slider" => format!(" label=\"{}\" value=\"{:.1}\" high-value=\"100\"", xml_esc(&l.text), l.value * 100.0),
            _ => String::new(),
        };
        let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
        let brd = if l.border.is_empty() { &spec.theme.card_border } else { &l.border };
        let bg_img = layer_map.get(&idx).map(|f| {
            format!(" background-image: resource('{}'); -unity-background-scale-mode: scale-to-fit;", xml_esc(f.trim_end_matches(".png")))
        }).unwrap_or_default();
        elems.push_str(&format!(
            "    <{tag} name=\"{name}\" class=\"mf-{kind}\"{extra} style=\"left:{lx:.2}%; top:{ty:.2}%; width:{ww:.2}%; height:{hh:.2}%; background-color:{bg}; border-color:{brd}; border-radius:{rad}px; opacity:{op:.2};{bg_img}\" />\n",
            tag = tag, name = xml_esc(&l.id), kind = xml_esc(&l.kind), extra = extra,
            lx = px_x(l.x), ty = px_y(l.y), ww = px_x(l.w), hh = px_y(l.h),
            bg = xml_esc(bg), brd = xml_esc(brd), rad = l.radius_px, op = l.opacity.clamp(0.05, 1.0)
        ));
    }

    let uxml = format!(
        "<ui:UXML xmlns:ui=\"UnityEngine.UIElements\">\n  <Style src=\"unity_ui.uss\" />\n  <ui:VisualElement name=\"MeshForgeCanvas\" class=\"mf-root\" style=\"width:100%; height:100%;\">\n{elems}  </ui:VisualElement>\n</ui:UXML>\n"
    );
    let uss = format!(
        ".mf-root {{ position: relative; background-color: {obg}; border-color: {ohi}; border-width: 3px; }}\n\
        .mf-card {{ position: absolute; background-color: {ctop}; border-color: {cb}; border-width: 2px; border-radius: 6px; }}\n\
        .mf-icon {{ position: absolute; left: 8%; top: 14%; width: 84%; height: 78%; -unity-background-scale-mode: scale-to-fit; }}\n\
        .mf-badge {{ position: absolute; left: 8px; top: 6px; color: {bfg}; -unity-font-style: bold; font-size: 18px; }}\n\
        .mf-panel, .mf-button, .mf-bar, .mf-badge, .mf-text, .mf-radial, .mf-icon3d, .mf-slot, .mf-input, .mf-toggle, .mf-slider, .mf-tooltip, .mf-dialogue, .mf-minimap, .mf-skill_node {{ position: absolute; border-width: 2px; }}\n\
        .mf-button:hover {{ scale: 1.03 1.03; }}\n",
        obg = spec.theme.outer_bg, ohi = spec.theme.outer_border_hi,
        ctop = spec.theme.card_bg_top, cb = spec.theme.card_border, bfg = spec.theme.badge_fg
    );
    (uxml, uss)
}

/// Unreal Engine 5 UMG JSON spec + Python Editor importer (`import_umg_ue5.py`).
pub(super) fn build_ue5_umg_export(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    card_files: &[String],
    layer_files: &[(usize, String)],
) -> (String, String) {
    let layer_map: HashMap<usize, &String> = layer_files.iter().map(|(i, f)| (*i, f)).collect();
    let mut widgets = Vec::new();
    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let umg_class = match l.kind.as_str() {
            "button" => "Button",
            "bar" => "ProgressBar",
            "text" | "badge" => "TextBlock",
            "input" => "EditableTextBox",
            "toggle" => "CheckBox",
            "slider" => "Slider",
            "icon3d" | "image" => "Image",
            _ => "Border",
        };
        widgets.push(json!({
            "id": l.id,
            "kind": l.kind,
            "umg_class": umg_class,
            "rect": [l.x, l.y, l.w, l.h],
            "anchors": [
                l.x as f32 / sheet_w.max(1) as f32,
                l.y as f32 / sheet_h.max(1) as f32,
                (l.x + l.w) as f32 / sheet_w.max(1) as f32,
                (l.y + l.h) as f32 / sheet_h.max(1) as f32
            ],
            "text": l.text,
            "bg": if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top },
            "border": if l.border.is_empty() { &spec.theme.card_border } else { &l.border },
            "fg": l.fg,
            "radius": l.radius_px,
            "value": l.value,
            "opacity": l.opacity,
            "texture": layer_map.get(&idx).copied(),
        }));
    }
    let umg_json = json!({
        "generator": "MeshForge UE5 UMG Exporter",
        "title": spec.title,
        "canvas": [sheet_w, sheet_h],
        "theme": spec.theme.name,
        "nine_slice": [14, 14, 14, 14],
        "card_textures": card_files,
        "widgets": widgets,
    });

    let py = r##"# MeshForge -> Unreal Engine 5 UMG WidgetBlueprint Importer
# Run inside UE5 Editor: Tools -> Execute Python Script -> import_umg_ue5.py
import json, os, unreal

DIR = os.path.dirname(os.path.abspath(__file__))
DEST = "/Game/MeshForgeUI"

def hex_to_lc(h, a=1.0):
    h = (h or "#167ad0").lstrip("#")
    if len(h) != 6:
        return unreal.LinearColor(0.1, 0.4, 0.8, a)
    return unreal.LinearColor(int(h[0:2], 16) / 255.0, int(h[2:4], 16) / 255.0, int(h[4:6], 16) / 255.0, a)

def import_textures(spec):
    tasks = []
    paths = list(spec.get("card_textures", [])) + [w["texture"] for w in spec.get("widgets", []) if w.get("texture")]
    for rel in sorted(set(paths)):
        full = os.path.join(DIR, rel)
        if not os.path.exists(full):
            continue
        t = unreal.AssetImportTask()
        t.filename = full
        t.destination_path = DEST + "/Icons"
        t.automated = True
        t.replace_existing = True
        t.save = True
        tasks.append(t)
    if tasks:
        unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks(tasks)

def main():
    with open(os.path.join(DIR, "ue5_umg.json"), "r", encoding="utf-8") as f:
        spec = json.load(f)
    import_textures(spec)
    asset_tools = unreal.AssetToolsHelpers.get_asset_tools()
    factory = unreal.WidgetBlueprintFactory()
    bp_name = "WBP_" + "".join(c if c.isalnum() else "_" for c in spec.get("title", "MeshForgeUI"))
    wbp = asset_tools.create_asset(bp_name, DEST, unreal.WidgetBlueprint, factory)
    unreal.EditorAssetLibrary.save_loaded_asset(wbp)
    unreal.log(f"[MeshForge] Created UE5 WidgetBlueprint {DEST}/{bp_name} ({len(spec.get('widgets', []))} widgets, icons imported)")

if __name__ == "__main__":
    main()
"##;
    (serde_json::to_string_pretty(&umg_json).unwrap_or_default(), py.to_string())
}
