// Project Workspaces, Real-Time AI Activity, Snapshots & Human Correction Notes
// Stored cleanly under `projects/<slug>/` with legacy flat `.mf`/`.mforge` support.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::scene::SceneState;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiActivity {
    pub id: u64,
    pub ts_ms: u64,
    pub status: String, // "running" | "done" | "error"
    pub tool: String,
    pub action_label: String,
    pub summary: String,
    pub detail: String,
    pub duration_ms: u64,
    pub version: u64,
    pub project: Option<String>,
    pub asset: Option<String>,
    pub objects_count: usize,
    pub step_id: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiMediaMeta {
    pub id: u64,
    pub ts_ms: u64,
    pub title: String,
    pub message: String,
    pub mime: String, // "image/png" | "image/gif"
    pub filename: String,
    pub bytes: usize,
    pub project: Option<String>,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct AiMediaItem {
    pub meta: AiMediaMeta,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HumanNote {
    pub id: u64,
    pub ts_ms: u64,
    pub project: Option<String>,
    pub asset: Option<String>,
    pub target_obj: Option<String>,
    pub text: String,
    pub status: String, // "pending" | "resolved"
}

#[derive(Clone, Debug)]
pub struct SceneSnapshotEntry {
    pub step_id: u64,
    pub ts_ms: u64,
    pub label: String,
    pub tool: String,
    pub objects_count: usize,
    pub state: SceneState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_project_kind")]
    pub kind: String, // "all" | "model" | "vfx" | "anim" | "ui" | "voxel"
    pub description: String,
    pub created_ms: u64,
    pub updated_ms: u64,
    #[serde(default)]
    pub active_asset: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_project_kind() -> String {
    "all".into()
}

#[derive(Default)]
pub struct WorkspaceState {
    pub active_project: Option<String>,
    pub active_asset: Option<String>,
    pub ai_paused: bool,
    pub active_ai: Option<AiActivity>,
    pub history: VecDeque<AiActivity>,
    pub media: VecDeque<AiMediaItem>,
    pub notes: Vec<HumanNote>,
    pub snapshots: VecDeque<SceneSnapshotEntry>,
}

static EVENT_ID: AtomicU64 = AtomicU64::new(1);
static MEDIA_ID: AtomicU64 = AtomicU64::new(1);
static NOTE_ID: AtomicU64 = AtomicU64::new(1);
static STEP_ID: AtomicU64 = AtomicU64::new(1);

pub fn workspace() -> &'static Mutex<WorkspaceState> {
    static WS: OnceLock<Mutex<WorkspaceState>> = OnceLock::new();
    WS.get_or_init(|| Mutex::new(WorkspaceState::default()))
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn sanitize_slug(raw: &str) -> String {
    let clean: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') {
                c
            } else if c.is_whitespace() {
                '_'
            } else {
                '\0'
            }
        })
        .filter(|&c| c != '\0')
        .collect();
    let trimmed = clean.trim_matches('_').trim_matches('-').to_string();
    if trimmed.is_empty() || trimmed.len() > 64 {
        String::new()
    } else {
        trimmed
    }
}

pub fn sanitize_file_name(raw: &str) -> String {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .collect();
    if clean.is_empty() || clean.contains("..") || clean.starts_with('.') || clean.len() > 96 {
        String::new()
    } else {
        clean
    }
}

pub fn human_action_label(tool: &str, summary: &str) -> String {
    let low = summary.to_ascii_lowercase();
    match tool {
        "scene_exec" => {
            if low.contains("fx_anime") || low.contains("vfx ") || low.contains("emitter") {
                "VFX & Efectos".into()
            } else if low.contains("preset ") {
                "Cargando modelo base".into()
            } else if low.contains("vox_") {
                "Esculpido Voxel".into()
            } else if low.contains("rig ") || low.contains("anim") || low.contains("pose ") {
                "Rigging y Animacion".into()
            } else if low.contains("mat ") || low.contains("tex ") {
                "Materiales y Texturas".into()
            } else if low.contains("forge ") {
                "Forjando arma/prop".into()
            } else if low.contains("bool ") {
                "Operacion Booleana CSG".into()
            } else {
                "Modelado 3D".into()
            }
        }
        "scene_preset" => "Preset 3D".into(),
        "scene_texture" => "Textura PBR".into(),
        "scene_render" | "scene_vfx_sheet" | "scene_spritesheet" | "scene_gif" => "Render / Vista previa".into(),
        "scene_save" => "Guardando proyecto".into(),
        "scene_load" => "Abriendo proyecto".into(),
        "scene_export" | "scene_export_game" => "Exportando 3D".into(),
        "scene_ui_grid" | "ui_exec" | "ui_audit" | "roblox_ui_export" => "Diseno de UI".into(),
        "roblox_anim_export" | "roblox_vfx_export" | "roblox_model_export" | "roblox_skill_export" => "Exportacion Roblox".into(),
        "scene_audit" | "vfx_audit" => "Auditoria de calidad".into(),
        "scene_state" | "scene_spec" | "studio_feedback" => "Inspeccionando escena".into(),
        _ => tool.replace('_', " "),
    }
}

