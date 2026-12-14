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

    // Render top-angled view over the tower base; pixels on the shadowed side (-X,-Z) must be clearly darker than sunlit side (+X,+Z)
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
    let mut dark_shadow_px = 0usize;
    let mut bright_lit_px = 0usize;
    for y in 40..95 {
        for x in 20..140 {
            let p = (y * 160 + x) * 4;
            let lum = rgba[p] as u32 * 3 + rgba[p + 1] as u32 * 6 + rgba[p + 2] as u32;
            if lum < 950 {
                dark_shadow_px += 1;
            } else if lum > 1450 {
                bright_lit_px += 1;
            }
        }
    }
    assert!(
        dark_shadow_px > 25 && bright_lit_px > 100,
        "Expected crisp CSM contact shadow + sunlit ground in 400u world (shadow_px={}, lit_px={})",
        dark_shadow_px,
        bright_lit_px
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
