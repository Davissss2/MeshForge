// Direct Pose & Animation JSON Importer (MeshForge poses_json + fwjelaa `out/<Name>.json`)
// - Accepts either inline JSON OR a filesystem path (`out/R6_M1_1.json`)
// - Normalizes spaced limb names (`"Right Arm"` -> `RightArm`, `"Left Leg"` -> `LeftLeg`, `"Handle"` -> `ref_tool`)
// - Imports markers (`Windup`, `TrailOn`, `Hit`, `TrailOff`, ...) directly as timeline `AnimEvent`s (`event <clip> <t> ...`)

use serde_json::Value;
use std::fs;
use std::path::Path;

use crate::math::{mat4_to_quat_trans, quat_to_euler_deg, Mat4, Vec3};
use super::AnimClip;

const FWJELAA_STUDS_TO_METERS: f32 = 1.0 / 3.57;

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct PoseImportMeta {
    pub rig_hint: Option<String>,
    pub looping: Option<bool>,
    pub props: Vec<String>,
    pub has_ref_tool_track: bool,
    pub imported_from_file: Option<String>,
    pub normalized_bones: Vec<(String, String)>,
}

/// Resolve either an inline JSON payload or a path to a `.json` file on disk (e.g. `out/R6_M1_1.json`).
pub fn resolve_poses_json_input(raw_or_path: &str) -> Result<(String, Option<String>), String> {
    let trimmed = raw_or_path.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return Err("poses_json input is empty".to_string());
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return Ok((trimmed.to_string(), None));
    }
    let clean_path = trimmed
        .strip_prefix("file=")
        .or_else(|| trimmed.strip_prefix("path="))
        .or_else(|| trimmed.strip_prefix('@'))
        .unwrap_or(trimmed)
        .trim()
        .trim_matches('"')
        .trim_matches('\'');
    let p = Path::new(clean_path);
    if p.exists() && p.is_file() {
        let content = fs::read_to_string(p)
            .map_err(|e| format!("Failed to read poses JSON file '{}': {}", clean_path, e))?;
        return Ok((content, Some(clean_path.to_string())));
    }
    if clean_path.to_ascii_lowercase().ends_with(".json") || clean_path.contains('/') || clean_path.contains('\\') {
        return Err(format!("Poses JSON file not found: '{}'", clean_path));
    }
    Ok((trimmed.to_string(), None))
}

/// Normalize spaced/aliased limb and prop joint names into canonical space-free MeshForge names:
/// - `"Right Arm"` / `"right_arm"` -> `"RightArm"`
/// - `"Left Arm"` / `"left_arm"` -> `"LeftArm"`
/// - `"Right Leg"` / `"right_leg"` -> `"RightLeg"`
/// - `"Left Leg"` / `"left_leg"` -> `"LeftLeg"`
/// - `"Handle"` / `"WeaponHandle"` / `"ToolHandle"` -> `"ref_tool"`
/// Preserves arbitrary custom Skinned bone names (`Pelvis`, `Spine`, `Chest`, `Tail_1`, etc.) verbatim.
pub fn normalize_pose_bone_alias(name: &str) -> &str {
    match name.trim() {
        "Right Arm" | "right_arm" | "RightArm" => "RightArm",
        "Left Arm" | "left_arm" | "LeftArm" => "LeftArm",
        "Right Leg" | "right_leg" | "RightLeg" => "RightLeg",
        "Left Leg" | "left_leg" | "LeftLeg" => "LeftLeg",
        "Upper Torso" | "upper_torso" => "UpperTorso",
        "Lower Torso" | "lower_torso" => "LowerTorso",
        "Right Hand" | "right_hand" => "RightHand",
        "Left Hand" | "left_hand" => "LeftHand",
        "Right Foot" | "right_foot" => "RightFoot",
        "Left Foot" | "left_foot" => "LeftFoot",
        "Handle" | "handle" | "WeaponHandle" | "ToolHandle" | "ref_tool" => "ref_tool",
        other => other,
    }
}

