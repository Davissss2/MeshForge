mod blender_bridge;
mod godot_unreal;
mod roblox;
mod roblox_anim;
mod roblox_anim_batch;
mod roblox_anim_bone;
mod roblox_catalog;
pub mod roblox_materials;
mod roblox_model;
mod roblox_model_rbxmx;
mod roblox_plugin;
mod roblox_scene;
mod roblox_scene_rbxmx;
mod roblox_skill;
mod roblox_skill_runtime;
mod roblox_vfx;
mod roblox_vfx_pack;
mod shaders;
mod unity;

pub use blender_bridge::{
    build_blender_bridge_py, build_roblox_meshpart_luau, compute_model_footprint_attrs,
    MaterialPbrEntry, PbrAssetIds,
};

#[allow(unused_imports)]
pub use godot_unreal::{build_godot_pack, build_godot_pack_ex, build_unreal_pack, build_unreal_pack_ex};
#[allow(unused_imports)]
pub use roblox::build_roblox_pack;
#[allow(unused_imports)]
pub use roblox_anim::{
    build_keyframe_sequence_rbxmx, build_keyframe_sequence_rbxmx_ex,
    build_keyframe_sequence_rbxmx_scaled, build_roblox_anim_luau, build_roblox_anim_luau_ex,
    RobloxAnimExportOptions,
};
#[allow(unused_imports)]
pub use roblox_anim_bone::build_roblox_bone_transform_luau;
pub use roblox_anim_batch::{build_roblox_anim_bundle_luau, BatchAnimClip};
pub use roblox_catalog::{estimate_scene_height_studs, merge_and_write_model_catalog_luau, CatalogSubMat, ModelCatalogEntry};
#[allow(unused_imports)]
pub use roblox_materials::{
    build_roblox_material_library_luau, build_roblox_material_variants_luau, compute_studs_per_tile,
    infer_roblox_base_material, is_organic_material_pattern, RobloxMaterialLibEntry,
    RobloxMaterialVariantSpec,
};
pub use roblox_model::export_scene_roblox_model_luau;
pub use roblox_model_rbxmx::{build_articulated_rbxmx_from_manifest, export_scene_roblox_model_rbxmx};
#[allow(unused_imports)]
pub use roblox_scene::{build_roblox_scene_layout_luau, build_roblox_terrain_luau};
#[allow(unused_imports)]
pub use roblox_scene_rbxmx::{
    build_roblox_scene_rbxmx, classify_scene_collision, roblox_base_material_token,
    RobloxSceneRbxmxOptions,
};
pub use roblox_plugin::{
    build_unified_roblox_plugin_luau, build_unified_roblox_plugin_luau_ex, RobloxPluginOptions,
};
#[allow(unused_imports)]
pub use roblox_skill::{build_roblox_skill_luau, build_roblox_skill_luau_split, RobloxSkillExportOptions};
pub use roblox_vfx::export_scene_roblox_vfx_luau;
pub use roblox_vfx_pack::{build_roblox_vfx_pack_luau, RobloxVfxPackOptions};
pub use shaders::generate_unreal_vfx_hlsl;

/// Resolve active (or named) clip + primary rig from a SceneEngine and compile a self-contained Roblox Luau importer.
pub fn export_scene_roblox_anim_luau(
    engine: &SceneEngine,
    clip_name: Option<&str>,
    fps: f32,
    looping: bool,
    target_npc: &str,
    auto_play: bool,
) -> Result<(String, String), String> {
    export_scene_roblox_anim_luau_ex(
        engine, clip_name, fps, looping, target_npc, auto_play, &RobloxAnimExportOptions::default(),
    )
}

pub fn export_scene_roblox_anim_luau_ex(
    engine: &SceneEngine,
    clip_name: Option<&str>,
    fps: f32,
    looping: bool,
    target_npc: &str,
    auto_play: bool,
    opts: &RobloxAnimExportOptions,
) -> Result<(String, String), String> {
    let rig = engine
        .state
        .rigs
        .values()
        .next()
        .ok_or_else(|| "Scene has no rig (add e.g. `rig r r6` or `preset roblox_r6`)".to_string())?;
    let wanted = clip_name
        .filter(|s| !s.is_empty())
        .unwrap_or(&engine.state.timeline.active_clip);
    let clip = engine
        .state
        .clips
        .get(wanted)
        .or_else(|| engine.state.clips.values().next())
        .ok_or_else(|| "Scene has no animation clip (add e.g. `anim_preset r dance`)".to_string())?;
    let mut eff_opts = opts.clone();
    if eff_opts.studs_scale.is_none() {
        eff_opts.studs_scale = Some(engine.studs_scale());
    }
    let luau = build_roblox_anim_luau_ex(rig, clip, fps, looping, target_npc, auto_play, &eff_opts);
    Ok((clip.name.clone(), luau))
}

