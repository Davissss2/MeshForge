// Unit tests verifying 1:1 parity between `ui_exec` 2D preview and `roblox_ui_export` (.rbxmx + UIAnimator)
// Covers all P0 (#1-#7) and P1 (#8-#11) fixes.

use std::collections::HashMap;
use serde_json::json;

use crate::scene::SceneEngine;
use crate::textures::encode_png;
use crate::ui_maker::{
    adapt_spec_to_viewport_with_insets, audit_ui_spec, build_roblox_import_luau_with_options,
    build_ui_from_dsl, export_roblox_rbxmx_with_options, find_missing_roblox_image_assets,
    render_dual_roblox_preview_png_with_safe_area, render_ui_grid_rgba, RobloxUiExportOptions,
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
    // Default modal RootCanvas is transparent 1x1 without UICorner (no giant black frame or content shrink)
    let root_xml = extract_item_xml(&xml, "RootCanvas");
    assert!(root_xml.contains("<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>"));
    assert!(root_xml.contains("<float name=\"BackgroundTransparency\">1</float>"));
    assert!(!root_xml.contains("<S>0.025</S>"));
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

#[test]
fn image_scale_fit_9slice_and_aspect_audit() {
    let tmp = std::env::temp_dir().join(format!("mf_fit_slice_{}.png", std::process::id()));
    let (iw, ih) = (64usize, 32usize);
    let mut img = vec![0u8; iw * ih * 4];
    for y in 0..ih {
        for x in 0..iw {
            let i = (y * iw + x) * 4;
            let is_border = x < 4 || x >= iw - 4 || y < 4 || y >= ih - 4;
            let c = if is_border { [255u8, 0, 0] } else { [0, 102, 255] };
            img[i] = c[0];
            img[i + 1] = c[1];
            img[i + 2] = c[2];
            img[i + 3] = 255;
        }
    }
    std::fs::write(&tmp, encode_png(iw as u32, ih as u32, &img)).expect("write 64x32 png");
    let p_str = tmp.to_string_lossy().replace('\\', "/");

    let dsl = format!(
        "ui 400x200 mode=hud theme=clean_pro title=\"ScaleSliceTest\"\n\
         panel bg rect=0,0,400,200 bg=#00ff00 stroke=0 r=0 shadow=0\n\
         image img_fit rect=10,10,100,100 img=\"{p}\" shadow=0\n\
         image img_stretch rect=120,10,100,100 img=\"{p}\" scale=stretch shadow=0\n\
         image img_crop rect=230,10,60,60 img=\"{p}\" scale=crop shadow=0\n\
         image img_tile rect=300,10,80,80 img=\"{p}\" scale=tile shadow=0\n\
         image img_slice rect=10,120,180,60 img=\"{p}\" slice=8,8,8,8 shadow=0\n",
        p = p_str
    );
    let (spec, rep) = build_ui_from_dsl(&dsl);
    assert!(rep.warnings.is_empty(), "Unexpected warnings: {:?}", rep.warnings);

    // 1) Render verification: default `image` uses Fit (no cover-crop of left/right red borders!)
    let (w, _h, rgba) = render_ui_grid_rgba(&spec);
    let px = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // img_fit is 100x100 at (10,10); 2:1 source fits as 100x50 at y=35..85:
    // top letterbox (y=15) stays green #00ff00, left red border (x=12, y=60) is preserved (NOT cropped!)
    assert_eq!(px(60, 15), [0, 255, 0], "Fit mode must letterbox top/bottom instead of cover-cropping");
    let left_edge = px(12, 60);
    assert!(left_edge[0] >= 220 && left_edge[2] <= 30, "Fit mode must preserve left red border, got {:?}", left_edge);
    // img_slice stretched 180x60 at (10,120) must preserve crisp red border at (11,150) & blue center at (100,150)
    let sl_edge = px(11, 150);
    assert!(sl_edge[0] >= 220 && sl_edge[2] <= 30, "9-slice must preserve crisp left border, got {:?}", sl_edge);
    let sl_mid = px(100, 150);
    assert!(sl_mid[2] >= 220 && sl_mid[0] <= 30, "9-slice center must stay blue, got {:?}", sl_mid);

    // 2) Audit verification: img_fit & img_crop (>3% aspect mismatch) flagged; img_stretch, img_tile, img_slice NOT flagged!
    let audit = audit_ui_spec(&spec);
    let issues = audit["issues"].as_array().unwrap();
    let mismatch_ids: Vec<&str> = issues
        .iter()
        .filter(|it| it["kind"].as_str() == Some("image_aspect_mismatch"))
        .filter_map(|it| it["id"].as_str())
        .collect();
    assert!(mismatch_ids.contains(&"img_fit"), "img_fit must trigger image_aspect_mismatch: {:?}", mismatch_ids);
    assert!(!mismatch_ids.contains(&"img_stretch"), "stretch must not trigger aspect mismatch");
    assert!(!mismatch_ids.contains(&"img_tile"), "tile must not trigger aspect mismatch");
    assert!(!mismatch_ids.contains(&"img_slice"), "slice must not trigger aspect mismatch");

    // 3) .rbxmx verification: ScaleType tokens + SliceCenter (l,t,r,b -> [8,8,56,24]) + SliceScale=1
    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &RobloxUiExportOptions::default());
    assert!(extract_item_xml(&xml, "img_fit").contains("<token name=\"ScaleType\">3</token>"));
    assert!(extract_item_xml(&xml, "img_stretch").contains("<token name=\"ScaleType\">0</token>"));
    assert!(extract_item_xml(&xml, "img_crop").contains("<token name=\"ScaleType\">4</token>"));
    assert!(extract_item_xml(&xml, "img_tile").contains("<token name=\"ScaleType\">2</token>"));
    let slice_xml = extract_item_xml(&xml, "img_slice");
    assert!(slice_xml.contains("<token name=\"ScaleType\">1</token>"), "9-slice must emit ScaleType=1:\n{}", slice_xml);
    assert!(
        slice_xml.contains("<Rect2D name=\"SliceCenter\"><min><X>8</X><Y>8</Y></min><max><X>56</X><Y>24</Y></max></Rect2D>"),
        "slice=8,8,8,8 on 64x32 PNG must resolve to SliceCenter (8,8)-(56,24):\n{}",
        slice_xml
    );
    assert!(slice_xml.contains("<float name=\"SliceScale\">1</float>"), "9-slice must emit SliceScale=1:\n{}", slice_xml);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn panel_transparent_and_rrggbbaa_alpha_parity() {
    let dsl = r#"
ui 300x150 mode=hud theme=clean_pro title="PanelAlphaTest"
panel bg rect=0,0,300,150 bg=#00ff00 stroke=0 r=0 shadow=0
panel sel_ring rect=20,20,100,100 bg=#00000000 border=#eab354 stroke=6 r=12
panel glass_box rect=150,20,100,100 bg=#0000ff80 border=#ffffff stroke=2 r=8
"#;
    let (spec, _) = build_ui_from_dsl(dsl);
    let (w, _h, rgba) = render_ui_grid_rgba(&spec);
    let px = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };

    // sel_ring interior MUST stay pure green #00ff00 (NOT solid black!), while its 6px border is #eab354
    assert_eq!(px(70, 70), [0, 255, 0], "panel bg=#00000000 interior must be 100% transparent");
    let brd = px(22, 70);
    assert!(
        (225..=245).contains(&brd[0]) && (170..=190).contains(&brd[1]) && (74..=94).contains(&brd[2]),
        "panel border=#eab354 must still render, got {:?}",
        brd
    );

    // glass_box interior (#0000ff80 over #00ff00) must blend ~50% green + ~50% blue
    let mid = px(200, 70);
    assert!(
        mid[0] <= 10 && (115..=140).contains(&mid[1]) && (115..=140).contains(&mid[2]),
        "panel bg=#0000ff80 must alpha-blend over background, got {:?}",
        mid
    );

    // .rbxmx parity: sel_ring has BackgroundTransparency=1.000 + UICorner + UIStroke; glass_box has ~0.498
    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &RobloxUiExportOptions::default());
    let sel_xml = extract_item_xml(&xml, "sel_ring");
    assert!(sel_xml.contains("<float name=\"BackgroundTransparency\">1.000</float>"), "sel_ring:\n{}", sel_xml);
    assert!(sel_xml.contains("class=\"UICorner\""), "sel_ring with r=12 must emit UICorner");
    assert!(sel_xml.contains("class=\"UIStroke\""), "sel_ring with border/stroke must emit UIStroke");

    let glass_xml = extract_item_xml(&xml, "glass_box");
    assert!(glass_xml.contains("<float name=\"BackgroundTransparency\">0.498</float>"), "glass_box:\n{}", glass_xml);
}

