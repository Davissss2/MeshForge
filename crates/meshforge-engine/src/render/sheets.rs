use crate::math::Vec3;
use crate::scene::SceneEngine;
use crate::textures::encode_png;
use super::prepare::{apply_impact_frame_rgba, is_scene_static_for_turntable, parse_impact_event_arg, prepare_render_scene};
use super::{
    render_icon_rgba_alpha, render_icon_rgba_alpha_from_scene, render_rgba_from_scene,
    render_rgba_motion_blur_cam, render_rgba_with_cam_ex,
};
pub fn render_sheet_png(engine: &SceneEngine, total_size: u32) -> Vec<u8> {
    render_sheet_png_ex(engine, total_size, true)
}

pub fn render_sheet_png_ex(engine: &SceneEngine, total_size: u32, axis_gizmo: bool) -> Vec<u8> {
    let half = (total_size / 2).clamp(128, 512);
    let fov = engine.state.camera.fov.clamp(35.0, 50.0);

    let scene = prepare_render_scene(engine, 512, 768);
    let (tgt, radius) = if scene.objs.is_empty() {
        (Vec3::from_arr(engine.state.camera.target), 2.0)
    } else {
        ((scene.bmin + scene.bmax) * 0.5, ((scene.bmax - scene.bmin).len() * 0.5).max(0.8))
    };

    let dist = (radius / (fov.to_radians() * 0.5).sin()) * 1.24;
    let views = [
        (0, 0, Vec3::new(tgt.x + dist * 0.62, tgt.y + dist * 0.34, tgt.z + dist * 0.72), "3/4"),
        (1, 0, Vec3::new(tgt.x, tgt.y + dist * 0.08, tgt.z + dist), "FRONT"),
        (0, 1, Vec3::new(tgt.x + dist, tgt.y + dist * 0.08, tgt.z), "SIDE"),
        (1, 1, Vec3::new(tgt.x, tgt.y + dist * 1.04, tgt.z + 0.08), "TOP"),
    ];

    let full = (half * 2) as usize;
    let mut canvas = vec![24u8; full * full * 4];
    for (gx, gy, eye, badge) in views {
        let mut tile = render_rgba_from_scene(engine, &scene, half, half, eye, tgt, fov, true);
        if axis_gizmo {
            super::diag_overlay::draw_axis_gizmo_overlay_rgba(
                &mut tile,
                half as usize,
                half as usize,
                eye,
                tgt,
                Some(badge),
            );
        }
        let ox = gx * half as usize;
        let oy = gy * half as usize;
        for y in 0..half as usize {
            let src = y * half as usize * 4;
            let dst = ((oy + y) * full + ox) * 4;
            canvas[dst..dst + half as usize * 4].copy_from_slice(&tile[src..src + half as usize * 4]);
        }
    }
    let mid = half as usize;
    for i in 0..full {
        for d in 0..2 {
            let p1 = ((mid + d - 1) * full + i) * 4;
            let p2 = (i * full + (mid + d - 1)) * 4;
            for p in [p1, p2] {
                canvas[p] = 48; canvas[p + 1] = 54; canvas[p + 2] = 64; canvas[p + 3] = 255;
            }
        }
    }
    encode_png(full as u32, full as u32, &canvas)
}

// Parallel Animated Spritesheet / 360 Turntable Exporter (transparent alpha or studio shaded)
pub fn render_anim_spritesheet_png(
    engine: &SceneEngine,
    cols: u32,
    rows: u32,
    cell: u32,
    alpha: bool,
    turntable: bool,
) -> Vec<u8> {
    let cols = cols.clamp(1, 16) as usize;
    let rows = rows.clamp(1, 16) as usize;
    let cell = cell.clamp(48, 512) as usize;
    let total = cols * rows;
    let dur = engine.state.timeline.duration.max(0.1);
    let base_eye = Vec3::from_arr(engine.state.camera.pos);
    let target = Vec3::from_arr(engine.state.camera.target);
    let rel = base_eye - target;
    let horiz = (rel.x * rel.x + rel.z * rel.z).sqrt().max(0.2);
    let base_ang = rel.z.atan2(rel.x);

    let mut frames: Vec<Option<Vec<u8>>> = vec![None; total];
    let static_turntable = turntable && is_scene_static_for_turntable(engine);
    if static_turntable {
        let base_snap = engine.snapshot_for_read();
        let shadow_res = if alpha { 256 } else { 384 };
        let scene = prepare_render_scene(&base_snap, 256, shadow_res);
        let fov = base_snap.state.camera.fov;
        for (idx, slot) in frames.iter_mut().enumerate() {
            let u = idx as f32 / total as f32;
            let ang = base_ang + u * std::f32::consts::TAU;
            let ce = Vec3::new(target.x + ang.cos() * horiz, base_eye.y, target.z + ang.sin() * horiz);
            let tile = if alpha {
                render_icon_rgba_alpha_from_scene(&base_snap, &scene, cell as u32, cell as u32, ce, target, fov)
            } else {
                render_rgba_from_scene(&base_snap, &scene, cell as u32, cell as u32, ce, target, fov, true)
            };
            *slot = Some(tile);
        }
    } else {
        // Sequential per-frame loop with full internal strip/post parallelism: ~3-4x lower peak RAM!
        let mut snap = engine.snapshot_for_read();
        for (idx, slot) in frames.iter_mut().enumerate() {
            let u = idx as f32 / total as f32;
            let t = u * dur;
            snap.state.timeline.time = t;
            let (mut ce, ct, cf) = snap.resolved_camera_at(t);
            if turntable {
                let ang = base_ang + u * std::f32::consts::TAU;
                ce = Vec3::new(ct.x + ang.cos() * horiz, ce.y, ct.z + ang.sin() * horiz);
            }
            snap.state.camera.pos = ce.to_arr();
            snap.state.camera.target = ct.to_arr();
            snap.state.camera.fov = cf;
            let tile = if alpha {
                render_icon_rgba_alpha(&snap, cell as u32, cell as u32)
            } else {
                render_rgba_with_cam_ex(&snap, cell as u32, cell as u32, ce, ct, cf, true, 256, 384)
            };
            *slot = Some(tile);
        }
    }

    let full_w = cols * cell;
    let full_h = rows * cell;
    let mut sheet = vec![0u8; full_w * full_h * 4];
    for (idx, tile_opt) in frames.into_iter().enumerate() {
        let Some(tile) = tile_opt else { continue; };
        let (gx, gy) = (idx % cols, idx / cols);
        let (ox, oy) = (gx * cell, gy * cell);
        for y in 0..cell {
            let src = y * cell * 4;
            let dst = ((oy + y) * full_w + ox) * 4;
            sheet[dst..dst + cell * 4].copy_from_slice(&tile[src..src + cell * 4]);
        }
    }
    encode_png(full_w as u32, full_h as u32, &sheet)
}

