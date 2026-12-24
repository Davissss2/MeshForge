/// Layer-2 thin editable SFX presets built strictly on top of Layer-1 DSP primitives.
/// Every preset is a compact Micro-DSL recipe that AI agents can use directly or override with `--var` / extra layers.

pub fn list_sfx_presets() -> Vec<(&'static str, &'static str)> {
    vec![
        // Combat & Action
        ("whoosh", "Sweeping air whoosh for swings and dashes"),
        ("sword_whoosh", "Crisp katana/sword air slice with subtle steel whistle"),
        ("slash", "Anime sword slash: air whoosh + sub punch + metallic shimmer"),
        ("sub_punch", "Deep sub-bass punch transient (150->36Hz) for layered hit/ability feel"),
        ("hit_crack", "Crisp mid-high strike crack & slice bite for combat impact layering"),
        ("impact_tail", "Dark resonant rumble + stereo reverb tail for cinematic impact decay"),
        ("combat_hit_layered", "3-layer normalized combat hit: sub-bass punch + mid/high crack + stereo tail"),
        ("impact", "Heavy punchy physical impact with sub drop and crunch"),
        ("hit_thud", "Blunt melee hit thud"),
        ("explosion", "Layered sub-boom, roaring fire rumble, and debris crackle"),
        ("heavy_slam", "Ground-shattering boss slam with low-end seismic decay"),
        ("body_fall", "Dull ragdoll/body thud on ground"),
        ("parry_clang", "Bright metallic sword parry clang with ringing modal harmonics"),
        ("blade_draw", "Metallic blade unsheathing scrape + ringing steel harmonics (alias: katana_draw)"),
        ("slash_light", "Fast light blade air slice + crisp steel whistle (alias: katana_slash_light)"),
        ("slash_heavy", "Wide heavy blade cleave + sub punch + ringing trail (alias: katana_slash_heavy)"),
        ("dash_whoosh", "Snappy flash-step vacuum snap + stereo air rush (alias: shunpo_whoosh)"),
        ("aura_hum", "Deep resonant energy aura drone with LFO harmonic shimmer (alias: reiatsu_hum)"),
        ("release_chime", "Crystalline harmonic power release chime + airy swell (alias: shikai_release_chime)"),
        ("release_boom", "Reverse intake swell into sub-bass shockwave bloom (alias: bankai_boom)"),
        ("monster_screech", "Formant-swept FM + distorted resonant creature shriek (alias: hollow_screech)"),
        ("beam_charge_fire", "Rising harmonic beam charge into wavefold energy discharge (alias: cero_charge_fire)"),
        ("laser", "Sci-fi plasma/laser pew with FM sweep"),
        ("plasma_shot", "Heavy energy blaster shot with wavefold bite"),
        ("mag_click", "Crisp mechanical magazine/latch double click"),
        ("pickaxe_hit", "Metallic pickaxe strike on stone/ore"),
        ("axe_chop", "Heavy wood/timber axe chop"),
        ("jump_launch", "Snappy upward jump whoosh + spring impulse"),
        ("land_impact", "Grounded footstep landing thud with gravel crunch"),
        ("wing_beat", "Low resonant feathered/dragon wing flap"),
        // Magic & Anime VFX
        ("magic_charge", "Rising crystalline harmonic charge-up"),
        ("lightning", "Crackling high-voltage thunderbolt snap + sub rumble"),
        ("fireball_cast", "Igniting fire burst + roaring flame whoosh"),
        ("ice_shatter", "Crystalline high-frequency ice shatter"),
        ("portal_hum", "Deep resonant sci-fi/arcane portal drone"),
        ("black_flash", "Ultra-punchy anime dark-lightning spatial impact"),
        ("powerup", "Ascending shimmering chime arpeggio"),
        ("heal_chime", "Warm harmonic restorative shimmer"),
        // UI, Economy & Foley
        ("ui_click", "Clean modern game UI tactile click"),
        ("ui_hover", "Soft subtle UI hover tick"),
        ("ui_confirm", "Crisp positive two-tone UI confirmation"),
        ("ui_error", "Short low buzzer UI rejection"),
        ("coin", "Bright metallic coin pickup double chime"),
        ("loot_drop", "Sparkling rare loot drop reveal"),
        ("footstep", "Natural percussive footstep on stone/dirt"),
        ("espresso_steam", "Filtered pressurized steam hiss"),
        ("sip_bite", "Quick crisp stylized bite/crunch foley"),
        ("retro_jump", "Classic 8-bit chiptune upward jump"),
        ("retro_hit", "Bitcrushed 8-bit retro damage hit"),
        // Seamless Loopable Ambients & Organic/Mechanical Foley
        ("ocean_waves", "16s seamless loopable stereo coastal surf waves + foam wash (seam < 0.001)"),
        ("coastal_breeze", "16s seamless loopable coastal wind/breeze with drifting bandpass gusts"),
        ("rain", "16s seamless loopable stereo rain wash + surface droplet crackle"),
        ("forest_wind", "16s seamless loopable woodland foliage rustle + canopy gust swells"),
        ("bird_call", "Organic formant-swept coastal bird/seagull cry with vibrato (alias: seagull_call)"),
        ("mechanical_ratchet", "Crisp metallic click-train ratchet for fishing reel drag/gears (alias: reel_drag)"),
    ]
}

