// 1:1 Timeline -> Roblox Polaris `--!strict` Skill Compiler (`Skill.Play(character, originCF, targetPos, opts)`)
// Features:
//   - Compressed R6/R15 animation (skips unrotated bones, deduplicates frames < 0.5 deg, default 20fps, optional split_data)
//   - Automatic ground-origin parity (`originMode = "hrp" | "feet"`, subtracts HRP/2 + HipHeight by default)
//   - Direct live bone `Attachment` parenting (`attach="Right Arm"`) with automatic cleanup on `stop()`
//   - Primitives: `vfx_beam`, `vfx_ribbon`, `vfx_trail`, `vfx_lightning`, `vfx_orb`, `vfx_ring`, `vfx_burst` (VelocityParallel + Flipbook)
//   - Channels: `k_pos`, `k_rot`, `k_scale`, `k_opacity`, `k_width`, `k_color`, `k_intensity` with full easing parity
//   - Events: `impact_frame`, `cam_fov` (TweenService), `cam_shake`, `sfx:*`, and custom combat markers

use std::collections::{BTreeMap, HashMap, HashSet};

use meshforge_engine::anim::AnimTrack;
use meshforge_engine::scene::{SceneEngine, SceneObject};
use meshforge_engine::textures::hex_to_rgb_f32;
use super::roblox_anim::{
    detect_rig_type, frame_roblox_easing, luau_str, mat3_to_quat, mf_delta_to_roblox_char_scaled,
    sample_clip_deltas,
};
use super::roblox_skill_runtime::SKILL_RUNTIME_LUAU;

#[derive(Clone, Debug)]
pub struct RobloxSkillExportOptions {
    pub skill_name: String,
    pub polaris_module: bool,
    pub fps: f32,
    pub split_data: bool,
    pub data_module_name: Option<String>,
    pub origin_mode: String, // "hrp" (default) | "feet"
    pub textures: HashMap<String, String>,
    pub meshes: HashMap<String, String>, // obj_id -> rbxassetid:// mesh for vfx_mesh_*
    pub audio: HashMap<String, String>,  // sfx_name -> rbxassetid:// audio SoundId
}

impl Default for RobloxSkillExportOptions {
    fn default() -> Self {
        Self {
            skill_name: "Skill".into(),
            polaris_module: true,
            fps: 20.0,
            split_data: false,
            data_module_name: None,
            origin_mode: "hrp".into(),
            textures: HashMap::new(),
            meshes: HashMap::new(),
            audio: HashMap::new(),
        }
    }
}

fn fmt_f(v: f32, prec: usize) -> String {
    let clean = if v.abs() < 1e-5 { 0.0 } else { v };
    let s = format!("{:.*}", prec, clean);
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" || trimmed.is_empty() { "0".into() } else { trimmed.into() }
    } else {
        s
    }
}

fn c3_hex(hex: &str) -> String {
    let c = hex_to_rgb_f32(hex);
    format!(
        "Color3.fromRGB({},{},{})",
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

fn mf_pos_to_studs(p: [f32; 3], u_scale: f32) -> [f32; 3] {
    [-p[0] * u_scale, p[1] * u_scale, -p[2] * u_scale]
}

fn param_str<'a>(params: &'a [String], keys: &[&str]) -> Option<&'a str> {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                return Some(v);
            }
        }
    }
    None
}

fn param_f32(params: &[String], keys: &[&str], def: f32) -> f32 {
    param_str(params, keys).and_then(|v| v.parse::<f32>().ok()).unwrap_or(def)
}

fn param_v3(params: &[String], keys: &[&str], def: [f32; 3]) -> [f32; 3] {
    param_str(params, keys)
        .map(|s| {
            let nums: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if nums.len() >= 3 { [nums[0], nums[1], nums[2]] } else { def }
        })
        .unwrap_or(def)
}

fn param_v3_studs(params: &[String], keys: &[&str], def: [f32; 3], u_scale: f32) -> [f32; 3] {
    mf_pos_to_studs(param_v3(params, keys, def), u_scale)
}

