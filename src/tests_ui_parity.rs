// Unit tests verifying 1:1 parity between `ui_exec` 2D preview and `roblox_ui_export` (.rbxmx + UIAnimator)
// Covers all P0 (#1-#7) and P1 (#8-#11) fixes.

use std::collections::HashMap;
use serde_json::json;

use crate::scene::SceneEngine;
use crate::textures::encode_png;
use crate::ui_maker::{
    build_ui_from_dsl, export_roblox_rbxmx_with_options, find_missing_roblox_image_assets,
    render_ui_grid_rgba, RobloxUiExportOptions,
};

/// Extract the XML block `<Item ...>...<string name="Name">{name}</string>...</Item>` matching `name` (balancing nested `<Item>`).
fn extract_item_xml<'a>(xml: &'a str, name: &str) -> &'a str {
    let needle = format!("<string name=\"Name\">{}</string>", name);
    let name_pos = xml
        .find(&needle)
        .unwrap_or_else(|| panic!("Item '{}' not found in XML:\n{}", name, xml));
    let start = xml[..name_pos]
        .rfind("<Item ")
        .expect("opening <Item before Name");
    let mut depth = 0i32;
    let bytes = xml.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if xml[i..].starts_with("<Item ") {
            depth += 1;
            i += 6;
        } else if xml[i..].starts_with("</Item>") {
            depth -= 1;
            i += 7;
            if depth == 0 {
                return &xml[start..i];
            }
        } else {
            i += 1;
        }
    }
    panic!("Unbalanced <Item> for '{}'", name);
}

