// Clean-room MIT Pure-Rust JPEG Decoder (Baseline SOF0, Extended SOF1, Progressive SOF2)
// Supports 1/3/4 components, 4:4:4 / 4:2:2 / 4:2:0 subsampling, DRI/RST markers, 0 extra crates.

const ZIGZAG: [usize; 64] = [
     0,  1,  8, 16,  9,  2,  3, 10,
    17, 24, 32, 25, 18, 11,  4,  5,
    12, 19, 26, 33, 40, 48, 41, 34,
    27, 20, 13,  6,  7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36,
    29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46,
    53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Clone, Default)]
struct HuffTable {
    max_code: [i32; 17],
    min_code: [i32; 17],
    val_ptr: [usize; 17],
    values: Vec<u8>,
    valid: bool,
}

impl HuffTable {
    fn build(counts: &[u8; 16], values: Vec<u8>) -> Self {
        let mut t = Self {
            max_code: [-1; 17],
            min_code: [0; 17],
            val_ptr: [0; 17],
            values,
            valid: true,
        };
        let mut code = 0i32;
        let mut k = 0usize;
        for bits in 1..=16 {
            let cnt = counts[bits - 1] as usize;
            if cnt > 0 {
                t.val_ptr[bits] = k;
                t.min_code[bits] = code;
                code += cnt as i32;
                t.max_code[bits] = code - 1;
                k += cnt;
            }
            code <<= 1;
        }
        t
    }
}

#[derive(Clone)]
struct CompInfo {
    id: u8,
    h: usize,
    v: usize,
    tq: usize,
    td: usize,
    ta: usize,
    dc_pred: i32,
    blocks_w: usize,
    blocks_h: usize,
    coeffs: Vec<[i32; 64]>,
    pixels: Vec<u8>,
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    bits: u8,
    marker: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos, buf: 0, bits: 0, marker: 0 }
    }

    #[inline]
    fn fill(&mut self) {
        while self.bits <= 24 {
            if self.marker != 0 || self.pos >= self.data.len() {
                self.buf <<= 8;
                self.bits += 8;
                continue;
            }
            let b = self.data[self.pos];
            self.pos += 1;
            if b == 0xFF {
                let mut nb = 0xFF;
                while nb == 0xFF && self.pos < self.data.len() {
                    nb = self.data[self.pos];
                    self.pos += 1;
                }
                if nb == 0x00 {
                    self.buf = (self.buf << 8) | 0xFF;
                    self.bits += 8;
                } else {
                    self.marker = nb;
                    self.buf <<= 8;
                    self.bits += 8;
                }
            } else {
                self.buf = (self.buf << 8) | (b as u32);
                self.bits += 8;
            }
        }
    }

    #[inline]
    fn get_bits(&mut self, n: u8) -> u32 {
        if n == 0 { return 0; }
        if self.bits < n { self.fill(); }
        let shift = self.bits - n;
        let v = (self.buf >> shift) & ((1u32 << n) - 1);
        self.bits -= n;
        v
    }

    #[inline]
    fn get_bit(&mut self) -> u32 {
        self.get_bits(1)
    }

    #[inline]
    fn decode_huff(&mut self, ht: &HuffTable) -> Option<u8> {
        if !ht.valid { return None; }
        let mut code = 0i32;
        for bits in 1..=16 {
            code = (code << 1) | (self.get_bit() as i32);
            if code <= ht.max_code[bits] {
                let idx = ht.val_ptr[bits] + (code - ht.min_code[bits]) as usize;
                return ht.values.get(idx).copied();
            }
        }
        None
    }

    #[inline]
    fn receive_extend(&mut self, n: u8) -> i32 {
        if n == 0 { return 0; }
        let v = self.get_bits(n) as i32;
        let vt = 1i32 << (n - 1);
        if v < vt { v - ((1i32 << n) - 1) } else { v }
    }

    fn consume_restart(&mut self) {
        self.buf = 0;
        self.bits = 0;
        if (0xD0..=0xD7).contains(&self.marker) {
            self.marker = 0;
            return;
        }
        while self.pos + 1 < self.data.len() {
            if self.data[self.pos] == 0xFF {
                let nb = self.data[self.pos + 1];
                if (0xD0..=0xD7).contains(&nb) {
                    self.pos += 2;
                    self.marker = 0;
                    return;
                } else if nb != 0x00 && nb != 0xFF {
                    self.marker = nb;
                    self.pos += 2;
                    return;
                }
            }
            self.pos += 1;
        }
    }

    fn end_scan_pos(&self) -> usize {
        if self.marker != 0 && self.pos >= 2 {
            self.pos - 2
        } else {
            self.pos
        }
    }
}

