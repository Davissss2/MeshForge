// Reusable AAA Organic Surface Coats for Creatures & Environments:
// - `apply_fur_coat`: area-weighted curved shaggy 3D fur tufts with root-to-tip shading gradient
// - `apply_moss_coat`: clustered organic velvety moss cushions & tiny sprouts on upward surfaces

use crate::math::{Vec2, Vec3};
use super::Mesh;

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[inline]
fn rand01(seed: u32) -> f32 {
    (hash_u32(seed) & 0x00ff_ffff) as f32 * (1.0 / 16_777_216.0)
}

fn basis_from_dir(d: Vec3) -> (Vec3, Vec3) {
    let up = if d.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let tx = up.cross(d).norm();
    let ty = d.cross(tx).norm();
    (tx, ty)
}

/// Scatters tapered, curved 3D shaggy fur tufts across `mesh` (preserving base geometry & vertex colors).
/// - `count`: target number of tufts (clamped 16..3500)
/// - `length`: tuft length in world/local units
/// - `width`: base half-width of each tuft
/// - `droop`: gravity/combing blend (`0.0` = straight outward spiky crest, `0.65` = heavy downward shaggy fur)
/// - `min_ny`: optional normal-Y filter (`-1.0` = whole body, `0.2` = upper back/shoulders/head only)
pub fn apply_fur_coat(
    mesh: &mut Mesh,
    count: u32,
    length: f32,
    width: f32,
    droop: f32,
    min_ny: f32,
    seed: u32,
) {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt == 0 || mesh.positions.is_empty() {
        return;
    }
    let n_tufts = count.clamp(16, 6500) as usize;
    let base_len = length.clamp(0.01, 1.5);
    let base_w = width.clamp(0.004, 0.6);
    let droop_f = droop.clamp(-0.6, 0.95);

    if mesh.colors.len() != mesh.positions.len() {
        mesh.colors.resize(mesh.positions.len(), [1.0, 1.0, 1.0, 1.0]);
    }

    // Build area-weighted CDF over qualifying triangles
    let mut cdf: Vec<(f32, usize, Vec3, Vec3, Vec3, Vec3, [f32; 4])> = Vec::with_capacity(tri_cnt);
    let mut total_area = 0.0f32;
    for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let cr = (p1 - p0).cross(p2 - p0);
        let area = cr.len() * 0.5;
        if area < 1e-7 { continue; }
        let n = cr * (0.5 / area);
        if n.y < min_ny { continue; }
        let c0 = mesh.colors[i0];
        let c1 = mesh.colors[i1];
        let c2 = mesh.colors[i2];
        let avg_c = [
            (c0[0] + c1[0] + c2[0]) / 3.0,
            (c0[1] + c1[1] + c2[1]) / 3.0,
            (c0[2] + c1[2] + c2[2]) / 3.0,
            1.0,
        ];
        total_area += area;
        cdf.push((total_area, ti, p0, p1, p2, n, avg_c));
    }
    if cdf.is_empty() || total_area <= 1e-8 {
        return;
    }

    let mut fur = Mesh::new();
    let s0 = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);

    for k in 0..n_tufts {
        let h = s0.wrapping_add((k as u32).wrapping_mul(2_654_435_761));
        let pick = rand01(h) * total_area;
        let idx = cdf
            .binary_search_by(|e| e.0.total_cmp(&pick))
            .unwrap_or_else(|i| i.min(cdf.len() - 1));
        let (_, _, p0, p1, p2, n, base_col) = cdf[idx];

        // Uniform barycentric sample on triangle
        let mut r1 = rand01(h ^ 0x1234_5678);
        let mut r2 = rand01(h ^ 0x8765_4321);
        if r1 + r2 > 1.0 {
            r1 = 1.0 - r1;
            r2 = 1.0 - r2;
        }
        let r0 = 1.0 - r1 - r2;
        let root = p0 * r0 + p1 * r1 + p2 * r2 - n * (base_w * 0.35);

        let len_j = base_len * (0.65 + 0.72 * rand01(h ^ 0x55aa_33cc));
        let wid_j = base_w * (0.72 + 0.56 * rand01(h ^ 0xaa55_cc33));
        // Coherent spatial curl so adjacent tufts clump naturally into shaggy locks
        let clx = (root.y * 5.2 + root.z * 3.7).sin() * 0.24;
        let clz = (root.x * 5.2 + root.y * 3.4).cos() * 0.24;
        let jx = (rand01(h ^ 0x1111_2222) - 0.5) * 0.34 + clx;
        let jy = (rand01(h ^ 0x3333_4444) - 0.5) * 0.24;
        let jz = (rand01(h ^ 0x5555_6666) - 0.5) * 0.34 + clz;

        // Mid direction blends surface normal + gravity droop; tip curves further along flow
        let flow = Vec3::new(jx, -droop_f + jy, jz);
        let dir1 = (n * (1.0 - droop_f.abs() * 0.58) + flow * 0.78).norm();
        let dir2 = (dir1 * 0.62 + Vec3::new(jx * 0.55, -droop_f * 1.18 - 0.16, jz * 0.55)).norm();

        let p_mid = root + dir1 * (len_j * 0.52);
        let p_tip = p_mid + dir2 * (len_j * 0.52);

        let (tx, ty) = basis_from_dir(dir1);
        // 3-sided curved shaggy lock with deep dark roots & warm sun-bleached rim tips
        let root_c = [base_col[0] * 0.42, base_col[1] * 0.38, base_col[2] * 0.34, 1.0];
        let mid_c = [base_col[0] * 0.82, base_col[1] * 0.76, base_col[2] * 0.68, 1.0];
        let warm_rim = 1.0 + (n.y.max(0.0) * 0.26);
        let tip_c = [
            (base_col[0] * 1.38 * warm_rim).min(1.0),
            (base_col[1] * 1.22 * warm_rim).min(1.0),
            (base_col[2] * 0.98 * warm_rim).min(1.0),
            1.0,
        ];

        let mut ring0 = [0u32; 3];
        let mut ring1 = [0u32; 3];
        for s in 0..3 {
            let ang = (s as f32) * (std::f32::consts::TAU / 3.0) + rand01(h ^ 0x7777) * 2.1;
            let (sa, ca) = ang.sin_cos();
            let rad = (tx * ca + ty * sa).norm();
            let v0 = fur.push_vert(root + rad * wid_j, (rad + n * 0.4).norm(), Vec2::new(s as f32 / 3.0, 0.0));
            fur.colors.push(root_c);
            ring0[s] = v0;

            let v1 = fur.push_vert(p_mid + rad * (wid_j * 0.48), (rad + dir1 * 0.35).norm(), Vec2::new(s as f32 / 3.0, 0.55));
            fur.colors.push(mid_c);
            ring1[s] = v1;
        }
        let v_tip = fur.push_vert(p_tip, dir2, Vec2::new(0.5, 1.0));
        fur.colors.push(tip_c);

        for s in 0..3 {
            let sn = (s + 1) % 3;
            fur.push_quad(ring0[s], ring0[sn], ring1[sn], ring1[s]);
            fur.push_tri(ring1[s], ring1[sn], v_tip);
        }
    }

    mesh.merge(&fur);
}

