pub(super) fn get_dsl(name: &str) -> Option<&'static str> {
    match name {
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
vfx_arc fire_whirl 0.56,1.42,225,28,36 @0,1.26,0 r=24,-18,14 m=fx_inferno
vfx_arc fire_whirl2 0.48,1.24,195,-24,32 @0,1.38,0 r=-22,38,-14 m=fx_inferno
anim aura_shell ry=48 bob=0.06 speed=1.0
anim fire_whirl ry=95 speed=1.0
anim fire_whirl2 ry=-115 speed=1.0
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
vfx_ring portal_halo 0.78,1.38,44 @0,1.62,0.08 r=90,0,0 m=fx_aura
vfx_ring ground_sigil 0.0,1.78,44 @0,0.2,0 m=fx_aura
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

        "roblox_r6" => Some(r#"clear; env studio
light key dir @5,9,6 c=#fff7ea i=1.45
light rim dir @-6,5,-5 c=#7cc8ff i=0.95
mat noob_yellow #f5cd30 r=0.38 m=0.05
mat noob_blue #0d69ac r=0.42 m=0.06
mat noob_green #a4bd47 r=0.45 m=0.05
mat noob_ink #181a20 r=0.30 m=0.10
# Classic Roblox R6 Noob Character (Exact 5-Stud 2:2:1 Blocky Proportions)
rbox Torso 0.72,0.72,0.36,0.025,2 @0,1.08,0 m=noob_blue
rbox Head 0.42,0.38,0.42,0.07,3 @0,1.63,0 m=noob_yellow
box eye_l 0.045,0.08,0.02 @0.08,1.67,0.21 m=noob_ink
box eye_r 0.045,0.08,0.02 @-0.08,1.67,0.21 m=noob_ink
box smile 0.16,0.032,0.02 @0,1.56,0.21 m=noob_ink
rbox LeftArm 0.34,0.72,0.34,0.025,2 @0.54,1.08,0 m=noob_yellow
rbox RightArm 0.34,0.72,0.34,0.025,2 @-0.54,1.08,0 m=noob_yellow
rbox LeftLeg 0.34,0.72,0.34,0.025,2 @0.18,0.36,0 m=noob_green
rbox RightLeg 0.34,0.72,0.34,0.025,2 @-0.18,0.36,0 m=noob_green
# Exact 7-Bone Roblox R6 Skeleton + 100% Rigid Per-Limb Attachment (Zero Taffy Skinning)
rig r6_noob r6 h=1.8 @0,0,0
attach Torso r6_noob:Torso keep
attach Head r6_noob:Head keep
attach eye_l r6_noob:Head keep
attach eye_r r6_noob:Head keep
attach smile r6_noob:Head keep
attach LeftArm "r6_noob:Left Arm" keep
attach RightArm "r6_noob:Right Arm" keep
attach LeftLeg "r6_noob:Left Leg" keep
attach RightLeg "r6_noob:Right Leg" keep
socket RightHand @0,-0.34,0 parent=RightArm
socket LeftHand @0,-0.34,0 parent=LeftArm
socket Chest @0,0.08,0.19 parent=Torso
socket WeaponBase @0,-0.34,0.16 parent=RightArm
socket WeaponTip @0,-0.34,1.24 parent=RightArm
anim_preset r6_noob dance
timeline dur=1.6 t=0.4 clip=dance
cam @2.4,1.6,3.2 -> 0,0.95,0 fov=38"#),

        "roblox_r6_studs" => Some(r#"clear; env studio; units studs
light key dir @14,26,18 c=#fff7ea i=1.45
light rim dir @-18,14,-14 c=#7cc8ff i=0.95
mat noob_yellow #f5cd30 r=0.38 m=0.05
mat noob_blue #0d69ac r=0.42 m=0.06
mat noob_green #a4bd47 r=0.45 m=0.05
mat noob_ink #181a20 r=0.30 m=0.10
# 1:1 Roblox Studs R6 Avatar (5.0 Studs tall, Torso 2x2x1, Limbs 1x2x1, Head 1.2x1.1x1.2)
rbox Torso 2.0,2.0,1.0,0.07,2 @0,3.0,0 m=noob_blue
rbox Head 1.2,1.1,1.2,0.20,3 @0,4.55,0 m=noob_yellow
box eye_l 0.14,0.24,0.06 @0.24,4.66,0.61 m=noob_ink
box eye_r 0.14,0.24,0.06 @-0.24,4.66,0.61 m=noob_ink
box smile 0.46,0.09,0.06 @0,4.35,0.61 m=noob_ink
rbox LeftArm 1.0,2.0,1.0,0.07,2 @1.5,3.0,0 m=noob_yellow
rbox RightArm 1.0,2.0,1.0,0.07,2 @-1.5,3.0,0 m=noob_yellow
rbox LeftLeg 1.0,2.0,1.0,0.07,2 @0.5,1.0,0 m=noob_green
rbox RightLeg 1.0,2.0,1.0,0.07,2 @-0.5,1.0,0 m=noob_green
rig r6_noob r6 h=5.0 @0,0,0
attach Torso r6_noob:Torso keep
attach Head r6_noob:Head keep
attach eye_l r6_noob:Head keep
attach eye_r r6_noob:Head keep
attach smile r6_noob:Head keep
attach LeftArm "r6_noob:Left Arm" keep
attach RightArm "r6_noob:Right Arm" keep
attach LeftLeg "r6_noob:Left Leg" keep
attach RightLeg "r6_noob:Right Leg" keep
socket RightHand @0,-0.95,0 parent=RightArm
socket LeftHand @0,-0.95,0 parent=LeftArm
socket Chest @0,0.22,0.52 parent=Torso
socket WeaponBase @0,-0.95,0.45 parent=RightArm
socket WeaponTip @0,-0.95,3.45 parent=RightArm
anim_preset r6_noob idle
timeline dur=1.2 t=0.0 clip=idle
cam @7.5,5.2,10.5 -> 0,2.8,0 fov=40"#),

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
vfx_arc cyber_ribbon 0.68,1.18,210,16,32 @0,0.24,0 r=8,0,0 m=fx_aura
anim cyber_ribbon ry=65 speed=1.0
anim_preset r15_hero walk
timeline dur=1.2 t=0.25 clip=walk
cam @2.8,1.8,3.6 -> 0,0.95,0 fov=38"#),

        "boss_dragon" => Some(r#"clear; env night
light key dir @5,8,6 c=#ffd9b4 i=1.55
light rim dir @-6,5,-4 c=#ff4408 i=2.35
light cool dir @-5,2,6 c=#3e68b8 i=0.44
light core_pt point @0,0.96,0.82 c=#ff5808 i=2.1
mat obsidian #1d1b24 r=0.52 m=0.22 tex=scales:#343042,#0f0e15,s=9,b=0.45
mat armor #282432 r=0.42 m=0.44 tex=scales:#443e54,#14121b,s=7,b=0.36
mat belly #48261a r=0.54 m=0.14 tex=scales:#663626,#22110b,s=6,b=0.30
mat magma #ff4808 r=0.16 e=#ff4400 ei=2.35 bloom=0.45
mat magma_eye #ffc424 r=0.12 e=#ffaa08 ei=2.4 bloom=0.35
mat wing_mem #2a0907 r=0.62 m=0.05 e=#681406 ei=0.22 bloom=0.05 tex=scales:#5e140a,#140403,s=7,b=0.35
mat horn #d8cab0 r=0.46 m=0.04
mat basalt #1a1921 r=0.86 m=0.06 tex=stone:#2b2936,#0e0d14,s=6,b=0.48
# Organic Sculpted Volcanic Basalt Crag Pedestal with Branching Spline Lava Fissures
sdf rock_mound "ell:0,-0.22,0,1.72,0.28,1.64|s+0.12:ell:-1.02,-0.14,0.48,0.58,0.22,0.52|s+0.12:ell:1.08,-0.12,-0.38,0.54,0.24,0.54|s+0.12:ell:0.18,-0.16,-1.12,0.68,0.20,0.50|s+0.10:ell:-0.62,-0.15,-0.92,0.50,0.18,0.44" 38 m=basalt
spline lava_v1 "0.52,0.01,0.12,0.045|0.76,0.00,0.46,0.036|1.08,-0.04,0.62,0.022|1.34,-0.09,0.88,0.008" 8 m=magma
spline lava_v2 "-0.58,0.00,-0.08,0.042|-0.82,-0.02,0.22,0.030|-1.14,-0.06,0.16,0.018|-1.42,-0.12,0.34,0.008" 8 m=magma
spline lava_v3 "0.10,0.00,-0.62,0.040|0.34,-0.02,-0.92,0.028|0.18,-0.05,-1.28,0.014" 8 m=magma
# Sculpted Bi-Cubic Armored Torso + Seamless Curved S-Neck & Coiling Tail
loft drake "-0.46:0,0.66;0.22,0.73;0.30,0.88;0.20,1.06;0,1.14;-0.20,1.06;-0.30,0.88;-0.22,0.73|-0.04:0,0.66;0.24,0.74;0.33,0.90;0.22,1.12;0,1.20;-0.22,1.12;-0.33,0.90;-0.24,0.74|0.42:0,0.64;0.30,0.76;0.41,0.96;0.28,1.22;0,1.32;-0.28,1.22;-0.41,0.96;-0.30,0.76|0.62:0,0.84;0.18,0.92;0.24,1.06;0.16,1.20;0,1.28;-0.16,1.20;-0.24,1.06;-0.18,0.92" 6 m=obsidian
spline neck "0,0.94,0.22,0.30|0,1.14,0.52,0.21|0,1.38,0.72,0.16|0,1.50,0.94,0.145" 14 m=obsidian
spline tail "0,0.86,-0.32,0.23|0.10,0.74,-0.80,0.145|0.36,0.68,-1.22,0.09|0.68,0.82,-1.44,0.048|0.82,1.06,-1.28,0.012" 14 m=obsidian
# Muscular 3-Segment Digitigrade Beast Legs (Seamless Curved Splines)
spline leg_fl "0.26,0.92,0.38,0.16|0.38,0.62,0.50,0.12|0.32,0.34,0.36,0.095|0.34,0.07,0.52,0.085" 12 m=obsidian
spline leg_fr "-0.26,0.92,0.38,0.16|-0.38,0.62,0.50,0.12|-0.32,0.34,0.36,0.095|-0.34,0.07,0.52,0.085" 12 m=obsidian
spline leg_bl "0.24,0.86,-0.34,0.17|0.36,0.56,-0.26,0.125|0.30,0.30,-0.46,0.092|0.32,0.07,-0.34,0.082" 12 m=obsidian
spline leg_br "-0.24,0.86,-0.34,0.17|-0.36,0.56,-0.26,0.125|-0.30,0.30,-0.46,0.092|-0.32,0.07,-0.34,0.082" 12 m=obsidian
rbox paw_fl 0.21,0.09,0.24,0.03,2 @0.34,0.05,0.55 m=armor
rbox paw_fr 0.21,0.09,0.24,0.03,2 @-0.34,0.05,0.55 m=armor
rbox paw_bl 0.21,0.09,0.24,0.03,2 @0.32,0.05,-0.31 m=armor
rbox paw_br 0.21,0.09,0.24,0.03,2 @-0.32,0.05,-0.31 m=armor
spline cl_fl1 "0.28,0.05,0.62,0.026|0.25,0.03,0.74,0.004" 8 m=horn
spline cl_fl2 "0.34,0.05,0.64,0.030|0.34,0.03,0.78,0.004" 8 m=horn
spline cl_fl3 "0.40,0.05,0.62,0.026|0.43,0.03,0.74,0.004" 8 m=horn
spline cl_fr1 "-0.28,0.05,0.62,0.026|-0.25,0.03,0.74,0.004" 8 m=horn
spline cl_fr2 "-0.34,0.05,0.64,0.030|-0.34,0.03,0.78,0.004" 8 m=horn
spline cl_fr3 "-0.40,0.05,0.62,0.026|-0.43,0.03,0.74,0.004" 8 m=horn
spline cl_bl1 "0.27,0.05,-0.22,0.026|0.24,0.03,-0.10,0.004" 8 m=horn
spline cl_bl2 "0.34,0.05,-0.20,0.030|0.34,0.03,-0.08,0.004" 8 m=horn
spline cl_br1 "-0.27,0.05,-0.22,0.026|-0.24,0.03,-0.10,0.004" 8 m=horn
spline cl_br2 "-0.34,0.05,-0.20,0.030|-0.34,0.03,-0.08,0.004" 8 m=horn
# Visible Glowing Molten Heart Behind Spaced Obsidian Chest Ribs + Dorsal Spine Crest
pivot chest_grp @0,0.91,0.0
sphere core_heart 0.24 @0,0.01,0.45 s=1.08,0.96,0.80 m=magma parent=chest_grp
rbox rib_c1 0.42,0.038,0.10,0.015,2 @0,0.12,0.56 r=18,0,0 m=armor parent=chest_grp
rbox rib_c2 0.38,0.038,0.10,0.015,2 @0,-0.02,0.58 r=10,0,0 m=armor parent=chest_grp
rbox rib_c3 0.32,0.038,0.10,0.015,2 @0,-0.16,0.52 r=4,0,0 m=armor parent=chest_grp
rbox belly1 0.38,0.09,0.22,0.03,2 @0,-0.24,0.16 r=4,0,0 m=belly parent=chest_grp
rbox belly2 0.32,0.08,0.22,0.03,2 @0,-0.23,-0.14 r=-6,0,0 m=belly parent=chest_grp
spline sp_s1 "0,0.34,0.36,0.044|0,0.54,0.24,0.006" 8 m=magma parent=chest_grp
spline sp_s2 "0,0.30,0.10,0.048|0,0.52,-0.04,0.006" 8 m=magma parent=chest_grp
spline sp_s3 "0,0.26,-0.16,0.044|0,0.44,-0.28,0.006" 8 m=magma parent=chest_grp
spline sp_s4 "0,0.22,-0.40,0.040|0,0.38,-0.52,0.006" 8 m=magma parent=chest_grp
# Tapered Lofted Dragon Skull & Snout, Swept Curved Spline Horns, Fangs & Glowing Eyes
pivot head_grp @0,1.48,0.94
loft skull_loft "-0.12:0,-0.08;0.13,-0.04;0.17,0.06;0.11,0.17;0,0.20;-0.11,0.17;-0.17,0.06;-0.13,-0.04|0.12:0,-0.06;0.14,-0.02;0.18,0.07;0.12,0.18;0,0.21;-0.12,0.18;-0.18,0.07;-0.14,-0.02|0.34:0,-0.03;0.09,0.00;0.11,0.05;0.07,0.12;0,0.14;-0.07,0.12;-0.11,0.05;-0.09,0.00|0.54:0,-0.02;0.05,0.00;0.06,0.03;0.04,0.07;0,0.08;-0.04,0.07;-0.06,0.03;-0.05,0.00" 5 m=armor parent=head_grp
sphere eye_l 0.044,10 @0.12,0.09,0.18 s=0.82,0.52,1.2 m=magma_eye parent=head_grp
sphere eye_r 0.044,10 @-0.12,0.09,0.18 s=0.82,0.52,1.2 m=magma_eye parent=head_grp
loft jaw_loft "0.02:0,-0.12;0.10,-0.10;0.11,-0.04;0.07,-0.02;0,-0.02;-0.07,-0.02;-0.11,-0.04;-0.10,-0.10|0.26:0,-0.15;0.07,-0.13;0.08,-0.08;0.05,-0.06;0,-0.06;-0.05,-0.06;-0.08,-0.08;-0.07,-0.13|0.48:0,-0.17;0.04,-0.15;0.05,-0.12;0.03,-0.10;0,-0.10;-0.03,-0.10;-0.05,-0.12;-0.04,-0.15" 4 m=obsidian parent=head_grp
spline fang_ul "0.06,0.00,0.44,0.020|0.06,-0.09,0.46,0.003" 8 m=horn parent=head_grp
spline fang_ur "-0.06,0.00,0.44,0.020|-0.06,-0.09,0.46,0.003" 8 m=horn parent=head_grp
spline fang_ll "0.05,-0.12,0.38,0.018|0.05,-0.04,0.40,0.003" 8 m=horn parent=head_grp
spline fang_lr "-0.05,-0.12,0.38,0.018|-0.05,-0.04,0.40,0.003" 8 m=horn parent=head_grp
spline horn_l "0.09,0.10,-0.02,0.056|0.17,0.25,-0.22,0.042|0.25,0.45,-0.40,0.022|0.21,0.59,-0.52,0.004" 10 m=horn parent=head_grp
spline horn_r "-0.09,0.10,-0.02,0.056|-0.17,0.25,-0.22,0.042|-0.25,0.45,-0.40,0.022|-0.21,0.59,-0.52,0.004" 10 m=horn parent=head_grp
spline cheek_l "0.12,-0.01,0.02,0.032|0.22,0.05,-0.12,0.018|0.28,0.11,-0.24,0.004" 8 m=horn parent=head_grp
spline cheek_r "-0.12,-0.01,0.02,0.032|-0.22,0.05,-0.12,0.018|-0.28,0.11,-0.24,0.004" 8 m=horn parent=head_grp
# Articulated 3D Curved Bat-Wyvern Wings (Spline Bone Spars + Dark Veined Leathery Membrane)
pivot wing_l @0.24,1.08,0.24 r=10,-24,4
extrude w_mem_l 0.0,0.0;0.54,0.44;1.18,0.78;1.76,0.36;1.42,0.14;1.26,-0.20;0.96,0.02;0.74,-0.24;0.44,-0.04;0.14,-0.22 0.024 @0,0,0 m=wing_mem parent=wing_l
spline w_lead_l "0.0,0.0,0.0,0.068|0.54,0.44,0.0,0.052|1.18,0.78,0.0,0.040|1.78,0.35,0.0,0.012" 10 m=armor parent=wing_l
spline w_rib1_l "1.18,0.78,0.0,0.032|1.24,0.26,0.0,0.022|1.26,-0.21,0.0,0.008" 8 m=armor parent=wing_l
spline w_rib2_l "1.18,0.78,0.0,0.030|0.96,0.24,0.0,0.020|0.74,-0.25,0.0,0.008" 8 m=armor parent=wing_l
spline w_rib3_l "0.54,0.44,0.0,0.028|0.36,0.10,0.0,0.018|0.14,-0.23,0.0,0.008" 8 m=armor parent=wing_l
spline w_claw_l "1.18,0.78,0.0,0.036|1.24,0.92,0.04,0.022|1.30,1.02,0.08,0.004" 8 m=horn parent=wing_l
pivot wing_r @-0.24,1.08,0.24 r=10,24,-4
extrude w_mem_r 0.0,0.0;-0.54,0.44;-1.18,0.78;-1.76,0.36;-1.42,0.14;-1.26,-0.20;-0.96,0.02;-0.74,-0.24;-0.44,-0.04;-0.14,-0.22 0.024 @0,0,0 m=wing_mem parent=wing_r
spline w_lead_r "0.0,0.0,0.0,0.068|-0.54,0.44,0.0,0.052|-1.18,0.78,0.0,0.040|-1.78,0.35,0.0,0.012" 10 m=armor parent=wing_r
spline w_rib1_r "-1.18,0.78,0.0,0.032|-1.24,0.26,0.0,0.022|-1.26,-0.21,0.0,0.008" 8 m=armor parent=wing_r
spline w_rib2_r "-1.18,0.78,0.0,0.030|-0.96,0.24,0.0,0.020|-0.74,-0.25,0.0,0.008" 8 m=armor parent=wing_r
spline w_rib3_r "-0.54,0.44,0.0,0.028|-0.36,0.10,0.0,0.018|-0.14,-0.23,0.0,0.008" 8 m=armor parent=wing_r
spline w_claw_r "-1.18,0.78,0.0,0.036|-1.24,0.92,0.04,0.022|-1.30,1.02,0.08,0.004" 8 m=horn parent=wing_r
# Quadruped + Wing Bones Rig (100% bound or bone-attached via `keep`!)
rig beast quadruped h=1.43 @0,0,0
rig beast bone wing_l spine 0.24,1.08,0.24 1.38,1.76,-0.16
rig beast bone wing_r spine -0.24,1.08,0.24 -1.38,1.76,-0.16
bind drake beast smooth=3.6
bind neck beast smooth=3.6
bind tail beast smooth=3.6
bind leg_fl beast smooth=3.6
bind leg_fr beast smooth=3.6
bind leg_bl beast smooth=3.6
bind leg_br beast smooth=3.6
bind paw_fl beast smooth=3.6
bind paw_fr beast smooth=3.6
bind paw_bl beast smooth=3.6
bind paw_br beast smooth=3.6
bind cl_fl1 beast smooth=3.6
bind cl_fl2 beast smooth=3.6
bind cl_fl3 beast smooth=3.6
bind cl_fr1 beast smooth=3.6
bind cl_fr2 beast smooth=3.6
bind cl_fr3 beast smooth=3.6
bind cl_bl1 beast smooth=3.6
bind cl_bl2 beast smooth=3.6
bind cl_br1 beast smooth=3.6
bind cl_br2 beast smooth=3.6
attach chest_grp beast:spine keep
attach head_grp beast:head keep
attach wing_l beast:wing_l keep
attach wing_r beast:wing_r keep
collider drake convex
socket socket_mouth @0,1.44,1.44 parent=beast:head
anim_preset beast walk
key beast:wing_l rot 0.0 0,0,10 ease=smooth
key beast:wing_l rot 0.5 0,0,-10 ease=smooth
key beast:wing_l rot 1.0 0,0,10 ease=smooth
key beast:wing_r rot 0.0 0,0,-10 ease=smooth
key beast:wing_r rot 0.5 0,0,10 ease=smooth
key beast:wing_r rot 1.0 0,0,-10 ease=smooth
timeline dur=1.0 t=0.20
cam @3.15,1.78,3.85 -> 0.0,1.04,0.08 fov=41"#),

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
vfx muzzle_fx template lightning
mat fx_muzzle #00e8ff vfx=muzzle_fx blend=add
vfx_cone muzzle_flare 0.02,0.16,0.34,18 @0,0.77,1.60 r=90,0,0 m=fx_muzzle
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
# Twin Wall Torches with 3D Volumetric Shader Flames
vfx torch_fx template fireball
mat fx_torch #ff6611 vfx=torch_fx blend=add
cyl torch_stick_l 0.04,0.05,0.55,12 @-1.55,1.55,-1.92 r=22,0,0 m=wood
cyl torch_stick_r 0.04,0.05,0.55,12 @1.55,1.55,-1.92 r=22,0,0 m=wood
vfx_cone torch_flame_l 0.13,0.01,0.44,18 @-1.55,1.98,-1.78 m=fx_torch
vfx_cone torch_flame_r 0.13,0.01,0.44,18 @1.55,1.98,-1.78 m=fx_torch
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
vfx_cone altar_beam 0.72,0.42,1.15,28 @0,0.60,0.65 m=fx_rune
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
tube bolt_branch_c -0.22,1.02,0.22;-0.56,0.74,-0.22;-0.34,0.42,-0.48;-0.72,0.18,-0.36 0.018 8 @0,0,0 m=bolt_arc_mat
vfx_cone bolt_aura 0.25,0.62,2.55,24 @0,1.45,0 m=fx_bolt
vfx_arc arc_corona 0.35,1.25,240,22,36 @0,0.34,0 r=14,25,-10 m=fx_bolt
vfx_ring shock_base 0.0,1.82,40 @0,0.17,0 m=fx_impact
anim arc_corona ry=140 speed=1.0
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
vfx_arc heal_ribbon_a 0.72,1.28,230,28,36 @0,0.72,0 r=18,0,10 m=fx_heal_beam
vfx_arc heal_ribbon_b 0.58,1.08,210,-26,32 @0,1.28,0 r=-16,120,-12 m=fx_heal_beam
anim heal_circle ry=24 speed=1.0
anim heal_ribbon_a ry=54 bob=0.14 speed=1.0
anim heal_ribbon_b ry=-48 bob=0.12 speed=1.0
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
cam @3.48,2.22,4.48 -> 0,1.72,0.15 fov=40"#),

        _ => None,
    }
}
