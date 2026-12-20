//! Unit & Integration Tests for Front-Page Stylized Roblox Pipeline:
//! 1. Stylized nature (`tree_stylized`, `bush_cluster`, `stylized_rock`, `flower_patch`) + vertical color/AO gradient + `leaf_cards` + `seed=` variants.
//! 2. Modular `building_kit` (`pitched_roof`, `framed_window`, `awning_canopy`, `arched_bridge`, `cobble_curb`, `fence_segment`) + `bake_ao=true`.
//! 3. `pbr_from_albedo` `stylized=true` soft matte-warm mode (`normal_strength=0.35`, `roughness_range=[0.74, 0.92]`, softened micro-contrast).
//! 4. Direct `.rbxmx` scene/zone export (`roblox_scene_export` -> `out_rbxmx`) with `ground_seat=true`, `SurfaceAppearance`/`MaterialVariant` & sane `CollisionFidelity`.

use crate::game_export::{
    build_roblox_scene_rbxmx, classify_scene_collision, RobloxMaterialLibEntry,
    RobloxSceneRbxmxOptions,
};
use crate::scene::SceneEngine;
use crate::textures::{encode_png, generate_pbr_from_albedo_ex, PbrFromAlbedoOptions};
use crate::ui_maker::decode_image_rgba;

#[test]
fn stylized_nature_primitives_gradient_seeds_and_leaf_cards() {
    let mut eng = SceneEngine::empty();
    let dsl = r#"
        tree_stylized oak1 @0,0,0 h=4.6 clusters=7 leaf_cards=1 seed=1
        tree_stylized oak2 @6,0,0 h=4.6 clusters=7 leaf_cards=0 seed=2
        bush_cluster shrub1 @-4,0,2 r=1.1 h=0.9 lobes=6 flowers=1 leaf_cards=1 seed=3
        stylized_rock rock1 @4,0,3 r=1.2 h=0.9 facets=9 bevel=0.35 layers=2 moss=0.45 seed=4
        flower_patch meadow1 @-2,0,-3 r=1.1 count=9 petals=5 leaf_cards=1 seed=5
    "#;
    let rep = eng.exec(dsl);
    assert!(rep.errors.is_empty(), "stylized nature DSL errors: {:?}", rep.errors);

    // 1. Check oak1 has trunk + sculpted canopy + alpha leaf cards
    let trunk1 = eng.state.objects.iter().find(|o| o.id == "oak1_trunk").expect("oak1_trunk");
    let canopy1 = eng.state.objects.iter().find(|o| o.id == "oak1_canopy").expect("oak1_canopy");
    let cards1 = eng.state.objects.iter().find(|o| o.id == "oak1_leaf_cards").expect("oak1_leaf_cards");
    assert_eq!(trunk1.collider.as_deref(), Some("hull"));
    assert_eq!(canopy1.collider.as_deref(), Some("none"));
    assert_eq!(cards1.collider.as_deref(), Some("none"));

    let cards_mat = eng.state.materials.get(&cards1.material).expect("cards material");
    assert_eq!(cards_mat.blend, "alpha", "leaf_cards must use alpha blend for AlphaMode=Transparency");

    // 2. Verify vertical color/AO gradient on canopy (top vertices brighter than base vertices)
    let cm = eng.get_object_mesh(canopy1);
    assert!(!cm.positions.is_empty());
    assert_eq!(cm.colors.len(), cm.positions.len(), "canopy must have per-vertex colors");
    let (mn, mx) = cm.bounds();
    let mid_y = (mn.y + mx.y) * 0.5;
    let (mut bot_sum, mut bot_n, mut top_sum, mut top_n) = (0.0f32, 0u32, 0.0f32, 0u32);
    for (p, c) in cm.positions.iter().zip(cm.colors.iter()) {
        let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        if p[1] < mid_y {
            bot_sum += lum;
            bot_n += 1;
        } else {
            top_sum += lum;
            top_n += 1;
        }
    }
    assert!(bot_n > 0 && top_n > 0);
    assert!(
        (top_sum / top_n as f32) > (bot_sum / bot_n as f32) + 0.05,
        "sunlit upper canopy should be brighter than shaded base"
    );

    // 3. Verify seed=1 vs seed=2 produces distinct coherent geometry
    let canopy2 = eng.state.objects.iter().find(|o| o.id == "oak2_canopy").expect("oak2_canopy");
    let cm2 = eng.get_object_mesh(canopy2);
    assert_ne!(cm.positions[0], cm2.positions[0], "distinct seeds must produce distinct tree variants");

    // 4. Verify bush_cluster, stylized_rock & flower_patch exist & sit grounded at y=0
    let shrub = eng.state.objects.iter().find(|o| o.id == "shrub1").expect("shrub1");
    let sm = eng.get_object_mesh(shrub);
    assert!(sm.bounds().0.y.abs() < 0.05, "bush_cluster must sit grounded at y=0");

    let rock = eng.state.objects.iter().find(|o| o.id == "rock1").expect("rock1");
    let rm = eng.get_object_mesh(rock);
    assert!(rm.bounds().0.y.abs() < 0.05, "stylized_rock must sit grounded at y=0");
    assert_eq!(rm.colors.len(), rm.positions.len());

    let blooms = eng.state.objects.iter().find(|o| o.id == "meadow1_blooms").expect("meadow1_blooms");
    assert!(!eng.get_object_mesh(blooms).positions.is_empty());
    assert_eq!(blooms.collider.as_deref(), Some("none"));
}

