// MeshForge v0.3.1 — Blender-Class Multithreaded CPU PBR Renderer (0 GPU required)
// Cook-Torrance GGX BRDF + Studio Softbox HDRI IBL + 768px PCF Soft Shadows
// + Smooth Cyclorama Shadow-Catcher Floor + SSAO + Dedicated Emissive Bloom + ACES + 2x SSAA

use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};
use std::thread;

use crate::math::{clamp01, lerp_f32, Mat4, Vec3};
use crate::particles::evaluate_emitter;
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32, TextureMaps};
use crate::vfx::{evaluate_vfx_frame, VfxFrame};

#[inline]
fn srgb_to_lin(c: [f32; 3]) -> [f32; 3] {
    let f = |x: f32| x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878);
    [f(c[0]), f(c[1]), f(c[2])]
}

#[inline]
fn lin_to_srgb_u8(x: f32) -> u8 {
    static LUT: OnceLock<[u8; 1025]> = OnceLock::new();
    let lut = LUT.get_or_init(|| {
        let mut t = [0u8; 1025];
        for i in 0..=1024 {
            t[i] = ((i as f32 / 1024.0).powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        t
    });
    lut[(clamp01(x) * 1024.0) as usize]
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn aces_tonemap(x: f32) -> f32 {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    ((x * (a * x + b)) / (x * (c * x + d) + e)).clamp(0.0, 1.0)
}

// Smooth C1 Studio Backdrop (ZERO horizon seam!)
#[inline]
fn sample_backdrop(dir: Vec3, env: &str) -> [f32; 3] {
    let d = dir.norm();
    let t = smoothstep(-0.35, 0.72, d.y);
    let (low, mid, high) = match env {
        "sunset" => ([0.14, 0.08, 0.09], [0.58, 0.28, 0.16], [0.09, 0.11, 0.24]),
        "night" => ([0.015, 0.02, 0.04], [0.04, 0.065, 0.12], [0.015, 0.025, 0.06]),
        "day" => ([0.22, 0.26, 0.30], [0.52, 0.68, 0.85], [0.16, 0.38, 0.78]),
        "neon" => ([0.025, 0.02, 0.055], [0.085, 0.042, 0.14], [0.02, 0.015, 0.06]),
        "clay" => ([0.18, 0.185, 0.20], [0.30, 0.31, 0.33], [0.22, 0.23, 0.25]),
        "white" | "icon" => return [1.0, 1.0, 1.0],
        _ => ([0.065, 0.072, 0.085], [0.145, 0.158, 0.182], [0.075, 0.085, 0.105]),
    };
    let h_band = (-((d.y - 0.04) * 3.2).powi(2)).exp();
    let mut r = lerp_f32(low[0], high[0], t);
    let mut g = lerp_f32(low[1], high[1], t);
    let mut b = lerp_f32(low[2], high[2], t);
    r = lerp_f32(r, mid[0], h_band * 0.65);
    g = lerp_f32(g, mid[1], h_band * 0.65);
    b = lerp_f32(b, mid[2], h_band * 0.65);
    [r, g, b]
}

// Studio HDRI Softbox Reflections (IBL) — wide overhead strip + warm key panel + cool rim strip!
#[inline]
fn sample_ibl(dir: Vec3, rough: f32, env: &str) -> [f32; 3] {
    let d = dir.norm();
    let mut base = sample_backdrop(d, env);

    let (key_col, rim_col, strip_col) = match env {
        "sunset" => ([2.6, 1.35, 0.65], [0.55, 0.68, 1.2], [1.4, 0.95, 0.65]),
        "night" => ([1.0, 1.25, 1.8], [1.3, 0.48, 1.05], [0.7, 0.9, 1.3]),
        "day" => ([2.2, 2.05, 1.8], [0.65, 0.9, 1.35], [1.6, 1.7, 1.85]),
        "neon" => ([0.45, 1.85, 2.3], [2.1, 0.38, 1.35], [0.85, 1.15, 1.6]),
        "clay" => ([1.5, 1.48, 1.45], [0.75, 0.8, 0.88], [1.1, 1.12, 1.15]),
        _ => ([2.4, 2.25, 2.05], [0.75, 1.05, 1.6], [1.9, 1.95, 2.05]),
    };

    // Soft rectangular overhead studio lightbar (produces crisp glossy ribbon on cars, helmets & bevels!)
    let soft = lerp_f32(0.06, 0.45, rough);
    let overhead = smoothstep(0.62 - soft, 0.92, d.y) * smoothstep(0.65 + soft, 0.15, d.x.abs());
    let key_panel = d.dot(Vec3::new(0.58, 0.68, 0.45).norm()).max(0.0).powf(lerp_f32(28.0, 3.0, rough));
    let rim_panel = d.dot(Vec3::new(-0.72, 0.44, -0.52).norm()).max(0.0).powf(lerp_f32(22.0, 3.0, rough));

    let att = lerp_f32(1.0, 0.28, rough);
    base[0] += (strip_col[0] * overhead * 0.95 + key_col[0] * key_panel + rim_col[0] * rim_panel) * att;
    base[1] += (strip_col[1] * overhead * 0.95 + key_col[1] * key_panel + rim_col[1] * rim_panel) * att;
    base[2] += (strip_col[2] * overhead * 0.95 + key_col[2] * key_panel + rim_col[2] * rim_panel) * att;
    base
}

#[inline]
fn sample_rgba_nearest(buf: &[u8], w: u32, h: u32, u: f32, v: f32) -> [f32; 3] {
    let uu = u.rem_euclid(1.0) * w as f32;
    let vv = (1.0 - v).rem_euclid(1.0) * h as f32;
    let x = (uu.floor() as u32).min(w.saturating_sub(1));
    let y = (vv.floor() as u32).min(h.saturating_sub(1));
    let i = (y as usize * w as usize + x as usize) * 4;
    [buf[i] as f32 / 255.0, buf[i + 1] as f32 / 255.0, buf[i + 2] as f32 / 255.0]
}

#[inline]
fn sample_rgba_bilinear(buf: &[u8], w: u32, h: u32, u: f32, v: f32) -> [f32; 3] {
    let uu = u.rem_euclid(1.0) * w as f32;
    let vv = (1.0 - v).rem_euclid(1.0) * h as f32;
    let x0 = (uu.floor() as u32) % w;
    let y0 = (vv.floor() as u32) % h;
    let x1 = (x0 + 1) % w;
    let y1 = (y0 + 1) % h;
    let fx = uu.fract();
    let fy = vv.fract();
    let get = |x: u32, y: u32| {
        let i = (y as usize * w as usize + x as usize) * 4;
        [buf[i] as f32 / 255.0, buf[i + 1] as f32 / 255.0, buf[i + 2] as f32 / 255.0]
    };
    let c00 = get(x0, y0);
    let c10 = get(x1, y0);
    let c01 = get(x0, y1);
    let c11 = get(x1, y1);
    [
        lerp_f32(lerp_f32(c00[0], c10[0], fx), lerp_f32(c01[0], c11[0], fx), fy),
        lerp_f32(lerp_f32(c00[1], c10[1], fx), lerp_f32(c01[1], c11[1], fx), fy),
        lerp_f32(lerp_f32(c00[2], c10[2], fx), lerp_f32(c01[2], c11[2], fx), fy),
    ]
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
    wt: Vec3,
    uv: [[f32; 2]; 3],
    mat_idx: usize,
    is_outline: bool,
}

struct PreparedMat {
    base_lin: [f32; 3],
    em_lin: [f32; 3],
    em_int: f32,
    rough: f32,
    metal: f32,
    clearcoat: f32,
    opacity: f32,
    blend: u8, // 0=opaque, 1=alpha, 2=add
    shade: u8, // 0=pbr, 1=toon, 2=unlit
    outline: f32,
    bloom: f32,
    bump_scale: f32,
    uv_scale: [f32; 2],
    tex: Option<Arc<TextureMaps>>,
    vfx: Option<Arc<VfxFrame>>,
}

fn sample_vfx_bilinear(frame: &VfxFrame, u: f32, v: f32) -> ([f32; 3], f32) {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let fu = u.clamp(0.0, 0.9999) * (w - 1) as f32;
    let fv = v.clamp(0.0, 0.9999) * (h - 1) as f32;
    let x0 = fu.floor() as usize;
    let y0 = fv.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fu - x0 as f32;
    let ty = fv - y0 as f32;

    let p00 = y0 * w + x0;
    let p10 = y0 * w + x1;
    let p01 = y1 * w + x0;
    let p11 = y1 * w + x1;

    let mut rgb = [0.0f32; 3];
    for c in 0..3 {
        let top = lerp_f32(frame.hdr_emissive[p00][c], frame.hdr_emissive[p10][c], tx);
        let bot = lerp_f32(frame.hdr_emissive[p01][c], frame.hdr_emissive[p11][c], tx);
        rgb[c] = lerp_f32(top, bot, ty);
    }
    let a00 = frame.rgba[p00 * 4 + 3] as f32 / 255.0;
    let a10 = frame.rgba[p10 * 4 + 3] as f32 / 255.0;
    let a01 = frame.rgba[p01 * 4 + 3] as f32 / 255.0;
    let a11 = frame.rgba[p11 * 4 + 3] as f32 / 255.0;
    let a = lerp_f32(lerp_f32(a00, a10, tx), lerp_f32(a01, a11, tx), ty);
    (rgb, a)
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

fn build_shadow_map(world_tris: &[(Vec3, Vec3, Vec3)], light_dir: Vec3, center: Vec3, radius: f32, size: usize) -> ShadowMap {
    let mut depth = vec![f32::INFINITY; size * size];
    let r = radius.max(2.2) * 1.4;
    let ldir = light_dir.norm();
    let eye = center + ldir * (r * 2.5);
    let up = if ldir.y.abs() > 0.95 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
    let view = Mat4::look_at(eye, center, up);
    let proj = ortho(-r, r, -r, r, 0.1, r * 6.0);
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
    fn visibility(&self, wp: Vec3, ndl: f32) -> f32 {
        let c = self.light_vp.transform_vec4(wp.x, wp.y, wp.z, 1.0);
        let u = c[0] * 0.5 + 0.5;
        let v = 0.5 - c[1] * 0.5;
        if u <= 0.01 || u >= 0.99 || v <= 0.01 || v >= 0.99 { return 1.0; }
        let cx = (u * self.size as f32) as i32;
        let cy = (v * self.size as f32) as i32;
        let bias = (0.005 + 0.011 * (1.0 - ndl)).clamp(0.004, 0.018);
        let mut lit = 0.0f32;
        for dy in -2..=2 {
            let y = (cy + dy).clamp(0, self.size as i32 - 1) as usize;
            for dx in -2..=2 {
                let x = (cx + dx).clamp(0, self.size as i32 - 1) as usize;
                if c[2] - bias <= self.depth[y * self.size + x] { lit += 1.0; }
            }
        }
        0.18 + 0.82 * (lit / 25.0)
    }
}

#[inline]
fn eval_pbr_light(
    n: Vec3,
    v: Vec3,
    l: Vec3,
    albedo: [f32; 3],
    rough: f32,
    metal: f32,
    lcol: [f32; 3],
    atten: f32,
) -> [f32; 3] {
    let ndl = n.dot(l).max(0.0);
    if ndl <= 0.0 { return [0.0; 3]; }
    let ndv = n.dot(v).max(0.001);
    let h = (l + v).norm();
    let ndh = n.dot(h).max(0.0);
    let hdv = h.dot(v).max(0.0);

    let a = (rough * rough).max(0.003);
    let a2 = a * a;
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d_ggx = a2 / (PI * denom * denom).max(1e-6);

    let k = (rough + 1.0) * (rough + 1.0) * 0.125;
    let g = (ndv / (ndv * (1.0 - k) + k)) * (ndl / (ndl * (1.0 - k) + k));

    let f_pow = (1.0 - hdv).powi(5);
    let f0 = [
        lerp_f32(0.04, albedo[0], metal),
        lerp_f32(0.04, albedo[1], metal),
        lerp_f32(0.04, albedo[2], metal),
    ];
    let f = [
        f0[0] + (1.0 - f0[0]) * f_pow,
        f0[1] + (1.0 - f0[1]) * f_pow,
        f0[2] + (1.0 - f0[2]) * f_pow,
    ];

    let spec_k = ((d_ggx * g) / (4.0 * ndv * ndl).max(0.001)).min(2.8);
    let rad = [lcol[0] * atten * ndl, lcol[1] * atten * ndl, lcol[2] * atten * ndl];

    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let kd = (1.0 - f[c]) * (1.0 - metal);
        out[c] = (kd * albedo[c] / PI + f[c] * spec_k) * rad[c];
    }
    out
}

fn render_hdr_internal(
    engine: &SceneEngine,
    w: usize,
    h: usize,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    min_tex_res: u32,
    shadow_res: usize,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<f32>, Vec<u8>) {
    let cam_fwd = (target - eye).norm();
    let base_right = cam_fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
    let base_up = base_right.cross(cam_fwd).norm();
    let (rs, rc) = engine.state.camera.roll.to_radians().sin_cos();
    let cam_right = (base_right * rc + base_up * rs).norm();
    let cam_up = (base_up * rc - base_right * rs).norm();

    let view = Mat4::look_at(eye, target, cam_up);
    let proj = Mat4::perspective(fov, w as f32 / h as f32, 0.1, 200.0);
    let vp = proj.mul(view);
    let tan_half_fov = (fov.to_radians() * 0.5).tan();
    let aspect = w as f32 / h as f32;

    let default_mat = MaterialDef::default_mat("default");
    let mut mats: Vec<PreparedMat> = Vec::new();
    let mut mat_map: HashMap<String, usize> = HashMap::new();

    let cur_t = engine.state.timeline.time;
    for (id, mat) in &engine.state.materials {
        mat_map.insert(id.clone(), mats.len());
        let vfx_frame = mat
            .vfx
            .as_ref()
            .and_then(|vid| engine.state.vfx_stacks.get(vid))
            .map(|stack| Arc::new(evaluate_vfx_frame(stack, cur_t, 256)));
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
        .map(|l| (l.kind == "dir", Vec3::from_arr(l.pos), srgb_to_lin(hex_to_rgb_f32(&l.color)), l.intensity * 2.1))
        .collect();

    let built = engine.build_all_meshes();
    let mut tris: Vec<PreparedTri> = Vec::new();
    let mut fx_tris: Vec<PreparedTri> = Vec::new();
    let mut shadow_tris: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_explicit_ground = false;

    for (obj, mesh_arc, wm) in built {
        let is_ground_obj = obj.kind == "plane" || obj.kind == "terrain" || obj.kind == "floor";
        if is_ground_obj {
            has_explicit_ground = true;
        }
        let mat_idx = *mat_map.get(&obj.material).unwrap_or(&def_idx);
        let is_fx = mats[mat_idx].blend != 0;
        let wpos: Vec<Vec3> = mesh_arc.positions.iter().map(|&p| wm.transform_point(Vec3::from_arr(p))).collect();
        let wnrm: Vec<Vec3> = mesh_arc.normals.iter().map(|&n| wm.transform_normal(Vec3::from_arr(n))).collect();

        if !is_ground_obj {
            for &p in &wpos { bmin = bmin.min(p); bmax = bmax.max(p); }
        }

        for t in mesh_arc.indices.chunks_exact(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (p0, p1, p2) = (wpos[i0], wpos[i1], wpos[i2]);
            if !is_fx {
                shadow_tris.push((p0, p1, p2));
            }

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

            if sx0.max(sx1).max(sx2) < 0.0 || sx0.min(sx1).min(sx2) >= w as f32 { continue; }
            if sy0.max(sy1).max(sy2) < 0.0 || sy0.min(sy1).min(sy2) >= h as f32 { continue; }

            let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
            if area.abs() < 1e-4 { continue; }

            let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as usize;
            let max_x = sx0.max(sx1).max(sx2).ceil().min((w - 1) as f32) as usize;
            let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as usize;
            let max_y = sy0.max(sy1).max(sy2).ceil().min((h - 1) as f32) as usize;
            if min_x > max_x || min_y > max_y { continue; }

            let e1 = p1 - p0;
            let e2 = p2 - p0;
            let (uv0, uv1, uv2) = (mesh_arc.uvs[i0], mesh_arc.uvs[i1], mesh_arc.uvs[i2]);
            let (du1, dv1) = (uv1[0] - uv0[0], uv1[1] - uv0[1]);
            let (du2, dv2) = (uv2[0] - uv0[0], uv2[1] - uv0[1]);
            let det = du1 * dv2 - du2 * dv1;
            let wt = if det.abs() > 1e-6 {
                ((e1 * dv2 - e2 * dv1) * (1.0 / det)).norm()
            } else {
                let fn_v = wnrm[i0];
                let up = if fn_v.y.abs() < 0.95 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                up.cross(fn_v).norm()
            };

            let prepared = PreparedTri {
                sx: [sx0, sx1, sx2], sy: [sy0, sy1, sy2], sz: [c0[2] * iw0, c1[2] * iw1, c2[2] * iw2],
                inv_w: [iw0, iw1, iw2], inv_area: 1.0 / area,
                min_x, max_x, min_y, max_y,
                wp: [p0, p1, p2], wn: [wnrm[i0], wnrm[i1], wnrm[i2]], wt, uv: [uv0, uv1, uv2], mat_idx,
                is_outline: false,
            };
            if is_fx { fx_tris.push(prepared); } else { tris.push(prepared); }
        }

        // Watertight Inverted-Hull Ink Outline (welded smooth normals -> zero corner gaps!)
        let outline_w = mats[mat_idx].outline;
        if outline_w > 0.0005 && !is_fx && !wpos.is_empty() {
            let mut weld_n: HashMap<(i32, i32, i32), Vec3> = HashMap::new();
            let qkey = |v: Vec3| ((v.x * 500.0).round() as i32, (v.y * 500.0).round() as i32, (v.z * 500.0).round() as i32);
            for t in mesh_arc.indices.chunks_exact(3) {
                let (p0, p1, p2) = (wpos[t[0] as usize], wpos[t[1] as usize], wpos[t[2] as usize]);
                let fn_raw = (p1 - p0).cross(p2 - p0);
                let l = fn_raw.len();
                if l > 1e-7 {
                    let fn_u = fn_raw * (1.0 / l);
                    for p in [p0, p1, p2] {
                        let e = weld_n.entry(qkey(p)).or_insert(Vec3::ZERO);
                        *e = *e + fn_u;
                    }
                }
            }
            for t in mesh_arc.indices.chunks_exact(3) {
                let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                let (p0, p1, p2) = (wpos[i0], wpos[i1], wpos[i2]);
                let n0 = weld_n.get(&qkey(p0)).copied().unwrap_or(wnrm[i0]).norm();
                let n1 = weld_n.get(&qkey(p1)).copied().unwrap_or(wnrm[i1]).norm();
                let n2 = weld_n.get(&qkey(p2)).copied().unwrap_or(wnrm[i2]).norm();
                let (op0, op1, op2) = (p0 + n0 * outline_w, p1 + n1 * outline_w, p2 + n2 * outline_w);
                let c0 = vp.transform_vec4(op0.x, op0.y, op0.z, 1.0);
                let c1 = vp.transform_vec4(op1.x, op1.y, op1.z, 1.0);
                let c2 = vp.transform_vec4(op2.x, op2.y, op2.z, 1.0);
                if c0[3] <= 0.05 || c1[3] <= 0.05 || c2[3] <= 0.05 { continue; }
                let (iw0, iw1, iw2) = (1.0 / c0[3], 1.0 / c1[3], 1.0 / c2[3]);
                let sx0 = (c0[0] * iw0 * 0.5 + 0.5) * w as f32;
                let sy0 = (0.5 - c0[1] * iw0 * 0.5) * h as f32;
                let sx1 = (c1[0] * iw1 * 0.5 + 0.5) * w as f32;
                let sy1 = (0.5 - c1[1] * iw1 * 0.5) * h as f32;
                let sx2 = (c2[0] * iw2 * 0.5 + 0.5) * w as f32;
                let sy2 = (0.5 - c2[1] * iw2 * 0.5) * h as f32;
                let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
                // Backfaces ONLY (in screen Y-down coords, CCW frontfaces have area < 0, backfaces have area > 0!)
                if area <= 1e-4 { continue; }
                if sx0.max(sx1).max(sx2) < 0.0 || sx0.min(sx1).min(sx2) >= w as f32 { continue; }
                if sy0.max(sy1).max(sy2) < 0.0 || sy0.min(sy1).min(sy2) >= h as f32 { continue; }
                let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as usize;
                let max_x = sx0.max(sx1).max(sx2).ceil().min((w - 1) as f32) as usize;
                let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as usize;
                let max_y = sy0.max(sy1).max(sy2).ceil().min((h - 1) as f32) as usize;
                if min_x > max_x || min_y > max_y { continue; }
                tris.push(PreparedTri {
                    sx: [sx0, sx1, sx2], sy: [sy0, sy1, sy2], sz: [c0[2] * iw0, c1[2] * iw1, c2[2] * iw2],
                    inv_w: [iw0, iw1, iw2], inv_area: 1.0 / area,
                    min_x, max_x, min_y, max_y,
                    wp: [op0, op1, op2], wn: [n0, n1, n2], wt: Vec3::new(1.0, 0.0, 0.0),
                    uv: [[0.0; 2]; 3], mat_idx, is_outline: true,
                });
            }
        }
    }

    let key_dir = lights.first().map(|l| l.1).unwrap_or(Vec3::new(5.0, 9.0, 6.0));
    let scenter = if shadow_tris.is_empty() { Vec3::ZERO } else { (bmin + bmax) * 0.5 };
    let srad = if shadow_tris.is_empty() { 3.0 } else { (bmax - bmin).len() * 0.5 };
    let shadow_map = build_shadow_map(&shadow_tris, key_dir, scenter, srad, shadow_res);
    let floor_y = if shadow_tris.is_empty() { 0.0 } else { bmin.y.min(0.0) };
    let env_name = engine.state.env.as_str();
    let is_white_env = env_name == "white" || env_name == "icon";
    let show_studio_floor = !has_explicit_ground && !shadow_tris.is_empty() && !is_white_env;

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_per_band = (h + threads - 1) / threads;
    let mut hdr = vec![[0.0f32; 3]; w * h];
    let mut em_buf = vec![[0.0f32; 3]; w * h];
    let mut depth = vec![f32::INFINITY; w * h];
    let mut flags = vec![0u8; w * h];

    let tris_ref = &tris;
    let fx_tris_ref = &fx_tris;
    let mats_ref = &mats;
    let lights_ref = &lights;
    let sm_ref = &shadow_map;

    // Pre-project 3D physics particles with screen-space velocity vectors for AAA stylized shapes (ZERO circular blobs!)
    let mut screen_particles: Vec<(f32, f32, f32, f32, f32, f32, [f32; 3], f32, bool, u8, f32)> = Vec::new();
    for em in &engine.state.emitters {
        for p in evaluate_emitter(em, cur_t) {
            let clip = vp.transform_vec4(p.pos[0], p.pos[1], p.pos[2], 1.0);
            if clip[3] <= 0.1 { continue; }
            let iw = 1.0 / clip[3];
            let sx = (clip[0] * iw * 0.5 + 0.5) * w as f32;
            let sy = (0.5 - clip[1] * iw * 0.5) * h as f32;
            let sz = clip[2] * iw;
            let clip2 = vp.transform_vec4(p.pos[0] + p.vel[0] * 0.05, p.pos[1] + p.vel[1] * 0.05, p.pos[2] + p.vel[2] * 0.05, 1.0);
            let (mut dir_x, mut dir_y) = if clip2[3] > 0.1 {
                let iw2 = 1.0 / clip2[3];
                ((clip2[0] * iw2 * 0.5 + 0.5) * w as f32 - sx, (0.5 - clip2[1] * iw2 * 0.5) * h as f32 - sy)
            } else { (0.0, -1.0) };
            let dl = dir_x.hypot(dir_y);
            if dl > 1e-3 { dir_x /= dl; dir_y /= dl; } else { dir_x = 0.0; dir_y = -1.0; }
            let rad_px = ((p.size * h as f32) / (2.0 * clip[3] * tan_half_fov)).clamp(2.0, w as f32 * 0.16);
            let bound = if p.style == 0 { rad_px * 2.6 } else { rad_px * 1.5 };
            if sx + bound < 0.0 || sx - bound >= w as f32 || sy + bound < 0.0 || sy - bound >= h as f32 { continue; }
            screen_particles.push((sx, sy, sz, rad_px, dir_x, dir_y, p.rgb_lin, p.alpha, p.additive, p.style, p.rot));
        }
    }
    let particles_ref = &screen_particles;

    thread::scope(|scope| {
        let mut band_y = 0usize;
        for (((hdr_chunk, em_chunk), z_chunk), fl_chunk) in hdr
            .chunks_mut(rows_per_band * w)
            .zip(em_buf.chunks_mut(rows_per_band * w))
            .zip(depth.chunks_mut(rows_per_band * w))
            .zip(flags.chunks_mut(rows_per_band * w))
        {
            let y_start = band_y;
            let band_h = hdr_chunk.len() / w;
            let y_end = y_start + band_h;
            band_y = y_end;

            scope.spawn(move || {
                // Pass 1A: Smooth Blender Studio Cyclorama Backdrop + Seamless Reflective Shadow-Catcher Floor
                for ly in 0..band_h {
                    let py = y_start + ly;
                    let ndc_y = 1.0 - 2.0 * (py as f32 + 0.5) / h as f32;
                    for px in 0..w {
                        let ndc_x = 2.0 * (px as f32 + 0.5) / w as f32 - 1.0;
                        let ray_dir = (cam_fwd + cam_right * (ndc_x * aspect * tan_half_fov) + cam_up * (ndc_y * tan_half_fov)).norm();
                        let bg = sample_backdrop(ray_dir, env_name);
                        let mut col = bg;
                        let mut z_val = f32::INFINITY;

                        if show_studio_floor && ray_dir.y < -0.002 && eye.y > floor_y {
                            let t_hit = (floor_y - eye.y) / ray_dir.y;
                            if t_hit > 0.05 && t_hit < 80.0 {
                                let hp = eye + ray_dir * t_hit;
                                let dist_xz = (hp.x - scenter.x).hypot(hp.z - scenter.z);
                                let fade = 1.0 - smoothstep(srad * 1.1, srad * 4.2 + 3.0, dist_xz);
                                if fade > 0.002 {
                                    let sh = sm_ref.visibility(hp, 0.82);
                                    let floor_base = match env_name {
                                        "day" => [0.22, 0.24, 0.26],
                                        "sunset" => [0.16, 0.11, 0.11],
                                        "neon" => [0.038, 0.042, 0.072],
                                        "night" => [0.032, 0.04, 0.06],
                                        _ => [0.095, 0.104, 0.12],
                                    };
                                    let refl_dir = Vec3::new(ray_dir.x, -ray_dir.y, ray_dir.z);
                                    let refl = sample_ibl(refl_dir, 0.42, env_name);
                                    let fres = (1.0 - (-ray_dir.y).max(0.0)).powi(4) * 0.24;

                                    // Add colored point-light pool onto studio floor!
                                    let mut pt_r = 0.0f32;
                                    let mut pt_g = 0.0f32;
                                    let mut pt_b = 0.0f32;
                                    for &(is_dir, lpos, lcol, lint) in lights_ref {
                                        if !is_dir {
                                            let dv = lpos - hp;
                                            let d2 = dv.len_sq().max(0.35);
                                            let ndl = dv.norm().y.max(0.0);
                                            let a = (lint * ndl) / (1.0 + d2 * 0.22);
                                            pt_r += lcol[0] * a * 0.35;
                                            pt_g += lcol[1] * a * 0.35;
                                            pt_b += lcol[2] * a * 0.35;
                                        }
                                    }

                                    let lit = [
                                        floor_base[0] * (0.38 + 0.85 * sh) + refl[0] * fres * sh + pt_r,
                                        floor_base[1] * (0.38 + 0.85 * sh) + refl[1] * fres * sh + pt_g,
                                        floor_base[2] * (0.38 + 0.85 * sh) + refl[2] * fres * sh + pt_b,
                                    ];
                                    col = [
                                        lerp_f32(bg[0], lit[0], fade),
                                        lerp_f32(bg[1], lit[1], fade),
                                        lerp_f32(bg[2], lit[2], fade),
                                    ];
                                    let clip = vp.transform_vec4(hp.x, hp.y, hp.z, 1.0);
                                    if clip[3] > 0.05 { z_val = clip[2] / clip[3]; }
                                }
                            }
                        }

                        let idx = ly * w + px;
                        hdr_chunk[idx] = col;
                        z_chunk[idx] = z_val;
                    }
                }

                // Pass 1B: GGX Cook-Torrance Mesh Rasterization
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
                            if z >= z_chunk[lidx] || z < -1.0 { continue; }
                            z_chunk[lidx] = z;

                            if tri.is_outline {
                                hdr_chunk[lidx] = [0.0006, 0.0005, 0.0014];
                                em_chunk[lidx] = [0.0; 3];
                                fl_chunk[lidx] = 3; // UNLIT | OBJECT
                                continue;
                            }

                            let pc0 = w0 * tri.inv_w[0];
                            let pc1 = w1 * tri.inv_w[1];
                            let pc2 = w2 * tri.inv_w[2];
                            let inv_pc = 1.0 / (pc0 + pc1 + pc2).max(1e-8);
                            let (b0, b1, b2) = (pc0 * inv_pc, pc1 * inv_pc, pc2 * inv_pc);

                            let wp = tri.wp[0] * b0 + tri.wp[1] * b1 + tri.wp[2] * b2;
                            let mut n = (tri.wn[0] * b0 + tri.wn[1] * b1 + tri.wn[2] * b2).norm();
                            let u = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * mat.uv_scale[0];
                            let v = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * mat.uv_scale[1];

                            let mut rough = mat.rough;
                            let mut px_em_lin = [0.0f32; 3];
                            let mut has_px_em = false;
                            let albedo = if let Some(ref tm) = mat.tex {
                                let raw_c = if tm.nearest {
                                    sample_rgba_nearest(&tm.albedo, tm.width, tm.height, u, v)
                                } else {
                                    sample_rgba_bilinear(&tm.albedo, tm.width, tm.height, u, v)
                                };
                                let c = srgb_to_lin(raw_c);
                                if let Some(ref em_map) = tm.emissive {
                                    let raw_em = if tm.nearest {
                                        sample_rgba_nearest(em_map, tm.width, tm.height, u, v)
                                    } else {
                                        sample_rgba_bilinear(em_map, tm.width, tm.height, u, v)
                                    };
                                    if raw_em[0] > 0.01 || raw_em[1] > 0.01 || raw_em[2] > 0.01 {
                                        px_em_lin = srgb_to_lin(raw_em);
                                        has_px_em = true;
                                    }
                                }
                                if mat.shade != 2 {
                                    let r_map = if tm.nearest {
                                        sample_rgba_nearest(&tm.roughness, tm.width, tm.height, u, v)[0]
                                    } else {
                                        sample_rgba_bilinear(&tm.roughness, tm.width, tm.height, u, v)[0]
                                    };
                                    rough = (mat.rough * 0.65 + r_map * 0.35).clamp(0.06, 1.0);
                                    if mat.bump_scale > 0.01 {
                                        let ns = sample_rgba_bilinear(&tm.normal, tm.width, tm.height, u, v);
                                        let amp = (mat.bump_scale * 0.42).min(0.45);
                                        let tx = (ns[0] * 2.0 - 1.0) * amp;
                                        let ty = (ns[1] * 2.0 - 1.0) * amp;
                                        let t_vec = (tri.wt - n * tri.wt.dot(n)).norm();
                                        let b_vec = n.cross(t_vec);
                                        n = (n + t_vec * tx + b_vec * ty).norm();
                                    }
                                }
                                c
                            } else {
                                mat.base_lin
                            };

                            let view_dir = (eye - wp).norm();
                            if n.dot(view_dir) < 0.0 { n = -n; }

                            if mat.shade == 2 {
                                // Exact crisp pixel-art / unlit shading (preserves exact palette & jet-black ink!)
                                let kdir = key_dir.norm();
                                let face_shade = if has_px_em || mat.em_int > 0.01 {
                                    1.0
                                } else {
                                    let ndl = n.dot(kdir);
                                    if ndl > 0.35 { 1.0 } else if ndl > -0.15 { 0.88 } else { 0.72 }
                                };
                                let mut r = albedo[0] * face_shade;
                                let mut g = albedo[1] * face_shade;
                                let mut b = albedo[2] * face_shade;
                                if has_px_em {
                                    r = px_em_lin[0]; g = px_em_lin[1]; b = px_em_lin[2];
                                    em_chunk[lidx] = [px_em_lin[0] * mat.bloom, px_em_lin[1] * mat.bloom, px_em_lin[2] * mat.bloom];
                                } else if mat.em_int > 0.01 {
                                    let er = mat.em_lin[0] * mat.em_int;
                                    let eg = mat.em_lin[1] * mat.em_int;
                                    let eb = mat.em_lin[2] * mat.em_int;
                                    r = (r + er).min(1.0); g = (g + eg).min(1.0); b = (b + eb).min(1.0);
                                    em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
                                } else {
                                    em_chunk[lidx] = [0.0; 3];
                                }
                                hdr_chunk[lidx] = [r, g, b];
                                fl_chunk[lidx] = 3; // UNLIT | OBJECT
                                continue;
                            }

                            fl_chunk[lidx] = 2; // OBJECT (lit)

                            if mat.shade == 1 {
                                // Crisp 3-band Cel/Toon shading
                                let kdir = key_dir.norm();
                                let ndl = n.dot(kdir);
                                let band = if ndl > 0.45 { 1.06 } else if ndl > 0.02 { 0.78 } else { 0.50 };
                                let mut r = albedo[0] * band;
                                let mut g = albedo[1] * band;
                                let mut b = albedo[2] * band;
                                if has_px_em {
                                    r = px_em_lin[0] * 1.15; g = px_em_lin[1] * 1.15; b = px_em_lin[2] * 1.15;
                                    em_chunk[lidx] = [px_em_lin[0] * mat.bloom, px_em_lin[1] * mat.bloom, px_em_lin[2] * mat.bloom];
                                } else if mat.em_int > 0.01 {
                                    let er = mat.em_lin[0] * mat.em_int * 1.4;
                                    let eg = mat.em_lin[1] * mat.em_int * 1.4;
                                    let eb = mat.em_lin[2] * mat.em_int * 1.4;
                                    r += er; g += eg; b += eb;
                                    em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
                                } else {
                                    em_chunk[lidx] = [0.0; 3];
                                }
                                hdr_chunk[lidx] = [r, g, b];
                                fl_chunk[lidx] = 3; // crisp cel display curve
                                continue;
                            }

                            let ndv = n.dot(view_dir).max(0.001);
                            let refl = (n * (2.0 * ndv) - view_dir).norm();
                            let env_diff = sample_ibl(n, 0.95, env_name);
                            let env_spec = sample_ibl(refl, rough, env_name);
                            let fres = (1.0 - ndv).powi(5);
                            let f0 = [
                                lerp_f32(0.04, albedo[0], mat.metal),
                                lerp_f32(0.04, albedo[1], mat.metal),
                                lerp_f32(0.04, albedo[2], mat.metal),
                            ];
                            let mut r = 0.0f32;
                            let mut g = 0.0f32;
                            let mut b = 0.0f32;
                            let spec_ibl_k = lerp_f32(1.0, 0.25, rough);
                            for c in 0..3 {
                                let f_ibl = f0[c] + (lerp_f32(1.0, f0[c], rough) - f0[c]) * fres;
                                let kd = (1.0 - f_ibl) * (1.0 - mat.metal);
                                let val = kd * albedo[c] * env_diff[c] * 0.68 + f_ibl * env_spec[c] * spec_ibl_k;
                                if c == 0 { r = val; } else if c == 1 { g = val; } else { b = val; }
                            }

                            for (li, &(is_dir, lpos, lcol, lint)) in lights_ref.iter().enumerate() {
                                let (ldir, mut atten) = if is_dir {
                                    (lpos.norm(), lint)
                                } else {
                                    let dvec = lpos - wp;
                                    (dvec.norm(), lint / (1.0 + dvec.len_sq().max(0.25) * 0.16))
                                };
                                let ndl = n.dot(ldir).max(0.0);
                                if ndl <= 0.0 { continue; }
                                if li == 0 && is_dir {
                                    atten *= sm_ref.visibility(wp, ndl);
                                }
                                let contrib = eval_pbr_light(n, view_dir, ldir, albedo, rough, mat.metal, lcol, atten);
                                r += contrib[0];
                                g += contrib[1];
                                b += contrib[2];
                                if mat.clearcoat > 0.01 {
                                    let hvec = (ldir + view_dir).norm();
                                    let ndh = n.dot(hvec).max(0.0);
                                    let cc_s = ndh.powf(180.0) * mat.clearcoat * (0.14 + 0.86 * (1.0 - hvec.dot(view_dir).max(0.0)).powi(5)) * atten * ndl * 2.4;
                                    r += lcol[0] * cc_s;
                                    g += lcol[1] * cc_s;
                                    b += lcol[2] * cc_s;
                                }
                            }
                            if mat.clearcoat > 0.01 {
                                let cc_env = sample_ibl(refl, 0.06, env_name);
                                let cc_f = (0.04 + 0.96 * fres) * mat.clearcoat * 0.55;
                                r += cc_env[0] * cc_f;
                                g += cc_env[1] * cc_f;
                                b += cc_env[2] * cc_f;
                            }

                            // Write ONLY true emissive energy to dedicated bloom buffer (0 specular fireflies!)
                            if has_px_em {
                                let er = px_em_lin[0] * 1.8;
                                let eg = px_em_lin[1] * 1.8;
                                let eb = px_em_lin[2] * 1.8;
                                r += er; g += eg; b += eb;
                                em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
                            } else if mat.em_int > 0.01 {
                                let er = mat.em_lin[0] * mat.em_int * 2.0;
                                let eg = mat.em_lin[1] * mat.em_int * 2.0;
                                let eb = mat.em_lin[2] * mat.em_int * 2.0;
                                r += er; g += eg; b += eb;
                                em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
                            } else {
                                em_chunk[lidx] = [0.0; 3];
                            }

                            hdr_chunk[lidx] = [r, g, b];
                        }
                    }
                }

                // Pass 1C: AAA Layered VFX Additive & Alpha Blending Pass (depth-tested, no depth write + bloom!)
                for tri in fx_tris_ref {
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
                            if z >= z_chunk[lidx] || z < -1.0 { continue; }

                            let pc0 = w0 * tri.inv_w[0];
                            let pc1 = w1 * tri.inv_w[1];
                            let pc2 = w2 * tri.inv_w[2];
                            let inv_pc = 1.0 / (pc0 + pc1 + pc2).max(1e-8);
                            let (b0, b1, b2) = (pc0 * inv_pc, pc1 * inv_pc, pc2 * inv_pc);

                            let u = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * mat.uv_scale[0];
                            let v = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * mat.uv_scale[1];

                            let (rgb, alpha) = if let Some(ref vf) = mat.vfx {
                                sample_vfx_bilinear(vf, u, v)
                            } else {
                                let e_rgb = [
                                    mat.base_lin[0] + mat.em_lin[0] * mat.em_int * 2.0,
                                    mat.base_lin[1] + mat.em_lin[1] * mat.em_int * 2.0,
                                    mat.base_lin[2] + mat.em_lin[2] * mat.em_int * 2.0,
                                ];
                                (e_rgb, mat.opacity)
                            };
                            let a = clamp01(alpha * mat.opacity);
                            if a <= 0.004 || !rgb[0].is_finite() || !rgb[1].is_finite() || !rgb[2].is_finite() { continue; }
                            let rgb = [rgb[0].clamp(0.0, 20.0), rgb[1].clamp(0.0, 20.0), rgb[2].clamp(0.0, 20.0)];

                            if mat.blend == 2 {
                                // Additive HDR glow
                                hdr_chunk[lidx][0] += rgb[0] * a;
                                hdr_chunk[lidx][1] += rgb[1] * a;
                                hdr_chunk[lidx][2] += rgb[2] * a;
                                em_chunk[lidx][0] += rgb[0] * a * 0.85;
                                em_chunk[lidx][1] += rgb[1] * a * 0.85;
                                em_chunk[lidx][2] += rgb[2] * a * 0.85;
                            } else {
                                // Alpha-over translucent VFX
                                hdr_chunk[lidx][0] = lerp_f32(hdr_chunk[lidx][0], rgb[0], a);
                                hdr_chunk[lidx][1] = lerp_f32(hdr_chunk[lidx][1], rgb[1], a);
                                hdr_chunk[lidx][2] = lerp_f32(hdr_chunk[lidx][2], rgb[2], a);
                                em_chunk[lidx][0] += rgb[0] * a * 0.5;
                                em_chunk[lidx][1] += rgb[1] * a * 0.5;
                                em_chunk[lidx][2] += rgb[2] * a * 0.5;
                            }
                        }
                    }
                }

                // Pass 1D: AAA Stylized 3D Physics Particles (velocity streaks, 4-point star glints, wispy smoke & shards!)
                for &(sx, sy, sz, rad, dir_x, dir_y, rgb, alpha, additive, style, rot) in particles_ref {
                    let bound = if style == 0 { rad * 2.6 } else { rad * 1.45 };
                    let min_y = (sy - bound).floor().max(y_start as f32) as usize;
                    let max_y = (sy + bound).ceil().min((y_end - 1) as f32) as usize;
                    if min_y > max_y || (sy + bound) < y_start as f32 || (sy - bound) >= y_end as f32 { continue; }
                    let min_x = (sx - bound).floor().max(0.0) as usize;
                    let max_x = (sx + bound).ceil().min((w - 1) as f32) as usize;
                    let inv_r = 1.0 / rad.max(1.0);
                    let (sr, cr) = rot.sin_cos();
                    for py in min_y..=max_y {
                        let ly = py - y_start;
                        let dy = py as f32 + 0.5 - sy;
                        for px in min_x..=max_x {
                            let dx = px as f32 + 0.5 - sx;
                            let lidx = ly * w + px;
                            if sz >= z_chunk[lidx] { continue; }

                            let shape_v = match style {
                                0 => {
                                    // Velocity-aligned sharp diamond spark/ember streak (length 2.5x, narrow tapered tail!)
                                    let along = (dx * dir_x + dy * dir_y) * inv_r;
                                    let across = (-dx * dir_y + dy * dir_x) * inv_r;
                                    let len_t = (along / 2.4).abs();
                                    let wid_t = (across / (0.28 * (1.0 - len_t * 0.75).max(0.1))).abs();
                                    let d = len_t + wid_t;
                                    if d >= 1.0 { 0.0 } else { (1.0 - d).powf(1.5) }
                                }
                                1 => {
                                    // Crisp 4-point anime/RPG magic star glint + sharp diamond center
                                    let rx = (dx * cr - dy * sr) * inv_r;
                                    let ry = (dx * sr + dy * cr) * inv_r;
                                    let ax = rx.abs();
                                    let ay = ry.abs();
                                    let star_h = (1.0 - (ax * 0.72 + ay * 4.4)).max(0.0);
                                    let star_v = (1.0 - (ay * 0.72 + ax * 4.4)).max(0.0);
                                    let core = (1.0 - (ax + ay) * 2.1).max(0.0);
                                    clamp01(star_h.max(star_v).powf(1.35) + core * 0.9)
                                }
                                2 => {
                                    // Organic multi-lobe wispy smoke cloud (non-circular!)
                                    let rx = (dx * cr - dy * sr) * inv_r;
                                    let ry = (dx * sr + dy * cr) * inv_r;
                                    let r = rx.hypot(ry);
                                    if r >= 1.35 { 0.0 } else {
                                        let ang = ry.atan2(rx);
                                        let lobe = 0.82 + 0.24 * (ang * 3.0 + rot).sin() + 0.14 * (ang * 5.0 - rot * 1.3).cos();
                                        let wisp = (1.0 - (r / lobe)).max(0.0);
                                        wisp * wisp * 0.65
                                    }
                                }
                                _ => {
                                    // Faceted diamond crystal shard
                                    let rx = (dx * cr - dy * sr) * inv_r;
                                    let ry = (dx * sr + dy * cr) * inv_r;
                                    let d = rx.abs() * 1.15 + ry.abs() * 0.85;
                                    if d >= 1.0 { 0.0 } else { (1.0 - d).powf(1.2) }
                                }
                            };
                            if shape_v <= 0.004 { continue; }
                            let a = clamp01(alpha * shape_v);
                            let hot = if additive && shape_v > 0.62 { (shape_v - 0.62) * 1.6 } else { 0.0 };
                            if additive {
                                hdr_chunk[lidx][0] += (rgb[0] + hot) * a;
                                hdr_chunk[lidx][1] += (rgb[1] + hot) * a;
                                hdr_chunk[lidx][2] += (rgb[2] + hot * 0.9) * a;
                                em_chunk[lidx][0] += rgb[0] * a * 0.75;
                                em_chunk[lidx][1] += rgb[1] * a * 0.75;
                                em_chunk[lidx][2] += rgb[2] * a * 0.75;
                            } else {
                                hdr_chunk[lidx][0] = lerp_f32(hdr_chunk[lidx][0], rgb[0], a);
                                hdr_chunk[lidx][1] = lerp_f32(hdr_chunk[lidx][1], rgb[1], a);
                                hdr_chunk[lidx][2] = lerp_f32(hdr_chunk[lidx][2], rgb[2], a);
                            }
                        }
                    }
                }
            });
        }
    });

    (hdr, em_buf, depth, flags)
}

