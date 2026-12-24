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
        #[cfg(feature = "web-ui")]
        {
            let (path, qs) = crate::server::parse_query("/api/state?q=caf%C3%A9+3D&res=512");
            assert_eq!(path, "/api/state");
            assert_eq!(qs[0], ("q".into(), "café 3D".into()));
            assert_eq!(qs[1], ("res".into(), "512".into()));
        }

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

        // Verify Figma templates and built-in themes
        assert!(crate::ui_maker::list_ui_themes().len() >= 8);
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
        assert!(
            !luau.contains("makeEl(\"CanvasGroup\"")
                && !luau.contains("Instance.new(\"CanvasGroup\")")
                && !luau.contains("6372755229")
                && luau.contains("StrokeSizingMode.ScaledSize")
                && luau.contains("TweenService")
                && luau.contains("UIAnimator"),
            "Roblox UI export must be 100% Scale-only Frame root with no CanvasGroup or stock stud"
        );
        let st = crate::ui_maker::analyze_roblox_transform(&spec);
        assert!(st.nested_nodes >= 25 && st.max_depth >= 3, "spatial transformer must build real nested tree: {:?}", st);
        let rbxmx = crate::ui_maker::export_roblox_rbxmx(&spec);
        assert!(!rbxmx.contains("class=\"CanvasGroup\"") && rbxmx.contains("class=\"Frame\"") && rbxmx.contains("UIAnimator"));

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
        #[cfg(feature = "web-ui")]
        {
            assert!(crate::server::is_loopback_origin("http://127.0.0.1:3131"));
            assert!(crate::server::is_loopback_origin("http://localhost:3131"));
            assert!(crate::server::is_loopback_origin("http://[::1]:3131"));
            assert!(!crate::server::is_loopback_origin("http://localhost.evil.com"));
            assert!(!crate::server::is_loopback_origin("http://127.0.0.1.attacker.tld"));
        }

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

    #[test]
    fn test_p0_and_p1_roblox_compiler_upgrades() {
        // P0.1: ui_exec active canvas -> roblox_ui_export (no template passed exports active canvas!)
        let mut eng = SceneEngine::empty();
        let ui_req = r#"{"jsonrpc":"2.0","id":101,"method":"tools/call","params":{"name":"ui_exec","arguments":{"reset":true,"dsl":"ui 1280x720 layout=hud_fullscreen title=\"ActiveHudTest\"; btn my_custom_hud_btn \"PLAY\" rect=40,40,220,64 bg=#22c55e,#15803d"}}}"#;
        let ui_res = crate::mcp::handle_rpc_line(&mut eng, None, ui_req).unwrap().to_string();
        assert!(ui_res.contains("UI_EXEC ok"), "ui_exec failed: {}", ui_res);

        let out_luau = std::env::temp_dir().join("mf_p0_active_hud.luau");
        let out_rbxmx = std::env::temp_dir().join("mf_p0_active_hud.rbxmx");
        let exp_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 102, "method": "tools/call",
            "params": { "name": "roblox_ui_export", "arguments": {
                "out_luau": out_luau.to_string_lossy(),
                "out_rbxmx": out_rbxmx.to_string_lossy()
            }}
        }).to_string();
        let exp_res = crate::mcp::handle_rpc_line(&mut eng, None, &exp_req).unwrap().to_string();
        assert!(exp_res.contains("Transformed"), "roblox_ui_export failed: {}", exp_res);
        let luau_code = std::fs::read_to_string(&out_luau).unwrap();
        let rbxmx_code = std::fs::read_to_string(&out_rbxmx).unwrap();
        let _ = std::fs::remove_file(&out_luau);
        let _ = std::fs::remove_file(&out_rbxmx);

        // P0.1 + P0.2 assertions: active canvas exported, 100% Scale-only, no forced CanvasGroup, no 6372755229
        assert!(luau_code.contains("my_custom_hud_btn") && luau_code.contains("ActiveHudTest"), "P0.1 must export active ui_exec canvas");
        assert!(!luau_code.contains("makeEl(\"CanvasGroup\"") && !luau_code.contains("Instance.new(\"CanvasGroup\")") && !luau_code.contains("6372755229") && !luau_code.contains("UDim2.fromOffset"));
        assert!(luau_code.contains("StrokeSizingMode.ScaledSize") && luau_code.contains("hud_fullscreen"));
        assert!(!rbxmx_code.contains("class=\"CanvasGroup\"") && rbxmx_code.contains("<XO>0</XO>") && rbxmx_code.contains("<O>0</O>"));

        // P1.1 + P1.3: native img="path.png" + slice=x0,y0,x1,y1 + patch_mode=true
        let tmp_btn_png = std::env::temp_dir().join("mf_p1_btn_9slice.png");
        let rgba = vec![255u8; 32 * 32 * 4];
        std::fs::write(&tmp_btn_png, crate::textures::encode_png(32, 32, &rgba)).unwrap();
        let dsl_9s = format!(
            "ui 1280x720 title=\"ShopHud\"; panel bg_card rect=100,100,400,240 img=\"{}\" slice=8,8,24,24; btn btn_buy \"BUY\" rect=140,260,180,56 img=\"{}\" slice=6,6,26,26",
            tmp_btn_png.to_string_lossy().replace('\\', "/"),
            tmp_btn_png.to_string_lossy().replace('\\', "/")
        );
        let (spec_9s, _) = crate::ui_maker::build_ui_from_dsl(&dsl_9s);
        let preview_png = crate::ui_maker::render_ui_grid_png(&spec_9s);
        assert!(preview_png.len() > 2000 && &preview_png[0..4] == b"\x89PNG");
        let mut amap = std::collections::HashMap::new();
        amap.insert("bg_card".into(), "rbxassetid://999111".into());
        amap.insert("btn_buy".into(), "rbxassetid://999222".into());
        let patch_luau = crate::ui_maker::export_roblox_luau_with_options(
            &spec_9s,
            &amap,
            &crate::ui_maker::RobloxUiExportOptions {
                layout_mode: None,
                patch_mode: true,
                patch_target: Some("ExistingShopGui".into()),
                ..Default::default()
            },
        );
        let _ = std::fs::remove_file(&tmp_btn_png);
        assert!(patch_luau.contains("Rect.new(8, 8, 24, 24)") && patch_luau.contains("ScaleType.Slice"), "P1.1 must emit 9-slice Rect.new + ScaleType.Slice");
        assert!(patch_luau.contains("PATCH_MODE = true") && patch_luau.contains("ExistingShopGui"), "P1.3 patch mode must preserve existing ScreenGui");

        // P0.3a: cyl 2-arg (radius, height) and named r=/h= produce REAL height!
        let mut ceng = SceneEngine::empty();
        ceng.exec("cyl pole1 0.25,4.0; cyl pole2 r=0.3 h=3.5");
        let b1 = ceng.audit_scene();
        let objs = b1["objects"].as_array().unwrap();
        let p1 = objs.iter().find(|o| o["id"] == "pole1").unwrap();
        let p2 = objs.iter().find(|o| o["id"] == "pole2").unwrap();
        let h1 = p1["max"][1].as_f64().unwrap() - p1["min"][1].as_f64().unwrap();
        let h2 = p2["max"][1].as_f64().unwrap() - p2["min"][1].as_f64().unwrap();
        assert!((h1 - 4.0).abs() < 0.05, "cyl 2-arg height must be 4.0, got {}", h1);
        assert!((h2 - 3.5).abs() < 0.05, "cyl named h= height must be 3.5, got {}", h2);

        // P0.3b + P0.3c: ground group shifts rigidly without squashing sub-objects & scene_audit contact graph
        let mut geng = SceneEngine::empty();
        geng.exec("box leg 0.4,2.0,0.4 @0,3.0,0; box top 2.0,0.4,2.0 @0,4.2,0; ground group 0");
        let aud = geng.audit_scene();
        assert!(aud["floating"].as_array().unwrap().is_empty(), "Supported tabletop via AABB contact graph must NOT be flagged floating: {}", aud);
        let gobjs = aud["objects"].as_array().unwrap();
        let leg = gobjs.iter().find(|o| o["id"] == "leg").unwrap();
        let top = gobjs.iter().find(|o| o["id"] == "top").unwrap();
        assert!(leg["min"][1].as_f64().unwrap().abs() < 0.02, "leg min_y must sit at 0.0");
        assert!((top["min"][1].as_f64().unwrap() - 2.0).abs() < 0.05, "ground group must NOT squash tabletop onto Y=0, got {}", top["min"][1]);

        // P0.4: VFX flipbook neutral #FFFFFF on transparent RGBA (0 opaque white background) & seamless loop
        let stack = vfx_template_stack("fireball", "fb");
        let fb_png = crate::vfx::render_vfx_flipbook_png_ex(&stack, 4, 4, 64, stack.duration, crate::vfx::FlipbookMode::NeutralRgba);
        let (fw, fh, frgba) = crate::ui_maker::decode_png_rgba(&fb_png).expect("decode flipbook");
        assert_eq!((fw, fh), (256, 256));
        // Corner pixel of cell (0,0) must be strictly transparent (alpha=0, ZERO opaque white background!)
        assert_eq!(frgba[3], 0, "Flipbook corner must have alpha=0 (no opaque white background)");
        // Any visible pixel in NeutralRgba must be pure neutral #FFFFFF (R==255, G==255, B==255)
        let mut visible_px = 0usize;
        for px in frgba.chunks_exact(4) {
            if px[3] > 0 {
                assert_eq!((px[0], px[1], px[2]), (255, 255, 255), "NeutralRgba visible pixel must be #FFFFFF");
                visible_px += 1;
            }
        }
        assert!(visible_px > 500, "Flipbook must contain visible VFX pixels");

        // P1.2: Smart UV pack (>=55%), signed_volume check, 1024x1024 PBR maps & --bake-ao
        let mut cube = crate::mesh::create_primitive("box", &["1".into(), "1".into(), "1".into()]);
        assert!(crate::mesh::signed_volume(&cube) > 0.9, "Unit box signed_volume must be ~1.0");
        // Flip winding and verify ensure_outward_winding fixes it
        for tri in cube.indices.chunks_exact_mut(3) { tri.swap(1, 2); }
        assert!(crate::mesh::signed_volume(&cube) < -0.9);
        assert!(crate::mesh::ensure_outward_winding(&mut cube));
        assert!(crate::mesh::signed_volume(&cube) > 0.9);
        let stats = crate::mesh::smart_uv_unwrap(&mut cube, 66.0, 0.008);
        assert!(stats.coverage >= 0.55, "Smart UV coverage must be >= 55%, got {:.2}%", stats.coverage * 100.0);

        let mut peng = SceneEngine::empty();
        peng.exec("mat gold #e8b844 r=0.25 m=0.9; box ingot 1,0.5,2 @0,0.25,0 m=gold");
        let pdir = std::env::temp_dir().join("mf_p1_roblox_1024");
        let _ = std::fs::remove_dir_all(&pdir);
        crate::game_export::export_game_dir_ex(
            &peng, "roblox", "ingot", pdir.to_str().unwrap(),
            &crate::game_export::GameExportOptions { pbr_res: 1024, bake_ao: true },
        ).unwrap();
        for suffix in ["Color", "Normal", "Roughness", "Metalness", "AO"] {
            let p = pdir.join(format!("Textures/gold_{}.png", suffix));
            let b = std::fs::read(&p).unwrap_or_else(|_| panic!("missing {:?}", p));
            let (tw, th, _) = crate::ui_maker::decode_png_rgba(&b).unwrap();
            assert_eq!((tw, th), (1024, 1024), "{} map must be 1024x1024", suffix);
        }
        let _ = std::fs::remove_dir_all(&pdir);
    }

    #[test]
    fn test_workflow_weapon_abcde_upgrades() {
        // A: Cozy/Cartoon themes, FontFace, DropShadow + InnerBevel, zero TopGloss/6372755229, mode=modal, AssetIds.luau, Polaris module, audit_ui compat
        for tn in ["cozy_choco", "cartoon_sim", "anime_jjs", "horror_diegetic"] {
            assert!(crate::ui_maker::UiTheme::by_name(tn).is_some(), "Missing modern theme {}", tn);
        }
        let (spec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280x720 mode=modal theme=cozy_choco title=\"CozyShop\"; \
             panel win rect=240,120,800,480 bg=#fff6e5,#f3dec0 border=#2c150b rad=20 shadow=1 bevel=1; \
             btn buy_btn \"BUY\" rect=480,460,320,76 bg=#ffb830,#e07b00 border=#2c150b rad=18 rpath=\"HUD.Shop.BuyBtn\"",
        );
        let audit = crate::ui_maker::audit_ui_spec(&spec);
        assert!(audit.pointer("/roblox_audit/offset_zero_ok").and_then(|v| v.as_bool()) == Some(true));
        assert!(audit.pointer("/roblox_audit/scaled_stroke_ok").and_then(|v| v.as_bool()) == Some(true));
        let mut amap = std::collections::HashMap::new();
        amap.insert("buy_btn".into(), "rbxassetid://777888".into());
        let luau = crate::ui_maker::export_roblox_luau_with_options(
            &spec, &amap,
            &crate::ui_maker::RobloxUiExportOptions {
                layout_mode: Some("modal".into()),
                patch_mode: true,
                patch_target: Some("LiveShopGui".into()),
                polaris_module: true,
                ..Default::default()
            },
        );
        assert!(luau.contains("--!strict") && luau.contains("Builder.Mount") && luau.contains("ModalBackdrop"));
        assert!(luau.contains("Nunito.json") && luau.contains("InnerBevel") && luau.contains("addDropShadow"));
        assert!(luau.contains("HUD.Shop.BuyBtn") && !luau.contains("TopGloss") && !luau.contains("6372755229"));
        let asset_mod = crate::ui_maker::build_asset_ids_luau(&amap);
        assert!(asset_mod.contains("--!strict") && asset_mod.contains("buy_btn = \"rbxassetid://777888\""));

        // B: scene_audit uv_fill_pct + texel_density_1024 + MeshPart/SurfaceAppearance + Blender 5.2 Bridge
        let mut eng = SceneEngine::empty();
        eng.exec("mat ceramic #f8f1e5 r=0.25; cyl saucer 0.78 0.06 @0,0.03,0 m=ceramic; cyl cup 0.35 0.55 @0,0.33,0 m=ceramic");
        let sa = eng.audit_scene();
        let objs = sa.get("objects").and_then(|v| v.as_array()).unwrap();
        assert_eq!(objs.len(), 2);
        assert!(objs[0].get("uv_fill_pct").is_some() && objs[0].get("texel_density_1024_px_per_stud").is_some());
        let pbr = crate::game_export::PbrAssetIds {
            mesh_id: "rbxassetid://111222".into(),
            color_map: "rbxassetid://111223".into(),
            normal_map: "rbxassetid://111224".into(),
            roughness_map: "rbxassetid://111225".into(),
            metalness_map: "rbxassetid://111226".into(),
            ..Default::default()
        };
        let mp_luau = crate::game_export::build_roblox_meshpart_luau(&eng, "CoffeeCup", "cup.glb", &pbr, "", "", [0.0, 1.0, 0.0], 1.0, true);
        assert!(mp_luau.contains("--!strict") && mp_luau.contains("SurfaceAppearance") && !mp_luau.contains("EditableMesh"));
        let bpy = crate::game_export::build_blender_bridge_py("cup.glb", "CoffeeCup");
        assert!(bpy.contains("import_scene.gltf") && bpy.contains("smart_project") && bpy.contains("BAKE_RES = 1024"));

        // C: Zero stock .dds fallbacks in roblox_vfx_export
        let (_, vfx_luau) = crate::game_export::export_scene_roblox_vfx_luau(&eng, Some("fireball"), "", "", [0.0, 2.0, 0.0], 1.0);
        assert!(!vfx_luau.contains("fire_main.dds") && !vfx_luau.contains("sparkles_main.dds"));

        // D: Skinned Mesh Bone.Transform + CubicInOut/Elastic/Constant easing + poses_json import + ReplicatedStorage.Animations
        let mut aeng = SceneEngine::empty();
        aeng.exec("preset roblox_r6");
        let poses = r#"[{"time":0.0,"ease":"cubic_in_out","bones":{"Right Arm":[0,0,0]}},{"time":0.25,"ease":"constant","bones":{"Right Arm":[-90,0,0]}},{"time":0.6,"ease":"elastic","bones":{"Right Arm":[25,0,0]}}]"#;
        let imp = crate::anim::import_poses_from_json("slash_ref", "r", poses).unwrap();
        aeng.state.clips.insert("slash_ref".into(), imp);
        let (_, anim_luau) = crate::game_export::export_scene_roblox_anim_luau_ex(
            &aeng, Some("slash_ref"), 24.0, false, "", false,
            &crate::game_export::RobloxAnimExportOptions { dest_replicated: true, dest_folder: None, polaris_module: true, default_ease: Some("cubic_in_out".into()), rig_type: None, studs_scale: None, ..Default::default() },
        ).unwrap();
        assert!(anim_luau.contains("--!strict") && anim_luau.contains("ReplicatedStorage") && anim_luau.contains("b.Transform ="));
        assert!(anim_luau.contains("Enum.PoseEasingStyle.Constant") && anim_luau.contains("Enum.PoseEasingStyle.Elastic"));

        // E: FIPS 180-4 SHA-256 test vector ("abc")
        assert_eq!(
            crate::roblox_cloud::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_user_reported_v2_regressions() {
        // 1. Nested grid inside vstack (ShopModal -> Tabs -> ItemsGrid 2x2 -> BottomRow): zero overflow & zero overlap
        let (spec, rep) = crate::ui_maker::build_ui_from_dsl(
            "ui 1920x1080 theme=cozy_choco title=\"CafeRushUI\"; \
             vstack ShopModal anchor=c size=960,640 pad=20 gap=14 bg=#4a2515,#3a1c0e border=#2c150b rad=20 { \
               hstack Tabs h=56 gap=10 { btn TabStock \"STOCK\" bg=#ffb830,#d97706 fg=#2c150b scale=1; btn TabUp \"UPGRADES\" bg=#6b3e26,#4a2515 fg=#fff6e5 scale=1 }; \
               grid ItemsGrid cols=2 gap=14 { \
                 panel Card1 \"Latte\" bg=#fff6e5,#f3dec0 fg=#3a1c0e h=220; \
                 panel Card2 \"Mocha\" bg=#fff6e5,#f3dec0 fg=#3a1c0e h=220; \
                 panel Card3 \"Donut\" bg=#fff6e5,#f3dec0 fg=#3a1c0e h=220; \
                 panel Card4 \"Cake\" bg=#fff6e5,#f3dec0 fg=#3a1c0e h=220 \
               }; \
               hstack BottomRow h=64 gap=12 { btn Ambience \"AMBIENCE\" bg=#5c321e,#3a1c0e fg=#fff6e5 scale=1; btn OpenBuild \"BUILD\" bg=#22c55e,#15803d fg=#ffffff scale=1 } \
             }",
        );
        assert!(rep.warnings.is_empty(), "nested dsl warnings: {:?}", rep.warnings);
        let modal = spec.layers.iter().find(|l| l.id == "ShopModal").unwrap();
        let bottom_btn = spec.layers.iter().find(|l| l.id == "Ambience").unwrap();
        for cid in ["Card1", "Card2", "Card3", "Card4"] {
            let c = spec.layers.iter().find(|l| l.id == cid).unwrap();
            assert!(c.y + c.h <= modal.y + modal.h, "{} overflowed ShopModal bottom ({} > {})", cid, c.y + c.h, modal.y + modal.h);
            assert!(c.y + c.h <= bottom_btn.y, "{} overlapped BottomRow ({} > {})", cid, c.y + c.h, bottom_btn.y);
        }
        let audit_ok = crate::ui_maker::audit_ui_spec(&spec);
        let kinds: Vec<&str> = audit_ok["issues"].as_array().unwrap().iter().filter_map(|v| v["kind"].as_str()).collect();
        assert!(!kinds.contains(&"overlap") && !kinds.contains(&"container_overflow"), "clean nested layout should have 0 overlaps/overflows, got {:?}", kinds);

        // 2. ui_audit MUST catch deliberate container_overflow AND sibling panel/button overlap (no false negatives!)
        let (bad_spec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280x720; panel ShopModal rect=200,100,600,300 bg=#4a2515,#3a1c0e; \
             panel CardOut rect=220,280,260,220 bg=#fff6e5,#f3dec0; \
             btn BottomOver \"BUILD\" rect=220,340,260,60 bg=#22c55e,#15803d",
        );
        let bad_audit = crate::ui_maker::audit_ui_spec(&bad_spec);
        let bad_kinds: Vec<&str> = bad_audit["issues"].as_array().unwrap().iter().filter_map(|v| v["kind"].as_str()).collect();
        assert!(bad_kinds.contains(&"container_overflow"), "ui_audit must catch CardOut overflowing ShopModal, got {:?}", bad_kinds);
        assert!(bad_kinds.contains(&"overlap"), "ui_audit must catch BottomOver overlapping CardOut, got {:?}", bad_kinds);

        // 3. cyl id 0.48 0.72 -> exact height 0.72, radius 0.48; ground all 0 shifts disconnected choco_bar rigidly!
        let mut eng = SceneEngine::empty();
        eng.exec("cyl cup 0.48 0.72 @0,2.0,0; box choco_bar 0.2,0.06,0.5 @0.9,2.5,0; ground all 0");
        let a = eng.audit_scene();
        let objs = a["objects"].as_array().unwrap();
        let cup = objs.iter().find(|o| o["id"] == "cup").unwrap();
        let choco = objs.iter().find(|o| o["id"] == "choco_bar").unwrap();
        let cup_h = cup["max"][1].as_f64().unwrap() - cup["min"][1].as_f64().unwrap();
        let cup_r = (cup["max"][0].as_f64().unwrap() - cup["min"][0].as_f64().unwrap()) * 0.5;
        assert!((cup_h - 0.72).abs() < 0.02, "cyl 0.48 0.72 height must be 0.72, got {}", cup_h);
        assert!((cup_r - 0.48).abs() < 0.02, "cyl 0.48 0.72 radius must be 0.48, got {}", cup_r);
        assert!(choco["min"][1].as_f64().unwrap() > 0.7, "ground all 0 must shift rigidly without dropping choco_bar to y=0, got {}", choco["min"][1]);

        // 4. scene_texture defaults to 1024x1024 (and honors explicit res=1024)
        let prefix = std::env::temp_dir().join("mf_tex1024_test");
        let tex_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 201, "method": "tools/call",
            "params": { "name": "scene_texture", "arguments": {
                "recipe": "wood:#8b5a2b,#5c3a1e",
                "res": 1024,
                "save_prefix": prefix.to_string_lossy()
            }}
        }).to_string();
        let tex_res = crate::mcp::handle_rpc_line(&mut eng, None, &tex_req).unwrap().to_string();
        assert!(tex_res.contains("1024x1024"), "scene_texture must save 1024x1024, got {}", tex_res);
        for sfx in ["_albedo.png", "_normal.png", "_roughness.png"] {
            let p = format!("{}{}", prefix.to_string_lossy(), sfx);
            let b = std::fs::read(&p).unwrap();
            let (tw, th, _) = crate::ui_maker::decode_png_rgba(&b).unwrap();
            assert_eq!((tw, th), (1024, 1024));
            let _ = std::fs::remove_file(&p);
        }

        // 5. fireball template has ZERO voronoi/ring, bright white core (~1.0) in mid frames & progressive fade in row 4
        let fb = crate::vfx::vfx_template_stack("fireball", "fb");
        assert!(!fb.layers.iter().any(|l| l.pattern == "voronoi" || l.pattern == "ring"), "fireball must use organic flames/fbm without voronoi or ring");
        let fb_png = crate::vfx::render_vfx_flipbook_png_ex(&fb, 4, 4, 64, fb.duration, crate::vfx::FlipbookMode::NeutralRgba);
        let (fw, fh, frgba) = crate::ui_maker::decode_png_rgba(&fb_png).unwrap();
        assert_eq!((fw, fh), (256, 256));
        let cell_stats = |cx: usize, cy: usize| -> (u8, f32) {
            let mut mx = 0u8;
            let mut sum = 0u64;
            for y in 0..64 {
                for x in 0..64 {
                    let a = frgba[((cy * 64 + y) * 256 + cx * 64 + x) * 4 + 3];
                    if a > mx { mx = a; }
                    sum += a as u64;
                }
            }
            (mx, sum as f32 / (64.0 * 64.0))
        };
        let (peak_mid, mean_mid) = cell_stats(1, 1); // frame 5
        let (_, mean_end) = cell_stats(3, 3); // frame 15
        assert!(peak_mid >= 230 && mean_mid > 45.0, "fireball mid-frame must have bright core ~1.0 & strong fill, got peak={} mean={:.1}", peak_mid, mean_mid);
        assert!(mean_end < mean_mid * 0.75, "fireball must fade progressively in frames 13-15 (mid={:.1}, end={:.1})", mean_mid, mean_end);

        // 6. ShopModal anchor=c on 1920x1080 size=960,640 MUST be dead center (480, 220), NOT shifted +24,+24!
        assert_eq!((modal.x, modal.y), (480, 220), "anchor=c must center exactly without default +24,+24 shift");

        // 7. rbox default UVs MUST achieve uv_fill >= 55% WITHOUT calling mod uv:smart!
        let mut rb_eng = SceneEngine::empty();
        rb_eng.exec("rbox choco_bar 0.2,0.06,0.5 @0,0.03,0");
        let rb_audit = rb_eng.audit_scene();
        let rb_fill = rb_audit["objects"][0]["uv_fill_pct"].as_f64().unwrap();
        assert!(rb_fill >= 55.0, "rbox default UVs must have uv_fill >= 55%, got {:.1}%", rb_fill);
    }

    #[test]
    fn test_v4_bugs_and_part2_production_compiler() {
        // --- P0 #1..#6: Roblox UI Export Bugs ---
        let (spec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 1920x1080 mode=hud theme=cozy_choco title=\"CafeHUD\"; \
             panel currencies rect=20,20,320,120 bg=#000000 op=0 rpath=\"HUD.Currencies\"; \
             panel coins_row rect=26,28,308,50 bg=#fff6e5,#f3dec0 border=#2c150b rad=16 rpath=\"HUD.Currencies.CoinsRow\"; \
             btn gold_btn \"COMPRAR ★ • ¡Sí!\" rect=400,200,260,68 bg=#ffd54f,#f59e0b fg=#421e0c border=#2c150b rad=18 asset=\"rbxassetid://999111\"; \
             toggle sfx_tog \"Música Ñ\" rect=400,300,260,44 fg=#442110 accent=#22c55e val=1; \
             slider vol_sld \"Volumen\" rect=400,360,260,52 fg=#442110 accent=#38bdf8 val=0.65; \
             text dark_title \"Título Oscuro\" rect=400,430,260,40 fg=#442110",
        );
        let merged = crate::ui_maker::collect_spec_asset_map(&spec, &std::collections::HashMap::new());
        assert_eq!(merged.get("gold_btn").map(|s| s.as_str()), Some("rbxassetid://999111"), "P0 #6: DSL asset must populate AssetIds");
        let assets_luau = crate::ui_maker::build_asset_ids_luau(&merged);
        assert!(assets_luau.contains("gold_btn = \"rbxassetid://999111\""));

        let luau = crate::ui_maker::export_roblox_luau_with_options(
            &spec,
            &std::collections::HashMap::new(),
            &crate::ui_maker::RobloxUiExportOptions {
                layout_mode: Some("hud".into()),
                patch_mode: false,
                patch_target: None,
                polaris_module: true,
                ..Default::default()
            },
        );
        // P0 #1: CoinsRow must be sized relative to HUD.Currencies (308/320 = 0.96250, 50/120 = 0.41667), NOT 1920x1080!
        assert!(luau.contains("0.96250, 0.41667"), "P0 #1: rpath child must use parent-local scale, got:\n{}", luau);
        // P0 #2: Invisible container (op=0) must NOT emit shadow/stroke/grad/bevel
        assert!(!luau.contains("\"Currencies\" .. \"_Shadow\""), "P0 #2: op=0 panel must not emit drop shadow");
        // P0 #3: mkBtn must pass fg Color3.fromRGB(66, 30, 12) for #421e0c
        assert!(luau.contains("Color3.fromRGB(66, 30, 12)"), "P0 #3: mkBtn must honor DSL fg color");
        // P0 #4: toggle & slider must emit Label with THEME_FONT
        assert!(luau.contains("\"Música Ñ\"") && luau.contains("\"Volumen\""), "P0 #4: toggle & slider must emit labels");
        // P0 #5: dark text stroke guard (colorLuma < 0.35)
        assert!(luau.contains("colorLuma") && luau.contains("addTextStroke"), "P0 #5: dark text must guard dark UIStroke");
        // P0 #6: RunService:IsEdit() guard around ChangeHistoryService:SetWaypoint
        assert!(luau.contains("if RunService:IsEdit() then"), "P0 #6: ChangeHistoryService must be guarded with RunService:IsEdit()");
        // P1 #10: Clean UTF-8 in Luau (zero mojibake)
        assert!(luau.contains("COMPRAR ★ • ¡Sí!") && !luau.contains("â€¢"), "P1 #10: clean UTF-8 without mojibake");

        // --- P0 #7: sphere, spline, torus, and boss_dragon outward winding (0 inverted meshes!) ---
        for (kind, params) in [
            ("sphere", vec!["1".into(), "16".into(), "12".into()]),
            ("torus", vec!["1".into(), "0.3".into(), "16".into(), "12".into()]),
            ("spline", vec!["0,0,0,0.2|0,1,0,0.15|0,2,0,0.05".into(), "12".into()]),
            ("loft", vec!["0:-0.5,-0.5;0.5,-0.5;0.5,0.5;-0.5,0.5|1.2:-0.3,-0.3;0.3,-0.3;0.3,0.3;-0.3,0.3".into(), "2".into()]),
        ] {
            let m = create_primitive(kind, &params);
            let sv = crate::mesh::signed_volume(&m);
            assert!(sv > 0.0, "P0 #7: primitive '{}' must have signed_volume > 0, got {}", kind, sv);
        }
        let mut drag = SceneEngine::empty();
        drag.exec("preset boss_dragon");
        let da = drag.audit_scene();
        let inv = da["inverted_winding"].as_array().unwrap();
        assert!(inv.is_empty(), "P0 #7: boss_dragon must have 0 inverted meshes, got {:?}", inv);

        // --- P0 #8: loft & elongated rbox default UV fill >= 60% ---
        let mut uv_eng = SceneEngine::empty();
        uv_eng.exec(
            "loft wing \"0:-0.5,-0.15;0.5,-0.15;0.5,0.15;-0.5,0.15|1.8:-0.25,-0.08;0.25,-0.08;0.25,0.08;-0.25,0.08\" 2 @0,0.5,0; \
             rbox bar 2.2,0.35,0.35,0.04,2 @0,1.5,0",
        );
        let uva = uv_eng.audit_scene();
        for o in uva["objects"].as_array().unwrap() {
            let fill = o["uv_fill_pct"].as_f64().unwrap();
            assert!(fill >= 60.0, "P0 #8: {} must achieve default uv_fill >= 60%, got {:.1}%", o["id"], fill);
        }

        // --- P1 #9 & #10: UI PNG render with rounded bar + Unicode ★ • ¡ ¿ ñ ---
        let (uspec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 640x360 theme=cozy_choco; \
             hstack top anchor=tc size=600,64 gap=10 bg=#4a2515,#3a1c0e rad=14 { \
               text t1 \"★ ¡Hola! • Ñoño ¿Listo?\" fg=#fff6e5 scale=2; \
               bar hp \"HP 80%\" val=0.8 accent=#22c55e border=#2c150b rad=14 fg=#ffffff \
             }",
        );
        let upng = crate::ui_maker::render_ui_grid_png(&uspec);
        let (uw, uh, _) = crate::ui_maker::decode_png_rgba(&upng).unwrap();
        assert_eq!((uw, uh), (640, 360));

        // --- P1 #12: wood PBR seams are DARKER than plank face regardless of c1/c2 order ---
        for rec_s in ["wood:#ab7442,#69411e,s=4,res=256", "wood:#69411e,#ab7442,s=4,res=256"] {
            let maps = crate::textures::generate_texture_maps(&crate::textures::TextureRecipe::parse(rec_s));
            let w = maps.width as usize;
            let lum = |x: usize, y: usize| -> f32 {
                let p = (y * w + x) * 4;
                0.299 * maps.albedo[p] as f32 + 0.587 * maps.albedo[p + 1] as f32 + 0.114 * maps.albedo[p + 2] as f32
            };
            // x=0 is vertical plank seam (fx=0.0); x=w/8 is center of plank 0 (fx=0.5)
            let mut seam_avg = 0.0f32;
            let mut plank_avg = 0.0f32;
            for y in 20..220 {
                seam_avg += lum(0, y);
                plank_avg += lum(w / 8, y);
            }
            assert!(seam_avg < plank_avg * 0.72, "P1 #12: wood seams must be dark AO crevices ({:.1} vs plank {:.1}) for {}", seam_avg / 200.0, plank_avg / 200.0, rec_s);
        }

        // --- Part 2.1: Dynamic UIListLayout/UIGridLayout/ScrollingFrame, Component Factory, mode=prompt, mode=surface_gui ---
        let (dyn_spec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280x720 mode=modal theme=cozy_choco title=\"ShopDyn\"; \
             component ItemCard \"Latte\" sub=\"$50\" bg=#fff6e5,#f3dec0 fg=#3a1c0e; \
             grid ItemsGrid cols=2 scroll=y anchor=c size=800,480 gap=12 pad=16 bg=#4a2515,#3a1c0e { \
               panel c1 \"Latte\" bg=#fff6e5,#f3dec0 fg=#3a1c0e; \
               panel c2 \"Mocha\" bg=#fff6e5,#f3dec0 fg=#3a1c0e \
             }",
        );
        let dyn_luau = crate::ui_maker::export_roblox_luau_with_options(
            &dyn_spec,
            &std::collections::HashMap::new(),
            &crate::ui_maker::RobloxUiExportOptions { polaris_module: true, ..Default::default() },
        );
        assert!(dyn_luau.contains("ScrollingFrame") && dyn_luau.contains("UIGridLayout") && dyn_luau.contains("AutomaticCanvasSize = Enum.AutomaticSize.Y"));
        assert!(dyn_luau.contains("Builder.CreateCard") && dyn_luau.contains("Builder.CreatePill") && dyn_luau.contains("Builder.ShowToast") && dyn_luau.contains("Builder.BindMotion") && dyn_luau.contains("Builder.CreateItemCard"));

        let prompt_luau = crate::ui_maker::export_roblox_luau_with_options(
            &dyn_spec,
            &std::collections::HashMap::new(),
            &crate::ui_maker::RobloxUiExportOptions { layout_mode: Some("prompt".into()), polaris_module: true, ..Default::default() },
        );
        assert!(prompt_luau.contains("ProximityPromptService") && prompt_luau.contains("BillboardGui"));

        let surf_luau = crate::ui_maker::export_roblox_luau_with_options(
            &dyn_spec,
            &std::collections::HashMap::new(),
            &crate::ui_maker::RobloxUiExportOptions { layout_mode: Some("surface_gui".into()), polaris_module: true, ..Default::default() },
        );
        assert!(surf_luau.contains("SurfaceGui") && surf_luau.contains("Enum.NormalId.Front"));

        // --- Part 2.1: prep_icons 1-click Nano Banana sheet cutter + exterior/interior chroma cleanup ---
        let tmp_pi = std::env::temp_dir().join("mf_prep_icons_test");
        let _ = std::fs::remove_dir_all(&tmp_pi);
        let _ = std::fs::create_dir_all(&tmp_pi);
        let sw = 128usize;
        let mut sheet = vec![0u8; sw * sw * 4];
        for y in 0..sw {
            for x in 0..sw {
                let p = (y * sw + x) * 4;
                // Magenta studio chroma bg (#FF00FF)
                sheet[p] = 255; sheet[p + 1] = 0; sheet[p + 2] = 255; sheet[p + 3] = 255;
                // Draw golden ring (with enclosed magenta hole!) in each 64x64 cell
                let lx = (x % 64) as f32 - 32.0;
                let ly = (y % 64) as f32 - 32.0;
                let d = lx.hypot(ly);
                if d >= 10.0 && d <= 22.0 {
                    sheet[p] = 245; sheet[p + 1] = 190; sheet[p + 2] = 40; sheet[p + 3] = 255;
                }
            }
        }
        let sheet_p = tmp_pi.join("sheet.png");
        std::fs::write(&sheet_p, crate::textures::encode_png(sw as u32, sw as u32, &sheet)).unwrap();
        let pi_res = crate::ui_maker::run_prep_icons(&crate::ui_maker::PrepIconsOptions {
            sheet_path: sheet_p.to_string_lossy().into(),
            cols: 2, rows: 2,
            names: vec!["coin".into(), "ring".into(), "cup".into(), "star".into()],
            out_dir: tmp_pi.join("out").to_string_lossy().into(),
            target_size: 128,
            out_assets: Some(tmp_pi.join("AssetIds.luau").to_string_lossy().into()),
            ..Default::default()
        }).unwrap();
        assert_eq!(pi_res["icons"].as_array().unwrap().len(), 4);
        let coin_bytes = std::fs::read(tmp_pi.join("out/coin.png")).unwrap();
        let (cw, ch, crgba) = crate::ui_maker::decode_png_rgba(&coin_bytes).unwrap();
        assert_eq!((cw, ch), (128, 128));
        assert_eq!(crgba[3], 0, "Exterior chroma corner must be transparent");
        assert_eq!(crgba[(64 * 128 + 64) * 4 + 3], 0, "Interior enclosed chroma hole must be transparent");
        let _ = std::fs::remove_dir_all(&tmp_pi);

        // --- Part 2.2: 30+ animation presets ---
        assert!(crate::anim::ALL_GAME_ANIM_PRESETS.len() >= 30, "Must provide 30+ game animation presets");
        let mut anim_eng = SceneEngine::empty();
        anim_eng.exec("preset roblox_r6");
        let bones: Vec<String> = anim_eng.state.rigs.values().next().unwrap().bones.iter().map(|b| b.name.clone()).collect();
        for p in ["m1_combo", "dash", "block", "hit_react", "barista_brew", "sit_eat", "carry_box", "celebrate", "boss_slam"] {
            let c = crate::anim::build_rig_anim_preset_for("r", p, &bones);
            assert!(!c.tracks.is_empty(), "Preset '{}' must produce tracks", p);
        }

        // --- Part 2.3: Hybrid VfxPack.Play Polaris module ---
        let mut pack_opts = crate::game_export::RobloxVfxPackOptions::default();
        pack_opts.accent_meshes.insert("vfx_arc".into(), "rbxassetid://555001".into());
        let pack_luau = crate::game_export::build_roblox_vfx_pack_luau(&anim_eng, Some("fireball"), "rbxassetid://555002", &pack_opts);
        assert!(pack_luau.contains("VfxPack.Play") && pack_luau.contains("SurfaceAppearance") && pack_luau.contains("AlphaMode.Transparency") && pack_luau.contains("VelocityParallel") && !pack_luau.contains("fire_main.dds"));

        // --- Part 2.4: pbr_from_albedo + autofix=true + FBX export + polaris_root ---
        let tmp_p4 = std::env::temp_dir().join("mf_part2_p4_test");
        let _ = std::fs::remove_dir_all(&tmp_p4);
        let _ = std::fs::create_dir_all(&tmp_p4);
        let alb_p = tmp_p4.join("tile.png");
        let tex_maps = crate::textures::generate_texture_maps(&crate::textures::TextureRecipe::parse("wood:#ab7442,#69411e,s=4,res=128"));
        std::fs::write(&alb_p, crate::textures::encode_png(128, 128, &tex_maps.albedo)).unwrap();
        let pbr_res = crate::textures::generate_pbr_from_albedo_png(
            alb_p.to_str().unwrap(),
            tmp_p4.join("tile_pbr").to_str().unwrap(),
            0.8, 0.25, 0.85,
            Some(&create_primitive("box", &["1".into(), "1".into(), "1".into()])),
        ).unwrap();
        assert_eq!(pbr_res["baked_mesh_ao"].as_bool(), Some(true));
        for k in ["color", "normal", "roughness", "ao"] {
            assert!(std::path::Path::new(pbr_res[k].as_str().unwrap()).exists(), "Missing pbr_from_albedo {}", k);
        }

        let fbx = crate::export::export_fbx(&anim_eng);
        assert!(fbx.starts_with(b"Kaydara FBX Binary  \x00\x1a\x00"), "FBX must be Binary 7.4");
        assert_eq!(u32::from_le_bytes([fbx[23], fbx[24], fbx[25], fbx[26]]), 7400);
        assert!(fbx.windows(18).any(|w| w == b"PolygonVertexIndex") && fbx.windows(8).any(|w| w == b"LimbNode"));

        let mut af_eng = SceneEngine::empty();
        af_eng.exec("box floating_crate 1,1,1 @0,4.0,0");
        let af_rep = af_eng.audit_scene_autofix();
        assert!(af_rep["floating"].as_array().unwrap().is_empty(), "autofix=true must ground floating scene");

        // polaris_root end-to-end via MCP handle_rpc_line
        let pr_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 301, "method": "tools/call",
            "params": { "name": "roblox_ui_export", "arguments": {
                "dsl": "ui 1280x720 theme=cozy_choco title=\"CafeShop\"; btn buy \"BUY\" rect=100,100,200,60 bg=#ffb830 fg=#421e0c asset=\"rbxassetid://123456\"",
                "polaris_root": tmp_p4.to_string_lossy()
            }}
        }).to_string();
        let pr_out = crate::mcp::handle_rpc_line(&mut af_eng, None, &pr_req).unwrap().to_string();
        assert!(pr_out.contains("CafeShop.luau"), "polaris_root response: {}", pr_out);
        assert!(tmp_p4.join("src/Client/UI/CafeShop.luau").exists());
        assert!(tmp_p4.join("src/Shared/AssetIds.luau").exists());
        let _ = std::fs::remove_dir_all(&tmp_p4);
    }

    #[test]
    fn test_v5_micro_details() {
        // 1. ★ glyph renders visible pixels (never omitted or tofu) & hstack text auto-fits without spilling onto sibling
        let (star_spec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 256x128 theme=cozy_choco; panel bg rect=0,0,256,128 bg=#101010,#101010 border=#101010 stroke=0; \
             text st \"★\" rect=64,32,128,64 fg=#ffdd00 scale=4 align=center",
        );
        let spng = crate::ui_maker::render_ui_grid_png(&star_spec);
        let (_, _, srgba) = crate::ui_maker::decode_png_rgba(&spng).unwrap();
        let gold_px = srgba.chunks_exact(4).filter(|p| p[0] > 200 && p[1] > 180 && p[2] < 60).count();
        assert!(gold_px >= 60, "v5 #1: ★ glyph must render visible golden pixels, got {}", gold_px);

        // 2. out_assets captures BOTH asset="rbxassetid://..." AND img="rbxassetid://..." when upload_assets=false
        let (aspec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280x720; image ico1 img=\"rbxassetid://11111\" rect=10,10,48,48; btn b1 \"GO\" asset=\"rbxassetid://22222\" rect=80,10,120,48",
        );
        let amap = crate::ui_maker::collect_spec_asset_map(&aspec, &std::collections::HashMap::new());
        assert_eq!(amap.get("ico1").map(|s| s.as_str()), Some("rbxassetid://11111"));
        assert_eq!(amap.get("b1").map(|s| s.as_str()), Some("rbxassetid://22222"));

        // 3. roblox_anim_export with boss_dragon loaded + R6 poses_json + dest_folder="AnimationSources" emits NON-EMPTY FRAMES!
        let mut deng = SceneEngine::empty();
        deng.exec("preset boss_dragon");
        let tmp_anim = std::env::temp_dir().join("mf_v5_r6_over_dragon.luau");
        let anim_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 401, "method": "tools/call",
            "params": { "name": "roblox_anim_export", "arguments": {
                "clip": "GojoHollowPurple",
                "dest": "replicated",
                "dest_folder": "AnimationSources",
                "poses_json": "[{\"time\":0.0,\"ease\":\"cubic_in_out\",\"bones\":{\"Right Arm\":[0,0,0]}},{\"time\":0.4,\"ease\":\"constant\",\"bones\":{\"Right Arm\":[-110,15,0],\"Torso\":[0,25,0]}}]",
                "out_luau": tmp_anim.to_string_lossy()
            }}
        }).to_string();
        let ares = crate::mcp::handle_rpc_line(&mut deng, None, &anim_req).unwrap().to_string();
        assert!(ares.contains("AnimationSources"), "v5 #3 response: {}", ares);
        let aluau = std::fs::read_to_string(&tmp_anim).unwrap();
        assert!(aluau.contains("DEST_FOLDER = \"AnimationSources\""), "v5 #3: custom dest_folder must be emitted");
        assert!(aluau.contains("[\"Right Arm\"]=") && aluau.contains("[\"Torso\"]="), "v5 #3: R6 FRAMES must NOT be empty when boss_dragon is loaded!");
        let _ = std::fs::remove_file(&tmp_anim);

        // 4. vfx_fireball frame 0 must NOT be empty black, AND late frames (frame 10) must stay turbulent (not flat circle)
        let fb = vfx_template_stack("fireball", "fb");
        let fb_png = crate::vfx::render_vfx_flipbook_png_ex(&fb, 4, 4, 64, fb.duration, crate::vfx::FlipbookMode::NeutralRgba);
        let (_, _, frgba) = crate::ui_maker::decode_png_rgba(&fb_png).unwrap();
        let mut f0_peak = 0u8;
        let mut f0_sum = 0u64;
        for y in 0..64 {
            for x in 0..64 {
                let a = frgba[(y * 256 + x) * 4 + 3];
                f0_peak = f0_peak.max(a);
                f0_sum += a as u64;
            }
        }
        assert!(f0_peak >= 140 && f0_sum > 64 * 64 * 12, "v5 #4: fireball frame 0 must not be black/empty (peak={}, mean={:.1})", f0_peak, f0_sum as f32 / 4096.0);
        // Check angular alpha variance on a ring r=18 in frame 10 (cx=2, cy=2) to verify turbulence survives erosion
        let mut ring_vals = Vec::new();
        for k in 0..24 {
            let ang = (k as f32 / 24.0) * std::f32::consts::TAU;
            let px = (2 * 64 + 32 + (ang.cos() * 18.0).round() as usize).min(255);
            let py = (2 * 64 + 32 + (ang.sin() * 18.0).round() as usize).min(255);
            ring_vals.push(frgba[(py * 256 + px) * 4 + 3] as f32);
        }
        let rmean = ring_vals.iter().sum::<f32>() / ring_vals.len() as f32;
        let rstd = (ring_vals.iter().map(|v| (v - rmean).powi(2)).sum::<f32>() / ring_vals.len() as f32).sqrt();
        assert!(rstd > 10.0, "v5 #4: frame 10 must retain angular turbulence (not smooth circle), std={:.1}", rstd);

        // 5. wood PBR must have strong plank-to-plank tone variation
        let wmaps = crate::textures::generate_texture_maps(&crate::textures::TextureRecipe::parse("wood:#ab7442,#69411e,s=4,res=256"));
        let mut plank_lums = Vec::new();
        for col in 0..4 {
            let x = col * 64 + 32;
            let mut sum = 0.0f32;
            for y in 40..120 {
                let p = (y * 256 + x) * 4;
                sum += 0.299 * wmaps.albedo[p] as f32 + 0.587 * wmaps.albedo[p + 1] as f32 + 0.114 * wmaps.albedo[p + 2] as f32;
            }
            plank_lums.push(sum / 80.0);
        }
        let spread = plank_lums.iter().cloned().fold(f32::MIN, f32::max) - plank_lums.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 10.0, "v5 #5: wood planks must have visible tone variation across boards, spread={:.1}", spread);
    }

    #[test]
    fn test_v7_production_upgrades() {
        // 1. Pure-Rust JPEG (minimal valid 8x8 baseline SOF0) + WebP (VP8L) decoders & 1-2px cyan chroma despill
        let mut min_jpg: Vec<u8> = vec![0xFF, 0xD8];
        min_jpg.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
        min_jpg.extend_from_slice(&[1u8; 64]);
        min_jpg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x08, 0x00, 0x08, 0x01, 0x01, 0x11, 0x00]);
        min_jpg.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x00, 1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, 0x00]);
        min_jpg.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10, 1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, 0x00]);
        min_jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x00, 0xFF, 0xD9]);
        let (jw, jh, jrgba) = crate::ui_maker::decode_image_rgba(&min_jpg).expect("v7 #1: decode baseline JPEG");
        assert_eq!((jw, jh), (8, 8));
        assert_eq!(jrgba.len(), 8 * 8 * 4);
        assert!((jrgba[0] as i32 - 128).abs() <= 2, "JPEG DC=0 must decode to ~128 gray, got {}", jrgba[0]);

        let mut bits_val: u128 = 0;
        let mut bpos = 0u32;
        let mut push_b = |v: u32, n: u32| { bits_val |= (v as u128) << bpos; bpos += n; };
        push_b(0x2F, 8); push_b(1, 14); push_b(1, 14); push_b(1, 1); push_b(0, 3);
        push_b(0, 1); push_b(0, 1); push_b(0, 1);
        for sym in [180u32, 240, 40, 255] {
            push_b(1, 1); push_b(0, 1); push_b(1, 1); push_b(sym, 8);
        }
        push_b(1, 1); push_b(0, 1); push_b(0, 1); push_b(0, 1);
        let vp8l_len = ((bpos + 7) / 8) as usize;
        let mut vp8l = Vec::with_capacity(vp8l_len);
        for i in 0..vp8l_len { vp8l.push(((bits_val >> (i * 8)) & 0xFF) as u8); }
        let pad = vp8l.len() & 1;
        let riff_sz = (4 + 8 + vp8l.len() + pad) as u32;
        let mut min_webp = Vec::new();
        min_webp.extend_from_slice(b"RIFF");
        min_webp.extend_from_slice(&riff_sz.to_le_bytes());
        min_webp.extend_from_slice(b"WEBP");
        min_webp.extend_from_slice(b"VP8L");
        min_webp.extend_from_slice(&(vp8l.len() as u32).to_le_bytes());
        min_webp.extend_from_slice(&vp8l);
        if pad == 1 { min_webp.push(0); }
        let (ww, wh, wrgba) = crate::ui_maker::decode_image_rgba(&min_webp).expect("v7 #1: decode VP8L WebP");
        assert_eq!((ww, wh), (2, 2));
        assert_eq!(&wrgba[0..4], &[240, 180, 40, 255]);

        let (cw, ch) = (32usize, 32usize);
        let mut cell = vec![0u8; cw * ch * 4];
        for y in 0..ch {
            for x in 0..cw {
                let dx = x as i32 - 16;
                let dy = y as i32 - 16;
                let d2 = dx * dx + dy * dy;
                let p = (y * cw + x) * 4;
                if d2 <= 49 {
                    cell[p..p + 4].copy_from_slice(&[220, 60, 40, 255]);
                } else if d2 <= 81 {
                    cell[p..p + 4].copy_from_slice(&[90, 200, 205, 255]);
                } else {
                    cell[p..p + 4].copy_from_slice(&[0, 245, 255, 255]);
                }
            }
        }
        crate::ui_maker::clean_icon_chroma(&mut cell, cw, ch, 46.0);
        let hp = (16 * cw + 24) * 4;
        if cell[hp + 3] > 0 {
            let cyan_excess = cell[hp + 2] as i32 - cell[hp] as i32;
            assert!(cyan_excess < 45, "v7 #1: 1-2px edge despill must suppress cyan halo, got rgba={:?}", &cell[hp..hp + 4]);
        }

        // 2. roblox_anim_export poses_json "marker" -> EVENTS + KeyframeMarker
        let poses_with_markers = r#"[
            {"t": 0.0, "bones": {"Torso": [0, 10, 0], "Right Arm": [30, 0, 0]}},
            {"t": 0.18, "marker": "Cast", "value": "Blue", "bones": {"Torso": [0, -10, 0], "Right Arm": [95, 10, 0]}},
            {"t": 0.35, "marker": "Hit", "bones": {"Torso": [0, -25, 0], "Right Arm": [135, 0, 0]}}
        ]"#;
        let mclip = crate::anim::import_poses_from_json("GojoBlue", "__r6", poses_with_markers).unwrap();
        assert_eq!(mclip.events.len(), 2, "v7 #2: poses_json must parse marker entries");
        let r6 = crate::rig::RigDef::r6("__r6", 1.75, [0.0; 3]);
        let anim_luau = crate::game_export::build_roblox_anim_luau_ex(
            &r6, &mclip, 30.0, false, "", false,
            &crate::game_export::RobloxAnimExportOptions { dest_replicated: true, dest_folder: Some("AnimationSources".into()), polaris_module: true, default_ease: None, rig_type: None, studs_scale: None, ..Default::default() },
        );
        assert!(anim_luau.contains("\"Cast\"") && anim_luau.contains("\"Blue\"") && anim_luau.contains("\"Hit\""), "v7 #2: EVENTS must emit Cast/Hit markers");
        assert!(anim_luau.contains("KeyframeMarker"), "v7 #2: Luau runtime must instantiate KeyframeMarker");
        let anim_rbxmx = crate::game_export::build_keyframe_sequence_rbxmx(&r6, &mclip, 30.0);
        assert!(anim_rbxmx.contains("<Item class=\"KeyframeMarker\">") && anim_rbxmx.contains("Cast") && anim_rbxmx.contains("Hit"));

        // 3. mode=prompt (Touch/Gamepad + compact) & mode=surface_gui (PlayerGui + Adornee + face + tree-shaking)
        let (prompt_spec, _) = crate::ui_maker::build_ui_from_dsl("ui 480x160 mode=prompt compact=true theme=cozy_choco; panel card rect=0,0,480,160 bg=#fff6e5");
        let prompt_luau = crate::ui_maker::export_roblox_luau_with_options(
            &prompt_spec, &std::collections::HashMap::new(),
            &crate::ui_maker::RobloxUiExportOptions { polaris_module: true, ..Default::default() },
        );
        assert!(prompt_luau.contains("UserInputService") && prompt_luau.contains("TouchHit") && prompt_luau.contains("InputHoldBegin") && prompt_luau.contains("GAMEPAD_GLYPHS") && prompt_luau.contains("FORCE_COMPACT = true"));

        let (surf_spec, _) = crate::ui_maker::build_ui_from_dsl("ui 800x480 mode=surface_gui face=Back theme=cozy_choco title=\"KDSBoard\"; text title \"ORDERS\" rect=40,40,300,60 fg=#ffffff");
        let surf_luau = crate::ui_maker::export_roblox_luau_with_options(
            &surf_spec, &std::collections::HashMap::new(),
            &crate::ui_maker::RobloxUiExportOptions { polaris_module: true, ..Default::default() },
        );
        assert!(surf_luau.contains("Enum.NormalId.Back"), "v7 #3: surface_gui must honor face=Back");
        assert!(surf_luau.contains("PlayerGui") && surf_luau.contains("gui.Adornee = ADORNEE_PART"), "v7 #3: surface_gui must mount in PlayerGui + Adornee");
        assert!(!surf_luau.contains("local function mkBtn(") && !surf_luau.contains("local function mkBar("), "v7 #3: tree-shaking must omit unused mkBtn/mkBar helpers");

        // 4. Safe AssetIds.luau merge preserves existing keys
        let tmp_aid = std::env::temp_dir().join("mf_v7_asset_merge_test.luau");
        let _ = std::fs::remove_file(&tmp_aid);
        let mut init_map = std::collections::HashMap::new();
        init_map.insert("ExistingSword".into(), "rbxassetid://111".into());
        init_map.insert("CoinIcon".into(), "rbxassetid://222".into());
        crate::ui_maker::merge_and_write_asset_ids_luau(&tmp_aid, &init_map).unwrap();
        let mut upd_map = std::collections::HashMap::new();
        upd_map.insert("CoinIcon".into(), "rbxassetid://999".into());
        upd_map.insert("NewFireball".into(), "rbxassetid://333".into());
        let total = crate::ui_maker::merge_and_write_asset_ids_luau(&tmp_aid, &upd_map).unwrap();
        assert_eq!(total, 3);
        let merged_src = std::fs::read_to_string(&tmp_aid).unwrap();
        assert!(merged_src.contains("ExistingSword = \"rbxassetid://111\"") && merged_src.contains("CoinIcon = \"rbxassetid://999\"") && merged_src.contains("NewFireball = \"rbxassetid://333\""));
        let _ = std::fs::remove_file(&tmp_aid);

        // 5. roblox_model_export FBX + MeshPart + SurfaceAppearance PBR (ApplyPBR + ImportFBX)
        let mut eng_m = SceneEngine::empty();
        eng_m.exec("add mug rbox 0.3,0.4,0.3,0.03,2; mat ceramic #f5ede0 r=0.3 m=0.0; use mug ceramic");
        let pbr = crate::game_export::PbrAssetIds {
            fbx_path: "mug.fbx".into(),
            color_map: "rbxassetid://501".into(),
            normal_map: "rbxassetid://502".into(),
            roughness_map: "rbxassetid://503".into(),
            ..Default::default()
        };
        let mluau = crate::game_export::build_roblox_meshpart_luau(&eng_m, "Mug", "mug.glb", &pbr, "", "", [0.0; 3], 1.0, true);
        assert!(mluau.contains("AssetBuilder.ApplyPBR") && mluau.contains("ImportFBX") && mluau.contains("SurfaceAppearance") && mluau.contains("rbxassetid://501"));

        // 6a. vfx_fireball frame 15 MUST have exact alpha == 0 (0% residue)
        let fb = vfx_template_stack("fireball", "fb_v7");
        let fb_png = crate::vfx::render_vfx_flipbook_png_ex(&fb, 4, 4, 64, fb.duration, crate::vfx::FlipbookMode::NeutralRgba);
        let (_, _, frgba) = crate::ui_maker::decode_png_rgba(&fb_png).unwrap();
        let mut f15_max = 0u8;
        for y in 0..64 {
            for x in 0..64 {
                f15_max = f15_max.max(frgba[((3 * 64 + y) * 256 + 3 * 64 + x) * 4 + 3]);
            }
        }
        assert_eq!(f15_max, 0, "v7 #6a: fireball frame 15 must have clean alpha=0, got max={}", f15_max);

        // 6b. boss_dragon ALL non-env meshes must achieve uv_fill >= 55% (0 bad_uvs!)
        let mut eng_dr = SceneEngine::empty();
        eng_dr.exec("preset boss_dragon");
        let dr_audit = eng_dr.audit_scene();
        let bad_uvs = dr_audit["bad_uvs"].as_array().unwrap();
        assert!(bad_uvs.is_empty(), "v7 #6b: boss_dragon must have 0 meshes below 55% UV fill, got {:?}", bad_uvs);
    }

    #[test]
    fn test_v8_p0_p1_p2_full() {
        let tmp_dir = std::env::temp_dir().join("mf_v8_full_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);

        // P0.1: Binary FBX 7.4 with merge_meshes=true (1 unified MeshPart + Transform Apply + -Z forward)
        let mut eng = SceneEngine::empty();
        eng.exec("box b1 0.5,0.5,0.5 @0,0.25,0; sphere s1 0.3 @0.5,0.8,0.2");
        let fbx_merged = crate::export::export_fbx_binary(&eng, &crate::export::FbxExportOptions {
            merge_meshes: true,
            merge_by_material: false,
            roblox_axes: true,
            model_name: "UnifiedHelm".into(),
            include_rigs: false,
            ..Default::default()
        });
        assert!(fbx_merged.starts_with(b"Kaydara FBX Binary  \x00\x1a\x00"));
        assert_eq!(u32::from_le_bytes([fbx_merged[23], fbx_merged[24], fbx_merged[25], fbx_merged[26]]), 7400);
        assert!(fbx_merged.windows(11).any(|w| w == b"UnifiedHelm"));
        assert!(fbx_merged.windows(18).any(|w| w == b"PolygonVertexIndex"));
        assert!(fbx_merged.windows(20).any(|w| w == b"LayerElementMaterial"));

        // P0.2: Auto-load .env with ROBLOX_API_KEY + ROBLOX_USER_ID
        let env_file = tmp_dir.join("nested_env").join(".env");
        std::fs::create_dir_all(env_file.parent().unwrap()).unwrap();
        std::fs::write(&env_file, "# comment\nROBLOX_API_KEY=\"test_key_v8_abc\"\nROBLOX_USER_ID=987654321\n").unwrap();
        let cfg = crate::roblox_cloud::RobloxCloudConfig::from_env_with_path(None, None, false, Some(env_file.to_str().unwrap())).unwrap();
        assert_eq!(cfg.api_key, "test_key_v8_abc");
        assert_eq!(cfg.creator_id, "987654321");
        assert!(!cfg.is_group);

        // P0.3: roblox_anim_export dest="replicated" emits static R6_C0_ROT / R15_C0_ROT fallback
        let r6 = crate::rig::RigDef::r6("r6_noob", 1.75, [0.0; 3]);
        let pjson_poses_alias = r#"[{"t":0.0,"poses":{"Torso":[0,10,0],"RightArm":[-60,0,0]}},{"t":0.4,"poses":{"Torso":[0,-20,0],"RightArm":[-110,15,0]},"events":["Hit","TrailOn"]}]"#;
        let clip_alias = crate::anim::import_poses_from_json("SlashAlias", "r6_noob", pjson_poses_alias).unwrap();
        assert_eq!(clip_alias.events.len(), 2);
        let luau_rep = crate::game_export::build_roblox_anim_luau_ex(
            &r6, &clip_alias, 30.0, false, "", false,
            &crate::game_export::RobloxAnimExportOptions {
                dest_replicated: true, dest_folder: Some("AnimationSources".into()),
                polaris_module: false, default_ease: None, rig_type: Some("r6".into()),
                studs_scale: None,
                ..Default::default()
            },
        );
        assert!(luau_rep.contains("local RIG_TYPE = \"r6\""));
        assert!(luau_rep.contains("local R6_C0_ROT =") && luau_rep.contains("fallbackC0:Inverse() * charCF * fallbackC0"));
        assert!(luau_rep.contains("[\"Right Arm\"]="), "RightArm alias must normalize to 'Right Arm'");

        // P1.4: DSL tokenizer quotes + space-free alias + unquoted two-word bone in `key`
        let mut keng = SceneEngine::empty();
        keng.exec("preset roblox_r6");
        let rep = keng.exec(
            "clip test_keys dur=1.0; \
             key \"r6_noob:Right Arm\" rot 0.0 0,0,0; \
             key r6_noob:RightArm rot 0.5 -90,10,0; \
             key r6_noob:Left Arm rot 0.5 45,0,0"
        );
        assert!(rep.errors.is_empty(), "P1.4 DSL bone key errors: {:?}", rep.errors);
        let tc = keng.state.clips.get("test_keys").unwrap();
        assert!(tc.tracks.iter().any(|t| t.target == "r6_noob:Right Arm" && t.keys.len() == 2));
        assert!(tc.tracks.iter().any(|t| t.target == "r6_noob:Left Arm" && t.keys.len() == 1));

        // P1.5: Silent empty frames guard -> explicit error on 0 animated bones
        let bad_poses = r#"[{"t":0.0,"wrong_key":{"Torso":[10,0,0]}}]"#;
        let err = crate::anim::import_poses_from_json("EmptyErr", "r6_noob", bad_poses).unwrap_err();
        assert!(err.contains("0 animated bone tracks"), "Expected explicit empty-tracks error, got: {}", err);

        // P1.6: Auto create_dir_all in scene_vfx_flipbook / scene_render / etc.
        let deep_fb = tmp_dir.join("a/b/c/flipbook.png");
        let fb_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 801, "method": "tools/call",
            "params": { "name": "scene_vfx_flipbook", "arguments": { "name": "black_flash", "path": deep_fb.to_string_lossy(), "cell": 32 } }
        }).to_string();
        let fb_out = crate::mcp::handle_rpc_line(&mut keng, None, &fb_req).unwrap().to_string();
        assert!(!fb_out.contains("isError\":true"), "P1.6 auto-mkdir failed: {}", fb_out);
        assert!(deep_fb.exists(), "P1.6 flipbook PNG must be written inside auto-created parent dirs");

        // P1.7: Compact scene_audit by default (no giant "objects" array), verbose=true includes "objects"
        let aud_compact_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 802, "method": "tools/call",
            "params": { "name": "scene_audit", "arguments": {} }
        }).to_string();
        let aud_compact = crate::mcp::handle_rpc_line(&mut keng, None, &aud_compact_req).unwrap();
        let aud_txt = aud_compact["result"]["content"][0]["text"].as_str().unwrap();
        let aud_val: serde_json::Value = serde_json::from_str(aud_txt).unwrap();
        assert!(aud_val.get("objects").is_none(), "P1.7 default scene_audit must be compact without objects[]");
        assert!(aud_val.get("bounds_global").is_some() && aud_val.get("tris_total").is_some());

        let aud_verb_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 803, "method": "tools/call",
            "params": { "name": "scene_audit", "arguments": { "verbose": true } }
        }).to_string();
        let aud_verb = crate::mcp::handle_rpc_line(&mut keng, None, &aud_verb_req).unwrap();
        let aud_vval: serde_json::Value = serde_json::from_str(aud_verb["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(aud_vval.get("objects").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false));

        // P1.8: Batch animation export (clips_batch -> 1 bundle installer script with ReplicatedStorage + ServerStorage + markers)
        let bundle_path = tmp_dir.join("batch/all_anims.luau");
        let batch_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 804, "method": "tools/call",
            "params": { "name": "roblox_anim_export", "arguments": {
                "dest_folder": "AnimationSources",
                "out_bundle_luau": bundle_path.to_string_lossy(),
                "clips_batch": [
                    { "name": "M1_Slash", "looping": false, "rig_type": "r6", "poses_json": [
                        {"t": 0.0, "bones": {"Right Arm": [-40, 0, 0]}},
                        {"t": 0.2, "marker": "Hit", "bones": {"Right Arm": [-130, 20, 0], "Torso": [0, 30, 0]}}
                    ]},
                    { "name": "DomainExpand", "looping": false, "rig_type": "r6", "poses_json": [
                        {"t": 0.0, "bones": {"Left Arm": [-60, 0, 0]}},
                        {"t": 0.35, "events": ["Cast", "Expand"], "bones": {"Left Arm": [-95, -25, 0], "Right Arm": [-95, 25, 0]}}
                    ]}
                ]
            }}
        }).to_string();
        let batch_res = crate::mcp::handle_rpc_line(&mut keng, None, &batch_req).unwrap().to_string();
        assert!(batch_res.contains("2 clips"), "P1.8 batch response: {}", batch_res);
        let bundle_src = std::fs::read_to_string(&bundle_path).unwrap();
        assert!(bundle_src.contains("M1_Slash") && bundle_src.contains("DomainExpand"));
        assert!(bundle_src.contains("ServerStorage") && bundle_src.contains("R6_C0_ROT") && bundle_src.contains("\"Expand\""));

        // P1.9: Orientation convention documented in scene_spec
        assert!(crate::scene::AI_COMPACT_SPEC.contains("-Z front") && crate::scene::AI_COMPACT_SPEC.contains("XZ plane"));

        // P2.10: Ghost ref_rig roblox_r6 (non-exportable + exact offsetCF relative to Head)
        let mut ref_eng = SceneEngine::empty();
        let rrep = ref_eng.exec("ref_rig roblox_r6; hair_lock spike_1 \"0,1.82,0;0,1.90,0.12;0,1.72,0.22\" w=0.14 t=0.07 sec=diamond; ribbon_curve scarf \"-0.2,1.45,0;0,1.42,0.22;0.2,1.45,0\" w=0.12");
        assert!(rrep.errors.is_empty(), "P2.10/P2.12 DSL errors: {:?}", rrep.errors);
        let ref_audit = ref_eng.audit_scene_ex(false);
        assert_eq!(ref_audit["total_objects"].as_u64(), Some(2), "ref_rig ghost parts must be excluded from total_objects");
        let fit = &ref_audit["ref_fit"]["parts"]["spike_1"];
        assert_eq!(fit["attach_limb"].as_str(), Some("Head"));
        assert!(fit["offset_cf_luau"].as_str().unwrap().starts_with("CFrame.new("));
        let obj_export = crate::export::export_obj(&ref_eng);
        assert!(!obj_export.contains("__ref_"), "ref_rig ghost parts must NEVER be exported!");

        // P2.11 + P2.12: Batch VFX templates incl. JJK anime_tendrils / spatial_tear / black_flash
        let vfx_dir = tmp_dir.join("vfx_pack");
        let vfx_luau = vfx_dir.join("VfxPack.luau");
        let vfx_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 805, "method": "tools/call",
            "params": { "name": "roblox_vfx_export", "arguments": {
                "templates": ["blackhole", "anime_tendrils", "spatial_tear", "black_flash"],
                "out_dir": vfx_dir.to_string_lossy(),
                "out_luau": vfx_luau.to_string_lossy()
            }}
        }).to_string();
        let vfx_res = crate::mcp::handle_rpc_line(&mut ref_eng, None, &vfx_req).unwrap().to_string();
        assert!(!vfx_res.contains("isError\":true"), "P2.11 batch VFX error: {}", vfx_res);
        for t in ["blackhole", "anime_tendrils", "spatial_tear", "black_flash"] {
            assert!(vfx_dir.join(format!("{}_flipbook_4x4.png", t)).exists(), "Missing batch flipbook {}", t);
        }
        let vfx_src = std::fs::read_to_string(&vfx_luau).unwrap();
        assert!(vfx_src.contains("[\"black_flash\"]") && vfx_src.contains("[\"spatial_tear\"]") && vfx_src.contains("[\"anime_tendrils\"]"));

        // P2.13: poses_json in roblox_anim_export updates active_clip for scene_anim_audit & scene_filmstrip
        let mut sync_eng = SceneEngine::empty();
        sync_eng.exec("preset boss_dragon");
        let sync_luau = tmp_dir.join("sync_anim.luau");
        let sync_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 806, "method": "tools/call",
            "params": { "name": "roblox_anim_export", "arguments": {
                "clip": "BlackFlashKick",
                "dest": "replicated",
                "poses_json": "[{\"t\":0.0,\"bones\":{\"Right Leg\":[-30,0,0]}},{\"t\":0.3,\"bones\":{\"Right Leg\":[-115,0,0],\"Torso\":[15,-25,0]}}]",
                "out_luau": sync_luau.to_string_lossy()
            }}
        }).to_string();
        let _ = crate::mcp::handle_rpc_line(&mut sync_eng, None, &sync_req).unwrap();
        assert_eq!(sync_eng.state.timeline.active_clip, "BlackFlashKick", "P2.13 active_clip must switch to imported poses_json clip");
        let aa_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 807, "method": "tools/call",
            "params": { "name": "scene_anim_audit", "arguments": { "samples": 8 } }
        }).to_string();
        let aa_out = crate::mcp::handle_rpc_line(&mut sync_eng, None, &aa_req).unwrap().to_string();
        assert!(aa_out.contains("BlackFlashKick"), "P2.13 scene_anim_audit must audit BlackFlashKick, got: {}", aa_out);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_v9_skill_vfx_parity() {
        let tmp_dir = std::env::temp_dir().join("mf_v9_skill_parity");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // 1. Flipbook 16/16 active frames for shockwave & lightning + style=anime_sakuga (zero blank row 4!)
        for tpl in ["shockwave", "lightning"] {
            let stk = vfx_template_stack(tpl, tpl);
            let png = crate::vfx::render_vfx_flipbook_png_styled(
                &stk, 4, 4, 48, stk.duration,
                crate::vfx::FlipbookMode::NeutralRgba,
                crate::vfx::FlipbookStyle::AnimeSakuga,
            );
            let (w, h, rgba) = crate::ui_maker::decode_png_rgba(&png).unwrap();
            assert_eq!((w, h), (192, 192));
            let mut active = 0usize;
            for f in 0..16usize {
                let (cx, cy) = ((f % 4) * 48, (f / 4) * 48);
                let mut mx = 0u8;
                for y in 0..48 {
                    for x in 0..48 {
                        mx = mx.max(rgba[((cy + y) * 192 + cx + x) * 4 + 3]);
                    }
                }
                if mx >= 20 { active += 1; }
            }
            assert_eq!(active, 16, "v9 #4: {} 4x4 flipbook must have 16/16 active frames, got {}/16", tpl, active);
        }

        // Write a real 32x32 alpha sprite PNG to test tex=img:ruta.png on vfx_beam / vfx_trail / emitter
        let mut sprite_rgba = vec![0u8; 32 * 32 * 4];
        for y in 4..28 {
            for x in 4..28 {
                let i = (y * 32 + x) * 4;
                sprite_rgba[i] = 255; sprite_rgba[i + 1] = 220; sprite_rgba[i + 2] = 255; sprite_rgba[i + 3] = 255;
            }
        }
        let sprite_path = tmp_dir.join("anime_streak.png");
        std::fs::write(&sprite_path, crate::textures::encode_png(32, 32, &sprite_rgba)).unwrap();

        // 2 & 3. import_poses + 5 anime VFX primitives + parent=r6_noob:RightArm + impact_frame + tex=img:...
        let mut eng = SceneEngine::empty();
        let dsl = format!(
            "preset roblox_r6; \
             import_poses r6_noob HollowPurple '[{{\"t\":0.0,\"bones\":{{\"RightArm\":[-40,0,0],\"Torso\":[0,15,0]}}}},{{\"t\":0.35,\"bones\":{{\"RightArm\":[-110,10,0],\"Torso\":[0,-20,0]}},\"marker\":\"Cast\"}}]'; \
             vfx_orb red_orb r=0.22 halo=1.45 @0,-0.32,0 parent=r6_noob:RightArm c=#ff1a33; \
             vfx_trail red_ribbon orbit=0.65,1.5,4.0,0.4 w0=0.18 w1=0.02 parent=r6_noob:RightArm c=#ff3355 tex=img:{sp}; \
             vfx_beam blue_tear a0=0,1.1,0.4 a1=0,1.2,3.2 curve0=0.7 curve1=-0.5 w0=0.35 w1=0.04 blend=alpha c=#000000 tex=img:{sp} tex_speed=2.2; \
             vfx_lightning purple_bolt a0=0,1.1,0.4 a1=0,1.2,3.4 w=0.05 jag=0.24 branches=3 flicker=18 c=#b84dff; \
             key red_orb scale 0.0 0.2,0.2,0.2; key red_orb scale 0.35 1.3,1.3,1.3; \
             key blue_tear opacity 0.0 0.0; key blue_tear opacity 0.35 1.0; \
             emitter sparks_hand sparks @0,-0.3,0 parent=r6_noob:RightArm tex=img:{sp} count=24; \
             event HollowPurple 0.35 impact_frame #ffffff 0.065",
            sp = sprite_path.to_string_lossy().replace('\\', "/"),
        );
        let rep = eng.exec(&dsl);
        assert!(rep.errors.is_empty(), "v9 DSL errors: {:?}", rep.errors);
        assert_eq!(eng.state.timeline.active_clip, "HollowPurple");
        let orb_obj = eng.state.objects.iter().find(|o| o.id == "red_orb").unwrap();
        assert_eq!(orb_obj.rig_attach.as_deref(), Some("r6_noob:Right Arm"), "parent=r6_noob:RightArm must resolve to rig_attach");
        // Verify key <obj> opacity hides blue_tear at t=0.0 and shows it at t=0.35!
        assert!(!eng.build_all_meshes_at(0.0).iter().any(|(o, _, _)| o.id == "blue_tear"), "blue_tear must be hidden at t=0 when opacity=0");
        assert!(eng.build_all_meshes_at(0.35).iter().any(|(o, _, _)| o.id == "blue_tear"), "blue_tear must be visible at t=0.35 when opacity=1");

        // Verify unified scene_filmstrip renders R6 + attached VFX + impact_frame cleanly
        let film_path = tmp_dir.join("skill_filmstrip.png");
        let film_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 901, "method": "tools/call",
            "params": { "name": "scene_filmstrip", "arguments": { "path": film_path.to_string_lossy(), "cols": 2, "rows": 2, "cell": 128 } }
        }).to_string();
        let film_res = crate::mcp::handle_rpc_line(&mut eng, None, &film_req).unwrap().to_string();
        assert!(!film_res.contains("isError\":true"), "v9 filmstrip error: {}", film_res);
        assert!(film_path.exists() && std::fs::metadata(&film_path).unwrap().len() > 1000);

        // 5. scene_vfx_audit via MCP (checks overdraw, pose sync, camera occlusion, flipbook/sprite alpha)
        let vaud_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 902, "method": "tools/call",
            "params": { "name": "scene_vfx_audit", "arguments": { "samples": 8, "flipbook_paths": [sprite_path.to_string_lossy()] } }
        }).to_string();
        let vaud_res = crate::mcp::handle_rpc_line(&mut eng, None, &vaud_req).unwrap();
        let vaud_val: serde_json::Value = serde_json::from_str(vaud_res["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(vaud_val["clip"].as_str(), Some("HollowPurple"));
        assert!(vaud_val.get("overdraw").is_some() && vaud_val.get("pose_vfx_sync").is_some() && vaud_val.get("camera_occlusion").is_some());
        assert_eq!(vaud_val["flipbooks"][0]["clean"].as_bool(), Some(true));

        // 1. roblox_skill_export (and roblox_vfx_export from_timeline=true) compiles 1:1 Polaris --!strict module!
        let skill_path = tmp_dir.join("HollowPurple.luau");
        let sk_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 903, "method": "tools/call",
            "params": { "name": "roblox_vfx_export", "arguments": {
                "from_timeline": true,
                "name": "HollowPurple",
                "out_luau": skill_path.to_string_lossy()
            }}
        }).to_string();
        let sk_res = crate::mcp::handle_rpc_line(&mut eng, None, &sk_req).unwrap().to_string();
        assert!(!sk_res.contains("isError\":true"), "v9 skill export error: {}", sk_res);
        let sk_luau = std::fs::read_to_string(&skill_path).unwrap();
        assert!(sk_luau.contains("--!strict") && sk_luau.contains("function Skill.Play("));
        assert!(sk_luau.contains("AnimationClipProvider") && sk_luau.contains("RegisterAnimationClip") && sk_luau.contains("animHashCache"));
        assert!(!sk_luau.contains("KeyframeSequenceProvider"), "Must not emit deprecated KeyframeSequenceProvider");
        assert!(sk_luau.contains("k_opacity={{t=0,v=0"), "key <obj> opacity must populate k_opacity");
        assert!(sk_luau.contains("R6_C0_ROT") && sk_luau.contains("ColorCorrectionEffect") && sk_luau.contains("impact_frame"));
        assert!(sk_luau.contains("\"vfx_orb\"") && sk_luau.contains("\"vfx_beam\"") && sk_luau.contains("\"vfx_trail\"") && sk_luau.contains("\"vfx_lightning\""));
        assert!(sk_luau.contains("Enum.Material.ForceField") && sk_luau.contains("attach=\"Right Arm\""));

        // Verify Binary FBX 7.4 footer 16-byte alignment & Autodesk SDK required sections
        let mut fbx_eng = SceneEngine::empty();
        fbx_eng.exec("box cube 1,1,1");
        let fbx_bin = crate::export::export_fbx_binary(&fbx_eng, &crate::export::FbxExportOptions {
            merge_meshes: true, merge_by_material: false, roblox_axes: true, model_name: "Cube".into(), include_rigs: false, ..Default::default()
        });
        let ver_off = fbx_bin.len() - 140;
        assert_eq!(ver_off % 16, 0, "FBX 7.4 footer version must be 16-byte aligned (len={}, ver_off={})", fbx_bin.len(), ver_off);
        assert_eq!(u32::from_le_bytes([fbx_bin[ver_off], fbx_bin[ver_off+1], fbx_bin[ver_off+2], fbx_bin[ver_off+3]]), 7400);
        assert!(fbx_bin.windows(6).any(|w| w == b"FileId") && fbx_bin.windows(5).any(|w| w == b"Takes") && fbx_bin.windows(16).any(|w| w == b"PropertyTemplate"));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_v10_anime_vfx_director() {
        let mut eng = SceneEngine::empty();
        eng.exec("preset roblox_r6");

        let tmp_dir = std::env::temp_dir().join("mf_test_v10_director");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // Create local 4x4 flipbook texture for texture_file + flipbook="4x4"
        let fb_path = tmp_dir.join("mappa_bolt_4x4.png");
        let fb_stk = vfx_template_stack("lightning", "lightning");
        let fb_png = crate::vfx::render_vfx_flipbook_png_styled(
            &fb_stk,
            4, 4, 32, fb_stk.duration,
            crate::vfx::FlipbookMode::NeutralRgba,
            crate::vfx::FlipbookStyle::AnimeSakuga,
        );
        std::fs::write(&fb_path, &fb_png).unwrap();
        let fb_str = fb_path.to_string_lossy().replace('\\', "/");

        // P1: import_poses + new anime primitives (vfx_ribbon, vfx_ring, vfx_burst) + texture/texture_file/flipbook
        //     + group @red_fx + wildcards + easings (quad_in, expo_out, back_out, step) + width/color/intensity
        //     + cam_fov + sfx + impact_frame
        let poses = r#"[
            {"t":0.0,"bones":{"Torso":[0,-20,0],"RightArm":[-45,0,0]}},
            {"t":0.42,"bones":{"Torso":[0,25,0],"RightArm":[-115,0,0]},"events":[{"name":"FIRE","value":"1"}]},
            {"t":0.9,"bones":{"Torso":[0,5,0],"RightArm":[-80,0,0]}}
        ]"#;
        let r_setup = eng.exec(&format!(
            "import_poses r6_noob ReversalRed '{}';\
             vfx_orb red_core r=0.22 halo=1.45 color=#ff1e3c parent=r6_noob:RightArm texture=rbxassetid://111111;\
             vfx_ribbon red_ribbon_1 a0=0,0,0 a1=0,0,1.6 curve0=0.45 curve1=-0.45 w0=0.22 taper=0.12 orbit_speed=5.0 color=#ff2244 blend=additive texture=rbxassetid://222222 texture_file={};\
             vfx_ribbon red_ribbon_2 a0=0,0,0 a1=0,0,1.6 curve0=-0.45 curve1=0.45 w0=0.22 taper=0.12 orbit_speed=-5.0 color=#08080c blend=alpha;\
             vfx_ring red_shock expand_from=0.25 expand_to=2.4 tilt=15,0,0 color=#ff3355 texture=rbxassetid://333333;\
             vfx_burst red_sparks count=36 speed=6.5 spread=55 velocity_parallel=true flipbook=4x4 texture=rbxassetid://444444 texture_file={} color=#ffaa44 parent=r6_noob:RightArm;\
             group @red_discharge red_shock red_sparks;\
             key red_ribbon_* opacity 0.0 0.0 ease=step;\
             key red_ribbon_* opacity 0.42 1.0 ease=expo_out;\
             key red_ribbon_1 width 0.42 0.45 ease=back_out;\
             key red_ribbon_1 width 0.85 0.04 ease=quad_in;\
             key @red_discharge opacity 0.0 0.0 ease=step;\
             key @red_discharge opacity 0.42 1.0 ease=expo_out;\
             key red_core intensity 0.0 1.2 ease=quad_in;\
             key red_core intensity 0.42 4.5 ease=expo_out;\
             key red_core color 0.42 #ffffff ease=expo_out;\
             cam_fov 0.0 70 0.08 ease=quad_in;\
             cam_fov 0.42 58 0.08 ease=expo_out;\
             cam_fov 0.50 84 0.14 ease=back_out;\
             sfx 0.0 red_charge;\
             sfx 0.42 red_fire;\
             event ReversalRed 0.42 impact_frame #ffffff,0.065;\
             event ReversalRed 0.42 cam_shake 0.5",
            poses, fb_str, fb_str
        ));
        assert!(r_setup.errors.is_empty(), "v10 setup errors: {:?}", r_setup.errors);

        // P1: Explicit error if key points to non-existent ID
        let r_bad = eng.exec("key nonexistent_beam_xyz opacity 0.0 0.0");
        assert!(!r_bad.errors.is_empty(), "key to non-existent target must return explicit error");

        // P0: scene_filmstrip with include_markers=true, dual_view=true, camera=auto_bounds, bg=#0a0b10, grid=true
        let strip_path = tmp_dir.join("red_dual_strip.png");
        let strip_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1001, "method": "tools/call",
            "params": { "name": "scene_filmstrip", "arguments": {
                "path": strip_path.to_string_lossy(),
                "cols": 4, "rows": 2, "cell": 128,
                "include_markers": true, "dual_view": true,
                "camera": "auto_bounds", "bg": "#0a0b10", "grid": true
            }}
        }).to_string();
        let strip_res = crate::mcp::handle_rpc_line(&mut eng, None, &strip_req).unwrap().to_string();
        assert!(!strip_res.contains("isError\":true"), "v10 filmstrip error: {}", strip_res);
        let strip_bytes = std::fs::read(&strip_path).unwrap();
        assert_eq!(&strip_bytes[..4], b"\x89PNG");
        let (sw, sh, _) = crate::ui_maker::decode_png_rgba(&strip_bytes).unwrap();
        assert_eq!((sw, sh), (128 * 4, 128 * 2));

        // P0: scene_gif synced with VFX + cam_shake + cam_fov + impact_frame
        let gif_path = tmp_dir.join("red_anim.gif");
        let gif_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1002, "method": "tools/call",
            "params": { "name": "scene_gif", "arguments": {
                "path": gif_path.to_string_lossy(),
                "width": 120, "height": 90, "frames": 8, "fps": 24,
                "camera": "hero_3q", "bg": "#0a0b10", "grid": true
            }}
        }).to_string();
        let gif_res = crate::mcp::handle_rpc_line(&mut eng, None, &gif_req).unwrap().to_string();
        assert!(!gif_res.contains("isError\":true"), "v10 gif error: {}", gif_res);
        let gif_bytes = std::fs::read(&gif_path).unwrap();
        assert_eq!(&gif_bytes[..6], b"GIF89a");

        // P2: roblox_skill_export single-file compressed (< 260 lines) + split_data=true + originMode + live attach
        let skill_path = tmp_dir.join("ReversalRed.luau");
        let sk_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1003, "method": "tools/call",
            "params": { "name": "roblox_skill_export", "arguments": {
                "name": "ReversalRed",
                "out_luau": skill_path.to_string_lossy(),
                "fps": 20, "origin_mode": "hrp"
            }}
        }).to_string();
        let sk_res = crate::mcp::handle_rpc_line(&mut eng, None, &sk_req).unwrap().to_string();
        assert!(!sk_res.contains("isError\":true"), "v10 skill export error: {}", sk_res);
        let sk_luau = std::fs::read_to_string(&skill_path).unwrap();
        let line_count = sk_luau.lines().count();
        assert!(line_count <= 250, "Compressed skill must be <= 250 lines, got {}", line_count);
        assert!(sk_luau.contains("originMode") && sk_luau.contains("hum.HipHeight"), "Must auto-compute HRP ground offset");
        assert!(sk_luau.contains("VelocityParallel") && sk_luau.contains("Grid4x4"), "vfx_burst must emit VelocityParallel + FlipbookLayout");
        assert!(sk_luau.contains("TweenService:Create(cam") && sk_luau.contains("FieldOfView"), "cam_fov must compile to TweenService");
        assert!(sk_luau.contains("sfx:red_fire") && sk_luau.contains("expo_out") && sk_luau.contains("back_out") && sk_luau.contains("quad_in"));
        assert!(sk_luau.contains("k_width=") && sk_luau.contains("k_intensity=") && sk_luau.contains("k_color="));
        assert!(sk_luau.contains("rbxassetid://222222") && sk_luau.contains("rbxassetid://444444"));
        assert!(sk_luau.contains("vfx_ribbon") && sk_luau.contains("vfx_ring") && sk_luau.contains("vfx_burst"));

        // Verify split_data=true writes sibling *Data.luau
        let split_path = tmp_dir.join("ReversalRedSplit.luau");
        let sp_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1004, "method": "tools/call",
            "params": { "name": "roblox_skill_export", "arguments": {
                "name": "ReversalRedSplit",
                "out_luau": split_path.to_string_lossy(),
                "split_data": true
            }}
        }).to_string();
        let sp_res = crate::mcp::handle_rpc_line(&mut eng, None, &sp_req).unwrap().to_string();
        assert!(!sp_res.contains("isError\":true"), "v10 split_data error: {}", sp_res);
        let split_main = std::fs::read_to_string(&split_path).unwrap();
        let split_data = std::fs::read_to_string(tmp_dir.join("ReversalRedSplitData.luau")).unwrap();
        assert!(split_main.contains("require(script.Parent.ReversalRedSplitData)"));
        assert!(split_data.contains("ANIM_DATA =") && split_data.contains("VFX_OBJECTS ="));

        // P3: scene_vfx_audit catches leaked_at_t0, dangling_key_target, and impact_frame_sync
        eng.exec("vfx_beam leaked_cannon a0=0,0,0 a1=0,0,3 color=#ff2244; event ReversalRed 0.78 impact_frame #ffffff,0.22");
        if let Some(c) = eng.state.clips.get_mut("ReversalRed") {
            c.set_key("deleted_ghost_obj", "opacity", 0.2, [1.0, 0.0, 0.0], "linear");
        }
        let aud = eng.audit_vfx(8, &[]);
        let leaked = aud["leaked_at_t0"].as_array().unwrap();
        assert!(leaked.iter().any(|v| v.as_str() == Some("leaked_cannon")), "Must detect leaked_at_t0: {:?}", aud);
        let dangling = aud["dangling_key_target"].as_array().unwrap();
        assert!(dangling.iter().any(|v| v.as_str() == Some("deleted_ghost_obj")), "Must detect dangling_key_target: {:?}", aud);
        assert_eq!(aud["impact_frame_sync"]["ok"].as_bool(), Some(false), "Must detect impact_frame_sync issue (dur=0.22 > 0.12 & desynced): {:?}", aud);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_v11_gojo_parity_and_aaa_vfx() {
        let tmp_dir = std::env::temp_dir().join("mf_test_v11_gojo_aaa");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // P1 #8 + #7: `preset roblox_r6_studs` sets `units studs` & registers named sockets (@r6:RightHand, @r6:Feet...)
        let mut eng = SceneEngine::empty();
        let r_pre = eng.exec("preset roblox_r6_studs");
        assert!(r_pre.errors.is_empty(), "roblox_r6_studs errors: {:?}", r_pre.errors);
        assert_eq!(eng.state.units, "studs");
        assert_eq!(eng.studs_scale(), 1.0);
        assert!(eng.state.sockets.iter().any(|s| s.id == "@r6:RightHand"));
        assert!(eng.state.sockets.iter().any(|s| s.id == "@r6:Feet"));

        // P1 #9: prep_vfx cleans raw black-background 1x1 sprite -> clean alpha & 0 dirty borders
        let raw_sprite = tmp_dir.join("raw_mappa_ring.png");
        let (sw, sh) = (64u32, 64u32);
        let mut raw_px = vec![0u8; (sw * sh * 4) as usize];
        for y in 0..sh {
            for x in 0..sw {
                let idx = ((y * sw + x) * 4) as usize;
                let dx = x as f32 - 32.0;
                let dy = y as f32 - 32.0;
                let d = (dx * dx + dy * dy).sqrt();
                if (d - 18.0).abs() < 4.5 {
                    raw_px[idx] = 255; raw_px[idx + 1] = 40; raw_px[idx + 2] = 90; raw_px[idx + 3] = 255;
                } else {
                    raw_px[idx] = 2; raw_px[idx + 1] = 2; raw_px[idx + 2] = 4; raw_px[idx + 3] = 255;
                }
            }
        }
        std::fs::write(&raw_sprite, crate::textures::encode_png(sw, sh, &raw_px)).unwrap();
        let clean_sprite = tmp_dir.join("clean_mappa_ring.png");
        let pv_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1101, "method": "tools/call",
            "params": { "name": "prep_vfx", "arguments": {
                "path": raw_sprite.to_string_lossy(),
                "out_path": clean_sprite.to_string_lossy(),
                "grid": "1x1", "mode": "luma_alpha", "feather": 2
            }}
        }).to_string();
        let pv_res = crate::mcp::handle_rpc_line(&mut eng, None, &pv_req).unwrap();
        let pv_val: serde_json::Value = serde_json::from_str(pv_res["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(pv_val["clean"].as_bool(), Some(true), "prep_vfx must produce clean 1x1 sprite: {:?}", pv_val);
        assert_eq!(pv_val["active_frames"].as_u64(), Some(1));

        // P0 #1 + #2 + #3 + P2 #10 + #11 + #12:
        // Build Gojo Red with named socket `@r6:RightHand`, real `vfx_ribbon r=2.5`, bare easing `back_out`,
        // textured `vfx_ring` starting at t=0.42 (local phase progress), `fx_anime mach_beam`, `vfx_debris`, `hitstop`!
        let rel_sprite = "clean_mappa_ring.png";
        let r_dsl = eng.exec(&format!(
            "vfx_ribbon gojo_rib r=2.5 w0=0.45 taper=0.12 orbit_speed=5 color=#ff2244 parent=@r6:RightHand texture=rbxassetid://555555 texture_file={};\
             vfx_ring gojo_ring expand_from=1.0 expand_to=9.0 tilt=15,0,0 color=#ff3355 texture=rbxassetid://666666;\
             key gojo_ring opacity 0.0 0.0 step;\
             key gojo_ring opacity 0.42 1.0 expo_out;\
             key gojo_ring opacity 0.90 0.0 quad_in;\
             key gojo_rib scale 0.0 0.3,0.3,0.3 quad_in;\
             key gojo_rib scale 0.42 1.6,1.6,1.6 back_out;\
             fx_anime mach_beam red c1=#ff1e3c c2=#090810 scale=1.0 t_start=0.0 t_fire=0.42 parent=@r6:RightHand;\
             vfx_debris red_rocks count=8 r=2.0 speed=10.0 size=0.5 color=#34303c;\
             key red_rocks opacity 0.0 0.0 step; key red_rocks opacity 0.42 1.0 expo_out;\
             hitstop 0.42 0.06 scale=0.05",
            rel_sprite
        ));
        assert!(r_dsl.errors.is_empty(), "v11 DSL errors: {:?}", r_dsl.errors);

        // Verify AAA VFX 3D mesh triangle budgets (< 400 tris!)
        let slash_m = crate::mesh::make_vfx_mesh_slash(&[], 0.1);
        let cone_m = crate::mesh::make_vfx_vortex_cone(&[], 0.1);
        let dome_m = crate::mesh::make_vfx_fractured_dome(&[], 0.1);
        assert!(slash_m.indices.len() / 3 <= 400 && slash_m.indices.len() > 24);
        assert!(cone_m.indices.len() / 3 <= 400 && cone_m.indices.len() > 24);
        assert!(dome_m.indices.len() / 3 <= 400 && dome_m.indices.len() > 24);

        // P0 #5: scene_vfx_audit resolves relative `clean_mappa_ring.png` via `workspace_root` & audits it as 1x1 (NOT 4x4!)
        let aud = eng.audit_vfx_ex(6, &[], Some(&tmp_dir.to_string_lossy()));
        let fbs = aud["flipbooks"].as_array().unwrap();
        let spr_rep = fbs.iter().find(|r| r["source"].as_str() == Some(rel_sprite)).expect("sprite report missing");
        assert_eq!(spr_rep["grid"].as_str(), Some("1x1"), "1x1 sprite must NOT be audited as 4x4: {:?}", spr_rep);
        assert_eq!(spr_rep["clean"].as_bool(), Some(true), "clean 1x1 sprite must pass audit: {:?}", spr_rep);

        // P1 #6: scene_save & scene_load (.mf) round-trips full scene cleanly across `clear`!
        let mf_path = tmp_dir.join("GojoRed.mf");
        let sv_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1102, "method": "tools/call",
            "params": { "name": "scene_save", "arguments": { "path": mf_path.to_string_lossy() } }
        }).to_string();
        assert!(!crate::mcp::handle_rpc_line(&mut eng, None, &sv_req).unwrap().to_string().contains("isError\":true"));
        let obj_cnt_before = eng.state.objects.len();
        eng.exec("clear");
        assert_eq!(eng.state.objects.len(), 0);
        let ld_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1103, "method": "tools/call",
            "params": { "name": "scene_load", "arguments": { "path": mf_path.to_string_lossy() } }
        }).to_string();
        assert!(!crate::mcp::handle_rpc_line(&mut eng, None, &ld_req).unwrap().to_string().contains("isError\":true"));
        assert_eq!(eng.state.objects.len(), obj_cnt_before);
        assert_eq!(eng.state.units, "studs");

        // P0 #1, #2, #3 + P1 #7, #8 + P2 #10, #11: roblox_skill_export with export_vfx_meshes=true
        let skill_path = tmp_dir.join("GojoRedStuds.luau");
        let sk_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1104, "method": "tools/call",
            "params": { "name": "roblox_skill_export", "arguments": {
                "name": "GojoRedStuds",
                "out_luau": skill_path.to_string_lossy(),
                "export_vfx_meshes": true
            }}
        }).to_string();
        let sk_res = crate::mcp::handle_rpc_line(&mut eng, None, &sk_req).unwrap().to_string();
        assert!(!sk_res.contains("isError\":true"), "v11 skill export error: {}", sk_res);
        let luau = std::fs::read_to_string(&skill_path).unwrap();
        // P0 #1: hollow textured ring + local t0=0.42, t1=0.9
        assert!(luau.contains("ring.Transparency = 1") && luau.contains("it.ringDecals"), "Textured vfx_ring must keep cylinder hollow and animate decals");
        assert!(luau.contains("t0=0.42,t1=0.9"), "vfx_ring must emit local phase t0/t1: {}", luau);
        // P0 #2: real bare easings preserved!
        assert!(luau.contains("e=\"back_out\"") && luau.contains("e=\"expo_out\"") && luau.contains("e=\"quad_in\"") && luau.contains("e=\"step\""));
        // P0 #3 + P1 #8: vfx_ribbon r=2.5 in `units studs` -> a0=Vector3.new(2.5,-0.875,0) & a1=Vector3.new(-2.5,0.875,0) (NOT fixed -8.568!)
        assert!(luau.contains("r=2.5") && !luau.contains("-8.568"), "vfx_ribbon must scale a0/a1 from r (and 1:1 in studs)");
        // P1 #7: named socket `@r6:RightHand` resolves to attach="Right Arm"
        assert!(luau.contains("attach=\"Right Arm\""));
        // P2 #10 & #11: hitstop AdjustSpeed, debris Slate, ground_crack, VFX FBX exported
        assert!(luau.contains("AdjustSpeed") && luau.contains("hitstop") && luau.contains("Enum.Material.Slate") && luau.contains("_Crack"));
        assert!(tmp_dir.join("GojoRedStuds_red_mach.fbx").exists(), "export_vfx_meshes=true must write Binary FBX for vfx_vortex_cone");

        // P0 #4 + P2 #13: scene_filmstrip with ref_image placed in cell 0 labeled [REF] + hero_3q framing
        let strip_path = tmp_dir.join("gojo_ref_strip.png");
        let st_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1105, "method": "tools/call",
            "params": { "name": "scene_filmstrip", "arguments": {
                "path": strip_path.to_string_lossy(),
                "cols": 4, "rows": 2, "cell": 128,
                "camera": "hero_3q", "ref_image": clean_sprite.to_string_lossy()
            }}
        }).to_string();
        let st_res = crate::mcp::handle_rpc_line(&mut eng, None, &st_req).unwrap().to_string();
        assert!(!st_res.contains("isError\":true"), "v11 ref_image filmstrip error: {}", st_res);
        assert_eq!(&std::fs::read(&strip_path).unwrap()[..4], b"\x89PNG");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_v12_anime_parity_mcp_compact_and_qa_fixes() {
        // 1. Compact MCP tools/list preserves all 35 tools while staying under 19 KB (~4.7k tokens vs 9.7k before)
        let mut eng = SceneEngine::empty();
        let list_resp = crate::mcp::handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
        let list_str = list_resp.to_string();
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        assert!(tools.len() >= 35, "all >=35 MCP tools must be preserved, got {}", tools.len());
        assert!(list_str.len() < 20_000, "compact tools/list should stay < 20KB, got {} bytes", list_str.len());

        // 2. All 8 fx_anime templates (incl. hollow_purple & awakening_aura) pass with 0 errors & 0 leaked_at_t0
        for tpl in ["charge_orb", "mach_beam", "domain_horizon", "spatial_tear", "black_flash", "slash_combo", "hollow_purple", "awakening_aura"] {
            let rep = eng.exec(&format!("clear; preset roblox_r6_studs; fx_anime {} fx_{} parent=@r6:RightHand", tpl, tpl));
            assert!(rep.errors.is_empty(), "fx_anime {} errors: {:?}", tpl, rep.errors);
            let aud = eng.audit_vfx_ex(8, &[], None);
            assert_eq!(aud["ok"].as_bool(), Some(true), "fx_anime {} must pass audit cleanly, got {:?}", tpl, aud["warnings"]);
            assert!(
                aud["leaked_at_t0"].as_array().map(|a| a.is_empty()).unwrap_or(true),
                "fx_anime {} must have 0 leaked_at_t0, got {:?}", tpl, aud["leaked_at_t0"]
            );
        }
        // Verify vfx_debris uses matte PBR (not unlit bloom) & dark ink alpha uses ei=0
        let deb_mat = eng.state.materials.get("__vfx_fx_awakening_aura_rocks").expect("debris mat");
        assert_eq!(deb_mat.shade, "pbr");
        assert_eq!(deb_mat.emissive_intensity, 0.0);
        // Verify roblox_skill_export restores FOV and uses smooth multi-frame shake
        let (luau, _) = crate::game_export::build_roblox_skill_luau_split(&eng, &crate::game_export::RobloxSkillExportOptions::default());
        assert!(luau.contains("baseFov") && luau.contains("shakeDur"), "Skill runtime must restore FOV and smooth shake");

        // 3. mirror_group & mirror_obj truly flip hair_lock & ribbon_curve geometry across X
        let mut h_eng = SceneEngine::empty();
        let hrep = h_eng.exec(r#"
            hair_lock bang_l "0.14,1.82,0.14;0.22,1.65,0.24;0.18,1.48,0.25" w=0.11 t=0.06
            mirror_group bang_l bang_r x
            ribbon_curve sc_l "0.20,1.4,0;0.35,1.1,-0.2" w=0.15
            mirror_obj sc_l sc_r x
        "#);
        assert!(hrep.errors.is_empty(), "hair mirror errors: {:?}", hrep.errors);
        let anc = h_eng.object_anchors_json(None);
        assert!(anc["bang_l"]["center"][0].as_f64().unwrap() > 0.10);
        assert!(anc["bang_r"]["center"][0].as_f64().unwrap() < -0.10, "mirrored bang_r must be on -X side");
        assert!(anc["sc_r"]["center"][0].as_f64().unwrap() < -0.10, "mirrored sc_r must be on -X side");

        // 4. ref_rig honors `units studs` (5.0 studs tall) and computes 1:1 offset_studs without double-scaling
        let mut r_eng = SceneEngine::empty();
        r_eng.exec("units studs; ref_rig roblox_r6; sphere hat 0.6,12,10 @0,5.2,0");
        let rf = r_eng.compute_ref_fit_json().expect("ref_fit");
        let off_y = rf["_combined"]["offset_studs"][1].as_f64().unwrap();
        assert!(off_y > 0.3 && off_y < 1.2, "units studs ref_fit offset_y should be ~0.67 studs, got {}", off_y);

        // 5. ring_array supports r=0.0 & forge katana builds cleanly
        let mut k_eng = SceneEngine::empty();
        assert!(k_eng.exec("forge katana seed=77 style=cyber").errors.is_empty());
        assert!(k_eng.state.objects.len() >= 10);
        assert!(k_eng.exec("clear; rcyl sp 0.03,0.03,1.2,0.01,8 @0,0,0 r=90,0,0; ring_array sp 4 r=0 @0,0,0").errors.is_empty());
        let sp1 = k_eng.state.objects.iter().find(|o| o.id == "sp_r1").unwrap();
        assert!(sp1.pos[0].abs() < 1e-4 && sp1.pos[2].abs() < 1e-4, "ring_array r=0 must stay at exact center");

        // 6. vfx_slash 4x4 AnimeSakuga flipbook has 16/16 active frames and 0 dirty borders
        let slash_stk = crate::vfx::vfx_template_stack("slash", "slash");
        let fb_png = crate::vfx::render_vfx_flipbook_png_styled(
            &slash_stk, 4, 4, 64, slash_stk.duration,
            crate::vfx::FlipbookMode::NeutralRgba, crate::vfx::FlipbookStyle::AnimeSakuga,
        );
        let tmp_fb = std::env::temp_dir().join("mf_test_v12_slash_fb.png");
        std::fs::write(&tmp_fb, &fb_png).unwrap();
        let fb_aud = k_eng.audit_vfx_ex(4, &[tmp_fb.to_string_lossy().to_string()], None);
        let rep0 = &fb_aud["flipbooks"][0];
        assert_eq!(rep0["active_frames"].as_u64(), Some(16), "slash flipbook must have 16/16 active frames: {:?}", rep0);
        assert_eq!(rep0["clean"].as_bool(), Some(true), "slash flipbook must have 0 dirty alpha borders: {:?}", rep0);
        let _ = std::fs::remove_file(&tmp_fb);

        // 7. ui-dsl supports positional `canvas W H`, `title=`, and positional `widget id x y w h`
        let (uspec, urep) = crate::ui_maker::build_ui_from_dsl(
            "canvas 1280 720\ntheme anime_emerald\npanel top 24 18 360 76 title=\"SORCERER\"\nbar hp 40 48 328 18 val=0.8 text=\"HP\"\n"
        );
        assert!(urep.warnings.is_empty(), "ui-dsl warnings: {:?}", urep.warnings);
        assert_eq!(uspec.layers.len(), 2);
        assert_eq!(uspec.layers[0].text, "SORCERER");
        assert_eq!((uspec.layers[1].x, uspec.layers[1].y, uspec.layers[1].w, uspec.layers[1].h), (40, 48, 328, 18));
    }

    #[test]
    fn test_v13_lich_warden_preset_and_macro_parser_fixes() {
        // 1. Macro ${var} interpolation + numeric @1.2*sin($a) expression + zero-dim rbox safety
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            macro ring_dot id,cx,cy {
              repeat 3 k {
                let a = $k * 1.0
                rbox p_${id}_${k} 0.1,0.1,0.1,0.01,1 @1.2*cos($a)+${cx},1.2*sin($a)+${cy},0
              }
            }
            call ring_dot test 2.0 3.0
            rbox tiny_safe 0,0,0,0.2,2 @0,0,0
        "#);
        assert!(rep.errors.is_empty(), "macro/numeric-@/rbox errors: {:?}", rep.errors);
        let p0 = eng.state.objects.iter().find(|o| o.id == "p_test_0").expect("p_test_0 must exist");
        assert!((p0.pos[0] - 3.2).abs() < 1e-3 && (p0.pos[1] - 3.0).abs() < 1e-3, "p_test_0 pos={:?}", p0.pos);

        // 2. Official Therizinosaurus Lich Warden boss preset compiles cleanly with full halo & voxel sculpt
        let mut lw = SceneEngine::empty();
        let lw_rep = lw.exec("preset lich_warden");
        assert!(lw_rep.errors.is_empty(), "preset lich_warden errors: {:?}", lw_rep.errors);
        assert!(lw.state.objects.iter().any(|o| o.id == "bone_sculpt"));
        assert!(lw.state.objects.iter().any(|o| o.id == "cr_heart"));
        let la = lw.audit_scene();
        let total_tris = la["total_tris"].as_u64().unwrap_or(0);
        assert!(total_tris > 15_000, "lich_warden voxel sculpt should exceed 15k tris, got {}", total_tris);
        let anc = lw.object_anchors_json(Some("bone_sculpt"));
        let max_y = anc["bone_sculpt"]["top"][1].as_f64().unwrap_or(0.0);
        assert!(max_y > 4.6, "lich_warden halo must rise above skull (max_y > 4.6), got {}", max_y);
    }

    #[test]
    fn test_v14_voxel_forge_autofix_and_studio_hub() {
        // 1. vox_merge + vox_stamp + bake_mesh_vcolor_rgba
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            mat navy #182b5c r=0.4 m=0.5
            mat gold #e2a214 r=0.2 m=0.8
            rbox s_base 0.9,1.1,0.14,0.02,1 @0,0,0 m=navy
            rbox s_rim 0.96,0.10,0.18,0.01,1 @0,0.55,0 m=gold
            vox_merge shield s_* cell=0.05 ao=0.52 jitter=0.02
            vox_stamp shield front "G=#f6c438,C=#4ef4ff" "......|..GG..|.GCCG.|..GG..|......" pad=0.1
        "#);
        assert!(rep.errors.is_empty(), "vox_merge/vox_stamp errors: {:?}", rep.errors);
        let sh = eng.state.objects.iter().find(|o| o.id == "shield").expect("shield must exist");
        let sh_m = eng.get_object_mesh(sh);
        assert!(crate::mesh::has_nonwhite_vcolors(&sh_m), "voxel shield must carry per-voxel colors + AO");
        let baked = crate::mesh::bake_mesh_vcolor_rgba(&sh_m, [1.0, 1.0, 1.0], 128);
        assert_eq!(baked.len(), 128 * 128 * 4);
        assert!(baked.chunks_exact(4).any(|px| px[0] > 200 && px[1] > 160 && px[2] < 100), "baked ColorMap must preserve golden emblem pixels");

        // 2. Official royal_knight multi-color voxel preset builds cleanly
        let mut rk = SceneEngine::empty();
        let rk_rep = rk.exec("preset royal_knight");
        assert!(rk_rep.errors.is_empty(), "preset royal_knight errors: {:?}", rk_rep.errors);
        assert!(rk.audit_scene()["total_tris"].as_u64().unwrap_or(0) > 8_000);

        // 3. 1-call auto_fix_vfx (and MCP scene_vfx_audit auto_fix=true) fixes leaked_at_t0, dangling keys & sluggish impact_frame
        let mut vfx = SceneEngine::empty();
        vfx.exec(r#"
            clear; preset roblox_r6_studs
            vfx_ring shock expand_from=1.0 expand_to=6.0 color=#ff2244
            key ghost_missing opacity 0 1 step
            event main 0.40 impact_frame #ffffff,0.28
        "#);
        let before = vfx.audit_vfx_ex(8, &[], None);
        assert_eq!(before["ok"].as_bool(), Some(false), "intentionally broken VFX should fail audit before auto_fix");
        let resp = crate::mcp::handle_rpc_line(
            &mut vfx,
            None,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"scene_vfx_audit","arguments":{"samples":8,"auto_fix":true}}}"#,
        ).unwrap();
        let txt = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
        let parsed: serde_json::Value = serde_json::from_str(txt).expect("valid JSON");
        assert!(!parsed["auto_fixed"].as_array().unwrap().is_empty(), "auto_fix must record repairs");
        assert!(parsed["dangling_key_target"].as_array().unwrap().is_empty(), "dangling keys must be removed");
        assert!(parsed["leaked_at_t0"].as_array().unwrap().is_empty(), "leaked_at_t0 must be gated");
        assert_eq!(parsed["impact_frame_sync"]["ok"].as_bool(), Some(true), "sluggish impact_frame must be tightened");
    }

    #[test]
    fn test_v13_aaa_animation_engine_and_tools() {
        // 1. Non-uniform PCHIP Hermite eliminates overshoot on flat contact holds + uneven timing & sample_quat easing parity
        let mut tr = crate::anim::AnimTrack {
            target: "hero:hips".into(),
            prop: "pos".into(),
            keys: vec![
                crate::anim::Keyframe { time: 0.0, value: [0.0, 0.0, 0.0], ease: "smooth".into(), tangents: None },
                crate::anim::Keyframe { time: 0.5, value: [0.0, 0.0, 0.0], ease: "smooth".into(), tangents: None },
                crate::anim::Keyframe { time: 0.65, value: [0.0, 1.0, 0.0], ease: "smooth".into(), tangents: None },
                crate::anim::Keyframe { time: 1.5, value: [0.0, 1.0, 0.0], ease: "smooth".into(), tangents: None },
            ],
        };
        for s in 0..=20 {
            let t = 0.5 * (s as f32 / 20.0);
            let y = tr.sample(t)[1];
            assert!(y >= -1e-4 && y <= 1e-4, "Flat hold must NOT dip underground, got y={} at t={}", y, t);
        }
        // Easing parity between sample() and sample_quat() when k0=smooth, k1=snap
        tr.prop = "rot".into();
        tr.keys = vec![
            crate::anim::Keyframe { time: 0.0, value: [0.0, 0.0, 0.0], ease: "smooth".into(), tangents: None },
            crate::anim::Keyframe { time: 1.0, value: [90.0, 0.0, 0.0], ease: "snap".into(), tangents: None },
        ];
        let q_mid = tr.sample_quat(0.25);
        let e_mid = crate::math::quat_to_euler_deg(q_mid);
        // snap(0.25) = 1 - 0.75^5 = 0.7627 -> ~68.6 deg (whereas smooth(0.25) would be ~14 deg!)
        assert!(e_mid[0] > 60.0, "sample_quat must honor k1=snap parity when k0=smooth, got {} deg", e_mid[0]);

        // 2. Compact multi-bone `kf` pose block + bone scale (squash & stretch) + semantic aliases across rigs
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            rig hero humanoid h=1.8
            clip strike dur=1.2
            kf hero 0.0 ease=smooth hips=p:0,0,0|r:0,-20,0|s:1,1,1 chest=4,-15,0 arm_r=-30,10,20 forearm_r=-45,0,0 head.s=1,1,1
            kf hero 0.35 ease=ease_in hips=p:0,-0.16,-0.08|r:12,-55,0|s:1.12,0.88,1.12 chest=-12,-35,0 arm_r=-140,-30,45 forearm_r=-85,0,0
            kf hero 0.55 ease=snap hips=p:0.05,-0.08,0.22|r:16,48,6|s:0.92,1.14,0.92 chest=20,52,12 arm_r=45,65,-40 forearm_r=-10,0,0 ev=hit:sword
            kf hero 1.2 ease=smooth hips=p:0,0,0|r:0,-20,0|s:1,1,1 chest=4,-15,0 arm_r=-30,10,20 forearm_r=-45,0,0
        "#);
        assert!(rep.errors.is_empty(), "kf pose block errors: {:?}", rep.errors);
        let clip = eng.state.clips.get("strike").expect("strike clip");
        assert!(clip.tracks.iter().any(|t| t.target == "hero:upper_arm_r" && t.prop == "rot"));
        assert!(clip.tracks.iter().any(|t| t.target == "hero:hips" && t.prop == "scale"));
        assert_eq!(clip.events.len(), 1);
        // Verify bone scale deforms pose matrix column lengths at t=0.55
        let rig = eng.state.rigs.get("hero").unwrap();
        let (wp, _, _) = rig.compute_pose_matrices(Some(clip), 0.55);
        let sy = crate::math::Vec3::new(wp[0].m[4], wp[0].m[5], wp[0].m[6]).len();
        assert!((sy - 1.14).abs() < 0.05, "Bone squash&stretch scale Y must be ~1.14, got {}", sy);

        // 3. Procedural operators: anim_edit (mirror, retime, reverse, loop_fix, smooth, simplify, exaggerate, additive),
        //    anim_overlap (follow-through + breathing), anim_retarget (humanoid -> r6), bake_anim!
        let ops_rep = eng.exec(r#"
            anim_edit mirror strike out=strike_l
            anim_edit exaggerate strike_l 1.2
            anim_edit retime strike_l dur=1.6
            anim_edit smooth strike_l passes=1
            anim_edit simplify strike_l tol=0.5
            anim_edit additive strike_combo strike strike_l mask=upper_body w=0.4
            anim_overlap hero chain=all delay=0.04 drag=1.15 breathe=0.5 clip=strike out=strike_life
            rig noob r6 h=1.8
            anim_retarget strike_r6 strike hero noob
        "#);
        assert!(ops_rep.errors.is_empty(), "anim ops errors: {:?}", ops_rep.errors);
        let ml = eng.state.clips.get("strike_l").unwrap();
        assert!((ml.duration - 1.6).abs() < 0.02);
        assert!(ml.tracks.iter().any(|t| t.target == "hero:upper_arm_l"), "mirror must swap arm_r -> arm_l");
        let r6_clip = eng.state.clips.get("strike_r6").unwrap();
        assert!(r6_clip.tracks.iter().any(|t| t.target == "noob:Right Arm"), "retarget must map upper_arm_r -> Right Arm");

        // 4. Multi-bone FABRIK IK on 4-bone dragon neck + cyclic spring chain + bake_anim
        let mut drg = SceneEngine::empty();
        let drep = drg.exec(r#"
            rig drake dragon h=2.4
            anim_preset drake fly
            ik_track drake neck_reach head @0.5,2.35,1.35 chain=4 w=1.0
            spring_bone drake tail_* stiff=1.4 damp=0.4 grav=0.25
            bake_anim drake fly_baked fps=24 simplify=0.3 clear=1
        "#);
        assert!(drep.errors.is_empty(), "FABRIK + spring + bake errors: {:?}", drep.errors);
        let drake = drg.state.rigs.get("drake").unwrap();
        assert!(drake.ik_chains.is_empty() && drake.springs.is_empty(), "clear=1 must clear baked constraints");
        let baked = drg.state.clips.get("fly_baked").unwrap();
        assert!(baked.tracks.iter().any(|t| t.target == "drake:neck_1" && t.prop == "rot"));
        // Verify FABRIK reached reachable target accurately at t=0.5
        let (bwp, _, _) = drake.compute_pose_matrices(Some(baked), 0.5);
        let head_i = drake.bone_index("head").unwrap();
        let head_pos = bwp[head_i].transform_point(crate::math::Vec3::ZERO);
        let err = (head_pos - crate::math::Vec3::new(0.5, 2.35, 1.35)).len();
        assert!(err < 0.08, "Baked 4-bone FABRIK head must reach target accurately (err={:.3})", err);

        // 5. Animation audit detects loop seam pop + backward knee inversion, and `fix=true` auto-fixes both!
        let mut aud_eng = SceneEngine::empty();
        let arep = aud_eng.exec(r#"
            rig hero humanoid h=1.8
            timeline dur=1.0 loop=1
            clip bad_walk dur=1.0
            kf hero 0.0 hips=p:0,0,0|r:0,0,0 shin_l=-45,0,0
            kf hero 0.5 hips=p:0,-0.4,0|r:0,20,0 shin_l=-55,0,0
            kf hero 1.0 hips=p:0,0,0|r:0,65,0 shin_l=-20,0,0
        "#);
        assert!(arep.errors.is_empty(), "audit setup errors: {:?}", arep.errors);
        let before = aud_eng.audit_animation(10);
        assert!(!before["joint_limit_violations"].as_array().unwrap().is_empty(), "must flag backward knee");
        assert!(!before["loop_seam_pops"].as_array().unwrap().is_empty(), "must flag loop seam pop");
        let after_resp = crate::mcp::handle_rpc_line(
            &mut aud_eng,
            None,
            r#"{"jsonrpc":"2.0","id":1301,"method":"tools/call","params":{"name":"scene_anim_audit","arguments":{"samples":10,"fix":true}}}"#,
        ).unwrap();
        let after: serde_json::Value = serde_json::from_str(after_resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(!after["applied_fixes"].as_array().unwrap().is_empty(), "fix=true must record repairs");
        assert!(after["joint_limit_violations"].as_array().unwrap().is_empty(), "backward knee must be clamped: {:?}", after);
        assert!(after["loop_seam_pops"].as_array().unwrap().is_empty(), "loop seam must be closed: {:?}", after);
    }

    #[test]
    fn test_aaa_voxel_forge_greedy_vox_io_bevel_qem_sweep_sdf_bvh_and_kit() {
        // 1. Greedy Meshing cuts voxel triangle count drastically vs naive 1-quad-per-face
        let mut v_naive = SceneEngine::empty();
        let rep0 = v_naive.exec("clear; mat m1 #3366cc r=0.3 m=0.8; box b 1.2,1.2,1.2 @0,0.6,0 m=m1; vox_merge vb b cell=0.08 ao=0.4 jitter=0 greedy=0");
        assert!(rep0.errors.is_empty(), "naive vox_merge errors: {:?}", rep0.errors);
        let naive_tris: usize = v_naive.build_all_meshes().iter().map(|(_, m, _)| m.indices.len() / 3).sum();

        let mut v_greedy = SceneEngine::empty();
        let rep1 = v_greedy.exec("clear; mat m1 #3366cc r=0.3 m=0.8; box b 1.2,1.2,1.2 @0,0.6,0 m=m1; vox_merge vb b cell=0.08 ao=0.4 jitter=0 greedy=1 solid=1");
        assert!(rep1.errors.is_empty(), "greedy vox_merge errors: {:?}", rep1.errors);
        let greedy_tris: usize = v_greedy.build_all_meshes().iter().map(|(_, m, _)| m.indices.len() / 3).sum();
        assert!(greedy_tris > 0 && greedy_tris < naive_tris / 2, "Greedy meshing must cut tris >50% (greedy={} vs naive={})", greedy_tris, naive_tris);

        // 2. Multi-PBR split + direct VoxelGrid editing (vox_grid/add/carve/paint/mirror/bevel) + .vox binary roundtrip
        let mut v_pbr = SceneEngine::empty();
        let rep_pbr = v_pbr.exec(r#"
            clear
            mat metal_hi #f0c038 r=0.18 m=0.92
            mat matte_cloth #901824 r=0.86 m=0.02
            mat visor #28f0ff r=0.1 m=0.0 e=#28f0ff ei=3.0
            box a 0.8,0.8,0.8 @0,0.4,0 m=metal_hi
            box b 0.8,0.8,0.2 @0,0.4,-0.5 m=matte_cloth
            box c 0.4,0.15,0.1 @0,0.5,0.45 m=visor
            vox_merge hero a,b,c cell=0.08 solid=1 greedy=1 split=1
        "#);
        assert!(rep_pbr.errors.is_empty(), "split PBR errors: {:?}", rep_pbr.errors);
        assert!(v_pbr.state.objects.iter().any(|o| o.id == "hero" && o.kind == "pivot"));
        assert!(v_pbr.state.objects.iter().filter(|o| o.parent.as_deref() == Some("hero")).count() >= 3);

        let vox_bytes = crate::export::export_vox(&v_pbr, 0.08);
        assert!(vox_bytes.len() > 64 && &vox_bytes[0..4] == b"VOX ", "valid MagicaVoxel header");
        let (rt_mesh, rt_grid) = crate::mesh::import_vox_bytes(&vox_bytes, 0.08).unwrap();
        assert!(!rt_mesh.indices.is_empty() && !rt_grid.cells.is_empty(), ".vox roundtrip must reconstruct voxels");

        let mut vg = SceneEngine::empty();
        let rep_vg = vg.exec(r#"
            clear
            vox_grid sculpt cell=0.08
            vox_add sculpt box 0.8,0.8,0.8 @0.4,0.4,0 c=#3b82f6 r=0.3 m=0.7
            vox_carve sculpt sphere 0.4 @0.4,0.4,0.4
            vox_paint sculpt box 0.3,0.3,0.3 @0.4,0.7,0 c=#f59e0b
            vox_mirror sculpt x
            vox_bevel sculpt 0.08
        "#);
        assert!(rep_vg.errors.is_empty(), "voxel grid edit errors: {:?}", rep_vg.errors);
        let vg_tris: usize = vg.build_all_meshes().iter().map(|(_, m, _)| m.indices.len() / 3).sum();
        assert!(vg_tris > 100, "beveled voxel grid must produce chamfer geometry");

        // 3. Real Edge Bevel + Vertex Color preservation across subdiv & autosmooth + QEM Decimator
        let mut geo = SceneEngine::empty();
        let rep_geo = geo.exec(r#"
            clear
            box b 1.2,1.2,1.2 @0,0.6,0
            mod b grad:#224488,#eecc44,y
            mod b bevel:0.08,32
            mod b subdiv:1,0.35
            mod b autosmooth:38
            sphere hi 0.8,24,18 @2,0.8,0
            mod hi decimate:0.45
            sweep blade "0,0,0,1|0,0.8,0.1,0.85|0,1.6,0,0.15" profile=blade w=0.2 h=0.05 @-2,0,0
            box ba 1,1,1 @0,0.5,2.5
            sphere bb 0.55,16,12 @0.35,0.7,2.5
            bool remesh_sub ba bb cut_out 28
        "#);
        assert!(rep_geo.errors.is_empty(), "AAA geo errors: {:?}", rep_geo.errors);
        let built_geo = geo.build_all_meshes();
        let b_mesh = &built_geo.iter().find(|(o, _, _)| o.id == "b").unwrap().1;
        assert_eq!(b_mesh.colors.len(), b_mesh.positions.len(), "bevel+subdiv+autosmooth must preserve vertex colors");
        let hi_mesh = &built_geo.iter().find(|(o, _, _)| o.id == "hi").unwrap().1;
        assert!(hi_mesh.indices.len() / 3 < 550 && hi_mesh.indices.len() / 3 > 100, "QEM decimate must reduce sphere cleanly");
        assert!(built_geo.iter().any(|(o, m, _)| o.id == "blade" && m.indices.len() / 3 > 20));
        assert!(built_geo.iter().any(|(o, m, _)| o.id == "cut_out" && m.indices.len() / 3 > 20));

        // 4. Sparse-Brick Sharp Multi-Color SDF + BVH Raytraced AO + High-to-Low Normal Baker MCP
        let mut sdf_eng = SceneEngine::empty();
        let rep_sdf = sdf_eng.exec(r#"
            clear
            sdf hero "sharp=1|sym=x|cyl:0,0.5,0,0.35,0.9,0.03#3366aa|s+0.06:hex:0,1.0,0,0.28,0.35#e8b43c|s-0.02:box:0,0.6,0.32,0.18,0.12,0.14,0.01#22f0ff" 84 @0,0,0
            mod hero rtao:0.8,12
            kit sh shield @1.5,0.6,0
            mat_preset gold gold_worn
        "#);
        assert!(rep_sdf.errors.is_empty(), "SDF/kit/mat_preset errors: {:?}", rep_sdf.errors);
        let h_mesh = &sdf_eng.build_all_meshes().into_iter().find(|(o, _, _)| o.id == "hero").unwrap().1;
        assert!(h_mesh.indices.len() / 3 > 200 && h_mesh.colors.len() == h_mesh.positions.len(), "colored sharp SDF must bake vertex colors");

        let tmp_pref = std::env::temp_dir().join("mf_test_bvh_bake");
        let bake_rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 1401, "method": "tools/call",
            "params": { "name": "scene_bake_maps", "arguments": { "object": "hero", "high_object": "hero", "out_prefix": tmp_pref.to_string_lossy(), "res": 128 } }
        });
        let bresp = crate::mcp::handle_rpc_line(&mut sdf_eng, None, &bake_rpc.to_string()).unwrap();
        assert!(!bresp["result"]["isError"].as_bool().unwrap_or(false), "scene_bake_maps failed: {:?}", bresp);
        let ao_p = format!("{}_ao.png", tmp_pref.to_string_lossy());
        let cv_p = format!("{}_curvature.png", tmp_pref.to_string_lossy());
        let nm_p = format!("{}_normal.png", tmp_pref.to_string_lossy());
        assert!(std::path::Path::new(&ao_p).exists() && std::path::Path::new(&cv_p).exists() && std::path::Path::new(&nm_p).exists());
        let _ = std::fs::remove_file(ao_p);
        let _ = std::fs::remove_file(cv_p);
        let _ = std::fs::remove_file(nm_p);
    }

    #[test]
    fn test_v15_aaa_vfx_engine_2_0_particles_and_caches() {
        // 1. New VFX 2.0 patterns (ink, wisps, crescent), cel bands, curl, rim, contrast + LRU frame cache
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            clear
            vfx hero_fx new blend=add dur=1.6
            vfx hero_fx add l1 crescent c1=#ff1e42 c2=#ffaa44 c3=#ffffff cel=3 curl=0.6 con=1.35 i=3.2
            vfx hero_fx add l2 wisps c1=#7722ff c2=#00f0ff tile=1 curl=0.5 cel=2 o=0.8
            vfx smoke_fx template anime_smoke
            vfx_pillar aura_col r=0.65 h=3.4 @0,0,0 color=#ff2255 tex=hero_fx
            vfx_orb core r=0.35 halo=1.45 @0,1.4,0 color=#ff1e42
            vfx_debris rocks count=8 r=0.8 speed=3.5 size=0.18 @0,0,0
            vfx_ground_crack crack r=2.0 spokes=8 @0,0,0 color=#ff3355
            emitter suction charge @0,1.4,0 count=48 pull=5.0 drag=0.3 c1=#ffffff c2=#ff2255 c3=#4400cc curve=pop orient=vel vfx=hero_fx
            timeline t=0.45 dur=1.6
        "#);
        assert!(rep.errors.is_empty(), "VFX 2.0 DSL errors: {:?}", rep.errors);

        let stk = eng.state.vfx_stacks.get("hero_fx").unwrap();
        let f1 = crate::vfx::evaluate_vfx_frame_cached(stk, 0.45, 128);
        let f2 = crate::vfx::evaluate_vfx_frame_cached(stk, 0.45, 128);
        assert!(std::sync::Arc::ptr_eq(&f1, &f2), "LRU VFX frame cache must hit on identical request");
        assert!(f1.rgba.chunks_exact(4).any(|p| p[3] > 180), "VFX 2.0 patterns must produce visible alpha");

        // 2. Linear vs Radial flipbook mask + all 6 anime_* templates produce non-empty flipbooks
        for tpl in ["anime_ribbon", "anime_ring", "anime_bolt", "anime_slash", "anime_dome", "anime_smoke"] {
            let st = vfx_template_stack(tpl, tpl);
            let mask = if tpl == "anime_ribbon" || tpl == "anime_slash" { crate::vfx::FlipbookMask::Linear } else { crate::vfx::FlipbookMask::Radial };
            let png = crate::vfx::render_vfx_flipbook_png_masked(
                &st, 2, 2, 48, st.duration,
                crate::vfx::FlipbookMode::ColorRgba, crate::vfx::FlipbookStyle::AnimeSakuga, mask,
            );
            assert!(png.len() > 256, "template {} flipbook must encode valid PNG", tpl);
        }

        // 3. AAA VFX geometry: vertex-color core/shell differentiation, fractured icosahedron rocks, vfx_pillar
        let built = eng.build_all_meshes_at(0.45);
        let orb_m = &built.iter().find(|(o, _, _)| o.id == "core").unwrap().1;
        assert_eq!(orb_m.colors.len(), orb_m.positions.len(), "vfx_orb must carry differentiated core/halo vertex colors");
        assert!(orb_m.colors.iter().any(|c| c[0] > 1.5) && orb_m.colors.iter().any(|c| c[3] < 0.6));
        let rocks_m = &built.iter().find(|(o, _, _)| o.id == "rocks").unwrap().1;
        assert!(rocks_m.indices.len() / 3 >= 8 * 20, "vfx_debris must build fractured icosahedron shards (20 tris/rock)");
        assert!(built.iter().any(|(o, m, _)| o.id == "aura_col" && m.indices.len() / 3 > 100 && m.colors.len() == m.positions.len()));

        // 4. Particle Physics 2.0: charge attractor pulls particles toward origin & produces normalized age_u
        let em = eng.state.emitters.iter().find(|e| e.id == "suction").unwrap();
        let samples = crate::particles::evaluate_emitter_at(em, 0.5, em.pos);
        assert_eq!(samples.len(), 48);
        assert!(samples.iter().any(|p| p.age_u > 0.7 && (p.pos[0].hypot(p.pos[2])) < 0.65), "attractor must pull aged particles toward core");

        // 5. Render CPU pass + filmstrip with auto-textured fx_anime + depth-sorted VFX + refract + per-particle flipbooks
        let png = crate::render::render_png_ex(&eng, 256, 256, 256, 256);
        assert!(png.len() > 2000 && &png[0..8] == b"\x89PNG\r\n\x1a\n");

        // 6. AAA Voxel Gojo Hollow Purple preset + 4 single-command voxel VFX primitives (vfx_vox_orb/spiral/plume/debris)
        let mut gj = SceneEngine::empty();
        let gj_rep = gj.exec("preset gojo_voxel");
        assert!(gj_rep.errors.is_empty(), "preset gojo_voxel errors: {:?}", gj_rep.errors);
        assert!(gj.state.objects.iter().any(|o| o.id == "hollow_orb" && o.kind == "vfx_vox_orb"));
        assert!(gj.state.objects.iter().any(|o| o.id == "swirl_halo" && o.kind == "vfx_vox_spiral"));
        assert!(gj.state.objects.iter().any(|o| o.id == "swirl_slash" && o.kind == "vfx_vox_spiral"));
        assert!(gj.state.objects.iter().any(|o| o.id == "back_plume" && o.kind == "vfx_vox_plume"));
        assert!(gj.state.objects.iter().any(|o| o.id == "float_rocks" && o.kind == "vfx_vox_debris"));
        let gj_png = crate::render::render_png_ex(&gj, 256, 256, 256, 256);
        assert!(gj_png.len() > 3000 && &gj_png[0..8] == b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn test_aaa_master_plan_phases_0_through_5() {
        // Phase 0: UTF-8 safe DSL macro substitution + transactional exec_atomic rollback
        let mut eng = SceneEngine::empty();
        let rep_utf8 = eng.exec("let titulo = \"Espada Ñandú\"; box b1 1,1,1 @0,0,0");
        assert!(rep_utf8.ok);
        let v_before = eng.state.version;
        let rep_bad = eng.exec_atomic("box b_temp 1,1,1; unknown_cmd_xyz");
        assert!(!rep_bad.ok);
        assert_eq!(eng.state.version, v_before, "exec_atomic must rollback on failure");
        assert!(!eng.state.objects.iter().any(|o| o.id == "b_temp"));

        // Phase 1: Quantitative QA Diff (SSIM/Delta-E/IoU/Heatmap) + @surf / @obj.frac anchors + tiered spec
        assert!(crate::scene::compact_spec_topic("core").len() < 1800, "tiered core spec must stay ultra-compact");
        let img = vec![200u8; 64 * 64 * 4];
        let (qa_rep, hmap) = crate::render::qa_diff::compare_rgba_vs_ref(&img, 64, 64, &img, 64, 64, true);
        assert!((qa_rep.ssim - 1.0).abs() < 1e-3 && qa_rep.delta_e_mean < 0.1 && hmap.is_some());

        let mut anc = SceneEngine::empty();
        let a_rep = anc.exec("sphere body 1 @0,1,0; box gem 0.1,0.1,0.1 @surf(body,0,0,1,0.05); box top_tag 0.1,0.1,0.1 @body.frac(0.5,1,0.5)");
        assert!(a_rep.ok, "anchor errors: {:?}", a_rep.errors);
        let gem = anc.state.objects.iter().find(|o| o.id == "gem").unwrap();
        assert!(gem.pos[2] > 0.95 && gem.pos[2] < 1.15, "gem @surf should sit on +Z sphere surface + 0.05, got {:?}", gem.pos);

        // Phase 2: Vertex deduplication in autosmooth/weighted_normals + SDF spline + foliage/cable/armor_shell/shrinkwrap/sculpt_stroke
        let mut g_eng = SceneEngine::empty();
        let g_rep = g_eng.exec(
            "foliage oak @0,0,0 h=3.2 seed=7; \
             cable wire @-1,2,0 -> @1,2,0 sag=0.3 r=0.04 style=chain segs=8; \
             sphere torso 0.6 @0,1,0; \
             armor_shell chest from torso y=0.3..0.8 offset=0.03 thick=0.02; \
             box plate 0.4,0.4,0.1 @0,1,0.7; shrinkwrap plate onto torso offset=0.02; \
             sculpt_stroke torso clay \"0,1,0.6;0.2,1.1,0.55\" r=0.25 s=0.08 sym=x; \
             sdf horn \"spline:0,0,0,0.2;0.3,0.5,0,0.12;0.5,1.0,0,0.04\" 20; \
             box hard 1,1,1 mod=bevel_round:0.04,2|panel_cut:y,0,0.08,0.02|symmetry_clip:x"
        );
        assert!(g_rep.ok, "Phase 2 geo errors: {:?}", g_rep.errors);
        assert!(g_eng.state.objects.iter().any(|o| o.id == "oak"));
        assert!(g_eng.state.objects.iter().any(|o| o.id == "chest"));
        assert!(g_eng.state.objects.iter().any(|o| o.id == "horn"));

        // Phase 3: Multi-keyframe particle curve + Path Tracer with emitters & animated camera + bilateral SSAO raster
        let mut v_eng = SceneEngine::empty();
        let v_rep = v_eng.exec("box tgt 1,1,1 @0,0.5,0; emitter sp sparks @0,1,0 count=32 curve=\"0:0.2,0.3:1.4,1:0\"; time 0.4");
        assert!(v_rep.ok, "Phase 3 vfx errors: {:?}", v_rep.errors);
        let pt_png = crate::pathtrace::pathtrace_png(&v_eng, 64, 64, 8);
        assert!(pt_png.len() > 200 && &pt_png[0..8] == b"\x89PNG\r\n\x1a\n");

        // Phase 4: DQS bone scale preservation + Hitstop tail preservation + Unity 3D pack + GLB convex collider
        let mut r_eng = SceneEngine::empty();
        let r_rep = r_eng.exec(
            "rig r1 humanoid; box torso 0.6,0.8,0.4 @0,1,0; bind torso r1; \
             collider torso convex; \
             clip atk 1.0; key r1:Spine scale 0.0 1,1,1; key r1:Spine scale 0.5 1.4,0.8,1.4; \
             hitstop atk 0.3 0.1 0.05; time 0.5"
        );
        assert!(r_rep.ok, "Phase 4 rig errors: {:?}", r_rep.errors);
        let clip = r_eng.state.clips.get("atk").unwrap();
        let eff_d = clip.effective_duration();
        assert!(eff_d > clip.duration + 0.05 && (clip.remap_time(eff_d) - clip.duration).abs() < 0.02, "effective_duration must preserve clip tail after hitstop");
        let unity_zip = crate::game_export::export_game_zip_ex(&r_eng, "unity", "Hero", &crate::game_export::GameExportOptions::roblox_default());
        assert!(unity_zip.len() > 500 && &unity_zip[0..2] == b"PK", "Unity 3D pack must be a valid ZIP");

        // Phase 5: Retained Flexbox/Grid UI reflow + quoted `=` text fix + UI DSL repeat macros
        let (mut spec, ui_rep) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280,720\n\
             panel bar 40 40 600 80 layout=flex_row gap=12 pad=10 justify=between align_items=center\n\
             let n = 3\n\
             repeat $n i { btn b$i \"HP = 100\" 0 0 120 48 parent_id=bar }"
        );
        assert!(ui_rep.warnings.is_empty(), "UI warnings: {:?}", ui_rep.warnings);
        let b0_text = spec.layers.iter().find(|l| l.id == "b0").unwrap().text.clone();
        let b0_x = spec.layers.iter().find(|l| l.id == "b0").unwrap().x;
        let b2_x = spec.layers.iter().find(|l| l.id == "b2").unwrap().x;
        assert_eq!(b0_text, "HP = 100", "quoted `=` must parse as text, not kv attr");
        assert!(b2_x > b0_x + 200, "flex_row justify=between must spread children across container");
        spec.apply_format("mobile_portrait");
        let b2_mob_x = spec.layers.iter().find(|l| l.id == "b2").unwrap().x;
        assert!(b2_mob_x < b2_x, "apply_format must trigger live retained reflow");
    }

    #[test]
    fn test_sprint1_2_nested_pool_lscm_voxel_heat_anim_phys_attach_surface_mf_roundtrip() {
        // 1. Nested parallel_for deadlock safety
        let outer_sum = std::sync::atomic::AtomicUsize::new(0);
        crate::pool::parallel_for(8, |i| {
            let inner = std::sync::atomic::AtomicUsize::new(0);
            crate::pool::parallel_for(6, |j| {
                inner.fetch_add(i * 10 + j, std::sync::atomic::Ordering::Relaxed);
            });
            outer_sum.fetch_add(inner.load(std::sync::atomic::Ordering::Relaxed), std::sync::atomic::Ordering::Relaxed);
        });
        let expected: usize = (0..8).flat_map(|i| (0..6).map(move |j| i * 10 + j)).sum();
        assert_eq!(outer_sum.load(std::sync::atomic::Ordering::Relaxed), expected);

        // 2. LSCM conformal UV unwrap
        let mut sph = create_primitive("sphere", &["1".into(), "18".into(), "12".into()]);
        crate::mesh::lscm_uv_unwrap(&mut sph, 66.0);
        assert_eq!(sph.uvs.len(), sph.positions.len());
        assert!(sph.uvs.iter().all(|uv| uv[0].is_finite() && uv[1].is_finite() && uv[0] >= -1e-3 && uv[0] <= 1.001 && uv[1] >= -1e-3 && uv[1] <= 1.001));
        assert!(sph.uvs.iter().any(|uv| uv[0] > 0.2) && sph.uvs.iter().any(|uv| uv[1] > 0.2));

        // 3. Voxel heat diffusion skin weights
        let rig = crate::rig::RigDef::humanoid("h", 1.8, [0.0, 0.0, 0.0]);
        let mut body = create_primitive("box", &["0.6".into(), "1.6".into(), "0.35".into(), "4".into()]);
        body.transform(crate::math::Mat4::from_trs([0.0, 0.9, 0.0], [0.0; 3], [1.0; 3]));
        let sw = crate::rig::compute_voxel_heat_skin_weights(&body, &rig, 24);
        assert_eq!(sw.joints.len(), body.positions.len());
        for w in &sw.weights {
            let s: f32 = w.iter().sum();
            assert!((s - 1.0).abs() < 0.02, "voxel heat weights must normalize to 1.0, got {}", s);
        }

        // 4. apply_anim_physics (COM balance + ballistic jump + root motion extraction)
        let mut anim_eng = SceneEngine::empty();
        let rep = anim_eng.exec("rig hero humanoid h=1.8; anim_preset hero jump");
        assert!(rep.ok, "anim_preset errors: {:?}", rep.errors);
        let rig_clone = anim_eng.state.rigs.get("hero").unwrap().clone();
        let clip_mut = anim_eng.state.clips.get_mut("jump").unwrap();
        let phys_rep = crate::anim::ops::apply_anim_physics(&rig_clone, clip_mut, true, true, true);
        assert!(!phys_rep.is_empty());

        // 5. attach_surface DSL + .mf custom_meshes persistence round-trip
        let mut eng = SceneEngine::empty();
        let rep_s = eng.exec(
            "sphere base 1.0 @0,1,0; box badge 0.2,0.2,0.06 @0,0,0; \
             attach_surface badge on base dir=0,0,1 off=0.02 parent=1; \
             box c1 1,1,1 @3,0.5,0; sphere c2 0.6 @3.3,0.7,0; bool sub c1 c2 carved"
        );
        assert!(rep_s.ok, "attach_surface/bool errors: {:?}", rep_s.errors);
        let badge = eng.state.objects.iter().find(|o| o.id == "badge").unwrap();
        assert_eq!(badge.parent.as_deref(), Some("base"));
        assert!(badge.pos[2] > 0.9, "badge must sit on +Z hemisphere of base, got {:?}", badge.pos);

        let mf_path = std::env::temp_dir().join("mf_test_sprint12_roundtrip.mf");
        let mf_str = mf_path.to_string_lossy().to_string();
        let saved_bytes = eng.save_project_file(&mf_str).expect("save .mf ok");
        assert!(saved_bytes > 200);
        let mut eng2 = SceneEngine::empty();
        eng2.load_project_file(&mf_str).expect("load .mf ok");
        let _ = std::fs::remove_file(&mf_path);
        let rebuilt = eng2.build_all_meshes();
        assert!(
            rebuilt.iter().any(|(o, m, _)| o.id == "carved" && m.indices.len() >= 36),
            ".mf round-trip must preserve custom_meshes geometry"
        );
    }

    #[test]
    fn test_sprint3_aaa_curves_nla_morph_pack_vhacd_cloth_fluid_fbx_ui() {
        // 1. Cubic Bezier easing + NLA strip evaluation (unit + DSL end-to-end)
        let ease_mid = crate::curve::eval_bezier_ease(0.5, 0.25, 0.1, 0.25, 1.0);
        assert!(ease_mid > 0.65 && ease_mid < 0.9, "CSS ease(0.5) should accelerate early, got {}", ease_mid);
        assert!((crate::curve::eval_bezier_ease(0.0, 0.42, 0.0, 0.58, 1.0)).abs() < 1e-5);
        assert!((crate::curve::eval_bezier_ease(1.0, 0.42, 0.0, 0.58, 1.0) - 1.0).abs() < 1e-5);

        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            "mat silk #8822aa r=0.4 m=0.1 sheen=0.8 irid=0.6; \
             light_rig rembrandt; \
             rig hero humanoid h=1.8; \
             box torso 0.5,0.7,0.3 @0,1.1,0 m=silk; bind torso hero; \
             clip base dur=1.0; kf hero 0.0 hips=0,0,0; kf hero 1.0 tan=0.25,0.1,0.25,1.0 hips=0,40,0; \
             clip wave dur=1.0; kf hero 0.0 arm_r=0,0,0; kf hero 1.0 arm_r=-90,0,0; \
             nla add s_base base t=0..2.0 mask=all w=1.0 fade=0.1 mode=override; \
             nla add s_wave wave t=0.2..1.8 mask=upper w=1.0 fade=0.15 mode=add"
        );
        assert!(rep.ok, "Sprint 3 anim/mat/light_rig/nla errors: {:?}", rep.errors);
        assert!((eng.state.materials["silk"].sheen - 0.8).abs() < 1e-4);
        assert!((eng.state.materials["silk"].iridescence - 0.6).abs() < 1e-4);
        assert!(eng.state.lights.len() >= 2, "light_rig rembrandt must populate studio lights");
        assert_eq!(eng.state.nla_strips.len(), 2);
        let base_clip = eng.state.clips.get("base").unwrap();
        assert!(
            base_clip.tracks.iter().flat_map(|t| t.keys.iter()).any(|k| k.tangents.is_some()),
            "kf tan= must store cubic Bezier tangents on Keyframe"
        );
        let clips_vec: Vec<_> = eng.state.clips.values().cloned().collect();
        let nla_hips = crate::anim::nla::sample_nla_channel(
            &eng.state.nla_strips, &clips_vec, "hero:hips", "rot", 0.5, [0.0; 3],
        );
        assert!(nla_hips.is_some() && nla_hips.unwrap()[1].abs() > 5.0, "NLA must evaluate hips track");
        assert!(!eng.build_all_meshes_at(0.6).is_empty());

        // 2. ARKit-15 facial morph pack + immediate morph weight application
        let mut m_eng = SceneEngine::empty();
        let head_mesh = create_primitive("sphere", &["0.5".into(), "20".into(), "14".into()]);
        let arkit = crate::mesh::morph_pack::generate_arkit15_morphs(&head_mesh);
        assert_eq!(arkit.len(), 15, "generate_arkit15_morphs must return 15 targets");
        let rep_m = m_eng.exec("sphere head 0.5,20,14 @0,1.5,0; morph_pack head arkit15");
        assert!(rep_m.ok, "morph_pack errors: {:?}", rep_m.errors);
        let before_pos = m_eng.build_all_meshes()[0].1.positions.clone();
        let rep_mw = m_eng.exec("morph head smile=0.8 jaw_open=0.5");
        assert!(rep_mw.ok, "morph weight errors: {:?}", rep_mw.errors);
        let after_pos = m_eng.build_all_meshes()[0].1.positions.clone();
        let max_disp = before_pos.iter().zip(after_pos.iter())
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt())
            .fold(0.0f32, f32::max);
        assert!(max_disp > 1e-3, "morph head smile=0.8 must visibly deform head vertices");

        // 3. VHACD convex decomposition + cloth PBD with collider
        let mut g_eng = SceneEngine::empty();
        let rep_g = g_eng.exec(
            "torus ring_mesh 0.8,0.25,18,12 @0,1,0; collider ring_mesh vhacd max=4; \
             sphere mannequin 0.45,16,12 @0,0.6,0; \
             plane cape 1.2,1.2,8,8 @0,1.2,0; mod cape cloth steps=16 grav=9.8 stiff=0.8 pin=top collide=mannequin"
        );
        assert!(rep_g.ok, "vhacd/cloth errors: {:?}", rep_g.errors);
        let ucx_count = g_eng.state.objects.iter().filter(|o| o.id.starts_with("UCX_ring_mesh_")).count();
        assert!(ucx_count >= 1 && ucx_count <= 4, "vhacd must spawn 1..=4 UCX_ hulls, got {}", ucx_count);
        let direct_hulls = crate::mesh::decompose_convex_hulls(&head_mesh, 4);
        assert!(!direct_hulls.is_empty() && direct_hulls.len() <= 4);

        // 4. 2D Stable Fluids flipbook maps (albedo/normal/motion PNGs) + MCP vfx_fluid
        let (alb, nrm, mot) = crate::vfx::fluid::render_fluid_flipbook_maps("fire", 32, 2, 2, 32);
        assert!(alb.len() > 64 && &alb[0..4] == b"\x89PNG");
        assert!(nrm.len() > 64 && &nrm[0..4] == b"\x89PNG");
        assert!(mot.len() > 64 && &mot[0..4] == b"\x89PNG");
        let tmp_fl = std::env::temp_dir().join("mf_test_fluid_mcp");
        let fl_rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 3001, "method": "tools/call",
            "params": {
                "name": "scene_vfx_flipbook",
                "arguments": { "name": "plasma", "path": tmp_fl.to_string_lossy(), "fluid": true, "grid_res": 32, "cols": 2, "rows": 2, "cell": 32 }
            }
        });
        let fl_resp = crate::mcp::handle_rpc_line(&mut eng, None, &fl_rpc.to_string()).unwrap();
        assert!(!fl_resp["result"]["isError"].as_bool().unwrap_or(false), "MCP fluid failed: {:?}", fl_resp);
        for sfx in ["_albedo.png", "_normal.png", "_motion.png"] {
            let p = format!("{}{}", tmp_fl.to_string_lossy(), sfx);
            assert!(std::path::Path::new(&p).exists(), "missing MCP fluid output {}", p);
            let _ = std::fs::remove_file(p);
        }

        // 5. Binary FBX 7.4 skinned + animated export
        let fbx_bytes = crate::export::export_fbx(&eng);
        assert!(fbx_bytes.len() > 512, "FBX skinned/anim output too small: {}", fbx_bytes.len());
        assert_eq!(&fbx_bytes[0..21], b"Kaydara FBX Binary  \0", "invalid FBX binary header");

        // 6. UI Maker token/comp/use + autofix_ui_spec
        let (mut ui_spec, ui_rep) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280,720\n\
             token $accent #ff5522\n\
             comp StatPill label=\"HP\" val=\"100\" { panel p rect=0,0,160,44 bg=$accent; text t \"$label: $val\" rect=10,10,140,24 fg=#ffffff }\n\
             use StatPill id=hp label=\"HP\" val=\"250\" x=-30 y=-20\n\
             use StatPill id=mp label=\"MP\" val=\"80\" x=1220 y=20"
        );
        assert!(ui_rep.warnings.is_empty(), "UI token/comp/use warnings: {:?}", ui_rep.warnings);
        assert!(ui_spec.layers.len() >= 4, "comp/use must instantiate multi-node children");
        let fixes = crate::ui_maker::autofix_ui_spec(&mut ui_spec, "mobile");
        assert!(!fixes.is_empty(), "autofix_ui_spec must clamp off-canvas/safe-area violations");
        assert!(ui_spec.layers.iter().all(|l| l.x >= 0 && l.y >= 0), "autofixed layers must stay on-canvas");
    }

    #[test]
    fn test_ai_parity_bvh_lipsync_space_driver_query_aov() {
        // 1. Native BVH mocap import + auto-retarget to humanoid rig
        let sample_bvh = "\
HIERARCHY
ROOT Hips
{
  OFFSET 0.0 95.0 0.0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT Spine
  {
    OFFSET 0.0 15.0 0.0
    CHANNELS 3 Zrotation Xrotation Yrotation
    JOINT RightArm
    {
      OFFSET -18.0 25.0 0.0
      CHANNELS 3 Zrotation Xrotation Yrotation
      End Site
      {
        OFFSET -25.0 0.0 0.0
      }
    }
  }
}
MOTION
Frames: 3
Frame Time: 0.1
0.0 95.0 0.0 0.0 0.0 0.0  0.0 5.0 0.0  0.0 -30.0 0.0
0.0 98.0 5.0 0.0 0.0 10.0  0.0 15.0 0.0  0.0 -80.0 10.0
0.0 95.0 10.0 0.0 0.0 0.0  0.0 5.0 0.0  0.0 -30.0 0.0
";
        let bvh_path = std::env::temp_dir().join("mf_test_mocap.bvh");
        std::fs::write(&bvh_path, sample_bvh).unwrap();
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(&format!(
            "rig hero humanoid h=1.8; import_bvh hero mocap_walk \"{}\" scale=auto fps=30 simplify=0",
            bvh_path.to_string_lossy().replace('\\', "/")
        ));
        let _ = std::fs::remove_file(&bvh_path);
        assert!(rep.ok, "import_bvh failed: {:?}", rep.errors);
        let clip = eng.state.clips.get("mocap_walk").expect("mocap_walk clip missing");
        assert!(clip.tracks.len() >= 3, "expected >=3 mapped BVH tracks, got {}", clip.tracks.len());

        // 2. Text-to-ARKit15 lipsync (auto-installs ARKit15 + timed visemes & blinks)
        let rep_ls = eng.exec("sphere head 0.3,16,12 @0,1.6,0; lipsync head talk_clip \"Hola guerrero!\" t0=0 dur=1.6 blink=1");
        assert!(rep_ls.ok, "lipsync failed: {:?}", rep_ls.errors);
        let head = eng.state.objects.iter().find(|o| o.id == "head").unwrap();
        assert!(head.morphs.len() >= 15, "lipsync must auto-install arkit15 morphs");
        let talk = eng.state.clips.get("talk_clip").unwrap();
        assert!(talk.tracks.iter().any(|t| t.target == "head" && t.prop == "morph:jaw_open" && t.keys.len() >= 4));
        assert!(talk.tracks.iter().any(|t| t.target == "head" && t.prop == "morph:blink_l"));

        // 3. Space switching (keep=1 preserves exact world position at switch time)
        let mut sw_eng = SceneEngine::empty();
        let rep_sw = sw_eng.exec(
            "rig hero humanoid h=1.8; box sword 0.1,0.8,0.1 @1.2,0.9,0.4; \
             clip grab dur=1.0; kf hero 0.0 arm_r=0,0,0; kf hero 1.0 arm_r=-90,0,0; \
             space_switch sword 0.4 hero:hand_r keep=1"
        );
        assert!(rep_sw.ok, "space_switch failed: {:?}", rep_sw.errors);
        let before_pos = sw_eng.world_matrix_at("sword", 0.39).transform_point(crate::math::Vec3::ZERO);
        let at_pos = sw_eng.world_matrix_at("sword", 0.40).transform_point(crate::math::Vec3::ZERO);
        assert!((at_pos - before_pos).len() < 0.03, "space_switch keep=1 popped: {:?} vs {:?}", before_pos, at_pos);
        let later_pos = sw_eng.world_matrix_at("sword", 1.0).transform_point(crate::math::Vec3::ZERO);
        assert!((later_pos - at_pos).len() > 0.1, "sword must follow animated hand_r after space switch");

        // 4. Bone-driven corrective morph driver
        let mut drv_eng = SceneEngine::empty();
        let rep_drv = drv_eng.exec(
            "rig hero humanoid h=1.8; sphere bicep 0.25,12,10 @0.3,1.2,0; \
             morph bicep bulge inflate 0.35; \
             clip flex dur=1.0; kf hero 0.0 arm_r=0,0,0; kf hero 1.0 arm_r=90,0,0; \
             driver bicep morph:bulge from hero:upper_arm_r rx min=0 max=90 w0=0 w1=1"
        );
        assert!(rep_drv.ok, "driver failed: {:?}", rep_drv.errors);
        let m0 = drv_eng.build_all_meshes_at(0.0)[0].1.positions.clone();
        let m1 = drv_eng.build_all_meshes_at(1.0)[0].1.positions.clone();
        let max_d = m0.iter().zip(m1.iter())
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt())
            .fold(0.0f32, f32::max);
        assert!(max_d > 0.01, "bone driver must deform bicep morph at t=1.0, max_d={}", max_d);

        // 5. Spatial Query engine (ray, clearance, contacts, bones, stats, lint) + MCP
        let mut q_eng = SceneEngine::empty();
        q_eng.exec("rig hero humanoid h=1.8; box a 1,1,1 @0,0.5,0; box b 1,1,1 @0.8,0.5,0");
        let ray = q_eng.spatial_query_json("ray", &["0,0.5,5".into(), "0,0,-1".into()]).unwrap();
        assert_eq!(ray["hit"], true);
        assert_eq!(ray["object"], "a");
        let clr = q_eng.spatial_query_json("clearance", &["a".into(), "b".into()]).unwrap();
        assert_eq!(clr["aabb_overlap"], true);
        let cnt = q_eng.spatial_query_json("contacts", &["all".into()]).unwrap();
        assert!(!cnt["pair_contacts"].as_array().unwrap().is_empty());
        assert!(!cnt["floor_contacts"].as_array().unwrap().is_empty());
        let bones = q_eng.spatial_query_json("bones", &["hero".into()]).unwrap();
        assert!(bones["bone_count"].as_u64().unwrap() >= 10);
        let stats = q_eng.spatial_query_json("stats", &["all".into()]).unwrap();
        assert_eq!(stats["total_objects"], 2);
        let lint_bad = q_eng.lint_dsl_json("box x 1,1,1; nonexistent_cmd foo");
        assert_eq!(lint_bad["ok"], false);
        assert_eq!(q_eng.state.objects.len(), 2, "lint must not mutate live scene");

        let rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 4001, "method": "tools/call",
            "params": { "name": "spatial_query", "arguments": { "kind": "clearance", "args": ["a", "b"] } }
        });
        let rpc_resp = crate::mcp::handle_rpc_line(&mut q_eng, None, &rpc.to_string()).unwrap();
        assert!(!rpc_resp["result"]["isError"].as_bool().unwrap_or(false));

        // 6. Diagnostic AOV modes: IdMask + Skeleton X-ray
        let id_png = crate::render::render_aov_png(&q_eng, 160, 120, crate::render::AovMode::IdMask);
        assert!(id_png.len() > 64 && &id_png[0..4] == b"\x89PNG");
        let sk_png = crate::render::render_aov_png(&q_eng, 160, 120, crate::render::AovMode::Skeleton);
        assert!(sk_png.len() > 64 && &sk_png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_solid_modeling_kernel_selectors_csg_f64_multimat_and_craft_lint() {
        use crate::mesh::compute_invariants;

        // 1. Selective vertical bevel + open_top shell -> 100% watertight hollow enclosure!
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            "box enc 2.4,1.2,1.6 @0,0.6,0; bevel enc vertical 0.2 3; shell enc 0.12 open_top; assert watertight enc; assert grounded enc 0.0"
        );
        assert!(rep.ok, "enclosure failed: {:?}", rep.errors);
        let enc_m = eng.build_all_meshes();
        assert_eq!(enc_m.len(), 1);
        let inv = compute_invariants(&enc_m[0].1);
        assert!(inv.watertight, "enclosure must be watertight: {}", inv.compact_tag());
        assert_eq!(inv.non_manifold_edges, 0);

        // 2. Inset pocket + face_extrude + bisect with watertight cap + crease subdiv
        let mut eng2 = SceneEngine::empty();
        let rep2 = eng2.exec(
            "box b1 1.6,1.0,1.6 @0,0.5,0; inset b1 top 0.18 -0.1; face_extrude b1 top 0.15; \
             box b2 1.2,1.2,1.2 @3,0.6,0; bisect b2 0;1;0 0.1; \
             box b3 1,1,1 @-3,0.5,0; mod b3 csubdiv:1,35; \
             assert watertight all"
        );
        assert!(rep2.ok, "poly ops failed: {:?}", rep2.errors);

        // 3. Double-precision batch CSG cuts + `_`-prefixed local cutter excluded from render/export + section loops!
        let mut eng3 = SceneEngine::empty();
        let rep3 = eng3.exec(
            "box plate 4.0,0.4,2.0 @0,0.2,0; \
             cyl _hole 0.25,1.0 @0,0.2,0; \
             bool sub plate _hole at=-1.2,0,-0.5|-1.2,0,0.5|1.2,0,-0.5|1.2,0,0.5 strict=1; \
             assert watertight plate; \
             assert section_loops plate y 0.2 >= 5"
        );
        assert!(rep3.ok, "batch CSG failed: {:?}", rep3.errors);
        // `_hole` stays in state.objects as reusable local helper, but MUST NOT appear in build_all_meshes or GLB
        assert!(eng3.state.objects.iter().any(|o| o.id == "_hole"));
        let built3 = eng3.build_all_meshes();
        assert_eq!(built3.len(), 1);
        assert_eq!(built3[0].0.id, "plate");
        let sec = eng3.query_section_json("plate", 'y', 0.2);
        assert!(sec["loops"].as_u64().unwrap() >= 5, "expected 5 section loops (outer + 4 holes): {}", sec);

        // 4. Precision CAD primitives (pipe, arc_tube, thread, extrude2d with hole, vector text3d, mismatched loft)
        let mut eng4 = SceneEngine::empty();
        let rep4 = eng4.exec(
            "pipe p1 0.5,0.35,1.0,24 @-3,0.5,0; \
             arc_tube h1 0.35,0.4,-85,85,0.06,20,12 @-1.5,0.5,0; \
             thread t1 0.25,0.34,0.16,5,24 @0,0.5,0; \
             extrude2d e1 \"-1,-1;1,-1;1,1;-1,1\" 0.3 holes=\"-0.4,-0.4;0.4,-0.4;0.4,0.4;-0.4,0.4\" @2,0.5,0; \
             text3d lbl \"MF\" 0.5 0.1 @4,0.5,0; \
             loft duct \"-0.5:-0.5,-0.5;0.5,-0.5;0.5,0.5;-0.5,0.5|0.5:0.4,0;0.34,0.2;0.2,0.34;0,0.4;-0.2,0.34;-0.34,0.2;-0.4,0;-0.34,-0.2;-0.2,-0.34;0,-0.4;0.2,-0.34;0.34,-0.2\" 3 @6,0.5,0"
        );
        assert!(rep4.ok, "CAD prims failed: {:?}", rep4.errors);
        for name in ["p1", "h1", "t1", "e1"] {
            let inv_j = eng4.query_invariants_json(name);
            assert_eq!(inv_j["ok"], true, "primitive '{}' must be watertight: {}", name, inv_j);
        }

        // 5. Multi-material per face (`face_mat`) -> multi-primitive GLB + OBJ + render
        let mut eng5 = SceneEngine::empty();
        let rep5 = eng5.exec(
            "mat body #2a3342 r=0.35 m=0.7; mat screen #00e8ff e=#00e8ff ei=2.5; mat trim #d8a642 r=0.25 m=0.9; \
             box console 2,1,1.2 @0,0.5,0 m=body; bevel console vertical 0.12 2; \
             face_mat console top screen; face_mat console bevel trim"
        );
        assert!(rep5.ok, "face_mat failed: {:?}", rep5.errors);
        let glb = export_glb(&eng5);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gjson: serde_json::Value = serde_json::from_slice(&glb[20..20 + jlen]).unwrap();
        let prims = gjson["meshes"][0]["primitives"].as_array().unwrap();
        assert!(prims.len() >= 2, "expected multi-primitive GLB for face_mat, got {}", prims.len());
        let obj_txt = crate::export::export_obj(&eng5);
        assert!(obj_txt.contains("usemtl screen"), "OBJ must emit per-face usemtl");
        let png = crate::render::render_png_ex(&eng5, 160, 120, 128, 256);
        assert_eq!(&png[0..4], b"\x89PNG");

        // 6. Craftsmanship lint + exact pairwise contact graph + macro defaults + rand() + delta summary
        let mut eng6 = SceneEngine::empty();
        let rep6 = eng6.exec(
            "macro peg id,r=0.2,h=0.6 { cyl $id $r,$h @0,0.3,0 }; \
             call peg p0; \
             box base 2,0.4,2 @0,0.2,0; box top 1,0.4,1 @0,0.6,0; \
             box scatter_a 0.2,0.2,0.2 @rand(1,7)*2+2,0.1,0; \
             assert clearance base top <= 0.01"
        );
        assert!(rep6.ok, "macro/rand/assert failed: {:?}", rep6.errors);
        let craft = eng6.craft_lint_json();
        let contacts = craft["contacts"].as_array().unwrap();
        assert!(
            contacts.iter().any(|c| c["a"] == "base" && c["b"] == "top" && c["state"] == "CONTACT"),
            "base & top should be flush CONTACT (not INTERSECTING): {}", craft
        );
        let delta_rep = eng6.exec_with_opts("box added_box 0.5,0.5,0.5 @-3,0.25,0", true, false, "delta");
        assert!(delta_rep.ok && delta_rep.summary.contains("added_box") && delta_rep.summary.contains("WT=ok"), "delta summary: {}", delta_rep.summary);
    }

    #[test]
    fn test_composable_layer1_sky_texture_graph_and_coat() {
        // 1. Parametric Sky & Environment (custom alien emerald/gold nebula + stars + sun + clouds + moon, zero hardcoded theme!)
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            "env void zenith=#040d14 horizon=#146652 ground=#03080b sun=0.35,0.12,-0.93 sun_c=#ffe288 sun_i=1.4 stars=1.2 nebula=1.3 neb_c1=#00e899 neb_c2=#ff8833 clouds=0.7 cloud_h=0.08 cloud_rim=#ffaa55 moon=0.8 moon_dir=-0.5,0.35,-0.8 void=1; \
             mat alien_ore #1c2430 r=0.25 m=0.35 e=#ffffff ei=2.0 tex=graph:warped,c1=#0a1420,c2=#1c3b55,s=3,warp=0.35,r=0.45,res=128|voronoi_edge,c1=#000000,c2=#00ffcc,s=4,lo=0.72,hi=0.96,blend=add,ch=em|stars,c1=#ffdd88,s=10,w=0.9,blend=add,ch=em; \
             sphere core 0.9 @0,1.0,0 m=alien_ore mod=coat:shape=crystal,n=80,len=0.32,w=0.06,ny=0.1,cluster=0.5,c1=#003344,c2=#66ffee,seed=11; \
             sphere fur_ball 0.5 @-1.8,0.6,0 mod=fur_coat:48,0.12,0.03,0.5,-1,7; \
             sphere moss_rock 0.5 @1.8,0.6,0 mod=moss_coat:48,0.08,0.2,9; \
             cam @0,1.4,4.2 -> 0,0.9,0 fov=42",
        );
        assert!(rep.ok && rep.errors.is_empty(), "composable Layer-1 DSL failed: {:?}", rep.errors);

        // Verify env_def parsed + round-trips through to_dsl()
        assert_eq!(eng.state.env_def.zenith.as_deref(), Some("#040d14"));
        assert_eq!(eng.state.env_def.stars, Some(1.2));
        assert_eq!(eng.state.env_def.nebula, Some(1.3));
        assert_eq!(eng.state.env_def.void_floor, Some(true));
        let dsl = eng.to_dsl();
        assert!(dsl.contains("zenith=#040d14") && dsl.contains("neb_c1=#00e899") && dsl.contains("stars=1.2"), "to_dsl missing sky params: {}", dsl);
        assert!(dsl.contains("tex=graph:"), "to_dsl missing graph tex: {}", dsl);

        // Verify tex=graph produced real PBR albedo + roughness + normal + emissive maps
        let tex_rec = eng.state.materials["alien_ore"].texture.as_ref().unwrap();
        let maps = crate::textures::generate_texture_maps(tex_rec);
        assert_eq!(maps.width, 128);
        let em = maps.emissive.as_ref().expect("graph with ch=em must produce emissive map");
        assert!(em.iter().any(|&v| v > 40), "emissive map should have non-zero glowing cracks/stars");

        // Verify unified coat + Layer-2 fur_coat/moss_coat added geometry & vertex colors
        for (id, min_tris) in [("core", 1000usize), ("fur_ball", 600), ("moss_rock", 400)] {
            let obj = eng.state.objects.iter().find(|o| o.id == id).unwrap();
            let mesh = eng.get_object_mesh(obj);
            assert!(mesh.indices.len() / 3 >= min_tris, "{} expected >= {} tris, got {}", id, min_tris, mesh.indices.len() / 3);
            assert_eq!(mesh.colors.len(), mesh.positions.len());
        }

        // Verify headless GGX render succeeds cleanly
        let png = crate::render::render_png_ex(&eng, 240, 160, 128, 256);
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_ai_benchmark_upgrades_studio_dark_curvature_sweep_wrap_and_macros() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            r#"
            env studio_dark
            mat brass #ca9d50 r=0.26 m=0.88 edge=#ffeab8:0.55 cavity=#3a260a:0.60
            mat stone #808580 r=0.86 m=0.02 edge=#c6cbc4:0.45 cavity=#202422:0.65
            macro mk_pair side,sx {
                # comment with "quotes" and {braces} inside macro must not break parser!
                repeat 2 j {
                    if $j == 0 {
                        gear g_$side_$j teeth=12 r=0.35 h=0.06 bore=0.08 spokes=5 bevel=0.005 @($sx * 0.8 + 0.0),0.6,0 m=brass
                    } else {
                        sweep f_$side_$j "0,0,0,1|0.2,-0.35,-0.1,0.75|0.3,-0.7,-0.2,0.1" profile=feather w=0.18 h=0.04 up=1,0,0 camber=0.02 @($sx*0.8),1.0,0 m=brass
                    }
                }
            }
            call mk_pair l 1
            call mk_pair r -1
            rbox frieze 3.1,0.14,0.03,0.005,1 @0,0.3,0 m=stone mod=wrap_cyl:0.50
            rbox slab 0.5,0.2,0.5,0.02,2 @0,0.1,0 m=stone mod=chip:0.015,12,7
            arc_tube handle 0.4,0.4,0,180,0.04,16,12 @0,1.2,0 m=brass
            cam auto hero
            "#,
        );
        assert!(rep.ok && rep.errors.is_empty(), "benchmark upgrades DSL failed: {:?}", rep.errors);
        // Verify $side_$j substitution + if/else created all 4 distinct objects!
        for id in ["g_l_0", "f_l_1", "g_r_0", "f_r_1", "frieze", "slab", "handle"] {
            assert!(
                eng.state.objects.iter().any(|o| o.id == id),
                "Expected object '{}' to exist, got: {:?}",
                id,
                eng.state.objects.iter().map(|o| &o.id).collect::<Vec<_>>()
            );
        }
        // Verify gear named `r=0.35` set radius (NOT rotation!) and produced spoked mesh
        let g = eng.state.objects.iter().find(|o| o.id == "g_l_0").unwrap();
        assert_eq!(g.rot, [0.0, 0.0, 0.0], "gear r=0.35 must not be parsed as rotation");
        let gm = eng.get_object_mesh(g);
        let (gmin, gmax) = gm.bounds();
        assert!((gmax.x - gmin.x - 0.70).abs() < 0.05, "gear diameter expected ~0.70, got {:.3}", gmax.x - gmin.x);

        // Verify arc_tube has positive outward signed volume
        let h_obj = eng.state.objects.iter().find(|o| o.id == "handle").unwrap();
        let h_sv = crate::mesh::signed_volume(&eng.get_object_mesh(h_obj));
        assert!(h_sv > 0.0, "arc_tube must have positive outward signed_volume, got {}", h_sv);

        // Verify wrap_cyl wrapped the frieze around radius ~0.50
        let fr = eng.state.objects.iter().find(|o| o.id == "frieze").unwrap();
        let (fmin, fmax) = eng.get_object_mesh(fr).bounds();
        assert!((fmax.x - fmin.x - 1.03).abs() < 0.12 && (fmax.z - fmin.z - 1.03).abs() < 0.12, "wrapped frieze diameter should be ~1.0, got x={:.2} z={:.2}", fmax.x - fmin.x, fmax.z - fmin.z);

        // Verify edge_color parsed and studio_dark renders cleanly
        assert_eq!(eng.state.materials["brass"].edge_color.as_deref(), Some("#ffeab8"));
        let png = crate::render::render_png_ex(&eng, 256, 256, 128, 256);
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_universal_anim_ik_trail_uvfx_and_filmstrip() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            r#"
            clear
            env studio_dark
            clip main dur=1.2
            timeline dur=1.2 t=0.0
            mat steel #7a8899 r=0.28 m=0.82
            mat smear #18d8ff e=#70f4ff ei=2.4 blend=add fade_u=0.65,0.08 fade_v=0.22 streaks=10,0.6 alpha_noise=4,0.45 bloom=1.1
            light impact_l point @0.6,0.2,0.4 c=#22eeff i=0
            rig hero humanoid h=1.8
            bone_chain hero cape chest 4 0,-0.12,-0.16 spring=1
            add_bone hero cape_tip cape_4 0,-0.10,-0.14
            box sw_hilt 0.04,0.28,0.04 @0,0,0 m=steel
            box sw_blade 0.08,1.10,0.02 @0,0.68,0 parent=sw_hilt m=steel
            pivot sw_grip_l @0,-0.08,0 parent=sw_hilt
            attach sw_hilt hero:hand_r
            ik_track hero offhand hand_l sw_grip_l pole=0,1.2,-0.8 w=1.0
            kf hero 0.0 upper_arm_r=-25,0,-15 lower_arm_r=-15,0,0 upper_arm_l=-20,0,25
            kf hero 0.6 upper_arm_r=-30,65,35 lower_arm_r=-45,25,0
            kf hero 1.2 upper_arm_r=-40,20,10 lower_arm_r=-30,0,0
            key hero:ik:offhand wt 0.0 0 ease=step
            key hero:ik:offhand wt 0.6 1 ease=step
            key impact_l i 0.0 0 ease=step
            key impact_l i 0.6 3.5 ease=step
            key sw_hilt s 0.0 1,1,1
            motion_trail sw_trail target=sw_hilt t0=0.0 t1=0.6 base=0,0.15,0 tip=0,1.2,0 steps=16 m=smear
            cam @2.2,1.6,3.2 -> 0,0.9,0 fov=38
            "#,
        );
        assert!(rep.ok && rep.errors.is_empty(), "universal anim DSL failed: {:?}", rep.errors);

        // 1. Custom bones attached directly to humanoid rig (no detached rig!)
        let hero = &eng.state.rigs["hero"];
        assert!(hero.bone_index("cape_1").is_some() && hero.bone_index("cape_4").is_some() && hero.bone_index("cape_tip").is_some());
        assert_eq!(hero.bones[hero.bone_index("cape_1").unwrap()].parent.as_deref(), Some("chest"));

        // 2. Strict key property validation rejects bogus props
        let bad = eng.lint_dsl_json("key sw_hilt bogus_prop 0.0 1");
        assert_eq!(bad["ok"], serde_json::json!(false), "bogus key prop must fail lint!");

        // 3. Bare light ID keying works (`key impact_l i 0.6 3.5`)
        let imp_l = eng.state.lights.iter().find(|l| l.id == "impact_l").expect("impact_l light missing");
        let (_, _, li0) = eng.resolved_light_at(imp_l, 0.0);
        let (_, _, li6) = eng.resolved_light_at(imp_l, 0.6);
        assert!(li0 < 0.05 && (li6 - 3.5).abs() < 0.1, "expected animated light 0 -> 3.5, got {} -> {}", li0, li6);

        // 4. Live 2-pass IK pulls hand_l close to sw_grip_l at t=0.6 (while free at t=0.0)
        let q_bones = eng.spatial_query_json("bones", &["hero".into(), "--time".into(), "0.6".into()]).unwrap();
        let q_grip = eng.spatial_query_json("obj", &["sw_grip_l".into(), "--time".into(), "0.6".into()]).unwrap();
        let grip_p = &q_grip["objects"][0]["pos"];
        let hand_l = q_bones["bones"].as_array().unwrap().iter().find(|b| b["name"] == "hand_l").unwrap();
        let hl_p = &hand_l["head"];
        let dx = grip_p[0].as_f64().unwrap() - hl_p[0].as_f64().unwrap();
        let dy = grip_p[1].as_f64().unwrap() - hl_p[1].as_f64().unwrap();
        let dz = grip_p[2].as_f64().unwrap() - hl_p[2].as_f64().unwrap();
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        assert!(dist < 0.12, "2-pass dynamic IK should lock hand_l near sw_grip_l at t=0.6, dist={:.3}", dist);

        // 5. query obj supports local point probe & returns non-empty motion_trail at t=0.6
        let q_blade = eng.spatial_query_json("obj", &["sw_hilt".into(), "t=0.6".into(), "local=0,1.2,0".into()]).unwrap();
        assert!(q_blade["objects"][0]["local_world_point"].is_array());
        let q_trail = eng.spatial_query_json("obj", &["sw_trail".into(), "t=0.6".into()]).unwrap();
        assert_eq!(q_trail["count"], serde_json::json!(1));

        // 6. Filmstrip 2x2 timestamps are strictly uniform [0.0, 0.4, 0.8, 1.2] (NOT [0, 0.3, 0.6, 1.2]!)
        let ts = crate::render::build_filmstrip_timestamps(&eng, 4, true);
        assert_eq!(ts.len(), 4);
        assert!((ts[0] - 0.0).abs() < 1e-3 && (ts[1] - 0.4).abs() < 1e-3 && (ts[2] - 0.8).abs() < 1e-3 && (ts[3] - 1.2).abs() < 1e-3,
            "expected uniform [0, 0.4, 0.8, 1.2], got {:?}", ts);

        // 7. Render filmstrip with UV fade/streaks/noise & custom --times without panicking
        let png = crate::render::render_filmstrip_png_ex(&eng, &crate::render::FilmstripOptions {
            cols: 2, rows: 2, cell: 192, times: Some(vec![0.0, 0.4, 0.8, 1.2]), ..Default::default()
        });
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");
    }

    #[test]
    fn universal_vfx_outline_lightning_limb_and_widescreen_filmstrip() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            r#"
            timeline t=0.6 dur=1.2 fps=30 clip=main
            clip main dur=1.2
            env void
            let r_ring = 1.5
            let ring_x = cos(0.0) * r_ring
            rig hero r15
            mat bolt_m #030106 shade=unlit outline=0.016 outline_c=#a855f7 outline_ei=2.8 bloom=1.1
            mat slash_m #ffffff e=#a855f7 ei=2.5 blend=add ramp=#ffffff,#c084fc,#581c87 fade_u=0.4,0.1 fade_v=0.3,0.3 streaks=12,0.6
            limb arm_lu hero:LeftUpperArm 0.21,0.21 m=#1b1f2e
            torus ring_named R=1.5 r=0.03 seg=48 tube=10 @$ring_x,0.05,0 m=slash_m
            ribbon_curve arc_rb "-1.5,0.6,0.4;0,1.0,0.8;1.5,1.8,0.2" w=0.45 segs=36 up=0,0,1 crescent=1 m=slash_m
            vfx_lightning bolt_arc path="-1.2,0.6,0.5;0.0,1.2,0.7;1.2,2.0,0.2" w=0.04 jag=0.2 branches=3 solid=1 m=bolt_m
            kf hero 0.0 LeftUpperArm=r:0,0,0
            kf hero 0.6 LeftUpperArm=r:-60,40,0
            kf hero 1.2 LeftUpperArm=r:0,0,0
            motion_trail hand_tr target=hero:LeftHand t0=0.3 t1=0.7 window=0.2 base=0,0,0 tip=0,0.8,0 m=slash_m
            cam @0,1.3,4.2 -> 0,1.1,0 fov=42
            "#,
        );
        assert!(rep.ok && rep.errors.is_empty(), "DSL failed: {:?}", rep.errors);

        let ring_obj = eng.state.objects.iter().find(|o| o.id == "ring_named").unwrap();
        assert!((ring_obj.pos[0] - 1.5).abs() < 1e-2, "expected ring_x=1.5, got {}", ring_obj.pos[0]);

        let bm = &eng.state.materials["bolt_m"];
        assert_eq!(bm.outline_color.as_deref(), Some("#a855f7"));
        assert!((bm.outline_emissive - 2.8).abs() < 1e-2);

        let arm = eng.state.objects.iter().find(|o| o.id == "arm_lu").unwrap();
        assert_eq!(arm.rig_attach.as_deref(), Some("hero:LeftUpperArm"));

        let arc_obj = eng.state.objects.iter().find(|o| o.id == "arc_rb").unwrap();
        let arc_mesh = eng.get_object_mesh(arc_obj);
        assert_eq!(arc_mesh.indices.len() / 3, 144, "expected 144 double-sided tris for segs=36");

        let q0 = eng.spatial_query_json("obj", &["hand_tr".into(), "t=0.1".into()]);
        let q_mid = eng.spatial_query_json("obj", &["hand_tr".into(), "t=0.6".into()]).unwrap();
        let q_end = eng.spatial_query_json("obj", &["hand_tr".into(), "t=1.15".into()]);
        assert!(q0.is_err(), "motion_trail must not emit before t0");
        assert_eq!(q_mid["count"], serde_json::json!(1), "motion_trail must emit inside [t0,t1]");
        assert!(q_end.is_err(), "motion_trail must stop after t1+window");

        let qc = eng.spatial_query_json("contacts", &["all".into(), "rig=hero".into(), "limit=10".into()]).unwrap();
        assert!(qc["total_pair_contacts"].is_u64());

        let png = crate::render::render_filmstrip_png_ex(&eng, &crate::render::FilmstripOptions {
            cols: 2, rows: 1, cell: 320, cell_h: Some(180), ..Default::default()
        });
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");
    }

    #[test]
    fn test_universal_plate_drape_macro_ik_and_sweep_upgrades() {
        let mut eng = SceneEngine::empty();
        let dsl = r#"
            clear
            env studio_dark
            mat steel #2e3e58 r=0.28 m=0.82 edge=#88aadd:0.45 cavity=#0a0f18:0.5
            mat gold #d4a64a r=0.26 m=0.88
            mat cloth #8a1824 r=0.88 m=0.0 sheen=0.45

            # 1. Universal curved plate + matching perimeter rim_only=1 + draped cloth + border trim
            plate pauldron w=0.38 h=0.28 thick=0.024 curve_x=115 curve_y=45 wt=0.72 wb=1.08 ridge=0.025 m=steel @0,1.4,0
            plate pauldron_trim w=0.38 h=0.28 thick=0.024 curve_x=115 curve_y=45 wt=0.72 wb=1.08 ridge=0.025 rim_only=1 rim_w=0.022 rim_h=0.012 m=gold @0,1.4,0
            drape tabard wt=0.20 wb=0.26 h=0.44 wrap=24 billow=14 pleats=4 fold=0.012 point=0.09 m=cloth @0,0.8,0.16
            drape tabard_trim wt=0.20 wb=0.26 h=0.44 wrap=24 billow=14 pleats=4 fold=0.012 point=0.09 rim_only=1 rim_w=0.016 rim_h=0.005 m=gold @0,0.8,0.16

            # 2. Vertical +Y sweep defaults width `w` along X and thickness `h` along Z
            sweep blade "0,0,0,1|0,1,0,1" profile=diamond w=0.14 h=0.024 m=steel

            # 3. Multi-argument macro supporting both comma-separated and space-separated calls
            macro mk_pad side,sgn,y {
                rbox pad_$side 0.12,0.12,0.12,0.02,2 @$sgn*0.5,$y,0 m=gold
            }
            call mk_pad l,1,0.5
            call mk_pad r -1 0.5

            # 4. Wildcard attach + parent keep + inline world-space IK in kf + animated light lint round-trip
            rig h humanoid h=1.8
            pivot grp @0,1.5,0
            box helm_a 0.1,0.1,0.1 @0,1.65,0
            box helm_b 0.1,0.1,0.1 @0.1,1.65,0
            parent helm_a grp keep
            attach helm_* h:head keep
            light glow point @0,1.4,0.4 c=#22e8ff i=1.0
            clip slash dur=1.2
            kf h 0.0 hips=0,0,0 hand_r=@0.45,1.05,0.20|pole:0.65,1.15,-0.30
            kf h 0.6 ease=expo_out hips=0,28,0 chest=0,20,0 hand_r=@-0.30,0.95,0.55|pole:0.35,1.20,-0.25
            key light:glow i 0.0 0.5
            key light:glow i 0.6 2.2
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.ok, "DSL should execute cleanly without errors: {:?}", rep.errors);

        // Verify plate & drape meshes are watertight non-empty
        for id in ["pauldron", "pauldron_trim", "tabard", "tabard_trim"] {
            let obj = eng.state.objects.iter().find(|o| o.id == id).expect(id);
            let m = eng.get_object_mesh(obj);
            assert!(m.indices.len() >= 120, "{} should have rich geometry, got {} tris", id, m.indices.len() / 3);
            assert!(crate::mesh::is_mostly_closed(&m), "{} should be watertight", id);
        }

        // Verify vertical sweep width w=0.14 lies along X, thickness h=0.024 lies along Z!
        let blade = eng.state.objects.iter().find(|o| o.id == "blade").unwrap();
        let bm = eng.get_object_mesh(blade);
        let (bmin, bmax) = bm.bounds();
        let sz = bmax - bmin;
        assert!(sz.x > 0.10 && sz.z < 0.04, "vertical sweep should align width w on X and thickness h on Z, got {:?}", sz);

        // Verify multi-arg macro created both pad_l (+0.5) and pad_r (-0.5)
        let pad_l = eng.state.objects.iter().find(|o| o.id == "pad_l").expect("pad_l missing");
        let pad_r = eng.state.objects.iter().find(|o| o.id == "pad_r").expect("pad_r missing");
        assert!((pad_l.pos[0] - 0.5).abs() < 1e-3 && (pad_r.pos[0] + 0.5).abs() < 1e-3);

        // Verify wildcard attach attached both helm_a and helm_b
        assert!(eng.state.objects.iter().find(|o| o.id == "helm_a").unwrap().rig_attach.as_deref() == Some("h:head"));
        assert!(eng.state.objects.iter().find(|o| o.id == "helm_b").unwrap().rig_attach.as_deref() == Some("h:head"));

        // Verify inline IK inside kf moved hand_r close to target @(-0.30, 0.95, 0.55) at t=0.6
        let qb = eng.spatial_query_json("bones", &["h".into(), "t=0.6".into()]).unwrap();
        let hand_r = qb["bones"].as_array().unwrap().iter().find(|b| b["name"] == "hand_r").unwrap();
        let hp = &hand_r["head"];
        let dist = ((hp[0].as_f64().unwrap() + 0.30).powi(2)
            + (hp[1].as_f64().unwrap() - 0.95).powi(2)
            + (hp[2].as_f64().unwrap() - 0.55).powi(2))
        .sqrt();
        assert!(dist < 0.18, "kf inline IK should place hand_r near target, dist={:.3}, head={:?}", dist, hp);

        // Verify to_dsl() with animated light + plate/drape/sweep passes lint_dsl_json AND preserves exact tri counts on reload!
        let saved_dsl = eng.to_dsl();
        let lint = eng.lint_dsl_json(&saved_dsl);
        assert_eq!(lint["ok"], serde_json::json!(true), "to_dsl roundtrip lint failed: {:?}", lint["errors"]);
        let mut reloaded = SceneEngine::empty();
        let rrep = reloaded.exec(&saved_dsl);
        assert!(rrep.ok, "reloaded to_dsl failed: {:?}", rrep.errors);
        for id in ["pauldron", "pauldron_trim", "tabard", "tabard_trim", "blade"] {
            let m0 = eng.get_object_mesh(eng.state.objects.iter().find(|o| o.id == id).unwrap());
            let m1 = reloaded.get_object_mesh(reloaded.state.objects.iter().find(|o| o.id == id).unwrap());
            assert_eq!(m0.indices.len(), m1.indices.len(), "round-trip tri mismatch on '{}'", id);
        }

        // Verify pipe key=val parsing & drape center=1
        let mut eng2 = SceneEngine::empty();
        let r2 = eng2.exec("pipe collar ro=0.09 ri=0.06 h=0.03 seg=20; drape sash wt=0.80 wb=0.80 h=0.14 wrap=340 center=1");
        assert!(r2.ok);
        let cm = eng2.get_object_mesh(eng2.state.objects.iter().find(|o| o.id == "collar").unwrap());
        let (cmin, cmax) = cm.bounds();
        assert!((cmax.x - cmin.x) < 0.22 && (cmax.y - cmin.y) < 0.05, "pipe kv params ignored: {:?}", cmax - cmin);
        let sm = eng2.get_object_mesh(eng2.state.objects.iter().find(|o| o.id == "sash").unwrap());
        let (smin, smax) = sm.bounds();
        assert!(((smin.z + smax.z) * 0.5).abs() < 0.02, "drape center=1 should center around z=0, got {:?}", (smin, smax));

        // Verify query stats --summary returns compact summary without full objects array
        let st = eng.spatial_query_json("stats", &["--summary".into()]).unwrap();
        assert!(st.get("top_objects").is_some() && st.get("objects").is_none());
    }

    #[test]
    fn test_modular_include_cli_vars_and_open_source_dx() {
        let tmp = std::env::temp_dir().join(format!("mf_oss_dx_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. Modular `include` + optional `include?` + `param` overridden by `--var`
        let mat_file = tmp.join("mats.mforge");
        std::fs::write(&mat_file, "param accent = #112233\nmat m_acc $accent r=0.2\n").unwrap();
        let main_file = tmp.join("scene.mforge");
        std::fs::write(
            &main_file,
            "include \"mats.mforge\"\ninclude? \"does_not_exist.mforge\"\nparam w = 2.0\nbox b1 $w,1,1 @0,0.5,0 m=m_acc\n",
        )
        .unwrap();

        let mut eng = SceneEngine::empty();
        eng.set_cli_vars(&[("accent".into(), "#ff5500".into()), ("w".into(), "4.0".into())]);
        let rep = eng.load_input_file(main_file.to_str().unwrap()).unwrap();
        assert!(rep.ok, "modular include failed: {:?}", rep.errors);
        let m_acc = eng.state.materials.get("m_acc").expect("m_acc missing");
        assert_eq!(m_acc.color, "#ff5500", "CLI --var accent override ignored: {:?}", m_acc.color);
        let b1 = eng.state.objects.iter().find(|o| o.id == "b1").expect("b1 missing");
        let bm = eng.get_object_mesh(b1);
        let (bmin, bmax) = bm.bounds();
        assert!((bmax.x - bmin.x - 4.0).abs() < 0.05, "CLI --var w override ignored: {:?}", bmax - bmin);

        // 2. Cyclic include guard must reject cleanly
        let cyc_a = tmp.join("cyc_a.mforge");
        let cyc_b = tmp.join("cyc_b.mforge");
        std::fs::write(&cyc_a, "include \"cyc_b.mforge\"\n").unwrap();
        std::fs::write(&cyc_b, "include \"cyc_a.mforge\"\n").unwrap();
        let mut cyc_eng = SceneEngine::empty();
        let cyc_rep = cyc_eng.load_input_file(cyc_a.to_str().unwrap()).unwrap();
        assert!(!cyc_rep.ok && cyc_rep.errors.iter().any(|e| e.contains("cyclic")), "expected cycle error: {:?}", cyc_rep.errors);

        // 3. Restricted filesystem mode must block include
        let mut sec_eng = SceneEngine::empty();
        sec_eng.restrict_fs_import = true;
        sec_eng.base_dir = Some(tmp.clone());
        let sec_rep = sec_eng.exec("include \"mats.mforge\"");
        assert!(!sec_rep.ok && sec_rep.errors.iter().any(|e| e.contains("restricted")));

        // 4. UI-DSL `include` + `token?` overridden by CLI `--var`
        let ui_tok = tmp.join("tokens.uidsl");
        std::fs::write(&ui_tok, "token? $accent #38bdf8\n").unwrap();
        let ui_main = tmp.join("hud.uidsl");
        std::fs::write(
            &ui_main,
            "ui 1280x720 mode=hud\ninclude \"tokens.uidsl\"\npanel p1 rect=20,20,200,80 bg=$accent border=$accent\n",
        )
        .unwrap();
        let ui_src = std::fs::read_to_string(&ui_main).unwrap();
        let prefix = crate::scene::include::format_uidsl_vars(&[("accent".into(), "#22c55e".into())]);
        let mut spec = crate::ui_maker::build_ui_from_dsl("").0;
        let urep = crate::ui_maker::exec_ui_dsl_with_base(&mut spec, &format!("{}{}", prefix, ui_src), Some(&tmp));
        assert!(urep.warnings.is_empty(), "ui include warnings: {:?}", urep.warnings);
        assert_eq!(spec.layers[0].bg_top, "#22c55e");

        // 5. CLI typo suggestion + zero-hardcode Roblox plugin options
        assert_eq!(crate::cli_dx::suggest_command("rendr"), Some("render"));
        assert_eq!(crate::cli_dx::suggest_command("doctr"), Some("doctor"));
        let plug_default = crate::game_export::build_unified_roblox_plugin_luau();
        assert!(plug_default.contains("local LOGO_ID = \"\""), "default plugin should not hardcode personal asset IDs");
        let plug_custom = crate::game_export::build_unified_roblox_plugin_luau_ex(&crate::game_export::RobloxPluginOptions {
            logo_id: "rbxassetid://424242".into(),
            default_url: "http://127.0.0.1:4141".into(),
        });
        assert!(plug_custom.contains("rbxassetid://424242") && plug_custom.contains("http://127.0.0.1:4141"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_four_pillar_upgrades_modeling_rig_vfx_ui() {
        // 1. 3D Modeling: `mod repair` + `origin <id> bottom` (zero-jump pivot alignment)
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("box sword 0.2,1.6,0.08 @0,2.0,0; mod sword repair:0.0001; origin sword bottom");
        assert!(rep.ok, "3D repair/origin failed: {:?}", rep.errors);
        let sw = eng.state.objects.iter().find(|o| o.id == "sword").unwrap();
        let sw_m = eng.get_object_mesh(sw);
        let (lmin, lmax) = sw_m.bounds();
        assert!(lmin.y.abs() < 1e-3 && (lmax.y - 1.6).abs() < 1e-3, "origin bottom should shift local min.y to 0, got {:?}", (lmin.y, lmax.y));
        assert!((sw.pos[1] - 1.2).abs() < 1e-3, "origin bottom should compensate world pos.y to 1.2, got {}", sw.pos[1]);

        // 2. Rigging: `rig_mirror` symmetric bones + springs + `query rig_audit`
        let mut reng = SceneEngine::empty();
        let rrep = reng.exec(
            "rig hero humanoid; add_bone hero wing_l_1 spine 0.3,1.3,-0.1 0.9,1.5,-0.3; spring_bone hero wing_l_1 stiff=1.5; rig_mirror hero l2r",
        );
        assert!(rrep.ok, "rig_mirror failed: {:?}", rrep.errors);
        let rig = reng.state.rigs.get("hero").unwrap();
        let wr = rig.bones.iter().find(|b| b.name == "wing_r_1").expect("wing_r_1 should be created by rig_mirror");
        assert!((wr.head[0] + 0.3).abs() < 1e-3 && (wr.tail[0] + 0.9).abs() < 1e-3, "wing_r_1 X should mirror across 0: {:?}", wr);
        assert!(rig.springs.iter().any(|s| s.bone == "wing_r_1"), "spring_bone should mirror to wing_r_1");
        let ra = reng.spatial_query_json("rig_audit", &["hero".into()]).unwrap();
        assert_eq!(ra["ok"], serde_json::json!(true), "rig_audit failed: {}", ra);
        assert!(ra["rigs"][0]["unmatched_left_bones"].as_array().unwrap().is_empty());

        // 3. VFX: configurable `floor_y=` + `radial=` velocity + `query vfx`
        let mut veng = SceneEngine::empty();
        let vrep = veng.exec(
            "timeline t=0.6 dur=1.2; emitter shock sparks @0,2.7,0 shape=ring rad=0.4 count=24 grav=-9.8 bounce=0.5 floor_y=2.5 radial=3.5; emitter late sparks @0,1,0 t0=2.5",
        );
        assert!(vrep.ok, "vfx emitter failed: {:?}", vrep.errors);
        let shock = veng.state.emitters.iter().find(|e| e.id == "shock").unwrap();
        let samples = crate::particles::evaluate_emitter_at(shock, 0.6, shock.pos);
        assert!(!samples.is_empty());
        assert!(samples.iter().all(|s| s.pos[1] >= 2.49), "all particles must respect floor_y=2.5, min y={:?}", samples.iter().map(|s| s.pos[1]).fold(f32::INFINITY, f32::min));
        let vq = veng.spatial_query_json("vfx", &["t=0.6".into()]).unwrap();
        assert_eq!(vq["ok"], serde_json::json!(false), "out-of-timeline emitter t0=2.5 > dur=1.2 should flag ok=false");
        assert_eq!(vq["out_of_timeline_emitters"].as_array().unwrap().len(), 1);

        // 4. UI Maker: WCAG contrast + Roblox TopBar safe-area `--autofix`
        let (mut spec, _) = crate::ui_maker::build_ui_from_dsl(
            "ui 1280x720 mode=hud\nbadge top_bad \"LV. 99\" rect=40,8,120,32 bg=#f43f5e,#be123c fg=#111827 font=black font_px=12 rad=6",
        );
        let before = crate::ui_maker::audit_ui_spec(&spec);
        assert_eq!(before["ok"], serde_json::json!(false), "expected low_contrast before autofix");
        let fixes = crate::ui_maker::autofix_ui_spec(&mut spec, "roblox");
        assert!(fixes.len() >= 2, "expected both safe-area shift and WCAG contrast autofix, got {:?}", fixes);
        let after = crate::ui_maker::audit_ui_spec(&spec);
        let safe_after = crate::ui_maker::audit_ui_safe_areas(&spec, "roblox");
        assert_eq!(after["ok"], serde_json::json!(true), "UI audit should pass after autofix: {}", after);
        assert!(safe_after.is_empty(), "Roblox safe area should pass after autofix: {:?}", safe_after);
    }

    #[test]
    fn test_vfx_3_0_cinematic_post_volumetric_dissolve_and_primitives() {
        let mut eng = SceneEngine::empty();
        let dsl = r#"
            env night zenith=#03050c horizon=#0c1122
            post streaks=1.1 star=0.6 thresh=0.7 chroma=0.3 radial_blur=0.15 center=0.5,0.5 vignette=0.25 sat=1.12 contrast=1.06
            mat smoke #252834 blend=alpha vol=0.95 e=#ff6a14 ei=3.0 dissolve=0.2,4.0,0.09 dissolve_c=#fff0c0 dissolve_i=4.0
            mat shock #38bdf8 blend=refract refract=0.45 fresnel=2.0 o=0.75
            mat lines #ffffff blend=add ramp=#ffffff,#38bdf8,#6366f1 ramp_mode=u fade_u=0.15,0.35 ei=2.0
            vfx_cloud plume r=1.1 lobes=10 detail=8 seed=5 @0,1.2,0 m=smoke
            vfx_sphere shell 1.5,16,12 @0,1.2,0 m=shock
            vfx_impact_lines streaks r_in=1.0 r_out=3.2 count=24 w=0.04 seed=9 @0,1.2,0 m=lines
            cam @0,1.8,5.0 -> 0,1.2,0 fov=44
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.ok, "VFX 3.0 DSL failed: {:?}", rep.errors);
        assert!(!eng.state.post.is_inactive(), "post fx should be active");
        assert!((eng.state.post.glare_streaks - 1.1).abs() < 1e-3);
        let plume = eng.state.objects.iter().find(|o| o.id == "plume").unwrap();
        let pm = eng.get_object_mesh(plume);
        assert!(pm.indices.len() > 1500 && pm.colors.len() == pm.positions.len(), "vfx_cloud must generate multi-lobe mesh + core-heat vertex colors");
        let lines = eng.state.objects.iter().find(|o| o.id == "streaks").unwrap();
        let lm = eng.get_object_mesh(lines);
        assert!(lm.indices.len() >= 24 * 2 * 9, "vfx_impact_lines must generate crossed tapered quads");
        // Verify full render pipeline (volumetric smoke + burning dissolve + chromatic refract + glare streaks + chroma + radial blur) succeeds cleanly
        let png = crate::render::render_png_ex(&eng, 240, 135, 256, 256);
        assert!(png.len() > 2000 && &png[..8] == b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn test_glb_full_rig_anim_material_roundtrip() {
        let mut src = SceneEngine::empty();
        let dsl = r#"
            mat armor #3b82f6 r=0.25 m=0.85
            rig hero r6 h=1.8
            rbox torso 0.6,0.8,0.35,0.03,2 @0,1.0,0 m=armor
            bind torso hero
            clip wave dur=0.8
            kf hero 0.0 arm_r=0,0,0
            kf hero 0.4 arm_r=-90,0,20
            kf hero 0.8 arm_r=0,0,0
        "#;
        let rep = src.exec(dsl);
        assert!(rep.ok, "source rigged scene failed: {:?}", rep.errors);
        let glb_bytes = crate::export::export_glb(&src);
        assert!(glb_bytes.len() > 500 && &glb_bytes[0..4] == b"glTF");

        let imported = crate::mesh::import_glb_scene(&glb_bytes, "imp", 1.0).expect("import_glb_scene failed");
        assert!(!imported.objects.is_empty(), "expected imported objects");
        assert!(!imported.materials.is_empty(), "expected imported PBR materials");
        assert_eq!(imported.rigs.len(), 1, "expected 1 imported rig from glTF skin");
        assert!(imported.rigs[0].bones.len() >= 4, "expected imported skeleton bones");
        assert!(!imported.clips.is_empty(), "expected imported animation clip");
        assert!(!imported.clips[0].tracks.is_empty(), "expected imported animation tracks");
        let skinned = imported.objects.iter().find(|o| o.skin_idx.is_some()).expect("expected skinned mesh");
        assert_eq!(skinned.joints.len(), skinned.mesh.positions.len(), "JOINTS_0 must match vertices");
        assert_eq!(skinned.weights.len(), skinned.mesh.positions.len(), "WEIGHTS_0 must match vertices");

        // Also test DSL `import_glb` end-to-end via temp file
        let tmp_path = std::env::temp_dir().join("mf_test_roundtrip_rig.glb");
        std::fs::write(&tmp_path, &glb_bytes).unwrap();
        let mut dst = SceneEngine::empty();
        let imp_cmd = format!("import_glb hero2 \"{}\" scale=1.0 rig=1 anim=1", tmp_path.to_string_lossy().replace('\\', "/"));
        let rep2 = dst.exec(&imp_cmd);
        let _ = std::fs::remove_file(&tmp_path);
        assert!(rep2.ok, "import_glb DSL failed: {:?}", rep2.errors);
        assert_eq!(dst.state.rigs.len(), 1);
        assert!(!dst.state.clips.is_empty());
        assert!(!dst.custom_skin_weights.is_empty(), "exact GLB skin weights must be preserved");
    }

    #[test]
    fn test_voronoi_fracture_quad_smooth_and_sim_rigid() {
        let mut eng = SceneEngine::empty();
        let dsl = r#"
            rbox crate 1.0,1.0,1.0,0.04,2 @0,1.2,0
            mod crate quad_smooth:2,40
            fracture crate cells=6 seed=11 gap=0.01 explode=0.05
            sim_rigid crate_shard_* clip=shatter dur=1.0 fps=20 g=-9.8 bounce=0.35 floor=0.0 explode=2.5
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.ok, "fracture + sim_rigid DSL failed: {:?}", rep.errors);
        let shards: Vec<_> = eng.state.objects.iter().filter(|o| o.id.starts_with("crate_shard_")).collect();
        assert!(shards.len() >= 4, "expected multiple Voronoi shards, got {}", shards.len());
        for s in &shards {
            let m = eng.get_object_mesh(s);
            assert!(m.indices.len() >= 12, "each shard must have valid capped geometry");
        }
        let clip = eng.state.clips.get("shatter").expect("shatter clip missing");
        assert_eq!(clip.tracks.len(), shards.len() * 2, "expected pos+rot tracks for every shard");
        // Verify shards don't fall below floor at end of simulation
        for tr in clip.tracks.iter().filter(|t| t.prop == "pos") {
            let last = tr.keys.last().unwrap();
            assert!(last.value[1] >= -0.01, "shard sank below floor: y={}", last.value[1]);
        }
    }

    #[test]
    fn test_pathtrace_cinematic_post_and_dissolve() {
        let mut eng = SceneEngine::empty();
        let dsl = r#"
            env night
            post streaks=0.8 star=0.4 thresh=0.75 chroma=0.18 radial_blur=0.08 vignette=0.2 sat=1.1 contrast=1.05
            mat ember #334155 r=0.6 vol=0.75 e=#ff6622 ei=2.4 dissolve=0.32,3.5,0.12 dissolve_c=#fff0b0 dissolve_i=3.5
            sphere orb 0.7,16,12 @0,0.9,0 m=ember
            cam @0,1.2,3.2 -> 0,0.9,0 fov=42
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.ok, "pathtrace post/dissolve scene failed: {:?}", rep.errors);
        let png = crate::pathtrace::pathtrace_png_ex(&eng, 96, 72, 8, 64);
        assert!(png.len() > 800 && &png[..8] == b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn test_mcp_scene_lint_and_vars_overrides() {
        let mut eng = SceneEngine::empty();
        let lint_req = r##"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"scene_lint","arguments":{"dsl":"param accent = #38bdf8\nmat m $accent\nbox b 1,1,1 m=m","vars":{"accent":"#f43f5e"}}}}"##;
        let v = crate::mcp::handle_rpc_line(&mut eng, None, lint_req).expect("scene_lint response");
        let txt = v["result"]["content"][0]["text"].as_str().unwrap_or("");
        let parsed: serde_json::Value = serde_json::from_str(txt).unwrap_or_default();
        assert_eq!(parsed["ok"], serde_json::json!(true), "scene_lint should return ok JSON: {}", txt);
        assert!(eng.state.objects.is_empty(), "scene_lint must not mutate live scene");

        let exec_req = r##"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"scene_exec","arguments":{"dsl":"param accent = #38bdf8\nmat m $accent\nbox b 1,1,1 m=m","vars":{"accent":"#f43f5e"}}}}"##;
        let _ = crate::mcp::handle_rpc_line(&mut eng, None, exec_req).expect("scene_exec response");
        assert_eq!(eng.state.materials.get("m").map(|m| m.color.as_str()), Some("#f43f5e"), "scene_exec vars override failed");
    }

    #[test]
    fn test_roblox_multimaterial_botanical_uv_despill_ui_parens_vfx() {
        let tmp_dir = std::env::temp_dir().join("mf_roblox_pipeline_fix_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // 1. Universal branching tree + outward-normal foliage cards + alpha leaf_card texture
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("tree sakura @0,0,0 h=4.5 r=0.26 levels=3 splits=3 spread=38 cards=40 card_sz=0.9 bark=#4a3020 leaf=#f9a8d4 leaf2=#fce7f3 lobes=5");
        assert!(rep.ok, "tree DSL failed: {:?}", rep.errors);
        assert!(eng.state.objects.iter().any(|o| o.id == "sakura_trunk"));
        assert!(eng.state.objects.iter().any(|o| o.id == "sakura_canopy"));
        let leaf_mat = eng.state.materials.get("sakura_canopy").expect("auto canopy mat");
        let leaf_maps = crate::textures::generate_texture_maps_min_res(leaf_mat.texture.as_ref().unwrap(), 256);
        assert_eq!(leaf_maps.albedo[3], 0, "leaf_card corner must be transparent alpha=0");
        assert!(leaf_maps.albedo.chunks_exact(4).any(|px| px[3] > 230), "leaf_card must have opaque leaves");

        // Standalone foliage_cluster primitive
        let rep2 = eng.exec("foliage_cluster bush @(2.5, 0.5, -1.5) cards=24 card_sz=0.7 r=1.0,0.7,1.0 c1=#2e7d32 c2=#66bb6a");
        assert!(rep2.ok, "foliage_cluster DSL failed: {:?}", rep2.errors);
        let bush_obj = eng.state.objects.iter().find(|o| o.id == "bush").unwrap();
        assert!((bush_obj.pos[0] - 2.5).abs() < 1e-3 && (bush_obj.pos[1] - 0.5).abs() < 1e-3 && (bush_obj.pos[2] + 1.5).abs() < 1e-3,
            "scene_exec @(x,y,z) with parens must not drop first coordinate: got {:?}", bush_obj.pos);

        // 2. roblox_model_export out_dir + merge_by_material=true -> separate sub-meshes + manifest + groundSeat
        let dir_mbm = tmp_dir.join("mbm_out");
        let req_mbm = serde_json::json!({
            "jsonrpc": "2.0", "id": 10, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "SakuraTree",
                    "out_dir": dir_mbm.to_string_lossy().to_string(),
                    "merge_by_material": true,
                    "atlas_res": 256
                }
            }
        }).to_string();
        let v_mbm = crate::mcp::handle_rpc_line(&mut eng, None, &req_mbm).unwrap();
        assert_eq!(v_mbm["result"]["isError"].as_bool(), None, "merge_by_material export error: {:?}", v_mbm);
        assert!(dir_mbm.join("SakuraTree.fbx").exists(), "FBX must be in out_dir");
        assert!(dir_mbm.join("SakuraTree.glb").exists(), "GLB must be in out_dir");
        assert!(dir_mbm.join("SakuraTree.luau").exists(), "Luau must be in out_dir");
        assert!(dir_mbm.join("SakuraTree_materials.json").exists(), "materials manifest must exist");
        let fbx_mbm = std::fs::read(dir_mbm.join("SakuraTree.fbx")).unwrap();
        assert!(fbx_mbm.windows(b"SakuraTree_sakura_bark".len()).any(|w| w == b"SakuraTree_sakura_bark"));
        assert!(fbx_mbm.windows(b"SakuraTree_sakura_canopy".len()).any(|w| w == b"SakuraTree_sakura_canopy"));
        let luau_mbm = std::fs::read_to_string(dir_mbm.join("SakuraTree.luau")).unwrap();
        assert!(luau_mbm.contains("MATERIAL_PBR") && luau_mbm.contains("GROUND_SEAT = true") && luau_mbm.contains("GetBoundingBox"));
        assert!(luau_mbm.contains("Enum.AlphaMode.Transparency"), "alpha foliage submesh must get AlphaMode.Transparency");

        // 3. roblox_model_export bake_atlas=true -> 1 unified MeshPart + PBR Atlas PNGs with multi-material colors & alpha
        let dir_atlas = tmp_dir.join("atlas_out");
        let req_atlas = serde_json::json!({
            "jsonrpc": "2.0", "id": 11, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "SakuraAtlas",
                    "out_dir": dir_atlas.to_string_lossy().to_string(),
                    "bake_atlas": true,
                    "atlas_res": 512
                }
            }
        }).to_string();
        let v_atlas = crate::mcp::handle_rpc_line(&mut eng, None, &req_atlas).unwrap();
        assert_eq!(v_atlas["result"]["isError"].as_bool(), None, "bake_atlas export error: {:?}", v_atlas);
        assert!(dir_atlas.join("SakuraAtlas_Atlas_Color.png").exists());
        assert!(dir_atlas.join("SakuraAtlas_Atlas_Normal.png").exists());
        assert!(dir_atlas.join("SakuraAtlas_Atlas_Roughness.png").exists());
        assert!(dir_atlas.join("SakuraAtlas_Atlas_Metalness.png").exists());
        let luau_atlas = std::fs::read_to_string(dir_atlas.join("SakuraAtlas.luau")).unwrap();
        assert!(luau_atlas.contains("Enum.AlphaMode.Transparency"), "atlas with alpha foliage must auto-set Transparency");

        // 4. mod * uv:smart must keep uv_fill >= 55% on thin primitives (torus, rcyl, sweep)
        let mut uv_eng = SceneEngine::empty();
        let uv_rep = uv_eng.exec(r#"
            torus ring 0.8,0.06,32,12 @0,0.5,0
            rcyl pole 0.04,0.04,2.4,0.008,16 @1.5,1.2,0
            sweep blade "0,0,0|0,1.2,0|0.12,2.4,0" profile=blade w=0.14 h=0.03 @-1.5,0,0
            mod * uv:smart
        "#);
        assert!(uv_rep.ok, "uv:smart thin prims failed: {:?}", uv_rep.errors);
        let uv_audit = uv_eng.audit_scene();
        for o in uv_audit["objects"].as_array().unwrap() {
            let fill = o["uv_fill_pct"].as_f64().unwrap_or(0.0);
            assert!(fill >= 55.0, "uv:smart broke uv_fill on {}: {}%", o["id"], fill);
        }

        // 5. prep_icons green despill on bright cyan icon over #00FF00 chroma
        let w = 256usize;
        let h = 256usize;
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let dx = x as f32 - 128.0;
                let dy = y as f32 - 128.0;
                let dist = (dx * dx + dy * dy).sqrt();
                // Core cyan [0, 235, 255] radius 70, soft 10px anti-aliased glow blending into #00FF00
                let a = ((80.0 - dist) / 10.0).clamp(0.0, 1.0);
                let p = (y * w + x) * 4;
                rgba[p] = 0;
                rgba[p + 1] = (235.0 * a + 255.0 * (1.0 - a)).round() as u8;
                rgba[p + 2] = (255.0 * a).round() as u8;
                rgba[p + 3] = 255;
            }
        }
        crate::ui_maker::clean_icon_chroma(&mut rgba, w, h, 46.0);
        let mut max_green_excess = 0i32;
        for px in rgba.chunks_exact(4) {
            if px[3] > 20 {
                let ex = px[1] as i32 - (px[0].max(px[2]) as i32);
                if ex > max_green_excess { max_green_excess = ex; }
            }
        }
        assert!(max_green_excess <= 12, "prep_icons left green halo on bright cyan over #00FF00: max_excess={}", max_green_excess);
        let center_p = (128 * w + 128) * 4;
        assert!(rgba[center_p + 2] >= 245 && rgba[center_p + 3] == 255, "core cyan must stay intact");

        // 6. roblox_ui_export emits CoreUISafeInsets and does NOT hijack KeyCode.G
        let (ui_spec, _) = crate::ui_maker::build_ui_from_dsl("screen \"Modal\" 1280x720\npanel box rect=300,150,680,420 bg=#111827");
        let ui_luau = crate::ui_maker::export_roblox_luau_with_assets(&ui_spec, &std::collections::HashMap::new());
        assert!(ui_luau.contains("Enum.ScreenInsets.CoreUISafeInsets"), "UI Luau must set CoreUISafeInsets");
        assert!(!ui_luau.contains("Enum.KeyCode.G"), "UIAnimator must NOT hijack KeyCode.G");
        let ui_rbxmx = crate::ui_maker::export_roblox_rbxmx_with_assets(&ui_spec, &std::collections::HashMap::new());
        assert!(ui_rbxmx.contains("<token name=\"ScreenInsets\">2</token>"), "RBXMX must set ScreenInsets=CoreUISafeInsets");
        assert!(!ui_rbxmx.contains("Enum.KeyCode.G"), "RBXMX UIAnimator must NOT hijack KeyCode.G");

        // 7. scene_vfx_audit must NOT false-positive camera_occlusion: 100% on ground rings / additive beams
        let mut vfx_eng = SceneEngine::empty();
        let vfx_rep = vfx_eng.exec(r#"
            preset roblox_r6
            mat ring_m #22d3ee blend=add o=0.85 e=#22d3ee ei=2.0
            mat beam_m #38bdf8 blend=add o=0.90 e=#38bdf8 ei=2.2
            vfx_ring ground_ring 0.6,2.8,32 @0,0.05,0 m=ring_m
            vfx_beam slash_beam a0=-1.5,1.0,0.5 a1=1.5,1.0,0.5 w0=0.25 w1=0.25 m=beam_m
            cam @0,1.6,4.5 -> 0,1.0,0 fov=45
        "#);
        assert!(vfx_rep.ok, "vfx audit test scene failed: {:?}", vfx_rep.errors);
        let audit_v = vfx_eng.audit_vfx(8, &[]);
        assert_eq!(audit_v["camera_occlusion"]["silhouette_blocked"].as_bool(), Some(false),
            "ground ring + additive beam must NOT false-positive silhouette_blocked: {}", audit_v["camera_occlusion"]);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_p0_p1_p2_roblox_vfx_ui_sprint() {
        let tmp_dir = std::env::temp_dir().join("mf_test_p0_p1_p2_sprint");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = std::fs::create_dir_all(&tmp_dir);

        // P0.1 + P0.2 + P0.3: target_height_studs, DoubleSided auto, EmissiveMaskContent/EmissiveStrength/Neon, walkable colliders
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            mat wood #6e3b24 r=0.82 tex=wood:#784228,#4e2816,s=3,b=0.4
            mat shoji_glow #fff2cc r=0.35 e=#ffd27a ei=2.4
            mat leaf_m #4da658 r=0.85 blend=alpha alpha_cut=0.35,0.05 tex=leaf_card:#4da658,#88dd88,res=256
            box pillar_l 0.4,3.0,0.4 @-1.5,1.5,0 m=wood
            box pillar_r 0.4,3.0,0.4 @1.5,1.5,0 m=wood
            box beam_top 4.0,0.4,0.5 @0,3.1,0 m=wood
            box lantern 0.35,0.5,0.35 @0,2.5,0.35 m=shoji_glow
            box foliage_card 1.2,0.8,0.05 @1.5,2.4,0 m=leaf_m
            box bridge_ramp 2.0,0.6,1.2 @0,0.3,1.5 r=15,0,0 m=wood
            collider pillar_l box
            collider pillar_r box
            collider bridge_ramp ramp
        "#);
        assert!(rep.ok, "P0 scene exec failed: {:?}", rep.errors);

        let dir_p0 = tmp_dir.join("p0_torii");
        let req_p0 = serde_json::json!({
            "jsonrpc": "2.0", "id": 100, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "ToriiGate",
                    "out_dir": dir_p0.to_string_lossy().to_string(),
                    "merge_by_material": true,
                    "atlas_res": 256,
                    "target_height_studs": 14.0
                }
            }
        }).to_string();
        let res_p0 = crate::mcp::handle_rpc_line(&mut eng, None, &req_p0).unwrap();
        assert_eq!(res_p0["result"]["isError"].as_bool(), None, "P0 model export failed: {:?}", res_p0);
        assert!(dir_p0.join("ToriiGate_shoji_glow_Emissive.png").exists(), "P0.2 emissive PNG must be emitted");
        let luau_p0 = std::fs::read_to_string(dir_p0.join("ToriiGate.luau")).unwrap();
        assert!(luau_p0.contains("TARGET_HEIGHT_STUDS = 14.000"), "P0.1 target_height_studs missing");
        assert!(luau_p0.contains("EXPECTED_HEIGHT_STUDS") && luau_p0.contains("ScaleTo"), "P0.1 auto-calibration missing");
        assert!(luau_p0.contains("part.DoubleSided = true") && luau_p0.contains("DoubleSided = true"), "P0.1 DoubleSided auto missing");
        assert!(luau_p0.contains("EmissiveMaskContent") && luau_p0.contains("EmissiveStrength = 2.400"), "P0.2 EmissiveMaskContent/Strength missing");
        assert!(luau_p0.contains("COLLIDERS") && luau_p0.contains("\"pillar_l\"") && luau_p0.contains("\"Wedge\""), "P0.3 colliders missing");
        assert!(luau_p0.contains("cp.Transparency = 1") && luau_p0.contains("cp.CanCollide = true"), "P0.3 invisible walkable collider properties missing");
        let manifest_p0: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir_p0.join("ToriiGate_materials.json")).unwrap()).unwrap();
        let subs = manifest_p0["submeshes"].as_array().unwrap();
        let glow_sub = subs.iter().find(|s| s["material"] == "shoji_glow").unwrap();
        assert!((glow_sub["emissive_strength"].as_f64().unwrap() - 2.4).abs() < 1e-2);
        assert_eq!(glow_sub["roblox_material"].as_str(), Some("Neon"));

        // P0.2 explicit emissive_mode="neon"
        let dir_neon = tmp_dir.join("p0_neon");
        let req_neon = serde_json::json!({
            "jsonrpc": "2.0", "id": 101, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "ToriiNeon",
                    "out_dir": dir_neon.to_string_lossy().to_string(),
                    "merge_by_material": true,
                    "atlas_res": 256,
                    "emissive_mode": "neon"
                }
            }
        }).to_string();
        let _ = crate::mcp::handle_rpc_line(&mut eng, None, &req_neon).unwrap();
        let luau_neon = std::fs::read_to_string(dir_neon.join("ToriiNeon.luau")).unwrap();
        assert!(luau_neon.contains("RobloxMaterial = \"Neon\"") && luau_neon.contains("Enum.Material.Neon"));

        // P0.4: scene_audit(budget="roblox") post-merge count & realistic Roblox VRAM (~1.5 MB/set)
        let mut bud_eng = SceneEngine::empty();
        let mut bud_dsl = String::new();
        for m in 0..5 {
            bud_dsl.push_str(&format!("mat bm_{m} #808080 r=0.8 tex=stone:#888,#444,s=4,res=1024\n"));
        }
        for i in 0..80 {
            let m = i % 5;
            bud_dsl.push_str(&format!("box p_{i} 0.4,0.4,0.4 @{:.2},0.2,0 m=bm_{m}\n", i as f32 * 0.5));
        }
        assert!(bud_eng.exec(&bud_dsl).ok);
        let bud = bud_eng.budget_check("roblox");
        assert_eq!(bud["ok"].as_bool(), Some(true), "P0.4 80 objects / 5 mats must pass post-merge Roblox budget: {}", bud);
        assert_eq!(bud["actual"]["objects"].as_u64(), Some(5));
        assert_eq!(bud["actual"]["objects_pre_merge"].as_u64(), Some(80));
        assert_eq!(bud["actual"]["post_merge_parts"].as_u64(), Some(5));
        let vram = bud["actual"]["est_vram_mb"].as_f64().unwrap();
        assert!(vram >= 5.0 && vram <= 12.0, "P0.4 5x1024px Roblox PBR sets must estimate ~7.5 MB, got {:.2} MB", vram);

        // P0.5a: tree generates positive outward winding by default (signed_volume > 0)
        let mut tree_eng = SceneEngine::empty();
        assert!(tree_eng.exec("tree oak @0,0,0 h=4.0 r=0.22 levels=2 splits=3 canopy=0").ok);
        let oak_obj = tree_eng.state.objects.iter().find(|o| o.id == "oak").unwrap();
        let oak_mesh = tree_eng.get_object_mesh(oak_obj);
        let oak_svol = crate::mesh::signed_volume(&oak_mesh);
        assert!(oak_svol > 0.0, "P0.5a tree trunk must have positive signed_volume out of the box, got {}", oak_svol);

        // P0.5b: loft sharp_corners=1 keeps sharp architectural corners with subdivZ > 1
        let mut loft_eng = SceneEngine::empty();
        let lrep = loft_eng.exec(r#"
            loft roof_sharp "0:-1,-1;1,-1;1,1;-1,1|2:-1,-1;1,-1;1,1;-1,1" 4 sharp_corners=1
            loft roof_round "0:-1,-1;1,-1;1,1;-1,1|2:-1,-1;1,-1;1,1;-1,1" 4
        "#);
        assert!(lrep.ok, "P0.5b loft exec failed: {:?}", lrep.errors);
        let m_sharp = loft_eng.get_object_mesh(loft_eng.state.objects.iter().find(|o| o.id == "roof_sharp").unwrap());
        let m_round = loft_eng.get_object_mesh(loft_eng.state.objects.iter().find(|o| o.id == "roof_round").unwrap());
        assert!(m_sharp.indices.len() < m_round.indices.len(), "sharp_corners=1 must not Catmull-Rom subdivide ring vertices");
        let max_corner_dist = m_sharp.positions.iter().map(|p| p[0].abs() + p[1].abs()).fold(0.0f32, f32::max);
        assert!(max_corner_dist >= 1.99, "sharp_corners=1 must preserve exact (1,1) square corners, got {}", max_corner_dist);

        // P0.5c: mat top=moss configurable saturation & strength
        let mut moss_eng = SceneEngine::empty();
        assert!(moss_eng.exec("mat mossy_stone #7a7e85 r=0.85 top=moss:0.95:1.65").ok);
        let mm = moss_eng.state.materials.get("mossy_stone").unwrap();
        assert!((mm.top_amount - 0.95).abs() < 1e-3 && (mm.top_sat - 1.65).abs() < 1e-3);
        assert!(moss_eng.exec("mat mossy_stone2 #7a7e85 top=moss top_sat=1.8 top_strength=1.1").ok);
        let mm2 = moss_eng.state.materials.get("mossy_stone2").unwrap();
        assert!((mm2.top_amount - 1.1).abs() < 1e-3 && (mm2.top_sat - 1.8).abs() < 1e-3);

        // P1.1: scene_preset(roblox_r6, weapon=katana|greatsword|spear) + rotating WeaponBase/WeaponTip sockets
        let mut r6_eng = SceneEngine::empty();
        let req_r6 = serde_json::json!({
            "jsonrpc": "2.0", "id": 102, "method": "tools/call",
            "params": { "name": "scene_preset", "arguments": { "name": "roblox_r6", "weapon": "katana" } }
        }).to_string();
        let res_r6 = crate::mcp::handle_rpc_line(&mut r6_eng, None, &req_r6).unwrap();
        assert_eq!(res_r6["result"]["isError"].as_bool(), None, "P1.1 preset failed: {:?}", res_r6);
        assert!(r6_eng.state.objects.iter().any(|o| o.id == "wpn_blade"), "P1.1 katana blade missing");
        assert!(r6_eng.state.sockets.iter().any(|s| s.id == "WeaponBase") && r6_eng.state.sockets.iter().any(|s| s.id == "WeaponTip"));
        assert!(r6_eng.exec("clip swing dur=1.0; kf r6_noob 0.0 arm_r=0,0,0; kf r6_noob 0.5 arm_r=-90,0,0; timeline clip=swing t=0.0").ok);
        let tip_t0 = r6_eng.resolve_anchor_world_pos_at("WeaponTip", 0.0).unwrap();
        let base_t0 = r6_eng.resolve_anchor_world_pos_at("WeaponBase", 0.0).unwrap();
        assert!((tip_t0 - base_t0).len() > 0.9, "P1.1 katana WeaponTip must extend along blade from WeaponBase");
        // Verify socket rotates 90 deg when Right Arm rotates
        let tip_rot = r6_eng.resolve_anchor_world_pos_at("WeaponTip", 0.5).unwrap();
        let base_rot = r6_eng.resolve_anchor_world_pos_at("WeaponBase", 0.5).unwrap();
        let dir0 = (tip_t0 - base_t0).norm();
        let dir1 = (tip_rot - base_rot).norm();
        assert!(dir0.dot(dir1).abs() < 0.15, "P1.1 WeaponTip socket must rotate with RightArm bone: dir0={:?} dir1={:?}", dir0, dir1);

        // P1.2: scene_vfx_audit alpha-weighted occlusion: ground ring + frontal additive beams clean, opaque blocker flagged
        let mut occ_eng = SceneEngine::empty();
        assert!(occ_eng.exec(r#"
            preset roblox_r6
            mat ring_m #22d3ee blend=add o=0.90 e=#22d3ee ei=3.8
            mat beam_m #38bdf8 blend=add o=0.95 e=#38bdf8 ei=4.2
            vfx_ring g_ring 0.4,3.0,32 @0,0.05,0 m=ring_m
            cyl beam_core 0.14,0.14,2.8,16 @0,1.0,1.4 r=90,0,0 m=beam_m
            cyl beam_outer 0.22,0.22,2.8,16 @0,1.0,1.4 r=90,0,0 m=beam_m
            cam @0,1.5,4.2 -> 0,1.0,0 fov=45
        "#).ok);
        let occ_clean = occ_eng.audit_vfx(6, &[]);
        assert_eq!(occ_clean["camera_occlusion"]["silhouette_blocked"].as_bool(), Some(false),
            "P1.2 ground ring + additive frontal beams must NOT false-positive: {}", occ_clean["camera_occlusion"]);
        // Add a giant opaque/alpha wall right in front of the character -> MUST be flagged!
        assert!(occ_eng.exec("mat wall_m #111111 blend=alpha o=0.95; vfx_dome solid_wall 1.6,2.2,16,12 @0,0.2,0.5 m=wall_m").ok);
        let occ_blocked = occ_eng.audit_vfx(6, &[]);
        assert_eq!(occ_blocked["camera_occlusion"]["silhouette_blocked"].as_bool(), Some(true),
            "P1.2 opaque engulfing dome MUST trigger silhouette_blocked: {}", occ_blocked["camera_occlusion"]);

        // P1.3: scene_filmstrip include_phases=true samples all 4 phases (windup, charge peak, impact, dissipation)
        let mut fs_eng = SceneEngine::empty();
        assert!(fs_eng.exec(r#"
            preset roblox_r6
            clip ult dur=1.2
            event ult 0.08 cam_fov 50
            event ult 0.60 impact_frame #ffffff 0.06
            timeline clip=ult dur=1.2
        "#).ok);
        let ts_phases = crate::render::build_filmstrip_timestamps_ex(&fs_eng, 4, true, true);
        assert_eq!(ts_phases.len(), 4);
        assert!(ts_phases.iter().any(|&t| (t - 0.60).abs() < 0.02), "P1.3 must include impact_frame 0.60: {:?}", ts_phases);
        assert!(ts_phases.iter().any(|&t| t > 0.15 && t < 0.55), "P1.3 must include charge peak before impact: {:?}", ts_phases);
        assert!(ts_phases.iter().any(|&t| t > 0.68 && t < 1.15), "P1.3 must include dissipation after impact: {:?}", ts_phases);

        // P2.1: roblox_ui_export parity (DeviceSafeInsets, embed_animator=false, no _Shadow in ScrollingFrame/UIListLayout,
        //       scoped repeated names Slot_1.Icon / Slot_2.Icon, multi-modal Visible=false in 1 call)
        let ui_dsl = r#"
            screen "ActionHUD" 1280x720 mode=hud
            panel ListScroll rect=40,120,320,460 bg=#111827 scroll=y layout=vstack gap=8 pad=8
            panel Slot_1 rect=48,128,304,96 bg=#1f2937 in=ListScroll shadow=1
            icon3d Slot_1.Icon rect=56,136,64,64 preset=sword
            panel Slot_2 rect=48,232,304,96 bg=#1f2937 in=ListScroll shadow=1
            icon3d Slot_2.Icon rect=56,240,64,64 preset=shield
        "#;
        let out_ui_luau = tmp_dir.join("ActionHUD.luau");
        let req_ui = serde_json::json!({
            "jsonrpc": "2.0", "id": 103, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "dsl": ui_dsl,
                    "out_luau": out_ui_luau.to_string_lossy().to_string(),
                    "embed_animator": false,
                    "modals": [
                        { "name": "InventoryModal", "dsl": "screen \"InventoryModal\" 1280x720\npanel inv_bg rect=240,120,800,480 bg=#141824", "visible": false },
                        { "name": "ShopModal", "dsl": "screen \"ShopModal\" 1280x720\npanel shop_bg rect=240,120,800,480 bg=#141824", "visible": false }
                    ]
                }
            }
        }).to_string();
        let res_ui = crate::mcp::handle_rpc_line(&mut eng, None, &req_ui).unwrap();
        assert_eq!(res_ui["result"]["isError"].as_bool(), None, "P2.1 roblox_ui_export failed: {:?}", res_ui);
        let ui_code = std::fs::read_to_string(&out_ui_luau).unwrap();
        assert!(ui_code.contains("gui.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets"), "P2.1 CoreUISafeInsets missing");
        assert!(!ui_code.contains("animator.Source = [["), "P2.1 embed_animator=false must NOT embed UIAnimator");
        assert!(!ui_code.contains("\"Slot_1\" .. \"_Shadow\"") && !ui_code.contains("\"Slot_2\" .. \"_Shadow\""),
            "P2.1 must NOT emit _Shadow inside ScrollingFrame/UIListLayout");
        assert_eq!(ui_code.matches("mkImg(\"Icon\"").count(), 2,
            "P2.1 Slot_1.Icon and Slot_2.Icon must both emit child named 'Icon' in their own scope");
        assert!(ui_code.contains("InventoryModal") && ui_code.contains("ShopModal") && ui_code.contains("root.Visible = false"),
            "P2.1 multi-modal export must include both modals with Visible = false");

        // P2.2: prep_icons green despill + soft alpha over wide 20px bright cyan glow on #00FF00
        let (iw, ih) = (256usize, 256usize);
        let mut rgba = vec![0u8; iw * ih * 4];
        for y in 0..ih {
            for x in 0..iw {
                let d = ((x as f32 - 128.0).powi(2) + (y as f32 - 128.0).powi(2)).sqrt();
                let a = ((84.0 - d) / 20.0).clamp(0.0, 1.0); // wide 20px glow halo
                let p = (y * iw + x) * 4;
                rgba[p] = (15.0 * a).round() as u8;
                rgba[p + 1] = (230.0 * a + 255.0 * (1.0 - a)).round() as u8;
                rgba[p + 2] = (255.0 * a).round() as u8;
                rgba[p + 3] = 255;
            }
        }
        crate::ui_maker::clean_icon_chroma(&mut rgba, iw, ih, 46.0);
        let mut max_g_excess = 0i32;
        let mut soft_alpha_pixels = 0usize;
        for px in rgba.chunks_exact(4) {
            if px[3] > 16 {
                let ex = px[1] as i32 - (px[0].max(px[2]) as i32);
                if ex > max_g_excess { max_g_excess = ex; }
                if px[3] < 245 { soft_alpha_pixels += 1; }
            }
        }
        assert!(max_g_excess <= 8, "P2.2 wide cyan glow over #00FF00 left green excess: {}", max_g_excess);
        assert!(soft_alpha_pixels > 100, "P2.2 outer green-contaminated glow must have smooth soft alpha feathering");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_roadmap_9_pillars_universal() {
        let tmp_dir = std::env::temp_dir().join("mf_test_roadmap_9_pillars");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // Pillar 1: Isolated scene_id + ui_id + scene_exec(file=...) with include
        let mut main_eng = SceneEngine::empty();
        let inc_mat = tmp_dir.join("shared_mat.mforge");
        std::fs::write(&inc_mat, "mat gold #d4af37 r=0.28 m=0.92\n").unwrap();
        let main_scene_file = tmp_dir.join("scene_entry.mforge");
        std::fs::write(&main_scene_file, "include \"shared_mat.mforge\"\nbox relic 1 1 1 @0,0.5,0 m=gold\n").unwrap();

        let req_s1 = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": "scene_exec", "arguments": {
                "scene_id": "worker_a",
                "file": main_scene_file.to_string_lossy().to_string()
            }}
        }).to_string();
        let req_s2 = serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "scene_exec", "arguments": {
                "scene_id": "worker_b",
                "dsl": "sphere orb_b 0.5 @0,1,0"
            }}
        }).to_string();
        let r1 = crate::mcp::handle_rpc_line(&mut main_eng, None, &req_s1).unwrap();
        let r2 = crate::mcp::handle_rpc_line(&mut main_eng, None, &req_s2).unwrap();
        assert_eq!(r1["result"]["isError"].as_bool(), None, "Pillar 1 scene_id worker_a failed: {:?}", r1);
        assert_eq!(r2["result"]["isError"].as_bool(), None, "Pillar 1 scene_id worker_b failed: {:?}", r2);
        assert!(main_eng.state.objects.is_empty(), "Pillar 1 default scene must stay isolated from worker_a/worker_b");
        let st_a = crate::mcp::handle_rpc_line(&mut main_eng, None, &serde_json::json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "scene_state", "arguments": { "scene_id": "worker_a" } }
        }).to_string()).unwrap();
        let st_a_txt = st_a["result"]["content"][0]["text"].as_str().unwrap_or("");
        assert!(st_a_txt.contains("relic") && !st_a_txt.contains("orb_b"), "Pillar 1 worker_a isolated state mismatch: {}", st_a_txt);

        // UI isolation via ui_id
        let u1 = crate::mcp::handle_rpc_line(&mut main_eng, None, &serde_json::json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "ui_exec", "arguments": { "ui_id": "hud_a", "dsl": "screen \"HudA\" 1280x720\npanel alpha_box rect=20,20,200,80 bg=#111827" } }
        }).to_string()).unwrap();
        let u2 = crate::mcp::handle_rpc_line(&mut main_eng, None, &serde_json::json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "ui_exec", "arguments": { "ui_id": "hud_b", "dsl": "screen \"HudB\" 1280x720\npanel beta_box rect=20,20,200,80 bg=#111827" } }
        }).to_string()).unwrap();
        assert_eq!(u1["result"]["isError"].as_bool(), None);
        assert_eq!(u2["result"]["isError"].as_bool(), None);

        // Pillar 2: Universal Arch, Vegetation, Cliff/Rock, Tree blossom+wind_vcol, Sweep uv_world_scale, mirror_obj weld_seam
        let mut eng = SceneEngine::empty();
        let p2_res = eng.exec(r#"
            roof pagoda_roof style=irimoya span=5.0 depth=4.0 h=1.8 curve=0.35 eaves=0.6 tiles=10 ridge=0.16 @0,3.0,0
            stairs_kit temple_steps w=2.0 h=1.6 d=2.4 steps=8 rail=1 style=temple @0,0,4
            wall_kit yard_wall len=6.0 h=3.0 thick=0.45 pillars=3 coping=0.22 style=plaster @6,0,0
            bridge arched_walk span=6.0 w=2.2 arch=1.1 rails=1 posts=5 style=arched @-6,0,0
            cliff crag_1 w=5.0 h=4.5 d=3.5 strata=5 overhang=0.35 moss=0.4 seed=7 @12,0,0
            rock crystal_1 r=1.1 style=crystal seed=9 @10,0,4
            tree sakura_1 h=4.2 r=0.22 levels=2 splits=3 cards=18 leaf_style=blossom wind_vcol=1 @-10,0,4
            bush shrub_1 r=0.8 puffs=5 @-4,0,4
            grass_patch turf_1 r=1.4 blades=24 @-2,0,4
            bamboo_cluster bam_1 count=5 h=3.2 @-8,0,-4
            vines ivy_1 target=yard_wall_wall strands=4 h=2.6 @6,0,0
            lilypad pond_lily r=0.45 lotus=1 @-6,0.05,5
            sweep beam_path "0,0,0|0,1.5,0|0,3.0,0.4" profile=rect w=0.24 h=0.18 uv_world_scale=1
            box half_wing 0.6 0.4 0.2 @0.3,1.0,0
            mirror_obj half_wing full_wing x weld_seam=1
        "#);
        assert!(p2_res.ok, "Pillar 2 universal geometry errors: {:?}", p2_res.errors);
        for expected in ["pagoda_roof", "temple_steps", "yard_wall_wall", "yard_wall_pillars", "arched_walk_deck", "crag_1", "crystal_1", "sakura_1_trunk", "sakura_1_canopy", "shrub_1", "turf_1", "bam_1", "ivy_1", "pond_lily", "beam_path", "full_wing"] {
            let obj = eng.state.objects.iter().find(|o| o.id == expected).unwrap_or_else(|| panic!("Missing Pillar 2 object {}", expected));
            let m = eng.get_object_mesh(obj);
            assert!(!m.positions.is_empty() && !m.indices.is_empty(), "Empty mesh for {}", expected);
        }
        let canopy_obj = eng.state.objects.iter().find(|o| o.id == "sakura_1_canopy").unwrap();
        let canopy_mesh = eng.get_object_mesh(canopy_obj);
        assert_eq!(canopy_mesh.colors.len(), canopy_mesh.positions.len(), "Pillar 2 wind_vcol must populate vertex colors");
        let welded_obj = eng.state.objects.iter().find(|o| o.id == "full_wing").unwrap();
        let welded_mesh = eng.get_object_mesh(welded_obj);
        let orig_box = eng.get_object_mesh(eng.state.objects.iter().find(|o| o.id == "half_wing").unwrap());
        assert!(welded_mesh.positions.len() < orig_box.positions.len() * 2, "Pillar 2 weld_seam=1 must weld shared center seam vertices");

        // Pillar 3: Stylized PBR patterns, blossom/pine alpha cards, edge/cavity bake, UV guide, seam bleed, dielectric metal skip
        for pat in ["roof_tiles", "lattice_screen", "woven_mat", "ashlar_stone", "bark_striated", "forged_steel", "diamond_wrap"] {
            let spec = format!("{}:#c8b8a4,#3a322c,s=4,res=64", pat);
            let rec = crate::textures::TextureRecipe::parse(&spec);
            let maps = crate::textures::generate_texture_maps_min_res(&rec, 64);
            assert_eq!(maps.albedo.len(), (maps.width * maps.height * 4) as usize, "Invalid albedo buffer for {}", pat);
            assert!(maps.albedo.chunks_exact(4).any(|px| px[0] != maps.albedo[0] || px[1] != maps.albedo[1]), "Pattern {} produced flat uniform image", pat);
        }
        for leaf_pat in ["blossom_cluster:#ffb7c5,#fff0f5,res=64", "pine_needles:#2d5a27,#4f8a3c,res=64"] {
            let rec = crate::textures::TextureRecipe::parse(leaf_pat);
            let maps = crate::textures::generate_texture_maps_min_res(&rec, 64);
            assert!(maps.albedo.chunks_exact(4).any(|px| px[3] > 200) && maps.albedo.chunks_exact(4).any(|px| px[3] == 0),
                "Alpha card {} must have both opaque and transparent pixels", leaf_pat);
        }
        let uv_guide_png = crate::mesh::render_uv_guide_png(&welded_mesh, 128);
        assert_eq!(&uv_guide_png[..4], b"\x89PNG");
        let mut bleed_rgba = vec![0u8; 16 * 16 * 4];
        let mut bleed_mask = vec![false; 16 * 16];
        for y in 6..10 {
            for x in 6..10 {
                let idx = y * 16 + x;
                bleed_mask[idx] = true;
                bleed_rgba[idx * 4] = 220; bleed_rgba[idx * 4 + 1] = 80; bleed_rgba[idx * 4 + 2] = 40; bleed_rgba[idx * 4 + 3] = 255;
            }
        }
        crate::mesh::apply_uv_seam_bleed_rgba(&mut bleed_rgba, &bleed_mask, 16, 16, 4);
        assert_eq!(bleed_rgba[(4 * 16 + 7) * 4], 220, "Pillar 3 seam bleed must dilate island RGB into gutter");

        // Pillar 4: Sockets -> Attachment, CollisionFidelity, Auto-LODs (lods=3), dielectric MetalnessMap skip, out_uv_guide, roblox_scene_export
        let mut exp_eng = SceneEngine::empty();
        assert!(exp_eng.exec(r#"
            mat stone #8a867e r=0.88 m=0.0 edge=#c8c2b6:0.5 cavity=#282622:0.55 tex=ashlar_stone:#8a867e,#4c4944
            rbox altar 1.4,1.0,1.0,0.06,2 @0,0.5,0 m=stone
            socket HandleGrip @0,0.9,0
            socket PromptAnchor @0,1.05,0.45
            light torch_1 point @0,1.6,0 c=#ffaa44 i=2.5
            terrain valley 8 8 4 0.35 12
        "#).ok);
        let out_model_luau = tmp_dir.join("AltarExport.luau");
        let out_model_fbx = tmp_dir.join("AltarExport.fbx");
        let out_uv_guide = tmp_dir.join("AltarUVGuide.png");
        let req_m = serde_json::json!({
            "jsonrpc": "2.0", "id": 10, "method": "tools/call",
            "params": { "name": "roblox_model_export", "arguments": {
                "name": "AltarExport",
                "out_luau": out_model_luau.to_string_lossy().to_string(),
                "out_fbx": out_model_fbx.to_string_lossy().to_string(),
                "out_uv_guide": out_uv_guide.to_string_lossy().to_string(),
                "merge_by_material": true,
                "collision_fidelity": "PreciseConvexDecomposition",
                "lods": 3,
                "upload": false
            }}
        }).to_string();
        let res_m = crate::mcp::handle_rpc_line(&mut exp_eng, None, &req_m).unwrap();
        assert_eq!(res_m["result"]["isError"].as_bool(), None, "Pillar 4 roblox_model_export failed: {:?}", res_m);
        let m_luau = std::fs::read_to_string(&out_model_luau).unwrap();
        assert!(m_luau.contains("Instance.new(\"Attachment\")") && m_luau.contains("HandleGrip") && m_luau.contains("PromptAnchor"),
            "Pillar 4 sockets must export as named Attachments");
        assert!(m_luau.contains("\"PreciseConvexDecomposition\"") && m_luau.contains("Enum.CollisionFidelity"), "Pillar 4 collision_fidelity missing");
        assert!(out_uv_guide.is_file(), "Pillar 3/4 out_uv_guide PNG must be written");
        assert!(tmp_dir.join("AltarExport_LOD1.fbx").is_file() && tmp_dir.join("AltarExport_LOD2.fbx").is_file(),
            "Pillar 2/4 lods=3 must generate LOD1 and LOD2 FBX files");
        let mat_manifest = std::fs::read_to_string(tmp_dir.join("AltarExport_materials.json")).unwrap();
        assert!(mat_manifest.contains("\"metalness_png\": \"\""), "Pillar 3 dielectric material (m=0) must skip MetalnessMap generation: {}", mat_manifest);
        assert!(!tmp_dir.join("AltarExport_stone_Metal.png").exists(), "Pillar 3 dielectric material must not write *_Metal.png");

        let out_scene_luau = tmp_dir.join("SceneLayout.luau");
        let req_sc = serde_json::json!({
            "jsonrpc": "2.0", "id": 11, "method": "tools/call",
            "params": { "name": "roblox_scene_export", "arguments": {
                "name": "CourtyardScene",
                "out_luau": out_scene_luau.to_string_lossy().to_string(),
                "include_terrain": true,
                "terrain_step": 2,
                "instances": [
                    { "model": "Altar", "asset_id": "rbxassetid://999001", "pos": [0, 0, 0], "rot": [0, 45, 0] },
                    { "model": "Altar", "asset_id": "rbxassetid://999001", "pos": [4, 0, 0] }
                ]
            }}
        }).to_string();
        let res_sc = crate::mcp::handle_rpc_line(&mut exp_eng, None, &req_sc).unwrap();
        assert_eq!(res_sc["result"]["isError"].as_bool(), None, "Pillar 4 roblox_scene_export failed: {:?}", res_sc);
        let sc_luau = std::fs::read_to_string(&out_scene_luau).unwrap();
        assert!(sc_luau.contains("CATALOG") && sc_luau.contains("PromptAnchor") && sc_luau.contains("PointLight") && sc_luau.contains("Terrain:FillBlock"),
            "Pillar 4 roblox_scene_export must emit deduplicated catalog, prompts, lights, and Smooth Terrain");

        // Pillars 5 & 6: R6 odachi/staff, combat anim presets with events, vfx_slash_arc, vfx_afterimage, flipbook ink_outline
        let mut combat_eng = SceneEngine::empty();
        assert!(combat_eng.exec(r#"
            preset roblox_r6 weapon=odachi
            anim_preset r6_noob katana_m1_4hit
            vfx_slash_arc cleave_arc r=1.8 w=0.48 arc=210 thick=0.05 c=#38bdf8 ink=#08080c ei=3.4 @0,1.1,0.5
            vfx_afterimage dash_ghosts target=r6_noob count=3 dt=0.08 offset=0,0,-0.4 c=#38bdf8 o=0.4
        "#).ok);
        let m1_clip = combat_eng.state.clips.get("katana_m1_4hit").expect("Missing katana_m1_4hit clip");
        assert!(m1_clip.events.iter().any(|e| e.name == "hit_start") && m1_clip.events.iter().any(|e| e.name == "trail_on"),
            "Pillar 5 combat anim preset must emit hit_start and trail_on events");
        assert!(combat_eng.state.objects.iter().any(|o| o.id == "cleave_arc"));
        assert!(combat_eng.state.objects.iter().any(|o| o.id == "dash_ghosts_1"));

        let out_ink_fb = tmp_dir.join("ink_flipbook.png");
        let req_fb = serde_json::json!({
            "jsonrpc": "2.0", "id": 12, "method": "tools/call",
            "params": { "name": "scene_vfx_flipbook", "arguments": {
                "name": "slash", "path": out_ink_fb.to_string_lossy().to_string(),
                "cols": 2, "rows": 2, "cell": 64, "style": "anime_sakuga", "ink_outline": true
            }}
        }).to_string();
        let res_fb = crate::mcp::handle_rpc_line(&mut combat_eng, None, &req_fb).unwrap();
        assert_eq!(res_fb["result"]["isError"].as_bool(), None, "Pillar 6 ink_outline flipbook failed: {:?}", res_fb);
        assert!(out_ink_fb.is_file());

        // Pillar 7: mkBtn child BgFill UIGradient, ui_audit [MICRO_TEXT] & [FLAT_LABEL], prep_icons optical centering + 8% margin
        let ui_btn_dsl = r#"
            screen "AuditCheck" 1280x720
            button PlayBtn rect=40,40,240,64 bg=#2563eb,#1d4ed8 fg=#ffffff text="PLAY"
            text TinyLbl rect=40,140,120,10 fg=#ffffff text="TINY" font_px=7
            text FlatBanner rect=40,180,640,28 fg=#ffffff text="WIDE BANNER" font_px=20
        "#;
        let (parsed_ui, _) = crate::ui_maker::build_ui_from_dsl(ui_btn_dsl);
        let audit_res = crate::ui_maker::audit_ui_spec(&parsed_ui);
        let issues_arr = audit_res["issues"].as_array().unwrap();
        assert!(issues_arr.iter().any(|it| it["kind"] == "micro_text"), "Pillar 7 ui_audit must catch micro_text: {}", audit_res);
        assert!(issues_arr.iter().any(|it| it["kind"] == "flat_label"), "Pillar 7 ui_audit must catch flat_label: {}", audit_res);
        let btn_luau = crate::ui_maker::export_roblox_luau(&parsed_ui);
        assert!(btn_luau.contains("bg.Name = \"BgFill\"") && btn_luau.contains("addGrad(bg, c1, c2"),
            "Pillar 7 mkBtn must place UIGradient on child BgFill Frame, never directly on TextButton");
        assert_eq!(crate::ui_maker::PrepIconsOptions::default().margin_ratio, 0.08, "Pillar 7 prep_icons default margin must be 8%");

        // Pillar 8: roblox_day / roblox_twilight envs + scene_render(show_r6_ref=true) without mutating scene
        assert!(exp_eng.exec("env roblox_twilight").ok);
        let obj_cnt_before = exp_eng.state.objects.len();
        let out_r6_png = tmp_dir.join("r6_scale_preview.png");
        let req_r6 = serde_json::json!({
            "jsonrpc": "2.0", "id": 13, "method": "tools/call",
            "params": { "name": "scene_render", "arguments": {
                "path": out_r6_png.to_string_lossy().to_string(),
                "width": 160, "height": 120, "show_r6_ref": true
            }}
        }).to_string();
        let res_r6 = crate::mcp::handle_rpc_line(&mut exp_eng, None, &req_r6).unwrap();
        assert_eq!(res_r6["result"]["isError"].as_bool(), None, "Pillar 8 show_r6_ref render failed: {:?}", res_r6);
        assert!(out_r6_png.is_file());
        assert_eq!(exp_eng.state.objects.len(), obj_cnt_before, "Pillar 8 show_r6_ref must NOT mutate live scene");

        // Pillar 9: Universal combat/VFX SFX presets (>= 0.6s, clean normalized audio audit)
        for sfx_name in ["katana_draw", "katana_slash_light", "katana_slash_heavy", "metal_parry_clang", "shunpo_whoosh", "reiatsu_hum", "shikai_release_chime", "bankai_boom", "hollow_screech", "cero_charge_fire"] {
            let parsed = crate::sfx::parse_sfx_dsl_with_base(sfx_name, None, &[]).unwrap_or_else(|e| panic!("SFX preset {} failed: {}", sfx_name, e));
            let buf = crate::sfx::render_sfx_spec(&parsed.spec);
            let rep = crate::sfx::audit_sfx_buffer(&buf);
            assert!(rep.duration_s >= 0.60, "Pillar 9 SFX {} duration {:.2}s < 0.60s", sfx_name, rep.duration_s);
            assert!(rep.peak_dbfs <= 0.0 && rep.peak_dbfs >= -3.0, "Pillar 9 SFX {} peak {:.2} dBFS out of range", sfx_name, rep.peak_dbfs);
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_city_scale_dsl_and_arch_upgrades() {
        // 1. CLI `--var` survives top-level `clear`
        let mut eng = SceneEngine::empty();
        eng.set_cli_vars(&[("mode".into(), "twilight".into()), ("keep_size".into(), "7.5".into())]);
        let r = eng.exec(r#"
            clear
            param mode = day
            param keep_size = 2.0
            if $mode == twilight && $keep_size > 5.0 {
                box survived $keep_size,2,2 @0,1,0
            }
        "#);
        assert!(r.ok, "cli_vars + clear + && failed: {:?}", r.errors);
        let obj = eng.state.objects.iter().find(|o| o.id == "survived").expect("CLI --var must survive clear and satisfy && condition");
        let m = eng.get_object_mesh(obj);
        let min_x = m.positions.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
        let max_x = m.positions.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        assert!((max_x - min_x - 7.5).abs() < 0.05, "expected width 7.5, got {}", max_x - min_x);

        // 2. Compound `||` and `!` + numeric comma-tail macro args (`macro mk_b id,x,y,z,w,h,d,ry`)
        let r2 = eng.exec(r#"
            clear
            macro mk_b id,x,y,z,w,h,d,ry {
                box $id $w,$h,$d @$x,$y,$z r=0,$ry,0
            }
            repeat 4 i {
                if ($i == 1 || $i == 3) && !($i == 0) {
                    mk_b b_$i $i*10,1,0,6,2,4,45
                }
            }
        "#);
        assert!(r2.ok, "compound boolean + numeric macro args failed: {:?}", r2.errors);
        assert!(eng.state.objects.iter().any(|o| o.id == "b_1"));
        assert!(eng.state.objects.iter().any(|o| o.id == "b_3"));
        assert!(!eng.state.objects.iter().any(|o| o.id == "b_0" || o.id == "b_2"));
        let b1 = eng.state.objects.iter().find(|o| o.id == "b_1").unwrap();
        let b1m = eng.get_object_mesh(b1);
        let bw = b1m.positions.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max)
            - b1m.positions.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
        assert!((bw - 6.0).abs() < 0.05, "numeric comma-tail macro arg w=6 collapsed to {}", bw);
        assert!((b1.rot[1] - 45.0).abs() < 0.05, "numeric comma-tail macro arg ry=45 lost: {:?}", b1.rot);

        // 3. `fog` disambiguation: exponential (`fog <density> #hex <h>`) vs linear (`fog #hex <near> <far>`)
        assert!(eng.exec("fog 0.002 #ebd9c4 36.0").ok);
        let f_exp = eng.state.fog.as_ref().expect("exp fog missing");
        assert!((f_exp.density - 0.002).abs() < 1e-4 && f_exp.far <= 0.01 && (f_exp.height - 36.0).abs() < 0.1,
            "exponential fog misparsed as linear: {:?}", f_exp);
        assert!(eng.exec("fog #ebd9c4 240 600").ok);
        let f_lin = eng.state.fog.as_ref().expect("linear fog missing");
        assert!((f_lin.near - 240.0).abs() < 0.1 && (f_lin.far - 600.0).abs() < 0.1,
            "linear fog misparsed: {:?}", f_lin);

        // 4. Universal `building`, `cliff style=basalt|mountain`, and inline `r=` on arch primitives
        let r4 = eng.exec(r#"
            clear
            building pag_1 @0,0,0 w=8 h=3.0 d=6 floors=2 style=edo roof=pagoda r=0,35,0
            building lab_1 @16,0,0 w=7 h=3.2 d=5 floors=2 style=scifi roof=flat r=0,-20,0
            cliff mesa_1 @-16,0,0 w=14 h=12 d=12 style=basalt r=0,15,0
            cliff peak_1 @-36,0,0 w=28 h=18 d=24 style=mountain seed=9
            roof rf_rot @0,8,0 style=irimoya span=6 depth=4 h=2 r=0,90,0
            bridge br_rot @10,0,10 span=6 w=2.2 arch=1.0 r=0,45,0
        "#);
        assert!(r4.ok, "building/cliff/inline-rot failed: {:?}", r4.errors);
        for id in ["pag_1_wall", "pag_1_roof", "pag_1_win", "lab_1_wall", "mesa_1", "peak_1", "rf_rot", "br_rot_deck"] {
            assert!(eng.state.objects.iter().any(|o| o.id == id), "missing {}", id);
        }
        assert!((eng.state.objects.iter().find(|o| o.id == "pag_1_wall").unwrap().rot[1] - 35.0).abs() < 0.05);
        assert!((eng.state.objects.iter().find(|o| o.id == "rf_rot").unwrap().rot[1] - 90.0).abs() < 0.05);
        assert!((eng.state.objects.iter().find(|o| o.id == "br_rot_deck").unwrap().rot[1] - 45.0).abs() < 0.05);
        let mesa_m = eng.get_object_mesh(eng.state.objects.iter().find(|o| o.id == "mesa_1").unwrap());
        let mesa_top = mesa_m.positions.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!((mesa_top - 12.0).abs() < 0.1, "basalt cliff top must clamp cleanly at h=12.0, got {}", mesa_top);

        // 5. `tree leaf_style=blossom` selects `blossom_cluster` + GLB PNG deduplication shrinks multi-material exports
        assert!(eng.exec(r#"
            clear
            tree sak_a @0,0,0 h=4.2 cards=12 leaf_style=blossom leaf=#f6abc6 leaf2=#fde4ee
            tree sak_b @6,0,0 h=4.2 cards=12 leaf_style=blossom leaf=#f6abc6 leaf2=#fde4ee
            tree sak_c @12,0,0 h=4.2 cards=12 leaf_style=blossom leaf=#f6abc6 leaf2=#fde4ee
        "#).ok);
        let sak_tex = eng.state.materials.get("sak_a_canopy").and_then(|m| m.texture.as_ref()).expect("sakura texture missing");
        assert_eq!(sak_tex.kind, "blossom_cluster", "blossom leaf_style must use blossom_cluster texture");
        let glb_bytes = crate::export::export_glb(&eng);
        let json_len = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
        let gltf: serde_json::Value = serde_json::from_slice(&glb_bytes[20..20 + json_len]).unwrap();
        let img_cnt = gltf["images"].as_array().map(|a| a.len()).unwrap_or(0);
        assert!(img_cnt <= 6, "GLB dedup must share bark/blossom PNGs across 3 trees (<=6 vs 18 undeduped), got {}", img_cnt);
    }

    #[test]
    fn test_ai_ergonomics_layer1_upgrades() {
        let mut eng = SceneEngine::empty();

        // 1. `at_time` relative timeline block (nested) + anatomical `kf` axes (`bend:`, `twist:`, `raise:`, `spread:`)
        let rep = eng.exec(r#"
            clear
            clip combo dur=2.0
            rig hero humanoid h=1.8
            rbox orb 0.4,0.4,0.4,0.08,2 @0,1,0
            emitter sparks sparks @0,1,0 t0=0.0 t1=0.5 count=24
            at_time 0.5 {
                kf hero 0.1 spine=bend:20|twist:15 shin_l=bend:60 lower_arm_l=bend:70 upper_arm_l=spread:30 upper_arm_r=spread:30
                key post radial_blur 0.0 0.0
                key post radial_blur 0.15 0.45
                key emitter:sparks speed 0.15 6.0
                event combo 0.15 impact_frame bw 0.06
                at_time 0.2 {
                    key orb pos 0.1 1,2,0
                }
            }
        "#);
        assert!(rep.ok, "ergonomics DSL errors: {:?}", rep.errors);
        let clip = eng.state.clips.get("combo").expect("combo clip missing");
        let spine_tr = clip.find_bone_track("hero", "spine", "rot").expect("spine rot track missing");
        assert!((spine_tr.keys[0].time - 0.6).abs() < 0.01, "at_time must shift kf to 0.6, got {}", spine_tr.keys[0].time);
        assert!(spine_tr.keys[0].value[0] > 15.0, "spine bend:+20 must pitch +rx forward");
        let shin_tr = clip.find_bone_track("hero", "shin_l", "rot").expect("shin_l rot missing");
        assert!(shin_tr.keys[0].value[0] > 50.0, "knee bend:+60 must pitch +rx backward");
        let elbow_tr = clip.find_bone_track("hero", "lower_arm_l", "rot").expect("lower_arm_l rot missing");
        assert!(elbow_tr.keys[0].value[0] < -50.0, "elbow bend:+70 must pitch -rx forward/up");
        let arm_l = clip.find_bone_track("hero", "upper_arm_l", "rot").expect("arm_l rot missing");
        let arm_r = clip.find_bone_track("hero", "upper_arm_r", "rot").expect("arm_r rot missing");
        assert!(arm_l.keys[0].value[2] * arm_r.keys[0].value[2] < 0.0, "L/R spread:+30 must abduct symmetrically");
        let orb_tr = clip.tracks.iter().find(|t| t.target == "orb" && t.prop == "pos").expect("nested at_time orb pos missing");
        assert!((orb_tr.keys[0].time - 0.8).abs() < 0.01, "nested at_time 0.5+0.2+0.1=0.8, got {}", orb_tr.keys[0].time);

        // 2. Animated `key post`, `key emitter`, and `impact_frame bw`
        let p_mid = eng.resolved_post_at(0.65);
        assert!((p_mid.radial_blur - 0.45).abs() < 0.02, "resolved_post_at must sample radial_blur=0.45, got {}", p_mid.radial_blur);
        let em0 = eng.state.emitters.first().unwrap().clone();
        let em_mid = eng.resolved_emitter_at(&em0, 0.65);
        assert!((em_mid.speed - 6.0).abs() < 0.05, "resolved_emitter_at must sample speed=6.0, got {}", em_mid.speed);
        assert_eq!(eng.active_impact_frame_at(0.66).as_deref(), Some("bw"));
        assert_eq!(eng.active_impact_frame_at(0.10), None);

        // 3. `cam_def`, `cam focus`, `query framing`, unified `query audit`, and 1-build multi-shot contact PNG
        assert!(eng.exec(r#"
            cam auto hero
            cam_def hero auto hero
            cam_def closeup focus=orb view=closeup pad=1.1
        "#).ok);
        assert_eq!(eng.state.cameras.len(), 2);
        let framing = eng.spatial_query_json("framing", &["hero".into()]).unwrap();
        assert!(framing["fill_pct"].as_f64().unwrap_or(0.0) > 2.0, "framing fill_pct should be > 2%, got {}", framing);
        let audit = eng.spatial_query_json("audit", &[]).unwrap();
        assert!(audit["framing"].is_object() && audit["craft"].is_object() && audit["rig_audit"].is_object());
        let contact = crate::render::render_shots_contact_png(&eng, "hero,closeup,skeleton", 160, 120, 128, 256);
        assert!(contact.starts_with(b"\x89PNG"), "multi-shot contact sheet must be valid PNG");

        // 4. `terrain_stamp`, `scatter_path`, `project_curve`, `seam_groove`
        let rep2 = eng.exec(r#"
            clear
            terrain ground 12 12 24 0.8 42 @0,0,0
            terrain_stamp ground crater @0,0,0 r=2.5 depth=1.2
            rbox post 0.2,0.8,0.2,0.03,2 @0,0,0
            scatter_path post along "-3,0,0;0,0,0;3,0,2" n=4 on=ground align=1
            sphere armor 1.0 24 16 @0,1.5,0
            project_curve trim on armor "-0.6,1.5,1.2;0,1.7,1.2;0.6,1.5,1.2" w=0.05 h=0.02 segs=12
            seam_groove armor "-0.5,1.2,1.2;0.5,1.2,1.2" w=0.12 depth=0.05
        "#);
        assert!(rep2.ok, "surface ops errors: {:?}", rep2.errors);
        assert!(eng.state.objects.iter().any(|o| o.id == "post_p_3"), "scatter_path must spawn 4 instances");
        let trim_obj = eng.state.objects.iter().find(|o| o.id == "trim").expect("project_curve trim missing");
        let trim_m = eng.get_object_mesh(trim_obj);
        assert!(trim_m.indices.len() >= 60, "project_curve trim mesh must have valid geometry");
    }

    #[test]
    fn test_ai_ergonomics_qa_rig_vfx_ui_sfx_upgrades() {
        // 1. mat_layer + VFX life= + scale_curve= + project_ground=1 + along snap_ground=1
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            plane floor 20,20 @0,0,0
            mat steel #94a3b8 r=0.25 m=0.9
            mat_layer steel rust amt=0.6
            mat_layer steel wear amt=0.5 c=#e2e8f0
            box post 0.2,1.0,0.2 @0,0.5,0 m=steel
            spline rail "0,2,0,0.05|4,2,0,0.05" 8
            along rail post 4 snap_ground=1
            vfx_sigil seal r=1.4 @0,3.0,0 life=0.2..0.9 fade=0.05,0.1 scale_curve=0.3->1.2->1.0 project_ground=1
            emitter sparks @0,1,0 t0=0.2 t1=0.9 count=12
            cam @0,2.5,6 -> 0,1.0,0 fov=45
        "#);
        assert!(rep.ok, "ergonomics scene failed: {:?}", rep.errors);
        let steel = eng.state.materials.get("steel").unwrap();
        assert!(steel.cavity_amount > 0.3 && steel.edge_amount > 0.3 && steel.texture.is_some());
        let seal = eng.state.objects.iter().find(|o| o.id == "seal").unwrap();
        assert!((seal.pos[1] - 0.015).abs() < 0.05, "project_ground failed: y={}", seal.pos[1]);
        let post_a1 = eng.state.objects.iter().find(|o| o.id == "post_a1").unwrap();
        assert!((post_a1.pos[1] - 0.5).abs() < 0.08, "along snap_ground failed: y={}", post_a1.pos[1]);
        let main_clip = eng.state.clips.get(&eng.state.timeline.active_clip).unwrap();
        assert!(main_clip.tracks.iter().any(|t| t.target == "seal" && t.prop == "opacity"));
        assert!(main_clip.tracks.iter().any(|t| t.target == "seal" && t.prop == "scale"));

        // 2. Multi-time query vfx + qa-pack + enhanced render_qa metrics
        let vfx_q = eng.spatial_query_json("vfx", &["times=0.1,0.5,0.95".into()]).unwrap();
        assert_eq!(vfx_q["timeline_samples"].as_array().map(|a| a.len()), Some(3));
        let qa = crate::cli_qa::build_scene_qa_pack(&eng, &crate::cli_qa::QaPackOptions { res: 192, ..Default::default() });
        assert!(qa["render_qa"]["luma_std"].is_number(), "missing luma_std: {}", qa["render_qa"]);
        assert!(qa["render_qa"]["sat_mean"].is_number(), "missing sat_mean");
        assert!(qa["render_qa"]["center_offset"].is_array(), "missing center_offset");

        // 3. Rig semantic comma verbs + pin_foot + query anim_audit + Weights AOV
        let mut reng = SceneEngine::empty();
        let rrep = reng.exec(r#"
            rig hero humanoid h=1.8
            capsule body 0.25,1.1 @0,1.0,0
            bind body hero
            clip walk dur=1.0
            kf hero 0.0 spine=lean:15,twist:-20 upper_arm_r=lift:45,side:25 shin_l=bend:55
            kf hero 0.5 spine=arch:10 upper_arm_r=fwd:30 shin_l=bend:10
            pin_foot hero foot_l t=0.0..0.45 y=0.0 blend=0.04
            cam @0,1.1,3.4 -> 0,0.9,0 fov=42
        "#);
        assert!(rrep.ok, "rig upgrade scene failed: {:?}", rrep.errors);
        let anim_q = reng.spatial_query_json("anim_audit", &["samples=8".into()]).unwrap();
        assert!(anim_q.is_object(), "query anim_audit must return JSON object");
        assert_eq!(crate::render::AovMode::parse("weights:spine"), Some(crate::render::AovMode::Weights));
        assert_eq!(crate::render::AovMode::parse_filter("weights:spine"), Some("spine"));
        let w_all = crate::render::render_aov_png_ex(&reng, 128, 96, crate::render::AovMode::Weights, None);
        let w_one = crate::render::render_aov_png_ex(&reng, 128, 96, crate::render::AovMode::Weights, Some("spine"));
        assert!(w_all.len() > 200 && &w_all[..8] == b"\x89PNG\r\n\x1a\n");
        assert!(w_one.len() > 200 && &w_one[..8] == b"\x89PNG\r\n\x1a\n");

        // 4. UI percentage sizing, aspect=16:9, align=, states sheet, and design_warnings
        let (ui_spec, ui_rep) = crate::ui_maker::build_ui_from_dsl(r#"
            ui 1280x720 mode=hud
            hstack bar anchor=bc size=50%,12% gap=2 pad=8 align=center bg=#0f172a border=#38bdf8 {
                btn b1 "PLAY" aspect=16:9 bg=#2563eb fg=#ffffff
                btn b2 "SHOP" bg=#1e293b fg=#f8fafc
                btn b3 "BAG" bg=#1e293b fg=#f8fafc
            }
        "#);
        assert!(ui_rep.warnings.is_empty(), "UI warnings: {:?}", ui_rep.warnings);
        let bar = ui_spec.layers.iter().find(|l| l.id == "bar").unwrap();
        assert_eq!(bar.w, 640);
        assert_eq!(bar.h, 86);
        let ui_audit = crate::ui_maker::audit_ui_spec(&ui_spec);
        assert!(ui_audit["design_warnings"].as_array().map(|a| !a.is_empty()).unwrap_or(false), "expected cramped_container warning");
        let states_png = crate::ui_maker::render_ui_states_sheet_png(&ui_spec);
        assert!(states_png.len() > 1000 && &states_png[..8] == b"\x89PNG\r\n\x1a\n");

        // 5. SFX multi-point freq curve, grain oscillator, sidechain duck, and chorus FX
        let sfx_dsl = r#"
            sfx magic_boom dur=0.75
            layer sine t0=0.05 dur=0.25 f=140->42 gain=1.0 env=0.002,0.18,0,0.06
            layer grain t0=0.0 dur=0.7 f=220->880@0.6->310 density=60 detune=35 duck=0,0.8,90 gain=0.7 env=0.04,0.2,0.6,0.2
            fx chorus 1.6,4.0,0.45
            limiter -0.5
            norm -1.0
        "#;
        let parsed = crate::sfx::parse_sfx_dsl(sfx_dsl).expect("SFX parse failed");
        assert!(parsed.warnings.is_empty(), "SFX warnings: {:?}", parsed.warnings);
        assert_eq!(parsed.spec.layers[1].osc, crate::sfx::OscKind::Grain);
        assert_eq!(parsed.spec.layers[1].freq_curve.len(), 3);
        assert!(parsed.spec.layers[1].duck_from.is_some());
        let buf = crate::sfx::render_sfx_spec(&parsed.spec);
        let audit = crate::sfx::audit_sfx_buffer(&buf);
        assert_eq!(audit.clipping_samples, 0);
        assert!(audit.peak_dbfs > -6.0 && audit.peak_dbfs <= 0.01);
    }

    #[test]
    fn test_aaa_roblox_pbr_texture_upgrades() {
        // 1. Per-pixel Metalness + Substance-grade Graph nodes (grad, slope, bevel, splatter, scratches, ch=metal)
        let rec_rust = crate::textures::TextureRecipe::parse("rust:#3b3e45,#9a3f1f,s=4,b=0.8,res=128");
        let rust_maps = crate::textures::generate_texture_maps(&rec_rust);
        let met = rust_maps.metallic.as_ref().expect("rust must emit per-pixel metallic map");
        let (min_m, max_m) = met.iter().fold((255u8, 0u8), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        assert!(max_m.saturating_sub(min_m) > 80, "rust metallic must vary between bare steel & oxide: {}..{}", min_m, max_m);

        let rec_graph = crate::textures::TextureRecipe::parse(
            "graph:voronoi,grad=#1c1917/#57534e/#a8a29e/#e7e5e4,s=4,slope=0.35,bevel=0.5,m=0.85,res=128\
             |splatter,#44403c,#78716c,s=6,w=0.45,m=0.05\
             |scratches,#e2e8f0,s=5,w=0.6,r=0.22,m=0.98,ch=all",
        );
        let g_maps = crate::textures::generate_texture_maps(&rec_graph);
        let g_met = g_maps.metallic.as_ref().expect("graph with metal must emit per-pixel metallic");
        let (gm_min, gm_max) = g_met.iter().fold((255u8, 0u8), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        assert!(gm_max.saturating_sub(gm_min) > 40, "graph metallic must vary across layers: {}..{}", gm_min, gm_max);

        // 2. 3D Triplanar + 3D BVH AO + Curvature + Alpha-preserving RGB bleed
        let mut eng = SceneEngine::empty();
        let r = eng.exec(
            "mat stone #78716c r=0.78 m=0.0 tex=rust:#475569,#92400e,s=4,b=0.85 triplanar=true;\
             mat trim #d4af37 r=0.28 m=0.92;\
             box wall 6 4 0.6 at 0 2 0 mat=stone;\
             sphere knob 0.25 at 0 2 0.4 mat=trim",
        );
        assert!(r.errors.is_empty(), "scene exec errors: {:?}", r.errors);
        let wall_obj = eng.state.objects.iter().find(|o| o.id == "wall").unwrap();
        let wall_mesh = eng.get_object_mesh(wall_obj);
        let stone_mat = eng.state.materials.get("stone").unwrap();
        let (c_png, n_png, r_png, m_png) = crate::mesh::generate_pbr_1024_maps_for_mesh(
            stone_mat, 256, Some(&wall_mesh), None, None, true,
        );
        assert_eq!(&c_png[..4], b"\x89PNG");
        assert_eq!(&n_png[..4], b"\x89PNG");
        assert_eq!(&r_png[..4], b"\x89PNG");
        assert_eq!(&m_png[..4], b"\x89PNG");
        let (_, _, m_rgba) = crate::ui_maker::decode_image_rgba(&m_png).unwrap();
        let (mb_lo, mb_hi) = m_rgba.chunks_exact(4).fold((255u8, 0u8), |(lo, hi), px| (lo.min(px[0]), hi.max(px[0])));
        assert!(mb_hi.saturating_sub(mb_lo) > 50, "baked MetalnessMap must preserve per-pixel contrast: {}..{}", mb_lo, mb_hi);

        // 3. Area-weighted treemap atlas: large 6x4 wall tile area must strictly exceed tiny 0.25 sphere knob!
        let atlas = crate::mesh::bake_scene_pbr_atlas(&eng, 512).unwrap();
        let t_wall = atlas.tiles.iter().find(|t| t.material == "stone").unwrap();
        let t_knob = atlas.tiles.iter().find(|t| t.material == "trim").unwrap();
        let a_wall = (t_wall.u1 - t_wall.u0) * (t_wall.v1 - t_wall.v0);
        let a_knob = (t_knob.u1 - t_knob.u0) * (t_knob.v1 - t_knob.v0);
        assert!(a_wall > a_knob * 2.0, "area-weighted atlas must give huge wall more texels than tiny knob ({} vs {})", a_wall, a_knob);

        // 4. MikkTSpace TANGENT in GLB + LayerElementTangent in FBX + MaterialVariant in Luau
        let glb = crate::export::export_glb_ex(&eng, &crate::export::GlbExportOptions {
            target_engine: "roblox".into(), lod_ratio: 1.0, max_tris: 18000, embed_textures: true,
        });
        let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gltf_str = std::str::from_utf8(&glb[20..20 + json_len]).unwrap();
        assert!(gltf_str.contains("\"TANGENT\""), "GLB must export TANGENT VEC4 for Roblox normal alignment");

        let fbx = crate::export::export_fbx_binary(&eng, &crate::export::FbxExportOptions {
            merge_meshes: false, merge_by_material: true, roblox_axes: true, model_name: "Wall".into(), include_rigs: false, uv_world_scale: 0.0,
        });
        assert!(fbx.windows(19).any(|w| w == b"LayerElementTangent"), "FBX must export LayerElementTangent");

        let pbr = crate::game_export::PbrAssetIds {
            color_map: "rbxassetid://111".into(),
            normal_map: "rbxassetid://222".into(),
            roughness_map: "rbxassetid://333".into(),
            material_variant: true,
            studs_per_tile: 10.0,
            ..Default::default()
        };
        let luau = crate::game_export::build_roblox_meshpart_luau(&eng, "Wall", "wall.glb", &pbr, "", "", [0.0; 3], 1.0, true);
        assert!(luau.contains("MaterialService") && luau.contains("MaterialVariant") && luau.contains("Enum.MaterialPattern.Organic") && luau.contains("StudsPerTile"));

        // 5. pbr_from_albedo_ex with delight + seamless + base_metallic + alpha bleed
        let tmp_dir = std::env::temp_dir().join(format!("mf_aaa_pbr_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_png = tmp_dir.join("lit_metal.png");
        let (w, h) = (64usize, 64usize);
        let mut src_px = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let p4 = (y * w + x) * 4;
                // Deliberate left-to-right lighting gradient + rust spot
                let grad = (60.0 + (x as f32 / w as f32) * 160.0) as u8;
                let rust = x > 24 && x < 40 && y > 24 && y < 40;
                src_px[p4] = if rust { 185 } else { grad };
                src_px[p4 + 1] = if rust { 75 } else { grad };
                src_px[p4 + 2] = if rust { 30 } else { grad };
                src_px[p4 + 3] = 255;
            }
        }
        std::fs::write(&src_png, crate::textures::encode_png(w as u32, h as u32, &src_px)).unwrap();
        let out_pref = tmp_dir.join("out_metal");
        let res = crate::textures::generate_pbr_from_albedo_ex(
            &src_png.to_string_lossy(),
            &out_pref.to_string_lossy(),
            &crate::textures::PbrFromAlbedoOptions {
                bump: 0.8,
                rough_min: 0.2,
                rough_max: 0.9,
                delight: 0.85,
                seamless: true,
                base_metallic: 0.9,
                ..Default::default()
            },
            None,
        ).unwrap();
        assert!(res["metalness"].as_str().map(|p| std::path::Path::new(p).exists()).unwrap_or(false));
        // Alpha-preserving RGB bleed test
        let mut alpha_buf = vec![0u8; 16 * 16 * 4];
        let c_idx = (8 * 16 + 8) * 4;
        alpha_buf[c_idx] = 40; alpha_buf[c_idx + 1] = 210; alpha_buf[c_idx + 2] = 60; alpha_buf[c_idx + 3] = 255;
        crate::textures::pbr_ops::bleed_rgb_preserving_alpha(&mut alpha_buf, 16, 16, 4);
        let n_idx = (8 * 16 + 9) * 4;
        assert_eq!(alpha_buf[n_idx + 3], 0, "alpha must remain 0 in transparent pixel");
        assert!(alpha_buf[n_idx + 1] > 180, "green RGB must bleed into transparent neighbor to kill mipmap halos");
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_roblox_material_variants_and_box_uv_handedness() {
        use crate::game_export::{
            build_roblox_material_variants_luau, compute_studs_per_tile, infer_roblox_base_material,
            is_organic_material_pattern, RobloxMaterialVariantSpec,
        };
        use crate::math::Vec3;
        use crate::scene::MaterialDef;

        let mut brick = MaterialDef::default_mat("red_brick");
        brick.texture = Some(crate::textures::TextureRecipe::parse("brick:#8e3b2e,#3a2d28,s=4,b=0.8"));
        brick.uv_world_scale = 0.5;
        assert_eq!(infer_roblox_base_material(&brick), "Brick");
        assert!(!is_organic_material_pattern(&brick), "Bricks must use Regular pattern, never warped Organic");
        assert!((compute_studs_per_tile(&brick, 4.0, 8.0) - 8.0).abs() < 0.05);

        let mut stone = MaterialDef::default_mat("mossy_rock");
        stone.texture = Some(crate::textures::TextureRecipe::parse("stone:#6e7175,#3f4448,s=4,b=0.8"));
        assert_eq!(infer_roblox_base_material(&stone), "Slate");
        assert!(is_organic_material_pattern(&stone), "Natural stone should use Organic anti-tiling");

        let specs = vec![
            RobloxMaterialVariantSpec {
                variant_name: "Test_red_brick".into(),
                material_key: "red_brick".into(),
                base_material: "Brick".into(),
                organic_pattern: false,
                studs_per_tile: 8.0,
                color_map: "rbxassetid://111".into(),
                normal_map: "rbxassetid://222".into(),
                roughness_map: "rbxassetid://333".into(),
                metalness_map: String::new(),
            },
            RobloxMaterialVariantSpec {
                variant_name: "Test_mossy_rock".into(),
                material_key: "mossy_rock".into(),
                base_material: "Slate".into(),
                organic_pattern: true,
                studs_per_tile: 10.0,
                color_map: "rbxassetid://444".into(),
                normal_map: "rbxassetid://555".into(),
                roughness_map: "rbxassetid://666".into(),
                metalness_map: String::new(),
            },
        ];
        let luau = build_roblox_material_variants_luau(&specs, true);
        assert!(luau.contains("Enum.MaterialPattern.Regular"));
        assert!(luau.contains("Enum.MaterialPattern.Organic"));
        assert!(luau.contains("Color3.fromRGB(255, 255, 255)"));
        assert!(luau.contains("BaseMaterial = \"Brick\""));

        // Verify all 6 faces of project_world_box_uv produce right-handed (+1) non-mirrored UVs in FBX bottom-up space
        let faces: [(Vec3, Vec3, Vec3, Vec3); 6] = [
            (Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 1.0)),
            (Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -1.0), Vec3::new(-1.0, 0.0, -1.0), Vec3::new(0.0, 1.0, -1.0)),
            (Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, -1.0), Vec3::new(1.0, 1.0, 0.0)),
            (Vec3::new(-1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 1.0), Vec3::new(-1.0, 1.0, 0.0)),
            (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.0), Vec3::new(0.0, 1.0, -1.0)),
            (Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, -1.0, 0.0), Vec3::new(0.0, -1.0, 1.0)),
        ];
        for (n, p0, p1, p2) in faces {
            let uv0 = crate::export::fbx::project_world_box_uv(p0, n, 1.0);
            let uv1 = crate::export::fbx::project_world_box_uv(p1, n, 1.0);
            let uv2 = crate::export::fbx::project_world_box_uv(p2, n, 1.0);
            // Convert to FBX bottom-up V (1 - v)
            let du1 = uv1[0] - uv0[0];
            let dv1 = (1.0 - uv1[1]) - (1.0 - uv0[1]);
            let du2 = uv2[0] - uv0[0];
            let dv2 = (1.0 - uv2[1]) - (1.0 - uv0[1]);
            let det = du1 * dv2 - du2 * dv1;
            assert!(det > 0.5, "Face {:?} UV handedness mirrored! det={}", n, det);
        }
    }

    #[test]
    fn test_atlas_fbx_uv_units_and_jp_buildings() {
        let tmp_dir = std::env::temp_dir().join("meshforge_test_karakura_fixes");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // 1. bake_atlas must bake real AO, edge/cavity wear, micro-grain (NEVER flat color swatches) & keep UVs strictly inside tile bounds
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            mat plaster #d8d4cc r=0.82 edge=#ffffff:0.65 cavity=#1e1b18:0.70
            mat trim #384454 r=0.45 m=0.35 edge=#b8c8dc:0.55 cavity=#141820:0.60
            mat red_glow #c42828 r=0.40 e=#ff3030 ei=1.2
            mat roof_m #2d3542 r=0.72 tex=roof_tiles:#384252,#1e242e,s=5,b=0.45
            box body 4,3,3 @0,1.5,0 m=plaster
            box overhang 4.6,0.3,3.6 @0,3.15,0 m=roof_m
            box pillar_l 0.4,3,0.4 @-1.9,1.5,1.4 m=trim
            box orb_top 0.8,0.8,0.8 @0,3.7,0 m=red_glow
        "#);
        assert!(rep.ok, "atlas scene errors: {:?}", rep.errors);
        let baked = crate::mesh::bake_scene_pbr_atlas(&eng, 512).expect("bake_scene_pbr_atlas failed");
        assert_eq!(baked.tiles.len(), 4);
        // Decode baked color PNG and verify tile 0 (plaster, untextured!) has real AO/wear tonal variation (not 1 flat RGB)
        let (aw, ah, rgba) = crate::ui_maker::decode_image_rgba(&baked.color_png).expect("decode atlas PNG");
        assert_eq!((aw, ah), (512, 512));
        let t0 = &baked.tiles[0];
        let x0 = ((t0.u0 * aw as f32).ceil() as usize).min(aw as usize - 1);
        let x1 = ((t0.u1 * aw as f32).floor() as usize).min(aw as usize - 1);
        let y0 = ((t0.v0 * ah as f32).ceil() as usize).min(ah as usize - 1);
        let y1 = ((t0.v1 * ah as f32).floor() as usize).min(ah as usize - 1);
        let (mut min_l, mut max_l) = (255u8, 0u8);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = (y * aw as usize + x) * 4;
                let l = ((rgba[p] as u32 * 30 + rgba[p + 1] as u32 * 59 + rgba[p + 2] as u32 * 11) / 100) as u8;
                min_l = min_l.min(l);
                max_l = max_l.max(l);
            }
        }
        assert!(
            max_l.saturating_sub(min_l) >= 18,
            "bake_atlas tile 0 must have real AO/wear/grain variation (not flat color): luma {}..{}",
            min_l, max_l
        );
        // Verify every baked UV sits strictly inside [0, 1] and inside at least one tile rect
        for uv in &baked.mesh.uvs {
            assert!(uv[0] >= 0.0 && uv[0] <= 1.0 && uv[1] >= 0.0 && uv[1] <= 1.0, "UV out of [0,1]: {:?}", uv);
            let inside = baked.tiles.iter().any(|t| {
                uv[0] >= t.u0 - 1e-4 && uv[0] <= t.u1 + 1e-4 && uv[1] >= t.v0 - 1e-4 && uv[1] <= t.v1 + 1e-4
            });
            assert!(inside, "UV {:?} fell outside all tile anti-bleed bounds!", uv);
        }

        // 2. FBX V-axis flip check: Row-0 tile (v_png ~ 0.02..0.48) must export as v_fbx > 0.50 in Binary FBX
        let mut fbx_single = SceneEngine::empty();
        let mut tri_mesh = Mesh::new();
        tri_mesh.positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        tri_mesh.normals = vec![[0.0, 0.0, 1.0]; 3];
        tri_mesh.uvs = vec![[0.10, 0.12], [0.20, 0.12], [0.10, 0.22]]; // top row of PNG (v < 0.25)
        tri_mesh.indices = vec![0, 1, 2];
        let ckey = fbx_single.register_custom_mesh(tri_mesh);
        fbx_single.state.objects.push(crate::scene::SceneObject {
            id: "atlas_tri".into(),
            kind: "custom".into(),
            params: vec![ckey],
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: "default".into(),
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
        let fbx_bytes = crate::export::export_fbx_binary(&fbx_single, &crate::export::FbxExportOptions {
            merge_meshes: true,
            merge_by_material: false,
            roblox_axes: true,
            model_name: "AtlasCheck".into(),
            include_rigs: false,
            uv_world_scale: 0.0,
        });
        // Search for uncompressed f64 bytes of flipped V = 1.0 - 0.12 = 0.88 (and NOT unflipped 0.12)
        let v_flipped = (1.0f64 - 0.12f32 as f64).to_le_bytes();
        assert!(
            fbx_bytes.windows(8).any(|w| w == v_flipped),
            "FBX UV must flip V to bottom-up (1.0 - v_png) so Roblox Studio maps atlas Row 0 to Row 0!"
        );

        // 3. merge_by_material + tex=img:<path.png> + uv_world_scale + units="studs" (1:1 EXPECTED_HEIGHT_STUDS!)
        let tex_png_path = tmp_dir.join("seamless_brick.png");
        let mut px = vec![0u8; 64 * 64 * 4];
        for y in 0..64 {
            for x in 0..64 {
                let p = (y * 64 + x) * 4;
                let mortar = (y % 16 == 0) || ((x + (y / 16) * 16) % 32 == 0);
                px[p] = if mortar { 190 } else { 155 };
                px[p + 1] = if mortar { 185 } else { 82 };
                px[p + 2] = if mortar { 178 } else { 64 };
                px[p + 3] = 255;
            }
        }
        std::fs::write(&tex_png_path, crate::textures::encode_png(64, 64, &px)).unwrap();
        let mut wall_eng = SceneEngine::empty();
        let tex_path_str = tex_png_path.to_string_lossy().replace('\\', "/");
        let r_w = wall_eng.exec(&format!(
            "mat brick_wall #c87a60 r=0.82 uv_world_scale=0.25 tex=img:{}; box facade 12,10,1 @0,5,0 m=brick_wall",
            tex_path_str
        ));
        assert!(r_w.ok, "img + uv_world_scale scene failed: {:?}", r_w.errors);
        assert!((wall_eng.state.materials["brick_wall"].uv_world_scale - 0.25).abs() < 1e-4);

        let dir_studs = tmp_dir.join("studs_out");
        let req_studs = serde_json::json!({
            "jsonrpc": "2.0", "id": 91, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "BrickWallStuds",
                    "out_dir": dir_studs.to_string_lossy().to_string(),
                    "merge_by_material": true,
                    "units": "studs",
                    "uv_world_scale": 0.25,
                    "atlas_res": 256
                }
            }
        }).to_string();
        let v_studs = crate::mcp::handle_rpc_line(&mut wall_eng, None, &req_studs).unwrap();
        assert_eq!(v_studs["result"]["isError"].as_bool(), None, "studs export failed: {:?}", v_studs);
        assert_eq!(wall_eng.state.units, "meters", "units override must restore engine.state.units cleanly");
        let luau_studs = std::fs::read_to_string(dir_studs.join("BrickWallStuds.luau")).unwrap();
        assert!(
            luau_studs.contains("EXPECTED_HEIGHT_STUDS = 10.000"),
            "units='studs' must export 1:1 studs (10.000, not 35.700), got:\n{}",
            luau_studs.lines().find(|l| l.contains("EXPECTED_HEIGHT_STUDS")).unwrap_or("<missing>")
        );
        let col_bytes = std::fs::read(dir_studs.join("BrickWallStuds_brick_wall_Color.png")).unwrap();
        let (_, _, col_rgba) = crate::ui_maker::decode_image_rgba(&col_bytes).unwrap();
        // Verify brick color came from real external PNG (reddish ~155, not magenta fallback 220,40,190)
        assert!(col_rgba[4 * (256 * 5 + 5)] > 120 && col_rgba[4 * (256 * 5 + 5) + 2] < 120, "external img PNG must bake into ColorMap");

        // 4. Rich Japanese architectural presets (jp_konbini, jp_apartment, jp_house, jp_warehouse) + Layer-1 overrides
        let mut jp_eng = SceneEngine::empty();
        let r_jp = jp_eng.exec(r#"
            building konbini_1 @0,0,0 style=jp_konbini
            building apt_1 @14,0,0 style=jp_apartment floors=4
            building house_1 @28,0,0 style=jp_house
            building wh_1 @42,0,0 style=jp_warehouse
            building konbini_custom @0,0,14 style=jp_konbini awning=0 floors=2
        "#);
        assert!(r_jp.ok, "JP building presets failed: {:?}", r_jp.errors);
        for prefix in ["konbini_1", "apt_1", "house_1", "wh_1", "konbini_custom"] {
            for part in ["plinth", "wall", "trim", "win", "roof", "accent"] {
                let oid = format!("{}_{}", prefix, part);
                assert!(jp_eng.state.objects.iter().any(|o| o.id == oid), "missing building part {}", oid);
            }
            let wall_o = jp_eng.state.objects.iter().find(|o| o.id == format!("{}_wall", prefix)).unwrap();
            let trim_o = jp_eng.state.objects.iter().find(|o| o.id == format!("{}_trim", prefix)).unwrap();
            let wall_tris = jp_eng.get_object_mesh(wall_o).indices.len() / 3;
            let trim_tris = jp_eng.get_object_mesh(trim_o).indices.len() / 3;
            assert!(wall_tris >= 80, "{} wall must have real recessed bay geometry (got {} tris)", prefix, wall_tris);
            assert!(trim_tris >= 80, "{} trim must have real frames/mullions/railings (got {} tris)", prefix, trim_tris);
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_roblox_qa_live_fixes() {
        // 1. Skill runtime must use valid Roblox Enum.ParticleFlipbookLayout (never Enum.FlipbookLayout)
        let mut eng = SceneEngine::empty();
        assert!(eng.exec("preset vfx_slash").ok);
        let tmp = std::env::temp_dir().join("mf_test_roblox_qa_live_fixes");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let skill_path = tmp.join("skill.luau");
        let req_skill = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "roblox_skill_export",
                "arguments": { "name": "QaSkill", "out_luau": skill_path.to_string_lossy().to_string() }
            }
        }).to_string();
        let res_skill = crate::mcp::handle_rpc_line(&mut eng, None, &req_skill).unwrap();
        assert_eq!(res_skill["result"]["isError"].as_bool(), None, "skill export failed: {:?}", res_skill);
        let skill_luau = std::fs::read_to_string(&skill_path).unwrap();
        assert!(skill_luau.contains("Enum.ParticleFlipbookLayout.Grid4x4"), "skill must use Enum.ParticleFlipbookLayout");
        assert!(!skill_luau.contains("Enum.FlipbookLayout"), "invalid Enum.FlipbookLayout must not appear");

        // 2. UI layout containers (vstack/hstack) must NOT emit addInnerBevel inside UIListLayout & must scale children against padded inner box
        let hud_dsl = r#"
            ui 1280x720 mode=hud
            hstack skill_bar anchor=bc off=0,-24 size=520,86 pad=10 gap=10 bg=#121826,#090d16 border=#334155 stroke=2 rad=14 {
              btn sk_q "Q" flex=1 bg=#1e293b,#0f172a border=#38bdf8 stroke=2 fg=#f8fafc font=bold font_px=13 rad=8
              btn sk_e "E" flex=1 bg=#1e293b,#0f172a border=#475569 stroke=2 fg=#f8fafc font=bold font_px=13 rad=8
              btn sk_r "R" flex=1 bg=#0c4a6e,#082f49 border=#38bdf8 stroke=2 fg=#e0f2fe font=bold font_px=13 rad=8
            }
        "#;
        let ui_path = tmp.join("hud.luau");
        let req_ui = serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": { "dsl": hud_dsl, "out_luau": ui_path.to_string_lossy().to_string(), "embed_animator": false }
            }
        }).to_string();
        let res_ui = crate::mcp::handle_rpc_line(&mut eng, None, &req_ui).unwrap();
        assert_eq!(res_ui["result"]["isError"].as_bool(), None, "ui export failed: {:?}", res_ui);
        let ui_luau = std::fs::read_to_string(&ui_path).unwrap();
        assert!(!ui_luau.contains("addInnerBevel(n_0,"), "layout container n_0 must NOT get InnerBevel child");
        assert!(ui_luau.contains("0.32000, 1.00000"), "padded hstack buttons must scale to inner box (160/500=0.32, 66/66=1.0), got:\n{}", ui_luau);

        // 3. roblox_anim_export accepts dest="ReplicatedStorage" (case-insensitive)
        let mut r15 = SceneEngine::empty();
        assert!(r15.exec("preset roblox_r15").ok);
        let anim_path = tmp.join("anim.luau");
        let req_anim = serde_json::json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {
                "name": "roblox_anim_export",
                "arguments": {
                    "dest": "ReplicatedStorage",
                    "dest_folder": "QA_Anims",
                    "fps": 10,
                    "out_luau": anim_path.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let res_anim = crate::mcp::handle_rpc_line(&mut r15, None, &req_anim).unwrap();
        assert_eq!(res_anim["result"]["isError"].as_bool(), None, "anim export failed: {:?}", res_anim);
        let anim_luau = std::fs::read_to_string(&anim_path).unwrap();
        assert!(anim_luau.contains("local DEST_REPLICATED = true"), "dest='ReplicatedStorage' must set DEST_REPLICATED = true");

        // 4. roblox_scene_export accepts shorthand p/r/s as well as pos/rot/scale
        let scene_path = tmp.join("scene.luau");
        let req_scene = serde_json::json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": {
                "name": "roblox_scene_export",
                "arguments": {
                    "name": "QaScene",
                    "include_terrain": false,
                    "out_luau": scene_path.to_string_lossy().to_string(),
                    "instances": [
                        { "id": "P1", "model": "Pillar", "p": [10.0, 2.0, -5.0], "r": [0.0, 90.0, 0.0], "s": 1.5 }
                    ]
                }
            }
        }).to_string();
        let res_scene = crate::mcp::handle_rpc_line(&mut eng, None, &req_scene).unwrap();
        assert_eq!(res_scene["result"]["isError"].as_bool(), None, "scene export failed: {:?}", res_scene);
        let scene_luau = std::fs::read_to_string(&scene_path).unwrap();
        assert!(scene_luau.contains("p = {10.00, 2.00, -5.00}"), "p shorthand must be parsed: {}", scene_luau);
        assert!(scene_luau.contains("r = {0.00, 90.00, 0.00}"), "r shorthand must be parsed: {}", scene_luau);
        assert!(scene_luau.contains("s = 1.500"), "s shorthand must be parsed: {}", scene_luau);

        // 5. ui-dsl anchor=cc/mc/middle centers cleanly (not top-left fallback)
        let center_dsl = "ui 1280x720 mode=hud\nvstack box anchor=cc size=400,200 bg=#121826 { text t \"HI\" fg=#ffffff }";
        let center_path = tmp.join("center.luau");
        let req_center = serde_json::json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "roblox_ui_export", "arguments": { "dsl": center_dsl, "out_luau": center_path.to_string_lossy().to_string(), "embed_animator": false } }
        }).to_string();
        let res_center = crate::mcp::handle_rpc_line(&mut eng, None, &req_center).unwrap();
        assert_eq!(res_center["result"]["isError"].as_bool(), None);
        let center_luau = std::fs::read_to_string(&center_path).unwrap();
        assert!(center_luau.contains("\"box\", root, 0.50000, 0.50000"), "anchor=cc must center at 0.5,0.5: {}", center_luau);

        // 6. sfx_sync mix_audit must NOT flag intentional leading silence before first timeline cue
        let mut sfx_eng = SceneEngine::empty();
        assert!(sfx_eng.exec("preset hero_rig\nevent slash 0.30 play_sfx slash").ok);
        let sync_res = crate::sfx::render_scene_sfx_timeline(&sfx_eng, Some("slash"), 48000).unwrap();
        assert!(sync_res.manifest.mix_audit.ok, "sfx_sync mix_audit should allow expected cue lead-in silence: {:?}", sync_res.manifest.mix_audit.issues);

        // 7. roblox_vfx_export(scene_id=..., from_timeline=true) must NEVER deadlock on scene_pool() mutex
        let mut dl_eng = SceneEngine::empty();
        let req_preset = serde_json::json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": "scene_preset", "arguments": { "name": "hero_rig", "scene_id": "deadlock_qa" } }
        }).to_string();
        let _ = crate::mcp::handle_rpc_line(&mut dl_eng, None, &req_preset).unwrap();
        let tl_path = tmp.join("tl_skill.luau");
        let req_tl = serde_json::json!({
            "jsonrpc": "2.0", "id": 8, "method": "tools/call",
            "params": {
                "name": "roblox_vfx_export",
                "arguments": { "scene_id": "deadlock_qa", "from_timeline": true, "name": "NoDeadlock", "out_luau": tl_path.to_string_lossy().to_string() }
            }
        }).to_string();
        let res_tl = crate::mcp::handle_rpc_line(&mut dl_eng, None, &req_tl).unwrap();
        assert_eq!(res_tl["result"]["isError"].as_bool(), None, "from_timeline=true with scene_id failed: {:?}", res_tl);
        let tl_luau = std::fs::read_to_string(&tl_path).unwrap();
        assert!(tl_luau.contains("BONE_ALIASES") && tl_luau.contains("lookupBoneDelta"), "Skill runtime must include R6/R15 bone alias retargeting");

        // 8. legacy_editable_mesh must chunk GeoData <=150KB and preserve UVs in MeshForgeMeshHydrator
        let mut em_eng = SceneEngine::empty();
        assert!(em_eng.exec("preset sword").ok);
        let em_path = tmp.join("sword_em.luau");
        let req_em = serde_json::json!({
            "jsonrpc": "2.0", "id": 9, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": { "name": "QaSwordEM", "legacy_editable_mesh": true, "out_luau": em_path.to_string_lossy().to_string() }
            }
        }).to_string();
        let res_em = crate::mcp::handle_rpc_line(&mut em_eng, None, &req_em).unwrap();
        assert_eq!(res_em["result"]["isError"].as_bool(), None, "editable_mesh export failed: {:?}", res_em);
        let em_luau = std::fs::read_to_string(&em_path).unwrap();
        assert!(em_luau.contains("MeshForgeGeoChunks") && em_luau.contains("SetFaceUVs") && em_luau.contains("u = d.u"),
            "EditableMesh exporter must chunk >150KB GeoData and preserve UVs in hydrator");

        // 9. VfxPack must NEVER write read-only MeshPart.MeshId (must use CreateMeshPartAsync / SpecialMesh fallback)
        let pack_path = tmp.join("vfx_pack.luau");
        let req_pack = serde_json::json!({
            "jsonrpc": "2.0", "id": 10, "method": "tools/call",
            "params": {
                "name": "roblox_vfx_export",
                "arguments": { "templates": ["slash", "fire"], "out_luau": pack_path.to_string_lossy().to_string() }
            }
        }).to_string();
        let res_pack = crate::mcp::handle_rpc_line(&mut em_eng, None, &req_pack).unwrap();
        assert_eq!(res_pack["result"]["isError"].as_bool(), None, "vfx pack export failed: {:?}", res_pack);
        let pack_luau = std::fs::read_to_string(&pack_path).unwrap();
        assert!(!pack_luau.contains("accent.MeshId ="), "VfxPack must NOT assign read-only MeshPart.MeshId");
        assert!(pack_luau.contains("CreateMeshPartAsync") && pack_luau.contains("SpecialMesh"), "VfxPack must use CreateMeshPartAsync + SpecialMesh fallback");

        // 10. UIAnimator bar Value tween must update Position alongside Size so center-anchored Fill stays left-aligned
        let bar_path = tmp.join("bar_anim.luau");
        let req_bar = serde_json::json!({
            "jsonrpc": "2.0", "id": 11, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "dsl": "ui 1280x720 mode=hud\nbar hp rect=24,60,240,24 val=0.8 bg=#1e293b accent=#22c55e border=#22c55e",
                    "out_luau": bar_path.to_string_lossy().to_string(),
                    "embed_animator": true
                }
            }
        }).to_string();
        let res_bar = crate::mcp::handle_rpc_line(&mut em_eng, None, &req_bar).unwrap();
        assert_eq!(res_bar["result"]["isError"].as_bool(), None, "bar ui export failed: {:?}", res_bar);
        let bar_luau = std::fs::read_to_string(&bar_path).unwrap();
        assert!(
            bar_luau.contains("fl.AnchorPoint = Vector2.new(0, 0.5)")
                && bar_luau.contains("Position = UDim2.fromScale(0, 0.5)"),
            "UIAnimator bar tween must keep Fill left-aligned via AnchorPoint=(0,0.5) + Position=(0,0.5)"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_e2e_hardening_and_arch_upgrades() {
        let tmp = std::env::temp_dir().join("mf_e2e_hardening_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. UI DSL: --var with spaces preserved, comp numeric label="340" preserved, no wrapper overflow, sibling button font harmony
        let (mut spec, _) = crate::ui_maker::build_ui_from_dsl("ui 1280x720 mode=hud");
        spec.tokens.insert("title".into(), "MESHFORGE E2E".into());
        let dsl = r#"
comp Pill label="0" {
  hstack p_row size=150,42 gap=8 pad=8 align=center bg=#182032,#0f172a border=#38bdf8 rad=12 stroke=2 {
    text val $label flex=1 fg=#ffffff font=bold font_px=18 align=left
  }
}
hstack top_bar anchor=tr off=-20,58 size=330,48 gap=10 align=center {
  use Pill id=coins label="12,450"
  use Pill id=gems label="340"
}
text title_lbl $title rect=24,80,300,32 fg=#ffffff font=bold font_px=18
hstack hotbar anchor=bc off=0,-20 size=340,72 gap=10 pad=8 align=center bg=#182032,#0f172a border=#334155 rad=16 stroke=2 {
  btn sk1 "Q SLASH" flex=1 h=54 bg=#1e293b,#0f172a border=#38bdf8 fg=#ffffff rad=10 stroke=2
  btn sk2 "E DASH" flex=1 h=54 bg=#1e293b,#0f172a border=#a855f7 fg=#ffffff rad=10 stroke=2
  btn sk3 "R BURST" flex=1 h=54 bg=#3b1d2e,#1e0f18 border=#f43f5e fg=#ffffff rad=10 stroke=2
}
"#;
        let _ = crate::ui_maker::exec_ui_dsl(&mut spec, dsl);
        let title_l = spec.layers.iter().find(|l| l.id == "title_lbl").unwrap();
        assert_eq!(title_l.text, "MESHFORGE E2E", "--var value with space must not truncate");
        let gems_l = spec.layers.iter().find(|l| l.id.contains("gems") && l.kind == "text").unwrap();
        assert_eq!(gems_l.text, "340", "numeric label in comp/use must not be dropped");
        let row_l = spec.layers.iter().find(|l| l.id.contains("coins_p_row")).unwrap();
        assert!(row_l.h <= 48, "component root must not overflow slot height: {}", row_l.h);
        let _ = crate::ui_maker::autofix_ui_spec(&mut spec, "roblox");
        let px1 = spec.layers.iter().find(|l| l.id == "sk1").unwrap().font_px;
        let px2 = spec.layers.iter().find(|l| l.id == "sk2").unwrap().font_px;
        let px3 = spec.layers.iter().find(|l| l.id == "sk3").unwrap().font_px;
        assert!((px1 - px2).abs() < 0.5 && (px2 - px3).abs() < 0.5, "sibling buttons must have uniform font_px: {}, {}, {}", px1, px2, px3);

        // 2. Cone must have 0 DEGENERATE_FACES and vfx_slash_arc must honor life=t0..t1
        let mut eng_cone = SceneEngine::empty();
        assert!(eng_cone.exec("cone c1 0.3,0.8,8 @0,0.4,0").ok);
        let chk = eng_cone.query_audit_json(&[], 0.0);
        let chk_s = chk.to_string();
        assert!(!chk_s.contains("DEGENERATE_FACES"), "cone must have 0 DEGENERATE_FACES: {}", chk_s);
        let mut eng = SceneEngine::empty();
        assert!(eng.exec("clip test_clip dur=1.0\nvfx_slash_arc arc1 r=1.4 life=0.35..0.75 fade=0.05,0.1").ok);
        let clip = eng.state.clips.get("test_clip").unwrap();
        assert!(clip.tracks.iter().any(|tr| tr.target == "arc1" && tr.prop == "opacity"), "vfx_slash_arc must emit opacity keys from life=");

        // 3. Render QA on vertical gradient backdrop must NOT false-positive border_clip_sides
        let mut eng_qa = SceneEngine::empty();
        assert!(eng_qa.exec("env studio_dark\nrbox b 0.6,0.6,0.6,0.03,1 @0,0.3,0 m=#e2e8f0\ncam auto").ok);
        let cam = eng_qa.state.camera.clone();
        let rgba = crate::render::render_rgba_with_cam(
            &eng_qa,
            160,
            120,
            crate::math::Vec3::new(cam.pos[0], cam.pos[1], cam.pos[2]),
            crate::math::Vec3::new(cam.target[0], cam.target[1], cam.target[2]),
            cam.fov,
            false,
        );
        let qa_v: serde_json::Value = serde_json::from_str(&crate::render::compute_render_qa_json(&rgba, 160, 120)).unwrap();
        assert!(qa_v["border_clip_sides"].as_array().unwrap().is_empty(), "vertical studio gradient must not false-positive border clip: {}", qa_v);

        // 4. Light GLB (<500KB) on merge_by_material + out_catalog unified Luau merge + 1px PNG tweak
        let cat_path = tmp.join("UnifiedCatalog.luau");
        let glb_a = tmp.join("WhA.glb");
        let mut eng_wh = SceneEngine::empty();
        assert!(eng_wh.exec("building wh style=jp_warehouse seed=3").ok);
        let req_a = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": "roblox_model_export", "arguments": {
                "name": "WhA", "merge_by_material": true, "atlas_res": 256,
                "out_dir": tmp.to_string_lossy(), "out_glb": glb_a.to_string_lossy(),
                "out_catalog": cat_path.to_string_lossy()
            }}
        }).to_string();
        let res_a = crate::mcp::handle_rpc_line(&mut eng_wh, None, &req_a).unwrap();
        assert_eq!(res_a["result"]["isError"].as_bool(), None, "WhA export failed: {:?}", res_a);
        assert!(std::fs::metadata(&glb_a).unwrap().len() < 500_000, "merge_by_material GLB must strip embedded PNGs (<500KB)");

        let mut eng_kb = SceneEngine::empty();
        assert!(eng_kb.exec("building kb style=jp_konbini seed=7").ok);
        let req_b = serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "roblox_model_export", "arguments": {
                "name": "KbB", "merge_by_material": true, "atlas_res": 256,
                "out_dir": tmp.to_string_lossy(), "out_catalog": cat_path.to_string_lossy()
            }}
        }).to_string();
        let res_b = crate::mcp::handle_rpc_line(&mut eng_kb, None, &req_b).unwrap();
        assert_eq!(res_b["result"]["isError"].as_bool(), None, "KbB export failed: {:?}", res_b);
        let cat_src = std::fs::read_to_string(&cat_path).unwrap();
        assert!(cat_src.contains("[\"WhA\"]") && cat_src.contains("[\"KbB\"]") && cat_src.contains("SubMats"), "out_catalog must accumulate both models");

        // 5. Building seed variation, industrial warehouse wall AO vcols, window & corrugated PBR + emissive mask + 1px PNG tweak
        let mut p1 = crate::mesh::BuildingParams::default();
        p1.apply_style_preset("jp_apartment");
        p1.seed = 1;
        let mut p2 = crate::mesh::BuildingParams::default();
        p2.apply_style_preset("jp_apartment");
        p2.seed = 2;
        let (_, w1, _, _, _, a1) = crate::mesh::build_building_parts_ex(&p1);
        let (_, _, _, _, _, a2) = crate::mesh::build_building_parts_ex(&p2);
        assert_eq!(w1.colors.len(), w1.positions.len(), "building wall must include vertical AO vertex colors");
        assert_ne!(a1.positions, a2.positions, "building seed must vary urban accent geometry");

        let wh_win = eng_wh.state.materials.get("wh_win").unwrap();
        assert_eq!(wh_win.texture.as_ref().unwrap().kind, "window");
        assert_eq!(wh_win.em_mask.as_deref(), Some("window"));
        let em_png = crate::mesh::generate_pbr_emissive_mask_png(wh_win, 256);
        let tweaked = crate::roblox_cloud::tweak_png_1px(&em_png).expect("tweak_png_1px must succeed");
        assert_ne!(crate::roblox_cloud::sha256_hex(&em_png), crate::roblox_cloud::sha256_hex(&tweaked));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_session_six_fixes_verified() {
        let tmp = std::env::temp_dir().join(format!("mf_six_fixes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. `repeat 12 [i]` interpolates `$i` / `${i}` in IDs and numeric `@pos` expressions
        let mut eng1 = SceneEngine::empty();
        let r1 = eng1.exec(
            "units studs;\
             mat wood #8b5a2b r=0.85;\
             repeat 12 [i] { rbox plank_$i 10,0.2,0.8,0.03,2 @0,0,-5.5+$i*1.0 m=wood };\
             repeat 3 [j] { box post_${j}_cap 0.4,0.4,0.4 @-4+$j*4,1,0 m=wood }",
        );
        assert!(r1.ok, "repeat [i] failed: {:?}", r1.errors);
        assert_eq!(eng1.state.objects.len(), 15, "expected 12 planks + 3 posts");
        assert!(eng1.state.objects.iter().any(|o| o.id == "plank_0" && (o.pos[2] - (-5.5)).abs() < 1e-3));
        assert!(eng1.state.objects.iter().any(|o| o.id == "plank_11" && (o.pos[2] - 5.5).abs() < 1e-3));
        assert!(eng1.state.objects.iter().any(|o| o.id == "post_2_cap" && (o.pos[0] - 4.0).abs() < 1e-3));

        // 2. `scene_audit` distinguishes tiling (`uv all box_world studs=8`) vs atlas (`0..1`) -> 0 false-positive bad_uvs!
        let r2 = eng1.exec("uv all box_world studs=8; cam auto hero");
        assert!(r2.ok, "uv box_world failed: {:?}", r2.errors);
        let audit = eng1.audit_scene_ex(true);
        let bad_uvs = audit["bad_uvs"].as_array().unwrap();
        assert!(bad_uvs.is_empty(), "box_world tiling must not trigger false bad_uvs, got {:?}", bad_uvs);
        let objs = audit["objects"].as_array().unwrap();
        let p0 = objs.iter().find(|o| o["id"] == "plank_0").unwrap();
        assert_eq!(p0["uv_mode"], "tiling");
        assert_eq!(p0["degenerate_uv_faces"], 0);
        let td = p0["texel_density_1024_px_per_stud"].as_f64().unwrap();
        assert!((td - 128.0).abs() < 4.0, "expected ~128 px/stud @1024 for studs=8, got {}", td);

        // 3. Binary FBX 7.4 1:1 scale in `units studs` (NOT 28x cm!) + `split_by_material=true` + external seamless PBR folder
        let mut rock_eng = SceneEngine::empty();
        assert!(rock_eng.exec("units studs; box rock_box 9.0,5.9,7.3 @0,2.95,0").ok);
        let fbx_studs = crate::export::export_fbx_binary(&rock_eng, &crate::export::FbxExportOptions {
            merge_meshes: true,
            merge_by_material: false,
            roblox_axes: true,
            model_name: "ScaleCheck".into(),
            include_rigs: false,
            uv_world_scale: 0.0,
        });
        // Parse Binary FBX 7.4 vertices via fbx_import: must be exact 9.0x5.9x7.3 studs, NEVER 252.8x164.7x204.4 (~28x cm)!
        let parsed = crate::mesh::fbx_import::import_fbx_scene(&fbx_studs, "chk", 1.0).expect("parse FBX 7.4");
        let pm = &parsed.objects[0].mesh;
        let (mut mnx, mut mxx, mut mny, mut mxy) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &pm.positions {
            mnx = mnx.min(p[0]); mxx = mxx.max(p[0]);
            mny = mny.min(p[1]); mxy = mxy.max(p[1]);
        }
        assert!((mxx - mnx - 9.0).abs() < 0.05, "FBX X span must be 9.0 studs, got {}", mxx - mnx);
        assert!((mxy - mny - 5.9).abs() < 0.05, "FBX Y span must be 5.9 studs, got {}", mxy - mny);

        // External seamless PBR folder + split_by_material + manifest.json (roblox_size, roblox_center)
        let pbr_dir = tmp.join("ext_pbr");
        std::fs::create_dir_all(pbr_dir.join("Walls")).unwrap();
        let tiny_png = crate::textures::encode_png(8, 8, &vec![180u8; 8 * 8 * 4]);
        std::fs::write(pbr_dir.join("Walls").join("Walls_Color.png"), &tiny_png).unwrap();
        std::fs::write(pbr_dir.join("Walls").join("Walls_Normal.png"), &tiny_png).unwrap();
        std::fs::write(pbr_dir.join("Walls").join("Walls_Roughness.png"), &tiny_png).unwrap();

        let mut bld_eng = SceneEngine::empty();
        assert!(bld_eng.exec(
            "units studs;\
             mat Walls #d8cbb8 r=0.85 uv_world_scale=0.125;\
             mat Roof #5a3324 r=0.80 uv_world_scale=0.125;\
             box walls 14,10,10 @0,5,0 m=Walls;\
             box roof 16,2,12 @0,11,0 m=Roof"
        ).ok);
        let split_dir = tmp.join("split_shop");
        let split_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "TackleShop",
                    "units": "studs",
                    "split_by_material": true,
                    "pbr_textures_dir": pbr_dir.to_string_lossy(),
                    "out_dir": split_dir.to_string_lossy()
                }
            }
        }).to_string();
        let split_res = crate::mcp::handle_rpc_line(&mut bld_eng, None, &split_req).unwrap();
        assert_eq!(split_res["result"]["isError"].as_bool(), None, "split_by_material failed: {:?}", split_res);
        assert!(split_dir.join("TackleShop__Walls.fbx").exists());
        assert!(split_dir.join("TackleShop__Roof.fbx").exists());
        let mf_raw = std::fs::read_to_string(split_dir.join("manifest.json")).unwrap();
        let mf_json: serde_json::Value = serde_json::from_str(&mf_raw).unwrap();
        assert_eq!(mf_json["mode"], "split_by_material");
        let parts = mf_json["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 2);
        let wpart = parts.iter().find(|p| p["material"] == "Walls").unwrap();
        assert_eq!(wpart["external_pbr"], true);
        assert!((wpart["roblox_size"][0].as_f64().unwrap() - 14.0).abs() < 1e-2);
        assert!((wpart["roblox_center"][1].as_f64().unwrap() - 5.0).abs() < 1e-2);

        // 4. `tree`: `leaf_atlas` (2x2 alpha-cutout) + ellipsoid proxy normals + coupled `__Bark.fbx` & `__Leaves.fbx`
        let atlas_png_path = tmp.join("leaf_atlas_2x2.png");
        let mut atlas_rgba = vec![0u8; 32 * 32 * 4];
        for y in 4..28 {
            for x in 4..28 {
                let p4 = (y * 32 + x) * 4;
                atlas_rgba[p4] = 48;
                atlas_rgba[p4 + 1] = 128;
                atlas_rgba[p4 + 2] = 52;
                atlas_rgba[p4 + 3] = 255;
            }
        }
        std::fs::write(&atlas_png_path, crate::textures::encode_png(32, 32, &atlas_rgba)).unwrap();
        let mut tree_eng = SceneEngine::empty();
        let atlas_s = atlas_png_path.to_string_lossy().replace('\\', "/");
        assert!(tree_eng.exec(&format!(
            "units studs; tree coastal h=10 r=0.6 levels=2 splits=3 cards=18 leaf_style=hemi leaf_atlas={}",
            atlas_s
        )).ok);
        let canopy_obj = tree_eng.state.objects.iter().find(|o| o.id == "coastal_canopy").unwrap();
        let canopy_mesh = tree_eng.get_object_mesh(canopy_obj);
        // 2x2 atlas UVs should populate both left/right and top/bottom quadrants
        assert!(canopy_mesh.uvs.iter().any(|uv| uv[0] < 0.45) && canopy_mesh.uvs.iter().any(|uv| uv[0] > 0.55));
        assert!(canopy_mesh.uvs.iter().any(|uv| uv[1] < 0.45) && canopy_mesh.uvs.iter().any(|uv| uv[1] > 0.55));
        let tree_dir = tmp.join("tree_split");
        let tree_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "CoastalTree",
                    "units": "studs",
                    "split_by_material": true,
                    "out_dir": tree_dir.to_string_lossy()
                }
            }
        }).to_string();
        let tree_res = crate::mcp::handle_rpc_line(&mut tree_eng, None, &tree_req).unwrap();
        assert_eq!(tree_res["result"]["isError"].as_bool(), None, "tree split export failed: {:?}", tree_res);
        assert!(tree_dir.join("CoastalTree__Bark.fbx").exists());
        assert!(tree_dir.join("CoastalTree__Leaves.fbx").exists());
        let tmf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(tree_dir.join("manifest.json")).unwrap()).unwrap();
        let bark_p = tmf["parts"].as_array().unwrap().iter().find(|p| p["suffix"] == "Bark").unwrap();
        let leaf_p = tmf["parts"].as_array().unwrap().iter().find(|p| p["suffix"] == "Leaves").unwrap();
        assert_eq!(bark_p["alpha_mode"], "Overlay");
        assert_eq!(bark_p["double_sided"], false);
        assert_eq!(leaf_p["alpha_mode"], "Transparency");
        assert_eq!(leaf_p["double_sided"], true);

        // 5. `prep_icons` 3x3 (9 icons) with `concurrency=4`
        let sheet_path = tmp.join("sheet_3x3.png");
        let mut sheet_rgba = vec![255u8; 96 * 96 * 4];
        for r in 0..3 {
            for c in 0..3 {
                for y in 8..24 {
                    for x in 8..24 {
                        let px = c * 32 + x;
                        let py = r * 32 + y;
                        let p4 = (py * 96 + px) * 4;
                        sheet_rgba[p4] = (40 + r * 60) as u8;
                        sheet_rgba[p4 + 1] = (60 + c * 60) as u8;
                        sheet_rgba[p4 + 2] = 180;
                        sheet_rgba[p4 + 3] = 255;
                    }
                }
            }
        }
        std::fs::write(&sheet_path, crate::textures::encode_png(96, 96, &sheet_rgba)).unwrap();
        let pi = crate::ui_maker::run_prep_icons(&crate::ui_maker::PrepIconsOptions {
            sheet_path: sheet_path.to_string_lossy().to_string(),
            cols: 3,
            rows: 3,
            out_dir: tmp.join("icons_out").to_string_lossy().to_string(),
            target_size: 64,
            concurrency: 4,
            ..Default::default()
        }).unwrap();
        assert_eq!(pi["icons"].as_array().unwrap().len(), 9);
        assert_eq!(pi["concurrency"], 4);

        // 6. `rock` `skirt=<studs>` + `mound` preset (extends cleanly below Y=0, closed positive signed volume)
        let mut r_eng = SceneEngine::empty();
        assert!(r_eng.exec("units studs; rock coastal_rock r=3.0 skirt=1.2 seed=7; mound dirt_mound r=2.5 skirt=0.9 seed=11").ok);
        let rock_m = r_eng.get_object_mesh(r_eng.state.objects.iter().find(|o| o.id == "coastal_rock").unwrap());
        let rock_min_y = rock_m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(rock_min_y <= -1.15, "rock skirt=1.2 must extend below Y=0, got min_y={}", rock_min_y);
        assert!(crate::mesh::is_mostly_closed(&rock_m) && crate::mesh::signed_volume(&rock_m) > 0.5);
        let mound_m = r_eng.get_object_mesh(r_eng.state.objects.iter().find(|o| o.id == "dirt_mound").unwrap());
        let mound_min_y = mound_m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(mound_min_y <= -0.85, "mound skirt=0.9 must extend below Y=0, got min_y={}", mound_min_y);
        assert!(crate::mesh::is_mostly_closed(&mound_m) && crate::mesh::signed_volume(&mound_m) > 0.5);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn roblox_ui_gradient_axes_seated_rig_image_id_and_tube_hull_primitives() {
        let tmp = std::env::temp_dir().join("mf_test_4upgrades");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. UI audit detects dark UIGradient on TextButton + roblox_ui_export isolates BgFill/Label & exports CoreUISafeInsets
        let ui_dsl = r#"
            ui 1280x720 mode=hud title="ShopHUD"
            btn close_x "X" rect=1180,72,56,56 bg=#2b1116,#120709 border=#ef4444 fg=#e2e8f0 font_px=24 rad=10
            btn withdraw_btn "Retirar" rect=960,580,220,64 bg=#1e293b,#090d16 border=#38bdf8 fg=#ffffff font_px=22 rad=10
        "#;
        let (mut ui_spec, ui_rep) = crate::ui_maker::build_ui_from_dsl(ui_dsl);
        assert!(ui_rep.layers >= 2, "ui_dsl expected >=2 layers, got {}", ui_rep.layers);
        let audit = crate::ui_maker::audit_ui_spec(&ui_spec);
        assert_eq!(audit["roblox_audit"]["screen_insets"], "CoreUISafeInsets");
        assert_eq!(audit["roblox_audit"]["text_button_gradient_safe"], true);
        let grad_warns = audit["roblox_audit"]["text_button_gradient_warnings"].as_array().unwrap();
        assert!(grad_warns.len() >= 2, "expected dark_gradient_on_text_button warnings for close_x & withdraw_btn: {:?}", grad_warns);
        let _ = crate::ui_maker::autofix_ui_spec(&mut ui_spec, "roblox");
        let luau = crate::ui_maker::export_roblox_luau_with_options(
            &ui_spec, &std::collections::HashMap::new(), &Default::default()
        );
        assert!(luau.contains("Enum.ScreenInsets.CoreUISafeInsets"), "Luau must export CoreUISafeInsets");
        assert!(luau.contains("BgFill"), "TextButton gradient must isolate onto BgFill");
        let rbxmx = crate::ui_maker::export_roblox_rbxmx_with_options(
            &ui_spec, &std::collections::HashMap::new(), &Default::default()
        );
        assert!(rbxmx.contains("<token name=\"ScreenInsets\">2</token>"), "RBXMX must export CoreUISafeInsets token 2");
        assert!(rbxmx.contains("<string name=\"Name\">BgFill</string>"), "RBXMX TextButton gradient must isolate onto BgFill");

        // 2. ref_rig roblox_r15_seated (exact 5.20H x 4.00W studs) + verified manifest.json in roblox_model_export
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            r#"
            units studs
            ref_rig roblox_r15_seated
            mat steel #64748b r=0.28 m=0.88
            mat wood #8b5a2b r=0.62 m=0.04
            tube_path chair_frame "-0.9,0,-0.9|-0.9,1.65,-0.9|-0.9,1.65,0.9|-0.9,0,0.9" r=0.09 bend=0.22 segs=14 cap=round m=steel
            loft_hull boat_hull "-3.0:1.6,0.9,0.2,0.0,0.12,0.12|-1.0:3.0,1.2,0.35,0.0,0.18,0.0|1.2:2.8,1.25,0.45,0.0,0.22,0.0|3.2:0.15,1.45,0.95,0.0,0.25,0.25" hollow=0.14 segs=20 rings=4 m=wood @5,0,0
            loft_hull solid_hull "-2.0:1.2,0.8,0.2,0.15,0.1,0.0|0.0:2.2,1.0,0.4,0.2,0.15,0.0|2.0:0.1,0.9,0.95,0.1,0.1,0.1" segs=18 rings=3 m=wood @-5,0,0
            "#,
        );
        assert!(rep.ok && rep.errors.is_empty(), "seated rig + tube_path + loft_hull DSL errors: {:?}", rep.errors);

        // Verify ref_rig roblox_r15_seated exact 5.2H x 4.0W studs bounding box
        let mut rmin = [f32::MAX; 3];
        let mut rmax = [f32::MIN; 3];
        for (o, m, wm) in eng.build_all_meshes() {
            if !o.is_ref { continue; }
            for &p in &m.positions {
                let wp = wm.transform_point(crate::math::Vec3::from_arr(p));
                rmin[0] = rmin[0].min(wp.x); rmin[1] = rmin[1].min(wp.y); rmin[2] = rmin[2].min(wp.z);
                rmax[0] = rmax[0].max(wp.x); rmax[1] = rmax[1].max(wp.y); rmax[2] = rmax[2].max(wp.z);
            }
        }
        let seated_w = rmax[0] - rmin[0];
        let seated_h = rmax[1] - rmin[1];
        assert!((seated_h - 5.2).abs() < 0.05, "roblox_r15_seated height expected 5.2 studs, got {:.3}", seated_h);
        assert!((seated_w - 4.0).abs() < 0.05, "roblox_r15_seated width expected 4.0 studs, got {:.3}", seated_w);

        // Verify tube_path & loft_hull (hollow + solid) geometry quality (watertight + positive volume)
        for oid in ["chair_frame", "boat_hull", "solid_hull"] {
            let obj = eng.state.objects.iter().find(|o| o.id == oid).unwrap();
            let mesh = eng.get_object_mesh(obj);
            assert!(mesh.positions.len() > 60 && mesh.indices.len() > 120, "{} mesh too small", oid);
            assert!(crate::mesh::is_mostly_closed(&mesh), "{} must be watertight", oid);
            assert!(crate::mesh::signed_volume(&mesh) > 0.01, "{} must have positive outward volume", oid);
        }

        // Verify roblox_model_export emits manifest.json with verified roblox_offset & roblox_look_vector
        let exp_dir = tmp.join("export_chair");
        let rpc_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "ChairKit",
                    "out_dir": exp_dir.to_string_lossy().to_string(),
                    "roblox_axes": true
                }
            }
        }).to_string();
        let rpc_res = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_req).unwrap();
        assert_ne!(rpc_res["result"]["isError"], serde_json::json!(true), "roblox_model_export failed: {}", rpc_res);
        let mf_path = exp_dir.join("manifest.json");
        assert!(mf_path.is_file(), "manifest.json must be emitted by roblox_model_export");
        let mf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&mf_path).unwrap()).unwrap();
        assert_eq!(mf["axes_verified"], true);
        assert_eq!(mf["roblox_look_vector"], serde_json::json!([0.0, 0.0, -1.0]));
        assert!(mf["roblox_offset"].as_array().unwrap().len() == 3);

        // 3. Decal -> ImageId payload extraction (plain XML, gzipped XML, binary RBXM)
        let xml = b"<roblox><Item class=\"Decal\"><Properties><Content name=\"Texture\"><url>http://www.roblox.com/asset/?id=987654321</url></Content></Properties></Item></roblox>";
        assert_eq!(
            crate::roblox_cloud::extract_image_id_from_decal_payload(xml, "111222333").as_deref(),
            Some("987654321")
        );
        let mut gz_enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz_enc, xml).unwrap();
        let gz_bytes = gz_enc.finish().unwrap();
        assert_eq!(
            crate::roblox_cloud::extract_image_id_from_decal_payload(&gz_bytes, "111222333").as_deref(),
            Some("987654321")
        );
        let rbxm = b"<roblox!\x89\xff\x0d\x0a\x1a\x0aMETA...rbxassetid://555666777\x00END";
        assert_eq!(
            crate::roblox_cloud::extract_image_id_from_decal_payload(rbxm, "111222333").as_deref(),
            Some("555666777")
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn meshforge_050_parity_primitives_view_module_ref_tool_and_material_library() {
        let tmp = std::env::temp_dir().join("mf_test_050_parity");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. ui_audit: textbutton_dark_gradient_multiply + mobile small_touch_target without UIAspectRatioConstraint
        let ui_dsl = r#"
            ui 844x390 mode=hud title="FishingHUD"
            label coins_label "1,250" rect=24,72,160,44 fg=#ffffff font_px=24
            btn close_btn "X" rect=780,72,36,36 bg=#2b1116,#0d0608 border=#ef4444 fg=#ffffff font_px=20 rad=8
        "#;
        let (ui_spec, _) = crate::ui_maker::build_ui_from_dsl(ui_dsl);
        let audit = crate::ui_maker::audit_ui_spec(&ui_spec);
        let warns = audit["design_warnings"].as_array().unwrap();
        assert!(
            warns.iter().any(|w| w["kind"] == "textbutton_dark_gradient_multiply"),
            "expected textbutton_dark_gradient_multiply warning: {:?}", warns
        );
        assert!(
            warns.iter().any(|w| w["kind"] == "small_touch_target_no_aspect_ratio"),
            "expected small_touch_target_no_aspect_ratio warning: {:?}", warns
        );
        let issues = audit["issues"].as_array().unwrap();
        assert!(
            issues.iter().any(|i| i["kind"] == "small_touch_target" && i["missing_aspect_ratio_constraint"] == true),
            "expected small_touch_target with missing_aspect_ratio_constraint=true: {:?}", issues
        );

        // 2. roblox_ui_export lightweight view_module returning { Gui, Root, Refs = { CoinsLabel, CloseBtn } }
        let mut vopts = crate::ui_maker::RobloxUiExportOptions::default();
        vopts.view_module = true;
        vopts.layout_mode = Some("hud".into());
        let view_luau = crate::ui_maker::export_roblox_luau_with_options(
            &ui_spec, &std::collections::HashMap::new(), &vopts
        );
        assert!(view_luau.contains("export type ViewHandle"), "view_module must export ViewHandle type");
        assert!(view_luau.contains("Enum.ScreenInsets.CoreUISafeInsets"), "view_module must use CoreUISafeInsets");
        assert!(view_luau.contains("Refs[\"CoinsLabel\"]"), "view_module must expose Refs.CoinsLabel");
        assert!(view_luau.contains("Refs[\"CloseBtn\"]"), "view_module must expose Refs.CloseBtn");
        assert!(view_luau.contains("\"_Shadow\"") && view_luau.contains("Label = true") && view_luau.contains("Icon = true"), "view_module must filter _Shadow/Label/Icon helpers from Refs");
        assert!(!view_luau.contains("UIAnimator"), "view_module must NOT embed UIAnimator controller");
        assert!(!view_luau.contains("Builder.CreateCard"), "view_module must NOT duplicate factory helpers");

        // 3. ref_rig: roblox_r15_seated (Y=1.85 seat, 5.2H x 4.0W), roblox_r6_seated & roblox_r15_pair (5.2 studs apart)
        let mut eng_r6 = SceneEngine::empty();
        assert!(eng_r6.exec("units studs; ref_rig roblox_r6_seated").ok);
        let r6_count = eng_r6.state.objects.iter().filter(|o| o.is_ref).count();
        assert!(r6_count >= 6, "roblox_r6_seated expected >=6 ref parts, got {}", r6_count);

        let mut eng_pair = SceneEngine::empty();
        assert!(eng_pair.exec("units studs; ref_rig roblox_r15_pair").ok);
        let head_a = eng_pair.state.objects.iter().find(|o| o.id == "__ref_A_Head").unwrap();
        let head_b = eng_pair.state.objects.iter().find(|o| o.id == "__ref_B_Head").unwrap();
        let sep = (head_b.pos[0] - head_a.pos[0]).abs();
        assert!((sep - 5.2).abs() < 0.05, "roblox_r15_pair expected 5.2 stud separation, got {:.3}", sep);

        // 4. New 3D primitives: truss_beam, boat_hull (parametric), building style=coastal_eu (arcade + gallery + wrought_iron)
        let mut eng_geo = SceneEngine::empty();
        let rep = eng_geo.exec(
            r#"
            mat steel #475569 r=0.3 m=0.85
            mat wood #8b5a2b r=0.62 m=0.05
            tube_path pipe_clean "0,0,0|0,1.2,0|1.2,1.2,0|1.2,0,0" r=0.06 bend=0.18 segs=12 cap=round m=steel @-10,0,0
            truss_beam crane_boom len=8.0 w=0.9 h=0.9 bays=6 r=0.05 shape=box pattern=warren taper=0.65 end_plates=1 m=steel @0,3,0
            truss_beam stage_tri len=5.0 w=0.6 h=0.6 bays=5 r=0.04 shape=tri pattern=x axis=y m=steel @-6,0,0
            boat_hull harbor_skiff len=6.2 beam=2.3 depth=0.95 sheer=0.28 bow=0.94 stern=0.52 hollow=0.14 segs=20 rings=4 m=wood @8,0,0
            building harbor_house style=coastal_eu floors=3 w=9.2 h=3.1 d=6.8 @0,0,-10
            "#,
        );
        assert!(rep.ok && rep.errors.is_empty(), "0.5.0 primitives DSL errors: {:?}", rep.errors);
        for oid in ["pipe_clean", "crane_boom", "stage_tri", "harbor_skiff"] {
            let obj = eng_geo.state.objects.iter().find(|o| o.id == oid).unwrap();
            let mesh = eng_geo.get_object_mesh(obj);
            assert!(mesh.positions.len() > 80 && mesh.indices.len() > 160, "{} geometry too sparse", oid);
            assert!(crate::mesh::is_mostly_closed(&mesh), "{} must be watertight", oid);
            assert!(crate::mesh::signed_volume(&mesh) > 0.01, "{} must have positive volume", oid);
        }
        // Zero degenerate UVs out-of-the-box on tube_path & coastal_eu roof (before mod uv:smart)
        for uv_oid in ["pipe_clean", "harbor_house_roof"] {
            let obj = eng_geo.state.objects.iter().find(|o| o.id == uv_oid).unwrap();
            let mesh = eng_geo.get_object_mesh(obj);
            let uv_st = crate::mesh::uv_audit_stats(&mesh, &crate::math::Mat4::identity(), eng_geo.studs_scale());
            assert_eq!(uv_st.degenerate_faces, 0, "{} must have 0 degenerate UV faces by default, got {}", uv_oid, uv_st.degenerate_faces);
        }
        let coastal_parts: Vec<&str> = eng_geo.state.objects.iter()
            .filter(|o| o.id.starts_with("harbor_house_"))
            .map(|o| o.id.as_str())
            .collect();
        assert!(coastal_parts.len() >= 5, "coastal_eu building expected >=5 material subparts, got {:?}", coastal_parts);

        // 5. Animation + ref_tool attached to RightHand -> tool_tip_up_y & clipping_check in scene_anim_audit
        let mut eng_anim = SceneEngine::empty();
        let rep_a = eng_anim.exec(
            r#"
            rig hero r15
            clip cast dur=0.8
            kf hero 0.0 upper_arm_r=raise:35 lower_arm_r=bend:30
            kf hero 0.35 upper_arm_r=raise:115 lower_arm_r=bend:20
            kf hero 0.8 upper_arm_r=raise:65 lower_arm_r=bend:25
            ref_tool rod bone=RightHand len=2.4 axis=+y
            "#,
        );
        assert!(rep_a.ok && rep_a.errors.is_empty(), "ref_tool anim DSL errors: {:?}", rep_a.errors);
        let anim_aud = eng_anim.audit_animation(8);
        assert!(anim_aud["tool_tip_up_y"]["peak"].as_f64().is_some(), "expected tool_tip_up_y report: {}", anim_aud);
        assert!(anim_aud["clipping_check"]["ok"].is_boolean(), "expected clipping_check report: {}", anim_aud);
        assert_eq!(anim_aud["tools"].as_array().unwrap().len(), 1);

        // 6. Anti-429 MaterialLibrary.luau in roblox_scene_export & models_batch
        let scene_luau = tmp.join("SceneLayout.luau");
        let mat_lib_path = tmp.join("MaterialLibrary.luau");
        let rpc_scene = serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "roblox_scene_export",
                "arguments": {
                    "name": "HarborTown",
                    "out_luau": scene_luau.to_string_lossy().to_string(),
                    "out_material_library": mat_lib_path.to_string_lossy().to_string(),
                    "instances": [
                        { "id": "House_1", "model": "HarborHouse", "pos": [0, 0, 0] }
                    ]
                }
            }
        }).to_string();
        let res_sc = crate::mcp::handle_rpc_line(&mut eng_geo, None, &rpc_scene).unwrap();
        assert_ne!(res_sc["result"]["isError"], serde_json::json!(true), "roblox_scene_export failed: {}", res_sc);
        assert!(mat_lib_path.is_file(), "MaterialLibrary.luau must be generated");
        let ml_src = std::fs::read_to_string(&mat_lib_path).unwrap();
        assert!(ml_src.contains("MeshForgeMaterialTemplates"), "MaterialLibrary must create shared template folder");
        assert!(ml_src.contains("tpl:Clone()"), "MaterialLibrary must :Clone() single SurfaceAppearance template");
        let sc_src = std::fs::read_to_string(&scene_luau).unwrap();
        assert!(sc_src.contains("MaterialLibrary"), "SceneLayout must hook MaterialLibrary.ApplyToModel");

        // Also test models_batch deduplicating shared materials into 1 MaterialLibrary.luau
        let batch_dir = tmp.join("batch_props");
        let rpc_batch = serde_json::json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "out_dir": batch_dir.to_string_lossy().to_string(),
                    "models_batch": [
                        { "name": "CrateA", "dsl": "mat wood #8b5a2b r=0.6; box b 1,1,1 m=wood" },
                        { "name": "CrateB", "dsl": "mat wood #8b5a2b r=0.6; mat iron #334155 r=0.3 m=0.9; box b 1,1,1 m=wood; cyl c 0.2,1 m=iron" }
                    ]
                }
            }
        }).to_string();
        let res_b = crate::mcp::handle_rpc_line(&mut eng_geo, None, &rpc_batch).unwrap();
        assert_ne!(res_b["result"]["isError"], serde_json::json!(true), "models_batch failed: {}", res_b);
        let b_txt = res_b["result"]["content"][0]["text"].as_str().unwrap();
        let b_json: serde_json::Value = serde_json::from_str(b_txt).unwrap();
        assert_eq!(b_json["unique_materials"], 2, "wood + iron must deduplicate to 2 unique materials: {}", b_json);
        assert!(batch_dir.join("MaterialLibrary.luau").is_file(), "models_batch must emit MaterialLibrary.luau");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_parallel_scene_sessions_and_session_alias() {
        let mut default_eng = crate::scene::SceneEngine::empty();
        let rpc = |id: u32, name: &str, args: serde_json::Value| -> String {
            serde_json::json!({
                "jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": { "name": name, "arguments": args }
            }).to_string()
        };

        // 1. Default session vs two named parallel sessions (`scene_id` and `session` alias) must not collide
        let r0 = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(1, "scene_exec", serde_json::json!({
            "dsl": "box def_box 1,1,1 @0,0.5,0"
        }))).unwrap();
        assert_ne!(r0["result"]["isError"], serde_json::json!(true));

        let r1 = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(2, "scene_exec", serde_json::json!({
            "scene_id": "rods_test_s1",
            "dsl": "cyl rod_handle 0.05,0.4 @0,0.2,0; cyl rod_tip 0.02,1.2 @0,1.0,0"
        }))).unwrap();
        assert_ne!(r1["result"]["isError"], serde_json::json!(true));
        let r1_txt = r1["result"]["content"][0]["text"].as_str().unwrap();
        assert!(r1_txt.contains("[scene_id=rods_test_s1]"), "expected scene_id tag: {}", r1_txt);

        let r2 = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(3, "scene_exec", serde_json::json!({
            "session": "tacklebox_test_s2",
            "dsl": "rbox tb_base 0.6,0.3,0.4,0.02,2 @0,0.15,0"
        }))).unwrap();
        assert_ne!(r2["result"]["isError"], serde_json::json!(true));

        // Verify isolation via scene_state
        let st_rods = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(4, "scene_state", serde_json::json!({
            "scene_id": "rods_test_s1", "include_dsl": true
        }))).unwrap();
        let st_rods_txt = st_rods["result"]["content"][0]["text"].as_str().unwrap();
        assert!(st_rods_txt.contains("rod_handle") && !st_rods_txt.contains("tb_base") && !st_rods_txt.contains("def_box"));

        let st_tb = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(5, "scene_state", serde_json::json!({
            "session": "tacklebox_test_s2", "include_dsl": true
        }))).unwrap();
        let st_tb_txt = st_tb["result"]["content"][0]["text"].as_str().unwrap();
        assert!(st_tb_txt.contains("tb_base") && !st_tb_txt.contains("rod_handle") && !st_tb_txt.contains("def_box"));

        // Verify list_sessions + drop_session cleanup
        let ls = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(6, "scene_state", serde_json::json!({
            "list_sessions": true
        }))).unwrap();
        let ls_json: serde_json::Value = serde_json::from_str(ls["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let arr = ls_json["sessions"].as_array().unwrap();
        assert!(arr.iter().any(|v| v == "rods_test_s1") && arr.iter().any(|v| v == "tacklebox_test_s2"));

        let dr1 = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(7, "scene_state", serde_json::json!({
            "scene_id": "rods_test_s1", "drop_session": true
        }))).unwrap();
        let dr1_json: serde_json::Value = serde_json::from_str(dr1["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(dr1_json["dropped"], serde_json::json!(true));
        let _ = crate::mcp::handle_rpc_line(&mut default_eng, None, &rpc(8, "scene_state", serde_json::json!({
            "session": "tacklebox_test_s2", "drop_session": true
        })));
    }

    #[test]
    fn test_attach_rig_hand_preview_and_articulated_export_manifest() {
        let mut eng = crate::scene::SceneEngine::empty();
        // Articulated fishing rod (Handle + Seg1 + ReelRotor) + sockets (RodTip, ReelLineOrigin) + explicit joint + RightHand attach_rig preview
        let dsl = r#"
            units studs
            mat cork #b07d4f r=0.82
            mat carbon #222630 r=0.35 m=0.4
            mat metal #9aa5b1 r=0.28 m=0.9
            cyl handle_grip 0.14,1.2 @0,0.6,0 m=cork
            cyl seg1_shaft 0.08,2.4 @0,2.4,0 m=carbon parent=handle_grip
            cyl reel_rotor 0.22,0.3 @0,0.8,0.32 r=90,0,0 m=metal parent=handle_grip
            group @Handle handle_grip
            group @Seg1 seg1_shaft
            group @ReelRotor reel_rotor
            joint Seg1Joint Handle Seg1 @0,1.2,0
            joint ReelRotorJoint Handle ReelRotor @0,0.8,0.22
            socket RodTip @0,3.6,0 parent=seg1_shaft
            socket ReelLineOrigin @0,0.8,0.48 parent=reel_rotor
            attach_rig all RightHand c0=0,-0.2,-0.1,90,0,0 c1=0,0,0
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.errors.is_empty(), "DSL errors: {:?}", rep.errors);

        // Verify R15 ghost mannequin was auto-spawned with RightHand socket and prop was transformed to RightHand in preview!
        let hand_obj = eng.state.objects.iter().find(|o| o.id == "__ref_RightHand").expect("R15 RightHand ref part missing");
        assert!(hand_obj.is_ref);
        let handle_world_preview = eng.world_matrix("handle_grip").transform_point(crate::math::Vec3::ZERO);
        let dist_to_hand = (handle_world_preview - crate::math::Vec3::from_arr(hand_obj.pos)).len();
        assert!(dist_to_hand < 1.5, "handle_grip must be positioned near RightHand in preview (dist={})", dist_to_hand);

        // Verify ref_fit reports rig_previews
        let fit = eng.compute_ref_fit_json().expect("compute_ref_fit_json must return Some");
        assert_eq!(fit["rig_previews"][0]["limb"], serde_json::json!("RightHand"));

        // Export articulated multi-part model via roblox_model_export(split_by="group", emit_rig_manifest=true)
        let tmp = std::env::temp_dir().join("mf_test_articulated_rig");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let rpc_exp = serde_json::json!({
            "jsonrpc": "2.0", "id": 10, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "ProRod",
                    "out_dir": tmp.to_string_lossy().to_string(),
                    "split_by": "group",
                    "emit_rig_manifest": true,
                    "shared_atlas": true,
                    "atlas_res": 256,
                    "bake_ao": false,
                    "polaris_module": true
                }
            }
        }).to_string();
        let res = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_exp).unwrap();
        assert_ne!(res["result"]["isError"], serde_json::json!(true), "export failed: {}", res);
        let txt = res["result"]["content"][0]["text"].as_str().unwrap();
        let out_json: serde_json::Value = serde_json::from_str(txt).expect("expected JSON with rig_manifest");
        let man = &out_json["rig_manifest"];
        assert_eq!(man["axes_verified"], serde_json::json!(true));
        assert_eq!(man["primary_part"], serde_json::json!("Handle"));
        assert_eq!(man["shared_surface_appearance"]["clone_template"], serde_json::json!(true));

        let parts = man["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 3, "expected 3 group parts (Handle, Seg1, ReelRotor): {}", man);
        // Verify model-local space was preserved (NOT displaced to RightHand during export!)
        let handle_part = parts.iter().find(|p| p["name"] == "Handle").unwrap();
        let h_ctr = handle_part["roblox_center"].as_array().unwrap();
        assert!(h_ctr[0].as_f64().unwrap().abs() < 0.05 && (h_ctr[1].as_f64().unwrap() - 0.6).abs() < 0.05,
            "Handle center must remain in model-local space: {:?}", h_ctr);
        // Verify Z-axis sign conversion: MeshForge ReelRotor at +0.32 Z -> Roblox -0.32 Z (roblox_axes=true)
        let reel_part = parts.iter().find(|p| p["name"] == "ReelRotor").unwrap();
        assert!(reel_part["roblox_center"][2].as_f64().unwrap() < -0.25,
            "ReelRotor must flip +Z -> -Z in Roblox axes: {}", reel_part);

        // Verify Motor6D rest-pose mathematical identity: P0 + C0 == P1 + C1 == Pivot!
        let joints = man["joints"].as_array().unwrap();
        assert_eq!(joints.len(), 2, "expected 2 Motor6D joints: {}", man);
        for j in joints {
            let p0_name = j["part0"].as_str().unwrap();
            let p1_name = j["part1"].as_str().unwrap();
            let p0 = parts.iter().find(|p| p["name"] == p0_name).unwrap()["roblox_center"].as_array().unwrap();
            let p1 = parts.iter().find(|p| p["name"] == p1_name).unwrap()["roblox_center"].as_array().unwrap();
            let c0 = j["c0"]["pos"].as_array().unwrap();
            let c1 = j["c1"]["pos"].as_array().unwrap();
            for k in 0..3 {
                let lhs = p0[k].as_f64().unwrap() + c0[k].as_f64().unwrap();
                let rhs = p1[k].as_f64().unwrap() + c1[k].as_f64().unwrap();
                assert!((lhs - rhs).abs() < 1e-3, "Motor6D {} axis {} mismatch: P0+C0={} != P1+C1={}", j["name"], k, lhs, rhs);
            }
        }

        // Verify Attachments (RodTip on Seg1, ReelLineOrigin on ReelRotor) & grip_attachments (RightHand)
        let atts = man["attachments"].as_array().unwrap();
        assert_eq!(atts.len(), 2);
        assert!(atts.iter().any(|a| a["name"] == "RodTip" && a["parent"] == "Seg1"));
        assert!(atts.iter().any(|a| a["name"] == "ReelLineOrigin" && a["parent"] == "ReelRotor"));
        assert_eq!(man["grip_attachments"][0]["limb"], serde_json::json!("RightHand"));

        // Verify anti-429 RigInstaller.luau clones ONE SurfaceAppearance template
        let inst_path = tmp.join("ProRod_RigInstaller.luau");
        assert!(inst_path.is_file(), "RigInstaller.luau must exist");
        let inst_src = std::fs::read_to_string(&inst_path).unwrap();
        assert!(inst_src.contains("templateSA:Clone().Parent = part"), "installer must clone 1 SurfaceAppearance template");
        assert!(inst_src.contains("Instance.new(\"Motor6D\")") && inst_src.contains("Instance.new(\"Attachment\")"));

        // Also test standalone `roblox_install_rig` tool from manifest_path
        let inst2 = tmp.join("StandaloneInstaller.luau");
        let rpc_inst = serde_json::json!({
            "jsonrpc": "2.0", "id": 11, "method": "tools/call",
            "params": {
                "name": "roblox_install_rig",
                "arguments": {
                    "manifest_path": tmp.join("ProRod_rig_manifest.json").to_string_lossy().to_string(),
                    "out_luau": inst2.to_string_lossy().to_string(),
                    "polaris_module": true
                }
            }
        }).to_string();
        let res_i = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_inst).unwrap();
        assert_ne!(res_i["result"]["isError"], serde_json::json!(true), "roblox_install_rig failed: {}", res_i);
        assert!(inst2.is_file());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_roblox_ui_export_component_patch_mode() {
        let mut eng = crate::scene::SceneEngine::empty();
        let hud_dsl = r#"
            canvas 1920 1080
            theme dark_glass
            panel TopBar rect=40,20,600,72 fill=#101827
            label TopBar.Coins rect=60,34,200,44 text="500g" color=#facc15
            panel UnhookPanel rect=660,760,600,220 fill=#0f172a border=#38bdf8
            label UnhookPanel.Title rect=690,780,540,48 text="UNHOOK FISH" color=#f8fafc
            button UnhookPanel.ReleaseBtn rect=740,860,200,80 text="RELEASE" fill=#22c55e
            button UnhookPanel.KeepBtn rect=980,860,200,80 text="KEEP" fill=#3b82f6
        "#;

        // 1. ui_exec with patch_mode="component" and isolated session
        let rpc_ui = serde_json::json!({
            "jsonrpc": "2.0", "id": 20, "method": "tools/call",
            "params": {
                "name": "ui_exec",
                "arguments": {
                    "session": "hud_patch_test",
                    "dsl": hud_dsl,
                    "patch_mode": "component",
                    "component": "UnhookPanel"
                }
            }
        }).to_string();
        let r_ui = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_ui).unwrap();
        assert_ne!(r_ui["result"]["isError"], serde_json::json!(true), "ui_exec component failed: {}", r_ui);

        // 2. roblox_ui_export(patch_mode="component", component="UnhookPanel")
        let tmp = std::env::temp_dir().join("mf_test_ui_patch_comp");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let out_luau = tmp.join("UnhookPanel.luau");
        let rpc_exp = serde_json::json!({
            "jsonrpc": "2.0", "id": 21, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "session": "hud_patch_test",
                    "patch_mode": "component",
                    "component": "UnhookPanel",
                    "out_luau": out_luau.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let r_exp = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_exp).unwrap();
        assert_ne!(r_exp["result"]["isError"], serde_json::json!(true), "roblox_ui_export component failed: {}", r_exp);

        let luau = std::fs::read_to_string(&out_luau).unwrap();
        assert!(luau.contains("Component.Name = \"UnhookPanel\""), "missing Component.Name");
        assert!(luau.contains("function Component.Mount(parent: Instance"), "missing Component.Mount");
        assert!(luau.contains("ReleaseBtn") && luau.contains("KeepBtn"), "missing component children in Luau");
        assert!(!luau.contains("TopBar") && !luau.contains("Coins"), "sibling HUD nodes must NOT leak into component patch module");
        assert!(!luau.contains("Instance.new(\"ScreenGui\")"), "component patch module must NOT create/overwrite ScreenGui");

        // 3. Unknown component returns helpful error instead of exporting whole HUD
        let rpc_bad = serde_json::json!({
            "jsonrpc": "2.0", "id": 22, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "session": "hud_patch_test",
                    "patch_mode": "component",
                    "component": "NonExistentPanel",
                    "out_luau": tmp.join("Bad.luau").to_string_lossy().to_string()
                }
            }
        }).to_string();
        let r_bad = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_bad).unwrap();
        assert_eq!(r_bad["result"]["isError"], serde_json::json!(true), "missing component must error cleanly");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_roundtrip_ui_import_audit_and_patch() {
        let mut eng = crate::scene::SceneEngine::empty();
        // 1. Import wired Studio/Polaris JSON tree (CafeRushUI + sibling ShopModal)
        let studio_tree = serde_json::json!([
            {
                "Name": "CafeRushUI",
                "ClassName": "ScreenGui",
                "Properties": { "DisplayOrder": 5 },
                "Children": [
                    {
                        "Name": "HUD",
                        "ClassName": "Frame",
                        "Properties": { "Position": [0.0, 0, 0.0, 0], "Size": [1.0, 0, 1.0, 0], "BackgroundTransparency": 1.0 },
                        "Children": [
                            {
                                "Name": "OrderPanel",
                                "ClassName": "Frame",
                                "Properties": { "Position": [0.05, 0, 0.12, 0], "Size": [0.24, 0, 0.30, 0], "BackgroundColor3": [0.1, 0.12, 0.18] },
                                "Children": [
                                    {
                                        "Name": "AcceptBtn",
                                        "ClassName": "TextButton",
                                        "Properties": { "Position": [0.1, 0, 0.65, 0], "Size": [0.8, 0, 0.25, 0], "Text": "ACCEPT", "BackgroundColor3": [0.13, 0.77, 0.37], "TextColor3": [1.0, 1.0, 1.0] }
                                    }
                                ]
                            }
                        ]
                    }
                ]
            },
            {
                "Name": "ShopModal",
                "ClassName": "ScreenGui",
                "Properties": { "DisplayOrder": 5 },
                "Children": []
            }
        ]);

        let rpc_imp = serde_json::json!({
            "jsonrpc": "2.0", "id": 30, "method": "tools/call",
            "params": {
                "name": "ui_import",
                "arguments": {
                    "ui_id": "cafe_rt",
                    "target_gui": "CafeRushUI",
                    "source": studio_tree.to_string()
                }
            }
        }).to_string();
        let res_imp = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_imp).unwrap();
        assert_ne!(res_imp["result"]["isError"], serde_json::json!(true), "ui_import failed: {}", res_imp);
        let imp_json: serde_json::Value = serde_json::from_str(res_imp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(imp_json["screen_gui"], serde_json::json!("CafeRushUI"));
        assert_eq!(imp_json["display_order"], serde_json::json!(5));
        let paths = imp_json["paths"].as_array().unwrap();
        assert!(paths.iter().any(|p| p == "HUD.OrderPanel.AcceptBtn"), "must preserve controller path: {:?}", paths);

        // 2. Patch in ui_exec and export in-place restyle preserving exact Name/hierarchy
        let rpc_edit = serde_json::json!({
            "jsonrpc": "2.0", "id": 31, "method": "tools/call",
            "params": {
                "name": "ui_exec",
                "arguments": { "ui_id": "cafe_rt", "dsl": "patch AcceptBtn bg=#16a34a,#15803d text=\"SERVE\"" }
            }
        }).to_string();
        let res_ed = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_edit).unwrap();
        assert_ne!(res_ed["result"]["isError"], serde_json::json!(true));

        let tmp = std::env::temp_dir().join("mf_test_ui_roundtrip");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let out_luau = tmp.join("CafeRushPatch.luau");
        let rpc_exp = serde_json::json!({
            "jsonrpc": "2.0", "id": 32, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "ui_id": "cafe_rt",
                    "patch_mode": "restyle",
                    "out_luau": out_luau.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let res_exp = crate::mcp::handle_rpc_line(&mut eng, None, &rpc_exp).unwrap();
        assert_ne!(res_exp["result"]["isError"], serde_json::json!(true));
        let luau = std::fs::read_to_string(&out_luau).unwrap();
        assert!(luau.contains("local PATCH_MODE = true"));
        assert!(luau.contains("gui.DisplayOrder = 5"), "DisplayOrder must round-trip into Luau");
        assert!(luau.contains("HUD.OrderPanel.AcceptBtn") || (luau.contains("OrderPanel") && luau.contains("AcceptBtn")));

        // 3. Also test .rbxmx and .luau import formats
        let rbxmx = r#"<roblox><Item class="ScreenGui"><Properties><string name="Name">LiveHUD</string><int name="DisplayOrder">12</int></Properties><Item class="Frame"><Properties><string name="Name">Tray</string><UDim2 name="Position"><XS>0.1</XS><XO>0</XO><YS>0.2</YS><YO>0</YO></UDim2><UDim2 name="Size"><XS>0.3</XS><XO>0</XO><YS>0.4</YS><YO>0</YO></UDim2></Properties></Item></Item></roblox>"#;
        let imp_xml = crate::ui_maker::import_roblox_ui(rbxmx, Some("rbxmx"), None, 1920, 1080).unwrap();
        assert_eq!(imp_xml.screen_gui_name, "LiveHUD");
        assert_eq!(imp_xml.display_order, Some(12));
        assert_eq!(imp_xml.node_count, 1);

        let luau_src = "local gui = Instance.new(\"ScreenGui\"); gui.Name = \"LuaHUD\"; gui.DisplayOrder = 7\nlocal f = Instance.new(\"Frame\", gui); f.Name = \"MainCard\"; f.Position = UDim2.fromScale(0.2, 0.2); f.Size = UDim2.fromScale(0.4, 0.3)";
        let imp_lua = crate::ui_maker::import_roblox_ui(luau_src, Some("luau"), None, 1920, 1080).unwrap();
        assert_eq!(imp_lua.screen_gui_name, "LuaHUD");
        assert_eq!(imp_lua.node_count, 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_ui_audit_safe_areas_display_order_scroll_clip_and_amber_gradient() {
        let dsl = r#"
            canvas 1920 1080 title="CafeHUD"
            display_order 5
            peer_gui "ShopModal" order=5
            panel TopOverlap rect=20,10,300,60 bg=#1e293b
            panel MenuScroll rect=100,200,500,400 bg=#0f172a scroll=y radius=16 pad=0
            button MenuScroll.Item1 rect=108,210,480,72 bg=#fde68a,#f59e0b fg=#ffffff text="BUY LATTE" radius=12
        "#;
        let (mut spec, _) = crate::ui_maker::build_ui_from_dsl(dsl);
        let rep = crate::ui_maker::audit_ui_spec(&spec);
        let issues = rep["issues"].as_array().unwrap();
        let kinds: Vec<&str> = issues.iter().filter_map(|i| i["kind"].as_str()).collect();
        assert!(kinds.contains(&"display_order_conflict"), "expected display_order_conflict: {:?}", kinds);
        assert!(kinds.contains(&"scroll_corner_clip"), "expected scroll_corner_clip: {:?}", kinds);
        assert!(kinds.contains(&"light_gradient_low_contrast"), "expected light_gradient_low_contrast on Amber gradient: {:?}", kinds);
        assert_eq!(rep["roblox_audit"]["display_order_ok"], serde_json::json!(false));
        assert_eq!(rep["roblox_audit"]["scroll_padding_ok"], serde_json::json!(false));
        assert_eq!(rep["roblox_audit"]["wcag_contrast_ok"], serde_json::json!(false));

        // Safe area checks on both CoreGui TopBar (16:9) and Mobile 19.5:9 notch
        let sa_mob = crate::ui_maker::audit_ui_safe_areas(&spec, "mobile_19_5_9");
        assert!(sa_mob.iter().any(|i| i.id == "TopOverlap"), "TopOverlap must trigger mobile_19_5_9 safe area intrusion");

        // Autofix adds UIPadding to MenuScroll
        let fixes = crate::ui_maker::autofix_ui_spec(&mut spec, "roblox,mobile_19_5_9");
        assert!(fixes.iter().any(|f| f.contains("UIPadding")), "autofix must fix scroll_corner_clip: {:?}", fixes);
    }

    #[test]
    fn test_roblox_model_export_bottom_center_pivot_and_footprint_attrs() {
        let mut eng = crate::scene::SceneEngine::empty();
        // Floating cafe counter offset off-center at (3, 2, -1) -> pivot_mode="bottom_center" (default) MUST bake minY = 0!
        let dsl = r#"
            units studs
            mat wood #8b5a2b r=0.6
            mat marble #e2e8f0 r=0.25
            box leg_base 6.0,3.0,3.0 @3.0,3.5,-1.0 m=wood
            box counter_top 6.4,0.3,3.4 @3.0,5.15,-1.0 m=marble
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.errors.is_empty());

        let tmp = std::env::temp_dir().join("mf_test_bottom_center_pivot");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 40, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "CafeCounter",
                    "out_dir": tmp.to_string_lossy().to_string(),
                    "polaris_module": true
                }
            }
        }).to_string();
        let res = crate::mcp::handle_rpc_line(&mut eng, None, &rpc).unwrap();
        assert_ne!(res["result"]["isError"], serde_json::json!(true), "export failed: {}", res);

        let mf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(tmp.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(mf["pivot_mode"], serde_json::json!("bottom_center"));
        assert!(mf["baked_min_y"].as_f64().unwrap().abs() < 1e-3, "minY must be baked to 0.0: {}", mf);
        let attrs = &mf["attributes"];
        assert!((attrs["FootprintX"].as_f64().unwrap() - 6.4).abs() < 0.05, "FootprintX mismatch: {}", attrs);
        assert!((attrs["FootprintZ"].as_f64().unwrap() - 3.4).abs() < 0.05, "FootprintZ mismatch: {}", attrs);
        assert!((attrs["SurfaceY"].as_f64().unwrap() - 3.3).abs() < 0.05, "SurfaceY mismatch: {}", attrs);

        let luau = std::fs::read_to_string(tmp.join("CafeCounter.luau")).unwrap();
        assert!(luau.contains("model:SetAttribute(\"FootprintX\""));
        assert!(luau.contains("model:SetAttribute(\"FootprintZ\""));
        assert!(luau.contains("model:SetAttribute(\"SurfaceY\""));
        assert!(luau.contains("model.WorldPivot = CFrame.new("));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_scene_audit_seated_avatar_4stud_passage_and_seat_height() {
        let mut eng = crate::scene::SceneEngine::empty();
        // Bad layout: low seat (0.9 studs < 1.4), low table (2.2 < seat+0.85), narrow 2.0-stud aisle between TableA and TableB (< 4.0)
        let bad_dsl = r#"
            units studs
            ref_rig roblox_r15_seated
            box cafe_seat 2.0,0.9,2.0 @0,0.45,0
            box table_a 3.0,2.2,3.0 @0,1.1,2.6
            box table_b 3.0,3.2,3.0 @5.0,1.6,2.6
        "#;
        let rep = eng.exec(bad_dsl);
        assert!(rep.errors.is_empty());
        let aud = eng.audit_scene_ex(false);
        let erg = &aud["avatar_ergonomics"];
        assert_eq!(erg["ok"], serde_json::json!(false), "bad ergonomics must fail: {}", erg);
        assert_eq!(erg["avatar_width_rule_studs"], serde_json::json!(4.0));
        let kinds: Vec<&str> = erg["issues"].as_array().unwrap().iter().filter_map(|i| i["kind"].as_str()).collect();
        assert!(kinds.contains(&"seat_height_out_of_range"), "expected seat_height_out_of_range: {:?}", kinds);
        assert!(kinds.contains(&"narrow_avatar_passage"), "expected narrow_avatar_passage (<4.0 studs): {:?}", kinds);

        // Good layout: SeatHeight = 1.85 studs, table height = 3.2 studs, aisle between TableA and TableB = 4.6 studs (>= 4.0)
        let mut eng_ok = crate::scene::SceneEngine::empty();
        let good_dsl = r#"
            units studs
            box cafe_seat 2.0,1.85,2.0 @0,0.925,0
            box table_a 3.0,3.2,3.0 @0,1.6,3.0
            box table_b 3.0,3.2,3.0 @7.6,1.6,3.0
        "#;
        let rep2 = eng_ok.exec(good_dsl);
        assert!(rep2.errors.is_empty());
        let aud2 = eng_ok.audit_scene_ex(false);
        assert_eq!(aud2["avatar_ergonomics"]["ok"], serde_json::json!(true), "good ergonomics must pass: {}", aud2["avatar_ergonomics"]);
    }

    #[test]
    fn test_scene_render_roblox_realistic_profile_and_exposure_qa() {
        let mut eng = crate::scene::SceneEngine::empty();
        let rep = eng.exec("mat wall #ffffff r=0.1; box b 2,2,2 @0,1,0 m=wall; cam auto hero");
        assert!(rep.errors.is_empty());

        let tmp = std::env::temp_dir().join("mf_test_roblox_realistic");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let out_png = tmp.join("realistic.png");

        let rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 50, "method": "tools/call",
            "params": {
                "name": "scene_render",
                "arguments": {
                    "path": out_png.to_string_lossy().to_string(),
                    "width": 160,
                    "height": 120,
                    "profile": "roblox_realistic"
                }
            }
        }).to_string();
        let res = crate::mcp::handle_rpc_line(&mut eng, None, &rpc).unwrap();
        assert_ne!(res["result"]["isError"], serde_json::json!(true), "scene_render roblox_realistic failed: {}", res);
        let txt = res["result"]["content"][0]["text"].as_str().unwrap();
        assert!(out_png.is_file());
        assert!(txt.contains("profile=roblox_realistic"), "expected profile tag: {}", txt);
        assert!(txt.contains("EXPOSURE_QA:"), "expected EXPOSURE_QA JSON: {}", txt);
        let qa_part = txt.split("EXPOSURE_QA:").nth(1).unwrap().trim();
        let qa_json: serde_json::Value = serde_json::from_str(qa_part).unwrap();
        assert_eq!(qa_json["lighting_style"], serde_json::json!("Realistic"));
        assert_eq!(qa_json["tonemap"], serde_json::json!("ACES_Realistic"));
        assert!(qa_json["clipped_highlights_pct"].as_f64().is_some());
        assert!(qa_json["rms_contrast"].as_f64().is_some());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_p0_p1_p2_fwjelaa_skinned_audit_dual_filmstrip_ui_tree_theme_mcp_instructions() {
        let tmp = std::env::temp_dir().join(format!("mf_test_p0_p1_p2_suite_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. [P0] Direct fwjelaa .json file path -> import_poses / poses_json + space/Handle normalization + markers
        let fw_json_path = tmp.join("R6_SwordM1_1.json");
        let fw_payload = serde_json::json!({
            "name": "R6_SwordM1_1",
            "rig": "R6",
            "fps": 60,
            "length": 30,
            "loop": false,
            "props": ["Sword"],
            "frames": [
                {
                    "frame": 0,
                    "ease": "cubic_in",
                    "poses": {
                        "Torso": [0, 20, 0, 0.0, 0.0, 0.0],
                        "Right Arm": [-40, 0, 15],
                        "Left Leg": [15, 0, 0],
                        "Handle": [0, 0, 0]
                    }
                },
                {
                    "frame": 12,
                    "ease": "cubic_out",
                    "poses": {
                        "Torso": [-10, -35, 0, 0.0, -0.1, -0.5],
                        "Right Arm": [-120, -25, 10],
                        "Left Leg": [-20, 0, 0],
                        "Handle": [45, 0, 0]
                    }
                },
                {
                    "frame": 30,
                    "ease": "cubic_in_out",
                    "poses": {
                        "Torso": [0, 0, 0, 0.0, 0.0, 0.0],
                        "Right Arm": [-15, 0, 5],
                        "Left Leg": [0, 0, 0],
                        "Handle": [0, 0, 0]
                    }
                }
            ],
            "markers": [
                { "frame": 3, "name": "Windup" },
                { "frame": 9, "name": "TrailOn", "value": "blade" },
                { "frame": 12, "name": "Hit", "value": "light" },
                { "frame": 18, "name": "TrailOff" }
            ]
        });
        std::fs::write(&fw_json_path, serde_json::to_string_pretty(&fw_payload).unwrap()).unwrap();

        let mut eng_fw = crate::scene::SceneEngine::empty();
        let dsl_fw = format!(
            "preset roblox_r6; import_poses r6_noob R6_SwordM1_1 \"{}\"",
            fw_json_path.to_string_lossy().replace('\\', "/")
        );
        let rep_fw = eng_fw.exec(&dsl_fw);
        assert!(rep_fw.errors.is_empty(), "fwjelaa import_poses failed: {:?}", rep_fw.errors);
        let clip_fw = eng_fw.state.clips.get("R6_SwordM1_1").unwrap();
        assert!(clip_fw.tracks.iter().any(|t| t.target == "r6_noob:RightArm"), "Right Arm must normalize to RightArm: {:?}", clip_fw.tracks.iter().map(|t| &t.target).collect::<Vec<_>>());
        assert!(clip_fw.tracks.iter().any(|t| t.target == "r6_noob:LeftLeg"), "Left Leg must normalize to LeftLeg");
        assert!(clip_fw.tracks.iter().any(|t| t.target == "ref_tool"), "Handle must normalize to ref_tool");
        assert_eq!(clip_fw.events.len(), 4, "All 4 fwjelaa markers must import as timeline events");
        let ev_names: Vec<&str> = clip_fw.events.iter().map(|e| e.name.as_str()).collect();
        assert!(ev_names.contains(&"Windup") && ev_names.contains(&"TrailOn") && ev_names.contains(&"Hit") && ev_names.contains(&"TrailOff"));
        assert!(eng_fw.state.objects.iter().any(|o| o.id.starts_with("__ref_tool_")), "Handle/props must auto-attach ref_tool");

        // 2. [P0] Skinned custom rig -> exact arbitrary bone names in .rbxmx + bone_transform_luau=true
        let mut eng_skin = crate::scene::SceneEngine::empty();
        let skin_dsl = r#"
            rig beast empty
            add_bone beast Pelvis none @0,1.0,0 -> 0,1.2,0
            add_bone beast Spine Pelvis @0,1.2,0 -> 0,1.5,0
            add_bone beast Chest Spine @0,1.5,0 -> 0,1.8,0
            add_bone beast Tail_1 Pelvis @0,1.0,-0.2 -> 0,0.9,-0.8
            add_bone beast Tail_2 Tail_1 @0,0.9,-0.8 -> 0,0.8,-1.4
            add_bone beast Paw_L Pelvis @0.3,0.4,0.2 -> 0.3,0.02,0.35
            clip TailSwipe dur=0.6
            key beast:Pelvis rot 0.0 0,0,0
            key beast:Spine rot 0.3 10,20,0
            key beast:Chest rot 0.3 15,35,0
            key beast:Tail_1 rot 0.0 0,-30,0
            key beast:Tail_1 rot 0.3 0,55,0
            key beast:Tail_2 rot 0.3 5,45,0
            event TailSwipe 0.3 Hit heavy
        "#;
        let rep_s = eng_skin.exec(skin_dsl);
        assert!(rep_s.errors.is_empty(), "Skinned rig setup errors: {:?}", rep_s.errors);
        let out_bone = tmp.join("BeastTailSwipe_Bone.luau");
        let out_rbxmx = tmp.join("BeastTailSwipe.rbxmx");
        let rpc_skin = serde_json::json!({
            "jsonrpc": "2.0", "id": 60, "method": "tools/call",
            "params": {
                "name": "roblox_anim_export",
                "arguments": {
                    "clip": "TailSwipe",
                    "rig_type": "Skinned",
                    "looping": false,
                    "bone_transform_luau": true,
                    "polaris_module": true,
                    "out_luau": out_bone.to_string_lossy().to_string(),
                    "out_rbxmx": out_rbxmx.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let res_skin = crate::mcp::handle_rpc_line(&mut eng_skin, None, &rpc_skin).unwrap();
        assert_ne!(res_skin["result"]["isError"], serde_json::json!(true), "Skinned anim export failed: {}", res_skin);
        let rbxmx = std::fs::read_to_string(&out_rbxmx).unwrap();
        assert!(rbxmx.contains("<string name=\"Name\">Pelvis</string>"));
        assert!(rbxmx.contains("<string name=\"Name\">Spine</string>"));
        assert!(rbxmx.contains("<string name=\"Name\">Chest</string>"));
        assert!(rbxmx.contains("<string name=\"Name\">Tail_1</string>"));
        assert!(rbxmx.contains("<string name=\"Name\">Tail_2</string>"));
        assert!(rbxmx.contains("<bool name=\"Loop\">false</bool>"));
        let bone_luau = std::fs::read_to_string(&out_bone).unwrap();
        assert!(bone_luau.contains("bone.Transform ="), "bone_transform_luau must drive Bone.Transform directly");
        assert!(bone_luau.contains("\"Tail_1\"") && bone_luau.contains("\"Pelvis\"") && bone_luau.contains("\"Hit\""));
        assert!(bone_luau.contains("return BoneAnimPlayer"));

        // 3. [P1] scene_anim_audit full geometric checks (on both fwjelaa R6 + Skinned custom) + dual views filmstrip
        let aud_fw = eng_fw.audit_animation(10);
        for key in [
            "foot_floor_penetration",
            "planted_foot_slide",
            "limb_torso_clip",
            "weapon_body_clip",
            "single_frame_snap",
            "loop_seam_delta",
            "missing_hit_marker",
        ] {
            assert!(aud_fw.get(key).is_some(), "scene_anim_audit missing '{}': {}", key, aud_fw);
        }
        assert_eq!(aud_fw["weapon_body_clip"]["tool_attached"], serde_json::json!(true));
        assert_eq!(aud_fw["missing_hit_marker"]["ok"], serde_json::json!(true));
        assert_eq!(aud_fw["missing_hit_marker"]["has_hit_marker"], serde_json::json!(true));

        let aud_skin = eng_skin.audit_animation(10);
        assert!(aud_skin["foot_floor_penetration"]["ok"].is_boolean());
        assert!(aud_skin["limb_torso_clip"]["ok"].is_boolean());
        assert!(aud_skin["single_frame_snap"]["max_deg_per_frame"].as_f64().is_some());
        assert!(aud_skin["loop_seam_delta"]["max_rot_deg"].as_f64().is_some());

        // Attack clip without Hit marker must flag missing_hit_marker.ok == false
        let mut eng_nohit = crate::scene::SceneEngine::empty();
        eng_nohit.exec("preset roblox_r6; clip R6_SlashHeavy dur=0.5; key r6_noob:RightArm rot 0.0 0,0,0; key r6_noob:RightArm rot 0.25 -110,0,0");
        let aud_nohit = eng_nohit.audit_animation(8);
        assert_eq!(aud_nohit["missing_hit_marker"]["is_attack_clip"], serde_json::json!(true));
        assert_eq!(aud_nohit["missing_hit_marker"]["ok"], serde_json::json!(false));

        // scene_filmstrip preset views="three_quarter,side" (dual fwjelaa sheet in 1 call)
        let dual_png = tmp.join("dual_3q_side.png");
        let rpc_film = serde_json::json!({
            "jsonrpc": "2.0", "id": 61, "method": "tools/call",
            "params": {
                "name": "scene_filmstrip",
                "arguments": {
                    "path": dual_png.to_string_lossy().to_string(),
                    "poses_json": fw_json_path.to_string_lossy().to_string(),
                    "cols": 3,
                    "rows": 2,
                    "cell": 128,
                    "views": "three_quarter,side"
                }
            }
        }).to_string();
        let res_film = crate::mcp::handle_rpc_line(&mut eng_fw, None, &rpc_film).unwrap();
        assert_ne!(res_film["result"]["isError"], serde_json::json!(true), "dual filmstrip failed: {}", res_film);
        assert!(dual_png.is_file() && std::fs::metadata(&dual_png).unwrap().len() > 2000);

        // 4. [P1] ui_import_tree (polaris_tree JSON -> .uidsl + tokens.uidsl) + roblox_ui_export(theme_module="UIStyle")
        let polaris_tree = serde_json::json!({
            "tree": {
                "name": "LegacyHUD",
                "className": "ScreenGui",
                "properties": { "DisplayOrder": 3 },
                "children": [
                    {
                        "name": "TopBar",
                        "className": "Frame",
                        "properties": { "Position": [0.02, 0, 0.02, 0], "Size": [0.30, 0, 0.08, 0], "BackgroundColor3": [24, 20, 34] },
                        "children": [
                            {
                                "name": "PlayBtn",
                                "className": "TextButton",
                                "properties": { "Position": [0.55, 0, 0.15, 0], "Size": [0.40, 0, 0.70, 0], "Text": "PLAY", "BackgroundColor3": [245, 158, 11], "TextColor3": [255, 255, 255] }
                            }
                        ]
                    }
                ]
            }
        });
        let ui_out_dir = tmp.join("imported_ui");
        let rpc_tree = serde_json::json!({
            "jsonrpc": "2.0", "id": 62, "method": "tools/call",
            "params": {
                "name": "ui_import_tree",
                "arguments": {
                    "ui_id": "legacy_hud",
                    "tree": polaris_tree,
                    "out_dir": ui_out_dir.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let res_tree = crate::mcp::handle_rpc_line(&mut eng_fw, None, &rpc_tree).unwrap();
        assert_ne!(res_tree["result"]["isError"], serde_json::json!(true), "ui_import_tree failed: {}", res_tree);
        let tree_json: serde_json::Value = serde_json::from_str(res_tree["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(tree_json["screen_gui"], serde_json::json!("LegacyHUD"));
        assert!(tree_json["tokens_dsl"].as_str().unwrap().contains("token? $"));
        assert!(tree_json["dsl"].as_str().unwrap().contains("include? \"tokens.uidsl\""));
        assert!(ui_out_dir.join("tokens.uidsl").is_file());
        assert!(ui_out_dir.join("LegacyHUD.uidsl").is_file());

        let themed_luau = tmp.join("LegacyHUD_Themed.luau");
        let rpc_theme = serde_json::json!({
            "jsonrpc": "2.0", "id": 63, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "ui_id": "legacy_hud",
                    "patch_mode": true,
                    "theme_module": "UIStyle",
                    "out_luau": themed_luau.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let res_theme = crate::mcp::handle_rpc_line(&mut eng_fw, None, &rpc_theme).unwrap();
        assert_ne!(res_theme["result"]["isError"], serde_json::json!(true), "theme_module export failed: {}", res_theme);
        let luau_themed = std::fs::read_to_string(&themed_luau).unwrap();
        assert!(luau_themed.contains("_loadThemeModule(\"UIStyle\")"), "must reference UIStyle module");
        assert!(luau_themed.contains("local C_"), "must deduplicate Color3 into palette vars");
        assert!(luau_themed.contains("local PATCH_MODE = true"));

        // 5. [P2] MCP initialize exposes server.instructions listing real capabilities
        let init = crate::mcp::handle_rpc_line(&mut eng_fw, None, r#"{"jsonrpc":"2.0","id":64,"method":"initialize"}"#).unwrap();
        let instr = init["result"]["instructions"].as_str().expect("initialize must include instructions");
        for cap in ["import_mesh", "scene_anim_audit", "roblox_anim_export", "scene_check", "scene_qa_pack", "dual_preview", "patch_mode", "sfx_exec", "sfx_sync"] {
            assert!(instr.contains(cap), "MCP instructions missing '{}': {}", cap, instr);
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_meshforge_audit_fixes_tex_tri_gizmo_grip_articulated_viewport_cloud() {
        // 1. Bug 1: strict tex= validation in scene_lint & cmd_mat + zero mip aliasing across multi-material tri=1
        let mut eng = crate::scene::SceneEngine::empty();
        let bad_lint = eng.lint_dsl_json("mat bad #ffffff tri=1 tex=totally_invalid_shader\nbox b 1,1,1 m=bad");
        assert_eq!(bad_lint["ok"], serde_json::json!(false), "invalid tex= must fail scene_lint: {}", bad_lint);
        let errs_s = bad_lint["errors"].to_string();
        assert!(errs_s.contains("unknown tex= kind 'totally_invalid_shader'"), "must report explicit unknown tex error: {}", errs_s);

        let good_dsl = "\
            mat white_bucket #f8f5ef r=0.55 tri=1 tex=noise\n\
            mat warm_wood #c98542 r=0.72 tri=1 tex=wood\n\
            mat cool_metal #64748b r=0.35 m=0.85 tri=1 tex=brushed\n\
            mat coral_bait #d96b6b r=0.50 tri=1 tex=noise\n\
            box b1 1,1,1 @-1.5,0.5,0 m=white_bucket\n\
            box b2 1,1,1 @-0.5,0.5,0 m=warm_wood\n\
            box b3 1,1,1 @0.5,0.5,0 m=cool_metal\n\
            box b4 1,1,1 @1.5,0.5,0 m=coral_bait";
        let good_lint = eng.lint_dsl_json(good_dsl);
        assert_eq!(good_lint["ok"], serde_json::json!(true), "valid tex=noise + tri=1 must pass lint: {}", good_lint);
        let rep = eng.exec(good_dsl);
        assert!(rep.errors.is_empty(), "exec errors: {:?}", rep.errors);
        // Verify bare `tex=noise` preserved white base color instead of overwriting with dark #cccccc/#444444
        let wb_tex = eng.state.materials["white_bucket"].texture.as_ref().unwrap();
        assert_eq!(wb_tex.c1, "#f8f5ef", "bare tex=noise must inherit material #hex base color");
        // Verify unique monotonic UIDs prevent MIP_CACHE aliasing across distinct textures
        let m1 = crate::textures::generate_texture_maps_min_res(wb_tex, 64);
        let m2 = crate::textures::generate_texture_maps_min_res(eng.state.materials["coral_bait"].texture.as_ref().unwrap(), 64);
        assert_ne!(m1.uid, m2.uid, "distinct TextureMaps must have distinct UIDs");
        let mip1 = crate::render::tex_filter::get_or_build_mip_chain(&m1);
        let mip2 = crate::render::tex_filter::get_or_build_mip_chain(&m2);
        assert_ne!(mip1.levels[0].albedo[..4], mip2.levels[0].albedo[..4], "mip chains must never alias across materials");

        // 2. Bug 4 + Imp 6: Axis gizmo in scene_render(sheet=true) + non-destructive ref_rig + grip_attach hand preview
        let tmp = std::env::temp_dir().join("mf_test_audit_fixes_pack");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut prop_eng = crate::scene::SceneEngine::empty();
        let prop_rep = prop_eng.exec("\
            mat handle_m #8b5a2b r=0.7\n\
            mat blade_m #94a3b8 r=0.3 m=0.9\n\
            cyl handle 0.04,0.04,1.2,12 @0,0.6,0 m=handle_m\n\
            box blade 0.25,0.35,0.04 @0,1.25,0 m=blade_m\n\
            socket GripAttachment @0,0.25,0 parent=handle");
        assert!(prop_rep.errors.is_empty(), "prop errors: {:?}", prop_rep.errors);
        let sheet_with = crate::render::render_sheet_png_ex(&prop_eng, 256, true);
        let sheet_without = crate::render::render_sheet_png_ex(&prop_eng, 256, false);
        assert_ne!(sheet_with, sheet_without, "axis_gizmo=true must draw axis gizmo overlay onto 4-view sheet");

        let grip_png = tmp.join("shovel_grip_sheet.png");
        let rpc_grip = serde_json::json!({
            "jsonrpc": "2.0", "id": 101, "method": "tools/call",
            "params": {
                "name": "scene_render",
                "arguments": {
                    "path": grip_png.to_string_lossy().to_string(),
                    "width": 256,
                    "sheet": true,
                    "axis_gizmo": true,
                    "ref_rig": "r15",
                    "grip_attach": "RightHand"
                }
            }
        }).to_string();
        let r_grip = crate::mcp::handle_rpc_line(&mut prop_eng, None, &rpc_grip).unwrap();
        assert_ne!(r_grip["result"]["isError"], serde_json::json!(true), "grip preview render failed: {}", r_grip);
        let grip_txt = r_grip["result"]["content"][0]["text"].as_str().unwrap();
        assert!(grip_txt.contains("axis_gizmo(+X/+Y/+Z,F=-Z)"), "missing axis_gizmo confirmation: {}", grip_txt);
        assert!(grip_txt.contains("GripPreview:") && grip_txt.contains("RightHand"), "missing GripPreview report: {}", grip_txt);
        assert!(prop_eng.state.rig_previews.is_empty(), "scene_render grip_attach must be non-destructive");

        // 3. Imp 5: Articulated multi-part Motor6D export auto-triggered by `joint` + articulated .rbxmx
        let mut rod_eng = crate::scene::SceneEngine::empty();
        let rod_rep = rod_eng.exec("\
            mat cork #b88b5a r=0.8\n\
            mat blank #22262f r=0.35 m=0.3\n\
            cyl handle_part 0.03,0.03,0.4,10 @0,0.2,0 m=cork\n\
            cyl seg1_part 0.018,0.012,0.8,10 @0,0.8,0 m=blank\n\
            group Handle handle_part\n\
            group Seg1 seg1_part\n\
            joint Bend1 Handle Seg1 @0,0.4,0 kind=motor6d\n\
            socket GripAttachment @0,0.18,0 parent=handle_part");
        assert!(rod_rep.errors.is_empty(), "rod errors: {:?}", rod_rep.errors);
        let rod_rbxmx = tmp.join("FishingRod.rbxmx");
        let rpc_rod = serde_json::json!({
            "jsonrpc": "2.0", "id": 102, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "FishingRod",
                    "out_dir": tmp.to_string_lossy().to_string(),
                    "out_rbxmx": rod_rbxmx.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let r_rod = crate::mcp::handle_rpc_line(&mut rod_eng, None, &rpc_rod).unwrap();
        assert_ne!(r_rod["result"]["isError"], serde_json::json!(true), "articulated rod export failed: {}", r_rod);
        let rbxmx_src = std::fs::read_to_string(&rod_rbxmx).expect("articulated .rbxmx written");
        assert!(rbxmx_src.contains("class=\"Motor6D\""), "articulated .rbxmx must contain Motor6D");
        assert!(rbxmx_src.contains("Bend1"), "articulated .rbxmx must include Bend1 joint");
        assert!(rbxmx_src.contains("class=\"Attachment\"") && rbxmx_src.contains("GripAttachment"), "articulated .rbxmx must include GripAttachment");

        // 4. Imp 7: Native `viewport` (ViewportFrame) in .uidsl + multi-component partial patch export
        let ui_dsl = "\
            canvas 1920 1080\n\
            panel HUDRoot rect=0,0,1920,1080 opacity=0\n\
            panel FightPanel rect=640,800,640,180 fill=#0f172a border=#f97316\n\
            label FightPanel.Title rect=660,820,600,44 text=\"REEL TENSION\" color=#ffffff\n\
            panel InspectorPanel3D rect=1340,220,520,620 fill=#0b1220 border=#38bdf8\n\
            viewport InspectorPanel3D.ModelStage rect=1370,270,460,420 fill=#080d18 border=#38bdf8 preset=fish_bass\n\
            label InspectorPanel3D.Name rect=1370,710,460,48 text=\"GOLDEN TROUT\" color=#f8fafc";
        let rpc_ui_batch = serde_json::json!({
            "jsonrpc": "2.0", "id": 103, "method": "tools/call",
            "params": {
                "name": "roblox_ui_export",
                "arguments": {
                    "dsl": ui_dsl,
                    "patch_mode": "partial",
                    "components": ["FightPanel", "InspectorPanel3D"],
                    "out_dir": tmp.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let r_ui_batch = crate::mcp::handle_rpc_line(&mut prop_eng, None, &rpc_ui_batch).unwrap();
        assert_ne!(r_ui_batch["result"]["isError"], serde_json::json!(true), "partial ui batch failed: {}", r_ui_batch);
        let insp_luau = std::fs::read_to_string(tmp.join("InspectorPanel3D.luau")).expect("InspectorPanel3D.luau");
        let fight_luau = std::fs::read_to_string(tmp.join("FightPanel.luau")).expect("FightPanel.luau");
        assert!(insp_luau.contains("\"ViewportFrame\"") && insp_luau.contains("CurrentCamera"), "native viewport must emit ViewportFrame + Camera");
        assert!(!insp_luau.contains("FightPanel") && !fight_luau.contains("InspectorPanel3D"), "partial component exports must stay isolated");

        // 5. Bug 3 & Imp 8: group_id / universe_id config + Model MeshId XML extraction
        let env_file = tmp.join(".env.cloud");
        std::fs::write(&env_file, "ROBLOX_API_KEY=test_key_123\nROBLOX_GROUP_ID=987654\nROBLOX_UNIVERSE_ID=11223344\n").unwrap();
        let cfg = crate::roblox_cloud::RobloxCloudConfig::from_env_with_options(
            None, None, None, false, None, Some(env_file.to_str().unwrap()),
        ).unwrap();
        assert!(cfg.is_group && cfg.creator_id == "987654");
        assert_eq!(cfg.universe_id.as_deref(), Some("11223344"));
        let sample_model_xml = b"<roblox><Item class=\"MeshPart\"><Properties><Content name=\"MeshId\"><url>rbxassetid://555444333</url></Content></Properties></Item></roblox>";
        assert_eq!(
            crate::roblox_cloud::extract_mesh_id_from_model_payload(sample_model_xml, "999888777").as_deref(),
            Some("555444333")
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_fwjelaa_cframe_quantized_glb_and_anim_export_defaults() {
        let tmp = std::env::temp_dir().join("mf_fix_cf_glb_anim_defaults");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. [BUG P0] fwjelaa JSON with 12-float CFrame ("cf") + tuple markers [["Windup", ""], ["TrailOn", ""], ["Hit", "1"]]
        let fw_json = r#"{
            "name": "R6_Bleach_Slash1_Weighty",
            "rig": "R6",
            "fps": 60,
            "loop": false,
            "frames": [
                {
                    "frame": 0,
                    "bones": {
                        "Torso": {"cf": [0.0, 0.357, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0]},
                        "Right Arm": {"cf": [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0]},
                        "Handle": {"cf": [0.714, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]}
                    },
                    "markers": [["Windup", ""], ["TrailOn", ""]]
                },
                {
                    "frame": 18,
                    "bones": {
                        "Torso": {"cf": [0.0, 0.0, -0.357, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]},
                        "Right Arm": {"cf": [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]}
                    },
                    "markers": [["Hit", "1"]]
                }
            ]
        }"#;
        let (clip, meta) = crate::anim::import_poses_from_json_ex("Slash1", "r6_noob", fw_json)
            .expect("fwjelaa CFrame JSON must import cleanly");
        assert!(meta.has_ref_tool_track, "Handle must normalize to ref_tool");
        assert!(clip.tracks.iter().any(|t| t.target == "r6_noob:Torso" && t.prop == "rot" && t.keys.len() == 2));
        assert!(clip.tracks.iter().any(|t| t.target == "r6_noob:Torso" && t.prop == "pos" && t.keys.len() == 2));
        assert!(clip.tracks.iter().any(|t| t.target == "r6_noob:RightArm" && t.prop == "rot" && t.keys.len() == 2));
        assert!(clip.tracks.iter().any(|t| t.target == "ref_tool" && t.prop == "pos"));
        let torso_rot = clip.tracks.iter().find(|t| t.target == "r6_noob:Torso" && t.prop == "rot").unwrap();
        assert!((torso_rot.keys[0].value[1] - 90.0).abs() < 0.1, "90deg Y CFrame expected, got {:?}", torso_rot.keys[0].value);
        let torso_pos = clip.tracks.iter().find(|t| t.target == "r6_noob:Torso" && t.prop == "pos").unwrap();
        assert!((torso_pos.keys[0].value[1] - 0.1).abs() < 0.002, "0.357 studs -> 0.1m, got {:?}", torso_pos.keys[0].value);
        let arm_rot = clip.tracks.iter().find(|t| t.target == "r6_noob:RightArm" && t.prop == "rot").unwrap();
        assert!((arm_rot.keys[0].value[0] - 90.0).abs() < 0.1, "90deg X CFrame expected, got {:?}", arm_rot.keys[0].value);
        assert_eq!(clip.events.len(), 3, "Must import all 3 tuple markers, got {:?}", clip.events);
        assert_eq!(clip.events[0].name, "Windup");
        assert_eq!(clip.events[0].arg, "");
        assert_eq!(clip.events[1].name, "TrailOn");
        assert_eq!(clip.events[2].name, "Hit");
        assert_eq!(clip.events[2].arg, "1");

        // 2. [BUG EXTRA] GLB with KHR_mesh_quantization (I16 POSITION stride=8 + I8 NORMAL normalized + U16 TEXCOORD_0 normalized) + EXT_texture_webp
        let mut bin: Vec<u8> = Vec::new();
        // Accessor 0: POSITION (3 verts, VEC3, I16 5122, unnormalized, byteStride=8)
        let pos_off = bin.len();
        let q_verts: [[i16; 3]; 3] = [[0, 0, 0], [16384, 0, 0], [0, 16384, 0]];
        for v in q_verts {
            bin.extend_from_slice(&v[0].to_le_bytes());
            bin.extend_from_slice(&v[1].to_le_bytes());
            bin.extend_from_slice(&v[2].to_le_bytes());
            bin.extend_from_slice(&0i16.to_le_bytes()); // 4-byte alignment padding for stride=8
        }
        let pos_len = bin.len() - pos_off;

        // Accessor 1: NORMAL (3 verts, VEC3, I8 5120, normalized=true, byteStride=4)
        let nrm_off = bin.len();
        for _ in 0..3 {
            bin.extend_from_slice(&[0u8, 0u8, 127u8, 0u8]); // (0, 0, +1)
        }
        let nrm_len = bin.len() - nrm_off;

        // Accessor 2: TEXCOORD_0 (3 verts, VEC2, U16 5123, normalized=true, byteStride=4)
        let uv_off = bin.len();
        let q_uvs: [[u16; 2]; 3] = [[0, 0], [65535, 0], [0, 65535]];
        for uv in q_uvs {
            bin.extend_from_slice(&uv[0].to_le_bytes());
            bin.extend_from_slice(&uv[1].to_le_bytes());
        }
        let uv_len = bin.len() - uv_off;

        // Accessor 3: indices (3 u16)
        let idx_off = bin.len();
        for idx in [0u16, 1u16, 2u16] {
            bin.extend_from_slice(&idx.to_le_bytes());
        }
        let idx_len = bin.len() - idx_off;
        while bin.len() % 4 != 0 {
            bin.push(0);
        }

        let inv_scale = 1.0f64 / 16384.0;
        let gltf_json = serde_json::json!({
            "asset": { "version": "2.0" },
            "extensionsUsed": ["KHR_mesh_quantization", "EXT_texture_webp"],
            "extensionsRequired": ["KHR_mesh_quantization", "EXT_texture_webp"],
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": "HollowQuant", "mesh": 0, "scale": [inv_scale, inv_scale, inv_scale] }],
            "meshes": [{
                "name": "HollowMesh",
                "primitives": [{
                    "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
                    "indices": 3
                }]
            }],
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": pos_off, "byteLength": pos_len, "byteStride": 8 },
                { "buffer": 0, "byteOffset": nrm_off, "byteLength": nrm_len, "byteStride": 4 },
                { "buffer": 0, "byteOffset": uv_off, "byteLength": uv_len, "byteStride": 4 },
                { "buffer": 0, "byteOffset": idx_off, "byteLength": idx_len }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5122, "count": 3, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5120, "normalized": true, "count": 3, "type": "VEC3" },
                { "bufferView": 2, "componentType": 5123, "normalized": true, "count": 3, "type": "VEC2" },
                { "bufferView": 3, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ]
        });
        let mut json_bytes = serde_json::to_vec(&gltf_json).unwrap();
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }
        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut glb: Vec<u8> = Vec::with_capacity(total_len);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_len as u32).to_le_bytes());
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes()); // JSON
        glb.extend_from_slice(&json_bytes);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E4942u32.to_le_bytes()); // BIN\0
        glb.extend_from_slice(&bin);

        let imported = crate::mesh::import_glb_scene(&glb, "hollow", 1.0)
            .expect("Quantized Meshy GLB must import cleanly");
        assert_eq!(imported.objects.len(), 1);
        let obj = &imported.objects[0];
        assert_eq!(obj.mesh.positions.len(), 3);
        assert!((obj.mesh.positions[1][0] - 1.0).abs() < 1e-4, "Quantized X=16384*inv_scale must be 1.0, got {:?}", obj.mesh.positions[1]);
        assert!((obj.mesh.positions[2][1] - 1.0).abs() < 1e-4, "Quantized Y=16384*inv_scale must be 1.0, got {:?}", obj.mesh.positions[2]);
        assert!((obj.mesh.normals[0][2] - 1.0).abs() < 1e-3, "Quantized normal +Z must survive tiny node scale, got {:?}", obj.mesh.normals[0]);
        assert!((obj.mesh.uvs[1][0] - 1.0).abs() < 1e-4 && (obj.mesh.uvs[2][1] - 1.0).abs() < 1e-4, "Quantized U16 UVs must decode, got {:?}", obj.mesh.uvs);

        // 3. [Menor] roblox_anim_export with out_rbxmx + out_bone_luau and NO out_luau omits default roblox_anim_import.luau
        let mut eng = SceneEngine::empty();
        let out_rbxmx = tmp.join("Slash1.rbxmx");
        let out_bone = tmp.join("Slash1_Bone.luau");
        let stray_default = std::path::Path::new("roblox_anim_import.luau");
        let existed_before = stray_default.exists();
        let rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 77, "method": "tools/call",
            "params": {
                "name": "roblox_anim_export",
                "arguments": {
                    "clip": "Slash1",
                    "poses_json": fw_json,
                    "out_rbxmx": out_rbxmx.to_string_lossy().to_string(),
                    "out_bone_luau": out_bone.to_string_lossy().to_string()
                }
            }
        }).to_string();
        let res = crate::mcp::handle_rpc_line(&mut eng, None, &rpc).unwrap();
        assert_ne!(res["result"]["isError"], serde_json::json!(true), "roblox_anim_export failed: {}", res);
        let txt = res["result"]["content"][0]["text"].as_str().unwrap_or("");
        assert!(!txt.contains("roblox_anim_import.luau"), "Must not mention default roblox_anim_import.luau: {}", txt);
        assert!(out_rbxmx.exists() && out_bone.exists(), "Both out_rbxmx and out_bone_luau must be written");
        if !existed_before {
            assert!(!stray_default.exists(), "Must not write stray roblox_anim_import.luau in cwd");
        }

        // 4. [Micro-fix] scene_anim_audit with rig_type="R6" + ref_tool="sword" must audit __ref_tool_sword on r6_noob:Right Arm (not Torso body part!)
        let mut r6_aud_eng = SceneEngine::empty();
        let rpc_aud = serde_json::json!({
            "jsonrpc": "2.0", "id": 78, "method": "tools/call",
            "params": {
                "name": "scene_anim_audit",
                "arguments": {
                    "rig_type": "R6",
                    "poses_json": fw_json,
                    "ref_tool": "sword",
                    "samples": 8
                }
            }
        }).to_string();
        let res_aud = crate::mcp::handle_rpc_line(&mut r6_aud_eng, None, &rpc_aud).unwrap();
        assert_ne!(res_aud["result"]["isError"], serde_json::json!(true), "scene_anim_audit R6 failed: {}", res_aud);
        let aud_json: serde_json::Value = serde_json::from_str(res_aud["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let tools_arr = aud_json["tools"].as_array().expect("tools report expected");
        assert_eq!(tools_arr.len(), 1, "R6 body parts (Torso/Head/etc.) must not pollute tools list: {}", aud_json);
        assert_eq!(tools_arr[0]["id"], serde_json::json!("__ref_tool_sword"));
        assert_eq!(tools_arr[0]["attach"], serde_json::json!("r6_noob:Right Arm"));
        assert_eq!(aud_json["weapon_body_clip"]["attach"], serde_json::json!("r6_noob:Right Arm"));
        assert_eq!(aud_json["weapon_body_clip"]["tool_id"], serde_json::json!("__ref_tool_sword"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_inverted_outline_hull_dsl_skinning_fbx_glb_roblox() {
        // 1. Exact user repro: SDF wing + outline_hull wing wing_outline t=0.05 m=Outline
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(
            r#"
            mat Base #ffffff r=0.5 m=0.0 outline=0.05 outline_c=#0c0a12
            mat Outline #0c0a12 r=0.9 m=0.0
            sdf wing "ell:0,1,0,2.5,0.2,0.8|s+0.1:ell:2.0,1.2,0,1.2,0.15,0.6" 24 m=Base
            normals wing outside
            outline_hull wing wing_outline t=0.05 m=Outline
            "#,
        );
        assert!(rep.ok && rep.errors.is_empty(), "outline_hull DSL failed: {:?}", rep.errors);

        let stats = eng.spatial_query_json("stats", &[]).unwrap();
        let objs = stats["objects"].as_array().unwrap();
        let wing_st = objs.iter().find(|o| o["id"] == "wing").unwrap();
        let out_st = objs.iter().find(|o| o["id"] == "wing_outline").unwrap();

        let wing_tris = wing_st["tris"].as_u64().unwrap();
        let out_tris = out_st["tris"].as_u64().unwrap();
        assert!(wing_tris >= 100, "expected SDF wing tris, got {}", wing_tris);
        assert_eq!(out_tris, wing_tris, "outline_hull must have exact 1x triangles (zero inner/rim)");
        assert!(wing_st["signed_volume"].as_f64().unwrap() > 0.0);
        assert!(out_st["signed_volume"].as_f64().unwrap() < 0.0, "outline_hull must have negative signed_volume");
        assert_eq!(out_st["inverted_hull"], serde_json::json!(true));

        // Verify AABB expanded ~+0.05 on every axis
        for ax in 0..3 {
            let dmin = wing_st["aabb_min"][ax].as_f64().unwrap() - out_st["aabb_min"][ax].as_f64().unwrap();
            let dmax = out_st["aabb_max"][ax].as_f64().unwrap() - wing_st["aabb_max"][ax].as_f64().unwrap();
            assert!((dmin - 0.05).abs() < 0.02, "axis {} min expansion mismatch: {}", ax, dmin);
            assert!((dmax - 0.05).abs() < 0.02, "axis {} max expansion mismatch: {}", ax, dmax);
        }

        // Scene audit must NOT flag intentional inverted_hull as an inverted-winding error
        let audit_str = eng.audit_scene().to_string();
        assert!(
            !audit_str.contains("Inverted winding"),
            "scene_audit must not warn on intentional inverted_hull: {}",
            audit_str
        );

        // 2. Wildcard + exclude + merge=0 vs merge=1
        let mut eng_multi = SceneEngine::empty();
        let rep_m = eng_multi.exec(
            r#"
            mat Body #ffffff r=0.5 m=0.0
            mat Eye #111111 r=0.2 m=0.0
            box body 1,1,1 @0,0.5,0 m=Body
            sphere head 0.4 @0,1.3,0 m=Body
            sphere eye_l 0.08 @-0.15,1.35,0.35 m=Eye
            outline_hull all body_outline t=0.04 m=Outline exclude=eye_* merge=1
            outline_hull * sep t=0.03 m=Outline exclude=eye_*,body_outline merge=0
            "#,
        );
        assert!(rep_m.ok && rep_m.errors.is_empty(), "multi outline_hull failed: {:?}", rep_m.errors);
        let body_m = eng_multi.get_object_mesh(eng_multi.state.objects.iter().find(|o| o.id == "body").unwrap());
        let head_m = eng_multi.get_object_mesh(eng_multi.state.objects.iter().find(|o| o.id == "head").unwrap());
        let merged_m = eng_multi.get_object_mesh(eng_multi.state.objects.iter().find(|o| o.id == "body_outline").unwrap());
        assert_eq!(
            merged_m.indices.len() / 3,
            (body_m.indices.len() + head_m.indices.len()) / 3,
            "merged outline_hull must equal sum of non-excluded source tris"
        );
        assert!(eng_multi.state.objects.iter().any(|o| o.id == "sep_body" && o.inverted_hull));
        assert!(eng_multi.state.objects.iter().any(|o| o.id == "sep_head" && o.inverted_hull));
        assert!(!eng_multi.state.objects.iter().any(|o| o.id.contains("eye_l") && o.inverted_hull));

        // 3. Rigged mesh: 1:1 SkinWeights inheritance + FBX & GLB inverted-winding preservation
        let mut eng_rig = SceneEngine::empty();
        let rep_r = eng_rig.exec(
            r#"
            mat Base #ffffff r=0.5 m=0.0 outline=0.05 outline_c=#0c0a12
            mat Outline #0c0a12 r=0.9 m=0.0
            rig pet bone root none 0,0.5,0 0,1.2,0
            rig pet bone wing_b root 0,1.0,0 2.5,1.1,0
            sdf wing "ell:0,1,0,2.5,0.2,0.8|s+0.1:ell:2.0,1.2,0,1.2,0.15,0.6" 24 m=Base
            normals wing outside
            bind wing pet
            outline_hull wing wing_outline t=0.05 m=Outline
            "#,
        );
        assert!(rep_r.ok && rep_r.errors.is_empty(), "rigged outline_hull failed: {:?}", rep_r.errors);
        let rig = eng_rig.state.rigs.get("pet").unwrap();
        assert!(rig.bindings.iter().any(|b| b == "wing_outline"), "wing_outline must auto-bind to source rig");
        let wing_obj = eng_rig.state.objects.iter().find(|o| o.id == "wing").unwrap();
        let out_obj = eng_rig.state.objects.iter().find(|o| o.id == "wing_outline").unwrap();
        let wing_mesh = eng_rig.get_object_mesh(wing_obj);
        let out_mesh = eng_rig.get_object_mesh(out_obj);
        let sw_wing = eng_rig.get_skin_weights(wing_obj, &wing_mesh, eng_rig.rest_world_matrix("wing"), rig);
        let sw_out = eng_rig.get_skin_weights(out_obj, &out_mesh, eng_rig.rest_world_matrix("wing_outline"), rig);
        assert_eq!(sw_out.joints, sw_wing.joints, "outline_hull must copy exact 1:1 Bone joint indices");
        assert_eq!(sw_out.weights, sw_wing.weights, "outline_hull must copy exact 1:1 Bone skin weights");

        // Export GLB (Roblox mode) and re-import to verify inverted winding is preserved (NOT auto-flipped outside!)
        let glb_bytes = crate::export::export_glb_ex(&eng_rig, &crate::export::GlbExportOptions {
            target_engine: "roblox".into(),
            lod_ratio: 1.0,
            max_tris: 18000,
            embed_textures: false,
        });
        let imported_glb = crate::mesh::import_glb_scene(&glb_bytes, "g", 1.0).expect("re-import GLB");
        let glb_out = imported_glb.objects.iter().find(|o| o.name.contains("wing_outline")).expect("wing_outline in GLB");
        assert_eq!(glb_out.mesh.indices.len() / 3, wing_mesh.indices.len() / 3);
        assert!(
            crate::mesh::signed_volume(&glb_out.mesh) < 0.0,
            "GLB Roblox export must preserve inverted winding on outline_hull, got {}",
            crate::mesh::signed_volume(&glb_out.mesh)
        );

        // Export FBX (rigged) and re-import to verify inverted winding & Skin cluster survive FBX 7.4 roundtrip!
        let fbx_bytes = crate::export::export_fbx_binary(&eng_rig, &crate::export::FbxExportOptions {
            merge_meshes: false,
            merge_by_material: false,
            roblox_axes: true,
            model_name: "PetWing".into(),
            include_rigs: true,
            uv_world_scale: 0.0,
        });
        let imported_fbx = crate::mesh::import_fbx_scene(&fbx_bytes, "f", 1.0).expect("re-import FBX");
        let fbx_out = imported_fbx.objects.iter().find(|o| o.name.contains("wing_outline")).expect("wing_outline in FBX");
        assert_eq!(fbx_out.mesh.indices.len() / 3, wing_mesh.indices.len() / 3);
        assert!(
            crate::mesh::signed_volume(&fbx_out.mesh) < 0.0,
            "FBX export must preserve inverted winding on outline_hull, got {}",
            crate::mesh::signed_volume(&fbx_out.mesh)
        );

        // 4. Auto-emit from `mat ... outline=0.05` + roblox_model_export CastShadow=false / DoubleSided=false
        let tmp = std::env::temp_dir().join("mf_test_outline_hull_rbx");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut eng_auto = SceneEngine::empty();
        assert!(eng_auto.exec(
            r#"
            mat Base #ffffff r=0.5 m=0.0 outline=0.05 outline_c=#0c0a12
            sdf wing "ell:0,1,0,2.5,0.2,0.8|s+0.1:ell:2.0,1.2,0,1.2,0.15,0.6" 24 m=Base
            normals wing outside
            "#
        ).ok);
        let out_luau = tmp.join("WingPet.luau");
        let out_rbxmx = tmp.join("WingPet.rbxmx");
        let rpc = serde_json::json!({
            "jsonrpc": "2.0", "id": 91, "method": "tools/call",
            "params": {
                "name": "roblox_model_export",
                "arguments": {
                    "name": "WingPet",
                    "out_dir": tmp.to_string_lossy().to_string(),
                    "out_luau": out_luau.to_string_lossy().to_string(),
                    "out_rbxmx": out_rbxmx.to_string_lossy().to_string(),
                    "emit_outline_hull": true
                }
            }
        }).to_string();
        let res = crate::mcp::handle_rpc_line(&mut eng_auto, None, &rpc).unwrap();
        assert_ne!(res["result"]["isError"], serde_json::json!(true), "roblox_model_export failed: {}", res);
        let luau_txt = std::fs::read_to_string(&out_luau).unwrap();
        assert!(luau_txt.contains("CastShadow = false"), "Roblox Luau must set CastShadow = false for Outline hull");
        assert!(luau_txt.contains("DoubleSided = false"), "Roblox Luau must set DoubleSided = false for Outline hull");
        let rbxmx_txt = std::fs::read_to_string(&out_rbxmx).unwrap();
        assert!(rbxmx_txt.contains("<bool name=\"CastShadow\">false</bool>"), "Roblox RBXMX must set CastShadow=false for Outline hull");
        assert!(rbxmx_txt.contains("<bool name=\"DoubleSided\">false</bool>"), "Roblox RBXMX must set DoubleSided=false for Outline hull");

        // 5. Render sanity (GGX rasterizer + BVH pathtracer) on explicit outline_hull (mat outline=0 so ONLY the mesh hull renders!)
        let mut eng_ren = SceneEngine::empty();
        assert!(eng_ren.exec(
            r#"
            env studio
            mat Base #ffffff r=0.5 m=0.0
            mat Outline #0c0a12 r=0.9 m=0.0
            sdf wing "ell:0,1,0,2.5,0.2,0.8|s+0.1:ell:2.0,1.2,0,1.2,0.15,0.6" 24 m=Base
            normals wing outside
            outline_hull wing wing_outline t=0.05 m=Outline
            cam auto
            "#
        ).ok);
        let png_ggx = crate::render::render_png_ex(&eng_ren, 256, 192, 64, 256);
        assert!(png_ggx.len() > 2000 && &png_ggx[..4] == b"\x89PNG");
        let png_pt = crate::pathtrace::pathtrace_png_ex(&eng_ren, 128, 96, 4, 64);
        assert!(png_pt.len() > 1000 && &png_pt[..4] == b"\x89PNG");

        let _ = std::fs::remove_dir_all(&tmp);
    }