fn idct_8x8(block: &[i32; 64], qt: &[u16; 64], out: &mut [u8], stride: usize, ox: usize, oy: usize) {
    // Separable exact 2D 8x8 IDCT (clean-room float, precomputed cosine matrix)
    const C: [f32; 8] = [
        0.35355339, // 1/sqrt(8)
        0.49039264, // 0.5*cos(pi/16)
        0.46193977, // 0.5*cos(2pi/16)
        0.41573481, // 0.5*cos(3pi/16)
        0.35355339, // 0.5*cos(4pi/16)
        0.27778512, // 0.5*cos(5pi/16)
        0.19134172, // 0.5*cos(6pi/16)
        0.09754516, // 0.5*cos(7pi/16)
    ];
    let mut deq = [0.0f32; 64];
    for i in 0..64 {
        deq[i] = (block[i] * qt[i] as i32) as f32;
    }
    let mut tmp = [0.0f32; 64];
    for r in 0..8 {
        let base = r * 8;
        let (s0, s1, s2, s3, s4, s5, s6, s7) = (
            deq[base], deq[base + 1], deq[base + 2], deq[base + 3],
            deq[base + 4], deq[base + 5], deq[base + 6], deq[base + 7],
        );
        let e0 = C[0] * s0 + C[4] * s4;
        let e1 = C[0] * s0 - C[4] * s4;
        let e2 = C[2] * s2 + C[6] * s6;
        let e3 = C[6] * s2 - C[2] * s6;
        let a0 = e0 + e2;
        let a1 = e1 + e3;
        let a2 = e1 - e3;
        let a3 = e0 - e2;
        let b0 = C[1] * s1 + C[3] * s3 + C[5] * s5 + C[7] * s7;
        let b1 = C[3] * s1 - C[7] * s3 - C[1] * s5 - C[5] * s7;
        let b2 = C[5] * s1 - C[1] * s3 + C[7] * s5 + C[3] * s7;
        let b3 = C[7] * s1 - C[5] * s3 + C[3] * s5 - C[1] * s7;
        tmp[base]     = a0 + b0;
        tmp[base + 1] = a1 + b1;
        tmp[base + 2] = a2 + b2;
        tmp[base + 3] = a3 + b3;
        tmp[base + 4] = a3 - b3;
        tmp[base + 5] = a2 - b2;
        tmp[base + 6] = a1 - b1;
        tmp[base + 7] = a0 - b0;
    }
    for c in 0..8 {
        let (s0, s1, s2, s3, s4, s5, s6, s7) = (
            tmp[c], tmp[8 + c], tmp[16 + c], tmp[24 + c],
            tmp[32 + c], tmp[40 + c], tmp[48 + c], tmp[56 + c],
        );
        let e0 = C[0] * s0 + C[4] * s4;
        let e1 = C[0] * s0 - C[4] * s4;
        let e2 = C[2] * s2 + C[6] * s6;
        let e3 = C[6] * s2 - C[2] * s6;
        let a0 = e0 + e2;
        let a1 = e1 + e3;
        let a2 = e1 - e3;
        let a3 = e0 - e2;
        let b0 = C[1] * s1 + C[3] * s3 + C[5] * s5 + C[7] * s7;
        let b1 = C[3] * s1 - C[7] * s3 - C[1] * s5 - C[5] * s7;
        let b2 = C[5] * s1 - C[1] * s3 + C[7] * s5 + C[3] * s7;
        let b3 = C[7] * s1 - C[5] * s3 + C[3] * s5 - C[1] * s7;
        let col = [
            a0 + b0, a1 + b1, a2 + b2, a3 + b3,
            a3 - b3, a2 - b2, a1 - b1, a0 - b0,
        ];
        for r in 0..8 {
            let v = (col[r] + 128.5).clamp(0.0, 255.0) as u8;
            out[(oy + r) * stride + (ox + c)] = v;
        }
    }
}

