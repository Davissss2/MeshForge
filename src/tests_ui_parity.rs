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
            i += xml[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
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
    assert!(title_xml.contains("<float name=\"Thickness\">0.0833</float>"), "stroke=6 / font_px=72 = 0.0833:\n{}", title_xml);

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
        luau.contains("root = makeEl(\"Frame\", \"QuestModal\", gui, 0.5, 0.5, 1, 1, 1, false)"),
        "modal exact root must be Size=(1,1):\n{}",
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

    // --- BUG #3: UIStroke ScaledSize calibrated proportionally ---
    assert!(
        luau.contains("local maxTh = if mode == Enum.ApplyStrokeMode.Contextual then 0.076 else 0.24")
            && luau.contains("math.clamp(thickScale, 0.004, maxTh)"),
        "addStroke helper must clamp Border thickness proportionally"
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
        action_block.contains("0.0357, Enum.ApplyStrokeMode.Border"),
        "ActionRow stroke=3 on 920x84 must export exact 3/84=0.0357:\n{}",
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
        text.contains("pass=true") && (text.contains("\"core_ui_safe_insets\":true") || text.contains("\"core_ui_safe_insets\": true")),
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

#[test]
fn uidsl_to_roblox_1to1_parity_all_9_improvements() {
    // Tests Requirements #1-#6 and #9 in one comprehensive DSL + Luau + RBXMX + 2D preview + ui_audit check
    let dsl = r#"
token $font nunito
ui 1920x1080 mode=modal theme=anime_jjs title="CafeShop"
panel AwningHeader rect=160,60,1600,90 bg=#E6533C,#FFF7EA pat=stripes r=18 stroke=3 border=#3a1c0e gloss=true lip=#B93822
hstack HeaderRow rect=180,170,1560,64 pad=10 gap=12 bg=#FFF7EA,#F3DEC0 border=#3a1c0e r=16 gloss=true lip=#D6B892 {
    panel HeaderPlate "CAFE MENU" w=auto h=44 bg=#3a1c0e,#241109 fg=#ffffff font=$font font_px=26 r=14 align=center
    badge OpenDot "ON" w=44 h=44 aspect=1:1 bg=#22c55e,#15803d fg=#ffffff r=99
    btn CloseBtn "✕" w=60 h=60 aspect=1:1 bg=#ef4444,#b91c1c fg=#ffffff r=99 gloss=true lip=#7f1d1d
}
vstack Sidebar rect=180,260,120,320 pad=10 gap=10 bg=#241109,#180b06 r=14 {
    btn OpenBuildBtn "BUILD" w=120 h=120 aspect=1:1 bg=#f59e0b,#d97706 fg=#ffffff r=16
    image BadgeArt w=80 h=80 aspect=4:3 asset=rbxassetid://555111
}
zstack ActionSlot rect=400,260,96,96 {
    btn ActionBtn "" w=96 h=96 bg=#3b82f6,#1d4ed8 r=18 icon=close fg=#ffffff
    badge AlertPip "!" w=28 h=28 aspect=1:1 anchor=tr off=8,-8 bg=#ef4444,#b91c1c fg=#ffffff r=99
    badge KeyF "F" w=30 h=30 aspect=1:1 anchor=bl off=-4,4 bg=#1e293b,#0f172a fg=#ffffff r=8 hide_on_touch=true
}
zstack StreakTrack rect=400,400,420,44 {
    bar StreakBar "" val=0.65 accent=#f59e0b border=#3a1c0e r=14 gloss=true lip=#b45309
    text StreakLabel "STREAK x5" anchor=center w=220 h=32 fg=#ffffff font_px=22 align=center
}
text TofuWarn "★ PREMIUM 🔥" rect=400,480,320,48 fg=#ffffff font_px=24
"#;
    let (spec, rep) = build_ui_from_dsl(dsl);
    assert!(rep.warnings.is_empty(), "Unexpected DSL warnings: {:?}", rep.warnings);

    // #6c: `w=auto` computes snug width for HeaderPlate (compact, not full flex width)
    let plate = spec.layers.iter().find(|l| l.id == "HeaderPlate").expect("HeaderPlate");
    assert!(plate.w >= 100 && plate.w < 450, "HeaderPlate w=auto must be snug, got w={}", plate.w);

    // #3c: ui_audit flags unsupported Roblox glyphs (`✕`, `★`, `🔥`)
    let aud = audit_ui_spec(&spec);
    assert_eq!(aud["roblox_audit"]["roblox_glyphs_ok"], json!(false), "ui_audit must flag unsupported Roblox glyphs");
    let gw = aud["roblox_audit"]["unsupported_glyph_warnings"].as_array().expect("unsupported_glyph_warnings");
    assert!(gw.iter().any(|w| w["id"] == "CloseBtn"), "CloseBtn ✕ should be flagged in glyph warnings");
    assert!(gw.iter().any(|w| w["id"] == "TofuWarn"), "TofuWarn ★/🔥 should be flagged in glyph warnings");

    // #4 2D preview renders alternating stripes on AwningHeader
    let (pw, _ph, rgba) = render_ui_grid_rgba(&spec);
    let mut saw_reddish = false;
    let mut saw_cream = false;
    for sx in (180..600).step_by(4) {
        let i = ((105 * pw + sx) * 4) as usize;
        let (r, g, b) = (rgba[i], rgba[i + 1], rgba[i + 2]);
        if r > 180 && g < 130 { saw_reddish = true; }
        if r > 200 && g > 200 && b > 180 { saw_cream = true; }
    }
    assert!(saw_reddish && saw_cream, "AwningHeader pat=stripes 2D preview must alternate red & cream stripes");

    // Export ViewModule with theme_module to validate #1-#6 and #9 (--!strict)
    let opts = RobloxUiExportOptions {
        layout_mode: Some("modal".into()),
        view_module: true,
        theme_module: Some("UIStyle".into()),
        ..Default::default()
    };
    let luau = build_roblox_import_luau_with_options(&spec, 1920, 1080, &HashMap::new(), &opts);

    // #3a: THEME_FONT respects token `$font nunito` (even though theme=anime_jjs defaults to Montserrat!)
    assert!(
        luau.contains("local THEME_FONT = Font.new(\"rbxasset://fonts/families/Nunito.json\", Enum.FontWeight.ExtraBold)"),
        "THEME_FONT must honor $font=nunito instead of hardcoding Montserrat:\n{}",
        &luau[..luau.len().min(1200)]
    );

    // #1: aspect=W:H emits addAspect on btn, badge, image with DominantAxis.Height in hstack & Width in vstack
    assert!(luau.contains("local function addAspect("), "must emit addAspect helper");
    assert!(luau.contains("1.0000, Enum.DominantAxis.Height)"), "hstack children (CloseBtn/OpenDot) must use DominantAxis.Height");
    assert!(luau.contains("1.0000, Enum.DominantAxis.Width)"), "vstack child (OpenBuildBtn) must use DominantAxis.Width");
    assert!(luau.contains("1.3333, Enum.DominantAxis.Width)"), "image aspect=4:3 must emit 1.3333");

    // #2: Padded parent children NEVER have Scale > 1.0 (check CloseBtn & OpenBuildBtn args)
    for target_name in ["\"CloseBtn\"", "\"OpenBuildBtn\"", "\"OpenDot\""] {
        let line = luau.lines().find(|l| l.contains(target_name) && (l.contains("mkBtn(") || l.contains("mkTxt(")))
            .unwrap_or_else(|| panic!("Missing line for {}", target_name));
        let args_part = line.split_once(target_name).unwrap().1;
        let nums: Vec<f32> = args_part.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
        // nums[0]=cx, nums[1]=cy, nums[2]=ws, nums[3]=hs
        assert!(nums.len() >= 4, "Expected numeric scale args in: {}", line);
        assert!(nums[2] <= 1.0001 && nums[3] <= 1.0001, "{} Scale exceeded 1.0: ws={}, hs={} in {}", target_name, nums[2], nums[3], line);
    }

    // #3b: CloseBtn ("✕") and ActionBtn (icon=close) emit addCloseX (2 rotated Frames ±45°) and NO tofu "✕" text!
    assert!(luau.contains("local function addCloseX("), "must emit addCloseX vector helper");
    assert!(luau.contains("addCloseX("), "must call addCloseX for CloseBtn / icon=close");
    assert!(!luau.contains("\"✕\""), "CloseBtn must NOT emit raw tofu ✕ string into Luau");

    // #4: pat=stripes emits addStripes with ClipsDescendants=true and vertical UIGradient volume
    assert!(luau.contains("local function addStripes(") && luau.contains("clip.ClipsDescendants = true"), "pat=stripes must emit ClipsDescendants stripe container");
    assert!(luau.contains("addStripes("), "AwningHeader must call addStripes");

    // #5: mkBar uses AnchorPoint (0, 0.5), Position (0, 0.5), Size (clampedPct, 1) + ViewHandle exposes SetBar
    assert!(luau.contains("fl.AnchorPoint = Vector2.new(0, 0.5); fl.Position = UDim2.fromScale(0, 0.5)"), "mkBar Fill must anchor left (0, 0.5)");
    assert!(luau.contains("fl.Size = UDim2.fromScale(clampedPct, 1)"), "mkBar Fill must size by clampedPct");
    assert!(luau.contains("SetBar: (refName: string, ratio: number) -> ()"), "ViewHandle must declare SetBar");

    // #6a: zstack emits protruding AlertPip and hide_on_touch KeyF with UserInputService check
    assert!(luau.contains("local UserInputService = game:GetService(\"UserInputService\")"), "hide_on_touch must import UserInputService");
    assert!(luau.contains("SetAttribute(\"HideOnTouch\", true)") && luau.contains("UserInputService.TouchEnabled"), "hide_on_touch must guard visibility on touch");

    // #6b: gloss=true and lip=#hex live inside BgFill, and HeaderRow isolates UIListLayout inside Content frame
    assert!(luau.contains("local function addGloss(") && luau.contains("local function addLip("), "must emit addGloss and addLip helpers");
    assert!(luau.contains("makeEl(\"Frame\", \"Content\""), "layout panel with BgFill must isolate UIListLayout in separate Content frame");

    // #9: --!strict Luau typing on helpers, addStroke, and _loadThemeModule
    assert!(luau.contains("--!strict"), "ViewModule must start with --!strict");
    assert!(luau.contains("local function mkBtn(nm: string, p: Instance"), "mkBtn parameters must be strictly typed");
    assert!(luau.contains("local function mkTxt(nm: string, p: Instance"), "mkTxt parameters must be strictly typed");
    assert!(luau.contains("local function mkBar(nm: string, p: Instance"), "mkBar parameters must be strictly typed");
    assert!(luau.contains("return (require :: any)(cur)"), "_loadThemeModule must use safe strict cast on dynamic require");
    assert!(luau.contains("(s :: any).StrokeSizingMode"), "addStroke must use safe strict cast for StrokeSizingMode");
    assert!(luau.contains("BackdropGui: ScreenGui?"), "ViewHandle must include BackdropGui to match returned table");

    // Also verify RBXMX emits UIAspectRatioConstraint, CloseIcon, and left-anchored Bar Fill
    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &opts);
    let close_xml = extract_item_xml(&xml, "CloseBtn");
    assert!(close_xml.contains("class=\"UIAspectRatioConstraint\""), "RBXMX CloseBtn must emit UIAspectRatioConstraint");
    assert!(close_xml.contains("<token name=\"DominantAxis\">1</token>"), "RBXMX hstack CloseBtn must use DominantAxis=1 (Height)");
    assert!(close_xml.contains("CloseIcon") && close_xml.contains("<float name=\"Rotation\">45</float>"), "RBXMX CloseBtn must emit native vector X");
    let bar_xml = extract_item_xml(&xml, "StreakBar");
    assert!(bar_xml.contains("<Vector2 name=\"AnchorPoint\"><X>0</X><Y>0.5</Y></Vector2>"), "RBXMX bar Fill must anchor left (0, 0.5)");
}

