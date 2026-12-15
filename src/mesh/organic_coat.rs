//! Universal Parametric Surface Coat & Scatter Engine (`mod <id> coat:...`):
//! - Layer 1: `apply_surface_coat` (strand, clump, spike, crystal, scale, leaf with normal/cluster/droop/color controls)
//! - Layer 2 thin presets: `apply_fur_coat` and `apply_moss_coat` delegating directly to Layer 1.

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoatShape {
    Strand,
    Clump,
    Spike,
    Crystal,
    Scale,
    Leaf,
}

impl CoatShape {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "clump" | "cushion" | "moss" | "snow" | "bump" => Self::Clump,
            "spike" | "thorn" | "spine" | "horn" | "icicle" => Self::Spike,
            "crystal" | "shard" | "gem" | "prism" => Self::Crystal,
            "scale" | "plate" | "shingle" | "feather" => Self::Scale,
            "leaf" | "blade" | "grass" | "petal" => Self::Leaf,
            _ => Self::Strand,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoatOrient {
    Normal,
    Shingle,
    Up,
    Radial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoatGrad {
    Blade,
    Ny,
    Y,
}

#[derive(Clone, Copy, Debug)]
pub struct CoatParams {
    pub shape: CoatShape,
    pub count: u32,
    pub length: f32,
    pub width: f32,
    pub droop: f32,
    pub min_ny: f32,
    pub max_ny: f32,
    pub cluster: f32,
    pub c1: Option<[f32; 4]>,
    pub cmid: Option<[f32; 4]>,
    pub c2: Option<[f32; 4]>,
    pub seed: u32,
    pub orient: CoatOrient,
    pub grad: CoatGrad,
    pub fold: f32,
    pub nblend: f32,
    pub double_sided: bool,
    pub var: f32,
    pub keep_base: bool,
    pub base_c: Option<[f32; 4]>,
    pub base_shrink: f32,
    pub rosette: u32,
}

impl Default for CoatParams {
    fn default() -> Self {
        Self {
            shape: CoatShape::Strand,
            count: 500,
            length: 0.14,
            width: 0.04,
            droop: 0.35,
            min_ny: -1.0,
            max_ny: 1.0,
            cluster: 0.0,
            c1: None,
            cmid: None,
            c2: None,
            seed: 42,
            orient: CoatOrient::Normal,
            grad: CoatGrad::Blade,
            fold: 0.0,
            nblend: 0.0,
            double_sided: false,
            var: 0.15,
            keep_base: true,
            base_c: None,
            base_shrink: 0.0,
            rosette: 1,
        }
    }
}

pub fn parse_coat_params(args: &[&str]) -> CoatParams {
    let mut p = CoatParams::default();
    let hex4 = |h: &str| {
        let rgb = crate::textures::hex_to_rgb_f32(h);
        [rgb[0], rgb[1], rgb[2], 1.0]
    };
    for (i, raw) in args.iter().enumerate() {
        let tok = raw.trim();
        if tok.is_empty() { continue; }
        if let Some((k, v)) = tok.split_once('=') {
            let kl = k.trim().to_lowercase();
            let vl = v.trim();
            match kl.as_str() {
                "shape" | "type" | "kind" => p.shape = CoatShape::parse(vl),
                "n" | "count" => p.count = vl.parse::<f32>().unwrap_or(500.0).round() as u32,
                "len" | "length" | "h" | "size" => p.length = vl.parse::<f32>().unwrap_or(0.14),
                "w" | "width" | "r" => p.width = vl.parse::<f32>().unwrap_or(0.04),
                "droop" | "grav" | "bend" => p.droop = vl.parse::<f32>().unwrap_or(0.35),
                "ny" | "min_ny" => p.min_ny = vl.parse::<f32>().unwrap_or(-1.0),
                "max_ny" => p.max_ny = vl.parse::<f32>().unwrap_or(1.0),
                "cluster" | "patch" => p.cluster = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                "c1" | "root" | "base" => p.c1 = Some(hex4(vl)),
                "cmid" | "mid" => p.cmid = Some(hex4(vl)),
                "c2" | "tip" | "top" => p.c2 = Some(hex4(vl)),
                "c" | "color" => {
                    let c = hex4(vl);
                    p.c1 = Some([c[0] * 0.65, c[1] * 0.65, c[2] * 0.65, 1.0]);
                    p.c2 = Some(c);
                }
                "seed" => p.seed = vl.parse::<f32>().unwrap_or(42.0).round() as u32,
                "orient" | "mode" => p.orient = match vl.to_lowercase().as_str() {
                    "shingle" | "canopy" | "cascade" | "overlap" => CoatOrient::Shingle,
                    "up" | "tuft" => CoatOrient::Up,
                    "radial" | "out" => CoatOrient::Radial,
                    _ => CoatOrient::Normal,
                },
                "grad" | "gradient" => p.grad = match vl.to_lowercase().as_str() {
                    "ny" | "normal_y" | "dome" => CoatGrad::Ny,
                    "y" | "height" => CoatGrad::Y,
                    _ => CoatGrad::Blade,
                },
                "fold" | "crease" | "midrib" => p.fold = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.85),
                "nblend" | "normal_blend" => p.nblend = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                "ds" | "double_sided" | "double" => p.double_sided = vl != "0" && !vl.eq_ignore_ascii_case("false"),
                "var" | "jitter" => p.var = vl.parse::<f32>().unwrap_or(0.15).clamp(0.0, 0.45),
                "keep_base" | "base_keep" => p.keep_base = vl != "0" && !vl.eq_ignore_ascii_case("false"),
                "base_c" | "core_c" => p.base_c = Some(hex4(vl)),
                "base_shrink" | "core_shrink" => p.base_shrink = vl.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.5),
                "rosette" | "sprig" | "fan" => p.rosette = vl.parse::<f32>().unwrap_or(1.0).round().clamp(1.0, 5.0) as u32,
                _ => {}
            }
        } else if i == 0 && tok.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false) {
            p.shape = CoatShape::parse(tok);
        } else if let Ok(v) = tok.parse::<f32>() {
            match i {
                0 => p.count = v.round() as u32,
                1 => p.length = v,
                2 => p.width = v,
                3 => p.droop = v,
                4 => p.min_ny = v,
                5 => p.seed = v.round() as u32,
                _ => {}
            }
        }
    }
    p
}

