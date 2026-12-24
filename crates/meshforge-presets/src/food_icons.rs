// Stylized Cartoon 3D Simulator Icons (Apple, Bananas, Cookie, Blueberries, Gold Coin, Hotbar Sword)
// Authored with bold cel-ink outlines & glossy highlights for crisp transparent-alpha Roblox Store icons.

pub fn get_dsl(key: &str) -> Option<&'static str> {
    match key {
        "food_apple" => Some(r#"clear; env studio
light key dir @4,7,7 c=#ffffff i=1.55
light rim dir @-5,-2,5 c=#ff8090 i=0.70
mat apple_red #f01830 r=0.16 m=0.04 e=#c40a1e ei=0.18 outline=0.068
mat shine #ffffff r=0.04 m=0.0 e=#ffffff ei=0.90
mat stem_br #5c3317 r=0.60 m=0.02 outline=0.056
mat leaf_g #3ae61e r=0.26 m=0.04 e=#20b010 ei=0.20 outline=0.062
pivot ap @0,-0.08,0 r=8,-14,-6
sphere lobe_l 0.72,20 @-0.24,0.02,0 s=0.94,1.08,0.90 m=apple_red parent=ap
sphere lobe_r 0.72,20 @0.24,0.02,0 s=0.94,1.08,0.90 m=apple_red parent=ap
sphere bot 0.58,18 @0,-0.24,0 s=1.20,0.86,0.90 m=apple_red parent=ap
sphere hi 0.16,12 @-0.38,0.36,0.52 s=0.85,1.35,0.4 m=shine parent=ap
cyl stem 0.10,0.07,0.50,10 @0.02,0.86,0 r=0,0,-14 m=stem_br parent=ap
sphere leaf 0.38,14 @0.38,0.88,0.08 s=1.38,0.60,0.30 r=0,0,28 m=leaf_g parent=ap
cam @0.0,0.12,3.25 -> 0.0,0.06,0.0 fov=38 roll=0"#),

        "food_bananas" => Some(r#"clear; env studio
light key dir @4,7,7 c=#ffffff i=1.55
light rim dir @-4,-2,5 c=#ffe866 i=0.72
mat ban_hi #ffe428 r=0.20 m=0.04 e=#e8a800 ei=0.18 outline=0.064
mat ban_mid #ffbc14 r=0.24 m=0.04 e=#d48800 ei=0.14 outline=0.064
mat ban_lo #f09c0c r=0.28 m=0.04 outline=0.064
mat ban_tip #4a2a12 r=0.55 m=0.02 outline=0.040
mat crown_g #4ce022 r=0.32 m=0.04 e=#22a810 ei=0.16 outline=0.056
pivot bn @0.05,-0.04,0 r=4,-12,4
# Front bright banana arc (5 curved segments forming clean crescent!)
sphere a1 0.22,14 @0.50,0.56,0.22 s=0.95,1.25,0.90 r=0,0,-12 m=ban_hi parent=bn
sphere a2 0.28,14 @0.52,0.18,0.24 s=1.0,1.28,0.92 r=0,0,18 m=ban_hi parent=bn
sphere a3 0.29,14 @0.26,-0.22,0.24 s=1.05,1.25,0.92 r=0,0,46 m=ban_hi parent=bn
sphere a4 0.26,14 @-0.16,-0.46,0.22 s=1.05,1.22,0.90 r=0,0,72 m=ban_hi parent=bn
sphere a5 0.19,12 @-0.58,-0.48,0.18 s=0.95,1.25,0.85 r=0,0,92 m=ban_hi parent=bn
sphere atip 0.10,10 @-0.78,-0.44,0.18 m=ban_tip parent=bn
# Middle banana arc (shifted slightly up-left)
sphere b1 0.21,14 @0.42,0.62,0.0 s=0.95,1.22,0.88 r=0,0,-8 m=ban_mid parent=bn
sphere b2 0.27,14 @0.38,0.26,0.0 s=1.0,1.25,0.90 r=0,0,22 m=ban_mid parent=bn
sphere b3 0.28,14 @0.10,-0.08,0.0 s=1.05,1.22,0.90 r=0,0,50 m=ban_mid parent=bn
sphere b4 0.24,14 @-0.30,-0.26,0.0 s=1.02,1.20,0.88 r=0,0,76 m=ban_mid parent=bn
sphere b5 0.17,12 @-0.70,-0.24,-0.02 s=0.92,1.22,0.82 r=0,0,96 m=ban_mid parent=bn
sphere btip 0.09,10 @-0.88,-0.18,-0.02 m=ban_tip parent=bn
# Back top banana arc
sphere c1 0.20,14 @0.32,0.64,-0.22 s=0.92,1.20,0.86 r=0,0,-4 m=ban_lo parent=bn
sphere c2 0.25,14 @0.24,0.34,-0.22 s=0.98,1.22,0.88 r=0,0,26 m=ban_lo parent=bn
sphere c3 0.25,14 @-0.06,0.08,-0.22 s=1.02,1.20,0.88 r=0,0,56 m=ban_lo parent=bn
sphere c4 0.21,14 @-0.44,-0.02,-0.20 s=0.98,1.18,0.86 r=0,0,82 m=ban_lo parent=bn
sphere c5 0.15,12 @-0.78,0.04,-0.18 s=0.88,1.18,0.80 r=0,0,100 m=ban_lo parent=bn
sphere ctip 0.08,10 @-0.94,0.10,-0.18 m=ban_tip parent=bn
# Green chunky top stem crown connecting all 3 bananas
cyl stem 0.18,0.22,0.34,12 @0.42,0.84,0.0 r=0,0,-18 m=crown_g parent=bn
cam @0.0,0.08,3.25 -> -0.08,0.06,0.0 fov=38 roll=0"#),

        "food_cookie" => Some(r#"clear; env studio
light key dir @4,7,7 c=#ffffff i=1.50
light rim dir @-4,-2,5 c=#ffbe70 i=0.65
mat dough #c97a36 r=0.52 m=0.02 e=#8a4814 ei=0.14 outline=0.060
mat crust #a85c22 r=0.58 m=0.02 outline=0.056
mat chip #3a1c0e r=0.28 m=0.04 outline=0.026
pivot ck @0,0,0 r=18,-18,8
cyl base 0.84,0.86,0.34,18 @0,0,0 r=90,0,0 m=dough parent=ck
sphere bump1 0.36,12 @0.56,0.38,0.02 s=1.0,1.0,0.48 m=dough parent=ck
sphere bump2 0.34,12 @-0.58,0.34,0.02 s=1.0,1.0,0.48 m=dough parent=ck
sphere bump3 0.36,12 @0.48,-0.46,0.02 s=1.0,1.0,0.48 m=crust parent=ck
sphere bump4 0.35,12 @-0.50,-0.44,0.02 s=1.0,1.0,0.48 m=crust parent=ck
sphere bump5 0.34,12 @0.02,0.62,0.02 s=1.0,1.0,0.48 m=dough parent=ck
sphere bump6 0.34,12 @0.0,-0.62,0.02 s=1.0,1.0,0.48 m=crust parent=ck
sphere ch1 0.15,10 @-0.30,0.28,0.18 s=1.1,0.9,0.55 m=chip parent=ck
sphere ch2 0.16,10 @0.26,0.34,0.18 s=1.0,1.1,0.55 m=chip parent=ck
sphere ch3 0.17,10 @0.04,-0.04,0.19 s=1.1,1.0,0.55 m=chip parent=ck
sphere ch4 0.14,10 @-0.44,-0.16,0.18 s=1.0,1.1,0.55 m=chip parent=ck
sphere ch5 0.15,10 @0.42,-0.18,0.18 s=1.1,0.9,0.55 m=chip parent=ck
sphere ch6 0.14,10 @-0.14,-0.46,0.18 s=1.1,0.9,0.55 m=chip parent=ck
sphere ch7 0.13,10 @0.22,-0.46,0.18 s=0.9,1.1,0.55 m=chip parent=ck
cam @0.0,0.08,3.25 -> 0.0,0.0,0.0 fov=38 roll=0"#),

        "food_blueberries" => Some(r#"clear; env studio
light key dir @4,7,7 c=#ffffff i=1.55
light rim dir @-4,-2,5 c=#78a8ff i=0.75
mat berry_hi #4a6aff r=0.16 m=0.05 e=#2838c8 ei=0.22 outline=0.068
mat berry_lo #3246d8 r=0.20 m=0.05 e=#1c2498 ei=0.18 outline=0.068
mat crown_dk #182268 r=0.45 m=0.02 outline=0.026
mat leaf_g #34e830 r=0.24 m=0.04 e=#18b018 ei=0.20 outline=0.060
mat shine #d8eeff r=0.04 m=0.0 e=#ffffff ei=0.88
pivot bb @0,-0.04,0 r=10,-16,4
sphere b1 0.54,18 @-0.38,-0.16,0.16 m=berry_hi parent=bb
sphere b2 0.52,18 @0.34,-0.24,0.22 m=berry_lo parent=bb
sphere b3 0.50,18 @0.02,0.36,0.04 m=berry_hi parent=bb
sphere b4 0.44,16 @0.52,0.28,-0.10 m=berry_lo parent=bb
sphere c1 0.14,10 @-0.56,-0.10,0.58 s=1.0,1.0,0.4 m=crown_dk parent=bb
sphere c2 0.13,10 @0.48,-0.32,0.64 s=1.0,1.0,0.4 m=crown_dk parent=bb
sphere s1 0.13,10 @-0.24,0.06,0.62 s=0.9,1.25,0.4 m=shine parent=bb
sphere s2 0.12,10 @0.24,-0.06,0.68 s=0.9,1.25,0.4 m=shine parent=bb
sphere lf1 0.40,14 @0.28,0.82,-0.08 s=1.38,0.64,0.26 r=0,0,38 m=leaf_g parent=bb
sphere lf2 0.30,12 @-0.18,0.76,-0.12 s=1.22,0.56,0.24 r=0,0,-24 m=leaf_g parent=bb
cam @0.0,0.10,3.25 -> 0.04,0.04,0.0 fov=38 roll=0"#),

        "cartoon_coin" => Some(r#"clear; env studio
light key dir @4,7,7 c=#ffffff i=1.50
light rim dir @-5,-2,5 c=#ffbe24 i=0.65
mat gold_rim #ffe024 r=0.18 m=0.30 e=#e89600 ei=0.16 outline=0.064
mat gold_ring #c96e06 r=0.35 m=0.22 outline=0.036
mat gold_face #f59e0b r=0.24 m=0.25 e=#c46c04 ei=0.10
mat shine #fffbe0 r=0.05 m=0.0 e=#ffffff ei=0.80
pivot cn @0,0,0 r=10,-16,0
cyl rim 0.88,0.88,0.24,24 @0,0,0 r=90,0,0 m=gold_rim parent=cn
cyl groove 0.72,0.72,0.27,22 @0,0,0 r=90,0,0 m=gold_ring parent=cn
cyl face 0.60,0.60,0.30,22 @0,0,0 r=90,0,0 m=gold_face parent=cn
box bar 0.22,0.68,0.36 @0,0,0 m=gold_rim parent=cn
sphere hi 0.16,12 @-0.38,0.42,0.18 s=1.2,0.7,0.4 r=0,0,35 m=shine parent=cn
cam @0.0,0.06,3.05 -> 0.0,0.0,0.0 fov=38 roll=0"#),

        "cartoon_sword" => Some(r#"clear; env studio
light key dir @4,7,7 c=#ffffff i=1.55
light rim dir @-4,-2,5 c=#70e4ff i=0.75
mat blade_hi #46d8ff r=0.16 m=0.22 e=#18a8f0 ei=0.26 outline=0.052
mat blade_edge #bfefff r=0.12 m=0.20 e=#80e4ff ei=0.30 outline=0.044
mat guard_g #ffbe18 r=0.22 m=0.35 e=#e08800 ei=0.16 outline=0.048
mat grip_br #8c4a18 r=0.52 m=0.05 outline=0.046
pivot sw @0,0,0 r=8,-14,-44
box blade 0.34,1.34,0.14 @0,0.34,0 m=blade_hi parent=sw
box core 0.14,1.22,0.18 @0,0.34,0 m=blade_edge parent=sw
cone tip 0.24,0.42,4 @0,1.20,0 r=0,45,0 s=1.0,1.0,0.45 m=blade_hi parent=sw
rbox guard 0.78,0.20,0.24,0.04,2 @0,-0.34,0 m=guard_g parent=sw
cyl grip 0.12,0.12,0.52,10 @0,-0.68,0 m=grip_br parent=sw
sphere pommel 0.18,12 @0,-0.98,0 m=guard_g parent=sw
cam @0.0,0.06,3.60 -> 0.0,0.08,0.0 fov=38 roll=0"#),

        _ => None,
    }
}
