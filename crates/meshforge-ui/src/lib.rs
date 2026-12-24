// MeshForge Figma-Style Game UI Maker — Parallel 3D Icon Renderer, UI Micro-DSL & Multi-Format Pack Exporter

mod audit;
mod draw;
mod draw_widgets;
mod dsl;
pub mod dual_preview;
mod engine_export;
mod export_web;
mod font;
mod food_store_tpl;
mod fx;
mod icons2d;
pub mod layout;
mod prep_icons;
mod roblox_bundle;
mod roblox_layers;
mod roblox_patch;
mod roblox_prod;
mod roblox_rbxmx;
mod roblox_runtime;
mod roblox_script;
mod roblox_studio_stage;
mod shapes;
mod templates;
mod ttf;
mod types;
mod ui_import;
mod ui_import_tree;

pub use meshforge_engine::roblox_assets::{
    self, build_asset_ids_luau, merge_and_write_asset_ids_luau, merge_and_write_asset_ids_section,
};
pub use meshforge_engine::textures::img_decode;
pub use audit::{audit_ui_safe_areas, audit_ui_spec, autofix_ui_spec, diff_ui_vs_ref};
#[allow(unused_imports)]
pub use audit::UiAuditIssue;
pub use dsl::{build_ui_from_dsl, exec_ui_dsl, exec_ui_dsl_with_base, UI_COMPACT_SPEC};
#[allow(unused_imports)]
pub use dual_preview::{
    adapt_spec_to_viewport, adapt_spec_to_viewport_with_insets,
    render_dual_roblox_preview_png, render_dual_roblox_preview_png_with_safe_area,
};
pub use prep_icons::{clean_icon_chroma, run_prep_icons, PrepIconsOptions};
pub use roblox_bundle::{
    build_roblox_ui_bundle_luau, build_roblox_ui_bundle_rbxmx,
    build_roblox_ui_bundle_rbxmx_with_view_assets, UiBundleView,
};
pub use roblox_patch::extract_component_spec;
pub use roblox_script::{
    analyze_roblox_transform, build_roblox_import_luau,
    build_roblox_import_luau_with_assets, build_roblox_import_luau_with_options,
    build_roblox_studio_plugin_luau, collect_spec_asset_map,
    RobloxUiExportOptions,
};
pub use roblox_studio_stage::{
    detect_roblox_studio_content_dir, detect_roblox_studio_plugins_dir,
    install_roblox_studio_plugin, stage_bundle_ui_for_studio,
    stage_single_ui_for_studio, StagedAssetEntry, StudioStageReport,
};
#[allow(unused_imports)]
pub use shapes::{export_spec_shapes_to_dir, rasterize_layer_shape_png, RasterizedShape};
#[allow(unused_imports)]
pub use templates::{get_ui_template, list_ui_templates};
#[allow(unused_imports)]
pub use types::{list_ui_formats, list_ui_themes, UiGridSpec, UiLayer, UiTheme};
#[allow(unused_imports)]
pub use ui_import::{import_roblox_ui, spec_to_uidsl, UiImportResult};
#[allow(unused_imports)]
pub use ui_import_tree::{import_polaris_ui_tree, UiImportTreeResult};
#[allow(unused_imports)]
pub use img_decode::{decode_image_rgba, decode_png_rgba, encode_base64};

use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use meshforge_engine::lod::ZipBuilder;
use meshforge_engine::presets::get_preset_dsl;
use meshforge_engine::render::{encode_animated_gif, render_icon_png_alpha, render_icon_rgba_alpha};
use meshforge_engine::scene::SceneEngine;
use meshforge_engine::textures::encode_png;
use draw::{compose_ui_document, compose_ui_document_at, RenderedIcon};
use engine_export::{build_godot_ui_tscn, build_ue5_umg_export, build_unity_ui_uxml_uss, grid_start_y};
use export_web::{build_design_tokens, build_ui_responsive_html, build_ui_svg};
use roblox_rbxmx::build_roblox_ui_rbxmx_animated;

struct IconCache {
    map: HashMap<(String, u32), Arc<Vec<u8>>>,
    order: VecDeque<(String, u32)>,
}

fn icon_png_cache() -> &'static Mutex<IconCache> {
    static CACHE: OnceLock<Mutex<IconCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(IconCache { map: HashMap::new(), order: VecDeque::new() }))
}

