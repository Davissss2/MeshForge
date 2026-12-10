use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::anim::AnimClip;
use crate::math::{Mat4, Vec3};
use crate::mesh::{apply_modifiers, compute_morph_deltas, create_primitive, Mesh};
use crate::rig::{apply_lbs_skinning_world, compute_auto_skin_weights, RigDef, SkinWeights};
use super::{MeshCacheKey, SceneEngine, SceneObject};

impl SceneEngine {

    pub fn active_clip(&self) -> Option<&AnimClip> {
        self.state.clips.get(&self.state.timeline.active_clip)
    }

    pub fn resolved_camera_at(&self, t: f32) -> (Vec3, Vec3, f32) {
        let clip = self.active_clip();
        let pos = clip.and_then(|c| c.sample_target("cam", "pos", t)).unwrap_or(self.state.camera.pos);
        let tgt = clip.and_then(|c| c.sample_target("cam", "target", t)).unwrap_or(self.state.camera.target);
        let fov = clip
            .and_then(|c| c.sample_target("cam", "fov", t))
            .map(|v| v[0].clamp(15.0, 110.0))
            .unwrap_or(self.state.camera.fov);
        (Vec3::from_arr(pos), Vec3::from_arr(tgt), fov)
    }

    pub fn find_rig_for_obj(&self, obj_id: &str) -> Option<&RigDef> {
        self.state.rigs.values().find(|r| r.bindings.iter().any(|b| b == obj_id))
    }

    pub fn world_matrix(&self, obj_id: &str) -> Mat4 {
        self.world_matrix_at(obj_id, self.state.timeline.time)
    }

    pub fn world_matrix_at(&self, obj_id: &str, t: f32) -> Mat4 {
        let clip = self.active_clip();
        let map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        self.world_matrix_with_map(obj_id, t, clip, &map, None)
    }

