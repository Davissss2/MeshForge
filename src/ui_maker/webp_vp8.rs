// Clean-room MIT Pure-Rust VP8 Keyframe (Intra) Lossy WebP Decoder (RFC 6386, 0 extra crates)

use super::webp_vp8_tables::*;

struct BoolDec<'a> {
    data: &'a [u8],
    pos: usize,
    value: u32,
    range: u32,
    bits: i32,
}

impl<'a> BoolDec<'a> {
    fn new(data: &'a [u8]) -> Self {
        let mut d = Self { data, pos: 0, value: 0, range: 255, bits: -8 };
        d.fill();
        d
    }

    #[inline]
    fn fill(&mut self) {
        let mut shift = 8 - self.bits;
        while shift >= 8 && self.pos < self.data.len() {
            self.value |= (self.data[self.pos] as u32) << (shift - 8);
            self.pos += 1;
            shift -= 8;
            self.bits += 8;
        }
    }

    #[inline]
    fn bit(&mut self, prob: u8) -> u32 {
        let split = 1 + (((self.range - 1) * (prob as u32)) >> 8);
        let big_split = split << 8;
        let bit;
        if self.value >= big_split {
            self.range -= split;
            self.value -= big_split;
            bit = 1;
        } else {
            self.range = split;
            bit = 0;
        }
        while self.range < 128 {
            self.range <<= 1;
            self.value <<= 1;
            self.bits -= 1;
            if self.bits < 0 {
                if self.pos < self.data.len() {
                    self.value |= self.data[self.pos] as u32;
                    self.pos += 1;
                }
                self.bits += 8;
            }
        }
        bit
    }

    #[inline]
    fn lit(&mut self, n: u32) -> u32 {
        let mut v = 0u32;
        for _ in 0..n { v = (v << 1) | self.bit(128); }
        v
    }

    #[inline]
    fn signed_lit(&mut self, n: u32) -> i32 {
        let v = self.lit(n) as i32;
        if self.bit(128) != 0 { -v } else { v }
    }

    #[inline]
    fn tree(&mut self, tree: &[i8], probs: &[u8]) -> i8 {
        let mut i = 0isize;
        loop {
            let b = self.bit(probs[(i >> 1) as usize]) as isize;
            i = tree[(i + b) as usize] as isize;
            if i <= 0 { return (-i) as i8; }
        }
    }
}

#[derive(Clone, Copy)]
struct Quant {
    y1_dc: i16, y1_ac: i16,
    y2_dc: i16, y2_ac: i16,
    uv_dc: i16, uv_ac: i16,
}

fn build_quant(qi: i32, y_dc: i32, y2_dc: i32, y2_ac: i32, uv_dc: i32, uv_ac: i32) -> Quant {
    let cl = |v: i32| v.clamp(0, 127) as usize;
    Quant {
        y1_dc: DC_QLOOKUP[cl(qi + y_dc)],
        y1_ac: AC_QLOOKUP[cl(qi)],
        y2_dc: DC_QLOOKUP[cl(qi + y2_dc)] * 2,
        y2_ac: (AC_QLOOKUP[cl(qi + y2_ac)] as i32 * 155 / 100).max(8) as i16,
        uv_dc: DC_QLOOKUP[cl(qi + uv_dc)].min(132),
        uv_ac: AC_QLOOKUP[cl(qi + uv_ac)],
    }
}

fn read_extra(d: &mut BoolDec, probs: &[u8], base: i32) -> i32 {
    let mut v = 0i32;
    for &p in probs { v = (v << 1) | (d.bit(p) as i32); }
    base + v
}

