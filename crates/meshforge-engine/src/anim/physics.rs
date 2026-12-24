// Cascadeur-style Procedural Animation Physics Polish (Clean-Room MIT)
// - Center-of-Mass (CoM) stance grounding over active foot support polygon
// - Exact gravity parabola fitting on airborne root-Y jump intervals
// - Horizontal XZ Root Motion extraction into `root` track (UE5/Unity/Godot/Roblox ready)

use crate::math::Vec3;
use crate::rig::RigDef;
use super::{resolve_semantic_bone, AnimClip};

fn bone_mass_weight(name: &str) -> f32 {
    let low = name.to_ascii_lowercase();
    if low.contains("hip") || low.contains("pelvis") || low.contains("lowertorso") || low == "torso" {
        0.24
    } else if low.contains("chest") || low.contains("spine") || low.contains("uppertorso") {
        0.26
    } else if low.contains("head") || low.contains("neck") {
        0.09
    } else if low.contains("thigh") || low.contains("upper_leg") || low.contains("upperleg") {
        0.10
    } else if low.contains("shin") || low.contains("calf") || low.contains("lower_leg") || low.contains("lowerleg") || low.contains("leg") {
        0.06
    } else if low.contains("foot") || low.contains("ankle") {
        0.02
    } else if low.contains("upper_arm") || low.contains("upperarm") || low.contains("shoulder") || low.contains("arm") {
        0.04
    } else if low.contains("lower_arm") || low.contains("lowerarm") || low.contains("forearm") || low.contains("hand") {
        0.025
    } else {
        0.03
    }
}

fn find_foot_bones(rig: &RigDef) -> Vec<(usize, bool)> {
    // Returns (bone_idx, use_tail_as_contact)
    let mut exact = Vec::new();
    let mut legs = Vec::new();
    for (i, b) in rig.bones.iter().enumerate() {
        let low = b.name.to_ascii_lowercase();
        if low.contains("foot") || low.contains("ankle") || low.contains("paw") || low.contains("claw") {
            exact.push((i, false));
        } else if low.contains("leg") || low.contains("shin") || low.contains("calf") {
            legs.push((i, true));
        }
    }
    if !exact.is_empty() { exact } else { legs }
}

