use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process;

use serde_json::{json, Value};

use crate::mcp_roblox::ensure_parent_dir;
use crate::scene::{self, SceneEngine};
use crate::sfx::{
    audit_sfx_buffer, autofix_sfx_buffer, decode_wav, encode_wav, list_sfx_presets,
    parse_sfx_dsl_with_base, render_scene_sfx_timeline, render_sfx_spec, render_sfx_variations,
    render_spectrogram_png, WavBitDepth, SFX_COMPACT_SPEC,
};

pub fn run_sfx_spec() {
    println!("{}", SFX_COMPACT_SPEC);
}

pub fn run_sfx_presets() {
    for (name, desc) in list_sfx_presets() {
        println!("{:<18} {}", name, desc);
    }
}

fn read_sfx_source(src_arg: &str) -> Result<(String, Option<PathBuf>), String> {
    if src_arg == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| format!("Failed reading stdin: {}", e))?;
        return Ok((s, None));
    }
    let p = Path::new(src_arg);
    if p.exists() && p.is_file() {
        let s = fs::read_to_string(p)
            .map_err(|e| format!("Failed reading {}: {}", p.display(), e))?;
        return Ok((s, p.parent().map(|d| d.to_path_buf())));
    }
    Ok((src_arg.to_string(), None))
}

fn variation_path(base_out: &str, idx: usize, total: usize) -> String {
    if total <= 1 {
        return base_out.to_string();
    }
    let p = Path::new(base_out);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("sfx");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("wav");
    let fname = format!("{}_{:02}.{}", stem, idx + 1, ext);
    match p.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(fname).display().to_string(),
        _ => fname,
    }
}