#[test]
fn roblox_ui_bundle_shared_gui_and_nondestructive_asset_ids_merge() {
    let tmp = std::env::temp_dir().join(format!("mf_bundle_assets_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let shared_dir = tmp.join("src").join("Shared");
    std::fs::create_dir_all(&shared_dir).unwrap();

    // #8: Pre-populate a realistic multi-section AssetIds.luau
    let asset_path = shared_dir.join("AssetIds.luau");
    let initial_assets = r#"--!strict
-- Project Master Asset Registry
local AssetIds = {
	TerrainPBR = {
		CafeFloor = "rbxassetid://1001",
		WoodWall = "rbxassetid://1002",
	},
	VFX = {
		SteamPuff = "rbxassetid://2001",
	},
	Audio = {
		EspressoPull = "rbxassetid://3001",
	},
	RecipeIcons = {
		MatchaLatte = "rbxassetid://4001",
	},
	UI = {
		LegacyCoin = "rbxassetid://5001",
	},
}

return AssetIds
"#;
    std::fs::write(&asset_path, initial_assets).unwrap();

    // #7 + #8: Export HUD + 2 Modals in ONE bundle via MCP `roblox_ui_export` with `polaris_root` + `shared_gui`
    let mut eng = SceneEngine::empty();
    let hud_dsl = "ui 1920x1080 mode=hud font=nunito title=\"HUD\"\nbar EnergyBar \"100%\" rect=40,40,260,36 val=0.8 accent=#22c55e\nimage CoinIco rect=320,40,40,40 asset=rbxassetid://9001";
    let shop_dsl = "ui 1920x1080 mode=modal font=nunito title=\"ShopModal\"\nbtn CloseShop \"✕\" rect=1760,40,64,64 aspect=1:1 bg=#ef4444,#b91c1c fg=#ffffff";
    let build_dsl = "ui 1920x1080 mode=modal font=nunito title=\"BuildModal\"\nbtn CloseBuild \"✕\" rect=1760,40,64,64 aspect=1:1 bg=#ef4444,#b91c1c fg=#ffffff";
    let out_bundle = tmp.join("src").join("Client").join("UI").join("CafeRushBundle.luau");

    let req = json!({
        "jsonrpc": "2.0", "id": 801, "method": "tools/call",
        "params": {
            "name": "roblox_ui_export",
            "arguments": {
                "polaris_root": tmp.to_string_lossy().to_string(),
                "shared_gui": "CafeRushUI",
                "dsl": hud_dsl,
                "modals": [
                    { "name": "ShopModal", "dsl": shop_dsl, "visible": false },
                    { "name": "BuildModal", "dsl": build_dsl, "visible": false }
                ],
                "out_luau": out_bundle.to_string_lossy().to_string()
            }
        }
    });
    let resp = crate::mcp::handle_rpc_line(&mut eng, None, &req.to_string()).expect("bundle response");
    let txt = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    let parsed: serde_json::Value = serde_json::from_str(txt).unwrap_or_default();
    assert_eq!(parsed["mode"], serde_json::json!("ui_bundle"), "Expected ui_bundle response:\n{}", txt);
    assert!(txt.contains("CafeRushUI"), "Expected CafeRushUI in response:\n{}", txt);

    let bundle_luau = std::fs::read_to_string(&out_bundle).unwrap();
    assert!(bundle_luau.contains("local GUI_NAME = \"CafeRushUI\""), "Must use shared_gui name CafeRushUI");
    assert!(bundle_luau.contains("bdGui.IgnoreGuiInset = true") && bundle_luau.contains("bdGui.ScreenInsets = Enum.ScreenInsets.None"), "Shared ModalBackdrop must use IgnoreGuiInset=true & ScreenInsets.None");
    assert!(bundle_luau.contains("\"ShopModal\"") && bundle_luau.contains("\"BuildModal\"") && !bundle_luau.contains("_RootCanvas"), "Each modal must keep its exact root name without _RootCanvas suffix");
    assert!(bundle_luau.contains("AspectRatio = 1.7778"), "Modal RootCanvas must preserve 1.7778 UIAspectRatioConstraint");
    assert!(bundle_luau.contains("OpenModal = openModal") && bundle_luau.contains("CloseModals = closeModals"), "BundleHandle must expose OpenModal/CloseModals");
    assert!(bundle_luau.contains("SetBar = function("), "BundleHandle must expose SetBar");

    // Verify AssetIds.luau preserved TerrainPBR, VFX, Audio, RecipeIcons, AND existing UI.LegacyCoin while adding UI.CoinIco!
    let merged_assets_src = std::fs::read_to_string(&asset_path).unwrap();
    assert!(merged_assets_src.contains("TerrainPBR = {"), "Must preserve TerrainPBR sub-table");
    assert!(merged_assets_src.contains("CafeFloor = \"rbxassetid://1001\""), "Must preserve TerrainPBR keys");
    assert!(merged_assets_src.contains("SteamPuff = \"rbxassetid://2001\""), "Must preserve VFX sub-table");
    assert!(merged_assets_src.contains("EspressoPull = \"rbxassetid://3001\""), "Must preserve Audio sub-table");
    assert!(merged_assets_src.contains("MatchaLatte = \"rbxassetid://4001\""), "Must preserve RecipeIcons sub-table");
    assert!(merged_assets_src.contains("LegacyCoin = \"rbxassetid://5001\""), "Must preserve existing UI keys");
    assert!(merged_assets_src.contains("CoinIco = \"rbxassetid://9001\""), "Must merge new UI key into AssetIds.UI");

    // Also verify single-view `shared_gui` mode reuses shared ScreenGui & Backdrop without destroying siblings
    let single_opts = RobloxUiExportOptions {
        layout_mode: Some("modal".into()),
        view_module: true,
        shared_gui: Some("CafeRushUI".into()),
        initial_visible: Some(false),
        ..Default::default()
    };
    let (shop_spec, _) = build_ui_from_dsl(shop_dsl);
    let single_luau = build_roblox_import_luau_with_options(&shop_spec, 1920, 1080, &HashMap::new(), &single_opts);
    assert!(single_luau.contains("local GUI_NAME = \"CafeRushUI\""));
    assert!(single_luau.contains("\"ShopModal\"") && !single_luau.contains("ShopModal_RootCanvas"));
    assert!(single_luau.contains("if (true or PATCH_MODE) and existing"));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn roblox_ui_export_mkimg_scale_aspect_shadow_sync_and_strict_theme_loader() {
    let dsl = r#"
ui 1920x1080 mode=modal theme=cozy_choco title="ShopModal"
panel ShopShell rect=256,120,1408,840 bg=#3b2314,#25140b border=#140b06 rad=24
image AwningTrim rect=256,120,1408,74 scale=stretch img=rbxassetid://1001
image CropArt rect=280,220,300,120 scale=crop img=rbxassetid://1002
image TileArt rect=600,220,300,120 scale=tile img=rbxassetid://1003
image SliceArt rect=920,220,300,120 slice=16,16,48,48 img=rbxassetid://1004
image FitArt rect=1240,220,300,120 img=rbxassetid://1005
image AspectArt rect=280,360,160,120 aspect=4:3 img=rbxassetid://1006
image ClickBanner rect=480,360,400,80 scale=stretch clickable=true img=rbxassetid://1007
panel RivetTL rect=272,136,8,8 bg=#6b4423 border=#140b06 rad=4
btn PlainBtn "OK" rect=280,520,180,60 bg=#ffb830,#e07b00 border=#2c150b rad=14
panel BuildModeDock rect=500,520,320,80 bg=#2a1a10,#180e08 border=#140b06 rad=16 shadow=1
panel GlowCard rect=860,520,240,80 bg=#2a1a10,#180e08 border=#140b06 rad=16 glow=#38bdf8
btn ShadowBtn "BUY" rect=1140,520,180,60 bg=#22c55e,#15803d border=#140b06 rad=14 shadow=1
"#;
    let (spec, _) = build_ui_from_dsl(dsl);
    let opts = RobloxUiExportOptions {
        layout_mode: Some("modal".into()),
        view_module: true,
        theme_module: Some("ReplicatedStorage.Shared.UIStyle".into()),
        ..Default::default()
    };
    let luau = build_roblox_import_luau_with_options(&spec, 1920, 1080, &HashMap::new(), &opts);

    // 1. mkImg supports stretch|crop|tile|slice|fit and NEVER unconditionally adds AspectRatio = 1
    assert!(luau.contains("scaleMode: string?, hasAspect: boolean?"), "mkImg must accept scaleMode and hasAspect");
    assert!(luau.contains("Enum.ScaleType.Stretch"), "mkImg must map stretch -> Enum.ScaleType.Stretch");
    assert!(luau.contains("Enum.ScaleType.Crop"), "mkImg must map crop -> Enum.ScaleType.Crop");
    assert!(luau.contains("Enum.ScaleType.Tile"), "mkImg must map tile -> Enum.ScaleType.Tile");
    assert!(luau.contains("Enum.ScaleType.Slice"), "mkImg must map slice -> Enum.ScaleType.Slice");
    assert!(luau.contains("Enum.ScaleType.Fit"), "mkImg must map fit -> Enum.ScaleType.Fit");
    assert!(luau.contains("if hasAspect then"), "mkImg must guard UIAspectRatioConstraint behind hasAspect");

    let extract_block = |needle: &str| -> String {
        let pos = luau.find(needle).unwrap_or_else(|| panic!("missing {} in luau", needle));
        let start = luau[..pos].rfind("do\n").unwrap_or(0);
        let tail = &luau[pos..];
        let end = tail.find("\n  end\n").or_else(|| tail.find("\nend\n")).unwrap_or(tail.len());
        luau[start..pos + end].to_string()
    };

    let awning = extract_block("\"AwningTrim\"");
    assert!(awning.contains("\"stretch\", false)"), "AwningTrim must pass scale=stretch and hasAspect=false:\n{}", awning);
    assert!(!awning.contains("addAspect("), "AwningTrim without aspect= must NOT emit addAspect:\n{}", awning);

    let crop = extract_block("\"CropArt\"");
    assert!(crop.contains("\"crop\", false)"), "CropArt must pass scale=crop:\n{}", crop);
    let tile = extract_block("\"TileArt\"");
    assert!(tile.contains("\"tile\", false)"), "TileArt must pass scale=tile:\n{}", tile);
    let slice = extract_block("\"SliceArt\"");
    assert!(slice.contains("\"slice\", false)") && slice.contains("Rect.new(16, 16, 48, 48)"), "SliceArt must pass slice:\n{}", slice);
    let fit = extract_block("\"FitArt\"");
    assert!(fit.contains("\"fit\", false)") && !fit.contains("addAspect("), "FitArt without aspect= must NOT emit addAspect:\n{}", fit);
    let aspect_img = extract_block("\"AspectArt\"");
    assert!(aspect_img.contains("addAspect(") && aspect_img.contains("1.3333"), "AspectArt with aspect=4:3 must emit addAspect:\n{}", aspect_img);
    let click_banner = extract_block("\"ClickBanner\"");
    assert!(click_banner.contains("ImageButton") && click_banner.contains("Enum.ScaleType.Stretch"), "Clickable image must honor scale=stretch:\n{}", click_banner);

    // 2. addDropShadow emitted ONLY on explicit shadow=/glow= and syncs Visible with target
    assert!(!extract_block("\"RivetTL\"").contains("addDropShadow("), "8x8 RivetTL without shadow=/glow= must NOT emit addDropShadow");
    assert!(!extract_block("\"PlainBtn\"").contains("addDropShadow("), "PlainBtn without shadow=/glow= must NOT emit addDropShadow");
    assert!(!luau.contains("\"ShopShell\" .. \"_Shadow\""), "ShopShell without shadow=/glow= must NOT emit _Shadow");

    let dock = extract_block("\"BuildModeDock\"");
    assert!(dock.contains("addDropShadow(\"BuildModeDock\" .. \"_Shadow\""), "BuildModeDock with shadow=1 must emit addDropShadow:\n{}", dock);
    let dock_var = dock.lines().find(|l| l.contains("\"BuildModeDock\"") && l.contains("local ")).unwrap();
    let dock_shadow = dock.lines().find(|l| l.contains("addDropShadow(")).unwrap();
    let var_name = dock_var.trim().strip_prefix("local ").unwrap().split_whitespace().next().unwrap();
    assert!(dock_shadow.contains(&format!(", {}, ", var_name)), "addDropShadow must pass target var:\n{}", dock_shadow);

    let glow_card = extract_block("\"GlowCard\"");
    assert!(glow_card.contains("addDropShadow(\"GlowCard\" .. \"_Shadow\""), "GlowCard with glow= must emit addDropShadow:\n{}", glow_card);
    let shadow_btn = extract_block("\"ShadowBtn\"");
    assert!(shadow_btn.contains("addDropShadow(\"ShadowBtn\" .. \"_Shadow\""), "ShadowBtn with shadow=1 must emit addDropShadow:\n{}", shadow_btn);

    assert!(
        luau.contains("target:GetPropertyChangedSignal(\"Visible\"):Connect(function()")
            && luau.contains("sh.Visible = target.Visible"),
        "addDropShadow must bind target Visible signal to sh.Visible"
    );

    // Spec with NO explicit shadow=/glow= must completely omit addDropShadow & C_Shadow
    let flat_dsl = "ui 1280x720 mode=hud theme=cozy_choco title=\"FlatHud\"\npanel Rivet rect=10,10,8,8 bg=#6b4423 border=#140b06 rad=4\nbtn Go \"GO\" rect=40,40,140,48 bg=#ffb830,#e07b00 border=#140b06 rad=10";
    let (flat_spec, _) = build_ui_from_dsl(flat_dsl);
    let flat_luau = build_roblox_import_luau_with_options(&flat_spec, 1280, 720, &HashMap::new(), &opts);
    assert!(!flat_luau.contains("addDropShadow"), "Flat UI with no explicit shadow=/glow= must omit addDropShadow entirely");
    assert!(!flat_luau.contains("C_Shadow"), "Flat UI with no explicit shadow=/glow= must omit C_Shadow palette entry");

    // 3. _loadThemeModule narrows cur: Instance? -> local node: Instance = cur before :FindFirstChild
    assert!(
        luau.contains("local node: Instance = cur")
            && luau.contains("node:FindFirstChild(segs[idx])")
            && !luau.contains("cur:FindFirstChild(segs[idx])"),
        "_loadThemeModule must narrow cur to local node: Instance before :FindFirstChild for --!strict"
    );
}

#[test]
fn roblox_ui_export_6_parity_fixes_lip_gloss_shadow_stroke_hud_bar_text() {
    let dsl = r#"
token $espresso #2C150B
token $track_bg = #1B100A
token $gold_hi #FFE46B
ui 1920x1080 mode=hud theme=cozy_choco title="CafeHudParity"
hstack TopLeftCluster anchor=tl off=24,64 size=360,72 gap=12 pad=8 bg=#FFF6E5,#F3DEC0 border=$espresso r=20 stroke=4 glow=$espresso glow_r=18 glow_op=0.45 {
    btn CircleBtn "GO" w=56 h=56 aspect=1:1 bg=#FFB830,#E07B00 border=$espresso rad=999 stroke=4 gloss=true lip=#9A4E04
    text CleanTitle "CAFE" w=180 h=40 fg=#2C150B align=left
}
hstack TopRightCluster anchor=tr off=-24,64 size=260,64 gap=10 pad=8 bg=#24140B,#180C06 border=$espresso r=18 stroke=3 {
    text OutlinedScore "999" w=120 h=40 fg=#FFFFFF tstroke=2 tborder=#140B06 align=center
    btn BevelBtn "B" w=48 h=48 aspect=1:1 bg=#38BDF8,#0284C7 border=$espresso rad=999 stroke=4 bevel=true
}
hstack BottomBarDock anchor=bc off=0,-24 size=480,60 gap=10 pad=8 bg=#2C150B,#1B0D06 border=$espresso r=18 stroke=3 {
    bar ShiftBar "" w=420 h=32 val=0.70 bg=$track_bg accent=$gold_hi border=$espresso r=14 stroke=3
}
"#;
    let (spec, rep) = build_ui_from_dsl(dsl);
    assert!(rep.warnings.is_empty(), "Unexpected warnings: {:?}", rep.warnings);

    // #5c: Verify 2D ui_exec preview renders ShiftBar fill in warm gold (#FFE46B), NOT teal!
    let (pw, _ph, rgba) = render_ui_grid_rgba(&spec);
    let bar_l = spec.layers.iter().find(|l| l.id == "ShiftBar").expect("ShiftBar");
    let sx = (bar_l.x + bar_l.w / 4) as u32;
    let sy = (bar_l.y + bar_l.h / 2) as u32;
    let pi = ((sy * pw + sx) * 4) as usize;
    let (r, g, b) = (rgba[pi], rgba[pi + 1], rgba[pi + 2]);
    assert!(
        r > 200 && g > 170 && b < 160,
        "ShiftBar fill in ui_exec 2D preview must be warm gold (#FFE46B), got RGB({}, {}, {})",
        r, g, b
    );

    let opts = RobloxUiExportOptions {
        layout_mode: Some("hud".into()),
        view_module: true,
        ..Default::default()
    };
    let luau = build_roblox_import_luau_with_options(&spec, 1920, 1080, &HashMap::new(), &opts);

    // #1: addLip uses LipBack sibling behind lifted BgFill with same UICorner (0 bleed), addGloss inscribes round nodes (gw=0.72)
    assert!(luau.contains("findOrNew(\"Frame\", \"LipBack\", par)"), "addLip must render LipBack sibling behind BgFill");
    assert!(luau.contains("target.Size = UDim2.fromScale(1, 0.88)"), "addLip must lift BgFill above LipBack so lip follows UICorner");
    assert!(luau.contains("local isRound = r >= 0.4") && luau.contains("if isRound then 0.72"), "addGloss must inscribe inside circles/pills");

    // #2: addDropShadow uses 2 soft concentric layers respecting glow_op (NEVER 0.12 solid brick!)
    assert!(!luau.contains("BackgroundTransparency = 0.12"), "addDropShadow must NEVER emit opaque 0.12 solid brick");
    assert!(luau.contains("name .. \"_Outer\"") && luau.contains("math.clamp(1 - op * 0.55, 0.55, 0.92)"), "addDropShadow must emit soft 2-layer shadow respecting glow_op");
    assert!(luau.contains("outer.Visible = target.Visible"), "addDropShadow must sync Visible for outer halo too");
    assert!(luau.contains("0.450,"), "TopLeftCluster glow_op=0.45 must be forwarded to addDropShadow");

    // #3: addStroke raises Border clamp to 0.24 and CircleBtn (56px, stroke=4 -> 4/56 = 0.0714) is NOT crushed to 0.025
    assert!(luau.contains("else 0.24"), "addStroke Border clamp must be 0.24");
    assert!(luau.contains("0.0714"), "CircleBtn 4px/56px stroke must export as ~0.0714, not clamped to 0.025");

    // #4: mode=hud top-level anchored clusters use real corner AnchorPoint + group UIAspectRatioConstraint
    assert!(luau.contains("AnchorPoint = Vector2.new(0.0, 0.0)") && luau.contains("addAspect("), "TopLeftCluster must pin to (0,0) with group aspect ratio");
    assert!(luau.contains("AnchorPoint = Vector2.new(1.0, 0.0)"), "TopRightCluster must pin to (1,0)");
    assert!(luau.contains("AnchorPoint = Vector2.new(0.5, 1.0)"), "BottomBarDock must pin to (0.5,1)");
    assert!(luau.contains("5.0000, Enum.DominantAxis.Width)"), "TopLeftCluster 360/72 must lock 5.0 aspect ratio");
    assert!(luau.contains("8.0000, Enum.DominantAxis.Width)"), "BottomBarDock 480/60 must lock 8.0 aspect ratio");

    // #5: InnerBevel only emitted when bevel=true (square 0.94x0.94 on 1:1), mkBar uses real bg=#1B100A & accent=#FFE46B + addPad
    let bevel_calls = luau.lines().filter(|l| l.contains("addInnerBevel(") && !l.contains("local function addInnerBevel(")).count();
    assert_eq!(bevel_calls, 1, "Only BevelBtn (bevel=true) should call addInnerBevel");
    assert!(luau.contains("if sq then UDim2.fromScale(0.94, 0.94)"), "addInnerBevel must use 0.94x0.94 on square/round nodes");
    assert!(!luau.contains("Color3.fromRGB(32, 22, 18)"), "mkBar must NOT hardcode dark brown (32,22,18)");
    assert!(luau.contains("Color3.fromRGB(27, 16, 10)"), "ShiftBar must pass real bg=$track_bg (#1B100A -> 27,16,10)");
    assert!(luau.contains("Color3.fromRGB(255, 228, 107)"), "ShiftBar must pass real accent=$gold_hi (#FFE46B -> 255,228,107)");
    assert!(luau.contains("addPad(b, 0.012, 0.10)"), "mkBar must inset Fill with UIPadding inside UICorner");

    // #6: No unsolicited TextStroke and no fixed-pixel UITextSizeConstraint MaxTextSize cap
    assert!(!luau.contains("local function addTextLimit("), "Must NOT emit fixed-pixel addTextLimit cap");
    assert!(!luau.contains("UITextSizeConstraint"), "Must NOT cap TextScaled with fixed pixel UITextSizeConstraint");
    let clean_line = luau.lines().find(|l| l.contains("\"CleanTitle\"") && l.contains("mkTxt(")).expect("CleanTitle line");
    assert!(clean_line.contains(", nil, 90)"), "CleanTitle without text_stroke must pass nil tStroke:\n{}", clean_line);
    let outlined_line = luau.lines().find(|l| l.contains("\"OutlinedScore\"") && l.contains("mkTxt(")).expect("OutlinedScore line");
    assert!(!outlined_line.contains(", nil, 90)"), "OutlinedScore with tstroke=2 must pass numeric tStroke:\n{}", outlined_line);
}