fn apply_icon_orbit(eng: &mut SceneEngine, yaw_deg: f32, pitch_deg: f32) {
    if yaw_deg.abs() < 0.05 && pitch_deg.abs() < 0.05 { return; }
    let t = eng.state.camera.target;
    let p = eng.state.camera.pos;
    let dx = p[0] - t[0];
    let dy = p[1] - t[1];
    let dz = p[2] - t[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(0.2);
    let yaw = dx.atan2(dz) + yaw_deg.to_radians();
    let pitch = ((dy / dist).clamp(-0.98, 0.98).asin() + pitch_deg.to_radians()).clamp(-1.45, 1.45);
    let cp = pitch.cos();
    eng.state.camera.pos = [t[0] + yaw.sin() * cp * dist, t[1] + pitch.sin() * dist, t[2] + yaw.cos() * cp * dist];
}

fn build_card_engine(preset: Option<&str>, dsl: Option<&str>, yaw: f32, pitch: f32) -> SceneEngine {
    let mut eng = SceneEngine::empty();
    if let Some(code) = dsl {
        let trimmed = code.trim();
        if !trimmed.is_empty() {
            // Allow single quotes inside inline UI `dsl="..."` for sdf/loft/spline/extrude2d specs!
            let normalized = trimmed.replace('\'', "\"");
            let has_cam = normalized.split(|c| c == ';' || c == '\n').any(|s| {
                let t = s.trim_start().to_ascii_lowercase();
                t.starts_with("cam ") || t == "cam"
            });
            eng.exec(&normalized);
            if !has_cam && !eng.state.objects.is_empty() {
                eng.exec("cam auto icon");
            }
            apply_icon_orbit(&mut eng, yaw, pitch);
            return eng;
        }
    }
    if let Some(pname) = preset {
        if let Some(pdsl) = get_preset_dsl(pname) {
            eng.exec(pdsl);
        }
    }
    apply_icon_orbit(&mut eng, yaw, pitch);
    eng
}

#[allow(dead_code)]
pub fn render_cached_preset_icon_png(preset: &str, res: u32) -> Arc<Vec<u8>> {
    render_cached_preset_icon_png_ex(preset, res, 0.0, 0.0)
}

pub fn render_cached_preset_icon_png_ex(preset: &str, res: u32, yaw: f32, pitch: f32) -> Arc<Vec<u8>> {
    let r = res.clamp(64, 512);
    let key = (format!("p:{}:{:.0}:{:.0}", preset, yaw, pitch), r);
    if let Ok(g) = icon_png_cache().lock() {
        if let Some(hit) = g.map.get(&key) { return Arc::clone(hit); }
    }
    let eng = build_card_engine(Some(preset), None, yaw, pitch);
    let png = Arc::new(render_icon_png_alpha(&eng, r, r));
    if let Ok(mut g) = icon_png_cache().lock() {
        if g.map.len() >= 96 {
            if let Some(old) = g.order.pop_front() { g.map.remove(&old); }
        }
        g.order.push_back(key.clone());
        g.map.insert(key, Arc::clone(&png));
    }
    png
}

#[allow(dead_code)]
pub fn render_cached_dsl_icon_png(dsl: &str, res: u32) -> Arc<Vec<u8>> {
    render_cached_dsl_icon_png_ex(dsl, res, 0.0, 0.0)
}

pub fn render_cached_dsl_icon_png_ex(dsl: &str, res: u32, yaw: f32, pitch: f32) -> Arc<Vec<u8>> {
    let r = res.clamp(64, 512);
    let trimmed = dsl.trim();
    let key = (format!("d:{}:{:.0}:{:.0}", trimmed, yaw, pitch), r);
    if let Ok(g) = icon_png_cache().lock() {
        if let Some(hit) = g.map.get(&key) { return Arc::clone(hit); }
    }
    let eng = build_card_engine(None, Some(trimmed), yaw, pitch);
    let png = Arc::new(render_icon_png_alpha(&eng, r, r));
    if let Ok(mut g) = icon_png_cache().lock() {
        if g.map.len() >= 96 {
            if let Some(old) = g.order.pop_front() { g.map.remove(&old); }
        }
        g.order.push_back(key.clone());
        g.map.insert(key, Arc::clone(&png));
    }
    png
}

fn layer_needs_3d_icon(l: &UiLayer) -> bool {
    if !l.visible { return false; }
    if l.kind == "icon3d" { return true; }
    matches!(l.kind.as_str(), "slot" | "skill_node") && (l.preset.as_deref().map(|s| !s.is_empty()).unwrap_or(false) || l.dsl.as_deref().map(|s| !s.is_empty()).unwrap_or(false))
}

struct IconRgbaCache {
    entries: Vec<(String, Arc<RenderedIcon>, usize)>,
    total_bytes: usize,
    max_bytes: usize,
}

fn icon_rgba_cache() -> &'static Mutex<IconRgbaCache> {
    static CACHE: OnceLock<Mutex<IconRgbaCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(IconRgbaCache {
        entries: Vec::with_capacity(64),
        total_bytes: 0,
        max_bytes: 24 * 1024 * 1024,
    }))
}

