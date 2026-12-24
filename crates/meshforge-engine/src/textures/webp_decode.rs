// Clean-room MIT Pure-Rust WebP Decoder (RIFF WEBP + VP8L Lossless + ALPH + VP8 Lossy delegation)
// Follows RFC 9649 (WebP) with 0 extra crates.

use super::webp_vp8::decode_vp8_lossy_rgba;

struct LsbBits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}

impl<'a> LsbBits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, buf: 0, bits: 0 }
    }

    #[inline]
    fn fill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf |= (self.data[self.pos] as u64) << self.bits;
            self.pos += 1;
            self.bits += 8;
        }
    }

    #[inline]
    fn read_bits(&mut self, n: u32) -> u32 {
        if n == 0 { return 0; }
        if self.bits < n { self.fill(); }
        let v = (self.buf & ((1u64 << n) - 1)) as u32;
        self.buf >>= n;
        self.bits = self.bits.saturating_sub(n);
        v
    }

    #[inline]
    fn peek_bits(&mut self, n: u32) -> u32 {
        if self.bits < n { self.fill(); }
        (self.buf & ((1u64 << n) - 1)) as u32
    }

    #[inline]
    fn drop_bits(&mut self, n: u32) {
        self.buf >>= n;
        self.bits = self.bits.saturating_sub(n);
    }
}

#[derive(Clone)]
struct PrefixCode {
    max_bits: u32,
    // Fast lookup table for <= 10 bits, fallback tree/linear for > 10 bits
    fast_sym: Vec<u16>,
    fast_len: Vec<u8>,
    slow: Vec<(u32, u8, u16)>, // (rev_code, len, sym)
}

impl PrefixCode {
    fn single(sym: u16) -> Self {
        Self { max_bits: 0, fast_sym: vec![sym], fast_len: vec![0], slow: Vec::new() }
    }

    fn from_lengths(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0u32; 16];
        let mut max_bits = 0u32;
        let mut nonzero = 0usize;
        let mut single_sym = 0u16;
        for (s, &l) in lengths.iter().enumerate() {
            if l > 15 { return None; }
            if l > 0 {
                counts[l as usize] += 1;
                max_bits = max_bits.max(l as u32);
                nonzero += 1;
                single_sym = s as u16;
            }
        }
        if nonzero == 0 { return Some(Self::single(0)); }
        if nonzero == 1 { return Some(Self::single(single_sym)); }

        let mut next_code = [0u32; 16];
        let mut code = 0u32;
        for b in 1..=15 {
            code = (code + counts[b - 1]) << 1;
            next_code[b] = code;
        }

        let fast_bits = max_bits.min(10);
        let fast_sz = 1usize << fast_bits;
        let mut fast_sym = vec![0u16; fast_sz];
        let mut fast_len = vec![0u8; fast_sz];
        let mut slow = Vec::new();

        for (sym, &l) in lengths.iter().enumerate() {
            if l == 0 { continue; }
            let c = next_code[l as usize];
            next_code[l as usize] += 1;
            let rev = reverse_bits(c, l as u32);
            if (l as u32) <= fast_bits {
                let step = 1usize << l;
                let mut idx = rev as usize;
                while idx < fast_sz {
                    fast_sym[idx] = sym as u16;
                    fast_len[idx] = l;
                    idx += step;
                }
            } else {
                slow.push((rev, l, sym as u16));
            }
        }
        Some(Self { max_bits, fast_sym, fast_len, slow })
    }

    #[inline]
    fn decode(&self, br: &mut LsbBits) -> Option<u16> {
        if self.max_bits == 0 {
            return Some(self.fast_sym[0]);
        }
        let fast_bits = self.max_bits.min(10);
        let idx = br.peek_bits(fast_bits) as usize;
        let l = self.fast_len[idx];
        if l > 0 {
            br.drop_bits(l as u32);
            return Some(self.fast_sym[idx]);
        }
        let peek = br.peek_bits(self.max_bits);
        for &(rev, len, sym) in &self.slow {
            if (peek & ((1u32 << len) - 1)) == rev {
                br.drop_bits(len as u32);
                return Some(sym);
            }
        }
        None
    }
}

