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
    for tok in args {
        if let Some(v) = tok.strip_prefix("t=").or_else(|| tok.strip_prefix("time=")) {
            if let Ok(t) = v.parse::<f32>() {
                return t.max(0.0);
            }
        }
    }
    default_t
}

impl SceneEngine {
    /// Execute a programmatic spatial/pose/stats query returning structured JSON.
    /// Kinds: `ray`, `clearance`, `contacts`, `bones`, `stats`, `lint`.
    pub fn spatial_query_json(&self, kind: &str, args: &[String]) -> Result<Value, String> {
        let t = parse_time_arg(args, self.state.timeline.time);
        match kind.to_ascii_lowercase().as_str() {
            "ray" | "raycast" => self.query_ray(args, t),
            "clearance" | "dist" | "distance" => self.query_clearance(args, t),
            "contacts" | "collisions" | "overlaps" => self.query_contacts(args, t),
            "bones" | "pose" | "rig" => self.query_bones(args, t),
            "stats" | "mesh_stats" | "inspect" => self.query_stats(args, t),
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
            "lint" | "validate" | "dry_run" => {
                let dsl = args.join(" ");
                Ok(self.lint_dsl_json(&dsl))
            }
            _ => Err(format!(
                "unknown query '{}'. Use: ray | clearance | contacts | bones | stats | invariants | section | craft | lint",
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

        // Sampled vertex-to-vertex minimum distance (bounded to 128 samples per mesh -> <0.2ms)
        let step_a = (entry_a.1.positions.len() / 128).max(1);
        let step_b = (entry_b.1.positions.len() / 128).max(1);
        let mut min_v_dist = f32::INFINITY;
        for pa in entry_a.1.positions.iter().step_by(step_a) {
            let wa = entry_a.2.transform_point(Vec3::from_arr(*pa));
            for pb in entry_b.1.positions.iter().step_by(step_b) {
                let wb = entry_b.2.transform_point(Vec3::from_arr(*pb));
                let d2 = (wa - wb).len_sq();
                if d2 < min_v_dist {
                    min_v_dist = d2;
                }
            }
        }
        let sampled_min_dist = if min_v_dist.is_finite() { min_v_dist.sqrt() } else { 0.0 };

        Ok(json!({
            "time": round3(t),
            "obj_a": a_id,
            "obj_b": b_id,
            "aabb_overlap": signed_gap < 0.0,
            "aabb_signed_gap": round3(signed_gap),
            "sampled_vertex_dist": round3(sampled_min_dist),
            "separation_vec_a": arr3(sep_vec),
            "a_bounds": [arr3(a_min), arr3(a_max)],
            "b_bounds": [arr3(b_min), arr3(b_max)]
        }))
    }

    fn query_contacts(&self, args: &[String], t: f32) -> Result<Value, String> {
        let filter = args
            .first()
            .filter(|s| !s.contains('='))
            .map(|s| s.as_str())
            .unwrap_or("all");
        let mut eps = 0.05f32;
        for tok in args {
            if let Some(v) = tok.strip_prefix("eps=") {
                if let Ok(e) = v.parse::<f32>() {
                    eps = e.max(0.0);
                }
            }
        }
        let built = self.build_all_meshes_at(t);
        let mut items: Vec<(&str, Vec3, Vec3)> = Vec::new();
        for (o, m, wm) in &built {
            if o.is_ref || m.positions.is_empty() {
                continue;
            }
            let (mn, mx) = world_mesh_aabb(m, *wm);
            items.push((o.id.as_str(), mn, mx));
        }

        let mut floor_contacts = Vec::new();
        for &(id, mn, _) in &items {
            if filter != "all" && filter != "*" && id != filter {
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
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let (id_a, a_min, a_max) = items[i];
                let (id_b, b_min, b_max) = items[j];
                if filter != "all" && filter != "*" && id_a != filter && id_b != filter {
                    continue;
                }
                let (gap, sep) = aabb_signed_gap(a_min, a_max, b_min, b_max);
                if gap <= eps {
                    pair_contacts.push(json!({
                        "a": id_a,
                        "b": id_b,
                        "gap": round3(gap),
                        "penetrating": gap < -0.002,
                        "separation_vec_a": arr3(sep)
                    }));
                }
            }
        }

        Ok(json!({
            "time": round3(t),
            "eps": round3(eps),
            "floor_contacts": floor_contacts,
            "pair_contacts": pair_contacts
        }))
    }

    fn query_bones(&self, args: &[String], t: f32) -> Result<Value, String> {
        let rig_id = args
            .first()
            .filter(|s| !s.contains('='))
            .map(|s| s.as_str())
            .or_else(|| self.state.rigs.keys().next().map(|s| s.as_str()))
            .ok_or("query bones: no rig in scene")?;
        let rig = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("query bones: rig '{}' not found", rig_id))?;
        let clip = self.active_clip();
        let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);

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

    fn query_stats(&self, args: &[String], t: f32) -> Result<Value, String> {
        let filter = args
            .first()
            .filter(|s| !s.contains('='))
            .map(|s| s.as_str())
            .unwrap_or("all");
        let built = self.build_all_meshes_at(t);
        let mut list = Vec::new();
        let mut total_verts = 0usize;
        let mut total_tris = 0usize;
        for (o, m, wm) in built {
            if o.is_ref {
                continue;
            }
            if filter != "all" && filter != "*" && o.id != filter {
                continue;
            }
            let verts = m.positions.len();
            let tris = m.indices.len() / 3;
            total_verts += verts;
            total_tris += tris;
            let (mn, mx) = world_mesh_aabb(&m, wm);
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
                "closed": is_mostly_closed(&m),
                "signed_volume": round3(signed_volume(&m)),
                "degenerate_uvs": has_degenerate_uvs(&m),
                "morphs": o.morphs.len(),
                "drivers": drv_count,
                "space_switches": sw_count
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

    /// Dry-run DSL validator: executes DSL on an isolated snapshot and returns structured errors/stats.
    pub fn lint_dsl_json(&self, dsl: &str) -> Value {
        let mut dry = self.snapshot_for_read();
        let rep = dry.exec(dsl);
        let total_tris: usize = dry
            .state
            .objects
            .iter()
            .filter(|o| o.visible && !o.is_ref)
            .map(|o| dry.get_object_mesh(o).indices.len() / 3)
            .sum();
        json!({
            "ok": rep.ok,
            "executed": rep.executed,
            "errors": rep.errors,
            "objects": dry.state.objects.len(),
            "rigs": dry.state.rigs.len(),
            "clips": dry.state.clips.len(),
            "total_tris": total_tris
        })
    }
}
