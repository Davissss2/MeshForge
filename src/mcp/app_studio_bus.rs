// Cross-Process Live Event Bus + Multi-Workspace File Watcher for MeshForge Studio
// Zero ports, zero sockets: bridges CLI runs (`meshforge render|batch|ui-dsl|sfx|exec`),
// same-process & separate MCP server processes, and direct file edits (.mforge/.uidsl/.sfx/.png/.gif/.wav)
// across ANY workspace or external project folder in real time (~1.2s live sync).

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

use crate::mcp_ui::session_ui_pool;
use crate::scene::SceneEngine;
use crate::sfx::{
    audit_sfx_buffer, autofix_sfx_buffer, decode_wav, encode_wav, parse_sfx_dsl_with_base,
    render_sfx_spec, render_spectrogram_png, WavBitDepth,
};
use crate::ui_maker::{audit_ui_spec, build_ui_from_dsl, compute_ui_dimensions, exec_ui_dsl};

use super::app_studio_live::{
    bump_active_domain, record_activity_ex, record_live_media, record_live_sfx, record_live_ui,
    resolve_workspace_path, resolve_workspace_root, set_live_focus,
};
use super::app_studio_projects::{
    build_library_items, build_live_projects_cards, canonical_key, classify_file_ext,
    collect_external_project_files, discover_sibling_projects, infer_project_for_path,
    is_fragment_mforge, is_mesh_file_ext, is_temp_or_test_path, load_saved_roots, norm_slash,
    now_ms, save_roots, ProjectActivity,
};
pub(crate) use super::app_studio_projects::render_project_preview_cached;

fn bus_path() -> PathBuf {
    std::env::temp_dir().join("meshforge_studio_bus.jsonl")
}

pub(crate) fn emit_bus_event(
    source: &str,
    tool: &str,
    domain: &str,
    input_file: Option<&str>,
    output_file: Option<&str>,
    summary: &str,
    ok: bool,
    ms: u64,
) {
    if cfg!(test) {
        return;
    }
    let p = bus_path();
    if let Ok(meta) = fs::metadata(&p) {
        if meta.len() > 65_536 {
            if let Ok(txt) = fs::read_to_string(&p) {
                let tail: Vec<&str> = txt.lines().rev().take(64).collect();
                let kept = tail.into_iter().rev().collect::<Vec<_>>().join("\n") + "\n";
                let _ = fs::write(&p, kept);
            }
        }
    }
    let cwd = std::env::current_dir()
        .ok()
        .map(|d| d.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let line = json!({
        "ts_ms": now_ms(),
        "pid": std::process::id(),
        "source": source,
        "tool": tool,
        "domain": domain,
        "cwd": cwd,
        "input": input_file.unwrap_or(""),
        "output": output_file.unwrap_or(""),
        "summary": summary,
        "ok": ok,
        "ms": ms
    })
    .to_string();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{}", line);
    }
}

/// RAII guard for CLI commands in `src/main.rs`: emits a bus event on drop.
pub struct CliBusGuard {
    cmd: String,
    domain: String,
    input: Option<String>,
    output: Option<String>,
    summary: String,
    started: Instant,
}

impl CliBusGuard {
    pub fn start(cmd: &str, args: &[String]) -> Option<Self> {
        let domain = match cmd {
            "render" | "filmstrip" | "gif" | "qa-pack" | "qa_pack" => "media",
            "vfx" => "vfx",
            "ui-dsl" | "ui_dsl" => "ui",
            "sfx" | "sfx-sync" | "sfx_sync" | "sfx-audit" | "sfx_audit" => "sfx",
            "exec" | "batch" | "export-game" | "export_game" => "3d",
            _ => return None,
        };
        let mut input: Option<String> = None;
        let mut output: Option<String> = None;
        let mut i = 2usize;
        while i < args.len() {
            let a = args[i].as_str();
            if matches!(a, "-i" | "-f" | "--file" | "--in") {
                input = args.get(i + 1).cloned();
                i += 2;
                continue;
            }
            if matches!(a, "-o" | "--out" | "--output" | "--out-dir") {
                output = args.get(i + 1).cloned();
                i += 2;
                continue;
            }
            if !a.starts_with('-')
                && input.is_none()
                && (a.ends_with(".mforge")
                    || a.ends_with(".uidsl")
                    || a.ends_with(".sfx")
                    || a.ends_with(".json"))
            {
                input = Some(a.to_string());
            }
            i += 1;
        }
        let summary = output
            .as_deref()
            .or(input.as_deref())
            .unwrap_or(cmd)
            .chars()
            .take(64)
            .collect();
        Some(Self {
            cmd: cmd.to_string(),
            domain: domain.to_string(),
            input,
            output,
            summary,
            started: Instant::now(),
        })
    }
}

