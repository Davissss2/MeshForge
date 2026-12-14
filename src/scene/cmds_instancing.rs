// Layer-1 Automatic Orientation (`aim_at`) & Real Geometric Instancing (`curve_array`, `shell_array`).
// Single SceneObject + shared Arc<Mesh> + Vec<InstanceTransform> -> O(1) mesh memory and 1-mesh GLB instancing.

use std::f32::consts::{PI, TAU};

use crate::math::{Mat4, Vec3};
use crate::mesh::parse_points_3d_raw;
use super::cmds_ai::matches_wildcard;
use super::eval::parse_vec3;
use super::types::InstanceTransform;
use super::SceneEngine;

/// Deterministic SplitMix64 PRNG (zero deps) for reproducible procedural scatter & instancing.
struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9e37_79b9_7f4a_7c15))
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

/// Extract Euler degrees `[rx, ry, rz]` matching `Mat4::from_trs` (`Rz * Ry * Rx`) from orthonormal basis `(c0, c1, c2)`.
pub(crate) fn basis_to_euler_deg(c0: Vec3, c1: Vec3, c2: Vec3) -> [f32; 3] {
    let sy = (-c0.z).clamp(-1.0, 1.0);
    let ry = sy.asin();
    let cy = ry.cos();
    let (rx, rz) = if cy.abs() > 1e-5 {
        (c1.z.atan2(c2.z), c0.y.atan2(c0.x))
    } else {
        (0.0, (-c1.x).atan2(c1.y))
    };
    [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()]
}

