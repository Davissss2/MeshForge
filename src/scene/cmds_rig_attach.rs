// Universal Prop-to-Rig Hand/Socket Preview (`attach_rig`) & Articulated Joint Metadata (`joint`)
// Allows previewing any prop/group inside an R15/R6 ghost or animated rig socket (e.g. RightHand)
// using exact Roblox Motor6D C0/C1 semantics without mutating model-local modeling coordinates.

use std::collections::HashMap;

use crate::anim::AnimClip;
use crate::math::{Mat4, Vec3};
use crate::scene::{JointDef, RigPreviewAttach, SceneEngine, SceneObject};

/// Parse `x,y,z` or `x,y,z,rx,ry,rz` into `[x, y, z, rx_deg, ry_deg, rz_deg]`.
pub fn parse_cframe6(raw: &str) -> Result<[f32; 6], String> {
    let nums: Vec<f32> = raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f32>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| format!("invalid CFrame value '{}' (expected x,y,z or x,y,z,rx,ry,rz)", raw))?;
    match nums.len() {
        3 => Ok([nums[0], nums[1], nums[2], 0.0, 0.0, 0.0]),
        6 => Ok([nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]]),
        _ => Err(format!("invalid CFrame value '{}' (expected 3 or 6 numbers)", raw)),
    }
}

/// Canonicalize common Roblox R15/R6 limb & grip socket aliases.
pub fn canonical_rig_socket(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
        "righthand" | "right_hand" | "rhand" | "hand_r" | "rightgrip" | "right_grip" | "rightgripattachment" => "RightHand".into(),
        "lefthand" | "left_hand" | "lhand" | "hand_l" | "leftgrip" | "left_grip" | "leftgripattachment" => "LeftHand".into(),
        "rightarm" | "right_arm" | "arm_r" => "RightArm".into(),
        "leftarm" | "left_arm" | "arm_l" => "LeftArm".into(),
        "rightlowerarm" | "right_lower_arm" | "forearm_r" => "RightLowerArm".into(),
        "leftlowerarm" | "left_lower_arm" | "forearm_l" => "LeftLowerArm".into(),
        "rightupperarm" | "right_upper_arm" => "RightUpperArm".into(),
        "leftupperarm" | "left_upper_arm" => "LeftUpperArm".into(),
        "uppertorso" | "upper_torso" | "chest" | "back" => "UpperTorso".into(),
        "lowertorso" | "lower_torso" | "waist" | "pelvis" | "hips" => "LowerTorso".into(),
        "torso" => "Torso".into(),
        "head" => "Head".into(),
        _ => raw.trim().to_string(),
    }
}

/// Exact Roblox `CFrame.new(x,y,z) * CFrame.Angles(rad(rx), rad(ry), rad(rz))` (`Rx * Ry * Rz`)
/// scaled from studs into current MeshForge scene units (`inv_studs = 1.0 / studs_scale`).
pub fn mat4_from_roblox_cframe6(cf: [f32; 6], inv_studs: f32) -> Mat4 {
    let (sx, cx) = cf[3].to_radians().sin_cos();
    let (sy, cy) = cf[4].to_radians().sin_cos();
    let (sz, cz) = cf[5].to_radians().sin_cos();
    // R = Rx * Ry * Rz (column-major)
    let r00 = cy * cz;
    let r01 = -cy * sz;
    let r02 = sy;
    let r10 = cx * sz + sx * sy * cz;
    let r11 = cx * cz - sx * sy * sz;
    let r12 = -sx * cy;
    let r20 = sx * sz - cx * sy * cz;
    let r21 = sx * cz + cx * sy * sz;
    let r22 = cx * cy;
    Mat4 {
        m: [
            r00, r10, r20, 0.0,
            r01, r11, r21, 0.0,
            r02, r12, r22, 0.0,
            cf[0] * inv_studs, cf[1] * inv_studs, cf[2] * inv_studs, 1.0,
        ],
    }
}

/// Exact inverse of a rigid-body 4x4 transform `(R, t)` -> `(R^T, -R^T * t)`.
pub fn mat4_rigid_inverse(a: Mat4) -> Mat4 {
    let r00 = a.m[0]; let r10 = a.m[1]; let r20 = a.m[2];
    let r01 = a.m[4]; let r11 = a.m[5]; let r21 = a.m[6];
    let r02 = a.m[8]; let r12 = a.m[9]; let r22 = a.m[10];
    let tx = a.m[12]; let ty = a.m[13]; let tz = a.m[14];
    let itx = -(r00 * tx + r10 * ty + r20 * tz);
    let ity = -(r01 * tx + r11 * ty + r21 * tz);
    let itz = -(r02 * tx + r12 * ty + r22 * tz);
    Mat4 {
        m: [
            r00, r01, r02, 0.0,
            r10, r11, r12, 0.0,
            r20, r21, r22, 0.0,
            itx, ity, itz, 1.0,
        ],
    }
}

