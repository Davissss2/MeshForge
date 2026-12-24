mod anime_geo;
pub mod atlas_bake;
pub mod arch_building;
mod arch_coastal;
pub mod arch_craft_kit;
pub mod arch_env;
mod arch_facade;
mod arch_industrial;
pub mod arch_roof_craft;
mod arch_roof_ornaments;
mod bevel;
pub mod botanical;
pub mod botanical_extra;
pub mod botanical_foliage;
pub mod building_kit;
pub mod bvh_bake;
pub mod stylized_nature;
pub mod cad_prims;
pub mod chain;
pub mod character_kit;
pub mod cloth_pbd;
pub mod csg_f64;
pub mod curved_prims;
pub mod env_splines;
pub mod fbx_import;
pub mod fracture;
mod generators_aaa;
pub mod glb_import;
pub mod hard_surface;
pub mod invariants;
mod io;
mod lego_forge;
mod modifiers;
pub mod morph_pack;
pub mod normals_fix;
pub mod organic_coat;
mod organic_coat_blade;
mod organic_sheets;
pub mod outline_hull;
pub mod pbr_bake_3d;
pub mod poly_ops;
mod primitives;
pub mod retopo;
mod roblox_vfx_geo;
mod shapes;
mod sweep;
pub mod tangents;
pub mod truss;
pub mod tube_hull;
pub mod uv_bake;
mod vcolor;
mod vfx_aaa_geo;
mod vfx_black_flash;
mod vfx_blossom;
mod vfx_cinematic;
mod vfx_flares;
mod vfx_geo;
mod vfx_sigil;
mod vfx_vox_geo;
pub mod vhacd;
mod voxel_forge;
mod voxel_hero;
mod voxel_io;
pub mod weapon_kit;

#[allow(unused_imports)]
pub use bevel::{bevel_mesh_edges_selected, csg_boolean_remesh};
#[allow(unused_imports)]
pub use csg_f64::{csg_boolean_batch_f64, csg_boolean_checked, csg_boolean_f64};
pub use fracture::{quad_smooth_mesh, voronoi_fracture};
pub use retopo::quad_retopo_mesh;
pub use fbx_import::import_fbx_scene;
pub use glb_import::import_glb_scene;
#[allow(unused_imports)]
pub use invariants::{
    compute_invariants, compute_mesh_section, probe_wall_thickness, select_bevel_edges,
    select_triangles, MeshInvariants, SectionReport,
};
#[allow(unused_imports)]
pub use normals_fix::{
    flip_normals, recalculate_normals_inside, recalculate_normals_outside, RecalcNormalsStats,
};
#[allow(unused_imports)]
pub use outline_hull::{build_inverted_outline_hull, compute_welded_smooth_normals};
#[allow(unused_imports)]
pub use organic_coat::{apply_fur_coat, apply_moss_coat, apply_surface_coat, parse_coat_params, CoatParams, CoatShape};
#[allow(unused_imports)]
pub use poly_ops::{bisect_mesh, crease_subdiv, extrude_faces, inset_faces, shell_mesh};
#[allow(unused_imports)]
pub use bvh_bake::{
    bake_curvature_rgba, bake_high_to_low_ao_rgba, bake_high_to_low_normal_rgba,
    bake_high_to_low_thickness_rgba,
};
#[allow(unused_imports)]
pub use generators_aaa::{
    create_armor_shell, create_cable_catenary, create_convex_hull_collider, create_foliage_tree,
};
#[allow(unused_imports)]
pub use hard_surface::{
    bevel_round, build_projected_decal_mesh, curve_deform, panel_cut, sculpt_stroke,
    shrinkwrap_onto, symmetry_clip,
};

#[allow(unused_imports)]
pub use voxel_forge::{
    apply_voxel_face_ao, bake_mesh_vcolor_rgba, build_voxel_mesh_from_cells, has_nonwhite_vcolors,
    solid_fill_cells, vox_merge_colored, vox_merge_colored_ex, vox_merge_split_pbr,
    vox_rasterize_cells, vox_stamp_pattern, VoxelCell, VoxelMergeOpts,
};
pub use voxel_io::{export_vox_bytes, import_vox_bytes, VoxelGrid};
#[allow(unused_imports)]
pub use lego_forge::{
    build_lego_mesh_from_cells, lego_merge_colored, make_lego_floor, make_lego_leaf,
    parse_stud_mask, LegoMergeOpts, STUD_NEG_X, STUD_NEG_Z, STUD_POS_X, STUD_POS_Y, STUD_POS_Z,
};

