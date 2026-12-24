// Clean-room 2D Jos Stam Stable Fluids Solver & Flipbook Atlas Generator (0 external deps)
// Semi-Lagrangian advection, Gauss-Seidel pressure projection, vorticity confinement,
// thermal buoyancy, fuel/temperature combustion, and parallel albedo/normal/motion-vector baking.

use std::sync::Mutex;

use crate::textures::encode_png;
use super::eval::{srgb_lut, tonemap_u8_lut};

#[derive(Clone, Copy, PartialEq, Eq)]
enum FluidPreset {
    Fire,
    Smoke,
    Explosion,
    Plasma,
}

impl FluidPreset {
    fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "smoke" | "cloud" | "steam" => Self::Smoke,
            "explosion" | "blast" | "detonation" | "boom" => Self::Explosion,
            "plasma" | "energy" | "vortex" | "magic" => Self::Plasma,
            _ => Self::Fire,
        }
    }
}

struct FluidSolver2D {
    n: usize,
    u: Vec<f32>,
    v: Vec<f32>,
    u0: Vec<f32>,
    v0: Vec<f32>,
    dens: Vec<f32>,
    temp: Vec<f32>,
    fuel: Vec<f32>,
    scratch: Vec<f32>,
}

struct FluidSnapshot {
    dens: Vec<f32>,
    temp: Vec<f32>,
    u: Vec<f32>,
    v: Vec<f32>,
}

