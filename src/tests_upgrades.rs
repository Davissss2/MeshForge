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

    // Verify arbitrary 3D diagonal gradient direction (`grad3d,dir=dx/dy/dz`)
    let mut eng3 = SceneEngine::empty();
    let rep3 = eng3.exec(
        r##"clear;
        mat diag #ffffff r=0.7 tex=graph:grad3d,dir=1/1/0,lo3=-0.4,hi3=0.4,c1=#110022,c2=#ee33ff,b=0,res=128;
        rbox slab 1.0,1.0,0.2,0.02,1 @0,0,0 m=diag;
        uv slab lscm"##,
    );
    assert!(rep3.errors.is_empty(), "grad3d dir errors: {:?}", rep3.errors);
    let rec3 = eng3.state.materials.get("diag").and_then(|m| m.texture.clone()).expect("diag recipe");
    let (_, slab_m, slab_wm) = eng3.build_all_meshes().into_iter().next().expect("slab mesh");
    let maps3 = generate_texture_maps_for_mesh(&rec3, &slab_m, &slab_wm, 128);
    let hi_vi = (0..slab_m.positions.len()).max_by(|&a, &b| (slab_m.positions[a][0] + slab_m.positions[a][1]).total_cmp(&(slab_m.positions[b][0] + slab_m.positions[b][1]))).unwrap();
    let lo_vi = (0..slab_m.positions.len()).min_by(|&a, &b| (slab_m.positions[a][0] + slab_m.positions[a][1]).total_cmp(&(slab_m.positions[b][0] + slab_m.positions[b][1]))).unwrap();
    let sample_slab = |vi: usize| -> [u8; 3] {
        let uv = slab_m.uvs[vi];
        let x = ((uv[0] - uv[0].floor()) * maps3.width as f32).floor() as usize % maps3.width as usize;
        let y = (((1.0 - uv[1]) - (1.0 - uv[1]).floor()) * maps3.height as f32).floor() as usize % maps3.height as usize;
        let i = (y * maps3.width as usize + x) * 4;
        [maps3.albedo[i], maps3.albedo[i + 1], maps3.albedo[i + 2]]
    };
    let hi_rgb = sample_slab(hi_vi);
    let lo_rgb = sample_slab(lo_vi);
    assert!(hi_rgb[0] > lo_rgb[0] + 120 && hi_rgb[2] > lo_rgb[2] + 120, "diagonal grad3d dir=1/1/0 must paint +X+Y corner bright magenta vs dark -X-Y (hi={hi_rgb:?}, lo={lo_rgb:?})");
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

#[test]
fn test_vfx_blossom_petal_particles_and_ui_screen_blend() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear; env #000000 void=1;
        vfx_blossom b5 petals=5 r=1.0 notch=0.22 cup=0.14 layers=2 c1=#ffffff c2=#ff8ae8 c3=#ff1cc8 @0,0,0;
        vfx_blossom p1 petals=1 r=0.4 notch=0.20 @1.2,0.2,0;
        emitter ep sparks @0,0,0 count=24 shape=sphere rad=0.8 size=0.14,0.06 orient=petal c1=#ffffff c2=#ff1cc8 i=2.4;
        emitter eb magic @0,0,0 count=12 shape=ring rad=0.9 size=0.18,0.08 orient=blossom c1=#ffffff c2=#ff5ce6 i=2.5;
        cam @0,0,3.2 -> 0,0,0 fov=38"##,
    );
    assert!(rep.errors.is_empty(), "vfx_blossom/petal errors: {:?}", rep.errors);
    let meshes = eng.build_all_meshes();
    let b5 = meshes.iter().find(|(o, _, _)| o.id == "b5").map(|(_, m, _)| m).expect("b5 blossom");
    assert!(b5.indices.len() >= 1000 && b5.colors.len() == b5.positions.len(), "5-petal 2-layer blossom must have rich vertex-colored mesh");
    let png = render_png(&eng, 128, 128);
    assert!(png.starts_with(b"\x89PNG") && png.len() > 1200);

    // Verify UI Maker `blend=screen` parsing & compositing
    let (spec, errs) = crate::ui_maker::build_ui_from_dsl(
        r##"canvas 256 256
        panel bg rect=0,0,256,256 bg=#000000 stroke=0
        image p1 rect=0,0,160,160 blend=screen"##,
    );
    assert!(errs.warnings.is_empty(), "ui blend dsl warnings: {:?}", errs.warnings);
    assert_eq!(spec.layers.last().map(|l| l.blend_mode.as_str()), Some("screen"));
}

