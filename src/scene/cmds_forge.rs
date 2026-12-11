// Modular Seeded Parametric Asset Generators (`forge <kind> [seed=42] [style=...]`)
// Archetypes: sword, gun, shield, tower, tree, creature, character, building, vehicle, potion

use super::SceneEngine;

impl SceneEngine {
    pub(super) fn cmd_forge(&mut self, args: &[String]) -> Result<(), String> {
        let kind = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "sword".into());
        let mut seed: u32 = 42;
        let mut style = "fantasy".to_string();
        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "seed" | "s" => seed = v.parse().unwrap_or(42),
                    "style" | "pal" | "palette" => style = v.to_lowercase(),
                    _ => {}
                }
            } else if let Ok(v) = tok.parse::<u32>() {
                seed = v;
            }
        }
        let mut rng = seed.wrapping_mul(747796405).wrapping_add(2891336453);
        let mut next_f = |lo: f32, hi: f32| -> f32 {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let u = ((rng >> 8) as f32) / 16777215.0;
            lo + (hi - lo) * u
        };

        let script = match kind.as_str() {
            "katana" | "nichirin" => {
                let bl = next_f(1.65, 2.05);
                let curve = next_f(0.11, 0.19);
                let tsuba_r = next_f(0.14, 0.19);
                let z1 = bl * 0.30;
                let z2 = bl * 0.62;
                let z3 = bl * 0.88;
                let c1 = curve * 0.12;
                let c2 = curve * 0.38;
                let c3 = curve * 0.78;
                format!(
                    "clear; env night; palette {style}; \
                    light key area @4,6,5 -> 0,1.2,0 c=#fff0dc i=2.3 size=2.0; \
                    light rim spot @-5,4,-4 -> 0,1.2,0 c=#a855f7 i=2.4 angle=44; \
                    pivot root @0,1.25,0 r=0,18,-26; \
                    rcyl tsuka 0.040,0.046,0.56,0.012,16 @0,-0.46,0 m=p_dark parent=root; \
                    repeat 7 i {{ rbox wrap_$i 0.092,0.040,0.092,0.010,2 @0,-0.67+$i*0.070,0 r=0,45,0 m=p_acc parent=root }}; \
                    rcyl kashira 0.050,0.046,0.055,0.012,16 @0,-0.76,0 m=p_acc parent=root; \
                    rcyl tsuba {tr:.2},{tr:.2},0.032,0.010,24 @0,-0.16,0 m=p_acc parent=root; \
                    torus tsuba_rim {tr2:.2},0.016,24,10 @0,-0.16,0 m=p_dark parent=root; \
                    rcyl habaki 0.052,0.060,0.095,0.008,16 @0,-0.09,0 m=p_acc parent=root; \
                    loft blade \"0:0,-0.018;0.044,0;0.010,0.038;-0.010,0.038;-0.044,0|\
                    {z1:.2}:{c1:.3},-0.016;{x1a:.3},0.002;{x1b:.3},0.042;{x1c:.3},0.042;{x1d:.3},0.002|\
                    {z2:.2}:{c2:.3},-0.014;{x2a:.3},0.004;{x2b:.3},0.038;{x2c:.3},0.038;{x2d:.3},0.004|\
                    {z3:.2}:{c3:.3},-0.010;{x3a:.3},0.005;{x3b:.3},0.028;{x3c:.3},0.028;{x3d:.3},0.005|\
                    {bl:.2}:{curve:.3},0;{x4a:.3},0.002;{x4b:.3},0.007;{x4c:.3},0.007;{x4d:.3},0.002\" 6 @0,-0.05,0 r=-90,0,0 m=p_metal parent=root; \
                    spline hamon \"0,-0.04,-0.034,0.010|{c1:.3},{y1:.2},-0.038,0.012|{c2:.3},{y2:.2},-0.034,0.011|{c3:.3},{y3:.2},-0.024,0.008|{curve:.3},{y4:.2},-0.005,0.003\" 10 m=p_glow parent=root; \
                    cam auto hero pad=1.20",
                    style = style, tr = tsuba_r, tr2 = tsuba_r + 0.008,
                    z1 = z1, z2 = z2, z3 = z3, bl = bl,
                    c1 = c1, c2 = c2, c3 = c3, curve = curve,
                    x1a = c1 + 0.046, x1b = c1 + 0.010, x1c = c1 - 0.010, x1d = c1 - 0.046,
                    x2a = c2 + 0.042, x2b = c2 + 0.009, x2c = c2 - 0.009, x2d = c2 - 0.042,
                    x3a = c3 + 0.032, x3b = c3 + 0.007, x3c = c3 - 0.007, x3d = c3 - 0.032,
                    x4a = curve + 0.008, x4b = curve + 0.002, x4c = curve - 0.002, x4d = curve - 0.008,
                    y1 = z1 - 0.05, y2 = z2 - 0.05, y3 = z3 - 0.05, y4 = bl - 0.05,
                )
            }
            "gun" | "rifle" => {
                let len = next_f(1.25, 1.85);
                let brl = next_f(0.55, 0.95);
                let glow_h = next_f(0.06, 0.11);
                format!(
                    "clear; env studio; palette {style}; \
                    rbox body {len:.2},0.28,0.20,0.03,2 @0,0.65,0 m=p_main; \
                    rcyl barrel 0.05,0.055,{brl:.2},0.01,14 @0,0.70,0 r=0,0,90 m=p_metal; snap barrel to body right gap=-0.04; \
                    rbox grip 0.16,0.34,0.14,0.02,2 @-0.32,0.38,0 r=0,0,-16 m=p_dark; \
                    rbox mag 0.18,0.32,0.12,0.02,2 @0.12,0.36,0 r=0,0,10 m=p_sec; \
                    rbox scope 0.42,0.10,0.10,0.02,2 @0,0.88,0 m=p_dark; snap scope to body top gap=0.01; \
                    rbox core {cl:.2},{glow_h:.2},0.22,0.01,1 @0.10,0.66,0 m=p_glow; \
                    ground all; cam auto hero",
                    style = style, len = len, brl = brl, glow_h = glow_h, cl = len * 0.45
                )
            }
            "shield" => {
                let w = next_f(0.95, 1.35);
                let h = next_f(1.25, 1.65);
                let studs = (next_f(6.0, 12.0).round() as u32).clamp(6, 12);
                format!(
                    "clear; env studio; palette {style}; \
                    rbox plate {w:.2},{h:.2},0.12,0.05,3 @0,0.9,0 m=p_main; \
                    rbox trim {tw:.2},{th:.2},0.08,0.04,2 @0,0.9,0.03 m=p_metal; \
                    sphere boss 0.22,18,12 @0,0.9,0.10 s=1,1,0.5 m=p_acc; \
                    rbox rune 0.14,{rh:.2},0.05,0.01,1 @0,0.9,0.09 m=p_glow; \
                    rcyl stud 0.04,0.04,0.06,0.01,10 @0,0.9,0.09 r=90,0,0 m=p_metal; \
                    ring_array stud {studs} r={sr:.2} @0,0.9,0.09; del stud; \
                    ground all; cam auto hero",
                    style = style, w = w, h = h, tw = w * 0.86, th = h * 0.86, rh = h * 0.58, studs = studs, sr = w * 0.36
                )
            }
            "tower" => {
                let h = next_f(2.6, 4.2);
                let rad = next_f(0.65, 1.05);
                let pillars = (next_f(5.0, 9.0).round() as u32).clamp(5, 9);
                format!(
                    "clear; env sunset; palette {style}; \
                    rcyl base {rb:.2},{rb2:.2},0.35,0.04,20 @0,0.18,0 m=p_dark; \
                    rcyl shaft {rad:.2},{rb:.2},{h:.2},0.04,20 @0,1.5,0 m=p_main; snap shaft to base top; \
                    cone roof {rr:.2},{rh:.2},20 @0,3.5,0 m=p_sec; snap roof to shaft top gap=-0.05; \
                    sphere beacon 0.22,16,12 @0,5,0 m=p_glow; snap beacon to roof top; \
                    rcyl col 0.11,0.12,{ch:.2},0.02,12 @0,{cy:.2},0 m=p_metal; \
                    ring_array col {pillars} r={cr:.2} @0,{cy:.2},0; del col; \
                    ground all; cam auto hero",
                    style = style, rb = rad * 1.15, rb2 = rad * 1.28, rad = rad, h = h,
                    rr = rad * 1.32, rh = h * 0.42, ch = h * 0.9, cy = 0.35 + h * 0.45, pillars = pillars, cr = rad * 1.06
                )
            }
            "tree" => {
                let th = next_f(1.6, 2.5);
                let cr = next_f(0.85, 1.35);
                let ox = next_f(0.35, 0.65);
                format!(
                    "clear; env day; palette fantasy; \
                    sdf trunk \"cap:0,0,0,0,{th:.2},0,0.28,0.14|s+0.15:cap:0,{b1:.2},0,{ox:.2},{b2:.2},0.2,0.13,0.06|s+0.15:cap:0,{b1:.2},0,-{ox:.2},{b2:.2},-0.15,0.12,0.06\" 28 m=p_main; \
                    sdf canopy \"sph:0,{cy:.2},0,{cr:.2}|s+0.25:sph:{ox:.2},{cy2:.2},0.25,{cr2:.2}|s+0.25:sph:-{ox:.2},{cy2:.2},-0.2,{cr2:.2}|s+0.2:sph:0,{cy3:.2},0,{cr3:.2}\" 28 m=p_sec; \
                    ground all; cam auto hero",
                    th = th, b1 = th * 0.65, b2 = th * 1.05, ox = ox,
                    cy = th + cr * 0.55, cr = cr, cy2 = th + cr * 0.35, cr2 = cr * 0.72, cy3 = th + cr * 1.15, cr3 = cr * 0.65
                )
            }
            "creature" | "dragon" | "beast" => {
                let wingspan = next_f(2.2, 3.0);
                let horn_len = next_f(0.50, 0.78);
                let tail_len = next_f(2.0, 2.7);
                format!(
                    "clear; env night; palette {style}; \
                    light key area @5,7,6 -> 0,1.2,0 c=#ffe8cc i=2.4 size=2.0; \
                    light rim spot @-5,4,-5 -> 0,1.4,0 c=#38c8ff i=2.2 angle=42; \
                    mat p_main #343038 r=0.62 m=0.18 tri=1 top=#585060:0.45 cavity=#0c0a0e:0.75 tex=scales:#3b3640,#1c1822,s=4,b=0.55; \
                    sdf body \"sym=x|ell:0,1.15,0.1,0.52,0.46,0.92|s+0.22:cap:0,1.28,0.75,0,1.98,1.28,0.28,0.20|s+0.18:ell:0,2.10,1.58,0.28,0.24,0.42|s+0.14:box:0,2.02,1.98,0.18,0.13,0.26,0.07|s+0.18:cap:0.38,0.98,0.42,0.50,0.12,0.52,0.18,0.11|s+0.18:cap:0.42,0.98,-0.55,0.54,0.12,-0.62,0.20,0.11\" 36 m=p_main; \
                    mod body ao:0.85; mod body wear:0.55,#d8e4ff,#0c0a10; \
                    spline tail \"0,1.05,-0.75,0.26|0,0.88,-1.55,0.18|0.18,0.78,-{tl1:.2},0.11|0.0,1.04,-{tl2:.2},0.03\" 12 m=p_main; \
                    spline horn_l \"0.16,2.24,1.42,0.075|0.34,2.52,1.18,0.052|0.48,{hl:.2},0.88,0.015\" 10 m=p_acc; \
                    mirror_group horn_l horn_r x; \
                    sphere eye_l 0.055,12,10 @0.22,2.16,1.76 m=p_glow; mirror_obj eye_l eye_r x; \
                    pivot wing_l @0.32,1.44,0.22; \
                    spline wspar_l \"0,0,0,0.085|{w1:.2},0.88,-0.15,0.06|{w2:.2},0.65,-0.52,0.03\" 10 m=p_dark parent=wing_l; \
                    rbox wmem_l {wm:.2},0.03,0.88,0.01,2 @{w1:.2},0.52,-0.38 r=18,-12,24 m=p_sec parent=wing_l; \
                    mirror_group wing_l wing_r x; \
                    cone spike_src 0.065,0.22,8 @0,0,0 m=p_acc; \
                    along tail spike_src 7 align=1 scale_end=0.35 offset=0,0.16,0; del spike_src; \
                    cam auto hero pad=1.22",
                    style = style, tl1 = tail_len * 0.78, tl2 = tail_len, hl = 2.25 + horn_len,
                    w1 = wingspan * 0.48, w2 = wingspan, wm = wingspan * 0.68
                )
            }
            "character" | "hero" | "knight" => {
                let h_mul = next_f(0.95, 1.12);
                let shoulder_w = next_f(0.32, 0.42);
                format!(
                    "clear; env studio; palette {style}; \
                    light key area @4,6,5 -> 0,1.2,0 c=#fff2e0 i=2.1 size=1.8; \
                    light rim dir @-5,4,-4 c=#44ccff i=0.95; \
                    rbox torso 0.56,{th:.2},0.30,0.06,3 @0,1.26,0 m=p_main; mod torso wear:0.45,#e4ecff,#161820; \
                    rbox chest_core 0.16,0.16,0.08,0.02,2 @0,1.34,0.14 m=p_glow; \
                    rbox waist 0.44,0.20,0.26,0.04,2 @0,0.88,0 m=p_dark; \
                    sphere head 0.21,18,14 @0,1.76,0 m=p_metal; \
                    rbox visor 0.28,0.07,0.10,0.02,2 @0,1.77,0.16 m=p_glow; \
                    rbox crest 0.06,0.18,0.34,0.02,2 @0,1.98,-0.02 m=p_acc; \
                    pivot arm_l @{sw:.2},1.46,0; \
                    sphere pauldron_l 0.18,14,10 @0.06,0.06,0 s=1.2,0.9,1.1 m=p_metal parent=arm_l; \
                    capsule uarm_l 0.085,0.32,12 @0.10,-0.20,0 r=0,0,8 m=p_sec parent=arm_l; \
                    capsule farm_l 0.075,0.30,12 @0.14,-0.52,0.04 r=-12,0,4 m=p_metal parent=arm_l; \
                    mirror_group arm_l arm_r x; \
                    pivot leg_l @0.15,0.78,0; \
                    capsule thigh_l 0.10,0.38,12 @0,-0.20,0 m=p_sec parent=leg_l; \
                    capsule shin_l 0.085,0.38,12 @0,-0.58,0 m=p_metal parent=leg_l; \
                    rbox boot_l 0.16,0.12,0.28,0.03,2 @0,-0.78,0.05 m=p_dark parent=leg_l; \
                    mirror_group leg_l leg_r x; \
                    rbox cape 0.54,1.15,0.04,0.01,2 @0,0.95,-0.20 r=8,0,0 m=p_sec; mod cape cloth:1.2,8.0,16; \
                    socket hand_r @-0.54,0.88,0.08; \
                    cam auto hero pad=1.22",
                    style = style, th = 0.62 * h_mul, sw = shoulder_w
                )
            }
            "building" | "house" | "keep" => {
                let w = next_f(2.4, 3.4);
                let h = next_f(2.1, 2.9);
                let d = next_f(2.2, 3.0);
                let rw = w * 0.56;
                format!(
                    "clear; env sunset; palette {style}; \
                    rbox plinth {pw:.2},0.30,{pd:.2},0.04,2 @0,0.15,0 m=p_dark; \
                    rbox walls {w:.2},{h:.2},{d:.2},0.05,2 @0,1.4,0 m=p_main; snap walls to plinth top; mod walls ao:0.65; \
                    rbox trim_top {tw:.2},0.16,{td:.2},0.03,2 @0,2.8,0 m=p_metal; snap trim_top to walls top; \
                    pyramid roof {rw:.2},{rh:.2},4 @0,3.6,0 r=0,45,0 m=p_sec; snap roof to trim_top top gap=-0.04; \
                    arch door 0.42,0.95,0.16,0.14,12 @0,0.82,{dz:.2} m=p_dark; \
                    rbox door_glow 0.62,0.88,0.06,0.01,1 @0,0.74,{dz2:.2} m=p_glow; \
                    rbox win_l 0.42,0.52,0.10,0.02,2 @-{wx:.2},{wy:.2},{dz:.2} m=p_glow; mirror_obj win_l win_r x; \
                    rbox chimney 0.36,0.95,0.36,0.03,2 @{cx:.2},{cy:.2},-{cz:.2} m=p_dark; \
                    cam auto hero pad=1.25",
                    style = style, pw = w + 0.35, pd = d + 0.35, w = w, h = h, d = d,
                    tw = w + 0.22, td = d + 0.22, rw = rw * 1.48, rh = h * 0.58,
                    dz = d * 0.5 + 0.04, dz2 = d * 0.5 + 0.01, wx = w * 0.30, wy = h * 0.62,
                    cx = w * 0.26, cy = h + 0.68, cz = d * 0.22
                )
            }
            "vehicle" | "car" | "hover" => {
                let len = next_f(2.6, 3.4);
                let wid = next_f(1.25, 1.55);
                let hw = wid * 0.5;
                let hl = len * 0.5;
                format!(
                    "clear; env studio; palette {style}; \
                    light key area @5,6,5 -> 0,0.8,0 c=#fff5e8 i=2.4 size=2.4; \
                    loft chassis \"-{hl:.2}:0,-0.22;{hw:.2},-0.18;{hw:.2},0.16;{hw2:.2},0.34;0,0.38;-{hw2:.2},0.34;-{hw:.2},0.16;-{hw:.2},-0.18|\
                    0:0,-0.26;{hw3:.2},-0.22;{hw3:.2},0.18;{hw2:.2},0.48;0,0.56;-{hw2:.2},0.48;-{hw3:.2},0.18;-{hw3:.2},-0.22|\
                    {hl:.2}:0,-0.16;{hw4:.2},-0.12;{hw4:.2},0.10;{hw4:.2},0.22;0,0.26;-{hw4:.2},0.22;-{hw4:.2},0.10;-{hw4:.2},-0.12\" 6 @0,0.52,0 m=p_main; \
                    mat glass #09121e r=0.05 m=0.3 cc=1.0 tr=0.35 ior=1.5; \
                    rbox cockpit {cw:.2},0.34,{cl:.2},0.12,3 @0,0.92,-0.12 m=glass; \
                    rcyl wheel_fl 0.30,0.30,0.22,0.04,18 @{wx:.2},0.30,{wz:.2} r=0,0,90 m=p_dark; \
                    mirror_obj wheel_fl wheel_fr x; \
                    clone wheel_fl wheel_rl @{wx:.2},0.30,-{wz:.2}; mirror_obj wheel_rl wheel_rr x; \
                    rbox head_l 0.24,0.08,0.08,0.02,2 @{hx:.2},0.56,{hz:.2} m=p_glow; mirror_obj head_l head_r x; \
                    rcyl thruster_l 0.14,0.16,0.26,0.02,14 @{tx:.2},0.52,-{hl:.2} r=90,0,0 m=p_metal; mirror_obj thruster_l thruster_r x; \
                    cam auto hero pad=1.22",
                    style = style, hl = hl, hw = hw, hw2 = hw * 0.72, hw3 = hw * 1.06, hw4 = hw * 0.68,
                    cw = wid * 0.68, cl = len * 0.42, wx = hw + 0.08, wz = hl * 0.62,
                    hx = hw * 0.56, hz = hl - 0.04, tx = hw * 0.36
                )
            }
            "potion" | "flask" => {
                let belly = next_f(0.42, 0.58);
                let neck_h = next_f(0.32, 0.50);
                format!(
                    "clear; env night; palette {style}; \
                    light key area @4,5,5 -> 0,0.7,0 c=#fff0dd i=2.0 size=1.6; \
                    mat flask_glass #d8f4ff r=0.06 m=0.05 cc=1.0 tr=0.82 ior=1.48 o=0.45; \
                    lathe bottle \"0.02,0;{b0:.2},0.02;{belly:.2},0.32;{belly:.2},0.68;0.14,0.98;0.14,{nh:.2};0.20,{nh2:.2};0.16,{nh2:.2}\" 24 @0,0,0 m=flask_glass; \
                    sphere liquid {liq:.2},20,14 @0,0.48,0 s=1,0.88,1 m=p_glow; \
                    rcyl collar 0.18,0.18,0.12,0.02,18 @0,{coly:.2},0 m=p_acc; \
                    rcyl cork 0.13,0.11,0.22,0.02,14 @0,{corky:.2},0 m=p_dark; \
                    torus rune_ring {rr:.2},0.022,24,10 @0,0.52,0 r=18,0,12 m=p_glow; \
                    cam auto hero pad=1.25",
                    style = style, b0 = belly * 0.65, belly = belly, nh = 0.98 + neck_h, nh2 = 1.04 + neck_h,
                    liq = belly * 0.80, coly = 0.96 + neck_h * 0.5, corky = 1.12 + neck_h, rr = belly * 1.38
                )
            }
            _ => {
                let bl = next_f(1.55, 2.05);
                let bw = next_f(0.20, 0.28);
                let gw = next_f(0.32, 0.44);
                format!(
                    "clear; env night; palette {style}; \
                    light key dir @5,8,6 c=#fff2e0 i=1.5; light rim dir @-6,5,-4 c=#38c8ff i=1.1; \
                    rcyl ped 0.62,0.72,0.16,0.03,24 @0,0.08,0 m=p_dark; \
                    pivot root @0,1.25,0 r=0,18,-28; \
                    rcyl grip 0.048,0.055,0.48,0.012,16 @0,-0.46,0 m=p_dark parent=root; \
                    torus wrap1 0.058,0.012,14,8 @0,-0.34,0 r=90,0,0 m=p_acc parent=root; \
                    torus wrap2 0.058,0.012,14,8 @0,-0.56,0 r=90,0,0 m=p_acc parent=root; \
                    ico pommel 0.095,1 @0,-0.74,0 m=p_metal parent=root; \
                    sphere pgem 0.055,14,10 @0,-0.74,0.06 m=p_glow parent=root; \
                    rbox guard_c 0.26,0.13,0.15,0.03,2 @0,-0.19,0 m=p_metal parent=root; \
                    rbox wing_l {gw:.2},0.09,0.11,0.025,2 @0.24,-0.15,0 r=0,0,22 m=p_metal parent=root; \
                    mirror_obj wing_l wing_r x; \
                    ico gem 0.075,1 @0,-0.19,0.085 s=0.9,1.2,0.5 m=p_glow parent=root; \
                    rbox blade {bw:.2},{bl:.2},0.055,0.022,2 @0,{by:.2},0 m=p_metal parent=root; mod blade taper:0.62; \
                    rbox fuller {fw:.2},{fl:.2},0.064,0.01,1 @0,{fy:.2},0 m=p_glow parent=root; \
                    cam auto hero pad=1.18",
                    style = style, gw = gw, bw = bw, bl = bl, by = -0.14 + bl * 0.5, fw = bw * 0.24, fl = bl * 0.62, fy = -0.04 + bl * 0.34
                )
            }
        };
        let rep = self.exec(&script);
        if !rep.errors.is_empty() {
            return Err(rep.errors.join(" | "));
        }
        Ok(())
    }
}
