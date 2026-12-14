use std::collections::HashMap;

use crate::export::{export_fbx_binary, FbxExportOptions};
use crate::game_export::{export_scene_roblox_model_rbxmx, MaterialPbrEntry, PbrAssetIds};
use crate::scene::SceneEngine;
use crate::ui_maker::{
    build_roblox_import_luau, build_ui_from_dsl, merge_and_write_asset_ids_luau,
    render_dual_roblox_preview_png,
};

#[test]
fn pillar1_fbx_roundtrip_and_import_mesh_attach_merge() {
    let mut src = SceneEngine::empty();
    let rep = src.exec(
        "mat steel #94a3b8 m=0.9 r=0.25;\
         mat grip #3b2416 r=0.8;\
         rbox blade 0.12,1.4,0.04,0.01,2 @0,0.9,0 m=steel;\
         rbox guard 0.36,0.06,0.10,0.01,2 @0,0.2,0 m=steel;\
         cyl handle 0.035,0.035,0.34,12 @0,0,0 m=grip",
    );
    assert!(rep.ok, "src scene failed: {:?}", rep.errors);

    let fbx = export_fbx_binary(
        &src,
        &FbxExportOptions {
            merge_meshes: false,
            merge_by_material: false,
            roblox_axes: false,
            model_name: "TestSword".into(),
            include_rigs: false,
            uv_world_scale: 0.0,
        },
    );
    let tmp = std::env::temp_dir().join(format!("mf_pillar1_test_{}.fbx", std::process::id()));
    std::fs::write(&tmp, &fbx).expect("write temp fbx");

    let mut dst = SceneEngine::empty();
    dst.restrict_fs_import = false;
    let cmd = format!(
        "rig hero humanoid; import_mesh sw \"{}\" scale=1.0 attach=hero:hand_r merge_by_material=1",
        tmp.to_string_lossy().replace('\\', "/")
    );
    let irep = dst.exec(&cmd);
    let _ = std::fs::remove_file(&tmp);
    assert!(irep.ok, "import_mesh failed: {:?}", irep.errors);
    let imported_objs: Vec<_> = dst.state.objects.iter().filter(|o| o.id.starts_with("sw_")).collect();
    assert!(!imported_objs.is_empty(), "expected imported objects");
    for o in &imported_objs {
        assert_eq!(o.rig_attach.as_deref(), Some("hero:hand_r"));
        let m = dst.get_object_mesh(o);
        assert!(!m.indices.is_empty(), "imported mesh '{}' had 0 tris", o.id);
    }
}

