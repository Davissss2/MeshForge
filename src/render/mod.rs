pub mod diag_overlay;
mod env;
mod gif;
mod post;
mod post_cinematic;
pub mod qa_diff;
mod raster;
mod shade;
mod shadow;
mod sky_cosmos;
mod water;

#[allow(unused_imports)]
pub use env::build_light_rig_preset;
#[allow(unused_imports)]
pub use gif::{encode_animated_gif, render_anim_gif, render_anim_gif_ex, render_anim_gif_opts, GifOptions};
pub use qa_diff::compute_render_qa_json;
pub(crate) use env::{eval_charlie_sheen, eval_iridescence_rgb, load_hdri_cached, tonemap_rgb, HdriMap, TonemapMode};
pub(crate) use post_cinematic::apply_cinematic_post_fx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AovMode {
    Beauty,
    Wireframe,
    Normal,
    Depth,
    UvChecker,
    Albedo,
    Roughness,
    Clay,
    Winding,
    Overdraw,
    IdMask,
    Skeleton,
}

impl AovMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "beauty" | "color" | "rgb" => Some(Self::Beauty),
            "wire" | "wireframe" => Some(Self::Wireframe),
            "normal" | "normals" | "nrm" => Some(Self::Normal),
            "depth" | "z" | "zdepth" => Some(Self::Depth),
            "uv" | "uv_checker" | "uvchecker" | "checker" => Some(Self::UvChecker),
            "albedo" | "base" | "diffuse" => Some(Self::Albedo),
            "rough" | "roughness" => Some(Self::Roughness),
            "clay" | "matcap" | "sculpt" => Some(Self::Clay),
            "winding" | "backface" | "face" => Some(Self::Winding),
            "overdraw" | "heat" => Some(Self::Overdraw),
            "id" | "mask" | "id_mask" | "cryptomatte" => Some(Self::IdMask),
            "skeleton" | "rig" | "bones" | "xray" => Some(Self::Skeleton),
            _ => None,
        }
    }
}

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::math::{clamp01, Mat4, Vec3};
use crate::mesh::{create_primitive, Mesh};
use crate::particles::evaluate_emitter_at;
use crate::pool::{parallel_for_chunks_mut, pool_threads};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32, TextureMaps};
use crate::vfx::{evaluate_vfx_frame_cached, VfxFrame};
use env::{srgb_lut, srgb_to_lin, RenderEnv};
use post::{apply_dof_preview, apply_emissive_bloom, apply_icon_drop_shadow, apply_ssao, apply_volumetric_light_glow};
use raster::{render_hdr_from_scene, render_hdr_from_scene_aov};
use shadow::{build_shadow_map, ShadowMap};

pub(super) struct PreparedTri {
    pub(super) sx: [f32; 3],
    pub(super) sy: [f32; 3],
    pub(super) sz: [f32; 3],
    pub(super) inv_w: [f32; 3],
    pub(super) inv_area: f32,
    pub(super) min_x: usize,
    pub(super) max_x: usize,
    pub(super) min_y: usize,
    pub(super) max_y: usize,
    pub(super) wp: [Vec3; 3],
    pub(super) wn: [Vec3; 3],
    pub(super) wt: Vec3,
    pub(super) uv: [[f32; 2]; 3],
    pub(super) vc: [[f32; 4]; 3],
    pub(super) curv: [f32; 3],
    pub(super) mat_idx: usize,
    pub(super) obj_idx: u32,
    pub(super) is_outline: bool,
    pub(super) is_backface: bool,
}

#[derive(Clone, Copy)]
pub(super) struct RenderLight {
    pub(super) kind: u8, // 0=dir, 1=point, 2=area, 3=spot
    pub(super) pos: Vec3, // dir vector if kind==0, world pos otherwise
    pub(super) dir: Vec3, // aim direction (unit) for area/spot
    pub(super) col: [f32; 3],
    pub(super) intensity: f32,
    pub(super) size: f32,
    pub(super) cos_outer: f32,
    pub(super) cos_inner: f32,
}

#[derive(Clone, Copy)]
pub(super) struct RenderFog {
    pub(super) col: [f32; 3],
    pub(super) density: f32,
    pub(super) height: f32,
    pub(super) near: f32,
    pub(super) far: f32,
}

#[derive(Clone)]
pub(super) struct PreparedMat {
    pub(super) base_lin: [f32; 3],
    pub(super) em_lin: [f32; 3],
    pub(super) em_int: f32,
    pub(super) rough: f32,
    pub(super) metal: f32,
    pub(super) clearcoat: f32,
    pub(super) sheen: f32,
    pub(super) iridescence: f32,
    pub(super) opacity: f32,
    pub(super) transmission: f32,
    pub(super) ior: f32,
    pub(super) blend: u8, // 0=opaque, 1=alpha, 2=add, 3=refract, 4=water, 5=glass/crystal transmission
    pub(super) shade: u8, // 0=pbr, 1=toon, 2=unlit
    pub(super) outline: f32,
    pub(super) outline_lin: [f32; 3],
    pub(super) outline_ei: f32,
    pub(super) bloom: f32,
    pub(super) soft_fade: f32,
    pub(super) fresnel: f32,
    pub(super) refract: f32,
    pub(super) bump_scale: f32,
    pub(super) uv_scale: [f32; 2],
    pub(super) triplanar: bool,
    pub(super) top_lin: [f32; 3],
    pub(super) top_amt: f32,
    pub(super) cav_lin: [f32; 3],
    pub(super) cav_amt: f32,
    pub(super) edge_lin: [f32; 3],
    pub(super) edge_amt: f32,
    pub(super) em_mask: u8, // 0=none, 1=high, 2=low, 3=edge
    pub(super) em_thresh: f32,
    pub(super) fade_u: [f32; 2],
    pub(super) fade_v: [f32; 2],
    pub(super) fade_r: [f32; 2],
    pub(super) clip_u: [f32; 2],
    pub(super) streaks: [f32; 2],
    pub(super) alpha_noise: [f32; 2],
    pub(super) erode: [f32; 2],
    pub(super) alpha_cut: [f32; 2],
    pub(super) uv_swap: bool,
    pub(super) ramp_cols: [[f32; 3]; 3],
    pub(super) ramp_stops: u8, // 0=none, 2 or 3
    pub(super) ramp_mode: u8,  // 0=center_v, 1=v, 2=u, 3=radial, 4=fresnel
    pub(super) uv_scroll: [f32; 2],
    pub(super) fresnel_fade: f32,
    pub(super) sort_layer: i8,
    pub(super) cutout: [f32; 2],
    pub(super) tear_u: f32,
    pub(super) volumetric: f32,
    pub(super) dissolve: [f32; 3],
    pub(super) dissolve_lin: [f32; 3],
    pub(super) dissolve_int: f32,
    pub(super) tex: Option<Arc<TextureMaps>>,
    pub(super) vfx: Option<Arc<VfxFrame>>,
}


