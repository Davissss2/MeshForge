use serde_json::{json, Value};
use std::fs;

use crate::export::{export_fbx_binary, FbxExportOptions};
use crate::game_export::{
    build_roblox_skill_luau_split, build_roblox_vfx_pack_luau,
    RobloxSkillExportOptions, RobloxVfxPackOptions,
};
use crate::mcp_roblox::{
    handle_roblox_anim_batch, handle_roblox_model_batch, handle_roblox_vfx_batch,
    import_poses_into_scene, load_cloud_cfg, write_file_auto,
};
use crate::roblox_cloud::upload_file_to_roblox;
use crate::scene::SceneEngine;
use crate::textures::{generate_pbr_from_albedo_ex, PbrFromAlbedoOptions};
use crate::ui_maker::{
    analyze_roblox_transform, build_roblox_studio_plugin_luau,
    export_roblox_luau_with_cloud_upload_ex,
    export_roblox_luau_with_options, export_roblox_rbxmx_with_options,
    merge_and_write_asset_ids_luau, merge_and_write_asset_ids_section, RobloxUiExportOptions,
};
use crate::vfx::{render_vfx_flipbook_png_styled, vfx_template_stack};
use super::{http_call, tool_err, tool_ok, url_encode};

pub(super) fn try_call_roblox_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Option<Value> {
    if !matches!(
        name,
        "roblox_ui_export" | "roblox_ui_import" | "roblox_upload_asset" | "roblox_anim_export" | "roblox_skill_export"
            | "roblox_vfx_export" | "roblox_model_export" | "roblox_install_rig" | "roblox_scene_export"
            | "pbr_from_albedo" | "studio_share" | "studio_feedback" | "prep_vfx"
    ) {
        return None;
    }
    Some(call_roblox_tool(engine, live_addr, name, args))
}

