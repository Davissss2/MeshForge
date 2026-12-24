// Round-Trip Roblox UI Importer (Studio/Polaris JSON tree, `.rbxmx`, or `.luau` -> `UiGridSpec` + editable UI Micro-DSL)
// Preserves exact Roblox `Name`, dotted `roblox_path`, `DisplayOrder`, `UICorner`, `UIStroke`, `UIGradient`,
// `UIPadding`, `ScrollingFrame`, and layout containers so `ui_exec` + `ui_audit` + `roblox_ui_export(patch_mode=...)`
// redesign live wired HUDs without breaking existing controller paths.

use std::collections::HashMap;
use serde_json::Value;

use super::dsl::build_ui_from_dsl;
use super::types::{UiGridSpec, UiLayer};

#[derive(Clone, Debug)]
pub struct UiImportResult {
    pub spec: UiGridSpec,
    pub dsl: String,
    pub screen_gui_name: String,
    pub display_order: Option<i32>,
    pub peer_guis: Vec<(String, i32)>,
    pub node_count: usize,
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct RawNode {
    name: String,
    class_name: String,
    props: HashMap<String, Value>,
    children: Vec<RawNode>,
}

fn parse_udim2(v: &Value) -> Option<(f32, f32, f32, f32)> {
    if let Some(arr) = v.as_array() {
        if arr.len() >= 4 {
            return Some((
                arr[0].as_f64()? as f32,
                arr[1].as_f64()? as f32,
                arr[2].as_f64()? as f32,
                arr[3].as_f64()? as f32,
            ));
        }
    }
    if let Some(obj) = v.as_object() {
        let xs = obj.get("XS").or_else(|| v.pointer("/X/Scale")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        let xo = obj.get("XO").or_else(|| v.pointer("/X/Offset")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        let ys = obj.get("YS").or_else(|| v.pointer("/Y/Scale")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        let yo = obj.get("YO").or_else(|| v.pointer("/Y/Offset")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        return Some((xs, xo, ys, yo));
    }
    if let Some(s) = v.as_str() {
        let cleaned = s.replace(['{', '}', '(', ')'], " ");
        let nums: Vec<f32> = cleaned
            .split([',', ' '])
            .filter_map(|t| t.trim().parse::<f32>().ok())
            .collect();
        if nums.len() >= 4 {
            return Some((nums[0], nums[1], nums[2], nums[3]));
        }
        if nums.len() == 2 && s.contains("fromScale") {
            return Some((nums[0], 0.0, nums[1], 0.0));
        }
        if nums.len() == 2 && s.contains("fromOffset") {
            return Some((0.0, nums[0], 0.0, nums[1]));
        }
    }
    None
}

fn parse_vec2(v: &Value) -> Option<(f32, f32)> {
    if let Some(arr) = v.as_array() {
        if arr.len() >= 2 {
            return Some((arr[0].as_f64()? as f32, arr[1].as_f64()? as f32));
        }
    }
    if let Some(obj) = v.as_object() {
        let x = obj.get("X").or_else(|| obj.get("x")).and_then(|n| n.as_f64())? as f32;
        let y = obj.get("Y").or_else(|| obj.get("y")).and_then(|n| n.as_f64())? as f32;
        return Some((x, y));
    }
    if let Some(s) = v.as_str() {
        let nums: Vec<f32> = s
            .replace(['{', '}', '(', ')'], " ")
            .split([',', ' '])
            .filter_map(|t| t.trim().parse::<f32>().ok())
            .collect();
        if nums.len() >= 2 {
            return Some((nums[0], nums[1]));
        }
    }
    None
}

fn parse_color_hex(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        let t = s.trim();
        if t.starts_with('#') && (t.len() == 7 || t.len() == 4) {
            return Some(t.to_string());
        }
        let nums: Vec<f32> = t
            .replace(['(', ')', '{', '}'], " ")
            .split([',', ' '])
            .filter_map(|p| p.trim().parse::<f32>().ok())
            .collect();
        if nums.len() >= 3 {
            let max_v = nums[0].max(nums[1]).max(nums[2]);
            let k = if max_v <= 1.0 && !t.contains("fromRGB") { 255.0 } else { 1.0 };
            let r = (nums[0] * k).round().clamp(0.0, 255.0) as u8;
            let g = (nums[1] * k).round().clamp(0.0, 255.0) as u8;
            let b = (nums[2] * k).round().clamp(0.0, 255.0) as u8;
            return Some(format!("#{:02x}{:02x}{:02x}", r, g, b));
        }
    }
    if let Some(arr) = v.as_array() {
        if arr.len() >= 3 {
            let r = arr[0].as_f64()? as f32;
            let g = arr[1].as_f64()? as f32;
            let b = arr[2].as_f64()? as f32;
            let k = if r <= 1.0 && g <= 1.0 && b <= 1.0 { 255.0 } else { 1.0 };
            return Some(format!(
                "#{:02x}{:02x}{:02x}",
                (r * k).round().clamp(0.0, 255.0) as u8,
                (g * k).round().clamp(0.0, 255.0) as u8,
                (b * k).round().clamp(0.0, 255.0) as u8,
            ));
        }
    }
    if let Some(obj) = v.as_object() {
        let r = obj.get("R").or_else(|| obj.get("r")).and_then(|x| x.as_f64())? as f32;
        let g = obj.get("G").or_else(|| obj.get("g")).and_then(|x| x.as_f64())? as f32;
        let b = obj.get("B").or_else(|| obj.get("b")).and_then(|x| x.as_f64())? as f32;
        let k = if r <= 1.0 && g <= 1.0 && b <= 1.0 { 255.0 } else { 1.0 };
        return Some(format!(
            "#{:02x}{:02x}{:02x}",
            (r * k).round().clamp(0.0, 255.0) as u8,
            (g * k).round().clamp(0.0, 255.0) as u8,
            (b * k).round().clamp(0.0, 255.0) as u8,
        ));
    }
    None
}

fn raw_node_from_json(v: &Value) -> RawNode {
    let name = v.get("Name").or_else(|| v.get("name")).and_then(|x| x.as_str()).unwrap_or("Node").to_string();
    let class_name = v.get("ClassName").or_else(|| v.get("className")).or_else(|| v.get("class")).or_else(|| v.get("type")).and_then(|x| x.as_str()).unwrap_or("Frame").to_string();
    let mut props = HashMap::new();
    if let Some(pobj) = v.get("Properties").or_else(|| v.get("properties")).or_else(|| v.get("props")).and_then(|x| x.as_object()) {
        for (k, val) in pobj {
            props.insert(k.clone(), val.clone());
        }
    }
    // Also accept flat top-level property keys for compact dumps
    if let Some(obj) = v.as_object() {
        for k in [
            "Position", "Size", "AnchorPoint", "BackgroundColor3", "BackgroundTransparency",
            "Text", "TextColor3", "TextSize", "Visible", "DisplayOrder", "Active",
            "ClipsDescendants", "Rotation", "Image", "CornerRadius", "Thickness", "Color",
            "PaddingTop", "PaddingBottom", "PaddingLeft", "PaddingRight", "Padding",
            "GradientTop", "GradientBottom", "Colors",
        ] {
            if let Some(val) = obj.get(k) {
                props.entry(k.to_string()).or_insert_with(|| val.clone());
            }
        }
    }
    let children = v
        .get("Children")
        .or_else(|| v.get("children"))
        .and_then(|x| x.as_array())
        .map(|arr| arr.iter().map(raw_node_from_json).collect())
        .unwrap_or_default();
    RawNode { name, class_name, props, children }
}

/// Lightweight clean-room `.rbxmx` / `.rbxlx` UI XML parser extracting `<Item class="...">` + `<Properties>`.
fn parse_rbxmx_nodes(xml: &str) -> Vec<RawNode> {
    fn extract_attr(tag: &str, attr: &str) -> Option<String> {
        let needle = format!("{}=\"", attr);
        let idx = tag.find(&needle)?;
        let rest = &tag[idx + needle.len()..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }
    fn extract_tag_text<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
        let open = format!("<{}>", tag);
        let close = format!("</{}>", tag);
        let a = s.find(&open)? + open.len();
        let b = s[a..].find(&close)?;
        Some(s[a..a + b].trim())
    }

    let mut stack: Vec<RawNode> = Vec::new();
    let mut roots: Vec<RawNode> = Vec::new();
    let bytes = xml.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(lt) = xml[i..].find('<') else { break };
        i += lt;
        if xml[i..].starts_with("<!--") {
            if let Some(end) = xml[i..].find("-->") { i += end + 3; continue; } else { break; }
        }
        let Some(gt) = xml[i..].find('>') else { break };
        let tag_str = &xml[i + 1..i + gt];
        let next_i = i + gt + 1;

        if tag_str.starts_with("Item ") || tag_str == "Item" {
            let cls = extract_attr(tag_str, "class").unwrap_or_else(|| "Frame".into());
            stack.push(RawNode { name: cls.clone(), class_name: cls, props: HashMap::new(), children: Vec::new() });
            i = next_i;
        } else if tag_str == "/Item" {
            if let Some(node) = stack.pop() {
                if let Some(par) = stack.last_mut() {
                    par.children.push(node);
                } else {
                    roots.push(node);
                }
            }
            i = next_i;
        } else if let Some(cur) = stack.last_mut() {
            let tag_name = tag_str.split_whitespace().next().unwrap_or("");
            if matches!(tag_name, "string" | "int" | "float" | "bool" | "UDim2" | "UDim" | "Vector2" | "Color3" | "Color3uint8" | "Content") && !tag_str.ends_with('/') {
                let close = format!("</{}>", tag_name);
                if let Some(end_rel) = xml[next_i..].find(&close) {
                    let inner = &xml[next_i..next_i + end_rel];
                    let pname = extract_attr(tag_str, "name").unwrap_or_default();
                    match tag_name {
                        "string" => {
                            let val = inner.trim().replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
                            if pname == "Name" { cur.name = val.clone(); }
                            cur.props.insert(pname, Value::String(val));
                        }
                        "int" => if let Ok(n) = inner.trim().parse::<i64>() { cur.props.insert(pname, Value::from(n)); },
                        "float" => if let Ok(n) = inner.trim().parse::<f64>() { cur.props.insert(pname, Value::from(n)); },
                        "bool" => { cur.props.insert(pname, Value::Bool(inner.trim().eq_ignore_ascii_case("true"))); }
                        "Content" => {
                            let u = extract_tag_text(inner, "url").unwrap_or(inner.trim());
                            cur.props.insert(pname, Value::String(u.to_string()));
                        }
                        "UDim2" => {
                            let xs: f64 = extract_tag_text(inner, "XS").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                            let xo: f64 = extract_tag_text(inner, "XO").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                            let ys: f64 = extract_tag_text(inner, "YS").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                            let yo: f64 = extract_tag_text(inner, "YO").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                            cur.props.insert(pname, serde_json::json!([xs, xo, ys, yo]));
                        }
                        "UDim" => {
                            let s: f64 = extract_tag_text(inner, "S").and_then(|x| x.parse().ok()).unwrap_or(0.0);
                            let o: f64 = extract_tag_text(inner, "O").and_then(|x| x.parse().ok()).unwrap_or(0.0);
                            cur.props.insert(pname, serde_json::json!([s, o]));
                        }
                        "Vector2" => {
                            let x: f64 = extract_tag_text(inner, "X").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                            let y: f64 = extract_tag_text(inner, "Y").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                            cur.props.insert(pname, serde_json::json!([x, y]));
                        }
                        "Color3" => {
                            let r: f64 = extract_tag_text(inner, "R").and_then(|s| s.parse().ok()).unwrap_or(1.0);
                            let g: f64 = extract_tag_text(inner, "G").and_then(|s| s.parse().ok()).unwrap_or(1.0);
                            let b: f64 = extract_tag_text(inner, "B").and_then(|s| s.parse().ok()).unwrap_or(1.0);
                            cur.props.insert(pname, serde_json::json!([r, g, b]));
                        }
                        "Color3uint8" => {
                            if let Ok(packed) = inner.trim().parse::<u32>() {
                                let r = ((packed >> 16) & 0xff) as u8;
                                let g = ((packed >> 8) & 0xff) as u8;
                                let b = (packed & 0xff) as u8;
                                cur.props.insert(pname, Value::String(format!("#{:02x}{:02x}{:02x}", r, g, b)));
                            }
                        }
                        _ => {}
                    }
                    i = next_i + end_rel + close.len();
                    continue;
                }
                i = next_i;
            } else {
                i = next_i;
            }
        } else {
            i = next_i;
        }
    }
    roots
}

/// Lightweight Luau UI importer handling standard `Instance.new("...")` + `.Name/.Position/.Size/.Text/.DisplayOrder` scripts.
fn parse_luau_nodes(src: &str) -> Vec<RawNode> {
    let mut nodes: Vec<(String, RawNode, Option<String>)> = Vec::new();
    let mut var_idx: HashMap<String, usize> = HashMap::new();

    for raw_line in src.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("--") { continue; }
        // Split semicolon-separated statements on one line
        for stmt in line.split(';') {
            let st = stmt.trim();
            if st.is_empty() { continue; }
            if let Some(inst_pos) = st.find("Instance.new(\"") {
                let before = st[..inst_pos].trim().trim_end_matches('=').trim();
                let var = before
                    .strip_prefix("local ")
                    .unwrap_or(before)
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let after = &st[inst_pos + "Instance.new(\"".len()..];
                if let Some(qend) = after.find('"') {
                    let cls = after[..qend].to_string();
                    let par_arg = after[qend + 1..].find(',').and_then(|c| {
                        let rest = after[qend + 1 + c + 1..].trim();
                        rest.strip_suffix(')').map(|s| s.trim().to_string())
                    });
                    if !var.is_empty() {
                        let idx = nodes.len();
                        nodes.push((var.clone(), RawNode { name: cls.clone(), class_name: cls, props: HashMap::new(), children: Vec::new() }, par_arg));
                        var_idx.insert(var, idx);
                    }
                }
                continue;
            }
            if let Some((lhs, rhs)) = st.split_once('=') {
                if let Some((var, prop)) = lhs.trim().split_once('.') {
                    let var = var.trim();
                    let prop = prop.trim();
                    let rhs = rhs.trim();
                    if let Some(&idx) = var_idx.get(var) {
                        if prop == "Parent" {
                            nodes[idx].2 = Some(rhs.to_string());
                        } else if prop == "Name" {
                            let s = rhs.trim_matches('"').trim_matches('\'').to_string();
                            nodes[idx].1.name = s.clone();
                            nodes[idx].1.props.insert("Name".into(), Value::String(s));
                        } else if prop == "Text" || prop == "Image" {
                            nodes[idx].1.props.insert(prop.into(), Value::String(rhs.trim_matches('"').trim_matches('\'').to_string()));
                        } else if prop == "Visible" || prop == "Active" || prop == "ClipsDescendants" {
                            nodes[idx].1.props.insert(prop.into(), Value::Bool(rhs == "true"));
                        } else if let Ok(n) = rhs.parse::<f64>() {
                            nodes[idx].1.props.insert(prop.into(), Value::from(n));
                        } else {
                            nodes[idx].1.props.insert(prop.into(), Value::String(rhs.to_string()));
                        }
                    }
                }
            }
        }
    }

    // Assemble parent -> child tree bottom-up
    let mut children_of: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut root_indices: Vec<usize> = Vec::new();
    for (i, (_, _, par_var)) in nodes.iter().enumerate() {
        if let Some(pv) = par_var {
            if let Some(&pidx) = var_idx.get(pv.as_str()) {
                if pidx != i {
                    children_of.entry(pidx).or_default().push(i);
                    continue;
                }
            }
        }
        root_indices.push(i);
    }
    fn build_tree(idx: usize, nodes: &[(String, RawNode, Option<String>)], children_of: &HashMap<usize, Vec<usize>>) -> RawNode {
        let mut n = nodes[idx].1.clone();
        if let Some(kids) = children_of.get(&idx) {
            for &ki in kids {
                n.children.push(build_tree(ki, nodes, children_of));
            }
        }
        n
    }
    root_indices.into_iter().map(|ri| build_tree(ri, &nodes, &children_of)).collect()
}

fn convert_tree_to_layers(
    node: &RawNode,
    parent_rect: (f32, f32, f32, f32),
    parent_rpath: &str,
    parent_layer_id: Option<&str>,
    layers: &mut Vec<UiLayer>,
    paths: &mut Vec<String>,
) {
    let cls = node.class_name.as_str();
    let is_gui_obj = matches!(
        cls,
        "Frame" | "TextButton" | "TextLabel" | "ImageLabel" | "ImageButton" | "ScrollingFrame" | "TextBox" | "CanvasGroup" | "ViewportFrame"
    );
    if !is_gui_obj {
        for c in &node.children {
            convert_tree_to_layers(c, parent_rect, parent_rpath, parent_layer_id, layers, paths);
        }
        return;
    }

    let (px, py, pw, ph) = parent_rect;
    let (xs, xo, ys, yo) = node.props.get("Position").and_then(parse_udim2).unwrap_or((0.0, 0.0, 0.0, 0.0));
    let (ws, wo, hs, ho) = node.props.get("Size").and_then(parse_udim2).unwrap_or((1.0, 0.0, 1.0, 0.0));
    let (ax, ay) = node.props.get("AnchorPoint").and_then(parse_vec2).unwrap_or((0.0, 0.0));
    let w = (ws * pw + wo).max(4.0);
    let h = (hs * ph + ho).max(4.0);
    let x = px + xs * pw + xo - ax * w;
    let y = py + ys * ph + yo - ay * h;

    let rpath = if parent_rpath.is_empty() {
        node.name.clone()
    } else {
        format!("{}.{}", parent_rpath, node.name)
    };

    // Inspect Roblox UI modifier children (`UICorner`, `UIStroke`, `UIGradient`, `UIPadding`, `UIListLayout`, `UIGridLayout`)
    let mut radius_px: u32 = 0;
    let mut stroke_px: u32 = 0;
    let mut border_hex = String::new();
    let mut bg_top = node.props.get("BackgroundColor3").and_then(parse_color_hex).unwrap_or_else(|| "#1e293b".into());
    let mut bg_bot = bg_top.clone();
    let mut layout_kind = String::new();
    let mut layout_pad: u32 = 0;
    let mut layout_gap: u32 = 0;
    let mut aspect_ratio: f32 = 0.0;

    for c in &node.children {
        match c.class_name.as_str() {
            "UICorner" => {
                if let Some(cr) = c.props.get("CornerRadius") {
                    if let Some(arr) = cr.as_array() {
                        let s = arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let o = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        radius_px = (s * w.min(h) + o).round().clamp(0.0, 120.0) as u32;
                    } else if let Some(s) = cr.as_str() {
                        let nums: Vec<f32> = s.replace(['(', ')'], " ").split([',', ' ']).filter_map(|t| t.trim().parse().ok()).collect();
                        if nums.len() >= 2 {
                            radius_px = (nums[0] * w.min(h) + nums[1]).round().clamp(0.0, 120.0) as u32;
                        }
                    }
                }
            }
            "UIStroke" => {
                stroke_px = c.props.get("Thickness").and_then(|v| v.as_f64()).unwrap_or(2.0).round().clamp(1.0, 12.0) as u32;
                if let Some(ch) = c.props.get("Color").and_then(parse_color_hex) {
                    border_hex = ch;
                }
            }
            "UIGradient" => {
                if let Some(gt) = c.props.get("GradientTop").and_then(parse_color_hex) { bg_top = gt; }
                if let Some(gb) = c.props.get("GradientBottom").and_then(parse_color_hex) { bg_bot = gb; }
                if let Some(cols) = c.props.get("Colors").and_then(|v| v.as_array()) {
                    if let Some(c0) = cols.first().and_then(parse_color_hex) { bg_top = c0; }
                    if let Some(c1) = cols.last().and_then(parse_color_hex) { bg_bot = c1; }
                }
            }
            "UIPadding" => {
                for pk in ["PaddingTop", "PaddingBottom", "PaddingLeft", "PaddingRight", "Padding"] {
                    if let Some(pv) = c.props.get(pk) {
                        if let Some(arr) = pv.as_array() {
                            let s = arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            let o = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            layout_pad = layout_pad.max((s * w.min(h) + o).round().max(0.0) as u32);
                        } else if let Some(n) = pv.as_f64() {
                            layout_pad = layout_pad.max(n.round().max(0.0) as u32);
                        }
                    }
                }
            }
            "UIListLayout" => {
                let horiz = c.props.get("FillDirection").and_then(|v| v.as_str()).map(|s| s.contains("Horizontal")).unwrap_or(false);
                layout_kind = if horiz { "hstack".into() } else { "vstack".into() };
                if let Some(pv) = c.props.get("Padding") {
                    if let Some(arr) = pv.as_array() {
                        let s = arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let o = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        layout_gap = (s * w.min(h) + o).round().max(0.0) as u32;
                    }
                }
            }
            "UIGridLayout" => {
                layout_kind = "grid".into();
                if let Some((cxs, cxo, _, _)) = c.props.get("CellPadding").and_then(parse_udim2) {
                    layout_gap = (cxs * w + cxo).round().max(0.0) as u32;
                }
            }
            "UIAspectRatioConstraint" => {
                if let Some(ar) = c.props.get("AspectRatio").and_then(|v| v.as_f64()) {
                    aspect_ratio = ar as f32;
                }
            }
            _ => {}
        }
    }

    let bg_trans = node.props.get("BackgroundTransparency").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let kind = match cls {
        "TextButton" | "ImageButton" => "button",
        "TextLabel" => "label",
        "ImageLabel" => "image",
        "TextBox" => "input",
        "ViewportFrame" => "viewport",
        _ => "panel",
    };
    let text = node.props.get("Text").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let fg = node.props.get("TextColor3").and_then(parse_color_hex).unwrap_or_else(|| "#ffffff".into());
    let font_px = node.props.get("TextSize").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let visible = node.props.get("Visible").and_then(|v| v.as_bool()).unwrap_or(true);
    let active = node.props.get("Active").and_then(|v| v.as_bool());
    let clip_children = node.props.get("ClipsDescendants").and_then(|v| v.as_bool()).unwrap_or(cls == "ScrollingFrame");
    let rot_deg = node.props.get("Rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let asset_id = node.props.get("Image").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).map(|s| s.to_string());

    let mut layer = UiLayer::new(&node.name, kind, x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32);
    layer.bg_top = bg_top;
    layer.bg_bot = bg_bot;
    layer.fg = fg;
    layer.border = border_hex;
    layer.text = text;
    layer.radius_px = radius_px;
    layer.stroke_px = stroke_px;
    layer.opacity = (1.0 - bg_trans).clamp(0.0, 1.0);
    layer.visible = visible;
    layer.active = active;
    layer.clip_children = clip_children;
    layer.rot_deg = rot_deg;
    layer.font_px = font_px;
    layer.asset_id = asset_id;
    layer.roblox_path = Some(rpath.clone());
    layer.parent_id = parent_layer_id.map(|s| s.to_string());
    layer.scroll = if cls == "ScrollingFrame" { "y".into() } else { String::new() };
    layer.layout_kind = layout_kind;
    layer.layout_pad = layout_pad;
    layer.layout_gap = layout_gap;
    layer.aspect_ratio = aspect_ratio;

    paths.push(rpath.clone());
    let my_id = layer.id.clone();
    layers.push(layer);

    for c in &node.children {
        convert_tree_to_layers(c, (x, y, w, h), &rpath, Some(&my_id), layers, paths);
    }
}

/// Emit round-trip UI Micro-DSL preserving `rpath`, `display_order`, `peer_gui`, gradients, radii, scroll & padding.
pub fn spec_to_uidsl(spec: &UiGridSpec) -> String {
    let (cw, ch) = super::compute_ui_dimensions(spec);
    let mut out = format!("canvas {} {} title=\"{}\"\n", cw, ch, spec.title.replace('"', "\\\""));
    if !spec.layout_mode.is_empty() {
        out.push_str(&format!("mode {}\n", spec.layout_mode));
    }
    if let Some(d_ord) = spec.display_order() {
        out.push_str(&format!("display_order {}\n", d_ord));
    }
    for (pname, pord) in spec.peer_guis() {
        out.push_str(&format!("peer_gui \"{}\" order={}\n", pname.replace('"', "\\\""), pord));
    }
    for l in &spec.layers {
        let mut line = format!("{} {} rect={},{},{},{}", l.kind, l.id, l.x, l.y, l.w, l.h);
        if !l.bg_top.is_empty() {
            if !l.bg_bot.is_empty() && !l.bg_bot.eq_ignore_ascii_case(&l.bg_top) {
                line.push_str(&format!(" bg={},{}", l.bg_top, l.bg_bot));
            } else {
                line.push_str(&format!(" bg={}", l.bg_top));
            }
        }
        if !l.fg.is_empty() && !l.text.is_empty() {
            line.push_str(&format!(" fg={}", l.fg));
        }
        if !l.text.is_empty() {
            line.push_str(&format!(" text=\"{}\"", l.text.replace('"', "\\\"")));
        }
        if !l.border.is_empty() {
            line.push_str(&format!(" border={}", l.border));
        }
        if l.radius_px > 0 { line.push_str(&format!(" radius={}", l.radius_px)); }
        if l.stroke_px > 0 { line.push_str(&format!(" stroke={}", l.stroke_px)); }
        if (l.opacity - 1.0).abs() > 0.02 { line.push_str(&format!(" opacity={:.2}", l.opacity)); }
        if !l.scroll.is_empty() { line.push_str(&format!(" scroll={}", l.scroll)); }
        if l.layout_pad > 0 { line.push_str(&format!(" pad={}", l.layout_pad)); }
        if l.layout_gap > 0 { line.push_str(&format!(" gap={}", l.layout_gap)); }
        if !l.layout_kind.is_empty() { line.push_str(&format!(" layout={}", l.layout_kind)); }
        if l.clip_children { line.push_str(" clip=1"); }
        if let Some(a) = l.active { line.push_str(&format!(" active={}", a)); }
        if let Some(ref aid) = l.asset_id { line.push_str(&format!(" asset=\"{}\"", aid)); }
        if let Some(ref rp) = l.roblox_path { line.push_str(&format!(" rpath=\"{}\"", rp)); }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Import an existing Studio/Polaris UI tree (JSON, `.rbxmx`, or `.luau`) into a round-trip `UiGridSpec` + Micro-DSL.
pub fn import_roblox_ui(
    source: &str,
    format_hint: Option<&str>,
    target_gui: Option<&str>,
    canvas_w: u32,
    canvas_h: u32,
) -> Result<UiImportResult, String> {
    let trimmed = source.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("ui_import source is empty".into());
    }
    let fmt = format_hint
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                "json".into()
            } else if trimmed.starts_with('<') {
                "rbxmx".into()
            } else {
                "luau".into()
            }
        });

    let roots: Vec<RawNode> = match fmt.as_str() {
        "json" => {
            let val: Value = serde_json::from_str(trimmed).map_err(|e| format!("Invalid UI tree JSON: {}", e))?;
            if let Some(arr) = val.as_array() {
                arr.iter().map(raw_node_from_json).collect()
            } else if let Some(inner) = val.get("tree").or_else(|| val.get("root")).or_else(|| val.get("gui")) {
                if let Some(arr) = inner.as_array() {
                    arr.iter().map(raw_node_from_json).collect()
                } else {
                    vec![raw_node_from_json(inner)]
                }
            } else {
                vec![raw_node_from_json(&val)]
            }
        }
        "rbxmx" | "rbxlx" | "xml" => parse_rbxmx_nodes(trimmed),
        "luau" | "lua" => parse_luau_nodes(trimmed),
        other => return Err(format!("Unsupported ui_import format '{}' (use json|rbxmx|luau)", other)),
    };

    if roots.is_empty() {
        return Err("ui_import found 0 UI nodes in source".into());
    }

    // Collect ScreenGui roots (including children of StarterGui/PlayerGui wrapper if present)
    let mut gui_roots: Vec<&RawNode> = Vec::new();
    for r in &roots {
        if matches!(r.class_name.as_str(), "StarterGui" | "PlayerGui" | "Folder" | "DataModel") {
            for c in &r.children {
                gui_roots.push(c);
            }
        } else {
            gui_roots.push(r);
        }
    }
    if gui_roots.is_empty() {
        gui_roots.extend(roots.iter());
    }

    // Select target ScreenGui (or first ScreenGui / root) and record sibling ScreenGuis' DisplayOrder as peers!
    let selected_idx = target_gui
        .and_then(|want| gui_roots.iter().position(|n| n.name.eq_ignore_ascii_case(want)))
        .or_else(|| gui_roots.iter().position(|n| n.class_name == "ScreenGui"))
        .unwrap_or(0);
    let primary = gui_roots[selected_idx];

    let mut peer_guis: Vec<(String, i32)> = Vec::new();
    for (i, g) in gui_roots.iter().enumerate() {
        if i == selected_idx { continue; }
        if g.class_name == "ScreenGui" {
            let ord = g.props.get("DisplayOrder").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            peer_guis.push((g.name.clone(), ord));
        }
    }

    let cw = canvas_w.clamp(320, 3840);
    let ch = canvas_h.clamp(240, 2160);
    let mut spec = build_ui_from_dsl("").0;
    spec.title = primary.name.clone();
    spec.canvas_w = Some(cw);
    spec.canvas_h = Some(ch);
    spec.layout_mode = "hud_fullscreen".into();

    let display_order = primary.props.get("DisplayOrder").and_then(|v| v.as_i64()).map(|n| n as i32);
    if let Some(ord) = display_order {
        spec.set_display_order(ord);
    }
    for (pname, pord) in &peer_guis {
        spec.add_peer_gui(pname, *pord);
    }

    let mut paths = Vec::new();
    let base_rect = (0.0f32, 0.0f32, cw as f32, ch as f32);
    if primary.class_name == "ScreenGui" {
        for c in &primary.children {
            convert_tree_to_layers(c, base_rect, "", None, &mut spec.layers, &mut paths);
        }
    } else {
        convert_tree_to_layers(primary, base_rect, "", None, &mut spec.layers, &mut paths);
    }

    let node_count = spec.layers.len();
    let dsl = spec_to_uidsl(&spec);
    Ok(UiImportResult {
        spec,
        dsl,
        screen_gui_name: primary.name.clone(),
        display_order,
        peer_guis,
        node_count,
        paths,
    })
}