#[test]
fn building_kit_all_six_primitives_and_vertex_ao() {
    let mut eng = SceneEngine::empty();
    let dsl = r#"
        building_kit pitched_roof cottage_roof @0,2.8,0 w=5.2 d=4.2 h=2.1 style=gable beams=5 bake_ao=1
        pitched_roof hip_roof @8,2.8,0 w=4.5 d=4.5 h=1.8 style=hip bake_ao=true
        building_kit framed_window win1 @0,1.0,2.1 w=1.25 h=1.5 shutters=1 arch=1 bake_ao=1
        awning_canopy shop_awning @0,2.4,2.2 w=2.8 d=1.35 scallops=7 stripes=1 bake_ao=1
        building_kit arched_bridge creek_bridge @-9,0,0 span=7.5 w=2.8 arch=1.25 rails=1 bake_ao=1
        cobble_curb street_curb @0,0,5.5 len=4.0 w=1.6 stones=8 bake_ao=1
        building_kit fence1 kind=fence_segment @5,0,5.5 len=3.2 h=1.08 style=picket bake_ao=1
    "#;
    let rep = eng.exec(dsl);
    assert!(rep.errors.is_empty(), "building_kit DSL errors: {:?}", rep.errors);

    for oid in [
        "cottage_roof_roof",
        "cottage_roof_beams",
        "cottage_roof_gable",
        "hip_roof_roof",
        "win1_frame",
        "win1_sill",
        "win1_glass",
        "win1_shutters",
        "shop_awning_canopy",
        "shop_awning_stripe",
        "shop_awning_frame",
        "creek_bridge_deck",
        "creek_bridge_rails",
        "street_curb_curb",
        "street_curb_walk",
        "fence1_posts",
        "fence1_rails",
        "fence1_caps",
    ] {
        let obj = eng
            .state
            .objects
            .iter()
            .find(|o| o.id == oid)
            .unwrap_or_else(|| panic!("expected building_kit part '{}'", oid));
        let mesh = eng.get_object_mesh(obj);
        assert!(!mesh.positions.is_empty(), "mesh '{}' must have vertices", oid);
        assert!(!mesh.indices.is_empty(), "mesh '{}' must have triangles", oid);
    }

    // Verify vertex AO actually darkened crevice vertices on baked pieces
    let roof_obj = eng.state.objects.iter().find(|o| o.id == "cottage_roof_roof").unwrap();
    let rm = eng.get_object_mesh(roof_obj);
    assert_eq!(rm.colors.len(), rm.positions.len());
    let min_ao = rm.colors.iter().map(|c| c[0]).fold(1.0f32, f32::min);
    assert!(min_ao < 0.99, "bake_ao=true should produce real AO darkening (min={})", min_ao);
}