fn decode_coeffs(
    d: &mut BoolDec,
    probs: &[[[[u8; 11]; 3]; 8]; 4],
    btype: usize,
    first: usize,
    dc_q: i16,
    ac_q: i16,
    ctx0: usize,
    out: &mut [i32; 16],
) -> bool {
    *out = [0; 16];
    let mut ctx = ctx0.min(2);
    let mut idx = first;
    let mut has_nz = false;
    let mut skip_eob = false;
    while idx < 16 {
        let p = &probs[btype][COEFF_BANDS[idx]][ctx];
        let mut node: isize = if skip_eob { 2 } else { 0 };
        let tok = loop {
            let b = d.bit(p[(node >> 1) as usize]) as isize;
            node = COEFF_TREE[(node + b) as usize] as isize;
            if node <= 0 { break (-node) as i32; }
        };
        if tok == 11 { break; } // EOB
        let val = match tok {
            0 => { ctx = 0; skip_eob = true; idx += 1; continue; }
            1..=4 => tok,
            5 => read_extra(d, P_CAT1, 5),
            6 => read_extra(d, P_CAT2, 7),
            7 => read_extra(d, P_CAT3, 11),
            8 => read_extra(d, P_CAT4, 19),
            9 => read_extra(d, P_CAT5, 35),
            10 => read_extra(d, P_CAT6, 67),
            _ => 0,
        };
        let signed = if d.bit(128) != 0 { -val } else { val };
        let q = if idx == 0 { dc_q } else { ac_q } as i32;
        out[ZIGZAG[idx]] = signed * q;
        has_nz = true;
        ctx = if val == 1 { 1 } else { 2 };
        skip_eob = false;
        idx += 1;
    }
    has_nz
}

fn iwht_4x4(inp: &[i32; 16], out: &mut [i32; 16]) {
    let mut t = [0i32; 16];
    for i in 0..4 {
        let a1 = inp[i] + inp[12 + i];
        let b1 = inp[4 + i] + inp[8 + i];
        let c1 = inp[4 + i] - inp[8 + i];
        let d1 = inp[i] - inp[12 + i];
        t[i] = a1 + b1;
        t[4 + i] = c1 + d1;
        t[8 + i] = a1 - b1;
        t[12 + i] = d1 - c1;
    }
    for i in 0..4 {
        let b = i * 4;
        let a1 = t[b] + t[b + 3];
        let b1 = t[b + 1] + t[b + 2];
        let c1 = t[b + 1] - t[b + 2];
        let d1 = t[b] - t[b + 3];
        out[b]     = (a1 + b1 + 3) >> 3;
        out[b + 1] = (c1 + d1 + 3) >> 3;
        out[b + 2] = (a1 - b1 + 3) >> 3;
        out[b + 3] = (d1 - c1 + 3) >> 3;
    }
}

fn idct_add_4x4(inp: &[i32; 16], dst: &mut [u8], stride: usize, ox: usize, oy: usize) {
    const C1: i32 = 20091;
    const C2: i32 = 35468;
    let mut t = [0i32; 16];
    for i in 0..4 {
        let a1 = inp[i] + inp[8 + i];
        let b1 = inp[i] - inp[8 + i];
        let t1 = (inp[4 + i] * C2) >> 16;
        let t2 = inp[12 + i] + ((inp[12 + i] * C1) >> 16);
        let c1 = t1 - t2;
        let t1b = inp[4 + i] + ((inp[4 + i] * C1) >> 16);
        let t2b = (inp[12 + i] * C2) >> 16;
        let d1 = t1b + t2b;
        t[i] = a1 + d1;
        t[12 + i] = a1 - d1;
        t[4 + i] = b1 + c1;
        t[8 + i] = b1 - c1;
    }
    for i in 0..4 {
        let b = i * 4;
        let a1 = t[b] + t[b + 2];
        let b1 = t[b] - t[b + 2];
        let t1 = (t[b + 1] * C2) >> 16;
        let t2 = t[b + 3] + ((t[b + 3] * C1) >> 16);
        let c1 = t1 - t2;
        let t1b = t[b + 1] + ((t[b + 1] * C1) >> 16);
        let t2b = (t[b + 3] * C2) >> 16;
        let d1 = t1b + t2b;
        let row = [(a1 + d1 + 4) >> 3, (b1 + c1 + 4) >> 3, (b1 - c1 + 4) >> 3, (a1 - d1 + 4) >> 3];
        for c in 0..4 {
            let p = (oy + i) * stride + (ox + c);
            dst[p] = (dst[p] as i32 + row[c]).clamp(0, 255) as u8;
        }
    }
}

