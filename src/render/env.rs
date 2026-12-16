use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};
use crate::math::{lerp_f32, Vec3};
use crate::vfx::VfxFrame;


#[inline]
pub(super) fn srgb_to_lin(c: [f32; 3]) -> [f32; 3] {
    let f = |x: f32| x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878);
    [f(c[0]), f(c[1]), f(c[2])]
}

pub(super) fn srgb_lut() -> &'static [u8; 1025] {
    static LUT: OnceLock<[u8; 1025]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0u8; 1025];
        for i in 0..=1024 {
            t[i] = ((i as f32 / 1024.0).powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        t
    })
}

#[inline]
pub(super) fn pow_u32(mut base: f32, mut exp: u32) -> f32 {
    let mut acc = 1.0f32;
    while exp > 0 {
        if (exp & 1) != 0 { acc *= base; }
        base *= base;
        exp >>= 1;
    }
    acc
}

#[inline]
pub(super) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(super) fn aces_tonemap(x: f32) -> f32 {
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TonemapMode {
    Aces,
    Agx,
    Neutral,
    RobloxRealistic,
}

impl TonemapMode {
    #[inline]
    pub(crate) fn parse(s: &str) -> Self {
        let t = s.trim();
        if t.eq_ignore_ascii_case("agx") {
            Self::Agx
        } else if t.eq_ignore_ascii_case("neutral")
            || t.eq_ignore_ascii_case("khronos")
            || t.eq_ignore_ascii_case("pbr_neutral")
        {
            Self::Neutral
        } else if t.eq_ignore_ascii_case("roblox_realistic") || t.eq_ignore_ascii_case("realistic") {
            Self::RobloxRealistic
        } else {
            Self::Aces
        }
    }
}

#[inline]
fn agx_contrast_approx(x: f32) -> f32 {
    let x2 = x * x;
    let x4 = x2 * x2;
    15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232
}

/// Maps linear HDR RGB to linear [0, 1] display RGB using ACES, AgX, or Khronos PBR Neutral.
#[inline(always)]
pub(crate) fn tonemap_rgb(col: [f32; 3], mode: TonemapMode) -> [f32; 3] {
    let r = col[0].max(0.0);
    let g = col[1].max(0.0);
    let b = col[2].max(0.0);
    match mode {
        TonemapMode::Aces => [aces_tonemap(r), aces_tonemap(g), aces_tonemap(b)],
        TonemapMode::RobloxRealistic => {
            // Aligned with Roblox Studio LightingStyle = Realistic (ACES Filmic + Unified Lighting exposure 1.14x + crisp toe)
            let exp = 1.14f32;
            let f = |x: f32| aces_tonemap((x * exp).powf(1.04));
            [f(r), f(g), f(b)]
        }
        TonemapMode::Agx => {
            let ir = (0.84247906 * r + 0.07843360 * g + 0.07922375 * b).max(1e-10);
            let ig = (0.04232824 * r + 0.87846864 * g + 0.07916613 * b).max(1e-10);
            let ib = (0.04237565 * r + 0.07843360 * g + 0.87914297 * b).max(1e-10);
            const MIN_EV: f32 = -12.47393;
            const INV_SPAN: f32 = 1.0 / (4.026069 - MIN_EV);
            let cr = agx_contrast_approx(((ir.log2() - MIN_EV) * INV_SPAN).clamp(0.0, 1.0));
            let cg = agx_contrast_approx(((ig.log2() - MIN_EV) * INV_SPAN).clamp(0.0, 1.0));
            let cb = agx_contrast_approx(((ib.log2() - MIN_EV) * INV_SPAN).clamp(0.0, 1.0));
            let or = (1.1968790 * cr - 0.09802088 * cg - 0.09902975 * cb).clamp(0.0, 1.0);
            let og = (-0.05289685 * cr + 1.1519031 * cg - 0.09896118 * cb).clamp(0.0, 1.0);
            let ob = (-0.05297163 * cr - 0.09804345 * cg + 1.1510737 * cb).clamp(0.0, 1.0);
            srgb_to_lin([or, og, ob])
        }
        TonemapMode::Neutral => {
            const START_COMP: f32 = 0.76;
            const DESAT: f32 = 0.15;
            let x = r.min(g).min(b);
            let offset = if x < 0.08 { x - 6.25 * x * x } else { 0.04 };
            let cr = (r - offset).max(0.0);
            let cg = (g - offset).max(0.0);
            let cb = (b - offset).max(0.0);
            let peak = cr.max(cg).max(cb);
            if peak < START_COMP {
                return [cr.clamp(0.0, 1.0), cg.clamp(0.0, 1.0), cb.clamp(0.0, 1.0)];
            }
            let d = 1.0 - START_COMP;
            let new_peak = 1.0 - d * d / (peak + d - START_COMP);
            let scale = new_peak / peak;
            let sr = cr * scale;
            let sg = cg * scale;
            let sb = cb * scale;
            let g_desat = 1.0 - 1.0 / (DESAT * (peak - new_peak) + 1.0);
            [
                lerp_f32(sr, new_peak, g_desat).clamp(0.0, 1.0),
                lerp_f32(sg, new_peak, g_desat).clamp(0.0, 1.0),
                lerp_f32(sb, new_peak, g_desat).clamp(0.0, 1.0),
            ]
        }
    }
}

/// Zero-dependency Radiance `.hdr` (RGBE) equirectangular HDRI map with prefiltered rough mip.
pub(crate) struct HdriMap {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 3]>,
    pub rough_w: usize,
    pub rough_h: usize,
    pub rough_mip: Vec<[f32; 3]>,
}

