use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use crate::mcp_roblox::ensure_parent_dir;
use crate::scene::SceneEngine;
use crate::sfx::{
    audit_sfx_buffer, autofix_sfx_buffer, decode_wav, encode_wav, list_sfx_presets,
    parse_sfx_dsl_with_base, render_scene_sfx_timeline, render_sfx_spec, render_sfx_variations,
    render_spectrogram_png, WavBitDepth, SFX_COMPACT_SPEC,
};

fn ok(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn err(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

fn extract_vars(args: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(map) = args.get("vars").and_then(|v| v.as_object()) {
        for (k, v) in map {
            let s = v.as_str().map(|x| x.to_string()).unwrap_or_else(|| v.to_string());
            out.push((k.clone(), s));
        }
    }
    out
}

pub fn sfx_tool_schemas() -> Vec<Value> {
    vec![
        json!({
            "name": "sfx_spec",
            "description": "Return compact Procedural SFX Micro-DSL spec & Layer-2 preset catalog (~280 tokens).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "include_presets": { "type": "boolean", "description": "Include full preset descriptions list (default false)" }
                }
            }
        }),
        json!({
            "name": "sfx_exec",
            "description": "Synthesize procedural SFX (.wav, 0-dep pure Rust DSP) from Micro-DSL or preset name with optional variations, autofix, numeric audio audit & spectrogram PNG.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dsl": { "type": "string", "description": "SFX Micro-DSL script or preset name (e.g. 'slash dur=0.5')" },
                    "out_path": { "type": "string", "description": "Output .wav path (e.g. 'out/slash.wav')" },
                    "vars": { "type": "object", "description": "Optional param/let overrides (same as CLI --var k=v)" },
                    "variations": { "type": "integer", "description": "Generate N deterministic variations (1..32, default 1)" },
                    "jitter": { "type": "number", "description": "Variation pitch/filter jitter 0..0.35 (default 0.08)" },
                    "seed": { "type": "integer", "description": "Optional RNG seed override" },
                    "bits": { "type": "integer", "description": "PCM bit depth: 16 (default) or 24" },
                    "autofix": { "type": "boolean", "description": "Auto-fix DC offset, excess silence, clipping & loudness (default false)" },
                    "spectrogram_path": { "type": "string", "description": "Optional waveform + spectrogram PNG output path" }
                },
                "required": ["dsl", "out_path"]
            }
        }),
        json!({
            "name": "sfx_audit",
            "description": "Numeric Audio QA (<5 ms): measure peak/RMS dBFS, clipping, DC offset, lead/tail silence, spectral centroid & sub/low/mid/high band energy on a .wav file or SFX DSL.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to existing .wav file to audit" },
                    "dsl": { "type": "string", "description": "Alternative: SFX Micro-DSL or preset to synthesize & audit" },
                    "vars": { "type": "object" },
                    "autofix": { "type": "boolean", "description": "Repair DC offset, silence & clipping" },
                    "out_path": { "type": "string", "description": "Optional output .wav path when autofix=true" },
                    "spectrogram_path": { "type": "string", "description": "Optional waveform + spectrogram PNG output path" }
                }
            }
        }),
        json!({
            "name": "sfx_sync",
            "description": "Render all play_sfx / sfx:* events from the active (or named) 3D scene clip into individual .wav files + frame-exact stereo timeline_mix.wav + sfx_manifest.json.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out_dir": { "type": "string", "description": "Output directory for individual .wavs, timeline_mix.wav, and sfx_manifest.json" },
                    "clip": { "type": "string", "description": "Optional animation clip name (defaults to active clip)" },
                    "sample_rate": { "type": "integer", "description": "Sample rate in Hz (default 48000)" },
                    "spectrogram_path": { "type": "string", "description": "Optional spectrogram PNG of the full timeline mix" }
                },
                "required": ["out_dir"]
            }
        }),
    ]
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

