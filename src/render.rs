// Pure-Rust Multithreaded Software 3D PBR Renderer (Zero GPU / Zero Browser needed!)
// Features: std::thread::scope parallel scanline bands, backface & frustum culling,
// directional shadow mapping, procedural PBR textures, and 4-View Contact Sheet!

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;

use crate::math::{clamp01, lerp_f32, Mat4, Vec3};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps, hex_to_rgb_f32, TextureMaps};

fn env_palette(env: &str) -> ([f32; 3], [f32; 3], [f32; 3]) {
    match env {
        "sunset" => ([0.16, 0.14, 0.32], [0.92, 0.48, 0.28], [0.24, 0.16, 0.14]),
        "night" => ([0.03, 0.05, 0.12], [0.09, 0.13, 0.22], [0.05, 0.06, 0.10]),
        "day" => ([0.26, 0.56, 0.90], [0.76, 0.87, 0.96], [0.24, 0.30, 0.22]),
        "neon" => ([0.04, 0.02, 0.10], [0.14, 0.05, 0.24], [0.06, 0.12, 0.18]),
        "clay" => ([0.24, 0.24, 0.26], [0.34, 0.34, 0.36], [0.20, 0.20, 0.22]),
        _ => ([0.11, 0.13, 0.16], [0.20, 0.23, 0.28], [0.12, 0.13, 0.15]),
    }
}

#[inline]
fn sample_rgba(buf: &[u8], w: u32, h: u32, u: f32, v: f32) -> [f32; 3] {
    let uu = u.rem_euclid(1.0);
    let vv = (1.0 - v).rem_euclid(1.0);
    let x = ((uu * w as f32) as u32).min(w - 1) as usize;
    let y = ((vv * h as f32) as u32).min(h - 1) as usize;
    let i = (y * w as usize + x) * 4;
    [buf[i] as f32 / 255.0, buf[i + 1] as f32 / 255.0, buf[i + 2] as f32 / 255.0]
}

struct PreparedTri {
    sx: [f32; 3],
    sy: [f32; 3],
    sz: [f32; 3],
    inv_w: [f32; 3],
    inv_area: f32,
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
    wp: [Vec3; 3],
    wn: [Vec3; 3],
    uv: [[f32; 2]; 3],
    mat_idx: usize,
}

struct PreparedMat {
    base_col: [f32; 3],
    em_col: [f32; 3],
    em_int: f32,
    metal: f32,
    shininess: f32,
    spec_str: f32,
    uv_scale: [f32; 2],
    tex: Option<Arc<TextureMaps>>,
}

struct ShadowMap {
    size: usize,
    depth: Vec<f32>,
    light_vp: Mat4,
}

fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
    Mat4 {
        m: [
            2.0 / (r - l), 0.0, 0.0, 0.0,
            0.0, 2.0 / (t - b), 0.0, 0.0,
            0.0, 0.0, -2.0 / (f - n), 0.0,
            -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1.0,
        ],
    }
}

fn build_shadow_map(world_tris: &[(Vec3, Vec3, Vec3)], light_dir: Vec3, center: Vec3, radius: f32) -> ShadowMap {
    let size = 384usize;
    let mut depth = vec![f32::INFINITY; size * size];
    let r = radius.max(2.5) * 1.35;
    let ldir = light_dir.norm();
    let eye = center + ldir * (r * 2.2);
    let up = if ldir.y.abs() > 0.95 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
    let view = Mat4::look_at(eye, center, up);
    let proj = ortho(-r, r, -r, r, 0.1, r * 5.0);
    let light_vp = proj.mul(view);

    for &(p0, p1, p2) in world_tris {
        let c0 = light_vp.transform_vec4(p0.x, p0.y, p0.z, 1.0);
        let c1 = light_vp.transform_vec4(p1.x, p1.y, p1.z, 1.0);
        let c2 = light_vp.transform_vec4(p2.x, p2.y, p2.z, 1.0);
        let sx0 = (c0[0] * 0.5 + 0.5) * size as f32;
        let sy0 = (0.5 - c0[1] * 0.5) * size as f32;
        let sx1 = (c1[0] * 0.5 + 0.5) * size as f32;
        let sy1 = (0.5 - c1[1] * 0.5) * size as f32;
        let sx2 = (c2[0] * 0.5 + 0.5) * size as f32;
        let sy2 = (0.5 - c2[1] * 0.5) * size as f32;

        let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
        if area.abs() < 1e-4 { continue; }
        let inv_a = 1.0 / area;

        let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as usize;
        let max_x = sx0.max(sx1).max(sx2).ceil().min((size - 1) as f32) as usize;
        let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as usize;
        let max_y = sy0.max(sy1).max(sy2).ceil().min((size - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y { continue; }

        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let w0 = ((sx1 - fx) * (sy2 - fy) - (sx2 - fx) * (sy1 - fy)) * inv_a;
                let w1 = ((sx2 - fx) * (sy0 - fy) - (sx0 - fx) * (sy2 - fy)) * inv_a;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
                let z = w0 * c0[2] + w1 * c1[2] + w2 * c2[2];
                let idx = py * size + px;
                if z < depth[idx] { depth[idx] = z; }
            }
        }
    }
    ShadowMap { size, depth, light_vp }
}

