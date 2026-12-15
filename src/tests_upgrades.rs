//! Unit tests for Path Tracer parity, Geometry-Driven `tex=graph:` masks,
//! Quad-Dominant Retopology, Native Multi-Engine UI Auto-Layout, and PBD Cloth Simulation.

use crate::export::export_glb;
use crate::mesh::retopo::quad_retopo_mesh;
use crate::pathtrace::pathtrace_png;
use crate::render::render_png;
use crate::scene::SceneEngine;
use crate::textures::{generate_texture_maps_for_mesh, texture_needs_mesh_geo, TextureRecipe};
use crate::ui_maker::{build_ui_from_dsl, export_ui_engine_bundle};

#[test]
fn test_pathtrace_parity_curv_sakuga_water() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"clear; env studio_dark;
        mat worn #475569 r=0.45 m=0.7 edge=#e2e8f0:0.7 cavity=#0f172a:0.6;
        rbox body 1.0,1.0,1.0,0.12,3 @0,0.5,0 m=worn;
        mat slash #ffffff blend=add ramp=#ffffff,#22e8ff,#7c3aed ramp_mode=center_v fade_u=0.35,0.1 fade_v=0.25,0.25 erode=0.45,5.0 alpha_cut=0.18,0.05 ei=2.4;
        ribbon_curve arc "-1.1,0.7,0.3;-0.2,1.1,0.8;0.9,0.8,0.4" w=0.35 segs=24 m=slash;
        mat pond #0ea5e9 blend=water r=0.05;
        plane water 4,4,4 @0,0.02,0 m=pond;
        cam @2.2,1.8,2.8 -> 0,0.6,0 fov=42"#,
    );
    assert!(rep.errors.is_empty(), "errors: {:?}", rep.errors);

    let r_png = render_png(&eng, 96, 72);
    let pt_png = pathtrace_png(&eng, 96, 72, 8);
    assert!(r_png.starts_with(b"\x89PNG"));
    assert!(pt_png.starts_with(b"\x89PNG"));
    assert!(pt_png.len() > 800, "pathtrace PNG unexpectedly tiny: {}", pt_png.len());
}

#[test]
fn test_tex_graph_geometry_masks_and_glb_bake() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear;
        mat gmat #334155 r=0.6 tex=graph:solid,c1=#334155,c2=#334155|solid,c1=#f8fafc,c2=#f8fafc,mask=mesh_curv,lo=0.1,hi=0.5|solid,c1=#22c55e,c2=#22c55e,mask=world_up,lo=0.5,hi=0.9|solid,c1=#020617,c2=#020617,mask=mesh_ao,lo=0.15,hi=0.65;
        rbox rock 1.2,1.0,1.2,0.15,3 @0,0.5,0 m=gmat"##,
    );
    assert!(rep.errors.is_empty(), "errors: {:?}", rep.errors);

    let rec = eng.state.materials.get("gmat").and_then(|m| m.texture.clone()).expect("recipe present");
    assert!(texture_needs_mesh_geo(&rec), "mesh_curv/world_up/mesh_ao must trigger mesh geo bake");
    let (_, mesh, wm) = eng.build_all_meshes().into_iter().next().expect("rock mesh");
    let maps = generate_texture_maps_for_mesh(&rec, &mesh, &wm, 128);
    assert!(maps.width >= 128, "unexpected width {}", maps.width);
    let mut min_g = 255u8;
    let mut max_g = 0u8;
    for px in maps.albedo.chunks_exact(4) {
        min_g = min_g.min(px[1]);
        max_g = max_g.max(px[1]);
    }
    assert!(max_g.saturating_sub(min_g) > 25, "geo-masked albedo should vary across curvature/up faces (min={min_g}, max={max_g})");

    let glb = export_glb(&eng);
    assert!(glb.starts_with(b"glTF") && glb.len() > 2000);
    let pt_png = pathtrace_png(&eng, 64, 64, 8);
    assert!(pt_png.starts_with(b"\x89PNG"));
}

