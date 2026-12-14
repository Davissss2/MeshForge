// Extended Production Game Animation Presets (25+ presets: Combat, Boss, Cafe/Sim, RPG, Movement)
// Combines with core presets in `presets.rs` for 35+ ready-to-export Roblox R6/R15/Skinned-Mesh animations.

use super::AnimClip;

#[allow(dead_code)]
pub const ALL_GAME_ANIM_PRESETS: &[&str] = &[
    "idle", "walk", "stomp", "run", "slash", "attack", "cleave", "combo", "cast", "jump", "dance", "wave",
    "m1_combo", "dash", "block", "parry", "hit", "hit_react", "knockback", "death", "dodge_roll",
    "uppercut", "ground_slam", "boss_slam", "boss_roar", "charge_power", "bow_shoot", "reload",
    "barista_brew", "sit_eat", "carry_box", "celebrate", "chop_tree", "mine_ore", "fish_cast",
    "interact", "open_chest", "crouch_walk", "swim", "climb",
];

type BoneKey<'a> = (&'a str, &'a str, &'a [(f32, [f32; 3], &'a str)]);

fn apply_keys(clip: &mut AnimClip, b: &dyn Fn(&str) -> String, keys: &[BoneKey<'_>]) {
    for &(bone, prop, pts) in keys {
        let tgt = b(bone);
        for &(t, v, ease) in pts {
            clip.set_key(&tgt, prop, t, v, ease);
        }
    }
}

pub(super) fn try_build_extended_preset(preset: &str, b: &dyn Fn(&str) -> String) -> Option<AnimClip> {
    let mut clip = AnimClip::new(preset, 1.0);
    match preset {
        "m1_combo" => {
            clip.duration = 1.65;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, -0.02, 0.0], "cubic_in_out"), (0.28, [0.0, -0.08, 0.14], "cubic_out"), (0.72, [0.0, -0.08, 0.22], "cubic_out"), (1.20, [0.0, -0.12, 0.30], "cubic_out"), (1.65, [0.0, -0.02, 0.0], "cubic_in_out")]),
                ("hips", "rot", &[(0.0, [4.0, -24.0, 0.0], "cubic_in_out"), (0.28, [8.0, 38.0, 0.0], "cubic_out"), (0.72, [10.0, -40.0, 0.0], "cubic_out"), (1.20, [14.0, 46.0, 4.0], "cubic_out"), (1.65, [4.0, -24.0, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [6.0, -16.0, 0.0], "cubic_in_out"), (0.28, [14.0, 46.0, 8.0], "cubic_out"), (0.72, [16.0, -48.0, -8.0], "cubic_out"), (1.20, [22.0, 54.0, 10.0], "cubic_out"), (1.65, [6.0, -16.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-32.0, 8.0, 18.0], "cubic_in_out"), (0.14, [-120.0, -30.0, 44.0], "cubic_in"), (0.28, [44.0, 68.0, -36.0], "cubic_out"), (0.72, [-38.0, -48.0, 46.0], "cubic_out"), (1.20, [56.0, 74.0, -44.0], "cubic_out"), (1.65, [-32.0, 8.0, 18.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-26.0, -8.0, -18.0], "cubic_in_out"), (0.28, [34.0, -22.0, -36.0], "cubic_out"), (0.72, [46.0, 60.0, 32.0], "cubic_out"), (1.20, [48.0, -34.0, -48.0], "cubic_out"), (1.65, [-26.0, -8.0, -18.0], "cubic_in_out")]),
                ("thigh_l", "rot", &[(0.0, [-14.0, 0.0, -4.0], "cubic_in_out"), (0.28, [-28.0, 0.0, -6.0], "cubic_out"), (0.72, [18.0, 0.0, -4.0], "cubic_out"), (1.20, [-34.0, 0.0, -8.0], "cubic_out"), (1.65, [-14.0, 0.0, -4.0], "cubic_in_out")]),
                ("thigh_r", "rot", &[(0.0, [14.0, 0.0, 4.0], "cubic_in_out"), (0.28, [22.0, 0.0, 6.0], "cubic_out"), (0.72, [-26.0, 0.0, 4.0], "cubic_out"), (1.20, [26.0, 0.0, 6.0], "cubic_out"), (1.65, [14.0, 0.0, 4.0], "cubic_in_out")]),
                ("head", "rot", &[(0.0, [-4.0, 18.0, 0.0], "cubic_in_out"), (0.28, [-6.0, -28.0, 0.0], "cubic_out"), (0.72, [-6.0, 30.0, 0.0], "cubic_out"), (1.20, [6.0, -34.0, 0.0], "cubic_out"), (1.65, [-4.0, 18.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.26, "hitbox_on", "m1_1");
            clip.add_event(0.70, "hitbox_on", "m1_2");
            clip.add_event(1.18, "hitbox_on", "m1_3_finisher");
            clip.add_hitstop(1.19, 0.06, 0.02);
        }
        "dash" => {
            clip.duration = 0.55;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.14, [0.0, -0.18, 0.35], "cubic_out"), (0.36, [0.0, -0.12, 0.42], "cubic_out"), (0.55, [0.0, 0.0, 0.0], "back")]),
                ("hips", "rot", &[(0.0, [6.0, 0.0, 0.0], "cubic_in"), (0.16, [34.0, 0.0, 0.0], "cubic_out"), (0.55, [4.0, 0.0, 0.0], "back")]),
                ("chest", "rot", &[(0.0, [8.0, 0.0, 0.0], "cubic_in"), (0.16, [28.0, 0.0, 0.0], "cubic_out"), (0.55, [4.0, 0.0, 0.0], "back")]),
                ("upper_arm_l", "rot", &[(0.0, [0.0, 0.0, -14.0], "cubic_in"), (0.16, [68.0, 0.0, -24.0], "cubic_out"), (0.55, [0.0, 0.0, -14.0], "back")]),
                ("upper_arm_r", "rot", &[(0.0, [0.0, 0.0, 14.0], "cubic_in"), (0.16, [68.0, 0.0, 24.0], "cubic_out"), (0.55, [0.0, 0.0, 14.0], "back")]),
                ("thigh_l", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.16, [-58.0, 0.0, 0.0], "cubic_out"), (0.55, [0.0, 0.0, 0.0], "back")]),
                ("thigh_r", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.16, [48.0, 0.0, 0.0], "cubic_out"), (0.55, [0.0, 0.0, 0.0], "back")]),
            ]);
            clip.add_event(0.06, "spawn_vfx", "dash_burst");
        }
        "block" | "parry" => {
            let is_parry = preset == "parry";
            let dur = if is_parry { 0.65 } else { 1.10 };
            clip.duration = dur;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_out"), (0.16, [0.0, -0.14, -0.08], "constant"), (dur, [0.0, -0.04, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_out"), (0.16, [10.0, -26.0, 0.0], "constant"), (dur, [4.0, -16.0, 0.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-14.0, 0.0, -12.0], "cubic_out"), (0.16, [-98.0, 44.0, 18.0], "constant"), (dur, [-82.0, 34.0, 12.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-14.0, 0.0, 12.0], "cubic_out"), (0.16, if is_parry { [-112.0, -48.0, -24.0] } else { [-92.0, -38.0, -16.0] }, "constant"), (dur, [-78.0, -28.0, -12.0], "cubic_in_out")]),
                ("lower_arm_l", "rot", &[(0.0, [-20.0, 0.0, 0.0], "cubic_out"), (0.16, [-86.0, 0.0, 0.0], "constant"), (dur, [-74.0, 0.0, 0.0], "cubic_in_out")]),
                ("lower_arm_r", "rot", &[(0.0, [-20.0, 0.0, 0.0], "cubic_out"), (0.16, [-82.0, 0.0, 0.0], "constant"), (dur, [-70.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.14, if is_parry { "parry_window" } else { "guard_up" }, "active");
        }
        "hit" | "hit_react" | "knockback" => {
            let kb = preset == "knockback";
            let dur = if kb { 0.90 } else { 0.52 };
            clip.duration = dur;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "constant"), (0.12, [0.0, if kb { -0.10 } else { -0.05 }, if kb { -0.55 } else { -0.18 }], "cubic_out"), (dur, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "constant"), (0.14, [if kb { -42.0 } else { -24.0 }, 16.0, -10.0], "cubic_out"), (dur, [0.0, 0.0, 0.0], "back")]),
                ("head", "rot", &[(0.0, [0.0, 0.0, 0.0], "constant"), (0.14, [-36.0, 22.0, 12.0], "cubic_out"), (dur, [0.0, 0.0, 0.0], "back")]),
                ("upper_arm_l", "rot", &[(0.0, [-10.0, 0.0, -14.0], "constant"), (0.14, [-54.0, -28.0, -52.0], "cubic_out"), (dur, [-10.0, 0.0, -14.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-10.0, 0.0, 14.0], "constant"), (0.14, [-48.0, 28.0, 52.0], "cubic_out"), (dur, [-10.0, 0.0, 14.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.04, "play_sfx", "hit_thud");
        }
        "death" => {
            clip.duration = 1.25;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.45, [0.0, -0.35, -0.18], "cubic_in"), (0.90, [0.0, -0.82, -0.36], "bounce"), (1.25, [0.0, -0.84, -0.38], "linear")]),
                ("hips", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.50, [-42.0, 8.0, 12.0], "cubic_in"), (0.90, [-86.0, 14.0, 16.0], "bounce"), (1.25, [-88.0, 14.0, 16.0], "linear")]),
                ("upper_arm_l", "rot", &[(0.0, [0.0, 0.0, -14.0], "cubic_in"), (0.90, [-26.0, 0.0, -68.0], "bounce")]),
                ("upper_arm_r", "rot", &[(0.0, [0.0, 0.0, 14.0], "cubic_in"), (0.90, [-18.0, 0.0, 74.0], "bounce")]),
                ("head", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.90, [24.0, -28.0, 18.0], "bounce")]),
            ]);
            clip.add_event(0.88, "play_sfx", "body_fall");
        }
        "dodge_roll" => {
            clip.duration = 0.72;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.20, [0.0, -0.36, 0.25], "linear"), (0.52, [0.0, -0.28, 0.55], "cubic_out"), (0.72, [0.0, 0.0, 0.65], "back")]),
                ("hips", "rot", &[(0.0, [10.0, 0.0, 0.0], "cubic_in"), (0.24, [150.0, 0.0, 0.0], "linear"), (0.52, [310.0, 0.0, 0.0], "cubic_out"), (0.72, [360.0, 0.0, 0.0], "back")]),
                ("thigh_l", "rot", &[(0.0, [-10.0, 0.0, 0.0], "cubic_in"), (0.30, [-95.0, 0.0, 0.0], "linear"), (0.72, [0.0, 0.0, 0.0], "cubic_out")]),
                ("thigh_r", "rot", &[(0.0, [-10.0, 0.0, 0.0], "cubic_in"), (0.30, [-95.0, 0.0, 0.0], "linear"), (0.72, [0.0, 0.0, 0.0], "cubic_out")]),
            ]);
        }
        "uppercut" => {
            clip.duration = 0.95;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.26, [0.0, -0.24, -0.06], "cubic_in"), (0.48, [0.0, 0.22, 0.16], "constant"), (0.95, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [4.0, -24.0, 0.0], "cubic_in"), (0.26, [24.0, -48.0, -10.0], "cubic_in"), (0.48, [-22.0, 42.0, 12.0], "constant"), (0.95, [4.0, -24.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-20.0, 0.0, 18.0], "cubic_in"), (0.26, [44.0, -20.0, 22.0], "cubic_in"), (0.48, [-162.0, 16.0, 12.0], "constant"), (0.95, [-20.0, 0.0, 18.0], "cubic_in_out")]),
                ("lower_arm_r", "rot", &[(0.0, [-40.0, 0.0, 0.0], "cubic_in"), (0.26, [-96.0, 0.0, 0.0], "cubic_in"), (0.48, [-26.0, 0.0, 0.0], "constant"), (0.95, [-40.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.46, "hitbox_on", "uppercut_launch");
            clip.add_hitstop(0.48, 0.07, 0.02);
        }
        "ground_slam" | "boss_slam" => {
            let boss = preset == "boss_slam";
            let dur = if boss { 1.80 } else { 1.35 };
            clip.duration = dur;
            let peak_t = dur * 0.44;
            let hit_t = dur * 0.62;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (peak_t, [0.0, if boss { 0.85 } else { 0.55 }, 0.10], "cubic_out"), (hit_t, [0.0, -0.32, 0.24], "constant"), (dur, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (peak_t, [-28.0, 0.0, 0.0], "cubic_out"), (hit_t, [48.0, 0.0, 0.0], "constant"), (dur, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-14.0, 0.0, -14.0], "cubic_in"), (peak_t, [-168.0, 0.0, -24.0], "cubic_out"), (hit_t, [-38.0, 22.0, -14.0], "constant"), (dur, [-14.0, 0.0, -14.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-14.0, 0.0, 14.0], "cubic_in"), (peak_t, [-168.0, 0.0, 24.0], "cubic_out"), (hit_t, [-38.0, -22.0, 14.0], "constant"), (dur, [-14.0, 0.0, 14.0], "cubic_in_out")]),
                ("thigh_l", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (hit_t, [-58.0, 0.0, -10.0], "constant"), (dur, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("thigh_r", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (hit_t, [-58.0, 0.0, 10.0], "constant"), (dur, [0.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(hit_t, "spawn_vfx", "ground_slam");
            clip.add_event(hit_t, "cam_shake", if boss { "0.28,0.55" } else { "0.18,0.35" });
            clip.add_hitstop(hit_t, 0.08, 0.02);
        }
        "boss_roar" | "charge_power" => {
            clip.duration = 1.60;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.35, [0.0, -0.16, 0.0], "cubic_in"), (0.65, [0.0, 0.06, 0.0], "elastic"), (1.60, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.35, [22.0, 0.0, 0.0], "cubic_in"), (0.65, [-34.0, 0.0, 0.0], "elastic"), (1.60, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("head", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.35, [18.0, 0.0, 0.0], "cubic_in"), (0.65, [-42.0, 0.0, 0.0], "elastic"), (1.60, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-14.0, 0.0, -16.0], "cubic_in"), (0.35, [-42.0, 36.0, -18.0], "cubic_in"), (0.65, [-64.0, -34.0, -78.0], "elastic"), (1.60, [-14.0, 0.0, -16.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-14.0, 0.0, 16.0], "cubic_in"), (0.35, [-42.0, -36.0, 18.0], "cubic_in"), (0.65, [-64.0, 34.0, 78.0], "elastic"), (1.60, [-14.0, 0.0, 16.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.62, "spawn_vfx", "shockwave");
            clip.add_event(0.62, "cam_shake", "0.22,0.45");
        }
        "bow_shoot" => {
            clip.duration = 1.20;
            apply_keys(&mut clip, b, &[
                ("chest", "rot", &[(0.0, [0.0, -48.0, 0.0], "cubic_in_out"), (0.55, [0.0, -64.0, 0.0], "cubic_in"), (0.72, [0.0, -52.0, 0.0], "constant"), (1.20, [0.0, -48.0, 0.0], "cubic_in_out")]),
                ("head", "rot", &[(0.0, [0.0, 48.0, 0.0], "cubic_in_out"), (0.55, [0.0, 64.0, 0.0], "cubic_in"), (1.20, [0.0, 48.0, 0.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-86.0, 48.0, -12.0], "cubic_in_out"), (0.55, [-90.0, 62.0, -8.0], "cubic_in"), (0.72, [-82.0, 56.0, -12.0], "back"), (1.20, [-86.0, 48.0, -12.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-78.0, -24.0, 26.0], "cubic_in_out"), (0.55, [-94.0, -58.0, 46.0], "cubic_in"), (0.72, [-58.0, -82.0, 34.0], "constant"), (1.20, [-78.0, -24.0, 26.0], "cubic_in_out")]),
                ("lower_arm_r", "rot", &[(0.0, [-52.0, 0.0, 0.0], "cubic_in_out"), (0.55, [-108.0, 0.0, 0.0], "cubic_in"), (0.72, [-24.0, 0.0, 0.0], "constant"), (1.20, [-52.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.70, "fire_projectile", "arrow");
        }
        "reload" => {
            clip.duration = 1.35;
            apply_keys(&mut clip, b, &[
                ("upper_arm_r", "rot", &[(0.0, [-72.0, -16.0, 12.0], "cubic_in_out"), (0.45, [-58.0, -28.0, 24.0], "cubic_in_out"), (1.35, [-72.0, -16.0, 12.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-68.0, 24.0, -12.0], "cubic_in_out"), (0.38, [-14.0, 12.0, -24.0], "cubic_in"), (0.85, [-66.0, 30.0, -12.0], "back"), (1.35, [-68.0, 24.0, -12.0], "cubic_in_out")]),
                ("lower_arm_l", "rot", &[(0.0, [-58.0, 0.0, 0.0], "cubic_in_out"), (0.38, [-32.0, 0.0, 0.0], "cubic_in"), (0.85, [-64.0, 0.0, 0.0], "back"), (1.35, [-58.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.84, "play_sfx", "mag_click");
        }
        "barista_brew" => {
            clip.duration = 1.80;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in_out"), (0.45, [0.0, -0.03, 0.02], "cubic_in_out"), (1.25, [0.0, -0.02, 0.02], "cubic_in_out"), (1.80, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("chest", "rot", &[(0.0, [6.0, 0.0, 0.0], "cubic_in_out"), (0.45, [12.0, -10.0, 0.0], "cubic_in_out"), (1.15, [10.0, 10.0, 0.0], "cubic_in_out"), (1.80, [6.0, 0.0, 0.0], "cubic_in_out")]),
                ("head", "rot", &[(0.0, [14.0, 0.0, 0.0], "cubic_in_out"), (0.90, [18.0, -8.0, 4.0], "cubic_in_out"), (1.80, [14.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-54.0, -12.0, 12.0], "cubic_in_out"), (0.40, [-84.0, -18.0, 18.0], "cubic_out"), (0.75, [-62.0, -10.0, 26.0], "cubic_in_out"), (1.25, [-78.0, -16.0, 8.0], "cubic_in_out"), (1.80, [-54.0, -12.0, 12.0], "cubic_in_out")]),
                ("lower_arm_r", "rot", &[(0.0, [-44.0, 0.0, 0.0], "cubic_in_out"), (0.40, [-26.0, 0.0, -24.0], "cubic_out"), (0.95, [-58.0, 0.0, 20.0], "cubic_in_out"), (1.80, [-44.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-48.0, 14.0, -12.0], "cubic_in_out"), (0.90, [-66.0, 22.0, -14.0], "cubic_in_out"), (1.80, [-48.0, 14.0, -12.0], "cubic_in_out")]),
                ("lower_arm_l", "rot", &[(0.0, [-52.0, 0.0, 0.0], "cubic_in_out"), (0.90, [-68.0, 0.0, 0.0], "cubic_in_out"), (1.80, [-52.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.42, "play_sfx", "espresso_steam");
            clip.add_event(1.20, "spawn_vfx", "coffee_steam");
        }
        "sit_eat" => {
            clip.duration = 2.00;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, -0.44, 0.0], "cubic_in_out"), (2.0, [0.0, -0.44, 0.0], "cubic_in_out")]),
                ("thigh_l", "rot", &[(0.0, [-86.0, 0.0, -6.0], "cubic_in_out"), (2.0, [-86.0, 0.0, -6.0], "cubic_in_out")]),
                ("shin_l", "rot", &[(0.0, [84.0, 0.0, 0.0], "cubic_in_out"), (2.0, [84.0, 0.0, 0.0], "cubic_in_out")]),
                ("thigh_r", "rot", &[(0.0, [-86.0, 0.0, 6.0], "cubic_in_out"), (2.0, [-86.0, 0.0, 6.0], "cubic_in_out")]),
                ("shin_r", "rot", &[(0.0, [84.0, 0.0, 0.0], "cubic_in_out"), (2.0, [84.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-42.0, -14.0, 12.0], "cubic_in_out"), (0.65, [-88.0, -28.0, 8.0], "cubic_out"), (1.10, [-84.0, -26.0, 8.0], "cubic_in_out"), (2.0, [-42.0, -14.0, 12.0], "cubic_in_out")]),
                ("lower_arm_r", "rot", &[(0.0, [-48.0, 0.0, 0.0], "cubic_in_out"), (0.65, [-112.0, 0.0, 0.0], "cubic_out"), (2.0, [-48.0, 0.0, 0.0], "cubic_in_out")]),
                ("head", "rot", &[(0.0, [8.0, 0.0, 0.0], "cubic_in_out"), (0.70, [-4.0, 4.0, 0.0], "cubic_in_out"), (1.05, [6.0, -4.0, 0.0], "cubic_in_out"), (2.0, [8.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.70, "play_sfx", "sip_bite");
        }
        "carry_box" => {
            clip.duration = 1.12;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, -0.04, 0.0], "spline"), (0.28, [0.0, 0.02, 0.0], "spline"), (0.56, [0.0, -0.04, 0.0], "spline"), (0.84, [0.0, 0.02, 0.0], "spline"), (1.12, [0.0, -0.04, 0.0], "spline")]),
                ("chest", "rot", &[(0.0, [-6.0, 0.0, 0.0], "spline"), (0.56, [-8.0, 0.0, 0.0], "spline"), (1.12, [-6.0, 0.0, 0.0], "spline")]),
                ("upper_arm_l", "rot", &[(0.0, [-52.0, 16.0, -10.0], "spline"), (1.12, [-52.0, 16.0, -10.0], "spline")]),
                ("lower_arm_l", "rot", &[(0.0, [-62.0, 0.0, 0.0], "spline"), (1.12, [-62.0, 0.0, 0.0], "spline")]),
                ("upper_arm_r", "rot", &[(0.0, [-52.0, -16.0, 10.0], "spline"), (1.12, [-52.0, -16.0, 10.0], "spline")]),
                ("lower_arm_r", "rot", &[(0.0, [-62.0, 0.0, 0.0], "spline"), (1.12, [-62.0, 0.0, 0.0], "spline")]),
                ("thigh_l", "rot", &[(0.0, [-24.0, 0.0, 0.0], "spline"), (0.56, [22.0, 0.0, 0.0], "spline"), (1.12, [-24.0, 0.0, 0.0], "spline")]),
                ("thigh_r", "rot", &[(0.0, [22.0, 0.0, 0.0], "spline"), (0.56, [-24.0, 0.0, 0.0], "spline"), (1.12, [22.0, 0.0, 0.0], "spline")]),
            ]);
        }
        "celebrate" => {
            clip.duration = 1.40;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.24, [0.0, -0.18, 0.0], "cubic_in"), (0.58, [0.0, 0.48, 0.0], "cubic_out"), (0.96, [0.0, -0.12, 0.0], "cubic_in"), (1.40, [0.0, 0.0, 0.0], "elastic")]),
                ("upper_arm_l", "rot", &[(0.0, [-14.0, 0.0, -16.0], "cubic_in"), (0.56, [-162.0, 0.0, -28.0], "back"), (1.10, [-146.0, 0.0, -22.0], "cubic_in_out"), (1.40, [-14.0, 0.0, -16.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-14.0, 0.0, 16.0], "cubic_in"), (0.56, [-162.0, 0.0, 28.0], "back"), (1.10, [-146.0, 0.0, 22.0], "cubic_in_out"), (1.40, [-14.0, 0.0, 16.0], "cubic_in_out")]),
                ("head", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.58, [-18.0, 0.0, 0.0], "back"), (1.40, [0.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.56, "spawn_vfx", "confetti_burst");
        }
        "chop_tree" | "mine_ore" => {
            let overhead = preset == "mine_ore";
            clip.duration = 1.05;
            apply_keys(&mut clip, b, &[
                ("chest", "rot", &[(0.0, [6.0, -18.0, 0.0], "cubic_in"), (0.36, [if overhead { -24.0 } else { -8.0 }, -44.0, 0.0], "cubic_in"), (0.56, [28.0, 42.0, 0.0], "constant"), (1.05, [6.0, -18.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-42.0, 0.0, 16.0], "cubic_in"), (0.36, [if overhead { -162.0 } else { -118.0 }, -26.0, 32.0], "cubic_in"), (0.56, [34.0, 46.0, -24.0], "constant"), (1.05, [-42.0, 0.0, 16.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-38.0, 18.0, -12.0], "cubic_in"), (0.36, [if overhead { -152.0 } else { -104.0 }, 24.0, -18.0], "cubic_in"), (0.56, [26.0, 36.0, -10.0], "constant"), (1.05, [-38.0, 18.0, -12.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.55, "play_sfx", if overhead { "pickaxe_hit" } else { "axe_chop" });
            clip.add_hitstop(0.56, 0.05, 0.04);
        }
        "fish_cast" => {
            clip.duration = 1.30;
            apply_keys(&mut clip, b, &[
                ("chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in"), (0.42, [-22.0, -24.0, 0.0], "cubic_in"), (0.68, [18.0, 14.0, 0.0], "cubic_out"), (1.30, [4.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-48.0, 0.0, 12.0], "cubic_in"), (0.42, [-158.0, -18.0, 22.0], "cubic_in"), (0.68, [-56.0, 8.0, 10.0], "back"), (1.30, [-48.0, 0.0, 12.0], "cubic_in_out")]),
                ("lower_arm_r", "rot", &[(0.0, [-44.0, 0.0, 0.0], "cubic_in"), (0.42, [-78.0, 0.0, 0.0], "cubic_in"), (0.68, [-14.0, 0.0, 0.0], "back"), (1.30, [-44.0, 0.0, 0.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.66, "spawn_vfx", "water_splash");
        }
        "interact" | "open_chest" => {
            let chest = preset == "open_chest";
            clip.duration = 0.95;
            apply_keys(&mut clip, b, &[
                ("chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "cubic_in_out"), (0.40, [if chest { 28.0 } else { 10.0 }, 0.0, 0.0], "cubic_out"), (0.95, [0.0, 0.0, 0.0], "cubic_in_out")]),
                ("upper_arm_r", "rot", &[(0.0, [-14.0, 0.0, 12.0], "cubic_in_out"), (0.40, [-84.0, -14.0, 10.0], "cubic_out"), (0.66, [-96.0, -10.0, 14.0], "back"), (0.95, [-14.0, 0.0, 12.0], "cubic_in_out")]),
                ("upper_arm_l", "rot", &[(0.0, [-14.0, 0.0, -12.0], "cubic_in_out"), (0.40, if chest { [-84.0, 14.0, -10.0] } else { [-22.0, 0.0, -14.0] }, "cubic_out"), (0.95, [-14.0, 0.0, -12.0], "cubic_in_out")]),
            ]);
            clip.add_event(0.42, "interact_trigger", preset);
        }
        "crouch_walk" => {
            clip.duration = 1.10;
            apply_keys(&mut clip, b, &[
                ("hips", "pos", &[(0.0, [0.0, -0.34, 0.0], "spline"), (0.55, [0.0, -0.30, 0.0], "spline"), (1.10, [0.0, -0.34, 0.0], "spline")]),
                ("chest", "rot", &[(0.0, [24.0, 0.0, 0.0], "spline"), (1.10, [24.0, 0.0, 0.0], "spline")]),
                ("thigh_l", "rot", &[(0.0, [-68.0, 0.0, 0.0], "spline"), (0.55, [-26.0, 0.0, 0.0], "spline"), (1.10, [-68.0, 0.0, 0.0], "spline")]),
                ("shin_l", "rot", &[(0.0, [78.0, 0.0, 0.0], "spline"), (0.55, [52.0, 0.0, 0.0], "spline"), (1.10, [78.0, 0.0, 0.0], "spline")]),
                ("thigh_r", "rot", &[(0.0, [-26.0, 0.0, 0.0], "spline"), (0.55, [-68.0, 0.0, 0.0], "spline"), (1.10, [-26.0, 0.0, 0.0], "spline")]),
                ("shin_r", "rot", &[(0.0, [52.0, 0.0, 0.0], "spline"), (0.55, [78.0, 0.0, 0.0], "spline"), (1.10, [52.0, 0.0, 0.0], "spline")]),
            ]);
        }
        "swim" => {
            clip.duration = 1.20;
            apply_keys(&mut clip, b, &[
                ("hips", "rot", &[(0.0, [74.0, 0.0, 0.0], "spline"), (1.20, [74.0, 0.0, 0.0], "spline")]),
                ("head", "rot", &[(0.0, [-52.0, 0.0, 0.0], "spline"), (1.20, [-52.0, 0.0, 0.0], "spline")]),
                ("upper_arm_l", "rot", &[(0.0, [-152.0, 0.0, -24.0], "spline"), (0.60, [22.0, 0.0, -34.0], "spline"), (1.20, [-152.0, 0.0, -24.0], "spline")]),
                ("upper_arm_r", "rot", &[(0.0, [22.0, 0.0, 34.0], "spline"), (0.60, [-152.0, 0.0, 24.0], "spline"), (1.20, [22.0, 0.0, 34.0], "spline")]),
                ("thigh_l", "rot", &[(0.0, [-22.0, 0.0, 0.0], "spline"), (0.60, [24.0, 0.0, 0.0], "spline"), (1.20, [-22.0, 0.0, 0.0], "spline")]),
                ("thigh_r", "rot", &[(0.0, [24.0, 0.0, 0.0], "spline"), (0.60, [-22.0, 0.0, 0.0], "spline"), (1.20, [24.0, 0.0, 0.0], "spline")]),
            ]);
        }
        "climb" => {
            clip.duration = 1.00;
            apply_keys(&mut clip, b, &[
                ("upper_arm_l", "rot", &[(0.0, [-146.0, 0.0, -14.0], "spline"), (0.50, [-54.0, 0.0, -18.0], "spline"), (1.00, [-146.0, 0.0, -14.0], "spline")]),
                ("upper_arm_r", "rot", &[(0.0, [-54.0, 0.0, 18.0], "spline"), (0.50, [-146.0, 0.0, 14.0], "spline"), (1.00, [-54.0, 0.0, 18.0], "spline")]),
                ("thigh_l", "rot", &[(0.0, [-16.0, 0.0, 0.0], "spline"), (0.50, [-74.0, 0.0, 0.0], "spline"), (1.00, [-16.0, 0.0, 0.0], "spline")]),
                ("thigh_r", "rot", &[(0.0, [-74.0, 0.0, 0.0], "spline"), (0.50, [-16.0, 0.0, 0.0], "spline"), (1.00, [-74.0, 0.0, 0.0], "spline")]),
            ]);
        }
        _ => return None,
    }
    Some(clip)
}