#[inline]
fn hash_f32(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(73856093) ^ b.wrapping_mul(19349663) ^ 0x9e3779b9;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl FluidSolver2D {
    fn new(n: usize) -> Self {
        let len = n * n;
        Self {
            n,
            u: vec![0.0; len],
            v: vec![0.0; len],
            u0: vec![0.0; len],
            v0: vec![0.0; len],
            dens: vec![0.0; len],
            temp: vec![0.0; len],
            fuel: vec![0.0; len],
            scratch: vec![0.0; len],
        }
    }

    // b: 0=Neumann copy, 1=flip X walls (u), 2=flip Y walls (v), 3=open zero boundary (scalars)
    fn set_bnd(n: usize, b: u8, f: &mut [f32]) {
        for i in 1..(n - 1) {
            f[i] = match b { 2 => -f[n + i], 3 => 0.0, _ => f[n + i] };
            f[(n - 1) * n + i] = match b { 2 => -f[(n - 2) * n + i], 3 => 0.0, _ => f[(n - 2) * n + i] };
            f[i * n] = match b { 1 => -f[i * n + 1], 3 => 0.0, _ => f[i * n + 1] };
            f[i * n + (n - 1)] = match b { 1 => -f[i * n + (n - 2)], 3 => 0.0, _ => f[i * n + (n - 2)] };
        }
        f[0] = 0.5 * (f[1] + f[n]);
        f[n - 1] = 0.5 * (f[n - 2] + f[2 * n - 1]);
        f[(n - 1) * n] = 0.5 * (f[(n - 2) * n] + f[(n - 1) * n + 1]);
        f[n * n - 1] = 0.5 * (f[n * n - 2] + f[(n - 1) * n - 1]);
    }

    fn advect(n: usize, b: u8, dst: &mut [f32], src: &[f32], u: &[f32], v: &[f32], dt: f32) {
        let scale = dt * (n as f32 - 2.0);
        let max_c = n as f32 - 1.5;
        for y in 1..(n - 1) {
            let row = y * n;
            for x in 1..(n - 1) {
                let i = row + x;
                let bx = (x as f32 - scale * u[i]).clamp(0.5, max_c);
                let by = (y as f32 - scale * v[i]).clamp(0.5, max_c);
                let x0 = bx.floor() as usize;
                let y0 = by.floor() as usize;
                let sx = bx - x0 as f32;
                let sy = by - y0 as f32;
                let r0 = y0 * n;
                let r1 = (y0 + 1) * n;
                dst[i] = lerp(
                    lerp(src[r0 + x0], src[r0 + x0 + 1], sx),
                    lerp(src[r1 + x0], src[r1 + x0 + 1], sx),
                    sy,
                );
            }
        }
        Self::set_bnd(n, b, dst);
    }

    fn project(n: usize, u: &mut [f32], v: &mut [f32], p: &mut [f32], div: &mut [f32]) {
        let inv_h = n as f32 - 2.0;
        let h = 1.0 / inv_h;
        for y in 1..(n - 1) {
            let row = y * n;
            for x in 1..(n - 1) {
                let i = row + x;
                div[i] = -0.5 * h * (u[i + 1] - u[i - 1] + v[i + n] - v[i - n]);
                p[i] = 0.0;
            }
        }
        Self::set_bnd(n, 0, div);
        Self::set_bnd(n, 0, p);

        for _ in 0..18 {
            for y in 1..(n - 1) {
                let row = y * n;
                for x in 1..(n - 1) {
                    let i = row + x;
                    p[i] = (div[i] + p[i - 1] + p[i + 1] + p[i - n] + p[i + n]) * 0.25;
                }
            }
            Self::set_bnd(n, 0, p);
        }

        for y in 1..(n - 1) {
            let row = y * n;
            for x in 1..(n - 1) {
                let i = row + x;
                u[i] -= 0.5 * (p[i + 1] - p[i - 1]) * inv_h;
                v[i] -= 0.5 * (p[i + n] - p[i - n]) * inv_h;
            }
        }
        Self::set_bnd(n, 1, u);
        Self::set_bnd(n, 2, v);
    }

    fn apply_vorticity_confinement(&mut self, eps: f32, dt: f32) {
        if eps <= 1e-4 { return; }
        let n = self.n;
        let inv_h = n as f32 - 2.0;
        let scale = dt * eps / inv_h;
        self.scratch.fill(0.0);
        for y in 1..(n - 1) {
            let row = y * n;
            for x in 1..(n - 1) {
                let i = row + x;
                self.scratch[i] = 0.5 * ((self.v[i + 1] - self.v[i - 1]) - (self.u[i + n] - self.u[i - n])) * inv_h;
            }
        }
        for y in 2..(n - 2) {
            let row = y * n;
            for x in 2..(n - 2) {
                let i = row + x;
                let gx = 0.5 * (self.scratch[i + 1].abs() - self.scratch[i - 1].abs());
                let gy = 0.5 * (self.scratch[i + n].abs() - self.scratch[i - n].abs());
                let inv_len = 1.0 / ((gx * gx + gy * gy).sqrt() + 1e-5);
                let w = self.scratch[i] * scale;
                self.u[i] += gy * inv_len * w;
                self.v[i] -= gx * inv_len * w;
            }
        }
    }

    fn apply_buoyancy_and_combustion(&mut self, preset: FluidPreset, dt: f32) {
        let (buoy_t, weight_d, burn_rate, cool_rate, damp_d, damp_v) = match preset {
            FluidPreset::Fire => (1.85, 0.12, 4.2, 2.35, 0.92, 0.992),
            FluidPreset::Smoke => (0.95, 0.18, 0.0, 1.40, 0.975, 0.994),
            FluidPreset::Explosion => (1.25, 0.14, 5.5, 2.10, 0.975, 0.982),
            FluidPreset::Plasma => (0.15, 0.00, 2.4, 1.35, 0.94, 0.988),
        };
        let n = self.n;
        for y in 1..(n - 1) {
            let row = y * n;
            for x in 1..(n - 1) {
                let i = row + x;
                if burn_rate > 0.0 && self.fuel[i] > 0.02 {
                    let burned = (self.fuel[i] * burn_rate * dt).min(self.fuel[i]);
                    self.fuel[i] -= burned;
                    self.temp[i] = (self.temp[i] + burned * 2.4).min(2.6);
                    self.dens[i] = (self.dens[i] + burned * 0.65).min(2.2);
                }
                // Upward thermal buoyancy points toward -Y in image coordinates
                let f_y = -buoy_t * self.temp[i] + weight_d * self.dens[i];
                self.u[i] = (self.u[i] * damp_v).clamp(-5.5, 5.5);
                self.v[i] = ((self.v[i] + f_y * dt) * damp_v).clamp(-5.5, 5.5);
                let cool = cool_rate * dt * (0.45 + 0.55 * self.temp[i]);
                self.temp[i] = (self.temp[i] - cool * self.temp[i]).max(0.0);
                self.dens[i] = (self.dens[i] * damp_d).max(0.0);
            }
        }
    }

    fn inject_sources(&mut self, preset: FluidPreset, step: usize, total_steps: usize, dt: f32) {
        let n = self.n;
        let inv_n = 1.0 / n as f32;
        let t = step as f32 * dt;
        let progress = step as f32 / total_steps.max(1) as f32;
        let step_u = step as u32;

        match preset {
            FluidPreset::Fire | FluidPreset::Smoke => {
                let is_fire = preset == FluidPreset::Fire;
                let cx = 0.5 + if is_fire {
                    (t * 3.7).sin() * 0.045 + (t * 7.3).cos() * 0.02
                } else {
                    (t * 2.3).sin() * 0.06
                };
                let cy = if is_fire { 0.80 } else { 0.82 };
                let rad = if is_fire { 0.135 } else { 0.14 };
                let r2 = rad * rad;
                for y in 1..(n - 1) {
                    let dy = (y as f32 + 0.5) * inv_n - cy;
                    if dy.abs() > rad * 1.5 { continue; }
                    let row = y * n;
                    for x in 1..(n - 1) {
                        let dx = (x as f32 + 0.5) * inv_n - cx;
                        let d2 = dx * dx + dy * dy;
                        if d2 >= r2 { continue; }
                        let w = (1.0 - (d2 / r2).sqrt()).powf(if is_fire { 1.3 } else { 1.2 });
                        let j = 0.72 + 0.56 * hash_f32((x as u32).wrapping_add(step_u.wrapping_mul(17)), y as u32);
                        let i = row + x;
                        if is_fire {
                            self.fuel[i] = (self.fuel[i] + w * j * 3.2 * dt).min(1.8);
                            self.temp[i] = (self.temp[i] + w * j * 2.8 * dt).min(2.4);
                            self.dens[i] = (self.dens[i] + w * 0.75 * dt).min(1.6);
                            self.u[i] += ((t * 5.2 + dx * 18.0).sin() * 0.55 + (j - 1.0) * 0.8) * w * dt * 3.0;
                            self.v[i] -= (1.55 + 0.45 * j) * w * dt * 4.5;
                        } else {
                            self.dens[i] = (self.dens[i] + w * j * 3.0 * dt).min(2.0);
                            self.temp[i] = (self.temp[i] + w * 0.9 * dt).min(1.0);
                            self.u[i] += ((t * 3.4).cos() * 0.75 + (j - 1.0) * 0.9) * w * dt * 2.5;
                            self.v[i] -= (1.20 + 0.30 * j) * w * dt * 3.5;
                        }
                    }
                }
            }
            FluidPreset::Explosion => {
                if progress >= 0.24 { return; }
                let burst = 1.0 - progress / 0.24;
                let rad = 0.13 + progress * 0.22;
                for y in 1..(n - 1) {
                    let dy = (y as f32 + 0.5) * inv_n - 0.56;
                    let row = y * n;
                    for x in 1..(n - 1) {
                        let dx = (x as f32 + 0.5) * inv_n - 0.50;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist >= rad { continue; }
                        let w = (1.0 - dist / rad).powf(0.85) * burst;
                        let j = 0.7 + 0.6 * hash_f32((x as u32).wrapping_add(step_u.wrapping_mul(29)), (y as u32).wrapping_mul(7));
                        let i = row + x;
                        self.fuel[i] = (self.fuel[i] + w * j * 5.2 * dt).min(2.2);
                        self.temp[i] = (self.temp[i] + w * j * 6.0 * dt).min(2.6);
                        self.dens[i] = (self.dens[i] + w * 3.2 * dt).min(2.2);
                        let inv_d = 1.0 / dist.max(0.02);
                        let kick = 3.4 * burst * j * w * dt * 6.0;
                        self.u[i] += dx * inv_d * kick;
                        self.v[i] += (dy * inv_d - 0.35) * kick;
                    }
                }
            }
            FluidPreset::Plasma => {
                let ang = t * 2.8;
                let jets = [(0.5 + ang.cos() * 0.17, 0.5 + ang.sin() * 0.17), (0.5 - ang.cos() * 0.17, 0.5 - ang.sin() * 0.17)];
                let r2 = 0.12 * 0.12;
                for y in 1..(n - 1) {
                    let ny = (y as f32 + 0.5) * inv_n;
                    let row = y * n;
                    for x in 1..(n - 1) {
                        let nx = (x as f32 + 0.5) * inv_n;
                        let i = row + x;
                        let (rx, ry) = (nx - 0.5, ny - 0.5);
                        let rr = (rx * rx + ry * ry).sqrt();
                        if rr > 0.02 && rr < 0.44 {
                            let sw = (1.0 - rr / 0.44) * 1.45 * dt;
                            self.u[i] += (-ry / rr - rx * 0.35) * sw;
                            self.v[i] += (rx / rr - ry * 0.35) * sw;
                        }
                        for &(jx, jy) in &jets {
                            let d2 = (nx - jx).powi(2) + (ny - jy).powi(2);
                            if d2 < r2 {
                                let w = (1.0 - (d2 / r2).sqrt()).powf(1.2);
                                let j = 0.75 + 0.5 * hash_f32((x as u32).wrapping_add(step_u.wrapping_mul(17)), y as u32);
                                self.fuel[i] = (self.fuel[i] + w * j * 2.8 * dt).min(1.6);
                                self.temp[i] = (self.temp[i] + w * j * 3.0 * dt).min(2.2);
                                self.dens[i] = (self.dens[i] + w * 1.6 * dt).min(1.6);
                            }
                        }
                    }
                }
            }
        }
    }

    fn step(&mut self, preset: FluidPreset, step_idx: usize, total_steps: usize, dt: f32) {
        self.inject_sources(preset, step_idx, total_steps, dt);
        self.apply_buoyancy_and_combustion(preset, dt);
        let vort_eps = match preset {
            FluidPreset::Fire => 3.4,
            FluidPreset::Smoke => 4.0,
            FluidPreset::Explosion => 3.8,
            FluidPreset::Plasma => 4.6,
        };
        self.apply_vorticity_confinement(vort_eps, dt);

        let n = self.n;
        Self::project(n, &mut self.u, &mut self.v, &mut self.u0, &mut self.v0);

        Self::advect(n, 1, &mut self.u0, &self.u, &self.u, &self.v, dt);
        Self::advect(n, 2, &mut self.v0, &self.v, &self.u, &self.v, dt);
        std::mem::swap(&mut self.u, &mut self.u0);
        std::mem::swap(&mut self.v, &mut self.v0);
        Self::project(n, &mut self.u, &mut self.v, &mut self.u0, &mut self.v0);

        Self::advect(n, 3, &mut self.scratch, &self.dens, &self.u, &self.v, dt);
        std::mem::swap(&mut self.dens, &mut self.scratch);
        Self::advect(n, 3, &mut self.scratch, &self.temp, &self.u, &self.v, dt);
        std::mem::swap(&mut self.temp, &mut self.scratch);
        Self::advect(n, 3, &mut self.scratch, &self.fuel, &self.u, &self.v, dt);
        std::mem::swap(&mut self.fuel, &mut self.scratch);
    }

    fn capture(&self) -> FluidSnapshot {
        FluidSnapshot {
            dens: self.dens.clone(),
            temp: self.temp.clone(),
            u: self.u.clone(),
            v: self.v.clone(),
        }
    }
}

#[inline]
fn sample_bilinear(field: &[f32], n: usize, u: f32, v: f32) -> f32 {
    let fx = (u * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let fy = (v * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(n - 1);
    let y1 = (y0 + 1).min(n - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let (r0, r1) = (y0 * n, y1 * n);
    lerp(lerp(field[r0 + x0], field[r0 + x1], tx), lerp(field[r1 + x0], field[r1 + x1], tx), ty)
}

#[inline]
fn cell_radial_mask(u: f32, v: f32) -> f32 {
    1.0 - smoothstep(0.72, 0.98, ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.0))
}

#[inline]
fn blackbody_rgb(heat: f32, scale: f32) -> [f32; 3] {
    let s1 = smoothstep(0.06, 0.45, heat);
    let s2 = smoothstep(0.36, 0.96, heat);
    let s3 = smoothstep(0.88, 1.68, heat);
    [
        lerp(lerp(lerp(0.20, 1.25, s1), 2.30, s2), 3.65, s3) * scale,
        lerp(lerp(lerp(0.03, 0.26, s1), 1.00, s2), 3.05, s3) * scale,
        lerp(lerp(lerp(0.01, 0.03, s1), 0.15, s2), 1.80, s3) * scale,
    ]
}

#[inline]
fn shade_fluid_pixel(preset: FluidPreset, dens: f32, temp: f32, gx: f32, gy: f32) -> ([f32; 3], f32) {
    let dir_lit = (0.58 + ((-gx - gy) * 2.6).clamp(-0.42, 0.72)).clamp(0.22, 1.45);
    match preset {
        FluidPreset::Fire => {
            let heat = (temp * 0.95).clamp(0.0, 2.2);
            let fire_a = smoothstep(0.05, 0.75, heat);
            let smoke_a = smoothstep(0.06, 0.85, dens * 0.65) * (1.0 - smoothstep(0.35, 1.05, heat));
            let bb = blackbody_rgb(heat, 1.0);
            let sm = 0.16 * dir_lit;
            (
                [bb[0] * fire_a + sm * smoke_a, bb[1] * fire_a + sm * 0.95 * smoke_a, bb[2] * fire_a + sm * 1.05 * smoke_a],
                (fire_a + smoke_a * 0.75).clamp(0.0, 1.0),
            )
        }
        FluidPreset::Smoke => {
            let a = smoothstep(0.04, 0.92, dens * 0.92);
            let crest = (0.35 + 0.55 * dir_lit).clamp(0.15, 1.15);
            let sh = (1.0 - dir_lit * 0.5).clamp(0.0, 1.0);
            ([crest * 0.74 + sh * 0.08, crest * 0.76 + sh * 0.10, crest * 0.82 + sh * 0.15], a)
        }
        FluidPreset::Explosion => {
            let heat = (temp * 1.05).clamp(0.0, 2.4);
            let fire_a = smoothstep(0.10, 0.75, heat);
            let smoke_a = smoothstep(0.05, 0.85, dens * 0.85);
            let bb = blackbody_rgb(heat, 1.12);
            let sm = 0.22 * dir_lit;
            (
                [lerp(sm * 0.95, bb[0], fire_a), lerp(sm * 0.90, bb[1], fire_a), lerp(sm * 0.92, bb[2], fire_a)],
                fire_a.max(smoke_a).clamp(0.0, 1.0),
            )
        }
        FluidPreset::Plasma => {
            let e = (temp * 0.78 + dens * 0.52).clamp(0.0, 2.2);
            let a = smoothstep(0.05, 0.78, e);
            let s1 = smoothstep(0.06, 0.52, e);
            let s2 = smoothstep(0.45, 1.10, e);
            let s3 = smoothstep(1.00, 1.70, e);
            let lit = 0.8 + 0.25 * dir_lit;
            (
                [
                    lerp(lerp(lerp(0.18, 0.55, s1), 0.18, s2), 1.95, s3) * lit,
                    lerp(lerp(lerp(0.04, 0.18, s1), 1.35, s2), 2.95, s3) * lit,
                    lerp(lerp(lerp(0.45, 1.65, s1), 2.55, s2), 3.65, s3) * lit,
                ],
                a,
            )
        }
    }
}

/// Simulate a compact 2D Stable Fluids preset and render raw RGBA `(width, height, albedo, normal, motion)` atlases.
#[allow(dead_code)]
pub fn render_fluid_flipbook_rgba(
    preset: &str,
    grid_res: usize,
    cols: u32,
    rows: u32,
    cell_px: u32,
) -> (u32, u32, Vec<u8>, Vec<u8>, Vec<u8>) {
    let kind = FluidPreset::parse(preset);
    let n = if grid_res == 0 { 64 } else { grid_res.clamp(32, 96) };
    let cols = cols.clamp(1, 8) as usize;
    let rows = rows.clamp(1, 8) as usize;
    let cell = cell_px.clamp(32, 256) as usize;
    let total_frames = (cols * rows).max(1);
    let (total_w, total_h) = (cols * cell, rows * cell);

    let (warmup, substeps, dt) = match kind {
        FluidPreset::Explosion => (1usize, 3usize, 0.032f32),
        FluidPreset::Fire => (18, 3, 0.032),
        FluidPreset::Smoke => (22, 3, 0.034),
        FluidPreset::Plasma => (16, 3, 0.030),
    };
    let total_steps = warmup + total_frames * substeps;

    let mut solver = FluidSolver2D::new(n);
    let mut step_idx = 0usize;
    for _ in 0..warmup {
        solver.step(kind, step_idx, total_steps, dt);
        step_idx += 1;
    }

    let mut snapshots = Vec::with_capacity(total_frames);
    for _ in 0..total_frames {
        for _ in 0..substeps {
            solver.step(kind, step_idx, total_steps, dt);
            step_idx += 1;
        }
        snapshots.push(solver.capture());
    }

    let mut max_speed = 0.25f32;
    for snap in &snapshots {
        for i in 0..snap.u.len() {
            max_speed = max_speed.max(snap.u[i].abs()).max(snap.v[i].abs());
        }
    }
    let inv_vel_scale = 1.0 / max_speed;

    let lut = srgb_lut();
    let inv_cell = 1.0 / cell as f32;
    let du = 1.0 / n as f32;
    let frame_slots: Vec<Mutex<Option<(Vec<u8>, Vec<u8>, Vec<u8>)>>> =
        (0..total_frames).map(|_| Mutex::new(None)).collect();

    crate::pool::parallel_for(total_frames, |f| {
        let snap = &snapshots[f];
        let mut alb_buf = vec![0u8; cell * cell * 4];
        let mut nrm_buf = vec![0u8; cell * cell * 4];
        let mut mot_buf = vec![0u8; cell * cell * 4];
        let sample_h = |su: f32, sv: f32, e: f32| {
            (sample_bilinear(&snap.dens, n, su, sv) * 0.7 + sample_bilinear(&snap.temp, n, su, sv) * 0.5) * e
        };

        for y in 0..cell {
            let v = (y as f32 + 0.5) * inv_cell;
            let row_off = y * cell;
            for x in 0..cell {
                let u = (x as f32 + 0.5) * inv_cell;
                let edge = cell_radial_mask(u, v);
                let d = sample_bilinear(&snap.dens, n, u, v);
                let t = sample_bilinear(&snap.temp, n, u, v);

                let gx = sample_h((u + du).min(1.0), v, edge) - sample_h((u - du).max(0.0), v, edge);
                let gy = sample_h(u, (v + du).min(1.0), edge) - sample_h(u, (v - du).max(0.0), edge);
                let (rgb, raw_a) = shade_fluid_pixel(kind, d, t, gx, gy);
                let alpha_u8 = ((raw_a * edge).clamp(0.0, 1.0) * 255.0).round() as u8;

                let dst = (row_off + x) * 4;
                if alpha_u8 > 0 {
                    alb_buf[dst] = tonemap_u8_lut(rgb[0], lut);
                    alb_buf[dst + 1] = tonemap_u8_lut(rgb[1], lut);
                    alb_buf[dst + 2] = tonemap_u8_lut(rgb[2], lut);
                    alb_buf[dst + 3] = alpha_u8;
                }

                let (nx, ny, nz) = (-gx * 2.8, -gy * 2.8, 1.0f32);
                let inv_len = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
                nrm_buf[dst] = ((nx * inv_len * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                nrm_buf[dst + 1] = ((ny * inv_len * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                nrm_buf[dst + 2] = ((nz * inv_len * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                nrm_buf[dst + 3] = 255;

                // Real advection velocity optical-flow map (0.5 = zero velocity)
                let flow_mask = smoothstep(0.01, 0.20, raw_a) * edge;
                let vx = (sample_bilinear(&snap.u, n, u, v) * inv_vel_scale * flow_mask).clamp(-1.0, 1.0);
                let vy = (sample_bilinear(&snap.v, n, u, v) * inv_vel_scale * flow_mask).clamp(-1.0, 1.0);
                mot_buf[dst] = ((vx * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                mot_buf[dst + 1] = ((vy * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                mot_buf[dst + 2] = 128;
                mot_buf[dst + 3] = 255;
            }
        }
        *frame_slots[f].lock().unwrap() = Some((alb_buf, nrm_buf, mot_buf));
    });

    let mut albedo = vec![0u8; total_w * total_h * 4];
    let mut normal = vec![0u8; total_w * total_h * 4];
    let mut motion = vec![0u8; total_w * total_h * 4];
    let row_bytes = cell * 4;
    for (f, slot) in frame_slots.into_iter().enumerate() {
        let (alb_buf, nrm_buf, mot_buf) = slot.into_inner().unwrap().unwrap();
        let (ry, cx) = (f / cols, (f % cols) * cell);
        for y in 0..cell {
            let src_off = y * row_bytes;
            let dst_off = ((ry * cell + y) * total_w + cx) * 4;
            albedo[dst_off..dst_off + row_bytes].copy_from_slice(&alb_buf[src_off..src_off + row_bytes]);
            normal[dst_off..dst_off + row_bytes].copy_from_slice(&nrm_buf[src_off..src_off + row_bytes]);
            motion[dst_off..dst_off + row_bytes].copy_from_slice(&mot_buf[src_off..src_off + row_bytes]);
        }
    }

    (total_w as u32, total_h as u32, albedo, normal, motion)
}

/// Simulate a 2D Stable Fluids preset (`"fire"`, `"smoke"`, `"explosion"`, `"plasma"`) and return
/// PNG-encoded `(albedo_png, normal_png, motion_png)` flipbook atlases parallelized via `crate::pool`.
pub fn render_fluid_flipbook_maps(
    preset: &str,
    grid_res: usize,
    cols: u32,
    rows: u32,
    cell_px: u32,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (w, h, albedo, normal, motion) =
        render_fluid_flipbook_rgba(preset, grid_res, cols, rows, cell_px);
    (
        encode_png(w, h, &albedo),
        encode_png(w, h, &normal),
        encode_png(w, h, &motion),
    )
}
