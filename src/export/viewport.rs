use crate::scene::SceneEngine;
use super::pad4;

// Binary mesh buffer for zero-overhead WebGL2 streaming (supports live 60 FPS GPU vertex skinning!)
pub fn pack_viewport_binary(engine: &SceneEngine) -> Vec<u8> {
    let visible: Vec<_> = engine.state.objects.iter().filter(|o| o.visible).collect();
    let mut out = Vec::with_capacity(64 * 1024);
    out.extend_from_slice(&(engine.state.version as u32).to_le_bytes());
    out.extend_from_slice(&(visible.len() as u32).to_le_bytes());

    for obj in visible {
        let mesh = engine.get_object_mesh(obj);
        let bound_rig = engine.find_rig_for_obj(&obj.id);
        let wm = engine.rest_world_matrix(&obj.id);
        let rig_name = bound_rig.map(|r| r.id.as_str()).unwrap_or("");

        let id_b = obj.id.as_bytes();
        let mat_b = obj.material.as_bytes();
        let rig_b = rig_name.as_bytes();
        let v_cnt = mesh.positions.len();
        let i_cnt = mesh.indices.len();
        let extra_skin = if bound_rig.is_some() { v_cnt * 20 } else { 0 };
        out.reserve(96 + id_b.len() + mat_b.len() + rig_b.len() + v_cnt * 32 + i_cnt * 4 + extra_skin);

        out.extend_from_slice(&(id_b.len() as u32).to_le_bytes());
        out.extend_from_slice(id_b);
        out.extend_from_slice(&(mat_b.len() as u32).to_le_bytes());
        out.extend_from_slice(mat_b);
        out.extend_from_slice(&(rig_b.len() as u32).to_le_bytes());
        out.extend_from_slice(rig_b);
        pad4(&mut out, 0);

        for f in wm.m { out.extend_from_slice(&f.to_le_bytes()); }
        out.extend_from_slice(&(v_cnt as u32).to_le_bytes());
        out.extend_from_slice(&(i_cnt as u32).to_le_bytes());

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

        if let Some(rig) = bound_rig {
            let sw = engine.get_skin_weights(obj, &mesh, wm, rig);
            for js in &sw.joints {
                for &j in js { out.push(j.min(31) as u8); }
            }
            for ws in &sw.weights {
                for &w in ws { out.extend_from_slice(&w.to_le_bytes()); }
            }
        }
    }
    out
}
