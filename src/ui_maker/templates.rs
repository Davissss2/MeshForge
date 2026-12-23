// Built-in Figma-Style Game UI Templates (Armory Grid, Shop HUD, RPG Bag, Cyber Loadout, Boss HUD, Hero Card)

use super::types::{UiCardSpec, UiFooterSpec, UiGridSpec, UiHeaderSpec, UiLayer, UiTabBarSpec, UiTheme};

#[allow(dead_code)]
pub fn list_ui_templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("armory_18", "6x3 Pixel Armory Weapon Grid (18 voxel 3D weapons #33..#390, gold frame & chamfered blue cards)"),
        ("armory_shop_hud", "Complete Game Armory Screen (currency header + category tabs + 6x2 3D weapons + stat bars & EQUIP/UPGRADE)"),
        ("rpg_bag", "4x2 Fantasy RPG Inventory (header, gold counter, rarity-bordered 3D items & stats footer)"),
        ("sci_fi_armory", "4x2 Sci-Fi Cyber Loadout HUD (neon cyan frame, telemetry bars & live 3D weapons/mechs)"),
        ("boss_hud", "In-Game FPS/Action HUD Canvas (HP/Shield/Energy bars, wave badge & 4 hotbar 3D weapon slots)"),
        ("item_card_hero", "Single Hero Loot / Inspect Modal (giant 3D Ice Broadsword, MYTHIC badge, stat bars & CTA buttons)"),
        ("roblox_store", "Roblox Simulator Store UI (wooden stud frame, golden header, Server Luck 2x2 + Rainbow card, Seeds & TweenService animations)"),
        ("food_store", "Cartoon Food Simulator Store HUD (Sell/Base/Buy nav, cyan Store 2x2 Apple/Bananas/Cookie/Blueberries, Food/Swords/Boosts tabs, 6-slot hotbar & XP bar)"),
        ("anime_inventory", "Anime Emerald Slanted Inventory UI (skewed neon-lime ANIME ribbon, 5x3 striped 3D item grid, stats panel, EquipBest & PickUpAll)"),
    ]
}

fn armory_18_cards() -> Vec<UiCardSpec> {
    vec![
        UiCardSpec::preset_card("#33", "Hunting Sniper", "armory_33"),
        UiCardSpec::preset_card("#35", "Plasma Rifle", "armory_35"),
        UiCardSpec::preset_card("#41", "Tiger Bullpup", "armory_41"),
        UiCardSpec::preset_card("#43", "Siege Hand Cannon", "armory_43"),
        UiCardSpec::preset_card("#53", "Double Barrel Shotgun", "armory_53"),
        UiCardSpec::preset_card("#56", "Emerald Cyber Scythe", "armory_56"),
        UiCardSpec::preset_card("#75", "Dual Patriot SMGs", "armory_75"),
        UiCardSpec::preset_card("#77", "Crimson Flare Pistol", "armory_77"),
        UiCardSpec::preset_card("#78", "Golden Tommy Gun", "armory_78"),
        UiCardSpec::preset_card("#119", "Daisy Bouquet", "armory_119"),
        UiCardSpec::preset_card("#133", "Blade Rail Blaster", "armory_133"),
        UiCardSpec::preset_card("#134", "Hazard Flamethrower", "armory_134"),
        UiCardSpec::preset_card("#212", "Heavy Rocket Launcher", "armory_212"),
        UiCardSpec::preset_card("#218", "Quad Rail Shotgun", "armory_218"),
        UiCardSpec::preset_card("#263", "Ice Crystal Broadsword", "armory_263"),
        UiCardSpec::preset_card("#342", "Precision Rail Sniper", "armory_342"),
        UiCardSpec::preset_card("#345", "Royal Siege Cannon", "armory_345"),
        UiCardSpec::preset_card("#390", "Anti-Materiel Rail Rifle", "armory_390"),
    ]
}

