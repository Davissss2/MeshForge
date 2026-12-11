mod armory_a;
mod armory_b;
mod armory_c;
mod classic;
mod food_icons;
mod game;
mod showcase;
mod voxel_bosses;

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
