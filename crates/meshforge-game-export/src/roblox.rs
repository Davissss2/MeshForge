use meshforge_engine::export::{export_glb_ex, export_obj, GlbExportOptions};
use meshforge_engine::lod::ZipBuilder;
use meshforge_engine::mesh::{
    bake_mesh_ao_rgba, bake_mesh_vcolor_rgba, ensure_outward_winding, generate_pbr_1024_maps_for_mesh,
    has_nonwhite_vcolors, smart_uv_unwrap,
};
use meshforge_engine::scene::SceneEngine;
use meshforge_engine::textures::{encode_png, hex_to_rgb_f32};
use meshforge_engine::vfx::render_vfx_flipbook_maps;
use super::roblox_anim::{build_keyframe_sequence_item_scaled, build_keyframe_sequence_rbxmx_scaled};
use super::{safe_name, xml_escape, GameExportOptions};

fn luau_field_key(raw: &str) -> String {
    let s = safe_name(raw);
    if s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true) {
        format!("[\"{}\"]", s)
    } else {
        s
    }
}

// --- BUILD ROBLOX STUDIO PACK (1024px SurfaceAppearance PBR + Smart UV + Optional AO Bake) ---
#[allow(dead_code)]
pub fn build_roblox_pack(engine: &SceneEngine, asset_name: &str) -> ZipBuilder {
    build_roblox_pack_ex(engine, asset_name, &GameExportOptions::roblox_default())
}

