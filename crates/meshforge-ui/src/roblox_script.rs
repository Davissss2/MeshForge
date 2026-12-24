// MeshForge -> Roblox Scale-Only Front-Page UI Compiler
// 100% Scale-only (Offset = 0), AnchorPoint = (0.5, 0.5), UIStroke ScaledSize (0.035..0.055),
// Dual Root Mode (mode=hud vs mode=modal), Cozy/Cartoon Double-Layer Finish (DropShadow + InnerBevel),
// External PNG/AssetId support, In-Place Patch/Restyle Mode & Polaris --!strict Module output.

use serde::Serialize;
use std::collections::HashMap;

use meshforge_engine::textures::hex_to_rgb_f32;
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
    pub shared_gui: Option<String>,    // e.g. Some("MyGameUI") -> mount into one shared ScreenGui + shared ModalBackdrop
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
            shared_gui: None,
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
    if matches!(l.kind.as_str(), "toggle" | "slider" | "radial")
        || (matches!(l.kind.as_str(), "minimap" | "skill_node") && !l.radius_explicit && l.radius_px == 0)
    {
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
    (px / min_dim).clamp(0.004, 0.12)
}

/// Proportional ScaledSize thickness for contextual text `UIStroke` on `text`, `btn`, and `badge`.
/// Scales to `font_px` when declared (never fixed pixels that choke small labels on 720p/Studio viewports).
pub(super) fn layer_text_stroke_scale(l: &UiLayer) -> Option<f32> {
    if l.stroke_none || l.text_stroke < 0.0 {
        return None;
    }
    let raw_px = if l.text_stroke > 0.01 {
        l.text_stroke
    } else if !l.text_border.is_empty() {
        if l.stroke_explicit && l.stroke_px > 0 { l.stroke_px as f32 } else { 2.0 }
    } else if (matches!(l.kind.as_str(), "text" | "button" | "badge")
        || (l.kind == "panel" && !l.text.is_empty()))
        && !l.border.is_empty()
        && ((l.stroke_explicit && l.stroke_px > 0) || (l.kind == "text" && l.stroke_px > 0))
    {
        l.stroke_px as f32
    } else {
        return None;
    };
    let ref_px = if l.font_px > 0.5 {
        l.font_px.max(10.0)
    } else {
        l.w.min(l.h).max(1) as f32
    };
    Some((raw_px / ref_px).clamp(0.015, 0.16))
}

