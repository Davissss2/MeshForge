// Pure-Rust Anti-Aliased SDF 2D Vector Icons & SVG Path Equivalents (0 external deps)

use super::draw::Canvas;

#[inline]
fn sd_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

#[inline]
fn sd_box(px: f32, py: f32, bx: f32, by: f32) -> f32 {
    let (qx, qy) = (px.abs() - bx, py.abs() - by);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
}

/// Evaluates normalized signed distance (icon fits inside [-1, 1]^2, <= 0 is inside).
fn eval_icon_sdf(name: &str, x: f32, y: f32) -> f32 {
    match name {
        "coin" | "robux" => {
            let outer = x.hypot(y) - 0.88;
            let inner = sd_box(x, y, 0.24, 0.24) - 0.04;
            outer.max(-inner)
        }
        "gem" | "diamond" => {
            // Faceted hexagonal crystal diamond
            let top_cut = -y - 0.78;
            let sides = x.abs() * 0.86 + y * 0.50 - 0.62;
            let crown = x.abs() * 0.75 - y * 0.65 - 0.62;
            top_cut.max(sides).max(crown)
        }
        "star" | "spark" => {
            let ax = x.abs();
            let ay = y.abs();
            (ax.sqrt() + ay.sqrt() - 0.96) * 0.75
        }
        "heart" => {
            let ax = x.abs();
            let ny = -y + 0.15;
            if ax + ny > 1.0 {
                ((ax - 0.25).hypot(ny - 0.75) - 0.3535).min((ax - 0.38).hypot(ny - 0.35) - 0.45)
            } else {
                let d1 = (ax - 0.38).hypot(ny - 0.32) - 0.44;
                let d2 = sd_seg(ax, ny, 0.0, -0.78, 0.76, 0.16) - 0.16;
                if ny < 0.25 && ax < (ny + 0.80) * 0.92 { -0.2 } else { d1.min(d2) }
            }
        }
        "shield" => {
            let top = -y - 0.82;
            let side = x.abs() - 0.76 + (y.max(0.0) * 0.55);
            let bot = y + x.abs() * 0.92 - 0.92;
            top.max(side).max(bot)
        }
        "sword" => {
            let blade = sd_seg(x, y, -0.58, 0.58, 0.72, -0.72) - 0.14;
            let guard = sd_seg(x, y, -0.52, 0.08, -0.08, 0.52) - 0.11;
            let hilt = sd_seg(x, y, -0.78, 0.78, -0.35, 0.35) - 0.10;
            blade.min(guard).min(hilt)
        }
        "gear" | "settings" => {
            let r = x.hypot(y);
            let ang = y.atan2(x);
            let teeth = 0.72 + 0.15 * (ang * 8.0).cos().clamp(-0.6, 0.6);
            (r - teeth).max(-(r - 0.32))
        }
        "search" => {
            let ring = ((x + 0.14).hypot(y + 0.14) - 0.48).abs() - 0.11;
            let handle = sd_seg(x, y, 0.22, 0.22, 0.76, 0.76) - 0.12;
            ring.min(handle)
        }
        "close" | "x" => {
            let a = sd_seg(x, y, -0.62, -0.62, 0.62, 0.62) - 0.16;
            let b = sd_seg(x, y, 0.62, -0.62, -0.62, 0.62) - 0.16;
            a.min(b)
        }
        "crown" => {
            let base = sd_box(x, y - 0.42, 0.76, 0.22);
            let p1 = sd_seg(x, y, -0.70, 0.32, -0.58, -0.52) - 0.14;
            let p2 = sd_seg(x, y, 0.0, 0.32, 0.0, -0.68) - 0.16;
            let p3 = sd_seg(x, y, 0.70, 0.32, 0.58, -0.52) - 0.14;
            let mid = sd_box(x, y - 0.12, 0.64, 0.26);
            base.min(p1).min(p2).min(p3).min(mid)
        }
        "lock" => {
            let body = sd_box(x, y - 0.28, 0.62, 0.48) - 0.08;
            let shackle = ((x.hypot((y + 0.22).min(0.0)) - 0.38).abs() - 0.11).max(y + 0.15);
            body.min(shackle)
        }
        "check" => {
            let a = sd_seg(x, y, -0.64, 0.04, -0.16, 0.56) - 0.15;
            let b = sd_seg(x, y, -0.16, 0.56, 0.70, -0.52) - 0.15;
            a.min(b)
        }
        "play" => {
            let left = -x - 0.52;
            let top = y * 0.86 + x * 0.50 - 0.34;
            let bot = -y * 0.86 + x * 0.50 - 0.34;
            left.max(top).max(bot)
        }
        "bag" | "inventory" => {
            let body = sd_box(x, y - 0.20, 0.66, 0.56) - 0.10;
            let handle = ((x.hypot((y + 0.34).min(0.0)) - 0.34).abs() - 0.10).max(y + 0.25);
            body.min(handle)
        }
        "bolt" | "lightning" => {
            let a = sd_seg(x, y, 0.20, -0.82, -0.34, 0.04) - 0.16;
            let b = sd_seg(x, y, -0.34, 0.04, 0.28, 0.04) - 0.13;
            let c = sd_seg(x, y, 0.28, 0.04, -0.22, 0.84) - 0.15;
            a.min(b).min(c)
        }
        "flame" | "fire" => {
            let sway = 0.14 * (-y * 2.4).sin() * ((-y).max(0.0));
            let fx = x - sway;
            let body = (fx * 1.25).hypot(y - 0.18) - 0.58 * (1.0 - ((-y).max(0.0) * 0.55));
            let tip = sd_seg(fx, y, 0.0, 0.12, 0.06, -0.84) - 0.22 * (1.0 - ((-y).max(0.0) * 0.78));
            let lick = sd_seg(x, y, -0.26, 0.20, -0.44, -0.34) - 0.11;
            let hole = ((x - 0.02) * 1.6).hypot(y - 0.28) - 0.22;
            body.min(tip).min(lick).max(-hole)
        }
        "trophy" => {
            let cup = sd_box(x, y + 0.24, 0.46, 0.42) - 0.08;
            let stem = sd_box(x, y - 0.34, 0.14, 0.28);
            let foot = sd_box(x, y - 0.68, 0.48, 0.12);
            let h1 = ((x + 0.52).hypot(y + 0.28) - 0.24).abs() - 0.08;
            let h2 = ((x - 0.52).hypot(y + 0.28) - 0.24).abs() - 0.08;
            cup.min(stem).min(foot).min(h1).min(h2)
        }
        "plus" => sd_box(x, y, 0.68, 0.16).min(sd_box(x, y, 0.16, 0.68)),
        "minus" => sd_box(x, y, 0.68, 0.16),
        "arrow_r" => {
            let shaft = sd_seg(x, y, -0.68, 0.0, 0.56, 0.0) - 0.13;
            let h1 = sd_seg(x, y, 0.62, 0.0, 0.14, -0.50) - 0.13;
            let h2 = sd_seg(x, y, 0.62, 0.0, 0.14, 0.50) - 0.13;
            shaft.min(h1).min(h2)
        }
        "arrow_l" => {
            let shaft = sd_seg(x, y, 0.68, 0.0, -0.56, 0.0) - 0.13;
            let h1 = sd_seg(x, y, -0.62, 0.0, -0.14, -0.50) - 0.13;
            let h2 = sd_seg(x, y, -0.62, 0.0, -0.14, 0.50) - 0.13;
            shaft.min(h1).min(h2)
        }
        _ => x.hypot(y) - 0.72,
    }
}

