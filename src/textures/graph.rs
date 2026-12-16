//! Universal Composable Procedural Texture Graph (`tex=graph:<layer1>|<layer2>|...`).
//! Layer-1 engine primitive allowing AI agents to author arbitrary PBR Albedo + Roughness +
//! Normal (Height) + Emissive maps purely from DSL without hardcoding single-theme Rust patterns.

use crate::math::{clamp01, lerp_f32, Mat4};
use crate::mesh::Mesh;
use super::geo_mask::{bake_mesh_geo_masks, GeoMaskBuffers};
use super::nebula::{eval_star_layer, eval_water_pattern};
use super::noise::{fbm, fbm_xy, hash2, hex_to_rgb, ridged_fbm_xy, smoothstep, tile_voronoi};
use super::paint3d::{
    eval_ell3d, eval_grad3d, eval_stroke3d, parse_pts_colon, parse_vec3_slash, FillSide,
    Paint3dSpec, StrokeProj,
};
use super::patterns::{eval_pattern, TexPattern};
use super::pbr_ops::height_to_normal_multiscale;
use super::{SyncMutPtr, TextureMaps, TextureRecipe};

#[derive(Clone, Copy)]
enum GraphGen {
    Solid,
    Fbm,
    Ridged,
    Warped,
    Voronoi,
    VoronoiEdge,
    VoronoiId,
    Waves,
    Stars,
    Dots,
    Stripes,
    StripesV,
    Checker,
    GradV,
    GradU,
    Radial,
    Ring,
    GlyphRing,
    Rosette,
    Splatter,
    Scratches,
    Grad3d,
    Ell3d,
    Stroke3d,
    Pattern(TexPattern),
}

impl GraphGen {
    fn is_3d(self) -> bool {
        matches!(self, Self::Grad3d | Self::Ell3d | Self::Stroke3d)
    }

    fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "solid" | "flat" => Self::Solid,
            "fbm" | "noise" | "perlin" | "cloud" | "clouds" => Self::Fbm,
            "ridged" | "ridge" | "cracks" | "veins" | "lightning" => Self::Ridged,
            "warped" | "warp" | "swirl" | "nebula_cloud" | "smoke" => Self::Warped,
            "voronoi" | "cell" | "cells" => Self::Voronoi,
            "voronoi_edge" | "vedge" | "crack" | "hex" | "facet" => Self::VoronoiEdge,
            "voronoi_id" | "vid" | "mosaic" => Self::VoronoiId,
            "waves" | "wave" | "water" | "ripple" => Self::Waves,
            "stars" | "star" | "starfield" | "sparkle" => Self::Stars,
            "dots" | "dot" | "rivets" | "pores" => Self::Dots,
            "stripes" | "stripe" | "bands" => Self::Stripes,
            "stripes_v" | "vstripes" => Self::StripesV,
            "checker" | "check" => Self::Checker,
            "grad" | "grad_v" | "gradient" => Self::GradV,
            "grad_u" | "hgrad" => Self::GradU,
            "radial" | "vignette" => Self::Radial,
            "ring" | "rings" | "circle" => Self::Ring,
            "glyph_ring" | "runes" | "rune_ring" | "reticle" => Self::GlyphRing,
            "rosette" | "crest" | "emblem" | "floral" | "medallion" => Self::Rosette,
            "splatter" | "tile_sampler" | "chips" | "specks" | "stains" => Self::Splatter,
            "scratches" | "scratch" | "wear_lines" => Self::Scratches,
            "grad3d" | "ramp3d" => Self::Grad3d,
            "ell3d" | "spot3d" | "patch3d" | "paint3d" => Self::Ell3d,
            "stroke3d" | "curve3d" | "line3d" => Self::Stroke3d,
            other => Self::Pattern(TexPattern::from_str(other)),
        }
    }
}

#[derive(Clone, Copy)]
enum GraphBlend {
    Mix,
    Add,
    Mul,
    Screen,
    Max,
}

impl GraphBlend {
    fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "add" | "plus" => Self::Add,
            "mul" | "multiply" => Self::Mul,
            "screen" => Self::Screen,
            "max" | "lighten" => Self::Max,
            _ => Self::Mix,
        }
    }
}

#[derive(Clone, Copy)]
enum GraphChannel {
    All,
    Albedo,
    Emissive,
    Rough,
    Height,
    Metal,
}

impl GraphChannel {
    fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "alb" | "albedo" | "color" => Self::Albedo,
            "em" | "emit" | "emissive" | "glow" => Self::Emissive,
            "r" | "rough" | "roughness" => Self::Rough,
            "h" | "height" | "bump" | "normal" => Self::Height,
            "m" | "met" | "metal" | "metallic" => Self::Metal,
            _ => Self::All,
        }
    }
}

#[derive(Clone, Copy)]
enum GraphMask {
    None,
    Fbm,
    Ridged,
    VoronoiEdge,
    Top,
    Bottom,
    Radial,
    Height,
    Edge,
    MeshCurv,
    MeshCav,
    MeshAo,
    WorldUp,
    Thickness,
}

impl GraphMask {
    fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "fbm" | "noise" => Self::Fbm,
            "ridged" | "ridge" => Self::Ridged,
            "voronoi_edge" | "vedge" | "crack" => Self::VoronoiEdge,
            "top" | "up" => Self::Top,
            "bottom" | "bot" | "down" => Self::Bottom,
            "radial" | "center" => Self::Radial,
            "height" | "curv" => Self::Height,
            "edge" | "border" => Self::Edge,
            "mesh_curv" | "mcurv" | "convex" | "wear" | "edge_wear" => Self::MeshCurv,
            "mesh_cav" | "mcav" | "concave" | "cavity" | "crevice" => Self::MeshCav,
            "mesh_ao" | "ao" | "occlusion" => Self::MeshAo,
            "world_up" | "wup" | "slope" | "snow" | "moss_up" => Self::WorldUp,
            "thickness" | "thin" => Self::Thickness,
            _ => Self::None,
        }
    }

    fn is_mesh_geo(self) -> bool {
        matches!(
            self,
            Self::MeshCurv | Self::MeshCav | Self::MeshAo | Self::WorldUp | Self::Thickness
        )
    }
}

pub(super) fn recipe_needs_mesh_geo(recipe: &TextureRecipe) -> bool {
    if recipe.kind != "graph" {
        return false;
    }
    let (layers, _, _) = parse_graph_layers(&recipe.data, recipe.seed);
    layers.iter().any(|l| l.mask.is_mesh_geo() || l.gen.is_3d())
}

