use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::math::{Mat4, Vec3};
use crate::mesh::{create_primitive, Mesh};
use crate::particles::evaluate_emitter_at;
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{generate_texture_maps_min_res, hex_to_rgb_f32};
use crate::vfx::{evaluate_vfx_frame_cached, VfxFrame};
use super::env::{load_hdri_cached, srgb_to_lin, RenderEnv, TonemapMode};
use super::shadow::{build_csm_shadow_map, ShadowTri};
use super::tex_filter::get_or_build_mip_chain;
use super::{PreparedMat, PreparedRenderScene, PreparedWorldObj, RenderFog, RenderLight};

fn detect_tex_has_alpha(tm: &crate::textures::TextureMaps) -> bool {
    let step = (tm.albedo.len() / 4 / 2048).max(1);
    for px in tm.albedo.chunks_exact(4).step_by(step) {
        if px[3] < 250 {
            return true;
        }
    }
    false
}
pub(crate) fn compute_vertex_curvature(wpos: &[Vec3], wnrm: &[Vec3], indices: &[u32]) -> Vec<f32> {
    let n = wpos.len();
    if n < 3 || indices.len() < 3 {
        return vec![0.0; n];
    }
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in wpos {
        bmin = bmin.min(p);
        bmax = bmax.max(p);
    }
    let inv_cell = 1.0 / ((bmax - bmin).len() * 0.0008).max(1e-5);
    let mut key_to_c: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(n);
    let mut v_to_c = vec![0usize; n];
    let mut c_pos: Vec<Vec3> = Vec::new();
    let mut c_nrm: Vec<Vec3> = Vec::new();
    let mut c_cnt: Vec<u32> = Vec::new();

    for i in 0..n {
        let p = wpos[i];
        let k = (
            (p.x * inv_cell).round() as i32,
            (p.y * inv_cell).round() as i32,
            (p.z * inv_cell).round() as i32,
        );
        let ci = *key_to_c.entry(k).or_insert_with(|| {
            let id = c_pos.len();
            c_pos.push(Vec3::ZERO);
            c_nrm.push(Vec3::ZERO);
            c_cnt.push(0);
            id
        });
        v_to_c[i] = ci;
        c_pos[ci] = c_pos[ci] + p;
        c_nrm[ci] = c_nrm[ci] + wnrm[i];
        c_cnt[ci] += 1;
    }
    let nc = c_pos.len();
    for ci in 0..nc {
        if c_cnt[ci] > 0 {
            c_pos[ci] = c_pos[ci] * (1.0 / c_cnt[ci] as f32);
            c_nrm[ci] = c_nrm[ci].norm();
        }
    }

    let mut nb_sum = vec![Vec3::ZERO; nc];
    let mut nb_len = vec![0.0f32; nc];
    let mut nb_cnt = vec![0u32; nc];
    for t in indices.chunks_exact(3) {
        let (a, b, c) = (v_to_c[t[0] as usize], v_to_c[t[1] as usize], v_to_c[t[2] as usize]);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if u == v { continue; }
            let d = (c_pos[v] - c_pos[u]).len();
            if d > 1e-6 {
                nb_sum[u] = nb_sum[u] + c_pos[v];
                nb_len[u] += d;
                nb_cnt[u] += 1;
                nb_sum[v] = nb_sum[v] + c_pos[u];
                nb_len[v] += d;
                nb_cnt[v] += 1;
            }
        }
    }

    let mut c_curv = vec![0.0f32; nc];
    for ci in 0..nc {
        if nb_cnt[ci] > 0 {
            let inv = 1.0 / nb_cnt[ci] as f32;
            let avg_p = nb_sum[ci] * inv;
            let avg_e = (nb_len[ci] * inv).max(1e-4);
            let lap = c_pos[ci] - avg_p;
            c_curv[ci] = (lap.dot(c_nrm[ci]) / avg_e * 2.2).clamp(-1.0, 1.0);
        }
    }
    v_to_c.into_iter().map(|ci| c_curv[ci]).collect()
}

pub(super) fn is_scene_static_for_turntable(engine: &SceneEngine) -> bool {
    if !engine.state.emitters.is_empty()
        || !engine.state.vfx_stacks.is_empty()
        || engine.state.camera.shake.is_some()
    {
        return false;
    }
    if engine
        .state
        .objects
        .iter()
        .any(|o| o.anim.is_some() || o.kind.starts_with("vfx_"))
    {
        return false;
    }
    if engine
        .state
        .materials
        .values()
        .any(|m| m.vfx.is_some() || m.vfx_disp.abs() > 1e-4)
    {
        return false;
    }
    engine
        .active_clip()
        .map(|c| c.tracks.is_empty() && c.events.is_empty() && c.hitstops.is_empty())
        .unwrap_or(true)
}

/// Byte-budgeted LRU decode cache for external `img:` VFX flipbooks & sprites (avoids re-decoding every GIF/filmstrip frame!).
fn decode_image_cached(clean_path: &str) -> Option<Arc<(u32, u32, Vec<u8>)>> {
    struct ImgLru {
        entries: Vec<(String, Arc<(u32, u32, Vec<u8>)>, usize)>,
        total_bytes: usize,
        max_bytes: usize,
    }
    static CACHE: OnceLock<Mutex<ImgLru>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mb = std::env::var("MESHFORGE_IMG_CACHE_MB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(16)
            .clamp(4, 256);
        Mutex::new(ImgLru {
            entries: Vec::with_capacity(8),
            total_bytes: 0,
            max_bytes: mb * 1024 * 1024,
        })
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.entries.iter().position(|(k, _, _)| k == clean_path) {
            let entry = guard.entries.remove(pos);
            let arc = Arc::clone(&entry.1);
            guard.entries.push(entry);
            return Some(arc);
        }
    }
    let bytes = std::fs::read(clean_path).ok()?;
    let decoded = Arc::new(crate::textures::decode_image_rgba(&bytes)?);
    let mem_bytes = decoded.2.len();
    if let Ok(mut guard) = cache.lock() {
        while !guard.entries.is_empty() && (guard.entries.len() >= 8 || guard.total_bytes + mem_bytes > guard.max_bytes) {
            let removed = guard.entries.remove(0);
            guard.total_bytes = guard.total_bytes.saturating_sub(removed.2);
        }
        if mem_bytes <= guard.max_bytes {
            guard.total_bytes += mem_bytes;
            guard.entries.push((clean_path.to_string(), Arc::clone(&decoded), mem_bytes));
        }
    }
    Some(decoded)
}

