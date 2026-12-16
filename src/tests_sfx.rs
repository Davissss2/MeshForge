use crate::mcp::handle_rpc_line_with_profile;
use crate::scene::SceneEngine;
use crate::sfx::{
    audit_sfx_buffer, autofix_sfx_buffer, decode_wav, encode_wav, get_sfx_preset_dsl,
    list_sfx_presets, parse_sfx_dsl_with_base, render_scene_sfx_timeline, render_sfx_dsl_with_base,
    render_sfx_variations, render_spectrogram_png, AudioBuffer, WavBitDepth,
};

#[test]
fn sfx_all_presets_synthesize_and_pass_audit() {
    let presets = list_sfx_presets();
    assert!(presets.len() >= 30, "expected >= 30 SFX presets");
    for (name, _desc) in presets {
        let dsl = get_sfx_preset_dsl(name).expect("preset dsl missing");
        let (spec, buf) = render_sfx_dsl_with_base(dsl, None, &[], None)
            .unwrap_or_else(|e| panic!("preset '{}' failed: {}", name, e));
        assert_eq!(spec.name, name);
        assert!(buf.frames() > 500, "preset '{}' too short", name);
        let rep = audit_sfx_buffer(&buf);
        assert!(
            rep.ok,
            "preset '{}' failed numeric audio audit: {:?} (peak={}, rms={}, dc={}, lead={}ms)",
            name, rep.issues, rep.peak_dbfs, rep.rms_dbfs, rep.dc_offset, rep.lead_silence_ms
        );
        assert_eq!(rep.clipping_samples, 0, "preset '{}' clipped", name);
    }
}

#[test]
fn sfx_layer1_all_oscillators_and_fx_chain() {
    let dsl = r#"
        param base_f = 180
        sfx custom_spell dur=0.55 sr=48000 ch=2 seed=99
        layer sine f=$base_f->48 gain=0.8 env=0.002,0.14,0,0.18 dist=2.0
        layer tri f=320->640 lfo=9,0.2,amp gain=0.35 pan=-0.3
        layer saw f=260->130 lp=2400->500,1.4 gain=0.30 pan=0.3
        layer sq f=110 gain=0.20 crush=6,3
        layer pulse f=220 pw=0.25 gain=0.20
        layer fm f=520->140 fm=2.3,5.0,0.12 fold=1.4 gain=0.40
        layer ring f=400 fm=1.7,1.0,0.2 gain=0.20
        layer noise:white bp=1800,1.8 gain=0.25
        layer noise:pink hp=250 lp=4000->900 gain=0.35
        layer noise:brown lp=600 gain=0.35
        layer noise:crackle density=300 hp=1200 gain=0.30
        layer karplus f=440 damp=0.28 gain=0.35
        layer modal freqs=980,1740,2910 decay=0.22 gain=0.35
        fx delay 55,0.25,0.18
        fx reverb 0.45,0.4,0.20
        fx comp -12,4,3,60,2
        dc
        limiter -0.5
        norm -1.0
    "#;
    let vars = vec![("base_f".to_string(), "210".to_string())];
    let (spec, buf) = render_sfx_dsl_with_base(dsl, None, &vars, None).expect("custom spell render");
    assert_eq!(spec.layers.len(), 13);
    assert!((spec.layers[0].freq_start - 210.0).abs() < 0.01);
    let rep = audit_sfx_buffer(&buf);
    assert!(rep.ok, "custom spell audit failed: {:?}", rep.issues);
    assert!(rep.spectral_centroid_hz > 100.0);
    let sum_bands = rep.band_energy.sub_pct
        + rep.band_energy.low_pct
        + rep.band_energy.mid_pct
        + rep.band_energy.high_pct;
    assert!((sum_bands - 100.0).abs() < 1.5, "band pct sum={}", sum_bands);
}

#[test]
fn sfx_wav_roundtrip_16_and_24_bit() {
    let (_spec, buf) = render_sfx_dsl_with_base("ui_confirm", None, &[], Some(7)).unwrap();
    for depth in [WavBitDepth::Pcm16, WavBitDepth::Pcm24] {
        let bytes = encode_wav(&buf, depth);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        let dec = decode_wav(&bytes).expect("decode wav");
        assert_eq!(dec.sample_rate, buf.sample_rate);
        assert_eq!(dec.channels, buf.channels);
        assert_eq!(dec.samples.len(), buf.samples.len());
        let max_err = buf
            .samples
            .iter()
            .zip(dec.samples.iter())
            .fold(0.0f32, |m, (&a, &b)| m.max((a - b).abs()));
        let tol = if depth == WavBitDepth::Pcm24 { 1e-4 } else { 1e-3 };
        assert!(max_err < tol, "depth {:?} max_err={}", depth, max_err);
    }
}

#[test]
fn sfx_audit_detects_and_autofixes_clipping_dc_and_silence() {
    let sr = 48000u32;
    let mut buf = AudioBuffer::new(sr, 1, sr as usize);
    // 150ms leading silence + loud clipping sine with heavy DC offset
    let start = (sr as f32 * 0.15) as usize;
    let end = (sr as f32 * 0.55) as usize;
    for i in start..end {
        let t = (i - start) as f32 / sr as f32;
        buf.samples[i] = 0.25 + 1.8 * (std::f32::consts::TAU * 440.0 * t).sin();
    }
    let before = audit_sfx_buffer(&buf);
    assert!(!before.ok);
    assert!(before.clipping_samples > 100);
    assert!(before.dc_offset.abs() > 0.02);
    assert!(before.lead_silence_ms > 100.0);

    let actions = autofix_sfx_buffer(&mut buf);
    assert!(!actions.is_empty());
    let after = audit_sfx_buffer(&buf);
    assert!(after.ok, "autofix did not clear issues: {:?}", after.issues);
    assert_eq!(after.clipping_samples, 0);
    assert!(after.dc_offset.abs() < 0.01);
    assert!(after.lead_silence_ms < 25.0);
}

