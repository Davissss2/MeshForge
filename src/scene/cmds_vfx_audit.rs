// Temporal & Asset VFX Quality Auditor (`scene_vfx_audit`)
// Detects before Roblox compilation:
//  1. Overdraw / whiteout soup (overlapping large additive layers in same volume)
//  2. Pose vs VFX timing desync (VFX firing too early/late vs limb max extension)
//  3. Flipbooks with empty frames (e.g. blank row 4) or dirty non-zero alpha borders
//  4. Camera / character silhouette occlusion (aura/orb blocking player readability)

use serde_json::{json, Value};

use crate::math::{Mat4, Vec3};
use crate::scene::SceneEngine;
use crate::ui_maker::decode_image_rgba;
use crate::vfx::{render_vfx_flipbook_rgba_ex, FlipbookMode};

fn is_vfx_obj(kind: &str) -> bool {
    (kind.starts_with("vfx_") && kind != "vfx_debris")
        || matches!(kind, "slash" | "dome" | "beam" | "disc" | "orb" | "ribbon" | "ribbon_curve")
}

fn inspect_flipbook_rgba(label: &str, rgba: &[u8], w: u32, h: u32, cols: u32, rows: u32) -> Value {
    let cols = cols.max(1);
    let rows = rows.max(1);
    let cw = (w / cols).max(1) as usize;
    let ch = (h / rows).max(1) as usize;
    let wu = w as usize;
    let mut empty_frames: Vec<u32> = Vec::new();
    let mut dirty_border_frames: Vec<u32> = Vec::new();
    let mut active_frames = 0u32;

    for ry in 0..rows {
        for cx in 0..cols {
            let fi = ry * cols + cx;
            let ox = cx as usize * cw;
            let oy = ry as usize * ch;
            let mut max_a = 0u8;
            let mut border_max_a = 0u8;
            for y in 0..ch {
                for x in 0..cw {
                    let gx = ox + x;
                    let gy = oy + y;
                    if gx >= wu || gy >= h as usize { continue; }
                    let a = rgba[(gy * wu + gx) * 4 + 3];
                    if a > max_a { max_a = a; }
                    if x == 0 || y == 0 || x + 1 == cw || y + 1 == ch {
                        if a > border_max_a { border_max_a = a; }
                    }
                }
            }
            if max_a < 8 {
                empty_frames.push(fi);
            } else {
                active_frames += 1;
            }
            if border_max_a > 24 {
                dirty_border_frames.push(fi);
            }
        }
    }

    json!({
        "source": label,
        "grid": format!("{}x{}", cols, rows),
        "active_frames": active_frames,
        "total_frames": cols * rows,
        "empty_frames": empty_frames,
        "dirty_alpha_border_frames": dirty_border_frames,
        "clean": empty_frames.is_empty() && dirty_border_frames.is_empty()
    })
}

fn project_aabb_ndc(mn: Vec3, mx: Vec3, vp: &Mat4) -> Option<(f32, f32, f32, f32, f32)> {
    let corners = [
        Vec3::new(mn.x, mn.y, mn.z), Vec3::new(mx.x, mn.y, mn.z),
        Vec3::new(mn.x, mx.y, mn.z), Vec3::new(mx.x, mx.y, mn.z),
        Vec3::new(mn.x, mn.y, mx.z), Vec3::new(mx.x, mn.y, mx.z),
        Vec3::new(mn.x, mx.y, mx.z), Vec3::new(mx.x, mx.y, mx.z),
    ];
    let (mut x0, mut y0) = (f32::MAX, f32::MAX);
    let (mut x1, mut y1) = (f32::MIN, f32::MIN);
    let mut z_sum = 0.0f32;
    let mut cnt = 0;
    for c in corners {
        let cx = vp.m[0]*c.x + vp.m[4]*c.y + vp.m[8]*c.z + vp.m[12];
        let cy = vp.m[1]*c.x + vp.m[5]*c.y + vp.m[9]*c.z + vp.m[13];
        let cw = vp.m[3]*c.x + vp.m[7]*c.y + vp.m[11]*c.z + vp.m[15];
        if cw > 0.05 {
            let nx = (cx / cw).clamp(-1.5, 1.5);
            let ny = (cy / cw).clamp(-1.5, 1.5);
            x0 = x0.min(nx); x1 = x1.max(nx);
            y0 = y0.min(ny); y1 = y1.max(ny);
            z_sum += cw;
            cnt += 1;
        }
    }
    if cnt == 0 { None } else { Some((x0, y0, x1, y1, z_sum / cnt as f32)) }
}

impl SceneEngine {
    #[allow(dead_code)]
    pub fn audit_vfx(&self, samples: usize, flipbook_paths: &[String]) -> Value {
        self.audit_vfx_ex(samples, flipbook_paths, None)
    }