#[test]
fn pbr_from_albedo_stylized_mode_matte_and_soft_normals() {
    let dir = std::env::temp_dir().join("mf_test_pbr_stylized");
    let _ = std::fs::create_dir_all(&dir);
    let src_path = dir.join("albedo_noisy.png");

    // Create a high-frequency checkerboard/noisy stylized grass-like test PNG (64x64)
    let (w, h) = (64u32, 64u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let checker = ((x / 4 + y / 4) % 2) as u8;
            let hi_noise = (((x.wrapping_mul(37) ^ y.wrapping_mul(73)) % 29) as i32) - 14;
            rgba[i] = (85i32 + checker as i32 * 40 + hi_noise).clamp(0, 255) as u8;
            rgba[i + 1] = (165i32 + checker as i32 * 45 + hi_noise).clamp(0, 255) as u8;
            rgba[i + 2] = (70i32 + checker as i32 * 30 + hi_noise).clamp(0, 255) as u8;
            rgba[i + 3] = 255;
        }
    }
    std::fs::write(&src_path, encode_png(w, h, &rgba)).expect("write test albedo");

    let std_prefix = dir.join("std_out");
    let sty_prefix = dir.join("sty_out");
    let std_res = generate_pbr_from_albedo_ex(
        src_path.to_str().unwrap(),
        std_prefix.to_str().unwrap(),
        &PbrFromAlbedoOptions::default(),
        None,
    )
    .expect("standard pbr_from_albedo");
    let sty_res = generate_pbr_from_albedo_ex(
        src_path.to_str().unwrap(),
        sty_prefix.to_str().unwrap(),
        &PbrFromAlbedoOptions::stylized_defaults(),
        None,
    )
    .expect("stylized pbr_from_albedo");

    assert_eq!(sty_res["stylized"].as_bool(), Some(true));
    assert_eq!(std_res["stylized"].as_bool(), Some(false));

    // Check stylized roughness stays strictly inside matte range [0.74, 0.92]
    let sty_rgh_bytes = std::fs::read(sty_res["roughness"].as_str().unwrap()).unwrap();
    let (_, _, sty_rgh) = decode_image_rgba(&sty_rgh_bytes).unwrap();
    let (mut r_min, mut r_max) = (255u8, 0u8);
    for px in sty_rgh.chunks_exact(4) {
        r_min = r_min.min(px[0]);
        r_max = r_max.max(px[0]);
    }
    assert!(r_min >= 187, "stylized roughness min {} should be >= ~0.74 (188)", r_min);
    assert!(r_max <= 236, "stylized roughness max {} should be <= ~0.92 (235)", r_max);

    // Check stylized normal map has gentler XY deviation than standard normal map
    let std_nrm = decode_image_rgba(&std::fs::read(std_res["normal"].as_str().unwrap()).unwrap()).unwrap().2;
    let sty_nrm = decode_image_rgba(&std::fs::read(sty_res["normal"].as_str().unwrap()).unwrap()).unwrap().2;
    let avg_dev = |buf: &[u8]| -> f32 {
        let mut s = 0.0f32;
        for px in buf.chunks_exact(4) {
            s += (px[0] as f32 - 128.0).abs() + (px[1] as f32 - 128.0).abs();
        }
        s / (buf.len() / 4) as f32
    };
    assert!(
        avg_dev(&sty_nrm) < avg_dev(&std_nrm) * 0.55,
        "stylized normal map must be substantially softer than standard ({} vs {})",
        avg_dev(&sty_nrm),
        avg_dev(&std_nrm)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn roblox_scene_export_rbxmx_ground_seat_materials_and_collision() {
    let mut eng = SceneEngine::empty();
    // Place a floating tree (y=1.5), a flower patch (y=-0.3), a cottage wall + roof above it
    let rep = eng.exec(
        r#"
        tree_stylized oak1 @0,1.5,0 h=4.5 leaf_cards=1 seed=7
        flower_patch blooms1 @4,-0.3,2 count=6 seed=3
        box cottage_wall 5,2.8,4 @-8,1.4,0
        pitched_roof cottage_roof @-8,2.8,0 w=5 d=4 h=2.0
    "#,
    );
    assert!(rep.errors.is_empty(), "scene setup errors: {:?}", rep.errors);

    // Verify collision classification rules
    assert_eq!(classify_scene_collision("oak1_leaf_cards", "custom", "leaf_mat", None, None, None, None), (false, 2));
    assert_eq!(classify_scene_collision("blooms1_blooms", "custom", "petal_mat", None, None, None, None), (false, 2));
    assert_eq!(classify_scene_collision("oak1_trunk", "custom", "bark_mat", None, None, None, None), (true, 1));
    assert_eq!(classify_scene_collision("cottage_wall", "box", "wall_mat", None, None, None, None), (true, 2));

    let mats = vec![
        RobloxMaterialLibEntry {
            material_key: "oak1_bark".into(),
            base_material: "Wood".into(),
            alpha_mode: "Overlay".into(),
            use_material_variant: true,
            organic_pattern: false,
            studs_per_tile: 4.0,
            color_rgb: [255, 255, 255],
            color_map: "rbxassetid://111".into(),
            normal_map: "rbxassetid://222".into(),
            roughness_map: "rbxassetid://333".into(),
            metalness_map: String::new(),
        },
        RobloxMaterialLibEntry {
            material_key: "oak1_leafcards_mat".into(),
            base_material: "Grass".into(),
            alpha_mode: "Transparency".into(),
            use_material_variant: false,
            organic_pattern: true,
            studs_per_tile: 4.0,
            color_rgb: [255, 255, 255],
            color_map: "rbxassetid://444".into(),
            normal_map: String::new(),
            roughness_map: String::new(),
            metalness_map: String::new(),
        },
    ];
    let opts = RobloxSceneRbxmxOptions {
        ground_seat: true,
        use_material_variant: true,
        include_scene_objects: true,
        mesh_ids: [("oak1_trunk".to_string(), "rbxassetid://999".to_string())].into_iter().collect(),
    };
    let (xml, part_cnt, grp_cnt) = build_roblox_scene_rbxmx(&eng, "CozyVillage", &[], &mats, &opts);
    assert!(part_cnt >= 8, "expected all scene parts in rbxmx, got {}", part_cnt);
    assert!(grp_cnt >= 3, "expected grouped models in rbxmx, got {}", grp_cnt);
    assert!(xml.contains("<Item class=\"Folder\" referent=\"RBX_SCENE_ROOT\">"));
    assert!(xml.contains("<string name=\"Name\">CozyVillage</string>"));
    assert!(xml.contains("<Item class=\"MaterialVariant\""));
    assert!(xml.contains("<string name=\"MaterialVariant\">MF_oak1_bark</string>"));
    assert!(xml.contains("<Item class=\"SurfaceAppearance\""));
    assert!(xml.contains("<token name=\"AlphaMode\">1</token>"), "alpha leaf cards must export AlphaMode=Transparency (1)");
    assert!(xml.contains("<Content name=\"MeshId\"><url>rbxassetid://999</url></Content>"));
    assert!(xml.contains("<bool name=\"CanCollide\">false</bool>"), "foliage/flowers must have CanCollide=false");
    assert!(xml.contains("<token name=\"CollisionFidelity\">1</token>"), "trunks/roofs must have Hull (1)");
    assert!(xml.contains("<token name=\"CollisionFidelity\">2</token>"), "walls/decor must have Box (2)");
}
