// Clean-room Text-to-ARKit15 Lip-Sync & Auto-Blink Keyframe Generator (0 external deps)
// Maps English/Spanish dialogue text into smooth co-articulated ARKit15 mouth + blink + brow keyframes.

use super::AnimClip;

#[derive(Clone, Copy, Default)]
struct VisemeWeights {
    jaw_open: f32,
    mouth_o: f32,
    mouth_u: f32,
    pucker: f32,
    smile: f32,
    frown: f32,
}

fn char_viseme(ch: char) -> Option<VisemeWeights> {
    match ch {
        'a' | 'á' | 'à' | 'ä' => Some(VisemeWeights { jaw_open: 0.88, smile: 0.22, ..Default::default() }),
        'e' | 'é' | 'è' | 'ë' => Some(VisemeWeights { jaw_open: 0.45, smile: 0.62, ..Default::default() }),
        'i' | 'í' | 'ì' | 'ï' | 'y' => Some(VisemeWeights { jaw_open: 0.22, smile: 0.78, ..Default::default() }),
        'o' | 'ó' | 'ò' | 'ö' => Some(VisemeWeights { jaw_open: 0.56, mouth_o: 0.92, pucker: 0.28, ..Default::default() }),
        'u' | 'ú' | 'ù' | 'ü' | 'w' => Some(VisemeWeights { jaw_open: 0.24, mouth_u: 0.90, pucker: 0.72, ..Default::default() }),
        'm' | 'b' | 'p' => Some(VisemeWeights { jaw_open: 0.0, pucker: 0.32, frown: 0.12, ..Default::default() }),
        'f' | 'v' => Some(VisemeWeights { jaw_open: 0.12, pucker: 0.20, smile: 0.15, ..Default::default() }),
        's' | 'z' | 'c' | 'x' => Some(VisemeWeights { jaw_open: 0.16, smile: 0.45, ..Default::default() }),
        'l' | 't' | 'd' | 'n' | 'ñ' | 'r' => Some(VisemeWeights { jaw_open: 0.30, smile: 0.18, ..Default::default() }),
        'k' | 'g' | 'q' | 'h' | 'j' => Some(VisemeWeights { jaw_open: 0.42, ..Default::default() }),
        _ => None,
    }
}

/// Generate ARKit15 lip-sync, natural blink, and brow-accent keyframes directly into `clip`.
/// Returns number of viseme beats generated.
pub fn generate_lipsync_keys(
    clip: &mut AnimClip,
    obj_id: &str,
    text: &str,
    t0: f32,
    duration: f32,
    amp: f32,
    auto_blink: bool,
    brow_accent: f32,
) -> usize {
    let dur = duration.max(0.2);
    let amp = amp.clamp(0.1, 1.5);
    let chars: Vec<char> = text.to_lowercase().chars().collect();
    if chars.is_empty() {
        return 0;
    }

    // Build weighted timeline tokens (spaces/punctuation insert pauses)
    let mut beats: Vec<(f32, VisemeWeights, bool)> = Vec::new();
    let mut total_units = 0.0f32;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        let emph = matches!(next, Some('!') | Some('?'));
        if ch.is_whitespace() {
            beats.push((0.55, VisemeWeights::default(), false));
            total_units += 0.55;
        } else if matches!(ch, ',' | ';' | ':') {
            beats.push((1.1, VisemeWeights::default(), false));
            total_units += 1.1;
        } else if matches!(ch, '.' | '!' | '?') {
            beats.push((1.6, VisemeWeights::default(), false));
            total_units += 1.6;
        } else if let Some(v) = char_viseme(ch) {
            let is_vowel = matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'á' | 'é' | 'í' | 'ó' | 'ú');
            let w_dur = if is_vowel { 1.35 } else { 0.65 };
            beats.push((w_dur, v, emph));
            total_units += w_dur;
        }
        i += 1;
    }
    if total_units <= 1e-4 {
        return 0;
    }

    let morph_names = [
        "morph:jaw_open",
        "morph:mouth_o",
        "morph:mouth_u",
        "morph:pucker",
        "morph:smile",
        "morph:frown",
    ];
    // Anchor closed mouth at start & end
    for &prop in &morph_names {
        clip.set_key(obj_id, prop, t0, [0.0, 0.0, 0.0], "smooth");
        clip.set_key(obj_id, prop, t0 + dur, [0.0, 0.0, 0.0], "smooth");
    }

    let mut acc = 0.0f32;
    let mut count = 0usize;
    for (unit_w, vis, emph) in &beats {
        let mid_t = t0 + ((acc + unit_w * 0.5) / total_units) * dur;
        acc += unit_w;
        let vals = [
            (vis.jaw_open * amp).clamp(0.0, 1.0),
            (vis.mouth_o * amp).clamp(0.0, 1.0),
            (vis.mouth_u * amp).clamp(0.0, 1.0),
            (vis.pucker * amp).clamp(0.0, 1.0),
            (vis.smile * amp).clamp(0.0, 1.0),
            (vis.frown * amp).clamp(0.0, 1.0),
        ];
        for (pi, &prop) in morph_names.iter().enumerate() {
            clip.set_key(obj_id, prop, mid_t, [vals[pi], 0.0, 0.0], "smooth");
        }
        if (*emph || vals[0] > 0.72) && brow_accent > 0.01 {
            let b_val = (brow_accent * if *emph { 1.3 } else { 0.75 }).clamp(0.0, 1.0);
            clip.set_key(obj_id, "morph:brow_up", (mid_t - 0.12).max(t0), [0.0, 0.0, 0.0], "smooth");
            clip.set_key(obj_id, "morph:brow_up", mid_t, [b_val, 0.0, 0.0], "smooth");
            clip.set_key(obj_id, "morph:brow_up", (mid_t + 0.18).min(t0 + dur), [0.0, 0.0, 0.0], "smooth");
        }
        count += 1;
    }

    if auto_blink {
        let mut bt = t0 + 0.65;
        let mut idx = 0usize;
        while bt + 0.18 < t0 + dur {
            for prop in ["morph:blink_l", "morph:blink_r"] {
                clip.set_key(obj_id, prop, (bt - 0.06).max(t0), [0.0, 0.0, 0.0], "smooth");
                clip.set_key(obj_id, prop, bt, [0.95, 0.0, 0.0], "smooth");
                clip.set_key(obj_id, prop, (bt + 0.10).min(t0 + dur), [0.0, 0.0, 0.0], "smooth");
            }
            idx += 1;
            bt += if idx % 2 == 0 { 2.15 } else { 1.65 };
        }
    }

    clip.duration = clip.duration.max(t0 + dur);
    count
}