fn predict_nxn(plane: &mut [u8], stride: usize, ox: usize, oy: usize, n: usize, mode: i8) {
    let has_t = oy > 0;
    let has_l = ox > 0;
    match mode {
        0 => {
            // DC_PRED
            let mut sum = 0u32;
            let mut cnt = 0u32;
            if has_t { for x in 0..n { sum += plane[(oy - 1) * stride + ox + x] as u32; } cnt += n as u32; }
            if has_l { for y in 0..n { sum += plane[(oy + y) * stride + ox - 1] as u32; } cnt += n as u32; }
            let dc = if cnt > 0 { ((sum + (cnt >> 1)) / cnt) as u8 } else { 128 };
            for y in 0..n { for x in 0..n { plane[(oy + y) * stride + ox + x] = dc; } }
        }
        1 => {
            // V_PRED
            for y in 0..n {
                for x in 0..n {
                    plane[(oy + y) * stride + ox + x] = if has_t { plane[(oy - 1) * stride + ox + x] } else { 127 };
                }
            }
        }
        2 => {
            // H_PRED
            for y in 0..n {
                let lv = if has_l { plane[(oy + y) * stride + ox - 1] } else { 129 };
                for x in 0..n { plane[(oy + y) * stride + ox + x] = lv; }
            }
        }
        _ => {
            // TM_PRED
            let tl = if has_t && has_l { plane[(oy - 1) * stride + ox - 1] as i32 }
                     else if has_t { 129 } else if has_l { 127 } else { 128 };
            for y in 0..n {
                let lv = if has_l { plane[(oy + y) * stride + ox - 1] as i32 } else { 129 };
                for x in 0..n {
                    let tv = if has_t { plane[(oy - 1) * stride + ox + x] as i32 } else { 127 };
                    plane[(oy + y) * stride + ox + x] = (lv + tv - tl).clamp(0, 255) as u8;
                }
            }
        }
    }
}

#[inline]
fn avg3(a: i32, b: i32, c: i32) -> u8 { ((a + 2 * b + c + 2) >> 2) as u8 }
#[inline]
fn avg2(a: i32, b: i32) -> u8 { ((a + b + 1) >> 1) as u8 }

