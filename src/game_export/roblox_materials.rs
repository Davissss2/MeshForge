//! Universal Layer-1 Roblox `MaterialService` -> `MaterialVariant` PBR Generator.
//! Enables true 1024px PBR (ColorMap, NormalMap, RoughnessMap, MetalnessMap) on native Roblox
//! `Part`, `WedgePart`, `UnionOperation`, and architectural `MeshPart`s with exact `StudsPerTile`
//! world-scale tiling and smart `Organic` vs `Regular` pattern selection (zero UV stretching).

#![allow(dead_code)]

use crate::scene::MaterialDef;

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