fn apply_ssao(hdr: &mut [[f32; 3]], depth: &[f32], flags: &[u8], w: usize, h: usize) {
    let aw = (w / 2).max(32);
    let ah = (h / 2).max(32);
    let offsets: [(i32, i32); 8] = [
        (2, 0), (-2, 0), (0, 2), (0, -2),
        (4, 3), (-4, 3), (4, -3), (-4, -3),
    ];
    let radius_scale = (aw as f32 / 360.0).max(0.8);
    let mut ao = vec![1.0f32; aw * ah];
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_per_band = (ah + threads - 1) / threads;

    thread::scope(|scope| {
        let mut y0 = 0usize;
        for chunk in ao.chunks_mut(rows_per_band * aw) {
            let start_y = y0;
            let band_h = chunk.len() / aw;
            y0 += band_h;
            scope.spawn(move || {
                for ly in 0..band_h {
                    let ay = start_y + ly;
                    let fy = (ay * h / ah).min(h - 1);
                    for ax in 0..aw {
                        let fx = (ax * w / aw).min(w - 1);
                        let zc = depth[fy * w + fx];
                        if !zc.is_finite() { continue; }
                        let mut occ = 0.0f32;
                        for &(ox, oy) in &offsets {
                            let sx = (fx as i32 + (ox as f32 * 2.0 * radius_scale) as i32).clamp(0, w as i32 - 1) as usize;
                            let sy = (fy as i32 + (oy as f32 * 2.0 * radius_scale) as i32).clamp(0, h as i32 - 1) as usize;
                            let zs = depth[sy * w + sx];
                            if zs.is_finite() {
                                let diff = zc - zs;
                                if diff > 0.0003 && diff < 0.028 {
                                    occ += 1.0 - (diff / 0.028);
                                }
                            }
                        }
                        chunk[ly * aw + ax] = (1.0 - (occ / 8.0) * 0.68).clamp(0.35, 1.0);
                    }
                }
            });
        }
    });

    for y in 0..h {
        let ay = (y * ah / h).min(ah - 1);
        for x in 0..w {
            let i = y * w + x;
            if (flags[i] & 1) != 0 { continue; }
            let ax = (x * aw / w).min(aw - 1);
            let a = ao[ay * aw + ax];
            hdr[i][0] *= a; hdr[i][1] *= a; hdr[i][2] *= a;
        }
    }
}