#[test]
fn test_quad_retopo_modifier_and_coverage() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(r#"clear; sdf blob "sph:0,0,0,0.8|s+0.25:sph:0.55,0.2,0,0.55" 24 @0,0.8,0"#);
    assert!(rep.errors.is_empty(), "errors: {:?}", rep.errors);
    let (_, orig_mesh, _) = eng.build_all_meshes().into_iter().next().expect("sdf mesh");
    let mut work = (*orig_mesh).clone();
    let stats = quad_retopo_mesh(&mut work, 600, true, 38.0, 2);
    assert!(stats.paired_quads > 20, "expected paired quads, got {}", stats.paired_quads);
    assert!(stats.quad_coverage > 0.5, "expected >50% quad coverage, got {:.2}", stats.quad_coverage);
    assert!(stats.output_tris >= 64 && stats.output_tris <= 1200);

    let rep2 = eng.exec("mod blob retopo:target=600,loops=1,crease=38");
    assert!(rep2.errors.is_empty(), "retopo errors: {:?}", rep2.errors);
    let (_, modded, _) = eng.build_all_meshes().into_iter().next().expect("retopo mesh");
    assert!(!modded.indices.is_empty());
    assert_eq!(modded.normals.len(), modded.positions.len());
}

#[test]
fn test_ui_native_autolayout_godot_unity_ue5() {
    let dsl = r##"
ui 1280x720 mode=hud
vstack main anchor=tl x=24 y=24 w=360 h=260 gap=8 pad=12 scroll=y {
  hstack row h=56 gap=8 {
    btn b1 "PLAY" flex=1
    btn b2 "SHOP" flex=1
  }
  grid bag cols=3 gap=6 h=160 {
    slot s1 "S1"
    slot s2 "S2"
    slot s3 "S3"
  }
}
"##;
    let (spec, urep) = build_ui_from_dsl(dsl);
    assert!(urep.warnings.is_empty(), "ui-dsl warnings: {:?}", urep.warnings);
    let (godot, uxml, uss, ue5_json, ue5_py) = export_ui_engine_bundle(&spec);
    assert!(godot.contains("ScrollContainer"), "Godot should emit ScrollContainer");
    assert!(godot.contains("HBoxContainer"), "Godot should emit HBoxContainer");
    assert!(godot.contains("VBoxContainer"), "Godot should emit VBoxContainer");
    assert!(godot.contains("GridContainer"), "Godot should emit GridContainer");
    assert!(uxml.contains("flex-direction: row"), "Unity should emit CSS flex row");
    assert!(uxml.contains("flex-direction: column"), "Unity should emit CSS flex column");
    assert!(uxml.contains("ui:ScrollView"), "Unity should emit ScrollView");
    assert!(uss.contains(".mf-flex-child"), "Unity USS should define flex child class");
    assert!(ue5_json.contains("HorizontalBox"), "UE5 UMG JSON should emit HorizontalBox");
    assert!(ue5_json.contains("UniformGridPanel"), "UE5 UMG JSON should emit UniformGridPanel");
    assert!(ue5_json.contains("ScrollBox"), "UE5 UMG JSON should emit ScrollBox");
    assert!(ue5_py.contains("add_child_to_horizontal_box"), "UE5 Python importer should wire HorizontalBox");
    assert!(ue5_py.contains("add_child_to_uniform_grid"), "UE5 Python importer should wire UniformGridPanel");
}

#[test]
fn test_sim_cloth_pbd_and_rig_collision() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"clear;
        rig hero humanoid h=1.8;
        plane cape 0.9,1.2,8 @0,1.25,-0.22 r=90,0,0;
        sim_cloth cape clip=cape_wind dur=1.0 frames=8 pin=top rig=hero wind=0,0,-4.5 stiff=0.85 bend=0.3 floor=0.05"#,
    );
    assert!(rep.errors.is_empty(), "sim_cloth errors: {:?}", rep.errors);

    let cape = eng.state.objects.iter().find(|o| o.id == "cape").expect("cape object");
    assert_eq!(cape.morphs.len(), 7, "8 frames -> 7 non-rest baked cloth morphs");
    let max_delta = cape
        .morphs
        .last()
        .and_then(|m| m.deltas.as_ref())
        .map(|ds| ds.iter().map(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).fold(0.0f32, f32::max))
        .unwrap_or(0.0);
    assert!(max_delta > 0.05, "cloth should visibly deform under gravity+wind (max_delta={max_delta})");

    let rep2 = eng.exec("timeline t=0.5");
    assert!(rep2.errors.is_empty());
    let (_, m_mid, _) = eng.build_all_meshes().into_iter().find(|(o, _, _)| o.id == "cape").expect("cape at t=0.5");
    assert!(!m_mid.positions.is_empty());

    let plain = TextureRecipe::parse("graph:fbm,c1=#111111,c2=#ffffff");
    assert!(!texture_needs_mesh_geo(&plain));
}