    fn world_matrix_with_map(
        &self,
        obj_id: &str,
        t: f32,
        clip: Option<&AnimClip>,
        map: &HashMap<&str, &SceneObject>,
        rig_world_poses: Option<&HashMap<&str, Vec<Mat4>>>,
    ) -> Mat4 {
        let mut chain = Vec::with_capacity(4);
        let mut curr = Some(obj_id);
        let mut guard = 0;
        while let Some(id) = curr {
            if guard > 16 { break; }
            guard += 1;
            if let Some(o) = map.get(id) {
                chain.push(*o);
                curr = o.parent.as_deref();
            } else {
                break;
            }
        }
        let mut mat = Mat4::identity();
        if let Some(root_obj) = chain.last() {
            if let Some(ref attach) = root_obj.rig_attach {
                if let Some((rid, bname)) = attach.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if let Some(bi) = rig.bone_index(bname) {
                            if let Some(poses) = rig_world_poses.and_then(|m| m.get(rid)) {
                                if let Some(&bm) = poses.get(bi) {
                                    mat = bm;
                                }
                            } else {
                                let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
                                mat = world_pose[bi];
                            }
                        }
                    }
                }
            }
        }
        for o in chain.into_iter().rev() {
            let mut pos = clip.and_then(|c| c.sample_target(&o.id, "pos", t)).unwrap_or(o.pos);
            let mut rot = clip.and_then(|c| c.sample_target(&o.id, "rot", t)).unwrap_or(o.rot);
            let scl = clip.and_then(|c| c.sample_target(&o.id, "scale", t)).unwrap_or(o.scale);
            if let Some(ref a) = o.anim {
                let at = t * a.speed;
                pos[1] += (at * 2.5).sin() * a.bob;
                rot[0] += a.rx * at;
                rot[1] += a.ry * at;
                rot[2] += a.rz * at;
            }
            mat = mat.mul(Mat4::from_trs(pos, rot, scl));
        }
        mat
    }

    pub fn rest_world_matrix(&self, obj_id: &str) -> Mat4 {
        let map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        self.rest_world_matrix_with_map(obj_id, &map)
    }

    fn rest_world_matrix_with_map(&self, obj_id: &str, map: &HashMap<&str, &SceneObject>) -> Mat4 {
        let mut chain = Vec::with_capacity(4);
        let mut curr = Some(obj_id);
        let mut guard = 0;
        while let Some(id) = curr {
            if guard > 16 { break; }
            guard += 1;
            if let Some(o) = map.get(id) {
                chain.push(*o);
                curr = o.parent.as_deref();
            } else {
                break;
            }
        }
        let mut mat = Mat4::identity();
        for o in chain.into_iter().rev() {
            mat = mat.mul(Mat4::from_trs(o.pos, o.rot, o.scale));
        }
        mat
    }

    // Cached mesh lookup: O(1) when moving/rotating/cloning/recoloring objects!
    pub fn get_object_mesh(&self, obj: &SceneObject) -> Arc<Mesh> {
        if obj.kind == "custom" && obj.mods.is_empty() {
            if let Some(am) = obj.params.first().and_then(|k| self.custom_meshes.get(k)) {
                return Arc::clone(am);
            }
            return Arc::new(Mesh::default());
        }
        let key = MeshCacheKey {
            kind: obj.kind.clone(),
            params: obj.params.clone(),
            mods: obj.mods.clone(),
        };
        if let Ok(mut cache) = self.mesh_cache.lock() {
            if let Some(hit) = cache.get(&key) {
                return hit;
            }
        }
        let mut m = if obj.kind == "custom" {
            obj.params
                .first()
                .and_then(|k| self.custom_meshes.get(k))
                .map(|am| (**am).clone())
                .unwrap_or_default()
        } else {
            create_primitive(&obj.kind, &obj.params)
        };
        apply_modifiers(&mut m, &obj.mods);
        let arc = Arc::new(m);
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.insert(key, Arc::clone(&arc));
        }
        arc
    }

    /// Cached auto-skin weights keyed by (mesh_key, rest_world_matrix, rig bones/origin/smooth_power).
    pub fn get_skin_weights(&self, obj: &SceneObject, mesh: &Mesh, rest_wm: Mat4, rig: &RigDef) -> Arc<SkinWeights> {
        let mut h = DefaultHasher::new();
        obj.mesh_cache_key().hash(&mut h);
        mesh.positions.len().hash(&mut h);
        for f in rest_wm.m {
            f.to_bits().hash(&mut h);
        }
        rig.id.hash(&mut h);
        rig.smooth_power.to_bits().hash(&mut h);
        for f in rig.origin {
            f.to_bits().hash(&mut h);
        }
        for b in &rig.bones {
            b.name.hash(&mut h);
            for f in b.head { f.to_bits().hash(&mut h); }
            for f in b.tail { f.to_bits().hash(&mut h); }
        }
        let key = h.finish();
        if let Ok(c) = self.skin_cache.lock() {
            if let Some(hit) = c.get(&key) {
                return Arc::clone(hit);
            }
        }
        let sw = Arc::new(compute_auto_skin_weights(mesh, rest_wm, rig));
        if let Ok(mut c) = self.skin_cache.lock() {
            if c.len() >= 128 {
                c.clear();
            }
            c.insert(key, Arc::clone(&sw));
        }
        sw
    }

    pub fn build_all_meshes(&self) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        self.build_all_meshes_at(self.state.timeline.time)
    }

    pub fn build_all_meshes_at(&self, t: f32) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        let clip = self.active_clip();
        let obj_map: HashMap<&str, &SceneObject> =
            self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let mut rig_skins: HashMap<&str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut rig_world_poses: HashMap<&str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut obj_to_rig: HashMap<&str, &RigDef> = HashMap::new();
        for (rid, rig) in &self.state.rigs {
            let (world_pose, _, skin_mats) = rig.compute_pose_matrices(clip, t);
            rig_world_poses.insert(rid.as_str(), world_pose);
            rig_skins.insert(rid.as_str(), skin_mats);
            for b in &rig.bindings {
                obj_to_rig.insert(b.as_str(), rig);
            }
        }
        let mut out = Vec::with_capacity(self.state.objects.len());
        for obj in &self.state.objects {
            if !obj.visible { continue; }
            let mut m = self.get_object_mesh(obj);
            if !obj.morphs.is_empty() {
                if let Some(c) = clip {
                    let mut active_w: Vec<(usize, f32)> = Vec::new();
                    for (mi, mp) in obj.morphs.iter().enumerate() {
                        let key = format!("morph:{}", mp.name);
                        if let Some(val) = c.sample_target(&obj.id, &key, t) {
                            if val[0].abs() > 1e-4 { active_w.push((mi, val[0])); }
                        }
                    }
                    if !active_w.is_empty() {
                        let mut deformed = (*m).clone();
                        for (mi, w) in active_w {
                            let mp = &obj.morphs[mi];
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
            }
            if let Some(&rig) = obj_to_rig.get(obj.id.as_str()) {
                let rest_wm = self.rest_world_matrix_with_map(&obj.id, &obj_map);
                let sw = self.get_skin_weights(obj, &m, rest_wm, rig);
                let skins = &rig_skins[rig.id.as_str()];
                let deformed = apply_lbs_skinning_world(&m, rest_wm, skins, &sw);
                out.push((obj, Arc::new(deformed), Mat4::identity()));
            } else {
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
            }
        }
        out
    }

    pub fn to_dsl(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("clear; env {}", self.state.env));
        for (id, mat) in &self.state.materials {
            if id == "default" && mat.texture.is_none() && mat.color == "#b8c0cc" { continue; }
            let mut s = format!("mat {} {}", id, mat.color);
            if (mat.roughness - 0.55).abs() > 0.01 { s.push_str(&format!(" r={}", fmt_f(mat.roughness))); }
            if (mat.metallic - 0.1).abs() > 0.01 { s.push_str(&format!(" m={}", fmt_f(mat.metallic))); }
            if mat.emissive_intensity > 0.01 { s.push_str(&format!(" e={} ei={}", mat.emissive, fmt_f(mat.emissive_intensity))); }
            if mat.opacity < 0.99 { s.push_str(&format!(" o={}", fmt_f(mat.opacity))); }
            if mat.clearcoat > 0.01 { s.push_str(&format!(" cc={}", fmt_f(mat.clearcoat))); }
            if mat.sss > 0.01 { s.push_str(&format!(" sss={}", fmt_f(mat.sss))); }
            if mat.transmission > 0.01 { s.push_str(&format!(" tr={} ior={}", fmt_f(mat.transmission), fmt_f(mat.ior))); }
            if mat.shade != "pbr" { s.push_str(&format!(" shade={}", mat.shade)); }
            if mat.outline > 0.0005 { s.push_str(&format!(" outline={}", fmt_f(mat.outline))); }
            if (mat.bloom - 1.0).abs() > 0.01 { s.push_str(&format!(" bloom={}", fmt_f(mat.bloom))); }
            if let Some(ref tex) = mat.texture { s.push_str(&format!(" tex={}", tex.format_compact())); }
            if let Some(ref vfx) = mat.vfx { s.push_str(&format!(" vfx={} blend={}", vfx, mat.blend)); }
            lines.push(s);
        }
        for (vid, stack) in &self.state.vfx_stacks {
            lines.push(format!("vfx {} new blend={} dur={}", vid, stack.blend, fmt_f(stack.duration)));
            for l in &stack.layers {
                lines.push(format!(
                    "vfx {} add {} {} blend={} c1={} c2={} scale={},{} pan={},{} rot={} polar={} warp={} start={} dur={} interval={} erode={} edge={} i={} o={} seed={}",
                    vid, l.id, l.pattern, l.blend, l.c1, l.c2, fmt_f(l.scale[0]), fmt_f(l.scale[1]),
                    fmt_f(l.pan[0]), fmt_f(l.pan[1]), fmt_f(l.rot), if l.polar { 1 } else { 0 }, fmt_f(l.warp),
                    fmt_f(l.start), fmt_f(l.dur), fmt_f(l.interval), fmt_f(l.erode), fmt_f(l.edge_glow),
                    fmt_f(l.intensity), fmt_f(l.opacity), l.seed
                ));
            }
        }
        for o in &self.state.objects {
            if o.kind == "custom" {
                lines.push(format!("# custom baked mesh '{}' @{} m={}", o.id, fmt_v3(o.pos), o.material));
                continue;
            }
            let mut s = format!("{} {}", o.kind, o.id);
            if !o.params.is_empty() {
                s.push(' ');
                if o.kind == "text" {
                    s.push_str(&format!("\"{}\"", o.params[0]));
                    for p in &o.params[1..] { s.push(' '); s.push_str(p); }
                } else if o.params.iter().any(|p| p.contains(';')) {
                    s.push_str(&o.params.join(" "));
                } else {
                    s.push_str(&o.params.join(","));
                }
            }
            if o.pos.iter().any(|&v| v.abs() > 1e-4) { s.push_str(&format!(" @{}", fmt_v3(o.pos))); }
            if o.rot.iter().any(|&v| v.abs() > 1e-4) { s.push_str(&format!(" r={}", fmt_v3(o.rot))); }
            if o.scale.iter().any(|&v| (v - 1.0).abs() > 1e-4) { s.push_str(&format!(" s={}", fmt_v3(o.scale))); }
            if o.material != "default" { s.push_str(&format!(" m={}", o.material)); }
            if let Some(ref par) = o.parent { s.push_str(&format!(" parent={}", par)); }
            for m in &o.mods { s.push_str(&format!(" mod={}", m)); }
            lines.push(s);
            if let Some(ref att) = o.rig_attach {
                lines.push(format!("attach {} {}", o.id, att));
            }
            if let Some(ref col) = o.collider {
                lines.push(format!("collider {} {}", o.id, col));
            }
            for mp in &o.morphs {
                lines.push(format!("morph {} {} {} {}", o.id, mp.name, mp.kind, fmt_f(mp.amount)));
            }
        }
        for sk in &self.state.sockets {
            let par = sk.parent.as_deref().map(|p| format!(" parent={}", p)).unwrap_or_default();
            lines.push(format!("socket {} @{} r={}{}", sk.id, fmt_v3(sk.pos), fmt_v3(sk.rot), par));
        }
        for em in &self.state.emitters {
            lines.push(format!(
                "emitter {} @{} shape={} rad={} count={} interval={} life={} speed={} spread={} grav={} size={},{} c1={} c2={} i={} blend={}",
                em.id, fmt_v3(em.pos), em.shape, fmt_f(em.radius), em.count, fmt_f(em.interval),
                fmt_f(em.lifetime), fmt_f(em.speed), fmt_f(em.spread_deg), fmt_f(em.gravity),
                fmt_f(em.size_start), fmt_f(em.size_end), em.c1, em.c2, fmt_f(em.intensity), em.blend
            ));
        }
        for (rid, rig) in &self.state.rigs {
            for b in &rig.bones {
                let par = b.parent.as_deref().unwrap_or("none");
                lines.push(format!("rig {} bone {} {} {} {}", rid, b.name, par, fmt_v3(b.head), fmt_v3(b.tail)));
                if b.rot.iter().any(|&v| v.abs() > 1e-3) || b.pos_offset.iter().any(|&v| v.abs() > 1e-4) {
                    lines.push(format!("pose {} {} r={} p={}", rid, b.name, fmt_v3(b.rot), fmt_v3(b.pos_offset)));
                }
            }
            for bid in &rig.bindings {
                lines.push(format!("bind {} {} smooth={}", bid, rid, fmt_f(rig.smooth_power)));
            }
        }
        for (cname, clip) in &self.state.clips {
            lines.push(format!("clip {} dur={}", cname, fmt_f(clip.duration)));
            for tr in &clip.tracks {
                for k in &tr.keys {
                    lines.push(format!("key {} {} {} {} ease={}", tr.target, tr.prop, fmt_f(k.time), fmt_v3(k.value), k.ease));
                }
            }
            for ev in &clip.events {
                lines.push(format!("event {} {} {} {}", cname, fmt_f(ev.time), ev.name, ev.arg));
            }
        }
        if !self.state.clips.is_empty() || !self.state.vfx_stacks.is_empty() {
            lines.push(format!("timeline dur={} t={} clip={}", fmt_f(self.state.timeline.duration), fmt_f(self.state.timeline.time), self.state.timeline.active_clip));
        }
        let mut cam_line = format!(
            "cam @{} -> {} fov={}",
            fmt_v3(self.state.camera.pos),
            fmt_v3(self.state.camera.target),
            fmt_f(self.state.camera.fov)
        );
        if self.state.camera.dof > 0.001 { cam_line.push_str(&format!(" dof={}", fmt_f(self.state.camera.dof))); }
        if self.state.camera.roll.abs() > 0.01 { cam_line.push_str(&format!(" roll={}", fmt_f(self.state.camera.roll))); }
        lines.push(cam_line);
        lines.join("\n")
    }

    pub fn summarize(&self) -> String {
        self.summarize_with_dsl_len(None)
    }

    pub fn summarize_with_dsl_len(&self, dsl_len_opt: Option<usize>) -> String {
        let built = self.build_all_meshes();
        let mut verts = 0usize;
        let mut tris = 0usize;
        let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for (_, m, wm) in &built {
            verts += m.positions.len();
            tris += m.indices.len() / 3;
            if m.positions.is_empty() { continue; }
            let (lmin, lmax) = m.bounds();
            let xs = [lmin.x, lmax.x];
            let ys = [lmin.y, lmax.y];
            let zs = [lmin.z, lmax.z];
            for &x in &xs {
                for &y in &ys {
                    for &z in &zs {
                        let wp = wm.transform_point(Vec3::new(x, y, z));
                        bmin = bmin.min(wp);
                        bmax = bmax.max(wp);
                    }
                }
            }
        }
        let dsl_len = dsl_len_opt.unwrap_or_else(|| self.to_dsl().len());
        let dsl_tokens = (dsl_len / 4).max(1);
        let est_obj_tokens = (verts * 28 + tris * 16) / 4;

        let mut out = format!(
            "SCENE v={} env={} objs={} mats={} vfx={} rigs={} clips={} t={:.2}s verts={} tris={} dsl~{}tok (vs OBJ~{}tok)\n",
            self.state.version, self.state.env, self.state.objects.len(), self.state.materials.len(),
            self.state.vfx_stacks.len(), self.state.rigs.len(), self.state.clips.len(), self.state.timeline.time,
            verts, tris, dsl_tokens, est_obj_tokens
        );
        if !built.is_empty() {
            out.push_str(&format!("BOUNDS min=({}) max=({})\n", fmt_v3(bmin.to_arr()), fmt_v3(bmax.to_arr())));
        }
        out.push_str("OBJS:\n");
        for o in &self.state.objects {
            let mods = if o.mods.is_empty() { String::new() } else { format!(" mods=[{}]", o.mods.join(",")) };
            let vis = if o.visible { "" } else { " [hidden]" };
            out.push_str(&format!(
                "- {}[{} {}] @({}) r({}) s({}) m={}{}{}\n",
                o.id, o.kind, o.params.join(","), fmt_v3(o.pos), fmt_v3(o.rot), fmt_v3(o.scale), o.material, mods, vis
            ));
        }
        out.push_str("MATS: ");
        let mlist: Vec<String> = self
            .state
            .materials
            .values()
            .map(|m| {
                let t = m.texture.as_ref().map(|r| format!(" tex={}", r.kind)).unwrap_or_default();
                format!("{}({} r={} m={}{})", m.id, m.color, fmt_f(m.roughness), fmt_f(m.metallic), t)
            })
            .collect();
        out.push_str(&mlist.join(", "));
        out
    }
}

