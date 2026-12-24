// Polaris `polaris_tree` -> Editable `.uidsl` + `tokens.uidsl` Importer
// + Shared Luau `theme_module` Palette Deduplicator for `roblox_ui_export` (legacy game integration)

use serde_json::Value;
use std::collections::HashMap;

use meshforge_engine::textures::hex_to_rgb_f32;
use super::types::UiGridSpec;
use super::ui_import::{import_roblox_ui, spec_to_uidsl, UiImportResult};

#[derive(Clone, Debug)]
pub struct UiImportTreeResult {
    pub import: UiImportResult,
    pub tokens_dsl: String,
    pub dsl_with_tokens: String,
    pub tokens: Vec<(String, String)>,
    pub patch_examples: Vec<String>,
}

fn canonical_hex6(raw: &str) -> Option<String> {
    let t = raw.trim();
    if !t.starts_with('#') {
        return None;
    }
    let hex = &t[1..];
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("#{}", hex.to_ascii_lowercase()));
    }
    if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let b: Vec<char> = hex.chars().collect();
        return Some(format!(
            "#{}{}{}{}{}{}",
            b[0], b[0], b[1], b[1], b[2], b[2]
        ).to_ascii_lowercase());
    }
    None
}

fn unwrap_polaris_tree_json(source: &str) -> Result<String, String> {
    let trimmed = source.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("ui_import_tree source is empty".into());
    }
    let val: Value = serde_json::from_str(trimmed)
        .map_err(|e| format!("Invalid polaris_tree JSON: {}", e))?;
    // Unwrap common Polaris MCP response envelopes (`result`, `data`, `tree`, `instances`, `nodes`)
    let inner = val
        .get("result")
        .or_else(|| val.get("data"))
        .unwrap_or(&val);
    let unwrapped = inner
        .get("tree")
        .or_else(|| inner.get("root"))
        .or_else(|| inner.get("gui"))
        .or_else(|| inner.get("instances"))
        .or_else(|| inner.get("nodes"))
        .unwrap_or(inner);
    serde_json::to_string(unwrapped).map_err(|e| format!("Serialize error: {}", e))
}