impl HdriMap {
    fn sample_buf(buf: &[[f32; 3]], w: usize, h: usize, d: Vec3) -> [f32; 3] {
        let u = (d.z.atan2(d.x) / TAU + 0.5).rem_euclid(1.0);
        let v = (d.y.clamp(-1.0, 1.0).acos() / PI).clamp(0.0, 1.0);
        let fx = u * w as f32;
        let fy = v * (h - 1) as f32;
        let x0 = (fx.floor() as usize) % w;
        let x1 = (x0 + 1) % w;
        let y0 = (fy.floor() as usize).min(h - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - fx.floor();
        let ty = fy - y0 as f32;
        let c00 = buf[y0 * w + x0];
        let c10 = buf[y0 * w + x1];
        let c01 = buf[y1 * w + x0];
        let c11 = buf[y1 * w + x1];
        [
            lerp_f32(lerp_f32(c00[0], c10[0], tx), lerp_f32(c01[0], c11[0], tx), ty),
            lerp_f32(lerp_f32(c00[1], c10[1], tx), lerp_f32(c01[1], c11[1], tx), ty),
            lerp_f32(lerp_f32(c00[2], c10[2], tx), lerp_f32(c01[2], c11[2], tx), ty),
        ]
    }

    #[inline]
    pub(crate) fn sample(&self, d: Vec3, rough: f32) -> [f32; 3] {
        if rough <= 0.05 {
            return Self::sample_buf(&self.pixels, self.width, self.height, d);
        }
        if rough >= 0.85 {
            return Self::sample_buf(&self.rough_mip, self.rough_w, self.rough_h, d);
        }
        let sharp = Self::sample_buf(&self.pixels, self.width, self.height, d);
        let blur = Self::sample_buf(&self.rough_mip, self.rough_w, self.rough_h, d);
        let t = ((rough - 0.05) / 0.80).clamp(0.0, 1.0);
        [
            lerp_f32(sharp[0], blur[0], t),
            lerp_f32(sharp[1], blur[1], t),
            lerp_f32(sharp[2], blur[2], t),
        ]
    }
}

fn decode_rgbe_hdr(data: &[u8]) -> Option<HdriMap> {
    let mut pos = 0usize;
    let n = data.len();
    let mut found_empty = false;
    while pos < n {
        let start = pos;
        while pos < n && data[pos] != b'\n' {
            pos += 1;
        }
        let end = if pos > start && data[pos - 1] == b'\r' { pos - 1 } else { pos };
        if pos < n { pos += 1; }
        if end == start {
            found_empty = true;
            break;
        }
    }
    if !found_empty || pos >= n {
        return None;
    }
    let r_start = pos;
    while pos < n && data[pos] != b'\n' {
        pos += 1;
    }
    let r_end = if pos > r_start && data[pos - 1] == b'\r' { pos - 1 } else { pos };
    if pos < n { pos += 1; }
    let res_line = std::str::from_utf8(&data[r_start..r_end]).ok()?.trim();
    let toks: Vec<&str> = res_line.split_whitespace().collect();
    if toks.len() < 4 {
        return None;
    }
    let flip_y = toks[0].starts_with('+');
    let h: usize = toks[1].parse().ok()?;
    let flip_x = toks[2].starts_with('-');
    let w: usize = toks[3].parse().ok()?;
    if w == 0 || h == 0 || w > 8192 || h > 4096 {
        return None;
    }

    let mut pixels = vec![[0.0f32; 3]; w * h];
    let mut scan = vec![0u8; w * 4];
    for row in 0..h {
        let dst_y = if flip_y { h - 1 - row } else { row };
        if pos + 4 > n {
            return None;
        }
        let is_new_rle = w >= 8
            && w <= 32767
            && data[pos] == 2
            && data[pos + 1] == 2
            && ((data[pos + 2] as usize) << 8 | data[pos + 3] as usize) == w;
        if is_new_rle {
            pos += 4;
            for ch in 0..4usize {
                let mut x = 0usize;
                while x < w {
                    if pos >= n { return None; }
                    let cnt = data[pos] as usize;
                    pos += 1;
                    if cnt > 128 {
                        let run = cnt - 128;
                        if pos >= n || x + run > w { return None; }
                        let val = data[pos];
                        pos += 1;
                        for k in 0..run {
                            scan[(x + k) * 4 + ch] = val;
                        }
                        x += run;
                    } else {
                        if cnt == 0 || pos + cnt > n || x + cnt > w { return None; }
                        for k in 0..cnt {
                            scan[(x + k) * 4 + ch] = data[pos + k];
                        }
                        pos += cnt;
                        x += cnt;
                    }
                }
            }
        } else {
            let bytes_needed = w * 4;
            if pos + bytes_needed > n {
                return None;
            }
            scan.copy_from_slice(&data[pos..pos + bytes_needed]);
            pos += bytes_needed;
        }

        let row_off = dst_y * w;
        for x in 0..w {
            let dx = if flip_x { w - 1 - x } else { x };
            let e = scan[x * 4 + 3];
            let rgb = if e == 0 {
                [0.0, 0.0, 0.0]
            } else {
                let f = 2.0f32.powi(e as i32 - 136);
                [
                    ((scan[x * 4] as f32 + 0.5) * f).clamp(0.0, 80.0),
                    ((scan[x * 4 + 1] as f32 + 0.5) * f).clamp(0.0, 80.0),
                    ((scan[x * 4 + 2] as f32 + 0.5) * f).clamp(0.0, 80.0),
                ]
            };
            pixels[row_off + dx] = rgb;
        }
    }

    let (rw, rh) = (64usize.min(w).max(8), 32usize.min(h).max(4));
    let mut rough_mip = vec![[0.0f32; 3]; rw * rh];
    for ry in 0..rh {
        let sy0 = ry * h / rh;
        let sy1 = ((ry + 1) * h / rh).min(h).max(sy0 + 1);
        for rx in 0..rw {
            let sx0 = rx * w / rw;
            let sx1 = ((rx + 1) * w / rw).min(w).max(sx0 + 1);
            let mut acc = [0.0f32; 3];
            let mut cnt = 0.0f32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let p = pixels[sy * w + sx];
                    acc[0] += p[0]; acc[1] += p[1]; acc[2] += p[2];
                    cnt += 1.0;
                }
            }
            let inv = 1.0 / cnt.max(1.0);
            rough_mip[ry * rw + rx] = [acc[0] * inv, acc[1] * inv, acc[2] * inv];
        }
    }
    let mut tmp = vec![[0.0f32; 3]; rw * rh];
    let wts = [0.10f32, 0.22, 0.36, 0.22, 0.10];
    for _ in 0..3 {
        for y in 0..rh {
            for x in 0..rw {
                let mut a = [0.0f32; 3];
                for (k, &wt) in wts.iter().enumerate() {
                    let sx = (x as isize + k as isize - 2).rem_euclid(rw as isize) as usize;
                    let c = rough_mip[y * rw + sx];
                    a[0] += c[0] * wt; a[1] += c[1] * wt; a[2] += c[2] * wt;
                }
                tmp[y * rw + x] = a;
            }
        }
        for y in 0..rh {
            for x in 0..rw {
                let mut a = [0.0f32; 3];
                for (k, &wt) in wts.iter().enumerate() {
                    let sy = (y as isize + k as isize - 2).clamp(0, rh as isize - 1) as usize;
                    let c = tmp[sy * rw + x];
                    a[0] += c[0] * wt; a[1] += c[1] * wt; a[2] += c[2] * wt;
                }
                rough_mip[y * rw + x] = a;
            }
        }
    }

    Some(HdriMap { width: w, height: h, pixels, rough_w: rw, rough_h: rh, rough_mip })
}

pub(crate) fn load_hdri_cached(path: &str) -> Option<Arc<HdriMap>> {
    let clean = path.trim();
    if clean.is_empty() {
        return None;
    }
    static CACHE: OnceLock<Mutex<Vec<(String, Arc<HdriMap>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::with_capacity(8)));
    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.iter().position(|(k, _)| k == clean) {
            let entry = guard.remove(pos);
            let arc = Arc::clone(&entry.1);
            guard.push(entry);
            return Some(arc);
        }
    }
    let bytes = std::fs::read(clean).ok()?;
    let map = Arc::new(decode_rgbe_hdr(&bytes)?);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 8 {
            guard.remove(0);
        }
        guard.push((clean.to_string(), Arc::clone(&map)));
    }
    Some(map)
}

#[derive(Clone, Copy)]
pub(super) struct ParametricSky {
    pub(super) enabled: bool,
    pub(super) stars: f32,
    pub(super) nebula: f32,
    pub(super) nebula_c1: [f32; 3],
    pub(super) nebula_c2: [f32; 3],
    pub(super) clouds: f32,
    pub(super) cloud_height: f32,
    pub(super) cloud_rim: [f32; 3],
    pub(super) sun_intensity: f32,
    pub(super) sun_color: [f32; 3],
    pub(super) moon_intensity: f32,
}

#[derive(Clone)]
pub(super) struct RenderEnv {
    pub(super) low: [f32; 3],
    pub(super) mid: [f32; 3],
    pub(super) high: [f32; 3],
    pub(super) key_col: [f32; 3],
    rim_col: [f32; 3],
    strip_col: [f32; 3],
    key_panel_dir: Vec3,
    rim_panel_dir: Vec3,
    pub(super) floor_base: [f32; 3],
    pub(super) bounce_col: [f32; 3],
    pub(super) is_outdoor: bool,
    pub(super) is_white: bool,
    pub(super) is_void: bool,
    pub(super) is_icon: bool,
    pub(super) show_stud_grid: bool,
    pub(super) stud_grid_step: f32,
    pub(super) has_moon: bool,
    pub(super) moon_dir: Vec3,
    pub(super) sky_clouds: bool,
    pub(super) sky_cosmos: bool,
    pub(super) sun_dir: Vec3,
    pub(super) sky: ParametricSky,
    pub(super) softbox: f32,
    pub(super) cyclorama: bool,
    pub(super) hdri: Option<Arc<HdriMap>>,
}

