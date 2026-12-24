//! Universal Layer-1 Roblox `MaterialService` -> `MaterialVariant` PBR Generator.
//! Enables true 1024px PBR (ColorMap, NormalMap, RoughnessMap, MetalnessMap) on native Roblox
//! `Part`, `WedgePart`, `UnionOperation`, and architectural `MeshPart`s with exact `StudsPerTile`
//! world-scale tiling and smart `Organic` vs `Regular` pattern selection (zero UV stretching).

#![allow(dead_code)]

use meshforge_engine::scene::MaterialDef;

#[derive(Clone, Debug)]
pub struct RobloxMaterialVariantSpec {
    pub variant_name: String,
    pub material_key: String,
    pub base_material: String,
    pub organic_pattern: bool,
    pub studs_per_tile: f32,
    pub color_map: String,
    pub normal_map: String,
    pub roughness_map: String,
    pub metalness_map: String,
}

fn luau_q(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Infer the best native Roblox `Enum.Material` base for physical sound, density, and fallback rendering.
pub fn infer_roblox_base_material(mat: &MaterialDef) -> &'static str {
    let is_neon = mat.emissive_intensity >= 0.45 && mat.emissive != "#000000";
    if is_neon {
        return "Neon";
    }
    if mat.transmission >= 0.25 || (1.0 - mat.opacity) >= 0.25 {
        return "Glass";
    }
    let hay = format!(
        "{} {}",
        mat.id.to_lowercase(),
        mat.texture
            .as_ref()
            .map(|t| format!("{} {}", t.kind.to_lowercase(), t.data.to_lowercase()))
            .unwrap_or_default()
    );
    if hay.contains("brick") {
        "Brick"
    } else if hay.contains("cobble") || hay.contains("paver") {
        "Cobblestone"
    } else if hay.contains("plank") || hay.contains("floor_wood") || hay.contains("tatami") {
        "WoodPlanks"
    } else if hay.contains("wood") || hay.contains("bark") || hay.contains("timber") || hay.contains("bamboo") {
        "Wood"
    } else if hay.contains("marble") || hay.contains("porcelain") || hay.contains("ceramic") {
        "Marble"
    } else if hay.contains("granite") {
        "Granite"
    } else if hay.contains("concrete") || hay.contains("plaster") || hay.contains("stucco") || hay.contains("cement") {
        "Concrete"
    } else if hay.contains("stone") || hay.contains("rock") || hay.contains("cliff") || hay.contains("slate") || hay.contains("roof") || hay.contains("tile") {
        "Slate"
    } else if hay.contains("grass") || hay.contains("moss") || hay.contains("foliage") || hay.contains("leaf") {
        "Grass"
    } else if hay.contains("sand") || hay.contains("dirt") || hay.contains("mud") || hay.contains("soil") {
        "Sand"
    } else if hay.contains("snow") {
        "Snow"
    } else if hay.contains("ice") || hay.contains("crystal") {
        "Ice"
    } else if hay.contains("fabric") || hay.contains("cloth") || hay.contains("leather") || hay.contains("velvet") || hay.contains("linen") {
        "Fabric"
    } else if mat.metallic >= 0.50 || hay.contains("metal") || hay.contains("steel") || hay.contains("iron") || hay.contains("gold") || hay.contains("brass") || hay.contains("armor") || hay.contains("rust") {
        "Metal"
    } else if mat.roughness >= 0.82 {
        "Concrete"
    } else {
        "SmoothPlastic"
    }
}

/// Decide whether Roblox `MaterialVariant.MaterialPattern` should be `Organic` (stochastic GPU anti-tiling)
/// or `Regular` (preserves straight lines for bricks, planks, tiles, panels, armor, circuits).
pub fn is_organic_material_pattern(mat: &MaterialDef) -> bool {
    let hay = format!(
        "{} {}",
        mat.id.to_lowercase(),
        mat.texture
            .as_ref()
            .map(|t| t.kind.to_lowercase())
            .unwrap_or_default()
    );
    let is_structured = hay.contains("brick")
        || hay.contains("cobble")
        || hay.contains("plank")
        || hay.contains("tile")
        || hay.contains("roof")
        || hay.contains("grid")
        || hay.contains("checker")
        || hay.contains("hex")
        || hay.contains("panel")
        || hay.contains("circuit")
        || hay.contains("tatami")
        || hay.contains("shoji")
        || hay.contains("stripe")
        || hay.contains("window")
        || hay.contains("trim")
        || hay.contains("wood");
    !is_structured
}

