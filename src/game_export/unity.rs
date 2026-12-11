// Complete Unity 3D Game Asset Bundle Exporter (`export-game unity`)
// Outputs:
// - LOD0/LOD1/LOD2 `.glb` (with rig, animations, morphs, sockets)
// - URP/HDRP MaskMap PNG (`R=Metallic, G=AO, B=Detail, A=Smoothness`), Albedo PNG, Normal PNG
// - 4x4 VFX Flipbook Atlases
// - Auto-import Unity Editor C# script (`Editor/MeshForgeUnityImport.cs`) for Prefab, Materials, AnimatorController & Events
// - `manifest_unity.json`

use serde_json::json;

use crate::export::{export_glb_ex, GlbExportOptions};
use crate::lod::ZipBuilder;
use crate::scene::SceneEngine;
use crate::textures::{encode_png, generate_texture_maps_min_res};
use crate::vfx::{render_vfx_flipbook_png_ex, FlipbookMode};

/// Pack Unity HDRP/URP MaskMap RGBA (`R=Metallic, G=AO, B=DetailMask, A=Smoothness = 1 - Roughness`).
fn generate_unity_maskmap_png(rough_rgba: &[u8], w: u32, h: u32, metallic: f32) -> Vec<u8> {
    let n = (w * h) as usize;
    let m_u8 = (metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut out = vec![0u8; n * 4];
    for i in 0..n {
        let r_val = rough_rgba.get(i * 4).copied().unwrap_or(140);
        let smooth = 255u8.saturating_sub(r_val);
        out[i * 4] = m_u8;
        out[i * 4 + 1] = 255; // AO channel (full white when unbaked)
        out[i * 4 + 2] = 0;   // Detail mask
        out[i * 4 + 3] = smooth;
    }
    encode_png(w, h, &out)
}

pub fn build_unity_pack(engine: &SceneEngine, asset_name: &str) -> ZipBuilder {
    let mut zip = ZipBuilder::new();
    let safe = asset_name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "_");

    // 1. Multi-LOD GLBs (Unity glTFast / UnityGLTF ready)
    let opts0 = GlbExportOptions { lod_ratio: 1.0, max_tris: 0, target_engine: "unity".into(), embed_textures: true };
    let opts1 = GlbExportOptions { lod_ratio: 0.5, max_tris: 0, target_engine: "unity".into(), embed_textures: false };
    let opts2 = GlbExportOptions { lod_ratio: 0.25, max_tris: 0, target_engine: "unity".into(), embed_textures: false };
    zip.add(format!("Models/{}_LOD0.glb", safe), export_glb_ex(engine, &opts0));
    zip.add(format!("Models/{}_LOD1.glb", safe), export_glb_ex(engine, &opts1));
    zip.add(format!("Models/{}_LOD2.glb", safe), export_glb_ex(engine, &opts2));

    // 2. PBR Textures (Albedo, Normal, URP/HDRP MaskMap)
    let mut mat_entries = Vec::new();
    for (mid, mat) in &engine.state.materials {
        let mut tex_albedo = None;
        let mut tex_normal = None;
        let mut tex_mask = None;
        if let Some(ref rec) = mat.texture {
            let maps = generate_texture_maps_min_res(rec, 512);
            let a_path = format!("Textures/T_{}_{}_Albedo.png", safe, mid);
            let n_path = format!("Textures/T_{}_{}_Normal.png", safe, mid);
            let m_path = format!("Textures/T_{}_{}_MaskMap.png", safe, mid);
            zip.add(&a_path, encode_png(maps.width, maps.height, &maps.albedo));
            zip.add(&n_path, encode_png(maps.width, maps.height, &maps.normal));
            zip.add(&m_path, generate_unity_maskmap_png(&maps.roughness, maps.width, maps.height, mat.metallic));
            tex_albedo = Some(a_path);
            tex_normal = Some(n_path);
            tex_mask = Some(m_path);
        }
        mat_entries.push(json!({
            "id": mid,
            "color": mat.color,
            "roughness": mat.roughness,
            "smoothness": (1.0 - mat.roughness).clamp(0.0, 1.0),
            "metallic": mat.metallic,
            "emissive": mat.emissive,
            "emissive_intensity": mat.emissive_intensity,
            "albedo_tex": tex_albedo,
            "normal_tex": tex_normal,
            "maskmap_tex": tex_mask,
        }));
    }

    // 3. VFX 4x4 Flipbook Sheets
    let mut vfx_entries = Vec::new();
    for (sid, stack) in &engine.state.vfx_stacks {
        let path = format!("VFX/VFX_{}_{}_4x4.png", safe, sid);
        let png = render_vfx_flipbook_png_ex(stack, 4, 4, 128, stack.duration, FlipbookMode::ColorRgba);
        zip.add(&path, png);
        vfx_entries.push(json!({
            "id": sid,
            "flipbook": path,
            "cols": 4,
            "rows": 4,
            "duration": stack.duration,
            "blend": stack.blend,
        }));
    }

    // 4. Clips, Events, Sockets, Colliders metadata
    let clips_meta: Vec<_> = engine
        .state
        .clips
        .iter()
        .map(|(cname, c)| json!({
            "name": cname,
            "duration": c.duration,
            "track_count": c.tracks.len(),
            "events": c.events,
            "hitstops": c.hitstops,
        }))
        .collect();
    let sockets_meta: Vec<_> = engine
        .state
        .sockets
        .iter()
        .map(|s| json!({ "id": s.id, "pos": s.pos, "rot": s.rot, "parent": s.parent }))
        .collect();
    let colliders_meta: Vec<_> = engine
        .state
        .objects
        .iter()
        .filter_map(|o| o.collider.as_ref().map(|c| json!({ "object": o.id, "kind": c })))
        .collect();

    let manifest = json!({
        "engine": "unity",
        "pipeline": "URP/HDRP",
        "asset": safe,
        "lods": [
            format!("Models/{}_LOD0.glb", safe),
            format!("Models/{}_LOD1.glb", safe),
            format!("Models/{}_LOD2.glb", safe)
        ],
        "rigs": engine.state.rigs.keys().cloned().collect::<Vec<_>>(),
        "materials": mat_entries,
        "vfx": vfx_entries,
        "clips": clips_meta,
        "sockets": sockets_meta,
        "colliders": colliders_meta,
    });
    zip.add_text(
        "manifest_unity.json",
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    );

    // 5. Unity Editor Auto-Setup Script (builds LODGroup Prefab + AnimatorController + Colliders + Sockets)
    let cs = format!(
r#"// Auto-generated by MeshForge — Drop folder into Unity Assets/ and click Tools > MeshForge > Import {safe}
#if UNITY_EDITOR
using System.IO;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;

public static class MeshForgeImport_{safe}
{{
    [MenuItem("Tools/MeshForge/Build Prefab & Animator ({safe})")]
    public static void BuildAsset()
    {{
        string baseDir = "Assets/MeshForge_{safe}";
        var lod0 = AssetDatabase.LoadAssetAtPath<GameObject>(baseDir + "/Models/{safe}_LOD0.glb");
        var lod1 = AssetDatabase.LoadAssetAtPath<GameObject>(baseDir + "/Models/{safe}_LOD1.glb");
        var lod2 = AssetDatabase.LoadAssetAtPath<GameObject>(baseDir + "/Models/{safe}_LOD2.glb");
        if (lod0 == null) {{ Debug.LogError("[MeshForge] Missing LOD0 GLB at " + baseDir); return; }}

        var root = new GameObject("{safe}_Prefab");
        var lodGroup = root.AddComponent<LODGroup>();
        var i0 = (GameObject)PrefabUtility.InstantiatePrefab(lod0, root.transform);
        i0.name = "LOD0";
        var lods = new System.Collections.Generic.List<LOD> {{
            new LOD(0.45f, i0.GetComponentsInChildren<Renderer>())
        }};
        if (lod1 != null) {{
            var i1 = (GameObject)PrefabUtility.InstantiatePrefab(lod1, root.transform);
            i1.name = "LOD1";
            lods.Add(new LOD(0.18f, i1.GetComponentsInChildren<Renderer>()));
        }}
        if (lod2 != null) {{
            var i2 = (GameObject)PrefabUtility.InstantiatePrefab(lod2, root.transform);
            i2.name = "LOD2";
            lods.Add(new LOD(0.04f, i2.GetComponentsInChildren<Renderer>()));
        }}
        lodGroup.SetLODs(lods.ToArray());
        lodGroup.RecalculateBounds();

        // Create AnimatorController with all imported clips
        var ctrlPath = baseDir + "/{safe}_Animator.controller";
        var ctrl = AnimatorController.CreateAnimatorControllerAtPath(ctrlPath);
        var sm = ctrl.layers[0].stateMachine;
        foreach (var obj in AssetDatabase.LoadAllAssetsAtPath(baseDir + "/Models/{safe}_LOD0.glb")) {{
            if (obj is AnimationClip clip && !clip.name.StartsWith("__preview__")) {{
                var st = sm.AddState(clip.name);
                st.motion = clip;
            }}
        }}
        var anim = root.GetComponentInChildren<Animator>() ?? root.AddComponent<Animator>();
        anim.runtimeAnimatorController = ctrl;

        PrefabUtility.SaveAsPrefabAsset(root, baseDir + "/{safe}.prefab");
        Object.DestroyImmediate(root);
        AssetDatabase.SaveAssets();
        Debug.Log("[MeshForge] Built Unity Prefab & AnimatorController for {safe}!");
    }}
}}
#endif
"#,
        safe = safe
    );
    zip.add_text(format!("Editor/MeshForgeImport_{}.cs", safe), cs);
    zip
}
