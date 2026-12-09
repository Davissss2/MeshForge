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
        ("roblox_r15", "Roblox-ready R15 Cyber-Ninja avatar with exact 15 R15 bones, katana on RightHand, walk anim & aura"),
        ("boss_dragon", "Rigged SDF lava drake boss with quadruped skeleton, molten core, fire breath & shockwave VFX"),
        ("sci_fi_rifle", "FPS plasma rifle with beveled chassis, holo-sight, glowing coils, muzzle socket & spark burst"),
        ("dungeon_kit", "Modular AAA dungeon room with navmesh floor, pillars, twin fire/smoke torches, chest & rune altar"),
        ("vfx_lightning", "AAA thunderstrike VFX column: flowmap distortion + twin lightning bolts + interval shockwave + sparks"),
        ("vfx_heal", "AAA RPG healing sanctuary aura: emerald-gold rune circle + light beam + shield dome + rising motes"),
        ("crystal_potion", "Path-traced physical refractive glass RPG mana potion (tr=0.92, IOR=1.52, DoF) + glowing elixir"),
        ("knight_banner", "Medieval war banner with Verlet cloth wind simulation, gold spear pole & blazing brazier"),
        ("pixel_cannon", "Pixel-art triangular sci-fi plasma cannon with px: GL_NEAREST textures, unlit cel-ink outline & icon drop-shadow"),
        ("seat_ibiza", "Desire Red SEAT Ibiza FR (2021) 5-door hatchback with bi-cubic smooth loft, LED arrow DRLs, 2021 IFR plate & 18-in FR turbine wheels"),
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

        "roblox_r15" => Some(r#"clear; env neon
light key dir @5,9,6 c=#fff2e6 i=1.4
light rim dir @-6,4,-5 c=#ff44aa i=1.1
light neon_pt point @0,1.2,0.8 c=#00f0ff i=1.6
mat body_dark #1f2433 r=0.35 m=0.55 tex=carbon:#282f42,#161a24,s=3,b=0.14
mat jacket #ff2a6d r=0.32 m=0.25
mat visor #00f5ff r=0.06 e=#00e8ff ei=3.4
mat blade_steel #e6f4ff r=0.14 m=0.95
# Stylized Blocky-Beveled Roblox R15 Cyber-Ninja Character
rbox lower_torso 0.44,0.22,0.26,0.04,2 @0,0.98,0 m=body_dark
rbox upper_torso 0.48,0.44,0.28,0.05,2 @0,1.28,0 m=jacket
rbox head_box 0.34,0.34,0.34,0.07,3 @0,1.66,0 m=body_dark
rbox head_visor 0.30,0.10,0.06,0.02,2 @0,1.67,0.16 m=visor
rbox arm_l 0.16,0.52,0.16,0.04,2 @0.35,1.22,0 r=0,0,16 m=body_dark
rbox arm_r 0.16,0.52,0.16,0.04,2 @-0.35,1.22,0 r=0,0,-16 m=body_dark
rbox leg_l 0.18,0.84,0.20,0.04,2 @0.12,0.45,0 m=body_dark
rbox leg_r 0.18,0.84,0.20,0.04,2 @-0.12,0.45,0 m=body_dark
# Exact 15-Bone Roblox R15 Rig + Skinning + Katana on RightHand
rig r15_hero r15 h=1.8 @0,0,0
bind all r15_hero smooth=4.8
rbox katana 0.045,1.02,0.02,0.006,2 @-0.14,-0.44,0.16 r=22,0,-24 m=blade_steel
rbox katana_edge 0.018,0.96,0.025,0.004,2 @-0.12,-0.44,0.16 r=22,0,-24 m=visor
rbox katana_guard 0.16,0.03,0.05,0.006,2 @-0.02,-0.02,0.04 r=22,0,-24 m=jacket
attach katana r15_hero:RightHand
attach katana_edge r15_hero:RightHand
attach katana_guard r15_hero:RightHand
collider upper_torso box
collider katana hitbox
socket HandSocket @0,-0.02,0.04 parent=r15_hero:RightHand
socket HeadTop @0,0.26,0 parent=r15_hero:Head
vfx aura_fx template aura
mat fx_aura #00f0ff vfx=aura_fx blend=add
vfx_ring feet_aura 0.0,1.25,36 @0,0.05,0 m=fx_aura
emitter cyber_motes magic @0,0.2,0 rad=0.95 count=42 life=1.6 speed=0.9 grav=0.4 c1=#00f5ff c2=#ff2a6d i=3.0
anim_preset r15_hero walk
timeline dur=1.2 t=0.25 clip=walk
cam @2.8,1.8,3.6 -> 0,0.95,0 fov=38"#),

        "boss_dragon" => Some(r#"clear; env night
light key dir @5,9,6 c=#ffd2a8 i=1.25
light rim dir @-6,4,-5 c=#ff5511 i=1.2
light mouth_pt point @0,1.0,1.25 c=#ff6600 i=2.8
mat scales #2b2226 r=0.42 m=0.35 tex=scales:#3d2b30,#181216,s=5,b=0.35
mat lava #ff5500 r=0.1 e=#ff4400 ei=3.4
mat horn #c8bba4 r=0.55 m=0.05
# Sculpted SDF Lava Drake Boss (aligned to quadruped rig!)
sdf drake "ell:0,0.72,0.05,0.34,0.28,0.58|s+0.09:cap:0,0.74,0.42,0,0.94,0.68,0.16,0.12|s+0.07:ell:0,0.92,0.84,0.17,0.14,0.24|s+0.08:cap:0,0.68,-0.35,0,0.52,-1.08,0.14,0.04|s+0.07:cap:0.22,0.64,0.36,0.22,0.06,0.38,0.11,0.07|s+0.07:cap:-0.22,0.64,0.36,-0.22,0.06,0.38,0.11,0.07|s+0.07:cap:0.22,0.62,-0.32,0.22,0.06,-0.34,0.12,0.07|s+0.07:cap:-0.22,0.62,-0.32,-0.22,0.06,-0.34,0.12,0.07|s+0.05:ell:0.65,1.06,0.05,0.52,0.05,0.28|s+0.05:ell:-0.65,1.06,0.05,0.52,0.05,0.28" 44 m=scales
sphere core_heart 0.22 @0,0.74,0.42 m=lava
cone horn_l 0.045,0.28,12 @0.11,1.08,0.74 r=-32,0,-18 m=horn
cone horn_r 0.045,0.28,12 @-0.11,1.08,0.74 r=-32,0,18 m=horn
rig beast quadruped h=1.1 @0,0,0
bind drake beast smooth=4.0
bind core_heart beast smooth=4.0
bind horn_l beast smooth=4.0
bind horn_r beast smooth=4.0
collider drake convex
socket socket_mouth @0,0.88,1.08 parent=beast:head
vfx breath_fx template fireball
vfx ring_fx template shockwave
mat fx_breath #ff4400 vfx=breath_fx blend=add
mat fx_ring #ff3300 vfx=ring_fx blend=add
vfx_cone flame_breath 0.14,0.58,1.45,28 @0,0.88,1.62 r=90,0,0 m=fx_breath
vfx_ring lava_ring 0.0,1.95,40 @0,0.06,0 m=fx_ring
emitter breath_sparks burst @0,0.88,1.25 count=54 interval=1.2 life=0.9 speed=3.0 spread=45 grav=-1.8 size=0.14,0.02 c1=#ffee88 c2=#ff2200 i=3.4
timeline dur=2.2 t=0.55
cam @3.4,2.1,3.9 -> 0,0.75,0.25 fov=40"#),

        "sci_fi_rifle" => Some(r#"clear; env studio
light key dir @5,8,6 c=#fff5ea i=1.45
light rim dir @-5,4,-5 c=#66b8ff i=1.0
light muzzle_pt point @0,0.77,1.48 c=#00e8ff i=1.6
mat gunmetal #2c3340 r=0.28 m=0.88 tex=brushed:#3a4354,#1f2530,s=4,b=0.15
mat polymer #1c2028 r=0.52 m=0.15 tex=carbon:#262b36,#161920,s=3,b=0.12
mat accent #e66824 r=0.26 m=0.4
mat plasma #00f0ff r=0.08 e=#00e8ff ei=3.0
# Main Receiver, Barrel Shroud, Plasma Coils, Stock, Grip & Seated Holo-Sight
rbox receiver 0.22,0.26,1.18,0.03,2 @0,0.74,0.0 m=gunmetal
rbox upper_rail 0.12,0.07,0.96,0.015,2 @0,0.90,0.05 m=polymer
rbox barrel_shroud 0.14,0.16,0.68,0.02,2 @0,0.76,0.82 m=gunmetal
rcyl barrel 0.038,0.038,0.85,0.008,20 @0,0.77,0.95 r=90,0,0 m=gunmetal
rcyl muzzle_brake 0.055,0.055,0.12,0.01,20 @0,0.77,1.38 r=90,0,0 m=accent
rbox plasma_cell 0.18,0.08,0.42,0.02,2 @0,0.76,0.36 m=plasma
rbox stock 0.16,0.28,0.58,0.03,2 @0,0.68,-0.82 m=polymer
rbox grip 0.11,0.34,0.14,0.02,2 @0,0.48,-0.22 r=18,0,0 m=polymer
rbox mag 0.10,0.36,0.18,0.02,2 @0,0.46,0.28 r=-12,0,0 m=accent
rbox scope_mount 0.07,0.06,0.18,0.01,2 @0,0.95,-0.02 m=polymer
rbox scope_body 0.11,0.11,0.32,0.02,2 @0,1.01,-0.02 m=gunmetal
rbox scope_lens 0.08,0.08,0.03,0.01,2 @0,1.01,0.14 m=plasma
collider receiver box
socket socket_muzzle @0,0.77,1.45 parent=barrel
socket socket_grip @0,0.46,-0.22 parent=grip
socket socket_scope @0,1.01,-0.02 parent=scope_body
emitter muzzle_flash burst @0,0.77,1.46 shape=sphere rad=0.05 count=26 interval=0.8 life=0.35 speed=0.85 spread=180 grav=0.0 size=0.065,0.01 c1=#ffffff c2=#00ccff i=2.4
timeline dur=1.6 t=0.14
cam @2.2,1.22,2.35 -> 0,0.74,0.18 fov=36"#),

        "dungeon_kit" => Some(r#"clear; env night
light key dir @4,9,5 c=#b8ccff i=0.78
light torch_l point @-1.55,1.85,-1.55 c=#ff7722 i=2.4
light torch_r point @1.55,1.85,-1.55 c=#ff7722 i=2.4
light altar_pt point @0,1.05,0.55 c=#44ddff i=2.0
mat stone_flr #303542 r=0.78 m=0.08 tex=tiles:#3a4050,#222630,s=6,b=0.35
mat stone_wall #383d4a r=0.82 m=0.05 tex=brick:#444b5c,#252a34,s=5,b=0.42
mat wood #5c3a22 r=0.72 m=0.05 tex=wood:#6e462a,#3d2414,s=4,b=0.28
mat gold #dca83e r=0.22 m=0.92
# Modular Tileable Floor (NavMesh) + Back Wall + Framing Side Pillars (clear sightline!)
box floor_tile 5.4,0.24,5.0 @0,-0.12,0 m=stone_flr
collider floor_tile navmesh
rbox back_wall 5.4,2.8,0.36,0.04,2 @0,1.4,-2.25 m=stone_wall
collider back_wall box
rcyl pil_fl 0.24,0.28,2.7,0.04,16 @-2.4,1.35,1.5 m=stone_wall
rcyl pil_fr 0.24,0.28,2.7,0.04,16 @2.4,1.35,1.5 m=stone_wall
rcyl pil_bl 0.24,0.28,2.7,0.04,16 @-2.4,1.35,-1.75 m=stone_wall
rcyl pil_br 0.24,0.28,2.7,0.04,16 @2.4,1.35,-1.75 m=stone_wall
collider pil_fl capsule; collider pil_fr capsule; collider pil_bl capsule; collider pil_br capsule
# Twin Wall Torches with Crisp 3D Fire Emitters
cyl torch_stick_l 0.04,0.05,0.55,12 @-1.55,1.55,-1.92 r=22,0,0 m=wood
cyl torch_stick_r 0.04,0.05,0.55,12 @1.55,1.55,-1.92 r=22,0,0 m=wood
emitter torch_fire_l fire @-1.55,1.84,-1.78 rad=0.14 count=28 life=0.75 speed=0.85 grav=1.1 size=0.13,0.025 c1=#ffee66 c2=#ff3300 i=2.4
emitter torch_fire_r fire @1.55,1.84,-1.78 rad=0.14 count=28 life=0.75 speed=0.85 grav=1.1 size=0.13,0.025 c1=#ffee66 c2=#ff3300 i=2.4
# Loot Chest with Collider & Morph Target + Arcane Rune Pad
rbox chest_base 0.96,0.52,0.60,0.04,2 @0,0.26,-0.95 m=wood
rbox chest_trim 1.00,0.09,0.64,0.02,2 @0,0.48,-0.95 m=gold
rbox chest_lock 0.14,0.16,0.06,0.015,2 @0,0.44,-0.63 m=gold
collider chest_base box
morph chest_base open_puff inflate 0.06
socket socket_loot @0,0.62,-0.95 parent=chest_base
vfx rune_fx template aura
vfx rune_fx set hex_grid i=1.2
vfx rune_fx set energy_flow i=1.0
mat fx_rune #00d8ff vfx=rune_fx blend=add
vfx_ring altar_sigil 0.0,1.28,40 @0,0.04,0.65 m=fx_rune
emitter rune_motes magic @0,0.15,0.65 rad=1.05 count=30 life=1.8 speed=0.75 grav=0.35 size=0.08,0.015 c1=#00f0ff c2=#7744ff i=2.4
timeline dur=2.4 t=0.6
cam @1.25,2.65,5.1 -> 0,0.92,-0.35 fov=42"#),

        "vfx_lightning" => Some(r#"clear; env night
light key dir @5,8,6 c=#aac8ff i=0.75
light bolt_pt point @0,1.2,0 c=#44aaff i=3.2
mat basalt #1e222c r=0.52 m=0.25 tex=plaster:#282e3c,#14171f,s=4,b=0.25
mat bolt_core_mat #ffffff r=0.05 e=#66ddff ei=3.8
mat bolt_arc_mat #66ccff r=0.08 e=#3399ff ei=2.8
vfx bolt_fx template lightning
vfx bolt_fx set bolt_main i=1.6
vfx bolt_fx set bolt_secondary i=1.2
vfx bolt_fx set sparks o=0.0
vfx impact_fx template shockwave
vfx impact_fx set ring_primary c1=#1155ff c2=#aaf8ff i=2.0
vfx impact_fx set ring_echo c1=#5522ff c2=#55ddff i=1.5
vfx impact_fx set cracks c1=#2277ff c2=#cceeff i=1.4
mat fx_bolt #44aaff vfx=bolt_fx blend=add
mat fx_impact #44ccff vfx=impact_fx blend=add
rcyl plinth 1.6,1.8,0.14,0.03,40 @0,0.07,0 m=basalt
# Jagged 3D High-Voltage Lightning Bolt + Branching Arcs Striking Center!
tube bolt_main_3d 0.12,2.85,-0.08;-0.24,2.22,0.18;0.28,1.62,-0.14;-0.22,1.02,0.22;0.14,0.52,-0.06;0,0.16,0 0.042 10 @0,0,0 m=bolt_core_mat
tube bolt_branch_a -0.24,2.22,0.18;-0.68,1.72,0.38;-0.42,1.22,0.52;-0.85,0.68,0.45 0.022 8 @0,0,0 m=bolt_arc_mat
tube bolt_branch_b 0.28,1.62,-0.14;0.74,1.24,-0.32;0.52,0.76,0.18;0.88,0.28,0.12 0.022 8 @0,0,0 m=bolt_arc_mat
vfx_cone bolt_aura 0.25,0.62,2.55,24 @0,1.45,0 m=fx_bolt
vfx_ring shock_base 0.0,1.82,40 @0,0.17,0 m=fx_impact
emitter thunder_sparks burst @0,0.24,0 shape=ring rad=0.22 count=34 interval=0.75 life=0.7 speed=2.8 spread=110 grav=-5.5 size=0.065,0.01 c1=#ffffff c2=#3388ff i=2.8
timeline dur=1.5 t=0.28
cam @4.0,2.45,4.8 -> 0,1.25,0 fov=40"#),

        "vfx_heal" => Some(r#"clear; env night
light key dir @5,8,6 c=#d4f8df i=0.85
light heal_pt point @0,1.05,0 c=#22dd88 i=2.2
mat marble #cfd9d2 r=0.38 m=0.08 tex=marble:#dde6e0,#96aa9c,s=3,b=0.18
vfx heal_aura template aura
vfx heal_aura set hex_grid c1=#006633 c2=#33dd88 i=1.05 o=0.78
vfx heal_aura set energy_flow c1=#008844 c2=#ffcc33 i=0.95 o=0.65
vfx heal_aura set pulse c1=#22cc77 c2=#ffee88 i=1.25 o=0.75
vfx heal_aura add top_fade gradient blend=mul o=1.0
vfx heal_floor template aura
vfx heal_floor set hex_grid c1=#005533 c2=#22cc77 i=0.95 o=0.8
vfx heal_floor set energy_flow c1=#007744 c2=#eeaa22 i=0.85 o=0.6
vfx heal_floor set pulse c1=#33ee88 c2=#ffee77 i=1.15 o=0.7
vfx heal_floor add edge_mask radial blend=mul o=1.0
mat fx_heal_beam #22dd88 vfx=heal_aura blend=add
mat fx_heal_floor #22dd88 vfx=heal_floor blend=add
rcyl shrine 1.55,1.72,0.14,0.03,40 @0,0.07,0 m=marble
vfx_ring heal_circle 0.0,1.62,44 @0,0.16,0 m=fx_heal_floor
vfx_cone light_pillar 0.96,0.58,2.25,32 @0,1.28,0 m=fx_heal_beam
vfx_dome sanctuary_dome 1.25,1.15,32,16 @0,0.16,0 m=fx_heal_beam
emitter heal_motes magic @0,0.22,0 rad=1.05 count=42 life=2.0 speed=0.95 grav=0.45 size=0.085,0.015 c1=#ffee77 c2=#11cc77 i=2.4
anim heal_circle ry=24 speed=1.0
timeline dur=3.0 t=0.6
cam @4.0,2.45,4.8 -> 0,1.12,0 fov=40"#),

        "crystal_potion" => Some(r#"clear; env night
light key dir @5,8,6 c=#fff4e4 i=1.45
light rim dir @-5,4,-4 c=#55ccff i=1.15
light potion_pt point @0,0.75,0.45 c=#00d4ff i=1.6
mat oak #4e331f r=0.68 m=0.05 tex=wood:#5c3c24,#331e10,s=4,b=0.3
mat glass #dcf8ff r=0.03 m=0.0 cc=1.0 tr=0.96 ior=1.50
mat elixir #0098ee r=0.08 m=0.0 e=#00aaff ei=1.15 tr=0.35 ior=1.33
mat cork #a87b4b r=0.88 m=0.0 tex=noise:#b88a58,#7d5630,s=6,b=0.45
mat gold #e0b44a r=0.2 m=0.95
# Carved Pedestal + Smooth Refractive Crystal Flask + Deep Glowing Mana Elixir + Gold Collar + Cork
rcyl coaster 0.85,0.95,0.12,0.03,44 @0,0.06,0 m=oak
lathe flask 0,0.12;0.38,0.12;0.54,0.24;0.63,0.42;0.66,0.62;0.63,0.84;0.54,1.04;0.38,1.20;0.24,1.34;0.22,1.62;0.29,1.69;0.22,1.72;0.17,1.62;0.18,1.34;0.33,1.18;0.48,1.02;0.56,0.82;0.58,0.62;0.56,0.44;0.48,0.28;0.34,0.18;0,0.18 48 @0,0,0 m=glass
lathe liquid 0,0.20;0.34,0.20;0.47,0.32;0.54,0.48;0.55,0.66;0.52,0.84;0.44,0.96;0.26,0.94;0,0.95 44 @0,0,0 m=elixir
torus collar 0.23,0.038,16,40 @0,1.34,0 m=gold
rcyl stopper 0.16,0.13,0.28,0.02,28 @0,1.74,0 m=cork
sphere mote1 0.035 @-0.78,1.18,0.32 m=elixir
sphere mote2 0.028 @0.84,1.42,-0.15 m=elixir
sphere mote3 0.032 @0.68,0.72,0.65 m=elixir
sphere mote4 0.025 @-0.62,1.58,-0.25 m=elixir
cam @2.55,1.62,3.15 -> 0,0.90,0 fov=38 dof=0.024"#),

        "knight_banner" => Some(r#"clear; env sunset
light key dir @5,8,6 c=#ffdfb8 i=1.45
light rim dir @-6,4,-4 c=#7799ff i=0.9
light ember_pt point @0.6,0.7,0.6 c=#ff6611 i=1.8
mat stone #3e424c r=0.82 m=0.05 tex=cobble:#525866,#292d34,s=4,b=0.65
mat gold #e0b244 r=0.22 m=0.95
mat steel #b8c4d2 r=0.26 m=0.9 tex=brushed:#cfdbe8,#8b98a8,s=3,b=0.16
mat cloth_red #a61420 r=0.84 m=0.04 tex=fabric:#b81826,#7a0c14,s=6,b=0.25
# Stone Pedestal + Steel Pole + Gold Spearhead + Verlet Cloth Wind-Simulated Banner!
rcyl base 0.72,0.88,0.22,0.04,32 @0,0.11,0 m=stone
cyl pole 0.045,0.055,3.2,20 @0,1.72,0 m=steel
cone spear 0.11,0.38,16 @0,3.45,0 m=gold
cyl crossbar 0.032,0.032,1.55,16 @0,2.95,0.06 r=0,0,90 m=gold
sphere finial_l 0.065 @-0.78,2.95,0.06 m=gold
sphere finial_r 0.065 @0.78,2.95,0.06 m=gold
plane banner_cloth 1.32,2.05,18,24 @0,1.92,0.08 r=90,0,0 m=cloth_red
mod banner_cloth cloth:2.4,9.8,36,0.5
emitter war_embers fire @0.65,0.25,0.45 rad=0.35 count=32 life=1.4 speed=1.15 grav=0.8 size=0.055,0.012 c1=#ffee66 c2=#ff3300 i=2.2
cam @3.48,2.22,4.48 -> 0,1.72,0.15 fov=40"#),

        "pixel_cannon" => Some(r#"clear; env icon
mat ink #07060d shade=unlit bloom=0 outline=0.034
mat ink_heavy #07060d shade=unlit bloom=0 outline=0.044
mat muz_left #8482b2 shade=unlit bloom=0 tex=px:#07060d,#eaecff,#c8cce8,#8684b4,#6a6696,#484470,#120e1e|00000000000000/02222222222220/02444444444420/02446446446420/02445445445420/02444444444420/02446446446420/02445445445420/02444444444420/02333333332220/02222221111110/01111111111110/02222222222220/00000000000000
mat muz_bot #605c8e shade=unlit bloom=0 tex=px:#07060d,#7c78aa,#605c8e,#484472,#2c284c,#100c1c|00000000000000/01111111111110/01222222222210/01235223522310/01234223422310/01222222222210/01235223522310/01234223422310/01222222222210/01235223522310/01234223422310/01222222222210/01333333333310/00000000000000
mat muz_front_face #8c8ebc shade=unlit bloom=0 tex=px:#b0b4e0,#8c8ebc,#6a6898|00001111/00011122/00111222/01112222/11122222/11222222
mat cyan_glow #24f4ff e=#24f4ff ei=1.0 shade=unlit bloom=0
mat cyan_collar #24f4ff shade=unlit bloom=0 outline=0.026 tex=px:#07060d,!#80fcff,!#24f2ff,!#04c6e4|000000/111111/222222*5/333333*2/000000
mat body_left #8c8cb8 shade=unlit bloom=0 tex=px:#07060d,!#68fbff,!#1eeeff,#064866,#dce0f8,#a6a8d2,#7876a4,#262242|0000000000000000000000000000/0000000000000000000000000000/0013131313131313131313131300/0023232323232323232323232300*4/0013131313131313131313131300/0000000000000000000000000000/0057657657657657657657657500*3/0000000000000000000000000000/0444444444444444444444444440/0555555555555555555555555550/0000000000000000000000000000
mat body_bot #545082 shade=unlit bloom=0 tex=px:#07060d,#6e6aa0,#565284,#403c6a,#2a264c|000000000000/011111111110/022222222220/044444444440/033333333330/044444444440/022222222220/044444444440/033333333330/044444444440/022222222220/044444444440/033333333330/044444444440/022222222220/044444444440/033333333330/044444444440/022222222220/044444444440/033333333330/044444444440/022222222220/044444444440/033333333330/044444444440/022222222220/044444444440/033333333330/044444444440/022222222220/000000000000
mat rear_bot #8480b4 shade=unlit bloom=0 tex=px:#07060d,#b2b2dc,#8682b6,#625e92|0000000000/0111111110/0222222220*6/0333333330/0000000000
mat breech_left #8480b0 shade=unlit bloom=0 tex=px:#07060d,#dce0f8,#a6a8d2,#7c78aa,#201c38|00000000000000/02222222222220/03434343434330*3/03333333333330/02424242424220*2/00000000000000/01111111111110/02222222222220/00000000000000
mat canister_mat #9698c2 shade=unlit bloom=0 outline=0.028 tex=px:#07060d,#d4d8f2,#9a9cc6,!#78fcff,!#1ceeff,#26223e,#9a9ac4|00000000/11111111*2/22222222/00000000/33333333/44444444*3/00000000/55555555*2/00000000/66666666*2/00000000
mat can_cap #302e48 shade=unlit bloom=0 outline=0.028 tex=px:#07060d,#6a6a92,#2c2a44|000000/011110/012210/012210/011110/000000
mat stock_body #70346a shade=unlit bloom=0 outline=0.028 tex=px:#07060d,#9c5892,#72366c,#4a1e46,#2c102a|00000000/01111110/02222220*5/03333330*2/04444440/00000000
mat stock_left #70346a shade=unlit bloom=0 tex=px:#07060d,#a6609c,#763a70,#4c2048,#2e122c,!#2ef7ff|000000000000/011111111110/012200222220/012050222220*6/012200222220/023333333330/034444444440/000000000000
mat grip_mat #642c60 shade=unlit bloom=0 outline=0.024 tex=px:#07060d,#94508a,#662e62,#3e183c,#200a20|00000000/01111110/04444440/02222220/04444440/01111110/04444440/02222220/04444440/03333330/00000000
mat pommel_mat #5c325e shade=unlit bloom=0 outline=0.026 tex=px:#07060d,#9a94be,#7a74a2,#4c244a,#2a1028|00000000/03333330/01111110/02222220/04444440/00000000
mat trig_mat #1c0c20 shade=unlit bloom=0 outline=0.020
pivot gun @0,0,0 r=-28,0,0
extrude muz_core -0.57,-0.35;0.57,-0.35;0.0,0.63 0.86 @0,0,1.42 m=ink_heavy parent=gun
quad muz_l 0.84,1.12 @-0.294,0.145,1.42 r=0,-90,-30 m=muz_left parent=gun
quad muz_b 1.12,0.84 @0,-0.358,1.42 r=90,0,0 m=muz_bot parent=gun
extrude muz_front_lav -0.43,-0.26;0.43,-0.26;0.0,0.48 0.03 @0,0,1.855 m=muz_front_face parent=gun
extrude muz_front_blk -0.29,-0.17;0.29,-0.17;0.0,0.33 0.03 @0,0,1.870 m=ink parent=gun
extrude muz_front_cyan -0.19,-0.11;0.19,-0.11;0.0,0.22 0.03 @0,0,1.882 m=cyan_glow parent=gun
extrude collar_tri -0.54,-0.33;0.54,-0.33;0.0,0.60 0.23 @0,0,0.88 m=cyan_collar parent=gun
extrude body_front_lip -0.61,-0.37;0.61,-0.37;0.0,0.68 0.14 @0,0,0.72 m=ink_heavy parent=gun
extrude body_core -0.59,-0.35;0.59,-0.35;0.0,0.66 1.40 @0,0,0.02 m=ink parent=gun
quad body_l 1.56,1.14 @-0.304,0.158,-0.10 r=0,-90,-30 m=body_left parent=gun
quad body_b 1.14,1.32 @0,-0.359,0.02 r=90,0,0 m=body_bot parent=gun
extrude body_rear_lip -0.59,-0.35;0.59,-0.35;0.0,0.65 0.18 @0,0,-0.72 m=ink_heavy parent=gun
extrude rear_belly -0.51,-0.26;0.51,-0.26;0.0,0.55 0.72 @0,0.0,-1.08 m=ink parent=gun
quad rear_belly_b 0.98,0.72 @0,-0.275,-1.04 r=90,0,0 m=rear_bot parent=gun
extrude breech_core -0.49,-0.27;0.49,-0.27;0.0,0.54 0.64 @0,0.0,-1.36 m=ink parent=gun
quad breech_l 0.64,0.94 @-0.253,0.138,-1.36 r=0,-90,-30 m=breech_left parent=gun
cyl can_front 0.195,0.195,0.75,10 @-0.44,0.39,-1.18 r=0,0,60 m=canister_mat parent=gun
cyl can_front_cap 0.205,0.205,0.055,10 @-0.77,0.58,-1.18 r=0,0,60 m=can_cap parent=gun
cyl can_rear  0.195,0.195,0.75,10 @-0.44,0.39,-1.60 r=0,0,60 m=canister_mat parent=gun
cyl can_rear_cap  0.205,0.205,0.055,10 @-0.77,0.58,-1.60 r=0,0,60 m=can_cap parent=gun
box stock 0.44,0.96,0.58 @0,-0.41,-1.92 m=stock_body parent=gun
quad stock_l 0.56,0.94 @-0.228,-0.41,-1.92 r=0,-90,0 m=stock_left parent=gun
box trig_box 0.36,0.20,0.42 @0,-0.35,-1.40 m=trig_mat parent=gun
quad trig_dot_l 0.10,0.08 @-0.188,-0.33,-1.34 r=0,-90,0 m=cyan_glow parent=gun
box grip 0.27,0.54,0.30 @0,-0.70,-1.42 r=0,0,0 m=grip_mat parent=gun
box pommel 0.42,0.22,0.48 @0,-1.05,-1.42 r=0,0,0 m=pommel_mat parent=gun
light key dir @-3,4,6 c=#ffffff i=1.2
cam @-2.96,0.48,3.82 -> -0.06,-0.10,0.02 fov=43 roll=3"#),

        "seat_ibiza" => Some(r#"clear; env day
light key dir @-4.5,7.8,6.5 c=#fff6e6 i=1.32
light fill dir @6.5,4.2,3.5 c=#d8e8ff i=0.35
light rim dir @3.5,5.0,-6.5 c=#eef6ff i=0.45
mat paint #a80612 r=0.06 m=0.72 cc=0.75
mat paint_dark #640308 r=0.10 m=0.65 cc=0.65
mat roof_black #080a0e r=0.04 m=0.25 cc=0.95
mat trim_black #0e1014 r=0.20 m=0.20 cc=0.55
mat matte_black #0b0d11 r=0.84 m=0.04
mat honeycomb #0b0d11 r=0.50 m=0.18 tex=hex_armor:#222630,#050608,s=14,b=0.55
mat glass #070d14 r=0.02 m=0.38 cc=0.95 tr=0.12 ior=1.52
mat chrome #eef3f9 r=0.05 m=0.98 cc=0.85
mat rim_silver #e8eef6 r=0.07 m=0.96 cc=0.80
mat rim_black #0a0c10 r=0.09 m=0.32 cc=0.85
mat tire #15171b r=0.84 m=0.04 tex=noise:#1e2127,#0f1115,s=16,b=0.22
mat rotor #505660 r=0.30 m=0.90 tex=brushed:#666d7a,#3c414a,s=4,b=0.18
mat caliper #e80a16 r=0.16 m=0.25 cc=0.9
mat drl #ffffff r=0.04 e=#f6fbff ei=2.0 bloom=0.12
mat fog_lens #1e2630 r=0.04 m=0.55 cc=1.0
mat tail_led #c80812 r=0.06 e=#ff101c ei=1.2 bloom=0.15
mat interior #0c0e12 r=0.90 m=0.02
mat concrete #8c8a84 r=0.88 m=0.02 tex=plaster:#96948e,#7e7c76,s=10,b=0.14
mat curb_teal #223b3f r=0.82 m=0.04 tex=noise:#2b484d,#1a2f33,s=8,b=0.10
mat plate_mat #e8ecf0 r=0.26 m=0.06 cc=0.4 shade=pbr tex=px:#e8ecf0,#1646aa,#101216,#ffd838|111100000000000000000000000000000000/113100222022202220020000202220220000/111100002020200020220000202000202000/111100222020202220020000202200220000/111100200020202000020000202000202000/111100222022202220222000202000202000/110100000000000000000000000000000000/111100000000000000000000000000000000
plane ground 180,180,2,2 @0,0,0 m=concrete
box curb_strip 32,0.010,3.2 @3.85,0.003,4.25 r=0,-43,0 m=curb_teal
loft body "-1.86:0,0.28;0.48,0.30;0.68,0.44;0.74,0.72;0.68,0.88!;0.50,0.94;0,0.95;-0.50,0.94;-0.68,0.88!;-0.74,0.72;-0.68,0.44;-0.48,0.30|-1.72:0,0.22;0.66,0.23;0.82,0.36;0.87,0.72;0.83,0.90!;0.62,0.95;0,0.96;-0.62,0.95;-0.83,0.90!;-0.87,0.72;-0.82,0.36;-0.66,0.23|-1.26:0,0.20;0.58,0.21;0.60,0.62;0.88,0.75;0.86,0.90!;0.65,0.94;0,0.94;-0.65,0.94;-0.86,0.90!;-0.88,0.75;-0.60,0.62;-0.58,0.21|-0.78:0,0.18;0.82,0.19!;0.88,0.30;0.83,0.56;0.89,0.84!;0.68,0.91;0,0.91;-0.68,0.91;-0.89,0.84!;-0.83,0.56;-0.88,0.30;-0.82,0.19!|0.00:0,0.18;0.83,0.19!;0.88,0.30;0.82,0.54;0.89,0.82!;0.68,0.89;0,0.88;-0.68,0.89;-0.89,0.82!;-0.82,0.54;-0.88,0.30;-0.83,0.19!|0.76:0,0.18;0.82,0.19!;0.87,0.30;0.83,0.54;0.88,0.80!;0.68,0.86;0,0.85;-0.68,0.86;-0.88,0.80!;-0.83,0.54;-0.87,0.30;-0.82,0.19!|1.26:0,0.18;0.58,0.20;0.60,0.60;0.88,0.71;0.85,0.79!;0.64,0.82;0,0.80;-0.64,0.82;-0.85,0.79!;-0.88,0.71;-0.60,0.60;-0.58,0.20|1.66:0,0.19;0.70,0.20;0.81,0.34;0.80,0.56;0.73,0.70;0.52,0.75;0,0.74;-0.52,0.75;-0.73,0.70;-0.80,0.56;-0.81,0.34;-0.70,0.20|1.88:0,0.20;0.56,0.21;0.66,0.34;0.66,0.50;0.56,0.63;0.38,0.67;0,0.67;-0.38,0.67;-0.56,0.63;-0.66,0.50;-0.66,0.34;-0.56,0.21|1.98:0,0.21;0.40,0.22;0.48,0.34;0.48,0.48;0.40,0.58;0.24,0.61;0,0.61;-0.24,0.61;-0.40,0.58;-0.48,0.48;-0.48,0.34;-0.40,0.22" 5 @0,0,0 m=paint
rbox liner_f 1.24,0.40,0.62,0.06,2 @0,0.46,1.26 m=matte_black
rbox liner_r 1.24,0.40,0.62,0.06,2 @0,0.46,-1.26 m=matte_black
rbox underbody 1.44,0.06,3.50,0.02,2 @0,0.17,0.0 m=matte_black
loft cabin_core "-1.36:0,0.88;0.52,0.89;0.50,1.06;0.38,1.22;0,1.25;-0.38,1.22;-0.50,1.06;-0.52,0.89|-0.75:0,0.86;0.62,0.87;0.58,1.10;0.46,1.26;0,1.29;-0.46,1.26;-0.58,1.10;-0.62,0.87|-0.05:0,0.84;0.64,0.85;0.60,1.09;0.47,1.27;0,1.30;-0.47,1.27;-0.60,1.09;-0.64,0.85|0.46:0,0.82;0.60,0.83;0.56,1.02;0.42,1.19;0,1.21;-0.42,1.19;-0.56,1.02;-0.60,0.83" 4 @0,0,0 m=interior
loft cabin_glass "-1.54:0,0.92;0.52,0.93;0.52,1.01;0.40,1.11;0,1.13;-0.40,1.11;-0.52,1.01;-0.52,0.93|-1.22:0,0.91;0.66,0.93;0.65,1.09;0.53,1.26;0,1.29;-0.53,1.26;-0.65,1.09;-0.66,0.93|-0.76:0,0.89;0.75,0.90;0.71,1.12;0.57,1.31;0,1.34;-0.57,1.31;-0.71,1.12;-0.75,0.90|-0.08:0,0.86;0.77,0.87;0.72,1.11;0.58,1.32;0,1.35;-0.58,1.32;-0.72,1.11;-0.77,0.87|0.36:0,0.84;0.75,0.85;0.69,1.06;0.56,1.27;0,1.30;-0.56,1.27;-0.69,1.06;-0.75,0.85|0.94:0,0.81;0.70,0.82;0.66,0.86;0.52,0.90;0,0.91;-0.52,0.90;-0.66,0.86;-0.70,0.82" 5 @0,0,0 m=glass
loft rear_hatch_shell "-1.72:0,0.92;0.70,0.92;0.68,0.99;0.50,1.05;0,1.07;-0.50,1.05;-0.68,0.99;-0.70,0.92|-1.46:0,0.92;0.69,0.93;0.66,1.10;0.52,1.24;0,1.26;-0.52,1.24;-0.66,1.10;-0.69,0.93|-1.20:0,1.21;0.55,1.22;0.53,1.28;0,1.30;-0.53,1.28;-0.55,1.22" 4 @0,0,0 m=paint
loft roof_cap "-1.22:0,1.27;0.51,1.26;0.51,1.29;0,1.31;-0.51,1.29;-0.51,1.26|-0.76:0,1.31;0.55,1.30;0.55,1.33;0,1.36;-0.55,1.33;-0.55,1.30|-0.08:0,1.32;0.56,1.31;0.56,1.34;0,1.37;-0.56,1.34;-0.56,1.31|0.34:0,1.28;0.54,1.27;0.54,1.30;0,1.32;-0.54,1.30;-0.54,1.27" 4 @0,0,0 m=roof_black
tube a_rail_l -0.68,0.83,0.90;-0.62,1.08,0.56;-0.56,1.29,0.22;-0.56,1.32,-0.55;-0.54,1.28,-1.18 0.025 10 @0,0,0 m=paint
tube a_rail_r 0.68,0.83,0.90;0.62,1.08,0.56;0.56,1.29,0.22;0.56,1.32,-0.55;0.54,1.28,-1.18 0.025 10 @0,0,0 m=paint
cyl antenna_base 0.018,0.024,0.022,10 @0,1.33,-1.08 m=matte_black
cyl antenna_whip 0.004,0.007,0.20,8 @0,1.42,-1.14 r=-26,0,0 m=matte_black
rbox bpillar_l 0.035,0.44,0.10,0.010,2 @-0.67,1.09,-0.16 r=0,0,-22 m=roof_black
rbox bpillar_r 0.035,0.44,0.10,0.010,2 @0.67,1.09,-0.16 r=0,0,22 m=roof_black
tube win_trim_l -0.76,0.86,0.68;-0.76,0.88,-0.15;-0.73,0.91,-0.98;-0.68,0.96,-1.28 0.012 8 @0,0,0 m=trim_black
tube win_trim_r 0.76,0.86,0.68;0.76,0.88,-0.15;0.73,0.91,-0.98;0.68,0.96,-1.28 0.012 8 @0,0,0 m=trim_black
extrude grille_mesh -0.34,-0.075;0.34,-0.075;0.41,0.075;-0.41,0.075 0.07 @0,0.56,1.97 r=18,0,0 m=honeycomb
rbox grille_top 0.84,0.020,0.036,0.007,2 @0,0.635,1.98 r=18,0,0 m=chrome
rbox grille_bot 0.70,0.020,0.036,0.007,2 @0,0.485,2.02 r=18,0,0 m=chrome
rbox grille_sl 0.020,0.168,0.036,0.007,2 @-0.375,0.56,2.00 r=18,0,21 m=chrome
rbox grille_sr 0.020,0.168,0.036,0.007,2 @0.375,0.56,2.00 r=18,0,-21 m=chrome
rbox s_back 0.11,0.088,0.024,0.007,2 @0,0.56,2.01 r=18,0,0 m=trim_black
rbox s_top 0.088,0.022,0.016,0.005,2 @0,0.588,2.024 r=18,0,8 m=chrome
rbox s_mid 0.082,0.018,0.016,0.005,2 @0,0.560,2.030 r=18,0,-14 m=chrome
rbox s_bot 0.088,0.022,0.016,0.005,2 @0,0.532,2.036 r=18,0,8 m=chrome
rbox plate_frame 0.49,0.118,0.020,0.005,2 @0,0.395,2.018 m=trim_black
quad plate_face 0.47,0.104 @0,0.395,2.030 m=plate_mat
extrude lower_dam -0.46,-0.072;0.46,-0.072;0.39,0.068;-0.39,0.068 0.09 @0,0.255,1.95 m=honeycomb
rbox chin_lip 1.24,0.022,0.12,0.010,2 @0,0.190,1.94 m=paint_dark
extrude intake_r -0.15,-0.075;0.17,-0.075;0.11,0.075;-0.19,0.075 0.10 @0.64,0.285,1.86 r=0,30,0 m=trim_black
extrude intake_l -0.17,-0.075;0.15,-0.075;0.19,0.075;-0.11,0.075 0.10 @-0.64,0.285,1.86 r=0,-30,0 m=trim_black
cyl fog_r 0.042,0.045,0.04,18 @0.66,0.285,1.90 r=90,30,0 m=fog_lens
cyl fog_l 0.042,0.045,0.04,18 @-0.66,0.285,1.90 r=90,-30,0 m=fog_lens
extrude hl_r -0.24,-0.055;0.25,-0.075;0.19,0.058;-0.21,0.078 0.09 @0.64,0.625,1.80 r=14,35,8 m=trim_black
extrude hl_l -0.25,-0.075;0.24,-0.055;0.21,0.078;-0.19,0.058 0.09 @-0.64,0.625,1.80 r=14,-35,-8 m=trim_black
tube drl_r_top 0.83,0.675,1.67;0.65,0.645,1.87;0.44,0.595,1.99 0.011 10 @0,0,0 m=drl
tube drl_r_bot 0.82,0.585,1.71;0.64,0.560,1.90;0.44,0.595,1.99 0.013 10 @0,0,0 m=drl
tube drl_r_outer 0.83,0.675,1.67;0.82,0.585,1.71 0.011 8 @0,0,0 m=drl
tube drl_l_top -0.83,0.675,1.67;-0.65,0.645,1.87;-0.44,0.595,1.99 0.011 10 @0,0,0 m=drl
tube drl_l_bot -0.82,0.585,1.71;-0.64,0.560,1.90;-0.44,0.595,1.99 0.013 10 @0,0,0 m=drl
tube drl_l_outer -0.83,0.675,1.67;-0.82,0.585,1.71 0.011 8 @0,0,0 m=drl
rbox mstalk_r 0.14,0.045,0.075,0.015,2 @0.81,0.88,0.54 r=0,0,-22 m=matte_black
rbox mir_r 0.23,0.125,0.145,0.052,3 @0.95,0.94,0.52 r=0,14,-6 m=roof_black
rbox mstalk_l 0.14,0.045,0.075,0.015,2 @-0.81,0.88,0.54 r=0,0,22 m=matte_black
rbox mir_l 0.23,0.125,0.145,0.052,3 @-0.95,0.94,0.52 r=0,-14,6 m=roof_black
rbox dh_fr_rec 0.02,0.050,0.18,0.01,2 @0.868,0.79,0.02 m=matte_black
rbox dh_fr 0.046,0.036,0.16,0.015,2 @0.888,0.79,0.02 m=paint
rbox dh_rr_rec 0.02,0.050,0.18,0.01,2 @0.868,0.82,-0.86 m=matte_black
rbox dh_rr 0.046,0.036,0.16,0.015,2 @0.888,0.82,-0.86 m=paint
rbox dh_fl 0.046,0.036,0.16,0.015,2 @-0.888,0.79,0.02 m=paint
rbox dh_rl 0.046,0.036,0.16,0.015,2 @-0.888,0.82,-0.86 m=paint
rbox tail_r 0.25,0.13,0.22,0.03,2 @0.70,0.82,-1.76 r=-8,-24,-6 m=tail_led
rbox tail_l 0.25,0.13,0.22,0.03,2 @-0.70,0.82,-1.76 r=-8,24,6 m=tail_led
rbox rear_diff 1.24,0.12,0.15,0.03,2 @0,0.26,-1.83 m=trim_black
pivot w_fr @0.82,0.338,1.26
torus tire_fr 0.256,0.082,20,44 @0,0,0 r=0,0,90 s=1.0,1.12,1.0 m=tire parent=w_fr
cyl barrel_fr 0.238,0.238,0.14,32 @-0.05,0,0 r=0,0,90 m=rim_black parent=w_fr
torus lip_fr 0.244,0.014,12,40 @0.086,0,0 r=0,0,90 m=rim_silver parent=w_fr
cyl rotor_fr 0.178,0.178,0.018,28 @0.025,0,0 r=0,0,90 m=rotor parent=w_fr
rbox cal_fr 0.050,0.145,0.082,0.018,2 @0.050,0.025,-0.136 r=14,0,0 m=caliper parent=w_fr
cyl hub_fr 0.062,0.062,0.04,20 @0.080,0,0 r=0,0,90 m=rim_black parent=w_fr
cyl cap_fr 0.034,0.034,0.046,18 @0.086,0,0 r=0,0,90 m=chrome parent=w_fr
rbox sp_fr_1 0.022,0.225,0.032,0.007,2 @0.089,0.114,0.042 r=24,0,0 m=rim_silver parent=w_fr
rbox sp_fr_2 0.022,0.225,0.032,0.007,2 @0.089,-0.004,0.122 r=96,0,0 m=rim_silver parent=w_fr
rbox sp_fr_3 0.022,0.225,0.032,0.007,2 @0.089,-0.118,0.036 r=168,0,0 m=rim_silver parent=w_fr
rbox sp_fr_4 0.022,0.225,0.032,0.007,2 @0.089,-0.068,-0.102 r=240,0,0 m=rim_silver parent=w_fr
rbox sp_fr_5 0.022,0.225,0.032,0.007,2 @0.089,0.078,-0.096 r=312,0,0 m=rim_silver parent=w_fr
rbox bk_fr_1 0.026,0.215,0.092,0.010,2 @0.072,0.118,-0.010 r=-2,0,0 m=rim_black parent=w_fr
rbox bk_fr_2 0.026,0.215,0.092,0.010,2 @0.072,0.044,0.110 r=70,0,0 m=rim_black parent=w_fr
rbox bk_fr_3 0.026,0.215,0.092,0.010,2 @0.072,-0.092,0.078 r=142,0,0 m=rim_black parent=w_fr
rbox bk_fr_4 0.026,0.215,0.092,0.010,2 @0.072,-0.098,-0.064 r=214,0,0 m=rim_black parent=w_fr
rbox bk_fr_5 0.026,0.215,0.092,0.010,2 @0.072,0.030,-0.114 r=286,0,0 m=rim_black parent=w_fr
pivot w_rr @0.82,0.338,-1.26
torus tire_rr 0.256,0.082,20,44 @0,0,0 r=0,0,90 s=1.0,1.12,1.0 m=tire parent=w_rr
cyl barrel_rr 0.238,0.238,0.14,32 @-0.05,0,0 r=0,0,90 m=rim_black parent=w_rr
torus lip_rr 0.244,0.014,12,40 @0.086,0,0 r=0,0,90 m=rim_silver parent=w_rr
cyl rotor_rr 0.168,0.168,0.018,28 @0.025,0,0 r=0,0,90 m=rotor parent=w_rr
rbox cal_rr 0.044,0.125,0.070,0.018,2 @0.050,0.02,0.124 r=-14,0,0 m=caliper parent=w_rr
cyl hub_rr 0.062,0.062,0.04,20 @0.080,0,0 r=0,0,90 m=rim_black parent=w_rr
cyl cap_rr 0.034,0.034,0.046,18 @0.086,0,0 r=0,0,90 m=chrome parent=w_rr
rbox sp_rr_1 0.022,0.225,0.032,0.007,2 @0.089,0.114,0.042 r=24,0,0 m=rim_silver parent=w_rr
rbox sp_rr_2 0.022,0.225,0.032,0.007,2 @0.089,-0.004,0.122 r=96,0,0 m=rim_silver parent=w_rr
rbox sp_rr_3 0.022,0.225,0.032,0.007,2 @0.089,-0.118,0.036 r=168,0,0 m=rim_silver parent=w_rr
rbox sp_rr_4 0.022,0.225,0.032,0.007,2 @0.089,-0.068,-0.102 r=240,0,0 m=rim_silver parent=w_rr
rbox sp_rr_5 0.022,0.225,0.032,0.007,2 @0.089,0.078,-0.096 r=312,0,0 m=rim_silver parent=w_rr
rbox bk_rr_1 0.026,0.215,0.092,0.010,2 @0.072,0.118,-0.010 r=-2,0,0 m=rim_black parent=w_rr
rbox bk_rr_2 0.026,0.215,0.092,0.010,2 @0.072,0.044,0.110 r=70,0,0 m=rim_black parent=w_rr
rbox bk_rr_3 0.026,0.215,0.092,0.010,2 @0.072,-0.092,0.078 r=142,0,0 m=rim_black parent=w_rr
rbox bk_rr_4 0.026,0.215,0.092,0.010,2 @0.072,-0.098,-0.064 r=214,0,0 m=rim_black parent=w_rr
rbox bk_rr_5 0.026,0.215,0.092,0.010,2 @0.072,0.030,-0.114 r=286,0,0 m=rim_black parent=w_rr
pivot w_fl @-0.82,0.338,1.26
torus tire_fl 0.256,0.082,20,44 @0,0,0 r=0,0,90 s=1.0,1.12,1.0 m=tire parent=w_fl
cyl barrel_fl 0.238,0.238,0.14,32 @0.05,0,0 r=0,0,90 m=rim_black parent=w_fl
torus lip_fl 0.244,0.014,12,40 @-0.086,0,0 r=0,0,90 m=rim_silver parent=w_fl
pivot w_rl @-0.82,0.338,-1.26
torus tire_rl 0.256,0.082,20,44 @0,0,0 r=0,0,90 s=1.0,1.12,1.0 m=tire parent=w_rl
cyl barrel_rl 0.238,0.238,0.14,32 @0.05,0,0 r=0,0,90 m=rim_black parent=w_rl
torus lip_rl 0.244,0.014,12,40 @-0.086,0,0 r=0,0,90 m=rim_silver parent=w_rl
cam @4.65,0.80,5.05 -> -0.05,0.68,-0.05 fov=28"#),

        _ => None,
    }
}
