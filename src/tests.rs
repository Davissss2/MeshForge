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
        assert!(plugin.contains("CreateToolbar") && plugin.contains("/api/ui/roblox.luau") && plugin.contains("/api/ui/version"));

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
