use std::thread;
use crate::math::{Mat4, Vec3};

pub(super) struct ShadowMap {
    size: usize,
    depth: Vec<f32>,
    light_vp: Mat4,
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

pub(super) struct ShadowTri2D {
    sx: [f32; 3],
    sy: [f32; 3],
    sz: [f32; 3],
    inv_a: f32,
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
}

pub(super) fn build_shadow_map(world_tris: &[(Vec3, Vec3, Vec3)], light_dir: Vec3, center: Vec3, radius: f32, size: usize) -> ShadowMap {
    let mut depth = vec![f32::INFINITY; size * size];
    let r = radius.max(2.2) * 1.4;
    let ldir = light_dir.norm();
    let eye = center + ldir * (r * 2.5);
    let up = if ldir.y.abs() > 0.95 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
    let view = Mat4::look_at(eye, center, up);
    let proj = ortho(-r, r, -r, r, 0.1, r * 6.0);
    let light_vp = proj.mul(view);

    let size_f = size as f32;
    let mut proj_tris: Vec<ShadowTri2D> = Vec::with_capacity(world_tris.len());
    for &(p0, p1, p2) in world_tris {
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
        let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as usize;
        let max_y = sy0.max(sy1).max(sy2).ceil().min((size - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y { continue; }

        proj_tris.push(ShadowTri2D {
            sx: [sx0, sx1, sx2], sy: [sy0, sy1, sy2], sz: [c0[2], c1[2], c2[2]],
            inv_a: 1.0 / area, min_x, max_x, min_y, max_y,
        });
    }

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    let rows_per = (size + threads - 1) / threads;
    let ptris_ref = &proj_tris;
    thread::scope(|scope| {
        let mut y0_band = 0usize;
        for band in depth.chunks_mut(rows_per * size) {
            let y_start = y0_band;
            let band_h = band.len() / size;
            let y_end = y_start + band_h;
            y0_band = y_end;
            scope.spawn(move || {
                for t in ptris_ref {
                    if t.max_y < y_start || t.min_y >= y_end { continue; }
                    let py0 = t.min_y.max(y_start);
                    let py1 = t.max_y.min(y_end - 1);
                    let dw0_dx = (t.sy[1] - t.sy[2]) * t.inv_a;
                    let dw1_dx = (t.sy[2] - t.sy[0]) * t.inv_a;
                    let fx0 = t.min_x as f32 + 0.5;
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
                                if z < band[idx] { band[idx] = z; }
                            }
                            w0 += dw0_dx;
                            w1 += dw1_dx;
                        }
                    }
                }
            });
        }
    });
    ShadowMap { size, depth, light_vp }
}

impl ShadowMap {
    #[inline]
    pub(super) fn visibility(&self, wp: Vec3, ndl: f32) -> f32 {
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