pub fn is_ai_paused() -> bool {
    workspace().lock().map(|g| g.ai_paused).unwrap_or(false)
}

pub fn pending_notes_json() -> Value {
    if let Ok(g) = workspace().lock() {
        let pending: Vec<&HumanNote> = g.notes.iter().filter(|n| n.status == "pending").collect();
        json!({
            "paused": g.ai_paused,
            "active_project": g.active_project,
            "active_asset": g.active_asset,
            "pending_notes": pending
        })
    } else {
        json!({ "paused": false, "active_project": null, "active_asset": null, "pending_notes": [] })
    }
}

pub fn workspace_payload() -> Value {
    if let Ok(g) = workspace().lock() {
        let snaps: Vec<Value> = g
            .snapshots
            .iter()
            .map(|s| {
                json!({
                    "step_id": s.step_id,
                    "ts_ms": s.ts_ms,
                    "label": s.label,
                    "tool": s.tool,
                    "objects_count": s.objects_count
                })
            })
            .collect();
        let media_list: Vec<&AiMediaMeta> = g.media.iter().map(|m| &m.meta).collect();
        json!({
            "active_project": g.active_project,
            "active_asset": g.active_asset,
            "ai_paused": g.ai_paused,
            "active": g.active_ai,
            "history": g.history,
            "media": media_list,
            "notes": g.notes,
            "snapshots": snaps,
            "server_time_ms": now_ms()
        })
    } else {
        json!({
            "active_project": null, "active_asset": null, "ai_paused": false,
            "active": null, "history": [], "media": [], "notes": [], "snapshots": [], "server_time_ms": now_ms()
        })
    }
}

pub fn push_ai_media(
    title: &str,
    message: &str,
    mime: &str,
    filename: &str,
    data: Vec<u8>,
    sse_tx: &mpsc::Sender<String>,
) -> AiMediaMeta {
    let id = MEDIA_ID.fetch_add(1, Ordering::Relaxed);
    let proj = workspace().lock().ok().and_then(|g| g.active_project.clone());
    let clean_mime = if mime.contains("gif") { "image/gif" } else { "image/png" };
    let clean_name = sanitize_file_name(filename);
    let fname = if clean_name.is_empty() {
        if clean_mime == "image/gif" { format!("preview_{}.gif", id) } else { format!("preview_{}.png", id) }
    } else {
        clean_name
    };
    let meta = AiMediaMeta {
        id,
        ts_ms: now_ms(),
        title: if title.trim().is_empty() { fname.clone() } else { title.trim().to_string() },
        message: message.trim().chars().take(320).collect(),
        mime: clean_mime.to_string(),
        filename: fname,
        bytes: data.len(),
        project: proj,
        url: format!("/api/ai/media/file?id={}", id),
    };
    if let Ok(mut g) = workspace().lock() {
        g.media.push_front(AiMediaItem { meta: meta.clone(), data });
        while g.media.len() > 24 {
            g.media.pop_back();
        }
    }
    let _ = sse_tx.send(json!({ "ai_media": meta }).to_string());
    meta
}

pub fn get_ai_media_bytes(id: u64) -> Option<(String, Vec<u8>)> {
    workspace()
        .lock()
        .ok()
        .and_then(|g| g.media.iter().find(|m| m.meta.id == id).map(|m| (m.meta.mime.clone(), m.data.clone())))
}

pub fn broadcast_workspace(sse_tx: &mpsc::Sender<String>) {
    let msg = json!({ "workspace": workspace_payload() }).to_string();
    let _ = sse_tx.send(msg);
}