#[test]
fn test_vfx_flares_all_modes_and_ink_core() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear; env #000000 void=1;
        vfx_flares fl_ring mode=ring count=18 r=1.2 h=2.0 w=0.24 core=ink c1=#ffffff c2=#ff1224 @0,0,0;
        vfx_flares fl_curt mode=curtain count=20 r=2.4 h=2.6 w=0.28 core=ink c1=#ffffff c2=#ff1224 @0,0,-1.5;
        vfx_flares fl_rad mode=radial count=24 r_in=0.15 h=1.8 w=0.22 core=bright c1=#ffffff c2=#ff1828 c3=#0a0004 @2.5,1.2,0;
        vfx_flares fl_col mode=column count=16 r=0.6 h=2.2 w=0.20 core=ink @-2.5,0,0;
        vfx_flares fl_fan mode=fan count=14 r_in=0.15 h=1.5 w=0.18 arc=150 core=bright @0,0.2,1.5;
        cam @0,1.4,6.2 -> 0,1.2,0 fov=42"##,
    );
    assert!(rep.errors.is_empty(), "vfx_flares errors: {:?}", rep.errors);
    let meshes = eng.build_all_meshes();
    let ring = meshes.iter().find(|(o, _, _)| o.id == "fl_ring").map(|(_, m, _)| m).expect("fl_ring");
    assert!(ring.indices.len() >= 1500 && ring.colors.len() == ring.positions.len());
    // Ink core must contain pure black vertices AND HDR rim vertices
    let has_black = ring.colors.iter().any(|c| c[0] < 0.01 && c[1] < 0.01 && c[2] < 0.01);
    let has_hdr_rim = ring.colors.iter().any(|c| c[0] > 1.2);
    assert!(has_black && has_hdr_rim, "ink-core vfx_flares must emit both pure-black core and HDR rim vertices");
    let png = render_png(&eng, 160, 120);
    assert!(png.starts_with(b"\x89PNG") && png.len() > 1500);
}

#[test]
fn test_ribbon_curve_closed_loop_and_directional_taper() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear; env #000000 void=1;
        ribbon_curve ring "1,0,0;0,1,0;-1,0,0;0,-1,0" w=0.30 segs=32 up=0,0,1 closed=1;
        ribbon_curve comet "-1,0,0;0,0.2,0;1,0.5,0" w=0.40 segs=24 up=0,0,1 taper=tail;
        ribbon_curve dash "-1,0,0;0,0.1,0;1,0.2,0" w=0.40 segs=24 up=0,0,1 taper=head"##,
    );
    assert!(rep.errors.is_empty(), "ribbon_curve errors: {:?}", rep.errors);
    let meshes = eng.build_all_meshes();
    let dist3 = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let ring = meshes.iter().find(|(o, _, _)| o.id == "ring").map(|(_, m, _)| m).expect("ring");
    // Periodic closed loop: seam vertices at i=0 and i=last have full width (~0.30) & alpha=1.0, zero pinch!
    let w0 = dist3(ring.positions[1], ring.positions[0]);
    let wn = dist3(ring.positions[ring.positions.len() - 1], ring.positions[ring.positions.len() - 2]);
    assert!((w0 - 0.30).abs() < 0.02 && (wn - 0.30).abs() < 0.02, "closed ribbon seam pinched: w0={w0} wn={wn}");
    assert!(ring.colors[0][3] > 0.99 && ring.colors[ring.colors.len() - 1][3] > 0.99, "closed ribbon must not fade alpha at seam");
    let comet = meshes.iter().find(|(o, _, _)| o.id == "comet").map(|(_, m, _)| m).expect("comet");
    let cw_near_head = dist3(comet.positions[5], comet.positions[4]);
    let cw_tip = dist3(comet.positions[comet.positions.len() - 1], comet.positions[comet.positions.len() - 2]);
    assert!(cw_near_head > 0.25 && cw_tip < 0.01, "taper=tail must be wide near head ({cw_near_head}) and razor tip ({cw_tip})");
    let dash = meshes.iter().find(|(o, _, _)| o.id == "dash").map(|(_, m, _)| m).expect("dash");
    let dw_tail = dist3(dash.positions[1], dash.positions[0]);
    let dw_near_head = dist3(dash.positions[dash.positions.len() - 7], dash.positions[dash.positions.len() - 8]);
    assert!(dw_tail < 0.01 && dw_near_head > 0.25, "taper=head must be razor tail ({dw_tail}) and bold head ({dw_near_head})");
}

