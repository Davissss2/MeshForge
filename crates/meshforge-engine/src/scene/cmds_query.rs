// Programmatic Spatial Query, Numeric Pose Introspection & Dry-Run DSL Linter for AI Agents
// Gives AI agents Blender bpy/BVHTree-level geometric truth in <2ms without burning vision tokens.

use serde_json::{json, Value};

use crate::math::{Mat4, Vec3};
use crate::mesh::{has_degenerate_uvs, is_mostly_closed, signed_volume, Mesh};
use super::eval::parse_vec3;
use super::SceneEngine;

#[inline]
fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

#[inline]
fn arr3(v: Vec3) -> [f32; 3] {
    [round3(v.x), round3(v.y), round3(v.z)]
}

fn world_mesh_aabb(mesh: &Mesh, wm: Mat4) -> (Vec3, Vec3) {
    if mesh.positions.is_empty() {
        let p = wm.transform_point(Vec3::ZERO);
        return (p, p);
    }
    let mut bmin = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut bmax = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &p in &mesh.positions {
        let wp = wm.transform_point(Vec3::from_arr(p));
        bmin = bmin.min(wp);
        bmax = bmax.max(wp);
    }
    (bmin, bmax)
}

fn ray_aabb_hit(ro: Vec3, rd: Vec3, bmin: Vec3, bmax: Vec3, max_t: f32) -> bool {
    let mut tmin = 0.0f32;
    let mut tmax = max_t;
    let orig = [ro.x, ro.y, ro.z];
    let dir = [rd.x, rd.y, rd.z];
    let mn = [bmin.x, bmin.y, bmin.z];
    let mx = [bmax.x, bmax.y, bmax.z];
    for a in 0..3 {
        if dir[a].abs() < 1e-8 {
            if orig[a] < mn[a] || orig[a] > mx[a] {
                return false;
            }
        } else {
            let inv = 1.0 / dir[a];
            let mut t1 = (mn[a] - orig[a]) * inv;
            let mut t2 = (mx[a] - orig[a]) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return false;
            }
        }
    }
    tmax >= 0.0
}

fn ray_tri_hit(ro: Vec3, rd: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<(f32, Vec3)> {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let p = rd.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = ro - v0;
    let u = tvec.dot(p) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = tvec.cross(e1);
    let v = rd.dot(q) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv_det;
    if t > 1e-5 {
        let mut n = e1.cross(e2).norm();
        if n.dot(rd) > 0.0 {
            n = -n;
        }
        Some((t, n))
    } else {
        None
    }
}

fn aabb_signed_gap(a_min: Vec3, a_max: Vec3, b_min: Vec3, b_max: Vec3) -> (f32, Vec3) {
    let gx = (b_min.x - a_max.x).max(a_min.x - b_max.x);
    let gy = (b_min.y - a_max.y).max(a_min.y - b_max.y);
    let gz = (b_min.z - a_max.z).max(a_min.z - b_max.z);
    if gx <= 0.0 && gy <= 0.0 && gz <= 0.0 {
        // Overlapping: minimum translation axis out of penetration
        let ox = -gx;
        let oy = -gy;
        let oz = -gz;
        let ac = (a_min + a_max) * 0.5;
        let bc = (b_min + b_max) * 0.5;
        if ox <= oy && ox <= oz {
            let s = if ac.x >= bc.x { 1.0 } else { -1.0 };
            (-ox, Vec3::new(s * ox, 0.0, 0.0))
        } else if oy <= oz {
            let s = if ac.y >= bc.y { 1.0 } else { -1.0 };
            (-oy, Vec3::new(0.0, s * oy, 0.0))
        } else {
            let s = if ac.z >= bc.z { 1.0 } else { -1.0 };
            (-oz, Vec3::new(0.0, 0.0, s * oz))
        }
    } else {
        let dx = gx.max(0.0);
        let dy = gy.max(0.0);
        let dz = gz.max(0.0);
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        (dist, Vec3::new(dx, dy, dz))
    }
}

fn parse_time_arg(args: &[String], default_t: f32) -> f32 {
    let mut i = 0;
    while i < args.len() {
        let tok = &args[i];
        if let Some(v) = tok
            .strip_prefix("t=")
            .or_else(|| tok.strip_prefix("time="))
            .or_else(|| tok.strip_prefix("--time="))
        {
            if let Ok(t) = v.parse::<f32>() {
                return t.max(0.0);
            }
        } else if tok == "--time" || tok == "-t" {
            if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<f32>().ok()) {
                return v.max(0.0);
            }
        }
        i += 1;
    }
    default_t
}

