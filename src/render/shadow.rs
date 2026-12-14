use crate::math::{lerp_f32, Mat4, Vec3};
use crate::pool::{parallel_for_chunks_mut, pool_threads};
use super::PreparedMat;

pub(crate) struct ShadowTri {
    pub p: [Vec3; 3],
    pub uv: [[f32; 2]; 3],
    pub mat_idx: usize,
}

pub(crate) struct ShadowCascade {
    pub(crate) size: usize,
    pub(crate) depth: Vec<f32>,
    pub(crate) light_vp: Mat4,
    pub(crate) radius: f32,
    pub(crate) depth_range: f32,
    pub(crate) texel_world: f32,
}

pub(crate) struct ShadowMap {
    pub(crate) cascades: Vec<ShadowCascade>,
    light_dir: Vec3,
}

pub(super) fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
    Mat4 {
        m: [
            2.0 / (r - l), 0.0, 0.0, 0.0,
            0.0, 2.0 / (t - b), 0.0, 0.0,
            0.0, 0.0, -2.0 / (f - n), 0.0,
            -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1.0,
        ],
    }
}

struct ShadowTri2D {
    sx: [f32; 3],
    sy: [f32; 3],
    sz: [f32; 3],
    uv: [[f32; 2]; 3],
    inv_a: f32,
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
    mat_idx: usize,
    has_alpha_test: bool,
}

