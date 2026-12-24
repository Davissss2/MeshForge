// Local Reusable Asset Library (`save_asset` / `use_asset` / `query library`)
// Saves audited 3D models, trees, rocks, weapons, VFX meshes & flipbooks alongside their
// already-resolved Open Cloud AssetIds (MeshId, ColorMap, NormalMap, RoughnessMap, MetalnessMap, FlipbookId, AudioId).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::export::{export_glb_ex, GlbExportOptions};
use crate::mesh::import_glb_scene;

use super::eval::{parse_scale3, parse_vec3};
use super::types::{MaterialDef, SceneObject};
use super::SceneEngine;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedAssetRecord {
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub units: String,
    #[serde(default)]
    pub dsl: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glb_file: Option<String>,
    #[serde(default)]
    pub materials: Vec<MaterialDef>,
    #[serde(default)]
    pub objects: Vec<SceneObject>,
    #[serde(default)]
    pub assets: HashMap<String, String>,
}

fn sanitize_asset_name(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() { "asset".into() } else { trimmed.to_string() }
}

pub fn default_library_dir(base_dir: Option<&Path>, explicit: Option<&str>) -> PathBuf {
    if let Some(d) = explicit.filter(|s| !s.trim().is_empty()) {
        return PathBuf::from(d);
    }
    if let Ok(env_dir) = std::env::var("MESHFORGE_LIBRARY_DIR") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir);
        }
    }
    if let Some(b) = base_dir {
        b.join(".meshforge_library")
    } else {
        PathBuf::from(".meshforge_library")
    }
}

pub fn list_library_assets_json(lib_dir: &Path, tag_filter: Option<&str>) -> Value {
    let mut items: Vec<Value> = Vec::new();
    if let Ok(rd) = fs::read_dir(lib_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()) != Some("json") { continue; }
            let Ok(txt) = fs::read_to_string(&p) else { continue; };
            let Ok(rec) = serde_json::from_str::<SavedAssetRecord>(&txt) else { continue; };
            if let Some(tf) = tag_filter.filter(|s| !s.trim().is_empty()) {
                let tfl = tf.to_ascii_lowercase();
                if !rec.tags.iter().any(|t| t.to_ascii_lowercase().contains(&tfl))
                    && !rec.name.to_ascii_lowercase().contains(&tfl)
                {
                    continue;
                }
            }
            items.push(json!({
                "name": rec.name,
                "tags": rec.tags,
                "units": rec.units,
                "has_glb": rec.glb_file.is_some(),
                "object_count": rec.objects.len(),
                "assets": rec.assets,
            }));
        }
    }
    items.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
    json!({
        "library_dir": lib_dir.to_string_lossy(),
        "count": items.len(),
        "items": items
    })
}

impl SceneEngine {
    /// `save_asset <name> [obj=<pat>] [tags=tree,nature] [mesh_id=...] [color_map=...] [normal_map=...] [roughness_map=...] [metalness_map=...] [flipbook_id=...] [audio_id=...] [asset_ids=<AssetIds.luau>] [dir=<path>]`
    pub(super) fn cmd_save_asset(&mut self, args: &[String]) -> Result<(), String> {
        let raw_name = args
            .first()
            .ok_or("usage: save_asset <name> [obj=<pat>] [tags=a,b] [mesh_id=rbxassetid://...] [color_map=...] [dir=<path>]")?;
        let name = sanitize_asset_name(raw_name);
        let mut obj_pat: Option<String> = None;
        let mut tags: Vec<String> = Vec::new();
        let mut custom_dir: Option<String> = None;
        let mut asset_ids_file: Option<String> = None;
        let mut assets: HashMap<String, String> = HashMap::new();

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                let kl = k.to_ascii_lowercase();
                match kl.as_str() {
                    "obj" | "objs" | "pat" | "target" => obj_pat = Some(v.to_string()),
                    "tags" | "tag" => {
                        tags.extend(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
                    }
                    "dir" | "lib" | "library" => custom_dir = Some(v.to_string()),
                    "asset_ids" | "assets_luau" => asset_ids_file = Some(v.to_string()),
                    "mesh_id" | "color_map" | "normal_map" | "roughness_map" | "metalness_map"
                    | "emissive_mask" | "flipbook_id" | "audio_id" | "texture_id" => {
                        if !v.trim().is_empty() {
                            assets.insert(kl, v.to_string());
                        }
                    }
                    _ => {
                        if v.starts_with("rbxassetid://") {
                            assets.insert(k.to_string(), v.to_string());
                        }
                    }
                }
            }
        }

