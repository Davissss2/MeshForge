//! Pure-Rust, zero-dependency Baseline JPEG (SOF0, YCbCr 4:4:4) encoder for native MJPEG AVI video.
//! Uses standard ITU-T.81 quantization & Huffman tables so every frame decodes cleanly in VLC, ffplay,
//! ffmpeg, Windows Media Player, and browsers.

const ZIGZAG: [usize; 64] = [
     0,  1,  5,  6, 14, 15, 27, 28,
     2,  4,  7, 13, 16, 26, 29, 42,
     3,  8, 12, 17, 25, 30, 41, 43,
     9, 11, 18, 24, 31, 40, 44, 53,
    10, 19, 23, 32, 39, 45, 52, 54,
    20, 22, 33, 38, 46, 51, 55, 60,
    21, 34, 37, 47, 50, 56, 59, 61,
    35, 36, 48, 49, 57, 58, 62, 63,
];

const STD_Y_QUANT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61,
    12, 12, 14, 19, 26, 58, 60, 55,
    14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62,
    18, 22, 37, 56, 68,109,103, 77,
    24, 35, 55, 64, 81,104,113, 92,
    49, 64, 78, 87,103,121,120,101,
    72, 92, 95, 98,112,100,103, 99,
];

const STD_UV_QUANT: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99,
    18, 21, 26, 66, 99, 99, 99, 99,
    24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
];

const DC_Y_NRCODES: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_Y_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const DC_UV_NRCODES: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const DC_UV_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const AC_Y_NRCODES: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
const AC_Y_VALS: [u8; 162] = [
    0x01,0x02,0x03,0x00,0x04,0x11,0x05,0x12,0x21,0x31,0x41,0x06,0x13,0x51,0x61,0x07,
    0x22,0x71,0x14,0x32,0x81,0x91,0xa1,0x08,0x23,0x42,0xb1,0xc1,0x15,0x52,0xd1,0xf0,
    0x24,0x33,0x62,0x72,0x82,0x09,0x0a,0x16,0x17,0x18,0x19,0x1a,0x25,0x26,0x27,0x28,
    0x29,0x2a,0x34,0x35,0x36,0x37,0x38,0x39,0x3a,0x43,0x44,0x45,0x46,0x47,0x48,0x49,
    0x4a,0x53,0x54,0x55,0x56,0x57,0x58,0x59,0x5a,0x63,0x64,0x65,0x66,0x67,0x68,0x69,
    0x6a,0x73,0x74,0x75,0x76,0x77,0x78,0x79,0x7a,0x83,0x84,0x85,0x86,0x87,0x88,0x89,
    0x8a,0x92,0x93,0x94,0x95,0x96,0x97,0x98,0x99,0x9a,0xa2,0xa3,0xa4,0xa5,0xa6,0xa7,
    0xa8,0xa9,0xaa,0xb2,0xb3,0xb4,0xb5,0xb6,0xb7,0xb8,0xb9,0xba,0xc2,0xc3,0xc4,0xc5,
    0xc6,0xc7,0xc8,0xc9,0xca,0xd2,0xd3,0xd4,0xd5,0xd6,0xd7,0xd8,0xd9,0xda,0xe1,0xe2,
    0xe3,0xe4,0xe5,0xe6,0xe7,0xe8,0xe9,0xea,0xf1,0xf2,0xf3,0xf4,0xf5,0xf6,0xf7,0xf8,
    0xf9,0xfa,
];

