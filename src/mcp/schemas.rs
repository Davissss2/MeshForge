use serde_json::{json, Value};
use std::sync::OnceLock;

pub(super) fn tool_in_profile(name: &str, profile: &str) -> bool {
    match profile.to_ascii_lowercase().as_str() {
        "core" => !name.starts_with("roblox_")
            && !name.starts_with("ui_")
            && !matches!(
                name,
                "scene_ui_grid"
                    | "prep_icons"
                    | "scene_vfx_sheet"
                    | "scene_rig_info"
                    | "scene_anchors"
                    | "scene_audit"
                    | "scene_vfx_audit"
                    | "scene_anim_audit"
            ),
        "roblox" => name.starts_with("roblox_")
            || matches!(
                name,
                "scene_spec" | "scene_exec" | "scene_lint" | "scene_check" | "scene_state" | "scene_render" | "scene_filmstrip"
                    | "scene_audit" | "scene_vfx_audit" | "scene_anim_audit" | "spatial_query" | "scene_save"
                    | "scene_load" | "scene_export" | "scene_export_game" | "prep_vfx"
                    | "prep_icons" | "pbr_from_albedo"
            ),
        "ui" => name.starts_with("ui_")
            || matches!(name, "scene_ui_grid" | "prep_icons" | "roblox_ui_export" | "roblox_upload_asset"),
        "sfx" => name.starts_with("sfx_"),
        _ => true,
    }
}

pub(super) fn tools_list_for_profile(profile: &str) -> Value {
    if profile.is_empty() || profile.eq_ignore_ascii_case("all") {
        return tools_list().clone();
    }
    let all = tools_list();
    let filtered: Vec<Value> = all["tools"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|t| t.get("name").and_then(|v| v.as_str()).map(|n| tool_in_profile(n, profile)).unwrap_or(false))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    json!({ "tools": filtered })
}

