use crate::math::Vec3;
use super::eval::{fmt_f, fmt_v3};
use super::SceneEngine;

impl SceneEngine {
    pub fn to_dsl(&self) -> String {
        let mut lines = Vec::new();
        let mut env_line = format!("clear; env {}", self.state.env);
        let ed = &self.state.env_def;
        if !ed.tonemap.is_empty() { env_line.push_str(&format!(" tonemap={}", ed.tonemap)); }
        if !ed.hdri_path.is_empty() { env_line.push_str(&format!(" hdri=\"{}\"", ed.hdri_path)); }
        if let Some(ref v) = ed.zenith { env_line.push_str(&format!(" zenith={}", v)); }
        if let Some(ref v) = ed.horizon { env_line.push_str(&format!(" horizon={}", v)); }
        if let Some(ref v) = ed.ground { env_line.push_str(&format!(" ground={}", v)); }
        if let Some(v) = ed.sun_dir { env_line.push_str(&format!(" sun={}", fmt_v3(v))); }
        if let Some(ref v) = ed.sun_color { env_line.push_str(&format!(" sun_c={}", v)); }
        if let Some(v) = ed.sun_intensity { env_line.push_str(&format!(" sun_i={}", fmt_f(v))); }
        if let Some(v) = ed.stars { env_line.push_str(&format!(" stars={}", fmt_f(v))); }
        if let Some(v) = ed.nebula { env_line.push_str(&format!(" nebula={}", fmt_f(v))); }
        if let Some(ref v) = ed.nebula_c1 { env_line.push_str(&format!(" neb_c1={}", v)); }
        if let Some(ref v) = ed.nebula_c2 { env_line.push_str(&format!(" neb_c2={}", v)); }
        if let Some(v) = ed.clouds { env_line.push_str(&format!(" clouds={}", fmt_f(v))); }
        if let Some(v) = ed.cloud_height { env_line.push_str(&format!(" cloud_h={}", fmt_f(v))); }
        if let Some(ref v) = ed.cloud_rim { env_line.push_str(&format!(" cloud_rim={}", v)); }
        if let Some(v) = ed.moon { env_line.push_str(&format!(" moon={}", fmt_f(v))); }
        if let Some(v) = ed.moon_dir { env_line.push_str(&format!(" moon_dir={}", fmt_v3(v))); }
        if let Some(ref v) = ed.key_color { env_line.push_str(&format!(" key_c={}", v)); }
        if let Some(ref v) = ed.rim_color { env_line.push_str(&format!(" rim_c={}", v)); }
        if let Some(v) = ed.void_floor { env_line.push_str(&format!(" void={}", if v { 1 } else { 0 })); }
        lines.push(env_line);
        for (id, mat) in &self.state.materials {
            if id == "default" && mat.texture.is_none() && mat.color == "#b8c0cc" { continue; }
            let mut s = format!("mat {} {}", id, mat.color);
            if (mat.roughness - 0.55).abs() > 0.01 { s.push_str(&format!(" r={}", fmt_f(mat.roughness))); }
            if (mat.metallic - 0.1).abs() > 0.01 { s.push_str(&format!(" m={}", fmt_f(mat.metallic))); }
            if mat.emissive_intensity > 0.01 { s.push_str(&format!(" e={} ei={}", mat.emissive, fmt_f(mat.emissive_intensity))); }
            if mat.opacity < 0.99 { s.push_str(&format!(" o={}", fmt_f(mat.opacity))); }
            if mat.clearcoat > 0.01 { s.push_str(&format!(" cc={}", fmt_f(mat.clearcoat))); }
            if mat.sss > 0.01 { s.push_str(&format!(" sss={}", fmt_f(mat.sss))); }
            if mat.sheen > 0.01 { s.push_str(&format!(" sheen={}", fmt_f(mat.sheen))); }
            if mat.iridescence > 0.01 { s.push_str(&format!(" irid={}", fmt_f(mat.iridescence))); }
            if mat.transmission > 0.01 { s.push_str(&format!(" tr={} ior={}", fmt_f(mat.transmission), fmt_f(mat.ior))); }
            if mat.shade != "pbr" { s.push_str(&format!(" shade={}", mat.shade)); }
            if mat.outline > 0.0005 { s.push_str(&format!(" outline={}", fmt_f(mat.outline))); }
            if let Some(ref oc) = mat.outline_color { s.push_str(&format!(" outline_c={}", oc)); }
            if mat.outline_emissive > 0.01 { s.push_str(&format!(" outline_ei={}", fmt_f(mat.outline_emissive))); }
            if (mat.bloom - 1.0).abs() > 0.01 { s.push_str(&format!(" bloom={}", fmt_f(mat.bloom))); }
            if mat.triplanar { s.push_str(" tri=1"); }
            if let Some(ref tc) = mat.top_color {
                s.push_str(&format!(" top={}:{}", tc, fmt_f(mat.top_amount)));
                if (mat.top_sat - 1.0).abs() > 0.01 {
                    s.push_str(&format!(" top_sat={}", fmt_f(mat.top_sat)));
                }
            }
            if let Some(ref cc) = mat.cavity_color { s.push_str(&format!(" cavity={}:{}", cc, fmt_f(mat.cavity_amount))); }
            if let Some(ref em) = mat.em_mask { s.push_str(&format!(" em_mask={}:{}", em, fmt_f(mat.em_thresh))); }
            if let Some(ref tex) = mat.texture { s.push_str(&format!(" tex={}", tex.format_compact())); }
            if let Some(ref vfx) = mat.vfx { s.push_str(&format!(" vfx={} blend={}", vfx, mat.blend)); }
            else if mat.blend != "opaque" { s.push_str(&format!(" blend={}", mat.blend)); }
            if mat.fade_u[0] > 1e-4 || mat.fade_u[1] > 1e-4 { s.push_str(&format!(" fade_u={},{}", fmt_f(mat.fade_u[0]), fmt_f(mat.fade_u[1]))); }
            if mat.fade_v[0] > 1e-4 || mat.fade_v[1] > 1e-4 { s.push_str(&format!(" fade_v={},{}", fmt_f(mat.fade_v[0]), fmt_f(mat.fade_v[1]))); }
            if mat.streaks[1] > 1e-4 { s.push_str(&format!(" streaks={},{}", fmt_f(mat.streaks[0]), fmt_f(mat.streaks[1]))); }
            if mat.alpha_noise[1] > 1e-4 { s.push_str(&format!(" alpha_noise={},{}", fmt_f(mat.alpha_noise[0]), fmt_f(mat.alpha_noise[1]))); }
            if mat.erode[0] > 1e-4 { s.push_str(&format!(" erode={},{}", fmt_f(mat.erode[0]), fmt_f(mat.erode[1]))); }
            if mat.alpha_cut[0] > 1e-4 { s.push_str(&format!(" alpha_cut={},{}", fmt_f(mat.alpha_cut[0]), fmt_f(mat.alpha_cut[1]))); }
            if mat.uv_swap { s.push_str(" uv_swap=1"); }
            if mat.vfx_ramp.len() >= 2 { s.push_str(&format!(" ramp={}", mat.vfx_ramp.join(","))); }
            if !mat.ramp_mode.is_empty() { s.push_str(&format!(" ramp_mode={}", mat.ramp_mode)); }
            if mat.uv_scroll[0].abs() > 1e-4 || mat.uv_scroll[1].abs() > 1e-4 {
                s.push_str(&format!(" scroll={},{}", fmt_f(mat.uv_scroll[0]), fmt_f(mat.uv_scroll[1])));
            }
            if mat.fresnel_fade > 1e-4 { s.push_str(&format!(" fresnel_fade={}", fmt_f(mat.fresnel_fade))); }
            if mat.sort_layer != 0 { s.push_str(&format!(" layer={}", mat.sort_layer)); }
            if mat.cutout[1] > 1e-4 { s.push_str(&format!(" cutout={},{}", fmt_f(mat.cutout[0]), fmt_f(mat.cutout[1]))); }
            if mat.tear_u > 1e-4 { s.push_str(&format!(" tear={}", fmt_f(mat.tear_u))); }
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
                } else if o.params.iter().any(|p| p.contains(';') || p.contains('|') || p.contains('=')) {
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
            if o.morphs.iter().any(|mp| mp.kind == "arkit15") {
                lines.push(format!("morph_pack {} arkit15", o.id));
            }
            for mp in &o.morphs {
                if mp.kind == "arkit15" {
                    if mp.weight.abs() > 1e-4 {
                        lines.push(format!("morph {} {}={}", o.id, mp.name, fmt_f(mp.weight)));
                    }
                } else {
                    lines.push(format!("morph {} {} {} {}", o.id, mp.name, mp.kind, fmt_f(mp.amount)));
                    if mp.weight.abs() > 1e-4 {
                        lines.push(format!("morph {} {}={}", o.id, mp.name, fmt_f(mp.weight)));
                    }
                }
            }
        }
        for sk in &self.state.sockets {
            let par = sk.parent.as_deref().map(|p| format!(" parent={}", p)).unwrap_or_default();
            lines.push(format!("socket {} @{} r={}{}", sk.id, fmt_v3(sk.pos), fmt_v3(sk.rot), par));
        }
        for em in &self.state.emitters {
            let mut s = format!(
                "emitter {} @{} shape={} rad={} count={} interval={} life={} speed={} spread={} grav={} size={},{} c1={} c2={} i={} blend={}",
                em.id, fmt_v3(em.pos), em.shape, fmt_f(em.radius), em.count, fmt_f(em.interval),
                fmt_f(em.lifetime), fmt_f(em.speed), fmt_f(em.spread_deg), fmt_f(em.gravity),
                fmt_f(em.size_start), fmt_f(em.size_end), em.c1, em.c2, fmt_f(em.intensity), em.blend
            );
            if em.turbulence > 0.001 { s.push_str(&format!(" turb={}", fmt_f(em.turbulence))); }
            if em.vortex.abs() > 0.001 { s.push_str(&format!(" vortex={}", fmt_f(em.vortex))); }
            if em.bounce > 0.001 { s.push_str(&format!(" bounce={}", fmt_f(em.bounce))); }
            if let Some(ref p) = em.parent { s.push_str(&format!(" parent={}", p)); }
            if let Some(ref v) = em.vfx { s.push_str(&format!(" vfx={}", v)); }
            if let Some(ref mk) = em.mesh_kind { s.push_str(&format!(" mesh={}", mk)); }
            if em.light_intensity > 0.001 { s.push_str(&format!(" light={}", fmt_f(em.light_intensity))); }
            if em.start_time > 1e-4 { s.push_str(&format!(" t0={}", fmt_f(em.start_time))); }
            if let Some(et) = em.end_time { s.push_str(&format!(" t1={}", fmt_f(et))); }
            if em.oneshot { s.push_str(" oneshot=1"); }
            if !em.prewarm { s.push_str(" prewarm=0"); }
            lines.push(s);
        }
        for (rid, rig) in &self.state.rigs {
            for b in &rig.bones {
                let par = b.parent.as_deref().unwrap_or("none");
                lines.push(format!("rig {} bone {} {} {} {}", rid, b.name, par, fmt_v3(b.head), fmt_v3(b.tail)));
                let has_scl = b.scale.iter().any(|&v| (v - 1.0).abs() > 1e-3);
                if b.rot.iter().any(|&v| v.abs() > 1e-3) || b.pos_offset.iter().any(|&v| v.abs() > 1e-4) || has_scl {
                    let s_part = if has_scl { format!(" s={}", fmt_v3(b.scale)) } else { String::new() };
                    lines.push(format!("pose {} {} r={} p={}{}", rid, b.name, fmt_v3(b.rot), fmt_v3(b.pos_offset), s_part));
                }
            }
            if rig.skin_mode != "dqs" {
                lines.push(format!("rig {} skin {}", rid, rig.skin_mode));
            }
            for bid in &rig.bindings {
                lines.push(format!("bind {} {} smooth={}", bid, rid, fmt_f(rig.smooth_power)));
            }
            for (oid, bname) in &rig.weight_overrides {
                lines.push(format!("weight {} {}:{}", oid, rid, bname));
            }
            for ik in &rig.ik_chains {
                if let Some(fy) = ik.foot_lock_y {
                    lines.push(format!("foot_lock {} y={} pin={}", rid, fmt_f(fy), if ik.pin_xz { 1 } else { 0 }));
                } else {
                    let pole_s = ik.pole.map(|p| format!(" pole={}", fmt_v3(p))).unwrap_or_default();
                    let ch_s = if ik.chain_len > 2 { format!(" chain={}", ik.chain_len) } else { String::new() };
                    let off_s = if ik.target_offset.iter().any(|&v| v.abs() > 1e-4) { format!(" off={}", fmt_v3(ik.target_offset)) } else { String::new() };
                    let tgt_s = if let Some(ref tref) = ik.target_ref { tref.clone() } else { format!("@{}", fmt_v3(ik.target)) };
                    lines.push(format!("ik_track {} {} {} {}{}{}{} w={}", rid, ik.id, ik.end_bone, tgt_s, off_s, pole_s, ch_s, fmt_f(ik.weight)));
                }
            }
            for sp in &rig.springs {
                lines.push(format!("spring_bone {} {} stiff={} damp={} grav={} max={}", rid, sp.bone, fmt_f(sp.stiffness), fmt_f(sp.damping), fmt_f(sp.gravity), fmt_f(sp.max_deg)));
            }
            for la in &rig.look_ats {
                lines.push(format!("look_at {} {} {} w={} max={}", rid, la.bone, la.target, fmt_f(la.weight), fmt_f(la.max_deg)));
            }
        }
        for l in &self.state.lights {
            let mut s = format!("light {} {} @{} c={} i={}", l.id, l.kind, fmt_v3(l.pos), l.color, fmt_f(l.intensity));
            if l.kind == "area" || l.kind == "spot" {
                s.push_str(&format!(" -> {} size={} angle={}", fmt_v3(l.target), fmt_f(l.size), fmt_f(l.angle)));
            }
            lines.push(s);
        }
        for (cname, clip) in &self.state.clips {
            lines.push(format!("clip {} dur={}", cname, fmt_f(clip.duration)));
            for tr in &clip.tracks {
                for k in &tr.keys {
                    let tan_s = k.tangents.map(|[x1, y1, x2, y2]| {
                        format!(" tan={},{},{},{}", fmt_f(x1), fmt_f(y1), fmt_f(x2), fmt_f(y2))
                    }).unwrap_or_default();
                    lines.push(format!("key {} {} {} {} ease={}{}", tr.target, tr.prop, fmt_f(k.time), fmt_v3(k.value), k.ease, tan_s));
                }
            }
            for ev in &clip.events {
                lines.push(format!("event {} {} {} {}", cname, fmt_f(ev.time), ev.name, ev.arg));
            }
            for hs in &clip.hitstops {
                lines.push(format!("hitstop {} {} {} scale={}", cname, fmt_f(hs.time), fmt_f(hs.dur), fmt_f(hs.scale)));
            }
        }
        for st in &self.state.nla_strips {
            let mode = if st.additive { "add" } else { "override" };
            lines.push(format!(
                "nla add {} {} t={}..{} mask={} w={} fade_in={} fade_out={} scale={} mode={}",
                st.name, st.clip, fmt_f(st.start), fmt_f(st.end), st.mask, fmt_f(st.weight),
                fmt_f(st.fade_in), fmt_f(st.fade_out), fmt_f(st.scale), mode
            ));
        }
        for sw in &self.state.space_switches {
            lines.push(format!(
                "space_switch {} {} {} off={} rot={}",
                sw.obj_id, fmt_f(sw.time), sw.parent, fmt_v3(sw.offset_pos), fmt_v3(sw.offset_rot)
            ));
        }
        if !self.state.clips.is_empty() || !self.state.vfx_stacks.is_empty() || !self.state.nla_strips.is_empty() {
            lines.push(format!("timeline dur={} t={} clip={}", fmt_f(self.state.timeline.duration), fmt_f(self.state.timeline.time), self.state.timeline.active_clip));
        }
        if let Some(ref fg) = self.state.fog {
            if fg.far > fg.near + 0.01 {
                lines.push(format!("fog {} {} {}", fg.color, fmt_f(fg.near), fmt_f(fg.far)));
            } else {
                lines.push(format!("fog {} c={} h={}", fmt_f(fg.density), fg.color, fmt_f(fg.height)));
            }
        }
        let mut cam_line = format!(
            "cam @{} -> {} fov={}",
            fmt_v3(self.state.camera.pos),
            fmt_v3(self.state.camera.target),
            fmt_f(self.state.camera.fov)
        );
        if self.state.camera.dof > 0.001 { cam_line.push_str(&format!(" dof={}", fmt_f(self.state.camera.dof))); }
        if self.state.camera.roll.abs() > 0.01 { cam_line.push_str(&format!(" roll={}", fmt_f(self.state.camera.roll))); }
        if self.state.camera.ortho {
            cam_line.push_str(" ortho");
            if self.state.camera.ortho_height > 0.001 {
                cam_line.push_str(&format!(" height={}", fmt_f(self.state.camera.ortho_height)));
            }
        }
        lines.push(cam_line);
        if let Some(ref sh) = self.state.camera.shake {
            lines.push(format!("cam shake amp={} freq={} start={} dur={}", fmt_f(sh.amp), fmt_f(sh.freq), fmt_f(sh.start), fmt_f(sh.dur)));
        }
        for cp in &self.state.cam_paths {
            let pts: Vec<String> = cp.points.iter().map(|p| fmt_v3(*p)).collect();
            let mut s = format!("cam_path \"{}\" t0={} t1={} ease={}", pts.join("|"), fmt_f(cp.t0), fmt_f(cp.t1), cp.ease);
            if !cp.targets.is_empty() {
                let tgts: Vec<String> = cp.targets.iter().map(|t| fmt_v3(*t)).collect();
                s.push_str(&format!(" target=\"{}\"", tgts.join("|")));
            }
            if let Some(fov) = cp.fov {
                s.push_str(&format!(" fov={}", fmt_f(fov)));
            }
            if let Some(roll) = cp.roll {
                s.push_str(&format!(" roll={}", fmt_f(roll)));
            }
            lines.push(s);
        }
        for sh in &self.state.shots {
            let mut s = format!(
                "shot {} t={}..{} cam=@{} -> {} fov={}",
                sh.name,
                fmt_f(sh.t0),
                fmt_f(sh.t1),
                fmt_v3(sh.pos),
                fmt_v3(sh.target),
                fmt_f(sh.fov)
            );
            if sh.roll.abs() > 0.01 {
                s.push_str(&format!(" roll={}", fmt_f(sh.roll)));
            }
            if sh.transition != "cut" {
                s.push_str(&format!(" trans={}:{}", sh.transition, fmt_f(sh.trans_dur)));
            }
            lines.push(s);
        }
        lines.join("\n")
    }

