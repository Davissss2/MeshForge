mod env;
mod gif;
mod post;
mod raster;
mod shade;
mod shadow;

pub use gif::{encode_animated_gif, render_anim_gif};

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;

use crate::math::{clamp01, Mat4, Vec3};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32, TextureMaps};
use crate::vfx::{evaluate_vfx_frame, VfxFrame};
use env::{aces_tonemap, srgb_lut, srgb_to_lin, RenderEnv};
use post::{apply_emissive_bloom, apply_icon_drop_shadow, apply_ssao};
use raster::render_hdr_from_scene;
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
    pub(super) mat_idx: usize,
    pub(super) is_outline: bool,
}

pub(super) struct PreparedMat {
    pub(super) base_lin: [f32; 3],
    pub(super) em_lin: [f32; 3],
    pub(super) em_int: f32,
    pub(super) rough: f32,
    pub(super) metal: f32,
    pub(super) clearcoat: f32,
    pub(super) opacity: f32,
    pub(super) blend: u8, // 0=opaque, 1=alpha, 2=add
    pub(super) shade: u8, // 0=pbr, 1=toon, 2=unlit
    pub(super) outline: f32,
    pub(super) bloom: f32,
    pub(super) bump_scale: f32,
    pub(super) uv_scale: [f32; 2],
    pub(super) tex: Option<Arc<TextureMaps>>,
    pub(super) vfx: Option<Arc<VfxFrame>>,
}


struct PreparedWorldObj {
    wpos: Vec<Vec3>,
    wnrm: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    mat_idx: usize,
    is_fx: bool,
}

struct PreparedRenderScene {
    mats: Vec<PreparedMat>,
    lights: Vec<(bool, Vec3, [f32; 3], f32)>,
    key_dir: Vec3,
    objs: Vec<PreparedWorldObj>,
    shadow_map: ShadowMap,
    bmin: Vec3,
    bmax: Vec3,
    scenter: Vec3,
    srad: f32,
    floor_y: f32,
    show_studio_floor: bool,
    env: RenderEnv,
    cur_t: f32,
}