#[test]
fn roblox_ui_export_rpath_containers_transparent_pad_font_scale_and_mobile_parity() {
    // 1. RoomModal pattern: vstack CodeCard with rpath children + start_hidden=true
    let room_dsl = r#"
ui 1920x1080 mode=modal font=nunito title="RoomModal"
vstack RoomRoot anchor=c off=0,0 size=640,496 pad=20 gap=16 align=stretch justify=start bg=#F5FAFF,#E3F0FF border=#1B2B44 stroke=4 rad=20 lip=#9AB5D4 rpath="RoomModal.Root" {
  vstack CodeCard size=600,164 pad=14 gap=6 align=center justify=center bg=#FFFFFF,#E8F3FF border=#1B2B44 stroke=3 rad=20 lip=#B6CBE0 {
    text CurrentCodeLabel "CÓDIGO DE TU SALA" size=360,36 font=bold font_px=17 fg=#3E5472 align=center
    text CurrentCodeValue "PK4821" size=400,48 font=extrabold font_px=38 fg=#1B2B44 align=center rpath="RoomModal.CodeValue"
    text MembersLabel "Jugadores: 1/4" size=360,36 font=bold font_px=17 fg=#3E5472 align=center rpath="RoomModal.MembersLabel"
  }
}
"#;
    let (room_spec, _) = build_ui_from_dsl(room_dsl);
    let modal_opts = RobloxUiExportOptions {
        layout_mode: Some("modal".into()),
        view_module: true,
        initial_visible: Some(false),
        ..Default::default()
    };
    let room_luau = build_roblox_import_luau_with_options(&room_spec, 1920, 1080, &HashMap::new(), &modal_opts);
    // resolveParent MUST anchor under fallback (RootCanvas), never rootGui, so root.Visible=false hides 100% of modal
    assert!(room_luau.contains("local cur: Instance = fallback"), "resolveParent must descend from fallback (RootCanvas)");
    assert!(!room_luau.contains("local cur: Instance = rootGui"), "resolveParent must NEVER parent rpath outside RootCanvas");
    assert!(room_luau.contains("root.Visible = false"), "start_hidden=true must hide RootCanvas");
    assert!(room_luau.contains("_refNode:GetPropertyChangedSignal(\"Visible\")"), "start_hidden=true must sync Refs.Root.Visible -> root.Visible for modal routers");
    // CodeValue and MembersLabel MUST stay inside CodeCard's Content (UIListLayout), NOT detached via resolveParent!
    let cv_line = room_luau.lines().find(|l| l.contains("\"CodeValue\"") && l.contains("mkTxt(")).expect("CodeValue");
    let ml_line = room_luau.lines().find(|l| l.contains("\"MembersLabel\"") && l.contains("mkTxt(")).expect("MembersLabel");
    assert!(!cv_line.contains("resolveParent("), "CodeValue inside vstack must stay in parent Content:\n{}", cv_line);
    assert!(!ml_line.contains("resolveParent("), "MembersLabel inside vstack must stay in parent Content:\n{}", ml_line);
    assert!(room_luau.contains(".LayoutOrder = 1") && room_luau.contains(".LayoutOrder = 2") && room_luau.contains(".LayoutOrder = 3"), "CodeCard children must keep LayoutOrder 1, 2, 3");
    // Oversized-box 17px text in 36px height gets Scale-only vertical UIPadding (no fixed-pixel UITextSizeConstraint)
    assert!(!room_luau.contains("UITextSizeConstraint"), "Must stay 100% Scale-only without UITextSizeConstraint");
    assert!(room_luau.contains("addPad(_n_2, 0.0000,"), "CurrentCodeLabel (17px in 36px box) should align scale via vertical UIPadding");

    // 2. ShopModal pattern: hstack ShopRightGroup with rpath CloseBtn + ShopCashBadge -> rpath CashText
    let shop_dsl = r#"
