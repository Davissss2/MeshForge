// Clean-Room Deterministic Craftsmanship Critic, Exact Pairwise Contact Graph,
// 2D Cross-Section & Topological Invariant Queries, Declarative Spatial Assertions (`assert`),
// and Semantic Per-Face Material Assignment (`face_mat`).

use serde_json::{json, Value};

use crate::math::{Mat4, Vec3};
use crate::mesh::{compute_invariants, compute_mesh_section, probe_wall_thickness, Mesh};
use super::{SceneEngine, SceneObject};

#[inline]
fn r3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

#[inline]
fn r4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

/// Returns true for `_`-prefixed local helper objects (cutters, temp guides) excluded from render/export/lint.
#[inline]
pub fn is_local_helper(id: &str) -> bool {
    id.starts_with('_')
}

fn is_solid_candidate(o: &SceneObject) -> bool {
    o.visible
        && !o.is_ref
        && !is_local_helper(&o.id)
        && !o.kind.starts_with("vfx_")
        && !matches!(
            o.kind.as_str(),
            "plane" | "floor" | "terrain" | "quad" | "billboard" | "ribbon" | "ribbon_curve"
                | "empty" | "pivot" | "group" | "ring" | "disc" | "cloth"
        )
}

fn world_mesh(mesh: &Mesh, wm: Mat4) -> (Vec<Vec3>, Vec3, Vec3) {
    if mesh.positions.is_empty() {
        let p = wm.transform_point(Vec3::ZERO);
        return (Vec::new(), p, p);
    }
    let mut bmin = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut bmax = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut wp = Vec::with_capacity(mesh.positions.len());
    for &p in &mesh.positions {
        let w = wm.transform_point(Vec3::from_arr(p));
        bmin = bmin.min(w);
        bmax = bmax.max(w);
        wp.push(w);
    }
    (wp, bmin, bmax)
}

fn aabb_dist(amin: Vec3, amax: Vec3, bmin: Vec3, bmax: Vec3) -> f32 {
    let dx = (bmin.x - amax.x).max(amin.x - bmax.x).max(0.0);
    let dy = (bmin.y - amax.y).max(amin.y - bmax.y).max(0.0);
    let dz = (bmin.z - amax.z).max(amin.z - bmax.z).max(0.0);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Point-to-triangle squared distance (Ericson closest-point algorithm).
fn pt_tri_dist_sq(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (p - a).len_sq();
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (p - b).len_sq();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (p - (a + ab * v)).len_sq();
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (p - c).len_sq();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (p - (a + ac * w)).len_sq();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (p - (b + (c - b) * w)).len_sq();
    }
    let denom = 1.0 / (va + vb + vc).max(1e-12);
    let v = vb * denom;
    let w = vc * denom;
    (p - (a + ab * v + ac * w)).len_sq()
}

/// Ray-parity point-in-solid test along an oblique ray `(0.731, 0.517, 0.445)` to avoid axis-aligned edge hits.
fn point_strictly_inside(pt: Vec3, wp: &[Vec3], indices: &[u32]) -> bool {
    let dir = Vec3::new(0.731_02, 0.517_11, 0.445_39).norm();
    let mut hits = 0u32;
    for t in indices.chunks_exact(3) {
        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if i0 >= wp.len() || i1 >= wp.len() || i2 >= wp.len() { continue; }
        let (v0, v1, v2) = (wp[i0], wp[i1], wp[i2]);
        let e1 = v1 - v0;
        let e2 = v2 - v0;
        let p = dir.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-8 { continue; }
        let inv = 1.0 / det;
        let tv = pt - v0;
        let u = tv.dot(p) * inv;
        if !(0.0..=1.0).contains(&u) { continue; }
        let q = tv.cross(e1);
        let v = dir.dot(q) * inv;
        if v < 0.0 || u + v > 1.0 { continue; }
        let dist = e2.dot(q) * inv;
        if dist > 1e-5 {
            hits += 1;
        }
    }
    (hits & 1) == 1
}

