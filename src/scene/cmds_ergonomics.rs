// Avatar Ergonomics & Spatial Clearance Auditor (`scene_audit` integration)
// Validates Roblox 4.0-stud avatar passage width, ergonomic SeatHeight (1.40..2.20 studs, ideal 1.85),
// chair-to-table horizontal & vertical knee clearance, and seated `ref_rig` limb intersections.

use std::collections::HashMap;
use serde_json::{json, Value};

use crate::math::Vec3;
use crate::scene::SceneEngine;

#[inline]
fn r3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

struct StudBox {
    id: String,
    mn: Vec3, // studs
    mx: Vec3, // studs
    is_seat: bool,
    is_table: bool,
    is_ref_seated_body: bool,
}

fn horizontal_gap_and_overlap(a: &StudBox, b: &StudBox) -> (f32, f32, f32) {
    // Returns (dx_gap, dz_gap, min_perp_overlap) where negative gap = overlap
    let gx = (a.mn.x - b.mx.x).max(b.mn.x - a.mx.x);
    let gz = (a.mn.z - b.mx.z).max(b.mn.z - a.mx.z);
    let ox = (a.mx.x.min(b.mx.x) - a.mn.x.max(b.mn.x)).max(0.0);
    let oz = (a.mx.z.min(b.mx.z) - a.mn.z.max(b.mn.z)).max(0.0);
    let perp = if gx >= gz { oz } else { ox };
    (gx, gz, perp)
}

