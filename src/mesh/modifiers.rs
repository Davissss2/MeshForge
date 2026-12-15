use crate::math::{lerp_f32, Mat4, Vec3};
use super::Mesh;
use super::primitives::fbm3;


pub fn apply_modifiers(mesh: &mut Mesh, mods: &[String]) {
    for raw in mods {
        let (kind, arg_str) = match raw.split_once(':') {
            Some((k, a)) => (k.trim().to_lowercase(), a),
            None => (raw.trim().to_lowercase(), ""),
        };
        let args: Vec<&str> = arg_str.split(',').filter(|s| !s.is_empty()).collect();
        let arg_f = |i: usize, def: f32| args.get(i).and_then(|s| s.trim().parse().ok()).unwrap_or(def);

        match kind.as_str() {
            "subdiv" => {
                let iters = (arg_f(0, 1.0).round() as u32).clamp(1, 3);
                let second = args.get(1).copied().unwrap_or("");
                if second.eq_ignore_ascii_case("crease")
                    || second.eq_ignore_ascii_case("catmull")
                    || second.eq_ignore_ascii_case("cc")
                {
                    let deg = arg_f(2, 35.0);
                    super::poly_ops::crease_subdiv(mesh, iters, deg);
                } else {
                    let smooth = arg_f(1, 0.35);
                    for it in 0..iters {
                        mesh.subdivide_smooth_ex(smooth, it == 0);
                    }
                }
            }
            "csubdiv" | "catmull" | "subsurf" => {
                let iters = (arg_f(0, 1.0).round() as u32).clamp(1, 3);
                let deg = arg_f(1, 35.0);
                super::poly_ops::crease_subdiv(mesh, iters, deg);
            }
            "solidify" => mesh.solidify(arg_f(0, 0.08)),
            "shell" => {
                let thick = arg_f(0, 0.08);
                let open_sel = args.get(1).copied().map(|s| {
                    if s.eq_ignore_ascii_case("open_top") || s.eq_ignore_ascii_case("open") || s == "1" || s.eq_ignore_ascii_case("true") {
                        "top"
                    } else {
                        s
                    }
                });
                super::poly_ops::shell_mesh(mesh, thick, open_sel);
            }
            "inset" => {
                let sel = args.first().copied().unwrap_or("top");
                let amt = arg_f(1, 0.12);
                let depth = arg_f(2, 0.0);
                super::poly_ops::inset_faces(mesh, sel, amt, depth);
            }
            "face_extrude" | "extrude_face" | "fextrude" => {
                let sel = args.first().copied().unwrap_or("top");
                let dist = arg_f(1, 0.25);
                super::poly_ops::extrude_faces(mesh, sel, dist);
            }
            "bisect" | "slice" => {
                // bisect:x|y|z,offset[,keep_pos|keep_neg[,nocap]] OR bisect:nx;ny;nz,offset[,keep_pos]
                let nrm_spec = args.first().copied().unwrap_or("y");
                let nrm = match nrm_spec.to_ascii_lowercase().as_str() {
                    "x" => Vec3::new(1.0, 0.0, 0.0),
                    "-x" => Vec3::new(-1.0, 0.0, 0.0),
                    "y" => Vec3::new(0.0, 1.0, 0.0),
                    "-y" => Vec3::new(0.0, -1.0, 0.0),
                    "z" => Vec3::new(0.0, 0.0, 1.0),
                    "-z" => Vec3::new(0.0, 0.0, -1.0),
                    other => {
                        let c: Vec<f32> = other.split(';').filter_map(|v| v.trim().parse().ok()).collect();
                        if c.len() >= 3 { Vec3::new(c[0], c[1], c[2]) } else { Vec3::new(0.0, 1.0, 0.0) }
                    }
                };
                let offset = arg_f(1, 0.0);
                let clear_pos = !args.get(2).map(|s| s.eq_ignore_ascii_case("keep_pos") || s.eq_ignore_ascii_case("pos")).unwrap_or(false);
                let cap = !args.iter().any(|s| s.eq_ignore_ascii_case("nocap") || s.eq_ignore_ascii_case("open"));
                super::poly_ops::bisect_mesh(mesh, nrm, offset, clear_pos, cap);
            }
            "bevel" | "chamfer" => {
                if let Some(first) = args.first() {
                    if first.parse::<f32>().is_err() {
                        let width = arg_f(1, 0.06);
                        let segs = (arg_f(2, 1.0).round() as u32).clamp(1, 6);
                        let angle = arg_f(3, 32.0);
                        super::bevel::bevel_mesh_edges_selected(mesh, first, width, segs, angle);
                    } else {
                        let width = arg_f(0, 0.04);
                        let angle = arg_f(1, 32.0);
                        super::bevel::bevel_mesh_edges(mesh, width, angle);
                    }
                } else {
                    super::bevel::bevel_mesh_edges(mesh, 0.04, 32.0);
                }
            }
            "bevel_round" | "rbevel" => {
                if let Some(first) = args.first() {
                    if first.parse::<f32>().is_err() {
                        let width = arg_f(1, 0.06);
                        let segs = (arg_f(2, 3.0).round() as u32).clamp(1, 6);
                        let angle = arg_f(3, 32.0);
                        super::bevel::bevel_mesh_edges_selected(mesh, first, width, segs, angle);
                    } else {
                        let width = arg_f(0, 0.04);
                        let segs = (arg_f(1, 3.0).round() as u32).clamp(1, 6);
                        let angle = arg_f(2, 32.0);
                        super::hard_surface::bevel_round(mesh, width, segs, angle);
                    }
                } else {
                    super::hard_surface::bevel_round(mesh, 0.04, 3, 32.0);
                }
            }
            "panel_cut" | "groove" => {
                let axis = args.first().copied().unwrap_or("y");
                let coord = arg_f(1, 0.0);
                let width = arg_f(2, 0.06);
                let depth = arg_f(3, 0.03);
                super::hard_surface::panel_cut(mesh, axis, coord, width, depth);
            }
            "symmetry_clip" | "sym_clip" => {
                let axis = args.first().copied().unwrap_or("x");
                super::hard_surface::symmetry_clip(mesh, axis);
            }
            "curve_deform" | "cdef" => {
                // curve_deform:x0;y0;z0/x1;y1;z1/...,axis,twist
                let mut pts = Vec::new();
                if let Some(pstr) = args.first() {
                    for seg in pstr.split('/') {
                        let c: Vec<f32> = seg.split(';').filter_map(|v| v.trim().parse().ok()).collect();
                        if c.len() >= 3 { pts.push(Vec3::new(c[0], c[1], c[2])); }
                    }
                }
                let axis = args.get(1).copied().unwrap_or("z");
                let twist = arg_f(2, 0.0);
                if pts.len() >= 2 {
                    super::hard_surface::curve_deform(mesh, &pts, axis, twist);
                }
            }
            "smooth_bevel" => {
                let amt = arg_f(0, 0.35).clamp(0.05, 0.85);
                mesh.subdivide_smooth(amt);
                mesh.compute_autosmooth_normals(38.0);
            }
            "wnormals" | "weighted_normals" => {
                super::bevel::compute_weighted_normals(mesh, arg_f(0, 38.0));
            }
            "remesh" | "watertight" => {
                let res = (arg_f(0, 36.0).round() as u32).clamp(16, 72);
                let smooth_it = (arg_f(1, 3.0).round() as u32).clamp(1, 10);
                *mesh = super::bevel::remesh_watertight(mesh, res, smooth_it);
            }
            "rtao" | "ray_ao" => {
                let strength = arg_f(0, 0.82);
                let spp = (arg_f(1, 24.0).round() as u32).clamp(8, 64);
                super::bvh_bake::bake_bvh_vertex_ao(mesh, strength, spp);
            }
            "coat" | "groom" | "surface_scatter" => {
                let cp = super::organic_coat::parse_coat_params(&args);
                super::organic_coat::apply_surface_coat(mesh, &cp);
            }
            "fur_coat" | "fur" => {
                let cnt = arg_f(0, 900.0).round() as u32;
                let len = arg_f(1, 0.14);
                let wid = arg_f(2, 0.032);
                let droop = arg_f(3, 0.55);
                let min_ny = arg_f(4, -1.0);
                let seed = arg_f(5, 42.0).round() as u32;
                super::organic_coat::apply_fur_coat(mesh, cnt, len, wid, droop, min_ny, seed);
            }
            "moss_coat" | "moss" => {
                let cnt = arg_f(0, 500.0).round() as u32;
                let size = arg_f(1, 0.075);
                let min_ny = arg_f(2, 0.35);
                let seed = arg_f(3, 77.0).round() as u32;
                super::organic_coat::apply_moss_coat(mesh, cnt, size, min_ny, seed);
            }
            "ffd" | "lattice" => {
                let mode = args.first().copied().unwrap_or("bulge").to_ascii_lowercase();
                let amt = arg_f(1, 0.25);
                let axis = args.get(2).copied().unwrap_or("y").to_ascii_lowercase();
                let (mn, mx) = mesh.bounds();
                let c = (mn + mx) * 0.5;
                let ext = (mx - mn).max(Vec3::new(1e-4, 1e-4, 1e-4));
                for p in &mut mesh.positions {
                    let (u, v) = match axis.as_str() {
                        "x" => ((p[0] - mn.x) / ext.x, (p[1] - c.y) / (ext.y * 0.5)),
                        "z" => ((p[2] - mn.z) / ext.z, (p[1] - c.y) / (ext.y * 0.5)),
                        _ => ((p[1] - mn.y) / ext.y, (p[0] - c.x) / (ext.x * 0.5)),
                    };
                    let belly = (u * std::f32::consts::PI).sin();
                    match mode.as_str() {
                        "pinch" => {
                            let k = (1.0 - amt * belly).max(0.15);
                            if axis == "x" { p[1] = c.y + (p[1] - c.y) * k; p[2] = c.z + (p[2] - c.z) * k; }
                            else if axis == "z" { p[0] = c.x + (p[0] - c.x) * k; p[1] = c.y + (p[1] - c.y) * k; }
                            else { p[0] = c.x + (p[0] - c.x) * k; p[2] = c.z + (p[2] - c.z) * k; }
                        }
                        "arch" => {
                            if axis == "x" { p[1] += amt * belly; }
                            else if axis == "z" { p[1] += amt * belly; }
                            else { p[2] += amt * belly; }
                        }
                        "wave" => {
                            let wv = (u * std::f32::consts::TAU * 2.0).sin() * amt;
                            if axis == "x" { p[1] += wv; } else { p[0] += wv; }
                        }
                        _ => {
                            // bulge
                            let k = (1.0 + amt * belly).max(0.2);
                            let _ = v;
                            if axis == "x" { p[1] = c.y + (p[1] - c.y) * k; p[2] = c.z + (p[2] - c.z) * k; }
                            else if axis == "z" { p[0] = c.x + (p[0] - c.x) * k; p[1] = c.y + (p[1] - c.y) * k; }
                            else { p[0] = c.x + (p[0] - c.x) * k; p[2] = c.z + (p[2] - c.z) * k; }
                        }
                    }
                }
                mesh.compute_smooth_normals();
            }
            "autosmooth" | "crease" => {
                mesh.compute_autosmooth_normals(arg_f(0, 35.0));
            }
            "wireframe" => mesh.to_wireframe_mesh(arg_f(0, 0.03)),
            "voxelize" | "voxel" => mesh.voxelize_ex(arg_f(0, 0.14), arg_f(1, 0.0), arg_f(2, 7.0) as u32),
            "uv" => {
                let mode = args.first().copied().unwrap_or("box").trim();
                if mode.eq_ignore_ascii_case("smart") || mode.eq_ignore_ascii_case("unwrap") {
                    let angle = arg_f(1, 66.0);
                    let margin = arg_f(2, 0.008);
                    super::smart_uv_unwrap(mesh, angle, margin);
                } else if mode.eq_ignore_ascii_case("box_world")
                    || mode.eq_ignore_ascii_case("triplanar_world")
                    || mode.eq_ignore_ascii_case("world")
                {
                    let mut studs = 10.0f32;
                    for a in args.iter().skip(1) {
                        if let Some((k, v)) = a.split_once('=') {
                            if matches!(k.trim().to_ascii_lowercase().as_str(), "studs" | "tile" | "scale" | "size") {
                                studs = v.trim().parse().unwrap_or(10.0);
                            }
                        } else if let Ok(v) = a.trim().parse::<f32>() {
                            studs = v;
                        }
                    }
                    mesh.project_uv_world(studs, None, 1.0);
                } else {
                    let scale = arg_f(1, 1.0);
                    mesh.project_uv(mode, scale);
                }
            }
            "fix_winding" | "recalc_normals" | "recalc_outside" | "shift_n" | "normals_out" => {
                super::recalculate_normals_outside(mesh);
            }
            "recalc_inside" | "normals_in" => {
                super::recalculate_normals_inside(mesh);
            }
            "flip_normals" | "flip_winding" | "flip" => {
                super::flip_normals(mesh);
            }
            "repair" | "cleanup" => {
                let eps = arg_f(0, 1e-4).clamp(1e-6, 0.05);
                mesh.weld(eps);
                // Drop degenerate / collapsed triangles (duplicate indices or zero area)
                let mut clean_idx = Vec::with_capacity(mesh.indices.len());
                for tri in mesh.indices.chunks_exact(3) {
                    let (a, b, c) = (tri[0], tri[1], tri[2]);
                    if a == b || b == c || a == c {
                        continue;
                    }
                    let (Some(&pa), Some(&pb), Some(&pc)) = (
                        mesh.positions.get(a as usize),
                        mesh.positions.get(b as usize),
                        mesh.positions.get(c as usize),
                    ) else {
                        continue;
                    };
                    let e1 = Vec3::from_arr(pb) - Vec3::from_arr(pa);
                    let e2 = Vec3::from_arr(pc) - Vec3::from_arr(pa);
                    if e1.cross(e2).len_sq() > 1e-12 {
                        clean_idx.push(a);
                        clean_idx.push(b);
                        clean_idx.push(c);
                    }
                }
                mesh.indices = clean_idx;
                super::ensure_outward_winding(mesh);
                mesh.compute_smooth_normals();
            }
            "quad_smooth" | "qsmooth" | "taubin" => {
                let iters = arg_f(0, 4.0).round() as usize;
                let crease = arg_f(1, 38.0);
                super::quad_smooth_mesh(mesh, iters, crease);
            }
            "retopo" | "quad_retopo" => {
                let mut target_tris = 0usize;
                let mut loops = true;
                let mut crease = 38.0f32;
                let mut smooth = 3usize;
                for (ai, raw) in args.iter().enumerate() {
                    if let Some((k, v)) = raw.split_once('=') {
                        match k.trim().to_ascii_lowercase().as_str() {
                            "target" | "tris" | "budget" => target_tris = v.trim().parse().unwrap_or(0),
                            "loops" | "subdiv" => loops = v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"),
                            "crease" => crease = v.trim().parse().unwrap_or(38.0),
                            "smooth" | "iters" => smooth = v.trim().parse().unwrap_or(3),
                            _ => {}
                        }
                    } else if ai == 0 {
                        target_tris = raw.parse().unwrap_or(0);
                    } else if ai == 1 {
                        loops = *raw != "0" && !raw.eq_ignore_ascii_case("false");
                    } else if ai == 2 {
                        crease = raw.parse().unwrap_or(38.0);
                    }
                }
                super::quad_retopo_mesh(mesh, target_tris, loops, crease, smooth);
            }
            "twist" => {
                let deg = arg_f(0, 90.0);
                let axis = args.get(1).copied().unwrap_or("y").to_ascii_lowercase();
                let (mn, mx) = mesh.bounds();
                let (lo, span) = match axis.as_str() {
                    "x" => (mn.x, (mx.x - mn.x).max(1e-4)),
                    "z" => (mn.z, (mx.z - mn.z).max(1e-4)),
                    _ => (mn.y, (mx.y - mn.y).max(1e-4)),
                };
                for p in &mut mesh.positions {
                    let coord = match axis.as_str() { "x" => p[0], "z" => p[2], _ => p[1] };
                    let (s, c) = (((coord - lo) / span - 0.5) * deg.to_radians()).sin_cos();
                    match axis.as_str() {
                        "x" => { let (y, z) = (p[1], p[2]); p[1] = y * c - z * s; p[2] = y * s + z * c; }
                        "z" => { let (x, y) = (p[0], p[1]); p[0] = x * c - y * s; p[1] = x * s + y * c; }
                        _ => { let (x, z) = (p[0], p[2]); p[0] = x * c - z * s; p[2] = x * s + z * c; }
                    }
                }
                mesh.compute_smooth_normals();
            }
            "bend" => {
                let rad = arg_f(0, 45.0).to_radians();
                let axis = args.get(1).copied().unwrap_or("y").to_ascii_lowercase();
                if rad.abs() > 1e-3 {
                    let (mn, mx) = mesh.bounds();
                    match axis.as_str() {
                        "x" => {
                            let h = (mx.x - mn.x).max(1e-4);
                            let r = h / rad;
                            for p in &mut mesh.positions {
                                let theta = ((p[0] - mn.x) / h) * rad;
                                let y = p[1];
                                p[1] = r - theta.cos() * (r - y);
                                p[0] = mn.x + theta.sin() * (r - y);
                            }
                        }
                        "z" => {
                            let h = (mx.z - mn.z).max(1e-4);
                            let r = h / rad;
                            for p in &mut mesh.positions {
                                let theta = ((p[2] - mn.z) / h) * rad;
                                let y = p[1];
                                p[1] = r - theta.cos() * (r - y);
                                p[2] = mn.z + theta.sin() * (r - y);
                            }
                        }
                        _ => {
                            let h = (mx.y - mn.y).max(1e-4);
                            let r = h / rad;
                            for p in &mut mesh.positions {
                                let theta = ((p[1] - mn.y) / h) * rad;
                                let x = p[0];
                                p[0] = r - theta.cos() * (r - x);
                                p[1] = mn.y + theta.sin() * (r - x);
                            }
                        }
                    }
                    mesh.compute_smooth_normals();
                }
            }
            "taper" => {
                let factor = arg_f(0, 0.5);
                let axis = args.get(1).copied().unwrap_or("y").to_ascii_lowercase();
                let (mn, mx) = mesh.bounds();
                match axis.as_str() {
                    "x" => {
                        let h = (mx.x - mn.x).max(1e-4);
                        for p in &mut mesh.positions {
                            let sc = lerp_f32(1.0, factor, (p[0] - mn.x) / h);
                            p[1] *= sc; p[2] *= sc;
                        }
                    }
                    "z" => {
                        let h = (mx.z - mn.z).max(1e-4);
                        for p in &mut mesh.positions {
                            let sc = lerp_f32(1.0, factor, (p[2] - mn.z) / h);
                            p[0] *= sc; p[1] *= sc;
                        }
                    }
                    _ => {
                        let h = (mx.y - mn.y).max(1e-4);
                        for p in &mut mesh.positions {
                            let sc = lerp_f32(1.0, factor, (p[1] - mn.y) / h);
                            p[0] *= sc; p[2] *= sc;
                        }
                    }
                }
                mesh.compute_smooth_normals();
            }
            "noise" | "displace" | "displace_noise" => {
                let mut amp = 0.12f32;
                let mut freq = 2.2f32;
                let mut seed = 1i32;
                let mut mask_spec: Option<String> = None;
                let mut invert_mask = false;
                let mut pos_idx = 0usize;
                for a in &args {
                    if let Some((k, v)) = a.split_once('=') {
                        match k.trim().to_ascii_lowercase().as_str() {
                            "amp" | "a" | "strength" | "s" => amp = v.trim().parse().unwrap_or(amp),
                            "freq" | "f" | "scale" => freq = v.trim().parse().unwrap_or(freq),
                            "seed" => seed = v.trim().parse().unwrap_or(seed),
                            "mask" | "m" => mask_spec = Some(v.trim().to_string()),
                            "invert" | "inv" => invert_mask = v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"),
                            _ => {}
                        }
                    } else {
                        match pos_idx {
                            0 => amp = a.trim().parse().unwrap_or(amp),
                            1 => freq = a.trim().parse().unwrap_or(freq),
                            2 => seed = a.trim().parse::<f32>().map(|x| x as i32).unwrap_or(seed),
                            3 => mask_spec = Some(a.trim().to_string()),
                            _ => {}
                        }
                        pos_idx += 1;
                    }
                }
                let (mn, mx) = mesh.bounds();
                let center = (mn + mx) * 0.5;
                let half_ext = ((mx - mn) * 0.5).max(Vec3::new(1e-4, 1e-4, 1e-4));
                let span = (mx - mn).max(Vec3::new(1e-4, 1e-4, 1e-4));
                let parse_range = |s: &str, def: (f32, f32)| -> (f32, f32) {
                    if let Some((a, b)) = s.split_once("..") {
                        (a.parse().unwrap_or(def.0), b.parse().unwrap_or(def.1))
                    } else {
                        def
                    }
                };
                let smoothstep = |e0: f32, e1: f32, x: f32| -> f32 {
                    if (e1 - e0).abs() < 1e-5 { return if x >= e0 { 1.0 } else { 0.0 }; }
                    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                };
                for i in 0..mesh.positions.len() {
                    let (p, n) = (mesh.positions[i], mesh.normals[i]);
                    let mut w = if let Some(ref ms) = mask_spec {
                        let mlow = ms.to_ascii_lowercase();
                        if let Some(rest) = mlow.strip_prefix("y:") {
                            let (lo, hi) = parse_range(rest, (0.0, 1.0));
                            let t = (p[1] - mn.y) / span.y;
                            smoothstep(lo, (lo + 0.12).min(hi), t) * (1.0 - smoothstep((hi - 0.12).max(lo), hi, t))
                        } else if let Some(rest) = mlow.strip_prefix("x:") {
                            let (lo, hi) = parse_range(rest, (0.0, 1.0));
                            let t = (p[0] - mn.x) / span.x;
                            smoothstep(lo, (lo + 0.12).min(hi), t) * (1.0 - smoothstep((hi - 0.12).max(lo), hi, t))
                        } else if let Some(rest) = mlow.strip_prefix("z:") {
                            let (lo, hi) = parse_range(rest, (0.0, 1.0));
                            let t = (p[2] - mn.z) / span.z;
                            smoothstep(lo, (lo + 0.12).min(hi), t) * (1.0 - smoothstep((hi - 0.12).max(lo), hi, t))
                        } else if mlow == "up" || mlow.starts_with("up:") {
                            let (lo, hi) = mlow.strip_prefix("up:").map(|r| parse_range(r, (0.2, 0.9))).unwrap_or((0.2, 0.9));
                            smoothstep(lo, hi, n[1])
                        } else if mlow == "top" {
                            smoothstep(0.5, 0.95, (p[1] - mn.y) / span.y)
                        } else if mlow == "bottom" {
                            1.0 - smoothstep(0.05, 0.5, (p[1] - mn.y) / span.y)
                        } else if mlow == "radial" || mlow.starts_with("radial:") {
                            let (lo, hi) = mlow.strip_prefix("radial:").map(|r| parse_range(r, (0.15, 0.95))).unwrap_or((0.15, 0.95));
                            let dx = (p[0] - center.x) / half_ext.x;
                            let dz = (p[2] - center.z) / half_ext.z;
                            smoothstep(lo, hi, (dx * dx + dz * dz).sqrt())
                        } else if let Some(rest) = mlow.strip_prefix("noise:") {
                            let mut parts = rest.split(':');
                            let mf = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.4);
                            let (lo, hi) = parts.next().map(|r| parse_range(r, (0.25, 0.75))).unwrap_or((0.25, 0.75));
                            let nv = fbm3(p[0] * mf, p[1] * mf, p[2] * mf, seed.wrapping_add(97)) * 0.5 + 0.5;
                            smoothstep(lo, hi, nv)
                        } else {
                            1.0
                        }
                    } else {
                        1.0
                    };
                    if invert_mask { w = 1.0 - w; }
                    let d = fbm3(p[0] * freq, p[1] * freq, p[2] * freq, seed) * amp * w;
                    mesh.positions[i] = [p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d];
                }
                mesh.compute_smooth_normals();
            }
            "inflate" => {
                let amt = arg_f(0, 0.08);
                for i in 0..mesh.positions.len() {
                    let (p, n) = (mesh.positions[i], mesh.normals[i]);
                    mesh.positions[i] = [p[0] + n[0] * amt, p[1] + n[1] * amt, p[2] + n[2] * amt];
                }
                mesh.compute_smooth_normals();
            }
            "spherify" => {
                let amt = arg_f(0, 0.5).clamp(0.0, 1.0);
                let (mn, mx) = mesh.bounds();
                let center = (mn + mx) * 0.5;
                let rad = ((mx - mn).len() * 0.5).max(1e-4);
                for p in &mut mesh.positions {
                    let v = Vec3::from_arr(*p) - center;
                    let l = v.len().max(1e-5);
                    *p = (center + v * (lerp_f32(l, rad, amt) / l)).to_arr();
                }
                mesh.compute_smooth_normals();
            }
            "flatten" => {
                let axis = args.first().copied().unwrap_or("y").trim().to_lowercase();
                let lim = arg_f(1, 0.0);
                for p in &mut mesh.positions {
                    match axis.as_str() {
                        "y" => if p[1] < lim { p[1] = lim; },
                        "-y" => if p[1] > lim { p[1] = lim; },
                        "x" => if p[0] < lim { p[0] = lim; },
                        "z" => if p[2] < lim { p[2] = lim; },
                        _ => {}
                    }
                }
                mesh.compute_smooth_normals();
            }
            "mirror" => {
                let axis = args.first().copied().unwrap_or("x").trim().to_lowercase();
                let off = arg_f(1, 0.0);
                let mut clone = mesh.clone();
                for p in &mut clone.positions {
                    match axis.as_str() {
                        "y" => p[1] = -p[1] + off * 2.0,
                        "z" => p[2] = -p[2] + off * 2.0,
                        _ => p[0] = -p[0] + off * 2.0,
                    }
                }
                for n in &mut clone.normals {
                    match axis.as_str() {
                        "y" => n[1] = -n[1],
                        "z" => n[2] = -n[2],
                        _ => n[0] = -n[0],
                    }
                }
                for tri in clone.indices.chunks_exact_mut(3) { tri.swap(1, 2); }
                mesh.merge(&clone);
            }
            "array" => {
                let count = (arg_f(0, 3.0).round() as usize).clamp(2, 32);
                let (dx, dy, dz) = (arg_f(1, 1.2), arg_f(2, 0.0), arg_f(3, 0.0));
                let (rx, ry, rz) = (arg_f(4, 0.0), arg_f(5, 0.0), arg_f(6, 0.0));
                let orig = mesh.clone();
                let mut combined = Mesh::new();
                for i in 0..count {
                    let f = i as f32;
                    let mut inst = orig.clone();
                    inst.transform(Mat4::from_trs([dx * f, dy * f, dz * f], [rx * f, ry * f, rz * f], [1.0; 3]));
                    combined.merge(&inst);
                }
                *mesh = combined;
            }
            "decimate" | "lod" => {
                let ratio = arg_f(0, 0.5).clamp(0.08, 0.98);
                *mesh = crate::lod::decimate_mesh(mesh, ratio);
            }
            "cloth" | "drape" => {
                let wind = arg_f(0, 1.4);
                let grav = arg_f(1, 9.8);
                let steps = (arg_f(2, 28.0).round() as usize).clamp(4, 80);
                let phase = arg_f(3, 0.0);
                simulate_cloth_pbd(mesh, wind, grav, steps, phase);
            }
            "flat" => mesh.make_flat(),
            "smooth" => mesh.compute_smooth_normals(),
            "ao" | "cavity" => super::vcolor::bake_vertex_ao(mesh, arg_f(0, 0.75)),
            "wear" | "edge_wear" | "curvature" => {
                let strength = arg_f(0, 0.65);
                let edge_hex = args.get(1).copied().filter(|s| s.starts_with('#')).unwrap_or("#eef4ff");
                let cav_hex = args.get(2).copied().filter(|s| s.starts_with('#')).unwrap_or("#1a1512");
                super::vcolor::bake_vertex_wear(mesh, strength, edge_hex, cav_hex);
            }
            "grad" | "gradient" => {
                let bot = args.first().copied().unwrap_or("#1b2338");
                let top = args.get(1).copied().unwrap_or("#dceeff");
                let axis = args.get(2).copied().unwrap_or("y");
                super::vcolor::bake_vertex_gradient(mesh, bot, top, axis);
            }
            "wrap_cyl" | "cyl_wrap" | "bend_cyl" => {
                let rad = arg_f(0, 1.0).max(0.02);
                let axis = args.get(1).copied().unwrap_or("y").to_ascii_lowercase();
                let scale = arg_f(2, 1.0);
                // Ensure sufficient tessellation along wrap axis for smooth curvature
                let (bmin, bmax) = mesh.bounds();
                let span_x = (bmax.x - bmin.x).max(0.01);
                if mesh.indices.len() < 6000 && span_x > rad * 0.35 {
                    let sub_passes = if span_x > rad * 1.5 { 2 } else { 1 };
                    for _ in 0..sub_passes {
                        if mesh.indices.len() < 12000 {
                            mesh.subdivide_smooth_ex(0.0, false);
                        }
                    }
                }
                for p in &mut mesh.positions {
                    match axis.as_str() {
                        "x" => {
                            let th = (p[2] / rad) * scale;
                            let r = (rad + p[1]).max(0.005);
                            let (s, c) = th.sin_cos();
                            *p = [p[0], r * c, r * s];
                        }
                        "z" => {
                            let th = (p[0] / rad) * scale;
                            let r = (rad + p[1]).max(0.005);
                            let (s, c) = th.sin_cos();
                            *p = [r * s, r * c, p[2]];
                        }
                        _ => {
                            let th = (p[0] / rad) * scale;
                            let r = (rad + p[2]).max(0.005);
                            let (s, c) = th.sin_cos();
                            *p = [r * s, p[1], r * c];
                        }
                    }
                }
                super::bevel::compute_weighted_normals(mesh, 40.0);
            }
            "chip" | "chisel" | "weather" => {
                let amt = arg_f(0, 0.018);
                let freq = arg_f(1, 14.0).max(0.5);
                let seed = arg_f(2, 7.0).round() as i32;
                let (bmin, bmax) = mesh.bounds();
                let center = (bmin + bmax) * 0.5;
                let half = ((bmax - bmin) * 0.5).max(Vec3::new(0.02, 0.02, 0.02));
                if mesh.normals.len() != mesh.positions.len() {
                    mesh.compute_smooth_normals();
                }
                for i in 0..mesh.positions.len() {
                    let p = Vec3::from_arr(mesh.positions[i]);
                    let n = Vec3::from_arr(mesh.normals[i]);
                    let rel = Vec3::new(
                        ((p.x - center.x) / half.x).abs().clamp(0.0, 1.0),
                        ((p.y - center.y) / half.y).abs().clamp(0.0, 1.0),
                        ((p.z - center.z) / half.z).abs().clamp(0.0, 1.0),
                    );
                    // Stronger chipping near exposed corners & beveled edges
                    let edge_bias = 0.35 + 0.65 * ((rel.x * rel.y).max(rel.y * rel.z).max(rel.x * rel.z)).powi(2);
                    let f1 = fbm3(p.x * freq, p.y * freq, p.z * freq, seed);
                    let f2 = fbm3(p.x * freq * 2.3 + 5.1, p.y * freq * 2.3 - 3.7, p.z * freq * 2.3 + 1.9, seed + 13);
                    // Sharp ridged fracture crevices + flat chiseled facets
                    let crack = (1.0 - (f2 * 2.0 - 1.0).abs()).powi(3);
                    let chip_in = (f1 - 0.52).min(0.0) * 1.8 - crack * 0.55;
                    let delta = n * (chip_in * amt * edge_bias);
                    mesh.positions[i] = (p + delta).to_arr();
                }
                super::bevel::compute_weighted_normals(mesh, 36.0);
            }
            _ => {}
        }
    }
}