fn prepare_render_scene(engine: &SceneEngine, min_tex_res: u32, shadow_res: usize) -> PreparedRenderScene {
    let default_mat = MaterialDef::default_mat("default");
    let mut mats: Vec<PreparedMat> = Vec::with_capacity(engine.state.materials.len().max(1));
    let mut mat_map: HashMap<String, usize> = HashMap::with_capacity(engine.state.materials.len());
    let mut vfx_dedup: HashMap<&str, Arc<VfxFrame>> = HashMap::new();

    let cur_t = engine.state.timeline.time;
    for (id, mat) in &engine.state.materials {
        mat_map.insert(id.clone(), mats.len());
        let vfx_frame = mat.vfx.as_deref().and_then(|vid| {
            if let Some(cached) = vfx_dedup.get(vid) {
                return Some(Arc::clone(cached));
            }
            engine.state.vfx_stacks.get(vid).map(|stack| {
                let arc = Arc::new(evaluate_vfx_frame(stack, cur_t, 256));
                vfx_dedup.insert(vid, Arc::clone(&arc));
                arc
            })
        });
        let blend = if vfx_frame.is_some() {
            if mat.blend == "alpha" { 1 } else { 2 }
        } else if mat.blend == "add" {
            2
        } else if mat.blend == "alpha" || mat.opacity < 0.99 || mat.transmission > 0.05 {
            1
        } else {
            0
        };
        let eff_opacity = if mat.transmission > 0.05 { (1.0 - mat.transmission * 0.72).clamp(0.18, 0.92) } else { mat.opacity.clamp(0.0, 1.0) };
        let shade = match mat.shade.as_str() {
            "unlit" | "flat" | "pixel" => 2,
            "toon" | "cel" => 1,
            _ => 0,
        };
        mats.push(PreparedMat {
            base_lin: srgb_to_lin(hex_to_rgb_f32(&mat.color)),
            em_lin: srgb_to_lin(hex_to_rgb_f32(&mat.emissive)),
            em_int: mat.emissive_intensity,
            rough: mat.roughness.clamp(0.06, 1.0),
            metal: mat.metallic.clamp(0.0, 1.0),
            clearcoat: mat.clearcoat.clamp(0.0, 1.0),
            opacity: eff_opacity,
            blend,
            shade,
            outline: mat.outline.max(0.0),
            bloom: mat.bloom.clamp(0.0, 3.0),
            bump_scale: mat.texture.as_ref().map(|t| t.bump).unwrap_or(0.0),
            uv_scale: mat.uv_scale,
            tex: mat.texture.as_ref().map(|r| generate_texture_maps_min_res(r, min_tex_res)),
            vfx: vfx_frame,
        });
    }
    let def_idx = *mat_map.get("default").unwrap_or(&0);
    if mats.is_empty() {
        mats.push(PreparedMat {
            base_lin: srgb_to_lin(hex_to_rgb_f32(&default_mat.color)),
            em_lin: [0.0; 3], em_int: 0.0, rough: 0.55, metal: 0.1, clearcoat: 0.0,
            opacity: 1.0, blend: 0, shade: 0, outline: 0.0, bloom: 1.0,
            bump_scale: 0.0, uv_scale: [1.0, 1.0], tex: None, vfx: None,
        });
    }

    let lights: Vec<(bool, Vec3, [f32; 3], f32)> = engine
        .state
        .lights
        .iter()
        .map(|l| {
            let is_dir = l.kind == "dir";
            let lp = Vec3::from_arr(l.pos);
            let p_or_dir = if is_dir { lp.norm() } else { lp };
            (is_dir, p_or_dir, srgb_to_lin(hex_to_rgb_f32(&l.color)), l.intensity * 2.1)
        })
        .collect();
    let key_dir = lights.first().map(|l| if l.0 { l.1 } else { l.1.norm() }).unwrap_or_else(|| Vec3::new(5.0, 9.0, 6.0).norm());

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
        let mat_idx = *mat_map.get(&obj.material).unwrap_or(&def_idx);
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
        if !is_fx {
            for t in mesh_arc.indices.chunks_exact(3) {
                shadow_tris.push((wpos[t[0] as usize], wpos[t[1] as usize], wpos[t[2] as usize]));
            }
        }
        objs.push(PreparedWorldObj {
            wpos,
            wnrm,
            uvs: mesh_arc.uvs.clone(),
            indices: mesh_arc.indices.clone(),
            mat_idx,
            is_fx,
        });
    }

    let scenter = if shadow_tris.is_empty() { Vec3::ZERO } else { (bmin + bmax) * 0.5 };
    let srad = if shadow_tris.is_empty() { 3.0 } else { (bmax - bmin).len() * 0.5 };
    let shadow_map = build_shadow_map(&shadow_tris, key_dir, scenter, srad, shadow_res);
    let floor_y = if shadow_tris.is_empty() { 0.0 } else { bmin.y.min(0.0) };
    let env = RenderEnv::from_name(engine.state.env.as_str());
    let show_studio_floor = !has_explicit_ground && !shadow_tris.is_empty() && !env.is_white;

    PreparedRenderScene {
        mats, lights, key_dir, objs, shadow_map,
        bmin: if all_min.x <= all_max.x { all_min } else { Vec3::ZERO },
        bmax: if all_min.x <= all_max.x { all_max } else { Vec3::ZERO },
        scenter, srad, floor_y, show_studio_floor, env, cur_t,
    }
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
    let scale = if ssaa && out_w <= 1600 { 2 } else { 1 };
    let rw = out_w * scale;
    let rh = out_h * scale;

    let is_white_env = scene.env.is_white;
    let (mut hdr, em_buf, depth, flags) = render_hdr_from_scene(engine, scene, rw, rh, eye, target, fov);
    apply_ssao(&mut hdr, &depth, &flags, rw, rh);
    apply_emissive_bloom(&mut hdr, &em_buf, rw, rh);
    if scene.env.is_icon {
        apply_icon_drop_shadow(&mut hdr, &flags, rw, rh);
    }

    // Parallel SSAA + ACES + sRGB LUT resolve
    let lut = srgb_lut();
    let hdr_ref = &hdr;
    let flags_ref = &flags;
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_per = (out_h + threads - 1) / threads;
    let mut fb = vec![0u8; out_w * out_h * 4];
    thread::scope(|scope| {
        let mut y0_row = 0usize;
        for chunk in fb.chunks_mut(rows_per * out_w * 4) {
            let start_y = y0_row;
            let band_h = chunk.len() / (out_w * 4);
            y0_row += band_h;
            scope.spawn(move || {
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
                                let p = hdr_ref[sidx];
                                let fl = flags_ref[sidx];
                                if (fl & 1) != 0 || (is_white_env && (fl & 2) == 0) {
                                    direct_cnt += 1;
                                }
                                avg[0] += p[0]; avg[1] += p[1]; avg[2] += p[2];
                            }
                        }
                        let p4 = (ly * out_w + x) * 4;
                        if direct_cnt * 2 >= half_samples {
                            chunk[p4] = lut[(clamp01(avg[0] * inv_s) * 1024.0) as usize];
                            chunk[p4 + 1] = lut[(clamp01(avg[1] * inv_s) * 1024.0) as usize];
                            chunk[p4 + 2] = lut[(clamp01(avg[2] * inv_s) * 1024.0) as usize];
                        } else {
                            let k = vig * inv_s * 1.08;
                            chunk[p4] = lut[(aces_tonemap(avg[0] * k) * 1024.0) as usize];
                            chunk[p4 + 1] = lut[(aces_tonemap(avg[1] * k) * 1024.0) as usize];
                            chunk[p4 + 2] = lut[(aces_tonemap(avg[2] * k) * 1024.0) as usize];
                        }
                        chunk[p4 + 3] = 255;
                    }
                }
            });
        }
    });
    fb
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
    let (eye, tgt, fov) = engine.resolved_camera_at(engine.state.timeline.time);
    let rgba = render_rgba_with_cam_ex(
        engine, w, h,
        eye, tgt, fov,
        true,
        min_tex_res,
        shadow_res,
    );
    encode_png(w, h, &rgba)
}

