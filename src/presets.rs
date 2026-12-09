// Ultra-compact AI-native 3D presets written in AIBlend Micro-DSL (<80 tokens each)

pub fn list_presets() -> Vec<(&'static str, &'static str)> {
    vec![
        ("robot", "Sci-fi friendly robot with glowing visor and metallic armor"),
        ("house", "Stylized brick cottage with pitched roof, chimney and door"),
        ("sword", "Fantasy metallic broadsword with golden guard and leather hilt"),
        ("tree", "Organic stylized pine/oak tree with displaced foliage and bark"),
        ("chair", "Wooden studio chair with backrest and four legs"),
        ("table", "Modern wood & steel desk"),
        ("car", "Stylized cyber coupe with glowing headlights and four wheels"),
        ("rocket", "Retro space rocket with fins, porthole and engine glow"),
        ("crate", "Industrial sci-fi cargo crate with hazard stripes"),
        ("island", "Floating procedural terrain island with rock base and trees"),
        ("temple", "Classical marble temple with arches, columns and stairs"),
        ("lamp", "Desk lamp with glowing warm bulb"),
        ("mug", "Ceramic coffee mug built with lathe + tube handle"),
        ("chess_pawn", "Lathe-turned marble chess pawn"),
    ]
}

pub fn get_preset_dsl(name: &str) -> Option<&'static str> {
    match name.trim().to_lowercase().as_str() {
        "robot" => Some(r#"clear; env neon
mat steel #8fa0b5 r=0.28 m=0.88 tex=grid:#8fa0b5,#3c4654,s=4,b=0.5
mat dark #252b34 r=0.5 m=0.7
mat visor #00f0ff r=0.1 m=0.1 e=#00e5ff ei=2.4
mat accent #ff6a2b r=0.35 m=0.5
box torso 1.1,1.3,0.75 @0,1.65,0 m=steel
box chest 0.7,0.5,0.1 @0,1.75,0.4 m=accent
box head 0.85,0.68,0.72 @0,2.72,0 m=steel
box eye 0.68,0.22,0.08 @0,2.75,0.36 m=visor
cyl neck 0.18,0.2,0.22 @0,2.35,0 m=dark
cyl ant 0.03,0.04,0.38 @0,3.24,0 m=dark
sphere ant_tip 0.09 @0,3.46,0 m=visor
capsule arm_l 0.14,0.75 @-0.78,1.65,0 r=0,0,12 m=steel
capsule arm_r 0.14,0.75 @0.78,1.65,0 r=0,0,-12 m=steel
cyl leg_l 0.16,0.18,0.9 @-0.3,0.5,0 m=dark
cyl leg_r 0.16,0.18,0.9 @0.3,0.5,0 m=dark
box foot_l 0.32,0.16,0.5 @-0.3,0.08,0.08 m=accent
box foot_r 0.32,0.16,0.5 @0.3,0.08,0.08 m=accent
cam @3.4,2.6,4.2 -> 0,1.6,0"#),

        "house" => Some(r#"clear; env sunset
mat wall #b3553e r=0.82 m=0.02 tex=brick:#b3553e,#d8cfc2,s=4,b=0.8
mat roof #4a3028 r=0.75 m=0.05 tex=wood:#4a3028,#2e1c16,s=5,b=0.7
mat door #5c3a21 r=0.65 tex=wood:#6e4628,#3d2514,s=4,b=0.5
mat glow #ffd88a r=0.2 e=#ffbb55 ei=1.8
mat grass #4b7d3b r=0.9 tex=noise:#4b7d3b,#2f5424,s=6,b=0.5
plane ground 10,10 @0,0,0 m=grass
box body 3.2,2.2,2.6 @0,1.1,0 m=wall
pyramid roof_m 2.7,1.6,4 @0,3.0,0 r=0,45,0 m=roof
box chimney 0.45,1.2,0.45 @0.9,3.1,-0.4 m=wall
box front_door 0.65,1.25,0.12 @0,0.625,1.32 m=door
box win_l 0.55,0.55,0.1 @-0.95,1.25,1.32 m=glow
box win_r 0.55,0.55,0.1 @0.95,1.25,1.32 m=glow
cam @5.2,3.4,5.8 -> 0,1.4,0"#),

        "sword" => Some(r#"clear; env studio
mat blade #d7e2ec r=0.16 m=0.96 tex=noise:#dce6f0,#9fb0c0,s=6,b=0.25
mat gold #e2b444 r=0.25 m=0.92
mat grip #4e2d1a r=0.82 tex=fabric:#5c351e,#361d10,s=6,b=0.7
box blade_m 0.22,2.4,0.06,2 @0,2.2,0 m=blade; mod blade_m taper:0.08
box fuller 0.06,1.8,0.075 @0,2.0,0 m=gold
box guard 1.05,0.14,0.22 @0,0.98,0 m=gold
cyl hilt 0.075,0.07,0.72 @0,0.58,0 m=grip
sphere pommel 0.14 @0,0.18,0 m=gold
cam @2.2,2.0,3.2 -> 0,1.6,0"#),

        "tree" => Some(r#"clear; env day
mat bark #5e3d24 r=0.88 tex=wood:#664328,#382212,s=6,b=0.9
mat leaf #3b7d36 r=0.78 tex=noise:#4a9442,#255723,s=5,b=0.6
mat soil #59442f r=0.95 tex=noise:#634c35,#3d2e1f,s=5,b=0.6
cyl ground 2.4,2.6,0.25 @0,-0.12,0 m=soil
cyl trunk 0.18,0.3,1.8,14,4 @0,0.9,0 m=bark; mod trunk noise:0.04,3,2
ico crown1 1.15,2 @0,2.35,0 m=leaf; mod crown1 noise:0.18,2.2,4
ico crown2 0.88,2 @0.65,2.0,0.3 m=leaf; mod crown2 noise:0.15,2.4,9
ico crown3 0.82,2 @-0.6,2.15,-0.25 m=leaf; mod crown3 noise:0.15,2.5,13
cam @4.2,2.8,4.6 -> 0,1.6,0"#),

        "chair" => Some(r#"clear; env studio
mat oak #9e6b3b r=0.58 tex=wood:#ab7442,#69411e,s=5,b=0.5
mat cushion #3a546e r=0.88 tex=fabric:#446280,#293d52,s=8,b=0.6
box seat 1.1,0.12,1.1 @0,0.95,0 m=oak
box pad 0.98,0.1,0.98 @0,1.05,0 m=cushion
box back 1.1,1.0,0.1 @0,1.55,-0.5 m=oak
cyl leg1 0.06,0.045,0.95 @-0.44,0.475,-0.44 m=oak
cyl leg2 0.06,0.045,0.95 @0.44,0.475,-0.44 m=oak
cyl leg3 0.06,0.045,0.95 @-0.44,0.475,0.44 m=oak
cyl leg4 0.06,0.045,0.95 @0.44,0.475,0.44 m=oak
cam @2.6,2.1,2.8 -> 0,0.9,0"#),

        "table" => Some(r#"clear; env studio
mat walnut #734828 r=0.48 tex=wood:#855430,#4a2c16,s=4,b=0.45
mat steel #2d3238 r=0.3 m=0.85
box top 2.6,0.12,1.3 @0,1.05,0 m=walnut
box leg_l 0.1,1.0,1.1 @-1.1,0.5,0 m=steel
box leg_r 0.1,1.0,1.1 @1.1,0.5,0 m=steel
box bar 2.1,0.08,0.08 @0,0.35,-0.3 m=steel
cam @3.2,2.2,3.4 -> 0,0.7,0"#),

        "car" => Some(r#"clear; env night
mat paint #e02b3c r=0.18 m=0.65
mat glass #1a2938 r=0.08 m=0.25
mat tire #1b1d20 r=0.88
mat rim #cfd6de r=0.2 m=0.92
mat head #fff6cc r=0.1 e=#ffeeaa ei=2.5
mat tail #ff2233 r=0.1 e=#ff1122 ei=2.2
box chassis 1.8,0.55,4.1 @0,0.62,0 m=paint
box cabin 1.55,0.52,2.0 @0,1.12,-0.15 m=glass
box hood 1.72,0.16,1.25 @0,0.92,1.25 r=5,0,0 m=paint
cyl w1 0.36,0.36,0.28 @-0.92,0.36,1.25 r=0,0,90 m=tire
cyl w2 0.36,0.36,0.28 @0.92,0.36,1.25 r=0,0,90 m=tire
cyl w3 0.36,0.36,0.28 @-0.92,0.36,-1.25 r=0,0,90 m=tire
cyl w4 0.36,0.36,0.28 @0.92,0.36,-1.25 r=0,0,90 m=tire
box hl_l 0.36,0.12,0.08 @-0.6,0.66,2.05 m=head
box hl_r 0.36,0.12,0.08 @0.6,0.66,2.05 m=head
box tl 1.6,0.1,0.08 @0,0.7,-2.05 m=tail
cam @4.2,2.2,4.8 -> 0,0.7,0"#),

        "rocket" => Some(r#"clear; env night
mat hull #ebeff5 r=0.28 m=0.35 tex=grid:#ebeff5,#b7c2d0,s=4,b=0.3
mat red #d93030 r=0.35 m=0.2
mat metal #49525e r=0.3 m=0.88
mat glass #38d9ff r=0.1 e=#22c8ff ei=1.2
mat fire #ff8822 r=0.2 e=#ff6600 ei=3.0
cyl body 0.65,0.72,2.4,24 @0,1.8,0 m=hull
cone nose 0.65,1.2,24 @0,3.6,0 m=red
cyl nozzle 0.38,0.55,0.48,20 @0,0.36,0 m=metal
cone flame 0.36,0.85,16 @0,-0.25,0 r=180,0,0 m=fire
torus port_ring 0.24,0.05 @0,2.2,0.66 r=90,0,0 m=metal
sphere port_glass 0.21 @0,2.2,0.64 m=glass
box fin1 0.08,0.9,0.7 @0,0.95,0.82 r=15,0,0 m=red
box fin2 0.08,0.9,0.7 @0,0.95,-0.82 r=-15,0,0 m=red
box fin3 0.7,0.9,0.08 @0.82,0.95,0 r=0,0,-15 m=red
box fin4 0.7,0.9,0.08 @-0.82,0.95,0 r=0,0,15 m=red
cam @4.2,2.8,4.6 -> 0,2.0,0"#),

        "crate" => Some(r#"clear; env studio
mat body #475461 r=0.5 m=0.65 tex=rust:#475461,#6e4228,s=3,b=0.7
mat trim #d99b1e r=0.4 m=0.3 tex=stripes:#e3a81e,#1e2024,s=6,b=0.3
mat core #00f0aa r=0.15 e=#00ffbb ei=2.0
box main 1.5,1.5,1.5 @0,0.75,0 m=body
box band_t 1.58,0.18,1.58 @0,1.42,0 m=trim
box band_b 1.58,0.18,1.58 @0,0.08,0 m=trim
box lock 0.42,0.42,1.56 @0,0.75,0 m=core
cam @2.8,2.0,2.9 -> 0,0.75,0"#),

        "island" => Some(r#"clear; env day
mat grass #4e8a3e r=0.85 tex=noise:#5a9c48,#336129,s=4,b=0.6
mat rock #69635d r=0.92 tex=voronoi:#7a736c,#3d3935,s=4,b=0.9
mat bark #5c3a21 r=0.9 tex=wood:#664126,#3b2312,s=5,b=0.8
mat leaf #347832 r=0.8
terrain top 5.5,5.5,0.65,0.55,28,3 @0,0.1,0 m=grass
cone base 2.75,2.6,12 @0,-1.25,0 r=180,0,0 m=rock; mod base noise:0.25,1.8,7
cyl t1 0.1,0.15,1.0 @-0.8,0.7,0.4 m=bark
ico f1 0.55,1 @-0.8,1.4,0.4 m=leaf; mod f1 noise:0.1,3,5
cyl t2 0.08,0.12,0.8 @0.9,0.6,-0.5 m=bark
ico f2 0.45,1 @0.9,1.2,-0.5 m=leaf; mod f2 noise:0.08,3,9
cam @5.6,3.5,6.2 -> 0,0.2,0"#),

        "temple" => Some(r#"clear; env sunset
mat marble #e8e3da r=0.35 m=0.05 tex=marble:#ede8df,#9e978c,s=3,b=0.4
mat gold #d9aa38 r=0.25 m=0.9
box plinth 5.6,0.4,4.2 @0,0.2,0 m=marble
stairs steps 5,2.4,0.4,1.2 @0,0.0,2.7 m=marble
arch front_arch 3.6,3.0,0.55,0.42 @0,0.4,1.5 m=marble
arch back_arch 3.6,3.0,0.55,0.42 @0,0.4,-1.5 m=marble
cyl col_l 0.22,0.26,2.8 @-2.1,1.8,0 m=marble
cyl col_r 0.22,0.26,2.8 @2.1,1.8,0 m=marble
box roof 5.4,0.35,4.0 @0,3.55,0 m=marble
sphere orb 0.45 @0,1.4,0 m=gold
cam @6.2,3.8,6.8 -> 0,1.7,0"#),

        "lamp" => Some(r#"clear; env night
mat brass #cfa242 r=0.25 m=0.92
mat shade #2b3440 r=0.45 m=0.4
mat bulb #fff2cc r=0.1 e=#ffdd88 ei=3.0
cyl base 0.45,0.52,0.14 @0,0.07,0 m=brass
tube arm 0,0.1,0;0,1.1,-0.25;0,1.8,0.2;0,1.75,0.65 0.045 12 @0,0,0 m=brass
cone hood 0.42,0.48,24 @0,1.58,0.68 r=20,0,0 m=shade
sphere glow 0.16 @0,1.42,0.66 m=bulb
light lamp_pt point @0,1.3,0.68 c=#ffdd99 i=2.5
cam @2.4,1.9,2.8 -> 0,1.0,0.2"#),

        "mug" => Some(r#"clear; env studio
mat ceramic #d94e34 r=0.22 m=0.05 tex=noise:#de543a,#b83a23,s=5,b=0.2
mat coffee #2b180e r=0.12 m=0.05
lathe cup 0,0;0.48,0;0.52,0.1;0.52,1.15;0.46,1.15;0.45,0.12;0,0.12 28 @0,0,0 m=ceramic
tube handle 0.48,0.95,0;0.82,0.92,0;0.85,0.55,0;0.8,0.28,0;0.48,0.25,0 0.065 14 @0,0,0 m=ceramic
cyl liquid 0.45,0.45,0.04,24 @0,0.96,0 m=coffee
cam @2.0,1.5,2.2 -> 0,0.58,0"#),

        "chess_pawn" => Some(r#"clear; env studio
mat marble #ece8df r=0.2 m=0.05 tex=marble:#f2eee6,#8a847a,s=4,b=0.3
lathe pawn 0,0;0.55,0;0.55,0.14;0.42,0.24;0.24,0.4;0.17,1.05;0.3,1.12;0.16,1.22;0.3,1.42;0.32,1.6;0.2,1.78;0,1.82 32 @0,0,0 m=marble
cam @2.2,1.8,2.6 -> 0,0.9,0"#),

        _ => None,
    }
}
