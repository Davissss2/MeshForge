use crate::math::Vec3;
use crate::render::{render_png_ex, render_rgba_with_cam_ex};
use crate::scene::SceneEngine;
use crate::sfx::AudioBuffer;
use crate::textures::{generate_texture_maps, TextureRecipe};
use crate::video::avi::mux_mjpeg_avi;
use crate::video::jpeg::encode_jpeg_rgba;
use crate::video::sequencer::{apply_transition_rgba, eval_cam_path, parse_cam_path_cmd};

#[test]
fn test_avi_mjpeg_with_pcm_wav_container_is_valid() {
    let (w, h) = (32u32, 24u32);
    let mut frames_jpg = Vec::new();
    for fi in 0..4u8 {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 40 + fi * 40;
            px[1] = 120;
            px[2] = 200u8.saturating_sub(fi * 30);
            px[3] = 255;
        }
        let jpg = encode_jpeg_rgba(&rgba, w, h, 88);
        assert_eq!(&jpg[0..2], &[0xFF, 0xD8], "JPEG SOI marker missing");
        assert_eq!(&jpg[jpg.len() - 2..], &[0xFF, 0xD9], "JPEG EOI marker missing");
        frames_jpg.push(jpg);
    }

    let mut audio = AudioBuffer::new(24000, 2, 4800);
    for (i, s) in audio.samples.iter_mut().enumerate() {
        *s = ((i as f32) * 0.05).sin() * 0.4;
    }

    let avi = mux_mjpeg_avi(&frames_jpg, w, h, 24, Some(&audio));
    assert_eq!(&avi[0..4], b"RIFF", "RIFF header missing");
    assert_eq!(&avi[8..12], b"AVI ", "AVI FourCC missing");
    let riff_sz = u32::from_le_bytes([avi[4], avi[5], avi[6], avi[7]]) as usize;
    assert_eq!(riff_sz + 8, avi.len(), "RIFF payload size mismatch");

    // Verify presence of mandatory video+audio headers, movi chunks & idx1 seek table
    assert!(avi.windows(4).any(|w| w == b"avih"), "avih missing");
    assert!(avi.windows(4).any(|w| w == b"vids"), "vids stream missing");
    assert!(avi.windows(4).any(|w| w == b"MJPG"), "MJPG codec tag missing");
    assert!(avi.windows(4).any(|w| w == b"auds"), "auds audio stream missing");
    assert!(avi.windows(4).any(|w| w == b"00dc"), "00dc video chunk missing");
    assert!(avi.windows(4).any(|w| w == b"01wb"), "01wb audio chunk missing");
    assert!(avi.windows(4).any(|w| w == b"idx1"), "idx1 index chunk missing");
}