fn call_roblox_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    match name {
        "roblox_ui_import" => handle_roblox_ui_import(args),
        "roblox_ui_export" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let spec = match crate::mcp_ui::resolve_ui_spec(args, "roblox_store") {
                Ok(s) => s,
                Err(e) => return tool_err(e),
            };
            let clean_title: String = spec.title.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
            let raw_mode_opt = args.get("mode").or_else(|| args.get("layout_mode")).and_then(|v| v.as_str()).map(|s| s.to_string());
            let export_mode_str = args.get("export_mode").and_then(|v| v.as_str()).unwrap_or("");
            let view_module = args.get("view_module").and_then(|v| v.as_bool()).unwrap_or(false)
                || export_mode_str.eq_ignore_ascii_case("view_module")
                || export_mode_str.eq_ignore_ascii_case("view")
                || raw_mode_opt.as_deref().map(|m| m.eq_ignore_ascii_case("view_module") || m.eq_ignore_ascii_case("view")).unwrap_or(false);
            let component_arg = args
                .get("component")
                .or_else(|| args.get("target_component"))
                .or_else(|| args.get("panel"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let (patch_bool, patch_kind) = match args.get("patch_mode") {
                Some(Value::Bool(b)) => (*b, if *b { Some("restyle".to_string()) } else { None }),
                Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
                    "component" | "panel" | "module" | "partial" | "patch" => (true, Some("component".to_string())),
                    "merge" | "upsert" => (true, Some("merge".to_string())),
                    "restyle" | "true" | "1" => (true, Some("restyle".to_string())),
                    _ => (false, None),
                },
                _ => {
                    if component_arg.is_some() || args.get("components").and_then(|v| v.as_array()).is_some() {
                        (true, Some("component".to_string()))
                    } else {
                        (false, None)
                    }
                }
            };
            // Multi-panel partial patch export (`components: ["FightPanel", "BiteBanner", "InspectorPanel3D"]`) without overwriting HUDController
            if let Some(comps_arr) = args.get("components").and_then(|v| v.as_array()) {
                let comp_names: Vec<String> = comps_arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
                    .collect();
                if !comp_names.is_empty() {
                    let out_dir_p = args
                        .get("out_dir")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(std::path::PathBuf::from)
                        .or_else(|| polaris_root.map(|pr| std::path::Path::new(pr).join("src/Client/UI")))
                        .or_else(|| args.get("out_luau").and_then(|v| v.as_str()).and_then(|p| std::path::Path::new(p).parent()).filter(|p| !p.as_os_str().is_empty()).map(|p| p.to_path_buf()))
                        .unwrap_or_else(|| std::path::PathBuf::from("."));
                    let mut manual_assets: std::collections::HashMap<String, String> = std::collections::HashMap::new();
                    if let Some(obj) = args.get("assets").and_then(|v| v.as_object()) {
                        for (k, v) in obj {
                            if let Some(s) = v.as_str() {
                                let norm = if s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() { format!("rbxassetid://{}", s) } else { s.to_string() };
                                manual_assets.insert(k.clone(), norm);
                            }
                        }
                    }
                    let mut exported = Vec::new();
                    for cname in &comp_names {
                        if let Err(e) = crate::ui_maker::extract_component_spec(&spec, cname) {
                            return tool_err(e);
                        }
                        let c_opts = RobloxUiExportOptions {
                            layout_mode: raw_mode_opt.clone(),
                            patch_mode: true,
                            patch_kind: Some("component".into()),
                            component: Some(cname.clone()),
                            patch_target: args.get("target_gui").or_else(|| args.get("patch_target")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                            polaris_module: false,
                            view_module: false,
                            surface_face: args.get("face").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            compact: args.get("compact").and_then(|v| v.as_bool()).unwrap_or(false),
                            embed_animator: false,
                            initial_visible: if args.get("start_hidden").and_then(|v| v.as_bool()) == Some(true) {
                                Some(false)
                            } else {
                                args.get("visible").and_then(|v| v.as_bool())
                            },
                            theme_module: args.get("theme_module").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            fullscreen_modal: args.get("fullscreen_modal").and_then(|v| v.as_bool()).unwrap_or(false),
                            canvas_scale: args.get("canvas_scale").and_then(|v| v.as_f64()).map(|f| f as f32),
                            rasterize_shapes: args.get("rasterize_shapes").and_then(|v| v.as_bool()).unwrap_or(false),
                            shared_gui: args.get("shared_gui").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                        };
                        let code = export_roblox_luau_with_options(&spec, &manual_assets, &c_opts);
                        let safe_c: String = cname.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
                        let out_p = out_dir_p.join(format!("{}.luau", safe_c));
                        let out_s = out_p.to_string_lossy().to_string();
                        if let Err(e) = write_file_auto(&out_s, &code) {
                            return tool_err(format!("Write error {}: {}", out_s, e));
                        }
                        exported.push(json!({ "component": cname, "file": out_s, "bytes": code.len() }));
                    }
                    return tool_ok(serde_json::to_string(&json!({
                        "patch_mode": "component",
                        "exported_components": exported
                    })).unwrap_or_default());
                }
            }
            let is_comp_patch = patch_kind.as_deref() == Some("component");
            if is_comp_patch {
                if let Some(ref cname) = component_arg {
                    if let Err(e) = crate::ui_maker::extract_component_spec(&spec, cname) {
                        return tool_err(e);
                    }
                }
            }
            let default_ui_path = if let Some(pr) = polaris_root {
                let base_name = if let Some(ref cn) = component_arg {
                    cn.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
                } else if clean_title.is_empty() {
                    "MainUI".to_string()
                } else {
                    clean_title.clone()
                };
                let fname = if view_module && !is_comp_patch && !base_name.ends_with("View") {
                    format!("{}View.luau", base_name)
                } else {
                    format!("{}.luau", base_name)
                };
                std::path::Path::new(pr)
                    .join("src/Client/UI")
                    .join(fname)
                    .to_string_lossy().to_string()
            } else if let Some(ref cn) = component_arg {
                format!("{}.luau", cn)
            } else if view_module {
                "HUDView.luau".to_string()
            } else {
                "roblox_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_ui_path);
            let upload = args.get("upload_assets").and_then(|v| v.as_bool()).unwrap_or(false);
            let export_opts = RobloxUiExportOptions {
                layout_mode: raw_mode_opt,
                patch_mode: patch_bool,
                patch_kind: patch_kind.clone(),
                component: component_arg.clone(),
                patch_target: args.get("target_gui").or_else(|| args.get("patch_target")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                polaris_module: !view_module && !is_comp_patch && args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some()),
                view_module: view_module && !is_comp_patch,
                surface_face: args.get("face").and_then(|v| v.as_str()).map(|s| s.to_string()),
                compact: args.get("compact").and_then(|v| v.as_bool()).unwrap_or(false),
                embed_animator: if view_module || is_comp_patch { false } else { args.get("embed_animator").and_then(|v| v.as_bool()).unwrap_or(true) },
                initial_visible: match args.get("start_hidden").and_then(|v| v.as_bool()) {
                    Some(true) => Some(false),
                    Some(false) => Some(true),
                    None => args.get("visible").and_then(|v| v.as_bool()),
                },
                theme_module: args.get("theme_module").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                fullscreen_modal: args.get("fullscreen_modal").and_then(|v| v.as_bool()).unwrap_or(false),
                canvas_scale: args.get("canvas_scale").and_then(|v| v.as_f64()).map(|f| f as f32),
                rasterize_shapes: args.get("rasterize_shapes").and_then(|v| v.as_bool()).unwrap_or(false),
                shared_gui: args.get("shared_gui").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            };
            let mut manual_assets: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            if let Some(obj) = args.get("assets").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        let norm = if s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() { format!("rbxassetid://{}", s) } else { s.to_string() };
                        manual_assets.insert(k.clone(), norm);
                    }
                }
            }
            let (mut luau, mut uploaded_map) = if upload {
                let cfg = match load_cloud_cfg(args) {
                    Ok(c) => c,
                    Err(e) => return tool_err(e),
                };
                match export_roblox_luau_with_cloud_upload_ex(&spec, &cfg, &export_opts) {
                    Ok((code, mut map)) => {
                        for (k, v) in manual_assets { map.entry(k).or_insert(v); }
                        (code, map)
                    }
                    Err(e) => return tool_err(format!("Roblox cloud upload failed: {}", e)),
                }
            } else {
                let code = export_roblox_luau_with_options(&spec, &manual_assets, &export_opts);
                (code, manual_assets)
            };
            // Multi-view shared-ScreenGui bundle mode (`ui_bundle: [...]`, `views: [...]`, or `modals` + `shared_gui` / `ui_bundle=true` / `out_rbxmx`)
            let bundle_items_opt = args
                .get("ui_bundle")
                .and_then(|v| v.as_array())
                .or_else(|| args.get("views").and_then(|v| v.as_array()));
            let out_rbxmx_early = args.get("out_rbxmx").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let modals_as_bundle = args.get("modals").and_then(|v| v.as_array()).is_some()
                && (export_opts.shared_gui.is_some()
                    || args.get("ui_bundle").and_then(|v| v.as_bool()) == Some(true)
                    || out_rbxmx_early.is_some());
            if bundle_items_opt.is_some() || modals_as_bundle {
                let mut bundle_views: Vec<crate::ui_maker::UiBundleView> = Vec::new();
                let has_primary = args.get("dsl").is_some()
                    || args.get("dsl_path").is_some()
                    || args.get("file").is_some()
                    || args.get("template").is_some()
                    || args.get("spec_json").is_some();
                if has_primary {
                    let p_mode = export_opts.layout_mode.as_deref().unwrap_or(&spec.layout_mode).to_lowercase();
                    let p_is_modal = p_mode == "modal" || p_mode == "modal_centered" || p_mode == "window";
                    let p_vis = export_opts.initial_visible.unwrap_or(!p_is_modal);
                    let p_name = if !spec.title.trim().is_empty() { spec.title.clone() } else { "HUD".to_string() };
                    for (k, val) in crate::ui_maker::collect_spec_asset_map(&spec, &uploaded_map) {
                        uploaded_map.entry(k).or_insert(val);
                    }
                    bundle_views.push(crate::ui_maker::UiBundleView {
                        name: p_name,
                        spec: spec.clone(),
                        is_modal: p_is_modal,
                        initial_visible: p_vis,
                    });
                }
                let extra_arr = bundle_items_opt
                    .or_else(|| args.get("modals").and_then(|v| v.as_array()))
                    .unwrap();
                for (vi, item) in extra_arr.iter().enumerate() {
                    let v_spec = match crate::mcp_ui::resolve_ui_spec(item, "roblox_store") {
                        Ok(s) => s,
                        Err(e) => return tool_err(format!("Bundle view[{}] error: {}", vi, e)),
                    };
                    let v_name = item
                        .get("name")
                        .or_else(|| item.get("target_gui"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| {
                            if !v_spec.title.is_empty() { v_spec.title.clone() } else { format!("View_{}", vi + 1) }
                        });
                    let raw_m = item
                        .get("mode")
                        .or_else(|| item.get("layout_mode"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_lowercase())
                        .unwrap_or_else(|| {
                            if !v_spec.layout_mode.is_empty() { v_spec.layout_mode.to_lowercase() }
                            else if bundle_items_opt.is_some() && vi == 0 && !has_primary { "hud".into() }
                            else { "modal".into() }
                        });
                    let v_is_modal = !matches!(raw_m.as_str(), "hud" | "hud_fullscreen" | "fullscreen" | "dock");
                    let v_vis = match item.get("start_hidden").and_then(|v| v.as_bool()) {
                        Some(sh) => !sh,
                        None => item.get("visible").and_then(|v| v.as_bool()).unwrap_or(!v_is_modal && raw_m != "dock"),
                    };
                    if upload {
                        let cfg = match load_cloud_cfg(args) {
                            Ok(c) => c,
                            Err(e) => return tool_err(e),
                        };
                        if let Err(e) = crate::ui_maker::upload_spec_assets_to_cloud(&v_spec, &cfg, &export_opts, &mut uploaded_map) {
                            return tool_err(format!("Roblox cloud upload failed for view '{}': {}", v_name, e));
                        }
                    }
                    for (k, val) in crate::ui_maker::collect_spec_asset_map(&v_spec, &uploaded_map) {
                        uploaded_map.entry(k).or_insert(val);
                    }
                    bundle_views.push(crate::ui_maker::UiBundleView {
                        name: v_name,
                        spec: v_spec,
                        is_modal: v_is_modal,
                        initial_visible: v_vis,
                    });
                }
                let shared_name = export_opts
                    .shared_gui
                    .clone()
                    .or_else(|| export_opts.patch_target.clone())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| if !spec.title.trim().is_empty() { spec.title.clone() } else { "GameUI".to_string() });
                let mut b_opts = export_opts.clone();
                if args.get("view_module").is_none() && args.get("polaris_module").is_none() {
                    b_opts.view_module = true;
                }
                let explicit_luau = args.get("out_luau").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
                let write_luau = explicit_luau.is_some() || polaris_root.is_some() || out_rbxmx_early.is_none() || b_opts.view_module && args.get("view_module").and_then(|v| v.as_bool()) == Some(true);
                let bundle_code = crate::ui_maker::build_roblox_ui_bundle_luau(&shared_name, &bundle_views, &uploaded_map, &b_opts);
                let written_luau = if write_luau {
                    if let Err(e) = write_file_auto(out_luau, &bundle_code) {
                        return tool_err(format!("Failed writing {}: {}", out_luau, e));
                    }
                    Some(out_luau)
                } else {
                    None
                };
                let mut rbxmx_bytes = 0usize;
                if let Some(rpath) = out_rbxmx_early {
                    let bundle_rbxmx = crate::ui_maker::build_roblox_ui_bundle_rbxmx(&shared_name, &bundle_views, &uploaded_map, &b_opts);
                    rbxmx_bytes = bundle_rbxmx.len();
                    if let Err(e) = write_file_auto(rpath, &bundle_rbxmx) {
                        return tool_err(format!("Failed writing {}: {}", rpath, e));
                    }
                }
                let shapes_dir_base = args
                    .get("out_dir")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(std::path::PathBuf::from)
                    .or_else(|| out_rbxmx_early.and_then(|p| std::path::Path::new(p).parent()).filter(|p| !p.as_os_str().is_empty()).map(|p| p.to_path_buf()))
                    .or_else(|| std::path::Path::new(out_luau).parent().filter(|p| !p.as_os_str().is_empty()).map(|p| p.to_path_buf()))
                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                let mut total_shapes = Vec::new();
                for bv in &bundle_views {
                    if let Ok(shs) = crate::ui_maker::export_spec_shapes_to_dir(&bv.spec, &shapes_dir_base, b_opts.rasterize_shapes) {
                        for s in shs {
                            total_shapes.push(json!({ "id": s.id, "path": s.abs_path, "w": s.w, "h": s.h, "slice_center": s.slice_center, "slice_scale": s.slice_scale }));
                        }
                    }
                }
                let default_assets = polaris_root.map(|pr| {
                    std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string()
                });
                let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or(default_assets);
                if let Some(apath) = assets_out {
                    let _ = merge_and_write_asset_ids_section(std::path::Path::new(&apath), Some("UI"), &uploaded_map);
                }
                let stage_studio = args.get("stage_studio").and_then(|v| v.as_bool()).unwrap_or(false);
                let studio_content_dir = args.get("studio_content_dir").and_then(|v| v.as_str());
                let stage_report = if stage_studio {
                    match crate::ui_maker::stage_bundle_ui_for_studio(&shared_name, &bundle_views, &uploaded_map, &b_opts, studio_content_dir) {
                        Ok(r) => Some(r),
                        Err(e) => return tool_err(format!("Studio stage failed: {}", e)),
                    }
                } else {
                    None
                };
                let view_names: Vec<&str> = bundle_views.iter().map(|v| v.name.as_str()).collect();
                return tool_ok(serde_json::to_string(&json!({
                    "mode": "ui_bundle",
                    "shared_gui": shared_name,
                    "views": view_names,
                    "out_luau": written_luau,
                    "bytes": bundle_code.len(),
                    "out_rbxmx": out_rbxmx_early,
                    "rbxmx_bytes": rbxmx_bytes,
                    "assets_count": uploaded_map.len(),
                    "shapes": total_shapes,
                    "studio_stage": stage_report,
                })).unwrap_or_default());
            }
            // Optional 1-call multi-modal export (`modals: [{ name, dsl|template|spec_json, mode="modal", visible=false }]`)
            let mut modal_count = 0usize;
            if let Some(modals_arr) = args.get("modals").and_then(|v| v.as_array()) {
                let has_primary = args.get("dsl").is_some() || args.get("template").is_some() || args.get("spec_json").is_some();
                if !has_primary {
                    luau.clear();
                } else if !export_opts.polaris_module {
                    luau = format!("do\n{}\nend\n", luau);
                }
                for (mi, item) in modals_arr.iter().enumerate() {
                    let m_spec = match crate::mcp_ui::resolve_ui_spec(item, "roblox_store") {
                        Ok(s) => s,
                        Err(e) => return tool_err(format!("Modal[{}] error: {}", mi, e)),
                    };
                    let m_name = item.get("name").or_else(|| item.get("target_gui"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| {
                            if !m_spec.title.is_empty() { m_spec.title.clone() } else { format!("Modal_{}", mi + 1) }
                        });
                    let m_mode = item.get("mode").or_else(|| item.get("layout_mode"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("modal")
                        .to_string();
                    let m_vis = match item.get("start_hidden").and_then(|v| v.as_bool()) {
                        Some(sh) => !sh,
                        None => item.get("visible").and_then(|v| v.as_bool()).unwrap_or(false),
                    };
                    let m_opts = RobloxUiExportOptions {
                        layout_mode: Some(m_mode),
                        patch_mode: export_opts.patch_mode,
                        patch_kind: None,
                        component: None,
                        patch_target: Some(m_name.clone()),
                        polaris_module: false,
                        view_module: false,
                        surface_face: export_opts.surface_face.clone(),
                        compact: export_opts.compact,
                        embed_animator: item.get("embed_animator").and_then(|v| v.as_bool()).unwrap_or(false),
                        initial_visible: Some(m_vis),
                        theme_module: item.get("theme_module").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).or_else(|| export_opts.theme_module.clone()),
                        fullscreen_modal: item.get("fullscreen_modal").and_then(|v| v.as_bool()).unwrap_or(export_opts.fullscreen_modal),
                        canvas_scale: item.get("canvas_scale").and_then(|v| v.as_f64()).map(|f| f as f32).or(export_opts.canvas_scale),
                        rasterize_shapes: item.get("rasterize_shapes").and_then(|v| v.as_bool()).unwrap_or(export_opts.rasterize_shapes),
                        shared_gui: export_opts.shared_gui.clone(),
                    };
                    let m_code = export_roblox_luau_with_options(&m_spec, &uploaded_map, &m_opts);
                    for (k, v) in crate::ui_maker::collect_spec_asset_map(&m_spec, &uploaded_map) {
                        uploaded_map.entry(k).or_insert(v);
                    }
                    luau.push_str(&format!("\n-- Modal: {} (Visible={})\ndo\n{}\nend\n", m_name, m_vis, m_code));
                    modal_count += 1;
                }
            }
            let merged_assets = crate::ui_maker::collect_spec_asset_map(&spec, &uploaded_map);
            let uploaded_count = merged_assets.len();
            let missing_images = crate::ui_maker::find_missing_roblox_image_assets(&spec, &merged_assets);
            if upload && !missing_images.is_empty() {
                return tool_err(format!(
                    "upload_assets=true failed: {} image widget(s) missing rbxassetid:// -> [{}]. Verify image files exist and Open Cloud upload succeeded.",
                    missing_images.len(),
                    missing_images.join(", ")
                ));
            }
            if let Some(addr) = live_addr {
                if !merged_assets.is_empty() {
                    if let Ok(abody) = serde_json::to_vec(&merged_assets) {
                        let _ = http_call(addr, "POST", "/api/ui/assets", "application/json", Some(&abody));
                    }
                }
                if let Ok(body) = serde_json::to_vec(&spec) {
                    let _ = http_call(addr, "POST", "/api/ui/roblox.luau", "application/json", Some(&body));
                }
            }
            if let Err(e) = write_file_auto(out_luau, &luau) {
                return tool_err(format!("Failed writing {}: {}", out_luau, e));
            }
            let default_assets = polaris_root.map(|pr| {
                std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string()
            });
            let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or(default_assets);
            if let Some(apath) = assets_out {
                let _ = merge_and_write_asset_ids_section(std::path::Path::new(&apath), Some("UI"), &merged_assets);
            }
            let out_rbxmx_opt = args.get("out_rbxmx").and_then(|v| v.as_str());
            if let Some(rpath) = out_rbxmx_opt {
                if let Err(e) = write_file_auto(rpath, export_roblox_rbxmx_with_options(&spec, &merged_assets, &export_opts)) {
                    return tool_err(format!("Failed writing {}: {}", rpath, e));
                }
            }
            // Export sibling `.uidsl` source file alongside `.rbxmx` (or to explicit `out_dsl`) for reproducible editing
            let uidsl_written = if let Some(dsl_src) = crate::mcp_ui::get_session_ui_dsl(args) {
                let dsl_out_path = args
                    .get("out_dsl")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        out_rbxmx_opt.map(|rp| {
                            std::path::Path::new(rp).with_extension("uidsl").to_string_lossy().to_string()
                        })
                    });
                if let Some(dp) = dsl_out_path {
                    let _ = write_file_auto(&dp, dsl_src);
                    Some(dp)
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(ppath) = args.get("out_plugin").and_then(|v| v.as_str()) {
                let _ = write_file_auto(ppath, build_roblox_studio_plugin_luau());
            }
            // Automatically rasterize vector `path="M..."` (and `cut=N` when `rasterize_shapes=true`) to `<out_dir>/shapes/<id>.png`
            let shapes_out_dir = args
                .get("out_dir")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(std::path::PathBuf::from)
                .or_else(|| {
                    std::path::Path::new(out_luau)
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(|p| p.to_path_buf())
                })
                .or_else(|| {
                    out_rbxmx_opt
                        .and_then(|p| std::path::Path::new(p).parent())
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(|p| p.to_path_buf())
                })
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let rasterized_shapes = match crate::ui_maker::export_spec_shapes_to_dir(&spec, &shapes_out_dir, export_opts.rasterize_shapes) {
                Ok(v) => v,
                Err(e) => return tool_err(e),
            };
            let shapes_note = if rasterized_shapes.is_empty() {
                String::new()
            } else {
                let list: Vec<String> = rasterized_shapes
                    .iter()
                    .map(|s| format!("{}={} ({}x{})", s.id, s.abs_path, s.w, s.h))
                    .collect();
                format!(", shapes=[{}]", list.join(", "))
            };
            let stage_studio = args.get("stage_studio").and_then(|v| v.as_bool()).unwrap_or(false);
            let studio_content_dir = args.get("studio_content_dir").and_then(|v| v.as_str());
            if stage_studio {
                let stage_rep = match crate::ui_maker::stage_single_ui_for_studio(&spec, &merged_assets, &export_opts, studio_content_dir) {
                    Ok(r) => r,
                    Err(e) => return tool_err(format!("Studio stage failed: {}", e)),
                };
                return tool_ok(serde_json::to_string(&json!({
                    "mode": "single_staged",
                    "out_luau": out_luau,
                    "out_rbxmx": out_rbxmx_opt,
                    "uidsl": uidsl_written,
                    "studio_stage": stage_rep,
                })).unwrap_or_default());
            }
            let st = analyze_roblox_transform(&spec);
            let lines = luau.lines().count();
            let patch_desc = export_opts.patch_kind.as_deref().unwrap_or(if export_opts.patch_mode { "restyle" } else { "false" });
            let comp_desc = export_opts.component.as_deref().unwrap_or("");
            let uidsl_note = uidsl_written.as_deref().map(|p| format!(", uidsl={}", p)).unwrap_or_default();
            let missing_note = if missing_images.is_empty() {
                String::new()
            } else {
                format!(", WARNING_missing_image_assets=[{}]", missing_images.join(", "))
            };
            tool_ok(format!(
                "Transformed to Scale-only Roblox UI -> {} ({} bytes, {} lines, nodes={}, nested={}, depth={}, scrolls={}, anims={}, assets={}, modals={}, embed_animator={}, patch={}, component={}, polaris={}, view_module={}{}{}{})",
                out_luau, luau.len(), lines, st.total_nodes, st.nested_nodes, st.max_depth, st.scroll_frames, st.animated_nodes, uploaded_count, modal_count, export_opts.embed_animator, patch_desc, comp_desc, export_opts.polaris_module, export_opts.view_module, uidsl_note, shapes_note, missing_note
            ))
        }
        "roblox_upload_asset" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let out_assets = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
            });
            let cfg = match load_cloud_cfg(args) {
                Ok(c) => c,
                Err(e) => return tool_err(e),
            };
            // Optional direct DecalId -> ImageId resolution mode (`resolve_decal_id` without re-uploading)
            if let Some(raw_decal) = args.get("resolve_decal_id").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let img_id = crate::roblox_cloud::resolve_image_id(&cfg.api_key, raw_decal);
                let rbx_url = format!("rbxassetid://{}", img_id);
                if let Some(ref apath) = out_assets {
                    if let Some(key) = args.get("asset_key").or_else(|| args.get("display_name")).and_then(|v| v.as_str()) {
                        let mut up = std::collections::HashMap::new();
                        up.insert(key.to_string(), rbx_url.clone());
                        let _ = merge_and_write_asset_ids_luau(std::path::Path::new(apath), &up);
                    }
                }
                return tool_ok(serde_json::to_string(&json!({
                    "decal_id": raw_decal.trim().strip_prefix("rbxassetid://").unwrap_or(raw_decal.trim()),
                    "image_id": img_id,
                    "image_url": rbx_url,
                    "rbx_url": rbx_url,
                    "asset_ids_file": out_assets
                })).unwrap_or_default());
            }
            // Atomic multi-file batch upload (`assets` | `files` | `batch`: [{ path, key?, display_name? }, ...])
            // Returns a unified manifest with resolved ModelId, MeshId, ImageId, AudioId + atomic AssetIds.luau!
            if let Some(files_arr) = args
                .get("assets")
                .or_else(|| args.get("files"))
                .or_else(|| args.get("batch"))
                .and_then(|v| v.as_array())
            {
                let mut batch_items: Vec<crate::roblox_cloud::BatchUploadItem> = Vec::with_capacity(files_arr.len());
                for (idx, item) in files_arr.iter().enumerate() {
                    let fpath = match item.get("path").and_then(|v| v.as_str()).or_else(|| item.as_str()) {
                        Some(p) => p,
                        None => return tool_err(format!("assets[{}] missing 'path'", idx)),
                    };
                    let bytes = match std::fs::read(fpath) {
                        Ok(b) => b,
                        Err(e) => return tool_err(format!("Failed reading {}: {}", fpath, e)),
                    };
                    let p = std::path::Path::new(fpath);
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("asset.png").to_string();
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Asset");
                    let (asset_type, mime) = match ext.as_str() {
                        "png" => ("Image", "image/png"),
                        "jpg" | "jpeg" => ("Image", "image/jpeg"),
                        "glb" => ("Model", "model/gltf-binary"),
                        "fbx" => ("Model", "model/fbx"),
                        "wav" => ("Audio", "audio/wav"),
                        "ogg" => ("Audio", "audio/ogg"),
                        "mp3" => ("Audio", "audio/mpeg"),
                        _ => return tool_err(format!("Unsupported extension '.{}' in {}", ext, fpath)),
                    };
                    let key = item.get("asset_key").or_else(|| item.get("key")).and_then(|v| v.as_str()).unwrap_or(stem).to_string();
                    let dname = item.get("display_name").and_then(|v| v.as_str()).unwrap_or(&key).to_string();
                    batch_items.push(crate::roblox_cloud::BatchUploadItem {
                        key,
                        display_name: dname,
                        asset_type: asset_type.into(),
                        filename: fname,
                        mime: mime.into(),
                        bytes,
                    });
                }
                let apath_ref = out_assets.as_deref().map(std::path::Path::new);
                let conc = args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(4).clamp(1, 6) as usize;
                return match crate::roblox_cloud::upload_assets_atomic_ex(&cfg, batch_items, apath_ref, conc) {
                    Ok(done) => {
                        let mut manifest_map = serde_json::Map::new();
                        let entries: Vec<Value> = done.iter().map(|(k, r)| {
                            let model_url = r.model_id.as_ref().map(|id| format!("rbxassetid://{}", id));
                            let mesh_url = r.mesh_id.as_ref().map(|id| format!("rbxassetid://{}", id));
                            let image_url = r.image_id.as_ref().map(|id| format!("rbxassetid://{}", id));
                            let audio_url = r.audio_id.as_ref().map(|id| format!("rbxassetid://{}", id));
                            manifest_map.insert(k.clone(), json!({
                                "AssetType": r.asset_type,
                                "AssetId": r.asset_id,
                                "RbxUrl": r.rbx_url,
                                "ModelId": model_url,
                                "MeshId": mesh_url,
                                "ImageId": image_url,
                                "AudioId": audio_url,
                                "DecalId": r.decal_id.as_ref().map(|id| format!("rbxassetid://{}", id)),
                                "ModerationState": r.moderation_state,
                                "UniversePermission": r.universe_permission_status,
                                "DashboardUrl": r.dashboard_url
                            }));
                            json!({
                                "key": k,
                                "asset_type": r.asset_type,
                                "rbx_url": r.rbx_url,
                                "model_id": r.model_id,
                                "model_url": model_url,
                                "mesh_id": r.mesh_id,
                                "mesh_url": mesh_url,
                                "image_id": r.image_id,
                                "image_url": image_url,
                                "audio_id": r.audio_id,
                                "audio_url": audio_url,
                                "image_id_resolved": r.image_id_resolved,
                                "asset_id": r.asset_id,
                                "decal_id": r.decal_id,
                                "creator_type": r.creator_type,
                                "universe_id": r.universe_id,
                                "universe_permission_status": r.universe_permission_status,
                                "dashboard_url": r.dashboard_url,
                                "cached": r.cached,
                                "moderation": r.moderation_state,
                                "warning": r.warning
                            })
                        }).collect();
                        tool_ok(serde_json::to_string(&json!({
                            "atomic": true,
                            "uploaded": entries.len(),
                            "creator_type": if cfg.is_group { "group" } else { "user" },
                            "creator_id": cfg.creator_id,
                            "universe_id": cfg.universe_id,
                            "asset_ids_file": out_assets,
                            "manifest": Value::Object(manifest_map),
                            "assets": entries
                        })).unwrap_or_default())
                    }
                    Err(e) => tool_err(e),
                };
            }
            let path = match args.get("path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'path' (or 'assets'/'files'/'batch' array for atomic batch, or 'resolve_decal_id')".into()),
            };
            let display_name = args.get("display_name").and_then(|v| v.as_str());
            let asset_key = args.get("asset_key").and_then(|v| v.as_str());
            match upload_file_to_roblox(&cfg, std::path::Path::new(path), display_name) {
                Ok(mut res) => {
                    if let Some(ref iid) = res.image_id {
                        if !iid.is_empty() && res.asset_id != *iid {
                            res.asset_id = iid.clone();
                            res.rbx_url = format!("rbxassetid://{}", iid);
                        }
                    }
                    let mut merged_keys: Option<usize> = None;
                    let key_used = asset_key
                        .or(display_name)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| {
                            std::path::Path::new(path)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Asset")
                                .to_string()
                        });
                    if let Some(ref apath) = out_assets {
                        let mut up = std::collections::HashMap::new();
                        up.insert(key_used.clone(), res.rbx_url.clone());
                        if let Ok(total_keys) = merge_and_write_asset_ids_luau(std::path::Path::new(apath), &up) {
                            merged_keys = Some(total_keys);
                        }
                    }
                    tool_ok(serde_json::to_string(&json!({
                        "path": path,
                        "key": key_used,
                        "asset_type": res.asset_type,
                        "rbx_url": res.rbx_url,
                        "model_id": res.model_id,
                        "mesh_id": res.mesh_id,
                        "audio_id": res.audio_id,
                        "image_url": res.image_id.as_ref().map(|id| format!("rbxassetid://{}", id)),
                        "asset_id": res.asset_id,
                        "image_id": res.image_id,
                        "image_id_resolved": res.image_id_resolved,
                        "decal_id": res.decal_id,
                        "creator_type": res.creator_type,
                        "universe_id": res.universe_id,
                        "universe_permission_status": res.universe_permission_status,
                        "dashboard_url": res.dashboard_url,
                        "sha256": &res.sha256[..12],
                        "cached": res.cached,
                        "moderation": res.moderation_state,
                        "asset_ids_file": out_assets,
                        "asset_ids_total_keys": merged_keys,
                        "warning": res.warning
                    })).unwrap_or_default())
                }
                Err(e) => tool_err(e),
            }
        }
        "roblox_anim_export" => {
            let clip = args.get("clip").and_then(|v| v.as_str());
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let fps = args.get("fps").and_then(|v| v.as_f64()).unwrap_or(30.0) as f32;
            let looping = args.get("looping").and_then(|v| v.as_bool()).unwrap_or(true);
            let auto_play = args.get("auto_play").and_then(|v| v.as_bool()).unwrap_or(true);
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let dest_folder = args.get("dest_folder")
                .or_else(|| args.get("folder"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string());
            let dest_rep = args.get("dest").and_then(|v| v.as_str()).map(|s| {
                matches!(s.trim().to_ascii_lowercase().as_str(), "replicated" | "replicatedstorage" | "replicated_storage" | "rs")
            }).unwrap_or(polaris_root.is_some() || dest_folder.is_some());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let default_ease = args.get("ease").and_then(|v| v.as_str()).map(|s| s.to_string());
            let rig_type_hint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto").to_lowercase();
            let bone_transform_luau = args.get("bone_transform_luau").and_then(|v| v.as_bool()).unwrap_or(false);
            let out_bone_luau = args.get("out_bone_luau").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let out_rbxmx = args.get("out_rbxmx").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let explicit_out_luau = args.get("out_luau").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let default_anim_path = if let Some(pr) = polaris_root {
                let cn = clip.filter(|s| !s.is_empty()).unwrap_or("ActiveClip");
                std::path::Path::new(pr).join("src/Shared/Animations").join(format!("{}.luau", cn)).to_string_lossy().to_string()
            } else {
                "roblox_anim_import.luau".to_string()
            };

            // Batch animation bundle export (1 call -> N clips in 1 unified installer Luau script)
            if let Some(batch_val) = args.get("clips_batch") {
                let bundle_path = args.get("out_bundle_luau").and_then(|v| v.as_str()).or(explicit_out_luau).unwrap_or(&default_anim_path);
                let df = dest_folder.as_deref().unwrap_or("AnimationSources");
                return match handle_roblox_anim_batch(
                    engine, args, batch_val, fps, looping, df, default_ease.as_deref(), bundle_path,
                ) {
                    Ok(msg) => tool_ok(msg),
                    Err(e) => tool_err(e),
                };
            }

            // Omit default `roblox_anim_import.luau` when caller explicitly requests `out_rbxmx` or `out_bone_luau` without `out_luau`
            let out_luau_opt = explicit_out_luau.or_else(|| {
                if out_rbxmx.is_some() || out_bone_luau.is_some() {
                    None
                } else {
                    Some(default_anim_path.as_str())
                }
            });

            let anim_opts = crate::game_export::RobloxAnimExportOptions {
                dest_replicated: dest_rep,
                dest_folder: dest_folder.clone(),
                polaris_module: polaris,
                default_ease,
                rig_type: if rig_type_hint == "auto" { None } else { Some(rig_type_hint.clone()) },
                studs_scale: None,
                bone_transform_luau: bone_transform_luau && out_bone_luau.is_none(),
            };

            let mut imported_clip_name: Option<String> = None;
            if let Some(pv) = args.get("poses_json").or_else(|| args.get("poses_path")).or_else(|| args.get("poses_file")) {
                let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
                let cname = clip.unwrap_or("ref_imported");
                match import_poses_into_scene(engine, cname, &pjson, &rig_type_hint) {
                    Ok((_, imported)) => imported_clip_name = Some(imported),
                    Err(e) => return tool_err(e),
                }
            }
            let eff_clip = imported_clip_name.as_deref().or(clip);
            let mut written: Vec<String> = Vec::new();
            let mut total_bytes = 0usize;
            let mut cname = eff_clip.unwrap_or("active").to_string();

            if let Some(out_luau) = out_luau_opt {
                let luau_res = match live_addr {
                    Some(addr) if !dest_rep && !polaris && !bone_transform_luau && imported_clip_name.is_none() => {
                        let q = format!(
                            "/api/anim/roblox.luau?target={}&fps={}&loop={}&play={}{}",
                            target, fps, if looping { 1 } else { 0 }, if auto_play { 1 } else { 0 },
                            eff_clip.map(|c| format!("&clip={}", c)).unwrap_or_default()
                        );
                        http_call(addr, "GET", &q, "text/plain", None)
                            .map(|b| (eff_clip.unwrap_or("active").to_string(), String::from_utf8_lossy(&b).to_string()))
                    }
                    _ => crate::game_export::export_scene_roblox_anim_luau_ex(engine, eff_clip, fps, looping, target, auto_play, &anim_opts),
                };
                match luau_res {
                    Ok((cn, luau)) => {
                        if let Err(e) = write_file_auto(out_luau, &luau) {
                            return tool_err(format!("Write error {}: {}", out_luau, e));
                        }
                        cname = cn;
                        total_bytes += luau.len();
                        written.push(out_luau.to_string());
                    }
                    Err(e) => return tool_err(e),
                }
            }

            if let Some(bp) = out_bone_luau {
                let mut bopts = anim_opts.clone();
                bopts.bone_transform_luau = true;
                match crate::game_export::export_scene_roblox_anim_luau_ex(engine, eff_clip, fps, looping, target, auto_play, &bopts) {
                    Ok((cn, bluau)) => {
                        if let Err(e) = write_file_auto(bp, &bluau) {
                            return tool_err(format!("Write error {}: {}", bp, e));
                        }
                        cname = cn;
                        total_bytes += bluau.len();
                        written.push(bp.to_string());
                    }
                    Err(e) => return tool_err(e),
                }
            }

            if let Some(rxp) = out_rbxmx {
                match crate::game_export::export_scene_roblox_anim_rbxmx_ex(
                    engine,
                    eff_clip,
                    fps,
                    anim_opts.rig_type.as_deref(),
                    looping,
                ) {
                    Ok((cn, xml)) => {
                        if let Err(e) = write_file_auto(rxp, &xml) {
                            return tool_err(format!("Write error {}: {}", rxp, e));
                        }
                        cname = cn;
                        total_bytes += xml.len();
                        written.push(rxp.to_string());
                    }
                    Err(e) => return tool_err(e),
                }
            }

            let dest_lbl = if dest_rep {
                format!("ReplicatedStorage.{}", dest_folder.as_deref().unwrap_or("Animations"))
            } else {
                "AnimSaves".to_string()
            };
            tool_ok(format!(
                "Exported Roblox anim '{}' -> {} ({} bytes, rig_type={}, dest={}, polaris={}, bone_transform={})",
                cname, written.join(" + "), total_bytes, rig_type_hint, dest_lbl, polaris, bone_transform_luau || out_bone_luau.is_some()
            ))
        }
        "roblox_skill_export" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(true);
            let sname = args.get("name").and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    let ac = engine.state.timeline.active_clip.as_str();
                    if ac.is_empty() || ac == "main" { "Skill" } else { ac }
                });
            let default_path = if let Some(pr) = polaris_root {
                std::path::Path::new(pr).join("src/Shared/Skills").join(format!("{}.luau", sname)).to_string_lossy().to_string()
            } else {
                "roblox_skill.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_path);
            let fps = args.get("fps").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
            let split_data = args.get("split_data").and_then(|v| v.as_bool()).unwrap_or(false);
            let origin_mode = args.get("origin_mode").and_then(|v| v.as_str()).unwrap_or("hrp").to_string();
            let data_mod_name = if split_data {
                let stem = std::path::Path::new(out_luau).file_stem().and_then(|s| s.to_str()).unwrap_or(sname);
                let clean: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                Some(format!("{}Data", if clean.is_empty() { "Skill" } else { &clean }))
            } else {
                None
            };
            let mut textures = std::collections::HashMap::new();
            if let Some(obj) = args.get("textures").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() { textures.insert(k.clone(), s.to_string()); }
                }
            }
            let mut meshes = std::collections::HashMap::new();
            if let Some(obj) = args.get("meshes").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() { meshes.insert(k.clone(), s.to_string()); }
                }
            }
            let export_vfx_meshes = args.get("export_vfx_meshes").and_then(|v| v.as_bool()).unwrap_or(false);
            let upload_meshes = args.get("upload_meshes").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut exported_fbx_cnt = 0usize;
            if export_vfx_meshes || upload_meshes {
                let out_dir = std::path::Path::new(out_luau).parent().filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
                let cfg = if upload_meshes { load_cloud_cfg(args).ok() } else { None };
                for o in &engine.state.objects {
                    if !o.visible || !matches!(o.kind.as_str(), "vfx_mesh" | "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_dome") { continue; }
                    let mut single = SceneEngine::empty();
                    single.state.units = engine.state.units.clone();
                    single.state.objects.push(o.clone());
                    if let Some(m) = engine.state.materials.get(&o.material) {
                        single.state.materials.insert(m.id.clone(), m.clone());
                    }
                    let fbx_bytes = export_fbx_binary(&single, &FbxExportOptions {
                        merge_meshes: true, merge_by_material: false, roblox_axes: true, model_name: o.id.clone(), include_rigs: false, uv_world_scale: 0.0,
                    });
                    let fbx_path = out_dir.join(format!("{}_{}.fbx", sname, o.id));
                    let fbx_str = fbx_path.to_string_lossy().to_string();
                    if write_file_auto(&fbx_str, &fbx_bytes).is_ok() {
                        exported_fbx_cnt += 1;
                        if let Some(ref c) = cfg {
                            let dname = format!("{}_{}", sname, o.id);
                            if let Ok(up) = upload_file_to_roblox(c, std::path::Path::new(&fbx_str), Some(&dname)) {
                                meshes.insert(o.id.clone(), up.rbx_url);
                            }
                        }
                    }
                }
            }
            let mut audio = std::collections::HashMap::new();
            if let Some(obj) = args.get("audio").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() { audio.insert(k.clone(), s.to_string()); }
                }
            }
            for (k, v) in &engine.state.resolved_assets {
                if k.ends_with("_audio_id") || k == "audio_id" || k.starts_with("Sfx_") {
                    audio.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            let upload_audio = args.get("upload_audio").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut exported_wav_cnt = 0usize;
            let mut uploaded_audio_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let sfx_dsl_opt = args.get("sfx_dsl").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if !engine.state.sfx_defs.is_empty() || sfx_dsl_opt.is_some() {
                let out_dir = std::path::Path::new(out_luau).parent().filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
                let cfg = if upload_audio { load_cloud_cfg(args).ok() } else { None };
                let mut jobs: Vec<(String, String)> = engine.state.sfx_defs.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                if let Some(sdsl) = sfx_dsl_opt {
                    jobs.push((sname.to_string(), sdsl.to_string()));
                }
                for (k, sdsl) in jobs {
                    if let Ok(parsed) = crate::sfx::parse_sfx_dsl(&sdsl) {
                        let mut buf = crate::sfx::render_sfx_spec(&parsed.spec);
                        crate::sfx::autofix_sfx_buffer(&mut buf);
                        let wav = crate::sfx::encode_wav(&buf, crate::sfx::WavBitDepth::Pcm16);
                        let wpath = out_dir.join(format!("{}_{}.wav", sname, k));
                        let wstr = wpath.to_string_lossy().to_string();
                        if write_file_auto(&wstr, &wav).is_ok() {
                            exported_wav_cnt += 1;
                            if let Some(ref c) = cfg {
                                let dname = format!("Sfx_{}_{}", sname, k);
                                if let Ok(up) = crate::roblox_cloud::upload_asset_bytes(c, &dname, "Audio", &format!("{}.wav", k), "audio/wav", &wav) {
                                    audio.insert(k.clone(), up.rbx_url.clone());
                                    uploaded_audio_map.insert(dname, up.rbx_url);
                                }
                            }
                        }
                    }
                }
                if !uploaded_audio_map.is_empty() {
                    let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                        polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
                    });
                    if let Some(apath) = assets_out {
                        let _ = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &uploaded_audio_map);
                    }
                }
            }
            let (luau, data_opt) = build_roblox_skill_luau_split(engine, &RobloxSkillExportOptions {
                skill_name: sname.to_string(),
                polaris_module: polaris,
                fps,
                split_data,
                data_module_name: data_mod_name.clone(),
                origin_mode: origin_mode.clone(),
                textures,
                meshes,
                audio,
            });
            let mut extra = String::new();
            if exported_wav_cnt > 0 {
                extra.push_str(&format!(" + {} SFX WAV (uploaded={})", exported_wav_cnt, uploaded_audio_map.len()));
            }
            if let (Some(data_src), Some(mod_name)) = (data_opt, data_mod_name) {
                let data_path = std::path::Path::new(out_luau)
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.join(format!("{}.luau", mod_name)))
                    .unwrap_or_else(|| std::path::PathBuf::from(format!("{}.luau", mod_name)));
                let data_str = data_path.to_string_lossy().to_string();
                if let Err(e) = write_file_auto(&data_str, &data_src) {
                    return tool_err(format!("Write skill data error {}: {}", data_str, e));
                }
                extra = format!(" + {} ({} lines)", data_str, data_src.lines().count());
            }
            if exported_fbx_cnt > 0 {
                extra.push_str(&format!(" + {} VFX FBX", exported_fbx_cnt));
            }
            let vfx_cnt = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref && (o.kind.starts_with("vfx_") || matches!(o.kind.as_str(), "slash" | "dome" | "beam" | "disc" | "orb" | "ribbon" | "ribbon_curve"))).count();
            match write_file_auto(out_luau, &luau) {
                Ok(_) => tool_ok(format!(
                    "Exported 1:1 Roblox Skill '{}' -> {}{} ({} lines, {} bytes, dur={:.2}s, fps={:.0}, origin={}, polaris={}, vfx_objects={}, emitters={})",
                    sname, out_luau, extra, luau.lines().count(), luau.len(), engine.state.timeline.duration,
                    fps, origin_mode, polaris, vfx_cnt, engine.state.emitters.len()
                )),
                Err(e) => tool_err(format!("Write skill error {}: {}", out_luau, e)),
            }
        }
        "roblox_vfx_export" => {
            if args.get("from_timeline").and_then(|v| v.as_bool()).unwrap_or(false) {
                return try_call_roblox_tool(engine, live_addr, "roblox_skill_export", args)
                    .unwrap_or_else(|| tool_err("roblox_skill_export dispatch failed".into()));
            }
            let tpl = args.get("template").and_then(|v| v.as_str());
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let mut tex = args.get("texture").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let default_luau = if let Some(pr) = polaris_root {
                std::path::Path::new(pr).join("src/Shared/VfxPack.luau").to_string_lossy().to_string()
            } else {
                "roblox_vfx_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_luau);
            let upload = args.get("upload_assets").and_then(|v| v.as_bool()).unwrap_or(false);
            let fb_mode = crate::vfx::FlipbookMode::parse(args.get("flipbook_mode").and_then(|v| v.as_str()).unwrap_or("neutral_rgba"));
            let fb_style = crate::vfx::FlipbookStyle::parse(args.get("style").and_then(|v| v.as_str()).unwrap_or("default"));

            // 1-click batch VFX templates -> N 4x4 PNG flipbooks + Open Cloud upload + VfxPack.luau + AssetIds.luau!
            if let Some(tpls_arr) = args.get("templates").and_then(|v| v.as_array()) {
                let tpls: Vec<String> = tpls_arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).filter(|s| !s.trim().is_empty()).collect();
                if !tpls.is_empty() {
                    return match handle_roblox_vfx_batch(engine, args, &tpls, out_luau, polaris_root, upload, fb_mode, fb_style) {
                        Ok(msg) => tool_ok(msg),
                        Err(e) => tool_err(e),
                    };
                }
            }

            let default_fb = format!("{}_flipbook_4x4.png", std::path::Path::new(out_luau).with_extension("").to_string_lossy());
            let out_fb = args.get("out_flipbook").and_then(|v| v.as_str()).unwrap_or(&default_fb);

            let mut fb_note = String::new();
            if tex.is_empty() {
                let stack = if let Some(t) = tpl.filter(|s| !s.is_empty()) {
                    vfx_template_stack(t, t)
                } else if let Some(st) = engine.state.vfx_stacks.values().next() {
                    st.clone()
                } else {
                    vfx_template_stack("aura", "aura")
                };
                let fb_png = render_vfx_flipbook_png_styled(&stack, 4, 4, 128, stack.duration, fb_mode, fb_style);
                let _ = write_file_auto(out_fb, &fb_png);
                fb_note = format!(" + flipbook {}", out_fb);
                if upload {
                    let cfg = match load_cloud_cfg(args) {
                        Ok(c) => c,
                        Err(e) => return tool_err(e),
                    };
                    match crate::roblox_cloud::upload_asset_bytes(
                        &cfg, &format!("MeshForgeVFX_{}", stack.id), "Image", &format!("{}_4x4.png", stack.id), "image/png", &fb_png,
                    ) {
                        Ok(res) => {
                            tex = res.rbx_url;
                            fb_note.push_str(&format!(" (uploaded {})", tex));
                        }
                        Err(e) => return tool_err(format!("VFX flipbook upload failed: {}", e)),
                    }
                }
            }

            let (vname, luau) = if polaris {
                let mut pack_opts = RobloxVfxPackOptions::default();
                if let Some(obj) = args.get("textures").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        if let Some(s) = v.as_str() { pack_opts.textures.insert(k.clone(), s.to_string()); }
                    }
                }
                if let Some(obj) = args.get("accent_meshes").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        if let Some(s) = v.as_str() { pack_opts.accent_meshes.insert(k.clone(), s.to_string()); }
                    }
                }
                (tpl.unwrap_or("VfxPack").to_string(), build_roblox_vfx_pack_luau(engine, tpl, &tex, &pack_opts))
            } else if let Some(addr) = live_addr {
                let q = format!(
                    "/api/vfx/roblox.luau?target={}&texture={}&scale={}{}",
                    target, url_encode(&tex), scale, tpl.map(|t| format!("&template={}", t)).unwrap_or_default()
                );
                match http_call(addr, "GET", &q, "text/plain", None) {
                    Ok(b) => (tpl.unwrap_or("vfx").to_string(), String::from_utf8_lossy(&b).to_string()),
                    Err(e) => return tool_err(format!("LIVE VFX error: {}", e)),
                }
            } else {
                crate::game_export::export_scene_roblox_vfx_luau(engine, tpl, target, &tex, [0.0, 4.0, 0.0], scale)
            };
            let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
            });
            if let Some(apath) = assets_out {
                if !tex.is_empty() {
                    let mut vfx_assets = std::collections::HashMap::new();
                    vfx_assets.insert(format!("Vfx_{}", vname), tex.clone());
                    let _ = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &vfx_assets);
                }
            }
            match write_file_auto(out_luau, &luau) {
                Ok(_) => tool_ok(format!("Exported Roblox VFX '{}' -> {}{} ({} bytes, polaris={}, zero stock .dds)", vname, out_luau, fb_note, luau.len(), polaris)),
                Err(e) => tool_err(format!("Write error {}: {}", out_luau, e)),
            }
        }
        "roblox_model_export" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if let Some(mbatch) = args.get("models_batch") {
                return match handle_roblox_model_batch(engine, args, mbatch, polaris_root) {
                    Ok(msg) => tool_ok(msg),
                    Err(e) => tool_err(e),
                };
            }
            let prev_units = engine.state.units.clone();
            let prev_rig_previews = engine.state.rig_previews.clone();
            let mut work_eng = engine.snapshot_for_read();
            if let Some(u_ov) = args.get("units").and_then(|v| v.as_str()).map(|s| s.trim().to_lowercase()) {
                if u_ov == "studs" || u_ov == "meters" {
                    work_eng.state.units = u_ov;
                }
            }
            // Temporarily clear ghost hand-preview transforms during model export so GLB/FBX stay in clean model-local space
            // while `prev_rig_previews` are still emitted verbatim into `rig_manifest.grip_attachments`.
            work_eng.state.rig_previews.clear();
            let pivot_mode = args
                .get("pivot_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("bottom_center")
                .trim()
                .to_ascii_lowercase();
            let split_by_raw_pre = args.get("split_by").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
            let articulated_arg = args.get("articulated").and_then(|v| v.as_bool());
            let auto_articulated = articulated_arg.unwrap_or_else(|| split_by_raw_pre.is_empty() && !work_eng.state.joints.is_empty());
            let is_split_art_pre = matches!(split_by_raw_pre.as_str(), "group" | "groups" | "part" | "parts")
                || (auto_articulated && split_by_raw_pre != "none" && split_by_raw_pre != "material");
            if pivot_mode == "bottom_center" {
                // Bake minY = 0 (and horizontal bottom-center for non-articulated props) so Build Mode never sinks below floor!
                super::handlers_roblox_split::bake_engine_pivot_bottom_center(&mut work_eng, !is_split_art_pre);
            }
            if let Some(oh_val) = args.get("emit_outline_hull") {
                match oh_val {
                    Value::Bool(true) => { work_eng.emit_outline_hulls_for_export(None); }
                    Value::Number(n) => {
                        if let Some(t) = n.as_f64() {
                            if t > 0.0 {
                                work_eng.emit_outline_hulls_for_export(Some(t as f32));
                            }
                        }
                    }
                    Value::String(s) => {
                        let st = s.trim();
                        if st.eq_ignore_ascii_case("auto") || st.eq_ignore_ascii_case("true") {
                            work_eng.emit_outline_hulls_for_export(None);
                        } else if let Ok(t) = st.parse::<f32>() {
                            if t > 0.0 {
                                work_eng.emit_outline_hulls_for_export(Some(t));
                            }
                        }
                    }
                    _ => {}
                }
            }
            let engine = &mut work_eng;
            let export_res = (|| -> Value {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("MeshForgeModel");
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let attach = args.get("attach").and_then(|v| v.as_str()).unwrap_or("");
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let out_dir_arg = args.get("out_dir").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let default_luau = if let Some(pr) = polaris_root {
                std::path::Path::new(pr).join("src/Shared/Models").join(format!("{}.luau", name)).to_string_lossy().to_string()
            } else if let Some(od) = out_dir_arg {
                std::path::Path::new(od).join(format!("{}.luau", name)).to_string_lossy().to_string()
            } else {
                "roblox_model_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_luau);
            let legacy = args.get("legacy_editable_mesh").and_then(|v| v.as_bool()).unwrap_or(false);
            let upload_mesh = args.get("upload_mesh").and_then(|v| v.as_bool()).unwrap_or(false);
            let upload_tex = args.get("upload_textures").and_then(|v| v.as_bool()).unwrap_or(false);
            let split_by_raw = args.get("split_by").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
            let split_articulated = is_split_art_pre;
            let split_by_kind = if matches!(split_by_raw.as_str(), "part" | "parts") { "part" } else { "group" };
            let emit_rig_manifest = args.get("emit_rig_manifest").and_then(|v| v.as_bool()).unwrap_or(split_articulated);
            let shared_atlas = args.get("shared_atlas").and_then(|v| v.as_bool()).unwrap_or(true);
            let split_by_material = !split_articulated
                && (args.get("split_by_material").and_then(|v| v.as_bool()).unwrap_or(false)
                    || split_by_raw == "material");
            let material_textures = args.get("material_textures").and_then(|v| v.as_object());
            let pbr_textures_dir = args.get("pbr_textures_dir").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let concurrency = args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(4).clamp(1, 6) as usize;
            let bake_atlas = args.get("bake_atlas").and_then(|v| v.as_bool()).unwrap_or(false) && !split_by_material && !split_articulated;
            let merge_by_material = args.get("merge_by_material").and_then(|v| v.as_bool()).unwrap_or(true) && !bake_atlas && !split_by_material && !split_articulated;
            let merge_meshes = if bake_atlas {
                true
            } else if merge_by_material || split_by_material || split_articulated {
                false
            } else {
                args.get("merge_meshes").and_then(|v| v.as_bool()).unwrap_or(true)
            };
            let atlas_res = args.get("atlas_res").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(256, 2048) as u32;
            let bake_ao = args.get("bake_ao").and_then(|v| v.as_bool()).unwrap_or(true);
            let uv_world_scale = args.get("uv_world_scale").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 32.0) as f32;
            let material_variant = args.get("material_variant").and_then(|v| v.as_bool()).unwrap_or(false);
            let export_material_variants = args.get("export_material_variants").and_then(|v| v.as_bool()).unwrap_or(material_variant);
            let studs_per_tile = args.get("studs_per_tile").and_then(|v| v.as_f64()).unwrap_or(8.0).clamp(1.0, 64.0) as f32;
            let ground_seat = args.get("ground_seat").and_then(|v| v.as_bool()).unwrap_or(pivot_mode == "bottom_center");
            let fp_attrs = crate::game_export::compute_model_footprint_attrs(engine, scale);
            let attrs_json = {
                let mut m = serde_json::Map::new();
                m.insert("PivotMode".into(), json!(pivot_mode));
                m.insert("FootprintX".into(), json!(fp_attrs.footprint_x));
                m.insert("FootprintZ".into(), json!(fp_attrs.footprint_z));
                m.insert("SurfaceY".into(), json!(fp_attrs.surface_y));
                m.insert("ModelHeight".into(), json!(fp_attrs.model_height));
                if let Some(sh) = fp_attrs.seat_height {
                    m.insert("SeatHeight".into(), json!(sh));
                }
                Value::Object(m)
            };
            let roblox_axes = args.get("roblox_axes").and_then(|v| v.as_bool()).unwrap_or(true);
            let target_height_studs = args.get("target_height_studs").and_then(|v| v.as_f64()).map(|v| v as f32).filter(|h| *h > 0.01);
            let export_colliders = args.get("export_colliders").and_then(|v| v.as_bool()).unwrap_or(true);
            let collision_fidelity = args.get("collision_fidelity").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).map(|s| s.to_string());
            let lods = args.get("lods").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 3) as usize;
            let emissive_mode = args.get("emissive_mode").and_then(|v| v.as_str()).unwrap_or("auto").to_lowercase();

            let asset_dir = if let Some(od) = out_dir_arg {
                std::path::PathBuf::from(od)
            } else {
                std::path::Path::new(out_luau)
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
            };
            let default_glb = if out_dir_arg.is_some() {
                asset_dir.join(format!("{}.glb", name)).to_string_lossy().to_string()
            } else {
                std::path::Path::new(out_luau).with_extension("glb").to_string_lossy().to_string()
            };
            let out_glb = args.get("out_glb").and_then(|v| v.as_str()).unwrap_or(&default_glb);
            let default_fbx = if out_dir_arg.is_some() {
                asset_dir.join(format!("{}.fbx", name)).to_string_lossy().to_string()
            } else {
                std::path::Path::new(out_luau).with_extension("fbx").to_string_lossy().to_string()
            };
            let out_fbx = args.get("out_fbx").and_then(|v| v.as_str()).unwrap_or(&default_fbx);

            if legacy {
                let (mname, luau) = if let Some(addr) = live_addr {
                    let q = format!("/api/model/roblox.luau?name={}&target={}&attach={}&scale={}", name, target, attach, scale);
                    match http_call(addr, "GET", &q, "text/plain", None) {
                        Ok(b) => (name.to_string(), String::from_utf8_lossy(&b).to_string()),
                        Err(e) => return tool_err(format!("LIVE model error: {}", e)),
                    }
                } else {
                    crate::game_export::export_scene_roblox_model_luau(engine, name, target, attach, [0.0, 0.5, 0.0], scale)
                };
                return match write_file_auto(out_luau, &luau) {
                    Ok(_) => tool_ok(format!("Exported legacy Roblox 3D model '{}' -> {} ({} bytes)", mname, out_luau, luau.len())),
                    Err(e) => tool_err(format!("Write error {}: {}", out_luau, e)),
                };
            }

            let explicit_alpha = args.get("alpha_mode").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let resolve_scene_asset = |arg_key: &str, suffix: &str| -> String {
                if let Some(s) = args.get(arg_key).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    return s.to_string();
                }
                let nlow = name.to_ascii_lowercase();
                engine.state.resolved_assets.get(&format!("{}_{}", nlow, arg_key))
                    .or_else(|| engine.state.resolved_assets.get(&format!("{}_{}", name, suffix)))
                    .or_else(|| engine.state.resolved_assets.get(arg_key))
                    .cloned()
                    .unwrap_or_default()
            };
            let mut pbr = crate::game_export::PbrAssetIds {
                mesh_id: resolve_scene_asset("mesh_id", "Mesh"),
                color_map: resolve_scene_asset("color_map", "Color"),
                normal_map: resolve_scene_asset("normal_map", "Normal"),
                roughness_map: resolve_scene_asset("roughness_map", "Roughness"),
                metalness_map: resolve_scene_asset("metalness_map", "Metalness"),
                emissive_mask: resolve_scene_asset("emissive_mask", "Emissive"),
                emissive_strength: args.get("emissive_strength").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                fbx_path: out_fbx.to_string(),
                alpha_mode: explicit_alpha.unwrap_or("Overlay").to_string(),
                material_pbr: Vec::new(),
                ground_seat,
                target_height_studs,
                export_colliders,
                collision_fidelity,
                material_variant,
                studs_per_tile,
            };

            let mut extra = String::new();
            let mut upload_warnings: Vec<String> = Vec::new();
            let mut m_assets: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let cfg_opt = if upload_mesh || upload_tex {
                match load_cloud_cfg(args) {
                    Ok(c) => Some(c),
                    Err(e) => return tool_err(e),
                }
            } else {
                None
            };

            let (glb_bytes, fbx_bytes) = if bake_atlas {
                let baked = match crate::mesh::bake_scene_pbr_atlas_ex(engine, atlas_res, bake_ao, uv_world_scale) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("bake_atlas error: {}", e)),
                };
                if explicit_alpha.is_none() && baked.has_alpha {
                    pbr.alpha_mode = "Transparency".into();
                }
                let col_path = asset_dir.join(format!("{}_Atlas_Color.png", name)).to_string_lossy().to_string();
                let nrm_path = asset_dir.join(format!("{}_Atlas_Normal.png", name)).to_string_lossy().to_string();
                let rgh_path = asset_dir.join(format!("{}_Atlas_Roughness.png", name)).to_string_lossy().to_string();
                let met_path = asset_dir.join(format!("{}_Atlas_Metalness.png", name)).to_string_lossy().to_string();
                let _ = write_file_auto(&col_path, &baked.color_png);
                let _ = write_file_auto(&nrm_path, &baked.normal_png);
                let _ = write_file_auto(&rgh_path, &baked.roughness_png);
                let _ = write_file_auto(&met_path, &baked.metalness_png);

                let (m_min, m_max, m_sz, m_ctr, m_off, m_look) =
                    super::handlers_roblox_split::compute_scene_roblox_axes_summary(engine, roblox_axes);
                let manifest_path = asset_dir.join(format!("{}_materials.json", name)).to_string_lossy().to_string();
                let unified_manifest_path = asset_dir.join("manifest.json").to_string_lossy().to_string();
                let tiles_json: Vec<Value> = baked.tiles.iter().map(|t| json!({
                    "material": t.material,
                    "uv_rect": [t.u0, t.v0, t.u1, t.v1],
                    "triangles": t.tri_count,
                    "has_alpha": t.has_alpha
                })).collect();
                let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
                let mut atlas_subs: Vec<Value> = Vec::new();
                for (o, m, wm) in engine.build_all_meshes() {
                    if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() {
                        continue;
                    }
                    let mut wm_m = (*m).clone();
                    wm_m.transform(wm);
                    let (_, _, rbx_size, rbx_center) = super::handlers_roblox_split::compute_mesh_roblox_bounds(&wm_m, engine.studs_scale(), roblox_axes);
                    let sub_off = [r4(rbx_center[0] - m_ctr[0]), r4(rbx_center[1] - m_min[1]), r4(rbx_center[2] - m_ctr[2])];
                    atlas_subs.push(json!({
                        "submesh": o.id,
                        "material": o.material,
                        "roblox_size": rbx_size,
                        "roblox_center": rbx_center,
                        "roblox_offset": sub_off,
                        "roblox_look_vector": m_look
                    }));
                }
                let manifest = json!({
                    "mode": "bake_atlas",
                    "model": name,
                    "fbx": out_fbx,
                    "units": engine.state.units,
                    "axes_verified": true,
                    "roblox_axes": roblox_axes,
                    "meshforge_front": [0.0, 0.0, 1.0],
                    "fbx_rotation_y_deg": if roblox_axes { 180.0 } else { 0.0 },
                    "studs_per_unit": engine.studs_scale(),
                    "roblox_look_vector": m_look,
                    "roblox_up_vector": [0.0, 1.0, 0.0],
                    "roblox_right_vector": if roblox_axes { [1.0, 0.0, 0.0] } else { [-1.0, 0.0, 0.0] },
                    "roblox_offset": m_off,
                    "roblox_pivot_bottom_center": [m_ctr[0], m_min[1], m_ctr[2]],
                    "roblox_min": m_min,
                    "roblox_max": m_max,
                    "model_size": m_sz,
                    "model_center": m_ctr,
                    "pivot_mode": pivot_mode,
                    "baked_min_y": m_min[1],
                    "attributes": attrs_json,
                    "atlas_res": atlas_res,
                    "alpha_mode": pbr.alpha_mode,
                    "color_map": col_path,
                    "normal_map": nrm_path,
                    "roughness_map": rgh_path,
                    "metalness_map": met_path,
                    "tiles": tiles_json,
                    "submeshes": atlas_subs
                });
                let manifest_str = serde_json::to_string_pretty(&manifest).unwrap_or_default();
                let _ = write_file_auto(&manifest_path, &manifest_str);
                let _ = write_file_auto(&unified_manifest_path, &manifest_str);

                let area_stud2 = super::handlers_roblox_split::compute_scene_surface_area_stud2(engine);
                if area_stud2 > 64.0 {
                    upload_warnings.push(format!(
                        "Surface area {:.1} stud^2 > 64 stud^2: bake_atlas packs all materials into 1 {}px atlas (low texel density). Use split_by_material=true + material_textures/pbr_textures_dir for 120-200 px/stud.",
                        area_stud2, atlas_res
                    ));
                }
                if upload_tex {
                    if let Some(ref cfg) = cfg_opt {
                        let mut atlas_jobs: Vec<crate::roblox_cloud::BatchUploadItem> = Vec::new();
                        if pbr.color_map.is_empty() {
                            atlas_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                key: "C".into(), display_name: format!("{}_Atlas_Color", name),
                                asset_type: "Image".into(), filename: "atlas_color.png".into(), mime: "image/png".into(), bytes: baked.color_png.clone(),
                            });
                        }
                        if pbr.normal_map.is_empty() {
                            atlas_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                key: "N".into(), display_name: format!("{}_Atlas_Normal", name),
                                asset_type: "Image".into(), filename: "atlas_normal.png".into(), mime: "image/png".into(), bytes: baked.normal_png.clone(),
                            });
                        }
                        if pbr.roughness_map.is_empty() {
                            atlas_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                key: "R".into(), display_name: format!("{}_Atlas_Rough", name),
                                asset_type: "Image".into(), filename: "atlas_rough.png".into(), mime: "image/png".into(), bytes: baked.roughness_png.clone(),
                            });
                        }
                        if pbr.metalness_map.is_empty() {
                            atlas_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                key: "M".into(), display_name: format!("{}_Atlas_Metal", name),
                                asset_type: "Image".into(), filename: "atlas_metal.png".into(), mime: "image/png".into(), bytes: baked.metalness_png.clone(),
                            });
                        }
                        for (k, res) in crate::roblox_cloud::upload_assets_parallel(cfg, &atlas_jobs, concurrency) {
                            if let Ok(r) = res {
                                match k.as_str() {
                                    "C" => pbr.color_map = r.rbx_url,
                                    "N" => pbr.normal_map = r.rbx_url,
                                    "R" => pbr.roughness_map = r.rbx_url,
                                    "M" => pbr.metalness_map = r.rbx_url,
                                    _ => {}
                                }
                            }
                        }
                    }
                }

                let mut tmp = SceneEngine::empty();
                tmp.state.units = engine.state.units.clone();
                let ckey = tmp.register_custom_mesh(baked.mesh);
                let mut mat_atlas = crate::scene::MaterialDef::default_mat("atlas");
                mat_atlas.color = "#ffffff".into();
                mat_atlas.roughness = 0.85;
                if baked.has_alpha { mat_atlas.blend = "alpha".into(); }
                tmp.state.materials.insert("atlas".into(), mat_atlas);
                tmp.state.objects.push(crate::scene::SceneObject {
                    id: name.to_string(),
                    kind: "custom".into(),
                    params: vec![ckey],
                    pos: [0.0; 3],
                    rot: [0.0; 3],
                    scale: [1.0; 3],
                    material: "atlas".into(),
                    parent: None,
                    mods: Vec::new(),
                    visible: true,
                    anim: None,
                    rig_attach: None,
                    collider: None,
                    morphs: Vec::new(),
                    is_ref: false,
                    face_mats: Vec::new(),
                    inverted_hull: false,
                });
                let glb = crate::export::export_glb_ex(&tmp, &crate::export::GlbExportOptions {
                    target_engine: "roblox".into(),
                    lod_ratio: 1.0,
                    max_tris: 18000,
                    embed_textures: !upload_tex,
                });
                let fbx = export_fbx_binary(&tmp, &FbxExportOptions {
                    merge_meshes: true,
                    merge_by_material: false,
                    roblox_axes,
                    model_name: name.to_string(),
                    include_rigs: false,
                    uv_world_scale: 0.0,
                });
                extra.push_str(&format!(" + PBR Atlas {}px ({} materials) + {}", atlas_res, baked.tiles.len(), manifest_path));
                (glb, fbx)
            } else {
                let glb = crate::export::export_glb_ex(
                    engine,
                    &crate::export::GlbExportOptions {
                        target_engine: "roblox".into(),
                        lod_ratio: 1.0,
                        max_tris: 18000,
                        embed_textures: !upload_tex && !merge_by_material,
                    },
                );
                let fbx = export_fbx_binary(engine, &FbxExportOptions {
                    merge_meshes,
                    merge_by_material,
                    roblox_axes,
                    model_name: name.to_string(),
                    include_rigs: !merge_meshes && !merge_by_material && !engine.state.rigs.is_empty(),
                    uv_world_scale,
                });
                (glb, fbx)
            };

            if let Err(e) = write_file_auto(out_glb, &glb_bytes) {
                return tool_err(format!("Write GLB error {}: {}", out_glb, e));
            }
            if let Err(e) = write_file_auto(out_fbx, &fbx_bytes) {
                return tool_err(format!("Write FBX error {}: {}", out_fbx, e));
            }
            extra.push_str(&format!(
                " + Binary FBX 7.4 {} ({} B, merge_meshes={}, merge_by_material={}, split_by_material={}, bake_atlas={})",
                out_fbx, fbx_bytes.len(), merge_meshes, merge_by_material, split_by_material, bake_atlas
            ));

            let mut rig_manifest_out: Option<Value> = None;
            if split_articulated {
                engine.state.rig_previews = prev_rig_previews.clone();
                let split_res = super::handlers_roblox_rig::export_split_articulated(
                    engine,
                    name,
                    split_by_kind,
                    &asset_dir,
                    atlas_res,
                    bake_ao,
                    uv_world_scale,
                    roblox_axes,
                    shared_atlas,
                    upload_mesh,
                    upload_tex,
                    concurrency,
                    polaris,
                    cfg_opt.as_ref(),
                    &mut pbr,
                    &mut m_assets,
                    &mut upload_warnings,
                );
                engine.state.rig_previews.clear();
                match split_res {
                    Ok((art_note, manifest_val, _installer_path)) => {
                        extra.push_str(&art_note);
                        rig_manifest_out = Some(manifest_val);
                    }
                    Err(e) => return tool_err(e),
                }
            } else if split_by_material {
                match super::handlers_roblox_split::export_split_by_material(
                    engine,
                    name,
                    &asset_dir,
                    atlas_res,
                    bake_ao,
                    uv_world_scale,
                    roblox_axes,
                    material_variant,
                    studs_per_tile,
                    &emissive_mode,
                    upload_mesh,
                    upload_tex,
                    concurrency,
                    cfg_opt.as_ref(),
                    material_textures,
                    pbr_textures_dir,
                    &mut pbr,
                    &mut m_assets,
                    &mut upload_warnings,
                ) {
                    Ok(split_note) => extra.push_str(&split_note),
                    Err(e) => return tool_err(e),
                }
            } else if merge_by_material {
                let mut seen_mats: Vec<String> = Vec::new();
                let mut by_mat_world: std::collections::HashMap<String, crate::mesh::Mesh> = std::collections::HashMap::new();
                let mut by_mat_count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
                let mut by_mat_inverted: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
                for (o, m, wm) in engine.build_all_meshes() {
                    if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() { continue; }
                    if !seen_mats.iter().any(|x| x == &o.material) {
                        seen_mats.push(o.material.clone());
                    }
                    *by_mat_count.entry(o.material.clone()).or_insert(0) += 1;
                    let inv_flag = by_mat_inverted.entry(o.material.clone()).or_insert(true);
                    if !o.inverted_hull { *inv_flag = false; }
                    let mut world_m = (*m).clone();
                    world_m.transform(wm);
                    if !o.inverted_hull {
                        crate::mesh::ensure_outward_winding(&mut world_m);
                    }
                    by_mat_world.entry(o.material.clone()).or_default().merge(&world_m);
                }
                let mut manifest_subs: Vec<Value> = Vec::new();
                let mut batch_jobs: Vec<crate::roblox_cloud::BatchUploadItem> = Vec::new();
                let mut sub_meta: Vec<(String, String, String, String, String, String, String, bool)> = Vec::new();
                for mid in &seen_mats {
                    let sub_name = format!("{}_{}", name, mid);
                    let default_mat = crate::scene::MaterialDef::default_mat(mid);
                    let mat = engine.state.materials.get(mid).unwrap_or(&default_mat);
                    let is_inv_outline = by_mat_inverted.get(mid).copied().unwrap_or(false);
                    if is_inv_outline {
                        let c_rgb = crate::textures::hex_to_rgb_f32(&mat.color);
                        let col_u8 = [
                            (c_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                            (c_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                            (c_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                        ];
                        let entry = crate::game_export::MaterialPbrEntry {
                            submesh_name: sub_name.clone(),
                            material: mid.clone(),
                            alpha_mode: "Overlay".to_string(),
                            double_sided: false,
                            no_shadow: true,
                            emissive_strength: 0.0,
                            emissive_color: col_u8,
                            roblox_material: String::new(),
                            base_material: "SmoothPlastic".to_string(),
                            material_variant: false,
                            organic_pattern: false,
                            studs_per_tile: 8.0,
                            ..Default::default()
                        };
                        pbr.material_pbr.push(entry);
                        sub_meta.push((sub_name, mid.clone(), String::new(), String::new(), String::new(), String::new(), String::new(), false));
                        continue;
                    }
                    let tex_has_metal = mat.texture.as_ref().map(|t| {
                        matches!(t.kind.as_str(), "rust" | "circuit" | "hex_armor" | "scifi_panel" | "forged_steel" | "damascus_steel" | "damascus" | "hamon")
                            || (t.kind == "graph" && (t.data.contains("metal") || t.data.contains("met=") || t.data.contains(",m=")))
                            || (t.kind == "img" && (t.data.contains("m=") || t.data.contains("metal=")))
                    }).unwrap_or(false);
                    let is_metallic = mat.metallic > 0.02 || tex_has_metal;
                    let mat_mesh_opt = by_mat_world.get(mid);
                    let obj_cnt = by_mat_count.get(mid).copied().unwrap_or(1);
                    let needs_geo = mat.texture.as_ref().map(crate::textures::texture_needs_mesh_geo).unwrap_or(false);
                    let is_world_tiled = material_variant
                        || mat.uv_world_scale > 1e-4
                        || uv_world_scale > 1e-4
                        || (mat.uv_scale[0] - 1.0).abs() > 0.02
                        || (mat.uv_scale[1] - 1.0).abs() > 0.02
                        || (obj_cnt > 1 && !needs_geo);
                    let bake_mesh_opt = if is_world_tiled && !needs_geo { None } else { mat_mesh_opt };
                    let (c_png, n_png, r_png, m_png) = crate::mesh::generate_pbr_1024_maps_for_mesh(
                        mat, atlas_res, bake_mesh_opt, None, None, bake_ao && !is_world_tiled,
                    );
                    let c_path = asset_dir.join(format!("{}_Color.png", sub_name)).to_string_lossy().to_string();
                    let n_path = asset_dir.join(format!("{}_Normal.png", sub_name)).to_string_lossy().to_string();
                    let r_path = asset_dir.join(format!("{}_Roughness.png", sub_name)).to_string_lossy().to_string();
                    let m_path = if is_metallic {
                        let p = asset_dir.join(format!("{}_Metalness.png", sub_name)).to_string_lossy().to_string();
                        let _ = write_file_auto(&p, &m_png);
                        p
                    } else {
                        String::new()
                    };
                    let _ = write_file_auto(&c_path, &c_png);
                    let _ = write_file_auto(&n_path, &n_png);
                    let _ = write_file_auto(&r_path, &r_png);

                    let has_emissive = mat.emissive_intensity > 0.01 && mat.emissive != "#000000";
                    let e_rgb = crate::textures::hex_to_rgb_f32(if has_emissive { &mat.emissive } else { &mat.color });
                    let em_col_u8 = [
                        (e_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                        (e_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                        (e_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                    ];
                    let mut e_path = String::new();
                    let mut e_png_opt: Option<Vec<u8>> = None;
                    if has_emissive {
                        let e_png = crate::mesh::generate_pbr_emissive_mask_png(mat, atlas_res);
                        e_path = asset_dir.join(format!("{}_Emissive.png", sub_name)).to_string_lossy().to_string();
                        let _ = write_file_auto(&e_path, &e_png);
                        e_png_opt = Some(e_png);
                    }

                    let mat_is_alpha = mat.opacity < 0.99 || mat.blend == "alpha" || mat.alpha_cut[0] > 0.0
                        || mat.texture.as_ref().map(|t| t.kind.contains("leaf") || t.kind.contains("foliage_card") || t.kind.contains("blossom") || t.kind.contains("pine")).unwrap_or(false);
                    let amode = if mat_is_alpha { "Transparency".to_string() } else { "Overlay".to_string() };
                    let base_mat_name = crate::game_export::infer_roblox_base_material(mat).to_string();
                    let rbx_mat = if has_emissive && emissive_mode == "neon" {
                        "Neon".to_string()
                    } else {
                        String::new()
                    };
                    let organic_pat = crate::game_export::is_organic_material_pattern(mat);
                    let eff_spt = crate::game_export::compute_studs_per_tile(mat, engine.studs_scale(), studs_per_tile);
                    let entry = crate::game_export::MaterialPbrEntry {
                        submesh_name: sub_name.clone(),
                        material: mid.clone(),
                        alpha_mode: amode.clone(),
                        double_sided: mat_is_alpha,
                        emissive_strength: if has_emissive { mat.emissive_intensity } else { 0.0 },
                        emissive_color: em_col_u8,
                        roblox_material: rbx_mat,
                        base_material: base_mat_name,
                        material_variant: material_variant && !mat_is_alpha && !has_emissive,
                        organic_pattern: organic_pat,
                        studs_per_tile: eff_spt,
                        ..Default::default()
                    };
                    let idx_e = pbr.material_pbr.len();
                    if upload_tex && cfg_opt.is_some() {
                        batch_jobs.push(crate::roblox_cloud::BatchUploadItem {
                            key: format!("{}:C:{}", idx_e, sub_name), display_name: format!("{}_Color", sub_name),
                            asset_type: "Image".into(), filename: "color.png".into(), mime: "image/png".into(), bytes: c_png,
                        });
                        batch_jobs.push(crate::roblox_cloud::BatchUploadItem {
                            key: format!("{}:N:{}", idx_e, sub_name), display_name: format!("{}_Normal", sub_name),
                            asset_type: "Image".into(), filename: "normal.png".into(), mime: "image/png".into(), bytes: n_png,
                        });
                        batch_jobs.push(crate::roblox_cloud::BatchUploadItem {
                            key: format!("{}:R:{}", idx_e, sub_name), display_name: format!("{}_Rough", sub_name),
                            asset_type: "Image".into(), filename: "rough.png".into(), mime: "image/png".into(), bytes: r_png,
                        });
                        if is_metallic {
                            batch_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                key: format!("{}:M:{}", idx_e, sub_name), display_name: format!("{}_Metal", sub_name),
                                asset_type: "Image".into(), filename: "metal.png".into(), mime: "image/png".into(), bytes: m_png,
                            });
                        }
                        if let Some(e_png) = e_png_opt {
                            batch_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                key: format!("{}:E:{}", idx_e, sub_name), display_name: format!("{}_Emissive", sub_name),
                                asset_type: "Image".into(), filename: "emissive.png".into(), mime: "image/png".into(), bytes: e_png,
                            });
                        }
                    }
                    sub_meta.push((sub_name, mid.clone(), amode, c_path, n_path, r_path, m_path, has_emissive));
                    pbr.material_pbr.push(entry);
                    let _ = e_path;
                }
                if let Some(ref cfg) = cfg_opt {
                    if upload_mesh && pbr.mesh_id.is_empty() {
                        batch_jobs.push(crate::roblox_cloud::BatchUploadItem {
                            key: "MESH".into(), display_name: name.to_string(),
                            asset_type: "Model".into(), filename: format!("{}.fbx", name), mime: "model/fbx".into(), bytes: fbx_bytes.clone(),
                        });
                    }
                    if !batch_jobs.is_empty() {
                        for (k, res) in crate::roblox_cloud::upload_assets_parallel(cfg, &batch_jobs, 5) {
                            if k == "MESH" {
                                match res {
                                    Ok(r) => pbr.mesh_id = r.rbx_url,
                                    Err(e) => return tool_err(format!("Binary FBX Open Cloud upload failed: {}", e)),
                                }
                            } else if let Ok(r) = res {
                                if let Some(w) = r.warning.clone() {
                                    upload_warnings.push(w);
                                }
                                let parts: Vec<&str> = k.splitn(3, ':').collect();
                                if parts.len() == 3 {
                                    if let Ok(idx_e) = parts[0].parse::<usize>() {
                                        if let Some(ent) = pbr.material_pbr.get_mut(idx_e) {
                                            match parts[1] {
                                                "C" => { ent.color_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Color", parts[2]), r.rbx_url); }
                                                "N" => { ent.normal_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Normal", parts[2]), r.rbx_url); }
                                                "R" => { ent.roughness_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Roughness", parts[2]), r.rbx_url); }
                                                "M" => { ent.metalness_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Metalness", parts[2]), r.rbx_url); }
                                                "E" => { ent.emissive_mask = r.rbx_url.clone(); m_assets.insert(format!("{}_Emissive", parts[2]), r.rbx_url); }
                                                _ => {}
                                            }
                                        }
                                    }
                                }
                            } else if let Err(e) = res {
                                upload_warnings.push(format!("Texture upload '{}' failed: {}", k, e));
                            }
                        }
                    }
                }
                let (m_min, m_max, m_sz, m_ctr, m_off, m_look) =
                    super::handlers_roblox_split::compute_scene_roblox_axes_summary(engine, roblox_axes);
                for (idx_e, (sub_name, mid, amode, c_path, n_path, r_path, m_path, has_emissive)) in sub_meta.into_iter().enumerate() {
                    let entry = &pbr.material_pbr[idx_e];
                    let e_path = if has_emissive {
                        asset_dir.join(format!("{}_Emissive.png", sub_name)).to_string_lossy().to_string()
                    } else {
                        String::new()
                    };
                    let (rbx_size, rbx_center) = by_mat_world
                        .get(&mid)
                        .map(|wm_m| {
                            let (_, _, sz, ctr) = super::handlers_roblox_split::compute_mesh_roblox_bounds(wm_m, engine.studs_scale(), roblox_axes);
                            (sz, ctr)
                        })
                        .unwrap_or(([0.0; 3], [0.0; 3]));
                    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
                    let sub_off = [r4(rbx_center[0] - m_ctr[0]), r4(rbx_center[1] - m_min[1]), r4(rbx_center[2] - m_ctr[2])];
                    let mat_em_hex = engine.state.materials.get(&mid).map(|m| m.emissive.clone()).unwrap_or_default();
                    manifest_subs.push(json!({
                        "submesh": sub_name,
                        "material": mid,
                        "roblox_size": rbx_size,
                        "roblox_center": rbx_center,
                        "roblox_offset": sub_off,
                        "roblox_look_vector": m_look,
                        "alpha_mode": amode,
                        "double_sided": entry.double_sided,
                        "roblox_material": if !entry.roblox_material.is_empty() { entry.roblox_material.clone() } else if has_emissive { "Neon".to_string() } else { "SmoothPlastic".to_string() },
                        "color_png": c_path,
                        "normal_png": n_path,
                        "roughness_png": r_path,
                        "metalness_png": m_path,
                        "emissive_png": e_path,
                        "color_map": entry.color_map,
                        "normal_map": entry.normal_map,
                        "roughness_map": entry.roughness_map,
                        "metalness_map": entry.metalness_map,
                        "emissive_mask": entry.emissive_mask,
                        "emissive_strength": entry.emissive_strength,
                        "emissive_color": if has_emissive { mat_em_hex } else { String::new() }
                    }));
                }
                let manifest_path = asset_dir.join(format!("{}_materials.json", name)).to_string_lossy().to_string();
                let unified_manifest_path = asset_dir.join("manifest.json").to_string_lossy().to_string();
                let manifest = json!({
                    "mode": "merge_by_material",
                    "model": name,
                    "fbx": out_fbx,
                    "units": engine.state.units,
                    "axes_verified": true,
                    "roblox_axes": roblox_axes,
                    "meshforge_front": [0.0, 0.0, 1.0],
                    "fbx_rotation_y_deg": if roblox_axes { 180.0 } else { 0.0 },
                    "studs_per_unit": engine.studs_scale(),
                    "roblox_look_vector": m_look,
                    "roblox_up_vector": [0.0, 1.0, 0.0],
                    "roblox_right_vector": if roblox_axes { [1.0, 0.0, 0.0] } else { [-1.0, 0.0, 0.0] },
                    "roblox_offset": m_off,
                    "roblox_pivot_bottom_center": [m_ctr[0], m_min[1], m_ctr[2]],
                    "roblox_min": m_min,
                    "roblox_max": m_max,
                    "model_size": m_sz,
                    "model_center": m_ctr,
                    "pivot_mode": pivot_mode,
                    "baked_min_y": m_min[1],
                    "attributes": attrs_json,
                    "submeshes": manifest_subs
                });
                let manifest_str = serde_json::to_string_pretty(&manifest).unwrap_or_default();
                let _ = write_file_auto(&manifest_path, &manifest_str);
                let _ = write_file_auto(&unified_manifest_path, &manifest_str);
                if export_material_variants {
                    let mv_specs: Vec<crate::game_export::RobloxMaterialVariantSpec> = pbr
                        .material_pbr
                        .iter()
                        .filter(|e| e.alpha_mode != "Transparency")
                        .map(|e| crate::game_export::RobloxMaterialVariantSpec {
                            variant_name: format!("{}_{}", name, e.material),
                            material_key: e.material.clone(),
                            base_material: if e.base_material.is_empty() { "SmoothPlastic".into() } else { e.base_material.clone() },
                            organic_pattern: e.organic_pattern,
                            studs_per_tile: e.studs_per_tile,
                            color_map: e.color_map.clone(),
                            normal_map: e.normal_map.clone(),
                            roughness_map: e.roughness_map.clone(),
                            metalness_map: e.metalness_map.clone(),
                        })
                        .collect();
                    if !mv_specs.is_empty() {
                        let mv_path = asset_dir.join(format!("{}_MaterialVariants.luau", name)).to_string_lossy().to_string();
                        let mv_luau = crate::game_export::build_roblox_material_variants_luau(&mv_specs, polaris);
                        let _ = write_file_auto(&mv_path, &mv_luau);
                        extra.push_str(&format!(" + MaterialVariants {}", mv_path));
                    }
                }
                extra.push_str(&format!(" + {} sub-meshes manifest {}", manifest_subs.len(), unified_manifest_path));
            } else if !bake_atlas {
                let (m_min, m_max, m_sz, m_ctr, m_off, m_look) =
                    super::handlers_roblox_split::compute_scene_roblox_axes_summary(engine, roblox_axes);
                let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
                let mut part_subs: Vec<Value> = Vec::new();
                for (o, m, wm) in engine.build_all_meshes() {
                    if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() {
                        continue;
                    }
                    let mut wm_m = (*m).clone();
                    wm_m.transform(wm);
                    let (_, _, rbx_size, rbx_center) = super::handlers_roblox_split::compute_mesh_roblox_bounds(&wm_m, engine.studs_scale(), roblox_axes);
                    let sub_off = [r4(rbx_center[0] - m_ctr[0]), r4(rbx_center[1] - m_min[1]), r4(rbx_center[2] - m_ctr[2])];
                    part_subs.push(json!({
                        "submesh": o.id,
                        "material": o.material,
                        "roblox_size": rbx_size,
                        "roblox_center": rbx_center,
                        "roblox_offset": sub_off,
                        "roblox_look_vector": m_look
                    }));
                }
                let manifest_path = asset_dir.join(format!("{}_materials.json", name)).to_string_lossy().to_string();
                let unified_manifest_path = asset_dir.join("manifest.json").to_string_lossy().to_string();
                let manifest = json!({
                    "mode": if merge_meshes { "merge_meshes" } else { "scene_parts" },
                    "model": name,
                    "fbx": out_fbx,
                    "glb": out_glb,
                    "units": engine.state.units,
                    "axes_verified": true,
                    "roblox_axes": roblox_axes,
                    "meshforge_front": [0.0, 0.0, 1.0],
                    "fbx_rotation_y_deg": if roblox_axes { 180.0 } else { 0.0 },
                    "studs_per_unit": engine.studs_scale(),
                    "roblox_look_vector": m_look,
                    "roblox_up_vector": [0.0, 1.0, 0.0],
                    "roblox_right_vector": if roblox_axes { [1.0, 0.0, 0.0] } else { [-1.0, 0.0, 0.0] },
                    "roblox_offset": m_off,
                    "roblox_pivot_bottom_center": [m_ctr[0], m_min[1], m_ctr[2]],
                    "roblox_min": m_min,
                    "roblox_max": m_max,
                    "model_size": m_sz,
                    "model_center": m_ctr,
                    "pivot_mode": pivot_mode,
                    "baked_min_y": m_min[1],
                    "attributes": attrs_json,
                    "submeshes": part_subs
                });
                let manifest_str = serde_json::to_string_pretty(&manifest).unwrap_or_default();
                let _ = write_file_auto(&manifest_path, &manifest_str);
                let _ = write_file_auto(&unified_manifest_path, &manifest_str);
                extra.push_str(&format!(" + manifest {}", unified_manifest_path));
            }

            let pbr_prefix = args.get("pbr_prefix").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if !split_by_material && !split_articulated {
            if let Some(ref cfg) = cfg_opt {
                if upload_mesh && pbr.mesh_id.is_empty() {
                    // Roblox Open Cloud Assets API v1 requires Binary FBX 7.4 for Model/Mesh ingestion!
                    match crate::roblox_cloud::upload_asset_bytes(cfg, name, "Model", &format!("{}.fbx", name), "model/fbx", &fbx_bytes) {
                        Ok(res) => pbr.mesh_id = res.rbx_url,
                        Err(e) => return tool_err(format!("Binary FBX Open Cloud upload failed: {}", e)),
                    }
                }
                if upload_tex && !bake_atlas && !merge_by_material {
                    let mut tex_jobs: Vec<crate::roblox_cloud::BatchUploadItem> = Vec::new();
                    if let Some(pref) = pbr_prefix {
                        for (code, suffix, already) in [
                            ("C", "Color", !pbr.color_map.is_empty()),
                            ("N", "Normal", !pbr.normal_map.is_empty()),
                            ("R", "Roughness", !pbr.roughness_map.is_empty()),
                            ("M", "Metalness", !pbr.metalness_map.is_empty()),
                        ] {
                            if already { continue; }
                            let p = format!("{}_{}.png", pref, suffix);
                            if let Ok(bytes) = std::fs::read(&p) {
                                tex_jobs.push(crate::roblox_cloud::BatchUploadItem {
                                    key: code.into(), display_name: format!("{}_{}", name, suffix),
                                    asset_type: "Image".into(), filename: format!("{}.png", suffix.to_lowercase()), mime: "image/png".into(), bytes,
                                });
                            }
                        }
                    } else if let Some((mid, mat)) = engine.state.materials.iter().find(|(k, _)| k.as_str() != "default").or_else(|| engine.state.materials.iter().next()) {
                        let mut merged_m = crate::mesh::Mesh::new();
                        for (o, m, wm) in engine.build_all_meshes() {
                            if o.visible && !o.is_ref && o.material == *mid && !m.positions.is_empty() {
                                let mut wm_m = (*m).clone();
                                wm_m.transform(wm);
                                crate::mesh::ensure_outward_winding(&mut wm_m);
                                merged_m.merge(&wm_m);
                            }
                        }
                        let m_opt = if merged_m.positions.is_empty() { None } else { Some(&merged_m) };
                        let (c_png, n_png, r_png, m_png) = crate::mesh::generate_pbr_1024_maps_for_mesh(
                            mat, atlas_res, m_opt, None, None, bake_ao && !material_variant,
                        );
                        if pbr.color_map.is_empty() { tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: "C".into(), display_name: format!("{}_{}_Color", name, mid), asset_type: "Image".into(), filename: "color.png".into(), mime: "image/png".into(), bytes: c_png }); }
                        if pbr.normal_map.is_empty() { tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: "N".into(), display_name: format!("{}_{}_Normal", name, mid), asset_type: "Image".into(), filename: "normal.png".into(), mime: "image/png".into(), bytes: n_png }); }
                        if pbr.roughness_map.is_empty() { tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: "R".into(), display_name: format!("{}_{}_Rough", name, mid), asset_type: "Image".into(), filename: "rough.png".into(), mime: "image/png".into(), bytes: r_png }); }
                        if pbr.metalness_map.is_empty() { tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: "M".into(), display_name: format!("{}_{}_Metal", name, mid), asset_type: "Image".into(), filename: "metal.png".into(), mime: "image/png".into(), bytes: m_png }); }
                    }
                    if !tex_jobs.is_empty() {
                        for (k, res) in crate::roblox_cloud::upload_assets_parallel(cfg, &tex_jobs, concurrency) {
                            if let Ok(r) = res {
                                match k.as_str() {
                                    "C" => pbr.color_map = r.rbx_url,
                                    "N" => pbr.normal_map = r.rbx_url,
                                    "R" => pbr.roughness_map = r.rbx_url,
                                    "M" => pbr.metalness_map = r.rbx_url,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            }
            let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
            });
            if let Some(apath) = assets_out {
                if !pbr.mesh_id.is_empty() { m_assets.insert(format!("{}_Mesh", name), pbr.mesh_id.clone()); }
                if !pbr.color_map.is_empty() { m_assets.insert(format!("{}_Color", name), pbr.color_map.clone()); }
                if !pbr.normal_map.is_empty() { m_assets.insert(format!("{}_Normal", name), pbr.normal_map.clone()); }
                if !pbr.roughness_map.is_empty() { m_assets.insert(format!("{}_Roughness", name), pbr.roughness_map.clone()); }
                if !pbr.metalness_map.is_empty() { m_assets.insert(format!("{}_Metalness", name), pbr.metalness_map.clone()); }
                if !m_assets.is_empty() {
                    let _ = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &m_assets);
                }
            }
            if let Some(cat_path) = args.get("out_catalog").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let exp_h = target_height_studs.unwrap_or_else(|| crate::game_export::estimate_scene_height_studs(engine) * scale);
                let entry = crate::game_export::ModelCatalogEntry {
                    name: name.to_string(),
                    mesh_id: pbr.mesh_id.clone(),
                    height: exp_h,
                    sub_mats: pbr.material_pbr.iter().map(crate::game_export::CatalogSubMat::from).collect(),
                };
                match crate::game_export::merge_and_write_model_catalog_luau(std::path::Path::new(cat_path), &entry) {
                    Ok(total) => extra.push_str(&format!(" + Catalog {} ({} models)", cat_path, total)),
                    Err(e) => upload_warnings.push(e),
                }
            }
            if !upload_warnings.is_empty() {
                extra.push_str(&format!(" | WARNINGS: {}", upload_warnings.join(" ; ")));
            }
            let luau = crate::game_export::build_roblox_meshpart_luau(
                engine, name, out_glb, &pbr, target, attach, [0.0, 0.0, 0.0], scale, polaris,
            );
            if let Err(e) = write_file_auto(out_luau, &luau) {
                return tool_err(format!("Write error {}: {}", out_luau, e));
            }
            if let Some(rbxmx_path) = args.get("out_rbxmx").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let rbxmx_xml = if let Some(ref man) = rig_manifest_out {
                    crate::game_export::build_articulated_rbxmx_from_manifest(man)
                } else {
                    crate::game_export::export_scene_roblox_model_rbxmx(
                        engine, name, &pbr, scale, merge_by_material,
                    )
                };
                if let Err(e) = write_file_auto(rbxmx_path, &rbxmx_xml) {
                    return tool_err(format!("Write error {}: {}", rbxmx_path, e));
                }
                extra.push_str(&format!(" + RBXMX {}", rbxmx_path));
            }
            if let Some(bpy) = args.get("out_blender_py").and_then(|v| v.as_str()) {
                let py_src = crate::game_export::build_blender_bridge_py(out_glb, name);
                let _ = write_file_auto(bpy, &py_src);
                extra.push_str(&format!(" + Blender bridge {}", bpy));
            }
            if let Some(uvg) = args.get("out_uv_guide").and_then(|v| v.as_str()) {
                if let Some(first_obj) = engine.state.objects.iter().find(|o| o.visible && !o.is_ref && !o.id.starts_with("UCX_")) {
                    let m = engine.get_object_mesh(first_obj);
                    let png = crate::mesh::render_uv_guide_png(&m, atlas_res);
                    let _ = write_file_auto(uvg, &png);
                    extra.push_str(&format!(" + UV guide {}", uvg));
                }
            }
            if lods > 1 {
                let ratios: &[f32] = &[1.0, 0.50, 0.20];
                let mut lod_paths = Vec::new();
                for li in 1..lods {
                    let ratio = ratios[li.min(ratios.len() - 1)];
                    let mut lod_eng = engine.snapshot_for_read();
                    for o in &mut lod_eng.state.objects {
                        if o.visible && !o.is_ref && !o.id.starts_with("UCX_") {
                            o.mods.push(format!("decimate:{:.2}", ratio));
                        }
                    }
                    let lfbx = export_fbx_binary(&lod_eng, &FbxExportOptions {
                        merge_meshes,
                        merge_by_material,
                        roblox_axes,
                        model_name: format!("{}_LOD{}", name, li),
                        include_rigs: false,
                        uv_world_scale,
                    });
                    let lp = asset_dir.join(format!("{}_LOD{}.fbx", name, li)).to_string_lossy().to_string();
                    if write_file_auto(&lp, &lfbx).is_ok() {
                        lod_paths.push(lp);
                    }
                }
                if !lod_paths.is_empty() {
                    extra.push_str(&format!(" + Auto-LODs {:?}", lod_paths));
                }
            }
            if emit_rig_manifest && rig_manifest_out.is_none() {
                engine.state.rig_previews = prev_rig_previews.clone();
                let man = super::handlers_roblox_rig::build_scene_rig_manifest(engine, name, "group", roblox_axes, Some(&pbr));
                engine.state.rig_previews.clear();
                let mp = asset_dir.join(format!("{}_rig_manifest.json", name)).to_string_lossy().to_string();
                let _ = write_file_auto(&mp, &serde_json::to_string_pretty(&man).unwrap_or_default());
                extra.push_str(&format!(" + rig_manifest {}", mp));
                rig_manifest_out = Some(man);
            }
            if let Some(man) = rig_manifest_out {
                let summary = format!(
                    "Exported AAA Roblox Articulated Model '{}' -> {} + {} ({} bytes GLB, mesh_id='{}', units='{}', polaris={}){}",
                    name, out_luau, out_glb, glb_bytes.len(), pbr.mesh_id, engine.state.units, polaris, extra
                );
                return tool_ok(serde_json::to_string(&json!({
                    "summary": summary,
                    "rig_manifest": man
                })).unwrap_or(summary));
            }
            tool_ok(format!(
                "Exported AAA Roblox MeshPart+SurfaceAppearance '{}' -> {} + {} ({} bytes GLB, mesh_id='{}', units='{}', polaris={}){}",
                name, out_luau, out_glb, glb_bytes.len(), pbr.mesh_id, engine.state.units, polaris, extra
            ))
            })();
            let _ = (prev_units, prev_rig_previews);
            export_res
        }
        "roblox_install_rig" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let target_parent = args.get("target_parent").and_then(|v| v.as_str()).unwrap_or("Workspace");
            let split_by = args.get("split_by").and_then(|v| v.as_str()).unwrap_or("group");
            let roblox_axes = args.get("roblox_axes").and_then(|v| v.as_bool()).unwrap_or(true);
            let manifest: Value = if let Some(raw) = args.get("manifest_json").and_then(|v| v.as_str()) {
                match serde_json::from_str(raw) {
                    Ok(v) => v,
                    Err(e) => return tool_err(format!("Invalid manifest_json: {}", e)),
                }
            } else if let Some(obj) = args.get("manifest").filter(|v| v.is_object()) {
                obj.clone()
            } else if let Some(mp) = args.get("manifest_path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                match std::fs::read_to_string(mp).and_then(|s| serde_json::from_str(&s).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))) {
                    Ok(v) => v,
                    Err(e) => return tool_err(format!("Failed reading manifest_path '{}': {}", mp, e)),
                }
            } else {
                let mname = args.get("name").and_then(|v| v.as_str()).unwrap_or("ArticulatedModel");
                super::handlers_roblox_rig::build_scene_rig_manifest(engine, mname, split_by, roblox_axes, None)
            };
            let mname = args
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| manifest.get("model").and_then(|v| v.as_str()))
                .unwrap_or("ArticulatedModel");
            let default_out = if let Some(pr) = polaris_root {
                std::path::Path::new(pr)
                    .join("src/Shared/Models")
                    .join(format!("{}RigInstaller.luau", mname))
                    .to_string_lossy()
                    .to_string()
            } else {
                format!("{}_RigInstaller.luau", mname)
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_out);
            let luau = super::handlers_roblox_rig::build_roblox_rig_installer_luau(&manifest, target_parent, polaris);
            if let Err(e) = write_file_auto(out_luau, &luau) {
                return tool_err(format!("Write error {}: {}", out_luau, e));
            }
            tool_ok(serde_json::to_string(&json!({
                "model": mname,
                "out_luau": out_luau,
                "polaris_module": polaris,
                "shared_surface_appearance_clone": true,
                "parts": manifest["parts"].as_array().map(|a| a.len()).unwrap_or(0),
                "joints": manifest["joints"].as_array().map(|a| a.len()).unwrap_or(0),
                "attachments": manifest["attachments"].as_array().map(|a| a.len()).unwrap_or(0),
                "bytes": luau.len()
            })).unwrap_or_default())
        }
        "roblox_scene_export" => {
            let sname = args.get("name").and_then(|v| v.as_str()).unwrap_or("MeshForgeScene");
            let out_rbxmx = args.get("out_rbxmx").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let explicit_luau = args.get("out_luau").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let out_luau_opt = explicit_luau.or_else(|| if out_rbxmx.is_none() { Some("roblox_scene_layout.luau") } else { None });
            let include_terrain = args.get("include_terrain").and_then(|v| v.as_bool()).unwrap_or(true);
            let ground_seat = args.get("ground_seat").and_then(|v| v.as_bool()).unwrap_or(true);
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let emit_mat_lib = args.get("material_library").and_then(|v| v.as_bool()).unwrap_or(true);
            let use_variants = args.get("material_variant").and_then(|v| v.as_bool()).unwrap_or(false);
            let instances: Vec<Value> = args.get("instances")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let include_scene_objects = args
                .get("include_scene_objects")
                .and_then(|v| v.as_bool())
                .unwrap_or(instances.is_empty());
            let mut mesh_ids: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            if let Some(map) = args.get("mesh_ids").and_then(|v| v.as_object()) {
                for (k, v) in map {
                    if let Some(s) = v.as_str() {
                        mesh_ids.insert(k.clone(), s.to_string());
                    }
                }
            }
            let prev_units = engine.state.units.clone();
            if let Some(u_ov) = args.get("units").and_then(|v| v.as_str()).map(|s| s.trim().to_lowercase()) {
                if u_ov == "studs" || u_ov == "meters" {
                    engine.state.units = u_ov;
                }
            }
            let u_scale = engine.studs_scale();

            // Build unified material library entries (shared by MaterialLibrary.luau and .rbxmx!)
            let mut entries: Vec<crate::game_export::RobloxMaterialLibEntry> = Vec::new();
            let mut mat_keys: Vec<&String> = engine.state.materials.keys().filter(|k| !k.starts_with("__ref")).collect();
            mat_keys.sort();
            for mk in mat_keys {
                if let Some(mat) = engine.state.materials.get(mk) {
                    let mut ent = crate::game_export::RobloxMaterialLibEntry::from_material_def(mat, u_scale, 4.0);
                    ent.use_material_variant = use_variants && ent.alpha_mode != "Transparency";
                    entries.push(ent);
                }
            }
            if let Some(extra_mats) = args.get("materials").and_then(|v| v.as_array()) {
                for m in extra_mats {
                    let Some(mk) = m.get("name").or_else(|| m.get("material")).and_then(|v| v.as_str()) else { continue; };
                    entries.retain(|e| e.material_key != mk);
                    entries.push(crate::game_export::RobloxMaterialLibEntry {
                        material_key: mk.to_string(),
                        base_material: m.get("base_material").and_then(|v| v.as_str()).unwrap_or("SmoothPlastic").to_string(),
                        alpha_mode: m.get("alpha_mode").and_then(|v| v.as_str()).unwrap_or("Overlay").to_string(),
                        use_material_variant: m.get("material_variant").and_then(|v| v.as_bool()).unwrap_or(use_variants),
                        organic_pattern: m.get("organic_pattern").and_then(|v| v.as_bool()).unwrap_or(false),
                        studs_per_tile: m.get("studs_per_tile").and_then(|v| v.as_f64()).unwrap_or(4.0) as f32,
                        color_rgb: [255, 255, 255],
                        color_map: m.get("color_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        normal_map: m.get("normal_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        roughness_map: m.get("roughness_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        metalness_map: m.get("metalness_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    });
                }
            }

            let mut notes: Vec<String> = Vec::new();
            if let Some(out_luau) = out_luau_opt {
                let luau = crate::game_export::build_roblox_scene_layout_luau(engine, sname, &instances, include_terrain);
                if let Err(e) = write_file_auto(out_luau, &luau) {
                    engine.state.units = prev_units;
                    return tool_err(format!("Write error {}: {}", out_luau, e));
                }
                notes.push(format!("Luau {} ({} bytes)", out_luau, luau.len()));
            }
            if let Some(rbxmx_path) = out_rbxmx {
                let rbx_opts = crate::game_export::RobloxSceneRbxmxOptions {
                    ground_seat,
                    use_material_variant: use_variants,
                    include_scene_objects,
                    mesh_ids,
                };
                let (rbxmx, part_cnt, grp_cnt) = crate::game_export::build_roblox_scene_rbxmx(
                    engine, sname, &instances, &entries, &rbx_opts,
                );
                if let Err(e) = write_file_auto(rbxmx_path, &rbxmx) {
                    engine.state.units = prev_units;
                    return tool_err(format!("Write error {}: {}", rbxmx_path, e));
                }
                notes.push(format!(
                    "RBXMX {} ({} MeshParts, {} groups, ground_seat={}, {} bytes — import in 1 call via polaris_import_rbxmx)",
                    rbxmx_path, part_cnt, grp_cnt, ground_seat, rbxmx.len()
                ));
            }
            if emit_mat_lib && !entries.is_empty() && out_luau_opt.is_some() {
                let base_ref = out_luau_opt.or(out_rbxmx).unwrap_or("roblox_scene_layout.luau");
                let lib_path = args.get("out_material_library").and_then(|v| v.as_str()).map(|s| s.to_string())
                    .or_else(|| polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/MaterialLibrary.luau").to_string_lossy().to_string()))
                    .unwrap_or_else(|| {
                        std::path::Path::new(base_ref)
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .unwrap_or_else(|| std::path::Path::new("."))
                            .join("MaterialLibrary.luau")
                            .to_string_lossy()
                            .to_string()
                    });
                let lib_luau = crate::game_export::build_roblox_material_library_luau(&entries, polaris_root.is_some());
                if write_file_auto(&lib_path, &lib_luau).is_ok() {
                    notes.push(format!("MaterialLibrary {} ({} unique materials)", lib_path, entries.len()));
                }
            }
            let used_units = engine.state.units.clone();
            engine.state.units = prev_units;
            tool_ok(format!(
                "Exported Roblox Scene '{}' (units='{}', terrain={}) -> {}",
                sname, used_units, include_terrain, notes.join(" + ")
            ))
        }
        "pbr_from_albedo" => {
            let albedo_path = match args.get("albedo_path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'albedo_path'".into()),
            };
            let out_prefix = match args.get("out_prefix").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'out_prefix'".into()),
            };
            let stylized = args.get("stylized").and_then(|v| v.as_bool()).unwrap_or(false);
            let default_bump = if stylized { 0.35 } else { 0.75 };
            let default_rmin = if stylized { 0.74 } else { 0.25 };
            let default_rmax = if stylized { 0.92 } else { 0.88 };
            let default_delight = if stylized { 0.62 } else { 0.55 };
            let default_micro = if stylized { 0.32 } else { 1.0 };

            let bump = args
                .get("normal_strength")
                .or_else(|| args.get("bump"))
                .and_then(|v| v.as_f64())
                .unwrap_or(default_bump) as f32;
            let range_arr = args.get("roughness_range").and_then(|v| v.as_array());
            let rmin = range_arr
                .and_then(|a| a.first())
                .and_then(|x| x.as_f64())
                .or_else(|| args.get("rough_min").and_then(|v| v.as_f64()))
                .unwrap_or(default_rmin) as f32;
            let rmax = range_arr
                .and_then(|a| a.get(1))
                .and_then(|x| x.as_f64())
                .or_else(|| args.get("rough_max").and_then(|v| v.as_f64()))
                .unwrap_or(default_rmax) as f32;
            let delight = args.get("delight").and_then(|v| v.as_f64()).unwrap_or(default_delight) as f32;
            let seamless = args.get("seamless").and_then(|v| v.as_bool()).unwrap_or(false);
            let base_metallic = args.get("base_metallic").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let micro_contrast = args
                .get("micro_contrast")
                .and_then(|v| v.as_f64())
                .unwrap_or(default_micro) as f32;
            let bake_ao = args.get("bake_mesh_ao").and_then(|v| v.as_bool()).unwrap_or(false);
            let mesh_opt = if bake_ao {
                engine.state.objects.iter().find(|o| o.visible).map(|o| engine.get_object_mesh(o))
            } else { None };
            let opts = PbrFromAlbedoOptions {
                bump,
                rough_min: rmin,
                rough_max: rmax,
                delight,
                seamless,
                base_metallic,
                stylized,
                micro_contrast,
            };
            match generate_pbr_from_albedo_ex(albedo_path, out_prefix, &opts, mesh_opt.as_deref()) {
                Ok(v) => tool_ok(serde_json::to_string(&v).unwrap_or_default()),
                Err(e) => tool_err(e),
            }
        }
        "studio_share" => {
            let Some(addr) = live_addr else {
                return tool_ok("Studio not running live (cannot push media to UI panel).".into());
            };
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let message = args.get("message").and_then(|v| v.as_str()).unwrap_or("Revisa esta vista previa");
            if let Some(p) = args.get("path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                match fs::read(p) {
                    Ok(bytes) => {
                        let fname = std::path::Path::new(p).file_name().and_then(|x| x.to_str()).unwrap_or("preview.png");
                        let mime = if fname.to_ascii_lowercase().ends_with(".gif") { "image/gif" } else { "image/png" };
                        let ep = format!(
                            "/api/ai/media?title={}&message={}&filename={}&mime={}",
                            url_encode(if title.is_empty() { fname } else { title }),
                            url_encode(message),
                            url_encode(fname),
                            url_encode(mime)
                        );
                        match http_call(addr, "POST", &ep, mime, Some(&bytes)) {
                            Ok(b) => tool_ok(format!("Shared with human in Studio: {}", String::from_utf8_lossy(&b))),
                            Err(e) => tool_err(format!("studio_share failed: {}", e)),
                        }
                    }
                    Err(e) => tool_err(format!("Cannot read '{}': {}", p, e)),
                }
            } else {
                let capture = args.get("capture").and_then(|v| v.as_str()).unwrap_or("png");
                let body = json!({ "title": title, "message": message, "capture": capture }).to_string();
                match http_call(addr, "POST", "/api/ai/media", "application/json", Some(body.as_bytes())) {
                    Ok(b) => tool_ok(format!("Captured & shared in Studio: {}", String::from_utf8_lossy(&b))),
                    Err(e) => tool_err(format!("studio_share capture failed: {}", e)),
                }
            }
        }
        #[cfg(feature = "web-ui")]
        "studio_feedback" => {
            let Some(addr) = live_addr else {
                return tool_ok("Studio not running live (headless MCP mode).".into());
            };
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("read");
            match action {
                "resolve" => {
                    let nid = args.get("note_id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let body = json!({ "id": nid, "action": "resolve" }).to_string();
                    match http_call(addr, "POST", "/api/workspace/note/update", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => tool_err(format!("resolve failed: {}", e)),
                    }
                }
                "create_project" => {
                    let proj = args.get("project").and_then(|v| v.as_str()).unwrap_or("proyecto");
                    let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("all");
                    let desc = args.get("description").and_then(|v| v.as_str()).unwrap_or("");
                    let body = json!({ "name": proj, "kind": kind, "description": desc, "save_current": false }).to_string();
                    match http_call(addr, "POST", "/api/projects/create", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => tool_err(format!("create_project failed: {}", e)),
                    }
                }
                "select_project" => {
                    let proj = args.get("project").and_then(|v| v.as_str());
                    let body = json!({ "project": proj }).to_string();
                    match http_call(addr, "POST", "/api/workspace/select", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => tool_err(format!("select_project failed: {}", e)),
                    }
                }
                _ => match http_call(addr, "GET", "/api/ai/feedback", "text/plain", None) {
                    Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                    Err(e) => tool_err(format!("feedback error: {}", e)),
                },
            }
        }
        "prep_vfx" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() { return tool_err("prep_vfx requires 'path'".into()); }
            let opts = crate::vfx::PrepVfxOptions {
                path: path.to_string(),
                out_path: args.get("out_path").and_then(|v| v.as_str()).map(|s| s.to_string()),
                grid: args.get("grid").and_then(|v| v.as_str()).unwrap_or("1x1").to_string(),
                mode: args.get("mode").and_then(|v| v.as_str()).unwrap_or("luma_alpha").to_string(),
                feather: args.get("feather").and_then(|v| v.as_u64()).unwrap_or(2) as u32,
                upload: args.get("upload").and_then(|v| v.as_bool()).unwrap_or(false),
                name: args.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()),
                polaris_root: args.get("polaris_root").and_then(|v| v.as_str()).map(|s| s.to_string()),
                out_assets: args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()),
                api_key: args.get("api_key").and_then(|v| v.as_str()).map(|s| s.to_string()),
                env_path: args.get("env_path").and_then(|v| v.as_str()).map(|s| s.to_string()),
                creator_id: args.get("creator_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                is_group: args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false),
            };
            match crate::vfx::run_prep_vfx(&opts) {
                Ok(v) => tool_ok(serde_json::to_string(&v).unwrap_or_default()),
                Err(e) => tool_err(e),
            }
        }
        _ => tool_err(format!("Unknown tool '{}'", name)),
    }
}