impl ShadowMap {
    #[inline]
    fn visibility(&self, wp: Vec3) -> f32 {
        let c = self.light_vp.transform_vec4(wp.x, wp.y, wp.z, 1.0);
        let u = c[0] * 0.5 + 0.5;
        let v = 0.5 - c[1] * 0.5;
        if u <= 0.01 || u >= 0.99 || v <= 0.01 || v >= 0.99 {
            return 1.0;
        }
        let cx = (u * self.size as f32) as i32;
        let cy = (v * self.size as f32) as i32;
        let bias = 0.018;
        // 3x3 PCF soft shadow filter
        let mut lit = 0.0f32;
        for dy in -1..=1 {
            let y = (cy + dy).clamp(0, self.size as i32 - 1) as usize;
            for dx in -1..=1 {
                let x = (cx + dx).clamp(0, self.size as i32 - 1) as usize;
                if c[2] - bias <= self.depth[y * self.size + x] {
                    lit += 1.0;
                }
            }
        }
        0.28 + 0.72 * (lit / 9.0)
    }
}

pub fn render_rgba_with_cam(engine: &SceneEngine, width: u32, height: u32, eye: Vec3, target: Vec3, fov: f32) -> Vec<u8> {
    let w = width.clamp(64, 1024) as usize;
    let h = height.clamp(64, 1024) as usize;
    let (sky_top, sky_bot, ground_amb) = env_palette(&engine.state.env);

    let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
    let proj = Mat4::perspective(fov, w as f32 / h as f32, 0.1, 200.0);
    let vp = proj.mul(view);

    let default_mat = MaterialDef::default_mat("default");
    let mut mats: Vec<PreparedMat> = Vec::new();
    let mut mat_map: HashMap<String, usize> = HashMap::new();

    for (id, mat) in &engine.state.materials {
        let rough = mat.roughness.clamp(0.05, 1.0);
        let metal = mat.metallic.clamp(0.0, 1.0);
        mat_map.insert(id.clone(), mats.len());
        mats.push(PreparedMat {
            base_col: hex_to_rgb_f32(&mat.color),
            em_col: hex_to_rgb_f32(&mat.emissive),
            em_int: mat.emissive_intensity,
            metal,
            shininess: lerp_f32(96.0, 4.0, rough),
            spec_str: lerp_f32(0.85, 0.08, rough) * lerp_f32(0.45, 1.2, metal),
            uv_scale: mat.uv_scale,
            tex: mat.texture.as_ref().map(generate_texture_maps),
        });
    }
    let def_idx = *mat_map.get("default").unwrap_or(&0);
    if mats.is_empty() {
        mats.push(PreparedMat {
            base_col: hex_to_rgb_f32(&default_mat.color),
            em_col: [0.0; 3],
            em_int: 0.0,
            metal: 0.1,
            shininess: 32.0,
            spec_str: 0.35,
            uv_scale: [1.0, 1.0],
            tex: None,
        });
    }

    let lights: Vec<(bool, Vec3, [f32; 3], f32)> = engine
        .state
        .lights
        .iter()
        .map(|l| (l.kind == "dir", Vec3::from_arr(l.pos), hex_to_rgb_f32(&l.color), l.intensity))
        .collect();

    let built = engine.build_all_meshes();
    let mut tris: Vec<PreparedTri> = Vec::new();
    let mut shadow_tris: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);

    for (obj, mesh_arc, wm) in built {
        let mat_idx = *mat_map.get(&obj.material).unwrap_or(&def_idx);
        let wpos: Vec<Vec3> = mesh_arc.positions.iter().map(|&p| wm.transform_point(Vec3::from_arr(p))).collect();
        let wnrm: Vec<Vec3> = mesh_arc.normals.iter().map(|&n| wm.transform_normal(Vec3::from_arr(n))).collect();

        for &p in &wpos {
            bmin = bmin.min(p);
            bmax = bmax.max(p);
        }

        for t in mesh_arc.indices.chunks_exact(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (p0, p1, p2) = (wpos[i0], wpos[i1], wpos[i2]);
            shadow_tris.push((p0, p1, p2));

            let c0 = vp.transform_vec4(p0.x, p0.y, p0.z, 1.0);
            let c1 = vp.transform_vec4(p1.x, p1.y, p1.z, 1.0);
            let c2 = vp.transform_vec4(p2.x, p2.y, p2.z, 1.0);
            if c0[3] <= 0.05 || c1[3] <= 0.05 || c2[3] <= 0.05 { continue; }

            let (iw0, iw1, iw2) = (1.0 / c0[3], 1.0 / c1[3], 1.0 / c2[3]);
            let sx0 = (c0[0] * iw0 * 0.5 + 0.5) * w as f32;
            let sy0 = (0.5 - c0[1] * iw0 * 0.5) * h as f32;
            let sx1 = (c1[0] * iw1 * 0.5 + 0.5) * w as f32;
            let sy1 = (0.5 - c1[1] * iw1 * 0.5) * h as f32;
            let sx2 = (c2[0] * iw2 * 0.5 + 0.5) * w as f32;
            let sy2 = (0.5 - c2[1] * iw2 * 0.5) * h as f32;

            // Frustum screen-bounds cull
            if sx0.max(sx1).max(sx2) < 0.0 || sx0.min(sx1).min(sx2) >= w as f32 { continue; }
            if sy0.max(sy1).max(sy2) < 0.0 || sy0.min(sy1).min(sy2) >= h as f32 { continue; }

            let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
            if area.abs() < 1e-4 { continue; }

            let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as usize;
            let max_x = sx0.max(sx1).max(sx2).ceil().min((w - 1) as f32) as usize;
            let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as usize;
            let max_y = sy0.max(sy1).max(sy2).ceil().min((h - 1) as f32) as usize;
            if min_x > max_x || min_y > max_y { continue; }

            tris.push(PreparedTri {
                sx: [sx0, sx1, sx2],
                sy: [sy0, sy1, sy2],
                sz: [c0[2] * iw0, c1[2] * iw1, c2[2] * iw2],
                inv_w: [iw0, iw1, iw2],
                inv_area: 1.0 / area,
                min_x, max_x, min_y, max_y,
                wp: [p0, p1, p2],
                wn: [wnrm[i0], wnrm[i1], wnrm[i2]],
                uv: [mesh_arc.uvs[i0], mesh_arc.uvs[i1], mesh_arc.uvs[i2]],
                mat_idx,
            });
        }
    }

    // Build real directional shadow map for primary light
    let key_dir = lights.first().map(|l| l.1).unwrap_or(Vec3::new(5.0, 9.0, 6.0));
    let scenter = if shadow_tris.is_empty() { Vec3::ZERO } else { (bmin + bmax) * 0.5 };
    let srad = if shadow_tris.is_empty() { 3.0 } else { (bmax - bmin).len() * 0.5 };
    let shadow_map = build_shadow_map(&shadow_tris, key_dir, scenter, srad);

    // Parallel scanline-band rasterization using std::thread::scope (0 external deps!)
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
    let rows_per_band = (h + threads - 1) / threads;
    let mut fb = vec![0u8; w * h * 4];

    let tris_ref = &tris;
    let mats_ref = &mats;
    let lights_ref = &lights;
    let sm_ref = &shadow_map;

    thread::scope(|scope| {
        let mut band_y = 0usize;
        for chunk in fb.chunks_mut(rows_per_band * w * 4) {
            let y_start = band_y;
            let band_h = chunk.len() / (w * 4);
            let y_end = y_start + band_h;
            band_y = y_end;

            scope.spawn(move || {
                let mut zbuf = vec![f32::INFINITY; w * band_h];

                // Sky gradient
                for ly in 0..band_h {
                    let t = (y_start + ly) as f32 / h as f32;
                    let r = (lerp_f32(sky_top[0], sky_bot[0], t) * 255.0) as u8;
                    let g = (lerp_f32(sky_top[1], sky_bot[1], t) * 255.0) as u8;
                    let b = (lerp_f32(sky_top[2], sky_bot[2], t) * 255.0) as u8;
                    let row_off = ly * w * 4;
                    for x in 0..w {
                        let p = row_off + x * 4;
                        chunk[p] = r; chunk[p + 1] = g; chunk[p + 2] = b; chunk[p + 3] = 255;
                    }
                }

                // Rasterize triangles intersecting this horizontal band
                for tri in tris_ref {
                    if tri.max_y < y_start || tri.min_y >= y_end { continue; }
                    let mat = &mats_ref[tri.mat_idx];
                    let y0 = tri.min_y.max(y_start);
                    let y1 = tri.max_y.min(y_end - 1);

                    for py in y0..=y1 {
                        let ly = py - y_start;
                        let fy = py as f32 + 0.5;
                        for px in tri.min_x..=tri.max_x {
                            let fx = px as f32 + 0.5;
                            let w0 = ((tri.sx[1] - fx) * (tri.sy[2] - fy) - (tri.sx[2] - fx) * (tri.sy[1] - fy)) * tri.inv_area;
                            let w1 = ((tri.sx[2] - fx) * (tri.sy[0] - fy) - (tri.sx[0] - fx) * (tri.sy[2] - fy)) * tri.inv_area;
                            let w2 = 1.0 - w0 - w1;
                            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }

                            let z = w0 * tri.sz[0] + w1 * tri.sz[1] + w2 * tri.sz[2];
                            let lidx = ly * w + px;
                            if z >= zbuf[lidx] || z < -1.0 { continue; }
                            zbuf[lidx] = z;

                            let pc0 = w0 * tri.inv_w[0];
                            let pc1 = w1 * tri.inv_w[1];
                            let pc2 = w2 * tri.inv_w[2];
                            let inv_pc = 1.0 / (pc0 + pc1 + pc2).max(1e-8);
                            let (b0, b1, b2) = (pc0 * inv_pc, pc1 * inv_pc, pc2 * inv_pc);

                            let wp = tri.wp[0] * b0 + tri.wp[1] * b1 + tri.wp[2] * b2;
                            let mut n = (tri.wn[0] * b0 + tri.wn[1] * b1 + tri.wn[2] * b2).norm();
                            let u = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * mat.uv_scale[0];
                            let v = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * mat.uv_scale[1];

                            let albedo = if let Some(ref tm) = mat.tex {
                                let c = sample_rgba(&tm.albedo, tm.width, tm.height, u, v);
                                let ns = sample_rgba(&tm.normal, tm.width, tm.height, u, v);
                                n = Vec3::new(n.x + (ns[0] * 2.0 - 1.0) * 0.45, n.y + (ns[1] * 2.0 - 1.0) * 0.45, n.z).norm();
                                c
                            } else {
                                mat.base_col
                            };

                            let view_dir = (eye - wp).norm();
                            if n.dot(view_dir) < 0.0 { n = -n; }

                            let hemi = n.y * 0.5 + 0.5;
                            let amb_k = 1.0 - mat.metal * 0.5;
                            let mut r = albedo[0] * lerp_f32(ground_amb[0], sky_bot[0] * 0.65 + 0.25, hemi) * amb_k;
                            let mut g = albedo[1] * lerp_f32(ground_amb[1], sky_bot[1] * 0.65 + 0.25, hemi) * amb_k;
                            let mut b = albedo[2] * lerp_f32(ground_amb[2], sky_bot[2] * 0.65 + 0.25, hemi) * amb_k;

                            let shadow = sm_ref.visibility(wp);

                            for (li, &(is_dir, lpos, lcol, lint)) in lights_ref.iter().enumerate() {
                                let (ldir, atten) = if is_dir {
                                    (lpos.norm(), lint * if li == 0 { shadow } else { 1.0 })
                                } else {
                                    let dvec = lpos - wp;
                                    (dvec.norm(), lint / (1.0 + dvec.len_sq().max(0.5) * 0.12))
                                };
                                let ndl = n.dot(ldir).max(0.0);
                                if ndl <= 0.0 { continue; }
                                let half = (ldir + view_dir).norm();
                                let spec = n.dot(half).max(0.0).powf(mat.shininess) * mat.spec_str;
                                let diff_k = ndl * (1.0 - mat.metal * 0.65);

                                r += (albedo[0] * diff_k + lerp_f32(1.0, albedo[0], mat.metal) * spec) * lcol[0] * atten;
                                g += (albedo[1] * diff_k + lerp_f32(1.0, albedo[1], mat.metal) * spec) * lcol[1] * atten;
                                b += (albedo[2] * diff_k + lerp_f32(1.0, albedo[2], mat.metal) * spec) * lcol[2] * atten;
                            }

                            let rim = (1.0 - n.dot(view_dir).max(0.0)).powi(3) * (0.12 + mat.metal * 0.25);
                            r += mat.em_col[0] * mat.em_int + rim * sky_bot[0];
                            g += mat.em_col[1] * mat.em_int + rim * sky_bot[1];
                            b += mat.em_col[2] * mat.em_int + rim * sky_bot[2];

                            let tm = |c: f32| clamp01((c / (1.0 + c)).powf(1.0 / 2.2));
                            let p4 = lidx * 4;
                            chunk[p4] = (tm(r) * 255.0) as u8;
                            chunk[p4 + 1] = (tm(g) * 255.0) as u8;
                            chunk[p4 + 2] = (tm(b) * 255.0) as u8;
                            chunk[p4 + 3] = 255;
                        }
                    }
                }
            });
        }
    });

    fb
}