/// Scatters organic velvety moss cushions & tiny jungle sprouts onto upward-facing regions of `mesh`.
pub fn apply_moss_coat(
    mesh: &mut Mesh,
    count: u32,
    size: f32,
    min_ny: f32,
    seed: u32,
) {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt == 0 || mesh.positions.is_empty() {
        return;
    }
        let n_clumps = count.clamp(12, 3200) as usize;
        let base_r = size.clamp(0.015, 0.8);
        let ny_lim = min_ny.clamp(-0.2, 0.92);

    if mesh.colors.len() != mesh.positions.len() {
        mesh.colors.resize(mesh.positions.len(), [1.0, 1.0, 1.0, 1.0]);
    }

    let mut cdf: Vec<(f32, Vec3, Vec3, Vec3, Vec3)> = Vec::with_capacity(tri_cnt);
    let mut total_area = 0.0f32;
    for t in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let cr = (p1 - p0).cross(p2 - p0);
        let area = cr.len() * 0.5;
        if area < 1e-7 { continue; }
        let n = cr * (0.5 / area);
        if n.y < ny_lim { continue; }
        // Weight by upward orientation AND organic spatial patchiness so moss grows in natural thick colonies
        let ctr = (p0 + p1 + p2) * (1.0 / 3.0);
        let p_wave = (ctr.x * 2.4 + ctr.y * 1.9 + (seed as f32) * 0.17).sin()
            * (ctr.z * 2.2 - ctr.x * 1.5 + 0.7).cos()
            + 0.45 * (ctr.x * 5.3 + ctr.z * 4.7).sin();
        let patch_w = (p_wave + 0.48).clamp(0.06, 1.45);
        let w = area * ((n.y - ny_lim + 0.15).max(0.05)) * patch_w * patch_w;
        total_area += w;
        cdf.push((total_area, p0, p1, p2, n));
    }
    if cdf.is_empty() || total_area <= 1e-8 {
        return;
    }

    let mut moss = Mesh::new();
    let s0 = seed.wrapping_mul(2_246_822_519).wrapping_add(326_648_991);

    for k in 0..n_clumps {
        let h = s0.wrapping_add((k as u32).wrapping_mul(668_265_263));
        let pick = rand01(h) * total_area;
        let idx = cdf
            .binary_search_by(|e| e.0.total_cmp(&pick))
            .unwrap_or_else(|i| i.min(cdf.len() - 1));
        let (_, p0, p1, p2, n) = cdf[idx];

        let mut r1 = rand01(h ^ 0x2468_ace0);
        let mut r2 = rand01(h ^ 0x1357_9bdf);
        if r1 + r2 > 1.0 {
            r1 = 1.0 - r1;
            r2 = 1.0 - r2;
        }
        let center = p0 * (1.0 - r1 - r2) + p1 * r1 + p2 * r2 - n * (base_r * 0.22);
        let rad = base_r * (0.55 + 0.85 * rand01(h ^ 0x9999_1111));
        let height = rad * (0.45 + 0.35 * rand01(h ^ 0x4444_8888));
        let tint = rand01(h ^ 0xbeef_cafe);

        // Rich jungle moss palette: deep forest base -> lush sunlit chartreuse-emerald cushion
        let base_c = [0.09 + tint * 0.06, 0.21 + tint * 0.11, 0.03 + tint * 0.02, 1.0];
        let top_c = [0.28 + tint * 0.22, 0.50 + tint * 0.20, 0.06 + tint * 0.05, 1.0];

        let (tx, ty) = basis_from_dir(n);
        let mut ring = [0u32; 5];
        for s in 0..5 {
            let ang = (s as f32) * (std::f32::consts::TAU / 5.0) + rand01(h ^ (s as u32 * 97)) * 0.5;
            let (sa, ca) = ang.sin_cos();
            let r_j = rad * (0.8 + 0.35 * rand01(h ^ (s as u32 * 313 + 7)));
            let dir = tx * ca + ty * sa;
            let v = moss.push_vert(center + dir * r_j, (dir * 0.7 + n * 0.7).norm(), Vec2::new(0.5 + 0.5 * ca, 0.5 + 0.5 * sa));
            moss.colors.push(base_c);
            ring[s] = v;
        }
        let apex = moss.push_vert(center + n * height, n, Vec2::new(0.5, 0.5));
        moss.colors.push(top_c);
        for s in 0..5 {
            let sn = (s + 1) % 5;
            moss.push_tri(ring[s], ring[sn], apex);
        }

        // Every 6th clump sprouts a tiny jungle leaf blade
        if k % 6 == 0 {
            let l_dir = (n * 0.65 + tx * (rand01(h ^ 0x321) - 0.5) * 1.2 + ty * (rand01(h ^ 0x654) - 0.5) * 1.2).norm();
            let side = l_dir.cross(n).norm();
            let lw = rad * 0.45;
            let ll = rad * 2.2;
            let lp0 = center + n * (height * 0.6);
            let lp1 = lp0 + l_dir * (ll * 0.55) + side * lw;
            let lp2 = lp0 + l_dir * (ll * 0.55) - side * lw;
            let lp3 = lp0 + l_dir * ll + Vec3::new(0.0, -ll * 0.18, 0.0);
            let leaf_c = [0.22 + tint * 0.14, 0.48 + tint * 0.16, 0.08 + tint * 0.05, 1.0];
            let a = moss.push_vert(lp0, n, Vec2::new(0.5, 0.0)); moss.colors.push(base_c);
            let b = moss.push_vert(lp1, n, Vec2::new(1.0, 0.5)); moss.colors.push(leaf_c);
            let c = moss.push_vert(lp2, n, Vec2::new(0.0, 0.5)); moss.colors.push(leaf_c);
            let d = moss.push_vert(lp3, n, Vec2::new(0.5, 1.0)); moss.colors.push(top_c);
            moss.push_tri(a, b, d);
            moss.push_tri(a, d, c);
        }
    }

    mesh.merge(&moss);
}