/// Resolve active (or named) clip + primary rig from a SceneEngine and compile a standalone Roblox `.rbxmx` KeyframeSequence.
pub fn export_scene_roblox_anim_rbxmx(
    engine: &SceneEngine,
    clip_name: Option<&str>,
    fps: f32,
) -> Result<(String, String), String> {
    export_scene_roblox_anim_rbxmx_ex(engine, clip_name, fps, None, engine.state.timeline.looping)
}

pub fn export_scene_roblox_anim_rbxmx_ex(
    engine: &SceneEngine,
    clip_name: Option<&str>,
    fps: f32,
    rig_type: Option<&str>,
    looping: bool,
) -> Result<(String, String), String> {
    let rig = engine
        .state
        .rigs
        .values()
        .next()
        .ok_or_else(|| "Scene has no rig".to_string())?;
    let wanted = clip_name
        .filter(|s| !s.is_empty())
        .unwrap_or(&engine.state.timeline.active_clip);
    let clip = engine
        .state
        .clips
        .get(wanted)
        .or_else(|| engine.state.clips.values().next())
        .ok_or_else(|| "Scene has no animation clip".to_string())?;
    Ok((
        clip.name.clone(),
        build_keyframe_sequence_rbxmx_ex(rig, clip, fps, engine.studs_scale(), rig_type, looping),
    ))
}

use serde_json::json;
use std::fs;
use std::path::Path;

use meshforge_engine::scene::SceneEngine;
use meshforge_engine::textures::encode_png;

// Collect repeated/scattered mesh groups for Godot MultiMeshInstance3D / Unreal HISM GPU instancing
pub fn collect_instanced_groups(engine: &SceneEngine) -> serde_json::Value {
    let mut groups: std::collections::BTreeMap<String, Vec<serde_json::Value>> = std::collections::BTreeMap::new();
    for o in &engine.state.objects {
        if !o.visible || o.kind == "terrain" || o.kind == "plane" { continue; }
        let key = format!("{}_{}_{:016x}", o.kind, o.material, o.mesh_cache_key());
        groups.entry(key).or_default().push(json!({
            "id": o.id, "pos": o.pos, "rot": o.rot, "scale": o.scale
        }));
    }
    let multi: serde_json::Map<String, serde_json::Value> = groups
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .map(|(k, v)| (k, json!(v)))
        .collect();
    json!(multi)
}

