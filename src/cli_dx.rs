// Open-Source Developer Experience (DX) commands:
// `version`, `doctor`, `mcp-config`, `init` (modular zero-hardcode starter scaffold), and CLI typo suggestions.

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

use crate::presets::list_presets;

pub const KNOWN_COMMANDS: &[&str] = &[
    "help",
    "version",
    "setup",
    "doctor",
    "update",
    "self-update",
    "init",
    "mcp-config",
    "exec",
    "render",
    "query",
    "lint",
    "batch",
    "qa-diff",
    "tex",
    "vfx",
    "vfx-fluid",
    "filmstrip",
    "spritesheet",
    "turntable",
    "gif",
    "ui-dsl",
    "ui-grid",
    "ui-spec",
    "sfx",
    "sfx-audit",
    "sfx-sync",
    "sfx-spec",
    "export-game",
    "roblox-push",
    "roblox-anim",
    "roblox-vfx",
    "roblox-model",
    "roblox-plugin",
    "mcp",
    "presets",
    "spec",
    "ui",
];

fn build_features_label() -> &'static str {
    #[cfg(feature = "web-ui")]
    {
        "headless,web-ui"
    }
    #[cfg(not(feature = "web-ui"))]
    {
        "headless"
    }
}

pub fn print_version() {
    println!(
        "meshforge {} ({}-{}, features: {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        std::env::consts::OS,
        build_features_label()
    );
}

pub fn run_doctor(args: &[String]) {
    let as_json = args.iter().any(|a| a == "--json" || a == "-j");
    let exe_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "meshforge".into());
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".".into());
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let pool_workers = crate::pool::pool_threads();
    let preset_count = list_presets().len();
    let roblox_cloud_configured = std::env::var("ROBLOX_OPEN_CLOUD_API_KEY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let web_ui_enabled = cfg!(feature = "web-ui");
    let ffmpeg_available = crate::video::detect_ffmpeg();

    let report = json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "arch": std::env::consts::ARCH,
        "os": std::env::consts::OS,
        "executable": exe_path,
        "cwd": cwd,
        "cpu_threads": threads,
        "pool_threads": pool_workers,
        "features": {
            "headless": true,
            "web_ui": web_ui_enabled,
            "mcp_stdio": true,
            "pathtrace_cpu": true,
            "solid_csg_f64": true,
            "dsl_include": true,
            "dsl_cli_vars": true,
            "sfx_dsp": true,
            "video_mjpeg_avi": true,
            "ffmpeg_pipe": ffmpeg_available
        },
        "presets_count": preset_count,
        "sfx_presets_count": crate::sfx::list_sfx_presets().len(),
        "spec_topics": ["core", "geo", "vfx", "anim", "ui", "sfx", "export"],
        "env": {
            "ROBLOX_OPEN_CLOUD_API_KEY_set": roblox_cloud_configured
        },
        "auto_update": crate::cli_update::doctor_update_status_json()
    });

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
        return;
    }

    let upd = crate::cli_update::load_update_state();
    println!("MeshForge Doctor");
    println!("  Version     : {} ({}-{})", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH, std::env::consts::OS);
    println!("  Binary      : {}", exe_path);
    println!("  Features    : {} (0 external runtime deps)", build_features_label());
    println!("  CPU Threads : {} logical (pool budget: {}, override via --threads N or MESHFORGE_THREADS)", threads, pool_workers);
    println!("  Presets     : {} 3D + {} SFX | Spec topics: core, geo, vfx, anim, ui, sfx, export", preset_count, crate::sfx::list_sfx_presets().len());
    println!("  Video       : native MJPEG+PCM AVI & GIF ready | ffmpeg pipe: {}", if ffmpeg_available { "available (.mp4/.webm/.mov)" } else { "optional (not in PATH, auto-fallback .avi)" });
    println!("  MCP Stdio   : ready (run `meshforge setup` to auto-connect AI editors, or `meshforge mcp-config` for JSON)");
    println!("  Auto-Update : {} (run `meshforge update --check` or `meshforge update --auto on|notify|off`)", upd.policy);
    println!("  Roblox Cloud: {}", if roblox_cloud_configured { "configured (env var set)" } else { "optional (not set)" });
}

