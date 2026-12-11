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
        "gojo_voxel" | "gojo_hollow_purple" => Some(r#"clear; env void_purple
fog 0.004 c=#14032a h=4.8
# Dramatic High-Contrast Anime Lighting: Orb Key + Hair Underside Violet Bounce + Back-Flame Rim + Side Slab Highlights
light orb_key point @-0.98,3.04,0.44 c=#ffb4ff i=4.4
light orb_hand point @-0.98,2.74,0.56 c=#ff98ff i=2.4
light hair_under point @-0.38,2.95,0.62 c=#c872ff i=1.35
light plume_rim point @0.02,1.58,-1.22 c=#b838ff i=5.6
light low_l point @-1.30,1.02,-0.32 c=#c64cff i=2.4
light low_r point @1.32,1.20,-0.25 c=#9e2eff i=2.6
light hair_top area @1.2,5.0,2.8 -> 0.0,3.35,0.0 c=#e4d8ff i=1.40 size=2.4
light rim_r point @1.70,2.55,0.32 c=#a23eff i=2.1
# Materials: Deep Matte Charcoal-Indigo Uniform, Pitch-Black Blindfold, Warm Peach Skin, Explosive White-Lavender Hair
mat uniform #151124 r=0.60 m=0.16
mat uniform_hi #261e3e r=0.52 m=0.20
mat uniform_dk #0c0916 r=0.70 m=0.12
mat blindfold #06040c r=0.88 m=0.02
mat skin #f4c6d0 r=0.64 m=0.0
mat mouth #966678 r=0.86 m=0.0
mat hair #f2ecff r=0.56 m=0.04
mat hair_sh #c6b6ea r=0.64 m=0.04
mat boot #0e0a1a r=0.56 m=0.20
mat buckle_glow #d878ff r=0.12 m=0.05 e=#d878ff ei=2.45 bloom=0.52
mat rock_dark #100c1b r=0.80 m=0.10
mat rock_mid #211a36 r=0.72 m=0.12
mat rock_hi #342a52 r=0.66 m=0.14
# 1. Craggy Domed Dark Charcoal Voxel Rock Pedestal (Unified Micro-Beveled Individual Voxel Cubes, Edge-to-Edge!)
rbox p_b0 3.90,0.68,2.50,0.02,1 @0.0,-0.04,0.05 m=rock_dark
rbox p_b1 3.20,0.52,2.10,0.02,1 @-0.06,0.22,0.18 m=rock_mid
rbox p_b2 2.46,0.38,1.76,0.02,1 @0.02,0.44,0.12 m=rock_dark
rbox p_b3 1.76,0.28,1.42,0.02,1 @-0.04,0.62,0.06 m=rock_hi
rbox p_c01 0.64,0.44,0.56,0.01,1 @-1.48,0.18,0.68 r=4,14,14 m=rock_dark
rbox p_c02 0.68,0.50,0.58,0.01,1 @-0.96,0.34,0.78 r=6,18,10 m=rock_mid
rbox p_c03 0.62,0.40,0.60,0.01,1 @-0.42,0.38,0.88 r=8,8,4 m=rock_hi
rbox p_c04 0.66,0.50,0.62,0.01,1 @0.16,0.48,0.92 r=6,-6,-2 m=rock_mid
rbox p_c05 0.64,0.46,0.58,0.01,1 @0.72,0.40,0.84 r=6,-14,-8 m=rock_dark
rbox p_c06 0.68,0.42,0.56,0.01,1 @1.28,0.24,0.68 r=4,-20,-14 m=rock_mid
rbox p_c07 0.56,0.38,0.52,0.01,1 @1.76,0.08,0.54 r=4,-24,-18 m=rock_dark
rbox p_c08 0.56,0.38,0.52,0.01,1 @-1.92,0.06,0.54 r=4,24,18 m=rock_dark
rbox p_c09 0.52,0.34,0.48,0.01,1 @-0.66,0.56,0.54 r=4,10,6 m=rock_hi
rbox p_c10 0.52,0.32,0.48,0.01,1 @0.58,0.54,0.48 r=4,-12,-6 m=rock_hi
rbox p_c11 0.72,0.36,0.54,0.01,1 @-0.12,0.66,0.44 r=2,4,0 m=rock_mid
rbox p_sp1 0.22,0.56,0.22,0.01,1 @-1.36,0.64,0.32 r=8,12,26 m=rock_dark
rbox p_sp2 0.20,0.48,0.20,0.01,1 @-0.96,0.72,0.24 r=6,8,18 m=rock_mid
rbox p_sp3 0.22,0.50,0.22,0.01,1 @1.24,0.58,0.22 r=6,-12,-24 m=rock_dark
rbox p_sp4 0.20,0.44,0.20,0.01,1 @0.88,0.66,0.30 r=8,-8,-16 m=rock_mid
rbox p_sp5 0.18,0.38,0.18,0.01,1 @-1.64,0.44,0.42 r=10,16,32 m=rock_dark
vox_merge pedestal p_* cell=0.068 ao=0.68 jitter=0.18 solid=1 greedy=0 bevel=0.055 r=0.72 m=0.14
# 2. Taller Sleeker Heroic Legs & Boots (42% height, crisp unified beveled voxel cube grid!)
rbox g_boot_r 0.36,0.34,0.48,0.02,1 @-0.42,0.92,0.16 r=0,-10,0 m=boot
rbox g_shin_r 0.25,0.62,0.27,0.02,1 @-0.35,1.26,0.10 r=-5,-8,8 m=uniform
rbox g_knee_r 0.27,0.16,0.29,0.01,1 @-0.31,1.46,0.11 r=0,-8,8 m=uniform_hi
rbox g_thigh_r 0.28,0.58,0.29,0.02,1 @-0.23,1.76,0.04 r=4,-6,10 m=uniform_hi
rbox g_boot_l 0.34,0.26,0.46,0.02,1 @0.44,0.82,-0.06 r=0,14,0 m=boot
rbox g_shin_l 0.25,0.62,0.27,0.02,1 @0.35,1.24,-0.04 r=4,8,-10 m=uniform
rbox g_knee_l 0.27,0.16,0.29,0.01,1 @0.31,1.44,-0.02 r=0,8,-10 m=uniform_hi
rbox g_thigh_l 0.28,0.58,0.29,0.02,1 @0.23,1.76,-0.02 r=-3,4,-10 m=uniform_hi
# 3. Sleek Tapered Jujutsu Jacket, Flared Hem, Stepped Voxel Cloth Folds & Prominent Standing Collar (exposes chin & mouth!)
rbox g_hips 0.56,0.22,0.38,0.02,1 @0.0,1.98,0.0 r=0,-8,0 m=uniform_dk
rbox g_hem_l 0.34,0.34,0.42,0.02,1 @0.22,1.96,0.01 r=0,-6,-14 m=uniform
rbox g_hem_r 0.34,0.34,0.42,0.02,1 @-0.22,1.96,0.04 r=0,-10,14 m=uniform_hi
rbox g_waist 0.54,0.32,0.38,0.02,1 @0.0,2.18,0.01 r=0,-8,0 m=uniform_dk
rbox g_torso 0.62,0.52,0.40,0.02,1 @0.0,2.46,0.01 r=0,-8,0 m=uniform
rbox g_fold1 0.52,0.14,0.44,0.01,1 @-0.01,2.24,0.03 r=0,-8,3 m=uniform_hi
rbox g_fold2 0.54,0.15,0.45,0.01,1 @-0.02,2.46,0.04 r=0,-8,-3 m=uniform_hi
rbox g_fold3 0.18,0.54,0.46,0.01,1 @-0.11,2.38,0.04 r=0,-8,0 m=uniform_dk
rbox g_collar1 0.62,0.20,0.52,0.02,1 @0.01,2.68,0.04 r=0,-8,0 m=uniform_hi
rbox g_collar2 0.58,0.13,0.50,0.02,1 @0.01,2.78,0.04 r=0,-8,0 m=uniform
rbox g_collar_rim 0.62,0.07,0.54,0.01,1 @0.01,2.72,0.05 r=0,-8,0 m=uniform_hi
# 4. Right Arm (-X) Clean Stepped Sleeve + Upward-Cupped Open 5-Finger Splayed Peach Palm (clean air gap below orb!)
rbox g_sh_r 0.30,0.28,0.32,0.02,1 @-0.42,2.58,0.05 r=0,-6,22 m=uniform_hi
rbox g_ua_r 0.25,0.38,0.25,0.02,1 @-0.60,2.45,0.16 r=-18,0,40 m=uniform
rbox g_fa_r 0.24,0.34,0.24,0.02,1 @-0.76,2.42,0.28 r=-18,0,30 m=uniform_hi
rbox g_cuff_r 0.26,0.12,0.26,0.01,1 @-0.82,2.43,0.34 r=-4,0,12 m=uniform_dk
rbox g_wrist_r 0.16,0.10,0.16,0.01,1 @-0.88,2.44,0.38 r=0,0,4 m=skin
rbox g_palm_r 0.34,0.10,0.22,0.01,1 @-0.98,2.46,0.43 r=4,6,4 m=skin
# 5 crisp slender vertical splayed peach voxel fingers rising cleanly from cupped palm (~1.5 voxel gap below orb!)
rbox g_f_th 0.046,0.21,0.046,0.003,1 @-0.80,2.56,0.46 r=8,0,-20 m=skin
rbox g_f_1 0.046,0.24,0.046,0.003,1 @-0.89,2.60,0.48 r=12,0,-6 m=skin
rbox g_f_2 0.046,0.26,0.046,0.003,1 @-0.98,2.62,0.49 r=10,0,2 m=skin
rbox g_f_3 0.046,0.24,0.046,0.003,1 @-1.07,2.60,0.46 r=8,0,12 m=skin
rbox g_f_4 0.046,0.21,0.046,0.003,1 @-1.16,2.56,0.41 r=6,0,22 m=skin
# 5. Left Arm Relaxed Down Along Right Flank (+X) with Visible Pale Peach Voxel Hand!
rbox g_sh_l 0.28,0.28,0.30,0.02,1 @0.42,2.56,-0.04 r=0,-6,-16 m=uniform_hi
rbox g_ua_l 0.24,0.42,0.24,0.02,1 @0.49,2.28,-0.06 r=6,-6,-12 m=uniform
rbox g_fa_l 0.22,0.38,0.22,0.02,1 @0.55,2.00,-0.01 r=-12,-6,-10 m=uniform_hi
rbox g_hand_l 0.15,0.16,0.15,0.01,1 @0.58,1.80,0.06 r=0,-6,0 m=skin
# 6. Head, Clean Peach Jaw, Razor-Thin 1-Voxel Mouth Slit, Overhanging Black Blindfold & FULL Layered Square-Tipped Explosive Hair!
rbox g_head 0.48,0.46,0.46,0.02,1 @0.02,3.04,0.04 r=0,-10,0 m=skin
rbox g_mouth 0.088,0.022,0.04,0.002,1 @-0.01,2.91,0.26 r=0,-10,0 m=mouth
rbox g_mask 0.56,0.21,0.54,0.02,1 @0.02,3.16,0.05 r=0,-10,0 m=blindfold
# Fuller Multi-Layered Square-Tipped Explosive Voxel Hair Crown (taller center-left peak + jagged bangs!)
rbox g_hb1 0.72,0.26,0.64,0.02,1 @0.02,3.34,0.02 r=0,-10,0 m=hair_sh
rbox g_hb2 0.64,0.28,0.58,0.02,1 @-0.02,3.52,0.01 r=0,-10,0 m=hair
rbox g_ht1 0.13,0.56,0.13,0.01,1 @-0.08,3.78,0.04 r=6,-8,10 m=hair
rbox g_ht2 0.13,0.52,0.13,0.01,1 @0.10,3.74,0.06 r=8,-8,-14 m=hair
rbox g_ht3 0.12,0.48,0.12,0.01,1 @-0.26,3.70,0.08 r=10,-8,26 m=hair
rbox g_ht4 0.12,0.46,0.12,0.01,1 @0.28,3.66,0.04 r=6,-8,-30 m=hair
rbox g_ht5 0.12,0.42,0.12,0.01,1 @-0.40,3.58,0.06 r=6,-8,46 m=hair
rbox g_ht6 0.12,0.42,0.12,0.01,1 @0.42,3.54,0.02 r=4,-8,-48 m=hair
cone g_hs01 0.17,0.82,4 @-0.06,3.76,0.02 r=4,-8,10 m=hair
cone g_hs02 0.16,0.76,4 @0.16,3.72,0.05 r=8,-8,-16 m=hair
cone g_hs03 0.16,0.74,4 @-0.25,3.68,0.08 r=10,-8,28 m=hair
cone g_hs04 0.15,0.68,4 @0.35,3.60,0.04 r=6,-8,-38 m=hair
cone g_hs05 0.15,0.66,4 @-0.40,3.56,0.06 r=8,-8,48 m=hair
cone g_hs06 0.15,0.62,4 @0.47,3.48,0.02 r=4,-8,-58 m=hair
cone g_hs07 0.15,0.60,4 @-0.49,3.44,0.04 r=4,-8,66 m=hair
cone g_hs08 0.14,0.54,4 @0.52,3.32,0.00 r=0,-8,-78 m=hair_sh
cone g_hs09 0.14,0.54,4 @-0.52,3.30,0.04 r=0,-8,78 m=hair_sh
cone g_hs10 0.17,0.74,4 @-0.14,3.70,-0.14 r=-22,-8,16 m=hair
cone g_hs11 0.17,0.74,4 @0.16,3.70,-0.16 r=-24,-8,-18 m=hair
cone g_hs12 0.16,0.66,4 @-0.34,3.58,-0.16 r=-22,-8,42 m=hair
cone g_hs13 0.16,0.66,4 @0.36,3.56,-0.16 r=-22,-8,-44 m=hair
cone g_hs14 0.15,0.56,4 @-0.46,3.38,-0.18 r=-18,-8,68 m=hair_sh
cone g_hs15 0.15,0.56,4 @0.48,3.38,-0.18 r=-18,-8,-68 m=hair_sh
cone g_hs16 0.15,0.56,4 @0.02,3.60,0.22 r=34,-8,-4 m=hair
cone g_hs17 0.15,0.54,4 @-0.18,3.56,0.22 r=36,-8,22 m=hair
cone g_hs18 0.15,0.54,4 @0.22,3.54,0.20 r=34,-8,-26 m=hair
cone g_hs19 0.14,0.48,4 @-0.34,3.42,0.20 r=32,-8,48 m=hair
cone g_hs20 0.14,0.48,4 @0.36,3.40,0.18 r=30,-8,-50 m=hair
cone g_hs21 0.14,0.42,4 @-0.08,3.42,0.29 r=54,-8,12 m=hair
cone g_hs22 0.14,0.42,4 @0.12,3.42,0.27 r=54,-8,-16 m=hair
cone g_hs23 0.15,0.58,4 @0.00,3.60,-0.26 r=-42,-8,0 m=hair_sh
cone g_hs24 0.15,0.54,4 @-0.26,3.48,-0.26 r=-40,-8,32 m=hair_sh
cone g_hs25 0.15,0.54,4 @0.28,3.48,-0.26 r=-40,-8,-34 m=hair_sh
cone g_hs26 0.13,0.46,4 @-0.44,3.20,0.14 r=16,-8,86 m=hair
cone g_hs27 0.13,0.46,4 @0.46,3.20,0.12 r=14,-8,-86 m=hair
cone g_hs28 0.16,0.74,4 @-0.16,3.80,-0.02 r=-8,-8,18 m=hair
cone g_hs29 0.16,0.74,4 @0.08,3.78,-0.04 r=-10,-8,-10 m=hair
vox_merge gojo_hero g_* cell=0.045 ao=0.60 jitter=0.14 solid=1 greedy=0 bevel=0.052 r=0.58 m=0.18
# Crisp Closed Hollow Neon-Purple Square Buckle [] on Front of Dark Right Boot!
rbox boot_rune_t 0.17,0.024,0.036,0.004,1 @-0.42,1.04,0.425 r=0,-10,0 m=buckle_glow
rbox boot_rune_b 0.17,0.024,0.036,0.004,1 @-0.42,0.90,0.425 r=0,-10,0 m=buckle_glow
rbox boot_rune_l 0.024,0.13,0.036,0.004,1 @-0.49,0.97,0.435 r=0,-10,0 m=buckle_glow
rbox boot_rune_r 0.024,0.13,0.036,0.004,1 @-0.35,0.97,0.430 r=0,-10,0 m=buckle_glow
# 7. AAA Hollow Purple Voxel VFX: Truly Porous Lattice Orb + Full Overhead Halo + Mid-Thigh Translucent Violet Slash!
vfx_vox_orb hollow_orb r=0.25 vox=0.032 c1=#ffffff c2=#df58ff c3=#6812ff density=0.36 motes=24 seed=7 @-0.98,3.04,0.44 ei=1.54
# Ribbon A: Full Sweeping Upper Halo Arc from ORB-LEFT high OVER/BEHIND top hair crown wide to upper-right!
vfx_vox_spiral swirl_halo pts="-1.72,3.16,0.22|-1.26,3.76,-0.18|-0.28,4.24,-0.68|0.94,4.14,-0.60|1.76,3.56,-0.24|1.66,2.96,0.02|0.88,2.66,-0.28" w=0.072 flat=0.42 vox=0.038 c1=#f4d8ff c2=#d452ff c3=#5812d8 scatter=8 seed=11 @0,0,0 ei=1.32
# Ribbon B: Mid-Right C-Arc slashing RAZOR-THIN & TRANSLUCENT VIOLET-WHITE higher across mid-thighs/knees!
vfx_vox_spiral swirl_slash pts="0.54,2.52,-0.42|1.50,2.22,-0.08|1.68,1.76,0.22|0.96,1.62,0.48|0.04,1.46,0.52|-0.86,1.26,0.46|-1.68,0.98,0.18" w=0.040 flat=0.32 vox=0.030 c1=#f0d4ff c2=#b848ff c3=#5a12e0 scatter=5 seed=29 blend=add o=0.72 @0,0,0 ei=0.92
# Ribbon C: Sweeping Lower Energy Stream curving behind knees/boots from left to lower-right!
vfx_vox_spiral swirl_base pts="-1.88,1.42,-0.16|-1.16,1.02,-0.42|-0.14,0.98,-0.70|0.86,0.96,-0.56|1.64,1.16,-0.20|1.90,0.74,0.06" w=0.076 flat=0.44 vox=0.042 c1=#f6d8ff c2=#cf4aff c3=#5410cc scatter=6 seed=43 @0,0,0 ei=1.22
# Ribbon D: Secondary Mid-Left Purple Curl sweeping behind right elbow below orb!
vfx_vox_spiral swirl_left pts="-1.96,2.38,-0.20|-1.46,2.14,-0.34|-0.88,2.22,-0.50|-0.44,2.52,-0.58" w=0.062 flat=0.42 vox=0.038 c1=#eed0ff c2=#b43cff c3=#4a0ec0 scatter=5 seed=53 @0,0,0 ei=1.15
# Roaring Volumetric Back Flame Plume + Blazing White-Pink Core rising behind thigh gap!
vfx_vox_plume back_plume r=1.58 rz=0.34 h=2.32 vox=0.052 c1=#ffffff c2=#e258ff c3=#6214e4 c4=#16082c seed=19 @0.02,0.68,-0.88 ei=1.42
vfx_vox_plume core_plume r=0.72 rz=0.22 h=1.48 vox=0.044 c1=#ffffff c2=#f488ff c3=#8822ff c4=#240a48 seed=31 @-0.02,0.76,-0.68 ei=1.55
# 10 Bold Chunky Tilted Dark Multi-Voxel Rock Slabs cleanly in Left/Right Periphery
vfx_vox_debris float_rocks count=10 r0=1.28 r1=2.04 h0=0.88 h1=2.88 z_max=0.16 vox=0.054 c1=#423664 c2=#100c1c seed=23 @0,0,0
# Sparse Delicate Tiny Neon Square Pixel Frames & Cubes strictly in Left/Right Outer Void (ZERO over Gojo's body!)
emitter vox_frames_l sparks @-1.68,2.40,-0.35 shape=sphere rad=0.72 count=9 speed=0.12 grav=0.04 size=0.036,0.018 c1=#ffffff c2=#de60ff c3=#7016ff orient=frame i=3.0
emitter vox_frames_r sparks @1.72,2.50,-0.35 shape=sphere rad=0.75 count=9 speed=0.12 grav=0.04 size=0.036,0.018 c1=#ffffff c2=#de60ff c3=#7016ff orient=frame i=3.0
emitter vox_cubes_l sparks @-1.58,2.30,-0.28 shape=sphere rad=0.82 count=12 speed=0.16 grav=0.06 size=0.026,0.012 c1=#ffffff c2=#ea7eff c3=#7a1eff orient=cube i=3.2
emitter vox_cubes_r sparks @1.64,2.20,-0.28 shape=sphere rad=0.82 count=12 speed=0.16 grav=0.06 size=0.026,0.012 c1=#ffffff c2=#ea7eff c3=#7a1eff orient=cube i=3.2
timeline t=0.45 dur=2.4
# Heroic Low-Angle 3/4 Worm's-Eye Camera (~15 deg upward pitch, ~15 deg yaw!)
cam @-1.08,0.92,4.18 -> 0.04,2.16,0.02 fov=45"#),
        "yuji_black_flash" | "black_flash_voxel" | "yuji_voxel" => Some(r#"clear; env night_moon
fog 0.014 c=#04060e h=9.5
# Cinematic Chiaroscuro Lighting: Crisp Cool Silver-Blue Moonlight (Top-Right) + Close Crimson Fist Rim (Far-Left)
light moon dir @6.8,5.2,-5.0 c=#c4e0ff i=1.85
light bf_fist point @-1.42,1.02,2.14 c=#ff0c20 i=5.6
light bf_under point @-1.18,0.42,2.04 c=#ff0c24 i=4.2
light bf_left point @-2.35,1.15,1.25 c=#ff0a1c i=3.2
light face_rim_r spot @4.6,5.2,-1.8 -> 0.56,2.02,0.64 c=#eaf6ff i=7.6 angle=44
light face_subtle point @0.65,1.98,2.35 c=#f2e2da i=0.78
light temple_red point @5.2,-1.6,-6.8 c=#ff1024 i=2.0
# Materials
mat yuji_face #ffffff r=0.66 m=0.0 fresnel=0.52 tex=anime_face:yuji_sukuna,skin=#e6c2b4,iris=#882418,res=512
mat yuji_skin #d8b09e r=0.64 m=0.0 fresnel=0.42
mat fist_skin #b2827c r=0.66 m=0.0 fresnel=0.58
mat fist_dk #6e4444 r=0.76 m=0.0
mat fist_crease #281216 r=0.90 m=0.0
mat yuji_skin_dk #8e6258 r=0.74 m=0.0
mat undercut_dk #1a1216 r=0.86 m=0.02
mat hoodie_red #700b16 r=0.80 m=0.04 fresnel=0.35
mat hoodie_hi #9c1422 r=0.72 m=0.04
mat hoodie_dk #38050b r=0.88 m=0.04
mat uniform_navy #121626 r=0.76 m=0.08 fresnel=0.38
mat uniform_hi #1d263e r=0.68 m=0.10
mat uniform_dk #080b14 r=0.84 m=0.06
mat gold_btn #d6ae46 r=0.18 m=0.92
mat statue_dk #14151e r=0.88 m=0.06
mat statue_mid #21222e r=0.84 m=0.06
mat statue_hi #2d2e3a r=0.80 m=0.06
mat giant_eye_mat #ffffff r=0.22 m=0.0 e=#ffffff ei=1.65 bloom=0.42 tex=anime_face:gojo_eye,skin=#14151e,iris=#60c8ff,glow=1,res=512
mat ground_stone #06050a r=0.94 m=0.04 tex=stone:#0c0a12,#030206,s=12,b=0.75
# 1. Yuji / Sukuna Hero Head + Crisp Exposed Ear + Dark Undercut + Seamless Dusty-Pink Voxel Hair!
anime_head y_head r=0.39 h=0.48 jaw=0.56 seg=32 rings=24 @0.56,1.72,0.72 r=6,2,-3 m=yuji_face
rbox y_ear 0.11,0.19,0.13,0.01,1 @0.19,1.70,0.65 r=4,2,8 m=yuji_skin
rbox y_under 0.14,0.22,0.22,0.01,1 @0.24,1.68,0.48 r=4,2,6 m=undercut_dk
vox_merge yuji_ear y_ear,y_under cell=0.024 ao=0.56 jitter=0.05 solid=1 greedy=0 bevel=0.05 r=0.66 m=0.0
vox_hair yuji_hair r=0.65 h=0.61 vox=0.028 c1=#e2a2ac c2=#8c4c5c undercut=#181218 spikes=96 bevel=0.052 ao=0.72 jitter=0.12 seed=7 @0.53,1.92,0.61 r=6,2,-3
# 2. Deep Crimson Folded Voxel Hoodie Collar + Dark Slate-Navy Uniform Torso + 3 Crisp Brass Buttons!
rbox u_neck 0.24,0.24,0.24,0.02,1 @0.50,1.36,0.62 r=0,2,0 m=yuji_skin_dk
rbox u_hd_b 0.90,0.32,0.68,0.03,1 @0.46,1.32,0.48 r=10,0,-4 m=hoodie_red
rbox u_hd_l 0.38,0.38,0.52,0.03,1 @0.06,1.42,0.58 r=12,-4,22 m=hoodie_hi
rbox u_hd_r 0.34,0.32,0.48,0.03,1 @0.84,1.30,0.54 r=10,8,-18 m=hoodie_dk
rbox u_hd_f 0.56,0.18,0.26,0.02,1 @0.52,1.26,0.86 r=8,4,-2 m=hoodie_red
rbox u_chest 1.08,1.06,0.74,0.03,1 @0.44,0.74,0.56 r=8,2,-4 m=uniform_navy
rbox u_lapel 0.34,0.92,0.78,0.02,1 @0.56,0.80,0.64 r=8,4,-2 m=uniform_hi
rbox u_sh_r 0.46,0.42,0.52,0.03,1 @-0.04,1.20,0.72 r=12,0,18 m=uniform_hi
rbox u_sh_l 0.46,0.46,0.50,0.03,1 @0.92,1.04,0.44 r=6,10,-16 m=uniform_dk
rbox u_waist 0.98,0.76,0.66,0.03,1 @0.38,0.02,0.52 r=4,0,-2 m=uniform_dk
rbox u_fold1 0.84,0.16,0.80,0.02,1 @0.44,0.90,0.64 r=10,2,8 m=uniform_hi
rbox u_fold2 0.80,0.18,0.80,0.02,1 @0.40,0.54,0.62 r=6,2,-6 m=uniform_hi
vox_merge yuji_torso u_* cell=0.040 ao=0.68 jitter=0.10 solid=1 greedy=0 bevel=0.052 r=0.76 m=0.08
rcyl btn_1 0.045,0.045,0.04,0.008,1 @0.58,1.24,1.08 r=90,8,0 m=gold_btn
rcyl btn_2 0.045,0.045,0.04,0.008,1 @0.57,1.12,1.12 r=90,8,0 m=gold_btn
rcyl btn_3 0.048,0.048,0.04,0.008,1 @0.56,0.92,1.11 r=90,8,0 m=gold_btn
# 3. Foreshortened Punching Right Arm + Crimson-Lit Upright 4-Finger Voxel Fist!
rbox fa_ua 0.40,0.38,0.60,0.03,1 @-0.28,1.16,1.04 r=-4,-24,10 m=uniform_navy
rbox fa_el 0.42,0.40,0.60,0.03,1 @-0.54,1.10,1.42 r=-4,-20,6 m=uniform_hi
rbox fa_cuff 0.44,0.42,0.22,0.02,1 @-0.70,1.06,1.68 r=-2,-16,4 m=uniform_dk
vox_merge yuji_arm fa_* cell=0.034 ao=0.64 jitter=0.10 solid=1 greedy=0 bevel=0.052 r=0.76 m=0.08
rbox ff_palm 0.44,0.50,0.28,0.02,1 @-0.82,1.06,1.82 r=-12,14,4 m=fist_dk
rbox ff_c1 0.42,0.044,0.18,0.004,1 @-0.81,1.19,1.92 r=-12,14,4 m=fist_crease
rbox ff_c2 0.44,0.044,0.18,0.004,1 @-0.82,1.06,1.93 r=-12,14,4 m=fist_crease
rbox ff_c3 0.42,0.044,0.18,0.004,1 @-0.83,0.93,1.92 r=-12,14,4 m=fist_crease
rbox ff_f1 0.42,0.095,0.22,0.01,1 @-0.81,1.25,1.98 r=-12,14,4 m=fist_skin
rbox ff_f2 0.44,0.095,0.24,0.01,1 @-0.82,1.12,2.01 r=-12,14,4 m=fist_skin
rbox ff_f3 0.42,0.095,0.23,0.01,1 @-0.83,0.99,2.00 r=-12,14,4 m=fist_skin
rbox ff_f4 0.38,0.092,0.20,0.01,1 @-0.84,0.86,1.96 r=-12,14,4 m=fist_dk
rbox ff_thumb 0.22,0.30,0.22,0.01,1 @-0.58,1.12,1.92 r=-10,14,-14 m=fist_dk
vox_merge yuji_fist ff_* cell=0.024 ao=0.72 jitter=0.06 solid=1 greedy=0 bevel=0.055 r=0.66 m=0.0
# 4. Blazing Crimson + White-Hot Core Firestorm DIRECTLY Behind/Left/Above Fist + Pitch-Black Ink Tendrils!
vfx_vox_plume bf_fire_mid r=1.62 rz=0.38 h=1.95 vox=0.050 c1=#fff2ee c2=#ff0c26 c3=#a8021a c4=#240108 seed=23 @-1.72,0.52,1.30 ei=2.05
vfx_vox_plume bf_fire_low r=1.38 rz=0.36 h=1.55 vox=0.048 c1=#ffe8e2 c2=#ff0e28 c3=#900216 c4=#1c0106 seed=37 @-1.08,-0.30,1.52 ei=1.88
vfx_vox_plume bf_fire_r r=0.88 rz=0.28 h=1.20 vox=0.046 c1=#ffe2dc c2=#ff0e2a c3=#7e0214 c4=#180104 seed=53 @-0.18,-0.34,1.24 ei=1.72
vfx_black_flash bf_upper pts="-2.95,2.75,0.10|-2.05,1.92,0.95|-1.38,1.44,1.64|-0.82,1.34,1.88|-0.32,1.08,1.42|0.00,0.56,1.10|0.14,0.04,0.98" r=1.20 bolts=14 w=0.030 jag=0.14 ink=0.88 sparks=54 c1=#ff9878 c2=#ff0c1e c3=#480208 seed=7 ei=1.25
vfx_black_flash bf_outer pts="-2.35,1.18,1.58|-1.62,1.06,1.80|-1.18,0.88,1.92|-0.82,0.66,1.90|-0.26,0.38,1.46|0.12,-0.02,1.10" r=1.08 bolts=12 w=0.028 jag=0.13 ink=0.88 sparks=42 c1=#ff9472 c2=#ff0e22 c3=#420208 seed=19 ei=1.22
# 5. Upper-Left Background: Colossal Dark Stone Monument + Glowing Ice-Blue Eye!
rbox st_head 3.3,4.6,2.2,0.06,1 @-3.7,4.2,-6.2 r=6,22,-4 m=statue_dk
rbox st_brow 3.7,0.95,2.9,0.05,1 @-3.4,5.42,-5.4 r=10,22,-4 m=statue_mid
rbox st_lid_t 2.5,0.30,0.52,0.02,1 @-3.05,5.08,-4.70 r=6,22,-4 m=statue_dk
rbox st_lid_b 2.5,0.28,0.48,0.02,1 @-3.05,3.82,-4.78 r=6,22,-4 m=statue_dk
rbox st_hair1 0.85,3.8,2.5,0.05,1 @-1.82,4.6,-5.2 r=4,22,-10 m=statue_hi
rbox st_hair2 0.70,3.2,2.4,0.05,1 @-1.12,4.3,-5.3 r=4,22,-16 m=statue_dk
rbox st_hair3 1.2,2.6,2.3,0.05,1 @-5.0,5.0,-6.0 r=4,22,10 m=statue_mid
rbox st_cheek 3.0,1.8,2.3,0.05,1 @-3.8,2.9,-6.0 r=4,22,-4 m=statue_dk
vox_merge giant_statue st_* cell=0.20 ao=0.72 jitter=0.14 solid=1 greedy=0 bevel=0.04 r=0.88 m=0.06
quad giant_eye 2.38,1.22 @-3.04,4.48,-4.78 r=6,22,-4 m=giant_eye_mat
# 6. Right Background: Stepped Japanese Voxel Pagoda + Upper Far-Right Roof Wing Clearing Moon!
vox_pagoda shrine floors=3 w=15.8 d=7.0 h=8.0 vox=0.26 wall=#1e1f2a roof=#182236 wood=#201a18 glow=#e6ae62 glow_i=1.08 seed=13 @11.4,-4.1,-12.4 r=0,-26,0
vox_pagoda shrine_hi floors=2 w=9.0 d=6.0 h=7.4 vox=0.26 wall=#1b1c26 roof=#18243a wood=#1e1816 glow=#dda458 glow_i=0.95 seed=29 @16.4,-1.5,-12.8 r=0,-28,0
# 7. Dark Shadowy Textured Stone Courtyard + Molten Crimson Veins + Sparse Crisp Red Embers!
plane courtyard 54,42,2,2 @2.5,-2.65,-8.5 m=ground_stone
vfx_crimson_pools ground_pools r=7.2 count=26 c1=#ff788e c2=#ff0c2e c3=#2c010a seed=17 @4.8,-2.60,-5.4 ei=1.48
emitter bf_embers sparks @0.6,1.2,-1.5 shape=sphere rad=4.6 count=14 speed=0.12 grav=0.01 size=0.042,0.018 c1=#ff9098 c2=#ff1028 c3=#6a0210 orient=star i=2.2
timeline t=0.45 dur=2.0
cam @-0.55,1.46,3.20 -> 0.30,1.62,-0.50 fov=54"#),
        _ => None,
    }
}
