// Pixel Armory Row 1: #33 Sniper, #35 Plasma Rifle, #41 Tiger Bullpup, #43 Siege Cannon, #53 Double Shotgun, #56 Emerald Scythe

pub(super) fn get_dsl(name: &str) -> Option<&'static str> {
    match name {
        "armory_33" => Some(r#"clear; env icon
mat wood #c88e4e shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#dfb072,#c68b4a,#9e6830,#76491e|000000000000/111111111111/222122221222/223222322232/333323333233/334333433343/444444444444/000000000000
mat steel #6d7788 shade=unlit bloom=0 outline=0.032 tex=px:#09080e,#a8b4c4,#768092,#464e5e,#232833|00000000/11111111/22222222*2/33333333*2/44444444/00000000
mat dark #252a34 shade=unlit bloom=0 outline=0.034
mat scope_body #3e526b shade=unlit bloom=0 outline=0.030 tex=px:#09080e,#7494b8,#4a6686,#28394e|000000/111111/222222*2/333333/000000
mat lens #32d8ff e=#32d8ff ei=0.9 shade=unlit bloom=0 outline=0.020
pivot gun @0,0,0 r=-28,0,0
box stock_rear 0.24,0.44,0.92 @0,-0.20,-1.42 r=14,0,0 m=wood parent=gun
box stock_neck 0.22,0.28,0.48 @0,-0.06,-0.82 r=-6,0,0 m=wood parent=gun
box forend 0.26,0.32,1.18 @0,0.02,0.02 m=wood parent=gun
box receiver 0.24,0.26,0.88 @0,0.16,-0.22 m=dark parent=gun
box bolt_knob 0.24,0.08,0.08 @-0.16,0.18,-0.32 m=steel parent=gun
box barrel 0.14,0.14,1.95 @0,0.22,1.18 m=steel parent=gun
box muzzle 0.19,0.19,0.22 @0,0.22,2.14 m=dark parent=gun
box scope_m1 0.10,0.16,0.12 @0,0.34,-0.44 m=dark parent=gun
box scope_m2 0.10,0.16,0.12 @0,0.34,0.06 m=dark parent=gun
box scope_mid 0.18,0.18,0.74 @0,0.46,-0.18 m=scope_body parent=gun
box scope_f 0.24,0.24,0.24 @0,0.46,0.28 m=scope_body parent=gun
box scope_r 0.22,0.22,0.18 @0,0.46,-0.60 m=dark parent=gun
box scope_l 0.18,0.18,0.05 @0,0.46,0.40 m=lens parent=gun
box trig_g 0.08,0.16,0.28 @0,-0.20,-0.46 m=dark parent=gun
cam @-3.55,0.42,3.45 -> 0.0,0.06,0.12 fov=38 roll=4"#),

        "armory_35" => Some(r#"clear; env icon
mat white_hull #dfe6f2 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffffff,#dce4f0,#aab6c8,#687488|00000000/11111111/22222222*3/33333333*2/44444444/00000000
mat dark_frame #242836 shade=unlit bloom=0 outline=0.036
mat plasma #ee4aff e=#f04cff ei=1.0 shade=unlit bloom=0 outline=0.026 tex=px:#09080e,!#ffc4ff,!#f256ff,!#a81ed8|000000/111111/222222*3/333333*2/000000
mat orange_mag #ff9814 shade=unlit bloom=0 outline=0.032 tex=px:#09080e,#ffd048,#ff9614,#c45c06|000000/111111/222222*3/333333/000000
mat cyan_sight #2eeeff e=#2eeeff ei=1.0 shade=unlit bloom=0 outline=0.024
pivot gun @0,0,0 r=-26,0,0
box stock 0.34,0.52,0.72 @0,-0.16,-1.44 m=white_hull parent=gun
box rear_body 0.42,0.56,0.76 @0,0.02,-0.74 m=white_hull parent=gun
box rear_stripe 0.44,0.14,0.48 @0,0.06,-0.74 m=plasma parent=gun
box top_rail 0.34,0.16,1.62 @0,0.34,0.46 m=dark_frame parent=gun
box bot_rail 0.34,0.16,1.56 @0,-0.22,0.44 m=dark_frame parent=gun
box core_tube 0.30,0.38,1.38 @0,0.06,0.44 m=plasma parent=gun
box clamp1 0.44,0.68,0.16 @0,0.06,0.02 m=white_hull parent=gun
box clamp2 0.44,0.68,0.16 @0,0.06,0.56 m=white_hull parent=gun
box clamp3 0.44,0.68,0.16 @0,0.06,1.08 m=dark_frame parent=gun
box muzzle 0.46,0.62,0.34 @0,0.06,1.38 m=dark_frame parent=gun
box muzzle_core 0.24,0.28,0.08 @0,0.06,1.55 m=plasma parent=gun
box grip 0.24,0.54,0.28 @0,-0.52,-0.92 r=14,0,0 m=white_hull parent=gun
box mag 0.26,0.48,0.36 @0,-0.46,-0.24 m=orange_mag parent=gun
box sight_base 0.22,0.18,0.34 @0,0.44,-0.58 m=dark_frame parent=gun
box sight_top 0.20,0.16,0.22 @0,0.56,-0.58 m=cyan_sight parent=gun
cam @-3.35,0.45,3.30 -> 0.0,0.0,0.05 fov=39 roll=3"#),

        "armory_41" => Some(r#"clear; env icon
mat tiger #e8841c shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffaa38,#e67e16,#b44e08,#141418|000000000000/114422244112/144224442244/242244224422/222442244223/334433443344/344334433443/000000000000
mat blk #1c2028 shade=unlit bloom=0 outline=0.034
mat gunmetal #4e5868 shade=unlit bloom=0 outline=0.032 tex=px:#09080e,#808ea2,#505a6a,#2a303c|000000/111111/222222*2/333333/000000
mat optic #38c4ff e=#38c4ff ei=0.8 shade=unlit bloom=0 outline=0.020
pivot gun @0,0,0 r=-28,0,0
box stock 0.30,0.62,0.92 @0,-0.08,-1.18 m=tiger parent=gun
box body_mid 0.32,0.54,1.16 @0,0.04,-0.16 m=tiger parent=gun
box shroud 0.28,0.34,0.74 @0,0.14,0.70 m=blk parent=gun
box barrel 0.14,0.14,1.18 @0,0.18,1.52 m=gunmetal parent=gun
box supp 0.18,0.18,0.42 @0,0.18,2.14 m=blk parent=gun
box rear_mag 0.22,0.56,0.28 @0,-0.52,-0.94 r=-14,0,0 m=tiger parent=gun
box grip 0.22,0.52,0.24 @0,-0.46,-0.22 r=14,0,0 m=tiger parent=gun
box foregrip 0.18,0.44,0.20 @0,-0.34,0.54 r=-10,0,0 m=tiger parent=gun
box rail 0.20,0.10,1.06 @0,0.36,-0.12 m=blk parent=gun
box scope_m1 0.12,0.14,0.12 @0,0.46,-0.44 m=blk parent=gun
box scope_m2 0.12,0.14,0.12 @0,0.46,0.14 m=blk parent=gun
box scope 0.22,0.22,0.86 @0,0.58,-0.14 m=gunmetal parent=gun
box scope_f 0.28,0.28,0.22 @0,0.58,0.34 m=blk parent=gun
box scope_lens 0.20,0.20,0.05 @0,0.58,0.45 m=optic parent=gun
cam @-3.55,0.45,3.45 -> 0.0,0.04,0.18 fov=38 roll=4"#),

        "armory_43" => Some(r#"clear; env icon
mat iron #383e4a shade=unlit bloom=0 outline=0.042 tex=px:#09080e,#828ca0,#4c5566,#2a2f3a,#161920|00000000/11111111/22222222*2/33333333*3/44444444/00000000
mat iron_rim #6c7688 shade=unlit bloom=0 outline=0.040
mat iron_dark #181b22 shade=unlit bloom=0 outline=0.040
mat bore_blk #040407 shade=unlit bloom=0 outline=0.014
mat emblem #222630 shade=unlit bloom=0 outline=0.008 tex=px:#222630,!#ff2a14,!#ff9e18,!#ffee38,#f4f6fa,#09080e|000112211000/001233332100/012344443210/012445454210/123445454321/123444544321/012345453210/012244442210/001233332100/000112211000
mat wood_base #8c4e22 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#b87238,#8c4e22,#5a2f12|000000/111111/222222*2/333333/000000
mat gold_band #d4961c shade=unlit bloom=0 outline=0.026
mat spark #ffaa1a e=#ffbe28 ei=1.2 shade=unlit bloom=0 outline=0.022
pivot gun @0,0,0 r=-24,0,0
box rear_block 0.88,0.88,0.78 @0,0.12,-0.88 m=iron parent=gun
box mid_band 0.96,0.96,0.22 @0,0.12,-0.40 m=iron_dark parent=gun
box barrel_core 0.94,0.94,1.22 @0,0.12,0.32 m=iron parent=gun
quad decal_l 0.64,0.64 @-0.48,0.14,0.24 r=0,-90,0 m=emblem parent=gun
box muzzle_lip 1.16,1.16,0.40 @0,0.12,1.08 m=iron_rim parent=gun
box muzzle_in 0.92,0.92,0.14 @0,0.12,1.26 m=iron_dark parent=gun
box bore 0.66,0.66,0.10 @0,0.12,1.32 m=bore_blk parent=gun
box carriage 0.84,0.26,1.76 @0,-0.44,-0.24 m=wood_base parent=gun
box foot_r 0.92,0.22,0.28 @0,-0.56,-0.96 m=wood_base parent=gun
box foot_f 0.92,0.22,0.28 @0,-0.56,0.46 m=wood_base parent=gun
box rivet1 0.92,0.10,0.10 @0,-0.44,-0.62 m=gold_band parent=gun
box rivet2 0.92,0.10,0.10 @0,-0.44,0.12 m=gold_band parent=gun
box fuse_stem 0.08,0.34,0.08 @0,0.68,-0.84 r=-24,0,0 m=iron_dark parent=gun
box fuse_fire 0.24,0.24,0.24 @0,0.90,-0.96 r=30,35,20 m=spark parent=gun
cam @-3.20,0.52,3.20 -> 0.0,0.08,0.06 fov=39 roll=3"#),

        "armory_53" => Some(r#"clear; env icon
mat dark_wood #743a18 shade=unlit bloom=0 outline=0.038 tex=px:#09080e,#a25c2c,#763c18,#4c230c,#2a1105|00000000/11111111/22212222/22322232/33333333/44444444/00000000
mat blk_barrel #242832 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#606878,#383e4c,#1e222b|000000/111111/222222*2/333333/000000
mat silver_plate #d8e0ec shade=unlit bloom=0 outline=0.028 tex=px:#09080e,#f4f8ff,#c4cede,#545e6e|00000000/11111111/22322322/22222222/33333333/00000000
mat gold_trim #d69c24 shade=unlit bloom=0 outline=0.024
pivot gun @0,0,0 r=-28,0,0
box stock 0.30,0.44,0.92 @0,-0.24,-1.28 r=18,0,0 m=dark_wood parent=gun
box receiver 0.38,0.42,0.84 @0,0.02,-0.52 m=dark_wood parent=gun
quad side_plate 0.56,0.28 @-0.198,0.02,-0.52 r=0,-90,0 m=silver_plate parent=gun
box forend 0.42,0.34,1.16 @0,-0.06,0.46 m=dark_wood parent=gun
box barrel_l 0.22,0.26,1.88 @-0.12,0.20,0.68 m=blk_barrel parent=gun
box barrel_r 0.22,0.26,1.88 @0.12,0.20,0.68 m=blk_barrel parent=gun
box barrel_bot 0.34,0.20,1.46 @0,-0.02,0.88 m=blk_barrel parent=gun
box muzzle_cap 0.48,0.32,0.18 @0,0.18,1.58 m=blk_barrel parent=gun
box sight_bead 0.08,0.10,0.08 @0,0.38,1.52 m=gold_trim parent=gun
box band 0.44,0.44,0.14 @0,0.08,1.06 m=gold_trim parent=gun
cam @-3.25,0.48,3.20 -> 0.0,0.04,0.08 fov=38 roll=4"#),

        "armory_56" => Some(r#"clear; env icon
mat handle #444d5c shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#96a2b4,#545e70,#2a303a|000000/111111/222222*2/333333/000000
mat dark #1b2028 shade=unlit bloom=0 outline=0.036
mat emerald #24ff94 e=#28ff98 ei=1.0 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,!#b4ffe0,!#28ff96,!#0ac06a|000000/111111/222222*3/333333*2/000000
mat core_w #ecfff8 e=#dcfff2 ei=1.0 shade=unlit bloom=0 outline=0.030
pivot sc @0,0,0 r=0,0,-40
box pommel 0.28,0.26,0.26 @0,-1.36,0 m=dark parent=sc
box shaft_lo 0.22,1.10,0.22 @0,-0.70,0 m=handle parent=sc
box shaft_hi 0.22,1.16,0.22 @0,0.44,0 m=handle parent=sc
box strip_lo 0.26,0.86,0.14 @0,-0.70,0.04 m=emerald parent=sc
box strip_hi 0.26,0.92,0.14 @0,0.44,0.04 m=emerald parent=sc
box collar_mid 0.30,0.18,0.28 @0,-0.14,0 m=dark parent=sc
box head_hub 0.44,0.44,0.34 @0.06,1.10,0 m=handle parent=sc
box head_gem 0.24,0.24,0.40 @0.06,1.10,0 m=core_w parent=sc
box blade_1 0.64,0.44,0.16 @0.44,1.04,0 r=0,0,-14 m=emerald parent=sc
box blade_2 0.66,0.40,0.16 @0.90,0.78,0 r=0,0,-40 m=emerald parent=sc
box blade_3 0.60,0.34,0.14 @1.22,0.34,0 r=0,0,-64 m=emerald parent=sc
box blade_4 0.50,0.26,0.12 @1.34,-0.14,0 r=0,0,-82 m=emerald parent=sc
box blade_tip 0.32,0.18,0.10 @1.30,-0.48,0 r=0,0,-98 m=core_w parent=sc
box tooth1 0.22,0.20,0.14 @0.66,0.70,0 r=0,0,-26 m=core_w parent=sc
box tooth2 0.20,0.18,0.14 @0.98,0.36,0 r=0,0,-54 m=core_w parent=sc
box spine_1 0.56,0.14,0.20 @0.44,1.26,0 r=0,0,-14 m=dark parent=sc
box spine_2 0.56,0.14,0.20 @0.94,0.98,0 r=0,0,-40 m=dark parent=sc
cam @0.38,0.24,4.85 -> 0.42,0.20,0.0 fov=38 roll=0"#),

        _ => None,
    }
}