#[test]
fn test_sweep_fluted_and_coat_leaf_shingle() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear;
        sweep col "0,0,0,1|0,1,0,1|0,2,0,1" w=1.0 h=1.0 flutes=8 flute_amp=0.16 flute_sharp=0.55 twist=60 subdiv=4;
        sphere dome 1.0 16;
        mod dome coat:shape=leaf,n=64,len=0.32,w=0.20,droop=0.35,orient=shingle,fold=0.28,nblend=0.5,ds=1,grad=ny,c1=#0a3b12,cmid=#2fa318,c2=#b8f218,keep_base=0,seed=7"##,
    );
    assert!(rep.errors.is_empty(), "DSL errors: {:?}", rep.errors);
    let meshes = eng.build_all_meshes();
    let col = meshes.iter().find(|(o, _, _)| o.id == "col").map(|(_, m, _)| m).expect("col");
    let mut min_r = f32::MAX;
    let mut max_r = 0.0f32;
    for p in &col.positions {
        if p[1] > 0.4 && p[1] < 1.6 {
            let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
            min_r = min_r.min(r);
            max_r = max_r.max(r);
        }
    }
    assert!(max_r / min_r.max(1e-4) > 1.25, "fluted sweep must create real radial ribs: min_r={min_r} max_r={max_r}");

    let dome = meshes.iter().find(|(o, _, _)| o.id == "dome").map(|(_, m, _)| m).expect("dome");
    // 64 double-sided 14-vert rounded ovate leaves = 1792 verts, 2048 tris
    assert_eq!(dome.positions.len(), 64 * 28, "expected 64 double-sided 14-vert rounded ovate leaves");
    assert_eq!(dome.indices.len() / 3, 64 * 32, "expected 32 tris per double-sided rounded ovate leaf");
    let mut top_r = 0.0f32; let mut top_n = 0u32;
    let mut bot_r = 0.0f32; let mut bot_n = 0u32;
    for (p, c) in dome.positions.iter().zip(dome.colors.iter()) {
        if p[1] > 0.55 { top_r += c[0]; top_n += 1; }
        else if p[1] < -0.55 { bot_r += c[0]; bot_n += 1; }
    }
    assert!(top_n > 0 && bot_n > 0, "leaves must cover top & bottom of dome");
    assert!(top_r / top_n as f32 > bot_r / bot_n as f32 + 0.25, "ny 3-stop gradient must brighten top chartreuse vs deep bottom");
}