// Compute vertex POSITION deltas for glTF 2.0 Morph Targets / Blendshapes (Godot / UE5 / Roblox)
pub fn compute_morph_deltas(mesh: &Mesh, kind: &str, amount: f32) -> Vec<[f32; 3]> {
    let (bmin, bmax) = mesh.bounds();
    let center = (bmin + bmax) * 0.5;
    let size = (bmax - bmin).max(Vec3::new(0.01, 0.01, 0.01));
    let k = kind.to_lowercase();
    let mut out = Vec::with_capacity(mesh.positions.len());

    for (i, &p) in mesh.positions.iter().enumerate() {
        let v = Vec3::from_arr(p);
        let n = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
        let rel = v - center;
        let d = match k.as_str() {
            "inflate" | "puff" => n * amount,
            "squash" => Vec3::new(rel.x * amount * 0.65, -rel.y * amount * 0.65, rel.z * amount * 0.65),
            "stretch" => Vec3::new(-rel.x * amount * 0.45, rel.y * amount * 0.75, -rel.z * amount * 0.45),
            "twist" => {
                let ang = (rel.y / size.y) * amount * 1.8;
                let (sa, ca) = ang.sin_cos();
                let nx = rel.x * ca - rel.z * sa;
                let nz = rel.x * sa + rel.z * ca;
                Vec3::new(nx - rel.x, 0.0, nz - rel.z)
            }
            "smile" | "expr" => {
                // Pulls upper front cheek/mouth region smoothly upward & outward
                let front = ((rel.z / (size.z * 0.5)).clamp(0.0, 1.0)).powi(2);
                let side = (rel.x.abs() / (size.x * 0.5)).clamp(0.0, 1.0);
                Vec3::new(rel.x.signum() * side * front * amount * 0.3, side * front * amount * 0.45, front * amount * 0.2)
            }
            "damage" | "dent" => {
                let h = fbm3(v.x * 5.0 + 1.3, v.y * 5.0 - 2.1, v.z * 5.0 + 0.7, 19) - 0.5;
                let side = if rel.x > 0.0 { 1.0 } else { 0.25 };
                -n * (h.abs() * amount * 1.8 * side)
            }
            _ => {
                // noise / organic pulse
                let h = fbm3(v.x * 3.5, v.y * 3.5, v.z * 3.5, 7) - 0.5;
                n * (h * amount * 2.0)
            }
        };
        out.push(d.to_arr());
    }
    out
}

