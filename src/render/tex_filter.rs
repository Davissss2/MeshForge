// Analytic Texture Anti-Aliasing & Mipmap Pyramid Filter (0 external deps)
// Eliminates aerial/top-down moire on procedural stone, tile, ashlar & noise textures
// and applies Toksvig-style normal attenuation + roughness widening at high footprints.

use std::sync::{Arc, Mutex, OnceLock};

use crate::math::lerp_f32;
use crate::textures::TextureMaps;

pub(crate) struct MipLevel {
    pub width: u32,
    pub height: u32,
    pub albedo: Vec<u8>,    // RGBA8
    pub roughness: Vec<u8>, // R8
}

pub(crate) struct TexMipChain {
    pub levels: Vec<MipLevel>, // level 0 = 1/2 res, level 1 = 1/4 res, ...
}

impl TexMipChain {
    pub(crate) fn build(tm: &TextureMaps) -> Self {
        let mut levels = Vec::new();
        let mut pw = tm.width as usize;
        let mut ph = tm.height as usize;
        let mut cur_alb = &tm.albedo[..];
        let mut cur_rgh = &tm.roughness[..];

        while pw >= 8 && ph >= 8 && levels.len() < 7 {
            let nw = (pw / 2).max(1);
            let nh = (ph / 2).max(1);
            let mut next_alb = vec![0u8; nw * nh * 4];
            let mut next_rgh = vec![0u8; nw * nh];
            for y in 0..nh {
                let sy0 = (y * 2).min(ph - 1);
                let sy1 = (y * 2 + 1).min(ph - 1);
                for x in 0..nw {
                    let sx0 = (x * 2).min(pw - 1);
                    let sx1 = (x * 2 + 1).min(pw - 1);
                    let i00 = (sy0 * pw + sx0) * 4;
                    let i10 = (sy0 * pw + sx1) * 4;
                    let i01 = (sy1 * pw + sx0) * 4;
                    let i11 = (sy1 * pw + sx1) * 4;
                    let d4 = (y * nw + x) * 4;
                    for c in 0..4 {
                        let sum = cur_alb[i00 + c] as u32
                            + cur_alb[i10 + c] as u32
                            + cur_alb[i01 + c] as u32
                            + cur_alb[i11 + c] as u32;
                        next_alb[d4 + c] = ((sum + 2) >> 2) as u8;
                    }
                    let rsum = cur_rgh[sy0 * pw + sx0] as u32
                        + cur_rgh[sy0 * pw + sx1] as u32
                        + cur_rgh[sy1 * pw + sx0] as u32
                        + cur_rgh[sy1 * pw + sx1] as u32;
                    next_rgh[y * nw + x] = ((rsum + 2) >> 2) as u8;
                }
            }
            levels.push(MipLevel {
                width: nw as u32,
                height: nh as u32,
                albedo: next_alb,
                roughness: next_rgh,
            });
            pw = nw;
            ph = nh;
            let last = levels.last().unwrap();
            cur_alb = &last.albedo[..];
            cur_rgh = &last.roughness[..];
        }
        Self { levels }
    }
    fn byte_size(&self) -> usize {
        self.levels.iter().map(|l| l.albedo.len() + l.roughness.len()).sum()
    }
}

/// Byte-budgeted LRU cache keyed by `Arc::as_ptr(tm)` so shared materials build their mip chain once.
pub(crate) fn get_or_build_mip_chain(tm: &Arc<TextureMaps>) -> Arc<TexMipChain> {
    struct MipLru {
        entries: Vec<((usize, u32, u32, usize), Arc<TexMipChain>, usize)>,
        total_bytes: usize,
        max_bytes: usize,
    }
    let key = (Arc::as_ptr(tm) as usize, tm.width, tm.height, tm.albedo.len());
    static CACHE: OnceLock<Mutex<MipLru>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mb = std::env::var("MESHFORGE_MIP_CACHE_MB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(16)
            .clamp(4, 256);
        Mutex::new(MipLru {
            entries: Vec::with_capacity(16),
            total_bytes: 0,
            max_bytes: mb * 1024 * 1024,
        })
    });
    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.entries.iter().position(|(k, _, _)| *k == key) {
            let entry = guard.entries.remove(pos);
            let arc = Arc::clone(&entry.1);
            guard.entries.push(entry);
            return arc;
        }
    }
    let chain = Arc::new(TexMipChain::build(tm));
    let bytes = chain.byte_size();
    if let Ok(mut guard) = cache.lock() {
        while !guard.entries.is_empty() && (guard.entries.len() >= 16 || guard.total_bytes + bytes > guard.max_bytes) {
            let removed = guard.entries.remove(0);
            guard.total_bytes = guard.total_bytes.saturating_sub(removed.2);
        }
        if bytes <= guard.max_bytes {
            guard.total_bytes += bytes;
            guard.entries.push((key, Arc::clone(&chain), bytes));
        }
    }
    chain
}