#[test]
fn pillar2_masked_displace_world_uv_and_native_rbxmx() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        "units studs;\
         mat brick #b45309 r=0.8;\
         mat roof #334155 r=0.6;\
         box wall 20,10,1 @0,5,0 m=brick;\
         mod wall uv:box_world studs=10;\
         box rock 2,2,2 @5,1,0 m=roof;\
         mod rock subdiv:2,catmull;\
         mod rock displace_noise:amp=0.25,freq=2.0,seed=7,mask=y:0.55..1.0;\
         socket grip @0,1,0",
    );
    assert!(rep.ok, "pillar2 dsl failed: {:?}", rep.errors);

    // Check world-space UV density on 20-stud wall with studs=10 -> U span should be ~2.0
    let meshes = eng.build_all_meshes();
    let (_, wall_m, _) = meshes.iter().find(|(o, _, _)| o.id == "wall").expect("wall mesh");
    let (mut min_u, mut max_u) = (f32::MAX, f32::MIN);
    for uv in &wall_m.uvs {
        min_u = min_u.min(uv[0]);
        max_u = max_u.max(uv[0]);
    }
    assert!(
        (max_u - min_u - 2.0).abs() < 0.25,
        "expected ~2.0 world UV tiles for 20-stud wall @ studs=10, got {:.3}",
        max_u - min_u
    );

    // Check native 3D RBXMX export contains Model + MeshPart + SurfaceAppearance + Attachment + WeldConstraint + CollisionFidelity
    let pbr = PbrAssetIds {
        mesh_id: "rbxassetid://111111".into(),
        color_map: "rbxassetid://222222".into(),
        normal_map: "rbxassetid://333333".into(),
        collision_fidelity: Some("PreciseConvexDecomposition".into()),
        material_pbr: vec![MaterialPbrEntry {
            submesh_name: "Test_brick".into(),
            material: "brick".into(),
            color_map: "rbxassetid://222222".into(),
            normal_map: "rbxassetid://333333".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let xml = export_scene_roblox_model_rbxmx(&eng, "CastleWall", &pbr, 1.0, true);
    assert!(xml.contains("<Item class=\"Model\""));
    assert!(xml.contains("<Item class=\"MeshPart\""));
    assert!(xml.contains("<Item class=\"SurfaceAppearance\""));
    assert!(xml.contains("<Item class=\"Attachment\""));
    assert!(xml.contains("<Item class=\"WeldConstraint\""));
    assert!(xml.contains("<token name=\"CollisionFidelity\">3</token>"));
}

#[test]
fn pillar3_vfx_primitives_ik_weight_curves_and_roblox_future() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        "env roblox_future;\
         rig hero humanoid;\
         anim_preset hero hit;\
         ik_foot hero side=both ground=true y=0.0 w=1.0 t0=0.05 t1=0.45;\
         ik_hand hero side=r target=@0.45,1.25,0.55 w=0.9 t0=0.10 t1=0.40;\
         box custom_src 0.5,0.5,0.5 @0,-10,0;\
         vfx_crescent slash1 r=1.8 w=0.5 arc=200 uv_scroll=2.0 erode=0.25 @0,1.2,0;\
         vfx_tornado torn1 r0=0.3 r1=1.6 h=3.8 twist=2.2 uv_scroll=2.0 @2,0,0;\
         vfx_crater crat1 r=2.4 rim=0.4 depth=0.3 @0,0,0;\
         vfx_ground_debris deb1 r=2.0 count=10 size=0.25 @0,0,0;\
         vfx_mesh custom_fx obj=custom_src uv_scroll=2.0 erode=0.35 @-2,1,0",
    );
    assert!(rep.ok, "pillar3 dsl failed: {:?}", rep.errors);
    assert_eq!(eng.state.env, "roblox_future");
    assert_eq!(eng.state.env_def.tonemap, "aces");

    let rig = eng.state.rigs.get("hero").expect("hero rig");
    assert!(rig.ik_chains.iter().any(|c| c.id.starts_with("ik_foot_") && c.foot_lock_y == Some(0.0)));
    assert!(rig.ik_chains.iter().any(|c| c.id.starts_with("ik_hand_")));

    let clip = eng.active_clip().expect("active clip");
    assert!(clip.tracks.iter().any(|t| t.prop == "weight" && t.target.contains(":ik:ik_foot_")));
    assert!(clip.tracks.iter().any(|t| t.prop == "weight" && t.target.contains(":ik:ik_hand_")));

    let m0 = eng.build_all_meshes_at(0.1);
    let m1 = eng.build_all_meshes_at(0.4);
    for id in ["slash1", "torn1", "crat1", "deb1", "custom_fx"] {
        let a = m0.iter().find(|(o, _, _)| o.id == id).unwrap_or_else(|| panic!("missing {}", id));
        assert!(!a.1.indices.is_empty(), "{} had 0 tris", id);
    }
    // Verify live UV scroll on custom_fx between t=0.1 and t=0.4
    let u0 = m0.iter().find(|(o, _, _)| o.id == "custom_fx").unwrap().1.uvs[0][0];
    let u1 = m1.iter().find(|(o, _, _)| o.id == "custom_fx").unwrap().1.uvs[0][0];
    assert!((u1 - u0 - 0.6).abs() < 0.05, "expected UV scroll delta ~0.6, got {}", u1 - u0);
}

#[test]
fn pillar4_dual_ui_preview_topbar_and_interactive_components() {
    let dsl = r#"
        ui 1920x1080 theme=cyber_hud
        btn top_clash 40,10,180,44 "CLASH" bg=#ef4444
        cooldown_radial skill_q 100,880,100,100 "Q" val=0.45 accent=#38bdf8
        viewport_card card_sword 240,780,200,220 "Demon Blade" sub="MYTHIC" preset=katana accent=#a855f7
        btn btn_locked 480,880,180,64 "LOCKED" state=disabled
    "#;
    let (spec, _) = build_ui_from_dsl(dsl);
    let (png, rep) = render_dual_roblox_preview_png(&spec);
    assert!(png.len() > 200 && &png[0..4] == b"\x89PNG", "dual preview must output valid PNG");
    assert_eq!(rep["desktop"]["viewport"], serde_json::json!([1920, 1080]));
    assert_eq!(rep["mobile"]["viewport"], serde_json::json!([844, 390]));
    assert!(
        !rep["desktop"]["topbar_collisions"].as_array().unwrap().is_empty(),
        "expected top_clash at y=10 to flag Roblox TopBar collision"
    );

    let luau = build_roblox_import_luau(&spec, 1920, 1080);
    assert!(luau.contains("\"cooldown_radial\""), "expected cooldown_radial export");
    assert!(luau.contains("\"viewport_card\""), "expected viewport_card export");
    assert!(luau.contains("ViewportFrame"), "expected ViewportFrame in viewport_card");
    assert!(luau.contains("CooldownDuration"), "expected CooldownDuration controller");
    assert!(luau.contains("applyDisabledVisual"), "expected disabled state controller");
}

