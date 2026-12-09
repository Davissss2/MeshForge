// MeshForge Multi-Engine AAA Game Exporter: Godot 4 + Unreal Engine 5 + Roblox Studio (0 extra deps)
// Generates ready-to-import asset packs (.zip or direct folder):
// - Godot 4: .glb (-col/-convcol/-colonly/-navmesh + skins/anims/morphs) + LOD1/2 + .gdshader + .tscn + .gd + ORM + Flipbook
// - Unreal 5: .glb (UBX_/UCX_/USP_ + skins/anims/morphs) + LOD1/2 + HLSL Custom Material + import_ue5.py + T_*_ORM + SubUV Flipbook
// - Roblox Studio: 20k-tri-safe .glb + .obj + .rbxmx (Attachments + Flipbook ParticleEmitters) + _Setup.luau + SurfaceAppearance maps

use serde_json::json;
use std::fs;
use std::path::Path;

use crate::export::{export_glb_ex, export_obj, GlbExportOptions};
use crate::lod::{generate_metalness_png, generate_orm_png, ZipBuilder};
use crate::scene::SceneEngine;
use crate::textures::{encode_png, get_cached_texture_png, hex_to_rgb_f32};
use crate::vfx::{render_vfx_flipbook_png, VfxStack};

// Collect repeated/scattered mesh groups for Godot MultiMeshInstance3D / Unreal HISM GPU instancing
fn collect_instanced_groups(engine: &SceneEngine) -> serde_json::Value {
    let mut groups: std::collections::BTreeMap<String, Vec<serde_json::Value>> = std::collections::BTreeMap::new();
    for o in &engine.state.objects {
        if !o.visible || o.kind == "terrain" || o.kind == "plane" { continue; }
        let key = format!("{}_{}", o.kind, o.material);
        groups.entry(key).or_default().push(json!({
            "id": o.id, "pos": o.pos, "rot": o.rot, "scale": o.scale
        }));
    }
    let multi: serde_json::Map<String, serde_json::Value> = groups
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .map(|(k, v)| (k, json!(v)))
        .collect();
    json!(multi)
}

// Bake Heightmap (grayscale PNG) + RGBA Splatmap (R=grass, G=rock/slope, B=sand/low, A=snow/peak) for any `terrain` object
fn bake_terrain_maps(engine: &SceneEngine) -> Vec<(String, Vec<u8>, Vec<u8>)> {
    let mut out = Vec::new();
    for o in &engine.state.objects {
        if o.kind != "terrain" { continue; }
        let m = engine.get_object_mesh(o);
        if m.positions.len() < 9 { continue; }
        let (mn, mx) = m.bounds();
        let res = 128usize;
        let dx = (mx.x - mn.x).max(0.01);
        let dy = (mx.y - mn.y).max(0.01);
        let dz = (mx.z - mn.z).max(0.01);
        let mut hgrid = vec![0.0f32; res * res];
        let mut cgrid = vec![0u32; res * res];
        for p in &m.positions {
            let ix = (((p[0] - mn.x) / dx) * (res - 1) as f32).round().clamp(0.0, (res - 1) as f32) as usize;
            let iz = (((p[2] - mn.z) / dz) * (res - 1) as f32).round().clamp(0.0, (res - 1) as f32) as usize;
            let h = ((p[1] - mn.y) / dy).clamp(0.0, 1.0);
            hgrid[iz * res + ix] += h;
            cgrid[iz * res + ix] += 1;
        }
        for i in 0..(res * res) {
            if cgrid[i] > 0 { hgrid[i] /= cgrid[i] as f32; }
        }
        let mut h_rgba = vec![255u8; res * res * 4];
        let mut s_rgba = vec![0u8; res * res * 4];
        for z in 0..res {
            for x in 0..res {
                let i = z * res + x;
                let h = hgrid[i];
                let hl = hgrid[z * res + x.saturating_sub(1)];
                let hr = hgrid[z * res + (x + 1).min(res - 1)];
                let hu = hgrid[z.saturating_sub(1) * res + x];
                let hd = hgrid[(z + 1).min(res - 1) * res + x];
                let slope = ((hr - hl).hypot(hd - hu) * 4.5).clamp(0.0, 1.0);
                let hb = (h * 255.0).round() as u8;
                h_rgba[i * 4] = hb; h_rgba[i * 4 + 1] = hb; h_rgba[i * 4 + 2] = hb; h_rgba[i * 4 + 3] = 255;

                let sand = (1.0 - (h / 0.25).clamp(0.0, 1.0)) * (1.0 - slope);
                let snow = ((h - 0.72) / 0.25).clamp(0.0, 1.0) * (1.0 - slope * 0.6);
                let rock = slope;
                let grass = (1.0 - sand - snow - rock).max(0.0);
                let sum = (grass + rock + sand + snow).max(1e-4);
                s_rgba[i * 4] = ((grass / sum) * 255.0).round() as u8;
                s_rgba[i * 4 + 1] = ((rock / sum) * 255.0).round() as u8;
                s_rgba[i * 4 + 2] = ((sand / sum) * 255.0).round() as u8;
                s_rgba[i * 4 + 3] = ((snow / sum) * 255.0).round() as u8;
            }
        }
        out.push((safe_name(&o.id), encode_png(res as u32, res as u32, &h_rgba), encode_png(res as u32, res as u32, &s_rgba)));
    }
    out
}

