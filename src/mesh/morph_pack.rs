// Clean-room Procedural ARKit-Style 15 Facial Blendshape Pack (0 external deps)
// Generates smooth Gaussian-masked vertex position deltas in normalized head-bbox space (+Z front, +Y up).

use crate::math::Vec3;
use super::Mesh;

const ARKIT15_NAMES: [&str; 15] = [
    "blink_l",
    "blink_r",
    "wide_eyes",
    "brow_up",
    "brow_down",
    "squint_l",
    "squint_r",
    "smile",
    "frown",
    "jaw_open",
    "mouth_o",
    "mouth_u",
    "pucker",
    "cheek_puff",
    "sneer",
];

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn gauss3(dx: f32, dy: f32, dz: f32, sx: f32, sy: f32, sz: f32) -> f32 {
    let qx = dx / sx;
    let qy = dy / sy;
    let qz = dz / sz;
    (-(qx * qx + qy * qy + qz * qz)).exp()
}

#[inline]
fn blink_delta(nx: f32, ny: f32, nz: f32, eye_x: f32, front: f32, hy: f32, hz: f32) -> [f32; 3] {
    let w_upper = gauss3(nx - eye_x, ny - 0.16, nz - 0.78, 0.22, 0.11, 0.45) * front;
    let w_lower = gauss3(nx - eye_x, ny - 0.03, nz - 0.78, 0.20, 0.09, 0.45) * front;
    let dy = (-0.115 * w_upper + 0.035 * w_lower) * hy;
    let dz = (0.018 * w_upper + 0.008 * w_lower) * hz;
    [0.0, dy, dz]
}

#[inline]
fn squint_delta(nx: f32, ny: f32, nz: f32, eye_x: f32, front: f32, hx: f32, hy: f32, hz: f32) -> [f32; 3] {
    let sign = eye_x.signum();
    let w_low = gauss3(nx - eye_x, ny - 0.01, nz - 0.75, 0.24, 0.12, 0.45) * front;
    let w_up = gauss3(nx - eye_x, ny - 0.18, nz - 0.75, 0.22, 0.10, 0.45) * front;
    let dx = -sign * 0.032 * (w_low + w_up * 0.5) * hx;
    let dy = (0.072 * w_low - 0.042 * w_up) * hy;
    let dz = 0.022 * w_low * hz;
    [dx, dy, dz]
}