fn resolve_attach_bone(engine: &SceneEngine, obj: &SceneObject) -> (String, [f32; 3]) {
    if let Some(ref ra) = obj.rig_attach {
        if let Some((_, bn)) = ra.split_once(':') {
            return (bn.to_string(), [0.0; 3]);
        }
        return (ra.clone(), [0.0; 3]);
    }
    if let Some(ref pn) = obj.parent {
        if let Some(sk) = engine.state.sockets.iter().find(|s| s.id == *pn) {
            let bone = sk.parent.as_deref()
                .and_then(|p| p.split_once(':').map(|(_, b)| b.to_string()))
                .unwrap_or_default();
            return (bone, sk.pos);
        }
    }
    (String::new(), [0.0; 3])
}

fn emit_vec3_track(tr: &AnimTrack, u_scale_opt: Option<f32>) -> String {
    let mut s = String::from("{");
    for (i, k) in tr.keys.iter().enumerate() {
        if i > 0 { s.push(','); }
        let v = if let Some(us) = u_scale_opt { mf_pos_to_studs(k.value, us) } else { k.value };
        s.push_str(&format!(
            "{{t={},v=Vector3.new({},{},{}),e={}}}",
            fmt_f(k.time, 3), fmt_f(v[0], 3), fmt_f(v[1], 3), fmt_f(v[2], 3), luau_str(&k.ease)
        ));
    }
    s.push('}');
    s
}

fn emit_scalar_track(tr: &AnimTrack, scale: f32) -> String {
    let mut s = String::from("{");
    for (i, k) in tr.keys.iter().enumerate() {
        if i > 0 { s.push(','); }
        s.push_str(&format!(
            "{{t={},v={},e={}}}",
            fmt_f(k.time, 3), fmt_f(k.value[0] * scale, 3), luau_str(&k.ease)
        ));
    }
    s.push('}');
    s
}

fn quat_delta_deg(a: [f32; 4], b: [f32; 4]) -> f32 {
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs().min(1.0);
    2.0 * dot.acos().to_degrees()
}

fn is_skill_vfx_object(engine: &SceneEngine, o: &SceneObject) -> bool {
    if !o.visible || o.is_ref { return false; }
    if o.kind.starts_with("vfx_")
        || matches!(o.kind.as_str(), "slash" | "dome" | "beam" | "disc" | "orb" | "ribbon" | "ribbon_curve")
    {
        return true;
    }
    if let Some(m) = engine.state.materials.get(&o.material) {
        if m.blend == "add" || m.vfx.is_some() || m.emissive_intensity > 0.8 {
            return true;
        }
    }
    if let Some(c) = engine.active_clip() {
        if c.tracks.iter().any(|tr| tr.target == o.id) {
            return true;
        }
    }
    false
}