/// Layer-2 preset shortcut: shaggy combed 3D fur tufts built directly on `apply_surface_coat`.
pub fn apply_fur_coat(
    mesh: &mut Mesh,
    count: u32,
    length: f32,
    width: f32,
    droop: f32,
    min_ny: f32,
    seed: u32,
) {
    apply_surface_coat(mesh, &CoatParams {
        shape: CoatShape::Strand,
        count,
        length,
        width,
        droop,
        min_ny,
        seed,
        ..CoatParams::default()
    });
}

/// Layer-2 preset shortcut: clustered velvety moss cushions on upward surfaces built on `apply_surface_coat`.
pub fn apply_moss_coat(
    mesh: &mut Mesh,
    count: u32,
    size: f32,
    min_ny: f32,
    seed: u32,
) {
    apply_surface_coat(mesh, &CoatParams {
        shape: CoatShape::Clump,
        count,
        length: size * 0.65,
        width: size,
        droop: 0.0,
        min_ny: min_ny.clamp(-0.2, 0.92),
        cluster: 0.92,
        c1: Some([0.11, 0.25, 0.04, 1.0]),
        c2: Some([0.36, 0.58, 0.09, 1.0]),
        seed,
        ..CoatParams::default()
    });
}

#[inline]
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0]
}

#[inline]
fn scale4(c: [f32; 4], k: f32) -> [f32; 4] {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0), 1.0]
}