#[test]
fn test_cam_path_catmull_rom_and_timed_shots() {
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"
        cam_path "0,2,10|10,4,0|0,6,-10|-10,4,0" target="0,1,0|0,1.5,0|0,2,0|0,1,0" t0=0 t1=4.0 ease=smooth fov=42 roll=3
        "#,
    );
    assert!(rep.errors.is_empty(), "cam_path DSL errors: {:?}", rep.errors);
    assert_eq!(eng.state.cam_paths.len(), 1);

    let (p0, t0, fov0, roll0) = eng.resolved_camera_full_at(0.0);
    let (pm, tm, _, _) = eng.resolved_camera_full_at(2.0);
    let (p1, _, _, _) = eng.resolved_camera_full_at(4.0);
    assert!((p0 - Vec3::new(0.0, 2.0, 10.0)).len() < 1e-3);
    assert!((p1 - Vec3::new(-10.0, 4.0, 0.0)).len() < 1e-3);
    assert!(pm.y > 4.0, "Midpoint should rise smoothly along spline: {:?}", pm);
    assert!((t0 - Vec3::new(0.0, 1.0, 0.0)).len() < 1e-3);
    assert!(tm.y > 1.3 && tm.y < 2.1);
    assert!((fov0 - 42.0).abs() < 1e-3);
    assert!((roll0 - 3.0).abs() < 1e-3);

    // Verify continuity (no jumps between adjacent samples)
    let mut prev = p0;
    for step in 1..=20 {
        let cur = eng.resolved_camera_full_at(step as f32 * 0.2).0;
        assert!((cur - prev).len() < 4.5, "Jump detected along cam_path at step {}", step);
        prev = cur;
    }

    // Verify timed multi-camera cuts override cam_path cleanly
    let rep2 = eng.exec(
        r#"
        shot intro t=0.0..1.5 cam=@0,3,8 -> 0,1,0 fov=48 trans=fade:0.3
        shot hero  t=1.5..3.0 cam=@5,2,5 -> 0,1.5,0 fov=36 roll=-4 trans=flash:0.15
        "#,
    );
    assert!(rep2.errors.is_empty(), "shot DSL errors: {:?}", rep2.errors);
    assert_eq!(eng.state.shots.len(), 2);
    let (si_p, _, si_fov, _) = eng.resolved_camera_full_at(0.5);
    assert!((si_p - Vec3::new(0.0, 3.0, 8.0)).len() < 1e-3);
    assert!((si_fov - 48.0).abs() < 1e-3);
    let (sh_p, _, sh_fov, sh_roll) = eng.resolved_camera_full_at(2.0);
    assert!((sh_p - Vec3::new(5.0, 2.0, 5.0)).len() < 1e-3);
    assert!((sh_fov - 36.0).abs() < 1e-3);
    assert!((sh_roll - (-4.0)).abs() < 1e-3);

    // Direct parser + transition sanity
    let parsed = parse_cam_path_cmd(&[
        "0,0,0|2,2,0|4,0,0".into(),
        "t0=0".into(),
        "t1=2".into(),
    ])
    .unwrap()
    .unwrap();
    let mid = eval_cam_path(&parsed, 1.0).0;
    assert!((mid.x - 2.0).abs() < 0.05 && (mid.y - 2.0).abs() < 0.05);

    let mut frame = vec![100u8; 16];
    apply_transition_rgba(&mut frame, None, "flash", 0.0);
    assert_eq!(frame[0], 255, "Flash transition at t=0 must peak white");
}

#[test]
fn test_csm_large_world_shadow_visibility_without_peter_panning() {
    // 400u city-scale scene with a 12u tower casting a shadow directly beside its base
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"
        env day bounce=#8a8a8e
        light sun dir @12,18,6 c=#fff4e0 i=1.8
        mat ground #d8d8dc r=0.85
        mat tower #505866 r=0.7
        plane city_floor 420 420 @0,0,0 m=ground
        box north_edge 20 8 20 @0,4,-180 m=tower
        box south_edge 20 8 20 @0,4,180 m=tower
        box hero_tower 4 14 4 @0,7,0 m=tower
        cam @0,14,18 -> 0,2,0 fov=45
        "#,
    );
    assert!(rep.errors.is_empty(), "CSM test DSL errors: {:?}", rep.errors);

    // Render top-angled view over the tower base; pixels on the shadowed side (-X,-Z, upper-left) must be clearly darker than sunlit side (+X,+Z, lower-right)
    let rgba = render_rgba_with_cam_ex(
        &eng,
        160,
        120,
        Vec3::new(0.0, 18.0, 14.0),
        Vec3::new(0.0, 0.5, 0.0),
        45.0,
        false,
        128,
        512,
    );
    // Measure shadowed ground band behind tower base (-X,-Z -> left/upper-left of screen) vs sunlit ground (+X -> right of screen)
    let mut shadow_lums: Vec<u32> = Vec::new();
    let mut lit_lums: Vec<u32> = Vec::new();
    for y in 30..75 {
        for x in 25..72 {
            let p = (y * 160 + x) * 4;
            shadow_lums.push(rgba[p] as u32 * 3 + rgba[p + 1] as u32 * 6 + rgba[p + 2] as u32);
        }
    }
    for y in 40..95 {
        for x in 100..145 {
            let p = (y * 160 + x) * 4;
            lit_lums.push(rgba[p] as u32 * 3 + rgba[p + 1] as u32 * 6 + rgba[p + 2] as u32);
        }
    }
    let lit_avg = lit_lums.iter().sum::<u32>() / lit_lums.len().max(1) as u32;
    let dark_thr = (lit_avg * 78) / 100; // clearly shadowed ground (>22% darker than sunlit ground)
    let dark_shadow_px = shadow_lums.iter().filter(|&&l| l < dark_thr).count();
    let min_shadow = shadow_lums.iter().copied().min().unwrap_or(2550);
    assert!(
        dark_shadow_px > 60 && lit_avg > 1500 && min_shadow + 350 < lit_avg,
        "Expected crisp CSM contact shadow + sunlit ground in 400u world (shadow_px={}, min_shadow={}, lit_avg={}, thr={})",
        dark_shadow_px,
        min_shadow,
        lit_avg,
        dark_thr
    );
}