// Position-Based Verlet Cloth Physics with stretch + dihedral bending constraints,
// configurable pin masks ("top"|"bot"|"left"|"right"|"corners"|"none"), and BVH collider push-out!
pub fn simulate_cloth_pbd_with_collider(
    mesh: &mut Mesh,
    steps: usize,
    gravity: f32,
    stiffness: f32,
    pin_mode: &str,
    collider: Option<(&Mesh, Mat4)>,
) {
    simulate_cloth_pbd_core(mesh, 0.0, gravity, steps, 0.0, stiffness, pin_mode, collider);
}

// Fast Position-Based Verlet Cloth Physics (delegates to upgraded PBD + bending solver)
pub fn simulate_cloth_pbd(mesh: &mut Mesh, wind: f32, grav: f32, steps: usize, phase: f32) {
    if wind.abs() < 1e-4 {
        simulate_cloth_pbd_with_collider(mesh, steps, grav, 0.9, "top", None);
    } else {
        simulate_cloth_pbd_core(mesh, wind, grav, steps, phase, 0.9, "top", None);
    }
}

fn simulate_cloth_pbd_core(
    mesh: &mut Mesh,
    wind: f32,
    grav: f32,
    steps: usize,
    phase: f32,
    stiffness: f32,
    pin_mode: &str,
    collider: Option<(&Mesh, Mat4)>,
) {
    let n = mesh.positions.len();
    if n < 4 || mesh.indices.len() < 6 {
        return;
    }
    let (bmin, bmax) = mesh.bounds();
    let sx = (bmax.x - bmin.x).max(0.05);
    let height = bmax.y - bmin.y;
    let sy = height.max(0.05);
    let sz = (bmax.z - bmin.z).max(0.05);
    let is_xz_plane = height < 0.02;

    let mut pos: Vec<Vec3> = mesh.positions.iter().map(|&p| Vec3::from_arr(p)).collect();
    let mut prev = pos.clone();

    let mode_l = pin_mode.trim().to_ascii_lowercase();
    let pinned: Vec<bool> = match mode_l.as_str() {
        "none" | "free" => vec![false; n],
        "bot" | "bottom" => {
            if is_xz_plane {
                let lim = bmax.z - sz * 0.04;
                pos.iter().map(|p| p.z >= lim).collect()
            } else {
                let lim = bmin.y + sy * 0.04;
                pos.iter().map(|p| p.y <= lim).collect()
            }
        }
        "left" => {
            let lim = bmin.x + sx * 0.04;
            pos.iter().map(|p| p.x <= lim).collect()
        }
        "right" => {
            let lim = bmax.x - sx * 0.04;
            pos.iter().map(|p| p.x >= lim).collect()
        }
        "corners" => {
            let x_lo = bmin.x + sx * 0.06;
            let x_hi = bmax.x - sx * 0.06;
            if is_xz_plane {
                let z_lo = bmin.z + sz * 0.06;
                let z_hi = bmax.z - sz * 0.06;
                pos.iter().map(|p| (p.x <= x_lo || p.x >= x_hi) && (p.z <= z_lo || p.z >= z_hi)).collect()
            } else {
                let y_lo = bmin.y + sy * 0.06;
                let y_hi = bmax.y - sy * 0.06;
                pos.iter().map(|p| (p.x <= x_lo || p.x >= x_hi) && (p.y <= y_lo || p.y >= y_hi)).collect()
            }
        }
        _ => {
            // "top" (default)
            if is_xz_plane {
                let lim = bmin.z + sz * 0.04;
                pos.iter().map(|p| p.z <= lim).collect()
            } else {
                let lim = bmax.y - sy * 0.04;
                pos.iter().map(|p| p.y >= lim).collect()
            }
        }
    };

    // Build structural stretch edges & interior opposite-vertex bending springs
    let mut edge_opps: std::collections::HashMap<(usize, usize), [usize; 2]> =
        std::collections::HashMap::with_capacity(mesh.indices.len());
    let mut edges: Vec<(usize, usize, f32)> = Vec::new();
    for tri in mesh.indices.chunks_exact(3) {
        let (t0, t1, t2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if t0 >= n || t1 >= n || t2 >= n { continue; }
        for (a, b, opp) in [(t0, t1, t2), (t1, t2, t0), (t2, t0, t1)] {
            let k = if a < b { (a, b) } else { (b, a) };
            let entry = edge_opps.entry(k).or_insert([usize::MAX, usize::MAX]);
            if entry[0] == usize::MAX {
                entry[0] = opp;
                let rest = (pos[a] - pos[b]).len().max(1e-4);
                edges.push((a, b, rest));
            } else if entry[1] == usize::MAX && entry[0] != opp {
                entry[1] = opp;
            }
        }
    }

    let mut bend_edges: Vec<(usize, usize, f32)> = Vec::new();
    let mut bend_seen: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
    for &[o0, o1] in edge_opps.values() {
        if o0 != usize::MAX && o1 != usize::MAX && o0 != o1 {
            let bk = if o0 < o1 { (o0, o1) } else { (o1, o0) };
            if bend_seen.insert(bk) {
                let rest = (pos[o0] - pos[o1]).len();
                if rest > 1e-4 {
                    bend_edges.push((o0, o1, rest));
                }
            }
        }
    }

    // Optional BVH collider setup with expanded AABB rejection
    let diag = (bmax - bmin).len().max(0.1);
    let col_margin = (diag * 0.012).clamp(0.005, 0.035);
    let col_data: Option<(super::bvh_bake::SimpleBvh, Vec3, Vec3)> = collider.and_then(|(cm, wm)| {
        if cm.positions.is_empty() || cm.indices.len() < 3 {
            return None;
        }
        let bvh = super::bvh_bake::SimpleBvh::from_mesh_transformed(cm, wm);
        let mut cmn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut cmx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &cm.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            cmn = cmn.min(wp);
            cmx = cmx.max(wp);
        }
        let pad = Vec3::new(col_margin * 2.5, col_margin * 2.5, col_margin * 2.5);
        Some((bvh, cmn - pad, cmx + pad))
    });

    let stretch_k = stiffness.clamp(0.05, 1.0);
    let bend_k = (stiffness * 0.45).clamp(0.02, 0.75);
    let dt = 0.024f32;
    let dt2 = dt * dt;
    let damp = 0.965f32;
    let has_wind = wind.abs() >= 1e-4;
    let steps = steps.clamp(1, 200);

    for step in 0..steps {
        let t = phase + step as f32 * dt * 4.5;
        for i in 0..n {
            if pinned[i] { continue; }
            let vel = (pos[i] - prev[i]) * damp;
            prev[i] = pos[i];
            let acc = if has_wind && is_xz_plane && col_data.is_none() {
                let wave = (pos[i].x * 3.2 + pos[i].z * 2.4 + t).sin() * 0.55
                    + (pos[i].x * 6.0 - t * 1.4).cos() * 0.45;
                let fy = wind * (0.55 + 0.65 * wave);
                let fx = wind * 0.18 * (pos[i].z * 3.0 + t * 0.8).cos();
                Vec3::new(fx, fy, grav * 0.18)
            } else if has_wind {
                let wave = (pos[i].x * 3.2 + pos[i].y * 2.1 + t).sin() * 0.55
                    + (pos[i].x * 6.5 - t * 1.4).cos() * 0.45;
                let fz = wind * (0.65 + 0.55 * wave);
                let fx = wind * 0.18 * (pos[i].y * 3.0 + t * 0.8).cos();
                Vec3::new(fx, -grav * 0.18, fz)
            } else {
                Vec3::new(0.0, -grav * 0.22, 0.0)
            };
            pos[i] = pos[i] + vel + acc * dt2;
        }

        for iter in 0..5 {
            // 1. Structural stretch constraints
            for &(a, b, rest) in &edges {
                let diff = pos[b] - pos[a];
                let d = diff.len();
                if d < 1e-6 { continue; }
                let corr = diff * (((d - rest) / d) * stretch_k);
                match (pinned[a], pinned[b]) {
                    (true, true) => {}
                    (true, false) => pos[b] = pos[b] - corr,
                    (false, true) => pos[a] = pos[a] + corr,
                    (false, false) => {
                        pos[a] = pos[a] + corr * 0.5;
                        pos[b] = pos[b] - corr * 0.5;
                    }
                }
            }
            // 2. Dihedral opposite-vertex bending constraints
            for &(a, b, rest) in &bend_edges {
                let diff = pos[b] - pos[a];
                let d = diff.len();
                if d < 1e-6 { continue; }
                let corr = diff * (((d - rest) / d) * bend_k);
                match (pinned[a], pinned[b]) {
                    (true, true) => {}
                    (true, false) => pos[b] = pos[b] - corr,
                    (false, true) => pos[a] = pos[a] + corr,
                    (false, false) => {
                        pos[a] = pos[a] + corr * 0.5;
                        pos[b] = pos[b] - corr * 0.5;
                    }
                }
            }
            // 3. Outward BVH surface collision push-out on final solver iterations
            if iter >= 3 {
                if let Some((ref bvh, cmin, cmax)) = col_data {
                    for i in 0..n {
                        if pinned[i] { continue; }
                        let p = pos[i];
                        if p.x < cmin.x || p.x > cmax.x
                            || p.y < cmin.y || p.y > cmax.y
                            || p.z < cmin.z || p.z > cmax.z
                        {
                            continue;
                        }
                        if let Some((q, face_n, d2)) = bvh.nearest_point(p) {
                            let rel = p - q;
                            let signed_d = rel.dot(face_n);
                            let mut pushed = false;
                            if d2 < col_margin * col_margin {
                                let push_n = if signed_d > 1e-6 && d2 > 1e-10 {
                                    rel.norm()
                                } else {
                                    face_n.norm()
                                };
                                pos[i] = q + push_n * col_margin;
                                pushed = true;
                            } else if signed_d < 0.0 {
                                let hits = bvh.ray_all_x_hits(cmin.x - 0.1, p.y, p.z);
                                let inside = (hits.iter().filter(|&&hx| hx < p.x).count() & 1) == 1;
                                if inside {
                                    pos[i] = q + face_n.norm() * col_margin;
                                    pushed = true;
                                }
                            }
                            if pushed {
                                prev[i] = prev[i].lerp(pos[i], 0.35);
                            }
                        }
                    }
                }
            }
        }
    }

    for i in 0..n {
        mesh.positions[i] = pos[i].to_arr();
    }
    mesh.compute_smooth_normals();
}