fn mk_layer(
    id: &str, kind: &str, x: i32, y: i32, w: i32, h: i32,
    text: &str, bg_top: &str, bg_bot: &str, border: &str, fg: &str, accent: &str,
) -> UiLayer {
    UiLayer {
        id: id.into(),
        kind: kind.into(),
        visible: true,
        x, y, w, h,
        text: text.into(),
        bg_top: bg_top.into(),
        bg_bot: bg_bot.into(),
        border: border.into(),
        fg: fg.into(),
        accent: accent.into(),
        cut_px: 16,
        value: 0.75,
        font_scale: 3,
        preset: None,
        dsl: None,
        shadow: true,
        radius_px: 0,
        yaw: 0.0,
        pitch: 0.0,
        image_b64: None,
        font_style: String::new(),
        pattern: String::new(),
        stroke_px: 0,
        sub_text: String::new(),
        anim: String::new(),
        skew_px: 0,
        opacity: 1.0,
        blur_px: 0,
        shadow_blur: 0,
        grad_angle: 0.0,
        icon: String::new(),
        state: String::new(),
        align: String::new(),
        extra: String::new(),
        image_path: None,
        slice_center: None,
        font_path: None,
        asset_id: None,
        roblox_path: None,
        active: None,
        scroll: String::new(),
        layout_kind: String::new(),
        layout_cols: 0,
        layout_gap: 0,
        layout_pad: 0,
        component_name: None,
        parent_id: None,
        justify: String::new(),
        align_items: String::new(),
        aspect_ratio: 0.0,
        clip_children: false,
        font_px: 0.0,
        path_data: String::new(),
        glow: String::new(),
        glow_r: 0,
        glow_op: 0.0,
        rot_deg: 0.0,
        stroke_none: false,
        role: String::new(),
        blend_mode: String::new(),
        text_stroke: 0.0,
        text_border: String::new(),
        glossy: None,
        clickable: false,
        tint: String::new(),
        stroke_explicit: false,
        radius_explicit: false,
        shadow_explicit: false,
        bevel: false,
        anchor: String::new(),
        image_scale: String::new(),
        slice_scale: 0.0,
        slice_insets: false,
        viewbox: None,
        lip: String::new(),
        hide_on_touch: false,
        auto_w: false,
        auto_h: false,
        child_anchor: String::new(),
        child_off: None,
        rim: String::new(),
        flex_w: false,
        flex_h: false,
        action: String::new(),
        tab_group: String::new(),
        tab_page: String::new(),
        hotkey: String::new(),
        start_hidden: false,
    }
}