pub fn get_sfx_preset_dsl(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "whoosh" => Some(
            "sfx whoosh dur=0.42 sr=48000 ch=2 | \
             layer noise:pink gain=0.95 bp=280->1800,1.4 lp=3400->700 env=0.07,0.16,0.0,0.18 | \
             layer sine gain=0.32 f=190->75 env=0.05,0.14,0.0,0.15 | \
             dc | norm -1.0",
        ),
        "sword_whoosh" => Some(
            "sfx sword_whoosh dur=0.36 sr=48000 ch=2 | \
             layer noise:pink gain=0.95 hp=350 lp=5600->950,1.2 env=0.025,0.11,0.0,0.18 | \
             layer noise:white gain=0.45 bp=2600->4400,2.2 env=0.02,0.09,0.0,0.12 pan=0.18 | \
             layer sine gain=0.30 f=340->120 env=0.01,0.08,0.0,0.10 | \
             dc | norm -1.0",
        ),
        "slash" => Some(
            "sfx slash dur=0.52 sr=48000 ch=2 | \
             layer noise:pink gain=0.92 width=0.95 hp=320 lp=6200->680,1.1 env=0.015,0.12,0.0,0.24 | \
             layer noise:pink gain=0.45 width=1.0 bp=1800->5200,1.6 dur=0.14 rev=1 env=0.01,0.08,0.0,0.05 | \
             layer sine t0=0.05 gain=0.72 f=140->42 env=0.002,0.08,0.0,0.12 dist=0.8 | \
             layer modal t0=0.06 gain=0.28 width=0.9 freqs=1680,2740,4320,6180 decay=0.22 lp=4800 env=0.002,0.12,0.0,0.20 | \
             fx reverb 0.42,0.52,0.18 | dc | limiter -0.5 | norm -1.0",
        ),
        "sub_punch" => Some(
            "sfx sub_punch dur=0.38 sr=48000 ch=2 | \
             layer sine gain=1.0 f=155->36 env=0.001,0.09,0.0,0.18 dist=1.1 | \
             layer tri gain=0.42 f=92->30 env=0.001,0.05,0.0,0.10 lp=420 | \
             dc | limiter -0.5 | norm -1.0",
        ),
        "hit_crack" | "slice_hit" => Some(
            "sfx hit_crack dur=0.32 sr=48000 ch=2 | \
             layer noise:white gain=0.95 bp=2200->900,1.3 env=0.001,0.045,0.0,0.09 dist=0.9 | \
             layer modal t0=0.004 gain=0.48 width=0.8 freqs=1420,2580,3960,5640 decay=0.14 env=0.001,0.06,0.0,0.12 | \
             dc | limiter -0.5 | norm -1.0",
        ),
        "impact_tail" | "energy_tail" => Some(
            "sfx impact_tail dur=0.85 sr=48000 ch=2 | \
             layer noise:brown gain=0.75 width=0.95 lp=680->140,1.0 env=0.02,0.25,0.0,0.48 | \
             layer noise:pink t0=0.02 gain=0.35 width=1.0 bp=950->380,1.4 env=0.03,0.22,0.0,0.45 | \
             fx reverb 0.68,0.58,0.34 | dc | limiter -0.5 | norm -1.0",
        ),
        "combat_hit_layered" => Some(
            "sfx combat_hit_layered dur=0.72 sr=48000 ch=2 | \
             layer sine t0=0.0 gain=1.0 f=155->36 env=0.001,0.09,0.0,0.16 dist=1.2 | \
             layer noise:white t0=0.005 gain=0.88 width=0.75 bp=2400->850,1.2 env=0.001,0.05,0.0,0.10 dist=0.8 | \
             layer modal t0=0.008 gain=0.38 width=0.85 freqs=1480,2620,4180 decay=0.16 env=0.001,0.07,0.0,0.14 | \
             layer noise:brown t0=0.04 gain=0.62 width=1.0 lp=620->140,1.0 env=0.02,0.22,0.0,0.38 | \
             fx reverb 0.56,0.54,0.24 | dc | limiter -0.5 | norm -1.0",
        ),
        "impact" => Some(
            "sfx impact dur=0.46 sr=48000 ch=2 | \
             layer sine gain=1.0 f=165->36 env=0.001,0.11,0.0,0.18 dist=3.2 | \
             layer noise:brown gain=0.85 lp=1400->220 env=0.001,0.09,0.0,0.18 dist=1.8 | \
             layer noise:white gain=0.58 hp=900 lp=4800 env=0.001,0.025,0.0,0.04 | \
             fx comp -12,4,2,50,3 | dc | limiter -0.5 | norm -1.0",
        ),
        "hit_thud" => Some(
            "sfx hit_thud dur=0.28 sr=48000 ch=2 | \
             layer sine gain=1.0 f=150->44 env=0.001,0.08,0.0,0.10 dist=2.0 | \
             layer noise:brown gain=0.65 lp=900->180 env=0.001,0.05,0.0,0.08 | \
             dc | norm -1.0",
        ),
        "explosion" => Some(
            "sfx explosion dur=1.65 sr=48000 ch=2 | \
             layer sine gain=1.0 f=115->28 env=0.002,0.36,0.0,0.75 dist=1.2 | \
             layer noise:brown gain=0.95 width=1.0 lp=1400->120 env=0.004,0.50,0.04,0.85 dist=0.9 | \
             layer noise:pink gain=0.72 width=0.95 hp=140 lp=3600->320 env=0.002,0.24,0.0,0.60 | \
             layer noise:crackle t0=0.05 gain=0.30 width=1.0 density=160 hp=800 lp=4800 env=0.02,0.35,0.0,0.55 | \
             fx comp -13,4,4,95,3 | fx reverb 0.70,0.55,0.24 | dc | limiter -0.5 | norm -1.0",
        ),
        "heavy_slam" => Some(
            "sfx heavy_slam dur=0.92 sr=48000 ch=2 | \
             layer sine gain=1.0 f=145->28 env=0.001,0.28,0.0,0.42 dist=4.5 | \
             layer noise:brown gain=0.88 lp=1200->140 env=0.002,0.25,0.0,0.45 | \
             layer modal t0=0.005 gain=0.42 freqs=185,312,510,820 decay=0.24 env=0.001,0.18,0.0,0.25 | \
             fx reverb 0.55,0.5,0.20 | dc | limiter -0.5 | norm -1.0",
        ),
        "body_fall" => Some(
            "sfx body_fall dur=0.38 sr=48000 ch=2 | \
             layer sine gain=0.92 f=115->38 env=0.002,0.09,0.0,0.14 dist=1.4 | \
             layer noise:brown gain=0.72 lp=680->150 env=0.002,0.08,0.0,0.15 | \
             layer noise:pink t0=0.06 gain=0.35 lp=950->220 env=0.003,0.06,0.0,0.10 | \
             dc | norm -1.0",
        ),
        "parry_clang" | "metal_parry_clang" => Some(
            "sfx parry_clang dur=0.72 sr=48000 ch=2 | \
             layer modal gain=0.95 freqs=1220,1980,3140,4680,6420 decay=0.34 env=0.001,0.28,0.0,0.36 | \
             layer fm gain=0.52 f=980->740 fm=2.73,5.5,0.09 env=0.001,0.08,0.0,0.12 | \
             layer noise:white gain=0.42 hp=2200 env=0.001,0.018,0.0,0.025 | \
             fx reverb 0.45,0.35,0.22 | dc | norm -1.0",
        ),
        "blade_draw" | "katana_draw" => Some(
            "sfx blade_draw dur=0.72 sr=48000 ch=2 | \
             layer noise:white gain=0.62 bp=2400->5800,3.2 env=0.02,0.24,0.05,0.20 pan=-0.12 | \
             layer modal t0=0.04 gain=0.82 freqs=1840,2960,4420,6280 decay=0.36 env=0.01,0.26,0.0,0.34 pan=0.12 | \
             layer modal gain=0.45 freqs=920,1540 decay=0.05 env=0.001,0.03,0.0,0.04 | \
             fx reverb 0.38,0.32,0.18 | dc | limiter -0.5 | norm -1.0",
        ),
        "slash_light" | "katana_slash_light" => Some(
            "sfx slash_light dur=0.62 sr=48000 ch=2 | \
             layer noise:pink gain=0.95 width=0.90 hp=420 lp=6800->1100,1.2 env=0.012,0.12,0.0,0.26 | \
             layer noise:white gain=0.46 bp=3200->5400,2.4 env=0.01,0.09,0.0,0.18 pan=0.15 | \
             layer modal t0=0.03 gain=0.36 freqs=2140,3580,5320 decay=0.22 env=0.002,0.14,0.0,0.22 | \
             fx reverb 0.36,0.40,0.16 | dc | limiter -0.5 | norm -1.0",
        ),
        "slash_heavy" | "katana_slash_heavy" => Some(
            "sfx slash_heavy dur=0.84 sr=48000 ch=2 | \
             layer noise:pink gain=0.95 width=1.0 hp=220 lp=5800->480,1.1 env=0.008,0.22,0.0,0.40 | \
             layer noise:white gain=0.45 width=1.0 bp=1800->4600,1.6 dur=0.14 env=0.005,0.07,0.0,0.06 | \
             layer sine t0=0.02 gain=0.88 f=155->34 env=0.002,0.14,0.0,0.28 dist=1.8 | \
             layer modal t0=0.03 gain=0.42 width=0.9 freqs=1280,2140,3480,5120 decay=0.34 env=0.002,0.18,0.0,0.34 | \
             fx comp -12,4,2,60,3 | fx reverb 0.52,0.48,0.22 | dc | limiter -0.5 | norm -1.0",
        ),
        "dash_whoosh" | "shunpo_whoosh" => Some(
            "sfx dash_whoosh dur=0.68 sr=48000 ch=2 | \
             layer noise:pink gain=0.96 width=1.0 hp=360 lp=7400->520,1.4 env=0.008,0.12,0.0,0.32 | \
             layer sine gain=0.72 f=320->52 env=0.002,0.09,0.0,0.16 dist=1.4 | \
             layer noise:white gain=0.44 bp=2200->6400,2.2 dur=0.18 rev=1 env=0.005,0.08,0.0,0.08 | \
             fx reverb 0.42,0.40,0.18 | dc | limiter -0.5 | norm -1.0",
        ),
        "aura_hum" | "reiatsu_hum" => Some(
            "sfx aura_hum dur=1.45 sr=48000 ch=2 | \
             layer saw gain=0.58 unison=5 detune=18 width=0.95 f=65.41 lp=480,1.8 lfo=3.8,0.24,filter env=0.18,0.45,0.65,0.36 | \
             layer fm gain=0.52 f=130.81 fm=1.5,2.2,1.4 lfo=5.2,0.18,amp lp=1200,1.4 env=0.20,0.40,0.60,0.38 pan=-0.2 | \
             layer noise:pink gain=0.34 width=1.0 bp=620,1.5 lfo=2.6,0.25,amp env=0.22,0.42,0.55,0.36 pan=0.2 | \
             fx reverb 0.68,0.45,0.30 | dc | limiter -0.5 | norm -1.0",
        ),
        "release_chime" | "shikai_release_chime" => Some(
            "sfx release_chime dur=1.12 sr=48000 ch=2 | \
             layer modal gain=0.90 width=0.9 freqs=880,1318.5,1760,2637,3520 decay=0.55 env=0.004,0.38,0.0,0.52 | \
             layer sine t0=0.04 gain=0.58 f=1760->1764 lfo=6.0,0.14,amp env=0.02,0.35,0.0,0.48 pan=0.22 | \
             layer noise:pink gain=0.42 width=1.0 bp=900->4200,1.6 env=0.02,0.18,0.0,0.32 | \
             fx reverb 0.65,0.34,0.32 | dc | limiter -0.5 | norm -1.0",
        ),
        "release_boom" | "bankai_boom" => Some(
            "sfx release_boom dur=1.58 sr=48000 ch=2 | \
             layer noise:pink dur=0.22 gain=0.88 width=1.0 bp=420->4600,1.4 env=0.004,0.14,0.25,0.06 | \
             layer sine t0=0.14 dur=1.35 gain=1.0 f=135->26 env=0.002,0.38,0.0,0.72 dist=1.8 | \
             layer noise:brown t0=0.14 dur=1.38 gain=0.92 width=1.0 lp=1800->120 env=0.003,0.42,0.06,0.72 dist=1.2 | \
             layer modal t0=0.15 dur=1.18 gain=0.48 width=1.0 freqs=220,440,880,1480,2320 decay=0.52 env=0.004,0.34,0.0,0.56 | \
             fx comp -12,4,3,80,3 | fx reverb 0.74,0.46,0.30 | dc | limiter -0.5 | norm -1.0",
        ),
        "monster_screech" | "hollow_screech" => Some(
            "sfx monster_screech dur=1.05 sr=48000 ch=2 | \
             layer fm gain=0.88 f=680->1480 fm=2.85,8.5,0.42 lfo=18.0,0.12,pitch env=0.03,0.35,0.22,0.38 dist=2.8 | \
             layer saw gain=0.62 unison=3 detune=26 width=0.9 f=420->240 bp=1600->3400,2.8 env=0.04,0.32,0.18,0.42 fold=1.6 | \
             layer noise:pink gain=0.45 bp=2200->4200,2.0 env=0.03,0.30,0.15,0.38 | \
             fx reverb 0.58,0.42,0.24 | dc | limiter -0.5 | norm -1.0",
        ),
        "beam_charge_fire" | "cero_charge_fire" => Some(
            "sfx beam_charge_fire dur=1.48 sr=48000 ch=2 | \
             layer saw dur=0.58 gain=0.56 unison=5 detune=20 width=0.95 f=110->660 lp=320->4200,1.6 env=0.18,0.30,0.10,0.06 | \
             layer noise:pink dur=0.56 gain=0.48 width=1.0 bp=500->5200,2.0 rev=1 env=0.04,0.32,0.0,0.18 | \
             layer fm t0=0.56 dur=0.88 gain=0.95 f=920->72 fm=2.1,7.0,0.28 fold=2.2 env=0.002,0.26,0.0,0.48 | \
             layer sine t0=0.56 dur=0.88 gain=0.92 f=165->32 dist=2.4 env=0.002,0.24,0.0,0.46 | \
             layer noise:brown t0=0.56 dur=0.88 gain=0.82 width=1.0 lp=2400->160 env=0.004,0.28,0.0,0.48 | \
             fx comp -12,4,3,70,3 | fx reverb 0.64,0.46,0.26 | dc | limiter -0.5 | norm -1.0",
        ),
        "laser" => Some(
            "sfx laser dur=0.34 sr=48000 ch=2 | \
             layer fm gain=0.88 f=1650->180 fm=1.5,4.2,0.14 env=0.002,0.14,0.0,0.14 dist=1.8 | \
             layer saw gain=0.48 f=1200->140 lp=4200->600,2.4 env=0.002,0.12,0.0,0.12 | \
             fx delay 42,0.25,0.18 | dc | norm -1.0",
        ),
        "plasma_shot" => Some(
            "sfx plasma_shot dur=0.44 sr=48000 ch=2 | \
             layer fm gain=0.92 f=880->82 fm=2.2,6.0,0.16 env=0.002,0.16,0.0,0.18 fold=1.8 | \
             layer sine gain=0.78 f=210->44 env=0.001,0.11,0.0,0.15 dist=2.8 | \
             layer noise:pink gain=0.45 bp=1400->420,1.6 env=0.002,0.09,0.0,0.14 | \
             fx reverb 0.35,0.4,0.14 | dc | limiter -0.5 | norm -1.0",
        ),
        "mag_click" => Some(
            "sfx mag_click dur=0.22 sr=48000 ch=2 | \
             layer modal gain=0.82 freqs=1850,3120,4940 decay=0.035 env=0.0005,0.025,0.0,0.03 | \
             layer modal t0=0.075 gain=0.95 freqs=2240,3680,5820 decay=0.045 env=0.0005,0.03,0.0,0.035 | \
             layer noise:white t0=0.075 gain=0.40 hp=2400 env=0.0005,0.012,0.0,0.015 | \
             dc | norm -1.0",
        ),
        "pickaxe_hit" => Some(
            "sfx pickaxe_hit dur=0.42 sr=48000 ch=2 | \
             layer modal gain=0.88 freqs=1680,2890,4520,6710 decay=0.18 env=0.001,0.12,0.0,0.18 | \
             layer sine gain=0.62 f=210->65 env=0.001,0.05,0.0,0.08 dist=2.2 | \
             layer noise:crackle t0=0.015 gain=0.50 density=360 hp=1100 env=0.002,0.12,0.0,0.16 | \
             dc | norm -1.0",
        ),
        "axe_chop" => Some(
            "sfx axe_chop dur=0.34 sr=48000 ch=2 | \
             layer sine gain=0.92 f=240->62 env=0.001,0.07,0.0,0.09 dist=2.4 | \
             layer modal gain=0.65 freqs=420,760,1310,2140 decay=0.07 env=0.001,0.05,0.0,0.07 | \
             layer noise:brown gain=0.68 bp=780->320,1.2 env=0.001,0.05,0.0,0.08 | \
             dc | norm -1.0",
        ),
        "jump_launch" => Some(
            "sfx jump_launch dur=0.30 sr=48000 ch=2 | \
             layer sine gain=0.78 f=140->460 env=0.004,0.12,0.0,0.12 | \
             layer noise:pink gain=0.62 bp=450->2200,1.5 env=0.008,0.10,0.0,0.12 | \
             dc | norm -1.0",
        ),
        "land_impact" => Some(
            "sfx land_impact dur=0.34 sr=48000 ch=2 | \
             layer sine gain=0.95 f=135->40 env=0.001,0.09,0.0,0.12 dist=2.2 | \
             layer noise:brown gain=0.78 lp=1100->180 env=0.001,0.08,0.0,0.12 | \
             layer noise:crackle gain=0.35 density=260 hp=1200 env=0.002,0.06,0.0,0.08 | \
             dc | norm -1.0",
        ),
        "wing_beat" => Some(
            "sfx wing_beat dur=0.46 sr=48000 ch=2 | \
             layer noise:brown gain=0.95 bp=140->380,1.1 lp=720 env=0.06,0.16,0.0,0.20 | \
             layer sine gain=0.58 f=95->48 env=0.05,0.14,0.0,0.18 | \
             dc | norm -1.0",
        ),
        "magic_charge" => Some(
            "sfx magic_charge dur=1.25 sr=48000 ch=2 | \
             layer saw gain=0.42 unison=5 detune=20 width=0.95 f=146.83 lp=240->2600,1.2 env=0.45,0.45,0.25,0.25 | \
             layer tri gain=0.38 unison=3 detune=14 width=0.9 f=220.0 lp=320->3200,1.1 env=0.48,0.42,0.20,0.25 | \
             layer noise:pink gain=0.46 width=1.0 bp=400->4200,1.8 rev=1 env=0.06,0.55,0.0,0.55 | \
             fx reverb 0.72,0.42,0.32 | dc | limiter -0.5 | norm -1.0",
        ),
        "lightning" => Some(
            "sfx lightning dur=0.95 sr=48000 ch=2 | \
             layer noise:crackle gain=1.0 density=520 hp=1200 env=0.002,0.18,0.05,0.45 dist=3.2 | \
             layer fm gain=0.72 f=920->140 fm=3.4,9.0,0.12 env=0.001,0.10,0.0,0.18 fold=2.4 | \
             layer noise:brown t0=0.02 gain=0.92 lp=1100->120 env=0.01,0.35,0.08,0.48 dist=2.0 | \
             fx reverb 0.70,0.45,0.28 | dc | limiter -0.5 | norm -1.0",
        ),
        "fireball_cast" => Some(
            "sfx fireball_cast dur=0.72 sr=48000 ch=2 | \
             layer noise:pink gain=0.95 bp=320->1850,1.2 lp=3600->450 env=0.015,0.24,0.05,0.35 dist=1.8 | \
             layer sine gain=0.82 f=190->46 env=0.004,0.16,0.0,0.22 dist=3.0 | \
             layer noise:crackle t0=0.04 gain=0.45 density=280 hp=1400 env=0.02,0.20,0.0,0.32 | \
             fx reverb 0.45,0.5,0.18 | dc | norm -1.0",
        ),
        "ice_shatter" => Some(
            "sfx ice_shatter dur=0.62 sr=48000 ch=2 | \
             layer modal gain=0.90 freqs=2420,3810,5420,7180,8920 decay=0.24 env=0.001,0.18,0.0,0.28 pan=-0.2 | \
             layer modal t0=0.035 gain=0.72 freqs=2940,4460,6310,8120 decay=0.20 env=0.001,0.14,0.0,0.22 pan=0.25 | \
             layer noise:crackle gain=0.55 density=460 hp=2600 env=0.002,0.14,0.0,0.24 | \
             fx reverb 0.48,0.25,0.24 | dc | norm -1.0",
        ),
        "portal_hum" => Some(
            "sfx portal_hum dur=1.60 sr=48000 ch=2 | \
             layer fm gain=0.72 f=92 fm=1.5,2.4,1.6 lfo=3.2,0.18,filter lp=950,2.2 env=0.18,0.5,0.7,0.35 | \
             layer saw gain=0.45 f=138.5 lp=680,1.8 lfo=4.5,0.22,amp env=0.20,0.4,0.65,0.35 pan=-0.3 | \
             layer sine gain=0.40 f=277 lfo=2.1,0.015,pitch env=0.22,0.4,0.6,0.35 pan=0.3 | \
             fx reverb 0.72,0.4,0.35 | dc | norm -1.5",
        ),
        "black_flash" => Some(
            "sfx black_flash dur=1.15 sr=48000 ch=2 | \
             layer noise:pink dur=0.18 gain=0.68 width=1.0 hp=300 lp=5400->700,1.2 rev=1 env=0.01,0.10,0.0,0.06 | \
             layer sine t0=0.21 dur=0.85 gain=1.0 f=120->30 env=0.002,0.26,0.0,0.48 dist=1.1 | \
             layer noise:brown t0=0.21 dur=0.88 gain=0.88 width=1.0 lp=1600->140 env=0.002,0.28,0.0,0.48 dist=0.8 | \
             layer saw t0=0.21 dur=0.75 gain=0.42 unison=5 detune=22 width=1.0 f=73.42 lp=1400->180,1.2 env=0.008,0.24,0.0,0.45 | \
             layer noise:crackle t0=0.22 dur=0.52 gain=0.36 width=1.0 density=240 hp=1400 lp=6400 env=0.004,0.18,0.0,0.28 | \
             fx comp -13,4,3,70,3 | fx reverb 0.68,0.45,0.26 | dc | limiter -0.5 | norm -1.0",
        ),
        "powerup" => Some(
            "sfx powerup dur=0.68 sr=48000 ch=2 | \
             layer tri gain=0.68 f=523.25 dur=0.18 env=0.004,0.08,0.2,0.08 | \
             layer tri t0=0.09 gain=0.72 f=659.25 dur=0.20 env=0.004,0.08,0.2,0.09 pan=-0.15 | \
             layer tri t0=0.18 gain=0.76 f=783.99 dur=0.24 env=0.004,0.09,0.2,0.10 pan=0.15 | \
             layer sine t0=0.27 gain=0.85 f=1046.5 dur=0.38 env=0.005,0.18,0.0,0.18 | \
             fx reverb 0.48,0.3,0.24 | dc | norm -1.0",
        ),
        "heal_chime" => Some(
            "sfx heal_chime dur=0.92 sr=48000 ch=2 | \
             layer sine gain=0.62 f=587.33 lfo=5.5,0.12,amp env=0.02,0.35,0.0,0.45 pan=-0.25 | \
             layer sine t0=0.06 gain=0.60 f=880.0 lfo=6.2,0.12,amp env=0.02,0.35,0.0,0.45 pan=0.25 | \
             layer modal t0=0.12 gain=0.45 freqs=1174.6,1760,2349.3 decay=0.42 env=0.01,0.32,0.0,0.42 | \
             fx reverb 0.65,0.32,0.34 | dc | norm -1.2",
        ),
        "ui_click" => Some(
            "sfx ui_click dur=0.065 sr=48000 ch=1 | \
             layer sine gain=0.88 f=1180->540 env=0.001,0.022,0.0,0.022 | \
             layer noise:white gain=0.28 hp=2600 env=0.0005,0.008,0.0,0.010 | \
             dc | norm -2.0",
        ),
        "ui_hover" => Some(
            "sfx ui_hover dur=0.045 sr=48000 ch=1 | \
             layer sine gain=0.75 f=860->1040 env=0.002,0.018,0.0,0.018 | \
             dc | norm -6.0",
        ),
        "ui_confirm" => Some(
            "sfx ui_confirm dur=0.24 sr=48000 ch=2 | \
             layer sine gain=0.72 f=660 dur=0.10 env=0.002,0.045,0.0,0.04 | \
             layer sine t0=0.065 gain=0.85 f=990 dur=0.16 env=0.002,0.075,0.0,0.07 | \
             fx reverb 0.25,0.4,0.12 | dc | norm -1.5",
        ),
        "ui_error" => Some(
            "sfx ui_error dur=0.26 sr=48000 ch=1 | \
             layer saw gain=0.78 f=185->142 lp=950,1.2 dur=0.11 env=0.002,0.06,0.1,0.04 dist=1.2 | \
             layer saw t0=0.11 gain=0.78 f=152->118 lp=880,1.2 dur=0.14 env=0.002,0.07,0.1,0.05 dist=1.4 | \
             dc | norm -2.0",
        ),
        "coin" => Some(
            "sfx coin dur=0.42 sr=48000 ch=2 | \
             layer sine gain=0.78 f=1318.5 dur=0.12 env=0.001,0.06,0.0,0.05 | \
             layer sine t0=0.065 gain=0.88 f=1975.5 dur=0.34 env=0.001,0.18,0.0,0.15 | \
             layer modal t0=0.065 gain=0.35 freqs=3951,5926 decay=0.16 env=0.001,0.12,0.0,0.14 | \
             fx reverb 0.30,0.3,0.14 | dc | norm -1.0",
        ),
        "loot_drop" => Some(
            "sfx loot_drop dur=0.78 sr=48000 ch=2 | \
             layer karplus gain=0.72 f=587.33 damp=0.22 dur=0.45 env=0.001,0.22,0.0,0.22 pan=-0.2 | \
             layer modal t0=0.08 gain=0.68 freqs=1174.6,1760,2637,3520 decay=0.36 env=0.002,0.25,0.0,0.34 pan=0.2 | \
             fx reverb 0.55,0.32,0.28 | dc | norm -1.0",
        ),
        "footstep" => Some(
            "sfx footstep dur=0.16 sr=48000 ch=1 | \
             layer sine gain=0.82 f=125->52 env=0.001,0.042,0.0,0.055 | \
             layer noise:brown gain=0.75 bp=520->220,1.1 env=0.001,0.045,0.0,0.065 | \
             layer noise:crackle gain=0.32 density=320 hp=1400 env=0.001,0.03,0.0,0.04 | \
             dc | norm -2.0",
        ),
        "espresso_steam" => Some(
            "sfx espresso_steam dur=0.65 sr=48000 ch=2 | \
             layer noise:white gain=0.85 hp=1800 lp=7200->4200,1.4 env=0.06,0.25,0.25,0.24 | \
             layer noise:pink gain=0.55 bp=1100,1.8 env=0.05,0.22,0.2,0.22 | \
             dc | norm -2.5",
        ),
        "sip_bite" => Some(
            "sfx sip_bite dur=0.18 sr=48000 ch=1 | \
             layer noise:crackle gain=0.92 density=480 bp=1800,1.3 env=0.002,0.06,0.0,0.07 | \
             layer sine gain=0.45 f=380->160 env=0.002,0.03,0.0,0.04 | \
             dc | norm -2.0",
        ),
        "retro_jump" => Some(
            "sfx retro_jump dur=0.24 sr=48000 ch=1 | \
             layer sq gain=0.85 f=240->760 curve=lin crush=6,4 env=0.002,0.12,0.1,0.08 | \
             dc | norm -2.0",
        ),
        "retro_hit" => Some(
            "sfx retro_hit dur=0.26 sr=48000 ch=1 | \
             layer noise:white gain=0.85 lp=2800->420 crush=5,6 env=0.001,0.10,0.0,0.12 | \
             layer sq gain=0.65 f=190->58 crush=5,4 env=0.001,0.08,0.0,0.10 | \
             dc | norm -2.0",
        ),
        "ocean_waves" | "amb_ocean_waves" => Some(
            "sfx ocean_waves dur=16.0 sr=48000 ch=2 | \
             layer noise:brown gain=0.82 width=0.92 lp=360,0.9 lfo=0.125,0.62,amp env=0.05,0.2,1.0,0.05 | \
             layer noise:pink gain=0.58 width=1.0 bp=780,0.85 lfo=0.1875,0.68,filter env=0.05,0.2,1.0,0.05 | \
             layer noise:white gain=0.22 width=0.95 hp=2200 lp=6200 lfo=0.125,0.75,amp env=0.05,0.2,1.0,0.05 | \
             fx spectral 38,9500,-1.5 | fx loop 2.2 | dc | limiter -0.5 | norm -1.8",
        ),
        "coastal_breeze" | "amb_coastal_breeze" => Some(
            "sfx coastal_breeze dur=16.0 sr=48000 ch=2 | \
             layer noise:pink gain=0.72 width=0.96 bp=520,1.6 lfo=0.125,0.52,filter env=0.05,0.2,1.0,0.05 | \
             layer noise:pink gain=0.45 width=1.0 bp=1180,2.2 lfo=0.1875,0.48,filter pan=0.25 env=0.05,0.2,1.0,0.05 | \
             layer noise:brown gain=0.35 width=0.80 lp=240,0.8 lfo=0.0625,0.35,amp env=0.05,0.2,1.0,0.05 | \
             fx spectral 65,7200,-2.0 | fx loop 2.0 | dc | limiter -0.5 | norm -2.2",
        ),
        "rain" | "amb_rain" => Some(
            "sfx rain dur=16.0 sr=48000 ch=2 | \
             layer noise:pink gain=0.68 width=0.95 hp=320 lp=7600,0.85 lfo=0.125,0.18,amp env=0.05,0.2,1.0,0.05 | \
             layer noise:crackle gain=0.44 width=1.0 density=340 bp=2600,1.2 env=0.05,0.2,1.0,0.05 | \
             layer noise:brown gain=0.32 width=0.75 lp=380,0.8 env=0.05,0.2,1.0,0.05 | \
             fx spectral 90,11000,-1.0 | fx loop 1.8 | dc | limiter -0.5 | norm -2.0",
        ),
        "forest_wind" | "amb_forest_wind" => Some(
            "sfx forest_wind dur=16.0 sr=48000 ch=2 | \
             layer noise:pink gain=0.64 width=0.98 bp=920,1.4 lfo=0.125,0.58,filter env=0.05,0.2,1.0,0.05 | \
             layer noise:white gain=0.28 width=1.0 bp=3100,1.8 lfo=0.1875,0.55,amp env=0.05,0.2,1.0,0.05 | \
             layer noise:brown gain=0.42 width=0.82 lp=260,0.9 lfo=0.0625,0.45,amp env=0.05,0.2,1.0,0.05 | \
             fx spectral 55,8200,-1.8 | fx loop 2.0 | dc | limiter -0.5 | norm -2.2",
        ),
        "bird_call" | "seagull_call" | "sfx_seagull_call" => Some(
            "sfx bird_call dur=1.45 sr=48000 ch=2 | \
             layer tri t0=0.02 dur=0.52 gain=0.85 f=1480->2380@0.28->1720@0.75->1180 lfo=18,0.035,pitch bp=1950,1.8 env=0.035,0.16,0.45,0.18 | \
             layer sine t0=0.02 dur=0.50 gain=0.38 f=2960->4760@0.28->3440@0.75->2360 lfo=18,0.035,pitch bp=3600,2.2 env=0.04,0.14,0.35,0.16 | \
             layer tri t0=0.62 dur=0.58 gain=0.78 f=1620->2520@0.24->1840@0.72->1120 lfo=16,0.04,pitch bp=2050,1.7 pan=0.18 env=0.035,0.18,0.42,0.20 | \
             layer noise:pink t0=0.02 dur=0.48 gain=0.16 bp=2200,2.6 env=0.03,0.12,0.25,0.15 | \
             fx reverb 0.62,0.46,0.32 | dc | limiter -0.5 | norm -1.2",
        ),
        "mechanical_ratchet" | "reel_drag" | "ratchet" => Some(
            "sfx mechanical_ratchet dur=1.20 sr=48000 ch=2 | \
             layer ratchet gain=0.92 width=0.55 f=2450->2180 density=24 decay=0.008 damp=0.30 lfo=2.2,0.35,pitch hp=750 lp=7800 env=0.01,0.15,0.85,0.08 | \
             layer modal gain=0.22 width=0.45 freqs=1420,2890,4620 decay=0.035 env=0.005,0.08,0.15,0.06 | \
             dc | limiter -0.5 | norm -1.2",
        ),
        _ => None,
    }
}
