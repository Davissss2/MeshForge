// Layer-1 Universal Parametric Architectural Craft Kit (0 theme hardcodes)
// Reusable multi-material architectural detail primitives:
// - `balustrade`: veranda/balcony/bridge railings with posts, balusters, rails, base collars & finials
// - `bracket_set`: corbelled multi-tier eave brackets (`dougong`, `corbel`, `cantilever`) + metal end-caps
// - `lattice_panel`: true 3D framed shoji/mullion/planked double doors & fine lattice screens

use crate::math::Vec3;
use super::arch_env::append_box_at;
use super::arch_roof_ornaments::{append_gold_cap, append_lathe_y};
use super::Mesh;

#[derive(Clone, Debug)]
pub struct BalustradeParams {
    pub len: f32,
    pub height: f32,
    pub posts: u32,
    pub rails: u32,
    pub post_w: f32,
    pub finial: String,
    pub collar: bool,
    pub balusters: bool,
    pub overhang: f32,
}

impl Default for BalustradeParams {
    fn default() -> Self {
        Self {
            len: 4.0,
            height: 0.82,
            posts: 4,
            rails: 3,
            post_w: 0.12,
            finial: "giboshi".into(),
            collar: true,
            balusters: false,
            overhang: 0.08,
        }
    }
}