struct PreparedWorldObj {
    wpos: Vec<Vec3>,
    wnrm: Vec<Vec3>,
    vcurv: Vec<f32>,
    mesh: Arc<Mesh>,
    mat_idx: usize,
    tri_mats: Vec<usize>,
    is_fx: bool,
    cull_mode: i8, // 0=double-sided, 1=cull CW (standard), -1=cull CCW (mirrored)
}

struct PreparedRenderScene {
    mats: Vec<PreparedMat>,
    lights: Vec<RenderLight>,
    fog: Option<RenderFog>,
    key_dir: Vec3,
    objs: Vec<PreparedWorldObj>,
    emitter_vfx: HashMap<String, Vec<Arc<VfxFrame>>>,
    shadow_map: ShadowMap,
    bmin: Vec3,
    bmax: Vec3,
    scenter: Vec3,
    srad: f32,
    floor_y: f32,
    show_studio_floor: bool,
    env: RenderEnv,
    tonemap: TonemapMode,
    cur_t: f32,
}

/// Fast O(V+F) welded per-vertex geometric curvature (>0 convex edges/bevels/ridges, <0 concave creases/seams).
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

fn is_scene_static_for_turntable(engine: &SceneEngine) -> bool {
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

/// LRU disk/image decode cache for external `img:` VFX flipbooks & sprites (avoids re-decoding every GIF/filmstrip frame!)
fn decode_image_cached(clean_path: &str) -> Option<Arc<(u32, u32, Vec<u8>)>> {
    static CACHE: OnceLock<Mutex<Vec<(String, Arc<(u32, u32, Vec<u8>)>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::with_capacity(32)));
    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.iter().position(|(k, _)| k == clean_path) {
            let entry = guard.remove(pos);
            let arc = Arc::clone(&entry.1);
            guard.push(entry);
            return Some(arc);
        }
    }
    let bytes = std::fs::read(clean_path).ok()?;
    let decoded = Arc::new(crate::ui_maker::decode_image_rgba(&bytes)?);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 8 {
            guard.drain(0..2);
        }
        guard.push((clean_path.to_string(), Arc::clone(&decoded)));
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

pub(super) fn apply_impact_frame_rgba(rgba: &mut [u8], width: usize, height: usize, hex_tint: &str) {
    // Sakuga high-contrast anime impact frame with adaptive percentile cutoff + aspect-accurate radial focus speedlines
    let tc = hex_to_rgb_f32(hex_tint);
    let is_dark = (tc[0] + tc[1] + tc[2]) < 0.45;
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

pub(super) fn parse_impact_event_arg(arg: &str) -> (&str, f32) {
    let mut parts = arg.split(|c| c == ',' || c == ' ').filter(|s| !s.is_empty());
    let hex = parts.next().filter(|s| s.starts_with('#')).unwrap_or("#ffffff");
    let dur = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.065).clamp(0.015, 0.5);
    (hex, dur)
}