#[test]
fn rbxmx_parity_multilayer_uidsl_p0_and_p1() {
    let dsl = r#"
ui 1920x1080 mode=modal theme=cozy_choco title="StarpassStore"
panel bg_root rect=0,0,1920,1080 bg=#0f172a,#1e293b grad=90 role=backdrop
panel card_main rect=200,140,400,500 bg=#ff6b00,#cc1f00 grad=0 border=#ffffff stroke=4 r=20
image bg_tiles rect=0,0,1920,1080 asset=rbxassetid://11111 op=0.14
image c1_glow rect=220,160,180,180 asset=rbxassetid://22222 op=0.72 tint=#ff3366 clickable=true
img_btn close_ico rect=1800,30,80,80 asset=rbxassetid://33333 rot=15
text title_tilted "STARPASS" rect=100,40,600,100 font=black font_px=72 align=left rot=-6 fg=#ffffff border=#2c150b stroke=6 anim=bob
text subtitle_r "SEASON 4" rect=720,40,300,60 font=semibold align=right fg=#ffe066
text click_tab "STORE" rect=100,900,220,64 font=bold align=center clickable=true
btn ghost_btn "CLAIM" rect=400,900,240,70 bg=transparent fg=#ffffff font=extrabold
"#;
    let (spec, rep) = build_ui_from_dsl(dsl);
    assert!(rep.warnings.is_empty(), "Unexpected DSL warnings: {:?}", rep.warnings);

    let opts = RobloxUiExportOptions {
        layout_mode: Some("modal".into()),
        embed_animator: true,
        initial_visible: Some(false), // start_hidden=true
        fullscreen_modal: true,
        ..Default::default()
    };
    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &opts);

    // #10 fullscreen_modal=true: RootCanvas Size=(1,1) without 0.025 UICorner
    let root_xml = extract_item_xml(&xml, "RootCanvas");
    assert!(
        root_xml.contains("<UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2>"),
        "fullscreen_modal RootCanvas must be Size=(1,1)"
    );
    assert!(
        !root_xml.contains("<S>0.025</S>"),
        "fullscreen_modal RootCanvas must NOT emit 0.025 UICorner"
    );
    // #6 start_hidden=true: BOTH RootCanvas and ModalBackdrop have Visible=false
    assert!(
        root_xml.contains("<bool name=\"Visible\">false</bool>"),
        "RootCanvas must have Visible=false when start_hidden=true"
    );
    let backdrop_xml = extract_item_xml(&xml, "ModalBackdrop");
    assert!(
        backdrop_xml.contains("<bool name=\"Visible\">false</bool>"),
        "ModalBackdrop must have Visible=false when start_hidden=true:\n{}",
        backdrop_xml
    );

    // #6 + #7 UIAnimator: start_hidden (isOpen=false, Open=false, NO task.defer setOpen(true)) + bob baseRot + 0.010 amplitude
    let anim_xml = extract_item_xml(&xml, "UIAnimator");
    assert!(anim_xml.contains("isOpen = false"), "UIAnimator must init isOpen = false");
    assert!(anim_xml.contains("gui:SetAttribute(\"Open\", false)"), "UIAnimator must set Open=false");
    assert!(
        !anim_xml.contains("task.defer(function() setOpen(true) end)"),
        "UIAnimator must NOT force setOpen(true) when start_hidden=true"
    );
    assert!(anim_xml.contains("baseRot = obj.Rotation"), "bob must preserve baseRot");
    assert!(
        anim_xml.contains("b.baseRot + math.sin(t * 2.0 + b.phase) * 2.2"),
        "bob must add oscillation onto b.baseRot with amplitude 2.2"
    );
    assert!(
        anim_xml.contains("math.sin(t * 2.8 + b.phase) * 0.010"),
        "bob vertical amplitude must be 0.010"
    );

    // #4 + #5 bg_root backdrop panel: 2-stop UIGradient with white BackgroundColor3 & Rotation=0, NO UICorner, NO UIStroke
    let bg_root = extract_item_xml(&xml, "bg_root");
    assert!(
        bg_root.contains("<Color3 name=\"BackgroundColor3\"><R>1</R><G>1</G><B>1</B></Color3>"),
        "2-stop gradient panel must use white BackgroundColor3:\n{}",
        bg_root
    );
    assert!(bg_root.contains("class=\"UIGradient\""), "bg_root must emit UIGradient");
    assert!(bg_root.contains("<float name=\"Rotation\">0</float>"), "grad=90 -> Rotation=0");
    assert!(!bg_root.contains("class=\"UICorner\""), "role=backdrop without r= must NOT emit UICorner");
    assert!(!bg_root.contains("class=\"UIStroke\""), "panel without border/stroke must NOT emit UIStroke");

    // #4 + #5 card_main: 2-stop UIGradient (grad=0 -> Rotation=90) + proportional Thickness=4/400=0.0100 + CornerRadius=20/400=0.0500
    let card_main = extract_item_xml(&xml, "card_main");
    assert!(card_main.contains("class=\"UIGradient\""), "card_main must emit UIGradient");
    assert!(card_main.contains("<float name=\"Rotation\">90</float>"), "grad=0 -> Rotation=90");
    assert!(card_main.contains("<S>0.0500</S>"), "r=20 on min(400,500) -> CornerRadius 0.0500:\n{}", card_main);
    assert!(card_main.contains("<float name=\"Thickness\">0.0100</float>"), "stroke=4 on min(400,500) -> Thickness 0.0100:\n{}", card_main);

    // #1 bg_tiles: op=0.14 -> ImageTransparency = 0.860
    let bg_tiles = extract_item_xml(&xml, "bg_tiles");
    assert!(bg_tiles.starts_with("<Item class=\"ImageLabel\">"));
    assert!(
        bg_tiles.contains("<float name=\"ImageTransparency\">0.860</float>"),
        "op=0.14 must emit ImageTransparency=0.860:\n{}",
        bg_tiles
    );

    // #1 + #8 + #9 c1_glow: clickable=true -> ImageButton, Active=true, AutoButtonColor=false, ImageTransparency=0.280, ImageColor3=#ff3366
    let c1_glow = extract_item_xml(&xml, "c1_glow");
    assert!(c1_glow.starts_with("<Item class=\"ImageButton\">"), "clickable image must export as ImageButton:\n{}", c1_glow);
    assert!(c1_glow.contains("<bool name=\"Active\">true</bool>"));
    assert!(c1_glow.contains("<bool name=\"AutoButtonColor\">false</bool>"));
    assert!(c1_glow.contains("<float name=\"ImageTransparency\">0.280</float>"));
    assert!(
        c1_glow.contains("<Color3 name=\"ImageColor3\"><R>1.000</R><G>0.200</G><B>0.400</B></Color3>"),
        "tint=#ff3366 must emit ImageColor3:\n{}",
        c1_glow
    );

    // #3 + #8 img_btn close_ico: ImageButton + Rotation=15.00
    let close_ico = extract_item_xml(&xml, "close_ico");
    assert!(close_ico.starts_with("<Item class=\"ImageButton\">"));
    assert!(close_ico.contains("<float name=\"Rotation\">15.00</float>"));
    assert!(close_ico.contains("<bool name=\"Active\">true</bool>"));
    assert!(close_ico.contains("<bool name=\"AutoButtonColor\">false</bool>"));

    // #2 + #3 title_tilted: Montserrat 900, TextScaled=true, TextWrapped=true, TextXAlignment=0, Rotation=-6.00, contextual UIStroke 6/100=0.0600
    let title_xml = extract_item_xml(&xml, "title_tilted");
    assert!(title_xml.contains("<Font name=\"FontFace\"><Family><url>rbxasset://fonts/families/Montserrat.json</url></Family><Weight>900</Weight><Style>Normal</Style></Font>"));
    assert!(title_xml.contains("<bool name=\"TextScaled\">true</bool>"));
    assert!(title_xml.contains("<bool name=\"TextWrapped\">true</bool>"));
    assert!(title_xml.contains("<token name=\"TextXAlignment\">0</token>"));
    assert!(title_xml.contains("<float name=\"Rotation\">-6.00</float>"));
    assert!(title_xml.contains("class=\"UIStroke\""));
    assert!(title_xml.contains("<token name=\"ApplyStrokeMode\">0</token>"));
    assert!(title_xml.contains("<token name=\"StrokeSizingMode\">1</token>"));
    assert!(title_xml.contains("<token name=\"LineJoinMode\">0</token>"));
    assert!(title_xml.contains("<float name=\"Thickness\">0.0600</float>"), "stroke=6 / min(600,100) = 0.0600:\n{}", title_xml);

    // #2 subtitle_r: Montserrat 600, align=right -> TextXAlignment=1, NO UIStroke
    let sub_xml = extract_item_xml(&xml, "subtitle_r");
    assert!(sub_xml.contains("<Weight>600</Weight>"));
    assert!(sub_xml.contains("<token name=\"TextXAlignment\">1</token>"));
    assert!(!sub_xml.contains("class=\"UIStroke\""), "text without border must not emit UIStroke");

    // #2 + #8 click_tab: clickable text -> TextButton, Active=true, AutoButtonColor=false, Weight 700, TextXAlignment=2
    let tab_xml = extract_item_xml(&xml, "click_tab");
    assert!(tab_xml.starts_with("<Item class=\"TextButton\">"));
    assert!(tab_xml.contains("<bool name=\"Active\">true</bool>"));
    assert!(tab_xml.contains("<bool name=\"AutoButtonColor\">false</bool>"));
    assert!(tab_xml.contains("<Weight>700</Weight>"));
    assert!(tab_xml.contains("<token name=\"TextXAlignment\">2</token>"));

    // #8 ghost_btn: bg=transparent -> BackgroundTransparency=1.000, Weight 800, no UICorner/UIStroke chrome
    let ghost_xml = extract_item_xml(&xml, "ghost_btn");
    assert!(ghost_xml.starts_with("<Item class=\"TextButton\">"));
    assert!(ghost_xml.contains("<float name=\"BackgroundTransparency\">1.000</float>"));
    assert!(ghost_xml.contains("<Weight>800</Weight>"));
    assert!(!ghost_xml.contains("class=\"UICorner\""));
    assert!(!ghost_xml.contains("class=\"UIStroke\""));
}