fn build_roblox_store_template() -> UiGridSpec {
    let mut layers: Vec<UiLayer> = Vec::new();
    let ink = "#140b06";

    let mk_box = |id: &str, kind: &str, x: i32, y: i32, w: i32, h: i32, text: &str, top: &str, bot: &str, pat: &str, rad: u32, stroke: u32| -> UiLayer {
        let mut l = mk_layer(id, kind, x, y, w, h, text, top, bot, ink, "#ffffff", ink);
        l.cut_px = 0;
        l.radius_px = rad;
        l.stroke_px = stroke;
        l.pattern = pat.into();
        l.shadow = false;
        l
    };

    // Centered wooden stud outer modal frame floating over Roblox cyan sky
    let ox = 48;
    let oy = 30;
    let mut modal_bg = mk_box("store_modal_frame", "panel", ox, oy, 1024, 660, "", "#683a1b", "#45240e", "studs", 6, 4);
    modal_bg.shadow = true;
    layers.push(modal_bg);

    // Golden studded Store header bar
    layers.push(mk_box("store_header", "panel", ox + 8, oy + 8, 1008, 66, "", "#ffcf2b", "#ef820a", "studs", 6, 4));
    let mut basket = mk_layer("header_basket", "icon3d", ox + 14, oy + 10, 62, 62, "", "", "", "", "", "");
    basket.preset = Some("shop_basket".into());
    basket.anim = "bob".into();
    layers.push(basket);
    let mut h_title = mk_layer("header_title", "text", ox + 84, oy + 24, 220, 40, "Store", "", "", "", "#ffffff", ink);
    h_title.font_scale = 5;
    h_title.font_style = "bold".into();
    layers.push(h_title);

    // Header navigation tabs + Close X
    for (id, lbl, x, w, top, bot, fg) in [
        ("tab_seeds", "Seeds", ox + 442, 146, "#b032e6", "#7a14bd", "#ffffff"),
        ("tab_gears", "Gears", ox + 596, 146, "#0c7ec2", "#084e8a", "#ffffff"),
        ("tab_sheckles", "Sheckles", ox + 750, 196, "#ffd22b", "#e87808", "#101620"),
        ("btn_close", "X", ox + 954, 52, "#e02424", "#991b1b", "#ffffff"),
    ] {
        let mut b = mk_box(id, "button", x, oy + 17, w, 48, lbl, top, bot, "", 6, 3);
        b.fg = fg.into();
        b.font_scale = 3;
        b.font_style = "bold".into();
        b.anim = "hover".into();
        b.shadow = true;
        layers.push(b);
    }

    // Main wooden inner tray
    layers.push(mk_box("inner_tray", "panel", ox + 18, oy + 82, 988, 566, "", "#562e14", "#3d1e0b", "studs", 6, 3));

    // Section 1: Server Luck banner
    layers.push(mk_box("sec_luck_bg", "panel", ox + 28, oy + 94, 960, 52, "", "#d2ff2b", "#6fd400", "studs", 5, 3));
    let mut sec1_t = mk_layer("sec_luck_title", "text", ox + 44, oy + 108, 360, 32, "Server Luck", "", "", "", "#ffffff", ink);
    sec1_t.font_scale = 4;
    sec1_t.font_style = "bold".into();
    layers.push(sec1_t);

    // 2x2 Server Luck Offer Grid container
    layers.push(mk_box("luck_grid_bg", "panel", ox + 28, oy + 154, 960, 240, "", "#42210e", "#2d1609", "studs", 4, 3));

    let luck_cards = [
        ("luck_1", ox + 38, oy + 163, "Server Luck", "1x > 2x", "#cfff2e", "#4bc400", "studs", "", "#ffe033", "#ef8608"),
        ("luck_2", ox + 514, oy + 163, "Gold Server Luck", "1x > 4x", "#ffe22b", "#f57c08", "studs", "", "#c2ff2b", "#45bf00"),
        ("luck_3", ox + 38, oy + 279, "Void Server Luck", "1x > 6x", "#e044ff", "#7c1ad4", "studs", "", "#c2ff2b", "#45bf00"),
        ("luck_4", ox + 514, oy + 279, "Rainbow Server Luck", "1x > 8x", "#ff2a78", "#00e8ff", "rainbow", "rainbow", "#c2ff2b", "#45bf00"),
    ];
    for (cid, cx, cy, title, mult, ctop, cbot, pat, anim, btop, bbot) in luck_cards {
        let mut card = mk_box(&format!("card_{}", cid), "panel", cx, cy, 464, 108, "", ctop, cbot, pat, 5, 3);
        card.anim = anim.into();
        layers.push(card);

        let ibox = mk_box(&format!("ibox_{}", cid), "panel", cx + 10, cy + 10, 88, 88, "", "#1a0c06", "#0b0503", "", 4, 3);
        layers.push(ibox);

        let mut ic = mk_layer(&format!("clover_{}", cid), "icon3d", cx + 14, cy + 14, 80, 80, "", "", "", "", "", "");
        ic.preset = Some("lucky_clover".into());
        ic.anim = "bob".into();
        layers.push(ic);

        let mut ct = mk_layer(&format!("title_{}", cid), "text", cx + 108, cy + 14, 348, 26, title, "", "", "", "#ffffff", ink);
        ct.font_scale = 3;
        ct.font_style = "bold".into();
        layers.push(ct);

        let mut dur = mk_layer(&format!("dur_{}", cid), "text", cx + 108, cy + 48, 160, 18, "(10 mins)", "", "", "", "#ffffff", ink);
        dur.font_scale = 2;
        dur.font_style = "bold".into();
        layers.push(dur);

        let mut mx = mk_layer(&format!("mult_{}", cid), "text", cx + 108, cy + 74, 160, 22, mult, "", "", "", "#ffffff", ink);
        mx.font_scale = 2;
        mx.font_style = "bold".into();
        layers.push(mx);

        let mut buy = mk_box(&format!("btn_buy_{}", cid), "button", cx + 310, cy + 52, 142, 44, "⏣ 500", btop, bbot, "", 5, 3);
        buy.fg = "#101620".into();
        buy.font_scale = 3;
        buy.font_style = "bold".into();
        buy.anim = "pulse".into();
        buy.shadow = true;
        layers.push(buy);
    }

    // Section 2: Seeds banner
    layers.push(mk_box("sec_seeds_bg", "panel", ox + 28, oy + 406, 960, 52, "", "#e044ff", "#9b14d4", "studs", 5, 3));
    let mut sec2_t = mk_layer("sec_seeds_title", "text", ox + 44, oy + 420, 240, 32, "Seeds", "", "", "", "#ffffff", ink);
    sec2_t.font_scale = 4;
    sec2_t.font_style = "bold".into();
    layers.push(sec2_t);

    // 2 Dark Obsidian Seed Cards
    layers.push(mk_box("seeds_grid_bg", "panel", ox + 28, oy + 466, 960, 122, "", "#42210e", "#2d1609", "studs", 4, 3));
    for (sid, sx, tag, sub_bot) in [
        ("seed_secret", ox + 38, "Secret", ""),
        ("seed_god", ox + 514, "God", "1x Seed"),
    ] {
        let mut scard = mk_box(&format!("card_{}", sid), "panel", sx, oy + 474, 464, 106, "", "#3c3e47", "#17181f", "", 5, 3);
        scard.sub_text = tag.into();
        scard.font_scale = 3;
        layers.push(scard);

        layers.push(mk_box(&format!("ibox_{}", sid), "panel", sx + 10, oy + 484, 86, 86, "", "#140b06", "#080402", "", 4, 3));
        let mut ic = mk_layer(&format!("clover_{}", sid), "icon3d", sx + 14, oy + 488, 78, 78, "", "", "", "", "", "");
        ic.preset = Some("lucky_clover".into());
        ic.anim = "bob".into();
        layers.push(ic);

        let mut st = mk_layer(&format!("title_{}", sid), "text", sx + 108, oy + 488, 220, 26, "Seed Name", "", "", "", "#ffffff", ink);
        st.font_scale = 3;
        st.font_style = "bold".into();
        layers.push(st);

        if !sub_bot.is_empty() {
            let mut sb = mk_layer(&format!("sub_{}", sid), "text", sx + 108, oy + 548, 160, 20, sub_bot, "", "", "", "#ffffff", ink);
            sb.font_scale = 2;
            sb.font_style = "bold".into();
            layers.push(sb);
        }

        let mut buy = mk_box(&format!("btn_buy_{}", sid), "button", sx + 310, oy + 524, 142, 44, "⏣ 500", "#ffe033", "#ef8608", "", 5, 3);
        buy.fg = "#101620".into();
        buy.font_scale = 3;
        buy.font_style = "bold".into();
        buy.anim = "pulse".into();
        buy.shadow = true;
        layers.push(buy);
    }

    // Bottom Gamepasses golden peek bar (flush width=960) + thin vertical scrollbar on right
    layers.push(mk_box("sec_gamepasses_bg", "panel", ox + 28, oy + 596, 960, 44, "", "#ffe22b", "#f2920a", "studs", 5, 3));
    let mut gp_t = mk_layer("sec_gamepasses_title", "text", ox + 44, oy + 608, 320, 26, "Gamepasses", "", "", "", "#ffffff", ink);
    gp_t.font_scale = 3;
    gp_t.font_style = "bold".into();
    layers.push(gp_t);
    layers.push(mk_box("scroll_track", "panel", ox + 994, oy + 96, 8, 540, "", "#2a1408", "#1c0d04", "", 3, 2));
    layers.push(mk_box("scroll_thumb", "panel", ox + 994, oy + 106, 8, 210, "", "#b07442", "#7c4820", "", 3, 1));

    UiGridSpec {
        title: "Roblox Simulator Store".into(),
        cols: 2,
        cell_w: 224,
        cell_h: 224,
        gap: 8,
        padding: 12,
        theme: UiTheme::roblox_sim(),
        canvas_w: Some(1120),
        canvas_h: Some(720),
        header: None,
        tab_bar: None,
        footer: None,
        cards: Vec::new(),
        layers,
        format: None,
        layout_mode: "modal_centered".into(),
        tokens: std::collections::HashMap::new(),
        components: std::collections::HashMap::new(),
    }
}

