use serde::Serialize;
use std::f32::consts::TAU;

use super::dsp::apply_master_fx;
use super::{AudioBuffer, MasterFx};
use crate::textures::encode_png;

#[derive(Clone, Debug, Serialize)]
pub struct BandEnergy {
    pub sub_pct: f32,
    pub low_pct: f32,
    pub mid_pct: f32,
    pub high_pct: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct SfxAuditReport {
    pub ok: bool,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: usize,
    pub duration_s: f32,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub crest_factor_db: f32,
    pub clipping_samples: usize,
    pub dc_offset: f32,
    pub lead_silence_ms: f32,
    pub tail_silence_ms: f32,
    pub spectral_centroid_hz: f32,
    pub zero_crossing_rate: f32,
    pub stereo_balance_db: f32,
    pub loop_seam_delta: f32,
    pub band_energy: BandEnergy,
    pub issues: Vec<String>,
    pub hints: Vec<String>,
}

fn lin_to_db(v: f32) -> f32 {
    if v <= 1e-9 {
        -120.0
    } else {
        (20.0 * v.log10()).max(-120.0)
    }
}

/// Fast in-place radix-2 Cooley-Tukey FFT (`re.len() == im.len() == power of two`).
pub(super) fn fft_radix2(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    if n <= 1 {
        return;
    }
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = -TAU / len as f32;
        let (w_sin, w_cos) = ang.sin_cos();
        let mut i = 0;
        while i < n {
            let mut wr = 1.0f32;
            let mut wi = 0.0f32;
            for k in 0..half {
                let u_r = re[i + k];
                let u_i = im[i + k];
                let t_r = wr * re[i + k + half] - wi * im[i + k + half];
                let t_i = wr * im[i + k + half] + wi * re[i + k + half];
                re[i + k] = u_r + t_r;
                im[i + k] = u_i + t_i;
                re[i + k + half] = u_r - t_r;
                im[i + k + half] = u_i - t_i;
                let nwr = wr * w_cos - wi * w_sin;
                wi = wr * w_sin + wi * w_cos;
                wr = nwr;
            }
            i += len;
        }
        len <<= 1;
    }
}

fn to_mono(buf: &AudioBuffer) -> Vec<f32> {
    let ch = buf.channels.max(1) as usize;
    let frames = buf.frames();
    let mut m = Vec::with_capacity(frames);
    if ch == 1 {
        m.extend_from_slice(&buf.samples);
    } else {
        for f in 0..frames {
            m.push(0.5 * (buf.samples[f * ch] + buf.samples[f * ch + 1]));
        }
    }
    m
}

