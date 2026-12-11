// High-Craft Multi-Color Voxel Boss & Hero Presets using `vox_merge` + `vox_stamp`

pub fn get_dsl(key: &str) -> Option<&'static str> {
    match key {
        "royal_knight" => Some(r#"clear; env day
light key area @4.5,6.8,6.5 -> 0,1.65,0 c=#fff5e4 i=2.45 size=2.4
light fill area @-4.5,3.8,4.2 -> 0,1.55,0 c=#9ec4ff i=1.15 size=2.4
light rim spot @-3.5,5.0,-5.0 -> 0,1.85,0 c=#ffd599 i=1.8 angle=55
# Saturated Royal Navy Armor, Warm Burnished Gold, Deep Crimson Cape/Plume, Steel Blade, Recessed Cyan Visor
mat navy #12224d r=0.34 m=0.66
mat dark_steel #151c2c r=0.34 m=0.78
mat steel #b2c0d2 r=0.20 m=0.90
mat fuller #3d4a60 r=0.30 m=0.82
mat gold #d68e10 r=0.22 m=0.88
mat crimson #6e0b14 r=0.82 m=0.04
mat visor #3cf0ff r=0.08 m=0.05 e=#3cf0ff ei=2.8 bloom=0.36
# 1. Wide Heroic Armored Legs
pivot leg_l @0.32,0.92,0
rbox k_thigh_l 0.34,0.48,0.34,0.03,2 @0.02,-0.16,0.02 r=-8,0,-14 m=dark_steel parent=leg_l
rbox k_knee_l 0.38,0.17,0.38,0.02,2 @0.08,-0.40,0.06 r=0,0,-10 m=gold parent=leg_l
rbox k_shin_l 0.34,0.48,0.34,0.03,2 @0.14,-0.64,0.02 r=6,0,-12 m=navy parent=leg_l
rbox k_boot_l 0.40,0.20,0.48,0.03,2 @0.18,-0.86,0.08 m=dark_steel parent=leg_l
rbox k_bt_g_l 0.42,0.07,0.50,0.015,1 @0.18,-0.82,0.08 m=gold parent=leg_l
mirror_group leg_l leg_r x
# 2. Cuirass Torso + Gold Belt + Flared Tassets
rbox k_waist 0.68,0.22,0.44,0.03,2 @0,1.04,0 m=dark_steel
rbox k_belt 0.74,0.12,0.48,0.02,2 @0,1.10,0.02 m=gold
rbox k_torso 0.86,0.74,0.52,0.04,2 @0,1.52,0 m=navy
rbox k_trim_t 0.90,0.09,0.56,0.02,1 @0,1.88,0.01 m=gold
rbox k_trim_b 0.88,0.08,0.56,0.02,1 @0,1.18,0.01 m=gold
rbox k_skirt_l 0.32,0.38,0.46,0.02,2 @0.34,0.88,0.04 r=0,0,-14 m=navy
rbox k_skirt_gl 0.34,0.07,0.48,0.015,1 @0.34,0.70,0.04 r=0,0,-14 m=gold
mirror_obj k_skirt_l k_skirt_r x; mirror_obj k_skirt_gl k_skirt_gr x
# 3. Wide Dramatic Crimson Royal Cape (Flaring visibly behind both legs!)
rbox k_cape_c 1.24,1.62,0.16,0.03,2 @0,1.00,-0.46 r=14,0,0 m=crimson
rbox k_cape_l 0.54,1.52,0.16,0.03,2 @-0.58,0.92,-0.42 r=14,16,-10 m=crimson
rbox k_cape_r 0.54,1.52,0.16,0.03,2 @0.58,0.92,-0.42 r=14,-16,10 m=crimson
# 4. Heavy Pauldrons & Arms (Left holds Broadsword diagonally, Right carries Kite Shield)
pivot arm_r @0.62,1.76,0
rbox k_pdr_r 0.46,0.38,0.48,0.04,2 @0.06,0.08,0 r=0,0,-14 m=navy parent=arm_r
rbox k_pdr_gr 0.50,0.09,0.52,0.02,1 @0.08,-0.08,0 r=0,0,-14 m=gold parent=arm_r
rbox k_ua_r 0.28,0.44,0.28,0.03,2 @0.10,-0.22,0.08 r=-28,0,-14 m=dark_steel parent=arm_r
rbox k_fa_r 0.28,0.44,0.30,0.03,2 @0.14,-0.46,0.30 r=-58,0,-8 m=navy parent=arm_r
rbox k_ga_r 0.30,0.20,0.30,0.02,2 @0.16,-0.54,0.48 m=gold parent=arm_r
pivot arm_l @-0.62,1.76,0
rbox k_pdr_l 0.46,0.38,0.48,0.04,2 @-0.06,0.08,0 r=0,0,14 m=navy parent=arm_l
rbox k_pdr_gl 0.50,0.09,0.52,0.02,1 @-0.08,-0.08,0 r=0,0,14 m=gold parent=arm_l
rbox k_ua_l 0.28,0.44,0.28,0.03,2 @-0.16,-0.16,0.12 r=-42,0,22 m=dark_steel parent=arm_l
rbox k_fa_l 0.28,0.42,0.28,0.03,2 @-0.30,-0.22,0.38 r=-86,0,18 m=navy parent=arm_l
rbox k_ga_l 0.28,0.22,0.28,0.02,2 @-0.38,-0.20,0.52 m=gold parent=arm_l
# 5. Greathelm with Flush Recessed Cyan T-Visor, Slim Gold Trim & Deep Crimson Plume
rbox k_helm 0.56,0.60,0.56,0.05,2 @0,2.24,0.02 m=dark_steel
rbox k_helm_top 0.58,0.05,0.58,0.01,1 @0,2.52,0.02 m=gold
rbox k_helm_brow 0.58,0.05,0.58,0.01,1 @0,2.33,0.04 m=gold
rbox k_helm_jaw 0.58,0.06,0.58,0.01,1 @0,1.97,0.04 m=gold
rbox k_visor_h 0.34,0.09,0.06,0.01,1 @0,2.24,0.28 m=visor
rbox k_visor_v 0.10,0.22,0.06,0.01,1 @0,2.14,0.28 m=visor
spline k_plume "0,2.58,0.02,0.13|0,2.94,-0.16,0.16|0,2.78,-0.48,0.15|0,2.22,-0.64,0.11" 10 m=crimson
# 6. Unified Multi-Color Voxel Armor Body (True 4-Corner Voxel AO + Subtle Micro-Variation)
vox_merge knight_body k_* cell=0.052 ao=0.56 jitter=0.03 r=0.40 m=0.52
# 7. Axis-Aligned Voxel Broadsword (Clean Tapered Blade + Sturdy Grip), then Angled in Hand
rbox sw_pom 0.15,0.15,0.15,0.02,1 @0,-0.36,0 m=gold
rbox sw_gem 0.08,0.08,0.17,0.01,1 @0,-0.36,0 m=visor
rbox sw_grip 0.13,0.48,0.13,0.02,1 @0,-0.04,0 m=dark_steel
rbox sw_guard 0.62,0.10,0.14,0.02,2 @0,0.20,0 m=gold
rbox sw_blade 0.24,1.52,0.08,0.015,2 @0,0.98,0 m=steel
rbox sw_fuller 0.07,1.22,0.10,0.01,1 @0,0.90,0 m=fuller
cone sw_tip 0.15,0.34,4 @0,1.90,0 r=0,45,0 m=steel
vox_merge royal_sword sw_* cell=0.038 ao=0.42 jitter=0.02 r=0.22 m=0.86
set royal_sword @-0.54,2.08,0.44 r=14,-10,-40
# 8. Axis-Aligned Voxel Kite Shield + Crisp Asymmetric Rampant Golden Lion Stamp, then Angled!
rbox s_core 0.90,1.16,0.13,0.03,2 @0,0.10,0 m=navy
rbox s_tip 0.58,0.46,0.13,0.03,2 @0,-0.52,0 r=0,0,45 m=navy
rbox s_rim_t 0.94,0.06,0.15,0.01,1 @0,0.68,0 m=gold
rbox s_rim_l 0.06,1.16,0.15,0.01,1 @-0.45,0.10,0 m=gold
rbox s_rim_r 0.06,1.16,0.15,0.01,1 @0.45,0.10,0 m=gold
rbox s_rim_bl 0.06,0.62,0.15,0.01,1 @-0.22,-0.60,0 r=0,0,42 m=gold
rbox s_rim_br 0.06,0.62,0.15,0.01,1 @0.22,-0.60,0 r=0,0,-42 m=gold
vox_merge royal_shield s_* cell=0.036 ao=0.46 jitter=0.02 r=0.32 m=0.62
vox_stamp royal_shield front "G=#eab01e,C=#4ef4ff" "................|.....GGG........|....GGGGG.......|...GG.GGG..G....|..GG..GGGG.GG...|..G...GGGG..G...|.....GGCCGGG....|....GGGCCGG.....|...GG..GGGG.....|..GG...GGG.GG...|......GGG...GG..|.....GGG....GG..|....GG.......G..|................" pad=0.11
set royal_shield @0.66,1.14,0.64 r=-6,-18,4
# 9. Front Chestplate Rampant Golden Lion Crest!
rbox ch_core 0.68,0.58,0.09,0.02,1 @0,1.52,0.28 m=navy
vox_merge chest_crest ch_core cell=0.036 ao=0.44 jitter=0.02 r=0.34 m=0.60
vox_stamp chest_crest front "G=#eab01e,C=#4ef4ff" "............|...GGG......|..GGGGG.G...|..G.GGG..G..|....GGCCG...|...GGGGGG...|..GG..GGG...|.....GG.GG..|....GG...G..|............" pad=0.09
ground all
cam @3.2,2.15,5.9 -> 0.0,1.52,0.05 fov=40"#),
        _ => None,
    }
}
