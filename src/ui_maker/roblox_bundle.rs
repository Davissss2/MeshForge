// Multi-View / Shared-ScreenGui Bundle Exporter (`ui_bundle` / `shared_gui`)
// Exports HUD + multiple Modals inside ONE shared ScreenGui + ONE shared ModalBackdrop
// (ScreenInsets.None, IgnoreGuiInset = true) while preserving each modal's intact RootCanvas
// (`UIAspectRatioConstraint` = sw/sh, e.g. 1.7778) with zero manual reparenting and 0 `--!strict` errors.

use std::collections::HashMap;

use super::compute_ui_dimensions;
use super::roblox_layers::{build_rpath_rect_map, build_spatial_tree, collect_spec_asset_map, emit_luau_node, normalize_rpath};
use super::roblox_script::{
    build_luau_helpers, clean_comment, luau_str, pascal_ref_key, safe_ident, RobloxUiExportOptions,
};
use super::types::UiGridSpec;

#[derive(Clone, Debug)]
pub struct UiBundleView {
    pub name: String,
    pub spec: UiGridSpec,
    pub is_modal: bool,
    pub initial_visible: bool,
}

pub fn build_roblox_ui_bundle_luau(
    shared_gui_name: &str,
    views: &[UiBundleView],
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    let gui_name = if shared_gui_name.trim().is_empty() {
        views
            .first()
            .map(|v| v.spec.title.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("MainUI")
    } else {
        shared_gui_name.trim()
    };

    let mut merged_assets = asset_map.clone();
    let mut resolved_views: Vec<(String, UiGridSpec, u32, u32, bool, bool)> = Vec::with_capacity(views.len());
    for (vi, v) in views.iter().enumerate() {
        let mut sp = v.spec.clone();
        super::layout::resolve_retained_layouts(&mut sp);
        let (sw, sh) = compute_ui_dimensions(&sp);
        for (k, val) in collect_spec_asset_map(&sp, asset_map) {
            merged_assets.entry(k).or_insert(val);
        }
        let vname = if v.name.trim().is_empty() {
            if sp.title.trim().is_empty() {
                format!("View_{}", vi + 1)
            } else {
                sp.title.clone()
            }
        } else {
            v.name.clone()
        };
        resolved_views.push((vname, sp, sw, sh, v.is_modal, v.initial_visible));
    }

    let (font_url, font_weight) = resolved_views
        .first()
        .map(|(_, sp, _, _, _, _)| sp.resolve_roblox_font_face())
        .unwrap_or(("rbxasset://fonts/families/Nunito.json", "Enum.FontWeight.ExtraBold"));

    let has_any_modal = resolved_views.iter().any(|(_, _, _, _, is_m, _)| *is_m);
    let any_modal_init_vis = resolved_views.iter().any(|(_, _, _, _, is_m, vis)| *is_m && *vis);

    // Pre-generate all view bodies so helper tree-shaking and theme_module palette rewrite cover every view
    let mut view_bodies: Vec<String> = Vec::with_capacity(resolved_views.len());
    let mut combined_body = String::with_capacity(8192);

    for (vi, (vname, sp, sw, sh, is_modal, init_vis)) in resolved_views.iter().enumerate() {
        let (nodes, mut roots, _) = build_spatial_tree(&sp.layers);
        let rpath_rects = build_rpath_rect_map(&sp.layers);
        roots.sort_by_key(|&ri| {
            sp.layers[nodes[ri].layer_idx]
                .roblox_path
                .as_deref()
                .map(|p| normalize_rpath(p).split('.').count())
                .unwrap_or(0)
        });
        let sw_f = (*sw).max(1) as f32;
        let sh_f = (*sh).max(1) as f32;
        let aspect = sw_f / sh_f;
        let safe_v = safe_ident(vname, vi);
        let root_frame_name = format!("{}_RootCanvas", safe_v);
        let root_var = format!("root_{}", vi);
        let mut vb = String::with_capacity(2048);
        vb.push_str(&format!(
            "\n-- === View: {vclean} ({sw}x{sh}, modal={is_m}, visible={vis}) ===\n\
             do\n\
             \tlocal {rv}: Frame = makeEl(\"Frame\", {rname}, gui, 0.5, 0.5, 1, 1, {z}, false)\n\
             \t{rv}.BackgroundTransparency = 1; {rv}.Visible = {vis}\n",
            vclean = clean_comment(vname),
            sw = sw,
            sh = sh,
            is_m = is_modal,
            vis = if *init_vis { "true" } else { "false" },
            rv = root_var,
            rname = luau_str(&root_frame_name),
            z = if *is_modal { 10 + vi * 2 } else { 1 },
        ));
        if *is_modal {
            vb.push_str(&format!(
                "\tlocal {rv}_ar = {rv}:FindFirstChildOfClass(\"UIAspectRatioConstraint\") or Instance.new(\"UIAspectRatioConstraint\")\n\
                 \t{rv}_ar.AspectRatio = {aspect:.4}; {rv}_ar.Parent = {rv}\n\
                 \tlocal {rv}_sc = {rv}:FindFirstChildOfClass(\"UIScale\") or Instance.new(\"UIScale\")\n\
                 \t{rv}_sc.Scale = 1; {rv}_sc.Parent = {rv}\n\
                 \t_modalRoots[{vq}] = {rv}\n",
                rv = root_var,
                aspect = aspect,
                vq = luau_str(vname),
            ));
        }
        for &ri in &roots {
            emit_luau_node(
                &mut vb,
                sp,
                &nodes,
                ri,
                &root_var,
                "",
                (0.0, 0.0, sw_f, sh_f),
                &rpath_rects,
                &merged_assets,
                "\t",
                false,
                "",
                false,
                None,
                opts.rasterize_shapes,
                !*is_modal,
            );
        }
        // Collect per-view Refs + PascalCase aliases + ViewSlice entry
        vb.push_str(&format!(
            "\tlocal vRefs: {{ [string]: GuiObject }} = _collectRefs({rv})\n",
            rv = root_var,
        ));
        for l in &sp.layers {
            if !l.visible || l.id.is_empty() { continue; }
            let raw_name = l
                .roblox_path
                .as_deref()
                .and_then(|rp| normalize_rpath(rp).rsplit('.').next().map(|s| s.to_string()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| l.id.clone());
            let pk = pascal_ref_key(&raw_name);
            if pk != raw_name {
                vb.push_str(&format!(
                    "\tif vRefs[{raw}] and vRefs[{pk}] == nil then vRefs[{pk}] = vRefs[{raw}] end\n",
                    raw = luau_str(&raw_name),
                    pk = luau_str(&pk),
                ));
            }
        }
        vb.push_str(&format!(
            "\tfor k, obj in pairs(vRefs) do if Refs[k] == nil then Refs[k] = obj end end\n\
             \tViews[{vq}] = {{\n\
             \t\tRoot = {rv},\n\
             \t\tRefs = vRefs,\n\
             \t\tSetBar = function(refName: string, ratio: number) _applyBar(vRefs[refName], ratio) end,\n\
             \t\tSetVisible = function(vis: boolean) {rv}.Visible = vis end,\n\
             \t}}\n\
             end\n",
            vq = luau_str(vname),
            rv = root_var,
        ));
        combined_body.push_str(&vb);
        view_bodies.push(vb);
    }

    let theme_palette_header = opts
        .theme_module
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|tm| {
            resolved_views.first().map(|(_, sp, _, _, _, _)| {
                super::ui_import_tree::apply_theme_module_palette(&mut combined_body, sp, tm)
            })
        })
        .unwrap_or_default();

    let (helpers, need_resolve_img, need_uis) = build_luau_helpers(&combined_body, !merged_assets.is_empty());
    let is_module = opts.view_module || opts.polaris_module;

    let mut extra_svcs = String::new();
    if need_resolve_img {
        extra_svcs.push_str("local InsertService = game:GetService(\"InsertService\")\n");
    }
    if need_uis {
        extra_svcs.push_str("local UserInputService = game:GetService(\"UserInputService\")\n");
    }

    let view_names_doc: String = resolved_views
        .iter()
        .map(|(n, _, _, _, _, _)| n.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = String::with_capacity(combined_body.len() + helpers.len() + 3072);
    if is_module {
        out.push_str(&format!(
            "--!strict\n\
             -- MeshForge Multi-View UI Bundle (1 ScreenGui + 1 Shared ModalBackdrop, 100% Scale-only)\n\
             -- Views: {vdoc}\n\
             export type ViewSlice = {{\n\
             \tRoot: GuiObject,\n\
             \tRefs: {{ [string]: GuiObject }},\n\
             \tSetBar: (refName: string, ratio: number) -> (),\n\
             \tSetVisible: (visible: boolean) -> (),\n\
             }}\n\
             export type BundleHandle = {{\n\
             \tGui: ScreenGui,\n\
             \tBackdropGui: ScreenGui?,\n\
             \tModalBackdrop: Frame?,\n\
             \tViews: {{ [string]: ViewSlice }},\n\
             \tRefs: {{ [string]: GuiObject }},\n\
             \tSetBar: (refName: string, ratio: number) -> (),\n\
             \tOpenModal: (modalName: string) -> (),\n\
             \tCloseModals: () -> (),\n\
             \tDestroy: () -> (),\n\
             }}\n\n\
             local Bundle = {{}}\n\n\
             function Bundle.Mount(targetParent: Instance?): BundleHandle\n",
            vdoc = clean_comment(&view_names_doc),
        ));
    } else {
        out.push_str(&format!(
            "--!strict\n\
             -- MeshForge Multi-View UI Bundle (1 ScreenGui + 1 Shared ModalBackdrop, 100% Scale-only)\n\
             -- Views: {vdoc}\n",
            vdoc = clean_comment(&view_names_doc),
        ));
    }

    let mount_parent = if is_module {
        "local MOUNT_PARENT: Instance = targetParent or StarterGui"
    } else {
        "local MOUNT_PARENT: Instance = StarterGui"
    };

    let backdrop_setup = if has_any_modal {
        format!(
            r#"local bdGuiName = GUI_NAME .. "_Backdrop"
local exBd = MOUNT_PARENT:FindFirstChild(bdGuiName)
local bdGui: ScreenGui
if PATCH_MODE and exBd and exBd:IsA("ScreenGui") then
	bdGui = exBd
else
	if exBd then exBd:Destroy() end
	bdGui = Instance.new("ScreenGui")
	bdGui.Name = bdGuiName
	bdGui.Parent = MOUNT_PARENT
end
bdGui.ResetOnSpawn = false
bdGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
bdGui.IgnoreGuiInset = true
bdGui.ScreenInsets = Enum.ScreenInsets.None
bdGui.DisplayOrder = gui.DisplayOrder - 1
backdropGui = bdGui
local backdrop: Frame = makeEl("Frame", "ModalBackdrop", bdGui, 0.5, 0.5, 1, 1, 0, true)
backdrop.BackgroundColor3 = Color3.fromRGB(14, 10, 8); backdrop.BackgroundTransparency = 0.45
backdrop.Visible = {bd_vis}
modalBackdrop = backdrop
"#,
            bd_vis = if any_modal_init_vis { "true" } else { "false" },
        )
    } else {
        String::new()
    };

    let mut asset_attrs = String::new();
    let mut keys: Vec<&String> = merged_assets.keys().collect();
    keys.sort();
    for k in keys {
        if let Some(v) = merged_assets.get(k) {
            asset_attrs.push_str(&format!(
                "gui:SetAttribute(\"Asset_{}\", resolveImg({}))\n",
                safe_ident(k, 0),
                luau_str(v)
            ));
        }
    }

    out.push_str(&format!(
        r#"local StarterGui = game:GetService("StarterGui")
{extra_svcs}local GUI_NAME = {gui_q}
local PATCH_MODE = {patch}
local THEME_FONT = Font.new({font_url}, {font_weight})
{theme_hdr}{mount_parent}

local existing = MOUNT_PARENT:FindFirstChild(GUI_NAME)
local gui: ScreenGui
if PATCH_MODE and existing and existing:IsA("ScreenGui") then
	gui = existing
else
	if existing then existing:Destroy() end
	gui = Instance.new("ScreenGui")
	gui.Name = GUI_NAME
	gui.Parent = MOUNT_PARENT
end
gui.ResetOnSpawn = false
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
gui.IgnoreGuiInset = false
gui.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
gui:SetAttribute("LayoutMode", "ui_bundle")

local function findOrNew(cls: string, name: string, parent: Instance): any
	local ex = parent:FindFirstChild(name)
	if ex and ex:IsA(cls) and (PATCH_MODE or ex:GetAttribute("_MFPlaceholder") == true) then
		ex:SetAttribute("_MFPlaceholder", nil)
		return ex
	end
	local inst = Instance.new(cls)
	inst.Name = name
	inst.Parent = parent
	return inst
end
{helpers}
local backdropGui: ScreenGui? = nil
local modalBackdrop: Frame? = nil
{backdrop_setup}{asset_attrs}
local _INTERNAL_NAMES: {{ [string]: boolean }} = {{
	BgFill = true, Content = true, ShapeArt = true, DropShadow = true, InnerBevel = true, InnerGloss = true,
	Gloss = true, Lip = true, LipBack = true, StripesClip = true, CloseIcon = true, Bar1 = true, Bar2 = true,
	RightClip = true, LeftClip = true, CenterMask = true, ModalBackdrop = true,
	Label = true, Icon = true, Fill = true, Track = true, Knob = true,
	Title = true, Rarity = true, CooldownLabel = true, Viewport = true,
}}
local function _isInternalName(name: string): boolean
	if _INTERNAL_NAMES[name] then return true end
	if string.sub(name, -7) == "_Shadow" or string.sub(name, -13) == "_Shadow_Outer" then return true end
	if string.sub(name, 1, 7) == "Stripe_" then return true end
	return false
end
local function _collectRefs(container: Instance): {{ [string]: GuiObject }}
	local refs: {{ [string]: GuiObject }} = {{}}
	for _, desc in ipairs(container:GetDescendants()) do
		if desc:IsA("GuiObject") and not _isInternalName(desc.Name) and desc:GetAttribute("_MFPlaceholder") ~= true then
			if refs[desc.Name] == nil then refs[desc.Name] = desc end
		end
	end
	return refs
end
local function _applyBar(target: GuiObject?, ratio: number)
	if not target then return end
	local r = math.clamp(ratio, 0, 1)
	target:SetAttribute("Value", r)
	local fill = target:FindFirstChild("Fill")
	if not fill then
		local trk = target:FindFirstChild("Track")
		if trk then fill = trk:FindFirstChild("Fill") end
	end
	if fill and fill:IsA("GuiObject") then
		fill.AnchorPoint = Vector2.new(0, 0.5)
		fill.Position = UDim2.fromScale(0, 0.5)
		fill.Size = UDim2.fromScale(r, 1)
	end
end

local Refs: {{ [string]: GuiObject }} = {{}}
local Views: {{ [string]: ViewSlice }} = {{}}
local _modalRoots: {{ [string]: GuiObject }} = {{}}
if modalBackdrop then Refs.ModalBackdrop = modalBackdrop end
"#,
        extra_svcs = extra_svcs,
        gui_q = luau_str(gui_name),
        patch = if opts.patch_mode { "true" } else { "false" },
        font_url = luau_str(font_url),
        font_weight = font_weight,
        theme_hdr = theme_palette_header,
        mount_parent = mount_parent,
        helpers = helpers,
        backdrop_setup = backdrop_setup,
        asset_attrs = asset_attrs,
    ));

    out.push_str(&combined_body);

    out.push_str(
        r#"
local function closeModals()
	for _, mRoot in pairs(_modalRoots) do
		mRoot.Visible = false
	end
	if modalBackdrop then
		modalBackdrop.Visible = false
	end
end

local function openModal(modalName: string)
	local found = false
	for name, mRoot in pairs(_modalRoots) do
		local isTarget = (name == modalName)
		mRoot.Visible = isTarget
		if isTarget then found = true end
	end
	if modalBackdrop then
		modalBackdrop.Visible = found
	end
end
"#,
    );

    if is_module {
        out.push_str(
            r#"
return {
	Gui = gui,
	BackdropGui = backdropGui,
	ModalBackdrop = modalBackdrop,
	Views = Views,
	Refs = Refs,
	SetBar = function(refName: string, ratio: number) _applyBar(Refs[refName], ratio) end,
	OpenModal = openModal,
	CloseModals = closeModals,
	Destroy = function()
		if backdropGui and backdropGui.Parent then backdropGui:Destroy() end
		if gui and gui.Parent then gui:Destroy() end
	end,
}
end

return Bundle
"#,
        );
    } else {
        out.push_str(&format!(
            "\nprint(\"[MeshForge Bundle] Built {} view(s) -> StarterGui.\" .. GUI_NAME)\n",
            resolved_views.len()
        ));
    }

    out
}