fn safe_name(s: &str) -> String {
    let clean: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if clean.is_empty() { "asset".into() } else { clean }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// --- 1. GODOT 4 NATIVE `.gdshader` GENERATOR (Translates VfxStack 1:1 to Godot Spatial Shader!) ---
pub fn generate_godot_vfx_shader(stack: &VfxStack) -> String {
    let blend_mode = if stack.blend == "alpha" { "blend_mix" } else { "blend_add" };
    let mut s = String::new();
    s.push_str(&format!(
        r#"// Auto-generated by MeshForge AAA VFX Studio -> Godot 4 Spatial Shader
// Stack: {id} ({layers} layers, loop={dur:.2}s)
shader_type spatial;
render_mode unshaded, cull_disabled, {blend}, depth_draw_never;

uniform float speed : hint_range(0.0, 4.0) = 1.0;
uniform float master_intensity : hint_range(0.0, 5.0) = 1.0;
uniform float loop_duration = {dur:.3};

float hash21(vec2 p, float seed) {{
	p = fract(p * vec2(123.34 + seed * 1.17, 456.21 - seed * 0.73));
	p += dot(p, p + 45.32 + seed);
	return fract(p.x * p.y);
}}
float vnoise(vec2 p, float seed) {{
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(
		mix(hash21(i, seed), hash21(i + vec2(1.0, 0.0), seed), u.x),
		mix(hash21(i + vec2(0.0, 1.0), seed), hash21(i + vec2(1.0, 1.0), seed), u.x),
		u.y
	);
}}
float fbm(vec2 p, float seed) {{
	float sum = 0.0; float amp = 0.5;
	for (int i = 0; i < 4; i++) {{
		sum += vnoise(p, seed + float(i) * 19.0) * amp;
		p = p * 2.03 + vec2(11.7, -7.3);
		amp *= 0.5;
	}}
	return sum / 0.9375;
}}
float ridged(vec2 p, float seed) {{
	float sum = 0.0; float amp = 0.55; float norm = 0.0;
	for (int i = 0; i < 4; i++) {{
		float n = 1.0 - abs(vnoise(p, seed + float(i) * 29.0) * 2.0 - 1.0);
		sum += n * n * amp; norm += amp;
		p = p * 2.1 + vec2(5.3, 9.1); amp *= 0.5;
	}}
	return sum / norm;
}}
vec2 voronoi(vec2 x, float seed) {{
	vec2 n = floor(x);
	float d1 = 8.0; float d2 = 8.0;
	for (int j = -1; j <= 1; j++) {{
		for (int i = -1; i <= 1; i++) {{
			vec2 g = n + vec2(float(i), float(j));
			vec2 o = vec2(hash21(g, seed), hash21(g, seed + 17.0));
			float d = length(g + o - x);
			if (d < d1) {{ d2 = d1; d1 = d; }} else if (d < d2) {{ d2 = d; }}
		}}
	}}
	return vec2(d1, d2 - d1);
}}

void fragment() {{
	float t = TIME * speed;
	vec3 acc_rgb = vec3(0.0);
	float acc_a = 0.0;
	vec2 ext_warp = vec2(0.0);
"#,
        id = stack.id,
        layers = stack.layers.len(),
        dur = stack.duration.max(0.2),
        blend = blend_mode
    ));

    for (idx, l) in stack.layers.iter().enumerate() {
        if !l.enabled { continue; }
        let c1 = hex_to_rgb_f32(&l.c1);
        let c2 = hex_to_rgb_f32(&l.c2);
        let pat_expr = match l.pattern.as_str() {
            "voronoi" | "cells" => "clamp((1.0 - smoothstep(0.02, 0.24, voronoi(s, seed).y)) * 0.85 + pow(clamp(1.0 - voronoi(s, seed).x, 0.0, 1.0), 2.0) * 0.45, 0.0, 1.0)",
            "ridged" | "lightning" => "pow(smoothstep(0.42, 0.92, ridged(s, seed)), 1.5)",
            "ring" | "shockwave" => "clamp((1.0 - smoothstep(0.015, 0.14, abs(length(uv - 0.5) * 2.0 - (0.14 + lu * 0.78)))) * (1.0 - smoothstep(0.85, 1.0, length(uv - 0.5) * 2.0)), 0.0, 1.0)",
            "radial" | "glow" => "pow(max(1.0 - smoothstep(0.08, 0.92, length(uv - 0.5) * 2.0), 0.0), 1.65)",
            "slash" | "arc" => "clamp((smoothstep(0.0, 0.75, 1.0 - abs(uv.y - 0.52) * 2.15) * (0.35 + 0.85 * ridged(s * vec2(2.2, 1.4), seed))) * (0.25 + 0.95 * smoothstep(lu * 1.15 - 0.72, lu * 1.15 - 0.06, UV.x)), 0.0, 1.0)",
            "swirl" | "vortex" => "clamp((sin((atan(uv.y - 0.5, uv.x - 0.5) + length(uv - 0.5) * 8.4 - t * 2.6) * max(sc.x, 2.0)) * 0.5 + 0.5) * smoothstep(0.06, 0.28, length(uv - 0.5) * 2.0) * (1.0 - smoothstep(0.68, 0.98, length(uv - 0.5) * 2.0)), 0.0, 1.0)",
            "flames" | "fire" => "clamp((fbm(s, seed) * 0.72 + ridged(s * vec2(1.7, 1.5), seed + 7.0) * 0.45) * pow(max(1.0 - smoothstep(0.12, 0.92, UV.y), 0.0), 0.95) * (1.0 - smoothstep(0.22, 0.48, abs(UV.x - 0.5))) * 1.25, 0.0, 1.0)",
            "sparks" | "stars" => "clamp(pow(1.0 - smoothstep(0.0, 0.16, voronoi(s, seed).x), 3.0) * 1.3, 0.0, 1.0)",
            "hex" | "rune" => "clamp(smoothstep(0.41, 0.49, max(abs(fract(s.x + 0.5) - 0.5), abs(fract(s.x + 0.5) - 0.5) * 0.5 + abs(fract(s.y * 1.1547 + 0.5) - 0.5) * 0.866)), 0.0, 1.0)",
            "scanline" => "clamp(0.25 + 0.75 * pow(sin(s.y * 6.28318) * 0.5 + 0.5, 2.0), 0.0, 1.0)",
            "gradient" => "clamp(1.0 - UV.y, 0.0, 1.0)",
            _ => "smoothstep(0.22, 0.82, fbm(s, seed))",
        };

        let env_code = if l.interval > 0.001 {
            let ad = if l.dur > 0.001 { l.dur } else { l.interval };
            format!(
                "float lt = mod(max(t - {st:.3}, 0.0), {iv:.3}); float active = step({st:.3}, t) * step(lt, {ad:.3}); float lu = clamp(lt / {ad:.3}, 0.0, 1.0); float env_a = active * smoothstep(0.0, 0.12, lu) * (1.0 - smoothstep(0.75, 1.0, lu));",
                st = l.start, iv = l.interval, ad = ad
            )
        } else if l.dur > 0.001 {
            format!(
                "float lt = mod(max(t - {st:.3}, 0.0), max(loop_duration, {d:.3})); float active = step({st:.3}, t) * step(lt, {d:.3}); float lu = clamp(lt / {d:.3}, 0.0, 1.0); float env_a = active * smoothstep(0.0, 0.12, lu) * (1.0 - smoothstep(0.75, 1.0, lu));",
                st = l.start, d = l.dur
            )
        } else {
            format!("float lu = mod(max(t - {:.3}, 0.0), max(loop_duration, 1.0)) / max(loop_duration, 1.0); float env_a = step({:.3}, t);", l.start, l.start)
        };

        let comp_code = match l.blend.as_str() {
            "distort" => format!("ext_warp += vec2(val - 0.5, fbm(s + vec2(3.1, 1.7), seed) - 0.5) * {:.3} * env_a * 0.22;", l.opacity),
            "mul" | "mask" => format!("float m = mix(1.0, val * env_a, {:.3}); acc_rgb *= m; acc_a *= m;", l.opacity),
            "erode" | "sub" => format!("float sk = clamp(val * {:.3} * env_a, 0.0, 1.0); acc_a = max(0.0, acc_a - sk); acc_rgb *= (1.0 - sk * 0.85);", l.opacity),
            "alpha" | "over" => "acc_rgb = mix(acc_rgb, lrgb, la); acc_a = clamp(acc_a + la * (1.0 - acc_a), 0.0, 1.0);".into(),
            "screen" => "acc_rgb += clamp(lrgb * la, 0.0, 1.0) * (1.0 - clamp(acc_rgb, 0.0, 1.0)); acc_a = clamp(acc_a + la * (1.0 - acc_a), 0.0, 1.0);".into(),
            _ => "acc_rgb += lrgb * la; acc_a = clamp(acc_a + la * 0.85, 0.0, 1.0);".into(),
        };

        s.push_str(&format!(
            r#"	{{ // Layer {idx}: {lid} ({pat} / {bl})
		{env}
		vec2 uv = UV + ext_warp;
		float ang = radians({rot:.2} * t);
		if (abs(ang) > 0.0001) {{ vec2 d = uv - 0.5; uv = vec2(0.5 + d.x * cos(ang) - d.y * sin(ang), 0.5 + d.x * sin(ang) + d.y * cos(ang)); }}
		vec2 puv = {polar};
		vec2 sc = vec2({sx:.3}, {sy:.3});
		float seed = {seed}.0;
		vec2 s = puv * sc + vec2({px:.3}, {py:.3}) * t;
		if ({warp:.3} > 0.001) {{ s += vec2(fbm(s + vec2(2.3, -1.7), seed + 101.0) - 0.5, fbm(s + vec2(-4.1, 3.1), seed + 211.0) - 0.5) * {warp:.3} * 2.2; }}
		float val = {pat_expr};
		float th = lu * {erode:.3} * 0.92;
		float la = ({erode:.3} > 0.001) ? smoothstep(th, th + 0.14, val) : val;
		float eb = ({erode:.3} > 0.001) ? smoothstep(th - 0.03, th + 0.06, val) * (1.0 - smoothstep(th + 0.06, th + 0.18, val)) * {edge:.3} : 0.0;
		la = clamp(la * {op:.3} * env_a, 0.0, 1.0);
		vec3 lrgb = mix(vec3({r1:.3}, {g1:.3}, {b1:.3}), vec3({r2:.3}, {g2:.3}, {b2:.3}), clamp(val * 1.15, 0.0, 1.0)) * {int:.3} * (1.0 + eb * 2.2);
		{comp}
	}}
"#,
            idx = idx, lid = l.id, pat = l.pattern, bl = l.blend,
            env = env_code, rot = l.rot,
            polar = if l.polar { "vec2(fract(atan(uv.y - 0.5, uv.x - 0.5) / 6.2831853), length(uv - 0.5) * 2.0)" } else { "uv" },
            sx = l.scale[0], sy = l.scale[1], seed = l.seed, px = l.pan[0], py = l.pan[1],
            warp = l.warp, pat_expr = pat_expr, erode = l.erode, edge = l.edge_glow, op = l.opacity,
            r1 = c1[0], g1 = c1[1], b1 = c1[2], r2 = c2[0], g2 = c2[1], b2 = c2[2],
            int = l.intensity, comp = comp_code
        ));
    }

    s.push_str(
        r#"	ALBEDO = acc_rgb * master_intensity;
	EMISSION = acc_rgb * master_intensity;
	ALPHA = clamp(acc_a, 0.0, 1.0);
}
"#,
    );
    s
}