pub fn run_sfx_cli(args: &[String]) {
    if args.len() < 3 || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("Usage: meshforge sfx <\"dsl\" | file.sfx | preset | -> [-i file.sfx|-] [--var k=v] [-o out.wav] [--variations N] [--jitter 0.08] [--seed S] [--bit 16|24] [--autofix] [--audit] [--strict] [--spectrogram spec.png] [--presets]");
        return;
    }
    if args.iter().any(|a| a == "--presets") {
        run_sfx_presets();
        return;
    }
    let mut src_arg: Option<String> = None;
    let mut out_path = String::new();
    let mut variations = 1usize;
    let mut jitter = 0.08f32;
    let mut seed_override: Option<u64> = None;
    let mut bit_depth = WavBitDepth::Pcm16;
    let mut do_autofix = false;
    let mut do_audit = false;
    let mut strict = false;
    let mut spec_png: Option<String> = None;
    let mut cli_vars: Vec<(String, String)> = Vec::new();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-i" | "-f" | "--file" => { i += 1; src_arg = args.get(i).cloned(); }
            "-o" | "--out" => { i += 1; if let Some(v) = args.get(i) { out_path = v.clone(); } }
            "--var" | "-D" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) {
                    cli_vars.push(v);
                }
            }
            "--variations" | "-n" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<usize>().ok()) {
                    variations = v.clamp(1, 32);
                }
            }
            "--jitter" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f32>().ok()) {
                    jitter = v.clamp(0.0, 0.35);
                }
            }
            "--seed" => {
                i += 1;
                seed_override = args.get(i).and_then(|s| s.parse::<u64>().ok());
            }
            "--bit" | "--bits" => {
                i += 1;
                if args.get(i).map(|s| s.as_str()) == Some("24") {
                    bit_depth = WavBitDepth::Pcm24;
                }
            }
            "--autofix" => do_autofix = true,
            "--audit" => do_audit = true,
            "--strict" => { do_audit = true; strict = true; }
            "--spectrogram" | "--spec-png" => { i += 1; spec_png = args.get(i).cloned(); }
            other => {
                if src_arg.is_none() {
                    src_arg = Some(other.to_string());
                }
            }
        }
        i += 1;
    }

    let raw_src = match src_arg {
        Some(s) => s,
        None => {
            eprintln!("sfx: missing DSL string, preset name, or input file");
            process::exit(1);
        }
    };
    let (dsl_text, base_dir) = match read_sfx_source(&raw_src) {
        Ok(x) => x,
        Err(e) => { eprintln!("{}", e); process::exit(1); }
    };
    let parsed = match parse_sfx_dsl_with_base(&dsl_text, base_dir.as_deref(), &cli_vars) {
        Ok(p) => p,
        Err(e) => { eprintln!("SFX parse error: {}", e); process::exit(1); }
    };
    let mut base_spec = parsed.spec;
    if let Some(s) = seed_override {
        base_spec.seed = s;
    }
    if out_path.is_empty() {
        out_path = format!("{}.wav", base_spec.name);
    }

    let rendered = render_sfx_variations(&base_spec, variations, jitter);
    let mut any_failed = false;
    let mut reports = Vec::new();

    for (idx, (sp, mut buf)) in rendered.into_iter().enumerate() {
        let fix_actions = if do_autofix { autofix_sfx_buffer(&mut buf) } else { Vec::new() };
        let rep = audit_sfx_buffer(&buf);
        if !rep.ok {
            any_failed = true;
        }
        let target = variation_path(&out_path, idx, variations);
        ensure_parent_dir(&target);
        let bytes = encode_wav(&buf, bit_depth);
        if let Err(e) = fs::write(&target, &bytes) {
            eprintln!("Failed writing {}: {}", target, e);
            process::exit(1);
        }
        if idx == 0 {
            if let Some(ref spng) = spec_png {
                ensure_parent_dir(spng);
                let png = render_spectrogram_png(&buf, 720, 360);
                if let Err(e) = fs::write(spng, &png) {
                    eprintln!("Failed writing spectrogram {}: {}", spng, e);
                    process::exit(1);
                }
                println!("SPECTROGRAM {} ({} bytes)", spng, png.len());
            }
        }
        println!(
            "SFX {} -> {} ({} bytes, {:.3}s, peak {:.1} dBFS, rms {:.1} dBFS, centroid {:.0} Hz)",
            sp.name, target, bytes.len(), rep.duration_s, rep.peak_dbfs, rep.rms_dbfs, rep.spectral_centroid_hz
        );
        reports.push(json!({
            "file": target,
            "seed": sp.seed,
            "autofix_actions": fix_actions,
            "audit": rep
        }));
    }

    if do_audit {
        println!("{}", serde_json::to_string_pretty(&json!({
            "ok": !any_failed,
            "warnings": parsed.warnings,
            "outputs": reports
        })).unwrap_or_default());
    }
    if strict && any_failed {
        process::exit(2);
    }
}

