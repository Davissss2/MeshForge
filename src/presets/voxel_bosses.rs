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
fog 0.032 c=#240644 h=4.8
# Cinematic Purple-Void Lighting: Hollow Purple Orb Key + Blazing Plume Back-Rim + Lavender Hair Top-Fill
light orb_key point @-0.86,2.48,0.42 c=#f29cff i=3.6
light plume_rim point @0.0,1.45,-1.25 c=#9e2cff i=4.4
light low_glow point @-0.35,0.85,0.85 c=#b044ff i=1.9
light hair_fill area @1.8,4.6,2.4 -> 0,2.55,0 c=#d4beff i=1.55 size=2.2
# Materials: Dark Charcoal-Navy Jujutsu Uniform, Matte Black Blindfold, Peach Skin, Lavender-White Hair, Craggy Slate Pedestal
mat uniform #171422 r=0.82 m=0.06
mat uniform_hi #231e34 r=0.76 m=0.08
mat blindfold #0a0812 r=0.88 m=0.02
mat skin #ecc0ba r=0.68 m=0.0
mat mouth #36222c r=0.85 m=0.0
mat hair #e8e0f8 r=0.64 m=0.04
mat boot #100d1a r=0.72 m=0.14
mat buckle_glow #d466ff r=0.12 m=0.05 e=#d466ff ei=2.6 bloom=1.1
mat rock_mid #322b44 r=0.90 m=0.04
mat rock_dark #1e192c r=0.92 m=0.04
mat rock_hi #463d5e r=0.86 m=0.06
# 1. Craggy Stepped Voxel Cliff Pedestal (y=0.0..0.72)
rbox p_core 2.35,0.56,2.15,0.04,1 @0,0.28,0 m=rock_dark
rbox p_mid 2.02,0.42,1.82,0.04,1 @0,0.52,0.05 m=rock_mid
rbox p_top 1.64,0.22,1.46,0.03,1 @-0.04,0.68,0.04 m=rock_hi
rbox p_crag1 0.62,0.44,0.56,0.02,1 @-0.96,0.42,0.52 r=0,18,6 m=rock_mid
rbox p_crag2 0.58,0.40,0.52,0.02,1 @0.92,0.38,0.46 r=0,-22,-8 m=rock_dark
rbox p_crag3 0.68,0.36,0.58,0.02,1 @0.12,0.48,0.78 r=6,8,0 m=rock_hi
rbox p_crag4 0.54,0.48,0.52,0.02,1 @-0.68,0.36,-0.74 r=-6,14,0 m=rock_dark
rbox p_crag5 0.62,0.46,0.54,0.02,1 @0.72,0.34,-0.68 r=-8,-16,0 m=rock_mid
vox_merge pedestal p_* cell=0.072 ao=0.58 jitter=0.045 solid=1 r=0.88 m=0.05
# 2. Heroic Wide Stance Legs & Boots (Right leg stepped forward-left, Left leg planted wide-right)
rbox g_boot_r 0.34,0.24,0.46,0.02,1 @-0.36,0.82,0.16 r=0,-10,0 m=boot
rbox g_shin_r 0.28,0.48,0.30,0.02,1 @-0.32,1.14,0.08 r=-8,-6,8 m=uniform
rbox g_thigh_r 0.30,0.46,0.32,0.02,1 @-0.24,1.50,0.02 r=6,-4,10 m=uniform_hi
rbox g_boot_l 0.34,0.24,0.46,0.02,1 @0.42,0.80,-0.04 r=0,16,0 m=boot
rbox g_shin_l 0.28,0.48,0.30,0.02,1 @0.34,1.12,-0.02 r=4,10,-10 m=uniform
rbox g_thigh_l 0.30,0.46,0.32,0.02,1 @0.24,1.50,0.0 r=-4,6,-10 m=uniform_hi
# 3. Jujutsu High Uniform Jacket, Stepped Folds & High Standing Collar
rbox g_hips 0.64,0.24,0.40,0.02,1 @0.0,1.66,0.0 m=uniform
rbox g_hem_l 0.36,0.32,0.44,0.02,1 @0.24,1.62,0.02 r=0,0,-12 m=uniform_hi
rbox g_hem_r 0.36,0.32,0.44,0.02,1 @-0.24,1.62,0.02 r=0,0,12 m=uniform_hi
rbox g_torso 0.66,0.64,0.42,0.03,1 @0.0,2.04,0.0 r=0,-8,0 m=uniform
rbox g_chest_f 0.56,0.44,0.12,0.02,1 @-0.02,2.06,0.20 r=0,-8,0 m=uniform_hi
rbox g_collar1 0.56,0.24,0.46,0.02,1 @0.0,2.38,0.02 r=0,-6,0 m=uniform_hi
rbox g_collar2 0.52,0.16,0.44,0.02,1 @0.0,2.50,0.02 r=0,-6,0 m=uniform
# 4. Right Arm Raised Outward (-X) with Open Splayed Voxel Hand Cradling Hollow Purple!
rbox g_sh_r 0.32,0.30,0.34,0.02,1 @-0.44,2.24,0.04 r=0,0,28 m=uniform_hi
rbox g_ua_r 0.28,0.42,0.28,0.02,1 @-0.64,2.08,0.14 r=-26,0,48 m=uniform
rbox g_fa_r 0.28,0.40,0.28,0.02,1 @-0.80,1.98,0.28 r=-42,10,24 m=uniform_hi
rbox g_cuff_r 0.30,0.12,0.30,0.01,1 @-0.86,2.02,0.34 r=-18,10,16 m=uniform
rbox g_palm_r 0.24,0.10,0.22,0.01,1 @-0.90,2.08,0.38 r=6,10,12 m=skin
rbox g_f_th 0.07,0.14,0.07,0.005,1 @-0.75,2.14,0.44 r=18,0,-32 m=skin
rbox g_f_1 0.065,0.16,0.065,0.005,1 @-0.82,2.17,0.48 r=24,0,-10 m=skin
rbox g_f_2 0.065,0.18,0.065,0.005,1 @-0.91,2.18,0.48 r=22,0,4 m=skin
rbox g_f_3 0.065,0.17,0.065,0.005,1 @-1.00,2.17,0.42 r=14,0,18 m=skin
rbox g_f_4 0.06,0.14,0.06,0.005,1 @-1.05,2.14,0.33 r=6,0,28 m=skin
# 5. Left Arm Relaxed Down at Side (+X) with Voxel Fist
rbox g_sh_l 0.30,0.30,0.32,0.02,1 @0.44,2.24,-0.02 r=0,0,-18 m=uniform_hi
rbox g_ua_l 0.26,0.42,0.26,0.02,1 @0.50,1.98,-0.04 r=8,0,-14 m=uniform
rbox g_fa_l 0.24,0.38,0.24,0.02,1 @0.54,1.66,0.04 r=-16,0,-8 m=uniform_hi
rbox g_hand_l 0.20,0.20,0.20,0.01,1 @0.56,1.44,0.10 m=skin
# 6. Head, Lower Face, Iconic Thick Black Blindfold & Wild Spiky White Voxel Hair Crown
rbox g_head 0.50,0.52,0.48,0.02,1 @0.0,2.74,0.04 r=0,-8,0 m=skin
rbox g_mouth 0.12,0.04,0.04,0.005,1 @0.02,2.56,0.28 r=0,-8,0 m=mouth
rbox g_mask 0.56,0.22,0.54,0.02,1 @0.0,2.78,0.05 r=0,-8,0 m=blindfold
rbox g_hair_cap 0.62,0.28,0.58,0.03,1 @0.0,3.00,0.02 r=0,-8,0 m=hair
# 16 Radial Wild Spiky Hair Tufts Exploding Upward & Outward!
rbox g_hs1 0.18,0.46,0.18,0.01,1 @0.0,3.26,0.06 r=14,0,4 m=hair
rbox g_hs2 0.17,0.48,0.17,0.01,1 @-0.18,3.24,0.12 r=18,0,26 m=hair
rbox g_hs3 0.17,0.48,0.17,0.01,1 @0.20,3.24,0.10 r=16,0,-24 m=hair
rbox g_hs4 0.16,0.44,0.16,0.01,1 @-0.34,3.14,0.08 r=10,0,48 m=hair
rbox g_hs5 0.16,0.44,0.16,0.01,1 @0.36,3.14,0.06 r=8,0,-46 m=hair
rbox g_hs6 0.16,0.40,0.16,0.01,1 @-0.42,2.98,0.04 r=4,0,68 m=hair
rbox g_hs7 0.16,0.40,0.16,0.01,1 @0.44,2.98,0.02 r=4,0,-66 m=hair
rbox g_hs8 0.18,0.46,0.18,0.01,1 @-0.10,3.28,-0.12 r=-22,0,16 m=hair
rbox g_hs9 0.18,0.46,0.18,0.01,1 @0.14,3.26,-0.14 r=-24,0,-18 m=hair
rbox g_hs10 0.16,0.42,0.16,0.01,1 @-0.32,3.12,-0.16 r=-22,0,44 m=hair
rbox g_hs11 0.16,0.42,0.16,0.01,1 @0.34,3.12,-0.16 r=-22,0,-44 m=hair
rbox g_hs12 0.15,0.34,0.15,0.01,1 @-0.22,3.04,0.24 r=34,0,24 m=hair
rbox g_hs13 0.15,0.34,0.15,0.01,1 @0.22,3.04,0.22 r=34,0,-22 m=hair
rbox g_hs14 0.15,0.38,0.15,0.01,1 @0.0,3.10,0.26 r=38,0,0 m=hair
rbox g_hs15 0.16,0.40,0.16,0.01,1 @-0.38,2.86,-0.14 r=-14,0,76 m=hair
rbox g_hs16 0.16,0.40,0.16,0.01,1 @0.40,2.86,-0.14 r=-14,0,-74 m=hair
vox_merge gojo_hero g_* cell=0.050 ao=0.56 jitter=0.030 solid=1 r=0.76 m=0.06
# Glowing Violet Boot Rune Buckle on Front Right Boot!
rbox boot_rune_t 0.15,0.03,0.04,0.005,1 @-0.36,0.88,0.40 m=buckle_glow
rbox boot_rune_b 0.15,0.03,0.04,0.005,1 @-0.36,0.76,0.40 m=buckle_glow
rbox boot_rune_l 0.03,0.12,0.04,0.005,1 @-0.42,0.82,0.40 m=buckle_glow
rbox boot_rune_r 0.03,0.12,0.04,0.005,1 @-0.30,0.82,0.40 m=buckle_glow
# 7. AAA Voxel Hollow Purple VFX Suite (4 Single-Line Procedural Voxel Energy Primitives + Neon Frames!)
vfx_vox_orb hollow_orb r=0.36 vox=0.042 c1=#ffffff c2=#e25cff c3=#6d12ff density=0.66 motes=34 seed=7 @-0.90,2.52,0.42 ei=1.55
vfx_vox_spiral swirl_main r0=1.68 r1=1.42 h0=0.55 h1=2.92 turns=1.22 phase=200 w=0.22 vox=0.058 c1=#ffffff c2=#d44aff c3=#5510cc scatter=34 seed=11 @0,0,0 ei=1.40
vfx_vox_spiral swirl_front r0=1.42 r1=1.22 h0=0.82 h1=2.15 turns=0.68 phase=155 w=0.14 vox=0.048 c1=#ffffff c2=#e066ff c3=#6a16e8 scatter=22 seed=29 @0,0,0.12 ei=1.50
vfx_vox_spiral swirl_low r0=1.55 r1=1.72 h0=0.45 h1=1.25 turns=0.85 phase=40 w=0.24 vox=0.062 c1=#ffd8ff c2=#b838ff c3=#420aa8 scatter=24 seed=43 @0,0,0 ei=1.25
vfx_vox_plume back_plume r=1.58 h=2.25 vox=0.072 c1=#ffffff c2=#d648ff c3=#5c12d8 c4=#16092a seed=19 @-0.05,0.42,-0.58 ei=1.35
vfx_vox_debris float_rocks count=16 r0=1.18 r1=2.02 h0=0.85 h1=2.65 vox=0.058 c1=#362f4e c2=#151120 seed=23 @0,0,0
emitter vox_frames sparks @0,1.72,0 shape=sphere rad=1.95 count=46 speed=0.18 grav=0.12 size=0.11,0.08 c1=#ffffff c2=#d048ff c3=#6e12ff orient=frame i=3.0
emitter vox_cubes sparks @0,1.72,0 shape=sphere rad=2.05 count=54 speed=0.22 grav=0.18 size=0.08,0.04 c1=#ffffff c2=#e268ff c3=#7218ff orient=cube i=3.2
timeline t=0.45 dur=2.4
# Iconic Low-Angle Heroic Worm's-Eye Framing!
cam @-0.55,1.08,4.05 -> 0.0,1.82,0.05 fov=44"#),
        _ => None,
    }
}
