// Fused 1-Turn Numeric + Visual QA Pack (`meshforge qa-pack` & MCP `scene_qa_pack`)
// Combines craft, contacts, invariants, rig_audit, anim_audit, multi-time VFX audit,
// framing/exposure render QA JSON, and optional sheet/skeleton PNG outputs in a single call.

use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process;

use crate::mcp_roblox::ensure_parent_dir;
use crate::render::{
    compute_render_qa_json, render_aov_png, render_rgba_with_cam_ex, render_sheet_png, AovMode,
};
use crate::scene::{include::parse_var_arg, SceneEngine};
use crate::textures::encode_png;

pub struct QaPackOptions {
    pub out_dir: Option<String>,
    pub res: u32,
    pub include_sheet: bool,
    pub include_skeleton: bool,
    pub vfx_samples: usize,
    pub anim_samples: usize,
    pub time: Option<f32>,
}

impl Default for QaPackOptions {
    fn default() -> Self {
        Self {
            out_dir: None,
            res: 512,
            include_sheet: false,
            include_skeleton: true,
            vfx_samples: 4,
            anim_samples: 12,
            time: None,
        }
    }
}

pub fn build_scene_qa_pack(engine: &SceneEngine, opts: &QaPackOptions) -> Value {
    let t = opts.time.unwrap_or(engine.state.timeline.time);
    let craft = engine.craft_lint_json();
    let contacts = engine
        .spatial_query_json("contacts", &["all".into(), format!("t={:.3}", t), "penetrating=1".into(), "limit=20".into()])
        .unwrap_or_else(|e| json!({ "error": e }));
    let invariants = engine.query_invariants_json("all");

    let has_rigs = !engine.state.rigs.is_empty();
    let has_clips = !engine.state.clips.is_empty();
    let has_vfx = !engine.state.emitters.is_empty()
        || !engine.state.vfx_stacks.is_empty()
        || engine.state.objects.iter().any(|o| {
            o.visible && (o.kind.starts_with("vfx_") || o.kind == "ribbon_curve" || o.kind == "motion_trail")
        });

    let rig_audit = if has_rigs {
        engine.spatial_query_json("rig_audit", &[]).unwrap_or_else(|e| json!({ "error": e }))
    } else {
        Value::Null
    };

    let anim_audit = if has_rigs && has_clips {
        engine.audit_animation(opts.anim_samples.clamp(4, 48))
    } else {
        Value::Null
    };

    let vfx_audit = if has_vfx {
        let dur = engine.state.timeline.duration.max(0.01);
        let n = opts.vfx_samples.clamp(2, 8);
        let times_csv: String = (0..n)
            .map(|i| format!("{:.3}", dur * (i as f32 + 0.5) / n as f32))
            .collect::<Vec<_>>()
            .join(",");
        engine
            .spatial_query_json("vfx", &[format!("times={}", times_csv)])
            .unwrap_or_else(|e| json!({ "error": e }))
    } else {
        Value::Null
    };

    let w = opts.res.clamp(192, 1280);
    let h = ((w as f32 * 0.75).round() as u32).max(144);
    let (eye, tgt, fov) = engine.resolved_camera_at(engine.state.timeline.time);
    let rgba = render_rgba_with_cam_ex(engine, w, h, eye, tgt, fov, true, 256, 768);
    let render_qa_str = compute_render_qa_json(&rgba, w, h);
    let render_qa: Value = serde_json::from_str(&render_qa_str).unwrap_or_else(|_| json!({ "ok": true }));

    let mut outputs: Vec<String> = Vec::new();
    if let Some(ref dir) = opts.out_dir {
        let base = Path::new(dir);
        let hero_path = base.join("hero.png");
        let hero_str = hero_path.to_string_lossy().to_string();
        ensure_parent_dir(&hero_str);
        if fs::write(&hero_path, encode_png(w, h, &rgba)).is_ok() {
            outputs.push(hero_str);
        }
        if opts.include_sheet {
            let sheet_path = base.join("sheet.png");
            let sw = w.max(640);
            if fs::write(&sheet_path, render_sheet_png(engine, sw)).is_ok() {
                outputs.push(sheet_path.to_string_lossy().to_string());
            }
        }
        if has_rigs && opts.include_skeleton {
            let skel_path = base.join("skeleton.png");
            if fs::write(&skel_path, render_aov_png(engine, w, h, AovMode::Skeleton)).is_ok() {
                outputs.push(skel_path.to_string_lossy().to_string());
            }
        }
    }

    let mut issues: Vec<String> = Vec::new();
    if let Some(n) = craft["issue_count"].as_u64() {
        if n > 0 {
            issues.push(format!("craft: {} issue(s)", n));
        }
    }
    if let Some(p) = contacts["penetrating_count"].as_u64() {
        if p > 0 {
            issues.push(format!("contacts: {} penetrating pair(s)", p));
        }
    }
    if has_rigs && !rig_audit["ok"].as_bool().unwrap_or(true) {
        issues.push("rig_audit failed (unbound parts or asymmetry)".into());
    }
    if has_rigs && has_clips {
        if let Some(warr) = anim_audit["warnings"].as_array() {
            if !warr.is_empty() {
                issues.push(format!("anim_audit: {} warning(s)", warr.len()));
            }
        }
    }
    if has_vfx && !vfx_audit["ok"].as_bool().unwrap_or(true) {
        issues.push("vfx_audit failed (out-of-timeline or whiteout risk)".into());
    }
    if !render_qa["ok"].as_bool().unwrap_or(true) {
        if let Some(h_arr) = render_qa["hints"].as_array() {
            for h in h_arr {
                if let Some(s) = h.as_str() {
                    issues.push(format!("render: {}", s));
                }
            }
        }
    }

    json!({
        "ok": issues.is_empty(),
        "issue_count": issues.len(),
        "issues": issues,
        "summary": {
            "objects": engine.state.objects.len(),
            "rigs": engine.state.rigs.len(),
            "clips": engine.state.clips.len(),
            "vfx": has_vfx,
            "time": (t * 1000.0).round() / 1000.0
        },
        "render_qa": render_qa,
        "numeric": {
            "craft": craft,
            "contacts": contacts,
            "invariants": invariants,
            "rig_audit": rig_audit,
            "anim_audit": anim_audit,
            "vfx_audit": vfx_audit
        },
        "outputs": outputs
    })
}