    pub fn summarize(&self) -> String {
        self.summarize_with_dsl_len(None)
    }

    /// Compact summary capping `OBJS:` at 30 items (groups remaining objects by kind) for low-token MCP replies.
    pub fn summarize_compact(&self, dsl_len_opt: Option<usize>) -> String {
        self.summarize_mode(dsl_len_opt, Some(30))
    }

    pub fn summarize_with_dsl_len(&self, dsl_len_opt: Option<usize>) -> String {
        self.summarize_mode(dsl_len_opt, None)
    }

    fn summarize_mode(&self, dsl_len_opt: Option<usize>, max_objs: Option<usize>) -> String {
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
        let cap = max_objs.unwrap_or(usize::MAX);
        for o in self.state.objects.iter().take(cap) {
            let mods = if o.mods.is_empty() { String::new() } else { format!(" mods=[{}]", o.mods.join(",")) };
            let vis = if o.visible { "" } else { " [hidden]" };
            out.push_str(&format!(
                "- {}[{} {}] @({}) r({}) s({}) m={}{}{}\n",
                o.id, o.kind, o.params.join(","), fmt_v3(o.pos), fmt_v3(o.rot), fmt_v3(o.scale), o.material, mods, vis
            ));
        }
        if self.state.objects.len() > cap {
            let mut by_kind: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
            for o in self.state.objects.iter().skip(cap) {
                *by_kind.entry(o.kind.as_str()).or_insert(0) += 1;
            }
            let grouped: Vec<String> = by_kind.into_iter().map(|(k, n)| format!("{}x{}", n, k)).collect();
            out.push_str(&format!(
                "... +{} more objects ({})\n",
                self.state.objects.len() - cap,
                grouped.join(", ")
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
