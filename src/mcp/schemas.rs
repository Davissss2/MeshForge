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
                "meshforge_studio" | "meshforge_preview" | "meshforge_studio_action"
                    | "scene_spec" | "scene_exec" | "scene_lint" | "scene_check" | "scene_state" | "scene_render" | "scene_filmstrip"
                    | "scene_audit" | "scene_vfx_audit" | "scene_anim_audit" | "spatial_query" | "scene_save"
                    | "scene_load" | "scene_export" | "scene_export_game" | "prep_vfx"
                    | "prep_icons" | "pbr_from_albedo" | "ui_import" | "ui_import_tree"
            ),
        "ui" => name.starts_with("ui_")
            || matches!(name, "meshforge_preview" | "meshforge_studio_action" | "scene_ui_grid" | "prep_icons" | "roblox_ui_export" | "roblox_ui_import" | "roblox_upload_asset"),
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
                "description": "Run Micro-DSL.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "file": { "type": "string" },
                        "vars": { "type": "object" },
                        "atomic": { "type": "boolean" },
                        "dry_run": { "type": "boolean" },
                        "summary": { "type": "string" },
                        "critique": { "type": "boolean" },
                        "out": { "type": "array" }
                    }
                }
            }),
            json!({
                "name": "scene_lint",
                "description": "DSL lint.",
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
                "description": "Preflight JSON.",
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
                "description": "Scene state.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "include_dsl": { "type": "boolean" },
                        "action": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_texture",
                "description": "PBR maps.",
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
                "description": "Load preset.",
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
                "description": "Export 3D.",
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
                "description": "Spatial query.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string" },
                        "args": { "type": "array" }
                    },
                    "required": ["kind"]
                }
            }),
            json!({
                "name": "scene_render",
                "description": "Render PNG/AOV.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "shots": { "type": "string" },
                        "sheet": { "type": "boolean" },
                        "qa_sheet": { "type": "boolean" },
                        "aov": { "type": "string" },
                        "qa_json": { "type": "boolean" },
                        "pathtrace": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "alpha": { "type": "boolean" },
                        "inline_image": { "type": "boolean" },
                        "motion_blur": { "type": "boolean" },
                        "axis_gizmo": { "type": "boolean" },
                        "ref_rig": { "type": "string" },
                        "grip_attach": {},
                        "show_r6_ref": { "type": "boolean" },
                        "scale_ref": { "type": "string" },
                        "profile": { "type": "string" },
                        "quality": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_flipbook",
                "description": "VFX flipbook.",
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
                        "fluid": { "type": "boolean" },
                        "grid_res": { "type": "integer" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_sheet",
                "description": "VFX sheet.",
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
                "description": "Game pack.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "engine": { "type": "string" },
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
                "description": "Render UI.",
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
                "description": "Roblox UI.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "dsl": { "type": "string" },
                        "mode": { "type": "string" },
                        "theme": { "type": "string" },
                        "patch_mode": {},
                        "component": { "type": "string" },
                        "components": { "type": "array" },
                        "out_dir": { "type": "string" },
                        "patch_target": { "type": "string" },
                        "embed_animator": { "type": "boolean" },
                        "start_hidden": { "type": "boolean" },
                        "views": { "type": "array" },
                        "shared_gui": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "view_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_luau": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "out_rbxmx": { "type": "string" },
                        "upload_assets": { "type": "boolean" },
                        "rasterize_shapes": { "type": "boolean" },
                        "stage_studio": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_ui_import",
                "description": "Import UI.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "file": { "type": "string" },
                        "name": { "type": "string" },
                        "mode": { "type": "string" },
                        "views": { "type": "array" },
                        "vars": { "type": "object" },
                        "upload_assets": { "type": "boolean" },
                        "install_plugin": { "type": "boolean" },
                        "preview_out": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "roblox_upload_asset",
                "description": "Upload asset.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "assets": { "type": "array" },
                        "resolve_decal_id": { "type": "string" },
                        "display_name": { "type": "string" },
                        "asset_key": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "polaris_root": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "group_id": { "type": "string" },
                        "universe_id": { "type": "string" },
                        "is_group": { "type": "boolean" },
                        "concurrency": { "type": "integer" }
                    }
                }
            }),
            json!({
                "name": "scene_spritesheet",
                "description": "Spritesheet PNG.",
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
                "description": "Export video.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "file": { "type": "string" },
                        "storyboard": {},
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "fps": { "type": "integer" },
                        "quality": { "type": "string" },
                        "pathtrace": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "motion_blur": { "type": "integer" },
                        "shutter": { "type": "number" },
                        "audio": { "type": "string" },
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
                "description": "Export GIF.",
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
                "description": "Roblox anim.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "clip": { "type": "string" },
                        "target": { "type": "string" },
                        "dest": { "type": "string" },
                        "dest_folder": { "type": "string" },
                        "rig_type": { "type": "string" },
                        "bone_transform_luau": { "type": "boolean" },
                        "out_bone_luau": { "type": "string" },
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
                "description": "Roblox VFX.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "templates": { "type": "array" },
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
                        "out_luau": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "roblox_skill_export",
                "description": "Polaris skill.",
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
                        "audio": { "type": "object" },
                        "sfx_dsl": { "type": "string" },
                        "upload_audio": { "type": "boolean" },
                        "export_vfx_meshes": { "type": "boolean" },
                        "upload_meshes": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_model_export",
                "description": "Roblox model.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "target": { "type": "string" },
                        "attach": { "type": "string" },
                        "scale": { "type": "number" },
                        "units": { "type": "string" },
                        "uv_world_scale": { "type": "number" },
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
                        "split_by": { "type": "string" },
                        "split_by_material": { "type": "boolean" },
                        "emit_rig_manifest": { "type": "boolean" },
                        "shared_atlas": { "type": "boolean" },
                        "material_textures": { "type": "object" },
                        "pbr_textures_dir": { "type": "string" },
                        "concurrency": { "type": "integer" },
                        "bake_atlas": { "type": "boolean" },
                        "atlas_res": { "type": "integer" },
                        "bake_ao": { "type": "boolean" },
                        "material_variant": { "type": "boolean" },
                        "studs_per_tile": { "type": "number" },
                        "ground_seat": { "type": "boolean" },
                        "pivot_mode": { "type": "string" },
                        "roblox_axes": { "type": "boolean" },
                        "models_batch": { "type": "array" },
                        "out_dir": { "type": "string" },
                        "upload_textures": { "type": "boolean" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "out_catalog": { "type": "string" },
                        "legacy_editable_mesh": { "type": "boolean" },
                        "out_luau": { "type": "string" },
                        "out_rbxmx": { "type": "string" },
                        "out_glb": { "type": "string" },
                        "out_fbx": { "type": "string" },
                        "out_blender_py": { "type": "string" },
                        "articulated": { "type": "boolean" },
                        "emit_outline_hull": {}
                    }
                }
            }),
            json!({
                "name": "roblox_install_rig",
                "description": "RigInstaller Luau.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "manifest_path": { "type": "string" },
                        "target_parent": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_luau": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "roblox_scene_export",
                "description": "Roblox scene.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": {},
                        "out_luau": {},
                        "out_rbxmx": {},
                        "ground_seat": {},
                        "include_scene_objects": {},
                        "mesh_ids": {},
                        "materials": {},
                        "out_material_library": {},
                        "polaris_root": {},
                        "material_library": {},
                        "material_variant": {},
                        "units": {},
                        "include_terrain": {},
                        "instances": {}
                    }
                }
            }),
            json!({
                "name": "pbr_from_albedo",
                "description": "Derive PBR PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "albedo_path": {},
                        "out_prefix": {},
                        "stylized": {},
                        "normal_strength": {},
                        "bump": {},
                        "roughness_range": {},
                        "rough_min": {},
                        "rough_max": {},
                        "micro_contrast": {},
                        "delight": {},
                        "seamless": {},
                        "base_metallic": {},
                        "bake_mesh_ao": {}
                    },
                    "required": ["albedo_path", "out_prefix"]
                }
            }),
            json!({
                "name": "scene_filmstrip",
                "description": "Filmstrip PNG.",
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
                        "views": {},
                        "dual_view": { "type": "boolean" },
                        "bg": { "type": "string" },
                        "grid": { "type": "boolean" },
                        "ref_image": { "type": "string" },
                        "inline_image": { "type": "boolean" },
                        "poses_json": { "type": "string" },
                        "clip": { "type": "string" },
                        "rig_type": { "type": "string" },
                        "ref_tool": {}
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_audit",
                "description": "Audit VFX/flipbooks.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer" },
                        "auto_fix": { "type": "boolean" },
                        "flipbook_paths": { "type": "array" },
                        "workspace_root": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_save",
                "description": "Save .mf project.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "path": { "type": "string" }, "project": { "type": "string" } },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_load",
                "description": "Load .mf project.",
                "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] }
            }),
            json!({
                "name": "prep_vfx",
                "description": "Clean VFX alpha.",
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
                        "out_assets": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_anim_audit",
                "description": "Audit anim.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer" },
                        "fix": { "type": "boolean" },
                        "poses_json": { "type": "string" },
                        "clip": { "type": "string" },
                        "rig_type": { "type": "string" },
                        "ref_tool": {}
                    }
                }
            }),
            json!({
                "name": "scene_rig_info",
                "description": "Rig info.",
                "inputSchema": { "type": "object", "properties": { "rig": { "type": "string" } } }
            }),
            json!({
                "name": "scene_bake_maps",
                "description": "Bake PBR maps.",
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
                "description": "3D audit.",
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
                "description": "AABB anchors.",
                "inputSchema": { "type": "object", "properties": { "object": { "type": "string" } } }
            }),
            json!({
                "name": "scene_qa_pack",
                "description": "QA pack.",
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
                "description": "QA diff.",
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
                "description": "Micro-DSL spec.",
                "inputSchema": { "type": "object", "properties": { "topic": { "type": "string" } } }
            }),
        ];
        #[cfg(feature = "web-ui")]
        {
            tools.push(json!({
                "name": "studio_share",
                "description": "Push capture to Studio.",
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
                "description": "Studio notes/projects.",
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
        tools.extend(super::app_studio::studio_tool_schemas());
        tools.extend(crate::mcp_ui::ui_tool_schemas());
        tools.extend(crate::mcp_sfx::sfx_tool_schemas());
        // Inject compact scene_id / ui_id isolation params across stateful tools (session alias also accepted at runtime)
        for tool in &mut tools {
            let tname = tool.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(props) = tool.pointer_mut("/inputSchema/properties").and_then(|v| v.as_object_mut()) {
                let is_ui = tname.starts_with("ui_")
                    || tname == "roblox_ui_export"
                    || tname == "roblox_ui_import"
                    || tname == "scene_ui_grid";
                let is_scene = !is_ui
                    && !matches!(tname.as_str(), "scene_spec" | "roblox_upload_asset")
                    && (tname.starts_with("scene_") || tname.starts_with("roblox_") || tname == "spatial_query" || tname == "sfx_sync");
                if is_scene {
                    props.entry("scene_id".to_string()).or_insert_with(|| json!({ "type": "string" }));
                }
                if is_ui && tname != "ui_spec" {
                    props.entry("ui_id".to_string()).or_insert_with(|| json!({ "type": "string" }));
                }
            }
        }
        json!({ "tools": tools })
    })
}