pub(super) fn draw_vector_icon(
    canvas: &mut Canvas,
    name: &str,
    cx: i32,
    cy: i32,
    radius: i32,
    fg: [u8; 3],
    outline: [u8; 3],
) {
    let r = radius.max(6) as f32;
    let key = name.trim().to_lowercase();
    let pad = (r * 0.28).ceil() as i32 + 2;
    let bound = radius.max(6) + pad;
    let aa = (1.15 / r).max(0.02);
    let out_w = (2.2 / r).clamp(0.08, 0.22);

    for dy in -bound..=bound {
        let ny = dy as f32 / r;
        for dx in -bound..=bound {
            let nx = dx as f32 / r;
            let d = eval_icon_sdf(&key, nx, ny);
            if d > out_w + aa {
                continue;
            }
            if d <= 0.0 {
                // Subtle top highlight for 3D icon polish
                let hi = ((-ny * 0.5 + 0.5).clamp(0.0, 1.0) * 0.22).min(0.22);
                let col = [
                    (fg[0] as f32 * (1.0 - hi) + 255.0 * hi).round() as u8,
                    (fg[1] as f32 * (1.0 - hi) + 255.0 * hi).round() as u8,
                    (fg[2] as f32 * (1.0 - hi) + 255.0 * hi).round() as u8,
                ];
                let cov = ((-d) / aa).clamp(0.0, 1.0);
                if cov >= 0.99 {
                    canvas.put(cx + dx, cy + dy, col);
                } else {
                    canvas.blend(cx + dx, cy + dy, outline, 1.0);
                    canvas.blend(cx + dx, cy + dy, col, cov);
                }
            } else {
                let cov = ((out_w + aa - d) / aa).clamp(0.0, 1.0);
                canvas.blend(cx + dx, cy + dy, outline, cov);
            }
        }
    }
}

