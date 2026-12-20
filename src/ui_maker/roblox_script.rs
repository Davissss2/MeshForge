// MeshForge -> Roblox Scale-Only Front-Page UI Compiler
// 100% Scale-only (Offset = 0), AnchorPoint = (0.5, 0.5), UIStroke ScaledSize (0.035..0.055),
// Dual Root Mode (mode=hud vs mode=modal), Cozy/Cartoon Double-Layer Finish (DropShadow + InnerBevel),
// External PNG/AssetId support, In-Place Patch/Restyle Mode & Polaris --!strict Module output.

use serde::Serialize;
use std::collections::HashMap;

use crate::textures::hex_to_rgb_f32;
use super::engine_export::grid_start_y;
use super::roblox_runtime::build_ui_animator_luau_ex;
pub(super) use super::roblox_layers::{
    build_rpath_rect_map, build_spatial_tree, emit_luau_node, normalize_rpath, resolve_rpath_parent_rect,
};
pub use super::roblox_layers::{analyze_roblox_transform, collect_spec_asset_map};
use super::types::{UiGridSpec, UiLayer};

pub use super::roblox_runtime::build_roblox_studio_plugin_luau;

#[derive(Clone, Debug)]
pub struct RobloxUiExportOptions {
    pub layout_mode: Option<String>, // "hud" | "modal" | "prompt" | "surface_gui" | "view_module" | None
    pub patch_mode: bool,            // true -> restyle existing ScreenGui in-place without destroying paths
    pub patch_kind: Option<String>,  // None | Some("restyle") | Some("component") | Some("merge")
    pub component: Option<String>,   // target component/sub-panel ID for patch_mode="component"
    pub patch_target: Option<String>,// override ScreenGui name
    pub polaris_module: bool,        // true -> emit --!strict ModuleScript ready for `polaris push`
    pub view_module: bool,           // true -> emit lightweight HUDView.luau returning { Gui, Root, Refs, Destroy }
    pub surface_face: Option<String>,// SurfaceGui NormalId: Front|Back|Left|Right|Top|Bottom
    pub compact: bool,               // true -> compact single-row ProximityPrompt
    pub embed_animator: bool,        // false -> omit embedded UIAnimator LocalScript (avoids keybind G clash)
    pub initial_visible: Option<bool>, // Some(false) -> emit Visible = false on root/modal container
    pub theme_module: Option<String>,  // e.g. Some("UIStyle") -> reference shared Luau palette instead of repeated Color3
    pub fullscreen_modal: bool,        // true -> mode=modal exports RootCanvas at Size=(1, 1) without UICorner
    pub canvas_scale: Option<f32>,     // optional explicit canvas scale (1.0 -> full screen Size=(1, 1) without UICorner)
    pub rasterize_shapes: bool,        // true -> also rasterize chamfered `cut=N` shapes to PNG (vector `path` always rasterizes)
}

impl Default for RobloxUiExportOptions {
    fn default() -> Self {
        Self {
            layout_mode: None,
            patch_mode: false,
            patch_kind: None,
            component: None,
            patch_target: None,
            polaris_module: false,
            view_module: false,
            surface_face: None,
            compact: false,
            embed_animator: true,
            initial_visible: None,
            theme_module: None,
            fullscreen_modal: false,
            canvas_scale: None,
            rasterize_shapes: false,
        }
    }
}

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
pub(super) struct TreeNode {
    pub layer_idx: usize,
    pub children: Vec<usize>,
    pub depth: usize,
    pub is_scroll: bool,
}

pub(super) fn luau_str(s: &str) -> String {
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

pub(super) fn luau_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("Color3.fromRGB({}, {}, {})", (r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}

pub(super) fn safe_ident(s: &str, idx: usize) -> String {
    let clean: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if clean.is_empty() {
        format!("Layer_{}", idx + 1)
    } else if clean.as_bytes()[0].is_ascii_digit() {
        format!("_{}", clean)
    } else {
        clean
    }
}

pub(super) fn pascal_ref_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut cap_next = true;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            if cap_next {
                out.push(ch.to_ascii_uppercase());
                cap_next = false;
            } else {
                out.push(ch);
            }
        } else {
            cap_next = true;
        }
    }
    if out.is_empty() || out.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        format!("Node{}", out)
    } else {
        out
    }
}

pub(super) fn clean_comment(s: &str) -> String {
    s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

pub(super) fn is_modal_spec(spec: &UiGridSpec, mode_override: Option<&str>) -> bool {
    let m = mode_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&spec.layout_mode)
        .to_lowercase();
    if m == "hud" || m == "hud_fullscreen" || m == "fullscreen" {
        return false;
    }
    if m == "modal" || m == "modal_centered" || m == "window" {
        return true;
    }
    let t = spec.title.to_lowercase();
    !(t.contains("hud") && !t.contains("shop") && !t.contains("store") && !t.contains("armory"))
}

pub(super) fn layer_corner_scale(l: &UiLayer) -> f32 {
    if matches!(l.kind.as_str(), "toggle" | "slider" | "minimap" | "skill_node" | "radial") {
        return 0.5;
    }
    if l.radius_px >= 99 {
        return 0.5;
    }
    let min_dim = l.w.min(l.h).max(16) as f32;
    let rad = if l.radius_px > 0 { l.radius_px as f32 } else { min_dim * 0.14 };
    (rad / min_dim).clamp(0.04, 0.50)
}

pub(super) fn layer_stroke_scale(l: &UiLayer) -> f32 {
    if l.stroke_none {
        return 0.0;
    }
    let px = if l.stroke_px > 0 { l.stroke_px as f32 } else { 2.0 };
    let min_dim = l.w.min(l.h).max(16) as f32;
    (px / min_dim).clamp(0.004, 0.025)
}

pub(super) fn layer_grad_rot_deg(grad_angle: f32) -> i32 {
    if grad_angle < -0.5 {
        90
    } else {
        (90.0 - grad_angle).rem_euclid(360.0).round() as i32
    }
}


