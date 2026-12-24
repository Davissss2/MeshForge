// Live Multi-Domain Studio State Store (3D / Rig / VFX / UI / SFX / Media)
// Shared in-memory ring buffers so MeshForge Studio MCP App stays synced in real time
// whenever the AI runs scene_exec, ui_exec, sfx_exec, scene_render, scene_vfx_*, etc.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::ui_maker::encode_base64;

#[derive(Clone)]
pub(crate) struct ActivityEntry {
    pub tool: String,
    pub domain: String,
    pub summary: String,
    pub ok: bool,
    pub ms: u64,
    pub version: u64,
}

#[derive(Clone)]
pub(crate) struct LiveMediaEntry {
    pub id: u64,
    pub title: String,
    pub domain: String,
    pub mime: String,
    pub data_url: String,
    pub bytes: usize,
}

#[derive(Clone, Default)]
pub(crate) struct LiveUiSnapshot {
    pub version: u64,
    pub ui_id: String,
    pub width: u32,
    pub height: u32,
    pub layers: usize,
    pub cards: usize,
    pub audit_issues: u64,
    pub last_dsl: String,
    pub png_data_url: Option<String>,
    pub dual_data_url: Option<String>,
}

#[derive(Clone, Default)]
pub(crate) struct LiveSfxSnapshot {
    pub version: u64,
    pub name: String,
    pub file: String,
    pub duration_s: f32,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub ok: bool,
    pub wav_data_url: Option<String>,
    pub spectrogram_data_url: Option<String>,
    pub last_dsl: String,
}

#[derive(Clone, Default)]
pub(crate) struct LiveFocus {
    pub source: String,
    pub domain: String,
    pub target: String,
    pub ts_ms: u64,
}

#[derive(Clone, Default)]
pub(crate) struct Live3dStats {
    pub version: u64,
    pub objects: usize,
    pub rigs: usize,
    pub vfx: usize,
}

struct LiveHub {
    activity: VecDeque<ActivityEntry>,
    media: VecDeque<LiveMediaEntry>,
    next_media_id: u64,
    media_version: u64,
    ui: LiveUiSnapshot,
    sfx: LiveSfxSnapshot,
    scene_3d: Live3dStats,
    active_domain: String,
    domain_seq: u64,
    focus: LiveFocus,
    cached_files: Vec<String>,
    cached_files_at: Option<Instant>,
}

impl Default for LiveHub {
    fn default() -> Self {
        Self {
            activity: VecDeque::with_capacity(64),
            media: VecDeque::with_capacity(14),
            next_media_id: 1,
            media_version: 0,
            ui: LiveUiSnapshot {
                ui_id: "default".into(),
                ..Default::default()
            },
            sfx: LiveSfxSnapshot::default(),
            scene_3d: Live3dStats::default(),
            active_domain: "3d".into(),
            domain_seq: 0,
            focus: LiveFocus::default(),
            cached_files: Vec::new(),
            cached_files_at: None,
        }
    }
}

fn hub() -> &'static Mutex<LiveHub> {
    static HUB: OnceLock<Mutex<LiveHub>> = OnceLock::new();
    HUB.get_or_init(|| Mutex::new(LiveHub::default()))
}

static ACTIVITY_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn classify_tool_domain(tool: &str) -> &'static str {
    if tool.starts_with("ui_")
        || tool == "scene_ui_grid"
        || tool == "roblox_ui_export"
        || tool == "roblox_ui_import"
        || tool == "prep_icons"
    {
        "ui"
    } else if tool.starts_with("sfx_") {
        "sfx"
    } else if tool.contains("vfx") || tool == "prep_vfx" {
        "vfx"
    } else if tool.contains("rig") || tool.contains("anim") {
        "rig"
    } else if matches!(tool, "scene_render" | "scene_filmstrip" | "scene_gif" | "scene_spritesheet" | "scene_qa_pack") {
        "media"
    } else {
        "3d"
    }
}

pub(crate) fn record_activity(tool: &str, summary: String, ok: bool, ms: u64, version: u64) {
    if tool == "meshforge_studio_action" {
        return;
    }
    let domain = classify_tool_domain(tool);
    record_activity_ex(tool, domain, summary, ok, ms, version);
}

