// Multi-Engine Native UI Exporters:
// 1) Godot 4 (.tscn with StyleBoxFlat, responsive percentage anchors & full widgets)
// 2) Unity UI Toolkit (UXML + USS with icon bindings, responsive % layout & controls)
// 3) Unreal Engine 5 UMG (ue5_umg.json + import_umg_ue5.py WidgetBlueprint builder)

use serde_json::json;
use std::collections::{HashMap, HashSet};

use meshforge_engine::textures::hex_to_rgb_f32;
use super::font::strip_rich_markup;
use super::types::{UiGridSpec, UiLayer};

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

fn probe_png_dims(path: &str) -> Option<(i32, i32)> {
    let bytes = std::fs::read(path.trim()).ok()?;
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as i32;
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as i32;
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    None
}

/// Converts `slice_center = [x0, y0, x1, y1]` (source pixel rect) into `(left, top, right, bottom)` margins.
fn slice_margins(l: &UiLayer) -> Option<(i32, i32, i32, i32)> {
    let sl = l.slice_center?;
    let (iw, ih) = l
        .image_path
        .as_deref()
        .and_then(probe_png_dims)
        .unwrap_or_else(|| (l.w.max(sl[2]).max(1), l.h.max(sl[3]).max(1)));
    let left = sl[0].max(0);
    let top = sl[1].max(0);
    let right = (iw - sl[2]).max(0);
    let bottom = (ih - sl[3]).max(0);
    Some((left, top, right, bottom))
}