fn render_cached_icon_rgba(preset: Option<&str>, dsl: Option<&str>, res: u32, yaw: f32, pitch: f32) -> Arc<RenderedIcon> {
    let key = if let Some(code) = dsl.filter(|s| !s.trim().is_empty()) {
        format!("d:{}:{}:{:.0}:{:.0}", code.trim(), res, yaw, pitch)
    } else if let Some(p) = preset {
        format!("p:{}:{}:{:.0}:{:.0}", p, res, yaw, pitch)
    } else {
        return Arc::new(RenderedIcon::empty());
    };
    if let Ok(mut g) = icon_rgba_cache().lock() {
        if let Some(pos) = g.entries.iter().position(|(k, _, _)| *k == key) {
            let e = g.entries.remove(pos);
            let arc = Arc::clone(&e.1);
            g.entries.push(e);
            return arc;
        }
    }
    let eng = build_card_engine(preset, dsl, yaw, pitch);
    let rgba = render_icon_rgba_alpha(&eng, res, res);
    let bytes = rgba.len();
    let arc = Arc::new(RenderedIcon::from_rgba(res, res, rgba));
    if let Ok(mut g) = icon_rgba_cache().lock() {
        while !g.entries.is_empty() && (g.entries.len() >= 64 || g.total_bytes + bytes > g.max_bytes) {
            let old = g.entries.remove(0);
            g.total_bytes = g.total_bytes.saturating_sub(old.2);
        }
        if bytes <= g.max_bytes {
            g.total_bytes += bytes;
            g.entries.push((key, Arc::clone(&arc), bytes));
        }
    }
    arc
}

fn render_all_icons(spec: &UiGridSpec) -> (Vec<Arc<RenderedIcon>>, Vec<Option<Arc<RenderedIcon>>>) {
    let card_res = (spec.cell_w.max(spec.cell_h) as f32 * 1.15).round().clamp(128.0, 448.0) as u32;
    let mut jobs: Vec<(bool, usize, Option<String>, Option<String>, u32, f32, f32)> = Vec::new();
    for (i, c) in spec.cards.iter().enumerate() {
        jobs.push((true, i, c.preset.clone(), c.dsl.clone(), card_res, c.yaw, c.pitch));
    }
    for (i, l) in spec.layers.iter().enumerate() {
        if layer_needs_3d_icon(l) {
            let res = (l.w.max(l.h) as u32).clamp(128, 512);
            jobs.push((false, i, l.preset.clone(), l.dsl.clone(), res, l.yaw, l.pitch));
        }
    }

    let card_slots: Mutex<Vec<Option<Arc<RenderedIcon>>>> = Mutex::new((0..spec.cards.len()).map(|_| None).collect());
    let layer_slots: Mutex<Vec<Option<Arc<RenderedIcon>>>> = Mutex::new((0..spec.layers.len()).map(|_| None).collect());

    let ext_jobs: Vec<(usize, Option<String>, Option<String>)> = spec
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| l.visible && (l.image_path.is_some() || l.image_b64.is_some()))
        .map(|(i, l)| (i, l.image_path.clone(), l.image_b64.clone()))
        .collect();
    if !ext_jobs.is_empty() {
        meshforge_engine::pool::parallel_for(ext_jobs.len(), |j| {
            let (i, ref path_opt, ref b64_opt) = ext_jobs[j];
            if let Some(ref p) = path_opt {
                if let Ok(bytes) = std::fs::read(p.trim()) {
                    if let Some((w, h, rgba)) = img_decode::decode_image_rgba(&bytes) {
                        let ic = Arc::new(RenderedIcon::from_rgba(w, h, rgba));
                        if let Ok(mut g) = layer_slots.lock() { g[i] = Some(ic); }
                        return;
                    }
                }
            }
            if let Some(ref b64) = b64_opt {
                if let Some(bytes) = img_decode::decode_base64(b64) {
                    if let Some((w, h, rgba)) = img_decode::decode_image_rgba(&bytes) {
                        let ic = Arc::new(RenderedIcon::from_rgba(w, h, rgba));
                        if let Ok(mut g) = layer_slots.lock() { g[i] = Some(ic); }
                    }
                }
            }
        });
    }

    if !jobs.is_empty() {
        meshforge_engine::pool::parallel_for(jobs.len(), |j| {
            let (is_card, idx, ref preset, ref dsl, res, yaw, pitch) = jobs[j];
            let icon = render_cached_icon_rgba(preset.as_deref(), dsl.as_deref(), res, yaw, pitch);
            if is_card {
                if let Ok(mut g) = card_slots.lock() { g[idx] = Some(icon); }
            } else if let Ok(mut g) = layer_slots.lock() {
                g[idx] = Some(icon);
            }
        });
    }

    let empty_icon = Arc::new(RenderedIcon::empty());
    let cards = card_slots
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .map(|o| o.unwrap_or_else(|| Arc::clone(&empty_icon)))
        .collect();
    let layers = layer_slots.into_inner().unwrap_or_default();
    (cards, layers)
}

