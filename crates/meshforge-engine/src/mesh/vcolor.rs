// Vertex Color Baking: Fast Cavity AO, Curvature Edge-Wear, and Axial Color Gradients
// Modulates PBR/stylized shading in CPU rasterizer, BVH path tracer, WebGL2 viewport, and glTF COLOR_0!

use std::collections::HashMap;

use crate::math::{clamp01, lerp_f32, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

fn ensure_colors(mesh: &mut Mesh) {
    if mesh.colors.len() != mesh.positions.len() {
        mesh.colors.resize(mesh.positions.len(), [1.0, 1.0, 1.0, 1.0]);
    }
}

/// Build vertex adjacency grouped by welded spatial position so flat-shaded / split-UV seams get smooth AO/curvature.
fn build_spatial_adjacency(mesh: &Mesh) -> (Vec<usize>, Vec<Vec3>, Vec<Vec3>, Vec<Vec<usize>>) {
    let n = mesh.positions.len();
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(1e-4);
    let inv_eps = 1.0 / (diag * 1e-4).max(1e-5);

    let mut weld_map: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(n);
    let mut v2w = vec![0usize; n];
    let mut w_pos: Vec<Vec3> = Vec::with_capacity(n);
    let mut w_nrm: Vec<Vec3> = Vec::with_capacity(n);

    for i in 0..n {
        let p = mesh.positions[i];
        let key = ((p[0] * inv_eps).round() as i32, (p[1] * inv_eps).round() as i32, (p[2] * inv_eps).round() as i32);
        let wi = *weld_map.entry(key).or_insert_with(|| {
            let idx = w_pos.len();
            w_pos.push(Vec3::from_arr(p));
            w_nrm.push(Vec3::ZERO);
            idx
        });
        v2w[i] = wi;
        if let Some(&nr) = mesh.normals.get(i) {
            w_nrm[wi] = w_nrm[wi] + Vec3::from_arr(nr);
        }
    }
    for nr in &mut w_nrm {
        let l = nr.len();
        *nr = if l > 1e-6 { *nr / l } else { Vec3::new(0.0, 1.0, 0.0) };
    }

    let wn = w_pos.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); wn];
    for tri in mesh.indices.chunks_exact(3) {
        let a = v2w[tri[0] as usize];
        let b = v2w[tri[1] as usize];
        let c = v2w[tri[2] as usize];
        for &(u, v) in &[(a, b), (b, c), (c, a)] {
            if u != v {
                if !adj[u].contains(&v) { adj[u].push(v); }
                if !adj[v].contains(&u) { adj[v].push(u); }
            }
        }
    }
    (v2w, w_pos, w_nrm, adj)
}

/// Fast geometric Ambient Occlusion + cavity darkening baked into vertex colors (multiplies existing colors).
pub fn bake_vertex_ao(mesh: &mut Mesh, strength: f32) {
    let n = mesh.positions.len();
    if n == 0 || mesh.indices.is_empty() { return; }
    ensure_colors(mesh);
    let s = strength.clamp(0.05, 1.5);
    let (v2w, w_pos, w_nrm, adj) = build_spatial_adjacency(mesh);
    let wn = w_pos.len();
    let (mn, mx) = mesh.bounds();
    let h_span = (mx.y - mn.y).max(1e-4);

    // 2-ring neighborhood concavity + subtle ground bounce gradient
    let mut occ = vec![0.0f32; wn];
    for i in 0..wn {
        let pi = w_pos[i];
        let ni = w_nrm[i];
        let nbrs = &adj[i];
        if nbrs.is_empty() { continue; }
        let mut sum_above = 0.0f32;
        let mut cnt = 0.0f32;
        for &j in nbrs {
            let d = w_pos[j] - pi;
            let len = d.len();
            if len > 1e-6 {
                let cos_a = (d / len).dot(ni);
                if cos_a > 0.0 { sum_above += cos_a; }
                cnt += 1.0;
            }
            // 2nd ring contribution (wider cavity awareness)
            for &k in &adj[j] {
                if k == i { continue; }
                let d2 = w_pos[k] - pi;
                let len2 = d2.len();
                if len2 > 1e-6 {
                    let cos_a2 = (d2 / len2).dot(ni);
                    if cos_a2 > 0.0 { sum_above += cos_a2 * 0.45; }
                    cnt += 0.45;
                }
            }
        }
        let cavity = if cnt > 0.0 { (sum_above / cnt * 2.4).clamp(0.0, 1.0) } else { 0.0 };
        let ground_ao = (1.0 - ((pi.y - mn.y) / h_span).clamp(0.0, 1.0)).powi(2) * 0.25 * (-ni.y * 0.5 + 0.5);
        occ[i] = (cavity + ground_ao).clamp(0.0, 0.92);
    }

    for i in 0..n {
        let ao = (1.0 - occ[v2w[i]] * s).clamp(0.14, 1.0);
        let c = &mut mesh.colors[i];
        c[0] *= ao;
        c[1] *= ao;
        c[2] *= ao;
    }
}