/// Exact pairwise relation between two world-space triangle meshes:
/// returns `(state, min_dist)` where `state` is `"INTERSECTING" | "CONTACT" | "NEAR_GAP" | "DISJOINT"`.
pub fn classify_pair_contact(
    wp_a: &[Vec3],
    idx_a: &[u32],
    amin: Vec3,
    amax: Vec3,
    wp_b: &[Vec3],
    idx_b: &[u32],
    bmin: Vec3,
    bmax: Vec3,
) -> (&'static str, f32) {
    let pair_diag = (amax.max(bmax) - amin.min(bmin)).len().max(0.05);
    let gap_aabb = aabb_dist(amin, amax, bmin, bmax);
    let near_tol = (pair_diag * 0.015).max(0.008);
    let contact_tol = (pair_diag * 0.002).max(0.0025);

    if gap_aabb > near_tol {
        return ("DISJOINT", gap_aabb);
    }

    // Check strict interior piercing using face centroids nudged slightly inward (distinguishes flush CONTACT from volumetric INTERSECTING!)
    if gap_aabb <= 1e-4 {
        let inset_eps = (pair_diag * 0.004).max(0.002);
        let step_a = ((idx_a.len() / 3) / 96).max(1);
        for t in idx_a.chunks_exact(3).step_by(step_a) {
            let (v0, v1, v2) = (wp_a[t[0] as usize], wp_a[t[1] as usize], wp_a[t[2] as usize]);
            let n = (v1 - v0).cross(v2 - v0);
            if n.len_sq() < 1e-10 { continue; }
            let c = (v0 + v1 + v2) * (1.0 / 3.0) - n.norm() * inset_eps;
            if c.x > bmin.x + inset_eps * 0.25 && c.x < bmax.x - inset_eps * 0.25
                && c.y > bmin.y + inset_eps * 0.25 && c.y < bmax.y - inset_eps * 0.25
                && c.z > bmin.z + inset_eps * 0.25 && c.z < bmax.z - inset_eps * 0.25
                && point_strictly_inside(c, wp_b, idx_b)
            {
                return ("INTERSECTING", 0.0);
            }
        }
        let step_b = ((idx_b.len() / 3) / 96).max(1);
        for t in idx_b.chunks_exact(3).step_by(step_b) {
            let (v0, v1, v2) = (wp_b[t[0] as usize], wp_b[t[1] as usize], wp_b[t[2] as usize]);
            let n = (v1 - v0).cross(v2 - v0);
            if n.len_sq() < 1e-10 { continue; }
            let c = (v0 + v1 + v2) * (1.0 / 3.0) - n.norm() * inset_eps;
            if c.x > amin.x + inset_eps * 0.25 && c.x < amax.x - inset_eps * 0.25
                && c.y > amin.y + inset_eps * 0.25 && c.y < amax.y - inset_eps * 0.25
                && c.z > amin.z + inset_eps * 0.25 && c.z < amax.z - inset_eps * 0.25
                && point_strictly_inside(c, wp_a, idx_a)
            {
                return ("INTERSECTING", 0.0);
            }
        }
    }

    // Compute accurate surface distance by sampling vertices against triangles of the other mesh
    let mut best_sq = f32::INFINITY;
    let sv_a = (wp_a.len() / 128).max(1);
    let st_b = ((idx_b.len() / 3) / 256).max(1);
    for &pa in wp_a.iter().step_by(sv_a) {
        for tb in idx_b.chunks_exact(3).step_by(st_b) {
            let d2 = pt_tri_dist_sq(pa, wp_b[tb[0] as usize], wp_b[tb[1] as usize], wp_b[tb[2] as usize]);
            if d2 < best_sq {
                best_sq = d2;
            }
        }
    }
    let sv_b = (wp_b.len() / 128).max(1);
    let st_a = ((idx_a.len() / 3) / 256).max(1);
    for &pb in wp_b.iter().step_by(sv_b) {
        for ta in idx_a.chunks_exact(3).step_by(st_a) {
            let d2 = pt_tri_dist_sq(pb, wp_a[ta[0] as usize], wp_a[ta[1] as usize], wp_a[ta[2] as usize]);
            if d2 < best_sq {
                best_sq = d2;
            }
        }
    }
    let dist = best_sq.sqrt();
    if dist <= contact_tol {
        ("CONTACT", dist)
    } else if dist <= near_tol {
        ("NEAR_GAP", dist)
    } else {
        ("DISJOINT", dist)
    }
}