// --- 2. UNREAL ENGINE 5 HLSL CUSTOM MATERIAL EXPRESSION GENERATOR ---
pub fn generate_unreal_vfx_hlsl(stack: &VfxStack) -> String {
    let mut s = format!(
        r#"// Auto-generated by MeshForge AAA VFX Studio -> Unreal Engine 5 Custom Material Node (HLSL)
// Inputs in UE5 Custom Node: UV (float2), Time (float) -> Output: CMOT Float4 (RGB=HDR Emissive, A=Opacity)
// Stack: {id} ({n} layers, loop={dur:.2}s, Blend={blend})
struct MF {{
    static float hash21(float2 p, float seed) {{
        p = frac(p * float2(123.34 + seed * 1.17, 456.21 - seed * 0.73));
        p += dot(p, p + 45.32 + seed);
        return frac(p.x * p.y);
    }}
    static float vnoise(float2 p, float seed) {{
        float2 i = floor(p); float2 f = frac(p);
        float2 u = f * f * (3.0 - 2.0 * f);
        return lerp(lerp(hash21(i, seed), hash21(i + float2(1,0), seed), u.x),
                    lerp(hash21(i + float2(0,1), seed), hash21(i + float2(1,1), seed), u.x), u.y);
    }}
    static float fbm(float2 p, float seed) {{
        float sum = 0.0; float a = 0.5;
        for (int i = 0; i < 4; i++) {{ sum += vnoise(p, seed + i * 19.0) * a; p = p * 2.03 + float2(11.7, -7.3); a *= 0.5; }}
        return sum / 0.9375;
    }}
}};
float3 accRgb = float3(0, 0, 0);
float accA = 0.0;
float2 extWarp = float2(0, 0);
float loopDur = {dur:.3};
"#,
        id = stack.id, n = stack.layers.len(), dur = stack.duration.max(0.2), blend = stack.blend
    );

    for (i, l) in stack.layers.iter().enumerate() {
        if !l.enabled { continue; }
        let c1 = hex_to_rgb_f32(&l.c1);
        let c2 = hex_to_rgb_f32(&l.c2);
        s.push_str(&format!(
            r#"{{ // Layer {i}: {lid} ({pat} / {bl})
    float lt = ({iv:.3} > 0.001) ? fmod(max(Time - {st:.3}, 0.0), {iv:.3}) : fmod(max(Time - {st:.3}, 0.0), max(loopDur, 1.0));
    float lu = saturate(lt / max({ad:.3}, 0.001));
    float envA = step({st:.3}, Time) * (({iv:.3} > 0.001 || {d:.3} > 0.001) ? step(lt, {ad:.3}) * smoothstep(0.0, 0.12, lu) * (1.0 - smoothstep(0.75, 1.0, lu)) : 1.0);
    float2 uv = UV + extWarp;
    float2 sc = float2({sx:.3}, {sy:.3});
    float2 st = uv * sc + float2({px:.3}, {py:.3}) * Time;
    float val = smoothstep(0.2, 0.85, MF::fbm(st, {seed}.0));
    float la = saturate((({er:.3} > 0.001) ? smoothstep(lu * {er:.3} * 0.9, lu * {er:.3} * 0.9 + 0.14, val) : val) * {op:.3} * envA);
    float3 lrgb = lerp(float3({r1:.3},{g1:.3},{b1:.3}), float3({r2:.3},{g2:.3},{b2:.3}), saturate(val * 1.15)) * {int:.3};
    {apply}
}}
"#,
            i = i, lid = l.id, pat = l.pattern, bl = l.blend,
            iv = l.interval, st = l.start, d = l.dur,
            ad = if l.dur > 0.001 { l.dur } else if l.interval > 0.001 { l.interval } else { stack.duration.max(1.0) },
            sx = l.scale[0], sy = l.scale[1], px = l.pan[0], py = l.pan[1], seed = l.seed,
            er = l.erode, op = l.opacity, r1 = c1[0], g1 = c1[1], b1 = c1[2], r2 = c2[0], g2 = c2[1], b2 = c2[2],
            int = l.intensity,
            apply = match l.blend.as_str() {
                "distort" => format!("extWarp += (val - 0.5) * {:.3} * envA * 0.2;", l.opacity),
                "mul" | "mask" => format!("float m = lerp(1.0, val * envA, {:.3}); accRgb *= m; accA *= m;", l.opacity),
                _ => "accRgb += lrgb * la; accA = saturate(accA + la * 0.85);".into(),
            }
        ));
    }
    s.push_str("return float4(accRgb, saturate(accA));\n");
    s
}

