// Proactive Numeric Pre-Render Auditors:
// - `query overlaps [pat]`: exact AABB + 15-axis SAT OBB volumetric collision detector
// - `query grounded [pat] [floor=0] [eps=0.05]`: floating & sunk mesh detector
// - `audit_loft_objects`: detects abrupt ring scale jumps, Z-reversals, winding flips & inverted normals
// - `audit_curve_specs`: detects `< 2` valid 3D points on sweep/spline/ribbon_curve/tube/hair_lock

use serde_json::{json, Value};

use crate::math::{Mat4, Vec3};
use crate::mesh::{parse_points_3d_raw, signed_volume, Mesh};
use super::cmds_ai::matches_wildcard;
use super::{SceneEngine, SceneObject};

#[inline]
fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

#[inline]
fn arr3(v: Vec3) -> [f32; 3] {
    [round3(v.x), round3(v.y), round3(v.z)]
}

struct Obb {
    center: Vec3,
    axes: [Vec3; 3],
    half: [f32; 3],
    aabb_min: Vec3,
    aabb_max: Vec3,
}

fn build_obb(mesh: &Mesh, wm: Mat4) -> Option<Obb> {
    if mesh.positions.is_empty() {
        return None;
    }
    let (lmin, lmax) = mesh.bounds();
    let lcenter = (lmin + lmax) * 0.5;
    let lhalf = (lmax - lmin) * 0.5;

    let origin = wm.transform_point(Vec3::ZERO);
    let ax_raw = [
        wm.transform_point(Vec3::new(1.0, 0.0, 0.0)) - origin,
        wm.transform_point(Vec3::new(0.0, 1.0, 0.0)) - origin,
        wm.transform_point(Vec3::new(0.0, 0.0, 1.0)) - origin,
    ];
    let mut axes = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)];
    let mut half = [0.0f32; 3];
    let lh_arr = [lhalf.x, lhalf.y, lhalf.z];
    for k in 0..3 {
        let s = ax_raw[k].len();
        if s > 1e-6 {
            axes[k] = ax_raw[k] / s;
            half[k] = lh_arr[k] * s;
        }
    }
    let center = wm.transform_point(lcenter);
    let mut amin = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut amax = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &p in &mesh.positions {
        let wp = wm.transform_point(Vec3::from_arr(p));
        amin = amin.min(wp);
        amax = amax.max(wp);
    }
    if (amax - amin).len_sq() < 1e-8 {
        return None;
    }
    Some(Obb { center, axes, half, aabb_min: amin, aabb_max: amax })
}

/// 15-axis Separating Axis Theorem OBB intersection test returning `(penetration_depth, separation_vec_for_a)`.
fn sat_obb_overlap(a: &Obb, b: &Obb) -> Option<(f32, Vec3)> {
    // Fast AABB reject first
    if a.aabb_max.x <= b.aabb_min.x + 1e-4
        || b.aabb_max.x <= a.aabb_min.x + 1e-4
        || a.aabb_max.y <= b.aabb_min.y + 1e-4
        || b.aabb_max.y <= a.aabb_min.y + 1e-4
        || a.aabb_max.z <= b.aabb_min.z + 1e-4
        || b.aabb_max.z <= a.aabb_min.z + 1e-4
    {
        return None;
    }
    let t = b.center - a.center;
    let mut min_pen = f32::INFINITY;
    let mut best_axis = Vec3::new(1.0, 0.0, 0.0);

    let mut test_axis = |raw_axis: Vec3| -> bool {
        let lsq = raw_axis.len_sq();
        if lsq < 1e-8 {
            return true;
        }
        let ax = raw_axis / lsq.sqrt();
        let ra = a.half[0] * ax.dot(a.axes[0]).abs()
            + a.half[1] * ax.dot(a.axes[1]).abs()
            + a.half[2] * ax.dot(a.axes[2]).abs();
        let rb = b.half[0] * ax.dot(b.axes[0]).abs()
            + b.half[1] * ax.dot(b.axes[1]).abs()
            + b.half[2] * ax.dot(b.axes[2]).abs();
        let dist = t.dot(ax).abs();
        let pen = ra + rb - dist;
        if pen <= 1e-4 {
            return false;
        }
        if pen < min_pen {
            min_pen = pen;
            best_axis = if t.dot(ax) >= 0.0 { -ax } else { ax };
        }
        true
    };

    for i in 0..3 {
        if !test_axis(a.axes[i]) { return None; }
        if !test_axis(b.axes[i]) { return None; }
    }
    for i in 0..3 {
        for j in 0..3 {
            if !test_axis(a.axes[i].cross(b.axes[j])) {
                return None;
            }
        }
    }
    Some((min_pen, best_axis * min_pen))
}

