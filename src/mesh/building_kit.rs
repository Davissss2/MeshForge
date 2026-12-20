//! Layer-1 Universal Parametric Modular Architecture Kit (`building_kit`):
//! - `build_pitched_roof_kit`: gable / hip roof with eaves overhang, protruding rafters/purlin beams & ridge cap.
//! - `build_framed_window_kit`: recessed window casing, mullions, corbeled sill, optional arch/shutters & warm glass.
//! - `build_awning_canopy_kit`: sloped/curved scalloped canopy (optional 2-tone stripes) + wall brackets / posts.
//! - `build_arched_bridge_kit`: smooth arched deck + stone/timber curbs + curved handrails & capped posts.
//! - `build_cobble_curb_kit`: segmented beveled curbstone blocks + paved sidewalk deck (straight or curved corner).
//! - `build_fence_segment_kit`: snap-ready modular fence (`picket|ranch|stone_wood|iron`) with capped posts & rails.
//! Every generator supports `bake_ao` (vertex AO) for crisp volume & depth with zero noisy textures.

use std::f32::consts::PI;

use crate::math::{Vec2, Vec3};
use super::arch_env::append_box_at;
use super::vcolor::bake_vertex_ao;
use super::{ensure_outward_winding, Mesh};

#[inline]
fn lcg(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*rng >> 40) as u32) as f32 / 16_777_216.0
}

fn push_quad_uv(m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3, u0: f32, v0: f32, u1: f32, v1: f32) {
    let n = (b - a).cross(c - a).norm();
    let base = m.positions.len() as u32;
    m.push_vert(a, n, Vec2::new(u0, v0));
    m.push_vert(b, n, Vec2::new(u1, v0));
    m.push_vert(c, n, Vec2::new(u1, v1));
    m.push_vert(d, n, Vec2::new(u0, v1));
    m.push_tri(base, base + 1, base + 2);
    m.push_tri(base, base + 2, base + 3);
}

/// Appends a clean chamfered/beveled box centered at `c` with dimensions `sz` and top/side bevel `bev`.
fn append_beveled_block(m: &mut Mesh, c: Vec3, sz: Vec3, bev: f32, uv_s: f32) {
    let b = bev.clamp(0.0, sz.x.min(sz.y).min(sz.z) * 0.35);
    if b < 0.004 {
        append_box_at(m, c, sz, uv_s);
        return;
    }
    let hx = sz.x * 0.5;
    let hy = sz.y * 0.5;
    let hz = sz.z * 0.5;
    let ix = (hx - b).max(0.002);
    let iy = (hy - b).max(0.002);
    let iz = (hz - b).max(0.002);
    let levels: [(f32, f32, f32, f32); 4] = [
        (-hy, ix, iz, 0.0),
        (-iy, hx, hz, b * uv_s),
        (iy, hx, hz, (sz.y - b) * uv_s),
        (hy, ix, iz, sz.y * uv_s),
    ];
    for li in 0..3 {
        let (y0, rx0, rz0, v0) = levels[li];
        let (y1, rx1, rz1, v1) = levels[li + 1];
        let r0 = [
            c + Vec3::new(-rx0, y0, rz0),
            c + Vec3::new(rx0, y0, rz0),
            c + Vec3::new(rx0, y0, -rz0),
            c + Vec3::new(-rx0, y0, -rz0),
        ];
        let r1 = [
            c + Vec3::new(-rx1, y1, rz1),
            c + Vec3::new(rx1, y1, rz1),
            c + Vec3::new(rx1, y1, -rz1),
            c + Vec3::new(-rx1, y1, -rz1),
        ];
        for s in 0..4 {
            let ns = (s + 1) % 4;
            let side_len = (r0[ns] - r0[s]).len() * uv_s;
            push_quad_uv(m, r0[s], r0[ns], r1[ns], r1[s], 0.0, v0, side_len, v1);
        }
    }
    // Top & bottom caps
    push_quad_uv(
        m,
        c + Vec3::new(-ix, hy, iz),
        c + Vec3::new(ix, hy, iz),
        c + Vec3::new(ix, hy, -iz),
        c + Vec3::new(-ix, hy, -iz),
        0.0, 0.0, ix * 2.0 * uv_s, iz * 2.0 * uv_s,
    );
    push_quad_uv(
        m,
        c + Vec3::new(-ix, -hy, -iz),
        c + Vec3::new(ix, -hy, -iz),
        c + Vec3::new(ix, -hy, iz),
        c + Vec3::new(-ix, -hy, iz),
        0.0, 0.0, ix * 2.0 * uv_s, iz * 2.0 * uv_s,
    );
}

/// Appends an oriented prism beam from `p0` to `p1` with rectangular cross-section `bw x bh`.
fn append_beam(m: &mut Mesh, p0: Vec3, p1: Vec3, bw: f32, bh: f32, uv_s: f32) {
    let d = p1 - p0;
    let len = d.len();
    if len < 1e-4 {
        return;
    }
    let dir = d / len;
    let up_ref = if dir.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let right = dir.cross(up_ref).norm() * (bw * 0.5);
    let up = right.cross(dir).norm() * (bh * 0.5);
    let c0 = [p0 - right - up, p0 + right - up, p0 + right + up, p0 - right + up];
    let c1 = [p1 - right - up, p1 + right - up, p1 + right + up, p1 - right + up];
    let lu = len * uv_s;
    for s in 0..4 {
        let ns = (s + 1) % 4;
        push_quad_uv(m, c0[s], c1[s], c1[ns], c0[ns], 0.0, 0.0, lu, bw.max(bh) * uv_s);
    }
    push_quad_uv(m, c0[3], c0[2], c0[1], c0[0], 0.0, 0.0, bw * uv_s, bh * uv_s);
    push_quad_uv(m, c1[0], c1[1], c1[2], c1[3], 0.0, 0.0, bw * uv_s, bh * uv_s);
}

