use std::f32::consts::TAU;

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
#[derive(Default)]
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
        out * 0.11
    }
}

/// Direct Form II Transposed RBJ Biquad filter (stable under smooth cutoff modulation).
#[derive(Clone, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set_params(&mut self, kind: FilterKind, sr: f32, freq: f32, q: f32, gain_db: f32) {
        let nyq = (sr * 0.48).max(100.0);
        let f = freq.clamp(18.0, nyq);
        let qv = q.clamp(0.15, 24.0);
        let w0 = TAU * f / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * qv);

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::LowPass => {
                let c = 1.0 - cos_w;
                (c * 0.5, c, c * 0.5, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
            }
            FilterKind::HighPass => {
                let c = 1.0 + cos_w;
                (c * 0.5, -c, c * 0.5, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
            }
            FilterKind::BandPass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha),
            FilterKind::Notch => (1.0, -2.0 * cos_w, 1.0, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha),
            FilterKind::Peak => {
                let a = 10.0f32.powf(gain_db / 40.0);
                (
                    1.0 + alpha * a,
                    -2.0 * cos_w,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * cos_w,
                    1.0 - alpha / a,
                )
            }
        };
        let inv = 1.0 / a0.max(1e-7);
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.is_finite() { y } else { 0.0 }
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
    let a = env.attack.max(0.0002);
    let d = env.decay.max(0.0005);
    let s = env.sustain.clamp(0.0, 1.0);
    let r = env.release.max(0.0005);
    let rel_start = (dur - r).max(a);

    let level = if t < a {
        (t / a).clamp(0.0, 1.0)
    } else if t < rel_start {
        let td = t - a;
        if env.exp_decay {
            s + (1.0 - s) * (-td * 4.6 / d).exp()
        } else {
            let frac = (td / d).clamp(0.0, 1.0);
            1.0 - (1.0 - s) * frac
        }
    } else {
        let tr = (t - rel_start).max(0.0);
        let at_rel = if rel_start <= a {
            1.0
        } else {
            let td = rel_start - a;
            if env.exp_decay {
                s + (1.0 - s) * (-td * 4.6 / d).exp()
            } else {
                1.0 - (1.0 - s) * (td / d).clamp(0.0, 1.0)
            }
        };
        if env.exp_decay {
            at_rel * (-tr * 5.0 / r).exp()
        } else {
            at_rel * (1.0 - (tr / r).clamp(0.0, 1.0))
        }
    };
    level.clamp(0.0, 1.0)
}

#[inline]
fn wavefold(x: f32, drive: f32) -> f32 {
    let v = x * (1.0 + drive.max(0.0));
    (v * std::f32::consts::FRAC_PI_2).sin()
}

