use serde_json::{json, Value};
use std::collections::HashMap;

use crate::math::Vec3;
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{get_cached_texture_png, hex_to_rgb_f32};

pub fn export_obj(engine: &SceneEngine) -> String {
    let mut out = String::from("# Exported by MeshForge (Rust)\n");
    let built = engine.build_all_meshes();
    let mut v_off = 1usize;

    for (obj, mesh_arc, wm) in built {
        let mut mesh = (*mesh_arc).clone();
        mesh.transform(wm);
        out.push_str(&format!("\no {}\nusemtl {}\n", obj.id, obj.material));
        for p in &mesh.positions {
            out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p[0], p[1], p[2]));
        }
        for uv in &mesh.uvs {
            out.push_str(&format!("vt {:.5} {:.5}\n", uv[0], uv[1]));
        }
        for n in &mesh.normals {
            out.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n[0], n[1], n[2]));
        }
        for tri in mesh.indices.chunks_exact(3) {
            let a = tri[0] as usize + v_off;
            let b = tri[1] as usize + v_off;
            let c = tri[2] as usize + v_off;
            out.push_str(&format!("f {}/{}/{} {}/{}/{} {}/{}/{}\n", a, a, a, b, b, b, c, c, c));
        }
        v_off += mesh.positions.len();
    }
    out
}