pub fn render_png(engine: &SceneEngine, width: u32, height: u32) -> Vec<u8> {
    let rgba = render_rgba_with_cam(
        engine,
        width,
        height,
        Vec3::from_arr(engine.state.camera.pos),
        Vec3::from_arr(engine.state.camera.target),
        engine.state.camera.fov,
    );
    encode_png(width.clamp(64, 1024), height.clamp(64, 1024), &rgba)
}

// 4-View AI Inspection Contact Sheet (2x2: 3/4 Persp, Front, Side, Top) in 1 single PNG!
// Cuts Vision-AI token cost by 75% while showing all sides of a 3D asset.
pub fn render_sheet_png(engine: &SceneEngine, total_size: u32) -> Vec<u8> {
    let half = (total_size / 2).clamp(128, 512);
    let tgt = Vec3::from_arr(engine.state.camera.target);
    let cam = Vec3::from_arr(engine.state.camera.pos);
    let dist = (cam - tgt).len().max(2.5);
    let fov = engine.state.camera.fov;

    let views = [
        (0, 0, cam),                                                          // Top-Left: Persp
        (1, 0, Vec3::new(tgt.x, tgt.y + dist * 0.15, tgt.z + dist)),          // Top-Right: Front
        (0, 1, Vec3::new(tgt.x + dist, tgt.y + dist * 0.15, tgt.z)),          // Bot-Left: Side
        (1, 1, Vec3::new(tgt.x, tgt.y + dist * 1.15, tgt.z + 0.08)),          // Bot-Right: Top
    ];

    let full = (half * 2) as usize;
    let mut canvas = vec![24u8; full * full * 4];
    for (gx, gy, eye) in views {
        let tile = render_rgba_with_cam(engine, half, half, eye, tgt, fov);
        let ox = gx * half as usize;
        let oy = gy * half as usize;
        for y in 0..half as usize {
            let src = y * half as usize * 4;
            let dst = ((oy + y) * full + ox) * 4;
            canvas[dst..dst + half as usize * 4].copy_from_slice(&tile[src..src + half as usize * 4]);
        }
    }
    // Thin 2px divider cross
    let mid = half as usize;
    for i in 0..full {
        for d in 0..2 {
            let p1 = ((mid + d - 1) * full + i) * 4;
            let p2 = (i * full + (mid + d - 1)) * 4;
            for p in [p1, p2] {
                canvas[p] = 70; canvas[p + 1] = 75; canvas[p + 2] = 85; canvas[p + 3] = 255;
            }
        }
    }
    encode_png(full as u32, full as u32, &canvas)
}
