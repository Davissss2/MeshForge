// Native Roblox Studio KeyframeSequence (.rbxmx) & 1-Command Self-Contained Luau Animation Importer
// Converts MeshForge (+Z forward, +X left) -> Roblox (-Z forward, +X right) character space
// and automatically compensates R6/R15/Custom Motor6D C0.Rotation so limbs never twist or invert.

use std::collections::HashMap;

use meshforge_engine::anim::AnimClip;
use meshforge_engine::math::{Mat4, Vec3};
use meshforge_engine::rig::RigDef;
use super::xml_escape;

const METERS_TO_STUDS: f32 = 3.57;

/// Convert a MeshForge local bone delta (`+Z` forward, `+X` left) into
/// Roblox character-space delta (`-Z` forward, `+X` right, studs) via `rotY(180deg)` conjugation.
/// Returns `(translation_studs, row_major_3x3)`.
pub(crate) fn mf_delta_to_roblox_char_scaled(m: &[f32; 16], u_scale: f32) -> ([f32; 3], [f32; 9]) {
    let t = [
        -m[12] * u_scale,
         m[13] * u_scale,
        -m[14] * u_scale,
    ];
    let r = [
         m[0], -m[4],  m[8],
        -m[1],  m[5], -m[9],
         m[2], -m[6],  m[10],
    ];
    (t, r)
}

pub(crate) fn mf_delta_to_roblox_char(m: &[f32; 16]) -> ([f32; 3], [f32; 9]) {
    mf_delta_to_roblox_char_scaled(m, METERS_TO_STUDS)
}

fn mat3_mul(a: &[f32; 9], b: &[f32; 9]) -> [f32; 9] {
    let mut o = [0.0f32; 9];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    o
}

fn mat3_transpose(a: &[f32; 9]) -> [f32; 9] {
    [a[0], a[3], a[6], a[1], a[4], a[7], a[2], a[5], a[8]]
}

fn mat3_vec(a: &[f32; 9], v: [f32; 3]) -> [f32; 3] {
    [
        a[0] * v[0] + a[1] * v[1] + a[2] * v[2],
        a[3] * v[0] + a[4] * v[1] + a[5] * v[2],
        a[6] * v[0] + a[7] * v[1] + a[8] * v[2],
    ]
}

/// Standard Roblox R6 Motor6D C0.Rotation matrix (row-major 3x3) per Part1 name.
fn r6_c0_rotation(bone_name: &str) -> Option<[f32; 9]> {
    match bone_name {
        // rot(-90, 0, -180): Right=(-1,0,0), Up=(0,0,1), Back=(0,1,0)
        "Torso" | "Head" => Some([-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0]),
        // rot(0, +90, 0): Right=(0,0,1), Up=(0,1,0), Back=(-1,0,0)
        "Right Arm" | "Right Leg" => Some([0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0]),
        // rot(0, -90, 0): Right=(0,0,-1), Up=(0,1,0), Back=(1,0,0)
        "Left Arm" | "Left Leg" => Some([0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0]),
        _ => None,
    }
}

/// Convert row-major 3x3 proper rotation matrix to unit quaternion `(qx, qy, qz, qw)` for Roblox `CFrame.new`.
pub(crate) fn mat3_to_quat(r: &[f32; 9]) -> [f32; 4] {
    let (r00, r01, r02) = (r[0], r[1], r[2]);
    let (r10, r11, r12) = (r[3], r[4], r[5]);
    let (r20, r21, r22) = (r[6], r[7], r[8]);
    let tr = r00 + r11 + r22;
    let (qx, qy, qz, qw) = if tr > 0.0 {
        let s = (tr + 1.0).max(1e-8).sqrt() * 2.0;
        ((r21 - r12) / s, (r02 - r20) / s, (r10 - r01) / s, 0.25 * s)
    } else if r00 > r11 && r00 > r22 {
        let s = (1.0 + r00 - r11 - r22).max(1e-8).sqrt() * 2.0;
        (0.25 * s, (r01 + r10) / s, (r02 + r20) / s, (r21 - r12) / s)
    } else if r11 > r22 {
        let s = (1.0 + r11 - r00 - r22).max(1e-8).sqrt() * 2.0;
        ((r01 + r10) / s, 0.25 * s, (r12 + r21) / s, (r02 - r20) / s)
    } else {
        let s = (1.0 + r22 - r00 - r11).max(1e-8).sqrt() * 2.0;
        ((r02 + r20) / s, (r12 + r21) / s, 0.25 * s, (r10 - r01) / s)
    };
    let len = (qx * qx + qy * qy + qz * qz + qw * qw).sqrt().max(1e-8);
    [qx / len, qy / len, qz / len, qw / len]
}