pub fn record_snapshot(label: &str, tool: &str, state: SceneState) -> u64 {
    let sid = STEP_ID.fetch_add(1, Ordering::Relaxed);
    let entry = SceneSnapshotEntry {
        step_id: sid,
        ts_ms: now_ms(),
        label: label.to_string(),
        tool: tool.to_string(),
        objects_count: state.objects.len(),
        state,
    };
    if let Ok(mut g) = workspace().lock() {
        g.snapshots.push_front(entry);
        while g.snapshots.len() > 18 {
            g.snapshots.pop_back();
        }
    }
    sid
}

pub fn get_snapshot_state(step_id: u64) -> Option<SceneState> {
    workspace()
        .lock()
        .ok()
        .and_then(|g| g.snapshots.iter().find(|s| s.step_id == step_id).map(|s| s.state.clone()))
}

pub fn push_ai_activity_ex(
    status: &str,
    tool: &str,
    summary: &str,
    detail: &str,
    duration_ms: u64,
    version: u64,
    objects_count: usize,
    step_id: Option<u64>,
    sse_tx: &mpsc::Sender<String>,
) -> AiActivity {
    let (proj, asset) = workspace()
        .lock()
        .map(|g| (g.active_project.clone(), g.active_asset.clone()))
        .unwrap_or((None, None));
    let ev = AiActivity {
        id: EVENT_ID.fetch_add(1, Ordering::Relaxed),
        ts_ms: now_ms(),
        status: status.to_string(),
        tool: tool.to_string(),
        action_label: human_action_label(tool, summary),
        summary: summary.to_string(),
        detail: detail.chars().take(280).collect(),
        duration_ms,
        version,
        project: proj,
        asset,
        objects_count,
        step_id,
    };
    if let Ok(mut g) = workspace().lock() {
        if status == "running" {
            g.active_ai = Some(ev.clone());
        } else {
            g.active_ai = None;
            g.history.push_front(ev.clone());
            while g.history.len() > 50 {
                g.history.pop_back();
            }
        }
    }
    let msg = json!({ "ai_event": ev }).to_string();
    let _ = sse_tx.send(msg);
    ev
}

pub fn add_human_note(text: &str, target_obj: Option<String>, sse_tx: &mpsc::Sender<String>) -> HumanNote {
    let (proj, asset) = workspace()
        .lock()
        .map(|g| (g.active_project.clone(), g.active_asset.clone()))
        .unwrap_or((None, None));
    let note = HumanNote {
        id: NOTE_ID.fetch_add(1, Ordering::Relaxed),
        ts_ms: now_ms(),
        project: proj.clone(),
        asset,
        target_obj: target_obj.filter(|s| !s.trim().is_empty()),
        text: text.trim().to_string(),
        status: "pending".into(),
    };
    if let Ok(mut g) = workspace().lock() {
        g.notes.insert(0, note.clone());
        if g.notes.len() > 60 {
            g.notes.truncate(60);
        }
        persist_project_notes(&proj, &g.notes);
    }
    broadcast_workspace(sse_tx);
    note
}

pub fn update_human_note(id: u64, action: &str, sse_tx: &mpsc::Sender<String>) -> bool {
    let mut changed = false;
    if let Ok(mut g) = workspace().lock() {
        let proj = g.active_project.clone();
        if action == "delete" {
            let before = g.notes.len();
            g.notes.retain(|n| n.id != id);
            changed = g.notes.len() != before;
        } else if let Some(n) = g.notes.iter_mut().find(|n| n.id == id) {
            n.status = if action == "reopen" { "pending".into() } else { "resolved".into() };
            changed = true;
        }
        if changed {
            persist_project_notes(&proj, &g.notes);
        }
    }
    if changed {
        broadcast_workspace(sse_tx);
    }
    changed
}

fn persist_project_notes(project: &Option<String>, all_notes: &[HumanNote]) {
    let Some(slug) = project.as_deref() else { return };
    let dir = Path::new("projects").join(slug);
    if !dir.is_dir() { return; }
    let scoped: Vec<&HumanNote> = all_notes
        .iter()
        .filter(|n| n.project.as_deref() == Some(slug))
        .collect();
    if let Ok(txt) = serde_json::to_string_pretty(&scoped) {
        let _ = std::fs::write(dir.join("notes.json"), txt);
    }
}