impl RenderEnv {
    pub(super) fn from_scene(env: &str, def: &crate::scene::EnvDef) -> Self {
        let mut s = Self::from_name(env);
        let hex_lin = |h: &str| srgb_to_lin(crate::textures::hex_to_rgb_f32(h));
        let is_pure_white = |c: [f32; 3]| c[0] >= 0.99 && c[1] >= 0.99 && c[2] >= 0.99;
        if let Some(ref h) = def.zenith {
            s.high = hex_lin(h);
            if !(s.is_white && is_pure_white(s.high)) {
                s.is_white = false;
            }
        }
        if let Some(ref h) = def.horizon {
            s.mid = hex_lin(h);
            if !(s.is_white && is_pure_white(s.mid)) {
                s.is_white = false;
            }
        }
        if let Some(ref h) = def.ground {
            s.low = hex_lin(h);
            s.floor_base = s.low;
            if !(s.is_white && is_pure_white(s.low)) {
                s.is_white = false;
            }
            if def.bounce.is_none() {
                s.bounce_col = neutral_ground_bounce(s.low);
            }
        }
        if let Some(ref h) = def.bounce {
            s.bounce_col = hex_lin(h);
        }
        if let Some(sd) = def.sun_dir {
            let v = Vec3::from_arr(sd);
            if v.len() > 1e-4 {
                s.sun_dir = v.norm();
                s.key_panel_dir = s.sun_dir;
            }
        }
        if let Some(ref h) = def.sun_color {
            let c = hex_lin(h);
            let peak = c[0].max(c[1]).max(c[2]).max(1e-4);
            s.sky.sun_color = [c[0] / peak, c[1] / peak, c[2] / peak];
            if def.key_color.is_none() {
                s.key_col = [s.sky.sun_color[0] * 2.4, s.sky.sun_color[1] * 2.4, s.sky.sun_color[2] * 2.4];
            }
        }
        if let Some(si) = def.sun_intensity {
            s.sky.sun_intensity = si.clamp(0.0, 6.0);
            if si > 0.001 {
                s.sky.enabled = true;
                s.is_outdoor = true;
                if def.softbox.is_none() { s.softbox = 0.0; }
            }
        }
        if let Some(st) = def.stars {
            s.sky.stars = st.clamp(0.0, 2.5);
            if st > 0.001 {
                s.sky.enabled = true;
                s.is_outdoor = true;
                if def.softbox.is_none() { s.softbox = 0.0; }
            }
        }
        if let Some(nb) = def.nebula {
            s.sky.nebula = nb.clamp(0.0, 2.5);
            if nb > 0.001 {
                s.sky.enabled = true;
                s.is_outdoor = true;
                if def.softbox.is_none() { s.softbox = 0.0; }
            }
        }
        if let Some(ref h) = def.nebula_c1 {
            let c = hex_lin(h);
            let peak = c[0].max(c[1]).max(c[2]).max(1e-4);
            s.sky.nebula_c1 = [c[0] / peak * 1.25, c[1] / peak * 1.25, c[2] / peak * 1.25];
            if def.nebula.is_none() && s.sky.nebula <= 0.0 {
                s.sky.nebula = 1.0;
                s.sky.enabled = true;
            }
        }
        if let Some(ref h) = def.nebula_c2 {
            let c = hex_lin(h);
            let peak = c[0].max(c[1]).max(c[2]).max(1e-4);
            s.sky.nebula_c2 = [c[0] / peak * 1.15, c[1] / peak * 1.15, c[2] / peak * 1.15];
            if def.nebula.is_none() && s.sky.nebula <= 0.0 {
                s.sky.nebula = 1.0;
                s.sky.enabled = true;
            }
        }
        if let Some(cl) = def.clouds {
            s.sky.clouds = cl.clamp(0.0, 2.5);
            if cl > 0.001 {
                s.sky.enabled = true;
                s.is_outdoor = true;
                if def.softbox.is_none() { s.softbox = 0.0; }
            }
        }
        if let Some(ch) = def.cloud_height {
            s.sky.cloud_height = ch.clamp(0.01, 0.8);
        }
        if let Some(ref h) = def.cloud_rim {
            let c = hex_lin(h);
            let peak = c[0].max(c[1]).max(c[2]).max(1e-4);
            s.sky.cloud_rim = [c[0] / peak * 1.15, c[1] / peak * 1.15, c[2] / peak * 1.15];
        }
        if let Some(m) = def.moon {
            s.sky.moon_intensity = m.clamp(0.0, 2.5);
            s.has_moon = m > 0.001;
        }
        if let Some(md) = def.moon_dir {
            let v = Vec3::from_arr(md);
            if v.len() > 1e-4 {
                s.moon_dir = v.norm();
            }
        }
        if let Some(ref h) = def.key_color {
            let c = hex_lin(h);
            s.key_col = [c[0] * 2.8, c[1] * 2.8, c[2] * 2.8];
        }
        if let Some(ref h) = def.rim_color {
            let c = hex_lin(h);
            s.rim_col = [c[0] * 2.4, c[1] * 2.4, c[2] * 2.4];
        }
        if let Some(vf) = def.void_floor {
            s.is_void = vf;
        }
        if let Some(sb) = def.softbox {
            s.softbox = sb.clamp(0.0, 2.5);
        }
        if let Some(cyc) = def.cyclorama {
            s.cyclorama = cyc;
            if cyc && def.void_floor.is_none() {
                s.is_void = false;
            }
        }
        if s.sky.enabled {
            s.sky_cosmos = true;
        }
        s
    }