fn build_anime_inventory_template() -> UiGridSpec {
    let mut layers: Vec<UiLayer> = Vec::new();
    let neon = "#46f524";
    let dark_ink = "#061606";

    let mk_a = |id: &str, kind: &str, x: i32, y: i32, w: i32, h: i32, text: &str, top: &str, bot: &str, brd: &str, pat: &str, skew: i32, stroke: u32| -> UiLayer {
        let mut l = mk_layer(id, kind, x, y, w, h, text, top, bot, brd, "#ffffff", dark_ink);
        l.cut_px = 0;
        l.radius_px = if skew == 0 { 8 } else { 0 };
        l.stroke_px = stroke;
        l.pattern = pat.into();
        l.skew_px = skew;
        l.shadow = false;
        l
    };

    // Clean offset comic drop-backing behind main window (bottom-left neon lime + dark slab, flush right)
    layers.push(mk_a("back_neon_edge", "panel", 72, 540, 460, 28, "", "#3ef01e", "#1eb810", "#061606", "", 16, 2));
    layers.push(mk_a("back_dark_slab", "panel", 68, 534, 480, 26, "", "#070c07", "#030603", "#070c07", "", 14, 2));

    // Main dark emerald frame
    layers.push(mk_a("main_window", "panel", 56, 68, 902, 476, "", "#145410", "#072007", neon, "halftone", 0, 4));

    // Slanted top-left ANIME yellow-lime comic ribbon + 4-point star sparkle
    let mut ribbon = mk_a("anime_ribbon", "panel", 26, 36, 408, 72, "", "#f6ff28", "#2ee818", dark_ink, "stripes", 30, 4);
    ribbon.shadow = true;
    layers.push(ribbon);
    let mut r_title = mk_layer("anime_title", "text", 136, 54, 240, 42, "ANIME", "", "", "", "#ffffff", dark_ink);
    r_title.font_scale = 5;
    r_title.font_style = "bold".into();
    layers.push(r_title);
    let mut sparkle = mk_layer("ribbon_sparkle", "text", 424, 22, 48, 48, "✦", "", "", "", "#ffffff", "#1e3a5f");
    sparkle.font_scale = 5;
    sparkle.anim = "bob".into();
    layers.push(sparkle);

    // Top bar icons ($ + Lock + Slanted Search + Crimson X)
    let mut dol = mk_layer("ico_money", "text", 482, 82, 30, 32, "$", "", "", "", "#ffffff", dark_ink);
    dol.font_scale = 4;
    dol.font_style = "bold".into();
    layers.push(dol);
    let mut lck = mk_layer("ico_lock", "text", 518, 82, 34, 32, "🔒", "", "", "", "#ffffff", dark_ink);
    lck.font_scale = 4;
    layers.push(lck);
    let mut srch = mk_a("search_box", "panel", 566, 78, 280, 40, "Search......", "#082208", "#041204", "#28881e", "", 14, 2);
    srch.fg = "#749c74".into();
    srch.font_scale = 2;
    layers.push(srch);
    let mut btn_x = mk_a("btn_close", "button", 914, 28, 76, 62, "X", "#ff2a54", "#c40d2e", "#14040a", "", 20, 3);
    btn_x.font_scale = 4;
    btn_x.font_style = "bold".into();
    btn_x.anim = "hover".into();
    btn_x.shadow = true;
    layers.push(btn_x);

    // Left Hero Unit Inspect Column
    layers.push(mk_a("inspect_box", "panel", 74, 134, 266, 346, "", "#082408", "#041204", "#24861a", "", 0, 3));
    let mut hero_ic = mk_layer("inspect_3d", "icon3d", 104, 140, 206, 152, "", "", "", "", "", "");
    hero_ic.preset = Some("armory_263".into());
    hero_ic.anim = "bob".into();
    layers.push(hero_ic);

    for (si, (lbl, val)) in [
        ("Attack", "9,420"),
        ("Power", "S+"),
        ("Speed", "185"),
        ("Crit", "42%"),
        ("Luck", "2.5x"),
    ]
    .iter()
    .enumerate()
    {
        let sy = 296 + si as i32 * 24;
        let mut l_txt = mk_layer(&format!("stat_l_{}", si), "text", 92, sy, 130, 20, lbl, "", "", "", "#f2fff2", dark_ink);
        l_txt.font_scale = 2;
        l_txt.font_style = "bold".into();
        layers.push(l_txt);
        let mut v_txt = mk_layer(&format!("stat_v_{}", si), "text", 242, sy, 86, 20, val, "", "", "", "#d8ff66", dark_ink);
        v_txt.font_scale = 2;
        v_txt.font_style = "bold".into();
        layers.push(v_txt);
    }

    let mut btn_disp = mk_a("btn_display", "button", 124, 424, 166, 44, "Display", "#eeff28", "#62e210", "#0e3806", "stripes", 14, 3);
    btn_disp.fg = "#101620".into();
    btn_disp.font_scale = 3;
    btn_disp.font_style = "bold".into();
    btn_disp.anim = "pulse".into();
    btn_disp.shadow = true;
    layers.push(btn_disp);

    // Bottom-left Inventory count bar
    let mut inv_bar = mk_a("inv_counter", "panel", 74, 490, 266, 40, "Inventory: 15/75", "#082208", "#041104", "#227818", "", 0, 2);
    inv_bar.font_scale = 2;
    inv_bar.font_style = "bold".into();
    layers.push(inv_bar);

    // Right 5x3 + 4th Clipped Peek Row Diagonal-Striped Emerald Inventory Grid
    layers.push(mk_a("grid_tray", "panel", 356, 134, 584, 346, "", "#041304", "#020902", "#1c6e14", "", 0, 3));
    let slot_icons = [
        "armory_263", "armory_56", "armory_78", "armory_35", "armory_43",
        "armory_33", "armory_41", "armory_75", "armory_345", "armory_342",
        "armory_212", "armory_218", "armory_134", "armory_390", "pixel_cannon",
    ];
    for (idx, preset) in slot_icons.iter().enumerate() {
        let col = (idx % 5) as i32;
        let row = (idx / 5) as i32;
        let sx = 370 + col * 112;
        let sy = 144 + row * 98;
        let mut sl = mk_a(&format!("slot_{:02}", idx + 1), "panel", sx, sy, 102, 88, "", "#d8f63a", "#1e9616", "#58f52c", "stripes", 0, 2);
        sl.radius_px = 4;
        layers.push(sl);
        let mut ic = mk_layer(&format!("slot_ic_{:02}", idx + 1), "icon3d", sx + 10, sy + 5, 82, 78, "", "", "", "", "", "");
        ic.preset = Some((*preset).into());
        layers.push(ic);
    }
    // 4th partial scroll-peek row at bottom of grid_tray
    for col in 0..5 {
        let sx = 370 + col * 112;
        let mut peek = mk_a(&format!("slot_peek_{}", col + 1), "panel", sx, 438, 102, 34, "", "#86a828", "#185810", "#389820", "stripes", 0, 2);
        peek.radius_px = 3;
        layers.push(peek);
    }

    // Bottom-right slanted CTA buttons: Equip Best & Pick Up All
    let mut btn_eq = mk_a("btn_equip_best", "button", 566, 488, 180, 44, "Equip Best", "#ecff28", "#5ee010", "#0e3806", "stripes", 14, 3);
    btn_eq.fg = "#101620".into();
    btn_eq.font_scale = 2;
    btn_eq.font_style = "bold".into();
    btn_eq.anim = "pulse".into();
    btn_eq.shadow = true;
    layers.push(btn_eq);

    let mut btn_pu = mk_a("btn_pickup_all", "button", 760, 488, 180, 44, "Pick Up All", "#c81422", "#8e0c16", "#2c060a", "stripes", 14, 3);
    btn_pu.font_scale = 2;
    btn_pu.font_style = "bold".into();
    btn_pu.anim = "hover".into();
    btn_pu.shadow = true;
    layers.push(btn_pu);

    UiGridSpec {
        title: "Anime Emerald Inventory".into(),
        cols: 5,
        cell_w: 102,
        cell_h: 98,
        gap: 10,
        padding: 12,
        theme: UiTheme::anime_emerald(),
        canvas_w: Some(1024),
        canvas_h: Some(600),
        header: None,
        tab_bar: None,
        footer: None,
        cards: Vec::new(),
        layers,
        format: None,
        layout_mode: "modal_centered".into(),
        tokens: std::collections::HashMap::new(),
        components: std::collections::HashMap::new(),
    }
}