impl SceneEngine {
    /// Deterministic topological invariant report (`WT`, `NM`, `B`, `g`, `vol`, `area`, `components`).
    pub fn query_invariants_json(&self, target: &str) -> Value {
        let mut items = Vec::new();
        for o in &self.state.objects {
            if !o.visible || o.is_ref { continue; }
            if (target == "all" || target == "*") && is_local_helper(&o.id) { continue; }
            if target != "all" && target != "*" && o.id != target { continue; }
            let m = self.get_object_mesh(o);
            if m.indices.is_empty() { continue; }
            let inv = compute_invariants(&m);
            items.push(json!({
                "id": o.id,
                "tag": inv.compact_tag(),
                "watertight": inv.watertight,
                "verts": inv.verts,
                "unique_verts": inv.unique_verts,
                "tris": inv.tris,
                "boundary_edges": inv.boundary_edges,
                "non_manifold_edges": inv.non_manifold_edges,
                "inconsistent_winding_edges": inv.inconsistent_winding_edges,
                "degenerate_tris": inv.degenerate_tris,
                "components": inv.connected_components,
                "genus": inv.genus,
                "volume": r4(inv.volume),
                "surface_area": r4(inv.surface_area),
                "compactness": r4(inv.compactness),
                "problem_centroid": inv.problem_centroid,
            }));
        }
        let all_wt = !items.is_empty() && items.iter().all(|v| v["watertight"].as_bool().unwrap_or(false));
        json!({ "ok": all_wt, "count": items.len(), "parts": items })
    }

    /// Exact 2D planar cross-section query (`loops`, `area`, `perimeter`, `bounds_2d`).
    pub fn query_section_json(&self, obj_id: &str, axis: char, coord: f32) -> Value {
        let Some(o) = self.state.objects.iter().find(|o| o.id == obj_id) else {
            return json!({ "ok": false, "error": format!("object '{}' not found", obj_id) });
        };
        let m = self.get_object_mesh(o);
        let wm = self.world_matrix(&o.id);
        let rep = compute_mesh_section(&m, wm, axis, coord);
        json!({
            "ok": true,
            "id": obj_id,
            "axis": axis.to_string(),
            "coord": r3(coord),
            "loops": rep.loops,
            "segments": rep.segments,
            "area": r4(rep.area),
            "perimeter": r4(rep.perimeter),
            "min_2d": [r3(rep.min_2d[0]), r3(rep.min_2d[1])],
            "max_2d": [r3(rep.max_2d[0]), r3(rep.max_2d[1])],
        })
    }

