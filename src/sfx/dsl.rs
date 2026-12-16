use std::collections::HashMap;
use std::path::Path;

use super::presets::get_sfx_preset_dsl;
use super::{
    AdsrSpec, FilterKind, FilterStage, LfoSpec, LfoTarget, MasterFx, OscKind, SfxLayer, SfxSpec,
};
use crate::scene::include::resolve_includes;

#[derive(Clone, Debug)]
pub struct SfxParseResult {
    pub spec: SfxSpec,
    pub warnings: Vec<String>,
}

pub fn parse_sfx_dsl(src: &str) -> Result<SfxParseResult, String> {
    parse_sfx_dsl_with_base(src, None, &[])
}

pub fn parse_sfx_dsl_with_base(
    src: &str,
    base_dir: Option<&Path>,
    cli_vars: &[(String, String)],
) -> Result<SfxParseResult, String> {
    parse_sfx_dsl_inner(src, base_dir, cli_vars, true)
}

fn parse_sfx_dsl_inner(
    src: &str,
    base_dir: Option<&Path>,
    cli_vars: &[(String, String)],
    allow_preset_header: bool,
) -> Result<SfxParseResult, String> {
    let expanded = resolve_includes(src.trim_start_matches('\u{feff}'), base_dir, false)?;
    let mut vars: HashMap<String, String> = HashMap::new();
    for (k, v) in cli_vars {
        let key = k.trim().trim_start_matches('$').to_string();
        if !key.is_empty() {
            vars.insert(key, v.trim().to_string());
        }
    }

    let mut spec = SfxSpec::default();
    let mut warnings = Vec::new();
    let mut loaded_preset_header = false;

    // Split by newlines, strip `#` comments, then split by `|`
    let mut commands: Vec<String> = Vec::new();
    for raw_line in expanded.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        // Keep param/let lines intact; split DSL pipeline segments by `|`
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("param ") || lower.starts_with("let ") || lower.starts_with("let? ") {
            commands.push(line.to_string());
        } else {
            for part in line.split('|') {
                let p = part.trim();
                if !p.is_empty() {
                    commands.push(p.to_string());
                }
            }
        }
    }

    let has_explicit_layers = commands.iter().any(|c| {
        let h = c.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        h == "layer" || h == "osc"
    });

    for cmd_raw in commands {
        // Variable declarations before `$var` expansion on their LHS
        let trimmed = cmd_raw.trim();
        if let Some((is_default, rest)) = parse_var_decl_prefix(trimmed) {
            if let Some((k, v)) = rest.split_once('=') {
                let key = k.trim().trim_start_matches('$').to_string();
                let val = substitute_vars(v.trim(), &vars);
                if !key.is_empty() && (!is_default || !vars.contains_key(&key)) {
                    vars.insert(key, val);
                }
                continue;
            }
        }

        let cmd = substitute_vars(trimmed, &vars);
        let toks: Vec<&str> = cmd.split_whitespace().collect();
        if toks.is_empty() {
            continue;
        }
        let head = toks[0].to_ascii_lowercase();
        match head.as_str() {
            "sfx" => {
                if let Some(&name) = toks.get(1) {
                    // Only treat `sfx <presetName>` as a preset shorthand if no explicit `layer` commands exist
                    if allow_preset_header && !has_explicit_layers && !loaded_preset_header && spec.layers.is_empty() {
                        if let Some(p_dsl) = get_sfx_preset_dsl(name) {
                            let base = parse_sfx_dsl_inner(p_dsl, None, &[], false)?;
                            spec = base.spec;
                            loaded_preset_header = true;
                        }
                    }
                    spec.name = name.to_string();
                }
                apply_header_kv(&mut spec, &toks[2..]);
            }
            "preset" => {
                let pname = toks.get(1).ok_or("usage: preset <name> [overrides...]")?;
                let p_dsl = get_sfx_preset_dsl(pname)
                    .ok_or_else(|| format!("Unknown SFX preset '{}'", pname))?;
                let base = parse_sfx_dsl_inner(p_dsl, None, &[], false)?;
                spec = base.spec;
                loaded_preset_header = true;
                apply_header_kv(&mut spec, &toks[2..]);
            }
            "layer" | "osc" => {
                let layer = parse_layer(&toks[1..], spec.layers.len() as u64, &mut warnings)?;
                spec.layers.push(layer);
            }
            "mix" | "add_preset" => {
                // `mix sub_punch + hit_crack + impact_tail` OR `mix slash gain=0.85 t0=0.04`
                let mut gain_mul = 1.0f32;
                let mut t_off = 0.0f32;
                let mut pnames: Vec<String> = Vec::new();
                for &tk in &toks[1..] {
                    if let Some((k, v)) = tk.split_once('=') {
                        match k.to_ascii_lowercase().as_str() {
                            "gain" | "g" | "vol" => gain_mul = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 4.0),
                            "t0" | "delay" | "at" => t_off = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                            _ => {}
                        }
                    } else {
                        for part in tk.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                            pnames.push(part.to_string());
                        }
                    }
                }
                if pnames.is_empty() {
                    return Err("usage: mix <preset1> [+ <preset2> ...] [gain=1.0] [t0=0.0]".into());
                }
                for pname in pnames {
                    let p_dsl = get_sfx_preset_dsl(&pname)
                        .ok_or_else(|| format!("Unknown SFX preset '{}' in mix", pname))?;
                    let sub = parse_sfx_dsl_inner(p_dsl, None, &[], false)?;
                    let sub_end = t_off + sub.spec.duration_s;
                    if sub_end > spec.duration_s {
                        spec.duration_s = sub_end;
                    }
                    for mut l in sub.spec.layers {
                        l.t0 += t_off;
                        l.gain = (l.gain * gain_mul).clamp(0.0, 4.0);
                        spec.layers.push(l);
                    }
                    if spec.master_fx.is_empty() {
                        spec.master_fx.extend(sub.spec.master_fx);
                    }
                }
            }
            "fx" => {
                if let Some(fx) = parse_master_fx(&toks[1..], &mut warnings)? {
                    spec.master_fx.push(fx);
                }
            }
            "limiter" | "norm" | "normalize" | "dc" | "dc_block" | "trim" | "fade"
            | "loop" | "loop_seam" | "seamless" | "spectral" | "fft"
            | "reverb" | "delay" | "comp" | "dist" | "fold" | "crush" | "bitcrush"
            | "lp" | "hp" | "bp" | "notch" | "peak" => {
                if let Some(fx) = parse_master_fx(&toks[0..], &mut warnings)? {
                    spec.master_fx.push(fx);
                }
            }
            _ => {
                // Allow bare preset name with optional overrides, e.g. `slash dur=0.5 pitch=0.9`
                if allow_preset_header && spec.layers.is_empty() {
                    if let Some(p_dsl) = get_sfx_preset_dsl(&head) {
                        let base = parse_sfx_dsl_inner(p_dsl, None, &[], false)?;
                        spec = base.spec;
                        loaded_preset_header = true;
                        apply_header_kv(&mut spec, &toks[1..]);
                        continue;
                    }
                }
                warnings.push(format!("Ignored unknown SFX command '{}'", toks[0]));
            }
        }
    }

    if spec.layers.is_empty() {
        return Err("SFX spec has no sound layers (use `layer <osc> ...` or a preset name like `slash`)".into());
    }
    Ok(SfxParseResult { spec, warnings })
}

fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(idx) => &line[..idx],
        None => line,
    }
}

fn parse_var_decl_prefix(line: &str) -> Option<(bool, &str)> {
    let l = line.trim_start();
    if let Some(r) = l.strip_prefix("param ").or_else(|| l.strip_prefix("let? ")) {
        return Some((true, r));
    }
    if let Some(r) = l.strip_prefix("let ") {
        return Some((false, r));
    }
    None
}

fn substitute_vars(s: &str, vars: &HashMap<String, String>) -> String {
    if !s.contains('$') || vars.is_empty() {
        return s.to_string();
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
            {
                end += 1;
            }
            if end > start {
                let key = &s[start..end];
                if let Some(val) = vars.get(key) {
                    out.push_str(val);
                    i = end;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn apply_header_kv(spec: &mut SfxSpec, toks: &[&str]) {
    for &t in toks {
        if let Some((k, v)) = t.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "dur" | "duration" => {
                    if let Ok(d) = v.parse::<f32>() {
                        spec.duration_s = d.clamp(0.01, 60.0);
                    }
                }
                "sr" | "rate" => {
                    if let Ok(r) = v.parse::<u32>() {
                        spec.sample_rate = r.clamp(8000, 96000);
                    }
                }
                "ch" | "channels" => {
                    if let Ok(c) = v.parse::<u16>() {
                        spec.channels = c.clamp(1, 2);
                    }
                }
                "seed" => {
                    if let Ok(s) = v.parse::<u64>() {
                        spec.seed = s;
                    }
                }
                "pitch" | "pitch_scale" => {
                    if let Ok(p) = v.parse::<f32>() {
                        spec.pitch_scale = p.clamp(0.1, 8.0);
                    }
                }
                "loop" | "seamless" | "xfade" => {
                    let xf = if v.eq_ignore_ascii_case("true") || v == "1" {
                        (spec.duration_s * 0.14).clamp(0.15, 2.5)
                    } else if v.eq_ignore_ascii_case("false") || v == "0" {
                        spec.master_fx.retain(|m| !matches!(m, MasterFx::LoopSeam { .. }));
                        0.0
                    } else {
                        v.parse::<f32>().unwrap_or(1.5).clamp(0.02, 8.0)
                    };
                    if xf > 0.0 {
                        if let Some(MasterFx::LoopSeam { xfade_s }) = spec
                            .master_fx
                            .iter_mut()
                            .find(|m| matches!(m, MasterFx::LoopSeam { .. }))
                        {
                            *xfade_s = xf;
                        } else {
                            spec.master_fx.push(MasterFx::LoopSeam { xfade_s: xf });
                        }
                    }
                }
                "name" => spec.name = v.to_string(),
                _ => {}
            }
        }
    }
}

fn parse_osc(tok: &str) -> Result<OscKind, String> {
    match tok.to_ascii_lowercase().as_str() {
        "sine" | "sin" | "sub" => Ok(OscKind::Sine),
        "tri" | "triangle" => Ok(OscKind::Tri),
        "saw" | "sawtooth" => Ok(OscKind::Saw),
        "sq" | "square" => Ok(OscKind::Square),
        "pulse" | "pwm" => Ok(OscKind::Pulse),
        "fm" => Ok(OscKind::Fm),
        "ring" => Ok(OscKind::Ring),
        "noise" | "noise:white" | "white" => Ok(OscKind::NoiseWhite),
        "noise:pink" | "pink" => Ok(OscKind::NoisePink),
        "noise:brown" | "brown" => Ok(OscKind::NoiseBrown),
        "noise:crackle" | "crackle" => Ok(OscKind::NoiseCrackle),
        "karplus" | "pluck" | "string" => Ok(OscKind::Karplus),
        "modal" | "metal" | "bell" => Ok(OscKind::Modal),
        "grain" | "granular" | "cloud" => Ok(OscKind::Grain),
        "ratchet" | "click_train" | "ticks" | "gear" => Ok(OscKind::Ratchet),
        _ => Err(format!("Unknown oscillator '{}'", tok)),
    }
}

fn parse_freq_curve(v: &str) -> Option<Vec<(f32, f32)>> {
    if !v.contains("->") {
        return None;
    }
    let segs: Vec<&str> = v.split("->").collect();
    if segs.len() < 3 && !v.contains('@') {
        return None;
    }
    let n = segs.len();
    let mut pts = Vec::with_capacity(n);
    for (i, seg) in segs.iter().enumerate() {
        let default_u = i as f32 / (n - 1).max(1) as f32;
        let (f_str, u_val) = if let Some((fs, us)) = seg.split_once('@') {
            (fs.trim(), us.trim().parse::<f32>().ok()?.clamp(0.0, 1.0))
        } else {
            (seg.trim(), default_u)
        };
        let hz = f_str.parse::<f32>().ok()?.max(16.0);
        pts.push((u_val, hz));
    }
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Some(pts)
}

fn parse_sweep(v: &str) -> Option<(f32, f32)> {
    if let Some((a, b)) = v.split_once("->") {
        let f0 = a.trim().parse::<f32>().ok()?;
        let f1 = b.trim().parse::<f32>().ok()?;
        Some((f0, f1))
    } else {
        let f = v.trim().parse::<f32>().ok()?;
        Some((f, f))
    }
}

fn parse_filter_stage(kind: FilterKind, v: &str) -> Option<FilterStage> {
    let parts: Vec<&str> = v.split(',').collect();
    let (f0, f1) = parse_sweep(parts.first()?)?;
    let q = parts.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.85);
    let gain_db = parts.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
    Some(FilterStage {
        kind,
        freq_start: f0.clamp(18.0, 22000.0),
        freq_end: f1.clamp(18.0, 22000.0),
        q: q.clamp(0.15, 24.0),
        gain_db,
        exp_sweep: true,
    })
}

fn parse_layer(toks: &[&str], idx: u64, warnings: &mut Vec<String>) -> Result<SfxLayer, String> {
    let osc_tok = toks.first().ok_or("layer requires oscillator kind (e.g. `layer sine f=220->55`)")?;
    let mut layer = SfxLayer {
        osc: parse_osc(osc_tok)?,
        seed_offset: idx + 1,
        ..SfxLayer::default()
    };

    for &t in &toks[1..] {
        let Some((k, v)) = t.split_once('=') else {
            warnings.push(format!("Ignored malformed layer token '{}'", t));
            continue;
        };
        match k.to_ascii_lowercase().as_str() {
            "t0" | "delay" | "start" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.t0 = x.max(0.0);
                }
            }
            "dur" | "duration" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.dur = Some(x.clamp(0.005, 30.0));
                }
            }
            "gain" | "vol" | "amp" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.gain = x.clamp(0.0, 4.0);
                }
            }
            "pan" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.pan = x.clamp(-1.0, 1.0);
                }
            }
            "width" | "stereo" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.width = x.clamp(0.0, 1.0);
                }
            }
            "unison" | "voices" => {
                if let Ok(x) = v.parse::<u8>() {
                    layer.unison = x.clamp(1, 7);
                }
            }
            "detune" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.detune_cents = x.clamp(0.0, 100.0);
                }
            }
            "rev" | "reverse" => {
                layer.reverse = v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes");
            }
            "f" | "freq" => {
                if let Some(curve) = parse_freq_curve(v) {
                    layer.freq_start = curve.first().map(|p| p.1).unwrap_or(220.0);
                    layer.freq_end = curve.last().map(|p| p.1).unwrap_or(220.0);
                    layer.freq_curve = curve;
                } else if let Some((f0, f1)) = parse_sweep(v) {
                    layer.freq_start = f0.max(16.0);
                    layer.freq_end = f1.max(16.0);
                    layer.freq_curve.clear();
                }
            }
            "freqs" | "modes" => {
                let fs: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse::<f32>().ok()).collect();
                if !fs.is_empty() {
                    layer.freq_start = fs[0];
                    layer.freq_end = fs[0];
                    layer.modal_freqs = fs;
                }
            }
            "curve" => layer.exp_pitch = !v.eq_ignore_ascii_case("lin"),
            "pw" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.pulse_width = x.clamp(0.05, 0.95);
                }
            }
            "fm" => {
                let p: Vec<f32> = v.split(',').filter_map(|s| s.parse::<f32>().ok()).collect();
                if let Some(&r) = p.first() {
                    layer.fm_ratio = r.max(0.05);
                }
                if let Some(&idx_v) = p.get(1) {
                    layer.fm_index = idx_v.clamp(0.0, 40.0);
                }
                if let Some(&dec) = p.get(2) {
                    layer.fm_decay = dec.max(0.005);
                }
            }
            "decay" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.modal_decay = x.clamp(0.01, 8.0);
                    layer.env.decay = x.clamp(0.005, 8.0);
                }
            }
            "damp" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.karplus_damp = x.clamp(0.02, 0.99);
                }
            }
            "density" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.crackle_density = x.clamp(2.0, 6000.0);
                }
            }
            "env" | "adsr" => {
                let p: Vec<f32> = v.split(',').filter_map(|s| s.parse::<f32>().ok()).collect();
                layer.env = AdsrSpec {
                    attack: p.first().copied().unwrap_or(0.004).max(0.0002),
                    decay: p.get(1).copied().unwrap_or(0.12).max(0.0005),
                    sustain: p.get(2).copied().unwrap_or(0.0).clamp(0.0, 1.0),
                    release: p.get(3).copied().unwrap_or(0.06).max(0.0005),
                    exp_decay: true,
                };
            }
            "lp" => {
                if let Some(fs) = parse_filter_stage(FilterKind::LowPass, v) {
                    layer.filters.push(fs);
                }
            }
            "hp" => {
                if let Some(fs) = parse_filter_stage(FilterKind::HighPass, v) {
                    layer.filters.push(fs);
                }
            }
            "bp" => {
                if let Some(fs) = parse_filter_stage(FilterKind::BandPass, v) {
                    layer.filters.push(fs);
                }
            }
            "notch" => {
                if let Some(fs) = parse_filter_stage(FilterKind::Notch, v) {
                    layer.filters.push(fs);
                }
            }
            "peak" => {
                if let Some(fs) = parse_filter_stage(FilterKind::Peak, v) {
                    layer.filters.push(fs);
                }
            }
            "lfo" => {
                let p: Vec<&str> = v.split(',').collect();
                let rate = p.first().and_then(|s| s.parse::<f32>().ok()).unwrap_or(8.0);
                let depth = p.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.25);
                let target = match p.get(2).map(|s| s.to_ascii_lowercase()).as_deref() {
                    Some("pitch") | Some("f") => LfoTarget::Pitch,
                    Some("filter") | Some("flt") => LfoTarget::Filter,
                    _ => LfoTarget::Amp,
                };
                layer.lfo = Some(LfoSpec {
                    rate_hz: rate.clamp(0.1, 200.0),
                    depth,
                    target,
                });
            }
            "dist" | "drive" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.dist = x.clamp(0.0, 40.0);
                }
            }
            "fold" => {
                if let Ok(x) = v.parse::<f32>() {
                    layer.fold = x.clamp(0.0, 20.0);
                }
            }
            "crush" | "bitcrush" => {
                let p: Vec<f32> = v.split(',').filter_map(|s| s.parse::<f32>().ok()).collect();
                layer.bitcrush_bits = p.first().copied().unwrap_or(6.0);
                layer.bitcrush_rate = p.get(1).copied().unwrap_or(2.0);
            }
            "duck" | "sidechain" => {
                let p: Vec<f32> = v.split(',').filter_map(|s| s.parse::<f32>().ok()).collect();
                if let Some(&src_idx) = p.first() {
                    let idx_u = src_idx.max(0.0).round() as usize;
                    let depth = p.get(1).copied().unwrap_or(0.75).clamp(0.0, 0.98);
                    let rel_ms = p.get(2).copied().unwrap_or(110.0).clamp(10.0, 2000.0);
                    layer.duck_from = Some((idx_u, depth, rel_ms));
                }
            }
            _ => warnings.push(format!("Ignored unknown layer param '{}'", k)),
        }
    }
    Ok(layer)
}