// Crisp transparent-background 3D icon renderer (2x SSAA, zero background haloing on cel outlines)
pub fn render_icon_rgba_alpha(engine: &SceneEngine, width: u32, height: u32) -> Vec<u8> {
    let out_w = width.clamp(32, 1024) as usize;
    let out_h = height.clamp(32, 1024) as usize;
    let scale = 2usize;
    let rw = out_w * scale;
    let rh = out_h * scale;
    let scene = prepare_render_scene(engine, 256, 256);
    let eye = Vec3::from_arr(engine.state.camera.pos);
    let target = Vec3::from_arr(engine.state.camera.target);
    let fov = engine.state.camera.fov;

    let (mut hdr, em_buf, depth, flags) = render_hdr_from_scene(engine, &scene, rw, rh, eye, target, fov);
    if !scene.env.is_icon {
        apply_ssao(&mut hdr, &depth, &flags, rw, rh);
        apply_emissive_bloom(&mut hdr, &em_buf, rw, rh);
    }

    let lut = srgb_lut();
    let mut fb = vec![0u8; out_w * out_h * 4];
    let hdr_ref = &hdr;
    let flags_ref = &flags;
    let is_icon = scene.env.is_icon;

    for y in 0..out_h {
        for x in 0..out_w {
            let mut avg = [0.0f32; 3];
            let mut cov = 0u32;
            let mut direct_cnt = 0u32;
            for sy in 0..scale {
                let srow = (y * scale + sy) * rw + x * scale;
                for sx in 0..scale {
                    let sidx = srow + sx;
                    let fl = flags_ref[sidx];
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
            if cov == 0 {
                continue;
            }
            let p4 = (y * out_w + x) * 4;
            let inv_c = 1.0 / cov as f32;
            if direct_cnt * 2 >= cov {
                fb[p4] = lut[(clamp01(avg[0] * inv_c) * 1024.0) as usize];
                fb[p4 + 1] = lut[(clamp01(avg[1] * inv_c) * 1024.0) as usize];
                fb[p4 + 2] = lut[(clamp01(avg[2] * inv_c) * 1024.0) as usize];
            } else {
                let k = inv_c * 1.08;
                fb[p4] = lut[(aces_tonemap(avg[0] * k) * 1024.0) as usize];
                fb[p4 + 1] = lut[(aces_tonemap(avg[1] * k) * 1024.0) as usize];
                fb[p4 + 2] = lut[(aces_tonemap(avg[2] * k) * 1024.0) as usize];
            }
            fb[p4 + 3] = ((cov * 255 + 2) / 4) as u8;
        }
    }
    fb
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

    let frames: std::sync::Mutex<Vec<Option<Vec<u8>>>> = std::sync::Mutex::new((0..total).map(|_| None).collect());
    let next_i = std::sync::atomic::AtomicUsize::new(0);
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, total.min(12));
    thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let idx = next_i.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if idx >= total { break; }
                let mut snap = engine.snapshot_for_read();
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
                if let Ok(mut g) = frames.lock() { g[idx] = Some(tile); }
            });
        }
    });

    let full_w = cols * cell;
    let full_h = rows * cell;
    let mut sheet = vec![0u8; full_w * full_h * 4];
    let built = frames.into_inner().unwrap_or_default();
    for (idx, tile_opt) in built.into_iter().enumerate() {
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
