// Clean-room Non-Linear Animation (NLA) Strip Evaluator (0 external deps)
// Non-destructive timeline layering with smooth fade-in/out envelopes, bone mask filtering,
// and override vs. quaternion-safe additive blending.

use serde::{Deserialize, Serialize};

use crate::math::{euler_deg_to_quat, lerp_f32, quat_mul, quat_norm, quat_slerp, quat_to_euler_deg};
use super::{bone_matches_mask, AnimClip, AnimTrack};

fn default_one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NlaStrip {
    pub name: String,
    pub clip: String,
    pub start: f32,
    pub end: f32,
    #[serde(default = "default_one")]
    pub scale: f32,
    #[serde(default = "default_one")]
    pub weight: f32,
    #[serde(default)]
    pub fade_in: f32,
    #[serde(default)]
    pub fade_out: f32,
    #[serde(default)]
    pub mask: String, // "all" | "upper" | "lower" | comma-separated bone substrings
    #[serde(default)]
    pub additive: bool,
}

#[inline]
fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mask_matches(target: &str, mask: &str) -> bool {
    let trimmed = mask.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return true;
    }
    if trimmed.contains(',') {
        trimmed
            .split(',')
            .map(str::trim)
            .filter(|tok| !tok.is_empty())
            .any(|tok| bone_matches_mask(target, tok))
    } else {
        bone_matches_mask(target, trimmed)
    }
}

fn find_clip_track<'a>(clip: &'a AnimClip, target: &str, prop: &str) -> Option<&'a AnimTrack> {
    if let Some(tr) = clip.tracks.iter().find(|tr| tr.target == target && tr.prop == prop) {
        return Some(tr);
    }
    if let Some((rig_id, bone_name)) = target.split_once(':') {
        return clip.find_bone_track(rig_id, bone_name, prop);
    }
    None
}

/// Scale a unit quaternion's rotation angle by `w >= 0` (supports weights > 1.0 for additive boosts).
#[inline]
fn scale_quat_weight(q: [f32; 4], w: f32) -> [f32; 4] {
    if w <= 1.0 {
        return quat_slerp([0.0, 0.0, 0.0, 1.0], q, w);
    }
    let (qx, qy, qz, qw) = if q[3] < 0.0 {
        (-q[0], -q[1], -q[2], -q[3])
    } else {
        (q[0], q[1], q[2], q[3])
    };
    let sin_half = (qx * qx + qy * qy + qz * qz).sqrt();
    if sin_half < 1e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let half_angle = sin_half.atan2(qw);
    let new_half = (half_angle * w).min(std::f32::consts::PI * 0.995);
    let (s, c) = new_half.sin_cos();
    let inv = s / sin_half;
    quat_norm([qx * inv, qy * inv, qz * inv, c])
}

/// Evaluate active NLA strips non-destructively at global time `t` for a given `(target, prop)` channel.
/// Returns `None` if no active strip affects `(target, prop)` at time `t`.
pub fn sample_nla_channel(
    strips: &[NlaStrip],
    clips: &[AnimClip],
    target: &str,
    prop: &str,
    t: f32,
    default_val: [f32; 3],
) -> Option<[f32; 3]> {
    if strips.is_empty() {
        return None;
    }

    let is_rot = prop == "rot";
    let is_scale = prop == "scale";
    let mut acc_val = default_val;
    let mut acc_quat = if is_rot {
        euler_deg_to_quat(default_val)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let mut touched = false;

    for strip in strips {
        let strip_dur = strip.end - strip.start;
        if strip_dur <= 1e-6 || t < strip.start - 1e-6 || t > strip.end + 1e-6 {
            continue;
        }
        let base_w = strip.weight.clamp(0.0, 2.0);
        if base_w <= 1e-6 || !mask_matches(target, &strip.mask) {
            continue;
        }
        let Some(clip) = clips.iter().find(|c| c.name == strip.clip) else {
            continue;
        };
        let Some(track) = find_clip_track(clip, target, prop) else {
            continue;
        };

        let elapsed = (t - strip.start).clamp(0.0, strip_dur);
        let remaining = (strip.end - t).clamp(0.0, strip_dur);
        let env_in = if strip.fade_in > 1e-5 {
            smoothstep01(elapsed / strip.fade_in)
        } else {
            1.0
        };
        let env_out = if strip.fade_out > 1e-5 {
            smoothstep01(remaining / strip.fade_out)
        } else {
            1.0
        };
        let w = base_w * env_in * env_out;
        if w <= 1e-6 {
            continue;
        }

        let time_scale = strip.scale.max(0.01);
        let scaled_t = elapsed * time_scale;
        let clip_dur = clip.duration.max(1e-4);
        let raw_local_t = if scaled_t <= clip_dur {
            scaled_t
        } else if clip.is_looping_clip() {
            scaled_t % clip_dur
        } else {
            clip_dur
        };
        let sample_t = clip.remap_time(raw_local_t);

        if is_rot {
            let q_strip = track.sample_quat(sample_t);
            if strip.additive {
                let q_delta = scale_quat_weight(q_strip, w);
                acc_quat = quat_norm(quat_mul(acc_quat, q_delta));
            } else {
                acc_quat = quat_slerp(acc_quat, q_strip, w.clamp(0.0, 1.0));
            }
        } else {
            let v_strip = track.sample(sample_t);
            if is_scale {
                if strip.additive {
                    for a in 0..3 {
                        acc_val[a] *= 1.0 + (v_strip[a] - 1.0) * w;
                    }
                } else {
                    let ow = w.clamp(0.0, 1.0);
                    for a in 0..3 {
                        acc_val[a] = lerp_f32(acc_val[a], v_strip[a], ow);
                    }
                }
            } else if strip.additive {
                for a in 0..3 {
                    acc_val[a] += v_strip[a] * w;
                }
            } else {
                let ow = w.clamp(0.0, 1.0);
                for a in 0..3 {
                    acc_val[a] = lerp_f32(acc_val[a], v_strip[a], ow);
                }
            }
        }
        touched = true;
    }

    if !touched {
        None
    } else if is_rot {
        Some(quat_to_euler_deg(acc_quat))
    } else {
        Some(acc_val)
    }
}