pub(crate) fn sample_clip_deltas(rig: &RigDef, clip: &AnimClip, fps: f32) -> (Vec<f32>, Vec<Vec<Mat4>>, Vec<Vec<usize>>, Vec<usize>) {
    let n = rig.bones.len();
    let idx_map: HashMap<&str, usize> = rig.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
    let mut parent_indices: Vec<Option<usize>> = vec![None; n];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut roots: Vec<usize> = Vec::new();
    for (i, b) in rig.bones.iter().enumerate() {
        if let Some(pi) = b.parent.as_deref().and_then(|pn| idx_map.get(pn).copied()) {
            parent_indices[i] = Some(pi);
            children[pi].push(i);
        } else {
            roots.push(i);
        }
    }

    let rest_local_inv: Vec<Mat4> = rig
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let off = if let Some(pi) = parent_indices[i] {
                let ph = rig.bones[pi].head;
                [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]]
            } else {
                b.head
            };
            Mat4::from_translation([-off[0], -off[1], -off[2]])
        })
        .collect();

    let dur = clip.duration.max(0.1);
    let sample_fps = fps.clamp(12.0, 60.0);
    let steps = ((dur * sample_fps).ceil() as usize).clamp(2, 120);

    let mut times: Vec<f32> = (0..=steps).map(|s| dur * (s as f32 / steps as f32)).collect();
    for ev in &clip.events {
        let et = ev.time.clamp(0.0, dur);
        if !times.iter().any(|&t| (t - et).abs() < 1e-3) {
            times.push(et);
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    // Identify pelvis bone & foot/leg sole contact corners for automatic ground-plane foot clamping
    // (guarantees 0.00 studs underground foot clipping on R6, R15, Humanoid, and Mixamo rigs!).
    let clip_low = clip.name.to_lowercase();
    let skip_ground_clamp = clip_low.contains("fly")
        || clip_low.contains("swim")
        || clip_low.contains("hover")
        || clip_low.contains("dive");
    let pelvis_idx = ["Torso", "LowerTorso", "Pelvis", "pelvis", "Hips", "hips", "mixamorig:Hips"]
        .iter()
        .find_map(|name| idx_map.get(name).copied());
    let foot_specs: Vec<(usize, f32, f32, f32)> = if skip_ground_clamp {
        Vec::new()
    } else {
        rig.bones
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let drop = (b.head[1] - rig.origin[1]).max(0.0);
                match b.name.as_str() {
                    "Left Leg" | "Right Leg" => Some((i, drop, 0.17, 0.17)),
                    "LeftFoot" | "RightFoot" | "foot_l" | "foot_r" | "mixamorig:LeftFoot" | "mixamorig:RightFoot" => {
                        Some((i, drop, 0.08, 0.14))
                    }
                    _ => None,
                }
            })
            .collect()
    };

    let mut all_deltas = Vec::with_capacity(times.len());
    for &t in &times {
        let (world_pose, _, _) = rig.compute_pose_matrices(Some(clip), t);
        let mut deltas = vec![Mat4::identity(); n];
        for i in 0..n {
            let local_pose = if let Some(pi) = parent_indices[i] {
                world_pose[pi].inverse().mul(world_pose[i])
            } else {
                world_pose[i]
            };
            deltas[i] = rest_local_inv[i].mul(local_pose);
        }
        // Automatic Ground-Plane Foot Clamp: check all 4 bottom sole corners of both feet/legs
        if let Some(pidx) = pelvis_idx {
            if !foot_specs.is_empty() {
                let ground_y = rig.origin[1];
                let mut min_sole_y = f32::MAX;
                for &(fi, drop, hw, hd) in &foot_specs {
                    for &sx in &[-hw, hw] {
                        for &sz in &[-hd, hd] {
                            let wp = world_pose[fi].transform_point(Vec3::new(sx, -drop, sz));
                            if wp.y < min_sole_y {
                                min_sole_y = wp.y;
                            }
                        }
                    }
                }
                if min_sole_y < ground_y {
                    let lift = ground_y - min_sole_y;
                    deltas[pidx].m[13] += lift;
                }
            }
        }
        all_deltas.push(deltas);
    }
    (times, all_deltas, children, roots)
}

/// Map MeshForge track easing + hitstops to real Roblox PoseEasingStyle / PoseEasingDirection.
/// Returns `(style_name, dir_name, xml_style_token, xml_dir_token)`.
/// Roblox PoseEasingStyle tokens: 0=Linear, 1=Constant, 2=Elastic, 3=Cubic, 4=Bounce
/// Roblox PoseEasingDirection tokens: 0=In, 1=Out, 2=InOut
pub(crate) fn frame_roblox_easing(clip: &AnimClip, t: f32, default_ease: Option<&str>) -> (&'static str, &'static str, u8, u8) {
    for hs in &clip.hitstops {
        if t >= hs.time - 0.002 && t <= hs.time + hs.dur + 0.002 && hs.scale <= 0.05 {
            return ("Constant", "InOut", 1, 2);
        }
    }
    let mut best_ease: Option<&str> = None;
    let mut best_dt = f32::MAX;
    for tr in &clip.tracks {
        for kf in &tr.keys {
            let dt = (kf.time - t).abs();
            if dt < best_dt && dt < 0.06 {
                best_dt = dt;
                best_ease = Some(kf.ease.as_str());
            }
        }
    }
    let e = best_ease.or(default_ease).unwrap_or("cubic_in_out").to_lowercase();
    match e.as_str() {
        "step" | "constant" | "impact" => ("Constant", "InOut", 1, 2),
        "elastic" | "elastic_out" | "overshoot" | "back" => ("Elastic", "Out", 2, 1),
        "bounce" => ("Bounce", "Out", 4, 1),
        "cubic_in" | "cubicin" | "ease_in" | "in" => ("Cubic", "In", 3, 0),
        "cubic_out" | "cubicout" | "ease_out" | "out" | "snap" => ("Cubic", "Out", 3, 1),
        "cubic" | "cubic_in_out" | "cubicinout" | "smooth" | "ease" | "spline" => ("Cubic", "InOut", 3, 2),
        _ => ("Linear", "InOut", 0, 2),
    }
}