/// Universal zero-script 1:1 MeshForge -> Roblox Studio UI Importer (`roblox_ui_import`).
/// Supports single-view UIs and multi-view bundles (`views` / `ui_bundle` / `modals`),
/// auto-audits, stages content-hashed PNG shapes/icons/rings + `.rbxmx` + `manifest.rbxmx`
/// into Roblox Studio's `content/meshforge_import/`, and optionally installs the zero-HTTP Studio auto-importer plugin.
fn handle_roblox_ui_import(args: &Value) -> Value {
    let mut manual_assets: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Some(obj) = args.get("assets").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                let norm = if s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() {
                    format!("rbxassetid://{}", s)
                } else {
                    s.to_string()
                };
                manual_assets.insert(k.clone(), norm);
            }
        }
    }
    let raw_mode = args.get("mode").or_else(|| args.get("layout_mode")).and_then(|v| v.as_str()).map(|s| s.to_string());
    let target_name = args
        .get("shared_gui")
        .or_else(|| args.get("target_gui"))
        .or_else(|| args.get("name"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let export_opts = RobloxUiExportOptions {
        layout_mode: raw_mode.clone(),
        patch_target: target_name.clone(),
        shared_gui: target_name.clone(),
        embed_animator: args.get("embed_animator").and_then(|v| v.as_bool()).unwrap_or(true),
        initial_visible: match args.get("start_hidden").and_then(|v| v.as_bool()) {
            Some(true) => Some(false),
            Some(false) => Some(true),
            None => args.get("visible").and_then(|v| v.as_bool()),
        },
        fullscreen_modal: args.get("fullscreen_modal").and_then(|v| v.as_bool()).unwrap_or(false),
        canvas_scale: args.get("canvas_scale").and_then(|v| v.as_f64()).map(|f| f as f32),
        rasterize_shapes: true,
        ..Default::default()
    };
    let do_autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
    let safe_area = args.get("safe_area").and_then(|v| v.as_str()).unwrap_or("");
    let strict_audit = args.get("strict_audit").and_then(|v| v.as_bool()).unwrap_or(false);
    let upload = args.get("upload_assets").and_then(|v| v.as_bool()).unwrap_or(false);
    let install_plugin = args.get("install_plugin").and_then(|v| v.as_bool()).unwrap_or(false);
    let studio_content_dir = args.get("studio_content_dir").and_then(|v| v.as_str());
    let preview_out = args.get("preview_out").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
    let out_rbxmx = args.get("out_rbxmx").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());

    let plugin_installed = if install_plugin {
        match crate::ui_maker::install_roblox_studio_plugin() {
            Ok(p) => Some(p.to_string_lossy().to_string()),
            Err(e) => return tool_err(format!("Studio plugin install failed: {}", e)),
        }
    } else {
        None
    };

    let bundle_arr = args
        .get("views")
        .or_else(|| args.get("ui_bundle"))
        .or_else(|| args.get("modals"))
        .and_then(|v| v.as_array());

    if let Some(items) = bundle_arr {
        let mut views: Vec<crate::ui_maker::UiBundleView> = Vec::new();
        let has_primary = args.get("dsl").is_some()
            || args.get("dsl_path").is_some()
            || args.get("file").is_some()
            || args.get("template").is_some()
            || args.get("spec_json").is_some();
        if has_primary {
            let mut p_spec = match crate::mcp_ui::resolve_ui_spec(args, "roblox_store") {
                Ok(s) => s,
                Err(e) => return tool_err(e),
            };
            if do_autofix {
                let _ = crate::ui_maker::autofix_ui_spec(&mut p_spec, safe_area);
            }
            if let Some(prev) = preview_out {
                let png = crate::ui_maker::render_ui_grid_png(&p_spec);
                let _ = write_file_auto(prev, png);
            }
            let p_mode = raw_mode.as_deref().unwrap_or(&p_spec.layout_mode).to_lowercase();
            let p_is_modal = p_mode == "modal" || p_mode == "modal_centered" || p_mode == "window";
            let p_vis = export_opts.initial_visible.unwrap_or(!p_is_modal);
            let p_name = if !p_spec.title.trim().is_empty() { p_spec.title.clone() } else { "HUD".to_string() };
            views.push(crate::ui_maker::UiBundleView { name: p_name, spec: p_spec, is_modal: p_is_modal, initial_visible: p_vis });
        }
        for (vi, item) in items.iter().enumerate() {
            let mut v_spec = match crate::mcp_ui::resolve_ui_spec(item, "roblox_store") {
                Ok(s) => s,
                Err(e) => return tool_err(format!("View[{}] error: {}", vi, e)),
            };
            if do_autofix {
                let _ = crate::ui_maker::autofix_ui_spec(&mut v_spec, safe_area);
            }
            if vi == 0 && !has_primary {
                if let Some(prev) = preview_out {
                    let png = crate::ui_maker::render_ui_grid_png(&v_spec);
                    let _ = write_file_auto(prev, png);
                }
            }
            let v_name = item
                .get("name")
                .or_else(|| item.get("target_gui"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| if !v_spec.title.is_empty() { v_spec.title.clone() } else { format!("View_{}", vi + 1) });
            let vm = item
                .get("mode")
                .or_else(|| item.get("layout_mode"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_else(|| if !v_spec.layout_mode.is_empty() { v_spec.layout_mode.to_lowercase() } else if vi == 0 && !has_primary { "hud".into() } else { "modal".into() });
            let is_modal = !matches!(vm.as_str(), "hud" | "hud_fullscreen" | "fullscreen" | "dock");
            let vis = match item.get("start_hidden").and_then(|v| v.as_bool()) {
                Some(sh) => !sh,
                None => item.get("visible").and_then(|v| v.as_bool()).unwrap_or(!is_modal && vm != "dock"),
            };
            if upload {
                let cfg = match load_cloud_cfg(args) { Ok(c) => c, Err(e) => return tool_err(e) };
                if let Err(e) = crate::ui_maker::upload_spec_assets_to_cloud(&v_spec, &cfg, &export_opts, &mut manual_assets) {
                    return tool_err(format!("Open Cloud upload failed for '{}': {}", v_name, e));
                }
            }
            views.push(crate::ui_maker::UiBundleView { name: v_name, spec: v_spec, is_modal, initial_visible: vis });
        }
        let mut view_audits = Vec::new();
        for bv in &views {
            let mut aj = crate::ui_maker::audit_ui_spec(&bv.spec);
            if !safe_area.is_empty() {
                let si = crate::ui_maker::audit_ui_safe_areas(&bv.spec, safe_area);
                if !si.is_empty() {
                    aj["safe_area_issues"] = json!(si);
                    aj["ok"] = json!(false);
                }
            }
            if strict_audit && !aj["ok"].as_bool().unwrap_or(false) {
                return tool_err(format!("Strict audit failed for view '{}': {}", bv.name, aj));
            }
            view_audits.push(json!({ "view": bv.name, "ok": aj["ok"], "issue_count": aj["issue_count"] }));
        }
        let shared_name = target_name.unwrap_or_else(|| {
            views.first().map(|v| v.name.clone()).unwrap_or_else(|| "MeshForgeUI".into())
        });
        let rep = match crate::ui_maker::stage_bundle_ui_for_studio(&shared_name, &views, &manual_assets, &export_opts, studio_content_dir) {
            Ok(r) => r,
            Err(e) => return tool_err(format!("Studio bundle import failed: {}", e)),
        };
        if let Some(cp) = out_rbxmx {
            if let Ok(raw) = fs::read(&rep.rbxmx_path) {
                let _ = write_file_auto(cp, raw);
            }
        }
        let vnames: Vec<&str> = views.iter().map(|v| v.name.as_str()).collect();
        return tool_ok(serde_json::to_string(&json!({
            "ok": true,
            "mode": "bundle",
            "shared_gui": shared_name,
            "views": vnames,
            "audits": view_audits,
            "preview_out": preview_out,
            "plugin_installed": plugin_installed,
            "studio_stage": rep,
        })).unwrap_or_default());
    }

    let mut spec = match crate::mcp_ui::resolve_ui_spec(args, "roblox_store") {
        Ok(s) => s,
        Err(e) => return tool_err(e),
    };
    if let Some(ref nm) = target_name {
        spec.title = nm.clone();
    }
    if do_autofix {
        let _ = crate::ui_maker::autofix_ui_spec(&mut spec, safe_area);
    }
    let mut audit_json = crate::ui_maker::audit_ui_spec(&spec);
    if !safe_area.is_empty() {
        let si = crate::ui_maker::audit_ui_safe_areas(&spec, safe_area);
        if !si.is_empty() {
            audit_json["safe_area_issues"] = json!(si);
            audit_json["ok"] = json!(false);
        }
    }
    if strict_audit && !audit_json["ok"].as_bool().unwrap_or(false) {
        return tool_err(format!("Strict UI audit failed: {}", audit_json));
    }
    if let Some(prev) = preview_out {
        let png = crate::ui_maker::render_ui_grid_png(&spec);
        if let Err(e) = write_file_auto(prev, png) {
            return tool_err(format!("Failed writing preview {}: {}", prev, e));
        }
    }
    if upload {
        let cfg = match load_cloud_cfg(args) { Ok(c) => c, Err(e) => return tool_err(e) };
        if let Err(e) = crate::ui_maker::upload_spec_assets_to_cloud(&spec, &cfg, &export_opts, &mut manual_assets) {
            return tool_err(format!("Open Cloud upload failed: {}", e));
        }
    }
    let rep = match crate::ui_maker::stage_single_ui_for_studio(&spec, &manual_assets, &export_opts, studio_content_dir) {
        Ok(r) => r,
        Err(e) => return tool_err(format!("Studio UI import failed: {}", e)),
    };
    if let Some(cp) = out_rbxmx {
        if let Ok(raw) = fs::read(&rep.rbxmx_path) {
            let _ = write_file_auto(cp, raw);
        }
    }
    tool_ok(serde_json::to_string(&json!({
        "ok": true,
        "mode": "single",
        "title": spec.title,
        "audit": audit_json,
        "preview_out": preview_out,
        "plugin_installed": plugin_installed,
        "studio_stage": rep,
    })).unwrap_or_default())
}
