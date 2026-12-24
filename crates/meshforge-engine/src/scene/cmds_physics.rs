// Scene commands for Procedural Voronoi Fracture (`fracture`) and Multi-Body Rigid Physics (`sim_rigid`).

use crate::anim::{AnimClip, AnimTrack, Keyframe};
use crate::math::{Mat4, Vec3};
use crate::mesh::voronoi_fracture;
use super::cmds_ai::matches_wildcard;
use super::eval::parse_vec3;
use super::types::SceneObject;
use super::SceneEngine;

impl SceneEngine {
    /// `fracture <obj> [cells=8 seed=7 gap=0.015 explode=0.0 m=mat keep=0]`
    /// Splits any mesh into watertight Voronoi shard objects `<obj>_shard_0..N`.
    pub(super) fn cmd_fracture(&mut self, args: &[String]) -> Result<(), String> {
        if args.is_empty() {
            return Err("usage: fracture <obj> [cells=8 seed=7 gap=0.015 explode=0.0 m=mat keep=0]".into());
        }
        let target_id = &args[0];
        let obj = self
            .state
            .objects
            .iter()
            .find(|o| o.id == *target_id)
            .cloned()
            .ok_or_else(|| format!("object '{}' not found", target_id))?;

        let mut cells: usize = 8;
        let mut seed: u32 = 7;
        let mut gap: f32 = 0.015;
        let mut explode: f32 = 0.0;
        let mut mat_override: Option<String> = None;
        let mut keep_orig = false;
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "cells" | "n" | "shards" => cells = v.parse::<usize>().unwrap_or(8).clamp(2, 64),
                    "seed" => seed = v.parse::<u32>().unwrap_or(7),
                    "gap" => gap = v.parse::<f32>().unwrap_or(0.015).clamp(0.0, 0.25),
                    "explode" | "push" => explode = v.parse::<f32>().unwrap_or(0.0),
                    "m" | "mat" => mat_override = Some(v.to_string()),
                    "keep" => keep_orig = v == "1" || v.eq_ignore_ascii_case("true"),
                    _ => {}
                }
            }
        }

        // Bake world transform into mesh before fracturing so shards sit cleanly in world space
        let mut world_mesh = (*self.get_object_mesh(&obj)).clone();
        let wm = self.world_matrix(&obj.id);
        world_mesh.transform(wm);

        let (mn, mx) = world_mesh.bounds();
        let body_center = (mn + mx) * 0.5;
        let shards = voronoi_fracture(&world_mesh, cells, seed, gap);
        if shards.is_empty() {
            return Err(format!("fracture produced 0 shards for '{}'", target_id));
        }

        let shard_prefix = format!("{}_shard_", target_id);
        self.state.objects.retain(|o| !o.id.starts_with(&shard_prefix));
        if !keep_orig {
            if let Some(orig) = self.state.objects.iter_mut().find(|o| o.id == *target_id) {
                orig.visible = false;
            }
        }

        let mat = mat_override.unwrap_or_else(|| obj.material.clone());
        for (idx, (smesh, centroid)) in shards.into_iter().enumerate() {
            let ckey = self.register_custom_mesh(smesh);
            let mut pos = Vec3::from_arr(centroid);
            if explode.abs() > 1e-4 {
                let dir = pos - body_center;
                let n = if dir.len_sq() > 1e-6 { dir.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
                pos = pos + n * explode;
            }
            self.state.objects.push(SceneObject {
                id: format!("{}{}", shard_prefix, idx),
                kind: "custom".into(),
                params: vec![ckey],
                pos: pos.to_arr(),
                rot: [0.0; 3],
                scale: [1.0, 1.0, 1.0],
                material: mat.clone(),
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
        Ok(())
    }

    /// `sim_rigid <pat> [clip=rigid dur=1.5 fps=30 g=-9.8 bounce=0.35 fric=0.6 floor=0.0 explode=0.0 origin=@x,y,z spin=1.0]`
    /// Multi-body rigid-body ballistic + floor + pairwise AABB collision solver baking pos/rot keyframes into an AnimClip.
    pub(super) fn cmd_sim_rigid(&mut self, args: &[String]) -> Result<(), String> {
        if args.is_empty() {
            return Err("usage: sim_rigid <pat> [clip=rigid dur=1.5 fps=30 g=-9.8 bounce=0.35 fric=0.6 floor=0.0 explode=0.0 origin=@x,y,z spin=1.0]".into());
        }
        let pat = &args[0];
        let mut clip_name = "rigid".to_string();
        let mut dur = 1.5f32;
        let mut fps = 30usize;
        let mut gravity = -9.81f32;
        let mut bounce = 0.35f32;
        let mut fric = 0.65f32;
        let mut floor_y = 0.0f32;
        let mut explode = 0.0f32;
        let mut spin_mul = 1.0f32;
        let mut origin_override: Option<Vec3> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                origin_override = Some(Vec3::from_arr(parse_vec3(rest)));
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "clip" => clip_name = v.to_string(),
                    "dur" | "duration" => dur = v.parse::<f32>().unwrap_or(1.5).clamp(0.1, 15.0),
                    "fps" => fps = v.parse::<usize>().unwrap_or(30).clamp(10, 60),
                    "g" | "gravity" => gravity = v.parse::<f32>().unwrap_or(-9.81),
                    "bounce" | "restitution" => bounce = v.parse::<f32>().unwrap_or(0.35).clamp(0.0, 0.95),
                    "fric" | "friction" => fric = v.parse::<f32>().unwrap_or(0.65).clamp(0.0, 1.0),
                    "floor" | "floor_y" => floor_y = v.parse::<f32>().unwrap_or(0.0),
                    "explode" | "impulse" => explode = v.parse::<f32>().unwrap_or(0.0),
                    "spin" => spin_mul = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 5.0),
                    "origin" => {
                        let clean = v.strip_prefix('@').unwrap_or(v);
                        origin_override = Some(Vec3::from_arr(parse_vec3(clean)));
                    }
                    _ => {}
                }
            }
        }

        let matched: Vec<SceneObject> = self
            .state
            .objects
            .iter()
            .filter(|o| o.visible && matches_wildcard(&o.id, pat))
            .cloned()
            .collect();
        if matched.is_empty() {
            return Err(format!("sim_rigid matched 0 visible objects for '{}'", pat));
        }

        struct Body {
            id: String,
            pos: Vec3,
            rot: Vec3,
            vel: Vec3,
            ang_vel: Vec3,
            half: Vec3,
            inv_mass: f32,
            pos_keys: Vec<Keyframe>,
            rot_keys: Vec<Keyframe>,
        }

        let mut bodies: Vec<Body> = Vec::with_capacity(matched.len());
        let mut group_center = Vec3::ZERO;
        for obj in &matched {
            let mesh = self.get_object_mesh(obj);
            let (mn, mx) = mesh.bounds();
            let half = Vec3::new(
                ((mx.x - mn.x) * 0.5 * obj.scale[0].abs()).max(0.03),
                ((mx.y - mn.y) * 0.5 * obj.scale[1].abs()).max(0.03),
                ((mx.z - mn.z) * 0.5 * obj.scale[2].abs()).max(0.03),
            );
            let wm: Mat4 = self.world_matrix(&obj.id);
            let wp = wm.transform_point(Vec3::ZERO);
            group_center = group_center + wp;
            let vol = (half.x * half.y * half.z * 8.0).max(1e-3);
            bodies.push(Body {
                id: obj.id.clone(),
                pos: Vec3::from_arr(obj.pos),
                rot: Vec3::from_arr(obj.rot),
                vel: Vec3::ZERO,
                ang_vel: Vec3::ZERO,
                half,
                inv_mass: 1.0 / vol.cbrt().max(0.2),
                pos_keys: Vec::new(),
                rot_keys: Vec::new(),
            });
        }
        group_center = origin_override.unwrap_or(group_center * (1.0 / bodies.len() as f32));

        // Optional radial explosion impulse + deterministic angular spin
        if explode.abs() > 1e-4 {
            for (bi, b) in bodies.iter_mut().enumerate() {
                let d = b.pos - group_center;
                let dist = d.len().max(0.08);
                let dir = if d.len_sq() > 1e-6 { d * (1.0 / dist) } else { Vec3::new(0.0, 1.0, 0.0) };
                let falloff = 1.0 / (0.6 + dist * 0.7);
                let speed = explode * falloff;
                b.vel = Vec3::new(dir.x * speed, dir.y * speed + explode.abs() * 0.42, dir.z * speed);
                let h = ((bi as u32).wrapping_mul(2654435761) >> 16) as f32 / 65535.0;
                let spin = speed * 55.0 * spin_mul;
                b.ang_vel = Vec3::new(
                    (dir.z - 0.3 + h * 0.6) * spin,
                    (dir.x + 0.2 - h * 0.4) * spin,
                    (-dir.x + h * 0.5) * spin,
                );
            }
        }

        let steps = ((dur * fps as f32).round() as usize).max(2);
        let dt_frame = dur / steps as f32;
        let substeps = 4usize;
        let dt = dt_frame / substeps as f32;

        for step in 0..=steps {
            let t = step as f32 * dt_frame;
            for b in &mut bodies {
                b.pos_keys.push(Keyframe {
                    time: t,
                    value: b.pos.to_arr(),
                    ease: "linear".into(),
                    tangents: None,
                });
                b.rot_keys.push(Keyframe {
                    time: t,
                    value: b.rot.to_arr(),
                    ease: "linear".into(),
                    tangents: None,
                });
            }
            if step == steps {
                break;
            }
            for _ in 0..substeps {
                // Integrate velocity & position
                for b in &mut bodies {
                    b.vel.y += gravity * dt;
                    b.pos = b.pos + b.vel * dt;
                    b.rot = b.rot + b.ang_vel * dt;

                    // Floor contact + Coulomb friction + angular damping
                    let min_y = b.pos.y - b.half.y;
                    if min_y < floor_y {
                        b.pos.y = floor_y + b.half.y;
                        if b.vel.y < 0.0 {
                            b.vel.y = -b.vel.y * bounce;
                            if b.vel.y.abs() < 0.12 {
                                b.vel.y = 0.0;
                            }
                        }
                        let damp = (1.0 - fric * dt * 12.0).clamp(0.0, 1.0);
                        b.vel.x *= damp;
                        b.vel.z *= damp;
                        b.ang_vel = b.ang_vel * (1.0 - fric * dt * 10.0).clamp(0.0, 1.0);
                    }
                }

                // Pairwise AABB collision resolution (position separation + impulse)
                let nb = bodies.len();
                for i in 0..nb {
                    for j in (i + 1)..nb {
                        let d = bodies[j].pos - bodies[i].pos;
                        let ox = bodies[i].half.x + bodies[j].half.x - d.x.abs();
                        let oy = bodies[i].half.y + bodies[j].half.y - d.y.abs();
                        let oz = bodies[i].half.z + bodies[j].half.z - d.z.abs();
                        if ox > 0.0 && oy > 0.0 && oz > 0.0 {
                            let (pen, n) = if ox <= oy && ox <= oz {
                                (ox, Vec3::new(if d.x >= 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0))
                            } else if oy <= oz {
                                (oy, Vec3::new(0.0, if d.y >= 0.0 { 1.0 } else { -1.0 }, 0.0))
                            } else {
                                (oz, Vec3::new(0.0, 0.0, if d.z >= 0.0 { 1.0 } else { -1.0 }))
                            };
                            let inv_sum = (bodies[i].inv_mass + bodies[j].inv_mass).max(1e-5);
                            let corr = pen * 0.8 / inv_sum;
                            let mi = bodies[i].inv_mass;
                            let mj = bodies[j].inv_mass;
                            bodies[i].pos = bodies[i].pos - n * (corr * mi);
                            bodies[j].pos = bodies[j].pos + n * (corr * mj);

                            let rv = bodies[j].vel - bodies[i].vel;
                            let vn = rv.dot(n);
                            if vn < 0.0 {
                                let imp = -(1.0 + bounce * 0.7) * vn / inv_sum;
                                bodies[i].vel = bodies[i].vel - n * (imp * mi);
                                bodies[j].vel = bodies[j].vel + n * (imp * mj);
                            }
                        }
                    }
                }
            }
        }

        // Write into timeline clip
        let mut tracks = Vec::with_capacity(bodies.len() * 2);
        for b in bodies {
            tracks.push(AnimTrack { target: b.id.clone(), prop: "pos".into(), keys: b.pos_keys });
            tracks.push(AnimTrack { target: b.id, prop: "rot".into(), keys: b.rot_keys });
        }
        let clip = AnimClip {
            name: clip_name.clone(),
            duration: dur,
            tracks,
            events: Vec::new(),
            hitstops: Vec::new(),
        };
        self.state.clips.insert(clip_name.clone(), clip);
        self.state.timeline.active_clip = clip_name;
        self.state.timeline.duration = dur;
        self.state.timeline.time = 0.0;
        Ok(())
    }

    /// `sim_cloth <obj> [clip=cloth dur=1.5 frames=12 pin=top|bottom|left|right|border|y>0.85 rig=<rigId> g=-9.8 wind=0,0,0 stiff=0.85 bend=0.35 drag=0.04 floor=0.0]`
    /// Position-Based Dynamics (PBD) cloth/cape/hair simulator with rig capsule collisions, baked into object MorphTargets + AnimClip tracks.
    pub(super) fn cmd_sim_cloth(&mut self, args: &[String]) -> Result<(), String> {
        if args.is_empty() {
            return Err("usage: sim_cloth <obj> [clip=cloth dur=1.5 frames=12 pin=top rig=<rig> g=-9.8 wind=0,0,0 stiff=0.85 bend=0.35 drag=0.04 floor=0.0]".into());
        }
        let obj_id = args[0].clone();
        let mut clip_name = if self.state.timeline.active_clip.is_empty() {
            "cloth".to_string()
        } else {
            self.state.timeline.active_clip.clone()
        };
        let mut rig_id: Option<String> = None;
        let mut cfg = crate::mesh::cloth_pbd::ClothSimConfig::default();

        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "clip" => clip_name = v.to_string(),
                    "rig" => rig_id = Some(v.to_string()),
                    "dur" | "duration" => cfg.dur = v.parse::<f32>().unwrap_or(1.5).clamp(0.15, 15.0),
                    "frames" | "samples" => cfg.frames = v.parse::<usize>().unwrap_or(12).clamp(4, 32),
                    "pin" => cfg.pin_mode = v.to_string(),
                    "g" | "gravity" => cfg.gravity = v.parse::<f32>().unwrap_or(-9.81),
                    "wind" => cfg.wind = Vec3::from_arr(parse_vec3(v)),
                    "stiff" | "stiffness" => cfg.stiff = v.parse::<f32>().unwrap_or(0.85).clamp(0.05, 1.0),
                    "bend" => cfg.bend = v.parse::<f32>().unwrap_or(0.35).clamp(0.0, 1.0),
                    "drag" | "damp" => cfg.drag = v.parse::<f32>().unwrap_or(0.04).clamp(0.0, 0.5),
                    "floor" | "floor_y" => cfg.floor_y = v.parse::<f32>().unwrap_or(0.0),
                    _ => {}
                }
            }
        }

        let obj_idx = self
            .state
            .objects
            .iter()
            .position(|o| o.id == obj_id)
            .ok_or_else(|| format!("sim_cloth: object '{}' not found", obj_id))?;
        let obj_snap = self.state.objects[obj_idx].clone();
        let mesh = self.get_object_mesh(&obj_snap);
        let wm = self.world_matrix(&obj_id);

        let rig_opt = rig_id
            .as_deref()
            .and_then(|rid| self.state.rigs.get(rid).cloned());
        let clip_snap = self.state.clips.get(&clip_name).cloned();

        let samples = crate::mesh::cloth_pbd::simulate_cloth_pbd(&mesh, &wm, &cfg, |t| {
            let mut caps = Vec::new();
            if let Some(ref rig) = rig_opt {
                let (world_mats, _, _) = rig.compute_pose_matrices(clip_snap.as_ref(), t);
                for (bi, b) in rig.bones.iter().enumerate() {
                    if let Some(m) = world_mats.get(bi) {
                        let a = m.transform_point(Vec3::ZERO);
                        let tail_local = Vec3::from_arr(b.tail) - Vec3::from_arr(b.head);
                        let tip = m.transform_point(tail_local);
                        let blen = (tip - a).len();
                        if blen > 0.03 {
                            caps.push(crate::mesh::cloth_pbd::CapsuleCollider {
                                a,
                                b: tip,
                                radius: (blen * 0.24).clamp(0.05, 0.22),
                            });
                        }
                    }
                }
            }
            caps
        });
        if samples.len() < 2 {
            return Err(format!("sim_cloth: mesh '{}' has insufficient vertices", obj_id));
        }

        // Replace any prior baked cloth morphs on the object cleanly
        let obj_mut = &mut self.state.objects[obj_idx];
        obj_mut.morphs.retain(|m| !m.name.starts_with("cloth_f"));
        let n_samples = samples.len();
        for (fi, (_, deltas)) in samples.iter().enumerate().skip(1) {
            obj_mut.morphs.push(super::MorphDef {
                name: format!("cloth_f{:02}", fi),
                kind: "baked".to_string(),
                amount: 1.0,
                weight: 0.0,
                deltas: Some(deltas.clone()),
            });
        }

        // Bake piecewise-linear tent weights into clip tracks (`morph:cloth_f01..`)
        let clip = self.state.clips.entry(clip_name.clone()).or_insert_with(|| AnimClip {
            name: clip_name.clone(),
            duration: cfg.dur,
            tracks: Vec::new(),
            events: Vec::new(),
            hitstops: Vec::new(),
        });
        clip.duration = clip.duration.max(cfg.dur);
        clip.tracks.retain(|tr| !(tr.target == obj_id && tr.prop.starts_with("morph:cloth_f")));

        for fi in 1..n_samples {
            let mut keys = Vec::with_capacity(n_samples);
            for (sj, (tj, _)) in samples.iter().enumerate() {
                let w = if sj == fi { 1.0 } else { 0.0 };
                keys.push(Keyframe {
                    time: *tj,
                    value: [w, 0.0, 0.0],
                    ease: "linear".into(),
                    tangents: None,
                });
            }
            clip.tracks.push(AnimTrack {
                target: obj_id.clone(),
                prop: format!("morph:cloth_f{:02}", fi),
                keys,
            });
        }

        self.state.timeline.active_clip = clip_name;
        self.state.timeline.duration = self.state.timeline.duration.max(cfg.dur);
        Ok(())
    }
}