#[test]
fn rbxmx_cartoon_sim_fredoka_font_and_default_modal() {
    let dsl = r#"
ui 1280x720 mode=modal theme=cartoon_sim title="CartoonShop"
text headline "SUPER SHOP" rect=100,40,500,80 align=center
"#;
    let (spec, _) = build_ui_from_dsl(dsl);
    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &RobloxUiExportOptions::default());

    let hl = extract_item_xml(&xml, "headline");
    assert!(
        hl.contains("<Font name=\"FontFace\"><Family><url>rbxasset://fonts/families/FredokaOne.json</url></Family><Weight>400</Weight><Style>Normal</Style></Font>"),
        "theme=cartoon_sim default font must emit FredokaOne Weight 400:\n{}",
        hl
    );
    // Default modal keeps 0.82 x 0.84 + 0.025 UICorner
    let root_xml = extract_item_xml(&xml, "RootCanvas");
    assert!(root_xml.contains("<XS>0.82</XS><XO>0</XO><YS>0.84</YS><YO>0</YO>"));
    assert!(root_xml.contains("<S>0.025</S>"));
}

#[test]
fn ui_exec_transparent_btn_and_image_tint_pixels() {
    // 1) btn bg=transparent and bg=#00000000 must NOT draw any dark pill on the 2D canvas
    let dsl_tr = r#"
ui 256x128 mode=hud theme=clean_pro title="TransparentBtnTest"
panel bg rect=0,0,256,128 bg=#00ff00 stroke=0 r=0 shadow=0
btn b1 "" rect=16,16,96,96 bg=transparent
btn b2 "" rect=128,16,96,96 bg=#00000000
"#;
    let (spec_tr, _) = build_ui_from_dsl(dsl_tr);
    let (w, _h, rgba) = render_ui_grid_rgba(&spec_tr);
    let px = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    assert_eq!(px(64, 64), [0, 255, 0], "btn bg=transparent must not paint a pill");
    assert_eq!(px(176, 64), [0, 255, 0], "btn bg=#00000000 must not paint a pill");

    // 2) image tint=#ff3300 multiplies white sprite RGB while preserving alpha
    let tmp = std::env::temp_dir().join(format!("mf_tint_test_{}.png", std::process::id()));
    let mut sprite = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..8 {
            let i = (y * 16 + x) * 4;
            sprite[i] = 255;
            sprite[i + 1] = 255;
            sprite[i + 2] = 255;
            sprite[i + 3] = 255;
        }
    }
    std::fs::write(&tmp, encode_png(16, 16, &sprite)).expect("write sprite png");

    let dsl_tint = format!(
        "ui 128x128 mode=hud title=\"TintTest\"\n\
         panel bg rect=0,0,128,128 bg=#000000 stroke=0 r=0 shadow=0\n\
         image sp rect=16,16,64,64 img=\"{}\" tint=#ff3300 shadow=0\n",
        tmp.to_string_lossy().replace('\\', "/")
    );
    let (spec_t, _) = build_ui_from_dsl(&dsl_tint);
    let (tw, _th, trgba) = render_ui_grid_rgba(&spec_t);
    let _ = std::fs::remove_file(&tmp);

    let tpx = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * tw + x) * 4) as usize;
        [trgba[i], trgba[i + 1], trgba[i + 2]]
    };
    // Left half of 64x64 sprite at (16..48, 16..80) should be tinted #ff3300
    let lit = tpx(32, 48);
    assert!(lit[0] >= 245 && (40..=62).contains(&lit[1]) && lit[2] <= 10, "Expected #ff3300 tint, got {:?}", lit);
    // Right half of sprite was alpha=0 -> must remain pure black #000000
    let empty = tpx(64, 48);
    assert_eq!(empty, [0, 0, 0], "Transparent half of tinted sprite must preserve alpha");
}