fn resolved_spec(spec: &UiGridSpec) -> UiGridSpec {
    let mut resolved = spec.clone();
    layout::resolve_retained_layouts(&mut resolved);
    resolved
}

pub fn render_ui_grid_rgba(spec: &UiGridSpec) -> (u32, u32, Vec<u8>) {
    let resolved = resolved_spec(spec);
    let (card_icons, layer_icons) = render_all_icons(&resolved);
    compose_ui_document(&resolved, &card_icons, &layer_icons)
}

pub fn render_ui_grid_png(spec: &UiGridSpec) -> Vec<u8> {
    let (w, h, rgba) = render_ui_grid_rgba(spec);
    encode_png(w, h, &rgba)
}

pub fn export_ui_svg(spec: &UiGridSpec) -> String {
    let resolved = resolved_spec(spec);
    let (card_icons, layer_icons) = render_all_icons(&resolved);
    let (w, h) = compute_ui_dimensions(&resolved);
    build_ui_svg(&resolved, w, h, &card_icons, &layer_icons)
}

pub fn export_ui_html(spec: &UiGridSpec) -> String {
    let resolved = resolved_spec(spec);
    let (card_icons, layer_icons) = render_all_icons(&resolved);
    let (w, h) = compute_ui_dimensions(&resolved);
    let card_uris: Vec<String> = card_icons.iter().map(|ic| {
        format!("data:image/png;base64,{}", encode_base64(&encode_png(ic.w, ic.h, &ic.rgba)))
    }).collect();
    let mut layer_uris = HashMap::new();
    for (i, opt) in layer_icons.iter().enumerate() {
        if let Some(ic) = opt {
            layer_uris.insert(i, format!("data:image/png;base64,{}", encode_base64(&encode_png(ic.w, ic.h, &ic.rgba))));
        }
    }
    build_ui_responsive_html(&resolved, w, h, &card_uris, &layer_uris)
}

#[allow(dead_code)]
pub fn export_ui_engine_bundle(spec: &UiGridSpec) -> (String, String, String, String, String) {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    let card_files: Vec<String> = resolved.cards.iter().enumerate().map(|(i, _)| format!("icons/{:02}.png", i + 1)).collect();
    let layer_files: Vec<(usize, String)> = resolved.layers.iter().enumerate()
        .filter(|(_, l)| layer_needs_3d_icon(l) || l.kind == "image")
        .map(|(i, l)| (i, format!("icons/layer_{:02}_{}.png", i + 1, l.id)))
        .collect();
    let gd = build_godot_ui_tscn(&resolved, w, h, &card_files, &layer_files);
    let (uxml, uss) = build_unity_ui_uxml_uss(&resolved, w, h, &card_files, &layer_files);
    let (umg_json, umg_py) = build_ue5_umg_export(&resolved, w, h, &card_files, &layer_files);
    (gd, uxml, uss, umg_json, umg_py)
}

pub fn compute_ui_dimensions(spec: &UiGridSpec) -> (u32, u32) {
    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let hdr_h = if spec.header.is_some() { 64 } else { 0 };
    let tab_h = if spec.tab_bar.is_some() { 44 } else { 0 };
    let foot_h = if spec.footer.is_some() { 96 } else { 0 };
    let grid_rows = if spec.cards.is_empty() { 0 } else { (spec.cards.len() as u32 + cols - 1) / cols };
    let grid_h = if grid_rows > 0 { grid_rows * ch + (grid_rows - 1) * gap } else { 0 };
    let auto_w = pad * 2 + cols * cw + (cols - 1) * gap;
    let mut auto_h = pad * 2 + grid_h;
    if hdr_h > 0 { auto_h += hdr_h + gap; }
    if tab_h > 0 { auto_h += tab_h + gap; }
    if foot_h > 0 { auto_h += foot_h + gap; }
    let w = spec.canvas_w.map(|v| v.clamp(256, 3840)).unwrap_or(auto_w);
    let h = spec.canvas_h.map(|v| v.clamp(256, 2160)).unwrap_or(auto_h.max(256));
    (w, h)
}