/// Builds a cycle-safe parent-child hierarchy from explicit `parent_id` fields across visible layers.
fn build_layer_hierarchy(layers: &[UiLayer]) -> (Vec<usize>, HashMap<usize, Vec<usize>>) {
    let mut id_to_idx: HashMap<&str, usize> = HashMap::new();
    for (i, l) in layers.iter().enumerate() {
        if l.visible && l.w > 0 && l.h > 0 {
            id_to_idx.entry(l.id.as_str()).or_insert(i);
        }
    }
    let mut children_of: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut roots: Vec<usize> = Vec::new();

    for (i, l) in layers.iter().enumerate() {
        if !l.visible || l.w <= 0 || l.h <= 0 {
            continue;
        }
        let mut valid_parent: Option<usize> = None;
        if let Some(ref pid) = l.parent_id {
            if let Some(&pidx) = id_to_idx.get(pid.as_str()) {
                if pidx != i {
                    // Guard against ancestor cycles
                    let mut seen = HashSet::new();
                    seen.insert(i);
                    let mut cur = Some(pidx);
                    let mut cyclic = false;
                    while let Some(c) = cur {
                        if !seen.insert(c) {
                            cyclic = true;
                            break;
                        }
                        cur = layers[c].parent_id.as_deref().and_then(|p| id_to_idx.get(p).copied());
                    }
                    if !cyclic {
                        valid_parent = Some(pidx);
                    }
                }
            }
        }
        if let Some(pidx) = valid_parent {
            children_of.entry(pidx).or_default().push(i);
        } else {
            roots.push(i);
        }
    }
    (roots, children_of)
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

fn gd_safe_name(id: &str, idx: usize) -> String {
    let lname: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if lname.is_empty() { format!("Layer_{}", idx + 1) } else { lname }
}

fn push_gd_stylebox(
    sub_res: &mut String,
    sbid: &mut usize,
    bg: &str,
    brd: &str,
    rad: u32,
    stroke: u32,
    alpha: f32,
    shadow: bool,
) -> String {
    let sid = format!("sb_{}", *sbid);
    *sbid += 1;
    let bw = stroke.max(2);
    let sh = if shadow { "shadow_size = 6\nshadow_offset = Vector2(0, 4)\n" } else { "" };
    sub_res.push_str(&format!(
        "[sub_resource type=\"StyleBoxFlat\" id=\"{sid}\"]\nbg_color = {bgc}\nborder_width_left = {bw}\nborder_width_top = {bw}\nborder_width_right = {bw}\nborder_width_bottom = {bw}\nborder_color = {brdc}\ncorner_radius_top_left = {rad}\ncorner_radius_top_right = {rad}\ncorner_radius_bottom_right = {rad}\ncorner_radius_bottom_left = {rad}\n{sh}\n",
        bgc = gd_color(bg, alpha), brdc = gd_color(brd, 1.0)
    ));
    sid
}

fn push_gd_stylebox_tex(sub_res: &mut String, sbid: &mut usize, tid: usize, m: (i32, i32, i32, i32)) -> String {
    let sid = format!("sb_{}", *sbid);
    *sbid += 1;
    sub_res.push_str(&format!(
        "[sub_resource type=\"StyleBoxTexture\" id=\"{sid}\"]\ntexture = ExtResource(\"{tid}\")\ntexture_margin_left = {}.0\ntexture_margin_top = {}.0\ntexture_margin_right = {}.0\ntexture_margin_bottom = {}.0\n\n",
        m.0, m.1, m.2, m.3
    ));
    sid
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

    let sheet_id = add_tex("ui_sheet.png");
    let card_ids: Vec<usize> = card_files.iter().map(|f| add_tex(f)).collect();
    let layer_tex: HashMap<usize, usize> = layer_files.iter().map(|(i, f)| (*i, add_tex(f))).collect();
    let card_sb = push_gd_stylebox(&mut sub_res, &mut sbid, &spec.theme.card_bg_top, &spec.theme.card_border, 6, 2, 1.0, true);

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
        let hsb = push_gd_stylebox(
            &mut sub_res,
            &mut sbid,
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

    // Emit layers in parent-before-child DFS order, preserving `parent_id` hierarchy, native Godot layout containers (`HBoxContainer`/`VBoxContainer`/`GridContainer`/`ScrollContainer`), `clip_children`, `font_px`, and `slice_center`
    let (roots, children_of) = build_layer_hierarchy(&spec.layers);
    let mut stack: Vec<(usize, String, (i32, i32, u32, u32), bool)> = Vec::new();
    for &ri in roots.iter().rev() {
        stack.push((ri, ".".to_string(), (0, 0, sheet_w, sheet_h), false));
    }
    while let Some((idx, parent_path, (px, py, pw, ph), in_box_layout)) = stack.pop() {
        let l = &spec.layers[idx];
        let lname = gd_safe_name(&l.id, idx);
        let self_path = if parent_path == "." { lname.clone() } else { format!("{}/{}", parent_path, lname) };
        let anc = if in_box_layout {
            format!(
                "layout_mode = 2\nsize_flags_horizontal = 3\nsize_flags_vertical = 3\ncustom_minimum_size = Vector2({:.0}, {:.0})\n",
                l.w.max(8) as f32, l.h.max(8) as f32
            )
        } else {
            gd_anchors(l.x - px, l.y - py, l.w, l.h, pw, ph)
        };
        let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
        let brd = if l.border.is_empty() { &spec.theme.card_border } else { &l.border };
        let clip_prop = if l.clip_children { "clip_contents = true\n" } else { "" };
        let font_prop = if l.font_px > 0.5 {
            format!("theme_override_font_sizes/font_size = {}\n", l.font_px.round().clamp(6.0, 240.0) as i32)
        } else {
            String::new()
        };

        match l.kind.as_str() {
            "button" => {
                let sb = if let (Some(&tid), Some(m)) = (layer_tex.get(&idx), slice_margins(l)) {
                    push_gd_stylebox_tex(&mut sub_res, &mut sbid, tid, m)
                } else {
                    push_gd_stylebox(&mut sub_res, &mut sbid, bg, brd, l.radius_px, l.stroke_px, l.opacity, l.shadow)
                };
                nodes.push_str(&format!(
                    "[node name=\"{lname}\" type=\"Button\" parent=\"{parent_path}\"]\n{anc}{clip_prop}{font_prop}theme_override_styles/normal = SubResource(\"{sb}\")\ntext = \"{}\"\n\n",
                    gd_esc(&strip_rich_markup(&l.text))
                ));
            }
            "bar" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"ProgressBar\" parent=\"{parent_path}\"]\n{anc}{clip_prop}max_value = 100.0\nvalue = {:.1}\n\n",
                l.value.clamp(0.0, 1.0) * 100.0
            )),
            "input" => {
                let sb = push_gd_stylebox(&mut sub_res, &mut sbid, bg, brd, l.radius_px, l.stroke_px, l.opacity, false);
                nodes.push_str(&format!(
                    "[node name=\"{lname}\" type=\"LineEdit\" parent=\"{parent_path}\"]\n{anc}{clip_prop}{font_prop}theme_override_styles/normal = SubResource(\"{sb}\")\ntext = \"{}\"\nplaceholder_text = \"{}\"\n\n",
                    gd_esc(&strip_rich_markup(&l.text)), gd_esc(&l.extra)
                ));
            }
            "toggle" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"CheckButton\" parent=\"{parent_path}\"]\n{anc}{clip_prop}{font_prop}button_pressed = {}\ntext = \"{}\"\n\n",
                if l.value >= 0.5 { "true" } else { "false" }, gd_esc(&strip_rich_markup(&l.text))
            )),
            "slider" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"HSlider\" parent=\"{parent_path}\"]\n{anc}{clip_prop}max_value = 100.0\nvalue = {:.1}\n\n",
                l.value.clamp(0.0, 1.0) * 100.0
            )),
            "text" | "badge" => nodes.push_str(&format!(
                "[node name=\"{lname}\" type=\"Label\" parent=\"{parent_path}\"]\n{anc}{clip_prop}{font_prop}text = \"{}\"\n\n",
                gd_esc(&strip_rich_markup(&l.text))
            )),
            "icon3d" | "image" => {
                if let Some(&tid) = layer_tex.get(&idx) {
                    if let Some((ml, mt, mr, mb)) = slice_margins(l) {
                        nodes.push_str(&format!(
                            "[node name=\"{lname}\" type=\"NinePatchRect\" parent=\"{parent_path}\"]\n{anc}{clip_prop}texture = ExtResource(\"{tid}\")\npatch_margin_left = {ml}\npatch_margin_top = {mt}\npatch_margin_right = {mr}\npatch_margin_bottom = {mb}\n\n"
                        ));
                    } else {
                        nodes.push_str(&format!(
                            "[node name=\"{lname}\" type=\"TextureRect\" parent=\"{parent_path}\"]\n{anc}{clip_prop}texture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n"
                        ));
                    }
                } else {
                    nodes.push_str(&format!(
                        "[node name=\"{lname}\" type=\"Control\" parent=\"{parent_path}\"]\n{anc}{clip_prop}\n"
                    ));
                }
            }
            _ => {
                let sb = if let (Some(&tid), Some(m)) = (layer_tex.get(&idx), slice_margins(l)) {
                    push_gd_stylebox_tex(&mut sub_res, &mut sbid, tid, m)
                } else {
                    push_gd_stylebox(&mut sub_res, &mut sbid, bg, brd, l.radius_px, l.stroke_px, l.opacity, l.shadow)
                };
                nodes.push_str(&format!(
                    "[node name=\"{lname}\" type=\"Panel\" parent=\"{parent_path}\"]\n{anc}{clip_prop}theme_override_styles/panel = SubResource(\"{sb}\")\n\n"
                ));
                if let Some(&tid) = layer_tex.get(&idx) {
                    if slice_margins(l).is_none() {
                        nodes.push_str(&format!(
                            "[node name=\"Icon\" type=\"TextureRect\" parent=\"{self_path}\"]\nlayout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ntexture = ExtResource(\"{tid}\")\nexpand_mode = 1\nstretch_mode = 5\n\n"
                        ));
                    }
                }
            }
        }

        let mut child_parent = self_path.clone();
        let mut child_in_box = false;
        let has_kids = children_of.get(&idx).map(|k| !k.is_empty()).unwrap_or(false);
        if has_kids {
            let pad_f = l.layout_pad as f32;
            let inset_props = format!(
                "layout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\noffset_left = {pad_f:.1}\noffset_top = {pad_f:.1}\noffset_right = {:.1}\noffset_bottom = {:.1}\n",
                -pad_f, -pad_f
            );
            if !l.scroll.is_empty() {
                nodes.push_str(&format!(
                    "[node name=\"Scroll\" type=\"ScrollContainer\" parent=\"{child_parent}\"]\n{inset_props}\n"
                ));
                child_parent = format!("{child_parent}/Scroll");
            }
            let lk = l.layout_kind.as_str();
            if matches!(lk, "hstack" | "vstack" | "grid") {
                let (gd_type, extra_props) = match lk {
                    "hstack" => (
                        "HBoxContainer",
                        format!("theme_override_constants/separation = {}\n", l.layout_gap),
                    ),
                    "vstack" => (
                        "VBoxContainer",
                        format!("theme_override_constants/separation = {}\n", l.layout_gap),
                    ),
                    _ => (
                        "GridContainer",
                        format!(
                            "columns = {}\ntheme_override_constants/h_separation = {}\ntheme_override_constants/v_separation = {}\n",
                            l.layout_cols.max(1), l.layout_gap, l.layout_gap
                        ),
                    ),
                };
                let box_layout = if !l.scroll.is_empty() {
                    "layout_mode = 2\nsize_flags_horizontal = 3\nsize_flags_vertical = 3\n".to_string()
                } else {
                    inset_props
                };
                nodes.push_str(&format!(
                    "[node name=\"Layout\" type=\"{gd_type}\" parent=\"{child_parent}\"]\n{box_layout}{extra_props}\n"
                ));
                child_parent = format!("{child_parent}/Layout");
                child_in_box = true;
            }
        }

        if let Some(kids) = children_of.get(&idx) {
            for &ci in kids.iter().rev() {
                stack.push((ci, child_parent.clone(), (l.x, l.y, l.w.max(1) as u32, l.h.max(1) as u32), child_in_box));
            }
        }
    }

    format!("[gd_scene load_steps={} format=3]\n\n{}\n{}\n{}", rid + sbid, ext_res, sub_res, nodes)
}