pub fn build_asset_ids_luau(asset_map: &HashMap<String, String>) -> String {
    let mut out = String::from("--!strict\n-- Auto-generated by MeshForge Asset Uploader (SHA-256 cached)\n\nlocal AssetIds: { [string]: string } = {\n");
    let mut keys: Vec<&String> = asset_map.keys().collect();
    keys.sort();
    for k in keys {
        if let Some(v) = asset_map.get(k) {
            out.push_str(&format!("\t{} = {},\n", safe_ident(k, 0), luau_str(v)));
        }
    }
    out.push_str("}\n\nreturn table.freeze(AssetIds)\n");
    out
}

/// Parse existing key-value pairs from a `--!strict` `AssetIds.luau` module (`Key = "val"` or `["Key"] = "val"`).
pub fn parse_asset_ids_luau(src: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw_line in src.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("--") || line.starts_with("local ") || line.starts_with("return ") || line == "}" {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else { continue; };
        let lhs = lhs.trim();
        let key = if let Some(inner) = lhs.strip_prefix("[\"").and_then(|s| s.strip_suffix("\"]")) {
            inner.to_string()
        } else if let Some(inner) = lhs.strip_prefix("['").and_then(|s| s.strip_suffix("']")) {
            inner.to_string()
        } else if !lhs.is_empty() && lhs.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            lhs.to_string()
        } else {
            continue;
        };
        let rhs = rhs.trim().trim_end_matches(',').trim_end_matches(';').trim();
        let val = if let Some(inner) = rhs.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            inner.replace("\\\"", "\"").replace("\\\\", "\\")
        } else if let Some(inner) = rhs.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            inner.to_string()
        } else {
            continue;
        };
        if !key.is_empty() && !val.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