/// Compute physical Roblox `StudsPerTile` from material world-UV or UV-scale settings.
pub fn compute_studs_per_tile(mat: &MaterialDef, studs_scale: f32, default_studs: f32) -> f32 {
    if mat.uv_world_scale > 1e-4 {
        let s = studs_scale.max(0.1) / mat.uv_world_scale;
        return s.clamp(1.0, 64.0);
    }
    let avg_uv = (mat.uv_scale[0].abs() + mat.uv_scale[1].abs()) * 0.5;
    if (avg_uv - 1.0).abs() > 0.05 && avg_uv > 1e-3 {
        return (default_studs / avg_uv).clamp(1.0, 64.0);
    }
    default_studs.clamp(1.0, 64.0)
}

/// Build a self-contained `--!strict` Luau module/script that registers PBR `MaterialVariant`s
/// in `MaterialService` and exposes `ApplyToPart(part, matName)` (auto-setting `Color = White`
/// so Roblox never double-darkens `ColorMap` with Medium Stone Grey!).
pub fn build_roblox_material_variants_luau(
    specs: &[RobloxMaterialVariantSpec],
    polaris_module: bool,
) -> String {
    let mut rows = String::new();
    for s in specs {
        let pat = if s.organic_pattern { "Organic" } else { "Regular" };
        rows.push_str(&format!(
            "\t[{}] = {{ VariantName = {}, BaseMaterial = {}, Pattern = {}, StudsPerTile = {:.2}, ColorMap = {}, NormalMap = {}, RoughnessMap = {}, MetalnessMap = {} }},\n",
            luau_q(&s.material_key),
            luau_q(&s.variant_name),
            luau_q(&s.base_material),
            luau_q(pat),
            s.studs_per_tile.clamp(1.0, 64.0),
            luau_q(&s.color_map),
            luau_q(&s.normal_map),
            luau_q(&s.roughness_map),
            luau_q(&s.metalness_map),
        ));
    }
    let footer = if polaris_module {
        "return MaterialPack\n"
    } else {
        "MaterialPack.RegisterAll()\nprint(\"[MeshForge MaterialVariants] Registered \" .. tostring(MaterialPack.Count()) .. \" PBR MaterialVariant(s) in MaterialService\")\n"
    };
    format!(
        r#"--!strict
-- MeshForge AAA Roblox MaterialService MaterialVariant PBR Pack (Parts + Architectural MeshParts)
local MaterialService = game:GetService("MaterialService")

export type VariantSpec = {{
	VariantName: string,
	BaseMaterial: string,
	Pattern: string,
	StudsPerTile: number,
	ColorMap: string,
	NormalMap: string,
	RoughnessMap: string,
	MetalnessMap: string,
}}

local MaterialPack = {{}}
MaterialPack.Specs = {{
{rows}}} :: {{ [string]: VariantSpec }}

function MaterialPack.Count(): number
	local n = 0
	for _ in pairs(MaterialPack.Specs) do n += 1 end
	return n
end

function MaterialPack.RegisterOne(spec: VariantSpec): MaterialVariant
	local existing = MaterialService:FindFirstChild(spec.VariantName)
	local mv: MaterialVariant
	if existing and existing:IsA("MaterialVariant") then
		mv = existing
	else
		mv = Instance.new("MaterialVariant")
		mv.Name = spec.VariantName
		mv.Parent = MaterialService
	end
	local baseMat = (Enum.Material :: any)[spec.BaseMaterial] or Enum.Material.SmoothPlastic
	mv.BaseMaterial = baseMat
	mv.StudsPerTile = math.max(1, spec.StudsPerTile)
	pcall(function()
		mv.MaterialPattern = if spec.Pattern == "Organic" then Enum.MaterialPattern.Organic else Enum.MaterialPattern.Regular
	end)
	if spec.ColorMap ~= "" then mv.ColorMap = spec.ColorMap end
	if spec.NormalMap ~= "" then mv.NormalMap = spec.NormalMap end
	if spec.RoughnessMap ~= "" then mv.RoughnessMap = spec.RoughnessMap end
	if spec.MetalnessMap ~= "" then mv.MetalnessMap = spec.MetalnessMap end
	return mv
end

function MaterialPack.RegisterAll(): {{ [string]: MaterialVariant }}
	local out: {{ [string]: MaterialVariant }} = {{}}
	for k, spec in pairs(MaterialPack.Specs) do
		out[k] = MaterialPack.RegisterOne(spec)
	end
	return out
end

function MaterialPack.ApplyToPart(part: BasePart, matKey: string, tint: Color3?): boolean
	local spec = MaterialPack.Specs[matKey]
	if not spec then return false end
	local mv = MaterialPack.RegisterOne(spec)
	if part:IsA("MeshPart") then
		local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
		if oldSa then oldSa:Destroy() end
	end
	part.Material = mv.BaseMaterial
	part.MaterialVariant = mv.Name
	-- Neutral white prevents Roblox default Medium Stone Grey from darkening ColorMap by ~40%
	part.Color = tint or Color3.fromRGB(255, 255, 255)
	return true
end

{footer}"#,
        rows = rows,
        footer = footer,
    )
}