pub(super) fn glyph_3x5(ch: char) -> [u8; 5] {
    match ch.to_ascii_uppercase() {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b111, 0b100, 0b100, 0b100, 0b111],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b111, 0b100, 0b101, 0b101, 0b111],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b111],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b111, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'Q' => [0b111, 0b101, 0b101, 0b111, 0b001],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b111, 0b100, 0b111, 0b001, 0b111],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '_' => [0b000, 0b000, 0b000, 0b000, 0b111],
        '#' => [0b101, 0b111, 0b101, 0b111, 0b101],
        '!' => [0b010, 0b010, 0b010, 0b000, 0b010],
        '[' => [0b110, 0b100, 0b100, 0b100, 0b110],
        ']' => [0b011, 0b001, 0b001, 0b001, 0b011],
        _ => [0; 5],
    }
}

pub(super) fn draw_filmstrip_badge(buf: &mut [u8], full_w: usize, full_h: usize, x0: usize, y0: usize, text: &str, accent: [u8; 3]) {
    let sc = 2usize;
    let bw = text.len() * (4 * sc) + 8;
    let bh = 5 * sc + 6;
    for dy in 0..bh {
        let py = y0 + dy;
        if py >= full_h { break; }
        for dx in 0..bw {
            let px = x0 + dx;
            if px >= full_w { break; }
            let idx = (py * full_w + px) * 4;
            buf[idx] = ((buf[idx] as u16 * 3 + 12 * 7) / 10) as u8;
            buf[idx + 1] = ((buf[idx + 1] as u16 * 3 + 16 * 7) / 10) as u8;
            buf[idx + 2] = ((buf[idx + 2] as u16 * 3 + 24 * 7) / 10) as u8;
            buf[idx + 3] = 255;
        }
    }
    for (ci, ch) in text.chars().enumerate() {
        let g = glyph_3x5(ch);
        let gx0 = x0 + 4 + ci * 4 * sc;
        let gy0 = y0 + 3;
        for row in 0..5 {
            for col in 0..3 {
                if (g[row] >> (2 - col)) & 1 != 0 {
                    for sy in 0..sc {
                        for sx in 0..sc {
                            let px = gx0 + col * sc + sx;
                            let py = gy0 + row * sc + sy;
                            if px < full_w && py < full_h {
                                let idx = (py * full_w + px) * 4;
                                buf[idx] = accent[0];
                                buf[idx + 1] = accent[1];
                                buf[idx + 2] = accent[2];
                                buf[idx + 3] = 255;
                            }
                        }
                    }
                }
            }
        }
    }
}

pub struct FilmstripOptions {
    pub cols: u32,
    pub rows: u32,
    pub cell: u32,
    pub cell_h: Option<u32>,       // Optional cell height (None = square `cell`; e.g. 180 for 320x180 16:9)
    pub motion_blur: bool,
    pub include_markers: bool,
    pub include_phases: bool, // Sample key animation/VFX phases (windup, charge peak, impact, dissipation)
    pub camera: String, // "current" | "hero_3q" | "three_quarter" | "side" | "front" | "back" | "auto_bounds"
    pub dual_view: bool,
    pub views: Option<Vec<String>>, // Multi-angle preset e.g. ["three_quarter", "side"] (fwjelaa dual sheet in 1 call)
    pub bg: Option<String>,
    pub grid: bool,
    pub ref_image: Option<String>, // Optional reference PNG/JPG/WebP placed in cell 0 labeled [REF]
    pub times: Option<Vec<f32>>,   // Optional explicit timestamps override (`--times 0,0.33,0.66,1.0`)
    pub show_labels: bool,         // Draw timestamp HUD badges in top-left of each panel (default true)
}