pub fn parse_asset_map_arg(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() { return map; }
    let text = if std::path::Path::new(trimmed).exists() {
        std::fs::read_to_string(trimmed).unwrap_or_default()
    } else {
        trimmed.to_string()
    };
    if let Ok(json_map) = serde_json::from_str::<HashMap<String, String>>(&text) {
        for (k, v) in json_map {
            let norm = if v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() { format!("rbxassetid://{}", v) } else { v };
            map.insert(k, norm);
        }
        return map;
    }
    for part in text.split([',', ';']) {
        if let Some((k, v)) = part.split_once('=') {
            let kt = k.trim();
            let vt = v.trim();
            if !kt.is_empty() && !vt.is_empty() {
                let norm = if vt.chars().all(|c| c.is_ascii_digit()) { format!("rbxassetid://{}", vt) } else { vt.to_string() };
                map.insert(kt.to_string(), norm);
            }
        }
    }
    map
}

#[allow(dead_code)]
pub fn export_roblox_luau(spec: &UiGridSpec) -> String {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    build_roblox_import_luau(&resolved, w, h)
}

pub fn export_roblox_luau_with_assets(spec: &UiGridSpec, asset_map: &HashMap<String, String>) -> String {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    build_roblox_import_luau_with_assets(&resolved, w, h, asset_map)
}

pub fn export_roblox_luau_with_options(
    spec: &UiGridSpec,
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    build_roblox_import_luau_with_options(&resolved, w, h, asset_map, opts)
}

#[allow(dead_code)]
pub fn export_roblox_rbxmx(spec: &UiGridSpec) -> String {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    build_roblox_ui_rbxmx_animated(&resolved, w, h)
}

pub fn export_roblox_rbxmx_with_assets(spec: &UiGridSpec, asset_map: &HashMap<String, String>) -> String {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    roblox_rbxmx::build_roblox_ui_rbxmx_with_assets(&resolved, w, h, asset_map)
}

pub fn export_roblox_rbxmx_with_options(
    spec: &UiGridSpec,
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    let resolved = resolved_spec(spec);
    let (w, h) = compute_ui_dimensions(&resolved);
    roblox_rbxmx::build_roblox_ui_rbxmx_with_options(&resolved, w, h, asset_map, opts)
}

/// Returns widget descriptions for every visible `image` / `icon3d` (or `image_path`-backed) layer
/// that does not resolve to a valid `rbxassetid://` (or `rbxthumb://`) URL in `asset_map`.
pub fn find_missing_roblox_image_assets(spec: &UiGridSpec, asset_map: &HashMap<String, String>) -> Vec<String> {
    let mut missing = Vec::new();
    for l in &spec.layers {
        if !l.visible || l.w <= 0 || l.h <= 0 {
            continue;
        }
        let needs_img = matches!(l.kind.as_str(), "image" | "icon3d") || l.image_path.is_some();
        if !needs_img {
            continue;
        }
        let url = roblox_layers::resolve_layer_image(l, asset_map).trim();
        let ok = !url.is_empty()
            && (url.starts_with("rbxassetid://") || url.starts_with("rbxthumb://") || url.starts_with("http://") || url.starts_with("https://"));
        if !ok {
            let src = l.image_path.as_deref()
                .or(l.preset.as_deref())
                .unwrap_or("no_source");
            missing.push(format!("{} ({})", l.id, src));
        }
    }
    missing
}

pub fn export_roblox_luau_with_cloud_upload(
    spec: &UiGridSpec,
    cfg: &meshforge_engine::roblox_cloud::RobloxCloudConfig,
) -> Result<(String, HashMap<String, String>), String> {
    export_roblox_luau_with_cloud_upload_ex(spec, cfg, &RobloxUiExportOptions::default())
}

