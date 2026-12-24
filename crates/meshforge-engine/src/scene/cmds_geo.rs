use std::fs;
use std::path::{Component, Path};
use std::sync::Arc;

use crate::math::{Mat4, Vec3};
use crate::mesh::{csg_boolean_batch_f64, csg_boolean_checked, import_fbx_scene, import_glb_scene, Mesh};
use crate::textures::TextureRecipe;
use crate::rig::SkinWeights;
use super::{MaterialDef, SceneEngine, SceneObject};
use super::eval::{parse_scale3, parse_vec3};

impl SceneEngine {

    pub fn register_custom_mesh(&mut self, mesh: Mesh) -> String {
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
            inverted_hull: false,
        });
        Ok(())
    }

    pub fn world_bounds(&self, obj: &SceneObject) -> (Vec3, Vec3) {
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
            inverted_hull: false,
        });
        Ok(())
    }

    pub(super) fn cmd_scatter(&mut self, args: &[String]) -> Result<(), String> {
        // scatter <srcId> [on] <surfId> <count> [seed] [smin,smax] [avoid=Road,Spawn] [avoid_pad=0.5] [slope<25|slope=25] [ground_seat=1] [sink=0.03] [scale=0.8..1.3] [rot_y=0..360] [tilt=0..8] [min_dist=2.0]
        if args.len() < 3 {
            return Err("usage: scatter <srcId> on <surfId> <count> [seed] [scale=0.8..1.3] [avoid=Road,Spawn] [slope<25] [ground_seat=1] [min_dist=1.5]".into());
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
        let mut rot_y_min = 0.0f32;
        let mut rot_y_max = 360.0f32;
        let mut tilt_max = 0.0f32;
        let mut align_normal = false;
        let mut ground_seat = true;
        let mut sink = 0.0f32;
        let mut min_dist = 0.0f32;
        let mut max_slope_deg = 90.0f32;
        let mut y_min = f32::NEG_INFINITY;
        let mut y_max = f32::INFINITY;
        let mut avoid_patterns: Vec<String> = Vec::new();
        let mut avoid_pad = 0.45f32;
        let mut pos_idx = 0usize;

        let parse_range2 = |v: &str, d0: f32, d1: f32| -> (f32, f32) {
            if let Some((a, b)) = v.split_once("..") {
                let x0 = a.trim().parse().unwrap_or(d0);
                let x1 = b.trim().parse().unwrap_or(d1);
                (x0.min(x1), x0.max(x1))
            } else {
                let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if p.len() >= 2 { (p[0].min(p[1]), p[0].max(p[1])) }
                else if p.len() == 1 { (p[0], p[0]) }
                else { (d0, d1) }
            }
        };

        for tok in args.get(off + 1..).unwrap_or(&[]) {
            let low_tok = tok.to_ascii_lowercase();
            if let Some(rest) = low_tok.strip_prefix("slope<") {
                max_slope_deg = rest.trim_start_matches('=').parse::<f32>().unwrap_or(25.0).clamp(0.0, 90.0);
                continue;
            }
            if low_tok == "ground_seat" || low_tok == "ground" {
                ground_seat = true;
                continue;
            }
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "seed" => seed = v.parse().unwrap_or(42),
                    "align" | "normal" => align_normal = v == "1" || v.eq_ignore_ascii_case("true"),
                    "ground_seat" | "ground" | "seat" => ground_seat = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "sink" | "embed" => sink = v.parse::<f32>().unwrap_or(0.0).clamp(-2.0, 4.0),
                    "min_dist" | "spacing" | "poisson" => min_dist = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "slope" | "slope_max" | "max_slope" => max_slope_deg = v.parse::<f32>().unwrap_or(90.0).clamp(0.0, 90.0),
                    "ymin" => y_min = v.parse().unwrap_or(f32::NEG_INFINITY),
                    "ymax" => y_max = v.parse().unwrap_or(f32::INFINITY),
                    "scale" | "s" => {
                        let (a, b) = parse_range2(v, smin, smax);
                        smin = a; smax = b;
                    }
                    "rot_y" | "yaw" | "rot" => {
                        let (a, b) = parse_range2(v, 0.0, 360.0);
                        rot_y_min = a; rot_y_max = b;
                    }
                    "tilt" | "lean" => {
                        let (_, b) = parse_range2(v, 0.0, 8.0);
                        tilt_max = b.clamp(0.0, 45.0);
                    }
                    "avoid" | "exclude" | "no_overlap" => {
                        for item in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                            avoid_patterns.push(item.to_ascii_lowercase());
                        }
                    }
                    "avoid_pad" | "margin" | "clearance" => {
                        avoid_pad = v.parse::<f32>().unwrap_or(0.45).clamp(0.0, 50.0);
                    }
                    _ => {}
                }
            } else {
                if pos_idx == 0 {
                    if let Ok(sd) = tok.parse::<u64>() { seed = sd; }
                } else if pos_idx == 1 {
                    let (a, b) = parse_range2(tok, smin, smax);
                    smin = a; smax = b;
                }
                pos_idx += 1;
            }
        }

        let src = self.state.objects.iter().find(|o| o.id == *src_id).ok_or("source object not found")?.clone();
        let surf = self.state.objects.iter().find(|o| o.id == *surf_id).ok_or("surface object not found")?.clone();

        let (src_mn, src_mx) = self.world_bounds(&src);
        let src_base_offset = src.pos[1] - src_mn.y;
        let src_rad_xz = ((src_mx.x - src_mn.x).max(src_mx.z - src_mn.z) * 0.5).max(0.15);

        // Build spatial exclusion boxes (XZ AABBs + optional triangle proximity for curved roads)
        let mut avoid_boxes: Vec<([f32; 2], [f32; 2])> = Vec::new();
        let mut avoid_tris_xz: Vec<([f32; 2], [f32; 2], [f32; 2], f32)> = Vec::new();
        if !avoid_patterns.is_empty() {
            for o in &self.state.objects {
                if !o.visible || o.id == *src_id || o.id == *surf_id { continue; }
                let id_low = o.id.to_ascii_lowercase();
                let matched = avoid_patterns.iter().any(|pat| {
                    if pat.contains('*') {
                        super::cmds_ai::matches_wildcard(&id_low, pat)
                    } else {
                        id_low == *pat || id_low.starts_with(pat) || id_low.contains(pat)
                    }
                });
                if !matched { continue; }
                let (amn, amx) = self.world_bounds(o);
                let pad = avoid_pad + src_rad_xz;
                // For curved roads/splines (large thin shapes), also check per-triangle XZ distance so curves don't waste huge AABB corners!
                if id_low.contains("road") || id_low.contains("path") || id_low.contains("spline") {
                    let mut am = (*self.get_object_mesh(o)).clone();
                    am.transform(self.world_matrix(&o.id));
                    for tri in am.indices.chunks_exact(3) {
                        let (Some(&a0), Some(&a1), Some(&a2)) = (
                            am.positions.get(tri[0] as usize),
                            am.positions.get(tri[1] as usize),
                            am.positions.get(tri[2] as usize),
                        ) else { continue; };
                        avoid_tris_xz.push(([a0[0], a0[2]], [a1[0], a1[2]], [a2[0], a2[2]], pad));
                    }
                } else {
                    avoid_boxes.push(([amn.x - pad, amn.z - pad], [amx.x + pad, amx.z + pad]));
                }
            }
        }

        let pt_near_tri_xz = |px: f32, pz: f32, a: [f32; 2], b: [f32; 2], c: [f32; 2], pad: f32| -> bool {
            let min_x = a[0].min(b[0]).min(c[0]) - pad;
            let max_x = a[0].max(b[0]).max(c[0]) + pad;
            let min_z = a[1].min(b[1]).min(c[1]) - pad;
            let max_z = a[1].max(b[1]).max(c[1]) + pad;
            if px < min_x || px > max_x || pz < min_z || pz > max_z {
                return false;
            }
            // Point-in-triangle OR within `pad` of triangle centroid/edges
            let d1 = (px - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (pz - b[1]);
            let d2 = (px - c[0]) * (b[1] - c[1]) - (b[0] - c[0]) * (pz - c[1]);
            let d3 = (px - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (pz - a[1]);
            let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
            let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
            if !(has_neg && has_pos) { return true; }
            let pad2 = pad * pad;
            for &(u, v) in &[(a, b), (b, c), (c, a)] {
                let dx = v[0] - u[0];
                let dz = v[1] - u[1];
                let l2 = dx * dx + dz * dz;
                let t = if l2 > 1e-6 { (((px - u[0]) * dx + (pz - u[1]) * dz) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let ex = px - (u[0] + dx * t);
                let ez = pz - (u[1] + dz * t);
                if ex * ex + ez * ez <= pad2 { return true; }
            }
            false
        };

        let mut sm = (*self.get_object_mesh(&surf)).clone();
        sm.transform(self.world_matrix(surf_id));
        if sm.indices.len() < 3 {
            return Err("surface has no triangles".into());
        }
        let tri_count = sm.indices.len() / 3;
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
        let max_attempts = count * 24;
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
            if avoid_boxes.iter().any(|(mn, mx)| pt.x >= mn[0] && pt.x <= mx[0] && pt.z >= mn[1] && pt.z <= mx[1]) {
                continue;
            }
            if avoid_tris_xz.iter().any(|&(a, b, c, pad)| pt_near_tri_xz(pt.x, pt.z, a, b, c, pad)) {
                continue;
            }
            if min_dist > 1e-4 && placed.iter().any(|p| (*p - pt).len_sq() < min_d2) {
                continue;
            }
            placed.push(pt);
            created_n += 1;

            let sc = smin + (smax - smin) * next_f();
            let rot_y = rot_y_min + (rot_y_max - rot_y_min) * next_f();
            let tilt_x = if tilt_max > 0.01 { (next_f() * 2.0 - 1.0) * tilt_max } else { 0.0 };
            let tilt_z = if tilt_max > 0.01 { (next_f() * 2.0 - 1.0) * tilt_max } else { 0.0 };
            let mut inst = src.clone();
            inst.id = format!("{}_sc{}", src_id, created_n);
            inst.scale = [src.scale[0] * sc, src.scale[1] * sc, src.scale[2] * sc];
            if align_normal {
                let pitch = tri_n.z.atan2(tri_n.y.max(1e-4)).to_degrees() + tilt_x;
                let roll = (-tri_n.x).atan2(tri_n.y.max(1e-4)).to_degrees() + tilt_z;
                inst.rot = [pitch, rot_y, roll];
            } else {
                inst.rot = [src.rot[0] + tilt_x, rot_y, src.rot[2] + tilt_z];
            }
            let y_pos = if ground_seat { pt.y + src_base_offset * sc - sink } else { pt.y - sink };
            inst.pos = [pt.x, y_pos, pt.z];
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
            inverted_hull: false,
        });
        Ok(())
    }

    /// `import_mesh <prefix> <path.(glb|fbx|obj|vox)> [scale=1.0] [rig=1] [anim=1] [attach=<rig:bone|obj>] [pbr_albedo=<path>] [mat=<mat>] [merge_by_material=0|1] [@x,y,z] [rot=rx,ry,rz]`
    /// Unified Blender / Meshy / glTF 2.0 / Binary+ASCII FBX / OBJ / VOX importer with direct rig attach, PBR albedo binding & material grouping.
    pub(super) fn cmd_import_mesh(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: import_mesh <prefix> <path.(glb|fbx|obj|vox)> [scale=1.0] [rig=1] [anim=1] [attach=<rig:bone|obj>] [pbr_albedo=<path>] [mat=<mat>] [merge_by_material=0|1] [@x,y,z] [rot=rx,ry,rz]".into());
        }
        let prefix = &args[0];
        let path = &args[1];
        if self.restrict_fs_import {
            let p = Path::new(path);
            if p.is_absolute()
                || p.components()
                    .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir))
            {
                return Err("import_mesh path must be relative to workspace without '..'".into());
            }
        }
        let mut scale = 1.0f32;
        let mut want_rig = true;
        let mut want_anim = true;
        let mut offset = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut attach: Option<String> = None;
        let mut pbr_albedo: Option<String> = None;
        let mut mat_override: Option<String> = None;
        let mut merge_by_mat = false;
        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') {
                offset = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "s" | "scale" => scale = v.parse().unwrap_or(1.0),
                    "rig" => want_rig = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "anim" => want_anim = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "rot" | "r" => rot = parse_vec3(v),
                    "attach" | "rig_attach" | "parent" | "p" => {
                        if !v.is_empty() && v != "none" { attach = Some(v.to_string()); }
                    }
                    "pbr_albedo" | "albedo" | "tex" => {
                        if !v.is_empty() && v != "none" { pbr_albedo = Some(v.to_string()); }
                    }
                    "m" | "mat" | "material" => {
                        if !v.is_empty() { mat_override = Some(v.to_string()); }
                    }
                    "merge_by_material" | "merge_mat" => {
                        merge_by_mat = v != "0" && !v.eq_ignore_ascii_case("false");
                    }
                    _ => {}
                }
            }
        }
        let bytes = fs::read(path).map_err(|e| format!("read {}: {}", path, e))?;
        let ext = Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let mut imported = match ext.as_str() {
            "glb" => import_glb_scene(&bytes, prefix, scale)?,
            "fbx" => import_fbx_scene(&bytes, prefix, scale)?,
            "vox" => {
                let (mut m, _) = crate::mesh::import_vox_bytes(&bytes, 0.06 * scale)?;
                if m.uvs.len() != m.positions.len() { m.project_uv("box", 1.0); }
                crate::mesh::glb_import::ImportedGlbScene {
                    objects: vec![crate::mesh::glb_import::ImportedGlbObject {
                        name: prefix.clone(),
                        mesh: m,
                        material_idx: None,
                        skin_idx: None,
                        joints: Vec::new(),
                        weights: Vec::new(),
                    }],
                    materials: Vec::new(),
                    rigs: Vec::new(),
                    clips: Vec::new(),
                }
            }
            "obj" => {
                let txt = std::str::from_utf8(&bytes).map_err(|_| "OBJ must be valid UTF-8")?;
                let mut m = Mesh::from_obj(txt);
                if m.positions.is_empty() { return Err("OBJ file had 0 vertices".into()); }
                if (scale - 1.0).abs() > 1e-5 {
                    for p in &mut m.positions { p[0] *= scale; p[1] *= scale; p[2] *= scale; }
                }
                if m.uvs.len() != m.positions.len() { m.project_uv("box", 1.0); }
                crate::mesh::glb_import::ImportedGlbScene {
                    objects: vec![crate::mesh::glb_import::ImportedGlbObject {
                        name: prefix.clone(),
                        mesh: m,
                        material_idx: None,
                        skin_idx: None,
                        joints: Vec::new(),
                        weights: Vec::new(),
                    }],
                    materials: Vec::new(),
                    rigs: Vec::new(),
                    clips: Vec::new(),
                }
            }
            other => {
                return Err(format!(
                    "import_mesh unsupported extension '.{}' (supported: .glb, .fbx, .obj, .vox)",
                    other
                ));
            }
        };

        // Optional merge_by_material grouping inside the imported scene before registering objects
        if merge_by_mat && imported.objects.len() > 1 {
            let mut order: Vec<Option<usize>> = Vec::new();
            let mut grouped: std::collections::HashMap<Option<usize>, crate::mesh::glb_import::ImportedGlbObject> = std::collections::HashMap::new();
            for obj in imported.objects.drain(..) {
                if let Some(acc) = grouped.get_mut(&obj.material_idx) {
                    acc.mesh.merge(&obj.mesh);
                } else {
                    order.push(obj.material_idx);
                    let mname = obj.material_idx
                        .and_then(|mi| imported.materials.get(mi).map(|m| m.name.clone()))
                        .unwrap_or_else(|| format!("{}_default", prefix));
                    grouped.insert(obj.material_idx, crate::mesh::glb_import::ImportedGlbObject {
                        name: mname,
                        mesh: obj.mesh,
                        material_idx: obj.material_idx,
                        skin_idx: None,
                        joints: Vec::new(),
                        weights: Vec::new(),
                    });
                }
            }
            for k in order {
                if let Some(g) = grouped.remove(&k) {
                    imported.objects.push(g);
                }
            }
        }

        // 1. Register PBR materials (+ optional pbr_albedo binding)
        let albedo_tex = pbr_albedo.as_deref().map(|p| {
            let spec = if p.starts_with("img:") || p.contains(':') { p.to_string() } else { format!("img:{}", p) };
            TextureRecipe::parse(&spec)
        });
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
            if let Some(ref tx) = albedo_tex {
                m.texture = Some(tx.clone());
                m.color = "#ffffff".into();
            }
            mat_ids.push(im.name.clone());
            self.state.materials.insert(im.name, m);
        }
        let fallback_mat = if let Some(ov) = mat_override.clone() {
            ov
        } else if let Some(ref tx) = albedo_tex {
            let mid = format!("{}_pbr", prefix);
            let mut m = MaterialDef::default_mat(&mid);
            m.color = "#ffffff".into();
            m.texture = Some(tx.clone());
            self.state.materials.insert(mid.clone(), m);
            mid
        } else {
            "default".to_string()
        };

        // 2. Register Rigs (shifted by @offset)
        let mut rig_bone_heads: Vec<Vec<[f32; 3]>> = Vec::with_capacity(imported.rigs.len());
        for mut rig in imported.rigs {
            for b in &mut rig.bones {
                b.head[0] += offset[0]; b.head[1] += offset[1]; b.head[2] += offset[2];
                b.tail[0] += offset[0]; b.tail[1] += offset[1]; b.tail[2] += offset[2];
            }
            let heads: Vec<[f32; 3]> = rig.bones.iter().map(|b| b.head).collect();
            rig_bone_heads.push(heads);
            if want_rig {
                self.state.rigs.insert(rig.id.clone(), rig);
            }
        }

        // Resolve attach target: "rig:bone" -> rig_attach, otherwise -> parent object
        let (rig_attach_opt, parent_opt) = match attach {
            Some(ref a) if a.contains(':') => (Some(a.clone()), None),
            Some(a) => (None, Some(a)),
            None => (None, None),
        };

        // 3. Register Objects + preserve exact JOINTS_0/WEIGHTS_0 skin weights
        for obj in imported.objects {
            let vcount = obj.mesh.positions.len();
            let ckey = self.register_custom_mesh(obj.mesh);
            let mat = if let Some(ref ov) = mat_override {
                ov.clone()
            } else {
                obj.material_idx
                    .and_then(|mi| mat_ids.get(mi).cloned())
                    .unwrap_or_else(|| fallback_mat.clone())
            };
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
                rot,
                scale: [1.0, 1.0, 1.0],
                material: mat,
                parent: parent_opt.clone(),
                mods: Vec::new(),
                visible: true,
                anim: None,
                rig_attach: rig_attach_opt.clone(),
                collider: None,
                morphs: Vec::new(),
                is_ref: false,
                face_mats: Vec::new(),
                inverted_hull: false,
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

    /// `import_glb <prefix> <path.glb> [scale=1.0] [rig=1] [anim=1] [@x,y,z]`
    /// Full glTF 2.0 Binary scene/rig/skin/animation/PBR-material importer (delegates to unified `import_mesh`).
    pub(super) fn cmd_import_glb(&mut self, args: &[String]) -> Result<(), String> {
        self.cmd_import_mesh(args)
    }

    #[allow(dead_code)]
    pub fn import_mesh_bytes(&mut self, raw_name: &str, ext: &str, bytes: &[u8]) -> Result<(String, usize, usize, u64), String> {
        let (objs, verts, tris) = self.import_mesh_for_preview(raw_name, ext, bytes)?;
        let id = self
            .state
            .objects
            .last()
            .map(|o| o.id.clone())
            .unwrap_or_else(|| format!("imported_{}", objs));
        Ok((id, verts, tris, self.state.version))
    }

    /// Universal 3D mesh loader for Studio / inline previews (`.glb`, `.fbx`, `.obj`, `.vox`).
    /// Preserves materials, rigs, skin weights, and animations without workspace-relative path restrictions.
    pub fn import_mesh_for_preview(&mut self, raw_name: &str, ext: &str, bytes: &[u8]) -> Result<(usize, usize, usize), String> {
        let clean: String = raw_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c.to_ascii_lowercase() } else { '_' })
            .collect();
        let prefix = {
            let trimmed = clean.trim_matches('_');
            if trimmed.is_empty() { "mesh".to_string() } else { trimmed.to_string() }
        };
        let ext_low = ext.trim_start_matches('.').to_ascii_lowercase();
        let imported = match ext_low.as_str() {
            "glb" => import_glb_scene(bytes, &prefix, 1.0)?,
            "fbx" => import_fbx_scene(bytes, &prefix, 1.0)?,
            "vox" => {
                let (mut m, _) = crate::mesh::import_vox_bytes(bytes, 0.06)?;
                if m.uvs.len() != m.positions.len() { m.project_uv("box", 1.0); }
                crate::mesh::glb_import::ImportedGlbScene {
                    objects: vec![crate::mesh::glb_import::ImportedGlbObject {
                        name: prefix.clone(),
                        mesh: m,
                        material_idx: None,
                        skin_idx: None,
                        joints: Vec::new(),
                        weights: Vec::new(),
                    }],
                    materials: Vec::new(),
                    rigs: Vec::new(),
                    clips: Vec::new(),
                }
            }
            "obj" => {
                let txt = std::str::from_utf8(bytes).map_err(|_| "OBJ must be valid UTF-8")?;
                let mut m = Mesh::from_obj(txt);
                if m.positions.is_empty() {
                    return Err("OBJ file had 0 vertices".into());
                }
                if m.uvs.len() != m.positions.len() { m.project_uv("box", 1.0); }
                crate::mesh::glb_import::ImportedGlbScene {
                    objects: vec![crate::mesh::glb_import::ImportedGlbObject {
                        name: prefix.clone(),
                        mesh: m,
                        material_idx: None,
                        skin_idx: None,
                        joints: Vec::new(),
                        weights: Vec::new(),
                    }],
                    materials: Vec::new(),
                    rigs: Vec::new(),
                    clips: Vec::new(),
                }
            }
            other => {
                return Err(format!(
                    "Unsupported mesh extension '.{}' (supported: .glb, .fbx, .obj, .vox)",
                    other
                ));
            }
        };

        self.snapshot_for_undo();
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
        let fallback_mat = if mat_ids.is_empty() {
            let mut clay = MaterialDef::default_mat("preview_clay");
            clay.color = "#d6dce8".into();
            clay.roughness = 0.45;
            clay.metallic = 0.05;
            self.state.materials.entry("preview_clay".into()).or_insert(clay);
            "preview_clay".to_string()
        } else {
            "default".to_string()
        };

        let mut rig_bone_heads: Vec<Vec<[f32; 3]>> = Vec::with_capacity(imported.rigs.len());
        for rig in imported.rigs {
            let heads: Vec<[f32; 3]> = rig.bones.iter().map(|b| b.head).collect();
            rig_bone_heads.push(heads);
            self.state.rigs.insert(rig.id.clone(), rig);
        }

        let mut total_objs = 0usize;
        let mut total_verts = 0usize;
        let mut total_tris = 0usize;
        for obj in imported.objects {
            let vcount = obj.mesh.positions.len();
            let tcount = obj.mesh.indices.len() / 3;
            total_objs += 1;
            total_verts += vcount;
            total_tris += tcount;
            let ckey = self.register_custom_mesh(obj.mesh);
            let mat = obj
                .material_idx
                .and_then(|mi| mat_ids.get(mi).cloned())
                .unwrap_or_else(|| fallback_mat.clone());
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
            self.state.objects.retain(|o| o.id != obj.name);
            self.state.objects.push(SceneObject {
                id: obj.name,
                kind: "custom".into(),
                params: vec![ckey],
                pos: [0.0; 3],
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
                inverted_hull: false,
            });
        }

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
        self.state.version += 1;
        Ok((total_objs, total_verts, total_tris))
    }
}
