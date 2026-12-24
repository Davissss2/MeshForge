// Pure-Rust TrueType (.ttf) Vector Font Parser & 4x4 Supersampled AA Scanline Rasterizer
// Zero external dependencies! Supports Nunito / Montserrat / Fredoka / system TTFs + custom font_path.
// Decodes SFNT tables (head, hhea, maxp, cmap fmt 4/12, loca, glyf simple & compound, hmtx).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::draw::Canvas;

static NEXT_FONT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy)]
struct TableEntry {
    offset: usize,
    length: usize,
}

#[derive(Clone)]
struct GlyphContours {
    contours: Vec<Vec<(f32, f32, bool)>>, // (x, y, on_curve) in font units
}

pub struct TtfFont {
    font_id: u64,
    data: Vec<u8>,
    units_per_em: f32,
    cap_ratio: f32,
    loca_is_long: bool,
    num_glyphs: u16,
    num_h_metrics: u16,
    cmap_fmt4: Option<usize>,
    cmap_fmt12: Option<usize>,
    loca_off: usize,
    glyf_off: usize,
    glyf_len: usize,
    hmtx_off: usize,
    kern_pairs: Vec<(u32, i16)>,
}

#[inline]
fn r_u16(b: &[u8], o: usize) -> Option<u16> {
    if o + 2 > b.len() { return None; }
    Some(u16::from_be_bytes([b[o], b[o + 1]]))
}
#[inline]
fn r_i16(b: &[u8], o: usize) -> Option<i16> {
    r_u16(b, o).map(|v| v as i16)
}
#[inline]
fn r_u32(b: &[u8], o: usize) -> Option<u32> {
    if o + 4 > b.len() { return None; }
    Some(u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]))
}

impl TtfFont {
    pub fn from_bytes(data: Vec<u8>) -> Option<Self> {
        let sfnt = r_u32(&data, 0)?;
        // Accept TrueType outlines (0x00010000 or 'true')
        if sfnt != 0x0001_0000 && sfnt != 0x7472_7565 {
            return None;
        }
        let num_tables = r_u16(&data, 4)? as usize;
        let mut tables: HashMap<[u8; 4], TableEntry> = HashMap::with_capacity(num_tables);
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            if rec + 16 > data.len() { break; }
            let tag = [data[rec], data[rec + 1], data[rec + 2], data[rec + 3]];
            let offset = r_u32(&data, rec + 8)? as usize;
            let length = r_u32(&data, rec + 12)? as usize;
            if offset + length <= data.len() {
                tables.insert(tag, TableEntry { offset, length });
            }
        }
        let head = *tables.get(b"head")?;
        let hhea = *tables.get(b"hhea")?;
        let maxp = *tables.get(b"maxp")?;
        let cmap = *tables.get(b"cmap")?;
        let loca = *tables.get(b"loca")?;
        let glyf = *tables.get(b"glyf")?;
        let hmtx = *tables.get(b"hmtx")?;

        let units_per_em = r_u16(&data, head.offset + 18)?.max(64) as f32;
        let loca_is_long = r_i16(&data, head.offset + 50)? != 0;
        let num_h_metrics = r_u16(&data, hhea.offset + 34)?.max(1);
        let num_glyphs = r_u16(&data, maxp.offset + 4)?.max(1);

        let mut cmap_fmt4: Option<usize> = None;
        let mut cmap_fmt12: Option<usize> = None;
        if let Some(num_sub) = r_u16(&data, cmap.offset + 2) {
            for i in 0..num_sub as usize {
                let rec = cmap.offset + 4 + i * 8;
                let Some(pid) = r_u16(&data, rec) else { continue; };
                let Some(eid) = r_u16(&data, rec + 2) else { continue; };
                let Some(rel) = r_u32(&data, rec + 4) else { continue; };
                let sub = cmap.offset + rel as usize;
                let Some(fmt) = r_u16(&data, sub) else { continue; };
                if fmt == 12 && ((pid == 3 && eid == 10) || pid == 0) {
                    cmap_fmt12 = Some(sub);
                } else if fmt == 4 && ((pid == 3 && eid == 1) || pid == 0) {
                    cmap_fmt4 = Some(sub);
                }
            }
        }

        let kern_pairs = tables
            .get(b"kern")
            .map(|k| parse_kern_pairs(&data, k.offset, k.length))
            .unwrap_or_default();