pub(super) fn tools_list() -> &'static Value {
    static TOOLS: OnceLock<Value> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let mut tools = vec![
            json!({
                "name": "scene_exec",
                "description": "Run Micro-DSL (3D, CSG, SDF, rigs, anims, VFX). Call scene_spec if unsure.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "file": { "type": "string", "description": "Optional .mforge file path (resolves recursive include directives)" },
                        "vars": { "type": "object", "description": "Optional param/let overrides (same as CLI --var k=v)" },
                        "atomic": { "type": "boolean" },
                        "dry_run": { "type": "boolean" },
                        "summary": { "type": "string", "description": "compact|delta|full|none" },
                        "critique": { "type": "boolean" },
                        "out": { "type": "array", "items": { "type": "string" }, "description": "Fused 1-turn export/render paths (.png/.glb/.obj/.stl)" }
                    }
                }
            }),
            json!({
                "name": "scene_lint",
                "description": "Dry-run DSL validator returning JSON errors, warnings & tri counts.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "file": { "type": "string" },
                        "vars": { "type": "object" }
                    }
                }
            }),
            json!({
                "name": "scene_check",
                "description": "1-call <5ms preflight JSON: lint+craft+contacts+invariants+framing+rig+vfx.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "file": { "type": "string" },
                        "vars": { "type": "object" },
                        "time": { "type": "number" },
                        "aspect": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_state",
                "description": "Scene summary + opt full DSL.",
                "inputSchema": { "type": "object", "properties": { "include_dsl": { "type": "boolean" } } }
            }),
            json!({
                "name": "scene_texture",
                "description": "Procedural PBR maps -> assign mat or save PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "material": { "type": "string" },
                        "recipe": { "type": "string" },
                        "res": { "type": "integer" },
                        "save_prefix": { "type": "string" }
                    },
                    "required": ["recipe"]
                }
            }),
            json!({
                "name": "scene_preset",
                "description": "Load 3D preset or 'list' (opt weapon=katana|greatsword|spear for R6).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "weapon": { "type": "string" }
                    },
                    "required": ["name"]
                }
            }),
            json!({
                "name": "scene_export",
                "description": "Export .glb/.fbx/.obj/.stl/.vox/.mforge + opt Blender bridge.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "out_blender_py": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "spatial_query",
                "description": "JSON query: ray|clearance|contacts|bones|rig_audit|anim_audit|vfx|obj|stats|invariants|section|craft|framing|audit|lint.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string" },
                        "args": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["kind"]
                }
            }),
            json!({
                "name": "scene_render",
                "description": "Headless PBR PNG (opt shots/sheet/qa_sheet/aov/qa_json/pathtrace/alpha/motion_blur).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "shots": { "type": "string", "description": "all or comma-sep cam_def/virtual shots" },
                        "sheet": { "type": "boolean" },
                        "qa_sheet": { "type": "boolean" },
                        "aov": { "type": "string" },
                        "qa_json": { "type": "boolean" },
                        "pathtrace": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "alpha": { "type": "boolean" },
                        "inline_image": { "type": "boolean" },
                        "motion_blur": { "type": "boolean" },
                        "show_r6_ref": { "type": "boolean" },
                        "scale_ref": { "type": "string" },
                        "quality": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_flipbook",
                "description": "Export VFX stack/template or 2D fluid (fire|smoke|explosion|plasma) NxN flipbook PNG (+ opt maps).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "mode": { "type": "string" },
                        "style": { "type": "string" },
                        "ink_outline": { "type": "boolean" },
                        "maps": { "type": "boolean" },
                        "fluid": { "type": "boolean", "description": "2D Stable Fluids sim (name=fire|smoke|explosion|plasma)" },
                        "grid_res": { "type": "integer", "description": "Fluid grid 32..96 (default 64)" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_sheet",
                "description": "Render cols x rows VFX timeline sheet.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "inline_image": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_export_game",
                "description": "Export game pack (.zip/dir) for godot|unreal|unity|roblox.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "engine": { "type": "string", "description": "godot|unreal|unity|roblox" },
                        "path": { "type": "string" },
                        "name": { "type": "string" },
                        "pbr_res": { "type": "integer" },
                        "bake_ao": { "type": "boolean" }
                    },
                    "required": ["engine", "path"]
                }
            }),
            json!({
                "name": "scene_ui_grid",
                "description": "Render Game UI (.png/.svg/.html/.gif/.zip).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "dsl": { "type": "string" },
                        "theme": { "type": "string" },
                        "format": { "type": "string" },
                        "spec_json": { "type": "string" },
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "inline_image": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "roblox_ui_export",
                "description": "Export Roblox ScreenGui (.luau/.rbxmx/Polaris) + opt upload.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "dsl": { "type": "string" },
                        "spec_json": { "type": "string" },
                        "layout_mode": { "type": "string" },
                        "mode": { "type": "string" },
                        "face": { "type": "string" },
                        "compact": { "type": "boolean" },
                        "theme": { "type": "string" },
                        "patch_mode": { "type": "boolean" },
                        "patch_target": { "type": "string" },
                        "embed_animator": { "type": "boolean" },
                        "visible": { "type": "boolean" },
                        "modals": { "type": "array" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_luau": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "out_rbxmx": { "type": "string" },
                        "out_plugin": { "type": "string" },
                        "upload_assets": { "type": "boolean" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_upload_asset",
                "description": "Upload .png/.jpg/.glb/.fbx to Roblox Open Cloud + opt AssetIds.luau.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "display_name": { "type": "string" },
                        "asset_key": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "polaris_root": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_spritesheet",
                "description": "Animated spritesheet or 360 turntable PNG.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "alpha": { "type": "boolean" },
                        "turntable": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_video",
                "description": "Export cinematic video (.mp4/.webm/.mov via ffmpeg pipe, or zero-dep MJPEG+PCM .avi / adaptive .gif) or multi-scene storyboard with audio & motion blur.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output .mp4|.webm|.mov|.avi|.gif path" },
                        "file": { "type": "string", "description": "Optional .mforge file path (otherwise renders current scene)" },
                        "storyboard": { "description": "Optional storyboard JSON path or inline {clips:[...]} object" },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "fps": { "type": "integer" },
                        "quality": { "type": "string", "description": "draft|high|ultra" },
                        "pathtrace": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "motion_blur": { "type": "integer", "description": "Sub-frame shutter samples (0=off, 2..8)" },
                        "shutter": { "type": "number" },
                        "audio": { "type": "string", "description": "auto|none|<track.wav>" },
                        "crf": { "type": "integer" },
                        "keep_frames": { "type": "string" },
                        "clip": { "type": "string" },
                        "duration": { "type": "number" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_gif",
                "description": "Export animated GIF89a loop or turntable.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "frames": { "type": "integer" },
                        "fps": { "type": "integer" },
                        "turntable": { "type": "boolean" },
                        "motion_blur": { "type": "boolean" },
                        "camera": { "type": "string" },
                        "bg": { "type": "string" },
                        "grid": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "roblox_anim_export",
                "description": "Export R6/R15/Skinned anim(s) or poses_json -> .luau/.rbxmx/Polaris.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "clip": { "type": "string" },
                        "target": { "type": "string" },
                        "dest": { "type": "string" },
                        "dest_folder": { "type": "string" },
                        "rig_type": { "type": "string" },
                        "ease": { "type": "string" },
                        "poses_json": { "type": "string" },
                        "clips_batch": { "type": "array" },
                        "out_bundle_luau": { "type": "string" },
                        "mirror_server_storage": { "type": "boolean" },
                        "mirror_folder": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "fps": { "type": "number" },
                        "looping": { "type": "boolean" },
                        "auto_play": { "type": "boolean" },
                        "out_luau": { "type": "string" },
                        "out_rbxmx": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "roblox_vfx_export",
                "description": "Export Roblox VFX (.luau/VfxPack/flipbooks). from_timeline=true -> Skill.Play.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "templates": { "type": "array", "items": { "type": "string" } },
                        "out_dir": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "target": { "type": "string" },
                        "texture": { "type": "string" },
                        "textures": { "type": "object" },
                        "accent_meshes": { "type": "object" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "upload_assets": { "type": "boolean" },
                        "from_timeline": { "type": "boolean" },
                        "name": { "type": "string" },
                        "style": { "type": "string" },
                        "flipbook_mode": { "type": "string" },
                        "out_flipbook": { "type": "string" },
                        "scale": { "type": "number" },
                        "out_luau": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_skill_export",
                "description": "1:1 Timeline -> Polaris --!strict Skill.Play (anim+VFX+events).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_luau": { "type": "string" },
                        "fps": { "type": "number" },
                        "split_data": { "type": "boolean" },
                        "origin_mode": { "type": "string" },
                        "textures": { "type": "object" },
                        "meshes": { "type": "object" },
                        "export_vfx_meshes": { "type": "boolean" },
                        "upload_meshes": { "type": "boolean" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_model_export",
                "description": "Export Roblox 3D model (FBX/GLB + SurfaceAppearance PBR + Luau/Polaris).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "target": { "type": "string" },
                        "attach": { "type": "string" },
                        "scale": { "type": "number" },
                        "target_height_studs": { "type": "number" },
                        "mesh_id": { "type": "string" },
                        "color_map": { "type": "string" },
                        "normal_map": { "type": "string" },
                        "roughness_map": { "type": "string" },
                        "metalness_map": { "type": "string" },
                        "emissive_mask": { "type": "string" },
                        "emissive_strength": { "type": "number" },
                        "emissive_mode": { "type": "string" },
                        "export_colliders": { "type": "boolean" },
                        "collision_fidelity": { "type": "string" },
                        "lods": { "type": "integer" },
                        "out_uv_guide": { "type": "string" },
                        "alpha_mode": { "type": "string" },
                        "pbr_prefix": { "type": "string" },
                        "upload_mesh": { "type": "boolean" },
                        "merge_meshes": { "type": "boolean" },
                        "merge_by_material": { "type": "boolean" },
                        "bake_atlas": { "type": "boolean" },
                        "atlas_res": { "type": "integer" },
                        "ground_seat": { "type": "boolean" },
                        "roblox_axes": { "type": "boolean" },
                        "models_batch": { "type": "array" },
                        "out_dir": { "type": "string" },
                        "upload_textures": { "type": "boolean" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "legacy_editable_mesh": { "type": "boolean" },
                        "out_luau": { "type": "string" },
                        "out_glb": { "type": "string" },
                        "out_fbx": { "type": "string" },
                        "out_blender_py": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_scene_export",
                "description": "Export deduplicated Roblox map layout (.luau) + lights, prompts & Terrain.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "out_luau": { "type": "string" },
                        "include_terrain": { "type": "boolean" },
                        "instances": { "type": "array" }
                    }
                }
            }),
            json!({
                "name": "pbr_from_albedo",
                "description": "Derive Normal/Roughness/AO PNGs from albedo PNG.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "albedo_path": { "type": "string" },
                        "out_prefix": { "type": "string" },
                        "bump": { "type": "number" },
                        "rough_min": { "type": "number" },
                        "rough_max": { "type": "number" },
                        "bake_mesh_ao": { "type": "boolean" }
                    },
                    "required": ["albedo_path", "out_prefix"]
                }
            }),
            json!({
                "name": "scene_filmstrip",
                "description": "Timestamped anim/VFX filmstrip PNG (opt dual_view/ref_image).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "motion_blur": { "type": "boolean" },
                        "include_markers": { "type": "boolean" },
                        "include_phases": { "type": "boolean" },
                        "camera": { "type": "string" },
                        "dual_view": { "type": "boolean" },
                        "bg": { "type": "string" },
                        "grid": { "type": "boolean" },
                        "ref_image": { "type": "string" },
                        "inline_image": { "type": "boolean" },
                        "poses_json": { "type": "string" },
                        "clip": { "type": "string" },
                        "rig_type": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_audit",
                "description": "Audit VFX timeline/flipbooks (opt auto_fix).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer" },
                        "auto_fix": { "type": "boolean" },
                        "flipbook_paths": { "type": "array", "items": { "type": "string" } },
                        "workspace_root": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_save",
                "description": "Save scene to .mf JSON project.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "path": { "type": "string" }, "project": { "type": "string" } },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_load",
                "description": "Load .mf project file.",
                "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] }
            }),
            json!({
                "name": "prep_vfx",
                "description": "Clean VFX sprite alpha + opt Roblox upload.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "out_path": { "type": "string" },
                        "grid": { "type": "string" },
                        "mode": { "type": "string" },
                        "feather": { "type": "integer" },
                        "upload": { "type": "boolean" },
                        "name": { "type": "string" },
                        "polaris_root": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_anim_audit",
                "description": "Audit clip/poses_json (foot-slide/ground/spikes/loops, opt fix).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer" },
                        "fix": { "type": "boolean" },
                        "poses_json": { "type": "string" },
                        "clip": { "type": "string" },
                        "rig_type": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_rig_info",
                "description": "Rig bones, world pos, IK, springs & bindings.",
                "inputSchema": { "type": "object", "properties": { "rig": { "type": "string" } } }
            }),
            json!({
                "name": "scene_bake_maps",
                "description": "Bake BVH AO, Curvature, Thickness & High->Low Normal PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "object": { "type": "string" },
                        "high_object": { "type": "string" },
                        "out_prefix": { "type": "string" },
                        "maps": { "type": "string" },
                        "thickness": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "res": { "type": "integer" },
                        "cage": { "type": "number" }
                    },
                    "required": ["object", "out_prefix"]
                }
            }),
            json!({
                "name": "scene_audit",
                "description": "Spatial 3D audit + opt engine budget check (roblox|mobile|unity|ue5).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "autofix": { "type": "boolean" },
                        "summary": { "type": "boolean" },
                        "verbose": { "type": "boolean" },
                        "budget": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_anchors",
                "description": "World AABB anchors for objects.",
                "inputSchema": { "type": "object", "properties": { "object": { "type": "string" } } }
            }),
            json!({
                "name": "scene_qa_pack",
                "description": "Fused 1-turn numeric (craft/contacts/invariants/rig/anim/vfx) + render framing QA JSON + opt hero/sheet/skeleton PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "out_dir": { "type": "string" },
                        "res": { "type": "integer" },
                        "sheet": { "type": "boolean" },
                        "skeleton": { "type": "boolean" },
                        "time": { "type": "number" }
                    }
                }
            }),
            json!({
                "name": "scene_diff",
                "description": "Perceptual QA diff vs ref PNG (SSIM, Delta-E, IoU, hints).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "ref_path": { "type": "string" },
                        "render_path": { "type": "string" },
                        "heatmap_path": { "type": "string" }
                    },
                    "required": ["ref_path"]
                }
            }),
            json!({
                "name": "scene_spec",
                "description": "Tiered Micro-DSL spec (core|geo|vfx|anim|ui|export|all).",
                "inputSchema": { "type": "object", "properties": { "topic": { "type": "string" } } }
            }),
        ];
        #[cfg(feature = "web-ui")]
        {
            tools.push(json!({
                "name": "studio_share",
                "description": "Push PNG/GIF or live capture to Studio AI panel.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "capture": { "type": "string" },
                        "title": { "type": "string" },
                        "message": { "type": "string" }
                    }
                }
            }));
            tools.push(json!({
                "name": "studio_feedback",
                "description": "Read/resolve Studio notes or switch/create project.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "action": { "type": "string" },
                        "note_id": { "type": "integer" },
                        "project": { "type": "string" },
                        "description": { "type": "string" }
                    }
                }
            }));
        }
        tools.extend(crate::mcp_ui::ui_tool_schemas());
        tools.extend(crate::mcp_sfx::sfx_tool_schemas());
        // Inject optional scene_id / ui_id isolation parameter across all stateful tools for parallel /swarm workflows
        for tool in &mut tools {
            let tname = tool.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(props) = tool.pointer_mut("/inputSchema/properties").and_then(|v| v.as_object_mut()) {
                if tname.starts_with("scene_") || tname.starts_with("roblox_") || tname == "spatial_query" || tname == "sfx_sync" {
                    props.entry("scene_id".to_string()).or_insert_with(|| json!({ "type": "string" }));
                }
                if tname.starts_with("ui_") || tname == "roblox_ui_export" || tname == "scene_ui_grid" {
                    props.entry("ui_id".to_string()).or_insert_with(|| json!({ "type": "string" }));
                }
            }
        }
        json!({ "tools": tools })
    })
}