/// Numeric Audio QA (<5 ms): clipping, loudness, DC offset, silence padding, spectral balance & actionable hints.
pub fn audit_sfx_buffer(buf: &AudioBuffer) -> SfxAuditReport {
    let frames = buf.frames();
    let ch = buf.channels.max(1) as usize;
    let sr = buf.sample_rate.max(1);
    let dur = buf.duration_s();

    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut sum_dc = 0.0f64;
    let mut clipping_samples = 0usize;
    let mut sum_l_sq = 0.0f64;
    let mut sum_r_sq = 0.0f64;

    for f in 0..frames {
        for c in 0..ch {
            let s = buf.samples[f * ch + c];
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            if a >= 0.9995 {
                clipping_samples += 1;
            }
            sum_sq += (s as f64) * (s as f64);
            sum_dc += s as f64;
            if ch == 2 {
                if c == 0 {
                    sum_l_sq += (s as f64) * (s as f64);
                } else {
                    sum_r_sq += (s as f64) * (s as f64);
                }
            }
        }
    }

    let n_total = buf.samples.len().max(1) as f64;
    let rms = (sum_sq / n_total).sqrt() as f32;
    let dc_offset = (sum_dc / n_total) as f32;
    let peak_dbfs = lin_to_db(peak);
    let rms_dbfs = lin_to_db(rms);
    let crest_factor_db = (peak_dbfs - rms_dbfs).max(0.0);

    let stereo_balance_db = if ch == 2 && sum_l_sq > 1e-12 && sum_r_sq > 1e-12 {
        (10.0 * (sum_r_sq / sum_l_sq).log10()) as f32
    } else {
        0.0
    };

    // Lead / tail silence detection (-50 dBFS threshold)
    let sil_thr = 0.00316f32;
    let mut first_active = frames;
    let mut last_active = 0usize;
    for f in 0..frames {
        let mut p = 0.0f32;
        for c in 0..ch {
            p = p.max(buf.samples[f * ch + c].abs());
        }
        if p >= sil_thr {
            if first_active == frames {
                first_active = f;
            }
            last_active = f;
        }
    }
    let lead_silence_ms = if first_active < frames {
        (first_active as f32 / sr as f32) * 1000.0
    } else {
        dur * 1000.0
    };
    let tail_silence_ms = if first_active < frames {
        ((frames - 1 - last_active) as f32 / sr as f32) * 1000.0
    } else {
        dur * 1000.0
    };

    // Mono zero-crossing rate & multi-window FFT spectral analysis
    let mono = to_mono(buf);
    let mut zc = 0usize;
    for w in mono.windows(2) {
        if (w[0] >= 0.0 && w[1] < 0.0) || (w[0] < 0.0 && w[1] >= 0.0) {
            zc += 1;
        }
    }
    let zero_crossing_rate = if mono.len() > 1 {
        zc as f32 / (mono.len() - 1) as f32
    } else {
        0.0
    };

    let fft_n = 1024usize;
    let hop = 512usize;
    let mut re = vec![0.0f32; fft_n];
    let mut im = vec![0.0f32; fft_n];
    let mut sub_e = 0.0f64;
    let mut low_e = 0.0f64;
    let mut mid_e = 0.0f64;
    let mut high_e = 0.0f64;
    let mut cent_num = 0.0f64;
    let mut cent_den = 0.0f64;

    let win_count = if mono.len() <= fft_n { 1 } else { ((mono.len() - fft_n) / hop + 1).min(64) };
    let stride = if win_count <= 1 {
        0
    } else {
        (mono.len().saturating_sub(fft_n)) / (win_count - 1).max(1)
    };
    for wi in 0..win_count {
        let start = wi * stride;
        for k in 0..fft_n {
            let s = mono.get(start + k).copied().unwrap_or(0.0);
            let hann = 0.5 * (1.0 - (TAU * k as f32 / fft_n as f32).cos());
            re[k] = s * hann;
            im[k] = 0.0;
        }
        fft_radix2(&mut re, &mut im);
        for k in 1..(fft_n / 2) {
            let mag2 = (re[k] as f64) * (re[k] as f64) + (im[k] as f64) * (im[k] as f64);
            let freq = (k as f64) * (sr as f64) / (fft_n as f64);
            cent_num += freq * mag2;
            cent_den += mag2;
            if freq < 80.0 {
                sub_e += mag2;
            } else if freq < 300.0 {
                low_e += mag2;
            } else if freq < 3000.0 {
                mid_e += mag2;
            } else {
                high_e += mag2;
            }
        }
    }
    let tot_e = (sub_e + low_e + mid_e + high_e).max(1e-12);
    let band_energy = BandEnergy {
        sub_pct: ((sub_e / tot_e) * 1000.0).round() as f32 / 10.0,
        low_pct: ((low_e / tot_e) * 1000.0).round() as f32 / 10.0,
        mid_pct: ((mid_e / tot_e) * 1000.0).round() as f32 / 10.0,
        high_pct: ((high_e / tot_e) * 1000.0).round() as f32 / 10.0,
    };
    let spectral_centroid_hz = if cent_den > 1e-12 {
        (cent_num / cent_den) as f32
    } else {
        0.0
    };

    let mut issues = Vec::new();
    let mut hints = Vec::new();

    if peak < 1e-4 {
        issues.push("Audio buffer is silent (peak < -80 dBFS)".into());
        hints.push("Check layer gain, envelope durations, and filter cutoffs".into());
    }
    if clipping_samples > 0 {
        issues.push(format!("Digital clipping detected ({} samples >= 0 dBFS)", clipping_samples));
        hints.push("Add `limiter -0.5 | norm -1.0` or pass `--autofix`".into());
    }
    if dc_offset.abs() > 0.015 {
        issues.push(format!("DC offset too high ({:.4})", dc_offset));
        hints.push("Add `dc` master FX or pass `--autofix`".into());
    }
    if peak >= 1e-4 && peak_dbfs < -18.0 {
        issues.push(format!("Signal very quiet (peak {:.1} dBFS)", peak_dbfs));
        hints.push("Add `norm -1.0` or increase layer gain".into());
    }
    if lead_silence_ms > 80.0 && dur < 5.0 {
        issues.push(format!("Excessive leading silence ({:.1} ms) adds gameplay latency", lead_silence_ms));
        hints.push("Add `trim -55,5` or pass `--autofix`".into());
    }

    let mut loop_seam_delta = 0.0f32;
    if frames >= 2 {
        for c in 0..ch {
            let d = (buf.samples[c] - buf.samples[(frames - 1) * ch + c]).abs();
            if d > loop_seam_delta {
                loop_seam_delta = d;
            }
        }
    }

    let r1 = |v: f32| (v * 10.0).round() / 10.0;
    SfxAuditReport {
        ok: issues.is_empty(),
        sample_rate: sr,
        channels: buf.channels,
        frames,
        duration_s: (dur * 1000.0).round() / 1000.0,
        peak_dbfs: r1(peak_dbfs),
        rms_dbfs: r1(rms_dbfs),
        crest_factor_db: r1(crest_factor_db),
        clipping_samples,
        dc_offset: (dc_offset * 10000.0).round() / 10000.0,
        lead_silence_ms: r1(lead_silence_ms),
        tail_silence_ms: r1(tail_silence_ms),
        spectral_centroid_hz: spectral_centroid_hz.round(),
        zero_crossing_rate: (zero_crossing_rate * 1000.0).round() / 1000.0,
        stereo_balance_db: r1(stereo_balance_db),
        loop_seam_delta: (loop_seam_delta * 1_000_000.0).round() / 1_000_000.0,
        band_energy,
        issues,
        hints,
    }
}