/// Backward-compatible R6 spaced-name helper (used where Roblox Motor6D Part1 name is needed).
pub fn normalize_r6_alias(name: &str) -> &str {
    match name.trim() {
        "RightArm" | "right_arm" | "Right Arm" => "Right Arm",
        "LeftArm" | "left_arm" | "Left Arm" => "Left Arm",
        "RightLeg" | "right_leg" | "Right Leg" => "Right Leg",
        "LeftLeg" | "left_leg" | "Left Leg" => "Left Leg",
        other => other,
    }
}

fn json_to_v3(a: &[Value]) -> [f32; 3] {
    [
        a.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        a.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        a.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
    ]
}

fn time_from_entry(obj: &serde_json::Map<String, Value>, fps: f32) -> f32 {
    if let Some(t) = obj.get("time").or_else(|| obj.get("t")).and_then(|v| v.as_f64()) {
        return t as f32;
    }
    if let Some(f) = obj.get("frame").or_else(|| obj.get("f")).and_then(|v| v.as_f64()) {
        return (f as f32) / fps.max(1.0);
    }
    0.0
}

/// Decompose Roblox 12-float CFrame `[px, py, pz, r00, r01, r02, r10, r11, r12, r20, r21, r22]`
/// (row-major 3x3 rotation) into `(pos_scaled, euler_deg)`.
fn cf12_to_pos_rot(cf: &[Value], pos_unit_scale: f32) -> Option<([f32; 3], [f32; 3])> {
    if cf.len() < 12 {
        return None;
    }
    let f = |i: usize| cf.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let pos = [
        f(0) * pos_unit_scale,
        f(1) * pos_unit_scale,
        f(2) * pos_unit_scale,
    ];
    let (r00, r01, r02) = (f(3), f(4), f(5));
    let (r10, r11, r12) = (f(6), f(7), f(8));
    let (r20, r21, r22) = (f(9), f(10), f(11));
    let c0 = Vec3::new(r00, r10, r20);
    let c1 = Vec3::new(r01, r11, r21);
    let c2 = Vec3::new(r02, r12, r22);
    let rot = if c0.len() < 1e-5 || c1.len() < 1e-5 || c2.len() < 1e-5 {
        [0.0, 0.0, 0.0]
    } else {
        let mat = Mat4 {
            m: [
                r00, r10, r20, 0.0,
                r01, r11, r21, 0.0,
                r02, r12, r22, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        };
        let (q, _) = mat4_to_quat_trans(mat);
        quat_to_euler_deg(q)
    };
    Some((pos, rot))
}

fn record_bone_entry(
    clip: &mut AnimClip,
    meta: &mut PoseImportMeta,
    rig_name: &str,
    raw_bname: &str,
    val: &Value,
    t: f32,
    default_ease: &str,
    pos_unit_scale: f32,
) {
    let canon = normalize_pose_bone_alias(raw_bname);
    if canon != raw_bname {
        let pair = (raw_bname.to_string(), canon.to_string());
        if !meta.normalized_bones.contains(&pair) {
            meta.normalized_bones.push(pair);
        }
    }
    let is_tool = canon == "ref_tool";
    if is_tool {
        meta.has_ref_tool_track = true;
    }
    let target = if is_tool {
        "ref_tool".to_string()
    } else {
        format!("{}:{}", rig_name, canon)
    };

    if let Some(a) = val.as_array() {
        if a.len() == 12 {
            if let Some((pos, rot)) = cf12_to_pos_rot(a, pos_unit_scale) {
                clip.set_key(&target, "rot", t, rot, default_ease);
                clip.set_key(&target, "pos", t, pos, default_ease);
            }
        } else if a.len() >= 3 {
            clip.set_key(&target, "rot", t, json_to_v3(a), default_ease);
            // fwjelaa root 6-tuple `[rx, ry, rz, px, py, pz]` (degrees + studs)
            if a.len() >= 6 {
                let p = [
                    a[3].as_f64().unwrap_or(0.0) as f32 * pos_unit_scale,
                    a[4].as_f64().unwrap_or(0.0) as f32 * pos_unit_scale,
                    a[5].as_f64().unwrap_or(0.0) as f32 * pos_unit_scale,
                ];
                clip.set_key(&target, "pos", t, p, default_ease);
            }
        }
    } else if let Some(obj) = val.as_object() {
        let ease = obj.get("ease").or_else(|| obj.get("easing")).and_then(|v| v.as_str()).unwrap_or(default_ease);
        if let Some(cfa) = obj.get("cf").or_else(|| obj.get("cframe")).and_then(|v| v.as_array()) {
            if let Some((pos, rot)) = cf12_to_pos_rot(cfa, pos_unit_scale) {
                clip.set_key(&target, "rot", t, rot, ease);
                clip.set_key(&target, "pos", t, pos, ease);
            }
        }
        if let Some(ra) = obj
            .get("rot")
            .or_else(|| obj.get("r"))
            .or_else(|| obj.get("angles"))
            .or_else(|| obj.get("euler"))
            .and_then(|v| v.as_array())
        {
            if ra.len() >= 3 {
                clip.set_key(&target, "rot", t, json_to_v3(ra), ease);
            }
        }
        if let Some(pa) = obj
            .get("pos")
            .or_else(|| obj.get("p"))
            .or_else(|| obj.get("offset"))
            .or_else(|| obj.get("translation"))
            .and_then(|v| v.as_array())
        {
            if pa.len() >= 3 {
                let p = json_to_v3(pa);
                let scaled = [p[0] * pos_unit_scale, p[1] * pos_unit_scale, p[2] * pos_unit_scale];
                clip.set_key(&target, "pos", t, scaled, ease);
            }
        }
    }
}

fn push_marker_val(mv: &Value, t: f32, default_arg: &str, clip: &mut AnimClip) {
    if let Some(name) = mv.as_str() {
        let n = name.trim();
        if !n.is_empty() {
            clip.add_event(t, n, default_arg);
        }
    } else if let Some(pair) = mv.as_array() {
        if let Some(name) = pair.first().and_then(|v| v.as_str()) {
            let arg_owned;
            let arg = match pair.get(1) {
                Some(Value::String(s)) => s.as_str(),
                Some(Value::Number(n)) => {
                    arg_owned = n.to_string();
                    arg_owned.as_str()
                }
                Some(Value::Bool(b)) => if *b { "true" } else { "false" },
                _ => default_arg,
            };
            let n = name.trim();
            if !n.is_empty() {
                clip.add_event(t, n, arg);
            }
        } else {
            for item in pair {
                push_marker_val(item, t, default_arg, clip);
            }
        }
    } else if let Some(obj) = mv.as_object() {
        if let Some(name) = obj
            .get("name")
            .or_else(|| obj.get("marker"))
            .or_else(|| obj.get("event"))
            .and_then(|v| v.as_str())
        {
            let arg = obj
                .get("value")
                .or_else(|| obj.get("arg"))
                .and_then(|v| v.as_str())
                .unwrap_or(default_arg);
            let n = name.trim();
            if !n.is_empty() {
                clip.add_event(t, n, arg);
            }
        }
    }
}

fn import_top_markers(val: &Value, fps: f32, clip: &mut AnimClip, max_t: &mut f32) {
    for key in ["events", "markers"] {
        let Some(mv) = val.get(key) else { continue };
        if let Some(arr) = mv.as_array() {
            for ev in arr {
                if let Some(obj) = ev.as_object() {
                    let et = time_from_entry(obj, fps);
                    *max_t = max_t.max(et);
                    push_marker_val(ev, et, "", clip);
                } else if let Some(pair) = ev.as_array() {
                    // Tuple format: [frame_or_time, "Hit", "optional_arg"]
                    if pair.len() >= 2 {
                        let raw_t = pair[0].as_f64().unwrap_or(0.0) as f32;
                        let et = if val.get("fps").is_some() && raw_t >= 1.0 && (raw_t.fract().abs() < 1e-4) {
                            raw_t / fps.max(1.0)
                        } else {
                            raw_t
                        };
                        *max_t = max_t.max(et);
                        if let Some(name) = pair[1].as_str() {
                            let arg = pair.get(2).and_then(|v| v.as_str()).unwrap_or("");
                            if !name.trim().is_empty() {
                                clip.add_event(et, name.trim(), arg);
                            }
                        }
                    }
                }
            }
        } else if let Some(obj) = mv.as_object() {
            // Map format: `{"Windup": 4, "Hit": 12}` OR `{"12": "Hit"}` OR `{"Hit": [12, 24]}`
            let uses_frames = val.get("fps").is_some() || val.get("length").is_some();
            for (k, v) in obj {
                if let Ok(frame_or_t) = k.trim().parse::<f32>() {
                    let et = if uses_frames { frame_or_t / fps.max(1.0) } else { frame_or_t };
                    *max_t = max_t.max(et);
                    push_marker_val(v, et, "", clip);
                } else if let Some(num) = v.as_f64() {
                    let raw_t = num as f32;
                    let et = if uses_frames && (raw_t >= 1.0 || raw_t == 0.0) { raw_t / fps.max(1.0) } else { raw_t };
                    *max_t = max_t.max(et);
                    if !k.trim().is_empty() {
                        clip.add_event(et, k.trim(), "");
                    }
                } else if let Some(arr) = v.as_array() {
                    for item in arr {
                        if let Some(num) = item.as_f64() {
                            let raw_t = num as f32;
                            let et = if uses_frames { raw_t / fps.max(1.0) } else { raw_t };
                            *max_t = max_t.max(et);
                            if !k.trim().is_empty() {
                                clip.add_event(et, k.trim(), "");
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Import timestamped or frame-indexed bone pose keyframes from inline JSON OR a fwjelaa `out/<Name>.json` file path.
pub fn import_poses_from_json_ex(
    clip_name: &str,
    rig_name: &str,
    raw_or_path: &str,
) -> Result<(AnimClip, PoseImportMeta), String> {
    let (raw_json, from_file) = resolve_poses_json_input(raw_or_path)?;
    let val: Value = serde_json::from_str(&raw_json)
        .map_err(|e| format!("Invalid poses_json: {}", e))?;

    let mut meta = PoseImportMeta {
        imported_from_file: from_file,
        ..Default::default()
    };
    let fps = val.get("fps").and_then(|v| v.as_f64()).unwrap_or(60.0) as f32;
    meta.rig_hint = val
        .get("rig")
        .or_else(|| val.get("rig_type"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    meta.looping = val
        .get("loop")
        .or_else(|| val.get("looping"))
        .and_then(|v| v.as_bool());
    if let Some(props) = val.get("props").and_then(|v| v.as_array()) {
        for p in props {
            if let Some(s) = p.as_str() {
                if !s.trim().is_empty() {
                    meta.props.push(s.trim().to_string());
                }
            }
        }
    }

    let is_studs_pos = val
        .get("units")
        .and_then(|v| v.as_str())
        .map(|s| s.eq_ignore_ascii_case("studs"))
        .unwrap_or_else(|| val.get("rig").is_some() || val.get("fps").is_some());
    let six_tuple_pos_scale = if is_studs_pos { FWJELAA_STUDS_TO_METERS } else { 1.0 };

    let mut max_t = 0.0f32;
    if let Some(dur_s) = val.get("duration").and_then(|v| v.as_f64()) {
        max_t = max_t.max(dur_s as f32);
    } else if let Some(len_f) = val.get("length").and_then(|v| v.as_f64()) {
        max_t = max_t.max((len_f as f32) / fps.max(1.0));
    }

    let eff_clip_name = if clip_name.trim().is_empty() {
        val.get("name").and_then(|v| v.as_str()).unwrap_or("imported_poses")
    } else {
        clip_name
    };
    let mut clip = AnimClip::new(eff_clip_name, 1.0);

    // 1. Frame-list layouts: `[...]`, `{"frames": [...]}`, `{"keyframes": [...]}`, `{"keys": [...]}`
    let frames_opt = val
        .as_array()
        .or_else(|| val.get("frames").and_then(|v| v.as_array()))
        .or_else(|| val.get("keyframes").and_then(|v| v.as_array()))
        .or_else(|| val.get("keys").and_then(|v| v.as_array()));

    if let Some(frames) = frames_opt {
        for fr in frames {
            let Some(fr_obj) = fr.as_object() else { continue };
            let t = time_from_entry(fr_obj, fps);
            max_t = max_t.max(t);
            let ease = fr_obj
                .get("ease")
                .or_else(|| fr_obj.get("easing"))
                .and_then(|v| v.as_str())
                .unwrap_or("cubic_in_out");

            if let Some(bones) = fr_obj
                .get("bones")
                .or_else(|| fr_obj.get("poses"))
                .or_else(|| fr_obj.get("joints"))
                .or_else(|| fr_obj.get("pose"))
                .and_then(|v| v.as_object())
            {
                for (bname, bval) in bones {
                    record_bone_entry(&mut clip, &mut meta, rig_name, bname, bval, t, ease, six_tuple_pos_scale);
                }
            }
            if let Some(pos_map) = fr_obj.get("pos").and_then(|v| v.as_object()) {
                for (bname, arr) in pos_map {
                    if let Some(a) = arr.as_array() {
                        if a.len() >= 3 {
                            let canon = normalize_pose_bone_alias(bname);
                            if canon != bname {
                                let pair = (bname.to_string(), canon.to_string());
                                if !meta.normalized_bones.contains(&pair) {
                                    meta.normalized_bones.push(pair);
                                }
                            }
                            let target = if canon == "ref_tool" {
                                meta.has_ref_tool_track = true;
                                "ref_tool".to_string()
                            } else {
                                format!("{}:{}", rig_name, canon)
                            };
                            clip.set_key(&target, "pos", t, json_to_v3(a), ease);
                        }
                    }
                }
            }
            let frame_arg = fr_obj
                .get("marker_value")
                .or_else(|| fr_obj.get("value"))
                .or_else(|| fr_obj.get("arg"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if let Some(m) = fr_obj.get("marker").or_else(|| fr_obj.get("event")) {
                push_marker_val(m, t, frame_arg, &mut clip);
            }
            if let Some(arr) = fr_obj.get("markers").or_else(|| fr_obj.get("events")).and_then(|v| v.as_array()) {
                for m in arr {
                    push_marker_val(m, t, frame_arg, &mut clip);
                }
            }
        }
    }

    // 2. Joint-first layouts: `{"joints": {"Right Arm": [{"frame":0, "rot":[...]}]}}` or `{"tracks": {...}}`
    if clip.tracks.is_empty() {
        if let Some(jmap) = val
            .get("joints")
            .or_else(|| val.get("tracks"))
            .or_else(|| val.get("bones"))
            .and_then(|v| v.as_object())
        {
            for (bname, klist) in jmap {
                let Some(arr) = klist.as_array() else { continue };
                for kentry in arr {
                    let Some(kobj) = kentry.as_object() else { continue };
                    let t = time_from_entry(kobj, fps);
                    max_t = max_t.max(t);
                    let ease = kobj.get("ease").or_else(|| kobj.get("easing")).and_then(|v| v.as_str()).unwrap_or("cubic_in_out");
                    if let Some(pv) = kobj.get("value").or_else(|| kobj.get("pose")) {
                        record_bone_entry(&mut clip, &mut meta, rig_name, bname, pv, t, ease, six_tuple_pos_scale);
                    } else {
                        record_bone_entry(&mut clip, &mut meta, rig_name, bname, kentry, t, ease, six_tuple_pos_scale);
                    }
                }
            }
        }
    }

    // 3. Top-level markers / events (`Windup`, `TrailOn`, `Hit`, `TrailOff`, ...)
    import_top_markers(&val, fps, &mut clip, &mut max_t);

    if clip.tracks.is_empty() {
        return Err(
            "poses_json produced 0 animated bone tracks. Expected format: \
             [{\"t\":0.0,\"bones\":{\"Torso\":[0,15,0],\"Right Arm\":[-90,0,0]},\"events\":[\"Hit\"]}] \
             or fwjelaa JSON path (accepts 'frames'/'keyframes'/'joints', 'bones'/'poses', 'markers'/'events')".to_string()
        );
    }
    clip.duration = max_t.max(0.1);
    Ok((clip, meta))
}

/// Import timestamped bone pose keyframes from inline JSON or file path.
#[allow(dead_code)]
pub fn import_poses_from_json(clip_name: &str, rig_name: &str, raw_or_path: &str) -> Result<AnimClip, String> {
    import_poses_from_json_ex(clip_name, rig_name, raw_or_path).map(|(clip, _)| clip)
}
