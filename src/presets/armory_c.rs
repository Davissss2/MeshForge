// Pixel Armory Row 3: #212 Heavy Rocket Launcher, #218 Quad Rail Shotgun, #263 Ice Broadsword, #342 Rail Sniper, #345 Royal Siege Cannon, #390 Anti-Materiel Rifle

pub(super) fn get_dsl(name: &str) -> Option<&'static str> {
    match name {
        "armory_212" => Some(r#"clear; env icon
mat steel_hi #929aa8 shade=unlit bloom=0 outline=0.042 tex=px:#09080e,#c6cedc,#929aa8,#606878,#383e4a|00000000/11111111/22222222*3/33333333*2/44444444/00000000
mat dark #20242c shade=unlit bloom=0 outline=0.040
mat hazard #f2d024 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffe448,#181a20|00000000/11221122/21122112/22112211/12211221/00000000
mat red_grip #d42222 shade=unlit bloom=0 outline=0.038 tex=px:#09080e,#f64844,#d42222,#861010|000000/111111/222222*2/333333/000000
mat red_bore #681214 shade=unlit bloom=0 outline=0.020
pivot gun @0,0,0 r=-24,0,0
box rear_pod 0.68,0.68,0.58 @0,0.06,-0.92 m=red_grip parent=gun
box grip 0.32,0.72,0.34 @0,-0.54,-0.84 r=16,0,0 m=red_grip parent=gun
box hull 0.84,0.88,1.46 @0,0.14,0.06 m=steel_hi parent=gun
box side_panel 0.92,0.52,0.78 @0,0.14,-0.02 m=dark parent=gun
box haz_collar 0.94,0.96,0.36 @0,0.14,0.88 m=hazard parent=gun
box muzzle 0.88,0.90,0.28 @0,0.14,1.16 m=dark parent=gun
box bore 0.50,0.52,0.10 @0,0.14,1.28 m=red_bore parent=gun
box top_handle 0.24,0.20,0.92 @0,0.64,0.12 m=dark parent=gun
cam @-3.10,0.48,3.10 -> 0.0,0.02,0.08 fov=39 roll=3"#),

        "armory_218" => Some(r#"clear; env icon
mat white_rail #edf2fa shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffffff,#dce4f0,#9ca8bc|000000/111111*2/222222*2/333333/000000
mat dark #1c202a shade=unlit bloom=0 outline=0.038
mat gold_trim #eca620 shade=unlit bloom=0 outline=0.034 tex=px:#09080e,#ffd858,#eca620,#a66408|000000/111111/222222*2/333333/000000
mat cell_orange #ff9414 e=#ffa01c ei=0.9 shade=unlit bloom=0 outline=0.032 tex=px:#09080e,!#ffd448,!#ff8e10,#a84404|000000/111111/222222*3/333333/000000
mat core_red #ff3428 e=#ff3428 ei=1.0 shade=unlit bloom=0 outline=0.022
pivot gun @0,0,0 r=-24,0,0
box grip 0.30,0.68,0.34 @0,-0.46,-1.04 r=20,0,0 m=white_rail parent=gun
box breech 0.62,0.68,0.62 @0,0.08,-0.74 m=gold_trim parent=gun
box chassis 0.68,0.74,1.52 @0,0.16,0.28 m=dark parent=gun
box rail_top 0.74,0.18,1.44 @0,0.46,0.28 m=white_rail parent=gun
box rail_mid 0.76,0.18,1.50 @0,0.18,0.32 m=white_rail parent=gun
box rail_bot 0.74,0.16,1.40 @0,-0.08,0.28 m=white_rail parent=gun
box top_fin 0.24,0.16,1.18 @0,0.62,0.26 m=gold_trim parent=gun
box cells 0.50,0.34,1.08 @0,-0.32,0.22 m=cell_orange parent=gun
box muzzle_cap 0.64,0.66,0.22 @0,0.18,1.12 m=dark parent=gun
box muzzle_dot 0.22,0.22,0.08 @0,0.18,1.22 m=core_red parent=gun
cam @-3.05,0.46,3.05 -> 0.0,0.04,0.08 fov=39 roll=3"#),

        "armory_263" => Some(r#"clear; env icon
mat ice_blade #28e8ff e=#32ecff ei=0.95 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,!#d6ffff,!#46f4ff,!#0cc4f0,#0678b8|00000000/11222211/12211221/22111122/23222232/33322333/34333343/00000000
mat ice_core #c8ffff e=#c8ffff ei=1.0 shade=unlit bloom=0 outline=0.012
mat gold_guard #f4bc22 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#ffe678,#f4bc22,#b2700c|000000/111111/222222*2/333333/000000
mat hilt_blue #1e3ec0 shade=unlit bloom=0 outline=0.034
mat gem_bezel #201a14 shade=unlit bloom=0 outline=0.018
mat ruby #f21c2c e=#ff2838 ei=0.9 shade=unlit bloom=0 outline=0.012
pivot sw @0,0,0 r=0,0,-44
box pommel 0.30,0.26,0.26 @0,-1.26,0 m=gold_guard parent=sw
box hilt 0.18,0.62,0.18 @0,-0.84,0 m=hilt_blue parent=sw
extrude guard_body -0.60,-0.12;0.60,-0.12;0.50,0.14;0.24,0.10;-0.24,0.10;-0.50,0.14 0.24 @0,-0.44,0 m=gold_guard parent=sw
box gem_ring 0.28,0.28,0.28 @0,-0.44,0 m=gem_bezel parent=sw
box gem 0.18,0.18,0.32 @0,-0.44,0 m=ruby parent=sw
extrude blade_main -0.24,-0.32;0.24,-0.32;0.34,0.26;0.30,0.92;0.20,1.42;0.0,1.76;-0.20,1.42;-0.30,0.92;-0.34,0.26 0.14 @0,0.0,0 m=ice_blade parent=sw
box blade_ridge 0.14,1.52,0.18 @0,0.62,0 m=ice_core parent=sw
cam @0.0,0.12,4.15 -> 0.0,0.12,0.0 fov=38 roll=0"#),

        "armory_342" => Some(r#"clear; env icon
mat slate #424a58 shade=unlit bloom=0 outline=0.038 tex=px:#09080e,#8892a4,#4e5868,#282e38|000000/111111/222222*2/333333/000000
mat silver #c2ccd8 shade=unlit bloom=0 outline=0.034
mat gold_trim #f2bc20 shade=unlit bloom=0 outline=0.034
mat rail_red #ea2424 e=#ff2e2e ei=0.9 shade=unlit bloom=0 outline=0.026 tex=px:#09080e,!#ff4844,#b81214,#1a1d24|00000000/11311311/11311311/22322322/00000000
mat optic_c #38e4ff e=#38e4ff ei=0.9 shade=unlit bloom=0 outline=0.022
pivot gun @0,0,0 r=-26,0,0
box stock 0.36,0.52,0.76 @0,-0.22,-1.36 m=slate parent=gun
box grip 0.24,0.54,0.28 @0,-0.52,-0.82 r=16,0,0 m=slate parent=gun
box body_main 0.44,0.52,1.92 @0,0.04,0.06 m=slate parent=gun
box rail_top 0.48,0.14,1.88 @0,0.32,0.12 m=gold_trim parent=gun
box rail_red_l 0.50,0.18,1.72 @0,0.04,0.18 m=rail_red parent=gun
box rail_bot 0.38,0.18,1.52 @0,-0.22,0.22 m=silver parent=gun
box muzzle 0.36,0.34,0.34 @0,0.06,1.16 m=rail_red parent=gun
box scope_m 0.22,0.18,0.48 @0,0.44,-0.32 m=slate parent=gun
cyl scope_b 0.22,0.22,0.74,10 @0,0.68,-0.26 r=90,0,0 m=slate parent=gun
cyl scope_ring 0.26,0.26,0.18,10 @0,0.68,0.14 r=90,0,0 m=gold_trim parent=gun
cyl scope_lens 0.17,0.17,0.06,10 @0,0.68,0.24 r=90,0,0 m=optic_c parent=gun
cam @-3.30,0.48,3.25 -> 0.0,0.06,0.05 fov=38 roll=4"#),

        "armory_345" => Some(r#"clear; env icon
mat royal_red #dc2424 shade=unlit bloom=0 outline=0.040 tex=px:#09080e,#ff4a44,#dc2424,#8e1010,#f4c428|00000000/11444411/24222242/22244222/33444433/00000000
mat royal_gold #f4be22 shade=unlit bloom=0 outline=0.038 tex=px:#09080e,#ffe468,#f4be22,#a86c08|000000/111111/222222*2/333333/000000
mat iron #464e5c shade=unlit bloom=0 outline=0.038
mat core_glow #ff3418 e=#ff421c ei=1.1 shade=unlit bloom=0 outline=0.026
pivot gun @0,0,0 r=-24,0,0
box rear_tower 0.72,0.88,0.72 @0,0.22,-0.78 m=royal_red parent=gun
box tower_trim 0.78,0.18,0.78 @0,0.58,-0.78 m=royal_gold parent=gun
box body_mid 0.64,0.66,0.92 @0,0.06,0.02 m=iron parent=gun
box crest 0.70,0.42,0.46 @0,0.06,0.02 m=royal_gold parent=gun
box barrel 0.48,0.48,0.96 @0,0.16,0.86 m=iron parent=gun
box band1 0.56,0.56,0.16 @0,0.16,0.62 m=royal_gold parent=gun
box band2 0.56,0.56,0.16 @0,0.16,1.08 m=royal_gold parent=gun
box muzzle_core 0.32,0.32,0.10 @0,0.16,1.34 m=core_glow parent=gun
box leg_l 0.24,0.64,0.32 @-0.30,-0.52,-0.16 r=0,0,-16 m=royal_gold parent=gun
box leg_r 0.24,0.64,0.32 @0.30,-0.52,-0.16 r=0,0,16 m=royal_gold parent=gun
box grip 0.28,0.58,0.30 @0,-0.48,-0.74 r=16,0,0 m=iron parent=gun
cam @-3.05,0.50,3.10 -> 0.0,0.04,0.08 fov=39 roll=3"#),

        "armory_390" => Some(r#"clear; env icon
mat navy #243652 shade=unlit bloom=0 outline=0.036 tex=px:#09080e,#48648e,#263854,#141e30|000000/111111/222222*2/333333/000000
mat silver #c4d2e4 shade=unlit bloom=0 outline=0.034 tex=px:#09080e,#eef5ff,#c0cee0,#7a8aa0|000000/111111/222222*2/333333/000000
mat accent_red #e6262e shade=unlit bloom=0 outline=0.028
mat optic_blue #3ca4ff e=#48b8ff ei=0.9 shade=unlit bloom=0 outline=0.024
pivot gun @0,0,0 r=-28,0,0
box stock_t 0.24,0.22,0.86 @0,-0.02,-1.44 m=navy parent=gun
box stock_b 0.24,0.34,0.44 @0,-0.24,-1.64 m=navy parent=gun
box grip 0.20,0.48,0.24 @0,-0.38,-0.88 r=18,0,0 m=navy parent=gun
box receiver 0.30,0.40,1.22 @0,0.06,-0.34 m=navy parent=gun
box side_red 0.34,0.16,0.54 @0,0.04,-0.34 m=accent_red parent=gun
box mag 0.20,0.44,0.30 @0,-0.34,-0.22 r=8,0,0 m=silver parent=gun
box shroud 0.26,0.30,1.18 @0,0.12,0.82 m=silver parent=gun
box vent1 0.30,0.14,0.14 @0,0.12,0.54 m=accent_red parent=gun
box vent2 0.30,0.14,0.14 @0,0.12,0.86 m=accent_red parent=gun
box vent3 0.30,0.14,0.14 @0,0.12,1.18 m=accent_red parent=gun
box barrel 0.14,0.14,0.92 @0,0.14,1.76 m=navy parent=gun
box brake 0.20,0.22,0.24 @0,0.14,2.24 m=navy parent=gun
box scope_m 0.14,0.16,0.54 @0,0.32,-0.30 m=navy parent=gun
box scope_b 0.24,0.24,0.82 @0,0.48,-0.24 m=navy parent=gun
box scope_f 0.30,0.30,0.22 @0,0.48,0.22 m=optic_blue parent=gun
cam @-3.65,0.46,3.55 -> 0.0,0.06,0.18 fov=38 roll=4"#),

        "lucky_clover" => Some(r#"clear; env icon
mat leaf_hi #4aff26 e=#44ff20 ei=0.55 shade=unlit bloom=0.30 outline=0.042 tex=px:#082806,#b8ff58,#4aff26,#1ed414,#0d880a|00000000/11111111/22222222*2/33333333*2/44444444/00000000
mat leaf_mid #24e216 e=#22d814 ei=0.40 shade=unlit bloom=0.20 outline=0.040
mat leaf_core #d8ff64 e=#d8ff64 ei=0.95 shade=unlit bloom=0.40 outline=0.014
mat stem #169810 shade=unlit bloom=0 outline=0.036
pivot cl @0,0.06,0 r=0,0,8
sphere l1a 0.56,14 @-0.46,0.52,0.0 s=1.0,1.08,0.48 m=leaf_hi parent=cl
sphere l1b 0.44,12 @-0.18,0.68,0.02 s=1.0,1.0,0.46 m=leaf_hi parent=cl
sphere l2a 0.56,14 @0.46,0.52,0.0 s=1.0,1.08,0.48 m=leaf_hi parent=cl
sphere l2b 0.44,12 @0.18,0.68,0.02 s=1.0,1.0,0.46 m=leaf_hi parent=cl
sphere l3a 0.56,14 @-0.48,-0.32,0.0 s=1.08,0.96,0.48 m=leaf_mid parent=cl
sphere l3b 0.44,12 @-0.22,-0.54,0.02 s=1.0,1.0,0.46 m=leaf_mid parent=cl
sphere l4a 0.56,14 @0.48,-0.32,0.0 s=1.08,0.96,0.48 m=leaf_mid parent=cl
sphere l4b 0.44,12 @0.22,-0.54,0.02 s=1.0,1.0,0.46 m=leaf_mid parent=cl
sphere core 0.36,12 @0,0.08,0.12 s=1.0,1.0,0.52 m=leaf_core parent=cl
box stem_a 0.20,0.62,0.20 @0.02,-0.88,-0.04 r=0,0,-12 m=stem parent=cl
box stem_b 0.22,0.34,0.20 @0.16,-1.18,-0.04 r=0,0,-32 m=stem parent=cl
cam @0.0,0.06,3.55 -> 0.0,0.0,0.0 fov=38 roll=0"#),

        "shop_basket" => Some(r#"clear; env icon
mat red_body #ef202c shade=unlit bloom=0 outline=0.044 tex=px:#20060a,#ff585c,#ef202c,#b8121c,#740810|00000000/11111111/22222222*2/33333333*2/44444444/00000000
mat red_rim #ff4048 shade=unlit bloom=0 outline=0.042
mat slit #6e0a12 shade=unlit bloom=0 outline=0.016
mat handle_dark #3a4052 shade=unlit bloom=0 outline=0.038
pivot bk @0,-0.08,0 r=10,-28,4
box base 1.32,0.84,0.94 @0,-0.22,0 m=red_body parent=bk
box rim 1.56,0.24,1.14 @0,0.28,0 m=red_rim parent=bk
box slit1 0.14,0.48,0.98 @-0.38,-0.20,0 m=slit parent=bk
box slit2 0.14,0.48,0.98 @0.0,-0.20,0 m=slit parent=bk
box slit3 0.14,0.48,0.98 @0.38,-0.20,0 m=slit parent=bk
box h_l 0.16,0.66,0.16 @-0.56,0.62,0.0 r=0,0,-16 m=handle_dark parent=bk
box h_r 0.16,0.66,0.16 @0.56,0.62,0.0 r=0,0,16 m=handle_dark parent=bk
box h_top 0.96,0.18,0.18 @0,0.92,0.0 m=handle_dark parent=bk
cam @0.0,0.42,3.45 -> 0.0,0.10,0.0 fov=38 roll=0"#),

        _ => None,
    }
}