#[derive(Clone, Copy)]
struct GraphLayer {
    gen: GraphGen,
    c1: [f32; 3],
    c2: [f32; 3],
    grad_stops: [[f32; 3]; 8],
    grad_len: u8,
    sx: f32,
    sy: f32,
    cx: f32,
    cy: f32,
    rad: f32,
    warp: f32,
    slope: f32,
    bevel: f32,
    lo: f32,
    hi: f32,
    gamma: f32,
    invert: bool,
    polar: bool,
    rot90: bool,
    weight: f32,
    seed: i32,
    rough: Option<f32>,
    metal: Option<f32>,
    height_w: f32,
    blend: GraphBlend,
    channel: GraphChannel,
    mask: GraphMask,
    mask_scale: f32,
    mask_lo: f32,
    mask_hi: f32,
    p3: Paint3dSpec,
}

fn parse_graph_layers(data: &str, base_seed: i32) -> (Vec<GraphLayer>, u32, f32) {
    let mut layers = Vec::new();
    let mut res = 512u32;
    let mut bump = 0.6f32;

    for (idx, raw_seg) in data.split('|').enumerate() {
        let seg = raw_seg.trim();
        if seg.is_empty() {
            continue;
        }
        let mut gen = GraphGen::Fbm;
        let mut c1_opt: Option<[f32; 3]> = None;
        let mut c2_opt: Option<[f32; 3]> = None;
        let mut grad_stops = [[0.0f32; 3]; 8];
        let mut grad_len = 0u8;
        let mut scale = 4.0f32;
        let mut sx_opt: Option<f32> = None;
        let mut sy_opt: Option<f32> = None;
        let mut cx = 0.5f32;
        let mut cy = 0.5f32;
        let mut rad = 0.24f32;
        let mut warp = 0.0f32;
        let mut slope = 0.0f32;
        let mut bevel = 0.0f32;
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        let mut gamma = 1.0f32;
        let mut invert = false;
        let mut polar = false;
        let mut rot90 = false;
        let mut weight = 1.0f32;
        let mut seed = base_seed.wrapping_add((idx as i32) * 53);
        let mut rough: Option<f32> = None;
        let mut metal: Option<f32> = None;
        let mut height_w: Option<f32> = None;
        let mut blend = GraphBlend::Mix;
        let mut channel = if idx == 0 { GraphChannel::All } else { GraphChannel::All };
        let mut mask = GraphMask::None;
        let mut mask_scale = 3.0f32;
        let mut mask_lo = 0.35f32;
        let mut mask_hi = 0.72f32;
        let mut p3 = Paint3dSpec::default();

        for (ti, tok) in seg.split(',').enumerate() {
            let t = tok.trim();
            if t.is_empty() {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                let kl = k.trim().to_lowercase();
                let vl = v.trim();
                match kl.as_str() {
                    "pat" | "gen" | "kind" => gen = GraphGen::parse(vl),
                    "c1" | "c" | "color" => {
                        let rgb = hex_to_rgb(vl);
                        c1_opt = Some([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32]);
                    }
                    "c2" => {
                        let rgb = hex_to_rgb(vl);
                        c2_opt = Some([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32]);
                    }
                    "grad" | "ramp" | "palette" => {
                        grad_len = 0;
                        for stop in vl.split(['/', '+']).filter(|s| !s.trim().is_empty()) {
                            if (grad_len as usize) < 8 {
                                let rgb = hex_to_rgb(stop.trim());
                                grad_stops[grad_len as usize] = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
                                grad_len += 1;
                            }
                        }
                    }
                    "s" | "scale" => scale = vl.parse::<f32>().unwrap_or(4.0).clamp(0.5, 64.0),
                    "sx" => sx_opt = vl.parse::<f32>().ok().map(|x| x.clamp(0.25, 64.0)),
                    "sy" => sy_opt = vl.parse::<f32>().ok().map(|x| x.clamp(0.25, 64.0)),
                    "cx" | "u0" => cx = vl.parse::<f32>().unwrap_or(0.5).clamp(0.0, 1.0),
                    "cy" | "v0" => cy = vl.parse::<f32>().unwrap_or(0.5).clamp(0.0, 1.0),
                    "rad" | "radius" => {
                        if vl.contains('/') {
                            p3.rad = parse_vec3_slash(vl, p3.rad);
                        } else {
                            let rv = vl.parse::<f32>().unwrap_or(0.24);
                            rad = rv.clamp(0.02, 0.5);
                            p3.rad = [rv.max(0.002), rv.max(0.002), rv.max(0.002)];
                        }
                    }
                    "r3" | "rad3" => p3.rad = parse_vec3_slash(vl, p3.rad),
                    "p" | "pos" | "p3" => p3.pos = parse_vec3_slash(vl, p3.pos),
                    "rot3" | "ang3" => p3.rot_deg = parse_vec3_slash(vl, [0.0, 0.0, 0.0]),
                    "axis" => {
                        p3.use_grad_dir = false;
                        p3.axis = match vl.to_lowercase().as_str() {
                            "x" => 0,
                            "z" => 2,
                            _ => 1,
                        };
                    }
                    "dir" | "dir3" => {
                        p3.grad_dir = parse_vec3_slash(vl, [0.0, 1.0, 0.0]);
                        p3.use_grad_dir = true;
                    }
                    "lo3" | "y0" => p3.lo3 = vl.parse::<f32>().unwrap_or(0.0),
                    "hi3" | "y1" => p3.hi3 = vl.parse::<f32>().unwrap_or(1.0),
                    "soft" | "feather" => p3.soft = vl.parse::<f32>().unwrap_or(0.15).clamp(0.01, 1.0),
                    "sym" => p3.sym_x = vl.eq_ignore_ascii_case("x") || vl == "1" || vl.eq_ignore_ascii_case("true"),
                    "front" => {
                        p3.use_nrm = true;
                        p3.nrm_dir = [0.0, 0.0, 1.0];
                        p3.nrm_min = if vl == "1" || vl.eq_ignore_ascii_case("true") {
                            0.05
                        } else {
                            vl.parse::<f32>().unwrap_or(0.05).clamp(-1.0, 1.0)
                        };
                    }
                    "back" => {
                        p3.use_nrm = true;
                        p3.nrm_dir = [0.0, 0.0, -1.0];
                        p3.nrm_min = if vl == "1" || vl.eq_ignore_ascii_case("true") {
                            0.05
                        } else {
                            vl.parse::<f32>().unwrap_or(0.05).clamp(-1.0, 1.0)
                        };
                    }
                    "up" => {
                        p3.use_nrm = true;
                        p3.nrm_dir = [0.0, 1.0, 0.0];
                        p3.nrm_min = if vl == "1" || vl.eq_ignore_ascii_case("true") {
                            0.05
                        } else {
                            vl.parse::<f32>().unwrap_or(0.05).clamp(-1.0, 1.0)
                        };
                    }
                    "down" => {
                        p3.use_nrm = true;
                        p3.nrm_dir = [0.0, -1.0, 0.0];
                        p3.nrm_min = if vl == "1" || vl.eq_ignore_ascii_case("true") {
                            0.05
                        } else {
                            vl.parse::<f32>().unwrap_or(0.05).clamp(-1.0, 1.0)
                        };
                    }
                    "ymin" => p3.ymin = vl.parse::<f32>().unwrap_or(-1e9),
                    "ymax" => p3.ymax = vl.parse::<f32>().unwrap_or(1e9),
                    "zmin" => p3.zmin = vl.parse::<f32>().unwrap_or(-1e9),
                    "zmax" => p3.zmax = vl.parse::<f32>().unwrap_or(1e9),
                    "sw" | "lw" | "thick" => p3.stroke_w = vl.parse::<f32>().unwrap_or(0.03).clamp(0.002, 2.0),
                    "pts" => p3.pts_len = parse_pts_colon(vl, &mut p3.pts),
                    "fill" => {
                        p3.fill = match vl.to_lowercase().as_str() {
                            "below" | "down" | "bottom" => FillSide::Below,
                            "above" | "up" | "top" => FillSide::Above,
                            "band" | "ribbon" | "stripe" => FillSide::Band,
                            _ => FillSide::Stroke,
                        };
                    }
                    "proj" => {
                        p3.proj = match vl.to_lowercase().as_str() {
                            "z" | "xy" | "front" => StrokeProj::ProjZ,
                            "x" | "yz" | "side" => StrokeProj::ProjX,
                            _ => StrokeProj::Full3d,
                        };
                    }
                    "wrap" => {
                        p3.wrap_cyl = matches!(vl.to_lowercase().as_str(), "cyl" | "cylinder" | "360" | "1" | "true");
                    }
                    "warp" => warp = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.5),
                    "slope" | "sblur" => slope = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.5),
                    "bevel" => bevel = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "lo" | "min" => lo = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.99),
                    "hi" | "max" => hi = vl.parse::<f32>().unwrap_or(1.0).clamp(0.01, 1.0),
                    "pow" | "gamma" => gamma = vl.parse::<f32>().unwrap_or(1.0).clamp(0.1, 8.0),
                    "inv" | "invert" => invert = vl != "0" && !vl.eq_ignore_ascii_case("false"),
                    "polar" => polar = vl != "0" && !vl.eq_ignore_ascii_case("false"),
                    "rot90" | "swap_uv" | "vert" => rot90 = vl != "0" && !vl.eq_ignore_ascii_case("false"),
                    "rot" => rot90 = vl == "90" || vl == "270" || vl == "1",
                    "w" | "weight" | "amt" | "alpha" => weight = vl.parse::<f32>().unwrap_or(1.0).clamp(0.0, 3.0),
                    "seed" => seed = vl.parse::<i32>().unwrap_or(seed),
                    "r" | "rough" => rough = vl.parse::<f32>().ok().map(clamp01),
                    "m" | "met" | "metal" | "metallic" => metal = vl.parse::<f32>().ok().map(clamp01),
                    "h" | "height" => height_w = vl.parse::<f32>().ok().map(|x| x.clamp(-2.0, 2.0)),
                    "blend" | "op" => blend = GraphBlend::parse(vl),
                    "ch" | "out" | "channel" => channel = GraphChannel::parse(vl),
                    "mask" => mask = GraphMask::parse(vl),
                    "ms" | "mask_s" => mask_scale = vl.parse::<f32>().unwrap_or(3.0).clamp(0.5, 32.0),
                    "mlo" => mask_lo = vl.parse::<f32>().unwrap_or(0.35).clamp(0.0, 0.99),
                    "mhi" => mask_hi = vl.parse::<f32>().unwrap_or(0.72).clamp(0.01, 1.0),
                    "res" => res = vl.parse::<u32>().unwrap_or(res).clamp(32, 2048),
                    "b" | "bump" => bump = vl.parse::<f32>().unwrap_or(bump).clamp(0.0, 1.5),
                    _ => {}
                }
            } else if ti == 0 {
                gen = GraphGen::parse(t);
            } else if t.starts_with('#') {
                let rgb = hex_to_rgb(t);
                let arr = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
                if c1_opt.is_none() {
                    c1_opt = Some(arr);
                } else if c2_opt.is_none() {
                    c2_opt = Some(arr);
                }
            }
        }

        // Ergonomic color defaults: if only c1 is set on additive/emissive/stars layer, ramp from black -> c1!
        let is_glow_add = matches!(blend, GraphBlend::Add | GraphBlend::Screen | GraphBlend::Max)
            || matches!(channel, GraphChannel::Emissive)
            || matches!(gen, GraphGen::Stars);
        let is_flat_paint = matches!(gen, GraphGen::Ell3d | GraphGen::Stroke3d);
        let (c1, c2) = match (c1_opt, c2_opt) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => {
                if is_glow_add {
                    ([0.0, 0.0, 0.0], a)
                } else if is_flat_paint {
                    (a, a)
                } else {
                    ([a[0] * 0.45, a[1] * 0.45, a[2] * 0.45], a)
                }
            }
            (None, Some(b)) => ([0.0, 0.0, 0.0], b),
            (None, None) => ([32.0, 32.0, 38.0], [220.0, 224.0, 235.0]),
        };

        let def_hw = if matches!(channel, GraphChannel::Emissive | GraphChannel::Rough | GraphChannel::Metal)
            || gen.is_3d()
        {
            0.0
        } else {
            0.55
        };
        let hi_c = hi.max(lo + 0.005);

        layers.push(GraphLayer {
            gen,
            c1,
            c2,
            grad_stops,
            grad_len,
            sx: sx_opt.unwrap_or(scale),
            sy: sy_opt.unwrap_or(scale),
            cx,
            cy,
            rad,
            warp,
            slope,
            bevel,
            lo,
            hi: hi_c,
            gamma,
            invert,
            polar,
            rot90,
            weight,
            seed,
            rough,
            metal,
            height_w: height_w.unwrap_or(def_hw),
            blend,
            channel,
            mask,
            mask_scale,
            mask_lo,
            mask_hi: mask_hi.max(mask_lo + 0.005),
            p3,
        });
    }

    (layers, res, bump)
}