// Soft 2D UI drop-shadow for `env icon` (pure white studio card with crisp silhouette shadow!)
fn apply_icon_drop_shadow(hdr: &mut [[f32; 3]], flags: &[u8], w: usize, h: usize) {
    let bw = (w / 4).max(32);
    let bh = (h / 4).max(32);
    let mut mask = vec![0.0f32; bw * bh];
    for by in 0..bh {
        let sy0 = by * h / bh;
        let sy1 = ((by + 1) * h / bh).min(h).max(sy0 + 1);
        for bx in 0..bw {
            let sx0 = bx * w / bw;
            let sx1 = ((bx + 1) * w / bw).min(w).max(sx0 + 1);
            let mut acc = 0.0f32;
            let mut n = 0.0f32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    if (flags[sy * w + sx] & 2) != 0 { acc += 1.0; }
                    n += 1.0;
                }
            }
            mask[by * bw + bx] = if n > 0.0 { acc / n } else { 0.0 };
        }
    }
    let mut tmp = vec![0.0f32; bw * bh];
    let weights = [0.10f32, 0.22, 0.36, 0.22, 0.10];
    for _ in 0..3 {
        for y in 0..bh {
            for x in 0..bw {
                let mut a = 0.0f32;
                for (k, &wt) in weights.iter().enumerate() {
                    let sx = (x as i32 + k as i32 - 2).clamp(0, bw as i32 - 1) as usize;
                    a += mask[y * bw + sx] * wt;
                }
                tmp[y * bw + x] = a;
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let mut a = 0.0f32;
                for (k, &wt) in weights.iter().enumerate() {
                    let sy = (y as i32 + k as i32 - 2).clamp(0, bh as i32 - 1) as usize;
                    a += tmp[sy * bw + x] * wt;
                }
                mask[y * bw + x] = a;
            }
        }
    }
    let off_x = (bw as f32 * 0.022).max(1.5);
    let off_y = (bh as f32 * 0.032).max(2.0);
    for y in 0..h {
        let fy = ((y as f32 / h as f32) * (bh - 1) as f32 - off_y).clamp(0.0, (bh - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(bh - 1);
        let ty = fy - y0 as f32;
        for x in 0..w {
            let idx = y * w + x;
            if (flags[idx] & 2) != 0 { continue; }
            let fx = ((x as f32 / w as f32) * (bw - 1) as f32 - off_x).clamp(0.0, (bw - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(bw - 1);
            let tx = fx - x0 as f32;
            let s = lerp_f32(
                lerp_f32(mask[y0 * bw + x0], mask[y0 * bw + x1], tx),
                lerp_f32(mask[y1 * bw + x0], mask[y1 * bw + x1], tx),
                ty,
            );
            let shade = (1.0 - s * 0.24).clamp(0.72, 1.0);
            hdr[idx] = [shade, shade, (shade + s * 0.015).min(1.0)];
        }
    }
}

// Dedicated Emissive-Only Bloom (skips cleanly if zero emissive pixels!)
fn apply_emissive_bloom(hdr: &mut [[f32; 3]], em_buf: &[[f32; 3]], w: usize, h: usize) {
    if !em_buf.iter().any(|p| p[0] > 0.002 || p[1] > 0.002 || p[2] > 0.002) {
        return;
    }
    let bw = (w / 4).max(16);
    let bh = (h / 4).max(16);
    let mut bright = vec![[0.0f32; 3]; bw * bh];

    for by in 0..bh {
        let sy0 = by * h / bh;
        let sy1 = ((by + 1) * h / bh).min(h).max(sy0 + 1);
        for bx in 0..bw {
            let sx0 = bx * w / bw;
            let sx1 = ((bx + 1) * w / bw).min(w).max(sx0 + 1);
            let mut acc = [0.0f32; 3];
            let mut n = 0.0f32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let p = em_buf[sy * w + sx];
                    acc[0] += p[0]; acc[1] += p[1]; acc[2] += p[2];
                    n += 1.0;
                }
            }
            if n > 0.0 {
                bright[by * bw + bx] = [acc[0] / n, acc[1] / n, acc[2] / n];
            }
        }
    }

    let mut tmp = vec![[0.0f32; 3]; bw * bh];
    let weights = [0.10f32, 0.22, 0.36, 0.22, 0.10];
    for _ in 0..3 {
        for y in 0..bh {
            for x in 0..bw {
                let mut acc = [0.0f32; 3];
                for (k, &wt) in weights.iter().enumerate() {
                    let sx = (x as i32 + k as i32 - 2).clamp(0, bw as i32 - 1) as usize;
                    let c = bright[y * bw + sx];
                    acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                }
                tmp[y * bw + x] = acc;
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let mut acc = [0.0f32; 3];
                for (k, &wt) in weights.iter().enumerate() {
                    let sy = (y as i32 + k as i32 - 2).clamp(0, bh as i32 - 1) as usize;
                    let c = tmp[sy * bw + x];
                    acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                }
                bright[y * bw + x] = acc;
            }
        }
    }

    for y in 0..h {
        let fy = (y as f32 / h as f32) * (bh - 1) as f32;
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(bh - 1);
        let ty = fy - y0 as f32;
        for x in 0..w {
            let fx = (x as f32 / w as f32) * (bw - 1) as f32;
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(bw - 1);
            let tx = fx - x0 as f32;
            let c00 = bright[y0 * bw + x0];
            let c10 = bright[y0 * bw + x1];
            let c01 = bright[y1 * bw + x0];
            let c11 = bright[y1 * bw + x1];
            let p = &mut hdr[y * w + x];
            for c in 0..3 {
                let bval = lerp_f32(lerp_f32(c00[c], c10[c], tx), lerp_f32(c01[c], c11[c], tx), ty);
                p[c] += bval * 0.95;
            }
        }
    }
}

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
    let out_w = width.clamp(64, 3840) as usize;
    let out_h = height.clamp(64, 2160) as usize;
    let scale = if ssaa && out_w <= 1600 { 2 } else { 1 };
    let rw = out_w * scale;
    let rh = out_h * scale;

    let env_name = engine.state.env.as_str();
    let is_white_env = env_name == "white" || env_name == "icon";
    let (mut hdr, em_buf, depth, flags) = render_hdr_internal(engine, rw, rh, eye, target, fov, min_tex_res, shadow_res);
    apply_ssao(&mut hdr, &depth, &flags, rw, rh);
    apply_emissive_bloom(&mut hdr, &em_buf, rw, rh);
    if env_name == "icon" {
        apply_icon_drop_shadow(&mut hdr, &flags, rw, rh);
    }

    let mut fb = vec![0u8; out_w * out_h * 4];
    for y in 0..out_h {
        let ny = (y as f32 / out_h as f32) * 2.0 - 1.0;
        for x in 0..out_w {
            let nx = (x as f32 / out_w as f32) * 2.0 - 1.0;
            let vig = if is_white_env { 1.0 } else { 1.0 - (nx * nx + ny * ny) * 0.06 };
            let mut avg = [0.0f32; 3];
            let mut direct_cnt = 0usize;
            for sy in 0..scale {
                for sx in 0..scale {
                    let sidx = (y * scale + sy) * rw + (x * scale + sx);
                    let p = hdr[sidx];
                    let fl = flags[sidx];
                    if (fl & 1) != 0 || (is_white_env && (fl & 2) == 0) {
                        direct_cnt += 1;
                    }
                    avg[0] += p[0]; avg[1] += p[1]; avg[2] += p[2];
                }
            }
            let total_s = (scale * scale) as f32;
            let p4 = (y * out_w + x) * 4;
            if direct_cnt * 2 >= scale * scale {
                let inv = 1.0 / total_s;
                fb[p4] = lin_to_srgb_u8(avg[0] * inv);
                fb[p4 + 1] = lin_to_srgb_u8(avg[1] * inv);
                fb[p4 + 2] = lin_to_srgb_u8(avg[2] * inv);
            } else {
                let inv = vig / total_s;
                fb[p4] = lin_to_srgb_u8(aces_tonemap(avg[0] * inv * 1.08));
                fb[p4 + 1] = lin_to_srgb_u8(aces_tonemap(avg[1] * inv * 1.08));
                fb[p4 + 2] = lin_to_srgb_u8(aces_tonemap(avg[2] * inv * 1.08));
            }
            fb[p4 + 3] = 255;
        }
    }
    fb
}