const AC_UV_NRCODES: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119];
const AC_UV_VALS: [u8; 162] = [
    0x00,0x01,0x02,0x03,0x11,0x04,0x05,0x21,0x31,0x06,0x12,0x41,0x51,0x07,0x61,0x71,
    0x13,0x22,0x32,0x81,0x08,0x14,0x42,0x91,0xa1,0xb1,0xc1,0x09,0x23,0x33,0x52,0xf0,
    0x15,0x62,0x72,0xd1,0x0a,0x16,0x24,0x34,0xe1,0x25,0xf1,0x17,0x18,0x19,0x1a,0x26,
    0x27,0x28,0x29,0x2a,0x35,0x36,0x37,0x38,0x39,0x3a,0x43,0x44,0x45,0x46,0x47,0x48,
    0x49,0x4a,0x53,0x54,0x55,0x56,0x57,0x58,0x59,0x5a,0x63,0x64,0x65,0x66,0x67,0x68,
    0x69,0x6a,0x73,0x74,0x75,0x76,0x77,0x78,0x79,0x7a,0x82,0x83,0x84,0x85,0x86,0x87,
    0x88,0x89,0x8a,0x92,0x93,0x94,0x95,0x96,0x97,0x98,0x99,0x9a,0xa2,0xa3,0xa4,0xa5,
    0xa6,0xa7,0xa8,0xa9,0xaa,0xb2,0xb3,0xb4,0xb5,0xb6,0xb7,0xb8,0xb9,0xba,0xc2,0xc3,
    0xc4,0xc5,0xc6,0xc7,0xc8,0xc9,0xca,0xd2,0xd3,0xd4,0xd5,0xd6,0xd7,0xd8,0xd9,0xda,
    0xe2,0xe3,0xe4,0xe5,0xe6,0xe7,0xe8,0xe9,0xea,0xf2,0xf3,0xf4,0xf5,0xf6,0xf7,0xf8,
    0xf9,0xfa,
];

struct HuffTable {
    codes: [(u16, u8); 256],
}

impl HuffTable {
    fn build(nrcodes: &[u8; 16], vals: &[u8]) -> Self {
        let mut codes = [(0u16, 0u8); 256];
        let mut code = 0u32;
        let mut vi = 0usize;
        for bits in 1..=16usize {
            let cnt = nrcodes[bits - 1] as usize;
            for _ in 0..cnt {
                if vi < vals.len() {
                    codes[vals[vi] as usize] = (code as u16, bits as u8);
                    vi += 1;
                }
                code += 1;
            }
            code <<= 1;
        }
        Self { codes }
    }
}

struct BitWriter {
    buf: Vec<u8>,
    bit_buf: u32,
    bit_cnt: u32,
}

impl BitWriter {
    fn new(cap: usize) -> Self {
        Self { buf: Vec::with_capacity(cap), bit_buf: 0, bit_cnt: 0 }
    }

    #[inline(always)]
    fn write_bits(&mut self, bits: u16, len: u8) {
        if len == 0 {
            return;
        }
        let l = len as u32;
        self.bit_buf = (self.bit_buf << l) | (bits as u32 & ((1u32 << l) - 1));
        self.bit_cnt += l;
        while self.bit_cnt >= 8 {
            self.bit_cnt -= 8;
            let b = ((self.bit_buf >> self.bit_cnt) & 0xFF) as u8;
            self.buf.push(b);
            if b == 0xFF {
                self.buf.push(0x00);
            }
        }
    }

    fn flush_align(&mut self) {
        if self.bit_cnt > 0 {
            let pad = 8 - self.bit_cnt;
            self.write_bits(((1u32 << pad) - 1) as u16, pad as u8);
        }
    }
}

fn scale_quant_table(base: &[u8; 64], quality: u8) -> ([u8; 64], [f32; 64]) {
    let q = quality.clamp(1, 100) as i32;
    let scale = if q < 50 { 5000 / q } else { 200 - q * 2 };
    let mut qt = [1u8; 64];
    let mut inv = [1.0f32; 64];
    for i in 0..64 {
        let v = ((base[i] as i32 * scale + 50) / 100).clamp(1, 255) as u8;
        qt[i] = v;
        inv[i] = 1.0 / (v as f32 * 8.0);
    }
    (qt, inv)
}