fn emit_anim_table(engine: &SceneEngine, opts: &RobloxSkillExportOptions) -> String {
    let (Some(rig), Some(clip)) = (engine.state.rigs.values().next(), engine.active_clip()) else {
        return "nil".into();
    };
    let fps = opts.fps.clamp(10.0, 60.0);
    let u_scale = engine.studs_scale();
    let (times, all_deltas, _, _) = sample_clip_deltas(rig, clip, fps);
    let rtype = detect_rig_type(rig, None);

    // Build per-frame active bone pose maps (skipping bones rotated < 0.5 deg & zero pos)
    let mut raw_frames: Vec<(f32, BTreeMap<String, (Option<[f32; 3]>, [f32; 4])>, String, String)> = Vec::with_capacity(times.len());
    for (ti, &t) in times.iter().enumerate() {
        let deltas = &all_deltas[ti];
        let (es_name, ed_name, _, _) = frame_roblox_easing(clip, t, None);
        let mut bmap: BTreeMap<String, (Option<[f32; 3]>, [f32; 4])> = BTreeMap::new();
        for (bi, b) in rig.bones.iter().enumerate() {
            if b.name == "HumanoidRootPart" { continue; }
            let (tr, rot) = mf_delta_to_roblox_char_scaled(&deltas[bi].m, u_scale);
            let q = mat3_to_quat(&rot);
            let has_pos = tr[0].abs() > 1e-3 || tr[1].abs() > 1e-3 || tr[2].abs() > 1e-3;
            let deg = 2.0 * q[3].abs().min(1.0).acos().to_degrees();
            if !has_pos && deg < 0.5 { continue; }
            bmap.insert(b.name.clone(), (if has_pos { Some(tr) } else { None }, q));
        }
        raw_frames.push((t, bmap, es_name.to_string(), ed_name.to_string()));
    }

    // Deduplicate frames with max bone angular delta < 0.5 deg and pos delta < 0.01 studs
    let ev_tol = 0.55 / fps;
    let mut kept: Vec<usize> = Vec::new();
    for i in 0..raw_frames.len() {
        let is_edge = i == 0 || i + 1 == raw_frames.len();
        let near_ev = clip.events.iter().any(|ev| (ev.time - raw_frames[i].0).abs() <= ev_tol);
        if is_edge || near_ev || kept.is_empty() {
            kept.push(i);
            continue;
        }
        let prev = &raw_frames[*kept.last().unwrap()];
        let curr = &raw_frames[i];
        let mut changed = prev.2 != curr.2 || prev.3 != curr.3;
        if !changed {
            let mut max_deg = 0.0f32;
            let mut max_pos = 0.0f32;
            let all_keys: HashSet<&String> = prev.1.keys().chain(curr.1.keys()).collect();
            for k in all_keys {
                let (p0, q0) = prev.1.get(k).copied().unwrap_or((None, [0.0, 0.0, 0.0, 1.0]));
                let (p1, q1) = curr.1.get(k).copied().unwrap_or((None, [0.0, 0.0, 0.0, 1.0]));
                max_deg = max_deg.max(quat_delta_deg(q0, q1));
                let a = p0.unwrap_or([0.0; 3]);
                let b = p1.unwrap_or([0.0; 3]);
                max_pos = max_pos.max((a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs()));
            }
            if max_deg >= 0.5 || max_pos >= 0.01 {
                changed = true;
            }
        }
        if changed { kept.push(i); }
    }

    // Only emit hierarchy entries for bones that animate (+ their ancestor chain to HumanoidRootPart)
    let mut needed_bones: HashSet<String> = HashSet::new();
    needed_bones.insert("HumanoidRootPart".into());
    for &idx in &kept {
        for bn in raw_frames[idx].1.keys() {
            let mut cur = Some(bn.clone());
            while let Some(name) = cur {
                if !needed_bones.insert(name.clone()) { break; }
                cur = rig.bones.iter().find(|b| b.name == name).and_then(|b| b.parent.clone());
            }
        }
    }

    let mut s = format!(
        "{{\n\tname={},rig_type={},duration={},hierarchy={{",
        luau_str(&clip.name), luau_str(rtype), fmt_f(clip.duration.max(0.1), 3)
    );
    let mut first_h = true;
    for b in &rig.bones {
        if !needed_bones.contains(&b.name) { continue; }
        if !first_h { s.push(','); }
        first_h = false;
        s.push_str(&format!("{{{},{}}}", luau_str(&b.name), luau_str(b.parent.as_deref().unwrap_or(""))));
    }
    s.push_str("},frames={\n");
    for (ci, &idx) in kept.iter().enumerate() {
        let (t, ref bmap, ref es, ref ed) = raw_frames[idx];
        if ci % 2 == 0 { s.push_str("\t\t"); } else { s.push(' '); }
        s.push_str(&format!("{{{},{{", fmt_f(t, 3)));
        for (bi, (bname, (pos_opt, q))) in bmap.iter().enumerate() {
            if bi > 0 { s.push(','); }
            if let Some(tr) = pos_opt {
                s.push_str(&format!(
                    "[{}]={{{},{},{},{},{},{},{}}}",
                    luau_str(bname), fmt_f(tr[0], 3), fmt_f(tr[1], 3), fmt_f(tr[2], 3),
                    fmt_f(q[0], 4), fmt_f(q[1], 4), fmt_f(q[2], 4), fmt_f(q[3], 4)
                ));
            } else {
                s.push_str(&format!(
                    "[{}]={{{},{},{},{}}}",
                    luau_str(bname), fmt_f(q[0], 4), fmt_f(q[1], 4), fmt_f(q[2], 4), fmt_f(q[3], 4)
                ));
            }
        }
        s.push_str(&format!("}},{},{}}},", luau_str(es), luau_str(ed)));
        if ci % 2 == 1 || ci + 1 == kept.len() { s.push('\n'); }
    }
    s.push_str("}}");
    s
}