pub fn run_sfx_audit_cli(args: &[String]) {
    if args.len() < 3 || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("Usage: meshforge sfx-audit <file.wav | --dsl \"...\" | -i file.sfx> [--var k=v] [--autofix [-o fixed.wav]] [--spectrogram spec.png] [--strict]");
        return;
    }
    let mut wav_or_src: Option<String> = None;
    let mut is_dsl = false;
    let mut out_fixed: Option<String> = None;
    let mut spec_png: Option<String> = None;
    let mut do_autofix = false;
    let mut strict = false;
    let mut cli_vars: Vec<(String, String)> = Vec::new();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--dsl" => { i += 1; wav_or_src = args.get(i).cloned(); is_dsl = true; }
            "-i" | "-f" => { i += 1; wav_or_src = args.get(i).cloned(); }
            "--var" | "-D" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) {
                    cli_vars.push(v);
                }
            }
            "-o" | "--out" => { i += 1; out_fixed = args.get(i).cloned(); }
            "--autofix" => do_autofix = true,
            "--strict" => strict = true,
            "--spectrogram" | "--spec-png" => { i += 1; spec_png = args.get(i).cloned(); }
            other => {
                if wav_or_src.is_none() {
                    wav_or_src = Some(other.to_string());
                }
            }
        }
        i += 1;
    }

    let target = match wav_or_src {
        Some(s) => s,
        None => { eprintln!("sfx-audit: missing WAV path or DSL"); process::exit(1); }
    };
    let mut buf = if !is_dsl && target.to_ascii_lowercase().ends_with(".wav") {
        let bytes = match fs::read(&target) {
            Ok(b) => b,
            Err(e) => { eprintln!("Failed reading {}: {}", target, e); process::exit(1); }
        };
        match decode_wav(&bytes) {
            Ok(b) => b,
            Err(e) => { eprintln!("WAV decode error: {}", e); process::exit(1); }
        }
    } else {
        let (txt, base_dir) = match read_sfx_source(&target) {
            Ok(x) => x,
            Err(e) => { eprintln!("{}", e); process::exit(1); }
        };
        match parse_sfx_dsl_with_base(&txt, base_dir.as_deref(), &cli_vars) {
            Ok(p) => render_sfx_spec(&p.spec),
            Err(e) => { eprintln!("SFX parse error: {}", e); process::exit(1); }
        }
    };

    let actions = if do_autofix { autofix_sfx_buffer(&mut buf) } else { Vec::new() };
    if let Some(ref out_f) = out_fixed {
        ensure_parent_dir(out_f);
        let bytes = encode_wav(&buf, WavBitDepth::Pcm16);
        if let Err(e) = fs::write(out_f, &bytes) {
            eprintln!("Failed writing {}: {}", out_f, e);
            process::exit(1);
        }
    }
    if let Some(ref spng) = spec_png {
        ensure_parent_dir(spng);
        let png = render_spectrogram_png(&buf, 720, 360);
        if let Err(e) = fs::write(spng, &png) {
            eprintln!("Failed writing spectrogram {}: {}", spng, e);
            process::exit(1);
        }
    }
    let rep = audit_sfx_buffer(&buf);
    println!("{}", serde_json::to_string_pretty(&json!({
        "ok": rep.ok,
        "autofix_actions": actions,
        "audit": rep
    })).unwrap_or_default());
    if strict && !rep.ok {
        process::exit(2);
    }
}

pub fn run_sfx_sync_cli(args: &[String]) {
    if args.len() < 3 || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("Usage: meshforge sfx-sync -i scene.mforge [-o out_dir] [--clip name] [--sr 48000] [--var k=v] [--spectrogram mix.png]");
        return;
    }
    let mut in_file: Option<String> = None;
    let mut dsl_inline: Option<String> = None;
    let mut out_dir = "sfx_out".to_string();
    let mut clip_opt: Option<String> = None;
    let mut sr = 48000u32;
    let mut spec_png: Option<String> = None;
    let mut cli_vars: Vec<(String, String)> = Vec::new();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-i" | "-f" => { i += 1; in_file = args.get(i).cloned(); }
            "--dsl" => { i += 1; dsl_inline = args.get(i).cloned(); }
            "-o" | "--out" => { i += 1; if let Some(v) = args.get(i) { out_dir = v.clone(); } }
            "--clip" => { i += 1; clip_opt = args.get(i).cloned(); }
            "--sr" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse::<u32>().ok()) { sr = v; } }
            "--var" | "-D" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) {
                    cli_vars.push(v);
                }
            }
            "--spectrogram" | "--spec-png" => { i += 1; spec_png = args.get(i).cloned(); }
            other => {
                if in_file.is_none() {
                    in_file = Some(other.to_string());
                }
            }
        }
        i += 1;
    }

    let mut engine = SceneEngine::empty();
    engine.set_cli_vars(&cli_vars);
    if let Some(ref f) = in_file {
        if let Err(e) = engine.load_input_file(f) {
            eprintln!("Failed loading scene {}: {}", f, e);
            process::exit(1);
        }
    } else if let Some(ref d) = dsl_inline {
        let rep = engine.exec(d);
        if !rep.errors.is_empty() {
            eprintln!("Scene errors: {}", rep.errors.join(" | "));
            process::exit(1);
        }
    } else {
        eprintln!("sfx-sync: provide -i scene.mforge or --dsl \"...\"");
        process::exit(1);
    }

    let res = match render_scene_sfx_timeline(&engine, clip_opt.as_deref(), sr) {
        Ok(r) => r,
        Err(e) => { eprintln!("sfx-sync failed: {}", e); process::exit(1); }
    };

    let dir = Path::new(&out_dir);
    if let Err(e) = fs::create_dir_all(dir) {
        eprintln!("Failed creating dir {}: {}", dir.display(), e);
        process::exit(1);
    }
    for (name, buf) in &res.individual {
        let p = dir.join(format!("{}.wav", name));
        let bytes = encode_wav(buf, WavBitDepth::Pcm16);
        if let Err(e) = fs::write(&p, &bytes) {
            eprintln!("Failed writing {}: {}", p.display(), e);
            process::exit(1);
        }
    }
    let mix_path = dir.join("timeline_mix.wav");
    let mix_bytes = encode_wav(&res.mix, WavBitDepth::Pcm16);
    if let Err(e) = fs::write(&mix_path, &mix_bytes) {
        eprintln!("Failed writing {}: {}", mix_path.display(), e);
        process::exit(1);
    }
    let manifest_path = dir.join("sfx_manifest.json");
    let manifest_json = serde_json::to_string_pretty(&res.manifest).unwrap_or_default();
    let _ = fs::write(&manifest_path, &manifest_json);

    if let Some(ref spng) = spec_png {
        ensure_parent_dir(spng);
        let png = render_spectrogram_png(&res.mix, 800, 360);
        let _ = fs::write(spng, &png);
    }
    println!("{}", manifest_json);
}