impl Default for FilmstripOptions {
    fn default() -> Self {
        Self {
            cols: 4,
            rows: 2,
            cell: 256,
            cell_h: None,
            motion_blur: false,
            include_markers: true,
            include_phases: false,
            camera: "current".into(),
            dual_view: false,
            views: None,
            bg: None,
            grid: false,
            ref_image: None,
            times: None,
            show_labels: true,
        }
    }
}

pub(super) fn has_scene_vfx(engine: &SceneEngine) -> bool {
    !engine.state.emitters.is_empty()
        || engine.state.objects.iter().any(|o| {
            o.visible && (o.kind.starts_with("vfx_") || engine.state.materials.get(&o.material).map(|m| m.blend == "add" || m.vfx.is_some()).unwrap_or(false))
        })
}

pub(super) fn apply_preview_env(snap: &mut SceneEngine, bg: Option<&str>, force_grid: bool) {
    let base_env = if let Some(b) = bg.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        b.to_string()
    } else if has_scene_vfx(snap) && snap.state.env == "studio" {
        "vfx".to_string()
    } else {
        snap.state.env.clone()
    };
    snap.state.env = if force_grid && !base_env.ends_with("+grid") && base_env != "vfx" {
        format!("{}+grid", base_env)
    } else {
        base_env
    };
}

/// Compute timeline camera bounds: `hero_3q`/`front` prioritize character + nearby active VFX
/// (ignoring hidden opacity<=0.01 VFX and clamping long beams so character never shrinks tiny),
/// while `auto_bounds`/`side` frame all active geometry across the timeline.
pub(super) fn normalize_filmstrip_view(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "three_quarter" | "three-quarter" | "3q" | "3/4" | "hero" | "hero_3q" | "hero3q" => "hero_3q".into(),
        "side" | "profile" | "right" | "left" => "side".into(),
        "back" | "rear" | "behind" => "back".into(),
        "front" => "front".into(),
        "auto" | "auto_bounds" => "auto_bounds".into(),
        other => other.to_string(),
    }
}

fn view_badge_label(view: &str) -> &'static str {
    match view {
        "hero_3q" => "3/4 ",
        "side" => "SIDE ",
        "back" => "BACK ",
        "front" => "FRONT ",
        "auto_bounds" => "AUTO ",
        _ => "",
    }
}

pub(super) fn compute_timeline_camera(engine: &SceneEngine, mode: &str, sample_times: &[f32]) -> Option<(Vec3, Vec3, f32)> {
    let m = normalize_filmstrip_view(mode);
    if m.is_empty() || m == "current" {
        return None;
    }
    let mut all_mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut all_mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut char_mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut char_mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let bound_ids: std::collections::HashSet<&str> = engine.state.rigs.values()
        .flat_map(|r| r.bindings.iter().map(|s| s.as_str()))
        .collect();

    for &t in sample_times {
        for (o, mesh, wm) in engine.build_all_meshes_at(t) {
            if o.is_ref || o.kind == "plane" || o.kind == "floor" || o.kind == "terrain" { continue; }
            if let Some(mt) = engine.state.materials.get(&o.material) {
                if engine.resolved_object_mat_at(o, mt, t).2 <= 0.01 { continue; }
            }
            let is_vfx = o.kind.starts_with("vfx_") || matches!(o.kind.as_str(), "slash" | "dome" | "beam" | "disc" | "orb" | "ribbon" | "ribbon_curve");
            let is_char = !is_vfx && (o.rig_attach.is_some() || bound_ids.contains(o.id.as_str()));
            for &p in &mesh.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                all_mn = all_mn.min(wp);
                all_mx = all_mx.max(wp);
                if is_char {
                    char_mn = char_mn.min(wp);
                    char_mx = char_mx.max(wp);
                }
            }
        }
    }
    let (mn, mx) = if matches!(m.as_str(), "hero_3q" | "front") && char_mn.x.is_finite() {
        let cc = (char_mn + char_mx) * 0.5;
        let cr = ((char_mx - char_mn).len() * 0.5).max(0.85);
        let pad = Vec3::new(cr * 2.2, cr * 1.9, cr * 2.2);
        let clamped_mn = if all_mn.x.is_finite() { all_mn.max(cc - pad) } else { char_mn };
        let clamped_mx = if all_mx.x.is_finite() { all_mx.min(cc + pad) } else { char_mx };
        (char_mn.min(clamped_mn), char_mx.max(clamped_mx))
    } else if all_mn.x.is_finite() {
        (all_mn, all_mx)
    } else {
        (Vec3::new(-0.8, 0.0, -0.8), Vec3::new(0.8, 1.8, 0.8))
    };
    let center = (mn + mx) * 0.5;
    let sz = mx - mn;
    let rad = (sz.len() * 0.5).max(0.9);
    let fov = 42.0f32;
    let dist = (rad / (fov * 0.5).to_radians().tan()) * 1.15;
    let (eye, tgt) = match m.as_str() {
        "side" => (center + Vec3::new(dist * 1.05, sz.y * 0.18 + 0.35, 0.0), center),
        "front" => (center + Vec3::new(0.0, sz.y * 0.12 + 0.25, dist * 1.05), center),
        "back" => (center + Vec3::new(0.0, sz.y * 0.16 + 0.30, -dist * 1.05), center),
        "auto_bounds" => (center + Vec3::new(dist * 0.68, dist * 0.34 + 0.35, dist * 0.72), center),
        _ => (center + Vec3::new(dist * 0.62, dist * 0.28 + 0.32, dist * 0.78), center),
    };
    Some((eye, tgt, fov))
}

