use std::f32::consts::{PI, TAU};

use super::{
    AdsrSpec, AudioBuffer, FilterKind, LfoTarget, MasterFx, OscKind, SfxLayer, SfxSpec,
};

/// Fast deterministic xorshift64* PRNG for reproducible noise & variations.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    pub fn unit(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    #[inline]
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// Paul Kellet 7-pole pink noise filter state.
#[derive(Default, Clone)]
struct PinkState {
    b: [f32; 7],
}

impl PinkState {
    #[inline]
    fn next(&mut self, white: f32) -> f32 {
        self.b[0] = 0.99886 * self.b[0] + white * 0.0555179;
        self.b[1] = 0.99332 * self.b[1] + white * 0.0750759;
        self.b[2] = 0.96900 * self.b[2] + white * 0.1538520;
        self.b[3] = 0.86650 * self.b[3] + white * 0.3104856;
        self.b[4] = 0.55000 * self.b[4] + white * 0.5329522;
        self.b[5] = -0.7616 * self.b[5] - white * 0.0168980;
        let out = self.b[0] + self.b[1] + self.b[2] + self.b[3] + self.b[4] + self.b[5] + self.b[6] + white * 0.5362;
        self.b[6] = white * 0.115926;
        out * 0.14
    }
}

/// Cytomic / Andrew Simper Linear Trapezoidal Zero-Delay Feedback SVF.
/// Unconditionally stable under fast audio-rate cutoff sweeps with ZERO zipper noise!
#[derive(Clone, Default)]
struct ZdfSvf {
    ic1eq: f32,
    ic2eq: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

impl ZdfSvf {
    #[inline]
    fn set_params(&mut self, kind: FilterKind, sr: f32, freq: f32, q: f32, gain_db: f32) {
        let f = freq.clamp(18.0, (sr * 0.45).max(120.0));
        let qv = q.clamp(0.35, 18.0);
        let g = (PI * f / sr).tan();
        match kind {
            FilterKind::Peak => {
                let a = 10.0f32.powf(gain_db / 40.0).clamp(0.1, 10.0);
                let k = 1.0 / (qv * a);
                self.a1 = 1.0 / (1.0 + g * (g + k));
                self.a2 = g * self.a1;
                self.a3 = g * self.a2;
                self.m0 = 1.0;
                self.m1 = k * (a * a - 1.0);
                self.m2 = 0.0;
            }
            _ => {
                let k = 1.0 / qv;
                self.a1 = 1.0 / (1.0 + g * (g + k));
                self.a2 = g * self.a1;
                self.a3 = g * self.a2;
                match kind {
                    FilterKind::LowPass => {
                        self.m0 = 0.0;
                        self.m1 = 0.0;
                        self.m2 = 1.0;
                    }
                    FilterKind::HighPass => {
                        self.m0 = 1.0;
                        self.m1 = -k;
                        self.m2 = -1.0;
                    }
                    FilterKind::BandPass => {
                        self.m0 = 0.0;
                        self.m1 = k;
                        self.m2 = 0.0;
                    }
                    FilterKind::Notch => {
                        self.m0 = 1.0;
                        self.m1 = -k;
                        self.m2 = 0.0;
                    }
                    FilterKind::Peak => {}
                }
            }
        }
    }

    #[inline]
    fn tick(&mut self, v0: f32) -> f32 {
        let v3 = v0 - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let y = self.m0 * v0 + self.m1 * v1 + self.m2 * v2;
        if y.is_finite() { y } else { 0.0 }
    }
}

/// PolyBLEP residual for clean band-limited anti-aliased saw/square/pulse oscillators.
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 1e-6 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline]
fn eval_sweep(start: f32, end: f32, u: f32, exp: bool) -> f32 {
    let t = u.clamp(0.0, 1.0);
    if (start - end).abs() < 1e-4 {
        return start;
    }
    if exp && start > 0.1 && end > 0.1 {
        start * (end / start).powf(t)
    } else {
        start + (end - start) * t
    }
}

#[inline]
fn eval_adsr(env: &AdsrSpec, t: f32, dur: f32) -> f32 {
    let a = env.attack.max(0.0005);
    let d = env.decay.max(0.001);
    let s = env.sustain.clamp(0.0, 1.0);
    let r = env.release.max(0.001);
    let rel_start = (dur - r).max(a);

    let level = if t < a {
        // Smooth raised-cosine / curved attack prevents hard knee clicks
        let u = (t / a).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    } else if t < rel_start {
        let td = t - a;
        if env.exp_decay {
            s + (1.0 - s) * (-td * 4.2 / d).exp()
        } else {
            1.0 - (1.0 - s) * (td / d).clamp(0.0, 1.0)
        }
    } else {
        let tr = (t - rel_start).max(0.0);
        let at_rel = if rel_start <= a {
            1.0
        } else {
            let td = rel_start - a;
            if env.exp_decay {
                s + (1.0 - s) * (-td * 4.2 / d).exp()
            } else {
                1.0 - (1.0 - s) * (td / d).clamp(0.0, 1.0)
            }
        };
        if env.exp_decay {
            at_rel * (-tr * 4.8 / r).exp()
        } else {
            at_rel * (1.0 - (tr / r).clamp(0.0, 1.0))
        }
    };
    level.clamp(0.0, 1.0)
}

/// 4x oversampled warm analog saturation (eliminates harsh digital aliasing grit!).
#[inline]
fn apply_warm_drive_channel(samples: &mut [f32], stride: usize, offset: usize, drive: f32, mix: f32, fold_mode: bool) {
    let drv = 1.0 + drive.clamp(0.0, 24.0);
    let norm = 1.0 / drv.tanh().max(0.25);
    let m = mix.clamp(0.0, 1.0);
    let mut prev = 0.0f32;
    let frames = samples.len() / stride;
    for f in 0..frames {
        let idx = f * stride + offset;
        let x = samples[idx];
        // 4x linear-interpolated oversampling + box-average anti-alias downsampling
        let mut acc = 0.0f32;
        for os in 1..=4 {
            let frac = os as f32 * 0.25;
            let xi = prev + (x - prev) * frac;
            let shaped = if fold_mode {
                let s = (xi * drv * 1.15).clamp(-3.5, 3.5);
                (s * 1.25).sin() * 0.85 + (s * 0.6).tanh() * 0.25
            } else {
                // Warm asymmetric soft-tube saturation
                let d = xi * drv;
                let asym = (d + 0.12 * d * d.abs()).tanh();
                asym * norm
            };
            acc += shaped;
        }
        prev = x;
        let wet = acc * 0.25;
        samples[idx] = x * (1.0 - m) + wet * m;
    }
}