#[test]
fn sfx_variations_and_spectrogram_png() {
    let parsed = parse_sfx_dsl_with_base("slash dur=0.4", None, &[]).unwrap();
    let vars = render_sfx_variations(&parsed.spec, 3, 0.1);
    assert_eq!(vars.len(), 3);
    // Variation 0 and 1 must have distinct seeds & slightly different pitch scales
    assert_ne!(vars[0].0.seed, vars[1].0.seed);
    assert!((vars[0].0.pitch_scale - vars[1].0.pitch_scale).abs() > 1e-4);

    let png = render_spectrogram_png(&vars[0].1, 400, 220);
    assert!(png.len() > 2000);
    assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
}

#[test]
fn sfx_scene_timeline_sync_with_custom_def_and_hitstop() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"
        clip strike dur=1.2
        sfx_def arcane_boom "sfx arcane_boom dur=0.45 | layer sine f=240->42 dist=3 | layer modal freqs=1100,2200 decay=0.18 | dc | norm -1"
        sfx 0.15 sword_whoosh vol=0.9 pan=-0.2
        hitstop strike 0.30 0.10 0.10
        sfx 0.40 arcane_boom vol=1.0 pan=0.15
        event strike 0.75 play_sfx land_impact
        "#,
    );
    assert!(rep.errors.is_empty(), "scene exec errors: {:?}", rep.errors);

    let tl = render_scene_sfx_timeline(&eng, Some("strike"), 48000).expect("timeline sync");
    assert_eq!(tl.manifest.cues.len(), 3);
    assert_eq!(tl.individual.len(), 3);
    assert_eq!(tl.manifest.cues[0].source, "preset");
    assert_eq!(tl.manifest.cues[1].source, "scene_sfx_def");
    // Cue at 0.40 occurs after hitstop (0.30..0.40, scale=0.10 -> +0.09s real wall time)
    assert!(
        tl.manifest.cues[1].time_s > 0.45,
        "expected hitstop time dilation, got {}",
        tl.manifest.cues[1].time_s
    );
    assert_eq!(tl.manifest.mix_audit.clipping_samples, 0);
}

#[test]
fn sfx_mcp_tools_and_profile() {
    let mut eng = SceneEngine::empty();
    let list_req = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;
    let resp = handle_rpc_line_with_profile(&mut eng, None, "sfx", list_req).unwrap();
    let names: Vec<String> = resp["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str().map(|s| s.to_string()))
        .collect();
    assert!(names.contains(&"sfx_spec".to_string()));
    assert!(names.contains(&"sfx_exec".to_string()));
    assert!(names.contains(&"sfx_audit".to_string()));
    assert!(names.contains(&"sfx_sync".to_string()));
    assert_eq!(names.len(), 4);

    let audit_req = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"sfx_audit","arguments":{"dsl":"coin"}}}"#;
    let aresp = handle_rpc_line_with_profile(&mut eng, None, "sfx", audit_req).unwrap();
    let text = aresp["result"]["content"][0]["text"].as_str().unwrap();
    let parsed: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(parsed["ok"], true);
}

#[test]
fn sfx_loopable_ambient_presets_seamless_and_ratchet() {
    use crate::sfx::{parse_sfx_dsl, render_sfx_spec};
    // 1. Default ocean_waves header is 16s loopable stereo
    let ocean_spec = parse_sfx_dsl("ocean_waves").expect("parse ocean_waves").spec;
    assert!((ocean_spec.duration_s - 16.0).abs() < 0.01, "expected 16s default ocean_waves, got {}", ocean_spec.duration_s);

    // 2. All 4 loopable ambient presets render cleanly with guaranteed loop_seam_delta < 0.001
    for preset in ["ocean_waves", "coastal_breeze", "rain", "forest_wind"] {
        let dsl = format!("{} dur=1.5 sr=22050 loop=0.35", preset);
        let parsed = parse_sfx_dsl(&dsl).expect(preset);
        let buf = render_sfx_spec(&parsed.spec);
        let rep = audit_sfx_buffer(&buf);
        assert!(rep.ok, "preset {} failed audit: {:?}", preset, rep.issues);
        assert!(
            rep.loop_seam_delta < 0.001,
            "preset {} loop seam {} >= 0.001!",
            preset,
            rep.loop_seam_delta
        );
    }

    // 3. Organic bird_call/seagull_call & mechanical_ratchet/reel_drag presets + pure-Rust spectral FFT
    for preset in ["bird_call", "seagull_call", "mechanical_ratchet", "reel_drag"] {
        let dsl = format!("{} sr=22050", preset);
        let parsed = parse_sfx_dsl(&dsl).expect(preset);
        let buf = render_sfx_spec(&parsed.spec);
        let rep = audit_sfx_buffer(&buf);
        assert!(rep.ok, "preset {} failed audit: {:?}", preset, rep.issues);
        assert!(rep.peak_dbfs > -12.0 && rep.clipping_samples == 0);
    }
}
