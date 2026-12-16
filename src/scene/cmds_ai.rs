// AI Modeling Superpowers: cam auto, snap, mirror_obj, mirror_group, along, ring_array, palette, anchors & spatial scene_audit

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::math::{mat4_to_quat_trans, quat_from_two_vecs, quat_mul, quat_to_euler_deg, Mat4, Vec3};
use crate::textures::TextureRecipe;
use super::eval::{fmt_f, parse_vec3};
use super::{MaterialDef, SceneEngine, SceneObject};

/// Simple `*` glob matcher (supports `all`, `wing_*`, `*_l`, `*horn*`).
pub(super) fn matches_wildcard(text: &str, pattern: &str) -> bool {
    if pattern == "*" || pattern.eq_ignore_ascii_case("all") {
        return true;
    }
    if !pattern.contains('*') {
        return text == pattern;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut rest = text;
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() { continue; }
        if idx == 0 {
            if let Some(after) = rest.strip_prefix(part) { rest = after; } else { return false; }
        } else if idx == parts.len() - 1 {
            return rest.ends_with(part);
        } else if let Some(pos) = rest.find(part) {
            rest = &rest[pos + part.len()..];
        } else {
            return false;
        }
    }
    true
}

pub(super) fn obj_world_aabb(engine: &SceneEngine, obj_id: &str) -> Option<(Vec3, Vec3)> {
    let obj = engine.state.objects.iter().find(|o| o.id == obj_id)?;
    let mesh = engine.get_object_mesh(obj);
    let wm = engine.world_matrix(obj_id);
    if mesh.positions.is_empty() {
        let p = wm.transform_point(Vec3::ZERO);
        return Some((p, p));
    }
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in &mesh.positions {
        let wp = wm.transform_point(Vec3::from_arr(p));
        mn = mn.min(wp);
        mx = mx.max(wp);
    }
    Some((mn, mx))
}

fn scene_subject_aabb(engine: &SceneEngine) -> Option<(Vec3, Vec3)> {
    let built = engine.build_all_meshes();
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut any = false;
    let mut any_non_ground = false;
    for (o, _, _) in &built {
        if o.kind != "plane" && o.kind != "floor" && o.kind != "terrain" {
            any_non_ground = true;
            break;
        }
    }
    for (o, m, wm) in &built {
        if any_non_ground && (o.kind == "plane" || o.kind == "floor" || o.kind == "terrain") {
            continue;
        }
        for &p in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            mn = mn.min(wp);
            mx = mx.max(wp);
            any = true;
        }
    }
    if any { Some((mn, mx)) } else { None }
}

fn aabb_anchor_point(mn: Vec3, mx: Vec3, side: &str) -> Vec3 {
    let c = (mn + mx) * 0.5;
    match side {
        "top" | "+y" => Vec3::new(c.x, mx.y, c.z),
        "bottom" | "bot" | "-y" => Vec3::new(c.x, mn.y, c.z),
        "right" | "+x" => Vec3::new(mx.x, c.y, c.z),
        "left" | "-x" => Vec3::new(mn.x, c.y, c.z),
        "front" | "+z" => Vec3::new(c.x, c.y, mx.z),
        "back" | "-z" => Vec3::new(c.x, c.y, mn.z),
        _ => c,
    }
}

fn catmull_point(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    ((p1 * 2.0) + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2 + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3) * 0.5
}

impl SceneEngine {
    /// Convert a world-space translation delta into `obj`'s parent-local translation delta.
    pub(super) fn world_delta_to_local(&self, obj_id: &str, world_delta: Vec3) -> Vec3 {
        let parent_id = self
            .state
            .objects
            .iter()
            .find(|o| o.id == obj_id)
            .and_then(|o| o.parent.as_deref());
        let Some(pid) = parent_id else {
            return world_delta;
        };
        let inv_p = self.world_matrix(pid).inverse();
        let o0 = inv_p.transform_point(Vec3::ZERO);
        let o1 = inv_p.transform_point(world_delta);
        o1 - o0
    }

    /// Ray-cast from outside `obj_id`'s world AABB along `-dir` to find exact outer surface contact point + outward normal.
    fn raycast_surface_hit(&self, obj_id: &str, dir_raw: Vec3, offset: f32) -> Option<([f32; 3], Vec3)> {
        let obj = self.state.objects.iter().find(|o| o.id == obj_id)?;
        let (mn, mx) = obj_world_aabb(self, obj_id)?;
        let center = (mn + mx) * 0.5;
        let radius = ((mx - mn).len() * 0.5).max(0.05);
        let dir = if dir_raw.len() > 1e-5 { dir_raw.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
        let ro = center + dir * (radius * 2.5 + 0.5);
        let rd = dir * -1.0;

        let mesh = self.get_object_mesh(obj);
        let wm = self.world_matrix(obj_id);
        let mut best_t = f32::MAX;
        let mut best_n = dir;
        for tri in mesh.indices.chunks_exact(3) {
            let (Some(&a), Some(&b), Some(&c)) = (
                mesh.positions.get(tri[0] as usize),
                mesh.positions.get(tri[1] as usize),
                mesh.positions.get(tri[2] as usize),
            ) else { continue; };
            let v0 = wm.transform_point(Vec3::from_arr(a));
            let v1 = wm.transform_point(Vec3::from_arr(b));
            let v2 = wm.transform_point(Vec3::from_arr(c));
            let e1 = v1 - v0;
            let e2 = v2 - v0;
            let h = rd.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-7 { continue; }
            let inv_d = 1.0 / det;
            let s = ro - v0;
            let u = s.dot(h) * inv_d;
            if u < -1e-4 || u > 1.0001 { continue; }
            let q = s.cross(e1);
            let v = rd.dot(q) * inv_d;
            if v < -1e-4 || u + v > 1.0001 { continue; }
            let t = e2.dot(q) * inv_d;
            if t > 1e-5 && t < best_t {
                best_t = t;
                let n = e1.cross(e2).norm();
                best_n = if n.dot(dir) >= 0.0 { n } else { n * -1.0 };
            }
        }
        if best_t < f32::MAX {
            Some(((ro + rd * best_t + best_n * offset).to_arr(), best_n))
        } else {
            Some(((center + dir * (radius + offset)).to_arr(), dir))
        }
    }

    /// Ray-cast from outside `obj_id`'s world AABB along `-dir` to find exact outer surface contact point + offset.
    fn raycast_surface_anchor(&self, obj_id: &str, dir_raw: Vec3, offset: f32) -> Option<[f32; 3]> {
        self.raycast_surface_hit(obj_id, dir_raw, offset).map(|(p, _)| p)
    }

    /// Strictly resolve `x,y,z`, `@socket[+/-dx,dy,dz]`, `@obj.top+dx,dy,dz`, `@obj.frac(fx,fy,fz)`,
    /// `@surf(obj,nx,ny,nz[,off])`, or `@bone(rig:bone[,dx,dy,dz])`. Returns `Err` on unknown anchor/typo.
    pub(super) fn try_resolve_pos_expr(&self, raw: &str) -> Result<[f32; 3], String> {
        let s = super::eval::strip_outer_parens(raw.trim().trim_start_matches('@'));
        if s.is_empty() {
            return Err("empty position expression".into());
        }
        // `@surf(obj, nx,ny,nz[,offset])`
        if let Some(inner) = s.strip_prefix("surf(").and_then(|r| r.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
            if parts.len() < 4 {
                return Err(format!("invalid @surf(...) syntax '{}': expected @surf(obj,nx,ny,nz[,off])", s));
            }
            let dir = Vec3::new(
                parts[1].parse().unwrap_or(0.0),
                parts[2].parse().unwrap_or(0.0),
                parts[3].parse().unwrap_or(1.0),
            );
            let off = parts.get(4).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            return self
                .raycast_surface_anchor(parts[0], dir, off)
                .ok_or_else(|| format!("unknown @surf target object '{}'", parts[0]));
        }
        // `@bone(rig:bone[,dx,dy,dz])`
        if let Some(inner) = s.strip_prefix("bone(").and_then(|r| r.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
            let Some((rid, bname)) = parts.first().and_then(|p| p.split_once(':')) else {
                return Err(format!("invalid @bone(...) syntax '{}': expected @bone(rig:bone[,dx,dy,dz])", s));
            };
            let rig = self
                .state
                .rigs
                .get(rid)
                .ok_or_else(|| format!("unknown rig '{}' in '@{}'", rid, s))?;
            let bi = rig
                .bone_index(bname)
                .ok_or_else(|| format!("unknown bone '{}' on rig '{}' in '@{}'", bname, rid, s))?;
            let clip = self.active_clip();
            let poses = rig.compute_pose_matrices(clip, self.state.timeline.time);
            let bm = poses.0.get(bi).copied().unwrap_or_else(Mat4::identity);
            let p = bm.transform_point(Vec3::ZERO);
            let off = Vec3::new(
                parts.get(1).and_then(|v| v.parse().ok()).unwrap_or(0.0),
                parts.get(2).and_then(|v| v.parse().ok()).unwrap_or(0.0),
                parts.get(3).and_then(|v| v.parse().ok()).unwrap_or(0.0),
            );
            return Ok((p + off).to_arr());
        }
        // `@obj.side[+/-dx,dy,dz]` or `@obj.frac(fx,fy,fz)[+/-dx,dy,dz]`
        if let Some(dot) = s.find('.') {
            let obj_id = &s[..dot];
            if !obj_id.is_empty()
                && (obj_id.as_bytes()[0].is_ascii_alphabetic() || obj_id.starts_with('_'))
                && obj_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                let Some((mn, mx)) = obj_world_aabb(self, obj_id) else {
                    return Err(format!("unknown anchor object '{}' in '@{}'", obj_id, s));
                };
                let after = &s[dot + 1..];
                if let Some(frac_rest) = after.strip_prefix("frac(") {
                    if let Some(close_idx) = frac_rest.find(')') {
                        let inner = &frac_rest[..close_idx];
                        let tail = &frac_rest[close_idx + 1..];
                        let f = parse_vec3(inner);
                        let base = Vec3::new(
                            mn.x + (mx.x - mn.x) * f[0],
                            mn.y + (mx.y - mn.y) * f[1],
                            mn.z + (mx.z - mn.z) * f[2],
                        );
                        let off = if let Some(rest_off) = tail.strip_prefix('+') {
                            Vec3::from_arr(parse_vec3(rest_off))
                        } else if let Some(rest_off) = tail.strip_prefix('-') {
                            let o = Vec3::from_arr(parse_vec3(rest_off));
                            Vec3::new(-o.x, -o.y, -o.z)
                        } else {
                            Vec3::ZERO
                        };
                        return Ok((base + off).to_arr());
                    }
                    return Err(format!("invalid @obj.frac(...) anchor '@{}'", s));
                }
                let (side, off) = if let Some(p) = after.find('+') {
                    (&after[..p], Vec3::from_arr(parse_vec3(&after[p + 1..])))
                } else if let Some(p) = after.find('-') {
                    let o = Vec3::from_arr(parse_vec3(&after[p + 1..]));
                    (&after[..p], Vec3::new(-o.x, -o.y, -o.z))
                } else {
                    (after, Vec3::ZERO)
                };
                let side_l = side.to_lowercase();
                if !matches!(
                    side_l.as_str(),
                    "top" | "+y" | "bottom" | "bot" | "-y" | "right" | "+x" | "left" | "-x"
                        | "front" | "+z" | "back" | "-z" | "center" | "mid" | "c"
                ) {
                    return Err(format!("unknown anchor side '{}' on '{}' in '@{}'", side, obj_id, s));
                }
                let base = aabb_anchor_point(mn, mx, &side_l);
                return Ok((base + off).to_arr());
            }
        }
        // Named socket / rig:bone / bare object ID anchor: `@socket[+/-dx,dy,dz]`
        if s.as_bytes()[0].is_ascii_alphabetic() || s.starts_with('_') {
            let (base_id, off) = if let Some(p) = s.find('+') {
                (&s[..p], Vec3::from_arr(parse_vec3(&s[p + 1..])))
            } else if let Some(p) = s.find('-') {
                let o = Vec3::from_arr(parse_vec3(&s[p + 1..]));
                (&s[..p], Vec3::new(-o.x, -o.y, -o.z))
            } else {
                (s, Vec3::ZERO)
            };
            if self.state.sockets.iter().any(|sk| sk.id == base_id) {
                if let Some(wp) = self.resolve_anchor_world_pos_at(base_id, self.state.timeline.time) {
                    return Ok((wp + off).to_arr());
                }
            }
            if base_id.contains(':') {
                if let Some(wp) = self.resolve_anchor_world_pos_at(base_id, self.state.timeline.time) {
                    return Ok((wp + off).to_arr());
                }
            }
            if let Some((mn, mx)) = obj_world_aabb(self, base_id) {
                let c = (mn + mx) * 0.5;
                return Ok((c + off).to_arr());
            }
            return Err(format!("unknown anchor/socket '{}' in '@{}'", base_id, s));
        }
        // Numeric `x,y,z`
        let parsed: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if parsed.is_empty() {
            return Err(format!("invalid position expression '{}'", raw));
        }
        Ok([
            parsed[0],
            parsed.get(1).copied().unwrap_or(0.0),
            parsed.get(2).copied().unwrap_or(0.0),
        ])
    }