#[inline]
fn eval_graph_gen(layer: &GraphLayer, u_in: f32, v_in: f32, geo: Option<&GeoMaskBuffers>, px_idx: usize) -> (f32, f32, f32) {
    let (u, v) = if layer.rot90 { (v_in, u_in) } else { (u_in, v_in) };
    let (pu, pv) = if layer.polar {
        let dx = u - 0.5;
        let dy = v - 0.5;
        let r = (dx * dx + dy * dy).sqrt() * 2.0;
        let a = dy.atan2(dx) / std::f32::consts::TAU + 0.5;
        (a, r)
    } else {
        (u, v)
    };
    let (mut wu, mut wv) = if layer.warp > 1e-4 {
        let qx = fbm(pu, pv, (layer.sx * 0.7).max(1.0), 3, layer.seed + 13) - 0.5;
        let qy = fbm(pu + 0.37, pv + 0.19, (layer.sy * 0.7).max(1.0), 3, layer.seed + 41) - 0.5;
        (pu + qx * layer.warp * 0.45, pv + qy * layer.warp * 0.45)
    } else {
        (pu, pv)
    };
    // SlopeBlur / Directional Erosion Warp: advects UVs along an organic multi-octave gradient field
    if layer.slope > 1e-4 {
        let eps = 0.004;
        let s_freq = (layer.sx * 1.4).max(2.0);
        let h0 = fbm(wu, wv, s_freq, 4, layer.seed + 191);
        let hx = fbm(wu + eps, wv, s_freq, 4, layer.seed + 191);
        let hy = fbm(wu, wv + eps, s_freq, 4, layer.seed + 191);
        let gx = (hx - h0) / eps;
        let gy = (hy - h0) / eps;
        let step = layer.slope * 0.018;
        wu += gx * step;
        wv += gy * step;
    }

    let (raw_t, h, r) = match layer.gen {
        GraphGen::Solid => (1.0, 0.5, 0.55),
        GraphGen::Fbm => {
            let n = fbm_xy(wu, wv, layer.sx, layer.sy, 5, layer.seed);
            (n, n, 0.75 - n * 0.25)
        }
        GraphGen::Ridged => {
            let n = ridged_fbm_xy(wu, wv, layer.sx, layer.sy, 5, layer.seed);
            (n, n, 0.65 - n * 0.25)
        }
        GraphGen::Warped => {
            let qx = fbm_xy(wu, wv, (layer.sx * 0.75).max(1.0), (layer.sy * 0.75).max(1.0), 4, layer.seed + 7) - 0.5;
            let qy = fbm_xy(wu + 0.43, wv + 0.29, (layer.sx * 0.75).max(1.0), (layer.sy * 0.75).max(1.0), 4, layer.seed + 29) - 0.5;
            let uu = wu + qx * (0.28 + layer.warp * 0.35);
            let vv = wv + qy * (0.28 + layer.warp * 0.35);
            let n1 = fbm_xy(uu, vv, layer.sx, layer.sy, 5, layer.seed + 53);
            let n2 = fbm_xy(uu + 0.21, vv + 0.67, layer.sx * 2.0, layer.sy * 2.0, 4, layer.seed + 97);
            let t = clamp01(n1 * 0.65 + n2 * 0.35);
            (t, t, 0.60 - t * 0.22)
        }
        GraphGen::Voronoi => {
            let (f1, _, _) = tile_voronoi(wu, wv, layer.sx, layer.seed);
            let t = clamp01(f1 * 1.25);
            (t, 1.0 - t, 0.55 + t * 0.3)
        }
        GraphGen::VoronoiEdge => {
            let (_, edge, _) = tile_voronoi(wu, wv, layer.sx, layer.seed);
            let t = clamp01(1.0 - edge * 2.4);
            (t, 1.0 - t * 0.7, 0.50 + t * 0.35)
        }
        GraphGen::VoronoiId => {
            let (_, _, id) = tile_voronoi(wu, wv, layer.sx, layer.seed);
            (id, id, 0.45 + id * 0.35)
        }
        GraphGen::Waves => eval_water_pattern(wu, wv, layer.sx, layer.seed),
        GraphGen::Stars => {
            let (s1, _) = eval_star_layer(wu, wv, (layer.sx * 1.6).max(6.0), 0.90, 0.14, 0.0, layer.seed + 11);
            let (s2, _) = eval_star_layer(wu, wv, (layer.sx * 0.7).max(4.0), 0.94, 0.18, 0.55, layer.seed + 71);
            let t = clamp01(s1 * 0.65 + s2 * 0.95);
            (t, 0.5 + t * 0.15, 0.25)
        }
        GraphGen::Dots => {
            let gx = (wu * layer.sx).fract() - 0.5;
            let gy = (wv * layer.sy).fract() - 0.5;
            let d = (gx * gx + gy * gy).sqrt();
            let t = 1.0 - smoothstep(0.24, 0.32, d);
            (t, 0.4 + t * 0.4, 0.55 - t * 0.2)
        }
        GraphGen::Stripes => {
            let s = ((wv * layer.sy * std::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            (s, s, 0.55)
        }
        GraphGen::StripesV => {
            let s = ((wu * layer.sx * std::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            (s, s, 0.55)
        }
        GraphGen::Checker => {
            let cx = (wu * layer.sx * 2.0).floor() as i32 & 1;
            let cy = (wv * layer.sy * 2.0).floor() as i32 & 1;
            let t = if (cx ^ cy) != 0 { 1.0 } else { 0.0 };
            (t, 0.35 + t * 0.3, if t > 0.5 { 0.35 } else { 0.65 })
        }
        GraphGen::GradV => (clamp01(wv), clamp01(wv), 0.55),
        GraphGen::GradU => (clamp01(wu), clamp01(wu), 0.55),
        GraphGen::Radial => {
            let dx = wu - 0.5;
            let dy = wv - 0.5;
            let t = clamp01(1.0 - (dx * dx + dy * dy).sqrt() * 2.0);
            (t, t, 0.55)
        }
        GraphGen::Ring => {
            // Crisp concentric SDF ring(s): sx = ring count or radius scale, sy = sharpness
            let dx = wu - 0.5;
            let dy = wv - 0.5;
            let rad = (dx * dx + dy * dy).sqrt() * 2.0;
            let target_r = if layer.sx <= 1.0 { layer.sx.clamp(0.1, 0.98) } else { 0.82 };
            let thick = (0.045 / layer.sy.max(0.4)).clamp(0.008, 0.25);
            let d = if layer.sx > 1.05 {
                let f = (rad * layer.sx).fract();
                (f - 0.5).abs() * 2.0 / layer.sx
            } else {
                (rad - target_r).abs()
            };
            let t = if rad <= 1.02 { 1.0 - smoothstep(thick * 0.35, thick, d) } else { 0.0 };
            (t, t, 0.35)
        }
        GraphGen::GlyphRing => {
            // Procedural geometric arc/glyph ring band (arcane circles, sci-fi reticles, clock dials)
            let dx = wu - 0.5;
            let dy = wv - 0.5;
            let rad = (dx * dx + dy * dy).sqrt() * 2.0;
            let ang = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
            let n_cells = (layer.sx * 6.0).clamp(6.0, 64.0).round();
            let cell_u = ang / std::f32::consts::TAU * n_cells;
            let cell_i = cell_u.floor() as i32;
            let lx = cell_u.fract();
            let r_outer = 0.88;
            let r_inner = 0.68;
            let ring_o = 1.0 - smoothstep(0.007, 0.017, (rad - r_outer).abs());
            let ring_i = 1.0 - smoothstep(0.007, 0.017, (rad - r_inner).abs());
            let ring_mid = 1.0 - smoothstep(0.005, 0.012, (rad - 0.52).abs());
            let mut glyph = 0.0f32;
            if rad > r_inner + 0.025 && rad < r_outer - 0.025 && lx > 0.14 && lx < 0.86 {
                let ly = (rad - (r_inner + 0.025)) / (r_outer - r_inner - 0.05);
                let h = ((cell_i.wrapping_mul(374761393).wrapping_add(layer.seed * 668265263)) as u32) ^ 0x5bd1e995;
                let h = h.wrapping_mul(h | 1);
                let gx = ((lx - 0.14) / 0.72).clamp(0.0, 1.0);
                // Compose crisp stroke primitives per cell (vertical, horizontal, diagonal, diamond)
                let stroke = 0.095;
                if (h & 1) != 0 { glyph = glyph.max(1.0 - smoothstep(stroke * 0.5, stroke, (gx - 0.5).abs())); }
                if (h & 2) != 0 { glyph = glyph.max(1.0 - smoothstep(stroke * 0.5, stroke, (ly - 0.5).abs())); }
                if (h & 4) != 0 { glyph = glyph.max(1.0 - smoothstep(stroke * 0.5, stroke, (gx - ly).abs())); }
                if (h & 8) != 0 { glyph = glyph.max(1.0 - smoothstep(stroke * 0.5, stroke, (gx + ly - 1.0).abs())); }
                if (h & 16) != 0 { glyph = glyph.max(1.0 - smoothstep(stroke * 0.5, stroke, (gx - 0.2).abs())); }
                if (h & 32) != 0 { glyph = glyph.max(1.0 - smoothstep(stroke * 0.5, stroke, (ly - 0.8).abs())); }
                if glyph < 0.01 { glyph = 1.0 - smoothstep(stroke * 0.5, stroke, ((gx - 0.5).abs() + (ly - 0.5).abs() - 0.35).abs()); }
            }
            let t = clamp01(ring_o.max(ring_i).max(ring_mid * 0.75).max(glyph * 0.95));
            (t, t, 0.3)
        }
        GraphGen::Rosette => {
            // Crisp 2-color circular heraldic medallion: solid `c1` dark badge with razor-sharp `c2` floral crest linework
            let du_wrap = (wu - layer.cx + 0.5).rem_euclid(1.0) - 0.5;
            let dv = wv - layer.cy;
            let aspect_x = if (layer.sx - layer.sy).abs() > 1e-3 { layer.sx / layer.sy.max(0.25) } else { 1.0 };
            let dx = du_wrap * aspect_x;
            let dy = dv;
            let r = (dx * dx + dy * dy).sqrt() / layer.rad.max(0.02);
            let petals = layer.sy.round().clamp(4.0, 16.0);
            let ang = dy.atan2(dx);
            let mut motif = 0.0f32;
            if r < 1.02 {
                // Fine inner hairline circle + chrysanthemum/floral petal outlines + radiating spokes + center bud
                let inner_ring = (1.0 - smoothstep(0.86, 0.90, r)) * smoothstep(0.80, 0.84, r);
                let p_wave = 0.5 + 0.5 * (ang * petals).cos();
                let outer_r = 0.48 + 0.28 * p_wave.powf(0.65);
                let petal_outline = (1.0 - smoothstep(0.035, 0.065, (r - outer_r).abs())) * smoothstep(0.22, 0.28, r);
                let inner_r = 0.24 + 0.12 * (0.5 + 0.5 * (ang * petals + std::f32::consts::PI).cos()).powf(0.75);
                let inner_outline = (1.0 - smoothstep(0.028, 0.055, (r - inner_r).abs())) * smoothstep(0.14, 0.18, r);
                let spoke = (1.0 - smoothstep(0.04, 0.11, (ang * petals * 0.5).sin().abs()))
                    * smoothstep(0.18, 0.22, r)
                    * (1.0 - smoothstep(outer_r - 0.02, outer_r + 0.02, r));
                let center_ring = (1.0 - smoothstep(0.13, 0.16, r)) * smoothstep(0.07, 0.10, r);
                motif = inner_ring.max(petal_outline).max(inner_outline * 0.92).max(spoke * 0.85).max(center_ring);
            }
            (clamp01(motif), clamp01(0.50 + motif * 0.06), 0.72)
        }
        GraphGen::Splatter => {
            // Procedural TileSampler / Splatter: jittered elliptical chips/stones/rivets with random rotation, scale & tone
            let gx = layer.sx.max(1.0).round();
            let gy = layer.sy.max(1.0).round();
            let gxi = gx as i32;
            let gyi = gy as i32;
            let fx = wu.rem_euclid(1.0) * gx;
            let fy = wv.rem_euclid(1.0) * gy;
            let cx = fx.floor() as i32;
            let cy = fy.floor() as i32;
            let mut best_t = 0.0f32;
            let mut best_h = 0.0f32;
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let nx = (cx + ox).rem_euclid(gxi);
                    let ny = (cy + oy).rem_euclid(gyi);
                    let jx = hash2(nx, ny, layer.seed + 7) * 0.68 + 0.16;
                    let jy = hash2(nx, ny, layer.seed + 23) * 0.68 + 0.16;
                    let ang = hash2(nx, ny, layer.seed + 47) * std::f32::consts::TAU;
                    let rad = 0.18 + hash2(nx, ny, layer.seed + 71) * 0.28;
                    let asp = 0.55 + hash2(nx, ny, layer.seed + 97) * 0.90;
                    let tone = 0.45 + hash2(nx, ny, layer.seed + 131) * 0.55;
                    let dx = (cx + ox) as f32 + jx - fx;
                    let dy = (cy + oy) as f32 + jy - fy;
                    let (sa, ca) = ang.sin_cos();
                    let rx = (dx * ca - dy * sa) / rad;
                    let ry = (dx * sa + dy * ca) / (rad * asp);
                    let d = (rx * rx + ry * ry).sqrt();
                    if d < 1.0 {
                        let shape = 1.0 - smoothstep(0.45, 1.0, d);
                        let v_t = shape * tone;
                        if v_t > best_t {
                            best_t = v_t;
                            best_h = shape;
                        }
                    }
                }
            }
            (clamp01(best_t), clamp01(0.35 + best_h * 0.62), clamp01(0.68 - best_h * 0.28))
        }
        GraphGen::Scratches => {
            // Anisotropic micro-scratches across 3 rotated cell grids (metal/armor/weapon/wood wear)
            let sc = layer.sx.max(2.0).round();
            let sci = sc as i32;
            let mut best = 0.0f32;
            for pass in 0..3 {
                let ps = layer.seed.wrapping_add(pass * 173);
                let fx = wu.rem_euclid(1.0) * sc;
                let fy = wv.rem_euclid(1.0) * sc;
                let cx = fx.floor() as i32;
                let cy = fy.floor() as i32;
                for oy in -1..=1 {
                    for ox in -1..=1 {
                        let nx = (cx + ox).rem_euclid(sci);
                        let ny = (cy + oy).rem_euclid(sci);
                        if hash2(nx, ny, ps + 3) < 0.35 {
                            continue;
                        }
                        let jx = hash2(nx, ny, ps + 11);
                        let jy = hash2(nx, ny, ps + 29);
                        let ang = hash2(nx, ny, ps + 53) * std::f32::consts::TAU;
                        let half_len = 0.25 + hash2(nx, ny, ps + 79) * 0.45;
                        let width = 0.014 + hash2(nx, ny, ps + 101) * 0.022;
                        let dx = (cx + ox) as f32 + jx - fx;
                        let dy = (cy + oy) as f32 + jy - fy;
                        let (sa, ca) = ang.sin_cos();
                        let along = dx * ca + dy * sa;
                        let across = (-dx * sa + dy * ca).abs();
                        if along.abs() < half_len {
                            let taper = 1.0 - (along.abs() / half_len).powi(2);
                            let line = (1.0 - smoothstep(width * 0.3, width, across)) * taper;
                            best = best.max(line);
                        }
                    }
                }
            }
            (clamp01(best), clamp01(0.55 - best * 0.42), clamp01(0.55 - best * 0.32))
        }
        GraphGen::Grad3d => {
            let p = geo.and_then(|g| g.pos.get(px_idx).copied()).unwrap_or([u_in, v_in, 0.0]);
            let n = geo.and_then(|g| g.nrm.get(px_idx).copied()).unwrap_or([0.0, 1.0, 0.0]);
            let t = eval_grad3d(&layer.p3, p, n);
            (t, 0.5, 0.65)
        }
        GraphGen::Ell3d => {
            let p = geo.and_then(|g| g.pos.get(px_idx).copied()).unwrap_or([u_in, v_in, 0.0]);
            let n = geo.and_then(|g| g.nrm.get(px_idx).copied()).unwrap_or([0.0, 1.0, 0.0]);
            let t = eval_ell3d(&layer.p3, p, n);
            (t, 0.5, 0.65)
        }
        GraphGen::Stroke3d => {
            let p = geo.and_then(|g| g.pos.get(px_idx).copied()).unwrap_or([u_in, v_in, 0.0]);
            let n = geo.and_then(|g| g.nrm.get(px_idx).copied()).unwrap_or([0.0, 1.0, 0.0]);
            let t = eval_stroke3d(&layer.p3, p, n);
            (t, 0.5, 0.65)
        }
        GraphGen::Pattern(p) => eval_pattern(p, wu, wv, layer.sx, layer.seed),
    };

    let mut t = smoothstep(layer.lo, layer.hi, raw_t);
    if (layer.gamma - 1.0).abs() > 1e-3 {
        t = t.powf(layer.gamma);
    }
    if layer.invert {
        t = 1.0 - t;
    }
    let mut h_out = clamp01(h);
    if layer.bevel > 1e-3 {
        // Smooth chamfer/bevel height profile (raises flat plateaus & crispens bevel slope)
        let b = layer.bevel.clamp(0.0, 1.0);
        let shaped = smoothstep(0.0, (0.55 - b * 0.38).max(0.08), h_out);
        h_out = lerp_f32(h_out, shaped, b);
    }
    (clamp01(t), clamp01(h_out), clamp01(r))
}

#[inline]
fn sample_layer_color(layer: &GraphLayer, t: f32) -> [f32; 3] {
    if layer.grad_len >= 2 {
        let last = (layer.grad_len - 1) as usize;
        let scaled = clamp01(t) * last as f32;
        let idx = (scaled.floor() as usize).min(last - 1);
        let frac = scaled - idx as f32;
        let a = layer.grad_stops[idx];
        let b = layer.grad_stops[idx + 1];
        [
            lerp_f32(a[0], b[0], frac),
            lerp_f32(a[1], b[1], frac),
            lerp_f32(a[2], b[2], frac),
        ]
    } else {
        [
            lerp_f32(layer.c1[0], layer.c2[0], t),
            lerp_f32(layer.c1[1], layer.c2[1], t),
            lerp_f32(layer.c1[2], layer.c2[2], t),
        ]
    }
}

#[inline]
fn eval_graph_mask(layer: &GraphLayer, u: f32, v: f32, cur_h: f32, geo: Option<&GeoMaskBuffers>, px_idx: usize) -> f32 {
    let raw = match layer.mask {
        GraphMask::None => return 1.0,
        GraphMask::Fbm => fbm(u, v, layer.mask_scale, 4, layer.seed + 311),
        GraphMask::Ridged => ridged_fbm_xy(u, v, layer.mask_scale, layer.mask_scale, 4, layer.seed + 331),
        GraphMask::VoronoiEdge => {
            let (_, e, _) = tile_voronoi(u, v, layer.mask_scale, layer.seed + 353);
            clamp01(1.0 - e * 2.2)
        }
        GraphMask::Top => clamp01(1.0 - v),
        GraphMask::Bottom => clamp01(v),
        GraphMask::Radial => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            clamp01(1.0 - (dx * dx + dy * dy).sqrt() * 2.0)
        }
        GraphMask::Height => clamp01(cur_h),
        GraphMask::Edge => {
            let ex = (u * layer.mask_scale).fract();
            let ey = (v * layer.mask_scale).fract();
            1.0 - (ex.min(1.0 - ex).min(ey).min(1.0 - ey) * 4.5).clamp(0.0, 1.0)
        }
        GraphMask::MeshCurv => geo.and_then(|g| g.curv.get(px_idx).copied()).unwrap_or(0.0),
        GraphMask::MeshCav => geo.and_then(|g| g.cav.get(px_idx).copied()).unwrap_or(0.0),
        GraphMask::MeshAo => geo.and_then(|g| g.ao.get(px_idx).copied()).unwrap_or(0.0),
        GraphMask::WorldUp => geo.and_then(|g| g.world_up.get(px_idx).copied()).unwrap_or(clamp01(1.0 - v)),
        GraphMask::Thickness => geo.and_then(|g| g.thin.get(px_idx).copied()).unwrap_or(0.0),
    };
    smoothstep(layer.mask_lo, layer.mask_hi, raw)
}

#[inline]
fn blend_rgb(dst: [f32; 3], src: [f32; 3], w: f32, mode: GraphBlend) -> [f32; 3] {
    let ww = w.clamp(0.0, 2.0);
    match mode {
        GraphBlend::Mix => {
            let k = ww.min(1.0);
            [
                lerp_f32(dst[0], src[0], k),
                lerp_f32(dst[1], src[1], k),
                lerp_f32(dst[2], src[2], k),
            ]
        }
        GraphBlend::Add => [
            (dst[0] + src[0] * ww).min(255.0),
            (dst[1] + src[1] * ww).min(255.0),
            (dst[2] + src[2] * ww).min(255.0),
        ],
        GraphBlend::Mul => {
            let k = ww.min(1.0);
            [
                lerp_f32(dst[0], dst[0] * (src[0] / 255.0), k),
                lerp_f32(dst[1], dst[1] * (src[1] / 255.0), k),
                lerp_f32(dst[2], dst[2] * (src[2] / 255.0), k),
            ]
        }
        GraphBlend::Screen => {
            let k = ww.min(1.0);
            let sc = |a: f32, b: f32| 255.0 - (255.0 - a) * (255.0 - b) / 255.0;
            [
                lerp_f32(dst[0], sc(dst[0], src[0]), k),
                lerp_f32(dst[1], sc(dst[1], src[1]), k),
                lerp_f32(dst[2], sc(dst[2], src[2]), k),
            ]
        }
        GraphBlend::Max => {
            let k = ww.min(1.0);
            [
                lerp_f32(dst[0], dst[0].max(src[0]), k),
                lerp_f32(dst[1], dst[1].max(src[1]), k),
                lerp_f32(dst[2], dst[2].max(src[2]), k),
            ]
        }
    }
}

pub(super) fn generate_graph_maps(recipe: &TextureRecipe) -> TextureMaps {
    generate_graph_maps_inner(recipe, None)
}

pub(super) fn generate_graph_maps_for_mesh(recipe: &TextureRecipe, mesh: &Mesh, wm: &Mat4) -> TextureMaps {
    let (layers, parsed_res, _) = parse_graph_layers(&recipe.data, recipe.seed);
    let size = (if recipe.res != 1024 { recipe.res } else { parsed_res }).clamp(32, 2048) as usize;
    let need_ao = layers.iter().any(|l| matches!(l.mask, GraphMask::MeshAo));
    let need_thin = layers.iter().any(|l| matches!(l.mask, GraphMask::Thickness));
    let need_pos = layers.iter().any(|l| l.gen.is_3d());
    let geo = bake_mesh_geo_masks(mesh, wm, size, need_ao, need_thin, need_pos);
    generate_graph_maps_inner(recipe, Some(&geo))
}

fn generate_graph_maps_inner(recipe: &TextureRecipe, geo: Option<&GeoMaskBuffers>) -> TextureMaps {
    let (layers, parsed_res, parsed_bump) = parse_graph_layers(&recipe.data, recipe.seed);
    let size = (if recipe.res != 1024 { recipe.res } else { parsed_res }).clamp(32, 2048) as usize;
    let bump_val = if (recipe.bump - 0.6).abs() > 1e-3 { recipe.bump } else { parsed_bump };
    let has_em = layers.iter().any(|l| matches!(l.channel, GraphChannel::Emissive));
    let has_metal = layers.iter().any(|l| matches!(l.channel, GraphChannel::Metal) || l.metal.is_some());

    let mut albedo = vec![0u8; size * size * 4];
    let mut roughness = vec![140u8; size * size];
    let mut height_map = vec![0.5f32; size * size];
    let mut em_buf = if has_em { vec![0u8; size * size * 4] } else { Vec::new() };
    let mut met_buf = if has_metal { vec![0u8; size * size] } else { Vec::new() };

    let alb_ptr = SyncMutPtr(albedo.as_mut_ptr());
    let rgh_ptr = SyncMutPtr(roughness.as_mut_ptr());
    let hm_ptr = SyncMutPtr(height_map.as_mut_ptr());
    let em_ptr = SyncMutPtr(em_buf.as_mut_ptr());
    let met_ptr = SyncMutPtr(met_buf.as_mut_ptr());
    let inv_size = 1.0 / size as f32;

    let eval_rows = |y0: usize, y1: usize| {
        let alb_base = alb_ptr.ptr();
        let rgh_base = rgh_ptr.ptr();
        let hm_base = hm_ptr.ptr();
        let em_base = em_ptr.ptr();
        let met_base = met_ptr.ptr();
        for y in y0..y1 {
            let v = y as f32 * inv_size;
            let row = y * size;
            for x in 0..size {
                let u = x as f32 * inv_size;
                let mut alb = [128.0f32, 128.0, 128.0];
                let mut em = [0.0f32, 0.0, 0.0];
                let mut h = 0.5f32;
                let mut rough = 0.55f32;
                let mut met = 0.0f32;

                for (li, layer) in layers.iter().enumerate() {
                    let m = eval_graph_mask(layer, u, v, h, geo, row + x);
                    let eff_w = m * layer.weight;
                    if eff_w <= 1e-4 {
                        continue;
                    }
                    let (t, lh, lr) = eval_graph_gen(layer, u, v, geo, row + x);
                    let col = sample_layer_color(layer, t);
                    let target_r = layer.rough.unwrap_or(lr);
                    let is_rosette = matches!(layer.gen, GraphGen::Rosette);
                    let is_sparse_overlay = li > 0
                        && matches!(layer.mask, GraphMask::None)
                        && matches!(
                            layer.gen,
                            GraphGen::Splatter
                                | GraphGen::Scratches
                                | GraphGen::Dots
                                | GraphGen::Stars
                                | GraphGen::Ring
                                | GraphGen::GlyphRing
                                | GraphGen::VoronoiEdge
                                | GraphGen::Ridged
                                | GraphGen::Ell3d
                                | GraphGen::Stroke3d
                        );
                    let layer_w = if is_rosette && li > 0 && matches!(layer.mask, GraphMask::None) {
                        let (ru, rv) = if layer.rot90 { (v, u) } else { (u, v) };
                        let du_w = (ru - layer.cx + 0.5).rem_euclid(1.0) - 0.5;
                        let ax = if (layer.sx - layer.sy).abs() > 1e-3 { layer.sx / layer.sy.max(0.25) } else { 1.0 };
                        let rr = ((du_w * ax).powi(2) + (rv - layer.cy).powi(2)).sqrt() / layer.rad.max(0.02);
                        eff_w * (1.0 - smoothstep(0.96, 1.02, rr))
                    } else if is_sparse_overlay {
                        eff_w * t
                    } else {
                        eff_w
                    };
                    if layer_w <= 1e-4 {
                        continue;
                    }

                    match layer.channel {
                        GraphChannel::All => {
                            if li == 0 && matches!(layer.blend, GraphBlend::Mix) && layer_w >= 0.99 {
                                alb = col;
                                h = lh;
                                rough = target_r;
                                if let Some(lm) = layer.metal {
                                    met = lm;
                                }
                            } else {
                                alb = blend_rgb(alb, col, layer_w, layer.blend);
                                let kw = (layer_w * layer.height_w.abs()).clamp(0.0, 1.0);
                                h = clamp01(lerp_f32(h, lh, kw));
                                rough = clamp01(lerp_f32(rough, target_r, layer_w.min(1.0)));
                                if let Some(lm) = layer.metal {
                                    let mw = if matches!(layer.mask, GraphMask::None) && !matches!(layer.gen, GraphGen::Solid) {
                                        (eff_w * t).min(1.0)
                                    } else {
                                        layer_w.min(1.0)
                                    };
                                    met = clamp01(lerp_f32(met, lm, mw));
                                }
                            }
                        }
                        GraphChannel::Albedo => {
                            if li == 0 && matches!(layer.blend, GraphBlend::Mix) && layer_w >= 0.99 {
                                alb = col;
                            } else {
                                alb = blend_rgb(alb, col, layer_w, layer.blend);
                            }
                        }
                        GraphChannel::Emissive => {
                            // Non-solid emissive layers must modulate emission by `t` so t=0 stays pitch black (no full-surface glow flood!)
                            let em_w = if matches!(layer.gen, GraphGen::Solid) { layer_w } else { (eff_w * t).clamp(0.0, 1.0) };
                            if em_w > 1e-4 {
                                let mode = if matches!(layer.blend, GraphBlend::Mix) && !has_em {
                                    GraphBlend::Add
                                } else {
                                    layer.blend
                                };
                                em = blend_rgb(em, col, em_w, mode);
                                // Lift albedo only along active emissive features so Roblox EmissiveMaskContent*ColorMap glows crisply
                                alb = blend_rgb(alb, col, em_w * 0.72, GraphBlend::Add);
                            }
                        }
                        GraphChannel::Rough => {
                            rough = clamp01(lerp_f32(rough, layer.rough.unwrap_or(t), layer_w.min(1.0)));
                        }
                        GraphChannel::Height => {
                            h = clamp01(h + (t - 0.5) * layer_w * layer.height_w);
                        }
                        GraphChannel::Metal => {
                            let target_m = layer.metal.unwrap_or(t);
                            let mw = if layer.metal.is_some() && matches!(layer.mask, GraphMask::None) && !matches!(layer.gen, GraphGen::Solid) {
                                (eff_w * t).min(1.0)
                            } else {
                                layer_w.min(1.0)
                            };
                            met = clamp01(lerp_f32(met, target_m, mw));
                        }
                    }
                }

                let idx = row + x;
                let p4 = idx * 4;
                unsafe {
                    *hm_base.add(idx) = h;
                    *rgh_base.add(idx) = (clamp01(rough) * 255.0).round() as u8;
                    if has_metal {
                        *met_base.add(idx) = (clamp01(met) * 255.0).round() as u8;
                    }
                    *alb_base.add(p4) = alb[0].round().clamp(0.0, 255.0) as u8;
                    *alb_base.add(p4 + 1) = alb[1].round().clamp(0.0, 255.0) as u8;
                    *alb_base.add(p4 + 2) = alb[2].round().clamp(0.0, 255.0) as u8;
                    *alb_base.add(p4 + 3) = 255;
                    if has_em {
                        *em_base.add(p4) = em[0].round().clamp(0.0, 255.0) as u8;
                        *em_base.add(p4 + 1) = em[1].round().clamp(0.0, 255.0) as u8;
                        *em_base.add(p4 + 2) = em[2].round().clamp(0.0, 255.0) as u8;
                        *em_base.add(p4 + 3) = 255;
                    }
                }
            }
        }
    };

    if size >= 256 {
        crate::pool::parallel_chunks(size, 16, eval_rows);
    } else {
        eval_rows(0, size);
    }

    // Multi-scale Scharr Normal Map from composed heightfield (preserves fine, meso & macro relief across mipmaps!)
    let normal = height_to_normal_multiscale(&height_map, size, size, bump_val, true);

    TextureMaps {
        uid: super::next_texture_uid(),
        width: size as u32,
        height: size as u32,
        albedo,
        roughness,
        normal,
        emissive: if has_em { Some(em_buf) } else { None },
        metallic: if has_metal { Some(met_buf) } else { None },
        nearest: recipe.nearest,
    }
}