/// Build smart filmstrip timestamps: always includes `impact_frame` & combat markers when `include_markers=true`,
/// and samples key narrative phases (windup, charge peak, impact/climax, dissipation) when `include_phases=true`!
#[allow(dead_code)]
pub fn build_filmstrip_timestamps(engine: &SceneEngine, count: usize, include_markers: bool) -> Vec<f32> {
    build_filmstrip_timestamps_ex(engine, count, include_markers, false)
}

pub fn build_filmstrip_timestamps_ex(
    engine: &SceneEngine,
    count: usize,
    include_markers: bool,
    include_phases: bool,
) -> Vec<f32> {
    let n = count.max(1);
    let dur = engine.state.timeline.duration.max(0.2);

    if include_phases && n >= 3 {
        // 1. Detect climax / impact time from explicit combat markers, hitstops, or peak VFX energy
        let mut t_impact: Option<f32> = None;
        let mut t_charge_ev: Option<f32> = None;
        let mut t_dissip_ev: Option<f32> = None;
        if let Some(c) = engine.active_clip() {
            for ev in &c.events {
                let low = ev.name.to_lowercase();
                if matches!(low.as_str(), "impact_frame" | "impact" | "hit" | "climax" | "burst" | "detonate" | "slash") {
                    if t_impact.is_none() || low == "impact_frame" {
                        t_impact = Some(ev.time.clamp(0.0, dur));
                    }
                } else if matches!(low.as_str(), "charge" | "charge_peak" | "windup" | "anticipation" | "cast") {
                    if t_charge_ev.is_none() {
                        t_charge_ev = Some(ev.time.clamp(0.0, dur));
                    }
                } else if matches!(low.as_str(), "dissipate" | "fade" | "recover" | "follow_through" | "afterglow") {
                    if t_dissip_ev.is_none() {
                        t_dissip_ev = Some(ev.time.clamp(0.0, dur));
                    }
                }
            }
            if t_impact.is_none() {
                if let Some(hs) = c.hitstops.first() {
                    t_impact = Some(hs.time.clamp(0.0, dur));
                }
            }
        }
        // Scan timeline energy to find VFX climax and pre-impact charge peak when not explicitly marked
        let samples = 16usize;
        let mut energy = vec![0.0f32; samples];
        for (i, slot) in energy.iter_mut().enumerate() {
            let t = dur * (i as f32 / (samples - 1) as f32);
            let mut e = 0.0f32;
            for o in &engine.state.objects {
                if !o.visible || o.is_ref { continue; }
                if let Some(mt) = engine.state.materials.get(&o.material) {
                    if o.kind.starts_with("vfx_") || mt.blend == "add" || mt.vfx.is_some() {
                        let (_, ei, op) = engine.resolved_object_mat_at(o, mt, t);
                        e += op * ei.max(0.3);
                    }
                }
            }
            for em in &engine.state.emitters {
                if em.enabled && engine.resolved_emitter_time_at(em, t).is_some() {
                    e += em.intensity.max(0.5);
                }
            }
            *slot = e;
        }
        let peak_t = t_impact.unwrap_or_else(|| {
            let (mut bi, mut bv) = (samples / 2, -1.0f32);
            for (i, &v) in energy.iter().enumerate() {
                if v > bv { bv = v; bi = i; }
            }
            if bv > 0.01 { dur * (bi as f32 / (samples - 1) as f32) } else { dur * 0.5 }
        }).clamp(dur * 0.12, dur * 0.88);

        let charge_t = t_charge_ev.filter(|&ct| ct > 0.02 && ct < peak_t - 0.02).unwrap_or_else(|| {
            // Find highest energy sample strictly before impact, else 55% of the way to impact
            let mut best_t = peak_t * 0.55;
            let mut best_e = -1.0f32;
            for (i, &v) in energy.iter().enumerate() {
                let t = dur * (i as f32 / (samples - 1) as f32);
                if t >= dur * 0.08 && t <= peak_t - dur * 0.08 && v > best_e {
                    best_e = v;
                    best_t = t;
                }
            }
            if best_e > 0.01 { best_t } else { (peak_t * 0.55).clamp(dur * 0.12, (peak_t - 0.03).max(dur * 0.12)) }
        });

        let dissip_t = t_dissip_ev.filter(|&dt| dt > peak_t + 0.02 && dt < dur).unwrap_or_else(|| {
            (peak_t + (dur - peak_t) * 0.55).clamp((peak_t + 0.04).min(dur * 0.92), dur * 0.92)
        });

        if n == 3 {
            let mut out = vec![charge_t, peak_t, dissip_t];
            out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            return out;
        }
        if n == 4 {
            // 4 canonical phases: Windup/Start -> Charge Peak -> Impact/Climax -> Dissipation
            let windup_t = if charge_t > dur * 0.22 { (charge_t * 0.35).min(dur * 0.12) } else { 0.0 };
            let mut out = vec![windup_t, charge_t, peak_t, dissip_t];
            out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            return out;
        }
        // n >= 5: pin [0.0, charge_t, peak_t, dissip_t, dur] and distribute remaining slots proportionally
        let mut pinned = vec![0.0f32, dur];
        for cand in [charge_t, peak_t, dissip_t] {
            if !pinned.iter().any(|&x| (x - cand).abs() < 0.02) && pinned.len() < n {
                pinned.push(cand);
            }
        }
        pinned.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let extra = n.saturating_sub(pinned.len());
        if extra > 0 {
            let gaps: Vec<f32> = pinned.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect();
            let mut counts = vec![0usize; gaps.len()];
            for _ in 0..extra {
                let mut best_i = 0usize;
                let mut best_step = -1.0f32;
                for (i, &g) in gaps.iter().enumerate() {
                    let step = g / (counts[i] + 1) as f32;
                    if step > best_step { best_step = step; best_i = i; }
                }
                counts[best_i] += 1;
            }
            let mut out = Vec::with_capacity(n);
            for i in 0..gaps.len() {
                out.push(pinned[i]);
                let c = counts[i];
                for k in 1..=c {
                    out.push(pinned[i] + gaps[i] * (k as f32 / (c + 1) as f32));
                }
            }
            out.push(*pinned.last().unwrap());
            out.truncate(n);
            return out;
        }
        pinned.truncate(n);
        return pinned;
    }

    if !include_markers || n <= 2 {
        return (0..n).map(|i| if n > 1 { dur * i as f32 / (n - 1) as f32 } else { 0.0 }).collect();
    }
    let mut pinned: Vec<f32> = vec![0.0, dur];
    if let Some(c) = engine.active_clip() {
        for ev in &c.events {
            if ev.name.eq_ignore_ascii_case("impact_frame") {
                let t = ev.time.clamp(0.0, dur);
                if !pinned.iter().any(|&x| (x - t).abs() < 0.015) && pinned.len() < n {
                    pinned.push(t);
                }
            }
        }
        // Combat/VFX events take priority over auxiliary camera cues (cam_fov / cam_shake)
        for ev in &c.events {
            let low = ev.name.to_lowercase();
            if low != "impact_frame" && !low.starts_with("cam_") {
                let t = ev.time.clamp(0.0, dur);
                if !pinned.iter().any(|&x| (x - t).abs() < 0.025) && pinned.len() < n {
                    pinned.push(t);
                }
            }
        }
        for hs in &c.hitstops {
            let t = hs.time.clamp(0.0, dur);
            if !pinned.iter().any(|&x| (x - t).abs() < 0.025) && pinned.len() < n {
                pinned.push(t);
            }
        }
        for ev in &c.events {
            let low = ev.name.to_lowercase();
            if low.starts_with("cam_") {
                let t = ev.time.clamp(0.0, dur);
                if !pinned.iter().any(|&x| (x - t).abs() < 0.025) && pinned.len() < n {
                    pinned.push(t);
                }
            }
        }
    }
    pinned.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // If no markers were added beyond [0.0, dur], return exact uniform timestamps `i / (n - 1) * dur`!
    if pinned.len() <= 2 {
        return (0..n).map(|i| if n > 1 { dur * i as f32 / (n - 1) as f32 } else { 0.0 }).collect();
    }
    // Otherwise allocate remaining samples proportionally across intervals (no left-biased binary halving!)
    let extra = n.saturating_sub(pinned.len());
    if extra > 0 {
        let gaps: Vec<f32> = pinned.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect();
        let mut counts = vec![0usize; gaps.len()];
        for _ in 0..extra {
            let mut best_i = 0usize;
            let mut best_step = -1.0f32;
            for (i, &g) in gaps.iter().enumerate() {
                let step = g / (counts[i] + 1) as f32;
                if step > best_step {
                    best_step = step;
                    best_i = i;
                }
            }
            counts[best_i] += 1;
        }
        let mut out = Vec::with_capacity(n);
        for i in 0..gaps.len() {
            out.push(pinned[i]);
            let c = counts[i];
            for k in 1..=c {
                out.push(pinned[i] + gaps[i] * (k as f32 / (c + 1) as f32));
            }
        }
        out.push(*pinned.last().unwrap());
        out.truncate(n);
        return out;
    }
    pinned.truncate(n);
    pinned
}