pub fn load_project_notes_into_workspace(slug: &str) {
    let p = Path::new("projects").join(slug).join("notes.json");
    let Ok(raw) = std::fs::read_to_string(&p) else { return };
    let Ok(saved) = serde_json::from_str::<Vec<HumanNote>>(&raw) else { return };
    if let Ok(mut g) = workspace().lock() {
        for mut n in saved {
            if !g.notes.iter().any(|x| x.text == n.text && x.project == n.project && x.ts_ms == n.ts_ms) {
                n.id = NOTE_ID.fetch_add(1, Ordering::Relaxed);
                g.notes.push(n);
            }
        }
    }
}

pub fn create_project_folder(name: &str, kind: &str, description: &str) -> Result<ProjectManifest, String> {
    let slug = sanitize_slug(name);
    if slug.is_empty() {
        return Err("Nombre de proyecto invalido".into());
    }
    let clean_kind = match kind {
        "model" | "vfx" | "anim" | "ui" | "voxel" | "all" => kind.to_string(),
        _ => "all".to_string(),
    };
    let dir = Path::new("projects").join(&slug);
    std::fs::create_dir_all(&dir).map_err(|e| format!("create dir failed: {}", e))?;
    let now = now_ms();
    let manifest_path = dir.join("project.json");
    let manifest = if manifest_path.is_file() {
        let mut existing: ProjectManifest = std::fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(ProjectManifest {
                id: slug.clone(),
                name: name.trim().to_string(),
                kind: clean_kind.clone(),
                description: description.trim().to_string(),
                created_ms: now,
                updated_ms: now,
                active_asset: None,
                tags: Vec::new(),
            });
        existing.updated_ms = now;
        existing.kind = clean_kind;
        if !description.trim().is_empty() {
            existing.description = description.trim().to_string();
        }
        existing
    } else {
        ProjectManifest {
            id: slug.clone(),
            name: name.trim().to_string(),
            kind: clean_kind,
            description: description.trim().to_string(),
            created_ms: now,
            updated_ms: now,
            active_asset: None,
            tags: Vec::new(),
        }
    };
    let txt = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(&manifest_path, txt).map_err(|e| format!("write manifest failed: {}", e))?;
    Ok(manifest)
}

pub fn touch_project_manifest(slug: &str, active_asset: Option<&str>) {
    let dir = Path::new("projects").join(slug);
    let mp = dir.join("project.json");
    let now = now_ms();
    let mut m: ProjectManifest = std::fs::read_to_string(&mp)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(ProjectManifest {
            id: slug.to_string(),
            name: slug.replace('_', " "),
            kind: "all".into(),
            description: String::new(),
            created_ms: now,
            updated_ms: now,
            active_asset: None,
            tags: Vec::new(),
        });
    m.updated_ms = now;
    if let Some(a) = active_asset {
        m.active_asset = Some(a.to_string());
    }
    if let Ok(txt) = serde_json::to_string_pretty(&m) {
        let _ = std::fs::write(&mp, txt);
    }
}

fn asset_entry_json(dir: &Path, folder_rel: &str, fname: &str, mtime: u64, bytes: u64) -> Option<Value> {
    let lower = fname.to_ascii_lowercase();
    if lower == "project.json" || lower == "notes.json" || lower.ends_with(".thumb.png") {
        return None;
    }
    let kind = if lower.ends_with(".mf") {
        "model"
    } else if lower.ends_with(".mforge") {
        "dsl"
    } else if lower.ends_with(".ui.json") || lower.ends_with(".json") {
        "ui"
    } else if lower.ends_with(".glb") || lower.ends_with(".obj") || lower.ends_with(".fbx") {
        "mesh"
    } else if lower.ends_with(".png") || lower.ends_with(".gif") {
        "render"
    } else {
        return None;
    };
    let stem = fname
        .trim_end_matches(".ui.json")
        .trim_end_matches(".mforge")
        .trim_end_matches(".mf")
        .trim_end_matches(".json")
        .trim_end_matches(".glb")
        .trim_end_matches(".obj")
        .trim_end_matches(".fbx")
        .trim_end_matches(".png")
        .trim_end_matches(".gif");
    let thumb_path = dir.join(format!("{}.thumb.png", stem));
    let thumb = if thumb_path.is_file() {
        format!("/api/projects/thumb.png?folder={}&name={}", folder_rel, stem)
    } else if kind == "render" {
        format!("/api/projects/file?folder={}&file={}", folder_rel, fname)
    } else {
        String::new()
    };
    Some(json!({
        "name": stem,
        "file": fname,
        "folder": folder_rel,
        "kind": kind,
        "bytes": bytes,
        "modified_ms": mtime,
        "thumb": thumb
    }))
}