    pub fn audit_vfx_ex(&self, samples: usize, flipbook_paths: &[String], workspace_root: Option<&str>) -> Value {
        let n_samples = samples.clamp(4, 32);
        let dur = self.state.timeline.duration.max(0.2);
        let clip_opt = self.active_clip();

        let mut warnings: Vec<String> = Vec::new();
        let mut fixes: Vec<String> = Vec::new();

        // 1. Overdraw / whiteout soup & 4. Camera silhouette occlusion across timeline
        let mut peak_overdraw_layers = 0usize;
        let mut peak_additive_intensity = 0.0f32;
        let mut peak_overdraw_t = 0.0f32;
        let mut overdraw_culprits: Vec<String> = Vec::new();

        let mut max_occlusion_pct = 0.0f32;
        let mut occlusion_t = 0.0f32;
        let mut occlusion_culprits: Vec<String> = Vec::new();

        // Track VFX energy peak time & limb extension peak time for pose-vs-VFX sync check
        let mut vfx_peak_score = -1.0f32;
        let mut vfx_peak_t = 0.0f32;
        let mut limb_peak_score = -1.0f32;
        let mut limb_min_score = f32::MAX;
        let mut limb_peak_t = 0.0f32;
        let mut limb_peak_name = String::new();

        let bound_ids: std::collections::HashSet<&str> = self
            .state
            .rigs
            .values()
            .flat_map(|r| r.bindings.iter().map(|s| s.as_str()))
            .collect();

        for si in 0..n_samples {
            let t = dur * (si as f32 / (n_samples - 1).max(1) as f32);
            let built = self.build_all_meshes_at(t);
            let (eye, tgt, fov) = self.resolved_camera_at(t);
            let view = Mat4::look_at(eye, tgt, Vec3::new(0.0, 1.0, 0.0));
            let proj = Mat4::perspective(fov, 4.0 / 3.0, 0.05, 250.0);
            let vp = proj.mul(view);

            struct VfxSphere {
                id: String,
                kind: String,
                center: Vec3,
                radius: f32,
                em_int: f32,
                opacity: f32,
                is_add: bool,
                mn: Vec3,
                mx: Vec3,
                built_idx: Option<usize>,
            }
            let mut vfx_spheres: Vec<VfxSphere> = Vec::new();
            let mut char_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut char_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            let mut has_char = false;
            let mut frame_vfx_energy = 0.0f32;

            for (bi, (o, m, wm)) in built.iter().enumerate() {
                if o.is_ref || m.positions.is_empty() { continue; }
                let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
                let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
                for &p in &m.positions {
                    let wp = wm.transform_point(Vec3::from_arr(p));
                    mn = mn.min(wp);
                    mx = mx.max(wp);
                }
                let mat = self.state.materials.get(&o.material);
                let is_vfx = is_vfx_obj(&o.kind) || mat.map(|mt| mt.blend == "add" || mt.vfx.is_some()).unwrap_or(false);
                if is_vfx {
                    let (em_int, opacity, is_add) = if let Some(mt) = mat {
                        let (_, ei, op) = self.resolved_object_mat_at(o, mt, t);
                        (ei, op, mt.blend == "add" || (mt.blend != "alpha" && mt.vfx.is_some()))
                    } else {
                        (1.0, 1.0, true)
                    };
                    if opacity > 0.04 {
                        let c = (mn + mx) * 0.5;
                        let r = ((mx - mn).len() * 0.5).max(0.05);
                        frame_vfx_energy += r * opacity * em_int.max(0.5);
                        vfx_spheres.push(VfxSphere { id: o.id.clone(), kind: o.kind.clone(), center: c, radius: r, em_int, opacity, is_add, mn, mx, built_idx: Some(bi) });
                    }
                } else if o.rig_attach.is_some() || bound_ids.contains(o.id.as_str()) {
                    char_min = char_min.min(mn);
                    char_max = char_max.max(mx);
                    has_char = true;
                }
            }

            // Include additive emitters in overdraw & energy check
            for em in &self.state.emitters {
                if !em.enabled || em.blend != "add" { continue; }
                if self.resolved_emitter_time_at(em, t).is_none() { continue; }
                let origin = em.parent.as_deref()
                    .and_then(|p| self.resolve_anchor_world_pos_at(p, t))
                    .unwrap_or_else(|| Vec3::from_arr(em.pos));
                let r = (em.radius + em.size_start * 2.5).max(0.3);
                frame_vfx_energy += r * em.intensity * 0.6;
                let ext = Vec3::new(r, r, r);
                vfx_spheres.push(VfxSphere {
                    id: format!("emitter:{}", em.id),
                    kind: "emitter".into(),
                    center: origin,
                    radius: r,
                    em_int: em.intensity,
                    opacity: 0.75,
                    is_add: true,
                    mn: origin - ext,
                    mx: origin + ext,
                    built_idx: None,
                });
            }

            if frame_vfx_energy > vfx_peak_score {
                vfx_peak_score = frame_vfx_energy;
                vfx_peak_t = t;
            }

            // Check pairwise/cluster additive overdraw
            for i in 0..vfx_spheres.len() {
                if !vfx_spheres[i].is_add { continue; }
                let mut cluster_cnt = 1usize;
                let mut cluster_int = vfx_spheres[i].em_int * vfx_spheres[i].opacity;
                let mut names = vec![vfx_spheres[i].id.clone()];
                for j in 0..vfx_spheres.len() {
                    if i == j || !vfx_spheres[j].is_add { continue; }
                    let dist = (vfx_spheres[i].center - vfx_spheres[j].center).len();
                    if dist < (vfx_spheres[i].radius + vfx_spheres[j].radius) * 0.78 {
                        cluster_cnt += 1;
                        cluster_int += vfx_spheres[j].em_int * vfx_spheres[j].opacity;
                        names.push(vfx_spheres[j].id.clone());
                    }
                }
                if cluster_cnt > peak_overdraw_layers || (cluster_cnt == peak_overdraw_layers && cluster_int > peak_additive_intensity) {
                    peak_overdraw_layers = cluster_cnt;
                    peak_additive_intensity = cluster_int;
                    peak_overdraw_t = t;
                    overdraw_culprits = names;
                }
            }

            // Check camera / character silhouette occlusion using alpha-weighted 16x16 transmittance grid
            // (eliminates false 100% AABB occlusion on flat ground rings y=0.05 and narrow frontal additive beams!)
            if has_char {
                if let Some((cx0, cy0, cx1, cy1, cz)) = project_aabb_ndc(char_min, char_max, &vp) {
                    const G: usize = 16;
                    let char_w = (cx1 - cx0).max(0.01);
                    let char_h_ndc = (cy1 - cy0).max(0.01);
                    let char_h = (char_max.y - char_min.y).max(0.5);
                    let mut trans = [1.0f32; G * G];
                    let mut occ_ids = Vec::new();
                    for vs in &vfx_spheres {
                        if vs.opacity < 0.25 && !vs.is_add { continue; }
                        let dx = (vs.mx.x - vs.mn.x).max(0.01);
                        let dy = (vs.mx.y - vs.mn.y).max(0.01);
                        let dz = (vs.mx.z - vs.mn.z).max(0.01);
                        let horiz = dx.max(dz);
                        let kl = vs.kind.to_lowercase();
                        // Exclude flat ground rings, shockwaves, runes & floor decals (e.g. y=0.05)
                        let is_ground_flat = (dy < horiz * 0.30 && vs.mx.y <= char_min.y + char_h * 0.35)
                            || (vs.center.y <= char_min.y + char_h * 0.20 && dy <= char_h * 0.28);
                        if is_ground_flat
                            || matches!(kl.as_str(), "vfx_ground_crack" | "vfx_ground_veins" | "vfx_sigil")
                            || (matches!(kl.as_str(), "vfx_ring" | "vfx_shockwave" | "torus" | "ring" | "disc" | "plane" | "quad")
                                && vs.mx.y <= char_min.y + char_h * 0.38)
                        {
                            continue;
                        }
                        // Alpha-weighted blocking factor: additive light only partially washes out silhouette
                        let alpha_block = if vs.is_add {
                            (vs.opacity.min(1.0) * (vs.em_int / 8.0).clamp(0.08, 0.38)).clamp(0.0, 0.38)
                        } else {
                            vs.opacity.clamp(0.0, 1.0)
                        };
                        if alpha_block < 0.04 { continue; }

                        let mut hit_cells = [false; G * G];
                        let mut hit_count = 0usize;
                        if let Some(bi) = vs.built_idx {
                            let (_, m, wm) = &built[bi];
                            let n_tris = m.indices.len() / 3;
                            let step = (n_tris / 256).max(1);
                            let proj_pt = |p: [f32; 3]| -> Option<(f32, f32, f32)> {
                                let wp = wm.transform_point(Vec3::from_arr(p));
                                let x = vp.m[0]*wp.x + vp.m[4]*wp.y + vp.m[8]*wp.z + vp.m[12];
                                let y = vp.m[1]*wp.x + vp.m[5]*wp.y + vp.m[9]*wp.z + vp.m[13];
                                let w = vp.m[3]*wp.x + vp.m[7]*wp.y + vp.m[11]*wp.z + vp.m[15];
                                if w > 0.05 { Some((x / w, y / w, w)) } else { None }
                            };
                            for ti in (0..n_tris).step_by(step) {
                                let i0 = m.indices[ti * 3] as usize;
                                let i1 = m.indices[ti * 3 + 1] as usize;
                                let i2 = m.indices[ti * 3 + 2] as usize;
                                let (Some(a), Some(b), Some(c)) = (proj_pt(m.positions[i0]), proj_pt(m.positions[i1]), proj_pt(m.positions[i2])) else { continue; };
                                let tri_z = (a.2 + b.2 + c.2) * (1.0 / 3.0);
                                // Only triangles strictly in front of or wrapping the front half of the character occlude it
                                if tri_z > cz + 0.30 { continue; }
                                let gx0 = (((a.0.min(b.0).min(c.0) - cx0) / char_w) * G as f32).floor() as i32;
                                let gx1 = (((a.0.max(b.0).max(c.0) - cx0) / char_w) * G as f32).ceil() as i32;
                                let gy0 = (((a.1.min(b.1).min(c.1) - cy0) / char_h_ndc) * G as f32).floor() as i32;
                                let gy1 = (((a.1.max(b.1).max(c.1) - cy0) / char_h_ndc) * G as f32).ceil() as i32;
                                if gx1 < 0 || gx0 >= G as i32 || gy1 < 0 || gy0 >= G as i32 { continue; }
                                let ux0 = gx0.clamp(0, G as i32 - 1) as usize;
                                let ux1 = gx1.clamp(0, G as i32 - 1) as usize;
                                let uy0 = gy0.clamp(0, G as i32 - 1) as usize;
                                let uy1 = gy1.clamp(0, G as i32 - 1) as usize;
                                let denom = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
                                for py in uy0..=uy1 {
                                    let ny = cy0 + ((py as f32 + 0.5) / G as f32) * char_h_ndc;
                                    for px in ux0..=ux1 {
                                        let idx = py * G + px;
                                        if hit_cells[idx] { continue; }
                                        let nx = cx0 + ((px as f32 + 0.5) / G as f32) * char_w;
                                        let inside = if denom.abs() < 1e-6 {
                                            true
                                        } else {
                                            let w0 = ((b.1 - c.1) * (nx - c.0) + (c.0 - b.0) * (ny - c.1)) / denom;
                                            let w1 = ((c.1 - a.1) * (nx - c.0) + (a.0 - c.0) * (ny - c.1)) / denom;
                                            w0 >= -0.05 && w1 >= -0.05 && (1.0 - w0 - w1) >= -0.05
                                        };
                                        if inside {
                                            hit_cells[idx] = true;
                                            hit_count += 1;
                                        }
                                    }
                                }
                            }
                        } else if let Some((vx0, vy0, vx1, vy1, vz)) = project_aabb_ndc(vs.mn, vs.mx, &vp) {
                            // Emitters (sparse particles): fill cell grid weighted down by sparse particle density
                            if vz <= cz + vs.radius * 0.75 {
                                let ux0 = (((vx0 - cx0) / char_w) * G as f32).floor().clamp(0.0, (G - 1) as f32) as usize;
                                let ux1 = (((vx1 - cx0) / char_w) * G as f32).ceil().clamp(0.0, (G - 1) as f32) as usize;
                                let uy0 = (((vy0 - cy0) / char_h_ndc) * G as f32).floor().clamp(0.0, (G - 1) as f32) as usize;
                                let uy1 = (((vy1 - cy0) / char_h_ndc) * G as f32).ceil().clamp(0.0, (G - 1) as f32) as usize;
                                for py in uy0..=uy1 {
                                    for px in ux0..=ux1 {
                                        hit_cells[py * G + px] = true;
                                        hit_count += 1;
                                    }
                                }
                            }
                        }

                        let layer_block = if vs.built_idx.is_none() { alpha_block * 0.25 } else { alpha_block };
                        if hit_count > 0 {
                            for ci in 0..(G * G) {
                                if hit_cells[ci] {
                                    trans[ci] *= 1.0 - layer_block;
                                }
                            }
                            let eff_occ = (hit_count as f32 / (G * G) as f32) * layer_block;
                            if eff_occ > 0.10 {
                                occ_ids.push(vs.id.clone());
                            }
                        }
                    }
                    let occ_mean: f32 = trans.iter().map(|&tr| 1.0 - tr).sum::<f32>() / (G * G) as f32;
                    let pct = (occ_mean.clamp(0.0, 1.0) * 100.0).round();
                    if pct > max_occlusion_pct {
                        max_occlusion_pct = pct;
                        occlusion_t = t;
                        occlusion_culprits = occ_ids;
                    }
                }
            }

            // Track rig limb max extension for pose-vs-VFX sync check
            if let Some(rig) = self.state.rigs.values().next() {
                let (poses, _, _) = rig.compute_pose_matrices(clip_opt, t);
                let root_pos = poses.first().map(|m| m.transform_point(Vec3::ZERO)).unwrap_or(Vec3::ZERO);
                for (bi, b) in rig.bones.iter().enumerate() {
                    let low = b.name.to_lowercase();
                    if low.contains("arm") || low.contains("hand") || low.contains("leg") || low.contains("foot") {
                        let wp = poses[bi].transform_point(Vec3::ZERO);
                        let ext = (wp - root_pos).len() + (wp.z - root_pos.z).abs() * 0.8;
                        if ext < limb_min_score { limb_min_score = ext; }
                        if ext > limb_peak_score {
                            limb_peak_score = ext;
                            limb_peak_t = t;
                            limb_peak_name = b.name.clone();
                        }
                    }
                }
            }
        }

        // Also factor clip VFX/Hit/Impact events into vfx_peak_t if no geometry energy varied
        if let Some(c) = clip_opt {
            for ev in &c.events {
                if matches!(ev.name.to_lowercase().as_str(), "hit" | "cast" | "impact_frame" | "spawn_vfx" | "expand") {
                    if vfx_peak_score <= 0.05 {
                        vfx_peak_t = ev.time;
                        vfx_peak_score = 1.0;
                    }
                }
            }
        }

        let whiteout_risk = (peak_overdraw_layers >= 4 && peak_additive_intensity >= 5.5) || peak_additive_intensity >= 9.5;
        if whiteout_risk {
            warnings.push(format!(
                "Overdraw / whiteout soup at t={:.2}s: {} overlapping additive layers (sum_intensity={:.1}): {:?}",
                peak_overdraw_t, peak_overdraw_layers, peak_additive_intensity, overdraw_culprits
            ));
            fixes.push("Reduce additive emissive_intensity (`mat <id> ei=1.2 o=0.55`) or switch secondary layers to `blend=alpha`.".into());
        }

        let mut pose_vfx_desync_s = 0.0f32;
        let mut desync_detected = false;
        let has_combat_limb_motion = limb_peak_score > 0.0
            && (limb_peak_score - limb_min_score) > 0.14 * self.studs_scale().max(1.0)
            && !clip_opt.map(|c| c.name.eq_ignore_ascii_case("idle")).unwrap_or(false);
        if has_combat_limb_motion && vfx_peak_score > 0.0 {
            pose_vfx_desync_s = ((vfx_peak_t - limb_peak_t) * 1000.0).round() / 1000.0;
            if pose_vfx_desync_s.abs() > 0.12 {
                desync_detected = true;
                let dir = if pose_vfx_desync_s > 0.0 { "after" } else { "before" };
                warnings.push(format!(
                    "Pose vs VFX desync: VFX peaks at t={:.2}s ({:.2}s {} '{}' max extension at t={:.2}s)",
                    vfx_peak_t, pose_vfx_desync_s.abs(), dir, limb_peak_name, limb_peak_t
                ));
                fixes.push(format!("Shift VFX keyframes/events to t={:.2}s to lock impact onto '{}' extension.", limb_peak_t, limb_peak_name));
            }
        }

        let silhouette_blocked = max_occlusion_pct >= 55.0;
        if silhouette_blocked {
            warnings.push(format!(
                "Character silhouette occluded {:.0}% at t={:.2}s by {:?}",
                max_occlusion_pct, occlusion_t, occlusion_culprits
            ));
            fixes.push("Lower aura opacity (`o=0.32`), offset VFX forward from character center, or reduce shell radius.".into());
        }

        // 3. Audit Flipbooks (active VfxStacks + external flipbook_paths + img: sprites in scene)
        let mut flipbook_reports: Vec<Value> = Vec::new();
        for (sid, stack) in &self.state.vfx_stacks {
            let (w, h, rgba) = render_vfx_flipbook_rgba_ex(stack, 4, 4, 32, stack.duration, FlipbookMode::NeutralRgba);
            let rep = inspect_flipbook_rgba(&format!("stack:{}", sid), &rgba, w, h, 4, 4);
            if rep["clean"].as_bool() == Some(false) {
                warnings.push(format!(
                    "Flipbook stack '{}' has empty_frames={:?}, dirty_alpha_border={:?}",
                    sid, rep["empty_frames"], rep["dirty_alpha_border_frames"]
                ));
                fixes.push(format!("Re-export '{}' with `style=anime_sakuga` or ensure layer dur covers full stack duration.", sid));
            }
            flipbook_reports.push(rep);
        }
        // Collect (path, (cols, rows)): single sprites default to 1x1; only flipbook=CxR or explicit flipbook_paths use NxN!
        let mut checked_specs: Vec<(String, Option<(u32, u32)>)> = Vec::new();
        let parse_grid = |s: &str| -> Option<(u32, u32)> {
            let clean = s.to_lowercase();
            let (a, b) = clean.split_once('x')?;
            let c: u32 = a.trim().parse().ok()?;
            let r: u32 = b.trim().parse().ok()?;
            if c >= 1 && r >= 1 && c <= 16 && r <= 16 { Some((c, r)) } else { None }
        };
        for fp in flipbook_paths {
            if !checked_specs.iter().any(|(p, _)| p == fp) {
                checked_specs.push((fp.clone(), None)); // explicit flipbook_paths -> auto 4x4 if square >=256
            }
        }
        for mat in self.state.materials.values() {
            if let Some(ref vid) = mat.vfx {
                if let Some(rest) = vid.strip_prefix("img:") {
                    let mut parts = rest.split(',');
                    let clean = parts.next().unwrap_or(rest).trim().to_string();
                    let mut grid = (1u32, 1u32);
                    for kv in parts {
                        if let Some((k, v)) = kv.split_once('=') {
                            if matches!(k.trim().to_lowercase().as_str(), "fb" | "flipbook" | "grid") {
                                if let Some(g) = parse_grid(v) { grid = g; }
                            }
                        }
                    }
                    if !checked_specs.iter().any(|(p, _)| p == &clean) {
                        checked_specs.push((clean, Some(grid)));
                    }
                }
            }
        }
        for (fp, explicit_grid) in &checked_specs {
            let resolved_path = {
                let p = std::path::Path::new(fp);
                if p.exists() {
                    p.to_path_buf()
                } else if let Some(ws) = workspace_root.filter(|s| !s.trim().is_empty()) {
                    let joined = std::path::Path::new(ws).join(p);
                    if joined.exists() { joined } else { p.to_path_buf() }
                } else {
                    p.to_path_buf()
                }
            };
            match std::fs::read(&resolved_path) {
                Ok(bytes) => {
                    if let Some((w, h, rgba)) = decode_image_rgba(&bytes) {
                        let (cols, rows) = explicit_grid.unwrap_or_else(|| if w == h && w >= 256 { (4, 4) } else { (1, 1) });
                        let rep = inspect_flipbook_rgba(fp, &rgba, w, h, cols, rows);
                        if rep["clean"].as_bool() == Some(false) {
                            warnings.push(format!(
                                "Sprite/Flipbook '{}' ({}x{}) has empty_frames={:?}, dirty_alpha_border={:?}",
                                fp, cols, rows, rep["empty_frames"], rep["dirty_alpha_border_frames"]
                            ));
                            fixes.push(format!("Run `prep_vfx` on '{}' to clean alpha borders and verify {}x{} cells.", fp, cols, rows));
                        }
                        flipbook_reports.push(rep);
                    } else {
                        warnings.push(format!("Cannot decode image '{}'", fp));
                    }
                }
                Err(_) => warnings.push(format!("Missing sprite/flipbook file '{}'", fp)),
            }
        }

        // 5. P3 Checks: leaked_at_t0, dangling_key_target, impact_frame_sync
        let mut leaked_at_t0: Vec<String> = Vec::new();
        for o in &self.state.objects {
            if !o.visible || o.is_ref { continue; }
            let mat = self.state.materials.get(&o.material);
            let is_vfx = is_vfx_obj(&o.kind) || mat.map(|mt| mt.blend == "add" || mt.vfx.is_some()).unwrap_or(false);
            if !is_vfx { continue; }
            let id_low = o.id.to_lowercase();
            let is_charge_kind = matches!(o.kind.as_str(), "vfx_orb" | "vfx_ribbon");
            let is_discharge_kind = matches!(
                o.kind.as_str(),
                "vfx_beam" | "vfx_lightning" | "vfx_burst" | "vfx_ring" | "slash" | "beam"
            ) || (!is_charge_kind && ["fire", "beam", "cannon", "burst", "impact", "blast", "bolt", "shock", "explode", "slash", "wave", "flash", "hit", "discharge"]
                .iter()
                .any(|kw| id_low.contains(kw)));
            let has_late_onset = !is_charge_kind && clip_opt.map(|c| {
                c.tracks.iter().any(|tr| {
                    tr.target == o.id
                        && matches!(tr.prop.as_str(), "opacity" | "scale" | "width")
                        && tr.keys.iter().any(|k| k.time > 0.05)
                })
            }).unwrap_or(false);
            if !is_discharge_kind && !has_late_onset { continue; }
            let op0 = if let Some(mt) = mat {
                self.resolved_object_mat_at(o, mt, 0.0).2
            } else {
                1.0
            };
            if op0 > 0.01 {
                leaked_at_t0.push(o.id.clone());
            }
        }
        if !leaked_at_t0.is_empty() {
            warnings.push(format!(
                "leaked_at_t0: discharge/impact VFX visible at t=0 (opacity > 0.01): {:?}",
                leaked_at_t0
            ));
            let first_id = &leaked_at_t0[0];
            fixes.push(format!(
                "Hide discharge VFX at t=0: `key {} opacity 0 0 ease=step` (or use wildcard/group).",
                first_id
            ));
        }

        let mut dangling_key_target: Vec<String> = Vec::new();
        if let Some(c) = clip_opt {
            for tr in &c.tracks {
                let tgt = tr.target.as_str();
                if tgt == "cam" { continue; }
                let exists = if let Some(mid) = tgt.strip_prefix("mat:") {
                    self.state.materials.contains_key(mid)
                } else if let Some(lid) = tgt.strip_prefix("light:") {
                    self.state.lights.iter().any(|l| l.id == lid)
                } else if let Some((rid, bname)) = tgt.split_once(':') {
                    self.state.rigs.get(rid).map(|r| {
                        let norm = bname.replace(' ', "").to_lowercase();
                        r.bones.iter().any(|b| b.name == bname || b.name.replace(' ', "").to_lowercase() == norm)
                    }).unwrap_or(false)
                } else {
                    self.state.objects.iter().any(|o| o.id == tgt)
                        || self.state.emitters.iter().any(|e| e.id == tgt)
                        || self.state.sockets.iter().any(|s| s.id == tgt)
                };
                if !exists && !dangling_key_target.iter().any(|d| d == tgt) {
                    dangling_key_target.push(tgt.to_string());
                }
            }
        }
        if !dangling_key_target.is_empty() {
            warnings.push(format!(
                "dangling_key_target: animation tracks reference non-existent scene IDs: {:?}",
                dangling_key_target
            ));
            fixes.push("Remove stale tracks (`key del <id> ...`) or verify object/bone spelling before export.".into());
        }

        let mut impact_issues: Vec<Value> = Vec::new();
        if let Some(c) = clip_opt {
            let marker_times: Vec<f32> = c.events.iter()
                .filter(|ev| {
                    let nl = ev.name.to_lowercase();
                    nl != "impact_frame" && nl != "cam_fov" && nl != "cam_shake"
                })
                .map(|ev| ev.time)
                .collect();
            for ev in &c.events {
                if !ev.name.eq_ignore_ascii_case("impact_frame") { continue; }
                let idur = ev.arg.split(',').nth(1).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.065);
                let too_long = idur > 0.12;
                let mut best_ref_t = vfx_peak_t;
                let mut best_delta = if vfx_peak_score > 0.0 { (ev.time - vfx_peak_t).abs() } else { 0.0 };
                for &mt in &marker_times {
                    let d = (ev.time - mt).abs();
                    if vfx_peak_score <= 0.0 || d < best_delta {
                        best_delta = d;
                        best_ref_t = mt;
                    }
                }
                let desynced = (vfx_peak_score > 0.0 || !marker_times.is_empty()) && best_delta > 0.08;
                if too_long {
                    warnings.push(format!(
                        "impact_frame_sync: impact_frame at t={:.2}s lasts {:.3}s (> 0.12s feels sluggish)",
                        ev.time, idur
                    ));
                    fixes.push(format!("Tighten impact_frame duration to 0.05-0.08s: `event {} {:.2} impact_frame #ffffff,0.065`.", c.name, ev.time));
                }
                if desynced {
                    warnings.push(format!(
                        "impact_frame_sync: impact_frame at t={:.2}s is offset by {:.2}s from nearest marker/VFX peak at t={:.2}s",
                        ev.time, best_delta, best_ref_t
                    ));
                    fixes.push(format!("Align impact_frame to t={:.2}s so flash hits on impact peak.", best_ref_t));
                }
                if too_long || desynced {
                    impact_issues.push(json!({
                        "time": (ev.time * 1000.0).round() / 1000.0,
                        "duration": (idur * 1000.0).round() / 1000.0,
                        "too_long": too_long,
                        "desynced": desynced,
                        "nearest_peak_t": (best_ref_t * 1000.0).round() / 1000.0,
                        "delta_s": (best_delta * 1000.0).round() / 1000.0
                    }));
                }
            }
        }