pub const AI_COMPACT_SPEC: &str = r#"# MeshForge Micro-DSL (~375 tokens)
Commands separated by `;` or newline.
Primitives: box|rbox|sphere|cyl|rcyl|cone|pyramid|torus|knot|plane|quad|pivot|capsule|ico|dodeca|ring|lathe|extrude|tube|spring|loft|sdf|terrain|gear|arch|stairs|text|vfx_quad|vfx_arc|vfx_dome|vfx_cone|vfx_ring
Syntax: `<prim> <id> [params] [@x,y,z] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat|#hex] [parent=id] [mod=spec]`
AI Superpowers: `palette cyber|fantasy|scifi|gold_royal|dark_souls|pastel` (adds p_main/p_sec/p_metal/p_dark/p_acc/p_glow), `forge sword|gun|shield|tower|tree [seed=42 style=fantasy]`, `snap <A> to <B> top|bottom|left|right|front|back|center [gap=0]`, `mirror_obj <src> <dst> [x|y|z]`, `ring_array <src> <N> [r=1.5] [@cx,cy,cz]`, `cam auto [hero|front|side|top|icon] [pad=1.28]`
Modifiers (`mod <id> <spec>`): `subdiv:1,0.35|solidify:0.08|wireframe:0.03|voxelize:0.14|decimate:0.5|cloth:1.4,9.8,28|uv:box,1|twist:deg|bend:deg|taper:f|noise:amp,freq,seed|inflate:amt|spherify:amt|flatten:y,0|mirror:x|array:n,dx,dy,dz,rx,ry,rz|flat|smooth|clear`
Sculpt Brush: `brush <id> inflate|dent|smooth|grab @x,y,z [r=0.35 s=0.08 sym=x]`
Game Ready (Godot/UE5/Roblox): `collider <id|all> box|convex|trimesh|capsule|hitbox|hurtbox|navmesh`, `socket <id> @x,y,z [parent=obj|rig:bone]`, `morph <id> <name> inflate|squash|stretch|twist|damage|smile [amt]`, `event <clip> <t> <name> [arg]`, `emitter <id> sparks|fire|smoke|magic|burst|snow @x,y,z [count=52 interval=1.2]`, `import <id> path.glb|path.obj`, `rig <id> root_motion`
CSG & Layout: `bool union|sub|inter <A> <B> [out]`, `ground <id|all> [y]`, `stack <top> on <base> [gap]`, `align <id> <tgt> [x|y|z|xz]`, `fit <id> w,h,d`, `join <out> a,b`, `scatter <src> on <surf> N [seed]`
Materials: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [tr=0..1 ior=1.5] [shade=pbr|toon|unlit] [outline=0.03] [bloom=0..1] [e=#hex ei=2] [o=0..1] [tex=kind:#c1,#c2|px:#pal|rows] [vfx=stackId blend=add|alpha]`
VFX Stack: `vfx <id> template fireball|slash|portal|shockwave|lightning|aura`, `vfx <id> add <lid> <pat> [blend=add|alpha|mul|screen|erode|distort c1=#hex c2=#hex pan=u,v rot=deg polar=1 warp=0.2 start=0 dur=1.2 interval=1.8 erode=0.6 edge=1.2 i=2.5]`, `vfx <id> bind <matId>`
Rig & Anim: `rig <id> humanoid|r15|mixamo|quadruped [h=1.8] [@x,y,z]`, `bind <obj|all> <rigId>`, `attach <obj> <rig:bone>`, `pose <rig> <bone|mirror|reset> [r=rx,ry,rz]`, `ik <rig> <bone> @x,y,z`, `anim_preset <rig> idle|walk|run|slash|combo|cast|jump|wave`, `clip_blend <out> <base> <over> [mask=upper_body|lower_body|all w=1]`, `key <obj|rig:bone|cam> <pos|rot|scale|target|fov|morph:name> <t> <v> [ease=spline|smooth|snap|overshoot]`, `key del <tgt> <prop|all> <t>`, `time <sec>`
Scene: `move|rot|scale <id> x,y,z`, `clone <src> <new> [@x,y,z]`, `del|hide|show <id>`, `parent <c> <p>`, `light <id> dir|point @x,y,z c=#hex i=1.5`, `cam @x,y,z -> tx,ty,tz fov=45 [dof=0.04]`, `env studio|sunset|night|day|clay|neon|white|icon`, `preset <name>`, `clear`, `undo`, `redo`."#;


pub(super) fn split_statements(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut in_comment = false;
    let chars: Vec<char> = script.chars().collect();
    for i in 0..chars.len() {
        let ch = chars[i];
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }
        if !in_quotes && ch == '#' && cur.trim().is_empty() {
            in_comment = true;
            cur.clear();
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            cur.push(ch);
        } else if !in_quotes && ch == '\n' {
            out.push(std::mem::take(&mut cur));
        } else if !in_quotes && ch == ';' {
            let prev = if i > 0 { chars[i - 1] } else { ' ' };
            let next = if i + 1 < chars.len() { chars[i + 1] } else { ' ' };
            if (prev.is_ascii_digit() || prev == '.') && (next.is_ascii_digit() || next == '-' || next == '.') {
                cur.push(ch);
            } else {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() { out.push(cur); }
    out
}

pub(super) fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        if ch == '"' { in_quotes = !in_quotes; }
        else if ch.is_whitespace() && !in_quotes {
            if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

pub(super) fn parse_vec3(s: &str) -> [f32; 3] {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    [p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0), p.get(2).copied().unwrap_or(0.0)]
}

pub(super) fn parse_scale3(s: &str) -> [f32; 3] {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if p.len() == 1 { [p[0], p[0], p[0]] }
    else { [p.first().copied().unwrap_or(1.0), p.get(1).copied().unwrap_or(1.0), p.get(2).copied().unwrap_or(1.0)] }
}

pub(super) fn fmt_f(v: f32) -> String {
    let s = format!("{:.2}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() { "0".into() } else { trimmed.into() }
}

pub(super) fn fmt_v3(v: [f32; 3]) -> String {
    format!("{},{},{}", fmt_f(v[0]), fmt_f(v[1]), fmt_f(v[2]))
}