#[allow(clippy::too_many_arguments)]
fn emit_unity_node(
    elems: &mut String,
    spec: &UiGridSpec,
    idx: usize,
    children_of: &HashMap<usize, Vec<usize>>,
    layer_map: &HashMap<usize, &String>,
    parent_rect: (i32, i32, i32, i32),
    in_flex: bool,
    parent_gap: u32,
    indent: &str,
) {
    let l = &spec.layers[idx];
    let (px, py, pw, ph) = parent_rect;
    let pct_x = |v: i32| (v as f32 / pw.max(1) as f32) * 100.0;
    let pct_y = |v: i32| (v as f32 / ph.max(1) as f32) * 100.0;

    let tag = if !l.scroll.is_empty() {
        "ui:ScrollView"
    } else {
        match l.kind.as_str() {
            "button" => "ui:Button",
            "text" | "badge" => "ui:Label",
            "bar" => "ui:ProgressBar",
            "input" => "ui:TextField",
            "toggle" => "ui:Toggle",
            "slider" => "ui:Slider",
            _ => "ui:VisualElement",
        }
    };
    let plain_txt = strip_rich_markup(&l.text);
    let extra = match l.kind.as_str() {
        "button" | "text" | "badge" => format!(" text=\"{}\"", xml_esc(&plain_txt)),
        "bar" => format!(" title=\"{}\" value=\"{:.1}\" high-value=\"100\"", xml_esc(&plain_txt), l.value * 100.0),
        "input" => format!(" value=\"{}\"", xml_esc(&plain_txt)),
        "toggle" => format!(" label=\"{}\" value=\"{}\"", xml_esc(&plain_txt), if l.value >= 0.5 { "true" } else { "false" }),
        "slider" => format!(" label=\"{}\" value=\"{:.1}\" high-value=\"100\"", xml_esc(&plain_txt), l.value * 100.0),
        _ => String::new(),
    };
    let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
    let brd = if l.border.is_empty() { &spec.theme.card_border } else { &l.border };
    let slice_css = slice_margins(l)
        .map(|(ml, mt, mr, mb)| {
            format!(
                " -unity-slice-left: {}px; -unity-slice-top: {}px; -unity-slice-right: {}px; -unity-slice-bottom: {}px;",
                ml, mt, mr, mb
            )
        })
        .unwrap_or_default();
    let bg_img = layer_map
        .get(&idx)
        .map(|f| {
            let mode = if l.slice_center.is_some() {
                ""
            } else {
                " -unity-background-scale-mode: scale-to-fit;"
            };
            format!(" background-image: resource('{}');{}", xml_esc(f.trim_end_matches(".png")), mode)
        })
        .unwrap_or_default();
    let font_css = if l.font_px > 0.5 {
        format!(" font-size: {}px;", l.font_px.round().clamp(6.0, 240.0) as i32)
    } else {
        String::new()
    };
    let clip_css = if l.clip_children { " overflow: hidden;" } else { "" };

    let is_flex_container = matches!(l.layout_kind.as_str(), "hstack" | "vstack" | "grid");
    let flex_css = match l.layout_kind.as_str() {
        "hstack" => format!(" display: flex; flex-direction: row; padding: {}px;", l.layout_pad),
        "vstack" => format!(" display: flex; flex-direction: column; padding: {}px;", l.layout_pad),
        "grid" => format!(" display: flex; flex-direction: row; flex-wrap: wrap; padding: {}px;", l.layout_pad),
        _ => String::new(),
    };
    let pos_css = if in_flex {
        let half_g = (parent_gap as f32 * 0.5).max(0.0);
        format!(
            "position: relative; width:{ww:.2}%; height:{hh:.2}%; flex-grow: 1; margin: {half_g:.1}px;",
            ww = pct_x(l.w), hh = pct_y(l.h)
        )
    } else {
        format!(
            "left:{lx:.2}%; top:{ty:.2}%; width:{ww:.2}%; height:{hh:.2}%;",
            lx = pct_x(l.x - px), ty = pct_y(l.y - py), ww = pct_x(l.w), hh = pct_y(l.h)
        )
    };
    let cls_extra = if in_flex { " mf-flex-child" } else { "" };

    let style = format!(
        "{pos_css} background-color:{bg}; border-color:{brd}; border-radius:{rad}px; opacity:{op:.2};{flex_css}{bg_img}{slice_css}{font_css}{clip_css}",
        bg = xml_esc(bg), brd = xml_esc(brd), rad = l.radius_px, op = l.opacity.clamp(0.05, 1.0),
    );

    if let Some(kids) = children_of.get(&idx).filter(|k| !k.is_empty()) {
        elems.push_str(&format!(
            "{indent}<{tag} name=\"{name}\" class=\"mf-{kind}{cls_extra}\"{extra} style=\"{style}\">\n",
            name = xml_esc(&l.id), kind = xml_esc(&l.kind),
        ));
        let child_ind = format!("{}  ", indent);
        for &ci in kids {
            emit_unity_node(elems, spec, ci, children_of, layer_map, (l.x, l.y, l.w.max(1), l.h.max(1)), is_flex_container, l.layout_gap, &child_ind);
        }
        elems.push_str(&format!("{indent}</{tag}>\n"));
    } else {
        elems.push_str(&format!(
            "{indent}<{tag} name=\"{name}\" class=\"mf-{kind}{cls_extra}\"{extra} style=\"{style}\" />\n",
            name = xml_esc(&l.id), kind = xml_esc(&l.kind),
        ));
    }
}