#[test]
fn ui_exec_preview_bg_and_blur_never_exported_to_rbxmx() {
    let mut eng = SceneEngine::empty();
    let tmp = std::env::temp_dir().join(format!("mf_preview_bg_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let bg_png = tmp.join("world_shot.png");
    let out_png = tmp.join("preview.png");
    let out_luau = tmp.join("FloatModal.luau");
    let out_rbxmx = tmp.join("FloatModal.rbxmx");

    // 64x32 world screenshot: left half cyan (#00c8ff), right half magenta (#ff00c8)
    let mut wimg = vec![0u8; 64 * 32 * 4];
    for y in 0..32 {
        for x in 0..64 {
            let i = (y * 64 + x) * 4;
            let c = if x < 32 { [0u8, 200, 255] } else { [255, 0, 200] };
            wimg[i] = c[0];
            wimg[i + 1] = c[1];
            wimg[i + 2] = c[2];
            wimg[i + 3] = 255;
        }
    }
    std::fs::write(&bg_png, encode_png(64, 32, &wimg)).expect("write world_shot.png");

    let dsl = r#"
ui 256x128 mode=modal theme=clean_pro title="FloatingPetShop"
panel win rect=80,32,96,64 bg=#ffffff border=#222222 stroke=2 r=12
"#;
    let exec_req = json!({
        "jsonrpc": "2.0", "id": 10, "method": "tools/call",
        "params": {
            "name": "ui_exec",
            "arguments": {
                "ui_id": "preview_bg_sess",
                "reset": true,
                "dsl": dsl,
                "preview_bg": bg_png.to_string_lossy().to_string(),
                "preview_blur": 4,
                "path": out_png.to_string_lossy().to_string()
            }
        }
    });
    let _ = crate::mcp::handle_rpc_line(&mut eng, None, &exec_req.to_string()).unwrap();
    assert!(out_png.exists(), "preview.png must be written");

    // Decode preview.png and check outer-left (cyan), outer-right (magenta), center modal (white)
    let png_bytes = std::fs::read(&out_png).unwrap();
    let (pw, _ph, prgba) = crate::ui_maker::img_decode::decode_image_rgba(&png_bytes).unwrap();
    let ppx = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * pw + x) * 4) as usize;
        [prgba[i], prgba[i + 1], prgba[i + 2]]
    };
    let left_bg = ppx(10, 64);
    assert!(left_bg[0] <= 10 && left_bg[1] >= 190 && left_bg[2] >= 240, "Left preview_bg must be cyan, got {:?}", left_bg);
    let right_bg = ppx(245, 64);
    assert!(right_bg[0] >= 240 && right_bg[1] <= 10 && right_bg[2] >= 190, "Right preview_bg must be magenta, got {:?}", right_bg);
    // Seam at x=128, y=10 (above modal) should be blurred between cyan and magenta (both R > 40 and G > 40)
    let seam = ppx(128, 10);
    assert!(seam[0] >= 40 && seam[1] >= 40, "preview_blur=4 must soften world seam, got {:?}", seam);

    // Export .rbxmx from same session -> preview_bg MUST NOT appear in .rbxmx!
    let exp_req = json!({
        "jsonrpc": "2.0", "id": 11, "method": "tools/call",
        "params": {
            "name": "roblox_ui_export",
            "arguments": {
                "ui_id": "preview_bg_sess",
                "mode": "modal",
                "out_luau": out_luau.to_string_lossy().to_string(),
                "out_rbxmx": out_rbxmx.to_string_lossy().to_string()
            }
        }
    });
    let exp_res = crate::mcp::handle_rpc_line(&mut eng, None, &exp_req.to_string()).unwrap();
    let exp_txt = exp_res["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(!exp_txt.contains("WARNING_missing_image_assets"), "preview_bg must not trigger missing-asset warning: {}", exp_txt);
    let rbxmx = std::fs::read_to_string(&out_rbxmx).unwrap();
    assert!(
        !rbxmx.contains("world_shot") && !rbxmx.contains("class=\"ImageLabel\""),
        "preview_bg must NEVER be exported to .rbxmx"
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn studio_live_parity_six_bugs_regression() {
    let dsl = r#"
ui 1920x1080 mode=modal theme=clean_pro title="QuestModal"
panel ModalCard rect=460,210,1000,660 bg=#0f172a,#1e293b border=#38bdf8 stroke=2 r=16 shadow=0
panel TitlePlaque rect=660,176,600,68 bg=#1d4ed8,#1e40af border=#93c5fd stroke=2 r=14 shadow=0 text="DAILY QUESTS" fg=#ffffff align=center font=black font_px=34
hstack HeaderRow rect=484,244,952,58 gap=12 pad=0 {
    panel CloseSpacer w=54 h=54 bg=transparent
    text HeaderTitle "COMPLETE MISSIONS" w=780 h=48 font=bold font_px=26 align=center fg=#e2e8f0
    panel CloseSpacerR w=54 h=54 bg=transparent
}
hstack ActionRow rect=500,340,920,84 gap=16 pad=12 bg=#1e293b,#0f172a border=#64748b stroke=3 r=12 clickable=true {
    text RowLabel "DEFEAT 10 SLIMES" w=600 h=48 font=bold font_px=24 align=left fg=#f8fafc
    badge RowReward "+500 GOLD" w=220 h=44 bg=#f59e0b,#d97706 fg=#0f172a r=10
}
vstack ClickCol rect=500,450,400,120 gap=8 pad=8 bg=#1e293b border=#475569 stroke=2 r=10 clickable=true {
    text ColTitle "BONUS" w=360 h=40 font=bold font_px=22 align=left fg=#ffffff
}
panel ClickBox rect=940,450,480,120 bg=#1e293b border=#38bdf8 stroke=2 r=10 clickable=true
panel CloseHex rect=1400,180,88,88 path="M 44 0 L 84 22 L 84 66 L 44 88 L 4 66 L 4 22 Z" bg=#ef4444,#b91c1c border=#fecaca stroke=2
text CloseX "X" rect=1400,180,88,88 font=black font_px=34 align=center fg=#ffffff
btn ClaimBtn "CLAIM REWARD" rect=780,760,360,64 bg=#22c55e,#16a34a border=#bbf7d0 stroke=2 r=16 shadow=0 fg=#052e16
"#;
    let (spec, rep) = build_ui_from_dsl(dsl);
    assert!(rep.warnings.is_empty(), "unexpected DSL warnings: {:?}", rep.warnings);

    // --- BUG #1: modal_centered RootCanvas transparent 1x1 + no UICorner + Refs.ModalBackdrop ---
    let view_opts = RobloxUiExportOptions {
        view_module: true,
        layout_mode: Some("modal".into()),
        ..Default::default()
    };
    let luau = build_roblox_import_luau_with_options(&spec, 1920, 1080, &HashMap::new(), &view_opts);
    assert!(
        luau.contains("root = makeEl(\"Frame\", \"RootCanvas\", gui, 0.5, 0.5, 1, 1, 1, false)"),
        "modal RootCanvas must be Size=(1,1):\n{}",
        luau
    );
    assert!(
        luau.contains("root.BackgroundTransparency = 1"),
        "modal RootCanvas must have BackgroundTransparency = 1"
    );
    assert!(
        !luau.contains("addCorner(root, 0.03)") && !luau.contains("0.82, 0.84"),
        "modal RootCanvas must NOT emit 0.82x0.84 or addCorner(root, 0.03)"
    );
    assert!(
        luau.contains("local backdrop = makeEl(\"Frame\", \"ModalBackdrop\", bdGui, 0.5, 0.5, 1, 1, 0, true)"),
        "ModalBackdrop must be full-screen 1x1 with Active=true inside companion bdGui"
    );
    assert!(
        luau.contains("bdGui.IgnoreGuiInset = true")
            && luau.contains("bdGui.ScreenInsets = Enum.ScreenInsets.None")
            && luau.contains("bdGui.DisplayOrder = gui.DisplayOrder - 1")
            && luau.contains("if backdropGui and backdropGui.Parent then backdropGui:Destroy() end"),
        "Companion backdrop ScreenGui must use IgnoreGuiInset=true, ScreenInsets.None, DisplayOrder-1, and destroy in View.Destroy"
    );
    assert!(
        luau.contains("Refs.ModalBackdrop = modalBackdrop"),
        "View module must export Refs.ModalBackdrop"
    );

    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &RobloxUiExportOptions::default());
    let root_xml = extract_item_xml(&xml, "RootCanvas");
    assert!(root_xml.contains("<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>"));
    assert!(root_xml.contains("<float name=\"BackgroundTransparency\">1</float>"));
    assert!(!root_xml.contains("<S>0.025</S>"));
    let bd_xml = extract_item_xml(&xml, "ModalBackdrop");
    assert!(bd_xml.contains("<XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO>"));
    assert!(bd_xml.contains("<bool name=\"Active\">true</bool>"));

    // --- BUG #2: bg=transparent spacer without border/stroke emits ZERO stroke/bevel/corner ---
    let extract_luau_block = |needle: &str| -> String {
        let pos = luau.find(needle).unwrap_or_else(|| panic!("missing '{}' in luau", needle));
        let start = luau[..pos].rfind("do\n").unwrap_or(0);
        let tail = &luau[pos..];
        let end = tail.find("\n  end\n").or_else(|| tail.find("\nend\n")).unwrap_or(tail.len());
        luau[start..pos + end].to_string()
    };
    let spacer_block = extract_luau_block("\"CloseSpacer\"");
    assert!(
        spacer_block.contains("BackgroundTransparency = 1"),
        "CloseSpacer must be transparent:\n{}",
        spacer_block
    );
    assert!(
        !spacer_block.contains("addStroke(")
            && !spacer_block.contains("addInnerBevel(")
            && !spacer_block.contains("addCorner(")
            && !spacer_block.contains("addGrad(")
            && !spacer_block.contains("addDropShadow("),
        "CloseSpacer must NOT emit ghost box stroke/bevel/corner/grad/shadow:\n{}",
        spacer_block
    );
    let spacer_xml = extract_item_xml(&xml, "CloseSpacer");
    assert!(spacer_xml.contains("<float name=\"BackgroundTransparency\">1.000</float>"));
    assert!(!spacer_xml.contains("class=\"UIStroke\"") && !spacer_xml.contains("class=\"UICorner\""));

    // --- BUG #3: UIStroke ScaledSize calibrated proportionally (0.004..0.025) ---
    assert!(
        luau.contains("local maxTh = if mode == Enum.ApplyStrokeMode.Contextual then 0.08 else 0.025")
            && luau.contains("math.clamp(thickScale, 0.004, maxTh)"),
        "addStroke helper must clamp Border thickness to 0.004..0.025"
    );
    let modal_block = extract_luau_block("\"ModalCard\"");
    assert!(
        modal_block.contains("0.0040, Enum.ApplyStrokeMode.Border"),
        "ModalCard stroke=2 on 1000x660 must export 0.0040:\n{}",
        modal_block
    );
    let clickbox_block = extract_luau_block("\"ClickBox\"");
    assert!(
        clickbox_block.contains("0.0167, Enum.ApplyStrokeMode.Border"),
        "ClickBox stroke=2 on 480x120 must export 0.0167:\n{}",
        clickbox_block
    );
    let action_block = extract_luau_block("\"ActionRow\"");
    assert!(
        action_block.contains("0.0250, Enum.ApplyStrokeMode.Border"),
        "ActionRow stroke=3 on 920x84 must cap at 0.0250:\n{}",
        action_block
    );

    // --- BUG #4: hstack/vstack/panel with clickable=true export as TextButton ---
    assert!(
        action_block.contains("makeEl(\"TextButton\", \"ActionRow\"")
            && action_block.contains(".Text = \"\"; ")
            && action_block.contains(".AutoButtonColor = false")
            && action_block.contains("UIListLayout"),
        "clickable hstack must export as TextButton + AutoButtonColor=false + UIListLayout:\n{}",
        action_block
    );
    let col_block = extract_luau_block("\"ClickCol\"");
    assert!(
        col_block.contains("makeEl(\"TextButton\", \"ClickCol\"")
            && col_block.contains(".AutoButtonColor = false")
            && col_block.contains("UIListLayout"),
        "clickable vstack must export as TextButton + UIListLayout:\n{}",
        col_block
    );
    assert!(
        clickbox_block.contains("makeEl(\"TextButton\", \"ClickBox\"")
            && clickbox_block.contains(".AutoButtonColor = false"),
        "clickable panel must export as TextButton:\n{}",
        clickbox_block
    );

    // --- BUG #5A: SVG path coordinates rescale to mobile 844x390 (no 2.5x explosion) ---
    let mob_spec = adapt_spec_to_viewport_with_insets(&spec, 844, 390, "mobile_landscape", (44, 44, 44, 21));
    let hex_mob = mob_spec.layers.iter().find(|l| l.id == "CloseHex").expect("CloseHex layer");
    assert!(
        hex_mob.w <= 42 && hex_mob.h <= 36,
        "CloseHex must shrink proportionally on mobile, got {}x{}",
        hex_mob.w, hex_mob.h
    );
    let nums: Vec<f32> = hex_mob
        .path_data
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok())
        .collect();
    assert!(!nums.is_empty(), "scaled path_data must have vertices");
    let max_coord = nums.iter().copied().fold(0.0f32, f32::max);
    assert!(
        max_coord <= (hex_mob.w.max(hex_mob.h) as f32 + 1.0),
        "CloseHex path_data exploded on mobile (max_coord={} vs {}x{}): '{}'",
        max_coord, hex_mob.w, hex_mob.h, hex_mob.path_data
    );
    let (mw, _mh, mrgba) = render_ui_grid_rgba(&mob_spec);
    let probe_x = (hex_mob.x + hex_mob.w + 18).min(mw as i32 - 2) as u32;
    let probe_y = (hex_mob.y + hex_mob.h + 18).min(388) as u32;
    let pi = ((probe_y * mw + probe_x) * 4) as usize;
    assert!(
        !(mrgba[pi] > 180 && mrgba[pi + 1] < 90 && mrgba[pi + 2] < 90),
        "CloseHex leaked red outside its mobile bbox at ({},{}): {:?}",
        probe_x, probe_y, &mrgba[pi..pi + 3]
    );

    // --- BUG #5B: rounded btn bottom corners have NO dark bevel corner leak ---
    let dsl_btn = r#"