/// Build Euler degrees `[rx, ry, rz]` aligning local `axis` (`+y|-y|+z|-z|+x|-x`) to unit direction `dir`.
pub(crate) fn aim_euler_deg(dir: Vec3, axis: &str, up_hint: Vec3) -> [f32; 3] {
    if dir.len_sq() < 1e-10 {
        return [0.0; 3];
    }
    let d = dir.norm();
    let mut up = if up_hint.len_sq() > 1e-8 {
        up_hint.norm()
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    if d.dot(up).abs() > 0.995 {
        up = if d.z.abs() < 0.9 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
    }
    let (c0, c1, c2) = match axis.to_ascii_lowercase().as_str() {
        "-y" | "down" => {
            let y = -d;
            let x = y.cross(up).norm();
            let z = x.cross(y).norm();
            (x, y, z)
        }
        "+z" | "z" | "fwd" | "forward" => {
            let z = d;
            let x = up.cross(z).norm();
            let y = z.cross(x).norm();
            (x, y, z)
        }
        "-z" | "back" => {
            let z = -d;
            let x = up.cross(z).norm();
            let y = z.cross(x).norm();
            (x, y, z)
        }
        "+x" | "x" | "right" => {
            let x = d;
            let z = x.cross(up).norm();
            let y = z.cross(x).norm();
            (x, y, z)
        }
        "-x" | "left" => {
            let x = -d;
            let z = x.cross(up).norm();
            let y = z.cross(x).norm();
            (x, y, z)
        }
        // Default `+y` (matches swords, cylinders, cones, blades)
        _ => {
            let y = d;
            let x = y.cross(up).norm();
            let z = x.cross(y).norm();
            (x, y, z)
        }
    };
    basis_to_euler_deg(c0, c1, c2)
}

fn catmull_v3(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    ((p1 * 2.0)
        + (p2 - p0) * t
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
        + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3)
        * 0.5
}

fn sample_catmull_arc_length(ctrl: &[Vec3], count: usize) -> Vec<(Vec3, Vec3, Vec3, Vec3, f32)> {
    let n = ctrl.len();
    let dense_steps = ((n - 1) * 16).clamp(16, 512);
    let mut dense = Vec::with_capacity(dense_steps + 1);
    for i in 0..=dense_steps {
        let u = i as f32 / dense_steps as f32;
        let scaled = u * (n - 1) as f32;
        let seg = (scaled.floor() as usize).min(n - 2);
        let lt = scaled - seg as f32;
        let p0 = ctrl[seg.saturating_sub(1)];
        let p1 = ctrl[seg];
        let p2 = ctrl[(seg + 1).min(n - 1)];
        let p3 = ctrl[(seg + 2).min(n - 1)];
        dense.push(catmull_v3(p0, p1, p2, p3, lt));
    }
    let mut cum = Vec::with_capacity(dense.len());
    cum.push(0.0f32);
    for w in dense.windows(2) {
        cum.push(cum.last().copied().unwrap_or(0.0) + (w[1] - w[0]).len());
    }
    let total_len = cum.last().copied().unwrap_or(1.0).max(1e-5);

    let mut pts = Vec::with_capacity(count);
    let mut us = Vec::with_capacity(count);
    let mut cursor = 0usize;
    for i in 0..count {
        let u = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
        let target_d = u * total_len;
        while cursor + 2 < dense.len() && cum[cursor + 1] < target_d {
            cursor += 1;
        }
        let span = (cum[cursor + 1] - cum[cursor]).max(1e-6);
        let f = ((target_d - cum[cursor]) / span).clamp(0.0, 1.0);
        pts.push(dense[cursor] * (1.0 - f) + dense[cursor + 1] * f);
        us.push(u);
    }

    // Parallel-transport Bishop frame
    let mut out = Vec::with_capacity(count);
    let first_tan = if count >= 2 {
        (pts[1] - pts[0]).norm()
    } else {
        (ctrl[n - 1] - ctrl[0]).norm()
    };
    let init_up = if first_tan.y.abs() < 0.92 {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        Vec3::new(0.0, 0.0, 1.0)
    };
    let mut side = first_tan.cross(init_up).norm();
    for i in 0..count {
        let tan = if count == 1 {
            first_tan
        } else if i == 0 {
            (pts[1] - pts[0]).norm()
        } else if i + 1 == count {
            (pts[count - 1] - pts[count - 2]).norm()
        } else {
            (pts[i + 1] - pts[i - 1]).norm()
        };
        let proj = side - tan * side.dot(tan);
        if proj.len_sq() > 1e-6 {
            side = proj.norm();
        } else {
            let fb = if tan.y.abs() < 0.92 {
                Vec3::new(0.0, 1.0, 0.0)
            } else {
                Vec3::new(0.0, 0.0, 1.0)
            };
            side = tan.cross(fb).norm();
        }
        let binorm = side.cross(tan).norm();
        out.push((pts[i], tan, side, binorm, us[i]));
    }
    out
}

impl SceneEngine {
    /// `aim_at <obj|pat|@group|cam> <@tx,ty,tz|targetId|rig:bone> [axis=+y|+z|-z|-y|+x|-x] [up=0,1,0]`
    pub(super) fn cmd_aim_at(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args.first().ok_or("usage: aim_at <obj|pat|@group> @tx,ty,tz [axis=+y|+z|-z] [up=0,1,0]")?;
        let target_tok = args.get(1).ok_or("aim_at: missing target (@tx,ty,tz or object/socket/rig:bone)")?;
        let target_world = if let Some(rest) = target_tok.strip_prefix('@') {
            Vec3::from_arr(self.try_resolve_pos_expr(rest)?)
        } else if let Some(wp) = self.resolve_anchor_world_pos_at(target_tok, self.state.timeline.time) {
            wp
        } else {
            Vec3::from_arr(self.try_resolve_pos_expr(target_tok)?)
        };

        let mut axis = "+y".to_string();
        let mut up_hint = Vec3::new(0.0, 1.0, 0.0);
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "axis" | "ax" | "a" => axis = v.to_string(),
                    "up" => up_hint = Vec3::from_arr(parse_vec3(v)),
                    _ => {}
                }
            } else if matches!(tok.to_ascii_lowercase().as_str(), "+y" | "-y" | "+z" | "-z" | "+x" | "-x") {
                axis = tok.clone();
            }
        }

        if pat.eq_ignore_ascii_case("cam") || pat.eq_ignore_ascii_case("camera") {
            self.state.camera.target = target_world.to_arr();
            return Ok(());
        }
        if let Some(lid) = pat.strip_prefix("light:") {
            let mut found = false;
            for l in &mut self.state.lights {
                if matches_wildcard(&l.id, lid) {
                    l.target = target_world.to_arr();
                    found = true;
                }
            }
            if found {
                return Ok(());
            }
            return Err(format!("aim_at: light '{}' not found", lid));
        }

        let target_ids: Vec<String> = if let Some(gname) = pat.strip_prefix('@') {
            self.state
                .groups
                .get(gname)
                .cloned()
                .ok_or_else(|| format!("aim_at: group '@{}' not found", gname))?
        } else {
            self.state
                .objects
                .iter()
                .filter(|o| matches_wildcard(&o.id, pat))
                .map(|o| o.id.clone())
                .collect()
        };
        if target_ids.is_empty() {
            return Err(format!("aim_at: '{}' matched 0 objects", pat));
        }

        let mut updates: Vec<(String, [f32; 3])> = Vec::with_capacity(target_ids.len());
        for oid in &target_ids {
            let Some(obj) = self.state.objects.iter().find(|o| o.id == *oid) else { continue };
            let (dir_local, up_local) = if let Some(ref pid) = obj.parent {
                let p_inv = self.rest_world_matrix(pid).inverse();
                let tgt_l = p_inv.transform_point(target_world);
                let u4 = p_inv.transform_vec4(up_hint.x, up_hint.y, up_hint.z, 0.0);
                (tgt_l - Vec3::from_arr(obj.pos), Vec3::new(u4[0], u4[1], u4[2]))
            } else {
                (target_world - Vec3::from_arr(obj.pos), up_hint)
            };
            if dir_local.len_sq() > 1e-10 {
                updates.push((oid.clone(), aim_euler_deg(dir_local, &axis, up_local)));
            }
        }
        for (oid, rot) in updates {
            if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == oid) {
                o.rot = rot;
            }
        }
        Ok(())
    }

    /// `curve_array <src_obj> along "p0|p1|..." count=N [spread=0.4 twist=.. scale_min=.. scale_max=.. orient=tangent|random|aim:@x,y,z seed=7]`
    /// Backed by true geometric instancing (`SceneState::instance_arrays`), sharing 1 Arc<Mesh> & 1 GLB mesh.
    pub(super) fn cmd_curve_array(&mut self, args: &[String]) -> Result<(), String> {
        // Legacy fallback: `along <splineObjId> <srcObjId> <count>` (when no `along` keyword & no inline curve)
        let has_along_kw = args.iter().any(|a| a.eq_ignore_ascii_case("along"));
        let has_count_kv = args.iter().any(|a| a.to_ascii_lowercase().starts_with("count="));
        if !has_along_kw && !has_count_kv && args.len() >= 3 && args[2].parse::<usize>().is_ok() {
            return self.cmd_along(args);
        }

        if args.len() < 2 {
            return Err("usage: curve_array <src_obj> along \"p0|p1|...\" count=N [spread=0.4 twist=0 scale_min=1 scale_max=1 orient=tangent|random|aim:@x,y,z seed=7]".into());
        }

        // Support both `curve_array <src_obj> along "..."` and `curve_array <outId> <src_obj> along "..."`
        let (explicit_id, src_id, start_idx) = if args.get(1).map(|s| s.eq_ignore_ascii_case("along")).unwrap_or(false) {
            (None, args[0].clone(), 1usize)
        } else if args.get(2).map(|s| s.eq_ignore_ascii_case("along")).unwrap_or(false) {
            (Some(args[0].clone()), args[1].clone(), 2usize)
        } else {
            (None, args[0].clone(), 1usize)
        };

        let src = self
            .state
            .objects
            .iter()
            .find(|o| o.id == src_id)
            .cloned()
            .ok_or_else(|| format!("curve_array: source object '{}' not found", src_id))?;

        let mut curve_spec: Option<String> = None;
        let mut count = 16usize;
        let mut spread = 0.0f32;
        let mut twist_deg = 0.0f32;
        let mut scale_min = 1.0f32;
        let mut scale_max = 1.0f32;
        let mut orient = "tangent".to_string();
        let mut axis = "+y".to_string();
        let mut seed = 7u64;
        let mut out_id_opt = explicit_id;
        let mut hide_src = false;

        let mut i = start_idx;
        while i < args.len() {
            let tok = &args[i];
            if tok.eq_ignore_ascii_case("along") {
                if let Some(next) = args.get(i + 1) {
                    curve_spec = Some(next.clone());
                    i += 2;
                    continue;
                }
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "along" | "curve" | "path" => curve_spec = Some(v.to_string()),
                    "count" | "n" => count = v.parse::<usize>().unwrap_or(count).clamp(1, 4096),
                    "spread" | "jitter" | "radius" => spread = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "twist" => twist_deg = v.parse::<f32>().unwrap_or(0.0),
                    "scale_min" | "smin" => scale_min = v.parse::<f32>().unwrap_or(1.0).max(0.01),
                    "scale_max" | "smax" => scale_max = v.parse::<f32>().unwrap_or(1.0).max(0.01),
                    "orient" | "align" => orient = v.to_string(),
                    "axis" => axis = v.to_string(),
                    "seed" => seed = v.parse::<u64>().unwrap_or(7),
                    "id" | "name" => out_id_opt = Some(v.to_string()),
                    "hide_src" => hide_src = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            } else if curve_spec.is_none() && (tok.contains('|') || tok.contains(';')) {
                curve_spec = Some(tok.clone());
            }
            i += 1;
        }

        let spec_str = curve_spec.ok_or("curve_array: missing curve points (use `along \"p0|p1|...\"`)")?;
        let ctrl: Vec<Vec3> = if let Some(cobj) = self.state.objects.iter().find(|o| o.id == spec_str) {
            let wm = self.world_matrix(&cobj.id);
            let raw = parse_points_3d_raw(cobj.params.first().map(|s| s.as_str()).unwrap_or(""));
            raw.into_iter().map(|p| wm.transform_point(p)).collect()
        } else {
            parse_points_3d_raw(&spec_str)
        };
        if ctrl.len() < 2 {
            return Err("curve_array: curve needs at least 2 valid 3D points".into());
        }

        let frames = sample_catmull_arc_length(&ctrl, count);
        let mut rng = Rng64::new(seed);
        let (s_lo, s_hi) = (scale_min.min(scale_max), scale_min.max(scale_max));
        let aim_target: Option<Vec3> = orient
            .strip_prefix("aim:")
            .map(|r| Vec3::from_arr(self.resolve_pos_expr(r.trim_start_matches('@'))));
        let orient_low = orient.to_ascii_lowercase();

        let mut instances = Vec::with_capacity(count);
        for (pos_c, tan, side, binorm, u) in frames {
            let tw = (twist_deg * u).to_radians();
            let (st, ct) = tw.sin_cos();
            let r_side = side * ct + binorm * st;
            let r_bin = binorm * ct - side * st;

            let pos = if spread > 1e-5 {
                let ang = rng.range(0.0, TAU);
                let rad = rng.next_f32().sqrt() * spread;
                let axial = rng.range(-spread * 0.25, spread * 0.25);
                pos_c + r_side * (ang.cos() * rad) + r_bin * (ang.sin() * rad) + tan * axial
            } else {
                pos_c
            };

            let rot = if let Some(tgt) = aim_target {
                aim_euler_deg(tgt - pos, &axis, Vec3::new(0.0, 1.0, 0.0))
            } else if orient_low == "random" {
                [rng.range(-180.0, 180.0), rng.range(-180.0, 180.0), rng.range(-180.0, 180.0)]
            } else if orient_low == "up" || orient_low == "none" {
                [src.rot[0], src.rot[1] + twist_deg * u, src.rot[2]]
            } else {
                // Default `tangent`: align local axis to curve tangent with twisted up vector
                aim_euler_deg(tan, &axis, r_bin)
            };

            let sc_m = if (s_hi - s_lo).abs() > 1e-5 {
                rng.range(s_lo, s_hi)
            } else {
                s_lo
            };
            instances.push(InstanceTransform {
                pos: pos.to_arr(),
                rot,
                scale: [src.scale[0] * sc_m, src.scale[1] * sc_m, src.scale[2] * sc_m],
            });
        }

        let out_id = out_id_opt.unwrap_or_else(|| format!("{}_carray", src_id));
        let mut arr_obj = src.clone();
        arr_obj.id = out_id.clone();
        arr_obj.pos = [0.0, 0.0, 0.0];
        arr_obj.rot = [0.0, 0.0, 0.0];
        arr_obj.scale = [1.0, 1.0, 1.0];
        arr_obj.parent = None;
        arr_obj.rig_attach = None;
        arr_obj.visible = true;

        if hide_src {
            if let Some(s) = self.state.objects.iter_mut().find(|o| o.id == src_id) {
                s.visible = false;
            }
        }
        self.state.objects.retain(|o| o.id != out_id);
        self.state.objects.push(arr_obj);
        self.state.instance_arrays.insert(out_id, instances);
        Ok(())
    }

    /// `shell_array <src_obj> sphere|cyl|cone|ring r=2.0 [h=4] count=N [orient=in|out|up|tangent|random|aim:@x,y,z] [scale_min=..] [scale_max=..] [spread=0] [seed=7] [@cx,cy,cz]`
    pub(super) fn cmd_shell_array(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: shell_array <src_obj> sphere|cyl|cone|ring r=2.0 [h=4] count=N [orient=in|out|up|tangent|random|aim:@x,y,z seed=7]".into());
        }
        let is_shape = |s: &str| matches!(s.to_ascii_lowercase().as_str(), "sphere" | "cyl" | "cylinder" | "cone" | "ring" | "disc");
        let (explicit_id, src_id, shape_idx) = if is_shape(&args[1]) {
            (None, args[0].clone(), 1usize)
        } else if args.len() >= 3 && is_shape(&args[2]) {
            (Some(args[0].clone()), args[1].clone(), 2usize)
        } else {
            (None, args[0].clone(), 1usize)
        };
        let shape = args[shape_idx].to_ascii_lowercase();
        let src = self
            .state
            .objects
            .iter()
            .find(|o| o.id == src_id)
            .cloned()
            .ok_or_else(|| format!("shell_array: source object '{}' not found", src_id))?;

        let mut radius = 2.0f32;
        let mut height = 4.0f32;
        let mut count = 24usize;
        let mut orient = "out".to_string();
        let mut axis = "+y".to_string();
        let mut scale_min = 1.0f32;
        let mut scale_max = 1.0f32;
        let mut spread = 0.0f32;
        let mut seed = 7u64;
        let mut center = Vec3::ZERO;
        let mut out_id_opt = explicit_id;
        let mut hide_src = false;

        for tok in args.get(shape_idx + 1..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                center = Vec3::from_arr(self.try_resolve_pos_expr(rest)?);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "r" | "rad" | "radius" => radius = v.parse::<f32>().unwrap_or(radius).max(0.01),
                    "h" | "height" => height = v.parse::<f32>().unwrap_or(height).max(0.0),
                    "count" | "n" => count = v.parse::<usize>().unwrap_or(count).clamp(1, 4096),
                    "orient" | "align" => orient = v.to_string(),
                    "axis" => axis = v.to_string(),
                    "scale_min" | "smin" => scale_min = v.parse::<f32>().unwrap_or(1.0).max(0.01),
                    "scale_max" | "smax" => scale_max = v.parse::<f32>().unwrap_or(1.0).max(0.01),
                    "spread" | "jitter" => spread = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "seed" => seed = v.parse::<u64>().unwrap_or(7),
                    "pos" | "center" | "c" => center = Vec3::from_arr(self.try_resolve_pos_expr(v.trim_start_matches('@'))?),
                    "id" | "name" => out_id_opt = Some(v.to_string()),
                    "hide_src" => hide_src = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            }
        }

        let mut rng = Rng64::new(seed);
        let (s_lo, s_hi) = (scale_min.min(scale_max), scale_min.max(scale_max));
        let aim_target: Option<Vec3> = orient
            .strip_prefix("aim:")
            .map(|r| Vec3::from_arr(self.resolve_pos_expr(r.trim_start_matches('@'))));
        let orient_low = orient.to_ascii_lowercase();
        let golden = PI * (3.0 - 5.0f32.sqrt());

        let mut instances = Vec::with_capacity(count);
        for i in 0..count {
            let fi = (i as f32 + 0.5) / count as f32;
            let (local_p, out_n, tang) = match shape.as_str() {
                "cyl" | "cylinder" => {
                    let th = i as f32 * golden;
                    let y = (fi - 0.5) * height;
                    let (st, ct) = th.sin_cos();
                    let p = Vec3::new(ct * radius, y, st * radius);
                    let n = Vec3::new(ct, 0.0, st);
                    let t = Vec3::new(-st, 0.0, ct);
                    (p, n, t)
                }
                "cone" => {
                    // Area-weighted vertical distribution along cone surface
                    let v = 1.0 - (1.0 - fi).sqrt();
                    let r_here = radius * (1.0 - v);
                    let y = (v - 0.5) * height;
                    let th = i as f32 * golden;
                    let (st, ct) = th.sin_cos();
                    let p = Vec3::new(ct * r_here, y, st * r_here);
                    let slope = if height > 1e-4 { radius / height } else { 0.5 };
                    let n = Vec3::new(ct, slope, st).norm();
                    let t = Vec3::new(-st, 0.0, ct);
                    (p, n, t)
                }
                "ring" | "disc" => {
                    let th = (i as f32 / count as f32) * TAU;
                    let (st, ct) = th.sin_cos();
                    let y = if spread > 1e-5 { rng.range(-spread, spread) } else { 0.0 };
                    let p = Vec3::new(ct * radius, y, st * radius);
                    let n = Vec3::new(ct, 0.0, st);
                    let t = Vec3::new(-st, 0.0, ct);
                    (p, n, t)
                }
                // Default `sphere`: Golden-angle Fibonacci sphere lattice
                _ => {
                    let y = 1.0 - 2.0 * fi;
                    let r_xy = (1.0 - y * y).max(0.0).sqrt();
                    let th = i as f32 * golden;
                    let (st, ct) = th.sin_cos();
                    let n = Vec3::new(ct * r_xy, y, st * r_xy).norm();
                    let t = Vec3::new(-st, 0.0, ct).norm();
                    (n * radius, n, t)
                }
            };

            let jitter = if spread > 1e-5 && !matches!(shape.as_str(), "ring" | "disc") {
                out_n * rng.range(-spread, spread)
            } else {
                Vec3::ZERO
            };
            let pos = center + local_p + jitter;

            let rot = if let Some(tgt) = aim_target {
                aim_euler_deg(tgt - pos, &axis, Vec3::new(0.0, 1.0, 0.0))
            } else {
                match orient_low.as_str() {
                    "in" | "inward" => aim_euler_deg(-out_n, &axis, Vec3::new(0.0, 1.0, 0.0)),
                    "up" => {
                        let yaw = out_n.x.atan2(out_n.z).to_degrees();
                        [src.rot[0], src.rot[1] + yaw, src.rot[2]]
                    }
                    "tangent" | "tang" => aim_euler_deg(tang, &axis, out_n),
                    "random" | "rand" => [
                        rng.range(-180.0, 180.0),
                        rng.range(-180.0, 180.0),
                        rng.range(-180.0, 180.0),
                    ],
                    // Default `out`
                    _ => aim_euler_deg(out_n, &axis, Vec3::new(0.0, 1.0, 0.0)),
                }
            };

            let sc_m = if (s_hi - s_lo).abs() > 1e-5 {
                rng.range(s_lo, s_hi)
            } else {
                s_lo
            };
            instances.push(InstanceTransform {
                pos: pos.to_arr(),
                rot,
                scale: [src.scale[0] * sc_m, src.scale[1] * sc_m, src.scale[2] * sc_m],
            });
        }

        let out_id = out_id_opt.unwrap_or_else(|| format!("{}_sarray", src_id));
        let mut arr_obj = src.clone();
        arr_obj.id = out_id.clone();
        arr_obj.pos = [0.0, 0.0, 0.0];
        arr_obj.rot = [0.0, 0.0, 0.0];
        arr_obj.scale = [1.0, 1.0, 1.0];
        arr_obj.parent = None;
        arr_obj.rig_attach = None;
        arr_obj.visible = true;

        if hide_src {
            if let Some(s) = self.state.objects.iter_mut().find(|o| o.id == src_id) {
                s.visible = false;
            }
        }
        self.state.objects.retain(|o| o.id != out_id);
        self.state.objects.push(arr_obj);
        self.state.instance_arrays.insert(out_id, instances);
        Ok(())
    }

    /// `wrap_handle <id> along <obj|curve> crossings=12 style=hineri|spiral|ring thick=0.002 [m=..]`
    /// Conforms flat braided/helical/ring wrap directly onto an existing handle object's oval surface (zero floating gap).
    pub(super) fn cmd_wrap_handle(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: wrap_handle <id> along <obj|curve> crossings=12 style=hineri|spiral|ring thick=0.002")?.clone();
        let mut forward_args: Vec<String> = vec![id];
        let mut along_target: Option<String> = None;
        let mut i = 1usize;
        while i < args.len() {
            let tok = &args[i];
            if tok.eq_ignore_ascii_case("along") {
                if let Some(next) = args.get(i + 1) {
                    along_target = Some(next.clone());
                    i += 2;
                    continue;
                }
            } else if let Some(v) = tok.strip_prefix("along=") {
                along_target = Some(v.to_string());
                i += 1;
                continue;
            } else {
                forward_args.push(tok.clone());
            }
            i += 1;
        }
        let mut auto_parent: Option<String> = None;
        if let Some(ref target) = along_target {
            if let Some(obj) = self.state.objects.iter().find(|o| o.id == *target).cloned() {
                let mesh = self.get_object_mesh(&obj);
                let (mn, mx) = mesh.bounds();
                let sx = ((mx.x - mn.x) * 0.5).max(0.004);
                let sz = ((mx.z - mn.z) * 0.5).max(0.004);
                let sy = (mx.y - mn.y).max(0.04);
                let has_rx = forward_args.iter().any(|a| a.starts_with("rx="));
                let has_rz = forward_args.iter().any(|a| a.starts_with("rz="));
                let has_len = forward_args.iter().any(|a| a.starts_with("len=") || a.starts_with("h="));
                if !has_rx { forward_args.push(format!("rx={:.5}", sx)); }
                if !has_rz { forward_args.push(format!("rz={:.5}", sz)); }
                if !has_len { forward_args.push(format!("len={:.5}", sy)); }
                forward_args.push(format!("y0={:.5}", mn.y));
                auto_parent = Some(obj.id);
            } else {
                forward_args.push(format!("curve={}", target));
            }
        }
        if let Some(par) = auto_parent {
            let has_par = forward_args.iter().any(|a| a.starts_with("parent=") || a.starts_with("par="));
            if !has_par {
                forward_args.push(format!("parent={}", par));
            }
        }
        self.cmd_add("wrap_handle", &forward_args)
    }
}
