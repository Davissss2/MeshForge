// High-craft parametric 3D presets written in ultra-compact MeshForge Micro-DSL

pub fn list_presets() -> Vec<(&'static str, &'static str)> {
    vec![
        ("robot", "Vanguard articulated mech with beveled armor, hands, joints & cyan core"),
        ("temple", "Classical marble rotunda with column capitals, dome & golden astrolabe"),
        ("drone", "Sci-fi recon drone with turbine pods, optic lens & colored light bounce"),
        ("car", "Aerodynamic Catmull-Rom lofted GT supercar with clearcoat & alloy wheels"),
        ("tree", "Ghibli/Pixar stylized cartoon oak tree with SDF roots, boughs & puffy canopy"),
        ("forest", "Stylized cartoon diorama with oak, sakura blossom tree, pine & mushrooms"),
        ("csg_vault", "Precision CSG-carved titanium quantum core block (multi-axis booleans)"),
        ("sword", "Runic broadsword with golden crossguard, leather hilt & brushed steel blade"),
        ("house", "Stylized brick cottage with pitched roof, chimney and warm glowing windows"),
        ("chair", "Beveled oak & fabric studio chair"),
        ("table", "Walnut & brushed steel modern desk"),
        ("rocket", "Retro metallic space rocket with porthole, fins & thruster bloom"),
        ("crate", "Industrial sci-fi cargo crate with beveled frame & glowing core"),
        ("island", "Floating procedural terrain island with rock base and trees"),
        ("lamp", "Articulated brass desk lamp with warm glowing bulb"),
        ("mug", "Lathe-turned ceramic coffee mug with smooth Catmull-Rom handle"),
        ("chess_pawn", "Lathe-turned polished marble chess pawn"),
        ("vfx_fireball", "AAA layered VFX inferno fireball: flowmap distortion + flames + Voronoi plasma + interval shockwave"),
        ("vfx_slash", "AAA action-RPG sword slash VFX: layered crescent ribbon + dissolve edge glow + interval impact ring"),
        ("vfx_portal", "AAA arcane dimensional portal: polar-UV vortex + Voronoi caustics + interval energy rings"),
        ("hero_rig", "Rigged AAA warrior character with 19-bone humanoid skeleton, auto-skinning, slash anim & sword VFX"),
    ]
}