fn predict_4x4(plane: &mut [u8], stride: usize, ox: usize, oy: usize, mode: i8, mb_w_px: usize) {
    let mut a = [127i32; 8];
    let mut l = [129i32; 4];
    let p = if oy > 0 && ox > 0 { plane[(oy - 1) * stride + ox - 1] as i32 } else if oy > 0 { 129 } else { 127 };
    if oy > 0 {
        for i in 0..4 { a[i] = plane[(oy - 1) * stride + ox + i] as i32; }
        for i in 4..8 {
            a[i] = if ox + i < mb_w_px { plane[(oy - 1) * stride + ox + i] as i32 } else { a[3] };
        }
    }
    if ox > 0 {
        for i in 0..4 { l[i] = plane[(oy + i) * stride + ox - 1] as i32; }
    }
    let mut put = |x: usize, y: usize, v: u8| { plane[(oy + y) * stride + ox + x] = v; };
    match mode {
        0 => {
            let dc = ((a[0] + a[1] + a[2] + a[3] + l[0] + l[1] + l[2] + l[3] + 4) >> 3) as u8;
            for y in 0..4 { for x in 0..4 { put(x, y, dc); } }
        }
        1 => {
            for y in 0..4 { for x in 0..4 { put(x, y, (l[y] + a[x] - p).clamp(0, 255) as u8); } }
        }
        2 => {
            let t = [avg3(p, a[0], a[1]), avg3(a[0], a[1], a[2]), avg3(a[1], a[2], a[3]), avg3(a[2], a[3], a[4])];
            for y in 0..4 { for x in 0..4 { put(x, y, t[x]); } }
        }
        3 => {
            let h = [avg3(p, l[0], l[1]), avg3(l[0], l[1], l[2]), avg3(l[1], l[2], l[3]), avg3(l[2], l[3], l[3])];
            for y in 0..4 { for x in 0..4 { put(x, y, h[y]); } }
        }
        4 => {
            // B_LD_PRED
            let d = [
                avg3(a[0],a[1],a[2]), avg3(a[1],a[2],a[3]), avg3(a[2],a[3],a[4]),
                avg3(a[3],a[4],a[5]), avg3(a[4],a[5],a[6]), avg3(a[5],a[6],a[7]), avg3(a[6],a[7],a[7]),
            ];
            for y in 0..4 { for x in 0..4 { put(x, y, d[x + y]); } }
        }
        5 => {
            // B_RD_PRED
            let e = [l[3], l[2], l[1], l[0], p, a[0], a[1], a[2], a[3]];
            for y in 0..4 { for x in 0..4 { let k = 3 + x - y; put(x, y, avg3(e[k - 1], e[k], e[k + 1])); } }
        }
        6 => {
            // B_VR_PRED
            let e = [l[2], l[1], l[0], p, a[0], a[1], a[2], a[3]];
            for y in 0..4 {
                for x in 0..4 {
                    let v = match (y, x) {
                        (0, _) => avg2(e[3 + x], e[4 + x]),
                        (1, _) => avg3(e[2 + x], e[3 + x], e[4 + x]),
                        (2, 0) => avg3(l[1], l[0], p),
                        (2, _) => avg2(e[2 + x], e[3 + x]),
                        (3, 0) => avg3(l[2], l[1], l[0]),
                        (3, _) => avg3(e[1 + x], e[2 + x], e[3 + x]),
                        _ => 128,
                    };
                    put(x, y, v);
                }
            }
        }
        7 => {
            // B_VL_PRED
            for y in 0..4 {
                for x in 0..4 {
                    let s = x + (y >> 1);
                    let v = if y & 1 == 0 { avg2(a[s], a[s + 1]) } else { avg3(a[s], a[s + 1], a[s + 2]) };
                    put(x, y, v);
                }
            }
        }
        8 => {
            // B_HD_PRED
            let e = [l[3], l[2], l[1], l[0], p, a[0], a[1], a[2], a[3]];
            for y in 0..4 {
                for x in 0..4 {
                    let idx = 3isize - y as isize;
                    let v = match x {
                        0 => avg2(e[idx as usize], e[(idx + 1) as usize]),
                        1 => avg3(e[(idx - 1).max(0) as usize], e[idx as usize], e[(idx + 1) as usize]),
                        2 => if y == 0 { avg3(l[0], p, a[0]) } else { avg2(e[(idx + 1) as usize], e[(idx + 2) as usize]) },
                        _ => if y == 0 { avg3(p, a[0], a[1]) } else { avg3(e[idx as usize], e[(idx + 1) as usize], e[(idx + 2) as usize]) },
                    };
                    put(x, y, v);
                }
            }
        }
        _ => {
            // B_HU_PRED
            let h = [l[0], l[1], l[2], l[3], l[3], l[3], l[3]];
            for y in 0..4 {
                for x in 0..4 {
                    let s = y + (x >> 1);
                    let v = if s >= 3 { l[3] as u8 } else if x & 1 == 0 { avg2(h[s], h[s + 1]) } else { avg3(h[s], h[s + 1], h[s + 2]) };
                    put(x, y, v);
                }
            }
        }
    }
}