/// Render a single layer into true stereo (interleaved L,R Vec<f32>) with PolyBLEP, Unison, ZDF SVF & reverse support.
fn render_layer_stereo(layer: &SfxLayer, sr: u32, master_dur: f32, base_seed: u64, pitch_scale: f32) -> Vec<f32> {
    let dur = layer.dur.unwrap_or_else(|| (master_dur - layer.t0).max(0.02)).clamp(0.005, 68.0);
    let n = ((dur * sr as f32).ceil() as usize).max(1);
    let mut out = vec![0.0f32; n * 2];
    let sr_f = sr as f32;
    let dt = 1.0 / sr_f;
    let seed0 = base_seed ^ layer.seed_offset.wrapping_mul(0x517C_C1B7_2722_0A95) ^ 0x1357_9BDF;
    let mut rng_l = Rng::new(seed0);
    let mut rng_r = Rng::new(seed0 ^ 0xA24B_AED4_963E_E407);

    let f0 = (layer.freq_start * pitch_scale).clamp(16.0, sr_f * 0.44);
    let f1 = (layer.freq_end * pitch_scale).clamp(16.0, sr_f * 0.44);
    let width = layer.width.clamp(0.0, 1.0);

    match layer.osc {
        OscKind::Ratchet => {
            // Periodic / LFO-modulated mechanical impulse click-train (fishing reel drag, gears, clockwork, winch)
            let base_rate = layer.crackle_density.clamp(1.0, 180.0);
            let tooth_tau = layer.modal_decay.clamp(0.002, 0.065);
            let damp = layer.karplus_damp.clamp(0.05, 0.95);
            let mut phase_clicks = 0.0f32;
            let mut active: Vec<(f32, f32, f32, f32, f32)> = Vec::with_capacity(16); // (age, freq, amp, pan_l, pan_r)
            for i in 0..n {
                let t = i as f32 * dt;
                let u = t / dur;
                let mut rate = base_rate;
                let mut amp_lfo = 1.0f32;
                let mut freq = eval_layer_freq(layer, f0, f1, u, pitch_scale);
                if let Some(lfo) = &layer.lfo {
                    let lv = (TAU * lfo.rate_hz * t).sin();
                    match lfo.target {
                        LfoTarget::Pitch => {
                            rate = (rate * (1.0 + lv * lfo.depth.clamp(-0.6, 1.5))).clamp(1.0, 220.0);
                            freq *= 1.0 + lv * lfo.depth.clamp(-0.3, 0.5) * 0.25;
                        }
                        LfoTarget::Amp => amp_lfo = (1.0 - lfo.depth.clamp(0.0, 1.0) * 0.5 * (1.0 - lv)).max(0.0),
                        LfoTarget::Filter => {}
                    }
                }
                phase_clicks += rate * dt;
                if phase_clicks >= 1.0 || i == 0 {
                    phase_clicks -= phase_clicks.floor();
                    let jitter_f = freq * (1.0 + rng_l.signed() * 0.07);
                    let amp = 0.72 + 0.35 * rng_l.unit();
                    let pan = rng_r.signed() * width * 0.32;
                    let ang = (pan + 1.0) * 0.25 * PI;
                    if active.len() < 24 {
                        active.push((0.0, jitter_f, amp, ang.cos() * std::f32::consts::SQRT_2, ang.sin() * std::f32::consts::SQRT_2));
                    }
                }
                let mut sl = 0.0f32;
                let mut sr_s = 0.0f32;
                active.retain_mut(|(age, cf, amp, gl, gr)| {
                    let dec = (-*age / tooth_tau).exp();
                    if dec < 0.002 {
                        return false;
                    }
                    // Crisp pawl strike: short burst + dual metallic harmonic ring
                    let burst = if *age < 0.0012 { (1.0 - *age / 0.0012) * rng_l.signed() * (1.0 - damp * 0.5) } else { 0.0 };
                    let ring = (TAU * *cf * *age).sin() * 0.65
                        + (TAU * (*cf * 2.38).min(sr_f * 0.45) * *age).sin() * 0.35 * (1.0 - damp * 0.6);
                    let sig = (ring + burst) * dec * *amp;
                    sl += sig * *gl;
                    sr_s += sig * *gr;
                    *age += dt;
                    true
                });
                let env = eval_adsr(&layer.env, t, dur) * amp_lfo;
                out[i * 2] = sl * env;
                out[i * 2 + 1] = sr_s * env;
            }
        }
        OscKind::Karplus => {
            // Stereo dual-detuned Karplus-Strong physical string/blade
            for ch in 0..2 {
                let det = if ch == 0 { 1.0 } else { 1.0 + width * 0.0035 };
                let dlen = (sr_f / (f0 * det)).round().clamp(6.0, sr_f * 0.25) as usize;
                let mut ring = vec![0.0f32; dlen];
                let rng = if ch == 0 { &mut rng_l } else { &mut rng_r };
                // Smooth low-passed pluck burst (realistic pick/strike instead of harsh white snap)
                let mut lp_exc = 0.0f32;
                for s in ring.iter_mut() {
                    lp_exc = lp_exc * 0.55 + rng.signed() * 0.45;
                    *s = lp_exc;
                }
                let damp = layer.karplus_damp.clamp(0.02, 0.99);
                let decay_g = (1.0 - damp * 0.035).clamp(0.94, 0.9996);
                let mut idx = 0usize;
                for i in 0..n {
                    let next_idx = (idx + 1) % dlen;
                    let y = ring[idx];
                    let lp = 0.5 * (y + ring[next_idx]) * (1.0 - damp * 0.42) + y * (damp * 0.42);
                    ring[idx] = lp * decay_g;
                    idx = next_idx;
                    let t = i as f32 * dt;
                    out[i * 2 + ch] = y * eval_adsr(&layer.env, t, dur);
                }
            }
        }
        OscKind::Modal => {
            // Stereo micro-detuned inharmonic physical resonator bank with warm filtered strike
            let freqs: Vec<f32> = if layer.modal_freqs.is_empty() {
                vec![f0, f0 * 1.498, f0 * 2.13, f0 * 2.91, f0 * 3.84, f0 * 5.07]
            } else {
                layer
                    .modal_freqs
                    .iter()
                    .map(|&f| (f * pitch_scale).clamp(24.0, sr_f * 0.44))
                    .collect()
            };
            let modes = freqs.len().min(16);
            let base_decay = layer.modal_decay.max(0.02);
            let norm_m = 1.0 / (modes as f32).sqrt().max(1.0);

            for ch in 0..2 {
                let rng = if ch == 0 { &mut rng_l } else { &mut rng_r };
                let mut phases = vec![0.0f32; modes];
                let mut amps = vec![0.0f32; modes];
                let mut decays = vec![0.0f32; modes];
                let mut mfreqs = vec![0.0f32; modes];
                for m in 0..modes {
                    phases[m] = rng.unit() * TAU;
                    // Subtle stereo modal beating (creates realistic shimmering metal/crystal depth!)
                    let spread = 1.0 + rng.signed() * 0.0045 * width;
                    mfreqs[m] = freqs[m] * spread;
                    amps[m] = (1.0 / (1.0 + m as f32 * 0.62)) * (0.82 + 0.36 * rng.unit());
                    let mode_tau = base_decay / (1.0 + m as f32 * 0.55);
                    decays[m] = (-dt / mode_tau.max(0.006)).exp();
                }
                let mut strike_lp = 0.0f32;
                for i in 0..n {
                    let t = i as f32 * dt;
                    let u = t / dur;
                    let pitch_mul = eval_sweep(1.0, (f1 / f0.max(1.0)).clamp(0.25, 4.0), u, layer.exp_pitch);
                    let mut sum = 0.0f32;
                    for m in 0..modes {
                        let mf = (mfreqs[m] * pitch_mul).min(sr_f * 0.45);
                        phases[m] += TAU * mf * dt;
                        if phases[m] > TAU {
                            phases[m] -= TAU;
                        }
                        sum += phases[m].sin() * amps[m];
                        amps[m] *= decays[m];
                    }
                    // Organic band-shaped impact transient (first 7ms)
                    let strike = if t < 0.007 {
                        strike_lp = strike_lp * 0.65 + rng.signed() * 0.35;
                        strike_lp * (1.0 - t / 0.007).powi(2) * 0.35
                    } else {
                        0.0
                    };
                    out[i * 2 + ch] = (sum * norm_m + strike) * eval_adsr(&layer.env, t, dur);
                }
            }
        }
        OscKind::NoiseWhite | OscKind::NoisePink | OscKind::NoiseBrown | OscKind::NoiseCrackle => {
            let mut pink_l = PinkState::default();
            let mut pink_r = PinkState::default();
            let mut brown_l = 0.0f32;
            let mut brown_r = 0.0f32;
            // Smooth multi-grain filtered crackle generators (realistic sparks/fire/debris, zero static buzz!)
            let crackle_p = (layer.crackle_density.clamp(2.0, 2400.0) * dt).clamp(0.0, 0.15);
            let mut cr_env = [0.0f32; 2];
            let mut cr_phase = [0.0f32; 2];
            let mut cr_freq = [2200.0f32; 2];
            let mut cr_tau = [0.004f32; 2];

            for i in 0..n {
                let t = i as f32 * dt;
                let mut amp_lfo = 1.0f32;
                if let Some(lfo) = &layer.lfo {
                    if lfo.target == LfoTarget::Amp {
                        let lv = (TAU * lfo.rate_hz * t).sin();
                        amp_lfo = (1.0 - lfo.depth.clamp(0.0, 1.0) * 0.5 * (1.0 - lv)).max(0.0);
                    }
                }
                let wl = rng_l.signed();
                let wr_raw = rng_r.signed();
                // Blend correlated & decorrelated noise according to stereo width
                let wr = wl * (1.0 - width) + wr_raw * width;

                let (sl, sr_v) = match layer.osc {
                    OscKind::NoiseWhite => (wl * 0.7, wr * 0.7),
                    OscKind::NoisePink => (pink_l.next(wl), pink_r.next(wr)),
                    OscKind::NoiseBrown => {
                        // Leaky integrator brown noise (ZERO flat-top clipping, rich warm sub-rumble!)
                        brown_l = brown_l * 0.992 + wl * 0.095;
                        brown_r = brown_r * 0.992 + wr * 0.095;
                        (brown_l.tanh(), brown_r.tanh())
                    }
                    OscKind::NoiseCrackle => {
                        let mut vals = [0.0f32; 2];
                        for c in 0..2 {
                            let rng = if c == 0 { &mut rng_l } else { &mut rng_r };
                            if rng.unit() < crackle_p {
                                cr_env[c] = (cr_env[c] + 0.45 + 0.55 * rng.unit()).min(1.0);
                                cr_freq[c] = (1400.0 + rng.unit() * 5200.0) * pitch_scale;
                                cr_tau[c] = 0.0022 + rng.unit() * 0.008;
                            }
                            cr_phase[c] += TAU * cr_freq[c].min(sr_f * 0.44) * dt;
                            if cr_phase[c] > TAU {
                                cr_phase[c] -= TAU;
                            }
                            // Resonant micro-pop + soft noise burst
                            let grain = (cr_phase[c].sin() * 0.6 + rng.signed() * 0.4) * cr_env[c];
                            cr_env[c] *= (-dt / cr_tau[c]).exp();
                            cr_freq[c] *= 0.9985;
                            vals[c] = grain;
                        }
                        (vals[0], vals[1])
                    }
                    _ => (0.0, 0.0),
                };
                let env = eval_adsr(&layer.env, t, dur) * amp_lfo;
                out[i * 2] = sl * env;
                out[i * 2 + 1] = sr_v * env;
            }
        }
        OscKind::Grain => {
            // Stereo Hann-windowed granular synthesis cloud (organic shimmer, magic, fire, debris, wind)
            let rate = layer.crackle_density.clamp(8.0, 240.0);
            let grain_dur_s = (1.8 / rate.sqrt()).clamp(0.014, 0.085);
            let grain_len = (grain_dur_s * sr_f).round().max(16.0) as usize;
            let scatter = (layer.detune_cents.max(18.0) / 1200.0).clamp(0.01, 1.2);
            struct GrainVoice {
                pos: usize,
                len: usize,
                phase: f32,
                freq: f32,
                gl: f32,
                gr: f32,
                amp: f32,
            }
            let mut grains: Vec<GrainVoice> = Vec::with_capacity(24);
            let spawn_p = (rate * dt).clamp(0.0001, 0.12);
            for i in 0..n {
                let t = i as f32 * dt;
                let u = t / dur;
                let base_f = eval_layer_freq(layer, f0, f1, u, pitch_scale);
                if grains.len() < 24 && rng_l.unit() < spawn_p {
                    let jitter_mul = 2.0f32.powf(rng_r.signed() * scatter);
                    let gpan = rng_l.signed() * width;
                    let ang = (gpan + 1.0) * 0.25 * PI;
                    let gl = ang.cos() * std::f32::consts::SQRT_2;
                    let gr = ang.sin() * std::f32::consts::SQRT_2;
                    let glen = ((grain_len as f32) * (0.65 + 0.7 * rng_r.unit())).round().max(16.0) as usize;
                    grains.push(GrainVoice {
                        pos: 0,
                        len: glen,
                        phase: rng_l.unit(),
                        freq: (base_f * jitter_mul).clamp(24.0, sr_f * 0.44),
                        gl,
                        gr,
                        amp: 0.45 + 0.55 * rng_r.unit(),
                    });
                }
                let mut sl = 0.0f32;
                let mut sr_v = 0.0f32;
                let mut idx_g = 0usize;
                while idx_g < grains.len() {
                    let g = &mut grains[idx_g];
                    let gu = g.pos as f32 / g.len.max(1) as f32;
                    let win = 0.5 * (1.0 - (TAU * gu).cos());
                    g.phase += g.freq * dt;
                    if g.phase >= 1.0 { g.phase -= 1.0; }
                    let s = ((g.phase * TAU).sin() * 0.72 + (g.phase * TAU * 2.0).sin() * 0.28) * win * g.amp;
                    sl += s * g.gl;
                    sr_v += s * g.gr;
                    g.pos += 1;
                    if g.pos >= g.len {
                        grains.swap_remove(idx_g);
                    } else {
                        idx_g += 1;
                    }
                }
                let env = eval_adsr(&layer.env, t, dur) * 0.42;
                out[i * 2] = sl * env;
                out[i * 2 + 1] = sr_v * env;
            }
        }
        _ => {
            // Stereo Unison PolyBLEP / FM / Ring oscillator bank
            let voices = (layer.unison as usize).clamp(1, 7);
            let det_cents = layer.detune_cents.clamp(0.0, 100.0);
            let norm_v = 1.0 / (voices as f32).sqrt();

            struct VoiceState {
                phase: f32,
                mod_phase: f32,
                detune_mul: f32,
                gl: f32,
                gr: f32,
            }
            let mut vstates = Vec::with_capacity(voices);
            for v in 0..voices {
                let pos = if voices == 1 {
                    0.0
                } else {
                    (v as f32 / (voices - 1) as f32) * 2.0 - 1.0
                };
                let cents = pos * det_cents;
                let detune_mul = 2.0f32.powf(cents / 1200.0);
                let vpan = pos * width * 0.85;
                let ang = (vpan + 1.0) * 0.25 * PI;
                vstates.push(VoiceState {
                    // Random initial phase for unison voices > 1 avoids phase-cancellation click
                    phase: if voices > 1 { rng_l.unit() } else { 0.0 },
                    mod_phase: if voices > 1 { rng_r.unit() } else { 0.0 },
                    detune_mul,
                    gl: ang.cos() * std::f32::consts::SQRT_2 * norm_v,
                    gr: ang.sin() * std::f32::consts::SQRT_2 * norm_v,
                });
            }

            for i in 0..n {
                let t = i as f32 * dt;
                let u = t / dur;
                let mut base_freq = eval_layer_freq(layer, f0, f1, u, pitch_scale);
                let mut amp_lfo = 1.0f32;
                if let Some(lfo) = &layer.lfo {
                    let lv = (TAU * lfo.rate_hz * t).sin();
                    match lfo.target {
                        LfoTarget::Pitch => base_freq *= 1.0 + lv * lfo.depth.clamp(-0.5, 1.0),
                        LfoTarget::Amp => amp_lfo = (1.0 - lfo.depth.clamp(0.0, 1.0) * 0.5 * (1.0 - lv)).max(0.0),
                        LfoTarget::Filter => {}
                    }
                }
                let env = eval_adsr(&layer.env, t, dur) * amp_lfo;
                let mut sum_l = 0.0f32;
                let mut sum_r = 0.0f32;
                let fm_idx = layer.fm_index * (-t / layer.fm_decay.max(0.01)).exp();

                for vs in &mut vstates {
                    let freq = (base_freq * vs.detune_mul).clamp(16.0, sr_f * 0.44);
                    let ph_inc = freq * dt;
                    vs.phase += ph_inc;
                    if vs.phase >= 1.0 {
                        vs.phase -= 1.0;
                    }
                    let w = match layer.osc {
                        OscKind::Sine => (vs.phase * TAU).sin(),
                        OscKind::Tri => 1.0 - 4.0 * (vs.phase - 0.5).abs(),
                        OscKind::Saw => (2.0 * vs.phase - 1.0) - poly_blep(vs.phase, ph_inc),
                        OscKind::Square => {
                            let raw = if vs.phase < 0.5 { 1.0 } else { -1.0 };
                            raw + poly_blep(vs.phase, ph_inc) - poly_blep((vs.phase + 0.5) % 1.0, ph_inc)
                        }
                        OscKind::Pulse => {
                            let pw = layer.pulse_width.clamp(0.08, 0.92);
                            let raw = if vs.phase < pw { 1.0 } else { -1.0 };
                            raw + poly_blep(vs.phase, ph_inc) - poly_blep((vs.phase + 1.0 - pw) % 1.0, ph_inc)
                        }
                        OscKind::Fm => {
                            let mf = (freq * layer.fm_ratio.max(0.05)).min(sr_f * 0.44);
                            vs.mod_phase += mf * dt;
                            if vs.mod_phase >= 1.0 {
                                vs.mod_phase -= 1.0;
                            }
                            (vs.phase * TAU + fm_idx * (vs.mod_phase * TAU).sin()).sin()
                        }
                        OscKind::Ring => {
                            let mf = (freq * layer.fm_ratio.max(0.05)).min(sr_f * 0.44);
                            vs.mod_phase += mf * dt;
                            if vs.mod_phase >= 1.0 {
                                vs.mod_phase -= 1.0;
                            }
                            (vs.phase * TAU).sin() * (vs.mod_phase * TAU).sin()
                        }
                        _ => 0.0,
                    };
                    sum_l += w * vs.gl;
                    sum_r += w * vs.gr;
                }
                out[i * 2] = sum_l * env;
                out[i * 2 + 1] = sum_r * env;
            }
        }
    }

    // Per-layer ZDF SVF filters (updated smoothly per sample -> ZERO zipper noise!)
    for fstage in &layer.filters {
        let mut svf_l = ZdfSvf::default();
        let mut svf_r = ZdfSvf::default();
        let lfo_flt = layer.lfo.as_ref().filter(|l| l.target == LfoTarget::Filter);
        let static_flt = (fstage.freq_start - fstage.freq_end).abs() < 1e-3 && lfo_flt.is_none();
        if static_flt {
            svf_l.set_params(fstage.kind, sr_f, fstage.freq_start, fstage.q, fstage.gain_db);
            svf_r.set_params(fstage.kind, sr_f, fstage.freq_start, fstage.q, fstage.gain_db);
        }
        for i in 0..n {
            if !static_flt {
                let u = i as f32 / n as f32;
                let mut cf = eval_sweep(fstage.freq_start, fstage.freq_end, u, fstage.exp_sweep);
                if let Some(lfo) = lfo_flt {
                    let lv = (TAU * lfo.rate_hz * (i as f32 * dt)).sin();
                    cf *= 1.0 + lv * lfo.depth.clamp(-0.7, 1.5);
                }
                svf_l.set_params(fstage.kind, sr_f, cf, fstage.q, fstage.gain_db);
                svf_r.set_params(fstage.kind, sr_f, cf, fstage.q, fstage.gain_db);
            }
            out[i * 2] = svf_l.tick(out[i * 2]);
            out[i * 2 + 1] = svf_r.tick(out[i * 2 + 1]);
        }
    }

    // 4x oversampled warm saturation & wavefold (eliminates digital grit!)
    if layer.dist > 0.01 {
        apply_warm_drive_channel(&mut out, 2, 0, layer.dist, 1.0, false);
        apply_warm_drive_channel(&mut out, 2, 1, layer.dist, 1.0, false);
    }
    if layer.fold > 0.01 {
        apply_warm_drive_channel(&mut out, 2, 0, layer.fold, 1.0, true);
        apply_warm_drive_channel(&mut out, 2, 1, layer.fold, 1.0, true);
    }
    if layer.bitcrush_bits >= 1.0 || layer.bitcrush_rate > 1.0 {
        apply_bitcrush_stereo(&mut out, layer.bitcrush_bits, layer.bitcrush_rate);
    }

    // Reverse buffer if `rev=1` (cinematic reverse whooshes, suction risers, reverse cymbals!)
    if layer.reverse {
        for i in 0..(n / 2) {
            let j = n - 1 - i;
            out.swap(i * 2, j * 2);
            out.swap(i * 2 + 1, j * 2 + 1);
        }
    }

    // Smooth 2.5ms cosine edge fades for click-free layering
    let edge = ((sr_f * 0.0025) as usize).min(n / 4);
    for i in 0..edge {
        let u = i as f32 / edge.max(1) as f32;
        let g = 0.5 - 0.5 * (u * PI).cos();
        out[i * 2] *= g;
        out[i * 2 + 1] *= g;
        out[(n - 1 - i) * 2] *= g;
        out[(n - 1 - i) * 2 + 1] *= g;
    }

    out
}