impl Drop for CliBusGuard {
    fn drop(&mut self) {
        emit_bus_event(
            "cli",
            &format!("cli:{}", self.cmd),
            &self.domain,
            self.input.as_deref(),
            self.output.as_deref(),
            &self.summary,
            true,
            self.started.elapsed().as_millis() as u64,
        );
    }
}

#[derive(Clone)]
pub(crate) struct RecentFileEntry {
    pub path: String,
    pub domain: String,
    pub mtime_ms: u64,
    pub bytes: u64,
}

#[derive(Default)]
struct WatcherState {
    initialized: bool,
    last_poll: Option<Instant>,
    last_bus_ts: u64,
    seen_files: HashMap<String, (u64, u64)>,
    recent_files: Vec<RecentFileEntry>,
    external_roots: HashMap<String, (PathBuf, u64)>,
    project_activity: HashMap<String, ProjectActivity>,
}

fn watcher() -> &'static Mutex<WatcherState> {
    static W: OnceLock<Mutex<WatcherState>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(WatcherState::default()))
}

fn register_path_in_watcher(
    w: &mut WatcherState,
    raw_path: &str,
    domain: &str,
    tool: &str,
    summary: &str,
    ts_ms: u64,
    ok: bool,
) {
    let norm = norm_slash(raw_path);
    if norm.is_empty() || is_temp_or_test_path(&norm) {
        return;
    }
    if let Some((proj_key, ext_root)) = infer_project_for_path(&norm) {
        if let Some(root) = ext_root {
            if root.is_dir() {
                let mut changed_roots = false;
                let entry = w.external_roots.entry(proj_key.clone()).or_insert_with(|| {
                    changed_roots = true;
                    (root.clone(), ts_ms)
                });
                if ts_ms >= entry.1 {
                    if entry.0 != root {
                        changed_roots = true;
                    }
                    *entry = (root.clone(), ts_ms);
                }
                for (sib_key, sib_path) in discover_sibling_projects(&root) {
                    w.external_roots.entry(sib_key).or_insert_with(|| {
                        changed_roots = true;
                        (sib_path, ts_ms.saturating_sub(1))
                    });
                }
                if w.external_roots.len() > 64 {
                    if let Some(oldest_k) = w
                        .external_roots
                        .iter()
                        .min_by_key(|(_, (_, t))| *t)
                        .map(|(k, _)| k.clone())
                    {
                        w.external_roots.remove(&oldest_k);
                        changed_roots = true;
                    }
                }
                if changed_roots {
                    save_roots(&w.external_roots);
                }
            }
        }
        let update_act = w
            .project_activity
            .get(&proj_key)
            .map(|prev| ts_ms >= prev.ts_ms)
            .unwrap_or(true);
        if update_act {
            w.project_activity.insert(
                proj_key,
                ProjectActivity {
                    domain: domain.to_string(),
                    tool: tool.to_string(),
                    summary: summary.to_string(),
                    last_file: norm.clone(),
                    ts_ms,
                    ok,
                },
            );
        }
    }

    // Directly register the touched file if it exists and has a Studio-supported extension
    if classify_file_ext(&norm).is_some() {
        let p = resolve_workspace_path(&norm);
        if let Ok(meta) = fs::metadata(&p) {
            if let Ok(mod_t) = meta.modified() {
                if let Ok(dur) = mod_t.duration_since(UNIX_EPOCH) {
                    let stored = if p.is_absolute() { norm } else { norm };
                    w.seen_files
                        .insert(stored, (dur.as_millis() as u64, meta.len()));
                }
            }
        }
    }
}