/// Parallel Timestamped Animation Filmstrip Contact Sheet for 1-shot AI Animation/VFX QA!
pub fn render_filmstrip_png(engine: &SceneEngine, cols: u32, rows: u32, cell: u32, motion_blur: bool) -> Vec<u8> {
    render_filmstrip_png_ex(engine, &FilmstripOptions {
        cols, rows, cell, motion_blur, ..Default::default()
    })
}

pub fn render_filmstrip_png_ex(engine: &SceneEngine, opts: &FilmstripOptions) -> Vec<u8> {
    let norm_views: Vec<String> = opts
        .views
        .as_ref()
        .map(|vs| vs.iter().map(|v| normalize_filmstrip_view(v)).filter(|v| !v.is_empty()).collect())
        .unwrap_or_default();
    let has_ref_img = opts.ref_image.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let multi_views = norm_views.len() >= 2 && !has_ref_img;
    let cols = opts.cols.clamp(1, 6) as usize;
    let rows = if multi_views {
        opts.rows.max(norm_views.len() as u32).clamp(1, 4) as usize
    } else {
        opts.rows.clamp(1, 4) as usize
    };
    let cell_w = opts.cell.clamp(128, 640) as usize;
    let cell_h = opts.cell_h.unwrap_or(opts.cell).clamp(96, 640) as usize;
    let total = cols * rows;
    let dur = engine.state.timeline.duration.max(0.2);
    let fps = engine.state.timeline.fps.clamp(12.0, 60.0);
    let shutter_dt = (0.45 / fps).min(dur * 0.12);

    let ref_tile: Option<Vec<u8>> = opts.ref_image.as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| crate::textures::decode_image_rgba(&bytes))
        .map(|(rw, rh, rgba)| {
            let mut out = vec![14u8; cell_w * cell_h * 4];
            for px in out.chunks_exact_mut(4) { px[3] = 255; }
            let scale = (cell_w as f32 / rw.max(1) as f32).min(cell_h as f32 / rh.max(1) as f32);
            let dw = ((rw as f32 * scale).round() as usize).clamp(1, cell_w);
            let dh = ((rh as f32 * scale).round() as usize).clamp(1, cell_h);
            let ox = (cell_w - dw) / 2;
            let oy = (cell_h - dh) / 2;
            for y in 0..dh {
                let sy = ((y as f32 / dh as f32) * rh as f32).min((rh - 1) as f32) as usize;
                for x in 0..dw {
                    let sx = ((x as f32 / dw as f32) * rw as f32).min((rw - 1) as f32) as usize;
                    let si = (sy * rw as usize + sx) * 4;
                    let di = ((oy + y) * cell_w + (ox + x)) * 4;
                    out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                }
            }
            out
        });

    let dual = (opts.dual_view || multi_views) && rows >= 2 && ref_tile.is_none();
    let active_views: Vec<String> = if multi_views {
        norm_views.clone()
    } else if dual {
        let top_cam = if opts.camera == "current" { "hero_3q".to_string() } else { normalize_filmstrip_view(&opts.camera) };
        vec![top_cam, "side".to_string()]
    } else if norm_views.len() == 1 {
        vec![norm_views[0].clone()]
    } else {
        vec![normalize_filmstrip_view(&opts.camera)]
    };
    let render_slots = if ref_tile.is_some() { total.saturating_sub(1).max(1) } else { total };
    let unique_count = if dual { cols } else { render_slots };
    let base_times = if let Some(ref custom) = opts.times {
        if !custom.is_empty() {
            (0..unique_count)
                .map(|i| custom.get(i).copied().unwrap_or_else(|| *custom.last().unwrap()).max(0.0))
                .collect()
        } else {
            build_filmstrip_timestamps_ex(engine, unique_count, opts.include_markers, opts.include_phases)
        }
    } else {
        build_filmstrip_timestamps_ex(engine, unique_count, opts.include_markers, opts.include_phases)
    };
    let mut tile_times: Vec<(f32, String)> = Vec::with_capacity(render_slots);
    if dual {
        let nv = active_views.len().max(1);
        for r in 0..rows {
            let v_idx = ((r * nv) / rows).min(nv - 1);
            let cm = active_views[v_idx].clone();
            for c in 0..cols {
                tile_times.push((base_times[c.min(base_times.len() - 1)], cm.clone()));
            }
        }
    } else {
        let cm = active_views.first().cloned().unwrap_or_else(|| "current".into());
        for &t in &base_times {
            tile_times.push((t, cm.clone()));
        }
    }

    let mut cam_by_view: std::collections::HashMap<String, Option<(Vec3, Vec3, f32)>> = std::collections::HashMap::new();
    for v in &active_views {
        cam_by_view
            .entry(v.clone())
            .or_insert_with(|| compute_timeline_camera(engine, v, &base_times));
    }
    let show_grid = opts.grid || dual;

    // Sequential per-frame loop (each frame already parallelizes across all pool workers internally):
    // avoids duplicating PreparedRenderScene + 2x-SSAA HDR/depth/emissive buffers across N threads!
    let mut tiles: Vec<Option<(f32, String, Vec<u8>)>> = Vec::with_capacity(render_slots);
    let bg_ref = opts.bg.as_deref();
    let mut snap = engine.snapshot_for_read();
    apply_preview_env(&mut snap, bg_ref, show_grid);
    let base_cam = snap.state.camera.clone();
    for (t, cam_mode) in &tile_times {
        let t = *t;
        snap.state.camera = base_cam.clone();
        let cam_ov = if cam_mode != "current" {
            cam_by_view.get(cam_mode).and_then(|c| *c)
        } else {
            None
        };
        if let Some((oe, ot, ofov)) = cam_ov {
            snap.state.camera.pos = oe.to_arr();
            snap.state.camera.target = ot.to_arr();
            snap.state.camera.fov = ofov;
        }
        let tile = if opts.motion_blur {
            render_rgba_motion_blur_cam(&mut snap, cell_w as u32, cell_h as u32, t, shutter_dt, 3, false, 0.0, 1.0, dur, 256, 512)
        } else {
            snap.state.timeline.time = t;
            let (ce, ct, cf, roll) = snap.resolved_camera_full_at(t);
            snap.state.camera.roll = roll;
            render_rgba_with_cam_ex(&snap, cell_w as u32, cell_h as u32, ce, ct, cf, true, 256, 512)
        };
        let view_lbl = if dual { view_badge_label(cam_mode) } else { "" };
        tiles.push(Some((t, view_lbl.to_string(), tile)));
    }

    let full_w = cols * cell_w;
    let full_h = rows * cell_h;
    let mut full = vec![12u8; full_w * full_h * 4];
    let step_dt = dur / unique_count.max(1) as f32;
    let clip_opt = engine.active_clip();
    let built = tiles;
    let slot_offset = if let Some(ref rt) = ref_tile {
        for y in 0..cell_h {
            let src = y * cell_w * 4;
            let dst = y * full_w * 4;
            full[dst..dst + cell_w * 4].copy_from_slice(&rt[src..src + cell_w * 4]);
        }
        draw_filmstrip_badge(&mut full, full_w, full_h, 6, 6, "REF", [255, 215, 70]);
        1usize
    } else {
        0usize
    };
    for (idx, item) in built.into_iter().enumerate() {
        let Some((t, view_lbl, mut tile)) = item else { continue; };
        let cell_idx = idx + slot_offset;
        if cell_idx >= total { break; }
        let (gx, gy) = (cell_idx % cols, cell_idx / cols);
        let (ox, oy) = (gx * cell_w, gy * cell_h);
        let mut impact_hit: Option<&str> = None;
        let mut marker_name: Option<String> = None;
        if let Some(c) = clip_opt {
            for ev in &c.events {
                if ev.name.eq_ignore_ascii_case("impact_frame") {
                    let (hex, idur) = parse_impact_event_arg(&ev.arg);
                    let tol = idur.max(0.03);
                    if t >= ev.time - 0.015 && t <= ev.time + tol {
                        impact_hit = Some(hex);
                        break;
                    }
                }
            }
            for ev in &c.events {
                if !ev.name.eq_ignore_ascii_case("impact_frame") && (ev.time - t).abs() <= (step_dt * 0.35).min(0.04) {
                    marker_name = Some(ev.name.to_uppercase());
                    break;
                }
            }
        }
        if let Some(hex) = impact_hit {
            apply_impact_frame_rgba(&mut tile, cell_w, cell_h, hex);
        }
        for y in 0..cell_h {
            let src = y * cell_w * 4;
            let dst = ((oy + y) * full_w + ox) * 4;
            full[dst..dst + cell_w * 4].copy_from_slice(&tile[src..src + cell_w * 4]);
        }
        for x in 0..cell_w {
            let p = (oy * full_w + ox + x) * 4;
            full[p] = 52; full[p + 1] = 60; full[p + 2] = 74; full[p + 3] = 255;
        }
        for y in 0..cell_h {
            let p = ((oy + y) * full_w + ox) * 4;
            full[p] = 52; full[p + 1] = 60; full[p + 2] = 74; full[p + 3] = 255;
        }
        let mut tag = format!("{}T={:.2}S", view_lbl, t);
        let mut accent = [235u8, 244, 255];
        if impact_hit.is_some() {
            tag.push_str(" [IMP]");
            accent = [255, 80, 120];
        } else if let Some(ref mk) = marker_name {
            let short: String = mk.chars().take(10).collect();
            tag.push_str(&format!(" [{}]", short));
            accent = [90, 235, 255];
        } else if let Some(c) = clip_opt {
            let has_hs = c.hitstops.iter().any(|h| t >= h.time - step_dt * 0.4 && t <= h.time + h.dur + step_dt * 0.4);
            if has_hs { tag.push_str(" [HIT]"); accent = [255, 210, 70]; }
        }
        if opts.show_labels {
            draw_filmstrip_badge(&mut full, full_w, full_h, ox + 6, oy + 6, &tag, accent);
        }
    }
    encode_png(full_w as u32, full_h as u32, &full)
}

