//! Pure-Rust, zero-dependency RIFF AVI 1.0 muxer for MJPEG video + synchronized PCM 16-bit WAV audio.
//! Generates standard interleaved `00dc` (MJPG) + `01wb` (PCM) streams with `idx1` seek index table.

use crate::sfx::AudioBuffer;

fn write_chunk(dst: &mut Vec<u8>, fourcc: &[u8; 4], payload: &[u8]) {
    dst.extend_from_slice(fourcc);
    dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    dst.extend_from_slice(payload);
    if (payload.len() & 1) != 0 {
        dst.push(0);
    }
}

fn build_list(list_type: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(list_type);
    out.extend_from_slice(body);
    if (out.len() & 1) != 0 {
        out.push(0);
    }
    out
}

fn audio_buffer_to_pcm16_le(audio: &AudioBuffer, target_samples: usize) -> Vec<u8> {
    let ch = audio.channels.clamp(1, 2) as usize;
    let total_vals = target_samples * ch;
    let mut out = Vec::with_capacity(total_vals * 2);
    for i in 0..total_vals {
        let s = audio.samples.get(i).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
        let q = (s * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

/// Mux MJPEG frames and optional synchronized `AudioBuffer` into a compliant RIFF AVI 1.0 container.
pub fn mux_mjpeg_avi(
    frames_jpeg: &[Vec<u8>],
    width: u32,
    height: u32,
    fps: u32,
    audio: Option<&AudioBuffer>,
) -> Vec<u8> {
    let fps = fps.clamp(1, 120);
    let n_frames = frames_jpeg.len() as u32;
    let us_per_frame = (1_000_000u32 / fps).max(1);
    let max_frame_bytes = frames_jpeg.iter().map(|f| f.len() as u32).max().unwrap_or(width * height * 3);
    let has_audio = audio.map(|a| a.sample_rate > 0 && a.channels > 0 && !a.samples.is_empty()).unwrap_or(false);
    let num_streams = if has_audio { 2u32 } else { 1u32 };

    // Prepare synchronized PCM 16-bit audio track matching exact video duration
    let (pcm_bytes, aud_sr, aud_ch, aud_block_align, aud_total_frames) = if let Some(ab) = audio.filter(|_| has_audio) {
        let sr = ab.sample_rate.clamp(8000, 96000);
        let ch = ab.channels.clamp(1, 2);
        let block_align = ch * 2;
        let vid_dur_s = n_frames as f64 / fps as f64;
        let target_frames = ((vid_dur_s * sr as f64).round() as usize).max(ab.frames());
        let pcm = audio_buffer_to_pcm16_le(ab, target_frames);
        (pcm, sr, ch, block_align, target_frames as u32)
    } else {
        (Vec::new(), 48000, 2, 4, 0)
    };

    // 1. MainAVIHeader (`avih`, 56 bytes)
    let mut avih = Vec::with_capacity(56);
    avih.extend_from_slice(&us_per_frame.to_le_bytes());
    avih.extend_from_slice(&(max_frame_bytes.saturating_mul(fps)).to_le_bytes()); // dwMaxBytesPerSec
    avih.extend_from_slice(&0u32.to_le_bytes()); // dwPaddingGranularity
    let flags: u32 = 0x0000_0010 | 0x0000_0100; // AVIF_HASINDEX | AVIF_ISINTERLEAVED
    avih.extend_from_slice(&flags.to_le_bytes());
    avih.extend_from_slice(&n_frames.to_le_bytes());
    avih.extend_from_slice(&0u32.to_le_bytes()); // dwInitialFrames
    avih.extend_from_slice(&num_streams.to_le_bytes());
    avih.extend_from_slice(&max_frame_bytes.to_le_bytes());
    avih.extend_from_slice(&width.to_le_bytes());
    avih.extend_from_slice(&height.to_le_bytes());
    avih.extend_from_slice(&[0u8; 16]); // dwReserved[4]

    // 2. Video Stream List (`strl`)
    let mut v_strh = Vec::with_capacity(56);
    v_strh.extend_from_slice(b"vids");
    v_strh.extend_from_slice(b"MJPG");
    v_strh.extend_from_slice(&0u32.to_le_bytes()); // dwFlags
    v_strh.extend_from_slice(&0u16.to_le_bytes()); // wPriority
    v_strh.extend_from_slice(&0u16.to_le_bytes()); // wLanguage
    v_strh.extend_from_slice(&0u32.to_le_bytes()); // dwInitialFrames
    v_strh.extend_from_slice(&1u32.to_le_bytes()); // dwScale
    v_strh.extend_from_slice(&fps.to_le_bytes()); // dwRate
    v_strh.extend_from_slice(&0u32.to_le_bytes()); // dwStart
    v_strh.extend_from_slice(&n_frames.to_le_bytes()); // dwLength
    v_strh.extend_from_slice(&max_frame_bytes.to_le_bytes()); // dwSuggestedBufferSize
    v_strh.extend_from_slice(&10000u32.to_le_bytes()); // dwQuality
    v_strh.extend_from_slice(&0u32.to_le_bytes()); // dwSampleSize
    v_strh.extend_from_slice(&0i16.to_le_bytes()); // rcFrame.left
    v_strh.extend_from_slice(&0i16.to_le_bytes()); // rcFrame.top
    v_strh.extend_from_slice(&(width as i16).to_le_bytes());
    v_strh.extend_from_slice(&(height as i16).to_le_bytes());

    let mut v_strf = Vec::with_capacity(40);
    v_strf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    v_strf.extend_from_slice(&(width as i32).to_le_bytes());
    v_strf.extend_from_slice(&(height as i32).to_le_bytes());
    v_strf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    v_strf.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
    v_strf.extend_from_slice(b"MJPG"); // biCompression
    v_strf.extend_from_slice(&(width * height * 3).to_le_bytes()); // biSizeImage
    v_strf.extend_from_slice(&0i32.to_le_bytes());
    v_strf.extend_from_slice(&0i32.to_le_bytes());
    v_strf.extend_from_slice(&0u32.to_le_bytes());
    v_strf.extend_from_slice(&0u32.to_le_bytes());

    let mut v_strl_body = Vec::with_capacity(128);
    write_chunk(&mut v_strl_body, b"strh", &v_strh);
    write_chunk(&mut v_strl_body, b"strf", &v_strf);
    let v_strl = build_list(b"strl", &v_strl_body);

    // 3. Optional Audio Stream List (`strl` for PCM 16-bit WAV)
    let a_strl = if has_audio {
        let byte_rate = aud_sr * aud_block_align as u32;
        let sug_buf = (byte_rate / fps).max(aud_block_align as u32 * 256);
        let mut a_strh = Vec::with_capacity(56);
        a_strh.extend_from_slice(b"auds");
        a_strh.extend_from_slice(&0u32.to_le_bytes()); // fccHandler = 0 for PCM
        a_strh.extend_from_slice(&0u32.to_le_bytes());
        a_strh.extend_from_slice(&0u16.to_le_bytes());
        a_strh.extend_from_slice(&0u16.to_le_bytes());
        a_strh.extend_from_slice(&0u32.to_le_bytes());
        a_strh.extend_from_slice(&(aud_block_align as u32).to_le_bytes()); // dwScale
        a_strh.extend_from_slice(&byte_rate.to_le_bytes()); // dwRate
        a_strh.extend_from_slice(&0u32.to_le_bytes());
        a_strh.extend_from_slice(&aud_total_frames.to_le_bytes()); // dwLength (samples)
        a_strh.extend_from_slice(&sug_buf.to_le_bytes());
        a_strh.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        a_strh.extend_from_slice(&(aud_block_align as u32).to_le_bytes()); // dwSampleSize
        a_strh.extend_from_slice(&[0u8; 8]); // rcFrame

        let mut a_strf = Vec::with_capacity(18);
        a_strf.extend_from_slice(&1u16.to_le_bytes()); // WAVE_FORMAT_PCM
        a_strf.extend_from_slice(&aud_ch.to_le_bytes());
        a_strf.extend_from_slice(&aud_sr.to_le_bytes());
        a_strf.extend_from_slice(&byte_rate.to_le_bytes());
        a_strf.extend_from_slice(&aud_block_align.to_le_bytes());
        a_strf.extend_from_slice(&16u16.to_le_bytes()); // wBitsPerSample
        a_strf.extend_from_slice(&0u16.to_le_bytes()); // cbSize

        let mut a_body = Vec::with_capacity(112);
        write_chunk(&mut a_body, b"strh", &a_strh);
        write_chunk(&mut a_body, b"strf", &a_strf);
        Some(build_list(b"strl", &a_body))
    } else {
        None
    };

    let mut hdrl_body = Vec::with_capacity(320);
    write_chunk(&mut hdrl_body, b"avih", &avih);
    hdrl_body.extend_from_slice(&v_strl);
    if let Some(ref ast) = a_strl {
        hdrl_body.extend_from_slice(ast);
    }
    let hdrl = build_list(b"hdrl", &hdrl_body);

    // 4. `movi` list (interleaved `00dc` video + `01wb` audio) + `idx1` table
    let est_movi: usize = frames_jpeg.iter().map(|f| f.len() + 10).sum::<usize>() + pcm_bytes.len() + 64;
    let mut movi_body = Vec::with_capacity(est_movi);
    let mut idx1_body = Vec::with_capacity((frames_jpeg.len() * if has_audio { 32 } else { 16 }) + 32);

    let mut aud_cursor_frames = 0usize;
    let block_sz = aud_block_align as usize;
    let total_aud_f = aud_total_frames as usize;

    for (fi, jpg) in frames_jpeg.iter().enumerate() {
        let v_off = (movi_body.len() + 4) as u32; // offset relative to start of `movi` type tag
        write_chunk(&mut movi_body, b"00dc", jpg);
        idx1_body.extend_from_slice(b"00dc");
        idx1_body.extend_from_slice(&0x0000_0010u32.to_le_bytes()); // AVIIF_KEYFRAME
        idx1_body.extend_from_slice(&v_off.to_le_bytes());
        idx1_body.extend_from_slice(&(jpg.len() as u32).to_le_bytes());

        if has_audio && aud_cursor_frames < total_aud_f {
            let target_end = if fi + 1 == frames_jpeg.len() {
                total_aud_f
            } else {
                (((fi + 1) as f64 / fps as f64) * aud_sr as f64).round() as usize
            }
            .min(total_aud_f);
            if target_end > aud_cursor_frames {
                let b0 = aud_cursor_frames * block_sz;
                let b1 = (target_end * block_sz).min(pcm_bytes.len());
                if b1 > b0 {
                    let slice = &pcm_bytes[b0..b1];
                    let a_off = (movi_body.len() + 4) as u32;
                    write_chunk(&mut movi_body, b"01wb", slice);
                    idx1_body.extend_from_slice(b"01wb");
                    idx1_body.extend_from_slice(&0x0000_0010u32.to_le_bytes());
                    idx1_body.extend_from_slice(&a_off.to_le_bytes());
                    idx1_body.extend_from_slice(&(slice.len() as u32).to_le_bytes());
                }
                aud_cursor_frames = target_end;
            }
        }
    }

    let movi = build_list(b"movi", &movi_body);
    let mut riff_body = Vec::with_capacity(hdrl.len() + movi.len() + idx1_body.len() + 24);
    riff_body.extend_from_slice(&hdrl);
    riff_body.extend_from_slice(&movi);
    write_chunk(&mut riff_body, b"idx1", &idx1_body);

    let mut avi = Vec::with_capacity(riff_body.len() + 12);
    avi.extend_from_slice(b"RIFF");
    avi.extend_from_slice(&((riff_body.len() + 4) as u32).to_le_bytes());
    avi.extend_from_slice(b"AVI ");
    avi.extend_from_slice(&riff_body);
    avi
}
