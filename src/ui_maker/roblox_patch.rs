// Partial Component Patch Extractor & Injectable `--!strict` Luau Module Emitter
// Enables `roblox_ui_export(patch_mode="component", component="UnhookPanel")` so AI agents can
// design, audit, and inject isolated sub-panels/tabs/buttons into live 2000+ line HUDs without
// rebuilding ScreenGui or breaking existing controller wiring.

use std::collections::{HashMap, HashSet};

use super::roblox_layers::{build_spatial_tree, normalize_rpath};
use super::roblox_script::{clean_comment, luau_str, pascal_ref_key, safe_ident};
use super::types::UiGridSpec;

/// Extract a named component subtree (root + all spatial/hierarchical descendants) from a `UiGridSpec`.
/// Matches by exact `id`, `roblox_path` leaf, case-insensitive `id`, or `<component>.` / `<component>_` prefix.
pub fn extract_component_spec(spec: &UiGridSpec, component: &str) -> Result<(UiGridSpec, String), String> {
    let want = component.trim();
    if want.is_empty() {
        return Err("component name cannot be empty".into());
    }
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let (nodes, roots, _) = build_spatial_tree(&resolved.layers);

    let layer_leaf = |idx: usize| -> String {
        let l = &resolved.layers[idx];
        l.roblox_path
            .as_deref()
            .and_then(|rp| normalize_rpath(rp).rsplit('.').next().map(|s| s.to_string()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| l.id.clone())
    };

    // Priority 1: exact match on id or roblox_path leaf
    let mut matched_nodes: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            let l = &resolved.layers[n.layer_idx];
            l.id == want || layer_leaf(n.layer_idx) == want
        })
        .map(|(ni, _)| ni)
        .collect();

    // Priority 2: case-insensitive match
    if matched_nodes.is_empty() {
        let want_low = want.to_ascii_lowercase();
        matched_nodes = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                let l = &resolved.layers[n.layer_idx];
                l.id.eq_ignore_ascii_case(&want_low) || layer_leaf(n.layer_idx).eq_ignore_ascii_case(&want_low)
            })
            .map(|(ni, _)| ni)
            .collect();
    }

    // Priority 3: prefix match (`UnhookPanel.*` or `UnhookPanel_*`) on top-level roots
    if matched_nodes.is_empty() {
        let pref_dot = format!("{}.", want.to_ascii_lowercase());
        let pref_und = format!("{}_", want.to_ascii_lowercase());
        matched_nodes = roots
            .iter()
            .copied()
            .filter(|&ri| {
                let idl = resolved.layers[nodes[ri].layer_idx].id.to_ascii_lowercase();
                idl.starts_with(&pref_dot) || idl.starts_with(&pref_und)
            })
            .collect();
    }

    if matched_nodes.is_empty() {
        let available: Vec<String> = roots
            .iter()
            .map(|&ri| resolved.layers[nodes[ri].layer_idx].id.clone())
            .collect();
        return Err(format!(
            "Component '{}' not found in UI spec (available top-level nodes: {:?})",
            want, available
        ));
    }

    // Collect matched node(s) + all descendants in spatial tree
    let mut keep_layer_indices: HashSet<usize> = HashSet::new();
    let mut stack: Vec<usize> = matched_nodes.clone();
    while let Some(ni) = stack.pop() {
        keep_layer_indices.insert(nodes[ni].layer_idx);
        for &ci in &nodes[ni].children {
            stack.push(ci);
        }
    }

    let mut sub = resolved.clone();
    sub.cards.clear();
    sub.header = None;
    sub.tab_bar = None;
    sub.footer = None;
    let kept_ids: HashSet<String> = keep_layer_indices
        .iter()
        .map(|&li| resolved.layers[li].id.clone())
        .collect();
    sub.layers = resolved
        .layers
        .iter()
        .enumerate()
        .filter(|(li, _)| keep_layer_indices.contains(li))
        .map(|(_, l)| {
            let mut lc = l.clone();
            // Detach parent_id if its parent was outside the extracted component
            if let Some(ref pid) = lc.parent_id {
                if !kept_ids.contains(pid) {
                    lc.parent_id = None;
                }
            }
            lc
        })
        .collect();

    let canonical_name = if matched_nodes.len() == 1 {
        let leaf = layer_leaf(nodes[matched_nodes[0]].layer_idx);
        if leaf.is_empty() { want.to_string() } else { leaf }
    } else {
        want.to_string()
    };

    Ok((sub, canonical_name))
}