fn collect_sample_times(clip: &AnimClip) -> Vec<f32> {
    let dur = clip.duration.max(0.1);
    let steps = ((dur * 16.0).ceil() as usize).clamp(8, 48);
    let mut times: Vec<f32> = (0..=steps).map(|s| dur * (s as f32 / steps as f32)).collect();
    for tr in &clip.tracks {
        for k in &tr.keys {
            if k.time >= 0.0 && k.time <= dur && !times.iter().any(|&et| (et - k.time).abs() < 5e-3) {
                times.push(k.time);
            }
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    times
}

/// Apply Cascadeur-style physics polish to `clip` on `rig`:
/// - `balance_com`: nudge hips XZ toward grounded foot support polygon center to eliminate tipping
/// - `ballistic`: fit exact gravity parabola `y(t) = y0 + v0*t - 0.5*g*t^2` over airborne intervals
/// - `extract_root`: transfer horizontal XZ hips translation into `root` track while zeroing hips horizontal drift
pub fn apply_anim_physics(
    rig: &RigDef,
    clip: &mut AnimClip,
    balance_com: bool,
    ballistic: bool,
    extract_root: bool,
) -> String {
    if rig.bones.is_empty() {
        return format!("anim_phys({}): skipped (empty rig)", rig.id);
    }

    let bnames: Vec<String> = rig.bones.iter().map(|b| b.name.clone()).collect();
    let hips_name = resolve_semantic_bone("hips", &bnames)
        .or_else(|| {
            rig.bones
                .iter()
                .find(|b| !b.name.eq_ignore_ascii_case("root"))
                .map(|b| b.name.clone())
        })
        .unwrap_or_else(|| rig.bones[0].name.clone());
    let hips_idx = rig.bone_index(&hips_name).unwrap_or(0);
    let hips_target = format!("{}:{}", rig.id, hips_name);

    let root_name = rig
        .bones
        .iter()
        .find(|b| b.name.eq_ignore_ascii_case("root"))
        .map(|b| b.name.as_str())
        .unwrap_or("root");
    let root_target = format!("{}:{}", rig.id, root_name);

    let foot_bones = find_foot_bones(rig);
    let masses: Vec<f32> = rig.bones.iter().map(|b| bone_mass_weight(&b.name)).collect();
    let mass_sum: f32 = masses.iter().sum::<f32>().max(1e-4);
    let tail_locals: Vec<Vec3> = rig
        .bones
        .iter()
        .map(|b| Vec3::from_arr(b.tail) - Vec3::from_arr(b.head))
        .collect();

    // Determine rest ground plane Y from foot contacts (or minimum rig bone Y)
    let ground_y = if !foot_bones.is_empty() {
        foot_bones
            .iter()
            .map(|&(fi, use_tail)| {
                if use_tail { rig.bones[fi].tail[1] } else { rig.bones[fi].head[1].min(rig.bones[fi].tail[1]) }
            })
            .fold(f32::MAX, f32::min)
    } else {
        rig.origin[1]
    };

    let mut notes: Vec<String> = Vec::new();
    let times = collect_sample_times(clip);
    let m = times.len();

    // 1. Center-of-Mass (CoM) Stance Grounding
    if balance_com && !foot_bones.is_empty() && m >= 2 {
        let mut adjusted_pos: Vec<(f32, [f32; 3])> = Vec::with_capacity(m);
        let mut balanced_frames = 0usize;
        let mut max_shift = 0.0f32;

        for &t in &times {
            let (wp, _, _) = rig.compute_pose_matrices(Some(clip), t);
            let mut com = Vec3::ZERO;
            for i in 0..rig.bones.len() {
                let h = wp[i].transform_point(Vec3::ZERO);
                let tl = wp[i].transform_point(tail_locals[i]);
                com = com + (h + tl) * (0.5 * masses[i]);
            }
            com = com / mass_sum;

            let mut sup_x = 0.0f32;
            let mut sup_z = 0.0f32;
            let mut grounded_cnt = 0usize;
            for &(fi, use_tail) in &foot_bones {
                let fp = if use_tail {
                    wp[fi].transform_point(tail_locals[fi])
                } else {
                    wp[fi].transform_point(Vec3::ZERO)
                };
                if fp.y <= ground_y + 0.14 {
                    sup_x += fp.x;
                    sup_z += fp.z;
                    grounded_cnt += 1;
                }
            }

            let cur_pos = clip.sample_target(&hips_target, "pos", t).unwrap_or([0.0; 3]);
            if grounded_cnt > 0 {
                sup_x /= grounded_cnt as f32;
                sup_z /= grounded_cnt as f32;
                let dx = ((sup_x - com.x) * 0.55).clamp(-0.35, 0.35);
                let dz = ((sup_z - com.z) * 0.55).clamp(-0.35, 0.35);
                let sh = (dx * dx + dz * dz).sqrt();
                if sh > 0.005 {
                    balanced_frames += 1;
                    max_shift = max_shift.max(sh);
                }
                adjusted_pos.push((t, [cur_pos[0] + dx, cur_pos[1], cur_pos[2] + dz]));
            } else {
                adjusted_pos.push((t, cur_pos));
            }
        }

        if balanced_frames > 0 {
            for (t, v) in adjusted_pos {
                clip.set_key(&hips_target, "pos", t, v, "spline");
            }
        }
        notes.push(format!("com_balanced={}f(max={:.3}m)", balanced_frames, max_shift));
    }

    // 2. Ballistic Gravity Parabola Fitting on Airborne Intervals
    if ballistic && m >= 3 {
        let mut hips_pos: Vec<[f32; 3]> = Vec::with_capacity(m);
        let mut airborne: Vec<bool> = Vec::with_capacity(m);
        let rest_hips_y = rig.bones[hips_idx].head[1];

        for &t in &times {
            let cur_pos = clip.sample_target(&hips_target, "pos", t).unwrap_or([0.0; 3]);
            hips_pos.push(cur_pos);
            let (wp, _, _) = rig.compute_pose_matrices(Some(clip), t);
            let is_air = if !foot_bones.is_empty() {
                foot_bones.iter().all(|&(fi, use_tail)| {
                    let fp = if use_tail {
                        wp[fi].transform_point(tail_locals[fi])
                    } else {
                        wp[fi].transform_point(Vec3::ZERO)
                    };
                    fp.y > ground_y + 0.12
                })
            } else {
                wp[hips_idx].transform_point(Vec3::ZERO).y > rest_hips_y + 0.12
            };
            airborne.push(is_air);
        }

        let mut arcs_fit = 0usize;
        let mut idx = 0usize;
        while idx < m {
            if !airborne[idx] {
                idx += 1;
                continue;
            }
            let start = idx;
            while idx < m && airborne[idx] {
                idx += 1;
            }
            let end = idx - 1;
            let i0 = start.saturating_sub(1);
            let i1 = (end + 1).min(m - 1);
            if i1 <= i0 + 1 {
                continue;
            }
            let t0 = times[i0];
            let t1 = times[i1];
            let dt_air = (t1 - t0).max(0.05);
            let y0 = hips_pos[i0][1];
            let y1 = hips_pos[i1][1];
            let y_peak = (i0..=i1).map(|k| hips_pos[k][1]).fold(f32::MIN, f32::max);
            let h_apex = (y_peak - y0.max(y1)).max(0.08);
            // Physical gravity matching natural Earth/anime hang-time while honoring authored jump apex
            let g_fit = (8.0 * h_apex / (dt_air * dt_air)).clamp(4.5, 22.0);
            let v0 = (y1 - y0) / dt_air + 0.5 * g_fit * dt_air;
            for k in (i0 + 1)..i1 {
                let tau = times[k] - t0;
                hips_pos[k][1] = y0 + v0 * tau - 0.5 * g_fit * tau * tau;
            }
            arcs_fit += 1;
        }

        if arcs_fit > 0 {
            for (k, &t) in times.iter().enumerate() {
                clip.set_key(&hips_target, "pos", t, hips_pos[k], "spline");
            }
        }
        notes.push(format!("ballistic_arcs={}", arcs_fit));
    }

    // 3. Horizontal XZ Root Motion Extraction into `root` track
    if extract_root && !hips_name.eq_ignore_ascii_case("root") {
        let extracted: Option<(Vec<(f32, [f32; 3], String)>, f32)> = clip
            .tracks
            .iter_mut()
            .find(|tr| tr.target == hips_target && tr.prop == "pos")
            .and_then(|tr| {
                if tr.keys.is_empty() {
                    return None;
                }
                let x0 = tr.keys[0].value[0];
                let z0 = tr.keys[0].value[2];
                let mut total_dist = 0.0f32;
                let mut prev = (0.0f32, 0.0f32);
                let mut root_keys = Vec::with_capacity(tr.keys.len());
                for k in &mut tr.keys {
                    let rx = k.value[0] - x0;
                    let rz = k.value[2] - z0;
                    let d = ((rx - prev.0).powi(2) + (rz - prev.1).powi(2)).sqrt();
                    total_dist += d;
                    prev = (rx, rz);
                    root_keys.push((k.time, [rx, 0.0, rz], k.ease.clone()));
                    k.value[0] = x0;
                    k.value[2] = z0;
                }
                Some((root_keys, total_dist))
            });

        if let Some((root_keys, total_dist)) = extracted {
            for (t, v, ease) in root_keys {
                clip.set_key(&root_target, "pos", t, v, &ease);
            }
            notes.push(format!("root_motion={:.3}m({})", total_dist, root_target));
        } else {
            notes.push("root_motion=0.000m(no_hips_pos)".into());
        }
    }

    if notes.is_empty() {
        format!("anim_phys({}): no passes enabled", rig.id)
    } else {
        format!("anim_phys({}): {}", rig.id, notes.join(", "))
    }
}
