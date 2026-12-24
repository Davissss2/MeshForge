// AI Ergonomics: Exact DSL Command & Parameter Validator with Semantic & Levenshtein Suggestions.
// Eliminates blind syntax-guessing turns (e.g. "unknown param 'radius' in 'vfx_ring'; use 'expand_from'/'expand_to'").

fn levenshtein(a: &str, b: &str) -> usize {
    let ab: Vec<char> = a.chars().collect();
    let bb: Vec<char> = b.chars().collect();
    let (m, n) = (ab.len(), bb.len());
    if m == 0 { return n; }
    if n == 0 { return m; }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = usize::from(ab[i - 1] != bb[j - 1]);
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

fn closest_match<'a>(needle: &str, candidates: &[&'a str], max_dist: usize) -> Option<&'a str> {
    let low = needle.to_ascii_lowercase();
    let mut best: Option<(&'a str, usize)> = None;
    for &c in candidates {
        let d = levenshtein(&low, &c.to_ascii_lowercase());
        if d <= max_dist && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((c, d));
        }
    }
    best.map(|(c, _)| c)
}

const KNOWN_COMMANDS: &[&str] = &[
    "box", "rbox", "sphere", "ico", "cyl", "cone", "torus", "capsule", "plane", "floor", "wedge",
    "loft", "loft_hull", "boat_hull", "lathe", "tube", "tube_path", "truss_beam", "extrude", "sdf", "building", "roof", "stairs_kit", "wall_kit", "bridge",
    "cliff", "rock", "tree", "tree_stylized", "bush_cluster", "stylized_rock", "flower_patch", "foliage", "foliage_cluster", "bush", "grass_patch", "bamboo_cluster", "vines", "lilypad",
    "building_kit", "pitched_roof", "framed_window", "awning_canopy", "arched_bridge", "cobble_curb", "fence_segment",
    "road_spline", "wall_spline", "fence_spline", "scatter", "scatter_path", "save_asset", "use_asset",
    "mat", "mod", "uv", "pos", "rot", "scale", "parent", "group", "clone", "del", "clear", "env", "light", "fog", "post", "cam", "cam_def", "cam_path",
    "import_mesh", "import_glb", "import", "import_bvh", "import_poses",
    "rig", "ref_rig", "ref_tool", "bind", "kf", "key", "clip", "clip_blend", "nla", "anim_preset", "anim_edit", "seq", "act", "pose_key", "hitstop",
    "ik_track", "ik_foot", "ik_hand", "foot_lock", "foot_plant", "spring_bone", "look_at", "space_switch", "driver", "lipsync", "motion_trail",
    "vfx", "fx", "vfx_orb", "vfx_ring", "vfx_beam", "vfx_ribbon", "vfx_burst", "vfx_lightning",
    "vfx_slash_arc", "vfx_mesh_slash", "vfx_crescent", "vfx_dome", "vfx_tornado", "vfx_vortex_cone",
    "vfx_pillar", "vfx_crater", "vfx_ground_debris", "vfx_debris", "vfx_ground_crack", "vfx_mesh", "vfx_afterimage",
    "csg", "fracture", "sim_rigid", "sim_cloth", "outline_hull", "normals", "socket", "decal", "units", "time", "timeline", "preset", "load", "save",
];

/// Suggest exact closest command when an unknown command is encountered.
pub fn suggest_unknown_command(cmd: &str) -> String {
    if let Some(best) = closest_match(cmd, KNOWN_COMMANDS, 3) {
        format!("unknown command '{}'; did you mean '{}'?", cmd, best)
    } else {
        format!("unknown command '{}'", cmd)
    }
}

struct CmdParamSpec {
    cmd: &'static str,
    valid: &'static [&'static str],
    hints: &'static [(&'static str, &'static str)],
}

const COMMON_OBJ_PARAMS: &[&str] = &[
    "m", "mat", "material", "c", "color", "e", "emissive", "ei", "o", "opacity", "blend",
    "r", "rot", "s", "scale", "p", "parent", "rig_attach", "attach", "tex", "mod",
    "t0", "t1", "dur", "life", "fade_in", "fade_out", "erode", "alpha_cut", "dissolve", "bloom",
];