/// Render a single layer into a mono Vec<f32> at `sr`.
fn render_layer_mono(layer: &SfxLayer, sr: u32, master_dur: f32, base_seed: u64, pitch_scale: f32) -> Vec<f32> {
    let dur = layer.dur.unwrap_or_else(|| (master_dur - layer.t0).max(0.02)).clamp(0.005, 30.0);
    let n = ((dur * sr as f32).ceil() as usize).max(1);
    let mut out = vec![0.0f32; n];
    let sr_f = sr as f32;
    let dt = 1.0 / sr_f;
    let mut rng = Rng::new(base_seed ^ layer.seed_offset.wrapping_mul(0x517C_C1B7_2722_0A95) ^ 0x1357_9BDF);

    let f0 = (layer.freq_start * pitch_scale).clamp(16.0, sr_f * 0.45);
    let f1 = (layer.freq_end * pitch_scale).clamp(16.0, sr_f * 0.45);

    match layer.osc {
        OscKind::Karplus => {
            let delay_len = (sr_f / f0).round().clamp(4.0, sr_f * 0.25) as usize;
            let mut ring = vec![0.0f32; delay_len];
            // Burst excite with shaped white noise
            for s in ring.iter_mut() {
                *s = rng.signed();
            }
            let damp = layer.karplus_damp.clamp(0.02, 0.99);
            let decay_g = (1.0 - damp * 0.06).clamp(0.92, 0.9995);
            let mut idx = 0usize;
            for (i, slot) in out.iter_mut().enumerate() {
                let next_idx = (idx + 1) % delay_len;
                let y = ring[idx];
                let lp = 0.5 * (y + ring[next_idx]) * (1.0 - damp * 0.45) + y * (damp * 0.45);
                ring[idx] = lp * decay_g;
                idx = next_idx;
                let t = i as f32 * dt;
                *slot = y * eval_adsr(&layer.env, t, dur);
            }
        }
        OscKind::Modal => {
            // Inharmonic resonator bank excited by brief filtered strike impulse
            let freqs: Vec<f32> = if layer.modal_freqs.is_empty() {
                vec![f0, f0 * 1.58, f0 * 2.31, f0 * 3.17, f0 * 4.43, f0 * 5.89]
            } else {
                layer
                    .modal_freqs
                    .iter()
                    .map(|&f| (f * pitch_scale).clamp(20.0, sr_f * 0.46))
                    .collect()
            };
            let base_decay = layer.modal_decay.max(0.015);
            let modes = freqs.len().min(16);
            let mut phases = vec![0.0f32; modes];
            let mut amps = vec![0.0f32; modes];
            let mut decays = vec![0.0f32; modes];
            for m in 0..modes {
                phases[m] = rng.unit() * TAU;
                amps[m] = (1.0 / (1.0 + m as f32 * 0.55)) * (0.8 + 0.4 * rng.unit());
                // Higher modes decay faster (physical air/internal damping)
                let mode_tau = base_decay / (1.0 + m as f32 * 0.48);
                decays[m] = (-dt / mode_tau.max(0.005)).exp();
            }
            let norm_m = 1.0 / (modes as f32).sqrt().max(1.0);
            for (i, slot) in out.iter_mut().enumerate() {
                let t = i as f32 * dt;
                let u = t / dur;
                let pitch_mul = eval_sweep(1.0, (f1 / f0.max(1.0)).clamp(0.25, 4.0), u, layer.exp_pitch);
                let mut sum = 0.0f32;
                for m in 0..modes {
                    phases[m] += TAU * (freqs[m] * pitch_mul).min(sr_f * 0.47) * dt;
                    if phases[m] > TAU {
                        phases[m] -= TAU;
                    }
                    sum += phases[m].sin() * amps[m];
                    amps[m] *= decays[m];
                }
                // Short metallic click transient at t < 4ms
                let strike = if t < 0.004 {
                    rng.signed() * (1.0 - t / 0.004) * 0.45
                } else {
                    0.0
                };
                *slot = (sum * norm_m + strike) * eval_adsr(&layer.env, t, dur);
            }
        }
        _ => {
            let mut phase = 0.0f32;
            let mut mod_phase = 0.0f32;
            let mut pink = PinkState::default();
            let mut brown = 0.0f32;
            let crackle_p = (layer.crackle_density.clamp(2.0, 6000.0) * dt).clamp(0.0, 0.5);
            let mut crackle_env = 0.0f32;

            for (i, slot) in out.iter_mut().enumerate() {
                let t = i as f32 * dt;
                let u = t / dur;
                let mut freq = eval_sweep(f0, f1, u, layer.exp_pitch);
                let mut amp_lfo = 1.0f32;
                if let Some(lfo) = &layer.lfo {
                    let lv = (TAU * lfo.rate_hz * t).sin();
                    match lfo.target {
                        LfoTarget::Pitch => freq *= 1.0 + lv * lfo.depth.clamp(-0.9, 2.0),
                        LfoTarget::Amp => amp_lfo = (1.0 - lfo.depth.clamp(0.0, 1.0) * 0.5 * (1.0 - lv)).max(0.0),
                        LfoTarget::Filter => {}
                    }
                }
                freq = freq.clamp(16.0, sr_f * 0.47);
                phase += freq * dt;
                phase -= phase.floor();
                let w = match layer.osc {
                    OscKind::Sine => (phase * TAU).sin(),
                    OscKind::Tri => 1.0 - 4.0 * (phase - 0.5).abs(),
                    OscKind::Saw => 2.0 * phase - 1.0,
                    OscKind::Square => if phase < 0.5 { 1.0 } else { -1.0 },
                    OscKind::Pulse => if phase < layer.pulse_width.clamp(0.05, 0.95) { 1.0 } else { -1.0 },
                    OscKind::Fm => {
                        mod_phase += (freq * layer.fm_ratio.max(0.05)).min(sr_f * 0.47) * dt;
                        mod_phase -= mod_phase.floor();
                        let idx = layer.fm_index * (-t / layer.fm_decay.max(0.01)).exp();
                        (phase * TAU + idx * (mod_phase * TAU).sin()).sin()
                    }
                    OscKind::Ring => {
                        mod_phase += (freq * layer.fm_ratio.max(0.05)).min(sr_f * 0.47) * dt;
                        mod_phase -= mod_phase.floor();
                        (phase * TAU).sin() * (mod_phase * TAU).sin()
                    }
                    OscKind::NoiseWhite => rng.signed(),
                    OscKind::NoisePink => pink.next(rng.signed()),
                    OscKind::NoiseBrown => {
                        brown = (brown + rng.signed() * 0.045).clamp(-1.0, 1.0);
                        brown * 1.4
                    }
                    OscKind::NoiseCrackle => {
                        if rng.unit() < crackle_p {
                            crackle_env = rng.signed() * (0.5 + 0.5 * rng.unit());
                        }
                        let v = crackle_env;
                        crackle_env *= (-dt / 0.0018).exp();
                        v
                    }
                    OscKind::Karplus | OscKind::Modal => 0.0,
                };
                *slot = w * eval_adsr(&layer.env, t, dur) * amp_lfo;
            }
        }
    }

    // Per-layer filters (with optional cutoff sweep + LFO)
    for fstage in &layer.filters {
        let mut bq = Biquad::default();
        let lfo_flt = layer.lfo.as_ref().filter(|l| l.target == LfoTarget::Filter);
        let static_flt = (fstage.freq_start - fstage.freq_end).abs() < 1e-3 && lfo_flt.is_none();
        if static_flt {
            bq.set_params(fstage.kind, sr_f, fstage.freq_start, fstage.q, fstage.gain_db);
        }
        for (i, s) in out.iter_mut().enumerate() {
            if !static_flt && (i & 15 == 0) {
                let u = i as f32 / n as f32;
                let mut cf = eval_sweep(fstage.freq_start, fstage.freq_end, u, fstage.exp_sweep);
                if let Some(lfo) = lfo_flt {
                    let lv = (TAU * lfo.rate_hz * (i as f32 * dt)).sin();
                    cf *= 1.0 + lv * lfo.depth.clamp(-0.8, 2.0);
                }
                bq.set_params(fstage.kind, sr_f, cf, fstage.q, fstage.gain_db);
            }
            *s = bq.tick(*s);
        }
    }

    // Per-layer distortion / wavefold / bitcrush
    if layer.dist > 0.01 {
        let drv = 1.0 + layer.dist.clamp(0.0, 40.0);
        let inv = 1.0 / drv.tanh().max(0.2);
        for s in out.iter_mut() {
            *s = (*s * drv).tanh() * inv;
        }
    }
    if layer.fold > 0.01 {
        for s in out.iter_mut() {
            *s = wavefold(*s, layer.fold);
        }
    }
    if layer.bitcrush_bits >= 1.0 || layer.bitcrush_rate > 1.0 {
        apply_bitcrush_mono(&mut out, layer.bitcrush_bits, layer.bitcrush_rate);
    }

    // Gentle 1.5ms fade-in/out to prevent clicks on hard cut layers
    let edge = ((sr_f * 0.0015) as usize).min(n / 4);
    for i in 0..edge {
        let g = i as f32 / edge.max(1) as f32;
        out[i] *= g;
        out[n - 1 - i] *= g;
    }

    out
}