pub fn upload_spec_assets_to_cloud(
    spec: &UiGridSpec,
    cfg: &meshforge_engine::roblox_cloud::RobloxCloudConfig,
    opts: &RobloxUiExportOptions,
    uploaded: &mut HashMap<String, String>,
) -> Result<(), String> {
    let resolved = resolved_spec(spec);
    let spec = &resolved;
    let (card_icons, layer_icons) = render_all_icons(spec);
    for (idx, layer) in spec.layers.iter().enumerate() {
        if !layer.visible { continue; }
        if let Some(ref direct) = layer.asset_id {
            if !direct.is_empty() {
                uploaded.insert(layer.id.clone(), direct.clone());
                continue;
            }
        }
        // Native Nano Banana / FigCraft PNG files (`img="path.png"`): upload raw lossless PNG bytes!
        if let Some(ref img_path) = layer.image_path {
            let trimmed = img_path.trim();
            if !trimmed.is_empty() {
                if let Some(existing_url) = uploaded.get(trimmed).cloned() {
                    uploaded.insert(layer.id.clone(), existing_url);
                    continue;
                }
                match std::fs::read(trimmed) {
                    Ok(raw_png) => {
                        let fname = std::path::Path::new(trimmed)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("ui_piece.png");
                        let res = meshforge_engine::roblox_cloud::upload_asset_bytes(
                            cfg, &format!("MeshForge_{}", layer.id), "Image", fname, "image/png", &raw_png,
                        )?;
                        if !res.rbx_url.contains("rbxassetid://") {
                            return Err(format!("Image upload for '{}' ({}) returned empty/invalid URL '{}'", layer.id, trimmed, res.rbx_url));
                        }
                        uploaded.insert(trimmed.to_string(), res.rbx_url.clone());
                        uploaded.insert(layer.id.clone(), res.rbx_url);
                        continue;
                    }
                    Err(e) => {
                        return Err(format!("Image widget '{}' failed reading '{}': {}", layer.id, trimmed, e));
                    }
                }
            }
        }
        if shapes::layer_needs_shape_raster(layer, opts.rasterize_shapes) {
            if let Some((_, _, png)) = shapes::rasterize_layer_shape_png(layer, &spec.theme) {
                let sname = format!("{}.png", layer.id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect::<String>());
                let res = meshforge_engine::roblox_cloud::upload_asset_bytes(
                    cfg, &format!("MeshForge_Shape_{}", layer.id), "Image", &sname, "image/png", &png,
                )?;
                if !res.rbx_url.contains("rbxassetid://") {
                    return Err(format!("Shape upload for '{}' returned empty/invalid URL '{}'", layer.id, res.rbx_url));
                }
                uploaded.insert(layer.id.clone(), res.rbx_url);
                continue;
            }
        }
        if !layer_needs_3d_icon(layer) && layer.kind != "image" { continue; }
        let cache_key = if let Some(ref p) = layer.preset {
            format!("{}_{:.0}_{:.0}", p, layer.yaw, layer.pitch)
        } else {
            layer.id.clone()
        };
        if let Some(existing_url) = uploaded.get(&cache_key).cloned() {
            uploaded.insert(layer.id.clone(), existing_url);
            continue;
        }
        if let Some(Some(icon)) = layer_icons.get(idx) {
            let png = encode_png(icon.w, icon.h, &icon.rgba);
            let res = meshforge_engine::roblox_cloud::upload_asset_bytes(
                cfg, &format!("MeshForge_{}", cache_key), "Image", &format!("{}.png", cache_key), "image/png", &png,
            )?;
            uploaded.insert(cache_key, res.rbx_url.clone());
            uploaded.insert(layer.id.clone(), res.rbx_url);
        }
    }
    for (idx, card) in spec.cards.iter().enumerate() {
        let key = card.preset.clone().unwrap_or_else(|| format!("card_{}", idx + 1));
        if uploaded.contains_key(&key) { continue; }
        if let Some(icon) = card_icons.get(idx) {
            let png = encode_png(icon.w, icon.h, &icon.rgba);
            let res = meshforge_engine::roblox_cloud::upload_asset_bytes(
                cfg, &format!("MeshForge_{}", key), "Image", &format!("{}.png", key), "image/png", &png,
            )?;
            uploaded.insert(key, res.rbx_url);
        }
    }
    Ok(())
}

pub fn export_roblox_luau_with_cloud_upload_ex(
    spec: &UiGridSpec,
    cfg: &meshforge_engine::roblox_cloud::RobloxCloudConfig,
    opts: &RobloxUiExportOptions,
) -> Result<(String, HashMap<String, String>), String> {
    let resolved = resolved_spec(spec);
    let mut uploaded: HashMap<String, String> = HashMap::new();
    upload_spec_assets_to_cloud(&resolved, cfg, opts, &mut uploaded)?;
    let (w, h) = compute_ui_dimensions(&resolved);
    let luau = build_roblox_import_luau_with_options(&resolved, w, h, &uploaded, opts);
    Ok((luau, uploaded))
}