/// Clean SVG `<path>` or `<polygon>` markup inside a 24x24 viewBox for SVG export.
pub(super) fn svg_icon_path(name: &str) -> &'static str {
    match name.trim().to_lowercase().as_str() {
        "coin" | "robux" => "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm-3 7h6v6H9V9z",
        "gem" | "diamond" => "M6 3h12l4 6-10 12L2 9l4-6z",
        "star" | "spark" => "M12 2l2.9 7.1L22 12l-7.1 2.9L12 22l-2.9-7.1L2 12l7.1-2.9L12 2z",
        "heart" => "M12 21s-7.5-4.8-9.5-9.2C1 8.5 3.2 4.5 7 4.5c2.2 0 3.9 1.2 5 2.8 1.1-1.6 2.8-2.8 5-2.8 3.8 0 6 4 4.5 7.3C19.5 16.2 12 21 12 21z",
        "shield" => "M12 2l8 3v6c0 5.2-3.4 9.6-8 11-4.6-1.4-8-5.8-8-11V5l8-3z",
        "sword" => "M20 4l-9.5 9.5-2-2L18 2h2v2zM9 15l-5 5-2-2 5-5-2-2 1.5-1.5 5 5L11 16l-2-1z",
        "gear" | "settings" => "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zm9 4l-2.1 1.2.3 2.4-2.3.7-1.1 2.1-2.4-.5-1.4 2-1.4-2-2.4.5-1.1-2.1-2.3-.7.3-2.4L3 12l2.1-1.2-.3-2.4 2.3-.7 1.1-2.1 2.4.5L12 4l1.4 2 2.4-.5 1.1 2.1 2.3.7-.3 2.4L21 12z",
        "search" => "M10.5 3a7.5 7.5 0 1 0 4.6 13.4l4.7 4.7 1.4-1.4-4.7-4.7A7.5 7.5 0 0 0 10.5 3zm0 2a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11z",
        "close" | "x" => "M6 4.6L12 10.6l6-6L19.4 6l-6 6 6 6-1.4 1.4-6-6-6 6L4.6 18l6-6-6-6L6 4.6z",
        "crown" => "M3 18h18v2H3v-2zm0-2L5 7l4.5 4L12 5l2.5 6L19 7l2 9H3z",
        "lock" => "M6 10V8a6 6 0 1 1 12 0v2h2v11H4V10h2zm2 0h8V8a4 4 0 1 0-8 0v2z",
        "check" => "M9 16.2L4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4L9 16.2z",
        "play" => "M6 4l14 8-14 8V4z",
        "bag" | "inventory" => "M7 8V7a5 5 0 0 1 10 0v1h3v13H4V8h3zm2 0h6V7a3 3 0 0 0-6 0v1z",
        "bolt" | "lightning" => "M13 2L4 14h7l-1 8 10-12h-7l0-8z",
        "flame" | "fire" => "M12 2c2.5 3.4 6 6.2 6 11a6 6 0 1 1-12 0c0-3 1.7-5.7 3.2-7.5.4 1.4 1.2 2.2 2 2.5C10.8 5.8 11.4 3.8 12 2z",
        "trophy" => "M6 4h12v5a6 6 0 0 1-5 5.9V18h4v2H7v-2h4v-3.1A6 6 0 0 1 6 9V4z",
        "plus" => "M11 4h2v7h7v2h-7v7h-2v-7H4v-2h7V4z",
        "minus" => "M4 11h16v2H4v-2z",
        "arrow_r" => "M4 11h12.2l-4.6-4.6L13 5l7 7-7 7-1.4-1.4 4.6-4.6H4v-2z",
        "arrow_l" => "M20 11H7.8l4.6-4.6L11 5l-7 7 7 7 1.4-1.4L7.8 13H20v-2z",
        _ => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
    }
}
