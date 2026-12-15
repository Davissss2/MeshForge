use crate::math::{lerp_f32, Vec2, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

fn parse_blossom_color(hex: &str) -> [f32; 3] {
    let c = hex_to_rgb_f32(hex);
    [c[0].powf(1.8), c[1].powf(1.8), c[2].powf(1.8)]
}

fn push_cv(m: &mut Mesh, p: Vec3, n: Vec3, uv: Vec2, col: [f32; 4]) -> u32 {
    let idx = m.push_vert(p, n, uv);
    m.colors.push(col);
    idx
}

/// Universal parametric N-petal radial blossom / lotus / crystal-fan / single-petal mesh.
/// Syntax: `vfx_blossom <id> [petals=5 r=1.0 inner=0.10 width=0.62 notch=0.22 cup=0.16 layers=1 twist=0 stamen=1 seg=10 c1=#ffffff c2=#ff9ce8 c3=#ff1cc8]`
/// - `notch > 0`: notched cherry-blossom / heart petal apex
/// - `notch == 0`: smooth rounded lotus / lily petal
/// - `notch < 0`: pointed spear / ice-crystal / flame-blade petal
/// - `petals = 1`: single curved 3D petal/leaf/feather centered at origin (ideal for `curve_array`/`shell_array`)
pub fn make_vfx_blossom(params: &[String]) -> Mesh {
    let mut petals = 5usize;
    let mut r = 1.0f32;
    let mut inner = 0.08f32;
    let mut width = 0.78f32;
    let mut notch = 0.20f32;
    let mut cup = 0.14f32;
    let mut layers = 1usize;
    let mut twist_deg = 0.0f32;
    let mut stamen_opt: Option<bool> = None;
    let mut seg = 16usize;
    let mut jag = 0.0f32;
    let mut c1_hex = "#ffffff"; // outer glowing rim & core center
    let mut c2_hex = "#ff9ce8"; // mid-outer luminous body
    let mut c3_hex = "#ff1cc8"; // deep inner tint

    for (idx, p) in params.iter().enumerate() {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "petals" | "n" | "count" => if let Ok(x) = v.parse::<usize>() { petals = x.clamp(1, 24); },
                "r" | "radius" => if let Ok(x) = v.parse::<f32>() { r = x.clamp(0.04, 25.0); },
                "inner" | "r0" => if let Ok(x) = v.parse::<f32>() { inner = x.clamp(0.0, 0.65); },
                "width" | "w" | "spread" => if let Ok(x) = v.parse::<f32>() { width = x.clamp(0.02, 1.80); },
                "notch" | "cleft" => if let Ok(x) = v.parse::<f32>() { notch = x.clamp(-0.95, 0.55); },
                "cup" | "bend" | "curve" => if let Ok(x) = v.parse::<f32>() { cup = x.clamp(-0.85, 0.85); },
                "layers" | "rings" => if let Ok(x) = v.parse::<usize>() { layers = x.clamp(1, 4); },
                "twist" | "rot" => if let Ok(x) = v.parse::<f32>() { twist_deg = x; },
                "stamen" | "core" => stamen_opt = Some(v != "0" && !v.eq_ignore_ascii_case("false")),
                "seg" | "segs" => if let Ok(x) = v.parse::<usize>() { seg = x.clamp(4, 24); },
                "jag" | "wave" | "flame" => if let Ok(x) = v.parse::<f32>() { jag = x.clamp(0.0, 1.5); },
                "c1" | "rim" => c1_hex = v,
                "c2" | "mid" => c2_hex = v,
                "c3" | "base" => c3_hex = v,
                _ => {}
            }
        } else if idx == 0 {
            if let Ok(x) = p.parse::<f32>() {
                r = x.clamp(0.04, 25.0);
            }
        }
    }

    let c1 = parse_blossom_color(c1_hex);
    let c2 = parse_blossom_color(c2_hex);
    let c3 = parse_blossom_color(c3_hex);
    let show_stamen = stamen_opt.unwrap_or(petals >= 3);
    let mut m = Mesh::new();

    let radial_rings = 8usize;
    let ang_steps = seg.max(10);

    for layer_i in 0..layers {
        let lt = if layers > 1 { layer_i as f32 / (layers - 1) as f32 } else { 0.0 };
        let layer_r = r * (1.0 - lt * 0.28);
        let layer_cup = cup + lt * 0.22;
        let layer_z_off = lt * r * 0.06;
        let layer_angle_off = twist_deg.to_radians()
            + if layer_i % 2 == 1 && petals > 1 { std::f32::consts::PI / petals as f32 } else { 0.0 };

        let half_sector = if petals == 1 {
            0.54 * width
        } else {
            (std::f32::consts::PI / petals as f32) * width.clamp(0.02, 1.45)
        };

        for pi in 0..petals {
            // Start with first petal pointing straight up (+Y) for iconic floral framing
            let center_ang = if petals == 1 {
                std::f32::consts::FRAC_PI_2 + twist_deg.to_radians()
            } else {
                std::f32::consts::FRAC_PI_2 + layer_angle_off + (pi as f32 / petals as f32) * std::f32::consts::TAU
            };
            let (sin_c, cos_c) = center_ang.sin_cos();
            let dir_x = cos_c;
            let dir_y = sin_c;
            let tan_x = -sin_c;
            let tan_y = cos_c;

            let base_v = m.positions.len() as u32;
            let cols = ang_steps + 1;

            for ri in 0..=radial_rings {
                let ru = ri as f32 / radial_rings as f32;
                let is_spike = notch < 0.0;
                // Floral mode (`notch >= 0`): lush plump petal belly; Spike mode (`notch < 0`): razor-sharp needle taper to 0 at tip AND clean root taper (zero blunt stump!)
                let len_env = if is_spike {
                    let sharp = 0.85 + (-notch) * 1.8;
                    let root_in = if petals == 1 {
                        (ru / 0.14).min(1.0).powf(0.55)
                    } else {
                        0.16 + 0.84 * (ru * 5.0).min(1.0)
                    };
                    ((1.0 - ru).powf(sharp) * root_in).clamp(0.0, 1.0)
                } else {
                    ((ru * std::f32::consts::PI * 0.72).sin().max(0.08).powf(0.62) * (0.88 + 0.18 * ru)).clamp(0.08, 1.08)
                };
                for ai in 0..=ang_steps {
                    let av = (ai as f32 / ang_steps as f32) * 2.0 - 1.0; // -1..+1 across petal/spike
                    let abs_v = av.abs();

                    let (lx, ly) = if is_spike {
                        // True tapered needle/flame blade in Cartesian petal frame (optional organic `jag` flame-tongue wave!)
                        let r0 = if petals == 1 { 0.0 } else { layer_r * inner * 0.45 };
                        let x_len = lerp_f32(r0, layer_r, ru);
                        let ph = (pi as f32) * 1.73 + twist_deg * 0.17 + (layer_i as f32) * 2.3;
                        let jag_w = if jag > 1e-4 {
                            1.0 + jag * 0.34 * (ru * 9.5 + ph).sin() * (1.0 - ru * 0.4)
                        } else {
                            1.0
                        };
                        let jag_bend = if jag > 1e-4 {
                            layer_r * half_sector * jag * 0.28 * (ru * 6.8 + ph * 1.3).sin() * ru.powf(0.85)
                        } else {
                            0.0
                        };
                        let half_w = (layer_r * half_sector * 0.65 * len_env * jag_w).max(0.0);
                        (x_len, av * half_w + jag_bend)
                    } else {
                        let side_round = (1.0 - abs_v.powf(2.6) * 0.32).max(0.22);
                        let cleft = (1.0 - (abs_v / 0.30).min(1.0)).powf(2.0);
                        let outer_r = layer_r * side_round * (1.0 - notch * cleft);
                        let r0 = if petals == 1 { 0.0 } else { layer_r * inner * 0.45 };
                        let rad = lerp_f32(r0, outer_r, ru);
                        let ang_local = av * half_sector * (0.24 + 0.78 * len_env);
                        let (sa, ca) = ang_local.sin_cos();
                        (rad * ca, rad * sa)
                    };

                    // Offset single petal so its midpoint sits cleanly near origin
                    let lx_c = if petals == 1 { lx - layer_r * 0.48 } else { lx };
                    let px = dir_x * lx_c + tan_x * ly;
                    let py = dir_y * lx_c + tan_y * ly;
                    let vein = (1.0 - abs_v).powf(2.0) * 0.04 * layer_r * ru * (1.0 - ru);
                    let pz = layer_z_off + layer_cup * layer_r * (ru * ru) - vein + (pi as f32) * 0.0015 * layer_r;

                    let n = Vec3::new(
                        -dir_x * layer_cup * ru * 0.6,
                        -dir_y * layer_cup * ru * 0.6,
                        1.0,
                    ).norm();

                    // Vertex color:
                    // - Spike mode (`notch < 0`): blazing hot core `c1` along inner spine/base -> vivid `c2` mid -> deep `c3` outer tip/edge
                    // - Floral mode (`notch >= 0`): deep base `c3` -> glowing mid `c2` -> bright white rim `c1`
                    let col = if is_spike {
                        let heat = ((1.0 - ru).powf(1.35) * (1.0 - abs_v * 0.72)).clamp(0.0, 1.0);
                        let fade = (1.0 - ru.powf(1.6)) * (1.0 - abs_v.powf(1.8) * 0.85);
                        if heat > 0.48 {
                            let k = ((heat - 0.48) / 0.52).clamp(0.0, 1.0);
                            [
                                lerp_f32(c2[0], c1[0] * 1.25, k),
                                lerp_f32(c2[1], c1[1] * 1.25, k),
                                lerp_f32(c2[2], c1[2] * 1.25, k),
                            ]
                        } else {
                            let k = (heat / 0.48).clamp(0.0, 1.0);
                            [
                                lerp_f32(c3[0], c2[0], k) * fade.max(0.08),
                                lerp_f32(c3[1], c2[1], k) * fade.max(0.08),
                                lerp_f32(c3[2], c2[2], k) * fade.max(0.08),
                            ]
                        }
                    } else {
                        let edge_d = ru.max(abs_v * (0.45 + 0.55 * ru));
                        let rim_t = ((edge_d - 0.80) / 0.20).clamp(0.0, 1.0);
                        let body_t = ru.powf(0.85);
                        let mut c = [
                            lerp_f32(c3[0], c2[0], body_t),
                            lerp_f32(c3[1], c2[1], body_t),
                            lerp_f32(c3[2], c2[2], body_t),
                        ];
                        if rim_t > 0.0 {
                            let k = rim_t * rim_t;
                            c[0] = lerp_f32(c[0], c1[0] * 1.35, k);
                            c[1] = lerp_f32(c[1], c1[1] * 1.35, k);
                            c[2] = lerp_f32(c[2], c1[2] * 1.35, k);
                        }
                        if ru < 0.25 && petals >= 3 {
                            let core_k = (1.0 - ru / 0.25) * 0.35;
                            c[0] = lerp_f32(c[0], c1[0], core_k);
                            c[1] = lerp_f32(c[1], c1[1], core_k);
                            c[2] = lerp_f32(c[2], c1[2], core_k);
                        }
                        c
                    };
                    let root_a = if is_spike && petals == 1 {
                        (ru / 0.10).min(1.0)
                    } else {
                        1.0
                    };
                    push_cv(&mut m, Vec3::new(px, py, pz), n, Vec2::new(ru, av * 0.5 + 0.5), [col[0], col[1], col[2], root_a]);
                }
            }

            for ri in 0..radial_rings {
                for ai in 0..ang_steps {
                    let i0 = base_v + (ri * cols + ai) as u32;
                    let i1 = i0 + 1;
                    let i2 = i0 + cols as u32;
                    let i3 = i2 + 1;
                    m.push_quad(i0, i2, i3, i1);
                }
            }
        }
    }

    // Optional glowing central stamen star + luminous core disc (for multi-petal flowers)
    if show_stamen && petals >= 3 {
        let z_st = r * 0.025 + (layers as f32) * r * 0.055;
        let core_r = r * (inner.max(0.08) * 1.15);
        let c_hot = [c1[0] * 1.4, c1[1] * 1.4, c1[2] * 1.4, 1.0];
        let c_mid = [c2[0] * 1.15, c2[1] * 1.15, c2[2] * 1.15, 1.0];
        let c_idx = push_cv(&mut m, Vec3::new(0.0, 0.0, z_st + 0.006 * r), Vec3::new(0.0, 0.0, 1.0), Vec2::new(0.5, 0.5), c_hot);
        let spokes = (petals * 2).clamp(10, 20);
        let ring_base = m.positions.len() as u32;
        for i in 0..spokes {
            let th = std::f32::consts::FRAC_PI_2 + twist_deg.to_radians() + (i as f32 / spokes as f32) * std::f32::consts::TAU;
            let rad = if i % 2 == 0 { r * 0.28 } else { core_r * 0.72 };
            let col = if i % 2 == 0 { c_hot } else { c_mid };
            push_cv(&mut m, Vec3::new(th.cos() * rad, th.sin() * rad, z_st), Vec3::new(0.0, 0.0, 1.0), Vec2::new(0.5, 0.5), col);
        }
        for i in 0..spokes {
            let a = ring_base + i as u32;
            let b = ring_base + ((i + 1) % spokes) as u32;
            m.push_tri(c_idx, a, b);
        }
    }

    m
}