// Fast Local 3D Sculpt Brush (Grab / Inflate / Dent / Smooth) for both AI DSL & Interactive Studio!
pub fn apply_sculpt_brush(mesh: &mut Mesh, brush: &str, center_local: Vec3, radius: f32, strength: f32, dir_local: Vec3) {
    let r = radius.max(0.02);
    let r2 = r * r;
    let b = brush.to_lowercase();
    if b == "smooth" {
        let vn = mesh.positions.len();
        let mut inside = vec![false; vn];
        let mut any_in = false;
        for (i, &p) in mesh.positions.iter().enumerate() {
            if (Vec3::from_arr(p) - center_local).len_sq() < r2 {
                inside[i] = true;
                any_in = true;
            }
        }
        if any_in {
            let mut sum = vec![Vec3::ZERO; vn];
            let mut cnt = vec![0u32; vn];
            for tri in mesh.indices.chunks_exact(3) {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if inside[i0] || inside[i1] || inside[i2] {
                    let p0 = Vec3::from_arr(mesh.positions[i0]);
                    let p1 = Vec3::from_arr(mesh.positions[i1]);
                    let p2 = Vec3::from_arr(mesh.positions[i2]);
                    if inside[i0] { sum[i0] = sum[i0] + p1 + p2; cnt[i0] += 2; }
                    if inside[i1] { sum[i1] = sum[i1] + p0 + p2; cnt[i1] += 2; }
                    if inside[i2] { sum[i2] = sum[i2] + p0 + p1; cnt[i2] += 2; }
                }
            }
            let st = strength.clamp(0.0, 1.0);
            for i in 0..vn {
                if !inside[i] || cnt[i] == 0 { continue; }
                let p = Vec3::from_arr(mesh.positions[i]);
                let d2 = (p - center_local).len_sq();
                let fall = (1.0 - (d2 / r2).sqrt()).powi(2) * st;
                let avg = sum[i] / (cnt[i] as f32);
                mesh.positions[i] = p.lerp(avg, fall).to_arr();
            }
        }
    } else {
        for i in 0..mesh.positions.len() {
            let p = Vec3::from_arr(mesh.positions[i]);
            let d2 = (p - center_local).len_sq();
            if d2 >= r2 { continue; }
            let u = 1.0 - (d2 / r2).sqrt();
            let fall = u * u * (3.0 - 2.0 * u);
            let n = Vec3::from_arr(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            let delta = match b.as_str() {
                "dent" | "carve" | "pinch" => -n * (strength * fall),
                "grab" | "pull" => dir_local * (strength * fall),
                _ => n * (strength * fall),
            };
            mesh.positions[i] = (p + delta).to_arr();
        }
    }
    mesh.compute_smooth_normals();
}