fn parse_csv_f32(toks: &[&str]) -> Vec<f32> {
    toks.iter()
        .flat_map(|t| t.split(','))
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect()
}

fn parse_master_fx(toks: &[&str], warnings: &mut Vec<String>) -> Result<Option<MasterFx>, String> {
    let Some(&kind) = toks.first() else {
        return Ok(None);
    };
    let rest = &toks[1..];
    let nums = parse_csv_f32(rest);
    let fx = match kind.to_ascii_lowercase().as_str() {
        "lp" => rest.first().and_then(|v| parse_filter_stage(FilterKind::LowPass, v)).map(MasterFx::Filter),
        "hp" => rest.first().and_then(|v| parse_filter_stage(FilterKind::HighPass, v)).map(MasterFx::Filter),
        "bp" => rest.first().and_then(|v| parse_filter_stage(FilterKind::BandPass, v)).map(MasterFx::Filter),
        "notch" => rest.first().and_then(|v| parse_filter_stage(FilterKind::Notch, v)).map(MasterFx::Filter),
        "peak" => rest.first().and_then(|v| parse_filter_stage(FilterKind::Peak, v)).map(MasterFx::Filter),
        "dist" | "drive" => Some(MasterFx::Dist {
            drive: nums.first().copied().unwrap_or(2.5),
            mix: nums.get(1).copied().unwrap_or(1.0),
        }),
        "fold" => Some(MasterFx::Fold {
            drive: nums.first().copied().unwrap_or(2.0),
            mix: nums.get(1).copied().unwrap_or(1.0),
        }),
        "crush" | "bitcrush" => Some(MasterFx::Bitcrush {
            bits: nums.first().copied().unwrap_or(6.0),
            rate_div: nums.get(1).copied().unwrap_or(2.0),
        }),
        "delay" | "echo" => Some(MasterFx::Delay {
            time_ms: nums.first().copied().unwrap_or(95.0),
            feedback: nums.get(1).copied().unwrap_or(0.35),
            mix: nums.get(2).copied().unwrap_or(0.28),
        }),
        "chorus" | "flange" => Some(MasterFx::Chorus {
            rate_hz: nums.first().copied().unwrap_or(1.4).clamp(0.05, 16.0),
            depth_ms: nums.get(1).copied().unwrap_or(4.5).clamp(0.2, 24.0),
            mix: nums.get(2).copied().unwrap_or(0.45).clamp(0.0, 1.0),
        }),
        "reverb" | "verb" => Some(MasterFx::Reverb {
            room: nums.first().copied().unwrap_or(0.55),
            damp: nums.get(1).copied().unwrap_or(0.45),
            mix: nums.get(2).copied().unwrap_or(0.24),
        }),
        "comp" => Some(MasterFx::Comp {
            thresh_db: nums.first().copied().unwrap_or(-12.0),
            ratio: nums.get(1).copied().unwrap_or(4.0),
            attack_ms: nums.get(2).copied().unwrap_or(4.0),
            release_ms: nums.get(3).copied().unwrap_or(65.0),
            makeup_db: nums.get(4).copied().unwrap_or(2.5),
        }),
        "limiter" | "limit" => Some(MasterFx::Limiter {
            ceiling_db: nums.first().copied().unwrap_or(-0.5),
        }),
        "norm" | "normalize" => Some(MasterFx::Normalize {
            target_db: nums.first().copied().unwrap_or(-1.0),
        }),
        "dc" | "dc_block" => Some(MasterFx::DcBlock),
        "trim" => Some(MasterFx::Trim {
            thresh_db: nums.first().copied().unwrap_or(-55.0),
            pad_ms: nums.get(1).copied().unwrap_or(10.0),
        }),
        "fade" => Some(MasterFx::Fade {
            in_ms: nums.first().copied().unwrap_or(3.0),
            out_ms: nums.get(1).copied().unwrap_or(15.0),
        }),
        "loop" | "loop_seam" | "seamless" => Some(MasterFx::LoopSeam {
            xfade_s: nums.first().copied().unwrap_or(1.5).clamp(0.02, 8.0),
        }),
        "spectral" | "fft" => Some(MasterFx::Spectral {
            lo_hz: nums.first().copied().unwrap_or(40.0).clamp(0.0, 22000.0),
            hi_hz: nums.get(1).copied().unwrap_or(14000.0).clamp(40.0, 24000.0),
            tilt_db: nums.get(2).copied().unwrap_or(0.0).clamp(-18.0, 18.0),
        }),
        _ => {
            warnings.push(format!("Unknown master FX '{}'", kind));
            None
        }
    };
    Ok(fx)
}
