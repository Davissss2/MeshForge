use std::fs;
use std::path::{Component, Path};
use std::sync::Arc;

use crate::math::{Mat4, Vec3};
use crate::mesh::{csg_boolean_batch_f64, csg_boolean_checked, import_glb_scene, Mesh};
use crate::rig::SkinWeights;
use super::{MaterialDef, SceneEngine, SceneObject};
use super::eval::{parse_scale3, parse_vec3};

impl SceneEngine {

    pub(super) fn register_custom_mesh(&mut self, mesh: Mesh) -> String {
        let key = format!("custom_{}", self.custom_counter);
        self.custom_counter += 1;
        self.custom_meshes.insert(key.clone(), Arc::new(mesh));
        key
    }

    pub(super) fn cmd_bool(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 3 {
            return Err("usage: bool <union|sub|inter> <idA> <idB|b1,b2> [outId] [at=x0,y0,z0|x1,y1,z1] [strict=1]".into());
        }
        let op = args[0].to_lowercase();
        let id_a = &args[1];
        let id_b_raw = &args[2];
        let mut out_id = id_a.clone();
        let mut at_offsets: Vec<[f32; 3]> = Vec::new();
        let mut strict = false;
        let mut remesh_res = 44u32;

        for (idx, tok) in args.iter().skip(3).enumerate() {
            if let Some(v) = tok.strip_prefix("at=") {
                for p in v.split('|').filter(|s| !s.trim().is_empty()) {
                    let c: Vec<f32> = p.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    if c.len() >= 3 {
                        at_offsets.push([c[0], c[1], c[2]]);
                    }
                }
            } else if let Some(v) = tok.strip_prefix("strict=") {
                strict = matches!(v, "1" | "true" | "yes");
            } else if tok.eq_ignore_ascii_case("strict") {
                strict = true;
            } else if let Some(v) = tok.strip_prefix("res=") {
                if let Ok(r) = v.parse::<u32>() { remesh_res = r; }
            } else if idx == 0 && !tok.contains('=') {
                out_id = tok.clone();
            } else if let Ok(r) = tok.parse::<u32>() {
                remesh_res = r;
            }
        }

        let obj_a = self.state.objects.iter().find(|o| o.id == *id_a).ok_or("object A not found")?.clone();
        let mut ma = (*self.get_object_mesh(&obj_a)).clone();
        ma.transform(self.world_matrix(id_a));

        let b_ids: Vec<&str> = id_b_raw.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if b_ids.is_empty() {
            return Err("object B not found".into());
        }

        let is_remesh = op.starts_with("remesh_") || matches!(op.as_str(), "rsub" | "runion" | "rinter");
        let mut res = ma;
        let mut last_inv = None;

        for bid in &b_ids {
            let obj_b = self
                .state
                .objects
                .iter()
                .find(|o| o.id == *bid)
                .ok_or_else(|| format!("object B '{}' not found", bid))?
                .clone();
            let mut mb = (*self.get_object_mesh(&obj_b)).clone();
            mb.transform(self.world_matrix(bid));
            if is_remesh {
                if at_offsets.is_empty() {
                    res = crate::mesh::csg_boolean_remesh(&op, &res, &mb, remesh_res);
                } else {
                    for &off in &at_offsets {
                        let mut inst = mb.clone();
                        inst.transform(Mat4::from_trs(off, [0.0; 3], [1.0; 3]));
                        res = crate::mesh::csg_boolean_remesh(&op, &res, &inst, remesh_res);
                    }
                }
            } else if !at_offsets.is_empty() {
                let (m_out, inv) = csg_boolean_batch_f64(&op, &res, &mb, &at_offsets);
                res = m_out;
                last_inv = Some(inv);
            } else {
                let (m_out, inv) = csg_boolean_checked(&op, &res, &mb);
                res = m_out;
                last_inv = Some(inv);
            }
        }

        if strict {
            let inv = last_inv.unwrap_or_else(|| crate::mesh::compute_invariants(&res));
            if !inv.watertight {
                return Err(format!(
                    "strict bool {} failed watertight check: {} (centroid={:?})",
                    op, inv.compact_tag(), inv.problem_centroid
                ));
            }
        }

        // Re-center pivot around mesh bounding center so future transforms feel natural
        let (mn, mx) = res.bounds();
        let center = (mn + mx) * 0.5;
        res.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
        let ckey = self.register_custom_mesh(res);

        // Remove consumed non-helper inputs if outId replaces idA (keep `_`-prefixed local cutters reusable!)
        if out_id == *id_a {
            self.state.objects.retain(|o| {
                o.id != *id_a && (!b_ids.contains(&o.id.as_str()) || o.id.starts_with('_'))
            });
        } else {
            self.state.objects.retain(|o| o.id != out_id);
        }

        self.state.objects.push(SceneObject {
            id: out_id,
            kind: "custom".into(),
            params: vec![ckey],
            pos: center.to_arr(),
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: obj_a.material,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: obj_a.face_mats,
        });
        Ok(())
    }