/// Conjugate a Roblox-space transform into MeshForge-space via `S = diag(-1, 1, -1)` (exact 180 deg Y basis change).
pub fn roblox_to_mf_mat4(m_rbx: Mat4) -> Mat4 {
    let s = Mat4 {
        m: [
            -1.0, 0.0,  0.0, 0.0,
             0.0, 1.0,  0.0, 0.0,
             0.0, 0.0, -1.0, 0.0,
             0.0, 0.0,  0.0, 1.0,
        ],
    };
    s.mul(m_rbx).mul(s)
}

/// Format `[x, y, z, rx_deg, ry_deg, rz_deg]` into a clean Roblox Luau `CFrame` expression.
pub fn format_cframe6_luau(cf: [f32; 6]) -> String {
    let has_rot = cf[3].abs() > 1e-3 || cf[4].abs() > 1e-3 || cf[5].abs() > 1e-3;
    if has_rot {
        format!(
            "CFrame.new({:.4}, {:.4}, {:.4}) * CFrame.Angles(math.rad({:.2}), math.rad({:.2}), math.rad({:.2}))",
            cf[0], cf[1], cf[2], cf[3], cf[4], cf[5]
        )
    } else {
        format!("CFrame.new({:.4}, {:.4}, {:.4})", cf[0], cf[1], cf[2])
    }
}