/// Generate 15 procedural ARKit-style facial blendshape vertex-delta targets for `head` (`+Z` face front, `+Y` up).
pub fn generate_arkit15_morphs(head: &Mesh) -> Vec<(String, Vec<[f32; 3]>)> {
    let vcount = head.positions.len();
    let mut targets: Vec<(String, Vec<[f32; 3]>)> = ARKIT15_NAMES
        .iter()
        .map(|&name| (name.to_string(), vec![[0.0, 0.0, 0.0]; vcount]))
        .collect();

    if vcount == 0 {
        return targets;
    }

    let (bmin, bmax) = head.bounds();
    let center = (bmin + bmax) * 0.5;
    let hx = ((bmax.x - bmin.x) * 0.5).max(1e-4);
    let hy = ((bmax.y - bmin.y) * 0.5).max(1e-4);
    let hz = ((bmax.z - bmin.z) * 0.5).max(1e-4);

    // Temporomandibular jaw hinge pivot in mesh space
    let jaw_pivot = Vec3::new(center.x, center.y - 0.14 * hy, center.z - 0.05 * hz);
    let (jaw_sin, jaw_cos) = (22.0f32).to_radians().sin_cos();

    for (vi, &pos_arr) in head.positions.iter().enumerate() {
        let p = Vec3::from_arr(pos_arr);
        let nx = (p.x - center.x) / hx;
        let ny = (p.y - center.y) / hy;
        let nz = (p.z - center.z) / hz;

        let front = smoothstep(-0.08, 0.42, nz);
        if front <= 1e-5 && ny > -0.35 {
            continue;
        }

        let nrm = head
            .normals
            .get(vi)
            .copied()
            .map(Vec3::from_arr)
            .unwrap_or_else(|| Vec3::new(nx, ny, nz).norm());

        // 0: blink_l (+X side), 1: blink_r (-X side)
        targets[0].1[vi] = blink_delta(nx, ny, nz, 0.34, front, hy, hz);
        targets[1].1[vi] = blink_delta(nx, ny, nz, -0.34, front, hy, hz);

        // 2: wide_eyes
        {
            let w_up = (gauss3(nx - 0.34, ny - 0.17, nz - 0.78, 0.22, 0.11, 0.45)
                + gauss3(nx + 0.34, ny - 0.17, nz - 0.78, 0.22, 0.11, 0.45))
                * front;
            let w_lo = (gauss3(nx - 0.34, ny - 0.02, nz - 0.78, 0.20, 0.09, 0.45)
                + gauss3(nx + 0.34, ny - 0.02, nz - 0.78, 0.20, 0.09, 0.45))
                * front;
            targets[2].1[vi] = [
                0.0,
                (0.085 * w_up - 0.045 * w_lo) * hy,
                -0.015 * (w_up + w_lo) * hz,
            ];
        }

        // 3: brow_up
        {
            let w = (gauss3(nx - 0.33, ny - 0.31, nz - 0.76, 0.26, 0.13, 0.46)
                + gauss3(nx + 0.33, ny - 0.31, nz - 0.76, 0.26, 0.13, 0.46))
                * front;
            targets[3].1[vi] = [0.0, 0.11 * w * hy, 0.025 * w * hz];
        }

        // 4: brow_down
        {
            let wl = gauss3(nx - 0.28, ny - 0.29, nz - 0.78, 0.24, 0.13, 0.46) * front;
            let wr = gauss3(nx + 0.28, ny - 0.29, nz - 0.78, 0.24, 0.13, 0.46) * front;
            let w = wl + wr;
            let pinch = (-wl + wr) * 0.055 * hx;
            targets[4].1[vi] = [pinch, -0.095 * w * hy, 0.032 * w * hz];
        }

        // 5: squint_l, 6: squint_r
        targets[5].1[vi] = squint_delta(nx, ny, nz, 0.34, front, hx, hy, hz);
        targets[6].1[vi] = squint_delta(nx, ny, nz, -0.34, front, hx, hy, hz);

        // 7: smile
        {
            let cl = gauss3(nx - 0.30, ny + 0.43, nz - 0.72, 0.24, 0.16, 0.48) * front;
            let cr = gauss3(nx + 0.30, ny + 0.43, nz - 0.72, 0.24, 0.16, 0.48) * front;
            let chk = (gauss3(nx - 0.44, ny + 0.22, nz - 0.64, 0.26, 0.18, 0.46)
                + gauss3(nx + 0.44, ny + 0.22, nz - 0.64, 0.26, 0.18, 0.46))
                * front;
            let c_sum = cl + cr;
            targets[7].1[vi] = [
                (cl - cr) * 0.11 * hx,
                (0.115 * c_sum + 0.048 * chk) * hy,
                (-0.045 * c_sum + 0.038 * chk) * hz,
            ];
        }

        // 8: frown
        {
            let cl = gauss3(nx - 0.29, ny + 0.45, nz - 0.72, 0.24, 0.16, 0.48) * front;
            let cr = gauss3(nx + 0.29, ny + 0.45, nz - 0.72, 0.24, 0.16, 0.48) * front;
            let mid_lo = gauss3(nx, ny + 0.52, nz - 0.80, 0.20, 0.11, 0.45) * front;
            let c_sum = cl + cr;
            targets[8].1[vi] = [
                (-cl + cr) * 0.035 * hx,
                (-0.11 * c_sum + 0.028 * mid_lo) * hy,
                (0.022 * c_sum + 0.035 * mid_lo) * hz,
            ];
        }

        // 9: jaw_open (anatomically hinged rotation around TMJ pivot)
        {
            let lower_y = 1.0 - smoothstep(-0.48, -0.33, ny);
            let front_jaw = smoothstep(-0.25, 0.30, nz);
            let side_taper = 1.0 - smoothstep(0.55, 0.98, nx.abs()) * 0.55;
            let w_jaw = (lower_y * front_jaw * side_taper).clamp(0.0, 1.0);
            if w_jaw > 1e-4 {
                let rel = p - jaw_pivot;
                // Positive rotation around +X swings +Z/-Y chin downward and slightly rearward
                let ry = rel.y * jaw_cos - rel.z * jaw_sin;
                let rz = rel.y * jaw_sin + rel.z * jaw_cos;
                let rotated = Vec3::new(jaw_pivot.x + rel.x, jaw_pivot.y + ry, jaw_pivot.z + rz);
                let d = (rotated - p) * w_jaw;
                targets[9].1[vi] = d.to_arr();
            }
        }

        // 10: mouth_o
        {
            let cl = gauss3(nx - 0.28, ny + 0.44, nz - 0.76, 0.22, 0.15, 0.48) * front;
            let cr = gauss3(nx + 0.28, ny + 0.44, nz - 0.76, 0.22, 0.15, 0.48) * front;
            let up_lip = gauss3(nx, ny + 0.37, nz - 0.84, 0.22, 0.10, 0.44) * front;
            let lo_lip = gauss3(nx, ny + 0.52, nz - 0.82, 0.24, 0.15, 0.46) * front;
            targets[10].1[vi] = [
                (-cl + cr) * 0.105 * hx,
                (0.042 * up_lip - 0.125 * lo_lip) * hy,
                (0.065 * (up_lip + lo_lip) + 0.03 * (cl + cr)) * hz,
            ];
        }

        // 11: mouth_u
        {
            let cl = gauss3(nx - 0.26, ny + 0.44, nz - 0.78, 0.24, 0.15, 0.48) * front;
            let cr = gauss3(nx + 0.26, ny + 0.44, nz - 0.78, 0.24, 0.15, 0.48) * front;
            let lips = gauss3(nx, ny + 0.44, nz - 0.84, 0.25, 0.13, 0.45) * front;
            let lo_lip = gauss3(nx, ny + 0.51, nz - 0.82, 0.20, 0.11, 0.44) * front;
            targets[11].1[vi] = [
                (-cl + cr) * 0.135 * hx,
                (-0.055 * lo_lip) * hy,
                (0.115 * lips + 0.045 * (cl + cr)) * hz,
            ];
        }

        // 12: pucker
        {
            let cl = gauss3(nx - 0.25, ny + 0.44, nz - 0.78, 0.24, 0.15, 0.48) * front;
            let cr = gauss3(nx + 0.25, ny + 0.44, nz - 0.78, 0.24, 0.15, 0.48) * front;
            let up_lip = gauss3(nx, ny + 0.39, nz - 0.85, 0.22, 0.09, 0.44) * front;
            let lo_lip = gauss3(nx, ny + 0.49, nz - 0.85, 0.22, 0.09, 0.44) * front;
            targets[12].1[vi] = [
                (-cl + cr) * 0.155 * hx,
                (0.024 * up_lip - 0.024 * lo_lip) * hy,
                (0.145 * (up_lip + lo_lip) + 0.05 * (cl + cr)) * hz,
            ];
        }

        // 13: cheek_puff
        {
            let wl = gauss3(nx - 0.48, ny + 0.24, nz - 0.56, 0.28, 0.24, 0.48) * front;
            let wr = gauss3(nx + 0.48, ny + 0.24, nz - 0.56, 0.28, 0.24, 0.48) * front;
            let w = wl + wr;
            let out_dir = Vec3::new(
                nrm.x * 0.65 + (wl - wr) * 0.45,
                nrm.y * 0.20,
                nrm.z.max(0.0) * 0.65 + 0.25,
            )
            .norm();
            let mag = 0.135 * w;
            targets[13].1[vi] = [out_dir.x * mag * hx, out_dir.y * mag * hy, out_dir.z * mag * hz];
        }

        // 14: sneer
        {
            let wl = gauss3(nx - 0.18, ny + 0.24, nz - 0.82, 0.18, 0.15, 0.42) * front;
            let wr = gauss3(nx + 0.18, ny + 0.24, nz - 0.82, 0.18, 0.15, 0.42) * front;
            let w = wl + wr;
            targets[14].1[vi] = [
                (wl - wr) * 0.042 * hx,
                0.115 * w * hy,
                0.048 * w * hz,
            ];
        }
    }

    targets
}
