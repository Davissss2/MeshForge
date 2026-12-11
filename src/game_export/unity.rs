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
use crate::mesh::{bake_mesh_ao_rgba, ensure_outward_winding, smart_uv_unwrap};
use crate::scene::SceneEngine;
use crate::textures::{encode_png, generate_texture_maps_min_res};
use crate::vfx::{render_vfx_flipbook_png_ex, FlipbookMode};
use super::GameExportOptions;

/// Pack Unity HDRP/URP MaskMap RGBA (`R=Metallic, G=AO, B=DetailMask, A=Smoothness = 1 - Roughness`) from 1B R8 roughness.
fn generate_unity_maskmap_png(rough_r8: &[u8], ao_rgba: Option<&[u8]>, w: u32, h: u32, metallic: f32) -> Vec<u8> {
    let n = (w * h) as usize;
    let m_u8 = (metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut out = vec![0u8; n * 4];
    for i in 0..n {
        let r_val = rough_r8.get(i).copied().unwrap_or(140);
        let smooth = 255u8.saturating_sub(r_val);
        let ao = ao_rgba.and_then(|a| a.get(i * 4).copied()).unwrap_or(255);
        out[i * 4] = m_u8;
        out[i * 4 + 1] = ao;  // AO channel
        out[i * 4 + 2] = 0;   // Detail mask
        out[i * 4 + 3] = smooth;
    }
    encode_png(w, h, &out)
}

#[allow(dead_code)]
pub fn build_unity_pack(engine: &SceneEngine, asset_name: &str) -> ZipBuilder {
    build_unity_pack_ex(engine, asset_name, &GameExportOptions::roblox_default())
}

pub fn build_unity_pack_ex(engine: &SceneEngine, asset_name: &str, opts: &GameExportOptions) -> ZipBuilder {
    let mut zip = ZipBuilder::new();
    let safe = asset_name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "_");
    let pbr_res = opts.pbr_res.clamp(256, 2048);

    // 1. Multi-LOD GLBs (Unity glTFast / UnityGLTF ready)
    let opts0 = GlbExportOptions { lod_ratio: 1.0, max_tris: 0, target_engine: "unity".into(), embed_textures: true };
    let opts1 = GlbExportOptions { lod_ratio: 0.5, max_tris: 0, target_engine: "unity".into(), embed_textures: false };
    let opts2 = GlbExportOptions { lod_ratio: 0.25, max_tris: 0, target_engine: "unity".into(), embed_textures: false };
    zip.add(format!("Models/{}_LOD0.glb", safe), export_glb_ex(engine, &opts0));
    zip.add(format!("Models/{}_LOD1.glb", safe), export_glb_ex(engine, &opts1));
    zip.add(format!("Models/{}_LOD2.glb", safe), export_glb_ex(engine, &opts2));

    // Optional per-material AO bake (`--bake-ao`)
    let mut mat_ao_rgba: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
    if opts.bake_ao {
        let mut by_mat: std::collections::HashMap<String, crate::mesh::Mesh> = std::collections::HashMap::new();
        for (o, m, wm) in engine.build_all_meshes() {
            if o.is_ref || m.positions.is_empty() { continue; }
            let mut world_m = (*m).clone();
            world_m.transform(wm);
            ensure_outward_winding(&mut world_m);
            by_mat.entry(o.material.clone()).or_default().merge(&world_m);
        }
        for (mid, mut combined) in by_mat {
            smart_uv_unwrap(&mut combined, 66.0, 0.008);
            let ao = bake_mesh_ao_rgba(&combined, pbr_res);
            zip.add(format!("Textures/T_{}_{}_AO.png", safe, mid), encode_png(pbr_res, pbr_res, &ao));
            mat_ao_rgba.insert(mid, ao);
        }
    }

    // 2. PBR Textures (Albedo, Normal, URP/HDRP MaskMap)
    let mut mat_entries = Vec::new();
    for (mid, mat) in &engine.state.materials {
        let mut tex_albedo = None;
        let mut tex_normal = None;
        let mut tex_mask = None;
        if let Some(ref rec) = mat.texture {
            let maps = generate_texture_maps_min_res(rec, pbr_res);
            let ao_opt = mat_ao_rgba.get(mid).filter(|a| a.len() == (maps.width * maps.height * 4) as usize).map(|v| v.as_slice());
            let a_path = format!("Textures/T_{}_{}_Albedo.png", safe, mid);
            let n_path = format!("Textures/T_{}_{}_Normal.png", safe, mid);
            let m_path = format!("Textures/T_{}_{}_MaskMap.png", safe, mid);
            zip.add(&a_path, encode_png(maps.width, maps.height, &maps.albedo));
            zip.add(&n_path, encode_png(maps.width, maps.height, &maps.normal));
            zip.add(&m_path, generate_unity_maskmap_png(&maps.roughness, ao_opt, maps.width, maps.height, mat.metallic));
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

    // 5. Unity Editor Auto-Setup Script (reads manifest_unity.json -> builds LODGroup Prefab, Materials, Colliders, Sockets & AnimatorController + Events)
    let cs = format!(
r#"// Auto-generated by MeshForge — Drop folder into Unity Assets/ and click Tools > MeshForge > Import {safe}
#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;

public static class MeshForgeImport_{safe}
{{
    [Serializable] private class MFMaterial {{ public string id; public string albedo_tex; public string normal_tex; public string maskmap_tex; public float smoothness; public float metallic; }}
    [Serializable] private class MFSocket {{ public string id; public float[] pos; public float[] rot; public string parent; }}
    [Serializable] private class MFCollider {{ public string @object; public string kind; }}
    [Serializable] private class MFAnimEvent {{ public float time; public string name; public string arg; }}
    [Serializable] private class MFClip {{ public string name; public float duration; public MFAnimEvent[] events; }}
    [Serializable] private class MFManifest {{ public MFMaterial[] materials; public MFSocket[] sockets; public MFCollider[] colliders; public MFClip[] clips; }}

    private static Transform FindDeep(Transform root, string targetName)
    {{
        if (string.IsNullOrEmpty(targetName)) return null;
        string leaf = targetName.Contains(":") ? targetName.Substring(targetName.IndexOf(':') + 1) : targetName;
        foreach (var t in root.GetComponentsInChildren<Transform>(true))
            if (t.name == targetName || t.name == leaf) return t;
        return null;
    }}

    private static void ConfigureTex(string path, bool isNormal, bool isLinear)
    {{
        if (string.IsNullOrEmpty(path)) return;
        var imp = AssetImporter.GetAtPath(path) as TextureImporter;
        if (imp == null) return;
        bool dirty = false;
        if (isNormal && imp.textureType != TextureImporterType.NormalMap) {{ imp.textureType = TextureImporterType.NormalMap; dirty = true; }}
        if (isLinear && imp.sRGBTexture) {{ imp.sRGBTexture = false; dirty = true; }}
        if (dirty) imp.SaveAndReimport();
    }}

    [MenuItem("Tools/MeshForge/Build Prefab & Animator ({safe})")]
    public static void BuildAsset()
    {{
        string baseDir = "Assets/MeshForge_{safe}";
        var lod0 = AssetDatabase.LoadAssetAtPath<GameObject>(baseDir + "/Models/{safe}_LOD0.glb");
        var lod1 = AssetDatabase.LoadAssetAtPath<GameObject>(baseDir + "/Models/{safe}_LOD1.glb");
        var lod2 = AssetDatabase.LoadAssetAtPath<GameObject>(baseDir + "/Models/{safe}_LOD2.glb");
        if (lod0 == null) {{ Debug.LogError("[MeshForge] Missing LOD0 GLB at " + baseDir); return; }}

        MFManifest manifest = null;
        string manPath = Path.Combine(Application.dataPath, "MeshForge_{safe}/manifest_unity.json");
        if (File.Exists(manPath))
            manifest = JsonUtility.FromJson<MFManifest>(File.ReadAllText(manPath));

        var root = new GameObject("{safe}_Prefab");
        var lodGroup = root.AddComponent<LODGroup>();
        var i0 = (GameObject)PrefabUtility.InstantiatePrefab(lod0, root.transform);
        i0.name = "LOD0";
        var lods = new List<LOD> {{ new LOD(0.45f, i0.GetComponentsInChildren<Renderer>()) }};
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

        // Apply URP/HDRP texture maps, sockets, and colliders from manifest_unity.json
        if (manifest != null) {{
            if (manifest.materials != null) {{
                var matById = new Dictionary<string, MFMaterial>();
                foreach (var m in manifest.materials) {{
                    if (string.IsNullOrEmpty(m.id)) continue;
                    matById[m.id] = m;
                    if (!string.IsNullOrEmpty(m.normal_tex)) ConfigureTex(baseDir + "/" + m.normal_tex, true, true);
                    if (!string.IsNullOrEmpty(m.maskmap_tex)) ConfigureTex(baseDir + "/" + m.maskmap_tex, false, true);
                }}
                foreach (var rend in root.GetComponentsInChildren<Renderer>(true)) {{
                    foreach (var sm in rend.sharedMaterials) {{
                        if (sm != null && matById.TryGetValue(sm.name, out var md)) {{
                            if (!string.IsNullOrEmpty(md.albedo_tex)) {{
                                var tex = AssetDatabase.LoadAssetAtPath<Texture2D>(baseDir + "/" + md.albedo_tex);
                                if (tex != null) {{ sm.SetTexture("_BaseMap", tex); sm.mainTexture = tex; }}
                            }}
                            if (!string.IsNullOrEmpty(md.normal_tex)) {{
                                var nrm = AssetDatabase.LoadAssetAtPath<Texture2D>(baseDir + "/" + md.normal_tex);
                                if (nrm != null) sm.SetTexture("_BumpMap", nrm);
                            }}
                            if (!string.IsNullOrEmpty(md.maskmap_tex)) {{
                                var msk = AssetDatabase.LoadAssetAtPath<Texture2D>(baseDir + "/" + md.maskmap_tex);
                                if (msk != null) sm.SetTexture("_MaskMap", msk);
                            }}
                        }}
                    }}
                }}
            }}
            if (manifest.sockets != null) {{
                foreach (var sk in manifest.sockets) {{
                    if (string.IsNullOrEmpty(sk.id) || FindDeep(root.transform, sk.id) != null) continue;
                    var go = new GameObject(sk.id);
                    var par = FindDeep(i0.transform, sk.parent) ?? root.transform;
                    go.transform.SetParent(par, false);
                    if (sk.pos != null && sk.pos.Length >= 3) go.transform.localPosition = new Vector3(sk.pos[0], sk.pos[1], sk.pos[2]);
                    if (sk.rot != null && sk.rot.Length >= 3) go.transform.localEulerAngles = new Vector3(sk.rot[0], sk.rot[1], sk.rot[2]);
                }}
            }}
            if (manifest.colliders != null) {{
                foreach (var col in manifest.colliders) {{
                    var t = FindDeep(i0.transform, col.@object);
                    if (t == null) continue;
                    if (col.kind == "box" || col.kind == "hitbox" || col.kind == "hurtbox") {{
                        var c = t.gameObject.AddComponent<BoxCollider>();
                        c.isTrigger = (col.kind == "hitbox" || col.kind == "hurtbox");
                    }} else if (col.kind == "capsule") {{
                        t.gameObject.AddComponent<CapsuleCollider>();
                    }} else {{
                        var mc = t.gameObject.AddComponent<MeshCollider>();
                        mc.convex = (col.kind == "convex");
                    }}
                }}
            }}
        }}

        // Create AnimatorController with all imported clips & AnimationEvents from manifest_unity.json
        var clipEvents = new Dictionary<string, MFAnimEvent[]>();
        if (manifest != null && manifest.clips != null)
            foreach (var c in manifest.clips)
                if (!string.IsNullOrEmpty(c.name) && c.events != null) clipEvents[c.name] = c.events;

        var ctrlPath = baseDir + "/{safe}_Animator.controller";
        var ctrl = AnimatorController.CreateAnimatorControllerAtPath(ctrlPath);
        var sm = ctrl.layers[0].stateMachine;
        foreach (var obj in AssetDatabase.LoadAllAssetsAtPath(baseDir + "/Models/{safe}_LOD0.glb")) {{
            if (obj is AnimationClip clip && !clip.name.StartsWith("__preview__")) {{
                if (clipEvents.TryGetValue(clip.name, out var evs) && evs.Length > 0) {{
                    var uevs = new AnimationEvent[evs.Length];
                    for (int ei = 0; ei < evs.Length; ei++)
                        uevs[ei] = new AnimationEvent {{ time = evs[ei].time, functionName = evs[ei].name, stringParameter = evs[ei].arg ?? "" }};
                    AnimationUtility.SetAnimationEvents(clip, uevs);
                }}
                var st = sm.AddState(clip.name);
                st.motion = clip;
            }}
        }}
        var anim = root.GetComponentInChildren<Animator>() ?? root.AddComponent<Animator>();
        anim.runtimeAnimatorController = ctrl;

        PrefabUtility.SaveAsPrefabAsset(root, baseDir + "/{safe}.prefab");
        UnityEngine.Object.DestroyImmediate(root);
        AssetDatabase.SaveAssets();
        Debug.Log("[MeshForge] Built Unity Prefab, Colliders, Sockets & AnimatorController for {safe}!");
    }}
}}
#endif
"#,
        safe = safe
    );
    zip.add_text(format!("Editor/MeshForgeImport_{}.cs", safe), cs);
    zip
}