pub(super) fn decode_vp8_lossy_rgba(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if data.len() < 10 { return None; }
    let tag = (data[0] as u32) | ((data[1] as u32) << 8) | ((data[2] as u32) << 16);
    if (tag & 1) != 0 { return None; } // must be keyframe
    let first_part = (tag >> 5) as usize;
    if data[3] != 0x9D || data[4] != 0x01 || data[5] != 0x2A { return None; }
    let width = (u16::from_le_bytes([data[6], data[7]]) & 0x3FFF) as usize;
    let height = (u16::from_le_bytes([data[8], data[9]]) & 0x3FFF) as usize;
    if width == 0 || height == 0 || width > 8192 || height > 8192 || 10 + first_part > data.len() {
        return None;
    }

    let mut d = BoolDec::new(&data[10..10 + first_part]);
    let _color_space = d.bit(128);
    let _clamping = d.bit(128);

    // Segmentation
    let seg_enabled = d.bit(128) != 0;
    let mut seg_update_map = false;
    let mut seg_abs = false;
    let mut seg_q = [0i32; 4];
    let mut seg_probs = [255u8; 3];
    if seg_enabled {
        seg_update_map = d.bit(128) != 0;
        if d.bit(128) != 0 {
            seg_abs = d.bit(128) != 0;
            for i in 0..4 { if d.bit(128) != 0 { seg_q[i] = d.signed_lit(7); } }
            for _ in 0..4 { if d.bit(128) != 0 { let _ = d.signed_lit(6); } }
        }
        if seg_update_map {
            for i in 0..3 { if d.bit(128) != 0 { seg_probs[i] = d.lit(8) as u8; } }
        }
    }

    // Loop filter header (skip values)
    let _lf_type = d.bit(128);
    let _lf_level = d.lit(6);
    let _lf_sharp = d.lit(3);
    if d.bit(128) != 0 {
        if d.bit(128) != 0 {
            for _ in 0..4 { if d.bit(128) != 0 { let _ = d.signed_lit(6); } }
            for _ in 0..4 { if d.bit(128) != 0 { let _ = d.signed_lit(6); } }
        }
    }

    // Token partitions
    let log2_parts = d.lit(2) as usize;
    let num_parts = 1usize << log2_parts;
    let mut part_off = 10 + first_part;
    let mut part_sizes = vec![0usize; num_parts];
    if num_parts > 1 {
        if part_off + (num_parts - 1) * 3 > data.len() { return None; }
        for i in 0..(num_parts - 1) {
            part_sizes[i] = (data[part_off] as usize)
                | ((data[part_off + 1] as usize) << 8)
                | ((data[part_off + 2] as usize) << 16);
            part_off += 3;
        }
    }
    let mut token_decs: Vec<BoolDec> = Vec::with_capacity(num_parts);
    for i in 0..num_parts {
        let end = if i + 1 == num_parts { data.len() } else { (part_off + part_sizes[i]).min(data.len()) };
        if part_off > data.len() { return None; }
        token_decs.push(BoolDec::new(&data[part_off..end]));
        part_off = end;
    }

    // Quantization indices
    let base_qi = d.lit(7) as i32;
    let y_dc_d = if d.bit(128) != 0 { d.signed_lit(4) } else { 0 };
    let y2_dc_d = if d.bit(128) != 0 { d.signed_lit(4) } else { 0 };
    let y2_ac_d = if d.bit(128) != 0 { d.signed_lit(4) } else { 0 };
    let uv_dc_d = if d.bit(128) != 0 { d.signed_lit(4) } else { 0 };
    let uv_ac_d = if d.bit(128) != 0 { d.signed_lit(4) } else { 0 };
    let mut quants = [build_quant(base_qi, y_dc_d, y2_dc_d, y2_ac_d, uv_dc_d, uv_ac_d); 4];
    if seg_enabled {
        for i in 0..4 {
            let qi = if seg_abs { seg_q[i] } else { base_qi + seg_q[i] };
            quants[i] = build_quant(qi, y_dc_d, y2_dc_d, y2_ac_d, uv_dc_d, uv_ac_d);
        }
    }

    let _refresh_probs = d.bit(128);
    let mut coeff_probs = DEFAULT_COEFF_PROBS;
    for i in 0..4 {
        for j in 0..8 {
            for k in 0..3 {
                for l in 0..11 {
                    if d.bit(COEFF_UPDATE_PROBS[i][j][k][l]) != 0 {
                        coeff_probs[i][j][k][l] = d.lit(8) as u8;
                    }
                }
            }
        }
    }
    let mb_no_skip = d.bit(128) != 0;
    let prob_skip = if mb_no_skip { d.lit(8) as u8 } else { 0 };

    let mb_w = (width + 15) / 16;
    let mb_h = (height + 15) / 16;
    let y_stride = mb_w * 16;
    let uv_stride = mb_w * 8;
    let mut y_plane = vec![128u8; y_stride * mb_h * 16];
    let mut u_plane = vec![128u8; uv_stride * mb_h * 8];
    let mut v_plane = vec![128u8; uv_stride * mb_h * 8];

    let mut top_bmode = vec![0i8; mb_w * 4];
    let mut top_nz_y = vec![0u8; mb_w * 4];
    let mut top_nz_u = vec![0u8; mb_w * 2];
    let mut top_nz_v = vec![0u8; mb_w * 2];
    let mut top_nz_y2 = vec![0u8; mb_w];

    for mby in 0..mb_h {
        let mut left_bmode = [0i8; 4];
        let mut left_nz_y = [0u8; 4];
        let mut left_nz_u = [0u8; 2];
        let mut left_nz_v = [0u8; 2];
        let mut left_nz_y2 = 0u8;
        let td = &mut token_decs[mby % num_parts];

        for mbx in 0..mb_w {
            let seg_id = if seg_enabled && seg_update_map {
                let b0 = d.bit(seg_probs[0]);
                let b1 = d.bit(if b0 == 0 { seg_probs[1] } else { seg_probs[2] });
                ((b0 << 1) | b1) as usize
            } else { 0 };
            let q = quants[seg_id];
            let skip_coeffs = if mb_no_skip { d.bit(prob_skip) != 0 } else { false };
            let y_mode = d.tree(&KF_YMODE_TREE, &KF_YMODE_PROBS);
            let mut bmodes = [0i8; 16];
            if y_mode == 4 {
                for sy in 0..4 {
                    for sx in 0..4 {
                        let a = top_bmode[mbx * 4 + sx] as usize;
                        let l = left_bmode[sy] as usize;
                        let bm = d.tree(&BMODE_TREE, &KF_BMODE_PROBS[a.min(9)][l.min(9)]);
                        bmodes[sy * 4 + sx] = bm;
                        top_bmode[mbx * 4 + sx] = bm;
                        left_bmode[sy] = bm;
                    }
                }
            } else {
                let mapped = match y_mode { 1 => 2, 2 => 3, 3 => 1, _ => 0 };
                for sx in 0..4 { top_bmode[mbx * 4 + sx] = mapped; }
                left_bmode = [mapped; 4];
            }
            let uv_mode = d.tree(&UV_MODE_TREE, &KF_UV_MODE_PROBS);

            let ox = mbx * 16;
            let oy = mby * 16;
            if y_mode != 4 {
                predict_nxn(&mut y_plane, y_stride, ox, oy, 16, y_mode);
            }

            let mut y2_dc = [0i32; 16];
            if !skip_coeffs {
                if y_mode != 4 {
                    let mut raw_y2 = [0i32; 16];
                    let ctx = (top_nz_y2[mbx] + left_nz_y2) as usize;
                    let nz = decode_coeffs(td, &coeff_probs, 1, 0, q.y2_dc, q.y2_ac, ctx, &mut raw_y2);
                    top_nz_y2[mbx] = nz as u8;
                    left_nz_y2 = nz as u8;
                    if nz { iwht_4x4(&raw_y2, &mut y2_dc); }
                }
                let btype = if y_mode == 4 { 3 } else { 0 };
                let first = if y_mode == 4 { 0 } else { 1 };
                for sy in 0..4 {
                    for sx in 0..4 {
                        if y_mode == 4 {
                            predict_4x4(&mut y_plane, y_stride, ox + sx * 4, oy + sy * 4, bmodes[sy * 4 + sx], y_stride);
                        }
                        let mut blk = [0i32; 16];
                        let ctx = (top_nz_y[mbx * 4 + sx] + left_nz_y[sy]) as usize;
                        let nz = decode_coeffs(td, &coeff_probs, btype, first, q.y1_dc, q.y1_ac, ctx, &mut blk);
                        top_nz_y[mbx * 4 + sx] = nz as u8;
                        left_nz_y[sy] = nz as u8;
                        if y_mode != 4 { blk[0] = y2_dc[sy * 4 + sx]; }
                        if nz || blk[0] != 0 {
                            idct_add_4x4(&blk, &mut y_plane, y_stride, ox + sx * 4, oy + sy * 4);
                        }
                    }
                }
            } else {
                if y_mode == 4 {
                    for sy in 0..4 {
                        for sx in 0..4 {
                            predict_4x4(&mut y_plane, y_stride, ox + sx * 4, oy + sy * 4, bmodes[sy * 4 + sx], y_stride);
                        }
                    }
                } else {
                    top_nz_y2[mbx] = 0; left_nz_y2 = 0;
                }
                for sx in 0..4 { top_nz_y[mbx * 4 + sx] = 0; }
                left_nz_y = [0; 4];
            }

            let uox = mbx * 8;
            let uoy = mby * 8;
            predict_nxn(&mut u_plane, uv_stride, uox, uoy, 8, uv_mode);
            predict_nxn(&mut v_plane, uv_stride, uox, uoy, 8, uv_mode);
            if !skip_coeffs {
                for sy in 0..2 {
                    for sx in 0..2 {
                        let mut blk = [0i32; 16];
                        let ctx = (top_nz_u[mbx * 2 + sx] + left_nz_u[sy]) as usize;
                        let nz = decode_coeffs(td, &coeff_probs, 2, 0, q.uv_dc, q.uv_ac, ctx, &mut blk);
                        top_nz_u[mbx * 2 + sx] = nz as u8;
                        left_nz_u[sy] = nz as u8;
                        if nz { idct_add_4x4(&blk, &mut u_plane, uv_stride, uox + sx * 4, uoy + sy * 4); }
                    }
                }
                for sy in 0..2 {
                    for sx in 0..2 {
                        let mut blk = [0i32; 16];
                        let ctx = (top_nz_v[mbx * 2 + sx] + left_nz_v[sy]) as usize;
                        let nz = decode_coeffs(td, &coeff_probs, 2, 0, q.uv_dc, q.uv_ac, ctx, &mut blk);
                        top_nz_v[mbx * 2 + sx] = nz as u8;
                        left_nz_v[sy] = nz as u8;
                        if nz { idct_add_4x4(&blk, &mut v_plane, uv_stride, uox + sx * 4, uoy + sy * 4); }
                    }
                }
            } else {
                for sx in 0..2 { top_nz_u[mbx * 2 + sx] = 0; top_nz_v[mbx * 2 + sx] = 0; }
                left_nz_u = [0; 2]; left_nz_v = [0; 2];
            }
        }
    }

    let mut rgba = vec![255u8; width * height * 4];
    for y in 0..height {
        let uvy = (y >> 1) * uv_stride;
        for x in 0..width {
            let yv = y_plane[y * y_stride + x] as f32;
            let uvx = x >> 1;
            let cb = u_plane[uvy + uvx] as f32 - 128.0;
            let cr = v_plane[uvy + uvx] as f32 - 128.0;
            let o = (y * width + x) * 4;
            rgba[o]     = ((yv - 16.0) * 1.164 + 1.596 * cr).round().clamp(0.0, 255.0) as u8;
            rgba[o + 1] = ((yv - 16.0) * 1.164 - 0.391 * cb - 0.813 * cr).round().clamp(0.0, 255.0) as u8;
            rgba[o + 2] = ((yv - 16.0) * 1.164 + 2.018 * cb).round().clamp(0.0, 255.0) as u8;
        }
    }
    Some((width as u32, height as u32, rgba))
}