fn load_image_as_vfx_frame(path: &str, tint_lin: [f32; 3], em_int: f32, t: f32, dur: f32) -> Option<Arc<VfxFrame>> {
    let raw_path = path.trim().strip_prefix("img:").unwrap_or(path.trim());
    let mut clean_path = raw_path;
    let mut fb_grid: Option<(u32, u32)> = None;
    if let Some((p, rest)) = raw_path.split_once(',') {
        clean_path = p.trim();
        for kv in rest.split(',') {
            if let Some((k, v)) = kv.split_once('=') {
                if k.trim().eq_ignore_ascii_case("fb") || k.trim().eq_ignore_ascii_case("flipbook") {
                    if let Some((cs, rs)) = v.trim().split_once('x') {
                        if let (Ok(c), Ok(r)) = (cs.parse::<u32>(), rs.parse::<u32>()) {
                            fb_grid = Some((c.clamp(1, 8), r.clamp(1, 8)));
                        }
                    }
                }
            }
        }
    }
    let decoded = decode_image_cached(clean_path)?;
    let (w, h, ref full_rgba) = *decoded;
    let (out_w, out_h, rgba) = if let Some((cols, rows)) = fb_grid {
        let total = (cols * rows).max(1);
        let u = (t / dur.max(0.1)).fract().abs();
        let fi = ((u * total as f32).floor() as u32).min(total - 1);
        let cw = (w / cols).max(1);
        let ch = (h / rows).max(1);
        let ox = (fi % cols) * cw;
        let oy = (fi / cols) * ch;
        let mut cell = vec![0u8; (cw * ch * 4) as usize];
        for y in 0..ch {
            let src = (((oy + y) * w + ox) * 4) as usize;
            let dst = (y * cw * 4) as usize;
            let len = (cw * 4) as usize;
            if src + len <= full_rgba.len() {
                cell[dst..dst + len].copy_from_slice(&full_rgba[src..src + len]);
            }
        }
        (cw, ch, cell)
    } else {
        (w, h, full_rgba.clone())
    };
    let n = (out_w as usize) * (out_h as usize);
    let mut hdr = Vec::with_capacity(n);
    let gain = em_int.max(0.25);
    for px in rgba.chunks_exact(4) {
        let srgb = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
        let lin = srgb_to_lin(srgb);
        hdr.push([lin[0] * tint_lin[0] * gain, lin[1] * tint_lin[1] * gain, lin[2] * tint_lin[2] * gain]);
    }
    Some(Arc::new(VfxFrame { width: out_w, height: out_h, rgba, hdr_emissive: hdr }))
}