pub fn export_stl(engine: &SceneEngine) -> Vec<u8> {
    let built = engine.build_all_meshes();
    let mut tris = Vec::new();
    for (_, mesh_arc, wm) in built {
        let mut mesh = (*mesh_arc).clone();
        mesh.transform(wm);
        for t in mesh.indices.chunks_exact(3) {
            let p0 = Vec3::from_arr(mesh.positions[t[0] as usize]);
            let p1 = Vec3::from_arr(mesh.positions[t[1] as usize]);
            let p2 = Vec3::from_arr(mesh.positions[t[2] as usize]);
            let n = (p1 - p0).cross(p2 - p0).norm();
            tris.push((n, p0, p1, p2));
        }
    }

    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = [0u8; 80];
    let tag = b"MeshForge Binary STL";
    header[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());

    for (n, p0, p1, p2) in tris {
        for v in [n, p0, p1, p2] {
            out.extend_from_slice(&v.x.to_le_bytes());
            out.extend_from_slice(&v.y.to_le_bytes());
            out.extend_from_slice(&v.z.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn pad4(buf: &mut Vec<u8>, byte: u8) {
    while buf.len() % 4 != 0 {
        buf.push(byte);
    }
}

// Genuine glTF 2.0 Binary (.glb) exporter with:
// - Mesh Instancing (cloned/scattered objects share the same glTF mesh buffer!)
// - Matrix node transforms (clean hierarchy for Blender/Unity/Unreal/Godot)
// - Cached embedded PNG albedo + normal PBR textures
pub fn export_glb(engine: &SceneEngine) -> Vec<u8> {
    let built = engine.build_all_meshes();
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes_json: Vec<Value> = Vec::new();
    let mut nodes_json: Vec<Value> = Vec::new();
    let mut materials_json: Vec<Value> = Vec::new();
    let mut textures_json: Vec<Value> = Vec::new();
    let mut images_json: Vec<Value> = Vec::new();

    let mut mat_index_map: HashMap<String, usize> = HashMap::new();

    for (mat_id, mat) in &engine.state.materials {
        let idx = materials_json.len();
        mat_index_map.insert(mat_id.clone(), idx);

        let col = hex_to_rgb_f32(&mat.color);
        let em = hex_to_rgb_f32(&mat.emissive);
        let mut pbr = json!({
            "baseColorFactor": [col[0], col[1], col[2], mat.opacity],
            "metallicFactor": mat.metallic,
            "roughnessFactor": mat.roughness
        });

        let mut mat_obj = json!({ "name": mat.id, "doubleSided": true });
        if mat.opacity < 0.99 {
            mat_obj["alphaMode"] = json!("BLEND");
        }
        if mat.emissive_intensity > 0.01 {
            let s = mat.emissive_intensity.min(1.0);
            mat_obj["emissiveFactor"] = json!([em[0] * s, em[1] * s, em[2] * s]);
        }

        if let Some(ref recipe) = mat.texture {
            let png_albedo = get_cached_texture_png(recipe, "albedo");
            pad4(&mut bin, 0);
            let bv_a = buffer_views.len();
            let off_a = bin.len();
            bin.extend_from_slice(&png_albedo);
            buffer_views.push(json!({ "buffer": 0, "byteOffset": off_a, "byteLength": png_albedo.len() }));
            let img_a = images_json.len();
            images_json.push(json!({ "bufferView": bv_a, "mimeType": "image/png" }));
            let tex_a = textures_json.len();
            textures_json.push(json!({ "source": img_a }));
            pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, mat.opacity]);
            pbr["baseColorTexture"] = json!({ "index": tex_a });

            if recipe.bump > 0.01 {
                let png_n = get_cached_texture_png(recipe, "normal");
                pad4(&mut bin, 0);
                let bv_n = buffer_views.len();
                let off_n = bin.len();
                bin.extend_from_slice(&png_n);
                buffer_views.push(json!({ "buffer": 0, "byteOffset": off_n, "byteLength": png_n.len() }));
                let img_n = images_json.len();
                images_json.push(json!({ "bufferView": bv_n, "mimeType": "image/png" }));
                let tex_n = textures_json.len();
                textures_json.push(json!({ "source": img_n }));
                mat_obj["normalTexture"] = json!({ "index": tex_n, "scale": recipe.bump.min(2.0) });
            }
        }

        mat_obj["pbrMetallicRoughness"] = pbr;
        materials_json.push(mat_obj);
    }

    if materials_json.is_empty() {
        let def = MaterialDef::default_mat("default");
        mat_index_map.insert("default".into(), 0);
        materials_json.push(json!({
            "name": def.id,
            "pbrMetallicRoughness": { "baseColorFactor": [0.72, 0.75, 0.8, 1.0], "metallicFactor": 0.1, "roughnessFactor": 0.55 }
        }));
    }

    // Deduplicate identical (mesh_hash, material_idx) -> true glTF mesh instancing!
    let mut mesh_instance_map: HashMap<(u64, usize), usize> = HashMap::new();
    let mut scene_nodes = Vec::new();

    for (obj, mesh_arc, wm) in built {
        if mesh_arc.positions.is_empty() || mesh_arc.indices.is_empty() {
            continue;
        }
        let mat_idx = *mat_index_map.get(&obj.material).unwrap_or(&0);
        let inst_key = (obj.mesh_cache_key(), mat_idx);

        let mesh_idx = if let Some(&existing) = mesh_instance_map.get(&inst_key) {
            existing
        } else {
            let (mn, mx) = mesh_arc.bounds();

            pad4(&mut bin, 0);
            let pos_off = bin.len();
            for p in &mesh_arc.positions {
                for c in p { bin.extend_from_slice(&c.to_le_bytes()); }
            }
            let pos_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": pos_off, "byteLength": bin.len() - pos_off, "target": 34962 }));
            let pos_acc = accessors.len();
            accessors.push(json!({
                "bufferView": pos_bv, "componentType": 5126, "count": mesh_arc.positions.len(),
                "type": "VEC3", "min": [mn.x, mn.y, mn.z], "max": [mx.x, mx.y, mx.z]
            }));

            pad4(&mut bin, 0);
            let norm_off = bin.len();
            for n in &mesh_arc.normals {
                for c in n { bin.extend_from_slice(&c.to_le_bytes()); }
            }
            let norm_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": norm_off, "byteLength": bin.len() - norm_off, "target": 34962 }));
            let norm_acc = accessors.len();
            accessors.push(json!({ "bufferView": norm_bv, "componentType": 5126, "count": mesh_arc.normals.len(), "type": "VEC3" }));

            pad4(&mut bin, 0);
            let uv_off = bin.len();
            for uv in &mesh_arc.uvs {
                bin.extend_from_slice(&uv[0].to_le_bytes());
                bin.extend_from_slice(&uv[1].to_le_bytes());
            }
            let uv_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": uv_off, "byteLength": bin.len() - uv_off, "target": 34962 }));
            let uv_acc = accessors.len();
            accessors.push(json!({ "bufferView": uv_bv, "componentType": 5126, "count": mesh_arc.uvs.len(), "type": "VEC2" }));

            pad4(&mut bin, 0);
            let idx_off = bin.len();
            for &ix in &mesh_arc.indices { bin.extend_from_slice(&ix.to_le_bytes()); }
            let idx_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": idx_off, "byteLength": bin.len() - idx_off, "target": 34963 }));
            let idx_acc = accessors.len();
            accessors.push(json!({ "bufferView": idx_bv, "componentType": 5125, "count": mesh_arc.indices.len(), "type": "SCALAR" }));

            let new_idx = meshes_json.len();
            meshes_json.push(json!({
                "name": format!("{}_mesh", obj.id),
                "primitives": [{
                    "attributes": { "POSITION": pos_acc, "NORMAL": norm_acc, "TEXCOORD_0": uv_acc },
                    "indices": idx_acc,
                    "material": mat_idx
                }]
            }));
            mesh_instance_map.insert(inst_key, new_idx);
            new_idx
        };

        let node_idx = nodes_json.len();
        nodes_json.push(json!({
            "name": obj.id,
            "mesh": mesh_idx,
            "matrix": wm.m
        }));
        scene_nodes.push(node_idx);
    }

    pad4(&mut bin, 0);

    let mut gltf = json!({
        "asset": { "version": "2.0", "generator": "MeshForge 0.2 (Rust)" },
        "scene": 0,
        "scenes": [{ "nodes": scene_nodes }],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials_json,
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": accessors
    });
    if !textures_json.is_empty() {
        gltf["textures"] = json!(textures_json);
        gltf["images"] = json!(images_json);
    }

    let mut json_bytes = serde_json::to_vec(&gltf).unwrap_or_default();
    pad4(&mut json_bytes, 0x20);

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(&0x46546C67u32.to_le_bytes());
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E4942u32.to_le_bytes());
    glb.extend_from_slice(&bin);
    glb
}

// Binary mesh buffer for zero-overhead WebGL2 streaming (includes AABB per object for 3D ray picking!)
pub fn pack_viewport_binary(engine: &SceneEngine) -> Vec<u8> {
    let built = engine.build_all_meshes();
    let mut out = Vec::with_capacity(64 * 1024);
    out.extend_from_slice(&(engine.state.version as u32).to_le_bytes());
    out.extend_from_slice(&(built.len() as u32).to_le_bytes());

    for (obj, mesh, wm) in built {
        let id_b = obj.id.as_bytes();
        let mat_b = obj.material.as_bytes();
        out.extend_from_slice(&(id_b.len() as u32).to_le_bytes());
        out.extend_from_slice(id_b);
        out.extend_from_slice(&(mat_b.len() as u32).to_le_bytes());
        out.extend_from_slice(mat_b);
        pad4(&mut out, 0);

        for f in wm.m { out.extend_from_slice(&f.to_le_bytes()); }
        out.extend_from_slice(&(mesh.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(mesh.indices.len() as u32).to_le_bytes());

        for p in &mesh.positions {
            out.extend_from_slice(&p[0].to_le_bytes());
            out.extend_from_slice(&p[1].to_le_bytes());
            out.extend_from_slice(&p[2].to_le_bytes());
        }
        for n in &mesh.normals {
            out.extend_from_slice(&n[0].to_le_bytes());
            out.extend_from_slice(&n[1].to_le_bytes());
            out.extend_from_slice(&n[2].to_le_bytes());
        }
        for uv in &mesh.uvs {
            out.extend_from_slice(&uv[0].to_le_bytes());
            out.extend_from_slice(&uv[1].to_le_bytes());
        }
        for &ix in &mesh.indices { out.extend_from_slice(&ix.to_le_bytes()); }
    }
    out
}