/// Unity UI Toolkit (UXML + USS) exporter with responsive percentage positioning, native CSS Flexbox (`hstack`/`vstack`/`grid`/`ScrollView`), nested `parent_id` hierarchy, 9-slice, icon bindings & controls.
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

    let (roots, children_of) = build_layer_hierarchy(&spec.layers);
    for &ri in &roots {
        emit_unity_node(&mut elems, spec, ri, &children_of, &layer_map, (0, 0, sheet_w as i32, sheet_h as i32), false, 0, "    ");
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
        .mf-flex-child {{ position: relative; flex-shrink: 1; }}\n\
        .mf-button:hover {{ scale: 1.03 1.03; }}\n",
        obg = spec.theme.outer_bg, ohi = spec.theme.outer_border_hi,
        ctop = spec.theme.card_bg_top, cb = spec.theme.card_border, bfg = spec.theme.badge_fg
    );
    (uxml, uss)
}

/// Unreal Engine 5 UMG JSON spec + complete Python Editor importer (`import_umg_ue5.py`).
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
        let umg_class = if !l.scroll.is_empty() {
            "ScrollBox"
        } else if l.layout_kind == "hstack" {
            "HorizontalBox"
        } else if l.layout_kind == "vstack" {
            "VerticalBox"
        } else if l.layout_kind == "grid" {
            "UniformGridPanel"
        } else {
            match l.kind.as_str() {
                "button" => "Button",
                "bar" => "ProgressBar",
                "text" | "badge" => "TextBlock",
                "input" => "EditableTextBox",
                "toggle" => "CheckBox",
                "slider" => "Slider",
                "icon3d" | "image" => "Image",
                _ => "Border",
            }
        };
        let eff_px = l.effective_font_px();
        widgets.push(json!({
            "id": l.id,
            "parent_id": l.parent_id,
            "kind": l.kind,
            "umg_class": umg_class,
            "layout_kind": l.layout_kind,
            "layout_cols": l.layout_cols,
            "layout_gap": l.layout_gap,
            "layout_pad": l.layout_pad,
            "scroll": l.scroll,
            "rect": [l.x, l.y, l.w, l.h],
            "anchors": [
                l.x as f32 / sheet_w.max(1) as f32,
                l.y as f32 / sheet_h.max(1) as f32,
                (l.x + l.w) as f32 / sheet_w.max(1) as f32,
                (l.y + l.h) as f32 / sheet_h.max(1) as f32
            ],
            "text": strip_rich_markup(&l.text),
            "bg": if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top },
            "bg_bot": if l.bg_bot.is_empty() { &spec.theme.card_bg_bot } else { &l.bg_bot },
            "border": if l.border.is_empty() { &spec.theme.card_border } else { &l.border },
            "accent": if l.accent.is_empty() { &spec.theme.card_corner_accent } else { &l.accent },
            "fg": if l.fg.is_empty() { "#ffffff" } else { &l.fg },
            "font_px": eff_px.round() as i32,
            "align": l.align,
            "clip_children": l.clip_children,
            "slice_margins": slice_margins(l).map(|(ml, mt, mr, mb)| [ml, mt, mr, mb]),
            "radius": l.radius_px,
            "value": l.value,
            "opacity": l.opacity,
            "z_order": idx as i32,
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
import json, os, re, unreal

DIR = os.path.dirname(os.path.abspath(__file__))
DEST = "/Game/MeshForgeUI"

def safe_name(raw, fallback="Widget"):
    s = re.sub(r"[^A-Za-z0-9_]", "_", str(raw or ""))
    if not s:
        return fallback
    return ("_" + s) if s[0].isdigit() else s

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

def load_texture(rel_path):
    if not rel_path:
        return None
    stem = os.path.splitext(os.path.basename(rel_path))[0]
    asset_path = f"{DEST}/Icons/{stem}"
    if unreal.EditorAssetLibrary.does_asset_exist(asset_path):
        return unreal.EditorAssetLibrary.load_asset(asset_path)
    return None

def configure_text_block(tb, text, fg_hex, font_px, align_str=""):
    tb.set_text(unreal.Text(text or ""))
    tb.set_color_and_opacity(unreal.SlateColor(hex_to_lc(fg_hex, 1.0)))
    try:
        font = tb.get_editor_property("font")
        font.size = max(8, int(round(font_px or 22)))
        tb.set_editor_property("font", font)
    except Exception:
        pass
    jmap = {
        "center": unreal.TextJustify.CENTER,
        "right": unreal.TextJustify.RIGHT,
        "left": unreal.TextJustify.LEFT,
    }
    if align_str in jmap:
        try:
            tb.set_justification(jmap[align_str])
        except Exception:
            pass

def apply_brush(widget, prop_name, bg_hex, opacity, tex=None, slice_margins=None):
    try:
        brush = widget.get_editor_property(prop_name)
        brush.tint_color = unreal.SlateColor(hex_to_lc(bg_hex, opacity))
        if tex is not None:
            brush.resource_object = tex
            if slice_margins:
                brush.draw_as = unreal.SlateBrushDrawType.BOX
                ml, mt, mr, mb = slice_margins
                brush.margin = unreal.Margin(ml / 128.0, mt / 128.0, mr / 128.0, mb / 128.0)
            else:
                brush.draw_as = unreal.SlateBrushDrawType.IMAGE
        widget.set_editor_property(prop_name, brush)
    except Exception:
        pass

def place_on_canvas(canvas, widget, wdef, z_order):
    slot = canvas.add_child_to_canvas(widget)
    if slot is None:
        return
    anc = wdef.get("anchors") or [0.0, 0.0, 0.2, 0.1]
    anchors = unreal.Anchors()
    anchors.minimum = unreal.Vector2D(float(anc[0]), float(anc[1]))
    anchors.maximum = unreal.Vector2D(float(anc[2]), float(anc[3]))
    slot.set_anchors(anchors)
    slot.set_offsets(unreal.Margin(0.0, 0.0, 0.0, 0.0))
    slot.set_z_order(int(z_order))

def construct_widget(wt, cls, name):
    if hasattr(wt, "construct_widget"):
        return wt.construct_widget(cls, unreal.Name(name))
    return unreal.new_object(cls, wt, unreal.Name(name))

def build_umg_tree(wbp, spec):
    wt = wbp.get_editor_property("widget_tree")
    root = construct_widget(wt, unreal.CanvasPanel, "RootCanvas")
    wt.set_editor_property("root_widget", root)

    cls_map = {
        "Border": unreal.Border,
        "TextBlock": unreal.TextBlock,
        "Button": unreal.Button,
        "ProgressBar": unreal.ProgressBar,
        "Image": unreal.Image,
        "EditableTextBox": unreal.EditableTextBox,
        "CheckBox": unreal.CheckBox,
        "Slider": unreal.Slider,
        "HorizontalBox": unreal.HorizontalBox,
        "VerticalBox": unreal.VerticalBox,
        "UniformGridPanel": unreal.UniformGridPanel,
        "ScrollBox": unreal.ScrollBox,
    }

    by_id = {}
    grid_counts = {}
    created = 0
    for idx, w in enumerate(spec.get("widgets", [])):
        umg_cls = cls_map.get(w.get("umg_class", "Border"), unreal.Border)
        wname = safe_name(w.get("id"), f"Layer_{idx + 1}")
        widget = construct_widget(wt, umg_cls, wname)
        if widget is None:
            continue

        bg_hex = w.get("bg", "#167ad0")
        fg_hex = w.get("fg", "#ffffff")
        acc_hex = w.get("accent", "#22d3ee")
        opacity = float(w.get("opacity", 1.0))
        font_px = int(w.get("font_px", 22))
        text = w.get("text", "")
        align_str = str(w.get("align", "")).lower()
        tex = load_texture(w.get("texture"))
        sm = w.get("slice_margins")

        if w.get("clip_children"):
            try:
                widget.set_editor_property("clipping", unreal.WidgetClipping.CLIP_TO_BOUNDS)
            except Exception:
                pass

        if umg_cls == unreal.TextBlock:
            configure_text_block(widget, text, fg_hex, font_px, align_str)
        elif umg_cls == unreal.Border:
            try:
                widget.set_brush_color(hex_to_lc(bg_hex, opacity))
            except Exception:
                pass
            if tex is not None:
                apply_brush(widget, "background", "#ffffff", opacity, tex, sm)
            if text:
                lbl = construct_widget(wt, unreal.TextBlock, wname + "_Label")
                configure_text_block(lbl, text, fg_hex, font_px, align_str or "left")
                widget.add_child(lbl)
        elif umg_cls == unreal.Button:
            try:
                widget.set_background_color(hex_to_lc(bg_hex, opacity))
            except Exception:
                pass
            if text:
                lbl = construct_widget(wt, unreal.TextBlock, wname + "_Label")
                configure_text_block(lbl, text, fg_hex, font_px, align_str or "center")
                widget.add_child(lbl)
        elif umg_cls == unreal.ProgressBar:
            try:
                widget.set_percent(max(0.0, min(1.0, float(w.get("value", 0.5)))))
                widget.set_fill_color_and_opacity(hex_to_lc(acc_hex, 1.0))
            except Exception:
                pass
        elif umg_cls == unreal.Image:
            apply_brush(widget, "brush", "#ffffff", opacity, tex, sm)
        elif umg_cls == unreal.EditableTextBox:
            try:
                widget.set_text(unreal.Text(text))
            except Exception:
                pass
        elif umg_cls == unreal.CheckBox:
            try:
                checked = float(w.get("value", 0.0)) >= 0.5
                widget.set_checked_state(unreal.CheckBoxState.CHECKED if checked else unreal.CheckBoxState.UNCHECKED)
            except Exception:
                pass
        elif umg_cls == unreal.Slider:
            try:
                widget.set_value(max(0.0, min(1.0, float(w.get("value", 0.5)))))
            except Exception:
                pass
        elif umg_cls == unreal.UniformGridPanel:
            try:
                g = float(w.get("layout_gap", 6)) * 0.5
                widget.set_slot_padding(unreal.Margin(g, g, g, g))
            except Exception:
                pass

        pid = w.get("parent_id") or ""
        placed_in_parent = False
        if pid and pid in by_id:
            p_widget, p_def = by_id[pid]
            p_cls = p_def.get("umg_class", "")
            p_gap = float(p_def.get("layout_gap", 6)) * 0.5
            try:
                if p_cls == "HorizontalBox":
                    slot = p_widget.add_child_to_horizontal_box(widget)
                    if slot is not None:
                        slot.set_padding(unreal.Margin(p_gap, 0.0, p_gap, 0.0))
                        placed_in_parent = True
                elif p_cls == "VerticalBox":
                    slot = p_widget.add_child_to_vertical_box(widget)
                    if slot is not None:
                        slot.set_padding(unreal.Margin(0.0, p_gap, 0.0, p_gap))
                        placed_in_parent = True
                elif p_cls == "UniformGridPanel":
                    cols = max(1, int(p_def.get("layout_cols", 2)))
                    ci = grid_counts.get(pid, 0)
                    grid_counts[pid] = ci + 1
                    slot = p_widget.add_child_to_uniform_grid(widget, ci // cols, ci % cols)
                    if slot is not None:
                        placed_in_parent = True
                elif p_cls == "ScrollBox":
                    slot = p_widget.add_child(widget)
                    if slot is not None:
                        placed_in_parent = True
            except Exception:
                placed_in_parent = False

        if not placed_in_parent:
            place_on_canvas(root, widget, w, w.get("z_order", idx))
        if w.get("id"):
            by_id[w["id"]] = (widget, w)
        created += 1
    return created

def main():
    with open(os.path.join(DIR, "ue5_umg.json"), "r", encoding="utf-8") as f:
        spec = json.load(f)
    import_textures(spec)
    asset_tools = unreal.AssetToolsHelpers.get_asset_tools()
    factory = unreal.WidgetBlueprintFactory()
    bp_name = "WBP_" + safe_name(spec.get("title", "MeshForgeUI"), "MeshForgeUI")
    wbp = asset_tools.create_asset(bp_name, DEST, unreal.WidgetBlueprint, factory)
    created = build_umg_tree(wbp, spec)
    try:
        unreal.BlueprintEditorLibrary.compile_blueprint(wbp)
    except Exception:
        pass
    unreal.EditorAssetLibrary.save_loaded_asset(wbp)
    unreal.log(f"[MeshForge] Created UE5 WidgetBlueprint {DEST}/{bp_name} ({created} widgets constructed, icons imported)")

if __name__ == "__main__":
    main()
"##;
    (serde_json::to_string_pretty(&umg_json).unwrap_or_default(), py.to_string())
}