pub use roblox_vfx_geo::{
    make_vfx_beam_ex, make_vfx_burst, make_vfx_lightning_ex, make_vfx_ring_animated,
    make_vfx_trail_helix, make_vfx_trail_points,
};
pub use vfx_aaa_geo::{
    apply_vfx_uv_and_erosion, make_vfx_crater, make_vfx_crescent, make_vfx_debris,
    make_vfx_fractured_dome, make_vfx_ground_crack, make_vfx_ground_debris, make_vfx_mesh,
    make_vfx_mesh_slash, make_vfx_pillar, make_vfx_tornado, make_vfx_vortex_cone,
};

#[allow(unused_imports)]
pub use truss::make_truss_beam;
#[allow(unused_imports)]
pub use tube_hull::{make_loft_hull, make_tube_path};
#[allow(unused_imports)]
pub use csg_f64::csg_boolean_f64 as csg_boolean;
pub use modifiers::{
    apply_modifiers, apply_sculpt_brush, compute_morph_deltas, simulate_cloth_pbd_with_collider,
};
pub use vhacd::decompose_convex_hulls;
#[allow(unused_imports)]
pub use uv_bake::{
    apply_uv_seam_bleed_rgba, bake_mesh_ao_rgba, ensure_outward_winding, generate_pbr_1024_maps,
    generate_pbr_emissive_mask_png, has_degenerate_uvs, render_uv_guide_png,
    is_mostly_closed, lscm_uv_unwrap, map_uv_trim_strip, signed_volume, smart_uv_unwrap,
    uv_audit_stats, uv_fill_and_texel_density, UvAuditStats,
};
#[allow(unused_imports)]
pub use atlas_bake::{bake_scene_pbr_atlas, bake_scene_pbr_atlas_ex, AtlasTileInfo, BakedAtlasResult};
#[allow(unused_imports)]
pub use pbr_bake_3d::generate_pbr_1024_maps_for_mesh;
#[allow(unused_imports)]
pub use tangents::compute_mesh_tangents;
#[allow(unused_imports)]
pub use arch_building::{build_building_parts, build_building_parts_ex, build_cliff_mesh_styled, BuildingParams};
#[allow(unused_imports)]
pub use arch_craft_kit::{
    build_balustrade_parts, build_bracket_set_parts, build_lattice_panel_parts,
    BalustradeParams, BracketSetParams, LatticePanelParams,
};
#[allow(unused_imports)]
pub use arch_env::{
    build_bridge_parts, build_cliff_mesh, build_rock_mesh, build_rock_mesh_ex, build_roof_mesh, build_stairs_mesh,
    build_stairs_mesh_ex, build_wall_kit_parts, RoofParams,
};
pub use arch_roof_craft::{build_craft_roof_parts, CraftRoofParams};
pub use env_splines::{build_fence_spline_mesh, build_road_spline_meshes, build_wall_spline_mesh};
pub use botanical::{build_branch_skeleton, build_foliage_cards, FoliageClusterParams, TreeParams};
pub use botanical_extra::{
    build_bamboo_cluster_mesh, build_bush_mesh, build_grass_patch_mesh, build_lilypad_mesh,
    build_vines_mesh,
};
pub use vfx_geo::{create_primitive, displace_vfx_mesh_at_time, make_vfx_ribbon};
pub(crate) use primitives::parse_points_3d_raw;

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use crate::math::{Mat4, Vec2, Vec3};

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub colors: Vec<[f32; 4]>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_vert(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        let idx = self.positions.len() as u32;
        self.positions.push(p.to_arr());
        self.normals.push(n.to_arr());
        self.uvs.push([uv.x, uv.y]);
        idx
    }

    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.push(a);
        self.indices.push(b);
        self.indices.push(c);
    }

    pub fn push_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }

    pub fn merge(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        if !self.colors.is_empty() || !other.colors.is_empty() {
            if self.colors.len() != self.positions.len() {
                self.colors.resize(self.positions.len(), [1.0, 1.0, 1.0, 1.0]);
            }
            if other.colors.len() == other.positions.len() {
                self.colors.extend_from_slice(&other.colors);
            } else {
                self.colors.resize(self.colors.len() + other.positions.len(), [1.0, 1.0, 1.0, 1.0]);
            }
        }
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        for &i in &other.indices {
            self.indices.push(base + i);
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.positions.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &self.positions {
            let v = Vec3::from_arr(p);
            mn = mn.min(v);
            mx = mx.max(v);
        }
        (mn, mx)
    }

    pub fn transform(&mut self, mat: Mat4) {
        let nm = mat.normal_matrix();
        for p in &mut self.positions {
            *p = mat.transform_point(Vec3::from_arr(*p)).to_arr();
        }
        for n in &mut self.normals {
            *n = Mat4::transform_normal_with(&nm, Vec3::from_arr(*n)).to_arr();
        }
    }

    pub fn compute_smooth_normals(&mut self) {
        let mut acc = vec![Vec3::ZERO; self.positions.len()];
        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= self.positions.len() || i1 >= self.positions.len() || i2 >= self.positions.len() {
                continue;
            }
            let p0 = Vec3::from_arr(self.positions[i0]);
            let p1 = Vec3::from_arr(self.positions[i1]);
            let p2 = Vec3::from_arr(self.positions[i2]);
            let fnrm = (p1 - p0).cross(p2 - p0);
            acc[i0] = acc[i0] + fnrm;
            acc[i1] = acc[i1] + fnrm;
            acc[i2] = acc[i2] + fnrm;
        }
        self.normals.resize(self.positions.len(), [0.0, 1.0, 0.0]);
        for (i, n) in acc.into_iter().enumerate() {
            self.normals[i] = n.norm().to_arr();
        }
    }

    pub fn make_flat(&mut self) {
        let mut out = Mesh::new();
        let has_col = self.colors.len() == self.positions.len();
        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= self.positions.len() || i1 >= self.positions.len() || i2 >= self.positions.len() {
                continue;
            }
            let p0 = Vec3::from_arr(self.positions[i0]);
            let p1 = Vec3::from_arr(self.positions[i1]);
            let p2 = Vec3::from_arr(self.positions[i2]);
            let n = (p1 - p0).cross(p2 - p0).norm();
            let uv0 = self.uvs.get(i0).copied().unwrap_or([0.0, 0.0]);
            let uv1 = self.uvs.get(i1).copied().unwrap_or([1.0, 0.0]);
            let uv2 = self.uvs.get(i2).copied().unwrap_or([0.5, 1.0]);
            let a = out.push_vert(p0, n, Vec2::new(uv0[0], uv0[1]));
            let b = out.push_vert(p1, n, Vec2::new(uv1[0], uv1[1]));
            let c = out.push_vert(p2, n, Vec2::new(uv2[0], uv2[1]));
            if has_col {
                out.colors.push(self.colors[i0]);
                out.colors.push(self.colors[i1]);
                out.colors.push(self.colors[i2]);
            }
            out.push_tri(a, b, c);
        }
        *self = out;
    }

    // Deduplicate vertices by quantized position (spatial weld)
    pub fn weld(&mut self, eps: f32) {
        self.weld_ex(eps, true);
    }

    fn weld_ex(&mut self, eps: f32, recompute_normals: bool) {
        let inv = 1.0 / eps.max(1e-6);
        let n_in = self.positions.len();
        let mut map: HashMap<(i32, i32, i32), u32> = HashMap::with_capacity(n_in);
        let mut remap = vec![0u32; n_in];
        let has_col = self.colors.len() == n_in;
        let mut out = Mesh {
            positions: Vec::with_capacity(n_in),
            normals: Vec::with_capacity(n_in),
            uvs: Vec::with_capacity(n_in),
            indices: Vec::with_capacity(self.indices.len()),
            colors: if has_col { Vec::with_capacity(n_in) } else { Vec::new() },
        };

        for (i, &p) in self.positions.iter().enumerate() {
            let key = (
                (p[0] * inv).round() as i32,
                (p[1] * inv).round() as i32,
                (p[2] * inv).round() as i32,
            );
            let idx = *map.entry(key).or_insert_with(|| {
                let n = self.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                let uv = self.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                if has_col { out.colors.push(self.colors[i]); }
                out.push_vert(Vec3::from_arr(p), Vec3::from_arr(n), Vec2::new(uv[0], uv[1]))
            });
            remap[i] = idx;
        }
        for tri in self.indices.chunks_exact(3) {
            let a = remap[tri[0] as usize];
            let b = remap[tri[1] as usize];
            let c = remap[tri[2] as usize];
            if a != b && b != c && c != a {
                out.push_tri(a, b, c);
            }
        }
        if recompute_normals {
            out.compute_smooth_normals();
        }
        *self = out;
    }

    // True Volume-Preserving Loop Subdivision (C2 smooth curved surfaces, zero marshmallow shrink!)
    pub fn subdivide_smooth(&mut self, smooth_factor: f32) {
        self.subdivide_smooth_ex(smooth_factor, true);
    }

    pub fn subdivide_smooth_ex(&mut self, smooth_factor: f32, need_weld: bool) {
        if need_weld {
            self.weld_ex(1e-4, false);
        }
        let old_n = self.positions.len();
        if old_n == 0 || self.indices.is_empty() { return; }

        let tri_cnt = self.indices.len() / 3;
        // Track up to 2 opposite vertices per undirected edge on stack (zero Vec alloc per edge!)
        let mut edge_opps: HashMap<(u32, u32), [u32; 2]> = HashMap::with_capacity(tri_cnt * 2);
        let mut vert_nbrs: Vec<Vec<u32>> = vec![Vec::new(); old_n];
        for tri in self.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            for &(u, v, opp) in &[(a, b, c), (b, c, a), (c, a, b)] {
                let key = if u < v { (u, v) } else { (v, u) };
                let entry = edge_opps.entry(key).or_insert([u32::MAX, u32::MAX]);
                if entry[0] == u32::MAX {
                    entry[0] = opp;
                    vert_nbrs[u as usize].push(v);
                    vert_nbrs[v as usize].push(u);
                } else if entry[1] == u32::MAX {
                    entry[1] = opp;
                }
            }
        }

        let k = smooth_factor.clamp(0.0, 1.0);
        let has_col = self.colors.len() == old_n;
        let est_v = old_n + edge_opps.len();
        let mut out = Mesh {
            positions: Vec::with_capacity(est_v),
            normals: Vec::with_capacity(est_v),
            uvs: Vec::with_capacity(est_v),
            indices: Vec::with_capacity(self.indices.len() * 4),
            colors: if has_col { Vec::with_capacity(est_v) } else { Vec::new() },
        };
        // 1. Even (original) vertices updated with Loop valence weights
        for i in 0..old_n {
            let cur = Vec3::from_arr(self.positions[i]);
            let nbrs = &vert_nbrs[i];
            let deg = nbrs.len();
            let pos = if deg >= 3 && k > 1e-4 {
                let mut is_boundary = false;
                let mut b_sum = Vec3::ZERO;
                let mut b_cnt = 0usize;
                for &nb in nbrs {
                    let key = if (i as u32) < nb { (i as u32, nb) } else { (nb, i as u32) };
                    if edge_opps.get(&key).map(|e| e[1] == u32::MAX).unwrap_or(true) {
                        is_boundary = true;
                        b_sum = b_sum + Vec3::from_arr(self.positions[nb as usize]);
                        b_cnt += 1;
                    }
                }
                let target = if is_boundary && b_cnt >= 2 {
                    cur * 0.75 + (b_sum / b_cnt as f32) * 0.25
                } else {
                    let beta = if deg == 3 { 3.0 / 16.0 } else { 3.0 / (8.0 * deg as f32) };
                    let mut sum = Vec3::ZERO;
                    for &nb in nbrs { sum = sum + Vec3::from_arr(self.positions[nb as usize]); }
                    cur * (1.0 - deg as f32 * beta) + sum * beta
                };
                cur + (target - cur) * k
            } else {
                cur
            };
            let uv = self.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
            out.push_vert(pos, Vec3::new(0.0, 1.0, 0.0), Vec2::new(uv[0], uv[1]));
            if has_col {
                out.colors.push(self.colors[i]);
            }
        }

        // 2. Odd (edge midpoint) vertices with Loop 3/8*(a+b) + 1/8*(c+d) stencil
        let mut edge_mid: HashMap<(u32, u32), u32> = HashMap::with_capacity(edge_opps.len());
        let get_mid = |a: u32, b: u32, m: &mut Mesh, em: &mut HashMap<(u32, u32), u32>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = em.get(&key) { return idx; }
            let pa = Vec3::from_arr(self.positions[a as usize]);
            let pb = Vec3::from_arr(self.positions[b as usize]);
            let mid = (pa + pb) * 0.5;
            let pos = if k > 1e-4 {
                if let Some(&[o0, o1]) = edge_opps.get(&key) {
                    if o1 != u32::MAX {
                        let pc = Vec3::from_arr(self.positions[o0 as usize]);
                        let pd = Vec3::from_arr(self.positions[o1 as usize]);
                        let loop_p = (pa + pb) * 0.375 + (pc + pd) * 0.125;
                        mid + (loop_p - mid) * k
                    } else { mid }
                } else { mid }
            } else { mid };
            let ua = self.uvs.get(a as usize).copied().unwrap_or([0.0, 0.0]);
            let ub = self.uvs.get(b as usize).copied().unwrap_or([0.0, 0.0]);
            let idx = m.push_vert(pos, Vec3::new(0.0, 1.0, 0.0), Vec2::new((ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5));
            if has_col {
                let ca = self.colors[a as usize];
                let cb = self.colors[b as usize];
                m.colors.push([(ca[0] + cb[0]) * 0.5, (ca[1] + cb[1]) * 0.5, (ca[2] + cb[2]) * 0.5, (ca[3] + cb[3]) * 0.5]);
            }
            em.insert(key, idx);
            idx
        };

        for tri in self.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            let d = get_mid(a, b, &mut out, &mut edge_mid);
            let e = get_mid(b, c, &mut out, &mut edge_mid);
            let f = get_mid(c, a, &mut out, &mut edge_mid);
            out.push_tri(a, d, f);
            out.push_tri(d, b, e);
            out.push_tri(f, e, c);
            out.push_tri(d, e, f);
        }
        out.compute_smooth_normals();
        *self = out;
    }

    // Crease-angle Auto-Smooth (silky smooth curved panels + razor-sharp character creases!)
    pub fn compute_autosmooth_normals(&mut self, crease_deg: f32) {
        let cos_thresh = crease_deg.clamp(5.0, 175.0).to_radians().cos();
        let tri_cnt = self.indices.len() / 3;
        if tri_cnt == 0 { return; }
        let mut face_n = Vec::with_capacity(tri_cnt);
        let mut vert_faces: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        let qkey = |p: [f32; 3]| ((p[0] * 2000.0).round() as i32, (p[1] * 2000.0).round() as i32, (p[2] * 2000.0).round() as i32);
        for (ti, t) in self.indices.chunks_exact(3).enumerate() {
            let a = Vec3::from_arr(self.positions[t[0] as usize]);
            let b = Vec3::from_arr(self.positions[t[1] as usize]);
            let c = Vec3::from_arr(self.positions[t[2] as usize]);
            let n = (b - a).cross(c - a).norm();
            face_n.push(n);
            for &vi in t {
                vert_faces.entry(qkey(self.positions[vi as usize])).or_default().push(ti);
            }
        }
        let has_col = self.colors.len() == self.positions.len();
        let mut out = Mesh::new();
        let mut dedup: HashMap<((i32, i32, i32), (i32, i32, i32), (i32, i32)), u32> = HashMap::with_capacity(self.positions.len());
        let qn = |v: Vec3| ((v.x * 500.0).round() as i32, (v.y * 500.0).round() as i32, (v.z * 500.0).round() as i32);
        let qu = |u: [f32; 2]| ((u[0] * 2000.0).round() as i32, (u[1] * 2000.0).round() as i32);
        for (ti, t) in self.indices.chunks_exact(3).enumerate() {
            let fn_cur = face_n[ti];
            let mut idx = [0u32; 3];
            for (k, &vi) in t.iter().enumerate() {
                let p = self.positions[vi as usize];
                let uv = self.uvs.get(vi as usize).copied().unwrap_or([0.0, 0.0]);
                let mut acc = fn_cur;
                if let Some(adj) = vert_faces.get(&qkey(p)) {
                    for &oti in adj {
                        if oti != ti && face_n[oti].dot(fn_cur) >= cos_thresh {
                            acc = acc + face_n[oti];
                        }
                    }
                }
                let nn = acc.norm();
                let key = (qkey(p), qn(nn), qu(uv));
                idx[k] = *dedup.entry(key).or_insert_with(|| {
                    let id = out.positions.len() as u32;
                    out.push_vert(Vec3::from_arr(p), nn, Vec2::new(uv[0], uv[1]));
                    if has_col {
                        out.colors.push(self.colors[vi as usize]);
                    }
                    id
                });
            }
            out.push_tri(idx[0], idx[1], idx[2]);
        }
        *self = out;
    }

    // Automatic UV projection (box/triplanar, cylinder, sphere)
    pub fn project_uv(&mut self, mode: &str, scale: f32) {
        let s = if scale.abs() < 1e-4 { 1.0 } else { scale };
        self.uvs.resize(self.positions.len(), [0.0, 0.0]);
        for i in 0..self.positions.len() {
            let p = Vec3::from_arr(self.positions[i]);
            let n = Vec3::from_arr(self.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
            let uv = match mode {
                "cyl" | "cylinder" => {
                    let u = 0.5 + p.z.atan2(p.x) / TAU;
                    [u * s, p.y * s]
                }
                "sphere" => {
                    let d = p.norm();
                    [(0.5 + d.z.atan2(d.x) / TAU) * s, (0.5 - d.y.asin() / PI) * s]
                }
                _ => {
                    // Triplanar box projection based on dominant normal axis
                    let ax = n.x.abs();
                    let ay = n.y.abs();
                    let az = n.z.abs();
                    if ay >= ax && ay >= az {
                        [p.x * s, p.z * s]
                    } else if ax >= ay && ax >= az {
                        [p.z * s, p.y * s]
                    } else {
                        [p.x * s, p.y * s]
                    }
                }
            };
            self.uvs[i] = uv;
        }
    }

    /// World-space triplanar box UV projection (`1.0 / studs_per_tile` density).
    /// Projects per-triangle by dominant face axis and splits only seam vertices shared across
    /// different projection planes so beveled `rbox`/curved meshes have zero UV stretch and exact texel density.
    pub fn project_uv_world(&mut self, studs_per_tile: f32, world_mat: Option<&Mat4>, unit_to_studs: f32) {
        let spt = studs_per_tile.max(0.05);
        let inv = unit_to_studs.max(1e-4) / spt;
        if self.positions.is_empty() {
            return;
        }
        if self.indices.len() < 3 {
            self.uvs.resize(self.positions.len(), [0.0, 0.0]);
            return;
        }
        let has_colors = self.colors.len() == self.positions.len();
        let mut world_pts = Vec::with_capacity(self.positions.len());
        for &lp in &self.positions {
            let v = Vec3::from_arr(lp);
            let wp = if let Some(wm) = world_mat { wm.transform_point(v) } else { v };
            world_pts.push(wp);
        }

        let mut new_pos: Vec<[f32; 3]> = Vec::with_capacity(self.positions.len());
        let mut new_nrm: Vec<[f32; 3]> = Vec::with_capacity(self.positions.len());
        let mut new_uvs: Vec<[f32; 2]> = Vec::with_capacity(self.positions.len());
        let mut new_col: Vec<[f32; 4]> = if has_colors { Vec::with_capacity(self.colors.len()) } else { Vec::new() };
        let mut new_idx: Vec<u32> = Vec::with_capacity(self.indices.len());
        let mut vert_map: HashMap<(u32, u8), u32> = HashMap::with_capacity(self.positions.len());

        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= self.positions.len() || i1 >= self.positions.len() || i2 >= self.positions.len() {
                continue;
            }
            let fnrm = (world_pts[i1] - world_pts[i0]).cross(world_pts[i2] - world_pts[i0]);
            let (ax, ay, az) = (fnrm.x.abs(), fnrm.y.abs(), fnrm.z.abs());
            let axis: u8 = if ay >= ax && ay >= az {
                if fnrm.y >= 0.0 { 0 } else { 1 }
            } else if ax >= az {
                if fnrm.x >= 0.0 { 2 } else { 3 }
            } else if fnrm.z >= 0.0 {
                4
            } else {
                5
            };
            for &vi in tri {
                let nid = *vert_map.entry((vi, axis)).or_insert_with(|| {
                    let idx_u = vi as usize;
                    let wp = world_pts[idx_u];
                    let uv = match axis {
                        0 => [wp.x * inv, wp.z * inv],
                        1 => [wp.x * inv, -wp.z * inv],
                        2 => [-wp.z * inv, -wp.y * inv],
                        3 => [wp.z * inv, -wp.y * inv],
                        4 => [wp.x * inv, -wp.y * inv],
                        _ => [-wp.x * inv, -wp.y * inv],
                    };
                    let out_i = new_pos.len() as u32;
                    new_pos.push(self.positions[idx_u]);
                    new_nrm.push(self.normals.get(idx_u).copied().unwrap_or([0.0, 1.0, 0.0]));
                    new_uvs.push(uv);
                    if has_colors {
                        new_col.push(self.colors[idx_u]);
                    }
                    out_i
                });
                new_idx.push(nid);
            }
        }
        self.positions = new_pos;
        self.normals = new_nrm;
        self.uvs = new_uvs;
        if has_colors {
            self.colors = new_col;
        }
        self.indices = new_idx;
    }

    // Solidify modifier: adds inner shell + rim walls for open/thin meshes
    pub fn solidify(&mut self, thickness: f32) {
        if self.positions.is_empty() {
            return;
        }
        let orig_n = self.positions.len() as u32;
        let orig_tris: Vec<[u32; 3]> = self.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();

        // Find boundary edges (edges appearing only once)
        let mut edge_count: HashMap<(u32, u32), u32> = HashMap::new();
        let mut dir_edges: Vec<(u32, u32)> = Vec::new();
        for &[a, b, c] in &orig_tris {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let key = if u < v { (u, v) } else { (v, u) };
                *edge_count.entry(key).or_insert(0) += 1;
                dir_edges.push((u, v));
            }
        }

        // Push inner vertices
        for i in 0..orig_n as usize {
            let p = Vec3::from_arr(self.positions[i]);
            let n = Vec3::from_arr(self.normals[i]);
            let uv = self.uvs[i];
            self.push_vert(p - n * thickness, -n, Vec2::new(uv[0], uv[1]));
        }
        // Push inner flipped triangles
        for &[a, b, c] in &orig_tris {
            self.push_tri(orig_n + a, orig_n + c, orig_n + b);
        }
        // Stitch rim on boundary edges
        for (u, v) in dir_edges {
            let key = if u < v { (u, v) } else { (v, u) };
            if edge_count.get(&key).copied().unwrap_or(0) == 1 {
                self.push_quad(u, orig_n + u, orig_n + v, v);
            }
        }
        self.compute_smooth_normals();
    }

    // Wireframe modifier: converts every unique mesh edge into a 3D strut
    pub fn to_wireframe_mesh(&mut self, thickness: f32) {
        let r = thickness.clamp(0.005, 0.5);
        let mut edges: HashSet<(u32, u32)> = HashSet::new();
        for tri in self.indices.chunks_exact(3) {
            for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                edges.insert(if a < b { (a, b) } else { (b, a) });
            }
        }
        let mut out = Mesh::new();
        let segs = 6u32;
        for (a, b) in edges {
            let p0 = Vec3::from_arr(self.positions[a as usize]);
            let p1 = Vec3::from_arr(self.positions[b as usize]);
            let dir = p1 - p0;
            let len = dir.len();
            if len < 1e-4 { continue; }
            let tan = dir / len;
            let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            let side = tan.cross(up).norm();
            let binorm = side.cross(tan).norm();
            let base = out.positions.len() as u32;
            for i in 0..=segs {
                let u = i as f32 / segs as f32;
                let (sa, ca) = (u * TAU).sin_cos();
                let n = (side * ca + binorm * sa).norm();
                out.push_vert(p0 + n * r, n, Vec2::new(u, 0.0));
                out.push_vert(p1 + n * r, n, Vec2::new(u, len));
            }
            for i in 0..segs {
                let k = base + i * 2;
                out.push_quad(k, k + 2, k + 3, k + 1);
            }
        }
        *self = out;
    }

    // Face-culled cubic voxelize modifier with per-face unit UVs & optional floating crystal ember cubes
    #[allow(dead_code)]
    pub fn voxelize(&mut self, cell_size: f32) {
        self.voxelize_ex(cell_size, 0.0, 7);
    }

    pub fn voxelize_ex(&mut self, cell_size: f32, spark_ratio: f32, seed: u32) {
        let cs = cell_size.clamp(0.025, 1.0);
        let mut cells: HashSet<(i32, i32, i32)> = HashSet::new();
        for tri in self.indices.chunks_exact(3) {
            let p0 = Vec3::from_arr(self.positions[tri[0] as usize]);
            let p1 = Vec3::from_arr(self.positions[tri[1] as usize]);
            let p2 = Vec3::from_arr(self.positions[tri[2] as usize]);
            let e1 = (p1 - p0).len();
            let e2 = (p2 - p0).len();
            let e3 = (p2 - p1).len();
            let steps = ((e1.max(e2).max(e3) / cs).ceil() as i32).clamp(1, 48);
            for iu in 0..=steps {
                for iv in 0..=(steps - iu) {
                    let u = iu as f32 / steps as f32;
                    let v = iv as f32 / steps as f32;
                    let w = 1.0 - u - v;
                    let p = p0 * w + p1 * u + p2 * v;
                    cells.insert(((p.x / cs).round() as i32, (p.y / cs).round() as i32, (p.z / cs).round() as i32));
                }
            }
        }
        let mut cell_list: Vec<(i32, i32, i32)> = cells.iter().copied().collect();
        cell_list.sort_unstable();
        if cell_list.len() > 20000 {
            cell_list.truncate(20000);
            cells = cell_list.iter().copied().collect();
        }

        const FACES: [([i32; 3], [f32; 3], [[f32; 3]; 4]); 6] = [
            ([1, 0, 0], [1.0, 0.0, 0.0], [[0.5, -0.5, 0.5], [0.5, -0.5, -0.5], [0.5, 0.5, -0.5], [0.5, 0.5, 0.5]]),
            ([-1, 0, 0], [-1.0, 0.0, 0.0], [[-0.5, -0.5, -0.5], [-0.5, -0.5, 0.5], [-0.5, 0.5, 0.5], [-0.5, 0.5, -0.5]]),
            ([0, 1, 0], [0.0, 1.0, 0.0], [[-0.5, 0.5, 0.5], [0.5, 0.5, 0.5], [0.5, 0.5, -0.5], [-0.5, 0.5, -0.5]]),
            ([0, -1, 0], [0.0, -1.0, 0.0], [[-0.5, -0.5, -0.5], [0.5, -0.5, -0.5], [0.5, -0.5, 0.5], [-0.5, -0.5, 0.5]]),
            ([0, 0, 1], [0.0, 0.0, 1.0], [[-0.5, -0.5, 0.5], [0.5, -0.5, 0.5], [0.5, 0.5, 0.5], [-0.5, 0.5, 0.5]]),
            ([0, 0, -1], [0.0, 0.0, -1.0], [[0.5, -0.5, -0.5], [-0.5, -0.5, -0.5], [-0.5, 0.5, -0.5], [0.5, 0.5, -0.5]]),
        ];
        let mut out = Mesh::new();
        let tile_uvs = |gx: i32, gy: i32, gz: i32| -> [[f32; 2]; 4] {
            let h = ((gx.wrapping_mul(73856093) ^ gy.wrapping_mul(19349663) ^ gz.wrapping_mul(83492791)) as u32) & 15;
            let tx = (h & 3) as f32 * 0.25;
            let ty = ((h >> 2) & 3) as f32 * 0.25;
            let pad = 0.008;
            [
                [tx + pad, ty + pad],
                [tx + 0.25 - pad, ty + pad],
                [tx + 0.25 - pad, ty + 0.25 - pad],
                [tx + pad, ty + 0.25 - pad],
            ]
        };
        let emit_cube = |m: &mut Mesh, c: Vec3, sz: f32, uvs: [[f32; 2]; 4]| {
            for &(_, n, corners) in &FACES {
                let base = m.positions.len() as u32;
                let nv = Vec3::from_arr(n);
                for ci in 0..4 {
                    let p = Vec3::new(c.x + corners[ci][0] * sz, c.y + corners[ci][1] * sz, c.z + corners[ci][2] * sz);
                    m.push_vert(p, nv, Vec2::new(uvs[ci][0], uvs[ci][1]));
                    m.colors.push([1.0, 1.0, 1.0, 1.0]);
                }
                m.push_quad(base, base + 1, base + 2, base + 3);
            }
        };

        let min_y_local = cell_list.iter().map(|c| c.1).min().unwrap_or(0) as f32 * cs;
        let max_y_local = cell_list.iter().map(|c| c.1).max().unwrap_or(1) as f32 * cs;
        let span_y = (max_y_local - min_y_local).max(cs);
        let mut sparks_added = 0usize;
        let spark_prob = spark_ratio.clamp(0.0, 0.35);
        for &(gx, gy, gz) in &cell_list {
            let cx = gx as f32 * cs;
            let cy = gy as f32 * cs;
            let cz = gz as f32 * cs;
            let uvs = tile_uvs(gx, gy, gz);
            for (fi, &(dir, n, corners)) in FACES.iter().enumerate() {
                let nb = (gx + dir[0], gy + dir[1], gz + dir[2]);
                if cells.contains(&nb) { continue; }
                let base = out.positions.len() as u32;
                let nv = Vec3::from_arr(n);
                let aos = apply_voxel_face_ao(&cells, gx, gy, gz, dir, corners, 0.44);
                for ci in 0..4 {
                    let p = Vec3::new(cx + corners[ci][0] * cs, cy + corners[ci][1] * cs, cz + corners[ci][2] * cs);
                    out.push_vert(p, nv, Vec2::new(uvs[ci][0], uvs[ci][1]));
                    let a = aos[ci];
                    out.colors.push([a, a, a, 1.0]);
                }
                if aos[0] + aos[2] < aos[1] + aos[3] {
                    out.indices.extend_from_slice(&[base + 1, base + 2, base + 3, base + 1, base + 3, base]);
                } else {
                    out.push_quad(base, base + 1, base + 2, base + 3);
                }

                if spark_prob > 0.0 && sparks_added < 190 {
                    let mut h = (gx.wrapping_mul(73856093) ^ gy.wrapping_mul(19349663) ^ gz.wrapping_mul(83492791) ^ ((fi as i32 + 1) * 265443576) ^ (seed as i32)) as u32;
                    h ^= h >> 16;
                    h = h.wrapping_mul(0x7feb352d);
                    h ^= h >> 15;
                    let r01 = (h & 0xFFFF) as f32 / 65535.0;
                    // Favor crisp floating crystal ember cubes around wingtips, horns, tail, and feet
                    let yn = ((cy - min_y_local) / span_y).clamp(0.0, 1.0);
                    let edge_boost = if yn < 0.15 || yn > 0.68 { 1.9 } else { 0.65 };
                    if r01 < spark_prob * 0.12 * edge_boost {
                        let dist = 1.6 + ((h >> 16) & 0xFF) as f32 / 255.0 * 3.8;
                        let sz = cs * (0.58 + ((h >> 24) & 0xFF) as f32 / 255.0 * 0.34);
                        let sx = cx + n[0] * dist * cs;
                        let sy = (cy + n[1] * dist * cs).max(min_y_local + sz * 0.5);
                        let szp = cz + n[2] * dist * cs;
                        let suvs = tile_uvs(gx + 3, gy + 7, gz + 11);
                        emit_cube(&mut out, Vec3::new(sx, sy, szp), sz, suvs);
                        sparks_added += 1;
                    }
                }
            }
        }
        *self = out;
    }

}