fn apply_bitcrush_mono(buf: &mut [f32], bits: f32, rate_div: f32) {
    let steps = if bits >= 1.0 { 2.0f32.powf(bits.clamp(1.0, 16.0)) * 0.5 } else { 0.0 };
    let hold = rate_div.max(1.0).round() as usize;
    let mut held = 0.0f32;
    for (i, s) in buf.iter_mut().enumerate() {
        if i % hold == 0 {
            held = if steps > 0.0 {
                (*s * steps).round() / steps
            } else {
                *s
            };
        }
        *s = held;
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
            let mut bqs = vec![Biquad::default(); ch];
            let is_static = (fstage.freq_start - fstage.freq_end).abs() < 1e-3;
            if is_static {
                for b in &mut bqs {
                    b.set_params(fstage.kind, sr, fstage.freq_start, fstage.q, fstage.gain_db);
                }
            }
            for f in 0..frames {
                if !is_static && (f & 15 == 0) {
                    let cf = eval_sweep(fstage.freq_start, fstage.freq_end, f as f32 / frames as f32, fstage.exp_sweep);
                    for b in &mut bqs {
                        b.set_params(fstage.kind, sr, cf, fstage.q, fstage.gain_db);
                    }
                }
                for c in 0..ch {
                    let idx = f * ch + c;
                    buf.samples[idx] = bqs[c].tick(buf.samples[idx]);
                }
            }
        }
        MasterFx::Dist { drive, mix } => {
            let drv = 1.0 + drive.clamp(0.0, 40.0);
            let inv = 1.0 / drv.tanh().max(0.2);
            let m = mix.clamp(0.0, 1.0);
            for s in &mut buf.samples {
                let wet = (*s * drv).tanh() * inv;
                *s = *s * (1.0 - m) + wet * m;
            }
        }
        MasterFx::Fold { drive, mix } => {
            let m = mix.clamp(0.0, 1.0);
            for s in &mut buf.samples {
                let wet = wavefold(*s, *drive);
                *s = *s * (1.0 - m) + wet * m;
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
            let fb = feedback.clamp(0.0, 0.92);
            let m = mix.clamp(0.0, 1.0);
            let mut lines = vec![vec![0.0f32; dlen]; ch];
            let mut pos = 0usize;
            for f in 0..frames {
                for c in 0..ch {
                    let idx = f * ch + c;
                    let x = buf.samples[idx];
                    let tap = lines[c][pos];
                    lines[c][pos] = x + tap * fb;
                    buf.samples[idx] = x * (1.0 - m) + tap * m;
                }
                pos = (pos + 1) % dlen;
            }
        }
        MasterFx::Reverb { room, damp, mix } => {
            apply_schroeder_reverb(buf, room.clamp(0.05, 0.96), damp.clamp(0.05, 0.95), mix.clamp(0.0, 1.0));
        }
        MasterFx::Comp { thresh_db, ratio, attack_ms, release_ms, makeup_db } => {
            let thresh = 10.0f32.powf(thresh_db.clamp(-48.0, 0.0) / 20.0);
            let rat = ratio.max(1.0);
            let atk = (-1.0 / (attack_ms.max(0.2) * 0.001 * sr)).exp();
            let rel = (-1.0 / (release_ms.max(5.0) * 0.001 * sr)).exp();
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
            for s in &mut buf.samples {
                let a = s.abs();
                if a > ceil {
                    // Smooth soft-knee saturating limiter capped strictly <= ceil
                    let over = (a - ceil) / ceil.max(1e-4);
                    let shaped = ceil * (1.0 - 0.05 / (1.0 + over * 4.0));
                    *s = s.signum() * shaped.min(ceil);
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
                let g = f as f32 / fi.max(1) as f32;
                for c in 0..ch {
                    buf.samples[f * ch + c] *= g;
                }
            }
            for f in 0..fo {
                let g = f as f32 / fo.max(1) as f32;
                let rf = frames - 1 - f;
                for c in 0..ch {
                    buf.samples[rf * ch + c] *= g;
                }
            }
        }
    }
}

/// Lightweight 4-comb + 2-allpass Schroeder stereo reverb (0 external deps).
fn apply_schroeder_reverb(buf: &mut AudioBuffer, room: f32, damp: f32, mix: f32) {
    let sr = buf.sample_rate as f32;
    let ch = buf.channels as usize;
    let frames = buf.frames();
    let scale = sr / 44100.0;
    let base_combs = [1116usize, 1188, 1277, 1356];
    let base_aps = [556usize, 441];
    let fb = (0.68 + room * 0.27).min(0.95);
    let d1 = damp;
    let d2 = 1.0 - d1;

    for c in 0..ch {
        let spread = if c == 1 { 23 } else { 0 };
        let mut combs: Vec<(Vec<f32>, usize, f32)> = base_combs
            .iter()
            .map(|&l| {
                let len = (((l + spread) as f32) * scale).round().max(16.0) as usize;
                (vec![0.0f32; len], 0usize, 0.0f32)
            })
            .collect();
        let mut aps: Vec<(Vec<f32>, usize)> = base_aps
            .iter()
            .map(|&l| {
                let len = (((l + spread / 2) as f32) * scale).round().max(12.0) as usize;
                (vec![0.0f32; len], 0usize)
            })
            .collect();
        for f in 0..frames {
            let idx = f * ch + c;
            let x = buf.samples[idx];
            let mut acc = 0.0f32;
            for (line, pos, store) in &mut combs {
                let y = line[*pos];
                *store = y * d2 + *store * d1;
                line[*pos] = x + *store * fb;
                *pos = (*pos + 1) % line.len();
                acc += y;
            }
            let mut y = acc * 0.25;
            for (line, pos) in &mut aps {
                let buf_out = line[*pos];
                line[*pos] = y + buf_out * 0.5;
                y = buf_out - y * 0.5;
                *pos = (*pos + 1) % line.len();
            }
            buf.samples[idx] = x * (1.0 - mix) + y * mix;
        }
    }
}

/// Render an entire `SfxSpec` (all layers + master FX chain) to `AudioBuffer`.
pub fn render_sfx_spec(spec: &SfxSpec) -> AudioBuffer {
    let sr = spec.sample_rate.clamp(8000, 96000);
    let ch = spec.channels.clamp(1, 2);
    let mut max_end = spec.duration_s.clamp(0.01, 30.0);
    for l in &spec.layers {
        let ldur = l.dur.unwrap_or_else(|| (spec.duration_s - l.t0).max(0.02));
        max_end = max_end.max(l.t0 + ldur);
    }
    // Leave subtle reverb/delay tail headroom if master reverb/delay is present
    let has_tail = spec
        .master_fx
        .iter()
        .any(|fx| matches!(fx, MasterFx::Reverb { .. } | MasterFx::Delay { .. }));
    if has_tail {
        max_end = (max_end + 0.18).min(30.0);
    }
    let frames = ((max_end * sr as f32).ceil() as usize).max(1);
    let mut out = AudioBuffer::new(sr, ch, frames);

    for (li, layer) in spec.layers.iter().enumerate() {
        let mono = render_layer_mono(
            layer,
            sr,
            spec.duration_s,
            spec.seed.wrapping_add(li as u64 * 7919),
            spec.pitch_scale.clamp(0.1, 8.0),
        );
        let layer_buf = AudioBuffer {
            sample_rate: sr,
            channels: 1,
            samples: mono,
        };
        out.mix_in(&layer_buf, layer.t0, layer.gain, layer.pan);
    }

    for fx in &spec.master_fx {
        apply_master_fx(&mut out, fx);
    }
    out
}
