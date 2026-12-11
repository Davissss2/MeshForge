// Procedural High-Resolution Anti-Aliased Anime Face & Glowing Eye Texture Generator
// Clean-room MIT (0 external deps): analytical SDF curves, iris gradients, specular catchlights,
// authentic Sukuna facial markings, and controlled per-pixel HDR emissive maps.

use crate::math::lerp_f32;
use super::noise::hex_to_rgb;
use super::TextureMaps;

#[inline]
fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = clamp01((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6));
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    ((dx * dx + dy * dy).sqrt(), h)
}

#[inline]
fn dist_quad_bezier(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> (f32, f32) {
    let mut best_d = f32::MAX;
    let mut best_t = 0.0f32;
    const STEPS: usize = 12;
    let mut ax = p0.0;
    let mut ay = p0.1;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let it = 1.0 - t;
        let bx = it * it * p0.0 + 2.0 * it * t * p1.0 + t * t * p2.0;
        let by = it * it * p0.1 + 2.0 * it * t * p1.1 + t * t * p2.1;
        let (d, h) = dist_seg(px, py, ax, ay, bx, by);
        if d < best_d {
            best_d = d;
            best_t = ((i - 1) as f32 + h) / STEPS as f32;
        }
        ax = bx;
        ay = by;
    }
    (best_d, best_t)
}

#[inline]
fn blend_rgb(dst: &mut [f32; 3], src: [f32; 3], a: f32) {
    let k = clamp01(a);
    dst[0] = lerp_f32(dst[0], src[0], k);
    dst[1] = lerp_f32(dst[1], src[1], k);
    dst[2] = lerp_f32(dst[2], src[2], k);
}

#[inline]
fn rgb_u8_f(c: [u8; 3]) -> [f32; 3] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
}