fn prepare_render_scene(engine: &SceneEngine, min_tex_res: u32, shadow_res: usize) -> PreparedRenderScene {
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
        let has_uv_fx = mat.fade_u[0] > 1e-4
            || mat.fade_u[1] > 1e-4
            || mat.fade_v[0] > 1e-4
            || mat.fade_v[1] > 1e-4
            || mat.fade_r[0] > 1e-4
            || mat.fade_r[1] > 1e-4
            || mat.streaks[1] > 1e-4
            || mat.alpha_noise[1] > 1e-4
            || mat.erode[0] > 1e-4
            || mat.alpha_cut[0] > 1e-4
            || mat.dissolve[0] > 1e-4
            || mat.volumetric > 0.01;
        let anim_clip_u = engine.resolved_clip_u_at(None, mat, cur_t);
        let blend = if mat.blend == "water" {
            4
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
            rough: mat.roughness.clamp(0.06, 1.0),
            metal: mat.metallic.clamp(0.0, 1.0),
            clearcoat: mat.clearcoat.clamp(0.0, 1.0),
            sheen: mat.sheen.clamp(0.0, 1.0),
            iridescence: mat.iridescence.clamp(0.0, 1.0),
            opacity: eff_opacity,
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
            uv_scale: mat.uv_scale,
            triplanar: mat.triplanar,
            top_lin: mat.top_color.as_deref().map(|c| srgb_to_lin(hex_to_rgb_f32(c))).unwrap_or([0.0; 3]),
            top_amt: if mat.top_color.is_some() { mat.top_amount.clamp(0.0, 1.0) } else { 0.0 },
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
            tex: mat.texture.as_ref().map(|r| generate_texture_maps_min_res(r, min_tex_res)),
            vfx: vfx_frame,
        });
    }
    let def_idx = *mat_map.get("default").unwrap_or(&0);
    if mats.is_empty() {
        mats.push(PreparedMat {
            base_lin: srgb_to_lin(hex_to_rgb_f32(&default_mat.color)),
            em_lin: [0.0; 3], em_int: 0.0, rough: 0.55, metal: 0.1, clearcoat: 0.0,
            sheen: 0.0, iridescence: 0.0,
            opacity: 1.0, transmission: 0.0, ior: 1.5, blend: 0, shade: 0, outline: 0.0, outline_lin: [0.0006, 0.0005, 0.0014], outline_ei: 0.0, bloom: 1.0,
            soft_fade: 0.38, fresnel: 0.0, refract: 0.0,
            bump_scale: 0.0, uv_scale: [1.0, 1.0], triplanar: false,
            top_lin: [0.0; 3], top_amt: 0.0, cav_lin: [0.0; 3], cav_amt: 0.0, edge_lin: [0.0; 3], edge_amt: 0.0,
            em_mask: 0, em_thresh: 0.55, fade_u: [0.0; 2], fade_v: [0.0; 2], fade_r: [0.0; 2], clip_u: [0.0, 1.0], streaks: [0.0; 2], alpha_noise: [0.0; 2], erode: [0.0; 2], alpha_cut: [0.0; 2], uv_swap: false,
            ramp_cols: [[0.0; 3]; 3], ramp_stops: 0, ramp_mode: 0, uv_scroll: [0.0; 2],
            fresnel_fade: 0.0, sort_layer: 0, cutout: [0.0; 2], tear_u: 0.0,
            volumetric: 0.0, dissolve: [0.0, 4.0, 0.09], dissolve_lin: [1.0, 0.45, 0.05], dissolve_int: 3.2,
            tex: None, vfx: None,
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
    let mut shadow_tris: Vec<(Vec3, Vec3, Vec3)> = Vec::with_capacity(est_tris);
    let mut objs: Vec<PreparedWorldObj> = Vec::with_capacity(built.len());
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut all_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut all_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_explicit_ground = false;

    for (obj, mesh_arc, wm) in built {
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
                    sheen: base.sheen,
                    iridescence: base.iridescence,
                    opacity: op,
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
                    geo_mat.tex = Some(crate::textures::generate_texture_maps_for_mesh(rec, &mesh_arc, &wm, min_tex_res));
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
        if !is_fx && !is_unlit_emissive {
            for t in mesh_arc.indices.chunks_exact(3) {
                shadow_tris.push((wpos[t[0] as usize], wpos[t[1] as usize], wpos[t[2] as usize]));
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
        let cull_mode = if is_fx
            || is_open_kind
            || mats[mat_idx].opacity < 0.99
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
        let samples = evaluate_emitter_at(em, em_t, origin);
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
                    sheen: 0.0,
                    iridescence: 0.0,
                    opacity: 1.0,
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
    let shadow_map = build_shadow_map(&shadow_tris, key_dir, scenter, srad, shadow_res);
    let floor_y = if shadow_tris.is_empty() { 0.0 } else { bmin.y.min(0.0) };
    let mut env = RenderEnv::from_scene(engine.state.env.as_str(), &engine.state.env_def);
    env.stud_grid_step = 2.0 / engine.studs_scale();
    env.hdri = load_hdri_cached(&engine.state.env_def.hdri_path);
    let tonemap = TonemapMode::parse(&engine.state.env_def.tonemap);
    let show_studio_floor = !has_explicit_ground && !shadow_tris.is_empty() && !env.is_white && !env.is_void;

    PreparedRenderScene {
        mats, lights, fog, key_dir, objs, emitter_vfx, shadow_map,
        bmin: if all_min.x <= all_max.x { all_min } else { Vec3::ZERO },
        bmax: if all_min.x <= all_max.x { all_max } else { Vec3::ZERO },
        scenter, srad, floor_y, show_studio_floor, env, tonemap, cur_t,
    }
}

fn render_hdr_post_from_scene(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    rw: usize,
    rh: usize,
    eye: Vec3,
    target: Vec3,
    fov: f32,
) -> (Vec<[f32; 3]>, Vec<u8>) {
    let (mut hdr, em_buf, depth, flags) = render_hdr_from_scene(engine, scene, rw, rh, eye, target, fov);
    apply_ssao(&mut hdr, &depth, &flags, rw, rh);
    if let Some(fg) = scene.fog {
        let cam_fwd = (target - eye).norm();
        let base_right = cam_fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
        let base_up = base_right.cross(cam_fwd).norm();
        let view = Mat4::look_at(eye, target, base_up);
        let aspect = rw as f32 / rh as f32;
        let proj = if engine.state.camera.ortho {
            let hh = if engine.state.camera.ortho_height > 0.01 {
                engine.state.camera.ortho_height * 0.5
            } else {
                (target - eye).len().max(0.2) * (fov.to_radians() * 0.5).tan()
            };
            shadow::ortho(-hh * aspect, hh * aspect, -hh, hh, 0.1, 200.0)
        } else {
            Mat4::perspective(fov, aspect, 0.1, 200.0)
        };
        let vp = proj.mul(view);
        let mut sl = Vec::new();
        for l in &scene.lights {
            if l.kind != 0 {
                let c = vp.transform_vec4(l.pos.x, l.pos.y, l.pos.z, 1.0);
                if c[3] > 0.1 {
                    let iw = 1.0 / c[3];
                    let sx = (c[0] * iw * 0.5 + 0.5) * rw as f32;
                    let sy = (0.5 - c[1] * iw * 0.5) * rh as f32;
                    sl.push((sx, sy, c[2] * iw, l.col, (l.intensity * 0.18).min(0.85)));
                }
            }
        }
        apply_volumetric_light_glow(&mut hdr, &depth, rw, rh, &sl, fg.density);
    }
    if !engine.state.camera.ortho && engine.state.camera.dof > 0.002 {
        let fdist = if engine.state.camera.focus_dist > 0.05 {
            engine.state.camera.focus_dist
        } else {
            (target - eye).len().max(0.2)
        };
        apply_dof_preview(&mut hdr, &depth, rw, rh, fdist, engine.state.camera.dof.clamp(0.0, 1.5), 0.1, 200.0);
    }
    // Free depth buffer BEFORE bloom allocates its pyramid buffers (saves 15-35 MB peak RAM!)
    drop(depth);
    apply_emissive_bloom(&mut hdr, &em_buf, rw, rh);
    post_cinematic::apply_cinematic_post_fx(&mut hdr, &em_buf, rw, rh, &engine.state.post);
    // Free emissive buffer immediately after bloom & glare streaks (saves 30-90 MB peak RAM!)
    drop(em_buf);
    if scene.env.is_icon {
        apply_icon_drop_shadow(&mut hdr, &flags, rw, rh);
    }
    (hdr, flags)
}

fn resolve_hdr_to_rgba(
    hdr: &[[f32; 3]],
    flags: &[u8],
    out_w: usize,
    out_h: usize,
    scale: usize,
    is_white_env: bool,
    tonemap: TonemapMode,
) -> Vec<u8> {
    let rw = out_w * scale;
    let lut = srgb_lut();
    let threads = pool_threads();
    let rows_per = (out_h + threads - 1) / threads;
    let mut fb = vec![0u8; out_w * out_h * 4];
    parallel_for_chunks_mut(&mut fb, rows_per * out_w * 4, |bi, chunk| {
        let start_y = bi * rows_per;
        let band_h = chunk.len() / (out_w * 4);
        let inv_h = 1.0 / out_h as f32;
        let inv_w = 1.0 / out_w as f32;
        let total_s = (scale * scale) as f32;
        let inv_s = 1.0 / total_s;
        let half_samples = scale * scale;
        for ly in 0..band_h {
            let y = start_y + ly;
            let ny = y as f32 * inv_h * 2.0 - 1.0;
            let ny2 = ny * ny;
            for x in 0..out_w {
                let nx = x as f32 * inv_w * 2.0 - 1.0;
                let vig = if is_white_env { 1.0 } else { 1.0 - (nx * nx + ny2) * 0.06 };
                let mut avg = [0.0f32; 3];
                let mut direct_cnt = 0usize;
                for sy in 0..scale {
                    let srow = (y * scale + sy) * rw + x * scale;
                    for sx in 0..scale {
                        let sidx = srow + sx;
                        let p = hdr[sidx];
                        let fl = flags[sidx];
                        if (fl & 1) != 0 || (is_white_env && (fl & 2) == 0) {
                            direct_cnt += 1;
                        }
                        avg[0] += p[0]; avg[1] += p[1]; avg[2] += p[2];
                    }
                }
                let p4 = (ly * out_w + x) * 4;
                // Interleaved Gradient Noise (IGN) +/-0.5 LSB dither via srgb_lut() interpolation (0 powf!)
                let ign = (52.9829189f32 * (0.06711056f32 * x as f32 + 0.00583715f32 * y as f32).fract()).fract() - 0.5;
                let to_u8 = |lin: f32| -> u8 {
                    let f = clamp01(lin) * 1024.0;
                    let i0 = (f as usize).min(1023);
                    let frac = f - i0 as f32;
                    let v = lut[i0] as f32 + (lut[i0 + 1] as f32 - lut[i0] as f32) * frac;
                    (v + ign + 0.5).clamp(0.0, 255.0) as u8
                };
                if direct_cnt * 2 >= half_samples {
                    chunk[p4] = lut[(clamp01(avg[0] * inv_s) * 1024.0) as usize];
                    chunk[p4 + 1] = lut[(clamp01(avg[1] * inv_s) * 1024.0) as usize];
                    chunk[p4 + 2] = lut[(clamp01(avg[2] * inv_s) * 1024.0) as usize];
                } else {
                    let k = vig * inv_s * 1.08;
                    let tm = tonemap_rgb([avg[0] * k, avg[1] * k, avg[2] * k], tonemap);
                    chunk[p4] = to_u8(tm[0]);
                    chunk[p4 + 1] = to_u8(tm[1]);
                    chunk[p4 + 2] = to_u8(tm[2]);
                }
                chunk[p4 + 3] = 255;
            }
        }
    });
    fb
}

#[inline]
fn resolve_ssaa_scale(ssaa: bool, out_w: usize, out_h: usize) -> usize {
    if !ssaa {
        return 1;
    }
    if let Ok(v) = std::env::var("MESHFORGE_SSAA") {
        match v.trim() {
            "0" | "1" | "off" | "false" => return 1,
            "2" | "on" | "true" => return 2,
            _ => {}
        }
    }
    // 2x SSAA up to ~1M output pixels (e.g. 1280x720, 960x960); above that native resolution avoids >250 MB RAM spikes.
    if out_w.saturating_mul(out_h) <= 1_000_000 { 2 } else { 1 }
}

fn render_rgba_from_scene(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    width: u32,
    height: u32,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    ssaa: bool,
) -> Vec<u8> {
    let out_w = width.clamp(64, 3840) as usize;
    let out_h = height.clamp(64, 2160) as usize;
    let scale = resolve_ssaa_scale(ssaa, out_w, out_h);
    let rw = out_w * scale;
    let rh = out_h * scale;

    let (hdr, flags) = render_hdr_post_from_scene(engine, scene, rw, rh, eye, target, fov);
    resolve_hdr_to_rgba(&hdr, &flags, out_w, out_h, scale, scene.env.is_white, scene.tonemap)
}

fn render_aov_rgba_from_scene(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    width: u32,
    height: u32,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    mode: AovMode,
    ssaa: bool,
) -> Vec<u8> {
    if mode == AovMode::Beauty {
        return render_rgba_from_scene(engine, scene, width, height, eye, target, fov, ssaa);
    }
    let out_w = width.clamp(64, 3840) as usize;
    let out_h = height.clamp(64, 2160) as usize;
    let scale = if matches!(mode, AovMode::Overdraw | AovMode::IdMask) { 1 } else { resolve_ssaa_scale(ssaa, out_w, out_h) };
    let rw = out_w * scale;
    let rh = out_h * scale;
    let (mut hdr, _em_buf, depth, flags) = render_hdr_from_scene_aov(engine, scene, rw, rh, eye, target, fov, mode);
    if matches!(mode, AovMode::Clay | AovMode::Skeleton) {
        apply_ssao(&mut hdr, &depth, &flags, rw, rh);
    }
    let mut rgba = resolve_hdr_to_rgba(&hdr, &flags, out_w, out_h, scale, false, scene.tonemap);
    if mode == AovMode::Skeleton {
        diag_overlay::draw_skeleton_overlay_rgba(engine, &mut rgba, out_w, out_h, eye, target, fov);
    }
    rgba
}

pub fn render_aov_png(engine: &SceneEngine, w: u32, h: u32, mode: AovMode) -> Vec<u8> {
    let w = w.clamp(64, 3840);
    let h = h.clamp(64, 2160);
    let mut snap = engine.snapshot_for_read();
    let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
    snap.state.camera.roll = roll;
    let scene = prepare_render_scene(&snap, 512, 768);
    let rgba = render_aov_rgba_from_scene(&snap, &scene, w, h, eye, tgt, fov, mode, true);
    encode_png(w, h, &rgba)
}

/// 3x2 6-panel labeled AI Visual-QA diagnostic sheet: Beauty | Clay | Wireframe / Normal | UV-Checker | Depth.
pub fn render_qa_sheet_png(engine: &SceneEngine, w: u32, h: u32) -> Vec<u8> {
    let cell_w = (w / 3).clamp(128, 640) as usize;
    let cell_h = (h / 2).clamp(96, 480) as usize;
    let mut snap = engine.snapshot_for_read();
    let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
    snap.state.camera.roll = roll;
    let scene = prepare_render_scene(&snap, 512, 512);

    let panels: [(AovMode, &str, [u8; 3]); 6] = [
        (AovMode::Beauty, "BEAUTY", [235, 244, 255]),
        (AovMode::Clay, "CLAY", [245, 224, 185]),
        (AovMode::Wireframe, "WIRE", [110, 235, 255]),
        (AovMode::Normal, "NORMAL", [170, 185, 255]),
        (AovMode::UvChecker, "UV", [255, 210, 90]),
        (AovMode::Depth, "DEPTH", [210, 220, 235]),
    ];

    // Render QA panels sequentially so each panel uses full internal multi-threaded strip rasterization
    // without multiplying 2x-SSAA HDR/depth/emissive buffers across N simultaneous frames.
    let mut tiles: Vec<Option<Vec<u8>>> = Vec::with_capacity(6);
    for &(mode, _, _) in &panels {
        let tile = render_aov_rgba_from_scene(&snap, &scene, cell_w as u32, cell_h as u32, eye, tgt, fov, mode, true);
        tiles.push(Some(tile));
    }

    let full_w = cell_w * 3;
    let full_h = cell_h * 2;
    let mut full = vec![14u8; full_w * full_h * 4];
    for (idx, tile_opt) in tiles.into_iter().enumerate() {
        let Some(tile) = tile_opt else { continue; };
        let gx = idx % 3;
        let gy = idx / 3;
        let ox = gx * cell_w;
        let oy = gy * cell_h;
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
        draw_filmstrip_badge(&mut full, full_w, full_h, ox + 6, oy + 6, panels[idx].1, panels[idx].2);
    }
    encode_png(full_w as u32, full_h as u32, &full)
}

#[allow(dead_code)]
pub fn render_rgba_with_cam(
    engine: &SceneEngine,
    width: u32,
    height: u32,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    ssaa: bool,
) -> Vec<u8> {
    render_rgba_with_cam_ex(engine, width, height, eye, target, fov, ssaa, 512, 768)
}

pub fn render_rgba_with_cam_ex(
    engine: &SceneEngine,
    width: u32,
    height: u32,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    ssaa: bool,
    min_tex_res: u32,
    shadow_res: usize,
) -> Vec<u8> {
    let scene = prepare_render_scene(engine, min_tex_res, shadow_res);
    render_rgba_from_scene(engine, &scene, width, height, eye, target, fov, ssaa)
}

#[allow(dead_code)]
pub fn render_png(engine: &SceneEngine, width: u32, height: u32) -> Vec<u8> {
    render_png_ex(engine, width, height, 512, 768)
}

pub fn render_png_ex(engine: &SceneEngine, width: u32, height: u32, min_tex_res: u32, shadow_res: usize) -> Vec<u8> {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
    let mut snap = engine.snapshot_for_read();
    let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
    snap.state.camera.roll = roll;
    let rgba = render_rgba_with_cam_ex(
        &snap, w, h,
        eye, tgt, fov,
        true,
        min_tex_res,
        shadow_res,
    );
    encode_png(w, h, &rgba)
}

/// Sub-frame temporal motion blur accumulation in linear HDR `f32` (averages `sub_samples` across shutter window `[t - shutter_dt, t]`).
#[allow(clippy::too_many_arguments)]
pub fn render_rgba_motion_blur_cam(
    snap: &mut SceneEngine,
    width: u32,
    height: u32,
    t_center: f32,
    shutter_dt: f32,
    sub_samples: usize,
    turntable: bool,
    base_ang: f32,
    horiz: f32,
    dur: f32,
    min_tex_res: u32,
    shadow_res: usize,
) -> Vec<u8> {
    let samples = sub_samples.clamp(2, 6);
    let out_w = width.clamp(64, 3840) as usize;
    let out_h = height.clamp(64, 2160) as usize;
    let n_px = out_w * out_h;
    let mut hdr_acc = vec![[0.0f32; 3]; n_px];
    let mut direct_acc = vec![0u16; n_px];
    let mut is_white_env = false;
    let mut tonemap = TonemapMode::Aces;

    for s in 0..samples {
        let f = s as f32 / (samples - 1) as f32;
        let st = (t_center - shutter_dt * (1.0 - f)).max(0.0);
        snap.state.timeline.time = st;
        let (mut eye, tgt, fov, roll) = snap.resolved_camera_full_at(st);
        snap.state.camera.roll = roll;
        if turntable {
            let u = (st / dur.max(0.1)).clamp(0.0, 1.0);
            let ang = base_ang + u * std::f32::consts::TAU;
            eye = Vec3::new(tgt.x + ang.cos() * horiz, eye.y, tgt.z + ang.sin() * horiz);
        }
        let scene = prepare_render_scene(snap, min_tex_res, shadow_res);
        is_white_env = scene.env.is_white;
        tonemap = scene.tonemap;
        let (hdr, flags) = render_hdr_post_from_scene(snap, &scene, out_w, out_h, eye, tgt, fov);
        for i in 0..n_px {
            hdr_acc[i][0] += hdr[i][0];
            hdr_acc[i][1] += hdr[i][1];
            hdr_acc[i][2] += hdr[i][2];
            let fl = flags[i];
            if (fl & 1) != 0 || (is_white_env && (fl & 2) == 0) {
                direct_acc[i] += 1;
            }
        }
    }
    let inv_s = 1.0 / samples as f32;
    let half_s = samples as u16;
    let mut flags_out = vec![2u8; n_px];
    for i in 0..n_px {
        hdr_acc[i][0] *= inv_s;
        hdr_acc[i][1] *= inv_s;
        hdr_acc[i][2] *= inv_s;
        if direct_acc[i] * 2 >= half_s {
            flags_out[i] = 1;
        }
    }
    resolve_hdr_to_rgba(&hdr_acc, &flags_out, out_w, out_h, 1, is_white_env, tonemap)
}

#[allow(clippy::too_many_arguments)]
fn render_rgba_motion_blur_static_scene(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    width: u32,
    height: u32,
    t_center: f32,
    shutter_dt: f32,
    sub_samples: usize,
    base_eye: Vec3,
    tgt: Vec3,
    fov: f32,
    base_ang: f32,
    horiz: f32,
    dur: f32,
) -> Vec<u8> {
    let samples = sub_samples.clamp(2, 6);
    let out_w = width.clamp(64, 3840) as usize;
    let out_h = height.clamp(64, 2160) as usize;
    let n_px = out_w * out_h;
    let mut hdr_acc = vec![[0.0f32; 3]; n_px];
    let mut direct_acc = vec![0u16; n_px];
    let is_white_env = scene.env.is_white;

    for s in 0..samples {
        let f = s as f32 / (samples - 1) as f32;
        let st = (t_center - shutter_dt * (1.0 - f)).max(0.0);
        let u = (st / dur.max(0.1)).clamp(0.0, 1.0);
        let ang = base_ang + u * std::f32::consts::TAU;
        let eye = Vec3::new(tgt.x + ang.cos() * horiz, base_eye.y, tgt.z + ang.sin() * horiz);
        let (hdr, flags) = render_hdr_post_from_scene(engine, scene, out_w, out_h, eye, tgt, fov);
        for i in 0..n_px {
            hdr_acc[i][0] += hdr[i][0];
            hdr_acc[i][1] += hdr[i][1];
            hdr_acc[i][2] += hdr[i][2];
            let fl = flags[i];
            if (fl & 1) != 0 || (is_white_env && (fl & 2) == 0) {
                direct_acc[i] += 1;
            }
        }
    }
    let inv_s = 1.0 / samples as f32;
    let half_s = samples as u16;
    let mut flags_out = vec![2u8; n_px];
    for i in 0..n_px {
        hdr_acc[i][0] *= inv_s;
        hdr_acc[i][1] *= inv_s;
        hdr_acc[i][2] *= inv_s;
        if direct_acc[i] * 2 >= half_s {
            flags_out[i] = 1;
        }
    }
    resolve_hdr_to_rgba(&hdr_acc, &flags_out, out_w, out_h, 1, is_white_env, scene.tonemap)
}

pub fn render_png_motion_blur(engine: &SceneEngine, width: u32, height: u32, min_tex_res: u32, shadow_res: usize) -> Vec<u8> {
    let w = width.clamp(64, 2048);
    let h = height.clamp(64, 2048);
    let mut snap = engine.snapshot_for_read();
    let t = snap.state.timeline.time;
    let fps = snap.state.timeline.fps.clamp(12.0, 60.0);
    let dur = snap.state.timeline.duration.max(0.1);
    let rgba = render_rgba_motion_blur_cam(&mut snap, w, h, t, 0.5 / fps, 4, false, 0.0, 1.0, dur, min_tex_res, shadow_res);
    encode_png(w, h, &rgba)
}

// Crisp transparent-background 3D icon renderer (2x SSAA, zero background haloing on cel outlines)
fn render_icon_rgba_alpha_from_scene(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    width: u32,
    height: u32,
    eye: Vec3,
    target: Vec3,
    fov: f32,
) -> Vec<u8> {
    let out_w = width.clamp(32, 1024) as usize;
    let out_h = height.clamp(32, 1024) as usize;
    let scale = 2usize;
    let rw = out_w * scale;
    let rh = out_h * scale;

    let (mut hdr, em_buf, depth, flags) = render_hdr_from_scene(engine, scene, rw, rh, eye, target, fov);
    let mut halo_buf: Vec<[f32; 3]> = Vec::new();
    if !scene.env.is_icon {
        apply_ssao(&mut hdr, &depth, &flags, rw, rh);
        let has_em = em_buf.iter().any(|e| e[0] + e[1] + e[2] > 0.01);
        if has_em {
            halo_buf = vec![[0.0; 3]; rw * rh];
            apply_emissive_bloom(&mut halo_buf, &em_buf, rw, rh);
            for (h_px, b_px) in hdr.iter_mut().zip(halo_buf.iter()) {
                h_px[0] += b_px[0];
                h_px[1] += b_px[1];
                h_px[2] += b_px[2];
            }
        }
    }

    let lut = srgb_lut();
    let mut fb = vec![0u8; out_w * out_h * 4];
    let hdr_ref = &hdr;
    let flags_ref = &flags;
    let halo_ref = &halo_buf;
    let is_icon = scene.env.is_icon;

    for y in 0..out_h {
        for x in 0..out_w {
            let mut avg = [0.0f32; 3];
            let mut halo_avg = [0.0f32; 3];
            let mut cov = 0u32;
            let mut direct_cnt = 0u32;
            for sy in 0..scale {
                let srow = (y * scale + sy) * rw + x * scale;
                for sx in 0..scale {
                    let sidx = srow + sx;
                    let fl = flags_ref[sidx];
                    if !halo_ref.is_empty() {
                        let b = halo_ref[sidx];
                        halo_avg[0] += b[0];
                        halo_avg[1] += b[1];
                        halo_avg[2] += b[2];
                    }
                    if (fl & 2) != 0 {
                        cov += 1;
                        if (fl & 1) != 0 || is_icon {
                            direct_cnt += 1;
                        }
                        let p = hdr_ref[sidx];
                        avg[0] += p[0];
                        avg[1] += p[1];
                        avg[2] += p[2];
                    }
                }
            }
            let p4 = (y * out_w + x) * 4;
            if cov == 0 {
                if !halo_ref.is_empty() {
                    let inv_s = 0.25f32;
                    let hr = halo_avg[0] * inv_s;
                    let hg = halo_avg[1] * inv_s;
                    let hb = halo_avg[2] * inv_s;
                    let pk = hr.max(hg).max(hb);
                    if pk > 0.012 {
                        // Gently feather outer bloom within the outermost 8% icon border so halos never clip squarely
                        let bx = ((x.min(out_w.saturating_sub(1).saturating_sub(x)) as f32) / (out_w as f32 * 0.08).max(1.0)).clamp(0.0, 1.0);
                        let by = ((y.min(out_h.saturating_sub(1).saturating_sub(y)) as f32) / (out_h as f32 * 0.08).max(1.0)).clamp(0.0, 1.0);
                        let edge_f = (bx * by).clamp(0.0, 1.0);
                        let ha = (pk * 0.85 * edge_f).clamp(0.0, 0.92);
                        if ha > 0.008 {
                            let tm = tonemap_rgb([hr / ha.max(0.05), hg / ha.max(0.05), hb / ha.max(0.05)], scene.tonemap);
                            fb[p4] = lut[(tm[0] * 1024.0) as usize];
                            fb[p4 + 1] = lut[(tm[1] * 1024.0) as usize];
                            fb[p4 + 2] = lut[(tm[2] * 1024.0) as usize];
                            fb[p4 + 3] = (ha * 255.0).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
                continue;
            }
            let inv_c = 1.0 / cov as f32;
            if direct_cnt * 2 >= cov {
                fb[p4] = lut[(clamp01(avg[0] * inv_c) * 1024.0) as usize];
                fb[p4 + 1] = lut[(clamp01(avg[1] * inv_c) * 1024.0) as usize];
                fb[p4 + 2] = lut[(clamp01(avg[2] * inv_c) * 1024.0) as usize];
            } else {
                let k = inv_c * 1.08;
                let tm = tonemap_rgb([avg[0] * k, avg[1] * k, avg[2] * k], scene.tonemap);
                fb[p4] = lut[(tm[0] * 1024.0) as usize];
                fb[p4 + 1] = lut[(tm[1] * 1024.0) as usize];
                fb[p4 + 2] = lut[(tm[2] * 1024.0) as usize];
            }
            fb[p4 + 3] = ((cov * 255 + 2) / 4) as u8;
        }
    }
    fb
}

pub fn render_icon_rgba_alpha(engine: &SceneEngine, width: u32, height: u32) -> Vec<u8> {
    let scene = prepare_render_scene(engine, 256, 256);
    let eye = Vec3::from_arr(engine.state.camera.pos);
    let target = Vec3::from_arr(engine.state.camera.target);
    let fov = engine.state.camera.fov;
    render_icon_rgba_alpha_from_scene(engine, &scene, width, height, eye, target, fov)
}

pub fn render_icon_png_alpha(engine: &SceneEngine, width: u32, height: u32) -> Vec<u8> {
    let w = width.clamp(32, 1024);
    let h = height.clamp(32, 1024);
    let rgba = render_icon_rgba_alpha(engine, w, h);
    encode_png(w, h, &rgba)
}

// Auto-Framed 4-View AI Contact Sheet (builds meshes, materials, VFX & shadow map ONCE for all 4 views!)
pub fn render_sheet_png(engine: &SceneEngine, total_size: u32) -> Vec<u8> {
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
        (0, 0, Vec3::new(tgt.x + dist * 0.62, tgt.y + dist * 0.34, tgt.z + dist * 0.72)), // 3/4 Persp
        (1, 0, Vec3::new(tgt.x, tgt.y + dist * 0.08, tgt.z + dist)),                      // Front
        (0, 1, Vec3::new(tgt.x + dist, tgt.y + dist * 0.08, tgt.z)),                      // Side
        (1, 1, Vec3::new(tgt.x, tgt.y + dist * 1.04, tgt.z + 0.08)),                      // Top
    ];

    let full = (half * 2) as usize;
    let mut canvas = vec![24u8; full * full * 4];
    for (gx, gy, eye) in views {
        let tile = render_rgba_from_scene(engine, &scene, half, half, eye, tgt, fov, true);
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

fn glyph_3x5(ch: char) -> [u8; 5] {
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

fn draw_filmstrip_badge(buf: &mut [u8], full_w: usize, full_h: usize, x0: usize, y0: usize, text: &str, accent: [u8; 3]) {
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
    pub camera: String, // "current" | "hero_3q" | "side" | "front" | "auto_bounds"
    pub dual_view: bool,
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
            camera: "current".into(),
            dual_view: false,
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
pub(super) fn compute_timeline_camera(engine: &SceneEngine, mode: &str, sample_times: &[f32]) -> Option<(Vec3, Vec3, f32)> {
    let m = mode.to_lowercase();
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
        "auto_bounds" => (center + Vec3::new(dist * 0.68, dist * 0.34 + 0.35, dist * 0.72), center),
        _ => (center + Vec3::new(dist * 0.62, dist * 0.28 + 0.32, dist * 0.78), center),
    };
    Some((eye, tgt, fov))
}

/// Build smart filmstrip timestamps: always includes `impact_frame` & combat markers when `include_markers=true`!
pub fn build_filmstrip_timestamps(engine: &SceneEngine, count: usize, include_markers: bool) -> Vec<f32> {
    let n = count.max(1);
    let dur = engine.state.timeline.duration.max(0.2);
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
        for ev in &c.events {
            if !ev.name.eq_ignore_ascii_case("impact_frame") {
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
    let cols = opts.cols.clamp(1, 6) as usize;
    let rows = opts.rows.clamp(1, 4) as usize;
    let cell_w = opts.cell.clamp(128, 640) as usize;
    let cell_h = opts.cell_h.unwrap_or(opts.cell).clamp(96, 640) as usize;
    let total = cols * rows;
    let dur = engine.state.timeline.duration.max(0.2);
    let fps = engine.state.timeline.fps.clamp(12.0, 60.0);
    let shutter_dt = (0.45 / fps).min(dur * 0.12);

    let ref_tile: Option<Vec<u8>> = opts.ref_image.as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| crate::ui_maker::decode_image_rgba(&bytes))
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

    let dual = opts.dual_view && rows >= 2 && ref_tile.is_none();
    let render_slots = if ref_tile.is_some() { total.saturating_sub(1).max(1) } else { total };
    let unique_count = if dual { cols } else { render_slots };
    let base_times = if let Some(ref custom) = opts.times {
        if !custom.is_empty() {
            (0..unique_count)
                .map(|i| custom.get(i).copied().unwrap_or_else(|| *custom.last().unwrap()).max(0.0))
                .collect()
        } else {
            build_filmstrip_timestamps(engine, unique_count, opts.include_markers)
        }
    } else {
        build_filmstrip_timestamps(engine, unique_count, opts.include_markers)
    };
    let mut tile_times: Vec<(f32, &str)> = Vec::with_capacity(render_slots);
    if dual {
        let top_cam = if opts.camera == "current" { "hero_3q" } else { opts.camera.as_str() };
        let bot_cam = "side";
        for r in 0..rows {
            let cm = if r < rows / 2 { top_cam } else { bot_cam };
            for c in 0..cols {
                tile_times.push((base_times[c.min(base_times.len() - 1)], cm));
            }
        }
    } else {
        for &t in &base_times {
            tile_times.push((t, opts.camera.as_str()));
        }
    }

    let cam_hero = compute_timeline_camera(engine, if opts.camera == "current" { "hero_3q" } else { &opts.camera }, &base_times);
    let cam_side = if dual { compute_timeline_camera(engine, "side", &base_times) } else { None };
    let show_grid = opts.grid || dual;

    // Sequential per-frame loop (each frame already parallelizes across all pool workers internally):
    // avoids duplicating PreparedRenderScene + 2x-SSAA HDR/depth/emissive buffers across N threads!
    let mut tiles: Vec<Option<(f32, String, Vec<u8>)>> = Vec::with_capacity(render_slots);
    let bg_ref = opts.bg.as_deref();
    let mut snap = engine.snapshot_for_read();
    apply_preview_env(&mut snap, bg_ref, show_grid);
    let base_cam = snap.state.camera.clone();
    for &(t, cam_mode) in &tile_times {
        snap.state.camera = base_cam.clone();
        let cam_ov = if dual && cam_mode == "side" {
            cam_side
        } else if cam_mode != "current" {
            cam_hero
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
        let view_lbl = if dual { if cam_mode == "side" { "SIDE " } else { "3/4 " } } else { "" };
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