pub fn render_ui_animated_gif(spec: &UiGridSpec, frames: u32, fps: u32) -> Vec<u8> {
    let resolved = resolved_spec(spec);
    let spec = &resolved;
    let n = frames.clamp(4, 32);
    let delay_cs = (100 / fps.clamp(4, 24)).max(4) as u16;
    let (card_icons, layer_icons) = render_all_icons(spec);
    let mut w = 0u32;
    let mut h = 0u32;
    let mut frames_rgba = Vec::with_capacity(n as usize);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let (fw, fh, rgba) = compose_ui_document_at(spec, &card_icons, &layer_icons, t);
        w = fw;
        h = fh;
        frames_rgba.push(rgba);
    }
    encode_animated_gif(w as u16, h as u16, &frames_rgba, delay_cs)
}

pub fn export_ui_pack_zip(spec: &UiGridSpec) -> Vec<u8> {
    let resolved = resolved_spec(spec);
    let spec = &resolved;
    let (card_icons, layer_icons) = render_all_icons(spec);
    let (sheet_w, sheet_h, sheet_rgba) = compose_ui_document(spec, &card_icons, &layer_icons);
    let sheet_png = encode_png(sheet_w, sheet_h, &sheet_rgba);

    let mut zb = ZipBuilder::new();
    zb.add_bytes("ui_sheet.png", sheet_png);
    zb.add_text("ui_spec.json", serde_json::to_string_pretty(spec).unwrap_or_default());

    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512);
    let ch = spec.cell_h.clamp(96, 512);
    let gap = spec.gap.clamp(2, 32);
    let pad = spec.padding.clamp(6, 48);
    let gy0 = grid_start_y(spec);
    let mut atlas_cards = Vec::with_capacity(spec.cards.len());
    let mut card_files = Vec::with_capacity(spec.cards.len());
    let mut layer_files = Vec::new();
    let mut layer_file_map = HashMap::new();

    for (idx, card) in spec.cards.iter().enumerate() {
        let safe_id: String = card.badge.chars().chain(std::iter::once('_')).chain(card.title.chars())
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
            .collect();
        let fname = format!("icons/{:02}_{}.png", idx + 1, safe_id.trim_matches('_'));
        if let Some(icon) = card_icons.get(idx) {
            zb.add_bytes(&fname, encode_png(icon.w, icon.h, &icon.rgba));
        }
        card_files.push(fname.clone());
        let (c, r) = (idx as u32 % cols, idx as u32 / cols);
        let x = pad + c * (cw + gap);
        let y = gy0 + r * (ch + gap);
        atlas_cards.push(json!({
            "index": idx, "badge": card.badge, "title": card.title,
            "preset": card.preset, "icon_file": fname, "rect": [x, y, cw, ch]
        }));
    }

    for (idx, layer) in spec.layers.iter().enumerate() {
        if layer_needs_3d_icon(layer) || layer.kind == "image" {
            if let Some(Some(icon)) = layer_icons.get(idx) {
                let fname = format!("icons/layer_{:02}_{}.png", idx + 1, layer.id);
                zb.add_bytes(&fname, encode_png(icon.w, icon.h, &icon.rgba));
                layer_file_map.insert(idx, fname.clone());
                layer_files.push((idx, fname));
            }
        }
    }

    let atlas = json!({
        "title": spec.title, "sheet": "ui_sheet.png",
        "width": sheet_w, "height": sheet_h, "cols": cols,
        "format": spec.format, "grid_origin_y": gy0,
        "nine_slice": [14, 14, 14, 14],
        "cards": atlas_cards, "layers": spec.layers
    });
    zb.add_text("atlas.json", serde_json::to_string_pretty(&atlas).unwrap_or_default());
    zb.add_text("ui_vector.svg", build_ui_svg(spec, sheet_w, sheet_h, &card_icons, &layer_icons));
    zb.add_text("ui_preview.html", build_ui_responsive_html(spec, sheet_w, sheet_h, &card_files, &layer_file_map));
    let (tok_json, tok_css) = build_design_tokens(spec, sheet_w, sheet_h);
    zb.add_text("tokens.json", tok_json);
    zb.add_text("tokens.css", tok_css);
    zb.add_text("godot_ui.tscn", build_godot_ui_tscn(spec, sheet_w, sheet_h, &card_files, &layer_files));
    zb.add_text("roblox_ui.rbxmx", build_roblox_ui_rbxmx_animated(spec, sheet_w, sheet_h));
    zb.add_text("roblox_import.luau", build_roblox_import_luau(spec, sheet_w, sheet_h));
    zb.add_text("MeshForgeRobloxPlugin.luau", build_roblox_studio_plugin_luau());
    let (uxml, uss) = build_unity_ui_uxml_uss(spec, sheet_w, sheet_h, &card_files, &layer_files);
    zb.add_text("unity_ui.uxml", uxml);
    zb.add_text("unity_ui.uss", uss);
    let (umg_json, umg_py) = build_ue5_umg_export(spec, sheet_w, sheet_h, &card_files, &layer_files);
    zb.add_text("ue5_umg.json", umg_json);
    zb.add_text("import_umg_ue5.py", umg_py);
    zb.finish()
}

