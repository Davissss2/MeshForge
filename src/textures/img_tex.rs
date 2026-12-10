// External Image Texture Loader (`tex=img:path.png[,n=norm.png,r=rough.png,e=em.png,b=0.5,filter=nearest]`)
// Uses MeshForge's pure-Rust PNG decoder (0 extra deps) + auto-derives Sobel normal & roughness when omitted.

use std::fs;

use crate::ui_maker::decode_png_rgba;
use super::{TextureMaps, TextureRecipe};

fn load_png_file(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = fs::read(path.trim()).ok()?;
    decode_png_rgba(&bytes)
}

fn resample_rgba_nn(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == dw && sh == dh { return src.to_vec(); }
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

fn sobel_normal_from_albedo(albedo: &[u8], w: u32, h: u32, bump: f32) -> Vec<u8> {
    let (wu, hu) = (w as usize, h as usize);
    let mut normal = vec![0u8; wu * hu * 4];
    let strength = bump.clamp(0.0, 2.0) * 1.8;
    if strength <= 1e-4 {
        for px in normal.chunks_exact_mut(4) {
            px[0] = 128; px[1] = 128; px[2] = 255; px[3] = 255;
        }
        return normal;
    }
    let luma = |x: usize, y: usize| -> f32 {
        let i = (y * wu + x) * 4;
        (albedo[i] as f32 * 0.299 + albedo[i + 1] as f32 * 0.587 + albedo[i + 2] as f32 * 0.114) * (1.0 / 255.0)
    };
    for y in 0..hu {
        let ym = if y == 0 { hu - 1 } else { y - 1 };
        let yp = if y + 1 == hu { 0 } else { y + 1 };
        for x in 0..wu {
            let xm = if x == 0 { wu - 1 } else { x - 1 };
            let xp = if x + 1 == wu { 0 } else { x + 1 };
            let tl = luma(xm, ym); let tc = luma(x, ym); let tr = luma(xp, ym);
            let ml = luma(xm, y);  let mr = luma(xp, y);
            let bl = luma(xm, yp); let bc = luma(x, yp); let br = luma(xp, yp);
            let dx = (tr + 2.0 * mr + br - (tl + 2.0 * ml + bl)) * strength;
            let dy = (bl + 2.0 * bc + br - (tl + 2.0 * tc + tr)) * strength;
            let inv = 1.0 / (dx * dx + dy * dy + 1.0).sqrt();
            let i = (y * wu + x) * 4;
            normal[i] = ((-dx * inv * 0.5 + 0.5) * 255.0).round() as u8;
            normal[i + 1] = ((-dy * inv * 0.5 + 0.5) * 255.0).round() as u8;
            normal[i + 2] = ((inv * 0.5 + 0.5) * 255.0).round() as u8;
            normal[i + 3] = 255;
        }
    }
    normal
}

fn roughness_from_albedo(albedo: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; albedo.len()];
    for (src, dst) in albedo.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let lum = src[0] as f32 * 0.299 + src[1] as f32 * 0.587 + src[2] as f32 * 0.114;
        // Darker crevices -> slightly rougher, brighter areas -> slightly smoother
        let r = (205.0 - lum * 0.42).clamp(45.0, 240.0) as u8;
        dst[0] = r; dst[1] = r; dst[2] = r; dst[3] = 255;
    }
    out
}

pub(super) fn load_external_image_maps(recipe: &TextureRecipe) -> TextureMaps {
    let mut albedo_path = String::new();
    let mut normal_path: Option<String> = None;
    let mut rough_path: Option<String> = None;
    let mut emissive_path: Option<String> = None;

    for (idx, part) in recipe.data.split(',').filter(|s| !s.trim().is_empty()).enumerate() {
        if let Some((k, v)) = part.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "a" | "albedo" | "path" | "file" => albedo_path = v.trim().to_string(),
                "n" | "norm" | "normal" => normal_path = Some(v.trim().to_string()),
                "r" | "rough" | "roughness" => rough_path = Some(v.trim().to_string()),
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
            // Visible magenta/dark fallback checker if file is missing or unreadable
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
        .map(|(nw, nh, buf)| resample_rgba_nn(&buf, nw, nh, w, h))
        .unwrap_or_else(|| sobel_normal_from_albedo(&albedo, w, h, recipe.bump));

    let roughness = rough_path
        .as_deref()
        .and_then(load_png_file)
        .map(|(rw, rh, buf)| resample_rgba_nn(&buf, rw, rh, w, h))
        .unwrap_or_else(|| roughness_from_albedo(&albedo));

    let emissive = emissive_path
        .as_deref()
        .and_then(load_png_file)
        .map(|(ew, eh, buf)| resample_rgba_nn(&buf, ew, eh, w, h));

    TextureMaps {
        width: w,
        height: h,
        albedo,
        roughness,
        normal,
        emissive,
        nearest: recipe.nearest,
    }
}