// Bake Heightmap (grayscale PNG) + RGBA Splatmap (R=grass, G=rock/slope, B=sand/low, A=snow/peak) for any `terrain` object
pub fn bake_terrain_maps(engine: &SceneEngine) -> Vec<(String, Vec<u8>, Vec<u8>)> {
    let mut out = Vec::new();
    for o in &engine.state.objects {
        if o.kind != "terrain" { continue; }
        let m = engine.get_object_mesh(o);
        if m.positions.len() < 9 || m.indices.len() < 3 { continue; }
        let (mn, mx) = m.bounds();
        let res = 128usize;
        let rf = (res - 1) as f32;
        let dx = (mx.x - mn.x).max(0.01);
        let dy = (mx.y - mn.y).max(0.01);
        let dz = (mx.z - mn.z).max(0.01);
        let mut hgrid = vec![f32::NEG_INFINITY; res * res];

        // Rasterize every terrain triangle onto the 128x128 grid via barycentric interpolation (0 holes)
        for tri in m.indices.chunks_exact(3) {
            let (Some(&p0), Some(&p1), Some(&p2)) = (
                m.positions.get(tri[0] as usize),
                m.positions.get(tri[1] as usize),
                m.positions.get(tri[2] as usize),
            ) else {
                continue;
            };
            let x0 = ((p0[0] - mn.x) / dx) * rf;
            let z0 = ((p0[2] - mn.z) / dz) * rf;
            let h0 = ((p0[1] - mn.y) / dy).clamp(0.0, 1.0);
            let x1 = ((p1[0] - mn.x) / dx) * rf;
            let z1 = ((p1[2] - mn.z) / dz) * rf;
            let h1 = ((p1[1] - mn.y) / dy).clamp(0.0, 1.0);
            let x2 = ((p2[0] - mn.x) / dx) * rf;
            let z2 = ((p2[2] - mn.z) / dz) * rf;
            let h2 = ((p2[1] - mn.y) / dy).clamp(0.0, 1.0);

            let area = (x1 - x0) * (z2 - z0) - (x2 - x0) * (z1 - z0);
            if area.abs() < 1e-6 { continue; }
            let inv_area = 1.0 / area;

            let min_x = x0.min(x1).min(x2).floor().max(0.0) as usize;
            let max_x = (x0.max(x1).max(x2).ceil() as usize).min(res - 1);
            let min_z = z0.min(z1).min(z2).floor().max(0.0) as usize;
            let max_z = (z0.max(z1).max(z2).ceil() as usize).min(res - 1);

            for iz in min_z..=max_z {
                let pz = iz as f32;
                for ix in min_x..=max_x {
                    let px = ix as f32;
                    let w0 = ((x1 - px) * (z2 - pz) - (x2 - px) * (z1 - pz)) * inv_area;
                    let w1 = ((x2 - px) * (z0 - pz) - (x0 - px) * (z2 - pz)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                        let h = (w0 * h0 + w1 * h1 + w2 * h2).clamp(0.0, 1.0);
                        let cell = iz * res + ix;
                        if h > hgrid[cell] {
                            hgrid[cell] = h;
                        }
                    }
                }
            }
        }
        for v in &mut hgrid {
            if !v.is_finite() { *v = 0.0; }
        }

        let mut h_rgba = vec![255u8; res * res * 4];
        let mut s_rgba = vec![0u8; res * res * 4];
        for z in 0..res {
            for x in 0..res {
                let i = z * res + x;
                let h = hgrid[i];
                let hl = hgrid[z * res + x.saturating_sub(1)];
                let hr = hgrid[z * res + (x + 1).min(res - 1)];
                let hu = hgrid[z.saturating_sub(1) * res + x];
                let hd = hgrid[(z + 1).min(res - 1) * res + x];
                let gx = hr - hl;
                let gz = hd - hu;
                let slope = ((gx * gx + gz * gz).sqrt() * 4.5).clamp(0.0, 1.0);
                let hb = (h * 255.0).round() as u8;
                h_rgba[i * 4] = hb; h_rgba[i * 4 + 1] = hb; h_rgba[i * 4 + 2] = hb; h_rgba[i * 4 + 3] = 255;

                let sand = (1.0 - (h / 0.25).clamp(0.0, 1.0)) * (1.0 - slope);
                let snow = ((h - 0.72) / 0.25).clamp(0.0, 1.0) * (1.0 - slope * 0.6);
                let rock = slope;
                let grass = (1.0 - sand - snow - rock).max(0.0);
                let sum = (grass + rock + sand + snow).max(1e-4);
                s_rgba[i * 4] = ((grass / sum) * 255.0).round() as u8;
                s_rgba[i * 4 + 1] = ((rock / sum) * 255.0).round() as u8;
                s_rgba[i * 4 + 2] = ((sand / sum) * 255.0).round() as u8;
                s_rgba[i * 4 + 3] = ((snow / sum) * 255.0).round() as u8;
            }
        }
        out.push((safe_name(&o.id), encode_png(res as u32, res as u32, &h_rgba), encode_png(res as u32, res as u32, &s_rgba)));
    }
    out
}

pub(crate) fn gd_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub(crate) fn safe_name(s: &str) -> String {
    let clean: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if clean.is_empty() { "asset".into() } else { clean }
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}



#[derive(Clone, Debug)]
pub struct GameExportOptions {
    pub pbr_res: u32,
    pub bake_ao: bool,
}

impl GameExportOptions {
    pub fn roblox_default() -> Self {
        Self { pbr_res: 1024, bake_ao: false }
    }
}

#[allow(dead_code)]
pub fn export_game_zip(engine: &SceneEngine, target: &str, asset_name: &str) -> Vec<u8> {
    export_game_zip_ex(engine, target, asset_name, &GameExportOptions::roblox_default())
}

