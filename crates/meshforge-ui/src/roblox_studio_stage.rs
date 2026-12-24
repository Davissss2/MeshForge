// Direct Zero-Manual-Code Roblox Studio Importer & Local Content Stager
// Stages raw unmodified MeshForge `.rbxmx` bundles + content-hashed rasterized shapes,
// crisp 2D/3D icons, anti-aliased radial rings, base64/disk art, and `manifest.rbxmx`
// into Roblox Studio's active `content/meshforge_import/<slug>/` directory so Studio loads the
// entire UI natively via `game:GetObjects("rbxasset://meshforge_import/...")`
// with ZERO HTTP ports, ZERO manual Luau copying, ZERO stale texture cache, and 1:1 fidelity.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use super::img_decode::decode_base64;
use super::roblox_bundle::{build_roblox_ui_bundle_rbxmx_with_view_assets, UiBundleView};
use super::roblox_rbxmx::xml_esc;
use super::roblox_script::{safe_ident, RobloxUiExportOptions};
use super::shapes::{
    layer_needs_shape_raster, rasterize_cooldown_tile_png, rasterize_inline_icon_png,
    rasterize_layer_shape_png, rasterize_radial_ring_png,
};
use super::types::UiGridSpec;
use super::{
    export_roblox_rbxmx_with_options, render_cached_dsl_icon_png_ex, render_cached_preset_icon_png_ex,
};

#[derive(Debug, Clone, Serialize)]
pub struct StagedAssetEntry {
    pub key: String,
    pub studio_uri: String,
    pub disk_path: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudioStageReport {
    pub slug: String,
    pub revision: String,
    pub studio_content_dir: String,
    pub rbxmx_path: String,
    pub latest_rbxmx_path: String,
    pub manifest_path: String,
    pub studio_uri: String,
    pub rbxmx_bytes: usize,
    pub staged_assets_count: usize,
    pub staged_assets: Vec<StagedAssetEntry>,
    pub studio_import_luau: String,
}

fn fnv1a_hex8(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", (h ^ (h >> 32)) as u32)
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '_' || ch == '-' || ch == ' ') && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "meshforge_ui".to_string()
    } else {
        out
    }
}