// --- BUILD GODOT 4 PACK ---
pub fn build_godot_pack(engine: &SceneEngine, asset_name: &str) -> ZipBuilder {
    let name = safe_name(asset_name);
    let mut zip = ZipBuilder::new();

    // 1. Primary GLB with Godot 4 collision suffixes (-col/-convcol/-colonly/-navmesh), skins, anims, morphs & sockets
    let glb0 = export_glb_ex(engine, &GlbExportOptions { target_engine: "godot".into(), lod_ratio: 1.0, max_tris: 0 });
    zip.add_bytes(format!("{}.glb", name), glb0);

    // Auto-LOD1 & LOD2
    let glb1 = export_glb_ex(engine, &GlbExportOptions { target_engine: "godot".into(), lod_ratio: 0.5, max_tris: 0 });
    zip.add_bytes(format!("lods/{}_LOD1.glb", name), glb1);
    let glb2 = export_glb_ex(engine, &GlbExportOptions { target_engine: "godot".into(), lod_ratio: 0.25, max_tris: 0 });
    zip.add_bytes(format!("lods/{}_LOD2.glb", name), glb2);

    // 2. Native Godot 4 `.gdshader` + 4x4 Flipbook PNG for every VFX stack
    for (vid, stack) in &engine.state.vfx_stacks {
        let sname = safe_name(vid);
        zip.add_text(format!("shaders/{}.gdshader", sname), generate_godot_vfx_shader(stack));
        let fb = render_vfx_flipbook_png(stack, 4, 4, 128, stack.duration);
        zip.add_bytes(format!("vfx/{}_flipbook_4x4.png", sname), fb);
    }

    // 3. Packed ORM + Albedo + Normal PBR textures for Godot StandardMaterial3D
    for (mid, mat) in &engine.state.materials {
        if mid == "default" && mat.texture.is_none() { continue; }
        let mname = safe_name(mid);
        zip.add_bytes(format!("textures/{}_orm.png", mname), generate_orm_png(mat, 512));
        if let Some(ref rec) = mat.texture {
            zip.add_bytes(format!("textures/{}_albedo.png", mname), (*get_cached_texture_png(rec, "albedo")).clone());
            zip.add_bytes(format!("textures/{}_normal.png", mname), (*get_cached_texture_png(rec, "normal")).clone());
        }
    }

    // 4. Godot 4 Controller GDScript (AnimationPlayer events + Blendshapes + VFX shaders)
    let mut gd = format!(
        "extends Node3D\n# Auto-generated by MeshForge for Godot 4\n\n@onready var anim_player: AnimationPlayer = find_child(\"AnimationPlayer\", true, false)\n\nfunc _ready() -> void:\n\tif anim_player and anim_player.get_animation_list().size() > 0:\n\t\tanim_player.play(anim_player.get_animation_list()[0])\n\nfunc on_anim_event(event_name: String, arg: String) -> void:\n\tprint(\"[MeshForge Event] \", event_name, \" -> \", arg)\n\nfunc set_blendshape(mesh_name: String, shape_name: String, weight: float) -> void:\n\tvar mi := find_child(mesh_name, true, false) as MeshInstance3D\n\tif mi:\n\t\tvar idx := mi.find_blend_shape_by_name(shape_name)\n\t\tif idx >= 0:\n\t\t\tmi.set_blend_shape_value(idx, weight)\n\n# Animation Event Schedule (wire to AnimationPlayer Call Method Track):\nconst ANIM_EVENTS := {{\n"
    );
    for (cname, clip) in &engine.state.clips {
        gd.push_str(&format!("\t\"{}\": [\n", cname));
        for ev in &clip.events {
            gd.push_str(&format!("\t\t{{\"time\": {:.3}, \"event\": \"{}\", \"arg\": \"{}\"}},\n", ev.time, ev.name, ev.arg));
        }
        gd.push_str("\t],\n");
    }
    gd.push_str("}\n");
    zip.add_text(format!("{}_controller.gd", name), gd);

    // 5. Ready-to-open Godot 4 Scene `.tscn`
    let mut tscn = format!(
        "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"PackedScene\" path=\"./{name}.glb\" id=\"1_model\"]\n[ext_resource type=\"Script\" path=\"./{name}_controller.gd\" id=\"2_script\"]\n\n[node name=\"{name}\" type=\"Node3D\"]\nscript = ExtResource(\"2_script\")\n\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"1_model\")]\n",
        name = name
    );
    for sk in &engine.state.sockets {
        tscn.push_str(&format!(
            "\n[node name=\"{id}\" type=\"Marker3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, {x:.4}, {y:.4}, {z:.4})\n",
            id = safe_name(&sk.id), x = sk.pos[0], y = sk.pos[1], z = sk.pos[2]
        ));
    }
    for em in &engine.state.emitters {
        tscn.push_str(&format!(
            "\n[node name=\"Particles_{id}\" type=\"GPUParticles3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, {x:.4}, {y:.4}, {z:.4})\namount = {cnt}\nlifetime = {life:.2}\none_shot = {oneshot}\n",
            id = safe_name(&em.id), x = em.pos[0], y = em.pos[1], z = em.pos[2], cnt = em.count, life = em.lifetime,
            oneshot = if em.interval > 0.001 { "true" } else { "false" }
        ));
    }
    zip.add_text(format!("{}.tscn", name), tscn);

    // MultiMesh GPU Instancing table + Terrain Heightmap/Splatmap
    let mm = collect_instanced_groups(engine);
    if mm.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
        zip.add_text("multimesh_instances.json", serde_json::to_string_pretty(&mm).unwrap_or_default());
    }
    for (tid, hmap, smap) in bake_terrain_maps(engine) {
        zip.add_bytes(format!("textures/{}_heightmap.png", tid), hmap);
        zip.add_bytes(format!("textures/{}_splatmap.png", tid), smap);
    }

    zip.add_text(
        "README_GODOT4.txt",
        format!(
            "MeshForge -> Godot 4 Asset Pack ({name})\n========================================\n1. Copy this folder into res://assets/{name}/\n2. Open {name}.tscn (collisions -col/-convcol/-colonly/-navmesh, skeletons, blendshapes & animations auto-import!)\n3. Assign shaders/*.gdshader onto VFX MeshInstance3D Material Overrides (enable Glow in WorldEnvironment for HDR bloom).\n4. Use vfx/*_flipbook_4x4.png on GPUParticles3D (ParticlesMaterial -> Anim Speed=1, H/V Frames=4).\n",
            name = name
        ),
    );
    zip
}