ui 1920x1080 mode=modal font=nunito title="ShopModal"
vstack ShopRoot anchor=c off=0,0 size=860,640 pad=18 gap=14 align=stretch justify=start bg=#F5FAFF,#E3F0FF border=#1B2B44 stroke=4 rad=20 lip=#9AB5D4 rpath="ShopModal.Root" {
  hstack ShopTopBar size=824,66 gap=12 align=center justify=between bg=transparent {
    hstack ShopTitlePill size=276,60 pad=10 gap=10 align=center justify=center bg=#2DA9F8,#0E6FD4 border=#1B2B44 stroke=3 rad=14 lip=#0B4F9E gloss=true {
      text ShopHeaderTitle "TIENDA" size=170,34 font=extrabold font_px=26 fg=#FFFFFF align=center
    }
    hstack ShopRightGroup size=268,60 gap=12 align=center justify=end bg=transparent {
      hstack ShopCashBadge size=172,54 pad=8 gap=6 align=center justify=center bg=#FFFFFF,#E8F3FF border=#1B2B44 stroke=3 rad=14 lip=#B6CBE0 {
        image ShopCashIco size=34,34 aspect=1:1 asset=rbxassetid://99333093608846 scale=fit bg=transparent
        text ShopCashText "$60" size=108,34 font=extrabold font_px=22 fg=#1B2B44 align=center rpath="ShopModal.CashText"
      }
      btn CloseBtn "X" size=62,62 aspect=1:1 bg=#EE4B65,#C41E3A border=#1B2B44 stroke=3 rad=14 lip=#8C1327 gloss=true font=extrabold font_px=26 fg=#FFFFFF rpath="ShopModal.CloseBtn"
    }
  }
}
"#;
    let (shop_spec, _) = build_ui_from_dsl(shop_dsl);
    let topbar = shop_spec.layers.iter().find(|l| l.id == "ShopTopBar").expect("ShopTopBar");
    let right_grp = shop_spec.layers.iter().find(|l| l.id == "ShopRightGroup").expect("ShopRightGroup");
    assert_eq!(topbar.layout_pad, 0, "bg=transparent ShopTopBar must have pad=0, not default pad=4");
    assert_eq!(right_grp.layout_pad, 0, "bg=transparent ShopRightGroup must have pad=0");
    let shop_luau = build_roblox_import_luau_with_options(&shop_spec, 1920, 1080, &HashMap::new(), &modal_opts);
    let close_line = shop_luau.lines().find(|l| l.contains("\"CloseBtn\"") && l.contains("mkBtn(")).expect("CloseBtn");
    let cash_txt_line = shop_luau.lines().find(|l| l.contains("\"CashText\"") && l.contains("mkTxt(")).expect("CashText");
    assert!(!close_line.contains("resolveParent("), "CloseBtn inside ShopRightGroup must stay inside its hstack:\n{}", close_line);
    assert!(!cash_txt_line.contains("resolveParent("), "CashText inside ShopCashBadge must stay inside its hstack:\n{}", cash_txt_line);

    // 3 & 4. HUD pattern: bg=transparent pad=0 preserves ParkTitle/RoomHeader/RoomStatus/EnergyLabel heights,
    // CashPill keeps CashIcon + CashValue in hstack, mobile 844x390 hides hide_on_touch and prevents Hotbar Slot overflow.
    let hud_dsl = r#"