        let mut font = Self {
            font_id: NEXT_FONT_ID.fetch_add(1, Ordering::Relaxed),
            data,
            units_per_em,
            cap_ratio: 0.72,
            loca_is_long,
            num_glyphs,
            num_h_metrics,
            cmap_fmt4,
            cmap_fmt12,
            loca_off: loca.offset,
            glyf_off: glyf.offset,
            glyf_len: glyf.length,
            hmtx_off: hmtx.offset,
            kern_pairs,
        };
        font.cap_ratio = font.compute_cap_height_ratio();
        Some(font)
    }

    pub fn glyph_index(&self, ch: char) -> u16 {
        let cp = ch as u32;
        if let Some(sub) = self.cmap_fmt12 {
            if let Some(ng_raw) = r_u32(&self.data, sub + 12) {
                let max_ng = self.data.len().saturating_sub(sub + 16) / 12;
                let ng = (ng_raw as usize).min(max_ng);
                let mut lo = 0usize;
                let mut hi = ng;
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    let o = sub + 16 + mid * 12;
                    let (Some(s), Some(e), Some(sg)) =
                        (r_u32(&self.data, o), r_u32(&self.data, o + 4), r_u32(&self.data, o + 8))
                    else {
                        break;
                    };
                    if cp < s {
                        hi = mid;
                    } else if cp > e {
                        lo = mid + 1;
                    } else {
                        return ((sg + (cp - s)) as u16).min(self.num_glyphs - 1);
                    }
                }
            }
        }
        if let Some(sub) = self.cmap_fmt4 {
            if cp <= 0xFFFF {
                let c16 = cp as u16;
                let seg_count = (r_u16(&self.data, sub + 6).unwrap_or(0) / 2) as usize;
                let end_arr = sub + 14;
                let start_arr = end_arr + seg_count * 2 + 2;
                let delta_arr = start_arr + seg_count * 2;
                let range_arr = delta_arr + seg_count * 2;
                let mut lo = 0usize;
                let mut hi = seg_count;
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    let Some(end_c) = r_u16(&self.data, end_arr + mid * 2) else {
                        return 0;
                    };
                    if end_c < c16 {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                if lo < seg_count {
                    if let Some(start_c) = r_u16(&self.data, start_arr + lo * 2) {
                        if c16 >= start_c {
                            let delta = r_i16(&self.data, delta_arr + lo * 2).unwrap_or(0);
                            let ro_pos = range_arr + lo * 2;
                            let ro = r_u16(&self.data, ro_pos).unwrap_or(0);
                            let gid = if ro == 0 {
                                (c16 as i32 + delta as i32).rem_euclid(65536) as u16
                            } else {
                                let gpos = ro_pos + ro as usize + (c16 - start_c) as usize * 2;
                                let g = r_u16(&self.data, gpos).unwrap_or(0);
                                if g == 0 {
                                    0
                                } else {
                                    (g as i32 + delta as i32).rem_euclid(65536) as u16
                                }
                            };
                            return gid.min(self.num_glyphs - 1);
                        }
                    }
                }
            }
        }
        0
    }

    #[inline]
    pub fn kern_advance(&self, left_gid: u16, right_gid: u16) -> f32 {
        if self.kern_pairs.is_empty() || left_gid == 0 || right_gid == 0 {
            return 0.0;
        }
        let key = ((left_gid as u32) << 16) | (right_gid as u32);
        match self.kern_pairs.binary_search_by_key(&key, |&(k, _)| k) {
            Ok(idx) => self.kern_pairs[idx].1 as f32,
            Err(_) => 0.0,
        }
    }

    pub fn advance_width(&self, gid: u16) -> f32 {
        let idx = (gid as usize).min(self.num_h_metrics as usize - 1);
        r_u16(&self.data, self.hmtx_off + idx * 4).unwrap_or((self.units_per_em * 0.55) as u16) as f32
    }

    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        if gid >= self.num_glyphs { return None; }
        let (a, b) = if self.loca_is_long {
            let p = self.loca_off + (gid as usize) * 4;
            (r_u32(&self.data, p)? as usize, r_u32(&self.data, p + 4)? as usize)
        } else {
            let p = self.loca_off + (gid as usize) * 2;
            (r_u16(&self.data, p)? as usize * 2, r_u16(&self.data, p + 2)? as usize * 2)
        };
        if b <= a || b > self.glyf_len { return None; }
        Some((self.glyf_off + a, self.glyf_off + b))
    }

    fn decode_glyph(&self, gid: u16, depth: u8) -> Option<GlyphContours> {
        if depth > 4 { return None; }
        let (start, end) = self.glyph_range(gid)?;
        if start + 10 > end { return None; }
        let n_contours = r_i16(&self.data, start)?;
        if n_contours >= 0 {
            let nc = n_contours as usize;
            if nc == 0 { return Some(GlyphContours { contours: Vec::new() }); }
            let mut end_pts = Vec::with_capacity(nc);
            for i in 0..nc {
                end_pts.push(r_u16(&self.data, start + 10 + i * 2)? as usize);
            }
            let n_pts = *end_pts.last()? + 1;
            let ins_off = start + 10 + nc * 2;
            let ins_len = r_u16(&self.data, ins_off)? as usize;
            let mut cur = ins_off + 2 + ins_len;
            let mut flags = Vec::with_capacity(n_pts);
            while flags.len() < n_pts && cur < end {
                let fl = self.data[cur];
                cur += 1;
                flags.push(fl);
                if (fl & 0x08) != 0 && cur < end {
                    let rep = self.data[cur] as usize;
                    cur += 1;
                    for _ in 0..rep {
                        if flags.len() < n_pts { flags.push(fl); }
                    }
                }
            }
            if flags.len() != n_pts { return None; }
            let mut xs = vec![0i32; n_pts];
            let mut x_acc = 0i32;
            for i in 0..n_pts {
                let fl = flags[i];
                let dx = if (fl & 0x02) != 0 {
                    if cur >= end { return None; }
                    let v = self.data[cur] as i32;
                    cur += 1;
                    if (fl & 0x10) != 0 { v } else { -v }
                } else if (fl & 0x10) != 0 {
                    0
                } else {
                    let v = r_i16(&self.data, cur)? as i32;
                    cur += 2;
                    v
                };
                x_acc += dx;
                xs[i] = x_acc;
            }
            let mut ys = vec![0i32; n_pts];
            let mut y_acc = 0i32;
            for i in 0..n_pts {
                let fl = flags[i];
                let dy = if (fl & 0x04) != 0 {
                    if cur >= end { return None; }
                    let v = self.data[cur] as i32;
                    cur += 1;
                    if (fl & 0x20) != 0 { v } else { -v }
                } else if (fl & 0x20) != 0 {
                    0
                } else {
                    let v = r_i16(&self.data, cur)? as i32;
                    cur += 2;
                    v
                };
                y_acc += dy;
                ys[i] = y_acc;
            }
            let mut contours = Vec::with_capacity(nc);
            let mut p0 = 0usize;
            for pe in end_pts {
                let pe = pe.min(n_pts - 1);
                let mut pts = Vec::with_capacity(pe.saturating_sub(p0) + 1);
                for i in p0..=pe {
                    pts.push((xs[i] as f32, ys[i] as f32, (flags[i] & 0x01) != 0));
                }
                contours.push(pts);
                p0 = pe + 1;
            }
            Some(GlyphContours { contours })
        } else {
            // Compound glyph (e.g. accented Spanish characters á, é, í, ó, ú, ñ)
            let mut cur = start + 10;
            let mut all = Vec::new();
            loop {
                if cur + 4 > end { break; }
                let fl = r_u16(&self.data, cur)?;
                let sub_gid = r_u16(&self.data, cur + 2)?;
                cur += 4;
                let (arg1, arg2) = if (fl & 0x0001) != 0 {
                    let a = r_i16(&self.data, cur)? as f32;
                    let b = r_i16(&self.data, cur + 2)? as f32;
                    cur += 4;
                    (a, b)
                } else {
                    if cur + 2 > end { break; }
                    let a = (self.data[cur] as i8) as f32;
                    let b = (self.data[cur + 1] as i8) as f32;
                    cur += 2;
                    (a, b)
                };
                let (mut sx, mut s01, mut s10, mut sy) = (1.0f32, 0.0f32, 0.0f32, 1.0f32);
                if (fl & 0x0008) != 0 {
                    let s = r_i16(&self.data, cur)? as f32 / 16384.0;
                    cur += 2;
                    sx = s; sy = s;
                } else if (fl & 0x0040) != 0 {
                    sx = r_i16(&self.data, cur)? as f32 / 16384.0;
                    sy = r_i16(&self.data, cur + 2)? as f32 / 16384.0;
                    cur += 4;
                } else if (fl & 0x0080) != 0 {
                    sx = r_i16(&self.data, cur)? as f32 / 16384.0;
                    s01 = r_i16(&self.data, cur + 2)? as f32 / 16384.0;
                    s10 = r_i16(&self.data, cur + 4)? as f32 / 16384.0;
                    sy = r_i16(&self.data, cur + 6)? as f32 / 16384.0;
                    cur += 8;
                }
                let (dx, dy) = if (fl & 0x0002) != 0 { (arg1, arg2) } else { (0.0, 0.0) };
                if let Some(sub) = self.decode_glyph(sub_gid, depth + 1) {
                    for c in sub.contours {
                        let tc: Vec<(f32, f32, bool)> = c
                            .into_iter()
                            .map(|(x, y, on)| (x * sx + y * s01 + dx, x * s10 + y * sy + dy, on))
                            .collect();
                        all.push(tc);
                    }
                }
                if (fl & 0x0020) == 0 { break; }
            }
            Some(GlyphContours { contours: all })
        }
    }

    fn compute_cap_height_ratio(&self) -> f32 {
        let gid = self.glyph_index('H');
        if gid != 0 {
            if let Some((start, end)) = self.glyph_range(gid) {
                if end >= start + 10 {
                    let ymax = r_i16(&self.data, start + 8).unwrap_or(0) as f32;
                    if ymax > 10.0 {
                        return (ymax / self.units_per_em).clamp(0.64, 0.78);
                    }
                }
            }
        }
        0.72
    }

    pub fn measure_text(&self, text: &str, px_size: f32) -> i32 {
        let s = px_size / self.units_per_em;
        let sym_font = resolve_symbol_fallback_ttf();
        let mut w = 0.0f32;
        let mut prev_gid: Option<u16> = None;
        for ch in text.chars() {
            if matches!(ch, '★' | '☆' | '✦' | '•' | '·') {
                w += super::font::unicode_symbol_advance(ch, px_size);
                prev_gid = None;
                continue;
            }
            let gid = self.glyph_index(ch);
            if gid != 0 || ch == ' ' {
                if let Some(pg) = prev_gid {
                    w += self.kern_advance(pg, gid) * s;
                }
                w += self.advance_width(gid) * s;
                prev_gid = if gid != 0 { Some(gid) } else { None };
            } else if let Some(ref sf) = sym_font {
                let sgid = sf.glyph_index(ch);
                if sgid != 0 {
                    w += sf.advance_width(sgid) * (px_size / sf.units_per_em);
                } else {
                    w += super::font::unicode_symbol_advance(ch, px_size);
                }
                prev_gid = None;
            } else {
                w += super::font::unicode_symbol_advance(ch, px_size);
                prev_gid = None;
            }
        }
        w.round() as i32
    }

    pub fn draw_text_ex(
        &self,
        canvas: &mut Canvas,
        x0: i32,
        y0: i32,
        text: &str,
        px_size: f32,
        fg: [u8; 3],
        outline: [u8; 3],
        stroke_override: f32,
    ) {
        let cap_h = self.cap_ratio * px_size;
        let baseline_y = y0 as f32 + cap_h;
        let mut cursor_x = x0 as f32;
        let sym_font = resolve_symbol_fallback_ttf();
        let mut prev_gid: Option<u16> = None;
        let self_s = px_size / self.units_per_em;
        let custom_stroke = stroke_override > 0.01;
        let no_stroke = stroke_override < -0.01;

        for ch in text.chars() {
            if ch == ' ' {
                let gid = self.glyph_index(ch);
                if let Some(pg) = prev_gid {
                    cursor_x += self.kern_advance(pg, gid) * self_s;
                }
                cursor_x += self.advance_width(gid) * self_s;
                prev_gid = if gid != 0 { Some(gid) } else { None };
                continue;
            }
            // Crisp procedural AA symbols for game-UI icons (never omitted or thin-stroked by missing TTF tables)
            if matches!(ch, '★' | '☆' | '✦' | '•' | '·') {
                cursor_x += super::font::draw_unicode_symbol_fallback(canvas, cursor_x, y0 as f32, cap_h, px_size, ch, fg, outline);
                prev_gid = None;
                continue;
            }
            let gid = self.glyph_index(ch);
            let (font_ref, use_gid, is_self) = if gid != 0 {
                (Some(self), gid, true)
            } else if let Some(ref sf) = sym_font {
                let sgid = sf.glyph_index(ch);
                if sgid != 0 { (Some(sf.as_ref()), sgid, false) } else { (None, 0, false) }
            } else {
                (None, 0, false)
            };
            let Some(f) = font_ref else {
                cursor_x += super::font::draw_unicode_symbol_fallback(canvas, cursor_x, y0 as f32, cap_h, px_size, ch, fg, outline);
                prev_gid = None;
                continue;
            };
            if is_self {
                if let Some(pg) = prev_gid {
                    cursor_x += self.kern_advance(pg, use_gid) * self_s;
                }
                prev_gid = Some(use_gid);
            } else {
                prev_gid = None;
            }
            let s = px_size / f.units_per_em;
            let stroke_r = if custom_stroke {
                stroke_override.clamp(0.6, 10.0)
            } else {
                (px_size * 0.065).clamp(1.2, 3.2)
            };
            let adv = f.advance_width(use_gid) * s;
            let px_q = (px_size * 4.0).round() as u32;
            let sr_q = (stroke_r * 10.0).round() as u32;
            let gkey = (f.font_id, use_gid, px_q, sr_q);

            let cached = get_or_raster_glyph(gkey, f, use_gid, s, stroke_r);
            let Some(cg) = cached else {
                cursor_x += super::font::draw_unicode_symbol_fallback(canvas, cursor_x, y0 as f32, cap_h, px_size, ch, fg, outline);
                continue;
            };
            if cg.bw > 0 && cg.bh > 0 {
                let fg_luma = (0.2126 * fg[0] as f32 + 0.7152 * fg[1] as f32 + 0.0722 * fg[2] as f32) / 255.0;
                let out_luma = (0.2126 * outline[0] as f32 + 0.7152 * outline[1] as f32 + 0.0722 * outline[2] as f32) / 255.0;
                let use_dark_halo = !no_stroke && (custom_stroke || fg_luma >= 0.42 || out_luma >= 0.72);
                let halo_alpha = if custom_stroke { 0.98 } else { 0.86 };
                let sh_alpha = if custom_stroke { 0.40 } else { 0.32 };
                let ox_base = cursor_x.round() as i32 + cg.rel_x0;
                let oy_base = baseline_y.round() as i32 + cg.rel_y0;
                for by in 0..cg.bh {
                    let py = oy_base + by as i32;
                    let row = by * cg.bw;
                    for bx in 0..cg.bw {
                        let idx = row + bx;
                        let c_u8 = cg.cov[idx];
                        let px = ox_base + bx as i32;
                        if use_dark_halo {
                            let h_u8 = cg.halo[idx];
                            if h_u8 > 5 {
                                let max_n = h_u8 as f32 * (1.0 / 255.0);
                                canvas.blend(px + 1, py + 2, [0, 0, 0], max_n * sh_alpha);
                                canvas.blend(px, py, outline, max_n * halo_alpha);
                            }
                        }
                        if c_u8 > 5 {
                            canvas.blend(px, py, fg, c_u8 as f32 * (1.0 / 255.0));
                        }
                    }
                }
            }
            cursor_x += adv;
        }
    }
}

