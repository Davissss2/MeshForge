// Universal Layer-1 Surface & Terrain Operations:
// - `terrain_stamp`: flatten, road, river, crater, terrace directly on any terrain/ground mesh
// - `scatter_path`: arc-length instancing along a 3D path with optional surface raycast snapping
// - `project_curve`: project a 3D curve onto any curved mesh surface as a watertight trim strip
// - `seam_groove`: carve recessed panel-line grooves along a curve on any curved mesh surface

use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;
use super::{SceneEngine, SceneObject};
use super::eval::parse_vec3;

fn upsert_scene_obj(engine: &mut SceneEngine, obj: SceneObject) {
    if let Some(ex) = engine.state.objects.iter_mut().find(|o| o.id == obj.id) {
        *ex = obj;
    } else {
        engine.state.objects.push(obj);
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Closest point on 3D segment AB to point P, returning (closest_pt, dist).
fn closest_point_on_seg(p: Vec3, a: Vec3, b: Vec3) -> (Vec3, f32) {
    let ab = b - a;
    let len2 = ab.dot(ab);
    let t = if len2 > 1e-8 { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let q = a + ab * t;
    (q, (p - q).len())
}

/// Closest point on 2D XZ polyline to (x, z), returning (dist_xz, closest_y).
fn dist_to_polyline_xz(x: f32, z: f32, pts: &[Vec3]) -> (f32, f32) {
    if pts.is_empty() {
        return (f32::MAX, 0.0);
    }
    if pts.len() == 1 {
        let dx = x - pts[0].x;
        let dz = z - pts[0].z;
        return ((dx * dx + dz * dz).sqrt(), pts[0].y);
    }
    let mut best_d = f32::MAX;
    let mut best_y = pts[0].y;
    for w in pts.windows(2) {
        let ax = w[0].x;
        let az = w[0].z;
        let bx = w[1].x;
        let bz = w[1].z;
        let dx = bx - ax;
        let dz = bz - az;
        let len2 = dx * dx + dz * dz;
        let t = if len2 > 1e-8 { (((x - ax) * dx + (z - az) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let qx = ax + dx * t;
        let qz = az + dz * t;
        let d = ((x - qx) * (x - qx) + (z - qz) * (z - qz)).sqrt();
        if d < best_d {
            best_d = d;
            best_y = w[0].y + (w[1].y - w[0].y) * t;
        }
    }
    (best_d, best_y)
}

/// Closest point on triangle (a, b, c) to point p (Ericson real-time collision detection).
fn closest_point_on_tri(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 { return a; }

    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 { return b; }

    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3).max(1e-8);
        return a + ab * v;
    }

    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 { return c; }

    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6).max(1e-8);
        return a + ac * w;
    }

    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-8);
        return b + (c - b) * w;
    }

    let denom = 1.0 / (va + vb + vc).max(1e-8);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

/// Exact ray-triangle intersection (Möller–Trumbore).
fn ray_tri(ro: Vec3, rd: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<(f32, Vec3)> {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let h = rd.cross(e2);
    let a = e1.dot(h);
    if a.abs() < 1e-7 { return None; }
    let f = 1.0 / a;
    let s = ro - v0;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = s.cross(e1);
    let v = f * rd.dot(q);
    if v < 0.0 || u + v > 1.0 { return None; }
    let t = f * e2.dot(q);
    if t > 1e-4 {
        let n = e1.cross(e2).norm();
        Some((t, if n.dot(rd) > 0.0 { n * -1.0 } else { n }))
    } else {
        None
    }
}

/// Resample a 3D polyline by arc length into `n` points (`n >= 2`).
fn resample_polyline(pts: &[Vec3], n: usize) -> Vec<Vec3> {
    if pts.len() < 2 || n < 2 {
        return pts.to_vec();
    }
    let mut cum = vec![0.0f32; pts.len()];
    for i in 1..pts.len() {
        cum[i] = cum[i - 1] + (pts[i] - pts[i - 1]).len();
    }
    let total = *cum.last().unwrap_or(&0.0);
    if total < 1e-6 {
        return vec![pts[0]; n];
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let target = total * (i as f32 / (n - 1) as f32);
        let mut seg = 0usize;
        while seg + 1 < pts.len() - 1 && cum[seg + 1] < target {
            seg += 1;
        }
        let seg_len = (cum[seg + 1] - cum[seg]).max(1e-6);
        let f = ((target - cum[seg]) / seg_len).clamp(0.0, 1.0);
        out.push(pts[seg].lerp(pts[seg + 1], f));
    }
    out
}

/// Parse `"x,y,z;..."` or `"x,z;..."` (2D points treated as `(x, 0, z)`).
fn parse_path_points(raw: &str) -> Vec<Vec3> {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    let mut out = Vec::new();
    for seg in trimmed.split(|c| c == ';' || c == '|') {
        let nums: Vec<f32> = seg.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
        if nums.len() >= 3 {
            out.push(Vec3::new(nums[0], nums[1], nums[2]));
        } else if nums.len() == 2 {
            out.push(Vec3::new(nums[0], 0.0, nums[1]));
        }
    }
    out
}

fn project_onto_mesh(mesh: &Mesh, wm: Mat4, p: Vec3, dir_opt: Option<Vec3>) -> (Vec3, Vec3) {
    let mut best_pt = p;
    let mut best_n = Vec3::new(0.0, 1.0, 0.0);
    if let Some(dir) = dir_opt {
        let rd = dir.norm();
        let ro = p - rd * 20.0;
        let mut best_t = f32::MAX;
        for tri in mesh.indices.chunks_exact(3) {
            let v0 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[0] as usize]));
            let v1 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[1] as usize]));
            let v2 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[2] as usize]));
            if let Some((t, n)) = ray_tri(ro, rd, v0, v1, v2) {
                if t < best_t {
                    best_t = t;
                    best_pt = ro + rd * t;
                    best_n = n;
                }
            }
        }
        if best_t < f32::MAX {
            return (best_pt, best_n);
        }
    }
    let mut best_d2 = f32::MAX;
    for tri in mesh.indices.chunks_exact(3) {
        let v0 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[0] as usize]));
        let v1 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[1] as usize]));
        let v2 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[2] as usize]));
        let q = closest_point_on_tri(p, v0, v1, v2);
        let d2 = (p - q).dot(p - q);
        if d2 < best_d2 {
            best_d2 = d2;
            best_pt = q;
            let n = (v1 - v0).cross(v2 - v0).norm();
            best_n = if n.dot(p - q) < 0.0 && d2 > 1e-6 { n * -1.0 } else { n };
        }
    }
    (best_pt, best_n)
}