pub fn run_qa_pack_cli(args: &[String]) {
    let mut in_file: Option<String> = None;
    let mut dsl_opt: Option<String> = None;
    let mut cli_vars: Vec<(String, String)> = Vec::new();
    let mut opts = QaPackOptions::default();
    let mut strict = false;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!("Usage: meshforge qa-pack [-i scene.mforge|- | --dsl \"...\"] [--var k=v] [-o qa_dir] [--res 512] [--sheet] [--no-skeleton] [--time 0.5] [--strict]");
                return;
            }
            "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
            "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
            "--var" | "-D" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| parse_var_arg(s)) {
                    cli_vars.push(v);
                }
            }
            "-o" | "--out" | "--out-dir" => { i += 1; opts.out_dir = args.get(i).cloned(); }
            "--res" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.res = v; } }
            "--time" | "-t" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.time = Some(v); } }
            "--sheet" => opts.include_sheet = true,
            "--no-skeleton" => opts.include_skeleton = false,
            "--strict" => strict = true,
            _ => {}
        }
        i += 1;
    }

    let mut engine = SceneEngine::empty();
    engine.set_cli_vars(&cli_vars);
    let mut lint_errors: Vec<String> = Vec::new();
    if let Some(ref p) = in_file {
        if let Err(e) = engine.load_input_file(p) {
            eprintln!("{}", e);
            process::exit(1);
        }
    }
    if let Some(ref d) = dsl_opt {
        let rep = engine.exec(d);
        if !rep.ok {
            lint_errors = rep.errors;
        }
    }
    if let Some(t) = opts.time {
        engine.state.timeline.time = t;
    }

    let mut pack = build_scene_qa_pack(&engine, &opts);
    if !lint_errors.is_empty() {
        pack["ok"] = json!(false);
        pack["dsl_errors"] = json!(lint_errors);
    }
    println!("{}", serde_json::to_string_pretty(&pack).unwrap_or_default());
    if strict && !pack["ok"].as_bool().unwrap_or(false) {
        process::exit(1);
    }
}