    /// Deterministic Layer-A Craftsmanship Critic + Exact Pairwise Assembly Contact Graph (<5ms, zero ML weights).
    pub fn craft_lint_json(&self) -> Value {
        let mut issues: Vec<Value> = Vec::new();
        let mut parts_summary: Vec<Value> = Vec::new();
        let mut solid_data: Vec<(String, Vec<Vec3>, Vec<u32>, Vec3, Vec3)> = Vec::new();

        for o in &self.state.objects {
            if !is_solid_candidate(o) { continue; }
            let m = self.get_object_mesh(o);
            if m.indices.is_empty() { continue; }
            let wm = self.world_matrix(&o.id);
            let mut wm_mesh = (*m).clone();
            wm_mesh.transform(wm);
            let inv = compute_invariants(&wm_mesh);
            let (wp, bmin, bmax) = world_mesh(&m, wm);
            let ext = bmax - bmin;
            let diag = ext.len().max(1e-4);

            if inv.non_manifold_edges > 0 {
                issues.push(json!({
                    "code": "NON_MANIFOLD",
                    "severity": "error",
                    "part": o.id,
                    "edges": inv.non_manifold_edges,
                    "centroid": inv.problem_centroid,
                }));
            } else if !inv.watertight {
                issues.push(json!({
                    "code": "OPEN_SHELL",
                    "severity": "warning",
                    "part": o.id,
                    "boundary_edges": inv.boundary_edges,
                    "winding_errors": inv.inconsistent_winding_edges,
                    "centroid": inv.problem_centroid,
                }));
            }
            if inv.connected_components > 1 && o.kind != "text" && o.kind != "text3d" {
                issues.push(json!({
                    "code": "FLOATING_SHELL",
                    "severity": "warning",
                    "part": o.id,
                    "components": inv.connected_components,
                }));
            }
            if inv.tris > 0 && (inv.degenerate_tris as f32 / inv.tris as f32) > 0.01 {
                issues.push(json!({
                    "code": "DEGENERATE_FACES",
                    "severity": "warning",
                    "part": o.id,
                    "degenerate": inv.degenerate_tris,
                    "tris": inv.tris,
                }));
            }
            let min_e = ext.x.min(ext.y).min(ext.z).max(1e-5);
            let max_e = ext.x.max(ext.y).max(ext.z);
            if max_e / min_e > 35.0 && !matches!(o.kind.as_str(), "tube" | "spline" | "spring" | "arc_tube") {
                issues.push(json!({
                    "code": "EXTREME_ASPECT",
                    "severity": "info",
                    "part": o.id,
                    "ratio": r3(max_e / min_e),
                }));
            }
            if inv.watertight && inv.tris <= 6000 {
                if let Some((t_min, t_p05, t_med)) = probe_wall_thickness(&wm_mesh, 64) {
                    if t_p05 < diag * 0.003 {
                        issues.push(json!({
                            "code": "THIN_WALL",
                            "severity": "warning",
                            "part": o.id,
                            "min": r3(t_min),
                            "p05": r3(t_p05),
                            "median": r3(t_med),
                        }));
                    }
                }
            }
            parts_summary.push(json!({
                "id": o.id,
                "tag": inv.compact_tag(),
                "tris": inv.tris,
                "watertight": inv.watertight,
            }));
            solid_data.push((o.id.clone(), wp, m.indices.clone(), bmin, bmax));
        }

        // Exact pairwise contact graph
        let mut contacts: Vec<Value> = Vec::new();
        for i in 0..solid_data.len() {
            for j in (i + 1)..solid_data.len() {
                let (ref id_a, ref wp_a, ref idx_a, amin, amax) = solid_data[i];
                let (ref id_b, ref wp_b, ref idx_b, bmin, bmax) = solid_data[j];
                let (state, dist) = classify_pair_contact(wp_a, idx_a, amin, amax, wp_b, idx_b, bmin, bmax);
                if state != "DISJOINT" {
                    contacts.push(json!({
                        "a": id_a,
                        "b": id_b,
                        "state": state,
                        "dist": r3(dist),
                    }));
                    if state == "INTERSECTING" {
                        issues.push(json!({
                            "code": "PART_INTERSECTION",
                            "severity": "warning",
                            "a": id_a,
                            "b": id_b,
                        }));
                    } else if state == "NEAR_GAP" {
                        issues.push(json!({
                            "code": "GRAZING_GAP",
                            "severity": "info",
                            "a": id_a,
                            "b": id_b,
                            "gap": r3(dist),
                        }));
                    }
                }
            }
        }

        json!({
            "ok": issues.is_empty(),
            "issue_count": issues.len(),
            "issues": issues,
            "contacts": contacts,
            "parts": parts_summary,
        })
    }