/// Execute a single `"sfx"` job inside `meshforge batch <jobs.json>`.
pub fn run_batch_sfx_job(
    label: &str,
    job: &Value,
    job_vars: &[(String, String)],
    resolve_rel: &dyn Fn(&str) -> String,
    resolve_out: &dyn Fn(&str) -> String,
    manifest_dir: Option<&Path>,
) -> Result<String, String> {
    let raw = job.get("sfx").and_then(|v| v.as_str()).ok_or("missing sfx field")?;
    let cand = resolve_rel(raw);
    let (src, bdir) = if Path::new(&cand).exists() && Path::new(&cand).is_file() {
        let s = fs::read_to_string(&cand).map_err(|e| format!("reading {}: {}", cand, e))?;
        (s, Path::new(&cand).parent().map(|p| p.to_path_buf()))
    } else {
        (raw.to_string(), manifest_dir.map(|p| p.to_path_buf()))
    };
    let parsed = parse_sfx_dsl_with_base(&src, bdir.as_deref(), job_vars)?;
    let mut sp = parsed.spec;
    if let Some(s) = job.get("seed").and_then(|v| v.as_u64()) {
        sp.seed = s;
    }
    let variations = job.get("variations").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
    let jitter = job.get("jitter").and_then(|v| v.as_f64()).unwrap_or(0.08) as f32;
    let autofix = job.get("autofix").and_then(|v| v.as_bool()).unwrap_or(true);
    let bit = if job.get("bits").and_then(|v| v.as_u64()) == Some(24) {
        WavBitDepth::Pcm24
    } else {
        WavBitDepth::Pcm16
    };
    let out_base = resolve_out(
        job.get("out")
            .and_then(|v| v.as_str())
            .unwrap_or(&format!("{}.wav", label)),
    );
    let rendered = render_sfx_variations(&sp, variations, jitter);
    let mut total_bytes = 0usize;
    for (idx, (_, mut buf)) in rendered.into_iter().enumerate() {
        if autofix {
            autofix_sfx_buffer(&mut buf);
        }
        let target = variation_path(&out_base, idx, variations);
        ensure_parent_dir(&target);
        let bytes = encode_wav(&buf, bit);
        total_bytes += bytes.len();
        fs::write(&target, &bytes).map_err(|e| format!("writing {}: {}", target, e))?;
    }
    Ok(format!("{} -> {} ({} file(s), {} bytes)", label, out_base, variations.clamp(1, 32), total_bytes))
}