fn emit_pose_tree(
    out: &mut String,
    rig: &RigDef,
    is_r6: bool,
    children: &[Vec<usize>],
    deltas: &[Mat4],
    bone_idx: usize,
    ease_tokens: (u8, u8),
    indent: &str,
    u_scale: f32,
) {
    let b = &rig.bones[bone_idx];
    let (mut t, mut r) = mf_delta_to_roblox_char_scaled(&deltas[bone_idx].m, u_scale);
    if is_r6 {
        if let Some(rc0) = r6_c0_rotation(&b.name) {
            let rc0_inv = mat3_transpose(&rc0);
            t = mat3_vec(&rc0_inv, t);
            r = mat3_mul(&mat3_mul(&rc0_inv, &r), &rc0);
        }
    }
    let weight = if b.name == "HumanoidRootPart" { 0 } else { 1 };
    out.push_str(&format!(
        "{ind}<Item class=\"Pose\">\n\
         {ind}  <Properties>\n\
         {ind}    <string name=\"Name\">{name}</string>\n\
         {ind}    <float name=\"Weight\">{w}</float>\n\
         {ind}    <token name=\"EasingStyle\">{es}</token>\n\
         {ind}    <token name=\"EasingDirection\">{ed}</token>\n\
         {ind}    <CoordinateFrame name=\"CFrame\"><X>{tx:.4}</X><Y>{ty:.4}</Y><Z>{tz:.4}</Z>\
         <R00>{r00:.5}</R00><R01>{r01:.5}</R01><R02>{r02:.5}</R02>\
         <R10>{r10:.5}</R10><R11>{r11:.5}</R11><R12>{r12:.5}</R12>\
         <R20>{r20:.5}</R20><R21>{r21:.5}</R21><R22>{r22:.5}</R22></CoordinateFrame>\n\
         {ind}  </Properties>\n",
        ind = indent,
        name = xml_escape(&b.name),
        w = weight,
        es = ease_tokens.0,
        ed = ease_tokens.1,
        tx = t[0], ty = t[1], tz = t[2],
        r00 = r[0], r01 = r[1], r02 = r[2],
        r10 = r[3], r11 = r[4], r12 = r[5],
        r20 = r[6], r21 = r[7], r22 = r[8],
    ));
    let child_ind = format!("{}  ", indent);
    for &ci in &children[bone_idx] {
        emit_pose_tree(out, rig, is_r6, children, deltas, ci, ease_tokens, &child_ind, u_scale);
    }
    out.push_str(&format!("{}</Item>\n", indent));
}

/// Emit a `<Item class="KeyframeSequence">...</Item>` XML fragment for embedding inside a Model (`AnimSaves`)
/// or wrapping in a standalone `<roblox version="4">...</roblox>` `.rbxmx` file.
#[allow(dead_code)]
pub fn build_keyframe_sequence_item(rig: &RigDef, clip: &AnimClip, fps: f32, base_indent: &str) -> String {
    build_keyframe_sequence_item_scaled(rig, clip, fps, base_indent, METERS_TO_STUDS)
}

pub fn build_keyframe_sequence_item_scaled(rig: &RigDef, clip: &AnimClip, fps: f32, base_indent: &str, u_scale: f32) -> String {
    build_keyframe_sequence_item_ex(rig, clip, fps, base_indent, u_scale, None, true)
}

pub fn build_keyframe_sequence_item_ex(
    rig: &RigDef,
    clip: &AnimClip,
    fps: f32,
    base_indent: &str,
    u_scale: f32,
    rig_type_hint: Option<&str>,
    looping: bool,
) -> String {
    if rig.bones.is_empty() {
        return String::new();
    }
    let resolved_rig = detect_rig_type(rig, rig_type_hint);
    let is_r6 = resolved_rig == "r6";
    let (times, all_deltas, children, roots) = sample_clip_deltas(rig, clip, fps);
    let dur = clip.duration.max(0.1);

    let mut out = format!(
        "{ind}<Item class=\"KeyframeSequence\">\n\
         {ind}  <Properties>\n\
         {ind}    <string name=\"Name\">{name}</string>\n\
         {ind}    <bool name=\"Loop\">{loop_s}</bool>\n\
         {ind}    <token name=\"Priority\">2</token>\n\
         {ind}  </Properties>\n",
        ind = base_indent,
        name = xml_escape(&clip.name),
        loop_s = if looping { "true" } else { "false" },
    );

    let kf_ind = format!("{}  ", base_indent);
    let pose_ind = format!("{}    ", base_indent);
    let baked_dense = times.len() >= 6;
    for (ti, &t) in times.iter().enumerate() {
        let deltas = &all_deltas[ti];
        out.push_str(&format!(
            "{ind}<Item class=\"Keyframe\">\n\
             {ind}  <Properties>\n\
             {ind}    <string name=\"Name\">Keyframe</string>\n\
             {ind}    <float name=\"Time\">{t:.4}</float>\n\
             {ind}  </Properties>\n",
            ind = kf_ind,
            t = t,
        ));
        let (_, _, raw_es, raw_ed) = frame_roblox_easing(clip, t, None);
        // Densely baked 24-60fps keyframes already encode exact easing curves -> emit Linear (0) to eliminate
        // Roblox Cubic start-stop stutter while preserving Constant (1) on hitstop/step impact frames!
        let (es_tok, ed_tok) = if baked_dense && raw_es != 1 { (0u8, 2u8) } else { (raw_es, raw_ed) };
        for &ri in &roots {
            emit_pose_tree(&mut out, rig, is_r6, &children, deltas, ri, (es_tok, ed_tok), &pose_ind, u_scale);
        }
        for ev in &clip.events {
            if (ev.time.clamp(0.0, dur) - t).abs() < 1e-3 {
                out.push_str(&format!(
                    "{ind}<Item class=\"KeyframeMarker\">\n\
                     {ind}  <Properties>\n\
                     {ind}    <string name=\"Name\">{ename}</string>\n\
                     {ind}    <string name=\"Value\">{eval}</string>\n\
                     {ind}  </Properties>\n\
                     {ind}</Item>\n",
                    ind = pose_ind,
                    ename = xml_escape(&ev.name),
                    eval = xml_escape(&ev.arg),
                ));
            }
        }
        out.push_str(&format!("{}</Item>\n", kf_ind));
    }
    out.push_str(&format!("{}</Item>\n", base_indent));
    out
}

