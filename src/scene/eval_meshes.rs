use std::collections::HashMap;
use std::sync::Arc;

use crate::anim::AnimClip;
use crate::math::{quat_to_euler_deg, Mat4, Vec3};
use crate::mesh::{compute_morph_deltas, displace_vfx_mesh_at_time, make_vfx_ribbon, Mesh};
use crate::rig::{apply_skinning_world, RigDef};
use super::{SceneEngine, SceneObject};
use super::eval::{parse_vec3, sample_prefixed_prop};

impl SceneEngine {
    pub(crate) fn solve_all_rigs_at<'a>(
        &'a self,
        t: f32,
        clip: Option<&AnimClip>,
        obj_map: &HashMap<&'a str, &'a SceneObject>,
    ) -> (HashMap<&'a str, Vec<Mat4>>, HashMap<&'a str, Vec<Mat4>>) {
        let mut rig_skins: HashMap<&'a str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut rig_world_poses: HashMap<&'a str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut look_targets_by_rig: HashMap<&'a str, HashMap<String, Vec3>> = HashMap::new();
        let mut has_dynamic_ik = false;

        for (rid, rig) in &self.state.rigs {
            let mut look_targets: HashMap<String, Vec3> = HashMap::new();
            for la in &rig.look_ats {
                if let Some(rest) = la.target.strip_prefix('@') {
                    look_targets.insert(la.target.clone(), Vec3::from_arr(parse_vec3(rest)));
                } else if let Some(wp) = self.resolve_anchor_world_pos_at(&la.target, t) {
                    look_targets.insert(la.target.clone(), wp);
                }
            }
            if rig.ik_chains.iter().any(|ik| ik.target_ref.is_some()) {
                has_dynamic_ik = true;
            }
            let (world_pose, _, skin_mats) = rig.compute_pose_matrices_with_targets(clip, t, &look_targets);
            rig_world_poses.insert(rid.as_str(), world_pose);
            rig_skins.insert(rid.as_str(), skin_mats);
            look_targets_by_rig.insert(rid.as_str(), look_targets);
        }

        if has_dynamic_ik {
            let pass1_poses = rig_world_poses.clone();
            for (rid, rig) in &self.state.rigs {
                if !rig.ik_chains.iter().any(|ik| ik.target_ref.is_some()) {
                    continue;
                }
                let mut ik_targets: HashMap<String, Vec3> = HashMap::new();
                for ik in &rig.ik_chains {
                    if let Some(ref tref) = ik.target_ref {
                        let off = Vec3::from_arr(ik.target_offset);
                        let resolved = if let Some((trid, tbname)) = tref.split_once(':') {
                            self.state.rigs.get(trid).and_then(|trig| {
                                trig.bone_index(tbname).and_then(|bi| {
                                    pass1_poses.get(trid).and_then(|ps| ps.get(bi)).map(|m| m.transform_point(off))
                                })
                            })
                        } else if let Some(sk) = self.state.sockets.iter().find(|s| s.id == *tref) {
                            let local = Vec3::from_arr(sk.pos) + off;
                            let base_m = if let Some(ref spar) = sk.parent {
                                if let Some((trid, tbname)) = spar.split_once(':') {
                                    self.state.rigs.get(trid).and_then(|trig| {
                                        trig.bone_index(tbname).and_then(|bi| {
                                            pass1_poses.get(trid).and_then(|ps| ps.get(bi)).copied()
                                        })
                                    }).unwrap_or_else(Mat4::identity)
                                } else if obj_map.contains_key(spar.as_str()) {
                                    self.world_matrix_with_map(spar, t, clip, obj_map, Some(&pass1_poses))
                                } else {
                                    Mat4::identity()
                                }
                            } else {
                                Mat4::identity()
                            };
                            Some(base_m.transform_point(local))
                        } else if obj_map.contains_key(tref.as_str()) {
                            let wm = self.world_matrix_with_map(tref, t, clip, obj_map, Some(&pass1_poses));
                            Some(wm.transform_point(off))
                        } else {
                            None
                        };
                        if let Some(wp) = resolved {
                            ik_targets.insert(ik.id.clone(), wp);
                        }
                    }
                }
                if !ik_targets.is_empty() {
                    let empty_lt = HashMap::new();
                    let lt = look_targets_by_rig.get(rid.as_str()).unwrap_or(&empty_lt);
                    let (world_pose, _, skin_mats) = rig.compute_pose_matrices_ex(clip, t, lt, &ik_targets);
                    rig_world_poses.insert(rid.as_str(), world_pose);
                    rig_skins.insert(rid.as_str(), skin_mats);
                }
            }
        }
        (rig_world_poses, rig_skins)
    }

    pub fn build_all_meshes_at(&self, t: f32) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        let has_springs = self.state.rigs.values().any(|r| !r.springs.is_empty());
        let nla_clip = self.synthesize_nla_clip_at(t, has_springs);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let obj_map: HashMap<&str, &SceneObject> =
            self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let (rig_world_poses, rig_skins) = self.solve_all_rigs_at(t, clip, &obj_map);
        let mut obj_to_rig: HashMap<&str, &RigDef> = HashMap::new();
        for rig in self.state.rigs.values() {
            for b in &rig.bindings {
                obj_to_rig.insert(b.as_str(), rig);
            }
        }
        let cur_t_ms = (t.max(0.0) * 1000.0).round() as u32;
        let mut trail_pose_cache: HashMap<(&str, u32), Vec<Mat4>> = HashMap::new();
        for (&rid, poses) in &rig_world_poses {
            trail_pose_cache.insert((rid, cur_t_ms), poses.clone());
        }
        let mut out = Vec::with_capacity(self.state.objects.len());
        for obj in &self.state.objects {
            if !obj.visible || obj.is_local_helper() || self.is_object_hidden_by_opacity_at(obj, t) { continue; }
            // Time-evaluated Roblox anime VFX primitives (vfx_beam, vfx_trail, vfx_lightning, vfx_ring, vfx_burst, vfx_ribbon)
            if obj.kind == "vfx_beam" {
                let w_ov = clip.and_then(|c| c.sample_target(&obj.id, "width", t));
                let m = Arc::new(crate::mesh::make_vfx_beam_ex(&obj.params, t, w_ov));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if obj.kind == "vfx_lightning" {
                let w_ov = clip.and_then(|c| c.sample_target(&obj.id, "width", t));
                let m = Arc::new(crate::mesh::make_vfx_lightning_ex(&obj.params, t, w_ov));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if obj.kind == "vfx_burst" {
                let m = Arc::new(crate::mesh::make_vfx_burst(&obj.params, t));
                if !m.positions.is_empty() {
                    let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                    out.push((obj, m, wm));
                }
                continue;
            }
            if matches!(
                obj.kind.as_str(),
                "vfx_mesh_slash" | "vfx_crescent" | "vfx_tornado" | "vfx_vortex_cone" | "vfx_pillar" | "vfx_mesh"
            ) || (obj.kind == "vfx_dome" && obj.params.iter().any(|p| p.starts_with("uv_scroll=") || p.starts_with("r=") || p.starts_with("erode=")))
            {
                // Support `vfx_mesh <id> src=<path.glb|fbx|obj>` OR `mesh=<obj_id>` (custom Blender/scene VFX mesh with live UV scroll & alpha erosion!)
                let custom_vfx_mesh: Option<Mesh> = if obj.kind == "vfx_mesh" {
                    let uv_scroll = obj.params.iter()
                        .find_map(|p| p.split_once('=').filter(|(k, _)| matches!(k.to_lowercase().as_str(), "uv_scroll" | "tex_speed" | "scroll")).and_then(|(_, v)| v.parse::<f32>().ok()))
                        .unwrap_or(1.5);
                    let erode = obj.params.iter()
                        .find_map(|p| p.split_once('=').filter(|(k, _)| matches!(k.to_lowercase().as_str(), "erode" | "alpha_cut" | "dissolve")).and_then(|(_, v)| v.parse::<f32>().ok()))
                        .unwrap_or(0.0);
                    let src_ref = obj.params.iter().find_map(|p| p.strip_prefix("src=").or_else(|| p.strip_prefix("file=")));
                    let mesh_obj_ref = obj.params.iter().find_map(|p| p.strip_prefix("obj=").or_else(|| p.strip_prefix("from=")));
                    if let Some(mref) = mesh_obj_ref.and_then(|id| obj_map.get(id).copied()) {
                        let mut cm = (*self.get_object_mesh(mref)).clone();
                        crate::mesh::apply_vfx_uv_and_erosion(&mut cm, uv_scroll, erode, t);
                        Some(cm)
                    } else if let Some(spath) = src_ref {
                        let scale = obj.params.iter()
                            .find_map(|p| p.split_once('=').filter(|(k, _)| matches!(k.to_lowercase().as_str(), "s" | "scale")).and_then(|(_, v)| v.parse::<f32>().ok()))
                            .unwrap_or(1.0);
                        std::fs::read(spath).ok().and_then(|bytes| {
                            let ext = std::path::Path::new(spath).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                            let loaded = match ext.as_str() {
                                "glb" => crate::mesh::import_glb_scene(&bytes, &obj.id, scale).ok().map(|sc| {
                                    let mut acc = Mesh::new();
                                    for o in sc.objects { acc.merge(&o.mesh); }
                                    acc
                                }),
                                "fbx" => crate::mesh::import_fbx_scene(&bytes, &obj.id, scale).ok().map(|sc| {
                                    let mut acc = Mesh::new();
                                    for o in sc.objects { acc.merge(&o.mesh); }
                                    acc
                                }),
                                "obj" => std::str::from_utf8(&bytes).ok().map(|s| {
                                    let mut m = Mesh::from_obj(s);
                                    if (scale - 1.0).abs() > 1e-5 { for p in &mut m.positions { p[0] *= scale; p[1] *= scale; p[2] *= scale; } }
                                    m
                                }),
                                _ => None,
                            };
                            loaded.map(|mut cm| {
                                crate::mesh::apply_vfx_uv_and_erosion(&mut cm, uv_scroll, erode, t);
                                cm
                            })
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                let m = Arc::new(if let Some(cm) = custom_vfx_mesh {
                    cm
                } else {
                    match obj.kind.as_str() {
                        "vfx_mesh_slash" => crate::mesh::make_vfx_mesh_slash(&obj.params, t),
                        "vfx_crescent" => crate::mesh::make_vfx_crescent(&obj.params, t),
                        "vfx_tornado" => crate::mesh::make_vfx_tornado(&obj.params, t),
                        "vfx_vortex_cone" => crate::mesh::make_vfx_vortex_cone(&obj.params, t),
                        "vfx_pillar" => crate::mesh::make_vfx_pillar(&obj.params, t),
                        "vfx_dome" => crate::mesh::make_vfx_fractured_dome(&obj.params, t),
                        _ => crate::mesh::make_vfx_mesh(&obj.params, t),
                    }
                });
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if matches!(obj.kind.as_str(), "vfx_debris" | "vfx_ground_crack" | "vfx_crater" | "vfx_ground_debris") {
                let t0 = clip.and_then(|c| {
                    c.tracks.iter().find(|tr| tr.target == obj.id && tr.prop == "opacity")
                        .and_then(|tr| tr.keys.iter().find(|k| k.value[0] > 0.01).map(|k| k.time))
                }).unwrap_or(0.0);
                let m = Arc::new(match obj.kind.as_str() {
                    "vfx_debris" => crate::mesh::make_vfx_debris(&obj.params, t, t0),
                    "vfx_crater" => crate::mesh::make_vfx_crater(&obj.params, t, t0),
                    "vfx_ground_debris" => crate::mesh::make_vfx_ground_debris(&obj.params, t, t0),
                    _ => crate::mesh::make_vfx_ground_crack(&obj.params, t, t0),
                });
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if obj.kind == "vfx_ring" && obj.params.iter().any(|p| p.starts_with("expand_from=") || p.starts_with("expand_to=")) {
                let dur = self.state.timeline.duration.max(0.2);
                let (t0, t1) = clip.and_then(|c| {
                    c.tracks.iter().find(|tr| tr.target == obj.id && tr.prop == "opacity").map(|tr| {
                        let s = tr.keys.iter().find(|k| k.value[0] > 0.01).map(|k| k.time).unwrap_or(0.0);
                        let e = tr.keys.iter().rev().find(|k| k.time > s).map(|k| k.time).unwrap_or(dur);
                        (s, (e - s).max(0.05))
                    })
                }).unwrap_or((0.0, dur));
                let m = Arc::new(crate::mesh::make_vfx_ring_animated(&obj.params, (t - t0).max(0.0), t1));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if matches!(obj.kind.as_str(), "vfx_ribbon" | "ribbon")
                && obj.params.iter().any(|p| {
                    p.starts_with("orbit_speed=")
                        || p.starts_with("orbit=")
                        || p.starts_with("taper=")
                        || p.starts_with("turns=")
                        || p.starts_with("speed=")
                        || p.starts_with("h=")
                        || p.starts_with("r_curve=")
                        || p.starts_with("phase=")
                        || p.starts_with("w0=")
                        || p.starts_with("w1=")
                })
            {
                let m = Arc::new(crate::mesh::make_vfx_trail_helix(&obj.params, t));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            // Universal Live Motion-Smear Trail (`motion_trail <id> target=<obj|rig:bone> [t0=0.3 t1=0.6] [window=0.22] [base=0,0,0] [tip=0,1,0] [steps=24] [mode=sweep|full]`)
            if obj.kind == "motion_trail" {
                if self.is_object_hidden_by_opacity_at(obj, t) {
                    continue;
                }
                let target_ref = obj.params.iter().find_map(|p| p.strip_prefix("target="))
                    .or(obj.rig_attach.as_deref())
                    .or(obj.parent.as_deref())
                    .or_else(|| obj.params.first().filter(|p| !p.contains('=')).map(|s| s.as_str()));
                if let Some(tref) = target_ref {
                    let base_pt = obj.params.iter().find_map(|p| p.strip_prefix("base=")).map(|v| Vec3::from_arr(parse_vec3(v))).unwrap_or(Vec3::ZERO);
                    let tip_pt = obj.params.iter().find_map(|p| p.strip_prefix("tip=")).map(|v| Vec3::from_arr(parse_vec3(v))).unwrap_or(Vec3::new(0.0, 1.0, 0.0));
                    let steps = obj.params.iter().find_map(|p| p.strip_prefix("steps=").and_then(|v| v.parse::<usize>().ok())).unwrap_or(20).clamp(4, 96);
                    let window_opt = obj.params.iter().find_map(|p| p.strip_prefix("window=").or_else(|| p.strip_prefix("win=")).and_then(|v| v.parse::<f32>().ok()));
                    let t0_opt = obj.params.iter().find_map(|p| p.strip_prefix("t0=").and_then(|v| v.parse::<f32>().ok()));
                    let t1_opt = obj.params.iter().find_map(|p| p.strip_prefix("t1=").and_then(|v| v.parse::<f32>().ok()));
                    let fade_out = obj.params.iter().find_map(|p| p.strip_prefix("fade_out=").or_else(|| p.strip_prefix("fo=")).and_then(|v| v.parse::<f32>().ok()));
                    let mode_full = obj.params.iter().any(|p| p.eq_ignore_ascii_case("mode=full"));
                    let mut trail_fade_alpha = 1.0f32;
                    let (s0, s1) = if mode_full {
                        let a = t0_opt.unwrap_or(0.0).max(0.0);
                        let b = t1_opt.unwrap_or(self.state.timeline.duration.max(a + 0.1)).max(a + 1e-4);
                        let fo = fade_out.unwrap_or(0.18).max(0.0);
                        if t < a - 1e-4 || t > b + fo {
                            (a, a)
                        } else {
                            if t > b && fo > 1e-4 {
                                trail_fade_alpha = (1.0 - (t - b) / fo).clamp(0.0, 1.0).powf(1.4);
                            }
                            (a, b)
                        }
                    } else if let Some(w) = window_opt {
                        let w_clamped = w.max(0.02);
                        let min_t = t0_opt.unwrap_or(0.0).max(0.0);
                        let max_t = t1_opt.unwrap_or(f32::INFINITY);
                        if t < min_t || t > max_t + w_clamped {
                            (min_t, min_t)
                        } else {
                            let start_s = (t - w_clamped).max(min_t);
                            let end_s = t.min(max_t);
                            if t > max_t {
                                trail_fade_alpha = (1.0 - (t - max_t) / w_clamped).clamp(0.0, 1.0).powf(1.3);
                            }
                            (start_s, end_s)
                        }
                    } else if let (Some(a), Some(b)) = (t0_opt, t1_opt) {
                        let fo = fade_out.unwrap_or(0.18).max(0.0);
                        if t < a || t > b + fo {
                            (a, a)
                        } else if t <= b {
                            (a.max(0.0), t.min(b))
                        } else if fo > 1e-4 {
                            // Smooth tail catch-up + alpha dissolve after `t1` (zero frozen ribbon, zero hard pop!)
                            let p = ((t - b) / fo).clamp(0.0, 1.0);
                            trail_fade_alpha = (1.0 - p).powf(1.4);
                            ((a + (b - a) * p * 0.85).max(0.0), b)
                        } else {
                            (a, a)
                        }
                    } else {
                        ((t - 0.22).max(0.0), t)
                    };
                    if s1 - s0 > 1e-4 && trail_fade_alpha > 0.004 {
                        let has_dyn_ik = self.state.rigs.values().any(|r| r.ik_chains.iter().any(|ik| ik.target_ref.is_some()));
                        let mut raw_base = Vec::with_capacity(steps);
                        let mut raw_tip = Vec::with_capacity(steps);
                        for si in 0..steps {
                            let st = s0 + (s1 - s0) * (si as f32 / (steps - 1) as f32);
                            let t_ms = (st.max(0.0) * 1000.0).round() as u32;
                            if has_dyn_ik {
                                let missing = self.state.rigs.keys().any(|rk| !trail_pose_cache.contains_key(&(rk.as_str(), t_ms)));
                                if missing {
                                    let (solved, _) = self.solve_all_rigs_at(st, clip, &obj_map);
                                    for (rk, ps) in solved {
                                        trail_pose_cache.insert((rk, t_ms), ps);
                                    }
                                }
                            }
                            let wm_s = if let Some((rid, bname)) = tref.split_once(':') {
                                self.state.rigs.get_key_value(rid).and_then(|(rk, rig)| {
                                    rig.bone_index(bname).and_then(|bi| {
                                        let poses = trail_pose_cache.entry((rk.as_str(), t_ms)).or_insert_with(|| {
                                            rig.compute_pose_matrices(clip, st).0
                                        });
                                        poses.get(bi).copied()
                                    })
                                }).unwrap_or_else(Mat4::identity)
                            } else {
                                let mut single_rig: HashMap<&str, Vec<Mat4>> = HashMap::new();
                                for (rk, rig) in &self.state.rigs {
                                    let poses = trail_pose_cache.entry((rk.as_str(), t_ms)).or_insert_with(|| {
                                        rig.compute_pose_matrices(clip, st).0
                                    });
                                    single_rig.insert(rk.as_str(), poses.clone());
                                }
                                self.world_matrix_with_map(tref, st, clip, &obj_map, Some(&single_rig))
                            };
                            raw_base.push(wm_s.transform_point(base_pt));
                            raw_tip.push(wm_s.transform_point(tip_pt));
                        }
                        if raw_tip.windows(2).any(|w| (w[1] - w[0]).len_sq() > 1e-5) {
                            let taper = obj.params.iter()
                                .find_map(|p| p.strip_prefix("taper=").and_then(|v| v.parse::<f32>().ok()))
                                .unwrap_or(0.35)
                                .clamp(0.0, 1.0);
                            let mut rib = build_dual_rail_ribbon(&raw_base, &raw_tip, taper);
                            if trail_fade_alpha < 0.999 {
                                for c in &mut rib.colors {
                                    c[3] *= trail_fade_alpha;
                                }
                            }
                            out.push((obj, Arc::new(rib), Mat4::identity()));
                        }
                    }
                }
                continue;
            }
            if obj.kind == "vfx_trail" {
                let has_orbit = obj.params.iter().any(|p| p.to_lowercase().starts_with("orbit="));
                if !has_orbit {
                    let anchor_ref = obj.rig_attach.as_deref()
                        .or(obj.parent.as_deref())
                        .or_else(|| obj.params.iter().find_map(|p| p.strip_prefix("target=")));
                    if let Some(aref) = anchor_ref {
                        let w0 = obj.params.iter().find_map(|p| p.strip_prefix("w0=").or_else(|| p.strip_prefix("w=")).and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.28);
                        let w1 = obj.params.iter().find_map(|p| p.strip_prefix("w1=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.02);
                        let life = obj.params.iter().find_map(|p| p.strip_prefix("life=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.45).clamp(0.05, 3.0);
                        let tex_spd = obj.params.iter().find_map(|p| p.strip_prefix("tex_speed=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(1.2);
                        let steps = 16usize;
                        let mut pts = Vec::with_capacity(steps);
                        for si in 0..steps {
                            let st = (t - life * (1.0 - si as f32 / (steps - 1) as f32)).max(0.0);
                            if let Some(wp) = self.resolve_anchor_world_pos_cached(aref, st, clip, &obj_map, &mut trail_pose_cache) {
                                pts.push(wp + Vec3::from_arr(obj.pos));
                            }
                        }
                        if pts.len() >= 2 && pts.windows(2).any(|w| (w[1] - w[0]).len_sq() > 1e-5) {
                            let rib = crate::mesh::make_vfx_trail_points(&pts, w0, w1, tex_spd, t);
                            out.push((obj, Arc::new(rib), Mat4::identity()));
                            continue;
                        }
                    }
                }
                let m = Arc::new(crate::mesh::make_vfx_trail_helix(&obj.params, t));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            // Dynamic bone/object motion ribbon (`vfx_ribbon <id> <objId|rig:bone> [width] [trail_sec]`)
            if matches!(obj.kind.as_str(), "vfx_ribbon" | "ribbon") {
                if let Some(target_ref) = obj.params.first() {
                    if !target_ref.contains(';') && !target_ref.contains(',') {
                        let width = obj.params.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.45);
                        let trail_dur = obj.params.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.45).clamp(0.05, 3.0);
                        let steps = 16usize;
                        let mut pts = Vec::with_capacity(steps);
                        for si in 0..steps {
                            let st = (t - trail_dur * (1.0 - si as f32 / (steps - 1) as f32)).max(0.0);
                            if let Some(wp) = self.resolve_anchor_world_pos_cached(target_ref, st, clip, &obj_map, &mut trail_pose_cache) {
                                pts.push(wp);
                            }
                        }
                        if pts.len() >= 2 {
                            let mut moved = false;
                            for w in pts.windows(2) {
                                if (w[1] - w[0]).len_sq() > 1e-5 { moved = true; break; }
                            }
                            if moved {
                                let rib = make_vfx_ribbon(&pts, width, 16.0);
                                out.push((obj, Arc::new(rib), Mat4::identity()));
                                continue;
                            }
                        }
                    }
                }
            }
            let mut m = self.get_object_mesh(obj);
            if let Some(mat) = self.state.materials.get(&obj.material) {
                if mat.vfx_disp.abs() > 1e-4 {
                    let mut deformed = (*m).clone();
                    displace_vfx_mesh_at_time(&mut deformed, t, mat.vfx_disp, 4.5);
                    m = Arc::new(deformed);
                }
            }
            if !obj.morphs.is_empty() {
                let mut active_w: Vec<(usize, f32)> = Vec::new();
                for (mi, mp) in obj.morphs.iter().enumerate() {
                    let mut w = clip
                        .and_then(|c| sample_prefixed_prop(c, &obj.id, "morph:", &mp.name, t))
                        .map(|val| val[0])
                        .unwrap_or(mp.weight);
                    for drv in &self.state.drivers {
                        if drv.obj_id == obj.id && drv.morph_name == mp.name {
                            if let Some(rig) = self.state.rigs.get(&drv.rig_id) {
                                if let Some(bi) = rig.bone_index(&drv.bone_name) {
                                    let bname = &rig.bones[bi].name;
                                    let rot = clip
                                        .and_then(|c| c.find_bone_track(&rig.id, bname, "rot"))
                                        .map(|tr| quat_to_euler_deg(tr.sample_quat(clip.map(|c| c.remap_time(t)).unwrap_or(t))))
                                        .unwrap_or(rig.bones[bi].rot);
                                    let ang = rot[(drv.axis as usize).min(2)];
                                    let span = drv.max_deg - drv.min_deg;
                                    let u = if span.abs() > 1e-4 {
                                        ((ang - drv.min_deg) / span).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    w = (w + drv.w0 + (drv.w1 - drv.w0) * u).clamp(0.0, 1.5);
                                }
                            }
                        }
                    }
                    if w.abs() > 1e-4 {
                        active_w.push((mi, w));
                    }
                }
                if !active_w.is_empty() {
                    let mut deformed = (*m).clone();
                    for (mi, w) in active_w {
                        let mp = &obj.morphs[mi];
                        if let Some(ref custom_deltas) = mp.deltas {
                            if custom_deltas.len() == deformed.positions.len() {
                                let eff = w * mp.amount;
                                for (p, d) in deformed.positions.iter_mut().zip(custom_deltas.iter()) {
                                    p[0] += d[0] * eff;
                                    p[1] += d[1] * eff;
                                    p[2] += d[2] * eff;
                                }
                                continue;
                            }
                        }
                        let deltas = compute_morph_deltas(&m, &mp.kind, mp.amount);
                        for (p, d) in deformed.positions.iter_mut().zip(deltas.iter()) {
                            p[0] += d[0] * w;
                            p[1] += d[1] * w;
                            p[2] += d[2] * w;
                        }
                    }
                    deformed.compute_smooth_normals();
                    m = Arc::new(deformed);
                }
            }
            if let Some(&rig) = obj_to_rig.get(obj.id.as_str()) {
                let rest_wm = self.rest_world_matrix_with_map(&obj.id, &obj_map);
                let sw = self.get_skin_weights(obj, &m, rest_wm, rig);
                let skins = &rig_skins[rig.id.as_str()];
                let deformed = apply_skinning_world(&rig.skin_mode, &m, rest_wm, skins, &sw);
                out.push((obj, Arc::new(deformed), Mat4::identity()));
            } else {
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                // Re-project true world-space triplanar UVs when `uv:box_world` is attached as a modifier
                let world_uv_studs = obj.mods.iter().rev().find_map(|raw| {
                    let low = raw.trim().to_ascii_lowercase();
                    let rest = low.strip_prefix("uv:box_world")
                        .or_else(|| low.strip_prefix("uv:triplanar_world"))
                        .or_else(|| low.strip_prefix("uv:world"))?;
                    let mut studs = 10.0f32;
                    for tok in rest.split([',', ' ']).filter(|s| !s.is_empty()) {
                        if let Some((k, v)) = tok.split_once('=') {
                            if matches!(k, "studs" | "tile" | "scale" | "size") {
                                studs = v.parse().unwrap_or(10.0);
                            }
                        } else if let Ok(v) = tok.parse::<f32>() {
                            studs = v;
                        }
                    }
                    Some(studs)
                });
                if let Some(studs) = world_uv_studs {
                    let mut wm_mesh = (*m).clone();
                    wm_mesh.project_uv_world(studs, Some(&wm), self.studs_scale());
                    m = Arc::new(wm_mesh);
                }
                if let Some(insts) = self.state.instance_arrays.get(&obj.id) {
                    if !insts.is_empty() {
                        for inst in insts {
                            let im = wm.mul(Mat4::from_trs(inst.pos, inst.rot, inst.scale));
                            out.push((obj, Arc::clone(&m), im));
                        }
                        continue;
                    }
                }
                out.push((obj, m, wm));
            }
        }
        out
    }
}

/// Catmull-Rom 2x-subdivided dual-rail motion-smear ribbon mesh (`u=0..1` tail->head, `v=0..1` base->tip).
fn catmull_rom_subdiv(pts: &[Vec3], sub: usize) -> Vec<Vec3> {
    let n = pts.len();
    if n < 2 || sub <= 1 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity((n - 1) * sub + 1);
    for i in 0..(n - 1) {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(n - 1)];
        for s in 0..sub {
            let t = s as f32 / sub as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let v = (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                * 0.5;
            out.push(v);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn build_dual_rail_ribbon(base_pts: &[Vec3], tip_pts: &[Vec3], taper: f32) -> Mesh {
    let sb = catmull_rom_subdiv(base_pts, 2);
    let st = catmull_rom_subdiv(tip_pts, 2);
    let n = sb.len().min(st.len());
    let mut m = Mesh::default();
    if n < 2 {
        return m;
    }
    // Arc-length parameterization along the swept curve so fade_u always tapers smoothly
    // from the true visible trailing edge even under expo_out / back_out easing!
    let mut cum_len = vec![0.0f32; n];
    for i in 1..n {
        let d_tip = (st[i] - st[i - 1]).len();
        let d_base = (sb[i] - sb[i - 1]).len();
        cum_len[i] = cum_len[i - 1] + d_tip.max(d_base * 0.5);
    }
    let total_len = cum_len[n - 1].max(1e-5);
    let rows = 7usize; // cross-blade subdivisions for crisp color ramp, streak & fade interpolation
    for i in 0..n {
        let u_arc = (cum_len[i] / total_len).clamp(0.0, 1.0);
        let u_time = i as f32 / (n - 1) as f32;
        let u = u_arc * 0.85 + u_time * 0.15;
        // Organic curved crescent width taper at BOTH tail (u -> 0) and leading tip (u -> 1)
        let tail_k = (1.0 - (u / 0.55).clamp(0.0, 1.0)).powf(1.5) * taper.max(0.45);
        let head_k = ((u - 0.84) / 0.16).clamp(0.0, 1.0).powf(1.8) * 0.55;
        let b = sb[i] + (st[i] - sb[i]) * (tail_k * 0.90 + head_k * 0.62).clamp(0.0, 0.96);
        let t = st[i];
        let tang_u = if i + 1 < n { (st[i + 1] - st[i]).norm() } else { (st[i] - st[i - 1]).norm() };
        let tang_v = (t - b).norm();
        let mut nrm = tang_u.cross(tang_v);
        if nrm.len_sq() < 1e-6 {
            nrm = Vec3::new(0.0, 0.0, 1.0);
        } else {
            nrm = nrm.norm();
        }
        // Soft vertex-alpha feather at tail (u < 0.14) and leading edge (u > 0.94) eliminates hard rectangular cutoffs
        let tail_a = if u < 0.14 {
            let k = (u / 0.14).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        } else {
            1.0
        };
        let head_a = if u > 0.94 {
            let k = ((1.0 - u) / 0.06).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        } else {
            1.0
        };
        let end_a = tail_a * head_a;
        for r in 0..rows {
            let v = r as f32 / (rows - 1) as f32;
            let pos = b + (t - b) * v;
            m.positions.push(pos.to_arr());
            m.normals.push(nrm.to_arr());
            m.uvs.push([u, v]);
            m.colors.push([1.0, 1.0, 1.0, end_a]);
        }
    }
    for i in 0..(n - 1) {
        let row0 = (i * rows) as u32;
        let row1 = ((i + 1) * rows) as u32;
        for r in 0..(rows - 1) as u32 {
            let a = row0 + r;
            let b = row0 + r + 1;
            let c = row1 + r;
            let d = row1 + r + 1;
            m.indices.extend_from_slice(&[a, c, d, a, d, b]);
        }
    }
    m
}