ui 1920x1080 mode=hud font=nunito title="ParkRevivalHUD"
hstack TopCenterCluster anchor=tc off=0,64 size=640,86 gap=16 align=center justify=center bg=transparent {
  hstack ParkBadge size=360,82 pad=12 gap=10 align=center justify=center bg=#2DA9F8,#0E6FD4 border=#1B2B44 stroke=3 rad=20 lip=#0B4F9E gloss=true rpath="HUD.ParkBadge" {
    image ParkStarIcon size=52,52 aspect=1:1 asset=rbxassetid://104122833288306 scale=fit bg=transparent
    vstack ParkTextCol size=266,64 gap=4 align=center justify=center bg=transparent {
      text ParkTitle "MI PARQUE · 42%" size=258,28 font=extrabold font_px=20 fg=#FFFFFF align=center rpath="HUD.ParkTitle"
      bar CleanBar size=252,22 val=0.42 bg=#1D3554 accent=#27B94B border=#1B2B44 stroke=2 rad=8 rpath="HUD.CleanBar"
    }
  }
  hstack CashPill size=236,74 pad=12 gap=10 align=center justify=center bg=#FFFFFF,#E8F3FF border=#1B2B44 stroke=3 rad=20 lip=#B6CBE0 gloss=true rpath="HUD.CashPill" {
    image CashIcon size=48,48 aspect=1:1 asset=rbxassetid://99333093608846 scale=fit bg=transparent
    text CashValue "$60" size=144,44 font=extrabold font_px=30 fg=#1B2B44 align=center rpath="HUD.CashValue"
  }
}
hstack Hotbar anchor=bc off=0,-20 size=660,142 gap=12 align=end justify=center bg=transparent rpath="HUD.Hotbar" {
  vstack Slot1 size=122,136 pad=12 gap=8 align=center justify=center bg=#2DA9F8,#0E6FD4 border=#1B2B44 stroke=3 rad=20 lip=#0B4F9E gloss=true clickable=true rpath="HUD.Slot1" {
    image Slot1Icon size=54,54 aspect=1:1 asset=rbxassetid://71397159751708 scale=fit bg=transparent
    text Slot1Name "Escoba" size=104,28 font=extrabold font_px=16 fg=#FFFFFF align=center rpath="HUD.Slot1Name"
  }
}
badge KeyHint "E" anchor=br off=-36,-26 size=38,38 aspect=1:1 bg=#1B2B44,#0F172A fg=#FFFFFF rad=10 font_px=18 hide_on_touch=true
"#;
    let (hud_spec, _) = build_ui_from_dsl(hud_dsl);
    let park_title = hud_spec.layers.iter().find(|l| l.id == "ParkTitle").expect("ParkTitle");
    let slot1 = hud_spec.layers.iter().find(|l| l.id == "Slot1").expect("Slot1");
    assert_eq!(park_title.h, 28, "ParkTitle must keep full 28px height (not crushed by transparent container pad)");
    assert_eq!((slot1.w, slot1.h), (122, 136), "Hotbar Slot1 must keep full 122x136 size");

    let hud_opts = RobloxUiExportOptions {
        layout_mode: Some("hud".into()),
        view_module: true,
        ..Default::default()
    };
    let hud_luau = build_roblox_import_luau_with_options(&hud_spec, 1920, 1080, &HashMap::new(), &hud_opts);
    let cash_val_line = hud_luau.lines().find(|l| l.contains("\"CashValue\"") && l.contains("mkTxt(")).expect("CashValue");
    assert!(!cash_val_line.contains("resolveParent("), "CashValue must stay inside CashPill Content hstack:\n{}", cash_val_line);
    let park_title_line = hud_luau.lines().find(|l| l.contains("\"ParkTitle\"") && l.contains("mkTxt(")).expect("ParkTitle");
    assert!(!park_title_line.contains("resolveParent("), "ParkTitle must stay inside ParkTextCol:\n{}", park_title_line);
    // Anchored top-level Hotbar with rpath gets bottom-center AnchorPoint + group aspect ratio
    assert!(hud_luau.contains("AnchorPoint = Vector2.new(0.5, 1.0)"), "Anchored Hotbar with rpath must get bottom-center AnchorPoint");

    // Mobile 844x390 dual_preview checks
    let desk_spec = adapt_spec_to_viewport_with_insets(&hud_spec, 1920, 1080, "desktop_16_9", (0, 58, 0, 0));
    let mob_spec = adapt_spec_to_viewport_with_insets(&hud_spec, 844, 390, "mobile_landscape", (44, 44, 44, 21));
    let desk_key = desk_spec.layers.iter().find(|l| l.id == "KeyHint").expect("desk KeyHint");
    let mob_key = mob_spec.layers.iter().find(|l| l.id == "KeyHint").expect("mob KeyHint");
    assert!(desk_key.visible, "hide_on_touch badge must remain visible on desktop preview");
    assert!(!mob_key.visible, "hide_on_touch badge must be hidden on mobile 844x390 preview");

    let mob_slot1 = mob_spec.layers.iter().find(|l| l.id == "Slot1").expect("mob Slot1");
    let mob_slot1_name = mob_spec.layers.iter().find(|l| l.id == "Slot1Name").expect("mob Slot1Name");
    let mob_slot1_ico = mob_spec.layers.iter().find(|l| l.id == "Slot1Icon").expect("mob Slot1Icon");
    assert!(
        mob_slot1_name.y + mob_slot1_name.h <= mob_slot1.y + mob_slot1.h - mob_slot1.layout_pad as i32,
        "Slot1Name ({}..{}) must NOT overflow Slot1 padded bottom ({}) on 844x390 mobile (ico={}x{})",
        mob_slot1_name.y, mob_slot1_name.y + mob_slot1_name.h,
        mob_slot1.y + mob_slot1.h - mob_slot1.layout_pad as i32,
        mob_slot1_ico.w, mob_slot1_ico.h
    );
    assert!(
        mob_slot1_name.font_px < 7.5,
        "Mobile font_px must scale proportionally below 8px clamp (got {:.2})",
        mob_slot1_name.font_px
    );
}

#[test]
fn roblox_ui_six_parity_improvements_end_to_end() {
    let tmp = std::env::temp_dir().join(format!("mf_six_parity_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // Create a synthetic 512x512 9-slice PNG to verify auto SliceScale & ui_audit overflow detection
    let mut big_rgba = vec![0u8; 512 * 512 * 4];
    for y in 0..512usize {
        for x in 0..512usize {
            let i = (y * 512 + x) * 4;
            let is_edge = x < 48 || x >= 464 || y < 48 || y >= 464;
            big_rgba[i..i + 4].copy_from_slice(if is_edge { &[12, 16, 28, 255] } else { &[56, 189, 248, 255] });
        }
    }
    let slice_png_path = tmp.join("panel_512.png");
    std::fs::write(&slice_png_path, crate::textures::encode_png(512, 512, &big_rgba)).unwrap();

    // 1. UIStroke on TextLabel/btn/badge + 2. Auto SliceScale + 3. HUD real corner anchoring +
    // 5. Stud-Glass (`pat=studs`, `pat=studs_stripes`, `rim=#hex`, 2-stop `bg=#top,#bot`) +
    // 6. `hstack anchor=fill pad=N` inside `zstack`
    let hud_dsl = format!(r#"
ui 1920x1080 mode=hud font=montserrat title="HUD"
zstack HUD anchor=fill {{
  hstack TopLeft anchor=tl off=24,64 size=360,72 gap=10 pad=8 bg=#1e3a8a,#172554 border=#09111f stroke=2 rim=#7dd3fc pat=studs rad=16 {{
    badge CoinsBadge "99K" w=96 h=44 font_px=22 bg=#facc15,#eab308 border=#09111f stroke=2 fg=#ffffff rad=12
    text CoinsTitle "COINS" font_px=24 fg=#ffffff border=#09111f stroke=3 align=left
  }}
  zstack ShopTab anchor=tr off=-24,64 size=210,56 bg=#22c55e,#15803d border=#09111f stroke=2 rim=#bbf7d0 pat=studs rad=14 {{
    hstack TabInner anchor=fill pad=10 gap=8 align=center {{
      icon2d TabIco icon=shop w=26 h=26 fg=#ffffff
      text TabLbl "SHOP" font_px=22 fg=#ffffff border=#09111f stroke=2 align=left
    }}
  }}
  image SlicePill anchor=bl off=24,-24 size=220,64 img="{}" slice=48,48,464,464 slice_scale=auto
  btn PlayBtn "PLAY NOW" anchor=bc off=0,-24 size=260,68 font_px=28 bg=#3b82f6,#1d4ed8 border=#09111f stroke=3 rim=#93c5fd pat=studs_stripes rad=18 fg=#ffffff
}}
"#, slice_png_path.to_string_lossy().replace('\\', "/"));

    let modal_dsl = r#"
ui 1920x1080 mode=modal font=montserrat title="ShopModal"
vstack ShopModal anchor=c size=760,520 pad=20 gap=14 bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#60a5fa pat=studs rad=20 {
  panel Header size=720,76 bg=#2563eb,#1d4ed8 border=#09111f stroke=2 rim=#bfdbfe pat=studs_stripes rad=14 "STUD-GLASS SHOP" font_px=30 fg=#ffffff align=center
  zstack TabPill size=220,52 bg=#334155,#1e293b border=#09111f stroke=2 rim=#94a3b8 rad=12 {
    hstack TabRow anchor=fill pad=8 gap=6 align=center {
      icon2d GemIco icon=gem w=24 h=24 fg=#38bdf8
      text GemTxt "BUNDLES" font_px=20 fg=#ffffff border=#09111f stroke=2 align=left
    }
  }
}
"#;

    let dock_dsl = r#"