pub fn get_preset_dsl(name: &str) -> Option<&'static str> {
    match name.trim().to_lowercase().as_str() {
        "robot" => Some(r#"clear; env studio
light key dir @5,9,6 c=#fff3e2 i=1.45
light rim dir @-6,4,-5 c=#68b8ff i=0.95
light core_pt point @0,2.0,0.85 c=#00e8ff i=1.1
mat armor #c8d2de r=0.26 m=0.86 tex=brushed:#d2dce8,#9aa6b4,s=3,b=0.14
mat dark #252b34 r=0.38 m=0.65 tex=carbon:#2b323d,#1c2129,s=2,b=0.14
mat accent #de5b1e r=0.28 m=0.35
mat visor #00f2ff r=0.08 m=0.1 e=#00e8ff ei=3.0
mat gold #e0b244 r=0.22 m=0.94
# Pedestal + Pelvis + Waist Pistons
rcyl ped 1.22,1.32,0.14,0.03,44 @0,0.07,0 m=dark
torus ped_ring 1.24,0.02,12,48 @0,0.14,0 m=gold
rbox pelvis 0.84,0.34,0.56,0.06,3 @0,1.18,0 m=dark
rcyl waist 0.27,0.24,0.28,0.03,24 @0,1.42,0 m=dark
cyl pist_l 0.04,0.04,0.3,12 @-0.28,1.42,0.12 m=gold
cyl pist_r 0.04,0.04,0.3,12 @0.28,1.42,0.12 m=gold
# Layered Chest Armor + Arc Reactor
rbox chest 1.22,0.92,0.78,0.1,3 @0,1.95,0 m=armor
rbox chest_plate 0.9,0.62,0.14,0.04,3 @0,1.98,0.38 m=accent
rbox buckle 0.28,0.14,0.14,0.03,2 @0,1.18,0.26 m=gold
torus core_ring 0.19,0.042,14,32 @0,2.0,0.46 r=90,0,0 m=gold
sphere core_glow 0.135 @0,2.0,0.45 m=visor
rbox pack 0.78,0.72,0.34,0.06,3 @0,1.95,-0.52 m=dark
rcyl thr_l 0.11,0.14,0.18,0.02,20 @-0.22,1.62,-0.68 r=-15,0,0 m=gold
rcyl thr_r 0.11,0.14,0.18,0.02,20 @0.22,1.62,-0.68 r=-15,0,0 m=gold
# Sculpted Head & Visor
rcyl neck 0.17,0.21,0.22,0.03,20 @0,2.5,0 m=dark
rbox head 0.82,0.56,0.68,0.1,3 @0,2.85,0.02 m=armor
rbox crest 0.16,0.1,0.62,0.03,2 @0,3.14,-0.02 m=accent
rbox visor_frame 0.72,0.24,0.1,0.03,2 @0,2.86,0.34 m=dark
rbox eye 0.62,0.14,0.08,0.03,2 @0,2.86,0.37 m=visor
rcyl ear_l 0.12,0.12,0.12,0.02,20 @-0.44,2.86,0 r=0,0,90 m=gold
rcyl ear_r 0.12,0.12,0.12,0.02,20 @0.44,2.86,0 r=0,0,90 m=gold
cyl ant 0.02,0.03,0.32,12 @0.24,3.26,-0.1 m=dark
sphere ant_tip 0.055 @0.24,3.44,-0.1 m=visor
# Articulated Shoulders, Arms & Claws
rbox sh_l 0.44,0.36,0.48,0.07,3 @-0.84,2.24,0 r=0,0,16 m=accent
rbox sh_r 0.44,0.36,0.48,0.07,3 @0.84,2.24,0 r=0,0,-16 m=accent
rcyl uarm_l 0.14,0.12,0.56,0.02,20 @-0.88,1.8,0 r=0,0,8 m=dark
rcyl uarm_r 0.14,0.12,0.56,0.02,20 @0.88,1.8,0 r=0,0,-8 m=dark
sphere elb_l 0.14 @-0.93,1.5,0.04 m=gold
sphere elb_r 0.14 @0.93,1.5,0.04 m=gold
rbox farm_l 0.27,0.48,0.29,0.05,3 @-0.94,1.24,0.14 r=-18,0,4 m=armor
rbox farm_r 0.27,0.48,0.29,0.05,3 @0.94,1.24,0.14 r=-18,0,-4 m=armor
rcyl wrist_l 0.1,0.1,0.08,0.02,16 @-0.95,0.97,0.22 r=-18,0,0 m=gold
rcyl wrist_r 0.1,0.1,0.08,0.02,16 @0.95,0.97,0.22 r=-18,0,0 m=gold
rbox hand_l 0.18,0.16,0.22,0.04,2 @-0.95,0.88,0.26 r=-18,0,0 m=dark
rbox hand_r 0.18,0.16,0.22,0.04,2 @0.95,0.88,0.26 r=-18,0,0 m=dark
# Articulated Legs, Knee Guards & Armored Boots
rcyl thigh_l 0.19,0.16,0.52,0.03,20 @-0.32,0.88,0 m=armor
rcyl thigh_r 0.19,0.16,0.52,0.03,20 @0.32,0.88,0 m=armor
rcyl knee_l 0.11,0.11,0.2,0.02,20 @-0.32,0.62,0.02 r=0,0,90 m=gold
rcyl knee_r 0.11,0.11,0.2,0.02,20 @0.32,0.62,0.02 r=0,0,90 m=gold
rbox kguard_l 0.24,0.22,0.12,0.04,2 @-0.32,0.62,0.17 m=accent
rbox kguard_r 0.24,0.22,0.12,0.04,2 @0.32,0.62,0.17 m=accent
rbox shin_l 0.28,0.44,0.32,0.05,3 @-0.32,0.4,0 m=dark
rbox shin_r 0.28,0.44,0.32,0.05,3 @0.32,0.4,0 m=dark
rbox foot_l 0.36,0.16,0.56,0.04,3 @-0.32,0.22,0.1 m=accent
rbox foot_r 0.36,0.16,0.56,0.04,3 @0.32,0.22,0.1 m=accent
cam @4.3,2.55,5.8 -> 0,1.72,0 fov=38"#),

        "temple" => Some(r#"clear; env sunset
light sun dir @6,7,5 c=#ffdcba i=1.55
light sky dir @-5,6,-6 c=#78a6ff i=0.72
light orb_pt point @0,2.08,0 c=#ffaa33 i=2.2
mat marble #cfc7ba r=0.34 m=0.04 tex=marble:#d6cfc3,#9d9384,s=2,b=0.22
mat stone #b0a698 r=0.68 m=0.04 tex=plaster:#bcb3a6,#867d70,s=3,b=0.32
mat gold #e8b844 r=0.2 m=0.94 tex=brushed:#efc24e,#b88c24,s=3,b=0.14
mat sun_core #ffdd88 r=0.1 m=0.1 e=#ffaa22 ei=3.2
# Stepped circular stylobate (flat caps fixed!)
rcyl step1 3.3,3.45,0.22,0.04,48 @0,0.11,0 m=stone; mod step1 uv:box,0.4
rcyl step2 2.95,3.05,0.22,0.04,48 @0,0.33,0 m=marble; mod step2 uv:box,0.4
rcyl step3 2.6,2.7,0.22,0.04,48 @0,0.55,0 m=marble; mod step3 uv:box,0.4
# 8 Classical columns with unique rotated marble & capitals
rcyl c1 0.16,0.2,2.4,0.03,24 @2.15,1.88,0 r=0,17,0 m=marble; mod c1 uv:box,0.45
rbox b1 0.48,0.14,0.48,0.03,2 @2.15,0.72,0 m=stone; rbox k1 0.48,0.14,0.48,0.03,2 @2.15,3.08,0 m=stone
rcyl c2 0.16,0.2,2.4,0.03,24 @1.52,1.88,1.52 r=0,73,0 m=marble; mod c2 uv:box,0.45
rbox b2 0.48,0.14,0.48,0.03,2 @1.52,0.72,1.52 r=0,45,0 m=stone; rbox k2 0.48,0.14,0.48,0.03,2 @1.52,3.08,1.52 r=0,45,0 m=stone
rcyl c3 0.16,0.2,2.4,0.03,24 @0,1.88,2.15 r=0,131,0 m=marble; mod c3 uv:box,0.45
rbox b3 0.48,0.14,0.48,0.03,2 @0,0.72,2.15 m=stone; rbox k3 0.48,0.14,0.48,0.03,2 @0,3.08,2.15 m=stone
rcyl c4 0.16,0.2,2.4,0.03,24 @-1.52,1.88,1.52 r=0,197,0 m=marble; mod c4 uv:box,0.45
rbox b4 0.48,0.14,0.48,0.03,2 @-1.52,0.72,1.52 r=0,45,0 m=stone; rbox k4 0.48,0.14,0.48,0.03,2 @-1.52,3.08,1.52 r=0,45,0 m=stone
rcyl c5 0.16,0.2,2.4,0.03,24 @-2.15,1.88,0 r=0,241,0 m=marble; mod c5 uv:box,0.45
rbox b5 0.48,0.14,0.48,0.03,2 @-2.15,0.72,0 m=stone; rbox k5 0.48,0.14,0.48,0.03,2 @-2.15,3.08,0 m=stone
rcyl c6 0.16,0.2,2.4,0.03,24 @-1.52,1.88,-1.52 r=0,293,0 m=marble; mod c6 uv:box,0.45
rbox b6 0.48,0.14,0.48,0.03,2 @-1.52,0.72,-1.52 r=0,45,0 m=stone; rbox k6 0.48,0.14,0.48,0.03,2 @-1.52,3.08,-1.52 r=0,45,0 m=stone
rcyl c7 0.16,0.2,2.4,0.03,24 @0,1.88,-2.15 r=0,317,0 m=marble; mod c7 uv:box,0.45
rbox b7 0.48,0.14,0.48,0.03,2 @0,0.72,-2.15 m=stone; rbox k7 0.48,0.14,0.48,0.03,2 @0,3.08,-2.15 m=stone
rcyl c8 0.16,0.2,2.4,0.03,24 @1.52,1.88,-1.52 r=0,59,0 m=marble; mod c8 uv:box,0.45
rbox b8 0.48,0.14,0.48,0.03,2 @1.52,0.72,-1.52 r=0,45,0 m=stone; rbox k8 0.48,0.14,0.48,0.03,2 @1.52,3.08,-1.52 r=0,45,0 m=stone
# Entablature & Smooth Multi-Point Pantheon Dome
torus frieze 2.18,0.2,16,48 @0,3.25,0 m=marble; mod frieze uv:box,0.4
rcyl cornice 2.58,2.45,0.22,0.04,48 @0,3.44,0 m=stone; mod cornice uv:box,0.35
lathe dome 0,4.62;0.28,4.6;0.58,4.55;0.88,4.46;1.18,4.34;1.46,4.18;1.72,3.99;1.94,3.78;2.12,3.56;2.24,3.52;0,3.52 56 @0,0,0 m=marble; mod dome uv:box,0.35
rcyl finial 0.11,0.22,0.36,0.03,24 @0,4.78,0 m=gold
# Center Altar + Unobstructed Golden Astrolabe
rcyl altar 0.54,0.68,0.46,0.04,32 @0,0.88,0 m=stone
torus ring1 0.82,0.048,14,40 @0,2.08,0 r=28,15,0 m=gold; anim ring1 ry=40
torus ring2 0.64,0.042,14,36 @0,2.08,0 r=-42,0,30 m=gold; anim ring2 rx=55
torus ring3 0.46,0.036,12,32 @0,2.08,0 r=65,25,-20 m=gold; anim ring3 rz=65
sphere orb 0.25 @0,2.08,0 m=sun_core; anim orb bob=0.08
cam @3.8,3.4,8.9 -> 0,2.25,0 fov=39"#),

        "drone" => Some(r#"clear; env neon
light key dir @5,8,6 c=#e2f0ff i=1.45
light rim dir @-6,3,-5 c=#ff4da6 i=1.0
light cyan_pt point @0,1.62,1.5 c=#00e8ff i=1.5
light rear_pt point @0,1.62,-1.1 c=#ff6622 i=1.4
mat hull #ccd6e2 r=0.24 m=0.86 tex=brushed:#d8e2ee,#9aa6b6,s=3,b=0.14
mat carbon #242b38 r=0.34 m=0.58 tex=carbon:#364052,#161b23,s=3,b=0.16
mat gold #e5b646 r=0.2 m=0.95
mat cyan #00f0ff r=0.08 m=0.1 e=#00e8ff ei=3.2
mat orange #ff6a22 r=0.1 m=0.1 e=#ff5500 ei=2.8
# Central Sculpted Body + Armored Hood + Optic Eye
sphere body 0.76,36,24 @0,1.62,0 s=1.08,0.84,1.14 m=carbon
torus eq_ring 0.84,0.055,16,44 @0,1.62,0 m=hull
rbox top_hood 0.94,0.26,1.12,0.1,3 @0,2.12,-0.05 m=hull
rbox fin_top 0.08,0.22,0.62,0.02,2 @0,2.34,-0.16 m=carbon
rcyl lens_house 0.34,0.4,0.28,0.04,32 @0,1.62,0.78 r=90,0,0 m=hull
torus lens_glow 0.29,0.032,12,32 @0,1.62,0.92 r=90,0,0 m=cyan
sphere lens_glass 0.23 @0,1.62,0.86 m=carbon
sphere pupil 0.085 @0,1.62,1.03 m=cyan
# Twin Ducted Turbine Nacelles with Fan Blades & Intake Bezels
rbox strut_l 0.65,0.14,0.24,0.04,2 @-1.0,1.62,-0.06 m=carbon
rbox strut_r 0.65,0.14,0.24,0.04,2 @1.0,1.62,-0.06 m=carbon
rcyl pod_l 0.28,0.26,0.88,0.05,28 @-1.42,1.62,-0.08 r=90,0,0 m=hull
rcyl pod_r 0.28,0.26,0.88,0.05,28 @1.42,1.62,-0.08 r=90,0,0 m=hull
torus in_l 0.26,0.045,12,28 @-1.42,1.62,0.35 r=90,0,0 m=carbon
torus in_r 0.26,0.045,12,28 @1.42,1.62,0.35 r=90,0,0 m=carbon
cone spin_l 0.11,0.24,20 @-1.42,1.62,0.45 r=90,0,0 m=gold
cone spin_r 0.11,0.24,20 @1.42,1.62,0.45 r=90,0,0 m=gold
torus ring_l 0.18,0.022,10,24 @-1.42,1.62,0.38 r=90,0,0 m=cyan
torus ring_r 0.18,0.022,10,24 @1.42,1.62,0.38 r=90,0,0 m=cyan
torus ion_l 0.22,0.045,12,28 @-1.42,1.62,-0.52 r=90,0,0 m=orange
torus ion_r 0.22,0.045,12,28 @1.42,1.62,-0.52 r=90,0,0 m=orange
# Symmetric Catmull-Rom Conduits + Comms Mast
tube cable_l -0.44,1.34,0;-0.88,1.26,-0.04;-1.38,1.42,-0.08 0.035 14 @0,0,0 m=gold
tube cable_r 0.44,1.34,0;0.88,1.26,-0.04;1.38,1.42,-0.08 0.035 14 @0,0,0 m=gold
rcyl dish_base 0.14,0.2,0.12,0.03,20 @0,2.28,-0.22 m=gold
cyl ant 0.02,0.03,0.48,12 @0,2.56,-0.22 m=hull
sphere ant_orb 0.065 @0,2.82,-0.22 m=cyan
cam @3.5,2.3,4.2 -> 0,1.68,0 fov=38"#),

        "car" => Some(r#"clear; env studio
light key dir @5,9,6 c=#fff7ec i=1.6
light rim dir @-6,4,-5 c=#6eb6ff i=1.0
mat paint #920b1a r=0.12 m=0.78 cc=1.0
mat glass #080d14 r=0.04 m=0.35 cc=1.0
mat carbon #1c2028 r=0.35 m=0.45 tex=carbon:#242933,#161a20,s=2,b=0.1
mat dark #0c0e12 r=0.85 m=0.1
mat tire #15171b r=0.84 m=0.05
mat rim #e4eaf2 r=0.12 m=0.96 cc=0.6
mat rotor #8f98a4 r=0.32 m=0.9
mat caliper #ff4518 r=0.25 m=0.4 cc=0.8
mat head #eef9ff r=0.08 e=#ddf6ff ei=3.4
mat tail #ff1828 r=0.08 e=#ff1022 ei=3.2
# Single Continuous Aerodynamic Catmull-Rom Lofted GT Supercar Monocoque!
loft body "-2.22:0,0.34;0.58,0.36;0.84,0.52;0.88,0.74;0.66,0.86;0,0.88;-0.66,0.86;-0.88,0.74;-0.84,0.52;-0.58,0.36|-1.85:0,0.28;0.78,0.3;0.98,0.48;1.02,0.76;0.74,0.92;0,0.94;-0.74,0.92;-1.02,0.76;-0.98,0.48;-0.78,0.3|-1.20:0,0.26;0.84,0.28;1.02,0.5;1.03,0.78;0.76,0.9;0,0.91;-0.76,0.9;-1.03,0.78;-1.02,0.5;-0.84,0.28|-0.25:0,0.25;0.78,0.27;0.91,0.46;0.93,0.74;0.72,0.84;0,0.85;-0.72,0.84;-0.93,0.74;-0.91,0.46;-0.78,0.27|0.65:0,0.25;0.8,0.27;0.94,0.46;0.96,0.74;0.72,0.82;0,0.81;-0.72,0.82;-0.96,0.74;-0.94,0.46;-0.8,0.27|1.38:0,0.26;0.8,0.28;0.97,0.46;0.96,0.72;0.7,0.76;0,0.68;-0.7,0.76;-0.96,0.72;-0.97,0.46;-0.8,0.28|1.98:0,0.27;0.68,0.29;0.85,0.42;0.82,0.58;0.58,0.62;0,0.56;-0.58,0.62;-0.82,0.58;-0.85,0.42;-0.68,0.29|2.26:0,0.28;0.42,0.3;0.58,0.36;0.56,0.44;0.38,0.46;0,0.44;-0.38,0.46;-0.56,0.44;-0.58,0.36;-0.42,0.3" 5 @0,0,0 m=paint
# Flowing Teardrop Coupe Glass Canopy (Lofted smoothly into hood & fastback!)
loft canopy "-1.62:0,0.88;0.52,0.9;0.56,0.94;0.38,0.98;0,0.99;-0.38,0.98;-0.56,0.94;-0.52,0.9|-0.85:0,0.84;0.72,0.88;0.74,1.02;0.56,1.22;0,1.26;-0.56,1.22;-0.74,1.02;-0.72,0.88|-0.05:0,0.82;0.74,0.85;0.75,1.02;0.56,1.24;0,1.28;-0.56,1.24;-0.75,1.02;-0.74,0.85|0.55:0,0.8;0.72,0.82;0.7,0.92;0.52,1.06;0,1.09;-0.52,1.06;-0.7,0.92;-0.72,0.82|1.02:0,0.74;0.58,0.76;0.58,0.79;0.4,0.82;0,0.82;-0.4,0.82;-0.58,0.79;-0.58,0.76" 5 @0,0,0 m=glass
# Carbon Aerodynamics: Flush Splitter, Grille, Attached Mirrors & GT Wing
rbox splitter 1.72,0.055,4.28,0.025,2 @0,0.26,0.02 m=carbon
rbox grille 1.08,0.14,0.14,0.03,2 @0,0.39,2.14 m=dark
rbox vent_l 0.1,0.2,0.62,0.03,2 @-0.9,0.54,-0.32 m=dark
rbox vent_r 0.1,0.2,0.62,0.03,2 @0.9,0.54,-0.32 m=dark
rbox mstalk_l 0.2,0.04,0.07,0.015,2 @-0.84,0.88,0.46 r=0,0,16 m=carbon
rbox mstalk_r 0.2,0.04,0.07,0.015,2 @0.84,0.88,0.46 r=0,0,-16 m=carbon
rbox mir_l 0.2,0.08,0.13,0.03,2 @-0.96,0.92,0.45 r=0,-14,6 m=paint
rbox mir_r 0.2,0.08,0.13,0.03,2 @0.96,0.92,0.45 r=0,14,-6 m=paint
rbox wing 1.84,0.05,0.3,0.02,2 @0,1.16,-2.02 r=6,0,0 m=carbon
rbox strut_l 0.05,0.28,0.2,0.01,2 @-0.58,0.98,-1.96 m=carbon
rbox strut_r 0.05,0.28,0.2,0.01,2 @0.58,0.98,-1.96 m=carbon
# Tucked Inner Wheel Tubs + 4 Detailed Multi-Piece Alloy Wheels + Calipers
cyl well_fl 0.4,0.4,0.24,28 @-0.82,0.37,1.34 r=0,0,90 m=dark
cyl well_fr 0.4,0.4,0.24,28 @0.82,0.37,1.34 r=0,0,90 m=dark
cyl well_rl 0.42,0.42,0.26,28 @-0.84,0.39,-1.28 r=0,0,90 m=dark
cyl well_rr 0.42,0.42,0.26,28 @0.84,0.39,-1.28 r=0,0,90 m=dark
# Tires (plump rounded rubber) + Concave Alloy Rim Barrels + Brake Rotors + Spokes
rcyl t_fl 0.37,0.37,0.28,0.07,32 @-0.95,0.37,1.34 r=0,0,90 m=tire
rcyl t_fr 0.37,0.37,0.28,0.07,32 @0.95,0.37,1.34 r=0,0,90 m=tire
rcyl t_rl 0.39,0.39,0.32,0.07,32 @-0.98,0.39,-1.28 r=0,0,90 m=tire
rcyl t_rr 0.39,0.39,0.32,0.07,32 @0.98,0.39,-1.28 r=0,0,90 m=tire
torus lip_fl 0.24,0.032,12,32 @-1.08,0.37,1.34 r=0,0,90 m=rim
torus lip_fr 0.24,0.032,12,32 @1.08,0.37,1.34 r=0,0,90 m=rim
torus lip_rl 0.26,0.032,12,32 @-1.13,0.39,-1.28 r=0,0,90 m=rim
torus lip_rr 0.26,0.032,12,32 @1.13,0.39,-1.28 r=0,0,90 m=rim
rcyl rot_fl 0.2,0.2,0.26,0.015,24 @-0.96,0.37,1.34 r=0,0,90 m=rotor
rcyl rot_fr 0.2,0.2,0.26,0.015,24 @0.96,0.37,1.34 r=0,0,90 m=rotor
rcyl rot_rl 0.21,0.21,0.3,0.015,24 @-0.99,0.39,-1.28 r=0,0,90 m=rotor
rcyl rot_rr 0.21,0.21,0.3,0.015,24 @0.99,0.39,-1.28 r=0,0,90 m=rotor
# 5-Spoke Star Alloy Bars on Visible Wheels (FR & RR) + Center Hubs + Calipers
rbox s_fr1 0.04,0.44,0.045,0.01,2 @1.08,0.37,1.34 r=0,0,0 m=rim
rbox s_fr2 0.04,0.44,0.045,0.01,2 @1.08,0.37,1.34 r=60,0,0 m=rim
rbox s_fr3 0.04,0.44,0.045,0.01,2 @1.08,0.37,1.34 r=120,0,0 m=rim
rbox s_rr1 0.04,0.48,0.045,0.01,2 @1.13,0.39,-1.28 r=15,0,0 m=rim
rbox s_rr2 0.04,0.48,0.045,0.01,2 @1.13,0.39,-1.28 r=75,0,0 m=rim
rbox s_rr3 0.04,0.48,0.045,0.01,2 @1.13,0.39,-1.28 r=135,0,0 m=rim
rcyl hub_fr 0.065,0.065,0.06,0.015,16 @1.09,0.37,1.34 r=0,0,90 m=rim
rcyl hub_rr 0.065,0.065,0.06,0.015,16 @1.14,0.39,-1.28 r=0,0,90 m=rim
rbox cal_fr 0.06,0.14,0.09,0.02,2 @1.03,0.42,1.22 m=caliper
rbox cal_rr 0.06,0.15,0.09,0.02,2 @1.08,0.44,-1.4 m=caliper
# Sharp LED Headlights & Rear Lightbar
rbox hl_l 0.36,0.055,0.16,0.02,2 @-0.62,0.56,2.02 r=12,-18,0 m=head
rbox hl_r 0.36,0.055,0.16,0.02,2 @0.62,0.56,2.02 r=12,18,0 m=head
rbox tl_bar 1.54,0.06,0.08,0.02,2 @0,0.74,-2.16 m=tail
cam @4.2,1.65,4.6 -> 0,0.62,0.05 fov=36"#),

        "csg_vault" => Some(r#"clear; env studio
light key dir @5,9,6 c=#fff4e6 i=1.45
light rim dir @-6,4,-5 c=#58b4ff i=0.95
light core_pt point @0,1.0,0 c=#00f0ff i=1.8
mat titan #b8c2d0 r=0.28 m=0.88 tex=brushed:#c4cedc,#8a96a6,s=3,b=0.12
mat dark #252b34 r=0.38 m=0.6
mat gold #e6b848 r=0.2 m=0.94
mat core #00f0ff r=0.08 m=0.1 e=#00e8ff ei=3.2
# Precision Titanium Block carved cleanly along all 3 axes via exact balanced BSP CSG!
box block 1.76,1.76,1.76 @0,1.0,0 m=titan
cyl bore_z 0.6,0.6,2.4,28 @0,1.0,0 r=90,0,0
cyl bore_x 0.6,0.6,2.4,28 @0,1.0,0 r=0,0,90
cyl bore_y 0.56,0.56,2.4,28 @0,1.0,0
bool sub block bore_z
bool sub block bore_x
bool sub block bore_y
# Gold Rim Collars + Levitating Quantum Core inside the 3-axis CSG cavity
torus c_z1 0.6,0.04,12,32 @0,1.0,0.88 r=90,0,0 m=gold
torus c_z2 0.6,0.04,12,32 @0,1.0,-0.88 r=90,0,0 m=gold
torus c_x1 0.6,0.04,12,32 @0.88,1.0,0 r=0,0,90 m=gold
torus c_x2 0.6,0.04,12,32 @-0.88,1.0,0 r=0,0,90 m=gold
torus c_y1 0.56,0.04,12,32 @0,1.88,0 m=gold
torus r1 0.44,0.036,12,32 @0,1.0,0 r=35,20,0 m=gold; anim r1 ry=45
torus r2 0.34,0.032,12,28 @0,1.0,0 r=-50,0,40 m=gold; anim r2 rx=60
sphere qcore 0.23 @0,1.0,0 m=core
# Base Plinth
rcyl plinth 1.15,1.25,0.12,0.03,40 @0,0.06,0 m=dark
cam @3.2,2.3,3.6 -> 0,0.96,0 fov=38"#),

        "sword" => Some(r#"clear; env studio
light key dir @5,8,6 c=#fff7ec i=1.55
light rim dir @-5,4,-4 c=#55aaff i=0.9
mat blade #e4edf5 r=0.14 m=0.98 tex=brushed:#eef5fc,#9aa8b8,s=4,b=0.12
mat gold #edb944 r=0.18 m=0.95
mat grip #4e2d1a r=0.78 tex=fabric:#5c351e,#2e170b,s=4,b=0.35
mat rune #00f0ff r=0.1 e=#00ddff ei=3.0
rbox blade_m 0.26,2.45,0.07,0.025,3 @0,2.22,0 m=blade; mod blade_m taper:0.06
rbox fuller 0.055,1.72,0.082,0.015,2 @0,2.0,0 m=rune
rbox guard 1.12,0.16,0.24,0.05,3 @0,0.98,0 m=gold
torus guard_l 0.12,0.035,12,24 @-0.56,0.98,0 m=gold
torus guard_r 0.12,0.035,12,24 @0.56,0.98,0 m=gold
lathe hilt 0,0.24;0.08,0.24;0.072,0.45;0.082,0.6;0.072,0.78;0.088,0.92;0,0.92 24 @0,0,0 m=grip
ico pommel 0.16,1 @0,0.14,0 m=gold
cam @2.2,2.0,3.6 -> 0,1.6,0 fov=40"#),

        "house" => Some(r#"clear; env sunset
mat wall #b3553e r=0.82 m=0.02 tex=brick:#b3553e,#d8cfc2,s=4,b=0.6
mat roof #4a3028 r=0.75 m=0.05 tex=scales:#52342b,#2e1b16,s=4,b=0.45
mat door #5c3a21 r=0.65 tex=wood:#6e4628,#3d2514,s=4,b=0.35
mat glow #ffd88a r=0.2 e=#ffaa44 ei=2.4
mat grass #4b7d3b r=0.9 tex=noise:#4b7d3b,#2f5424,s=5,b=0.35
plane ground 10,10 @0,0,0 m=grass
rbox body 3.2,2.2,2.6,0.08,3 @0,1.1,0 m=wall
pyramid roof_m 2.75,1.65,4 @0,3.0,0 r=0,45,0 m=roof
rbox chimney 0.45,1.2,0.45,0.04,2 @0.9,3.1,-0.4 m=wall
rbox front_door 0.65,1.25,0.14,0.03,2 @0,0.625,1.32 m=door
rbox win_l 0.55,0.55,0.1,0.03,2 @-0.95,1.25,1.32 m=glow
rbox win_r 0.55,0.55,0.1,0.03,2 @0.95,1.25,1.32 m=glow
cam @5.6,3.4,6.4 -> 0,1.4,0"#),

        "tree" => Some(r#"clear; env day
light sun dir @6,9,5 c=#fff4d6 i=1.55
light sky dir @-5,6,-6 c=#88c4ff i=0.7
mat bark #754a2b r=0.92 m=0.0 tex=bark:#885734,#291509,s=2,b=0.65
mat leaf_deep #246b31 r=0.92 m=0.0 sss=0.45 tex=foliage:#1a4f23,#3c943a,s=2,b=0.28
mat leaf_mid #3fa638 r=0.9 m=0.0 sss=0.58 tex=foliage:#28732b,#68c744,s=2,b=0.26
mat leaf_hi #79cc3e r=0.88 m=0.0 sss=0.68 tex=foliage:#459936,#9be653,s=2,b=0.24
mat grass #4e9638 r=0.92 m=0.0 sss=0.25 tex=noise:#347026,#64b842,s=9,b=0.26
mat soil #5c432d r=0.95 m=0.0 tex=plaster:#724f32,#352113,s=4,b=0.55
mat rock #888f96 r=0.88 m=0.02 tex=plaster:#a0a8b0,#494f57,s=4,b=0.55
mat mush_cap #d92e28 r=0.55 m=0.0 cc=0.25
mat cream #f2ead8 r=0.88 m=0.0
mat blossom #ffd659 r=0.65 e=#ffcc33 ei=0.5
# Sculpted Stylized Meadow Island Base (Grass Cap + Brown Earth Underside!)
rcyl earth_base 2.12,1.94,0.34,0.08,48 @0,0.17,0 m=soil
sdf mound "ell:0,0.35,0,2.36,0.22,2.36|s+0.2:ell:0.75,0.39,0.45,0.95,0.16,0.85|s+0.2:ell:-0.8,0.38,-0.5,1.0,0.15,0.9" 42 @0,0,0 m=grass
# Seamless Sculpted SDF Curved Trunk + 5 Flared Organic Roots + 4 Curving Boughs!
sdf trunk "cap:0,0.42,0,-0.08,1.45,0.04,0.36,0.23|s+0.18:cap:-0.08,1.45,0.04,0.04,2.35,-0.05,0.23,0.15|s+0.16:cap:0,0.52,0,0.88,0.36,0.38,0.19,0.07|s+0.16:cap:0,0.52,0,-0.84,0.34,0.44,0.18,0.07|s+0.16:cap:0,0.52,0,0.28,0.34,-0.82,0.18,0.07|s+0.16:cap:0,0.52,0,-0.62,0.36,-0.64,0.17,0.07|s+0.16:cap:0,0.52,0,0.55,0.36,0.75,0.16,0.06|s+0.18:cap:-0.02,1.85,0,0.88,2.65,0.35,0.15,0.08|s+0.18:cap:-0.02,1.92,0,-0.92,2.72,0.22,0.15,0.08|s+0.18:cap:0.02,2.0,-0.04,0.18,2.75,-0.88,0.14,0.07|s+0.16:cap:-0.04,2.15,0.02,-0.32,2.98,-0.45,0.12,0.07" 48 @0,0,0 m=bark
# Layered Ghibli/Pixar Stylized Puffy Cloud Foliage Canopy (3 vibrant harmonious matte tones!)
sdf crown_deep "sph:0,2.75,0,0.92|s+0.35:sph:0.95,2.62,0.35,0.78|s+0.35:sph:-0.98,2.68,0.25,0.8|s+0.35:sph:0.25,2.72,-0.92,0.78|s+0.35:sph:-0.55,2.78,-0.68,0.72|s+0.35:sph:0.65,2.58,-0.55,0.68|s+0.35:sph:-0.15,2.62,0.85,0.72" 46 @0,0,0 m=leaf_deep
sdf crown_mid "sph:0.08,3.32,0.12,0.95|s+0.38:sph:0.92,3.05,0.42,0.68|s+0.38:sph:-0.88,3.12,0.32,0.72|s+0.38:sph:0.32,3.18,-0.75,0.68|s+0.38:sph:-0.45,3.35,-0.38,0.72|s+0.38:sph:-0.12,3.02,0.82,0.65" 46 @0,0,0 m=leaf_mid
sdf crown_hi "sph:0.22,3.78,0.22,0.64|s+0.32:sph:0.82,3.45,0.48,0.46|s+0.32:sph:-0.52,3.58,0.28,0.5|s+0.32:sph:0.35,3.58,-0.45,0.44" 40 @0,0,0 m=leaf_hi
# Stylized Mossy Boulders + Cute Stemmed Red Mushrooms + Wildflowers
sdf rock1 "ell:0,0,0,0.44,0.28,0.36|s+0.15:ell:0.26,-0.04,0.14,0.24,0.18,0.22" 28 @-1.18,0.54,0.78 m=rock
sdf rock2 "ell:0,0,0,0.34,0.22,0.28|s+0.12:ell:-0.18,-0.02,0.1,0.2,0.15,0.18" 24 @1.25,0.52,0.52 m=rock
cyl ms1 0.06,0.08,0.34,14 @0.78,0.62,1.05 m=cream
sphere mc1 0.19,20,14 @0.78,0.8,1.05 s=1.1,0.62,1.1 m=mush_cap
sphere md1 0.032 @0.84,0.88,1.16 m=cream; sphere md2 0.028 @0.68,0.86,1.12 m=cream
cyl ms2 0.045,0.06,0.24,14 @1.04,0.56,1.22 m=cream
sphere mc2 0.13,18,12 @1.04,0.69,1.22 s=1.1,0.62,1.1 m=mush_cap
sphere fl1 0.065 @-0.55,0.58,1.25 m=blossom
sphere fl2 0.055 @-0.38,0.58,1.38 m=blossom
sphere fl3 0.06 @1.12,0.56,-0.45 m=blossom
cam @5.2,3.05,6.8 -> 0,2.08,0 fov=38"#),

        "forest" => Some(r#"clear; env day
light sun dir @6,9,5 c=#fff2d4 i=1.55
light sky dir @-5,6,-6 c=#84c0ff i=0.72
mat grass #4d9638 r=0.92 m=0.0 sss=0.22 tex=noise:#347026,#63b642,s=10,b=0.26
mat dirt #6e4b30 r=0.95 m=0.0 tex=plaster:#7a5334,#3a2415,s=4,b=0.55
mat bark #694226 r=0.92 m=0.0 tex=bark:#865532,#281408,s=2,b=0.65
mat oak_d #236830 r=0.92 m=0.0 sss=0.45 tex=foliage:#194e23,#3d943a,s=2,b=0.28
mat oak_l #4bb33c r=0.9 m=0.0 sss=0.58 tex=foliage:#2e7d2e,#77d44a,s=2,b=0.26
mat pine_m #1c5936 r=0.92 m=0.0 sss=0.35 tex=foliage:#113b22,#32824d,s=3,b=0.30
mat sakura_d #db5c8f r=0.9 m=0.0 sss=0.55 tex=foliage:#b53b6e,#f588b3,s=2,b=0.26
mat sakura_l #f28eb5 r=0.88 m=0.0 sss=0.65 tex=foliage:#d66594,#ffc6dc,s=2,b=0.24
mat stone #857f75 r=0.9 m=0.0 tex=plaster:#9f998e,#4d4841,s=4,b=0.52
mat mush #db2d26 r=0.55 m=0.0 cc=0.25
mat cream #f0e8d6 r=0.88 m=0.0
# Stylized Diorama Meadow Island (Visible Brown Earth Cliff + Lush Grass Turf Cap!)
rcyl earth 3.86,3.52,0.62,0.1,56 @0,0.31,0 m=dirt
rcyl turf 3.92,3.96,0.22,0.09,56 @0,0.72,0 m=grass
# 1) Hero Stylized Cartoon Oak (Left)
sdf oak_tr "cap:0,0.2,0,-0.08,1.5,0.04,0.3,0.18|s+0.15:cap:0,0.25,0,0.62,0.14,0.28,0.15,0.06|s+0.15:cap:0,0.25,0,-0.58,0.14,0.32,0.14,0.06|s+0.15:cap:0,0.25,0,0.12,0.14,-0.6,0.14,0.06|s+0.16:cap:-0.05,1.2,0,0.68,1.95,0.25,0.13,0.07|s+0.16:cap:-0.05,1.25,0,-0.72,2.0,0.18,0.13,0.07" 40 @-1.55,0.66,0.55 m=bark
sdf oak_c1 "sph:0,2.25,0,0.88|s+0.34:sph:0.78,2.12,0.28,0.68|s+0.34:sph:-0.82,2.18,0.22,0.7|s+0.34:sph:0.15,2.22,-0.75,0.68|s+0.34:sph:-0.1,2.15,0.72,0.64" 38 @-1.55,0.66,0.55 m=oak_d
sdf oak_c2 "sph:0.14,2.85,0.14,0.78|s+0.32:sph:0.72,2.58,0.35,0.52|s+0.32:sph:-0.58,2.68,0.24,0.55" 36 @-1.55,0.66,0.55 m=oak_l
# 2) Stylized Cartoon Sakura Cherry Blossom Tree (Right)
sdf sak_tr "cap:0,0.2,0,0.12,1.35,-0.06,0.24,0.14|s+0.14:cap:0,0.24,0,0.48,0.14,0.25,0.12,0.05|s+0.14:cap:0,0.24,0,-0.45,0.14,-0.25,0.12,0.05|s+0.15:cap:0.08,1.1,-0.04,-0.62,1.8,0.22,0.11,0.06|s+0.15:cap:0.1,1.15,-0.04,0.65,1.85,-0.15,0.11,0.06" 38 @1.75,0.66,-0.15 m=bark
sdf sak_c1 "sph:0.08,2.05,0,0.78|s+0.32:sph:-0.72,1.95,0.24,0.62|s+0.32:sph:0.74,2.0,-0.16,0.64|s+0.32:sph:0.05,2.02,-0.62,0.58|s+0.32:sph:0.08,1.96,0.6,0.58" 36 @1.75,0.66,-0.15 m=sakura_d
sdf sak_c2 "sph:0.18,2.55,0.12,0.64|s+0.28:sph:-0.5,2.35,0.28,0.46|s+0.28:sph:0.62,2.4,-0.1,0.46" 34 @1.75,0.66,-0.15 m=sakura_l
# 3) Stylized Sculpted Rounded Cartoon Pine (Centered cleanly between Oak & Sakura!)
cyl p_tr 0.13,0.2,1.1,14 @-0.25,1.25,-1.75 m=bark
sdf pine_body "ell:0,1.5,0,1.08,0.58,1.08|s+0.18:ell:0,2.2,0,0.85,0.52,0.85|s+0.18:ell:0,2.85,0,0.6,0.48,0.6|s+0.15:sph:0,3.35,0,0.36" 38 @-0.25,0.66,-1.75 m=pine_m
# Warm Stepping Stones + Cute Red Mushrooms + Boulders
rcyl st1 0.34,0.38,0.09,0.03,18 @-0.1,0.85,1.95 m=stone
rcyl st2 0.28,0.32,0.09,0.03,18 @0.22,0.85,1.22 m=stone
rcyl st3 0.32,0.36,0.09,0.03,18 @0.05,0.85,0.45 m=stone
rcyl st4 0.26,0.3,0.09,0.03,18 @0.32,0.85,-0.28 m=stone
cyl ms1 0.06,0.08,0.28,14 @-0.55,0.96,1.35 m=cream
sphere mc1 0.17,20,14 @-0.55,1.12,1.35 s=1.1,0.62,1.1 m=mush
cyl ms2 0.045,0.06,0.2,14 @1.15,0.92,0.95 m=cream
sphere mc2 0.13,18,12 @1.15,1.03,0.95 s=1.1,0.62,1.1 m=mush
sdf rk1 "ell:0,0,0,0.46,0.3,0.38|s+0.15:ell:0.28,-0.04,0.12,0.24,0.2,0.24" 24 @-2.1,0.9,-0.95 m=stone
cam @5.6,3.8,8.2 -> 0.05,1.95,-0.15 fov=38"#),

        "chair" => Some(r#"clear; env studio
mat oak #9e6b3b r=0.52 tex=wood:#ab7442,#69411e,s=4,b=0.35
mat cushion #3a546e r=0.86 tex=fabric:#446280,#293d52,s=5,b=0.35
rbox seat 1.1,0.12,1.1,0.04,3 @0,0.95,0 m=oak
rbox pad 0.98,0.12,0.98,0.05,3 @0,1.06,0 m=cushion
rbox back 1.1,1.0,0.1,0.04,3 @0,1.55,-0.5 m=oak
rcyl leg1 0.06,0.045,0.95,0.015,20 @-0.44,0.475,-0.44 m=oak
rcyl leg2 0.06,0.045,0.95,0.015,20 @0.44,0.475,-0.44 m=oak
rcyl leg3 0.06,0.045,0.95,0.015,20 @-0.44,0.475,0.44 m=oak
rcyl leg4 0.06,0.045,0.95,0.015,20 @0.44,0.475,0.44 m=oak
cam @2.8,2.1,3.2 -> 0,0.9,0"#),

        "table" => Some(r#"clear; env studio
mat walnut #734828 r=0.42 tex=wood:#855430,#4a2c16,s=4,b=0.35
mat steel #2d3238 r=0.25 m=0.88 tex=brushed:#3b424c,#21252b,s=3,b=0.14
rbox top 2.6,0.12,1.3,0.04,3 @0,1.05,0 m=walnut
rbox leg_l 0.1,1.0,1.1,0.025,2 @-1.1,0.5,0 m=steel
rbox leg_r 0.1,1.0,1.1,0.025,2 @1.1,0.5,0 m=steel
rbox bar 2.1,0.08,0.08,0.02,2 @0,0.35,-0.3 m=steel
cam @3.5,2.2,3.8 -> 0,0.7,0"#),

        "rocket" => Some(r#"clear; env night
mat hull #ebeff5 r=0.24 m=0.45 tex=tiles:#ebeff5,#b7c2d0,s=4,b=0.25
mat red #d93030 r=0.28 m=0.35
mat metal #49525e r=0.24 m=0.92
mat glass #38d9ff r=0.08 e=#22c8ff ei=1.8
mat fire #ff8822 r=0.2 e=#ff6600 ei=3.4
rcyl body 0.65,0.72,2.4,0.06,32 @0,1.8,0 m=hull
cone nose 0.65,1.2,32 @0,3.6,0 m=red
rcyl nozzle 0.38,0.55,0.48,0.04,24 @0,0.36,0 m=metal
cone flame 0.36,0.85,20 @0,-0.25,0 r=180,0,0 m=fire
torus port_ring 0.24,0.05,14,32 @0,2.2,0.66 r=90,0,0 m=metal
sphere port_glass 0.21 @0,2.2,0.64 m=glass
rbox fin1 0.08,0.9,0.7,0.025,2 @0,0.95,0.82 r=15,0,0 m=red
rbox fin2 0.08,0.9,0.7,0.025,2 @0,0.95,-0.82 r=-15,0,0 m=red
rbox fin3 0.7,0.9,0.08,0.025,2 @0.82,0.95,0 r=0,0,-15 m=red
rbox fin4 0.7,0.9,0.08,0.025,2 @-0.82,0.95,0 r=0,0,15 m=red
cam @4.6,2.8,5.2 -> 0,2.0,0"#),

        "crate" => Some(r#"clear; env studio
mat body #475461 r=0.45 m=0.7 tex=rust:#475461,#6e4228,s=3,b=0.45
mat trim #d99b1e r=0.35 m=0.35 tex=stripes:#e3a81e,#1e2024,s=4,b=0.2
mat core #00f0aa r=0.1 e=#00ffbb ei=2.8
rbox main 1.5,1.5,1.5,0.1,3 @0,0.75,0 m=body
rbox band_t 1.58,0.18,1.58,0.04,2 @0,1.42,0 m=trim
rbox band_b 1.58,0.18,1.58,0.04,2 @0,0.08,0 m=trim
rbox lock 0.42,0.42,1.56,0.06,2 @0,0.75,0 m=core
cam @3.0,2.0,3.2 -> 0,0.75,0"#),

        "island" => Some(r#"clear; env day
mat grass #4e8a3e r=0.85 tex=noise:#5a9c48,#336129,s=4,b=0.4
mat rock #69635d r=0.92 tex=voronoi:#7a736c,#3d3935,s=4,b=0.6
mat bark #5c3a21 r=0.9 tex=bark:#6e4628,#341d0e,s=3,b=0.5
mat leaf #347832 r=0.88 tex=foliage:#246026,#52a442,s=2,b=0.3
terrain top 5.5,5.5,0.65,0.55,28,3 @0,0.1,0 m=grass
cone base 2.75,2.6,14 @0,-1.25,0 r=180,0,0 m=rock; mod base noise:0.25,1.8,7
cyl t1 0.1,0.15,1.0 @-0.8,0.7,0.4 m=bark
ico f1 0.55,2 @-0.8,1.4,0.4 m=leaf; mod f1 noise:0.1,3,5
cyl t2 0.08,0.12,0.8 @0.9,0.6,-0.5 m=bark
ico f2 0.45,2 @0.9,1.2,-0.5 m=leaf; mod f2 noise:0.08,3,9
cam @6.0,3.6,6.8 -> 0,0.2,0"#),

        "lamp" => Some(r#"clear; env night
mat brass #cfa242 r=0.22 m=0.94
mat shade #2b3440 r=0.38 m=0.45
mat bulb #fff2cc r=0.1 e=#ffdd88 ei=3.4
rcyl base 0.45,0.52,0.14,0.04,32 @0,0.07,0 m=brass
tube arm 0,0.1,0;0,1.1,-0.25;0,1.8,0.2;0,1.75,0.65 0.045 14 @0,0,0 m=brass
cone hood 0.42,0.48,28 @0,1.58,0.68 r=20,0,0 m=shade
sphere glow 0.16 @0,1.42,0.66 m=bulb
light lamp_pt point @0,1.3,0.68 c=#ffdd99 i=2.5
cam @2.6,1.9,3.1 -> 0,1.0,0.2"#),

        "mug" => Some(r#"clear; env studio
mat ceramic #d94e34 r=0.16 m=0.05 tex=noise:#de543a,#b83a23,s=4,b=0.1
mat coffee #2b180e r=0.08 m=0.05
lathe cup 0,0;0.48,0;0.52,0.1;0.52,1.15;0.46,1.15;0.45,0.12;0,0.12 36 @0,0,0 m=ceramic
tube handle 0.48,0.95,0;0.82,0.92,0;0.85,0.55,0;0.8,0.28,0;0.48,0.25,0 0.065 16 @0,0,0 m=ceramic
cyl liquid 0.45,0.45,0.04,28 @0,0.96,0 m=coffee
cam @2.2,1.5,2.5 -> 0,0.58,0"#),

        "chess_pawn" => Some(r#"clear; env studio
mat marble #d8d2c6 r=0.18 m=0.04 tex=marble:#e2dcd0,#9c9486,s=3,b=0.18
lathe pawn 0,0;0.55,0;0.55,0.14;0.42,0.24;0.24,0.4;0.17,1.05;0.3,1.12;0.16,1.22;0.3,1.42;0.32,1.6;0.2,1.78;0,1.82 40 @0,0,0 m=marble
cam @2.4,1.8,2.9 -> 0,0.9,0"#),

        "vfx_fireball" => Some(r#"clear; env night
light key dir @5,8,6 c=#ffd0a0 i=0.9
light fire_pt point @0,1.35,0 c=#ff6611 i=3.2
mat obsidian #1d2028 r=0.45 m=0.3 tex=plaster:#282d38,#151820,s=4,b=0.25
mat core_mat #ffaa22 r=0.1 e=#ff6600 ei=2.4
vfx inferno template fireball
vfx shock template shockwave
mat fx_inferno #ff5500 vfx=inferno blend=add
mat fx_shock #ff4400 vfx=shock blend=add
rcyl altar 1.55,1.75,0.16,0.04,40 @0,0.08,0 m=obsidian
sphere core 0.42,32,22 @0,1.32,0 r=0,180,0 m=core_mat
vfx_dome aura_shell 0.92,1.15,32,16 @0,0.92,0 m=fx_inferno
vfx_ring impact_ring 0.0,1.85,40 @0,0.19,0 m=fx_shock
vfx_quad ember_a 2.1,2.2 @0,1.42,0 r=0,35,0 m=fx_inferno
vfx_quad ember_b 2.1,2.2 @0,1.42,0 r=0,-55,0 m=fx_inferno
emitter fire_sparks burst @0,1.3,0 count=56 interval=1.1 life=1.0 speed=2.6 grav=-3.5 size=0.11,0.015 c1=#ffee88 c2=#ff3300 i=3.2
anim aura_shell ry=48 bob=0.06 speed=1.0
timeline dur=2.2 t=0.48
cam @4.1,2.6,4.8 -> 0,1.08,0 fov=40"#),

        "vfx_slash" => Some(r#"clear; env night
light key dir @5,8,6 c=#cce6ff i=1.0
light slash_pt point @0,1.2,0.5 c=#00d4ff i=2.8
mat dark_stone #202530 r=0.55 m=0.2 tex=plaster:#29303e,#171b24,s=4,b=0.2
mat steel #d8e4f0 r=0.18 m=0.95 tex=brushed:#e4eef8,#9cb0c4,s=3,b=0.12
mat rune_glow #00f0ff r=0.1 e=#00ddff ei=3.4
vfx blade_fx template slash
vfx impact_fx template shockwave
vfx impact_fx set ring_primary c1=#0055ff c2=#aaf8ff
vfx impact_fx set ring_echo c1=#0033cc c2=#00eeff
vfx impact_fx set cracks c1=#0066ff c2=#88ffff
mat fx_slash #00ccff vfx=blade_fx blend=add
mat fx_ring #00aaff vfx=impact_fx blend=add
rcyl base 1.65,1.8,0.12,0.03,40 @0,0.06,0 m=dark_stone
# Floating Energy Greatsword + Sweeping AAA Layered Slash Ribbon
rbox blade 0.14,1.35,0.035,0.012,2 @-0.75,1.25,0.2 r=12,18,-58 m=steel
rbox blade_core 0.04,1.18,0.042,0.008,2 @-0.75,1.25,0.2 r=12,18,-58 m=rune_glow
rbox guard 0.42,0.07,0.09,0.02,2 @-1.32,0.9,0.32 r=12,18,-58 m=steel
vfx_arc slash_main 0.62,1.92,235,34,40 @0,1.22,0 r=18,-15,-12 m=fx_slash
vfx_arc slash_echo 0.85,1.55,190,-20,32 @0,1.08,0 r=-10,12,8 m=fx_slash
vfx_ring ground_wave 0.0,1.72,40 @0,0.15,0 m=fx_ring
timeline dur=1.6 t=0.45
cam @4.0,2.7,4.7 -> 0,0.95,0 fov=40"#),

        "vfx_portal" => Some(r#"clear; env neon
light key dir @5,8,6 c=#d8ccff i=0.95
light portal_pt point @0,1.7,0.6 c=#66aaff i=3.0
mat rune_stone #2c3140 r=0.62 m=0.18 tex=brick:#394054,#1e222d,s=5,b=0.35
mat gold #e0b44a r=0.22 m=0.94
vfx portal_fx template portal
vfx shield_fx template aura
mat fx_portal #6622ff vfx=portal_fx blend=add
mat fx_aura #00ccff vfx=shield_fx blend=add
rcyl dais 1.85,2.05,0.18,0.04,44 @0,0.09,0 m=rune_stone
arch gate 2.5,2.95,0.42,0.36 @0,0.18,0 m=rune_stone
torus frame_ring 0.86,0.055,16,44 @0,1.62,0 r=90,0,0 m=gold
vfx_quad portal_disc 1.78,1.78 @0,1.62,0.02 m=fx_portal
vfx_ring ground_sigil 0.0,1.78,44 @0,0.2,0 m=fx_aura
emitter portal_motes magic @0,0.35,0 rad=1.35 count=52 life=1.8 speed=1.0 grav=0.45 size=0.11,0.02 c1=#00f0ff c2=#8844ff i=3.0
anim ground_sigil ry=22 speed=1.0
timeline dur=3.0 t=0.65
cam @4.1,2.4,5.2 -> 0,1.4,0 fov=40"#),

        "hero_rig" => Some(r#"clear; env studio
light key dir @5,9,6 c=#fff4e4 i=1.45
light rim dir @-6,4,-5 c=#66b8ff i=1.0
light blade_pt point @-0.7,1.25,0.6 c=#00e8ff i=1.6
mat armor #3b4b63 r=0.28 m=0.82 tex=brushed:#4c5e7a,#2b374a,s=3,b=0.14
mat undersuit #1f242d r=0.65 m=0.15 tex=carbon:#282e3a,#181c24,s=3,b=0.12
mat accent #e66824 r=0.26 m=0.35
mat gold #e2b444 r=0.2 m=0.95
mat visor #00f0ff r=0.08 e=#00e8ff ei=3.2
vfx slash_fx template slash
mat fx_slash #00ccff vfx=slash_fx blend=add
# Sculpted Stylized AAA Hero Body (aligned to 1.8m humanoid rig!)
sdf hero_body "ell:0,1.28,0,0.23,0.26,0.15|s+0.07:ell:0,0.98,0,0.18,0.14,0.13|s+0.05:cap:0,1.42,0,0,1.56,0,0.07,0.06|s+0.04:sph:0,1.68,0,0.145|s+0.06:cap:0.18,1.40,0,0.41,1.18,0,0.075,0.06|s+0.05:cap:0.41,1.18,0,0.56,0.96,0.04,0.058,0.048|s+0.04:sph:0.61,0.90,0.05,0.055|s+0.06:cap:-0.18,1.40,0,-0.41,1.18,0,0.075,0.06|s+0.05:cap:-0.41,1.18,0,-0.56,0.96,0.04,0.058,0.048|s+0.04:sph:-0.61,0.90,0.05,0.055|s+0.06:cap:0.11,0.92,0,0.12,0.49,0.02,0.095,0.072|s+0.05:cap:0.12,0.49,0.02,0.12,0.09,-0.02,0.068,0.052|s+0.04:box:0.12,0.05,0.05,0.06,0.045,0.11,0.02|s+0.06:cap:-0.11,0.92,0,-0.12,0.49,0.02,0.095,0.072|s+0.05:cap:-0.12,0.49,0.02,-0.12,0.09,-0.02,0.068,0.052|s+0.04:box:-0.12,0.05,0.05,0.06,0.045,0.11,0.02" 42 m=armor
rbox chest_core 0.16,0.16,0.06,0.02,2 @0,1.32,0.14 m=visor
rbox visor_bar 0.18,0.05,0.06,0.015,2 @0,1.69,0.13 m=visor
# 19-Bone Game Humanoid Rig + Smooth Auto-Skinning (with L/R limb isolation)
rig hero humanoid h=1.8 @0,0,0
bind hero_body hero smooth=4.8
bind chest_core hero smooth=5.5
bind visor_bar hero smooth=5.5
# Energy Greatsword rigidly attached to right hand bone!
rbox sword_blade 0.08,0.92,0.024,0.008,2 @0,-0.46,0.04 r=0,0,0 m=visor
rbox sword_guard 0.24,0.05,0.06,0.012,2 @0,-0.02,0.04 m=gold
attach sword_blade hero:hand_r
attach sword_guard hero:hand_r
# Sweeping Layered AAA Slash VFX aligned with the forward sword swing
vfx_arc slash_arc 0.52,1.48,205,26,36 @-0.08,1.15,0.42 r=22,-32,-18 m=fx_slash
# Game-Ready Colliders, Sockets & Blendshapes (Godot 4 / Unreal 5 / Roblox)
collider hero_body capsule
collider sword_blade hitbox
socket socket_hand_r @0,-0.02,0.04 parent=hero:hand_r
socket socket_blade_tip @0,-0.92,0.04 parent=hero:hand_r
socket socket_head @0,0.22,0 parent=hero:head
morph hero_body power_up inflate 0.04
morph hero_body battle_dent damage 0.05
anim_preset hero slash
timeline dur=1.6 t=0.58 clip=slash
cam @3.1,2.0,4.2 -> -0.1,0.95,0.1 fov=40"#),

        _ => None,
    }
}