/// Evaluate one sharp fierce scowling anime eye in normalized eye-local space:
/// `ex in [-1..1]` (`+1` inner corner toward nose, `-1` outer corner), `ey in [-1..1]` (`+1` downward).
fn shade_anime_eye(
    ex: f32,
    ey: f32,
    px_size: f32,
    iris_col: [f32; 3],
    gaze_x: f32,
    gaze_y: f32,
    glow_eye: bool,
    col: &mut [f32; 3],
    em: &mut [f32; 3],
) {
    // Fierce narrow scowling upper lid: sharp inner dip toward nose (+ex), raised arched outer corner (-ex)
    let u_arch = if glow_eye {
        -0.28 + 0.08 * ex + 0.24 * ex * ex
    } else {
        -0.30 + 0.24 * ex + 0.20 * ex * ex
    };
    let l_arch = if glow_eye {
        0.28 + 0.04 * ex - 0.16 * ex * ex
    } else {
        0.30 + 0.08 * ex - 0.14 * ex * ex
    };

    let inside_x = smoothstep(-1.04, -0.78, ex) * smoothstep(1.04, 0.78, ex);
    let aa = (px_size * 2.0).max(0.016);

    let in_upper = smoothstep(u_arch - aa, u_arch + aa, ey);
    let in_lower = smoothstep(l_arch + aa, l_arch - aa, ey);
    let sclera_m = inside_x * in_upper * in_lower;

    if sclera_m > 0.002 {
        let top_sh = smoothstep(u_arch, u_arch + 0.34, ey);
        let sclera = if glow_eye {
            // Muted cool shadowed sclera for haunting giant eye (ZERO glare blowout!)
            [lerp_f32(0.16, 0.42, top_sh), lerp_f32(0.22, 0.50, top_sh), lerp_f32(0.30, 0.62, top_sh)]
        } else {
            [lerp_f32(0.68, 0.96, top_sh), lerp_f32(0.64, 0.94, top_sh), lerp_f32(0.64, 0.92, top_sh)]
        };
        blend_rgb(col, sclera, sclera_m);

        // Iris ellipse (crisp fierce size, partially tucked under heavy scowling upper lash!)
        let rx_i = if glow_eye { 0.35 } else { 0.34 };
        let ry_i = if glow_eye { 0.42 } else { 0.46 };
        let ix = (ex - gaze_x) / rx_i;
        let iy = (ey - gaze_y) / ry_i;
        let ir = (ix * ix + iy * iy).sqrt();
        let iris_m = sclera_m * (1.0 - smoothstep(0.92, 1.05, ir));

        if iris_m > 0.002 {
            let limbal = smoothstep(0.70, 1.0, ir);
            let lower_glow = smoothstep(-0.10, 0.75, iy) * (1.0 - limbal * 0.72);
            let upper_sh = smoothstep(-0.70, 0.15, iy);
            let ring_hi = (-((ir - 0.54) / 0.15).powi(2)).exp();

            if glow_eye {
                // Controlled luminous icy-blue Six-Eyes iris (rich cyan ring, crisp dark limbal border, NO whiteout!)
                let bright = (0.35 + 0.55 * upper_sh + 0.55 * ring_hi + 0.38 * lower_glow).clamp(0.15, 1.15);
                let ic = [
                    (iris_col[0] * bright * (1.0 - limbal * 0.80)).clamp(0.0, 0.95),
                    (iris_col[1] * bright * (1.0 - limbal * 0.72)).clamp(0.0, 1.0),
                    (iris_col[2] * bright * (1.0 - limbal * 0.62)).clamp(0.0, 1.0),
                ];
                blend_rgb(col, ic, iris_m);
                let em_k = (0.38 + 0.48 * ring_hi + 0.25 * lower_glow) * (1.0 - limbal * 0.85);
                blend_rgb(em, [ic[0] * em_k, ic[1] * em_k, ic[2] * em_k], iris_m);
            } else {
                let bright = (0.42 + 0.48 * upper_sh + 0.62 * lower_glow + 0.18 * ring_hi).clamp(0.15, 1.45);
                let ic = [
                    (iris_col[0] * bright * (1.0 - limbal * 0.75)).clamp(0.0, 1.0),
                    (iris_col[1] * bright * (1.0 - limbal * 0.75)).clamp(0.0, 1.0),
                    (iris_col[2] * bright * (1.0 - limbal * 0.75)).clamp(0.0, 1.0),
                ];
                blend_rgb(col, ic, iris_m);
                blend_rgb(em, [ic[0] * 0.22, ic[1] * 0.08, ic[2] * 0.04], iris_m * lower_glow);
            }

            // Sharp jet-black pupil (slightly vertical/intense)
            let pup_r = if glow_eye { 0.38 } else { 0.36 };
            let pr = ((ix * 1.12).powi(2) + iy.powi(2)).sqrt();
            let pup_m = iris_m * (1.0 - smoothstep(pup_r - 0.06, pup_r + 0.05, pr));
            blend_rgb(col, [0.02, 0.015, 0.03], pup_m);
            em[0] *= 1.0 - pup_m;
            em[1] *= 1.0 - pup_m;
            em[2] *= 1.0 - pup_m;

            // Crisp anime specular starlight catchlights
            let c1 = ((ix - 0.26).powi(2) + (iy + 0.32).powi(2)).sqrt();
            let c2 = ((ix + 0.30).powi(2) + (iy - 0.30).powi(2)).sqrt();
            let spec = (1.0 - smoothstep(0.12, 0.22, c1)).max((1.0 - smoothstep(0.07, 0.14, c2)) * 0.8) * sclera_m;
            blend_rgb(col, [0.98, 0.99, 1.0], spec);
            if glow_eye {
                blend_rgb(em, [0.85, 0.95, 1.0], spec * 0.85);
            }
        }
    }

    // Bold thick black upper anime eyelash + heavy outer wing
    let lash_thick = (if glow_eye { 0.145 } else { 0.130 } - 0.035 * ex.abs()).max(0.05) * inside_x;
    let d_upper = (ey - u_arch).abs();
    let upper_lash = (1.0 - smoothstep(lash_thick - aa, lash_thick + aa, d_upper))
        * smoothstep(-1.14, -0.88, ex)
        * smoothstep(1.10, 0.88, ex);
    blend_rgb(col, [0.02, 0.015, 0.025], upper_lash);
    em[0] *= 1.0 - upper_lash;
    em[1] *= 1.0 - upper_lash;
    em[2] *= 1.0 - upper_lash;

    // Crisp lower eyelid outline
    let d_lower = (ey - l_arch).abs();
    let lower_lash = (1.0 - smoothstep(0.042 - aa * 0.5, 0.042 + aa, d_lower))
        * smoothstep(-0.92, -0.66, ex)
        * smoothstep(0.92, 0.66, ex);
    blend_rgb(col, [0.04, 0.025, 0.035], lower_lash * 0.90);
    em[0] *= 1.0 - lower_lash;
    em[1] *= 1.0 - lower_lash;
    em[2] *= 1.0 - lower_lash;

    // Subtle upper eyelid crease
    let crease_y = u_arch - 0.19 - 0.04 * ex;
    let d_crease = (ey - crease_y).abs();
    let crease_m = (1.0 - smoothstep(0.016, 0.038, d_crease))
        * smoothstep(-0.85, -0.45, ex)
        * smoothstep(0.75, 0.35, ex);
    blend_rgb(col, [0.12, 0.07, 0.08], crease_m * 0.55);
}