#[test]
fn test_game_export_auto_bundles_scene_sfx() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"clear;
        box hero 1,1,1 @0,0.5,0;
        clip attack dur=0.8;
        sfx_def blade_hit "sfx hit dur=0.25 | layer noise:pink lp=4500->900 env=0.01,0.08,0,0.12 | norm -1";
        sfx_def idle_hum "sfx hum dur=0.25 | layer sine f=110 env=0.02,0.1,0.4,0.08 | norm -6";
        sfx 0.25 blade_hit vol=0.95 pan=0.1"#,
    );
    assert!(rep.errors.is_empty(), "sfx scene errors: {:?}", rep.errors);

    let zip_bytes = crate::game_export::export_game_zip_ex(
        &eng,
        "godot",
        "hero_sfx",
        &crate::game_export::GameExportOptions::roblox_default(),
    );
    let zip_str = String::from_utf8_lossy(&zip_bytes);
    assert!(zip_str.contains("audio/blade_hit.wav"), "ZIP should bundle triggered clip SFX wav");
    assert!(zip_str.contains("audio/idle_hum.wav"), "ZIP should bundle standalone sfx_def wav");
    assert!(zip_str.contains("audio/timeline_mix.wav"), "ZIP should bundle timeline_mix.wav");
    assert!(zip_str.contains("audio/sfx_manifest.json"), "ZIP should bundle sfx_manifest.json");
}