#[test]
fn pillar5_dsl_param_suggestions_and_atomic_asset_ids() {
    let mut eng = SceneEngine::empty();
    let lint = eng.lint_dsl_json("vfx_ring shock radius=3 @0,1,0");
    let warnings = lint["warnings"].as_array().expect("warnings array");
    assert!(
        warnings.iter().any(|w| {
            let s = w.as_str().unwrap_or("");
            s.contains("radius") && s.contains("vfx_ring") && s.contains("expand_from")
        }),
        "expected exact suggestion for vfx_ring radius=, got: {:?}",
        warnings
    );

    let bad = eng.exec("vfx_torndo t1");
    assert!(!bad.ok);
    assert!(
        bad.errors.iter().any(|e| e.contains("vfx_tornado")),
        "expected fuzzy command suggestion for vfx_torndo, got: {:?}",
        bad.errors
    );

    // Atomic AssetIds.luau merge preserves existing keys & leaves no temp files
    let tmp = std::env::temp_dir().join(format!("mf_pillar5_assets_{}.luau", std::process::id()));
    let mut m1 = HashMap::new();
    m1.insert("Sword_Color".into(), "rbxassetid://123456".into());
    assert_eq!(merge_and_write_asset_ids_luau(&tmp, &m1).unwrap(), 1);
    let mut m2 = HashMap::new();
    m2.insert("Vfx_Slash".into(), "rbxassetid://789012".into());
    assert_eq!(merge_and_write_asset_ids_luau(&tmp, &m2).unwrap(), 2);
    let content = std::fs::read_to_string(&tmp).unwrap();
    let _ = std::fs::remove_file(&tmp);
    assert!(content.contains("Sword_Color") && content.contains("123456"));
    assert!(content.contains("Vfx_Slash") && content.contains("789012"));
}

#[test]
fn wave2_living_map_scatter_avoid_and_env_splines() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        "mat ground #3f6212 r=0.9;\
         mat asphalt #1e293b r=0.8;\
         mat stone #64748b r=0.85;\
         mat wood #78350f r=0.8;\
         plane terrain 40,40,8,8 @0,0,0 m=ground;\
         road_spline MainRoad \"-16,0,0;-5,0,4;5,0,-4;16,0,0\" w=4.0 curb=0.4 segs=24 uv_tile=4.0 m=asphalt m_curb=stone;\
         wall_spline CastleWall \"-12,0,10;0,0,14;12,0,10\" h=3.2 thick=0.5 cap=0.12 pillars=4 segs=20 uv_tile=4.0 m=stone;\
         fence_spline GardenFence \"-10,0,-10;0,0,-13;10,0,-10\" h=1.2 post_step=2.5 rails=2 segs=18 m=wood;\
         box SpawnPad 6,0.2,6 @0,0.1,0 m=stone;\
         cyl pine 0.3,0.05,2.4,8 @0,-20,0 m=wood;\
         scatter pine on terrain 24 seed=11 avoid=MainRoad,SpawnPad avoid_pad=0.6 slope<25 ground_seat=1 scale=0.8..1.3 rot_y=0..360 tilt=0..6 min_dist=1.2",
    );
    assert!(rep.ok, "wave2 map dsl failed: {:?}", rep.errors);

    // Check splines exist with continuous longitudinal UVs
    for id in ["MainRoad", "MainRoad_curbs", "CastleWall", "GardenFence"] {
        let obj = eng.state.objects.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("missing {}", id));
        let m = eng.get_object_mesh(obj);
        assert!(!m.indices.is_empty(), "{} has 0 tris", id);
        let max_u = m.uvs.iter().map(|uv| uv[0]).fold(0.0f32, f32::max);
        assert!(max_u > 2.0, "{} expected continuous arc-length U > 2.0, got {:.2}", id, max_u);
    }

    // Check scattered props respect SpawnPad exclusion & ground_seat (y >= 0)
    let scattered: Vec<_> = eng.state.objects.iter().filter(|o| o.id.starts_with("pine_sc")).collect();
    assert!(!scattered.is_empty(), "expected scattered pine instances");
    for s in &scattered {
        let in_spawn = s.pos[0].abs() < 3.4 && s.pos[2].abs() < 3.4;
        assert!(!in_spawn, "scattered {} overlapped SpawnPad at {:?}", s.id, s.pos);
        let (mn, _) = eng.world_bounds(s);
        assert!(mn.y.abs() < 0.15, "scattered {} not ground-seated: min_y={:.3}", s.id, mn.y);
    }
}

