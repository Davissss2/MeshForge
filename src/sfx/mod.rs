pub mod audit;
pub mod dsp;
pub mod dsl;
pub mod presets;
pub mod timeline;
pub mod wav;

use serde::{Deserialize, Serialize};
use std::path::Path;

pub use audit::{audit_sfx_buffer, autofix_sfx_buffer, render_spectrogram_png};
pub use dsp::render_sfx_spec;
pub use dsl::{parse_sfx_dsl, parse_sfx_dsl_with_base};
#[cfg(test)]
pub use presets::get_sfx_preset_dsl;
pub use presets::list_sfx_presets;
pub use timeline::render_scene_sfx_timeline;
pub use wav::{decode_wav, encode_wav, WavBitDepth};

/// Stereo/mono interleaved floating-point PCM buffer (-1.0..1.0 nominal).
#[derive(Clone, Debug)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn new(sample_rate: u32, channels: u16, frames: usize) -> Self {
        let ch = channels.clamp(1, 2);
        Self {
            sample_rate: sample_rate.clamp(8000, 96000),
            channels: ch,
            samples: vec![0.0; frames * ch as usize],
        }
    }

    pub fn frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }

    pub fn duration_s(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames() as f32 / self.sample_rate as f32
        }
    }

    /// Mix another buffer into `self` starting at `offset_s` with `gain` and stereo `pan` (-1..1).
    pub fn mix_in(&mut self, src: &AudioBuffer, offset_s: f32, gain: f32, pan: f32) {
        if src.samples.is_empty() || src.sample_rate == 0 || self.sample_rate == 0 {
            return;
        }
        let start_frame = (offset_s.max(0.0) * self.sample_rate as f32).round() as usize;
        let ratio = src.sample_rate as f64 / self.sample_rate as f64;
        let dst_frames = ((src.frames() as f64) / ratio).ceil() as usize;
        let needed = start_frame + dst_frames;
        let ch = self.channels as usize;
        if needed > self.frames() {
            self.samples.resize(needed * ch, 0.0);
        }
        let pan_c = pan.clamp(-1.0, 1.0);
        let angle = (pan_c + 1.0) * 0.25 * std::f32::consts::PI;
        let gl = gain * angle.cos() * std::f32::consts::SQRT_2;
        let gr = gain * angle.sin() * std::f32::consts::SQRT_2;

        let src_frames = src.frames();
        for i in 0..dst_frames {
            let sp = i as f64 * ratio;
            let idx = sp.floor() as usize;
            if idx >= src_frames {
                break;
            }
            let frac = (sp - idx as f64) as f32;
            let idx1 = (idx + 1).min(src_frames - 1);
            let (sl, sr) = if src.channels == 1 {
                let v = src.samples[idx] * (1.0 - frac) + src.samples[idx1] * frac;
                (v, v)
            } else {
                let l = src.samples[idx * 2] * (1.0 - frac) + src.samples[idx1 * 2] * frac;
                let r = src.samples[idx * 2 + 1] * (1.0 - frac) + src.samples[idx1 * 2 + 1] * frac;
                (l, r)
            };
            let df = start_frame + i;
            if ch == 1 {
                self.samples[df] += 0.5 * (sl + sr) * gain;
            } else {
                self.samples[df * 2] += sl * gl;
                self.samples[df * 2 + 1] += sr * gr;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OscKind {
    Sine,
    Tri,
    Saw,
    Square,
    Pulse,
    Fm,
    Ring,
    NoiseWhite,
    NoisePink,
    NoiseBrown,
    NoiseCrackle,
    Karplus,
    Modal,
    Grain,
    Ratchet,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FilterKind {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Peak,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FilterStage {
    pub kind: FilterKind,
    pub freq_start: f32,
    pub freq_end: f32,
    pub q: f32,
    pub gain_db: f32,
    pub exp_sweep: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LfoTarget {
    Amp,
    Pitch,
    Filter,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LfoSpec {
    pub rate_hz: f32,
    pub depth: f32,
    pub target: LfoTarget,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdsrSpec {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub exp_decay: bool,
}

impl Default for AdsrSpec {
    fn default() -> Self {
        Self {
            attack: 0.004,
            decay: 0.12,
            sustain: 0.0,
            release: 0.08,
            exp_decay: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SfxLayer {
    pub osc: OscKind,
    pub t0: f32,
    pub dur: Option<f32>,
    pub gain: f32,
    pub pan: f32,
    pub width: f32,
    pub unison: u8,
    pub detune_cents: f32,
    pub reverse: bool,
    pub freq_start: f32,
    pub freq_end: f32,
    #[serde(default)]
    pub freq_curve: Vec<(f32, f32)>,
    pub exp_pitch: bool,
    pub pulse_width: f32,
    pub fm_ratio: f32,
    pub fm_index: f32,
    pub fm_decay: f32,
    pub modal_freqs: Vec<f32>,
    pub modal_decay: f32,
    pub karplus_damp: f32,
    pub crackle_density: f32,
    pub env: AdsrSpec,
    pub filters: Vec<FilterStage>,
    pub lfo: Option<LfoSpec>,
    pub dist: f32,
    pub fold: f32,
    pub bitcrush_bits: f32,
    pub bitcrush_rate: f32,
    #[serde(default)]
    pub duck_from: Option<(usize, f32, f32)>, // (trigger_layer_idx, depth 0..1, release_ms)
    pub seed_offset: u64,
}

impl Default for SfxLayer {
    fn default() -> Self {
        Self {
            osc: OscKind::Sine,
            t0: 0.0,
            dur: None,
            gain: 0.8,
            pan: 0.0,
            width: 0.65,
            unison: 1,
            detune_cents: 12.0,
            reverse: false,
            freq_start: 220.0,
            freq_end: 220.0,
            freq_curve: Vec::new(),
            exp_pitch: true,
            pulse_width: 0.5,
            fm_ratio: 2.0,
            fm_index: 3.0,
            fm_decay: 0.25,
            modal_freqs: Vec::new(),
            modal_decay: 0.22,
            karplus_damp: 0.35,
            crackle_density: 120.0,
            env: AdsrSpec::default(),
            filters: Vec::new(),
            lfo: None,
            dist: 0.0,
            fold: 0.0,
            bitcrush_bits: 0.0,
            bitcrush_rate: 0.0,
            duck_from: None,
            seed_offset: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum MasterFx {
    Filter(FilterStage),
    Dist { drive: f32, mix: f32 },
    Fold { drive: f32, mix: f32 },
    Bitcrush { bits: f32, rate_div: f32 },
    Delay { time_ms: f32, feedback: f32, mix: f32 },
    Chorus { rate_hz: f32, depth_ms: f32, mix: f32 },
    Reverb { room: f32, damp: f32, mix: f32 },
    Comp { thresh_db: f32, ratio: f32, attack_ms: f32, release_ms: f32, makeup_db: f32 },
    Limiter { ceiling_db: f32 },
    Normalize { target_db: f32 },
    DcBlock,
    Trim { thresh_db: f32, pad_ms: f32 },
    Fade { in_ms: f32, out_ms: f32 },
    LoopSeam { xfade_s: f32 },
    Spectral { lo_hz: f32, hi_hz: f32, tilt_db: f32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SfxSpec {
    pub name: String,
    pub duration_s: f32,
    pub sample_rate: u32,
    pub channels: u16,
    pub seed: u64,
    pub pitch_scale: f32,
    pub layers: Vec<SfxLayer>,
    pub master_fx: Vec<MasterFx>,
}

impl Default for SfxSpec {
    fn default() -> Self {
        Self {
            name: "sfx".into(),
            duration_s: 0.5,
            sample_rate: 48000,
            channels: 2,
            seed: 42,
            pitch_scale: 1.0,
            layers: Vec::new(),
            master_fx: Vec::new(),
        }
    }
}

/// High-level entry: compile DSL (or preset name) with optional base dir & vars and render to AudioBuffer.
#[allow(dead_code)]
pub fn render_sfx_dsl_with_base(
    src: &str,
    base_dir: Option<&Path>,
    vars: &[(String, String)],
    seed_override: Option<u64>,
) -> Result<(SfxSpec, AudioBuffer), String> {
    let parsed = parse_sfx_dsl_with_base(src, base_dir, vars)?;
    let mut spec = parsed.spec;
    if let Some(s) = seed_override {
        spec.seed = s;
    }
    let buf = render_sfx_spec(&spec);
    Ok((spec, buf))
}

#[allow(dead_code)]
pub fn render_sfx_dsl(src: &str) -> Result<(SfxSpec, AudioBuffer), String> {
    render_sfx_dsl_with_base(src, None, &[], None)
}

/// Render N deterministic variations (micro pitch, cutoff & timing jitter) for non-repetitive game audio.
pub fn render_sfx_variations(
    base_spec: &SfxSpec,
    count: usize,
    jitter: f32,
) -> Vec<(SfxSpec, AudioBuffer)> {
    let n = count.clamp(1, 32);
    let j = jitter.clamp(0.0, 0.35);
    let mut out = Vec::with_capacity(n);
    for idx in 0..n {
        let mut sp = base_spec.clone();
        sp.seed = base_spec.seed.wrapping_add((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if idx > 0 && j > 0.0 {
            let mut rng = dsp::Rng::new(sp.seed ^ 0xA5A5_5A5A);
            let pitch_jit = 1.0 + rng.signed() * j;
            sp.pitch_scale *= pitch_jit;
            for l in &mut sp.layers {
                let fj = 1.0 + rng.signed() * (j * 0.8);
                for flt in &mut l.filters {
                    flt.freq_start = (flt.freq_start * fj).clamp(20.0, 20000.0);
                    flt.freq_end = (flt.freq_end * fj).clamp(20.0, 20000.0);
                }
                if l.t0 > 0.005 {
                    l.t0 = (l.t0 + rng.signed() * (j * 0.03)).max(0.0);
                }
            }
        }
        let buf = render_sfx_spec(&sp);
        out.push((sp, buf));
    }
    out
}

pub const SFX_COMPACT_SPEC: &str = r#"# MeshForge Procedural SFX Micro-DSL (~280 tok, 0-dep Pure Rust DSP)
Commands separated by `|` or newline. Supports `include "file.sfx"` (`include?`), `param k = v` / `let? k = v` (overridable via `--var k=v` / `$k`), and `# comments`.
Header: `sfx <name|preset> [dur=0.5..60] [sr=48000] [ch=1|2] [seed=42] [pitch=1.0] [loop=1|xfade_s]` (bare preset name e.g. `ocean_waves dur=16` or `slash dur=0.55 pitch=0.9` loads Layer-2 recipe + applies overrides!).
Layer (stack unlimited): `layer <osc> [t0=0] [dur=..] [gain=0.8] [pan=-1..1] [width=0..1] [unison=1..7] [detune=12] [rev=0|1] [f=220 | f=440->55 | f=80->620@0.6->45] [curve=exp|lin] [pw=0.5] [fm=ratio,index[,decay]] [freqs=1400,2310,3890] [decay=0.22] [damp=0.35] [density=120] [duck=layerIdx[,depth,rel_ms]] [env=a,d,s,r] [lp=c0[->c1][,q]] [hp=..] [bp=..] [notch=..] [peak=freq,q,db] [lfo=hz,depth,amp|pitch|filter] [dist=0..20] [fold=0..10] [crush=bits[,rate_div]]`
Oscillators (Layer 1): `sine` | `tri` | `saw` | `sq` | `pulse` | `fm` | `ring` | `noise:white` | `noise:pink` | `noise:brown` | `noise:crackle` | `karplus` (plucked string/metal) | `modal` (inharmonic metal/glass/stone resonators!) | `grain` (stereo granular cloud) | `ratchet` (periodic/modulated mechanical click-train for reels/gears/clockwork!).
Master FX: `fx lp|hp|bp|notch|peak ...` | `fx spectral lo_hz,hi_hz[,tilt_db]` (zero-dep FFT linear-phase filter!) | `fx loop [xfade_s]` (guaranteed seamless loop crossfade, seam < 0.001!) | `fx dist drive[,mix]` | `fx fold drive[,mix]` | `fx crush bits[,rate_div]` | `fx delay ms,fb,mix` | `fx chorus rate_hz,depth_ms,mix` | `fx reverb room,damp,mix` | `fx comp thresh_db,ratio[,atk_ms,rel_ms,makeup_db]` | `limiter [-0.5]` | `norm [-1.0]` | `dc` | `trim [-55,10]` | `fade in_ms,out_ms`.
Layer-2 Presets: `whoosh`, `sword_whoosh`, `slash`, `impact`, `hit_thud`, `explosion`, `heavy_slam`, `body_fall`, `parry_clang`, `laser`, `plasma_shot`, `mag_click`, `pickaxe_hit`, `axe_chop`, `jump_launch`, `land_impact`, `wing_beat`, `magic_charge`, `lightning`, `fireball_cast`, `ice_shatter`, `portal_hum`, `black_flash`, `powerup`, `heal_chime`, `ui_click`, `ui_hover`, `ui_confirm`, `ui_error`, `coin`, `loot_drop`, `footstep`, `espresso_steam`, `sip_bite`, `retro_jump`, `retro_hit`, `ocean_waves`, `coastal_breeze`, `rain`, `forest_wind`, `bird_call` (`seagull_call`), `mechanical_ratchet` (`reel_drag`).
CLI: `meshforge sfx <dsl|file.sfx|preset> -o out.wav [--var k=v] [--variations 4] [--bit 16|24] [--autofix] [--audit --strict] [--spectrogram spec.png]` | `meshforge sfx-audit file.wav [--autofix -o fixed.wav]` | `meshforge sfx-sync -i scene.mforge -o audio_dir/ [--spectrogram mix.png]`."#;
