use super::{VfxLayer, VfxStack};

// Built-in AAA VFX Layered Templates (textura sobre textura + intervalos + distortion + dissolve)
pub fn vfx_template_stack(template: &str, id: &str) -> VfxStack {
    let mut s = VfxStack::new(id);
    match template.to_lowercase().as_str() {
        "slash" | "sword" => {
            s.duration = 1.6;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("warp_flow", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.0, 2.0];
            l0.pan = [1.4, 0.2];
            l0.opacity = 0.65;
            let mut l1 = VfxLayer::default_for("blade_arc", "slash");
            l1.c1 = "#0055ff".into();
            l1.c2 = "#aaf8ff".into();
            l1.c3 = Some("#ffffff".into());
            l1.pan = [1.2, 0.0];
            l1.dur = 1.6;
            l1.interval = 1.6;
            l1.fade_in = 0.05;
            l1.fade_out = 0.18;
            l1.erode = 0.56;
            l1.edge_glow = 1.8;
            l1.intensity = 3.2;
            let mut l2 = VfxLayer::default_for("energy_veins", "ridged");
            l2.c1 = "#4400ff".into();
            l2.c2 = "#ffffff".into();
            l2.scale = [5.0, 2.5];
            l2.pan = [2.0, 0.0];
            l2.dur = 1.6;
            l2.interval = 1.6;
            l2.fade_in = 0.06;
            l2.fade_out = 0.20;
            l2.erode = 0.52;
            l2.edge_glow = 1.1;
            l2.intensity = 2.4;
            l2.opacity = 0.80;
            let mut l3 = VfxLayer::default_for("ember_sparks", "sparks");
            l3.c1 = "#00e0ff".into();
            l3.c2 = "#ffffff".into();
            l3.pan = [1.8, -0.5];
            l3.start = 0.0;
            l3.dur = 1.6;
            l3.interval = 1.6;
            l3.fade_in = 0.06;
            l3.fade_out = 0.18;
            l3.intensity = 3.2;
            let mut l4 = VfxLayer::default_for("radial_cut", "radial");
            l4.blend = "mul".into();
            l4.opacity = 1.0;
            s.layers = vec![l0, l1, l2, l3, l4];
        }
        "portal" | "arcane" => {
            s.duration = 3.0;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("warp_vortex", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.5, 3.5];
            l0.rot = 40.0;
            l0.opacity = 0.8;
            let mut l1 = VfxLayer::default_for("spiral_core", "swirl");
            l1.c1 = "#5500ee".into();
            l1.c2 = "#00f0ff".into();
            l1.scale = [4.0, 2.0];
            l1.rot = 55.0;
            l1.intensity = 2.6;
            let mut l2 = VfxLayer::default_for("fluid_wisps", "fbm");
            l2.c1 = "#220099".into();
            l2.c2 = "#88ffff".into();
            l2.polar = true;
            l2.warp = 0.65;
            l2.scale = [4.0, 2.5];
            l2.pan = [0.25, -0.6];
            l2.intensity = 2.1;
            l2.opacity = 0.75;
            let mut l3 = VfxLayer::default_for("pulse_ring", "ring");
            l3.c1 = "#aa44ff".into();
            l3.c2 = "#ffffff".into();
            l3.dur = 1.3;
            l3.interval = 1.5;
            l3.intensity = 3.2;
            let mut l4 = VfxLayer::default_for("radial_mask", "radial");
            l4.blend = "mul".into();
            l4.opacity = 0.95;
            s.layers = vec![l0, l1, l2, l3, l4];
        }
        "shockwave" | "impact" => {
            // Clean hollow-center anime shockwave rings (ZERO Voronoi grid, 16/16 active frames!)
            s.duration = 1.6;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("ring_primary", "ring");
            l1.c1 = "#ff4400".into();
            l1.c2 = "#fff2aa".into();
            l1.c3 = Some("#ffffff".into());
            l1.warp = 0.22;
            l1.dur = 1.6;
            l1.interval = 1.6;
            l1.fade_in = 0.04;
            l1.fade_out = 0.16;
            l1.intensity = 3.4;
            let mut l2 = VfxLayer::default_for("ring_echo", "ring");
            l2.c1 = "#ff1155".into();
            l2.c2 = "#ffaa44".into();
            l2.warp = 0.12;
            l2.seed = 17;
            l2.start = 0.0;
            l2.dur = 1.6;
            l2.interval = 1.6;
            l2.fade_in = 0.08;
            l2.fade_out = 0.12;
            l2.intensity = 2.2;
            l2.opacity = 0.72;
            let mut l3 = VfxLayer::default_for("cracks", "sparks");
            l3.c1 = "#ff8822".into();
            l3.c2 = "#ffffff".into();
            l3.scale = [6.0, 6.0];
            l3.pan = [0.0, -1.2];
            l3.dur = 1.6;
            l3.interval = 1.6;
            l3.fade_in = 0.05;
            l3.fade_out = 0.18;
            l3.intensity = 2.6;
            l3.opacity = 0.65;
            s.layers = vec![l1, l2, l3];
        }
        "lightning" | "plasma" => {
            // Razor-sharp branched anime lightning (16/16 active frames, zero fat blurry vertical bands!)
            s.duration = 1.6;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("bolt_main", "bolt");
            l1.c1 = "#2266ff".into();
            l1.c2 = "#aaf8ff".into();
            l1.c3 = Some("#ffffff".into());
            l1.scale = [3.5, 2.5];
            l1.dur = 0.0;
            l1.interval = 0.0;
            l1.fade_in = 0.0;
            l1.fade_out = 0.0;
            l1.intensity = 3.8;
            let mut l2 = VfxLayer::default_for("bolt_secondary", "bolt");
            l2.c1 = "#8833ff".into();
            l2.c2 = "#88ffff".into();
            l2.c3 = Some("#ffffff".into());
            l2.scale = [4.5, 3.0];
            l2.seed = 9;
            l2.rot = 24.0;
            l2.dur = 0.0;
            l2.interval = 0.0;
            l2.fade_in = 0.0;
            l2.fade_out = 0.0;
            l2.intensity = 2.8;
            l2.opacity = 0.78;
            let mut l3 = VfxLayer::default_for("sparks", "sparks");
            l3.c1 = "#44ccff".into();
            l3.c2 = "#ffffff".into();
            l3.pan = [0.3, -1.5];
            l3.dur = 0.0;
            l3.interval = 0.0;
            l3.intensity = 2.6;
            l3.opacity = 0.55;
            s.layers = vec![l1, l2, l3];
        }
        "poison" | "toxic" => {
            s.duration = 2.4;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("acid_warp", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.5, 3.5]; l0.pan = [0.18, -0.65]; l0.opacity = 0.8;
            let mut l1 = VfxLayer::default_for("toxic_plume", "flames");
            l1.c1 = "#1a5500".into(); l1.c2 = "#77ff22".into();
            l1.warp = 0.55; l1.scale = [3.2, 3.0]; l1.pan = [0.1, -0.8]; l1.erode = 0.32; l1.edge_glow = 0.7; l1.intensity = 1.9;
            let mut l2 = VfxLayer::default_for("venom_mist", "fbm");
            l2.c1 = "#330066".into(); l2.c2 = "#44ee66".into();
            l2.scale = [2.8, 2.5]; l2.pan = [-0.2, -0.6]; l2.intensity = 1.5; l2.opacity = 0.7;
            let mut l3 = VfxLayer::default_for("acid_ring", "ring");
            l3.c1 = "#22aa00".into(); l3.c2 = "#ccff55".into();
            l3.dur = 1.1; l3.interval = 1.2; l3.intensity = 1.8;
            let mut l4 = VfxLayer::default_for("radial_cut", "radial");
            l4.blend = "mul".into(); l4.opacity = 1.0;
            s.layers = vec![l0, l1, l2, l3, l4];
        }
        "blackhole" | "void" => {
            s.duration = 3.0;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("grav_warp", "fbm");
            l0.blend = "distort".into();
            l0.scale = [4.0, 4.0]; l0.rot = -60.0; l0.opacity = 0.9;
            let mut l1 = VfxLayer::default_for("accretion", "swirl");
            l1.c1 = "#3b0099".into(); l1.c2 = "#ff66ff".into();
            l1.scale = [5.0, 2.5]; l1.rot = 85.0; l1.intensity = 2.2;
            let mut l2 = VfxLayer::default_for("void_ring", "ring");
            l2.c1 = "#8800ff".into(); l2.c2 = "#ffffff".into();
            l2.dur = 1.4; l2.interval = 1.5; l2.intensity = 2.6;
            let mut l3 = VfxLayer::default_for("void_mask", "radial");
            l3.blend = "mul".into(); l3.opacity = 1.0;
            s.layers = vec![l0, l1, l2, l3];
        }
        "aura" | "shield" => {
            s.duration = 3.0;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("hex_grid", "rune");
            l1.c1 = "#0088ff".into();
            l1.c2 = "#88ffff".into();
            l1.scale = [1.0, 1.0];
            l1.rot = 28.0;
            l1.intensity = 2.4;
            let mut l2 = VfxLayer::default_for("energy_flow", "caustic");
            l2.c1 = "#0033cc".into();
            l2.c2 = "#00ffdd".into();
            l2.scale = [4.0, 4.0];
            l2.pan = [0.25, -0.75];
            l2.intensity = 1.9;
            l2.opacity = 0.65;
            let mut l3 = VfxLayer::default_for("pulse", "ring");
            l3.c1 = "#00ccff".into();
            l3.c2 = "#ffffff".into();
            l3.dur = 1.4;
            l3.interval = 1.5;
            l3.intensity = 2.8;
            s.layers = vec![l1, l2, l3];
        }
        "beam" | "laser" => {
            s.duration = 1.8;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("beam_warp", "fbm");
            l0.blend = "distort".into();
            l0.tile = true; l0.scale = [4.0, 2.0]; l0.pan = [0.0, -2.4]; l0.opacity = 0.65;
            let mut l1 = VfxLayer::default_for("beam_core", "plasma");
            l1.c1 = "#0044ff".into(); l1.c2 = "#38e8ff".into(); l1.c3 = Some("#ffffff".into());
            l1.tile = true; l1.scale = [4.0, 2.5]; l1.pan = [0.0, -3.2]; l1.intensity = 3.2;
            let mut l2 = VfxLayer::default_for("beam_bolts", "ridged");
            l2.c1 = "#6622ff".into(); l2.c2 = "#ccffff".into();
            l2.tile = true; l2.scale = [6.0, 3.0]; l2.pan = [0.3, -4.5]; l2.intensity = 2.8; l2.opacity = 0.85;
            s.layers = vec![l0, l1, l2];
        }
        "holy" | "holy_aura" => {
            s.duration = 2.6;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("holy_rune", "rune");
            l1.c1 = "#ff9900".into(); l1.c2 = "#fff2aa".into(); l1.c3 = Some("#ffffff".into());
            l1.rot = 22.0; l1.intensity = 2.6;
            let mut l2 = VfxLayer::default_for("holy_rays", "starburst");
            l2.c1 = "#ffaa22".into(); l2.c2 = "#ffffff".into(); l2.scale = [10.0, 1.0]; l2.intensity = 2.2; l2.opacity = 0.72;
            let mut l3 = VfxLayer::default_for("holy_ring", "ring");
            l3.c1 = "#ffcc44".into(); l3.c2 = "#ffffff".into(); l3.dur = 1.3; l3.interval = 1.3; l3.intensity = 2.9;
            s.layers = vec![l1, l2, l3];
        }
        "ice" | "ice_shatter" | "frost" => {
            s.duration = 2.0;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("frost_cracks", "cracks");
            l1.c1 = "#0055cc".into(); l1.c2 = "#77eeff".into(); l1.c3 = Some("#ffffff".into());
            l1.scale = [5.0, 5.0]; l1.erode = 0.45; l1.edge_glow = 1.4; l1.intensity = 2.6;
            let mut l2 = VfxLayer::default_for("frost_burst", "starburst");
            l2.c1 = "#22aaff".into(); l2.c2 = "#e8ffff".into(); l2.scale = [8.0, 1.0]; l2.dur = 1.2; l2.interval = 2.0; l2.intensity = 2.8;
            let mut l3 = VfxLayer::default_for("frost_mask", "radial");
            l3.blend = "mul".into(); l3.opacity = 1.0;
            s.layers = vec![l1, l2, l3];
        }
        "anime_tendrils" | "cursed_tendrils" | "tendrils" => {
            s.duration = 1.8;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("cursed_warp", "fbm");
            l0.blend = "distort".into(); l0.tile = true; l0.scale = [3.6, 3.6]; l0.pan = [0.45, -1.4]; l0.opacity = 0.85;
            let mut l1 = VfxLayer::default_for("void_tendrils", "plasma");
            l1.c1 = "#2a0066".into(); l1.c2 = "#9d2bff".into(); l1.c3 = Some("#d8b4ff".into());
            l1.warp = 1.25; l1.scale = [4.5, 2.4]; l1.pan = [0.6, -1.8]; l1.erode = 0.65; l1.edge_glow = 1.35; l1.intensity = 2.9;
            l1.dur = 1.8; l1.fade_in = 0.05; l1.fade_out = 0.25;
            let mut l2 = VfxLayer::default_for("cyan_wisps", "lightning");
            l2.c1 = "#5500ff".into(); l2.c2 = "#66f7ff".into(); l2.c3 = Some("#ffffff".into());
            l2.scale = [5.0, 2.5]; l2.pan = [-0.5, -2.1]; l2.seed = 31; l2.intensity = 2.6;
            l2.dur = 1.8; l2.fade_in = 0.08; l2.fade_out = 0.28;
            let mut l3 = VfxLayer::default_for("soft_mask", "radial");
            l3.blend = "mul".into(); l3.opacity = 0.92;
            s.layers = vec![l0, l1, l2, l3];
        }
        "spatial_tear" | "limitless_tear" | "dimension_tear" => {
            s.duration = 1.6;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("rift_distort", "fbm");
            l0.blend = "distort".into(); l0.scale = [5.0, 2.0]; l0.pan = [1.2, 0.0]; l0.opacity = 0.9;
            let mut l1 = VfxLayer::default_for("space_cracks", "cracks");
            l1.c1 = "#2d007a".into(); l1.c2 = "#00e1ff".into(); l1.c3 = Some("#ffffff".into());
            l1.scale = [4.2, 2.2]; l1.warp = 0.8; l1.erode = 0.58; l1.edge_glow = 1.85; l1.intensity = 3.2;
            l1.dur = 1.6; l1.fade_in = 0.04; l1.fade_out = 0.25;
            let mut l2 = VfxLayer::default_for("rift_slash", "arc");
            l2.c1 = "#7700ff".into(); l2.c2 = "#88ffff".into(); l2.c3 = Some("#ffffff".into());
            l2.intensity = 3.4; l2.dur = 1.2; l2.interval = 1.6;
            let mut l3 = VfxLayer::default_for("rift_mask", "radial");
            l3.blend = "mul".into(); l3.opacity = 0.95;
            s.layers = vec![l0, l1, l2, l3];
        }
        "black_flash" | "kokusen" => {
            s.duration = 1.4;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("crimson_bolts", "lightning");
            l1.c1 = "#aa0014".into(); l1.c2 = "#ff1830".into(); l1.c3 = Some("#ffffff".into());
            l1.scale = [6.5, 3.0]; l1.warp = 1.15; l1.pan = [0.0, -2.4]; l1.erode = 0.52; l1.edge_glow = 1.9; l1.intensity = 3.6;
            l1.dur = 1.4; l1.fade_in = 0.03; l1.fade_out = 0.25;
            let mut l2 = VfxLayer::default_for("impact_ring", "ring");
            l2.c1 = "#cc0018".into(); l2.c2 = "#ff4455".into(); l2.c3 = Some("#ffffff".into());
            l2.dur = 0.95; l2.interval = 1.4; l2.intensity = 3.4;
            let mut l3 = VfxLayer::default_for("void_sparks", "sparks");
            l3.c1 = "#ff0022".into(); l3.c2 = "#ff99aa".into(); l3.scale = [7.0, 1.0]; l3.dur = 1.1; l3.interval = 1.4; l3.intensity = 3.0;
            let mut l4 = VfxLayer::default_for("flash_mask", "radial");
            l4.blend = "mul".into(); l4.opacity = 0.95;
            s.layers = vec![l1, l2, l3, l4];
        }
        "anime_ribbon" | "energy_ribbon" => {
            s.duration = 1.6;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("rib_warp", "fbm");
            l0.blend = "distort".into(); l0.tile = true; l0.scale = [3.0, 2.0]; l0.pan = [1.8, 0.0]; l0.opacity = 0.7;
            let mut l1 = VfxLayer::default_for("rib_wisps", "wisps");
            l1.c1 = "#c80028".into(); l1.c2 = "#ff2e55".into(); l1.c3 = Some("#ffd0d8".into());
            l1.tile = true; l1.scale = [4.0, 1.8]; l1.pan = [2.4, 0.0]; l1.curl = 0.65; l1.cel = 3; l1.erode = 0.28; l1.edge_glow = 0.75; l1.intensity = 1.65;
            let mut l2 = VfxLayer::default_for("rib_veins", "ridged");
            l2.c1 = "#ff1840".into(); l2.c2 = "#ffaa88".into();
            l2.tile = true; l2.scale = [6.0, 2.2]; l2.pan = [3.2, 0.0]; l2.seed = 19; l2.cel = 2; l2.intensity = 1.35; l2.opacity = 0.65;
            s.layers = vec![l0, l1, l2];
        }
        "anime_ring" | "sakuga_ring" => {
            s.duration = 1.4;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("ring_edge", "ring");
            l1.c1 = "#cc0028".into(); l1.c2 = "#ff4466".into(); l1.c3 = Some("#ffe4cc".into());
            l1.warp = 0.25; l1.curl = 0.35; l1.cel = 3; l1.intensity = 1.95;
            let mut l2 = VfxLayer::default_for("ring_sparks", "sparks");
            l2.c1 = "#ff2255".into(); l2.c2 = "#ffbb99".into();
            l2.scale = [6.0, 6.0]; l2.pan = [0.0, -1.4]; l2.intensity = 1.6; l2.opacity = 0.62;
            s.layers = vec![l1, l2];
        }
        "anime_bolt" | "sakuga_bolt" => {
            s.duration = 1.4;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("bolt_core", "bolt");
            l1.c1 = "#1144ff".into(); l1.c2 = "#44ccff".into(); l1.c3 = Some("#ffffff".into());
            l1.cel = 2; l1.intensity = 2.4;
            let mut l2 = VfxLayer::default_for("bolt_arc", "bolt");
            l2.c1 = "#7711ff".into(); l2.c2 = "#88ddff".into();
            l2.seed = 17; l2.rot = 18.0; l2.cel = 2; l2.intensity = 1.7; l2.opacity = 0.68;
            s.layers = vec![l1, l2];
        }
        "anime_slash" | "sakuga_slash" => {
            s.duration = 1.4;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("slash_warp", "fbm");
            l0.blend = "distort".into(); l0.scale = [3.0, 2.0]; l0.pan = [1.6, 0.0]; l0.opacity = 0.65;
            let mut l1 = VfxLayer::default_for("slash_blade", "crescent");
            l1.c1 = "#0044dd".into(); l1.c2 = "#22d8ff".into(); l1.c3 = Some("#e8ffff".into());
            l1.pan = [1.8, 0.0]; l1.curl = 0.45; l1.cel = 3; l1.erode = 0.35; l1.edge_glow = 0.85; l1.intensity = 1.85;
            let mut l2 = VfxLayer::default_for("slash_wisps", "wisps");
            l2.c1 = "#0033cc".into(); l2.c2 = "#66eeff".into();
            l2.scale = [5.0, 2.0]; l2.pan = [2.6, 0.0]; l2.seed = 23; l2.intensity = 1.4; l2.opacity = 0.62;
            s.layers = vec![l0, l1, l2];
        }
        "anime_dome" | "domain_shell" => {
            s.duration = 2.2;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("dome_warp", "fbm");
            l0.blend = "distort".into(); l0.tile = true; l0.scale = [4.0, 3.0]; l0.pan = [0.4, -0.5]; l0.opacity = 0.7;
            let mut l1 = VfxLayer::default_for("dome_cracks", "cracks");
            l1.c1 = "#4411cc".into(); l1.c2 = "#00e5ff".into(); l1.c3 = Some("#ffffff".into());
            l1.tile = true; l1.scale = [6.0, 4.0]; l1.pan = [0.2, -0.35]; l1.cel = 3; l1.intensity = 2.6;
            let mut l2 = VfxLayer::default_for("dome_plasma", "plasma");
            l2.c1 = "#1c0844".into(); l2.c2 = "#6a2cff".into();
            l2.tile = true; l2.scale = [4.0, 3.0]; l2.pan = [-0.3, -0.45]; l2.curl = 0.5; l2.intensity = 1.8; l2.opacity = 0.65;
            s.layers = vec![l0, l1, l2];
        }
        "anime_smoke" | "sakuga_smoke" | "ink_smoke" => {
            s.duration = 2.0;
            s.blend = "alpha".into();
            let mut l1 = VfxLayer::default_for("smoke_body", "smoke");
            l1.c1 = "#100c18".into(); l1.c2 = "#4e4466".into();
            l1.curl = 0.85; l1.rim = 1.25; l1.cel = 3; l1.contrast = 1.35; l1.pan = [0.2, -0.75]; l1.intensity = 1.2;
            let mut l2 = VfxLayer::default_for("smoke_ink", "ink");
            l2.c1 = "#08060c".into(); l2.c2 = "#261a38".into();
            l2.scale = [4.5, 4.5]; l2.pan = [-0.25, -0.9]; l2.opacity = 0.62; l2.seed = 17;
            s.layers = vec![l1, l2];
        }
        "ground_slam" | "crater" => {
            s.duration = 1.8;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("molten_cracks", "cracks");
            l1.c1 = "#991100".into(); l1.c2 = "#ff6600".into(); l1.c3 = Some("#ffee99".into());
            l1.blackbody = true; l1.scale = [6.0, 6.0]; l1.erode = 0.55; l1.edge_glow = 1.6; l1.intensity = 2.8;
            let mut l2 = VfxLayer::default_for("slam_ring", "ring");
            l2.c1 = "#ff4400".into(); l2.c2 = "#fff0aa".into(); l2.dur = 1.1; l2.interval = 1.8; l2.intensity = 3.2;
            let mut l3 = VfxLayer::default_for("slam_mask", "radial");
            l3.blend = "mul".into(); l3.opacity = 1.0;
            s.layers = vec![l1, l2, l3];
        }
        _ => {
            // "fireball" | "fire" — turbulent animated curl-fluid flames with organic erosion,
            // dynamic billowing tongues filling 60-75% of cell in frames 0..11 and dissolving cleanly to 0 in frames 12..15.
            s.duration = 2.0;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("heat_distort", "fbm");
            l0.blend = "distort".into();
            l0.tile = true;
            l0.scale = [3.2, 3.0];
            l0.pan = [0.28, -1.65];
            l0.opacity = 0.92;
            let mut l1 = VfxLayer::default_for("base_fire", "flames");
            l1.blend = "add".into();
            l1.c1 = "#ff3b00".into();
            l1.c2 = "#ffdd44".into();
            l1.c3 = Some("#ffffff".into());
            l1.blackbody = true;
            l1.tile = true;
            l1.warp = 0.95;
            l1.scale = [2.8, 2.2];
            l1.pan = [0.24, -1.75];
            l1.dur = 2.0;
            l1.fade_in = 0.04;
            l1.fade_out = 0.28;
            l1.erode = 0.80;
            l1.edge_glow = 0.90;
            l1.intensity = 2.40;
            let mut l2 = VfxLayer::default_for("turbulent_core", "plasma");
            l2.blend = "add".into();
            l2.c1 = "#ff5500".into();
            l2.c2 = "#ffee88".into();
            l2.c3 = Some("#ffffff".into());
            l2.blackbody = true;
            l2.warp = 0.90;
            l2.scale = [2.8, 2.6];
            l2.pan = [-0.32, -1.90];
            l2.seed = 13;
            l2.dur = 2.0;
            l2.fade_in = 0.05;
            l2.fade_out = 0.28;
            l2.erode = 0.85;
            l2.edge_glow = 0.75;
            l2.intensity = 1.95;
            l2.opacity = 0.82;
            let mut l3 = VfxLayer::default_for("flame_tongues", "flames");
            l3.blend = "add".into();
            l3.c1 = "#ff4400".into();
            l3.c2 = "#ffffff".into();
            l3.seed = 29;
            l3.warp = 1.05;
            l3.scale = [3.6, 3.0];
            l3.pan = [0.38, -2.20];
            l3.dur = 2.0;
            l3.fade_in = 0.05;
            l3.fade_out = 0.30;
            l3.erode = 0.82;
            l3.edge_glow = 0.95;
            l3.intensity = 2.35;
            l3.opacity = 0.85;
            let mut l4 = VfxLayer::default_for("soft_mask", "radial");
            l4.blend = "mul".into();
            l4.opacity = 0.88;
            s.layers = vec![l0, l1, l2, l3, l4];
        }
    }
    s
}