#[inline]
fn sample_bilinear_rgba_r(
    albedo: &[u8],
    roughness: &[u8],
    w: u32,
    h: u32,
    u: f32,
    v: f32,
) -> ([f32; 3], f32) {
    const INV255: f32 = 1.0 / 255.0;
    let uu = (u - u.floor()) * w as f32;
    let vv = (1.0 - v - (1.0 - v).floor()) * h as f32;
    let x0f = uu.floor();
    let y0f = vv.floor();
    let x0 = (x0f as u32) % w;
    let y0 = (y0f as u32) % h;
    let x1 = if x0 + 1 == w { 0 } else { x0 + 1 };
    let y1 = if y0 + 1 == h { 0 } else { y0 + 1 };
    let fx = uu - x0f;
    let fy = vv - y0f;
    let ws = w as usize;
    let i00 = (y0 as usize * ws + x0 as usize) * 4;
    let i10 = (y0 as usize * ws + x1 as usize) * 4;
    let i01 = (y1 as usize * ws + x0 as usize) * 4;
    let i11 = (y1 as usize * ws + x1 as usize) * 4;
    let rgb = [
        lerp_f32(lerp_f32(albedo[i00] as f32, albedo[i10] as f32, fx), lerp_f32(albedo[i01] as f32, albedo[i11] as f32, fx), fy) * INV255,
        lerp_f32(lerp_f32(albedo[i00 + 1] as f32, albedo[i10 + 1] as f32, fx), lerp_f32(albedo[i01 + 1] as f32, albedo[i11 + 1] as f32, fx), fy) * INV255,
        lerp_f32(lerp_f32(albedo[i00 + 2] as f32, albedo[i10 + 2] as f32, fx), lerp_f32(albedo[i01 + 2] as f32, albedo[i11 + 2] as f32, fx), fy) * INV255,
    ];
    let r = lerp_f32(
        lerp_f32(roughness[i00 >> 2] as f32, roughness[i10 >> 2] as f32, fx),
        lerp_f32(roughness[i01 >> 2] as f32, roughness[i11 >> 2] as f32, fx),
        fy,
    ) * INV255;
    (rgb, r)
}

/// Trilinear filtered albedo (sRGB 0..1) and roughness (0..1) at continuous `lod >= 0.0`.
#[inline]
pub(crate) fn sample_trilinear_rgb_r(
    tm: &TextureMaps,
    mips: Option<&TexMipChain>,
    u: f32,
    v: f32,
    lod: f32,
) -> ([f32; 3], f32) {
    if lod <= 0.12 {
        return sample_bilinear_rgba_r(&tm.albedo, &tm.roughness, tm.width, tm.height, u, v);
    }
    let Some(chain) = mips else {
        return sample_bilinear_rgba_r(&tm.albedo, &tm.roughness, tm.width, tm.height, u, v);
    };
    if chain.levels.is_empty() {
        return sample_bilinear_rgba_r(&tm.albedo, &tm.roughness, tm.width, tm.height, u, v);
    }
    let max_lod = chain.levels.len() as f32;
    let clamped = lod.clamp(0.0, max_lod);
    let l0 = clamped.floor() as usize;
    let l1 = (l0 + 1).min(chain.levels.len());
    let frac = clamped - l0 as f32;

    let (c0, r0) = if l0 == 0 {
        sample_bilinear_rgba_r(&tm.albedo, &tm.roughness, tm.width, tm.height, u, v)
    } else {
        let lv = &chain.levels[l0 - 1];
        sample_bilinear_rgba_r(&lv.albedo, &lv.roughness, lv.width, lv.height, u, v)
    };
    if l1 == l0 || frac < 0.01 {
        return (c0, r0);
    }
    let lv1 = &chain.levels[l1 - 1];
    let (c1, r1) = sample_bilinear_rgba_r(&lv1.albedo, &lv1.roughness, lv1.width, lv1.height, u, v);
    (
        [
            lerp_f32(c0[0], c1[0], frac),
            lerp_f32(c0[1], c1[1], frac),
            lerp_f32(c0[2], c1[2], frac),
        ],
        lerp_f32(r0, r1, frac),
    )
}