// --- BUILD UNREAL ENGINE 5 PACK ---
pub fn build_unreal_pack(engine: &SceneEngine, asset_name: &str) -> ZipBuilder {
    let name = safe_name(asset_name);
    let mut zip = ZipBuilder::new();

    // 1. Primary GLB with UE5 UBX_/UCX_/USP_ collision proxies, skins, anims, morphs & sockets
    let glb0 = export_glb_ex(engine, &GlbExportOptions { target_engine: "unreal".into(), lod_ratio: 1.0, max_tris: 0 });
    zip.add_bytes(format!("{}_LOD0.glb", name), glb0);
    let glb1 = export_glb_ex(engine, &GlbExportOptions { target_engine: "unreal".into(), lod_ratio: 0.5, max_tris: 0 });
    zip.add_bytes(format!("LODs/{}_LOD1.glb", name), glb1);
    let glb2 = export_glb_ex(engine, &GlbExportOptions { target_engine: "unreal".into(), lod_ratio: 0.25, max_tris: 0 });
    zip.add_bytes(format!("LODs/{}_LOD2.glb", name), glb2);

    // 2. HLSL Custom Material Expressions + SubUV 4x4 Flipbooks for Niagara
    for (vid, stack) in &engine.state.vfx_stacks {
        let sname = safe_name(vid);
        zip.add_text(format!("Materials/MF_{}.hlsl", sname), generate_unreal_vfx_hlsl(stack));
        let fb = render_vfx_flipbook_png(stack, 4, 4, 128, stack.duration);
        zip.add_bytes(format!("Textures/T_{}_Flipbook_4x4.png", sname), fb);
    }

    // 3. UE5 T_*_D / T_*_N / T_*_ORM Packed Textures
    for (mid, mat) in &engine.state.materials {
        if mid == "default" && mat.texture.is_none() { continue; }
        let mname = safe_name(mid);
        zip.add_bytes(format!("Textures/T_{}_ORM.png", mname), generate_orm_png(mat, 512));
        if let Some(ref rec) = mat.texture {
            zip.add_bytes(format!("Textures/T_{}_D.png", mname), (*get_cached_texture_png(rec, "albedo")).clone());
            zip.add_bytes(format!("Textures/T_{}_N.png", mname), (*get_cached_texture_png(rec, "normal")).clone());
        }
    }

    // 4. Structured Manifest JSON (Sockets, Morph Targets, AnimNotifies, VFX Layers)
    let manifest = json!({
        "generator": "MeshForge Multi-Engine Exporter",
        "target": "Unreal Engine 5",
        "asset": name,
        "sockets": engine.state.sockets,
        "rigs": engine.state.rigs.keys().collect::<Vec<_>>(),
        "clips": engine.state.clips.iter().map(|(k, c)| json!({
            "name": k, "duration": c.duration, "notifies": c.events
        })).collect::<Vec<_>>(),
        "vfx_stacks": engine.state.vfx_stacks.keys().collect::<Vec<_>>(),
        "niagara_emitters": engine.state.emitters
    });
    zip.add_text("manifest_ue5.json", serde_json::to_string_pretty(&manifest).unwrap_or_default());
    let hism = collect_instanced_groups(engine);
    if hism.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
        zip.add_text("hism_instances.json", serde_json::to_string_pretty(&hism).unwrap_or_default());
    }
    for (tid, hmap, smap) in bake_terrain_maps(engine) {
        zip.add_bytes(format!("Textures/T_{}_Heightmap.png", tid), hmap);
        zip.add_bytes(format!("Textures/T_{}_Splatmap.png", tid), smap);
    }

    // 5. Unreal Engine 5 Editor Python Automation Script
    let py = format!(
        r#"# Auto-generated by MeshForge -> Unreal Engine 5 Editor Python Import Script
# Run inside UE5: Tools -> Execute Python Script
import os, json, unreal

ASSET_DIR = os.path.dirname(os.path.abspath(__file__))
DEST_PATH = "/Game/MeshForge/{name}"

def import_file(src_path, dest_sub="", is_linear=False):
    task = unreal.AssetImportTask()
    task.filename = src_path
    task.destination_path = DEST_PATH + ("/" + dest_sub if dest_sub else "")
    task.automated = True
    task.replace_existing = True
    task.save = True
    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    if is_linear:
        for obj_path in task.imported_object_paths:
            tex = unreal.EditorAssetLibrary.load_asset(obj_path)
            if isinstance(tex, unreal.Texture):
                tex.set_editor_property("srgb", False)
                unreal.EditorAssetLibrary.save_asset(obj_path)

import_file(os.path.join(ASSET_DIR, "{name}_LOD0.glb"))
tex_dir = os.path.join(ASSET_DIR, "Textures")
if os.path.isdir(tex_dir):
    for f in os.listdir(tex_dir):
        if f.endswith(".png"):
            is_lin = f.endswith("_ORM.png") or f.endswith("_N.png")
            import_file(os.path.join(tex_dir, f), "Textures", is_linear=is_lin)

with open(os.path.join(ASSET_DIR, "manifest_ue5.json"), "r") as fp:
    man = json.load(fp)
unreal.log(f"[MeshForge] Imported {name} to {{DEST_PATH}} | Sockets: {{len(man.get('sockets', []))}} | Clips: {{len(man.get('clips', []))}}")
"#,
        name = name
    );
    zip.add_text("import_ue5.py", py);

    zip.add_text(
        "README_UNREAL5.txt",
        format!(
            "MeshForge -> Unreal Engine 5 Asset Pack ({name})\n===============================================\n1. Drag {name}_LOD0.glb into UE5 Content Browser (Interchange auto-imports Skeleton, Skin, Morph Targets, Animations & UBX_/UCX_ Collisions) OR run Tools -> Execute Python Script -> import_ue5.py.\n2. ORM Textures: R=AO, G=Roughness, B=Metallic (sRGB OFF).\n3. VFX: Use Textures/T_*_Flipbook_4x4.png in Niagara SubUV (4x4) OR paste Materials/MF_*.hlsl into a Custom Material Node (Additive + Unlit).\n",
            name = name
        ),
    );
    zip
}

