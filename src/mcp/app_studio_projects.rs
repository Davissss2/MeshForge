// Universal Multi-Project Discovery, Live Session Synthesis & Preview Cache for MeshForge Studio.
// Works across ANY workspace or external project folder (not just `<repo>/projects/`) with zero hardcoded paths.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::mcp_ui::session_ui_pool;
use crate::scene::SceneEngine;
use crate::sfx::{
    audit_sfx_buffer, autofix_sfx_buffer, decode_wav, encode_wav, parse_sfx_dsl_with_base,
    render_sfx_spec, render_spectrogram_png, WavBitDepth,
};
use crate::ui_maker::{build_ui_from_dsl, compute_ui_dimensions, exec_ui_dsl, render_ui_grid_png};

use super::app_studio_bus::RecentFileEntry;
use super::app_studio_live::{
    get_live_3d_stats, get_live_sfx_snapshot, get_live_ui_snapshot, get_media_item_json,
    resolve_workspace_path, resolve_workspace_root,
};

#[derive(Clone)]
pub(crate) struct ProjectActivity {
    pub domain: String,
    pub tool: String,
    pub summary: String,
    pub last_file: String,
    pub ts_ms: u64,
    pub ok: bool,
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn norm_slash(p: &str) -> String {
    p.trim().replace('\\', "/")
}

pub(crate) fn canonical_key(p: &str) -> String {
    let s = norm_slash(p);
    if cfg!(windows) {
        s.to_ascii_lowercase()
    } else {
        s
    }
}

pub(crate) fn is_temp_or_test_path(p: &str) -> bool {
    let low = norm_slash(p).to_ascii_lowercase();
    if low.is_empty() {
        return false;
    }
    let tmp = norm_slash(&std::env::temp_dir().to_string_lossy()).to_ascii_lowercase();
    if !tmp.is_empty() && low.starts_with(tmp.trim_end_matches('/')) {
        return true;
    }
    low.contains("/appdata/local/temp/")
        || low.starts_with("/tmp/")
        || low.contains("/mf_preview_bg_")
        || low.contains("/mf_vid_mcp_test_")
        || low.contains("scratch_test_ignore")
}

pub(crate) fn is_mesh_file_ext(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());
    matches!(ext.as_deref(), Some("obj" | "glb" | "fbx" | "vox"))
}

pub(crate) fn classify_file_ext(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mforge" | "obj" | "glb" | "fbx" | "vox" => Some("3d"),
        "uidsl" => Some("ui"),
        "sfx" | "wav" => Some("sfx"),
        "png" | "gif" | "jpg" | "jpeg" => Some("media"),
        _ => None,
    }
}

pub(crate) fn roots_index_path() -> PathBuf {
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(la).join("meshforge");
        let _ = fs::create_dir_all(&p);
        return p.join("studio_roots.json");
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg).join("meshforge");
        let _ = fs::create_dir_all(&p);
        return p.join("studio_roots.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".meshforge");
        let _ = fs::create_dir_all(&p);
        return p.join("studio_roots.json");
    }
    std::env::temp_dir().join("meshforge_studio_roots.json")
}

pub(crate) fn load_saved_roots() -> HashMap<String, (PathBuf, u64)> {
    let mut out = HashMap::new();
    if cfg!(test) {
        return out;
    }
    let Ok(raw) = fs::read_to_string(roots_index_path()) else {
        return out;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return out;
    };
    let Some(arr) = val.as_array() else {
        return out;
    };
    for item in arr {
        let Some(k) = item.get("id").and_then(|v| v.as_str()) else { continue };
        let Some(p_str) = item.get("path").and_then(|v| v.as_str()) else { continue };
        let ts = item.get("ts_ms").and_then(|v| v.as_u64()).unwrap_or(0);
        let p = PathBuf::from(p_str);
        if p.is_dir() && !is_temp_or_test_path(p_str) && !is_plugin_install_path(&norm_slash(p_str)) {
            out.insert(k.to_string(), (p, ts));
        }
    }
    out
}

pub(crate) fn save_roots(roots: &HashMap<String, (PathBuf, u64)>) {
    if cfg!(test) {
        return;
    }
    let mut items: Vec<(&String, &(PathBuf, u64))> = roots.iter().collect();
    items.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
    let arr: Vec<Value> = items
        .into_iter()
        .take(64)
        .map(|(id, (p, ts))| {
            json!({
                "id": id,
                "path": norm_slash(&p.to_string_lossy()),
                "ts_ms": ts
            })
        })
        .collect();
    if let Ok(s) = serde_json::to_string_pretty(&arr) {
        let _ = fs::write(roots_index_path(), s);
    }
}