/// Emit an injectable `--!strict` Luau Component Patch Module that mounts cleanly into any
/// existing live `ScreenGui` or `GuiObject` parent without rebuilding `HUDController` or touching siblings.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_roblox_component_patch_luau(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    component_name: &str,
    font_url: &str,
    font_weight: &str,
    merged_assets: &HashMap<String, String>,
    need_resolve_img: bool,
    helpers: &str,
    body: &str,
    single_root_name: Option<&str>,
    init_vis: Option<bool>,
) -> String {
    let comp_name = safe_ident(component_name, 0);
    let mut ref_names: Vec<String> = Vec::new();
    for l in &spec.layers {
        if !l.visible || l.id.is_empty() { continue; }
        let pk = pascal_ref_key(&l.id);
        if !ref_names.contains(&pk) {
            ref_names.push(pk);
        }
    }
    let ref_doc = if ref_names.is_empty() { comp_name.clone() } else { ref_names.join(", ") };
    let insert_svc = if need_resolve_img {
        "local InsertService = game:GetService(\"InsertService\")\n"
    } else {
        ""
    };

    let mut out = String::with_capacity(body.len() + helpers.len() + 2400);
    out.push_str(&format!(
        r#"--!strict
-- =====================================================================
-- MeshForge -> Roblox Component Patch Module (100% Scale-Only, Offset=0)
-- Component: {comp_clean} ({w}x{h}) | Layers: {cnt} | Refs: {ref_doc}
-- Safe injection into existing live ScreenGui/HUD without touching siblings.
-- =====================================================================
{insert_svc}export type ComponentMountOptions = {{
	ReplaceExisting: boolean?,
	Position: UDim2?,
	Size: UDim2?,
	Visible: boolean?,
}}

export type ComponentHandle = {{
	Root: GuiObject,
	Refs: {{ [string]: GuiObject }},
	SetVisible: (visible: boolean) -> (),
	Unmount: () -> (),
	Destroy: () -> (),
}}

local Component = {{}}
Component.Name = {comp_q}

local THEME_FONT = Font.new({font_url}, {font_weight})

function Component.Mount(parent: Instance, opts: ComponentMountOptions?): ComponentHandle
	assert(parent ~= nil, "[MeshForge Component '" .. Component.Name .. "'] Mount(parent) requires a valid parent Instance")
	local replaceExisting = if opts and opts.ReplaceExisting ~= nil then opts.ReplaceExisting else true
	local PATCH_MODE = not replaceExisting
	local gui: Instance = parent

	local function findOrNew(cls: string, name: string, targetParent: Instance): any
		local ex = targetParent:FindFirstChild(name)
		if ex and ex:IsA(cls) and (PATCH_MODE or ex:GetAttribute("_MFPlaceholder") == true) then
			ex:SetAttribute("_MFPlaceholder", nil)
			return ex
		end
		if ex and replaceExisting and targetParent == parent and name == Component.Name then
			ex:Destroy()
		end
		local inst = Instance.new(cls)
		inst.Name = name
		inst.Parent = targetParent
		return inst
	end
{helpers}
"#,
        comp_clean = clean_comment(&comp_name),
        w = sheet_w,
        h = sheet_h,
        cnt = spec.layers.len(),
        ref_doc = ref_doc,
        insert_svc = insert_svc,
        comp_q = luau_str(&comp_name),
        font_url = luau_str(font_url),
        font_weight = font_weight,
        helpers = helpers,
    ));

    if let Some(root_child_name) = single_root_name {
        out.push_str(&format!(
            r#"	if replaceExisting then
		local prev = parent:FindFirstChild({rn_q})
		if prev then prev:Destroy() end
	end
	local root: Instance = parent
"#,
            rn_q = luau_str(root_child_name)
        ));
    } else {
        out.push_str(&format!(
            r#"	if replaceExisting then
		local prev = parent:FindFirstChild({cn_q})
		if prev then prev:Destroy() end
	end
	local root: Frame = makeEl("Frame", {cn_q}, parent, 0.5, 0.5, 1, 1, 10, false)
	root.BackgroundTransparency = 1
"#,
            cn_q = luau_str(&comp_name)
        ));
    }

    // Emit component subtree
    out.push_str(body);

    // Resolve compRoot + optional override attrs + Refs table
    if let Some(root_child_name) = single_root_name {
        out.push_str(&format!(
            "\n\tlocal compRoot: GuiObject = (parent:FindFirstChild({rn_q}) :: any) or (parent :: any)\n",
            rn_q = luau_str(root_child_name)
        ));
    } else {
        out.push_str("\n\tlocal compRoot: GuiObject = root\n");
    }

    let mut asset_keys: Vec<&String> = merged_assets.keys().collect();
    asset_keys.sort();
    for k in asset_keys {
        if let Some(v) = merged_assets.get(k) {
            out.push_str(&format!(
                "\tcompRoot:SetAttribute(\"Asset_{}\", resolveImg({}))\n",
                safe_ident(k, 0),
                luau_str(v)
            ));
        }
    }
    if init_vis == Some(false) {
        out.push_str("\tcompRoot.Visible = false\n");
    }
    out.push_str(
        r#"	if opts then
		if opts.Position ~= nil then compRoot.Position = opts.Position end
		if opts.Size ~= nil then compRoot.Size = opts.Size end
		if opts.Visible ~= nil then compRoot.Visible = opts.Visible end
	end

	local Refs: { [string]: GuiObject } = {}
	Refs[compRoot.Name] = compRoot
	local _INTERNAL_NAMES: { [string]: boolean } = {
		BgFill = true, Content = true, ShapeArt = true, DropShadow = true, InnerBevel = true, InnerGloss = true,
		Gloss = true, Lip = true, LipBack = true, StripesClip = true, CloseIcon = true, Bar1 = true, Bar2 = true,
		RightClip = true, LeftClip = true, CenterMask = true, ModalBackdrop = true,
		Label = true, Icon = true, Fill = true, Track = true, Knob = true,
		Title = true, Rarity = true, CooldownLabel = true, Viewport = true,
	}
	local function _isInternalName(name: string): boolean
		if _INTERNAL_NAMES[name] then return true end
		if string.sub(name, -7) == "_Shadow" or string.sub(name, -13) == "_Shadow_Outer" then return true end
		return false
	end
	for _, desc in ipairs(compRoot:GetDescendants()) do
		if desc:IsA("GuiObject") and not _isInternalName(desc.Name) then
			if Refs[desc.Name] == nil then
				Refs[desc.Name] = desc
			end
		end
	end
"#,
    );
    for l in &spec.layers {
        if !l.visible || l.id.is_empty() { continue; }
        let raw_name = l.roblox_path.as_deref()
            .and_then(|rp| normalize_rpath(rp).rsplit('.').next().map(|s| s.to_string()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| l.id.clone());
        let pk = pascal_ref_key(&raw_name);
        if pk != raw_name {
            out.push_str(&format!(
                "\tif Refs[{raw}] and Refs[{pk}] == nil then Refs[{pk}] = Refs[{raw}] end\n",
                raw = luau_str(&raw_name),
                pk = luau_str(&pk),
            ));
        }
    }
    out.push_str(
        r#"
	local function unmount()
		if compRoot and compRoot.Parent then compRoot:Destroy() end
	end

	return {
		Root = compRoot,
		Refs = Refs,
		SetVisible = function(visible: boolean)
			compRoot.Visible = visible
		end,
		Unmount = unmount,
		Destroy = unmount,
	}
end

return Component
"#,
    );
    out
}