pub(crate) fn record_activity_ex(tool: &str, domain: &str, summary: String, ok: bool, ms: u64, version: u64) {
    if tool == "meshforge_studio_action" {
        return;
    }
    ACTIVITY_SEQ.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut h) = hub().lock() {
        if h.activity.len() >= 64 {
            h.activity.pop_front();
        }
        h.activity.push_back(ActivityEntry {
            tool: tool.to_string(),
            domain: domain.to_string(),
            summary,
            ok,
            ms,
            version,
        });
        if ok && matches!(tool, "scene_exec" | "scene_preset" | "scene_load" | "scene_texture" | "watch:3d" | "watch") {
            h.active_domain = domain.to_string();
            h.domain_seq += 1;
        }
    }
}

pub(crate) fn bump_active_domain(domain: &str) {
    if let Ok(mut h) = hub().lock() {
        h.active_domain = domain.to_string();
        h.domain_seq += 1;
    }
}

pub(crate) fn set_live_focus(source: &str, domain: &str, target: &str, ts_ms: u64) {
    if let Ok(mut h) = hub().lock() {
        if ts_ms >= h.focus.ts_ms {
            h.focus = LiveFocus {
                source: source.to_string(),
                domain: domain.to_string(),
                target: target.to_string(),
                ts_ms,
            };
        }
    }
}