#[allow(dead_code)]
pub fn build_keyframe_sequence_rbxmx(rig: &RigDef, clip: &AnimClip, fps: f32) -> String {
    build_keyframe_sequence_rbxmx_scaled(rig, clip, fps, METERS_TO_STUDS)
}

pub fn build_keyframe_sequence_rbxmx_scaled(rig: &RigDef, clip: &AnimClip, fps: f32, u_scale: f32) -> String {
    build_keyframe_sequence_rbxmx_ex(rig, clip, fps, u_scale, None, true)
}

pub fn build_keyframe_sequence_rbxmx_ex(
    rig: &RigDef,
    clip: &AnimClip,
    fps: f32,
    u_scale: f32,
    rig_type_hint: Option<&str>,
    looping: bool,
) -> String {
    let mut xml = String::from("<roblox version=\"4\">\n");
    xml.push_str(&build_keyframe_sequence_item_ex(rig, clip, fps, "  ", u_scale, rig_type_hint, looping));
    xml.push_str("</roblox>\n");
    xml
}

pub(crate) fn luau_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

#[derive(Clone, Debug, Default)]
pub struct RobloxAnimExportOptions {
    pub dest_replicated: bool, // true -> export KeyframeSequence straight to ReplicatedStorage.<dest_folder>
    pub dest_folder: Option<String>, // custom ReplicatedStorage subfolder/path (default "Animations", e.g. "AnimationSources")
    pub polaris_module: bool,  // true -> emit --!strict ModuleScript ready for `polaris push`
    pub default_ease: Option<String>,
    pub rig_type: Option<String>, // optional explicit "r6" | "r15" | "skinned" | "custom"
    pub studs_scale: Option<f32>, // None -> 3.57 (meters), Some(engine.studs_scale()) -> 1.0 in `units studs`
    pub bone_transform_luau: bool, // true -> emit standalone Bone.Transform runtime Luau player (pre-Creator Hub)
}

pub(crate) fn detect_rig_type(rig: &RigDef, hint: Option<&str>) -> &'static str {
    if let Some(h) = hint {
        let low = h.trim().to_lowercase();
        if low == "r6" { return "r6"; }
        if low == "r15" { return "r15"; }
        if low == "skinned" || low == "skinned_mesh" || low == "skeletal" { return "skinned"; }
        if low == "custom" { return "custom"; }
    }
    let has = |name: &str| rig.bones.iter().any(|b| b.name == name);
    if has("UpperTorso") || has("LowerTorso") || has("RightUpperArm") || has("LeftUpperArm") {
        "r15"
    } else if has("Torso") && (has("Right Arm") || has("Left Arm") || has("Right Leg") || has("Left Leg")) {
        "r6"
    } else {
        "skinned"
    }
}

/// Emit a 1-command, self-contained Roblox Studio Luau Animation Importer + Player.
#[allow(dead_code)]
pub fn build_roblox_anim_luau(
    rig: &RigDef,
    clip: &AnimClip,
    fps: f32,
    looping: bool,
    target_npc: &str,
    auto_play: bool,
) -> String {
    build_roblox_anim_luau_ex(rig, clip, fps, looping, target_npc, auto_play, &RobloxAnimExportOptions::default())
}