/// Safely merge `updates` into an existing `AssetIds.luau` without clobbering unrelated game keys.
/// Returns the total merged key count written.
pub fn merge_and_write_asset_ids_luau(
    path: &std::path::Path,
    updates: &HashMap<String, String>,
) -> Result<usize, String> {
    let mut merged = if path.exists() {
        match std::fs::read_to_string(path) {
            Ok(existing) => parse_asset_ids_luau(&existing),
            Err(_) => HashMap::new(),
        }
    } else {
        HashMap::new()
    };
    for (k, v) in updates {
        if !k.trim().is_empty() && !v.trim().is_empty() {
            merged.insert(safe_ident(k, 0), v.clone());
        }
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed creating {:?}: {}", parent, e))?;
    }
    let code = build_asset_ids_luau(&merged);
    // Atomic write: flush to sibling `.tmp` first, then rename so AssetIds.luau is never half-written
    let tmp_name = format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("AssetIds.luau"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    std::fs::write(&tmp_path, &code).map_err(|e| format!("Failed writing temp {:?}: {}", tmp_path, e))?;
    if std::fs::rename(&tmp_path, path).is_err() {
        // Windows fallback when destination already exists
        std::fs::write(path, &code).map_err(|e| format!("Failed writing {:?}: {}", path, e))?;
        let _ = std::fs::remove_file(&tmp_path);
    }
    Ok(merged.len())
}

pub fn build_roblox_import_luau(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    build_roblox_import_luau_ex(spec, sheet_w, sheet_h, &HashMap::new(), &RobloxUiExportOptions::default())
}

pub fn build_roblox_import_luau_with_assets(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
) -> String {
    build_roblox_import_luau_ex(spec, sheet_w, sheet_h, asset_map, &RobloxUiExportOptions::default())
}

pub fn build_roblox_import_luau_with_options(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    build_roblox_import_luau_ex(spec, sheet_w, sheet_h, asset_map, opts)
}

pub fn build_roblox_import_luau_ex(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    let is_component_patch = opts
        .patch_kind
        .as_deref()
        .map(|k| k.eq_ignore_ascii_case("component"))
        .unwrap_or(false)
        || opts.component.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let is_merge_patch = opts
        .patch_kind
        .as_deref()
        .map(|k| k.eq_ignore_ascii_case("merge"))
        .unwrap_or(false);
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let mut component_resolved_name = opts
        .component
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            resolved
                .layers
                .first()
                .map(|l| l.id.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| resolved.title.clone())
        });
    if is_component_patch {
        if let Some(ref comp_q) = opts.component.as_deref().filter(|s| !s.trim().is_empty()) {
            if let Ok((sub_spec, cname)) = super::roblox_patch::extract_component_spec(&resolved, comp_q) {
                resolved = sub_spec;
                component_resolved_name = cname;
            }
        }
    }
    let spec = &resolved;
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let raw_mode = opts.layout_mode.as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&spec.layout_mode)
        .to_lowercase();
    let (base_mode, mode_arg) = raw_mode.split_once(':').unwrap_or((raw_mode.as_str(), ""));
    if matches!(base_mode, "prompt" | "proximity_prompt") && !is_component_patch {
        let mut p_opts = opts.clone();
        if mode_arg == "compact" { p_opts.compact = true; }
        return super::roblox_prod::build_roblox_prompt_luau(spec, &p_opts);
    }
    let is_view_module = !is_component_patch && (opts.view_module || matches!(base_mode, "view_module" | "view"));
    let is_surface = !is_component_patch && matches!(base_mode, "surface_gui" | "surface" | "kds" | "diegetic");
    let surface_face = {
        let raw_f = opts.surface_face.as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| if is_surface && !mode_arg.is_empty() { Some(mode_arg) } else { None })
            .unwrap_or("Front");
        match raw_f.trim().to_lowercase().as_str() {
            "back" => "Back",
            "left" => "Left",
            "right" => "Right",
            "top" => "Top",
            "bottom" => "Bottom",
            _ => "Front",
        }
    };
    let is_modal = if is_surface || is_component_patch {
        false
    } else {
        is_modal_spec(spec, if is_view_module && matches!(base_mode, "view_module" | "view") { None } else { opts.layout_mode.as_deref() })
    };
    let (nodes, mut roots, stats) = build_spatial_tree(&spec.layers);
    let rpath_rects = build_rpath_rect_map(&spec.layers);
    let merged_assets = collect_spec_asset_map(spec, asset_map);
    // Emit shallower rpath ancestors before deeper children so parent frames exist first
    roots.sort_by_key(|&ri| {
        spec.layers[nodes[ri].layer_idx]
            .roblox_path
            .as_deref()
            .map(|p| normalize_rpath(p).split('.').count())
            .unwrap_or(0)
    });
    let (font_url, font_weight) = spec.theme.roblox_font_face();
    let gui_name = opts.patch_target.as_deref().filter(|s| !s.is_empty()).unwrap_or(&spec.title);
    let mut out = String::with_capacity(12000);

    // Pre-generate node body so we can tree-shake unused helper functions!
    let mut body = String::with_capacity(6000);
    if !spec.cards.is_empty() {
        let pad = spec.padding.clamp(6, 48) as f32;
        let gap = spec.gap.clamp(2, 32) as f32;
        let gy0 = grid_start_y(spec) as f32;
        let cols = spec.cols.clamp(1, 12);
        let foot_h = if spec.footer.is_some() { 96.0 + gap } else { 0.0 };
        let grid_h = (sh - gy0 - pad - foot_h).max(120.0);
        let cell_xs = (1.0 / cols as f32) - 0.015;
        let gw = (sw - pad * 2.0) / sw;
        let gh = grid_h / sh;
        let gcx = (pad / sw) + gw * 0.5;
        let gcy = (gy0 / sh) + gh * 0.5;
        body.push_str(&format!(
            "do\n  local grid = makeEl(\"ScrollingFrame\", \"CardGrid\", root, {:.5}, {:.5}, {:.5}, {:.5}, 5, true)\n  grid.BackgroundTransparency = 1; grid.CanvasSize = UDim2.fromScale(0, 0); grid.AutomaticCanvasSize = Enum.AutomaticSize.Y; grid.ScrollBarThickness = 6\n  local gl = grid:FindFirstChildOfClass(\"UIGridLayout\") or Instance.new(\"UIGridLayout\", grid)\n  gl.SortOrder = Enum.SortOrder.LayoutOrder; gl.CellSize = UDim2.fromScale({:.4}, {:.4}); gl.CellPadding = UDim2.fromScale(0.012, 0.018)\n",
            gcx, gcy, gw, gh, cell_xs.max(0.10), (spec.cell_h as f32 / grid_h).clamp(0.18, 0.96),
        ));
        for (idx, card) in spec.cards.iter().enumerate() {
            let brd = card.rarity.as_deref().unwrap_or(spec.theme.harmonic_stroke_hex());
            let pkey = card.preset.as_deref().unwrap_or("");
            let live_rbx = merged_assets.get(pkey).map(|s| s.as_str()).unwrap_or("");
            body.push_str(&format!(
                "  do\n    local c = makeEl(\"Frame\", \"card_{:02}\", grid, 0.5, 0.5, 1, 1, 6, false); c.LayoutOrder = {}\n    c.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(c, 0.12); addStroke(c, {}, 0.012, Enum.ApplyStrokeMode.Border); addGrad(c, {}, {}, false); addInnerBevel(c, 0.12)\n    mkImg(\"Icon\", c, 0.5, 0.52, 0.80, 0.74, 7, {}, {}, nil, \"\")\n    mkLabel(\"Badge\", c, 0.5, 0.14, 0.86, 0.22, 8, {}, {}, {}, Enum.TextXAlignment.Left, nil)\n  end\n",
                idx + 1, idx + 1, luau_c3(brd, "#2c150b"),
                luau_c3(&spec.theme.card_bg_top, "#fff6e5"), luau_c3(&spec.theme.card_bg_bot, "#f3dec0"),
                luau_str(pkey), luau_str(live_rbx), luau_str(&card.badge),
                luau_c3(&spec.theme.badge_fg, "#3a1c0e"), luau_c3(spec.theme.harmonic_stroke_hex(), "#2c150b"),
            ));
        }
        body.push_str("end\n");
    }
    for &ri in &roots {
        emit_luau_node(&mut body, spec, &nodes, ri, "root", "", (0.0, 0.0, sw, sh), &rpath_rects, &merged_assets, "", false, None, opts.rasterize_shapes);
    }
    let theme_palette_header = opts
        .theme_module
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|tm| super::ui_import_tree::apply_theme_module_palette(&mut body, spec, tm))
        .unwrap_or_default();

    // Tree-shaking: compute transitive helper usage
    let need_mk_btn = body.contains("mkBtn(");
    let need_mk_txt = body.contains("mkTxt(");
    let need_mk_img = body.contains("mkImg(");
    let need_mk_bar = body.contains("mkBar(");
    let need_watermark = body.contains("addWatermark(");
    let need_attach_art = body.contains("attachArt(") || need_mk_txt;
    let need_mk_label = body.contains("mkLabel(") || need_mk_btn || need_mk_bar || need_mk_txt;
    let need_drop_shadow = body.contains("addDropShadow(") || need_mk_btn;
    let need_inner_bevel = body.contains("addInnerBevel(") || need_mk_btn || need_mk_bar;
    let need_grad = body.contains("addGrad(") || need_mk_btn || need_mk_txt;
    let need_pad = body.contains("addPad(");
    let need_text_limit = body.contains("addTextLimit(") || need_mk_label || need_mk_txt;
    let need_text_stroke = body.contains("addTextStroke(") || need_mk_label || need_mk_txt;
    let need_stroke = body.contains("addStroke(") || need_text_stroke || need_mk_btn || need_mk_txt || need_mk_bar;
    let need_corner = body.contains("addCorner(") || need_drop_shadow || need_inner_bevel || need_mk_btn || need_mk_txt || need_mk_bar;
    let need_resolve_img = !merged_assets.is_empty() || body.contains("resolveImg(") || need_attach_art || need_watermark || need_mk_btn || need_mk_img;
    let need_resolve_parent = body.contains("resolveParent(");

    let mut helpers = String::with_capacity(4096);
    if need_resolve_parent {
        helpers.push_str(
            r#"local function resolveParent(rootGui: Instance, fallback: Instance, dottedPath: string): Instance
    local segs = string.split(string.gsub(dottedPath, "/", "."), ".")
    if #segs <= 1 then return fallback end
    local cur: Instance = rootGui
    for i = 1, #segs - 1 do
        local nextNode = cur:FindFirstChild(segs[i])
        if not nextNode then
            local f = Instance.new("Frame")
            f.Name = segs[i]; f.AnchorPoint = Vector2.new(0.5, 0.5); f.Position = UDim2.fromScale(0.5, 0.5)
            f.Size = UDim2.fromScale(1, 1); f.BackgroundTransparency = 1; f.Active = false; f.BorderSizePixel = 0
            f:SetAttribute("_MFPlaceholder", true); f.Parent = cur
            nextNode = f
        end
        cur = nextNode
    end
    return cur
end
"#,
        );
    }
    if need_resolve_img {
        helpers.push_str(
            r#"local _imgCache: { [string]: string } = {}
local function resolveImg(raw: string?): string
    if not raw or raw == "" then return "" end
    if _imgCache[raw] then return _imgCache[raw] end
    if string.sub(raw, 1, 6) == "decal:" then
        local id = tonumber(string.sub(raw, 7))
        if id then
            local ok, m = pcall(function() return InsertService:LoadAsset(id) end)
            if ok and m then
                local d = m:FindFirstChildOfClass("Decal") or m:FindFirstChildWhichIsA("Decal", true)
                local tex = d and d.Texture or ""
                m:Destroy()
                _imgCache[raw] = tex
                return tex
            end
        end
        return ""
    end
    if string.match(raw, "^%d+$") then
        local u = "rbxassetid://" .. raw; _imgCache[raw] = u; return u
    end
    _imgCache[raw] = raw
    return raw
end
"#,
        );
    }
    if need_corner {
        helpers.push_str(
            r#"local function addCorner(parent: Instance, rScale: number)
    local c = parent:FindFirstChildOfClass("UICorner") or Instance.new("UICorner", parent)
    c.CornerRadius = UDim.new(math.clamp(rScale or 0.14, 0, 0.5), 0)
end
"#,
        );
    }
    if need_stroke {
        helpers.push_str(
            r#"local function addStroke(parent: Instance, col: Color3, thickScale: number, mode: Enum.ApplyStrokeMode?)
    if not thickScale or thickScale <= 0 then return nil end
    local strokeName = if mode == Enum.ApplyStrokeMode.Contextual then "TextStroke" else "BorderStroke"
    local s = parent:FindFirstChild(strokeName) or parent:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
    s.Name = strokeName; s.Parent = parent
    local maxTh = if mode == Enum.ApplyStrokeMode.Contextual then 0.08 else 0.025
    s.Color = col; s.Thickness = math.clamp(thickScale, 0.004, maxTh)
    s.LineJoinMode = Enum.LineJoinMode.Round
    pcall(function() s.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
    if mode then s.ApplyStrokeMode = mode end
    return s
end
"#,
        );
    }
    if need_text_stroke {
        helpers.push_str(
            r#"local function colorLuma(c: Color3): number
    return 0.299 * c.R + 0.587 * c.G + 0.114 * c.B
end
local function addTextStroke(parent: Instance, fg: Color3, col: Color3, thickScale: number)
    if colorLuma(fg) < 0.35 then
        local ex = parent:FindFirstChild("TextStroke")
        if ex and ex:IsA("UIStroke") then ex.Transparency = 0.85 end
        return
    end
    addStroke(parent, col, thickScale, Enum.ApplyStrokeMode.Contextual)
end
"#,
        );
    }
    if need_pad {
        helpers.push_str(
            r#"local function addPad(parent: Instance, pxScale: number, pyScale: number)
    local p = parent:FindFirstChildOfClass("UIPadding") or Instance.new("UIPadding", parent)
    p.PaddingLeft = UDim.new(pxScale, 0); p.PaddingRight = UDim.new(pxScale, 0)
    p.PaddingTop = UDim.new(pyScale, 0); p.PaddingBottom = UDim.new(pyScale, 0)
end
"#,
        );
    }
    if need_text_limit {
        helpers.push_str(
            r#"local function addTextLimit(parent: Instance, minSz: number, maxSz: number)
    local lim = parent:FindFirstChildOfClass("UITextSizeConstraint") or Instance.new("UITextSizeConstraint", parent)
    lim.MinTextSize = minSz; lim.MaxTextSize = maxSz
end
"#,
        );
    }
    if need_grad {
        helpers.push_str(
            r#"local function addGrad(parent: Instance, topCol: Color3, botCol: Color3, isRainbow: boolean, rotDeg: number?)
    local target: Instance = parent
    -- Roblox multiplies TextColor3 by a TextButton's direct UIGradient: isolate onto BgFill if Text is non-empty.
    if parent:IsA("TextButton") and parent.Text ~= "" then
        local bg = parent:FindFirstChild("BgFill")
        if not bg then
            local f = Instance.new("Frame")
            f.Name = "BgFill"; f.AnchorPoint = Vector2.new(0.5, 0.5); f.Position = UDim2.fromScale(0.5, 0.5)
            f.Size = UDim2.fromScale(1, 1); f.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            f.BorderSizePixel = 0; f.Active = false; f.ZIndex = math.max(1, parent.ZIndex); f.Parent = parent
            local pc = parent:FindFirstChildOfClass("UICorner")
            if pc then pc:Clone().Parent = f end
            parent.BackgroundTransparency = 1
            bg = f
        end
        target = bg
    end
    local g = target:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient", target)
    if isRainbow then
        g.Rotation = 15
        g.Color = ColorSequence.new({
            ColorSequenceKeypoint.new(0.0, Color3.fromRGB(255, 64, 129)),
            ColorSequenceKeypoint.new(0.33, Color3.fromRGB(255, 214, 64)),
            ColorSequenceKeypoint.new(0.66, Color3.fromRGB(56, 232, 128)),
            ColorSequenceKeypoint.new(1.0, Color3.fromRGB(56, 189, 248)),
        })
    else
        g.Rotation = rotDeg or 90; g.Color = ColorSequence.new(topCol, botCol)
    end
end
"#,
        );
    }
    if need_inner_bevel {
        helpers.push_str(
            r#"local function addInnerBevel(parent: GuiObject, rScale: number)
    if parent:IsA("ScrollingFrame") or parent:FindFirstChildOfClass("UIListLayout") or parent:FindFirstChildOfClass("UIGridLayout") then return end
    local bv = findOrNew("Frame", "InnerBevel", parent)
    bv.AnchorPoint = Vector2.new(0.5, 0.5); bv.Position = UDim2.fromScale(0.5, 0.5)
    bv.Size = UDim2.fromScale(0.96, 0.94); bv.BackgroundTransparency = 1
    bv.BorderSizePixel = 0; bv.Active = false; bv.ZIndex = parent.ZIndex + 1
    addCorner(bv, math.max(0.03, (rScale or 0.14) * 0.85))
    local st = bv:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke", bv)
    st.Color = Color3.fromRGB(255, 255, 255); st.Thickness = 0.006; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    pcall(function() st.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
    local g = st:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient", st)
    g.Rotation = 90
    g.Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 0.25), NumberSequenceKeypoint.new(0.45, 0.82), NumberSequenceKeypoint.new(1, 1) })
end
"#,
        );
    }
    if need_drop_shadow {
        helpers.push_str(
            r#"local function addDropShadow(name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, rScale: number, col: Color3)
    if parent:IsA("ScrollingFrame") or parent:FindFirstChildOfClass("UIListLayout") or parent:FindFirstChildOfClass("UIGridLayout") then return end
    local sh = findOrNew("Frame", name, parent)
    sh.AnchorPoint = Vector2.new(0.5, 0.5); sh.Position = UDim2.fromScale(cx, cy + math.min(0.018, h * 0.06))
    sh.Size = UDim2.fromScale(w, h); sh.BackgroundColor3 = col; sh.BackgroundTransparency = 0.12
    sh.BorderSizePixel = 0; sh.Active = false; sh.ZIndex = math.max(1, z)
    addCorner(sh, rScale)
end
"#,
        );
    }
    helpers.push_str(
        r#"local function makeEl(cls: string, name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, active: boolean): any
    local el = findOrNew(cls, name, parent)
    el.AnchorPoint = Vector2.new(0.5, 0.5); el.Position = UDim2.fromScale(cx, cy)
    el.Size = UDim2.fromScale(w, h); el.BorderSizePixel = 0; el.ZIndex = z
    pcall(function() el.Active = active end)
    return el
end
"#,
    );
    if need_attach_art {
        helpers.push_str(
            r#"local function attachArt(parent: GuiObject, rawUrl: string, z: number, slice: Rect?)
    local u = resolveImg(rawUrl)
    if u == "" then return end
    local im = makeEl("ImageLabel", "Art", parent, 0.5, 0.5, 1, 1, z, false)
    im.BackgroundTransparency = 1; im.Image = u
    if slice then im.ScaleType = Enum.ScaleType.Slice; im.SliceCenter = slice else im.ScaleType = Enum.ScaleType.Fit end
end
"#,
        );
    }
    if need_watermark {
        helpers.push_str(
            r#"local function addWatermark(parent: GuiObject, name: string, rawUrl: string, z: number)
    local u = resolveImg(rawUrl)
    if u == "" then return end
    local wm = makeEl("ImageLabel", name, parent, 0.14, 0.72, 0.30, 0.78, z, false)
    wm.BackgroundTransparency = 1; wm.ScaleType = Enum.ScaleType.Fit; wm.Image = u
    wm.ImageTransparency = 0.52; wm.ImageColor3 = Color3.fromRGB(15, 15, 25); wm.Rotation = -12
    local ar = wm:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint", wm)
    ar.AspectRatio = 1
end
"#,
        );
    }
    if need_mk_label {
        helpers.push_str(
            r#"local function mkLabel(name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, txt: string, fg: Color3, sc: Color3, al: Enum.TextXAlignment, fontPx: number?)
    local l = makeEl("TextLabel", name, parent, cx, cy, w, h, z, false)
    l.BackgroundTransparency = 1; l.Text = txt; l.FontFace = THEME_FONT; l.TextColor3 = fg; l.TextXAlignment = al
    if string.find(txt, "<font ", 1, true) then l.RichText = true end
    l.TextScaled = true; addTextLimit(l, 8, if fontPx and fontPx > 0 then math.clamp(fontPx, 8, 96) else 48)
    addTextStroke(l, fg, sc, 0.04)
    return l
end
"#,
        );
    }
    if need_mk_btn {
        helpers.push_str(
            r#"local function mkBtn(nm, p, cx, cy, w, h, z, txt, c1, c2, brd, shc, rad, st, rb, an, img, fg, fontPx, grot)
    addDropShadow(nm .. "_Shadow", p, cx, cy, w, h, z - 1, rad, shc)
    local b = makeEl("TextButton", nm, p, cx, cy, w, h, z, true)
    b.BackgroundTransparency = 1; b.AutoButtonColor = false; b.ClipsDescendants = true; b.Text = ""; b.FontFace = THEME_FONT
    addCorner(b, rad); addStroke(b, brd, st, Enum.ApplyStrokeMode.Border); addInnerBevel(b, rad)
    local bg = Instance.new("Frame")
    bg.Name = "BgFill"; bg.AnchorPoint = Vector2.new(0.5, 0.5); bg.Position = UDim2.fromScale(0.5, 0.5)
    bg.Size = UDim2.fromScale(1, 1); bg.BackgroundColor3 = Color3.fromRGB(255, 255, 255); bg.BorderSizePixel = 0
    bg.ZIndex = z; bg.Active = false; bg.Parent = b
    addCorner(bg, rad); addGrad(bg, c1, c2, rb, grot)
    local txtCol = fg or Color3.fromRGB(255, 255, 255)
    local u = resolveImg(img)
    if u ~= "" then
        local ic = makeEl("ImageLabel", "Icon", b, 0.22, 0.5, 0.30, 0.72, z + 2, false)
        ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit; ic.Image = u
        Instance.new("UIAspectRatioConstraint", ic).AspectRatio = 1
        mkLabel("Label", b, 0.64, 0.5, 0.58, 0.70, z + 2, txt, txtCol, brd, Enum.TextXAlignment.Center, fontPx)
    else
        mkLabel("Label", b, 0.5, 0.5, 0.86, 0.72, z + 2, txt, txtCol, brd, Enum.TextXAlignment.Center, fontPx)
    end
    if an ~= "" then b:SetAttribute("Anim", an) end
    return b
end
"#,
        );
    }
    if need_mk_txt {
        helpers.push_str(
            r#"local function mkTxt(nm, p, cx, cy, w, h, z, txt, fg, outc, al, isB, c1, c2, rad, st, an, img, fontPx, grot)
    if isB then
        local box = makeEl("Frame", nm, p, cx, cy, w, h, z, false)
        box.BackgroundTransparency = 1; box.ClipsDescendants = true
        addCorner(box, rad); addStroke(box, outc, st, Enum.ApplyStrokeMode.Border)
        local bg = Instance.new("Frame")
        bg.Name = "BgFill"; bg.AnchorPoint = Vector2.new(0.5, 0.5); bg.Position = UDim2.fromScale(0.5, 0.5)
        bg.Size = UDim2.fromScale(1, 1); bg.BackgroundColor3 = Color3.fromRGB(255, 255, 255); bg.BorderSizePixel = 0
        bg.ZIndex = z; bg.Active = false; bg.Parent = box
        addCorner(bg, rad); addGrad(bg, c1, c2, false, grot)
        if resolveImg(img) ~= "" then attachArt(box, img, z + 1, nil) end
        mkLabel("Label", box, 0.5, 0.5, 0.88, 0.80, z + 2, txt, fg, outc, al, fontPx)
        if an ~= "" then box:SetAttribute("Anim", an) end
        return box
    end
    local t = makeEl("TextLabel", nm, p, cx, cy, w, h, z, false)
    t.BackgroundTransparency = 1; t.Text = txt; t.FontFace = THEME_FONT; t.TextColor3 = fg; t.TextXAlignment = al
    if string.find(txt, "<font ", 1, true) then t.RichText = true end
    t.TextScaled = true; addTextLimit(t, 8, if fontPx and fontPx > 0 then math.clamp(fontPx, 8, 96) else 52)
    addTextStroke(t, fg, outc, 0.04)
    if resolveImg(img) ~= "" then attachArt(t, img, z + 1, nil) end
    if an ~= "" then t:SetAttribute("Anim", an) end
    return t
end
"#,
        );
    }
    if need_mk_img {
        helpers.push_str(
            r#"local function mkImg(nm, p, cx, cy, w, h, z, pr, rawUrl, slice, an)
    local im = makeEl("ImageLabel", nm, p, cx, cy, w, h, z, false)
    im.BackgroundTransparency = 1; im:SetAttribute("MeshForgePreset", pr)
    local u = resolveImg(rawUrl)
    im.Image = u
    if slice then
        im.ScaleType = Enum.ScaleType.Slice; im.SliceCenter = slice
    else
        im.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", im).AspectRatio = 1
    end
    if an ~= "" then im:SetAttribute("Anim", an) end
    return im
end
"#,
        );
    }
    if need_mk_bar {
        helpers.push_str(
            r#"local function mkBar(nm, p, cx, cy, w, h, z, pct, acc, brd, rad, st, txt, fg, fontPx)
    local b = makeEl("Frame", nm, p, cx, cy, w, h, z, false)
    b.BackgroundColor3 = Color3.fromRGB(32, 22, 18); b.ClipsDescendants = true; b:SetAttribute("MFKind", "bar"); b:SetAttribute("Value", pct)
    addCorner(b, rad); addStroke(b, brd, st, Enum.ApplyStrokeMode.Border); addInnerBevel(b, rad)
    local fl = makeEl("Frame", "Fill", b, pct * 0.5, 0.5, pct, 1, z + 1, false)
    fl.BackgroundColor3 = acc; addCorner(fl, rad)
    if txt ~= "" then mkLabel("Label", b, 0.5, 0.5, 0.90, 0.78, z + 2, txt, fg, brd, Enum.TextXAlignment.Center, fontPx) end
    return b
end
"#,
        );
    }

    if is_component_patch {
        let single_root_name = if roots.len() == 1 {
            let l = &spec.layers[nodes[roots[0]].layer_idx];
            Some(safe_ident(&l.id, nodes[roots[0]].layer_idx))
        } else {
            None
        };
        let eff_helpers = if theme_palette_header.is_empty() {
            helpers.clone()
        } else {
            format!("{}\n{}", theme_palette_header, helpers)
        };
        return super::roblox_patch::build_roblox_component_patch_luau(
            spec,
            sheet_w,
            sheet_h,
            &component_resolved_name,
            font_url,
            font_weight,
            &merged_assets,
            need_resolve_img,
            &eff_helpers,
            &body,
            single_root_name.as_deref(),
            opts.initial_visible,
        );
    }

    let gui_class = if is_surface { "SurfaceGui" } else { "ScreenGui" };
    if is_view_module {
        let mut ref_names: Vec<String> = Vec::new();
        for l in &spec.layers {
            if !l.visible || l.id.is_empty() { continue; }
            let pk = pascal_ref_key(&l.id);
            if !ref_names.contains(&pk) {
                ref_names.push(pk);
            }
        }
        let ref_doc = if ref_names.is_empty() { "Root".to_string() } else { ref_names.join(", ") };
        if is_surface {
            out.push_str(&format!(
                "--!strict\n-- MeshForge Lightweight View Module (SurfaceGui, 100% Scale-only, Offset = 0)\n-- Refs: {ref_doc}\nexport type ViewHandle = {{\n\tGui: SurfaceGui,\n\tRoot: GuiObject,\n\tRefs: {{ [string]: GuiObject }},\n\tDestroy: () -> (),\n}}\n\nlocal View = {{}}\n\nfunction View.Mount(adorneePart: BasePart?, targetParent: Instance?): ViewHandle\n",
                ref_doc = ref_doc
            ));
        } else {
            out.push_str(&format!(
                "--!strict\n-- MeshForge Lightweight View Module (100% Scale-only, Offset = 0)\n-- Refs: {ref_doc}\nexport type ViewHandle = {{\n\tGui: ScreenGui,\n\tRoot: GuiObject,\n\tRefs: {{ [string]: GuiObject }},\n\tDestroy: () -> (),\n}}\n\nlocal View = {{}}\n\nfunction View.Mount(targetParent: Instance?): ViewHandle\n",
                ref_doc = ref_doc
            ));
        }
    } else if opts.polaris_module {
        if is_surface {
            out.push_str("--!strict\n-- MeshForge Polaris Interactive SurfaceGui Module (PlayerGui + Adornee, 100% Scale-only)\nlocal Builder = {}\n\nfunction Builder.Mount(adorneePart: BasePart?, targetParent: Instance?): SurfaceGui\n");
        } else {
            out.push_str("--!strict\n-- MeshForge Polaris UI Module (100% Scale-only, Offset = 0)\nlocal Builder = {}\n\nfunction Builder.Mount(targetParent: Instance?): ScreenGui\n");
        }
    }

    let mount_setup = if is_surface {
        if opts.polaris_module || is_view_module {
            r#"local Players = game:GetService("Players")
local localPg = Players.LocalPlayer and Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
local ADORNEE_PART: BasePart? = if adorneePart and adorneePart:IsA("BasePart") then adorneePart else nil
local MOUNT_PARENT: Instance = if targetParent and not targetParent:IsA("BasePart") then targetParent else (localPg or StarterGui)"#.to_string()
        } else {
            r#"local Players = game:GetService("Players")
local localPg = Players.LocalPlayer and Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
local ADORNEE_PART: BasePart? = nil
local MOUNT_PARENT: Instance = localPg or StarterGui"#.to_string()
        }
    } else if opts.polaris_module || is_view_module {
        "local MOUNT_PARENT = targetParent or StarterGui".to_string()
    } else {
        "local MOUNT_PARENT = StarterGui".to_string()
    };

    let insert_svc_line = if need_resolve_img {
        "local InsertService = game:GetService(\"InsertService\")\n"
    } else {
        ""
    };

    let edit_waypoint_header = if is_view_module {
        String::new()
    } else {
        r#"local RunService = game:GetService("RunService")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
if RunService:IsEdit() then
    pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Transform") end)
end
"#.to_string()
    };

    out.push_str(&format!(
        r#"-- =====================================================================
-- MeshForge -> Roblox Front-Page UI Compiler (100% Scale-Only, Offset=0)
-- UI: {title} ({w}x{h}) | Mode: {mode_lbl} | Patch: {patch_mode} | Nodes: {tot}
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
{insert_svc}{edit_waypoint_header}
local GUI_NAME = {gui_name}
local PATCH_MODE = {patch_mode}
local THEME_FONT = Font.new({font_url}, {font_weight})
{theme_palette_header}{mount_setup}

local existing = MOUNT_PARENT:FindFirstChild(GUI_NAME)
local gui: {gui_class}
if PATCH_MODE and existing and existing:IsA("{gui_class}") then
    gui = existing
else
    if existing then existing:Destroy() end
    gui = Instance.new("{gui_class}")
    gui.Name = GUI_NAME
    gui.Parent = MOUNT_PARENT
end
gui.ResetOnSpawn = false
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
{gui_extra}
gui:SetAttribute("IsModal", {is_modal})
gui:SetAttribute("LayoutMode", {mode_str})

local function findOrNew(cls: string, name: string, parent: Instance): any
    local ex = parent:FindFirstChild(name)
    if ex and ex:IsA(cls) and (PATCH_MODE or ex:GetAttribute("_MFPlaceholder") == true) then
        ex:SetAttribute("_MFPlaceholder", nil)
        return ex
    end
    local inst = Instance.new(cls)
    inst.Name = name
    inst.Parent = parent
    return inst
end
{helpers}
local root: GuiObject
local backdropGui: ScreenGui? = nil
local modalBackdrop: Frame? = nil
{root_setup}
{asset_attrs}
"#,
        title = clean_comment(&spec.title), w = sheet_w, h = sheet_h,
        mode_lbl = if is_surface { "surface_gui" } else if is_modal { "modal_centered" } else { "hud_fullscreen" },
        mode_str = luau_str(if is_surface { "surface_gui" } else if is_modal { "modal_centered" } else { "hud_fullscreen" }),
        insert_svc = insert_svc_line,
        edit_waypoint_header = edit_waypoint_header,
        gui_class = gui_class,
        theme_palette_header = theme_palette_header,
        mount_setup = mount_setup,
        helpers = helpers,
        gui_extra = if is_surface {
            format!(
                "gui.Face = Enum.NormalId.{face}\ngui.SizingMode = Enum.SurfaceGuiSizingMode.FixedSize\ngui.CanvasSize = Vector2.new({w}, {h})\ngui.LightInfluence = 0.15\ngui.AlwaysOnTop = false\nif ADORNEE_PART then gui.Adornee = ADORNEE_PART end",
                face = surface_face, w = sheet_w, h = sheet_h
            )
        } else {
            let mut s = if base_mode == "fullscreen" {
                "gui.IgnoreGuiInset = true\ngui.ScreenInsets = Enum.ScreenInsets.None".to_string()
            } else {
                "gui.IgnoreGuiInset = false\ngui.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets".to_string()
            };
            if let Some(d_ord) = spec.display_order() {
                s.push_str(&format!("\ngui.DisplayOrder = {}", d_ord));
            }
            s
        },
        patch_mode = if opts.patch_mode || is_merge_patch { "true" } else { "false" },
        tot = stats.total_nodes + spec.cards.len(),
        gui_name = luau_str(gui_name),
        font_url = luau_str(font_url),
        font_weight = font_weight,
        is_modal = if is_modal { "true" } else { "false" },
        root_setup = {
            let init_vis_backdrop = if opts.initial_visible == Some(false) { "; backdrop.Visible = false" } else { "" };
            let init_vis_root = if opts.initial_visible == Some(false) { "; root.Visible = false" } else { "" };
            if is_modal {
                let modal_sz = if let Some(cs) = opts.canvas_scale {
                    if cs >= 0.999 { "1".to_string() } else { format!("{:.4}", cs.clamp(0.2, 1.0)) }
                } else {
                    "1".to_string()
                };
                format!(
                    r#"local bdGuiName = GUI_NAME .. "_Backdrop"
local exBd = MOUNT_PARENT:FindFirstChild(bdGuiName)
local bdGui: ScreenGui
if PATCH_MODE and exBd and exBd:IsA("ScreenGui") then
    bdGui = exBd
else
    if exBd then exBd:Destroy() end
    bdGui = Instance.new("ScreenGui")
    bdGui.Name = bdGuiName
    bdGui.Parent = MOUNT_PARENT
end
bdGui.ResetOnSpawn = false
bdGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
bdGui.IgnoreGuiInset = true
bdGui.ScreenInsets = Enum.ScreenInsets.None
bdGui.DisplayOrder = gui.DisplayOrder - 1
backdropGui = bdGui
local backdrop = makeEl("Frame", "ModalBackdrop", bdGui, 0.5, 0.5, 1, 1, 0, true)
backdrop.BackgroundColor3 = Color3.fromRGB(14, 10, 8); backdrop.BackgroundTransparency = 0.45{init_vis_backdrop}
modalBackdrop = backdrop
root = makeEl("Frame", "RootCanvas", gui, 0.5, 0.5, {modal_sz}, {modal_sz}, 1, false)
root.BackgroundTransparency = 1{init_vis_root}
local ar = root:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint", root)
ar.AspectRatio = {aspect:.4}
local sc = root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)
sc.Scale = 1"#,
                    init_vis_backdrop = init_vis_backdrop,
                    init_vis_root = init_vis_root,
                    modal_sz = modal_sz,
                    aspect = aspect,
                )
            } else {
                format!(
                    "root = makeEl(\"Frame\", \"RootCanvas\", gui, 0.5, 0.5, 1, 1, 1, false)\nroot.BackgroundTransparency = 1{init_vis_root}",
                    init_vis_root = init_vis_root,
                )
            }
        },
        asset_attrs = {
            let mut s = String::new();
            let mut keys: Vec<&String> = merged_assets.keys().collect();
            keys.sort();
            for k in keys {
                if let Some(v) = merged_assets.get(k) {
                    s.push_str(&format!("gui:SetAttribute(\"Asset_{}\", resolveImg({}))\n", safe_ident(k, 0), luau_str(v)));
                }
            }
            s
        },
    ));

    out.push_str(&body);

    if is_view_module {
        out.push_str(
            r#"
local Refs: { [string]: GuiObject } = {}
local _INTERNAL_NAMES: { [string]: boolean } = {
	BgFill = true, ShapeArt = true, DropShadow = true, InnerBevel = true, InnerGloss = true,
	RightClip = true, LeftClip = true, CenterMask = true, ModalBackdrop = true,
	Label = true, Icon = true, Fill = true, Track = true, Knob = true,
	Title = true, Rarity = true, CooldownLabel = true, Viewport = true,
}
local function _isInternalName(name: string): boolean
	if _INTERNAL_NAMES[name] then return true end
	if string.sub(name, -7) == "_Shadow" then return true end
	return false
end
for _, desc in ipairs(root:GetDescendants()) do
	if desc:IsA("GuiObject") and not _isInternalName(desc.Name) then
		if Refs[desc.Name] == nil then
			Refs[desc.Name] = desc
		end
	end
end
if modalBackdrop then
	Refs.ModalBackdrop = modalBackdrop
end
"#,
        );
        for l in &spec.layers {
            if !l.visible || l.id.is_empty() { continue; }
            let raw_name = l.roblox_path.as_deref()
                .and_then(|rp| normalize_rpath(rp).rsplit('.').next().map(|s| s.to_string()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| l.id.clone());
            let pk = pascal_ref_key(&raw_name);
            if pk != raw_name {
                out.push_str(&format!(
                    "if Refs[{raw}] and Refs[{pk}] == nil then Refs[{pk}] = Refs[{raw}] end\n",
                    raw = luau_str(&raw_name),
                    pk = luau_str(&pk),
                ));
            }
        }
        out.push_str(
            r#"
return {
	Gui = gui,
	BackdropGui = backdropGui,
	Root = root,
	Refs = Refs,
	Destroy = function()
		if backdropGui and backdropGui.Parent then backdropGui:Destroy() end
		if gui and gui.Parent then gui:Destroy() end
	end,
}
end

return View
"#,
        );
    } else if !opts.polaris_module {
        if opts.embed_animator {
            out.push_str("\nlocal animator = gui:FindFirstChild(\"UIAnimator\") or Instance.new(\"LocalScript\")\nanimator.Name = \"UIAnimator\"\nanimator.Source = [[\n");
            out.push_str(&build_ui_animator_luau_ex(spec, opts.initial_visible == Some(false)));
            out.push_str("]]\nanimator.Parent = gui\n");
        } else {
            out.push_str("\nlocal oldAnimator = gui:FindFirstChild(\"UIAnimator\")\nif oldAnimator then oldAnimator:Destroy() end\n");
        }
        out.push_str("\nif RunService:IsEdit() then\n    pcall(function() ChangeHistoryService:SetWaypoint(\"After MeshForge UI Transform\") end)\nend\nprint(\"[MeshForge Transformer] Built Scale-Only UI -> StarterGui.\" .. GUI_NAME)\n");
    } else {
        out.push_str("\n\tif RunService:IsEdit() then\n\t\tpcall(function() ChangeHistoryService:SetWaypoint(\"After MeshForge UI Transform\") end)\n\tend\n\treturn gui\nend\n");
        out.push_str(&super::roblox_prod::emit_polaris_component_factory(spec));
        out.push_str("\nreturn Builder\n");
    }
    out
}