#[inline]
fn reverse_bits(mut v: u32, len: u32) -> u32 {
    let mut r = 0u32;
    for _ in 0..len {
        r = (r << 1) | (v & 1);
        v >>= 1;
    }
    r
}

fn read_prefix_code(br: &mut LsbBits, alphabet_size: usize) -> Option<PrefixCode> {
    let simple = br.read_bits(1);
    if simple == 1 {
        let num_syms = br.read_bits(1) + 1;
        let is_first_8 = br.read_bits(1);
        let s0 = br.read_bits(if is_first_8 == 1 { 8 } else { 1 }) as usize;
        if num_syms == 1 {
            return Some(PrefixCode::single(s0 as u16));
        }
        let s1 = br.read_bits(8) as usize;
        let mut lens = vec![0u8; alphabet_size.max(s0 + 1).max(s1 + 1)];
        lens[s0] = 1;
        lens[s1] = 1;
        return PrefixCode::from_lengths(&lens);
    }

    const CL_ORDER: [usize; 19] = [17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let num_cl = (br.read_bits(4) + 4) as usize;
    let mut cl_lens = [0u8; 19];
    for i in 0..num_cl.min(19) {
        cl_lens[CL_ORDER[i]] = br.read_bits(3) as u8;
    }
    let cl_code = PrefixCode::from_lengths(&cl_lens)?;
    let max_sym = if br.read_bits(1) == 1 {
        let len_nbits = 2 + 2 * br.read_bits(3);
        (2 + br.read_bits(len_nbits) as usize).min(alphabet_size)
    } else {
        alphabet_size
    };

    let mut lens = vec![0u8; alphabet_size];
    let mut prev = 8u8;
    let mut sym = 0usize;
    let mut rem = max_sym;
    while sym < alphabet_size && rem > 0 {
        let code = cl_code.decode(br)?;
        rem -= 1;
        match code {
            0..=15 => {
                lens[sym] = code as u8;
                if code > 0 { prev = code as u8; }
                sym += 1;
            }
            16 => {
                let rep = (br.read_bits(2) + 3) as usize;
                for _ in 0..rep {
                    if sym < alphabet_size { lens[sym] = prev; sym += 1; }
                }
            }
            17 => {
                let rep = (br.read_bits(3) + 3) as usize;
                sym = (sym + rep).min(alphabet_size);
            }
            18 => {
                let rep = (br.read_bits(7) + 11) as usize;
                sym = (sym + rep).min(alphabet_size);
            }
            _ => return None,
        }
    }
    PrefixCode::from_lengths(&lens)
}

#[inline]
fn decode_lz77_prefix(br: &mut LsbBits, sym: u32) -> usize {
    if sym < 4 { return (sym + 1) as usize; }
    let extra = (sym - 2) >> 1;
    let offset = (2 + (sym & 1)) << extra;
    (offset + br.read_bits(extra) + 1) as usize
}

const DIST_MAP: [(i8, i8); 120] = [
    (0,1),(1,0),(1,1),(-1,1),(0,2),(2,0),(1,2),(-1,2),(2,1),(-2,1),(2,2),(-2,2),
    (0,3),(3,0),(1,3),(-1,3),(3,1),(-3,1),(2,3),(-2,3),(3,2),(-3,2),(0,4),(4,0),
    (1,4),(-1,4),(4,1),(-4,1),(3,3),(-3,3),(2,4),(-2,4),(4,2),(-4,2),(0,5),(3,4),
    (-3,4),(4,3),(-4,3),(5,0),(1,5),(-1,5),(5,1),(-5,1),(2,5),(-2,5),(5,2),(-5,2),
    (4,4),(-4,4),(3,5),(-3,5),(5,3),(-5,3),(0,6),(6,0),(1,6),(-1,6),(6,1),(-6,1),
    (2,6),(-2,6),(6,2),(-6,2),(4,5),(-4,5),(5,4),(-5,4),(3,6),(-3,6),(6,3),(-6,3),
    (0,7),(7,0),(1,7),(-1,7),(5,5),(-5,5),(7,1),(-7,1),(4,6),(-4,6),(6,4),(-6,4),
    (2,7),(-2,7),(7,2),(-7,2),(3,7),(-3,7),(7,3),(-7,3),(5,6),(-5,6),(6,5),(-6,5),
    (8,0),(4,7),(-4,7),(7,4),(-7,4),(8,1),(8,2),(6,6),(-6,6),(8,3),(5,7),(-5,7),
    (7,5),(-7,5),(8,4),(6,7),(-6,7),(7,6),(-7,6),(8,5),(7,7),(-7,7),(8,6),(8,7),
];

enum Vp8lTransform {
    Predictor { size_bits: u32, bw: usize, data: Vec<u32> },
    Color { size_bits: u32, bw: usize, data: Vec<u32> },
    SubtractGreen,
    ColorIndexing { width_bits: u32, palette: Vec<u32>, orig_w: usize },
}

fn decode_vp8l_image_data(br: &mut LsbBits, w: usize, h: usize, is_main: bool) -> Option<Vec<u32>> {
    let color_cache_bits = if br.read_bits(1) == 1 {
        let cb = br.read_bits(4);
        if cb == 0 || cb > 11 { return None; }
        cb
    } else {
        0
    };
    let cache_sz = if color_cache_bits > 0 { 1usize << color_cache_bits } else { 0 };
    let mut cache = vec![0u32; cache_sz];

    let (meta_bits, meta_w, meta_img, num_groups) = if is_main && br.read_bits(1) == 1 {
        let mb = br.read_bits(3) + 2;
        let mw = (w + (1 << mb) - 1) >> mb;
        let mh = (h + (1 << mb) - 1) >> mb;
        let mi = decode_vp8l_image_data(br, mw, mh, false)?;
        let mut max_g = 0usize;
        for &p in &mi {
            let g = ((p >> 8) & 0xFFFF) as usize;
            max_g = max_g.max(g);
        }
        (mb, mw, mi, max_g + 1)
    } else {
        (0, 0, Vec::new(), 1)
    };

    let green_alpha = 256 + 24 + cache_sz;
    let mut groups: Vec<[PrefixCode; 5]> = Vec::with_capacity(num_groups);
    for _ in 0..num_groups {
        let c0 = read_prefix_code(br, green_alpha)?;
        let c1 = read_prefix_code(br, 256)?;
        let c2 = read_prefix_code(br, 256)?;
        let c3 = read_prefix_code(br, 256)?;
        let c4 = read_prefix_code(br, 40)?;
        groups.push([c0, c1, c2, c3, c4]);
    }

    let total = w * h;
    let mut argb = vec![0u32; total];
    let mut i = 0usize;
    while i < total {
        let gidx = if meta_bits > 0 {
            let x = i % w;
            let y = i / w;
            ((meta_img[(y >> meta_bits) * meta_w + (x >> meta_bits)] >> 8) & 0xFFFF) as usize
        } else {
            0
        };
        let grp = &groups[gidx.min(groups.len() - 1)];
        let sym = grp[0].decode(br)? as usize;
        if sym < 256 {
            let g = sym as u32;
            let r = grp[1].decode(br)? as u32;
            let b = grp[2].decode(br)? as u32;
            let a = grp[3].decode(br)? as u32;
            let px = (a << 24) | (r << 16) | (g << 8) | b;
            argb[i] = px;
            if color_cache_bits > 0 {
                let hidx = (px.wrapping_mul(0x1e35a7bd) >> (32 - color_cache_bits)) as usize;
                cache[hidx] = px;
            }
            i += 1;
        } else if sym < 256 + 24 {
            let len = decode_lz77_prefix(br, (sym - 256) as u32);
            let dsym = grp[4].decode(br)? as u32;
            let dist_code = decode_lz77_prefix(br, dsym);
            let dist = if dist_code <= 120 {
                let (xi, yi) = DIST_MAP[dist_code - 1];
                let d = (yi as isize) * (w as isize) + (xi as isize);
                d.max(1) as usize
            } else {
                dist_code - 120
            };
            if dist > i { return None; }
            for _ in 0..len {
                if i >= total { break; }
                let px = argb[i - dist];
                argb[i] = px;
                if color_cache_bits > 0 {
                    let hidx = (px.wrapping_mul(0x1e35a7bd) >> (32 - color_cache_bits)) as usize;
                    cache[hidx] = px;
                }
                i += 1;
            }
        } else {
            let cidx = sym - (256 + 24);
            let px = *cache.get(cidx)?;
            argb[i] = px;
            i += 1;
        }
    }
    Some(argb)
}

#[inline]
fn add_argb(a: u32, b: u32) -> u32 {
    let aa = ((a >> 24) + (b >> 24)) & 0xFF;
    let rr = (((a >> 16) & 0xFF) + ((b >> 16) & 0xFF)) & 0xFF;
    let gg = (((a >> 8) & 0xFF) + ((b >> 8) & 0xFF)) & 0xFF;
    let bb = ((a & 0xFF) + (b & 0xFF)) & 0xFF;
    (aa << 24) | (rr << 16) | (gg << 8) | bb
}

#[inline]
fn avg2(a: u32, b: u32) -> u32 {
    (((a ^ b) & 0xfefefefe) >> 1) + (a & b)
}

#[inline]
fn clamp_add_sub_full(a: u32, b: u32, c: u32) -> u32 {
    let mut out = 0u32;
    for sh in [0, 8, 16, 24] {
        let v = (((a >> sh) & 0xFF) as i32 + ((b >> sh) & 0xFF) as i32 - ((c >> sh) & 0xFF) as i32).clamp(0, 255) as u32;
        out |= v << sh;
    }
    out
}

#[inline]
fn clamp_add_sub_half(a: u32, b: u32) -> u32 {
    let mut out = 0u32;
    for sh in [0, 8, 16, 24] {
        let av = ((a >> sh) & 0xFF) as i32;
        let bv = ((b >> sh) & 0xFF) as i32;
        let v = (av + (av - bv) / 2).clamp(0, 255) as u32;
        out |= v << sh;
    }
    out
}

#[inline]
fn select_pred(l: u32, t: u32, tl: u32) -> u32 {
    let mut dl = 0i32;
    let mut dt = 0i32;
    for sh in [0, 8, 16, 24] {
        let lv = ((l >> sh) & 0xFF) as i32;
        let tv = ((t >> sh) & 0xFF) as i32;
        let tlv = ((tl >> sh) & 0xFF) as i32;
        let p = lv + tv - tlv;
        dl += (p - lv).abs();
        dt += (p - tv).abs();
    }
    if dl < dt { l } else { t }
}

pub(super) fn decode_vp8l_raw(data: &[u8], known_wh: Option<(usize, usize)>) -> Option<(u32, u32, Vec<u32>)> {
    let mut br = LsbBits::new(data);
    let (orig_w, orig_h) = if let Some(wh) = known_wh {
        wh
    } else {
        if br.read_bits(8) != 0x2F { return None; }
        let w = br.read_bits(14) as usize + 1;
        let h = br.read_bits(14) as usize + 1;
        let _alpha = br.read_bits(1);
        if br.read_bits(3) != 0 { return None; }
        (w, h)
    };
    if orig_w == 0 || orig_h == 0 || orig_w > 8192 || orig_h > 8192 { return None; }

    let mut cur_w = orig_w;
    let mut transforms = Vec::new();
    while br.read_bits(1) == 1 {
        let ttype = br.read_bits(2);
        match ttype {
            0 => {
                let sb = br.read_bits(3) + 2;
                let bw = (cur_w + (1 << sb) - 1) >> sb;
                let bh = (orig_h + (1 << sb) - 1) >> sb;
                let d = decode_vp8l_image_data(&mut br, bw, bh, false)?;
                transforms.push(Vp8lTransform::Predictor { size_bits: sb, bw, data: d });
            }
            1 => {
                let sb = br.read_bits(3) + 2;
                let bw = (cur_w + (1 << sb) - 1) >> sb;
                let bh = (orig_h + (1 << sb) - 1) >> sb;
                let d = decode_vp8l_image_data(&mut br, bw, bh, false)?;
                transforms.push(Vp8lTransform::Color { size_bits: sb, bw, data: d });
            }
            2 => transforms.push(Vp8lTransform::SubtractGreen),
            3 => {
                let psz = br.read_bits(8) as usize + 1;
                let mut pal = decode_vp8l_image_data(&mut br, psz, 1, false)?;
                for i in 1..pal.len() { pal[i] = add_argb(pal[i], pal[i - 1]); }
                let wb = if psz <= 2 { 3 } else if psz <= 4 { 2 } else if psz <= 16 { 1 } else { 0 };
                let prev_w = cur_w;
                cur_w = (cur_w + (1 << wb) - 1) >> wb;
                transforms.push(Vp8lTransform::ColorIndexing { width_bits: wb, palette: pal, orig_w: prev_w });
            }
            _ => return None,
        }
    }

    let mut argb = decode_vp8l_image_data(&mut br, cur_w, orig_h, true)?;
    let mut w = cur_w;
    for tr in transforms.into_iter().rev() {
        match tr {
            Vp8lTransform::SubtractGreen => {
                for p in &mut argb {
                    let g = (*p >> 8) & 0xFF;
                    let r = ((*p >> 16) + g) & 0xFF;
                    let b = (*p + g) & 0xFF;
                    *p = (*p & 0xFF00FF00) | (r << 16) | b;
                }
            }
            Vp8lTransform::Color { size_bits, bw, data } => {
                for y in 0..orig_h {
                    for x in 0..w {
                        let cte = data[(y >> size_bits) * bw + (x >> size_bits)];
                        let g2r = (cte & 0xFF) as i8 as i32;
                        let g2b = ((cte >> 8) & 0xFF) as i8 as i32;
                        let r2b = ((cte >> 16) & 0xFF) as i8 as i32;
                        let p = argb[y * w + x];
                        let g = ((p >> 8) & 0xFF) as i8 as i32;
                        let mut r = ((p >> 16) & 0xFF) as i32 + ((g2r * g) >> 5);
                        r &= 0xFF;
                        let b = ((p & 0xFF) as i32 + ((g2b * g) >> 5) + ((r2b * (r as i8 as i32)) >> 5)) & 0xFF;
                        argb[y * w + x] = (p & 0xFF00FF00) | ((r as u32) << 16) | (b as u32);
                    }
                }
            }
            Vp8lTransform::Predictor { size_bits, bw, data } => {
                argb[0] = add_argb(argb[0], 0xFF000000);
                for x in 1..w { argb[x] = add_argb(argb[x], argb[x - 1]); }
                for y in 1..orig_h {
                    argb[y * w] = add_argb(argb[y * w], argb[(y - 1) * w]);
                    for x in 1..w {
                        let mode = (data[(y >> size_bits) * bw + (x >> size_bits)] >> 8) & 0xFF;
                        let l = argb[y * w + x - 1];
                        let t = argb[(y - 1) * w + x];
                        let tl = argb[(y - 1) * w + x - 1];
                        let tr_p = if x + 1 < w { argb[(y - 1) * w + x + 1] } else { argb[y * w] };
                        let pred = match mode {
                            0 => 0xFF000000,
                            1 => l,
                            2 => t,
                            3 => tr_p,
                            4 => tl,
                            5 => avg2(avg2(l, tr_p), t),
                            6 => avg2(l, tl),
                            7 => avg2(l, t),
                            8 => avg2(tl, t),
                            9 => avg2(t, tr_p),
                            10 => avg2(avg2(l, tl), avg2(t, tr_p)),
                            11 => select_pred(l, t, tl),
                            12 => clamp_add_sub_full(l, t, tl),
                            13 => clamp_add_sub_half(avg2(l, t), tl),
                            _ => 0xFF000000,
                        };
                        argb[y * w + x] = add_argb(argb[y * w + x], pred);
                    }
                }
            }
            Vp8lTransform::ColorIndexing { width_bits, palette, orig_w: ow } => {
                let mut expanded = vec![0u32; ow * orig_h];
                let ppb = 1usize << width_bits;
                let bpp = 8 >> width_bits;
                let mask = (1u32 << bpp) - 1;
                for y in 0..orig_h {
                    for x in 0..ow {
                        let packed = (argb[y * w + (x >> width_bits)] >> 8) & 0xFF;
                        let idx = ((packed >> ((x & (ppb - 1)) * bpp)) & mask) as usize;
                        expanded[y * ow + x] = palette.get(idx).copied().unwrap_or(0);
                    }
                }
                argb = expanded;
                w = ow;
            }
        }
    }
    Some((w as u32, orig_h as u32, argb))
}

fn apply_alpha_chunk(rgba: &mut [u8], w: usize, h: usize, alph: &[u8]) {
    if alph.is_empty() { return; }
    let flags = alph[0];
    let comp = flags & 0x03;
    let filter = (flags >> 2) & 0x03;
    let payload = &alph[1..];
    let mut plane = if comp == 0 {
        if payload.len() < w * h { return; }
        payload[..w * h].to_vec()
    } else if comp == 1 {
        let Some((_, _, argb)) = decode_vp8l_raw(payload, Some((w, h))) else { return; };
        argb.iter().map(|&p| ((p >> 8) & 0xFF) as u8).collect()
    } else {
        return;
    };
    match filter {
        1 => {
            for y in 0..h {
                for x in 0..w {
                    let p = if x > 0 { plane[y * w + x - 1] } else if y > 0 { plane[(y - 1) * w] } else { 0 };
                    plane[y * w + x] = plane[y * w + x].wrapping_add(p);
                }
            }
        }
        2 => {
            for y in 0..h {
                for x in 0..w {
                    let p = if y > 0 { plane[(y - 1) * w + x] } else if x > 0 { plane[x - 1] } else { 0 };
                    plane[y * w + x] = plane[y * w + x].wrapping_add(p);
                }
            }
        }
        3 => {
            for y in 0..h {
                for x in 0..w {
                    let p = if x == 0 && y == 0 { 0 }
                    else if y == 0 { plane[x - 1] }
                    else if x == 0 { plane[(y - 1) * w] }
                    else {
                        let a = plane[y * w + x - 1] as i32;
                        let b = plane[(y - 1) * w + x] as i32;
                        let c = plane[(y - 1) * w + x - 1] as i32;
                        (a + b - c).clamp(0, 255) as u8
                    };
                    plane[y * w + x] = plane[y * w + x].wrapping_add(p);
                }
            }
        }
        _ => {}
    }
    for i in 0..(w * h) {
        rgba[i * 4 + 3] = plane[i];
    }
}

pub(crate) fn decode_webp_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let mut pos = 12usize;
    let mut alph_chunk: Option<&[u8]> = None;
    let mut vp8l_chunk: Option<&[u8]> = None;
    let mut vp8_chunk: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let clen = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        let d0 = pos + 8;
        if d0 + clen > bytes.len() { break; }
        let payload = &bytes[d0..d0 + clen];
        match tag {
            b"ALPH" => alph_chunk = Some(payload),
            b"VP8L" => { vp8l_chunk = Some(payload); break; }
            b"VP8 " => { vp8_chunk = Some(payload); break; }
            _ => {}
        }
        pos = d0 + clen + (clen & 1);
    }
    if let Some(chunk) = vp8l_chunk {
        let (w, h, argb) = decode_vp8l_raw(chunk, None)?;
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for (i, &p) in argb.iter().enumerate() {
            rgba[i * 4]     = ((p >> 16) & 0xFF) as u8;
            rgba[i * 4 + 1] = ((p >> 8) & 0xFF) as u8;
            rgba[i * 4 + 2] = (p & 0xFF) as u8;
            rgba[i * 4 + 3] = ((p >> 24) & 0xFF) as u8;
        }
        return Some((w, h, rgba));
    }
    if let Some(chunk) = vp8_chunk {
        let (w, h, mut rgba) = decode_vp8_lossy_rgba(chunk)?;
        if let Some(a) = alph_chunk {
            apply_alpha_chunk(&mut rgba, w as usize, h as usize, a);
        }
        return Some((w, h, rgba));
    }
    None
}