/// Auto-detects the active Roblox Studio `content/` directory (cross-platform, zero hardcoded user paths).
/// Priority:
/// 1. Explicit `override_dir` argument
/// 2. `MESHFORGE_ROBLOX_CONTENT` environment variable
/// 3. Windows: newest `%LOCALAPPDATA%\Roblox\Versions\version-*\content` containing `RobloxStudioBeta.exe`
/// 4. macOS: `/Applications/RobloxStudio.app/Contents/Resources/content`
pub fn detect_roblox_studio_content_dir(override_dir: Option<&str>) -> Result<PathBuf, String> {
    if let Some(ov) = override_dir.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(ov);
        if p.exists() {
            return Ok(p);
        }
        return Err(format!("Explicit studio_content_dir does not exist: {}", p.display()));
    }
    if let Ok(env_dir) = std::env::var("MESHFORGE_ROBLOX_CONTENT") {
        let t = env_dir.trim();
        if !t.is_empty() {
            let p = PathBuf::from(t);
            if p.exists() {
                return Ok(p);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let versions_dir = Path::new(&local_app).join("Roblox").join("Versions");
            if let Ok(entries) = fs::read_dir(&versions_dir) {
                let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
                for ent in entries.flatten() {
                    let vdir = ent.path();
                    let studio_exe = vdir.join("RobloxStudioBeta.exe");
                    let content_dir = vdir.join("content");
                    if studio_exe.is_file() && content_dir.is_dir() {
                        let mtime = fs::metadata(&studio_exe)
                            .and_then(|m| m.modified())
                            .unwrap_or(UNIX_EPOCH);
                        candidates.push((mtime, content_dir));
                    }
                }
                candidates.sort_by(|a, b| b.0.cmp(&a.0));
                if let Some((_, best)) = candidates.into_iter().next() {
                    return Ok(best);
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let mac_content = PathBuf::from("/Applications/RobloxStudio.app/Contents/Resources/content");
        if mac_content.is_dir() {
            return Ok(mac_content);
        }
    }
    Err("Could not auto-detect Roblox Studio `content/` directory. Pass `studio_content_dir` or set `MESHFORGE_ROBLOX_CONTENT`.".to_string())
}

/// Auto-detects the local Roblox Studio Plugins directory (cross-platform, zero hardcoded user paths).
pub fn detect_roblox_studio_plugins_dir() -> Result<PathBuf, String> {
    if let Ok(env_dir) = std::env::var("MESHFORGE_ROBLOX_PLUGINS") {
        let t = env_dir.trim();
        if !t.is_empty() {
            return Ok(PathBuf::from(t));
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            return Ok(Path::new(&local_app).join("Roblox").join("Plugins"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return Ok(Path::new(&home).join("Documents").join("Roblox").join("Plugins"));
        }
    }
    Err("Could not auto-detect Roblox Studio Plugins directory. Set `MESHFORGE_ROBLOX_PLUGINS`.".to_string())
}

/// Installs or updates `MeshForgeStudioBridge.lua` (Zero-HTTP auto-watching `.rbxmx` importer)
/// directly into the local Roblox Studio Plugins directory.
pub fn install_roblox_studio_plugin() -> Result<PathBuf, String> {
    let dir = detect_roblox_studio_plugins_dir()?;
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed creating Plugins dir '{}': {}", dir.display(), e))?;
    let dst = dir.join("MeshForgeStudioBridge.lua");
    let src = meshforge_game_export::build_unified_roblox_plugin_luau();
    fs::write(&dst, src)
        .map_err(|e| format!("Failed writing Studio plugin '{}': {}", dst.display(), e))?;
    Ok(dst)
}

fn is_live_roblox_uri(s: &str) -> bool {
    s.starts_with("rbxassetid://") || s.starts_with("rbxthumb://") || s.starts_with("rbxasset://")
}

fn write_hashed_asset(
    assets_dir: &Path,
    slug: &str,
    stem: &str,
    ext: &str,
    bytes: &[u8],
    key: String,
    staged: &mut Vec<StagedAssetEntry>,
) -> Result<String, String> {
    fs::create_dir_all(assets_dir)
        .map_err(|e| format!("Failed creating '{}': {}", assets_dir.display(), e))?;
    let h = fnv1a_hex8(bytes);
    let fname = format!("{}_{}.{}", stem, h, ext);
    let dst = assets_dir.join(&fname);
    if !dst.is_file() {
        fs::write(&dst, bytes)
            .map_err(|e| format!("Failed staging asset '{}': {}", dst.display(), e))?;
    }
    let uri = format!("rbxasset://meshforge_import/{}/assets/{}", slug, fname);
    staged.push(StagedAssetEntry {
        key,
        studio_uri: uri.clone(),
        disk_path: dst.to_string_lossy().to_string(),
        bytes: bytes.len(),
    });
    Ok(uri)
}

/// Stages all local images, base64 PNGs, 3D icons, inline 2D icons, anti-aliased radial rings,
/// and rasterized non-native shapes (`skew`, `path`, `cut`, patterns, 2-stop boxes)
/// from `spec` into `<stage_dir>/assets/` with content-hashed filenames so Studio never serves stale cache.
fn stage_spec_assets(
    spec: &UiGridSpec,
    slug: &str,
    view_prefix: &str,
    assets_dir: &Path,
    rasterize_shapes: bool,
    asset_map: &mut HashMap<String, String>,
    staged: &mut Vec<StagedAssetEntry>,
) -> Result<(), String> {
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);

    for (idx, l) in resolved.layers.iter().enumerate() {
        if !l.visible || l.opacity <= 0.001 {
            continue;
        }
        let safe_id = safe_ident(&l.id, idx);
        let prefix = if view_prefix.is_empty() {
            safe_id.clone()
        } else {
            format!("{}_{}", view_prefix, safe_id)
        };

        // 0a. Crisp rasterized inline 2D vector icon (`__icon:<id>`) on button/badge/slot/cooldown_radial/skill_node
        if rasterize_shapes
            && matches!(l.kind.as_str(), "button" | "badge" | "slot" | "cooldown_radial" | "skill_node")
            && !l.icon.is_empty()
        {
            let ikey = format!("__icon:{}", l.id);
            if !asset_map.get(&ikey).map(|u| is_live_roblox_uri(u)).unwrap_or(false) {
                if let Some((_, _, png_bytes)) = rasterize_inline_icon_png(l) {
                    let uri = write_hashed_asset(
                        assets_dir, slug, &format!("ico_{}", prefix), "png", &png_bytes, ikey.clone(), staged,
                    )?;
                    asset_map.insert(ikey, uri);
                }
            }
        }

        // 0b. Crisp anti-aliased radial gauge ring (`__radial:<id>`)
        if rasterize_shapes && l.kind == "radial" {
            let rkey = format!("__radial:{}", l.id);
            if !asset_map.get(&rkey).map(|u| is_live_roblox_uri(u)).unwrap_or(false) {
                if let Some((_, _, png_bytes)) = rasterize_radial_ring_png(l, &resolved.theme) {
                    let uri = write_hashed_asset(
                        assets_dir, slug, &format!("radial_{}", prefix), "png", &png_bytes, rkey.clone(), staged,
                    )?;
                    asset_map.insert(rkey, uri);
                }
            }
        }

        // 0c. Crisp 2x supersampled cooldown_radial tile (`__cooldown:<id>`) with exact 12-o'clock clockwise sweep
        if rasterize_shapes && l.kind == "cooldown_radial" && l.image_path.is_none() && l.image_b64.is_none() {
            let ckey = format!("__cooldown:{}", l.id);
            if !asset_map.get(&ckey).map(|u| is_live_roblox_uri(u)).unwrap_or(false) {
                if let Some((_, _, png_bytes)) = rasterize_cooldown_tile_png(l, &resolved.theme) {
                    let uri = write_hashed_asset(
                        assets_dir, slug, &format!("cd_{}", prefix), "png", &png_bytes, ckey.clone(), staged,
                    )?;
                    asset_map.insert(ckey, uri);
                }
            }
        }

        // Respect existing cloud/live Roblox URIs for primary widget image/shape
        if l.asset_id.as_deref().map(is_live_roblox_uri).unwrap_or(false) {
            continue;
        }
        if asset_map.get(&l.id).map(|u| is_live_roblox_uri(u)).unwrap_or(false) {
            continue;
        }

        // 1. Local disk image (`img=...`)
        if let Some(ref img_p) = l.image_path {
            if is_live_roblox_uri(img_p) {
                continue;
            }
            if let Some(existing) = asset_map.get(img_p).cloned() {
                if is_live_roblox_uri(&existing) {
                    asset_map.entry(l.id.clone()).or_insert(existing);
                    continue;
                }
            }
            let src = Path::new(img_p);
            if src.is_file() {
                let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("png");
                let bytes = fs::read(src)
                    .map_err(|e| format!("Failed reading image '{}': {}", src.display(), e))?;
                let uri = write_hashed_asset(
                    assets_dir, slug, &format!("img_{}", prefix), ext, &bytes, l.id.clone(), staged,
                )?;
                asset_map.insert(l.id.clone(), uri.clone());
                asset_map.insert(img_p.clone(), uri);
                continue;
            }
        }

        // 2. Embedded base64 PNG (`image_b64`)
        if let Some(ref b64) = l.image_b64 {
            let clean = b64.split_once("base64,").map(|(_, r)| r).unwrap_or(b64.as_str());
            if let Some(bytes) = decode_base64(clean) {
                if !bytes.is_empty() {
                    let uri = write_hashed_asset(
                        assets_dir, slug, &format!("b64_{}", prefix), "png", &bytes, l.id.clone(), staged,
                    )?;
                    asset_map.insert(l.id.clone(), uri);
                    continue;
                }
            }
        }

        // 3. 3D MeshForge Icon (`icon3d` with `preset` or inline `dsl`)
        if l.kind == "icon3d" && (l.preset.is_some() || l.dsl.is_some()) {
            let res = l.w.max(l.h).clamp(128, 384) as u32;
            let png = if let Some(ref d) = l.dsl {
                render_cached_dsl_icon_png_ex(d, res, l.yaw, l.pitch)
            } else if let Some(ref p) = l.preset {
                render_cached_preset_icon_png_ex(p, res, l.yaw, l.pitch)
            } else {
                continue;
            };
            let uri = write_hashed_asset(
                assets_dir, slug, &format!("icon3d_{}", prefix), "png", png.as_slice(), l.id.clone(), staged,
            )?;
            asset_map.insert(l.id.clone(), uri);
            continue;
        }

        // 4. Non-native Roblox shapes (`path="M..."`, `skew`, `cut`, `icon2d`, patterns, 9-slice rasters)
        if layer_needs_shape_raster(l, rasterize_shapes) {
            if let Some((_, _, png_bytes)) = rasterize_layer_shape_png(l, &resolved.theme) {
                let uri = write_hashed_asset(
                    assets_dir, slug, &format!("shape_{}", prefix), "png", &png_bytes, l.id.clone(), staged,
                )?;
                asset_map.insert(l.id.clone(), uri);
            }
        }
    }
    Ok(())
}

fn write_import_manifest(
    root_import_dir: &Path,
    slug: &str,
    revision: &str,
    studio_uri: &str,
) -> Result<PathBuf, String> {
    let manifest_path = root_import_dir.join("manifest.rbxmx");
    let xml = format!(
        "<roblox version=\"4\">\n\
         \x20 <Item class=\"Folder\"><Properties><string name=\"Name\">MeshForgeImportManifest</string></Properties>\n\
         \x20   <Item class=\"StringValue\"><Properties><string name=\"Name\">Revision</string><string name=\"Value\">{rev}</string></Properties></Item>\n\
         \x20   <Item class=\"StringValue\"><Properties><string name=\"Name\">StudioUri</string><string name=\"Value\">{uri}</string></Properties></Item>\n\
         \x20   <Item class=\"StringValue\"><Properties><string name=\"Name\">Slug</string><string name=\"Value\">{slug}</string></Properties></Item>\n\
         \x20 </Item>\n\
         </roblox>\n",
        rev = xml_esc(revision),
        uri = xml_esc(studio_uri),
        slug = xml_esc(slug),
    );
    fs::write(&manifest_path, xml)
        .map_err(|e| format!("Failed writing '{}': {}", manifest_path.display(), e))?;
    Ok(manifest_path)
}

fn make_revision(rbxmx: &str) -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{}_{}", ms, fnv1a_hex8(rbxmx.as_bytes()))
}

fn build_studio_import_loader_luau(studio_uri: &str) -> String {
    format!(
        "local StarterGui = game:GetService(\"StarterGui\")\n\
         local ChangeHistoryService = game:GetService(\"ChangeHistoryService\")\n\
         local objs = game:GetObjects(\"{uri}\")\n\
         local imported = {{}}\n\
         for _, o in ipairs(objs) do\n\
         \tlocal ex = StarterGui:FindFirstChild(o.Name)\n\
         \tif ex then ex:Destroy() end\n\
         \to.Parent = StarterGui\n\
         \ttable.insert(imported, o.Name .. \"(\" .. #o:GetDescendants() .. \")\")\n\
         end\n\
         pcall(function() ChangeHistoryService:SetWaypoint(\"MeshForge Import UI\") end)\n\
         return \"MESHFORGE_IMPORTED: \" .. table.concat(imported, \" | \")",
        uri = studio_uri
    )
}

/// Stages a single-view MeshForge UI (`.rbxmx` + all content-hashed shapes/2D+3D icons/rings/art + `manifest.rbxmx`) into Roblox Studio.
pub fn stage_single_ui_for_studio(
    spec: &UiGridSpec,
    base_assets: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
    studio_content_override: Option<&str>,
) -> Result<StudioStageReport, String> {
    let content_dir = detect_roblox_studio_content_dir(studio_content_override)?;
    let raw_name = opts
        .patch_target
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| opts.shared_gui.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| if !spec.title.trim().is_empty() { spec.title.as_str() } else { "MeshForgeUI" });
    let slug = sanitize_slug(raw_name);
    let root_import_dir = content_dir.join("meshforge_import");
    let stage_dir = root_import_dir.join(&slug);
    let assets_dir = stage_dir.join("assets");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed creating '{}': {}", stage_dir.display(), e))?;

    let mut eff_opts = opts.clone();
    eff_opts.rasterize_shapes = true;
    let mut merged_assets = base_assets.clone();
    let mut staged = Vec::new();
    stage_spec_assets(spec, &slug, "", &assets_dir, eff_opts.rasterize_shapes, &mut merged_assets, &mut staged)?;

    let rbxmx = export_roblox_rbxmx_with_options(spec, &merged_assets, &eff_opts);
    let rhash = fnv1a_hex8(rbxmx.as_bytes());
    let rbxmx_fname = format!("{}_{}.rbxmx", slug, rhash);
    let rbxmx_path = stage_dir.join(&rbxmx_fname);
    let latest_path = root_import_dir.join("latest.rbxmx");
    fs::write(&rbxmx_path, &rbxmx)
        .map_err(|e| format!("Failed writing '{}': {}", rbxmx_path.display(), e))?;
    let _ = fs::write(&latest_path, &rbxmx);

    let studio_uri = format!("rbxasset://meshforge_import/{}/{}", slug, rbxmx_fname);
    let revision = make_revision(&rbxmx);
    let manifest_path = write_import_manifest(&root_import_dir, &slug, &revision, &studio_uri)?;
    let studio_import_luau = build_studio_import_loader_luau(&studio_uri);
    Ok(StudioStageReport {
        slug,
        revision,
        studio_content_dir: content_dir.to_string_lossy().to_string(),
        rbxmx_path: rbxmx_path.to_string_lossy().to_string(),
        latest_rbxmx_path: latest_path.to_string_lossy().to_string(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
        studio_uri,
        rbxmx_bytes: rbxmx.len(),
        staged_assets_count: staged.len(),
        staged_assets: staged,
        studio_import_luau,
    })
}

/// Stages a multi-view MeshForge UI bundle (HUD + Modals + Backdrop + UIAnimator + per-view content-hashed assets + `manifest.rbxmx`) into Roblox Studio.
pub fn stage_bundle_ui_for_studio(
    shared_gui_name: &str,
    views: &[UiBundleView],
    base_assets: &HashMap<String, String>,
    opts: &RobloxUiExportOptions,
    studio_content_override: Option<&str>,
) -> Result<StudioStageReport, String> {
    let content_dir = detect_roblox_studio_content_dir(studio_content_override)?;
    let slug = sanitize_slug(shared_gui_name);
    let root_import_dir = content_dir.join("meshforge_import");
    let stage_dir = root_import_dir.join(&slug);
    let assets_dir = stage_dir.join("assets");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed creating '{}': {}", stage_dir.display(), e))?;

    let mut eff_opts = opts.clone();
    eff_opts.rasterize_shapes = true;
    let mut staged = Vec::new();
    let mut per_view_assets: Vec<HashMap<String, String>> = Vec::with_capacity(views.len());
    for (vi, bv) in views.iter().enumerate() {
        let vp = format!("v{}_{}", vi, sanitize_slug(&bv.name));
        let mut v_map = base_assets.clone();
        stage_spec_assets(&bv.spec, &slug, &vp, &assets_dir, eff_opts.rasterize_shapes, &mut v_map, &mut staged)?;
        per_view_assets.push(v_map);
    }

    let rbxmx = build_roblox_ui_bundle_rbxmx_with_view_assets(shared_gui_name, views, &per_view_assets, &eff_opts);
    let rhash = fnv1a_hex8(rbxmx.as_bytes());
    let rbxmx_fname = format!("{}_{}.rbxmx", slug, rhash);
    let rbxmx_path = stage_dir.join(&rbxmx_fname);
    let latest_path = root_import_dir.join("latest.rbxmx");
    fs::write(&rbxmx_path, &rbxmx)
        .map_err(|e| format!("Failed writing '{}': {}", rbxmx_path.display(), e))?;
    let _ = fs::write(&latest_path, &rbxmx);

    let studio_uri = format!("rbxasset://meshforge_import/{}/{}", slug, rbxmx_fname);
    let revision = make_revision(&rbxmx);
    let manifest_path = write_import_manifest(&root_import_dir, &slug, &revision, &studio_uri)?;
    let studio_import_luau = build_studio_import_loader_luau(&studio_uri);
    Ok(StudioStageReport {
        slug,
        revision,
        studio_content_dir: content_dir.to_string_lossy().to_string(),
        rbxmx_path: rbxmx_path.to_string_lossy().to_string(),
        latest_rbxmx_path: latest_path.to_string_lossy().to_string(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
        studio_uri,
        rbxmx_bytes: rbxmx.len(),
        staged_assets_count: staged.len(),
        staged_assets: staged,
        studio_import_luau,
    })
}