#[test]
fn test_botanical_twig_cards_and_pathtrace_alpha_shadows() {
    // 1. Compound twig phyllotaxis leaf_card generates crisp alpha cutout + transparent corners
    let recipe = crate::textures::TextureRecipe::parse(
        "leaf_card:#223d10,#527d1c,c3=#9bc23c,layout=twig,sub_twigs=4,leaves=44,aspect=0.46,serrate=0.25,res=256,seed=7",
    );
    let maps = crate::textures::generate_texture_maps(&recipe);
    assert_eq!(maps.width, 256);
    let mut opaque = 0usize;
    let mut transparent = 0usize;
    for px in maps.albedo.chunks_exact(4) {
        if px[3] >= 200 { opaque += 1; } else if px[3] <= 10 { transparent += 1; }
    }
    let total = (maps.width * maps.height) as usize;
    assert!(opaque > total / 10 && opaque < total * 8 / 10, "twig leaf_card must have airy cutout silhouette: opaque={opaque}/{total}");
    assert!(transparent > total / 5, "twig leaf_card must keep crisp transparent gaps: transparent={transparent}/{total}");
    // Corner pixel (0,0) must be transparent (no border clipping)
    assert!(maps.albedo[3] < 20, "corner pixel must stay transparent");

    // 2. Parametric tree with fluted root flare, 4 levels, >240 cards, and 3D canopy AO
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r##"clear;
        tree oak @0,0,0 h=6.5 r=0.38 levels=4 splits=4 spread=48 gnarl=0.28 trunk_frac=0.30 flare=0.65 bark_bump=0.08 up_bias=0.35 crown_aspect=1.35 roots=6 cards=420 card_sz=0.58 cluster_spread=0.72 twig_align=0.55 canopy_ao=0.50 sun_tint=0.18 layout=twig sub_twigs=4 leaves=40 aspect=0.45 leaf=#233b10 leaf2=#547e1d leaf3=#96bc38 seed=19"##,
    );
    assert!(rep.errors.is_empty(), "DSL errors: {:?}", rep.errors);
    let meshes = eng.build_all_meshes();
    let trunk = meshes.iter().find(|(o, _, _)| o.id == "oak_trunk").map(|(_, m, _)| m).expect("oak_trunk");
    let canopy = meshes.iter().find(|(o, _, _)| o.id == "oak_canopy").map(|(_, m, _)| m).expect("oak_canopy");
    // Root flare must widen base radius substantially above mid-trunk radius
    let mut base_max_r = 0.0f32;
    let mut mid_max_r = 0.0f32;
    for p in &trunk.positions {
        let rr = (p[0] * p[0] + p[2] * p[2]).sqrt();
        if p[1] >= -0.03 && p[1] <= 0.15 { base_max_r = base_max_r.max(rr); }
        if p[1] >= 0.90 && p[1] <= 1.25 { mid_max_r = mid_max_r.max(rr); }
    }
    assert!(base_max_r > mid_max_r * 1.25, "root flare must widen base: base={base_max_r} mid={mid_max_r}");
    // 420 crossed double-sided cards = 420 * 2 * 18 verts = 15120 verts
    assert!(canopy.positions.len() >= 420 * 18, "high card cap (>240) must be active: verts={}", canopy.positions.len());
    // Canopy AO: upper/outer vertices must be brighter than lower/inner vertices
    let mut hi_sum = 0.0f32; let mut hi_n = 0u32;
    let mut lo_sum = 0.0f32; let mut lo_n = 0u32;
    let max_y = canopy.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    let min_y = canopy.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    for (p, c) in canopy.positions.iter().zip(canopy.colors.iter()) {
        let f = (p[1] - min_y) / (max_y - min_y).max(0.1);
        if f > 0.80 { hi_sum += c[1]; hi_n += 1; } else if f < 0.25 { lo_sum += c[1]; lo_n += 1; }
    }
    assert!(hi_n > 0 && lo_n > 0 && hi_sum / hi_n as f32 > lo_sum / lo_n as f32 + 0.12, "canopy_ao must shade lower/inner foliage darker than upper crown");

    // 3. Path tracer alpha-tested shadow rays cast real shadows from opaque leaf areas onto floor
    let mut pt_eng = SceneEngine::empty();
    let rep2 = pt_eng.exec(
        r##"clear;
        env void softbox=0;
        light sun dir @0,10,0 -> 0,0,0 c=#ffffff i=2.4;
        mat floor #b0b0b0 r=0.95 m=0.0;
        mat leaf #ffffff r=0.88 m=0.0 blend=alpha alpha_cut=0.35,0.05 tex=leaf_card:#2d6a1e,#6aa82e,layout=spiral,leaves=32,res=128,seed=3;
        box ground 8,0.1,8 @0,-0.05,0 m=floor;
        plane card 2.6,2.6 @0,2.6,0 m=leaf;
        cam @0,1.2,4.2 -> 0,0.0,0 fov=45"##,
    );
    assert!(rep2.errors.is_empty(), "pt DSL errors: {:?}", rep2.errors);
    let png = crate::pathtrace::pathtrace_png_ex(&pt_eng, 64, 64, 8, 128);
    let (w, h, rgba) = crate::ui_maker::decode_image_rgba(&png).expect("decode pathtrace png");
    assert_eq!((w, h), (64, 64));
    // Compare center floor pixel (directly under overhead leaf card shadow) vs outer edge floor pixel (sunlit)
    let center_px = ((32 * 64 + 32) * 4) as usize;
    let outer_px = ((32 * 64 + 4) * 4) as usize;
    let c_lum = rgba[center_px] as f32 + rgba[center_px + 1] as f32 + rgba[center_px + 2] as f32;
    let o_lum = rgba[outer_px] as f32 + rgba[outer_px + 1] as f32 + rgba[outer_px + 2] as f32;
    assert!(c_lum < o_lum - 30.0, "alpha-tested leaf card must cast real shadow onto floor in pathtrace: center={c_lum} outer={o_lum}");
}