#[test]
fn wave2_reusable_asset_library_save_and_use() {
    let lib_dir = std::env::temp_dir().join(format!("mf_lib_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&lib_dir);
    let lib_str = lib_dir.to_string_lossy().replace('\\', "/");

    let mut author = SceneEngine::empty();
    let save_dsl = format!(
        "mat bark #5c3a21 r=0.9; mat leaf #16a34a r=0.8;\
         cyl trunk 0.2,0.25,2.2,10 @0,1.1,0 m=bark;\
         sphere crown 1.1,10,8 @0,2.6,0 m=leaf;\
         save_asset hero_oak tags=tree,foliage mesh_id=rbxassetid://990011 color_map=rbxassetid://990022 dir=\"{}\"",
        lib_str
    );
    let srep = author.exec(&save_dsl);
    assert!(srep.ok, "save_asset failed: {:?}", srep.errors);

    let mut game = SceneEngine::empty();
    let use_dsl = format!("use_asset hero_oak @8,0,-4 id=oak_a dir=\"{}\"", lib_str);
    let urep = game.exec(&use_dsl);
    assert!(urep.ok, "use_asset failed: {:?}", urep.errors);
    assert!(game.state.objects.iter().any(|o| o.id.starts_with("oak_a")));
    assert_eq!(game.state.resolved_assets.get("mesh_id").map(String::as_str), Some("rbxassetid://990011"));
    assert_eq!(game.state.resolved_assets.get("color_map").map(String::as_str), Some("rbxassetid://990022"));

    let q = game.spatial_query_json("library", &[format!("dir={}", lib_str), "tag=tree".into()]).unwrap();
    assert_eq!(q["count"].as_u64(), Some(1));
    let _ = std::fs::remove_dir_all(&lib_dir);
}

#[test]
fn wave2_layered_sfx_mix_normalize_and_skill_audio_link() {
    let parsed = crate::sfx::parse_sfx_dsl("mix sub_punch + hit_crack + impact_tail").expect("parse layered mix");
    assert!(parsed.spec.layers.len() >= 4, "expected combined layers from 3 presets");
    let mut buf = crate::sfx::render_sfx_spec(&parsed.spec);
    crate::sfx::autofix_sfx_buffer(&mut buf);
    let rep = crate::sfx::audit_sfx_buffer(&buf);
    assert!(rep.ok, "layered SFX audit failed: {:?}", rep);
    assert!(rep.peak_dbfs <= -0.4 && rep.peak_dbfs >= -2.5, "expected normalized peak near -1 dBFS, got {}", rep.peak_dbfs);

    let mut eng = SceneEngine::empty();
    let srep = eng.exec(
        "rig hero humanoid; clip slash_skill dur=0.8;\
         event slash_skill 0.25 play_sfx slash_hit;\
         vfx_crescent arc1 r=1.8 w=0.5 @0,1.2,0",
    );
    assert!(srep.ok, "skill scene failed: {:?}", srep.errors);
    let mut audio = HashMap::new();
    audio.insert("slash_hit".into(), "rbxassetid://555777999".into());
    let (luau, _) = crate::game_export::build_roblox_skill_luau_split(
        &eng,
        &crate::game_export::RobloxSkillExportOptions {
            skill_name: "SlashSkill".into(),
            audio,
            ..Default::default()
        },
    );
    assert!(luau.contains("SKILL_AUDIO"), "expected SKILL_AUDIO table");
    assert!(luau.contains("rbxassetid://555777999"), "expected bound SoundId");
    assert!(luau.contains("Instance.new(\"Sound\")"), "expected runtime Sound playback");
}