/// Builds a parametric balustrade along local X (`-len/2..+len/2`), grounded at `y=0`.
/// Returns `(wood, accent, base)` for crisp multi-material assignment.
pub fn build_balustrade_parts(p: &BalustradeParams) -> (Mesh, Mesh, Mesh) {
    let mut wood = Mesh::new();
    let mut accent = Mesh::new();
    let mut base = Mesh::new();

    let len = p.len.clamp(0.4, 30.0);
    let h = p.height.clamp(0.3, 3.0);
    let pw = p.post_w.clamp(0.04, 0.35);
    let n_posts = p.posts.clamp(2, 24);
    let n_rails = p.rails.clamp(2, 4);
    let rail_len = len + p.overhang.clamp(0.0, 0.4) * 2.0;
    let fin = p.finial.to_ascii_lowercase();

    // Horizontal beveled rails (bottom sill, mid rail(s), wider top handrail)
    let rail_ys: Vec<(f32, f32, f32)> = match n_rails {
        2 => vec![(h * 0.20, pw * 0.78, pw * 0.68), (h - pw * 0.45, pw * 1.18, pw * 0.78)],
        4 => vec![
            (h * 0.14, pw * 0.82, pw * 0.70),
            (h * 0.44, pw * 0.72, pw * 0.62),
            (h * 0.72, pw * 0.72, pw * 0.62),
            (h - pw * 0.42, pw * 1.18, pw * 0.78),
        ],
        _ => vec![
            (h * 0.18, pw * 0.84, pw * 0.72),
            (h * 0.56, pw * 0.76, pw * 0.64),
            (h - pw * 0.42, pw * 1.18, pw * 0.78),
        ],
    };
    for &(ry, rw_z, rh) in &rail_ys {
        append_box_at(&mut wood, Vec3::new(0.0, ry, 0.0), Vec3::new(rail_len, rh, rw_z), 0.5);
    }

    // Main newel posts + optional dark base collars + optional sculpted finials
    let post_h = h + pw * 0.55;
    for i in 0..n_posts {
        let f = i as f32 / (n_posts - 1).max(1) as f32;
        let px = (f - 0.5) * len;
        append_box_at(&mut wood, Vec3::new(px, post_h * 0.5, 0.0), Vec3::new(pw, post_h, pw), 0.5);
        // Subtle bevel capital block under finial
        append_box_at(
            &mut wood,
            Vec3::new(px, post_h + pw * 0.12, 0.0),
            Vec3::new(pw * 1.16, pw * 0.24, pw * 1.16),
            0.5,
        );
        if p.collar {
            append_box_at(
                &mut base,
                Vec3::new(px, pw * 0.24, 0.0),
                Vec3::new(pw * 1.14, pw * 0.48, pw * 1.14),
                0.5,
            );
            append_box_at(
                &mut accent,
                Vec3::new(px, pw * 0.54, 0.0),
                Vec3::new(pw * 1.08, pw * 0.12, pw * 1.08),
                0.5,
            );
        }
        let fy = post_h + pw * 0.22;
        let r = pw * 0.62;
        if fin == "giboshi" || fin == "lotus" || fin == "temple" {
            // Smooth bulbous traditional giboshi lotus-acorn finial with double neck collar & rounded crown
            let prof = [
                (r * 0.96, 0.0),
                (r * 1.04, r * 0.28),
                (r * 0.82, r * 0.48),
                (r * 1.08, r * 0.66),
                (r * 0.78, r * 0.88),
                (r * 1.18, r * 1.38),
                (r * 1.24, r * 1.72),
                (r * 1.04, r * 2.12),
                (r * 0.64, r * 2.42),
                (r * 0.22, r * 2.62),
                (0.004, r * 2.70),
            ];
            append_lathe_y(&mut accent, Vec3::new(px, fy, 0.0), &prof, 18);
        } else if fin == "sphere" || fin == "ball" {
            let prof = [
                (r * 0.95, 0.0),
                (r * 0.65, r * 0.35),
                (r * 1.02, r * 0.95),
                (r * 1.10, r * 1.45),
                (r * 0.86, r * 1.95),
                (r * 0.35, r * 2.30),
                (0.004, r * 2.42),
            ];
            append_lathe_y(&mut accent, Vec3::new(px, fy, 0.0), &prof, 12);
        } else if fin == "spire" || fin == "cone" {
            let prof = [
                (r * 1.0, 0.0),
                (r * 1.05, r * 0.32),
                (r * 0.70, r * 1.10),
                (r * 0.30, r * 2.15),
                (0.004, r * 2.90),
            ];
            append_lathe_y(&mut accent, Vec3::new(px, fy, 0.0), &prof, 10);
        }
    }

    // Optional vertical balusters (classic picket style) OR traditional clean horizontal spacer blocks (`tsuka`)
    let bot_y = rail_ys.first().map(|r| r.0).unwrap_or(h * 0.18);
    let top_y = rail_ys.last().map(|r| r.0).unwrap_or(h - pw * 0.42);
    if p.balusters {
        let seg_w = len / (n_posts - 1).max(1) as f32;
        let sub_per_bay = (seg_w / (pw * 4.2)).round().clamp(1.0, 6.0) as u32;
        let bw = pw * 0.54;
        let bh = (top_y - bot_y).max(0.1);
        for bay in 0..(n_posts - 1) {
            let x0 = (bay as f32 / (n_posts - 1) as f32 - 0.5) * len;
            let x1 = ((bay + 1) as f32 / (n_posts - 1) as f32 - 0.5) * len;
            for s in 1..=sub_per_bay {
                let t = s as f32 / (sub_per_bay + 1) as f32;
                let bx = x0 + (x1 - x0) * t;
                append_box_at(&mut wood, Vec3::new(bx, bot_y + bh * 0.5, 0.0), Vec3::new(bw, bh, bw), 0.5);
            }
        }
    } else {
        // Traditional open horizontal Japanese `kōran`: short square spacer blocks (`tsuka`) between top & mid rails ONLY
        let mid_y = rail_ys.get(1).map(|r| r.0).unwrap_or((bot_y + top_y) * 0.5);
        let gap_h = (top_y - mid_y).max(0.08);
        let bw = pw * 0.62;
        for bay in 0..(n_posts - 1) {
            let x0 = (bay as f32 / (n_posts - 1) as f32 - 0.5) * len;
            let x1 = ((bay + 1) as f32 / (n_posts - 1) as f32 - 0.5) * len;
            let bx = 0.5 * (x0 + x1);
            append_box_at(&mut wood, Vec3::new(bx, mid_y + gap_h * 0.5, 0.0), Vec3::new(bw, gap_h, bw * 0.78), 0.5);
        }
    }

    for m in [&mut wood, &mut accent, &mut base] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(42.0);
        }
    }
    (wood, accent, base)
}