impl SceneEngine {
    /// `attach_rig <part|@group|pat|all> <socket_or_limb> [c0=x,y,z[,rx,ry,rz]] [c1=x,y,z[,rx,ry,rz]] [rig=r15|r6|r15_seated|r6_seated] [pose=hold|stand|seated]`
    /// `attach_rig clear`
    pub(super) fn cmd_attach_rig(&mut self, args: &[String]) -> Result<(), String> {
        let first = args
            .first()
            .ok_or("usage: attach_rig <part|@group|all> <RightHand|LeftHand|Head|UpperTorso|...> [c0=x,y,z[,rx,ry,rz]] [c1=x,y,z[,rx,ry,rz]] [rig=r15|r6] [pose=hold|stand]")?;
        let first_low = first.to_ascii_lowercase();
        if matches!(first_low.as_str(), "clear" | "off" | "none" | "rm") {
            self.state.rig_previews.clear();
            return Ok(());
        }
        let raw_limb = args
            .get(1)
            .ok_or("attach_rig requires target limb/socket (e.g. RightHand, LeftHand, Head, UpperTorso)")?;
        let limb = canonical_rig_socket(raw_limb);

        let mut c0 = [0.0f32; 6];
        let mut c1 = [0.0f32; 6];
        let mut explicit_c1 = false;
        let mut grip_anchor_opt: Option<String> = None;
        let mut rig_kind: Option<String> = None;
        let mut pose_opt: Option<String> = None;

        for tok in args.iter().skip(2) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "c0" => c0 = parse_cframe6(v)?,
                    "c1" => {
                        c1 = parse_cframe6(v)?;
                        explicit_c1 = true;
                    }
                    "grip" | "grip_anchor" | "attachment" => {
                        if !v.trim().is_empty() {
                            grip_anchor_opt = Some(v.trim().to_string());
                        }
                    }
                    "pos" | "p" | "offset" => {
                        let p = parse_cframe6(v)?;
                        c0[0] = p[0]; c0[1] = p[1]; c0[2] = p[2];
                    }
                    "rot" | "r" => {
                        let r = parse_cframe6(v)?;
                        c0[3] = r[0]; c0[4] = r[1]; c0[5] = r[2];
                    }
                    "rig" => rig_kind = Some(v.to_ascii_lowercase()),
                    "pose" => pose_opt = Some(v.to_ascii_lowercase()),
                    _ => {}
                }
            }
        }

        // Auto-snap to named `GripAttachment` / `RightGripAttachment` / `Grip` socket when `c1` wasn't explicitly specified!
        if !explicit_c1 {
            let wanted = grip_anchor_opt.as_deref();
            let found_sock = self.state.sockets.iter().find(|s| {
                if let Some(w) = wanted {
                    s.id.eq_ignore_ascii_case(w)
                } else {
                    let low = s.id.to_ascii_lowercase();
                    low == "gripattachment" || low == "rightgripattachment" || low == "leftgripattachment" || low == "grip"
                }
            });
            if let Some(sk) = found_sock {
                let st = self.studs_scale();
                let wp = self.resolve_anchor_world_pos_at(&sk.id, self.state.timeline.time)
                    .unwrap_or_else(|| Vec3::from_arr(sk.pos));
                // Convert MeshForge local grip coords -> Roblox studs (Z flipped)
                c1 = [wp.x * st, wp.y * st, -wp.z * st, sk.rot[0], sk.rot[1], sk.rot[2]];
            }
        }

        // Auto-spawn reference rig if neither ref_rig nor animated rig exists (or if caller explicitly passed rig=...)
        let has_ref = self.state.objects.iter().any(|o| o.is_ref);
        let has_rig = !self.state.rigs.is_empty();
        if rig_kind.is_some() || (!has_ref && !has_rig) {
            let rk = rig_kind.as_deref().unwrap_or("roblox_r15");
            let default_pose = if limb == "RightHand" || limb == "LeftHand" { "hold" } else { "stand" };
            let pose = pose_opt.as_deref().unwrap_or(default_pose);
            self.cmd_ref_rig(&[rk.to_string(), format!("pose={}", pose)])?;
        }

        // Resolve root object IDs to attach (avoid double-transforming parent+child pairs)
        let mut matched: Vec<String> = Vec::new();
        if first_low == "all" || first == "*" {
            for o in &self.state.objects {
                if !o.visible || o.is_ref || o.id.starts_with("UCX_") || matches!(o.kind.as_str(), "plane" | "floor" | "terrain") {
                    continue;
                }
                matched.push(o.id.clone());
            }
        } else if let Some(gname) = first.strip_prefix('@') {
            if let Some(mems) = self.state.groups.get(gname) {
                matched.extend(mems.iter().cloned());
            } else if self.state.objects.iter().any(|o| o.id == gname && !o.is_ref) {
                matched.push(gname.to_string());
            } else {
                return Err(format!("attach_rig group '@{}' not found", gname));
            }
        } else if let Some(mems) = self.state.groups.get(first) {
            matched.extend(mems.iter().cloned());
        } else {
            for o in &self.state.objects {
                if !o.is_ref && super::cmds_ai::matches_wildcard(&o.id, first) {
                    matched.push(o.id.clone());
                }
            }
        }
        if matched.is_empty() {
            return Err(format!("attach_rig target '{}' matched 0 objects", first));
        }

        // Keep only roots whose parent is not also in `matched`
        let matched_set: std::collections::HashSet<&str> = matched.iter().map(|s| s.as_str()).collect();
        let mut roots: Vec<String> = Vec::new();
        for id in &matched {
            let has_matched_anc = {
                let mut cur = self.state.objects.iter().find(|o| o.id == *id).and_then(|o| o.parent.as_deref());
                let mut found = false;
                let mut depth = 0;
                while let Some(pid) = cur {
                    if matched_set.contains(pid) {
                        found = true;
                        break;
                    }
                    depth += 1;
                    if depth > 16 { break; }
                    cur = self.state.objects.iter().find(|o| o.id == pid).and_then(|o| o.parent.as_deref());
                }
                found
            };
            if !has_matched_anc && !roots.contains(id) {
                roots.push(id.clone());
            }
        }

        let entry = RigPreviewAttach {
            target: first.clone(),
            members: roots,
            limb,
            c0,
            c1,
        };
        if let Some(ex) = self.state.rig_previews.iter_mut().find(|r| r.target == entry.target) {
            *ex = entry;
        } else {
            self.state.rig_previews.push(entry);
        }
        Ok(())
    }

    /// `joint <id> <part0> <part1> [@x,y,z] [r=rx,ry,rz] [c0=x,y,z[,rx,ry,rz]] [c1=x,y,z[,rx,ry,rz]] [kind=motor6d|hinge|weld]`
    /// `joint del <id>`
    pub(super) fn cmd_joint(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: joint <id> <part0> <part1> [@pivot] [r=rx,ry,rz] [c0=...] [c1=...] [kind=motor6d|hinge|weld] | joint del <id>")?
            .clone();
        if id == "del" || id == "rm" {
            if let Some(tid) = args.get(1) {
                self.state.joints.retain(|j| j.id != *tid);
            }
            return Ok(());
        }
        let part0 = args.get(1).ok_or("joint requires <part0> and <part1>")?.trim_start_matches('@').to_string();
        let part1 = args.get(2).ok_or("joint requires <part1>")?.trim_start_matches('@').to_string();
        let mut pivot: Option<[f32; 3]> = None;
        let mut rot = [0.0f32; 3];
        let mut c0: Option<[f32; 6]> = None;
        let mut c1: Option<[f32; 6]> = None;
        let mut kind = "motor6d".to_string();

        for tok in args.iter().skip(3) {
            if let Some(rest) = tok.strip_prefix('@') {
                pivot = Some(self.try_resolve_pos_expr(rest)?);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "pivot" | "pos" | "p" => {
                        let p = parse_cframe6(v)?;
                        pivot = Some([p[0], p[1], p[2]]);
                    }
                    "rot" | "r" => {
                        let r = parse_cframe6(v)?;
                        rot = [r[0], r[1], r[2]];
                    }
                    "c0" => c0 = Some(parse_cframe6(v)?),
                    "c1" => c1 = Some(parse_cframe6(v)?),
                    "kind" | "type" => kind = v.to_ascii_lowercase(),
                    _ => {}
                }
            }
        }
        let j = JointDef { id: id.clone(), part0, part1, pivot, rot, c0, c1, kind };
        if let Some(ex) = self.state.joints.iter_mut().find(|x| x.id == id) {
            *ex = j;
        } else {
            self.state.joints.push(j);
        }
        Ok(())
    }

    /// Summarize active `rig_previews` with Roblox `Motor6D`/`Tool.Grip` CFrame expressions and sleeve/arm overlap diagnostics.
    #[allow(dead_code)]
    pub fn compute_grip_preview_report_json(&self) -> serde_json::Value {
        use serde_json::json;
        let mut items = Vec::new();
        let arm_ids = ["__ref_RightLowerArm", "__ref_RightUpperArm", "__ref_RightArm", "__ref_LeftLowerArm", "__ref_LeftUpperArm", "__ref_LeftArm"];
        let arm_boxes: Vec<(&str, Vec3, Vec3)> = self
            .state
            .objects
            .iter()
            .filter(|o| o.is_ref && arm_ids.iter().any(|&a| o.id == a))
            .map(|o| {
                let (mn, mx) = self.world_bounds(o);
                (o.id.as_str(), mn, mx)
            })
            .collect();

        for rp in &self.state.rig_previews {
            let mut pmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut pmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            let mut any_prop = false;
            for o in &self.state.objects {
                if o.is_ref || !o.visible { continue; }
                if rp.members.iter().any(|m| m == &o.id) || o.parent.as_deref().map(|p| rp.members.iter().any(|m| m == p)).unwrap_or(false) {
                    let (mn, mx) = self.world_bounds(o);
                    pmin = pmin.min(mn);
                    pmax = pmax.max(mx);
                    any_prop = true;
                }
            }
            let mut clipped_limbs = Vec::new();
            if any_prop {
                for &(aid, amn, amx) in &arm_boxes {
                    // Check meaningful intersection volume (> 1.5cm overlap on all 3 axes)
                    let ox = pmax.x.min(amx.x) - pmin.x.max(amn.x);
                    let oy = pmax.y.min(amx.y) - pmin.y.max(amn.y);
                    let oz = pmax.z.min(amx.z) - pmin.z.max(amn.z);
                    if ox > 0.025 && oy > 0.025 && oz > 0.025 {
                        clipped_limbs.push(aid.trim_start_matches("__ref_").to_string());
                    }
                }
            }
            items.push(json!({
                "target": rp.target,
                "limb": rp.limb,
                "c0_luau": format_cframe6_luau(rp.c0),
                "c1_luau": format_cframe6_luau(rp.c1),
                "tool_grip_luau": format_cframe6_luau(rp.c1),
                "arm_clipping": !clipped_limbs.is_empty(),
                "clipped_limbs": clipped_limbs
            }));
        }
        json!(items)
    }

    /// Resolve world matrix of an attached `RigPreviewAttach` for a root object during rendering/preview.
    pub(super) fn resolve_rig_preview_for_root(
        &self,
        root_id: &str,
        t: f32,
        clip: Option<&AnimClip>,
        map: &HashMap<&str, &SceneObject>,
        rig_world_poses: Option<&HashMap<&str, Vec<Mat4>>>,
    ) -> Option<Mat4> {
        let preview = self
            .state
            .rig_previews
            .iter()
            .find(|rp| rp.members.iter().any(|m| m == root_id))?;

        let inv_studs = 1.0 / self.studs_scale().max(1e-4);
        let limb_mat = self.resolve_preview_limb_matrix(&preview.limb, t, clip, map, rig_world_poses, inv_studs)?;
        let c0_m = mat4_from_roblox_cframe6(preview.c0, inv_studs);
        let c1_inv = mat4_rigid_inverse(mat4_from_roblox_cframe6(preview.c1, inv_studs));
        let rel_mf = roblox_to_mf_mat4(c0_m.mul(c1_inv));
        Some(limb_mat.mul(rel_mf))
    }

    fn resolve_preview_limb_matrix(
        &self,
        limb: &str,
        t: f32,
        clip: Option<&AnimClip>,
        map: &HashMap<&str, &SceneObject>,
        rig_world_poses: Option<&HashMap<&str, Vec<Mat4>>>,
        inv_studs: f32,
    ) -> Option<Mat4> {
        // 1. Direct ghost ref_rig part (`__ref_RightHand`, `__ref_Head`, etc.)
        let direct_ref = format!("__ref_{}", limb);
        if let Some(ro) = map.get(direct_ref.as_str()) {
            return Some(Mat4::from_trs(ro.pos, ro.rot, [1.0, 1.0, 1.0]));
        }
        // 2. R6 hand fallback -> bottom grip point of `__ref_RightArm` / `__ref_LeftArm` (-1.0 stud along local Y)
        if limb == "RightHand" {
            if let Some(ro) = map.get("__ref_RightArm") {
                let arm_m = Mat4::from_trs(ro.pos, ro.rot, [1.0, 1.0, 1.0]);
                return Some(arm_m.mul(Mat4::from_trs([0.0, -0.95 * inv_studs, 0.0], [0.0; 3], [1.0; 3])));
            }
            if let Some(ro) = map.get("__ref_RightLowerArm") {
                let arm_m = Mat4::from_trs(ro.pos, ro.rot, [1.0, 1.0, 1.0]);
                return Some(arm_m.mul(Mat4::from_trs([0.0, -0.45 * inv_studs, 0.0], [0.0; 3], [1.0; 3])));
            }
        }
        if limb == "LeftHand" {
            if let Some(ro) = map.get("__ref_LeftArm") {
                let arm_m = Mat4::from_trs(ro.pos, ro.rot, [1.0, 1.0, 1.0]);
                return Some(arm_m.mul(Mat4::from_trs([0.0, -0.95 * inv_studs, 0.0], [0.0; 3], [1.0; 3])));
            }
            if let Some(ro) = map.get("__ref_LeftLowerArm") {
                let arm_m = Mat4::from_trs(ro.pos, ro.rot, [1.0, 1.0, 1.0]);
                return Some(arm_m.mul(Mat4::from_trs([0.0, -0.45 * inv_studs, 0.0], [0.0; 3], [1.0; 3])));
            }
        }
        if limb == "UpperTorso" {
            if let Some(ro) = map.get("__ref_Torso") {
                return Some(Mat4::from_trs(ro.pos, ro.rot, [1.0, 1.0, 1.0]));
            }
        }
        // 3. Real animated rig bone (`RightHand`, `hand_r`, etc.)
        let bone_candidates: Vec<&str> = match limb {
            "RightHand" => vec!["RightHand", "hand_r", "RightLowerArm", "Right Arm", "mixamorig:RightHand"],
            "LeftHand" => vec!["LeftHand", "hand_l", "LeftLowerArm", "Left Arm", "mixamorig:LeftHand"],
            "UpperTorso" => vec!["UpperTorso", "Torso", "chest", "spine"],
            "Head" => vec!["Head", "head"],
            other => vec![other],
        };
        for (rid, rig) in &self.state.rigs {
            for cand in &bone_candidates {
                if let Some(bi) = rig.bone_index(cand) {
                    if let Some(poses) = rig_world_poses.and_then(|m| m.get(rid.as_str())) {
                        if let Some(&bm) = poses.get(bi) {
                            return Some(bm);
                        }
                    }
                    let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
                    return Some(world_pose[bi]);
                }
            }
        }
        // 4. Named SocketDef fallback
        if let Some(sk) = self.state.sockets.iter().find(|s| s.id.eq_ignore_ascii_case(limb)) {
            let wp = self.resolve_anchor_world_pos_at(&sk.id, t).unwrap_or(Vec3::from_arr(sk.pos));
            return Some(Mat4::from_trs(wp.to_arr(), sk.rot, [1.0; 3]));
        }
        None
    }
}