ui 1920x1080 mode=hud font=montserrat title="BuildModeDock"
hstack BuildModeDock anchor=bc off=0,-24 size=520,76 pad=10 gap=10 bg=#0f172a,#1e293b border=#09111f stroke=2 rim=#38bdf8 pat=studs rad=18 {
  btn PlaceBtn "PLACE" font_px=22 bg=#22c55e,#15803d border=#09111f stroke=2 fg=#ffffff rad=12
  btn DeleteBtn "DELETE" font_px=22 bg=#ef4444,#b91c1c border=#09111f stroke=2 fg=#ffffff rad=12
}
"#;

    let (hud_spec, hud_rep) = build_ui_from_dsl(&hud_dsl);
    assert!(hud_rep.warnings.is_empty(), "HUD warnings: {:?}", hud_rep.warnings);

    // #6 Verify `hstack anchor=fill pad=10` inside `zstack` computes exact inner size (210-20=190, 56-20=36) and NEVER collapses children
    let mut hud_resolved = hud_spec.clone();
    crate::ui_maker::layout::resolve_retained_layouts(&mut hud_resolved);
    let tab_inner = hud_resolved.layers.iter().find(|l| l.id == "TabInner").expect("TabInner");
    let tab_ico = hud_resolved.layers.iter().find(|l| l.id == "TabIco").expect("TabIco");
    let tab_lbl = hud_resolved.layers.iter().find(|l| l.id == "TabLbl").expect("TabLbl");
    assert_eq!((tab_inner.w, tab_inner.h), (210, 56));
    assert!(tab_ico.w >= 24 && tab_ico.h >= 24, "TabIco collapsed: {}x{}", tab_ico.w, tab_ico.h);
    assert!(tab_lbl.w >= 140 && tab_lbl.h >= 32, "TabLbl collapsed: {}x{}", tab_lbl.w, tab_lbl.h);

    // #2 Verify auto SliceScale on 512px PNG in 220x64 widget -> 64/512 = 0.125 (NOT 1.0)
    let slice_layer = hud_resolved.layers.iter().find(|l| l.id == "SlicePill").expect("SlicePill");
    let auto_sc = slice_layer.resolve_slice_scale(512, 512);
    assert!((auto_sc - 0.125).abs() < 0.01, "Expected auto SliceScale ~0.125, got {}", auto_sc);

    // #2 Verify ui_audit catches explicit SliceScale=1 overflow on 512px PNG in 220x64 widget (`48+48=96 >= 64`)
    let mut bad_slice_spec = hud_resolved.clone();
    bad_slice_spec.layers.iter_mut().find(|l| l.id == "SlicePill").unwrap().slice_scale = 1.0;
    let bad_audit = crate::ui_maker::audit_ui_spec(&bad_slice_spec);
    let bad_str = bad_audit.to_string();
    assert!(bad_str.contains("nine_slice_overflow"), "ui_audit must flag slice_top+slice_bottom >= widget_h:\n{}", bad_str);
    let ok_audit = crate::ui_maker::audit_ui_spec(&hud_resolved);
    assert!(!ok_audit.to_string().contains("nine_slice_overflow"), "auto SliceScale must NOT overflow:\n{}", ok_audit);

    // #1 + #3 + #4 + #5 Verify single HUD view_module + .rbxmx + rasterize_shapes=true
    let hud_opts = RobloxUiExportOptions {
        layout_mode: Some("hud".into()),
        view_module: true,
        rasterize_shapes: true,
        ..Default::default()
    };
    let hud_luau = build_roblox_import_luau_with_options(&hud_spec, 1920, 1080, &HashMap::new(), &hud_opts);
    // Exact Root name `HUD` (NO `HUD_RootCanvas`), NO 16:9 UIAspectRatioConstraint on root
    assert!(hud_luau.contains("\"HUD\""), "Exact HUD root name missing");
    assert!(!hud_luau.contains("_RootCanvas"), "Must NOT emit *_RootCanvas suffix");
    assert!(hud_luau.contains("AnchorPoint = Vector2.new(0.0, 0.0)"), "TopLeft must corner-anchor (0,0)");
    assert!(hud_luau.contains("AnchorPoint = Vector2.new(1.0, 0.0)"), "ShopTab must corner-anchor (1,0)");
    assert!(hud_luau.contains("AnchorPoint = Vector2.new(0.5, 1.0)"), "PlayBtn must corner-anchor (0.5,1)");
    // UIStroke proportional to font_px (CoinsTitle: 3/24=0.1250, PlayBtn: 3/28=0.1071, CoinsBadge: 2/22=0.0909)
    assert!(hud_luau.contains("0.1250"), "CoinsTitle stroke=3/font_px=24 => 0.1250:\n{}", hud_luau);
    assert!(hud_luau.contains("0.1071"), "PlayBtn stroke=3/font_px=28 => 0.1071:\n{}", hud_luau);
    assert!(hud_luau.contains("0.0909"), "CoinsBadge stroke=2/font_px=22 => 0.0909:\n{}", hud_luau);
    // Auto SliceScale=0.1250 passed to mkImg
    assert!(hud_luau.contains("0.1250"), "SlicePill auto SliceScale 0.1250 must be emitted");
    // Stud-Glass 9-Slice shape rasterization (`ScaleType.Slice` + `SliceCenter` + `SliceScale`)
    assert!(hud_luau.contains("Enum.ScaleType.Slice") && hud_luau.contains("SliceCenter = Rect.new("), "Stud-Glass shapes must export 9-Slice metadata");

    // #4 Verify direct single-root dock preserves exact `BuildModeDock` name directly on gui
    let (dock_spec, _) = build_ui_from_dsl(dock_dsl);
    let dock_luau = build_roblox_import_luau_with_options(&dock_spec, 1920, 1080, &HashMap::new(), &hud_opts);
    assert!(dock_luau.contains("root = gui:FindFirstChild(\"BuildModeDock\")"), "Single-root HUD dock must mount directly as BuildModeDock:\n{}", dock_luau);
    assert!(!dock_luau.contains("_RootCanvas"), "Dock must NOT emit _RootCanvas");

    // #4 Multi-screen StarterGui `.rbxmx` bundle via MCP `roblox_ui_export` (`hud` Visible=true + `BuildModeDock`/`ShopModal` Visible=false + `_Backdrop` ScreenInsets.None)
    let hud_file = tmp.join("hud.uidsl");
    let modal_file = tmp.join("shop_modal.uidsl");
    let dock_file = tmp.join("build_dock.uidsl");
    std::fs::write(&hud_file, &hud_dsl).unwrap();
    std::fs::write(&modal_file, modal_dsl).unwrap();
    std::fs::write(&dock_file, dock_dsl).unwrap();

    let out_rbxmx = tmp.join("StudGlassStarterGui.rbxmx");
    let out_luau = tmp.join("StudGlassBundle.luau");
    let mut eng = SceneEngine::empty();
    let req = json!({
        "jsonrpc": "2.0", "id": 901, "method": "tools/call",
        "params": {
            "name": "roblox_ui_export",
            "arguments": {
                "shared_gui": "StudGlassUI",
                "view_module": true,
                "rasterize_shapes": true,
                "out_rbxmx": out_rbxmx.to_string_lossy().to_string(),
                "out_luau": out_luau.to_string_lossy().to_string(),
                "views": [
                    { "name": "HUD", "file": hud_file.to_string_lossy().to_string(), "mode": "hud", "visible": true },
                    { "name": "BuildModeDock", "file": dock_file.to_string_lossy().to_string(), "mode": "dock", "visible": false },
                    { "name": "ShopModal", "file": modal_file.to_string_lossy().to_string(), "mode": "modal", "visible": false }
                ]
            }
        }
    });
    let resp = crate::mcp::handle_rpc_line(&mut eng, None, &req.to_string()).expect("bundle rbxmx response");
    let resp_txt = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    let parsed: serde_json::Value = serde_json::from_str(resp_txt).unwrap_or_default();
    assert_eq!(parsed["mode"], serde_json::json!("ui_bundle"), "Expected ui_bundle response: {}", resp_txt);
    assert!(out_rbxmx.exists() && out_luau.exists(), "Both bundle .rbxmx and .luau must be written");

    let bundle_xml = std::fs::read_to_string(&out_rbxmx).unwrap();
    assert!(bundle_xml.contains("<string name=\"Name\">StudGlassUI_Backdrop</string>") && bundle_xml.contains("<token name=\"ScreenInsets\">0</token>"), "BackdropGui with ScreenInsets.None required");
    assert!(bundle_xml.contains("<string name=\"Name\">StudGlassUI</string>"), "Main ScreenGui StudGlassUI required");
    assert!(bundle_xml.contains("<string name=\"Name\">HUD</string>") && bundle_xml.contains("<string name=\"Name\">BuildModeDock</string>") && bundle_xml.contains("<string name=\"Name\">ShopModal</string>"), "Exact root names HUD, BuildModeDock, ShopModal required");
    assert!(!bundle_xml.contains("_RootCanvas"), "Bundle .rbxmx must NEVER contain _RootCanvas");
    // HUD visible=true, BuildModeDock & ShopModal visible=false
    let hud_xml = extract_item_xml(&bundle_xml, "HUD");
    assert!(hud_xml.contains("<bool name=\"Visible\">true</bool>"), "HUD must start Visible=true");
    assert!(!hud_xml.contains("<float name=\"AspectRatio\">1.7778</float>"), "HUD must NOT have 16:9 UIAspectRatioConstraint");
    let modal_xml = extract_item_xml(&bundle_xml, "ShopModal");
    assert!(modal_xml.contains("<bool name=\"Visible\">false</bool>"), "ShopModal must start Visible=false");
    assert!(modal_xml.contains("<float name=\"AspectRatio\">1.7778</float>"), "ShopModal must keep centered 16:9 UIAspectRatioConstraint");
    // UIStroke on PlayBtn Label & CoinsBadge Label & CoinsTitle in .rbxmx
    let play_xml = extract_item_xml(&bundle_xml, "PlayBtn");
    assert!(play_xml.contains("<Item class=\"TextLabel\">") && play_xml.contains("<string name=\"Name\">TextStroke</string>") && play_xml.contains("<token name=\"ApplyStrokeMode\">0</token>") && play_xml.contains("<token name=\"StrokeSizingMode\">1</token>"), "PlayBtn must emit TextLabel child with Contextual ScaledSize UIStroke:\n{}", play_xml);
    let tab_inner_xml = extract_item_xml(&bundle_xml, "TabInner");
    assert!(tab_inner_xml.contains("<Item class=\"UIPadding\">") && tab_inner_xml.contains("<Item class=\"UIListLayout\">"), "TabInner hstack inside zstack must emit UIPadding + UIListLayout in .rbxmx:\n{}", tab_inner_xml);

    // Verify multi-screen DisplayOrder hierarchy (HUD=10 < Backdrop=19 < Modals=20) + embedded UIAnimator
    assert!(bundle_xml.contains("<string name=\"Name\">StudGlassUI_Modals</string>") && bundle_xml.contains("<int name=\"DisplayOrder\">20</int>") && bundle_xml.contains("<int name=\"DisplayOrder\">19</int>"), "Bundle .rbxmx must place Modals(20) > Backdrop(19) > HUD(10)");
    assert!(bundle_xml.contains("<string name=\"Name\">UIAnimator</string>"), "Bundle .rbxmx must embed UIAnimator LocalScript");
    let bundle_luau = std::fs::read_to_string(&out_luau).unwrap();
    assert!(bundle_luau.contains("_bindBundleAnimations") && bundle_luau.contains("ModalGui = modalGui") && bundle_luau.contains("TweenService"), "Bundle Luau view_module must wire ModalGui + full animation runtime");

    // #5 Verify native Stud-Glass + VectorIcon + ShineSweep when rasterize_shapes=false
    let native_opts = RobloxUiExportOptions {
        layout_mode: Some("hud".into()),
        view_module: true,
        rasterize_shapes: false,
        ..Default::default()
    };
    let native_luau = build_roblox_import_luau_with_options(&hud_spec, 1920, 1080, &HashMap::new(), &native_opts);
    assert!(native_luau.contains("addStuds(") && native_luau.contains("addDiagStripes(") && native_luau.contains("addInnerRim("), "Native Stud-Glass Luau must emit studs, diag stripes, and inner rim");

    // #5 Verify Stud-Glass PNG render succeeds with non-trivial pixels (`pat=studs`, `pat=studs_stripes`, `rim=#hex`)
    let hud_png = crate::ui_maker::render_ui_grid_png(&hud_spec);
    assert!(hud_png.len() > 4000, "Rendered Stud-Glass HUD PNG too small");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn roblox_ui_full_torture_matrix_parity() {
    use crate::ui_maker::{build_roblox_ui_bundle_luau, build_roblox_ui_bundle_rbxmx, build_ui_from_dsl, export_spec_shapes_to_dir, RobloxUiExportOptions, UiBundleView};

    let hud_dsl = r#"
ui 1920x1080 mode=hud font=montserrat title="HUD"
zstack HUD anchor=fill {
  vstack TopCenter anchor=tc off=0,72 size=360,72 gap=8 pad=8 bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#60a5fa pat=studs rad=14 {
    bar HpBar "HP 75%" val=0.75 h=26 accent=#16a34a,#15803d bg=#0f172a border=#09111f stroke=2 fg=#ffffff font_px=15 rad=10
  }
  hstack HotbarLeft anchor=bl off=24,-28 size=176,82 gap=10 pad=8 align=center bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#60a5fa pat=studs rad=16 {
    slot SlotSword "1" w=68 h=64 icon=sword bg=#0369a1,#0c4a6e border=#09111f stroke=2 rim=#7dd3fc pat=studs fg=#ffffff rad=12
  }
  btn VipBtn "VIP X2" anchor=bc off=0,-28 size=180,60 font_px=22 bg=#7e22ce,#4c1d95 border=#09111f stroke=3 pat=rainbow rad=14 fg=#ffffff anim=rainbow
}
"#;
    let modal_dsl = r#"