/// Import a `polaris_tree` ScreenGui JSON dump into an editable `.uidsl` + `tokens.uidsl`
/// with semantic `$token` variables and ready-to-use `patch <id>` workflow for `patch_mode=true`.
pub fn import_polaris_ui_tree(
    source: &str,
    target_gui: Option<&str>,
    canvas_w: u32,
    canvas_h: u32,
) -> Result<UiImportTreeResult, String> {
    let normalized_json = unwrap_polaris_tree_json(source)?;
    let import = import_roblox_ui(&normalized_json, Some("json"), target_gui, canvas_w, canvas_h)?;

    // Count color frequencies by semantic bucket so token names are clean and deterministic
    let mut bg_counts: HashMap<String, usize> = HashMap::new();
    let mut fg_counts: HashMap<String, usize> = HashMap::new();
    let mut border_counts: HashMap<String, usize> = HashMap::new();
    let mut accent_counts: HashMap<String, usize> = HashMap::new();

    for l in &import.spec.layers {
        let is_btn = matches!(l.kind.as_str(), "button" | "btn" | "pill" | "badge" | "bar");
        for raw in [&l.bg_top, &l.bg_bot] {
            if let Some(hx) = canonical_hex6(raw) {
                if is_btn {
                    *accent_counts.entry(hx).or_insert(0) += 1;
                } else {
                    *bg_counts.entry(hx).or_insert(0) += 1;
                }
            }
        }
        if let Some(hx) = canonical_hex6(&l.fg) {
            if !l.text.is_empty() {
                *fg_counts.entry(hx).or_insert(0) += 1;
            }
        }
        if let Some(hx) = canonical_hex6(&l.border) {
            *border_counts.entry(hx).or_insert(0) += 1;
        }
        if let Some(hx) = canonical_hex6(&l.accent) {
            *accent_counts.entry(hx).or_insert(0) += 1;
        }
    }

    let mut hex_to_tok: HashMap<String, String> = HashMap::new();
    let mut tokens: Vec<(String, String)> = Vec::new();
    let assign_bucket = |counts: HashMap<String, usize>,
                         names: &[&str],
                         prefix: &str,
                         hex_to_tok: &mut HashMap<String, String>,
                         tokens: &mut Vec<(String, String)>| {
        let mut sorted: Vec<(String, usize)> = counts.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut idx = 0usize;
        for (hx, _) in sorted {
            if hex_to_tok.contains_key(&hx) {
                continue;
            }
            let tname = if idx < names.len() {
                names[idx].to_string()
            } else {
                format!("{}_{}", prefix, idx + 1)
            };
            idx += 1;
            hex_to_tok.insert(hx.clone(), tname.clone());
            tokens.push((tname, hx));
        }
    };

    assign_bucket(bg_counts, &["bg_primary", "bg_surface", "bg_panel", "bg_elevated"], "bg", &mut hex_to_tok, &mut tokens);
    assign_bucket(accent_counts, &["accent", "accent_alt", "accent_3"], "accent", &mut hex_to_tok, &mut tokens);
    assign_bucket(fg_counts, &["text_primary", "text_secondary", "text_muted"], "text", &mut hex_to_tok, &mut tokens);
    assign_bucket(border_counts, &["border", "border_alt"], "border", &mut hex_to_tok, &mut tokens);

    let mut tokens_dsl = format!(
        "# Extracted UI Design Tokens for '{}' (editable via token? / --var)\n",
        import.screen_gui_name.replace('"', "")
    );
    for (name, hex) in &tokens {
        tokens_dsl.push_str(&format!("token? ${} {}\n", name, hex));
    }

    let raw_dsl = spec_to_uidsl(&import.spec);
    let mut tokenized_body = raw_dsl.clone();
    // Replace exact hex literals with `$token` references (longest/most-specific hexes first; all are 7 chars)
    for (name, hex) in &tokens {
        tokenized_body = tokenized_body.replace(hex.as_str(), &format!("${}", name));
        tokenized_body = tokenized_body.replace(&hex.to_ascii_uppercase(), &format!("${}", name));
    }
    let dsl_with_tokens = format!("include? \"tokens.uidsl\"\n{}", tokenized_body);

    let mut patch_examples: Vec<String> = Vec::new();
    for l in &import.spec.layers {
        if patch_examples.len() >= 5 {
            break;
        }
        if l.id.is_empty() || l.opacity <= 0.05 {
            continue;
        }
        let bg_ref = canonical_hex6(&l.bg_top)
            .and_then(|h| hex_to_tok.get(&h).map(|t| format!("${}", t)))
            .unwrap_or_else(|| if l.bg_top.is_empty() { "$bg_surface".into() } else { l.bg_top.clone() });
        patch_examples.push(format!("patch {} bg={} radius={}", l.id, bg_ref, l.radius_px.max(8)));
    }

    Ok(UiImportTreeResult {
        import,
        tokens_dsl,
        dsl_with_tokens,
        tokens,
        patch_examples,
    })
}