pub fn build_roblox_anim_luau_ex(
    rig: &RigDef,
    clip: &AnimClip,
    fps: f32,
    looping: bool,
    target_npc: &str,
    auto_play: bool,
    opts: &RobloxAnimExportOptions,
) -> String {
    if opts.bone_transform_luau {
        return super::roblox_anim_bone::build_roblox_bone_transform_luau(
            rig, clip, fps, looping, target_npc, auto_play, opts,
        );
    }
    let (times, all_deltas, _, _) = sample_clip_deltas(rig, clip, fps);
    let dur = clip.duration.max(0.1);
    let safe_clip = clip.name.replace(['\r', '\n'], " ");

    let mut out = String::with_capacity(9216);
    if opts.polaris_module {
        out.push_str("--!strict\n-- MeshForge Polaris Animation Module (Motor6D + Skinned Mesh Bone.Transform + Real Easing)\nlocal AnimAsset = {}\n\nfunction AnimAsset.Build(targetParent: Instance?): KeyframeSequence\n");
    }
    let dest_folder = opts.dest_folder.as_deref()
        .map(|s| s.trim().trim_start_matches("ReplicatedStorage.").trim_start_matches("ReplicatedStorage/"))
        .filter(|s| !s.is_empty())
        .unwrap_or("Animations");
    let rig_type = detect_rig_type(rig, opts.rig_type.as_deref());
    out.push_str(&format!(
        "-- MeshForge Roblox Animation Importer (R6/R15 Motor6D + Skinned Mesh Bone.Transform + CubicInOut/Elastic/Constant Easing)\n\
         -- Clip: {} | Duration: {:.2}s | Frames: {} | Rig: {} | Target: {} | ReplicatedStorage: {}\n\
         local CLIP_NAME = {}\n\
         local TARGET_NPC = {}\n\
         local RIG_TYPE = {}\n\
         local LOOPED = {}\n\
         local AUTO_PLAY = {}\n\
         local DEST_REPLICATED = {}\n\
         local DEST_FOLDER = {}\n\
         local POLARIS_MODE = {}\n\
         local DURATION = {:.4}\n\n\
         local FRAMES = {{\n",
        safe_clip, dur, times.len(), rig_type,
        if opts.dest_replicated { format!("ReplicatedStorage.{}", dest_folder) } else if target_npc.is_empty() { "<auto>".to_string() } else { target_npc.to_string() },
        opts.dest_replicated,
        luau_str(&safe_clip),
        luau_str(target_npc),
        luau_str(rig_type),
        if looping { "true" } else { "false" },
        if auto_play && !opts.dest_replicated && !opts.polaris_module { "true" } else { "false" },
        if opts.dest_replicated { "true" } else { "false" },
        luau_str(dest_folder),
        if opts.polaris_module { "true" } else { "false" },
        dur,
    ));

    let baked_dense = times.len() >= 6;
    for (ti, &t) in times.iter().enumerate() {
        let deltas = &all_deltas[ti];
        let (raw_es_name, raw_ed_name, raw_es_tok, _) = frame_roblox_easing(clip, t, opts.default_ease.as_deref());
        let (es_name, ed_name) = if baked_dense && opts.default_ease.is_none() && raw_es_tok != 1 {
            ("Linear", "InOut")
        } else {
            (raw_es_name, raw_ed_name)
        };
        out.push_str(&format!("  {{{:.4}, {{", t));
        let mut first = true;
        for (bi, b) in rig.bones.iter().enumerate() {
            if b.name == "HumanoidRootPart" { continue; }
            let (tr, rot) = mf_delta_to_roblox_char_scaled(&deltas[bi].m, opts.studs_scale.unwrap_or(METERS_TO_STUDS));
            let q = mat3_to_quat(&rot);
            let has_pos = tr[0].abs() > 1e-4 || tr[1].abs() > 1e-4 || tr[2].abs() > 1e-4;
            let has_rot = (1.0 - q[3].abs()) > 1e-5;
            if !has_pos && !has_rot { continue; }
            if !first { out.push_str(", "); }
            first = false;
            if has_pos {
                out.push_str(&format!(
                    "[{}]={{{:.4},{:.4},{:.4},{:.5},{:.5},{:.5},{:.5}}}",
                    luau_str(&b.name), tr[0], tr[1], tr[2], q[0], q[1], q[2], q[3]
                ));
            } else {
                out.push_str(&format!(
                    "[{}]={{{:.5},{:.5},{:.5},{:.5}}}",
                    luau_str(&b.name), q[0], q[1], q[2], q[3]
                ));
            }
        }
        out.push_str(&format!("}}, {}, {}}},\n", luau_str(es_name), luau_str(ed_name)));
    }
    out.push_str("}\n\nlocal EVENTS = {\n");
    for ev in &clip.events {
        out.push_str(&format!(
            "  {{{:.4}, {}, {}}},\n",
            ev.time.clamp(0.0, dur),
            luau_str(&ev.name),
            luau_str(&ev.arg),
        ));
    }
    out.push_str("}\n\nlocal RIG_HIERARCHY = {\n");
    for b in &rig.bones {
        out.push_str(&format!(
            "  {{ {}, {} }},\n",
            luau_str(&b.name),
            luau_str(b.parent.as_deref().unwrap_or("")),
        ));
    }
    out.push_str("}\n\n");
    out.push_str(ROBLOX_ANIM_IMPORTER_RUNTIME);
    if opts.polaris_module {
        out.push_str("\n\treturn kfs\nend\n\nreturn AnimAsset\n");
    }
    out
}

const ROBLOX_ANIM_IMPORTER_RUNTIME: &str = r#"-- Auto-locate target NPC (Motor6D Humanoid OR Skinned Mesh Bone Model) OR export straight to ReplicatedStorage.Animations
local Selection = game:GetService("Selection")
local ReplicatedStorage = game:GetService("ReplicatedStorage")

local function isRigModel(m)
    if not m or not m:IsA("Model") then return false end
    return m:FindFirstChildOfClass("Humanoid") ~= nil
        or m:FindFirstChildOfClass("AnimationController") ~= nil
        or m:FindFirstChildWhichIsA("Bone", true) ~= nil
end

local function findTargetNpc()
    if DEST_REPLICATED or POLARIS_MODE then return nil end
    if TARGET_NPC ~= "" then
        local exact = workspace:FindFirstChild(TARGET_NPC, true)
        if isRigModel(exact) then return exact end
    end
    for _, sel in ipairs(Selection:Get()) do
        if isRigModel(sel) then return sel end
    end
    for _, obj in ipairs(workspace:GetDescendants()) do
        if (obj:IsA("Humanoid") or obj:IsA("AnimationController")) and obj.Parent and obj.Parent:IsA("Model") then
            return obj.Parent
        end
    end
    for _, obj in ipairs(workspace:GetDescendants()) do
        if obj:IsA("Bone") then
            local m = obj:FindFirstAncestorOfClass("Model")
            if m then return m end
        end
    end
    return nil
end

local npc = findTargetNpc()
local hum = npc and npc:FindFirstChildOfClass("Humanoid") or nil