fn parse_kern_pairs(data: &[u8], kern_off: usize, kern_len: usize) -> Vec<(u32, i16)> {
    let mut pairs: Vec<(u32, i16)> = Vec::new();
    let end = kern_off.saturating_add(kern_len).min(data.len());
    if kern_off + 4 > end {
        return pairs;
    }
    let ver = r_u16(data, kern_off).unwrap_or(u16::MAX);
    if ver == 0 {
        let n_tables = r_u16(data, kern_off + 2).unwrap_or(0) as usize;
        let mut cur = kern_off + 4;
        for _ in 0..n_tables {
            if cur + 6 > end { break; }
            let sub_len = r_u16(data, cur + 2).unwrap_or(0) as usize;
            if sub_len < 6 || cur + sub_len > end { break; }
            let cov = r_u16(data, cur + 4).unwrap_or(0);
            // Format 0, horizontal, non-minimum, non-cross-stream
            if (cov >> 8) == 0 && (cov & 1) != 0 && (cov & 2) == 0 && (cov & 4) == 0 && cur + 14 <= cur + sub_len {
                let n_pairs = r_u16(data, cur + 6).unwrap_or(0) as usize;
                let max_pairs = (sub_len - 14) / 6;
                let count = n_pairs.min(max_pairs);
                pairs.reserve(count);
                for p in 0..count {
                    let o = cur + 14 + p * 6;
                    if let (Some(l), Some(r), Some(v)) = (r_u16(data, o), r_u16(data, o + 2), r_i16(data, o + 4)) {
                        if v != 0 {
                            pairs.push((((l as u32) << 16) | (r as u32), v));
                        }
                    }
                }
            }
            cur += sub_len;
        }
    } else if ver == 1 && kern_off + 8 <= end && r_u16(data, kern_off + 2) == Some(0) {
        let n_tables = r_u32(data, kern_off + 4).unwrap_or(0) as usize;
        let mut cur = kern_off + 8;
        for _ in 0..n_tables {
            if cur + 8 > end { break; }
            let sub_len = r_u32(data, cur).unwrap_or(0) as usize;
            if sub_len < 8 || cur + sub_len > end { break; }
            let cov = r_u16(data, cur + 4).unwrap_or(0);
            if (cov & 0x00FF) == 0 && (cov & 0x8000) == 0 && (cov & 0x4000) == 0 && cur + 16 <= cur + sub_len {
                let n_pairs = r_u16(data, cur + 8).unwrap_or(0) as usize;
                let max_pairs = (sub_len - 16) / 6;
                let count = n_pairs.min(max_pairs);
                pairs.reserve(count);
                for p in 0..count {
                    let o = cur + 16 + p * 6;
                    if let (Some(l), Some(r), Some(v)) = (r_u16(data, o), r_u16(data, o + 2), r_i16(data, o + 4)) {
                        if v != 0 {
                            pairs.push((((l as u32) << 16) | (r as u32), v));
                        }
                    }
                }
            }
            cur += sub_len;
        }
    }
    pairs.sort_unstable_by_key(|&(k, _)| k);
    pairs.dedup_by_key(|p| p.0);
    pairs
}

