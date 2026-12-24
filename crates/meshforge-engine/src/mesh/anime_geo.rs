// Parametric Anime Hair Lock (`hair_lock`) & Smooth Tapered Ribbon (`ribbon_curve`)
// Clean-room MIT Catmull-Rom parallel-transport sweep with diamond/star/blade/tri cross-sections & auto-taper.

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::primitives::parse_points_3d;
use super::shapes::resample_catmull;
use super::Mesh;

fn parse_named_or_pos(params: &[String]) -> (Vec<&str>, Vec<(&str, &str)>) {
    let mut pos = Vec::new();
    let mut named = Vec::new();
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            named.push((k, v));
        } else {
            pos.push(p.as_str());
        }
    }
    (pos, named)
}

fn build_profile(sec: &str, w: f32, t: f32) -> Vec<(f32, f32)> {
    let hw = w * 0.5;
    let ht = t * 0.5;
    match sec {
        "star" => {
            let mut pts = Vec::with_capacity(8);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * TAU;
                let r = if i % 2 == 0 { 1.0 } else { 0.48 };
                pts.push((a.cos() * hw * r, a.sin() * ht * r));
            }
            pts
        }
        "tri" | "triangle" => vec![
            (0.0, ht),
            (hw, -ht * 0.65),
            (-hw, -ht * 0.65),
        ],
        "blade" => vec![
            (hw, 0.0),
            (hw * 0.45, ht),
            (-hw * 0.45, ht),
            (-hw, 0.0),
            (-hw * 0.45, -ht * 0.7),
            (hw * 0.45, -ht * 0.7),
        ],
        // Default: crisp 4-point anime diamond lock (bold central ridge, sharp edges)
        _ => vec![
            (hw, 0.0),
            (0.0, ht),
            (-hw, 0.0),
            (0.0, -ht * 0.75),
        ],
    }
}