pub fn run_mcp_config(args: &[String]) {
    let mut client = "generic".to_string();
    let mut profile = "core".to_string();
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: meshforge mcp-config [--client generic|claude|cursor|vscode|antigravity] [--profile core|sfx|roblox|ui|all]\n\nPrints ready-to-paste MCP client JSON using the resolved local path of this meshforge binary."
                );
                return;
            }
            "--client" | "-c" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    client = v.to_lowercase();
                }
            }
            "--profile" | "-p" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    profile = v.to_lowercase();
                }
            }
            _ => {}
        }
        i += 1;
    }

    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "meshforge".into());

    let mcp_args = if profile == "all" {
        json!(["mcp"])
    } else {
        json!(["mcp", "--profile", profile])
    };

    let cfg = match client.as_str() {
        "vscode" | "vs-code" | "copilot" => json!({
            "servers": {
                "meshforge": {
                    "type": "stdio",
                    "command": exe,
                    "args": mcp_args
                }
            }
        }),
        _ => json!({
            "mcpServers": {
                "meshforge": {
                    "command": exe,
                    "args": mcp_args
                }
            }
        }),
    };

    println!("{}", serde_json::to_string_pretty(&cfg).unwrap_or_default());
}

fn write_scaffold_file(path: &Path, content: &str, force: bool, created: &mut Vec<String>, skipped: &mut Vec<String>) -> Result<(), String> {
    if path.exists() && !force {
        skipped.push(path.display().to_string());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
        }
    }
    fs::write(path, content).map_err(|e| format!("write {}: {}", path.display(), e))?;
    created.push(path.display().to_string());
    Ok(())
}

pub fn run_init(args: &[String]) -> Result<(), String> {
    let mut dir = PathBuf::from(".");
    let mut template = "scene".to_string();
    let mut force = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: meshforge init [dir] [--template scene|hud|vfx|sfx|game] [--force]\n\nScaffolds a clean, modular, zero-hardcode MeshForge project with `include` modules, parametric `--var` defaults, responsive auto-layout UI, procedural SFX, and a batch build manifest."
                );
                return Ok(());
            }
            "--template" | "-t" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    template = v.to_lowercase();
                }
            }
            "--force" | "-f" => force = true,
            other if !other.starts_with('-') => dir = PathBuf::from(other),
            _ => {}
        }
        i += 1;
    }

    let mut created = Vec::new();
    let mut skipped = Vec::new();

    // Shared modular materials file (zero hardcoded colors: override via `--var accent=#ff5500`)
    let materials_dsl = r#"# Shared Parametric Materials (override from CLI via: --var accent=#ff6b35 --var body=#1e293b)
param body = #233044
param accent = #38bdf8
param trim = #eab308

mat m_body $body r=0.35 m=0.65 edge=#64748b:0.35 cavity=#0f172a:0.55
mat m_trim $trim r=0.22 m=0.92 edge=#fef08a:0.45
mat m_accent $accent r=0.20 e=$accent ei=1.8 bloom=0.75
mat m_floor #151b26 r=0.82
"#;

    let scene_dsl = match template.as_str() {
        "vfx" => r#"# Modular Parametric VFX Scene (override with: --var accent=#f97316)
include "materials.mforge"

clip main dur=1.2
timeline t=0.55 dur=1.2 fps=30 clip=main
env night zenith=#050814 horizon=#111936 ground=#06080f softbox=0.3 tonemap=aces
light key dir @3,6,4 -> 0,1,0 c=#cbd5e1 i=1.1
light glow_pt point @0,1.2,0.4 c=$accent i=3.2

cyl floor r=8 h=0.2 seg=40 @0,-0.1,0 m=m_floor

vfx core_stk new blend=add dur=1.2
vfx core_stk add rings ring c1=$accent c2=#ffffff scale=1.0,1.0 rot=24 i=2.0 o=0.95
vfx core_stk add wisps wisps c1=$accent c2=#ffffff scale=2.0,2.0 pan=0,-1.1 curl=0.8 i=1.4 o=0.8
mat m_fx #ffffff shade=unlit vfx=core_stk blend=add bloom=0.9

vfx_ring floor_sigil 0.0,1.6,48 @0,0.03,0 m=m_fx
ribbon_curve energy_arc "-1.5,0.6,0.4;0,1.2,0.8;1.5,1.8,-0.2" w=0.35 segs=36 up=0,0,1 crescent=1 m=m_accent
cam @0,2.1,5.2 -> 0,0.9,0 fov=42
"#,
        _ => r#"# Modular Watertight Solid Scene (override colors/sizes via `--var accent=#22c55e`)
include "materials.mforge"

param width = 2.0
param height = 0.95
param depth = 1.35

env studio softbox=1.25 cyclorama=1 tonemap=agx
light key dir @4,7,5 -> 0,0.5,0 c=#fff6eb i=1.4
light rim dir @-4,5,-5 -> 0,0.5,0 c=#bae6fd i=0.9

# Watertight beveled hollow enclosure with glowing core socket
box chassis $width,$height,$depth @0,$height*0.5,0 m=m_body
bevel chassis vertical 0.16 3
shell chassis 0.10 open_top
face_mat chassis bevel m_trim

cyl _bore 0.24,1.2 @0,$height*0.5,0
box core 0.65,0.28,0.45 @0,0.26,0 m=m_accent
bevel core top_rim 0.04 2

assert watertight chassis
assert watertight core
cam auto hero
"#,
    };

    // Responsive Auto-Layout HUD (zero hardcoded pixel rect= soup!)
    let hud_dsl = r#"# Responsive Auto-Layout Game HUD (zero hardcoded pixel rect= soup; override with --var accent=#22c55e)