struct CachedGlyph {
    rel_x0: i32,
    rel_y0: i32,
    bw: usize,
    bh: usize,
    cov: Vec<u8>,
    halo: Vec<u8>,
}

type GlyphKey = (u64, u16, u32, u32);

struct GlyphLru {
    entries: Vec<(GlyphKey, Arc<CachedGlyph>)>,
}

fn glyph_cache() -> &'static Mutex<GlyphLru> {
    static CACHE: OnceLock<Mutex<GlyphLru>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(GlyphLru { entries: Vec::with_capacity(256) }))
}

fn get_or_raster_glyph(key: GlyphKey, f: &TtfFont, gid: u16, s: f32, stroke_r: f32) -> Option<Arc<CachedGlyph>> {
    if let Ok(mut g) = glyph_cache().lock() {
        if let Some(pos) = g.entries.iter().position(|(k, _)| *k == key) {
            let e = g.entries.remove(pos);
            let arc = Arc::clone(&e.1);
            g.entries.push(e);
            return Some(arc);
        }
    }
    let gc = f.decode_glyph(gid, 0).filter(|gc| !gc.contours.is_empty())?;
    let mut edges: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut push_seg = |ax: f32, ay: f32, bx: f32, by: f32| {
        if (ay - by).abs() > 1e-4 {
            edges.push((ax, ay, bx, by));
        }
    };
    for c in &gc.contours {
        if c.len() < 2 { continue; }
        let mut pts: Vec<(f32, f32, bool)> = Vec::with_capacity(c.len() * 2);
        for &(fx, fy, on) in c {
            pts.push((fx * s, -fy * s, on));
        }
        let start_pt = if pts[0].2 {
            (pts[0].0, pts[0].1)
        } else if pts.last().unwrap().2 {
            (pts.last().unwrap().0, pts.last().unwrap().1)
        } else {
            let last = pts.last().unwrap();
            ((pts[0].0 + last.0) * 0.5, (pts[0].1 + last.1) * 0.5)
        };
        let mut cur = start_pt;
        let n = pts.len();
        let mut i = if pts[0].2 { 1 } else { 0 };
        let mut steps = 0;
        while steps < n {
            let p = pts[i % n];
            if p.2 {
                push_seg(cur.0, cur.1, p.0, p.1);
                cur = (p.0, p.1);
                i += 1;
                steps += 1;
            } else {
                let next = pts[(i + 1) % n];
                let end_p = if next.2 {
                    i += 2;
                    steps += 2;
                    (next.0, next.1)
                } else {
                    i += 1;
                    steps += 1;
                    ((p.0 + next.0) * 0.5, (p.1 + next.1) * 0.5)
                };
                let mut prev = cur;
                for k in 1..=6 {
                    let t = k as f32 / 6.0;
                    let u = 1.0 - t;
                    let qx = u * u * cur.0 + 2.0 * u * t * p.0 + t * t * end_p.0;
                    let qy = u * u * cur.1 + 2.0 * u * t * p.1 + t * t * end_p.1;
                    push_seg(prev.0, prev.1, qx, qy);
                    prev = (qx, qy);
                }
                cur = end_p;
            }
        }
        if (cur.0 - start_pt.0).hypot(cur.1 - start_pt.1) > 1e-3 {
            push_seg(cur.0, cur.1, start_pt.0, start_pt.1);
        }
    }
    if edges.is_empty() {
        return Some(Arc::new(CachedGlyph { rel_x0: 0, rel_y0: 0, bw: 0, bh: 0, cov: Vec::new(), halo: Vec::new() }));
    }
    let pad = stroke_r.ceil() as i32 + 1;
    let Some((gx0, gy0, bw, bh, cov)) = rasterize_edges_aa(&edges, pad) else {
        return Some(Arc::new(CachedGlyph { rel_x0: 0, rel_y0: 0, bw: 0, bh: 0, cov: Vec::new(), halo: Vec::new() }));
    };
    let halo = dilate_halo_separable(&cov, bw, bh, stroke_r);
    let arc = Arc::new(CachedGlyph { rel_x0: gx0, rel_y0: gy0, bw, bh, cov, halo });
    if let Ok(mut g) = glyph_cache().lock() {
        if g.entries.len() >= 512 {
            g.entries.drain(0..128);
        }
        g.entries.push((key, Arc::clone(&arc)));
    }
    Some(arc)
}