pub fn scan_project_folders() -> Vec<Value> {
    let root = Path::new("projects");
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut folders = Vec::new();
    for ent in rd.flatten() {
        let path = ent.path();
        if !path.is_dir() { continue; }
        let slug = ent.file_name().to_string_lossy().to_string();
        if sanitize_slug(&slug).is_empty() { continue; }
        let mp = path.join("project.json");
        let meta_mtime = ent.metadata().ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let manifest: ProjectManifest = std::fs::read_to_string(&mp)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(ProjectManifest {
                id: slug.clone(),
                name: slug.replace('_', " "),
                kind: "all".into(),
                description: String::new(),
                created_ms: meta_mtime,
                updated_ms: meta_mtime,
                active_asset: None,
                tags: Vec::new(),
            });
        let folder_rel = format!("projects/{}", slug);
        let mut assets = Vec::new();
        let mut latest_ms = manifest.updated_ms;
        if let Ok(ard) = std::fs::read_dir(&path) {
            for aent in ard.flatten() {
                if !aent.path().is_file() { continue; }
                let fname = aent.file_name().to_string_lossy().to_string();
                let Ok(ameta) = aent.metadata() else { continue };
                let amtime = ameta.modified().ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                if amtime > latest_ms { latest_ms = amtime; }
                if let Some(item) = asset_entry_json(&path, &folder_rel, &fname, amtime, ameta.len()) {
                    assets.push(item);
                }
            }
        }
        assets.sort_by(|a, b| b["modified_ms"].as_u64().unwrap_or(0).cmp(&a["modified_ms"].as_u64().unwrap_or(0)));
        let cover = assets.iter()
            .find_map(|a| a["thumb"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string()))
            .unwrap_or_default();
        let pending_notes = std::fs::read_to_string(path.join("notes.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<HumanNote>>(&s).ok())
            .map(|v| v.iter().filter(|n| n.status == "pending").count())
            .unwrap_or(0);
        folders.push(json!({
            "id": manifest.id,
            "name": manifest.name,
            "kind": manifest.kind,
            "description": manifest.description,
            "created_ms": manifest.created_ms,
            "updated_ms": latest_ms,
            "active_asset": manifest.active_asset,
            "cover": cover,
            "asset_count": assets.len(),
            "pending_notes": pending_notes,
            "assets": assets
        }));
    }
    folders.sort_by(|a, b| b["updated_ms"].as_u64().unwrap_or(0).cmp(&a["updated_ms"].as_u64().unwrap_or(0)));
    folders
}

pub fn scan_standalone_files() -> Vec<Value> {
    let mut out = Vec::new();
    for dir_name in ["projects", "library"] {
        let dir = Path::new(dir_name);
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for ent in rd.flatten() {
            if !ent.path().is_file() { continue; }
            let fname = ent.file_name().to_string_lossy().to_string();
            let Ok(meta) = ent.metadata() else { continue };
            let mtime = meta.modified().ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            if let Some(item) = asset_entry_json(dir, dir_name, &fname, mtime, meta.len()) {
                out.push(item);
            }
        }
    }
    out.sort_by(|a, b| b["modified_ms"].as_u64().unwrap_or(0).cmp(&a["modified_ms"].as_u64().unwrap_or(0)));
    out
}

pub fn resolve_safe_folder(raw: &str) -> Option<(PathBuf, Option<String>)> {
    let trimmed = raw.trim().trim_matches('/');
    if trimmed == "projects" {
        return Some((PathBuf::from("projects"), None));
    }
    if trimmed == "library" {
        return Some((PathBuf::from("library"), None));
    }
    if let Some(slug) = trimmed.strip_prefix("projects/") {
        let safe = sanitize_slug(slug);
        if !safe.is_empty() && safe == slug {
            return Some((PathBuf::from("projects").join(&safe), Some(safe)));
        }
    }
    None
}