/// Curvature Edge-Wear & Cavity Dirt: brightens convex ridges with `edge_hex` and tints crevices with `cavity_hex`.
pub fn bake_vertex_wear(mesh: &mut Mesh, strength: f32, edge_hex: &str, cavity_hex: &str) {
    let n = mesh.positions.len();
    if n == 0 || mesh.indices.is_empty() { return; }
    ensure_colors(mesh);
    let s = strength.clamp(0.05, 1.5);
    let edge_col = hex_to_rgb_f32(edge_hex);
    let cav_col = hex_to_rgb_f32(cavity_hex);
    let (v2w, w_pos, w_nrm, adj) = build_spatial_adjacency(mesh);
    let wn = w_pos.len();

    let mut curv = vec![0.0f32; wn];
    for i in 0..wn {
        let nbrs = &adj[i];
        if nbrs.is_empty() { continue; }
        let pi = w_pos[i];
        let ni = w_nrm[i];
        let mut avg = Vec3::ZERO;
        let mut avg_len = 0.0f32;
        for &j in nbrs {
            avg = avg + w_pos[j];
            avg_len += (w_pos[j] - pi).len();
        }
        let inv = 1.0 / nbrs.len() as f32;
        avg = avg * inv;
        avg_len = (avg_len * inv).max(1e-5);
        // Positive = convex sharp ridge; Negative = concave groove/cavity
        curv[i] = ((pi - avg).dot(ni) / avg_len).clamp(-1.0, 1.0);
    }

    for i in 0..n {
        let cv = curv[v2w[i]];
        let c = &mut mesh.colors[i];
        if cv > 0.04 {
            let t = ((cv - 0.04) * 2.2 * s).clamp(0.0, 0.85);
            c[0] = lerp_f32(c[0], edge_col[0] * 1.25, t).clamp(0.0, 1.5);
            c[1] = lerp_f32(c[1], edge_col[1] * 1.25, t).clamp(0.0, 1.5);
            c[2] = lerp_f32(c[2], edge_col[2] * 1.25, t).clamp(0.0, 1.5);
        } else if cv < -0.04 {
            let t = ((-cv - 0.04) * 2.4 * s).clamp(0.0, 0.85);
            c[0] = lerp_f32(c[0], cav_col[0], t);
            c[1] = lerp_f32(c[1], cav_col[1], t);
            c[2] = lerp_f32(c[2], cav_col[2], t);
        }
    }
}

/// Smooth axial vertex-color gradient (`grad:#bot,#top[,x|y|z]`).
pub fn bake_vertex_gradient(mesh: &mut Mesh, bot_hex: &str, top_hex: &str, axis: &str) {
    let n = mesh.positions.len();
    if n == 0 { return; }
    ensure_colors(mesh);
    let c0 = hex_to_rgb_f32(bot_hex);
    let c1 = hex_to_rgb_f32(top_hex);
    let (mn, mx) = mesh.bounds();
    let ax = match axis.to_lowercase().as_str() { "x" => 0, "z" => 2, _ => 1 };
    let lo = [mn.x, mn.y, mn.z][ax];
    let span = ([mx.x, mx.y, mx.z][ax] - lo).max(1e-4);
    for i in 0..n {
        let t = clamp01((mesh.positions[i][ax] - lo) / span);
        let c = &mut mesh.colors[i];
        c[0] *= lerp_f32(c0[0], c1[0], t);
        c[1] *= lerp_f32(c0[1], c1[1], t);
        c[2] *= lerp_f32(c0[2], c1[2], t);
    }
}