fn finalize_kit_mesh(m: &mut Mesh, bake_ao: bool, ao_strength: f32) {
    if m.positions.is_empty() {
        return;
    }
    ensure_outward_winding(m);
    m.compute_autosmooth_normals(38.0);
    if bake_ao && ao_strength > 0.01 {
        bake_vertex_ao(m, ao_strength);
    }
}

// ============================================================================
// 1. PITCHED ROOF (`pitched_roof`) — 2-slope (gable) or 4-slope (hip) + eaves & protruding beams
// ============================================================================
#[derive(Clone, Debug)]
pub struct PitchedRoofKitParams {
    pub w: f32,
    pub d: f32,
    pub h: f32,
    pub style: String, // "gable" | "hip"
    pub eaves: f32,
    pub beams: u32,
    pub beam_ext: f32,
    pub thick: f32,
    pub ridge_h: f32,
    pub bake_ao: bool,
    pub ao_strength: f32,
}

impl Default for PitchedRoofKitParams {
    fn default() -> Self {
        Self {
            w: 5.2,
            d: 4.2,
            h: 2.1,
            style: "gable".into(),
            eaves: 0.52,
            beams: 5,
            beam_ext: 0.34,
            thick: 0.18,
            ridge_h: 0.22,
            bake_ao: true,
            ao_strength: 0.65,
        }
    }
}

