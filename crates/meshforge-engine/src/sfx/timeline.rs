use serde::Serialize;
use std::collections::BTreeMap;

use super::audit::{audit_sfx_buffer, autofix_sfx_buffer, SfxAuditReport};
use super::dsp::render_sfx_spec;
use super::dsl::parse_sfx_dsl;
use super::presets::get_sfx_preset_dsl;
use super::AudioBuffer;
use crate::anim::HitstopDef;
use crate::scene::SceneEngine;

#[derive(Clone, Debug, Serialize)]
pub struct SfxTimelineCue {
    pub time_s: f32,
    pub sound: String,
    pub source: String,
    pub gain: f32,
    pub pan: f32,
    pub pitch: f32,
    pub duration_s: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct SfxTimelineManifest {
    pub clip: String,
    pub duration_s: f32,
    pub sample_rate: u32,
    pub cues: Vec<SfxTimelineCue>,
    pub unique_sounds: Vec<String>,
    pub mix_audit: SfxAuditReport,
}

pub struct SfxTimelineResult {
    pub manifest: SfxTimelineManifest,
    pub mix: AudioBuffer,
    pub individual: BTreeMap<String, AudioBuffer>,
}

/// Map clip time through hitstop slowdowns to real playback wall-clock time.
fn map_hitstop_time(t: f32, hitstops: &[HitstopDef]) -> f32 {
    let mut extra = 0.0f32;
    for hs in hitstops {
        if t > hs.time {
            let scale = hs.scale.clamp(0.05, 1.0);
            let slow_add = hs.dur * (1.0 - scale);
            if t >= hs.time + hs.dur {
                extra += slow_add;
            } else {
                let frac = (t - hs.time) / hs.dur.max(1e-4);
                extra += slow_add * frac;
            }
        }
    }
    t + extra
}

fn parse_event_sfx(ev_name: &str, ev_arg: &str) -> Option<(String, f32, f32, f32)> {
    let lower = ev_name.to_ascii_lowercase();
    let (sound, kv_str) = if let Some(rest) = lower.strip_prefix("sfx:") {
        (rest.trim().to_string(), ev_arg)
    } else if lower == "play_sfx" || lower == "sfx" || lower == "sound" {
        let mut parts = ev_arg.split(|c| c == ',' || c == ' ').filter(|s| !s.trim().is_empty());
        let snd = parts.next()?.trim().to_string();
        (snd, ev_arg)
    } else {
        return None;
    };
    if sound.is_empty() {
        return None;
    }
    let mut gain = 1.0f32;
    let mut pan = 0.0f32;
    let mut pitch = 1.0f32;
    for tok in kv_str.split(|c| c == ',' || c == ' ') {
        if let Some((k, v)) = tok.trim().split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "vol" | "gain" => {
                    if let Ok(x) = v.parse::<f32>() {
                        gain = x.clamp(0.0, 4.0);
                    }
                }
                "pan" => {
                    if let Ok(x) = v.parse::<f32>() {
                        pan = x.clamp(-1.0, 1.0);
                    }
                }
                "pitch" => {
                    if let Ok(x) = v.parse::<f32>() {
                        pitch = x.clamp(0.25, 4.0);
                    }
                }
                _ => {}
            }
        }
    }
    Some((sound, gain, pan, pitch))
}

/// Resolve all SFX events in a SceneEngine clip, render each unique sound + synchronized stereo timeline mix.
pub fn render_scene_sfx_timeline(
    engine: &SceneEngine,
    clip_name: Option<&str>,
    sample_rate: u32,
) -> Result<SfxTimelineResult, String> {
    let wanted = clip_name
        .filter(|s| !s.is_empty())
        .unwrap_or(&engine.state.timeline.active_clip);
    let clip = engine
        .state
        .clips
        .get(wanted)
        .or_else(|| engine.state.clips.values().next())
        .ok_or_else(|| "Scene has no animation clip with SFX events".to_string())?;

    let sr = sample_rate.clamp(8000, 96000);
    let base_dur = map_hitstop_time(clip.duration.max(0.2), &clip.hitstops);
    let mut mix = AudioBuffer::new(sr, 2, ((base_dur + 0.5) * sr as f32).ceil() as usize);
    let mut individual: BTreeMap<String, AudioBuffer> = BTreeMap::new();
    let mut cues = Vec::new();

    for (ei, ev) in clip.events.iter().enumerate() {
        let Some((sound, gain, pan, pitch)) = parse_event_sfx(&ev.name, &ev.arg) else {
            continue;
        };
        let (dsl_str, source_label) = if let Some(custom) = engine.state.sfx_defs.get(&sound) {
            (custom.as_str(), "scene_sfx_def".to_string())
        } else if let Some(preset) = get_sfx_preset_dsl(&sound) {
            (preset, "preset".to_string())
        } else {
            // Sensible fallback so unknown cue names still synthesize audible cue rather than failing silently
            (
                get_sfx_preset_dsl("impact").unwrap_or("sfx impact dur=0.3 | layer sine f=180->45 | norm -1"),
                "fallback_impact".to_string(),
            )
        };

        let mut parsed = parse_sfx_dsl(dsl_str)?.spec;
        parsed.sample_rate = sr;
        parsed.pitch_scale *= pitch;
        parsed.seed = parsed.seed.wrapping_add((ei as u64) * 31337);
        let buf = render_sfx_spec(&parsed);

        if !individual.contains_key(&sound) {
            let mut clean_single = buf.clone();
            autofix_sfx_buffer(&mut clean_single);
            individual.insert(sound.clone(), clean_single);
        }

        let t_real = map_hitstop_time(ev.time, &clip.hitstops);
        mix.mix_in(&buf, t_real, gain, pan);
        cues.push(SfxTimelineCue {
            time_s: (t_real * 1000.0).round() / 1000.0,
            sound,
            source: source_label,
            gain,
            pan,
            pitch,
            duration_s: (buf.duration_s() * 1000.0).round() / 1000.0,
        });
    }

    // Master safety limiter on timeline mix so overlapping cues never clip
    let pre_audit = audit_sfx_buffer(&mix);
    if pre_audit.clipping_samples > 0 || pre_audit.peak_dbfs > -0.5 {
        super::dsp::apply_master_fx(&mut mix, &super::MasterFx::Limiter { ceiling_db: -0.5 });
    }
    let mut mix_audit = audit_sfx_buffer(&mix);
    // Timeline mixes intentionally begin silent until the first scheduled cue; don't penalize expected cue lead-in.
    if let Some(first_cue_ms) = cues.iter().map(|c| c.time_s * 1000.0).reduce(f32::min) {
        if mix_audit.lead_silence_ms <= first_cue_ms + 80.0 {
            let before = mix_audit.issues.len();
            mix_audit.issues.retain(|i| !i.starts_with("Excessive leading silence"));
            if mix_audit.issues.len() != before {
                mix_audit.hints.retain(|h| !h.contains("trim -55,5"));
                mix_audit.ok = mix_audit.issues.is_empty();
            }
        }
    }
    let unique_sounds: Vec<String> = individual.keys().cloned().collect();
    let manifest = SfxTimelineManifest {
        clip: clip.name.clone(),
        duration_s: (mix.duration_s() * 1000.0).round() / 1000.0,
        sample_rate: sr,
        cues,
        unique_sounds,
        mix_audit,
    };

    Ok(SfxTimelineResult {
        manifest,
        mix,
        individual,
    })
}