pub(super) fn generate_anime_face_maps(data: &str, default_res: u32) -> TextureMaps {
    let mut style = "yuji_sukuna".to_string();
    let mut skin_hex = "#e2b29c".to_string();
    let mut iris_hex = "#8c2618".to_string();
    let mut mark_hex = "#100c12".to_string();
    let mut glow_flag: Option<bool> = None;
    let mut res = default_res.clamp(128, 1024);

    let mut pos_idx = 0usize;
    for tok in data.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Some((k, v)) = tok.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "style" | "kind" => style = v.trim().to_lowercase(),
                "skin" | "c1" => skin_hex = v.trim().to_string(),
                "iris" | "eye" | "c2" => iris_hex = v.trim().to_string(),
                "mark" | "ink" => mark_hex = v.trim().to_string(),
                "glow" | "em" => glow_flag = Some(v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false")),
                "res" | "size" => res = v.trim().parse::<u32>().unwrap_or(512).clamp(128, 1024),
                _ => {}
            }
        } else {
            if pos_idx == 0 {
                style = tok.to_lowercase();
            } else if pos_idx == 1 {
                skin_hex = tok.to_string();
            } else if pos_idx == 2 {
                iris_hex = tok.to_string();
            }
            pos_idx += 1;
        }
    }

    let is_giant_eye = matches!(style.as_str(), "gojo_eye" | "giant_eye" | "statue_eye" | "eye");
    if is_giant_eye && skin_hex == "#e2b29c" {
        skin_hex = "#16131a".into();
    }
    if is_giant_eye && iris_hex == "#8c2618" {
        iris_hex = "#5cc4ff".into();
    }
    let glow_eye = glow_flag.unwrap_or(is_giant_eye);
    let has_sukuna_marks = style.contains("sukuna") || style.contains("yuji");

    let skin_base = rgb_u8_f(hex_to_rgb(&skin_hex));
    let iris_col = rgb_u8_f(hex_to_rgb(&iris_hex));
    let mark_col = rgb_u8_f(hex_to_rgb(&mark_hex));

    let w = res as usize;
    let h = res as usize;
    let mut albedo = vec![0u8; w * h * 4];
    let mut roughness = vec![172u8; w * h];
    let mut normal = vec![128u8; w * h * 4];
    let mut emissive = vec![0u8; w * h * 4];
    let mut any_em = false;

    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let px = inv_w.max(inv_h);

    for py in 0..h {
        let y = (py as f32 + 0.5) * inv_h;
        for px_i in 0..w {
            let x = (px_i as f32 + 0.5) * inv_w;
            let idx = py * w + px_i;
            let p4 = idx * 4;

            let mut col: [f32; 3];
            let mut em = [0.0f32; 3];
            let rough: f32;

            if is_giant_eye {
                // Dark weathered shadowed stone brow + deep sunken socket framing ONE piercing ice-blue eye
                let edge_fade = smoothstep(0.0, 0.20, x) * smoothstep(1.0, 0.80, x) * smoothstep(0.0, 0.24, y) * smoothstep(1.0, 0.78, y);
                let socket_sh = 0.28 + 0.72 * edge_fade;
                let stone_n = (((x * 41.0).sin() * (y * 31.0).cos()) * 0.5 + 0.5) * 0.035;
                col = [
                    (skin_base[0] * socket_sh + stone_n).clamp(0.0, 1.0),
                    (skin_base[1] * socket_sh + stone_n).clamp(0.0, 1.0),
                    (skin_base[2] * socket_sh + stone_n * 1.15).clamp(0.0, 1.0),
                ];
                let ex = (x - 0.50) / 0.34;
                let ey = (y - 0.54) / 0.24;
                shade_anime_eye(ex, ey, px * 2.5, iris_col, 0.08, 0.04, glow_eye, &mut col, &mut em);
                // Deep dark overhanging brow shadow above eye
                let (db, _) = dist_quad_bezier(x, y, (0.06, 0.34), (0.50, 0.26), (0.94, 0.35));
                let brow_m = 1.0 - smoothstep(0.030, 0.075, db);
                blend_rgb(&mut col, [0.025, 0.022, 0.035], brow_m * 0.92);
                rough = if em[0] + em[1] + em[2] > 0.05 { 0.16 } else { 0.86 };
            } else {
                // Yuji / Sukuna smooth anime face with dramatic shadow-under-bangs & clean cel contour
                let hair_sh = 1.0 - (1.0 - smoothstep(0.18, 0.42, y)) * 0.38;
                let jaw_sh = 1.0 - smoothstep(0.82, 0.99, y) * 0.18;
                let edge_sh = 1.0 - ((x - 0.5).abs() - 0.28).max(0.0) * 0.60;
                let sh_k = (hair_sh * jaw_sh * edge_sh).clamp(0.45, 1.02);
                col = [
                    (skin_base[0] * sh_k).clamp(0.0, 1.0),
                    (skin_base[1] * sh_k * 0.98).clamp(0.0, 1.0),
                    (skin_base[2] * sh_k * 0.96).clamp(0.0, 1.0),
                ];

                let sx = (x - 0.50).abs();
                let side_sign = if x < 0.50 { -1.0f32 } else { 1.0f32 };

                // Subtle delicate anime nose bridge shadow + small sharp nostril/tip accent
                let (dn, nt) = dist_seg(x, y, 0.492, 0.53, 0.500, 0.655);
                let nose_sh = (1.0 - smoothstep(0.005, 0.018, dn)) * (1.0 - (nt - 0.5).abs() * 1.5).clamp(0.0, 1.0);
                blend_rgb(&mut col, [skin_base[0] * 0.68, skin_base[1] * 0.58, skin_base[2] * 0.55], nose_sh * 0.62);
                let (d_ntip, _) = dist_seg(x, y, 0.490, 0.660, 0.506, 0.664);
                let ntip = 1.0 - smoothstep(0.003, 0.009, d_ntip);
                blend_rgb(&mut col, [0.18, 0.10, 0.10], ntip * 0.78);

                // Bold fierce narrow anime eyes (`\ /` scowl, looking fiercely left toward the punching fist!)
                let eye_cx = 0.215f32;
                let eye_cy = 0.515f32;
                let ex = (eye_cx - sx) / 0.158;
                let ey = (y - eye_cy) / 0.102;
                let gaze_x = -0.22 * side_sign;
                shade_anime_eye(ex, ey, px * 5.2, iris_col, gaze_x, 0.04, glow_eye, &mut col, &mut em);

                // Sharp intense angry black eyebrows pressed right down onto the top of the eyes!
                let (dbrow, bt) = dist_quad_bezier(sx, y, (0.042, 0.480), (0.185, 0.422), (0.382, 0.390));
                let brow_w = lerp_f32(0.018, 0.008, bt);
                let brow_m = 1.0 - smoothstep(brow_w - px * 2.0, brow_w + px * 2.2, dbrow);
                blend_rgb(&mut col, mark_col, brow_m * 0.98);

                // Crisp angry scowl furrow lines between inner brows
                let (df1, _) = dist_seg(sx, y, 0.020, 0.455, 0.028, 0.498);
                let f1 = 1.0 - smoothstep(0.003, 0.008, df1);
                blend_rgb(&mut col, mark_col, f1 * 0.78);

                // Clenched determined downward anime frown mouth (clean crisp curved bar, NOT inverted V!)
                let (dm, mt) = dist_quad_bezier(x, y, (0.428, 0.782), (0.500, 0.768), (0.572, 0.785));
                let mw = 0.0075 * (0.45 + 0.55 * (mt * std::f32::consts::PI).sin());
                let mouth_m = 1.0 - smoothstep(mw - px * 1.4, mw + px * 1.8, dm);
                blend_rgb(&mut col, [0.10, 0.05, 0.06], mouth_m * 0.96);
                let (dlip, _) = dist_seg(x, y, 0.478, 0.798, 0.522, 0.798);
                let lip_m = 1.0 - smoothstep(0.003, 0.011, dlip);
                blend_rgb(&mut col, [skin_base[0] * 0.74, skin_base[1] * 0.62, skin_base[2] * 0.58], lip_m * 0.48);

                // Authentic subtle Sukuna facial markings (tight closed-eye slits directly below lower lids + subtle brow-edge ticks)
                if has_sukuna_marks {
                    // 1. Tight thin horizontal closed-eye slit directly beneath each lower eyelid (reference match!)
                    let (ds_eye, st) = dist_quad_bezier(sx, y, (0.125, 0.584), (0.220, 0.598), (0.318, 0.576));
                    let sw = 0.0065 * (0.35 + 0.65 * (st * std::f32::consts::PI).sin());
                    let slit_m = 1.0 - smoothstep(sw - px * 1.4, sw + px * 1.8, ds_eye);
                    blend_rgb(&mut col, mark_col, slit_m * 0.92);

                    // 2. Tiny subtle curved Sukuna temple-edge accent lines (compact, NOT drooping whiskers!)
                    let (dt1, tt1) = dist_quad_bezier(sx, y, (0.345, 0.555), (0.388, 0.582), (0.415, 0.618));
                    let tw1 = 0.006 * (1.0 - tt1 * 0.6);
                    let tm1 = 1.0 - smoothstep(tw1 - px * 1.4, tw1 + px * 1.8, dt1);
                    blend_rgb(&mut col, mark_col, tm1 * 0.78);

                    // 3. Subtle Sukuna forehead marks peeking just beneath the overhanging pink voxel bangs!
                    let (dfh, ft) = dist_quad_bezier(sx, y, (0.10, 0.365), (0.16, 0.310), (0.13, 0.250));
                    let fw = 0.009 * (0.4 + 0.6 * (ft * std::f32::consts::PI).sin());
                    let fhm = 1.0 - smoothstep(fw - px * 1.4, fw + px * 1.8, dfh);
                    blend_rgb(&mut col, mark_col, fhm * 0.85);
                }

                let is_eye_zone = sx > 0.06 && sx < 0.37 && y > 0.42 && y < 0.59;
                rough = if is_eye_zone { 0.20 } else { 0.68 };
            }

            albedo[p4] = (col[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            albedo[p4 + 1] = (col[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            albedo[p4 + 2] = (col[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            albedo[p4 + 3] = 255;
            roughness[idx] = (rough.clamp(0.05, 1.0) * 255.0).round() as u8;
            normal[p4 + 2] = 255;
            normal[p4 + 3] = 255;

            if em[0] > 0.005 || em[1] > 0.005 || em[2] > 0.005 {
                any_em = true;
                emissive[p4] = (em[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                emissive[p4 + 1] = (em[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                emissive[p4 + 2] = (em[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                emissive[p4 + 3] = 255;
            }
        }
    }

    TextureMaps {
        width: w as u32,
        height: h as u32,
        albedo,
        roughness,
        normal,
        emissive: if any_em { Some(emissive) } else { None },
        nearest: false,
    }
}