fn parallel_transport_frames(pts: &[Vec3]) -> Vec<(Vec3, Vec3, Vec3)> {
    let n = pts.len();
    let mut frames = Vec::with_capacity(n);
    let mut tangents = Vec::with_capacity(n);
    for i in 0..n {
        let tg = if i == 0 {
            (pts[1] - pts[0]).norm()
        } else if i + 1 == n {
            (pts[n - 1] - pts[n - 2]).norm()
        } else {
            (pts[i + 1] - pts[i - 1]).norm()
        };
        tangents.push(if tg.len_sq() > 1e-8 { tg } else { Vec3::new(0.0, -1.0, 0.0) });
    }
    let up_ref = if tangents[0].z.abs() < 0.9 { Vec3::new(0.0, 0.0, 1.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let mut side = tangents[0].cross(up_ref).norm();
    let mut normal = side.cross(tangents[0]).norm();
    frames.push((tangents[0], side, normal));

    for i in 1..n {
        let t_prev = tangents[i - 1];
        let t_cur = tangents[i];
        let axis = t_prev.cross(t_cur);
        let alen = axis.len();
        if alen > 1e-5 {
            let k = axis * (1.0 / alen);
            let dot = t_prev.dot(t_cur).clamp(-1.0, 1.0);
            let ang = dot.acos();
            let (sa, ca) = ang.sin_cos();
            let rot = |v: Vec3| -> Vec3 {
                v * ca + k.cross(v) * sa + k * (k.dot(v) * (1.0 - ca))
            };
            side = rot(side).norm();
            normal = side.cross(t_cur).norm();
        } else {
            normal = side.cross(t_cur).norm();
            side = t_cur.cross(normal).norm();
        }
        frames.push((t_cur, side, normal));
    }
    frames
}

/// Parametric curved anime hair lock with diamond/star/blade/tri cross-section & automatic root-to-tip taper.
/// DSL: `hair_lock <id> ["x0,y0,z0;x1,y1,z1;..."] [w=0.14] [t=0.07] [sec=diamond|star|blade|tri] [tip=0.03] [segs=14] [twist=0]`
pub fn make_hair_lock(params: &[String]) -> Mesh {
    let (pos, named) = parse_named_or_pos(params);
    let mut pts_raw = pos
        .first()
        .filter(|s| s.contains(';') || s.contains('|') || s.contains(','))
        .map(|s| parse_points_3d(s))
        .unwrap_or_default();
    if pts_raw.len() < 2 {
        // Default iconic swept anime lock
        pts_raw = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, -0.10, 0.11),
            Vec3::new(0.0, -0.25, 0.16),
            Vec3::new(0.0, -0.44, 0.07),
        ];
    }

    let mut width = 0.14f32;
    let mut thick = 0.075f32;
    let mut sec = "diamond".to_string();
    let mut tip = 0.02f32;
    let mut segs = 12u32;
    let mut twist_deg = 0.0f32;

    let pos_num_start = if pos.first().map(|s| s.contains(';') || s.contains('|') || s.contains(',')).unwrap_or(false) { 1 } else { 0 };
    if let Some(s) = pos.get(pos_num_start) { if let Ok(v) = s.parse() { width = v; } }
    if let Some(s) = pos.get(pos_num_start + 1) { if let Ok(v) = s.parse() { thick = v; } }

    for (k, v) in named {
        match k.to_lowercase().as_str() {
            "w" | "width" => if let Ok(x) = v.parse::<f32>() { width = x.clamp(0.01, 4.0); },
            "t" | "thick" | "thickness" => if let Ok(x) = v.parse::<f32>() { thick = x.clamp(0.005, 4.0); },
            "sec" | "section" | "profile" => sec = v.to_lowercase(),
            "tip" => if let Ok(x) = v.parse::<f32>() { tip = x.clamp(0.0, 1.0); },
            "seg" | "segs" | "steps" => if let Ok(x) = v.parse::<u32>() { segs = x.clamp(4, 32); },
            "twist" => if let Ok(x) = v.parse::<f32>() { twist_deg = x; },
            _ => {}
        }
    }

    let sub_per_span = (segs as usize / (pts_raw.len() - 1).max(1)).clamp(2, 10);
    let curve = resample_catmull(&pts_raw, sub_per_span, false);
    let frames = parallel_transport_frames(&curve);
    let profile = build_profile(&sec, width, thick);
    let p_len = profile.len();
    let n = curve.len();

    let mut m = Mesh::new();
    let twist_rad = twist_deg.to_radians();

    for i in 0..n {
        let u = i as f32 / (n - 1).max(1) as f32;
        // Full silhouette near root-to-upper-mid, then crisp anime taper to spike tip
        let swell = if u < 0.22 {
            0.78 + 0.22 * (u / 0.22).sin()
        } else {
            let k = ((u - 0.22) / 0.78).clamp(0.0, 1.0);
            (1.0 - k * k * 0.96).max(tip)
        };
        let (_, mut side, mut normal) = frames[i];
        if twist_rad.abs() > 1e-4 {
            let (st, ct) = (u * twist_rad).sin_cos();
            let ns = side * ct + normal * st;
            let nn = normal * ct - side * st;
            side = ns;
            normal = nn;
        }
        for (j, &(px, py)) in profile.iter().enumerate() {
            let v_uv = j as f32 / p_len as f32;
            let offset = side * (px * swell) + normal * (py * swell);
            let nrm = if offset.len_sq() > 1e-8 { offset.norm() } else { normal };
            m.push_vert(curve[i] + offset, nrm, Vec2::new(v_uv, u));
        }
    }

    for i in 0..(n - 1) {
        let r0 = (i * p_len) as u32;
        let r1 = ((i + 1) * p_len) as u32;
        for j in 0..p_len {
            let jn = (j + 1) % p_len;
            m.push_quad(r0 + j as u32, r0 + jn as u32, r1 + jn as u32, r1 + j as u32);
        }
    }

    // Cap root & apex tip so mesh is watertight closed
    let root_center = m.push_vert(curve[0], frames[0].0 * -1.0, Vec2::new(0.5, 0.0));
    for j in 0..p_len {
        let jn = (j + 1) % p_len;
        m.push_tri(root_center, jn as u32, j as u32);
    }
    let tip_pos = curve[n - 1] + frames[n - 1].0 * (width * 0.18);
    let tip_center = m.push_vert(tip_pos, frames[n - 1].0, Vec2::new(0.5, 1.0));
    let last_r = ((n - 1) * p_len) as u32;
    for j in 0..p_len {
        let jn = (j + 1) % p_len;
        m.push_tri(tip_center, last_r + j as u32, last_r + jn as u32);
    }

    super::ensure_outward_winding(&mut m);
    m.compute_smooth_normals();
    m
}