/// Shared 4x4 supersampled AA scanline rasterizer (non-zero for TTF glyphs, even-odd for compound SVG UI paths).
pub(super) fn rasterize_edges_aa(
    edges: &[(f32, f32, f32, f32)],
    pad: i32,
) -> Option<(i32, i32, usize, usize, Vec<u8>)> {
    rasterize_edges_aa_ex(edges, pad, false)
}

pub(super) fn rasterize_edges_aa_ex(
    edges: &[(f32, f32, f32, f32)],
    pad: i32,
    even_odd: bool,
) -> Option<(i32, i32, usize, usize, Vec<u8>)> {
    if edges.is_empty() {
        return None;
    }
    let (mut mn_x, mut mx_x, mut mn_y, mut mx_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for &(ax, ay, bx, by) in edges {
        mn_x = mn_x.min(ax).min(bx);
        mx_x = mx_x.max(ax).max(bx);
        mn_y = mn_y.min(ay).min(by);
        mx_y = mx_y.max(ay).max(by);
    }
    if !mn_x.is_finite() || !mn_y.is_finite() {
        return None;
    }
    let gx0 = mn_x.floor() as i32 - pad;
    let gx1 = mx_x.ceil() as i32 + pad;
    let gy0 = mn_y.floor() as i32 - pad;
    let gy1 = mx_y.ceil() as i32 + pad;
    let bw = (gx1 - gx0 + 1).clamp(1, 4096) as usize;
    let bh = (gy1 - gy0 + 1).clamp(1, 4096) as usize;
    let mut cov_hits = vec![0u8; bw * bh];
    let sub = [0.125f32, 0.375, 0.625, 0.875];
    let mut xs_hits: Vec<(f32, i32)> = Vec::with_capacity(32);

    for by in 0..bh {
        let py_base = (gy0 + by as i32) as f32;
        for &sy in &sub {
            let y = py_base + sy;
            xs_hits.clear();
            for &(ax, ay, bx, by2) in edges {
                if (ay <= y && by2 > y) || (by2 <= y && ay > y) {
                    let t = (y - ay) / (by2 - ay);
                    xs_hits.push((ax + t * (bx - ax), if by2 > ay { 1 } else { -1 }));
                }
            }
            if xs_hits.is_empty() { continue; }
            xs_hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            for bx in 0..bw {
                let px_base = (gx0 + bx as i32) as f32;
                let mut hits = 0u8;
                for &sx in &sub {
                    let x = px_base + sx;
                    let mut w = 0i32;
                    for &(hx, dir) in &xs_hits {
                        if hx >= x { break; }
                        w += dir;
                    }
                    if if even_odd { (w & 1) != 0 } else { w != 0 } { hits += 1; }
                }
                cov_hits[by * bw + bx] += hits;
            }
        }
    }
    let cov: Vec<u8> = cov_hits
        .into_iter()
        .map(|h| (((h as u16) * 255 + 8) / 16).min(255) as u8)
        .collect();
    Some((gx0, gy0, bw, bh, cov))
}

fn dilate_halo_separable(cov: &[u8], bw: usize, bh: usize, stroke_r: f32) -> Vec<u8> {
    let sr = (stroke_r.ceil() as usize).max(1);
    if stroke_r > 2.2 {
        // True Euclidean circular disk dilation for smooth rounded thick cartoon/display outlines
        let mut kernel: Vec<(isize, isize, u16)> = Vec::new();
        let sri = sr as isize;
        for dy in -sri..=sri {
            for dx in -sri..=sri {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let wf = ((stroke_r + 0.65 - d) / 1.15).clamp(0.0, 1.0);
                if wf > 0.01 {
                    kernel.push((dx, dy, (wf * 256.0).round() as u16));
                }
            }
        }
        let mut halo = vec![0u8; bw * bh];
        for by in 0..bh {
            let row = by * bw;
            for bx in 0..bw {
                let c = cov[row + bx] as u16;
                if c == 0 { continue; }
                for &(dx, dy, w) in &kernel {
                    let nx = bx as isize + dx;
                    let ny = by as isize + dy;
                    if nx >= 0 && nx < bw as isize && ny >= 0 && ny < bh as isize {
                        let v = ((c * w) >> 8).min(255) as u8;
                        let dst = &mut halo[ny as usize * bw + nx as usize];
                        if v > *dst { *dst = v; }
                    }
                }
            }
        }
        return halo;
    }
    let mut w_lut = Vec::with_capacity(sr + 1);
    for d in 0..=sr {
        let wf = ((stroke_r + 0.5 - d as f32) / 1.2).clamp(0.0, 1.0);
        w_lut.push((wf * 256.0).round() as u16);
    }
    let mut tmp = vec![0u8; bw * bh];
    for by in 0..bh {
        let row = by * bw;
        for bx in 0..bw {
            let c = cov[row + bx];
            if c == 255 {
                tmp[row + bx] = 255;
                continue;
            }
            let x_start = bx.saturating_sub(sr);
            let x_end = (bx + sr).min(bw - 1);
            let mut m = c as u16;
            for ox in x_start..=x_end {
                let nc = cov[row + ox] as u16;
                if nc == 0 { continue; }
                let v = (nc * w_lut[bx.abs_diff(ox)]) >> 8;
                if v > m { m = v; }
            }
            tmp[row + bx] = m.min(255) as u8;
        }
    }
    let mut halo = vec![0u8; bw * bh];
    for by in 0..bh {
        let y_start = by.saturating_sub(sr);
        let y_end = (by + sr).min(bh - 1);
        let dst_row = &mut halo[by * bw..(by + 1) * bw];
        for oy in y_start..=y_end {
            let w = w_lut[by.abs_diff(oy)];
            if w == 0 { continue; }
            let src_row = &tmp[oy * bw..(oy + 1) * bw];
            for bx in 0..bw {
                let s = src_row[bx];
                if s == 0 { continue; }
                let v = ((s as u16 * w) >> 8).min(255) as u8;
                if v > dst_row[bx] {
                    dst_row[bx] = v;
                }
            }
        }
    }
    halo
}

enum PathTok {
    Cmd(char),
    Num(f32),
}

fn tokenize_svg_path(d: &str) -> Vec<PathTok> {
    let bytes = d.as_bytes();
    let len = bytes.len();
    let mut toks = Vec::new();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() {
            toks.push(PathTok::Cmd(b as char));
            i += 1;
            continue;
        }
        if b == b'+' || b == b'-' || b == b'.' || b.is_ascii_digit() {
            let start = i;
            if b == b'+' || b == b'-' { i += 1; }
            let mut has_dot = false;
            while i < len {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == b'.' && !has_dot {
                    has_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
                let exp_i = i;
                i += 1;
                if i < len && (bytes[i] == b'+' || bytes[i] == b'-') { i += 1; }
                let dig_s = i;
                while i < len && bytes[i].is_ascii_digit() { i += 1; }
                if i == dig_s { i = exp_i; }
            }
            if let Ok(v) = d[start..i].parse::<f32>() {
                if v.is_finite() {
                    toks.push(PathTok::Num(v));
                }
            }
            continue;
        }
        i += 1;
    }
    toks
}

fn parse_svg_path_edges(d: &str) -> Vec<(f32, f32, f32, f32)> {
    let toks = tokenize_svg_path(d);
    let mut edges: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut push_seg = |ax: f32, ay: f32, bx: f32, by: f32| {
        if (ay - by).abs() > 1e-4 {
            edges.push((ax, ay, bx, by));
        }
    };

    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut has_subpath = false;
    let mut cmd = '\0';
    let mut ti = 0usize;

    let next_num = |toks: &[PathTok], idx: &mut usize| -> Option<f32> {
        if let Some(PathTok::Num(v)) = toks.get(*idx) {
            *idx += 1;
            Some(*v)
        } else {
            None
        }
    };

    while ti < toks.len() {
        if let PathTok::Cmd(c) = toks[ti] {
            cmd = c;
            ti += 1;
            if cmd == 'Z' || cmd == 'z' {
                if has_subpath {
                    push_seg(cx, cy, sx, sy);
                    cx = sx;
                    cy = sy;
                    has_subpath = false;
                }
                continue;
            }
        }
        match cmd {
            'M' | 'm' => {
                let (Some(x), Some(y)) = (next_num(&toks, &mut ti), next_num(&toks, &mut ti)) else { break; };
                if has_subpath {
                    push_seg(cx, cy, sx, sy);
                }
                if cmd == 'm' {
                    cx += x;
                    cy += y;
                    cmd = 'l';
                } else {
                    cx = x;
                    cy = y;
                    cmd = 'L';
                }
                sx = cx;
                sy = cy;
                has_subpath = true;
            }
            'L' | 'l' => {
                let (Some(x), Some(y)) = (next_num(&toks, &mut ti), next_num(&toks, &mut ti)) else { break; };
                let (nx, ny) = if cmd == 'l' { (cx + x, cy + y) } else { (x, y) };
                push_seg(cx, cy, nx, ny);
                cx = nx;
                cy = ny;
                has_subpath = true;
            }
            'H' | 'h' => {
                let Some(x) = next_num(&toks, &mut ti) else { break; };
                let nx = if cmd == 'h' { cx + x } else { x };
                push_seg(cx, cy, nx, cy);
                cx = nx;
            }
            'V' | 'v' => {
                let Some(y) = next_num(&toks, &mut ti) else { break; };
                let ny = if cmd == 'v' { cy + y } else { y };
                push_seg(cx, cy, cx, ny);
                cy = ny;
            }
            'Q' | 'q' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                ) else { break; };
                let (qx1, qy1, qx2, qy2) = if cmd == 'q' {
                    (cx + x1, cy + y1, cx + x2, cy + y2)
                } else {
                    (x1, y1, x2, y2)
                };
                let (mut px, mut py) = (cx, cy);
                for k in 1..=8 {
                    let t = k as f32 / 8.0;
                    let u = 1.0 - t;
                    let nx = u * u * cx + 2.0 * u * t * qx1 + t * t * qx2;
                    let ny = u * u * cy + 2.0 * u * t * qy1 + t * t * qy2;
                    push_seg(px, py, nx, ny);
                    px = nx;
                    py = ny;
                }
                cx = qx2;
                cy = qy2;
                has_subpath = true;
            }
            'C' | 'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x3), Some(y3)) = (
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                ) else { break; };
                let (p1x, p1y, p2x, p2y, p3x, p3y) = if cmd == 'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x3, cy + y3)
                } else {
                    (x1, y1, x2, y2, x3, y3)
                };
                let (mut px, mut py) = (cx, cy);
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let u = 1.0 - t;
                    let nx = u * u * u * cx + 3.0 * u * u * t * p1x + 3.0 * u * t * t * p2x + t * t * t * p3x;
                    let ny = u * u * u * cy + 3.0 * u * u * t * p1y + 3.0 * u * t * t * p2y + t * t * t * p3y;
                    push_seg(px, py, nx, ny);
                    px = nx;
                    py = ny;
                }
                cx = p3x;
                cy = p3y;
                has_subpath = true;
            }
            'A' | 'a' => {
                let (Some(mut rx), Some(mut ry), Some(x_rot_deg), Some(large_arc), Some(sweep), Some(ex), Some(ey)) = (
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                ) else { break; };
                let (nx, ny) = if cmd == 'a' { (cx + ex, cy + ey) } else { (ex, ey) };
                rx = rx.abs();
                ry = ry.abs();
                if rx < 1e-4 || ry < 1e-4 || ((nx - cx).abs() < 1e-4 && (ny - cy).abs() < 1e-4) {
                    push_seg(cx, cy, nx, ny);
                } else {
                    // W3C SVG F.6.5 endpoint-to-center arc parameterization
                    let phi = x_rot_deg.to_radians();
                    let (sin_p, cos_p) = phi.sin_cos();
                    let dx2 = (cx - nx) * 0.5;
                    let dy2 = (cy - ny) * 0.5;
                    let x1p = cos_p * dx2 + sin_p * dy2;
                    let y1p = -sin_p * dx2 + cos_p * dy2;
                    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
                    if lam > 1.0 {
                        let s = lam.sqrt();
                        rx *= s;
                        ry *= s;
                    }
                    let rx2 = rx * rx;
                    let ry2 = ry * ry;
                    let x1p2 = x1p * x1p;
                    let y1p2 = y1p * y1p;
                    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
                    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-6);
                    let sign = if (large_arc > 0.5) == (sweep > 0.5) { -1.0 } else { 1.0 };
                    let coef = sign * (num / den).sqrt();
                    let cxp = coef * (rx * y1p / ry);
                    let cyp = coef * (-ry * x1p / rx);
                    let ccx = cos_p * cxp - sin_p * cyp + (cx + nx) * 0.5;
                    let ccy = sin_p * cxp + cos_p * cyp + (cy + ny) * 0.5;
                    let vec_ang = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
                        let dot = ux * vx + uy * vy;
                        let det = ux * vy - uy * vx;
                        det.atan2(dot)
                    };
                    let ux = (x1p - cxp) / rx;
                    let uy = (y1p - cyp) / ry;
                    let vx = (-x1p - cxp) / rx;
                    let vy = (-y1p - cyp) / ry;
                    let theta1 = vec_ang(1.0, 0.0, ux, uy);
                    let mut dtheta = vec_ang(ux, uy, vx, vy);
                    if sweep <= 0.5 && dtheta > 0.0 {
                        dtheta -= std::f32::consts::TAU;
                    } else if sweep > 0.5 && dtheta < 0.0 {
                        dtheta += std::f32::consts::TAU;
                    }
                    let steps = ((dtheta.abs() / (std::f32::consts::PI / 10.0)).ceil() as usize).clamp(8, 32);
                    let (mut px, mut py) = (cx, cy);
                    for k in 1..=steps {
                        let ang = theta1 + dtheta * (k as f32 / steps as f32);
                        let (sa, ca) = ang.sin_cos();
                        let ex_k = cos_p * (rx * ca) - sin_p * (ry * sa) + ccx;
                        let ey_k = sin_p * (rx * ca) + cos_p * (ry * sa) + ccy;
                        push_seg(px, py, ex_k, ey_k);
                        px = ex_k;
                        py = ey_k;
                    }
                }
                cx = nx;
                cy = ny;
                has_subpath = true;
            }
            _ => {
                ti += 1;
            }
        }
    }
    if has_subpath {
        push_seg(cx, cy, sx, sy);
    }
    edges
}

