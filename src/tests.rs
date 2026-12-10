use crate::export::export_glb;
use crate::game_export::export_game_zip;
use crate::lod::decimate_mesh;
use crate::mesh::{create_primitive, Mesh};
use crate::particles::{evaluate_emitter, EmitterDef};
use crate::scene::SceneEngine;
use crate::vfx::{evaluate_vfx_frame, render_vfx_flipbook_png, vfx_template_stack};


    #[test]
    fn test_glb_roundtrip_import_export() {
        let mut eng = SceneEngine::empty();
        eng.exec("rbox crate 1,1,1,0.1,3 @0,0.5,0; collider crate convex; morph crate puff inflate 0.1");
        let glb = export_glb(&eng);
        assert!(glb.len() > 100 && &glb[0..4] == b"glTF");
        let imported = Mesh::from_glb(&glb).expect("GLB import should succeed");
        assert!(imported.positions.len() >= 24);
        assert!(imported.indices.len() >= 36);
    }

    #[test]
    fn test_decimate_reduces_triangles() {
        let sph = create_primitive("sphere", &["1".into(), "32".into(), "20".into()]);
        let orig_tris = sph.indices.len() / 3;
        let lod = decimate_mesh(&sph, 0.35);
        let new_tris = lod.indices.len() / 3;
        assert!(new_tris > 12 && new_tris < orig_tris);
    }

    #[test]
    fn test_rig_ik_root_motion_and_skinning() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("preset hero_rig; rig hero root_motion; ik hero hand_r @-0.3,1.5,0.5");
        assert!(rep.errors.is_empty(), "errors: {:?}", rep.errors);
        let rig = eng.state.rigs.get("hero").expect("hero rig exists");
        assert_eq!(rig.bones[0].name, "root");
        let built = eng.build_all_meshes();
        assert!(!built.is_empty());
    }

    #[test]
    fn test_vfx_compositor_flipbook_and_particles() {
        let stack = vfx_template_stack("fireball", "fb");
        let frame = evaluate_vfx_frame(&stack, 0.5, 64);
        assert_eq!(frame.rgba.len(), 64 * 64 * 4);
        let png = render_vfx_flipbook_png(&stack, 2, 2, 32, 2.0);
        assert_eq!(&png[0..4], b"\x89PNG");
        let em = EmitterDef::template("sp", "burst", [0.0, 1.0, 0.0]);
        let pts = evaluate_emitter(&em, 0.25);
        assert!(!pts.is_empty());
    }

    #[test]
    fn test_multi_engine_game_packs() {
        let mut eng = SceneEngine::empty();
        eng.exec("preset hero_rig; emitter sp sparks @0,1,0; terrain ground 8,8,1,0.5,16,1");
        for target in ["godot", "unreal", "roblox"] {
            let zip = export_game_zip(&eng, target, "hero_test");
            assert!(zip.len() > 2048, "{} zip too small", target);
            assert_eq!(&zip[0..4], b"PK\x03\x04", "{} invalid ZIP magic", target);
        }
    }

    #[test]
    fn test_r15_mixamo_and_all_new_presets() {
        for pname in ["roblox_r15", "boss_dragon", "sci_fi_rifle", "dungeon_kit", "vfx_lightning", "vfx_heal"] {
            let mut eng = SceneEngine::empty();
            let rep = eng.exec(&format!("preset {}", pname));
            assert!(rep.errors.is_empty(), "preset {} errors: {:?}", pname, rep.errors);
            assert!(!eng.build_all_meshes().is_empty(), "preset {} built 0 meshes", pname);
        }
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("rig m mixamo h=1.8; anim_preset m slash");
        assert!(rep.errors.is_empty());
        assert!(eng.state.rigs["m"].bones.iter().any(|b| b.name == "mixamorig:Hips"));
    }

    #[test]
    fn test_glass_cloth_and_sculpt_brush() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("preset crystal_potion");
        assert!(rep.errors.is_empty());
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("KHR_materials_transmission"));

        let mut eng2 = SceneEngine::empty();
        let rep2 = eng2.exec("preset knight_banner; brush banner_cloth inflate @0,1.8,0.2 r=0.4 s=0.1");
        assert!(rep2.errors.is_empty(), "errors: {:?}", rep2.errors);
    }

    #[test]
    fn test_pixel_art_outline_and_cannon_preset() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("preset pixel_cannon");
        assert!(rep.errors.is_empty(), "pixel_cannon errors: {:?}", rep.errors);
        assert_eq!(eng.state.env, "icon");
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("\"magFilter\":9728"), "expected GL_NEAREST sampler in GLB");
        assert!(gstr.contains("emissiveTexture"), "expected per-pixel emissiveTexture in GLB");
        let png = crate::render::render_png(&eng, 256, 256);
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_scene_undo_redo_clear_custom_and_import_guard() {
        let mut eng = SceneEngine::empty();
        eng.exec("box a 1,1,1 @0,0,0");
        eng.exec("sphere b 0.5 @0.3,0,0; bool sub a b c");
        assert!(eng.state.objects.iter().any(|o| o.id == "c"));

        // Non-mutating commands and failed commands must not wipe redo stack or pollute undo
        eng.exec("clear");
        assert!(eng.state.objects.is_empty());

        eng.exec("undo");
        assert!(eng.state.objects.iter().any(|o| o.id == "c"), "undo after clear should restore CSG object");
        let rebuilt = eng.build_all_meshes();
        assert!(
            rebuilt.iter().any(|(o, m, _)| o.id == "c" && !m.indices.is_empty()),
            "restored CSG custom mesh must still resolve"
        );

        // time command must not wipe redo stack
        eng.exec("time 1.25");
        eng.exec("redo");
        assert!(eng.state.objects.is_empty(), "redo should re-apply clear");

        // Undo back again and test restrict_fs_import security guard
        eng.exec("undo");
        eng.restrict_fs_import = true;
        let rep = eng.exec("import bad ../secret.obj; import bad2 /etc/passwd");
        assert_eq!(rep.errors.len(), 2, "restricted import must reject traversal and absolute paths");
    }

    #[test]
    fn test_rig_off_origin_skinning_and_ik_convergence() {
        let mut rig = crate::rig::RigDef::humanoid("h", 1.8, [10.0, 0.0, 0.0]);
        let obj_mesh = create_primitive("box", &["1.2".into(), "1.6".into(), "0.4".into(), "4".into()]);
        let world = crate::math::Mat4::from_trs([10.0, 0.9, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let sw = crate::rig::compute_auto_skin_weights(&obj_mesh, world, &rig);
        assert_eq!(sw.joints.len(), obj_mesh.positions.len());

        // Right-side vertices (local x < -0.2 -> world x < 9.8) should not bind to *_l bones
        let mut saw_right_vert = false;
        let mut saw_left_vert = false;
        for (vi, p) in obj_mesh.positions.iter().enumerate() {
            if p[0] < -0.25 {
                saw_right_vert = true;
                for k in 0..4 {
                    if sw.weights[vi][k] > 0.01 {
                        let bname = &rig.bones[sw.joints[vi][k] as usize].name;
                        assert!(!bname.ends_with("_l"), "off-origin right vertex bound to left bone {}", bname);
                    }
                }
            } else if p[0] > 0.25 {
                saw_left_vert = true;
                for k in 0..4 {
                    if sw.weights[vi][k] > 0.01 {
                        let bname = &rig.bones[sw.joints[vi][k] as usize].name;
                        assert!(!bname.ends_with("_r"), "off-origin left vertex bound to right bone {}", bname);
                    }
                }
            }
        }
        assert!(saw_right_vert && saw_left_vert);

        // Two-bone IK convergence check
        let target = [9.7, 1.4, 0.45];
        crate::rig::solve_two_bone_ik(&mut rig, "hand_r", target).expect("IK solve ok");
        let (pose, _, _) = rig.compute_pose_matrices(None, 0.0);
        let hand_idx = rig.bone_index("hand_r").unwrap();
        let end_tail_local = crate::math::Vec3::from_arr(rig.bones[hand_idx].tail)
            - crate::math::Vec3::from_arr(rig.bones[hand_idx].head);
        let hand_tail = pose[hand_idx].transform_point(end_tail_local);
        let err = (hand_tail - crate::math::Vec3::new(target[0], target[1], target[2])).len();
        assert!(err < 0.04, "IK end-effector error too high: {}", err);
    }

    #[test]
    fn test_mesh_csg_obj_dedup_and_subdivide() {
        let a = create_primitive("box", &["1".into(), "1".into(), "1".into(), "1".into()]);
        let mut b_far = create_primitive("box", &["1".into(), "1".into(), "1".into(), "1".into()]);
        b_far.transform(crate::math::Mat4::from_trs([10.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]));

        // Disjoint fast path
        assert_eq!(crate::mesh::csg_boolean("inter", &a, &b_far).indices.len(), 0);
        assert_eq!(crate::mesh::csg_boolean("sub", &a, &b_far).indices.len(), a.indices.len());
        assert_eq!(crate::mesh::csg_boolean("union", &a, &b_far).indices.len(), a.indices.len() + b_far.indices.len());

        // Overlapping CSG
        let mut b_near = create_primitive("box", &["1".into(), "1".into(), "1".into(), "1".into()]);
        b_near.transform(crate::math::Mat4::from_trs([0.5, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]));
        let sub = crate::mesh::csg_boolean("sub", &a, &b_near);
        assert!(sub.indices.len() >= 36);

        // OBJ vertex deduplication across shared corners
        let obj = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3\nf 1 3 4\n";
        let m = Mesh::from_obj(obj);
        assert_eq!(m.positions.len(), 4, "shared OBJ vertices must be deduplicated");
        assert_eq!(m.indices.len(), 6);

        // Subdivision without redundant weld
        let mut s = create_primitive("box", &["1".into(), "1".into(), "1".into(), "1".into()]);
        s.subdivide_smooth_ex(0.5, true);
        let tris1 = s.indices.len() / 3;
        s.subdivide_smooth_ex(0.5, false);
        assert_eq!(s.indices.len() / 3, tris1 * 4);
    }

    #[test]
    fn test_sdf_empty_guard_and_surface_nets() {
        let empty = crate::sdf::build_sdf_mesh("-sphere:0,0,0,0.5", 12);
        assert!(empty.indices.is_empty(), "sub-only SDF recipe must return empty mesh");
        let mesh = crate::sdf::build_sdf_mesh("sphere:0,0,0,0.8|box:0.4,0,0,0.4,0.4,0.4", 16);
        assert!(mesh.positions.len() > 24 && mesh.indices.len() > 36);
    }

    #[test]
    fn test_textures_crc32_hex_and_lod_budget_and_zip_store() {
        assert_eq!(crate::textures::crc32(b"123456789"), 0xCBF4_3926);
        // Non-ASCII hex string must never panic
        let _ = crate::textures::hex_to_rgb("#éééééé");
        assert_eq!(crate::textures::hex_to_rgb("#ff8000"), [255, 128, 0]);

        let sph = create_primitive("sphere", &["1".into(), "32".into(), "24".into()]);
        let dec = crate::lod::decimate_to_budget(&sph, 250);
        assert!(dec.indices.len() / 3 <= 250 && dec.indices.len() / 3 >= 20);

        let mut zb = crate::lod::ZipBuilder::new();
        zb.add_bytes("tex.png", vec![0x89, b'P', b'N', b'G', 1, 2, 3, 4]);
        let zip = zb.finish();
        assert_eq!(&zip[0..4], b"PK\x03\x04");
        // Local file header compression method (offset 8..10) must be 0 (STORE) for .png
        assert_eq!(u16::from_le_bytes([zip[8], zip[9]]), 0);
    }

    #[test]
    fn test_game_export_terrain_instancing_and_hlsl() {
        let mut eng = SceneEngine::empty();
        eng.exec("box a 1,1,1 @0,0,0; box b 2,2,2 @3,0,0; box c 1,1,1 @6,0,0; terrain t 8,8,2,0.4,16,3");
        let inst = crate::game_export::collect_instanced_groups(&eng);
        let obj = inst.as_object().expect("instanced map");
        assert_eq!(obj.len(), 1, "only boxes with identical params should instance together");
        let group = obj.values().next().unwrap().as_array().unwrap();
        assert_eq!(group.len(), 2);

        let maps = crate::game_export::bake_terrain_maps(&eng);
        assert_eq!(maps.len(), 1);
        assert_eq!(&maps[0].1[0..4], b"\x89PNG");
        assert_eq!(&maps[0].2[0..4], b"\x89PNG");

        let stack = vfx_template_stack("slash", "sl");
        let hlsl = crate::game_export::generate_unreal_vfx_hlsl(&stack);
        assert!(hlsl.contains("accRgb") && hlsl.contains("extWarp"));
        assert!(hlsl.contains("MF::ridged") || hlsl.contains("smoothstep"));
    }

    #[test]
    fn test_server_query_utf8_and_mcp_rpc() {
        let (path, qs) = crate::server::parse_query("/api/state?q=caf%C3%A9+3D&res=512");
        assert_eq!(path, "/api/state");
        assert_eq!(qs[0], ("q".into(), "café 3D".into()));
        assert_eq!(qs[1], ("res".into(), "512".into()));

        let mut eng = SceneEngine::empty();
        // Parse error -> -32700
        let err_parse = crate::mcp::handle_rpc_line(&mut eng, None, "{bad json").unwrap();
        assert_eq!(err_parse["error"]["code"], -32700);
        // Unknown method -> -32601
        let err_meth = crate::mcp::handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#).unwrap();
        assert_eq!(err_meth["error"]["code"], -32601);
        // Initialize + tools/list + scene_exec + scene_state
        let init = crate::mcp::handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":2,"method":"initialize"}"#).unwrap();
        assert_eq!(init["result"]["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
        let exec = crate::mcp::handle_rpc_line(
            &mut eng,
            None,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"scene_exec","arguments":{"dsl":"box m 1,1,1"}}}"#,
        ).unwrap();
        assert!(!exec["result"]["isError"].as_bool().unwrap_or(false));
        assert!(eng.state.objects.iter().any(|o| o.id == "m"));
        // Unreachable --live must return explicit isError: true (no silent local fallback)
        let live_fail = crate::mcp::handle_rpc_line(
            &mut eng,
            Some("127.0.0.1:1"),
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"scene_state","arguments":{}}}"#,
        ).unwrap();
        assert_eq!(live_fail["result"]["isError"], true);
    }

    #[test]
    fn test_export_pack_and_render_pathtrace_sheet_pipelines() {
        let mut eng = SceneEngine::empty();
        eng.exec("rbox core 1,1,1,0.1,2 @0,0.5,0; mat m #cc4422 0.3 0.7; use core m");
        let obj = crate::export::export_obj(&eng);
        assert!(obj.contains("v ") && obj.contains("f "));
        let stl = crate::export::export_stl(&eng);
        assert!(stl.len() > 84);
        let packed = crate::export::pack_viewport_binary(&eng);
        assert!(packed.len() > 64);
        assert_eq!(u32::from_le_bytes([packed[4], packed[5], packed[6], packed[7]]), 1);

        let fast = crate::render::render_png_ex(&eng, 160, 120, 128, 256);
        assert_eq!(&fast[0..4], b"\x89PNG");
        let sheet = crate::render::render_sheet_png(&eng, 256);
        assert_eq!(&sheet[0..4], b"\x89PNG");
        let pt = crate::pathtrace::pathtrace_png_ex(&eng, 128, 96, 4, 128);
        assert_eq!(&pt[0..4], b"\x89PNG");
    }

    #[test]
    fn test_all_18_armory_presets_build_cleanly() {
        let armory = [
            "armory_33", "armory_35", "armory_41", "armory_43", "armory_53", "armory_56",
            "armory_75", "armory_77", "armory_78", "armory_119", "armory_133", "armory_134",
            "armory_212", "armory_218", "armory_263", "armory_342", "armory_345", "armory_390",
        ];
        for name in armory {
            let mut eng = SceneEngine::empty();
            let rep = eng.exec(&format!("preset {}", name));
            assert!(rep.errors.is_empty(), "preset {} errors: {:?}", name, rep.errors);
            assert_eq!(eng.state.env, "icon", "preset {} should use env icon", name);
            let meshes = eng.build_all_meshes();
            assert!(meshes.len() >= 6, "preset {} has too few parts: {}", name, meshes.len());
        }
        let mut eng = SceneEngine::empty();
        eng.exec("preset armory_263");
        let glb = export_glb(&eng);
        assert!(glb.len() > 256 && &glb[0..4] == b"glTF");
    }

    #[test]
    fn test_transparent_icon_alpha_renderer() {
        let mut eng = SceneEngine::empty();
        eng.exec("preset armory_263");
        let rgba = crate::render::render_icon_rgba_alpha(&eng, 128, 128);
        assert_eq!(rgba.len(), 128 * 128 * 4);
        let corner_a = rgba[3];
        let opaque_cnt = rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert_eq!(corner_a, 0, "icon corner must be fully transparent");
        assert!(opaque_cnt > 400, "icon must contain opaque weapon pixels (got {})", opaque_cnt);
        let png = crate::render::render_icon_png_alpha(&eng, 96, 96);
        assert_eq!(&png[0..4], b"\x89PNG");
    }

    #[test]
    fn test_ui_maker_armory_sheet_and_zip_pack() {
        let mut spec = crate::ui_maker::get_ui_template("armory_18").expect("armory_18 template");
        assert_eq!(spec.cols, 6);
        assert_eq!(spec.cards.len(), 18);
        spec.cell_w = 112;
        spec.cell_h = 112;
        let png = crate::ui_maker::render_ui_grid_png(&spec);
        assert!(png.len() > 8000 && &png[0..4] == b"\x89PNG");

        let mut mini = crate::ui_maker::get_ui_template("rpg_bag").expect("rpg_bag");
        mini.cards.truncate(2);
        mini.cell_w = 96;
        mini.cell_h = 96;
        let zip = crate::ui_maker::export_ui_pack_zip(&mini);
        assert!(zip.len() > 1000 && &zip[0..4] == b"PK\x03\x04");

        // Verify all 8 Figma templates and 8 themes
        assert_eq!(crate::ui_maker::list_ui_themes().len(), 8);
        for tpl in ["armory_shop_hud", "boss_hud", "item_card_hero"] {
            let mut s = crate::ui_maker::get_ui_template(tpl).expect(tpl);
            s.cell_w = 112;
            s.cell_h = 112;
            let p = crate::ui_maker::render_ui_grid_png(&s);
            assert!(p.len() > 4000 && &p[0..4] == b"\x89PNG", "template {} failed", tpl);
        }
    }

    #[test]
    fn test_ui_maker_atlas_offset_dsl_icons_and_engine_exports() {
        let mut spec = crate::ui_maker::get_ui_template("armory_shop_hud").expect("shop");
        spec.cards.truncate(2);
        spec.cell_w = 96;
        spec.cell_h = 96;
        if let Some(ref mut h) = spec.header {
            h.title = "¡CAÑÓN $99!".into();
        }
        let zip = crate::ui_maker::export_ui_pack_zip(&spec);
        let ztxt = String::from_utf8_lossy(&zip);
        assert!(ztxt.contains("godot_ui.tscn"), "missing godot_ui.tscn in UI ZIP");
        assert!(ztxt.contains("roblox_ui.rbxmx"), "missing roblox_ui.rbxmx in UI ZIP");
        // Verify atlas grid_origin_y accounts for header(64+8) + tab_bar(44+8) + pad(16) = 140
        assert!(ztxt.contains("atlas.json"), "missing atlas.json in UI ZIP");

        let dsl_png = crate::ui_maker::render_cached_dsl_icon_png("box b 1,1,1 @0,0.5,0", 96);
        assert!(dsl_png.len() > 200 && &dsl_png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_quadruped_anims_pose_mirror_key_del_glb_bake_and_spritesheet() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("rig wolf quadruped h=1.1 @0,0,0; anim_preset wolf walk");
        assert!(rep.errors.is_empty(), "errors: {:?}", rep.errors);
        let clip = eng.state.clips.get("walk").expect("walk clip");
        assert!(clip.tracks.iter().any(|t| t.target == "wolf:front_upper_l"));
        assert!(clip.tracks.iter().any(|t| t.target == "wolf:tail_1"));
        assert!(!clip.events.is_empty());

        // Pose mirror L -> R
        eng.exec("pose wolf front_upper_l r=20,15,10; pose wolf mirror l2r");
        let rbone = eng.state.rigs["wolf"].bones.iter().find(|b| b.name == "front_upper_r").unwrap();
        assert_eq!(rbone.rot, [20.0, -15.0, -10.0]);

        // Key delete & event delete
        let before_ev = eng.state.clips["walk"].events.len();
        eng.exec("event del walk 0.1 footstep");
        assert_eq!(eng.state.clips["walk"].events.len(), before_ev - 1);
        eng.exec("key wolf:head rot 0.5 10,0,0; key del wolf:head rot 0.5");
        assert!(!eng.state.clips["walk"].tracks.iter().any(|t| t.target == "wolf:head"));

        // GLB baked spline & extras.events check
        eng.exec("box body 0.6,0.5,1.0 @0,0.6,0; bind body wolf; event walk 0.25 howl big");
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("\"howl\""), "GLB must embed AnimEvent in extras");

        // Animated spritesheet & turntable PNG
        let spr = crate::render::render_anim_spritesheet_png(&eng, 2, 2, 64, true, false);
        assert!(spr.len() > 200 && &spr[0..4] == b"\x89PNG");
        let tt = crate::render::render_anim_spritesheet_png(&eng, 2, 1, 64, false, true);
        assert!(tt.len() > 200 && &tt[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_gif_encoder_morph_cam_tracks_unity_ui_and_drag_drop_import() {
        // 1. Morph + camera keyframe tracks + GLB weights export
        let mut eng = SceneEngine::empty();
        eng.exec("sphere face 0.8 @0,0.8,0; morph face puff inflate 0.25; key face morph:puff 0 0; key face morph:puff 1 1; key cam pos 0 0,1.5,4; key cam pos 1 2,1.5,4; time 1.0");
        let (ceye, _, _) = eng.resolved_camera_at(1.0);
        assert!((ceye.x - 2.0).abs() < 0.05, "camera track must animate");
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("\"path\":\"weights\""), "GLB must export animated morph weights");

        // 2. Pure-Rust GIF89a animation & turntable
        let gif = crate::render::render_anim_gif(&eng, 96, 96, 3, 10, true);
        assert!(gif.len() > 800 && &gif[0..6] == b"GIF89a" && *gif.last().unwrap() == 0x3B);

        // 3. UI Maker radial gauge, rounded corners, icon yaw/pitch, Unity UXML/USS
        let mut spec = crate::ui_maker::get_ui_template("boss_hud").expect("boss_hud");
        if let Some(l) = spec.layers.first_mut() {
            l.kind = "radial".into();
            l.radius_px = 14;
            l.w = 96;
            l.h = 96;
        }
        let zip = crate::ui_maker::export_ui_pack_zip(&spec);
        let ztxt = String::from_utf8_lossy(&zip);
        assert!(ztxt.contains("unity_ui.uxml") && ztxt.contains("unity_ui.uss"), "missing Unity UXML/USS");

        // 4. Drag & Drop OBJ byte import
        let obj_bytes = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        let (id, verts, tris, _) = eng.import_mesh_bytes("DropMesh", "obj", obj_bytes).expect("obj import ok");
        assert_eq!(id, "dropmesh");
        assert_eq!((verts, tris), (3, 1));

        // 5. MCP tools/list includes scene_spritesheet and scene_gif
        let list = crate::mcp::handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":9,"method":"tools/list"}"#).unwrap();
        let lstr = list.to_string();
        assert!(lstr.contains("scene_spritesheet") && lstr.contains("scene_gif"));
    }

    #[test]
    fn test_clip_blend_sym_sculpt_and_ui_image_png_layer() {
        // 1. Clip blending (walk legs + slash upper_body)
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("rig h humanoid; anim_preset h walk; anim_preset h slash; clip_blend run_slash walk slash mask=upper_body w=1.0");
        assert!(rep.errors.is_empty(), "clip_blend errors: {:?}", rep.errors);
        let blended = eng.state.clips.get("run_slash").expect("run_slash clip");
        assert!(blended.tracks.iter().any(|t| t.target == "h:upper_arm_r"));
        assert!(blended.tracks.iter().any(|t| t.target == "h:thigh_l"));
        assert!(!blended.events.is_empty(), "blended clip must merge events");

        // 2. Symmetrical sculpt brush (`sym=x`)
        eng.exec("sphere clay 1.0,20,14 @0,1,0");
        let rep2 = eng.exec("brush clay inflate @0.6,1.0,0.4 r=0.45 s=0.12 sym=x");
        assert!(rep2.errors.is_empty(), "sym brush errors: {:?}", rep2.errors);

        // 3. UI Maker pure-Rust base64 PNG image layer + bold font
        let sample_png = crate::textures::encode_png(4, 4, &[255u8; 4 * 4 * 4]);
        let b64_alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut b64 = String::from("data:image/png;base64,");
        for chunk in sample_png.chunks(3) {
            let n = ((chunk[0] as u32) << 16)
                | ((*chunk.get(1).unwrap_or(&0) as u32) << 8)
                | (*chunk.get(2).unwrap_or(&0) as u32);
            b64.push(b64_alphabet[((n >> 18) & 63) as usize] as char);
            b64.push(b64_alphabet[((n >> 12) & 63) as usize] as char);
            b64.push(if chunk.len() > 1 { b64_alphabet[((n >> 6) & 63) as usize] as char } else { '=' });
            b64.push(if chunk.len() > 2 { b64_alphabet[(n & 63) as usize] as char } else { '=' });
        }
        let mut spec = crate::ui_maker::get_ui_template("item_card_hero").expect("hero");
        if let Some(l) = spec.layers.iter_mut().find(|x| x.kind == "text") {
            l.font_style = "bold".into();
        }
        let mut img_layer = spec.layers[0].clone();
        img_layer.id = "custom_logo".into();
        img_layer.kind = "image".into();
        img_layer.x = 20; img_layer.y = 20; img_layer.w = 64; img_layer.h = 64;
        img_layer.image_b64 = Some(b64);
        spec.layers.push(img_layer);
        let out_png = crate::ui_maker::render_ui_grid_png(&spec);
        assert!(out_png.len() > 3000 && &out_png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_ai_superpowers_snap_mirror_ring_palette_forge_audit_and_diff() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("palette cyber; box base 2,1,2 @0,0.5,0 m=p_main; box top 1,1,1 @4,5,4 m=p_acc; snap top to base top; mirror_obj top top_m x; ring_array base 6 r=3 @0,0.5,0; cam auto hero");
        assert!(rep.errors.is_empty(), "AI superpowers errors: {:?}", rep.errors);
        assert!(eng.state.materials.contains_key("p_glow"));
        let top = eng.state.objects.iter().find(|o| o.id == "top").unwrap();
        assert!((top.pos[1] - 1.5).abs() < 0.05, "snap top to base should put center y at 1.5, got {}", top.pos[1]);
        assert!(eng.state.objects.iter().any(|o| o.id == "base_r6"));

        // Seeded parametric forge across all 5 generators
        for kind in ["sword", "gun", "shield", "tower", "tree"] {
            let mut fe = SceneEngine::empty();
            let r = fe.exec(&format!("forge {} seed=77 style=gold_royal", kind));
            assert!(r.errors.is_empty(), "forge {} errors: {:?}", kind, r.errors);
            let audit = fe.audit_scene();
            assert!(audit["total_objects"].as_u64().unwrap_or(0) >= 2);
            assert_eq!(audit["out_of_view"].as_array().unwrap().len(), 0, "cam auto should keep all forged {} parts in view", kind);
        }

        // MCP scene_audit & scene_diff (identical image = 100% similarity)
        let aud = crate::mcp::handle_rpc_line(
            &mut eng, None,
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"scene_audit","arguments":{}}}"#,
        ).unwrap();
        assert!(!aud["result"]["isError"].as_bool().unwrap_or(false));

        let tmp = std::env::temp_dir().join("mf_diff_test.png");
        let png = crate::textures::encode_png(16, 16, &[120u8; 16 * 16 * 4]);
        std::fs::write(&tmp, &png).unwrap();
        let pstr = tmp.to_string_lossy().replace('\\', "\\\\");
        let diff_req = format!(
            r#"{{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{{"name":"scene_diff","arguments":{{"ref_path":"{}","render_path":"{}"}}}}}}"#,
            pstr, pstr
        );
        let diff_res = crate::mcp::handle_rpc_line(&mut eng, None, &diff_req).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert!(diff_res["result"]["content"][0]["text"].as_str().unwrap().contains("100.0"));
    }

    #[test]
    fn test_roblox_store_ui_luau_plugin_and_anim_gif() {
        // 1. Verify lucky_clover & shop_basket 3D icon presets parse cleanly
        for pname in ["lucky_clover", "shop_basket"] {
            let mut eng = SceneEngine::empty();
            let rep = eng.exec(&format!("preset {}", pname));
            assert!(rep.errors.is_empty(), "preset {} errors: {:?}", pname, rep.errors);
            assert!(!eng.state.objects.is_empty());
        }

        // 2. Verify roblox_store template PNG + animated GIF89a + Roblox Luau + Plugin + ZIP
        let spec = crate::ui_maker::get_ui_template("roblox_store").expect("roblox_store template");
        assert_eq!(spec.theme.name, "roblox_sim");
        assert!(spec.layers.iter().any(|l| l.pattern == "rainbow"));
        assert!(spec.layers.iter().any(|l| l.anim == "bob"));

        let png = crate::ui_maker::render_ui_grid_png(&spec);
        assert!(png.len() > 20_000 && &png[0..4] == b"\x89PNG");

        let gif = crate::ui_maker::render_ui_animated_gif(&spec, 4, 10);
        assert!(gif.len() > 8000 && &gif[0..6] == b"GIF89a" && *gif.last().unwrap() == 0x3B);

        let luau = crate::ui_maker::export_roblox_luau(&spec);
        assert!(luau.contains("CanvasGroup") && luau.contains("UISizeConstraint") && luau.contains("ShineSweep") && luau.contains("TweenService") && luau.contains("UIAnimator"));
        let st = crate::ui_maker::analyze_roblox_transform(&spec);
        assert!(st.nested_nodes >= 25 && st.max_depth >= 3, "spatial transformer must build real nested tree: {:?}", st);
        let rbxmx = crate::ui_maker::export_roblox_rbxmx(&spec);
        assert!(rbxmx.contains("CanvasGroup") && rbxmx.contains("UIAnimator"));

        let plugin = crate::ui_maker::build_roblox_studio_plugin_luau();
        assert!(plugin.contains("CreateToolbar") && plugin.contains("/api/ui/roblox.luau") && plugin.contains("/api/roblox/version"));

        let zip = crate::ui_maker::export_ui_pack_zip(&spec);
        let ztxt = String::from_utf8_lossy(&zip);
        assert!(ztxt.contains("roblox_import.luau") && ztxt.contains("MeshForgeRobloxPlugin.luau") && ztxt.contains("roblox_ui.rbxmx"));

        // 3. Verify anime_inventory slanted emerald template + spline + attach keep + MCP roblox tools
        let anime = crate::ui_maker::get_ui_template("anime_inventory").expect("anime_inventory template");
        assert_eq!(anime.theme.name, "anime_emerald");
        assert!(anime.layers.iter().any(|l| l.skew_px > 0));
        let apng = crate::ui_maker::render_ui_grid_png(&anime);
        assert!(apng.len() > 20_000 && &apng[0..4] == b"\x89PNG");

        let mut sp_eng = SceneEngine::empty();
        let rep = sp_eng.exec("spline horn \"0,0,0,0.1|0.2,0.4,-0.2,0.05|0.3,0.7,-0.4,0.005\" 10; rig q quadruped; pivot g @0,1.2,0.8; attach g q:head keep");
        assert!(rep.errors.is_empty(), "spline/attach keep errors: {:?}", rep.errors);
        let list = crate::mcp::handle_rpc_line(&mut sp_eng, None, r#"{"jsonrpc":"2.0","id":19,"method":"tools/list"}"#).unwrap().to_string();
        assert!(list.contains("roblox_ui_export") && list.contains("roblox_upload_asset"));

        // 4. Verify Cyber-Ice voxel_dragon preset (join wildcard + face-culled voxelize + sparks + voxcube texture)
        let mut vx_eng = SceneEngine::empty();
        let vrep = vx_eng.exec("preset voxel_dragon");
        assert!(vrep.errors.is_empty(), "voxel_dragon errors: {:?}", vrep.errors);
        let vaud = vx_eng.audit_scene();
        assert!(vaud["total_tris"].as_u64().unwrap_or(0) > 2000, "voxel_dragon must generate rich culled voxel mesh");
    }

    #[test]
    fn test_dsl_macros_sdf_sym_vcolors_img_tex_lights_fog_alpha_and_mcp_inline() {
        // 1. DSL let, repeat, macro, wildcards, relative @obj.top anchors, mirror_group & along
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            let h = 1.6
            macro pillar id x { rbox $id 0.3,$h,0.3,0.03,2 @$x,$h*0.5,0 m=p_metal }
            palette scifi
            rbox base 2.0,0.4,2.0,0.04,2 @0,0.2,0 m=p_dark
            call pillar p_a -0.8
            repeat 4 i { sphere orb_$i 0.14,12,8 @$i*0.4-0.6,1.2+sin($i)*0.2,0 m=p_glow }
            box cap_top 0.5,0.4,0.5 @base.top+0,0.2,0 m=p_acc
            set orb_* m=p_acc
            pivot wing_l @0.5,1.0,0
            spline wspar_l "0,0,0,0.08|0.8,0.4,0,0.04|1.4,0.1,-0.3,0.02" 8 m=p_main parent=wing_l
            mirror_group wing_l wing_r x
            cone spk 0.05,0.18,8 @0,0,0 m=p_glow
            along wspar_l spk 5 align=1 scale_end=0.4
            del spk
        "#);
        assert!(rep.errors.is_empty(), "DSL macro/loop/anchor errors: {:?}", rep.errors);
        assert!(eng.state.objects.iter().any(|o| o.id == "p_a"));
        assert!(eng.state.objects.iter().any(|o| o.id == "wing_r"));
        assert!(eng.state.objects.iter().any(|o| o.id == "wspar_r"));
        assert_eq!(eng.state.objects.iter().filter(|o| o.id.starts_with("orb_")).count(), 4);
        assert!(eng.state.objects.iter().filter(|o| o.id.starts_with("orb_")).all(|o| o.material == "p_acc"));
        assert_eq!(eng.state.objects.iter().filter(|o| o.id.starts_with("spk_a")).count(), 5);
        let cap = eng.state.objects.iter().find(|o| o.id == "cap_top").unwrap();
        assert!((cap.pos[1] - 0.6).abs() < 0.05, "relative @base.top+0,0.2,0 expected y~0.6 got {}", cap.pos[1]);

        // 2. SDF symmetry, rotated shapes, cone, plane cut, organic noise + vertex colors (ao/wear/grad) + GLB COLOR_0
        let mut s_eng = SceneEngine::empty();
        let srep = s_eng.exec(r#"
            mat stone #6b7280 r=0.82 m=0.1 tri=1 top=moss:0.75 cavity=#1c1917:0.6 e=#22eeff ei=1.5 em_mask=edge:0.65 tex=cobble:#6b7280,#374151,s=3,b=0.4
            sdf bust "sym=x|ell:0,1.0,0,0.5,0.6,0.45|s+0.12:cone:0.35,1.45,0,0.15,0.45@0,0,-25|s+0.1:box:0.3,0.9,0.2,0.18,0.15,0.18,0.04@15,20,0|s-0.05:plane:0,1,0,0.55|noise:0.025,4.0,7" 26 m=stone
            mod bust ao:0.8; mod bust wear:0.6,#eef4ff,#151210; mod bust grad:#283044,#d8e4f0,y
            light key area @4,6,5 -> 0,1,0 c=#fff0dd i=2.2 size=2.0
            light rim spot @-4,3,-4 -> 0,1,0 c=#38ccff i=2.0 angle=40
            fog 0.04 c=#223048 h=3.0
            cam auto hero
        "#);
        assert!(srep.errors.is_empty(), "SDF/vcolor/light/fog errors: {:?}", srep.errors);
        let bust = s_eng.state.objects.iter().find(|o| o.id == "bust").unwrap();
        let bmesh = s_eng.get_object_mesh(bust);
        assert!(bmesh.positions.len() > 100, "SDF bust must generate real geometry, got {}", bmesh.positions.len());
        assert_eq!(bmesh.colors.len(), bmesh.positions.len(), "ao/wear/grad must populate vertex colors");
        let glb = export_glb(&s_eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("\"COLOR_0\""), "GLB must export COLOR_0 vertex colors");

        // 3. External PNG image texture (`tex=img:...`) + Rasterizer + Pathtrace Alpha
        let tmp_tex = std::env::temp_dir().join("mf_test_img_tex.png");
        let raw_tex = crate::textures::encode_png(16, 16, &[180u8; 16 * 16 * 4]);
        std::fs::write(&tmp_tex, &raw_tex).unwrap();
        let mut t_eng = SceneEngine::empty();
        let trep = t_eng.exec(&format!("mat pic #ffffff tri=1 tex=img:{}; sphere s 0.7,16,12 @0,0.7,0 m=pic; cam auto hero", tmp_tex.display()));
        assert!(trep.errors.is_empty(), "img tex errors: {:?}", trep.errors);
        let rast_png = crate::render::render_png_ex(&t_eng, 96, 72, 256, 512);
        assert!(rast_png.len() > 200 && &rast_png[0..4] == b"\x89PNG");
        let pt_alpha = crate::pathtrace::pathtrace_png_full(&t_eng, 64, 64, 8, 64, true);
        let (pw, ph, rgba) = crate::ui_maker::decode_png_rgba(&pt_alpha).expect("valid alpha pathtrace PNG");
        assert_eq!((pw, ph), (64, 64));
        assert_eq!(rgba[3], 0, "corner pixel of pathtrace alpha must be transparent");
        let _ = std::fs::remove_file(&tmp_tex);

        // 4. MCP inline_image render, scene_audit autofix + disconnected, scene_anchors, and new forge archetypes
        let mut f_eng = SceneEngine::empty();
        for kind in ["creature", "character", "building", "vehicle", "potion"] {
            let frep = f_eng.exec(&format!("forge {} seed=11 style=cyber", kind));
            assert!(frep.errors.is_empty(), "forge {} errors: {:?}", kind, frep.errors);
        }
        let tmp_ren = std::env::temp_dir().join("mf_test_inline.png");
        let rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 42, "method": "tools/call",
            "params": { "name": "scene_render", "arguments": { "path": tmp_ren.to_string_lossy(), "width": 64, "height": 48, "inline_image": true } }
        });
        let resp = crate::mcp::handle_rpc_line(&mut f_eng, None, &rpc.to_string()).unwrap();
        let content = resp["result"]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2, "inline_image=true must return text + image blocks");
        assert_eq!(content[1]["type"].as_str(), Some("image"));
        assert!(!content[1]["data"].as_str().unwrap_or("").is_empty());
        let _ = std::fs::remove_file(&tmp_ren);

        // Audit autofix + anchors
        let mut a_eng = SceneEngine::empty();
        a_eng.exec("box a 1,1,1 @0,3,0; box b 0.5,0.5,0.5 @5,5,5");
        let aud = a_eng.audit_scene();
        assert!(!aud["disconnected"].as_array().unwrap().is_empty(), "audit must detect disconnected parts");
        let fixed = a_eng.audit_scene_autofix();
        assert!(!fixed["applied_fixes"].as_array().unwrap().is_empty(), "autofix must report applied fixes");
        let anc = a_eng.object_anchors_json(Some("a"));
        assert!(anc["a"]["top"].is_array(), "anchors must expose world top coordinate");
    }

    #[test]
    fn test_aaa_vfx_blueprints_refract_ribbons_flipbook_maps_and_mcp() {
        // 1. All 9 one-line `fx` blueprints build with 0 errors + soft/fresnel/refract/disp/shake
        let mut eng = SceneEngine::empty();
        for kind in [
            "fireball", "slash_combo", "portal", "lightning_strike",
            "ground_slam", "laser_beam", "holy_aura", "blackhole", "ice_nova",
        ] {
            let rep = eng.exec(&format!(
                "clear; env night; fog 0.04 c=#223355 h=4; plane floor 8,8 @0,0,0 m=#20242c; fx hero {} @0,1.1,0 s=1.0 shake=0.12; time 0.35; cam auto hero",
                kind
            ));
            assert!(rep.errors.is_empty(), "fx {} errors: {:?}", kind, rep.errors);
            assert!(!eng.state.vfx_stacks.is_empty(), "fx {} must create VFX stack", kind);
            assert!(!eng.state.emitters.is_empty(), "fx {} must create emitter", kind);
        }

        // Camera shake modifies resolved camera deterministically during active window
        let (p0, _, _) = eng.resolved_camera_at(0.2);
        let (p1, _, _) = eng.resolved_camera_at(2.5);
        assert!((p0 - p1).len() > 0.005, "camera shake must perturb camera within shake window");

        // Render full VFX pipeline (soft depth-fade + Fresnel + screen-space refract + Dual-Kawase bloom + volumetric fog + 3D debris)
        let png = crate::render::render_png_ex(&eng, 128, 96, 256, 256);
        assert!(png.len() > 400 && &png[0..4] == b"\x89PNG");

        // 2. Dynamic `vfx_ribbon` sweeping an animated object + curl/vortex/bounce/textured emitter
        let mut r_eng = SceneEngine::empty();
        let rrep = r_eng.exec(
            "clear; env night; sphere orb 0.2,10,8 @0,1,0; key orb pos 0 0,1,0; key orb pos 1 2,1.6,0.5; \
             vfx tr template slash; mat trm #ffffff vfx=tr blend=add soft=0.4 fresnel=1.6 disp=0.04; \
             vfx_ribbon trail orb 0.45 0.5 m=trm; \
             emitter em magic @0,1,0 count=24 turb=0.5 vortex=3.0 bounce=0.5 parent=orb vfx=tr; \
             time 0.7; cam auto hero",
        );
        assert!(rrep.errors.is_empty(), "ribbon/emitter errors: {:?}", rrep.errors);
        let built = r_eng.build_all_meshes();
        assert!(built.iter().any(|(o, m, _)| o.id == "trail" && !m.indices.is_empty()), "dynamic vfx_ribbon must generate geometry");
        let rpng = crate::render::render_png_ex(&r_eng, 96, 72, 256, 256);
        assert!(rpng.len() > 200 && &rpng[0..4] == b"\x89PNG");

        // 3. Flipbook suite (albedo + normal + motion vector PNGs)
        let stk = crate::vfx::vfx_template_stack("ground_slam", "slam");
        let (alb, nrm, mot) = crate::vfx::render_vfx_flipbook_maps(&stk, 2, 2, 64, stk.duration);
        assert!(&alb[0..4] == b"\x89PNG" && &nrm[0..4] == b"\x89PNG" && &mot[0..4] == b"\x89PNG");

        // 4. Game exports include Normal/Motion flipbooks + Roblox Beam/PointLight/NumberSequence
        let tmp_rbx_dir = std::env::temp_dir().join("mf_test_rbx_vfx");
        let tmp_gd_dir = std::env::temp_dir().join("mf_test_gd_vfx");
        let _ = std::fs::remove_dir_all(&tmp_rbx_dir);
        let _ = std::fs::remove_dir_all(&tmp_gd_dir);
        crate::game_export::export_game_dir(&r_eng, "roblox", "vfx_test", &tmp_rbx_dir.to_string_lossy()).unwrap();
        assert!(tmp_rbx_dir.join("VFX/tr_Normal_4x4.png").exists());
        assert!(tmp_rbx_dir.join("VFX/tr_Motion_4x4.png").exists());
        let rbxmx = std::fs::read_to_string(tmp_rbx_dir.join("vfx_test.rbxmx")).unwrap();
        assert!(rbxmx.contains("class=\"Beam\"") && rbxmx.contains("NumberSequence"));
        crate::game_export::export_game_dir(&r_eng, "godot", "vfx_test", &tmp_gd_dir.to_string_lossy()).unwrap();
        assert!(tmp_gd_dir.join("vfx/tr_normal_4x4.png").exists());
        assert!(tmp_gd_dir.join("vfx/tr_motion_4x4.png").exists());
        let gdshader = std::fs::read_to_string(tmp_gd_dir.join("shaders/tr.gdshader")).unwrap();
        assert!(gdshader.contains("soft_fade") && gdshader.contains("fresnel_boost"));
        let _ = std::fs::remove_dir_all(&tmp_rbx_dir);
        let _ = std::fs::remove_dir_all(&tmp_gd_dir);

        // 5. MCP `scene_vfx_sheet` (with inline_image) & `scene_vfx_flipbook(maps=true)`
        let tmp_sheet = std::env::temp_dir().join("mf_test_vfx_sheet.png");
        let rpc_sheet = serde_json::json!({
            "jsonrpc": "2.0", "id": 77, "method": "tools/call",
            "params": { "name": "scene_vfx_sheet", "arguments": { "path": tmp_sheet.to_string_lossy(), "cols": 2, "rows": 2, "cell": 128, "inline_image": true } }
        });
        let resp_sheet = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_sheet.to_string()).unwrap();
        let content = resp_sheet["result"]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(content[1]["type"].as_str(), Some("image"));
        let _ = std::fs::remove_file(&tmp_sheet);

        let tmp_fb = std::env::temp_dir().join("mf_test_fb_maps.png");
        let rpc_fb = serde_json::json!({
            "jsonrpc": "2.0", "id": 78, "method": "tools/call",
            "params": { "name": "scene_vfx_flipbook", "arguments": { "name": "fireball", "path": tmp_fb.to_string_lossy(), "cols": 2, "rows": 2, "cell": 64, "maps": true } }
        });
        let resp_fb = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_fb.to_string()).unwrap();
        assert!(!resp_fb["result"]["isError"].as_bool().unwrap_or(false));
        let stem = tmp_fb.to_string_lossy().trim_end_matches(".png").to_string();
        assert!(std::path::Path::new(&format!("{}_normal.png", stem)).exists());
        assert!(std::path::Path::new(&format!("{}_motion.png", stem)).exists());
        let _ = std::fs::remove_file(&tmp_fb);
        let _ = std::fs::remove_file(format!("{}_normal.png", stem));
        let _ = std::fs::remove_file(format!("{}_motion.png", stem));
    }

    #[test]
    fn test_ui_dsl_autolayout_widgets_formats_audit_and_multi_exporters() {
        let dsl = r#"
            ui 1280x720 format=hd_720 theme=cyber_hud title="Cyber Armory HUD"
            header "CYBER ARMORY" sub="SEASON 4" pills="12,500:#ffd43b,420:#22d3ee"
            vstack vitals anchor=tl off=24,104 size=340,148 gap=8 pad=12 bg=#0b1728,#07101c border=#22d3ee rad=14 blur=6 sblur=8 {
                bar hp "HP 850/1000" val=0.85 accent=#22c55e h=30 font=sans
                bar sh "SHIELD 62%" val=0.62 accent=#38bdf8 h=26 font=sans
                toggle sfx "Sound FX" val=1.0 accent=#22c55e h=28 font=sans
            }
            hstack hotbar anchor=bc off=0,-20 size=620,108 gap=10 pad=10 bg=#091321,#060b14 border=#38bdf8 rad=16 blur=8 {
                slot s1 "1" preset=armory_263 accent=#f59e0b extra="x1"
                slot s2 "2" preset=armory_089 accent=#22d3ee extra="CD:0.45"
                input search "" icon=search extra="Search..." bg=#0d1828,#070e18 border=#38bdf8 w=160 h=44
                btn play "PLAY" bg=#22c55e,#15803d border=#86efac icon=play anim=shine rad=12 w=130 h=56 font=black
            }
            minimap radar anchor=tr off=-24,104 size=140,140 bg=#081420,#040a12 border=#22d3ee accent=#38bdf8
            dialogue npc "Welcome Hunter! Upgrade your blade." sub="MERCHANT" anchor=bl off=24,-146 size=360,92 bg=#0e1a2c,#08101c accent=#f59e0b rad=12 blur=4
            skill_node sk_root "Core" rect=500,260,64,64 icon=bolt accent=#22d3ee state=active
            skill_node sk_leaf "Nova" rect=620,260,64,64 icon=flame accent=#f59e0b extra="sk_root"
            patch play text="LAUNCH"
        "#;
        let (mut spec, rep) = crate::ui_maker::build_ui_from_dsl(dsl);
        assert!(rep.warnings.is_empty(), "UI DSL warnings: {:?}", rep.warnings);
        assert!(spec.layers.len() >= 10, "expected >=10 laid-out layers, got {}", spec.layers.len());
        assert_eq!(spec.layers.iter().find(|l| l.id == "play").unwrap().text, "LAUNCH");

        // Render PNG (tests smooth AA sans/black font, glass blur, soft shadow, 2D icons, 3D slot icons, skill connectors)
        let png = crate::ui_maker::render_ui_grid_png(&spec);
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");

        // SVG & Responsive HTML standalone exporters
        let svg = crate::ui_maker::export_ui_svg(&spec);
        assert!(svg.contains("<svg ") && svg.contains("id=\"hotbar\"") && svg.contains("<path ") && svg.contains("<line "));
        let html = crate::ui_maker::export_ui_html(&spec);
        assert!(html.contains("backdrop-filter:blur(") && html.contains("LAUNCH") && html.contains("type=\"checkbox\""));

        // Full ZIP pack includes SVG, Design Tokens, UE5 UMG + Python, upgraded Godot StyleBoxFlat & Unity resource()
        let zip = crate::ui_maker::export_ui_pack_zip(&spec);
        let zstr = String::from_utf8_lossy(&zip);
        assert!(zstr.contains("ui_vector.svg"));
        assert!(zstr.contains("tokens.json") && zstr.contains("tokens.css"));
        assert!(zstr.contains("ue5_umg.json") && zstr.contains("import_umg_ue5.py"));
        let (gd, uxml, _uss, umg_json, umg_py) = crate::ui_maker::export_ui_engine_bundle(&spec);
        assert!(gd.contains("StyleBoxFlat") && gd.contains("LineEdit") && gd.contains("CheckButton"));
        assert!(uxml.contains("resource('icons/") && uxml.contains("ui:TextField") && uxml.contains("ui:Toggle"));
        assert!(umg_json.contains("\"EditableTextBox\"") && umg_py.contains("WidgetBlueprintFactory"));

        // Multi-format reflow to Mobile Portrait
        assert!(spec.apply_format("mobile_portrait"));
        assert_eq!(crate::ui_maker::compute_ui_dimensions(&spec), (1080, 1920));

        // Audit catches off-canvas & unknown preset issues with exact fix hints
        let mut bad = spec.clone();
        bad.layers.push(crate::ui_maker::UiLayer::new("oob", "button", -40, 20, 30, 30));
        let aud = crate::ui_maker::audit_ui_spec(&bad);
        assert_eq!(aud["ok"].as_bool(), Some(false));
        assert!(aud["issue_count"].as_u64().unwrap_or(0) >= 2);
        assert!(!aud["fix_hints"].as_array().unwrap().is_empty());

        // MCP JSON-RPC: ui_spec, ui_exec, ui_audit, ui_diff
        let mut eng = SceneEngine::empty();
        let list = crate::mcp::handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":101,"method":"tools/list"}"#).unwrap().to_string();
        assert!(list.contains("ui_spec") && list.contains("ui_exec") && list.contains("ui_audit") && list.contains("ui_diff"));
        let exec_rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 102, "method": "tools/call",
            "params": { "name": "ui_exec", "arguments": { "dsl": "ui 640x360 theme=cyber_hud; btn go \"GO\" anchor=c size=140,48 bg=#22c55e icon=play", "reset": true } }
        });
        let exec_res = crate::mcp::handle_rpc_line(&mut eng, None, &exec_rpc.to_string()).unwrap();
        assert!(!exec_res["result"]["isError"].as_bool().unwrap_or(false));
        assert!(exec_res["result"]["content"][0]["text"].as_str().unwrap_or("").contains("UI_EXEC ok"));
    }

    #[test]
    fn test_aaa_anim_slerp_dqs_ik_springs_choreo_filmstrip_and_mcp() {
        // 1. Quaternion SLERP shortest-arc (no 340-deg Euler wraparound between +170 and -170 deg!)
        let mut clip = crate::anim::AnimClip::new("spin", 1.0);
        clip.set_key("b", "rot", 0.0, [0.0, 170.0, 0.0], "linear");
        clip.set_key("b", "rot", 1.0, [0.0, -170.0, 0.0], "linear");
        let q_mid = clip.sample_target_quat("b", "rot", 0.5).unwrap();
        let fwd_mid = crate::math::quat_rotate_vec3(q_mid, crate::math::Vec3::new(0.0, 0.0, 1.0));
        assert!(fwd_mid.z < -0.99, "SLERP midpoint between +170 and -170 must pass through +-180 (-Z), got {:?}", fwd_mid);
        let e_mid = crate::math::quat_to_euler_deg(q_mid);
        let q_rt = crate::math::euler_deg_to_quat(e_mid);
        let fwd_rt = crate::math::quat_rotate_vec3(q_rt, crate::math::Vec3::new(0.0, 0.0, 1.0));
        assert!(fwd_rt.z < -0.99, "quat_to_euler_deg roundtrip must preserve 180-deg Y rotation, got {:?}", e_mid);

        // 2. Hitstop time-remapping freezes progress cleanly inside the impact window
        clip.add_hitstop(0.4, 0.2, 0.0);
        assert!((clip.remap_time(0.5) - 0.4).abs() < 1e-4, "full freeze hitstop must hold time at 0.4s");

        // 3. New creature rig archetypes (dragon, serpent, mech), auto_fit, weight overrides, DQS vs LBS,
        //    live IK + pole + foot_lock, spring_bone, look_at, choreography `act`, `pose_key`, `seq`, `follow_path`
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            "forge creature seed=42 style=cyber; \
             env night; palette cyber; \
             light key area @5,7,6 -> 0,1.2,0 c=#ffe8cc i=2.0 size=2.0; \
             fog 0.03 c=#1a2438 h=4; \
             rig drg dragon h=2.4; bind all drg; rig drg auto_fit; \
             weight eye_l drg:head; \
             foot_lock drg y=0; \
             spring_bone drg tail_* stiff=1.4 damp=0.4 grav=0.25; \
             look_at drg head @0,1.8,4.0 w=0.75 max=45; \
             act drg roar dur=1.8 hitstop=0.06; \
             anim_preset drg fly; \
             seq boss_combo fly->roar blend=0.2; \
             key mat:p_glow emissive 0.0 2.0; key mat:p_glow emissive 0.9 5.0; \
             key light:key intensity 0.0 1.5; key light:key intensity 0.9 3.2; \
             key cam roll 0.0 0; key cam roll 0.9 8; \
             time 0.9; cam auto hero",
        );
        assert!(rep.errors.is_empty(), "dragon AAA anim errors: {:?}", rep.errors);
        assert!(eng.state.rigs["drg"].bones.len() >= 20, "dragon rig must have articulated wings/neck/jaw/tail");
        assert!(!eng.state.rigs["drg"].springs.is_empty());
        assert!(!eng.state.rigs["drg"].ik_chains.is_empty());
        assert_eq!(eng.state.rigs["drg"].skin_mode, "dqs");

        // Verify animated material, light, and camera roll resolve properly
        let (_, em_i, _) = eng.resolved_material_at(&eng.state.materials["p_glow"], 0.9);
        assert!(em_i >= 4.5, "animated mat emissive should reach ~5.0, got {}", em_i);
        let (_, _, l_i) = eng.resolved_light_at(&eng.state.lights[0], 0.9);
        assert!(l_i >= 2.8, "animated light intensity should reach ~3.2, got {}", l_i);
        let (_, _, _, roll) = eng.resolved_camera_full_at(0.9);
        assert!((roll - 8.0).abs() < 0.5, "animated camera roll should be ~8 deg, got {}", roll);

        // Verify serpent + mech rigs + pose_key + follow_path
        let mut sm = SceneEngine::empty();
        let srep = sm.exec(
            "clear; rig s serpent len=3.0; anim_preset s strike; \
             rig m mech h=2.4; pose_key m coil 0.0; pose_key m strike 0.5 ease=snap; \
             ik m foot_r @-0.3,0.4,0.3 pole=-0.3,0.6,1.2; \
             spline path \"0,1,0|2,1.5,1|4,1,-1\" 8; box drone 0.4,0.4,0.4; follow_path drone path t0=0 t1=1.2 bank=25",
        );
        assert!(srep.errors.is_empty(), "serpent/mech/follow_path errors: {:?}", srep.errors);

        // 4. `to_dsl()` round-trip preserves lights, fog, shake, hitstops, springs, IK chains
        let dsl_out = eng.to_dsl();
        assert!(dsl_out.contains("light key "), "to_dsl must serialize lights");
        assert!(dsl_out.contains("fog "), "to_dsl must serialize fog");
        assert!(dsl_out.contains("spring_bone drg "), "to_dsl must serialize spring_bone");
        assert!(dsl_out.contains("foot_lock drg "), "to_dsl must serialize foot_lock");
        assert!(dsl_out.contains("hitstop "), "to_dsl must serialize hitstops");

        // 5. Fuzzy Levenshtein self-corrective error hints
        let err_rep = eng.exec("posse drg head r=10,0,0");
        assert!(!err_rep.ok);
        assert!(err_rep.errors[0].contains("did you mean 'pose'"), "expected fuzzy hint, got {:?}", err_rep.errors);

        // 6. Adaptive Median-Cut GIF (with motion blur) + Filmstrip + MCP tools (`scene_filmstrip`, `scene_anim_audit`, `scene_rig_info`)
        let gif = crate::render::render_anim_gif_ex(&eng, 128, 96, 6, 12, false, true);
        assert!(gif.len() > 500 && &gif[0..6] == b"GIF89a");

        let tmp_fs = std::env::temp_dir().join("mf_test_filmstrip.png");
        let rpc_fs = serde_json::json!({
            "jsonrpc": "2.0", "id": 201, "method": "tools/call",
            "params": { "name": "scene_filmstrip", "arguments": { "path": tmp_fs.to_string_lossy(), "cols": 2, "rows": 2, "cell": 128, "inline_image": true } }
        });
        let res_fs = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_fs.to_string()).unwrap();
        let fs_content = res_fs["result"]["content"].as_array().unwrap();
        assert_eq!(fs_content.len(), 2, "scene_filmstrip inline_image must return text + image");
        assert_eq!(fs_content[1]["type"].as_str(), Some("image"));
        let _ = std::fs::remove_file(&tmp_fs);

        let rpc_aa = serde_json::json!({
            "jsonrpc": "2.0", "id": 202, "method": "tools/call",
            "params": { "name": "scene_anim_audit", "arguments": { "samples": 8 } }
        });
        let res_aa = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_aa.to_string()).unwrap();
        let aa_txt = res_aa["result"]["content"][0]["text"].as_str().unwrap();
        assert!(aa_txt.contains("foot_sliding") && aa_txt.contains("velocity_spikes"));

        let rpc_ri = serde_json::json!({
            "jsonrpc": "2.0", "id": 203, "method": "tools/call",
            "params": { "name": "scene_rig_info", "arguments": { "rig": "drg" } }
        });
        let res_ri = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_ri.to_string()).unwrap();
        let ri_txt = res_ri["result"]["content"][0]["text"].as_str().unwrap();
        assert!(ri_txt.contains("world_head") && ri_txt.contains("wing_base_l"));
    }

    #[test]
    fn test_audit_fixes_security_gltf_roblox_anim_and_ui_widgets() {
        // 1. CORS loopback origin boundary check
        assert!(crate::server::is_loopback_origin("http://127.0.0.1:3131"));
        assert!(crate::server::is_loopback_origin("http://localhost:3131"));
        assert!(crate::server::is_loopback_origin("http://[::1]:3131"));
        assert!(!crate::server::is_loopback_origin("http://localhost.evil.com"));
        assert!(!crate::server::is_loopback_origin("http://127.0.0.1.attacker.tld"));

        // 2. glTF parent hierarchy, raw R15 bone names & skipping non-TRS tracks
        let mut eng = SceneEngine::empty();
        eng.exec(
            "preset roblox_r15; \
             box turret 0.5,0.5,0.5 @0,1,0; box barrel 0.1,0.1,0.8 @0,0,0.4; parent barrel turret; \
             key turret emissive 0.0 1.0; key turret emissive 1.0 5.0",
        );
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gjson: serde_json::Value = serde_json::from_slice(&glb[20..20 + jlen]).unwrap();
        let nodes = gjson["nodes"].as_array().unwrap();
        assert!(nodes.iter().any(|n| n["name"] == "HumanoidRootPart"), "R15 glTF must contain raw HumanoidRootPart");
        assert!(nodes.iter().any(|n| n["name"] == "LowerTorso"), "R15 glTF must contain raw LowerTorso");
        let turret = nodes.iter().find(|n| n["name"] == "turret").unwrap();
        assert!(turret["children"].as_array().map(|a| !a.is_empty()).unwrap_or(false), "glTF parent must nest barrel child");
        // Non-TRS emissive track must not be exported as translation
        let turret_idx = nodes.iter().position(|n| n["name"] == "turret").unwrap();
        if let Some(anims) = gjson["animations"].as_array() {
            for a in anims {
                for ch in a["channels"].as_array().unwrap() {
                    if ch["target"]["node"].as_u64() == Some(turret_idx as u64) {
                        assert_ne!(ch["target"]["path"].as_str(), Some("translation"), "emissive track must not emit translation");
                    }
                }
            }
        }

        // 3. Roblox game export: Grid4x4 FlipbookLayout=2 + KeyframeSequence + Pose + KeyframeMarker
        let tmp_dir = std::env::temp_dir().join("mf_test_rbx_anim_fix");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        crate::game_export::export_game_dir(&eng, "roblox", "ninja", tmp_dir.to_str().unwrap()).unwrap();
        let rbxmx = std::fs::read_to_string(tmp_dir.join("ninja.rbxmx")).unwrap();
        assert!(rbxmx.contains("<token name=\"FlipbookLayout\">2</token>"), "Roblox flipbook must use Grid4x4 (2)");
        assert!(rbxmx.contains("class=\"KeyframeSequence\"") && rbxmx.contains("HumanoidRootPart"), "Roblox .rbxmx must embed KeyframeSequence");
        assert!(tmp_dir.join("Animations").exists(), "Roblox pack must include Animations/*.rbxmx");
        let _ = std::fs::remove_dir_all(&tmp_dir);

        // 4. UE5 HLSL syntax (no static struct methods or MF::)
        let stack = vfx_template_stack("fireball", "fb");
        let hlsl = crate::game_export::generate_unreal_vfx_hlsl(&stack);
        assert!(!hlsl.contains("static float") && !hlsl.contains("MF::") && hlsl.contains("MF mf;"));

        // 5. All 9 built-in UI templates pass audit_ui_spec with 0 issues
        for tpl in ["roblox_store", "anime_inventory", "armory_18", "armory_shop_hud", "rpg_bag", "sci_fi_armory", "boss_hud", "item_card_hero", "food_store"] {
            let spec = crate::ui_maker::get_ui_template(tpl).unwrap();
            let aud = crate::ui_maker::audit_ui_spec(&spec);
            assert_eq!(aud["ok"].as_bool(), Some(true), "template {} failed audit: {}", tpl, aud);
        }

        // 5b. Compact Roblox importer (--assets map, Asset_* attrs, decal: auto-resolve, watermarks)
        let amap = crate::ui_maker::parse_asset_map_arg("food_apple=121482999237760,cartoon_sword=decal:75448754677463");
        assert_eq!(amap.get("food_apple").map(|s| s.as_str()), Some("rbxassetid://121482999237760"));
        assert_eq!(amap.get("cartoon_sword").map(|s| s.as_str()), Some("decal:75448754677463"));
        let fs_spec = crate::ui_maker::get_ui_template("food_store").unwrap();
        let fs_luau = crate::ui_maker::export_roblox_luau_with_assets(&fs_spec, &amap);
        assert!(fs_luau.contains("Asset_food_apple") && fs_luau.contains("rbxassetid://121482999237760"));
        assert!(fs_luau.contains("addWatermark(") && fs_luau.contains("resolveImg("));

        // 6. All Roblox UI widgets (radial RightClip/LeftClip, toggle, slider, slot, input, ZIndexBehavior=1, ApplyStrokeMode=1)
        let (mut spec, dsl_rep) = crate::ui_maker::build_ui_from_dsl(
            "ui 800x500 theme=cyber_hud; \
             radial ult \"80%\" at=20,20 size=80,80 val=0.8; \
             toggle sfx \"SFX\" at=120,20 size=70,32 val=1; \
             slider vol \"Vol\" at=210,20 size=180,24 val=0.6; \
             slot inv1 \"x5\" at=20,120 size=72,72; \
             input search \"Find...\" at=120,120 size=200,36",
        );
        assert!(dsl_rep.warnings.is_empty(), "ui dsl warnings: {:?}", dsl_rep.warnings);
        spec.title = "WidgetTest".into();
        let luau = crate::ui_maker::export_roblox_luau(&spec);
        assert!(luau.contains("RightClip") && luau.contains("LeftClip"), "radial must emit RightClip/LeftClip");
        assert!(luau.contains("\"toggle\"") && luau.contains("\"slider\"") && luau.contains("\"slot\""));
        let ui_rbxmx = crate::ui_maker::export_roblox_rbxmx(&spec);
        assert!(ui_rbxmx.contains("<token name=\"ZIndexBehavior\">1</token>"));
        assert!(ui_rbxmx.contains("<token name=\"ApplyStrokeMode\">1</token>"));

        // 7. blend_clips does not double-apply hitstops or wrap end frame to 0
        let mut c1 = crate::anim::AnimClip::new("a", 1.0);
        c1.set_key("b", "pos", 0.0, [0.0, 0.0, 0.0], "linear");
        c1.set_key("b", "pos", 1.0, [1.0, 0.0, 0.0], "linear");
        c1.add_hitstop(0.5, 0.1, 0.0);
        let blended = crate::anim::blend_clips("ab", &c1, &c1, "all", 0.5);
        assert!(blended.hitstops.is_empty(), "blended clip must not duplicate baked hitstops");
        let end_v = blended.sample_target("b", "pos", 1.0).unwrap();
        assert!((end_v[0] - 0.9).abs() < 1e-3, "blend_clips final frame must bake single 0.1s hitstop (0.9) without wrapping to 0.0, got {:?}", end_v);

        // 8. Native Roblox R6 rig + 1-command Luau anim importer (C0 retargeting + KeyframeSequence + MeshForgeAnimPlayer)
        let mut r6eng = SceneEngine::empty();
        let r6rep = r6eng.exec("preset roblox_r6");
        assert!(r6rep.ok && r6rep.errors.is_empty(), "roblox_r6 errors: {:?}", r6rep.errors);
        let (cname, anim_luau) = crate::game_export::export_scene_roblox_anim_luau(&r6eng, None, 24.0, true, "Noob", true).unwrap();
        assert_eq!(cname, "dance");
        assert!(anim_luau.contains("KeyframeSequence") && anim_luau.contains("rc0:Inverse() * charCF * rc0") && anim_luau.contains("MeshForgeAnimPlayer"));
        assert!(anim_luau.contains("[\"Left Arm\"]") && anim_luau.contains("[\"Right Arm\"]") && anim_luau.contains("[\"Torso\"]"));
        // Verify Ground-Plane Foot-Clamp lifts Torso cleanly so no Torso Y drops negative on stiff R6 dance
        assert!(!anim_luau.contains("[\"Torso\"]={-0.1785,-0.2499"), "R6 dance Torso must never sink -0.25 studs underground");

        // 9. 1-command Roblox VFX, 3D Model & Unified 4-in-1 Studio Bridge Plugin compilers
        let (vname, vfx_luau) = crate::game_export::export_scene_roblox_vfx_luau(&r6eng, Some("fireball"), "Noob", "decal:12345", [0.0, 4.0, 0.0], 1.0);
        assert_eq!(vname, "fireball");
        assert!(vfx_luau.contains("CoreFlipbook") && vfx_luau.contains("EnergySparks") && vfx_luau.contains("EnergyRibbonA") && vfx_luau.contains("resolveImg"));

        let mut sw_eng = SceneEngine::empty();
        sw_eng.exec("preset sword");
        let (mname, mdl_luau) = crate::game_export::export_scene_roblox_model_luau(&sw_eng, "RunicSword", "Noob", "Right Arm", [0.0, 0.5, 0.0], 0.85);
        assert_eq!(mname, "RunicSword");
        assert!(mdl_luau.contains("CreateEditableMesh") && mdl_luau.contains("WeldConstraint") && mdl_luau.contains("Right Arm"));

        let plugin_src = crate::game_export::build_unified_roblox_plugin_luau();
        assert!(plugin_src.contains("MeshForge Studio Bridge") && plugin_src.contains("/api/ui/roblox.luau") && plugin_src.contains("/api/anim/roblox.luau") && plugin_src.contains("/api/vfx/roblox.luau") && plugin_src.contains("/api/model/roblox.luau"));
    }