ui 240x120 mode=hud theme=clean_pro title="BevelCornerTest"
panel bg rect=0,0,240,120 bg=#ffffff stroke=0 r=0 shadow=0
btn pill "OK" rect=20,20,200,80 bg=#4ade80,#4ade80 stroke=0 r=24 shadow=0 fg=#ffffff
"#;
    let (btn_spec, _) = build_ui_from_dsl(dsl_btn);
    let (bw, _bh, brgba) = render_ui_grid_rgba(&btn_spec);
    let px = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * bw + x) * 4) as usize;
        [brgba[i], brgba[i + 1], brgba[i + 2]]
    };
    let corner_inside = px(28, 92);
    let corner_outside = px(21, 98);
    assert_eq!(corner_outside, [255, 255, 255], "outside rounded btn corner must remain clean white bg");
    assert!(
        corner_inside[1] >= 195,
        "bottom-left rounded btn corner must not have dark bevel smudge, got {:?}",
        corner_inside
    );

    // --- BUG #6: ui_exec(dual_preview=true, safe_area="roblox") simulates CoreUISafeInsets ---
    let dsl_hud = r#"
ui 1920x1080 mode=hud theme=clean_pro title="SafeInsetHUD"
panel TopBarCard rect=24,18,420,64 bg=#0f172a border=#38bdf8 stroke=2 r=12 text="HP 100%" fg=#f8fafc
panel BottomCard rect=24,990,420,68 bg=#0f172a border=#38bdf8 stroke=2 r=12 text="XP 50%" fg=#f8fafc
"#;
    let (hud_spec, _) = build_ui_from_dsl(dsl_hud);
    let (_png_sa, rep_sa) = render_dual_roblox_preview_png_with_safe_area(&hud_spec, Some("roblox"));
    assert_eq!(rep_sa["core_ui_safe_insets"], json!(true));
    assert_eq!(rep_sa["desktop"]["topbar_collisions"].as_array().unwrap().len(), 0, "CoreUISafeInsets desktop collisions: {}", rep_sa);
    assert_eq!(rep_sa["mobile"]["topbar_collisions"].as_array().unwrap().len(), 0, "CoreUISafeInsets mobile collisions: {}", rep_sa);
    assert_eq!(rep_sa["pass"], json!(true), "CoreUISafeInsets dual preview must pass without fake off=108,166: {}", rep_sa);

    let mut eng = SceneEngine::empty();
    let rpc = json!({
        "jsonrpc": "2.0", "id": 601, "method": "tools/call",
        "params": {
            "name": "ui_exec",
            "arguments": {
                "dsl": dsl_hud,
                "reset": true,
                "dual_preview": true,
                "safe_area": "roblox"
            }
        }
    });
    let resp = crate::mcp::handle_rpc_line(&mut eng, None, &rpc.to_string()).expect("ui_exec response");
    let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(
        text.contains("pass=true") && text.contains("\"core_ui_safe_insets\": true"),
        "MCP ui_exec(dual_preview=true, safe_area='roblox') must simulate CoreUISafeInsets and pass:\n{}",
        text
    );

    let dsl_overflow = r#"