#[allow(dead_code)]
pub fn render_vfx_time_sheet_png(engine: &SceneEngine, cols: u32, rows: u32, cell: u32) -> Vec<u8> {
    render_filmstrip_png(engine, cols, rows, cell, false)
}

fn resolve_shot_list(engine: &SceneEngine, spec: &str) -> Vec<String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        if !engine.state.cameras.is_empty() {
            return engine.state.cameras.keys().cloned().collect();
        }
        let mut defs: Vec<String> = vec!["hero".into(), "back".into(), "side".into(), "top".into()];
        if !engine.state.rigs.is_empty() {
            defs.push("skeleton".into());
        }
        return defs;
    }
    trimmed
        .split(|c| c == ',' || c == ';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn resolve_shot_camera(engine: &SceneEngine, scene: &super::PreparedRenderScene, shot: &str) -> (Vec3, Vec3, f32, bool) {
    if let Some(c) = engine.state.cameras.get(shot) {
        return (Vec3::from_arr(c.pos), Vec3::from_arr(c.target), c.fov, c.ortho);
    }
    let low = shot.to_ascii_lowercase();
    if low == "active" || low == "main" || low == "current" {
        let (eye, tgt, fov) = engine.resolved_camera_at(engine.state.timeline.time);
        return (eye, tgt, fov, engine.state.camera.ortho);
    }
    let (tgt, radius) = if scene.objs.is_empty() {
        (Vec3::from_arr(engine.state.camera.target), 2.0)
    } else {
        ((scene.bmin + scene.bmax) * 0.5, ((scene.bmax - scene.bmin).len() * 0.5).max(0.5))
    };
    let fov = if low == "closeup" || low == "detail" { 32.0 } else { engine.state.camera.fov.clamp(32.0, 50.0) };
    let pad = if low == "closeup" || low == "detail" { 0.95 } else { 1.26 };
    let dist = (radius / (fov.to_radians() * 0.5).sin()) * pad;
    let dir = match low.as_str() {
        "front" => Vec3::new(0.0, 0.12, 1.0),
        "back" | "rear" => Vec3::new(0.0, 0.14, -1.0),
        "side" | "right" => Vec3::new(1.0, 0.12, 0.0),
        "left" => Vec3::new(-1.0, 0.12, 0.0),
        "top" | "map" => Vec3::new(0.0, 1.0, 0.08),
        "closeup" | "detail" => Vec3::new(0.32, 0.16, 0.93),
        _ => Vec3::new(0.62, 0.34, 0.72),
    }.norm();
    (tgt + dir * dist, tgt, fov, false)
}