/// Scales all SVG path command coordinates (`M/L/H/V/Q/C/S/T/A/Z`, absolute & relative) by `(sx, sy)`.
pub(super) fn scale_svg_path_data(d: &str, sx: f32, sy: f32) -> String {
    let toks = tokenize_svg_path(d);
    if toks.is_empty() {
        return d.to_string();
    }
    let fmt_n = |v: f32| -> String {
        if (v - v.round()).abs() < 1e-3 {
            format!("{}", v.round() as i32)
        } else {
            let s = format!("{:.2}", v);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    };
    let next_num = |toks: &[PathTok], idx: &mut usize| -> Option<f32> {
        if let Some(PathTok::Num(v)) = toks.get(*idx) {
            *idx += 1;
            Some(*v)
        } else {
            None
        }
    };

    let mut out = String::with_capacity(d.len() + 32);
    let mut cmd = '\0';
    let mut ti = 0usize;
    while ti < toks.len() {
        if let PathTok::Cmd(c) = toks[ti] {
            cmd = c;
            ti += 1;
            if !out.is_empty() {
                out.push(' ');
            }
            out.push(c);
            if c == 'Z' || c == 'z' {
                continue;
            }
        }
        match cmd {
            'M' | 'm' | 'L' | 'l' | 'T' | 't' => {
                let (Some(x), Some(y)) = (next_num(&toks, &mut ti), next_num(&toks, &mut ti)) else { break; };
                out.push(' ');
                out.push_str(&fmt_n(x * sx));
                out.push(' ');
                out.push_str(&fmt_n(y * sy));
            }
            'H' | 'h' => {
                let Some(x) = next_num(&toks, &mut ti) else { break; };
                out.push(' ');
                out.push_str(&fmt_n(x * sx));
            }
            'V' | 'v' => {
                let Some(y) = next_num(&toks, &mut ti) else { break; };
                out.push(' ');
                out.push_str(&fmt_n(y * sy));
            }
            'Q' | 'q' | 'S' | 's' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                ) else { break; };
                for v in [x1 * sx, y1 * sy, x2 * sx, y2 * sy] {
                    out.push(' ');
                    out.push_str(&fmt_n(v));
                }
            }
            'C' | 'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x3), Some(y3)) = (
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                ) else { break; };
                for v in [x1 * sx, y1 * sy, x2 * sx, y2 * sy, x3 * sx, y3 * sy] {
                    out.push(' ');
                    out.push_str(&fmt_n(v));
                }
            }
            'A' | 'a' => {
                let (Some(rx), Some(ry), Some(rot), Some(la), Some(sw), Some(x), Some(y)) = (
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                    next_num(&toks, &mut ti),
                ) else { break; };
                for v in [rx * sx, ry * sy, rot, la, sw, x * sx, y * sy] {
                    out.push(' ');
                    out.push_str(&fmt_n(v));
                }
            }
            _ => {
                ti += 1;
            }
        }
    }
    out
}