ui 1280x720 mode=hud

token? $bg_top #121826
token? $bg_bot #090d16
token? $accent #38bdf8
token? $hp_col #22c55e
token? $fg #f8fafc
token? $muted #94a3b8

# Top-left status card (pure anchor + vstack + hstack auto-layout)
vstack status_card anchor=tl off=24,24 size=380,128 pad=14 gap=8 bg=$bg_top,$bg_bot border=$accent stroke=2 rad=12 role=backdrop {
  hstack header_row h=28 gap=10 {
    badge lv_tag "LV. 24" w=74 bg=#0f172a,#020617 border=$accent stroke=2 fg=#f8fafc font=black font_px=12 rad=6
    text hero_name "VANGUARD UNIT" flex=1 fg=$fg font=black font_px=16 align=left
  }
  bar hp_bar "HP 88%" h=22 val=0.88 bg=#0b1f16 border=$hp_col stroke=1 accent=$hp_col fg=#ffffff font=bold font_px=11 rad=6
  bar en_bar "ENERGY 72%" h=20 val=0.72 bg=#081b29 border=$accent stroke=1 accent=$accent fg=#ffffff font=bold font_px=11 rad=6
}

# Bottom-center 4-slot skill hotbar (pure anchor + hstack)
hstack hotbar anchor=bc off=0,-24 size=520,92 pad=10 gap=10 bg=$bg_top,$bg_bot border=#334155 stroke=2 rad=14 role=backdrop {
  btn sk_1 "[1] STRIKE" flex=1 bg=#1e293b,#0f172a border=$accent stroke=2 fg=$fg font=bold font_px=13 rad=8
  btn sk_2 "[2] DASH" flex=1 bg=#1e293b,#0f172a border=#475569 stroke=2 fg=$fg font=bold font_px=13 rad=8
  btn sk_3 "[3] GUARD" flex=1 bg=#1e293b,#0f172a border=#475569 stroke=2 fg=$fg font=bold font_px=13 rad=8
  btn sk_4 "[4] NOVA" flex=1 bg=#0c4a6e,#082f49 border=$accent stroke=2 fg=#e0f2fe font=black font_px=13 rad=8
}
"#;

    let sfx_dsl = r#"# Modular Parametric Procedural SFX (override via: --var pitch=0.85)