/// If `root` lives inside a container folder (`games/`, `projects/`, `repos/`, `workspaces/`),
/// also discover sibling project folders so every game/project in that collection shows up automatically.
pub(crate) fn discover_sibling_projects(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Some(parent) = root.parent() else { return out };
    let Some(pname) = parent.file_name().and_then(|s| s.to_str()) else { return out };
    if !is_container_dir(&pname.to_ascii_lowercase()) {
        return out;
    }
    let Ok(entries) = fs::read_dir(parent) else { return out };
    for entry in entries.flatten().take(48) {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if is_skip_scan_dir(name) {
            continue;
        }
        let norm = norm_slash(&p.to_string_lossy());
        if is_temp_or_test_path(&norm) || is_plugin_install_path(&norm) {
            continue;
        }
        out.push((name.to_string(), p));
    }
    out
}

pub(crate) fn is_fragment_mforge(path: &str) -> bool {
    let fname = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        fname.as_str(),
        "materials.mforge"
            | "env.mforge"
            | "lighting.mforge"
            | "palette.mforge"
            | "common.mforge"
            | "shared.mforge"
            | "macros.mforge"
    )
}

fn is_generic_asset_dir(name_low: &str) -> bool {
    matches!(
        name_low,
        "qa" | "out"
            | "output"
            | "outputs"
            | "renders"
            | "render"
            | "exports"
            | "export"
            | "assets"
            | "asset"
            | "models"
            | "model"
            | "ui"
            | "hud"
            | "sfx"
            | "audio"
            | "vfx"
            | "icons"
            | "icon"
            | "meshforge"
            | "build"
            | "dist"
            | "tmp"
            | "temp"
            | "preview"
            | "previews"
            | "textures"
            | "texture"
            | "scripts"
            | "src"
            | "images"
            | "img"
            | "media"
            | "animations"
            | "anim"
            | "rigs"
            | "scenes"
            | "bin"
    )
}

fn is_container_dir(name_low: &str) -> bool {
    matches!(name_low, "games" | "projects" | "repos" | "workspaces" | "work" | "clients")
}

fn is_skip_scan_dir(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    name.starts_with('.')
        || matches!(
            low.as_str(),
            "target"
                | "node_modules"
                | "packages"
                | "devpackages"
                | "venv"
                | "__pycache__"
                | "library"
                | "temp"
                | "intermediate"
                | "deriveddatacache"
                | "saved"
                | "binaries"
                | "dist"
        )
}

fn is_plugin_install_path(norm_path: &str) -> bool {
    let low = norm_path.to_ascii_lowercase();
    low.contains("/.gemini/config/plugins/meshforge")
        || low.contains("/plugins/meshforge/bin")
}

fn is_abs_cross_platform(norm_path: &str) -> bool {
    let b = norm_path.as_bytes();
    norm_path.starts_with('/')
        || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/')
}