pub fn get_ui_template(name: &str) -> Option<UiGridSpec> {
    match name.to_lowercase().as_str() {
        "armory_18" | "armory" | "pixel_armory" => Some(UiGridSpec {
            title: "Pixel Armory Showcase (18 Weapons)".into(),
            cols: 6,
            cell_w: 224,
            cell_h: 224,
            gap: 8,
            padding: 14,
            theme: UiTheme::pixel_armory(),
            canvas_w: None,
            canvas_h: None,
            header: None,
            tab_bar: None,
            footer: None,
            cards: armory_18_cards(),
            layers: Vec::new(),
            format: None,
            layout_mode: "modal_centered".into(),
            tokens: std::collections::HashMap::new(),
            components: std::collections::HashMap::new(),
        }),
        "armory_shop_hud" | "shop" => Some(UiGridSpec {
            title: "ARMORY LOADOUT".into(),
            cols: 6,
            cell_w: 204,
            cell_h: 204,
            gap: 8,
            padding: 16,
            theme: UiTheme::pixel_armory(),
            canvas_w: None,
            canvas_h: None,
            header: Some(UiHeaderSpec {
                title: "ARMORY".into(),
                subtitle: "LVL 42".into(),
                pills: vec![("12450 G".into(), "#ffd43b".into()), ("380 GEM".into(), "#38e8ff".into())],
                bg_top: "#103262".into(),
                bg_bot: "#081c3a".into(),
            }),
            tab_bar: Some(UiTabBarSpec {
                tabs: vec!["ALL".into(), "PRIMARY".into(), "SNIPER".into(), "HEAVY".into(), "MELEE".into()],
                active: 0,
            }),
            footer: Some(UiFooterSpec {
                stats: vec![
                    ("DMG".into(), 0.88, "#ff4d4d".into()),
                    ("RATE".into(), 0.72, "#ffd43b".into()),
                    ("MOB".into(), 0.65, "#34d399".into()),
                ],
                cta_label: "EQUIP".into(),
                cta_color: "#22c55e".into(),
                sec_label: "UPGRADE".into(),
                sec_color: "#f59e0b".into(),
            }),
            cards: vec![
                UiCardSpec::preset_card("#33", "Hunting Sniper", "armory_33").with_rarity("#38bdf8").with_sub("RARE"),
                UiCardSpec::preset_card("#35", "Plasma Rifle", "armory_35").with_rarity("#d946ef").with_sub("EPIC"),
                UiCardSpec::preset_card("#43", "Siege Cannon", "armory_43").with_rarity("#f59e0b").with_sub("LEGEND"),
                UiCardSpec::preset_card("#56", "Cyber Scythe", "armory_56").with_rarity("#d946ef").with_sub("EPIC"),
                UiCardSpec::preset_card("#78", "Gold Tommy", "armory_78").with_rarity("#f59e0b").with_sub("LEGEND"),
                UiCardSpec::preset_card("#134", "Flamethrower", "armory_134").with_rarity("#38bdf8").with_sub("RARE"),
                UiCardSpec::preset_card("#212", "Rocket Heavy", "armory_212").with_rarity("#38bdf8").with_sub("RARE"),
                UiCardSpec::preset_card("#218", "Quad Rail", "armory_218").with_rarity("#d946ef").with_sub("EPIC"),
                UiCardSpec::preset_card("#263", "Ice Blade", "armory_263").with_rarity("#22f2ff").with_sub("MYTHIC"),
                UiCardSpec::preset_card("#342", "Rail Sniper", "armory_342").with_rarity("#22f2ff").with_sub("MYTHIC"),
                UiCardSpec::preset_card("#345", "Royal Siege", "armory_345").with_rarity("#f59e0b").with_sub("LEGEND"),
                UiCardSpec::preset_card("#390", "Rail Rifle", "armory_390").with_rarity("#d946ef").with_sub("EPIC"),
            ],
            layers: Vec::new(),
            format: None,
            layout_mode: "modal_centered".into(),
            tokens: std::collections::HashMap::new(),
            components: std::collections::HashMap::new(),
        }),
        "rpg_bag" | "rpg" => Some(UiGridSpec {
            title: "ADVENTURER BAG".into(),
            cols: 4,
            cell_w: 216,
            cell_h: 216,
            gap: 10,
            padding: 16,
            theme: UiTheme::rpg_bronze(),
            canvas_w: None,
            canvas_h: None,
            header: Some(UiHeaderSpec {
                title: "INVENTORY".into(),
                subtitle: "SLOTS 8/16".into(),
                pills: vec![("4820 GOLD".into(), "#f5c451".into())],
                bg_top: "#3b291c".into(),
                bg_bot: "#1d140d".into(),
            }),
            tab_bar: None,
            footer: Some(UiFooterSpec {
                stats: vec![("ATK".into(), 0.84, "#ef4444".into()), ("DEF".into(), 0.62, "#38bdf8".into())],
                cta_label: "EQUIP".into(),
                cta_color: "#d97706".into(),
                sec_label: "SELL".into(),
                sec_color: "#475569".into(),
            }),
            cards: vec![
                UiCardSpec::preset_card("#01", "Runic Sword", "sword").with_rarity("#f59e0b"),
                UiCardSpec::preset_card("#02", "Mana Potion", "crystal_potion").with_rarity("#38bdf8"),
                UiCardSpec::preset_card("#03", "Ice Blade", "armory_263").with_rarity("#22d3ee"),
                UiCardSpec::preset_card("#04", "War Banner", "knight_banner").with_rarity("#ef4444"),
                UiCardSpec::preset_card("#05", "Daisy Charm", "armory_119").with_rarity("#4ade80"),
                UiCardSpec::preset_card("#06", "Marble Pawn", "chess_pawn"),
                UiCardSpec::preset_card("#07", "Tavern Mug", "mug"),
                UiCardSpec::preset_card("#08", "Brass Lamp", "lamp"),
            ],
            layers: Vec::new(),
            format: None,
            layout_mode: "modal_centered".into(),
            tokens: std::collections::HashMap::new(),
            components: std::collections::HashMap::new(),
        }),
        "sci_fi_armory" | "scifi" | "cyber" => Some(UiGridSpec {
            title: "CYBER LOADOUT".into(),
            cols: 4,
            cell_w: 216,
            cell_h: 216,
            gap: 10,
            padding: 16,
            theme: UiTheme::cyber_hud(),
            canvas_w: None,
            canvas_h: None,
            header: Some(UiHeaderSpec {
                title: "CYBER ARMORY".into(),
                subtitle: "MK-V".into(),
                pills: vec![("CR 9900".into(), "#22d3ee".into())],
                bg_top: "#102840".into(),
                bg_bot: "#081422".into(),
            }),
            tab_bar: None,
            footer: Some(UiFooterSpec {
                stats: vec![("PWR".into(), 0.92, "#22d3ee".into()), ("HEAT".into(), 0.44, "#f97316".into())],
                cta_label: "DEPLOY".into(),
                cta_color: "#0ea5e9".into(),
                sec_label: "MOD".into(),
                sec_color: "#334155".into(),
            }),
            cards: vec![
                UiCardSpec::preset_card("#01", "Plasma Cannon", "pixel_cannon").with_rarity("#22d3ee"),
                UiCardSpec::preset_card("#02", "Plasma Rifle", "armory_35").with_rarity("#e879f9"),
                UiCardSpec::preset_card("#03", "Cyber Scythe", "armory_56").with_rarity("#34d399"),
                UiCardSpec::preset_card("#04", "Quad Railgun", "armory_218").with_rarity("#fb923c"),
                UiCardSpec::preset_card("#05", "Rail Sniper", "armory_342").with_rarity("#f43f5e"),
                UiCardSpec::preset_card("#06", "Anti-Materiel", "armory_390").with_rarity("#60a5fa"),
                UiCardSpec::preset_card("#07", "Recon Drone", "drone"),
                UiCardSpec::preset_card("#08", "Vanguard Mech", "robot"),
            ],
            layers: Vec::new(),
            format: None,
            layout_mode: "modal_centered".into(),
            tokens: std::collections::HashMap::new(),
            components: std::collections::HashMap::new(),
        }),
        "boss_hud" | "hud" => {
            let mut hp = mk_layer("hp_bar", "bar", 28, 28, 320, 34, "HP 92/100", "#141a24", "#0c1018", "#334155", "#ffffff", "#ef4444");
            hp.value = 0.92;
            let mut sh = mk_layer("sh_bar", "bar", 28, 70, 280, 28, "SHIELD 75%", "#141a24", "#0c1018", "#334155", "#e0f7ff", "#22d3ee");
            sh.value = 0.75;
            let mut boss_lbl = mk_layer("boss_name", "badge", 430, 20, 420, 34, "BOSS: LAVA DRAKE LVL 99", "#3b0a14", "#1f050a", "#f43f5e", "#ffd8d8", "#f43f5e");
            boss_lbl.font_scale = 2;
            boss_lbl.radius_px = 8;
            let mut boss_hp = mk_layer("boss_hp", "bar", 390, 62, 500, 32, "BOSS HP 68%", "#1c0910", "#12050a", "#fb7185", "#ffffff", "#f43f5e");
            boss_hp.value = 0.68;
            let mut wave = mk_layer("wave_badge", "badge", 928, 24, 324, 52, "WAVE 12 | 48200", "#122a48", "#0a192e", "#ffd43b", "#ffffff", "#ffd43b");
            wave.font_scale = 2;
            wave.radius_px = 8;
            let mut ult = mk_layer("ult_radial", "radial", 968, 540, 136, 136, "ULT 82%", "#0c1524", "#08101c", "#f59e0b", "#fef08a", "#f59e0b");
            ult.value = 0.82;
            ult.font_scale = 2;
            let mut radar = mk_layer("radar_ring", "radial", 1122, 540, 130, 130, "RADAR", "#0c1524", "#08101c", "#22d3ee", "#e0f7ff", "#22d3ee");
            radar.value = 0.64;
            radar.font_scale = 2;
            let mut boss_icon = mk_layer("boss_preview", "icon3d", 470, 132, 340, 340, "", "", "", "", "", "");
            boss_icon.preset = Some("boss_dragon".into());
            let mut slots = vec![hp, sh, boss_lbl, boss_hp, wave, boss_icon, ult, radar];
            let hotbar = [("1", "armory_35", "#d946ef"), ("2", "armory_263", "#22d3ee"), ("3", "armory_43", "#f59e0b"), ("4", "armory_342", "#f43f5e")];
            for (i, (k, pr, col)) in hotbar.iter().enumerate() {
                let x = 336 + i as i32 * 148;
                let mut bg = mk_layer(&format!("slot_{}", k), "panel", x, 540, 136, 136, k, "#167ad0", "#084b96", col, "#ffffff", col);
                bg.cut_px = 18;
                let mut ic = mk_layer(&format!("icon_{}", k), "icon3d", x + 8, 552, 120, 118, "", "", "", "", "", "");
                ic.preset = Some((*pr).into());
                slots.push(bg);
                slots.push(ic);
            }
            Some(UiGridSpec {
                title: "IN-GAME ACTION HUD".into(),
                cols: 4,
                cell_w: 128,
                cell_h: 128,
                gap: 8,
                padding: 16,
                theme: UiTheme::cyber_hud(),
                canvas_w: Some(1280),
                canvas_h: Some(720),
                header: None,
                tab_bar: None,
                footer: None,
                cards: Vec::new(),
                layers: slots,
                format: None,
                layout_mode: "hud_fullscreen".into(),
                tokens: std::collections::HashMap::new(),
                components: std::collections::HashMap::new(),
            })
        }
        "item_card_hero" | "hero_card" => {
            let mut frame = mk_layer("card_bg", "panel", 24, 24, 472, 652, "", "#1468bd", "#07346d", "#ffd43b", "#ffffff", "#4cc0ff");
            frame.cut_px = 34;
            let mut rarity = mk_layer("rarity_pill", "badge", 48, 44, 280, 40, "MYTHIC #263", "#0369a1", "#075985", "#7dd3fc", "#ffffff", "#38f2ff");
            rarity.font_scale = 3;
            let mut hero_ic = mk_layer("hero_3d", "icon3d", 64, 96, 392, 310, "", "", "", "", "", "");
            hero_ic.preset = Some("armory_263".into());
            let mut title = mk_layer("item_title", "text", 48, 418, 424, 34, "ICE CRYSTAL BLADE", "", "", "", "#ffffff", "#080b12");
            title.font_scale = 3;
            let mut s1 = mk_layer("stat_dmg", "bar", 48, 466, 424, 30, "DAMAGE 96", "#0b1a30", "#071020", "#38bdf8", "#ffffff", "#22d3ee");
            s1.value = 0.96;
            let mut s2 = mk_layer("stat_spd", "bar", 48, 506, 424, 30, "SPEED 88", "#0b1a30", "#071020", "#38bdf8", "#ffffff", "#34d399");
            s2.value = 0.88;
            let mut s3 = mk_layer("stat_crit", "bar", 48, 546, 424, 30, "CRIT 74", "#0b1a30", "#071020", "#38bdf8", "#ffffff", "#ffd43b");
            s3.value = 0.74;
            let btn_eq = mk_layer("btn_equip", "button", 48, 594, 204, 58, "EQUIP", "#15803d", "#0d5c2b", "#86efac", "#ffffff", "#14532d");
            let btn_up = mk_layer("btn_forge", "button", 268, 594, 204, 58, "UPGRADE", "#b45309", "#78350f", "#fde047", "#ffffff", "#78350f");
            Some(UiGridSpec {
                title: "HERO INSPECT CARD".into(),
                cols: 1,
                cell_w: 224,
                cell_h: 224,
                gap: 8,
                padding: 16,
                theme: UiTheme::pixel_armory(),
                canvas_w: Some(520),
                canvas_h: Some(700),
                header: None,
                tab_bar: None,
                footer: None,
                cards: Vec::new(),
                layers: vec![frame, rarity, hero_ic, title, s1, s2, s3, btn_eq, btn_up],
                format: None,
                layout_mode: "modal_centered".into(),
                tokens: std::collections::HashMap::new(),
                components: std::collections::HashMap::new(),
            })
        }
        "roblox_store" | "roblox" | "store" | "grow_store" => Some(build_roblox_store_template()),
        "food_store" | "food" | "sim_store" => Some(super::food_store_tpl::build_food_store_template()),
        "anime_inventory" | "anime" | "anime_inv" => Some(build_anime_inventory_template()),
        _ => None,
    }
}