    pub(super) fn from_name(env: &str) -> Self {
        let mut key_panel_dir = Vec3::new(0.58, 0.68, 0.45).norm();
        let mut rim_panel_dir = Vec3::new(-0.72, 0.44, -0.52).norm();
        let raw_clean = env.strip_suffix("+grid").unwrap_or(env);
        let has_grid_flag = env.ends_with("+grid") || raw_clean == "vfx";
        let is_night_moon = matches!(raw_clean, "night_moon" | "moon_night" | "moon");
        let is_cosmos = matches!(raw_clean, "cosmic_horizon" | "cosmos" | "cosmic" | "starlight" | "ocean_cosmos");
        let is_outdoor = matches!(
            raw_clean,
            "day" | "roblox_day" | "roblox_future" | "roblox_future_sunset" | "roblox_future_night"
                | "roblox_realistic" | "realistic" | "roblox_realistic_sunset"
                | "sunset" | "twilight" | "roblox_twilight" | "night"
                | "night_moon" | "moon_night" | "moon" | "forest" | "jungle"
                | "jungle_sun" | "jungle_mist"
                | "cosmic_horizon" | "cosmos" | "cosmic" | "starlight" | "ocean_cosmos"
        );
        let moon_dir = Vec3::new(0.64, 0.31, -0.70).norm();
        let mut sun_dir = Vec3::new(0.34, 0.004, -0.94).norm();
        if is_night_moon {
            key_panel_dir = moon_dir;
            rim_panel_dir = Vec3::new(-0.76, -0.18, 0.62).norm();
        } else if is_cosmos {
            key_panel_dir = sun_dir;
            rim_panel_dir = Vec3::new(-0.62, 0.48, 0.62).norm();
        } else if matches!(raw_clean, "sunset" | "twilight" | "roblox_twilight" | "roblox_future_sunset" | "roblox_realistic_sunset") {
            sun_dir = Vec3::new(0.76, 0.19, 0.62).norm();
            key_panel_dir = sun_dir;
            rim_panel_dir = Vec3::new(-0.70, 0.32, -0.64).norm();
        } else if matches!(raw_clean, "night" | "roblox_future_night") {
            sun_dir = Vec3::new(0.55, 0.48, -0.68).norm();
            key_panel_dir = sun_dir;
            rim_panel_dir = Vec3::new(-0.60, 0.35, 0.72).norm();
        } else if matches!(raw_clean, "day" | "roblox_day" | "roblox_future" | "roblox_realistic" | "realistic" | "roblox_realistic_indoor") {
            sun_dir = Vec3::new(0.54, 0.70, 0.47).norm();
            key_panel_dir = sun_dir;
            rim_panel_dir = Vec3::new(-0.58, 0.34, -0.74).norm();
        }
        if let Some(hex) = raw_clean.strip_prefix('#') {
            let srgb = crate::textures::hex_to_rgb_f32(&format!("#{}", hex));
            let lin = srgb_to_lin(srgb);
            let hi = [(lin[0] * 1.25).min(1.0), (lin[1] * 1.25).min(1.0), (lin[2] * 1.25).min(1.0)];
            let fl = [(lin[0] * 1.6 + 0.005).min(1.0), (lin[1] * 1.6 + 0.006).min(1.0), (lin[2] * 1.6 + 0.009).min(1.0)];
            let dark_hex = (lin[0] + lin[1] + lin[2]) < 0.015;
            let default_sky = ParametricSky {
                enabled: false,
                stars: 0.0,
                nebula: 0.0,
                nebula_c1: [0.76, 0.28, 1.28],
                nebula_c2: [0.18, 0.44, 1.15],
                clouds: 0.0,
                cloud_height: 0.045,
                cloud_rim: [1.15, 0.66, 0.34],
                sun_intensity: 0.0,
                sun_color: [1.15, 0.80, 0.50],
                moon_intensity: 0.0,
            };
            return Self {
                low: lin, mid: lin, high: hi,
                key_col: [1.65, 1.72, 1.95], rim_col: [1.2, 0.85, 1.55], strip_col: [1.0, 1.1, 1.35],
                key_panel_dir, rim_panel_dir, floor_base: fl,
                bounce_col: neutral_ground_bounce(lin), is_outdoor: false,
                is_white: false, is_void: dark_hex && !has_grid_flag, is_icon: false, show_stud_grid: has_grid_flag, stud_grid_step: 2.0 / 3.57,
                has_moon: false, moon_dir, sky_clouds: false, sky_cosmos: false, sun_dir, sky: default_sky,
                softbox: 0.65, cyclorama: false, hdri: None,
            };
        }
        let (low, mid, high, is_white) = match raw_clean {
            "vfx" => ([0.0024, 0.0029, 0.0058], [0.0042, 0.0052, 0.011], [0.0020, 0.0025, 0.0052], false),
            "studio_dark" | "dark_studio" | "turntable" => ([0.022, 0.026, 0.034], [0.029, 0.035, 0.046], [0.011, 0.014, 0.020], false),
            "sunset" => ([0.11, 0.065, 0.08], [0.64, 0.25, 0.12], [0.06, 0.09, 0.24], false),
            "twilight" | "roblox_twilight" => ([0.055, 0.052, 0.095], [0.42, 0.20, 0.18], [0.04, 0.075, 0.22], false),
            "night" => ([0.008, 0.012, 0.026], [0.024, 0.042, 0.088], [0.008, 0.016, 0.046], false),
            "night_moon" | "moon_night" | "moon" => ([0.005, 0.007, 0.016], [0.014, 0.022, 0.045], [0.0025, 0.0045, 0.012], false),
            "cosmic_horizon" | "cosmos" | "cosmic" | "starlight" | "ocean_cosmos" => ([0.004, 0.012, 0.036], [0.035, 0.038, 0.075], [0.004, 0.006, 0.020], false),
            "void_purple" | "purple_void" => ([0.0028, 0.0006, 0.0065], [0.0055, 0.0012, 0.014], [0.0008, 0.0002, 0.0024], false),
            "void" | "abyss" => ([0.0008, 0.002, 0.006], [0.0012, 0.003, 0.009], [0.0005, 0.0012, 0.004], false),
            "forest" | "jungle" => ([0.045, 0.065, 0.020], [0.145, 0.245, 0.055], [0.220, 0.340, 0.095], false),
            "jungle_sun" | "jungle_mist" => ([0.035, 0.042, 0.022], [0.36, 0.42, 0.26], [0.88, 0.90, 0.68], false),
            "day" => ([0.22, 0.26, 0.30], [0.52, 0.68, 0.85], [0.16, 0.38, 0.78], false),
            "roblox_day" => ([0.26, 0.30, 0.35], [0.58, 0.72, 0.88], [0.24, 0.48, 0.84], false),
            "roblox_future" => ([0.14, 0.17, 0.22], [0.46, 0.64, 0.86], [0.14, 0.36, 0.76], false),
            "roblox_realistic" | "realistic" => ([0.13, 0.15, 0.19], [0.50, 0.67, 0.88], [0.16, 0.40, 0.80], false),
            "roblox_realistic_indoor" => ([0.16, 0.14, 0.12], [0.34, 0.33, 0.35], [0.18, 0.24, 0.34], false),
            "roblox_realistic_sunset" => ([0.055, 0.044, 0.080], [0.60, 0.26, 0.15], [0.052, 0.088, 0.24], false),
            "roblox_future_sunset" => ([0.045, 0.038, 0.075], [0.54, 0.22, 0.14], [0.045, 0.075, 0.22], false),
            "roblox_future_night" => ([0.006, 0.009, 0.020], [0.018, 0.032, 0.068], [0.005, 0.010, 0.032], false),
            "neon" => ([0.025, 0.02, 0.055], [0.085, 0.042, 0.14], [0.02, 0.015, 0.06], false),
            "clay" => ([0.18, 0.185, 0.20], [0.30, 0.31, 0.33], [0.22, 0.23, 0.25], false),
            "white" | "icon" => ([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 1.0], true),
            _ => ([0.065, 0.072, 0.085], [0.145, 0.158, 0.182], [0.075, 0.085, 0.105], false),
        };
        let (key_col, rim_col, strip_col) = match raw_clean {
            "vfx" => ([1.55, 1.62, 1.85], [1.15, 0.85, 1.55], [0.95, 1.05, 1.30]),
            "studio_dark" | "dark_studio" | "turntable" => ([2.55, 2.32, 2.02], [1.28, 1.62, 2.15], [2.05, 2.12, 2.24]),
            "sunset" => ([2.85, 1.32, 0.52], [0.22, 0.34, 0.72], [0.0, 0.0, 0.0]),
            "twilight" | "roblox_twilight" => ([2.45, 1.18, 0.62], [0.18, 0.32, 0.78], [0.0, 0.0, 0.0]),
            "night" => ([0.55, 0.78, 1.35], [0.16, 0.24, 0.52], [0.0, 0.0, 0.0]),
            "night_moon" | "moon_night" | "moon" => ([1.55, 1.88, 2.55], [1.45, 0.16, 0.24], [0.65, 0.82, 1.20]),
            "cosmic_horizon" | "cosmos" | "cosmic" | "starlight" | "ocean_cosmos" => ([2.35, 1.55, 1.05], [0.75, 0.62, 1.85], [0.48, 0.72, 1.35]),
            "void_purple" | "purple_void" => ([1.25, 0.72, 2.25], [1.65, 0.45, 2.45], [0.95, 0.45, 1.65]),
            "void" | "abyss" => ([0.55, 1.35, 2.2], [0.4, 1.1, 2.0], [0.3, 0.7, 1.3]),
            "forest" | "jungle" => ([2.8, 2.35, 1.55], [0.65, 1.05, 0.55], [1.2, 1.45, 0.85]),
            "jungle_sun" | "jungle_mist" => ([3.2, 2.55, 1.50], [1.10, 1.38, 0.72], [1.85, 1.88, 1.35]),
            "day" => ([2.2, 2.05, 1.8], [0.65, 0.9, 1.35], [1.6, 1.7, 1.85]),
            "roblox_day" => ([2.55, 2.42, 2.18], [0.55, 0.78, 1.18], [0.0, 0.0, 0.0]),
            "roblox_future" => ([3.15, 2.95, 2.65], [0.68, 0.92, 1.42], [0.35, 0.42, 0.55]),
            "roblox_realistic" | "realistic" => ([3.48, 3.24, 2.94], [0.76, 1.02, 1.56], [0.22, 0.26, 0.34]),
            "roblox_realistic_indoor" => ([2.68, 2.38, 2.02], [0.85, 1.08, 1.48], [0.45, 0.42, 0.38]),
            "roblox_realistic_sunset" => ([3.55, 1.58, 0.68], [0.38, 0.54, 1.12], [0.20, 0.18, 0.28]),
            "roblox_future_sunset" => ([3.25, 1.42, 0.62], [0.32, 0.48, 1.05], [0.25, 0.20, 0.35]),
            "roblox_future_night" => ([0.85, 1.15, 1.85], [0.35, 0.48, 0.95], [0.18, 0.24, 0.42]),
            "neon" => ([0.45, 1.85, 2.3], [2.1, 0.38, 1.35], [0.85, 1.15, 1.6]),
            "clay" => ([1.5, 1.48, 1.45], [0.75, 0.8, 0.88], [1.1, 1.12, 1.15]),
            _ => ([2.4, 2.25, 2.05], [0.75, 1.05, 1.6], [1.9, 1.95, 2.05]),
        };
        let floor_base = match raw_clean {
            "vfx" => [0.009, 0.011, 0.018],
            "studio_dark" | "dark_studio" | "turntable" => [0.025, 0.030, 0.040],
            "forest" | "jungle" | "jungle_sun" | "jungle_mist" => [0.095, 0.065, 0.038],
            "day" => [0.22, 0.24, 0.26],
            "roblox_day" => [0.24, 0.27, 0.29],
            "roblox_future" => [0.18, 0.21, 0.24],
            "roblox_realistic" | "realistic" => [0.16, 0.19, 0.22],
            "roblox_realistic_indoor" => [0.22, 0.19, 0.16],
            "roblox_realistic_sunset" => [0.11, 0.09, 0.11],
            "roblox_future_sunset" => [0.10, 0.085, 0.11],
            "roblox_future_night" => [0.022, 0.028, 0.046],
            "twilight" | "roblox_twilight" => [0.08, 0.075, 0.11],
            "sunset" => [0.16, 0.11, 0.11],
            "neon" => [0.038, 0.042, 0.072],
            "night" => [0.032, 0.04, 0.06],
            "night_moon" | "moon_night" | "moon" => [0.010, 0.010, 0.016],
            "void_purple" | "purple_void" => [0.004, 0.001, 0.010],
            "void" | "abyss" => [0.004, 0.009, 0.022],
            _ => [0.095, 0.104, 0.12],
        };
        let is_void = matches!(raw_clean, "void" | "abyss" | "void_purple" | "purple_void" | "night_moon" | "moon_night" | "moon" | "cosmic_horizon" | "cosmos" | "cosmic" | "starlight" | "ocean_cosmos");
        let is_dark_studio = matches!(raw_clean, "studio_dark" | "dark_studio" | "turntable");
        let cyclorama = is_dark_studio || raw_clean == "studio" || raw_clean == "clay";
        let softbox = if is_dark_studio {
            1.35
        } else if matches!(raw_clean, "studio" | "clay" | "white" | "icon") {
            1.0
        } else if is_void || is_outdoor {
            0.0
        } else {
            0.45
        };
        let bounce_col = neutral_ground_bounce(low);
        let sky = ParametricSky {
            enabled: is_cosmos,
            stars: if is_cosmos { 1.0 } else { 0.0 },
            nebula: if is_cosmos { 1.0 } else { 0.0 },
            nebula_c1: [0.76, 0.28, 1.28],
            nebula_c2: [0.18, 0.44, 1.15],
            clouds: if is_cosmos { 1.0 } else { 0.0 },
            cloud_height: 0.045,
            cloud_rim: [1.15, 0.66, 0.34],
            sun_intensity: if is_cosmos { 1.0 } else { 0.0 },
            sun_color: [1.15, 0.80, 0.50],
            moon_intensity: if is_night_moon { 1.0 } else { 0.0 },
        };
        Self {
            low, mid, high, key_col, rim_col, strip_col, key_panel_dir, rim_panel_dir, floor_base,
            bounce_col, is_outdoor,
            is_white, is_void, is_icon: raw_clean == "icon", show_stud_grid: has_grid_flag, stud_grid_step: 2.0 / 3.57,
            has_moon: is_night_moon, moon_dir, sky_clouds: is_night_moon, sky_cosmos: is_cosmos, sun_dir, sky,
            softbox, cyclorama, hdri: None,
        }
    }
}