#[test]
fn test_anti_moire_mip_filter_reduces_high_frequency_variance() {
    let rec = TextureRecipe::parse("ashlar_stone:#9a9690,#524e48,s=8,b=0.9,res=256");
    let tm = generate_texture_maps(&rec);
    let mips = crate::render::tex_filter::TexMipChain::build(&tm);
    assert!(!mips.levels.is_empty(), "Mip chain must generate downsampled levels");

    // Sample 64 points across UV at lod=0 vs lod=4 (aerial view) and verify high-freq variance drops dramatically
    let mut v0 = Vec::with_capacity(64);
    let mut v4 = Vec::with_capacity(64);
    for i in 0..64 {
        let u = (i as f32 * 0.373) % 1.0;
        let v = (i as f32 * 0.619) % 1.0;
        let (c0, _) = crate::render::tex_filter::sample_trilinear_rgb_r(&tm, Some(&mips), u, v, 0.0);
        let (c4, _) = crate::render::tex_filter::sample_trilinear_rgb_r(&tm, Some(&mips), u, v, 4.0);
        v0.push(c0[0] * 0.299 + c0[1] * 0.587 + c0[2] * 0.114);
        v4.push(c4[0] * 0.299 + c4[1] * 0.587 + c4[2] * 0.114);
    }
    let variance = |xs: &[f32]| -> f32 {
        let mean = xs.iter().sum::<f32>() / xs.len() as f32;
        xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / xs.len() as f32
    };
    let var0 = variance(&v0);
    let var4 = variance(&v4);
    assert!(
        var4 < var0 * 0.65,
        "Trilinear mip filtering must suppress high-frequency aerial aliasing (var0={:.5}, var4={:.5})",
        var0,
        var4
    );

    let (atten_near, _) = crate::render::tex_filter::footprint_bump_and_rough(0.8, 0.8);
    let (atten_far, r_add) = crate::render::tex_filter::footprint_bump_and_rough(12.0, 0.8);
    assert!(atten_near > 0.95 && atten_far < 0.25 && r_add > 0.05);
}

#[test]
fn test_bloom_soft_knee_hdr_clamp_and_query_vfx_alerts() {
    let raw_extreme = [20.0f32, 18.0, 15.0];
    let clamped = crate::render::post::soft_knee_hdr_clamp(raw_extreme, 1.2);
    assert!(clamped[0] <= 1.21 && clamped[0] > 0.66, "Soft-knee must cap extreme HDR smoothly: {:?}", clamped);
    // Hue ratio must be preserved
    let r_ratio = clamped[0] / clamped[2];
    assert!((r_ratio - (20.0 / 15.0)).abs() < 0.02, "Soft-knee must preserve chromaticity");

    // Verify `query vfx` reports whiteout_alert when huge additive emissives burn >12% `#FFFFFF`
    let mut eng = SceneEngine::empty();
    eng.exec(
        r#"
        env night
        post streaks=2.0 bloom_clamp=6.0
        mat hero_m #334466 r=0.5
        mat blast #ffffff e=#ffffff ei=14.0 blend=add o=1.0 bloom=2.8
        box hero 1 2 1 @0,1,0 m=hero_m
        sphere blast_ball 2.2 @0,1,1.2 m=blast
        cam @0,1.2,4.5 -> 0,1,0 fov=45
        "#,
    );
    let q = eng.spatial_query_json("vfx", &[]).expect("query vfx must succeed");
    assert!(q["whiteout_alert"].as_bool().unwrap_or(false) || q["occlusion_alert"].as_bool().unwrap_or(false));
    assert!(q["char_whiteout_pct"].as_f64().is_some());
    assert!(q["char_occlusion_pct"].as_f64().is_some());
    // Also verify PNG render succeeds with bloom_clamp & outdoor night IBL
    let png = render_png_ex(&eng, 96, 72, 64, 128);
    assert!(png.len() > 200 && &png[0..4] == b"\x89PNG");
}