-- Cross-archetype bone alias map so R6, R15, Humanoid & Mixamo clips work on ANY Roblox NPC
local ALIASES = {
    ["Torso"] = { "Torso", "LowerTorso", "UpperTorso", "hips", "mixamorig:Hips" },
    ["LowerTorso"] = { "LowerTorso", "Torso", "hips", "mixamorig:Hips" },
    ["UpperTorso"] = { "UpperTorso", "chest", "spine", "mixamorig:Spine2", "mixamorig:Spine" },
    ["Head"] = { "Head", "head", "mixamorig:Head" },
    ["Left Arm"] = { "Left Arm", "LeftUpperArm", "upper_arm_l", "mixamorig:LeftArm" },
    ["Right Arm"] = { "Right Arm", "RightUpperArm", "upper_arm_r", "mixamorig:RightArm" },
    ["Left Leg"] = { "Left Leg", "LeftUpperLeg", "thigh_l", "mixamorig:LeftUpLeg" },
    ["Right Leg"] = { "Right Leg", "RightUpperLeg", "thigh_r", "mixamorig:RightUpLeg" },
    ["LeftUpperArm"] = { "LeftUpperArm", "Left Arm", "upper_arm_l", "mixamorig:LeftArm" },
    ["LeftLowerArm"] = { "LeftLowerArm", "lower_arm_l", "mixamorig:LeftForeArm" },
    ["LeftHand"] = { "LeftHand", "hand_l", "mixamorig:LeftHand" },
    ["RightUpperArm"] = { "RightUpperArm", "Right Arm", "upper_arm_r", "mixamorig:RightArm" },
    ["RightLowerArm"] = { "RightLowerArm", "lower_arm_r", "mixamorig:RightForeArm" },
    ["RightHand"] = { "RightHand", "hand_r", "mixamorig:RightHand" },
    ["LeftUpperLeg"] = { "LeftUpperLeg", "Left Leg", "thigh_l", "mixamorig:LeftUpLeg" },
    ["LeftLowerLeg"] = { "LeftLowerLeg", "shin_l", "mixamorig:LeftLeg" },
    ["LeftFoot"] = { "LeftFoot", "foot_l", "mixamorig:LeftFoot" },
    ["RightUpperLeg"] = { "RightUpperLeg", "Right Leg", "thigh_r", "mixamorig:RightUpLeg" },
    ["RightLowerLeg"] = { "RightLowerLeg", "shin_r", "mixamorig:RightLeg" },
    ["RightFoot"] = { "RightFoot", "foot_r", "mixamorig:RightFoot" },
}

local function toCharCF(d)
    if #d == 7 then
        return CFrame.new(d[1], d[2], d[3], d[4], d[5], d[6], d[7])
    end
    return CFrame.new(0, 0, 0, d[1], d[2], d[3], d[4])
end

local function lookupDelta(partName, boneMap)
    if boneMap[partName] then return toCharCF(boneMap[partName]) end
    local list = ALIASES[partName]
    if list then
        for _, cand in ipairs(list) do
            if boneMap[cand] then return toCharCF(boneMap[cand]) end
        end
    end
    return nil
end

-- Introspect Motor6D hierarchy + Skinned Mesh Bone hierarchy (or fallback to RIG_HIERARCHY for ReplicatedStorage.Animations)
local childrenOf = {}
local motorOf = {}
local boneOf = {}
local hasParent = {}
local allParts = {}

if npc then
    for _, d in ipairs(npc:GetDescendants()) do
        if d:IsA("Motor6D") and d.Part0 and d.Part1 then
            local p0, p1 = d.Part0.Name, d.Part1.Name
            motorOf[p1] = d
            hasParent[p1] = true
            allParts[p0] = true
            allParts[p1] = true
            childrenOf[p0] = childrenOf[p0] or {}
            table.insert(childrenOf[p0], p1)
        elseif d:IsA("Bone") then
            boneOf[d.Name] = d
            allParts[d.Name] = true
            local p = d.Parent
            if p and (p:IsA("Bone") or p:IsA("BasePart")) then
                hasParent[d.Name] = true
                allParts[p.Name] = true
                childrenOf[p.Name] = childrenOf[p.Name] or {}
                table.insert(childrenOf[p.Name], d.Name)
            end
        end
    end
end
if next(allParts) == nil then
    for _, entry in ipairs(RIG_HIERARCHY) do
        local bn, pn = entry[1], entry[2]
        allParts[bn] = true
        if pn ~= "" then
            hasParent[bn] = true
            allParts[pn] = true
            childrenOf[pn] = childrenOf[pn] or {}
            table.insert(childrenOf[pn], bn)
        end
    end
end

local rootNames = {}
if RIG_TYPE == "skinned" or RIG_TYPE == "custom" then
    for _, entry in ipairs(RIG_HIERARCHY) do
        local bn, pn = entry[1], entry[2]
        if pn == "" and allParts[bn] then
            table.insert(rootNames, bn)
        end
    end
end
if #rootNames == 0 then
    if allParts["HumanoidRootPart"] then
        table.insert(rootNames, "HumanoidRootPart")
    else
        for pname in pairs(allParts) do
            if not hasParent[pname] then table.insert(rootNames, pname) end
        end
    end
end
local rootName = rootNames[1] or "HumanoidRootPart"

-- Destination: ReplicatedStorage.<DEST_FOLDER> (supports dotted paths e.g. "AnimationSources" or "Shared.AnimationSources") OR npc.AnimSaves
local destContainer
if DEST_REPLICATED or not npc then
    local cur = ReplicatedStorage
    for _, seg in ipairs(string.split(string.gsub(DEST_FOLDER ~= "" and DEST_FOLDER or "Animations", "/", "."), ".")) do
        if seg ~= "" then
            local nxt = cur:FindFirstChild(seg)
            if not nxt then
                nxt = Instance.new("Folder")
                nxt.Name = seg
                nxt.Parent = cur
            end
            cur = nxt
        end
    end
    destContainer = cur
else
    local animSaves = npc:FindFirstChild("AnimSaves")
    if not animSaves then
        animSaves = Instance.new("Model")
        animSaves.Name = "AnimSaves"
        animSaves.Parent = npc
    end
    destContainer = animSaves
end
local oldKfs = destContainer:FindFirstChild(CLIP_NAME)
if oldKfs then oldKfs:Destroy() end

