// Built-in Figma-Style Game UI Templates (Armory Grid, Shop HUD, RPG Bag, Cyber Loadout, Boss HUD, Hero Card)

use super::types::{UiCardSpec, UiFooterSpec, UiGridSpec, UiHeaderSpec, UiLayer, UiTabBarSpec, UiTheme};

pub fn list_ui_templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("armory_18", "6x3 Pixel Armory Weapon Grid (18 voxel 3D weapons #33..#390, gold frame & chamfered blue cards)"),
        ("armory_shop_hud", "Complete Game Armory Screen (currency header + category tabs + 6x2 3D weapons + stat bars & EQUIP/UPGRADE)"),
        ("rpg_bag", "4x2 Fantasy RPG Inventory (header, gold counter, rarity-bordered 3D items & stats footer)"),
        ("sci_fi_armory", "4x2 Sci-Fi Cyber Loadout HUD (neon cyan frame, telemetry bars & live 3D weapons/mechs)"),
        ("boss_hud", "In-Game FPS/Action HUD Canvas (HP/Shield/Energy bars, wave badge & 4 hotbar 3D weapon slots)"),
        ("item_card_hero", "Single Hero Loot / Inspect Modal (giant 3D Ice Broadsword, MYTHIC badge, stat bars & CTA buttons)"),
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
            })
        }
        "item_card_hero" | "hero_card" => {
            let mut frame = mk_layer("card_bg", "panel", 24, 24, 472, 652, "", "#1468bd", "#07346d", "#ffd43b", "#ffffff", "#4cc0ff");
            frame.cut_px = 34;
            let mut rarity = mk_layer("rarity_pill", "badge", 48, 44, 232, 40, "MYTHIC #263", "#0ea5e9", "#0369a1", "#7dd3fc", "#ffffff", "#38f2ff");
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
            let btn_eq = mk_layer("btn_equip", "button", 48, 594, 204, 58, "EQUIP", "#22c55e", "#15803d", "#86efac", "#ffffff", "#14532d");
            let btn_up = mk_layer("btn_forge", "button", 268, 594, 204, 58, "UPGRADE", "#f59e0b", "#b45309", "#fde047", "#ffffff", "#78350f");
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
            })
        }
        _ => None,
    }
}
