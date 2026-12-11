// Procedural High-Resolution Anti-Aliased Anime Face & Glowing Eye Texture Generator
// Clean-room MIT (0 external deps): fierce JJK Yuji/Sukuna 3/4 anime expression with hard bang shadow,
// pinched thick black brows, shadowed dark-amber irises, clean under-eye Sukuna slits, and glowing giant eye.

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
    const STEPS: usize = 16;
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

/// Evaluate one fierce JJK anime eye: heavy dark upper-lid shadow over top sclera/iris,
/// shadowed dark-amber iris (NOT bright cartoony orange), crisp pupil & pinpoint white catchlight!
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
    // Fierce scowling upper lid pressing down strongly at inner corner (+ex)
    let u_arch = if glow_eye {
        -0.36 + 0.08 * ex + 0.28 * ex * ex
    } else {
        -0.38 + 0.26 * ex + 0.24 * ex * ex
    };
    let l_arch = if glow_eye {
        0.34 + 0.04 * ex - 0.18 * ex * ex
    } else {
        0.40 + 0.06 * ex - 0.18 * ex * ex
    };

    let inside_x = smoothstep(-1.02, -0.78, ex) * smoothstep(1.02, 0.78, ex);
    let aa = (px_size * 1.8).max(0.015);

    let in_upper = smoothstep(u_arch - aa, u_arch + aa, ey);
    let in_lower = smoothstep(l_arch + aa, l_arch - aa, ey);
    let sclera_m = inside_x * in_upper * in_lower;

    if sclera_m > 0.002 {
        // Strong anime upper-eyelid shadow band over top ~40% of sclera & iris!
        let lid_sh = smoothstep(u_arch + 0.08, u_arch + 0.42, ey);
        let sclera = if glow_eye {
            [lerp_f32(0.16, 0.48, lid_sh), lerp_f32(0.22, 0.56, lid_sh), lerp_f32(0.32, 0.68, lid_sh)]
        } else {
            [lerp_f32(0.56, 0.94, lid_sh), lerp_f32(0.52, 0.92, lid_sh), lerp_f32(0.54, 0.92, lid_sh)]
        };
        blend_rgb(col, sclera, sclera_m);

        let rx_i = if glow_eye { 0.38 } else { 0.35 };
        let ry_i = if glow_eye { 0.48 } else { 0.50 };
        let ix = (ex - gaze_x) / rx_i;
        let iy = (ey - gaze_y) / ry_i;
        let ir = (ix * ix + iy * iy).sqrt();
        let iris_m = sclera_m * (1.0 - smoothstep(0.90, 1.05, ir));

        if iris_m > 0.002 {
            let limbal = smoothstep(0.66, 1.0, ir);
            let lower_crescent = smoothstep(0.05, 0.78, iy) * (1.0 - limbal * 0.72);
            let ring_hi = (-((ir - 0.54) / 0.16).powi(2)).exp();

            if glow_eye {
                let bright = (0.38 + 0.52 * lid_sh + 0.58 * ring_hi + 0.38 * lower_crescent).clamp(0.15, 1.20);
                let ic = [
                    (iris_col[0] * bright * (1.0 - limbal * 0.80)).clamp(0.0, 0.96),
                    (iris_col[1] * bright * (1.0 - limbal * 0.70)).clamp(0.0, 1.0),
                    (iris_col[2] * bright * (1.0 - limbal * 0.60)).clamp(0.0, 1.0),
                ];
                blend_rgb(col, ic, iris_m);
                let em_k = (0.42 + 0.50 * ring_hi + 0.25 * lower_crescent) * (1.0 - limbal * 0.85);
                blend_rgb(em, [ic[0] * em_k, ic[1] * em_k, ic[2] * em_k], iris_m);
            } else {
                // Deep shadowed dark-amber/maroon iris (dark upper half under lid shadow, warm ruby-amber glint below!)
                let bright = (0.24 + 0.50 * lid_sh + 0.68 * lower_crescent + 0.16 * ring_hi).clamp(0.12, 1.25);
                let ic = [
                    (iris_col[0] * bright * (1.0 - limbal * 0.80)).clamp(0.0, 0.95),
                    (iris_col[1] * bright * (1.0 - limbal * 0.80)).clamp(0.0, 0.95),
                    (iris_col[2] * bright * (1.0 - limbal * 0.80)).clamp(0.0, 0.95),
                ];
                blend_rgb(col, ic, iris_m);
            }

            let pup_r = if glow_eye { 0.36 } else { 0.40 };
            let pr = ((ix * 1.08).powi(2) + iy.powi(2)).sqrt();
            let pup_m = iris_m * (1.0 - smoothstep(pup_r - 0.06, pup_r + 0.05, pr));
            blend_rgb(col, [0.02, 0.015, 0.025], pup_m);
            em[0] *= 1.0 - pup_m;
            em[1] *= 1.0 - pup_m;
            em[2] *= 1.0 - pup_m;

            // Crisp pinpoint specular catchlight
            let c1 = ((ix + 0.26).powi(2) + (iy + 0.30).powi(2)).sqrt();
            let c2 = ((ix - 0.28).powi(2) + (iy - 0.28).powi(2)).sqrt();
            let spec = (1.0 - smoothstep(0.11, 0.21, c1)).max((1.0 - smoothstep(0.06, 0.13, c2)) * 0.78) * sclera_m;
            blend_rgb(col, [0.98, 0.98, 1.0], spec);
            if glow_eye {
                blend_rgb(em, [0.88, 0.96, 1.0], spec * 0.88);
            }
        }
    }

    // Heavy bold jet-black upper lash bar
    let lash_thick = (if glow_eye { 0.145 } else { 0.165 } - 0.04 * ex.abs()).max(0.06) * inside_x;
    let d_upper = (ey - u_arch).abs();
    let upper_lash = (1.0 - smoothstep(lash_thick - aa, lash_thick + aa, d_upper))
        * smoothstep(-1.12, -0.84, ex)
        * smoothstep(1.08, 0.84, ex);
    blend_rgb(col, [0.018, 0.014, 0.022], upper_lash);
    em[0] *= 1.0 - upper_lash;
    em[1] *= 1.0 - upper_lash;
    em[2] *= 1.0 - upper_lash;

    // Crisp lower lash line
    let d_lower = (ey - l_arch).abs();
    let lower_lash = (1.0 - smoothstep(0.044 - aa * 0.5, 0.044 + aa, d_lower))
        * smoothstep(-0.90, -0.64, ex)
        * smoothstep(0.90, 0.64, ex);
    blend_rgb(col, [0.035, 0.022, 0.028], lower_lash * 0.92);
    em[0] *= 1.0 - lower_lash;
    em[1] *= 1.0 - lower_lash;
    em[2] *= 1.0 - lower_lash;
}