#[test]
fn test_render_scene_video_avi_gif_motion_blur_audio_and_keep_frames() {
    let tmp = std::env::temp_dir().join(format!("mf_vid_scene_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"
        env studio_dark
        mat hero_m #38bdf8 r=0.35 m=0.6
        box hero 1 1 1 @0,0.5,0 m=hero_m
        clip main dur=0.4
        key hero pos 0.0 0,0.5,0
        key hero pos 0.4 1.2,0.5,0
        cam_path "0,2,5|2,2.5,4|0,2,5" target="0,0.5,0|0.6,0.5,0|1.2,0.5,0" t0=0 t1=0.4 ease=smooth
        sfx_def ping "osc sine 440 -> 880 dur=0.12 env=0.005,0.08,0,0.02"
        sfx 0.05 ping vol=0.8
        "#,
    );
    assert!(rep.errors.is_empty(), "video scene DSL errors: {:?}", rep.errors);

    let avi_path = tmp.join("clip.avi");
    let frames_dir = tmp.join("frames");
    let mut opts = crate::video::VideoOptions::default();
    opts.out_path = avi_path.display().to_string();
    opts.width = 96;
    opts.height = 64;
    opts.fps = 10;
    opts.quality = "draft".into();
    opts.motion_blur = 2;
    opts.keep_frames = Some(frames_dir.display().to_string());
    opts.quiet = true;

    let res = crate::video::render_scene_video(&eng, &opts).expect("render_scene_video AVI must succeed");
    assert_eq!(res.format, "avi");
    assert_eq!(res.frames, 4);
    assert!(res.has_audio, "auto SFX cue must be muxed into AVI");
    assert!(!res.used_ffmpeg);
    let avi_bytes = std::fs::read(&avi_path).expect("AVI file written");
    assert_eq!(&avi_bytes[0..4], b"RIFF");
    assert_eq!(&avi_bytes[8..12], b"AVI ");
    assert!(avi_bytes.windows(4).any(|w| w == b"01wb"), "AVI must contain 01wb audio stream");
    let frame1 = std::fs::read(frames_dir.join("frame_0001.png")).expect("keep_frames frame_0001.png");
    assert_eq!(&frame1[0..4], b"\x89PNG");

    // Verify zero-dep GIF output
    let gif_path = tmp.join("clip.gif");
    opts.out_path = gif_path.display().to_string();
    opts.motion_blur = 0;
    opts.keep_frames = None;
    let gres = crate::video::render_scene_video(&eng, &opts).expect("render_scene_video GIF must succeed");
    assert_eq!(gres.format, "gif");
    assert_eq!(gres.frames, 4);
    let gif_bytes = std::fs::read(&gif_path).expect("GIF file written");
    assert_eq!(&gif_bytes[0..6], b"GIF89a");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_render_storyboard_video_transitions_and_batch_job() {
    let tmp = std::env::temp_dir().join(format!("mf_vid_sb_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let sb_json = serde_json::json!({
        "title": "mini_trailer",
        "width": 96,
        "height": 64,
        "fps": 10,
        "quality": "draft",
        "clips": [
            {
                "name": "intro",
                "dsl": "env studio_dark; box a 1 1 1 @0,0.5,0 m=#ef4444; cam @0,2,4 -> 0,0.5,0; sfx_def thud \"osc sine 120 -> 50 dur=0.1\"; sfx 0.0 thud",
                "duration": 0.3
            },
            {
                "name": "climax",
                "dsl": "env night; sphere b 0.8 @0,0.8,0 m=#38bdf8; cam @2,2,3 -> 0,0.8,0; sfx_def ping \"osc sine 660 dur=0.1\"; sfx 0.05 ping",
                "duration": 0.3,
                "transition": "crossfade",
                "trans_dur": 0.2
            }
        ]
    });
    let spec: crate::video::StoryboardSpec = serde_json::from_value(sb_json.clone()).unwrap();
    let out_avi = tmp.join("trailer.avi");
    let mut opts = crate::video::VideoOptions::default();
    opts.out_path = out_avi.display().to_string();
    opts.quiet = true;

    let res = crate::video::render_storyboard_video(&spec, Some(&tmp), &opts)
        .expect("storyboard render must succeed");
    assert_eq!(res.format, "avi");
    assert_eq!(res.frames, 6);
    assert!(res.has_audio, "storyboard clips with sfx must mix into master audio");
    let bytes = std::fs::read(&out_avi).unwrap();
    assert_eq!(&bytes[0..4], b"RIFF");
    assert!(bytes.windows(4).any(|w| w == b"01wb"));

    // Verify batch video job wrapper with inline storyboard
    let batch_out = tmp.join("batch_sb.avi");
    let job = serde_json::json!({
        "storyboard": sb_json,
        "out": batch_out.display().to_string(),
        "quiet": true
    });
    let msg = crate::video::run_batch_video_job(
        "trailer",
        &job,
        &|s| s.to_string(),
        &|s| s.to_string(),
        Some(&tmp),
    )
    .expect("run_batch_video_job must succeed");
    assert!(msg.contains("6f@10fps"), "unexpected batch summary: {}", msg);
    assert!(batch_out.exists());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_mcp_scene_video_and_dsl_sequencer_roundtrip() {
    let tmp = std::env::temp_dir().join(format!("mf_vid_mcp_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // 1. to_dsl() roundtrip preserves cam_path and timed shots
    let mut eng = SceneEngine::empty();
    let rep = eng.exec(
        r#"
        env studio_dark
        box b 1 1 1 @0,0.5,0 m=#f59e0b
        cam_path "0,2,6|4,3,4|0,4,2" target="0,0.5,0|0,0.8,0|0,1,0" t0=0 t1=1.0 ease=smooth fov=40 roll=2
        shot s1 t=0.0..0.5 cam=@0,2,5 -> 0,0.5,0 fov=46 trans=fade:0.2
        shot s2 t=0.5..1.0 cam=@3,2,4 -> 0,0.5,0 fov=34 roll=-3 trans=crossfade:0.15
        "#,
    );
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let serialized = eng.to_dsl();
    assert!(serialized.contains("cam_path "), "to_dsl missing cam_path: {}", serialized);
    assert!(serialized.contains("shot s1 t="), "to_dsl missing timed shot: {}", serialized);

    let mut eng2 = SceneEngine::empty();
    let rep2 = eng2.exec(&serialized);
    assert!(rep2.errors.is_empty(), "roundtrip DSL errors: {:?}", rep2.errors);
    assert_eq!(eng2.state.cam_paths.len(), 1);
    assert_eq!(eng2.state.shots.len(), 2);
    let c1 = eng.resolved_camera_full_at(0.75);
    let c2 = eng2.resolved_camera_full_at(0.75);
    assert!((c1.0 - c2.0).len() < 1e-3 && (c1.2 - c2.2).abs() < 1e-2 && (c1.3 - c2.3).abs() < 1e-2);

    // 2. MCP `tools/list` exposes `scene_video` in core profile & calling it renders valid AVI
    let list_req = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;
    let list_resp = crate::mcp::handle_rpc_line_with_profile(&mut eng, None, "core", list_req)
        .expect("tools/list response")
        .to_string();
    assert!(list_resp.contains("\"scene_video\""), "core profile must expose scene_video");

    let out_avi = tmp.join("mcp_out.avi");
    let call_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "scene_video",
            "arguments": {
                "path": out_avi.display().to_string(),
                "width": 96,
                "height": 64,
                "fps": 8,
                "quality": "draft",
                "duration": 0.25,
                "audio": "none"
            }
        }
    })
    .to_string();
    let call_resp = crate::mcp::handle_rpc_line_with_profile(&mut eng, None, "core", &call_req)
        .expect("scene_video response")
        .to_string();
    assert!(!call_resp.contains("\"isError\":true"), "scene_video failed: {}", call_resp);
    assert!(out_avi.exists() && std::fs::metadata(&out_avi).unwrap().len() > 200);

    let _ = std::fs::remove_dir_all(&tmp);
}
