use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use crate::mcp_roblox::ensure_parent_dir;
use crate::roblox_cloud::upload_asset_bytes;
use crate::scene::SceneEngine;
use crate::ui_maker::merge_and_write_asset_ids_luau;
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
            "description": "SFX DSL spec.",
            "inputSchema": { "type": "object", "properties": { "include_presets": { "type": "boolean" } } }
        }),
        json!({
            "name": "sfx_exec",
            "description": "Synth SFX (.wav).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dsl": { "type": "string" },
                    "layers": { "type": "array" },
                    "out_path": { "type": "string" },
                    "vars": { "type": "object" },
                    "variations": { "type": "integer" },
                    "jitter": { "type": "number" },
                    "seed": { "type": "integer" },
                    "bits": { "type": "integer" },
                    "normalize": { "type": "boolean" },
                    "autofix": { "type": "boolean" },
                    "spectrogram_path": { "type": "string" },
                    "sfx_upload": { "type": "boolean" },
                    "upload": { "type": "boolean" },
                    "asset_key": { "type": "string" },
                    "out_assets": { "type": "string" },
                    "polaris_root": { "type": "string" },
                    "api_key": { "type": "string" },
                    "env_path": { "type": "string" },
                    "creator_id": { "type": "string" },
                    "group_id": { "type": "string" },
                    "universe_id": { "type": "string" },
                    "is_group": { "type": "boolean" }
                },
                "required": ["out_path"]
            }
        }),
        json!({
            "name": "sfx_audit",
            "description": "Audit SFX audio.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "dsl": { "type": "string" },
                    "vars": { "type": "object" },
                    "autofix": { "type": "boolean" },
                    "out_path": { "type": "string" },
                    "spectrogram_path": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "sfx_sync",
            "description": "Sync timeline SFX.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out_dir": { "type": "string" },
                    "clip": { "type": "string" },
                    "sample_rate": { "type": "integer" },
                    "spectrogram_path": { "type": "string" }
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
            let layers_arr = args.get("layers").and_then(|v| v.as_array());
            let out_path = args.get("out_path").and_then(|v| v.as_str()).unwrap_or("");
            if (dsl.trim().is_empty() && layers_arr.is_none()) || out_path.trim().is_empty() {
                return Some(err("sfx_exec requires ('dsl' or 'layers') and 'out_path'".into()));
            }
            let vars = extract_vars(args);
            let mut parsed_warnings: Vec<String> = Vec::new();
            let mut sp = if !dsl.trim().is_empty() {
                match parse_sfx_dsl_with_base(dsl, None, &vars) {
                    Ok(p) => {
                        parsed_warnings.extend(p.warnings);
                        p.spec
                    }
                    Err(e) => return Some(err(format!("SFX parse error: {}", e))),
                }
            } else {
                crate::sfx::SfxSpec::default()
            };
            if let Some(larr) = layers_arr {
                for (li, item) in larr.iter().enumerate() {
                    let ldsl = item.get("dsl").or_else(|| item.get("preset")).and_then(|v| v.as_str()).or_else(|| item.as_str()).unwrap_or("");
                    if ldsl.trim().is_empty() { continue; }
                    let lgain = item.get("gain").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                    let lt0 = item.get("t0").or_else(|| item.get("delay")).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let sub = match parse_sfx_dsl_with_base(ldsl, None, &vars) {
                        Ok(p) => p,
                        Err(e) => return Some(err(format!("SFX layer[{}] parse error: {}", li, e))),
                    };
                    parsed_warnings.extend(sub.warnings);
                    if lt0 + sub.spec.duration_s > sp.duration_s {
                        sp.duration_s = lt0 + sub.spec.duration_s;
                    }
                    for mut l in sub.spec.layers {
                        l.t0 += lt0.max(0.0);
                        l.gain = (l.gain * lgain).clamp(0.0, 4.0);
                        sp.layers.push(l);
                    }
                    if sp.master_fx.is_empty() {
                        sp.master_fx.extend(sub.spec.master_fx);
                    }
                }
                if sp.name == "sfx" || sp.name.is_empty() {
                    sp.name = args.get("name").and_then(|v| v.as_str()).unwrap_or("layered_sfx").to_string();
                }
            }
            if sp.layers.is_empty() {
                return Some(err("SFX has no layers after parsing dsl/layers".into()));
            }
            if let Some(s) = args.get("seed").and_then(|v| v.as_u64()) {
                sp.seed = s;
            }
            let variations = args.get("variations").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 32) as usize;
            let jitter = args.get("jitter").and_then(|v| v.as_f64()).unwrap_or(0.08) as f32;
            let sfx_upload = args.get("sfx_upload").or_else(|| args.get("upload")).and_then(|v| v.as_bool()).unwrap_or(false);
            let normalize = args.get("normalize").and_then(|v| v.as_bool()).unwrap_or(sfx_upload || layers_arr.is_some());
            let do_autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(normalize);
            let bits = if args.get("bits").and_then(|v| v.as_u64()) == Some(24) {
                WavBitDepth::Pcm24
            } else {
                WavBitDepth::Pcm16
            };
            let spec_png = args.get("spectrogram_path").and_then(|v| v.as_str());
            let cloud_cfg = if sfx_upload {
                match crate::mcp_roblox::load_cloud_cfg(args) {
                    Ok(c) => Some(c),
                    Err(e) => return Some(err(format!("sfx_upload config error: {}", e))),
                }
            } else {
                None
            };
            let asset_key_base = args.get("asset_key").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(&sp.name).to_string();
            let mut uploaded_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let mut upload_warnings: Vec<String> = Vec::new();

            let rendered = render_sfx_variations(&sp, variations, jitter);
            let mut outputs = Vec::new();
            let mut all_ok = true;
            for (idx, (vspec, mut buf)) in rendered.into_iter().enumerate() {
                let actions = if do_autofix { autofix_sfx_buffer(&mut buf) } else { Vec::new() };
                let rep = audit_sfx_buffer(&buf);
                if !rep.ok {
                    all_ok = false;
                }
                if sfx_upload && rep.duration_s < 0.6 {
                    upload_warnings.push(format!("{} duration {:.2}s < 0.60s Roblox minimum recommendation", vspec.name, rep.duration_s));
                }
                let target = variation_path(out_path, idx, variations);
                ensure_parent_dir(&target);
                let bytes = encode_wav(&buf, bits);
                if let Err(e) = fs::write(&target, &bytes) {
                    return Some(err(format!("Failed writing {}: {}", target, e)));
                }
                let mut uploaded_url: Option<String> = None;
                let mut upload_cached = false;
                let mut upload_meta: Option<Value> = None;
                if let Some(ref cfg) = cloud_cfg {
                    let key = if variations <= 1 {
                        asset_key_base.clone()
                    } else {
                        format!("{}_{:02}", asset_key_base, idx + 1)
                    };
                    let fname = Path::new(&target).file_name().and_then(|s| s.to_str()).unwrap_or("sfx.wav");
                    match upload_asset_bytes(cfg, &key, "Audio", fname, "audio/wav", &bytes) {
                        Ok(up) => {
                            if let Some(ref w) = up.warning {
                                upload_warnings.push(w.clone());
                            }
                            uploaded_map.insert(key, up.rbx_url.clone());
                            uploaded_url = Some(up.rbx_url.clone());
                            upload_cached = up.cached;
                            upload_meta = Some(json!({
                                "asset_id": up.asset_id,
                                "audio_id": up.audio_id,
                                "creator_type": up.creator_type,
                                "creator_id": cfg.creator_id,
                                "universe_id": up.universe_id,
                                "universe_permission_status": up.universe_permission_status,
                                "moderation_state": up.moderation_state,
                                "dashboard_url": up.dashboard_url,
                                "warning": up.warning
                            }));
                        }
                        Err(e) => return Some(err(format!("sfx_upload failed for {}: {}", target, e))),
                    }
                }
                if idx == 0 {
                    let png = render_spectrogram_png(&buf, 720, 360);
                    if let Some(spng) = spec_png {
                        ensure_parent_dir(spng);
                        if let Err(e) = fs::write(spng, &png) {
                            return Some(err(format!("Failed writing spectrogram {}: {}", spng, e)));
                        }
                    }
                    crate::mcp::app_studio_live::record_live_sfx(
                        &vspec.name,
                        &target,
                        rep.duration_s,
                        rep.peak_dbfs,
                        rep.rms_dbfs,
                        rep.ok,
                        Some(&bytes),
                        Some(&png),
                        if dsl.trim().is_empty() { None } else { Some(dsl) },
                    );
                }
                outputs.push(json!({
                    "file": target,
                    "bytes": bytes.len(),
                    "seed": vspec.seed,
                    "autofix_actions": actions,
                    "audit": rep,
                    "rbx_url": uploaded_url,
                    "upload_cached": upload_cached,
                    "audio_access": upload_meta
                }));
            }
            let mut assets_luau: Option<String> = None;
            if !uploaded_map.is_empty() {
                let target_luau = args
                    .get("out_assets")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        args.get("polaris_root")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .map(|r| Path::new(r).join("src").join("shared").join("AssetIds.luau").display().to_string())
                    });
                if let Some(luau_p) = target_luau {
                    if let Err(e) = merge_and_write_asset_ids_luau(Path::new(&luau_p), &uploaded_map) {
                        return Some(err(format!("Failed updating {}: {}", luau_p, e)));
                    }
                    assets_luau = Some(luau_p);
                }
            }
            let mut all_warnings = parsed_warnings;
            all_warnings.extend(upload_warnings);
            Some(ok(serde_json::to_string_pretty(&json!({
                "ok": all_ok,
                "name": sp.name,
                "warnings": all_warnings,
                "spectrogram": spec_png,
                "assets_luau": assets_luau,
                "uploaded_assets": uploaded_map,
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
            let mix_wav = encode_wav(&res.mix, WavBitDepth::Pcm16);
            if let Err(e) = fs::write(&mix_p, &mix_wav) {
                return Some(err(format!("Failed writing {}: {}", mix_p.display(), e)));
            }
            let manifest_json = serde_json::to_string_pretty(&res.manifest).unwrap_or_default();
            let _ = fs::write(dir.join("sfx_manifest.json"), &manifest_json);
            let mix_spec_png = render_spectrogram_png(&res.mix, 800, 360);
            if let Some(spng) = args.get("spectrogram_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                ensure_parent_dir(spng);
                let _ = fs::write(spng, &mix_spec_png);
            }
            let mix_rep = audit_sfx_buffer(&res.mix);
            crate::mcp::app_studio_live::record_live_sfx(
                "timeline_mix",
                &mix_p.display().to_string(),
                mix_rep.duration_s,
                mix_rep.peak_dbfs,
                mix_rep.rms_dbfs,
                mix_rep.ok,
                Some(&mix_wav),
                Some(&mix_spec_png),
                None,
            );
            Some(ok(manifest_json))
        }
        _ => None,
    }
}