/// Compute screen-space texel footprint (texels per screen pixel) from projected triangle UV gradients.
#[inline]
pub(crate) fn tri_uv_texel_footprint(
    sx: [f32; 3],
    sy: [f32; 3],
    inv_area: f32,
    uv: [[f32; 2]; 3],
    uv_scale: [f32; 2],
    tex_w: u32,
    tex_h: u32,
) -> f32 {
    let dw0_dx = (sy[1] - sy[2]) * inv_area;
    let dw1_dx = (sy[2] - sy[0]) * inv_area;
    let dw2_dx = -dw0_dx - dw1_dx;

    let dw0_dy = (sx[2] - sx[1]) * inv_area;
    let dw1_dy = (sx[0] - sx[2]) * inv_area;
    let dw2_dy = -dw0_dy - dw1_dy;

    let du_dx = (uv[0][0] * dw0_dx + uv[1][0] * dw1_dx + uv[2][0] * dw2_dx) * uv_scale[0] * tex_w as f32;
    let dv_dx = (uv[0][1] * dw0_dx + uv[1][1] * dw1_dx + uv[2][1] * dw2_dx) * uv_scale[1] * tex_h as f32;
    let du_dy = (uv[0][0] * dw0_dy + uv[1][0] * dw1_dy + uv[2][0] * dw2_dy) * uv_scale[0] * tex_w as f32;
    let dv_dy = (uv[0][1] * dw0_dy + uv[1][1] * dw1_dy + uv[2][1] * dw2_dy) * uv_scale[1] * tex_h as f32;

    let rx = du_dx.hypot(dv_dx);
    let ry = du_dy.hypot(dv_dy);
    rx.max(ry).clamp(0.0, 256.0)
}

/// Compute screen-space texel footprint for triplanar world-projected procedural textures.
#[inline]
pub(crate) fn triplanar_texel_footprint(
    cam_dist: f32,
    tan_half_fov: f32,
    ortho: bool,
    ortho_half_h: f32,
    inv_h_f: f32,
    ndv: f32,
    uv_scale: [f32; 2],
    tex_w: u32,
    tex_h: u32,
) -> f32 {
    let world_per_px = if ortho {
        2.0 * ortho_half_h * inv_h_f
    } else {
        2.0 * cam_dist.max(0.05) * tan_half_fov * inv_h_f
    };
    let graze = (1.0 / ndv.max(0.24)).min(3.5);
    let su = uv_scale[0] * 0.5 * tex_w as f32;
    let sv = uv_scale[1] * 0.5 * tex_h as f32;
    (world_per_px * graze * su.max(sv)).clamp(0.0, 256.0)
}

/// Bump attenuation factor `[0.0..1.0]` & roughness boost from texel footprint (prevents distant sparkle/moire).
#[inline]
pub(crate) fn footprint_bump_and_rough(footprint: f32, bump_scale: f32) -> (f32, f32) {
    let excess = (footprint - 1.0).max(0.0);
    let bump_atten = (1.0 / (1.0 + excess * 0.52)).clamp(0.04, 1.0);
    let rough_add = ((1.0 - bump_atten) * bump_scale.clamp(0.0, 2.0) * 0.20).min(0.28);
    (bump_atten, rough_add)
}