/// Renders an SVG vector path (`M/L/H/V/Q/C/Z`) with 4x4 supersampled AA fill gradient, optional outer glow & outline.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_vector_path(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    rw: i32,
    rh: i32,
    d: &str,
    viewbox: Option<[f32; 4]>,
    fill_top: [u8; 3],
    fill_bot: [u8; 3],
    grad_angle: f32,
    stroke_col: Option<[u8; 3]>,
    stroke_px: f32,
    glow_col: Option<[u8; 3]>,
    glow_r: f32,
    glow_op: f32,
    opacity: f32,
) {
    let mut edges = parse_svg_path_edges(d);
    if let Some([vx, vy, vw, vh]) = viewbox {
        if vw > 1e-3 && vh > 1e-3 && rw > 0 && rh > 0 {
            let sx = rw as f32 / vw;
            let sy = rh as f32 / vh;
            for e in &mut edges {
                e.0 = (e.0 - vx) * sx;
                e.1 = (e.1 - vy) * sy;
                e.2 = (e.2 - vx) * sx;
                e.3 = (e.3 - vy) * sy;
            }
        }
    }
    let st_pad = if stroke_col.is_some() && stroke_px > 0.5 { stroke_px.ceil() as i32 + 1 } else { 1 };
    let gl_pad = if glow_col.is_some() && glow_r > 1.0 { (glow_r.ceil() as i32).min(36) + 2 } else { 0 };
    let pad = st_pad.max(gl_pad);
    let Some((gx0, gy0, bw, bh, cov)) = rasterize_edges_aa_ex(&edges, pad, true) else {
        return;
    };
    let halo = stroke_col
        .filter(|_| stroke_px > 0.5)
        .map(|_| dilate_halo_separable(&cov, bw, bh, stroke_px));
    // Soft separable 2-pass box blur of coverage mask for arbitrary vector path outer glow
    let glow_mask = glow_col.filter(|_| glow_r > 1.0 && glow_op > 0.005).map(|_| {
        let r = (glow_r.round() as usize).clamp(2, 32);
        let mut buf: Vec<f32> = cov.iter().map(|&v| v as f32 / 255.0).collect();
        let mut tmp = vec![0.0f32; bw * bh];
        for _ in 0..2 {
            for y in 0..bh {
                let row = y * bw;
                let mut sum = 0.0f32;
                let mut cnt = 0usize;
                for k in 0..=r.min(bw - 1) { sum += buf[row + k]; cnt += 1; }
                for x in 0..bw {
                    tmp[row + x] = sum / cnt.max(1) as f32;
                    if x + r + 1 < bw { sum += buf[row + x + r + 1]; cnt += 1; }
                    if x >= r { sum -= buf[row + x - r]; cnt -= 1; }
                }
            }
            for x in 0..bw {
                let mut sum = 0.0f32;
                let mut cnt = 0usize;
                for k in 0..=r.min(bh - 1) { sum += tmp[k * bw + x]; cnt += 1; }
                for y in 0..bh {
                    buf[y * bw + x] = sum / cnt.max(1) as f32;
                    if y + r + 1 < bh { sum += tmp[(y + r + 1) * bw + x]; cnt += 1; }
                    if y >= r { sum -= tmp[(y - r) * bw + x]; cnt -= 1; }
                }
            }
        }
        buf
    });

    let op = opacity.clamp(0.0, 1.0);
    let inner_w = (bw as i32 - pad * 2).max(1) as f32;
    let inner_h = (bh as i32 - pad * 2).max(1) as f32;
    let _ = (rw, rh);

    for by in 0..bh {
        let ly = gy0 + by as i32;
        let py = y0 + ly;
        let ty = ((by as i32 - pad) as f32 / inner_h).clamp(0.0, 1.0);
        let row = by * bw;
        for bx in 0..bw {
            let idx = row + bx;
            let px = x0 + gx0 + bx as i32;
            if let (Some(gc), Some(ref gm)) = (glow_col, &glow_mask) {
                let g = gm[idx];
                if g > 0.01 {
                    canvas.blend_add_soft(px, py, gc, (g * glow_op * op).min(1.0));
                }
            }
            if let (Some(sc), Some(ref hl)) = (stroke_col, &halo) {
                let h_u8 = hl[idx];
                if h_u8 > 5 {
                    canvas.blend(px, py, sc, (h_u8 as f32 / 255.0) * op);
                }
            }
            let c_u8 = cov[idx];
            if c_u8 > 5 {
                let tx = ((bx as i32 - pad) as f32 / inner_w).clamp(0.0, 1.0);
                let fill = super::fx::sample_gradient(fill_top, fill_bot, tx, ty, grad_angle);
                canvas.blend(px, py, fill, (c_u8 as f32 / 255.0) * op);
            }
        }
    }
}