    fn world_bounds(&self, obj: &SceneObject) -> (Vec3, Vec3) {
        let m = self.get_object_mesh(obj);
        let wm = self.world_matrix(&obj.id);
        if m.positions.is_empty() {
            return (Vec3::from_arr(obj.pos), Vec3::from_arr(obj.pos));
        }
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            mn = mn.min(wp);
            mx = mx.max(wp);
        }
        (mn, mx)
    }

    fn expand_descendants(&self, seed_ids: &std::collections::HashSet<String>) -> std::collections::HashSet<String> {
        let mut set = seed_ids.clone();
        loop {
            let mut added = false;
            for o in &self.state.objects {
                if !set.contains(&o.id) {
                    if let Some(ref p) = o.parent {
                        if set.contains(p) {
                            set.insert(o.id.clone());
                            added = true;
                        }
                    }
                }
            }
            if !added { break; }
        }
        set
    }

    fn shift_group_rigidly(&mut self, ids: &std::collections::HashSet<String>, y_floor: f32) {
        let mut group_min_y = f32::MAX;
        for o in &self.state.objects {
            if !ids.contains(&o.id) || !o.visible { continue; }
            let m = self.get_object_mesh(o);
            if m.positions.is_empty() { continue; }
            let (mn, _) = self.world_bounds(o);
            if mn.y < group_min_y { group_min_y = mn.y; }
        }
        if !group_min_y.is_finite() || group_min_y == f32::MAX { return; }
        let dy = y_floor - group_min_y;
        // Translate ONLY roots inside `ids` (whose parent is None or outside `ids`) so sub-objects are never squashed!
        for o in &mut self.state.objects {
            if !ids.contains(&o.id) { continue; }
            let parent_in_group = o.parent.as_ref().map(|p| ids.contains(p)).unwrap_or(false);
            if !parent_in_group {
                o.pos[1] += dy;
            }
        }
    }

    pub(super) fn cmd_ground(&mut self, args: &[String]) -> Result<(), String> {
        use std::collections::HashSet;
        let target = args.first().map(|s| s.as_str()).unwrap_or("all");
        let is_env = |o: &SceneObject| o.kind == "plane" || o.kind == "floor" || o.kind == "terrain" || o.kind.starts_with("vfx_");

        if target.eq_ignore_ascii_case("group") {
            // `ground group [y_floor]` OR `ground group <pattern> [y_floor]`
            let (pat_opt, y_floor) = match args.get(1) {
                None => (None, 0.0f32),
                Some(a1) => match a1.parse::<f32>() {
                    Ok(y) => (None, y),
                    Err(_) => (Some(a1.as_str()), args.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0)),
                },
            };
            let seed: HashSet<String> = self.state.objects.iter()
                .filter(|o| o.visible && !is_env(o))
                .filter(|o| pat_opt.map(|p| super::cmds_ai::matches_wildcard(&o.id, p)).unwrap_or(true))
                .map(|o| o.id.clone())
                .collect();
            let full = self.expand_descendants(&seed);
            self.shift_group_rigidly(&full, y_floor);
            return Ok(());
        }

        let y_floor = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);

        if target.eq_ignore_ascii_case("each") || target.eq_ignore_ascii_case("individual") {
            let ids: Vec<String> = self.state.objects.iter().filter(|o| o.visible && !is_env(o)).map(|o| o.id.clone()).collect();
            for id in ids {
                if let Some(obj) = self.state.objects.iter().find(|o| o.id == id).cloned() {
                    let (mn, _) = self.world_bounds(&obj);
                    let dy = y_floor - mn.y;
                    if let Some(mut_o) = self.state.objects.iter_mut().find(|o| o.id == id) {
                        mut_o.pos[1] += dy;
                    }
                }
            }
            return Ok(());
        }

        if target.eq_ignore_ascii_case("all") || target.eq_ignore_ascii_case("scene") {
            // Translate the entire non-environment scene rigidly by global min_y so multi-part props NEVER get squashed individually!
            let all_non_env: HashSet<String> = self.state.objects.iter()
                .filter(|o| o.visible && !is_env(o))
                .map(|o| o.id.clone())
                .collect();
            let full = self.expand_descendants(&all_non_env);
            self.shift_group_rigidly(&full, y_floor);
            return Ok(());
        }

        // Single object or wildcard pattern: include entire child subtree and shift rigidly!
        let seed: HashSet<String> = self.state.objects.iter()
            .filter(|o| super::cmds_ai::matches_wildcard(&o.id, target))
            .map(|o| o.id.clone())
            .collect();
        if seed.is_empty() {
            return Err(format!("ground: object '{}' not found", target));
        }
        let full = self.expand_descendants(&seed);
        self.shift_group_rigidly(&full, y_floor);
        Ok(())
    }

    pub(super) fn cmd_stack(&mut self, args: &[String]) -> Result<(), String> {
        // stack <topId> on <baseId> [gap]  OR  stack <topId> <baseId> [gap]
        if args.len() < 2 {
            return Err("usage: stack <topId> [on] <baseId> [gap]".into());
        }
        let top_id = &args[0];
        let (base_id, gap_idx) = if args[1].eq_ignore_ascii_case("on") && args.len() >= 3 {
            (&args[2], 3)
        } else {
            (&args[1], 2)
        };
        let gap = args.get(gap_idx).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);

        let top = self.state.objects.iter().find(|o| o.id == *top_id).ok_or("top object not found")?.clone();
        let base = self.state.objects.iter().find(|o| o.id == *base_id).ok_or("base object not found")?.clone();
        let (tmn, tmx) = self.world_bounds(&top);
        let (bmn, bmx) = self.world_bounds(&base);
        let tc = (tmn + tmx) * 0.5;
        let bc = (bmn + bmx) * 0.5;

        let dx = bc.x - tc.x;
        let dy = (bmx.y + gap) - tmn.y;
        let dz = bc.z - tc.z;
        let local_delta = self.world_delta_to_local(top_id, Vec3::new(dx, dy, dz));
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *top_id) {
            o.pos[0] += local_delta.x;
            o.pos[1] += local_delta.y;
            o.pos[2] += local_delta.z;
        }
        Ok(())
    }

    pub(super) fn cmd_align(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: align <id> <targetId> [x|y|z|xy|xz|center]".into());
        }
        let id = &args[0];
        let tid = &args[1];
        let mode = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "xz".into());
        let obj = self.state.objects.iter().find(|o| o.id == *id).ok_or("object not found")?.clone();
        let tgt = self.state.objects.iter().find(|o| o.id == *tid).ok_or("target not found")?.clone();
        let (omn, omx) = self.world_bounds(&obj);
        let (tmn, tmx) = self.world_bounds(&tgt);
        let oc = (omn + omx) * 0.5;
        let tc = (tmn + tmx) * 0.5;

        let wdelta = Vec3::new(
            if mode.contains('x') || mode == "center" { tc.x - oc.x } else { 0.0 },
            if mode.contains('y') || mode == "center" { tc.y - oc.y } else { 0.0 },
            if mode.contains('z') || mode == "center" { tc.z - oc.z } else { 0.0 },
        );
        let ldelta = self.world_delta_to_local(id, wdelta);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) {
            o.pos[0] += ldelta.x;
            o.pos[1] += ldelta.y;
            o.pos[2] += ldelta.z;
        }
        Ok(())
    }

    pub(super) fn cmd_fit(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: fit <id> <w,h,d>".into());
        }
        let id = &args[0];
        let dims = parse_scale3(&args[1]);
        let obj = self.state.objects.iter().find(|o| o.id == *id).ok_or("object not found")?.clone();
        let (mn, mx) = self.world_bounds(&obj);
        let cur = mx - mn;
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) {
            if cur.x > 1e-4 && dims[0] > 0.0 { o.scale[0] *= dims[0] / cur.x; }
            if cur.y > 1e-4 && dims[1] > 0.0 { o.scale[1] *= dims[1] / cur.y; }
            if cur.z > 1e-4 && dims[2] > 0.0 { o.scale[2] *= dims[2] / cur.z; }
        }
        Ok(())
    }

    pub(super) fn cmd_join(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: join <newId> <id1|prefix*,...> [m=mat]".into());
        }
        let new_id = args[0].clone();
        let mut mat_opt: Option<String> = None;
        let mut pats: Vec<String> = Vec::new();
        for a in &args[1..] {
            if let Some((k, v)) = a.split_once('=') {
                if k == "m" || k == "mat" { mat_opt = Some(v.to_string()); continue; }
            }
            for s in a.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                pats.push(s.to_string());
            }
        }
        let mut matched: Vec<String> = Vec::new();
        let mut combined = Mesh::new();
        let mut mat = "default".to_string();
        let ids: Vec<(String, String)> = self.state.objects.iter().map(|o| (o.id.clone(), o.material.clone())).collect();
        for (oid, omat) in ids {
            let hit = pats.iter().any(|p| {
                if let Some(pref) = p.strip_suffix('*') { oid.starts_with(pref) } else { oid == *p }
            });
            if !hit { continue; }
            if let Some(o) = self.state.objects.iter().find(|o| o.id == oid).cloned() {
                if matched.is_empty() { mat = omat; }
                let mut m = (*self.get_object_mesh(&o)).clone();
                m.transform(self.world_matrix(&oid));
                combined.merge(&m);
                matched.push(oid);
            }
        }
        if combined.positions.is_empty() {
            return Err("no valid objects to join".into());
        }
        let (mn, mx) = combined.bounds();
        let center = (mn + mx) * 0.5;
        combined.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
        let ckey = self.register_custom_mesh(combined);
        self.state.objects.retain(|o| !matched.contains(&o.id) && o.id != new_id);
        self.state.objects.push(SceneObject {
            id: new_id,
            kind: "custom".into(),
            params: vec![ckey],
            pos: center.to_arr(),
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: mat_opt.unwrap_or(mat),
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
        });
        Ok(())
    }

    pub(super) fn cmd_scatter(&mut self, args: &[String]) -> Result<(), String> {
        // scatter <srcId> [on] <surfId> <count> [seed] [smin,smax]
        if args.len() < 3 {
            return Err("usage: scatter <srcId> on <surfId> <count> [seed] [smin,smax]".into());
        }
        let src_id = &args[0];
        let (surf_id, off) = if args[1].eq_ignore_ascii_case("on") && args.len() >= 4 {
            (&args[2], 3)
        } else {
            (&args[1], 2)
        };
        let count: usize = args.get(off).and_then(|s| s.parse().ok()).unwrap_or(10).clamp(1, 512);
        let mut seed: u64 = 42;
        let mut smin = 0.75f32;
        let mut smax = 1.25f32;
        let mut align_normal = false;
        let mut min_dist = 0.0f32;
        let mut max_slope_deg = 90.0f32;
        let mut y_min = f32::NEG_INFINITY;
        let mut y_max = f32::INFINITY;
        let mut pos_idx = 0usize;
        for tok in args.get(off + 1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "seed" => seed = v.parse().unwrap_or(42),
                    "align" | "normal" => align_normal = v == "1" || v == "true",
                    "min_dist" | "spacing" | "poisson" => min_dist = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "slope" | "slope_max" => max_slope_deg = v.parse::<f32>().unwrap_or(90.0).clamp(0.0, 90.0),
                    "ymin" => y_min = v.parse().unwrap_or(f32::NEG_INFINITY),
                    "ymax" => y_max = v.parse().unwrap_or(f32::INFINITY),
                    "scale" | "s" => {
                        let p: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if !p.is_empty() { smin = p[0]; smax = p.get(1).copied().unwrap_or(p[0]); }
                    }
                    _ => {}
                }
            } else {
                if pos_idx == 0 {
                    if let Ok(sd) = tok.parse::<u64>() { seed = sd; }
                } else if pos_idx == 1 {
                    let p: Vec<f32> = tok.split(',').filter_map(|x| x.parse().ok()).collect();
                    if !p.is_empty() { smin = p[0]; smax = p.get(1).copied().unwrap_or(p[0]); }
                }
                pos_idx += 1;
            }
        }

        let src = self.state.objects.iter().find(|o| o.id == *src_id).ok_or("source object not found")?.clone();
        let surf = self.state.objects.iter().find(|o| o.id == *surf_id).ok_or("surface object not found")?.clone();

        let (src_mn, _) = self.world_bounds(&src);
        let src_base_offset = src.pos[1] - src_mn.y;

        let mut sm = (*self.get_object_mesh(&surf)).clone();
        sm.transform(self.world_matrix(surf_id));
        if sm.indices.len() < 3 {
            return Err("surface has no triangles".into());
        }
        let tri_count = sm.indices.len() / 3;
        // Build area-weighted CDF (filtered by slope_max) so large tris get proportional scatter density
        let min_ny = max_slope_deg.to_radians().cos();
        let mut cdf: Vec<(f32, usize, Vec3)> = Vec::with_capacity(tri_count);
        let mut total_area = 0.0f32;
        for t in 0..tri_count {
            let (Some(&a0), Some(&a1), Some(&a2)) = (
                sm.positions.get(sm.indices[t * 3] as usize),
                sm.positions.get(sm.indices[t * 3 + 1] as usize),
                sm.positions.get(sm.indices[t * 3 + 2] as usize),
            ) else { continue; };
            let p0 = Vec3::from_arr(a0);
            let p1 = Vec3::from_arr(a1);
            let p2 = Vec3::from_arr(a2);
            let cr = (p1 - p0).cross(p2 - p0);
            let area = cr.len() * 0.5;
            if area < 1e-7 { continue; }
            let n = cr * (0.5 / area);
            if n.y < min_ny && max_slope_deg < 89.5 { continue; }
            total_area += area;
            cdf.push((total_area, t, n));
        }
        if cdf.is_empty() {
            return Err("no eligible triangles match scatter slope/area filter".into());
        }
        let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next_f = || -> f32 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((rng >> 33) as f32) / (u32::MAX as f32 * 0.5)
        };

        let mut placed: Vec<Vec3> = Vec::with_capacity(count);
        let min_d2 = min_dist * min_dist;
        let max_attempts = count * 12;
        let mut created_n = 0usize;
        for _ in 0..max_attempts {
            if created_n >= count { break; }
            let target_a = next_f() * total_area;
            let ci = cdf.partition_point(|&(a, _, _)| a < target_a).min(cdf.len() - 1);
            let (_, t_idx, tri_n) = cdf[ci];
            let p0 = Vec3::from_arr(sm.positions[sm.indices[t_idx * 3] as usize]);
            let p1 = Vec3::from_arr(sm.positions[sm.indices[t_idx * 3 + 1] as usize]);
            let p2 = Vec3::from_arr(sm.positions[sm.indices[t_idx * 3 + 2] as usize]);
            let mut r1 = next_f();
            let mut r2 = next_f();
            if r1 + r2 > 1.0 { r1 = 1.0 - r1; r2 = 1.0 - r2; }
            let pt = p0 + (p1 - p0) * r1 + (p2 - p0) * r2;
            if pt.y < y_min || pt.y > y_max { continue; }
            if min_dist > 1e-4 && placed.iter().any(|p| (*p - pt).len_sq() < min_d2) {
                continue;
            }
            placed.push(pt);
            created_n += 1;

            let sc = smin + (smax - smin) * next_f();
            let rot_y = next_f() * 360.0;
            let mut inst = src.clone();
            inst.id = format!("{}_sc{}", src_id, created_n);
            inst.scale = [src.scale[0] * sc, src.scale[1] * sc, src.scale[2] * sc];
            if align_normal {
                let pitch = tri_n.z.atan2(tri_n.y.max(1e-4)).to_degrees();
                let roll = (-tri_n.x).atan2(tri_n.y.max(1e-4)).to_degrees();
                inst.rot = [pitch, rot_y, roll];
            } else {
                inst.rot = [src.rot[0], rot_y, src.rot[2]];
            }
            inst.pos = [pt.x, pt.y + src_base_offset * sc, pt.z];
            inst.parent = None;
            self.state.objects.push(inst);
        }
        Ok(())
    }

    pub(super) fn cmd_import(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: import <id> <path.obj|path.glb> [@x,y,z] [m=mat]".into());
        }
        let id = args[0].clone();
        let path = &args[1];
        if self.restrict_fs_import {
            let p = Path::new(path);
            if p.is_absolute()
                || p.components()
                    .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir))
            {
                return Err("import path must be relative to workspace without '..'".into());
            }
        }
        let mesh = if path.to_lowercase().ends_with(".glb") {
            let bytes = fs::read(path).map_err(|e| format!("read {}: {}", path, e))?;
            Mesh::from_glb(&bytes)?
        } else if path.to_lowercase().ends_with(".vox") {
            let bytes = fs::read(path).map_err(|e| format!("read {}: {}", path, e))?;
            let cell = args[2..].iter().find_map(|t| t.strip_prefix("cell=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.06);
            let (m, grid) = crate::mesh::import_vox_bytes(&bytes, cell)?;
            self.voxel_grids.insert(id.clone(), Arc::new(grid));
            m
        } else {
            let content = fs::read_to_string(path).map_err(|e| format!("read {}: {}", path, e))?;
            let m = Mesh::from_obj(&content);
            if m.positions.is_empty() { return Err("OBJ file had 0 vertices".into()); }
            m
        };
        let ckey = self.register_custom_mesh(mesh);
        let mut pos = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut mat = "default".to_string();
        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "s" | "scale" => scale = parse_scale3(v),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        self.state.objects.retain(|o| o.id != id);
        self.state.objects.push(SceneObject {
            id,
            kind: "custom".into(),
            params: vec![ckey],
            pos,
            rot: [0.0; 3],
            scale,
            material: mat,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
        });
        Ok(())
    }

    /// `import_glb <prefix> <path.glb> [scale=1.0] [rig=1] [anim=1] [@x,y,z]`
    /// Full glTF 2.0 Binary scene/rig/skin/animation/PBR-material importer.
    pub(super) fn cmd_import_glb(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: import_glb <prefix> <path.glb> [scale=1.0] [rig=1] [anim=1] [@x,y,z]".into());
        }
        let prefix = &args[0];
        let path = &args[1];
        if self.restrict_fs_import {
            let p = Path::new(path);
            if p.is_absolute()
                || p.components()
                    .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir))
            {
                return Err("import_glb path must be relative to workspace without '..'".into());
            }
        }
        let mut scale = 1.0f32;
        let mut want_rig = true;
        let mut want_anim = true;
        let mut offset = [0.0f32; 3];
        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') {
                offset = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "s" | "scale" => scale = v.parse().unwrap_or(1.0),
                    "rig" => want_rig = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "anim" => want_anim = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            }
        }
        let bytes = fs::read(path).map_err(|e| format!("read {}: {}", path, e))?;
        let imported = import_glb_scene(&bytes, prefix, scale)?;

        // 1. Register PBR materials
        let mut mat_ids: Vec<String> = Vec::with_capacity(imported.materials.len());
        for im in imported.materials {
            let mut m = MaterialDef::default_mat(&im.name);
            m.color = im.color_hex;
            m.roughness = im.roughness;
            m.metallic = im.metallic;
            m.emissive = im.emissive_hex;
            m.emissive_intensity = im.emissive_intensity;
            m.opacity = im.opacity;
            m.blend = im.blend;
            mat_ids.push(im.name.clone());
            self.state.materials.insert(im.name, m);
        }

        // 2. Register Rigs (shifted by @offset)
        let mut rig_bone_heads: Vec<Vec<[f32; 3]>> = Vec::with_capacity(imported.rigs.len());
        for mut rig in imported.rigs {
            for b in &mut rig.bones {
                b.head[0] += offset[0];
                b.head[1] += offset[1];
                b.head[2] += offset[2];
                b.tail[0] += offset[0];
                b.tail[1] += offset[1];
                b.tail[2] += offset[2];
            }
            let heads: Vec<[f32; 3]> = rig.bones.iter().map(|b| b.head).collect();
            rig_bone_heads.push(heads);
            if want_rig {
                self.state.rigs.insert(rig.id.clone(), rig);
            }
        }

        // 3. Register Objects + preserve exact JOINTS_0/WEIGHTS_0 skin weights
        for obj in imported.objects {
            let vcount = obj.mesh.positions.len();
            let ckey = self.register_custom_mesh(obj.mesh);
            let mat = obj
                .material_idx
                .and_then(|mi| mat_ids.get(mi).cloned())
                .unwrap_or_else(|| "default".to_string());
            if want_rig {
                if let Some(si) = obj.skin_idx {
                    if obj.joints.len() == vcount && obj.weights.len() == vcount {
                        if let Some(heads) = rig_bone_heads.get(si) {
                            self.custom_skin_weights.insert(
                                obj.name.clone(),
                                Arc::new(SkinWeights {
                                    joints: obj.joints,
                                    weights: obj.weights,
                                    bone_heads: heads.clone(),
                                }),
                            );
                        }
                    }
                }
            }
            self.state.objects.retain(|o| o.id != obj.name);
            self.state.objects.push(SceneObject {
                id: obj.name,
                kind: "custom".into(),
                params: vec![ckey],
                pos: offset,
                rot: [0.0; 3],
                scale: [1.0, 1.0, 1.0],
                material: mat,
                parent: None,
                mods: Vec::new(),
                visible: true,
                anim: None,
                rig_attach: None,
                collider: None,
                morphs: Vec::new(),
                is_ref: false,
                face_mats: Vec::new(),
            });
        }

        // 4. Register Animations
        if want_anim {
            let mut first_clip: Option<(String, f32)> = None;
            for clip in imported.clips {
                if first_clip.is_none() {
                    first_clip = Some((clip.name.clone(), clip.duration));
                }
                self.state.clips.insert(clip.name.clone(), clip);
            }
            if let Some((name, dur)) = first_clip {
                self.state.timeline.active_clip = name;
                self.state.timeline.duration = dur.max(0.1);
                self.state.timeline.time = 0.0;
            }
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn import_mesh_bytes(&mut self, raw_name: &str, ext: &str, bytes: &[u8]) -> Result<(String, usize, usize, u64), String> {
        let mesh = if ext.eq_ignore_ascii_case("glb") {
            Mesh::from_glb(bytes)?
        } else if ext.eq_ignore_ascii_case("vox") {
            let (m, _grid) = crate::mesh::import_vox_bytes(bytes, 0.06)?;
            m
        } else {
            let txt = std::str::from_utf8(bytes).map_err(|_| "OBJ must be valid UTF-8")?;
            let m = Mesh::from_obj(txt);
            if m.positions.is_empty() { return Err("OBJ file had 0 vertices".into()); }
            m
        };
        let verts = mesh.positions.len();
        let tris = mesh.indices.len() / 3;
        let clean: String = raw_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c.to_ascii_lowercase() } else { '_' })
            .collect();
        let id = if clean.trim_matches('_').is_empty() { "imported_mesh".into() } else { clean.trim_matches('_').to_string() };
        self.snapshot_for_undo();
        let ckey = self.register_custom_mesh(mesh);
        self.state.objects.retain(|o| o.id != id);
        self.state.objects.push(SceneObject {
            id: id.clone(),
            kind: "custom".into(),
            params: vec![ckey],
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0, 1.0, 1.0],
            material: "default".into(),
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
        });
        self.state.version += 1;
        Ok((id, verts, tris, self.state.version))
    }
}