/// Desaturate ground/terrain color into a physically neutral diffuse bounce so green grass
/// never casts olive-green stains onto white plaster walls or silver armor.
#[inline]
pub(super) fn neutral_ground_bounce(low: [f32; 3]) -> [f32; 3] {
    let lum = (low[0] * 0.2126 + low[1] * 0.7152 + low[2] * 0.0722).clamp(0.003, 0.35);
    [
        lerp_f32(lum, low[0], 0.22),
        lerp_f32(lum, low[1], 0.22),
        lerp_f32(lum, low[2], 0.22),
    ]
}

#[inline]
pub(super) fn hash2d_sky(ix: i32, iy: i32) -> f32 {
    let mut h = (ix.wrapping_mul(374761393) ^ iy.wrapping_mul(668265263)) as u32;
    h ^= h >> 13;
    h = h.wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn vnoise2_sky(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2d_sky(ix, iy);
    let b = hash2d_sky(ix + 1, iy);
    let c = hash2d_sky(ix, iy + 1);
    let d = hash2d_sky(ix + 1, iy + 1);
    lerp_f32(lerp_f32(a, b, ux), lerp_f32(c, d, ux), uy)
}

#[inline]
pub(super) fn fbm_clouds(x: f32, y: f32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.52f32;
    let mut fx = x;
    let mut fy = y;
    for _ in 0..4 {
        sum += vnoise2_sky(fx, fy) * amp;
        let nx = fx * 2.04 - fy * 0.42 + 13.7;
        let ny = fy * 2.12 + fx * 0.36 + 7.3;
        fx = nx;
        fy = ny;
        amp *= 0.5;
    }
    sum
}

/// Procedural backdrop + optional HDR sky emission (for full moon + moonlit clouds in `env night_moon`).
#[inline]
pub(super) fn sample_backdrop_with_em(d: Vec3, env: &RenderEnv) -> ([f32; 3], [f32; 3]) {
    if env.sky_cosmos && env.hdri.is_none() {
        let (mut col, mut em) = super::sky_cosmos::sample_cosmic_sky_with_em(d, env);
        if env.has_moon && env.sky.moon_intensity > 0.001 {
            add_procedural_moon(d, env, &mut col, &mut em);
        }
        return (col, em);
    }
    let mut col = sample_backdrop(d, env);
    let mut em = [0.0f32; 3];
    if !env.has_moon && !env.sky_clouds {
        return (col, em);
    }

    let md = env.moon_dir;
    let cos_m = d.dot(md).clamp(-1.0, 1.0);
    let ang_m = cos_m.acos();

    // Tight atmospheric moonlight scattering halo (keeps upper-right sky deep midnight navy-black!)
    let halo_wide = (-ang_m * 7.5).exp() * 0.055;
    let halo_mid = (-ang_m * 16.5).exp() * 0.24;
    let halo_tight = (-ang_m * 32.0).exp() * 0.95;
    col[0] += halo_wide * 0.22 + halo_mid * 0.54 + halo_tight * 1.02;
    col[1] += halo_wide * 0.30 + halo_mid * 0.64 + halo_tight * 1.00;
    col[2] += halo_wide * 0.48 + halo_mid * 0.85 + halo_tight * 0.96;

    // Procedural wispy silver-lit night clouds (dramatic moonlit silver cloud banks across midnight sky!)
    if env.sky_clouds && d.y > -0.20 {
        let proj_y = (d.y + 0.34).max(0.16);
        let u = d.x / proj_y * 1.95 + 2.1;
        let v = d.z / proj_y * 1.75 - 1.3;
        let n1 = fbm_clouds(u, v);
        let n2 = fbm_clouds(u * 2.5 + n1 * 1.05, v * 2.2 - n1 * 0.85);
        let cloud = smoothstep(0.38, 0.76, n1 * 0.58 + n2 * 0.52) * smoothstep(-0.18, 0.08, d.y);
        let moon_lit = (-ang_m * 3.6).exp().clamp(0.0, 1.0);
        let rim = smoothstep(0.30, 0.70, n2) * (0.14 + 0.86 * moon_lit);
        let c_dark = [0.004, 0.007, 0.016];
        let c_lit = [0.10 + 0.62 * moon_lit, 0.14 + 0.70 * moon_lit, 0.24 + 0.84 * moon_lit];
        let c_rgb = [
            lerp_f32(c_dark[0], c_lit[0], rim),
            lerp_f32(c_dark[1], c_lit[1], rim),
            lerp_f32(c_dark[2], c_lit[2], rim),
        ];
        col[0] = lerp_f32(col[0], c_rgb[0], cloud * 0.82);
        col[1] = lerp_f32(col[1], c_rgb[1], cloud * 0.82);
        col[2] = lerp_f32(col[2], c_rgb[2], cloud * 0.82);

        // Delicate tiny pinprick stars in dark cloud gaps (circular sub-cell falloff, ZERO white squares!)
        if cloud < 0.20 && d.y > 0.06 && ang_m > 0.16 {
            let su_f = d.x / proj_y * 115.0;
            let sv_f = d.z / proj_y * 115.0;
            let su = su_f.floor() as i32;
            let sv = sv_f.floor() as i32;
            let st = hash2d_sky(su, sv);
            if st > 0.9965 {
                let fx = su_f - su as f32 - 0.5;
                let fy = sv_f - sv as f32 - 0.5;
                let pin = (1.0 - (fx * fx + fy * fy).sqrt() * 4.5).clamp(0.0, 1.0);
                let br = pin * pin * 0.55 * (1.0 - cloud * 4.5);
                col[0] += br * 0.85;
                col[1] += br * 0.92;
                col[2] += br * 1.15;
            }
        }
    }

    // Crisp luminous Full Moon disc (~7% screen width) with richer lunar maria & subtle cloud drift!
    if env.has_moon {
        add_procedural_moon(d, env, &mut col, &mut em);
        if halo_tight > 0.02 {
            em[0] += halo_tight * 0.16;
            em[1] += halo_tight * 0.17;
            em[2] += halo_tight * 0.22;
        }
    }

    (col, em)
}

#[inline]
fn add_procedural_moon(d: Vec3, env: &RenderEnv, col: &mut [f32; 3], em: &mut [f32; 3]) {
    let md = env.moon_dir;
    let ang_m = d.dot(md).clamp(-1.0, 1.0).acos();
    let m_scale = env.sky.moon_intensity.max(0.0);
    let moon_rad = 0.044f32;
    let disc = 1.0 - smoothstep(moon_rad * 0.85, moon_rad * 1.05, ang_m);
    if disc > 0.002 {
        let up_r = Vec3::new(0.0, 1.0, 0.0);
        let m_right = md.cross(up_r).norm();
        let m_up = m_right.cross(md).norm();
        let lx = d.dot(m_right) / moon_rad;
        let ly = d.dot(m_up) / moon_rad;
        let m_n1 = fbm_clouds(lx * 2.6 + 4.1, ly * 2.6 + 1.7);
        let m_n2 = fbm_clouds(lx * 5.2 - 2.3, ly * 5.2 + 3.1);
        let mare = 0.34 + 0.66 * smoothstep(0.32, 0.72, m_n1 * 0.72 + m_n2 * 0.28);
        let limb = (1.0 - (lx * lx + ly * ly).min(1.0) * 0.34).max(0.62);
        let wisp = smoothstep(0.42, 0.76, fbm_clouds(lx * 1.9 - 0.8, ly * 3.0 + 0.6))
            * smoothstep(-0.35, 0.55, -ly + lx * 0.35);
        let m_val = 1.65 * m_scale * mare * limb * (1.0 - wisp * 0.78);
        let m_rgb = [m_val * 1.02, m_val * 0.98, m_val * 0.92];
        col[0] = lerp_f32(col[0], m_rgb[0], disc);
        col[1] = lerp_f32(col[1], m_rgb[1], disc);
        col[2] = lerp_f32(col[2], m_rgb[2], disc);
        em[0] += m_rgb[0] * disc * 0.24;
        em[1] += m_rgb[1] * disc * 0.22;
        em[2] += m_rgb[2] * disc * 0.20;
    }
}

// Smooth C1 Studio Backdrop (ZERO horizon seam!) or Equirectangular `.hdr` IBL
#[inline]
pub(super) fn sample_backdrop(d: Vec3, env: &RenderEnv) -> [f32; 3] {
    if let Some(ref hdr) = env.hdri {
        return hdr.sample(d, 0.0);
    }
    if env.is_white { return [1.0, 1.0, 1.0]; }
    let t = smoothstep(-0.42, 0.78, d.y);
    let dy = (d.y - 0.04) * if env.cyclorama { 1.8 } else { 3.2 };
    let hb = (-dy * dy).exp() * if env.cyclorama { 0.28 } else { 0.65 };
    [
        lerp_f32(lerp_f32(env.low[0], env.high[0], t), env.mid[0], hb),
        lerp_f32(lerp_f32(env.low[1], env.high[1], t), env.mid[1], hb),
        lerp_f32(lerp_f32(env.low[2], env.high[2], t), env.mid[2], hb),
    ]
}

// Studio HDRI Softbox Reflections (IBL) OR Physically-Separated Outdoor Sky-Dome IBL
#[inline]
pub(super) fn sample_ibl(d: Vec3, rough: f32, env: &RenderEnv) -> [f32; 3] {
    if let Some(ref hdr) = env.hdri {
        return hdr.sample(d, rough);
    }
    if env.sky_cosmos {
        return super::sky_cosmos::sample_cosmic_ibl(d, rough, env);
    }
    let soft = lerp_f32(0.06, 0.45, rough);
    let att = lerp_f32(1.0, 0.28, rough);

    // Outdoor environments: NO white studio overhead strip unless user explicitly sets `softbox > 0`.
    // Uses physically-separated sky hemisphere + grazing sun lobe + cool opposite-sky shadow fill + neutral `bounce_col`.
    if env.is_outdoor {
        let t_sky = smoothstep(-0.08, 0.78, d.y);
        let dy = (d.y - 0.03) * lerp_f32(3.4, 1.5, rough);
        let hb = (-dy * dy).exp() * lerp_f32(0.62, 0.32, rough);
        let sky_rgb = [
            lerp_f32(env.mid[0], env.high[0], t_sky) + env.mid[0] * hb * 0.28,
            lerp_f32(env.mid[1], env.high[1], t_sky) + env.mid[1] * hb * 0.28,
            lerp_f32(env.mid[2], env.high[2], t_sky) + env.mid[2] * hb * 0.28,
        ];
        let gnd_t = smoothstep(-0.32, 0.08, d.y);
        let mut base = [
            lerp_f32(env.bounce_col[0], sky_rgb[0], gnd_t),
            lerp_f32(env.bounce_col[1], sky_rgb[1], gnd_t),
            lerp_f32(env.bounce_col[2], sky_rgb[2], gnd_t),
        ];
        // Directional sun/moon specular lobe in upper sky
        let sun_exp = lerp_f32(42.0, 4.0, rough).round() as u32;
        let sun_lobe = pow_u32(d.dot(env.key_panel_dir).max(0.0), sun_exp) * smoothstep(-0.06, 0.14, d.y);
        // Subtle cool-blue anti-solar sky fill (gives shadowed walls rich blue ambient without washing night/twilight)
        let opp_dir = Vec3::new(-env.key_panel_dir.x, 0.42, -env.key_panel_dir.z).norm();
        let opp_exp = lerp_f32(12.0, 2.0, rough).round() as u32;
        let opp_lobe = pow_u32(d.dot(opp_dir).max(0.0), opp_exp) * smoothstep(-0.05, 0.25, d.y) * 0.28;
        base[0] += (env.key_col[0] * sun_lobe + env.rim_col[0] * opp_lobe) * att;
        base[1] += (env.key_col[1] * sun_lobe + env.rim_col[1] * opp_lobe) * att;
        base[2] += (env.key_col[2] * sun_lobe + env.rim_col[2] * opp_lobe) * att;

        if env.softbox > 0.005 {
            let sb = env.softbox;
            let sb_att = lerp_f32(1.0, 0.48, rough) * sb;
            let overhead = smoothstep(0.62 - soft, 0.92, d.y) * smoothstep(0.65 + soft, 0.15, d.x.abs());
            let top_tent = smoothstep(0.28 - soft * 0.5, 0.85, d.y) * 0.45;
            base[0] += (overhead * 0.72 + top_tent) * sb_att;
            base[1] += (overhead * 0.72 + top_tent) * sb_att;
            base[2] += (overhead * 0.75 + top_tent) * sb_att;
        }
        return base;
    }

    // Studio / turntable / white / icon / dark_studio IBL
    // Keep pure-white camera backdrop decoupled from diffuse IBL so `env white` subjects stay vivid & shaded!
    let mut base = if env.is_white {
        let t = (d.y * 0.5 + 0.5).clamp(0.0, 1.0);
        [lerp_f32(0.11, 0.24, t), lerp_f32(0.12, 0.26, t), lerp_f32(0.13, 0.30, t)]
    } else {
        sample_backdrop(d, env)
    };
    let gnd_t = smoothstep(-0.35, 0.08, d.y);
    base[0] = lerp_f32(env.bounce_col[0], base[0], gnd_t);
    base[1] = lerp_f32(env.bounce_col[1], base[1], gnd_t);
    base[2] = lerp_f32(env.bounce_col[2], base[2], gnd_t);

    let overhead = smoothstep(0.62 - soft, 0.92, d.y) * smoothstep(0.65 + soft, 0.15, d.x.abs());
    let key_exp = lerp_f32(28.0, 3.0, rough).round() as u32;
    let rim_exp = lerp_f32(22.0, 3.0, rough).round() as u32;
    let key_panel = pow_u32(d.dot(env.key_panel_dir).max(0.0), key_exp);
    let rim_panel = pow_u32(d.dot(env.rim_panel_dir).max(0.0), rim_exp);

    base[0] += (env.strip_col[0] * overhead * 0.95 + env.key_col[0] * key_panel + env.rim_col[0] * rim_panel) * att;
    base[1] += (env.strip_col[1] * overhead * 0.95 + env.key_col[1] * key_panel + env.rim_col[1] * rim_panel) * att;
    base[2] += (env.strip_col[2] * overhead * 0.95 + env.key_col[2] * key_panel + env.rim_col[2] * rim_panel) * att;

    // Parametric 4-panel Studio Softbox Tent IBL (illuminates metals & glass cleanly from all angles even over dark backdrops!)
    if env.softbox > 0.005 {
        let sb = env.softbox;
        let sb_att = lerp_f32(1.0, 0.48, rough) * sb;
        let broad_exp = lerp_f32(5.0, 2.0, rough).round() as u32;
        let right_dir = Vec3::new(0.84, 0.36, 0.41).norm();
        let right_box = pow_u32(d.dot(right_dir).max(0.0), broad_exp) * 0.62;
        let left_dir = Vec3::new(-0.76, 0.46, 0.45).norm();
        let left_box = pow_u32(d.dot(left_dir).max(0.0), broad_exp) * 0.54;
        let top_tent = smoothstep(0.28 - soft * 0.5, 0.85, d.y) * 0.52;
        let front_dir = Vec3::new(0.18, 0.24, 0.95).norm();
        let front_card = pow_u32(d.dot(front_dir).max(0.0), broad_exp) * 0.36;
        let ground_bounce = smoothstep(0.10, -0.75, d.y) * 0.14 * sb;

        base[0] += (right_box * 1.12 + left_box * 1.05 + top_tent * 0.96 + front_card * 1.02) * sb_att + ground_bounce * 0.18;
        base[1] += (right_box * 1.06 + left_box * 1.04 + top_tent * 0.98 + front_card * 1.00) * sb_att + ground_bounce * 0.21;
        base[2] += (right_box * 0.96 + left_box * 1.12 + top_tent * 1.04 + front_card * 1.02) * sb_att + ground_bounce * 0.26;
    }
    base
}

#[derive(Clone, Copy)]
pub(super) struct BilinearTap {
    i00: usize,
    i10: usize,
    i01: usize,
    i11: usize,
    fx: f32,
    fy: f32,
}

#[inline]
pub(super) fn bilinear_tap(w: u32, h: u32, u: f32, v: f32) -> BilinearTap {
    let uu = (u - u.floor()) * w as f32;
    let vv = (1.0 - v - (1.0 - v).floor()) * h as f32;
    let x0f = uu.floor();
    let y0f = vv.floor();
    let x0 = (x0f as u32) % w;
    let y0 = (y0f as u32) % h;
    let x1 = if x0 + 1 == w { 0 } else { x0 + 1 };
    let y1 = if y0 + 1 == h { 0 } else { y0 + 1 };
    let ws = w as usize;
    BilinearTap {
        i00: (y0 as usize * ws + x0 as usize) * 4,
        i10: (y0 as usize * ws + x1 as usize) * 4,
        i01: (y1 as usize * ws + x0 as usize) * 4,
        i11: (y1 as usize * ws + x1 as usize) * 4,
        fx: uu - x0f,
        fy: vv - y0f,
    }
}

#[inline]
pub(super) fn nearest_idx(w: u32, h: u32, u: f32, v: f32) -> usize {
    let uu = (u - u.floor()) * w as f32;
    let vv = (1.0 - v - (1.0 - v).floor()) * h as f32;
    let x = (uu.floor() as u32).min(w.saturating_sub(1)) as usize;
    let y = (vv.floor() as u32).min(h.saturating_sub(1)) as usize;
    (y * w as usize + x) * 4
}

#[inline]
pub(super) fn sample_tap_rgb(buf: &[u8], t: BilinearTap) -> [f32; 3] {
    const INV255: f32 = 1.0 / 255.0;
    [
        lerp_f32(lerp_f32(buf[t.i00] as f32, buf[t.i10] as f32, t.fx), lerp_f32(buf[t.i01] as f32, buf[t.i11] as f32, t.fx), t.fy) * INV255,
        lerp_f32(lerp_f32(buf[t.i00 + 1] as f32, buf[t.i10 + 1] as f32, t.fx), lerp_f32(buf[t.i01 + 1] as f32, buf[t.i11 + 1] as f32, t.fx), t.fy) * INV255,
        lerp_f32(lerp_f32(buf[t.i00 + 2] as f32, buf[t.i10 + 2] as f32, t.fx), lerp_f32(buf[t.i01 + 2] as f32, buf[t.i11 + 2] as f32, t.fx), t.fy) * INV255,
    ]
}

#[inline]
pub(super) fn sample_tap_a(buf: &[u8], t: BilinearTap) -> f32 {
    const INV255: f32 = 1.0 / 255.0;
    lerp_f32(
        lerp_f32(buf[t.i00 + 3] as f32, buf[t.i10 + 3] as f32, t.fx),
        lerp_f32(buf[t.i01 + 3] as f32, buf[t.i11 + 3] as f32, t.fx),
        t.fy,
    ) * INV255
}

#[inline]
pub(super) fn sample_tap_r(buf: &[u8], t: BilinearTap) -> f32 {
    lerp_f32(
        lerp_f32(buf[t.i00 >> 2] as f32, buf[t.i10 >> 2] as f32, t.fx),
        lerp_f32(buf[t.i01 >> 2] as f32, buf[t.i11 >> 2] as f32, t.fx),
        t.fy,
    ) * (1.0 / 255.0)
}


pub(super) fn sample_vfx_bilinear(frame: &VfxFrame, u: f32, v: f32) -> ([f32; 3], f32) {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let fu = u.clamp(0.0, 0.9999) * (w - 1) as f32;
    let fv = v.clamp(0.0, 0.9999) * (h - 1) as f32;
    let x0 = fu.floor() as usize;
    let y0 = fv.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fu - x0 as f32;
    let ty = fv - y0 as f32;

    let p00 = y0 * w + x0;
    let p10 = y0 * w + x1;
    let p01 = y1 * w + x0;
    let p11 = y1 * w + x1;

    let mut rgb = [0.0f32; 3];
    for c in 0..3 {
        let top = lerp_f32(frame.hdr_emissive[p00][c], frame.hdr_emissive[p10][c], tx);
        let bot = lerp_f32(frame.hdr_emissive[p01][c], frame.hdr_emissive[p11][c], tx);
        rgb[c] = lerp_f32(top, bot, ty);
    }
    let a00 = frame.rgba[p00 * 4 + 3] as f32 / 255.0;
    let a10 = frame.rgba[p10 * 4 + 3] as f32 / 255.0;
    let a01 = frame.rgba[p01 * 4 + 3] as f32 / 255.0;
    let a11 = frame.rgba[p11 * 4 + 3] as f32 / 255.0;
    let a = lerp_f32(lerp_f32(a00, a10, tx), lerp_f32(a01, a11, tx), ty);
    (rgb, a)
}


#[inline(always)]
pub(super) fn eval_pbr_light(
    n: Vec3,
    v: Vec3,
    l: Vec3,
    albedo: [f32; 3],
    rough: f32,
    metal: f32,
    lcol: [f32; 3],
    atten: f32,
) -> [f32; 3] {
    let ndl = n.dot(l).max(0.0);
    if ndl <= 0.0 { return [0.0; 3]; }
    let ndv = n.dot(v).max(0.001);
    let h = (l + v).norm();
    let ndh = n.dot(h).max(0.0);
    let hdv = h.dot(v).max(0.0);

    let a = (rough * rough).max(0.003);
    let a2 = a * a;
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d_ggx = a2 / (PI * denom * denom).max(1e-6);

    let k = (rough + 1.0) * (rough + 1.0) * 0.125;
    let g = (ndv / (ndv * (1.0 - k) + k)) * (ndl / (ndl * (1.0 - k) + k));

    let f_pow = (1.0 - hdv).powi(5);
    let f0 = [
        lerp_f32(0.04, albedo[0], metal),
        lerp_f32(0.04, albedo[1], metal),
        lerp_f32(0.04, albedo[2], metal),
    ];
    let f = [
        f0[0] + (1.0 - f0[0]) * f_pow,
        f0[1] + (1.0 - f0[1]) * f_pow,
        f0[2] + (1.0 - f0[2]) * f_pow,
    ];

    let spec_k = ((d_ggx * g) / (4.0 * ndv * ndl).max(0.001)).min(2.8);
    let rad = [lcol[0] * atten * ndl, lcol[1] * atten * ndl, lcol[2] * atten * ndl];

    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let kd = (1.0 - f[c]) * (1.0 - metal);
        out[c] = (kd * albedo[c] / PI + f[c] * spec_k) * rad[c];
    }
    out
}