fn font_cache() -> &'static Mutex<HashMap<String, Option<Arc<TtfFont>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<TtfFont>>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn candidate_paths_for_style(style: &str) -> Vec<PathBuf> {
    let low = style.to_lowercase();
    let names: &[&str] = match low.as_str() {
        "nunito" => &["Nunito-ExtraBold.ttf", "Nunito-Black.ttf", "Nunito-Bold.ttf", "seguibl.ttf", "ariblk.ttf", "segoeuib.ttf", "arialbd.ttf", "LiberationSans-Bold.ttf", "Ubuntu-B.ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf"],
        "montserrat" => &["Montserrat-ExtraBold.ttf", "Montserrat-Black.ttf", "Montserrat-Bold.ttf", "ariblk.ttf", "seguibl.ttf", "arialbd.ttf", "segoeuib.ttf", "LiberationSans-Bold.ttf", "Ubuntu-B.ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf"],
        "fredoka" | "comic" => &["Fredoka-Bold.ttf", "FredokaOne-Regular.ttf", "comicbd.ttf", "seguibl.ttf", "ariblk.ttf", "segoeuib.ttf", "arialbd.ttf", "LiberationSans-Bold.ttf", "Ubuntu-B.ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf"],
        "buildersans" => &["BuilderSans-ExtraBold.ttf", "seguibl.ttf", "segoeuib.ttf", "arialbd.ttf", "LiberationSans-Bold.ttf", "Ubuntu-B.ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf"],
        "serif" | "fantasy" | "palatino" | "georgia" | "cinzel" => &["Cinzel-Bold.ttf", "palab.ttf", "georgiab.ttf", "timesbd.ttf", "constanb.ttf", "LiberationSerif-Bold.ttf", "NotoSerif-Bold.ttf", "DejaVuSerif-Bold.ttf", "Georgia Bold.ttf"],
        _ => &["Nunito-ExtraBold.ttf", "Montserrat-ExtraBold.ttf", "Fredoka-Bold.ttf", "seguibl.ttf", "ariblk.ttf", "segoeuib.ttf", "arialbd.ttf", "trebucbd.ttf", "LiberationSans-Bold.ttf", "Ubuntu-B.ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf"],
    };
    let mut dirs: Vec<PathBuf> = vec![
        PathBuf::from("fonts"),
        PathBuf::from("assets/fonts"),
        PathBuf::from(r"C:\Windows\Fonts"),
        PathBuf::from("/usr/share/fonts/truetype/liberation"),
        PathBuf::from("/usr/share/fonts/truetype/liberation2"),
        PathBuf::from("/usr/share/fonts/truetype/ubuntu"),
        PathBuf::from("/usr/share/fonts/truetype/noto"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu"),
        PathBuf::from("/usr/share/fonts/TTF"),
        PathBuf::from("/System/Library/Fonts/Supplemental"),
        PathBuf::from("/Library/Fonts"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        dirs.insert(2, PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
    }
    let mut out = Vec::new();
    if low.ends_with(".ttf") || low.ends_with(".otf") {
        out.push(PathBuf::from(style));
    }
    for n in names {
        for d in &dirs {
            out.push(d.join(n));
        }
    }
    out
}

pub(super) fn resolve_ttf_font(style: &str) -> Option<Arc<TtfFont>> {
    if style == "pixel" { return None; }
    let stripped = style
        .trim()
        .strip_suffix("_italic")
        .or_else(|| style.trim().strip_suffix("-italic"))
        .unwrap_or_else(|| if style.trim().eq_ignore_ascii_case("italic") { "bold" } else { style.trim() });
    let key = if stripped.is_empty() { "nunito" } else { stripped };
    if let Ok(g) = font_cache().lock() {
        if let Some(hit) = g.get(key) {
            return hit.clone();
        }
    }
    let mut loaded: Option<Arc<TtfFont>> = None;
    for p in candidate_paths_for_style(key) {
        if let Ok(bytes) = std::fs::read(&p) {
            if let Some(f) = TtfFont::from_bytes(bytes) {
                loaded = Some(Arc::new(f));
                break;
            }
        }
    }
    if let Ok(mut g) = font_cache().lock() {
        if g.len() >= 16 {
            g.clear();
        }
        g.insert(key.to_string(), loaded.clone());
    }
    loaded
}

fn resolve_symbol_fallback_ttf() -> Option<Arc<TtfFont>> {
    static SYM_FONT: OnceLock<Option<Arc<TtfFont>>> = OnceLock::new();
    SYM_FONT.get_or_init(|| {
        let candidates = [
            r"C:\Windows\Fonts\seguisym.ttf",
            r"C:\Windows\Fonts\arialuni.ttf",
            r"C:\Windows\Fonts\seguiemj.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/System/Library/Fonts/Apple Symbols.ttf",
        ];
        for p in candidates {
            if let Ok(bytes) = std::fs::read(p) {
                if let Some(f) = TtfFont::from_bytes(bytes) {
                    return Some(Arc::new(f));
                }
            }
        }
        None
    }).clone()
}