pub fn build_roblox_pack_ex(engine: &SceneEngine, asset_name: &str, opts: &GameExportOptions) -> ZipBuilder {
    let name = safe_name(asset_name);
    let mut zip = ZipBuilder::new();
    let pbr_res = opts.pbr_res.clamp(256, 2048);
    let u_scale = engine.studs_scale();

    // 1. Roblox-validated GLB (<= 18k tris/mesh, outward signed_volume, Smart UV >=55% pack) + OBJ fallback
    let glb = export_glb_ex(engine, &GlbExportOptions { target_engine: "roblox".into(), lod_ratio: 1.0, max_tris: 18000, embed_textures: true });
    zip.add_bytes(format!("{}.glb", name), glb);
    zip.add_text(format!("{}.obj", name), export_obj(engine));

    // Collect merged world meshes per material for 3D BVH AO, 3D curvature, Triplanar & geo-mask baking
    let mut mat_ao_rgba: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
    let mut by_mat_world: std::collections::HashMap<String, meshforge_engine::mesh::Mesh> = std::collections::HashMap::new();
    for (o, m, wm) in engine.build_all_meshes() {
        if o.is_ref || m.positions.is_empty() { continue; }
        let mut world_m = (*m).clone();
        world_m.transform(wm);
        ensure_outward_winding(&mut world_m);
        by_mat_world.entry(o.material.clone()).or_default().merge(&world_m);
    }
    if opts.bake_ao {
        for (mid, combined) in by_mat_world.iter_mut() {
            if combined.uvs.len() != combined.positions.len() || meshforge_engine::mesh::has_degenerate_uvs(combined) {
                smart_uv_unwrap(combined, 66.0, 0.008);
            }
            let ao = bake_mesh_ao_rgba(combined, pbr_res);
            let mname = safe_name(mid);
            zip.add_bytes(format!("Textures/{}_AO.png", mname), encode_png(pbr_res, pbr_res, &ao));
            mat_ao_rgba.insert(mid.clone(), ao);
        }
    }

    // 2. Full 1024x1024 Roblox SurfaceAppearance PBR Maps (auto-bakes multi-color vox_merge/vox_stamp vertex colors into ColorMap!)
    let mut vcolor_by_mat: std::collections::HashMap<String, meshforge_engine::mesh::Mesh> = std::collections::HashMap::new();
    for (o, m, _) in engine.build_all_meshes() {
        if has_nonwhite_vcolors(&m) {
            vcolor_by_mat.entry(o.material.clone()).or_default().merge(&m);
        }
    }
    for (mid, mat) in &engine.state.materials {
        let has_vc = vcolor_by_mat.contains_key(mid);
        if mid == "default" && mat.texture.is_none() && !opts.bake_ao && !has_vc { continue; }
        let mname = safe_name(mid);
        let ao_opt = mat_ao_rgba.get(mid).map(|v| v.as_slice());
        let world_m_opt = by_mat_world.get(mid);
        let (mut col_png, nrm_png, rgh_png, met_png) = generate_pbr_1024_maps_for_mesh(
            mat, pbr_res, world_m_opt, None, ao_opt, opts.bake_ao,
        );
        if let Some(vc_mesh) = vcolor_by_mat.get(mid) {
            let base_rgb = hex_to_rgb_f32(&mat.color);
            let vc_rgba = bake_mesh_vcolor_rgba(vc_mesh, base_rgb, pbr_res);
            col_png = encode_png(pbr_res, pbr_res, &vc_rgba);
        }
        zip.add_bytes(format!("Textures/{}_Color.png", mname), col_png);
        zip.add_bytes(format!("Textures/{}_Normal.png", mname), nrm_png);
        zip.add_bytes(format!("Textures/{}_Roughness.png", mname), rgh_png);
        zip.add_bytes(format!("Textures/{}_Metalness.png", mname), met_png);
    }

    // 3. Roblox ParticleEmitter Grid4x4 Flipbooks (Neutral #FFFFFF RGBA + Normal + Motion Vector maps, seamless loop)
    for (vid, stack) in &engine.state.vfx_stacks {
        let sname = safe_name(vid);
        let (fb, nrm, mot) = render_vfx_flipbook_maps(stack, 4, 4, 128, stack.duration);
        zip.add_bytes(format!("VFX/{}_Flipbook_4x4.png", sname), fb);
        zip.add_bytes(format!("VFX/{}_Normal_4x4.png", sname), nrm);
        zip.add_bytes(format!("VFX/{}_Motion_4x4.png", sname), mot);
    }

    // 4. Ready-to-paste Luau Setup Script (SurfaceAppearance + Flipbook ParticleEmitter + Interval Bursts + Anim Markers)
    let mut luau = format!(
        "-- Auto-generated by MeshForge -> Roblox Studio Luau VFX & Rig Controller ({name})\nlocal MeshForgeAsset = {{}}\n\nMeshForgeAsset.Sockets = {{\n",
        name = name
    );
    for sk in &engine.state.sockets {
        luau.push_str(&format!(
            "\t{} = {{ Position = Vector3.new({:.3}, {:.3}, {:.3}), Parent = {:?} }},\n",
            luau_field_key(&sk.id), sk.pos[0] * u_scale, sk.pos[1] * u_scale, sk.pos[2] * u_scale, sk.parent.as_deref().unwrap_or("Root")
        ));
    }
    luau.push_str("}\n\nMeshForgeAsset.AnimEvents = {\n");
    for (cname, clip) in &engine.state.clips {
        luau.push_str(&format!("\t{} = {{\n", luau_field_key(cname)));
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
    // Attachments for Sockets (scaled by engine.studs_scale())
    for sk in &engine.state.sockets {
        rbx.push_str(&format!(
            r#"      <Item class="Attachment">
        <Properties>
          <string name="Name">{}</string>
          <CoordinateFrame name="CFrame"><X>{:.3}</X><Y>{:.3}</Y><Z>{:.3}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
        </Properties>
      </Item>
"#,
            xml_escape(&sk.id), sk.pos[0] * u_scale, sk.pos[1] * u_scale, sk.pos[2] * u_scale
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
          <token name="FlipbookLayout">2</token>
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
        let s0 = (em.size_start * u_scale).clamp(0.05, 10.0);
        let s1 = (em.size_end * u_scale).clamp(0.02, 10.0);
        rbx.push_str(&format!(
            r#"      <Item class="ParticleEmitter">
        <Properties>
          <string name="Name">Emitter_{name}</string>
          <float name="LightEmission">{le}</float>
          <float name="Brightness">{br:.2}</float>
          <float name="Rate">{rate}</float>
          <Vector2 name="SpreadAngle"><X>{spread:.1}</X><Y>{spread:.1}</Y></Vector2>
          <NumberRange name="Speed">{spd:.2} {spd:.2} </NumberRange>
          <NumberRange name="Lifetime">{life:.2} {life:.2} </NumberRange>
          <NumberSequence name="Size">0 {s0:.3} 0 1 {s1:.3} 0 </NumberSequence>
          <Vector3 name="Acceleration"><X>0</X><Y>{grav:.2}</Y><Z>0</Z></Vector3>
          <ColorSequence name="Color">0 {r1:.3} {g1:.3} {b1:.3} 0 1 {r2:.3} {g2:.3} {b2:.3} 0 </ColorSequence>
        </Properties>
      </Item>
"#,
            name = xml_escape(&em.id),
            le = if em.blend == "alpha" { "0" } else { "1" },
            br = em.intensity,
            rate = if em.interval > 0.001 { 0 } else { (em.count / 2).max(4) },
            spread = em.spread_deg * 0.5,
            spd = em.speed * u_scale,
            life = em.lifetime,
            s0 = s0, s1 = s1,
            grav = em.gravity * u_scale,
            r1 = c1[0], g1 = c1[1], b1 = c1[2],
            r2 = c2[0], g2 = c2[1], b2 = c2[2]
        ));
        if em.light_intensity > 0.05 {
            rbx.push_str(&format!(
                r#"      <Item class="PointLight">
        <Properties>
          <string name="Name">Light_{name}</string>
          <Color3 name="Color"><R>{r1:.3}</R><G>{g1:.3}</G><B>{b1:.3}</B></Color3>
          <float name="Brightness">{br:.2}</float>
          <float name="Range">18</float>
        </Properties>
      </Item>
"#,
                name = xml_escape(&em.id),
                r1 = c1[0], g1 = c1[1], b1 = c1[2],
                br = (em.light_intensity * 1.4).min(6.0)
            ));
        }
    }
    // Native Roblox Beam instances for vfx_arc / vfx_cone / vfx_ribbon objects
    let mut beam_idx = 0usize;
    for obj in &engine.state.objects {
        if matches!(obj.kind.as_str(), "vfx_arc" | "slash" | "vfx_cone" | "beam" | "vfx_ribbon" | "ribbon") {
            let bname = safe_name(&obj.id);
            let a0_ref = format!("RBX_A0_{}", beam_idx);
            let a1_ref = format!("RBX_A1_{}", beam_idx);
            beam_idx += 1;
            let px = obj.pos[0] * u_scale;
            let py = obj.pos[1] * u_scale;
            let pz = obj.pos[2] * u_scale;
            rbx.push_str(&format!(
                r#"      <Item class="Attachment" referent="{a0}">
        <Properties>
          <string name="Name">{bname}_Start</string>
          <CoordinateFrame name="CFrame"><X>{x0:.3}</X><Y>{py:.3}</Y><Z>{pz:.3}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
        </Properties>
      </Item>
      <Item class="Attachment" referent="{a1}">
        <Properties>
          <string name="Name">{bname}_End</string>
          <CoordinateFrame name="CFrame"><X>{x1:.3}</X><Y>{py:.3}</Y><Z>{pz:.3}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
        </Properties>
      </Item>
      <Item class="Beam">
        <Properties>
          <string name="Name">Beam_{bname}</string>
          <Ref name="Attachment0">{a0}</Ref>
          <Ref name="Attachment1">{a1}</Ref>
          <float name="LightEmission">1</float>
          <float name="LightInfluence">0</float>
          <float name="Width0">2.4</float>
          <float name="Width1">1.2</float>
          <float name="CurveSize0">{c0:.2}</float>
        </Properties>
      </Item>
"#,
                a0 = a0_ref, a1 = a1_ref, bname = xml_escape(&bname),
                x0 = px - 3.5, x1 = px + 3.5, py = py, pz = pz,
                c0 = if matches!(obj.kind.as_str(), "vfx_arc" | "slash") { 2.8 } else { 0.0 }
            ));
        }
    }
    rbx.push_str("    </Item>\n    <Item class=\"ModuleScript\">\n      <Properties>\n        <string name=\"Name\">MeshForgeController</string>\n        <ProtectedString name=\"Source\"><![CDATA[");
    rbx.push_str(&luau.replace("]]>", "]]]]><![CDATA[>"));
    rbx.push_str("]]></ProtectedString>\n      </Properties>\n    </Item>\n");

    // 6. Native Roblox Studio KeyframeSequence animations (AnimSaves Model + standalone Animations/*.rbxmx)
    if let Some((_, first_rig)) = engine.state.rigs.iter().next() {
        if !engine.state.clips.is_empty() && !first_rig.bones.is_empty() {
            rbx.push_str("    <Item class=\"Model\">\n      <Properties><string name=\"Name\">AnimSaves</string></Properties>\n");
            let fps = engine.state.timeline.fps.clamp(12.0, 60.0);
            for (cname, clip) in &engine.state.clips {
                let item_xml = build_keyframe_sequence_item_scaled(first_rig, clip, fps, "      ", u_scale);
                rbx.push_str(&item_xml);
                let standalone = build_keyframe_sequence_rbxmx_scaled(first_rig, clip, fps, u_scale);
                zip.add_text(format!("Animations/{}.rbxmx", safe_name(cname)), standalone);
            }
            rbx.push_str("    </Item>\n");
        }
    }
    rbx.push_str("  </Item>\n</roblox>\n");
    zip.add_text(format!("{}.rbxmx", name), rbx);

    zip.add_text(
        "README_ROBLOX.txt",
        format!(
            "MeshForge -> Roblox Studio Asset Pack ({name})\n==============================================\n1. In Roblox Studio -> Avatar/Home -> Import 3D -> select {name}.glb (auto-validated <= 18,000 tris/mesh with R15/rig & animations!).\n2. Drag {name}.rbxmx directly into Workspace for pre-built Attachments, Grid4x4 Flipbook ParticleEmitters, AnimSaves KeyframeSequences & Luau controller.\n3. Drag Animations/*.rbxmx into any R15 rig's AnimSaves to preview/publish native Roblox KeyframeSequence animations with KeyframeMarkers.\n4. Upload VFX/*_Flipbook_4x4.png as an Image Asset and paste its rbxassetid:// into each ParticleEmitter.Texture.\n5. Apply Textures/*_Color/_Normal/_Roughness/_Metalness onto SurfaceAppearance for full PBR.\n",
            name = name
        ),
    );
    zip
}