/// Charlie / Estevez-Kulla (2017) microcylinder cloth sheen BRDF with Ashikhmin visibility term.
/// Produces soft grazing retro-reflection for velvet, satin, silk, and fabric cloaks.
#[inline(always)]
pub(crate) fn eval_charlie_sheen(ndh: f32, ndv: f32, ndl: f32, rough: f32, sheen: f32) -> f32 {
    let a = rough.clamp(0.22, 1.0);
    let inv_r = 1.0 / a;
    let sin2h = (1.0 - ndh * ndh).max(1e-4);
    let d_charlie = (2.0 + inv_r) * sin2h.powf(inv_r * 0.5) / TAU;
    let vis = 1.0 / (4.0 * (ndl + ndv - ndl * ndv)).max(0.05);
    (d_charlie * vis * sheen).min(2.5)
}

/// Fast clean-room thin-film spectral interference RGB multiplier driven by `cos_theta` (NoV / HoV).
/// Shifts specular reflection tint across cyan -> violet -> gold for bubbles, crystals, and anodized armor.
#[inline(always)]
pub(crate) fn eval_iridescence_rgb(cos_theta: f32, strength: f32) -> [f32; 3] {
    let ct = cos_theta.clamp(0.0, 1.0);
    let phase = (2.2 * ct + 0.6) * PI;
    let ir = 0.5 + 0.5 * (phase * 1.00).cos();
    let ig = 0.5 + 0.5 * (phase * 1.18 + 2.094_395_2).cos();
    let ib = 0.5 + 0.5 * (phase * 1.36 + 4.188_790_3).cos();
    let env = ((0.42 + 0.58 * (1.0 - ct).powi(2)) * strength).clamp(0.0, 1.0);
    [
        lerp_f32(1.0, 0.24 + 1.16 * ir, env),
        lerp_f32(1.0, 0.24 + 1.16 * ig, env),
        lerp_f32(1.0, 0.24 + 1.16 * ib, env),
    ]
}