fn emit_vfx_objects_table(engine: &SceneEngine, opts: &RobloxSkillExportOptions) -> String {
    let clip_opt = engine.active_clip();
    let u_scale = engine.studs_scale();
    let mut out = String::from("{\n");
    for obj in &engine.state.objects {
        if !is_skill_vfx_object(engine, obj) { continue; }
        let mat = engine.state.materials.get(&obj.material);
        let col_hex = mat.map(|m| m.color.as_str()).unwrap_or("#ffffff");
        let blend = mat.map(|m| m.blend.as_str()).unwrap_or("add");
        let opacity = mat.map(|m| m.opacity).unwrap_or(0.92);
        let ei = mat.map(|m| m.emissive_intensity).unwrap_or(2.0);
        let raw_tex = param_str(&obj.params, &["texture", "tex"])
            .or_else(|| mat.and_then(|m| m.vfx.as_deref()))
            .unwrap_or("");
        let resolved_tex = opts.textures.get(&obj.id)
            .or_else(|| opts.textures.get(raw_tex))
            .map(|s| s.as_str())
            .unwrap_or_else(|| if raw_tex.starts_with("rbxassetid://") { raw_tex } else { "" });
        let fb = param_str(&obj.params, &["flipbook"]);

        let (attach_bone, sock_off) = resolve_attach_bone(engine, obj);
        let base_pos = mf_pos_to_studs([obj.pos[0] + sock_off[0], obj.pos[1] + sock_off[1], obj.pos[2] + sock_off[2]], u_scale);

        let mut fields: Vec<String> = vec![
            format!("id={}", luau_str(&obj.id)),
            format!("kind={}", luau_str(&obj.kind)),
            format!("color={}", c3_hex(col_hex)),
        ];
        if !attach_bone.is_empty() { fields.push(format!("attach={}", luau_str(&attach_bone))); }
        if blend != "add" { fields.push(format!("blend={}", luau_str(blend))); }
        if (opacity - 0.92).abs() > 0.005 { fields.push(format!("opacity={}", fmt_f(opacity, 3))); }
        if (ei - 2.0).abs() > 0.05 { fields.push(format!("ei={}", fmt_f(ei, 2))); }
        if !resolved_tex.is_empty() { fields.push(format!("tex={}", luau_str(resolved_tex))); }
        if let Some(f) = fb { fields.push(format!("fb={}", luau_str(f))); }
        if base_pos.iter().any(|x| x.abs() > 1e-3) {
            fields.push(format!("pos=Vector3.new({},{},{})", fmt_f(base_pos[0], 3), fmt_f(base_pos[1], 3), fmt_f(base_pos[2], 3)));
        }
        if obj.rot.iter().any(|x| x.abs() > 1e-2) {
            fields.push(format!("rot=Vector3.new({},{},{})", fmt_f(obj.rot[0], 2), fmt_f(obj.rot[1], 2), fmt_f(obj.rot[2], 2)));
        }
        if (obj.scale[0] - 1.0).abs() > 1e-3 || (obj.scale[1] - 1.0).abs() > 1e-3 || (obj.scale[2] - 1.0).abs() > 1e-3 {
            fields.push(format!("scale=Vector3.new({},{},{})", fmt_f(obj.scale[0], 3), fmt_f(obj.scale[1], 3), fmt_f(obj.scale[2], 3)));
        }

        // Kind-specific compact attributes
        let dur_global = engine.state.timeline.duration.max(0.2);
        let mat_target = format!("mat:{}", obj.material);
        let find_tr = |props: &[&str]| -> Option<&AnimTrack> {
            clip_opt.and_then(|c| {
                c.tracks.iter().find(|t| t.target == obj.id && props.contains(&t.prop.as_str()))
                    .or_else(|| c.tracks.iter().find(|t| t.target == mat_target && props.contains(&t.prop.as_str())))
            })
        };
        let tr_op = find_tr(&["opacity"]);

        match obj.kind.as_str() {
            "vfx_beam" | "vfx_ribbon" => {
                let has_explicit_ends = param_str(&obj.params, &["a0", "from", "start"]).is_some()
                    || param_str(&obj.params, &["a1", "to", "end"]).is_some();
                let r_m = param_f32(&obj.params, &["r", "rad", "radius"], 0.0);
                let (a0, a1, c0, c1) = if obj.kind == "vfx_ribbon" && !has_explicit_ends && r_m > 0.01 {
                    let a0 = mf_pos_to_studs([-r_m, -r_m * 0.35, 0.0], u_scale);
                    let a1 = mf_pos_to_studs([r_m, r_m * 0.35, 0.0], u_scale);
                    let c0 = param_f32(&obj.params, &["curve0", "c0"], r_m * 1.45) * u_scale;
                    let c1 = param_f32(&obj.params, &["curve1", "c1"], -r_m * 1.45) * u_scale;
                    (a0, a1, c0, c1)
                } else {
                    let a0 = param_v3_studs(&obj.params, &["a0", "from", "start"], [0.0, 0.0, 0.0], u_scale);
                    let a1 = param_v3_studs(&obj.params, &["a1", "to", "end"], [0.0, 0.0, 2.4], u_scale);
                    let c0 = param_f32(&obj.params, &["curve0", "c0"], if obj.kind == "vfx_ribbon" { 0.4 } else { 0.0 }) * u_scale;
                    let c1 = param_f32(&obj.params, &["curve1", "c1"], if obj.kind == "vfx_ribbon" { -0.4 } else { 0.0 }) * u_scale;
                    (a0, a1, c0, c1)
                };
                let w0 = param_f32(&obj.params, &["w0", "width0", "w", "width"], 0.35) * u_scale;
                let w1 = param_f32(&obj.params, &["w1", "width1"], 0.05) * u_scale;
                let tspd = param_f32(&obj.params, &["tex_speed", "speed"], 1.5);
                fields.push(format!("a0=Vector3.new({},{},{})", fmt_f(a0[0], 3), fmt_f(a0[1], 3), fmt_f(a0[2], 3)));
                fields.push(format!("a1=Vector3.new({},{},{})", fmt_f(a1[0], 3), fmt_f(a1[1], 3), fmt_f(a1[2], 3)));
                if c0.abs() > 1e-3 { fields.push(format!("curve0={}", fmt_f(c0, 3))); }
                if c1.abs() > 1e-3 { fields.push(format!("curve1={}", fmt_f(c1, 3))); }
                fields.push(format!("w0={},w1={},tex_speed={}", fmt_f(w0, 3), fmt_f(w1, 3), fmt_f(tspd, 2)));
                if obj.kind == "vfx_ribbon" {
                    let ospd = param_f32(&obj.params, &["orbit_speed"], 0.0);
                    let taper = param_f32(&obj.params, &["taper"], 0.15);
                    if r_m > 0.01 { fields.push(format!("r={}", fmt_f(r_m * u_scale, 3))); }
                    if ospd.abs() > 1e-3 { fields.push(format!("orbit_speed={}", fmt_f(ospd, 2))); }
                    fields.push(format!("taper={}", fmt_f(taper, 3)));
                }
            }
            "vfx_trail" => {
                let w0 = param_f32(&obj.params, &["w0", "width0", "w", "width"], 0.35) * u_scale;
                let w1 = param_f32(&obj.params, &["w1", "width1"], 0.05) * u_scale;
                let life = param_f32(&obj.params, &["life", "lifetime"], 0.45);
                fields.push(format!("w0={},w1={},life={}", fmt_f(w0, 3), fmt_f(w1, 3), fmt_f(life, 3)));
            }
            "vfx_lightning" => {
                let a0 = param_v3_studs(&obj.params, &["a0", "from", "start"], [0.0, 0.0, 0.0], u_scale);
                let a1 = param_v3_studs(&obj.params, &["a1", "to", "end"], [0.0, 0.0, 2.4], u_scale);
                let w0 = param_f32(&obj.params, &["w0", "width0", "w", "width"], 0.14) * u_scale;
                let jag = param_f32(&obj.params, &["jag", "jitter"], 0.22) * u_scale;
                let flicker = param_f32(&obj.params, &["flicker", "hz"], 16.0);
                fields.push(format!("a0=Vector3.new({},{},{}),a1=Vector3.new({},{},{})", fmt_f(a0[0], 3), fmt_f(a0[1], 3), fmt_f(a0[2], 3), fmt_f(a1[0], 3), fmt_f(a1[1], 3), fmt_f(a1[2], 3)));
                fields.push(format!("w0={},jag={},flicker={}", fmt_f(w0, 3), fmt_f(jag, 3), fmt_f(flicker, 1)));
            }
            "vfx_orb" => {
                let r = param_f32(&obj.params, &["r", "rad", "radius"], 0.42) * u_scale;
                let halo = param_f32(&obj.params, &["halo", "shell"], 1.42);
                fields.push(format!("orb_r={},orb_halo={}", fmt_f(r, 3), fmt_f(halo, 3)));
            }
            "vfx_ring" => {
                let ef = param_f32(&obj.params, &["expand_from", "from_r", "r0"], 0.35) * u_scale;
                let et = param_f32(&obj.params, &["expand_to", "to_r", "r1", "r"], 2.2) * u_scale;
                let tilt = param_v3(&obj.params, &["tilt"], [0.0, 0.0, 0.0]);
                let t0 = param_f32(&obj.params, &["t0", "start"], -1.0);
                let t0 = if t0 >= 0.0 {
                    t0
                } else {
                    tr_op.and_then(|tr| tr.keys.iter().find(|k| k.value[0] > 0.01).map(|k| k.time)).unwrap_or(0.0)
                };
                let t1 = param_f32(&obj.params, &["t1", "end"], -1.0);
                let t1 = if t1 > t0 {
                    t1
                } else {
                    let p_dur = param_f32(&obj.params, &["dur", "life"], -1.0);
                    if p_dur > 0.02 {
                        (t0 + p_dur).min(dur_global)
                    } else {
                        tr_op.and_then(|tr| tr.keys.iter().rev().find(|k| k.time > t0).map(|k| k.time))
                            .unwrap_or(dur_global)
                    }
                }.max(t0 + 0.05);
                fields.push(format!("expand_from={},expand_to={},t0={},t1={}", fmt_f(ef, 3), fmt_f(et, 3), fmt_f(t0, 3), fmt_f(t1, 3)));
                if tilt.iter().any(|x| x.abs() > 1e-2) {
                    fields.push(format!("tilt=Vector3.new({},{},{})", fmt_f(tilt[0], 1), fmt_f(tilt[1], 1), fmt_f(tilt[2], 1)));
                }
            }
            "vfx_burst" => {
                let count = param_f32(&obj.params, &["count", "n"], 24.0).round() as u32;
                let speed = param_f32(&obj.params, &["speed", "spd"], 4.5) * u_scale;
                let spread = param_f32(&obj.params, &["spread", "angle"], 45.0);
                let life = param_f32(&obj.params, &["life", "lifetime"], 0.45);
                let w0 = param_f32(&obj.params, &["w0", "size", "w"], 0.25) * u_scale;
                let vp = !matches!(param_str(&obj.params, &["velocity_parallel", "vel_par"]), Some("false" | "0"));
                fields.push(format!("count={},speed={},spread={},life={},w0={},vel_par={}", count, fmt_f(speed, 2), fmt_f(spread, 1), fmt_f(life, 3), fmt_f(w0, 3), vp));
            }
            "vfx_mesh" | "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_dome" => {
                let r = param_f32(&obj.params, &["r", "rad", "radius", "r1"], 1.45) * u_scale;
                let h = param_f32(&obj.params, &["h", "height", "len"], r * 1.4) * u_scale;
                let uvs = param_f32(&obj.params, &["uv_scroll", "tex_speed", "scroll"], 1.8);
                let mid = opts.meshes.get(&obj.id).map(|s| s.as_str())
                    .or_else(|| param_str(&obj.params, &["mesh_id", "mesh"]))
                    .unwrap_or("");
                fields.push(format!("r={},h={},uv_scroll={}", fmt_f(r, 3), fmt_f(h, 3), fmt_f(uvs, 2)));
                if !mid.is_empty() { fields.push(format!("mesh_id={}", luau_str(mid))); }
            }
            "vfx_debris" => {
                let count = param_f32(&obj.params, &["count", "n"], 10.0).round() as u32;
                let r = param_f32(&obj.params, &["r", "rad", "radius"], 0.65) * u_scale;
                let speed = param_f32(&obj.params, &["speed", "spd"], 3.6) * u_scale;
                let sz = param_f32(&obj.params, &["size", "s"], 0.16) * u_scale;
                fields.push(format!("count={},r={},speed={},size={}", count, fmt_f(r, 2), fmt_f(speed, 2), fmt_f(sz, 2)));
            }
            "vfx_ground_crack" => {
                let r = param_f32(&obj.params, &["r", "rad", "radius"], 2.0) * u_scale;
                fields.push(format!("r={}", fmt_f(r, 2)));
            }
            _ => {}
        }

        if let Some(os) = param_str(&obj.params, &["orbit"]) {
            let nums: Vec<f32> = os.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if !nums.is_empty() {
                fields.push(format!(
                    "orbit={{r={},speed={},h={}}}",
                    fmt_f(nums.first().copied().unwrap_or(0.7) * u_scale, 3),
                    fmt_f(nums.get(2).copied().unwrap_or(3.2), 2),
                    fmt_f(nums.get(3).copied().unwrap_or(0.5) * u_scale, 3)
                ));
            }
        }

        if let Some(tr) = find_tr(&["pos"]) { fields.push(format!("k_pos={}", emit_vec3_track(tr, Some(u_scale)))); }
        if let Some(tr) = find_tr(&["rot"]) { fields.push(format!("k_rot={}", emit_vec3_track(tr, None))); }
        if let Some(tr) = find_tr(&["scale"]) { fields.push(format!("k_scale={}", emit_vec3_track(tr, None))); }
        if let Some(tr) = tr_op { fields.push(format!("k_opacity={}", emit_scalar_track(tr, 1.0))); }
        if let Some(tr) = find_tr(&["width"]) { fields.push(format!("k_width={}", emit_scalar_track(tr, u_scale))); }
        if let Some(tr) = find_tr(&["color"]) { fields.push(format!("k_color={}", emit_vec3_track(tr, None))); }
        if let Some(tr) = find_tr(&["intensity", "emissive"]) { fields.push(format!("k_intensity={}", emit_scalar_track(tr, 1.0))); }

        out.push_str(&format!("\t{{{}}},\n", fields.join(",")));
    }
    out.push('}');
    out
}

