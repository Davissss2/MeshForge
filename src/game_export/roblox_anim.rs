// Native Roblox Studio KeyframeSequence (.rbxmx) Exporter
// Emits genuine Keyframe -> nested Pose hierarchy + KeyframeMarker events with IK/hitstops/springs baked.

use std::collections::HashMap;

use crate::anim::AnimClip;
use crate::math::Mat4;
use crate::rig::RigDef;
use super::xml_escape;

const METERS_TO_STUDS: f32 = 3.57;

fn emit_pose_tree(
    out: &mut String,
    rig: &RigDef,
    children: &[Vec<usize>],
    deltas: &[Mat4],
    bone_idx: usize,
    indent: &str,
) {
    let b = &rig.bones[bone_idx];
    let m = deltas[bone_idx].m;
    let tx = m[12] * METERS_TO_STUDS;
    let ty = m[13] * METERS_TO_STUDS;
    let tz = m[14] * METERS_TO_STUDS;
    out.push_str(&format!(
        "{ind}<Item class=\"Pose\">\n\
         {ind}  <Properties>\n\
         {ind}    <string name=\"Name\">{name}</string>\n\
         {ind}    <float name=\"Weight\">1</float>\n\
         {ind}    <token name=\"EasingStyle\">0</token>\n\
         {ind}    <token name=\"EasingDirection\">1</token>\n\
         {ind}    <CoordinateFrame name=\"CFrame\"><X>{tx:.4}</X><Y>{ty:.4}</Y><Z>{tz:.4}</Z>\
         <R00>{r00:.5}</R00><R01>{r01:.5}</R01><R02>{r02:.5}</R02>\
         <R10>{r10:.5}</R10><R11>{r11:.5}</R11><R12>{r12:.5}</R12>\
         <R20>{r20:.5}</R20><R21>{r21:.5}</R21><R22>{r22:.5}</R22></CoordinateFrame>\n\
         {ind}  </Properties>\n",
        ind = indent,
        name = xml_escape(&b.name),
        tx = tx, ty = ty, tz = tz,
        r00 = m[0], r01 = m[4], r02 = m[8],
        r10 = m[1], r11 = m[5], r12 = m[9],
        r20 = m[2], r21 = m[6], r22 = m[10],
    ));
    let child_ind = format!("{}  ", indent);
    for &ci in &children[bone_idx] {
        emit_pose_tree(out, rig, children, deltas, ci, &child_ind);
    }
    out.push_str(&format!("{}</Item>\n", indent));
}

/// Emit a `<Item class="KeyframeSequence">...</Item>` XML fragment for embedding inside a Model (`AnimSaves`)
/// or wrapping in a standalone `<roblox version="4">...</roblox>` `.rbxmx` file.
pub fn build_keyframe_sequence_item(rig: &RigDef, clip: &AnimClip, fps: f32, base_indent: &str) -> String {
    let n = rig.bones.len();
    if n == 0 {
        return String::new();
    }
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

    // Rest local transforms (pure translations from parent head to child head)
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

    // Collect sorted unique sample timestamps including exact event timestamps
    let mut times: Vec<f32> = (0..=steps).map(|s| dur * (s as f32 / steps as f32)).collect();
    for ev in &clip.events {
        let et = ev.time.clamp(0.0, dur);
        if !times.iter().any(|&t| (t - et).abs() < 1e-3) {
            times.push(et);
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    let mut out = format!(
        "{ind}<Item class=\"KeyframeSequence\">\n\
         {ind}  <Properties>\n\
         {ind}    <string name=\"Name\">{name}</string>\n\
         {ind}    <bool name=\"Loop\">true</bool>\n\
         {ind}    <token name=\"Priority\">2</token>\n\
         {ind}  </Properties>\n",
        ind = base_indent,
        name = xml_escape(&clip.name),
    );

    let kf_ind = format!("{}  ", base_indent);
    let pose_ind = format!("{}    ", base_indent);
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
        out.push_str(&format!(
            "{ind}<Item class=\"Keyframe\">\n\
             {ind}  <Properties>\n\
             {ind}    <string name=\"Name\">Keyframe</string>\n\
             {ind}    <float name=\"Time\">{t:.4}</float>\n\
             {ind}  </Properties>\n",
            ind = kf_ind,
            t = t,
        ));
        for &ri in &roots {
            emit_pose_tree(&mut out, rig, &children, &deltas, ri, &pose_ind);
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

pub fn build_keyframe_sequence_rbxmx(rig: &RigDef, clip: &AnimClip, fps: f32) -> String {
    let mut xml = String::from("<roblox version=\"4\">\n");
    xml.push_str(&build_keyframe_sequence_item(rig, clip, fps, "  "));
    xml.push_str("</roblox>\n");
    xml
}