fn decode_sequential_block(
    br: &mut BitReader,
    dc_ht: &HuffTable,
    ac_ht: &HuffTable,
    dc_pred: &mut i32,
    block: &mut [i32; 64],
) -> Option<()> {
    *block = [0; 64];
    let s = br.decode_huff(dc_ht)?;
    let diff = br.receive_extend(s & 0x0F);
    *dc_pred += diff;
    block[0] = *dc_pred;

    let mut k = 1usize;
    while k < 64 {
        let rs = br.decode_huff(ac_ht)?;
        let r = (rs >> 4) as usize;
        let s = rs & 0x0F;
        if s == 0 {
            if r == 15 {
                k += 16;
                continue;
            } else {
                break;
            }
        }
        k += r;
        if k >= 64 { break; }
        block[ZIGZAG[k]] = br.receive_extend(s);
        k += 1;
    }
    Some(())
}

fn decode_prog_dc_first(br: &mut BitReader, dc_ht: &HuffTable, dc_pred: &mut i32, al: u8, block: &mut [i32; 64]) -> Option<()> {
    let s = br.decode_huff(dc_ht)?;
    let diff = br.receive_extend(s & 0x0F);
    *dc_pred += diff;
    block[0] = *dc_pred << al;
    Some(())
}

fn decode_prog_dc_refine(br: &mut BitReader, al: u8, block: &mut [i32; 64]) {
    if br.get_bit() != 0 {
        block[0] |= 1 << al;
    }
}

fn decode_prog_ac_first(
    br: &mut BitReader,
    ac_ht: &HuffTable,
    ss: usize,
    se: usize,
    al: u8,
    eobrun: &mut u32,
    block: &mut [i32; 64],
) -> Option<()> {
    if *eobrun > 0 {
        *eobrun -= 1;
        return Some(());
    }
    let mut k = ss;
    while k <= se {
        let rs = br.decode_huff(ac_ht)?;
        let r = (rs >> 4) as usize;
        let s = rs & 0x0F;
        if s == 0 {
            if r == 15 {
                k += 16;
            } else {
                *eobrun = (1u32 << r) + br.get_bits(r as u8) - 1;
                break;
            }
        } else {
            k += r;
            if k > se { break; }
            block[ZIGZAG[k]] = br.receive_extend(s) << al;
            k += 1;
        }
    }
    Some(())
}

fn decode_prog_ac_refine(
    br: &mut BitReader,
    ac_ht: &HuffTable,
    ss: usize,
    se: usize,
    al: u8,
    eobrun: &mut u32,
    block: &mut [i32; 64],
) -> Option<()> {
    let p1 = 1i32 << al;
    let m1 = (-1i32) << al;
    let mut k = ss;
    if *eobrun == 0 {
        while k <= se {
            let rs = br.decode_huff(ac_ht)?;
            let mut r = (rs >> 4) as usize;
            let s = rs & 0x0F;
            let mut val = 0i32;
            if s != 0 {
                val = if br.get_bit() != 0 { p1 } else { m1 };
            } else if r != 15 {
                *eobrun = (1u32 << r) + br.get_bits(r as u8);
                break;
            }
            while k <= se {
                let c = &mut block[ZIGZAG[k]];
                if *c != 0 {
                    if br.get_bit() != 0 {
                        if (*c & p1) == 0 {
                            if *c >= 0 { *c += p1; } else { *c += m1; }
                        }
                    }
                } else {
                    if r == 0 {
                        *c = val;
                        k += 1;
                        break;
                    }
                    r -= 1;
                }
                k += 1;
            }
        }
    }
    if *eobrun > 0 {
        while k <= se {
            let c = &mut block[ZIGZAG[k]];
            if *c != 0 && br.get_bit() != 0 && (*c & p1) == 0 {
                if *c >= 0 { *c += p1; } else { *c += m1; }
            }
            k += 1;
        }
        *eobrun -= 1;
    }
    Some(())
}

