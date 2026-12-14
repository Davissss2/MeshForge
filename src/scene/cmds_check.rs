// Unified Numeric Preflight (`query audit` / `meshforge check`) & Zero-Render Camera Framing (`query framing`).

use serde_json::{json, Value};

use crate::math::{Mat4, Vec3};
use super::{CameraDef, SceneEngine};

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn parse_aspect_arg(args: &[String]) -> f32 {
    for tok in args {
        if let Some((k, v)) = tok.split_once('=') {
            if matches!(k.to_ascii_lowercase().as_str(), "aspect" | "ar") {
                if let Some((w, h)) = v.split_once(':') {
                    if let (Ok(wf), Ok(hf)) = (w.parse::<f32>(), h.parse::<f32>()) {
                        if hf > 0.01 {
                            return (wf / hf).clamp(0.3, 4.0);
                        }
                    }
                } else if let Ok(ar) = v.parse::<f32>() {
                    return ar.clamp(0.3, 4.0);
                }
            }
        }
    }
    4.0 / 3.0
}

fn resolve_camera_for_framing(engine: &SceneEngine, args: &[String], t: f32) -> (String, CameraDef) {
    for tok in args {
        if !tok.contains('=') && !tok.eq_ignore_ascii_case("active") {
            if let Some(c) = engine.state.cameras.get(tok) {
                return (tok.clone(), c.clone());
            }
        }
    }
    let (eye, tgt, fov) = engine.resolved_camera_at(t);
    let mut cam = engine.state.camera.clone();
    cam.pos = eye.to_arr();
    cam.target = tgt.to_arr();
    cam.fov = fov;
    ("active".to_string(), cam)
}