fn first_positional_arg<'a>(args: &'a [String]) -> Option<&'a str> {
    let mut i = 0;
    while i < args.len() {
        let tok = &args[i];
        if tok == "--time" || tok == "-t" {
            i += 2;
            continue;
        }
        if tok.starts_with("--") || tok.contains('=') {
            i += 1;
            continue;
        }
        return Some(tok.as_str());
    }
    None
}

impl SceneEngine {
    /// Execute a programmatic spatial/pose/stats query returning structured JSON.
    /// Kinds: `ray`, `clearance`, `contacts`, `bones`, `stats`, `lint`.
    pub fn spatial_query_json(&self, kind: &str, args: &[String]) -> Result<Value, String> {
        let t = parse_time_arg(args, self.state.timeline.time);
        match kind.to_ascii_lowercase().as_str() {
            "ray" | "raycast" => self.query_ray(args, t),
            "clearance" | "dist" | "distance" => self.query_clearance(args, t),
            "contacts" | "collisions" => self.query_contacts(args, t),
            "overlaps" | "obb" => self.query_overlaps_json(args, t),
            "grounded" | "floating" => self.query_grounded_json(args, t),
            "bones" | "pose" | "rig" => self.query_bones(args, t),
            "rig_audit" | "rig_health" => self.query_rig_json(args),
            "anim_audit" | "anim" | "animation" => {
                let samples = args
                    .iter()
                    .find_map(|a| a.strip_prefix("samples=").or_else(|| a.strip_prefix("n=")).and_then(|v| v.parse::<usize>().ok()))
                    .unwrap_or(16)
                    .clamp(4, 64);
                Ok(self.audit_animation(samples))
            }
            "vfx" | "vfx_audit" => self.query_vfx_json(args),
            "obj" | "object" | "xform" | "bounds" | "bbox" => self.query_obj(args, t),
            "stats" | "mesh_stats" | "inspect" => self.query_stats(args, t),
            "library" | "assets" | "list_assets" => {
                let mut dir_opt: Option<&str> = None;
                let mut tag_opt: Option<&str> = None;
                for tok in args {
                    if let Some((k, v)) = tok.split_once('=') {
                        match k.to_ascii_lowercase().as_str() {
                            "dir" | "lib" | "library" => dir_opt = Some(v),
                            "tag" | "filter" => tag_opt = Some(v),
                            _ => {}
                        }
                    } else if tag_opt.is_none() {
                        tag_opt = Some(tok.as_str());
                    }
                }
                let lib_dir = super::asset_lib::default_library_dir(self.base_dir.as_deref(), dir_opt);
                let mut res = super::asset_lib::list_library_assets_json(&lib_dir, tag_opt);
                res["scene_resolved_assets"] = json!(self.state.resolved_assets);
                Ok(res)
            }
            "invariants" | "wt" | "topology" => {
                let target = args.first().map(|s| s.as_str()).unwrap_or("all");
                Ok(self.query_invariants_json(target))
            }
            "section" | "slice" => {
                let obj = args.first().ok_or("usage: query section <objId> <x|y|z> <coord>")?;
                let axis = args.get(1).and_then(|s| s.chars().next()).unwrap_or('y');
                let coord = args.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                Ok(self.query_section_json(obj, axis, coord))
            }
            "craft" | "critique" | "quality" => Ok(self.craft_lint_json()),
            "framing" | "frame" | "cam_check" => Ok(self.query_framing_json(args, t)),
            "audit" | "check" | "preflight" => Ok(self.query_audit_json(args, t)),
            "lint" | "validate" | "dry_run" => {
                let dsl = args.join(" ");
                Ok(self.lint_dsl_json(&dsl))
            }
            _ => Err(format!(
                "unknown query '{}'. Use: ray | clearance | contacts | bones | rig_audit | anim_audit | vfx | obj | stats | invariants | section | craft | framing | audit | lint",
                kind
            )),
        }
    }