ui 1920x1080 mode=modal font=montserrat title="ShopModal"
vstack ShopModal anchor=c size=820,460 pad=20 gap=12 bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#60a5fa pat=studs rad=20 {
  btn CloseShopBtn "" size=60,60 icon=close bg=#b91c1c,#7f1d1d border=#09111f stroke=2 rim=#fecaca pat=studs rad=14 fg=#ffffff
  grid CatalogScroll size=780,320 cols=3 gap=12 pad=8 scroll=y bg=#0f172a,#0b1120 border=#1e293b stroke=2 rim=#60a5fa pat=studs rad=14 {
    btn Card1Buy "BUY 199" w=200 h=48 font_px=20 bg=#15803d,#14532d border=#09111f stroke=3 rim=#86efac pat=studs_stripes rad=10 fg=#ffffff anim=shine
  }
}
"#;
    let settings_dsl = r#"
ui 1920x1080 mode=modal font=montserrat title="SettingsModal"
vstack SettingsModal anchor=c size=560,360 pad=20 gap=14 bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#60a5fa pat=studs rad=20 {
  toggle MusicToggle "MUSIC" val=1 size=520,52 font_px=20 accent=#22c55e bg=#334155 border=#09111f stroke=2 fg=#ffffff
  slider MasterVol "MASTER VOLUME" val=0.75 size=520,62 font_px=18 accent=#38bdf8 bg=#0f172a border=#09111f stroke=2 fg=#ffffff
  input PromoInput "Enter redeem code..." size=520,52 font_px=18 bg=#0f172a border=#475569 stroke=2 fg=#ffffff rad=12
}
"#;
    let (hud_spec, _) = build_ui_from_dsl(hud_dsl);
    let (modal_spec, _) = build_ui_from_dsl(modal_dsl);
    let (set_spec, _) = build_ui_from_dsl(settings_dsl);
    let views = vec![
        UiBundleView { name: "HUD".into(), spec: hud_spec.clone(), is_modal: false, initial_visible: true },
        UiBundleView { name: "ShopModal".into(), spec: modal_spec, is_modal: true, initial_visible: false },
        UiBundleView { name: "SettingsModal".into(), spec: set_spec, is_modal: true, initial_visible: false },
    ];
    let opts = RobloxUiExportOptions { view_module: true, rasterize_shapes: false, ..Default::default() };
    let luau = build_roblox_ui_bundle_luau("TortureUI", &views, &HashMap::new(), &opts);
    // Zero leaked `Cap` ref, modal generation guard, toggle/close/rainbow/shine/slider-knob parity
    assert!(luau.contains("Cap = true"), "Cap must be in _INTERNAL_NAMES");
    assert!(luau.contains("_modalGen += 1"), "Modal race guard _modalGen required");
    assert!(luau.contains("knob.Position = UDim2.fromScale(r, 0.5)"), "SetBar must update slider Knob");
    assert!(luau.contains("addVectorIcon(") && luau.contains("\"sword\""), "Slot must emit VectorIcon fallback");
    assert!(luau.contains("addCloseX(") && luau.contains("CloseIcon"), "Close button must emit CloseIcon + auto-wire closeModals");
    assert!(luau.contains("addShineSweep(") && luau.contains("Pattern\", \"rainbow\""), "Shine + rainbow animations must be emitted");
    assert!(luau.contains("modalGui :: Instance"), "Strict Luau cast for modalGui required");
    // ScrollingFrame must NOT get a BgFill sibling competing with UIGridLayout
    let sc_idx = luau.find("\"CatalogScroll\"").expect("CatalogScroll missing");
    let sc_slice = &luau[sc_idx..(sc_idx + 600).min(luau.len())];
    assert!(!sc_slice.contains("\"BgFill\""), "ScrollingFrame must NOT insert BgFill sibling:\n{}", sc_slice);

    let rbxmx = build_roblox_ui_bundle_rbxmx("TortureUI", &views, &HashMap::new(), &opts);
    assert!(rbxmx.contains("<string name=\"Name\">TortureUI_Modals</string>"), "Modals ScreenGui required in .rbxmx");
    assert!(rbxmx.contains("<string name=\"Name\">Track</string>") && rbxmx.contains("<string name=\"Name\">Knob</string>"), "Toggle/Slider Track & Knob required in .rbxmx");
    assert!(rbxmx.contains("<string name=\"Name\">_MFAnim</string>") && rbxmx.contains("<string name=\"Name\">_MFPattern</string>"), "Animation tags required in .rbxmx");

    // Verify icon2d rasterization generates 128x128 PNG
    let tmp = std::env::temp_dir().join("mf_torture_icon_raster");
    let _ = std::fs::remove_dir_all(&tmp);
    let (ico_spec, _) = build_ui_from_dsl("ui 300x100\nicon2d ShopIco icon=hammer x=10 y=10 w=28 h=28 fg=#ffffff");
    let shapes = export_spec_shapes_to_dir(&ico_spec, &tmp, true).unwrap();
    assert_eq!(shapes.len(), 1, "icon2d must rasterize when rasterize_shapes=true");
    assert!(shapes[0].w >= 128 && shapes[0].h >= 128, "icon2d must supersample >= 128px");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn roblox_ui_import_mcp_tool_stages_hashed_assets_manifest_and_fixes_parity() {
    let tmp = std::env::temp_dir().join(format!("mf_studio_import_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let hud_dsl = r#"
ui 1920x1080 mode=hud font=montserrat title="UniversalHUD"
zstack HUD anchor=fill {
  vstack TopLeft anchor=tl off=24,64 size=420,164 gap=10 pad=12 bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#38bdf8 pat=studs rad=16 {
    bar HpBar "HP 860 / 1000" val=0.86 h=32 skew=12 accent=#ef4444,#b91c1c bg=#0f172a border=#09111f stroke=2 fg=#ffffff font_px=16 rad=8
    hstack SubRow h=86 gap=12 align=center {
      radial UltGauge "78%" val=0.78 w=80 h=80 accent=#f59e0b bg=#0f172a fg=#ffffff font_px=20
      cooldown_radial DashCd "2.4s" val=0.48 w=80 h=80 icon=bolt bg=#1e3a8a,#0f172a accent=#38bdf8 fg=#ffffff rad=14
      slot SlotNova "NOVA" sub="x3" w=80 h=80 icon=flame bg=#7c2d12,#431407 border=#09111f stroke=2 rim=#fb923c pat=studs fg=#ffffff rad=14
    }
  }
  btn ShopBtn "SHOP" anchor=tr off=-24,64 size=180,58 icon=shop font_px=22 bg=#22c55e,#15803d border=#09111f stroke=3 rim=#bbf7d0 pat=studs_stripes rad=14 fg=#ffffff
}
"#;
    let modal_dsl = r#"
ui 1920x1080 mode=modal font=montserrat title="ShopModal"
vstack ShopModal anchor=c size=760,460 pad=20 gap=14 bg=#1e293b,#0f172a border=#09111f stroke=2 rim=#60a5fa pat=studs rad=20 {
  btn ShopBtn "BUY NOW" size=240,56 icon=coin font_px=22 bg=#f59e0b,#d97706 border=#09111f stroke=3 rim=#fde68a pat=studs_stripes rad=14 fg=#ffffff
}
"#;

    let preview_png = tmp.join("preview.png");
    let mut eng = SceneEngine::empty();
    let req = json!({
        "jsonrpc": "2.0", "id": 991, "method": "tools/call",
        "params": {
            "name": "roblox_ui_import",
            "arguments": {
                "shared_gui": "UniversalHUD",
                "studio_content_dir": tmp.to_string_lossy().to_string(),
                "preview_out": preview_png.to_string_lossy().to_string(),
                "views": [
                    { "name": "HUD", "dsl": hud_dsl, "mode": "hud", "visible": true },
                    { "name": "ShopModal", "dsl": modal_dsl, "mode": "modal", "visible": false }
                ]
            }
        }
    });
    let resp = crate::mcp::handle_rpc_line(&mut eng, None, &req.to_string()).expect("roblox_ui_import resp");
    let txt = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    let parsed: serde_json::Value = serde_json::from_str(txt).expect("valid json");
    assert_eq!(parsed["ok"], json!(true), "roblox_ui_import failed: {}", txt);
    assert!(preview_png.is_file(), "preview_out PNG must be written");

    let stage = &parsed["studio_stage"];
    let rbxmx_path = stage["rbxmx_path"].as_str().unwrap();
    let manifest_path = stage["manifest_path"].as_str().unwrap();
    let studio_uri = stage["studio_uri"].as_str().unwrap();
    assert!(std::path::Path::new(rbxmx_path).is_file(), "staged .rbxmx missing");
    assert!(std::path::Path::new(manifest_path).is_file(), "manifest.rbxmx missing");
    assert!(studio_uri.starts_with("rbxasset://meshforge_import/universalhud/universalhud_"), "hashed rbxmx URI expected: {}", studio_uri);

    let manifest_xml = std::fs::read_to_string(manifest_path).unwrap();
    assert!(manifest_xml.contains("<string name=\"Name\">Revision</string>"));
    assert!(manifest_xml.contains(studio_uri), "manifest must point to exact hashed studio_uri");

    let xml = std::fs::read_to_string(rbxmx_path).unwrap();
    // 1. Anti-aliased radial ring uses RingArt ImageLabel + TextStroke (no jagged half-clips)
    let rad_xml = extract_item_xml(&xml, "UltGauge");
    assert!(rad_xml.contains("<string name=\"Name\">RingArt</string>"), "radial must use staged RingArt:\n{}", rad_xml);
    assert!(rad_xml.contains("<string name=\"Name\">TextStroke</string>"), "radial Label must have TextStroke");
    assert!(!rad_xml.contains("<string name=\"Name\">RightClip</string>"), "staged radial must not emit jagged RightClip");

    // 2. Cooldown radial has ClipsDescendants=true, staged crisp CooldownArt (12-o'clock clockwise sweep), and TextStroke on CooldownLabel
    let cd_xml = extract_item_xml(&xml, "DashCd");
    assert!(cd_xml.contains("<bool name=\"ClipsDescendants\">true</bool>"));
    assert!(cd_xml.contains("<string name=\"Name\">CooldownArt</string>") && cd_xml.contains("cd_v0_hud_DashCd_"), "cooldown_radial must stage crisp CooldownArt:\n{}", cd_xml);
    assert!(cd_xml.contains("<string name=\"Name\">TextStroke</string>"), "CooldownLabel must have TextStroke");

    // 3. Slot uses distinct ShapeArt (bg) and Icon (ico_...) + Label + Qty with TextStroke (NEVER duplicates ShapeArt into Icon!)
    let slot_xml = extract_item_xml(&xml, "SlotNova");
    assert!(slot_xml.contains("<string name=\"Name\">ShapeArt</string>") && slot_xml.contains("shape_v0_hud_SlotNova_"));
    assert!(slot_xml.contains("<string name=\"Name\">Icon</string>") && slot_xml.contains("ico_v0_hud_SlotNova_"), "slot must use dedicated __icon PNG:\n{}", slot_xml);
    assert!(slot_xml.contains("<string name=\"Name\">Label</string>") && slot_xml.contains(">NOVA<"));
    assert!(slot_xml.contains("<string name=\"Name\">Qty</string>") && slot_xml.contains(">x3<"));

    // 4. Skewed bar uses ShapeArt and skips clashing rectangular Fill Frame
    let bar_xml = extract_item_xml(&xml, "HpBar");
    assert!(bar_xml.contains("<string name=\"Name\">ShapeArt</string>"));
    assert!(!bar_xml.contains("<string name=\"Name\">Fill</string>"), "skewed rasterized bar must NOT emit clashing rectangular Fill:\n{}", bar_xml);

    // 5. Same widget ID (`ShopBtn`) in HUD vs ShopModal gets DISTINCT per-view staged assets (zero collision!)
    assert!(xml.contains("ico_v0_hud_ShopBtn_") && xml.contains("ico_v1_shopmodal_ShopBtn_"), "per-view assets must not clobber same widget ID across views");
    // 5b. Inline-icon buttons MUST emit TextWrapped=true alongside TextScaled=true (Roblox resets TextScaled=false if TextWrapped=false follows!)
    assert!(!xml.contains("<bool name=\"TextScaled\">true</bool><bool name=\"TextWrapped\">false</bool>"), "TextScaled=true must NEVER be followed by TextWrapped=false");

    // 6. Zero-HTTP Studio plugin includes manifest auto-watch loop
    let plugin_src = crate::game_export::build_unified_roblox_plugin_luau();
    assert!(plugin_src.contains("rbxasset://meshforge_import/manifest.rbxmx") && plugin_src.contains("localAutoWatch = true"));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn full_bleed_stylized_store_italic_arc_evenodd_and_no_rot_leak() {
    let dsl = r#"
ui 1920x1080 mode=modal font=montserrat title="StylizedStoreTest"
panel bg_root rect=0,0,1920,1080 bg=#8048f6,#9f60ff pat=star_grid stroke=0 rad=0 shadow=false role=backdrop
path left_rail "M -12,-12 L 260,-12 L 40,620 L 200,560 L 30,1092 L -12,1092 Z" viewbox="0 0 300 1080" rect=0,0,300,1080 anchor=ml bg=#6b2ee6,#541dd4 border=#160724 stroke=10 shadow=false role=fx
text muted_tab "OFFERS" rect=480,70,180,44 fg=#cbb2fe op=0.72 font=extrabold_italic font_px=30 align=center stroke=0
panel card1 rect=320,250,480,540 bg=#f9a8d4,#d946ef pat=sunburst_halftone grad=radial border=#2e0845 stroke=4 rim=#ffffff skew=48 rad=0 glow=#fdf4ff glow_r=36 glow_op=0.82
panel dia_bg rect=280,740,86,86 bg=#9333ea,#4c1d95 border=#ffffff stroke=3 rot=45 rad=4
text dia_txt "SEASON\nENDS" rect=284,758,78,50 fg=#ffffff font=black_italic font_px=13 align=center tborder=#2e1065 tstroke=2
path ring_clock "M 50,6 A 44,44 0 1,0 50,94 A 44,44 0 1,0 50,6 Z M 50,18 A 32,32 0 1,0 50,82 A 32,32 0 1,0 50,18 Z" viewbox="0 0 100 100" rect=500,760,40,40 bg=#ffffff,#ffffff stroke=0
"#;
    let (spec, rep) = build_ui_from_dsl(dsl);
    assert!(rep.warnings.is_empty(), "Unexpected warnings: {:?}", rep.warnings);

    // 1. Even-odd + SVG `A` arc cutout punches transparent hole in center of ring_clock
    let (pw, _ph, rgba) = render_ui_grid_rgba(&spec);
    let ring_center = ((780 * pw + 520) * 4) as usize;
    let ring_edge = ((764 * pw + 520) * 4) as usize;
    assert!(rgba[ring_edge] > 235 && rgba[ring_edge + 1] > 235, "SVG A arc ring rim must be white");
    assert!(rgba[ring_center] < 235 || rgba[ring_center + 1] < 235, "Even-odd SVG cutout center must NOT be solid white");

    // 2. Full-bleed modal emits IgnoreGuiInset=true, ScreenInsets=0, ModalBackdrop, NO *_Backdrop duplicate ScreenGui
    let xml = export_roblox_rbxmx_with_options(&spec, &HashMap::new(), &RobloxUiExportOptions::default());
    assert!(xml.contains("<bool name=\"IgnoreGuiInset\">true</bool><token name=\"ScreenInsets\">0</token>"));
    assert!(xml.contains("<string name=\"Name\">ModalBackdrop</string>"));
    assert!(!xml.contains("StylizedStoreTest_Backdrop"), "full-bleed modal must not emit redundant dark backdrop ScreenGui");

    // 3. Edge-docked `left_rail` (`anchor=ml`) promoted onto ScreenGui with DominantAxis=Height (1)
    let rail_xml = extract_item_xml(&xml, "left_rail");
    assert!(rail_xml.contains("<token name=\"DominantAxis\">1</token>"), "edge-docked rail must use DominantAxis=Height:\n{}", rail_xml);

    // 4. Italic font emits <Style>Italic</Style> and TextTransparency matches op=0.72
    let tab_xml = extract_item_xml(&xml, "muted_tab");
    assert!(tab_xml.contains("<Style>Italic</Style>"), "italic font must emit Style=Italic:\n{}", tab_xml);
    assert!(tab_xml.contains("<float name=\"TextTransparency\">0.280</float>"), "op=0.72 must emit TextTransparency=0.280:\n{}", tab_xml);

    // 5. Unrotated `dia_txt` MUST NOT be auto-parented inside 45-deg rotated `dia_bg` (prevents +45 deg text rotation leak!)
    let dia_bg_xml = extract_item_xml(&xml, "dia_bg");
    assert!(!dia_bg_xml.contains("<string name=\"Name\">dia_txt</string>"), "unrotated text must NOT be nested inside rotated diamond:\n{}", dia_bg_xml);
    let dia_txt_xml = extract_item_xml(&xml, "dia_txt");
    assert!(!dia_txt_xml.contains("<float name=\"Rotation\">45"), "dia_txt must remain horizontal:\n{}", dia_txt_xml);

    // 6. Full-bleed modal UIAnimator skips WaitForChild 2s stall and preserves opaque ModalBackdrop (never fades to 0.45!)
    assert!(xml.contains("local isFullBleedModal = inlineBd ~= nil"), "UIAnimator must detect inline full-bleed ModalBackdrop");
    assert!(xml.contains("if isModal and not isFullBleedModal then"), "UIAnimator must not dim or blur opaque full-bleed ModalBackdrop");
    // 7. `rect=x,y,w,h anchor=ml` preserves explicit x=0 instead of clobbering with default 24px margin!
    let rail_layer = spec.layers.iter().find(|l| l.id == "left_rail").expect("left_rail");
    assert_eq!(rail_layer.x, 0, "anchor=ml with explicit rect=0,0,... must keep x=0");
}