param pitch = 1.0
sfx blade_slash dur=0.42 sr=48000 pitch=$pitch
layer noise:pink hp=420 lp=5400->880 env=0.01,0.12,0,0.20 gain=0.85
layer fm f=340->62 fm=2.4,5.0,0.12 dist=2.0 env=0.005,0.10,0,0.18 gain=0.75
layer modal t0=0.015 freqs=1480,2420,3910 decay=0.18 gain=0.38
fx reverb 0.32,0.45,0.15
fx dc
fx limiter -0.5
fx norm -1.0
"#;

    let mut jobs = Vec::new();
    if !matches!(template.as_str(), "hud" | "sfx") {
        jobs.push(json!({
            "name": "hero_preview",
            "input": "scene.mforge",
            "res": 960,
            "out": ["out/preview.png", "out/asset.glb"]
        }));
        jobs.push(json!({
            "name": "hero_variant_orange",
            "input": "scene.mforge",
            "vars": { "accent": "#f97316" },
            "res": 720,
            "out": "out/preview_orange.png"
        }));
    }
    if matches!(template.as_str(), "hud" | "game" | "scene") {
        jobs.push(json!({
            "name": "hud_preview",
            "ui_dsl": "hud.uidsl",
            "out": "out/hud.png"
        }));
    }
    if matches!(template.as_str(), "sfx" | "game") {
        jobs.push(json!({
            "name": "slash_sfx",
            "sfx": "slash.sfx",
            "variations": 3,
            "autofix": true,
            "out": "out/slash.wav"
        }));
    }
    let manifest = json!({ "jobs": jobs });
    let manifest_str = format!("{}\n", serde_json::to_string_pretty(&manifest).unwrap_or_default());

    let gitignore = "out/\n.env\n.env.*\n.meshforge_roblox_cache.json\n";

    if !matches!(template.as_str(), "hud" | "sfx") {
        write_scaffold_file(&dir.join("materials.mforge"), materials_dsl, force, &mut created, &mut skipped)?;
        write_scaffold_file(&dir.join("scene.mforge"), scene_dsl, force, &mut created, &mut skipped)?;
    }
    if matches!(template.as_str(), "hud" | "game" | "scene") {
        write_scaffold_file(&dir.join("hud.uidsl"), hud_dsl, force, &mut created, &mut skipped)?;
    }
    if matches!(template.as_str(), "sfx" | "game") {
        write_scaffold_file(&dir.join("slash.sfx"), sfx_dsl, force, &mut created, &mut skipped)?;
    }
    if template == "game" {
        let milestones_md = "# Playable Micro-Milestone Plan\n\n\
            ## Session 1 - Core Feel Slice\n\
            - [ ] 1 playable zone + movement\n\
            - [ ] Core mechanic + feedback (layered normalized SFX, camera shake/FOV, hit-stop)\n\n\
            ## Session 2 - Combat/Interaction + Minimal HUD\n\
            - [ ] Enemies or core interactables + win/fail loop\n\
            - [ ] Minimal HUD verified with dual preview (1920x1080 + 844x390 + Roblox TopBar)\n\n\
            ## Session 3 - Living Map, Art & Lighting\n\
            - [ ] Concrete visual references locked\n\
            - [ ] Curved splines (`road_spline`/`wall_spline`/`fence_spline`) + `scatter avoid=Road,Spawn slope<25 ground_seat`\n\
            - [ ] Reusable `save_asset`/`use_asset` library + `env roblox_future` lighting\n\n\
            ## Session 4 - Progression, Shop & Retention (Last)\n\
            - [ ] Progression, inventory/shop UI, rewards, polish\n";
        write_scaffold_file(&dir.join("MILESTONES.md"), milestones_md, force, &mut created, &mut skipped)?;
    }
    if template != "hud" {
        write_scaffold_file(&dir.join("meshforge.json"), &manifest_str, force, &mut created, &mut skipped)?;
    }
    write_scaffold_file(&dir.join(".gitignore"), gitignore, force, &mut created, &mut skipped)?;

    println!("Initialized MeshForge project in {} (template={})", dir.display(), template);
    for f in &created {
        println!("  + {}", f);
    }
    for f in &skipped {
        println!("  = {} (exists; pass --force to overwrite)", f);
    }
    println!("\nNext steps:");
    if template == "hud" {
        println!("  meshforge ui-dsl -i hud.uidsl -o out/hud.png --audit");
        println!("  meshforge ui-dsl -i hud.uidsl --var accent=#f43f5e -o out/hud_crimson.png --audit");
    } else if template == "sfx" {
        println!("  meshforge sfx -i slash.sfx -o out/slash.wav --variations 3 --autofix --audit --strict --spectrogram out/slash.png");
        println!("  meshforge sfx -i slash.sfx --var pitch=0.82 -o out/slash_heavy.wav --autofix --audit --strict");
    } else {
        println!("  meshforge render -i scene.mforge -o out/preview.png --res 960");
        println!("  meshforge render -i scene.mforge --var accent=#f97316 -o out/preview_orange.png --res 960");
        println!("  meshforge query invariants all -i scene.mforge");
        println!("  meshforge ui-dsl -i hud.uidsl -o out/hud.png --audit");
        if template == "game" {
            println!("  meshforge sfx -i slash.sfx -o out/slash.wav --variations 3 --autofix --audit --strict");
        }
    }
    Ok(())
}

fn edit_distance(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (m, n) = (ac.len(), bc.len());
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if ac[i - 1] == bc[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

pub fn suggest_command(unknown: &str) -> Option<&'static str> {
    let low = unknown.to_lowercase();
    KNOWN_COMMANDS
        .iter()
        .map(|&c| (edit_distance(&low, c), c))
        .filter(|&(d, c)| d <= 3 && d * 2 <= c.len() + 2)
        .min_by_key(|&(d, _)| d)
        .map(|(_, c)| c)
}