/// Render multiple named `cam_def` or built-in shots sharing ONE `PreparedRenderScene` build.
pub fn render_named_shots_rgba(
    engine: &SceneEngine,
    shots_spec: &str,
    w: u32,
    h: u32,
    min_tex_res: u32,
    shadow_res: usize,
) -> Vec<(String, Vec<u8>)> {
    let shots = resolve_shot_list(engine, shots_spec);
    if shots.is_empty() {
        return Vec::new();
    }
    let scene = prepare_render_scene(engine, min_tex_res, shadow_res);
    let mut out = Vec::with_capacity(shots.len());
    for name in shots {
        let low = name.to_ascii_lowercase();
        let rgba = if low == "skeleton" || low == "id" || low == "wire" || low == "normal" || low == "clay" {
            let mode = super::AovMode::parse(&low).unwrap_or(super::AovMode::Skeleton);
            let (eye, tgt, fov) = engine.resolved_camera_at(engine.state.timeline.time);
            super::render_aov_rgba_from_scene(engine, &scene, w, h, eye, tgt, fov, mode, true)
        } else {
            let (eye, tgt, fov, _ortho) = resolve_shot_camera(engine, &scene, &name);
            render_rgba_from_scene(engine, &scene, w, h, eye, tgt, fov, true)
        };
        out.push((name, rgba));
    }
    out
}