/// Infer `(project_key, optional_external_root_dir)` for ANY workspace-relative or absolute path.
pub(crate) fn infer_project_for_path(raw_path: &str) -> Option<(String, Option<PathBuf>)> {
    let norm = norm_slash(raw_path);
    if norm.is_empty() || is_temp_or_test_path(&norm) || is_plugin_install_path(&norm) {
        return None;
    }

    // 1) Relative path inside workspace root (`projects/<name>/...`, `examples/...`, etc.)
    let path_obj = Path::new(&norm);
    if !path_obj.is_absolute() && !is_abs_cross_platform(&norm) {
        let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() >= 2 && matches!(parts[0], "projects" | "exports" | "renders") {
            return Some((parts[1].to_string(), None));
        }
        if !parts.is_empty() && parts[0] == "examples" {
            return Some(("examples".to_string(), None));
        }
        if classify_file_ext(&norm).is_some() {
            return Some(("workspace".to_string(), None));
        }
        return None;
    }

    // 2) Absolute path: check if inside current workspace root first
    let ws_root = resolve_workspace_root();
    let ws_norm = canonical_key(&ws_root.to_string_lossy());
    let cand_norm = canonical_key(&norm);
    if !ws_norm.is_empty() && !is_plugin_install_path(&ws_norm) && cand_norm.starts_with(&ws_norm) {
        let rest = norm
            .get(ws_norm.len()..)
            .unwrap_or("")
            .trim_start_matches('/');
        if !rest.is_empty() {
            let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
            if parts.len() >= 2 && matches!(parts[0], "projects" | "exports" | "renders") {
                return Some((parts[1].to_string(), Some(ws_root.join(parts[0]).join(parts[1]))));
            }
            if !parts.is_empty() && parts[0] == "examples" {
                return Some(("examples".to_string(), Some(ws_root.join("examples"))));
            }
        }
    }

    // 3) External absolute path: walk segments for container marker (`games/<X>`, `projects/<X>`, etc.)
    let base_dir = if path_obj.is_dir() {
        path_obj.to_path_buf()
    } else {
        path_obj.parent().unwrap_or(path_obj).to_path_buf()
    };
    let dir_norm = norm_slash(&base_dir.to_string_lossy());
    let segs: Vec<&str> = dir_norm.split('/').filter(|s| !s.is_empty()).collect();
    if segs.len() < 2 {
        return None;
    }

    for (idx, seg) in segs.iter().enumerate().rev() {
        if is_container_dir(&seg.to_ascii_lowercase()) && idx + 1 < segs.len() {
            let proj_name = segs[idx + 1];
            let root = rebuild_path_prefix(&dir_norm, &segs[..=idx + 1]);
            return Some((proj_name.to_string(), Some(root)));
        }
    }

    // 4) Otherwise walk upward skipping generic asset leaf directories (`qa`, `meshforge`, `assets`, `models`, ...)
    let mut end = segs.len();
    while end > 1 {
        let cur = segs[end - 1].to_ascii_lowercase();
        if is_generic_asset_dir(&cur) {
            end -= 1;
        } else {
            break;
        }
    }
    // Also skip one model-subfolder layer if parent is `models` / `assets` (e.g. `<proj>/assets/models/Boss/mesh.fbx`)
    if end >= 3 {
        let parent_low = segs[end - 2].to_ascii_lowercase();
        if matches!(parent_low.as_str(), "models" | "assets" | "textures" | "icons" | "vfx" | "sfx") {
            end -= 1;
            while end > 1 && is_generic_asset_dir(&segs[end - 1].to_ascii_lowercase()) {
                end -= 1;
            }
        }
    }
    let proj_name = segs[end - 1];
    // Reject bare drive letter or system root (`C:`, `Users`, `Desktop`)
    let low_name = proj_name.to_ascii_lowercase();
    if proj_name.ends_with(':') || matches!(low_name.as_str(), "users" | "home" | "desktop" | "documents") {
        return None;
    }
    let root = rebuild_path_prefix(&dir_norm, &segs[..end]);
    Some((proj_name.to_string(), Some(root)))
}

fn rebuild_path_prefix(orig_norm: &str, segs: &[&str]) -> PathBuf {
    let joined = segs.join("/");
    if orig_norm.starts_with('/') {
        PathBuf::from(format!("/{}", joined))
    } else if segs.first().map(|s| s.ends_with(':')).unwrap_or(false) && segs.len() == 1 {
        PathBuf::from(format!("{}/", joined))
    } else {
        PathBuf::from(joined)
    }
}