/// 1-command Studio Light Rig Presets (`3point`, `rembrandt`, `rim_hero`, `product_box`, `split_neon`).
/// Every preset places its primary directional key light first so both shadow-mapped GGX rasterizer
/// and Monte Carlo path tracer produce balanced, high-craft studio lighting immediately.
pub fn build_light_rig_preset(name: &str) -> Vec<crate::scene::LightDef> {
    use crate::scene::LightDef;
    let mk = |id: &str, kind: &str, pos: [f32; 3], color: &str, intensity: f32, target: [f32; 3], size: f32, angle: f32| LightDef {
        id: id.into(),
        kind: kind.into(),
        pos,
        color: color.into(),
        intensity,
        target,
        size,
        angle,
    };
    match name.trim().to_ascii_lowercase().as_str() {
        "rembrandt" | "portrait" => vec![
            mk("key", "dir", [4.8, 6.2, 3.8], "#ffe4be", 1.65, [0.0, 1.0, 0.0], 1.1, 34.0),
            mk("fill", "area", [-6.0, 2.5, 4.0], "#5c78a8", 0.30, [0.0, 0.8, 0.0], 3.2, 65.0),
            mk("kicker", "spot", [-4.2, 4.8, -5.0], "#ffcca0", 0.95, [0.0, 1.0, 0.0], 0.9, 40.0),
        ],
        "rim_hero" | "rim" | "hero" => vec![
            mk("key", "dir", [4.2, 8.0, 5.2], "#fff8f0", 1.30, [0.0, 0.9, 0.0], 1.4, 40.0),
            mk("rim_l", "spot", [-5.2, 5.5, -5.2], "#7cc8ff", 1.85, [0.0, 1.0, 0.0], 1.0, 46.0),
            mk("rim_r", "spot", [5.2, 4.5, -5.5], "#ffb06e", 1.55, [0.0, 1.0, 0.0], 1.0, 46.0),
            mk("bounce", "area", [0.0, -1.5, 4.5], "#8ea8cc", 0.35, [0.0, 0.8, 0.0], 3.5, 75.0),
        ],
        "product_box" | "product" | "lightbox" => vec![
            mk("key", "dir", [3.0, 9.5, 4.0], "#ffffff", 1.10, [0.0, 0.6, 0.0], 2.4, 50.0),
            mk("top_box", "area", [0.0, 6.5, 0.5], "#f8fbff", 1.45, [0.0, 0.5, 0.0], 3.6, 70.0),
            mk("left_box", "area", [-5.5, 3.2, 2.2], "#eef5ff", 1.05, [0.0, 0.6, 0.0], 3.0, 65.0),
            mk("right_box", "area", [5.5, 3.2, 2.2], "#fff7ee", 0.95, [0.0, 0.6, 0.0], 3.0, 65.0),
        ],
        "split_neon" | "neon" | "cyber" => vec![
            mk("key_cyan", "dir", [-5.5, 5.5, 4.0], "#2ee8ff", 1.55, [0.0, 0.8, 0.0], 1.8, 45.0),
            mk("key_magenta", "area", [5.5, 4.5, 3.5], "#ff2e9c", 1.75, [0.0, 0.8, 0.0], 2.2, 55.0),
            mk("rim_violet", "spot", [0.0, 7.2, -5.8], "#a86bff", 1.50, [0.0, 0.9, 0.0], 1.4, 52.0),
        ],
        _ => vec![
            mk("key", "dir", [5.5, 8.5, 5.5], "#fff5e6", 1.45, [0.0, 0.8, 0.0], 1.6, 42.0),
            mk("fill", "area", [-5.5, 4.0, 4.5], "#b4d2ff", 0.70, [0.0, 0.8, 0.0], 2.8, 60.0),
            mk("rim", "spot", [-3.5, 6.0, -6.0], "#e6f0ff", 1.35, [0.0, 1.0, 0.0], 1.2, 48.0),
        ],
    }
}