        json!({
            "ok": warnings.is_empty(),
            "clip": self.state.timeline.active_clip,
            "duration": dur,
            "samples": n_samples,
            "overdraw": {
                "whiteout_risk": whiteout_risk,
                "peak_layers": peak_overdraw_layers,
                "peak_additive_intensity": (peak_additive_intensity * 100.0).round() / 100.0,
                "peak_time": (peak_overdraw_t * 1000.0).round() / 1000.0,
                "culprits": overdraw_culprits
            },
            "pose_vfx_sync": {
                "desync_detected": desync_detected,
                "limb": limb_peak_name,
                "limb_peak_t": (limb_peak_t * 1000.0).round() / 1000.0,
                "vfx_peak_t": (vfx_peak_t * 1000.0).round() / 1000.0,
                "delta_s": pose_vfx_desync_s
            },
            "camera_occlusion": {
                "silhouette_blocked": silhouette_blocked,
                "max_occlusion_pct": max_occlusion_pct,
                "peak_time": (occlusion_t * 1000.0).round() / 1000.0,
                "culprits": occlusion_culprits
            },
            "leaked_at_t0": leaked_at_t0,
            "dangling_key_target": dangling_key_target,
            "impact_frame_sync": {
                "ok": impact_issues.is_empty(),
                "issues": impact_issues
            },
            "flipbooks": flipbook_reports,
            "warnings": warnings,
            "fixes": fixes
        })
    }

    /// 1-call automatic VFX repair (`auto_fix=true`): strips dangling keys, hides `leaked_at_t0`
    /// discharge primitives until fire time, dials back whiteout additive overdraw, and tightens
    /// sluggish `impact_frame` durations — cutting multi-turn AI debug loops to a single call.
    pub fn auto_fix_vfx(&mut self) -> Vec<String> {
        let mut applied: Vec<String> = Vec::new();
        let audit = self.audit_vfx_ex(12, &[], None);

        // 1. Remove dangling key targets in active clip
        if let Some(dangling) = audit["dangling_key_target"].as_array() {
            let bad: Vec<String> = dangling.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
            if !bad.is_empty() {
                let cname = self.state.timeline.active_clip.clone();
                if let Some(clip) = self.state.clips.get_mut(&cname) {
                    let before = clip.tracks.len();
                    clip.tracks.retain(|tr| !bad.iter().any(|b| b == &tr.target));
                    let removed = before - clip.tracks.len();
                    if removed > 0 {
                        applied.push(format!("Removed {} dangling animation track(s): {:?}", removed, bad));
                    }
                }
            }
        }

        // 2. Fix leaked_at_t0 discharge primitives by gating opacity=0 at t=0 and revealing at fire/peak time
        if let Some(leaked) = audit["leaked_at_t0"].as_array() {
            let ids: Vec<String> = leaked.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
            if !ids.is_empty() {
                let fire_t = self.active_clip()
                    .and_then(|c| c.events.iter().find(|e| e.time > 0.05).map(|e| e.time))
                    .unwrap_or_else(|| (self.state.timeline.duration * 0.35).clamp(0.18, 0.55));
                let mut cmds = String::new();
                for id in &ids {
                    cmds.push_str(&format!(
                        "key {} opacity 0 0 step; key {} opacity {:.3} 1.0 expo_out\n",
                        id, id, fire_t
                    ));
                }
                let _ = self.exec(&cmds);
                applied.push(format!("Gated {} leaked_at_t0 VFX object(s) until t={:.2}s: {:?}", ids.len(), fire_t, ids));
            }
        }

        // 3. Dial back additive overdraw / whiteout soup culprits
        if audit["overdraw"]["whiteout_risk"].as_bool() == Some(true) {
            if let Some(culprits) = audit["overdraw"]["culprits"].as_array() {
                let mut toned = Vec::new();
                for oid in culprits.iter().filter_map(|v| v.as_str()) {
                    if let Some(mat_id) = self.state.objects.iter().find(|o| o.id == oid).map(|o| o.material.clone()) {
                        if let Some(md) = self.state.materials.get_mut(&mat_id) {
                            if md.emissive_intensity > 1.35 {
                                md.emissive_intensity = (md.emissive_intensity * 0.68).max(1.2);
                                md.bloom = (md.bloom * 0.72).min(0.65);
                                toned.push(mat_id);
                            }
                        }
                    }
                }
                if !toned.is_empty() {
                    self.state.version += 1;
                    applied.push(format!("Reduced additive intensity/bloom on {} material(s) to clear whiteout", toned.len()));
                }
            }
        }

        // 4. Tighten sluggish impact_frame durations (> 0.12s -> 0.065s)
        let cname = self.state.timeline.active_clip.clone();
        if let Some(clip) = self.state.clips.get_mut(&cname) {
            let mut fixed_if = 0usize;
            for ev in &mut clip.events {
                if ev.name.eq_ignore_ascii_case("impact_frame") {
                    let parts: Vec<&str> = ev.arg.split(',').collect();
                    let dur = parts.get(1).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.065);
                    if dur > 0.12 {
                        let col = parts.first().map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("#ffffff");
                        ev.arg = format!("{},0.065", col);
                        fixed_if += 1;
                    }
                }
            }
            if fixed_if > 0 {
                self.state.version += 1;
                applied.push(format!("Tightened {} sluggish impact_frame(s) to 0.065s", fixed_if));
            }
        }

        applied
    }
}