pub(crate) fn collect_external_project_files(
    dir: &Path,
    depth: usize,
    max_files: usize,
    out: &mut Vec<RecentFileEntry>,
) {
    if depth == 0 || out.len() >= max_files || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= max_files {
            break;
        }
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if is_skip_scan_dir(name) {
                continue;
            }
            collect_external_project_files(&p, depth - 1, max_files, out);
        } else {
            let full = norm_slash(&p.to_string_lossy());
            if let Some(dom) = classify_file_ext(&full) {
                if let Ok(meta) = fs::metadata(&p) {
                    if let Ok(mod_t) = meta.modified() {
                        if let Ok(dur) = mod_t.duration_since(UNIX_EPOCH) {
                            out.push(RecentFileEntry {
                                path: full,
                                domain: dom.to_string(),
                                mtime_ms: dur.as_millis() as u64,
                                bytes: meta.len(),
                            });
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn build_live_projects_cards(
    all_files: Vec<RecentFileEntry>,
    activities: &HashMap<String, ProjectActivity>,
) -> Vec<Value> {
    let now = now_ms();
    let mut groups: HashMap<String, Vec<RecentFileEntry>> = HashMap::new();
    let mut seen_per_group: HashMap<String, HashSet<String>> = HashMap::new();

    for f in all_files {
        if is_temp_or_test_path(&f.path) {
            continue;
        }
        let key = infer_project_for_path(&f.path)
            .map(|(k, _)| k)
            .unwrap_or_else(|| "workspace".to_string());
        let ck = canonical_key(&f.path);
        if seen_per_group.entry(key.clone()).or_default().insert(ck) {
            groups.entry(key).or_default().push(f);
        }
    }

    // Ensure every project with recent MCP/CLI activity has a group (even if only .fbx / inline DSL so far)
    let mut all_keys: HashSet<String> = groups.keys().cloned().collect();
    for k in activities.keys() {
        all_keys.insert(k.clone());
    }

    let live_ui = get_live_ui_snapshot();
    let live_sfx = get_live_sfx_snapshot();
    let live_3d = get_live_3d_stats();
    let has_live_ui = live_ui.layers > 0 || live_ui.cards > 0;
    let has_live_sfx = live_sfx.wav_data_url.is_some();
    let has_live_3d = live_3d.objects > 0 || live_3d.rigs > 0 || live_3d.vfx > 0;

    let mut cards: Vec<(u64, Value)> = Vec::new();
    let mut any_live_ui_card = false;
    let mut any_live_3d_card = false;
    let mut any_live_sfx_card = false;

    for proj in all_keys {
        let mut files = groups.remove(&proj).unwrap_or_default();
        files.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then_with(|| b.path.cmp(&a.path)));
        let act = activities.get(&proj);

        let file_ms = files.first().map(|f| f.mtime_ms).unwrap_or(0);
        let act_ms = act.map(|a| a.ts_ms).unwrap_or(0);
        let last_ms = file_ms.max(act_ms);
        if last_ms == 0 {
            continue;
        }
        let age_s = now.saturating_sub(last_ms) / 1000;
        let status = if age_s <= 300 {
            "LIVE"
        } else if age_s <= 3600 {
            "RECENT"
        } else {
            "IDLE"
        };

        let latest_mforge = files
            .iter()
            .find(|f| f.domain == "3d" && !is_fragment_mforge(&f.path));
        let latest_image = files.iter().find(|f| f.domain == "media");
        let latest_uidsl = files.iter().find(|f| f.domain == "ui");
        let latest_sfx = files.iter().find(|f| f.domain == "sfx");
        let top_file = files.first();
        let top_domain = if act_ms >= file_ms {
            act.map(|a| a.domain.as_str())
                .or_else(|| top_file.map(|f| f.domain.as_str()))
                .unwrap_or("3d")
        } else {
            top_file.map(|f| f.domain.as_str()).unwrap_or("3d")
        };

        let (mut preview_source, mut preview_kind, mut preview_sig) = if let Some(img) = latest_image {
            let mforge_newer = latest_mforge
                .map(|m| file_ms > img.mtime_ms + 2500 && m.mtime_ms + 2500 > img.mtime_ms)
                .unwrap_or(false)
                || (top_file.map(|f| f.domain == "3d").unwrap_or(false)
                    && file_ms > img.mtime_ms + 2500
                    && latest_mforge.is_some());
            if mforge_newer {
                let m = latest_mforge.unwrap();
                (m.path.clone(), "3d", format!("{}:{}:{}", m.path, file_ms, m.bytes))
            } else {
                (img.path.clone(), "media", format!("{}:{}:{}", img.path, img.mtime_ms, img.bytes))
            }
        } else if let Some(m) = latest_mforge {
            (m.path.clone(), "3d", format!("{}:{}:{}", m.path, file_ms, m.bytes))
        } else if let Some(u) = latest_uidsl {
            (u.path.clone(), "ui", format!("{}:{}:{}", u.path, file_ms, u.bytes))
        } else if let Some(s) = latest_sfx {
            (s.path.clone(), "sfx", format!("{}:{}:{}", s.path, s.mtime_ms, s.bytes))
        } else if let Some(top) = top_file {
            (top.path.clone(), top.domain.as_str(), format!("{}:{}:{}", top.path, top.mtime_ms, top.bytes))
        } else {
            (String::new(), top_domain, String::new())
        };

        // Enrich LIVE project cards with in-memory live preview when no disk preview exists yet
        if preview_source.is_empty() && status != "IDLE" {
            if top_domain == "ui" && has_live_ui {
                preview_source = "live:ui".into();
                preview_kind = "ui";
                preview_sig = format!("live:ui:{}", live_ui.version);
            } else if top_domain == "sfx" && has_live_sfx {
                preview_source = "live:sfx".into();
                preview_kind = "sfx";
                preview_sig = format!("live:sfx:{}", live_sfx.version);
            } else if matches!(top_domain, "3d" | "rig" | "vfx") && has_live_3d {
                preview_source = "live:3d".into();
                preview_kind = "3d";
                preview_sig = format!("live:3d:{}", live_3d.version);
            }
        }

        if status != "IDLE" {
            if top_domain == "ui" || preview_source == "live:ui" {
                any_live_ui_card = true;
            }
            if matches!(top_domain, "3d" | "rig" | "vfx") || preview_source == "live:3d" {
                any_live_3d_card = true;
            }
            if top_domain == "sfx" || preview_source == "live:sfx" {
                any_live_sfx_card = true;
            }
        }

        let image_count = files.iter().filter(|f| f.domain == "media").count();
        let mut recent_events: Vec<Value> = files
            .iter()
            .take(6)
            .map(|f| {
                let short = Path::new(&f.path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&f.path);
                json!({
                    "path": f.path,
                    "name": short,
                    "domain": f.domain,
                    "age_s": now.saturating_sub(f.mtime_ms) / 1000
                })
            })
            .collect();

        if recent_events.is_empty() {
            if let Some(a) = act {
                let lbl = if !a.last_file.is_empty() {
                    Path::new(&a.last_file)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&a.summary)
                        .to_string()
                } else {
                    a.summary.clone()
                };
                recent_events.push(json!({
                    "path": if !preview_source.is_empty() { preview_source.clone() } else { a.last_file.clone() },
                    "name": format!("{}: {}", a.tool, lbl),
                    "domain": a.domain,
                    "age_s": now.saturating_sub(a.ts_ms) / 1000
                }));
            }
        }

        cards.push((
            last_ms,
            json!({
                "id": proj,
                "status": status,
                "age_s": age_s,
                "latest_file": top_file.map(|f| f.path.as_str()).or_else(|| act.map(|a| a.last_file.as_str())).unwrap_or(""),
                "latest_domain": top_domain,
                "latest_tool": act.map(|a| a.tool.as_str()).unwrap_or(""),
                "latest_summary": act.map(|a| a.summary.as_str()).unwrap_or(""),
                "latest_ok": act.map(|a| a.ok).unwrap_or(true),
                "latest_mforge": latest_mforge.map(|f| f.path.as_str()).unwrap_or(""),
                "latest_image": latest_image.map(|f| f.path.as_str()).unwrap_or(""),
                "latest_uidsl": latest_uidsl.map(|f| f.path.as_str()).unwrap_or(if preview_source == "live:ui" { "live:ui" } else { "" }),
                "latest_sfx": latest_sfx.map(|f| f.path.as_str()).unwrap_or(if preview_source == "live:sfx" { "live:sfx" } else { "" }),
                "preview_source": preview_source,
                "preview_kind": preview_kind,
                "preview_sig": preview_sig,
                "file_count": files.len(),
                "image_count": image_count,
                "recent": recent_events
            }),
        ));
    }

    // Synthesize an in-memory LIVE session card if AI is actively building in-memory UI/3D/SFX without a matching project card
    if has_live_ui && !any_live_ui_card {
        cards.push((
            now,
            json!({
                "id": format!("Live UI ({})", live_ui.ui_id),
                "status": "LIVE",
                "age_s": 0,
                "latest_file": "live:ui",
                "latest_domain": "ui",
                "latest_tool": "ui_exec",
                "latest_summary": format!("{}x{} · {} layers", live_ui.width, live_ui.height, live_ui.layers),
                "latest_mforge": "",
                "latest_image": "",
                "latest_uidsl": "live:ui",
                "latest_sfx": "",
                "preview_source": "live:ui",
                "preview_kind": "ui",
                "preview_sig": format!("live:ui:{}", live_ui.version),
                "file_count": live_ui.layers,
                "recent": [{
                    "path": "live:ui",
                    "name": format!("{}x{} · {} layers", live_ui.width, live_ui.height, live_ui.layers),
                    "domain": "ui",
                    "age_s": 0
                }]
            }),
        ));
    }
    if has_live_3d && !any_live_3d_card {
        cards.push((
            now.saturating_sub(1),
            json!({
                "id": "Live 3D Scene",
                "status": "LIVE",
                "age_s": 0,
                "latest_file": "live:3d",
                "latest_domain": "3d",
                "latest_tool": "scene_exec",
                "latest_summary": format!("{} objs · {} rigs · {} vfx", live_3d.objects, live_3d.rigs, live_3d.vfx),
                "latest_mforge": "live:3d",
                "latest_image": "",
                "latest_uidsl": "",
                "latest_sfx": "",
                "preview_source": "live:3d",
                "preview_kind": "3d",
                "preview_sig": format!("live:3d:{}", live_3d.version),
                "file_count": live_3d.objects + live_3d.rigs + live_3d.vfx,
                "recent": [{
                    "path": "live:3d",
                    "name": format!("v{} · {} objs · {} rigs · {} vfx", live_3d.version, live_3d.objects, live_3d.rigs, live_3d.vfx),
                    "domain": "3d",
                    "age_s": 0
                }]
            }),
        ));
    }
    if has_live_sfx && !any_live_sfx_card {
        cards.push((
            now.saturating_sub(2),
            json!({
                "id": format!("Live SFX ({})", live_sfx.name),
                "status": "LIVE",
                "age_s": 0,
                "latest_file": "live:sfx",
                "latest_domain": "sfx",
                "latest_tool": "sfx_exec",
                "latest_summary": format!("{:.2}s · {:.1}dBFS", live_sfx.duration_s, live_sfx.peak_dbfs),
                "latest_mforge": "",
                "latest_image": "",
                "latest_uidsl": "",
                "latest_sfx": "live:sfx",
                "preview_source": "live:sfx",
                "preview_kind": "sfx",
                "preview_sig": format!("live:sfx:{}", live_sfx.version),
                "file_count": 1,
                "recent": [{
                    "path": "live:sfx",
                    "name": format!("{} ({:.2}s)", live_sfx.name, live_sfx.duration_s),
                    "domain": "sfx",
                    "age_s": 0
                }]
            }),
        ));
    }

    cards.sort_by(|a, b| b.0.cmp(&a.0));
    cards.into_iter().take(64).map(|(_, v)| v).collect()
}

pub(crate) fn build_library_items(all_files: Vec<RecentFileEntry>) -> (Vec<Value>, usize) {
    let now = now_ms();
    let mut seen: HashSet<String> = HashSet::new();
    let mut dedup: Vec<RecentFileEntry> = Vec::new();
    for f in all_files {
        if is_temp_or_test_path(&f.path) || is_fragment_mforge(&f.path) {
            continue;
        }
        if seen.insert(canonical_key(&f.path)) {
            dedup.push(f);
        }
    }
    dedup.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then_with(|| b.path.cmp(&a.path)));
    let total = dedup.len();
    let items: Vec<Value> = dedup
        .into_iter()
        .take(600)
        .map(|f| {
            let proj = infer_project_for_path(&f.path)
                .map(|(k, _)| k)
                .unwrap_or_else(|| "workspace".to_string());
            let name = Path::new(&f.path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&f.path);
            let sig = format!("{}:{}:{}", f.path, f.mtime_ms, f.bytes);
            json!({
                "path": f.path,
                "name": name,
                "project": proj,
                "domain": f.domain,
                "age_s": now.saturating_sub(f.mtime_ms) / 1000,
                "mtime_ms": f.mtime_ms,
                "bytes": f.bytes,
                "sig": sig
            })
        })
        .collect();
    (items, total)
}

fn downscale_png_thumb(bytes: &[u8], max_dim: u32) -> Option<(Vec<u8>, u32, u32)> {
    if bytes.len() <= 55_000 {
        return None;
    }
    let (w, h, rgba) = crate::ui_maker::decode_png_rgba(bytes)?;
    let longest = w.max(h);
    if longest <= max_dim || w == 0 || h == 0 {
        return None;
    }
    let scale = max_dim as f32 / longest as f32;
    let tw = ((w as f32 * scale).round() as u32).max(1);
    let th = ((h as f32 * scale).round() as u32).max(1);
    let mut out = vec![0u8; (tw * th * 4) as usize];
    for ty in 0..th {
        let y0 = (ty as usize * h as usize) / th as usize;
        let y1 = (((ty as usize + 1) * h as usize) / th as usize).max(y0 + 1).min(h as usize);
        for tx in 0..tw {
            let x0 = (tx as usize * w as usize) / tw as usize;
            let x1 = (((tx as usize + 1) * w as usize) / tw as usize).max(x0 + 1).min(w as usize);
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;
            let mut cnt = 0u32;
            for sy in y0..y1 {
                let row = sy * w as usize * 4;
                for sx in x0..x1 {
                    let i = row + sx * 4;
                    r += rgba[i] as u32;
                    g += rgba[i + 1] as u32;
                    b += rgba[i + 2] as u32;
                    a += rgba[i + 3] as u32;
                    cnt += 1;
                }
            }
            let oi = ((ty * tw + tx) * 4) as usize;
            let c = cnt.max(1);
            out[oi] = (r / c) as u8;
            out[oi + 1] = (g / c) as u8;
            out[oi + 2] = (b / c) as u8;
            out[oi + 3] = (a / c) as u8;
        }
    }
    Some((crate::encode_png(tw, th, &out), w, h))
}

pub(crate) fn render_project_preview_cached(source: &str, sig: &str, thumb: bool) -> Result<Value, String> {
    if source == "live:ui" {
        let snap = get_live_ui_snapshot();
        let data_url = if let Some(u) = snap.png_data_url {
            u
        } else if let Some(spec) = session_ui_pool()
            .lock()
            .ok()
            .and_then(|g| g.get(&snap.ui_id).or_else(|| g.get("default")).cloned())
        {
            let png = render_ui_grid_png(&spec);
            format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&png))
        } else {
            return Err("No live UI loaded".into());
        };
        return Ok(json!({
            "ok": true,
            "kind": "ui",
            "source": source,
            "meta": format!("Live UI {}x{} · {} layers", snap.width, snap.height, snap.layers),
            "data_url": data_url
        }));
    }
    if source == "live:sfx" {
        let snap = get_live_sfx_snapshot();
        let data_url = snap
            .spectrogram_data_url
            .ok_or_else(|| "No live SFX spectrogram".to_string())?;
        return Ok(json!({
            "ok": true,
            "kind": "sfx",
            "source": source,
            "meta": format!("Live SFX {:.2}s · {:.1}dB", snap.duration_s, snap.peak_dbfs),
            "data_url": data_url
        }));
    }
    if source == "live:media" {
        let m = get_media_item_json(None)?;
        let data_url = m
            .get("data_url")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "No live media".to_string())?;
        return Ok(json!({
            "ok": true,
            "kind": "media",
            "source": source,
            "meta": m.get("title").and_then(|v| v.as_str()).unwrap_or("Live Media"),
            "data_url": data_url
        }));
    }

    static CACHE: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let cache_key = if sig.is_empty() {
        String::new()
    } else if thumb {
        format!("t:{}", sig)
    } else {
        format!("f:{}", sig)
    };
    if !cache_key.is_empty() {
        if let Ok(g) = cache.lock() {
            if let Some(hit) = g.get(&cache_key) {
                return Ok(hit.clone());
            }
        }
    }

    let p = resolve_workspace_path(source);
    let low = source.to_ascii_lowercase();
    let result = if low.ends_with(".png") || low.ends_with(".gif") || low.ends_with(".jpg") || low.ends_with(".jpeg") {
        let bytes = fs::read(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let orig_kb = (bytes.len() + 512) / 1024;
        if thumb && low.ends_with(".png") {
            if let Some((tb, ow, oh)) = downscale_png_thumb(&bytes, 360) {
                json!({
                    "ok": true,
                    "kind": "media",
                    "source": source,
                    "meta": format!("PNG {}x{} · {} KB", ow, oh, orig_kb),
                    "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&tb))
                })
            } else {
                json!({
                    "ok": true,
                    "kind": "media",
                    "source": source,
                    "meta": format!("PNG · {} KB", orig_kb),
                    "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&bytes))
                })
            }
        } else {
            let mime = if low.ends_with(".gif") {
                "image/gif"
            } else if low.ends_with(".jpg") || low.ends_with(".jpeg") {
                "image/jpeg"
            } else {
                "image/png"
            };
            json!({
                "ok": true,
                "kind": "media",
                "source": source,
                "meta": format!("{} · {} KB", mime.trim_start_matches("image/").to_uppercase(), orig_kb),
                "data_url": format!("data:{};base64,{}", mime, crate::ui_maker::encode_base64(&bytes))
            })
        }
    } else if low.ends_with(".mforge") {
        let raw = fs::read_to_string(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)
            .unwrap_or(raw);
        let mut tmp = SceneEngine::empty();
        let _ = tmp.exec(&expanded);
        let objs = tmp.state.objects.iter().filter(|o| o.visible && !o.is_ref).count();
        let rigs = tmp.state.rigs.len();
        let vfx = tmp.state.emitters.len() + tmp.state.vfx_stacks.len();
        let (rw, rh) = if thumb { (360, 240) } else { (480, 326) };
        let png = if objs == 0 && rigs > 0 {
            crate::render::render_aov_png_ex(&tmp, rw, rh, crate::render::AovMode::Skeleton, None)
        } else {
            crate::render::render_png_ex(&tmp, rw, rh, 192, 512)
        };
        json!({
            "ok": true,
            "kind": "3d",
            "source": source,
            "meta": format!("Live CPU PBR · {} objs · {} rigs · {} vfx", objs, rigs, vfx),
            "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&png))
        })
    } else if is_mesh_file_ext(&low) {
        let bytes = fs::read(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("obj");
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("mesh");
        let mut tmp = SceneEngine::empty();
        let (objs, _verts, tris) = tmp.import_mesh_for_preview(stem, ext, &bytes)?;
        let rigs = tmp.state.rigs.len();
        let (rw, rh) = if thumb { (360, 240) } else { (480, 326) };
        let png = crate::render::render_png_ex(&tmp, rw, rh, 192, 512);
        json!({
            "ok": true,
            "kind": "3d",
            "source": source,
            "meta": format!("{} · {} objs · {} tris{}", ext.to_ascii_uppercase(), objs, tris, if rigs > 0 { format!(" · {} rigs", rigs) } else { String::new() }),
            "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&png))
        })
    } else if low.ends_with(".uidsl") {
        let raw = fs::read_to_string(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let mut spec = build_ui_from_dsl("").0;
        let _ = exec_ui_dsl(&mut spec, &raw);
        let png = render_ui_grid_png(&spec);
        let (cw, ch) = compute_ui_dimensions(&spec);
        let final_png = if thumb {
            downscale_png_thumb(&png, 360).map(|(b, _, _)| b).unwrap_or(png)
        } else {
            png
        };
        json!({
            "ok": true,
            "kind": "ui",
            "source": source,
            "meta": format!("UI {}x{} · {} layers", cw, ch, spec.layers.len()),
            "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&final_png))
        })
    } else if low.ends_with(".sfx") || low.ends_with(".wav") {
        let (buf, wav_bytes) = if low.ends_with(".wav") {
            let b = fs::read(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
            let decoded = decode_wav(&b).map_err(|e| format!("WAV decode: {}", e))?;
            (decoded, b)
        } else {
            let raw = fs::read_to_string(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
            let parsed = parse_sfx_dsl_with_base(&raw, p.parent(), &[]).map_err(|e| format!("SFX parse: {}", e))?;
            let mut b = render_sfx_spec(&parsed.spec);
            let _ = autofix_sfx_buffer(&mut b);
            let w = encode_wav(&b, WavBitDepth::Pcm16);
            (b, w)
        };
        let rep = audit_sfx_buffer(&buf);
        let png = render_spectrogram_png(&buf, if thumb { 360 } else { 520 }, if thumb { 180 } else { 260 });
        json!({
            "ok": true,
            "kind": "sfx",
            "source": source,
            "meta": format!("SFX {:.2}s · peak {:.1}dB", rep.duration_s, rep.peak_dbfs),
            "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&png)),
            "wav_data_url": format!("data:audio/wav;base64,{}", crate::ui_maker::encode_base64(&wav_bytes))
        })
    } else {
        return Err(format!("Unsupported preview source '{}'", source));
    };

    if !cache_key.is_empty() {
        if let Ok(mut g) = cache.lock() {
            if g.len() >= 120 {
                let keep: Vec<String> = g.keys().take(60).cloned().collect();
                for k in keep {
                    g.remove(&k);
                }
            }
            g.insert(cache_key, result.clone());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_project_extracts_external_and_workspace_projects() {
        let (k1, r1) = infer_project_for_path(
            r"d:\Work\GameStudio\games\CafeRush\meshforge\qa\hud_v6.png",
        )
        .unwrap();
        assert_eq!(k1, "CafeRush");
        assert!(r1.unwrap().to_string_lossy().replace('\\', "/").ends_with("/games/CafeRush"));

        let (k2, _) = infer_project_for_path(
            r"d:\Work\GameStudio\games\CannonEgg\assets\models\Boss\Boss.fbx",
        )
        .unwrap();
        assert_eq!(k2, "CannonEgg");

        let (k3, r3) = infer_project_for_path(r"d:\Work\my_rpg\ui\hud.uidsl").unwrap();
        assert_eq!(k3, "my_rpg");
        assert!(r3.unwrap().to_string_lossy().replace('\\', "/").ends_with("/my_rpg"));

        let (k4, _) = infer_project_for_path("projects/ichigo/scene.mforge").unwrap();
        assert_eq!(k4, "ichigo");

        let (k5, r5) = infer_project_for_path("/work/games/CafeRush/meshforge/qa/hud_v6.png").unwrap();
        assert_eq!(k5, "CafeRush");
        assert_eq!(r5.unwrap().to_string_lossy().replace('\\', "/"), "/work/games/CafeRush");

        assert!(infer_project_for_path(r"d:\tmp\mf_preview_bg_1\a.png").is_none());
        assert!(infer_project_for_path(r"d:\home\.gemini\config\plugins\meshforge\bin\meshforge.exe").is_none());
    }
}