pub(crate) fn record_live_media(title: &str, domain: &str, mime: &str, bytes: &[u8]) {
    const MAX_ITEM_BYTES: usize = 4_000_000;
    const MAX_TOTAL_BYTES: usize = 24_000_000;
    const MAX_MEDIA_ITEMS: usize = 24;
    if bytes.is_empty() || bytes.len() > MAX_ITEM_BYTES {
        return;
    }
    let data_url = format!("data:{};base64,{}", mime, encode_base64(bytes));
    if let Ok(mut h) = hub().lock() {
        let id = h.next_media_id;
        h.next_media_id += 1;
        let mut cur_bytes: usize = h.media.iter().map(|m| m.bytes).sum();
        while !h.media.is_empty() && (h.media.len() >= MAX_MEDIA_ITEMS || cur_bytes + bytes.len() > MAX_TOTAL_BYTES) {
            if let Some(old) = h.media.pop_front() {
                cur_bytes = cur_bytes.saturating_sub(old.bytes);
            }
        }
        h.media.push_back(LiveMediaEntry {
            id,
            title: title.to_string(),
            domain: domain.to_string(),
            mime: mime.to_string(),
            data_url,
            bytes: bytes.len(),
        });
        h.media_version += 1;
        h.active_domain = if domain == "ui" || domain == "sfx" {
            domain.to_string()
        } else {
            "media".into()
        };
        h.domain_seq += 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_live_ui(
    ui_id: &str,
    width: u32,
    height: u32,
    layers: usize,
    cards: usize,
    audit_issues: u64,
    last_dsl: Option<&str>,
    png_bytes: Option<&[u8]>,
    dual_bytes: Option<&[u8]>,
) {
    if let Ok(mut h) = hub().lock() {
        h.ui.version += 1;
        h.ui.ui_id = ui_id.to_string();
        h.ui.width = width;
        h.ui.height = height;
        h.ui.layers = layers;
        h.ui.cards = cards;
        h.ui.audit_issues = audit_issues;
        if let Some(d) = last_dsl {
            h.ui.last_dsl = d.chars().take(16_000).collect();
        }
        if let Some(b) = png_bytes {
            if !b.is_empty() && b.len() <= 2_500_000 {
                h.ui.png_data_url = Some(format!("data:image/png;base64,{}", encode_base64(b)));
            }
        } else {
            h.ui.png_data_url = None;
        }
        if let Some(b) = dual_bytes {
            if !b.is_empty() && b.len() <= 2_500_000 {
                h.ui.dual_data_url = Some(format!("data:image/png;base64,{}", encode_base64(b)));
            }
        } else {
            h.ui.dual_data_url = None;
        }
        h.active_domain = "ui".into();
        h.domain_seq += 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_live_sfx(
    name: &str,
    file: &str,
    duration_s: f32,
    peak_dbfs: f32,
    rms_dbfs: f32,
    ok: bool,
    wav_bytes: Option<&[u8]>,
    spec_png: Option<&[u8]>,
    last_dsl: Option<&str>,
) {
    if let Ok(mut h) = hub().lock() {
        h.sfx.version += 1;
        h.sfx.name = name.to_string();
        h.sfx.file = file.to_string();
        h.sfx.duration_s = duration_s;
        h.sfx.peak_dbfs = peak_dbfs;
        h.sfx.rms_dbfs = rms_dbfs;
        h.sfx.ok = ok;
        if let Some(w) = wav_bytes {
            if !w.is_empty() && w.len() <= 2_500_000 {
                h.sfx.wav_data_url = Some(format!("data:audio/wav;base64,{}", encode_base64(w)));
            }
        }
        if let Some(p) = spec_png {
            if !p.is_empty() && p.len() <= 2_500_000 {
                h.sfx.spectrogram_data_url = Some(format!("data:image/png;base64,{}", encode_base64(p)));
            }
        }
        if let Some(d) = last_dsl {
            h.sfx.last_dsl = d.chars().take(8_000).collect();
        }
        h.active_domain = "sfx".into();
        h.domain_seq += 1;
    }
}

pub(crate) fn capture_tool_media_output(tool: &str, args: &Value) {
    let mut paths: Vec<&str> = Vec::new();
    match tool {
        "scene_render" | "scene_gif" | "scene_spritesheet" | "scene_vfx_sheet"
        | "scene_vfx_flipbook" | "scene_filmstrip" | "scene_ui_grid" | "vfx_fluid"
        | "ui_exec" | "ui_diff" | "prep_vfx" | "pbr_from_albedo" => {
            for k in ["path", "out_path", "dual_path", "sheet_path", "output"] {
                if let Some(p) = args.get(k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    paths.push(p);
                }
            }
        }
        _ => {}
    }
    for p in paths {
        let low = p.to_ascii_lowercase();
        let mime = if low.ends_with(".gif") {
            "image/gif"
        } else if low.ends_with(".png") {
            "image/png"
        } else {
            continue;
        };
        if let Ok(bytes) = std::fs::read(p) {
            let fname = Path::new(p).file_name().and_then(|s| s.to_str()).unwrap_or(tool);
            let dom = classify_tool_domain(tool);
            record_live_media(&format!("{}: {}", tool, fname), dom, mime, &bytes);
        }
    }
}

fn is_valid_meshforge_workspace(p: &Path) -> bool {
    let norm = p.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    if norm.contains("/.gemini/") || norm.ends_with("/.gemini") {
        return false;
    }
    if p.join("meshforge.json").is_file() || (p.join("Cargo.toml").is_file() && p.join("projects").is_dir()) {
        return true;
    }
    p.join("projects").is_dir() && p.join("examples").is_dir()
}

pub(crate) fn resolve_workspace_root() -> PathBuf {
    if let Ok(ws) = std::env::var("MESHFORGE_WORKSPACE") {
        let p = PathBuf::from(ws.trim());
        if p.is_dir() {
            return p;
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if is_valid_meshforge_workspace(&cwd) {
            return cwd;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(5) {
            if is_valid_meshforge_workspace(anc) {
                return anc.to_path_buf();
            }
        }
    }
    if let Ok(txt) = std::fs::read_to_string(std::env::temp_dir().join("meshforge_studio_bus.jsonl")) {
        for line in txt.lines().rev().take(256) {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                if let Some(c) = v.get("cwd").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    let p = PathBuf::from(c);
                    if is_valid_meshforge_workspace(&p) {
                        return p;
                    }
                }
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub(crate) fn resolve_workspace_path(rel_or_abs: &str) -> PathBuf {
    let p = PathBuf::from(rel_or_abs);
    if p.is_absolute() || p.exists() {
        return p;
    }
    let joined = resolve_workspace_root().join(rel_or_abs);
    if joined.exists() {
        joined
    } else {
        p
    }
}

pub(crate) fn scan_workspace_files_cached(force: bool) -> Vec<String> {
    if !force {
        if let Ok(h) = hub().lock() {
            if let Some(at) = h.cached_files_at {
                if at.elapsed() < Duration::from_secs(4) {
                    return h.cached_files.clone();
                }
            }
        }
    }
    let root = resolve_workspace_root();
    let mut found = Vec::new();
    for sub in ["projects", "examples"] {
        collect_supported_recursive(&root, &root.join(sub), 3, &mut found);
    }
    found.sort();
    found.truncate(80);
    if let Ok(mut h) = hub().lock() {
        h.cached_files = found.clone();
        h.cached_files_at = Some(Instant::now());
    }
    found
}

fn collect_supported_recursive(base: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_supported_recursive(base, &p, depth - 1, out);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            let low = ext.to_ascii_lowercase();
            if matches!(low.as_str(), "mforge" | "obj" | "glb" | "fbx" | "vox" | "uidsl" | "sfx") {
                let rel = p.strip_prefix(base).unwrap_or(&p);
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

pub(crate) fn live_hub_state_fields() -> Value {
    let mut out = {
        let Ok(h) = hub().lock() else {
            return json!({});
        };
        let activity: Vec<Value> = h
            .activity
            .iter()
            .map(|a| {
                json!({
                    "tool": a.tool,
                    "domain": a.domain,
                    "summary": a.summary,
                    "ok": a.ok,
                    "ms": a.ms,
                    "version": a.version
                })
            })
            .collect();
        let media_meta: Vec<Value> = h
            .media
            .iter()
            .rev()
            .map(|m| {
                json!({
                    "id": m.id,
                    "title": m.title,
                    "domain": m.domain,
                    "mime": m.mime,
                    "bytes": m.bytes
                })
            })
            .collect();
        let latest_media_id = h.media.back().map(|m| m.id).unwrap_or(0);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let focus_age_s = if h.focus.ts_ms > 0 { now_ms.saturating_sub(h.focus.ts_ms) / 1000 } else { 0 };
        json!({
            "active_domain": h.active_domain,
            "domain_seq": h.domain_seq,
            "activity_seq": ACTIVITY_SEQ.load(Ordering::Relaxed),
            "live_focus": {
                "source": h.focus.source,
                "domain": h.focus.domain,
                "target": h.focus.target,
                "age_s": focus_age_s
            },
            "ui_version": h.ui.version,
            "sfx_version": h.sfx.version,
            "media_version": h.media_version,
            "latest_media_id": latest_media_id,
            "ui_summary": {
                "ui_id": h.ui.ui_id,
                "width": h.ui.width,
                "height": h.ui.height,
                "layers": h.ui.layers,
                "cards": h.ui.cards,
                "audit_issues": h.ui.audit_issues
            },
            "sfx_summary": {
                "name": h.sfx.name,
                "file": h.sfx.file,
                "duration_s": (h.sfx.duration_s * 100.0).round() / 100.0,
                "peak_dbfs": (h.sfx.peak_dbfs * 10.0).round() / 10.0,
                "rms_dbfs": (h.sfx.rms_dbfs * 10.0).round() / 10.0,
                "ok": h.sfx.ok,
                "has_audio": h.sfx.wav_data_url.is_some()
            },
            "media": media_meta,
            "activity": activity
        })
    };
    if let Some(obj) = out.as_object_mut() {
        obj.insert("recent_files".into(), json!(super::app_studio_bus::recent_workspace_files_json()));
        obj.insert("live_projects".into(), json!(super::app_studio_bus::live_projects_json()));
        let (lib_items, lib_total) = super::app_studio_bus::library_items_json();
        obj.insert("library".into(), json!(lib_items));
        obj.insert("library_total".into(), json!(lib_total));
    }
    out
}

pub(crate) fn get_media_item_json(id_opt: Option<u64>) -> Result<Value, String> {
    let h = hub().lock().map_err(|_| "hub lock poisoned".to_string())?;
    let item = match id_opt {
        Some(id) if id > 0 => h.media.iter().find(|m| m.id == id),
        _ => h.media.back(),
    };
    match item {
        Some(m) => Ok(json!({
            "id": m.id,
            "title": m.title,
            "domain": m.domain,
            "mime": m.mime,
            "bytes": m.bytes,
            "data_url": m.data_url
        })),
        None => Ok(json!({ "id": 0, "empty": true })),
    }
}

pub(crate) fn get_live_ui_snapshot() -> LiveUiSnapshot {
    hub().lock().map(|h| h.ui.clone()).unwrap_or_default()
}

pub(crate) fn get_live_sfx_snapshot() -> LiveSfxSnapshot {
    hub().lock().map(|h| h.sfx.clone()).unwrap_or_default()
}

pub(crate) fn update_live_3d_stats(version: u64, objects: usize, rigs: usize, vfx: usize) {
    if let Ok(mut h) = hub().lock() {
        h.scene_3d = Live3dStats { version, objects, rigs, vfx };
    }
}

pub(crate) fn get_live_3d_stats() -> Live3dStats {
    hub().lock().map(|h| h.scene_3d.clone()).unwrap_or_default()
}
