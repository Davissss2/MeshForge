// Pixel Armory Row 2: #75 Dual Patriot SMGs, #77 Crimson Flare Pistol, #78 Golden Tommy Gun, #119 Daisy Bouquet, #133 Blade Rail Blaster, #134 Flamethrower

pub(super) fn get_dsl(name: &str) -> Option<&'static str> {
    match name {
        "armory_75" => Some(r#"clear; env icon
mat red_body #dc2228 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ff5454,#dc2228,#961014,#ffffff|0000000000/1111111111/2244444222/2240404222/2244444222/2224042222/3333333333/0000000000
mat stripe_mag #ffffff shade=unlit bloom=0 outline=0.030 tex=px:#09080e,#f6f8ff,#e02228|0000000000/1122112211*6/0000000000
mat blue_grip #204cb8 shade=unlit bloom=0 outline=0.034 tex=px:#09080e,#3a6ce0,#204cb8,#ffffff|000000/131111/222322/111131/232222/000000
mat dark #20242e shade=unlit bloom=0 outline=0.032
pivot g1 @-0.94,0.12,0.24 r=-26,0,0
box b1 0.40,0.44,1.10 @0,0.08,0 m=red_body parent=g1
box m1 0.32,0.32,0.28 @0,0.10,0.64 m=dark parent=g1
box mag1 0.24,0.56,0.30 @0,-0.38,0.22 r=14,0,0 m=stripe_mag parent=g1
box gr1 0.22,0.50,0.26 @0,-0.38,-0.36 r=-14,0,0 m=blue_grip parent=g1
box top1 0.22,0.14,0.86 @0,0.34,-0.04 m=dark parent=g1
pivot g2 @0.94,-0.12,-0.24 r=-26,0,0
box b2 0.40,0.44,1.10 @0,0.08,0 m=red_body parent=g2
box m2 0.32,0.32,0.28 @0,0.10,0.64 m=dark parent=g2
box mag2 0.24,0.56,0.30 @0,-0.38,0.22 r=14,0,0 m=stripe_mag parent=g2
box gr2 0.22,0.50,0.26 @0,-0.38,-0.36 r=-14,0,0 m=blue_grip parent=g2
box top2 0.22,0.14,0.86 @0,0.34,-0.04 m=dark parent=g2
cam @-3.10,0.56,3.45 -> 0.0,-0.04,0.0 fov=40 roll=4"#),

        "armory_77" => Some(r#"clear; env icon
mat crimson #d61c1c shade=unlit bloom=0 outline=0.044 tex=px:#09080e,#ff4a44,#d61c1c,#981010,#600808|00000000/11111111/22222222*3/33333333*2/44444444/00000000
mat dark_red #780c0c shade=unlit bloom=0 outline=0.036
mat grip_grey #5a606c shade=unlit bloom=0 outline=0.040 tex=px:#09080e,#88909e,#5a606c,#343842|000000/111111/222222*2/333333*2/000000
mat bore #121218 shade=unlit bloom=0 outline=0.024
pivot gun @0,0,0 r=-24,0,0
box barrel 0.56,0.58,1.56 @0,0.24,0.32 m=crimson parent=gun
box muzzle_lip 0.66,0.68,0.30 @0,0.24,1.14 m=crimson parent=gun
box muzzle_hole 0.34,0.36,0.08 @0,0.24,1.28 m=bore parent=gun
box breech 0.52,0.52,0.58 @0,0.12,-0.62 m=crimson parent=gun
box hammer 0.16,0.24,0.22 @0,0.44,-0.82 r=-22,0,0 m=grip_grey parent=gun
box under_lug 0.38,0.24,0.92 @0,-0.16,0.24 m=dark_red parent=gun
box trig_guard 0.20,0.24,0.42 @0,-0.24,-0.30 m=dark_red parent=gun
box grip 0.36,0.88,0.44 @0,-0.52,-0.78 r=22,0,0 m=grip_grey parent=gun
box grip_cap 0.42,0.16,0.48 @0,-0.92,-0.94 r=22,0,0 m=bore parent=gun
cam @-2.75,0.42,2.85 -> 0.0,-0.04,0.08 fov=38 roll=3"#),

        "armory_78" => Some(r#"clear; env icon
mat gold #f2b822 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffe470,#f2b620,#c47e0e,#844e06|00000000/11111111/22222222*3/33333333*2/44444444/00000000
mat gold_dark #a8640a shade=unlit bloom=0 outline=0.034
mat drum_face #e69c18 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffe066,#e89c16,#a65c08,#221808|00000000/01111110/01222210/01244210/01244210/01233210/01333310/00000000
mat dark #242228 shade=unlit bloom=0 outline=0.032
pivot gun @0,0,0 r=-26,0,0
box stock 0.28,0.46,0.88 @0,-0.16,-1.44 r=14,0,0 m=gold parent=gun
box receiver 0.34,0.38,1.24 @0,0.12,-0.32 m=gold parent=gun
box top_sight 0.16,0.14,0.22 @0,0.36,-0.72 m=dark parent=gun
box grip 0.22,0.52,0.26 @0,-0.34,-0.88 r=18,0,0 m=gold_dark parent=gun
cyl drum 0.48,0.48,0.34,14 @0,-0.28,-0.06 r=90,0,0 m=drum_face parent=gun
box foregrip 0.26,0.38,0.58 @0,-0.10,0.58 m=gold parent=gun
box barrel 0.18,0.18,1.18 @0,0.16,0.92 m=dark parent=gun
box fin1 0.24,0.24,0.08 @0,0.16,0.54 m=gold parent=gun
box fin2 0.24,0.24,0.08 @0,0.16,0.74 m=gold parent=gun
box fin3 0.24,0.24,0.08 @0,0.16,0.94 m=gold parent=gun
box muzzle 0.24,0.26,0.24 @0,0.18,1.56 m=gold_dark parent=gun
cam @-3.35,0.44,3.25 -> 0.0,-0.02,0.04 fov=38 roll=4"#),

        "armory_119" => Some(r#"clear; env icon
mat petal #f8fbff shade=unlit bloom=0 outline=0.018 tex=px:#d4e0f0,#ffffff,#eef4fc,#dce6f4|111111/111111*3/222222/333333
mat pollen #ffd422 shade=unlit bloom=0 outline=0.022 tex=px:#09080e,#fff068,#ffd020,#d88e08|000000/111111/222222*2/333333/000000
mat stem #30a426 shade=unlit bloom=0 outline=0.034 tex=px:#09080e,#58d442,#30a426,#1a6414|000000/111111/222222*2/333333/000000
mat ribbon #263ec4 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#3c5ce8,#2036b4,#ffffff|00000000/11311311/23223223/32232232/11311311/00000000
pivot bq @0,0,0 r=0,0,-34
box wrap 0.34,0.66,0.34 @0,-0.92,0 m=ribbon parent=bq
box stems_lo 0.28,0.52,0.28 @0,-1.36,0 m=stem parent=bq
box stem_c 0.16,0.92,0.16 @0,-0.20,0 m=stem parent=bq
box leaf_l 0.48,0.24,0.12 @-0.42,-0.32,0.08 r=0,0,28 m=stem parent=bq
box leaf_r 0.48,0.24,0.12 @0.42,-0.24,-0.08 r=0,0,-26 m=stem parent=bq
box f1_c 0.34,0.34,0.22 @-0.56,0.44,0.18 m=pollen parent=bq
box f1_p1 0.94,0.30,0.14 @-0.56,0.44,0.12 m=petal parent=bq
box f1_p2 0.30,0.94,0.14 @-0.56,0.44,0.12 m=petal parent=bq
box f1_p3 0.84,0.28,0.14 @-0.56,0.44,0.12 r=0,0,45 m=petal parent=bq
box f1_p4 0.84,0.28,0.14 @-0.56,0.44,0.12 r=0,0,-45 m=petal parent=bq
box f2_c 0.36,0.36,0.22 @0.16,0.82,-0.06 m=pollen parent=bq
box f2_p1 0.96,0.30,0.14 @0.16,0.82,-0.12 m=petal parent=bq
box f2_p2 0.30,0.96,0.14 @0.16,0.82,-0.12 m=petal parent=bq
box f2_p3 0.86,0.28,0.14 @0.16,0.82,-0.12 r=0,0,45 m=petal parent=bq
box f2_p4 0.86,0.28,0.14 @0.16,0.82,-0.12 r=0,0,-45 m=petal parent=bq
box f3_c 0.34,0.34,0.22 @0.62,0.14,0.14 m=pollen parent=bq
box f3_p1 0.90,0.28,0.14 @0.62,0.14,0.08 m=petal parent=bq
box f3_p2 0.28,0.90,0.14 @0.62,0.14,0.08 m=petal parent=bq
box f3_p3 0.80,0.26,0.14 @0.62,0.14,0.08 r=0,0,45 m=petal parent=bq
box f3_p4 0.80,0.26,0.14 @0.62,0.14,0.08 r=0,0,-45 m=petal parent=bq
box f4_c 0.30,0.30,0.20 @0.02,0.14,0.30 m=pollen parent=bq
box f4_p1 0.80,0.26,0.12 @0.02,0.14,0.24 m=petal parent=bq
box f4_p2 0.26,0.80,0.12 @0.02,0.14,0.24 m=petal parent=bq
box f4_p3 0.72,0.24,0.12 @0.02,0.14,0.24 r=0,0,45 m=petal parent=bq
box f4_p4 0.72,0.24,0.12 @0.02,0.14,0.24 r=0,0,-45 m=petal parent=bq
box f5_c 0.28,0.28,0.20 @0.44,-0.34,0.22 m=pollen parent=bq
box f5_p1 0.72,0.24,0.12 @0.44,-0.34,0.16 m=petal parent=bq
box f5_p2 0.24,0.72,0.12 @0.44,-0.34,0.16 m=petal parent=bq
box f5_p3 0.64,0.22,0.12 @0.44,-0.34,0.16 r=0,0,45 m=petal parent=bq
box f5_p4 0.64,0.22,0.12 @0.44,-0.34,0.16 r=0,0,-45 m=petal parent=bq
cam @0.25,0.28,4.05 -> 0.04,0.04,0.0 fov=38 roll=0"#),

        "armory_133" => Some(r#"clear; env icon
mat bronze #9a6e38 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#d4a462,#9a6e38,#563b1a,#26242a|00000000/11111111/22422422/22222222/33433433/44444444/00000000
mat dark_steel #2e323c shade=unlit bloom=0 outline=0.036
mat gold_frame #eab024 shade=unlit bloom=0 outline=0.032 tex=px:#09080e,#ffe066,#eab024,#a86e0c|000000/111111/222222*2/333333/000000
mat blade_w #eef5ff e=#e4eeff ei=0.55 shade=unlit bloom=0 outline=0.034 tex=px:#09080e,#ffffff,#dce6f5,#9aa8be|000000/111111*2/222222*2/333333/000000
pivot gun @0,0,0 r=-26,0,0
box rear_hull 0.54,0.60,0.94 @0,0.14,-0.88 m=bronze parent=gun
box rib1 0.60,0.66,0.14 @0,0.14,-1.10 m=dark_steel parent=gun
box rib2 0.60,0.66,0.14 @0,0.14,-0.62 m=dark_steel parent=gun
box top_rail 0.34,0.20,1.28 @0,0.48,-0.16 m=gold_frame parent=gun
box core_box 0.44,0.44,1.06 @0,0.12,0.08 m=dark_steel parent=gun
box claw_hi 0.16,0.24,1.26 @0,0.34,0.88 r=-8,0,0 m=blade_w parent=gun
box claw_mid 0.18,0.26,1.44 @0,0.10,1.08 m=blade_w parent=gun
box claw_lo 0.16,0.22,1.18 @0,-0.14,0.86 r=10,0,0 m=blade_w parent=gun
box claw_t1 0.18,0.22,0.26 @0,0.22,1.52 r=30,0,0 m=blade_w parent=gun
box claw_t2 0.18,0.20,0.26 @0,-0.04,1.38 r=-28,0,0 m=blade_w parent=gun
box guard_f 0.24,0.68,0.14 @0,-0.44,-0.22 m=gold_frame parent=gun
box guard_r 0.24,0.68,0.14 @0,-0.44,-0.92 m=gold_frame parent=gun
box guard_b 0.24,0.16,0.84 @0,-0.74,-0.57 m=gold_frame parent=gun
cam @-3.25,0.45,3.20 -> 0.0,0.02,0.10 fov=39 roll=4"#),

        "armory_134" => Some(r#"clear; env icon
mat hazard_y #f2bc1c shade=unlit bloom=0 outline=0.038 tex=px:#09080e,#ffe458,#f2bc1c,#c4820a,#1a1c22|00000000/11441144/24422442/44224422/33333333/00000000
mat dark #20242c shade=unlit bloom=0 outline=0.038
mat bore_blk #050508 shade=unlit bloom=0 outline=0.014
mat tank_red #d82222 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ff4a44,#d82222,#8e1010,#ffd838|00000000/11111111/22244222/22444422/22244222/33333333/00000000
mat silver #c8d2e0 shade=unlit bloom=0 outline=0.028
mat flame #ff9a18 e=#ffaa22 ei=1.0 shade=unlit bloom=0 outline=0.024
pivot gun @0,0,0 r=-24,0,0
box rear_body 0.48,0.54,0.88 @0,0.24,-0.62 m=hazard_y parent=gun
box grip 0.26,0.58,0.28 @0,-0.22,-0.82 r=18,0,0 m=dark parent=gun
box nozzle_mid 0.38,0.42,0.78 @0,0.28,0.18 m=dark parent=gun
box nozzle_head 0.56,0.58,0.56 @0,0.28,0.82 m=hazard_y parent=gun
box nozzle_bore 0.36,0.38,0.12 @0,0.28,1.10 m=bore_blk parent=gun
box pilot_tip 0.16,0.16,0.24 @0,-0.04,0.92 m=flame parent=gun
cyl tank_l 0.28,0.28,0.84,12 @-0.19,-0.44,0.18 m=tank_red parent=gun
cyl tank_r 0.28,0.28,0.84,12 @0.19,-0.44,0.18 m=tank_red parent=gun
cyl cap_l 0.30,0.30,0.10,12 @-0.19,-0.02,0.18 m=silver parent=gun
cyl cap_r 0.30,0.30,0.10,12 @0.19,-0.02,0.18 m=silver parent=gun
cyl bot_l 0.30,0.30,0.10,12 @-0.19,-0.86,0.18 m=silver parent=gun
cyl bot_r 0.30,0.30,0.10,12 @0.19,-0.86,0.18 m=silver parent=gun
cam @-2.85,0.42,2.95 -> 0.0,-0.02,0.08 fov=39 roll=3"#),

        _ => None,
    }
}