fn is_ground_like(o: &SceneObject, mn: Vec3, mx: Vec3) -> bool {
    matches!(o.kind.as_str(), "plane" | "floor" | "terrain")
        || (mn.y <= 0.02 && mx.y <= 0.04 && (mx.x - mn.x).max(mx.z - mn.z) > 0.4)
}

fn is_non_solid_or_fx(o: &SceneObject) -> bool {
    o.is_ref
        || !o.visible
        || o.is_local_helper()
        || o.kind.starts_with("vfx_")
        || matches!(
            o.kind.as_str(),
            "empty" | "pivot" | "group" | "quad" | "billboard" | "ribbon" | "ribbon_curve" | "motion_trail" | "disc" | "ring"
        )
}

impl SceneEngine {
    /// `query overlaps [pat] [eps=0.005] [limit=50] [include_children=0]`
    /// Exact AABB + 15-axis SAT OBB intersection detector (eliminates rotated-box false positives).
    pub fn query_overlaps_json(&self, args: &[String], t: f32) -> Result<Value, String> {
        let mut filter = "all";
        let mut min_pen = 0.005f32;
        let mut limit = 50usize;
        let mut include_children = false;
        for tok in args {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "eps" | "min_pen" | "tol" => if let Ok(e) = v.parse::<f32>() { min_pen = e.max(0.0); },
                    "limit" => if let Ok(n) = v.parse::<usize>() { limit = n.clamp(1, 2000); },
                    "include_children" | "children" => include_children = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            } else if !tok.starts_with("--") {
                filter = tok.as_str();
            }
        }

        let built = self.build_all_meshes_at(t);
        let mut entries: Vec<(&SceneObject, Obb)> = Vec::new();
        for (o, m, wm) in &built {
            if is_non_solid_or_fx(o) {
                continue;
            }
            if let Some(obb) = build_obb(m, *wm) {
                if is_ground_like(o, obb.aabb_min, obb.aabb_max) {
                    continue;
                }
                entries.push((o, obb));
            }
        }

        let mut overlaps = Vec::new();
        let mut total = 0usize;
        for i in 0..entries.len() {
            for j in (i + 1)..entries.len() {
                let (oa, obb_a) = &entries[i];
                let (ob, obb_b) = &entries[j];
                if oa.id == ob.id {
                    continue;
                }
                if !include_children
                    && (oa.parent.as_deref() == Some(ob.id.as_str())
                        || ob.parent.as_deref() == Some(oa.id.as_str())
                        || (oa.parent.is_some() && oa.parent == ob.parent))
                {
                    continue;
                }
                if filter != "all" && filter != "*" {
                    let is_wild = filter.contains('*') || filter.contains('?');
                    if is_wild {
                        if !matches_wildcard(&oa.id, filter) || !matches_wildcard(&ob.id, filter) {
                            continue;
                        }
                    } else if oa.id != filter && ob.id != filter {
                        continue;
                    }
                }
                if let Some((pen, sep)) = sat_obb_overlap(obb_a, obb_b) {
                    if pen >= min_pen {
                        total += 1;
                        if overlaps.len() < limit {
                            let ox = (obb_a.aabb_max.x.min(obb_b.aabb_max.x) - obb_a.aabb_min.x.max(obb_b.aabb_min.x)).max(0.0);
                            let oy = (obb_a.aabb_max.y.min(obb_b.aabb_max.y) - obb_a.aabb_min.y.max(obb_b.aabb_min.y)).max(0.0);
                            let oz = (obb_a.aabb_max.z.min(obb_b.aabb_max.z) - obb_a.aabb_min.z.max(obb_b.aabb_min.z)).max(0.0);
                            overlaps.push(json!({
                                "a": oa.id,
                                "b": ob.id,
                                "aabb_overlap": true,
                                "obb_overlap": true,
                                "penetration_depth": round3(pen),
                                "overlap_volume_est": round3(ox * oy * oz),
                                "separation_vec_a": arr3(sep)
                            }));
                        }
                    }
                }
            }
        }

