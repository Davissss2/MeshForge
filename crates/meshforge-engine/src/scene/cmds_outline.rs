// DSL Command & Export Helper for Inverted-Hull Cel-Outline Meshes:
// `outline_hull <src|pat|all> [out_id] t=0.045 [m=Outline] [c=#0c0a12] [exclude=pat1,pat2] [smooth_normals=1] [merge=1]`

use std::sync::Arc;

use crate::math::Mat4;
use crate::mesh::{
    build_inverted_outline_hull, flip_normals, is_mostly_closed, signed_volume, Mesh,
};
use crate::rig::SkinWeights;

use super::types::MaterialDef;
use super::{SceneEngine, SceneObject};

#[inline]
fn mat4_det3(m: &Mat4) -> f32 {
    m.m[0] * (m.m[5] * m.m[10] - m.m[6] * m.m[9])
        - m.m[4] * (m.m[1] * m.m[10] - m.m[2] * m.m[9])
        + m.m[8] * (m.m[1] * m.m[6] - m.m[2] * m.m[5])
}

#[inline]
fn parse_bool_flag(v: &str, default: bool) -> bool {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => default,
    }
}

fn ensure_outline_material(engine: &mut SceneEngine, mat_name: &str, color_override: Option<&str>) {
    if !engine.state.materials.contains_key(mat_name) {
        let mut md = MaterialDef::default_mat(mat_name);
        md.color = color_override.unwrap_or("#0c0a12").to_string();
        md.roughness = 0.92;
        md.metallic = 0.0;
        md.shade = "unlit".to_string();
        engine.state.materials.insert(mat_name.to_string(), md);
    } else if let Some(c) = color_override {
        if let Some(md) = engine.state.materials.get_mut(mat_name) {
            md.color = c.to_string();
        }
    }
}

impl SceneEngine {
    fn insert_outline_object(
        &mut self,
        out_id: String,
        mesh: Mesh,
        mat_name: String,
        pos: [f32; 3],
        rot: [f32; 3],
        scale: [f32; 3],
        parent: Option<String>,
        rig_attach: Option<String>,
        rig_skin: Option<(String, SkinWeights)>,
    ) {
        let key = format!("outline_{}_{}", out_id, self.custom_counter);
        self.custom_counter += 1;
        self.custom_meshes.insert(key.clone(), Arc::new(mesh));
        self.state.objects.retain(|o| o.id != out_id);
        self.state.objects.push(SceneObject {
            id: out_id.clone(),
            kind: "custom".into(),
            params: vec![key],
            pos,
            rot,
            scale,
            material: mat_name,
            parent,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
            inverted_hull: true,
        });
        if let Some((rig_id, sw)) = rig_skin {
            if let Some(rig) = self.state.rigs.get_mut(&rig_id) {
                if !rig.bindings.iter().any(|b| b == &out_id) {
                    rig.bindings.push(out_id.clone());
                }
            }
            self.custom_skin_weights.insert(out_id, Arc::new(sw));
        }
        self.state.version += 1;
    }

