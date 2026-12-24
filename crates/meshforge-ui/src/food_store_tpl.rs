// 1:1 Roblox Cartoon Food Simulator Store UI Template (`food_store`)
// Top Nav (Sell / Base / Buy) + Glossy Cyan Store Modal (2x2 Apple/Bananas/Cookie/Blueberries)
// + Category Tabs (Food / Swords / Boosts) + 6-Slot Hotbar + Full-Width XP Bar

use super::types::{UiGridSpec, UiLayer, UiTheme};

fn mk_el(
    id: &str, kind: &str, x: i32, y: i32, w: i32, h: i32,
    text: &str, bg_top: &str, bg_bot: &str, border: &str, fg: &str, accent: &str,
) -> UiLayer {
    let mut l = UiLayer::new(id, kind, x, y, w, h);
    l.text = text.into();
    l.bg_top = bg_top.into();
    l.bg_bot = bg_bot.into();
    l.border = border.into();
    l.fg = fg.into();
    l.accent = accent.into();
    l.cut_px = 0;
    l.radius_px = 10;
    l.stroke_px = 4;
    l.font_style = "bold".into();
    l
}

pub fn build_food_store_template() -> UiGridSpec {
    let mut layers: Vec<UiLayer> = Vec::new();
    let ink = "#0b1220";

    // 1. TOP NAVIGATION BAR: Sell (Green) | Base (Sky Blue, slightly taller) | Buy (Orange)
    for (id, label, x, y, w, h, top, bot, fg) in [
        ("nav_sell", "Sell", 180, 22, 276, 56, "#6ae61e", "#18a80a", "#101620"),
        ("nav_base", "Base", 476, 18, 328, 64, "#0c7ec2", "#084e8a", "#ffffff"),
        ("nav_buy",  "Buy",  824, 22, 276, 56, "#ffc824", "#e87808", "#101620"),
    ] {
        let mut b = mk_el(id, "button", x, y, w, h, label, top, bot, ink, fg, ink);
        b.radius_px = 10;
        b.stroke_px = 4;
        b.pattern = "studs".into();
        b.anim = "hover".into();
        b.font_scale = 3;
        b.shadow = true;
        layers.push(b);
    }

    // 2. MAIN CENTERED STORE MODAL FRAME (outer dark border + bright cyan glossy shell)
    let mx = 148;
    let my = 114;
    let mw = 984;
    let mh = 370;

    let mut modal = mk_el("store_modal_frame", "panel", mx, my, mw, mh, "", "#24c6ff", "#0978d4", ink, "#ffffff", ink);
    modal.radius_px = 14;
    modal.stroke_px = 5;
    modal.pattern = "studs".into();
    modal.shadow = true;
    layers.push(modal);

    // Header Bar inside modal (seamless inside cyan modal shell)
    let mut hdr = mk_el("store_header", "panel", mx + 8, my + 8, mw - 16, 62, "", "#36d8ff", "#1292e8", "#0a2540", "#ffffff", ink);
    hdr.radius_px = 10;
    hdr.stroke_px = 0;
    layers.push(hdr);

    let mut h_icon = mk_el("header_basket", "icon3d", mx + 22, my + 12, 54, 54, "", "", "", "", "", "");
    h_icon.preset = Some("shop_basket".into());
    h_icon.anim = "bob".into();
    layers.push(h_icon);

    let mut h_title = mk_el("header_title", "text", mx + 86, my + 18, 170, 42, "Store", "", "", "", "#ffffff", ink);
    h_title.font_scale = 4;
    layers.push(h_title);

    // Currency display on header right: Coin icon + 633,637.2 tightly beside square '+' and 'X'
    let mut h_coin = mk_el("header_coin", "icon3d", mx + 624, my + 17, 42, 42, "", "", "", "", "", "");
    h_coin.preset = Some("cartoon_coin".into());
    h_coin.anim = "bob".into();
    layers.push(h_coin);

    let mut h_bal = mk_el("header_coins_txt", "text", mx + 670, my + 20, 178, 38, "633,637.2", "", "", "", "#ffffff", ink);
    h_bal.font_scale = 3;
    h_bal.align = "right".into();
    layers.push(h_bal);

    let mut btn_plus = mk_el("btn_add_coins", "button", mx + 860, my + 15, 48, 48, "+", "#4ce01e", "#169c0a", ink, "#101620", ink);
    btn_plus.radius_px = 8;
    btn_plus.stroke_px = 3;
    btn_plus.font_scale = 4;
    btn_plus.anim = "hover".into();
    layers.push(btn_plus);

    let mut btn_x = mk_el("btn_close", "button", mx + 916, my + 15, 48, 48, "X", "#f23042", "#a80e1e", ink, "#ffffff", ink);
    btn_x.radius_px = 8;
    btn_x.stroke_px = 3;
    btn_x.font_scale = 3;
    btn_x.anim = "hover".into();
    layers.push(btn_x);

    // White Crisp Inner Card Container
    let mut inner = mk_el("store_inner_grid", "panel", mx + 12, my + 74, mw - 24, mh - 86, "", "#f4f9ff", "#e8f2ff", ink, ink, ink);
    inner.radius_px = 10;
    inner.stroke_px = 3;
    layers.push(inner);

    // 3. 2x2 PRODUCT CARDS (Apple, Bananas, Cookie, Blueberries)
    let cards = [
        ("apple",       mx + 22,  my + 84,  "Apple",       "3412", "+500 HP", "#ff3488", "#d60c28", "food_apple"),
        ("bananas",     mx + 498, my + 84,  "Bananas",     "3412", "+500 HP", "#ffde24", "#eb7e0e", "food_bananas"),
        ("cookie",      mx + 22,  my + 224, "Cookie",      "3412", "+500 HP", "#f2a63b", "#ba5612", "food_cookie"),
        ("blueberries", mx + 498, my + 224, "Blueberries", "3412", "+500 HP", "#a43ef2", "#5810d4", "food_blueberries"),
    ];

    for (cid, cx, cy, title, price, stat, ctop, cbot, preset) in cards {
        let cw = 464;
        let ch = 132;
        let mut card = mk_el(&format!("card_{}", cid), "panel", cx, cy, cw, ch, "", ctop, cbot, ink, "#ffffff", ink);
        card.radius_px = 10;
        card.stroke_px = 4;
        card.pattern = "studs".into();
        layers.push(card);

        let mut ct = mk_el(&format!("title_{}", cid), "text", cx + 16, cy + 10, 260, 34, title, "", "", "", "#ffffff", ink);
        ct.font_scale = 3;
        layers.push(ct);

        let mut pcoin = mk_el(&format!("coin_{}", cid), "icon3d", cx + 16, cy + 48, 34, 34, "", "", "", "", "", "");
        pcoin.preset = Some("cartoon_coin".into());
        layers.push(pcoin);

        let mut ptxt = mk_el(&format!("price_{}", cid), "text", cx + 56, cy + 50, 140, 30, price, "", "", "", "#ffffff", ink);
        ptxt.font_scale = 3;
        layers.push(ptxt);

        let mut stxt = mk_el(&format!("stat_{}", cid), "text", cx + 16, cy + 92, 180, 28, stat, "", "", "", "#ffffff", ink);
        stxt.font_scale = 2;
        layers.push(stxt);

        let mut ic = mk_el(&format!("icon_{}", cid), "icon3d", cx + 306, cy + 4, 138, 80, "", "", "", "", "", "");
        ic.preset = Some(preset.into());
        ic.anim = "bob".into();
        layers.push(ic);

        let mut buy = mk_el(&format!("btn_buy_{}", cid), "button", cx + 258, cy + 80, 192, 42, "Buy", "#7cf026", "#22b80c", ink, "#101620", ink);
        buy.radius_px = 8;
        buy.stroke_px = 3;
        buy.font_scale = 3;
        buy.anim = "pulse".into();
        buy.shadow = true;
        layers.push(buy);
    }

    // 4. CATEGORY TABS BELOW MODAL: Food (Active Green) | Swords (Silver) | Boosts (Silver)
    let tab_y = my + mh + 12;
    for (id, lbl, x, top, bot, fg) in [
        ("tab_food",   "Food",   148, "#7cf026", "#24ba0e", "#101620"),
        ("tab_swords", "Swords", 482, "#c6d0dc", "#828e9e", "#101620"),
        ("tab_boosts", "Boosts", 816, "#c6d0dc", "#828e9e", "#101620"),
    ] {
        let mut t = mk_el(id, "button", x, tab_y, 316, 42, lbl, top, bot, ink, fg, ink);
        t.radius_px = 8;
        t.stroke_px = 3;
        t.font_scale = 3;
        t.anim = "hover".into();
        layers.push(t);
    }

    // 5. BOTTOM 6-SLOT HOTBAR (Slot 3 active neon-green, others silver, each with cartoon_sword + index badge)
    let hb_y = 556;
    let hb_start_x = 304;
    let slot_w = 96;
    let slot_gap = 18;
    for i in 1..=6 {
        let sx = hb_start_x + (i - 1) * (slot_w + slot_gap);
        let active = i == 3;
        let (top, bot) = if active { ("#7cf026", "#1eb80c") } else { ("#c8d2de", "#8692a2") };
        let mut sl = mk_el(&format!("hotbar_slot_{}", i), "panel", sx, hb_y, slot_w, 96, "", top, bot, ink, "#ffffff", ink);
        sl.radius_px = 10;
        sl.stroke_px = 4;
        sl.pattern = "studs".into();
        layers.push(sl);

        let mut num = mk_el(&format!("hotbar_num_{}", i), "text", sx + 8, hb_y + 4, 28, 26, &i.to_string(), "", "", "", "#ffffff", ink);
        num.font_scale = 2;
        layers.push(num);

        let mut sw = mk_el(&format!("hotbar_ic_{}", i), "icon3d", sx + 14, hb_y + 14, 72, 72, "", "", "", "", "", "");
        sw.preset = Some("cartoon_sword".into());
        layers.push(sw);
    }

    // 6. BOTTOM FULL-WIDTH XP BAR (56% ... lv. 29)
    let xp_y = 674;
    let mut xp_pct = mk_el("xp_pct_lbl", "text", 18, xp_y - 2, 78, 30, "56%", "", "", "", "#ffffff", ink);
    xp_pct.font_scale = 3;
    layers.push(xp_pct);

    let mut xp_bar = mk_el("xp_progress_bar", "bar", 102, xp_y + 2, 1066, 24, "", "#1a2232", "#0f172a", ink, "#ffffff", "#5ee61c");
    xp_bar.value = 0.56;
    xp_bar.radius_px = 12;
    xp_bar.stroke_px = 3;
    layers.push(xp_bar);

    let mut xp_lvl = mk_el("xp_lvl_lbl", "text", 1178, xp_y - 2, 86, 30, "lv. 29", "", "", "", "#ffffff", ink);
    xp_lvl.font_scale = 3;
    layers.push(xp_lvl);

    UiGridSpec {
        title: "Food Simulator Store".into(),
        cols: 2,
        cell_w: 224,
        cell_h: 132,
        gap: 10,
        padding: 16,
        theme: UiTheme::roblox_sim(),
        canvas_w: Some(1280),
        canvas_h: Some(720),
        header: None,
        tab_bar: None,
        footer: None,
        cards: Vec::new(),
        layers,
        format: None,
        layout_mode: "hud_fullscreen".into(),
        tokens: std::collections::HashMap::new(),
        components: std::collections::HashMap::new(),
    }
}