impl SceneEngine {
    /// `terrain_stamp <id> flatten|road|river|crater|terrace [@x,y,z [-> x2,y2,z2] | path="x,z;..."] [r=2.0 depth=0.6 falloff=0.6 y=.. steps=4]`
    pub(super) fn cmd_terrain_stamp(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: terrain_stamp <terrainId> flatten|road|river|crater|terrace [@x,y,z | path=\"x,z;...\"] [r=2 depth=0.6 falloff=0.6 y=..]")?;
        let mode = args.get(1).ok_or("missing stamp mode: flatten|road|river|crater|terrace")?.to_ascii_lowercase();
        let idx = self.state.objects.iter().position(|o| o.id == *id)
            .ok_or_else(|| format!("terrain object '{}' not found", id))?;

        let mut pts: Vec<Vec3> = Vec::new();
        let mut radius = 2.0f32;
        let mut depth = 0.6f32;
        let mut falloff = 0.6f32;
        let mut target_y: Option<f32> = None;
        let mut steps = 4u32;
        let mut expect_p2 = false;

        for tok in args.get(2..).unwrap_or(&[]) {
            if tok == "->" {
                expect_p2 = true;
            } else if expect_p2 {
                pts.push(Vec3::from_arr(parse_vec3(tok.trim_start_matches('@'))));
                expect_p2 = false;
            } else if let Some(rest) = tok.strip_prefix('@') {
                pts.push(Vec3::from_arr(parse_vec3(rest)));
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "path" | "pts" => pts.extend(parse_path_points(v)),
                    "r" | "rad" | "radius" | "w" => radius = v.parse::<f32>().unwrap_or(2.0).max(0.05),
                    "depth" | "d" | "h" => depth = v.parse::<f32>().unwrap_or(0.6),
                    "falloff" | "blend" | "soft" => falloff = v.parse::<f32>().unwrap_or(0.6).clamp(0.05, 4.0),
                    "y" | "height" | "elev" => target_y = v.parse::<f32>().ok(),
                    "steps" | "levels" => steps = v.parse::<u32>().unwrap_or(4).clamp(2, 24),
                    _ => {}
                }
            }
        }
        if pts.is_empty() {
            pts.push(Vec3::ZERO);
        }