/// Anti-429 deduplicated PBR material entry for `MaterialLibrary.luau` (1 shared template `SurfaceAppearance`
/// or `MaterialVariant` per unique material, cloned via `:Clone()` onto every `MeshPart`).
#[derive(Clone, Debug)]
pub struct RobloxMaterialLibEntry {
    pub material_key: String,
    pub base_material: String,
    pub alpha_mode: String,        // "Overlay" | "Transparency"
    pub use_material_variant: bool,
    pub organic_pattern: bool,
    pub studs_per_tile: f32,
    pub color_rgb: [u8; 3],
    pub color_map: String,
    pub normal_map: String,
    pub roughness_map: String,
    pub metalness_map: String,
}

impl RobloxMaterialLibEntry {
    pub fn from_material_def(mat: &MaterialDef, studs_scale: f32, default_studs: f32) -> Self {
        let rgb = meshforge_engine::textures::hex_to_rgb_f32(&mat.color);
        let is_alpha = mat.opacity < 0.99 || mat.transmission >= 0.25 || mat.alpha_cut[0] > 0.01;
        Self {
            material_key: mat.id.clone(),
            base_material: infer_roblox_base_material(mat).to_string(),
            alpha_mode: if is_alpha { "Transparency".into() } else { "Overlay".into() },
            use_material_variant: false,
            organic_pattern: is_organic_material_pattern(mat),
            studs_per_tile: compute_studs_per_tile(mat, studs_scale, default_studs),
            color_rgb: [
                (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            ],
            color_map: String::new(),
            normal_map: String::new(),
            roughness_map: String::new(),
            metalness_map: String::new(),
        }
    }
}

/// Build an anti-429 `--!strict` `MaterialLibrary.luau` module that creates **1 template `SurfaceAppearance`**
/// (or `MaterialVariant` when `UseVariant = true`) per unique material and uses `:Clone()` on all `MeshPart`s.
pub fn build_roblox_material_library_luau(
    entries: &[RobloxMaterialLibEntry],
    polaris_module: bool,
) -> String {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut rows = String::new();
    for e in entries {
        if e.material_key.is_empty() || !seen.insert(e.material_key.clone()) {
            continue;
        }
        let pat = if e.organic_pattern { "Organic" } else { "Regular" };
        rows.push_str(&format!(
            "\t[{}] = {{ BaseMaterial = {}, AlphaMode = {}, UseVariant = {}, Pattern = {}, StudsPerTile = {:.2}, Color = Color3.fromRGB({}, {}, {}), ColorMap = {}, NormalMap = {}, RoughnessMap = {}, MetalnessMap = {} }},\n",
            luau_q(&e.material_key),
            luau_q(&e.base_material),
            luau_q(&e.alpha_mode),
            if e.use_material_variant { "true" } else { "false" },
            luau_q(pat),
            e.studs_per_tile.clamp(1.0, 64.0),
            e.color_rgb[0], e.color_rgb[1], e.color_rgb[2],
            luau_q(&e.color_map),
            luau_q(&e.normal_map),
            luau_q(&e.roughness_map),
            luau_q(&e.metalness_map),
        ));
    }
    let footer = if polaris_module {
        "return MaterialLibrary\n"
    } else {
        "MaterialLibrary.InitTemplates()\nprint(\"[MeshForge MaterialLibrary] Ready with \" .. tostring(MaterialLibrary.Count()) .. \" deduplicated PBR template(s)\")\nreturn MaterialLibrary\n"
    };
    format!(
        r#"--!strict
-- MeshForge Anti-429 Deduplicated PBR MaterialLibrary
-- Creates 1 template SurfaceAppearance (or MaterialVariant) per unique material and :Clone()s onto all MeshParts.
local MaterialService = game:GetService("MaterialService")
local ReplicatedStorage = game:GetService("ReplicatedStorage")

export type MaterialSpec = {{
	BaseMaterial: string,
	AlphaMode: string,
	UseVariant: boolean,
	Pattern: string,
	StudsPerTile: number,
	Color: Color3,
	ColorMap: string,
	NormalMap: string,
	RoughnessMap: string,
	MetalnessMap: string,
}}

local MaterialLibrary = {{}}
MaterialLibrary.Specs = {{
{rows}}} :: {{ [string]: MaterialSpec }}

local _templateFolder: Folder? = nil
local _saTemplates: {{ [string]: SurfaceAppearance }} = {{}}
local _mvRegistered: {{ [string]: MaterialVariant }} = {{}}

local function getTemplateFolder(): Folder
	if _templateFolder and _templateFolder.Parent then return _templateFolder end
	local existing = ReplicatedStorage:FindFirstChild("MeshForgeMaterialTemplates")
	if existing and existing:IsA("Folder") then
		_templateFolder = existing
		return existing
	end
	local f = Instance.new("Folder")
	f.Name = "MeshForgeMaterialTemplates"
	f.Parent = ReplicatedStorage
	_templateFolder = f
	return f
end

local function hasAnyMap(spec: MaterialSpec): boolean
	return spec.ColorMap ~= "" or spec.NormalMap ~= "" or spec.RoughnessMap ~= "" or spec.MetalnessMap ~= ""
end

function MaterialLibrary.Count(): number
	local n = 0
	for _ in pairs(MaterialLibrary.Specs) do n += 1 end
	return n
end

function MaterialLibrary.GetTemplate(matKey: string): SurfaceAppearance?
	local spec = MaterialLibrary.Specs[matKey]
	if not spec or spec.UseVariant or not hasAnyMap(spec) then return nil end
	local cached = _saTemplates[matKey]
	if cached and cached.Parent then return cached end
	local folder = getTemplateFolder()
	local existing = folder:FindFirstChild(matKey)
	local tpl: SurfaceAppearance
	if existing and existing:IsA("SurfaceAppearance") then
		tpl = existing
	else
		tpl = Instance.new("SurfaceAppearance")
		tpl.Name = matKey
		tpl.Parent = folder
	end
	if spec.ColorMap ~= "" then tpl.ColorMap = spec.ColorMap end
	if spec.NormalMap ~= "" then tpl.NormalMap = spec.NormalMap end
	if spec.RoughnessMap ~= "" then tpl.RoughnessMap = spec.RoughnessMap end
	if spec.MetalnessMap ~= "" then tpl.MetalnessMap = spec.MetalnessMap end
	tpl.AlphaMode = if spec.AlphaMode == "Transparency" then Enum.AlphaMode.Transparency else Enum.AlphaMode.Overlay
	_saTemplates[matKey] = tpl
	return tpl
end

function MaterialLibrary.GetMaterialVariant(matKey: string): MaterialVariant?
	local spec = MaterialLibrary.Specs[matKey]
	if not spec or not hasAnyMap(spec) then return nil end
	local cached = _mvRegistered[matKey]
	if cached and cached.Parent then return cached end
	local vname = "MF_" .. matKey
	local existing = MaterialService:FindFirstChild(vname)
	local mv: MaterialVariant
	if existing and existing:IsA("MaterialVariant") then
		mv = existing
	else
		mv = Instance.new("MaterialVariant")
		mv.Name = vname
		mv.Parent = MaterialService
	end
	mv.BaseMaterial = (Enum.Material :: any)[spec.BaseMaterial] or Enum.Material.SmoothPlastic
	mv.StudsPerTile = math.max(1, spec.StudsPerTile)
	pcall(function()
		mv.MaterialPattern = if spec.Pattern == "Organic" then Enum.MaterialPattern.Organic else Enum.MaterialPattern.Regular
	end)
	if spec.ColorMap ~= "" then mv.ColorMap = spec.ColorMap end
	if spec.NormalMap ~= "" then mv.NormalMap = spec.NormalMap end
	if spec.RoughnessMap ~= "" then mv.RoughnessMap = spec.RoughnessMap end
	if spec.MetalnessMap ~= "" then mv.MetalnessMap = spec.MetalnessMap end
	_mvRegistered[matKey] = mv
	return mv
end

function MaterialLibrary.InitTemplates()
	for k, spec in pairs(MaterialLibrary.Specs) do
		if spec.UseVariant then
			MaterialLibrary.GetMaterialVariant(k)
		else
			MaterialLibrary.GetTemplate(k)
		end
	end
end

function MaterialLibrary.Apply(part: BasePart, matKey: string, tint: Color3?): boolean
	local spec = MaterialLibrary.Specs[matKey]
	if not spec then return false end
	local baseMat = (Enum.Material :: any)[spec.BaseMaterial] or Enum.Material.SmoothPlastic
	part.Material = baseMat
	if spec.UseVariant or not part:IsA("MeshPart") then
		local mv = MaterialLibrary.GetMaterialVariant(matKey)
		if mv then
			if part:IsA("MeshPart") then
				local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
				if oldSa then oldSa:Destroy() end
			end
			part.MaterialVariant = mv.Name
			part.Color = tint or Color3.fromRGB(255, 255, 255)
			return true
		end
	end
	if part:IsA("MeshPart") then
		local tpl = MaterialLibrary.GetTemplate(matKey)
		if tpl then
			local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
			if oldSa then oldSa:Destroy() end
			local sa = tpl:Clone()
			sa.Name = "SurfaceAppearance"
			sa.Parent = part
			part.Color = tint or Color3.fromRGB(255, 255, 255)
			return true
		end
	end
	part.Color = tint or spec.Color
	return true
end

function MaterialLibrary.ApplyToModel(model: Instance, partMatMap: {{ [string]: string }}?): number
	local applied = 0
	local function tryPart(inst: Instance)
		if not inst:IsA("BasePart") then return end
		local matKey: string? = nil
		if partMatMap and partMatMap[inst.Name] then
			matKey = partMatMap[inst.Name]
		else
			local attr = inst:GetAttribute("MFMaterial")
			if type(attr) == "string" and MaterialLibrary.Specs[attr] then
				matKey = attr
			elseif MaterialLibrary.Specs[inst.Name] then
				matKey = inst.Name
			else
				for k in pairs(MaterialLibrary.Specs) do
					if string.sub(inst.Name, -(#k + 1)) == ("_" .. k) then
						matKey = k
						break
					end
				end
			end
		end
		if matKey and MaterialLibrary.Apply(inst, matKey) then
			applied += 1
		end
	end
	tryPart(model)
	for _, d in ipairs(model:GetDescendants()) do
		tryPart(d)
	end
	return applied
end

{footer}"#,
        rows = rows,
        footer = footer,
    )
}