/// Renders a 2x2 UI States & Responsive Contact Sheet PNG:
/// Top-Left: Normal | Top-Right: Hover | Bottom-Left: Pressed | Bottom-Right: Mobile Portrait Reflow.
pub fn render_ui_states_sheet_png(spec: &UiGridSpec) -> Vec<u8> {
    let mut hover_spec = spec.clone();
    let mut pressed_spec = spec.clone();
    for l in &mut hover_spec.layers {
        if matches!(l.kind.as_str(), "button" | "slot" | "toggle" | "skill_node") {
            l.state = "hover".into();
        }
    }
    for l in &mut pressed_spec.layers {
        if matches!(l.kind.as_str(), "button" | "slot" | "toggle" | "skill_node") {
            l.state = "pressed".into();
        }
    }
    let mut mobile_spec = spec.clone();
    mobile_spec.apply_format("mobile_portrait");

    let panels = [
        ("NORMAL", render_ui_grid_rgba(spec)),
        ("HOVER", render_ui_grid_rgba(&hover_spec)),
        ("PRESSED", render_ui_grid_rgba(&pressed_spec)),
        ("MOBILE", render_ui_grid_rgba(&mobile_spec)),
    ];

    let cell_w = 640usize;
    let cell_h = 360usize;
    let pad = 14usize;
    let hdr = 22usize;
    let out_w = cell_w * 2 + pad * 3;
    let out_h = (cell_h + hdr) * 2 + pad * 3;
    let mut buf = vec![0u8; out_w * out_h * 4];
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&[14, 17, 24, 255]);
    }

    for (idx, (label, (sw, sh, src))) in panels.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let ox = pad + col * (cell_w + pad);
        let oy = pad + row * (cell_h + hdr + pad);
        // Header bar background
        for y in oy..(oy + hdr) {
            for x in ox..(ox + cell_w) {
                let di = (y * out_w + x) * 4;
                buf[di..di + 4].copy_from_slice(&[24, 30, 42, 255]);
            }
        }
        {
            let mut canvas = draw::Canvas { w: out_w, h: out_h, px: std::mem::take(&mut buf), clip: None };
            draw::draw_pixel_text(&mut canvas, (ox + 8) as i32, (oy + 5) as i32, label, 2, [226, 232, 240], [10, 14, 22]);
            buf = canvas.px;
        }
        // Fit source inside cell maintaining aspect ratio (letterbox cleanly for mobile portrait)
        let swf = (*sw).max(1) as f32;
        let shf = (*sh).max(1) as f32;
        let scale = (cell_w as f32 / swf).min(cell_h as f32 / shf);
        let dw = (swf * scale).round().max(1.0) as usize;
        let dh = (shf * scale).round().max(1.0) as usize;
        let dx0 = ox + (cell_w.saturating_sub(dw)) / 2;
        let dy0 = oy + hdr + (cell_h.saturating_sub(dh)) / 2;
        for y in 0..dh {
            let sy = ((y as f32 / dh as f32) * shf).floor().min(shf - 1.0) as usize;
            for x in 0..dw {
                let sx = ((x as f32 / dw as f32) * swf).floor().min(swf - 1.0) as usize;
                let si = (sy * (*sw as usize) + sx) * 4;
                let di = ((dy0 + y) * out_w + (dx0 + x)) * 4;
                if si + 3 < src.len() && di + 3 < buf.len() {
                    buf[di..di + 4].copy_from_slice(&src[si..si + 4]);
                }
            }
        }
    }
    encode_png(out_w as u32, out_h as u32, &buf)
}