        Ok(json!({
            "time": round3(t),
            "min_pen": round3(min_pen),
            "overlap_count": total,
            "truncated": total > overlaps.len(),
            "overlaps": overlaps
        }))
    }

    /// `query grounded [pat] [floor=0] [eps=0.05]`
    /// Reports floating meshes with no floor, parent, rig, or supporting-mesh contact, plus sunk meshes.
    pub fn query_grounded_json(&self, args: &[String], t: f32) -> Result<Value, String> {
        let mut filter = "all";
        let mut floor_y = 0.0f32;
        let mut eps = 0.05f32;
        for tok in args {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "floor" | "y" => if let Ok(y) = v.parse::<f32>() { floor_y = y; },
                    "eps" | "tol" => if let Ok(e) = v.parse::<f32>() { eps = e.max(0.001); },
                    _ => {}
                }
            } else if !tok.starts_with("--") {
                filter = tok.as_str();
            }
        }

        let built = self.build_all_meshes_at(t);
        let mut boxes: Vec<(&SceneObject, Vec3, Vec3, bool)> = Vec::new();
        for (o, m, wm) in &built {
            if is_non_solid_or_fx(o) || m.positions.is_empty() {
                continue;
            }
            let mut mn = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
            let mut mx = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
            for &p in &m.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                mn = mn.min(wp);
                mx = mx.max(wp);
            }
            if (mx - mn).len_sq() < 1e-8 {
                continue;
            }
            let is_g = is_ground_like(o, mn, mx);
            boxes.push((o, mn, mx, is_g));
        }

        let mut grounded_count = 0usize;
        let mut floating = Vec::new();
        let mut sunk = Vec::new();

        for (i, &(o, mn, mx, is_g)) in boxes.iter().enumerate() {
            if is_g {
                continue;
            }
            if filter != "all" && filter != "*" && !matches_wildcard(&o.id, filter) {
                continue;
            }
            // Parented or rig-attached objects are supported by their parent/skeleton
            if o.parent.is_some() || o.rig_attach.is_some() {
                grounded_count += 1;
                continue;
            }
            if mn.y < floor_y - eps.max(0.02) {
                sunk.push(json!({
                    "id": o.id,
                    "min_y": round3(mn.y),
                    "sink_depth": round3(floor_y - mn.y)
                }));
                continue;
            }
            if (mn.y - floor_y).abs() <= eps {
                grounded_count += 1;
                continue;
            }
            // Check if supported by another object beneath it in XZ
            let mut best_gap = (mn.y - floor_y).max(0.0);
            let mut best_sup = "floor";
            let mut supported = false;
            for (j, &(ob, bmn, bmx, _)) in boxes.iter().enumerate() {
                if i == j || ob.id == o.id {
                    continue;
                }
                let xz_overlap = mx.x >= bmn.x - eps && mn.x <= bmx.x + eps
                    && mx.z >= bmn.z - eps && mn.z <= bmx.z + eps;
                if !xz_overlap {
                    continue;
                }
                if mn.y >= bmn.y - eps && mn.y <= bmx.y + eps {
                    supported = true;
                    break;
                }
                if bmx.y < mn.y {
                    let g = mn.y - bmx.y;
                    if g < best_gap {
                        best_gap = g;
                        best_sup = ob.id.as_str();
                    }
                }
            }
            if supported {
                grounded_count += 1;
            } else {
                floating.push(json!({
                    "id": o.id,
                    "min_y": round3(mn.y),
                    "gap_y": round3(best_gap),
                    "nearest_support": best_sup
                }));
            }
        }

        Ok(json!({
            "time": round3(t),
            "floor_y": round3(floor_y),
            "eps": round3(eps),
            "grounded_count": grounded_count,
            "floating_count": floating.len(),
            "sunk_count": sunk.len(),
            "ok": floating.is_empty() && sunk.is_empty(),
            "floating": floating,
            "sunk": sunk
        }))
    }

    /// Audit curve primitives (`sweep`, `spline`, `ribbon_curve`, `tube`, `hair_lock`) for `< 2` valid 3D points.
    pub(super) fn audit_curve_objects(&self) -> Vec<String> {
        let mut errs = Vec::new();
        for o in &self.state.objects {
            if o.is_ref {
                continue;
            }
            let kl = o.kind.to_ascii_lowercase();
            let is_curve = matches!(
                kl.as_str(),
                "sweep" | "profile_sweep" | "spline" | "taper_tube" | "ribbon_curve" | "tube" | "hair_lock" | "hair" | "hair_strand"
            );
            if !is_curve {
                continue;
            }
            let first_pos = o.params.iter().find(|p| !p.contains('='));
            if let Some(spec) = first_pos {
                let looks_like_pts = spec.contains(',') || spec.contains('|') || spec.contains(';');
                if looks_like_pts {
                    let pts = parse_points_3d_raw(spec);
                    if pts.len() < 2 {
                        errs.push(format!(
                            "curve '{}' ({}) has only {} valid 3D point(s) in '{}' — at least 2 points separated by '|' or ';' are required",
                            o.id, o.kind, pts.len(), spec
                        ));
                    }
                }
            } else if matches!(kl.as_str(), "sweep" | "profile_sweep" | "spline" | "taper_tube" | "tube") {
                errs.push(format!("curve '{}' ({}) is missing curve control points", o.id, o.kind));
            }
        }
        errs
    }

    /// Audit `loft` objects for abrupt ring jumps, Z-reversals, ring winding flips, and inverted normals.
    pub(super) fn audit_loft_objects(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for o in &self.state.objects {
            if o.is_ref || !o.kind.eq_ignore_ascii_case("loft") {
                continue;
            }
            let spec = o.params.first().map(|s| s.as_str()).unwrap_or("");
            let mut ring_stats: Vec<(f32, f32, f32, [f32; 2])> = Vec::new(); // (z, perim, signed_area, centroid)
            for sec in spec.split('|').filter(|s| !s.trim().is_empty()) {
                let Some((z_str, pts_str)) = sec.trim().split_once(':') else { continue };
                let z = z_str.trim().parse::<f32>().unwrap_or(0.0);
                let mut pts: Vec<[f32; 2]> = Vec::new();
                for pair in pts_str.split(';').filter(|p| !p.trim().is_empty()) {
                    let body = pair.trim().trim_end_matches('!');
                    let mut it = body.split(',');
                    if let (Some(x), Some(y)) = (
                        it.next().and_then(|v| v.trim().parse::<f32>().ok()),
                        it.next().and_then(|v| v.trim().parse::<f32>().ok()),
                    ) {
                        pts.push([x, y]);
                    }
                }
                if pts.len() >= 3 {
                    let n = pts.len();
                    let mut perim = 0.0f32;
                    let mut area2 = 0.0f32;
                    let mut cx = 0.0f32;
                    let mut cy = 0.0f32;
                    for i in 0..n {
                        let a = pts[i];
                        let b = pts[(i + 1) % n];
                        perim += (b[0] - a[0]).hypot(b[1] - a[1]);
                        area2 += a[0] * b[1] - b[0] * a[1];
                        cx += a[0];
                        cy += a[1];
                    }
                    ring_stats.push((z, perim, area2 * 0.5, [cx / n as f32, cy / n as f32]));
                }
            }
            if ring_stats.len() < 2 {
                issues.push(format!("loft '{}' has fewer than 2 valid cross-section rings", o.id));
                continue;
            }
            let mut prev_dz_sign = 0.0f32;
            for i in 0..(ring_stats.len() - 1) {
                let (z0, p0, a0, c0) = ring_stats[i];
                let (z1, p1, a1, c1) = ring_stats[i + 1];
                let dz = z1 - z0;
                if dz.abs() > 1e-4 {
                    let sgn = dz.signum();
                    if prev_dz_sign != 0.0 && sgn * prev_dz_sign < 0.0 {
                        issues.push(format!(
                            "loft '{}' reverses Z direction at ring {} -> {} (z={:.3} -> {:.3}, self-folding normals)",
                            o.id, i, i + 1, z0, z1
                        ));
                    }
                    prev_dz_sign = sgn;
                }
                if a0.abs() > 1e-6 && a1.abs() > 1e-6 && a0 * a1 < 0.0 {
                    issues.push(format!(
                        "loft '{}' flips ring winding (CW/CCW) between ring {} and {} -> inverted/twisted normals",
                        o.id, i, i + 1
                    ));
                }
                let pmin = p0.min(p1);
                let pmax = p0.max(p1);
                if pmin > 0.02 && pmax / pmin > 4.0 {
                    issues.push(format!(
                        "loft '{}' has abrupt ring scale jump ({:.1}x) between ring {} and {}",
                        o.id, pmax / pmin, i, i + 1
                    ));
                }
                let shift = (c1[0] - c0[0]).hypot(c1[1] - c0[1]);
                let rad_est = (pmax / std::f32::consts::TAU).max(0.05);
                if shift > rad_est * 3.5 && dz.abs() < rad_est * 0.5 {
                    issues.push(format!(
                        "loft '{}' has abrupt lateral ring shift ({:.3}m over dz={:.3}m) between ring {} and {}",
                        o.id, shift, dz.abs(), i, i + 1
                    ));
                }
            }
            // Check built mesh for inverted normals / negative signed volume
            let mesh = self.get_object_mesh(o);
            if mesh.indices.len() >= 12 {
                let sv = signed_volume(&mesh);
                if sv < -1e-5 {
                    issues.push(format!("loft '{}' has inverted winding (signed_volume={:.4})", o.id, sv));
                }
                let mut inv_tris = 0usize;
                let mut total_tris = 0usize;
                for tri in mesh.indices.chunks_exact(3) {
                    let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
                        continue;
                    }
                    let v0 = Vec3::from_arr(mesh.positions[i0]);
                    let v1 = Vec3::from_arr(mesh.positions[i1]);
                    let v2 = Vec3::from_arr(mesh.positions[i2]);
                    let fnrm = (v1 - v0).cross(v2 - v0);
                    if fnrm.len_sq() < 1e-12 {
                        continue;
                    }
                    let fnrm = fnrm.norm();
                    let vn_avg = (Vec3::from_arr(mesh.normals[i0])
                        + Vec3::from_arr(mesh.normals[i1])
                        + Vec3::from_arr(mesh.normals[i2]))
                    .norm();
                    total_tris += 1;
                    if fnrm.dot(vn_avg) < -0.15 {
                        inv_tris += 1;
                    }
                }
                if total_tris > 0 && inv_tris * 10 > total_tris {
                    issues.push(format!(
                        "loft '{}' has {}/{} triangles with inverted vertex normals",
                        o.id, inv_tris, total_tris
                    ));
                }
            }
        }
        issues
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;
    use crate::mesh::{is_mostly_closed, signed_volume};
    use crate::scene::dsl_macro::eval_math_str;

    #[test]
    fn test_block_a_macro_mixed_args_and_lint_mismatch() {
        let mut eng = SceneEngine::empty();
        let dsl = r#"
            mat gold #ffd700 r=0.2 m=0.9
            macro sword id x y z rx ry rz sc mat {
                box $id 0.1,1.0,0.05 @$x,$y,$z r=$rx,$ry,$rz s=$sc m=$mat
            }
            sword s1 1,2,3 15,30,45 1.5 gold
            sword(s2, -1, 2, 3, 10, 20, 30, 2.0, mat=gold)
        "#;
        let rep = eng.exec(dsl);
        assert!(rep.ok, "errors: {:?}", rep.errors);
        let s1 = eng.state.objects.iter().find(|o| o.id == "s1").unwrap();
        assert_eq!(s1.pos, [1.0, 2.0, 3.0]);
        assert_eq!(s1.rot, [15.0, 30.0, 45.0]);
        assert_eq!(s1.scale, [1.5, 1.5, 1.5]);
        assert_eq!(s1.material, "gold");

        let s2 = eng.state.objects.iter().find(|o| o.id == "s2").unwrap();
        assert_eq!(s2.pos, [-1.0, 2.0, 3.0]);
        assert_eq!(s2.rot, [10.0, 20.0, 30.0]);
        assert_eq!(s2.material, "gold");

        // Mismatch arg count must emit warning in lint (and fail --strict!)
        let bad = r#"
            macro pair a b c { box $a $b,$c,1 }
            pair only_two 1
        "#;
        let lint = eng.lint_dsl_json(bad);
        let warns = lint["warnings"].as_array().unwrap();
        assert!(warns.iter().any(|w| w.as_str().unwrap_or("").contains("expects 3 arg")), "warnings: {:?}", warns);
        let strict = eng.lint_dsl_json(&format!("{}\n--strict", bad));
        assert_eq!(strict["ok"], json!(false));
    }

    #[test]
    fn test_block_a_curve_delimiters_and_lint_error() {
        let mut eng = SceneEngine::empty();
        let ok_dsl = r#"
            sweep sw1 "0,0,0;0,1,0;0,2,0.4" profile=rect w=0.2 h=0.1
            spline sp1 "0,0,0,0.1;0,1,0,0.08;0,2,0,0.03"
            ribbon_curve rc1 "0,0,0|0,1,0.5|0,2,0" w=0.2
            tube tb1 "0,0,0|1,0,0|2,1,0" 0.08
            hair_lock hl1 "0,0,0|0,-0.2,0.1|0,-0.5,0.05"
        "#;
        let rep = eng.exec(ok_dsl);
        assert!(rep.ok, "errors: {:?}", rep.errors);
        for id in ["sw1", "sp1", "rc1", "tb1", "hl1"] {
            let o = eng.state.objects.iter().find(|o| o.id == id).unwrap();
            let m = eng.get_object_mesh(o);
            assert!(m.indices.len() >= 12, "empty mesh for {}", id);
        }

        // Single-point curve must produce a lint error!
        let bad_lint = eng.lint_dsl_json(r#"sweep bad_sw "0,0,0" profile=rect"#);
        assert_eq!(bad_lint["ok"], json!(false));
        let errs = bad_lint["errors"].as_array().unwrap();
        assert!(errs.iter().any(|e| e.as_str().unwrap_or("").contains("valid 3D point")), "errors: {:?}", errs);
    }

    #[test]
    fn test_block_a_math_functions_in_dsl() {
        assert!((eval_math_str("acos(0.5)").unwrap() - std::f32::consts::FRAC_PI_3).abs() < 1e-4);
        assert!((eval_math_str("asin(1)").unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!((eval_math_str("atan(1)").unwrap() - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
        assert!((eval_math_str("atan2(1, 0)").unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!((eval_math_str("deg(acos(0))").unwrap() - 90.0).abs() < 1e-3);
        assert!((eval_math_str("rad(180)").unwrap() - std::f32::consts::PI).abs() < 1e-4);
        assert!((eval_math_str("tau / pi").unwrap() - 2.0).abs() < 1e-4);
        assert!((eval_math_str("clamp(lerp(0, 10, 0.5), 0, 4)").unwrap() - 4.0).abs() < 1e-4);

        let mut eng = SceneEngine::empty();
        let rep = eng.exec("box b1 1,1,1 @acos(0.5),atan2(1,1),pi");
        assert!(rep.ok, "errors: {:?}", rep.errors);
        let b1 = eng.state.objects.iter().find(|o| o.id == "b1").unwrap();
        assert!((b1.pos[0] - 1.05).abs() < 0.02);
        assert!((b1.pos[1] - 0.79).abs() < 0.02);
        assert!((b1.pos[2] - 3.14).abs() < 0.02);
    }

    #[test]
    fn test_block_a_scalar_and_relative_keyframes() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            box col_l_1_p 0.1,1,0.1 @-2,0,3
            box col_l_2_p 0.1,1,0.1 @2,0,-1
            key col_l_*_p pos.y 0.0 -3.8
            key col_l_*_p pos.y 1.0 0.5
            key col_l_*_p drot 0.0 0,0,0
            key col_l_*_p drot 1.0 0,90,0
            box rel_obj 1,1,1 @5,1,2
            key rel_obj pos 0.0 +=0,0,0
            key rel_obj pos 1.0 +=0,3,0
        "#);
        assert!(rep.ok, "errors: {:?}", rep.errors);
        let p1 = eng.world_matrix_at("col_l_1_p", 0.0).transform_point(Vec3::ZERO);
        let p2 = eng.world_matrix_at("col_l_2_p", 0.0).transform_point(Vec3::ZERO);
        assert!((p1.x - -2.0).abs() < 1e-3 && (p1.y - -3.8).abs() < 1e-3 && (p1.z - 3.0).abs() < 1e-3);
        assert!((p2.x - 2.0).abs() < 1e-3 && (p2.y - -3.8).abs() < 1e-3 && (p2.z - -1.0).abs() < 1e-3);

        let pr = eng.world_matrix_at("rel_obj", 1.0).transform_point(Vec3::ZERO);
        assert!((pr.x - 5.0).abs() < 1e-3 && (pr.y - 4.0).abs() < 1e-3 && (pr.z - 2.0).abs() < 1e-3);
    }

    #[test]
    fn test_block_a_thin_rbox_chamfer_and_extrude2d_bevel_holes() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            rbox tsuba 0.08,0.005,0.08 0.05 chamfer=1
            extrude2d guard "-0.04,-0.04;0.04,-0.04;0.04,0.04;-0.04,0.04" 0.006 hole="-0.01,-0.01;0.01,-0.01;0.01,0.01;-0.01,0.01" bevel=0.0012
        "#);
        assert!(rep.ok, "errors: {:?}", rep.errors);
        let tsuba = eng.get_object_mesh(eng.state.objects.iter().find(|o| o.id == "tsuba").unwrap());
        let (mn, mx) = tsuba.bounds();
        assert!((mx.y - mn.y - 0.005).abs() < 1e-4, "thin tsuba inflated: {}", mx.y - mn.y);
        assert!(is_mostly_closed(&tsuba) && signed_volume(&tsuba) > 0.0);

        let guard = eng.get_object_mesh(eng.state.objects.iter().find(|o| o.id == "guard").unwrap());
        assert!(guard.indices.len() > 60 && is_mostly_closed(&guard));
    }

    #[test]
    fn test_block_b_aim_at_and_instancing_arrays_and_glb() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            box ptr 0.1,1.0,0.1 @3,1,0
            aim_at ptr @0,1,4 axis=+y
            box petal 0.05,0.01,0.08
            curve_array petal along "0,0,0|1,2,0|3,1,2" count=25 spread=0.2 orient=tangent seed=7 id=petals_c
            shell_array petal sphere r=2.0 count=30 orient=in seed=7 id=petals_s
        "#);
        assert!(rep.ok, "errors: {:?}", rep.errors);
        let wm = eng.world_matrix("ptr");
        let y_axis = (wm.transform_point(Vec3::new(0.0, 1.0, 0.0)) - wm.transform_point(Vec3::ZERO)).norm();
        let want = (Vec3::new(0.0, 1.0, 4.0) - Vec3::new(3.0, 1.0, 0.0)).norm();
        assert!(y_axis.dot(want) > 0.999, "aim_at mismatch: got {:?}, want {:?}", y_axis, want);

        // 3 objects in state (`ptr`, `petal`, `petals_c`, `petals_s` = 4), yet 1 + 1 + 25 + 30 = 57 rendered meshes!
        assert_eq!(eng.state.objects.len(), 4);
        assert_eq!(eng.build_all_meshes().len(), 57);

        let glb = crate::export::export_glb_ex(&eng, &crate::export::GlbExportOptions::default());
        assert!(glb.len() > 200 && &glb[0..4] == b"glTF");
    }

    #[test]
    fn test_block_b_weapons_wings_garments_hands_and_foot_plant() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            blade k1 len=0.86 w=0.032 thick=0.006 curve=0.025 profile=katana yokote=0.88 fuller=1
            cyl tsuka 0.014,0.014,0.26
            wrap_handle wrap1 along tsuka crossings=12 style=hineri thick=0.002
            wing_kit w1 span=2.6 layers=3 feathers=14 arch=0.45 droop=0.25 overlap=0.35 side=both
            garment g1 kind=haori len=0.75 pleats=8 open=1 collar=1
            sleeve sl1 style=kimono len=0.52 drop=0.22
            hakama hk1 len=0.92 pleats=5
            hand_l hl pose=grip size=0.18
            hand_r hr pose=open size=0.18
            rig hero humanoid 1.8
            kf hero 0.0 hips.pos=0,0.4,0
            kf hero 0.5 hips.pos=0,-0.3,0
            foot_plant hero floor=0
        "#);
        assert!(rep.ok, "errors: {:?}", rep.errors);
        for id in ["k1", "wrap1", "w1", "g1", "sl1", "hk1", "hl", "hr"] {
            let o = eng.state.objects.iter().find(|o| o.id == id).unwrap();
            let m = eng.get_object_mesh(o);
            assert!(m.indices.len() >= 36, "{} too small", id);
        }
        let k1 = eng.get_object_mesh(eng.state.objects.iter().find(|o| o.id == "k1").unwrap());
        assert!(is_mostly_closed(&k1), "katana blade must be watertight");
        assert_eq!(k1.colors.len(), k1.positions.len(), "blade must have hamon vertex colors");

        // Verify foot_plant grounded feet at BOTH keyframes (t=0.0 and t=0.5)!
        let b0 = eng.spatial_query_json("bones", &["hero".into(), "t=0.0".into()]).unwrap();
        let b5 = eng.spatial_query_json("bones", &["hero".into(), "t=0.5".into()]).unwrap();
        assert!(b0["min_foot_y"].as_f64().unwrap().abs() < 0.005, "t=0 min_foot_y={}", b0["min_foot_y"]);
        assert!(b5["min_foot_y"].as_f64().unwrap().abs() < 0.005, "t=0.5 min_foot_y={}", b5["min_foot_y"]);
    }

    #[test]
    fn test_block_b_proactive_auditors() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec(r#"
            box bldg_a 2,2,2 @0,1,0
            box bldg_b 2,2,2 @1.2,1,0
            box floater 1,1,1 @5,3.5,0
            loft bad_loft "0:-0.5,-0.5;0.5,-0.5;0.5,0.5;-0.5,0.5|1:-3,-3;3,-3;3,3;-3,3"
            cam @0,1,2.2 -> @0,1,0 fov=45
        "#);
        assert!(rep.ok, "errors: {:?}", rep.errors);

        let ov = eng.spatial_query_json("overlaps", &["bldg_*".into()]).unwrap();
        assert_eq!(ov["overlap_count"], json!(1));
        assert_eq!(ov["overlaps"][0]["obb_overlap"], json!(true));

        let gr = eng.spatial_query_json("grounded", &[]).unwrap();
        assert_eq!(gr["floating_count"], json!(1));
        assert_eq!(gr["floating"][0]["id"], json!("floater"));

        let fr = eng.spatial_query_json("framing", &[]).unwrap();
        assert!(fr["objects"].as_array().is_some());

        let loft_issues = eng.audit_loft_objects();
        assert!(!loft_issues.is_empty(), "expected loft jump issue");
    }
}