fn emit_emitters_table(engine: &SceneEngine, opts: &RobloxSkillExportOptions) -> String {
    let u_scale = engine.studs_scale();
    let mut out = String::from("{");
    let enabled: Vec<_> = engine.state.emitters.iter().filter(|e| e.enabled).collect();
    if !enabled.is_empty() { out.push('\n'); }
    for em in enabled {
        let attach = em.parent.as_deref().and_then(|p| p.split_once(':').map(|(_, b)| b)).unwrap_or("");
        let pos = mf_pos_to_studs(em.pos, u_scale);
        let raw_tex = em.vfx.as_deref().unwrap_or("");
        let resolved_tex = opts.textures.get(&em.id)
            .or_else(|| opts.textures.get(raw_tex))
            .map(|s| s.as_str())
            .unwrap_or_else(|| if raw_tex.starts_with("rbxassetid://") { raw_tex } else { "" });
        out.push_str(&format!(
            "\t{{id={},attach={},pos=Vector3.new({},{},{}),count={},interval={},life={},speed={},size0={},size1={},c1={},c2={},blend={},tex={}}},\n",
            luau_str(&em.id), luau_str(attach), fmt_f(pos[0], 3), fmt_f(pos[1], 3), fmt_f(pos[2], 3),
            em.count, fmt_f(em.interval, 3), fmt_f(em.lifetime, 3), fmt_f(em.speed * u_scale, 3),
            fmt_f(em.size_start * u_scale, 3), fmt_f(em.size_end * u_scale, 3),
            c3_hex(&em.c1), c3_hex(&em.c2), luau_str(&em.blend), luau_str(resolved_tex)
        ));
    }
    out.push('}');
    out
}