/// Fast AAN-style 8x8 2D FDCT (exact standard cosine transform, scaled by 8x for quantizer fusion).
fn fdct_8x8(block: &mut [f32; 64]) {
    const C: [f32; 64] = {
        // Precomputed cos((2x+1)*u*pi/16) * alpha(u) table via const-safe runtime init fallback below
        [0.0; 64]
    };
    let _ = C;
    static COS_T: std::sync::OnceLock<[[f32; 8]; 8]> = std::sync::OnceLock::new();
    let cos_t = COS_T.get_or_init(|| {
        let mut t = [[0.0f32; 8]; 8];
        let pi = std::f32::consts::PI;
        for u in 0..8 {
            let alpha = if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
            for x in 0..8 {
                t[u][x] = alpha * ((2 * x + 1) as f32 * u as f32 * pi / 16.0).cos();
            }
        }
        t
    });

    let mut tmp = [0.0f32; 64];
    for r in 0..8 {
        let row = r * 8;
        for u in 0..8 {
            let mut s = 0.0f32;
            for x in 0..8 {
                s += block[row + x] * cos_t[u][x];
            }
            tmp[row + u] = s;
        }
    }
    for c in 0..8 {
        for v in 0..8 {
            let mut s = 0.0f32;
            for y in 0..8 {
                s += tmp[y * 8 + c] * cos_t[v][y];
            }
            block[v * 8 + c] = s * 2.0; // scaled by 8x relative to 1/4 orthonormal DCT
        }
    }
}

#[inline]
fn encode_val(v: i32) -> (u8, u16) {
    let abs_v = v.abs();
    if abs_v == 0 {
        return (0, 0);
    }
    let bits = (32 - abs_v.leading_zeros()) as u8;
    let code = if v > 0 {
        v as u16
    } else {
        (v - 1) as u16 & ((1u32 << bits) - 1) as u16
    };
    (bits, code)
}

fn encode_du(
    bw: &mut BitWriter,
    block: &mut [f32; 64],
    inv_q: &[f32; 64],
    dc_prev: &mut i32,
    dc_huff: &HuffTable,
    ac_huff: &HuffTable,
) {
    fdct_8x8(block);
    let mut zz = [0i32; 64];
    for i in 0..64 {
        zz[ZIGZAG[i]] = (block[i] * inv_q[i]).round() as i32;
    }

    let dc_diff = zz[0] - *dc_prev;
    *dc_prev = zz[0];
    let (dc_cat, dc_bits) = encode_val(dc_diff);
    let (hc, hl) = dc_huff.codes[dc_cat as usize];
    bw.write_bits(hc, hl);
    bw.write_bits(dc_bits, dc_cat);

    let mut last_nz = 63usize;
    while last_nz > 0 && zz[last_nz] == 0 {
        last_nz -= 1;
    }
    if last_nz == 0 {
        let (ec, el) = ac_huff.codes[0x00];
        bw.write_bits(ec, el);
        return;
    }

    let mut i = 1usize;
    while i <= last_nz {
        let mut zeros = 0usize;
        while i <= last_nz && zz[i] == 0 {
            zeros += 1;
            i += 1;
        }
        while zeros >= 16 {
            let (zc, zl) = ac_huff.codes[0xF0];
            bw.write_bits(zc, zl);
            zeros -= 16;
        }
        let (cat, bits) = encode_val(zz[i]);
        let sym = ((zeros as u8) << 4) | cat;
        let (hc, hl) = ac_huff.codes[sym as usize];
        bw.write_bits(hc, hl);
        bw.write_bits(bits, cat);
        i += 1;
    }
    if last_nz < 63 {
        let (ec, el) = ac_huff.codes[0x00];
        bw.write_bits(ec, el);
    }
}

fn push_dht(out: &mut Vec<u8>, tc_th: u8, nrcodes: &[u8; 16], vals: &[u8]) {
    let len = (2 + 1 + 16 + vals.len()) as u16;
    out.extend_from_slice(&[0xFF, 0xC4]);
    out.extend_from_slice(&len.to_be_bytes());
    out.push(tc_th);
    out.extend_from_slice(nrcodes);
    out.extend_from_slice(vals);
}

fn push_dqt(out: &mut Vec<u8>, id: u8, qt: &[u8; 64]) {
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, id]);
    let mut zz = [0u8; 64];
    for i in 0..64 {
        zz[ZIGZAG[i]] = qt[i];
    }
    out.extend_from_slice(&zz);
}