#[test]
fn test_tex_graph_3d_surface_paint() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear;
        mat painted #ffffff r=0.65 tex=graph:grad3d,axis=y,lo3=0.0,hi3=1.0,c1=#228822,c2=#aaee22,b=0,res=128|ell3d,p=0/0.5/0.45,rad=0.25/0.20/0.25,front=1,soft=0.1,c1=#eeddb0|stroke3d,pts=-0.3/0.5/0.45:0/0.55/0.5:0.3/0.5/0.45,sw=0.05,front=1,c1=#221108;
        sphere ball 0.5 16 @0,0.5,0 m=painted;
        uv ball lscm"##,
    );
    assert!(rep.errors.is_empty(), "3d paint errors: {:?}", rep.errors);
    let rec = eng.state.materials.get("painted").and_then(|m| m.texture.clone()).expect("recipe");
    assert!(texture_needs_mesh_geo(&rec), "grad3d/ell3d/stroke3d must trigger mesh geo bake");
    let (_, mesh, wm) = eng.build_all_meshes().into_iter().next().expect("ball mesh");
    let maps = generate_texture_maps_for_mesh(&rec, &mesh, &wm, 128);
    let (mut has_green, mut has_cream, mut has_dark) = (false, false, false);
    for px in maps.albedo.chunks_exact(4) {
        if px[1] > 140 && px[0] < 130 && px[2] < 80 { has_green = true; }
        if px[0] > 200 && px[1] > 190 && px[2] > 140 { has_cream = true; }
        if px[0] < 65 && px[1] < 45 && px[2] < 35 { has_dark = true; }
    }
    assert!(has_green && has_cream && has_dark, "3D paint must render green base ({has_green}), cream ell3d ({has_cream}), and dark stroke3d ({has_dark})");
    // Verify exact V-orientation alignment with renderer (`y = (1 - v) * size`):
    // highest-Y vertex must sample bright lime (#aaee22 -> R>120,G>200) and lowest-Y vertex dark green (#228822 -> R<80)
    let top_vi = (0..mesh.positions.len()).max_by(|&a, &b| mesh.positions[a][1].total_cmp(&mesh.positions[b][1])).unwrap();
    let bot_vi = (0..mesh.positions.len()).min_by(|&a, &b| mesh.positions[a][1].total_cmp(&mesh.positions[b][1])).unwrap();
    let sample_renderer_px = |vi: usize| -> [u8; 3] {
        let uv = mesh.uvs[vi];
        let x = ((uv[0] - uv[0].floor()) * maps.width as f32).floor() as usize % maps.width as usize;
        let y = (((1.0 - uv[1]) - (1.0 - uv[1]).floor()) * maps.height as f32).floor() as usize % maps.height as usize;
        let i = (y * maps.width as usize + x) * 4;
        [maps.albedo[i], maps.albedo[i + 1], maps.albedo[i + 2]]
    };
    let top_rgb = sample_renderer_px(top_vi);
    let bot_rgb = sample_renderer_px(bot_vi);
    assert!(top_rgb[1] > bot_rgb[1] + 50, "top vertex must sample brighter top gradient than bottom (top={top_rgb:?}, bot={bot_rgb:?})");

    // Verify 360-degree cylindrical wrap (`wrap=cyl`) + variable-width Z-projected tapered stroke (`proj=z`)
    let mut eng2 = SceneEngine::empty();
    let rep2 = eng2.exec(
        r##"clear;
        mat cuff #ffffff r=0.7 tex=graph:solid,c1=#141418,c2=#141418,b=0,res=128|stroke3d,wrap=cyl,p=0/0/0,fill=below,pts=-180/0.35:-90/0.65:0/0.35:90/0.65:180/0.35,sw=0.02,c1=#eeeeee|stroke3d,proj=z,front=1,pts=-0.2/0.8/0/0.09:0.2/0.8/0/0.02,c1=#aa1111;
        rbox limb 0.5,1.0,0.5,0.03,2 @0,0.5,0 m=cuff;
        uv limb lscm"##,
    );
    assert!(rep2.errors.is_empty(), "cyl wrap errors: {:?}", rep2.errors);
    let rec2 = eng2.state.materials.get("cuff").and_then(|m| m.texture.clone()).expect("cuff recipe");
    let (_, limb_m, limb_wm) = eng2.build_all_meshes().into_iter().next().expect("limb mesh");
    let maps2 = generate_texture_maps_for_mesh(&rec2, &limb_m, &limb_wm, 128);
    let (mut has_blk, mut has_wht, mut has_red) = (false, false, false);
    for px in maps2.albedo.chunks_exact(4) {
        if px[0] < 35 && px[1] < 35 && px[2] < 40 { has_blk = true; }
        if px[0] > 210 && px[1] > 210 && px[2] > 210 { has_wht = true; }
        if px[0] > 140 && px[1] < 50 && px[2] < 50 { has_red = true; }
    }
    assert!(has_blk && has_wht && has_red, "wrap=cyl + proj=z tapered stroke must paint black ({has_blk}), white ({has_wht}), and red ({has_red})");
}

#[test]
fn test_chain_primitive_and_sakuga_ink_rim() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear; env void zenith=#04010a horizon=#120624 ground=#06030d;
        mat ch #080510 r=0.45 m=0.7 e=#a855f7 ei=1.2 em_mask=edge;
        mat ink #040108 blend=alpha o=0.96 e=#a855f7 ei=3.0 em_mask=edge fade_v=0.22,0.22 erode=0.35,5.0 alpha_cut=0.16,0.04;
        chain_spline c1 "-1.2,0.5,0|0,0.9,0.3|1.2,0.5,0" len=0.26 w=0.13 r=0.025 m=ch;
        ribbon_curve slash "-1.4,0.6,0;0,1.4,0.2;1.4,0.7,0" w=0.55 segs=24 up=0,0,1 crescent=1 double=1 m=ink;
        cam @0,0.9,3.2 -> 0,0.8,0 fov=38"##,
    );
    assert!(rep.errors.is_empty(), "chain/ink errors: {:?}", rep.errors);
    let meshes = eng.build_all_meshes();
    let ch_m = meshes.iter().find(|(obj, _, _)| obj.id == "c1").map(|(_, m, _)| m).expect("chain mesh");
    assert!(ch_m.indices.len() > 1500, "interlocking chain should have rich link geometry (tris={})", ch_m.indices.len() / 3);
    let png = render_png(&eng, 96, 64);
    assert!(png.starts_with(b"\x89PNG") && png.len() > 800);
}