/// Resolves exact root node name and whether a single transparent full-screen wrapper should be unwrapped.
/// Preserves exact `.uidsl` root IDs (e.g. `HUD`, `BuildModeDock`, `ShopModal`) without `*_RootCanvas` suffixes.
pub(super) fn resolve_view_root_name(
    spec: &UiGridSpec,
    nodes: &[TreeNode],
    roots: &[usize],
    sw: f32,
    sh: f32,
    explicit_name: Option<&str>,
    preserve_exact: bool,
) -> (String, bool) {
    if roots.len() == 1 {
        let r = &spec.layers[nodes[roots[0]].layer_idx];
        let is_full_wrapper = (r.w as f32 / sw.max(1.0)) >= 0.90
            && (r.h as f32 / sh.max(1.0)) >= 0.90
            && r.opacity <= 0.001
            && r.kind == "panel"
            && r.text.is_empty()
            && r.image_path.is_none()
            && r.asset_id.is_none()
            && !r.clickable;
        if is_full_wrapper {
            let name = safe_ident(&r.id, nodes[roots[0]].layer_idx);
            return (name, true);
        }
    }
    if preserve_exact {
        let chosen = explicit_name
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                if roots.len() == 1 {
                    let r = &spec.layers[nodes[roots[0]].layer_idx];
                    if (!r.layout_kind.is_empty() || r.kind == "panel") && !r.id.trim().is_empty() {
                        Some(r.id.as_str())
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .or_else(|| {
                let t = spec.title.trim();
                if !t.is_empty() { Some(t) } else { None }
            })
            .unwrap_or("Root");
        return (safe_ident(chosen, 0), false);
    }
    ("RootCanvas".to_string(), false)
}

pub(super) fn layer_grad_rot_deg(grad_angle: f32) -> i32 {
    if grad_angle < -0.5 {
        90
    } else {
        (90.0 - grad_angle).rem_euclid(360.0).round() as i32
    }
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
    let (font_url, font_weight) = spec.resolve_roblox_font_face();
    let shared_gui_name = opts.shared_gui.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty());
    let preserve_exact_root = is_view_module || shared_gui_name.is_some();
    let (view_root_name, unwrap_full_root) = resolve_view_root_name(
        spec,
        &nodes,
        &roots,
        sw,
        sh,
        opts.patch_target.as_deref().filter(|s| !s.is_empty()),
        preserve_exact_root,
    );
    let direct_single_hud_root = is_view_module
        && !is_modal
        && !is_surface
        && !unwrap_full_root
        && roots.len() == 1
        && spec.cards.is_empty();
    let gui_name = shared_gui_name
        .or_else(|| opts.patch_target.as_deref().filter(|s| !s.is_empty()))
        .unwrap_or(&spec.title);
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
                "  do\n    local c = makeEl(\"Frame\", \"card_{:02}\", grid, 0.5, 0.5, 1, 1, 6, false); c.LayoutOrder = {}\n    c.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(c, 0.12); addStroke(c, {}, 0.012, Enum.ApplyStrokeMode.Border); addGrad(c, {}, {}, false, nil); addInnerBevel(c, 0.12)\n    mkImg(\"Icon\", c, 0.5, 0.52, 0.80, 0.74, 7, {}, {}, nil, \"\", \"fit\", false, nil)\n    mkLabel(\"Badge\", c, 0.5, 0.14, 0.86, 0.22, 8, {}, {}, {}, Enum.TextXAlignment.Left, nil)\n  end\n",
                idx + 1, idx + 1, luau_c3(brd, "#2c150b"),
                luau_c3(&spec.theme.card_bg_top, "#fff6e5"), luau_c3(&spec.theme.card_bg_bot, "#f3dec0"),
                luau_str(pkey), luau_str(live_rbx), luau_str(&card.badge),
                luau_c3(&spec.theme.badge_fg, "#3a1c0e"), luau_c3(spec.theme.harmonic_stroke_hex(), "#2c150b"),
            ));
        }
        body.push_str("end\n");
    }
    if unwrap_full_root {
        let wrap_ni = roots[0];
        let wrap_layer = &spec.layers[nodes[wrap_ni].layer_idx];
        for &ci in &nodes[wrap_ni].children {
            emit_luau_node(&mut body, spec, &nodes, ci, "root", &wrap_layer.id, (0.0, 0.0, sw, sh), &rpath_rects, &merged_assets, "", false, "", false, None, opts.rasterize_shapes, !is_modal && !is_surface);
        }
    } else if direct_single_hud_root {
        let ri = roots[0];
        let rl = &spec.layers[nodes[ri].layer_idx];
        let rname = safe_ident(&rl.id, nodes[ri].layer_idx);
        if shared_gui_name.is_some() {
            body.push_str(&format!(
                "local _oldRoot = gui:FindFirstChild({rq}); if _oldRoot and not PATCH_MODE then _oldRoot:Destroy() end\n",
                rq = luau_str(&rname),
            ));
        }
        emit_luau_node(&mut body, spec, &nodes, ri, "gui", "", (0.0, 0.0, sw, sh), &rpath_rects, &merged_assets, "", false, "", false, None, opts.rasterize_shapes, true);
        body.push_str(&format!(
            "root = gui:FindFirstChild({rq}) :: GuiObject\n",
            rq = luau_str(&rname),
        ));
        if opts.initial_visible == Some(false) {
            body.push_str("if root then root.Visible = false end\n");
        }
    } else {
        for &ri in &roots {
            emit_luau_node(&mut body, spec, &nodes, ri, "root", "", (0.0, 0.0, sw, sh), &rpath_rects, &merged_assets, "", false, "", false, None, opts.rasterize_shapes, !is_modal && !is_surface);
        }
    }
    let theme_palette_header = opts
        .theme_module
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|tm| super::ui_import_tree::apply_theme_module_palette(&mut body, spec, tm))
        .unwrap_or_default();

    let (helpers, need_resolve_img, need_uis) = build_luau_helpers(&body, !merged_assets.is_empty());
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
                "--!strict\n-- MeshForge Lightweight View Module (SurfaceGui, 100% Scale-only, Offset = 0)\n-- Refs: {ref_doc}\nexport type ViewHandle = {{\n\tGui: SurfaceGui,\n\tBackdropGui: ScreenGui?,\n\tRoot: GuiObject,\n\tRefs: {{ [string]: GuiObject }},\n\tSetBar: (refName: string, ratio: number) -> (),\n\tDestroy: () -> (),\n}}\n\nlocal View = {{}}\n\nfunction View.Mount(adorneePart: BasePart?, targetParent: Instance?): ViewHandle\n",
                ref_doc = ref_doc
            ));
        } else {
            out.push_str(&format!(
                "--!strict\n-- MeshForge Lightweight View Module (100% Scale-only, Offset = 0)\n-- Refs: {ref_doc}\nexport type ViewHandle = {{\n\tGui: ScreenGui,\n\tBackdropGui: ScreenGui?,\n\tRoot: GuiObject,\n\tRefs: {{ [string]: GuiObject }},\n\tSetBar: (refName: string, ratio: number) -> (),\n\tDestroy: () -> (),\n}}\n\nlocal View = {{}}\n\nfunction View.Mount(targetParent: Instance?): ViewHandle\n",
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
        "local MOUNT_PARENT: Instance = targetParent or StarterGui".to_string()
    } else {
        "local MOUNT_PARENT: Instance = StarterGui".to_string()
    };

    let mut extra_svc_lines = String::new();
    if need_resolve_img {
        extra_svc_lines.push_str("local InsertService = game:GetService(\"InsertService\")\n");
    }
    if need_uis {
        extra_svc_lines.push_str("local UserInputService = game:GetService(\"UserInputService\")\n");
    }
    let insert_svc_line = extra_svc_lines;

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
if ({reuse_shared} or PATCH_MODE) and existing and existing:IsA("{gui_class}") then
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
        reuse_shared = if shared_gui_name.is_some() { "true" } else { "false" },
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
            let root_q = luau_str(&view_root_name);
            let shared_cleanup = if shared_gui_name.is_some() {
                format!("local _oldRoot = gui:FindFirstChild({rq}); if _oldRoot and not PATCH_MODE then _oldRoot:Destroy() end\n", rq = root_q)
            } else {
                String::new()
            };
            if is_modal {
                let modal_sz = if let Some(cs) = opts.canvas_scale {
                    if cs >= 0.999 { "1".to_string() } else { format!("{:.4}", cs.clamp(0.2, 1.0)) }
                } else {
                    "1".to_string()
                };
                let reuse_bd = if shared_gui_name.is_some() { "true" } else { "false" };
                let backdrop_create = if shared_gui_name.is_some() {
                    format!(
                        "local existingBdFrame = bdGui:FindFirstChild(\"ModalBackdrop\")\n\
                         local backdrop: Frame\n\
                         if existingBdFrame and existingBdFrame:IsA(\"Frame\") then\n\
                             backdrop = existingBdFrame\n\
                         else\n\
                             backdrop = makeEl(\"Frame\", \"ModalBackdrop\", bdGui, 0.5, 0.5, 1, 1, 0, true)\n\
                             backdrop.BackgroundColor3 = Color3.fromRGB(14, 10, 8); backdrop.BackgroundTransparency = 0.45{init_vis_backdrop}\n\
                         end",
                        init_vis_backdrop = init_vis_backdrop,
                    )
                } else {
                    format!(
                        "local backdrop = makeEl(\"Frame\", \"ModalBackdrop\", bdGui, 0.5, 0.5, 1, 1, 0, true)\n\
                         backdrop.BackgroundColor3 = Color3.fromRGB(14, 10, 8); backdrop.BackgroundTransparency = 0.45{init_vis_backdrop}",
                        init_vis_backdrop = init_vis_backdrop,
                    )
                };
                format!(
                    r#"local bdGuiName = GUI_NAME .. "_Backdrop"
local exBd = MOUNT_PARENT:FindFirstChild(bdGuiName)
local bdGui: ScreenGui
if ({reuse_bd} or PATCH_MODE) and exBd and exBd:IsA("ScreenGui") then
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
{backdrop_create}
modalBackdrop = backdrop
{shared_cleanup}root = makeEl("Frame", {root_q}, gui, 0.5, 0.5, {modal_sz}, {modal_sz}, 1, false)
root.BackgroundTransparency = 1{init_vis_root}
local ar = root:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint", root)
ar.AspectRatio = {aspect:.4}
local sc = root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)
sc.Scale = 1"#,
                    reuse_bd = reuse_bd,
                    backdrop_create = backdrop_create,
                    shared_cleanup = shared_cleanup,
                    root_q = root_q,
                    init_vis_root = init_vis_root,
                    modal_sz = modal_sz,
                    aspect = aspect,
                )
            } else if direct_single_hud_root {
                String::new()
            } else {
                format!(
                    "{shared_cleanup}root = makeEl(\"Frame\", {root_q}, gui, 0.5, 0.5, 1, 1, 1, false)\nroot.BackgroundTransparency = 1{init_vis_root}",
                    shared_cleanup = shared_cleanup,
                    root_q = root_q,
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
	BgFill = true, Content = true, ShapeArt = true, DropShadow = true, InnerBevel = true, InnerRim = true, InnerGloss = true,
	Gloss = true, Lip = true, LipBack = true, StripesClip = true, StudsOverlay = true, DiagStripes = true, ShineSweep = true, Cap = true,
	VectorIcon = true, CloseIcon = true, Bar1 = true, Bar2 = true, _MFAnim = true, _MFPattern = true,
	RightClip = true, LeftClip = true, CenterMask = true, ModalBackdrop = true,
	Label = true, Icon = true, Fill = true, Track = true, Knob = true,
	Title = true, Rarity = true, CooldownLabel = true, Viewport = true,
}
local function _isInternalName(name: string): boolean
	if _INTERNAL_NAMES[name] then return true end
	if string.sub(name, 1, 3) == "_MF" then return true end
	if string.sub(name, -7) == "_Shadow" or string.sub(name, -13) == "_Shadow_Outer" then return true end
	if string.sub(name, 1, 7) == "Stripe_" or string.sub(name, 1, 5) == "Stud_" or string.sub(name, 1, 11) == "DiagStripe_" or string.sub(name, 1, 9) == "IconPart_" then return true end
	return false
end
if root and not _isInternalName(root.Name) and Refs[root.Name] == nil then
	Refs[root.Name] = root
end
for _, desc in ipairs(root:GetDescendants()) do
	if desc:IsA("GuiObject") and not _isInternalName(desc.Name) and desc:GetAttribute("_MFPlaceholder") ~= true then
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
        if opts.initial_visible == Some(false) {
            out.push_str(
                r#"local _rootRef = Refs.Root
if _rootRef and _rootRef ~= root then
	local _refNode: GuiObject = _rootRef
	_refNode:GetPropertyChangedSignal("Visible"):Connect(function()
		if _refNode.Visible and not root.Visible then
			root.Visible = true
		end
	end)
end
"#,
            );
        }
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
        let destroy_body = if shared_gui_name.is_some() {
            r#"		if root and root.Parent then root:Destroy() end
		if gui and gui.Parent and #gui:GetChildren() == 0 then
			gui:Destroy()
			if backdropGui and backdropGui.Parent then backdropGui:Destroy() end
		end"#
        } else {
            r#"		if backdropGui and backdropGui.Parent then backdropGui:Destroy() end
		if gui and gui.Parent then gui:Destroy() end"#
        };
        out.push_str(&format!(
            r#"
local function setBar(refName: string, ratio: number)
	local r = math.clamp(ratio, 0, 1)
	local target = Refs[refName]
	if not target then return end
	target:SetAttribute("Value", r)
	local fill = target:FindFirstChild("Fill")
	if not fill then
		local trk = target:FindFirstChild("Track")
		if trk then fill = trk:FindFirstChild("Fill") end
	end
	if fill and fill:IsA("GuiObject") then
		fill.AnchorPoint = Vector2.new(0, 0.5)
		fill.Position = UDim2.fromScale(0, 0.5)
		fill.Size = UDim2.fromScale(r, 1)
	end
end

return {{
	Gui = gui,
	BackdropGui = backdropGui,
	Root = root,
	Refs = Refs,
	SetBar = setBar,
	Destroy = function()
{destroy_body}
	end,
}}
end

return View
"#,
            destroy_body = destroy_body,
        ));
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

/// Tree-shaken, `--!strict`-compliant Luau runtime helper emitter shared by single-view and multi-view bundle compilers.
/// Returns `(helpers_luau, need_resolve_img, need_user_input_service)`.
pub(super) fn build_luau_helpers(body: &str, has_assets: bool) -> (String, bool, bool) {
    let need_mk_btn = body.contains("mkBtn(");
    let need_mk_txt = body.contains("mkTxt(");
    let need_mk_img = body.contains("mkImg(");
    let need_mk_bar = body.contains("mkBar(");
    let need_watermark = body.contains("addWatermark(");
    let need_attach_art = body.contains("attachArt(") || need_mk_txt;
    let need_mk_label = body.contains("mkLabel(") || need_mk_btn || need_mk_bar || need_mk_txt;
    let need_drop_shadow = body.contains("addDropShadow(");
    let need_inner_bevel = body.contains("addInnerBevel(");
    let need_inner_rim = body.contains("addInnerRim(");
    let need_grad = body.contains("addGrad(") || need_mk_btn || need_mk_txt;
    let need_pad = body.contains("addPad(") || need_mk_bar;
    let need_aspect = body.contains("addAspect(");
    let need_close_x = body.contains("addCloseX(");
    let need_vector_icon = body.contains("addVectorIcon(");
    let need_stripes = body.contains("addStripes(");
    let need_studs = body.contains("addStuds(");
    let need_diag_stripes = body.contains("addDiagStripes(");
    let need_shine_sweep = body.contains("addShineSweep(");
    let need_radial_mask = body.contains("addRadialMask(");
    let need_gloss = body.contains("addGloss(");
    let need_lip = body.contains("addLip(");
    let need_text_limit = body.contains("addTextLimit(");
    let need_text_stroke = body.contains("addTextStroke(") || need_mk_label || need_mk_txt;
    let need_stroke = body.contains("addStroke(") || need_text_stroke || need_mk_btn || need_mk_txt || need_mk_bar;
    let need_corner = body.contains("addCorner(")
        || need_drop_shadow
        || need_inner_bevel
        || need_inner_rim
        || need_mk_btn
        || need_mk_txt
        || need_mk_bar
        || need_close_x
        || need_vector_icon
        || need_stripes
        || need_studs
        || need_gloss
        || need_lip;
    let need_resolve_img = has_assets || body.contains("resolveImg(") || need_attach_art || need_watermark || need_mk_btn || need_mk_img;
    let need_resolve_parent = body.contains("resolveParent(");
    let need_uis = body.contains("UserInputService");

    let mut helpers = String::with_capacity(4096);
    if need_resolve_parent {
        helpers.push_str(
            r#"local function resolveParent(_rootGui: Instance, fallback: Instance, dottedPath: string): Instance
    local segs = string.split(string.gsub(dottedPath, "/", "."), ".")
    if #segs <= 1 then return fallback end
    local cur: Instance = fallback
    for i = 1, #segs - 1 do
        local nextNode = cur:FindFirstChild(segs[i])
        if not nextNode then
            local f = Instance.new("Frame")
            f.Name = segs[i]; f.AnchorPoint = Vector2.new(0.5, 0.5); f.Position = UDim2.fromScale(0.5, 0.5)
            f.Size = UDim2.fromScale(1, 1); f.BackgroundTransparency = 1; f.Active = false; f.BorderSizePixel = 0
            f:SetAttribute("_MFPlaceholder", true); f.Parent = cur
            nextNode = f
        end
        cur = nextNode :: Instance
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
            local ok, m: any = pcall(function() return InsertService:LoadAsset(id) end)
            if ok and typeof(m) == "Instance" then
                local inst: Instance = m :: Instance
                local d = inst:FindFirstChildOfClass("Decal") or inst:FindFirstChildWhichIsA("Decal", true)
                local tex = if d and d:IsA("Decal") then d.Texture else ""
                inst:Destroy()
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
    local c = parent:FindFirstChildOfClass("UICorner") or Instance.new("UICorner")
    c.Parent = parent
    c.CornerRadius = UDim.new(math.clamp(rScale or 0.14, 0, 0.5), 0)
end
"#,
        );
    }
    if need_aspect {
        helpers.push_str(
            r#"local function addAspect(parent: Instance, ratio: number, domAxis: Enum.DominantAxis?): UIAspectRatioConstraint
    local ar = parent:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
    ar.Parent = parent
    ar.AspectRatio = ratio
    if domAxis then ar.DominantAxis = domAxis end
    ar.AspectType = Enum.AspectType.FitWithinMaxSize
    return ar
end
"#,
        );
    }
    if need_stroke {
        helpers.push_str(
            r#"local function addStroke(parent: Instance, col: Color3, thickScale: number, mode: Enum.ApplyStrokeMode?): UIStroke?
    if not thickScale or thickScale <= 0 then return nil end
    local strokeName = if mode == Enum.ApplyStrokeMode.Contextual then "TextStroke" else "BorderStroke"
    local found = parent:FindFirstChild(strokeName)
    local s: UIStroke
    if found and found:IsA("UIStroke") then
        s = found
    else
        local ex = parent:FindFirstChildOfClass("UIStroke")
        if ex and ex.Name == strokeName then
            s = ex
        else
            s = Instance.new("UIStroke")
        end
    end
    s.Name = strokeName; s.Parent = parent
    local maxTh = if mode == Enum.ApplyStrokeMode.Contextual then 0.076 else 0.24
    s.Color = col; s.Thickness = math.clamp(thickScale, 0.004, maxTh)
    s.LineJoinMode = Enum.LineJoinMode.Round
    pcall(function() (s :: any).StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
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
    local fgL = colorLuma(fg)
    local colL = colorLuma(col)
    if fgL < 0.35 and colL < 0.35 then
        local ex = parent:FindFirstChild("TextStroke")
        if ex and ex:IsA("UIStroke") then ex.Transparency = 0.85 end
        return
    end
    local effCol = if fgL >= 0.35 and colL >= 0.42 then Color3.fromRGB(9, 17, 31) else col
    local effTh = math.clamp(thickScale * 0.72, 0.036, 0.074)
    addStroke(parent, effCol, effTh, Enum.ApplyStrokeMode.Contextual)
end
"#,
        );
    }
    if need_pad {
        helpers.push_str(
            r#"local function addPad(parent: Instance, pxScale: number, pyScale: number)
    local p = parent:FindFirstChildOfClass("UIPadding") or Instance.new("UIPadding")
    p.Parent = parent
    p.PaddingLeft = UDim.new(pxScale, 0); p.PaddingRight = UDim.new(pxScale, 0)
    p.PaddingTop = UDim.new(pyScale, 0); p.PaddingBottom = UDim.new(pyScale, 0)
end
"#,
        );
    }
    if need_text_limit {
        helpers.push_str(
            r#"local function addTextLimit(parent: Instance, minSz: number, maxSz: number)
    local lim = parent:FindFirstChildOfClass("UITextSizeConstraint") or Instance.new("UITextSizeConstraint")
    lim.Parent = parent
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
        local bg: Instance? = parent:FindFirstChild("BgFill")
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
        target = bg :: Instance
    end
    local g = target:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
    g.Parent = target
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
            r#"local function addInnerBevel(parent: GuiObject, rScale: number, isSquare: boolean?)
    if parent:IsA("ScrollingFrame") or parent:FindFirstChildOfClass("UIListLayout") or parent:FindFirstChildOfClass("UIGridLayout") then return end
    local bv: Frame = findOrNew("Frame", "InnerBevel", parent)
    bv.AnchorPoint = Vector2.new(0.5, 0.5); bv.Position = UDim2.fromScale(0.5, 0.5)
    local sq = isSquare or ((rScale or 0) >= 0.4)
    bv.Size = if sq then UDim2.fromScale(0.94, 0.94) else UDim2.fromScale(0.96, 0.94)
    bv.BackgroundTransparency = 1
    bv.BorderSizePixel = 0; bv.Active = false; bv.ZIndex = parent.ZIndex + 1
    addCorner(bv, math.max(0.03, (rScale or 0.14) * 0.85))
    local st = bv:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
    st.Parent = bv
    st.Color = Color3.fromRGB(255, 255, 255); st.Thickness = 0.006; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    pcall(function() (st :: any).StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
    local g = st:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
    g.Parent = st; g.Rotation = 90
    g.Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 0.25), NumberSequenceKeypoint.new(0.45, 0.82), NumberSequenceKeypoint.new(1, 1) })
end
"#,
        );
    }
    if need_inner_rim {
        helpers.push_str(
            r#"local function addInnerRim(parent: GuiObject, col: Color3, rScale: number, z: number, wScale: number?, hScale: number?, thickScale: number?)
    if parent:IsA("ScrollingFrame") or parent:FindFirstChildOfClass("UIListLayout") or parent:FindFirstChildOfClass("UIGridLayout") then return end
    local rm: Frame = findOrNew("Frame", "InnerRim", parent)
    rm.AnchorPoint = Vector2.new(0.5, 0.5); rm.Position = UDim2.fromScale(0.5, 0.5)
    rm.Size = UDim2.fromScale(wScale or 0.96, hScale or 0.90)
    rm.BackgroundTransparency = 1; rm.BorderSizePixel = 0; rm.Active = false; rm.ZIndex = z
    if rScale > 0 then addCorner(rm, math.max(0.02, rScale * 0.88)) end
    local st = rm:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
    st.Parent = rm; st.Color = col; st.Thickness = math.clamp(thickScale or 0.022, 0.006, 0.065); st.Transparency = 0.08
    st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border; st.LineJoinMode = Enum.LineJoinMode.Round
    pcall(function() (st :: any).StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
end
"#,
        );
    }
    if need_drop_shadow {
        helpers.push_str(
            r#"local function addDropShadow(name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, rScale: number, col: Color3, target: GuiObject, glowOp: number?, glowSpread: number?): Frame?
    if parent:IsA("ScrollingFrame") or parent:FindFirstChildOfClass("UIListLayout") or parent:FindFirstChildOfClass("UIGridLayout") then return nil end
    local op = if glowOp and glowOp > 0 then math.clamp(glowOp, 0.05, 1.0) else 0.45
    local innerTr = math.clamp(1 - op * 0.55, 0.55, 0.92)
    local outerTr = math.clamp(1 - op * 0.30, 0.72, 0.96)
    local sp = if glowSpread and glowSpread > 0 then math.clamp(glowSpread, 0.004, 0.05) else math.min(0.014, math.min(w, h) * 0.08)
    local yOff = math.min(0.012, h * 0.045)
    local ap = target.AnchorPoint
    local tp = target.Position
    local tAr = target:FindFirstChildOfClass("UIAspectRatioConstraint")
    local outer: Frame = findOrNew("Frame", name .. "_Outer", parent)
    outer.AnchorPoint = ap; outer.Position = UDim2.fromScale(tp.X.Scale + (ap.X - 0.5) * sp * 2, tp.Y.Scale + yOff + (ap.Y - 0.5) * sp * 2)
    outer.Size = UDim2.fromScale(w + sp * 2, h + sp * 2); outer.BackgroundColor3 = col; outer.BackgroundTransparency = outerTr
    outer.BorderSizePixel = 0; outer.Active = false; outer.ZIndex = math.max(1, z)
    addCorner(outer, math.clamp(rScale * 1.05, 0.04, 0.5))
    local sh: Frame = findOrNew("Frame", name, parent)
    sh.AnchorPoint = ap; sh.Position = UDim2.fromScale(tp.X.Scale + (ap.X - 0.5) * sp, tp.Y.Scale + yOff * 0.75 + (ap.Y - 0.5) * sp)
    sh.Size = UDim2.fromScale(w + sp, h + sp); sh.BackgroundColor3 = col; sh.BackgroundTransparency = innerTr
    sh.BorderSizePixel = 0; sh.Active = false; sh.ZIndex = math.max(1, z)
    addCorner(sh, rScale)
    if tAr then
        local ar1 = outer:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
        ar1.AspectRatio = tAr.AspectRatio; ar1.DominantAxis = tAr.DominantAxis; ar1.AspectType = tAr.AspectType; ar1.Parent = outer
        local ar2 = sh:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
        ar2.AspectRatio = tAr.AspectRatio; ar2.DominantAxis = tAr.DominantAxis; ar2.AspectType = tAr.AspectType; ar2.Parent = sh
    end
    sh.Visible = target.Visible
    outer.Visible = target.Visible
    target:GetPropertyChangedSignal("Visible"):Connect(function()
        sh.Visible = target.Visible
        outer.Visible = target.Visible
    end)
    return sh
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
    if need_stripes {
        helpers.push_str(
            r#"local function addStripes(parent: GuiObject, colA: Color3, colB: Color3, rScale: number, z: number, count: number?): Frame
    local clip: Frame = makeEl("Frame", "StripesClip", parent, 0.5, 0.5, 1, 1, z, false)
    clip.BackgroundTransparency = 1; clip.ClipsDescendants = true
    if rScale > 0 then addCorner(clip, rScale) end
    local n = math.clamp(count or 10, 4, 24)
    local sameCol = (math.abs(colA.R - colB.R) + math.abs(colA.G - colB.G) + math.abs(colA.B - colB.B)) < 0.015
    local cA = if sameCol then colA:Lerp(Color3.new(1, 1, 1), 0.14) else colA
    local cB = if sameCol then colA:Lerp(Color3.new(0, 0, 0), 0.08) else colB
    local w = 1 / n
    for i = 0, n - 1 do
        local s: Frame = findOrNew("Frame", "Stripe_" .. tostring(i + 1), clip)
        s.AnchorPoint = Vector2.new(0, 0)
        s.Position = UDim2.fromScale(i * w, 0)
        s.Size = UDim2.fromScale(w + 0.002, 1)
        s.BorderSizePixel = 0; s.Active = false; s.ZIndex = z
        s.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        local baseCol = if (i % 2 == 0) then cA else cB
        local g = s:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
        g.Rotation = 90
        g.Color = ColorSequence.new(baseCol, baseCol:Lerp(Color3.new(0, 0, 0), 0.14))
        g.Parent = s
    end
    return clip
end
"#,
        );
    }
    if need_gloss {
        helpers.push_str(
            r#"local function addGloss(parent: GuiObject, rScale: number, z: number): Frame
    local r = math.clamp(rScale or 0, 0, 0.5)
    local isRound = r >= 0.4
    local gw = if isRound then 0.72 else 0.98
    local gh = if isRound then 0.28 else 0.36
    local gcy = if isRound then 0.22 else 0.19
    local glRad = if isRound then 0.5 else math.clamp(r, 0.04, 0.5)
    local gl: Frame = makeEl("Frame", "Gloss", parent, 0.5, gcy, gw, gh, z, false)
    gl.BackgroundColor3 = Color3.fromRGB(255, 255, 255); gl.BackgroundTransparency = 0
    addCorner(gl, glRad)
    local g = gl:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
    g.Rotation = 90
    g.Transparency = NumberSequence.new({
        NumberSequenceKeypoint.new(0.0, 0.78),
        NumberSequenceKeypoint.new(0.55, 0.93),
        NumberSequenceKeypoint.new(1.0, 1.0),
    })
    g.Parent = gl
    return gl
end
"#,
        );
    }
    if need_lip {
        helpers.push_str(
            r#"local function addLip(target: GuiObject, col: Color3, rScale: number, z: number): Frame?
    local par = target.Parent
    if target.Name == "BgFill" and par and par:IsA("GuiObject") then
        local lp: Frame = findOrNew("Frame", "LipBack", par)
        lp.AnchorPoint = Vector2.new(0.5, 0.5); lp.Position = UDim2.fromScale(0.5, 0.5)
        lp.Size = UDim2.fromScale(1, 1); lp.BackgroundColor3 = col
        lp.BackgroundTransparency = 0; lp.BorderSizePixel = 0; lp.Active = false
        lp.ZIndex = math.max(1, target.ZIndex - 1)
        if rScale > 0 then addCorner(lp, rScale) end
        target.AnchorPoint = Vector2.new(0.5, 0); target.Position = UDim2.fromScale(0.5, 0)
        target.Size = UDim2.fromScale(1, 0.88)
        return lp
    end
    local g = target:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
    g.Rotation = 90
    local base = target.BackgroundColor3
    target.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    g.Color = ColorSequence.new({
        ColorSequenceKeypoint.new(0.0, base),
        ColorSequenceKeypoint.new(0.84, base),
        ColorSequenceKeypoint.new(0.87, col),
        ColorSequenceKeypoint.new(1.0, col),
    })
    g.Parent = target
    return nil
end
"#,
        );
    }
    if need_studs {
        helpers.push_str(
            r#"local function addStuds(parent: GuiObject, rScale: number, z: number, cols: number, rows: number): Frame
    local ov: Frame = makeEl("Frame", "StudsOverlay", parent, 0.5, 0.5, 1, 1, z, false)
    ov.BackgroundTransparency = 1; ov.ClipsDescendants = true
    if rScale > 0 then addCorner(ov, rScale) end
    local gl = ov:FindFirstChildOfClass("UIGridLayout") or Instance.new("UIGridLayout")
    gl.Parent = ov; gl.SortOrder = Enum.SortOrder.LayoutOrder
    gl.CellSize = UDim2.fromScale(1 / math.max(1, cols), 1 / math.max(1, rows))
    gl.CellPadding = UDim2.fromScale(0, 0)
    local total = math.min(cols * rows, 320)
    for i = 1, total do
        local cell: Frame = findOrNew("Frame", "Stud_" .. tostring(i), ov)
        cell.BackgroundTransparency = 1; cell.BorderSizePixel = 0; cell.Active = false; cell.ZIndex = z; cell.LayoutOrder = i
        local cs = cell:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
        cs.Parent = cell; cs.Color = Color3.fromRGB(255, 255, 255); cs.Transparency = 0.88; cs.Thickness = 1
        cs.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
        local cap: Frame = findOrNew("Frame", "Cap", cell)
        cap.AnchorPoint = Vector2.new(0.5, 0.5); cap.Position = UDim2.fromScale(0.5, 0.5)
        cap.Size = UDim2.fromScale(0.54, 0.54); cap.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        cap.BackgroundTransparency = 0.85; cap.BorderSizePixel = 0; cap.Active = false; cap.ZIndex = z + 1
        local car = cap:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
        car.AspectRatio = 1; car.Parent = cap
        addCorner(cap, 0.5)
        local cg = cap:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
        cg.Parent = cap; cg.Rotation = 135
        cg.Color = ColorSequence.new(Color3.fromRGB(255, 255, 255), Color3.fromRGB(0, 0, 0))
        local cst = cap:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
        cst.Parent = cap; cst.Color = Color3.fromRGB(0, 0, 0); cst.Transparency = 0.78; cst.Thickness = 1
        cst.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    end
    return ov
end
"#,
        );
    }
    if need_diag_stripes {
        helpers.push_str(
            r#"local function addDiagStripes(parent: GuiObject, z: number): Frame
    local holder: Frame = makeEl("Frame", "DiagStripes", parent, 0.5, 0.5, 1.65, 2.8, z, false)
    holder.BackgroundTransparency = 1; holder.Rotation = -25
    for i = 0, 6 do
        local band: Frame = findOrNew("Frame", "DiagStripe_" .. tostring(i + 1), holder)
        band.AnchorPoint = Vector2.new(0.5, 0.5)
        band.Position = UDim2.fromScale(0.06 + i * 0.145, 0.5)
        band.Size = UDim2.fromScale(0.065, 1)
        band.BackgroundColor3 = Color3.fromRGB(255, 255, 255); band.BackgroundTransparency = 0.82
        band.BorderSizePixel = 0; band.Active = false; band.ZIndex = z
    end
    return holder
end
"#,
        );
    }
    if need_shine_sweep {
        helpers.push_str(
            r#"local function addShineSweep(parent: GuiObject, z: number): Frame
    local sh: Frame = makeEl("Frame", "ShineSweep", parent, -0.5, 0.5, 0.24, 1.8, z, false)
    sh.BackgroundColor3 = Color3.fromRGB(255, 255, 255); sh.BackgroundTransparency = 0.68; sh.Rotation = 22
    local g = sh:FindFirstChildOfClass("UIGradient") or Instance.new("UIGradient")
    g.Parent = sh; g.Rotation = 0
    g.Transparency = NumberSequence.new({
        NumberSequenceKeypoint.new(0, 1),
        NumberSequenceKeypoint.new(0.5, 0.35),
        NumberSequenceKeypoint.new(1, 1),
    })
    return sh
end
"#,
        );
    }
    if need_radial_mask {
        helpers.push_str(
            r#"local function addRadialMask(parent: GuiObject, rotDeg: number): UIGradient
    local g = parent:FindFirstChild("RadialGrad")
    if not g or not g:IsA("UIGradient") then
        g = Instance.new("UIGradient")
        g.Name = "RadialGrad"
        g.Parent = parent
    end
    local grad: UIGradient = g :: UIGradient
    grad.Rotation = rotDeg
    grad.Transparency = NumberSequence.new({
        NumberSequenceKeypoint.new(0, 0),
        NumberSequenceKeypoint.new(0.499, 0),
        NumberSequenceKeypoint.new(0.501, 1),
        NumberSequenceKeypoint.new(1, 1),
    })
    return grad
end
"#,
        );
    }
    if need_close_x {
        helpers.push_str(
            r#"local function addCloseX(parent: Instance, col: Color3, z: number): Frame
    local holder: Frame = makeEl("Frame", "CloseIcon", parent, 0.5, 0.5, 0.58, 0.58, z, false)
    holder.BackgroundTransparency = 1
    local ar = holder:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
    ar.AspectRatio = 1; ar.Parent = holder
    for idx, deg in ipairs({ 45, -45 }) do
        local bar: Frame = makeEl("Frame", "Bar" .. tostring(idx), holder, 0.5, 0.5, 0.94, 0.22, z + 1, false)
        bar.BackgroundColor3 = col; bar.Rotation = deg
        addCorner(bar, 0.5)
        local st = bar:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
        st.Parent = bar; st.Color = Color3.fromRGB(9, 17, 31); st.Thickness = 1.5; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    end
    return holder
end
"#,
        );
    }
    if need_vector_icon {
        helpers.push_str(
            r#"local function addVectorIcon(parent: Instance, iconName: string, col: Color3, z: number): Frame
    local holder: Frame = makeEl("Frame", "VectorIcon", parent, 0.5, 0.5, 0.92, 0.92, z, false)
    holder.BackgroundTransparency = 1
    local ar = holder:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
    ar.AspectRatio = 1; ar.Parent = holder
    local function part(id: string, cx: number, cy: number, w: number, h: number, rad: number, rot: number?, c: Color3?, tr: number?, outline: boolean?)
        local f: Frame = makeEl("Frame", "IconPart_" .. id, holder, cx, cy, w, h, z + 1, false)
        f.BackgroundColor3 = c or col; f.BackgroundTransparency = tr or 0; f.Rotation = rot or 0
        if rad > 0 then addCorner(f, rad) end
        if outline then
            local st = f:FindFirstChildOfClass("UIStroke") or Instance.new("UIStroke")
            st.Parent = f; st.Color = c or col; st.Thickness = 2; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
        end
        return f
    end
    local dark = Color3.fromRGB(9, 17, 31)
    local hi = col:Lerp(Color3.new(1, 1, 1), 0.32)
    local nm = string.lower(iconName)
    if nm == "shop" or nm == "cart" or nm == "store" then
        part("awning", 0.5, 0.24, 0.88, 0.24, 0.24)
        part("body", 0.5, 0.62, 0.72, 0.48, 0.14)
        part("door", 0.5, 0.71, 0.24, 0.28, 0.12, 0, dark)
    elseif nm == "gear" or nm == "settings" or nm == "cog" then
        part("t1", 0.5, 0.5, 0.24, 0.90, 0.25, 0)
        part("t2", 0.5, 0.5, 0.24, 0.90, 0.25, 45)
        part("t3", 0.5, 0.5, 0.24, 0.90, 0.25, 90)
        part("t4", 0.5, 0.5, 0.24, 0.90, 0.25, 135)
        part("ring", 0.5, 0.5, 0.66, 0.66, 0.50)
        part("hole", 0.5, 0.5, 0.30, 0.30, 0.50, 0, dark)
    elseif nm == "bolt" or nm == "lightning" or nm == "energy" or nm == "flash" then
        part("top", 0.45, 0.34, 0.28, 0.52, 0.16, 18)
        part("mid", 0.50, 0.50, 0.56, 0.20, 0.16, -8)
        part("bot", 0.55, 0.68, 0.28, 0.50, 0.16, 18)
    elseif nm == "flame" or nm == "fire" or nm == "nova" then
        part("outer", 0.5, 0.60, 0.64, 0.64, 0.50)
        part("tip", 0.52, 0.34, 0.36, 0.46, 0.45, -18)
        part("tip2", 0.40, 0.46, 0.28, 0.36, 0.45, 20)
        part("core", 0.5, 0.66, 0.28, 0.32, 0.50, 0, dark)
    elseif nm == "slash" or nm == "axe" or nm == "crescent" then
        part("arc", 0.50, 0.50, 0.80, 0.80, 0.50)
        part("cut", 0.36, 0.44, 0.68, 0.68, 0.50, 0, dark)
    elseif nm == "helmet" or nm == "helm" then
        part("dome", 0.5, 0.46, 0.76, 0.66, 0.46)
        part("cheekL", 0.24, 0.68, 0.24, 0.34, 0.20)
        part("cheekR", 0.76, 0.68, 0.24, 0.34, 0.20)
        part("visor", 0.5, 0.54, 0.48, 0.14, 0.25, 0, dark)
        part("nose", 0.5, 0.66, 0.14, 0.28, 0.25, 0, dark)
    elseif nm == "skull" or nm == "cloak" or nm == "death" then
        part("cranium", 0.5, 0.42, 0.74, 0.60, 0.46)
        part("jaw", 0.5, 0.74, 0.44, 0.26, 0.22)
        part("eyeL", 0.36, 0.46, 0.18, 0.18, 0.50, 0, dark)
        part("eyeR", 0.64, 0.46, 0.18, 0.18, 0.50, 0, dark)
        part("nose", 0.50, 0.60, 0.10, 0.12, 0.30, 0, dark)
    elseif nm == "hammer" or nm == "build" or nm == "wrench" or nm == "tool" then
        part("head", 0.36, 0.28, 0.56, 0.26, 0.22, -45)
        part("handle", 0.62, 0.62, 0.18, 0.68, 0.30, -45)
    elseif nm == "bag" or nm == "backpack" or nm == "inventory" then
        part("loop", 0.5, 0.22, 0.38, 0.26, 0.50, 0, col, 1, true)
        part("body", 0.5, 0.58, 0.74, 0.60, 0.24)
        part("flap", 0.5, 0.46, 0.66, 0.14, 0.30, 0, hi)
    elseif nm == "gem" or nm == "diamond" or nm == "crystal" then
        part("top", 0.5, 0.34, 0.46, 0.46, 0.08, 45)
        part("bot", 0.5, 0.58, 0.46, 0.46, 0.08, 45)
        part("mid", 0.5, 0.46, 0.64, 0.26, 0.10)
        part("shine", 0.44, 0.38, 0.18, 0.26, 0.20, 20, hi)
    elseif nm == "crown" or nm == "vip" or nm == "king" then
        part("band", 0.5, 0.74, 0.80, 0.22, 0.25)
        part("pL", 0.22, 0.46, 0.18, 0.44, 0.25, -14)
        part("pM", 0.50, 0.40, 0.20, 0.52, 0.25, 0)
        part("pR", 0.78, 0.46, 0.18, 0.44, 0.25, 14)
        part("join", 0.50, 0.60, 0.70, 0.24, 0.12)
    elseif nm == "coin" or nm == "coins" or nm == "gold" then
        part("outer", 0.5, 0.5, 0.84, 0.84, 0.50)
        part("ring", 0.5, 0.5, 0.62, 0.62, 0.50, 0, dark)
        part("inner", 0.5, 0.5, 0.50, 0.50, 0.50)
        part("mark", 0.5, 0.5, 0.12, 0.34, 0.40, 0, dark)
    elseif nm == "star" or nm == "favorite" then
        part("v", 0.5, 0.5, 0.22, 0.86, 0.45, 0)
        part("h", 0.5, 0.5, 0.86, 0.22, 0.45, 0)
        part("d1", 0.5, 0.5, 0.20, 0.64, 0.45, 45)
        part("d2", 0.5, 0.5, 0.20, 0.64, 0.45, -45)
    elseif nm == "heart" or nm == "hp" or nm == "health" then
        part("l", 0.33, 0.37, 0.44, 0.44, 0.50)
        part("r", 0.67, 0.37, 0.44, 0.44, 0.50)
        part("b", 0.50, 0.54, 0.50, 0.50, 0.10, 45)
    elseif nm == "shield" or nm == "defense" then
        part("top", 0.5, 0.36, 0.74, 0.44, 0.18)
        part("mid", 0.5, 0.56, 0.56, 0.44, 0.22)
        part("tip", 0.5, 0.64, 0.42, 0.42, 0.14, 45)
    elseif nm == "sword" or nm == "attack" or nm == "weapon" then
        part("blade", 0.58, 0.40, 0.16, 0.74, 0.24, 45)
        part("guard", 0.36, 0.64, 0.44, 0.13, 0.35, 45)
        part("hilt", 0.23, 0.77, 0.14, 0.24, 0.30, 45)
    elseif nm == "search" or nm == "find" then
        part("lens", 0.42, 0.42, 0.56, 0.56, 0.50, 0, col, 1, true)
        part("handle", 0.72, 0.72, 0.16, 0.38, 0.40, -45)
    elseif nm == "lock" then
        part("shackle", 0.5, 0.30, 0.44, 0.38, 0.50, 0, col, 1, true)
        part("body", 0.5, 0.64, 0.68, 0.46, 0.18)
        part("key", 0.5, 0.64, 0.14, 0.18, 0.40, 0, dark)
    elseif nm == "trophy" then
        part("cup", 0.5, 0.36, 0.62, 0.46, 0.28)
        part("stem", 0.5, 0.66, 0.18, 0.24, 0.15)
        part("base", 0.5, 0.82, 0.56, 0.16, 0.25)
    elseif nm == "play" then
        part("tri", 0.52, 0.5, 0.54, 0.54, 0.14, 45)
    elseif nm == "plus" or nm == "add" then
        part("h", 0.5, 0.5, 0.82, 0.20, 0.40)
        part("v", 0.5, 0.5, 0.20, 0.82, 0.40)
    elseif nm == "minus" then
        part("h", 0.5, 0.5, 0.82, 0.20, 0.40)
    elseif nm == "check" or nm == "ok" then
        part("a", 0.33, 0.60, 0.34, 0.17, 0.38, 45)
        part("b", 0.60, 0.47, 0.58, 0.17, 0.38, -45)
    elseif nm == "arrow_r" then
        part("stem", 0.42, 0.5, 0.56, 0.18, 0.35)
        part("u", 0.64, 0.38, 0.34, 0.18, 0.35, 45)
        part("d", 0.64, 0.62, 0.34, 0.18, 0.35, -45)
    elseif nm == "arrow_l" then
        part("stem", 0.58, 0.5, 0.56, 0.18, 0.35)
        part("u", 0.36, 0.38, 0.34, 0.18, 0.35, -45)
        part("d", 0.36, 0.62, 0.34, 0.18, 0.35, 45)
    elseif nm == "home" then
        part("roof", 0.5, 0.38, 0.62, 0.62, 0.12, 45)
        part("base", 0.5, 0.64, 0.64, 0.44, 0.10)
        part("door", 0.5, 0.72, 0.20, 0.28, 0.12, 0, dark)
    else
        part("badge", 0.5, 0.5, 0.62, 0.62, 0.24, 45)
    end
    return holder
end
"#,
        );
    }
    if need_attach_art {
        helpers.push_str(
            r#"local function attachArt(parent: GuiObject, rawUrl: string, z: number, slice: Rect?, sliceScale: number?)
    local u = resolveImg(rawUrl)
    if u == "" then return end
    local im: ImageLabel = makeEl("ImageLabel", "Art", parent, 0.5, 0.5, 1, 1, z, false)
    im.BackgroundTransparency = 1; im.Image = u
    if slice then
        im.ScaleType = Enum.ScaleType.Slice; im.SliceCenter = slice
        if sliceScale and sliceScale > 0 then im.SliceScale = sliceScale end
    else
        im.ScaleType = Enum.ScaleType.Fit
    end
end
"#,
        );
    }
    if need_watermark {
        helpers.push_str(
            r#"local function addWatermark(parent: GuiObject, name: string, rawUrl: string, z: number)
    local u = resolveImg(rawUrl)
    if u == "" then return end
    local wm: ImageLabel = makeEl("ImageLabel", name, parent, 0.14, 0.72, 0.30, 0.78, z, false)
    wm.BackgroundTransparency = 1; wm.ScaleType = Enum.ScaleType.Fit; wm.Image = u
    wm.ImageTransparency = 0.52; wm.ImageColor3 = Color3.fromRGB(15, 15, 25); wm.Rotation = -12
    local ar = wm:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
    ar.AspectRatio = 1; ar.Parent = wm
end
"#,
        );
    }
    if need_mk_label {
        helpers.push_str(
            r#"local function mkLabel(name: string, parent: Instance, cx: number, cy: number, w: number, h: number, z: number, txt: string, fg: Color3, sc: Color3, al: Enum.TextXAlignment, tStroke: number?): TextLabel
    local l: TextLabel = makeEl("TextLabel", name, parent, cx, cy, w, h, z, false)
    l.BackgroundTransparency = 1; l.Text = txt; l.FontFace = THEME_FONT; l.TextColor3 = fg; l.TextXAlignment = al
    if string.find(txt, "<font ", 1, true) then l.RichText = true end
    l.TextScaled = true
    if tStroke and tStroke > 0 then addTextStroke(l, fg, sc, tStroke) end
    return l
end
"#,
        );
    }
    if need_mk_btn {
        helpers.push_str(
            r#"local function mkBtn(nm: string, p: Instance, cx: number, cy: number, w: number, h: number, z: number, txt: string, c1: Color3, c2: Color3, brd: Color3, rad: number, st: number, rb: boolean, an: string, img: string, fg: Color3?, tStroke: number?, grot: number?): TextButton
    local b: TextButton = makeEl("TextButton", nm, p, cx, cy, w, h, z, true)
    b.BackgroundTransparency = 1; b.AutoButtonColor = false; b.ClipsDescendants = true; b.Text = ""; b.FontFace = THEME_FONT
    addCorner(b, rad); addStroke(b, brd, st, Enum.ApplyStrokeMode.Border)
    local bg = Instance.new("Frame")
    bg.Name = "BgFill"; bg.AnchorPoint = Vector2.new(0.5, 0.5); bg.Position = UDim2.fromScale(0.5, 0.5)
    bg.Size = UDim2.fromScale(1, 1); bg.BackgroundColor3 = Color3.fromRGB(255, 255, 255); bg.BorderSizePixel = 0
    bg.ClipsDescendants = true; bg.ZIndex = z; bg.Active = false; bg.Parent = b
    addCorner(bg, rad); addGrad(bg, c1, c2, rb, grot)
    local txtCol = fg or Color3.fromRGB(255, 255, 255)
    local u = resolveImg(img)
    if u ~= "" then
        local ic: ImageLabel = makeEl("ImageLabel", "Icon", b, 0.22, 0.5, 0.30, 0.72, z + 4, false)
        ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit; ic.Image = u
        local iar = Instance.new("UIAspectRatioConstraint"); iar.AspectRatio = 1; iar.Parent = ic
        if txt ~= "" then mkLabel("Label", b, 0.64, 0.5, 0.58, 0.70, z + 4, txt, txtCol, brd, Enum.TextXAlignment.Center, tStroke) end
    elseif txt ~= "" then
        mkLabel("Label", b, 0.5, 0.5, 0.86, 0.72, z + 4, txt, txtCol, brd, Enum.TextXAlignment.Center, tStroke)
    end
    if an ~= "" then b:SetAttribute("Anim", an) end
    return b
end
"#,
        );
    }
    if need_mk_txt {
        helpers.push_str(
            r#"local function mkTxt(nm: string, p: Instance, cx: number, cy: number, w: number, h: number, z: number, txt: string, fg: Color3, outc: Color3, al: Enum.TextXAlignment, isB: boolean, c1: Color3, c2: Color3, rad: number, st: number, an: string, img: string, tStroke: number?, grot: number?): GuiObject
    if isB then
        local box: Frame = makeEl("Frame", nm, p, cx, cy, w, h, z, false)
        box.BackgroundTransparency = 1; box.ClipsDescendants = true
        addCorner(box, rad); addStroke(box, outc, st, Enum.ApplyStrokeMode.Border)
        local bg = Instance.new("Frame")
        bg.Name = "BgFill"; bg.AnchorPoint = Vector2.new(0.5, 0.5); bg.Position = UDim2.fromScale(0.5, 0.5)
        bg.Size = UDim2.fromScale(1, 1); bg.BackgroundColor3 = Color3.fromRGB(255, 255, 255); bg.BorderSizePixel = 0
        bg.ClipsDescendants = true; bg.ZIndex = z; bg.Active = false; bg.Parent = box
        addCorner(bg, rad); addGrad(bg, c1, c2, false, grot)
        if resolveImg(img) ~= "" then attachArt(box, img, z + 1, nil) end
        if txt ~= "" then mkLabel("Label", box, 0.5, 0.5, 0.88, 0.80, z + 4, txt, fg, outc, al, tStroke) end
        if an ~= "" then box:SetAttribute("Anim", an) end
        return box
    end
    local t: TextLabel = makeEl("TextLabel", nm, p, cx, cy, w, h, z, false)
    t.BackgroundTransparency = 1; t.Text = txt; t.FontFace = THEME_FONT; t.TextColor3 = fg; t.TextXAlignment = al
    if string.find(txt, "<font ", 1, true) then t.RichText = true end
    t.TextScaled = true
    if tStroke and tStroke > 0 then addTextStroke(t, fg, outc, tStroke) end
    if resolveImg(img) ~= "" then attachArt(t, img, z + 1, nil) end
    if an ~= "" then t:SetAttribute("Anim", an) end
    return t
end
"#,
        );
    }
    if need_mk_img {
        helpers.push_str(
            r#"local function mkImg(nm: string, p: Instance, cx: number, cy: number, w: number, h: number, z: number, pr: string, rawUrl: string, slice: Rect?, an: string, scaleMode: string?, hasAspect: boolean?, sliceScale: number?): ImageLabel
    local im: ImageLabel = makeEl("ImageLabel", nm, p, cx, cy, w, h, z, false)
    im.BackgroundTransparency = 1; im:SetAttribute("MeshForgePreset", pr)
    local u = resolveImg(rawUrl)
    im.Image = u
    local sm = scaleMode or (if slice then "slice" else "fit")
    if sm == "slice" then
        im.ScaleType = Enum.ScaleType.Slice
        if slice then im.SliceCenter = slice end
        if sliceScale and sliceScale > 0 then im.SliceScale = sliceScale end
    elseif sm == "stretch" then
        im.ScaleType = Enum.ScaleType.Stretch
    elseif sm == "crop" then
        im.ScaleType = Enum.ScaleType.Crop
    elseif sm == "tile" then
        im.ScaleType = Enum.ScaleType.Tile
    else
        im.ScaleType = Enum.ScaleType.Fit
    end
    if hasAspect then
        local iar = im:FindFirstChildOfClass("UIAspectRatioConstraint") or Instance.new("UIAspectRatioConstraint")
        iar.AspectRatio = 1; iar.Parent = im
    end
    if an ~= "" then im:SetAttribute("Anim", an) end
    return im
end
"#,
        );
    }
    if need_mk_bar {
        helpers.push_str(
            r#"local function mkBar(nm: string, p: Instance, cx: number, cy: number, w: number, h: number, z: number, pct: number, acc: Color3, bgCol: Color3, brd: Color3, rad: number, st: number, txt: string, fg: Color3, tStroke: number?): Frame
    local b: Frame = makeEl("Frame", nm, p, cx, cy, w, h, z, false)
    local clampedPct = math.clamp(pct, 0, 1)
    b.BackgroundColor3 = bgCol; b.ClipsDescendants = true; b:SetAttribute("MFKind", "bar"); b:SetAttribute("Value", clampedPct)
    addCorner(b, rad); addStroke(b, brd, st, Enum.ApplyStrokeMode.Border); addPad(b, 0.012, 0.10)
    local fl: Frame = findOrNew("Frame", "Fill", b)
    fl.AnchorPoint = Vector2.new(0, 0.5); fl.Position = UDim2.fromScale(0, 0.5)
    fl.Size = UDim2.fromScale(clampedPct, 1); fl.BorderSizePixel = 0; fl.Active = false; fl.ZIndex = z + 1
    fl.BackgroundColor3 = Color3.fromRGB(255, 255, 255); addCorner(fl, rad)
    addGrad(fl, acc:Lerp(Color3.new(1, 1, 1), 0.16), acc:Lerp(Color3.new(0, 0, 0), 0.14), false, 90)
    if txt ~= "" then mkLabel("Label", b, 0.5, 0.5, 0.90, 0.72, z + 2, txt, fg, Color3.fromRGB(9, 17, 31), Enum.TextXAlignment.Center, tStroke or 0.085) end
    return b
end
"#,
        );
    }
    (helpers, need_resolve_img, need_uis)
}