    /// Build and insert one inverted-hull outline mesh for a non-empty list of source objects.
    fn build_and_insert_outline_group(
        &mut self,
        sources: &[SceneObject],
        out_id: String,
        thickness: f32,
        mat_name: String,
        smooth_normals: bool,
    ) -> Result<usize, String> {
        // Determine if any source object is skinned to a rig
        let mut target_rig_id: Option<String> = None;
        let mut single_rig_consistent = true;
        for src in sources {
            if let Some(rig) = self.find_rig_for_obj(&src.id) {
                match &target_rig_id {
                    None => target_rig_id = Some(rig.id.clone()),
                    Some(existing) if existing == &rig.id => {}
                    Some(_) => single_rig_consistent = false,
                }
            }
        }
        let target_rig = if single_rig_consistent {
            target_rig_id.as_ref().and_then(|rid| self.state.rigs.get(rid).cloned())
        } else {
            None
        };

        let mut combined_world = Mesh::new();
        let mut merged_joints: Vec<[u16; 4]> = Vec::new();
        let mut merged_weights: Vec<[f32; 4]> = Vec::new();
        let mut single_local_info: Option<(Mat4, [f32; 3], [f32; 3], [f32; 3], Option<String>, Option<String>)> = None;

        for src in sources {
            let src_mesh = self.get_object_mesh(src);
            if src_mesh.positions.is_empty() || src_mesh.indices.len() < 3 {
                continue;
            }
            let rest_wm = self.rest_world_matrix(&src.id);
            let det3 = mat4_det3(&rest_wm);

            let mut world_m = (*src_mesh).clone();
            world_m.transform(rest_wm);
            if det3 < 0.0 {
                flip_normals(&mut world_m);
            }
            if is_mostly_closed(&world_m) && signed_volume(&world_m) < -1e-6 {
                flip_normals(&mut world_m);
            }

            if let Some(ref rig) = target_rig {
                let sw = self.get_skin_weights(src, &src_mesh, rest_wm, rig);
                merged_joints.extend_from_slice(&sw.joints);
                merged_weights.extend_from_slice(&sw.weights);
            }

            let v_base = combined_world.positions.len() as u32;
            combined_world.positions.extend_from_slice(&world_m.positions);
            combined_world.normals.extend_from_slice(&world_m.normals);
            if world_m.uvs.len() == world_m.positions.len() {
                combined_world.uvs.extend_from_slice(&world_m.uvs);
            } else {
                combined_world
                    .uvs
                    .resize(combined_world.positions.len(), [0.0, 0.0]);
            }
            for &idx in &world_m.indices {
                combined_world.indices.push(v_base + idx);
            }

            if sources.len() == 1
                && target_rig.is_none()
                && det3 > 1e-6
                && (src.parent.is_some() || src.rig_attach.is_some())
            {
                single_local_info = Some((
                    rest_wm,
                    src.pos,
                    src.rot,
                    src.scale,
                    src.parent.clone(),
                    src.rig_attach.clone(),
                ));
            }
        }

        if combined_world.positions.is_empty() || combined_world.indices.len() < 3 {
            return Err("outline_hull: source objects have no triangles".into());
        }

        let mut hull = build_inverted_outline_hull(&combined_world, thickness, smooth_normals);
        let tri_count = hull.indices.len() / 3;

        let rig_skin = if let Some(ref rig) = target_rig {
            if merged_joints.len() == hull.positions.len() {
                Some((
                    rig.id.clone(),
                    SkinWeights {
                        joints: merged_joints,
                        weights: merged_weights,
                        bone_heads: rig.bones.iter().map(|b| b.head).collect(),
                    },
                ))
            } else {
                None
            }
        } else {
            None
        };

        if let Some((rest_wm, pos, rot, scale, parent, rig_attach)) = single_local_info {
            let inv_wm = rest_wm.inverse();
            hull.transform(inv_wm);
            self.insert_outline_object(out_id, hull, mat_name, pos, rot, scale, parent, rig_attach, None);
        } else {
            self.insert_outline_object(
                out_id,
                hull,
                mat_name,
                [0.0; 3],
                [0.0; 3],
                [1.0; 3],
                None,
                None,
                rig_skin,
            );
        }

        Ok(tri_count)
    }