fn has_scene_sfx(engine: &SceneEngine) -> bool {
    if !engine.state.sfx_defs.is_empty() {
        return true;
    }
    engine.state.clips.values().any(|clip| {
        clip.events.iter().any(|ev| {
            let l = ev.name.to_ascii_lowercase();
            l.starts_with("sfx:") || matches!(l.as_str(), "play_sfx" | "sfx" | "sound")
        })
    })
}

fn bundle_scene_sfx_into_zip(engine: &SceneEngine, zip: &mut meshforge_engine::lod::ZipBuilder) {
    if !has_scene_sfx(engine) {
        return;
    }
    let mut rendered_names = std::collections::HashSet::new();
    if let Ok(res) = meshforge_engine::sfx::render_scene_sfx_timeline(engine, None, 48000) {
        if !res.manifest.cues.is_empty() {
            for (snd, buf) in &res.individual {
                let wav = meshforge_engine::sfx::encode_wav(buf, meshforge_engine::sfx::WavBitDepth::Pcm16);
                zip.add(format!("audio/{}.wav", safe_name(snd)), wav);
                rendered_names.insert(snd.clone());
            }
            let mix_wav = meshforge_engine::sfx::encode_wav(&res.mix, meshforge_engine::sfx::WavBitDepth::Pcm16);
            zip.add("audio/timeline_mix.wav", mix_wav);
            let man = serde_json::to_string_pretty(&res.manifest).unwrap_or_default();
            zip.add("audio/sfx_manifest.json", man.into_bytes());
        }
    }
    // Also export any standalone `sfx_def` recipes declared in the scene that were not triggered by clip events
    for (name, dsl) in &engine.state.sfx_defs {
        if rendered_names.contains(name) {
            continue;
        }
        if let Ok(parsed) = meshforge_engine::sfx::parse_sfx_dsl(dsl) {
            let mut buf = meshforge_engine::sfx::render_sfx_spec(&parsed.spec);
            meshforge_engine::sfx::autofix_sfx_buffer(&mut buf);
            let wav = meshforge_engine::sfx::encode_wav(&buf, meshforge_engine::sfx::WavBitDepth::Pcm16);
            zip.add(format!("audio/{}.wav", safe_name(name)), wav);
        }
    }
}

pub fn export_game_zip_ex(
    engine: &SceneEngine,
    target: &str,
    asset_name: &str,
    opts: &GameExportOptions,
) -> Vec<u8> {
    let mut zip = match target.to_lowercase().as_str() {
        "unreal" | "ue" | "ue5" => build_unreal_pack_ex(engine, asset_name, opts),
        "roblox" | "rbx" => roblox::build_roblox_pack_ex(engine, asset_name, opts),
        "unity" | "unity3d" | "urp" | "hdrp" => unity::build_unity_pack_ex(engine, asset_name, opts),
        _ => build_godot_pack_ex(engine, asset_name, opts),
    };
    bundle_scene_sfx_into_zip(engine, &mut zip);
    zip.finish()
}

#[allow(dead_code)]
pub fn export_game_dir(engine: &SceneEngine, target: &str, asset_name: &str, out_dir: &str) -> Result<usize, String> {
    export_game_dir_ex(engine, target, asset_name, out_dir, &GameExportOptions::roblox_default())
}

pub fn export_game_dir_ex(
    engine: &SceneEngine,
    target: &str,
    asset_name: &str,
    out_dir: &str,
    opts: &GameExportOptions,
) -> Result<usize, String> {
    let mut zip = match target.to_lowercase().as_str() {
        "unreal" | "ue" | "ue5" => build_unreal_pack_ex(engine, asset_name, opts),
        "roblox" | "rbx" => roblox::build_roblox_pack_ex(engine, asset_name, opts),
        "unity" | "unity3d" | "urp" | "hdrp" => unity::build_unity_pack_ex(engine, asset_name, opts),
        _ => build_godot_pack_ex(engine, asset_name, opts),
    };
    bundle_scene_sfx_into_zip(engine, &mut zip);
    let root = Path::new(out_dir);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut total = 0usize;
    for e in zip.entries() {
        let p = root.join(&e.name);
        if let Some(par) = p.parent() {
            fs::create_dir_all(par).map_err(|err| err.to_string())?;
        }
        fs::write(&p, &e.data).map_err(|err| err.to_string())?;
        total += e.data.len();
    }
    Ok(total)
}