/// Universal parametric Layer-1 surface scatter / groom primitive (`mod <id> coat:...`).
/// Generates area-weighted strands, clumps, spikes, crystals, scales, or 3D ovate folded leaf blades
/// across any mesh with normal-Y filtering, organic clustering, shingle orientation, dome gradients & vertex colors.
pub fn apply_surface_coat(mesh: &mut Mesh, params: &CoatParams) {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt == 0 || mesh.positions.is_empty() {
        return;
    }
    let n_items = params.count.clamp(12, 12000) as usize;
    let base_len = params.length.clamp(0.01, 2.5);
    let base_w = params.width.clamp(0.004, 1.5);
    let droop_f = params.droop.clamp(-0.95, 0.95);
    let ny_min = params.min_ny.clamp(-1.01, 0.99);
    let ny_max = params.max_ny.clamp(ny_min + 0.01, 1.01);
    let cluster = params.cluster.clamp(0.0, 1.0);
    let (mn_b, mx_b) = mesh.bounds();
    let span_y = (mx_b.y - mn_b.y).max(1e-4);

    if mesh.colors.len() != mesh.positions.len() {
        mesh.colors.resize(mesh.positions.len(), [1.0, 1.0, 1.0, 1.0]);
    }

    let mut cdf: Vec<(f32, Vec3, Vec3, Vec3, Vec3, [f32; 4])> = Vec::with_capacity(tri_cnt);
    let mut total_w = 0.0f32;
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
        if n.y < ny_min || n.y > ny_max { continue; }

        let mut w = area;
        if cluster > 1e-3 {
            let ctr = (p0 + p1 + p2) * (1.0 / 3.0);
            let wave = (ctr.x * 2.5 + ctr.y * 1.9 + params.seed as f32 * 0.17).sin()
                * (ctr.z * 2.3 - ctr.x * 1.4 + 0.7).cos()
                + 0.45 * (ctr.x * 5.1 + ctr.z * 4.6).sin();
            let pw = (wave + 0.48).clamp(0.04, 1.5);
            w *= 1.0 + cluster * (pw * pw - 1.0);
        }
        if w <= 1e-8 { continue; }
        let c0 = mesh.colors[i0];
        let c1 = mesh.colors[i1];
        let c2 = mesh.colors[i2];
        let avg_c = [(c0[0] + c1[0] + c2[0]) / 3.0, (c0[1] + c1[1] + c2[1]) / 3.0, (c0[2] + c1[2] + c2[2]) / 3.0, 1.0];
        total_w += w;
        cdf.push((total_w, p0, p1, p2, n, avg_c));
    }
    if cdf.is_empty() || total_w <= 1e-8 {
        return;
    }

    let mut out = Mesh::new();
    let s0 = params.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);

    for k in 0..n_items {
        let h = s0.wrapping_add((k as u32).wrapping_mul(747_796_405));
        let pick = ((k as f32 + rand01(h)) / n_items as f32) * total_w;
        let idx = cdf
            .binary_search_by(|e| e.0.total_cmp(&pick))
            .unwrap_or_else(|i| i.min(cdf.len() - 1));
        let (_, p0, p1, p2, n, surf_c) = cdf[idx];

        let mut r1 = rand01(h ^ 0x517c_c1b7);
        let mut r2 = rand01(h ^ 0x9e37_79b9);
        if r1 + r2 > 1.0 {
            r1 = 1.0 - r1;
            r2 = 1.0 - r2;
        }
        let pos = p0 * (1.0 - r1 - r2) + p1 * r1 + p2 * r2;
        let len = base_len * (0.70 + 0.58 * rand01(h ^ 0x1234_5678));
        let wid = base_w * (0.76 + 0.48 * rand01(h ^ 0x8765_4321));
        let var = params.var.clamp(0.0, 0.45);
        let jitter = (1.0 - var) + 2.0 * var * rand01(h ^ 0xabcd_ef01);

        let (root_c, mid_c, tip_c) = if !matches!(params.grad, CoatGrad::Blade) && params.c1.is_some() && params.c2.is_some() {
            let c1 = params.c1.unwrap();
            let c2 = params.c2.unwrap();
            let t_raw = match params.grad {
                CoatGrad::Ny => (n.y * 0.58 + 0.42).clamp(0.0, 1.0),
                CoatGrad::Y => ((pos.y - mn_b.y) / span_y).clamp(0.0, 1.0),
                CoatGrad::Blade => 0.5,
            };
            let t = (t_raw + (rand01(h ^ 0x7135_2199) - 0.5) * var * 1.4).clamp(0.0, 1.0);
            let base = if let Some(cm) = params.cmid {
                if t < 0.5 { lerp4(c1, cm, t * 2.0) } else { lerp4(cm, c2, (t - 0.5) * 2.0) }
            } else {
                lerp4(c1, c2, t)
            };
            let bc = scale4(base, (0.90 + 0.20 * rand01(h ^ 0x2468_ace1)).clamp(0.75, 1.15));
            (scale4(bc, 0.78), bc, scale4(bc, 1.10))
        } else {
            let rc = params.c1.map(|c| scale4(c, jitter)).unwrap_or([
                (surf_c[0] * 0.48 * jitter).clamp(0.0, 1.0),
                (surf_c[1] * 0.45 * jitter).clamp(0.0, 1.0),
                (surf_c[2] * 0.42 * jitter).clamp(0.0, 1.0),
                1.0,
            ]);
            let warm_rim = 1.0 + (n.y.max(0.0) * 0.22);
            let tc = params.c2.map(|c| scale4(c, jitter)).unwrap_or([
                (surf_c[0] * 1.28 * warm_rim * jitter).clamp(0.0, 1.0),
                (surf_c[1] * 1.18 * warm_rim * jitter).clamp(0.0, 1.0),
                (surf_c[2] * 1.04 * warm_rim * jitter).clamp(0.0, 1.0),
                1.0,
            ]);
            let mc = params.cmid.map(|c| scale4(c, jitter)).unwrap_or_else(|| lerp4(rc, tc, 0.5));
            (rc, mc, tc)
        };

        let (tx, ty) = basis_from_dir(n);
        let ang0 = rand01(h ^ 0x3333_7777) * std::f32::consts::TAU;

        match params.shape {
            CoatShape::Strand => {
                let root = pos - n * (wid * 0.30);
                let clx = (root.y * 5.2 + root.z * 3.7).sin() * 0.24;
                let clz = (root.x * 5.2 + root.y * 3.4).cos() * 0.24;
                let jx = (rand01(h ^ 0x1111_2222) - 0.5) * 0.32 + clx;
                let jy = (rand01(h ^ 0x3333_4444) - 0.5) * 0.22;
                let jz = (rand01(h ^ 0x5555_6666) - 0.5) * 0.32 + clz;
                let flow = Vec3::new(jx, -droop_f + jy, jz);
                let dir1 = (n * (1.0 - droop_f.abs() * 0.58) + flow * 0.78).norm();
                let dir2 = (dir1 * 0.62 + Vec3::new(jx * 0.55, -droop_f * 1.18 - 0.14, jz * 0.55)).norm();
                let mid = root + dir1 * (len * 0.52);
                let tip = mid + dir2 * (len * 0.52);
                let (bx, by) = basis_from_dir(dir1);
                let mut r0 = [0u32; 3];
                let mut r1v = [0u32; 3];
                for s in 0..3 {
                    let a = ang0 + (s as f32) * (std::f32::consts::TAU / 3.0);
                    let dir = bx * a.cos() + by * a.sin();
                    r0[s] = out.push_vert(root + dir * wid, (dir + n * 0.4).norm(), Vec2::new(s as f32 / 3.0, 0.0));
                    out.colors.push(root_c);
                    r1v[s] = out.push_vert(mid + dir * (wid * 0.48), (dir + dir1 * 0.35).norm(), Vec2::new(s as f32 / 3.0, 0.55));
                    out.colors.push(mid_c);
                }
                let vt = out.push_vert(tip, dir2, Vec2::new(0.5, 1.0));
                out.colors.push(tip_c);
                for s in 0..3 {
                    let sn = (s + 1) % 3;
                    out.push_quad(r0[s], r0[sn], r1v[sn], r1v[s]);
                    out.push_tri(r1v[s], r1v[sn], vt);
                }
            }
            CoatShape::Clump => {
                let ctr = pos - n * (wid * 0.22);
                let mut ring = [0u32; 5];
                for s in 0..5 {
                    let a = ang0 + (s as f32) * (std::f32::consts::TAU / 5.0);
                    let rj = wid * (0.78 + 0.36 * rand01(h ^ (s as u32 * 131 + 19)));
                    let dir = tx * a.cos() + ty * a.sin();
                    ring[s] = out.push_vert(ctr + dir * rj, (dir * 0.7 + n * 0.7).norm(), Vec2::new(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()));
                    out.colors.push(root_c);
                }
                let apex = out.push_vert(ctr + n * len, n, Vec2::new(0.5, 0.5));
                out.colors.push(tip_c);
                for s in 0..5 {
                    let sn = (s + 1) % 5;
                    out.push_tri(ring[s], ring[sn], apex);
                }
            }
            CoatShape::Spike => {
                let ctr = pos - n * (wid * 0.2);
                let axis = (n * (1.0 - droop_f.abs() * 0.45) + Vec3::new(0.0, -droop_f * 0.5, 0.0)).norm();
                let (bx, by) = basis_from_dir(axis);
                let mut ring = [0u32; 4];
                for s in 0..4 {
                    let a = ang0 + (s as f32) * (std::f32::consts::FRAC_PI_2);
                    let dir = bx * a.cos() + by * a.sin();
                    ring[s] = out.push_vert(ctr + dir * wid, (dir * 0.8 + axis * 0.4).norm(), Vec2::new(s as f32 * 0.25, 0.0));
                    out.colors.push(root_c);
                }
                let apex = out.push_vert(ctr + axis * len, axis, Vec2::new(0.5, 1.0));
                out.colors.push(tip_c);
                for s in 0..4 {
                    let sn = (s + 1) % 4;
                    out.push_tri(ring[s], ring[sn], apex);
                }
            }
            CoatShape::Crystal => {
                let ctr = pos - n * (wid * 0.3);
                let tilt = (tx * ang0.cos() + ty * ang0.sin()) * (0.22 + 0.36 * rand01(h ^ 0x5555_aaaa));
                let axis = (n + tilt).norm();
                let (bx, by) = basis_from_dir(axis);
                let shoulder = ctr + axis * (len * 0.72);
                let tip = ctr + axis * len;
                let mut r0 = [0u32; 6];
                let mut r1v = [0u32; 6];
                for s in 0..6 {
                    let a = ang0 + (s as f32) * (std::f32::consts::TAU / 6.0);
                    let dir = bx * a.cos() + by * a.sin();
                    r0[s] = out.push_vert(ctr + dir * wid, dir, Vec2::new(s as f32 / 6.0, 0.0));
                    out.colors.push(root_c);
                    r1v[s] = out.push_vert(shoulder + dir * (wid * 0.88), (dir * 0.85 + axis * 0.35).norm(), Vec2::new(s as f32 / 6.0, 0.72));
                    out.colors.push(mid_c);
                }
                let vt = out.push_vert(tip, axis, Vec2::new(0.5, 1.0));
                out.colors.push(tip_c);
                for s in 0..6 {
                    let sn = (s + 1) % 6;
                    out.push_quad(r0[s], r0[sn], r1v[sn], r1v[s]);
                    out.push_tri(r1v[s], r1v[sn], vt);
                }
            }
            CoatShape::Scale | CoatShape::Leaf => {
                let is_scale = matches!(params.shape, CoatShape::Scale);
                let rich_blade = params.fold > 1e-3 || params.double_sided || params.rosette > 1 || !matches!(params.orient, CoatOrient::Normal);
                if !rich_blade {
                    let fwd = if is_scale {
                        let g = Vec3::new(0.0, -1.0, 0.0);
                        let proj = g - n * g.dot(n);
                        if proj.len() > 0.05 { proj.norm() } else { tx }
                    } else {
                        (n * 0.72 + (tx * ang0.cos() + ty * ang0.sin()) * 0.68).norm()
                    };
                    let lift = if is_scale { n * (wid * 0.32) } else { n * (len * 0.24) };
                    let side = fwd.cross(n).norm();
                    let p_root = pos + n * (wid * 0.08);
                    let p_l = p_root + fwd * (len * 0.48) + side * wid + lift * 0.5;
                    let p_r = p_root + fwd * (len * 0.48) - side * wid + lift * 0.5;
                    let p_tip = p_root + fwd * len + lift + Vec3::new(0.0, -droop_f * len * 0.25, 0.0);
                    let a = out.push_vert(p_root, n, Vec2::new(0.5, 0.0)); out.colors.push(root_c);
                    let b = out.push_vert(p_l, n, Vec2::new(1.0, 0.5)); out.colors.push(mid_c);
                    let c = out.push_vert(p_r, n, Vec2::new(0.0, 0.5)); out.colors.push(mid_c);
                    let d = out.push_vert(p_tip, n, Vec2::new(0.5, 1.0)); out.colors.push(tip_c);
                    out.push_tri(a, b, d);
                    out.push_tri(a, d, c);
                } else {
                    super::organic_coat_blade::emit_folded_blade_rosette(
                        &mut out, pos, n, tx, ty, ang0, h, len, wid, droop_f, root_c, mid_c, tip_c, params,
                    );
                }
            }
        }
    }

    if !params.keep_base {
        *mesh = out;
        return;
    }
    if params.base_shrink > 1e-4 && mesh.normals.len() == mesh.positions.len() {
        for i in 0..mesh.positions.len() {
            mesh.positions[i][0] -= mesh.normals[i][0] * params.base_shrink;
            mesh.positions[i][1] -= mesh.normals[i][1] * params.base_shrink;
            mesh.positions[i][2] -= mesh.normals[i][2] * params.base_shrink;
        }
    }
    if let Some(bc) = params.base_c {
        for c in &mut mesh.colors {
            *c = bc;
        }
    }
    mesh.merge(&out);
}