fn build_cascade(
    world_tris: &[ShadowTri],
    mats: &[PreparedMat],
    ldir: Vec3,
    raw_center: Vec3,
    radius: f32,
    depth_half_span: f32,
    size: usize,
) -> ShadowCascade {
    let size = size.clamp(128, 2048);
    let r = radius.max(2.2);
    let texel_world = (2.0 * r) / size as f32;
    let up = if ldir.y.abs() > 0.95 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let light_right = up.cross(ldir).norm();
    let light_up = ldir.cross(light_right).norm();

    // Snap cascade center to light-space texel grid to prevent shadow swimming during camera motion
    let cx_l = (raw_center.dot(light_right) / texel_world).floor() * texel_world;
    let cy_l = (raw_center.dot(light_up) / texel_world).floor() * texel_world;
    let cz_l = raw_center.dot(ldir);
    let center = light_right * cx_l + light_up * cy_l + ldir * cz_l;

    let z_half = depth_half_span.max(r * 2.2);
    let z_near = 0.1f32;
    let z_far = z_near + z_half * 2.2;
    let eye = center + ldir * (z_half * 1.1 + z_near);
    let view = Mat4::look_at(eye, center, up);
    let proj = ortho(-r, r, -r, r, z_near, z_far);
    let light_vp = proj.mul(view);
    let depth_range = (z_far - z_near).max(1.0);

    let size_f = size as f32;
    let mut proj_tris: Vec<ShadowTri2D> = Vec::with_capacity(world_tris.len().min(65536));
    for st in world_tris {
        let p0 = st.p[0];
        let p1 = st.p[1];
        let p2 = st.p[2];
        let c0 = light_vp.transform_vec4(p0.x, p0.y, p0.z, 1.0);
        let c1 = light_vp.transform_vec4(p1.x, p1.y, p1.z, 1.0);
        let c2 = light_vp.transform_vec4(p2.x, p2.y, p2.z, 1.0);
        let sx0 = (c0[0] * 0.5 + 0.5) * size_f;
        let sy0 = (0.5 - c0[1] * 0.5) * size_f;
        let sx1 = (c1[0] * 0.5 + 0.5) * size_f;
        let sy1 = (0.5 - c1[1] * 0.5) * size_f;
        let sx2 = (c2[0] * 0.5 + 0.5) * size_f;
        let sy2 = (0.5 - c2[1] * 0.5) * size_f;

        if sx0.max(sx1).max(sx2) < 0.0 || sx0.min(sx1).min(sx2) >= size_f { continue; }
        if sy0.max(sy1).max(sy2) < 0.0 || sy0.min(sy1).min(sy2) >= size_f { continue; }

        let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
        if area.abs() < 1e-4 { continue; }

        let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as usize;
        let max_x = sx0.max(sx1).max(sx2).ceil().min((size - 1) as f32) as usize;
        let min_y = sy0.min(sy1).sy_min_clamp(sy2, size);
        let max_y = sy0.max(sy1).max(sy2).ceil().min((size - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y { continue; }

        let has_alpha_test = mats
            .get(st.mat_idx)
            .map(|m| m.alpha_test > 0.005 && m.tex.is_some())
            .unwrap_or(false);

        proj_tris.push(ShadowTri2D {
            sx: [sx0, sx1, sx2],
            sy: [sy0, sy1, sy2],
            sz: [c0[2], c1[2], c2[2]],
            uv: st.uv,
            inv_a: 1.0 / area,
            min_x,
            max_x,
            min_y,
            max_y,
            mat_idx: st.mat_idx,
            has_alpha_test,
        });
    }

    let mut depth = vec![f32::INFINITY; size * size];
    let threads = pool_threads().clamp(1, 16);
    let rows_per = (size + threads - 1) / threads;
    let ptris_ref = &proj_tris;
    parallel_for_chunks_mut(&mut depth, rows_per * size, |bi, band| {
        let y_start = bi * rows_per;
        let band_h = band.len() / size;
        let y_end = y_start + band_h;
        for t in ptris_ref {
            if t.max_y < y_start || t.min_y >= y_end { continue; }
            let py0 = t.min_y.max(y_start);
            let py1 = t.max_y.min(y_end - 1);
            let dw0_dx = (t.sy[1] - t.sy[2]) * t.inv_a;
            let dw1_dx = (t.sy[2] - t.sy[0]) * t.inv_a;
            let fx0 = t.min_x as f32 + 0.5;
            let alpha_info = if t.has_alpha_test {
                mats.get(t.mat_idx).and_then(|m| {
                    m.tex.as_ref().map(|tm| (tm.as_ref(), m.uv_scale, (m.alpha_test * 255.0).round() as u8))
                })
            } else {
                None
            };
            for py in py0..=py1 {
                let fy = py as f32 + 0.5;
                let mut w0 = ((t.sx[1] - fx0) * (t.sy[2] - fy) - (t.sx[2] - fx0) * (t.sy[1] - fy)) * t.inv_a;
                let mut w1 = ((t.sx[2] - fx0) * (t.sy[0] - fy) - (t.sx[0] - fx0) * (t.sy[2] - fy)) * t.inv_a;
                let row_off = (py - y_start) * size;
                for px in t.min_x..=t.max_x {
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                        let z = w0 * t.sz[0] + w1 * t.sz[1] + w2 * t.sz[2];
                        let idx = row_off + px;
                        if z < band[idx] {
                            let mut pass = true;
                            if let Some((tm, uvs, a_thr)) = alpha_info {
                                let u = (t.uv[0][0] * w0 + t.uv[1][0] * w1 + t.uv[2][0] * w2) * uvs[0];
                                let v = (t.uv[0][1] * w0 + t.uv[1][1] * w1 + t.uv[2][1] * w2) * uvs[1];
                                let uu = (u - u.floor()) * tm.width as f32;
                                let vv = (1.0 - v - (1.0 - v).floor()) * tm.height as f32;
                                let tx = (uu as u32).min(tm.width.saturating_sub(1)) as usize;
                                let ty = (vv as u32).min(tm.height.saturating_sub(1)) as usize;
                                let a = tm.albedo[(ty * tm.width as usize + tx) * 4 + 3];
                                if a < a_thr {
                                    pass = false;
                                }
                            }
                            if pass {
                                band[idx] = z;
                            }
                        }
                    }
                    w0 += dw0_dx;
                    w1 += dw1_dx;
                }
            }
        }
    });

    ShadowCascade {
        size,
        depth,
        light_vp,
        radius: r,
        depth_range,
        texel_world,
    }
}

trait SyClamp {
    fn sy_min_clamp(self, sy2: f32, size: usize) -> usize;
}
impl SyClamp for f32 {
    #[inline(always)]
    fn sy_min_clamp(self, sy2: f32, size: usize) -> usize {
        self.min(sy2).floor().clamp(0.0, (size - 1) as f32) as usize
    }
}

/// Build 1-cascade (compact scene) or 3-cascade CSM (large worlds 25m / 95m / 320m+) shadow maps.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_csm_shadow_map(
    world_tris: &[ShadowTri],
    mats: &[PreparedMat],
    light_dir: Vec3,
    scene_center: Vec3,
    scene_radius: f32,
    cam_pos: Vec3,
    cam_tgt: Vec3,
    is_ortho: bool,
    base_size: usize,
) -> ShadowMap {
    let ldir = light_dir.norm();
    let srad = scene_radius.max(2.2);

    // Compact studio/character/prop scenes: 1 tightly fitted cascade
    if srad <= 26.0 || is_ortho {
        let r = srad * 1.25;
        let c0 = build_cascade(world_tris, mats, ldir, scene_center, r, r * 2.1, base_size);
        return ShadowMap {
            cascades: vec![c0],
            light_dir: ldir,
        };
    }

    // Large world / city / environment: 3-cascade CSM (near architectural -> mid district -> full panoramic)
    let cam_vec = cam_tgt - cam_pos;
    let cam_dist = cam_vec.len().max(1.0);
    let cam_fwd = cam_vec * (1.0 / cam_dist);
    let near_focus = if cam_dist <= 45.0 {
        cam_pos + cam_fwd * (cam_dist * 0.52).clamp(6.0, 22.0)
    } else {
        cam_tgt
    };
    let mid_focus = near_focus * 0.65 + scene_center * 0.35;

    let r0 = 25.0f32.min(srad * 0.42).max(14.0);
    let r1 = 95.0f32.min(srad * 0.85).max(r0 * 2.2);
    let r2 = (srad * 1.18).max(r1 * 1.45).max(180.0);

    let depth_half = (srad * 1.35).max(r2 * 1.15);
    let sz0 = base_size.clamp(384, 2048);
    let sz1 = ((base_size * 3) / 4).clamp(384, 1536);
    let sz2 = ((base_size * 3) / 4).clamp(384, 1536);

    let c0 = build_cascade(world_tris, mats, ldir, near_focus, r0, depth_half, sz0);
    let c1 = build_cascade(world_tris, mats, ldir, mid_focus, r1, depth_half, sz1);
    let c2 = build_cascade(world_tris, mats, ldir, scene_center, r2, depth_half, sz2);

    ShadowMap {
        cascades: vec![c0, c1, c2],
        light_dir: ldir,
    }
}