impl SceneEngine {
    /// Validate 4.0-stud Roblox avatar passage clearance, `SeatHeight` (1.40..2.20 studs),
    /// chair-table separation & knee clearance, and seated `ref_rig` collisions.
    pub fn audit_avatar_ergonomics_json(&self, avatar_width_studs: f32) -> Option<Value> {
        let u_scale = self.studs_scale();
        let req_w = avatar_width_studs.clamp(2.0, 8.0);
        let built = self.build_all_meshes();
        if built.is_empty() {
            return None;
        }

        // Map object -> top-level group/parent root so multi-part furniture pieces aggregate cleanly
        let mut parent_of: HashMap<&str, &str> = HashMap::new();
        for o in &self.state.objects {
            if let Some(ref p) = o.parent {
                parent_of.insert(o.id.as_str(), p.as_str());
            }
        }
        let mut group_of: HashMap<&str, &str> = HashMap::new();
        for (gname, members) in &self.state.groups {
            for m in members {
                group_of.insert(m.as_str(), gname.as_str());
            }
        }

        let mut acc: HashMap<String, (Vec3, Vec3, bool)> = HashMap::new();
        let mut has_seated_ref = false;
        let mut ref_seated_boxes: Vec<StudBox> = Vec::new();
        let mut seat_top_y_by_root: HashMap<String, f32> = HashMap::new();

        for (o, m, wm) in &built {
            if !o.visible || m.positions.is_empty() { continue; }
            if matches!(o.kind.as_str(), "plane" | "floor" | "terrain") || o.id.starts_with("UCX_") {
                continue;
            }
            let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for &p in &m.positions {
                let wp = wm.transform_point(Vec3::from_arr(p)) * u_scale;
                mn = mn.min(wp);
                mx = mx.max(wp);
            }
            if o.is_ref {
                if o.id.contains("LowerLeg") || o.id.contains("UpperLeg") || o.id.contains("LowerTorso") || o.id.contains("UpperTorso") {
                    if o.id.contains("UpperLeg") && (mx.z - mn.z) > 1.2 {
                        has_seated_ref = true;
                    }
                    ref_seated_boxes.push(StudBox {
                        id: o.id.clone(),
                        mn,
                        mx,
                        is_seat: false,
                        is_table: false,
                        is_ref_seated_body: true,
                    });
                }
                continue;
            }

            // Resolve root bucket key
            let root_key = if let Some(&g) = group_of.get(o.id.as_str()) {
                g.to_string()
            } else {
                let mut cur = o.id.as_str();
                let mut depth = 0;
                while let Some(&p) = parent_of.get(cur) {
                    cur = p;
                    depth += 1;
                    if depth > 12 { break; }
                }
                cur.to_string()
            };
            let idl = o.id.to_ascii_lowercase();
            if idl.contains("seat") || idl.contains("cushion") || idl.contains("stool_top") || idl.contains("bench_top") {
                seat_top_y_by_root
                    .entry(root_key.clone())
                    .and_modify(|y| *y = y.max(mx.y))
                    .or_insert(mx.y);
            }
            acc.entry(root_key)
                .and_modify(|(amn, amx, _)| {
                    *amn = amn.min(mn);
                    *amx = amx.max(mx);
                })
                .or_insert((mn, mx, false));
        }

        let mut boxes: Vec<StudBox> = acc
            .into_iter()
            .map(|(id, (mn, mx, _))| {
                let low = id.to_ascii_lowercase();
                let is_seat = seat_top_y_by_root.contains_key(&id)
                    || low.contains("chair")
                    || low.contains("seat")
                    || low.contains("stool")
                    || low.contains("bench")
                    || low.contains("sofa")
                    || low.contains("booth");
                let is_table = low.contains("table")
                    || low.contains("desk")
                    || low.contains("counter")
                    || low.contains("bar")
                    || low.contains("island");
                StudBox { id, mn, mx, is_seat, is_table, is_ref_seated_body: false }
            })
            .collect();
        boxes.sort_by(|a, b| a.id.cmp(&b.id));

        let has_furniture = boxes.iter().any(|b| b.is_seat || b.is_table);
        if !has_seated_ref && !has_furniture {
            return None;
        }

        let mut issues: Vec<Value> = Vec::new();
        let mut seats_summary: Vec<Value> = Vec::new();

        // 1. SeatHeight validation (Roblox R15/R6 ergonomic seat pan: 1.40 .. 2.20 studs, ideal 1.85)
        for b in &boxes {
            if !b.is_seat { continue; }
            let seat_y = seat_top_y_by_root
                .get(&b.id)
                .copied()
                .unwrap_or_else(|| {
                    // For a whole chair (with backrest), estimate pan at min(mx.y, 1.85) only if height > 2.8, else mx.y
                    let h = b.mx.y - b.mn.y;
                    if h > 2.8 { b.mn.y + h * 0.48 } else { b.mx.y }
                });
            let ok = (1.40..=2.20).contains(&seat_y);
            seats_summary.push(json!({
                "id": b.id,
                "seat_height_studs": r3(seat_y),
                "recommended_range_studs": [1.40, 2.20],
                "ideal_studs": 1.85,
                "ok": ok
            }));
            if !ok {
                issues.push(json!({
                    "kind": "seat_height_out_of_range",
                    "id": b.id,
                    "seat_height_studs": r3(seat_y),
                    "recommended_range": [1.40, 2.20],
                    "detail": format!(
                        "Seat '{}' SeatHeight={:.2} studs is outside ergonomic Roblox range [1.40..2.20] (ideal 1.85 studs)",
                        b.id, seat_y
                    )
                }));
            }
        }

        // 2. Chair-to-table separation & vertical knee clearance
        for chair in boxes.iter().filter(|b| b.is_seat) {
            let seat_y = seat_top_y_by_root.get(&chair.id).copied().unwrap_or(1.85);
            for table in boxes.iter().filter(|b| b.is_table && b.id != chair.id) {
                let (gx, gz, perp) = horizontal_gap_and_overlap(chair, table);
                let edge_gap = gx.max(gz);
                if edge_gap < 2.8 && perp > 0.4 {
                    if edge_gap < -0.15 {
                        issues.push(json!({
                            "kind": "chair_table_overlap",
                            "chair": chair.id,
                            "table": table.id,
                            "overlap_studs": r3(-edge_gap),
                            "detail": format!(
                                "Chair '{}' overlaps table '{}' by {:.2} studs (avatar legs/torso will clip)",
                                chair.id, table.id, -edge_gap
                            )
                        }));
                    }
                    let table_h = table.mx.y;
                    if table_h < seat_y + 0.85 {
                        issues.push(json!({
                            "kind": "table_knee_clip",
                            "chair": chair.id,
                            "table": table.id,
                            "seat_height_studs": r3(seat_y),
                            "table_height_studs": r3(table_h),
                            "detail": format!(
                                "Table '{}' height {:.2} studs is too low for seat '{}' at {:.2} studs (needs >= {:.2} studs for R15 seated thighs)",
                                table.id, table_h, chair.id, seat_y, seat_y + 0.85
                            )
                        }));
                    }
                }
            }
        }

        // 3. 4.0-stud Avatar Passage Width check between distinct obstacles/furniture
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                let a = &boxes[i];
                let b = &boxes[j];
                // Skip chair-table pairs (those are intentionally close!)
                if (a.is_seat && b.is_table) || (b.is_seat && a.is_table) {
                    continue;
                }
                // Check vertical overlap with avatar standing zone (0.3 .. 5.2 studs)
                let a_in_h = a.mx.y > 0.35 && a.mn.y < 5.2;
                let b_in_h = b.mx.y > 0.35 && b.mn.y < 5.2;
                if !a_in_h || !b_in_h { continue; }
                let (gx, gz, perp) = horizontal_gap_and_overlap(a, b);
                let edge_gap = gx.max(gz);
                if edge_gap > 0.35 && edge_gap < req_w && perp >= 1.2 {
                    issues.push(json!({
                        "kind": "narrow_avatar_passage",
                        "objects": [a.id, b.id],
                        "gap_studs": r3(edge_gap),
                        "required_studs": r3(req_w),
                        "detail": format!(
                            "Passage between '{}' and '{}' is {:.2} studs (< {:.1}-stud Roblox avatar width; players will get stuck)",
                            a.id, b.id, edge_gap, req_w
                        )
                    }));
                }
            }
        }

        // 4. Direct seated ref_rig torso/thigh clipping against tables/obstacles
        if has_seated_ref {
            for rb in &ref_seated_boxes {
                if !rb.is_ref_seated_body || rb.id.contains("LowerLeg") { continue; }
                for obj in &boxes {
                    if obj.is_seat { continue; }
                    let ox = (rb.mx.x.min(obj.mx.x) - rb.mn.x.max(obj.mn.x)).max(0.0);
                    let oy = (rb.mx.y.min(obj.mx.y) - rb.mn.y.max(obj.mn.y)).max(0.0);
                    let oz = (rb.mx.z.min(obj.mx.z) - rb.mn.z.max(obj.mn.z)).max(0.0);
                    let min_pen = ox.min(oy).min(oz);
                    if min_pen > 0.15 {
                        issues.push(json!({
                            "kind": "seated_avatar_clip",
                            "limb": rb.id.strip_prefix("__ref_").unwrap_or(&rb.id),
                            "object": obj.id,
                            "penetration_studs": r3(min_pen),
                            "detail": format!(
                                "Seated R15 '{}' clips into '{}' by {:.2} studs",
                                rb.id.strip_prefix("__ref_").unwrap_or(&rb.id), obj.id, min_pen
                            )
                        }));
                    }
                }
            }
        }

        Some(json!({
            "ok": issues.is_empty(),
            "avatar_width_rule_studs": r3(req_w),
            "seated_ref_rig_active": has_seated_ref,
            "seats": seats_summary,
            "issue_count": issues.len(),
            "issues": issues
        }))
    }
}