#[derive(Clone, Debug)]
pub struct BracketSetParams {
    pub style: String,
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub tiers: u32,
    pub cap: bool,
}

impl Default for BracketSetParams {
    fn default() -> Self {
        Self {
            style: "dougong".into(),
            w: 0.62,
            h: 0.48,
            d: 0.62,
            tiers: 3,
            cap: true,
        }
    }
}

/// Builds a multi-tier architectural structural eave bracket / corbel complex grounded at `y=0`.
/// Returns `(wood, accent)` for timber structure and optional metallic end-caps.
pub fn build_bracket_set_parts(p: &BracketSetParams) -> (Mesh, Mesh) {
    let mut wood = Mesh::new();
    let mut accent = Mesh::new();

    let w = p.w.clamp(0.15, 4.0);
    let h = p.h.clamp(0.12, 3.0);
    let d = p.d.clamp(0.15, 4.0);
    let tiers = p.tiers.clamp(1, 4);
    let st = p.style.to_ascii_lowercase();

    if st == "corbel" || st == "cantilever" {
        let th = h / tiers as f32;
        for ti in 0..tiers {
            let f = (ti as f32 + 1.0) / tiers as f32;
            let cd = d * (0.42 + 0.58 * f);
            let cy = (ti as f32 + 0.5) * th;
            append_box_at(&mut wood, Vec3::new(0.0, cy, cd * 0.5 - d * 0.25), Vec3::new(w * (0.65 + 0.35 * f), th * 0.94, cd), 0.5);
            if p.cap && ti + 1 == tiers {
                append_gold_cap(&mut accent, Vec3::new(0.0, cy, cd - d * 0.25 + 0.01), Vec3::new(0.0, 0.0, 1.0), w * 0.85, th * 0.78);
            }
        }
    } else {
        // Multi-tier corbelled East Asian `dougong`/`tokyo` bracket complex:
        // Base capital block (`daito`) + crossed stepped arms (`hijiki`) + bearing cubes (`makito`)
        let base_h = h * 0.24;
        append_box_at(&mut wood, Vec3::new(0.0, base_h * 0.45, 0.0), Vec3::new(w * 0.44, base_h * 0.90, d * 0.44), 0.5);
        append_box_at(&mut wood, Vec3::new(0.0, base_h * 0.85, 0.0), Vec3::new(w * 0.50, base_h * 0.35, d * 0.50), 0.5);

        let remain_h = (h - base_h).max(0.08);
        let tier_h = remain_h / tiers as f32;
        for ti in 0..tiers {
            let f = (ti as f32 + 1.0) / tiers as f32;
            let y_arm = base_h + ti as f32 * tier_h + tier_h * 0.30;
            let y_blk = base_h + ti as f32 * tier_h + tier_h * 0.78;
            let arm_w = w * (0.68 + 0.52 * f);
            let arm_d = d * (0.68 + 0.56 * f);
            let arm_t = (w.min(d) * 0.17).clamp(0.04, 0.16);
            let ah = tier_h * 0.44;
            let bh = tier_h * 0.36;

            // Crossed stepped cantilever arms (`hijiki`) with real air shadow cavities between tiers
            append_box_at(&mut wood, Vec3::new(0.0, y_arm, 0.0), Vec3::new(arm_w, ah, arm_t), 0.5);
            append_box_at(&mut wood, Vec3::new(0.0, y_arm, 0.0), Vec3::new(arm_t, ah, arm_d), 0.5);

            // End & center stepped bearing blocks (`makito`)
            let blk = arm_t * 1.42;
            append_box_at(&mut wood, Vec3::new(0.0, y_blk, 0.0), Vec3::new(blk, bh, blk), 0.5);
            for &s in &[-1.0f32, 1.0f32] {
                append_box_at(&mut wood, Vec3::new(s * (arm_w * 0.45), y_blk, 0.0), Vec3::new(blk, bh, blk), 0.5);
                append_box_at(&mut wood, Vec3::new(0.0, y_blk, s * (arm_d * 0.45)), Vec3::new(blk, bh, blk), 0.5);
            }
            if p.cap && ti + 1 == tiers {
                for &s in &[-1.0f32, 1.0f32] {
                    append_gold_cap(&mut accent, Vec3::new(0.0, y_arm, s * (arm_d * 0.5 + 0.008)), Vec3::new(0.0, 0.0, s), arm_t * 0.88, ah * 0.82);
                    append_gold_cap(&mut accent, Vec3::new(s * (arm_w * 0.5 + 0.008), y_arm, 0.0), Vec3::new(s, 0.0, 0.0), arm_t * 0.88, ah * 0.82);
                }
            }
        }
    }

    for m in [&mut wood, &mut accent] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(42.0);
        }
    }
    (wood, accent)
}