ui 1920x1080 mode=hud theme=clean_pro title="OverflowHUD"
panel OutOfBounds rect=100,-40,300,60 bg=#ef4444 border=#ffffff stroke=2 r=8 text="OOB" fg=#ffffff
"#;
    let (oob_spec, _) = build_ui_from_dsl(dsl_overflow);
    let (_png_oob, rep_oob) = render_dual_roblox_preview_png_with_safe_area(&oob_spec, Some("roblox"));
    assert!(
        !rep_oob["desktop"]["topbar_collisions"].as_array().unwrap().is_empty(),
        "negative-Y layer must still trigger desktop TopBar collision under CoreUISafeInsets"
    );
}

#[test]
fn companion_backdrop_screengui_rasterized_shapes_and_fontface_hygiene() {
    let mut eng = SceneEngine::empty();
    let tmp = std::env::temp_dir().join(format!("mf_shapes_backdrop_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let out_luau = tmp.join("QuestModalView.luau");
    let out_rbxmx = tmp.join("QuestModal.rbxmx");

    let dsl = r#"
ui 1920x1080 mode=modal theme=clean_pro title="QuestModal"
display_order 10
panel BevelPlaque rect=660,180,600,72 bg=#1d4ed8,#1e40af border=#93c5fd stroke=2 cut=14 text="DAILY QUESTS" fg=#ffffff align=center font=black font_px=34
hstack ClickRow rect=500,320,920,84 gap=16 pad=12 bg=#1e293b,#0f172a border=#64748b stroke=2 r=12 clickable=true {
    text RowLabel "SLAY 10 SLIMES" w=600 h=48 font=bold font_px=24 align=left fg=#f8fafc
}
panel CloseHex rect=1400,180,88,88 path="M 44 0 L 84 22 L 84 66 L 44 88 L 4 66 L 4 22 Z" bg=#ef4444,#b91c1c border=#fecaca stroke=2 clickable=true
btn CutBtn "CLAIM" rect=780,740,360,68 bg=#22c55e,#16a34a border=#bbf7d0 stroke=2 cut=12 fg=#052e16
"#;

    // 1. Export via MCP with rasterize_shapes=true
    let req = json!({
        "jsonrpc": "2.0", "id": 701, "method": "tools/call",
        "params": {
            "name": "roblox_ui_export",
            "arguments": {
                "dsl": dsl,
                "mode": "modal",
                "view_module": true,
                "rasterize_shapes": true,
                "assets": { "CloseHex": "rbxassetid://777111" },
                "out_dir": tmp.to_string_lossy().to_string(),
                "out_luau": out_luau.to_string_lossy().to_string(),
                "out_rbxmx": out_rbxmx.to_string_lossy().to_string()
            }
        }
    });
    let resp = crate::mcp::handle_rpc_line(&mut eng, None, &req.to_string()).expect("export response");
    let txt = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(txt.contains("shapes=["), "response must list rasterized shapes:\n{}", txt);

    // 2. Verify transparent PNG silhouettes were written to out_dir/shapes/<id>.png
    let shapes_dir = tmp.join("shapes");
    for name in ["CloseHex.png", "BevelPlaque.png", "CutBtn.png"] {
        let p = shapes_dir.join(name);
        assert!(p.exists(), "expected rasterized shape PNG '{}'", p.display());
        let bytes = std::fs::read(&p).unwrap();
        let (w, h, rgba) = crate::ui_maker::decode_png_rgba(&bytes).expect("valid PNG");
        assert!(w >= 64 && h >= 64, "{} too small: {}x{}", name, w, h);
        // Top-left corner (0,0) of hexagon / chamfered cut shape MUST be transparent (alpha == 0)
        assert_eq!(rgba[3], 0, "{} corner (0,0) must have alpha=0 for clean silhouette", name);
        // Center pixel MUST be opaque (alpha >= 250)
        let ci = (((h / 2) * w + (w / 2)) * 4) as usize;
        assert!(rgba[ci + 3] >= 250, "{} center must be opaque, got alpha={}", name, rgba[ci + 3]);
    }

    // 3. Verify Luau companion backdrop ScreenGui, rasterized shapes, and FontFace hygiene
    let luau = std::fs::read_to_string(&out_luau).unwrap();
    assert!(luau.contains("local bdGuiName = GUI_NAME .. \"_Backdrop\""));
    assert!(luau.contains("bdGui.IgnoreGuiInset = true"));
    assert!(luau.contains("bdGui.ScreenInsets = Enum.ScreenInsets.None"));
    assert!(luau.contains("bdGui.DisplayOrder = gui.DisplayOrder - 1"));
    assert!(luau.contains("Refs.ModalBackdrop = modalBackdrop"));
    assert!(luau.contains("if backdropGui and backdropGui.Parent then backdropGui:Destroy() end"));

    // CloseHex -> ImageButton with resolved asset URL + MFShapePng attr (not invisible Frame!)
    assert!(
        luau.contains("makeEl(\"ImageButton\", \"CloseHex\"")
            && luau.contains("resolveImg(\"rbxassetid://777111\")")
            && luau.contains("SetAttribute(\"MFShapePng\", \"shapes/CloseHex.png\")"),
        "CloseHex must export as ImageButton with MFShapePng and resolved asset:\n{}",
        luau
    );
    // BevelPlaque & CutBtn -> transparent container + ShapeArt ImageLabel + MFShapePng
    assert!(
        luau.contains("SetAttribute(\"MFShapePng\", \"shapes/BevelPlaque.png\")")
            && luau.contains("SetAttribute(\"MFShapePng\", \"shapes/CutBtn.png\")")
            && luau.contains("makeEl(\"ImageLabel\", \"ShapeArt\""),
        "BevelPlaque & CutBtn must emit ShapeArt + MFShapePng when rasterize_shapes=true:\n{}",
        luau
    );
    // Bonus hygiene: every TextButton with Text="" assigns FontFace = THEME_FONT (never Legacy default)
    for line in luau.lines() {
        if line.contains(".Text = \"\"") && !line.contains("PlaceholderText") {
            assert!(
                line.contains("FontFace = THEME_FONT"),
                "Empty-text TextButton line missing FontFace = THEME_FONT:\n{}",
                line
            );
        }
    }

    // 4. Verify .rbxmx companion backdrop ScreenGui (IgnoreGuiInset=true, ScreenInsets=0, DisplayOrder=9)
    let xml = std::fs::read_to_string(&out_rbxmx).unwrap();
    let bd_gui = extract_item_xml(&xml, "QuestModal_Backdrop");
    assert!(bd_gui.contains("<bool name=\"IgnoreGuiInset\">true</bool>"));
    assert!(bd_gui.contains("<token name=\"ScreenInsets\">0</token>"));
    assert!(bd_gui.contains("<int name=\"DisplayOrder\">9</int>"));
    assert!(bd_gui.contains("<string name=\"Name\">ModalBackdrop</string>"));

    // 5. Verify rasterize_shapes=false still rasterizes `path="M..."` (CloseHex) but NOT `cut=N`
    let tmp2 = tmp.join("no_cut");
    let out_luau2 = tmp2.join("NoCut.luau");
    let req2 = json!({
        "jsonrpc": "2.0", "id": 702, "method": "tools/call",
        "params": {
            "name": "roblox_ui_export",
            "arguments": {
                "dsl": dsl,
                "mode": "modal",
                "rasterize_shapes": false,
                "out_dir": tmp2.to_string_lossy().to_string(),
                "out_luau": out_luau2.to_string_lossy().to_string()
            }
        }
    });
    let _ = crate::mcp::handle_rpc_line(&mut eng, None, &req2.to_string()).expect("export2");
    assert!(tmp2.join("shapes").join("CloseHex.png").exists(), "vector path must ALWAYS rasterize");
    assert!(!tmp2.join("shapes").join("BevelPlaque.png").exists(), "cut=N must NOT rasterize when rasterize_shapes=false");

    let _ = std::fs::remove_dir_all(&tmp);
}
