use super::AudioBuffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavBitDepth {
    Pcm16,
    Pcm24,
}

/// Encode an `AudioBuffer` as standard RIFF PCM `.wav` bytes (16-bit or 24-bit).
pub fn encode_wav(buf: &AudioBuffer, depth: WavBitDepth) -> Vec<u8> {
    let ch = buf.channels.clamp(1, 2);
    let sr = buf.sample_rate.clamp(8000, 96000);
    let bps: u16 = match depth {
        WavBitDepth::Pcm16 => 2,
        WavBitDepth::Pcm24 => 3,
    };
    let bits_per_sample = bps * 8;
    let block_align = ch * bps;
    let byte_rate = sr * block_align as u32;
    let data_bytes = (buf.samples.len() as u32).saturating_mul(bps as u32);
    let riff_size = 36u32.saturating_add(data_bytes);

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // AudioFormat = 1 (PCM)
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    match depth {
        WavBitDepth::Pcm16 => {
            for &s in &buf.samples {
                let c = s.clamp(-1.0, 1.0);
                let v = (c * 32767.0).round() as i16;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        WavBitDepth::Pcm24 => {
            for &s in &buf.samples {
                let c = s.clamp(-1.0, 1.0);
                let v = (c * 8_388_607.0).round() as i32;
                let b = v.to_le_bytes();
                out.extend_from_slice(&b[0..3]);
            }
        }
    }
    out
}

/// Decode standard RIFF `.wav` bytes (PCM 8/16/24/32-bit or IEEE float32) into `AudioBuffer`.
pub fn decode_wav(bytes: &[u8]) -> Result<AudioBuffer, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid WAV header (expected RIFF/WAVE)".into());
    }
    let mut off = 12usize;
    let mut audio_fmt = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while off + 8 <= bytes.len() {
        let id = &bytes[off..off + 4];
        let sz = u32::from_le_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]]) as usize;
        off += 8;
        if off + sz > bytes.len() {
            // Tolerate truncated data chunk by clamping to EOF
            if id == b"data" {
                data_slice = Some(&bytes[off..]);
            }
            break;
        }
        let chunk = &bytes[off..off + sz];
        if id == b"fmt " && sz >= 16 {
            audio_fmt = u16::from_le_bytes([chunk[0], chunk[1]]);
            channels = u16::from_le_bytes([chunk[2], chunk[3]]);
            sample_rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            bits_per_sample = u16::from_le_bytes([chunk[14], chunk[15]]);
        } else if id == b"data" {
            data_slice = Some(chunk);
        }
        off += sz + (sz & 1); // RIFF word alignment
    }

    let raw = data_slice.ok_or("WAV missing data chunk")?;
    if channels == 0 || sample_rate == 0 {
        return Err("WAV missing valid fmt chunk".into());
    }

    let mut samples = Vec::new();
    match (audio_fmt, bits_per_sample) {
        (1, 8) => {
            samples.reserve(raw.len());
            for &b in raw {
                samples.push((b as f32 - 128.0) / 128.0);
            }
        }
        (1, 16) => {
            samples.reserve(raw.len() / 2);
            for ch in raw.chunks_exact(2) {
                let v = i16::from_le_bytes([ch[0], ch[1]]);
                samples.push(v as f32 / 32768.0);
            }
        }
        (1, 24) => {
            samples.reserve(raw.len() / 3);
            for ch in raw.chunks_exact(3) {
                let sign = if ch[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                let v = i32::from_le_bytes([ch[0], ch[1], ch[2], sign]);
                samples.push(v as f32 / 8_388_608.0);
            }
        }
        (1, 32) => {
            samples.reserve(raw.len() / 4);
            for ch in raw.chunks_exact(4) {
                let v = i32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
                samples.push(v as f32 / 2_147_483_648.0);
            }
        }
        (3, 32) => {
            samples.reserve(raw.len() / 4);
            for ch in raw.chunks_exact(4) {
                samples.push(f32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]));
            }
        }
        _ => {
            return Err(format!(
                "Unsupported WAV format={} bits={}",
                audio_fmt, bits_per_sample
            ));
        }
    }

    // Downmix >2 channels to stereo cleanly if encountered
    if channels > 2 {
        let ch_n = channels as usize;
        let frames = samples.len() / ch_n;
        let mut stereo = Vec::with_capacity(frames * 2);
        for f in 0..frames {
            stereo.push(samples[f * ch_n]);
            stereo.push(samples[f * ch_n + 1]);
        }
        return Ok(AudioBuffer {
            sample_rate,
            channels: 2,
            samples: stereo,
        });
    }

    Ok(AudioBuffer {
        sample_rate,
        channels,
        samples,
    })
}