fn rgb_tuple_from_hex(hex: &str) -> (u8, u8, u8) {
    let [r, g, b] = hex_to_rgb_f32(hex);
    (
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn parse_rgb_at(s: &str) -> Option<(usize, (u8, u8, u8))> {
    let prefix = "Color3.fromRGB(";
    if !s.starts_with(prefix) {
        return None;
    }
    let rest = &s[prefix.len()..];
    let close = rest.find(')')?;
    let inside = &rest[..close];
    let nums: Vec<u8> = inside
        .split(',')
        .filter_map(|p| p.trim().parse::<u8>().ok())
        .collect();
    if nums.len() != 3 {
        return None;
    }
    Some((prefix.len() + close + 1, (nums[0], nums[1], nums[2])))
}

/// Deduplicate all `Color3.fromRGB(r, g, b)` calls in `body` into references to a shared
/// Luau `theme_module` (e.g. `"UIStyle"` or `"ReplicatedStorage.Shared.UIStyle"`) with safe fallbacks.
/// Returns the Luau header block defining the palette variables (`local C_<Key> = _tc(...)`).
pub(super) fn apply_theme_module_palette(
    body: &mut String,
    spec: &UiGridSpec,
    theme_module: &str,
) -> String {
    let mod_name = theme_module.trim();
    if mod_name.is_empty() {
        return String::new();
    }

    // Semantic names derived from `spec.theme` so existing game `UIStyle` tables match naturally
    let mut known: HashMap<(u8, u8, u8), &'static str> = HashMap::new();
    known.insert((255, 255, 255), "White");
    known.insert((0, 0, 0), "Black");
    known.insert(rgb_tuple_from_hex(&spec.theme.outer_bg), "Background");
    known.entry(rgb_tuple_from_hex(&spec.theme.outer_border)).or_insert("OuterBorder");
    known.entry(rgb_tuple_from_hex(&spec.theme.card_bg_top)).or_insert("Surface");
    known.entry(rgb_tuple_from_hex(&spec.theme.card_bg_bot)).or_insert("SurfaceBottom");
    known.entry(rgb_tuple_from_hex(&spec.theme.badge_fg)).or_insert("Text");
    known.entry(rgb_tuple_from_hex(spec.theme.harmonic_stroke_hex())).or_insert("Border");
    known.entry(rgb_tuple_from_hex(spec.theme.cartoon_shadow_hex())).or_insert("Shadow");

    let mut ordered: Vec<(String, (u8, u8, u8))> = Vec::new();
    let mut rgb_to_var: HashMap<(u8, u8, u8), String> = HashMap::new();
    let mut extra_idx = 0usize;

    let mut rewritten = String::with_capacity(body.len());
    let src = body.as_str();
    let mut i = 0usize;
    while i < src.len() {
        if let Some(rel) = src[i..].find("Color3.fromRGB(") {
            rewritten.push_str(&src[i..i + rel]);
            i += rel;
            if let Some((span, rgb)) = parse_rgb_at(&src[i..]) {
                let var_name = if let Some(existing) = rgb_to_var.get(&rgb) {
                    existing.clone()
                } else {
                    let key = if let Some(&sem) = known.get(&rgb) {
                        sem.to_string()
                    } else {
                        extra_idx += 1;
                        format!("Color{}", extra_idx)
                    };
                    let v = format!("C_{}", key);
                    rgb_to_var.insert(rgb, v.clone());
                    ordered.push((key, rgb));
                    v
                };
                rewritten.push_str(&var_name);
                i += span;
            } else {
                rewritten.push_str("Color3.fromRGB(");
                i += "Color3.fromRGB(".len();
            }
        } else {
            rewritten.push_str(&src[i..]);
            break;
        }
    }
    *body = rewritten;

    if ordered.is_empty() {
        return String::new();
    }

    let safe_mod = mod_name.replace(['\\', '"', '\n', '\r'], "");
    let mut header = format!(
        r#"-- Shared Theme Palette (references `{mod_name}` ModuleScript with safe fallback)
local _ThemeRS = game:GetService("ReplicatedStorage")
local function _loadThemeModule(modPath: string): any
	local ok, mod: any = pcall(function()
		local cur: Instance? = nil
		if string.find(modPath, ".", 1, true) or string.find(modPath, "/", 1, true) then
			local segs = string.split(string.gsub(modPath, "/", "."), ".")
			local startIdx = 1
			if segs[1] == "ReplicatedStorage" then cur = _ThemeRS; startIdx = 2
			elseif segs[1] == "script" then cur = script; startIdx = 2
			else cur = _ThemeRS end
			for idx = startIdx, #segs do
				if not cur then break end
				local node: Instance = cur
				if segs[idx] == "Parent" then cur = node.Parent
				else cur = node:FindFirstChild(segs[idx]) end
			end
		else
			local sp = script.Parent
			cur = (if sp then sp:FindFirstChild(modPath) else nil)
				or _ThemeRS:FindFirstChild(modPath, true)
		end
		if cur and cur:IsA("ModuleScript") then
			return (require :: any)(cur)
		end
		return nil
	end)
	return if ok and type(mod) == "table" then mod else {{}}
end
local THEME_MOD: any = _loadThemeModule("{mod_name}")
local _THEME_PALETTE: any = THEME_MOD.Colors or THEME_MOD.Palette or THEME_MOD
local function _tc(key: string, fallback: Color3): Color3
	local v = if type(_THEME_PALETTE) == "table" then _THEME_PALETTE[key] else nil
	return if typeof(v) == "Color3" then v else fallback
end
"#,
        mod_name = safe_mod,
    );
    for (key, (r, g, b)) in &ordered {
        header.push_str(&format!(
            "local C_{k} = _tc(\"{k}\", Color3.fromRGB({r}, {g}, {b}))\n",
            k = key, r = r, g = g, b = b
        ));
    }
    header
}