/// Returns `(roof_mesh, trim_beams_mesh, gable_infill_mesh)` grounded cleanly at eaves base `y = 0`.
pub fn build_pitched_roof_kit(p: &PitchedRoofKitParams) -> (Mesh, Mesh, Mesh) {
    let w = p.w.clamp(1.0, 32.0);
    let d = p.d.clamp(1.0, 32.0);
    let h = p.h.clamp(0.4, 14.0);
    let eaves = p.eaves.clamp(0.05, 1.8);
    let thick = p.thick.clamp(0.06, 0.45);
    let is_hip = p.style.eq_ignore_ascii_case("hip") || p.style.eq_ignore_ascii_case("4") || p.style.eq_ignore_ascii_case("four");

    let hx = w * 0.5 + eaves;
    let hz = d * 0.5 + eaves;
    let ridge_hx = if is_hip { (w * 0.5 - d * 0.38).max(0.18) } else { hx };

    let mut roof = Mesh::new();
    let mut beams = Mesh::new();
    let mut gable = Mesh::new();

    // Subdivided pitched shell (top + soffit + thick fascia perimeter) for crisp AO & subtle cozy camber
    let nx = 14usize;
    let nz = 10usize;
    let eval_pt = |fx: f32, fz: f32, top: bool| -> Vec3 {
        let sx = (fx * 2.0 - 1.0) * hx;
        let sz = (fz * 2.0 - 1.0) * hz;
        let t_z = (sz.abs() / hz).clamp(0.0, 1.0);
        let t_x = if is_hip && sx.abs() > ridge_hx {
            ((sx.abs() - ridge_hx) / (hx - ridge_hx).max(0.1)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = t_z.max(t_x);
        // Gentle cozy storybook curve (very subtle 5% sag) + crisp shingle tier waves
        let y_slope = (1.0 - t) * h - 0.05 * h * t * (1.0 - t);
        let y = if top { y_slope + thick } else { y_slope };
        Vec3::new(sx, y, sz)
    };

    let build_skin = |m: &mut Mesh, top: bool| -> u32 {
        let base = m.positions.len() as u32;
        for iz in 0..=nz {
            let fz = iz as f32 / nz as f32;
            for ix in 0..=nx {
                let fx = ix as f32 / nx as f32;
                let pt = eval_pt(fx, fz, top);
                let n = if top { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, -1.0, 0.0) };
                m.push_vert(pt, n, Vec2::new(fx * (hx * 0.8), fz * (hz * 0.8)));
            }
        }
        let stride = (nx + 1) as u32;
        for iz in 0..nz as u32 {
            for ix in 0..nx as u32 {
                let a = base + iz * stride + ix;
                let b = a + 1;
                let c = a + stride;
                let d_i = c + 1;
                if top {
                    m.push_tri(a, c, b);
                    m.push_tri(b, c, d_i);
                } else {
                    m.push_tri(a, b, c);
                    m.push_tri(b, d_i, c);
                }
            }
        }
        base
    };
    let top_b = build_skin(&mut roof, true);
    let bot_b = build_skin(&mut roof, false);
    let stride = (nx + 1) as u32;
    // Stitch perimeter fascia thickness
    for ix in 0..nx as u32 {
        let t0 = top_b + ix;
        let t1 = t0 + 1;
        let b0 = bot_b + ix;
        let b1 = b0 + 1;
        roof.push_tri(b0, t0, t1);
        roof.push_tri(b0, t1, b1);
        let tb0 = top_b + nz as u32 * stride + ix;
        let tb1 = tb0 + 1;
        let bb0 = bot_b + nz as u32 * stride + ix;
        let bb1 = bb0 + 1;
        roof.push_tri(bb0, tb1, tb0);
        roof.push_tri(bb0, bb1, tb1);
    }
    for iz in 0..nz as u32 {
        let t0 = top_b + iz * stride;
        let t1 = t0 + stride;
        let b0 = bot_b + iz * stride;
        let b1 = b0 + stride;
        roof.push_tri(b0, t1, t0);
        roof.push_tri(b0, b1, t1);
        let tr0 = top_b + iz * stride + nx as u32;
        let tr1 = tr0 + stride;
        let br0 = bot_b + iz * stride + nx as u32;
        let br1 = br0 + stride;
        roof.push_tri(br0, tr0, tr1);
        roof.push_tri(br0, tr1, br1);
    }

    // Beveled ridge cap beam along apex
    let r_len = ridge_hx * 2.0 + if is_hip { 0.14 } else { 0.24 };
    append_beveled_block(
        &mut beams,
        Vec3::new(0.0, h + thick + p.ridge_h * 0.38, 0.0),
        Vec3::new(r_len, p.ridge_h.clamp(0.10, 0.45), (thick * 1.45).clamp(0.16, 0.42)),
        0.04,
        0.5,
    );

    // Protruding rafters underneath the eaves + gable purlins/bargeboards
    let n_beams = p.beams.clamp(2, 16) as usize;
    let bw = (thick * 0.72).clamp(0.09, 0.22);
    let bh = (thick * 0.92).clamp(0.11, 0.26);
    let ext = p.beam_ext.clamp(0.0, 0.85);
    for bi in 0..n_beams {
        let frac = if n_beams == 1 { 0.5 } else { bi as f32 / (n_beams - 1) as f32 };
        let x = (frac * 2.0 - 1.0) * (w * 0.48);
        let z_in = d * 0.45;
        let z_out = hz + ext * 0.35;
        let t_in = (z_in / hz).clamp(0.0, 1.0);
        let y_in = (1.0 - t_in) * h - bh * 0.45;
        let y_out = -bh * 0.45 - (z_out - hz) * (h / hz) * 0.75;
        append_beam(&mut beams, Vec3::new(x, y_in, z_in), Vec3::new(x, y_out, z_out), bw, bh, 0.5);
        append_beam(&mut beams, Vec3::new(x, y_in, -z_in), Vec3::new(x, y_out, -z_out), bw, bh, 0.5);
    }

    if !is_hip {
        // Protruding horizontal ridge & mid-slope purlin beams through both gable ends
        let purlin_x = hx + ext;
        append_beam(
            &mut beams,
            Vec3::new(-purlin_x, h - bh * 0.35, 0.0),
            Vec3::new(purlin_x, h - bh * 0.35, 0.0),
            bw * 1.15,
            bh * 1.15,
            0.5,
        );
        for sz_sign in [-1.0f32, 1.0] {
            let pz = sz_sign * hz * 0.48;
            let py = h * 0.50 - bh * 0.4;
            append_beam(
                &mut beams,
                Vec3::new(-purlin_x * 0.96, py, pz),
                Vec3::new(purlin_x * 0.96, py, pz),
                bw,
                bh,
                0.5,
            );
        }
        // Decorative sloped bargeboards on both gable ends + solid triangular gable infill walls
        for sx_sign in [-1.0f32, 1.0] {
            let bx = sx_sign * (hx - bw * 0.35);
            append_beam(&mut beams, Vec3::new(bx, h + thick * 0.4, 0.0), Vec3::new(bx, thick * 0.2, hz + 0.05), bw * 0.85, thick * 1.25, 0.5);
            append_beam(&mut beams, Vec3::new(bx, h + thick * 0.4, 0.0), Vec3::new(bx, thick * 0.2, -hz - 0.05), bw * 0.85, thick * 1.25, 0.5);

            // Solid triangular gable wall seated cleanly inside walls (x = +- w/2)
            let wx = sx_sign * (w * 0.5);
            let wall_t = 0.14;
            let w_in = wx - sx_sign * wall_t;
            let gh = h * (1.0 - (d * 0.5 / hz).min(0.95));
            let base_y = gh.max(0.0);
            let p_l = Vec3::new(wx, base_y, -d * 0.5);
            let p_r = Vec3::new(wx, base_y, d * 0.5);
            let p_t = Vec3::new(wx, h, 0.0);
            let i_l = Vec3::new(w_in, base_y, -d * 0.5);
            let i_r = Vec3::new(w_in, base_y, d * 0.5);
            let i_t = Vec3::new(w_in, h, 0.0);
            let n_out = Vec3::new(sx_sign, 0.0, 0.0);
            let b0 = gable.positions.len() as u32;
            gable.push_vert(p_l, n_out, Vec2::new(0.0, 0.0));
            gable.push_vert(p_r, n_out, Vec2::new(d * 0.5, 0.0));
            gable.push_vert(p_t, n_out, Vec2::new(d * 0.25, h * 0.5));
            if sx_sign > 0.0 {
                gable.push_tri(b0, b0 + 2, b0 + 1);
            } else {
                gable.push_tri(b0, b0 + 1, b0 + 2);
            }
            let b1 = gable.positions.len() as u32;
            gable.push_vert(i_l, -n_out, Vec2::new(0.0, 0.0));
            gable.push_vert(i_r, -n_out, Vec2::new(d * 0.5, 0.0));
            gable.push_vert(i_t, -n_out, Vec2::new(d * 0.25, h * 0.5));
            if sx_sign > 0.0 {
                gable.push_tri(b1, b1 + 1, b1 + 2);
            } else {
                gable.push_tri(b1, b1 + 2, b1 + 1);
            }
        }
    }

    finalize_kit_mesh(&mut roof, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut beams, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut gable, p.bake_ao, p.ao_strength);
    (roof, beams, gable)
}

// ============================================================================
// 2. FRAMED WINDOW (`framed_window`) — casing, mullions, corbeled sill, shutters & warm glass
// ============================================================================
#[derive(Clone, Debug)]
pub struct FramedWindowKitParams {
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub panes_x: u32,
    pub panes_y: u32,
    pub sill: f32,
    pub arch: bool,
    pub shutters: bool,
    pub bake_ao: bool,
    pub ao_strength: f32,
}

impl Default for FramedWindowKitParams {
    fn default() -> Self {
        Self {
            w: 1.25,
            h: 1.50,
            d: 0.24,
            panes_x: 2,
            panes_y: 2,
            sill: 0.18,
            arch: false,
            shutters: false,
            bake_ao: true,
            ao_strength: 0.68,
        }
    }
}

/// Returns `(frame_mesh, sill_mesh, glass_mesh, optional_shutters_mesh)` centered at `x=0, z=0`, bottom at `y=0`.
pub fn build_framed_window_kit(p: &FramedWindowKitParams) -> (Mesh, Mesh, Mesh, Option<Mesh>) {
    let w = p.w.clamp(0.45, 6.0);
    let h = p.h.clamp(0.50, 6.0);
    let d = p.d.clamp(0.10, 0.80);
    let fw = (w.min(h) * 0.095).clamp(0.06, 0.18);
    let sill_d = p.sill.clamp(0.06, 0.55);
    let sill_h = (fw * 0.92).clamp(0.06, 0.16);

    let mut frame = Mesh::new();
    let mut sill = Mesh::new();
    let mut glass = Mesh::new();

    // Side jambs + top header + cornice cap + bottom frame bar
    let yc = h * 0.5 + sill_h;
    append_beveled_block(&mut frame, Vec3::new(-w * 0.5 + fw * 0.5, yc, 0.0), Vec3::new(fw, h, d), 0.015, 0.8);
    append_beveled_block(&mut frame, Vec3::new(w * 0.5 - fw * 0.5, yc, 0.0), Vec3::new(fw, h, d), 0.015, 0.8);
    append_beveled_block(&mut frame, Vec3::new(0.0, sill_h + fw * 0.45, 0.0), Vec3::new(w, fw * 0.9, d), 0.015, 0.8);
    append_beveled_block(&mut frame, Vec3::new(0.0, sill_h + h - fw * 0.5, 0.0), Vec3::new(w + fw * 0.6, fw * 1.1, d * 1.15), 0.018, 0.8);
    // Decorative top header cornice molding
    append_beveled_block(
        &mut frame,
        Vec3::new(0.0, sill_h + h + fw * 0.35, d * 0.12),
        Vec3::new(w + fw * 1.35, fw * 0.72, d * 1.35),
        0.02,
        0.8,
    );

    if p.arch {
        let segs = 10usize;
        let rx = (w - fw) * 0.5;
        let ry = (w * 0.24).min(h * 0.28);
        let ay = sill_h + h - fw * 0.4;
        for s in 0..segs {
            let a0 = (s as f32 / segs as f32) * PI;
            let a1 = ((s + 1) as f32 / segs as f32) * PI;
            let p0 = Vec3::new(a0.cos() * rx, ay + a0.sin() * ry, d * 0.16);
            let p1 = Vec3::new(a1.cos() * rx, ay + a1.sin() * ry, d * 0.16);
            append_beam(&mut frame, p0, p1, fw * 0.75, fw * 0.85, 0.8);
        }
    }

    // Recessed interior mullions dividing panes_x x panes_y
    let inner_w = (w - fw * 2.0).max(0.15);
    let inner_h = (h - fw * 2.0).max(0.15);
    let mw = (fw * 0.46).clamp(0.028, 0.075);
    let px = p.panes_x.clamp(1, 6);
    let py = p.panes_y.clamp(1, 6);
    for ix in 1..px {
        let fx = ix as f32 / px as f32 - 0.5;
        append_beveled_block(&mut frame, Vec3::new(fx * inner_w, yc, d * 0.08), Vec3::new(mw, inner_h, d * 0.42), 0.008, 1.0);
    }
    for iy in 1..py {
        let fy = iy as f32 / py as f32 - 0.5;
        append_beveled_block(&mut frame, Vec3::new(0.0, yc + fy * inner_h, d * 0.08), Vec3::new(inner_w, mw, d * 0.42), 0.008, 1.0);
    }

    // Beveled protruding window sill + pair of cozy corbel brackets underneath
    append_beveled_block(
        &mut sill,
        Vec3::new(0.0, sill_h * 0.55, sill_d * 0.35),
        Vec3::new(w + fw * 1.45, sill_h, d + sill_d),
        0.022,
        0.8,
    );
    for side in [-1.0f32, 1.0] {
        append_beveled_block(
            &mut sill,
            Vec3::new(side * (w * 0.38), sill_h * 0.02, sill_d * 0.40),
            Vec3::new(fw * 0.95, sill_h * 0.95, sill_d * 0.85),
            0.016,
            0.8,
        );
    }

    // Recessed warm glass pane
    append_box_at(&mut glass, Vec3::new(0.0, yc, -d * 0.08), Vec3::new(inner_w + 0.02, inner_h + 0.02, 0.04), 1.0);

    // Optional louvered/paneled side shutters
    let shutters = if p.shutters {
        let mut sm = Mesh::new();
        let sh_w = (w * 0.42).clamp(0.24, 0.95);
        let sh_t = (d * 0.28).clamp(0.04, 0.10);
        for side in [-1.0f32, 1.0] {
            let sx = side * (w * 0.5 + sh_w * 0.5 + 0.03);
            append_beveled_block(&mut sm, Vec3::new(sx, yc, d * 0.38), Vec3::new(sh_w, h * 0.94, sh_t), 0.014, 0.8);
            // Cross battens for stylized cottage craft
            for by in [-0.30f32, 0.30] {
                append_beveled_block(
                    &mut sm,
                    Vec3::new(sx, yc + by * h, d * 0.38 + sh_t * 0.45),
                    Vec3::new(sh_w * 0.88, fw * 0.55, sh_t * 0.5),
                    0.008,
                    0.8,
                );
            }
        }
        finalize_kit_mesh(&mut sm, p.bake_ao, p.ao_strength);
        Some(sm)
    } else {
        None
    };

    finalize_kit_mesh(&mut frame, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut sill, p.bake_ao, p.ao_strength);
    ensure_outward_winding(&mut glass);
    (frame, sill, glass, shutters)
}

// ============================================================================
// 3. AWNING CANOPY (`awning_canopy`) — curved/sloped scalloped shop awning + brackets/posts
// ============================================================================
#[derive(Clone, Debug)]
pub struct AwningCanopyKitParams {
    pub w: f32,
    pub d: f32,
    pub h: f32,
    pub scallops: u32,
    pub stripes: bool,
    pub posts: bool,
    pub post_h: f32,
    pub bake_ao: bool,
    pub ao_strength: f32,
}

impl Default for AwningCanopyKitParams {
    fn default() -> Self {
        Self {
            w: 2.8,
            d: 1.35,
            h: 0.78,
            scallops: 7,
            stripes: true,
            posts: false,
            post_h: 2.2,
            bake_ao: true,
            ao_strength: 0.58,
        }
    }
}

/// Returns `(canopy_primary_mesh, canopy_stripe_alt_mesh, frame_brackets_mesh)`.
/// Back wall mounts at `z = 0`, projects forward to `+z = d`, valance sits around `y = 0..h`.
pub fn build_awning_canopy_kit(p: &AwningCanopyKitParams) -> (Mesh, Mesh, Mesh) {
    let w = p.w.clamp(0.8, 16.0);
    let d = p.d.clamp(0.4, 5.0);
    let h = p.h.clamp(0.25, 3.0);
    let n_sc = p.scallops.clamp(3, 18) as usize;
    let valance_h = (h * 0.28).clamp(0.14, 0.38);
    let thick = 0.045f32;

    let mut c1 = Mesh::new();
    let mut c2 = Mesh::new();
    let mut frame = Mesh::new();

    let slope_segs = 6usize;
    let stripe_w = w / n_sc as f32;

    for si in 0..n_sc {
        let target = if p.stripes && si % 2 == 1 { &mut c2 } else { &mut c1 };
        let x0 = -w * 0.5 + si as f32 * stripe_w;
        let x1 = x0 + stripe_w;
        let xmid = (x0 + x1) * 0.5;

        // Gently convex curved canopy slope (3 sub-columns per stripe for smooth scalloped valance!)
        for k in 0..slope_segs {
            let f0 = k as f32 / slope_segs as f32;
            let f1 = (k + 1) as f32 / slope_segs as f32;
            let z0 = f0 * d;
            let z1 = f1 * d;
            let y0 = h * (1.0 - f0) + 0.08 * h * (f0 * PI).sin();
            let y1 = h * (1.0 - f1) + 0.08 * h * (f1 * PI).sin();
            // Subtle soft pillow crown per stripe
            let puff = 0.018;
            // Top skin
            push_quad_uv(target, Vec3::new(x0, y0, z0), Vec3::new(xmid, y0 + puff, z0), Vec3::new(xmid, y1 + puff, z1), Vec3::new(x0, y1, z1), 0.0, f0, 0.5, f1);
            push_quad_uv(target, Vec3::new(xmid, y0 + puff, z0), Vec3::new(x1, y0, z0), Vec3::new(x1, y1, z1), Vec3::new(xmid, y1 + puff, z1), 0.5, f0, 1.0, f1);
            // Underside skin
            push_quad_uv(target, Vec3::new(xmid, y0 - thick, z0), Vec3::new(x0, y0 - thick, z0), Vec3::new(x0, y1 - thick, z1), Vec3::new(xmid, y1 - thick, z1), 0.0, f0, 0.5, f1);
            push_quad_uv(target, Vec3::new(x1, y0 - thick, z0), Vec3::new(xmid, y0 - thick, z0), Vec3::new(xmid, y1 - thick, z1), Vec3::new(x1, y1 - thick, z1), 0.5, f0, 1.0, f1);
        }

        // Front rounded scallop valance flap hanging from (z = d, y = 0)
        let sub_v = 4usize;
        for vi in 0..sub_v {
            let u0 = vi as f32 / sub_v as f32;
            let u1 = (vi + 1) as f32 / sub_v as f32;
            let lx0 = x0 + u0 * stripe_w;
            let lx1 = x0 + u1 * stripe_w;
            let drop0 = valance_h * (0.42 + 0.58 * (u0 * PI).sin());
            let drop1 = valance_h * (0.42 + 0.58 * (u1 * PI).sin());
            push_quad_uv(
                target,
                Vec3::new(lx0, 0.0, d),
                Vec3::new(lx1, 0.0, d),
                Vec3::new(lx1, -drop1, d),
                Vec3::new(lx0, -drop0, d),
                u0, 0.0, u1, 0.4,
            );
            push_quad_uv(
                target,
                Vec3::new(lx1, 0.0, d - thick * 0.7),
                Vec3::new(lx0, 0.0, d - thick * 0.7),
                Vec3::new(lx0, -drop0, d - thick * 0.7),
                Vec3::new(lx1, -drop1, d - thick * 0.7),
                u0, 0.0, u1, 0.4,
            );
        }
    }

    // Wall-mount ledger bar, front roller bar, and angled side support brackets
    append_beveled_block(&mut frame, Vec3::new(0.0, h - 0.02, 0.04), Vec3::new(w + 0.14, 0.12, 0.10), 0.018, 0.6);
    append_beam(&mut frame, Vec3::new(-w * 0.5, -0.04, d - 0.05), Vec3::new(w * 0.5, -0.04, d - 0.05), 0.06, 0.06, 0.6);
    for side in [-1.0f32, 1.0] {
        let sx = side * (w * 0.5 - 0.06);
        append_beam(&mut frame, Vec3::new(sx, h - 0.05, 0.05), Vec3::new(sx, -0.04, d - 0.05), 0.065, 0.065, 0.6);
        append_beam(&mut frame, Vec3::new(sx, -0.24, 0.05), Vec3::new(sx, -0.04, d - 0.06), 0.055, 0.055, 0.6);
        if p.posts {
            let ph = p.post_h.clamp(1.0, 5.0);
            append_beveled_block(
                &mut frame,
                Vec3::new(sx, -ph * 0.5, d - 0.06),
                Vec3::new(0.12, ph, 0.12),
                0.02,
                0.6,
            );
        }
    }

    finalize_kit_mesh(&mut c1, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut c2, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut frame, p.bake_ao, p.ao_strength);
    (c1, c2, frame)
}

// ============================================================================
// 4. ARCHED BRIDGE (`arched_bridge`) — curved deck + curbs + handrails & capped posts
// ============================================================================
#[derive(Clone, Debug)]
pub struct ArchedBridgeKitParams {
    pub span: f32,
    pub w: f32,
    pub arch: f32,
    pub rails: bool,
    pub posts: u32,
    pub bake_ao: bool,
    pub ao_strength: f32,
}

impl Default for ArchedBridgeKitParams {
    fn default() -> Self {
        Self {
            span: 7.5,
            w: 2.8,
            arch: 1.25,
            rails: true,
            posts: 6,
            bake_ao: true,
            ao_strength: 0.66,
        }
    }
}

/// Returns `(deck_mesh, trim_curb_mesh, rails_mesh)` grounded cleanly at `y = 0` at both ends.
pub fn build_arched_bridge_kit(p: &ArchedBridgeKitParams) -> (Mesh, Mesh, Mesh) {
    let span = p.span.clamp(2.5, 40.0);
    let w = p.w.clamp(1.0, 12.0);
    let arch = p.arch.clamp(0.15, 6.0);
    let segs = 18usize;
    let deck_t = 0.24f32;
    let curb_w = 0.18f32;
    let curb_h = 0.16f32;

    let mut deck = Mesh::new();
    let mut trim = Mesh::new();
    let mut rails = Mesh::new();

    let eval_y = |u: f32| -> f32 { (u * PI).sin() * arch };

    // Smooth arched walkable deck + solid arch soffit & side arch stringers
    for i in 0..segs {
        let u0 = i as f32 / segs as f32;
        let u1 = (i + 1) as f32 / segs as f32;
        let x0 = (u0 - 0.5) * span;
        let x1 = (u1 - 0.5) * span;
        let y0 = eval_y(u0);
        let y1 = eval_y(u1);
        let hw = w * 0.5;
        let thickness0 = deck_t + (1.0 - (u0 * PI).sin()) * 0.14;
        let thickness1 = deck_t + (1.0 - (u1 * PI).sin()) * 0.14;

        // Top deck plank/cobble face
        push_quad_uv(&mut deck, Vec3::new(x0, y0, hw), Vec3::new(x1, y1, hw), Vec3::new(x1, y1, -hw), Vec3::new(x0, y0, -hw), u0 * span * 0.5, 0.0, u1 * span * 0.5, w * 0.5);
        // Bottom arch soffit
        push_quad_uv(&mut deck, Vec3::new(x0, y0 - thickness0, -hw), Vec3::new(x1, y1 - thickness1, -hw), Vec3::new(x1, y1 - thickness1, hw), Vec3::new(x0, y0 - thickness0, hw), u0 * span * 0.5, 0.0, u1 * span * 0.5, w * 0.5);
        // Side arch fascia walls
        push_quad_uv(&mut trim, Vec3::new(x0, y0 - thickness0, hw), Vec3::new(x1, y1 - thickness1, hw), Vec3::new(x1, y1 + curb_h, hw), Vec3::new(x0, y0 + curb_h, hw), u0 * span * 0.5, 0.0, u1 * span * 0.5, 0.4);
        push_quad_uv(&mut trim, Vec3::new(x1, y1 - thickness1, -hw), Vec3::new(x0, y0 - thickness0, -hw), Vec3::new(x0, y0 + curb_h, -hw), Vec3::new(x1, y1 + curb_h, -hw), u0 * span * 0.5, 0.0, u1 * span * 0.5, 0.4);

        // Raised side curbs
        for side in [-1.0f32, 1.0] {
            let z_out = side * hw;
            let z_in = side * (hw - curb_w);
            let (za, zb) = if side > 0.0 { (z_out, z_in) } else { (z_in, z_out) };
            push_quad_uv(&mut trim, Vec3::new(x0, y0 + curb_h, za), Vec3::new(x1, y1 + curb_h, za), Vec3::new(x1, y1 + curb_h, zb), Vec3::new(x0, y0 + curb_h, zb), u0 * 4.0, 0.0, u1 * 4.0, 0.25);
        }
    }
    // End abutment caps
    for &(sx, u) in &[(-span * 0.5, 0.0f32), (span * 0.5, 1.0f32)] {
        let y = eval_y(u);
        append_beveled_block(&mut trim, Vec3::new(sx, y - 0.14, 0.0), Vec3::new(0.28, 0.42, w + 0.14), 0.03, 0.5);
    }

    if p.rails {
        let n_posts = p.posts.clamp(3, 14) as usize;
        let rail_h = 0.96f32;
        for side in [-1.0f32, 1.0] {
            let rz = side * (w * 0.5 - curb_w * 0.5);
            for pi in 0..n_posts {
                let u = pi as f32 / (n_posts - 1) as f32;
                let px = (u - 0.5) * (span - 0.35);
                let py = eval_y(u) + curb_h * 0.6;
                let is_end = pi == 0 || pi + 1 == n_posts;
                let pw = if is_end { 0.19 } else { 0.13 };
                let ph = if is_end { rail_h + 0.14 } else { rail_h };
                append_beveled_block(&mut rails, Vec3::new(px, py + ph * 0.5, rz), Vec3::new(pw, ph, pw), 0.02, 0.8);
                // Stylized chamfered post cap finial
                append_beveled_block(&mut trim, Vec3::new(px, py + ph + 0.05, rz), Vec3::new(pw + 0.07, 0.10, pw + 0.07), 0.025, 0.8);
            }
            // Curved top & mid handrails
            for i in 0..segs {
                let u0 = i as f32 / segs as f32;
                let u1 = (i + 1) as f32 / segs as f32;
                let x0 = (u0 - 0.5) * (span - 0.35);
                let x1 = (u1 - 0.5) * (span - 0.35);
                let y0 = eval_y(u0) + curb_h * 0.6;
                let y1 = eval_y(u1) + curb_h * 0.6;
                append_beam(&mut rails, Vec3::new(x0, y0 + rail_h - 0.06, rz), Vec3::new(x1, y1 + rail_h - 0.06, rz), 0.11, 0.09, 0.6);
                append_beam(&mut rails, Vec3::new(x0, y0 + rail_h * 0.48, rz), Vec3::new(x1, y1 + rail_h * 0.48, rz), 0.075, 0.075, 0.6);
            }
        }
    }

    finalize_kit_mesh(&mut deck, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut trim, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut rails, p.bake_ao, p.ao_strength);
    (deck, trim, rails)
}

// ============================================================================
// 5. COBBLE CURB (`cobble_curb`) — beveled curbstone blocks + sidewalk paving deck
// ============================================================================
#[derive(Clone, Debug)]
pub struct CobbleCurbKitParams {
    pub len: f32,
    pub w: f32,
    pub h: f32,
    pub stones: u32,
    pub curb_w: f32,
    pub bevel: f32,
    pub seed: u64,
    pub bake_ao: bool,
    pub ao_strength: f32,
}

impl Default for CobbleCurbKitParams {
    fn default() -> Self {
        Self {
            len: 4.0,
            w: 1.6,
            h: 0.22,
            stones: 8,
            curb_w: 0.28,
            bevel: 0.038,
            seed: 42,
            bake_ao: true,
            ao_strength: 0.68,
        }
    }
}

/// Returns `(curb_stones_mesh, sidewalk_pavers_mesh)` grounded cleanly at `y = 0`, spanning `x = -len/2 .. +len/2`.
pub fn build_cobble_curb_kit(p: &CobbleCurbKitParams) -> (Mesh, Mesh) {
    let mut rng = p.seed.wrapping_mul(1664525) ^ 0xC0BB_1E00;
    let len = p.len.clamp(0.8, 24.0);
    let w = p.w.clamp(0.4, 8.0);
    let h = p.h.clamp(0.08, 0.80);
    let curb_w = p.curb_w.clamp(0.12, w * 0.6);
    let n_stones = p.stones.clamp(2, 32) as usize;
    let bev = p.bevel.clamp(0.01, 0.09);

    let mut curb = Mesh::new();
    let mut walk = Mesh::new();

    // Segmented beveled curbstones along the front edge (+z = w/2)
    let step = len / n_stones as f32;
    let gap = (step * 0.045).clamp(0.012, 0.035);
    let cz = w * 0.5 - curb_w * 0.5;
    for i in 0..n_stones {
        let cx = -len * 0.5 + (i as f32 + 0.5) * step;
        let dh = (lcg(&mut rng) - 0.5) * (h * 0.08);
        let sh = (h + dh).max(0.06);
        append_beveled_block(
            &mut curb,
            Vec3::new(cx, sh * 0.5, cz),
            Vec3::new(step - gap, sh, curb_w),
            bev,
            0.8,
        );
    }

    // Beveled paving slab rows behind the curb (2 rows across depth for rich stylized tile rhythm)
    let walk_d = (w - curb_w).max(0.20);
    let rows = if walk_d >= 1.1 { 2usize } else { 1usize };
    let row_d = walk_d / rows as f32;
    let cols = (n_stones / 2).max(2);
    let col_w = len / cols as f32;
    for ri in 0..rows {
        let rz = -w * 0.5 + (ri as f32 + 0.5) * row_d;
        let stagger = if ri % 2 == 1 { col_w * 0.25 } else { 0.0 };
        for ci in 0..cols {
            let rx = -len * 0.5 + (ci as f32 + 0.5) * col_w + stagger * 0.15;
            let dh = (lcg(&mut rng) - 0.5) * (h * 0.05);
            let sh = (h * 0.92 + dh).max(0.05);
            append_beveled_block(
                &mut walk,
                Vec3::new(rx.clamp(-len * 0.5 + col_w * 0.45, len * 0.5 - col_w * 0.45), sh * 0.5, rz),
                Vec3::new(col_w - gap * 1.1, sh, row_d - gap * 1.1),
                bev * 0.72,
                0.7,
            );
        }
    }

    finalize_kit_mesh(&mut curb, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut walk, p.bake_ao, p.ao_strength);
    (curb, walk)
}

// ============================================================================
// 6. FENCE SEGMENT (`fence_segment`) — snap-ready modular fence (`picket|ranch|stone_wood|iron`)
// ============================================================================
#[derive(Clone, Debug)]
pub struct FenceSegmentKitParams {
    pub len: f32,
    pub h: f32,
    pub posts: u32,
    pub pickets: u32,
    pub rails: u32,
    pub style: String, // "picket" | "ranch" | "stone_wood" | "iron"
    pub cap: bool,
    pub bake_ao: bool,
    pub ao_strength: f32,
}

impl Default for FenceSegmentKitParams {
    fn default() -> Self {
        Self {
            len: 3.2,
            h: 1.08,
            posts: 2,
            pickets: 7,
            rails: 2,
            style: "picket".into(),
            cap: true,
            bake_ao: true,
            ao_strength: 0.65,
        }
    }
}

/// Returns `(posts_mesh, rails_pickets_mesh, caps_plinth_mesh)` snap-ready across `x = -len/2 .. +len/2`, grounded at `y = 0`.
pub fn build_fence_segment_kit(p: &FenceSegmentKitParams) -> (Mesh, Mesh, Mesh) {
    let len = p.len.clamp(0.8, 16.0);
    let h = p.h.clamp(0.45, 3.5);
    let n_posts = p.posts.clamp(2, 8) as usize;
    let n_rails = p.rails.clamp(1, 4) as usize;
    let style = p.style.to_lowercase();

    let mut posts_m = Mesh::new();
    let mut rails_m = Mesh::new();
    let mut caps_m = Mesh::new();

    let post_w = match style.as_str() {
        "stone_wood" | "stone" => 0.24,
        "iron" => 0.11,
        _ => 0.15,
    };

    for i in 0..n_posts {
        let fx = i as f32 / (n_posts - 1) as f32 - 0.5;
        let px = fx * len;
        let ph = h * 1.06;
        if style == "stone_wood" || style == "stone" {
            // Stone base pier + timber upper post
            append_beveled_block(&mut caps_m, Vec3::new(px, h * 0.22, 0.0), Vec3::new(post_w * 1.25, h * 0.44, post_w * 1.25), 0.025, 0.7);
            append_beveled_block(&mut posts_m, Vec3::new(px, h * 0.72, 0.0), Vec3::new(post_w * 0.82, h * 0.62, post_w * 0.82), 0.02, 0.7);
        } else {
            append_beveled_block(&mut posts_m, Vec3::new(px, ph * 0.5, 0.0), Vec3::new(post_w, ph, post_w), 0.02, 0.8);
        }
        if p.cap {
            append_beveled_block(
                &mut caps_m,
                Vec3::new(px, ph + 0.045, 0.0),
                Vec3::new(post_w + 0.075, 0.09, post_w + 0.075),
                0.026,
                0.8,
            );
        }
    }

    // Horizontal rails
    for ri in 0..n_rails {
        let fy = if n_rails == 1 {
            0.55
        } else {
            0.26 + (ri as f32 / (n_rails - 1) as f32) * 0.52
        };
        let rh = if style == "ranch" { 0.13 } else if style == "iron" { 0.045 } else { 0.095 };
        let rd = if style == "ranch" { 0.07 } else if style == "iron" { 0.045 } else { 0.06 };
        append_beveled_block(&mut rails_m, Vec3::new(0.0, h * fy, 0.0), Vec3::new(len, rh, rd), 0.012, 0.7);
    }

    // Vertical pickets / bars between posts (skipped for open "ranch" style unless pickets explicitly high)
    if style != "ranch" {
        let np = p.pickets.clamp(2, 32) as usize;
        let span_in = (len - post_w * 1.4).max(0.3);
        let pw = if style == "iron" { 0.036 } else { (span_in / np as f32 * 0.52).clamp(0.06, 0.18) };
        let pd = if style == "iron" { 0.036 } else { 0.038 };
        let ph = h * 0.90;
        let z_off = if style == "iron" { 0.0 } else { 0.038 };
        for pi in 0..np {
            let fx = (pi as f32 + 0.5) / np as f32 - 0.5;
            let px = fx * span_in;
            append_beveled_block(&mut rails_m, Vec3::new(px, ph * 0.5 + 0.05, z_off), Vec3::new(pw, ph, pd), 0.012, 0.9);
            // Pointed stylized finial tip on picket / iron bar
            append_beveled_block(&mut rails_m, Vec3::new(px, ph + 0.085, z_off), Vec3::new(pw * 0.62, 0.09, pd * 0.85), 0.015, 0.9);
        }
    }

    finalize_kit_mesh(&mut posts_m, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut rails_m, p.bake_ao, p.ao_strength);
    finalize_kit_mesh(&mut caps_m, p.bake_ao, p.ao_strength);
    (posts_m, rails_m, caps_m)
}