fn build_camera_vp(cam: &CameraDef, aspect: f32) -> Mat4 {
    let eye = Vec3::from_arr(cam.pos);
    let target = Vec3::from_arr(cam.target);
    let up_hint = if (target - eye).norm().y.abs() > 0.96 {
        Vec3::new(0.0, 0.0, -1.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let view = Mat4::look_at(eye, target, up_hint);
    let proj = if cam.ortho {
        let hh = if cam.ortho_height > 0.01 {
            cam.ortho_height * 0.5
        } else {
            (target - eye).len().max(0.2) * (cam.fov.to_radians() * 0.5).tan()
        };
        let hw = hh * aspect;
        // OpenGL orthographic projection matching render/shadow::ortho
        let (l, r, b, t_top, n, f) = (-hw, hw, -hh, hh, 0.1f32, 400.0f32);
        Mat4 {
            m: [
                2.0 / (r - l), 0.0, 0.0, 0.0,
                0.0, 2.0 / (t_top - b), 0.0, 0.0,
                0.0, 0.0, -2.0 / (f - n), 0.0,
                -(r + l) / (r - l), -(t_top + b) / (t_top - b), -(f + n) / (f - n), 1.0,
            ],
        }
    } else {
        Mat4::perspective(cam.fov.clamp(12.0, 120.0), aspect, 0.1, 400.0)
    };
    proj.mul(view)
}

impl SceneEngine {
    /// Zero-render (<1 ms) camera frustum framing & clipping projection audit.
    pub fn query_framing_json(&self, args: &[String], t: f32) -> Value {
        let aspect = parse_aspect_arg(args);
        let (cam_name, cam) = resolve_camera_for_framing(self, args, t);
        let vp = build_camera_vp(&cam, aspect);
        let built = self.build_all_meshes_at(t);

        let any_non_ground = built
            .iter()
            .any(|(o, _, _)| !o.is_ref && !matches!(o.kind.as_str(), "plane" | "floor" | "terrain"));

        let mut umin_x = f32::MAX;
        let mut umax_x = f32::MIN;
        let mut umin_y = f32::MAX;
        let mut umax_y = f32::MIN;
        let mut any_subject = false;
        let mut clipped_objects: Vec<String> = Vec::new();
        let mut offscreen_objects: Vec<String> = Vec::new();
        let mut object_details: Vec<Value> = Vec::new();
        let (mut clip_l, mut clip_r, mut clip_t, mut clip_b) = (false, false, false, false);

        for (obj, mesh, wm) in &built {
            if obj.is_ref || mesh.positions.is_empty() {
                continue;
            }
            if any_non_ground && matches!(obj.kind.as_str(), "plane" | "floor" | "terrain") {
                continue;
            }
            let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for &p in &mesh.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                bmin = bmin.min(wp);
                bmax = bmax.max(wp);
            }
            let corners = [
                Vec3::new(bmin.x, bmin.y, bmin.z),
                Vec3::new(bmax.x, bmin.y, bmin.z),
                Vec3::new(bmin.x, bmax.y, bmin.z),
                Vec3::new(bmax.x, bmax.y, bmin.z),
                Vec3::new(bmin.x, bmin.y, bmax.z),
                Vec3::new(bmax.x, bmin.y, bmax.z),
                Vec3::new(bmin.x, bmax.y, bmax.z),
                Vec3::new(bmax.x, bmax.y, bmax.z),
            ];
            let mut omin_x = f32::MAX;
            let mut omax_x = f32::MIN;
            let mut omin_y = f32::MAX;
            let mut omax_y = f32::MIN;
            let mut behind_near = 0usize;
            for c in corners {
                let p4 = vp.transform_vec4(c.x, c.y, c.z, 1.0);
                if p4[3] <= 0.05 {
                    behind_near += 1;
                    continue;
                }
                let iw = 1.0 / p4[3];
                let nx = p4[0] * iw;
                let ny = p4[1] * iw;
                omin_x = omin_x.min(nx);
                omax_x = omax_x.max(nx);
                omin_y = omin_y.min(ny);
                omax_y = omax_y.max(ny);
            }
            any_subject = true;
            let tot_area = ((omax_x - omin_x).max(0.0) * (omax_y - omin_y).max(0.0)).max(0.0);
            let vis_w = (omax_x.min(1.0) - omin_x.max(-1.0)).max(0.0);
            let vis_h = (omax_y.min(1.0) - omin_y.max(-1.0)).max(0.0);
            let vis_area = vis_w * vis_h;
            let obj_fill = round2((vis_w * 0.5) * (vis_h * 0.5) * 100.0);
            if behind_near == 8 || omax_x < -1.0 || omin_x > 1.0 || omax_y < -1.0 || omin_y > 1.0 {
                offscreen_objects.push(obj.id.clone());
                object_details.push(json!({
                    "id": obj.id,
                    "cropped_pct": 100.0,
                    "fill_pct": 0.0,
                    "clipped_sides": ["offscreen"],
                    "offscreen": true
                }));
                continue;
            }
            let mut obj_sides: Vec<&str> = Vec::new();
            let mut obj_clipped = behind_near > 0;
            if omin_x < -1.0 { clip_l = true; obj_clipped = true; obj_sides.push("left"); }
            if omax_x > 1.0 { clip_r = true; obj_clipped = true; obj_sides.push("right"); }
            if omax_y > 1.0 { clip_t = true; obj_clipped = true; obj_sides.push("top"); }
            if omin_y < -1.0 { clip_b = true; obj_clipped = true; obj_sides.push("bottom"); }
            let cropped_pct = if behind_near > 0 && tot_area <= 1e-6 {
                round2((behind_near as f32 / 8.0) * 100.0)
            } else if tot_area > 1e-6 {
                let area_crop = ((1.0 - (vis_area / tot_area).clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0);
                let near_crop = (behind_near as f32 / 8.0) * 100.0;
                round2(area_crop.max(near_crop))
            } else {
                0.0
            };
            object_details.push(json!({
                "id": obj.id,
                "cropped_pct": cropped_pct,
                "fill_pct": obj_fill,
                "clipped_sides": obj_sides,
                "offscreen": false
            }));
            if obj_clipped {
                clipped_objects.push(obj.id.clone());
            }
            umin_x = umin_x.min(omin_x.clamp(-1.0, 1.0));
            umax_x = umax_x.max(omax_x.clamp(-1.0, 1.0));
            umin_y = umin_y.min(omin_y.clamp(-1.0, 1.0));
            umax_y = umax_y.max(omax_y.clamp(-1.0, 1.0));
        }

        let fill_pct = if any_subject && umax_x > umin_x && umax_y > umin_y {
            let w_frac = ((umax_x - umin_x) * 0.5).clamp(0.0, 1.0);
            let h_frac = ((umax_y - umin_y) * 0.5).clamp(0.0, 1.0);
            round2(w_frac * h_frac * 100.0)
        } else {
            0.0
        };

        let mut border_clip_sides: Vec<&str> = Vec::new();
        if clip_l { border_clip_sides.push("left"); }
        if clip_r { border_clip_sides.push("right"); }
        if clip_t { border_clip_sides.push("top"); }
        if clip_b { border_clip_sides.push("bottom"); }

        let mut hints: Vec<String> = Vec::new();
        if !any_subject {
            hints.push("No visible subject geometry found.".into());
        } else {
            if fill_pct < 4.0 {
                hints.push(format!("Subject too small in frame (fill {:.1}%): tighten camera or use `cam auto pad=1.2`.", fill_pct));
            } else if fill_pct > 92.0 {
                hints.push(format!("Subject fills {:.1}% of frame: pull camera back (`cam auto pad=1.35`).", fill_pct));
            }
            if !border_clip_sides.is_empty() {
                hints.push(format!(
                    "Subject clipped on {} ({} obj): pull camera back or widen FOV.",
                    border_clip_sides.join(","),
                    clipped_objects.len()
                ));
            }
            if !offscreen_objects.is_empty() {
                hints.push(format!(
                    "{} object(s) completely offscreen (e.g. {}).",
                    offscreen_objects.len(),
                    offscreen_objects.iter().take(4).cloned().collect::<Vec<_>>().join(", ")
                ));
            }
        }

        let ok = hints.is_empty();
        json!({
            "camera": cam_name,
            "aspect": round2(aspect),
            "fill_pct": fill_pct,
            "border_clip_sides": border_clip_sides,
            "clipped_objects": clipped_objects.into_iter().take(12).collect::<Vec<_>>(),
            "offscreen_objects": offscreen_objects.into_iter().take(12).collect::<Vec<_>>(),
            "objects": object_details,
            "ok": ok,
            "hints": hints
        })
    }

    /// Unified single-call numeric preflight combining craft, contacts, invariants, framing, rig & VFX audits.
    pub fn query_audit_json(&self, args: &[String], t: f32) -> Value {
        let craft = self.craft_lint_json();
        let contacts = self
            .spatial_query_json("contacts", &["all".into(), format!("t={}", t), "limit=20".into()])
            .unwrap_or_else(|_| json!({}));
        let invariants = self.query_invariants_json("all");
        let framing = self.query_framing_json(args, t);

        let has_rigs = !self.state.rigs.is_empty();
        let rig_audit = if has_rigs {
            self.query_rig_json(&[]).ok()
        } else {
            None
        };

        let has_vfx = !self.state.emitters.is_empty()
            || !self.state.vfx_stacks.is_empty()
            || self.state.objects.iter().any(|o| o.kind.starts_with("vfx_") || o.kind == "motion_trail" || o.kind == "ribbon_curve");
        let vfx_audit = if has_vfx {
            self.query_vfx_json(&[format!("t={}", t)]).ok()
        } else {
            None
        };

        let mut summary_issues: Vec<String> = Vec::new();
        if let Some(arr) = craft.get("issues").and_then(|v| v.as_array()) {
            for item in arr.iter().take(10) {
                let sev = item.get("severity").and_then(|v| v.as_str()).unwrap_or("warn");
                if sev == "error" || sev == "warn" || sev == "warning" {
                    let msg = item.get("message").and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| {
                            let code = item.get("code").and_then(|v| v.as_str()).unwrap_or("CRAFT");
                            let part = item.get("part").and_then(|v| v.as_str()).unwrap_or("");
                            let a = item.get("a").and_then(|v| v.as_str()).unwrap_or("");
                            let b = item.get("b").and_then(|v| v.as_str()).unwrap_or("");
                            if !part.is_empty() {
                                format!("{} ({})", code, part)
                            } else if !a.is_empty() && !b.is_empty() {
                                format!("{} ({} <-> {})", code, a, b)
                            } else {
                                code.to_string()
                            }
                        });
                    summary_issues.push(format!("craft({}): {}", sev, msg));
                }
            }
        }
        if let Some(arr) = framing.get("hints").and_then(|v| v.as_array()) {
            for h in arr {
                if let Some(s) = h.as_str() {
                    summary_issues.push(format!("framing: {}", s));
                }
            }
        }
        if let Some(ref ra) = rig_audit {
            if let Some(arr) = ra.get("issues").and_then(|v| v.as_array()) {
                for it in arr.iter().take(8) {
                    if let Some(s) = it.as_str() {
                        summary_issues.push(format!("rig: {}", s));
                    } else if let Some(s) = it.get("message").and_then(|v| v.as_str()) {
                        summary_issues.push(format!("rig: {}", s));
                    }
                }
            }
        }
        if let Some(ref va) = vfx_audit {
            if let Some(arr) = va.get("issues").and_then(|v| v.as_array()) {
                for it in arr.iter().take(8) {
                    if let Some(s) = it.as_str() {
                        summary_issues.push(format!("vfx: {}", s));
                    }
                }
            }
        }

        let open_meshes = invariants.get("open_meshes").and_then(|v| v.as_u64()).unwrap_or(0);
        let floating_count = contacts
            .get("floor_contacts")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter(|c| c.get("status").and_then(|s| s.as_str()) == Some("floating"))
                    .count()
            })
            .unwrap_or(0);
        let penetrating_pairs = contacts
            .get("pair_contacts")
            .and_then(|v| v.as_array())
            .map(|arr| arr.len())
            .unwrap_or(0);

        let total_tris: usize = self
            .state
            .objects
            .iter()
            .filter(|o| o.visible && !o.is_ref)
            .map(|o| self.get_object_mesh(o).indices.len() / 3)
            .sum();

        let ok = summary_issues.is_empty();
        let mut out = json!({
            "ok": ok,
            "time": round2(t),
            "issue_count": summary_issues.len(),
            "summary_issues": summary_issues,
            "stats": {
                "objects": self.state.objects.len(),
                "total_tris": total_tris,
                "rigs": self.state.rigs.len(),
                "clips": self.state.clips.len(),
                "cameras": self.state.cameras.len(),
                "open_meshes": open_meshes,
                "floating_objects": floating_count,
                "penetrating_pairs": penetrating_pairs
            },
            "framing": framing,
            "craft": craft
        });
        if let Some(ra) = rig_audit {
            out["rig_audit"] = ra;
        }
        if let Some(va) = vfx_audit {
            out["vfx_audit"] = va;
        }
        out
    }
}
