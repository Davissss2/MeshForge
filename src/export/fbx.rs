// Clean-Room MIT FBX 7.4 ASCII Exporter (Blender 5.2 + Roblox Studio Mesh/Avatar Importer compatible)
// Exports Meshes (with outward winding auto-fix, normals, UVs), Materials, and optional Rig LimbNode hierarchy.

use std::collections::HashMap;
use std::fmt::Write as FmtWrite;

use crate::math::{Mat4, Vec3};
use crate::scene::SceneEngine;
use crate::textures::hex_to_rgb_f32;

fn fbx_esc(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

pub fn export_fbx(engine: &SceneEngine) -> String {
    let built = engine.build_all_meshes();
    let mut out = String::with_capacity(8192);
    out.push_str("; FBX 7.4.0 project file\n; Exported by MeshForge (Clean-Room MIT Rust Exporter)\n\n");
    out.push_str(
        "FBXHeaderExtension:  {\n\
         \tFBXHeaderVersion: 1003\n\
         \tFBXVersion: 7400\n\
         \tCreator: \"MeshForge 0.5\"\n\
         }\n\n\
         GlobalSettings:  {\n\
         \tVersion: 1000\n\
         \tProperties70:  {\n\
         \t\tP: \"UpAxis\", \"int\", \"Integer\", \"\",1\n\
         \t\tP: \"UpAxisSign\", \"int\", \"Integer\", \"\",1\n\
         \t\tP: \"FrontAxis\", \"int\", \"Integer\", \"\",2\n\
         \t\tP: \"FrontAxisSign\", \"int\", \"Integer\", \"\",1\n\
         \t\tP: \"CoordAxis\", \"int\", \"Integer\", \"\",0\n\
         \t\tP: \"CoordAxisSign\", \"int\", \"Integer\", \"\",1\n\
         \t\tP: \"UnitScaleFactor\", \"double\", \"Number\", \"\",100\n\
         \t}\n\
         }\n\n",
    );

    let mut next_id = 100_000_000i64;
    let mut alloc_id = || -> i64 {
        let id = next_id;
        next_id += 1;
        id
    };

    let mut mat_ids: HashMap<String, i64> = HashMap::new();
    let mut objects_block = String::new();
    let mut conns_block = String::new();

    // 1. Materials
    for (mid, mat) in &engine.state.materials {
        let id = alloc_id();
        mat_ids.insert(mid.clone(), id);
        let [r, g, b] = hex_to_rgb_f32(&mat.color);
        let shin = ((1.0 - mat.roughness.clamp(0.05, 1.0)) * 64.0).max(2.0);
        let _ = writeln!(
            objects_block,
            "\tMaterial: {id}, \"Material::{nm}\", \"\" {{\n\
             \t\tVersion: 102\n\
             \t\tShadingModel: \"phong\"\n\
             \t\tMultiLayer: 0\n\
             \t\tProperties70:  {{\n\
             \t\t\tP: \"DiffuseColor\", \"Color\", \"\", \"A\",{r:.4},{g:.4},{b:.4}\n\
             \t\t\tP: \"ShininessExponent\", \"Number\", \"\", \"A\",{shin:.2}\n\
             \t\t\tP: \"Opacity\", \"Number\", \"\", \"A\",{op:.3}\n\
             \t\t}}\n\
             \t}}",
            id = id, nm = fbx_esc(mid), r = r, g = g, b = b, shin = shin, op = mat.opacity.clamp(0.0, 1.0),
        );
    }

    // 2. Meshes & Model Nodes
    for (obj, mesh_arc, wm) in &built {
        let fixed_opt = if crate::mesh::is_mostly_closed(mesh_arc) && crate::mesh::signed_volume(mesh_arc) < -1e-6 {
            let mut c = (**mesh_arc).clone();
            crate::mesh::ensure_outward_winding(&mut c);
            Some(c)
        } else {
            None
        };
        let mesh = fixed_opt.as_ref().unwrap_or(&**mesh_arc);
        if mesh.positions.is_empty() || mesh.indices.is_empty() { continue; }

        let geo_id = alloc_id();
        let model_id = alloc_id();
        let nm = wm.normal_matrix();
        let safe = fbx_esc(&obj.id);

        let mut verts_s = String::with_capacity(mesh.positions.len() * 24);
        for (i, &p) in mesh.positions.iter().enumerate() {
            let wp = wm.transform_point(Vec3::from_arr(p));
            if i > 0 { verts_s.push(','); }
            // FBX uses cm (1m = 100cm with UnitScaleFactor=100)
            let _ = write!(verts_s, "{:.5},{:.5},{:.5}", wp.x * 100.0, wp.y * 100.0, wp.z * 100.0);
        }

        let mut poly_s = String::with_capacity(mesh.indices.len() * 7);
        let mut norm_s = String::with_capacity(mesh.indices.len() * 24);
        let mut uv_idx_s = String::with_capacity(mesh.indices.len() * 6);
        for (ti, tri) in mesh.indices.chunks_exact(3).enumerate() {
            if ti > 0 { poly_s.push(','); norm_s.push(','); uv_idx_s.push(','); }
            let (i0, i1, i2) = (tri[0] as i32, tri[1] as i32, tri[2] as i32);
            // FBX marks end of polygon with bitwise-NOT (~i2 = -(i2+1))
            let _ = write!(poly_s, "{},{},{}", i0, i1, !i2);
            let _ = write!(uv_idx_s, "{},{},{}", i0, i1, i2);
            for (k, &vi) in tri.iter().enumerate() {
                if k > 0 { norm_s.push(','); }
                let n = mesh.normals.get(vi as usize).copied().unwrap_or([0.0, 1.0, 0.0]);
                let wn = Mat4::transform_normal_with(&nm, Vec3::from_arr(n));
                let _ = write!(norm_s, "{:.4},{:.4},{:.4}", wn.x, wn.y, wn.z);
            }
        }

        let mut uv_s = String::with_capacity(mesh.uvs.len() * 14);
        for (i, uv) in mesh.uvs.iter().enumerate() {
            if i > 0 { uv_s.push(','); }
            let _ = write!(uv_s, "{:.5},{:.5}", uv[0], uv[1]);
        }

        let _ = writeln!(
            objects_block,
            "\tGeometry: {geo_id}, \"Geometry::{safe}\", \"Mesh\" {{\n\
             \t\tVertices: *{vlen} {{\n\t\t\ta: {verts_s}\n\t\t}}\n\
             \t\tPolygonVertexIndex: *{ilen} {{\n\t\t\ta: {poly_s}\n\t\t}}\n\
             \t\tGeometryVersion: 124\n\
             \t\tLayerElementNormal: 0 {{\n\
             \t\t\tVersion: 101\n\
             \t\t\tName: \"\"\n\
             \t\t\tMappingInformationType: \"ByPolygonVertex\"\n\
             \t\t\tReferenceInformationType: \"Direct\"\n\
             \t\t\tNormals: *{nlen} {{\n\t\t\t\ta: {norm_s}\n\t\t\t}}\n\
             \t\t}}\n\
             \t\tLayerElementUV: 0 {{\n\
             \t\t\tVersion: 101\n\
             \t\t\tName: \"UVMap\"\n\
             \t\t\tMappingInformationType: \"ByPolygonVertex\"\n\
             \t\t\tReferenceInformationType: \"IndexToDirect\"\n\
             \t\t\tUV: *{uvlen} {{\n\t\t\t\ta: {uv_s}\n\t\t\t}}\n\
             \t\t\tUVIndex: *{ilen} {{\n\t\t\t\ta: {uv_idx_s}\n\t\t\t}}\n\
             \t\t}}\n\
             \t\tLayer: 0 {{\n\
             \t\t\tVersion: 100\n\
             \t\t\tLayerElement:  {{ Type: \"LayerElementNormal\", TypedIndex: 0 }}\n\
             \t\t\tLayerElement:  {{ Type: \"LayerElementUV\", TypedIndex: 0 }}\n\
             \t\t}}\n\
             \t}}\n\
             \tModel: {model_id}, \"Model::{safe}\", \"Mesh\" {{\n\
             \t\tVersion: 232\n\
             \t\tProperties70:  {{\n\
             \t\t\tP: \"Lcl Translation\", \"Lcl Translation\", \"\", \"A\",0,0,0\n\
             \t\t\tP: \"Lcl Rotation\", \"Lcl Rotation\", \"\", \"A\",0,0,0\n\
             \t\t\tP: \"Lcl Scaling\", \"Lcl Scaling\", \"\", \"A\",1,1,1\n\
             \t\t}}\n\
             \t\tShading: T\n\
             \t\tCulling: \"CullingOff\"\n\
             \t}}",
            geo_id = geo_id, model_id = model_id, safe = safe,
            vlen = mesh.positions.len() * 3, verts_s = verts_s,
            ilen = mesh.indices.len(), poly_s = poly_s,
            nlen = mesh.indices.len() * 3, norm_s = norm_s,
            uvlen = mesh.uvs.len() * 2, uv_s = uv_s, uv_idx_s = uv_idx_s,
        );
        let _ = writeln!(conns_block, "\tC: \"OO\",{model_id},0");
        let _ = writeln!(conns_block, "\tC: \"OO\",{geo_id},{model_id}");
        if let Some(&mat_id) = mat_ids.get(&obj.material) {
            let _ = writeln!(conns_block, "\tC: \"OO\",{mat_id},{model_id}");
        }
    }

    // 3. Optional Skeleton LimbNodes (for Blender / Roblox Skinned Meshes)
    for (rid, rig) in &engine.state.rigs {
        let mut bone_ids: HashMap<String, i64> = HashMap::new();
        for b in &rig.bones {
            let bid = alloc_id();
            let attr_id = alloc_id();
            bone_ids.insert(b.name.clone(), bid);
            let bname = fbx_esc(&b.name);
            let local_pos = if let Some(ref pn) = b.parent {
                rig.bones.iter().find(|pb| &pb.name == pn)
                    .map(|pb| [b.head[0] - pb.head[0], b.head[1] - pb.head[1], b.head[2] - pb.head[2]])
                    .unwrap_or(b.head)
            } else {
                [b.head[0] + rig.origin[0], b.head[1] + rig.origin[1], b.head[2] + rig.origin[2]]
            };
            let _ = writeln!(
                objects_block,
                "\tNodeAttribute: {attr_id}, \"NodeAttribute::{rid}_{bname}\", \"LimbNode\" {{\n\
                 \t\tTypeFlags: \"Skeleton\"\n\
                 \t}}\n\
                 \tModel: {bid}, \"Model::{bname}\", \"LimbNode\" {{\n\
                 \t\tVersion: 232\n\
                 \t\tProperties70:  {{\n\
                 \t\t\tP: \"Lcl Translation\", \"Lcl Translation\", \"\", \"A\",{tx:.4},{ty:.4},{tz:.4}\n\
                 \t\t}}\n\
                 \t}}",
                attr_id = attr_id, bid = bid, rid = fbx_esc(rid), bname = bname,
                tx = local_pos[0] * 100.0, ty = local_pos[1] * 100.0, tz = local_pos[2] * 100.0,
            );
            let _ = writeln!(conns_block, "\tC: \"OO\",{attr_id},{bid}");
        }
        for b in &rig.bones {
            let bid = bone_ids[&b.name];
            let pid = b.parent.as_ref().and_then(|pn| bone_ids.get(pn).copied()).unwrap_or(0);
            let _ = writeln!(conns_block, "\tC: \"OO\",{bid},{pid}");
        }
    }

    out.push_str("Objects:  {\n");
    out.push_str(&objects_block);
    out.push_str("}\n\nConnections:  {\n");
    out.push_str(&conns_block);
    out.push_str("}\n");
    out
}