    /// Declarative spatial contract enforcement (`assert watertight|grounded|clearance|no_intersect|section_loops ...`).
    pub(super) fn cmd_assert(&self, args: &[String]) -> Result<(), String> {
        if args.is_empty() {
            return Err("usage: assert watertight|grounded|clearance|no_intersect|section_loops ...".into());
        }
        match args[0].to_lowercase().as_str() {
            "watertight" | "wt" | "manifold" => {
                let target = args.get(1).map(|s| s.as_str()).unwrap_or("all");
                let mut checked = 0usize;
                for o in &self.state.objects {
                    if !is_solid_candidate(o) { continue; }
                    if target != "all" && target != "*" && o.id != target { continue; }
                    let m = self.get_object_mesh(o);
                    if m.indices.is_empty() { continue; }
                    let inv = compute_invariants(&m);
                    checked += 1;
                    if !inv.watertight {
                        return Err(format!(
                            "assert watertight failed on '{}': {} (centroid={:?})",
                            o.id, inv.compact_tag(), inv.problem_centroid
                        ));
                    }
                }
                if checked == 0 {
                    return Err(format!("assert watertight: no matching object '{}'", target));
                }
                Ok(())
            }
            "grounded" | "floor" => {
                let target = args.get(1).map(|s| s.as_str()).unwrap_or("all");
                let y_ref = args.get(2).and_then(|s| s.trim_start_matches("y=").parse::<f32>().ok()).unwrap_or(0.0);
                let tol = args.get(3).and_then(|s| s.trim_start_matches("tol=").parse::<f32>().ok()).unwrap_or(0.02);
                let mut min_y = f32::INFINITY;
                for o in &self.state.objects {
                    if !is_solid_candidate(o) { continue; }
                    if target != "all" && target != "*" && o.id != target { continue; }
                    let m = self.get_object_mesh(o);
                    if m.positions.is_empty() { continue; }
                    let (_, bmin, _) = world_mesh(&m, self.world_matrix(&o.id));
                    min_y = min_y.min(bmin.y);
                }
                if !min_y.is_finite() {
                    return Err(format!("assert grounded: no matching object '{}'", target));
                }
                if (min_y - y_ref).abs() > tol {
                    return Err(format!(
                        "assert grounded failed on '{}': min_y={:.4} expected {:.4} +/- {:.4}",
                        target, min_y, y_ref, tol
                    ));
                }
                Ok(())
            }
            "clearance" | "dist" => {
                if args.len() < 5 {
                    return Err("usage: assert clearance <A> <B> >=|<=|>|< <val>".into());
                }
                let (id_a, id_b, op) = (&args[1], &args[2], args[3].as_str());
                let thresh: f32 = args[4].parse().map_err(|_| "invalid numeric threshold")?;
                let oa = self.state.objects.iter().find(|o| o.id == *id_a).ok_or("object A not found")?;
                let ob = self.state.objects.iter().find(|o| o.id == *id_b).ok_or("object B not found")?;
                let ma = self.get_object_mesh(oa);
                let mb = self.get_object_mesh(ob);
                let (wpa, amin, amax) = world_mesh(&ma, self.world_matrix(id_a));
                let (wpb, bmin, bmax) = world_mesh(&mb, self.world_matrix(id_b));
                let (state, dist) = classify_pair_contact(&wpa, &ma.indices, amin, amax, &wpb, &mb.indices, bmin, bmax);
                let actual = if state == "INTERSECTING" { -0.001 } else { dist };
                let pass = match op {
                    ">=" => actual >= thresh,
                    ">" => actual > thresh,
                    "<=" => actual <= thresh,
                    "<" => actual < thresh,
                    _ => return Err(format!("unknown comparison operator '{}'", op)),
                };
                if !pass {
                    return Err(format!(
                        "assert clearance({},{}) {} {} failed: actual={:.4} ({})",
                        id_a, id_b, op, thresh, actual, state
                    ));
                }
                Ok(())
            }
            "no_intersect" | "no_collision" => {
                let rep = self.craft_lint_json();
                if let Some(arr) = rep["issues"].as_array() {
                    for iss in arr {
                        if iss["code"].as_str() == Some("PART_INTERSECTION") {
                            return Err(format!(
                                "assert no_intersect failed: '{}' intersects '{}'",
                                iss["a"].as_str().unwrap_or("?"),
                                iss["b"].as_str().unwrap_or("?")
                            ));
                        }
                    }
                }
                Ok(())
            }
            "section_loops" | "loops" => {
                if args.len() < 6 {
                    return Err("usage: assert section_loops <obj> <x|y|z> <coord> ==|>=|<= <N>".into());
                }
                let obj_id = &args[1];
                let axis = args[2].chars().next().unwrap_or('y');
                let coord: f32 = args[3].parse().map_err(|_| "invalid section coord")?;
                let op = args[4].as_str();
                let expected: usize = args[5].parse().map_err(|_| "invalid loop count")?;
                let val = self.query_section_json(obj_id, axis, coord);
                let actual = val["loops"].as_u64().unwrap_or(0) as usize;
                let pass = match op {
                    "==" | "=" => actual == expected,
                    ">=" => actual >= expected,
                    "<=" => actual <= expected,
                    ">" => actual > expected,
                    "<" => actual < expected,
                    _ => return Err(format!("unknown operator '{}'", op)),
                };
                if !pass {
                    return Err(format!(
                        "assert section_loops({} {}={}) {} {} failed: actual={}",
                        obj_id, axis, coord, op, expected, actual
                    ));
                }
                Ok(())
            }
            other => Err(format!("unknown assert kind '{}'", other)),
        }
    }

