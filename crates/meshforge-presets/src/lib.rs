mod armory_a;
mod armory_b;
mod armory_c;
mod classic;
mod food_icons;
mod game;
mod showcase;
mod voxel_bosses;

// High-craft parametric 3D presets written in ultra-compact MeshForge Micro-DSL

pub fn build_r6_weapon_dsl(weapon: &str, studs: bool) -> Option<String> {
    let w = weapon.trim().to_lowercase();
    if w.is_empty() || w == "none" {
        return None;
    }
    let k = if studs { 5.0 / 1.8 } else { 1.0 };
    let hx = -0.54 * k;
    let hy = 0.74 * k; // RightArm bottom fist height (1.08 - 0.34)
    let sy = -0.34 * k; // socket local Y on RightArm
    match w.as_str() {
        "katana" | "sword" | "blade" => Some(format!(
            "mat wpn_wrap #1c1f28 r=0.78 m=0.05\n\
             mat wpn_gold #e0b44c r=0.22 m=0.90\n\
             mat wpn_blade #dce8f5 r=0.14 m=0.95\n\
             rbox wpn_grip {gw:.3},{gh:.3},{gl:.3},{gb:.3},2 @{hx:.3},{hy:.3},{gz:.3} m=wpn_wrap\n\
             rbox wpn_tsuba {tw:.3},{th:.3},{tl:.3},{tb:.3},2 @{hx:.3},{hy:.3},{tz:.3} m=wpn_gold\n\
             rbox wpn_blade {bw:.3},{bh:.3},{bl:.3},{bb:.3},2 @{hx:.3},{hy:.3},{bz:.3} m=wpn_blade\n\
             attach wpn_grip \"r6_noob:Right Arm\" keep\n\
             attach wpn_tsuba \"r6_noob:Right Arm\" keep\n\
             attach wpn_blade \"r6_noob:Right Arm\" keep\n\
             socket WeaponBase @0,{sy:.3},{sbase:.3} parent=RightArm\n\
             socket WeaponTip @0,{sy:.3},{stip:.3} parent=RightArm",
            gw = 0.045 * k, gh = 0.055 * k, gl = 0.30 * k, gb = 0.008 * k, gz = -0.02 * k,
            tw = 0.12 * k, th = 0.14 * k, tl = 0.025 * k, tb = 0.006 * k, tz = 0.15 * k,
            bw = 0.024 * k, bh = 0.052 * k, bl = 1.12 * k, bb = 0.005 * k, bz = 0.72 * k,
            sbase = 0.17 * k, stip = 1.28 * k,
        )),
        "greatsword" | "claymore" | "buster" => Some(format!(
            "mat wpn_wrap #221c1a r=0.78 m=0.06\n\
             mat wpn_gold #c89b3c r=0.25 m=0.88\n\
             mat wpn_blade #b8c6d8 r=0.20 m=0.92\n\
             rbox wpn_grip {gw:.3},{gh:.3},{gl:.3},{gb:.3},2 @{hx:.3},{hy:.3},{gz:.3} m=wpn_wrap\n\
             rbox wpn_guard {tw:.3},{th:.3},{tl:.3},{tb:.3},2 @{hx:.3},{hy:.3},{tz:.3} m=wpn_gold\n\
             rbox wpn_blade {bw:.3},{bh:.3},{bl:.3},{bb:.3},2 @{hx:.3},{hy:.3},{bz:.3} m=wpn_blade\n\
             attach wpn_grip \"r6_noob:Right Arm\" keep\n\
             attach wpn_guard \"r6_noob:Right Arm\" keep\n\
             attach wpn_blade \"r6_noob:Right Arm\" keep\n\
             socket WeaponBase @0,{sy:.3},{sbase:.3} parent=RightArm\n\
             socket WeaponTip @0,{sy:.3},{stip:.3} parent=RightArm",
            gw = 0.065 * k, gh = 0.070 * k, gl = 0.44 * k, gb = 0.010 * k, gz = -0.04 * k,
            tw = 0.34 * k, th = 0.10 * k, tl = 0.06 * k, tb = 0.012 * k, tz = 0.21 * k,
            bw = 0.055 * k, bh = 0.17 * k, bl = 1.44 * k, bb = 0.010 * k, bz = 0.96 * k,
            sbase = 0.24 * k, stip = 1.68 * k,
        )),
        "spear" | "lance" | "halberd" | "naginata" => Some(format!(
            "mat wpn_shaft #4d3422 r=0.72 m=0.05\n\
             mat wpn_gold #d4a644 r=0.25 m=0.88\n\
             mat wpn_blade #d6e4f2 r=0.16 m=0.94\n\
             rbox wpn_shaft {sw:.3},{sh:.3},{sl:.3},{sb:.3},2 @{hx:.3},{hy:.3},{sz:.3} m=wpn_shaft\n\
             rbox wpn_collar {cw:.3},{ch:.3},{cl:.3},{cb:.3},2 @{hx:.3},{hy:.3},{cz:.3} m=wpn_gold\n\
             rbox wpn_tip {bw:.3},{bh:.3},{bl:.3},{bb:.3},2 @{hx:.3},{hy:.3},{bz:.3} m=wpn_blade\n\
             attach wpn_shaft \"r6_noob:Right Arm\" keep\n\
             attach wpn_collar \"r6_noob:Right Arm\" keep\n\
             attach wpn_tip \"r6_noob:Right Arm\" keep\n\
             socket WeaponBase @0,{sy:.3},{sbase:.3} parent=RightArm\n\
             socket WeaponTip @0,{sy:.3},{stip:.3} parent=RightArm",
            sw = 0.045 * k, sh = 0.045 * k, sl = 2.15 * k, sb = 0.012 * k, sz = 0.45 * k,
            cw = 0.08 * k, ch = 0.08 * k, cl = 0.08 * k, cb = 0.010 * k, cz = 1.54 * k,
            bw = 0.032 * k, bh = 0.095 * k, bl = 0.50 * k, bb = 0.008 * k, bz = 1.80 * k,
            sbase = 1.52 * k, stip = 2.05 * k,
        )),
        "odachi" | "nodachi" => Some(format!(
            "mat wpn_wrap #1c1f28 r=0.78 m=0.05\n\
             mat wpn_gold #e0b44c r=0.22 m=0.90\n\
             mat wpn_blade #dce8f5 r=0.14 m=0.95\n\
             rbox wpn_grip {gw:.3},{gh:.3},{gl:.3},{gb:.3},2 @{hx:.3},{hy:.3},{gz:.3} m=wpn_wrap\n\
             rbox wpn_tsuba {tw:.3},{th:.3},{tl:.3},{tb:.3},2 @{hx:.3},{hy:.3},{tz:.3} m=wpn_gold\n\
             rbox wpn_blade {bw:.3},{bh:.3},{bl:.3},{bb:.3},2 @{hx:.3},{hy:.3},{bz:.3} m=wpn_blade\n\
             attach wpn_grip \"r6_noob:Right Arm\" keep\n\
             attach wpn_tsuba \"r6_noob:Right Arm\" keep\n\
             attach wpn_blade \"r6_noob:Right Arm\" keep\n\
             socket WeaponBase @0,{sy:.3},{sbase:.3} parent=RightArm\n\
             socket WeaponTip @0,{sy:.3},{stip:.3} parent=RightArm",
            gw = 0.048 * k, gh = 0.058 * k, gl = 0.44 * k, gb = 0.008 * k, gz = -0.05 * k,
            tw = 0.14 * k, th = 0.16 * k, tl = 0.028 * k, tb = 0.006 * k, tz = 0.19 * k,
            bw = 0.028 * k, bh = 0.062 * k, bl = 1.65 * k, bb = 0.006 * k, bz = 1.03 * k,
            sbase = 0.21 * k, stip = 1.86 * k,
        )),
        "staff" | "bo" => Some(format!(
            "mat wpn_shaft #563a24 r=0.74 m=0.05\n\
             mat wpn_gold #d4a644 r=0.25 m=0.88\n\
             rbox wpn_shaft {sw:.3},{sh:.3},{sl:.3},{sb:.3},2 @{hx:.3},{hy:.3},{sz:.3} m=wpn_shaft\n\
             rbox wpn_cap_a {cw:.3},{ch:.3},{cl:.3},{cb:.3},2 @{hx:.3},{hy:.3},{cz1:.3} m=wpn_gold\n\
             rbox wpn_cap_b {cw:.3},{ch:.3},{cl:.3},{cb:.3},2 @{hx:.3},{hy:.3},{cz2:.3} m=wpn_gold\n\
             attach wpn_shaft \"r6_noob:Right Arm\" keep\n\
             attach wpn_cap_a \"r6_noob:Right Arm\" keep\n\
             attach wpn_cap_b \"r6_noob:Right Arm\" keep\n\
             socket WeaponBase @0,{sy:.3},{sbase:.3} parent=RightArm\n\
             socket WeaponTip @0,{sy:.3},{stip:.3} parent=RightArm",
            sw = 0.048 * k, sh = 0.048 * k, sl = 2.05 * k, sb = 0.014 * k, sz = 0.25 * k,
            cw = 0.064 * k, ch = 0.064 * k, cl = 0.10 * k, cb = 0.010 * k, cz1 = -0.78 * k, cz2 = 1.28 * k,
            sbase = -0.78 * k, stip = 1.32 * k,
        )),
        _ => None,
    }
}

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
        ("roblox_r6", "Classic Roblox R6 Noob avatar with exact 7 R6 bones (HumanoidRootPart/Torso/Head/Arms/Legs) & named sockets (@r6:RightHand/Feet)"),
        ("roblox_r6_studs", "1:1 Roblox Studs R6 avatar (units studs, 5.0 studs tall, zero conversion) + named sockets (@r6:RightHand/LeftHand/Chest/Feet)"),
        ("roblox_r15", "Roblox-ready R15 Cyber-Ninja avatar with exact 15 R15 bones, katana on RightHand, walk anim & aura"),
        ("boss_dragon", "Rigged SDF lava drake boss with quadruped skeleton, molten core, fire breath & shockwave VFX"),
        ("sci_fi_rifle", "FPS plasma rifle with beveled chassis, holo-sight, glowing coils, muzzle socket & plasma flare"),
        ("dungeon_kit", "Modular AAA dungeon room with navmesh floor, pillars, twin shader-flame torches, chest & rune altar"),
        ("vfx_lightning", "AAA thunderstrike VFX column: flowmap distortion + branching 3D lightning bolts + interval shockwave"),
        ("vfx_heal", "AAA RPG healing sanctuary aura: emerald-gold rune circle + light beam + shield dome + energy ribbons"),
        ("crystal_potion", "Path-traced physical refractive glass RPG mana potion (tr=0.92, IOR=1.52, DoF) + glowing elixir"),
        ("knight_banner", "Medieval war banner with Verlet cloth wind simulation, gold spear pole & blazing brazier"),
        ("pixel_cannon", "Pixel-art triangular sci-fi plasma cannon with px: GL_NEAREST textures, unlit cel-ink outline & icon drop-shadow"),
        ("seat_ibiza", "Desire Red SEAT Ibiza FR (2021) 5-door hatchback with bi-cubic smooth loft, LED arrow DRLs, 2021 IFR plate & 18-in FR turbine wheels"),
        ("armory_33", "Pixel Armory #33: Hunting sniper rifle with wood stock & optic scope"),
        ("armory_35", "Pixel Armory #35: White/magenta futuristic plasma rifle with orange clip"),
        ("armory_41", "Pixel Armory #41: Orange tiger-camo bullpup tactical sniper"),
        ("armory_43", "Pixel Armory #43: Heavy iron siege hand-cannon with skull emblem & fuse"),
        ("armory_53", "Pixel Armory #53: Double-barrel dark-wood tactical shotgun"),
        ("armory_56", "Pixel Armory #56: Neon emerald cyber scythe"),
        ("armory_75", "Pixel Armory #75: Dual akimbo patriot SMGs"),
        ("armory_77", "Pixel Armory #77: Heavy crimson flare pistol"),
        ("armory_78", "Pixel Armory #78: Golden Tommy Gun with drum magazine"),
        ("armory_119", "Pixel Armory #119: Pixel-art white daisy flower bouquet"),
        ("armory_133", "Pixel Armory #133: Industrial blade rail blaster"),
        ("armory_134", "Pixel Armory #134: Hazard yellow flamethrower with twin red fuel tanks"),
        ("armory_212", "Pixel Armory #212: Heavy steel rocket launcher with hazard collar"),
        ("armory_218", "Pixel Armory #218: Quad-rail sci-fi shotgun with orange energy cells"),
        ("armory_263", "Pixel Armory #263: Glowing ice crystal broadsword with golden guard"),
        ("armory_342", "Pixel Armory #342: Precision railgun sniper with crimson rails & scope"),
        ("armory_345", "Pixel Armory #345: Royal red & gold ornate siege cannon"),
        ("armory_390", "Pixel Armory #390: Sleek navy/silver anti-materiel sniper rifle"),
        ("lucky_clover", "Glowing 4-leaf emerald clover 3D icon for Roblox Simulator stores & buffs"),
        ("shop_basket", "Chunky red 3D shopping basket icon for game store headers"),
        ("food_apple", "Glossy cartoon 3D red apple icon with leaf & cel-ink outline"),
        ("food_bananas", "Glossy cartoon 3D banana bunch icon with green crown & cel-ink outline"),
        ("food_cookie", "Chunky cartoon 3D chocolate chip cookie icon with cel-ink outline"),
        ("food_blueberries", "Glossy cartoon 3D blueberry cluster icon with emerald leaves & cel-ink outline"),
        ("cartoon_coin", "Chunky golden cartoon 3D coin icon with star emblem & cel-ink outline"),
        ("cartoon_sword", "Bright sky-blue & gold cartoon 3D hotbar sword icon with cel-ink outline"),
        ("voxel_dragon", "Glowing Cyber-Ice Crystal Voxel Dragon with face-culled voxcube bevels, floating voxel embers & mirror floor"),
        ("lich_warden", "Therizinosaurus Lich Warden dark-fantasy voxel boss with 3-ammonite halo, ruby ribcage core, triple scythe claws & tattered robes"),
        ("royal_knight", "Multi-color voxel Royal Knight with golden heraldic lion shield & chestplate (vox_merge + vox_stamp), cyan visor, crimson cape & broadsword"),
        ("gojo_voxel", "AAA Voxel Gojo Satoru (Hollow Purple) hero diorama with spiky voxel hair, open palm orb, swirling voxel energy ribbons, erupting plume & floating debris"),
        ("yuji_black_flash", "AAA Voxel-Anime Yuji/Sukuna Black Flash cinematic scene with spiky pink voxel hair, smooth anime face, foreshortened voxel fist, dual-layer black/crimson lightning, giant glowing-eye statue, Japanese voxel pagoda & moonlit night sky"),
    ]
}


pub fn get_preset_dsl(name: &str) -> Option<&'static str> {
    let k = name.to_lowercase();
    classic::get_dsl(&k)
        .or_else(|| game::get_dsl(&k))
        .or_else(|| showcase::get_dsl(&k))
        .or_else(|| voxel_bosses::get_dsl(&k))
        .or_else(|| armory_a::get_dsl(&k))
        .or_else(|| armory_b::get_dsl(&k))
        .or_else(|| armory_c::get_dsl(&k))
        .or_else(|| food_icons::get_dsl(&k))
}