/// Encode RGBA8 pixel buffer to a valid Baseline JPEG bitstream (YCbCr 4:4:4, quality 1..100).
pub fn encode_jpeg_rgba(rgba: &[u8], width: u32, height: u32, quality: u8) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let (qt_y, inv_y) = scale_quant_table(&STD_Y_QUANT, quality);
    let (qt_uv, inv_uv) = scale_quant_table(&STD_UV_QUANT, quality);

    static TABLES: std::sync::OnceLock<(HuffTable, HuffTable, HuffTable, HuffTable)> = std::sync::OnceLock::new();
    let (dc_y, ac_y, dc_uv, ac_uv) = TABLES.get_or_init(|| {
        (
            HuffTable::build(&DC_Y_NRCODES, &DC_Y_VALS),
            HuffTable::build(&AC_Y_NRCODES, &AC_Y_VALS),
            HuffTable::build(&DC_UV_NRCODES, &DC_UV_VALS),
            HuffTable::build(&AC_UV_NRCODES, &AC_UV_VALS),
        )
    });

    let mut out = Vec::with_capacity((w * h) / 3 + 1024);
    // SOI + JFIF APP0
    out.extend_from_slice(&[
        0xFF, 0xD8,
        0xFF, 0xE0, 0x00, 0x10,
        b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00,
    ]);
    // DQT
    push_dqt(&mut out, 0, &qt_y);
    push_dqt(&mut out, 1, &qt_uv);
    // SOF0 (Baseline DCT, 3 components 1x1 4:4:4)
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    out.extend_from_slice(&(height as u16).to_be_bytes());
    out.extend_from_slice(&(width as u16).to_be_bytes());
    out.extend_from_slice(&[
        3,
        1, 0x11, 0, // Y
        2, 0x11, 1, // Cb
        3, 0x11, 1, // Cr
    ]);
    // DHT
    push_dht(&mut out, 0x00, &DC_Y_NRCODES, &DC_Y_VALS);
    push_dht(&mut out, 0x10, &AC_Y_NRCODES, &AC_Y_VALS);
    push_dht(&mut out, 0x01, &DC_UV_NRCODES, &DC_UV_VALS);
    push_dht(&mut out, 0x11, &AC_UV_NRCODES, &AC_UV_VALS);
    // SOS
    out.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 3,
        1, 0x00,
        2, 0x11,
        3, 0x11,
        0x00, 0x3F, 0x00,
    ]);

    let mut bw = BitWriter::new((w * h) / 4 + 256);
    let mut dc_prev = [0i32; 3];
    let mut by = [0.0f32; 64];
    let mut bcb = [0.0f32; 64];
    let mut bcr = [0.0f32; 64];

    for mcu_y in (0..h).step_by(8) {
        for mcu_x in (0..w).step_by(8) {
            for dy in 0..8 {
                let sy = (mcu_y + dy).min(h - 1);
                let row = sy * w;
                for dx in 0..8 {
                    let sx = (mcu_x + dx).min(w - 1);
                    let p4 = (row + sx) * 4;
                    let (r, g, b) = if p4 + 2 < rgba.len() {
                        (rgba[p4] as f32, rgba[p4 + 1] as f32, rgba[p4 + 2] as f32)
                    } else {
                        (0.0, 0.0, 0.0)
                    };
                    let idx = dy * 8 + dx;
                    by[idx] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                    bcb[idx] = -0.168736 * r - 0.331264 * g + 0.5 * b;
                    bcr[idx] = 0.5 * r - 0.418688 * g - 0.081312 * b;
                }
            }
            encode_du(&mut bw, &mut by, &inv_y, &mut dc_prev[0], dc_y, ac_y);
            encode_du(&mut bw, &mut bcb, &inv_uv, &mut dc_prev[1], dc_uv, ac_uv);
            encode_du(&mut bw, &mut bcr, &inv_uv, &mut dc_prev[2], dc_uv, ac_uv);
        }
    }
    bw.flush_align();
    out.extend_from_slice(&bw.buf);
    out.extend_from_slice(&[0xFF, 0xD9]); // EOI
    out
}