pub(super) fn generate_anime_face_maps(data: &str, default_res: u32) -> TextureMaps {
    let mut style = "yuji_sukuna".to_string();
    let mut skin_hex = "#e0b8a4".to_string();
    let mut iris_hex = "#7a2c1c".to_string();
    let mut mark_hex = "#0e0a10".to_string();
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
    if is_giant_eye && skin_hex == "#e0b8a4" {
        skin_hex = "#161620".into();
    }
    if is_giant_eye && iris_hex == "#7a2c1c" {
        iris_hex = "#64ccff".into();
    }
    let glow_eye = glow_flag.unwrap_or(is_giant_eye);
    let has_sukuna_marks = style.contains("sukuna") || style.contains("yuji");

    let skin_base = rgb_u8_f(hex_to_rgb(&skin_hex));
    let iris_col = rgb_u8_f(hex_to_rgb(&iris_hex));
    let mark_col = rgb_u8_f(hex_to_rgb(&mark_hex));

    let w = res as usize;
    let h = res as usize;
    let mut albedo = vec![0u8; w * h * 4];
    let mut roughness = vec![176u8; w * h];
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
                let edge_fade = smoothstep(0.0, 0.18, x) * smoothstep(1.0, 0.82, x) * smoothstep(0.0, 0.22, y) * smoothstep(1.0, 0.78, y);
                let socket_sh = 0.28 + 0.72 * edge_fade;
                let stone_n = (((x * 41.0).sin() * (y * 31.0).cos()) * 0.5 + 0.5) * 0.035;
                col = [
                    (skin_base[0] * socket_sh + stone_n).clamp(0.0, 1.0),
                    (skin_base[1] * socket_sh + stone_n).clamp(0.0, 1.0),
                    (skin_base[2] * socket_sh + stone_n * 1.15).clamp(0.0, 1.0),
                ];
                let ex = (x - 0.50) / 0.35;
                let ey = (y - 0.53) / 0.26;
                shade_anime_eye(ex, ey, px * 2.4, iris_col, 0.06, 0.03, glow_eye, &mut col, &mut em);
                let (db, _) = dist_quad_bezier(x, y, (0.06, 0.32), (0.50, 0.24), (0.94, 0.33));
                let brow_m = 1.0 - smoothstep(0.030, 0.072, db);
                blend_rgb(&mut col, [0.025, 0.022, 0.035], brow_m * 0.92);
                rough = if em[0] + em[1] + em[2] > 0.05 { 0.16 } else { 0.86 };
            } else {
                // Strong hard-edged anime bang cast shadow + angular left-cheek & right-cheek sculpting!
                let bang_wave = 0.46 + 0.045 * (x * 19.0).sin() + 0.025 * (x * 41.0).cos();
                let bang_sh = lerp_f32(0.36, 1.0, smoothstep(bang_wave - 0.015, bang_wave + 0.015, y));
                let jaw_sh = 1.0 - smoothstep(0.76, 0.98, y) * 0.36;
                let side_sh = 1.0 - smoothstep(0.55, 0.88, x) * 0.48;
                let left_contour = 1.0 - smoothstep(0.24, 0.04, x) * 0.24;
                let sh_k = (bang_sh * jaw_sh * side_sh * left_contour).clamp(0.26, 1.0);
                // Natural warm-tan skin in light, cool slate-plum in shadow (ZERO flat bubblegum-peach!)
                col = [
                    (skin_base[0] * sh_k).clamp(0.0, 1.0),
                    (skin_base[1] * lerp_f32(sh_k * 0.92, sh_k, sh_k)).clamp(0.0, 1.0),
                    (skin_base[2] * lerp_f32(sh_k * 0.96, sh_k, sh_k)).clamp(0.0, 1.0),
                ];

                // Centered 3/4 alignment so far-right eye has generous breathing room from face silhouette!
                let cx = 0.504f32;
                let sx = (x - cx).abs();
                let is_right_eye = x > cx;

                // Subtle shaded 3/4 anime nose wedge (soft shadow ridge — NO sharp drawn `<` tick!)
                let (dn, nt) = dist_seg(x, y, cx + 0.004, 0.542, cx - 0.012, 0.614);
                let nw = lerp_f32(0.004, 0.015, nt) * (1.0 - nt * 0.28);
                let nose_sh = 1.0 - smoothstep(nw, nw + 0.012, dn);
                blend_rgb(&mut col, [skin_base[0] * 0.58, skin_base[1] * 0.50, skin_base[2] * 0.50], nose_sh * 0.60);
                let (d_ntip, _) = dist_seg(x, y, cx - 0.011, 0.618, cx + 0.002, 0.620);
                let ntip = 1.0 - smoothstep(0.002, 0.006, d_ntip);
                blend_rgb(&mut col, [0.24, 0.16, 0.16], ntip * 0.22);

                // Expressive fierce JJK eyes (generous right-edge breathing room + top-shadowed dark amber irises!)
                let eye_cx = if is_right_eye { 0.178f32 } else { 0.218f32 };
                let eye_w = if is_right_eye { 0.142f32 } else { 0.178f32 };
                let eye_cy = 0.478f32;
                let ex = (eye_cx - sx) / eye_w;
                let ey = (y - eye_cy) / 0.128;
                let gaze_x = if is_right_eye { 0.16 } else { -0.20 };
                shade_anime_eye(ex, ey, px * 4.5, iris_col, gaze_x, 0.04, glow_eye, &mut col, &mut em);

                // THICK jet-black angular eyebrows pinched RIGHT ONTO upper eyelids!
                let brow_end_x = if is_right_eye { 0.345 } else { 0.415 };
                let (dbrow, bt) = dist_quad_bezier(sx, y, (0.042, 0.465), (eye_cx * 0.92, 0.402), (brow_end_x, 0.368));
                let brow_w = lerp_f32(0.025, 0.010, bt);
                let brow_m = 1.0 - smoothstep(brow_w - px * 1.8, brow_w + px * 2.0, dbrow);
                blend_rgb(&mut col, mark_col, brow_m * 0.99);

                // Deep angry frown bridge furrows between pinched brows
                let (df1, _) = dist_seg(sx, y, 0.018, 0.422, 0.028, 0.480);
                let f1 = 1.0 - smoothstep(0.0035, 0.0075, df1);
                blend_rgb(&mut col, mark_col, f1 * 0.88);

                // Tight determined anime scowl mouth raised cleanly ABOVE hoodie collar (`y = 0.725`)!
                let (dm, mt) = dist_quad_bezier(x, y, (cx - 0.082, 0.735), (cx + 0.004, 0.716), (cx + 0.080, 0.738));
                let mw = 0.0088 * (0.45 + 0.55 * (mt * std::f32::consts::PI).sin());
                let mouth_m = 1.0 - smoothstep(mw - px * 1.4, mw + px * 1.8, dm);
                blend_rgb(&mut col, [0.08, 0.04, 0.05], mouth_m * 0.96);
                let (dlip, _) = dist_seg(x, y, cx - 0.026, 0.758, cx + 0.026, 0.758);
                let lip_m = 1.0 - smoothstep(0.003, 0.012, dlip);
                blend_rgb(&mut col, [skin_base[0] * 0.70, skin_base[1] * 0.56, skin_base[2] * 0.54], lip_m * 0.58);

                // Authentic tight curved Sukuna under-eye slits hugging right below lower eyelids!
                if has_sukuna_marks {
                    let s0 = eye_cx - eye_w * 0.58;
                    let s1 = eye_cx + eye_w * 0.58;
                    let (ds_eye, st) = dist_quad_bezier(sx, y, (s0, 0.542), (eye_cx, 0.558), (s1, 0.538));
                    let sw = 0.0058 * (0.28 + 0.72 * (st * std::f32::consts::PI).sin());
                    let slit_m = 1.0 - smoothstep(sw - px * 1.4, sw + px * 1.6, ds_eye);
                    blend_rgb(&mut col, mark_col, slit_m * 0.92);

                    // Subtle dark curved Sukuna forehead marks peeking beneath overhanging bangs
                    let (dfh1, ft1) = dist_quad_bezier(sx, y, (0.062, 0.365), (0.105, 0.310), (0.085, 0.255));
                    let fw1 = 0.009 * (0.35 + 0.65 * (ft1 * std::f32::consts::PI).sin());
                    let fhm1 = 1.0 - smoothstep(fw1 - px * 1.4, fw1 + px * 1.8, dfh1);
                    blend_rgb(&mut col, mark_col, fhm1 * 0.86);
                }

                let is_eye_zone = sx > 0.05 && sx < 0.42 && y > 0.38 && y < 0.57;
                rough = if is_eye_zone { 0.18 } else { 0.72 };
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