        // Pull matching resolved assets already stored in scene state or in an AssetIds.luau file
        for (k, v) in &self.state.resolved_assets {
            if k.to_ascii_lowercase().starts_with(&name) {
                assets.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if let Some(ref af) = asset_ids_file {
            if let Ok(txt) = fs::read_to_string(af) {
                for line in txt.lines() {
                    let tr = line.trim();
                    if let Some((lhs, rhs)) = tr.split_once('=') {
                        let key = lhs.trim().trim_matches(|c| c == '[' || c == ']' || c == '"');
                        if let Some(q0) = rhs.find('"') {
                            if let Some(q1) = rhs[q0 + 1..].find('"') {
                                let val = &rhs[q0 + 1..q0 + 1 + q1];
                                if val.starts_with("rbxassetid://")
                                    && (key.to_ascii_lowercase().contains(&name) || assets.is_empty())
                                {
                                    assets.entry(key.to_string()).or_insert_with(|| val.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }

        let objs: Vec<SceneObject> = self
            .state
            .objects
            .iter()
            .filter(|o| {
                o.visible
                    && !o.is_ref
                    && obj_pat
                        .as_deref()
                        .map(|p| super::cmds_ai::matches_wildcard(&o.id, p) || o.id == p)
                        .unwrap_or(true)
            })
            .cloned()
            .collect();
        if objs.is_empty() {
            return Err(format!("save_asset '{}': no matching visible objects found", name));
        }

        // Collect referenced materials
        let mut mats: Vec<MaterialDef> = Vec::new();
        for o in &objs {
            if let Some(m) = self.state.materials.get(&o.material) {
                if !mats.iter().any(|x| x.id == m.id) {
                    mats.push(m.clone());
                }
            }
        }

        let lib_dir = default_library_dir(self.base_dir.as_deref(), custom_dir.as_deref());
        fs::create_dir_all(&lib_dir).map_err(|e| format!("create library dir {:?}: {}", lib_dir, e))?;

        // If any object is a custom baked mesh (Blender/FBX/SDF/spline/CSG), also store a lossless sibling .glb
        let has_custom = objs.iter().any(|o| o.kind == "custom");
        let glb_file = if has_custom {
            let mut sub = SceneEngine::empty();
            sub.state.units = self.state.units.clone();
            for m in &mats {
                sub.state.materials.insert(m.id.clone(), m.clone());
            }
            for o in &objs {
                if o.kind == "custom" {
                    if let Some(k) = o.params.first() {
                        if let Some(cm) = self.custom_meshes.get(k) {
                            sub.custom_meshes.insert(k.clone(), cm.clone());
                        }
                    }
                }
                sub.state.objects.push(o.clone());
            }
            let glb_bytes = export_glb_ex(&sub, &GlbExportOptions::default());
            let fname = format!("{}.glb", name);
            let gpath = lib_dir.join(&fname);
            fs::write(&gpath, &glb_bytes).map_err(|e| format!("write library glb {:?}: {}", gpath, e))?;
            Some(fname)
        } else {
            None
        };

        let rec = SavedAssetRecord {
            name: name.clone(),
            tags,
            units: self.state.units.clone(),
            dsl: String::new(),
            glb_file,
            materials: mats,
            objects: if has_custom { Vec::new() } else { objs },
            assets: assets.clone(),
        };

        let json_path = lib_dir.join(format!("{}.json", name));
        let tmp_path = lib_dir.join(format!(".{}.{}.tmp", name, std::process::id()));
        let payload = serde_json::to_string_pretty(&rec).map_err(|e| format!("serialize asset: {}", e))?;
        fs::write(&tmp_path, &payload).map_err(|e| format!("write temp {:?}: {}", tmp_path, e))?;
        if fs::rename(&tmp_path, &json_path).is_err() {
            fs::write(&json_path, &payload).map_err(|e| format!("write {:?}: {}", json_path, e))?;
            let _ = fs::remove_file(&tmp_path);
        }

        // Also mirror resolved assets into current scene state
        for (k, v) in assets {
            self.state.resolved_assets.insert(format!("{}_{}", name, k), v.clone());
            self.state.resolved_assets.insert(k, v);
        }
        Ok(())
    }

    /// `use_asset <name> [id=<prefix>] [@x,y,z] [r=rx,ry,rz] [s=sx,sy,sz] [attach=<rig:bone|obj>] [dir=<path>]`
    pub(super) fn cmd_use_asset(&mut self, args: &[String]) -> Result<(), String> {
        let raw_name = args
            .first()
            .ok_or("usage: use_asset <name> [id=<prefix>] [@x,y,z] [r=rx,ry,rz] [s=sx,sy,sz] [attach=<rig:bone|obj>]")?;
        let name = sanitize_asset_name(raw_name);
        let mut prefix_opt: Option<String> = None;
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scl = [1.0f32, 1.0, 1.0];
        let mut attach: Option<String> = None;
        let mut custom_dir: Option<String> = None;

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "id" | "prefix" | "name" => prefix_opt = Some(v.to_string()),
                    "r" | "rot" => rot = parse_vec3(v),
                    "s" | "scale" => scl = parse_scale3(v),
                    "attach" | "rig_attach" | "parent" | "p" => attach = Some(v.to_string()),
                    "dir" | "lib" | "library" => custom_dir = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let lib_dir = default_library_dir(self.base_dir.as_deref(), custom_dir.as_deref());
        let json_path = lib_dir.join(format!("{}.json", name));
        let txt = fs::read_to_string(&json_path)
            .map_err(|_| format!("library asset '{}' not found in {:?}", name, lib_dir))?;
        let rec: SavedAssetRecord =
            serde_json::from_str(&txt).map_err(|e| format!("invalid library asset '{}': {}", name, e))?;

        // Pick unique instance prefix if caller omitted `id=`
        let prefix = if let Some(p) = prefix_opt {
            p
        } else if !self.state.objects.iter().any(|o| o.id == name || o.id.starts_with(&format!("{}_", name))) {
            name.clone()
        } else {
            let mut n = 2usize;
            while self.state.objects.iter().any(|o| o.id == format!("{}_{}", name, n) || o.id.starts_with(&format!("{}_{}_", name, n))) {
                n += 1;
            }
            format!("{}_{}", name, n)
        };

        // 1. Register materials (namespaced safely)
        let mut mat_remap: HashMap<String, String> = HashMap::new();
        for mut m in rec.materials {
            let orig = m.id.clone();
            let new_id = if orig == "default" { "default".into() } else { format!("{}_{}", prefix, orig) };
            m.id = new_id.clone();
            self.state.materials.insert(new_id.clone(), m);
            mat_remap.insert(orig, new_id);
        }

        let (rig_attach_opt, parent_opt) = match attach {
            Some(ref a) if a.contains(':') => (Some(a.clone()), None),
            Some(a) => (None, Some(a)),
            None => (None, None),
        };

        // 2. Restore geometry either from sibling lossless GLB or procedural SceneObject snapshots
        if let Some(ref gfile) = rec.glb_file {
            let gpath = lib_dir.join(gfile);
            let bytes = fs::read(&gpath).map_err(|e| format!("read library glb {:?}: {}", gpath, e))?;
            let imported = import_glb_scene(&bytes, &prefix, 1.0)?;
            let mut imat_ids = Vec::with_capacity(imported.materials.len());
            for im in imported.materials {
                let mut m = MaterialDef::default_mat(&im.name);
                m.color = im.color_hex;
                m.roughness = im.roughness;
                m.metallic = im.metallic;
                m.emissive = im.emissive_hex;
                m.emissive_intensity = im.emissive_intensity;
                m.opacity = im.opacity;
                m.blend = im.blend;
                imat_ids.push(im.name.clone());
                self.state.materials.insert(im.name, m);
            }
            for obj in imported.objects {
                let ckey = self.register_custom_mesh(obj.mesh);
                let mat = obj.material_idx.and_then(|mi| imat_ids.get(mi).cloned()).unwrap_or_else(|| "default".into());
                self.state.objects.retain(|o| o.id != obj.name);
                self.state.objects.push(SceneObject {
                    id: obj.name,
                    kind: "custom".into(),
                    params: vec![ckey],
                    pos,
                    rot,
                    scale: scl,
                    material: mat,
                    parent: parent_opt.clone(),
                    mods: Vec::new(),
                    visible: true,
                    anim: None,
                    rig_attach: rig_attach_opt.clone(),
                    collider: None,
                    morphs: Vec::new(),
                    is_ref: false,
                    face_mats: Vec::new(),
                    inverted_hull: false,
                });
            }
        } else {
            let mut id_map: HashMap<String, String> = HashMap::new();
            for o in &rec.objects {
                let nid = if rec.objects.len() == 1 {
                    prefix.clone()
                } else {
                    format!("{}_{}", prefix, o.id)
                };
                id_map.insert(o.id.clone(), nid);
            }
            for mut o in rec.objects {
                let nid = id_map.get(&o.id).cloned().unwrap_or_else(|| format!("{}_{}", prefix, o.id));
                o.id = nid.clone();
                if let Some(nm) = mat_remap.get(&o.material) {
                    o.material = nm.clone();
                }
                if let Some(ref p) = o.parent {
                    if let Some(np) = id_map.get(p) {
                        o.parent = Some(np.clone());
                    } else {
                        o.parent = parent_opt.clone();
                    }
                } else {
                    o.parent = parent_opt.clone();
                    o.pos = [o.pos[0] * scl[0] + pos[0], o.pos[1] * scl[1] + pos[1], o.pos[2] * scl[2] + pos[2]];
                    o.rot = [o.rot[0] + rot[0], o.rot[1] + rot[1], o.rot[2] + rot[2]];
                    o.scale = [o.scale[0] * scl[0], o.scale[1] * scl[1], o.scale[2] * scl[2]];
                }
                if rig_attach_opt.is_some() {
                    o.rig_attach = rig_attach_opt.clone();
                }
                self.state.objects.retain(|x| x.id != nid);
                self.state.objects.push(o);
            }
        }

        // 3. Inject pre-resolved Open Cloud AssetIds into scene state for zero-reupload export!
        for (k, v) in rec.assets {
            self.state.resolved_assets.insert(format!("{}_{}", prefix, k), v.clone());
            self.state.resolved_assets.insert(format!("{}_{}", name, k), v.clone());
            self.state.resolved_assets.insert(k, v);
        }
        Ok(())
    }
}