/// Automatically repair DC offset, excessive lead/tail silence, clipping, and quiet loudness.
pub fn autofix_sfx_buffer(buf: &mut AudioBuffer) -> Vec<String> {
    let mut actions = Vec::new();
    let rep = audit_sfx_buffer(buf);
    let is_seamless_loop = rep.duration_s >= 4.0 && rep.loop_seam_delta < 0.001 && rep.lead_silence_ms < 25.0;
    if rep.dc_offset.abs() > 0.005 {
        apply_master_fx(buf, &MasterFx::DcBlock);
        actions.push("Applied 20Hz DC blocker".into());
    }
    if !is_seamless_loop && (rep.lead_silence_ms > 40.0 || rep.tail_silence_ms > 300.0) {
        apply_master_fx(buf, &MasterFx::Trim { thresh_db: -55.0, pad_ms: 8.0 });
        apply_master_fx(buf, &MasterFx::Fade { in_ms: 2.0, out_ms: 10.0 });
        actions.push("Trimmed excess silence and applied click-free 2ms/10ms edge fades".into());
    }
    let rep2 = audit_sfx_buffer(buf);
    if rep2.clipping_samples > 0 || rep2.peak_dbfs > -0.5 || (rep2.peak_dbfs > -80.0 && rep2.peak_dbfs < -14.0) {
        apply_master_fx(buf, &MasterFx::Limiter { ceiling_db: -0.6 });
        apply_master_fx(buf, &MasterFx::Normalize { target_db: -1.0 });
        actions.push("Applied soft-knee limiter (-0.6 dBFS) and normalized peak to -1.0 dBFS".into());
    }
    actions
}

fn inferno_rgb(t: f32) -> [u8; 3] {
    let u = t.clamp(0.0, 1.0);
    let stops: [(f32, [f32; 3]); 5] = [
        (0.00, [8.0, 7.0, 22.0]),
        (0.28, [86.0, 18.0, 110.0]),
        (0.55, [196.0, 58.0, 72.0]),
        (0.80, [246.0, 148.0, 32.0]),
        (1.00, [252.0, 250.0, 168.0]),
    ];
    for w in stops.windows(2) {
        if u <= w[1].0 {
            let f = ((u - w[0].0) / (w[1].0 - w[0].0).max(1e-5)).clamp(0.0, 1.0);
            return [
                (w[0].1[0] + (w[1].1[0] - w[0].1[0]) * f) as u8,
                (w[0].1[1] + (w[1].1[1] - w[0].1[1]) * f) as u8,
                (w[0].1[2] + (w[1].1[2] - w[0].1[2]) * f) as u8,
            ];
        }
    }
    [252, 250, 168]
}