fn apply_bitcrush_stereo(buf: &mut [f32], bits: f32, rate_div: f32) {
    let steps = if bits >= 1.0 { 2.0f32.powf(bits.clamp(1.0, 16.0)) * 0.5 } else { 0.0 };
    let hold = rate_div.max(1.0).round() as usize;
    let mut held = [0.0f32; 2];
    let frames = buf.len() / 2;
    for f in 0..frames {
        if f % hold == 0 {
            for c in 0..2 {
                let v = buf[f * 2 + c];
                held[c] = if steps > 0.0 { (v * steps).round() / steps } else { v };
            }
        }
        buf[f * 2] = held[0];
        buf[f * 2 + 1] = held[1];
    }
}

/// Apply master FX chain in-place to an AudioBuffer.
pub fn apply_master_fx(buf: &mut AudioBuffer, fx: &MasterFx) {
    let sr = buf.sample_rate as f32;
    let ch = buf.channels as usize;
    let frames = buf.frames();
    if frames == 0 || ch == 0 {
        return;
    }
    match fx {
        MasterFx::Filter(fstage) => {
            let mut svfs = vec![ZdfSvf::default(); ch];
            let is_static = (fstage.freq_start - fstage.freq_end).abs() < 1e-3;
            if is_static {
                for s in &mut svfs {
                    s.set_params(fstage.kind, sr, fstage.freq_start, fstage.q, fstage.gain_db);
                }
            }
            for f in 0..frames {
                if !is_static {
                    let cf = eval_sweep(fstage.freq_start, fstage.freq_end, f as f32 / frames as f32, fstage.exp_sweep);
                    for s in &mut svfs {
                        s.set_params(fstage.kind, sr, cf, fstage.q, fstage.gain_db);
                    }
                }
                for c in 0..ch {
                    let idx = f * ch + c;
                    buf.samples[idx] = svfs[c].tick(buf.samples[idx]);
                }
            }
        }
        MasterFx::Dist { drive, mix } => {
            for c in 0..ch {
                apply_warm_drive_channel(&mut buf.samples, ch, c, *drive, *mix, false);
            }
        }
        MasterFx::Fold { drive, mix } => {
            for c in 0..ch {
                apply_warm_drive_channel(&mut buf.samples, ch, c, *drive, *mix, true);
            }
        }
        MasterFx::Bitcrush { bits, rate_div } => {
            let steps = if *bits >= 1.0 { 2.0f32.powf(bits.clamp(1.0, 16.0)) * 0.5 } else { 0.0 };
            let hold = rate_div.max(1.0).round() as usize;
            let mut held = [0.0f32; 2];
            for f in 0..frames {
                if f % hold == 0 {
                    for c in 0..ch {
                        let v = buf.samples[f * ch + c];
                        held[c] = if steps > 0.0 { (v * steps).round() / steps } else { v };
                    }
                }
                for c in 0..ch {
                    buf.samples[f * ch + c] = held[c];
                }
            }
        }
        MasterFx::Delay { time_ms, feedback, mix } => {
            let dlen = ((time_ms.clamp(2.0, 1500.0) * 0.001 * sr).round() as usize).max(1);
            let fb = feedback.clamp(0.0, 0.88);
            let m = mix.clamp(0.0, 1.0);
            let mut lines = vec![vec![0.0f32; dlen]; ch];
            let mut lp_fb = [0.0f32; 2];
            let mut pos = 0usize;
            for f in 0..frames {
                for c in 0..ch {
                    let idx = f * ch + c;
                    let x = buf.samples[idx];
                    let tap = lines[c][pos];
                    // Gentle tape damping on delay feedback prevents harsh metallic build-up
                    lp_fb[c] = lp_fb[c] * 0.35 + tap * 0.65;
                    lines[c][pos] = x + lp_fb[c] * fb;
                    buf.samples[idx] = x * (1.0 - m) + tap * m;
                }
                pos = (pos + 1) % dlen;
            }
        }
        MasterFx::Chorus { rate_hz, depth_ms, mix } => {
            let max_d = (((depth_ms.clamp(0.2, 24.0) * 2.5 + 12.0) * 0.001 * sr).ceil() as usize).max(64);
            let base_d = (depth_ms.clamp(0.2, 24.0) + 4.0) * 0.001 * sr;
            let amp_d = depth_ms.clamp(0.2, 24.0) * 0.001 * sr;
            let m = mix.clamp(0.0, 1.0);
            let mut lines = vec![vec![0.0f32; max_d]; ch];
            let mut wr = 0usize;
            for f in 0..frames {
                let t = f as f32 / sr;
                for c in 0..ch {
                    let idx = f * ch + c;
                    let x = buf.samples[idx];
                    lines[c][wr] = x;
                    let phase = TAU * rate_hz.clamp(0.05, 16.0) * t + (c as f32) * (PI * 0.5);
                    let d_samp = (base_d + phase.sin() * amp_d).clamp(1.0, (max_d - 2) as f32);
                    let mut rp = wr as f32 - d_samp;
                    while rp < 0.0 { rp += max_d as f32; }
                    let i0 = (rp.floor() as usize) % max_d;
                    let i1 = (i0 + 1) % max_d;
                    let frac = rp - rp.floor();
                    let wet = lines[c][i0] * (1.0 - frac) + lines[c][i1] * frac;
                    buf.samples[idx] = x * (1.0 - m) + wet * m;
                }
                wr = (wr + 1) % max_d;
            }
        }
        MasterFx::Reverb { room, damp, mix } => {
            apply_hadamard_fdn_reverb(buf, room.clamp(0.05, 0.95), damp.clamp(0.05, 0.95), mix.clamp(0.0, 1.0));
        }
        MasterFx::Comp { thresh_db, ratio, attack_ms, release_ms, makeup_db } => {
            let thresh = 10.0f32.powf(thresh_db.clamp(-48.0, 0.0) / 20.0);
            let rat = ratio.max(1.0);
            let atk = (-1.0 / (attack_ms.max(0.5) * 0.001 * sr)).exp();
            let rel = (-1.0 / (release_ms.max(10.0) * 0.001 * sr)).exp();
            let makeup = 10.0f32.powf(makeup_db.clamp(-12.0, 24.0) / 20.0);
            let mut env = 0.0f32;
            for f in 0..frames {
                let mut pk = 0.0f32;
                for c in 0..ch {
                    pk = pk.max(buf.samples[f * ch + c].abs());
                }
                env = if pk > env { atk * env + (1.0 - atk) * pk } else { rel * env + (1.0 - rel) * pk };
                let gain = if env > thresh {
                    let over_db = 20.0 * (env / thresh).log10();
                    let red_db = over_db * (1.0 - 1.0 / rat);
                    10.0f32.powf(-red_db / 20.0)
                } else {
                    1.0
                } * makeup;
                for c in 0..ch {
                    buf.samples[f * ch + c] *= gain;
                }
            }
        }
        MasterFx::Limiter { ceiling_db } => {
            let ceil = 10.0f32.powf(ceiling_db.clamp(-12.0, -0.05) / 20.0);
            // Smooth envelope-following brickwall limiter (transparent, ZERO harsh clipping buzz!)
            let rel = (-1.0 / (0.045 * sr)).exp();
            let mut gain_env = 1.0f32;
            for f in 0..frames {
                let mut pk = 0.0f32;
                for c in 0..ch {
                    pk = pk.max(buf.samples[f * ch + c].abs());
                }
                let target_g = if pk > ceil { ceil / pk } else { 1.0 };
                gain_env = if target_g < gain_env {
                    target_g
                } else {
                    gain_env * rel + target_g * (1.0 - rel)
                };
                for c in 0..ch {
                    let idx = f * ch + c;
                    buf.samples[idx] = (buf.samples[idx] * gain_env).clamp(-ceil, ceil);
                }
            }
        }
        MasterFx::Normalize { target_db } => {
            let target = 10.0f32.powf(target_db.clamp(-24.0, -0.05) / 20.0);
            let pk = buf.samples.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
            if pk > 1e-6 {
                let g = target / pk;
                for s in &mut buf.samples {
                    *s *= g;
                }
            }
        }
        MasterFx::DcBlock => {
            let r = 1.0 - (TAU * 20.0 / sr).min(0.1);
            let mut x1 = [0.0f32; 2];
            let mut y1 = [0.0f32; 2];
            for f in 0..frames {
                for c in 0..ch {
                    let idx = f * ch + c;
                    let x = buf.samples[idx];
                    let y = x - x1[c] + r * y1[c];
                    x1[c] = x;
                    y1[c] = y;
                    buf.samples[idx] = y;
                }
            }
        }
        MasterFx::Trim { thresh_db, pad_ms } => {
            let thr = 10.0f32.powf(thresh_db.clamp(-80.0, -10.0) / 20.0);
            let pad = (pad_ms.max(0.0) * 0.001 * sr).round() as usize;
            let mut first = frames;
            let mut last = 0usize;
            for f in 0..frames {
                let mut pk = 0.0f32;
                for c in 0..ch {
                    pk = pk.max(buf.samples[f * ch + c].abs());
                }
                if pk >= thr {
                    if first == frames {
                        first = f;
                    }
                    last = f;
                }
            }
            if first < frames && last >= first {
                let s0 = first.saturating_sub(pad);
                let s1 = (last + 1 + pad).min(frames);
                if s0 > 0 || s1 < frames {
                    buf.samples = buf.samples[s0 * ch..s1 * ch].to_vec();
                }
            }
        }
        MasterFx::Fade { in_ms, out_ms } => {
            let fi = ((in_ms.max(0.0) * 0.001 * sr).round() as usize).min(frames);
            let fo = ((out_ms.max(0.0) * 0.001 * sr).round() as usize).min(frames);
            for f in 0..fi {
                let u = f as f32 / fi.max(1) as f32;
                let g = 0.5 - 0.5 * (u * PI).cos();
                for c in 0..ch {
                    buf.samples[f * ch + c] *= g;
                }
            }
            for f in 0..fo {
                let u = f as f32 / fo.max(1) as f32;
                let g = 0.5 - 0.5 * (u * PI).cos();
                let rf = frames - 1 - f;
                for c in 0..ch {
                    buf.samples[rf * ch + c] *= g;
                }
            }
        }
        MasterFx::LoopSeam { xfade_s } => {
            apply_loop_seam_in_place(buf, *xfade_s);
        }
        MasterFx::Spectral { lo_hz, hi_hz, tilt_db } => {
            apply_spectral_filter(buf, *lo_hz, *hi_hz, *tilt_db);
        }
    }
}