pub(crate) fn decode_jpeg_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut pos = 2usize;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut progressive = false;
    let mut restart_interval = 0usize;
    let mut adobe_transform: Option<u8> = None;
    let mut qtables = [[1u16; 64]; 4];
    let mut dc_tables = [HuffTable::default(), HuffTable::default(), HuffTable::default(), HuffTable::default()];
    let mut ac_tables = [HuffTable::default(), HuffTable::default(), HuffTable::default(), HuffTable::default()];
    let mut comps: Vec<CompInfo> = Vec::new();
    let (mut max_h, mut max_v) = (1usize, 1usize);

    while pos + 1 < bytes.len() {
        while pos < bytes.len() && bytes[pos] != 0xFF { pos += 1; }
        while pos < bytes.len() && bytes[pos] == 0xFF { pos += 1; }
        if pos >= bytes.len() { break; }
        let marker = bytes[pos];
        pos += 1;
        if marker == 0xD9 { break; } // EOI
        if marker == 0x00 || (0xD0..=0xD8).contains(&marker) || marker == 0x01 { continue; }
        if pos + 2 > bytes.len() { break; }
        let seg_len = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > bytes.len() { break; }
        let seg = &bytes[pos + 2..pos + seg_len];
        pos += seg_len;

        match marker {
            0xDB => {
                // DQT
                let mut o = 0;
                while o < seg.len() {
                    let pq = (seg[o] >> 4) as usize;
                    let tq = (seg[o] & 0x0F) as usize;
                    o += 1;
                    if tq >= 4 { break; }
                    if pq == 0 && o + 64 <= seg.len() {
                        for i in 0..64 { qtables[tq][ZIGZAG[i]] = seg[o + i] as u16; }
                        o += 64;
                    } else if pq == 1 && o + 128 <= seg.len() {
                        for i in 0..64 {
                            qtables[tq][ZIGZAG[i]] = u16::from_be_bytes([seg[o + i * 2], seg[o + i * 2 + 1]]);
                        }
                        o += 128;
                    } else {
                        break;
                    }
                }
            }
            0xC4 => {
                // DHT
                let mut o = 0;
                while o + 17 <= seg.len() {
                    let tc = (seg[o] >> 4) as usize;
                    let th = (seg[o] & 0x0F) as usize;
                    o += 1;
                    let mut counts = [0u8; 16];
                    counts.copy_from_slice(&seg[o..o + 16]);
                    o += 16;
                    let total: usize = counts.iter().map(|&c| c as usize).sum();
                    if o + total > seg.len() { break; }
                    let vals = seg[o..o + total].to_vec();
                    o += total;
                    if th < 4 {
                        if tc == 0 { dc_tables[th] = HuffTable::build(&counts, vals); }
                        else { ac_tables[th] = HuffTable::build(&counts, vals); }
                    }
                }
            }
            0xDD => {
                if seg.len() >= 2 {
                    restart_interval = u16::from_be_bytes([seg[0], seg[1]]) as usize;
                }
            }
            0xEE => {
                if seg.len() >= 12 && &seg[0..5] == b"Adobe" {
                    adobe_transform = Some(seg[11]);
                }
            }
            0xC0 | 0xC1 | 0xC2 => {
                if seg.len() < 6 || seg[0] != 8 { return None; }
                progressive = marker == 0xC2;
                height = u16::from_be_bytes([seg[1], seg[2]]) as usize;
                width = u16::from_be_bytes([seg[3], seg[4]]) as usize;
                let nf = seg[5] as usize;
                if width == 0 || height == 0 || width > 8192 || height > 8192 || seg.len() < 6 + nf * 3 {
                    return None;
                }
                comps.clear();
                max_h = 1; max_v = 1;
                for i in 0..nf {
                    let id = seg[6 + i * 3];
                    let hv = seg[7 + i * 3];
                    let h = ((hv >> 4) as usize).max(1);
                    let v = ((hv & 0x0F) as usize).max(1);
                    let tq = (seg[8 + i * 3] as usize).min(3);
                    max_h = max_h.max(h);
                    max_v = max_v.max(v);
                    comps.push(CompInfo {
                        id, h, v, tq, td: 0, ta: 0, dc_pred: 0,
                        blocks_w: 0, blocks_h: 0, coeffs: Vec::new(), pixels: Vec::new(),
                    });
                }
                let mcu_w = (width + max_h * 8 - 1) / (max_h * 8);
                let mcu_h = (height + max_v * 8 - 1) / (max_v * 8);
                for c in &mut comps {
                    c.blocks_w = mcu_w * c.h;
                    c.blocks_h = mcu_h * c.v;
                    c.coeffs = vec![[0i32; 64]; c.blocks_w * c.blocks_h];
                }
            }
            0xDA => {
                // SOS
                if comps.is_empty() || seg.is_empty() { return None; }
                let ns = seg[0] as usize;
                if seg.len() < 1 + ns * 2 + 3 { return None; }
                let mut scan_comps = Vec::with_capacity(ns);
                for i in 0..ns {
                    let cs = seg[1 + i * 2];
                    let tdta = seg[2 + i * 2];
                    let ci = comps.iter().position(|c| c.id == cs)?;
                    comps[ci].td = ((tdta >> 4) as usize).min(3);
                    comps[ci].ta = ((tdta & 0x0F) as usize).min(3);
                    comps[ci].dc_pred = 0;
                    scan_comps.push(ci);
                }
                let ss = seg[1 + ns * 2] as usize;
                let se = (seg[2 + ns * 2] as usize).min(63);
                let ah = seg[3 + ns * 2] >> 4;
                let al = seg[3 + ns * 2] & 0x0F;

                let mut br = BitReader::new(bytes, pos);
                let mcu_w = (width + max_h * 8 - 1) / (max_h * 8);
                let mcu_h = (height + max_v * 8 - 1) / (max_v * 8);
                let mut eobrun = 0u32;
                let mut mcus_left = restart_interval;

                if ns == 1 && progressive {
                    // Non-interleaved progressive scan
                    let ci = scan_comps[0];
                    let bw = (width * comps[ci].h + max_h - 1) / max_h;
                    let bh = (height * comps[ci].v + max_v - 1) / max_v;
                    let nx = (bw + 7) / 8;
                    let ny = (bh + 7) / 8;
                    let td = comps[ci].td;
                    let ta = comps[ci].ta;
                    for by in 0..ny {
                        for bx in 0..nx {
                            let bidx = by * comps[ci].blocks_w + bx;
                            let comp = &mut comps[ci];
                            if ss == 0 && se == 0 {
                                if ah == 0 {
                                    let _ = decode_prog_dc_first(&mut br, &dc_tables[td], &mut comp.dc_pred, al, &mut comp.coeffs[bidx]);
                                } else {
                                    decode_prog_dc_refine(&mut br, al, &mut comp.coeffs[bidx]);
                                }
                            } else if ah == 0 {
                                let _ = decode_prog_ac_first(&mut br, &ac_tables[ta], ss, se, al, &mut eobrun, &mut comp.coeffs[bidx]);
                            } else {
                                let _ = decode_prog_ac_refine(&mut br, &ac_tables[ta], ss, se, al, &mut eobrun, &mut comp.coeffs[bidx]);
                            }
                            if restart_interval > 0 {
                                mcus_left -= 1;
                                if mcus_left == 0 {
                                    mcus_left = restart_interval;
                                    eobrun = 0;
                                    comps[ci].dc_pred = 0;
                                    br.consume_restart();
                                }
                            }
                        }
                    }
                } else {
                    // Interleaved MCU scan (sequential or progressive DC)
                    for my in 0..mcu_h {
                        for mx in 0..mcu_w {
                            for &ci in &scan_comps {
                                let comp = &mut comps[ci];
                                let (ch, cv, td, ta, bw) = (comp.h, comp.v, comp.td, comp.ta, comp.blocks_w);
                                for vy in 0..cv {
                                    for hx in 0..ch {
                                        let bidx = (my * cv + vy) * bw + (mx * ch + hx);
                                        if !progressive {
                                            let _ = decode_sequential_block(&mut br, &dc_tables[td], &ac_tables[ta], &mut comp.dc_pred, &mut comp.coeffs[bidx]);
                                        } else if ah == 0 {
                                            let _ = decode_prog_dc_first(&mut br, &dc_tables[td], &mut comp.dc_pred, al, &mut comp.coeffs[bidx]);
                                        } else {
                                            decode_prog_dc_refine(&mut br, al, &mut comp.coeffs[bidx]);
                                        }
                                    }
                                }
                            }
                            if restart_interval > 0 {
                                mcus_left -= 1;
                                if mcus_left == 0 {
                                    mcus_left = restart_interval;
                                    for &ci in &scan_comps { comps[ci].dc_pred = 0; }
                                    br.consume_restart();
                                }
                            }
                        }
                    }
                }
                pos = br.end_scan_pos();
            }
            _ => {}
        }
    }

    if width == 0 || height == 0 || comps.is_empty() {
        return None;
    }

    // Run IDCT for every component block
    for c in &mut comps {
        let stride = c.blocks_w * 8;
        c.pixels = vec![0u8; stride * c.blocks_h * 8];
        let qt = &qtables[c.tq];
        for by in 0..c.blocks_h {
            for bx in 0..c.blocks_w {
                idct_8x8(&c.coeffs[by * c.blocks_w + bx], qt, &mut c.pixels, stride, bx * 8, by * 8);
            }
        }
    }

    let sample_comp = |c: &CompInfo, x: usize, y: usize| -> f32 {
        let stride = c.blocks_w * 8;
        if c.h == max_h && c.v == max_v {
            return c.pixels[y * stride + x] as f32;
        }
        // Smooth bilinear upsampling for 4:2:0 / 4:2:2 chroma
        let sx = ((x as f32 + 0.5) * (c.h as f32 / max_h as f32) - 0.5).max(0.0);
        let sy = ((y as f32 + 0.5) * (c.v as f32 / max_v as f32) - 0.5).max(0.0);
        let x0 = (sx.floor() as usize).min(stride - 1);
        let x1 = (x0 + 1).min(stride - 1);
        let y0 = (sy.floor() as usize).min(c.blocks_h * 8 - 1);
        let y1 = (y0 + 1).min(c.blocks_h * 8 - 1);
        let tx = sx - x0 as f32;
        let ty = sy - y0 as f32;
        let p00 = c.pixels[y0 * stride + x0] as f32;
        let p10 = c.pixels[y0 * stride + x1] as f32;
        let p01 = c.pixels[y1 * stride + x0] as f32;
        let p11 = c.pixels[y1 * stride + x1] as f32;
        (p00 * (1.0 - tx) + p10 * tx) * (1.0 - ty) + (p01 * (1.0 - tx) + p11 * tx) * ty
    };

    let is_rgb = comps.len() == 3 && (adobe_transform == Some(0) || (comps[0].id == b'R' && comps[1].id == b'G' && comps[2].id == b'B'));
    let mut rgba = vec![255u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let o = (y * width + x) * 4;
            match comps.len() {
                1 => {
                    let g = sample_comp(&comps[0], x, y).round().clamp(0.0, 255.0) as u8;
                    rgba[o] = g; rgba[o + 1] = g; rgba[o + 2] = g;
                }
                3 if is_rgb => {
                    rgba[o]     = sample_comp(&comps[0], x, y).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = sample_comp(&comps[1], x, y).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = sample_comp(&comps[2], x, y).round().clamp(0.0, 255.0) as u8;
                }
                3 => {
                    let yv = sample_comp(&comps[0], x, y);
                    let cb = sample_comp(&comps[1], x, y) - 128.0;
                    let cr = sample_comp(&comps[2], x, y) - 128.0;
                    rgba[o]     = (yv + 1.402 * cr).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = (yv - 0.344136 * cb - 0.714136 * cr).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = (yv + 1.772 * cb).round().clamp(0.0, 255.0) as u8;
                }
                _ => {
                    let (c0, c1, c2, k) = (
                        sample_comp(&comps[0], x, y),
                        sample_comp(&comps[1], x, y),
                        sample_comp(&comps[2], x, y),
                        sample_comp(&comps[3], x, y) / 255.0,
                    );
                    let (r, g, b) = if adobe_transform == Some(2) {
                        let cb = c1 - 128.0;
                        let cr = c2 - 128.0;
                        (
                            (255.0 - (c0 + 1.402 * cr)).clamp(0.0, 255.0),
                            (255.0 - (c0 - 0.344136 * cb - 0.714136 * cr)).clamp(0.0, 255.0),
                            (255.0 - (c0 + 1.772 * cb)).clamp(0.0, 255.0),
                        )
                    } else {
                        (c0, c1, c2)
                    };
                    rgba[o]     = (r * k).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = (g * k).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = (b * k).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    Some((width as u32, height as u32, rgba))
}