/// Render a crisp dual-panel Waveform + Log-Frequency STFT Spectrogram PNG (pure Rust, 0 external deps).
pub fn render_spectrogram_png(buf: &AudioBuffer, width: u32, height: u32) -> Vec<u8> {
    let w = width.clamp(256, 1920) as usize;
    let h = height.clamp(160, 1080) as usize;
    let mut rgba = vec![0u8; w * h * 4];
    for px in rgba.chunks_exact_mut(4) {
        px[0] = 10;
        px[1] = 12;
        px[2] = 20;
        px[3] = 255;
    }

    let mono = to_mono(buf);
    let n_frames = mono.len().max(1);
    let wave_h = (h as f32 * 0.34).round() as usize;
    let spec_y0 = wave_h + 8;
    let spec_h = h.saturating_sub(spec_y0 + 4).max(32);

    let set_px = |rgba: &mut [u8], x: usize, y: usize, r: u8, g: u8, b: u8| {
        if x < w && y < h {
            let i = (y * w + x) * 4;
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 255;
        }
    };

    // 1. Waveform top panel with center axis & +/-0.5 guides
    let mid_y = wave_h / 2;
    for x in 0..w {
        set_px(&mut rgba, x, mid_y, 44, 52, 72);
        set_px(&mut rgba, x, wave_h / 4, 24, 30, 44);
        set_px(&mut rgba, x, (wave_h * 3) / 4, 24, 30, 44);
        let s0 = (x * n_frames) / w;
        let s1 = (((x + 1) * n_frames) / w).max(s0 + 1).min(n_frames);
        let mut mn = 0.0f32;
        let mut mx = 0.0f32;
        for &v in &mono[s0..s1] {
            mn = mn.min(v);
            mx = mx.max(v);
        }
        let y_top = ((1.0 - mx.clamp(-1.0, 1.0)) * 0.5 * (wave_h - 4) as f32).round() as usize + 2;
        let y_bot = ((1.0 - mn.clamp(-1.0, 1.0)) * 0.5 * (wave_h - 4) as f32).round() as usize + 2;
        let clipped = mx.abs() >= 0.995 || mn.abs() >= 0.995;
        let (r, g, b) = if clipped { (248, 82, 82) } else { (56, 210, 248) };
        for y in y_top.min(y_bot)..=y_top.max(y_bot).min(wave_h - 1) {
            set_px(&mut rgba, x, y, r, g, b);
        }
    }

    // Divider line
    for x in 0..w {
        set_px(&mut rgba, x, wave_h + 3, 72, 82, 112);
    }

    // 2. Log-frequency STFT Spectrogram bottom panel (512-pt Hann FFT per column)
    let fft_n = 512usize;
    let sr = buf.sample_rate.max(8000) as f32;
    let f_min = 40.0f32;
    let f_max = (sr * 0.48).max(2000.0);
    let log_ratio = (f_max / f_min).ln();
    let mut re = vec![0.0f32; fft_n];
    let mut im = vec![0.0f32; fft_n];
    let mut mag_db = vec![-90.0f32; fft_n / 2];

    for x in 0..w {
        let center = (x * n_frames) / w;
        let start = center.saturating_sub(fft_n / 2);
        for k in 0..fft_n {
            let s = mono.get(start + k).copied().unwrap_or(0.0);
            let hann = 0.5 * (1.0 - (TAU * k as f32 / fft_n as f32).cos());
            re[k] = s * hann;
            im[k] = 0.0;
        }
        fft_radix2(&mut re, &mut im);
        for k in 0..(fft_n / 2) {
            let m = (re[k] * re[k] + im[k] * im[k]).sqrt() / (fft_n as f32 * 0.25);
            mag_db[k] = lin_to_db(m);
        }
        for sy in 0..spec_h {
            let u = 1.0 - (sy as f32 / (spec_h - 1).max(1) as f32);
            let freq = f_min * (u * log_ratio).exp();
            let bin = ((freq * fft_n as f32) / sr).clamp(1.0, (fft_n / 2 - 2) as f32);
            let b0 = bin.floor() as usize;
            let frac = bin - b0 as f32;
            let db = mag_db[b0] * (1.0 - frac) + mag_db[b0 + 1] * frac;
            let norm = ((db + 78.0) / 72.0).clamp(0.0, 1.0);
            let rgb = inferno_rgb(norm);
            set_px(&mut rgba, x, spec_y0 + sy, rgb[0], rgb[1], rgb[2]);
        }
    }

    // Subtle frequency guide lines at 100Hz, 1kHz, 5kHz
    for &gf in &[100.0f32, 1000.0, 5000.0] {
        if gf > f_min && gf < f_max {
            let u = (gf / f_min).ln() / log_ratio;
            let sy = ((1.0 - u) * (spec_h - 1) as f32).round() as usize;
            let y = spec_y0 + sy;
            for x in (0..w).step_by(4) {
                set_px(&mut rgba, x, y, 160, 175, 210);
            }
        }
    }

    encode_png(w as u32, h as u32, &rgba)
}