const PARAM_SPECS: &[CmdParamSpec] = &[
    CmdParamSpec {
        cmd: "vfx_ring",
        valid: &["expand_from", "expand_to", "thick", "w", "width", "seg", "segs", "speed", "tilt", "spin", "uv_scroll", "tex_speed"],
        hints: &[
            ("radius", "'expand_from'/'expand_to'"),
            ("rad", "'expand_from'/'expand_to'"),
            ("size", "'expand_from'/'expand_to'"),
            ("r0", "'expand_from'"),
            ("r1", "'expand_to'"),
            ("thickness", "'thick'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_orb",
        valid: &["r", "rad", "radius", "halo", "pulse", "seg", "segs", "core", "rim"],
        hints: &[
            ("size", "'r'"),
            ("glow", "'halo'/'ei'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_beam",
        valid: &["a0", "a1", "from", "to", "w0", "w1", "w", "width", "len", "length", "tex_speed", "uv_scroll", "seg", "segs", "pulse", "core"],
        hints: &[
            ("start", "'a0'"),
            ("end", "'a1'"),
            ("radius", "'w0'/'w1'"),
            ("speed", "'tex_speed'/'uv_scroll'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_ribbon",
        valid: &["r", "rad", "radius", "w0", "w1", "w", "width", "taper", "orbit_speed", "orbit", "turns", "speed", "h", "height", "r_curve", "phase", "seg", "segs", "uv_scroll", "tex_speed"],
        hints: &[
            ("size", "'r'/'w0'"),
            ("twist", "'turns'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_burst",
        valid: &["count", "n", "speed", "spd", "spread", "size", "gravity", "g", "drag", "seed", "velocity_parallel", "stretch", "r"],
        hints: &[
            ("amount", "'count'"),
            ("particles", "'count'"),
            ("vel", "'speed'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_slash_arc",
        valid: &["r", "rad", "radius", "w", "width", "arc", "angle", "thick", "h", "ink", "uv_scroll", "tex_speed", "scroll", "seg", "segs"],
        hints: &[
            ("size", "'r'/'w'"),
            ("thickness", "'thick'"),
            ("outline", "'ink'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_crescent",
        valid: &["r", "rad", "radius", "w", "width", "arc", "angle", "camber", "thick", "h", "uv_scroll", "tex_speed", "scroll", "seg", "segs"],
        hints: &[
            ("size", "'r'/'w'"),
            ("thickness", "'camber'/'thick'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_dome",
        valid: &["r", "rad", "radius", "h", "height", "uv_scroll", "tex_speed", "scroll", "seg", "segs", "rings"],
        hints: &[
            ("size", "'r'"),
            ("speed", "'uv_scroll'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_tornado",
        valid: &["r0", "base", "r_bot", "r1", "r", "rad", "radius", "h", "height", "twist", "turns", "uv_scroll", "tex_speed", "scroll", "seg", "segs", "rings"],
        hints: &[
            ("bottom_radius", "'r0'"),
            ("top_radius", "'r1'"),
            ("speed", "'uv_scroll'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_crater",
        valid: &["r", "rad", "radius", "rim", "h", "height", "depth", "d", "seg", "segs", "seed"],
        hints: &[
            ("size", "'r'"),
            ("rim_height", "'rim'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_ground_debris",
        valid: &["r", "rad", "radius", "count", "n", "speed", "spd", "gravity", "g", "size", "seed"],
        hints: &[
            ("amount", "'count'"),
            ("rocks", "'count'"),
        ],
    },
    CmdParamSpec {
        cmd: "vfx_mesh",
        valid: &["shape", "type", "mesh", "src", "file", "obj", "from", "r", "rad", "radius", "r0", "r1", "w", "width", "h", "height", "arc", "angle", "thick", "twist", "uv_scroll", "tex_speed", "scroll", "seg", "segs", "rings"],
        hints: &[
            ("path", "'src'"),
            ("glb", "'src'"),
            ("fbx", "'src'"),
            ("speed", "'uv_scroll'"),
        ],
    },
    CmdParamSpec {
        cmd: "import_mesh",
        valid: &["s", "scale", "rig", "anim", "rot", "r", "attach", "rig_attach", "parent", "p", "pbr_albedo", "albedo", "tex", "m", "mat", "material", "merge_by_material", "merge_mat"],
        hints: &[
            ("bone", "'attach=<rig:bone>'"),
            ("texture", "'pbr_albedo'"),
            ("merge", "'merge_by_material=1'"),
        ],
    },
    CmdParamSpec {
        cmd: "import_glb",
        valid: &["s", "scale", "rig", "anim", "rot", "r", "attach", "rig_attach", "parent", "p", "pbr_albedo", "albedo", "tex", "m", "mat", "material", "merge_by_material", "merge_mat"],
        hints: &[
            ("bone", "'attach=<rig:bone>'"),
            ("texture", "'pbr_albedo'"),
            ("merge", "'merge_by_material=1'"),
        ],
    },
    CmdParamSpec {
        cmd: "ik_foot",
        valid: &["side", "foot", "ground", "lock", "floor_lock", "y", "floor", "pin", "pin_xz", "w", "weight", "t0", "start", "t1", "end", "fade", "blend", "ease", "target"],
        hints: &[
            ("height", "'y'"),
            ("floor_y", "'y'"),
            ("limb", "'side'"),
        ],
    },
    CmdParamSpec {
        cmd: "ik_hand",
        valid: &["side", "hand", "target", "t", "follow", "pole", "p", "off", "offset", "w", "weight", "t0", "start", "t1", "end", "fade", "blend", "ease"],
        hints: &[
            ("limb", "'side'"),
            ("elbow", "'pole'"),
            ("aim", "'target'"),
        ],
    },
];

/// Validate `key=val` parameters on a tokenized DSL command line.
/// Returns actionable diagnostic strings whenever an unknown parameter is detected.
pub fn validate_command_params(tokens: &[String]) -> Vec<String> {
    let mut warnings = Vec::new();
    let Some(raw_cmd) = tokens.first() else { return warnings; };
    let cmd = raw_cmd.to_lowercase();
    let Some(spec) = PARAM_SPECS.iter().find(|s| s.cmd == cmd) else {
        return warnings;
    };
    let is_obj_cmd = cmd.starts_with("vfx_");
    for tok in tokens.iter().skip(1) {
        if tok.starts_with('@') { continue; }
        let Some((raw_k, _)) = tok.split_once('=') else { continue; };
        let k = raw_k.trim().to_ascii_lowercase();
        if k.is_empty() { continue; }
        if spec.valid.contains(&k.as_str()) { continue; }
        // Special case: for `vfx_ring`, `r=` is a common mistake for `expand_from`/`expand_to` (not rotation!)
        if cmd == "vfx_ring" && matches!(k.as_str(), "r" | "rad" | "radius") {
            warnings.push(format!(
                "parametro '{}' desconocido en '{}'; usa 'expand_from'/'expand_to' (validos: {})",
                raw_k, cmd, spec.valid.join(", ")
            ));
            continue;
        }
        if is_obj_cmd && COMMON_OBJ_PARAMS.contains(&k.as_str()) { continue; }
        if let Some((_, hint)) = spec.hints.iter().find(|(bad, _)| *bad == k.as_str()) {
            warnings.push(format!(
                "parametro '{}' desconocido en '{}'; usa {} (validos: {})",
                raw_k, cmd, hint, spec.valid.join(", ")
            ));
            continue;
        }
        let mut all_valid: Vec<&str> = spec.valid.to_vec();
        if is_obj_cmd {
            all_valid.extend_from_slice(COMMON_OBJ_PARAMS);
        }
        if let Some(best) = closest_match(&k, &all_valid, 2) {
            warnings.push(format!(
                "parametro '{}' desconocido en '{}'; usa '{}' (validos: {})",
                raw_k, cmd, best, spec.valid.join(", ")
            ));
        } else {
            warnings.push(format!(
                "parametro '{}' desconocido en '{}'; validos: {}",
                raw_k, cmd, spec.valid.join(", ")
            ));
        }
    }
    warnings
}