fn emit_events_table(engine: &SceneEngine, dur: f32) -> String {
    let Some(clip) = engine.active_clip() else { return "{}".into(); };
    if clip.events.is_empty() && clip.hitstops.is_empty() { return "{}".into(); }
    let mut items: Vec<(f32, String)> = clip.events.iter().map(|ev| {
        let t = ev.time.clamp(0.0, dur);
        (t, format!("{{t={},name={},arg={}}}", fmt_f(t, 3), luau_str(&ev.name), luau_str(&ev.arg)))
    }).collect();
    for hs in &clip.hitstops {
        let t = hs.time.clamp(0.0, dur);
        let arg = format!("{},{}", fmt_f(hs.dur, 3), fmt_f(hs.scale, 3));
        items.push((t, format!("{{t={},name=\"hitstop\",arg={}}}", fmt_f(t, 3), luau_str(&arg))));
    }
    items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let rows: Vec<String> = items.into_iter().map(|(_, s)| s).collect();
    format!("{{{}}}", rows.join(","))
}

#[allow(dead_code)]
pub fn build_roblox_skill_luau(engine: &SceneEngine, opts: &RobloxSkillExportOptions) -> String {
    build_roblox_skill_luau_split(engine, opts).0
}

pub fn build_roblox_skill_luau_split(engine: &SceneEngine, opts: &RobloxSkillExportOptions) -> (String, Option<String>) {
    let dur = engine.state.timeline.duration.max(0.2);
    let safe_name = opts.skill_name.replace(['\r', '\n'], " ");
    let origin_mode = if opts.origin_mode.eq_ignore_ascii_case("feet") { "feet" } else { "hrp" };

    let anim_tbl = emit_anim_table(engine, opts);
    let ev_tbl = emit_events_table(engine, dur);
    let vfx_tbl = emit_vfx_objects_table(engine, opts);
    let em_tbl = emit_emitters_table(engine, opts);
    let audio_tbl = {
        let mut pairs: Vec<(&String, &String)> = opts.audio.iter().collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        if pairs.is_empty() {
            "{}".to_string()
        } else {
            let rows: Vec<String> = pairs.into_iter().map(|(k, v)| format!("[{}]={}", luau_str(k), luau_str(v))).collect();
            format!("{{{}}}", rows.join(","))
        }
    };

    let mut main = String::with_capacity(12_000);
    if opts.polaris_module { main.push_str("--!strict\n"); }
    main.push_str(&format!(
        "-- MeshForge 1:1 Timeline Skill -> Roblox Polaris ({} | {}s)\n\
         local RunService, Lighting, Debris, TweenService, AnimationClipProvider = game:GetService(\"RunService\"), game:GetService(\"Lighting\"), game:GetService(\"Debris\"), game:GetService(\"TweenService\"), game:GetService(\"AnimationClipProvider\")\n",
        safe_name, fmt_f(dur, 2)
    ));

    let data_file = if opts.split_data {
        let mod_name = opts.data_module_name.clone().unwrap_or_else(|| {
            let clean: String = safe_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            format!("{}Data", if clean.is_empty() { "Skill" } else { &clean })
        });
        main.push_str(&format!(
            "local Data: any = require(script.Parent.{})\n\
             local SKILL_NAME: string, DURATION: number, DEFAULT_ORIGIN_MODE: string = Data.SKILL_NAME, Data.DURATION, Data.DEFAULT_ORIGIN_MODE\n\
             local ANIM_DATA: any, TIMELINE_EVENTS: {{any}}, VFX_OBJECTS: {{any}}, VFX_EMITTERS: {{any}}, SKILL_AUDIO: {{[string]: string}} = Data.ANIM_DATA, Data.TIMELINE_EVENTS, Data.VFX_OBJECTS, Data.VFX_EMITTERS, Data.SKILL_AUDIO or {{}}\n",
            mod_name
        ));
        let data_luau = format!(
            "--!strict\n-- MeshForge Skill Data ({})\nreturn {{\n\
             SKILL_NAME = {},\nDURATION = {},\nDEFAULT_ORIGIN_MODE = {},\n\
             ANIM_DATA = {},\nTIMELINE_EVENTS = {},\nVFX_OBJECTS = {},\nVFX_EMITTERS = {},\nSKILL_AUDIO = {},\n}}\n",
            safe_name, luau_str(&safe_name), fmt_f(dur, 3), luau_str(origin_mode),
            anim_tbl, ev_tbl, vfx_tbl, em_tbl, audio_tbl
        );
        Some(data_luau)
    } else {
        main.push_str(&format!(
            "local SKILL_NAME, DURATION, DEFAULT_ORIGIN_MODE = {}, {}, {}\n\
             local ANIM_DATA: any = {}\n\
             local TIMELINE_EVENTS: {{{{t: number, name: string, arg: string}}}} = {}\n\
             local VFX_OBJECTS: {{any}} = {}\n\
             local VFX_EMITTERS: {{any}} = {}\n\
             local SKILL_AUDIO: {{[string]: string}} = {}\n",
            luau_str(&safe_name), fmt_f(dur, 3), luau_str(origin_mode),
            anim_tbl, ev_tbl, vfx_tbl, em_tbl, audio_tbl
        ));
        None
    };

    main.push_str(SKILL_RUNTIME_LUAU);
    if opts.polaris_module {
        main.push_str("return Skill\n");
    } else {
        main.push_str("local npc = workspace:FindFirstChildWhichIsA(\"Model\")\nSkill.Play(npc, npc and npc:GetPivot() or CFrame.new(0, 4, 0), nil, nil)\n");
    }
    (main, data_file)
}