/// Pure-Rust zero-dependency STFT Hann overlap-add spectral bandpass & tilt filter.
fn apply_spectral_filter(buf: &mut AudioBuffer, lo_hz: f32, hi_hz: f32, tilt_db: f32) {
    let frames = buf.frames();
    let ch = buf.channels.max(1) as usize;
    let sr = buf.sample_rate as f32;
    if frames < 64 {
        return;
    }
    let fft_n = 1024usize;
    let hop = fft_n / 2;
    let lo = lo_hz.clamp(0.0, sr * 0.48);
    let hi = hi_hz.max(lo + 40.0).clamp(40.0, sr * 0.49);
    let hann: Vec<f32> = (0..fft_n)
        .map(|k| 0.5 * (1.0 - (TAU * k as f32 / fft_n as f32).cos()))
        .collect();
    let mut gains = vec![1.0f32; fft_n / 2 + 1];
    for (k, g) in gains.iter_mut().enumerate() {
        let freq = k as f32 * sr / fft_n as f32;
        let lo_w = if lo <= 1.0 {
            1.0
        } else {
            let t = ((freq - lo * 0.80) / (lo * 0.40).max(15.0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let hi_w = if hi >= sr * 0.47 {
            1.0
        } else {
            let t = ((hi * 1.20 - freq) / (hi * 0.40).max(30.0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let tilt = if tilt_db.abs() > 0.01 && freq > 20.0 {
            let oct = (freq / 1000.0).log2().clamp(-5.0, 4.0);
            10.0f32.powf((tilt_db * oct * 0.25) / 20.0)
        } else {
            1.0
        };
        *g = (lo_w * hi_w * tilt).clamp(0.0, 4.0);
    }

    let mut re = vec![0.0f32; fft_n];
    let mut im = vec![0.0f32; fft_n];
    for c in 0..ch {
        let mut acc = vec![0.0f32; frames + fft_n];
        let mut wsum = vec![0.0f32; frames + fft_n];
        let mut pos = 0usize;
        while pos < frames {
            for k in 0..fft_n {
                let s = if pos + k < frames { buf.samples[(pos + k) * ch + c] } else { 0.0 };
                re[k] = s * hann[k];
                im[k] = 0.0;
            }
            super::audit::fft_radix2(&mut re, &mut im);
            // Apply symmetric frequency response
            re[0] *= gains[0];
            im[0] *= gains[0];
            let half = fft_n / 2;
            re[half] *= gains[half];
            im[half] *= gains[half];
            for k in 1..half {
                let g = gains[k];
                re[k] *= g;
                im[k] *= g;
                re[fft_n - k] *= g;
                im[fft_n - k] *= g;
            }
            // Inverse FFT via conjugate -> FFT -> conjugate / N
            for v in &mut im { *v = -*v; }
            super::audit::fft_radix2(&mut re, &mut im);
            let inv_n = 1.0 / fft_n as f32;
            for k in 0..fft_n {
                let w = hann[k];
                acc[pos + k] += (re[k] * inv_n) * w;
                wsum[pos + k] += w * w;
            }
            pos += hop;
        }
        for f in 0..frames {
            let d = wsum[f];
            buf.samples[f * ch + c] = if d > 1e-6 { acc[f] / d } else { acc[f] };
        }
    }
}

/// Apply an equal-power loop seam bridge guaranteeing `|sample[0] - sample[last]| < 0.001` across all channels.
fn bridge_loop_boundary_micro(buf: &mut AudioBuffer) {
    let frames = buf.frames();
    let ch = buf.channels.max(1) as usize;
    if frames < 32 {
        return;
    }
    let half_w = 16usize.min(frames / 4);
    for c in 0..ch {
        let first = buf.samples[c];
        let last = buf.samples[(frames - 1) * ch + c];
        let delta = first - last;
        if delta.abs() <= 0.0002 {
            continue;
        }
        for k in 0..half_w {
            let u = 1.0 - (k as f32 / half_w as f32);
            let w = u * u * (3.0 - 2.0 * u) * 0.5;
            buf.samples[k * ch + c] -= delta * w;
            buf.samples[(frames - 1 - k) * ch + c] += delta * w;
        }
    }
}

/// Equal-power overlap-add fold of the final `xfade_s` tail onto the head, truncating to `frames - xfade`.
fn apply_loop_seam_in_place(buf: &mut AudioBuffer, xfade_s: f32) {
    let frames = buf.frames();
    let ch = buf.channels.max(1) as usize;
    let sr = buf.sample_rate as f32;
    let xf = ((xfade_s.max(0.02) * sr).round() as usize).clamp(32, (frames / 3).max(32));
    if frames <= xf + 32 {
        bridge_loop_boundary_micro(buf);
        return;
    }
    let target = frames - xf;
    for i in 0..xf {
        let u = i as f32 / xf as f32;
        let w_head = (u * PI * 0.5).sin();
        let w_tail = (u * PI * 0.5).cos();
        for c in 0..ch {
            let h = buf.samples[i * ch + c];
            let t = buf.samples[(target + i) * ch + c];
            buf.samples[i * ch + c] = h * w_head + t * w_tail;
        }
    }
    buf.samples.truncate(target * ch);
    bridge_loop_boundary_micro(buf);
}

/// Studio-grade 8-channel Modulated Hadamard FDN Stereo Reverb (zero metallic comb ringing!).
fn apply_hadamard_fdn_reverb(buf: &mut AudioBuffer, room: f32, damp: f32, mix: f32) {
    let sr = buf.sample_rate as f32;
    let ch = buf.channels as usize;
    let frames = buf.frames();
    let scale = sr / 48000.0;
    // Mutually prime delay lengths (~29ms..68ms) scaled by room size
    let base_ms = [29.7f32, 34.3, 39.9, 44.7, 50.3, 55.9, 61.7, 68.3];
    let room_mul = 0.65 + room * 0.75;
    let mut lines: Vec<Vec<f32>> = base_ms
        .iter()
        .map(|&ms| {
            let len = ((ms * 0.001 * sr * room_mul * scale.clamp(0.5, 2.0)).round() as usize).max(64) + 32;
            vec![0.0f32; len]
        })
        .collect();
    let mut wr = [0usize; 8];
    let mut lp_state = [0.0f32; 8];
    let mut hp_x = [0.0f32; 8];
    let mut hp_y = [0.0f32; 8];

    // Decay feedback (energy-normalized by 1/sqrt(8) Hadamard)
    let fb = (0.58 + room * 0.34).min(0.92);
    let d1 = damp.clamp(0.08, 0.88);
    let d2 = 1.0 - d1;
    let mod_rates = [0.41f32, 0.53, 0.67, 0.79, 0.89, 1.03, 1.17, 1.31];
    let mod_depth = (sr * 0.00055).clamp(2.0, 24.0); // +/-0.55ms lush chorused diffusion

    for f in 0..frames {
        let t = f as f32 / sr;
        let (in_l, in_r) = if ch == 1 {
            let v = buf.samples[f];
            (v, v)
        } else {
            (buf.samples[f * 2], buf.samples[f * 2 + 1])
        };

        // Read modulated fractional taps from all 8 lines
        let mut y = [0.0f32; 8];
        for k in 0..8 {
            let len = lines[k].len();
            let lfo = (TAU * mod_rates[k] * t + k as f32 * 0.8).sin() * mod_depth;
            let delay = (len as f32 - 28.0 + lfo).clamp(8.0, (len - 2) as f32);
            let mut rp = wr[k] as f32 - delay;
            while rp < 0.0 {
                rp += len as f32;
            }
            let i0 = (rp.floor() as usize) % len;
            let i1 = (i0 + 1) % len;
            let frac = rp - rp.floor();
            let raw = lines[k][i0] * (1.0 - frac) + lines[k][i1] * frac;
            // Air absorption LP + gentle 90Hz HP inside tank to avoid muddy rumble build-up
            lp_state[k] = raw * d2 + lp_state[k] * d1;
            let hp = lp_state[k] - hp_x[k] + 0.985 * hp_y[k];
            hp_x[k] = lp_state[k];
            hp_y[k] = hp;
            y[k] = hp;
        }

        // Fast 8x8 Walsh-Hadamard orthonormal mixing matrix (1/sqrt(8) = 0.353553)
        let mut h = y;
        for step in [1usize, 2, 4] {
            let mut i = 0;
            while i < 8 {
                for j in 0..step {
                    let a = h[i + j];
                    let b = h[i + j + step];
                    h[i + j] = a + b;
                    h[i + j + step] = a - b;
                }
                i += step * 2;
            }
        }
        let inv_sqrt8 = 0.35355338f32;
        for k in 0..8 {
            let inp = if k & 1 == 0 { in_l } else { in_r } * 0.35;
            lines[k][wr[k]] = inp + h[k] * inv_sqrt8 * fb;
            wr[k] = (wr[k] + 1) % lines[k].len();
        }

        // Decorrelated wide stereo output taps
        let wet_l = (y[0] - y[2] + y[4] - y[6]) * 0.42;
        let wet_r = (y[1] - y[3] + y[5] - y[7]) * 0.42;
        if ch == 1 {
            buf.samples[f] = in_l * (1.0 - mix) + 0.5 * (wet_l + wet_r) * mix;
        } else {
            buf.samples[f * 2] = in_l * (1.0 - mix) + wet_l * mix;
            buf.samples[f * 2 + 1] = in_r * (1.0 - mix) + wet_r * mix;
        }
    }
}

fn eval_layer_freq(layer: &SfxLayer, f0: f32, f1: f32, u: f32, pitch_scale: f32) -> f32 {
    if layer.freq_curve.len() < 2 {
        return eval_sweep(f0, f1, u, layer.exp_pitch);
    }
    let uc = u.clamp(0.0, 1.0);
    let pts = &layer.freq_curve;
    if uc <= pts[0].0 {
        return pts[0].1 * pitch_scale;
    }
    let last = pts[pts.len() - 1];
    if uc >= last.0 {
        return last.1 * pitch_scale;
    }
    for w in pts.windows(2) {
        let (u0, hz0) = w[0];
        let (u1, hz1) = w[1];
        if uc >= u0 && uc <= u1 {
            let local_u = if (u1 - u0).abs() > 1e-5 { (uc - u0) / (u1 - u0) } else { 0.0 };
            return eval_sweep(hz0 * pitch_scale, hz1 * pitch_scale, local_u, layer.exp_pitch);
        }
    }
    last.1 * pitch_scale
}

/// Render an entire `SfxSpec` (all stereo layers + sidechain ducking + master FX chain) to `AudioBuffer`.
pub fn render_sfx_spec(spec: &SfxSpec) -> AudioBuffer {
    let sr = spec.sample_rate.clamp(8000, 96000);
    let ch = spec.channels.clamp(1, 2);
    let base_dur = spec.duration_s.clamp(0.01, 60.0);
    let loop_xfade_opt = spec.master_fx.iter().find_map(|fx| match fx {
        MasterFx::LoopSeam { xfade_s } => Some(xfade_s.clamp(0.02, (base_dur * 0.45).max(0.02))),
        _ => None,
    });
    let synth_dur = if let Some(xf) = loop_xfade_opt {
        (base_dur + xf).min(68.0)
    } else {
        base_dur
    };
    let mut max_end = synth_dur;
    for l in &spec.layers {
        let ldur = l.dur.unwrap_or_else(|| (synth_dur - l.t0).max(0.02));
        max_end = max_end.max(l.t0 + ldur);
    }
    let has_tail = loop_xfade_opt.is_none()
        && spec
            .master_fx
            .iter()
            .any(|fx| matches!(fx, MasterFx::Reverb { .. } | MasterFx::Delay { .. } | MasterFx::Chorus { .. }));
    if has_tail {
        max_end = (max_end + 0.35).min(60.0);
    }
    let frames = ((max_end * sr as f32).ceil() as usize).max(1);
    let mut out = AudioBuffer::new(sr, ch, frames);

    let mut rendered: Vec<(f32, f32, f32, Vec<f32>)> = Vec::with_capacity(spec.layers.len());
    for (li, layer) in spec.layers.iter().enumerate() {
        let stereo = render_layer_stereo(
            layer,
            sr,
            synth_dur,
            spec.seed.wrapping_add(li as u64 * 7919),
            spec.pitch_scale.clamp(0.1, 8.0),
        );
        rendered.push((layer.t0, layer.gain, layer.pan, stereo));
    }

    // Apply optional per-layer sidechain envelope ducking (`duck=triggerIdx[,depth,rel_ms]`)
    let any_duck = spec.layers.iter().any(|l| l.duck_from.is_some());
    let envelopes: Vec<Vec<f32>> = if any_duck {
        rendered
            .iter()
            .map(|(t0, gain, _, stereo)| {
                let mut env = vec![0.0f32; frames];
                let start_f = (*t0 * sr as f32).round().max(0.0) as usize;
                let lf = stereo.len() / 2;
                for i in 0..lf {
                    let df = start_f + i;
                    if df >= frames { break; }
                    let mag = (stereo[i * 2].abs().max(stereo[i * 2 + 1].abs()) * *gain).min(1.5);
                    env[df] = mag;
                }
                env
            })
            .collect()
    } else {
        Vec::new()
    };

    for (li, (t0, gain, pan, mut stereo)) in rendered.into_iter().enumerate() {
        if let Some((src_idx, depth, rel_ms)) = spec.layers[li].duck_from {
            if src_idx < envelopes.len() && src_idx != li {
                let trig = &envelopes[src_idx];
                let start_f = (t0 * sr as f32).round().max(0.0) as usize;
                let atk_c = (-1.0 / (0.003 * sr as f32).max(1.0)).exp();
                let rel_c = (-1.0 / ((rel_ms * 0.001) * sr as f32).max(1.0)).exp();
                let mut fol = 0.0f32;
                let lf = stereo.len() / 2;
                for i in 0..lf {
                    let df = start_f + i;
                    let tv = trig.get(df).copied().unwrap_or(0.0);
                    fol = if tv > fol {
                        atk_c * fol + (1.0 - atk_c) * tv
                    } else {
                        rel_c * fol + (1.0 - rel_c) * tv
                    };
                    let duck_g = (1.0 - (fol * 1.4).min(1.0) * depth).clamp(0.02, 1.0);
                    stereo[i * 2] *= duck_g;
                    stereo[i * 2 + 1] *= duck_g;
                }
            }
        }
        let layer_buf = AudioBuffer {
            sample_rate: sr,
            channels: 2,
            samples: stereo,
        };
        out.mix_in(&layer_buf, t0, gain, pan);
    }

    for fx in &spec.master_fx {
        apply_master_fx(&mut out, fx);
    }
    if loop_xfade_opt.is_some() {
        // Re-ensure micro boundary continuity after post-loop norm/dc/limiter (guarantees loop_seam_delta < 0.001!)
        bridge_loop_boundary_micro(&mut out);
    }
    out
}