/// Parametric smooth Catmull-Rom ribbon curve for energy trails, anime sashes, scarves, rings & slash arcs.
/// DSL: `ribbon_curve <id> ["x0,y0,z0;x1,y1,z1;..."] [w=0.25] [twist=0] [taper=1|0|tail|head] [closed=0|1] [crescent=0] [up=nx,ny,nz] [segs=32] [double=1]`
pub fn make_ribbon_curve(params: &[String]) -> Mesh {
    let (pos, named) = parse_named_or_pos(params);
    let mut pts_raw = pos
        .first()
        .filter(|s| s.contains(';') || s.contains('|') || s.contains(','))
        .map(|s| parse_points_3d(s))
        .unwrap_or_default();
    if pts_raw.len() < 2 {
        pts_raw = vec![
            Vec3::new(-0.8, 0.0, 0.0),
            Vec3::new(-0.25, 0.25, 0.35),
            Vec3::new(0.35, 0.10, -0.25),
            Vec3::new(0.85, 0.45, 0.15),
        ];
    }

    let mut width = 0.25f32;
    let mut twist_deg = 0.0f32;
    let mut taper_arg: Option<String> = None;
    let mut closed_arg: Option<bool> = None;
    let mut crescent = false;
    let mut sharp = 0.0f32;
    let mut double_sided = true;
    let mut segs = 32u32;
    let mut custom_up: Option<Vec3> = None;

    let pos_num_start = if pos.first().map(|s| s.contains(';') || s.contains('|') || s.contains(',')).unwrap_or(false) { 1 } else { 0 };
    if let Some(s) = pos.get(pos_num_start) { if let Ok(v) = s.parse() { width = v; } }
    if let Some(s) = pos.get(pos_num_start + 1) { if let Ok(v) = s.parse() { twist_deg = v; } }

    for (k, v) in named {
        match k.to_lowercase().as_str() {
            "w" | "width" => if let Ok(x) = v.parse::<f32>() { width = x.clamp(0.005, 8.0); },
            "twist" => if let Ok(x) = v.parse::<f32>() { twist_deg = x; },
            "taper" => taper_arg = Some(v.to_lowercase()),
            "closed" | "loop" => closed_arg = Some(v != "0" && !v.eq_ignore_ascii_case("false")),
            "crescent" => crescent = v != "0" && !v.eq_ignore_ascii_case("false"),
            "sharp" | "whip" => if let Ok(x) = v.parse::<f32>() { sharp = x.clamp(0.0, 2.0); },
            "double" | "ds" => double_sided = v != "0" && !v.eq_ignore_ascii_case("false"),
            "seg" | "segs" | "steps" => if let Ok(x) = v.parse::<u32>() { segs = x.clamp(4, 128); },
            "up" | "normal" | "nrm" => {
                let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if nums.len() >= 3 {
                    let uv = Vec3::new(nums[0], nums[1], nums[2]);
                    if uv.len_sq() > 1e-6 { custom_up = Some(uv.norm()); }
                }
            }
            _ => {}
        }
    }

    let auto_closed = pts_raw.len() >= 4
        && (pts_raw[0] - pts_raw[pts_raw.len() - 1]).len() < 1e-3;
    let closed = closed_arg.unwrap_or(auto_closed) && pts_raw.len() >= 3;
    if closed {
        while pts_raw.len() >= 4 && (pts_raw[0] - pts_raw[pts_raw.len() - 1]).len() < 1e-3 {
            pts_raw.pop();
        }
    }

    // Taper mode: `none` (default for closed loops), `both` (default for open), `tail` (comet/whip), `head` (dash blade).
    let taper_mode = match taper_arg.as_deref() {
        Some("0" | "false" | "none" | "off") => "none",
        Some("tail" | "comet" | "whip" | "out") => "tail",
        Some("head" | "dash" | "in") => "head",
        Some(_) => "both",
        None => if closed { "none" } else { "both" },
    };

    // Resample densely via Catmull-Rom (periodic when closed!), then arc-length resample to EXACTLY `segs` uniform steps!
    let spans = if closed { pts_raw.len().max(1) } else { (pts_raw.len() - 1).max(1) };
    let sub_per_span = ((segs as usize * 2) / spans).clamp(4, 24);
    let mut dense = resample_catmull(&pts_raw, sub_per_span, closed);
    if closed {
        if let Some(&first) = dense.first() {
            dense.push(first);
        }
    }
    let mut cum = Vec::with_capacity(dense.len());
    cum.push(0.0f32);
    for w_pair in dense.windows(2) {
        cum.push(cum.last().copied().unwrap_or(0.0) + (w_pair[1] - w_pair[0]).len());
    }
    let total_len = cum.last().copied().unwrap_or(1.0).max(1e-5);
    let n = (segs as usize) + 1;
    let mut curve = Vec::with_capacity(n);
    let mut cursor = 0usize;
    for i in 0..n {
        let target_d = (i as f32 / (n - 1).max(1) as f32) * total_len;
        while cursor + 2 < dense.len() && cum[cursor + 1] < target_d {
            cursor += 1;
        }
        let span = (cum[cursor + 1] - cum[cursor]).max(1e-6);
        let f = ((target_d - cum[cursor]) / span).clamp(0.0, 1.0);
        curve.push(dense[cursor] * (1.0 - f) + dense[cursor + 1] * f);
    }
    if closed && n >= 2 {
        curve[n - 1] = curve[0];
    }

    let frames = parallel_transport_frames(&curve);
    let half_w = width * 0.5;
    let twist_rad = twist_deg.to_radians();

    let mut m = Mesh::new();
    for i in 0..n {
        let u = i as f32 / (n - 1).max(1) as f32;
        let (mut tg, mut side, mut normal) = frames[i];
        if closed && (i == 0 || i == n - 1) && n >= 3 {
            let wrap_tg = curve[1] - curve[n - 2];
            if wrap_tg.len_sq() > 1e-8 {
                tg = wrap_tg.norm();
            }
            if custom_up.is_none() && i == n - 1 {
                side = frames[0].1;
                normal = frames[0].2;
            }
        }
        if let Some(up_lock) = custom_up {
            // Lock ribbon surface normal toward `up_lock` so curved 3D slash ribbons face the camera cleanly!
            let s_raw = tg.cross(up_lock);
            if s_raw.len_sq() > 1e-6 {
                side = s_raw.norm();
                normal = side.cross(tg).norm();
            }
        }
        if twist_rad.abs() > 1e-4 {
            let (st, ct) = ((u - 0.5) * twist_rad).sin_cos();
            let ns = side * ct + normal * st;
            let nn = normal * ct - side * st;
            side = ns;
            normal = nn;
        }
        let scale_w = if crescent {
            // Asymmetric anime crescent: wispy tail -> bold leading crest (~u=0.68) -> needle-sharp tip
            let p_exp = 0.55 + sharp * 0.85;
            let s = (u * std::f32::consts::PI).sin().max(0.0).powf(p_exp);
            let asym = if sharp > 0.05 { 0.14 + 0.96 * u.powf(0.80) } else { 0.35 + 0.75 * u.powf(0.65) };
            let min_w = if sharp > 0.05 { 0.002 } else { 0.03 };
            (s * asym).clamp(min_w, 1.15)
        } else {
            match taper_mode {
                "tail" => {
                    let head_in = (u / 0.08).min(1.0).powf(0.45);
                    let tail_out = (1.0 - u).max(0.0).powf(1.15 + sharp * 0.45);
                    (head_in * tail_out).clamp(0.002, 1.0)
                }
                "head" => {
                    let tail_in = u.max(0.0).powf(1.15 + sharp * 0.45);
                    let head_out = ((1.0 - u) / 0.14).min(1.0).powf(0.55);
                    (tail_in * head_out).clamp(0.002, 1.0)
                }
                "both" => {
                    let p_exp = 0.55 + sharp * 0.85;
                    let min_w = if sharp > 0.05 { 0.002 } else { 0.04 };
                    ((u * std::f32::consts::PI).sin().max(0.0).powf(p_exp)).clamp(min_w, 1.0)
                }
                _ => 1.0,
            }
        };
        let end_a = if crescent || taper_mode == "both" {
            ((u / 0.08).min(1.0) * ((1.0 - u) / 0.08).min(1.0)).clamp(0.0, 1.0)
        } else if taper_mode == "tail" {
            ((u / 0.03).min(1.0) * ((1.0 - u) / 0.06).min(1.0)).clamp(0.0, 1.0)
        } else if taper_mode == "head" {
            ((u / 0.06).min(1.0) * ((1.0 - u) / 0.03).min(1.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let w = half_w * scale_w;
        m.push_vert(curve[i] - side * w, normal, Vec2::new(u, 0.0));
        m.colors.push([1.0, 1.0, 1.0, end_a]);
        m.push_vert(curve[i] + side * w, normal, Vec2::new(u, 1.0));
        m.colors.push([1.0, 1.0, 1.0, end_a]);
    }
    for i in 0..(n - 1) {
        let b = (i * 2) as u32;
        m.push_quad(b, b + 1, b + 3, b + 2);
        if double_sided {
            m.push_quad(b + 2, b + 3, b + 1, b);
        }
    }
    m.compute_smooth_normals();
    m
}
