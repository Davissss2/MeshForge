pub(super) fn get_dsl(name: &str) -> Option<&'static str> {
    match name {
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

        "voxel_dragon" => Some(r#"clear; env void
light key dir @-3.5,8.5,5.5 c=#6eeeff i=2.15
light rim dir @4.5,5.5,-5.0 c=#0858ff i=2.60
light chest_pt point @-1.15,1.55,1.75 c=#1ceeff i=2.4
light wing_pt point @2.2,2.4,1.8 c=#0a64ff i=1.8
light floor_pt point @0.0,0.32,1.6 c=#00b8ff i=1.7
mat vox_front #0644e8 r=0.04 m=0.14 bloom=0.14 tr=0.28 ior=1.45 tex=voxcube:#78f6ff,#031988,s=1,b=0.28
mat vox_cyan #1ce6ff r=0.03 m=0.10 bloom=0.24 tr=0.22 ior=1.42 tex=voxcube:#d2ffff,#086eff,s=1,b=0.24
mat vox_back #0424a8 r=0.06 m=0.16 bloom=0.10 tr=0.24 ior=1.42 tex=voxcube:#3ec8ff,#020b52,s=1,b=0.26
mat eye_glow #ffffff r=0.02 e=#88ffff ei=5.8 bloom=0.60
mat mirror_floor #020a1c r=0.018 m=0.96 cc=1.0 tex=brushed:#04163c,#010510,s=3,b=0.012
# Ultra-Glossy Rippled Midnight Obsidian Mirror Floor
plane floor 72,72 @0,0,0 m=mirror_floor
# Hero 3D Cyber-Ice Crystal Dragon (0.082 faceted sapphire voxels + deep scalloped bat wings!)
# Muscular Diagonal Torso & S-Curved Neck
spline d_torso "-0.88,1.22,0.52,0.40|-0.20,1.14,0.30,0.38|0.48,1.04,0.12,0.34|0.96,0.92,0.02,0.25" 14 m=vox_front
spline d_neck "-0.86,1.28,0.54,0.32|-0.92,1.78,0.62,0.25|-1.14,2.30,0.68,0.22|-1.42,2.60,0.74,0.20" 14 m=vox_front
# Ferocious Roaring Open-Jaw Head + Fangs + Twin Swept Crystal Horns (100% clear dark sky behind open mouth!)
spline d_snout "-1.42,2.68,0.74,0.165|-1.86,2.62,0.82,0.135|-2.30,2.54,0.88,0.10" 10 m=vox_front
spline d_jaw "-1.42,2.34,0.74,0.12|-1.68,2.04,0.82,0.105|-2.00,1.82,0.88,0.085" 10 m=vox_front
spline d_fang1 "-2.22,2.44,0.88,0.045|-2.22,2.22,0.88,0.032" 6 m=vox_front
spline d_fang2 "-1.92,2.46,0.86,0.042|-1.92,2.26,0.86,0.030" 6 m=vox_front
spline d_horn1 "-1.34,2.82,0.82,0.10|-0.88,3.26,0.76,0.075|-0.42,3.62,0.70,0.042" 10 m=vox_front
spline d_horn2 "-1.32,2.80,0.62,0.10|-0.82,3.24,0.48,0.075|-0.36,3.58,0.36,0.042" 10 m=vox_front
spline d_horn3 "-1.14,2.60,0.72,0.08|-0.68,2.86,0.66,0.055|-0.30,2.98,0.62,0.036" 8 m=vox_front
spline d_mane1 "-0.98,2.28,0.64,0.07|-0.62,2.40,0.58,0.04" 6 m=vox_front
spline d_mane2 "-0.84,1.94,0.56,0.07|-0.50,2.06,0.50,0.04" 6 m=vox_front
# Four Muscular Planted Legs + Bold 3-Toed Clawed Paws Resting Squarely on Mirror Floor
# Front-Left Leg (extended forward-left)
spline d_leg_fl "-1.02,1.16,0.52,0.22|-1.38,0.68,0.56,0.17|-1.74,0.24,0.58,0.15|-1.90,0.10,0.58,0.14" 12 m=vox_front
spline d_toe_fl1 "-1.90,0.09,0.68,0.068|-2.24,0.05,0.80,0.050" 6 m=vox_front
spline d_toe_fl2 "-1.90,0.09,0.58,0.072|-2.30,0.05,0.58,0.050" 6 m=vox_front
spline d_toe_fl3 "-1.90,0.09,0.48,0.068|-2.20,0.05,0.36,0.050" 6 m=vox_front
# Front-Right Hero Foreground Leg (planted boldly down in front of chest)
spline d_leg_fr "-0.34,1.14,0.68,0.24|-0.18,0.66,0.78,0.19|-0.32,0.24,0.82,0.16|-0.44,0.10,0.84,0.15" 12 m=vox_front
spline d_toe_fr1 "-0.44,0.09,0.96,0.072|-0.82,0.05,1.10,0.052" 6 m=vox_front
spline d_toe_fr2 "-0.44,0.09,0.84,0.076|-0.88,0.05,0.84,0.052" 6 m=vox_front
spline d_toe_fr3 "-0.44,0.09,0.72,0.072|-0.78,0.05,0.60,0.052" 6 m=vox_front
# Back-Left Shadow Leg (tucked firmly under belly)
spline d_leg_bl "0.02,0.98,-0.06,0.20|-0.22,0.56,-0.10,0.16|-0.42,0.22,-0.10,0.14|-0.54,0.10,-0.10,0.13" 10 m=vox_front
spline d_toe_bl1 "-0.54,0.09,0.00,0.065|-0.86,0.05,0.10,0.048" 6 m=vox_front
spline d_toe_bl2 "-0.54,0.09,-0.10,0.068|-0.90,0.05,-0.10,0.048" 6 m=vox_front
# Back-Right Muscular Haunch & Hind Leg
spline d_leg_br "0.62,1.02,0.22,0.25|0.96,0.58,0.26,0.19|1.04,0.24,0.28,0.16|0.94,0.10,0.28,0.15" 12 m=vox_front
spline d_toe_br1 "0.94,0.09,0.40,0.070|0.58,0.05,0.52,0.050" 6 m=vox_front
spline d_toe_br2 "0.94,0.09,0.28,0.074|0.54,0.05,0.28,0.050" 6 m=vox_front
spline d_toe_br3 "0.94,0.09,0.16,0.070|0.62,0.05,0.06,0.050" 6 m=vox_front
# Massive Near-Right Sweeping Bat Wing (Tall Thumb Peak + 3 Deep Concave Scalloped Bat Arches!)
pivot wr_piv @-0.02,1.52,0.06 r=6,10,0
spline d_wr_arm "0.0,0.0,0.0,0.14|0.68,0.62,0.02,0.13|1.12,1.88,0.04,0.12|2.38,1.52,0.06,0.095|3.58,0.74,0.08,0.065|3.86,0.34,0.08,0.045" 10 m=vox_front parent=wr_piv
spline d_wr_thumb "1.12,1.88,0.04,0.08|1.28,2.14,0.04,0.04" 5 m=vox_front parent=wr_piv
spline d_wr_f1 "1.12,1.88,0.04,0.085|1.42,0.42,0.04,0.055" 8 m=vox_front parent=wr_piv
spline d_wr_f2 "2.38,1.52,0.06,0.085|2.54,-0.08,0.06,0.055" 8 m=vox_front parent=wr_piv
# Bay 1 (convex-split concave scallop arch: shoulder -> arch peak -> F1 tip)
extrude d_wr_b1a 0.30,0.24;0.88,0.82;1.12,1.88 0.14 @0,0,0.02 m=vox_front parent=wr_piv
extrude d_wr_b1b 0.88,0.82;1.42,0.46;1.12,1.88 0.14 @0,0,0.02 m=vox_front parent=wr_piv
# Bay 2 (deep scalloped arch between F1 and F2)
extrude d_wr_b2a 1.42,0.46;1.98,0.74;1.12,1.88 0.14 @0,0,0.04 m=vox_front parent=wr_piv
extrude d_wr_b2b 1.98,0.74;2.54,-0.04;2.38,1.52;1.12,1.88 0.14 @0,0,0.04 m=vox_front parent=wr_piv
# Bay 3 (sweeping outer bat-wing arch between F2 and outer tip)
extrude d_wr_b3a 2.54,-0.04;3.16,0.58;2.38,1.52 0.13 @0,0,0.06 m=vox_front parent=wr_piv
extrude d_wr_b3b 3.16,0.58;3.84,0.34;3.58,0.74;2.38,1.52 0.13 @0,0,0.06 m=vox_front parent=wr_piv
# Graceful Sweeping S-Curved Tail + Jagged Dorsal Crests (clean dark sky gap below right wing!)
spline d_tail "0.94,0.92,0.02,0.23|1.72,0.52,-0.06,0.17|2.66,0.48,-0.12,0.125|3.34,0.76,-0.10,0.088|3.14,1.22,-0.06,0.048" 14 m=vox_front
spline d_crest1 "-0.42,1.46,0.36,0.09|-0.14,1.86,0.28,0.045" 6 m=vox_front
spline d_crest2 "0.14,1.38,0.18,0.10|0.48,1.88,0.12,0.045" 6 m=vox_front
spline d_crest3 "0.78,1.18,0.04,0.09|1.14,1.54,0.00,0.042" 6 m=vox_front
spline d_crest4 "1.46,0.80,-0.04,0.08|1.80,1.14,-0.06,0.040" 6 m=vox_front
spline d_crest5 "2.18,0.68,-0.10,0.075|2.50,0.98,-0.10,0.038" 6 m=vox_front
# Far-Left Sweeping Bat Wing (lifted & angled behind horns so pure black sky frames the roaring open jaw!)
pivot wl_piv @-1.12,2.24,-0.78 r=4,-18,0
spline w_arm "0.0,0.0,0.0,0.12|-0.78,1.10,0.0,0.11|-1.82,0.82,0.0,0.09|-2.68,0.08,0.0,0.06|-2.84,-0.28,0.0,0.045" 8 m=vox_back parent=wl_piv
spline w_f1 "-0.78,1.10,0.0,0.075|-1.16,-0.12,0.0,0.05" 6 m=vox_back parent=wl_piv
spline w_f2 "-1.82,0.82,0.0,0.075|-1.92,-0.62,0.0,0.05" 6 m=vox_back parent=wl_piv
extrude w_b1a -0.24,0.34;-0.74,0.48;-0.78,1.10 0.13 @0,0,0 m=vox_back parent=wl_piv
extrude w_b1b -0.74,0.48;-1.16,-0.08;-0.78,1.10 0.13 @0,0,0 m=vox_back parent=wl_piv
extrude w_b2a -1.16,-0.08;-1.58,0.14;-0.78,1.10 0.13 @0,0,0 m=vox_back parent=wl_piv
extrude w_b2b -1.58,0.14;-1.92,-0.58;-1.82,0.82;-0.78,1.10 0.13 @0,0,0 m=vox_back parent=wl_piv
extrude w_b3a -1.92,-0.58;-2.40,0.04;-1.82,0.82 0.12 @0,0,0 m=vox_back parent=wl_piv
extrude w_b3b -2.40,0.04;-2.82,-0.24;-2.68,0.08;-1.82,0.82 0.12 @0,0,0 m=vox_back parent=wl_piv
# Luminous Cyan Glowing Chest/Throat Core + Glowing Foreground Claws + Delicate 1-Voxel Ice Splash Flecks!
spline c_chest "-0.98,1.18,0.72,0.18|-1.02,1.68,0.76,0.16|-1.20,2.14,0.78,0.13" 10 m=vox_cyan
spline c_claw_fr1 "-0.66,0.08,1.04,0.058|-0.86,0.05,1.12,0.048" 5 m=vox_cyan
spline c_claw_fr2 "-0.68,0.08,0.84,0.062|-0.92,0.05,0.84,0.048" 5 m=vox_cyan
spline c_claw_fr3 "-0.64,0.08,0.66,0.058|-0.82,0.05,0.58,0.048" 5 m=vox_cyan
spline c_claw_fl1 "-2.10,0.07,0.74,0.055|-2.28,0.05,0.82,0.045" 5 m=vox_cyan
spline c_claw_fl2 "-2.12,0.07,0.58,0.058|-2.34,0.05,0.58,0.045" 5 m=vox_cyan
box c_sp1 0.14,0.03,0.10 @-2.58,0.02,0.68 m=vox_cyan
box c_sp2 0.18,0.03,0.12 @-2.42,0.02,0.28 m=vox_cyan
box c_sp3 0.16,0.03,0.12 @-1.36,0.02,0.92 m=vox_cyan
box c_sp4 0.22,0.03,0.14 @-0.28,0.02,1.16 m=vox_cyan
box c_sp5 0.14,0.03,0.10 @0.16,0.02,0.76 m=vox_cyan
box c_sp6 0.18,0.03,0.12 @1.28,0.02,0.42 m=vox_cyan
box c_sp7 0.20,0.03,0.12 @2.48,0.02,-0.02 m=vox_cyan
box c_sp8 0.14,0.03,0.10 @2.92,0.02,-0.16 m=vox_cyan
box c_sp9 0.12,0.03,0.09 @3.26,0.02,0.04 m=vox_cyan
# UNIFY & VOXELIZE ON CRISP 0.082 3D SAPPHIRE CRYSTAL GRID + FLOATING EMBER CUBES!
join dragon d_* m=vox_front
mod dragon voxelize:0.082,0.24,23
join far_wing w_* m=vox_back
mod far_wing voxelize:0.082,0.24,41
join chest_gl c_* m=vox_cyan
mod chest_gl voxelize:0.082,0.14,7
# Blazing White-Cyan Crystal Eye
box eye_l 0.13,0.075,0.08 @-1.64,2.72,0.92 m=eye_glow
box eye_r 0.13,0.075,0.08 @-1.64,2.72,0.58 m=eye_glow
# Wide Cinematic 3/4 Hero Camera (full wingspan + horns + crisp rippled floor reflection!)
cam @-1.75,1.52,9.35 -> 0.18,1.52,0.05 fov=35"#),

        "lich_warden" => Some(r#"clear; env void
light key area @4.5,6.8,7.2 -> 0,2.45,0 c=#fff0dc i=2.55 size=2.6
light fill area @-5.5,4.2,5.4 -> 0,2.25,0 c=#9eb8f0 i=1.25 size=2.6
light rim_l spot @-5.2,5.6,-5.8 -> 0,2.55,0 c=#b48cff i=2.9 angle=52
light rim_r spot @5.2,4.4,-5.4 -> 0,2.35,0 c=#ffb070 i=2.1 angle=50
light heart_pt point @0,2.44,0.28 c=#e00a14 i=1.35
mat bone #d8bc96 r=0.70 m=0.06 cavity=#281a10:0.72 tex=noise:#e6cca8,#9b7c5a,s=6,b=0.28
mat bone_hi #ead4b4 r=0.62 m=0.06
mat bone_dark #755b42 r=0.80 m=0.08 cavity=#160e08:0.78 tex=noise:#886b4e,#4b3826,s=5,b=0.32
mat robe #2c1c4a r=0.85 m=0.05 cavity=#100820:0.68 tex=fabric:#3d2866,#190f2e,s=7,b=0.35
mat gold #e8ad42 r=0.26 m=0.82 cc=0.28 e=#523206 ei=0.20 tex=brushed:#f8c864,#9e6a1a,s=4,b=0.14
mat claw #2e2534 r=0.26 m=0.52 cc=0.35 tex=brushed:#463950,#18121e,s=4,b=0.18
mat core_red #e00810 r=0.08 m=0.05 e=#e80810 ei=2.6 bloom=0.34
mat core_hot #ff3822 r=0.05 m=0.0 e=#ff2214 ei=4.2 bloom=0.52
# 1. Floating Semicircular Fossil Ammonite Halo
pivot halo @0,3.52,-0.50
repeat 13 i {
  let ang = -1.48 + $i * 0.246
  let hx = 1.04 * sin($ang)
  let hy = 0.22 + 0.98 * cos($ang)
  rbox bn_hseg_$i 0.105,0.17,0.105,0.016,2 @$hx,$hy,0 r=0,0,-$ang*57.3 m=bone parent=halo
  rbox bd_hsp_$i 0.048,0.11,0.072,0.012,1 @1.16*sin($ang),0.22+1.10*cos($ang),-0.02 r=0,0,-$ang*57.3 m=bone_dark parent=halo
}
macro ammonite id,cx,cy,cz,sc {
  pivot ${id} @${cx},${cy},${cz} parent=halo
  repeat 20 k {
    let a = $k * 0.56
    let rr = (0.036 + $k * 0.0132) * $sc
    let sz = (0.042 + $k * 0.0060) * $sc
    let ax = $rr * cos($a)
    let ay = $rr * sin($a)
    rbox bn_${id}_${k} $sz,$sz*0.84,$sz*1.10,0.010,2 @$ax,$ay,0 r=0,0,$a*57.3 m=bone parent=${id}
  }
  rcyl bd_${id}_pit 0.082*$sc,0.082*$sc,0.11*$sc,0.010,12 @0,0,-0.02 r=90,0,0 m=bone_dark parent=${id}
}
call ammonite am_top 0 1.24 0.04 0.90
call ammonite am_l -0.96 0.62 0.04 0.72
call ammonite am_r 0.96 0.62 0.04 0.72
# 2. S-Curved Armored Vertebral Neck & Dorsal Ridge
spline bd_neck "0,2.86,-0.16,0.125|0,3.12,-0.32,0.110|0,3.40,-0.10,0.102|0,3.64,0.22,0.095|0,3.76,0.44,0.086" 12 m=bone_dark
repeat 8 i {
  let u = $i / 7
  let ny = 2.88 + $u * 0.86
  let nz = -0.16 - 0.22 * sin($u * 3.14) + $u * 0.58
  rbox bn_nv_$i 0.20,0.072,0.18,0.016,2 @0,$ny,$nz r=22-$u*30,0,0 m=bone
  spline bn_nsp_$i "0,$ny+0.02,$nz-0.12,0.036|0,$ny+0.08,$nz-0.40,0.011" 6 m=bone
}
rbox bn_collar 0.42,0.14,0.24,0.03,2 @0,2.88,0.08 r=14,0,0 m=bone
# 3. Predatory Therizinosaurus Skull, Razor Fangs, Crimson Eyes & Antler Crown
pivot skull @0,3.76,0.50 r=10,0,0
loft bn_cranium "-0.16:0,-0.06;0.17,-0.04;0.18,0.08;0.12,0.19;0,0.23;-0.12,0.19;-0.18,0.08;-0.17,-0.04|0.16:0,-0.04;0.14,-0.02;0.15,0.08;0.10,0.16;0,0.20;-0.10,0.16;-0.15,0.08;-0.14,-0.02|0.54:0,-0.01;0.095,0.0;0.102,0.06;0.062,0.115;0,0.135;-0.062,0.115;-0.102,0.06;-0.095,0.0|0.88:0,0.01;0.052,0.02;0.058,0.052;0.032,0.078;0,0.088;-0.032,0.078;-0.058,0.052;-0.052,0.02" 5 @0,0,0 m=bone parent=skull
rbox bn_brow_l 0.08,0.065,0.24,0.015,2 @0.145,0.15,0.18 r=0,14,-18 m=bone parent=skull
mirror_obj bn_brow_l bn_brow_r x
rbox bd_sock_l 0.09,0.09,0.18,0.015,2 @0.12,0.07,0.22 r=0,14,0 m=bone_dark parent=skull
mirror_obj bd_sock_l bd_sock_r x
ico cr_eye_l 0.058,1 @0.168,0.078,0.275 s=0.95,0.72,1.35 m=core_hot parent=skull
mirror_obj cr_eye_l cr_eye_r x
loft bn_jaw "0.02:0,-0.17;0.12,-0.15;0.13,-0.08;0.08,-0.06;0,-0.06;-0.08,-0.06;-0.13,-0.08;-0.12,-0.15|0.44:0,-0.20;0.085,-0.18;0.090,-0.12;0.052,-0.10;0,-0.10;-0.052,-0.10;-0.090,-0.12;-0.085,-0.18|0.82:0,-0.18;0.048,-0.16;0.052,-0.12;0.028,-0.10;0,-0.10;-0.028,-0.10;-0.052,-0.12;-0.048,-0.16" 4 @0,-0.01,0 r=16,0,0 m=bone parent=skull
repeat 7 i {
  cone tooth_ul_$i 0.018,0.088,6 @0.080-$i*0.0055,-0.048,0.26+$i*0.086 r=180,0,0 m=bone_hi parent=skull
  cone tooth_ur_$i 0.018,0.088,6 @-0.080+$i*0.0055,-0.048,0.26+$i*0.086 r=180,0,0 m=bone_hi parent=skull
  cone tooth_ll_$i 0.015,0.072,6 @0.068-$i*0.0045,-0.185-$i*0.014,0.24+$i*0.080 m=bone_hi parent=skull
  cone tooth_lr_$i 0.015,0.072,6 @-0.068+$i*0.0045,-0.185-$i*0.014,0.24+$i*0.080 m=bone_hi parent=skull
}
spline bn_cr_c "0,0.19,0.05,0.056|0,0.48,-0.04,0.042|0,0.82,-0.18,0.014" 10 m=bone parent=skull
spline bn_cr_in_l "0.09,0.17,0.04,0.054|0.22,0.44,-0.08,0.040|0.30,0.74,-0.24,0.013" 10 m=bone parent=skull
spline bn_cr_tine_l "0.20,0.42,-0.08,0.034|0.38,0.56,-0.16,0.011" 6 m=bone parent=skull
spline bn_cr_out_l "0.15,0.11,-0.03,0.052|0.36,0.26,-0.18,0.038|0.54,0.50,-0.32,0.013" 10 m=bone parent=skull
spline bn_cheek_l "0.16,-0.02,-0.04,0.038|0.30,0.02,-0.24,0.012" 8 m=bone parent=skull
mirror_group bn_cr_in_l bn_cr_in_r x; mirror_group bn_cr_tine_l bn_cr_tine_r x
mirror_group bn_cr_out_l bn_cr_out_r x; mirror_group bn_cheek_l bn_cheek_r x
# 4. Open Curved Ribcage & Recessed Ruby Phylactery Core
rbox bd_chest_back 0.54,0.84,0.22,0.05,2 @0,2.42,-0.24 m=bone_dark
repeat 6 i {
  rbox bn_sp_$i 0.22,0.10,0.18,0.02,2 @0,1.82+$i*0.18,-0.24 m=bone
  rbox bd_spf_$i 0.06,0.10,0.18,0.012,1 @0,1.84+$i*0.18,-0.38 r=-16,0,0 m=bone_dark
}
rbox bn_stern_t 0.22,0.15,0.14,0.025,2 @0,2.85,0.30 m=bone
rbox bn_stern_b 0.18,0.16,0.12,0.02,2 @0,1.98,0.26 m=bone
ico cr_heart 0.21,1 @0,2.44,0.11 s=0.92,1.12,0.82 m=core_red
ico cr_heart_in 0.11,0 @0,2.44,0.17 m=core_hot
repeat 5 i {
  let ry = 2.78 - $i * 0.168
  let rw = 0.50 - $i * 0.032
  let rz = 0.36 - $i * 0.020
  spline bn_rib_l_$i "0.10,$ry,-0.22,0.038|$rw,$ry+0.02,0.02,0.040|$rw*0.84,$ry-0.02,$rz,0.036|0.24,$ry-0.03,$rz+0.04,0.026" 10 m=bone
  mirror_obj bn_rib_l_$i bn_rib_r_$i x
}
# 5. Jagged Pauldrons, Sweeping Horns & Shredded Shoulder Tatters
pivot sh_l @0.72,2.80,0.02
spline bn_parch1_l "-0.08,0.08,0.14,0.09|0.22,0.14,0.16,0.085|0.56,0.04,0.08,0.075|0.74,-0.10,-0.04,0.045" 10 m=bone parent=sh_l
spline bn_parch2_l "-0.06,0.12,-0.12,0.085|0.24,0.16,-0.14,0.08|0.54,0.04,-0.16,0.068|0.72,-0.12,-0.22,0.04" 10 m=bone parent=sh_l
spline bn_parch3_l "0.02,0.18,0.02,0.095|0.30,0.20,0.02,0.085|0.56,0.10,-0.02,0.065" 8 m=bone parent=sh_l
spline gd_parch_l "0.04,0.06,0.22,0.028|0.34,0.08,0.20,0.024|0.62,-0.04,0.12,0.018" 8 m=gold parent=sh_l
spline bn_shh1_l "0.08,0.20,0.06,0.080|0.24,0.52,0.08,0.058|0.18,0.92,0.02,0.016" 10 m=bone parent=sh_l
spline bn_shh2_l "0.32,0.14,0.04,0.078|0.64,0.40,0.04,0.055|0.88,0.78,-0.02,0.015" 10 m=bone parent=sh_l
spline bn_shh3_l "0.48,0.00,-0.04,0.060|0.80,0.16,-0.10,0.042|1.04,0.42,-0.16,0.014" 10 m=bone parent=sh_l
spline rb_tat1_l "0.14,-0.06,0.08,0.085|0.22,-0.46,0.02,0.078|0.26,-0.88,-0.08,0.045|0.28,-1.16,-0.18,0.012" 10 m=robe parent=sh_l
spline rb_tat2_l "0.36,-0.08,-0.04,0.092|0.48,-0.52,-0.14,0.085|0.56,-0.98,-0.26,0.050|0.62,-1.32,-0.38,0.014" 10 m=robe parent=sh_l
spline rb_tat3_l "0.52,-0.12,-0.14,0.080|0.66,-0.48,-0.26,0.072|0.76,-0.86,-0.38,0.040|0.82,-1.10,-0.48,0.012" 10 m=robe parent=sh_l
spline rb_tat4_l "0.20,-0.08,-0.22,0.088|0.26,-0.56,-0.34,0.080|0.30,-1.06,-0.48,0.048|0.34,-1.40,-0.60,0.014" 10 m=robe parent=sh_l
spline gd_tat1_l "0.16,-0.12,0.12,0.022|0.24,-0.54,0.05,0.018|0.28,-0.94,-0.05,0.010" 8 m=gold parent=sh_l
spline gd_tat2_l "0.38,-0.14,-0.01,0.022|0.52,-0.60,-0.12,0.018|0.60,-1.08,-0.24,0.010" 8 m=gold parent=sh_l
mirror_group sh_l sh_r x
# 6. Armored Arms & Giant Splayed 3-Claw Therizinosaurus Scythes
pivot arm_l @0.92,2.56,0.02
spline bn_hum_l "0,0,0,0.125|0.26,-0.34,-0.02,0.115|0.46,-0.68,0.04,0.13" 10 m=bone parent=arm_l
rbox bn_elb_l 0.24,0.24,0.24,0.035,2 @0.48,-0.70,0.04 r=0,0,18 m=bone parent=arm_l
spline bn_elbsp_l "0.54,-0.68,-0.04,0.062|0.80,-0.58,-0.16,0.014" 6 m=bone parent=arm_l
spline bn_farm_l "0.48,-0.70,0.04,0.13|0.58,-1.02,0.18,0.125|0.60,-1.30,0.32,0.13" 10 m=bone parent=arm_l
rbox gd_g1_l 0.28,0.055,0.28,0.015,2 @0.57,-0.98,0.16 r=-22,0,12 m=gold parent=arm_l
rbox gd_g2_l 0.26,0.055,0.26,0.015,2 @0.60,-1.24,0.30 r=-22,0,10 m=gold parent=arm_l
rbox bn_hand_l 0.26,0.18,0.26,0.03,2 @0.60,-1.38,0.34 r=-18,0,8 m=bone parent=arm_l
spline cl_c1_l "0.46,-1.40,0.44,0.046|0.44,-1.78,0.58,0.038|0.32,-2.18,0.46,0.024|0.12,-2.50,0.22,0.006" 12 m=claw parent=arm_l
spline cl_c2_l "0.62,-1.40,0.34,0.050|0.74,-1.84,0.46,0.042|0.66,-2.28,0.30,0.026|0.44,-2.60,0.06,0.006" 12 m=claw parent=arm_l
spline cl_c3_l "0.78,-1.38,0.20,0.044|0.98,-1.76,0.26,0.036|0.96,-2.16,0.10,0.022|0.76,-2.46,-0.12,0.006" 12 m=claw parent=arm_l
spline bn_ck1_l "0.46,-1.38,0.47,0.038|0.44,-1.68,0.61,0.026|0.38,-1.96,0.56,0.011" 8 m=bone parent=arm_l
spline bn_ck2_l "0.62,-1.38,0.37,0.042|0.74,-1.72,0.50,0.028|0.70,-2.02,0.40,0.012" 8 m=bone parent=arm_l
spline bn_ck3_l "0.78,-1.36,0.23,0.036|0.98,-1.68,0.30,0.024|0.96,-1.94,0.20,0.011" 8 m=bone parent=arm_l
spline gd_cr1_l "0.45,-1.62,0.59,0.016|0.35,-2.06,0.50,0.011|0.16,-2.42,0.26,0.005" 8 m=gold parent=arm_l
spline gd_cr2_l "0.70,-1.66,0.48,0.018|0.68,-2.12,0.35,0.012|0.48,-2.50,0.12,0.005" 8 m=gold parent=arm_l
spline gd_cr3_l "0.92,-1.62,0.28,0.016|0.96,-2.04,0.16,0.011|0.80,-2.38,-0.06,0.005" 8 m=gold parent=arm_l
mirror_group arm_l arm_r x
# 7. Spiked Belt, Chevron Tabard & Shredded Robe Strips
rbox bn_pelvis 0.68,0.24,0.40,0.04,2 @0,1.74,0.0 m=bone
rbox gd_buckle 0.24,0.28,0.14,0.02,2 @0,1.72,0.22 r=0,0,45 m=gold
rbox bd_buckle_in 0.12,0.14,0.12,0.015,1 @0,1.72,0.26 r=0,0,45 m=bone_dark
spline bn_hip_l "0.24,1.78,0.14,0.068|0.46,1.72,0.06,0.062|0.62,1.58,-0.04,0.025" 8 m=bone
spline bn_hipsp_l "0.44,1.74,0.08,0.048|0.66,1.88,0.06,0.014" 6 m=bone
mirror_group bn_hip_l bn_hip_r x; mirror_group bn_hipsp_l bn_hipsp_r x
rbox rb_tab 0.34,1.26,0.09,0.02,2 @0,1.06,0.25 r=-6,0,0 m=robe
rbox rb_tab_tip 0.20,0.32,0.09,0.015,2 @0,0.36,0.33 r=-6,0,45 m=robe
rbox gd_tab_c 0.055,1.22,0.11,0.01,1 @0,1.04,0.27 r=-6,0,0 m=gold
repeat 4 i {
  rbox gd_chev_l_$i 0.17,0.045,0.11,0.01,1 @0.09,1.46-$i*0.28,0.24+$i*0.026 r=-6,0,-32 m=gold
  rbox gd_chev_r_$i 0.17,0.045,0.11,0.01,1 @-0.09,1.46-$i*0.28,0.24+$i*0.026 r=-6,0,32 m=gold
}
pivot skirt_l @0.28,1.66,-0.04
spline rb_skt1_l "0.14,0,0.14,0.088|0.24,-0.52,0.18,0.084|0.34,-1.04,0.20,0.065|0.42,-1.44,0.22,0.018" 10 m=robe parent=skirt_l
spline rb_skt2_l "0.28,0,-0.02,0.098|0.48,-0.54,-0.08,0.092|0.70,-1.08,-0.14,0.072|0.88,-1.52,-0.18,0.020" 10 m=robe parent=skirt_l
spline rb_skt3_l "0.24,0,-0.20,0.098|0.44,-0.54,-0.34,0.092|0.66,-1.04,-0.52,0.070|0.82,-1.44,-0.68,0.020" 10 m=robe parent=skirt_l
spline rb_skt4_l "0.08,0,-0.32,0.092|0.18,-0.54,-0.52,0.088|0.26,-1.04,-0.78,0.068|0.32,-1.42,-1.00,0.018" 10 m=robe parent=skirt_l
spline gd_skt1_l "0.14,-0.06,0.18,0.022|0.26,-0.62,0.22,0.018|0.38,-1.20,0.24,0.012" 8 m=gold parent=skirt_l
spline gd_skt2_l "0.30,-0.06,0.02,0.022|0.54,-0.62,-0.04,0.018|0.78,-1.24,-0.12,0.012" 8 m=gold parent=skirt_l
spline gd_skt3_l "0.26,-0.08,-0.16,0.022|0.50,-0.62,-0.32,0.018|0.72,-1.18,-0.52,0.012" 8 m=gold parent=skirt_l
mirror_group skirt_l skirt_r x
spline rb_bcl_c "0,2.78,-0.36,0.11|0,2.24,-0.52,0.10|0,1.68,-0.70,0.075|0,1.22,-0.88,0.022" 10 m=robe
spline rb_bcl_l "0.28,2.74,-0.34,0.10|0.38,2.18,-0.52,0.092|0.48,1.58,-0.72,0.068|0.56,1.08,-0.92,0.020" 10 m=robe
mirror_obj rb_bcl_l rb_bcl_r x
spline gd_bcl_l "0.28,2.68,-0.38,0.022|0.40,2.08,-0.58,0.018|0.52,1.42,-0.80,0.012" 8 m=gold
mirror_obj gd_bcl_l gd_bcl_r x
# 8. Armored Theropod Legs & Splayed 3-Toed Dinosaur Feet
pivot leg_l @0.46,1.62,0.02
spline bn_fem_l "0,0,0,0.15|0.10,-0.34,0.12,0.14|0.16,-0.66,0.20,0.15" 10 m=bone parent=leg_l
rbox bn_knee_l 0.26,0.26,0.26,0.035,2 @0.16,-0.66,0.24 r=0,0,6 m=bone parent=leg_l
rbox gd_knee_l 0.13,0.15,0.09,0.015,1 @0.16,-0.66,0.35 r=0,0,45 m=gold parent=leg_l
spline bn_shin_l "0.16,-0.66,0.18,0.135|0.20,-1.04,0.04,0.13|0.22,-1.38,0.04,0.145" 10 m=bone parent=leg_l
rbox bn_ank_l 0.26,0.20,0.28,0.035,2 @0.22,-1.38,0.06 m=bone parent=leg_l
rbox bn_ft_l 0.36,0.18,0.40,0.035,2 @0.22,-1.50,0.18 m=bone parent=leg_l
spline bn_t1_l "0.06,-1.48,0.30,0.072|-0.08,-1.52,0.58,0.056|-0.16,-1.58,0.80,0.018" 8 m=bone parent=leg_l
spline bn_t2_l "0.22,-1.48,0.34,0.078|0.22,-1.52,0.66,0.062|0.22,-1.58,0.90,0.020" 8 m=bone parent=leg_l
spline bn_t3_l "0.38,-1.48,0.30,0.072|0.52,-1.52,0.58,0.056|0.60,-1.58,0.80,0.018" 8 m=bone parent=leg_l
spline bd_hl_l "0.22,-1.48,-0.02,0.064|0.22,-1.56,-0.32,0.020" 6 m=bone_dark parent=leg_l
mirror_group leg_l leg_r x
# 9. Sweeping Articulated Dinosaur Tail
spline bd_tail "0,1.58,-0.24,0.14|-0.32,1.04,-0.76,0.115|-0.88,0.52,-1.28,0.095|-1.52,0.24,-1.68,0.075|-2.10,0.34,-1.84,0.052|-2.44,0.68,-1.76,0.022" 12 m=bone_dark
repeat 16 i {
  let u = $i / 15
  let tx = -2.42 * $u * $u
  let ty = 1.54 - 2.12 * $u + 1.24 * $u * $u
  let tz = -0.26 - 1.98 * $u + 0.48 * $u * $u
  let sz = 0.22 - 0.11 * $u
  rbox bn_tv_$i $sz,$sz*0.84,$sz*0.86,0.018,2 @$tx,$ty,$tz r=24-46*$u,-$u*55,0 m=bone
  rbox bn_tsp_$i $sz*0.34,$sz*0.85,$sz*0.32,0.012,1 @$tx,$ty+$sz*0.66,$tz-0.02 r=0,-$u*55,0 m=bone
}
# 10. Material-Grouped Voxel Sculpture & Baked AO + Crimson Motes
join bone_sculpt bn_* m=bone; join bdark_sculpt bd_* m=bone_dark
join robe_sculpt rb_* m=robe; join gold_sculpt gd_* m=gold; join claw_sculpt cl_* m=claw
mod bone_sculpt voxelize:0.052,0; mod bone_sculpt ao:0.74
mod bdark_sculpt voxelize:0.056,0; mod bdark_sculpt ao:0.70
mod robe_sculpt voxelize:0.058,0; mod robe_sculpt ao:0.54
mod gold_sculpt voxelize:0.044,0; mod claw_sculpt voxelize:0.044,0; mod claw_sculpt ao:0.58
sphere em1 0.018,8,6 @1.68,2.95,0.18 m=core_red
sphere em2 0.015,8,6 @1.92,3.55,-0.12 m=core_red
sphere em3 0.016,8,6 @1.42,4.18,-0.24 m=core_red
mirror_obj em1 em4 x; mirror_obj em2 em5 x; mirror_obj em3 em6 x
ground all
cam @4.6,2.85,7.8 -> -0.20,2.50,-0.20 fov=39"#),

        _ => None,
    }
}