// --- BUILD ROBLOX STUDIO PACK ---
pub fn build_roblox_pack(engine: &SceneEngine, asset_name: &str) -> ZipBuilder {
    let name = safe_name(asset_name);
    let mut zip = ZipBuilder::new();

    // 1. Roblox-validated GLB (hard <= 18,000 tris/mesh auto-decimation so Roblox 20k limit NEVER fails!) + OBJ fallback
    let glb = export_glb_ex(engine, &GlbExportOptions { target_engine: "roblox".into(), lod_ratio: 1.0, max_tris: 18000 });
    zip.add_bytes(format!("{}.glb", name), glb);
    zip.add_text(format!("{}.obj", name), export_obj(engine));

    // 2. Roblox SurfaceAppearance PBR Maps (Color, Normal, Roughness, Metalness)
    for (mid, mat) in &engine.state.materials {
        if mid == "default" && mat.texture.is_none() { continue; }
        let mname = safe_name(mid);
        zip.add_bytes(format!("Textures/{}_Metalness.png", mname), generate_metalness_png(mat));
        if let Some(ref rec) = mat.texture {
            zip.add_bytes(format!("Textures/{}_Color.png", mname), (*get_cached_texture_png(rec, "albedo")).clone());
            zip.add_bytes(format!("Textures/{}_Normal.png", mname), (*get_cached_texture_png(rec, "normal")).clone());
            zip.add_bytes(format!("Textures/{}_Roughness.png", mname), (*get_cached_texture_png(rec, "roughness")).clone());
        }
    }

    // 3. Roblox ParticleEmitter Grid4x4 Flipbooks
    for (vid, stack) in &engine.state.vfx_stacks {
        let sname = safe_name(vid);
        let fb = render_vfx_flipbook_png(stack, 4, 4, 128, stack.duration);
        zip.add_bytes(format!("VFX/{}_Flipbook_4x4.png", sname), fb);
    }

    // 4. Ready-to-paste Luau Setup Script (SurfaceAppearance + Flipbook ParticleEmitter + Interval Bursts + Anim Markers)
    let mut luau = format!(
        "-- Auto-generated by MeshForge -> Roblox Studio Luau VFX & Rig Controller ({name})\nlocal MeshForgeAsset = {{}}\n\nMeshForgeAsset.Sockets = {{\n",
        name = name
    );
    for sk in &engine.state.sockets {
        luau.push_str(&format!(
            "\t{} = {{ Position = Vector3.new({:.3}, {:.3}, {:.3}), Parent = {:?} }},\n",
            safe_name(&sk.id), sk.pos[0] * 3.57, sk.pos[1] * 3.57, sk.pos[2] * 3.57, sk.parent.as_deref().unwrap_or("Root")
        ));
    }
    luau.push_str("}\n\nMeshForgeAsset.AnimEvents = {\n");
    for (cname, clip) in &engine.state.clips {
        luau.push_str(&format!("\t{} = {{\n", safe_name(cname)));
        for ev in &clip.events {
            luau.push_str(&format!("\t\t{{ Time = {:.3}, Name = {:?}, Arg = {:?} }},\n", ev.time, ev.name, ev.arg));
        }
        luau.push_str("\t},\n");
    }
    luau.push_str(
        r#"}

function MeshForgeAsset.CreateVFXEmitter(parent: Instance, textureId: string, intervalSec: number?)
	local emitter = Instance.new("ParticleEmitter")
	emitter.Name = "MeshForgeVFX"
	emitter.Texture = textureId -- Upload VFX/*_Flipbook_4x4.png as Decal/Image asset
	emitter.FlipbookLayout = Enum.ParticleFlipbookLayout.Grid4x4
	emitter.FlipbookMode = Enum.ParticleFlipbookMode.Loop
	emitter.FlipbookFramerate = NumberRange.new(16, 20)
	emitter.LightEmission = 1
	emitter.LightInfluence = 0
	emitter.Brightness = 3
	emitter.Lifetime = NumberRange.new(0.8, 1.4)
	emitter.Rate = intervalSec and 0 or 8
	emitter.Size = NumberSequence.new({ NumberSequenceKeypoint.new(0, 1.5), NumberSequenceKeypoint.new(1, 3.2) })
	emitter.Parent = parent
	if intervalSec and intervalSec > 0 then
		task.spawn(function()
			while emitter.Parent do
				emitter:Emit(1)
				task.wait(intervalSec)
			end
		end)
	end
	return emitter
end

function MeshForgeAsset.BindAnimEvents(track: AnimationTrack, callback: (string, string) -> ())
	for _, events in pairs(MeshForgeAsset.AnimEvents) do
		for _, ev in ipairs(events) do
			track:GetMarkerReachedSignal(ev.Name):Connect(function(param)
				callback(ev.Name, param ~= "" and param or ev.Arg)
			end)
		end
	end
end

return MeshForgeAsset
"#,
    );
    zip.add_text(format!("{}_Setup.luau", name), luau.clone());

    // 5. Native Drag-and-Drop Roblox XML Model (`.rbxmx`) with Attachments + Flipbook ParticleEmitters + ModuleScript
    let mut rbx = String::from(
        r#"<roblox version="4">
  <Item class="Model">
    <Properties><string name="Name">"#,
    );
    rbx.push_str(&xml_escape(&name));
    rbx.push_str(
        r#"</string></Properties>
    <Item class="Part">
      <Properties>
        <string name="Name">RootAnchor</string>
        <bool name="Anchored">true</bool>
        <bool name="CanCollide">false</bool>
        <float name="Transparency">1</float>
        <Vector3 name="size"><X>2</X><Y>2</Y><Z>2</Z></Vector3>
      </Properties>
"#,
    );
    // Attachments for Sockets (1m -> ~3.57 Roblox studs)
    for sk in &engine.state.sockets {
        rbx.push_str(&format!(
            r#"      <Item class="Attachment">
        <Properties>
          <string name="Name">{}</string>
          <CoordinateFrame name="CFrame"><X>{:.3}</X><Y>{:.3}</Y><Z>{:.3}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
        </Properties>
      </Item>
"#,
            xml_escape(&sk.id), sk.pos[0] * 3.57, sk.pos[1] * 3.57, sk.pos[2] * 3.57
        ));
    }
    // Pre-configured Flipbook ParticleEmitters for every VFX stack!
    for (vid, stack) in &engine.state.vfx_stacks {
        let first_c1 = stack.layers.iter().find(|l| l.blend != "distort").map(|l| hex_to_rgb_f32(&l.c1)).unwrap_or([1.0, 0.4, 0.0]);
        let first_c2 = stack.layers.iter().find(|l| l.blend != "distort").map(|l| hex_to_rgb_f32(&l.c2)).unwrap_or([1.0, 0.9, 0.4]);
        rbx.push_str(&format!(
            r#"      <Item class="ParticleEmitter">
        <Properties>
          <string name="Name">VFX_{name}</string>
          <float name="LightEmission">{le}</float>
          <float name="LightInfluence">0</float>
          <float name="Brightness">2.5</float>
          <float name="Rate">6</float>
          <token name="FlipbookLayout">1</token>
          <token name="FlipbookMode">0</token>
          <NumberRange name="FlipbookFramerate">16 20 </NumberRange>
          <NumberRange name="Lifetime">{dur:.2} {dur:.2} </NumberRange>
          <ColorSequence name="Color">0 {r1:.3} {g1:.3} {b1:.3} 0 1 {r2:.3} {g2:.3} {b2:.3} 0 </ColorSequence>
        </Properties>
      </Item>
"#,
            name = xml_escape(vid),
            le = if stack.blend == "alpha" { "0.2" } else { "1" },
            dur = stack.duration.clamp(0.4, 4.0),
            r1 = first_c1[0], g1 = first_c1[1], b1 = first_c1[2],
            r2 = first_c2[0], g2 = first_c2[1], b2 = first_c2[2]
        ));
    }
    for em in &engine.state.emitters {
        let c1 = hex_to_rgb_f32(&em.c1);
        let c2 = hex_to_rgb_f32(&em.c2);
        rbx.push_str(&format!(
            r#"      <Item class="ParticleEmitter">
        <Properties>
          <string name="Name">Emitter_{name}</string>
          <float name="LightEmission">{le}</float>
          <float name="Brightness">{br:.2}</float>
          <float name="Rate">{rate}</float>
          <NumberRange name="Speed">{spd:.2} {spd:.2} </NumberRange>
          <NumberRange name="Lifetime">{life:.2} {life:.2} </NumberRange>
          <Vector3 name="Acceleration"><X>0</X><Y>{grav:.2}</Y><Z>0</Z></Vector3>
          <ColorSequence name="Color">0 {r1:.3} {g1:.3} {b1:.3} 0 1 {r2:.3} {g2:.3} {b2:.3} 0 </ColorSequence>
        </Properties>
      </Item>
"#,
            name = xml_escape(&em.id),
            le = if em.blend == "alpha" { "0" } else { "1" },
            br = em.intensity,
            rate = if em.interval > 0.001 { 0 } else { (em.count / 2).max(4) },
            spd = em.speed * 3.57,
            life = em.lifetime,
            grav = em.gravity * 3.57,
            r1 = c1[0], g1 = c1[1], b1 = c1[2],
            r2 = c2[0], g2 = c2[1], b2 = c2[2]
        ));
    }
    rbx.push_str("    </Item>\n    <Item class=\"ModuleScript\">\n      <Properties>\n        <string name=\"Name\">MeshForgeController</string>\n        <ProtectedString name=\"Source\"><![CDATA[");
    rbx.push_str(&luau);
    rbx.push_str("]]></ProtectedString>\n      </Properties>\n    </Item>\n  </Item>\n</roblox>\n");
    zip.add_text(format!("{}.rbxmx", name), rbx);

    zip.add_text(
        "README_ROBLOX.txt",
        format!(
            "MeshForge -> Roblox Studio Asset Pack ({name})\n==============================================\n1. In Roblox Studio -> Avatar/Home -> Import 3D -> select {name}.glb (auto-validated <= 18,000 tris/mesh with rig & animations!).\n2. Drag {name}.rbxmx directly into Workspace for pre-built Attachments, Grid4x4 Flipbook ParticleEmitters & Luau controller.\n3. Upload VFX/*_Flipbook_4x4.png as an Image Asset and paste its rbxassetid:// into each ParticleEmitter.Texture.\n4. Apply Textures/*_Color/_Normal/_Roughness/_Metalness onto SurfaceAppearance for full PBR.\n",
            name = name
        ),
    );
    zip
}

pub fn export_game_zip(engine: &SceneEngine, target: &str, asset_name: &str) -> Vec<u8> {
    let zip = match target.to_lowercase().as_str() {
        "unreal" | "ue" | "ue5" => build_unreal_pack(engine, asset_name),
        "roblox" | "rbx" => build_roblox_pack(engine, asset_name),
        _ => build_godot_pack(engine, asset_name),
    };
    zip.finish()
}

pub fn export_game_dir(engine: &SceneEngine, target: &str, asset_name: &str, out_dir: &str) -> Result<usize, String> {
    let zip = match target.to_lowercase().as_str() {
        "unreal" | "ue" | "ue5" => build_unreal_pack(engine, asset_name),
        "roblox" | "rbx" => build_roblox_pack(engine, asset_name),
        _ => build_godot_pack(engine, asset_name),
    };
    let root = Path::new(out_dir);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut total = 0usize;
    for e in zip.entries() {
        let p = root.join(&e.name);
        if let Some(par) = p.parent() {
            fs::create_dir_all(par).map_err(|err| err.to_string())?;
        }
        fs::write(&p, &e.data).map_err(|err| err.to_string())?;
        total += e.data.len();
    }
    Ok(total)
}