impl ShadowCascade {
    /// Sample cascade with texel-scaled normal-offset bias + PCSS blocker-aware soft PCF.
    #[inline]
    fn sample_vis(&self, wp: Vec3, wn: Vec3, ndl: f32, ldir: Vec3) -> Option<(f32, f32)> {
        const POISSON9: [(f32, f32); 9] = [
            (0.0, 0.0),
            (-0.942, -0.399),
            (0.946, -0.769),
            (0.125, 0.923),
            (-0.816, 0.558),
            (0.767, 0.317),
            (-0.094, -0.926),
            (-0.432, 0.218),
            (0.412, -0.354),
        ];

        // Normal-offset bias scaled by cascade texel size (eliminates peter-panning & acne simultaneously)
        let sin_theta = (1.0 - ndl.clamp(0.0, 1.0) * ndl.clamp(0.0, 1.0)).max(0.0).sqrt();
        let n_off = self.texel_world * (0.55 + 1.15 * sin_theta).min(1.85);
        let l_off = self.texel_world * 0.22;
        let wp_b = wp + wn * n_off + ldir * l_off;

        let c = self.light_vp.transform_vec4(wp_b.x, wp_b.y, wp_b.z, 1.0);
        let u = c[0] * 0.5 + 0.5;
        let v = 0.5 - c[1] * 0.5;
        let edge = u.min(1.0 - u).min(v).min(1.0 - v);
        if edge <= 0.015 {
            return None;
        }
        if c[2] < -1.0 || c[2] > 1.0 {
            return Some((1.0, edge));
        }

        let sf = self.size as f32;
        let cx = u * sf;
        let cy = v * sf;
        let max_i = (self.size - 1) as f32;

        // Tiny world-scaled NDC epsilon (strictly proportional to texel / depth_range, never > 0.002!)
        let eps_ndc = ((self.texel_world * 0.35) / self.depth_range).clamp(0.00012, 0.0020);
        let z_ref = c[2] - eps_ndc;

        let h = (wp.x * 12.9898 + wp.y * 78.233 + wp.z * 37.719).sin() * 43758.547;
        let ang = (h - h.floor()) * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();

        // Phase 1: 4-tap blocker search & early-out
        let search_rad = 1.65f32;
        let mut lit = 0u32;
        let mut blocker_sum = 0.0f32;
        let mut blocker_cnt = 0u32;
        for &(ox, oy) in &POISSON9[..4] {
            let rx = (ox * ca - oy * sa) * search_rad;
            let ry = (ox * sa + oy * ca) * search_rad;
            let x = (cx + rx).round().clamp(0.0, max_i) as usize;
            let y = (cy + ry).round().clamp(0.0, max_i) as usize;
            let d = self.depth[y * self.size + x];
            if z_ref <= d {
                lit += 1;
            } else if d.is_finite() {
                blocker_sum += d;
                blocker_cnt += 1;
            }
        }
        if lit == 4 {
            return Some((1.0, edge));
        }

        // Phase 2: PCSS penumbra estimation (tight contact shadows at base, soft penumbra at distance)
        let penumbra = if blocker_cnt > 0 {
            let avg_b = blocker_sum / blocker_cnt as f32;
            let dist_w = ((z_ref - avg_b).max(0.0) * 0.5) * self.depth_range;
            (0.95 + (dist_w / self.texel_world.max(0.01)) * 0.045).clamp(1.0, 2.85)
        } else {
            1.65
        };

        for &(ox, oy) in &POISSON9[4..] {
            let rx = (ox * ca - oy * sa) * penumbra;
            let ry = (ox * sa + oy * ca) * penumbra;
            let x = (cx + rx).round().clamp(0.0, max_i) as usize;
            let y = (cy + ry).round().clamp(0.0, max_i) as usize;
            if z_ref <= self.depth[y * self.size + x] {
                lit += 1;
            }
        }
        let vis = 0.16 + 0.84 * (lit as f32 * (1.0 / 9.0));
        Some((vis, edge))
    }
}

impl ShadowMap {
    #[allow(dead_code)]
    pub(crate) fn cascade_count(&self) -> usize {
        self.cascades.len()
    }

    #[inline]
    pub(super) fn visibility(&self, wp: Vec3, ndl: f32) -> f32 {
        self.visibility_n(wp, Vec3::new(0.0, 1.0, 0.0), ndl)
    }

    /// Evaluate CSM visibility using finest covering cascade with smooth border blending.
    #[inline]
    pub(crate) fn visibility_n(&self, wp: Vec3, wn: Vec3, ndl: f32) -> f32 {
        let n = self.cascades.len();
        for (i, casc) in self.cascades.iter().enumerate() {
            if let Some((vis, edge)) = casc.sample_vis(wp, wn, ndl, self.light_dir) {
                if edge < 0.08 && i + 1 < n {
                    if let Some((vis_next, _)) = self.cascades[i + 1].sample_vis(wp, wn, ndl, self.light_dir) {
                        let t = ((edge - 0.015) / 0.065).clamp(0.0, 1.0);
                        return lerp_f32(vis_next, vis, t);
                    }
                }
                return vis;
            }
        }
        1.0
    }
}
