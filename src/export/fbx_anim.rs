// FBX 7.4 Skinning (Deformer::Skin/Cluster + Pose::BindPose), BlendShapes (Deformer::BlendShape/Channel + Geometry::Shape),
// and Keyframe Animation (AnimationStack/Layer/CurveNode/Curve) builders.

use std::collections::{HashMap, HashSet};

use crate::anim::AnimClip;
use crate::math::{euler_deg_to_quat, mat4_to_quat_trans, quat_mul, quat_to_euler_deg, Mat4, Vec3};
use crate::mesh::{compute_morph_deltas, Mesh};
use crate::rig::{mat4_extract_scale, RigDef};
use crate::scene::{SceneEngine, SceneObject};

use super::{bin_obj_name, fbx_esc, fbx_pos, fbx_rot, FbxNode, FbxProp};

pub(super) const FBX_KTIME_PER_SEC: i64 = 46_186_158_000;

#[derive(Default)]
pub(super) struct FbxExtraCounts {
    pub deformer: i32,
    pub pose: i32,
    pub anim_stack: i32,
    pub anim_layer: i32,
    pub anim_curve_node: i32,
    pub anim_curve: i32,
}

#[inline]
pub(super) fn fbx_identity_mat4() -> Vec<f64> {
    vec![
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
}

#[inline]
pub(super) fn fbx_trans_mat4(t: [f64; 3]) -> Vec<f64> {
    vec![
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        t[0], t[1], t[2], 1.0,
    ]
}

#[inline]
fn sec_to_ktime(sec: f32) -> i64 {
    (sec.max(0.0) as f64 * FBX_KTIME_PER_SEC as f64).round() as i64
}

#[inline]
fn unwrap_deg(prev: f64, mut cur: f64) -> f64 {
    while cur - prev > 180.0 {
        cur -= 360.0;
    }
    while cur - prev < -180.0 {
        cur += 360.0;
    }
    cur
}

fn parse_at_vec3(raw: &str) -> Option<Vec3> {
    let nums: Vec<f32> = raw.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
    if nums.len() >= 3 {
        Some(Vec3::new(nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

/// Emit `Deformer::BlendShape` + `Deformer::BlendShapeChannel` + `Geometry::Shape` for an object's morph targets.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_fbx_blendshapes(
    obj: &SceneObject,
    base_mesh: &Mesh,
    skinned_rest_wm: Option<Mat4>,
    geo_id: i64,
    safe_name: &str,
    cm_scale: f64,
    axis_sign: f64,
    alloc_id: &mut impl FnMut() -> i64,
    objects: &mut FbxNode,
    conns: &mut FbxNode,
    geo_count: &mut i32,
    counts: &mut FbxExtraCounts,
    morph_channel_ids: &mut HashMap<(String, String), i64>,
) {
    if obj.morphs.is_empty() || base_mesh.positions.is_empty() {
        return;
    }

    let bs_id = alloc_id();
    counts.deformer += 1;
    let mut bs = FbxNode::with_props("Deformer", vec![
        FbxProp::I64(bs_id),
        FbxProp::Str(bin_obj_name(&format!("{}_BlendShape", safe_name), "Deformer")),
        FbxProp::Str("BlendShape".into()),
    ]);
    bs.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    objects.push(bs);
    conns.push(FbxNode::conn_oo(bs_id, geo_id));

    for mp in &obj.morphs {
        let deltas: Vec<[f32; 3]> = if let Some(ref custom) = mp.deltas {
            if custom.len() == base_mesh.positions.len() {
                if let Some(wm) = skinned_rest_wm {
                    custom
                        .iter()
                        .map(|&d| {
                            let v = wm.transform_vec4(d[0], d[1], d[2], 0.0);
                            [v[0], v[1], v[2]]
                        })
                        .collect()
                } else {
                    custom.clone()
                }
            } else {
                compute_morph_deltas(base_mesh, &mp.kind, mp.amount)
            }
        } else {
            compute_morph_deltas(base_mesh, &mp.kind, mp.amount)
        };
        let mut deformed = base_mesh.clone();
        for (p, d) in deformed.positions.iter_mut().zip(deltas.iter()) {
            p[0] += d[0];
            p[1] += d[1];
            p[2] += d[2];
        }
        deformed.compute_smooth_normals();

        let mut sparse_idx: Vec<i32> = Vec::new();
        let mut sparse_verts: Vec<f64> = Vec::new();
        let mut sparse_nrms: Vec<f64> = Vec::new();
        for (vi, d) in deltas.iter().enumerate() {
            let mag2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if mag2 > 1e-12 {
                let dp = fbx_pos(*d, cm_scale, axis_sign);
                let bn = base_mesh.normals.get(vi).copied().unwrap_or([0.0, 1.0, 0.0]);
                let dn_raw = deformed.normals.get(vi).copied().unwrap_or(bn);
                let dn = [
                    (dn_raw[0] - bn[0]) as f64 * axis_sign,
                    (dn_raw[1] - bn[1]) as f64,
                    (dn_raw[2] - bn[2]) as f64 * axis_sign,
                ];
                sparse_idx.push(vi as i32);
                sparse_verts.extend_from_slice(&dp);
                sparse_nrms.extend_from_slice(&dn);
            }
        }
        if sparse_idx.is_empty() {
            sparse_idx.push(0);
            sparse_verts.extend_from_slice(&[0.0, 0.0, 0.0]);
            sparse_nrms.extend_from_slice(&[0.0, 0.0, 0.0]);
        }

        let mname = fbx_esc(&mp.name);
        let ch_id = alloc_id();
        let shape_id = alloc_id();
        counts.deformer += 1;
        *geo_count += 1;
        morph_channel_ids.insert((obj.id.clone(), mp.name.clone()), ch_id);

        let init_pct = (mp.weight * 100.0) as f64;
        let mut ch = FbxNode::with_props("Deformer", vec![
            FbxProp::I64(ch_id),
            FbxProp::Str(bin_obj_name(&format!("{}_{}", safe_name, mname), "SubDeformer")),
            FbxProp::Str("BlendShapeChannel".into()),
        ]);
        ch.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
        ch.push(FbxNode::with_props("DeformPercent", vec![FbxProp::F64(init_pct)]));
        ch.push(FbxNode::with_props("FullWeights", vec![FbxProp::ArrF64(vec![100.0])]));
        let mut p70 = FbxNode::block("Properties70");
        p70.push(FbxNode::p_num_a("DeformPercent", init_pct));
        ch.push(p70);
        objects.push(ch);

        let mut shape = FbxNode::with_props("Geometry", vec![
            FbxProp::I64(shape_id),
            FbxProp::Str(bin_obj_name(&mname, "Geometry")),
            FbxProp::Str("Shape".into()),
        ]);
        shape.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
        shape.push(FbxNode::with_props("Indexes", vec![FbxProp::ArrI32(sparse_idx)]));
        shape.push(FbxNode::with_props("Vertices", vec![FbxProp::ArrF64(sparse_verts)]));
        shape.push(FbxNode::with_props("Normals", vec![FbxProp::ArrF64(sparse_nrms)]));
        objects.push(shape);

        conns.push(FbxNode::conn_oo(ch_id, bs_id));
        conns.push(FbxNode::conn_oo(shape_id, ch_id));
    }
}

/// Emit `Deformer::Skin` + per-bone `Deformer::Cluster` (Indexes, Weights, Transform, TransformLink).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_fbx_skin_deformer(
    engine: &SceneEngine,
    obj: &SceneObject,
    rest_local_mesh: &Mesh,
    rest_wm: Mat4,
    rig: &RigDef,
    geo_id: i64,
    safe_name: &str,
    bone_model_ids: &HashMap<String, i64>,
    cm_scale: f64,
    axis_sign: f64,
    alloc_id: &mut impl FnMut() -> i64,
    objects: &mut FbxNode,
    conns: &mut FbxNode,
    counts: &mut FbxExtraCounts,
) {
    if rig.bones.is_empty() || rest_local_mesh.positions.is_empty() {
        return;
    }
    let sw = engine.get_skin_weights(obj, rest_local_mesh, rest_wm, rig);
    let nb = rig.bones.len();
    let mut per_bone_idx: Vec<Vec<i32>> = vec![Vec::new(); nb];
    let mut per_bone_w: Vec<Vec<f64>> = vec![Vec::new(); nb];

    for (vi, (js, ws)) in sw.joints.iter().zip(sw.weights.iter()).enumerate() {
        for k in 0..4 {
            let w = ws[k];
            if w > 1e-5 {
                let bi = (js[k] as usize).min(nb - 1);
                per_bone_idx[bi].push(vi as i32);
                per_bone_w[bi].push(w as f64);
            }
        }
    }

    let skin_id = alloc_id();
    counts.deformer += 1;
    let mut skin = FbxNode::with_props("Deformer", vec![
        FbxProp::I64(skin_id),
        FbxProp::Str(bin_obj_name(&format!("{}_Skin", safe_name), "Deformer")),
        FbxProp::Str("Skin".into()),
    ]);
    skin.push(FbxNode::with_props("Version", vec![FbxProp::I32(101)]));
    skin.push(FbxNode::with_props("Link_DeformAcuracy", vec![FbxProp::F64(50.0)]));
    objects.push(skin);
    conns.push(FbxNode::conn_oo(skin_id, geo_id));

    for (bi, b) in rig.bones.iter().enumerate() {
        if per_bone_idx[bi].is_empty() {
            continue;
        }
        let key = format!("{}:{}", rig.id, b.name);
        let Some(&bone_id) = bone_model_ids.get(&key) else {
            continue;
        };
        let cluster_id = alloc_id();
        counts.deformer += 1;
        let bh_fbx = fbx_pos(b.head, cm_scale, axis_sign);

        let mut cl = FbxNode::with_props("Deformer", vec![
            FbxProp::I64(cluster_id),
            FbxProp::Str(bin_obj_name(&format!("{}_{}_Cluster", safe_name, fbx_esc(&b.name)), "SubDeformer")),
            FbxProp::Str("Cluster".into()),
        ]);
        cl.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
        cl.push(FbxNode::with_props("UserData", vec![FbxProp::Str(String::new()), FbxProp::Str(String::new())]));
        cl.push(FbxNode::with_props("Indexes", vec![FbxProp::ArrI32(std::mem::take(&mut per_bone_idx[bi]))]));
        cl.push(FbxNode::with_props("Weights", vec![FbxProp::ArrF64(std::mem::take(&mut per_bone_w[bi]))]));
        // Skinned mesh vertices are already in world bind space (Model at identity) -> Transform = I, TransformLink = bone global bind matrix
        cl.push(FbxNode::with_props("Transform", vec![FbxProp::ArrF64(fbx_identity_mat4())]));
        cl.push(FbxNode::with_props("TransformLink", vec![FbxProp::ArrF64(fbx_trans_mat4(bh_fbx))]));
        objects.push(cl);

        conns.push(FbxNode::conn_oo(cluster_id, skin_id));
        conns.push(FbxNode::conn_oo(bone_id, cluster_id));
    }
}

/// Emit `Pose::BindPose` for a rig and its skinned mesh models.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_fbx_bind_pose(
    rid: &str,
    rig: &RigDef,
    bone_model_ids: &HashMap<String, i64>,
    skinned_model_ids: &[i64],
    cm_scale: f64,
    axis_sign: f64,
    alloc_id: &mut impl FnMut() -> i64,
    objects: &mut FbxNode,
    counts: &mut FbxExtraCounts,
) {
    let mut pose_entries: Vec<(i64, Vec<f64>)> = Vec::with_capacity(rig.bones.len() + skinned_model_ids.len());
    for &mid in skinned_model_ids {
        pose_entries.push((mid, fbx_identity_mat4()));
    }
    for b in &rig.bones {
        let key = format!("{}:{}", rid, b.name);
        if let Some(&bid) = bone_model_ids.get(&key) {
            let bh = fbx_pos(b.head, cm_scale, axis_sign);
            pose_entries.push((bid, fbx_trans_mat4(bh)));
        }
    }
    if pose_entries.is_empty() {
        return;
    }
    let pose_id = alloc_id();
    counts.pose += 1;
    let mut pose = FbxNode::with_props("Pose", vec![
        FbxProp::I64(pose_id),
        FbxProp::Str(bin_obj_name(&format!("{}_BindPose", fbx_esc(rid)), "Pose")),
        FbxProp::Str("BindPose".into()),
    ]);
    pose.push(FbxNode::with_props("Type", vec![FbxProp::Str("BindPose".into())]));
    pose.push(FbxNode::with_props("Version", vec![FbxProp::I32(100)]));
    pose.push(FbxNode::with_props("NbPoseNodes", vec![FbxProp::I32(pose_entries.len() as i32)]));
    for (nid, mat) in pose_entries {
        let mut pn = FbxNode::new("PoseNode");
        pn.push(FbxNode::with_props("Node", vec![FbxProp::I64(nid)]));
        pn.push(FbxNode::with_props("Matrix", vec![FbxProp::ArrF64(mat)]));
        pose.push(pn);
    }
    objects.push(pose);
}

#[allow(clippy::too_many_arguments)]
fn emit_vec3_curve_node(
    code: &str,
    fbx_prop: &str,
    target_id: i64,
    layer_id: i64,
    defaults: [f64; 3],
    k_times: &[i64],
    vals: &[[f64; 3]],
    is_step: bool,
    alloc_id: &mut impl FnMut() -> i64,
    objects: &mut FbxNode,
    conns: &mut FbxNode,
    counts: &mut FbxExtraCounts,
) {
    if k_times.is_empty() || vals.len() != k_times.len() {
        return;
    }
    let cn_id = alloc_id();
    counts.anim_curve_node += 1;
    let mut cn = FbxNode::with_props("AnimationCurveNode", vec![
        FbxProp::I64(cn_id),
        FbxProp::Str(bin_obj_name(code, "AnimCurveNode")),
        FbxProp::Str(String::new()),
    ]);
    let mut p70 = FbxNode::block("Properties70");
    p70.push(FbxNode::p_num_a("d|X", defaults[0]));
    p70.push(FbxNode::p_num_a("d|Y", defaults[1]));
    p70.push(FbxNode::p_num_a("d|Z", defaults[2]));
    cn.push(p70);
    objects.push(cn);
    conns.push(FbxNode::conn_oo(cn_id, layer_id));
    conns.push(FbxNode::conn_op(cn_id, target_id, fbx_prop));

    let attr_flag = if is_step { 24834i32 } else { 24836i32 };
    let axes = ["d|X", "d|Y", "d|Z"];
    for (ai, axis_name) in axes.iter().enumerate() {
        let curve_id = alloc_id();
        counts.anim_curve += 1;
        let k_vals: Vec<f32> = vals.iter().map(|v| v[ai] as f32).collect();
        let mut cv = FbxNode::with_props("AnimationCurve", vec![
            FbxProp::I64(curve_id),
            FbxProp::Str(bin_obj_name("", "AnimCurve")),
            FbxProp::Str(String::new()),
        ]);
        cv.push(FbxNode::with_props("Default", vec![FbxProp::F64(defaults[ai])]));
        cv.push(FbxNode::with_props("KeyVer", vec![FbxProp::I32(4008)]));
        cv.push(FbxNode::with_props("KeyTime", vec![FbxProp::ArrI64(k_times.to_vec())]));
        cv.push(FbxNode::with_props("KeyValueFloat", vec![FbxProp::ArrF32(k_vals)]));
        cv.push(FbxNode::with_props("KeyAttrFlags", vec![FbxProp::ArrI32(vec![attr_flag])]));
        cv.push(FbxNode::with_props("KeyAttrDataFloat", vec![FbxProp::ArrF32(vec![0.0, 0.0, 0.0, 0.0])]));
        cv.push(FbxNode::with_props("KeyAttrRefCount", vec![FbxProp::ArrI32(vec![k_times.len() as i32])]));
        objects.push(cv);
        conns.push(FbxNode::conn_op(curve_id, cn_id, axis_name));
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_scalar_curve_node(
    code: &str,
    fbx_prop: &str,
    axis_prop: &str,
    target_id: i64,
    layer_id: i64,
    default_val: f64,
    k_times: &[i64],
    vals: &[f32],
    alloc_id: &mut impl FnMut() -> i64,
    objects: &mut FbxNode,
    conns: &mut FbxNode,
    counts: &mut FbxExtraCounts,
) {
    if k_times.is_empty() || vals.len() != k_times.len() {
        return;
    }
    let cn_id = alloc_id();
    let curve_id = alloc_id();
    counts.anim_curve_node += 1;
    counts.anim_curve += 1;

    let mut cn = FbxNode::with_props("AnimationCurveNode", vec![
        FbxProp::I64(cn_id),
        FbxProp::Str(bin_obj_name(code, "AnimCurveNode")),
        FbxProp::Str(String::new()),
    ]);
    let mut p70 = FbxNode::block("Properties70");
    p70.push(FbxNode::p_num_a(axis_prop, default_val));
    cn.push(p70);
    objects.push(cn);
    conns.push(FbxNode::conn_oo(cn_id, layer_id));
    conns.push(FbxNode::conn_op(cn_id, target_id, fbx_prop));

    let mut cv = FbxNode::with_props("AnimationCurve", vec![
        FbxProp::I64(curve_id),
        FbxProp::Str(bin_obj_name("", "AnimCurve")),
        FbxProp::Str(String::new()),
    ]);
    cv.push(FbxNode::with_props("Default", vec![FbxProp::F64(default_val)]));
    cv.push(FbxNode::with_props("KeyVer", vec![FbxProp::I32(4008)]));
    cv.push(FbxNode::with_props("KeyTime", vec![FbxProp::ArrI64(k_times.to_vec())]));
    cv.push(FbxNode::with_props("KeyValueFloat", vec![FbxProp::ArrF32(vals.to_vec())]));
    cv.push(FbxNode::with_props("KeyAttrFlags", vec![FbxProp::ArrI32(vec![24836])]));
    cv.push(FbxNode::with_props("KeyAttrDataFloat", vec![FbxProp::ArrF32(vec![0.0, 0.0, 0.0, 0.0])]));
    cv.push(FbxNode::with_props("KeyAttrRefCount", vec![FbxProp::ArrI32(vec![k_times.len() as i32])]));
    objects.push(cv);
    conns.push(FbxNode::conn_op(curve_id, cn_id, axis_prop));
}

fn rig_has_constraints(rig: &RigDef, clip: &AnimClip) -> bool {
    if !rig.ik_chains.is_empty() || !rig.springs.is_empty() || !rig.look_ats.is_empty() {
        return true;
    }
    let ik_pref = format!("{}:ik:", rig.id);
    clip.tracks.iter().any(|tr| tr.target.starts_with(&ik_pref))
}

/// Emit `AnimationStack`, `AnimationLayer`, `AnimationCurveNode`, and `AnimationCurve` for all clips.
/// Returns `(takes_list, max_stop_ktime)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_fbx_animations(
    engine: &SceneEngine,
    obj_model_ids: &HashMap<String, i64>,
    bone_model_ids: &HashMap<String, i64>,
    bone_local_base: &HashMap<String, [f32; 3]>,
    morph_channel_ids: &HashMap<(String, String), i64>,
    cm_scale: f64,
    axis_sign: f64,
    alloc_id: &mut impl FnMut() -> i64,
    objects: &mut FbxNode,
    conns: &mut FbxNode,
    counts: &mut FbxExtraCounts,
) -> (Vec<(String, i64)>, i64) {
    let mut takes_list: Vec<(String, i64)> = Vec::new();
    let mut max_stop_kt = FBX_KTIME_PER_SEC;
    if engine.state.clips.is_empty() {
        return (takes_list, max_stop_kt);
    }

    let bake_fps = engine.state.timeline.fps.clamp(15.0, 60.0);

    for (cname, clip) in &engine.state.clips {
        let clip_dur = clip.duration.max(0.1);
        let stop_kt = sec_to_ktime(clip_dur);
        if stop_kt > max_stop_kt {
            max_stop_kt = stop_kt;
        }
        let safe_clip = fbx_esc(cname);
        let stack_id = alloc_id();
        let layer_id = alloc_id();
        counts.anim_stack += 1;
        counts.anim_layer += 1;

        let mut stack = FbxNode::with_props("AnimationStack", vec![
            FbxProp::I64(stack_id),
            FbxProp::Str(bin_obj_name(&safe_clip, "AnimStack")),
            FbxProp::Str(String::new()),
        ]);
        let mut sp70 = FbxNode::block("Properties70");
        sp70.push(FbxNode::p_ktime("LocalStart", 0));
        sp70.push(FbxNode::p_ktime("LocalStop", stop_kt));
        sp70.push(FbxNode::p_ktime("ReferenceStart", 0));
        sp70.push(FbxNode::p_ktime("ReferenceStop", stop_kt));
        stack.push(sp70);
        objects.push(stack);

        let layer = FbxNode::with_props("AnimationLayer", vec![
            FbxProp::I64(layer_id),
            FbxProp::Str(bin_obj_name("BaseLayer", "AnimLayer")),
            FbxProp::Str(String::new()),
        ]);
        objects.push(layer);
        conns.push(FbxNode::conn_oo(layer_id, stack_id));
        takes_list.push((safe_clip, stop_kt));

        // 1. Bake constrained rigs (IK / foot_lock / spring_bone / look_at) directly into bone T/R/S curves
        let mut baked_rigs: HashSet<String> = HashSet::new();
        for (rid, rig) in &engine.state.rigs {
            if rig.bones.is_empty() || !rig_has_constraints(rig, clip) {
                continue;
            }
            baked_rigs.insert(rid.clone());
            let steps = ((clip_dur * bake_fps).ceil() as usize).clamp(2, 240);
            let mut k_times: Vec<i64> = Vec::with_capacity(steps + 1);
            let nb = rig.bones.len();
            let bone_idx_map: HashMap<&str, usize> = rig.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
            let parent_idx: Vec<Option<usize>> = rig
                .bones
                .iter()
                .map(|b| b.parent.as_deref().and_then(|pn| bone_idx_map.get(pn).copied()))
                .collect();

            let mut pos_samples: Vec<Vec<[f64; 3]>> = vec![Vec::with_capacity(steps + 1); nb];
            let mut rot_samples: Vec<Vec<[f64; 3]>> = vec![Vec::with_capacity(steps + 1); nb];
            let mut scl_samples: Vec<Vec<[f64; 3]>> = vec![Vec::with_capacity(steps + 1); nb];

            for s in 0..=steps {
                let t = clip_dur * (s as f32 / steps as f32);
                k_times.push(sec_to_ktime(t));
                let mut look_targets: HashMap<String, Vec3> = HashMap::new();
                for la in &rig.look_ats {
                    if let Some(rest) = la.target.strip_prefix('@') {
                        if let Some(v) = parse_at_vec3(rest) {
                            look_targets.insert(la.target.clone(), v);
                        }
                    } else if let Some(wp) = engine.resolve_anchor_world_pos_at(&la.target, t) {
                        look_targets.insert(la.target.clone(), wp);
                    }
                }
                let (world_pose, _, _) = rig.compute_pose_matrices_with_targets(Some(clip), t, &look_targets);
                for bi in 0..nb {
                    let local_mat = if let Some(pi) = parent_idx[bi] {
                        world_pose[pi].inverse().mul(world_pose[bi])
                    } else {
                        world_pose[bi]
                    };
                    let (q, tr) = mat4_to_quat_trans(local_mat);
                    let sc = mat4_extract_scale(local_mat);
                    let eul = fbx_rot(quat_to_euler_deg(q), axis_sign);
                    let eul_u = if let Some(prev) = rot_samples[bi].last() {
                        [unwrap_deg(prev[0], eul[0]), unwrap_deg(prev[1], eul[1]), unwrap_deg(prev[2], eul[2])]
                    } else {
                        eul
                    };
                    pos_samples[bi].push(fbx_pos(tr, cm_scale, axis_sign));
                    rot_samples[bi].push(eul_u);
                    scl_samples[bi].push([sc[0] as f64, sc[1] as f64, sc[2] as f64]);
                }
            }

            for (bi, b) in rig.bones.iter().enumerate() {
                let key = format!("{}:{}", rid, b.name);
                let Some(&bone_id) = bone_model_ids.get(&key) else { continue; };
                let base = bone_local_base.get(&key).copied().unwrap_or(b.head);
                let base_fbx = fbx_pos(base, cm_scale, axis_sign);

                let pos_moved = pos_samples[bi].iter().any(|p| {
                    (p[0] - base_fbx[0]).abs() > 1e-3 || (p[1] - base_fbx[1]).abs() > 1e-3 || (p[2] - base_fbx[2]).abs() > 1e-3
                });
                let rot_moved = rot_samples[bi].iter().any(|r| r[0].abs() > 1e-3 || r[1].abs() > 1e-3 || r[2].abs() > 1e-3);
                let scl_moved = scl_samples[bi].iter().any(|s| (s[0] - 1.0).abs() > 1e-3 || (s[1] - 1.0).abs() > 1e-3 || (s[2] - 1.0).abs() > 1e-3);

                if pos_moved {
                    emit_vec3_curve_node("T", "Lcl Translation", bone_id, layer_id, base_fbx, &k_times, &pos_samples[bi], false, alloc_id, objects, conns, counts);
                }
                if rot_moved {
                    emit_vec3_curve_node("R", "Lcl Rotation", bone_id, layer_id, [0.0; 3], &k_times, &rot_samples[bi], false, alloc_id, objects, conns, counts);
                }
                if scl_moved {
                    emit_vec3_curve_node("S", "Lcl Scaling", bone_id, layer_id, [1.0; 3], &k_times, &scl_samples[bi], false, alloc_id, objects, conns, counts);
                }
            }
        }

        // 2. Standard object & unconstrained bone TRS tracks
        for tr in &clip.tracks {
            if tr.keys.is_empty() || !matches!(tr.prop.as_str(), "pos" | "rot" | "scale") {
                continue;
            }
            let is_bone = tr.target.contains(':');
            if is_bone {
                if let Some((rid, _)) = tr.target.split_once(':') {
                    if baked_rigs.contains(rid) {
                        continue;
                    }
                }
            }
            let (target_id, canon_key) = if is_bone {
                if let Some(&bid) = bone_model_ids.get(&tr.target) {
                    (Some(bid), tr.target.clone())
                } else if let Some((rid, bname)) = tr.target.split_once(':') {
                    let resolved = engine
                        .state
                        .rigs
                        .get(rid)
                        .and_then(|rig| rig.canonical_bone_name(bname))
                        .map(|canon| format!("{}:{}", rid, canon));
                    if let Some(ck) = resolved {
                        (bone_model_ids.get(&ck).copied(), ck)
                    } else {
                        (None, tr.target.clone())
                    }
                } else {
                    (None, tr.target.clone())
                }
            } else {
                (obj_model_ids.get(&tr.target).copied(), tr.target.clone())
            };
            let Some(model_id) = target_id else { continue; };

            let all_step = tr.keys.iter().all(|k| k.ease.eq_ignore_ascii_case("step"));
            let all_linear = tr.keys.iter().all(|k| k.ease.eq_ignore_ascii_case("linear"));
            let t_start = tr.keys.first().map(|k| k.time).unwrap_or(0.0);
            let t_end = tr.keys.last().map(|k| k.time).unwrap_or(0.0);
            let need_bake = tr.keys.len() >= 2 && (t_end - t_start) > 1e-3 && (!clip.hitstops.is_empty() || (!all_step && !all_linear) || tr.prop == "rot");

            let sample_times: Vec<f32> = if need_bake {
                let steps = (((t_end - t_start) * bake_fps).ceil() as usize).clamp(2, 240);
                (0..=steps).map(|s| t_start + (t_end - t_start) * (s as f32 / steps as f32)).collect()
            } else {
                tr.keys.iter().map(|k| k.time).collect()
            };
            let k_times: Vec<i64> = sample_times.iter().map(|&t| sec_to_ktime(t)).collect();

            match tr.prop.as_str() {
                "pos" => {
                    let (base, poff) = if is_bone {
                        let b_base = bone_local_base.get(&canon_key).copied().unwrap_or([0.0; 3]);
                        let b_off = canon_key
                            .split_once(':')
                            .and_then(|(rid, bn)| {
                                let rig = engine.state.rigs.get(rid)?;
                                let bi = rig.bone_index(bn)?;
                                Some(rig.bones[bi].pos_offset)
                            })
                            .unwrap_or([0.0; 3]);
                        (b_base, b_off)
                    } else {
                        ([0.0; 3], [0.0; 3])
                    };
                    let base_fbx = fbx_pos([base[0] + poff[0], base[1] + poff[1], base[2] + poff[2]], cm_scale, axis_sign);
                    let vals: Vec<[f64; 3]> = sample_times
                        .iter()
                        .map(|&t| {
                            let v = tr.sample(clip.remap_time(t));
                            fbx_pos([base[0] + poff[0] + v[0], base[1] + poff[1] + v[1], base[2] + poff[2] + v[2]], cm_scale, axis_sign)
                        })
                        .collect();
                    emit_vec3_curve_node("T", "Lcl Translation", model_id, layer_id, base_fbx, &k_times, &vals, all_step, alloc_id, objects, conns, counts);
                }
                "rot" => {
                    let base_q = if is_bone {
                        canon_key.split_once(':').and_then(|(rid, bn)| {
                            let rig = engine.state.rigs.get(rid)?;
                            let bi = rig.bone_index(bn)?;
                            Some(euler_deg_to_quat(rig.bones[bi].rot))
                        }).unwrap_or([0.0, 0.0, 0.0, 1.0])
                    } else {
                        [0.0, 0.0, 0.0, 1.0]
                    };
                    let mut vals: Vec<[f64; 3]> = Vec::with_capacity(sample_times.len());
                    for &t in &sample_times {
                        let q = tr.sample_quat(clip.remap_time(t));
                        let q_comb = if is_bone { quat_mul(base_q, q) } else { q };
                        let e = fbx_rot(quat_to_euler_deg(q_comb), axis_sign);
                        let e_u = if let Some(prev) = vals.last() {
                            [unwrap_deg(prev[0], e[0]), unwrap_deg(prev[1], e[1]), unwrap_deg(prev[2], e[2])]
                        } else {
                            e
                        };
                        vals.push(e_u);
                    }
                    emit_vec3_curve_node("R", "Lcl Rotation", model_id, layer_id, [0.0; 3], &k_times, &vals, all_step, alloc_id, objects, conns, counts);
                }
                "scale" => {
                    let b_scl = if is_bone {
                        canon_key
                            .split_once(':')
                            .and_then(|(rid, bn)| {
                                let rig = engine.state.rigs.get(rid)?;
                                let bi = rig.bone_index(bn)?;
                                Some(rig.bones[bi].scale)
                            })
                            .unwrap_or([1.0, 1.0, 1.0])
                    } else {
                        [1.0, 1.0, 1.0]
                    };
                    let vals: Vec<[f64; 3]> = sample_times
                        .iter()
                        .map(|&t| {
                            let s = tr.sample(clip.remap_time(t));
                            [(b_scl[0] * s[0]) as f64, (b_scl[1] * s[1]) as f64, (b_scl[2] * s[2]) as f64]
                        })
                        .collect();
                    emit_vec3_curve_node("S", "Lcl Scaling", model_id, layer_id, [b_scl[0] as f64, b_scl[1] as f64, b_scl[2] as f64], &k_times, &vals, all_step, alloc_id, objects, conns, counts);
                }
                _ => {}
            }
        }

        // 3. Morph Target / BlendShapeChannel `DeformPercent` (0..100) animation tracks
        for tr in &clip.tracks {
            let Some(mname) = tr.prop.strip_prefix("morph:") else { continue; };
            if tr.keys.is_empty() { continue; }
            let Some(&ch_id) = morph_channel_ids.get(&(tr.target.clone(), mname.to_string())) else { continue; };
            let t_start = tr.keys.first().map(|k| k.time).unwrap_or(0.0);
            let t_end = tr.keys.last().map(|k| k.time).unwrap_or(0.0);
            let steps = (((t_end - t_start).max(0.05) * bake_fps).ceil() as usize).clamp(2, 180);
            let mut k_times = Vec::with_capacity(steps + 1);
            let mut vals = Vec::with_capacity(steps + 1);
            for s in 0..=steps {
                let t = t_start + (t_end - t_start) * (s as f32 / steps as f32);
                k_times.push(sec_to_ktime(t));
                vals.push(tr.sample(clip.remap_time(t))[0] * 100.0);
            }
            emit_scalar_curve_node(
                "DeformPercent",
                "DeformPercent",
                "d|DeformPercent",
                ch_id,
                layer_id,
                0.0,
                &k_times,
                &vals,
                alloc_id,
                objects,
                conns,
                counts,
            );
        }
    }

    (takes_list, max_stop_kt)
}