local kfs = Instance.new("KeyframeSequence")
kfs.Name = CLIP_NAME
kfs.Loop = LOOPED
kfs.Priority = Enum.AnimationPriority.Action4
kfs:SetAttribute("MeshForgeDuration", DURATION)
kfs.Parent = destContainer

local function resolveEaseStyle(name)
    if name == "Constant" then return Enum.PoseEasingStyle.Constant end
    if name == "Elastic" then return Enum.PoseEasingStyle.Elastic end
    if name == "Cubic" then return Enum.PoseEasingStyle.Cubic end
    if name == "Bounce" then return Enum.PoseEasingStyle.Bounce end
    return Enum.PoseEasingStyle.Linear
end
local function resolveEaseDir(name)
    if name == "In" then return Enum.PoseEasingDirection.In end
    if name == "Out" then return Enum.PoseEasingDirection.Out end
    return Enum.PoseEasingDirection.InOut
end

-- Static fallback Motor6D.C0.Rotation tables for dest="replicated" / POLARIS_MODE (when motorOf[partName] == nil)
local R6_ROOT = CFrame.new(0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 1, 0)
local R6_R    = CFrame.new(0, 0, 0,  0, 0, 1, 0, 1, 0, -1, 0, 0)
local R6_L    = CFrame.new(0, 0, 0,  0, 0, -1, 0, 1, 0, 1, 0, 0)
local R6_C0_ROT = {
    ["Torso"] = R6_ROOT,
    ["Head"] = R6_ROOT,
    ["Right Arm"] = R6_R,
    ["Right Leg"] = R6_R,
    ["Left Arm"] = R6_L,
    ["Left Leg"] = R6_L,
}
local R15_C0_ROT = {
    ["LowerTorso"] = CFrame.identity,
    ["UpperTorso"] = CFrame.identity,
    ["Head"] = CFrame.identity,
    ["LeftUpperArm"] = CFrame.identity,
    ["LeftLowerArm"] = CFrame.identity,
    ["LeftHand"] = CFrame.identity,
    ["RightUpperArm"] = CFrame.identity,
    ["RightLowerArm"] = CFrame.identity,
    ["RightHand"] = CFrame.identity,
    ["LeftUpperLeg"] = CFrame.identity,
    ["LeftLowerLeg"] = CFrame.identity,
    ["LeftFoot"] = CFrame.identity,
    ["RightUpperLeg"] = CFrame.identity,
    ["RightLowerLeg"] = CFrame.identity,
    ["RightFoot"] = CFrame.identity,
}

local function buildPoseNode(partName, boneMap, esStyle, esDir, parentInst)
    local pose = Instance.new("Pose")
    pose.Name = partName
    local m = motorOf[partName]
    local bn = boneOf[partName]
    local charCF = lookupDelta(partName, boneMap)
    local fallbackC0 = nil
    if not m and not bn then
        if RIG_TYPE == "r6" then
            fallbackC0 = R6_C0_ROT[partName]
        elseif RIG_TYPE == "r15" then
            fallbackC0 = R15_C0_ROT[partName]
        end
    end
    if m and charCF then
        local rc0 = m.C0.Rotation
        pose.CFrame = rc0:Inverse() * charCF * rc0
        pose.Weight = 1
    elseif bn and charCF then
        -- Direct Skinned Mesh Bone local delta
        pose.CFrame = charCF
        pose.Weight = 1
    elseif fallbackC0 and charCF and partName ~= "HumanoidRootPart" then
        -- Exact R6/R15 Motor6D.C0.Rotation retargeting even when exporting directly to ReplicatedStorage
        pose.CFrame = fallbackC0:Inverse() * charCF * fallbackC0
        pose.Weight = 1
    elseif not npc and charCF and partName ~= "HumanoidRootPart" then
        pose.CFrame = charCF
        pose.Weight = 1
    else
        pose.CFrame = CFrame.identity
        pose.Weight = 0
    end
    pose.EasingStyle = esStyle
    pose.EasingDirection = esDir
    pose.Parent = parentInst
    local kids = childrenOf[partName]
    if kids then
        for _, cname in ipairs(kids) do
            buildPoseNode(cname, boneMap, esStyle, esDir, pose)
        end
    end
end

for _, fr in ipairs(FRAMES) do
    local t, boneMap = fr[1], fr[2]
    local esStyle = resolveEaseStyle(fr[3] or "Cubic")
    local esDir = resolveEaseDir(fr[4] or "InOut")
    local kf = Instance.new("Keyframe")
    kf.Name = "Keyframe"
    kf.Time = t
    kf.Parent = kfs
    for _, rn in ipairs(rootNames) do
        buildPoseNode(rn, boneMap, esStyle, esDir, kf)
    end
    for _, ev in ipairs(EVENTS) do
        if math.abs(ev[1] - t) < 0.002 then
            local mk = Instance.new("KeyframeMarker")
            mk.Name = ev[2]
            mk.Value = ev[3]
            mk.Parent = kf
        end
    end
end