    /// DSL command:
    /// `outline_hull <src|pat|all> [out_id] t=0.045 [m=Outline] [c=#0c0a12] [exclude=pat1,pat2] [smooth_normals=1] [merge=1]`
    pub(super) fn cmd_outline_hull(&mut self, args: &[String]) -> Result<(), String> {
        let Some(src_pat) = args.first() else {
            return Err("usage: outline_hull <src|pat|all> [out_id] t=0.045 [m=Outline] [exclude=pat1,pat2] [smooth_normals=1] [merge=1]".into());
        };

        let mut out_id_opt: Option<String> = None;
        let mut thickness = 0.045f32;
        let mut mat_name = "Outline".to_string();
        let mut color_override: Option<String> = None;
        let mut excludes: Vec<String> = Vec::new();
        let mut smooth_normals = true;
        let mut merge = true;

        for (i, tok) in args[1..].iter().enumerate() {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "t" | "thick" | "thickness" | "w" | "width" => {
                        thickness = v.parse::<f32>().unwrap_or(0.045);
                    }
                    "m" | "mat" | "material" => mat_name = v.to_string(),
                    "c" | "color" => color_override = Some(v.to_string()),
                    "exclude" | "excl" => {
                        for p in v.split(',') {
                            let pt = p.trim();
                            if !pt.is_empty() {
                                excludes.push(pt.to_string());
                            }
                        }
                    }
                    "smooth_normals" | "smooth" | "weld" => {
                        smooth_normals = parse_bool_flag(v, true);
                    }
                    "merge" => merge = parse_bool_flag(v, true),
                    "out" | "id" => out_id_opt = Some(v.to_string()),
                    _ => {}
                }
            } else if i == 0 {
                if let Ok(v) = tok.parse::<f32>() {
                    thickness = v;
                } else {
                    out_id_opt = Some(tok.clone());
                }
            } else if let Ok(v) = tok.parse::<f32>() {
                thickness = v;
            }
        }

        if thickness.abs() < 1e-6 {
            return Err("outline_hull: thickness 't' must be non-zero".into());
        }

        let is_wildcard = src_pat == "all" || src_pat == "*" || src_pat.contains('*') || src_pat.contains('?');
        let raw_indices = self.matching_indices(src_pat);
        let mut sources: Vec<SceneObject> = Vec::new();
        for oi in raw_indices {
            let o = &self.state.objects[oi];
            if o.is_ref || o.is_local_helper() || o.inverted_hull || o.id.starts_with("UCX_") {
                continue;
            }
            if is_wildcard && !o.visible {
                continue;
            }
            if out_id_opt.as_deref() == Some(o.id.as_str()) {
                continue;
            }
            if excludes.iter().any(|ex| super::cmds_ai::matches_wildcard(&o.id, ex)) {
                continue;
            }
            sources.push(o.clone());
        }

        if sources.is_empty() {
            return Err(format!("outline_hull target '{}' matched no eligible objects", src_pat));
        }

        ensure_outline_material(self, &mat_name, color_override.as_deref());

        if merge {
            let out_id = out_id_opt.unwrap_or_else(|| {
                if sources.len() == 1 {
                    format!("{}_Outline", sources[0].id)
                } else {
                    "Outline_Hull".to_string()
                }
            });
            self.build_and_insert_outline_group(&sources, out_id, thickness, mat_name, smooth_normals)?;
        } else {
            for src in &sources {
                let out_id = match (&out_id_opt, sources.len()) {
                    (Some(explicit), 1) => explicit.clone(),
                    (Some(prefix), _) => format!("{}_{}", prefix, src.id),
                    (None, _) => format!("{}_Outline", src.id),
                };
                self.build_and_insert_outline_group(
                    std::slice::from_ref(src),
                    out_id,
                    thickness,
                    mat_name.clone(),
                    smooth_normals,
                )?;
            }
        }

        Ok(())
    }

    /// Auto-emit inverted-hull `*_Outline` meshes for export (`--emit-outline-hull [t|auto]`).
    ///
    /// - `override_thickness = None`: emit only for visible opaque objects whose material sets
    ///   `outline > 0.0005`, using each material's `outline` width and `outline_color`.
    /// - `override_thickness = Some(t)`: emit for all eligible visible opaque objects, preferring
    ///   `mat.outline` when `> 0.0005` else `t`.
    pub fn emit_outline_hulls_for_export(&mut self, override_thickness: Option<f32>) -> usize {
        let existing_ids: std::collections::HashSet<String> = self
            .state
            .objects
            .iter()
            .map(|o| o.id.clone())
            .collect();
        let candidates: Vec<(SceneObject, f32, String)> = self
            .state
            .objects
            .iter()
            .filter_map(|o| {
                if !o.visible || o.is_ref || o.is_local_helper() || o.inverted_hull || o.id.starts_with("UCX_") {
                    return None;
                }
                let mat = self.state.materials.get(&o.material);
                let is_fx_mat = mat
                    .map(|m| m.blend != "opaque" || m.opacity < 0.99 || m.vfx.is_some())
                    .unwrap_or(false);
                if is_fx_mat {
                    return None;
                }
                let mat_outline = mat.map(|m| m.outline).unwrap_or(0.0);
                let eff_t = if mat_outline > 0.0005 {
                    mat_outline
                } else if let Some(t) = override_thickness {
                    t
                } else {
                    return None;
                };
                if eff_t <= 1e-5 {
                    return None;
                }
                let out_id = format!("{}_Outline", o.id);
                if existing_ids.contains(&out_id) {
                    return None;
                }
                let col = mat
                    .and_then(|m| m.outline_color.clone())
                    .unwrap_or_else(|| "#0c0a12".to_string());
                Some((o.clone(), eff_t, col))
            })
            .collect();

        let mut emitted = 0usize;
        for (src, eff_t, col) in candidates {
            let mat_name = if col.eq_ignore_ascii_case("#0c0a12") {
                "Outline".to_string()
            } else {
                let clean: String = col.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                format!("Outline_{}", clean)
            };
            ensure_outline_material(self, &mat_name, Some(&col));
            let out_id = format!("{}_Outline", src.id);
            if self
                .build_and_insert_outline_group(std::slice::from_ref(&src), out_id, eff_t, mat_name, true)
                .is_ok()
            {
                emitted += 1;
            }
        }
        emitted
    }
}
