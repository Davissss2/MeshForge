// External Image Texture Loader (`tex=img:path.png[,n=norm.png,r=rough.png,m=metal.png,e=em.png,b=0.5,filter=nearest]`)
// Uses MeshForge's pure-Rust PNG decoder (0 extra deps) + bilateral multi-scale normal, de-lighting,
// seamless auto-tiling, linear-space mesh AO, and per-pixel metalness derivation.

use std::fs;

use super::img_decode::decode_image_rgba;
use super::pbr_ops::{
    apply_linear_ao_and_curvature, bilateral_luma_height, box_blur_f32, delight_albedo_rgba,
    height_to_normal_multiscale, linear_to_srgb_u8, make_seamless_rgba, metallic_from_albedo,
    resample_normal_bilinear, resample_rgba_bilinear, srgb_u8_to_linear,
};
use super::{TextureMaps, TextureRecipe};

fn load_png_file(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let cleaned = path.trim().trim_matches('"').trim_matches('\'');
    let bytes = fs::read(cleaned).ok()?;
    decode_image_rgba(&bytes)
}

fn resample_rgba_nn(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
    for y in 0..dh {
        let sy = ((y as u64 * sh as u64) / dh as u64).min(sh as u64 - 1) as usize;
        for x in 0..dw {
            let sx = ((x as u64 * sw as u64) / dw as u64).min(sw as u64 - 1) as usize;
            let si = (sy * sw as usize + sx) * 4;
            let di = (y as usize * dw as usize + x as usize) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    out
}

fn roughness_from_albedo(albedo: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; albedo.len() / 4];
    for (i, src) in albedo.chunks_exact(4).enumerate() {
        let lum = src[0] as f32 * 0.299 + src[1] as f32 * 0.587 + src[2] as f32 * 0.114;
        // Darker crevices -> slightly rougher, brighter areas -> slightly smoother
        out[i] = (205.0 - lum * 0.42).clamp(45.0, 240.0) as u8;
    }
    out
}

pub(super) fn load_external_image_maps(recipe: &TextureRecipe) -> TextureMaps {
    let mut albedo_path = String::new();
    let mut normal_path: Option<String> = None;
    let mut rough_path: Option<String> = None;
    let mut metal_path: Option<String> = None;
    let mut emissive_path: Option<String> = None;

    for (idx, part) in recipe.data.split(',').filter(|s| !s.trim().is_empty()).enumerate() {
        if let Some((k, v)) = part.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "a" | "albedo" | "path" | "file" => albedo_path = v.trim().to_string(),
                "n" | "norm" | "normal" => normal_path = Some(v.trim().to_string()),
                "r" | "rough" | "roughness" => rough_path = Some(v.trim().to_string()),
                "m" | "met" | "metal" | "metallic" | "metalness" => metal_path = Some(v.trim().to_string()),
                "e" | "em" | "emissive" => emissive_path = Some(v.trim().to_string()),
                _ => {}
            }
        } else if idx == 0 {
            albedo_path = part.trim().to_string();
        }
    }

    let (w, h, albedo) = match load_png_file(&albedo_path) {
        Some(img) => img,
        None => {
            let sz = 64u32;
            let mut fb = vec![0u8; (sz * sz * 4) as usize];
            for y in 0..sz {
                for x in 0..sz {
                    let odd = ((x / 8) ^ (y / 8)) & 1 == 1;
                    let i = ((y * sz + x) * 4) as usize;
                    fb[i] = if odd { 220 } else { 36 };
                    fb[i + 1] = if odd { 40 } else { 36 };
                    fb[i + 2] = if odd { 190 } else { 44 };
                    fb[i + 3] = 255;
                }
            }
            (sz, sz, fb)
        }
    };

    let normal = normal_path
        .as_deref()
        .and_then(load_png_file)
        .map(|(nw, nh, buf)| {
            if recipe.nearest {
                resample_rgba_nn(&buf, nw, nh, w, h)
            } else {
                resample_normal_bilinear(&buf, nw, nh, w, h, true)
            }
        })
        .unwrap_or_else(|| {
            let height = bilateral_luma_height(&albedo, w as usize, h as usize);
            height_to_normal_multiscale(&height, w as usize, h as usize, recipe.bump, true)
        });

    let roughness = rough_path
        .as_deref()
        .and_then(load_png_file)
        .map(|(rw, rh, buf)| {
            let resampled = if recipe.nearest {
                resample_rgba_nn(&buf, rw, rh, w, h)
            } else {
                resample_rgba_bilinear(&buf, rw, rh, w, h, true)
            };
            resampled.chunks_exact(4).map(|c| c[0]).collect()
        })
        .unwrap_or_else(|| roughness_from_albedo(&albedo));

    let metallic = metal_path.as_deref().and_then(load_png_file).map(|(mw, mh, buf)| {
        let resampled = if recipe.nearest {
            resample_rgba_nn(&buf, mw, mh, w, h)
        } else {
            resample_rgba_bilinear(&buf, mw, mh, w, h, true)
        };
        resampled.chunks_exact(4).map(|c| c[0]).collect()
    });

    let emissive = emissive_path.as_deref().and_then(load_png_file).map(|(ew, eh, buf)| {
        if recipe.nearest {
            resample_rgba_nn(&buf, ew, eh, w, h)
        } else {
            resample_rgba_bilinear(&buf, ew, eh, w, h, true)
        }
    });

    TextureMaps {
        uid: super::next_texture_uid(),
        width: w,
        height: h,
        albedo,
        roughness,
        normal,
        emissive,
        metallic,
        nearest: recipe.nearest,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PbrFromAlbedoOptions {
    pub bump: f32,
    pub rough_min: f32,
    pub rough_max: f32,
    pub delight: f32,        // 0..1 directional lighting removal strength (default 0.55)
    pub seamless: bool,      // auto-make tileable before deriving normal/roughness
    pub base_metallic: f32,  // >0.01 generates per-pixel MetalnessMap PNG
    pub stylized: bool,      // soft matte-warm stylized PBR mode (low normal relief, high matte roughness, softened micro-contrast)
    pub micro_contrast: f32, // 0..1.5 micro-contrast detail scale in roughness/albedo (default 1.0; stylized 0.32)
}

impl Default for PbrFromAlbedoOptions {
    fn default() -> Self {
        Self {
            bump: 0.75,
            rough_min: 0.25,
            rough_max: 0.88,
            delight: 0.55,
            seamless: false,
            base_metallic: 0.0,
            stylized: false,
            micro_contrast: 1.0,
        }
    }
}

impl PbrFromAlbedoOptions {
    /// Matte-warm stylized PBR preset for cartoon grass, cobble, roofs, and cozy village surfaces.
    #[allow(dead_code)]
    pub fn stylized_defaults() -> Self {
        Self {
            bump: 0.35,
            rough_min: 0.74,
            rough_max: 0.92,
            delight: 0.62,
            seamless: false,
            base_metallic: 0.0,
            stylized: true,
            micro_contrast: 0.32,
        }
    }
}

/// Auto-PBR generator from 1 albedo PNG (`pbr_from_albedo`):
/// De-lights directional shading, optionally makes seamless, derives bilateral multi-scale NormalMap,
/// micro-contrast RoughnessMap, optional MetalnessMap, and linear-space baked 3D mesh AO + curvature.
#[allow(dead_code)]
#[allow(dead_code)]
pub fn generate_pbr_from_albedo_png(
    albedo_path: &str,
    out_prefix: &str,
    bump: f32,
    rough_min: f32,
    rough_max: f32,
    mesh_for_ao: Option<&crate::mesh::Mesh>,
) -> Result<serde_json::Value, String> {
    generate_pbr_from_albedo_ex(
        albedo_path,
        out_prefix,
        &PbrFromAlbedoOptions {
            bump,
            rough_min,
            rough_max,
            ..Default::default()
        },
        mesh_for_ao,
    )
}

pub fn generate_pbr_from_albedo_ex(
    albedo_path: &str,
    out_prefix: &str,
    opts: &PbrFromAlbedoOptions,
    mesh_for_ao: Option<&crate::mesh::Mesh>,
) -> Result<serde_json::Value, String> {
    let (w, h, mut albedo) = load_png_file(albedo_path)
        .ok_or_else(|| format!("Failed decoding PNG albedo: {}", albedo_path))?;
    let (wu, hu) = (w as usize, h as usize);

    if opts.delight > 0.01 {
        albedo = delight_albedo_rgba(&albedo, wu, hu, opts.delight);
    }
    if opts.seamless {
        albedo = make_seamless_rgba(&albedo, wu, hu);
    }

    // Edge-aware bilateral luma height -> multi-scale Scharr NormalMap (zero painted-color bump noise!)
    let raw_height = bilateral_luma_height(&albedo, wu, hu);
    let micro_c = opts.micro_contrast.clamp(0.0, 1.5);
    let height = if opts.stylized && wu >= 16 && hu >= 16 {
        // Soften high-frequency pixel/brush jitter so stylized grass, cobble & roofs never sparkle or look plastic
        let r1 = (wu.min(hu) / 192).clamp(2, 5);
        let r2 = (wu.min(hu) / 112).clamp(3, 8);
        let h_s1 = box_blur_f32(&raw_height, wu, hu, r1, true);
        let h_s2 = box_blur_f32(&h_s1, wu, hu, r2, true);
        let mut h_out = vec![0.5f32; wu * hu];
        for i in 0..h_out.len() {
            h_out[i] = raw_height[i] * 0.22 + h_s1[i] * 0.48 + h_s2[i] * 0.30;
        }
        // Gently damp harsh high-frequency luminance tiling jitter in stylized albedo while keeping hues vibrant
        let smooth_amt = (1.0 - micro_c).clamp(0.0, 0.75) * 0.48;
        if smooth_amt > 0.01 {
            let mut lin_lum = vec![0.0f32; wu * hu];
            for i in 0..(wu * hu) {
                let p4 = i * 4;
                lin_lum[i] = 0.2126 * srgb_u8_to_linear(albedo[p4])
                    + 0.7152 * srgb_u8_to_linear(albedo[p4 + 1])
                    + 0.0722 * srgb_u8_to_linear(albedo[p4 + 2]);
            }
            let lum_blur = box_blur_f32(&lin_lum, wu, hu, (wu.min(hu) / 256).clamp(1, 3), true);
            for i in 0..(wu * hu) {
                let l_cur = lin_lum[i].max(1e-4);
                let l_tgt = l_cur + (lum_blur[i] - l_cur) * smooth_amt;
                let gain = (l_tgt / l_cur).clamp(0.84, 1.18);
                let p4 = i * 4;
                albedo[p4] = linear_to_srgb_u8(srgb_u8_to_linear(albedo[p4]) * gain);
                albedo[p4 + 1] = linear_to_srgb_u8(srgb_u8_to_linear(albedo[p4 + 1]) * gain);
                albedo[p4 + 2] = linear_to_srgb_u8(srgb_u8_to_linear(albedo[p4 + 2]) * gain);
            }
        }
        h_out
    } else {
        raw_height
    };
    let normal = height_to_normal_multiscale(&height, wu, hu, opts.bump, true);

    // Roughness from local luminance + micro-contrast variance (smoothed & matte-warm in stylized mode)
    let rmin = opts.rough_min.clamp(0.05, 0.98);
    let rmax = opts.rough_max.clamp(rmin + 0.02, 1.0);
    let mut rough_f = vec![0.5f32; wu * hu];
    let mut cavity_ao = vec![0u8; wu * hu * 4];
    for y in 0..hu {
        let ym = if y == 0 { hu - 1 } else { y - 1 };
        let yp = if y + 1 == hu { 0 } else { y + 1 };
        for x in 0..wu {
            let xm = if x == 0 { wu - 1 } else { x - 1 };
            let xp = if x + 1 == wu { 0 } else { x + 1 };
            let lc = height[y * wu + x];
            let lavg = 0.25 * (height[y * wu + xm] + height[y * wu + xp] + height[ym * wu + x] + height[yp * wu + x]);
            let detail = (lc - lavg).abs() * 2.5 * micro_c;
            rough_f[y * wu + x] = (rmax - lc * (rmax - rmin) + detail * 0.20).clamp(rmin, rmax);

            let cav = if opts.stylized {
                (0.88 + (lc - lavg + 0.08) * 0.72 * micro_c.max(0.35)).clamp(0.76, 1.0)
            } else {
                (0.76 + (lc - lavg + 0.12) * 1.35).clamp(0.38, 1.0)
            };
            let av = (cav * 255.0).round() as u8;
            let p = (y * wu + x) * 4;
            cavity_ao[p] = av;
            cavity_ao[p + 1] = av;
            cavity_ao[p + 2] = av;
            cavity_ao[p + 3] = 255;
        }
    }
    if opts.stylized && wu >= 16 && hu >= 16 {
        rough_f = box_blur_f32(&rough_f, wu, hu, (wu.min(hu) / 256).clamp(1, 3), true);
    }
    let mut roughness = vec![0u8; wu * hu * 4];
    for i in 0..(wu * hu) {
        let rv = (rough_f[i].clamp(rmin, rmax) * 255.0).round() as u8;
        let p = i * 4;
        roughness[p] = rv;
        roughness[p + 1] = rv;
        roughness[p + 2] = rv;
        roughness[p + 3] = 255;
    }

    let mut metalness = metallic_from_albedo(&albedo, wu, hu, opts.base_metallic);

    // Optional UV-space 3D mesh AO + Curvature bake composited in linear light (Jimenez multi-bounce AO!)
    let mut baked_mesh_ao = false;
    if let Some(mesh) = mesh_for_ao {
        if !mesh.positions.is_empty() && !mesh.uvs.is_empty() {
            let ao_res = w.min(h).clamp(128, 1024);
            let raw_ao = crate::mesh::bake_mesh_ao_rgba(mesh, ao_res);
            let mesh_ao = resample_rgba_bilinear(&raw_ao, ao_res, ao_res, w, h, false);
            let raw_curv = crate::mesh::bake_curvature_rgba(mesh, ao_res);
            let mesh_curv = resample_rgba_bilinear(&raw_curv, ao_res, ao_res, w, h, false);
            for i in (0..cavity_ao.len()).step_by(4) {
                let comb = ((cavity_ao[i] as f32 / 255.0) * (mesh_ao[i] as f32 / 255.0)).clamp(0.15, 1.0);
                let cv = (comb * 255.0).round() as u8;
                cavity_ao[i] = cv;
                cavity_ao[i + 1] = cv;
                cavity_ao[i + 2] = cv;
            }
            apply_linear_ao_and_curvature(
                &mut albedo,
                &mut roughness,
                &mut metalness,
                Some(&mesh_ao),
                Some(&mesh_curv),
                None,
                0.28,
                None,
                0.30,
                0.78,
            );
            baked_mesh_ao = true;
        }
    }

    let p_col = format!("{}_Color.png", out_prefix);
    let p_nrm = format!("{}_Normal.png", out_prefix);
    let p_rgh = format!("{}_Roughness.png", out_prefix);
    let p_ao = format!("{}_AO.png", out_prefix);
    let p_met = if opts.base_metallic > 0.01 {
        Some(format!("{}_Metalness.png", out_prefix))
    } else {
        None
    };
    if let Some(par) = std::path::Path::new(&p_col).parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(par);
    }
    fs::write(&p_col, super::encode_png(w, h, &albedo)).map_err(|e| e.to_string())?;
    fs::write(&p_nrm, super::encode_png(w, h, &normal)).map_err(|e| e.to_string())?;
    fs::write(&p_rgh, super::encode_png(w, h, &roughness)).map_err(|e| e.to_string())?;
    fs::write(&p_ao, super::encode_png(w, h, &cavity_ao)).map_err(|e| e.to_string())?;
    if let Some(ref pm) = p_met {
        fs::write(pm, super::encode_png(w, h, &metalness)).map_err(|e| e.to_string())?;
    }

    Ok(serde_json::json!({
        "width": w,
        "height": h,
        "color": p_col,
        "normal": p_nrm,
        "roughness": p_rgh,
        "ao": p_ao,
        "metalness": p_met,
        "stylized": opts.stylized,
        "normal_strength": opts.bump,
        "roughness_range": [rmin, rmax],
        "micro_contrast": micro_c,
        "delight": opts.delight,
        "seamless": opts.seamless,
        "baked_mesh_ao": baked_mesh_ao,
    }))
}