-- Install lightweight runtime player Script (Native Animator + Motor6D + Skinned Mesh Bone.Transform + real Easing!)
if AUTO_PLAY and npc then
    npc:SetAttribute("MFAnimClip", CLIP_NAME)
    npc:SetAttribute("MFAnimSpeed", 1.0)
    npc:SetAttribute("MFAnimPlaying", true)
    local oldPl = npc:FindFirstChild("MeshForgeAnimPlayer")
    if oldPl then oldPl:Destroy() end
    local scr = Instance.new("Script")
    scr.Name = "MeshForgeAnimPlayer"
    scr.RunContext = Enum.RunContext.Client
    scr.Source = [[-- MeshForge Runtime Roblox Animation Player (Animator + Motor6D + Skinned Mesh Bone.Transform + Easing)
local RunService = game:GetService("RunService")
local AnimationClipProvider = game:GetService("AnimationClipProvider")
local animHashCache = {}

local npc = script.Parent
local ctrl = npc:FindFirstChildOfClass("Humanoid") or npc:FindFirstChildOfClass("AnimationController")
local animator = ctrl and (ctrl:FindFirstChildOfClass("Animator") or Instance.new("Animator", ctrl)) or nil
local animSaves = npc:FindFirstChild("AnimSaves") or game:GetService("ReplicatedStorage"):FindFirstChild("Animations")

local currentTrack = nil
local fallbackConn = nil

local function stopAll()
    if currentTrack then pcall(function() currentTrack:Stop(0.1) end) currentTrack = nil end
    if fallbackConn then fallbackConn:Disconnect() fallbackConn = nil end
end

local function shapeAlpha(a, style)
    if style == Enum.PoseEasingStyle.Constant then return 0 end
    if style == Enum.PoseEasingStyle.Cubic then
        return a < 0.5 and (4 * a * a * a) or (1 - ((-2 * a + 2) ^ 3) * 0.5)
    end
    if style == Enum.PoseEasingStyle.Elastic then
        if a <= 0 or a >= 1 then return a end
        return (2 ^ (-10 * a)) * math.sin((a * 10 - 0.75) * (2 * math.pi / 3)) + 1
    end
    return a
end

local function playViaRigTransform(kfs)
    local motors, bones = {}, {}
    for _, d in ipairs(npc:GetDescendants()) do
        if d:IsA("Motor6D") and d.Part1 then motors[d.Part1.Name] = d
        elseif d:IsA("Bone") then bones[d.Name] = d end
    end
    local frames = {}
    for _, ch in ipairs(kfs:GetChildren()) do
        if ch:IsA("Keyframe") then
            local poses, styles = {}, {}
            for _, p in ipairs(ch:GetDescendants()) do
                if p:IsA("Pose") and p.Weight > 0 then
                    poses[p.Name] = p.CFrame
                    styles[p.Name] = p.EasingStyle
                end
            end
            table.insert(frames, { t = ch.Time, poses = poses, styles = styles })
        end
    end
    table.sort(frames, function(a, b) return a.t < b.t end)
    if #frames < 2 then return end
    local dur = math.max(frames[#frames].t, 0.1)
    local elapsed = 0
    fallbackConn = RunService.Stepped:Connect(function(_, dt)
        if npc:GetAttribute("MFAnimPlaying") == false then return end
        local spd = tonumber(npc:GetAttribute("MFAnimSpeed")) or 1.0
        elapsed += dt * spd
        if kfs.Loop then elapsed = elapsed % dur else elapsed = math.min(elapsed, dur) end
        local f0, f1 = frames[1], frames[#frames]
        for i = 1, #frames - 1 do
            if elapsed >= frames[i].t and elapsed <= frames[i + 1].t then
                f0, f1 = frames[i], frames[i + 1]
                break
            end
        end
        local span = math.max(f1.t - f0.t, 1e-4)
        local rawAlpha = math.clamp((elapsed - f0.t) / span, 0, 1)
        for name, m in pairs(motors) do
            local c0 = f0.poses[name] or CFrame.identity
            local c1 = f1.poses[name] or CFrame.identity
            m.Transform = c0:Lerp(c1, shapeAlpha(rawAlpha, f0.styles[name]))
        end
        for name, b in pairs(bones) do
            local c0 = f0.poses[name] or CFrame.identity
            local c1 = f1.poses[name] or CFrame.identity
            b.Transform = c0:Lerp(c1, shapeAlpha(rawAlpha, f0.styles[name]))
        end
    end)
end

local function playClip(name)
    stopAll()
    if not animSaves then return end
    local kfs = animSaves:FindFirstChild(name)
    if not kfs or not kfs:IsA("KeyframeSequence") then return end
    if animator then
        local hashId = animHashCache[name]
        if not hashId then
            local ok, regId = pcall(function() return AnimationClipProvider:RegisterAnimationClip(kfs) end)
            if ok and type(regId) == "string" and #regId > 0 then
                hashId = regId
                animHashCache[name] = regId
            end
        end
        if type(hashId) == "string" and #hashId > 0 then
            local anim = Instance.new("Animation")
            anim.AnimationId = hashId
            local okLoad, tr = pcall(function() return animator:LoadAnimation(anim) end)
            if okLoad and tr then
                tr.Looped = kfs.Loop
                tr.Priority = kfs.Priority
                tr:Play(0.1)
                tr:AdjustSpeed(tonumber(npc:GetAttribute("MFAnimSpeed")) or 1.0)
                currentTrack = tr
                return
            end
        end
    end
    playViaRigTransform(kfs)
end

npc:GetAttributeChangedSignal("MFAnimClip"):Connect(function() playClip(tostring(npc:GetAttribute("MFAnimClip") or "")) end)
npc:GetAttributeChangedSignal("MFAnimSpeed"):Connect(function()
    if currentTrack then currentTrack:AdjustSpeed(tonumber(npc:GetAttribute("MFAnimSpeed")) or 1.0) end
end)
playClip(tostring(npc:GetAttribute("MFAnimClip") or ""))
]]
    scr.Parent = npc
end

if not POLARIS_MODE then
    print(string.format(
        "MESHFORGE ANIM IMPORT OK -> %s.%s (Motor6D+SkinnedBone, keyframes=%d, events=%d, duration=%.2fs)",
        destContainer:GetFullName(), CLIP_NAME, #FRAMES, #EVENTS, DURATION
    ))
end
"#;