pub fn try_call_sfx_tool(engine: &SceneEngine, name: &str, args: &Value) -> Option<Value> {
    match name {
        "sfx_spec" => {
            let mut txt = SFX_COMPACT_SPEC.to_string();
            if args.get("include_presets").and_then(|v| v.as_bool()).unwrap_or(false) {
                txt.push_str("\n\n## Presets\n");
                for (n, d) in list_sfx_presets() {
                    txt.push_str(&format!("- `{}`: {}\n", n, d));
                }
            }
            Some(ok(txt))
        }
        "sfx_exec" => {
            let dsl = args.get("dsl").and_then(|v| v.as_str()).unwrap_or("");
            let out_path = args.get("out_path").and_then(|v| v.as_str()).unwrap_or("");
            if dsl.trim().is_empty() || out_path.trim().is_empty() {
                return Some(err("sfx_exec requires 'dsl' and 'out_path'".into()));
            }
            let vars = extract_vars(args);
            let parsed = match parse_sfx_dsl_with_base(dsl, None, &vars) {
                Ok(p) => p,
                Err(e) => return Some(err(format!("SFX parse error: {}", e))),
            };
            let mut sp = parsed.spec;
            if let Some(s) = args.get("seed").and_then(|v| v.as_u64()) {
                sp.seed = s;
            }
            let variations = args.get("variations").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 32) as usize;
            let jitter = args.get("jitter").and_then(|v| v.as_f64()).unwrap_or(0.08) as f32;
            let do_autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
            let bits = if args.get("bits").and_then(|v| v.as_u64()) == Some(24) {
                WavBitDepth::Pcm24
            } else {
                WavBitDepth::Pcm16
            };
            let spec_png = args.get("spectrogram_path").and_then(|v| v.as_str());

            let rendered = render_sfx_variations(&sp, variations, jitter);
            let mut outputs = Vec::new();
            let mut all_ok = true;
            for (idx, (vspec, mut buf)) in rendered.into_iter().enumerate() {
                let actions = if do_autofix { autofix_sfx_buffer(&mut buf) } else { Vec::new() };
                let rep = audit_sfx_buffer(&buf);
                if !rep.ok {
                    all_ok = false;
                }
                let target = variation_path(out_path, idx, variations);
                ensure_parent_dir(&target);
                let bytes = encode_wav(&buf, bits);
                if let Err(e) = fs::write(&target, &bytes) {
                    return Some(err(format!("Failed writing {}: {}", target, e)));
                }
                if idx == 0 {
                    if let Some(spng) = spec_png {
                        ensure_parent_dir(spng);
                        let png = render_spectrogram_png(&buf, 720, 360);
                        if let Err(e) = fs::write(spng, &png) {
                            return Some(err(format!("Failed writing spectrogram {}: {}", spng, e)));
                        }
                    }
                }
                outputs.push(json!({
                    "file": target,
                    "bytes": bytes.len(),
                    "seed": vspec.seed,
                    "autofix_actions": actions,
                    "audit": rep
                }));
            }
            Some(ok(serde_json::to_string_pretty(&json!({
                "ok": all_ok,
                "name": sp.name,
                "warnings": parsed.warnings,
                "spectrogram": spec_png,
                "outputs": outputs
            }))
            .unwrap_or_default()))
        }
        "sfx_audit" => {
            let mut buf = if let Some(p) = args.get("path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let bytes = match fs::read(p) {
                    Ok(b) => b,
                    Err(e) => return Some(err(format!("Failed reading {}: {}", p, e))),
                };
                match decode_wav(&bytes) {
                    Ok(b) => b,
                    Err(e) => return Some(err(format!("WAV decode error: {}", e))),
                }
            } else if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let vars = extract_vars(args);
                match parse_sfx_dsl_with_base(dsl, None, &vars) {
                    Ok(p) => render_sfx_spec(&p.spec),
                    Err(e) => return Some(err(format!("SFX parse error: {}", e))),
                }
            } else {
                return Some(err("sfx_audit requires 'path' (.wav) or 'dsl'".into()));
            };

            let do_autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
            let actions = if do_autofix { autofix_sfx_buffer(&mut buf) } else { Vec::new() };
            if let Some(out_p) = args.get("out_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                ensure_parent_dir(out_p);
                let bytes = encode_wav(&buf, WavBitDepth::Pcm16);
                if let Err(e) = fs::write(out_p, &bytes) {
                    return Some(err(format!("Failed writing {}: {}", out_p, e)));
                }
            }
            if let Some(spng) = args.get("spectrogram_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                ensure_parent_dir(spng);
                let png = render_spectrogram_png(&buf, 720, 360);
                if let Err(e) = fs::write(spng, &png) {
                    return Some(err(format!("Failed writing spectrogram {}: {}", spng, e)));
                }
            }
            let rep = audit_sfx_buffer(&buf);
            Some(ok(serde_json::to_string_pretty(&json!({
                "ok": rep.ok,
                "autofix_actions": actions,
                "audit": rep
            }))
            .unwrap_or_default()))
        }
        "sfx_sync" => {
            let out_dir = args.get("out_dir").and_then(|v| v.as_str()).unwrap_or("");
            if out_dir.trim().is_empty() {
                return Some(err("sfx_sync requires 'out_dir'".into()));
            }
            let clip = args.get("clip").and_then(|v| v.as_str());
            let sr = args.get("sample_rate").and_then(|v| v.as_u64()).unwrap_or(48000) as u32;
            let res = match render_scene_sfx_timeline(engine, clip, sr) {
                Ok(r) => r,
                Err(e) => return Some(err(format!("sfx_sync failed: {}", e))),
            };
            let dir = Path::new(out_dir);
            if let Err(e) = fs::create_dir_all(dir) {
                return Some(err(format!("Failed creating {}: {}", dir.display(), e)));
            }
            for (snd, buf) in &res.individual {
                let p = dir.join(format!("{}.wav", snd));
                let _ = fs::write(&p, encode_wav(buf, WavBitDepth::Pcm16));
            }
            let mix_p = dir.join("timeline_mix.wav");
            if let Err(e) = fs::write(&mix_p, encode_wav(&res.mix, WavBitDepth::Pcm16)) {
                return Some(err(format!("Failed writing {}: {}", mix_p.display(), e)));
            }
            let manifest_json = serde_json::to_string_pretty(&res.manifest).unwrap_or_default();
            let _ = fs::write(dir.join("sfx_manifest.json"), &manifest_json);
            if let Some(spng) = args.get("spectrogram_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                ensure_parent_dir(spng);
                let _ = fs::write(spng, render_spectrogram_png(&res.mix, 800, 360));
            }
            Some(ok(manifest_json))
        }
        _ => None,
    }
}