    fn query_ray(&self, args: &[String], t: f32) -> Result<Value, String> {
        if args.len() < 2 {
            return Err("usage: query ray <ox,oy,oz> <dx,dy,dz> [t=0]".into());
        }
        let ro_s = args[0].trim_start_matches('@');
        let rd_idx = if args[1] == "->" { 2 } else { 1 };
        let rd_s = args
            .get(rd_idx)
            .ok_or("usage: query ray <ox,oy,oz> <dx,dy,dz> [t=0]")?
            .trim_start_matches('@');
        let ro = Vec3::from_arr(parse_vec3(ro_s));
        let rd = Vec3::from_arr(parse_vec3(rd_s)).norm();

        let built = self.build_all_meshes_at(t);
        let mut best: Option<(f32, String, Vec3, Vec3, usize)> = None;
        for (obj, mesh, wm) in built {
            if obj.is_ref || mesh.indices.len() < 3 {
                continue;
            }
            let (bmin, bmax) = world_mesh_aabb(&mesh, wm);
            let max_t = best.as_ref().map(|b| b.0).unwrap_or(1e6);
            if !ray_aabb_hit(ro, rd, bmin, bmax, max_t) {
                continue;
            }
            for (ti, tri) in mesh.indices.chunks_exact(3).enumerate() {
                let v0 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[0] as usize]));
                let v1 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[1] as usize]));
                let v2 = wm.transform_point(Vec3::from_arr(mesh.positions[tri[2] as usize]));
                if let Some((dist, nrm)) = ray_tri_hit(ro, rd, v0, v1, v2) {
                    if best.as_ref().map(|b| dist < b.0).unwrap_or(true) {
                        let pt = ro + rd * dist;
                        best = Some((dist, obj.id.clone(), pt, nrm, ti));
                    }
                }
            }
        }

        if let Some((dist, oid, pt, nrm, ti)) = best {
            Ok(json!({
                "hit": true,
                "time": round3(t),
                "object": oid,
                "distance": round3(dist),
                "point": arr3(pt),
                "normal": arr3(nrm),
                "tri_index": ti
            }))
        } else {
            Ok(json!({ "hit": false, "time": round3(t) }))
        }
    }

    fn query_clearance(&self, args: &[String], t: f32) -> Result<Value, String> {
        if args.len() < 2 {
            return Err("usage: query clearance <objA> <objB> [t=0]".into());
        }
        let a_id = &args[0];
        let b_id = &args[1];
        let built = self.build_all_meshes_at(t);
        let entry_a = built
            .iter()
            .find(|(o, _, _)| o.id == *a_id)
            .ok_or_else(|| format!("clearance: object '{}' not found", a_id))?;
        let entry_b = built
            .iter()
            .find(|(o, _, _)| o.id == *b_id)
            .ok_or_else(|| format!("clearance: object '{}' not found", b_id))?;

        let (a_min, a_max) = world_mesh_aabb(&entry_a.1, entry_a.2);
        let (b_min, b_max) = world_mesh_aabb(&entry_b.1, entry_b.2);
        let (signed_gap, sep_vec) = aabb_signed_gap(a_min, a_max, b_min, b_max);

        // Sampled vertex-to-surface minimum distance (exact point-to-triangle distance -> accurate for large floor/wall slabs!)
        let step_a = (entry_a.1.positions.len() / 96).max(1);
        let tri_cnt_b = entry_b.1.indices.len() / 3;
        let tri_step_b = (tri_cnt_b / 256).max(1);
        let point_tri_dist_sq = |p: Vec3, a: Vec3, b: Vec3, c: Vec3| -> f32 {
            let ab = b - a;
            let ac = c - a;
            let ap = p - a;
            let d1 = ab.dot(ap);
            let d2 = ac.dot(ap);
            if d1 <= 0.0 && d2 <= 0.0 { return (p - a).len_sq(); }
            let bp = p - b;
            let d3 = ab.dot(bp);
            let d4 = ac.dot(bp);
            if d3 >= 0.0 && d4 <= d3 { return (p - b).len_sq(); }
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                let v = d1 / (d1 - d3).max(1e-8);
                return (p - (a + ab * v)).len_sq();
            }
            let cp = p - c;
            let d5 = ab.dot(cp);
            let d6 = ac.dot(cp);
            if d6 >= 0.0 && d5 <= d6 { return (p - c).len_sq(); }
            let vb = d5 * d2 - d1 * d6;
            if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                let w = d2 / (d2 - d6).max(1e-8);
                return (p - (a + ac * w)).len_sq();
            }
            let va = d3 * d6 - d5 * d4;
            if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-8);
                return (p - (b + (c - b) * w)).len_sq();
            }
            let denom = 1.0 / (va + vb + vc).max(1e-8);
            let v = vb * denom;
            let w = vc * denom;
            (p - (a + ab * v + ac * w)).len_sq()
        };
        let mut min_surf_d2 = f32::INFINITY;
        if tri_cnt_b > 0 {
            let tris_b: Vec<(Vec3, Vec3, Vec3)> = (0..tri_cnt_b)
                .step_by(tri_step_b)
                .map(|ti| {
                    let i0 = entry_b.1.indices[ti * 3] as usize;
                    let i1 = entry_b.1.indices[ti * 3 + 1] as usize;
                    let i2 = entry_b.1.indices[ti * 3 + 2] as usize;
                    (
                        entry_b.2.transform_point(Vec3::from_arr(entry_b.1.positions[i0])),
                        entry_b.2.transform_point(Vec3::from_arr(entry_b.1.positions[i1])),
                        entry_b.2.transform_point(Vec3::from_arr(entry_b.1.positions[i2])),
                    )
                })
                .collect();
            for pa in entry_a.1.positions.iter().step_by(step_a) {
                let wa = entry_a.2.transform_point(Vec3::from_arr(*pa));
                for &(t0, t1, t2) in &tris_b {
                    let d2 = point_tri_dist_sq(wa, t0, t1, t2);
                    if d2 < min_surf_d2 {
                        min_surf_d2 = d2;
                    }
                }
            }
        }
        let sampled_min_dist = if min_surf_d2.is_finite() { min_surf_d2.sqrt() } else { 0.0 };

        Ok(json!({
            "time": round3(t),
            "obj_a": a_id,
            "obj_b": b_id,
            "aabb_overlap": signed_gap < 0.0,
            "aabb_signed_gap": round3(signed_gap),
            "sampled_surface_dist": round3(sampled_min_dist),
            "sampled_vertex_dist": round3(sampled_min_dist),
            "separation_vec_a": arr3(sep_vec),
            "a_bounds": [arr3(a_min), arr3(a_max)],
            "b_bounds": [arr3(b_min), arr3(b_max)]
        }))
    }

    fn query_contacts(&self, args: &[String], t: f32) -> Result<Value, String> {
        let filter = first_positional_arg(args).unwrap_or("all");
        let mut eps = 0.05f32;
        let mut limit = 50usize;
        let mut only_penetrating = false;
        let mut include_floor = false;
        let mut rig_filter: Option<String> = None;
        for tok in args {
            if let Some(v) = tok.strip_prefix("eps=") {
                if let Ok(e) = v.parse::<f32>() {
                    eps = e.max(0.0);
                }
            } else if let Some(v) = tok.strip_prefix("limit=").or_else(|| tok.strip_prefix("--limit=")) {
                if let Ok(n) = v.parse::<usize>() {
                    limit = n.clamp(1, 5000);
                }
            } else if let Some(v) = tok.strip_prefix("rig=").or_else(|| tok.strip_prefix("--rig=")) {
                rig_filter = Some(v.to_string());
            } else if tok == "--penetrating" || tok == "penetrating=1" || tok == "only_penetrating=1" {
                only_penetrating = true;
            } else if tok == "--include-floor" || tok == "include_floor=1" {
                include_floor = true;
            }
        }
        let rig_prefix = rig_filter.as_deref().map(|r| format!("{}:", r));
        let built = self.build_all_meshes_at(t);
        let mut items: Vec<(&str, Vec3, Vec3, bool)> = Vec::new();
        for (o, m, wm) in &built {
            if o.is_ref || !o.visible || m.positions.is_empty() {
                continue;
            }
            if let Some(ref rp) = rig_prefix {
                let on_rig = o.rig_attach.as_deref().map(|ra| ra.starts_with(rp.as_str())).unwrap_or(false);
                if !on_rig {
                    continue;
                }
            }
            let (mn, mx) = world_mesh_aabb(m, *wm);
            // Skip collapsed zero-scale hidden VFX placeholders
            if (mx - mn).len_sq() < 1e-8 {
                continue;
            }
            let is_floor_slab = matches!(o.kind.as_str(), "plane" | "floor" | "terrain")
                || (mn.y <= 0.01 && mx.y <= 0.035 && (mx.x - mn.x).max(mx.z - mn.z) > 0.25);
            items.push((o.id.as_str(), mn, mx, is_floor_slab));
        }

        let mut floor_contacts = Vec::new();
        for &(id, mn, _, is_floor_slab) in &items {
            if !include_floor && is_floor_slab {
                continue;
            }
            if filter != "all" && filter != "*" && !super::cmds_ai::matches_wildcard(id, filter) {
                continue;
            }
            if mn.y <= eps {
                floor_contacts.push(json!({
                    "object": id,
                    "min_y": round3(mn.y),
                    "sunk": mn.y < -0.005
                }));
            }
        }

        let mut pair_contacts = Vec::new();
        let mut total_pairs = 0usize;
        let mut penetrating_count = 0usize;
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let (id_a, a_min, a_max, fl_a) = items[i];
                let (id_b, b_min, b_max, fl_b) = items[j];
                if !include_floor && fl_a && fl_b {
                    continue;
                }
                if filter != "all" && filter != "*"
                    && !super::cmds_ai::matches_wildcard(id_a, filter)
                    && !super::cmds_ai::matches_wildcard(id_b, filter)
                {
                    continue;
                }
                let (gap, sep) = aabb_signed_gap(a_min, a_max, b_min, b_max);
                if gap <= eps {
                    let pen = gap < -0.002;
                    if pen {
                        penetrating_count += 1;
                    }
                    if only_penetrating && !pen {
                        continue;
                    }
                    total_pairs += 1;
                    if pair_contacts.len() < limit {
                        pair_contacts.push(json!({
                            "a": id_a,
                            "b": id_b,
                            "gap": round3(gap),
                            "penetrating": pen,
                            "separation_vec_a": arr3(sep)
                        }));
                    }
                }
            }
        }

        let total_floor = floor_contacts.len();
        floor_contacts.truncate(limit);

        Ok(json!({
            "time": round3(t),
            "eps": round3(eps),
            "total_floor_contacts": total_floor,
            "total_pair_contacts": total_pairs,
            "penetrating_count": penetrating_count,
            "truncated": total_pairs > pair_contacts.len() || total_floor > floor_contacts.len(),
            "floor_contacts": floor_contacts,
            "pair_contacts": pair_contacts
        }))
    }

    fn query_bones(&self, args: &[String], t: f32) -> Result<Value, String> {
        let rig_id = first_positional_arg(args)
            .or_else(|| self.state.rigs.keys().next().map(|s| s.as_str()))
            .ok_or("query bones: no rig in scene")?;
        let rig = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("query bones: rig '{}' not found", rig_id))?;
        let has_springs = self.state.rigs.values().any(|r| !r.springs.is_empty());
        let nla_clip = self.synthesize_nla_clip_at(t, has_springs);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let obj_map: std::collections::HashMap<&str, &super::SceneObject> =
            self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let (rig_world_poses, _) = self.solve_all_rigs_at(t, clip, &obj_map);
        let world_pose = rig_world_poses
            .get(rig_id)
            .cloned()
            .unwrap_or_else(|| rig.compute_pose_matrices(clip, t).0);

        let mut bones_json = Vec::with_capacity(rig.bones.len());
        let mut min_foot_y = f32::INFINITY;
        let mut com_sum = Vec3::ZERO;
        let mut com_w = 0.0f32;
        for (bi, b) in rig.bones.iter().enumerate() {
            let wm = world_pose[bi];
            let head = wm.transform_point(Vec3::ZERO);
            let local_tail = Vec3::from_arr(b.tail) - Vec3::from_arr(b.head);
            let tail = wm.transform_point(local_tail);
            let len = (tail - head).len();
            let low = b.name.to_ascii_lowercase();
            if low.contains("foot") || low.contains("leg") || low.contains("ankle") || low.contains("toe") {
                min_foot_y = min_foot_y.min(head.y).min(tail.y);
            }
            let mw = if low.contains("hip") || low.contains("pelvis") || low.contains("torso") {
                4.0
            } else if low.contains("chest") || low.contains("spine") {
                3.0
            } else {
                1.0
            };
            com_sum = com_sum + ((head + tail) * 0.5) * mw;
            com_w += mw;
            bones_json.push(json!({
                "name": b.name,
                "parent": b.parent,
                "head": arr3(head),
                "tail": arr3(tail),
                "length": round3(len)
            }));
        }
        let com = if com_w > 1e-4 { com_sum / com_w } else { Vec3::ZERO };
        Ok(json!({
            "rig": rig.id,
            "time": round3(t),
            "bone_count": rig.bones.len(),
            "min_foot_y": if min_foot_y.is_finite() { json!(round3(min_foot_y)) } else { Value::Null },
            "center_of_mass": arr3(com),
            "ik_chains": rig.ik_chains.len(),
            "bones": bones_json
        }))
    }

    /// Animated world-space object transform, bounds, floor clearance (`min_y`), basis axes & optional local point probe.
    /// Usage: `query obj <id|pat|all> [t=0.6] [local=0,1.2,0]`
    fn query_obj(&self, args: &[String], t: f32) -> Result<Value, String> {
        let filter = first_positional_arg(args).unwrap_or("all");
        let local_probe: Option<Vec3> = args
            .iter()
            .find_map(|tok| tok.strip_prefix("local=").or_else(|| tok.strip_prefix("pt=")))
            .map(|v| Vec3::from_arr(parse_vec3(v)));
        let built = self.build_all_meshes_at(t);
        let mut items = Vec::new();
        for (o, m, wm) in built {
            if o.is_ref {
                continue;
            }
            if filter != "all" && filter != "*" && !super::cmds_ai::matches_wildcard(&o.id, filter) {
                continue;
            }
            let origin = wm.transform_point(Vec3::ZERO);
            let right = (wm.transform_point(Vec3::new(1.0, 0.0, 0.0)) - origin).norm();
            let up = (wm.transform_point(Vec3::new(0.0, 1.0, 0.0)) - origin).norm();
            let fwd = (wm.transform_point(Vec3::new(0.0, 0.0, 1.0)) - origin).norm();
            let (mn, mx) = if m.positions.is_empty() {
                (origin, origin)
            } else {
                world_mesh_aabb(&m, wm)
            };
            let mut entry = json!({
                "id": o.id,
                "pos": arr3(origin),
                "bounds": [arr3(mn), arr3(mx)],
                "size": arr3(mx - mn),
                "min_y": round3(mn.y),
                "max_y": round3(mx.y),
                "axes": { "right": arr3(right), "up": arr3(up), "fwd": arr3(fwd) }
            });
            if let Some(lp) = local_probe {
                entry["local_world_point"] = json!(arr3(wm.transform_point(lp)));
            }
            items.push(entry);
        }
        if items.is_empty() && filter != "all" && filter != "*" {
            return Err(format!("query obj: '{}' matched 0 visible objects at t={:.2}", filter, t));
        }
        Ok(json!({
            "time": round3(t),
            "count": items.len(),
            "objects": items
        }))
    }

    fn query_stats(&self, args: &[String], t: f32) -> Result<Value, String> {
        let summary_only = args.iter().any(|a| {
            matches!(a.to_ascii_lowercase().as_str(), "--summary" | "-s" | "summary" | "summary=1" | "summary=true")
        });
        let filter = args
            .iter()
            .find_map(|a| a.strip_prefix("--filter=").or_else(|| a.strip_prefix("filter=")))
            .or_else(|| first_positional_arg(args))
            .unwrap_or("all");
        let built = self.build_all_meshes_at(t);
        let mut list = Vec::new();
        let mut total_verts = 0usize;
        let mut total_tris = 0usize;
        let mut open_count = 0usize;
        let mut deg_uv_count = 0usize;
        let mut scene_min = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut scene_max = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut by_tris: Vec<(usize, String, String)> = Vec::new();
        for (o, m, wm) in built {
            if o.is_ref {
                continue;
            }
            if filter != "all" && filter != "*" && !super::cmds_ai::matches_wildcard(&o.id, filter) {
                continue;
            }
            let verts = m.positions.len();
            let tris = m.indices.len() / 3;
            total_verts += verts;
            total_tris += tris;
            let (mn, mx) = world_mesh_aabb(&m, wm);
            if !m.positions.is_empty() {
                scene_min = scene_min.min(mn);
                scene_max = scene_max.max(mx);
            }
            let closed = if tris == 0 { true } else { is_mostly_closed(&m) };
            let deg_uv = if tris == 0 { false } else { has_degenerate_uvs(&m) };
            if !closed && tris > 0 { open_count += 1; }
            if deg_uv && tris > 0 { deg_uv_count += 1; }
            by_tris.push((tris, o.id.clone(), o.kind.clone()));
            if !summary_only {
                let sw_count = self.state.space_switches.iter().filter(|s| s.obj_id == o.id).count();
                let drv_count = self.state.drivers.iter().filter(|d| d.obj_id == o.id).count();
                list.push(json!({
                    "id": o.id,
                    "kind": o.kind,
                    "verts": verts,
                    "tris": tris,
                    "aabb_min": arr3(mn),
                    "aabb_max": arr3(mx),
                    "size": arr3(mx - mn),
                    "closed": closed,
                    "signed_volume": round3(signed_volume(&m)),
                    "inverted_hull": o.inverted_hull,
                    "degenerate_uvs": deg_uv,
                    "morphs": o.morphs.len(),
                    "drivers": drv_count,
                    "space_switches": sw_count
                }));
            }
        }
        if summary_only {
            by_tris.sort_by(|a, b| b.0.cmp(&a.0));
            let top: Vec<Value> = by_tris
                .iter()
                .take(10)
                .map(|(tr, id, kind)| json!({ "id": id, "kind": kind, "tris": tr }))
                .collect();
            let bounds_valid = scene_min.x.is_finite();
            return Ok(json!({
                "time": round3(t),
                "total_objects": by_tris.len(),
                "total_verts": total_verts,
                "total_tris": total_tris,
                "open_meshes": open_count,
                "degenerate_uv_meshes": deg_uv_count,
                "rigs": self.state.rigs.len(),
                "clips": self.state.clips.len(),
                "scene_aabb_min": if bounds_valid { json!(arr3(scene_min)) } else { Value::Null },
                "scene_aabb_max": if bounds_valid { json!(arr3(scene_max)) } else { Value::Null },
                "scene_size": if bounds_valid { json!(arr3(scene_max - scene_min)) } else { Value::Null },
                "top_objects": top
            }));
        }
        Ok(json!({
            "time": round3(t),
            "total_objects": list.len(),
            "total_verts": total_verts,
            "total_tris": total_tris,
            "objects": list
        }))
    }

    /// Dry-run DSL validator: executes DSL on an isolated snapshot and returns structured errors, warnings & stats.
    /// Supports `--strict` flag (passed as line/token from `meshforge lint --strict`) enabling proactive numeric audits.
    pub fn lint_dsl_json(&self, dsl: &str) -> Value {
        let mut strict = false;
        let mut cleaned_lines: Vec<&str> = Vec::new();
        for raw_line in dsl.lines() {
            let tr = raw_line.trim();
            if tr == "--strict" || tr == "strict=1" {
                strict = true;
                continue;
            }
            if let Some(prefix) = tr.strip_suffix(" --strict") {
                strict = true;
                cleaned_lines.push(prefix);
            } else {
                cleaned_lines.push(raw_line);
            }
        }
        let cleaned_dsl = cleaned_lines.join("\n");

        let mut dry = self.snapshot_for_read();
        // Run preprocessor diagnostics directly to capture macro argument count mismatches
        let mut macro_warnings: Vec<String> = Vec::new();
        if let Ok(resolved) = if cleaned_dsl.contains("include") {
            super::include::resolve_includes(
                cleaned_dsl.trim_start_matches('\u{feff}'),
                dry.base_dir.as_deref(),
                dry.restrict_fs_import,
            )
        } else {
            Ok(cleaned_dsl.trim_start_matches('\u{feff}').to_string())
        } {
            let mut diag_vars = dry.state.dsl_vars.clone();
            let mut diag_macros = dry.state.dsl_macros.clone();
            let diag = super::dsl_macro::expand_dsl_with_diagnostics(
                &resolved,
                &mut diag_vars,
                &mut diag_macros,
                &dry.cli_vars,
            );
            macro_warnings = diag.warnings;
        }

        let rep = dry.exec(&cleaned_dsl);
        let mut errors = rep.errors;
        let mut warnings: Vec<String> = macro_warnings;

        // Validate every expanded command's key=val parameters with exact suggestions (e.g. `radius` -> `expand_from`/`expand_to`)
        for raw_ln in cleaned_dsl.lines() {
            for stmt in raw_ln.split(';') {
                let st = stmt.trim();
                if st.is_empty() || st.starts_with('#') || st.starts_with("//") { continue; }
                let toks = super::eval::tokenize(st);
                warnings.extend(super::dsl_suggest::validate_command_params(&toks));
            }
        }

        for o in &dry.state.objects {
            if o.is_ref {
                continue;
            }
            if o.id.contains(',')
                || o.id.contains(';')
                || o.id.chars().next().map(|c| c.is_ascii_digit() || c == '-' || c == '.').unwrap_or(false)
            {
                warnings.push(format!(
                    "suspicious object ID '{}' (kind '{}') — syntax is `<prim> <id> [params]`, check if <id> and <params> were swapped",
                    o.id, o.kind
                ));
            }
        }

        // Validate all material tex= recipes explicitly (never allow silent fallback to unknown texture shaders)
        for (mid, mat) in &dry.state.materials {
            if let Some(ref rec) = mat.texture {
                if let Err(e) = crate::textures::validate_texture_recipe(rec) {
                    errors.push(format!("material '{}' invalid tex=: {}", mid, e));
                }
            }
        }

        // Curve < 2 valid points -> explicit lint error!
        errors.extend(dry.audit_curve_objects());

        // Loft ring jumps / Z-reversals / winding flips / inverted normals -> explicit warning!
        let loft_issues = dry.audit_loft_objects();
        warnings.extend(loft_issues.iter().cloned());

        let total_tris: usize = dry
            .state
            .objects
            .iter()
            .filter(|o| o.visible && !o.is_ref)
            .map(|o| {
                let count = dry.state.instance_arrays.get(&o.id).map(|v| v.len().max(1)).unwrap_or(1);
                (dry.get_object_mesh(o).indices.len() / 3) * count
            })
            .sum();

        let mut out = json!({
            "ok": errors.is_empty() && (!strict || warnings.is_empty()),
            "strict": strict,
            "executed": rep.executed,
            "errors": errors,
            "warnings": warnings,
            "objects": dry.state.objects.len(),
            "rigs": dry.state.rigs.len(),
            "clips": dry.state.clips.len(),
            "total_tris": total_tris
        });

        if strict {
            let t = dry.state.timeline.time;
            let ov = dry.query_overlaps_json(&[], t).unwrap_or_else(|_| json!({}));
            let gr = dry.query_grounded_json(&[], t).unwrap_or_else(|_| json!({}));
            let fr = dry.query_framing_json(&[], t);
            if let Some(n) = ov["overlap_count"].as_u64() {
                if n > 0 {
                    if let Some(arr) = out["warnings"].as_array_mut() {
                        arr.push(json!(format!("strict audit: {} OBB overlap(s) detected", n)));
                    }
                }
            }
            if let Some(n) = gr["floating_count"].as_u64() {
                if n > 0 {
                    if let Some(arr) = out["warnings"].as_array_mut() {
                        arr.push(json!(format!("strict audit: {} floating object(s) detected", n)));
                    }
                }
            }
            if let Some(arr_f) = fr["clipped_objects"].as_array() {
                if !arr_f.is_empty() {
                    if let Some(arr) = out["warnings"].as_array_mut() {
                        arr.push(json!(format!("strict audit: {} object(s) cropped by active camera frustum", arr_f.len())));
                    }
                }
            }
            let has_err = !out["errors"].as_array().map(|a| a.is_empty()).unwrap_or(true);
            let has_warn = !out["warnings"].as_array().map(|a| a.is_empty()).unwrap_or(true);
            out["ok"] = json!(!has_err && !has_warn);
            out["overlaps"] = ov;
            out["grounded"] = gr;
            out["framing"] = fr;
            out["loft_issues"] = json!(loft_issues);
        }
        out
    }
}