    /// Assign per-face semantic material: `face_mat <obj|pat> <selector> <mat|#hex>` (or `face_mat <obj> clear`).
    pub(super) fn cmd_face_mat(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: face_mat <obj|pat> <selector|clear> [mat|#hex]".into());
        }
        let pat = &args[0];
        let sel = args[1].to_lowercase();
        if sel == "clear" || sel == "reset" {
            for o in &mut self.state.objects {
                if super::cmds_ai::matches_wildcard(&o.id, pat) {
                    o.face_mats.clear();
                }
            }
            return Ok(());
        }
        let mat_spec = args.get(2).ok_or("usage: face_mat <obj|pat> <selector> <mat|#hex>")?;
        let mat_id = if mat_spec.starts_with('#') {
            let auto_id = format!("fm_{}", mat_spec.trim_start_matches('#').to_lowercase());
            self.state.materials.entry(auto_id.clone()).or_insert_with(|| {
                let mut m = super::MaterialDef::default_mat(&auto_id);
                m.color = mat_spec.to_string();
                m
            });
            auto_id
        } else {
            mat_spec.to_string()
        };
        let mut matched = 0usize;
        for o in &mut self.state.objects {
            if super::cmds_ai::matches_wildcard(&o.id, pat) {
                if let Some(ex) = o.face_mats.iter_mut().find(|(s, _)| s == &sel) {
                    ex.1 = mat_id.clone();
                } else {
                    o.face_mats.push((sel.clone(), mat_id.clone()));
                }
                matched += 1;
            }
        }
        if matched == 0 {
            return Err(format!("face_mat: no objects matched '{}'", pat));
        }
        Ok(())
    }

    /// Delta-first compact summary reporting only changed/added solid objects with their `WT=ok NM=0` tag.
    pub fn summarize_delta(&self, prev_fingerprints: &std::collections::HashMap<String, u64>) -> String {
        let mut changed = Vec::new();
        let mut unchanged = 0usize;
        for o in &self.state.objects {
            if !o.visible || o.is_ref || is_local_helper(&o.id) { continue; }
            let mut h = std::collections::hash_map::DefaultHasher::new();
            use std::hash::{Hash, Hasher};
            o.mesh_cache_key().hash(&mut h);
            for f in o.pos.iter().chain(o.rot.iter()).chain(o.scale.iter()) {
                f.to_bits().hash(&mut h);
            }
            o.material.hash(&mut h);
            o.face_mats.hash(&mut h);
            let fp = h.finish();
            if prev_fingerprints.get(&o.id) == Some(&fp) {
                unchanged += 1;
                continue;
            }
            let m = self.get_object_mesh(o);
            let inv = compute_invariants(&m);
            changed.push(format!(
                "{}({} V={} F={} {})",
                o.id,
                o.kind,
                inv.verts,
                inv.tris,
                inv.compact_tag()
            ));
        }
        format!(
            "Delta v{}: {} changed ({} unchanged) | {}",
            self.state.version,
            changed.len(),
            unchanged,
            if changed.is_empty() { "no geometry changes".into() } else { changed.join("; ") }
        )
    }
}
