// Multi-View / Shared-ScreenGui Bundle Exporter (`ui_bundle` / `shared_gui`)
// Exports HUD + multiple Modals inside ONE shared ScreenGui + ONE shared ModalBackdrop
// (ScreenInsets.None, IgnoreGuiInset = true) while preserving each modal's intact RootCanvas
// (`UIAspectRatioConstraint` = sw/sh, e.g. 1.7778) with zero manual reparenting and 0 `--!strict` errors.

use std::collections::HashMap;

use super::compute_ui_dimensions;
use super::roblox_layers::{build_rpath_rect_map, build_spatial_tree, collect_spec_asset_map, emit_luau_node, normalize_rpath};
use super::roblox_script::{
    build_luau_helpers, clean_comment, luau_str, pascal_ref_key, resolve_view_root_name, safe_ident,
    RobloxUiExportOptions,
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
    let has_any_hud = resolved_views.iter().any(|(_, _, _, _, is_m, _)| !*is_m);
    let split_modal_gui = has_any_modal && has_any_hud;
    let any_modal_init_vis = resolved_views.iter().any(|(_, _, _, _, is_m, vis)| *is_m && *vis);

    // Pre-generate all view bodies so helper tree-shaking and theme_module palette rewrite cover every view
    let is_module = opts.view_module || opts.polaris_module;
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
        let (root_frame_name, unwrap_full_root) = resolve_view_root_name(
            sp,
            &nodes,
            &roots,
            sw_f,
            sh_f,
            Some(vname.as_str()),
            true,
        );
        let direct_single_hud_root = !*is_modal && !unwrap_full_root && roots.len() == 1;
        let view_parent_gui = if *is_modal && split_modal_gui { "modalGui :: Instance" } else { "gui" };
        let root_var = format!("root_{}", vi);
        let mut vb = String::with_capacity(2048);
        if direct_single_hud_root {
            let ri = roots[0];
            let rl = &sp.layers[nodes[ri].layer_idx];
            let rname = safe_ident(&rl.id, nodes[ri].layer_idx);
            vb.push_str(&format!(
                "\n-- === View: {vclean} ({sw}x{sh}, modal=false, visible={vis}) ===\n\
                 do\n",
                vclean = clean_comment(vname),
                sw = sw,
                sh = sh,
                vis = if *init_vis { "true" } else { "false" },
            ));
            emit_luau_node(
                &mut vb,
                sp,
                &nodes,
                ri,
                "gui",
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
                true,
            );
            vb.push_str(&format!(
                "\tlocal {rv}: GuiObject = gui:FindFirstChild({rq}) :: GuiObject\n\
                 \tif {rv} then {rv}.Visible = {vis} end\n",
                rv = root_var,
                rq = luau_str(&rname),
                vis = if *init_vis { "true" } else { "false" },
            ));
        } else {
            vb.push_str(&format!(
                "\n-- === View: {vclean} ({sw}x{sh}, modal={is_m}, visible={vis}) ===\n\
                 do\n\
                 \tlocal {rv}: Frame = makeEl(\"Frame\", {rname}, {pgui}, 0.5, 0.5, 1, 1, {z}, false)\n\
                 \t{rv}.BackgroundTransparency = 1; {rv}.Visible = {vis}\n",
                vclean = clean_comment(vname),
                sw = sw,
                sh = sh,
                is_m = is_modal,
                vis = if *init_vis { "true" } else { "false" },
                rv = root_var,
                rname = luau_str(&root_frame_name),
                pgui = view_parent_gui,
                z = if *is_modal { 10 + vi * 2 } else { 1 },
            ));
            if *is_modal {
                vb.push_str(&format!(
                    "\tlocal {rv}_ar = {rv}:FindFirstChildOfClass(\"UIAspectRatioConstraint\") or Instance.new(\"UIAspectRatioConstraint\")\n\
                     \t{rv}_ar.AspectRatio = {aspect:.4}; {rv}_ar.Parent = {rv}\n\
                     \tlocal {rv}_sc = {rv}:FindFirstChildOfClass(\"UIScale\") or Instance.new(\"UIScale\")\n\
                     \t{rv}_sc.Scale = 1; {rv}_sc.Parent = {rv}\n",
                    rv = root_var,
                    aspect = aspect,
                ));
                if is_module {
                    vb.push_str(&format!("\t_modalRoots[{vq}] = {rv}\n", vq = luau_str(vname), rv = root_var));
                }
            }
            if unwrap_full_root {
                let wrap_ni = roots[0];
                let wrap_layer = &sp.layers[nodes[wrap_ni].layer_idx];
                for &ci in &nodes[wrap_ni].children {
                    emit_luau_node(
                        &mut vb,
                        sp,
                        &nodes,
                        ci,
                        &root_var,
                        &wrap_layer.id,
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
            } else {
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
            }
        }
        if is_module {
            // Collect per-view Refs + PascalCase aliases + ViewSlice entry
            vb.push_str(&format!(
                "\tlocal vRefs: {{ [string]: GuiObject }} = _collectRefs({rv})\n\
                 \tif {rv} and not _isInternalName({rv}.Name) and vRefs[{rv}.Name] == nil then vRefs[{rv}.Name] = {rv} end\n",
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
        } else {
            vb.push_str("end\n");
        }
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

    let (helpers, need_resolve_img, _need_uis) = build_luau_helpers(&combined_body, !merged_assets.is_empty());

    let mut extra_svcs = String::new();
    if need_resolve_img {
        extra_svcs.push_str("local InsertService = game:GetService(\"InsertService\")\n");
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
             \tModalGui: ScreenGui?,\n\
             \tBackdropGui: ScreenGui?,\n\
             \tModalBackdrop: Frame?,\n\
             \tViews: {{ [string]: ViewSlice }},\n\
             \tRefs: {{ [string]: GuiObject }},\n\
             \tSetBar: (refName: string, ratio: number) -> (),\n\
             \tOpenModal: (modalName: string) -> (),\n\
             \tToggleModal: (modalName: string) -> (),\n\
             \tCloseModals: () -> (),\n\
             \tSwitchTab: (groupName: string, pageId: string) -> (),\n\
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

    let main_display_order = if has_any_hud { 10 } else { 20 };
    let modal_gui_setup = if split_modal_gui {
        r#"local modalGuiName = GUI_NAME .. "_Modals"
local exMg = MOUNT_PARENT:FindFirstChild(modalGuiName)
local mGui: ScreenGui
if PATCH_MODE and exMg and exMg:IsA("ScreenGui") then
	mGui = exMg
else
	if exMg then exMg:Destroy() end
	mGui = Instance.new("ScreenGui")
	mGui.Name = modalGuiName
	mGui.Parent = MOUNT_PARENT
end
mGui.ResetOnSpawn = false
mGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
mGui.IgnoreGuiInset = false
mGui.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
mGui.DisplayOrder = 20
modalGui = mGui
"#
    } else {
        ""
    };
    let backdrop_setup = if has_any_modal {
        let bd_order = if split_modal_gui { "19" } else { "gui.DisplayOrder - 1" };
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
bdGui.DisplayOrder = {bd_order}
backdropGui = bdGui
local backdrop: Frame = makeEl("Frame", "ModalBackdrop", bdGui, 0.5, 0.5, 1, 1, 0, true)
backdrop.BackgroundColor3 = Color3.fromRGB(14, 10, 8); backdrop.BackgroundTransparency = 0.45
backdrop.Visible = {bd_vis}
modalBackdrop = backdrop
{modal_gui_setup}"#,
            bd_order = bd_order,
            bd_vis = if any_modal_init_vis { "true" } else { "false" },
            modal_gui_setup = modal_gui_setup,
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
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")
local GuiService = game:GetService("GuiService")
local Lighting = game:GetService("Lighting")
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
gui.DisplayOrder = {main_ord}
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
local modalGui: ScreenGui? = nil
local backdropGui: ScreenGui? = nil
local modalBackdrop: Frame? = nil
{backdrop_setup}{asset_attrs}
"#,
        extra_svcs = extra_svcs,
        gui_q = luau_str(gui_name),
        patch = if opts.patch_mode { "true" } else { "false" },
        font_url = luau_str(font_url),
        font_weight = font_weight,
        main_ord = main_display_order,
        theme_hdr = theme_palette_header,
        mount_parent = mount_parent,
        helpers = helpers,
        backdrop_setup = backdrop_setup,
        asset_attrs = asset_attrs,
    ));

    if is_module {
        out.push_str(
            r#"local _INTERNAL_NAMES: { [string]: boolean } = {
	BgFill = true, Content = true, ShapeArt = true, DropShadow = true, InnerBevel = true, InnerRim = true, InnerGloss = true,
	Gloss = true, Lip = true, LipBack = true, StripesClip = true, StudsOverlay = true, DiagStripes = true, ShineSweep = true, Cap = true,
	VectorIcon = true, CloseIcon = true, Bar1 = true, Bar2 = true, _MFAnim = true, _MFPattern = true,
	RightClip = true, LeftClip = true, CenterMask = true, ModalBackdrop = true,
	Label = true, Icon = true, Fill = true, Track = true, Knob = true,
	Title = true, Rarity = true, CooldownLabel = true, Viewport = true,
}
local function _isInternalName(name: string): boolean
	if _INTERNAL_NAMES[name] then return true end
	if string.sub(name, 1, 3) == "_MF" then return true end
	if string.sub(name, -7) == "_Shadow" or string.sub(name, -13) == "_Shadow_Outer" then return true end
	if string.sub(name, 1, 7) == "Stripe_" or string.sub(name, 1, 5) == "Stud_" or string.sub(name, 1, 11) == "DiagStripe_" or string.sub(name, 1, 9) == "IconPart_" then return true end
	return false
end
local function _collectRefs(container: Instance): { [string]: GuiObject }
	local refs: { [string]: GuiObject } = {}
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
	local knob = target:FindFirstChild("Knob") or (target:FindFirstChild("Track") and (target:FindFirstChild("Track") :: Instance):FindFirstChild("Knob"))
	if knob and knob:IsA("GuiObject") then
		knob.Position = UDim2.fromScale(r, 0.5)
	end
end

local Refs: { [string]: GuiObject } = {}
local Views: { [string]: ViewSlice } = {}
local _modalRoots: { [string]: GuiObject } = {}
if modalBackdrop then Refs.ModalBackdrop = modalBackdrop end
"#,
        );
    }

    out.push_str(&combined_body);

    if is_module {
    out.push_str(
        r#"
local _animConns: { RBXScriptConnection } = {}
local _isRunning = RunService:IsRunning()
local _modalGen = 0
local _activeModalName: string? = nil
local _tabPagesByGroup: { [string]: { { page: string, obj: GuiObject } } } = {}
local _tabBtnsByGroup: { [string]: { { page: string, btn: GuiButton } } } = {}
local _hotkeyBindings: { { key: Enum.KeyCode, fn: () -> () } } = {}

local function _tweenScale(sc: UIScale, target: number, dur: number, style: Enum.EasingStyle)
	if not _isRunning then
		sc.Scale = target
		return
	end
	TweenService:Create(sc, TweenInfo.new(dur, style, Enum.EasingDirection.Out), { Scale = target }):Play()
end

local function _applyRadialSweep(obj: GuiObject, frac: number)
	local v = math.clamp(frac, 0, 1)
	local rClip = obj:FindFirstChild("RightClip")
	local lClip = obj:FindFirstChild("LeftClip")
	local rFill = if rClip then rClip:FindFirstChild("Fill") else nil
	local lFill = if lClip then lClip:FindFirstChild("Fill") else nil
	if rClip and rClip:IsA("GuiObject") then rClip.Visible = v > 0.001 end
	if lClip and lClip:IsA("GuiObject") then lClip.Visible = v > 0.5 end
	if rFill then
		local rg = rFill:FindFirstChild("RadialGrad") or rFill:FindFirstChildOfClass("UIGradient")
		if rg and rg:IsA("UIGradient") then rg.Rotation = math.min(v * 360, 180) end
	end
	if lFill then
		local lg = lFill:FindFirstChild("RadialGrad") or lFill:FindFirstChildOfClass("UIGradient")
		if lg and lg:IsA("UIGradient") then lg.Rotation = 180 + math.max(v * 360 - 180, 0) end
	end
end

local function _parseColorAttr(val: any, fallback: Color3): Color3
	if typeof(val) == "Color3" then return val :: Color3 end
	local s = string.gsub(tostring(val or ""), "^#", "")
	if #s >= 6 then
		local r = tonumber(string.sub(s, 1, 2), 16)
		local g = tonumber(string.sub(s, 3, 4), 16)
		local b = tonumber(string.sub(s, 5, 6), 16)
		if r and g and b then return Color3.fromRGB(r, g, b) end
	end
	return fallback
end

local function switchTab(groupName: string, pageId: string)
	local gKey = if groupName ~= "" then groupName else "default"
	local pages = _tabPagesByGroup[gKey]
	if not pages then
		for k, list in pairs(_tabPagesByGroup) do
			for _, item in ipairs(list) do
				if string.lower(item.page) == string.lower(pageId) then
					gKey = k
					pages = list
					break
				end
			end
			if pages then break end
		end
	end
	local btns = _tabBtnsByGroup[gKey]
	if btns then
		local anyBtns: any = btns
		if not anyBtns._stylesCached then
			anyBtns._stylesCached = true
			for _, entry in ipairs(btns) do
				local bg = entry.btn:FindFirstChild("BgFill")
				local gr = (if bg then bg:FindFirstChildOfClass("UIGradient") else nil) or entry.btn:FindFirstChildOfClass("UIGradient")
				local st = entry.btn:FindFirstChild("BorderStroke") or entry.btn:FindFirstChildOfClass("UIStroke")
				local isInitVis = false
				if pages then
					for _, item in ipairs(pages) do
						if string.lower(item.page) == string.lower(entry.page) and item.obj.Visible then isInitVis = true; break end
					end
				end
				if isInitVis and not anyBtns._activeGrad and gr and gr:IsA("UIGradient") then
					anyBtns._activeGrad = gr.Color
					anyBtns._activeStroke = if st and st:IsA("UIStroke") then st.Color else nil
				elseif not isInitVis and not anyBtns._inactiveGrad and gr and gr:IsA("UIGradient") then
					anyBtns._inactiveGrad = gr.Color
					anyBtns._inactiveStroke = if st and st:IsA("UIStroke") then st.Color else nil
				end
			end
		end
	end
	if pages then
		for _, item in ipairs(pages) do
			local show = string.lower(item.page) == string.lower(pageId)
			item.obj.Visible = show
			if show and _isRunning then
				local sc = item.obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
				sc.Parent = item.obj
				sc.Scale = 0.96
				_tweenScale(sc, 1.0, 0.20, Enum.EasingStyle.Back)
			end
		end
	end
	if btns then
		local anyBtns: any = btns
		for _, entry in ipairs(btns) do
			local active = string.lower(entry.page) == string.lower(pageId)
			entry.btn:SetAttribute("MFState", if active then "active" else "normal")
			local bg = entry.btn:FindFirstChild("BgFill")
			local gr = (if bg then bg:FindFirstChildOfClass("UIGradient") else nil) or entry.btn:FindFirstChildOfClass("UIGradient")
			if gr and gr:IsA("UIGradient") and anyBtns._activeGrad and anyBtns._inactiveGrad then
				gr.Color = if active then anyBtns._activeGrad else anyBtns._inactiveGrad
			end
			local st = entry.btn:FindFirstChild("BorderStroke") or entry.btn:FindFirstChildOfClass("UIStroke")
			if st and st:IsA("UIStroke") and _isRunning then
				local origCol = st:GetAttribute("_OrigColor")
				if origCol == nil then
					origCol = st.Color
					st:SetAttribute("_OrigColor", origCol)
				end
				local targetCol: Color3 = if active then (anyBtns._activeStroke or Color3.fromRGB(255, 255, 255)) else (anyBtns._inactiveStroke or (origCol :: Color3))
				TweenService:Create(st, TweenInfo.new(0.16), { Color = targetCol }):Play()
			end
			local sc = entry.btn:FindFirstChildOfClass("UIScale")
			if sc then _tweenScale(sc, if active then 1.04 else 1.0, 0.16, Enum.EasingStyle.Back) end
		end
	end
end

local function closeModals()
	_modalGen += 1
	local gen = _modalGen
	_activeModalName = nil
	pcall(function() GuiService.SelectedObject = nil end)
	local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
	if blur and blur:IsA("BlurEffect") and _isRunning then
		TweenService:Create(blur, TweenInfo.new(0.16), { Size = 0 }):Play()
	end
	for _, mRoot in pairs(_modalRoots) do
		if mRoot.Visible then
			if _isRunning then
				local sc = mRoot:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
				sc.Parent = mRoot
				local tw = TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { Scale = 0.90 })
				tw:Play()
				tw.Completed:Connect(function()
					if _modalGen == gen then mRoot.Visible = false end
				end)
			else
				mRoot.Visible = false
			end
		end
	end
	if modalBackdrop and modalBackdrop.Visible then
		if _isRunning then
			local tw = TweenService:Create(modalBackdrop, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { BackgroundTransparency = 1 })
			tw:Play()
			tw.Completed:Connect(function()
				if _modalGen == gen and modalBackdrop then
					modalBackdrop.Visible = false
				end
			end)
		else
			modalBackdrop.Visible = false
		end
	end
end

local function openModal(modalName: string)
	_modalGen += 1
	local gen = _modalGen
	local found = false
	local wantLow = string.lower(modalName)
	for name, mRoot in pairs(_modalRoots) do
		local isTarget = (name == modalName) or (string.lower(name) == wantLow)
		if isTarget then
			found = true
			_activeModalName = name
			mRoot.Visible = true
			local sc = mRoot:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
			sc.Parent = mRoot
			if _isRunning then
				sc.Scale = 0.88
				TweenService:Create(sc, TweenInfo.new(0.26, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
				local ci = 0
				for _, d in ipairs(mRoot:GetDescendants()) do
					if d:IsA("GuiObject") and (string.sub(d.Name, 1, 5) == "card_" or string.sub(d.Name, 1, 5) == "slot_") then
						ci += 1
						if ci <= 20 then
							local csc = d:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
							csc.Parent = d
							csc.Scale = 0.92
							local idx = ci
							task.delay(idx * 0.025, function()
								if d.Parent and _modalGen == gen then
									_tweenScale(csc, 1.0, 0.22, Enum.EasingStyle.Back)
								end
							end)
						end
					end
				end
			else
				sc.Scale = 1.0
			end
		else
			mRoot.Visible = false
		end
	end
	if not found then _activeModalName = nil end
	if found and _isRunning then
		local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
		if not blur then
			local b = Instance.new("BlurEffect")
			b.Name = "MeshForgeUIBlur"; b.Size = 0; b.Parent = Lighting
			blur = b
		end
		if blur and blur:IsA("BlurEffect") then
			TweenService:Create(blur, TweenInfo.new(0.22), { Size = 10 }):Play()
		end
	end
	if modalBackdrop then
		if found then
			local alreadyVis = modalBackdrop.Visible and modalBackdrop.BackgroundTransparency < 0.95
			modalBackdrop.Visible = true
			if _isRunning then
				if not alreadyVis then modalBackdrop.BackgroundTransparency = 1 end
				TweenService:Create(modalBackdrop, TweenInfo.new(0.20, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { BackgroundTransparency = 0.45 }):Play()
			else
				modalBackdrop.BackgroundTransparency = 0.45
			end
		else
			modalBackdrop.Visible = false
		end
	end
end

local function toggleModal(modalName: string)
	if _activeModalName and string.lower(_activeModalName) == string.lower(modalName) then
		closeModals()
	else
		openModal(modalName)
	end
end

local function _bindBundleAnimations()
	if not _isRunning then return end
	local rainbows: { UIGradient } = {}
	local bobbers: { { obj: GuiObject, basePos: UDim2, baseRot: number, phase: number, layManaged: boolean, scale: UIScale? } } = {}
	local floaters: { { obj: GuiObject, basePos: UDim2, baseRot: number, phase: number, layManaged: boolean } } = {}
	local pulsers: { { obj: GuiObject, scale: UIScale, phase: number } } = {}
	local spinners: { { obj: GuiObject, baseRot: number } } = {}
	local shakers: { { obj: GuiObject, baseRot: number, phase: number } } = {}
	local glowPulsers: { { stroke: UIStroke, baseTr: number, phase: number } } = {}
	local shines: { { frame: GuiObject, phase: number } } = {}
	local containers: { Instance } = { gui }
	if modalGui then table.insert(containers, modalGui) end

	if modalBackdrop then
		table.insert(_animConns, modalBackdrop.InputBegan:Connect(function(inp: InputObject)
			if _activeModalName and (inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch) then
				closeModals()
			end
		end))
	end

	for _, rootGui in ipairs(containers) do
		for _, desc in ipairs(rootGui:GetDescendants()) do
			if desc:IsA("GuiObject") then
				local anim = string.lower(tostring(desc:GetAttribute("Anim") or ""))
				local pat = string.lower(tostring(desc:GetAttribute("Pattern") or ""))
				local kind = string.lower(tostring(desc:GetAttribute("MFKind") or ""))
				local action = tostring(desc:GetAttribute("MFAction") or "")
				local tabGroup = tostring(desc:GetAttribute("MFTabGroup") or "")
				local tabPage = tostring(desc:GetAttribute("MFTabPage") or "")
				local hotkey = tostring(desc:GetAttribute("MFHotkey") or "")
				local layManaged = (desc.Parent ~= nil) and (desc.Parent:FindFirstChildWhichIsA("UIGridStyleLayout") ~= nil)

				if tabPage ~= "" then
					local g = if tabGroup ~= "" then tabGroup else "default"
					if not _tabPagesByGroup[g] then _tabPagesByGroup[g] = {} end
					table.insert(_tabPagesByGroup[g], { page = tabPage, obj = desc })
				end
				if pat == "rainbow" or anim == "rainbow" then
					local bg = desc:FindFirstChild("BgFill")
					local g = desc:FindFirstChildOfClass("UIGradient") or (if bg then bg:FindFirstChildOfClass("UIGradient") else nil)
					if g and g:IsA("UIGradient") then table.insert(rainbows, g) end
				end
				if anim == "bob" then
					local bsc: UIScale? = nil
					if layManaged then
						local s = desc:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
						s.Parent = desc; bsc = s
					end
					table.insert(bobbers, { obj = desc, basePos = desc.Position, baseRot = desc.Rotation, phase = #bobbers * 0.75, layManaged = layManaged, scale = bsc })
				elseif anim == "float" then
					table.insert(floaters, { obj = desc, basePos = desc.Position, baseRot = desc.Rotation, phase = #floaters * 0.85, layManaged = layManaged })
				elseif anim == "spin" or anim == "rotate" then
					table.insert(spinners, { obj = desc, baseRot = desc.Rotation })
				elseif anim == "shake" then
					table.insert(shakers, { obj = desc, baseRot = desc.Rotation, phase = #shakers * 0.7 })
				elseif anim == "glow_pulse" then
					local st = desc:FindFirstChild("BorderStroke") or desc:FindFirstChildOfClass("UIStroke")
					if st and st:IsA("UIStroke") then
						table.insert(glowPulsers, { stroke = st, baseTr = st.Transparency, phase = #glowPulsers * 0.8 })
					end
				end
				if anim == "pulse" then
					local sc = desc:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
					sc.Parent = desc
					table.insert(pulsers, { obj = desc, scale = sc, phase = #pulsers * 0.65 })
				end
				local sh = desc:FindFirstChild("ShineSweep", true)
				if sh and sh:IsA("GuiObject") and (sh.Parent == desc or (sh.Parent and sh.Parent.Parent == desc)) then
					table.insert(shines, { frame = sh, phase = #shines * 0.85 })
				else
					sh = nil
				end
				if desc:IsA("GuiButton") then
					local sc = desc:FindFirstChildOfClass("UIScale") or Instance.new("UIScale")
					sc.Parent = desc
					local hovered = false
					local hSc = if anim == "hover" then 1.09 else 1.06
					table.insert(_animConns, desc.MouseEnter:Connect(function()
						if desc:GetAttribute("Disabled") == true then return end
						hovered = true
						desc:SetAttribute("_Hovered", true)
						_tweenScale(sc, hSc, 0.14, Enum.EasingStyle.Back)
						if sh and sh:IsA("GuiObject") then
							sh.Position = UDim2.fromScale(-0.5, 0.5)
							TweenService:Create(sh, TweenInfo.new(0.45, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.5, 0.5) }):Play()
						end
					end))
					table.insert(_animConns, desc.MouseLeave:Connect(function()
						hovered = false
						desc:SetAttribute("_Hovered", false)
						_tweenScale(sc, 1.0, 0.16, Enum.EasingStyle.Quad)
					end))
					table.insert(_animConns, desc.MouseButton1Down:Connect(function()
						if desc:GetAttribute("Disabled") == true then return end
						_tweenScale(sc, 0.92, 0.08, Enum.EasingStyle.Quad)
					end))
					table.insert(_animConns, desc.MouseButton1Up:Connect(function()
						if desc:GetAttribute("Disabled") == true then return end
						_tweenScale(sc, if hovered then (hSc - 0.02) else 1.0, 0.16, Enum.EasingStyle.Back)
					end))
					local actLow = string.lower(action)
					if string.sub(actLow, 1, 4) == "tab:" then
						local rest = string.sub(action, 5)
						local grp, pg = string.match(rest, "^([^:]+):(.+)$")
						local g = grp or (if tabGroup ~= "" then tabGroup else "default")
						local p = pg or rest
						if not _tabBtnsByGroup[g] then _tabBtnsByGroup[g] = {} end
						table.insert(_tabBtnsByGroup[g], { page = p, btn = desc })
					end
					if kind == "toggle" then
						local onCol = _parseColorAttr(desc:GetAttribute("CheckedColor"), Color3.fromRGB(34, 197, 94))
						local offCol = _parseColorAttr(desc:GetAttribute("UncheckedColor"), Color3.fromRGB(51, 65, 85))
						table.insert(_animConns, desc.Activated:Connect(function()
							local chk = not (desc:GetAttribute("Checked") == true)
							desc:SetAttribute("Checked", chk)
							local trk = desc:FindFirstChild("Track") or desc
							local kn = trk:FindFirstChild("Knob")
							if kn and kn:IsA("GuiObject") then
								TweenService:Create(kn, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(if chk then 0.73 else 0.27, 0.5) }):Play()
							end
							if trk:IsA("GuiObject") then
								TweenService:Create(trk, TweenInfo.new(0.16), { BackgroundColor3 = if chk then onCol else offCol }):Play()
							end
						end))
					elseif actLow == "close" or desc:FindFirstChild("CloseIcon") ~= nil then
						table.insert(_animConns, desc.Activated:Connect(closeModals))
					elseif string.sub(actLow, 1, 5) == "open:" then
						local tgt = string.sub(action, 6)
						local fn = function() openModal(tgt) end
						table.insert(_animConns, desc.Activated:Connect(fn))
						if hotkey ~= "" then
							local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
							if okK and kc then table.insert(_hotkeyBindings, { key = kc, fn = fn }) end
						end
					elseif string.sub(actLow, 1, 7) == "toggle:" then
						local tgt = string.sub(action, 8)
						local fn = function() toggleModal(tgt) end
						table.insert(_animConns, desc.Activated:Connect(fn))
						if hotkey ~= "" then
							local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
							if okK and kc then table.insert(_hotkeyBindings, { key = kc, fn = fn }) end
						end
					elseif string.sub(actLow, 1, 4) == "tab:" then
						local rest = string.sub(action, 5)
						local grp, pg = string.match(rest, "^([^:]+):(.+)$")
						local g = grp or (if tabGroup ~= "" then tabGroup else "default")
						local p = pg or rest
						local fn = function() switchTab(g, p) end
						table.insert(_animConns, desc.Activated:Connect(fn))
					end
				elseif kind == "slider" then
					local trk = desc:FindFirstChild("Track") or desc
					local dragging = false
					local function setFromX(absX: number)
						if not trk:IsA("GuiObject") then return end
						local w = trk.AbsoluteSize.X
						if w <= 1 then return end
						local r = math.clamp((absX - trk.AbsolutePosition.X) / w, 0, 1)
						_applyBar(desc, r)
					end
					if trk:IsA("GuiObject") then
						trk.Active = true
						table.insert(_animConns, trk.InputBegan:Connect(function(inp: InputObject)
							if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
								dragging = true
								setFromX(inp.Position.X)
							end
						end))
						table.insert(_animConns, UserInputService.InputChanged:Connect(function(inp: InputObject)
							if dragging and (inp.UserInputType == Enum.UserInputType.MouseMovement or inp.UserInputType == Enum.UserInputType.Touch) then
								setFromX(inp.Position.X)
							end
						end))
						table.insert(_animConns, UserInputService.InputEnded:Connect(function(inp: InputObject)
							if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
								dragging = false
							end
						end))
					end
				elseif kind == "radial" then
					_applyRadialSweep(desc, tonumber(desc:GetAttribute("Value")) or 0.75)
					table.insert(_animConns, desc:GetAttributeChangedSignal("Value"):Connect(function()
						_applyRadialSweep(desc, tonumber(desc:GetAttribute("Value")) or 0)
					end))
				elseif kind == "bar" then
					table.insert(_animConns, desc:GetAttributeChangedSignal("Value"):Connect(function()
						local v = math.clamp(tonumber(desc:GetAttribute("Value")) or 0, 0, 1)
						local fl = desc:FindFirstChild("Fill")
						if fl and fl:IsA("GuiObject") then
							fl.AnchorPoint = Vector2.new(0, 0.5)
							TweenService:Create(fl, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {
								Size = UDim2.fromScale(v, 1),
								Position = UDim2.fromScale(0, 0.5),
							}):Play()
						end
					end))
				end
				if kind == "cooldown_radial" then
					local cdLbl = desc:FindFirstChild("CooldownLabel")
					local cdConn: RBXScriptConnection? = nil
					_applyRadialSweep(desc, tonumber(desc:GetAttribute("Value")) or 0)
					table.insert(_animConns, desc:GetAttributeChangedSignal("CooldownDuration"):Connect(function()
						local dur = tonumber(desc:GetAttribute("CooldownDuration")) or 0
						if cdConn then cdConn:Disconnect(); cdConn = nil end
						if dur <= 0.01 then
							desc:SetAttribute("Disabled", false)
							_applyRadialSweep(desc, 0)
							if cdLbl and cdLbl:IsA("TextLabel") then cdLbl.Text = "" end
							return
						end
						desc:SetAttribute("Disabled", true)
						local tEnd = os.clock() + dur
						cdConn = RunService.Heartbeat:Connect(function()
							local rem = math.max(0, tEnd - os.clock())
							local frac = rem / dur
							desc:SetAttribute("Value", frac)
							_applyRadialSweep(desc, frac)
							if cdLbl and cdLbl:IsA("TextLabel") then
								cdLbl.Text = if rem > 0.05 then string.format("%.1fs", rem) else ""
							end
							if rem <= 0 then
								if cdConn then cdConn:Disconnect(); cdConn = nil end
								desc:SetAttribute("Disabled", false)
							end
						end)
					end))
				end
			end
		end
	end

	table.insert(_animConns, UserInputService.InputBegan:Connect(function(inp: InputObject, gp: boolean)
		if _activeModalName and (inp.KeyCode == Enum.KeyCode.Escape or inp.KeyCode == Enum.KeyCode.ButtonB) then
			closeModals()
			return
		end
		if gp then return end
		for _, hk in ipairs(_hotkeyBindings) do
			if inp.KeyCode == hk.key then hk.fn() end
		end
	end))

	if #rainbows > 0 or #bobbers > 0 or #floaters > 0 or #pulsers > 0 or #spinners > 0 or #shakers > 0 or #glowPulsers > 0 or #shines > 0 then
		local t = 0
		local nextShine = 2.0
		table.insert(_animConns, RunService.RenderStepped:Connect(function(dt: number)
			if not gui.Parent then return end
			t += dt
			for _, g in ipairs(rainbows) do
				local u = (t * 0.42) % 1
				g.Offset = Vector2.new((u * 2) - 1, 0)
			end
			for _, b in ipairs(bobbers) do
				if b.obj.Parent then
					if b.layManaged then
						b.obj.Rotation = b.baseRot + math.sin(t * 2.4 + b.phase) * 2.2
						if b.scale and not b.obj:GetAttribute("_Hovered") then
							b.scale.Scale = 1.0 + math.sin(t * 2.8 + b.phase) * 0.025
						end
					else
						local dy = math.sin(t * 2.8 + b.phase) * 0.010
						b.obj.Position = UDim2.fromScale(b.basePos.X.Scale, b.basePos.Y.Scale + dy)
						b.obj.Rotation = b.baseRot + math.sin(t * 2.0 + b.phase) * 2.0
					end
				end
			end
			for _, f in ipairs(floaters) do
				if f.obj.Parent then
					if f.layManaged then
						f.obj.Rotation = f.baseRot + math.sin(t * 1.8 + f.phase) * 2.6
					else
						local dx = math.cos(t * 1.5 + f.phase) * 0.006
						local dy = math.sin(t * 2.2 + f.phase) * 0.009
						f.obj.Position = UDim2.fromScale(f.basePos.X.Scale + dx, f.basePos.Y.Scale + dy)
					end
				end
			end
			for _, p in ipairs(pulsers) do
				if p.obj.Parent and not p.obj:GetAttribute("_Hovered") then
					p.scale.Scale = 1.0 + math.max(0, math.sin(t * 2.6 + p.phase)) * 0.045
				end
			end
			for _, sp in ipairs(spinners) do
				if sp.obj.Parent then sp.obj.Rotation = (sp.baseRot + t * 90) % 360 end
			end
			for _, sh in ipairs(shakers) do
				if sh.obj.Parent then
					local cyc = (t + sh.phase) % 2.8
					if cyc < 0.36 then
						sh.obj.Rotation = sh.baseRot + math.sin(cyc * 44) * 5.0 * (1 - cyc / 0.36)
					else
						sh.obj.Rotation = sh.baseRot
					end
				end
			end
			for _, gp in ipairs(glowPulsers) do
				if gp.stroke.Parent then
					gp.stroke.Transparency = math.clamp(gp.baseTr + (0.5 + 0.5 * math.sin(t * 3.0 + gp.phase)) * 0.45, 0, 0.92)
				end
			end
			if #shines > 0 and t >= nextShine then
				nextShine = t + 3.0
				for i, entry in ipairs(shines) do
					task.delay(i * 0.14, function()
						if entry.frame.Parent then
							entry.frame.Position = UDim2.fromScale(-0.5, 0.5)
							TweenService:Create(entry.frame, TweenInfo.new(0.55, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.5, 0.5) }):Play()
						end
					end)
				end
			end
		end))
	end
end
_bindBundleAnimations()
"#,
    );
    }

    if is_module {
        out.push_str(
            r#"
return {
	Gui = gui,
	ModalGui = modalGui,
	BackdropGui = backdropGui,
	ModalBackdrop = modalBackdrop,
	Views = Views,
	Refs = Refs,
	SetBar = function(refName: string, ratio: number) _applyBar(Refs[refName], ratio) end,
	OpenModal = openModal,
	ToggleModal = toggleModal,
	CloseModals = closeModals,
	SwitchTab = switchTab,
	Destroy = function()
		for _, c in ipairs(_animConns) do if c.Connected then c:Disconnect() end end
		table.clear(_animConns)
		local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
		if blur then blur:Destroy() end
		if modalGui and modalGui.Parent then modalGui:Destroy() end
		if backdropGui and backdropGui.Parent then backdropGui:Destroy() end
		if gui and gui.Parent then gui:Destroy() end
	end,
}
end

return Bundle
"#,
        );
    } else {
        if opts.embed_animator {
            let anim_src = build_bundle_animator_luau(gui_name);
            out.push_str("\nlocal animator = gui:FindFirstChild(\"UIAnimator\") or Instance.new(\"LocalScript\")\nanimator.Name = \"UIAnimator\"\nif animator:IsA(\"LocalScript\") then\n\tanimator.Source = [==[\n");
            out.push_str(&anim_src);
            out.push_str("]==]\nend\nanimator.Parent = gui\n");
        }
        out.push_str(&format!(
            "\nprint(\"[MeshForge Bundle] Built {} view(s) -> StarterGui.\" .. GUI_NAME)\n",
            resolved_views.len()
        ));
    }

    out
}

/// Multi-screen StarterGui `.rbxmx` bundle exporter (`hud` Visible=true + `modals`/`docks` Visible=false +
/// separate `<GuiName>_Backdrop` ScreenGui with `ScreenInsets.None` and `IgnoreGuiInset = true`).
/// Ready to import directly into `StarterGui` and preview in Roblox Studio Edit mode without running any code.
pub fn build_roblox_ui_bundle_rbxmx(
    shared_gui_name: &str,
    views: &[UiBundleView],
    asset_map: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
) -> String {
    let per_view: Vec<HashMap<String, String>> = views.iter().map(|_| asset_map.clone()).collect();
    build_roblox_ui_bundle_rbxmx_with_view_assets(shared_gui_name, views, &per_view, opts)
}

pub fn build_roblox_ui_bundle_rbxmx_with_view_assets(
    shared_gui_name: &str,
    views: &[UiBundleView],
    view_assets: &[HashMap<String, String>],
    opts: &RobloxUiExportOptions,
) -> String {
    use super::roblox_rbxmx::{emit_rbxmx_node, xml_esc};

    let gui_name = if shared_gui_name.trim().is_empty() {
        views
            .first()
            .map(|v| v.spec.title.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("MainUI")
    } else {
        shared_gui_name.trim()
    };

    let mut resolved_views: Vec<(String, UiGridSpec, u32, u32, bool, bool, HashMap<String, String>)> = Vec::with_capacity(views.len());
    for (vi, v) in views.iter().enumerate() {
        let mut sp = v.spec.clone();
        super::layout::resolve_retained_layouts(&mut sp);
        let (sw, sh) = compute_ui_dimensions(&sp);
        let mut v_assets = view_assets.get(vi).cloned().unwrap_or_default();
        for (k, val) in collect_spec_asset_map(&sp, &v_assets) {
            v_assets.entry(k).or_insert(val);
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
        resolved_views.push((vname, sp, sw, sh, v.is_modal, v.initial_visible, v_assets));
    }

    let has_any_modal = resolved_views.iter().any(|(_, _, _, _, is_m, _, _)| *is_m);
    let has_any_hud = resolved_views.iter().any(|(_, _, _, _, is_m, _, _)| !*is_m);
    let split_modal_gui = has_any_modal && has_any_hud;
    let any_modal_init_vis = resolved_views.iter().any(|(_, _, _, _, is_m, vis, _)| *is_m && *vis);
    let main_order = resolved_views
        .first()
        .and_then(|(_, sp, _, _, _, _, _)| sp.display_order())
        .unwrap_or(if has_any_hud { 10 } else { 20 });
    let main_order_xml = format!("<int name=\"DisplayOrder\">{}</int>", main_order);

    let companion_bd = if has_any_modal {
        let bd_vis = if any_modal_init_vis { "" } else { "<bool name=\"Visible\">false</bool>" };
        let bd_order = if split_modal_gui { 19 } else { main_order - 1 };
        format!(
            "  <Item class=\"ScreenGui\"><Properties><string name=\"Name\">{g}_Backdrop</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">true</bool><token name=\"ScreenInsets\">0</token><int name=\"DisplayOrder\">{ord}</int><token name=\"ZIndexBehavior\">1</token></Properties>\n\
             \x20   <Item class=\"Frame\"><Properties><string name=\"Name\">ModalBackdrop</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><Color3 name=\"BackgroundColor3\"><R>0.055</R><G>0.039</G><B>0.031</B></Color3><float name=\"BackgroundTransparency\">0.45</float><bool name=\"Active\">true</bool>{vis}<int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">0</int></Properties></Item>\n\
             \x20 </Item>\n",
            g = xml_esc(gui_name),
            ord = bd_order,
            vis = bd_vis,
        )
    } else {
        String::new()
    };

    let mut hud_views_xml = String::with_capacity(8192);
    let mut modal_views_xml = String::with_capacity(8192);
    for (vi, (vname, sp, sw, sh, is_modal, init_vis, v_assets)) in resolved_views.iter().enumerate() {
        let target_xml = if *is_modal && split_modal_gui { &mut modal_views_xml } else { &mut hud_views_xml };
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
        let (root_frame_name, unwrap_full_root) = resolve_view_root_name(
            sp,
            &nodes,
            &roots,
            sw_f,
            sh_f,
            Some(vname.as_str()),
            true,
        );
        let direct_single_hud_root = !*is_modal && !unwrap_full_root && roots.len() == 1;
        if direct_single_hud_root {
            emit_rbxmx_node(
                target_xml,
                sp,
                &nodes,
                roots[0],
                (0.0, 0.0, sw_f, sh_f),
                &rpath_rects,
                v_assets,
                "    ",
                "",
                false,
                None,
                opts.rasterize_shapes,
                true,
                Some(*init_vis),
            );
            continue;
        }
        let z_root = if *is_modal { 10 + vi * 2 } else { 1 };
        let vis_xml = format!("<bool name=\"Visible\">{}</bool>", if *init_vis { "true" } else { "false" });
        let modal_constraints = if *is_modal {
            format!(
                "      <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{:.4}</float></Properties></Item>\n\
                 \x20     <Item class=\"UIScale\"><Properties><float name=\"Scale\">1</float></Properties></Item>\n",
                aspect
            )
        } else {
            String::new()
        };
        let mut inner = String::new();
        if unwrap_full_root {
            let wrap_ni = roots[0];
            for &ci in &nodes[wrap_ni].children {
                emit_rbxmx_node(
                    &mut inner,
                    sp,
                    &nodes,
                    ci,
                    (0.0, 0.0, sw_f, sh_f),
                    &rpath_rects,
                    v_assets,
                    "      ",
                    "",
                    false,
                    None,
                    opts.rasterize_shapes,
                    !*is_modal,
                    None,
                );
            }
        } else {
            for &ri in &roots {
                emit_rbxmx_node(
                    &mut inner,
                    sp,
                    &nodes,
                    ri,
                    (0.0, 0.0, sw_f, sh_f),
                    &rpath_rects,
                    v_assets,
                    "      ",
                    "",
                    false,
                    None,
                    opts.rasterize_shapes,
                    !*is_modal,
                    None,
                );
            }
        }
        target_xml.push_str(&format!(
            "    <Item class=\"Frame\"><Properties><string name=\"Name\">{rname}</string><Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2><UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2><UDim2 name=\"Size\"><XS>1</XS><XO>0</XO><YS>1</YS><YO>0</YO></UDim2><float name=\"BackgroundTransparency\">1</float><bool name=\"Active\">false</bool>{vis}<int name=\"BorderSizePixel\">0</int><int name=\"ZIndex\">{z}</int></Properties>\n\
             {constraints}{inner}    </Item>\n",
            rname = xml_esc(&root_frame_name),
            vis = vis_xml,
            z = z_root,
            constraints = modal_constraints,
            inner = inner,
        ));
    }

    let bundle_animator = build_bundle_animator_luau(gui_name);
    let anim_xml = format!(
        "    <Item class=\"LocalScript\"><Properties><string name=\"Name\">UIAnimator</string><ProtectedString name=\"Source\"><![CDATA[{}]]></ProtectedString></Properties></Item>\n",
        bundle_animator.replace("]]>", "]]]]><![CDATA[>")
    );
    let modal_gui_xml = if split_modal_gui {
        format!(
            "  <Item class=\"ScreenGui\"><Properties><string name=\"Name\">{g}_Modals</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">false</bool><token name=\"ScreenInsets\">2</token><int name=\"DisplayOrder\">20</int><token name=\"ZIndexBehavior\">1</token></Properties>\n\
             {mviews}  </Item>\n",
            g = xml_esc(gui_name),
            mviews = modal_views_xml,
        )
    } else {
        String::new()
    };

    format!(
        "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties><string name=\"Name\">{g}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">false</bool><token name=\"ScreenInsets\">2</token>{ord}<token name=\"ZIndexBehavior\">1</token></Properties>\n\
         {views}{anim}  </Item>\n{bd}{mg}</roblox>\n",
        g = xml_esc(gui_name),
        ord = main_order_xml,
        views = hud_views_xml,
        anim = anim_xml,
        bd = companion_bd,
        mg = modal_gui_xml,
    )
}

fn build_bundle_animator_luau(gui_name: &str) -> String {
    format!(
        r#"-- MeshForge Multi-Screen Bundle UIAnimator (Full Menus, Modals, Tabs, Sliders, Toggles, Radials, Bars, Hotkeys & All 9 Animations)
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")
local GuiService = game:GetService("GuiService")
local Lighting = game:GetService("Lighting")

local gui = script.Parent
if not gui or not gui:IsA("ScreenGui") then return end
local holder = gui.Parent
local bdGui = holder and (holder:FindFirstChild({bd_name}) or holder:WaitForChild({bd_name}, 3))
local modalGui = holder and (holder:FindFirstChild({mg_name}) or holder:WaitForChild({mg_name}, 3))
local backdrop = bdGui and (bdGui:FindFirstChild("ModalBackdrop") or bdGui:WaitForChild("ModalBackdrop", 2))
local conns = {{}}

local events = gui:FindFirstChild("StoreEvents")
if not events then
	events = Instance.new("Folder")
	events.Name = "StoreEvents"
	events.Parent = gui
	local actEv = Instance.new("BindableEvent")
	actEv.Name = "ActionTriggered"; actEv.Parent = events
	local tabEv = Instance.new("BindableEvent")
	tabEv.Name = "TabChanged"; tabEv.Parent = events
end

local function readTag(obj, attrName, childName)
	local a = obj:GetAttribute(attrName)
	if a ~= nil and tostring(a) ~= "" then return tostring(a) end
	local sv = obj:FindFirstChild(childName)
	if sv and sv:IsA("StringValue") then return sv.Value end
	return ""
end

local function parseHexColor(val, fallback)
	if typeof(val) == "Color3" then return val end
	local s = tostring(val or ""):gsub("^#", "")
	if #s >= 6 then
		local r = tonumber(string.sub(s, 1, 2), 16)
		local g = tonumber(string.sub(s, 3, 4), 16)
		local b = tonumber(string.sub(s, 5, 6), 16)
		if r and g and b then return Color3.fromRGB(r, g, b) end
	end
	return fallback
end

local function tweenScale(sc, target, dur, style)
	TweenService:Create(sc, TweenInfo.new(dur or 0.14, style or Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Scale = target }}):Play()
end

local function applyRadialSweep(obj, frac)
	local v = math.clamp(frac or 0, 0, 1)
	local rClip = obj:FindFirstChild("RightClip")
	local lClip = obj:FindFirstChild("LeftClip")
	local rFill = rClip and rClip:FindFirstChild("Fill")
	local lFill = lClip and lClip:FindFirstChild("Fill")
	if rClip and rClip:IsA("GuiObject") then rClip.Visible = v > 0.001 end
	if lClip and lClip:IsA("GuiObject") then lClip.Visible = v > 0.5 end
	if rFill then
		local rg = rFill:FindFirstChild("RadialGrad") or rFill:FindFirstChildOfClass("UIGradient")
		if rg and rg:IsA("UIGradient") then rg.Rotation = math.min(v * 360, 180) end
	end
	if lFill then
		local lg = lFill:FindFirstChild("RadialGrad") or lFill:FindFirstChildOfClass("UIGradient")
		if lg and lg:IsA("UIGradient") then lg.Rotation = 180 + math.max(v * 360 - 180, 0) end
	end
end

local modalGen = 0
local activeModal = nil
local tabPagesByGroup = {{}}
local tabBtnsByGroup = {{}}
local hotkeyBindings = {{}}
local touchHiddenNodes = {{}}

local function switchTab(groupName, pageId)
	local gKey = (groupName and groupName ~= "") and groupName or "default"
	local pages = tabPagesByGroup[gKey]
	if not pages then
		for k, list in pairs(tabPagesByGroup) do
			for _, item in ipairs(list) do
				if string.lower(item.page) == string.lower(pageId) then
					gKey = k; pages = list; break
				end
			end
			if pages then break end
		end
	end
	local btns = tabBtnsByGroup[gKey]
	if btns and not btns._stylesCached then
		btns._stylesCached = true
		for _, entry in ipairs(btns) do
			local bg = entry.btn:FindFirstChild("BgFill")
			local gr = (bg and bg:FindFirstChildOfClass("UIGradient")) or entry.btn:FindFirstChildOfClass("UIGradient")
			local st = entry.btn:FindFirstChild("BorderStroke") or entry.btn:FindFirstChildOfClass("UIStroke")
			local isInitVis = false
			if pages then
				for _, item in ipairs(pages) do
					if string.lower(item.page) == string.lower(entry.page) and item.obj.Visible then isInitVis = true; break end
				end
			end
			if isInitVis and not btns._activeGrad and gr then
				btns._activeGrad = gr.Color; btns._activeStroke = st and st.Color or nil
			elseif not isInitVis and not btns._inactiveGrad and gr then
				btns._inactiveGrad = gr.Color; btns._inactiveStroke = st and st.Color or nil
			end
		end
	end
	if pages then
		for _, item in ipairs(pages) do
			local show = (string.lower(item.page) == string.lower(pageId))
			item.obj.Visible = show
			if show then
				local sc = item.obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", item.obj)
				sc.Scale = 0.96
				tweenScale(sc, 1.0, 0.20, Enum.EasingStyle.Back)
			end
		end
	end
	if btns then
		for _, entry in ipairs(btns) do
			local active = (string.lower(entry.page) == string.lower(pageId))
			entry.btn:SetAttribute("MFState", active and "active" or "normal")
			local bg = entry.btn:FindFirstChild("BgFill")
			local gr = (bg and bg:FindFirstChildOfClass("UIGradient")) or entry.btn:FindFirstChildOfClass("UIGradient")
			if gr and btns._activeGrad and btns._inactiveGrad then
				gr.Color = active and btns._activeGrad or btns._inactiveGrad
			end
			local st = entry.btn:FindFirstChild("BorderStroke") or entry.btn:FindFirstChildOfClass("UIStroke")
			if st and st:IsA("UIStroke") then
				local origCol = st:GetAttribute("_OrigColor")
				if origCol == nil then
					origCol = st.Color
					st:SetAttribute("_OrigColor", origCol)
				end
				local targetCol = active and (btns._activeStroke or Color3.fromRGB(255, 255, 255)) or (btns._inactiveStroke or origCol)
				TweenService:Create(st, TweenInfo.new(0.16), {{ Color = targetCol }}):Play()
			end
			local sc = entry.btn:FindFirstChildOfClass("UIScale")
			if sc then tweenScale(sc, active and 1.04 or 1.0, 0.16, Enum.EasingStyle.Back) end
		end
	end
	events.TabChanged:Fire(gKey, pageId)
end

local function setActiveModal(modalName)
	modalGen += 1
	local gen = modalGen
	local targetParent = modalGui or gui
	local opened = false
	local want = (type(modalName) == "string" and modalName ~= "") and string.lower(modalName) or ""
	activeModal = nil
	for _, ch in ipairs(targetParent:GetChildren()) do
		if ch:IsA("GuiObject") and ch:FindFirstChildOfClass("UIAspectRatioConstraint") then
			local isMatch = (want ~= "" and string.lower(ch.Name) == want)
			local sc = ch:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", ch)
			if isMatch then
				opened = true
				activeModal = ch.Name
				ch.Visible = true
				sc.Scale = 0.88
				TweenService:Create(sc, TweenInfo.new(0.26, Enum.EasingStyle.Back, Enum.EasingDirection.Out), {{ Scale = 1.0 }}):Play()
				local ci = 0
				for _, d in ipairs(ch:GetDescendants()) do
					if d:IsA("GuiObject") and (string.sub(d.Name, 1, 5) == "card_" or string.sub(d.Name, 1, 5) == "slot_") then
						ci += 1
						if ci <= 20 then
							local csc = d:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", d)
							csc.Scale = 0.92
							local idx = ci
							task.delay(idx * 0.025, function()
								if d.Parent and modalGen == gen then tweenScale(csc, 1.0, 0.22, Enum.EasingStyle.Back) end
							end)
						end
					end
				end
			elseif ch.Visible then
				local tw = TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), {{ Scale = 0.90 }})
				tw:Play()
				tw.Completed:Connect(function() if modalGen == gen then ch.Visible = false end end)
			end
		end
	end
	if not opened then pcall(function() GuiService.SelectedObject = nil end) end
	local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
	if opened then
		if not blur then
			blur = Instance.new("BlurEffect")
			blur.Name = "MeshForgeUIBlur"; blur.Size = 0; blur.Parent = Lighting
		end
		TweenService:Create(blur, TweenInfo.new(0.22), {{ Size = 10 }}):Play()
	elseif blur and blur:IsA("BlurEffect") then
		TweenService:Create(blur, TweenInfo.new(0.16), {{ Size = 0 }}):Play()
	end
	if backdrop and backdrop:IsA("GuiObject") then
		if opened then
			local alreadyVis = backdrop.Visible and backdrop.BackgroundTransparency < 0.95
			backdrop.Visible = true
			if not alreadyVis then backdrop.BackgroundTransparency = 1 end
			TweenService:Create(backdrop, TweenInfo.new(0.20, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ BackgroundTransparency = 0.45 }}):Play()
		elseif backdrop.Visible then
			local tw = TweenService:Create(backdrop, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), {{ BackgroundTransparency = 1 }})
			tw:Play()
			tw.Completed:Connect(function() if modalGen == gen and backdrop then backdrop.Visible = false end end)
		end
	end
	gui:SetAttribute("OpenModal", activeModal or "")
end

if backdrop and backdrop:IsA("GuiObject") then
	table.insert(conns, backdrop.InputBegan:Connect(function(inp)
		if activeModal and (inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch) then
			setActiveModal("")
		end
	end))
end

local rainbows, bobbers, floaters, pulsers, spinners, shakers, glowPulsers, shines = {{}}, {{}}, {{}}, {{}}, {{}}, {{}}, {{}}, {{}}
local roots = {{ gui }}
if modalGui then table.insert(roots, modalGui) end

for _, rGui in ipairs(roots) do
	for _, desc in ipairs(rGui:GetDescendants()) do
		if desc:IsA("GuiObject") then
			local anim = string.lower(readTag(desc, "Anim", "_MFAnim"))
			local pat = string.lower(readTag(desc, "Pattern", "_MFPattern"))
			local kind = string.lower(readTag(desc, "MFKind", "_MFKind"))
			local action = readTag(desc, "MFAction", "_MFAction")
			local tabGroup = readTag(desc, "MFTabGroup", "_MFTabGroup")
			local tabPage = readTag(desc, "MFTabPage", "_MFTabPage")
			local hotkey = readTag(desc, "MFHotkey", "_MFHotkey")
			local layManaged = (desc.Parent ~= nil) and (desc.Parent:FindFirstChildWhichIsA("UIGridStyleLayout") ~= nil)

			if desc:GetAttribute("HideOnTouch") == true or readTag(desc, "HideOnTouch", "_MFHideOnTouch") == "true" then
				table.insert(touchHiddenNodes, desc)
			end
			if tabPage ~= "" then
				local g = (tabGroup ~= "") and tabGroup or "default"
				tabPagesByGroup[g] = tabPagesByGroup[g] or {{}}
				table.insert(tabPagesByGroup[g], {{ page = tabPage, obj = desc }})
			end
			if pat == "rainbow" or anim == "rainbow" then
				local bg = desc:FindFirstChild("BgFill")
				local g = desc:FindFirstChildOfClass("UIGradient") or (bg and bg:FindFirstChildOfClass("UIGradient"))
				if g then table.insert(rainbows, g) end
			end
			if anim == "bob" then
				local bsc = layManaged and (desc:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", desc)) or nil
				table.insert(bobbers, {{ obj = desc, basePos = desc.Position, baseRot = desc.Rotation, phase = #bobbers * 0.75, layManaged = layManaged, scale = bsc }})
			elseif anim == "float" then
				table.insert(floaters, {{ obj = desc, basePos = desc.Position, baseRot = desc.Rotation, phase = #floaters * 0.85, layManaged = layManaged }})
			elseif anim == "spin" or anim == "rotate" then
				table.insert(spinners, {{ obj = desc, baseRot = desc.Rotation }})
			elseif anim == "shake" then
				table.insert(shakers, {{ obj = desc, baseRot = desc.Rotation, phase = #shakers * 0.7 }})
			elseif anim == "glow_pulse" then
				local st = desc:FindFirstChild("BorderStroke") or desc:FindFirstChildOfClass("UIStroke")
				if st and st:IsA("UIStroke") then
					table.insert(glowPulsers, {{ stroke = st, baseTr = st.Transparency, phase = #glowPulsers * 0.8 }})
				end
			end
			if anim == "pulse" then
				local sc = desc:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", desc)
				local inward = layManaged or (desc.Size.X.Scale >= 0.88)
				table.insert(pulsers, {{ obj = desc, scale = sc, phase = #pulsers * 0.65, inward = inward }})
			end
			local sh = desc:FindFirstChild("ShineSweep", true)
			if sh and sh:IsA("GuiObject") and (sh.Parent == desc or (sh.Parent and sh.Parent.Parent == desc)) then
				table.insert(shines, {{ frame = sh, phase = #shines * 0.85 }})
			else
				sh = nil
			end
			if desc:IsA("GuiButton") then
				local sc = desc:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", desc)
				local hovered = false
				local hSc = (anim == "hover") and 1.09 or 1.06
				table.insert(conns, desc.MouseEnter:Connect(function()
					if desc:GetAttribute("Disabled") == true then return end
					hovered = true
					desc:SetAttribute("_Hovered", true)
					tweenScale(sc, hSc, 0.14, Enum.EasingStyle.Back)
					if sh then
						sh.Position = UDim2.fromScale(-0.5, 0.5)
						TweenService:Create(sh, TweenInfo.new(0.45, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Position = UDim2.fromScale(1.5, 0.5) }}):Play()
					end
				end))
				table.insert(conns, desc.MouseLeave:Connect(function()
					hovered = false
					desc:SetAttribute("_Hovered", false)
					tweenScale(sc, 1.0, 0.16, Enum.EasingStyle.Quad)
				end))
				table.insert(conns, desc.MouseButton1Down:Connect(function()
					if desc:GetAttribute("Disabled") == true then return end
					tweenScale(sc, 0.92, 0.08, Enum.EasingStyle.Quad)
				end))
				table.insert(conns, desc.MouseButton1Up:Connect(function()
					if desc:GetAttribute("Disabled") == true then return end
					tweenScale(sc, hovered and (hSc - 0.02) or 1.0, 0.16, Enum.EasingStyle.Back)
				end))
				local actLow = string.lower(action)
				if string.sub(actLow, 1, 4) == "tab:" then
					local rest = string.sub(action, 5)
					local grp, pg = string.match(rest, "^([^:]+):(.+)$")
					local g = grp or (tabGroup ~= "" and tabGroup or "default")
					local p = pg or rest
					tabBtnsByGroup[g] = tabBtnsByGroup[g] or {{}}
					table.insert(tabBtnsByGroup[g], {{ page = p, btn = desc }})
				end
				if kind == "toggle" then
					local initChk = desc:GetAttribute("Checked")
					if initChk == nil then
						initChk = (string.lower(readTag(desc, "Checked", "_MFChecked")) == "true")
						desc:SetAttribute("Checked", initChk)
					end
					local onCol = parseHexColor(desc:GetAttribute("CheckedColor") or readTag(desc, "CheckedColor", "_MFCheckedColor"), Color3.fromRGB(34, 197, 94))
					local offCol = parseHexColor(desc:GetAttribute("UncheckedColor") or readTag(desc, "UncheckedColor", "_MFUncheckedColor"), Color3.fromRGB(51, 65, 85))
					table.insert(conns, desc.Activated:Connect(function()
						local chk = not (desc:GetAttribute("Checked") == true)
						desc:SetAttribute("Checked", chk)
						local trk = desc:FindFirstChild("Track") or desc
						local kn = trk:FindFirstChild("Knob")
						if kn and kn:IsA("GuiObject") then
							TweenService:Create(kn, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Position = UDim2.fromScale(chk and 0.73 or 0.27, 0.5) }}):Play()
						end
						if trk:IsA("GuiObject") then
							TweenService:Create(trk, TweenInfo.new(0.16), {{ BackgroundColor3 = chk and onCol or offCol }}):Play()
						end
						events.ActionTriggered:Fire(desc.Name, chk)
					end))
				elseif actLow == "close" or desc:FindFirstChild("CloseIcon") ~= nil then
					table.insert(conns, desc.Activated:Connect(function() setActiveModal(""); events.ActionTriggered:Fire(desc.Name) end))
				elseif string.sub(actLow, 1, 5) == "open:" then
					local tgt = string.sub(action, 6)
					local fn = function() setActiveModal(tgt); events.ActionTriggered:Fire(desc.Name, action) end
					table.insert(conns, desc.Activated:Connect(fn))
					if hotkey ~= "" then
						local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
						if okK and kc then table.insert(hotkeyBindings, {{ key = kc, fn = fn }}) end
					end
				elseif string.sub(actLow, 1, 7) == "toggle:" then
					local tgt = string.sub(action, 8)
					local fn = function()
						if activeModal and string.lower(activeModal) == string.lower(tgt) then setActiveModal("") else setActiveModal(tgt) end
						events.ActionTriggered:Fire(desc.Name, action)
					end
					table.insert(conns, desc.Activated:Connect(fn))
					if hotkey ~= "" then
						local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
						if okK and kc then table.insert(hotkeyBindings, {{ key = kc, fn = fn }}) end
					end
				elseif string.sub(actLow, 1, 4) == "tab:" then
					local rest = string.sub(action, 5)
					local grp, pg = string.match(rest, "^([^:]+):(.+)$")
					local g = grp or (tabGroup ~= "" and tabGroup or "default")
					local p = pg or rest
					table.insert(conns, desc.Activated:Connect(function() switchTab(g, p); events.ActionTriggered:Fire(desc.Name, action) end))
				else
					local fn = function() events.ActionTriggered:Fire(desc.Name, action) end
					table.insert(conns, desc.Activated:Connect(fn))
					if hotkey ~= "" then
						local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
						if okK and kc then table.insert(hotkeyBindings, {{ key = kc, fn = fn }}) end
					end
				end
			elseif kind == "slider" then
				local trk = desc:FindFirstChild("Track") or desc
				local fl = trk:FindFirstChild("Fill")
				local kn = trk:FindFirstChild("Knob")
				local dragging = false
				local function applyVal(r)
					r = math.clamp(r, 0, 1)
					if fl and fl:IsA("GuiObject") then
						fl.AnchorPoint = Vector2.new(0, 0.5)
						fl.Position = UDim2.fromScale(0, 0.5)
						fl.Size = UDim2.fromScale(r, 1)
					end
					if kn and kn:IsA("GuiObject") then kn.Position = UDim2.fromScale(r, 0.5) end
				end
				local function setFromX(absX)
					if not trk:IsA("GuiObject") or trk.AbsoluteSize.X <= 1 then return end
					local r = math.clamp((absX - trk.AbsolutePosition.X) / trk.AbsoluteSize.X, 0, 1)
					desc:SetAttribute("Value", r)
					applyVal(r)
					events.ActionTriggered:Fire(desc.Name, r)
				end
				if trk:IsA("GuiObject") then
					trk.Active = true
					table.insert(conns, trk.InputBegan:Connect(function(inp)
						if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
							dragging = true; setFromX(inp.Position.X)
						end
					end))
					table.insert(conns, UserInputService.InputChanged:Connect(function(inp)
						if dragging and (inp.UserInputType == Enum.UserInputType.MouseMovement or inp.UserInputType == Enum.UserInputType.Touch) then
							setFromX(inp.Position.X)
						end
					end))
					table.insert(conns, UserInputService.InputEnded:Connect(function(inp)
						if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
							dragging = false
						end
					end))
				end
				table.insert(conns, desc:GetAttributeChangedSignal("Value"):Connect(function()
					applyVal(tonumber(desc:GetAttribute("Value")) or 0)
				end))
			elseif kind == "radial" then
				applyRadialSweep(desc, tonumber(desc:GetAttribute("Value")) or tonumber(readTag(desc, "Value", "_MFValue")) or 0.75)
				table.insert(conns, desc:GetAttributeChangedSignal("Value"):Connect(function()
					applyRadialSweep(desc, tonumber(desc:GetAttribute("Value")) or 0)
				end))
			elseif kind == "bar" then
				table.insert(conns, desc:GetAttributeChangedSignal("Value"):Connect(function()
					local v = math.clamp(tonumber(desc:GetAttribute("Value")) or 0, 0, 1)
					local fl = desc:FindFirstChild("Fill")
					if fl and fl:IsA("GuiObject") then
						fl.AnchorPoint = Vector2.new(0, 0.5)
						TweenService:Create(fl, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{
							Size = UDim2.fromScale(v, 1),
							Position = UDim2.fromScale(0, 0.5),
						}}):Play()
					end
				end))
			end
			if kind == "cooldown_radial" then
				local cdLbl = desc:FindFirstChild("CooldownLabel")
				local cdConn = nil
				applyRadialSweep(desc, tonumber(desc:GetAttribute("Value")) or tonumber(readTag(desc, "Value", "_MFValue")) or 0)
				table.insert(conns, desc:GetAttributeChangedSignal("CooldownDuration"):Connect(function()
					local dur = tonumber(desc:GetAttribute("CooldownDuration")) or 0
					if cdConn then cdConn:Disconnect(); cdConn = nil end
					if dur <= 0.01 then
						desc:SetAttribute("Disabled", false)
						applyRadialSweep(desc, 0)
						if cdLbl and cdLbl:IsA("TextLabel") then cdLbl.Text = "" end
						return
					end
					desc:SetAttribute("Disabled", true)
					local tEnd = os.clock() + dur
					cdConn = RunService.Heartbeat:Connect(function()
						local rem = math.max(0, tEnd - os.clock())
						local frac = rem / dur
						desc:SetAttribute("Value", frac)
						applyRadialSweep(desc, frac)
						if cdLbl and cdLbl:IsA("TextLabel") then cdLbl.Text = rem > 0.05 and string.format("%.1fs", rem) or "" end
						if rem <= 0 then
							if cdConn then cdConn:Disconnect(); cdConn = nil end
							desc:SetAttribute("Disabled", false)
						end
					end)
				end))
			end
		end
	end
end

local isTouchOnly = UserInputService.TouchEnabled and not UserInputService.KeyboardEnabled
for _, node in ipairs(touchHiddenNodes) do
	if node.Parent then node.Visible = not isTouchOnly end
end

table.insert(conns, gui:GetAttributeChangedSignal("OpenModal"):Connect(function()
	local v = gui:GetAttribute("OpenModal")
	if tostring(v or "") ~= tostring(activeModal or "") then
		setActiveModal(v)
	end
end))

table.insert(conns, UserInputService.InputBegan:Connect(function(inp, gp)
	if activeModal and (inp.KeyCode == Enum.KeyCode.Escape or inp.KeyCode == Enum.KeyCode.ButtonB) then
		setActiveModal("")
		return
	end
	if gp then return end
	for _, hk in ipairs(hotkeyBindings) do
		if inp.KeyCode == hk.key then hk.fn() end
	end
end))

local t = 0
local nextShine = 2.0
table.insert(conns, RunService.RenderStepped:Connect(function(dt)
	if not gui.Parent then return end
	t += dt
	for _, g in ipairs(rainbows) do
		local u = (t * 0.42) % 1
		g.Offset = Vector2.new((u * 2) - 1, 0)
	end
	for _, b in ipairs(bobbers) do
		if b.obj.Parent then
			if b.layManaged then
				b.obj.Rotation = b.baseRot + math.sin(t * 2.4 + b.phase) * 2.2
				if b.scale and not b.obj:GetAttribute("_Hovered") then
					b.scale.Scale = 1.0 + math.sin(t * 2.8 + b.phase) * 0.025
				end
			else
				local dy = math.sin(t * 2.8 + b.phase) * 0.010
				b.obj.Position = UDim2.fromScale(b.basePos.X.Scale, b.basePos.Y.Scale + dy)
				b.obj.Rotation = b.baseRot + math.sin(t * 2.0 + b.phase) * 2.0
			end
		end
	end
	for _, f in ipairs(floaters) do
		if f.obj.Parent then
			if f.layManaged then
				f.obj.Rotation = f.baseRot + math.sin(t * 1.8 + f.phase) * 2.6
			else
				local dx = math.cos(t * 1.5 + f.phase) * 0.006
				local dy = math.sin(t * 2.2 + f.phase) * 0.009
				f.obj.Position = UDim2.fromScale(f.basePos.X.Scale + dx, f.basePos.Y.Scale + dy)
			end
		end
	end
	for _, p in ipairs(pulsers) do
		if p.obj.Parent and not p.obj:GetAttribute("_Hovered") then
			if p.inward then
				p.scale.Scale = 0.988 + math.sin(t * 2.6 + p.phase) * 0.012
			else
				p.scale.Scale = 1.0 + math.max(0, math.sin(t * 2.6 + p.phase)) * 0.040
			end
		end
	end
	for _, sp in ipairs(spinners) do
		if sp.obj.Parent then sp.obj.Rotation = (sp.baseRot + t * 90) % 360 end
	end
	for _, sh in ipairs(shakers) do
		if sh.obj.Parent then
			local cyc = (t + sh.phase) % 2.8
			if cyc < 0.36 then
				sh.obj.Rotation = sh.baseRot + math.sin(cyc * 44) * 5.0 * (1 - cyc / 0.36)
			else
				sh.obj.Rotation = sh.baseRot
			end
		end
	end
	for _, gp in ipairs(glowPulsers) do
		if gp.stroke.Parent then
			gp.stroke.Transparency = math.clamp(gp.baseTr + (0.5 + 0.5 * math.sin(t * 3.0 + gp.phase)) * 0.45, 0, 0.92)
		end
	end
	if #shines > 0 and t >= nextShine then
		nextShine = t + 3.0
		for i, entry in ipairs(shines) do
			task.delay(i * 0.14, function()
				if entry.frame.Parent then
					entry.frame.Position = UDim2.fromScale(-0.5, 0.5)
					TweenService:Create(entry.frame, TweenInfo.new(0.55, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Position = UDim2.fromScale(1.5, 0.5) }}):Play()
				end
			end)
		end
	end
end))

gui.Destroying:Connect(function()
	for _, c in ipairs(conns) do if c.Connected then c:Disconnect() end end
	local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
	if blur then blur:Destroy() end
end)
"#,
        bd_name = luau_str(&format!("{}_Backdrop", gui_name)),
        mg_name = luau_str(&format!("{}_Modals", gui_name)),
    )
}