pub(crate) fn apply_impact_frame_rgba(rgba: &mut [u8], width: usize, height: usize, hex_tint: &str) {
    // Sakuga high-contrast anime impact frame with adaptive percentile cutoff + aspect-accurate radial focus speedlines
    // Supports `#hex` tint as well as semantic keywords `bw` (pure monochrome) and `invert`/`dark`/`neg` (inverted high-contrast).
    let low = hex_tint.trim().to_ascii_lowercase();
    let force_invert = matches!(low.as_str(), "invert" | "neg" | "negative" | "dark");
    let force_bw = matches!(low.as_str(), "bw" | "mono" | "monochrome" | "ink");
    let tc = if force_invert {
        [0.05, 0.05, 0.08]
    } else if force_bw {
        [1.0, 1.0, 1.0]
    } else {
        hex_to_rgb_f32(hex_tint)
    };
    let is_dark = force_invert || (tc[0] + tc[1] + tc[2]) < 0.45;
    let total_px = rgba.len() / 4;
    if total_px == 0 || width == 0 || height == 0 { return; }
    let w = width;
    let h = height;
    // Compute 74th-percentile luma threshold so impact frame NEVER floods the whole ground plane white!
    let mut hist = [0u32; 64];
    for px in rgba.chunks_exact(4) {
        let lum = (px[0] as u32 * 77 + px[1] as u32 * 150 + px[2] as u32 * 29) >> 8;
        hist[(lum as usize >> 2).min(63)] += 1;
    }
    let target_hi = (total_px as f32 * 0.76) as u32;
    let target_lo = (total_px as f32 * 0.34) as u32;
    let (mut acc, mut thr_hi, mut thr_lo) = (0u32, 0.72f32, 0.28f32);
    let (mut got_lo, mut got_hi) = (false, false);
    for (bi, &cnt) in hist.iter().enumerate() {
        acc += cnt;
        if !got_lo && acc >= target_lo { thr_lo = ((bi as f32 + 0.5) / 64.0).clamp(0.16, 0.45); got_lo = true; }
        if !got_hi && acc >= target_hi { thr_hi = ((bi as f32 + 0.5) / 64.0).clamp(0.55, 0.90); got_hi = true; }
    }
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let max_r = cx.hypot(cy).max(1.0);
    for (idx, px) in rgba.chunks_exact_mut(4).enumerate() {
        let x = (idx % w) as f32 - cx;
        let y = (idx / w) as f32 - cy;
        let r = x.hypot(y) / max_r;
        let ang = y.atan2(x);
        // Sharp radial sakuga speedlines framing outer edges
        let spokes = ((ang * 28.0).sin().abs().powf(6.0) + (ang * 47.0 + 1.2).cos().abs().powf(8.0) * 0.65).clamp(0.0, 1.0);
        let speedline = if r > 0.42 && spokes > 0.62 { (r - 0.42) * 1.4 } else { 0.0 };
        let lum = (px[0] as f32 * 0.299 + px[1] as f32 * 0.587 + px[2] as f32 * 0.114) / 255.0;
        let (r_out, g_out, b_out) = if speedline > 0.25 {
            (0.03, 0.02, 0.05)
        } else if is_dark {
            if lum > thr_hi { (0.04, 0.03, 0.06) } else if lum < thr_lo { (0.95, 0.95, 0.98) } else { (tc[0] * 0.45, tc[1] * 0.45, tc[2] * 0.45) }
        } else if lum > thr_hi {
            (0.98 * (0.4 + 0.6 * tc[0]), 0.98 * (0.4 + 0.6 * tc[1]), 0.98 * (0.4 + 0.6 * tc[2]))
        } else if lum > thr_lo {
            // Crisp chromatic midtone accent band instead of 1-bit jagged noise
            let sat = (lum - thr_lo) / (thr_hi - thr_lo).max(0.05);
            let k = 0.16 + sat * 0.34;
            (k * (0.35 + 0.65 * tc[0]), k * (0.35 + 0.65 * tc[1]), k * (0.35 + 0.65 * tc[2]))
        } else {
            (0.03, 0.02, 0.05)
        };
        px[0] = (r_out.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (g_out.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (b_out.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

pub(crate) fn parse_impact_event_arg(arg: &str) -> (&str, f32) {
    let mut parts = arg.split(|c| c == ',' || c == ' ').filter(|s| !s.is_empty());
    let first = parts.next();
    let (mode, dur_tok) = match first {
        Some(s) if s.starts_with('#')
            || matches!(s.to_ascii_lowercase().as_str(), "bw" | "mono" | "monochrome" | "ink" | "invert" | "neg" | "negative" | "dark") =>
        {
            (s, parts.next())
        }
        Some(s) if s.parse::<f32>().is_ok() => ("#ffffff", Some(s)),
        _ => ("#ffffff", parts.next()),
    };
    let dur = dur_tok.and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.065).clamp(0.015, 0.5);
    (mode, dur)
}

pub(super) fn prepare_render_scene(engine: &SceneEngine, min_tex_res: u32, shadow_res: usize) -> PreparedRenderScene {
    prepare_render_scene_inner(engine, min_tex_res, shadow_res, None)
}

pub(super) fn prepare_render_scene_weights(
    engine: &SceneEngine,
    min_tex_res: u32,
    shadow_res: usize,
    bone_filter: Option<&str>,
) -> PreparedRenderScene {
    prepare_render_scene_inner(engine, min_tex_res, shadow_res, Some(bone_filter))
}

fn weight_heat_rgb(w: f32) -> [f32; 4] {
    let t = w.clamp(0.0, 1.0);
    if t < 0.01 {
        return [0.12, 0.14, 0.22, 1.0];
    }
    let (r, g, b) = if t < 0.25 {
        let u = t / 0.25;
        (0.08, 0.25 + 0.65 * u, 0.92)
    } else if t < 0.50 {
        let u = (t - 0.25) / 0.25;
        (0.08 + 0.20 * u, 0.90, 0.92 - 0.72 * u)
    } else if t < 0.75 {
        let u = (t - 0.50) / 0.25;
        (0.28 + 0.68 * u, 0.90 - 0.15 * u, 0.20 - 0.15 * u)
    } else {
        let u = (t - 0.75) / 0.25;
        (0.96, 0.75 - 0.65 * u, 0.05)
    };
    [r, g, b, 1.0]
}

fn bone_id_rgb(bi: usize) -> [f32; 4] {
    let h = (bi as u32).wrapping_add(1).wrapping_mul(2654435761) ^ 0x9E37_79B9;
    let r = (((h) & 0xFF) as f32 / 255.0) * 0.72 + 0.22;
    let g = (((h >> 8) & 0xFF) as f32 / 255.0) * 0.72 + 0.22;
    let b = (((h >> 16) & 0xFF) as f32 / 255.0) * 0.72 + 0.22;
    [r, g, b, 1.0]
}

fn prepare_render_scene_inner(
    engine: &SceneEngine,
    min_tex_res: u32,
    shadow_res: usize,
    weight_mode: Option<Option<&str>>,
) -> PreparedRenderScene {
    let default_mat = MaterialDef::default_mat("default");
    let mut mats: Vec<PreparedMat> = Vec::with_capacity(engine.state.materials.len().max(1));
    let mut mat_map: HashMap<String, usize> = HashMap::with_capacity(engine.state.materials.len());
    let mut vfx_dedup: HashMap<&str, Arc<VfxFrame>> = HashMap::new();

    let cur_t = engine.state.timeline.time;
    for (id, mat) in &engine.state.materials {
        mat_map.insert(id.clone(), mats.len());
        let (col_ov, anim_em_int, anim_opacity) = engine.resolved_material_at(mat, cur_t);
        let base_srgb = col_ov.unwrap_or_else(|| hex_to_rgb_f32(&mat.color));
        let base_lin_pre = srgb_to_lin(base_srgb);
        let vfx_frame = mat.vfx.as_deref().and_then(|vid| {
            if let Some(cached) = vfx_dedup.get(vid) {
                return Some(Arc::clone(cached));
            }
            if vid.starts_with("img:") {
                let arc = load_image_as_vfx_frame(vid, base_lin_pre, anim_em_int.max(1.0), cur_t, engine.state.timeline.duration)?;
                vfx_dedup.insert(vid, Arc::clone(&arc));
                return Some(arc);
            }
            engine.state.vfx_stacks.get(vid).map(|stack| {
                let vfx_res = min_tex_res.clamp(256, 512);
                let arc = evaluate_vfx_frame_cached(stack, cur_t, vfx_res);
                vfx_dedup.insert(vid, Arc::clone(&arc));
                arc
            })
        }).or_else(|| {
            if (mat.blend == "add" || mat.blend == "alpha") && mat.texture.as_ref().map(|t| t.kind == "img").unwrap_or(false) {
                let data = &mat.texture.as_ref().unwrap().data;
                load_image_as_vfx_frame(data, base_lin_pre, anim_em_int.max(1.0), cur_t, engine.state.timeline.duration)
            } else {
                None
            }
        });
        let tex_arc = mat.texture.as_ref().map(|r| generate_texture_maps_min_res(r, min_tex_res));
        let tex_has_alpha = tex_arc.as_deref().map(detect_tex_has_alpha).unwrap_or(false);
        let tex_mips = tex_arc.as_ref().map(get_or_build_mip_chain);
        let is_water_tex = mat.blend == "water"
            || ((mat.blend == "opaque" || mat.blend == "water")
                && mat.texture.as_ref().map(|t| {
                    matches!(t.kind.as_str(), "water" | "ocean" | "waves" | "sea")
                }).unwrap_or(false));
        let is_pbr_alpha_cutout = tex_has_alpha
            && mat.shade == "pbr"
            && anim_em_int <= 0.01
            && vfx_frame.is_none()
            && mat.volumetric <= 0.01
            && mat.vfx_ramp.is_empty()
            && mat.transmission <= 0.03
            && (mat.blend == "alpha" || mat.alpha_cut[0] > 0.0);
        let alpha_test = if is_pbr_alpha_cutout {
            mat.alpha_cut[0].max(0.45).clamp(0.15, 0.92)
        } else {
            0.0
        };
        let has_uv_fx = mat.fade_u[0] > 1e-4
            || mat.fade_u[1] > 1e-4
            || mat.fade_v[0] > 1e-4
            || mat.fade_v[1] > 1e-4
            || mat.fade_r[0] > 1e-4
            || mat.fade_r[1] > 1e-4
            || mat.streaks[1] > 1e-4
            || mat.alpha_noise[1] > 1e-4
            || mat.erode[0] > 1e-4
            || (!is_pbr_alpha_cutout && mat.alpha_cut[0] > 1e-4)
            || mat.dissolve[0] > 1e-4
            || mat.volumetric > 0.01;
        let anim_clip_u = engine.resolved_clip_u_at(None, mat, cur_t);
        let blend = if is_water_tex {
            4
        } else if is_pbr_alpha_cutout {
            0
        } else if mat.blend == "refract" || mat.refract > 0.001 {
            3
        } else if vfx_frame.is_some() {
            if mat.blend == "alpha" { 1 } else { 2 }
        } else if mat.blend == "add" {
            2
        } else if mat.blend == "glass" || (mat.blend == "opaque" && mat.transmission > 0.03) {
            5
        } else if mat.blend == "alpha" || mat.opacity < 0.99 || anim_opacity < 0.99 || has_uv_fx {
            1
        } else {
            0
        };
        let eff_rough = if is_water_tex && mat.roughness >= 0.45 {
            0.06
        } else {
            mat.roughness.clamp(0.06, 1.0)
        };
        let eff_cc = if is_water_tex {
            mat.clearcoat.max(0.75).clamp(0.0, 1.0)
        } else {
            mat.clearcoat.clamp(0.0, 1.0)
        };
        let eff_opacity = anim_opacity.clamp(0.0, 1.0);
        let shade = match mat.shade.as_str() {
            "unlit" | "flat" | "pixel" => 2,
            "toon" | "cel" => 1,
            _ => 0,
        };
        let em_mask = match mat.em_mask.as_deref() {
            Some("high") | Some("bright") => 1,
            Some("low") | Some("dark") => 2,
            Some("edge") | Some("rim") => 3,
            _ => 0,
        };
        let mut ramp_cols = [[0.0f32; 3]; 3];
        let ramp_stops = mat.vfx_ramp.len().min(3) as u8;
        for (ri, hex) in mat.vfx_ramp.iter().take(3).enumerate() {
            ramp_cols[ri] = srgb_to_lin(hex_to_rgb_f32(hex));
        }
        let ramp_mode = match mat.ramp_mode.as_str() {
            "v" | "across" | "width" => 1,
            "u" | "along" | "length" => 2,
            "radial" | "ring" | "disc" => 3,
            "fresnel" | "rim" => 4,
            _ => 0, // center_v (hot center spine -> colored edges)
        };
        mats.push(PreparedMat {
            base_lin: base_lin_pre,
            em_lin: srgb_to_lin(hex_to_rgb_f32(&mat.emissive)),
            em_int: anim_em_int,
            rough: eff_rough,
            metal: if is_water_tex { 0.0 } else { mat.metallic.clamp(0.0, 1.0) },
            clearcoat: eff_cc,
            sss: mat.sss.clamp(0.0, 1.0),
            sheen: mat.sheen.clamp(0.0, 1.0),
            iridescence: mat.iridescence.clamp(0.0, 1.0),
            opacity: eff_opacity,
            alpha_test,
            tex_has_alpha,
            transmission: mat.transmission.clamp(0.0, 1.0),
            ior: mat.ior.clamp(1.02, 2.5),
            blend,
            shade,
            outline: mat.outline.max(0.0),
            outline_lin: mat.outline_color.as_deref()
                .map(|h| srgb_to_lin(hex_to_rgb_f32(h)))
                .unwrap_or([0.0006, 0.0005, 0.0014]),
            outline_ei: mat.outline_emissive.max(0.0),
            bloom: mat.bloom.clamp(0.0, 3.0),
            soft_fade: mat.soft_fade.clamp(0.0, 3.0),
            fresnel: mat.fresnel.clamp(0.0, 5.0),
            refract: mat.refract.clamp(0.0, 2.0),
            bump_scale: mat.texture.as_ref().map(|t| t.bump).unwrap_or(0.0),
            uv_scale: if mat.uv_world_scale > 1e-4 { [mat.uv_world_scale * 2.0, mat.uv_world_scale * 2.0] } else { mat.uv_scale },
            triplanar: mat.triplanar || mat.uv_world_scale > 1e-4,
            top_lin: mat.top_color.as_deref().map(|c| {
                let rgb = hex_to_rgb_f32(c);
                let sat = mat.top_sat.clamp(0.0, 2.5);
                let l = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                srgb_to_lin([
                    (l + (rgb[0] - l) * sat).clamp(0.0, 1.0),
                    (l + (rgb[1] - l) * sat).clamp(0.0, 1.0),
                    (l + (rgb[2] - l) * sat).clamp(0.0, 1.0),
                ])
            }).unwrap_or([0.0; 3]),
            top_amt: if mat.top_color.is_some() { mat.top_amount.clamp(0.0, 1.5) } else { 0.0 },
            cav_lin: mat.cavity_color.as_deref().map(|c| srgb_to_lin(hex_to_rgb_f32(c))).unwrap_or([0.0; 3]),
            cav_amt: if mat.cavity_color.is_some() { mat.cavity_amount.clamp(0.0, 1.0) } else { 0.0 },
            edge_lin: mat.edge_color.as_deref().map(|c| srgb_to_lin(hex_to_rgb_f32(c))).unwrap_or([0.0; 3]),
            edge_amt: if mat.edge_color.is_some() { mat.edge_amount.clamp(0.0, 1.0) } else { 0.0 },
            em_mask,
            em_thresh: mat.em_thresh.clamp(0.05, 0.98),
            fade_u: mat.fade_u,
            fade_v: mat.fade_v,
            fade_r: mat.fade_r,
            clip_u: anim_clip_u,
            streaks: mat.streaks,
            alpha_noise: mat.alpha_noise,
            erode: mat.erode,
            alpha_cut: mat.alpha_cut,
            uv_swap: mat.uv_swap,
            ramp_cols,
            ramp_stops,
            ramp_mode,
            uv_scroll: mat.uv_scroll,
            fresnel_fade: mat.fresnel_fade.clamp(0.0, 6.0),
            sort_layer: mat.sort_layer.clamp(-8, 8),
            cutout: mat.cutout,
            tear_u: mat.tear_u.clamp(0.0, 0.95),
            volumetric: mat.volumetric.clamp(0.0, 1.0),
            dissolve: mat.dissolve,
            dissolve_lin: mat.dissolve_color.as_deref()
                .map(|c| srgb_to_lin(hex_to_rgb_f32(c)))
                .unwrap_or_else(|| {
                    let e = srgb_to_lin(hex_to_rgb_f32(&mat.emissive));
                    if e[0] + e[1] + e[2] > 0.01 { e } else { srgb_to_lin(hex_to_rgb_f32("#ffaa33")) }
                }),
            dissolve_int: mat.dissolve_intensity.clamp(0.0, 15.0),
            tex: tex_arc,
            tex_mips,
            vfx: vfx_frame,
        });
    }
    let def_idx = *mat_map.get("default").unwrap_or(&0);
    if mats.is_empty() {
        mats.push(PreparedMat {
            base_lin: srgb_to_lin(hex_to_rgb_f32(&default_mat.color)),
            em_lin: [0.0; 3], em_int: 0.0, rough: 0.55, metal: 0.1, clearcoat: 0.0, sss: 0.0,
            sheen: 0.0, iridescence: 0.0,
            opacity: 1.0, alpha_test: 0.0, tex_has_alpha: false, transmission: 0.0, ior: 1.5, blend: 0, shade: 0, outline: 0.0, outline_lin: [0.0006, 0.0005, 0.0014], outline_ei: 0.0, bloom: 1.0,
            soft_fade: 0.38, fresnel: 0.0, refract: 0.0,
            bump_scale: 0.0, uv_scale: [1.0, 1.0], triplanar: false,
            top_lin: [0.0; 3], top_amt: 0.0, cav_lin: [0.0; 3], cav_amt: 0.0, edge_lin: [0.0; 3], edge_amt: 0.0,
            em_mask: 0, em_thresh: 0.55, fade_u: [0.0; 2], fade_v: [0.0; 2], fade_r: [0.0; 2], clip_u: [0.0, 1.0], streaks: [0.0; 2], alpha_noise: [0.0; 2], erode: [0.0; 2], alpha_cut: [0.0; 2], uv_swap: false,
            ramp_cols: [[0.0; 3]; 3], ramp_stops: 0, ramp_mode: 0, uv_scroll: [0.0; 2],
            fresnel_fade: 0.0, sort_layer: 0, cutout: [0.0; 2], tear_u: 0.0,
            volumetric: 0.0, dissolve: [0.0, 4.0, 0.09], dissolve_lin: [1.0, 0.45, 0.05], dissolve_int: 3.2,
            tex: None, tex_mips: None, vfx: None,
        });
    }

    let mut lights: Vec<RenderLight> = engine
        .state
        .lights
        .iter()
        .map(|l| {
            let kind = match l.kind.as_str() {
                "dir" => 0u8,
                "area" => 2u8,
                "spot" => 3u8,
                _ => 1u8,
            };
            let (l_pos, l_col_ov, l_int) = engine.resolved_light_at(l, cur_t);
            let lp = Vec3::from_arr(l_pos);
            let lt = Vec3::from_arr(l.target);
            let aim = (lt - lp).norm();
            let half_a = (l.angle.clamp(5.0, 140.0) * 0.5).to_radians();
            let col_srgb = l_col_ov.unwrap_or_else(|| hex_to_rgb_f32(&l.color));
            RenderLight {
                kind,
                pos: if kind == 0 { lp.norm() } else { lp },
                dir: if aim.len_sq() > 1e-4 { aim } else { Vec3::new(0.0, -1.0, 0.0) },
                col: srgb_to_lin(col_srgb),
                intensity: l_int * 2.1,
                size: l.size.max(0.1),
                cos_outer: half_a.cos(),
                cos_inner: (half_a * 0.65).cos(),
            }
        })
        .collect();
    let fog = engine.state.fog.as_ref().map(|f| RenderFog {
        col: srgb_to_lin(hex_to_rgb_f32(&f.color)),
        density: f.density.clamp(0.0, 1.0),
        height: f.height.max(0.2),
        near: f.near.max(0.0),
        far: f.far.max(0.0),
    });
    let key_dir = lights.first().map(|l| if l.kind == 0 { l.pos } else { l.pos.norm() }).unwrap_or_else(|| Vec3::new(5.0, 9.0, 6.0).norm());

    let built = engine.build_all_meshes();
    let est_tris: usize = built.iter().map(|(_, m, _)| m.indices.len() / 3).sum();
    let mut shadow_tris: Vec<ShadowTri> = Vec::with_capacity(est_tris);
    let mut objs: Vec<PreparedWorldObj> = Vec::with_capacity(built.len());
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut all_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut all_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_explicit_ground = false;

    for (obj, mut mesh_arc, wm) in built {
        if let Some(bone_filter) = weight_mode {
            let n_v = mesh_arc.positions.len();
            let mut wcols = vec![[0.34f32, 0.35, 0.39, 1.0]; n_v];
            if let Some(rig) = engine.state.rigs.values().find(|r| r.bindings.iter().any(|b| b == &obj.id)) {
                {
                    let raw_m = engine.get_object_mesh(obj);
                    if raw_m.positions.len() == n_v {
                        let rest_wm = engine.rest_world_matrix(&obj.id);
                        let sw = engine.get_skin_weights(obj, &raw_m, rest_wm, rig);
                        if let Some(pat) = bone_filter {
                            let pat_low = pat.to_ascii_lowercase();
                            let match_bones: Vec<bool> = rig
                                .bones
                                .iter()
                                .map(|b| {
                                    let bl = b.name.to_ascii_lowercase();
                                    bl == pat_low || bl.contains(&pat_low)
                                })
                                .collect();
                            for vi in 0..n_v {
                                let mut w_sum = 0.0f32;
                                for slot in 0..4 {
                                    let bi = sw.joints[vi][slot] as usize;
                                    if bi < match_bones.len() && match_bones[bi] {
                                        w_sum += sw.weights[vi][slot];
                                    }
                                }
                                wcols[vi] = weight_heat_rgb(w_sum);
                            }
                        } else {
                            for vi in 0..n_v {
                                let mut best_b = 0usize;
                                let mut best_w = 0.0f32;
                                for slot in 0..4 {
                                    if sw.weights[vi][slot] > best_w {
                                        best_w = sw.weights[vi][slot];
                                        best_b = sw.joints[vi][slot] as usize;
                                    }
                                }
                                wcols[vi] = if best_w > 0.01 { bone_id_rgb(best_b) } else { [0.22, 0.23, 0.27, 1.0] };
                            }
                        }
                    }
                }
            }
            let mut m_clone = (*mesh_arc).clone();
            m_clone.colors = wcols;
            mesh_arc = Arc::new(m_clone);
        }
        let is_ground_obj = obj.kind == "plane" || obj.kind == "terrain" || obj.kind == "floor";
        if is_ground_obj { has_explicit_ground = true; }
        let base_mat_idx = *mat_map.get(&obj.material).unwrap_or(&def_idx);
        let mut mat_idx = base_mat_idx;
        if let Some(src_mat) = engine.state.materials.get(&obj.material) {
            let (col_ov, em_i, op) = engine.resolved_object_mat_at(obj, src_mat, cur_t);
            let obj_clip_u = engine.resolved_clip_u_at(Some(&obj.id), src_mat, cur_t);
            if op <= 0.001 || obj_clip_u[1] <= obj_clip_u[0] + 1e-4 {
                continue;
            }
            let base = &mats[base_mat_idx];
            // Wire `tex_speed=` on vfx_ribbon/vfx_beam/vfx_trail into shader uv_scroll so fade_u always stays in [0..1]
            let prim_tex_speed: Option<f32> = if base.uv_scroll[0].abs() < 1e-4
                && matches!(obj.kind.as_str(), "vfx_ribbon" | "ribbon" | "vfx_beam" | "vfx_trail")
            {
                obj.params
                    .iter()
                    .find_map(|p| p.strip_prefix("tex_speed=").and_then(|v| v.parse::<f32>().ok()))
                    .filter(|s| s.abs() > 1e-4)
            } else {
                None
            };
            if col_ov.is_some()
                || (em_i - base.em_int).abs() > 1e-3
                || (op - base.opacity).abs() > 1e-3
                || (obj_clip_u[0] - base.clip_u[0]).abs() > 1e-3
                || (obj_clip_u[1] - base.clip_u[1]).abs() > 1e-3
                || prim_tex_speed.is_some()
            {
                let mut cloned = PreparedMat {
                    base_lin: col_ov.map(srgb_to_lin).unwrap_or(base.base_lin),
                    em_lin: base.em_lin,
                    em_int: em_i,
                    rough: base.rough,
                    metal: base.metal,
                    clearcoat: base.clearcoat,
                    sss: base.sss,
                    sheen: base.sheen,
                    iridescence: base.iridescence,
                    opacity: op,
                    alpha_test: base.alpha_test,
                    tex_has_alpha: base.tex_has_alpha,
                    transmission: base.transmission,
                    ior: base.ior,
                    blend: if base.blend == 0 && op < 0.99 { 1 } else { base.blend },
                    shade: base.shade,
                    outline: base.outline,
                    outline_lin: base.outline_lin,
                    outline_ei: base.outline_ei,
                    bloom: base.bloom,
                    soft_fade: base.soft_fade,
                    fresnel: base.fresnel,
                    refract: base.refract,
                    bump_scale: base.bump_scale,
                    uv_scale: base.uv_scale,
                    triplanar: base.triplanar,
                    top_lin: base.top_lin,
                    top_amt: base.top_amt,
                    cav_lin: base.cav_lin,
                    cav_amt: base.cav_amt,
                    edge_lin: base.edge_lin,
                    edge_amt: base.edge_amt,
                    em_mask: base.em_mask,
                    em_thresh: base.em_thresh,
                    fade_u: base.fade_u,
                    fade_v: base.fade_v,
                    fade_r: base.fade_r,
                    clip_u: obj_clip_u,
                    streaks: base.streaks,
                    alpha_noise: base.alpha_noise,
                    erode: base.erode,
                    alpha_cut: base.alpha_cut,
                    uv_swap: base.uv_swap,
                    ramp_cols: base.ramp_cols,
                    ramp_stops: base.ramp_stops,
                    ramp_mode: base.ramp_mode,
                    uv_scroll: if let Some(ts) = prim_tex_speed { [-ts, base.uv_scroll[1]] } else { base.uv_scroll },
                    fresnel_fade: base.fresnel_fade,
                    sort_layer: base.sort_layer,
                    cutout: base.cutout,
                    tear_u: base.tear_u,
                    volumetric: base.volumetric,
                    dissolve: base.dissolve,
                    dissolve_lin: base.dissolve_lin,
                    dissolve_int: base.dissolve_int,
                    tex: base.tex.clone(),
                    tex_mips: base.tex_mips.clone(),
                    vfx: base.vfx.clone(),
                };
                if let Some(c) = col_ov {
                    if src_mat.blend == "add" || src_mat.shade == "unlit" {
                        cloned.em_lin = srgb_to_lin(c);
                    }
                }
                mat_idx = mats.len();
                mats.push(cloned);
            }
            if let Some(ref rec) = src_mat.texture {
                if crate::textures::texture_needs_mesh_geo(rec) {
                    let mut geo_mat = mats[mat_idx].clone();
                    let gm_tex = crate::textures::generate_texture_maps_for_mesh(rec, &mesh_arc, &wm, min_tex_res);
                    geo_mat.tex_has_alpha = detect_tex_has_alpha(&gm_tex);
                    geo_mat.tex_mips = Some(get_or_build_mip_chain(&gm_tex));
                    geo_mat.tex = Some(gm_tex);
                    mat_idx = mats.len();
                    mats.push(geo_mat);
                }
            }
        }
        let is_fx = mats[mat_idx].blend != 0;
        let nm = wm.normal_matrix();
        let wpos: Vec<Vec3> = mesh_arc.positions.iter().map(|&p| wm.transform_point(Vec3::from_arr(p))).collect();
        let wnrm: Vec<Vec3> = mesh_arc.normals.iter().map(|&n| Mat4::transform_normal_with(&nm, Vec3::from_arr(n))).collect();

        for &p in &wpos {
            all_min = all_min.min(p);
            all_max = all_max.max(p);
            if !is_ground_obj {
                bmin = bmin.min(p);
                bmax = bmax.max(p);
            }
        }
        let is_unlit_emissive = mats[mat_idx].shade == 2 && mats[mat_idx].em_int > 0.05;
        let has_uvs = mesh_arc.uvs.len() == wpos.len();
        if !is_fx && !is_unlit_emissive && !obj.inverted_hull {
            for t in mesh_arc.indices.chunks_exact(3) {
                let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                let uvs = if has_uvs {
                    [mesh_arc.uvs[i0], mesh_arc.uvs[i1], mesh_arc.uvs[i2]]
                } else {
                    [[0.0; 2]; 3]
                };
                shadow_tris.push(ShadowTri {
                    p: [wpos[i0], wpos[i1], wpos[i2]],
                    uv: uvs,
                    mat_idx,
                });
            }
        }
        let is_open_kind = obj.kind.starts_with("vfx_")
            || matches!(
                obj.kind.as_str(),
                "plane"
                    | "floor"
                    | "terrain"
                    | "quad"
                    | "disc"
                    | "ring"
                    | "arc"
                    | "slash"
                    | "dome"
                    | "ribbon"
                    | "ribbon_curve"
                    | "billboard"
                    | "cloth"
                    | "cape"
                    | "membrane"
                    | "wing_sheet"
                    | "cape_sheet"
                    | "leaf"
                    | "foliage"
                    | "tree"
                    | "panel"
                    | "sheet"
                    | "custom"
                    | "import"
                    | "obj"
                    | "glb"
                    | "stl"
                    | "lathe"
                    | "loft"
                    | "sweep"
                    | "profile"
                    | "pipe"
                    | "tube"
            )
            || obj
                .mods
                .iter()
                .any(|m| m.starts_with("cut") || m.starts_with("slice") || m.starts_with("open"));
        let cull_mode = if obj.inverted_hull {
            let det3 = wm.m[0] * (wm.m[5] * wm.m[10] - wm.m[6] * wm.m[9])
                - wm.m[4] * (wm.m[1] * wm.m[10] - wm.m[2] * wm.m[9])
                + wm.m[8] * (wm.m[1] * wm.m[6] - wm.m[2] * wm.m[5]);
            if det3 < -1e-7 { -1 } else { 1 }
        } else if is_fx
            || is_open_kind
            || mats[mat_idx].opacity < 0.99
            || mats[mat_idx].alpha_test > 0.005
            || mats[mat_idx].blend != 0
            || mats[mat_idx].cutout[1] > 1e-4
            || mats[mat_idx].tear_u > 1e-4
        {
            0i8
        } else {
            let det3 = wm.m[0] * (wm.m[5] * wm.m[10] - wm.m[6] * wm.m[9])
                - wm.m[4] * (wm.m[1] * wm.m[10] - wm.m[2] * wm.m[9])
                + wm.m[8] * (wm.m[1] * wm.m[6] - wm.m[2] * wm.m[5]);
            if det3 > 1e-7 { 1 } else if det3 < -1e-7 { -1 } else { 0 }
        };
        let mut tri_mats = Vec::new();
        if !obj.face_mats.is_empty() {
            let n_tri = mesh_arc.indices.len() / 3;
            tri_mats.resize(n_tri, mat_idx);
            for (sel, mid) in &obj.face_mats {
                if let Some(&fm_idx) = mat_map.get(mid) {
                    for ti in crate::mesh::select_triangles(&mesh_arc, sel) {
                        if ti < n_tri {
                            tri_mats[ti] = fm_idx;
                        }
                    }
                }
            }
        }
        let needs_curv = mats[mat_idx].edge_amt > 0.005
            || mats[mat_idx].cav_amt > 0.005
            || tri_mats.iter().any(|&mi| mats[mi].edge_amt > 0.005 || mats[mi].cav_amt > 0.005);
        let vcurv = if needs_curv {
            compute_vertex_curvature(&wpos, &wnrm, &mesh_arc.indices)
        } else {
            Vec::new()
        };
        objs.push(PreparedWorldObj {
            wpos,
            wnrm,
            vcurv,
            mesh: mesh_arc,
            mat_idx,
            tri_mats,
            is_fx,
            cull_mode,
        });
    }

    // Auto-inject dynamic proxy point lights from active VFX meshes & emitters + instantiate 3D mesh debris particles
    let mut emitter_vfx: HashMap<String, Vec<Arc<VfxFrame>>> = HashMap::new();
    let mut proxy_lights_added = 0usize;
    for o in &objs {
        if proxy_lights_added >= 6 { break; }
        let m = &mats[o.mat_idx];
        if o.is_fx && m.blend == 2 {
            if let Some(ref vf) = m.vfx {
                if !o.wpos.is_empty() {
                    let mut csum = Vec3::ZERO;
                    for &p in &o.wpos { csum = csum + p; }
                    let center = csum * (1.0 / o.wpos.len() as f32);
                    let mut rgb_acc = [0.0f32; 3];
                    let step = (vf.hdr_emissive.len() / 64).max(1);
                    let mut cnt = 0.0f32;
                    for px in vf.hdr_emissive.iter().step_by(step) {
                        rgb_acc[0] += px[0]; rgb_acc[1] += px[1]; rgb_acc[2] += px[2];
                        cnt += 1.0;
                    }
                    if cnt > 0.0 {
                        let avg = [rgb_acc[0] / cnt, rgb_acc[1] / cnt, rgb_acc[2] / cnt];
                        let lum = (avg[0] * 0.3 + avg[1] * 0.59 + avg[2] * 0.11).min(3.0);
                        if lum > 0.08 {
                            let inv = 1.0 / lum.max(0.25);
                            lights.push(RenderLight {
                                kind: 1,
                                pos: center,
                                dir: Vec3::new(0.0, -1.0, 0.0),
                                col: [(avg[0] * inv).min(1.5), (avg[1] * inv).min(1.5), (avg[2] * inv).min(1.5)],
                                intensity: (lum * 1.45).clamp(0.35, 3.2),
                                size: 0.6,
                                cos_outer: 0.0,
                                cos_inner: 0.5,
                            });
                            proxy_lights_added += 1;
                        }
                    }
                }
            }
        }
    }

    for em in &engine.state.emitters {
        if !em.enabled { continue; }
        let origin = em
            .parent
            .as_deref()
            .and_then(|p| engine.resolve_anchor_world_pos_at(p, cur_t))
            .map(|v| [v.x + em.pos[0], v.y + em.pos[1], v.z + em.pos[2]])
            .unwrap_or(em.pos);
        if let Some(ref vid) = em.vfx {
            if !emitter_vfx.contains_key(vid) {
                if vid.starts_with("img:") {
                    let c1 = srgb_to_lin(hex_to_rgb_f32(&em.c1));
                    let dur = engine.state.timeline.duration.max(0.2);
                    let mut seq = Vec::with_capacity(8);
                    for fi in 0..8 {
                        let ft = (fi as f32 + 0.5) / 8.0 * dur;
                        if let Some(arc) = load_image_as_vfx_frame(vid, c1, em.intensity.max(1.0), ft, dur) {
                            seq.push(arc);
                        }
                    }
                    if !seq.is_empty() {
                        emitter_vfx.insert(vid.clone(), seq);
                    }
                } else if let Some(stack) = engine.state.vfx_stacks.get(vid) {
                    // 8-frame per-particle lifetime flipbook sequence (LRU-cached!)
                    let dur = stack.duration.max(0.2);
                    let mut seq = Vec::with_capacity(8);
                    for fi in 0..8 {
                        let ft = (fi as f32 + 0.35) / 8.0 * dur;
                        seq.push(evaluate_vfx_frame_cached(stack, ft, 128));
                    }
                    emitter_vfx.insert(vid.clone(), seq);
                }
            }
        }
        let Some(em_t) = engine.resolved_emitter_time_at(em, cur_t) else { continue; };
        let eff_em = engine.resolved_emitter_at(em, cur_t);
        let samples = evaluate_emitter_at(&eff_em, em_t, origin);
        if em.light_intensity > 0.02 && !samples.is_empty() && proxy_lights_added < 8 {
            let c1 = srgb_to_lin(hex_to_rgb_f32(&em.c1));
            let c2 = srgb_to_lin(hex_to_rgb_f32(&em.c2));
            let col = [c1[0] * 0.6 + c2[0] * 0.4, c1[1] * 0.6 + c2[1] * 0.4, c1[2] * 0.6 + c2[2] * 0.4];
            lights.push(RenderLight {
                kind: 1,
                pos: Vec3::from_arr(origin),
                dir: Vec3::new(0.0, -1.0, 0.0),
                col,
                intensity: (em.light_intensity * 1.35).min(4.0),
                size: 0.4,
                cos_outer: 0.0,
                cos_inner: 0.5,
            });
            proxy_lights_added += 1;
        }
        if let Some(ref mk) = em.mesh_kind {
            if !samples.is_empty() {
                let base_mesh = match mk.as_str() {
                    "cube" | "box" => create_primitive("box", &["1".into(), "1".into(), "1".into()]),
                    "ember" | "sphere" => create_primitive("ico", &["0.55".into(), "0".into()]),
                    "rock" => create_primitive("ico", &["0.65".into(), "1".into()]),
                    _ => create_primitive("pyramid", &["0.45".into(), "1.35".into(), "4".into()]),
                };
                let is_emissive = em.blend == "add";
                let c1 = srgb_to_lin(hex_to_rgb_f32(&em.c1));
                let m_idx = mats.len();
                mats.push(PreparedMat {
                    base_lin: c1,
                    em_lin: if is_emissive { c1 } else { [0.0; 3] },
                    em_int: if is_emissive { em.intensity * 0.7 } else { 0.0 },
                    rough: if is_emissive { 0.25 } else { 0.72 },
                    metal: 0.15,
                    clearcoat: 0.0,
                    sss: 0.0,
                    sheen: 0.0,
                    iridescence: 0.0,
                    opacity: 1.0,
                    alpha_test: 0.0,
                    tex_has_alpha: false,
                    transmission: 0.0,
                    ior: 1.5,
                    blend: 0,
                    shade: 0,
                    outline: 0.0,
                    outline_lin: [0.0006, 0.0005, 0.0014],
                    outline_ei: 0.0,
                    bloom: 1.0,
                    soft_fade: 0.0,
                    fresnel: 0.0,
                    refract: 0.0,
                    bump_scale: 0.0,
                    uv_scale: [1.0, 1.0],
                    triplanar: false,
                    top_lin: [0.0; 3],
                    top_amt: 0.0,
                    cav_lin: [0.0; 3],
                    cav_amt: 0.0,
                    edge_lin: [0.0; 3],
                    edge_amt: 0.0,
                    em_mask: 0,
                    em_thresh: 0.55,
                    fade_u: [0.0; 2],
                    fade_v: [0.0; 2],
                    fade_r: [0.0; 2],
                    clip_u: [0.0, 1.0],
                    streaks: [0.0; 2],
                    alpha_noise: [0.0; 2],
                    erode: [0.0; 2],
                    alpha_cut: [0.0; 2],
                    uv_swap: false,
                    ramp_cols: [[0.0; 3]; 3],
                    ramp_stops: 0,
                    ramp_mode: 0,
                    uv_scroll: [0.0; 2],
                    fresnel_fade: 0.0,
                    sort_layer: 0,
                    cutout: [0.0; 2],
                    tear_u: 0.0,
                    volumetric: 0.0,
                    dissolve: [0.0, 4.0, 0.09],
                    dissolve_lin: [1.0, 0.45, 0.05],
                    dissolve_int: 3.2,
                    tex: None,
                    tex_mips: None,
                    vfx: None,
                });
                let mut wpos = Vec::with_capacity(base_mesh.positions.len() * samples.len());
                let mut wnrm = Vec::with_capacity(base_mesh.normals.len() * samples.len());
                let mut uvs = Vec::with_capacity(base_mesh.uvs.len() * samples.len());
                let mut indices = Vec::with_capacity(base_mesh.indices.len() * samples.len());
                for p in samples.iter().take(96) {
                    let sc = (p.size * 0.95).max(0.008);
                    let wm = Mat4::from_trs(
                        p.pos,
                        [p.rot * 57.3, p.rot * 38.0, p.rot * 23.0],
                        [sc, sc, sc],
                    );
                    let nm = wm.normal_matrix();
                    let base_v = wpos.len() as u32;
                    for &vp in &base_mesh.positions {
                        let wp = wm.transform_point(Vec3::from_arr(vp));
                        all_min = all_min.min(wp);
                        all_max = all_max.max(wp);
                        wpos.push(wp);
                    }
                    for &vn in &base_mesh.normals {
                        wnrm.push(Mat4::transform_normal_with(&nm, Vec3::from_arr(vn)));
                    }
                    uvs.extend_from_slice(&base_mesh.uvs);
                    for &idx in &base_mesh.indices {
                        indices.push(base_v + idx);
                    }
                }
                objs.push(PreparedWorldObj {
                    wpos,
                    wnrm,
                    vcurv: Vec::new(),
                    mesh: Arc::new(Mesh {
                        positions: Vec::new(),
                        normals: Vec::new(),
                        uvs,
                        indices,
                        colors: Vec::new(),
                    }),
                    mat_idx: m_idx,
                    tri_mats: Vec::new(),
                    is_fx: false,
                    cull_mode: 1,
                });
            }
        }
    }

    let scenter = if shadow_tris.is_empty() { Vec3::ZERO } else { (bmin + bmax) * 0.5 };
    let srad = if shadow_tris.is_empty() { 3.0 } else { (bmax - bmin).len() * 0.5 };
    let (cam_pos, cam_tgt, _, _) = engine.resolved_camera_full_at(cur_t);
    let shadow_map = build_csm_shadow_map(
        &shadow_tris,
        &mats,
        key_dir,
        scenter,
        srad,
        cam_pos,
        cam_tgt,
        engine.state.camera.ortho,
        shadow_res,
    );
    let floor_y = if shadow_tris.is_empty() { 0.0 } else { bmin.y.min(0.0) };
    let mut env = RenderEnv::from_scene(engine.state.env.as_str(), &engine.state.env_def);
    env.stud_grid_step = 2.0 / engine.studs_scale();
    env.hdri = load_hdri_cached(&engine.state.env_def.hdri_path);
    let env_low = engine.state.env.to_ascii_lowercase();
    let tonemap = if engine.state.env_def.tonemap.trim().is_empty()
        && (env_low.starts_with("roblox_realistic") || env_low == "realistic")
    {
        TonemapMode::RobloxRealistic
    } else {
        TonemapMode::parse(&engine.state.env_def.tonemap)
    };
    let show_studio_floor = !has_explicit_ground && !shadow_tris.is_empty() && !env.is_void && (!env.is_white || env.cyclorama);

    PreparedRenderScene {
        mats, lights, fog, key_dir, objs, emitter_vfx, shadow_map,
        bmin: if all_min.x <= all_max.x { all_min } else { Vec3::ZERO },
        bmax: if all_min.x <= all_max.x { all_max } else { Vec3::ZERO },
        scenter, srad, floor_y, show_studio_floor, env, tonemap, cur_t,
    }
}