/// Called directly after EVERY in-process MCP tool call so same-PID work updates Live Monitor immediately.
pub(crate) fn observe_local_tool_event(
    tool: &str,
    domain: &str,
    input_file: Option<&str>,
    output_file: Option<&str>,
    summary: &str,
    ok: bool,
) {
    let ts = now_ms();
    if let Ok(mut w) = watcher().lock() {
        if let Some(outp) = output_file.filter(|s| !s.trim().is_empty()) {
            register_path_in_watcher(&mut w, outp, domain, tool, summary, ts, ok);
        }
        if let Some(inp) = input_file.filter(|s| !s.trim().is_empty()) {
            register_path_in_watcher(&mut w, inp, domain, tool, summary, ts, ok);
        }
    }
    let focus_target = output_file
        .filter(|s| !s.trim().is_empty() && !is_temp_or_test_path(s))
        .or_else(|| input_file.filter(|s| !s.trim().is_empty() && !is_temp_or_test_path(s)));
    if let Some(target) = focus_target {
        set_live_focus("mcp", domain, &norm_slash(target), ts);
    }
}

fn collect_watched_files(base: &Path, dir: &Path, depth: usize, out: &mut Vec<RecentFileEntry>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            collect_watched_files(base, &p, depth - 1, out);
        } else {
            let rel = p
                .strip_prefix(base)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            if let Some(dom) = classify_file_ext(&rel) {
                if let Ok(meta) = fs::metadata(&p) {
                    if let Ok(mod_t) = meta.modified() {
                        if let Ok(dur) = mod_t.duration_since(UNIX_EPOCH) {
                            out.push(RecentFileEntry {
                                path: rel,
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

pub(crate) fn load_3d_file_into_fresh_engine(fpath: &str) -> Result<SceneEngine, String> {
    let p = resolve_workspace_path(fpath);
    let mut fresh = SceneEngine::empty();
    if is_mesh_file_ext(fpath) {
        let bytes = fs::read(&p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?;
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("obj");
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("mesh");
        let _ = fresh.import_mesh_for_preview(stem, ext, &bytes)?;
        return Ok(fresh);
    }
    let raw = fs::read_to_string(&p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?;
    let expanded =
        crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)
            .unwrap_or(raw);
    let rep = fresh.exec(&expanded);
    if !rep.errors.is_empty() && fresh.state.objects.is_empty() && fresh.state.rigs.is_empty() {
        return Err(rep.errors.join(" | "));
    }
    Ok(fresh)
}

pub(crate) fn load_mforge_into_engine(engine: &mut SceneEngine, fpath: &str) -> bool {
    let Ok(fresh) = load_3d_file_into_fresh_engine(fpath) else {
        return false;
    };
    if !fresh.state.objects.is_empty()
        || !fresh.state.rigs.is_empty()
        || !fresh.state.emitters.is_empty()
        || !fresh.state.vfx_stacks.is_empty()
    {
        let next_ver = engine.state.version + 1;
        *engine = fresh;
        engine.state.version = next_ver;
        return true;
    }
    false
}

fn load_uidsl_live(fpath: &str) -> bool {
    let p = resolve_workspace_path(fpath);
    let Ok(raw) = fs::read_to_string(&p) else { return false };
    let mut spec = build_ui_from_dsl("").0;
    let _ = exec_ui_dsl(&mut spec, &raw);
    if spec.layers.is_empty() && spec.cards.is_empty() {
        return false;
    }
    if let Ok(mut g) = session_ui_pool().lock() {
        g.insert("default".to_string(), spec.clone());
    }
    let audit = audit_ui_spec(&spec);
    let issues = audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
    let (cw, ch) = compute_ui_dimensions(&spec);
    record_live_ui(
        "default",
        cw,
        ch,
        spec.layers.len(),
        spec.cards.len(),
        issues,
        Some(&raw),
        None,
        None,
    );
    true
}

fn load_sfx_or_wav_live(fpath: &str) -> bool {
    let p = resolve_workspace_path(fpath);
    let low = fpath.to_ascii_lowercase();
    if low.ends_with(".wav") {
        let Ok(bytes) = fs::read(&p) else { return false };
        let Ok(buf) = decode_wav(&bytes) else { return false };
        let rep = audit_sfx_buffer(&buf);
        let png = render_spectrogram_png(&buf, 760, 340);
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
        record_live_sfx(
            name,
            fpath,
            rep.duration_s,
            rep.peak_dbfs,
            rep.rms_dbfs,
            rep.ok,
            Some(&bytes),
            Some(&png),
            None,
        );
        return true;
    }
    let Ok(raw) = fs::read_to_string(&p) else { return false };
    let Ok(parsed) = parse_sfx_dsl_with_base(&raw, p.parent(), &[]) else { return false };
    let mut buf = render_sfx_spec(&parsed.spec);
    let _ = autofix_sfx_buffer(&mut buf);
    let rep = audit_sfx_buffer(&buf);
    let wav = encode_wav(&buf, WavBitDepth::Pcm16);
    let png = render_spectrogram_png(&buf, 760, 340);
    record_live_sfx(
        &parsed.spec.name,
        fpath,
        rep.duration_s,
        rep.peak_dbfs,
        rep.rms_dbfs,
        rep.ok,
        Some(&wav),
        Some(&png),
        Some(&raw),
    );
    true
}

fn load_media_file_live(fpath: &str, label_prefix: &str) -> bool {
    let p = resolve_workspace_path(fpath);
    let Ok(bytes) = fs::read(&p) else { return false };
    if bytes.is_empty() || bytes.len() > 6_000_000 {
        return false;
    }
    let low = fpath.to_ascii_lowercase();
    let mime = if low.ends_with(".gif") { "image/gif" } else { "image/png" };
    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or(fpath);
    let dom = if low.contains("vfx") || low.contains("sheet") || low.contains("flipbook") {
        "vfx"
    } else if low.contains("ui") || low.contains("hud") {
        "ui"
    } else {
        "media"
    };
    record_live_media(&format!("{}{}", label_prefix, fname), dom, mime, &bytes);
    true
}

fn scan_bus_and_files(force: bool) -> Option<(bool, Vec<RecentFileEntry>, Vec<Value>)> {
    let my_pid = std::process::id();
    let now = now_ms();
    let (is_first, last_bus_ts) = {
        let Ok(mut w) = watcher().lock() else { return None };
        if !force {
            if let Some(lp) = w.last_poll {
                if lp.elapsed() < Duration::from_millis(950) {
                    return None;
                }
            }
        }
        w.last_poll = Some(Instant::now());
        let first = !w.initialized;
        w.initialized = true;
        if first {
            for (k, v) in load_saved_roots() {
                w.external_roots.entry(k).or_insert(v);
            }
        }
        (first, w.last_bus_ts)
    };

    // 1) Read cross-process event bus:
    //    - Learn external project roots & activity from ALL PIDs (incl. my_pid on boot so Studio hydrates immediately!)
    //    - Emit cross-process activity/focus events only for external PIDs (`pid != my_pid`)
    let mut newest_bus_ts = last_bus_ts;
    let mut external_events: Vec<Value> = Vec::new();
    if let Ok(txt) = fs::read_to_string(bus_path()) {
        let lines: Vec<&str> = txt.lines().rev().take(512).collect();
        let Ok(mut w) = watcher().lock() else { return None };
        for line in lines.into_iter().rev() {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            let ts = v.get("ts_ms").and_then(|x| x.as_u64()).unwrap_or(0);
            let pid = v.get("pid").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            let tool = v.get("tool").and_then(|x| x.as_str()).unwrap_or("cli");
            let dom = v.get("domain").and_then(|x| x.as_str()).unwrap_or("3d");
            let summary = v.get("summary").and_then(|x| x.as_str()).unwrap_or(tool);
            let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(true);
            let inp = v.get("input").and_then(|x| x.as_str()).unwrap_or("");
            let outp = v.get("output").and_then(|x| x.as_str()).unwrap_or("");

            // Learn external project paths & timestamps across ALL PIDs
            if !outp.is_empty() {
                register_path_in_watcher(&mut w, outp, dom, tool, summary, ts, ok);
            }
            if !inp.is_empty() {
                register_path_in_watcher(&mut w, inp, dom, tool, summary, ts, ok);
            }

            if ts <= last_bus_ts || pid == my_pid {
                continue;
            }
            if ts > newest_bus_ts {
                newest_bus_ts = ts;
            }
            if is_first && now.saturating_sub(ts) > 15 * 60 * 1000 {
                continue;
            }
            external_events.push(v);
        }
    }

    // 2) Scan workspace (`projects/`, `examples/`, `renders/`, `exports/`, `out/` + root) AND all learned external project roots
    let root = resolve_workspace_root();
    let mut found = Vec::new();
    for sub in ["projects", "examples", "renders", "exports", "out"] {
        collect_watched_files(&root, &root.join(sub), 5, &mut found);
    }
    collect_watched_files(&root, &root, 1, &mut found);

    let ext_roots: Vec<PathBuf> = watcher()
        .lock()
        .map(|w| w.external_roots.values().map(|(p, _)| p.clone()).collect())
        .unwrap_or_default();
    let mut seen_keys: std::collections::HashSet<String> =
        found.iter().map(|f| canonical_key(&f.path)).collect();
    for er in ext_roots {
        let mut ext_files = Vec::new();
        collect_external_project_files(&er, 5, 500, &mut ext_files);
        for ef in ext_files {
            if seen_keys.insert(canonical_key(&ef.path)) {
                found.push(ef);
            }
        }
    }
    found.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then_with(|| b.path.cmp(&a.path)));

    let mut changed: Vec<RecentFileEntry> = Vec::new();
    {
        let Ok(mut w) = watcher().lock() else { return None };
        w.last_bus_ts = newest_bus_ts;
        for f in &found {
            let sig = (f.mtime_ms, f.bytes);
            let prev = w.seen_files.get(&f.path).copied();
            if let Some(ps) = prev {
                if sig != ps {
                    changed.push(f.clone());
                }
            } else if !is_first {
                changed.push(f.clone());
            }
            w.seen_files.insert(f.path.clone(), sig);
        }
        w.recent_files = found.iter().take(60).cloned().collect();
    }

    Some((is_first, if is_first { found } else { changed }, external_events))
}

/// Lock-free light poll used while `SceneEngine` is busy (e.g. long `prep_icons` / CPU render),
/// keeping `live_projects` and `recent_files` fresh without touching `SceneEngine`.
pub(crate) fn poll_bus_light(force: bool) {
    let _ = scan_bus_and_files(force);
}

pub(crate) fn poll_external_activity(engine: &mut SceneEngine, force: bool) {
    let now = now_ms();
    let Some((is_first, files, external_events)) = scan_bus_and_files(force) else {
        return;
    };

    for v in &external_events {
        let ts = v.get("ts_ms").and_then(|x| x.as_u64()).unwrap_or(0);
        let src = v.get("source").and_then(|x| x.as_str()).unwrap_or("cli");
        let tool = v.get("tool").and_then(|x| x.as_str()).unwrap_or("cli");
        let dom = v.get("domain").and_then(|x| x.as_str()).unwrap_or("3d");
        let summary = v.get("summary").and_then(|x| x.as_str()).unwrap_or(tool);
        let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(true);
        let ms = v.get("ms").and_then(|x| x.as_u64()).unwrap_or(0);
        let inp = v.get("input").and_then(|x| x.as_str()).unwrap_or("");
        let outp = v.get("output").and_then(|x| x.as_str()).unwrap_or("");

        record_activity_ex(
            tool,
            dom,
            format!("[{}] {}", src.to_uppercase(), summary),
            ok,
            ms,
            engine.state.version,
        );
        let focus_target = if !outp.is_empty() {
            outp
        } else if !inp.is_empty() {
            inp
        } else {
            summary
        };
        set_live_focus(src, dom, focus_target, ts);

        if !outp.is_empty() && !is_temp_or_test_path(outp) {
            let low = outp.to_ascii_lowercase();
            if low.ends_with(".png") || low.ends_with(".gif") {
                let _ = load_media_file_live(outp, &format!("{}: ", src.to_uppercase()));
            } else if low.ends_with(".wav") {
                let _ = load_sfx_or_wav_live(outp);
            }
        }
        if !inp.is_empty() && !is_temp_or_test_path(inp) {
            let low = inp.to_ascii_lowercase();
            if (low.ends_with(".mforge") || is_mesh_file_ext(&low)) && !is_fragment_mforge(inp) {
                if !is_first || (engine.state.objects.is_empty() && engine.state.rigs.is_empty()) {
                    let _ = load_mforge_into_engine(engine, inp);
                }
            } else if low.ends_with(".uidsl") {
                let _ = load_uidsl_live(inp);
            } else if low.ends_with(".sfx") {
                let _ = load_sfx_or_wav_live(inp);
            }
        }
    }

    if is_first {
        let recent_window_ms = 45 * 60 * 1000;
        let fresh_files: Vec<&RecentFileEntry> = files
            .iter()
            .filter(|f| now.saturating_sub(f.mtime_ms) <= recent_window_ms)
            .collect();
        if let Some(top) = fresh_files.first() {
            set_live_focus("watch", &top.domain, &top.path, top.mtime_ms);
        }
        let imgs: Vec<&RecentFileEntry> = fresh_files
            .iter()
            .copied()
            .filter(|f| f.domain == "media")
            .take(6)
            .collect();
        for img in imgs.into_iter().rev() {
            let _ = load_media_file_live(&img.path, "");
        }
        if engine.state.objects.is_empty() && engine.state.rigs.is_empty() {
            if let Some(mf) = fresh_files
                .iter()
                .find(|f| f.domain == "3d" && !is_fragment_mforge(&f.path))
            {
                if load_mforge_into_engine(engine, &mf.path) {
                    record_activity_ex(
                        "watch:3d",
                        "3d",
                        format!("Auto-loaded {}", mf.path),
                        true,
                        0,
                        engine.state.version,
                    );
                }
            }
        }
        if let Some(uf) = fresh_files.iter().find(|f| f.domain == "ui") {
            let _ = load_uidsl_live(&uf.path);
        }
        if let Some(sf) = fresh_files.iter().find(|f| f.domain == "sfx") {
            let _ = load_sfx_or_wav_live(&sf.path);
        }
        return;
    }

    let mut loaded_3d = false;
    let mut loaded_ui = false;
    let mut loaded_sfx = false;
    let mut loaded_media = 0usize;
    let mut newest_dom: Option<String> = None;
    for f in files.iter().take(12) {
        let short_name = Path::new(&f.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&f.path);
        record_activity_ex(
            "watch",
            &f.domain,
            short_name.to_string(),
            true,
            0,
            engine.state.version,
        );
        if newest_dom.is_none() {
            set_live_focus("watch", &f.domain, &f.path, f.mtime_ms);
        }
        match f.domain.as_str() {
            "media" if loaded_media < 4 => {
                if load_media_file_live(&f.path, "LIVE: ") {
                    loaded_media += 1;
                    if newest_dom.is_none() {
                        newest_dom = Some("media".into());
                    }
                }
            }
            "3d" if !loaded_3d && !is_fragment_mforge(&f.path) => {
                if load_mforge_into_engine(engine, &f.path) {
                    loaded_3d = true;
                    if newest_dom.is_none() {
                        newest_dom = Some("3d".into());
                    }
                }
            }
            "ui" if !loaded_ui => {
                if load_uidsl_live(&f.path) {
                    loaded_ui = true;
                    if newest_dom.is_none() {
                        newest_dom = Some("ui".into());
                    }
                }
            }
            "sfx" if !loaded_sfx => {
                if load_sfx_or_wav_live(&f.path) {
                    loaded_sfx = true;
                    if newest_dom.is_none() {
                        newest_dom = Some("sfx".into());
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(dom) = newest_dom {
        bump_active_domain(&dom);
    }
}

pub(crate) fn recent_workspace_files_json() -> Vec<Value> {
    let now = now_ms();
    let Ok(w) = watcher().lock() else { return Vec::new() };
    w.recent_files
        .iter()
        .map(|f| {
            let age_s = now.saturating_sub(f.mtime_ms) / 1000;
            json!({
                "path": f.path,
                "domain": f.domain,
                "age_s": age_s,
                "bytes": f.bytes
            })
        })
        .collect()
}

pub(crate) fn live_projects_json() -> Vec<Value> {
    let (all_files, activities) = {
        let Ok(w) = watcher().lock() else { return Vec::new() };
        let mut list: Vec<RecentFileEntry> = w
            .seen_files
            .iter()
            .filter_map(|(path, &(mtime_ms, bytes))| {
                let dom = classify_file_ext(path)?;
                Some(RecentFileEntry {
                    path: path.clone(),
                    domain: dom.to_string(),
                    mtime_ms,
                    bytes,
                })
            })
            .collect();
        if list.is_empty() {
            list = w.recent_files.clone();
        }
        (list, w.project_activity.clone())
    };
    build_live_projects_cards(all_files, &activities)
}

pub(crate) fn library_items_json() -> (Vec<Value>, usize) {
    let all_files: Vec<RecentFileEntry> = {
        let Ok(w) = watcher().lock() else { return (Vec::new(), 0) };
        let mut list: Vec<RecentFileEntry> = w
            .seen_files
            .iter()
            .filter_map(|(path, &(mtime_ms, bytes))| {
                let dom = classify_file_ext(path)?;
                Some(RecentFileEntry {
                    path: path.clone(),
                    domain: dom.to_string(),
                    mtime_ms,
                    bytes,
                })
            })
            .collect();
        if list.is_empty() {
            list = w.recent_files.clone();
        }
        list
    };
    build_library_items(all_files)
}