    /// Resolve `x,y,z`, `@socket`, `@obj.top+dx,dy,dz`, `@obj.frac(fx,fy,fz)`, `@surf(obj,nx,ny,nz[,off])`, or `@bone(rig:bone[,dx,dy,dz])`.
    pub(super) fn resolve_pos_expr(&self, raw: &str) -> [f32; 3] {
        self.try_resolve_pos_expr(raw)
            .unwrap_or_else(|_| parse_vec3(raw.trim().trim_start_matches('@')))
    }

    // `attach_surface <obj|pat> on <target> dir=nx,ny,nz [off=0] [parent=1] [axis=y|z|-z]`
    pub(super) fn cmd_attach_surface(&mut self, args: &[String]) -> Result<(), String> {
        let obj_pat = args
            .first()
            .ok_or("usage: attach_surface <obj> on <target> dir=nx,ny,nz [off=0 parent=1]")?;
        let mut idx = 1usize;
        if args.get(idx).map(|s| s.eq_ignore_ascii_case("on") || s.eq_ignore_ascii_case("to")).unwrap_or(false) {
            idx += 1;
        }
        let target_id = args
            .get(idx)
            .ok_or("usage: attach_surface <obj> on <target> dir=nx,ny,nz [off=0 parent=1]")?
            .clone();
        idx += 1;
        let mut dir = Vec3::new(0.0, 0.0, 1.0);
        let mut off = 0.0f32;
        let mut do_parent = true;
        let mut local_axis = Vec3::new(0.0, 1.0, 0.0);
        for tok in args.get(idx..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "dir" | "d" | "n" | "normal" => dir = Vec3::from_arr(parse_vec3(v)),
                    "off" | "offset" => off = v.parse::<f32>().unwrap_or(0.0),
                    "parent" | "par" => do_parent = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "axis" | "up" => {
                        local_axis = match v.to_lowercase().as_str() {
                            "x" | "+x" => Vec3::new(1.0, 0.0, 0.0),
                            "-x" => Vec3::new(-1.0, 0.0, 0.0),
                            "-y" => Vec3::new(0.0, -1.0, 0.0),
                            "z" | "+z" => Vec3::new(0.0, 0.0, 1.0),
                            "-z" => Vec3::new(0.0, 0.0, -1.0),
                            _ => Vec3::new(0.0, 1.0, 0.0),
                        };
                    }
                    _ => {}
                }
            } else if tok.contains(',') {
                dir = Vec3::from_arr(parse_vec3(tok));
            }
        }
        let (hit_w, norm_w) = self
            .raycast_surface_hit(&target_id, dir, off)
            .ok_or_else(|| format!("attach_surface target '{}' not found", target_id))?;
        let q_world = quat_from_two_vecs(local_axis, norm_w);
        let idxs = self.matching_indices(obj_pat);
        if idxs.is_empty() {
            return Err(format!("attach_surface object '{}' not found", obj_pat));
        }
        let target_wm = self.world_matrix(&target_id);
        let target_inv = target_wm.inverse();
        let (target_q, _) = mat4_to_quat_trans(target_wm);
        let inv_target_q = [-target_q[0], -target_q[1], -target_q[2], target_q[3]];

        for oi in idxs {
            let obj_id = self.state.objects[oi].id.clone();
            if obj_id == target_id {
                continue;
            }
            if do_parent {
                let local_p = target_inv.transform_point(Vec3::from_arr(hit_w)).to_arr();
                let local_q = quat_mul(inv_target_q, q_world);
                let obj = &mut self.state.objects[oi];
                obj.parent = Some(target_id.clone());
                obj.pos = local_p;
                obj.rot = quat_to_euler_deg(local_q);
            } else {
                let existing_par = self.state.objects[oi].parent.clone();
                if let Some(pid) = existing_par {
                    let p_wm = self.world_matrix(&pid);
                    let p_inv = p_wm.inverse();
                    let (pq, _) = mat4_to_quat_trans(p_wm);
                    let inv_pq = [-pq[0], -pq[1], -pq[2], pq[3]];
                    let obj = &mut self.state.objects[oi];
                    obj.pos = p_inv.transform_point(Vec3::from_arr(hit_w)).to_arr();
                    obj.rot = quat_to_euler_deg(quat_mul(inv_pq, q_world));
                } else {
                    let obj = &mut self.state.objects[oi];
                    obj.pos = hit_w;
                    obj.rot = quat_to_euler_deg(q_world);
                }
            }
        }
        Ok(())
    }

    pub(super) fn matching_indices(&self, pattern: &str) -> Vec<usize> {
        self.state.objects.iter().enumerate()
            .filter(|(_, o)| matches_wildcard(&o.id, pattern))
            .map(|(i, _)| i)
            .collect()
    }

    // `cam auto [hero|3/4|front|side|top|icon|closeup] [focus=<pat>] [pad=1.25] [fov=40]`
    // `cam focus <pat> [view=hero|front|back|side|left|top|closeup] [pad=1.22] [fov=36]`
    pub(super) fn compute_auto_camera(&self, focus_pat: Option<&str>, args: &[String]) -> Option<super::CameraDef> {
        let mut angle = "hero".to_string();
        let mut pad_opt: Option<f32> = None;
        let mut fov_opt: Option<f32> = None;
        let mut pat_opt: Option<String> = focus_pat.map(|s| s.to_string());
        for tok in args {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "angle" | "view" => angle = v.to_lowercase(),
                    "pad" | "margin" => pad_opt = v.parse::<f32>().ok().map(|p| p.clamp(0.75, 3.5)),
                    "fov" => fov_opt = v.parse::<f32>().ok().map(|f| f.clamp(16.0, 95.0)),
                    "focus" | "target_obj" | "obj" => pat_opt = Some(v.to_string()),
                    _ => {}
                }
            } else if !tok.eq_ignore_ascii_case("auto") && !tok.eq_ignore_ascii_case("focus") {
                angle = tok.to_lowercase();
            }
        }
        let (mn, mx) = if let Some(ref pat) = pat_opt {
            if pat.eq_ignore_ascii_case("all") {
                scene_subject_aabb(self)?
            } else {
                let built = self.build_all_meshes();
                let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
                let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
                let mut any = false;
                for (o, m, wm) in &built {
                    if o.is_ref || !matches_wildcard(&o.id, pat) {
                        continue;
                    }
                    for &p in &m.positions {
                        let wp = wm.transform_point(Vec3::from_arr(p));
                        mn = mn.min(wp);
                        mx = mx.max(wp);
                        any = true;
                    }
                }
                if any { (mn, mx) } else { scene_subject_aabb(self)? }
            }
        } else {
            scene_subject_aabb(self)?
        };
        let center = (mn + mx) * 0.5;
        let radius = ((mx - mn).len() * 0.5).max(0.25);
        let default_pad = if angle == "closeup" || angle == "detail" { 1.05 } else { 1.28 };
        let pad = pad_opt.unwrap_or(default_pad);
        let fov = fov_opt.unwrap_or(match angle.as_str() {
            "icon" => 34.0,
            "closeup" | "detail" => 32.0,
            _ => 40.0,
        });
        let dist = (radius / (fov.to_radians() * 0.5).sin()) * pad;
        let dir = match angle.as_str() {
            "front" => Vec3::new(0.0, 0.12, 1.0),
            "back" | "rear" => Vec3::new(0.0, 0.14, -1.0),
            "side" | "right" => Vec3::new(1.0, 0.12, 0.0),
            "left" => Vec3::new(-1.0, 0.12, 0.0),
            "top" | "map" => Vec3::new(0.0, 1.0, 0.08),
            "closeup" | "detail" => Vec3::new(0.32, 0.16, 0.93),
            "icon" => Vec3::new(0.58, 0.36, 0.73),
            _ => Vec3::new(0.62, 0.34, 0.72),
        }.norm();
        let mut cam = self.state.camera.clone();
        cam.pos = (center + dir * dist).to_arr();
        cam.target = center.to_arr();
        cam.fov = fov;
        cam.ortho = false;
        Some(cam)
    }

    pub(super) fn cmd_cam_auto(&mut self, args: &[String]) -> Result<(), String> {
        if let Some(cam) = self.compute_auto_camera(None, args) {
            self.state.camera = cam;
        }
        Ok(())
    }

    pub(super) fn cmd_cam_focus(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args.get(1).ok_or("usage: cam focus <id|pat|all> [view=hero|front|back|side|top|closeup] [pad=1.2] [fov=36]")?;
        if let Some(cam) = self.compute_auto_camera(Some(pat), args.get(2..).unwrap_or(&[])) {
            self.state.camera = cam;
        }
        Ok(())
    }

    // `cam_def <name> [@pos -> tgt [fov=..]] | [focus=<id|pat|all> [view=hero|back|closeup|top] [pad=..] [fov=..]]`
    pub(super) fn cmd_cam_def(&mut self, args: &[String]) -> Result<(), String> {
        let name = args.first().ok_or("usage: cam_def <name> [@x,y,z -> tx,ty,tz | focus=<pat> view=hero|back|closeup|top] [fov=40]")?;
        if name.eq_ignore_ascii_case("clear") {
            self.state.cameras.clear();
            return Ok(());
        }
        let rest = args.get(1..).unwrap_or(&[]);
        let has_focus_or_auto = rest.iter().any(|t| {
            t.eq_ignore_ascii_case("auto")
                || t.starts_with("focus=")
                || t.starts_with("view=")
                || matches!(t.to_ascii_lowercase().as_str(), "hero" | "front" | "back" | "side" | "left" | "top" | "closeup" | "detail")
        });
        let saved = self.state.camera.clone();
        let cam = if has_focus_or_auto && !rest.iter().any(|t| t.starts_with('@')) {
            self.compute_auto_camera(None, rest).unwrap_or_else(|| saved.clone())
        } else {
            self.cmd_cam(rest)?;
            let c = self.state.camera.clone();
            self.state.camera = saved;
            c
        };
        self.state.cameras.insert(name.clone(), cam);
        Ok(())
    }

    // `snap <objId> [to] <targetId> <top|bottom|left|right|front|back|center> [gap=0]`
    pub(super) fn cmd_snap(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: snap <objId> [to] <targetId> <top|bottom|left|right|front|back|center> [gap=0]")?;
        let (tgt_id, side_idx) = if args.get(1).map(|s| s.eq_ignore_ascii_case("to")).unwrap_or(false) {
            (args.get(2).ok_or("missing targetId")?, 3usize)
        } else {
            (args.get(1).ok_or("missing targetId")?, 2usize)
        };
        let side = args.get(side_idx).map(|s| s.to_lowercase()).unwrap_or_else(|| "top".into());
        let mut gap = 0.0f32;
        for tok in args.get(side_idx + 1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "gap" || k == "g" { gap = v.parse().unwrap_or(0.0); }
            } else if let Ok(v) = tok.parse::<f32>() {
                gap = v;
            }
        }
        let (omn, omx) = obj_world_aabb(self, obj_id).ok_or_else(|| format!("object '{}' not found or empty", obj_id))?;
        let (tmn, tmx) = obj_world_aabb(self, tgt_id).ok_or_else(|| format!("target '{}' not found or empty", tgt_id))?;
        let oc = (omn + omx) * 0.5;
        let tc = (tmn + tmx) * 0.5;
        let delta = match side.as_str() {
            "top" | "+y" => Vec3::new(tc.x - oc.x, tmx.y + gap - omn.y, tc.z - oc.z),
            "bottom" | "bot" | "-y" => Vec3::new(tc.x - oc.x, tmn.y - gap - omx.y, tc.z - oc.z),
            "right" | "+x" => Vec3::new(tmx.x + gap - omn.x, tc.y - oc.y, tc.z - oc.z),
            "left" | "-x" => Vec3::new(tmn.x - gap - omx.x, tc.y - oc.y, tc.z - oc.z),
            "front" | "+z" => Vec3::new(tc.x - oc.x, tc.y - oc.y, tmx.z + gap - omn.z),
            "back" | "-z" => Vec3::new(tc.x - oc.x, tc.y - oc.y, tmn.z - gap - omx.z),
            _ => tc - oc,
        };
        let local_delta = self.world_delta_to_local(obj_id, delta);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *obj_id) {
            o.pos[0] += local_delta.x;
            o.pos[1] += local_delta.y;
            o.pos[2] += local_delta.z;
        }
        Ok(())
    }

    // `mirror_obj <srcId> <dstId> [x|y|z] [weld_seam=1]`
    pub(super) fn cmd_mirror_obj(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: mirror_obj <srcId> <dstId> [x|y|z] [weld_seam=1]")?;
        let dst_id = args.get(1).ok_or("missing dstId")?.clone();
        let mut axis = "x".to_string();
        let mut weld_seam = false;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if matches!(k.to_lowercase().as_str(), "weld_seam" | "weld" | "merge") {
                    weld_seam = v != "0" && !v.eq_ignore_ascii_case("false");
                }
            } else {
                axis = tok.to_lowercase();
            }
        }
        let orig = self.state.objects.iter().find(|o| o.id == *src_id).cloned().ok_or("source object not found")?;
        let ax_idx = match axis.as_str() { "y" => 1, "z" => 2, _ => 0 };
        if weld_seam {
            // Merge original + mirrored half in world-axis space and snap/weld seam vertices within epsilon
            let wm = self.rest_world_matrix(src_id);
            let nm = wm.normal_matrix();
            let raw = self.get_object_mesh(&orig);
            let mut merged = crate::mesh::Mesh::new();
            let has_uvs = raw.uvs.len() == raw.positions.len();
            let eps = 0.025f32;
            let mut vmap: HashMap<[i32; 3], u32> = HashMap::new();
            let mut map_a = Vec::with_capacity(raw.positions.len());
            let mut map_b = Vec::with_capacity(raw.positions.len());
            {
                let mut push_welded = |p: [f32; 3], n: [f32; 3], uv: [f32; 2]| -> u32 {
                    let mut sp = p;
                    if sp[ax_idx].abs() <= eps { sp[ax_idx] = 0.0; }
                    let key = [(sp[0] * 2000.0).round() as i32, (sp[1] * 2000.0).round() as i32, (sp[2] * 2000.0).round() as i32];
                    if let Some(&idx) = vmap.get(&key) {
                        return idx;
                    }
                    let id = merged.positions.len() as u32;
                    merged.positions.push(sp);
                    merged.normals.push(n);
                    merged.uvs.push(uv);
                    vmap.insert(key, id);
                    id
                };
                for (i, &p) in raw.positions.iter().enumerate() {
                    let wp = wm.transform_point(Vec3::from_arr(p));
                    let wn = Mat4::transform_normal_with(&nm, Vec3::from_arr(raw.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0])));
                    let uv = if has_uvs { raw.uvs[i] } else { [0.0, 0.0] };
                    map_a.push(push_welded(wp.to_arr(), wn.to_arr(), uv));
                }
                for (i, &p) in raw.positions.iter().enumerate() {
                    let mut wp = wm.transform_point(Vec3::from_arr(p)).to_arr();
                    let mut wn = Mat4::transform_normal_with(&nm, Vec3::from_arr(raw.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]))).to_arr();
                    wp[ax_idx] = -wp[ax_idx];
                    wn[ax_idx] = -wn[ax_idx];
                    let uv = if has_uvs { raw.uvs[i] } else { [0.0, 0.0] };
                    map_b.push(push_welded(wp, wn, uv));
                }
            }
            for tri in raw.indices.chunks_exact(3) {
                let (a, b, c) = (map_a[tri[0] as usize], map_a[tri[1] as usize], map_a[tri[2] as usize]);
                if a != b && b != c && a != c { merged.push_tri(a, b, c); }
            }
            for tri in raw.indices.chunks_exact(3) {
                let (a, b, c) = (map_b[tri[0] as usize], map_b[tri[2] as usize], map_b[tri[1] as usize]);
                if a != b && b != c && a != c { merged.push_tri(a, b, c); }
            }
            merged.compute_autosmooth_normals(45.0);
            let key = format!("mobj_weld_{}_{}", dst_id, self.custom_counter);
            self.custom_counter += 1;
            self.custom_meshes.insert(key.clone(), Arc::new(merged));
            let mut obj = orig.clone();
            obj.id = dst_id.clone();
            obj.kind = "custom".into();
            obj.params = vec![key];
            obj.pos = [0.0; 3];
            obj.rot = [0.0; 3];
            obj.scale = [1.0; 3];
            obj.parent = None;
            obj.mods.clear();
            self.state.objects.retain(|o| o.id != dst_id);
            self.state.objects.push(obj);
            return Ok(());
        }
        let mut obj = orig.clone();
        obj.id = dst_id.clone();
        obj.pos[ax_idx] = -obj.pos[ax_idx];
        match ax_idx {
            1 => { obj.rot[0] = -obj.rot[0]; obj.rot[2] = -obj.rot[2]; }
            2 => { obj.rot[0] = -obj.rot[0]; obj.rot[1] = -obj.rot[1]; }
            _ => { obj.rot[1] = -obj.rot[1]; obj.rot[2] = -obj.rot[2]; }
        }
        let needs_geo_flip = matches!(
            orig.kind.as_str(),
            "spline" | "taper_tube" | "tube" | "loft" | "sdf" | "sculpt" | "meta" | "extrude" | "custom"
                | "hair_lock" | "hair" | "hair_strand" | "ribbon_curve"
                | "sweep" | "profile_sweep" | "spring" | "helix" | "arch" | "stairs" | "terrain" | "text"
        );
        if needs_geo_flip {
            let mut m = (*self.get_object_mesh(&orig)).clone();
            if !m.positions.is_empty() {
                for p in &mut m.positions { p[ax_idx] = -p[ax_idx]; }
                for n in &mut m.normals { n[ax_idx] = -n[ax_idx]; }
                for tri in m.indices.chunks_exact_mut(3) { tri.swap(1, 2); }
                let key = format!("mobj_{}_{}", obj.id, self.custom_counter);
                self.custom_counter += 1;
                self.custom_meshes.insert(key.clone(), Arc::new(m));
                obj.kind = "custom".into();
                obj.params = vec![key];
                obj.mods.clear();
            }
        }
        self.state.objects.retain(|o| o.id != dst_id);
        self.state.objects.push(obj);
        Ok(())
    }

    // `mirror_group <srcRootId> <dstRootId> [x|y|z]` — recursively mirrors hierarchy AND asymmetric geometry!
    pub(super) fn cmd_mirror_group(&mut self, args: &[String]) -> Result<(), String> {
        let src_root = args.first().ok_or("usage: mirror_group <srcRootId> <dstRootId> [x|y|z]")?.clone();
        let dst_root = args.get(1).ok_or("missing dstRootId")?.clone();
        let axis = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "x".into());
        if !self.state.objects.iter().any(|o| o.id == src_root) {
            return Err(format!("source '{}' not found", src_root));
        }
        // BFS collect subtree rooted at src_root
        let mut subtree: Vec<SceneObject> = Vec::new();
        let mut queue = vec![src_root.clone()];
        let mut seen: HashSet<String> = HashSet::new();
        while let Some(cur) = queue.pop() {
            if !seen.insert(cur.clone()) { continue; }
            if let Some(o) = self.state.objects.iter().find(|x| x.id == cur) {
                subtree.push(o.clone());
                for ch in self.state.objects.iter().filter(|x| x.parent.as_deref() == Some(cur.as_str())) {
                    queue.push(ch.id.clone());
                }
            }
        }
        // Build ID mapping (if src ends with _l/_L and dst ends with _r/_R, mirror child suffixes cleanly!)
        let mut id_map: HashMap<String, String> = HashMap::new();
        id_map.insert(src_root.clone(), dst_root.clone());
        let swap_lr = src_root.ends_with("_l") && dst_root.ends_with("_r");
        let swap_rl = src_root.ends_with("_r") && dst_root.ends_with("_l");
        for o in &subtree {
            if o.id == src_root { continue; }
            let nid = if swap_lr && o.id.ends_with("_l") {
                format!("{}_r", &o.id[..o.id.len() - 2])
            } else if swap_rl && o.id.ends_with("_r") {
                format!("{}_l", &o.id[..o.id.len() - 2])
            } else {
                format!("{}_{}", dst_root, o.id)
            };
            id_map.insert(o.id.clone(), nid);
        }

        let ax_idx = match axis.as_str() { "y" => 1, "z" => 2, _ => 0 };
        let mut created: Vec<SceneObject> = Vec::with_capacity(subtree.len());
        for orig in &subtree {
            let mut copy = orig.clone();
            copy.id = id_map[&orig.id].clone();
            if let Some(ref p) = orig.parent {
                if let Some(mapped_p) = id_map.get(p) {
                    copy.parent = Some(mapped_p.clone());
                }
            }
            // Mirror local position and rotation
            copy.pos[ax_idx] = -copy.pos[ax_idx];
            match ax_idx {
                1 => { copy.rot[0] = -copy.rot[0]; copy.rot[2] = -copy.rot[2]; }
                2 => { copy.rot[0] = -copy.rot[0]; copy.rot[1] = -copy.rot[1]; }
                _ => { copy.rot[1] = -copy.rot[1]; copy.rot[2] = -copy.rot[2]; }
            }
            // For asymmetric geometry kinds, bake truly mirrored local mesh with flipped winding & normals
            let needs_geo_flip = matches!(
                orig.kind.as_str(),
                "spline" | "taper_tube" | "tube" | "loft" | "sdf" | "sculpt" | "meta" | "extrude" | "custom"
                    | "hair_lock" | "hair" | "hair_strand" | "ribbon_curve"
            );
            if needs_geo_flip {
                let mut m = (*self.get_object_mesh(orig)).clone();
                if !m.positions.is_empty() {
                    for p in &mut m.positions { p[ax_idx] = -p[ax_idx]; }
                    for n in &mut m.normals { n[ax_idx] = -n[ax_idx]; }
                    for tri in m.indices.chunks_exact_mut(3) { tri.swap(1, 2); }
                    let key = format!("mgrp_{}_{}", copy.id, self.custom_counter);
                    self.custom_counter += 1;
                    self.custom_meshes.insert(key.clone(), Arc::new(m));
                    copy.kind = "custom".into();
                    copy.params = vec![key];
                    copy.mods.clear();
                }
            }
            created.push(copy);
        }
        let new_ids: HashSet<String> = created.iter().map(|c| c.id.clone()).collect();
        self.state.objects.retain(|o| !new_ids.contains(&o.id));
        self.state.objects.extend(created);
        Ok(())
    }

    // `along <splineOrTubeId> <srcObjId> <count> [align=1] [scale_end=1.0] [offset=x,y,z]`
    pub(super) fn cmd_along(&mut self, args: &[String]) -> Result<(), String> {
        let curve_id = args.first().ok_or("usage: along <splineId> <srcObjId> <count> [align=1] [scale_end=0.5]")?;
        let src_id = args.get(1).ok_or("missing srcObjId")?;
        let count: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(6).clamp(2, 64);
        let mut align = true;
        let mut scale_end = 1.0f32;
        let mut offset = Vec3::ZERO;
        let mut snap_ground = false;
        let mut y_off = 0.0f32;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "align" | "orient" => align = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "scale_end" | "taper" => scale_end = v.parse::<f32>().unwrap_or(1.0).clamp(0.05, 4.0),
                    "offset" | "off" => offset = Vec3::from_arr(parse_vec3(v)),
                    "snap_ground" | "ground" => snap_ground = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "y_off" | "yoff" => y_off = v.parse().unwrap_or(0.0),
                    _ => {}
                }
            }
        }
        let curve_obj = self.state.objects.iter().find(|o| o.id == *curve_id).cloned().ok_or("curve object not found")?;
        let src_obj = self.state.objects.iter().find(|o| o.id == *src_id).cloned().ok_or("source object not found")?;
        let spec = curve_obj.params.first().map(|s| s.as_str()).unwrap_or("");
        let sep = if spec.contains('|') { '|' } else { ';' };
        let ctrl_local: Vec<Vec3> = spec.split(sep).filter(|s| !s.trim().is_empty()).filter_map(|part| {
            let nums: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if nums.len() >= 3 { Some(Vec3::new(nums[0], nums[1], nums[2])) } else { None }
        }).collect();
        if ctrl_local.len() < 2 {
            return Err("curve object needs at least 2 control points (spline/tube)".into());
        }
        let wm = self.world_matrix(curve_id);
        let ctrl: Vec<Vec3> = ctrl_local.into_iter().map(|p| wm.transform_point(p)).collect();
        let n = ctrl.len();
        let sample_curve = |u: f32| -> Vec3 {
            let scaled = u.clamp(0.0, 1.0) * (n - 1) as f32;
            let seg = (scaled.floor() as usize).min(n - 2);
            let lt = scaled - seg as f32;
            let p0 = ctrl[seg.saturating_sub(1)];
            let p1 = ctrl[seg];
            let p2 = ctrl[(seg + 1).min(n - 1)];
            let p3 = ctrl[(seg + 2).min(n - 1)];
            catmull_point(p0, p1, p2, p3, lt)
        };
        let (src_mn, _) = self.world_bounds(&src_obj);
        let src_base_lift = src_obj.pos[1] - src_mn.y;
        for i in 0..count {
            let u = i as f32 / (count - 1) as f32;
            let mut pos = sample_curve(u) + offset;
            if snap_ground {
                if let Some(hy) = self.sample_ground_y_at(pos.x, pos.z, pos.y + 50.0, Some(curve_id)) {
                    pos.y = hy + src_base_lift + y_off;
                }
            }
            let p_a = sample_curve((u - 0.02).max(0.0));
            let p_b = sample_curve((u + 0.02).min(1.0));
            let tang = (p_b - p_a).norm();
            let nid = format!("{}_a{}", src_id, i + 1);
            let mut inst = src_obj.clone();
            inst.id = nid.clone();
            inst.parent = None;
            inst.pos = pos.to_arr();
            let sc = 1.0 + (scale_end - 1.0) * u;
            inst.scale = [src_obj.scale[0] * sc, src_obj.scale[1] * sc, src_obj.scale[2] * sc];
            if align && tang.len_sq() > 1e-6 {
                let yaw = tang.x.atan2(tang.z).to_degrees();
                let pitch = (-tang.y.clamp(-1.0, 1.0)).asin().to_degrees();
                inst.rot = [src_obj.rot[0] + pitch, src_obj.rot[1] + yaw, src_obj.rot[2]];
            }
            self.state.objects.retain(|o| o.id != nid);
            self.state.objects.push(inst);
        }
        Ok(())
    }

    // `ring_array <srcId> <count> [r=1.5] [@cx,cy,cz]`
    pub(super) fn cmd_ring_array(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: ring_array <srcId> <count> [r=1.5] [@cx,cy,cz]")?;
        let count: usize = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(6).clamp(2, 64);
        let src = self.state.objects.iter().find(|o| o.id == *src_id).cloned().ok_or("source object not found")?;
        let mut center = [0.0f32, src.pos[1], 0.0];
        let mut radius = (src.pos[0].hypot(src.pos[2])).max(1.2);
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') { center = self.try_resolve_pos_expr(rest)?; }
            else if let Some((k, v)) = tok.split_once('=') {
                if k == "r" || k == "rad" || k == "radius" { radius = v.parse::<f32>().unwrap_or(radius).max(0.0); }
            } else if let Ok(v) = tok.parse::<f32>() {
                radius = v.max(0.0);
            }
        }
        for i in 0..count {
            let ang = (i as f32 / count as f32) * std::f32::consts::TAU;
            let nid = format!("{}_r{}", src_id, i + 1);
            let mut inst: SceneObject = src.clone();
            inst.id = nid.clone();
            inst.pos = [center[0] + ang.sin() * radius, center[1], center[2] + ang.cos() * radius];
            inst.rot = [src.rot[0], src.rot[1] + ang.to_degrees(), src.rot[2]];
            self.state.objects.retain(|o| o.id != nid);
            self.state.objects.push(inst);
        }
        Ok(())
    }

    // `palette <cyber|fantasy|scifi|gold_royal|dark_souls|pastel|pixel_neon>`
    pub(super) fn cmd_palette(&mut self, args: &[String]) -> Result<(), String> {
        let theme = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "cyber".into());
        let defs: [(&str, &str, f32, f32, f32, &str, f32, Option<&str>); 6] = match theme.as_str() {
            "fantasy" | "rpg" => [
                ("p_main", "#6d4c32", 0.78, 0.05, 0.0, "#000000", 0.0, Some("wood:#6d4c32,#422b1a,s=3,b=0.35")),
                ("p_sec", "#2d5a3c", 0.85, 0.0, 0.0, "#000000", 0.0, Some("fabric:#2d5a3c,#1d3d28,s=5,b=0.25")),
                ("p_metal", "#c4cdd6", 0.28, 0.88, 0.1, "#000000", 0.0, Some("brushed:#c4cdd6,#8a95a3,s=3,b=0.14")),
                ("p_dark", "#25211e", 0.72, 0.25, 0.0, "#000000", 0.0, None),
                ("p_acc", "#e6b43c", 0.24, 0.92, 0.2, "#000000", 0.0, None),
                ("p_glow", "#38e8ff", 0.20, 0.0, 0.0, "#38e8ff", 3.0, None),
            ],
            "gold_royal" | "royal" => [
                ("p_main", "#1d356b", 0.35, 0.25, 0.6, "#000000", 0.0, None),
                ("p_sec", "#8c1d2e", 0.55, 0.10, 0.2, "#000000", 0.0, Some("fabric:#8c1d2e,#59101c,s=6,b=0.2")),
                ("p_metal", "#f2c14e", 0.18, 0.95, 0.3, "#000000", 0.0, Some("brushed:#f2c14e,#b8861e,s=3,b=0.1")),
                ("p_dark", "#141824", 0.45, 0.50, 0.0, "#000000", 0.0, None),
                ("p_acc", "#f4f6fa", 0.22, 0.10, 0.5, "#000000", 0.0, Some("marble:#f4f6fa,#cbd5e1,s=3,b=0.1")),
                ("p_glow", "#ffd43b", 0.18, 0.0, 0.0, "#ffd43b", 2.8, None),
            ],
            "dark_souls" | "gothic" => [
                ("p_main", "#38363a", 0.68, 0.45, 0.0, "#000000", 0.0, Some("noise:#38363a,#211f24,s=4,b=0.5")),
                ("p_sec", "#5e1c24", 0.80, 0.05, 0.0, "#000000", 0.0, Some("fabric:#5e1c24,#330c12,s=5,b=0.3")),
                ("p_metal", "#7d828c", 0.36, 0.85, 0.0, "#000000", 0.0, Some("rust:#7d828c,#4a3228,s=4,b=0.3")),
                ("p_dark", "#121114", 0.74, 0.35, 0.0, "#000000", 0.0, None),
                ("p_acc", "#a8874c", 0.38, 0.82, 0.0, "#000000", 0.0, None),
                ("p_glow", "#ff5511", 0.22, 0.0, 0.0, "#ff5511", 3.4, None),
            ],
            "pastel" | "arcade" => [
                ("p_main", "#4cc0ff", 0.42, 0.05, 0.4, "#000000", 0.0, None),
                ("p_sec", "#ff7eb6", 0.45, 0.05, 0.3, "#000000", 0.0, None),
                ("p_metal", "#ffd43b", 0.25, 0.85, 0.2, "#000000", 0.0, None),
                ("p_dark", "#242848", 0.55, 0.10, 0.0, "#000000", 0.0, None),
                ("p_acc", "#55f2a8", 0.38, 0.05, 0.2, "#000000", 0.0, None),
                ("p_glow", "#fff066", 0.20, 0.0, 0.0, "#fff066", 2.4, None),
            ],
            "scifi" | "mecha" => [
                ("p_main", "#e2e8f0", 0.26, 0.20, 0.8, "#000000", 0.0, None),
                ("p_sec", "#334155", 0.42, 0.65, 0.0, "#000000", 0.0, Some("hex_armor:#334155,#1e293b,s=5,b=0.25")),
                ("p_metal", "#94a3b8", 0.22, 0.92, 0.1, "#000000", 0.0, Some("brushed:#94a3b8,#64748b,s=3,b=0.14")),
                ("p_dark", "#0f172a", 0.38, 0.55, 0.0, "#000000", 0.0, Some("carbon:#1e293b,#0f172a,s=3,b=0.14")),
                ("p_acc", "#f97316", 0.30, 0.20, 0.6, "#000000", 0.0, None),
                ("p_glow", "#00e5ff", 0.15, 0.0, 0.0, "#00e5ff", 3.2, None),
            ],
            _ => [
                ("p_main", "#1c2438", 0.34, 0.55, 0.3, "#000000", 0.0, Some("hex_armor:#1c2438,#0f1524,s=4,b=0.2")),
                ("p_sec", "#2b1e48", 0.40, 0.35, 0.2, "#000000", 0.0, None),
                ("p_metal", "#9eb0c8", 0.22, 0.90, 0.2, "#000000", 0.0, Some("brushed:#9eb0c8,#5c6b80,s=3,b=0.14")),
                ("p_dark", "#0b0f1a", 0.46, 0.45, 0.0, "#000000", 0.0, Some("carbon:#182032,#0b0f1a,s=3,b=0.14")),
                ("p_acc", "#ff2a85", 0.28, 0.20, 0.5, "#000000", 0.0, None),
                ("p_glow", "#22f2ff", 0.14, 0.0, 0.0, "#22f2ff", 3.4, None),
            ],
        };
        for (id, col, r, m, cc, em, ei, tex) in defs {
            let mut md = MaterialDef::default_mat(id);
            md.color = col.into();
            md.roughness = r;
            md.metallic = m;
            md.clearcoat = cc;
            md.emissive = em.into();
            md.emissive_intensity = ei;
            if let Some(tr) = tex {
                md.texture = Some(TextureRecipe::parse(tr));
            }
            self.state.materials.insert(id.into(), md);
        }
        Ok(())
    }

    pub fn object_anchors_json(&self, obj_id: Option<&str>) -> Value {
        let mut map = serde_json::Map::new();
        for o in &self.state.objects {
            if let Some(filter) = obj_id {
                if !matches_wildcard(&o.id, filter) { continue; }
            }
            if let Some((mn, mx)) = obj_world_aabb(self, &o.id) {
                let c = (mn + mx) * 0.5;
                map.insert(o.id.clone(), json!({
                    "top": [c.x, mx.y, c.z], "bottom": [c.x, mn.y, c.z],
                    "left": [mn.x, c.y, c.z], "right": [mx.x, c.y, c.z],
                    "front": [c.x, c.y, mx.z], "back": [c.x, c.y, mn.z],
                    "center": [c.x, c.y, c.z], "size": [mx.x - mn.x, mx.y - mn.y, mx.z - mn.z]
                }));
            }
        }
        if let Some(rf) = self.compute_ref_fit_json() {
            map.insert("_ref_fit".into(), rf);
        }
        Value::Object(map)
    }

    #[allow(dead_code)]
    pub fn audit_scene(&self) -> Value {
        self.audit_scene_internal(&[], true)
    }

    pub fn audit_scene_ex(&self, verbose: bool) -> Value {
        self.audit_scene_internal(&[], verbose)
    }

    #[allow(dead_code)]
    pub fn audit_scene_autofix(&mut self) -> Value {
        self.audit_scene_autofix_ex(true)
    }

    pub fn audit_scene_autofix_ex(&mut self, verbose: bool) -> Value {
        let initial = self.audit_scene_internal(&[], false);
        let mut applied: Vec<String> = Vec::new();
        // 1. Safe auto-fix inverted closed winding (`fix_winding`)
        if let Some(inv) = initial.get("inverted_winding").and_then(|v| v.as_array()) {
            for item in inv {
                if let Some(s) = item.as_str() {
                    let oid = s.split_whitespace().next().unwrap_or("");
                    if !oid.is_empty() {
                        let cmd = format!("mod {} fix_winding", oid);
                        let _ = self.exec(&cmd);
                        applied.push(cmd);
                    }
                }
            }
        }
        // 2. Safe auto-fix poor/degenerate UVs (`uv:smart` >= 60%)
        if let Some(buvs) = initial.get("bad_uvs").and_then(|v| v.as_array()) {
            for item in buvs {
                if let Some(s) = item.as_str() {
                    let oid = s.split_whitespace().next().unwrap_or("");
                    if !oid.is_empty() {
                        let cmd = format!("mod {} uv:smart", oid);
                        let _ = self.exec(&cmd);
                        applied.push(cmd);
                    }
                }
            }
        }
        // 3. Safe rigid group ground & camera framing
        let has_floating = initial.get("floating").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        let has_oov = initial.get("out_of_view").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if has_floating {
            let _ = self.exec("ground all");
            applied.push("ground all".into());
        }
        if has_oov || has_floating {
            let _ = self.exec("cam auto hero");
            applied.push("cam auto hero".into());
        }
        self.audit_scene_internal(&applied, verbose)
    }

    fn audit_scene_internal(&self, applied_fixes: &[String], verbose: bool) -> Value {
        let built = self.build_all_meshes();
        let (eye, tgt, fov) = self.resolved_camera_at(self.state.timeline.time);
        let view = Mat4::look_at(eye, tgt, Vec3::new(0.0, 1.0, 0.0));
        let proj = Mat4::perspective(fov, 4.0 / 3.0, 0.05, 250.0);
        let vp = proj.mul(view);

        let mut total_tris = 0usize;
        let mut total_non_ref = 0usize;
        let mut g_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut g_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        let mut floating: Vec<String> = Vec::new();
        let mut disconnected: Vec<String> = Vec::new();
        let mut out_of_view: Vec<String> = Vec::new();
        let mut unbound_animated: Vec<String> = Vec::new();
        let mut bad_uvs: Vec<String> = Vec::new();
        let mut inverted_winding: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut objects_info: Vec<Value> = if verbose { Vec::with_capacity(built.len()) } else { Vec::new() };
        struct AuditNode {
            id: String,
            parent: Option<String>,
            rig_attached: bool,
            mn: Vec3,
            mx: Vec3,
            is_env: bool,
        }
        let mut nodes: Vec<AuditNode> = Vec::with_capacity(built.len());

        let has_rig_anim = !self.state.rigs.is_empty() && !self.state.clips.is_empty();
        let bound_ids: HashSet<&str> = self.state.rigs.values().flat_map(|r| r.bindings.iter().map(|s| s.as_str())).collect();

        for (o, m, wm) in &built {
            if o.is_ref { continue; }
            total_non_ref += 1;
            let tris = m.indices.len() / 3;
            total_tris += tris;
            if m.positions.is_empty() { continue; }
            let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for &p in &m.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                mn = mn.min(wp);
                mx = mx.max(wp);
            }
            let c = (mn + mx) * 0.5;
            let clip_x = vp.m[0]*c.x + vp.m[4]*c.y + vp.m[8]*c.z + vp.m[12];
            let clip_y = vp.m[1]*c.x + vp.m[5]*c.y + vp.m[9]*c.z + vp.m[13];
            let clip_w = vp.m[3]*c.x + vp.m[7]*c.y + vp.m[11]*c.z + vp.m[15];
            let in_view = clip_w > 0.05 && (clip_x / clip_w).abs() <= 1.05 && (clip_y / clip_w).abs() <= 1.05;
            let is_env = o.kind == "plane" || o.kind == "floor" || o.kind == "terrain" || o.kind.starts_with("vfx_");
            if !is_env {
                g_min = g_min.min(mn);
                g_max = g_max.max(mx);
            }
            if !in_view && !is_env { out_of_view.push(o.id.clone()); }
            if has_rig_anim && mn.y > 0.12 && o.parent.is_none() && o.rig_attach.is_none() && !bound_ids.contains(o.id.as_str()) && !is_env {
                unbound_animated.push(o.id.clone());
            }
            let mat_opt = self.state.materials.get(&o.material);
            // Check degenerate UVs on textured materials
            if let Some(mat) = mat_opt {
                if mat.texture.is_some() && !mat.triplanar && !m.uvs.is_empty() {
                    let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                    for uv in &m.uvs {
                        umin = umin.min(uv[0]); umax = umax.max(uv[0]);
                        vmin = vmin.min(uv[1]); vmax = vmax.max(uv[1]);
                    }
                    if (umax - umin) < 1e-4 && (vmax - vmin) < 1e-4 {
                        bad_uvs.push(o.id.clone());
                    }
                }
            }
            let svol = crate::mesh::signed_volume(m);
            let closed = crate::mesh::is_mostly_closed(m);
            let uv_stats = crate::mesh::uv_audit_stats(m, wm, self.studs_scale());
            let uv_fill_pct = uv_stats.uv_fill_pct;
            let texel_density_1024 = uv_stats.texel_density_1024;
            let is_box_world_custom = o.kind == "custom"
                && o.params.first().map(|p| p.starts_with("uv_world_")).unwrap_or(false);
            let has_world_uv_mod = o.mods.iter().any(|md| {
                let l = md.to_lowercase();
                l.starts_with("uv:box_world") || l.starts_with("uv:triplanar") || l.starts_with("uv:world")
            });
            let is_tiling_mat = mat_opt
                .map(|mt| {
                    mt.triplanar
                        || mt.uv_world_scale > 1e-4
                        || (mt.uv_scale[0] - 1.0).abs() > 0.02
                        || (mt.uv_scale[1] - 1.0).abs() > 0.02
                })
                .unwrap_or(false);
            let is_tiling_uv = is_box_world_custom || has_world_uv_mod || is_tiling_mat || uv_stats.out_of_unit_bounds;

            if closed && svol < -1e-5 {
                inverted_winding.push(format!("{} (signed_volume={})", o.id, fmt_f(svol)));
            }
            if !is_env && !bad_uvs.contains(&o.id) {
                if is_tiling_uv {
                    if uv_stats.degenerate_faces > 0 {
                        bad_uvs.push(format!(
                            "{} (tiling degenerate_uv_faces={}/{}, texel_density={:.1} px/stud)",
                            o.id, uv_stats.degenerate_faces, uv_stats.total_faces, texel_density_1024
                        ));
                    } else if uv_stats.total_faces > 0 && texel_density_1024 < 1.0 {
                        bad_uvs.push(format!(
                            "{} (tiling texel_density={:.1} px/stud)",
                            o.id, texel_density_1024
                        ));
                    }
                } else if uv_fill_pct < 55.0 {
                    bad_uvs.push(format!("{} (uv_fill={:.1}%)", o.id, uv_fill_pct));
                }
            }
            nodes.push(AuditNode {
                id: o.id.clone(),
                parent: o.parent.clone(),
                rig_attached: o.rig_attach.is_some(),
                mn,
                mx,
                is_env,
            });
            if verbose {
                objects_info.push(json!({
                    "id": o.id, "kind": o.kind, "tris": tris, "in_view": in_view,
                    "signed_volume": svol, "closed": closed,
                    "uv_mode": if is_tiling_uv { "tiling" } else { "atlas" },
                    "uv_fill_pct": uv_fill_pct,
                    "texel_density_1024_px_per_stud": texel_density_1024,
                    "degenerate_uv_faces": uv_stats.degenerate_faces,
                    "min": [mn.x, mn.y, mn.z], "max": [mx.x, mx.y, mx.z],
                    "anchors": {
                        "top": [c.x, mx.y, c.z], "bottom": [c.x, mn.y, c.z],
                        "left": [mn.x, c.y, c.z], "right": [mx.x, c.y, c.z],
                        "front": [c.x, c.y, mx.z], "back": [c.x, c.y, mn.z], "center": [c.x, c.y, c.z]
                    }
                }));
            }
        }

        // Build AABB contact + parent-child graph before flagging floating/disconnected objects!
        let n = nodes.len();
        let eps = 0.08f32;
        let mut adj = vec![Vec::<usize>::new(); n];
        for i in 0..n {
            for j in (i + 1)..n {
                let par_link = nodes[i].parent.as_deref() == Some(nodes[j].id.as_str())
                    || nodes[j].parent.as_deref() == Some(nodes[i].id.as_str());
                let aabb_touch = nodes[i].mn.x <= nodes[j].mx.x + eps && nodes[i].mx.x >= nodes[j].mn.x - eps
                    && nodes[i].mn.y <= nodes[j].mx.y + eps && nodes[i].mx.y >= nodes[j].mn.y - eps
                    && nodes[i].mn.z <= nodes[j].mx.z + eps && nodes[i].mx.z >= nodes[j].mn.z - eps;
                if par_link || aabb_touch {
                    adj[i].push(j);
                    adj[j].push(i);
                }
            }
        }
        // BFS from all grounded / env / rig-attached nodes to find every supported part
        let mut supported = vec![false; n];
        let mut q = std::collections::VecDeque::new();
        for i in 0..n {
            if nodes[i].is_env || nodes[i].rig_attached || nodes[i].mn.y <= 0.12 {
                supported[i] = true;
                q.push_back(i);
            }
        }
        while let Some(u) = q.pop_front() {
            for &v in &adj[u] {
                if !supported[v] {
                    supported[v] = true;
                    q.push_back(v);
                }
            }
        }
        for i in 0..n {
            if nodes[i].is_env || nodes[i].rig_attached { continue; }
            if !supported[i] {
                floating.push(format!("{} (min_y={})", nodes[i].id, fmt_f(nodes[i].mn.y)));
            }
            if n > 1 && nodes[i].mn.y > 0.12 && adj[i].is_empty() {
                disconnected.push(nodes[i].id.clone());
            }
        }

        if built.is_empty() { warnings.push("Scene has 0 visible meshes.".into()); }
        if !out_of_view.is_empty() { warnings.push(format!("Objects out of camera view: {:?} -> fix: `cam auto hero`", out_of_view)); }
        if !floating.is_empty() { warnings.push(format!("Floating objects above Y=0 (not supported by ground contact graph): {:?} -> fix: `ground group` or `ground all`", floating)); }
        if !disconnected.is_empty() { warnings.push(format!("Disconnected parts not touching any neighbor: {:?} -> fix: `snap <part> to <base> top`", disconnected)); }
        if !bad_uvs.is_empty() { warnings.push(format!("Degenerate UVs on textured meshes: {:?} -> fix: `mod <id> uv:smart` or `mat <m> tri=1`", bad_uvs)); }
        if !inverted_winding.is_empty() { warnings.push(format!("Inverted winding (negative signed_volume): {:?} -> fix: `mod <id> fix_winding`", inverted_winding)); }
        if !unbound_animated.is_empty() { warnings.push(format!("Unbound parts will detach during rig animation: {:?} -> fix: `bind <id> <rig>` or `attach <id> <rig:bone> keep`", unbound_animated)); }
        if total_tris > 20000 { warnings.push(format!("Total tris {} exceeds Roblox 20k budget -> fix: `mod <id> decimate:0.5`", total_tris)); }

        let bounds_global = if g_min.x.is_finite() {
            let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
            json!({
                "min": [r3(g_min.x), r3(g_min.y), r3(g_min.z)],
                "max": [r3(g_max.x), r3(g_max.y), r3(g_max.z)],
                "size": [r3(g_max.x - g_min.x), r3(g_max.y - g_min.y), r3(g_max.z - g_min.z)]
            })
        } else {
            json!(null)
        };

        let mut report = serde_json::Map::new();
        report.insert("ok".into(), json!(warnings.is_empty()));
        report.insert("total_objects".into(), json!(total_non_ref));
        report.insert("total_tris".into(), json!(total_tris));
        report.insert("tris_total".into(), json!(total_tris));
        report.insert("roblox_budget_ok".into(), json!(total_tris <= 20000));
        report.insert("bounds_global".into(), bounds_global);
        report.insert("out_of_view".into(), json!(out_of_view));
        report.insert("floating".into(), json!(floating));
        report.insert("disconnected".into(), json!(disconnected));
        report.insert("bad_uvs".into(), json!(bad_uvs));
        report.insert("inverted_winding".into(), json!(inverted_winding));
        report.insert("unbound_animated".into(), json!(unbound_animated));
        report.insert("applied_fixes".into(), json!(applied_fixes));
        report.insert("warnings".into(), json!(warnings));
        if let Some(erg) = self.audit_avatar_ergonomics_json(4.0) {
            if let Some(arr) = erg.get("issues").and_then(|v| v.as_array()) {
                for it in arr {
                    if let Some(d) = it.get("detail").and_then(|v| v.as_str()) {
                        warnings.push(format!("Ergonomics: {}", d));
                    }
                }
            }
            report.insert("avatar_ergonomics".into(), erg);
            report.insert("warnings".into(), json!(warnings));
            report.insert("ok".into(), json!(warnings.is_empty()));
        }
        if let Some(rf) = self.compute_ref_fit_json() {
            report.insert("ref_fit".into(), rf);
        }
        if verbose {
            report.insert("objects".into(), json!(objects_info));
        }
        Value::Object(report)
    }

    /// Return exact rig hierarchy, rest head/tail, live world-space bone positions at `t`, constraints & bindings for AI!
    pub fn rig_info_json(&self, rig_filter: Option<&str>) -> Value {
        let t = self.state.timeline.time;
        let clip = self.active_clip();
        let mut out = serde_json::Map::new();
        for (rid, rig) in &self.state.rigs {
            if let Some(f) = rig_filter {
                if !matches_wildcard(rid, f) { continue; }
            }
            let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
            let mut bones_info = Vec::with_capacity(rig.bones.len());
            for (bi, b) in rig.bones.iter().enumerate() {
                let tail_local = Vec3::from_arr(b.tail) - Vec3::from_arr(b.head);
                let w_head = world_pose[bi].transform_point(Vec3::ZERO);
                let w_tail = world_pose[bi].transform_point(tail_local);
                bones_info.push(json!({
                    "name": b.name,
                    "parent": b.parent,
                    "rest_head": b.head,
                    "rest_tail": b.tail,
                    "world_head": [w_head.x, w_head.y, w_head.z],
                    "world_tail": [w_tail.x, w_tail.y, w_tail.z],
                    "rot": b.rot
                }));
            }
            out.insert(rid.clone(), json!({
                "origin": rig.origin,
                "skin_mode": rig.skin_mode,
                "bindings": rig.bindings,
                "weight_overrides": rig.weight_overrides,
                "ik_chains": rig.ik_chains.iter().map(|c| json!({
                    "id": c.id, "end_bone": c.end_bone, "target": c.target,
                    "pole": c.pole, "foot_lock_y": c.foot_lock_y, "weight": c.weight
                })).collect::<Vec<_>>(),
                "springs": rig.springs.iter().map(|s| json!({
                    "bone": s.bone, "stiffness": s.stiffness, "damping": s.damping, "gravity": s.gravity
                })).collect::<Vec<_>>(),
                "look_ats": rig.look_ats.iter().map(|l| json!({
                    "bone": l.bone, "target": l.target, "weight": l.weight
                })).collect::<Vec<_>>(),
                "bones": bones_info
            }));
        }
        json!({
            "time": t,
            "active_clip": self.state.timeline.active_clip,
            "rigs": out
        })
    }

    /// Engine AAA budget gate (`roblox` | `mobile` | `unity` | `ue5`):
    /// checks total tris, draw calls/objects, estimated texture VRAM, bone count, colliders & sockets.
    pub fn budget_check(&self, profile: &str) -> Value {
        let prof = profile.trim().to_lowercase();
        let (prof_name, max_tris, max_objs, max_vram_mb, max_bones): (&str, usize, usize, f32, usize) = match prof.as_str() {
            "mobile" | "ios" | "android" => ("mobile", 35_000, 80, 64.0, 64),
            "unity" | "urp" | "hdrp" => ("unity", 100_000, 256, 256.0, 128),
            "ue5" | "unreal" | "ue" => ("ue5", 250_000, 512, 512.0, 256),
            _ => ("roblox", 20_000, 64, 32.0, 75),
        };
        let built = self.build_all_meshes();
        let mut total_tris = 0usize;
        let mut obj_count = 0usize;
        let mut collider_count = 0usize;
        let mut used_mats: HashSet<&str> = HashSet::new();
        for (o, m, _) in &built {
            if o.is_ref || o.id.starts_with("UCX_") { continue; }
            obj_count += 1;
            total_tris += m.indices.len() / 3;
            if o.collider.is_some() { collider_count += 1; }
            used_mats.insert(o.material.as_str());
        }
        // Also count hidden or UCX collider-only objects
        for o in &self.state.objects {
            if !o.is_ref && o.collider.is_some() && (!o.visible || o.id.starts_with("UCX_")) {
                collider_count += 1;
            }
        }
        let post_merge_parts = if obj_count == 0 { 0 } else { used_mats.len().max(1) };
        let effective_draw_calls = if prof_name == "roblox" { post_merge_parts } else { obj_count };

        let mut vram_bytes = 0u64;
        for (mid, mat) in &self.state.materials {
            if !used_mats.contains(mid.as_str()) { continue; }
            if let Some(ref tex) = mat.texture {
                if prof_name == "roblox" {
                    // Roblox compresses SurfaceAppearance PBR sets via BCn/ASTC + streaming (cap 1024px -> ~1.5 MB/set)
                    let r = tex.res.clamp(256, 1024) as u64;
                    vram_bytes += r * r * 3 / 2;
                } else {
                    // Compressed GPU PBR set (BC7/ASTC ~1 B/px * 3 maps * 1.33 mip chain -> ~4 MB @ 1024px)
                    let r = tex.res.max(256) as u64;
                    vram_bytes += r * r * 4;
                }
            }
        }
        for _ in self.state.vfx_stacks.values() {
            // 4x4 128px flipbook = 512x512 BC7 (~256 KB compressed on Roblox, ~1 MB uncompressed)
            vram_bytes += if prof_name == "roblox" { 256 * 1024 } else { 512 * 512 * 4 };
        }
        let vram_mb = (vram_bytes as f64 / (1024.0 * 1024.0)) as f32;
        let max_rig_bones = self.state.rigs.values().map(|r| r.bones.len()).max().unwrap_or(0);
        let socket_count = self.state.sockets.len();

        let mut violations: Vec<String> = Vec::new();
        let mut advisories: Vec<String> = Vec::new();
        if total_tris > max_tris {
            violations.push(format!("tris {} > {} ({} limit)", total_tris, max_tris, prof_name));
        }
        if effective_draw_calls > max_objs {
            violations.push(format!("objects/draw_calls {} > {} ({} limit)", effective_draw_calls, max_objs, prof_name));
        }
        if vram_mb > max_vram_mb {
            violations.push(format!("est_vram_mb {:.1} > {:.1} ({} limit)", vram_mb, max_vram_mb, prof_name));
        }
        if max_rig_bones > max_bones {
            violations.push(format!("bones {} > {} ({} limit)", max_rig_bones, max_bones, prof_name));
        }
        if obj_count > 0 && collider_count == 0 {
            advisories.push("no colliders assigned (add `collider <id|all> convex|box`)".into());
        }
        if !self.state.rigs.is_empty() && socket_count == 0 {
            advisories.push("rig present with 0 sockets (add `socket <id> @pos parent=rig:bone`)".into());
        }
        json!({
            "ok": violations.is_empty(),
            "profile": prof_name,
            "actual": {
                "tris": total_tris,
                "objects": effective_draw_calls,
                "objects_pre_merge": obj_count,
                "post_merge_parts": post_merge_parts,
                "materials": used_mats.len(),
                "est_vram_mb": (vram_mb * 100.0).round() / 100.0,
                "bones": max_rig_bones,
                "colliders": collider_count,
                "sockets": socket_count
            },
            "limits": {
                "max_tris": max_tris,
                "max_objects": max_objs,
                "max_vram_mb": max_vram_mb,
                "max_bones": max_bones
            },
            "violations": violations,
            "advisories": advisories
        })
    }

    pub(super) fn cmd_budget(&mut self, args: &[String]) -> Result<(), String> {
        let profile = args.first().map(|s| s.as_str()).unwrap_or("roblox");
        let rep = self.budget_check(profile);
        if rep["ok"].as_bool().unwrap_or(false) {
            Ok(())
        } else {
            let v: Vec<&str> = rep["violations"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                .unwrap_or_default();
            Err(format!("budget({}) exceeded: {}", profile, v.join("; ")))
        }
    }

    /// Temporal animation audit across `samples` frames: detects foot-sliding, ground penetration,
    /// velocity spikes, dead tracks, and unbound meshes, with exact Micro-DSL fix hints.
    pub fn audit_animation(&self, samples: usize) -> Value {
        let n = samples.clamp(4, 32);
        let dur = self.state.timeline.duration.max(0.1);
        let dt = dur / (n - 1).max(1) as f32;
        let clip_opt = self.active_clip();

        let mut dead_tracks: Vec<String> = Vec::new();
        let mut ground_penetration: Vec<String> = Vec::new();
        let mut foot_sliding: Vec<String> = Vec::new();
        let mut velocity_spikes: Vec<String> = Vec::new();
        let mut loop_seam_pops: Vec<String> = Vec::new();
        let mut joint_limit_violations: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        if let Some(clip) = clip_opt {
            let clip_low = clip.name.to_lowercase();
            let check_loop = self.state.timeline.looping
                && !clip_low.contains("death")
                && !clip_low.contains("knockback")
                && !clip_low.contains("fall");
            for tr in &clip.tracks {
                if tr.target == "cam" || tr.target.starts_with("mat:") || tr.target.starts_with("light:") {
                    continue;
                }
                if let Some((rid, rest)) = tr.target.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if let Some(cid) = rest.strip_prefix("ik:") {
                            if !rig.ik_chains.iter().any(|c| c.id == cid) {
                                dead_tracks.push(tr.target.clone());
                            }
                        } else if rig.bone_index(rest).is_none() {
                            dead_tracks.push(tr.target.clone());
                        }
                    } else {
                        dead_tracks.push(tr.target.clone());
                    }
                    // Check anatomical joint limits on humanoid/R15/Mixamo limbs & neck/head
                    if tr.prop == "rot" {
                        let bl = rest.to_lowercase();
                        let is_knee = bl.contains("shin_") || bl.contains("lowerleg")
                            || bl == "mixamorig:leftleg" || bl == "mixamorig:rightleg";
                        let is_elbow = bl.contains("lower_arm_") || bl.contains("lowerarm") || bl.contains("forearm");
                        let is_head = bl == "head" || bl == "neck" || bl == "mixamorig:head" || bl == "mixamorig:neck";
                        if is_knee || is_elbow || is_head {
                            for k in &tr.keys {
                                if is_knee && (k.value[0] < -12.0 || k.value[0] > 155.0) {
                                    joint_limit_violations.push(format!("{} knee rx={:.0}deg @ {:.2}s", tr.target, k.value[0], k.time));
                                    break;
                                }
                                if is_elbow && (k.value[0] > 18.0 || k.value[0] < -160.0) {
                                    joint_limit_violations.push(format!("{} elbow rx={:.0}deg @ {:.2}s", tr.target, k.value[0], k.time));
                                    break;
                                }
                                if is_head && k.value[1].abs() > 92.0 {
                                    joint_limit_violations.push(format!("{} neck/head yaw={:.0}deg @ {:.2}s", tr.target, k.value[1], k.time));
                                    break;
                                }
                            }
                        }
                    }
                } else if !self.state.objects.iter().any(|o| o.id == tr.target) {
                    dead_tracks.push(tr.target.clone());
                }
                // Check loop-seam continuity between t=0 and t=dur
                if check_loop && tr.keys.len() >= 2 {
                    if tr.prop == "rot" {
                        let q0 = tr.sample_quat(0.0);
                        let q1 = tr.sample_quat(dur);
                        let dot = (q0[0] * q1[0] + q0[1] * q1[1] + q0[2] * q1[2] + q0[3] * q1[3]).abs().clamp(0.0, 1.0);
                        let ang_deg = 2.0 * dot.acos().to_degrees();
                        if ang_deg > 10.0 {
                            loop_seam_pops.push(format!("{} rot gap {:.1}deg", tr.target, ang_deg));
                        }
                    } else if tr.prop == "pos" {
                        let p0 = tr.sample(0.0);
                        let p1 = tr.sample(dur);
                        let dist = ((p0[0] - p1[0]).powi(2) + (p0[1] - p1[1]).powi(2) + (p0[2] - p1[2]).powi(2)).sqrt();
                        if dist > 0.06 {
                            loop_seam_pops.push(format!("{} pos gap {:.2}u", tr.target, dist));
                        }
                    }
                }
            }
        }

        // Sample all rig bones across timeline to catch foot penetration, sliding, and teleport spikes
        let mut min_y_overall = f32::MAX;
        for (rid, rig) in &self.state.rigs {
            let mut prev_pos: Option<Vec<Vec3>> = None;
            let mut pen_bones: HashSet<String> = HashSet::new();
            let mut slide_bones: HashSet<String> = HashSet::new();
            let mut spike_bones: HashSet<String> = HashSet::new();
            for s in 0..n {
                let t = dur * (s as f32 / (n - 1).max(1) as f32);
                let (wpose, _, _) = rig.compute_pose_matrices(clip_opt, t);
                let mut cur_pos = Vec::with_capacity(rig.bones.len());
                for (bi, b) in rig.bones.iter().enumerate() {
                    let p = wpose[bi].transform_point(Vec3::ZERO);
                    cur_pos.push(p);
                    min_y_overall = min_y_overall.min(p.y);
                    let low = b.name.to_lowercase();
                    let is_r6_leg = low == "left leg" || low == "right leg";
                    let is_foot = is_r6_leg || low.contains("foot") || low.contains("lower_l") || low.contains("lower_r");
                    let sole_y = if is_r6_leg {
                        let drop = (b.head[1] - rig.origin[1]).max(0.0);
                        let mut my = f32::MAX;
                        for &sx in &[-0.17f32, 0.17] {
                            for &sz in &[-0.17f32, 0.17] {
                                my = my.min(wpose[bi].transform_point(Vec3::new(sx, -drop, sz)).y);
                            }
                        }
                        my
                    } else {
                        p.y
                    };
                    if is_foot && sole_y < rig.origin[1] - 0.04 {
                        pen_bones.insert(format!("{}:{} (y={:.2} @ {:.2}s)", rid, b.name, sole_y, t));
                    }
                    if let Some(ref pp) = prev_pos {
                        let d = p - pp[bi];
                        let speed = d.len() / dt.max(1e-3);
                        if speed > 18.0 {
                            spike_bones.insert(format!("{}:{} ({:.1}u/s @ {:.2}s)", rid, b.name, speed, t));
                        }
                        if is_foot && p.y < rig.origin[1] + 0.09 && pp[bi].y < rig.origin[1] + 0.09 {
                            let hspeed = d.x.hypot(d.z) / dt.max(1e-3);
                            if hspeed > 2.2 {
                                slide_bones.insert(format!("{}:{} ({:.1}u/s @ {:.2}s)", rid, b.name, hspeed, t));
                            }
                        }
                    }
                }
                prev_pos = Some(cur_pos);
            }
            ground_penetration.extend(pen_bones);
            foot_sliding.extend(slide_bones);
            velocity_spikes.extend(spike_bones);
        }

        // Audit attached tools/props (`ref_tool` or any `rig_attach` object): `tool_tip_up_y` & `clipping_check`
        let mut tool_reports: Vec<Value> = Vec::new();
        let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
        let attached_tools: Vec<&SceneObject> = self
            .state
            .objects
            .iter()
            .filter(|o| o.visible && o.rig_attach.is_some())
            .collect();
        for tool in &attached_tools {
            let Some(ref att) = tool.rig_attach else { continue; };
            let Some((rid, bname)) = att.split_once(':') else { continue; };
            let Some(rig) = self.state.rigs.get(rid) else { continue; };
            let Some(hand_bi) = rig.bone_index(bname) else { continue; };
            let mesh = self.get_object_mesh(tool);
            if mesh.positions.is_empty() { continue; }
            let local_m = Mat4::from_trs(tool.pos, tool.rot, tool.scale);
            // Identify grip (closest vertex to local hand origin) and tip (farthest vertex from hand origin)
            let mut grip_local = Vec3::ZERO;
            let mut tip_local = Vec3::new(0.0, 1.0, 0.0);
            let mut min_d2 = f32::MAX;
            let mut max_d2 = -1.0f32;
            for &vp in &mesh.positions {
                let lp = local_m.transform_point(Vec3::from_arr(vp));
                let d2 = lp.len_sq();
                if d2 < min_d2 { min_d2 = d2; grip_local = lp; }
                if d2 > max_d2 { max_d2 = d2; tip_local = lp; }
            }
            let tool_len = (tip_local - grip_local).len();
            let hand_parent = rig.bones[hand_bi].parent.as_deref().and_then(|pn| rig.bone_index(pn));
            let hand_grandparent = hand_parent.and_then(|pi| rig.bones.get(pi).and_then(|b| b.parent.as_deref()).and_then(|pn| rig.bone_index(pn)));

            let mut tip_y_min = f32::MAX;
            let mut tip_y_max = f32::MIN;
            let mut tip_y_start = 0.0f32;
            let mut tip_y_end = 0.0f32;
            let mut peak_t = 0.0f32;
            let mut peak_above_hand = f32::MIN;
            let mut sum_above_hand = 0.0f32;
            let mut pitch_min = f32::MAX;
            let mut pitch_max = f32::MIN;
            let mut ground_clips = 0usize;
            let mut body_clips = 0usize;
            let mut min_ground_clear = f32::MAX;
            let mut min_body_clear = f32::MAX;
            let mut worst_frame_t = 0.0f32;
            let mut clip_details: Vec<String> = Vec::new();
            let mut frames_json: Vec<Value> = Vec::with_capacity(n);

            let ground_y = rig.origin[1];
            let unit_scale = 1.0 / self.studs_scale();
            for s in 0..n {
                let t = dur * (s as f32 / (n - 1).max(1) as f32);
                let (wpose, _, _) = rig.compute_pose_matrices(clip_opt, t);
                let bm = wpose[hand_bi];
                let hand_w = bm.transform_point(Vec3::ZERO);
                let grip_w = bm.transform_point(grip_local);
                let tip_w = bm.transform_point(tip_local);
                let shaft = tip_w - grip_w;
                let horiz = shaft.x.hypot(shaft.z).max(1e-5);
                let pitch_deg = shaft.y.atan2(horiz).to_degrees();
                let up_y = tip_w.y - hand_w.y;

                if s == 0 { tip_y_start = tip_w.y; }
                if s + 1 == n { tip_y_end = tip_w.y; }
                if tip_w.y < tip_y_min { tip_y_min = tip_w.y; }
                if tip_w.y > tip_y_max { tip_y_max = tip_w.y; peak_t = t; }
                if up_y > peak_above_hand { peak_above_hand = up_y; }
                sum_above_hand += up_y;
                pitch_min = pitch_min.min(pitch_deg);
                pitch_max = pitch_max.max(pitch_deg);

                // Sample 5 points along shaft (25%..100%) to detect ground and body clipping
                let mut frame_g_clip = false;
                let mut frame_b_clip = false;
                for si in 1..=5 {
                    let f = 0.25 + 0.75 * (si as f32 / 5.0);
                    let pt = grip_w + shaft * f;
                    let g_clear = pt.y - ground_y;
                    if g_clear < min_ground_clear {
                        min_ground_clear = g_clear;
                        if g_clear < 0.02 { worst_frame_t = t; }
                    }
                    if g_clear < 0.02 && !frame_g_clip {
                        frame_g_clip = true;
                        ground_clips += 1;
                        if clip_details.len() < 8 {
                            clip_details.push(format!("ground clip y={:.2} @ {:.2}s", pt.y, t));
                        }
                    }
                    for (bi, b) in rig.bones.iter().enumerate() {
                        if bi == hand_bi || Some(bi) == hand_parent || Some(bi) == hand_grandparent {
                            continue;
                        }
                        let bl = b.name.to_ascii_lowercase();
                        let b_rad = if bl.contains("head") {
                            0.42 * unit_scale
                        } else if bl.contains("torso") || bl.contains("chest") || bl.contains("spine") {
                            0.55 * unit_scale
                        } else if bl.contains("leg") || bl.contains("thigh") || bl.contains("shin") {
                            0.30 * unit_scale
                        } else {
                            continue;
                        };
                        let bp = wpose[bi].transform_point(Vec3::ZERO);
                        let clear = (pt - bp).len() - b_rad;
                        if clear < min_body_clear {
                            min_body_clear = clear;
                            if clear < 0.0 { worst_frame_t = t; }
                        }
                        if clear < 0.0 && !frame_b_clip {
                            frame_b_clip = true;
                            body_clips += 1;
                            if clip_details.len() < 8 {
                                clip_details.push(format!("body clip '{}' (clear={:.2}) @ {:.2}s", b.name, clear, t));
                            }
                        }
                    }
                }

                frames_json.push(json!({
                    "t": r3(t),
                    "tip_y": r3(tip_w.y),
                    "hand_y": r3(hand_w.y),
                    "tip_up_y": r3(up_y),
                    "tip_pitch_deg": r3(pitch_deg)
                }));
            }

            let clip_ok = ground_clips == 0 && body_clips == 0;
            if !clip_ok {
                warnings.push(format!(
                    "Attached tool '{}' clips during animation (ground_clips={}, body_clips={}, worst @ {:.2}s): {:?}",
                    tool.id, ground_clips, body_clips, worst_frame_t, clip_details
                ));
            }
            tool_reports.push(json!({
                "id": tool.id,
                "attach": att,
                "length": r3(tool_len),
                "tool_tip_up_y": {
                    "min": r3(tip_y_min),
                    "max": r3(tip_y_max),
                    "start": r3(tip_y_start),
                    "peak": r3(tip_y_max),
                    "peak_t": r3(peak_t),
                    "end": r3(tip_y_end),
                    "peak_above_hand_y": r3(peak_above_hand),
                    "avg_above_hand_y": r3(sum_above_hand / n as f32),
                    "tip_pitch_deg_min": r3(pitch_min),
                    "tip_pitch_deg_max": r3(pitch_max)
                },
                "clipping_check": {
                    "ok": clip_ok,
                    "ground_clips": ground_clips,
                    "body_clips": body_clips,
                    "min_ground_clearance": r3(min_ground_clear),
                    "min_body_clearance": if min_body_clear < 1e8 { r3(min_body_clear) } else { 999.0 },
                    "worst_frame_t": r3(worst_frame_t),
                    "details": clip_details
                },
                "frames": frames_json
            }));
        }

        if clip_opt.is_none() {
            warnings.push("No active animation clip -> fix: `act <rig> cleave` or `anim_preset <rig> walk`".into());
        }
        if !dead_tracks.is_empty() {
            warnings.push(format!("Dead tracks targeting missing objects/bones: {:?}", dead_tracks));
        }
        if !ground_penetration.is_empty() {
            warnings.push(format!("Foot/limb ground penetration: {:?} -> fix: `foot_lock <rig> y=0`", ground_penetration));
        }
        if !foot_sliding.is_empty() {
            warnings.push(format!("Foot sliding during stance: {:?} -> fix: `foot_lock <rig> y=0` or pin `ik_track`", foot_sliding));
        }
        if !velocity_spikes.is_empty() {
            warnings.push(format!("Sudden velocity spikes detected: {:?} -> fix: `anim_edit smooth` or add intermediate breakdown key", velocity_spikes));
        }
        if !loop_seam_pops.is_empty() {
            warnings.push(format!("Loop seam pops at t=0 vs t=dur: {:?} -> fix: `anim_edit loop_fix`", loop_seam_pops));
        }
        if !joint_limit_violations.is_empty() {
            warnings.push(format!("Anatomical joint-limit violations: {:?} -> fix: `scene_anim_audit fix=true`", joint_limit_violations));
        }

        let primary_tip = tool_reports.first().and_then(|r| r.get("tool_tip_up_y")).cloned();
        let primary_clip = tool_reports.first().and_then(|r| r.get("clipping_check")).cloned();
        let mut out = json!({
            "ok": warnings.is_empty(),
            "active_clip": self.state.timeline.active_clip,
            "duration": dur,
            "samples": n,
            "events": clip_opt.map(|c| c.events.len()).unwrap_or(0),
            "hitstops": clip_opt.map(|c| c.hitstops.len()).unwrap_or(0),
            "dead_tracks": dead_tracks,
            "ground_penetration": ground_penetration,
            "foot_sliding": foot_sliding,
            "velocity_spikes": velocity_spikes,
            "loop_seam_pops": loop_seam_pops,
            "joint_limit_violations": joint_limit_violations,
            "warnings": warnings
        });
        if !tool_reports.is_empty() {
            if let Some(obj) = out.as_object_mut() {
                obj.insert("tools".into(), Value::Array(tool_reports));
                if let Some(pt) = primary_tip { obj.insert("tool_tip_up_y".into(), pt); }
                if let Some(pc) = primary_clip { obj.insert("clipping_check".into(), pc); }
            }
        }
        out
    }

    /// Audit AND auto-fix common animation issues: joint hyperextension clamp, foot_lock pin activation, and seamless loop closure!
    pub fn audit_animation_fix(&mut self, samples: usize) -> Value {
        let initial = self.audit_animation(samples);
        let mut applied_fixes: Vec<String> = Vec::new();
        let cname = self.state.timeline.active_clip.clone();

        // 1. Clamp anatomical joint-limit violations in active clip
        if initial.get("joint_limit_violations").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false) {
            if let Some(clip) = self.state.clips.get_mut(&cname) {
                let mut clamped = 0usize;
                for tr in &mut clip.tracks {
                    if tr.prop != "rot" { continue; }
                    let Some((_, rest)) = tr.target.split_once(':') else { continue; };
                    let bl = rest.to_lowercase();
                    let is_knee = bl.contains("shin_") || bl.contains("lowerleg")
                        || bl == "mixamorig:leftleg" || bl == "mixamorig:rightleg";
                    let is_elbow = bl.contains("lower_arm_") || bl.contains("lowerarm") || bl.contains("forearm");
                    let is_head = bl == "head" || bl == "neck" || bl == "mixamorig:head" || bl == "mixamorig:neck";
                    for k in &mut tr.keys {
                        if is_knee {
                            let c = k.value[0].clamp(-4.0, 148.0);
                            if (c - k.value[0]).abs() > 1e-3 { k.value[0] = c; clamped += 1; }
                        } else if is_elbow {
                            let c = k.value[0].clamp(-152.0, 10.0);
                            if (c - k.value[0]).abs() > 1e-3 { k.value[0] = c; clamped += 1; }
                        } else if is_head {
                            let c = k.value[1].clamp(-85.0, 85.0);
                            if (c - k.value[1]).abs() > 1e-3 { k.value[1] = c; clamped += 1; }
                        }
                    }
                }
                if clamped > 0 {
                    applied_fixes.push(format!("clamped {} anatomical joint-limit key(s)", clamped));
                }
            }
        }

        // 2. Enable foot_lock + X/Z foot-pin on rigs with ground penetration or foot sliding
        let has_pen = initial.get("ground_penetration").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        let has_slide = initial.get("foot_sliding").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if has_pen || has_slide {
            let rig_ids: Vec<(String, f32)> = self.state.rigs.iter().map(|(id, r)| (id.clone(), r.origin[1])).collect();
            for (rid, oy) in rig_ids {
                let cmd = format!("foot_lock {} y={:.3} pin=1", rid, oy);
                if self.exec(&cmd).errors.is_empty() {
                    applied_fixes.push(cmd);
                }
            }
        }

        // 3. Auto-close loop seam pops if timeline is looping
        let has_seam = initial.get("loop_seam_pops").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if has_seam && self.state.timeline.looping {
            if let Some(clip) = self.state.clips.get(&cname).cloned() {
                let fixed = crate::anim::ops::loop_fix_clip(&clip, 0.16);
                self.state.clips.insert(cname.clone(), fixed);
                applied_fixes.push(format!("anim_edit loop_fix {} blend=0.16", cname));
            }
        }

        let mut report = self.audit_animation(samples);
        if let Some(obj) = report.as_object_mut() {
            obj.insert("applied_fixes".into(), json!(applied_fixes));
        }
        report
    }
}