/// Render multiple named shots into ONE labeled contact-sheet PNG (1 build, 1 image for multi-angle QA).
pub fn render_shots_contact_png(
    engine: &SceneEngine,
    shots_spec: &str,
    cell_w: u32,
    cell_h: u32,
    min_tex_res: u32,
    shadow_res: usize,
) -> Vec<u8> {
    let cw = cell_w.clamp(128, 768) as usize;
    let ch = cell_h.clamp(96, 768) as usize;
    let tiles = render_named_shots_rgba(engine, shots_spec, cw as u32, ch as u32, min_tex_res, shadow_res);
    if tiles.is_empty() {
        return encode_png(16, 16, &vec![20u8; 16 * 16 * 4]);
    }
    let n = tiles.len();
    let cols = if n <= 2 { n } else if n <= 4 { 2 } else { 3 };
    let rows = (n + cols - 1) / cols;
    let full_w = cols * cw;
    let full_h = rows * ch;
    let mut full = vec![16u8; full_w * full_h * 4];
    for px in full.chunks_exact_mut(4) {
        px[3] = 255;
    }
    for (idx, (name, tile)) in tiles.into_iter().enumerate() {
        let ox = (idx % cols) * cw;
        let oy = (idx / cols) * ch;
        for y in 0..ch {
            let src = y * cw * 4;
            let dst = ((oy + y) * full_w + ox) * 4;
            if src + cw * 4 <= tile.len() && dst + cw * 4 <= full.len() {
                full[dst..dst + cw * 4].copy_from_slice(&tile[src..src + cw * 4]);
            }
        }
        for x in 0..cw {
            let p = (oy * full_w + ox + x) * 4;
            full[p] = 56; full[p + 1] = 66; full[p + 2] = 84; full[p + 3] = 255;
        }
        for y in 0..ch {
            let p = ((oy + y) * full_w + ox) * 4;
            full[p] = 56; full[p + 1] = 66; full[p + 2] = 84; full[p + 3] = 255;
        }
        let tag: String = name.to_uppercase().chars().take(16).collect();
        draw_filmstrip_badge(&mut full, full_w, full_h, ox + 6, oy + 6, &tag, [120, 235, 255]);
    }
    encode_png(full_w as u32, full_h as u32, &full)
}