#[test]
fn mcp_roblox_ui_export_sibling_uidsl_and_missing_asset_validation() {
    let mut eng = SceneEngine::empty();
    let tmp = std::env::temp_dir().join(format!("mf_ui_parity_mcp_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let out_luau = tmp.join("Shop.luau");
    let out_rbxmx = tmp.join("Shop.rbxmx");
    let out_uidsl = tmp.join("Shop.uidsl");

    let dsl = r#"
ui 1920x1080 mode=modal title="ParityShop"
panel bg rect=0,0,1920,1080 role=backdrop bg=#101018
image missing_art rect=100,100,256,256 img="nonexistent_icon.png" op=0.5
"#;
    // 1) Session ui_exec -> roblox_ui_export without upload_assets: writes sibling .uidsl AND warns about missing_art
    let exec_req = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "ui_exec", "arguments": { "ui_id": "parity_test_sess", "reset": true, "dsl": dsl } }
    });
    let _ = crate::mcp::handle_rpc_line(&mut eng, None, &exec_req.to_string()).unwrap();

    let exp_req = json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {
            "name": "roblox_ui_export",
            "arguments": {
                "ui_id": "parity_test_sess",
                "mode": "modal",
                "start_hidden": true,
                "fullscreen_modal": true,
                "out_luau": out_luau.to_string_lossy().to_string(),
                "out_rbxmx": out_rbxmx.to_string_lossy().to_string()
            }
        }
    });
    let exp_res = crate::mcp::handle_rpc_line(&mut eng, None, &exp_req.to_string()).unwrap();
    let txt = exp_res["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(out_rbxmx.exists(), "Shop.rbxmx must be written");
    assert!(out_uidsl.exists(), "Sibling Shop.uidsl must be exported alongside .rbxmx");
    let saved_dsl = std::fs::read_to_string(&out_uidsl).unwrap();
    assert!(saved_dsl.contains("missing_art"), "Saved .uidsl must contain original DSL");
    assert!(
        txt.contains("WARNING_missing_image_assets=[missing_art"),
        "Export must warn about image widgets missing rbxassetid://, got: {}",
        txt
    );

    // 2) Direct missing-asset validator check
    let (spec, _) = build_ui_from_dsl(dsl);
    let missing = find_missing_roblox_image_assets(&spec, &HashMap::new());
    assert_eq!(missing.len(), 1);
    assert!(missing[0].contains("missing_art"));

    let mut resolved_map = HashMap::new();
    resolved_map.insert("missing_art".to_string(), "rbxassetid://999888".to_string());
    assert!(find_missing_roblox_image_assets(&spec, &resolved_map).is_empty());

    let _ = std::fs::remove_dir_all(&tmp);
}