#[derive(Clone, Debug)]
pub struct LatticePanelParams {
    pub w: f32,
    pub h: f32,
    pub depth: f32,
    pub panels: u32,
    pub cols: u32,
    pub rows: u32,
    pub frame: f32,
    pub base_h: f32,
    pub style: String,
}

impl Default for LatticePanelParams {
    fn default() -> Self {
        Self {
            w: 1.8,
            h: 1.7,
            depth: 0.10,
            panels: 2,
            cols: 8,
            rows: 8,
            frame: 0.075,
            base_h: 0.0,
            style: "shoji".into(),
        }
    }
}

/// Builds a true 3D framed architectural lattice window/screen/door grounded at `y=0`, facing `+Z`.
/// Returns `(frame, fill, accent)` so wooden mullions, recessed shoji/wood fill, and brass hardware shade cleanly.
pub fn build_lattice_panel_parts(p: &LatticePanelParams) -> (Mesh, Mesh, Mesh) {
    let mut frame = Mesh::new();
    let mut fill = Mesh::new();
    let mut accent = Mesh::new();

    let w = p.w.clamp(0.3, 16.0);
    let h = p.h.clamp(0.3, 12.0);
    let d = p.depth.clamp(0.03, 0.6);
    let fw = p.frame.clamp(0.025, w * 0.18);
    let panels = p.panels.clamp(1, 6);
    let cols = p.cols.clamp(1, 28);
    let rows = p.rows.clamp(1, 28);
    let is_door = p.style.eq_ignore_ascii_case("door");
    let base_frac = if is_door && p.base_h <= 0.001 { 0.46 } else { p.base_h.clamp(0.0, 0.85) };

    // Outer perimeter frame
    append_box_at(&mut frame, Vec3::new(0.0, fw * 0.5, 0.0), Vec3::new(w, fw, d), 0.5);
    append_box_at(&mut frame, Vec3::new(0.0, h - fw * 0.5, 0.0), Vec3::new(w, fw, d), 0.5);
    append_box_at(&mut frame, Vec3::new(-w * 0.5 + fw * 0.5, h * 0.5, 0.0), Vec3::new(fw, h, d), 0.5);
    append_box_at(&mut frame, Vec3::new(w * 0.5 - fw * 0.5, h * 0.5, 0.0), Vec3::new(fw, h, d), 0.5);

    // Recessed full-size backing fill pane
    let inner_w = (w - fw * 2.0).max(0.08);
    let inner_h = (h - fw * 2.0).max(0.08);
    append_box_at(
        &mut fill,
        Vec3::new(0.0, h * 0.5, -d * 0.16),
        Vec3::new(inner_w + 0.01, inner_h + 0.01, (d * 0.30).max(0.015)),
        0.5,
    );

    // Vertical panel stiles separating bays/door leaves
    let bay_w = inner_w / panels as f32;
    let stile_w = (fw * 0.85).clamp(0.025, bay_w * 0.25);
    for pi in 1..panels {
        let sx = -inner_w * 0.5 + pi as f32 * bay_w;
        append_box_at(&mut frame, Vec3::new(sx, h * 0.5, d * 0.06), Vec3::new(stile_w, inner_h, d * 0.90), 0.5);
    }

    // Horizontal mid lock-rail if lower planked kickboard exists
    let kick_h = inner_h * base_frac;
    let grid_y0 = fw + kick_h;
    let grid_h = (h - fw - grid_y0).max(0.05);
    if kick_h > 0.04 {
        append_box_at(&mut frame, Vec3::new(0.0, grid_y0, d * 0.08), Vec3::new(inner_w, fw * 0.85, d * 0.86), 0.5);
    }

    // Per-panel fine 3D lattice grid bars + optional lower plank ribs & brass door hardware
    let bar_t = (bay_w / (cols as f32 * 4.8)).clamp(0.012, 0.036);
    let bar_d = (d * 0.48).clamp(0.018, 0.06);
    let bar_z = d * 0.14;
    for pi in 0..panels {
        let x0 = -inner_w * 0.5 + pi as f32 * bay_w + stile_w * 0.5;
        let pw = (bay_w - stile_w).max(0.04);
        let cx = x0 + pw * 0.5;

        // Vertical & horizontal lattice bars above kickboard
        for c in 1..cols {
            let bx = x0 + (c as f32 / cols as f32) * pw;
            append_box_at(&mut frame, Vec3::new(bx, grid_y0 + grid_h * 0.5, bar_z), Vec3::new(bar_t, grid_h, bar_d), 0.5);
        }
        for r in 1..rows {
            let by = grid_y0 + (r as f32 / rows as f32) * grid_h;
            append_box_at(&mut frame, Vec3::new(cx, by, bar_z), Vec3::new(pw, bar_t, bar_d), 0.5);
        }

        // Solid recessed paneled sanctuary door sections + horizontal rails + bronze knockers
        if kick_h > 0.04 {
            let slats = (pw / 0.13).round().clamp(2.0, 8.0) as u32;
            let slat_w = pw / slats as f32;
            for si in 0..slats {
                let sx = x0 + (si as f32 + 0.5) * slat_w;
                append_box_at(
                    &mut frame,
                    Vec3::new(sx, fw + kick_h * 0.5, d * 0.01),
                    Vec3::new(slat_w * 0.84, kick_h - 0.03, d * 0.42),
                    0.5,
                );
            }
            if is_door {
                // Raised leaf stiles & horizontal cross-rails framing recessed lower & middle panels
                let rail_h = (fw * 0.72).clamp(0.035, 0.08);
                let stile_in = (fw * 0.62).clamp(0.03, 0.07);
                for &sx in &[x0 + stile_in * 0.5, x0 + pw - stile_in * 0.5] {
                    append_box_at(&mut frame, Vec3::new(sx, h * 0.5, d * 0.18), Vec3::new(stile_in, inner_h, d * 0.52), 0.5);
                }
                for &ry in &[fw + kick_h * 0.08, fw + kick_h * 0.48, grid_y0] {
                    append_box_at(&mut frame, Vec3::new(cx, ry, d * 0.22), Vec3::new(pw, rail_h, d * 0.54), 0.5);
                }
                // Classic dark-bronze door hinge plates & central ring-pull knocker boss
                let knocker_y = fw + kick_h * 0.68;
                append_gold_cap(&mut accent, Vec3::new(cx, knocker_y, d * 0.46), Vec3::new(0.0, 0.0, 1.0), 0.062, 0.062);
                for &hy in &[fw + 0.16, h - fw - 0.16] {
                    append_gold_cap(&mut accent, Vec3::new(x0 + stile_in * 0.55, hy, d * 0.46), Vec3::new(0.0, 0.0, 1.0), 0.048, 0.036);
                }
            }
        }
    }

    for m in [&mut frame, &mut fill, &mut accent] {
        if !m.positions.is_empty() {
            m.compute_autosmooth_normals(42.0);
        }
    }
    (frame, fill, accent)
}
