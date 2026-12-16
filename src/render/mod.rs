pub mod diag_overlay;
mod env;
mod gif;
pub(crate) mod post;
mod post_cinematic;
mod prepare;
pub mod qa_diff;
mod raster;
mod shade;
mod shadow;
mod sheets;
mod sky_cosmos;
pub(crate) mod tex_filter;
pub mod vfx_qa;
mod water;

#[allow(unused_imports)]
pub use env::build_light_rig_preset;
#[allow(unused_imports)]
pub use gif::{encode_animated_gif, render_anim_gif, render_anim_gif_ex, render_anim_gif_opts, GifOptions};
pub use qa_diff::compute_render_qa_json;
#[allow(unused_imports)]
pub use sheets::{
    render_anim_spritesheet_png, render_filmstrip_png, render_filmstrip_png_ex, render_named_shots_rgba,
    render_sheet_png, render_sheet_png_ex, render_shots_contact_png, render_vfx_time_sheet_png,
    FilmstripOptions,
};
#[cfg(test)]
pub use sheets::{build_filmstrip_timestamps, build_filmstrip_timestamps_ex};
#[allow(unused_imports)]
pub(crate) use prepare::{apply_impact_frame_rgba, compute_vertex_curvature};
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
    Weights,
}

impl AovMode {
    pub fn parse(s: &str) -> Option<Self> {
        let low = s.trim().to_ascii_lowercase();
        if low == "weights" || low == "skin" || low.starts_with("weights:") || low.starts_with("skin:") {
            return Some(Self::Weights);
        }
        match low.as_str() {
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

    pub fn parse_filter(s: &str) -> Option<&str> {
        let trimmed = s.trim();
        trimmed
            .split_once(':')
            .map(|(_, f)| f.trim())
            .filter(|f| !f.is_empty() && *f != "*" && !f.eq_ignore_ascii_case("all"))
    }
}

use std::collections::HashMap;
use std::sync::Arc;

use crate::math::{clamp01, Mat4, Vec3};
use crate::mesh::Mesh;
use crate::pool::{parallel_for_chunks_mut, pool_threads};
use crate::scene::SceneEngine;
use crate::textures::{encode_png, TextureMaps};
use crate::vfx::VfxFrame;
use env::{srgb_lut, RenderEnv};
use prepare::{is_scene_static_for_turntable, parse_impact_event_arg, prepare_render_scene};
use post::{
    apply_dof_preview, apply_emissive_bloom, apply_emissive_bloom_clamped, apply_icon_drop_shadow,
    apply_ssao, apply_volumetric_light_glow,
};
use raster::{render_hdr_from_scene, render_hdr_from_scene_aov};
use shadow::ShadowMap;
use sheets::{apply_preview_env, compute_timeline_camera, draw_filmstrip_badge, has_scene_vfx};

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
    pub(super) sss: f32,
    pub(super) sheen: f32,
    pub(super) iridescence: f32,
    pub(super) opacity: f32,
    pub(super) alpha_test: f32,
    pub(super) tex_has_alpha: bool,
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
    pub(super) tex_mips: Option<Arc<tex_filter::TexMipChain>>,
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

pub(super) struct PreparedRenderScene {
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
    let post_eff = engine.resolved_post_at(engine.state.timeline.time);
    apply_emissive_bloom_clamped(&mut hdr, &em_buf, rw, rh, post_eff.bloom_clamp);
    post_cinematic::apply_cinematic_post_fx(&mut hdr, &em_buf, rw, rh, &post_eff);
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
    render_aov_png_ex(engine, w, h, mode, None)
}

pub fn render_aov_png_ex(engine: &SceneEngine, w: u32, h: u32, mode: AovMode, filter: Option<&str>) -> Vec<u8> {
    let w = w.clamp(64, 3840);
    let h = h.clamp(64, 2160);
    let mut snap = engine.snapshot_for_read();
    let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
    snap.state.camera.roll = roll;
    let scene = if mode == AovMode::Weights {
        prepare::prepare_render_scene_weights(&snap, 512, 768, filter)
    } else {
        prepare_render_scene(&snap, 512, 768)
    };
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