#[allow(dead_code)]
pub fn render_png(engine: &SceneEngine, width: u32, height: u32) -> Vec<u8> {
    render_png_ex(engine, width, height, 512, 768)
}

pub fn render_png_ex(engine: &SceneEngine, width: u32, height: u32, min_tex_res: u32, shadow_res: usize) -> Vec<u8> {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
    let rgba = render_rgba_with_cam_ex(
        engine, w, h,
        Vec3::from_arr(engine.state.camera.pos),
        Vec3::from_arr(engine.state.camera.target),
        engine.state.camera.fov,
        true,
        min_tex_res,
        shadow_res,
    );
    encode_png(w, h, &rgba)
}

// Auto-Framed 4-View AI Contact Sheet (computes exact bounding sphere -> ZERO clipped edges!)
pub fn render_sheet_png(engine: &SceneEngine, total_size: u32) -> Vec<u8> {
    let half = (total_size / 2).clamp(128, 512);
    let fov = engine.state.camera.fov.clamp(35.0, 50.0);

    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let built = engine.build_all_meshes();
    for (_, m, wm) in &built {
        for &p in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            bmin = bmin.min(wp);
            bmax = bmax.max(wp);
        }
    }
    let (tgt, radius) = if built.is_empty() {
        (Vec3::from_arr(engine.state.camera.target), 2.0)
    } else {
        ((bmin + bmax) * 0.5, ((bmax - bmin).len() * 0.5).max(0.8))
    };

    // Exact distance so full bounding sphere fits comfortably with ~20% margin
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
        let tile = render_rgba_with_cam(engine, half, half, eye, tgt, fov, true);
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