        let obj = self.state.objects[idx].clone();
        let wm = self.world_matrix(&obj.id);
        let inv_wm = wm.inverse();
        let mut mesh = (*self.get_object_mesh(&obj)).clone();

        let world_verts: Vec<Vec3> = mesh.positions.iter().map(|&p| wm.transform_point(Vec3::from_arr(p))).collect();
        // Estimate center elevation if target_y wasn't explicitly set
        let center_y = target_y.unwrap_or_else(|| {
            let mut best_d = f32::MAX;
            let mut best_y = pts[0].y;
            for wp in &world_verts {
                let d = (wp.x - pts[0].x).hypot(wp.z - pts[0].z);
                if d < best_d {
                    best_d = d;
                    best_y = wp.y;
                }
            }
            best_y
        });

        let outer = radius * (1.0 + falloff);
        for (vi, wp) in world_verts.iter().enumerate() {
            let (dist, path_y) = dist_to_polyline_xz(wp.x, wp.z, &pts);
            if dist > outer {
                continue;
            }
            let w_blend = 1.0 - smoothstep(radius, outer, dist);
            let new_y = match mode.as_str() {
                "flatten" | "plateau" | "pad" => wp.y + (center_y - wp.y) * w_blend,
                "road" | "path" => {
                    let tgt = target_y.unwrap_or(if pts.len() >= 2 && path_y.abs() > 1e-4 { path_y } else { center_y });
                    let inner = 1.0 - smoothstep(radius * 0.72, outer, dist);
                    wp.y + (tgt - wp.y) * inner
                }
                "river" | "channel" | "trench" => {
                    let u = (dist / radius).clamp(0.0, 1.0);
                    let carve = (1.0 - u * u) * depth;
                    let berm = if dist > radius * 0.85 {
                        let b = 1.0 - smoothstep(radius * 0.85, outer, dist);
                        b * (1.0 - b) * depth * 0.55
                    } else {
                        0.0
                    };
                    wp.y - carve * w_blend + berm
                }
                "crater" | "impact" => {
                    let u = (dist / radius).clamp(0.0, 1.5);
                    if u < 0.85 {
                        let t = u / 0.85;
                        wp.y - depth * (1.0 - t * t)
                    } else {
                        let rim = ((u - 0.85) / 0.65).clamp(0.0, 1.0);
                        let ridge = (1.0 - rim) * (rim * std::f32::consts::PI).sin();
                        wp.y + depth * 0.35 * ridge
                    }
                }
                "terrace" | "step" => {
                    let span = depth.abs().max(0.2);
                    let q = (wp.y / span * steps as f32).round() / steps as f32 * span;
                    wp.y + (q - wp.y) * w_blend
                }
                _ => return Err(format!("unknown terrain_stamp mode '{}' (use flatten|road|river|crater|terrace)", mode)),
            };
            let local_p = inv_wm.transform_point(Vec3::new(wp.x, new_y, wp.z));
            mesh.positions[vi] = local_p.to_arr();
        }
        mesh.compute_smooth_normals();
        let key = self.register_custom_mesh(mesh);
        let obj_mut = &mut self.state.objects[idx];
        obj_mut.kind = "custom".into();
        obj_mut.params = vec![key];
        obj_mut.mods.clear();
        Ok(())
    }

    /// `scatter_path <srcId> [along] "x,y,z;..." [n=12|step=1.5] [on=<surfaceId>] [align=1] [off=0] [jitter=0] [scale=0.85,1.15] [seed=7]`
    pub(super) fn cmd_scatter_path(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: scatter_path <srcId> [along] \"x,y,z;...\" [n=10|step=1.5] [on=terrain] [align=1]")?;
        let src_obj = self.state.objects.iter().find(|o| o.id == *src_id)
            .ok_or_else(|| format!("source object '{}' not found", src_id))?
            .clone();

        let mut path_raw = String::new();
        let mut count_opt: Option<usize> = None;
        let mut step_opt: Option<f32> = None;
        let mut on_id: Option<String> = None;
        let mut align = true;
        let mut off_y = 0.0f32;
        let mut jitter = 0.0f32;
        let mut s_min = 1.0f32;
        let mut s_max = 1.0f32;
        let mut seed = 7u64;
        let mut prefix = format!("{}_p", src_id);

        let mut i = 1;
        while i < args.len() {
            let tok = &args[i];
            if tok.eq_ignore_ascii_case("along") || tok.eq_ignore_ascii_case("path") {
                i += 1;
                if let Some(p) = args.get(i) { path_raw = p.clone(); }
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "path" | "pts" => path_raw = v.to_string(),
                    "n" | "count" => count_opt = v.parse::<usize>().ok().map(|v| v.clamp(2, 256)),
                    "step" | "spacing" => step_opt = v.parse::<f32>().ok().map(|v| v.max(0.05)),
                    "on" | "surface" | "ground" => on_id = Some(v.to_string()),
                    "align" => align = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "off" | "offset" => off_y = v.parse::<f32>().unwrap_or(0.0),
                    "jitter" => jitter = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "scale" | "s" => {
                        if let Some((a, b)) = v.split_once(',') {
                            s_min = a.parse::<f32>().unwrap_or(1.0).max(0.05);
                            s_max = b.parse::<f32>().unwrap_or(s_min).max(s_min);
                        } else if let Ok(sv) = v.parse::<f32>() {
                            s_min = sv.max(0.05);
                            s_max = s_min;
                        }
                    }
                    "seed" => seed = v.parse::<u64>().unwrap_or(7),
                    "prefix" => prefix = v.to_string(),
                    _ => {}
                }
            } else if path_raw.is_empty() && (tok.contains(',') || tok.contains(';')) {
                path_raw = tok.clone();
            }
            i += 1;
        }
        let raw_pts = parse_path_points(&path_raw);
        if raw_pts.len() < 2 {
            return Err("scatter_path requires at least 2 path points (e.g. \"0,0,0;5,0,3;10,0,0\")".into());
        }
        let total_len: f32 = raw_pts.windows(2).map(|w| (w[1] - w[0]).len()).sum();
        let n = count_opt.unwrap_or_else(|| {
            if let Some(st) = step_opt {
                ((total_len / st).round() as usize + 1).clamp(2, 256)
            } else {
                8
            }
        });
        let sampled = resample_polyline(&raw_pts, n);

        let surf_data = on_id.as_deref().and_then(|sid| {
            let o = self.state.objects.iter().find(|o| o.id == sid)?;
            let m = self.get_object_mesh(o);
            let wm = self.world_matrix(&o.id);
            Some((m, wm))
        });

        let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next_f = || -> f32 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((rng >> 33) as f32) / (u32::MAX as f32 * 0.5)
        };

        for (idx, &p) in sampled.iter().enumerate() {
            let tan = if idx + 1 < sampled.len() {
                (sampled[idx + 1] - p).norm()
            } else {
                (p - sampled[idx - 1]).norm()
            };
            let right = Vec3::new(0.0, 1.0, 0.0).cross(tan).norm();
            let j_lat = (next_f() * 2.0 - 1.0) * jitter;
            let mut pos = p + right * j_lat;
            if let Some((ref sm, swm)) = surf_data {
                let (hit_p, _hit_n) = project_onto_mesh(sm, swm, Vec3::new(pos.x, pos.y + 50.0, pos.z), Some(Vec3::new(0.0, -1.0, 0.0)));
                pos.y = hit_p.y;
            }
            pos.y += off_y;
            let sf = s_min + (s_max - s_min) * next_f();
            let yaw = if align { tan.x.atan2(tan.z).to_degrees() } else { src_obj.rot[1] };

            let mut inst = src_obj.clone();
            inst.id = format!("{}_{}", prefix, idx);
            inst.pos = pos.to_arr();
            inst.rot = [src_obj.rot[0], yaw, src_obj.rot[2]];
            inst.scale = [src_obj.scale[0] * sf, src_obj.scale[1] * sf, src_obj.scale[2] * sf];
            inst.parent = None;
            upsert_scene_obj(self, inst);
        }
        Ok(())
    }

    /// `project_curve <outId> [on] <targetId> "x,y,z;..." [w=0.04 h=0.015 off=0.004 segs=24 dir=nx,ny,nz m=mat]`
    pub(super) fn cmd_project_curve(&mut self, args: &[String]) -> Result<(), String> {
        let out_id = args.first().ok_or("usage: project_curve <outId> [on] <targetId> \"x,y,z;...\" [w=0.04 h=0.015 off=0.004 segs=24 m=mat]")?.clone();
        let (tgt_id, start_idx) = if args.get(1).map(|s| s.eq_ignore_ascii_case("on")).unwrap_or(false) {
            (args.get(2).ok_or("missing targetId")?.clone(), 3usize)
        } else {
            (args.get(1).ok_or("missing targetId")?.clone(), 2usize)
        };
        let tgt_obj = self.state.objects.iter().find(|o| o.id == tgt_id)
            .ok_or_else(|| format!("target object '{}' not found", tgt_id))?
            .clone();
        let tgt_mesh = self.get_object_mesh(&tgt_obj);
        let tgt_wm = self.world_matrix(&tgt_obj.id);

        let mut pts_raw = String::new();
        let mut width = 0.04f32;
        let mut thick = 0.015f32;
        let mut off = 0.003f32;
        let mut segs = 24usize;
        let mut dir_opt: Option<Vec3> = None;
        let mut mat = tgt_obj.material.clone();

        for tok in args.get(start_idx..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "pts" | "path" => pts_raw = v.to_string(),
                    "w" | "width" => width = v.parse::<f32>().unwrap_or(0.04).max(0.002),
                    "h" | "thick" | "t" => thick = v.parse::<f32>().unwrap_or(0.015).max(0.001),
                    "off" | "offset" => off = v.parse::<f32>().unwrap_or(0.003),
                    "segs" | "seg" => segs = v.parse::<usize>().unwrap_or(24).clamp(4, 256),
                    "dir" => dir_opt = Some(Vec3::from_arr(parse_vec3(v))),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            } else if pts_raw.is_empty() && (tok.contains(',') || tok.contains(';')) {
                pts_raw = tok.clone();
            }
        }
        let raw_pts = parse_path_points(&pts_raw);
        if raw_pts.len() < 2 {
            return Err("project_curve needs at least 2 points".into());
        }
        let sampled = resample_polyline(&raw_pts, segs);
        let mut proj_pts = Vec::with_capacity(sampled.len());
        let mut proj_nrms = Vec::with_capacity(sampled.len());
        for &p in &sampled {
            let (hp, hn) = project_onto_mesh(&tgt_mesh, tgt_wm, p, dir_opt);
            proj_pts.push(hp + hn * off);
            proj_nrms.push(hn.norm());
        }

        // Build watertight rectangular trim ribbon hugging the surface normal
        let mut mesh = Mesh::default();
        let hw = width * 0.5;
        for i in 0..proj_pts.len() {
            let tan = if i + 1 < proj_pts.len() {
                (proj_pts[i + 1] - proj_pts[i]).norm()
            } else {
                (proj_pts[i] - proj_pts[i - 1]).norm()
            };
            let n = proj_nrms[i];
            let side = tan.cross(n).norm();
            let u = i as f32 / (proj_pts.len() - 1).max(1) as f32;
            let p_bl = proj_pts[i] - side * hw;
            let p_br = proj_pts[i] + side * hw;
            let p_tr = p_br + n * thick;
            let p_tl = p_bl + n * thick;
            for (vi, pt) in [p_bl, p_br, p_tr, p_tl].iter().enumerate() {
                mesh.positions.push(pt.to_arr());
                mesh.normals.push(n.to_arr());
                mesh.uvs.push([u, vi as f32 / 3.0]);
            }
        }
        let ring = 4u32;
        for i in 0..(proj_pts.len() as u32 - 1) {
            let a = i * ring;
            let b = (i + 1) * ring;
            for k in 0..ring {
                let kn = (k + 1) % ring;
                mesh.indices.extend_from_slice(&[a + k, b + k, b + kn, a + k, b + kn, a + kn]);
            }
        }
        // End caps
        mesh.indices.extend_from_slice(&[0, 3, 2, 0, 2, 1]);
        let last = (proj_pts.len() as u32 - 1) * ring;
        mesh.indices.extend_from_slice(&[last, last + 1, last + 2, last, last + 2, last + 3]);
        mesh.compute_smooth_normals();

        let key = self.register_custom_mesh(mesh);
        let obj = SceneObject {
            id: out_id,
            kind: "custom".into(),
            params: vec![key],
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0, 1.0, 1.0],
            material: mat,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            is_ref: false,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            face_mats: Vec::new(),
            inverted_hull: false,
        };
        upsert_scene_obj(self, obj);
        Ok(())
    }

    /// `seam_groove <targetId> "x,y,z;..." [w=0.05 depth=0.025]`
    pub(super) fn cmd_seam_groove(&mut self, args: &[String]) -> Result<(), String> {
        let tgt_id = args.first().ok_or("usage: seam_groove <targetId> \"x,y,z;...\" [w=0.05 depth=0.025]")?.clone();
        let idx = self.state.objects.iter().position(|o| o.id == tgt_id)
            .ok_or_else(|| format!("target object '{}' not found", tgt_id))?;

        let mut pts_raw = String::new();
        let mut width = 0.05f32;
        let mut depth = 0.025f32;
        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "pts" | "path" => pts_raw = v.to_string(),
                    "w" | "width" => width = v.parse::<f32>().unwrap_or(0.05).max(0.003),
                    "depth" | "d" => depth = v.parse::<f32>().unwrap_or(0.025),
                    _ => {}
                }
            } else if pts_raw.is_empty() && (tok.contains(',') || tok.contains(';')) {
                pts_raw = tok.clone();
            }
        }
        let raw_pts = parse_path_points(&pts_raw);
        if raw_pts.len() < 2 {
            return Err("seam_groove needs at least 2 points".into());
        }

        let obj = self.state.objects[idx].clone();
        let wm = self.world_matrix(&obj.id);
        let inv_wm = wm.inverse();
        let mut mesh = (*self.get_object_mesh(&obj)).clone();
        if mesh.normals.len() != mesh.positions.len() {
            mesh.compute_smooth_normals();
        }
        let sampled = resample_polyline(&raw_pts, 32);
        let proj: Vec<Vec3> = sampled.iter().map(|&p| project_onto_mesh(&mesh, wm, p, None).0).collect();

        for i in 0..mesh.positions.len() {
            let wp = wm.transform_point(Vec3::from_arr(mesh.positions[i]));
            let mut best_d = f32::MAX;
            for seg in proj.windows(2) {
                let (_, d) = closest_point_on_seg(wp, seg[0], seg[1]);
                if d < best_d { best_d = d; }
            }
            if best_d < width {
                let u = 1.0 - (best_d / width);
                let profile = u * u * (3.0 - 2.0 * u); // crisp recessed channel
                let wn = (wm.transform_point(Vec3::from_arr(mesh.positions[i]) + Vec3::from_arr(mesh.normals[i])) - wp).norm();
                let displaced = wp - wn * (depth * profile);
                mesh.positions[i] = inv_wm.transform_point(displaced).to_arr();
            }
        }
        mesh.compute_smooth_normals();
        let key = self.register_custom_mesh(mesh);
        let obj_mut = &mut self.state.objects[idx];
        obj_mut.kind = "custom".into();
        obj_mut.params = vec![key];
        obj_mut.mods.clear();
        Ok(())
    }
}
