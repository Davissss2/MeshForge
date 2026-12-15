// Cross-Process Live Event Bus + Workspace File Watcher for MeshForge Studio
// Zero ports, zero sockets: bridges CLI runs (`meshforge render|batch|ui-dsl|sfx|exec`),
// separate MCP server processes, and direct file edits (.mforge/.uidsl/.sfx/.png/.gif/.wav)
// into MeshForge Studio in real time (~1.2s live sync).

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

fn bus_path() -> PathBuf {
    std::env::temp_dir().join("meshforge_studio_bus.jsonl")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn mtime_ms(p: &Path) -> Option<u64> {
    fs::metadata(p)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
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
    let p = bus_path();
    if let Ok(meta) = fs::metadata(&p) {
        if meta.len() > 65_536 {
            if let Ok(txt) = fs::read_to_string(&p) {
                let tail: Vec<&str> = txt.lines().rev().take(48).collect();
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
            if !a.starts_with('-') && input.is_none() && (a.ends_with(".mforge") || a.ends_with(".uidsl") || a.ends_with(".sfx") || a.ends_with(".json")) {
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

struct WatcherState {
    initialized: bool,
    last_poll: Option<Instant>,
    last_bus_ts: u64,
    seen_files: HashMap<String, (u64, u64)>,
    recent_files: Vec<RecentFileEntry>,
}

impl Default for WatcherState {
    fn default() -> Self {
        Self {
            initialized: false,
            last_poll: None,
            last_bus_ts: 0,
            seen_files: HashMap::new(),
            recent_files: Vec::new(),
        }
    }
}

fn watcher() -> &'static Mutex<WatcherState> {
    static W: OnceLock<Mutex<WatcherState>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(WatcherState::default()))
}

fn classify_file_ext(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mforge" => Some("3d"),
        "uidsl" => Some("ui"),
        "sfx" | "wav" => Some("sfx"),
        "png" | "gif" => Some("media"),
        _ => None,
    }
}

fn is_fragment_mforge(path: &str) -> bool {
    let fname = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        fname.as_str(),
        "materials.mforge" | "env.mforge" | "lighting.mforge" | "palette.mforge" | "common.mforge" | "shared.mforge" | "macros.mforge"
    )
}

fn project_key_for_path(rel_path: &str) -> String {
    let norm = rel_path.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() >= 2 && (parts[0] == "projects" || parts[0] == "exports" || parts[0] == "renders") {
        parts[1].to_string()
    } else if !parts.is_empty() && parts[0] == "examples" {
        "examples".to_string()
    } else {
        "workspace".to_string()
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
            let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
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

fn load_mforge_into_engine(engine: &mut SceneEngine, fpath: &str) -> bool {
    let p = resolve_workspace_path(fpath);
    let Ok(raw) = fs::read_to_string(&p) else { return false };
    let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)
        .unwrap_or(raw);
    let mut fresh = SceneEngine::empty();
    let rep = fresh.exec(&expanded);
    if !fresh.state.objects.is_empty() || !fresh.state.rigs.is_empty() || !fresh.state.emitters.is_empty() || !fresh.state.vfx_stacks.is_empty() {
        let next_ver = engine.state.version + 1;
        *engine = fresh;
        engine.state.version = next_ver;
        let _ = rep;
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
    record_live_ui("default", cw, ch, spec.layers.len(), spec.cards.len(), issues, Some(&raw), None, None);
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
        record_live_sfx(name, fpath, rep.duration_s, rep.peak_dbfs, rep.rms_dbfs, rep.ok, Some(&bytes), Some(&png), None);
        return true;
    }
    let Ok(raw) = fs::read_to_string(&p) else { return false };
    let Ok(parsed) = parse_sfx_dsl_with_base(&raw, p.parent(), &[]) else { return false };
    let mut buf = render_sfx_spec(&parsed.spec);
    let _ = autofix_sfx_buffer(&mut buf);
    let rep = audit_sfx_buffer(&buf);
    let wav = encode_wav(&buf, WavBitDepth::Pcm16);
    let png = render_spectrogram_png(&buf, 760, 340);
    record_live_sfx(&parsed.spec.name, fpath, rep.duration_s, rep.peak_dbfs, rep.rms_dbfs, rep.ok, Some(&wav), Some(&png), Some(&raw));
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

pub(crate) fn poll_external_activity(engine: &mut SceneEngine, force: bool) {
    let my_pid = std::process::id();
    let now = now_ms();
    let (should_scan, is_first, last_bus_ts) = {
        let Ok(mut w) = watcher().lock() else { return };
        if !force {
            if let Some(lp) = w.last_poll {
                if lp.elapsed() < Duration::from_millis(950) {
                    return;
                }
            }
        }
        w.last_poll = Some(Instant::now());
        let first = !w.initialized;
        w.initialized = true;
        (true, first, w.last_bus_ts)
    };
    if !should_scan {
        return;
    }

    // 1) Read cross-process event bus (CLI runs + other MCP servers)
    let mut newest_bus_ts = last_bus_ts;
    if let Ok(txt) = fs::read_to_string(bus_path()) {
        for line in txt.lines().rev().take(32).collect::<Vec<_>>().into_iter().rev() {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            let ts = v.get("ts_ms").and_then(|x| x.as_u64()).unwrap_or(0);
            let pid = v.get("pid").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            if ts <= last_bus_ts || pid == my_pid {
                continue;
            }
            if ts > newest_bus_ts {
                newest_bus_ts = ts;
            }
            // Ignore ancient bus events older than 15 min on initial boot
            if is_first && now.saturating_sub(ts) > 15 * 60 * 1000 {
                continue;
            }
            let src = v.get("source").and_then(|x| x.as_str()).unwrap_or("cli");
            let tool = v.get("tool").and_then(|x| x.as_str()).unwrap_or("cli");
            let dom = v.get("domain").and_then(|x| x.as_str()).unwrap_or("3d");
            let summary = v.get("summary").and_then(|x| x.as_str()).unwrap_or(tool);
            let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(true);
            let ms = v.get("ms").and_then(|x| x.as_u64()).unwrap_or(0);
            let inp = v.get("input").and_then(|x| x.as_str()).unwrap_or("");
            let outp = v.get("output").and_then(|x| x.as_str()).unwrap_or("");

            record_activity_ex(tool, dom, format!("[{}] {}", src.to_uppercase(), summary), ok, ms, engine.state.version);
            let focus_target = if !outp.is_empty() { outp } else if !inp.is_empty() { inp } else { summary };
            set_live_focus(src, dom, focus_target, ts);

            if !outp.is_empty() {
                let low = outp.to_ascii_lowercase();
                if low.ends_with(".png") || low.ends_with(".gif") {
                    let _ = load_media_file_live(outp, &format!("{}: ", src.to_uppercase()));
                } else if low.ends_with(".wav") {
                    let _ = load_sfx_or_wav_live(outp);
                }
            }
            if !inp.is_empty() {
                let low = inp.to_ascii_lowercase();
                if low.ends_with(".mforge") && !is_fragment_mforge(inp) {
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
    }

    // 2) Scan workspace (`projects/`, `examples/`, `renders/`, `exports/`, `out/` + root) for newly written/modified files
    let root = resolve_workspace_root();
    let mut found = Vec::new();
    for sub in ["projects", "examples", "renders", "exports", "out"] {
        collect_watched_files(&root, &root.join(sub), 4, &mut found);
    }
    collect_watched_files(&root, &root, 1, &mut found);
    found.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then_with(|| b.path.cmp(&a.path)));

    let mut changed: Vec<RecentFileEntry> = Vec::new();
    {
        let Ok(mut w) = watcher().lock() else { return };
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
        w.recent_files = found.iter().take(24).cloned().collect();
    }

    if is_first {
        // Auto-hydrate Studio on open with the active project's latest work (last 45 min)
        let recent_window_ms = 45 * 60 * 1000;
        let fresh_files: Vec<&RecentFileEntry> = found
            .iter()
            .filter(|f| now.saturating_sub(f.mtime_ms) <= recent_window_ms)
            .collect();
        if let Some(top) = fresh_files.first() {
            set_live_focus("watch", &top.domain, &top.path, top.mtime_ms);
        }
        // Load up to 6 newest renders/sheets into Live Media (oldest -> newest so latest is on top)
        let imgs: Vec<&RecentFileEntry> = fresh_files
            .iter()
            .copied()
            .filter(|f| f.domain == "media")
            .take(6)
            .collect();
        for img in imgs.into_iter().rev() {
            let _ = load_media_file_live(&img.path, "");
        }
        // Auto-load newest standalone .mforge if 3D scene is currently empty
        if engine.state.objects.is_empty() && engine.state.rigs.is_empty() {
            if let Some(mf) = fresh_files.iter().find(|f| f.domain == "3d" && !is_fragment_mforge(&f.path)) {
                if load_mforge_into_engine(engine, &mf.path) {
                    record_activity_ex("watch:3d", "3d", format!("Auto-loaded {}", mf.path), true, 0, engine.state.version);
                }
            }
        }
        // Auto-load newest .uidsl into UI 2D canvas
        if let Some(uf) = fresh_files.iter().find(|f| f.domain == "ui") {
            let _ = load_uidsl_live(&uf.path);
        }
        // Auto-load newest .wav/.sfx into SFX Audio
        if let Some(sf) = fresh_files.iter().find(|f| f.domain == "sfx") {
            let _ = load_sfx_or_wav_live(&sf.path);
        }
        return;
    }

    // Live incremental updates when another AI writes files in real time!
    // `changed` is already sorted newest -> oldest, so always load the NEWEST file per domain!
    let mut loaded_3d = false;
    let mut loaded_ui = false;
    let mut loaded_sfx = false;
    let mut loaded_media = 0usize;
    let mut newest_dom: Option<String> = None;
    for f in changed.iter().take(12) {
        let short_name = Path::new(&f.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&f.path);
        record_activity_ex("watch", &f.domain, short_name.to_string(), true, 0, engine.state.version);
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
    let _ = mtime_ms;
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
    let now = now_ms();
    let all_files: Vec<RecentFileEntry> = {
        let Ok(w) = watcher().lock() else { return Vec::new() };
        // Build from seen_files + recent_files so every active project has full file visibility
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

    let mut groups: HashMap<String, Vec<RecentFileEntry>> = HashMap::new();
    for f in all_files {
        let key = project_key_for_path(&f.path);
        groups.entry(key).or_default().push(f);
    }

    let mut cards: Vec<(u64, Value)> = Vec::new();
    for (proj, mut files) in groups {
        files.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then_with(|| b.path.cmp(&a.path)));
        let Some(top) = files.first() else { continue };
        let last_ms = top.mtime_ms;
        let age_s = now.saturating_sub(last_ms) / 1000;
        let status = if age_s <= 180 {
            "LIVE"
        } else if age_s <= 2400 {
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

        // Choose the most accurate live visual preview source for this project:
        // Prefer latest PNG/GIF if it is at least as fresh as the newest .mforge edit;
        // otherwise live-render the newest standalone .mforge (or .uidsl / .sfx) so edits show immediately!
        let (preview_source, preview_kind, preview_sig) = if let Some(img) = latest_image {
            let mforge_newer = latest_mforge.map(|m| last_ms > img.mtime_ms + 2500 && m.mtime_ms + 2500 > img.mtime_ms).unwrap_or(false)
                || (top.domain == "3d" && last_ms > img.mtime_ms + 2500 && latest_mforge.is_some());
            if mforge_newer {
                let m = latest_mforge.unwrap();
                (m.path.clone(), "3d", format!("{}:{}:{}", m.path, last_ms, m.bytes))
            } else {
                (img.path.clone(), "media", format!("{}:{}:{}", img.path, img.mtime_ms, img.bytes))
            }
        } else if let Some(m) = latest_mforge {
            (m.path.clone(), "3d", format!("{}:{}:{}", m.path, last_ms, m.bytes))
        } else if let Some(u) = latest_uidsl {
            (u.path.clone(), "ui", format!("{}:{}:{}", u.path, last_ms, u.bytes))
        } else if let Some(s) = latest_sfx {
            (s.path.clone(), "sfx", format!("{}:{}:{}", s.path, s.mtime_ms, s.bytes))
        } else {
            (top.path.clone(), top.domain.as_str(), format!("{}:{}:{}", top.path, top.mtime_ms, top.bytes))
        };

        let recent_events: Vec<Value> = files
            .iter()
            .take(4)
            .map(|f| {
                let short = Path::new(&f.path).file_name().and_then(|s| s.to_str()).unwrap_or(&f.path);
                json!({
                    "path": f.path,
                    "name": short,
                    "domain": f.domain,
                    "age_s": now.saturating_sub(f.mtime_ms) / 1000
                })
            })
            .collect();

        cards.push((
            last_ms,
            json!({
                "id": proj,
                "status": status,
                "age_s": age_s,
                "latest_file": top.path,
                "latest_domain": top.domain,
                "latest_mforge": latest_mforge.map(|f| f.path.as_str()).unwrap_or(""),
                "latest_image": latest_image.map(|f| f.path.as_str()).unwrap_or(""),
                "latest_uidsl": latest_uidsl.map(|f| f.path.as_str()).unwrap_or(""),
                "latest_sfx": latest_sfx.map(|f| f.path.as_str()).unwrap_or(""),
                "preview_source": preview_source,
                "preview_kind": preview_kind,
                "preview_sig": preview_sig,
                "file_count": files.len(),
                "recent": recent_events
            }),
        ));
    }

    cards.sort_by(|a, b| b.0.cmp(&a.0));
    cards.into_iter().take(8).map(|(_, v)| v).collect()
}

pub(crate) fn render_project_preview_cached(source: &str, sig: &str) -> Result<Value, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if !sig.is_empty() {
        if let Ok(g) = cache.lock() {
            if let Some(hit) = g.get(sig) {
                return Ok(hit.clone());
            }
        }
    }

    let p = resolve_workspace_path(source);
    let low = source.to_ascii_lowercase();
    let result = if low.ends_with(".png") || low.ends_with(".gif") {
        let bytes = fs::read(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let mime = if low.ends_with(".gif") { "image/gif" } else { "image/png" };
        json!({
            "ok": true,
            "kind": "media",
            "source": source,
            "meta": format!("{} · {} KB", mime.trim_start_matches("image/").to_uppercase(), (bytes.len() + 512) / 1024),
            "data_url": format!("data:{};base64,{}", mime, crate::ui_maker::encode_base64(&bytes))
        })
    } else if low.ends_with(".mforge") {
        let raw = fs::read_to_string(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)
            .unwrap_or(raw);
        let mut tmp = SceneEngine::empty();
        let _ = tmp.exec(&expanded);
        let objs = tmp.state.objects.iter().filter(|o| o.visible && !o.is_ref).count();
        let rigs = tmp.state.rigs.len();
        let vfx = tmp.state.emitters.len() + tmp.state.vfx_stacks.len();
        let png = if objs == 0 && rigs > 0 {
            crate::render::render_aov_png_ex(&tmp, 480, 326, crate::render::AovMode::Skeleton, None)
        } else {
            crate::render::render_png_ex(&tmp, 480, 326, 192, 512)
        };
        json!({
            "ok": true,
            "kind": "3d",
            "source": source,
            "meta": format!("Live CPU PBR · {} objs · {} rigs · {} vfx", objs, rigs, vfx),
            "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&png))
        })
    } else if low.ends_with(".uidsl") {
        let raw = fs::read_to_string(&p).map_err(|e| format!("Read failed '{}': {}", source, e))?;
        let mut spec = build_ui_from_dsl("").0;
        let _ = exec_ui_dsl(&mut spec, &raw);
        let png = crate::ui_maker::render_ui_grid_png(&spec);
        let (cw, ch) = compute_ui_dimensions(&spec);
        json!({
            "ok": true,
            "kind": "ui",
            "source": source,
            "meta": format!("UI {}x{} · {} layers", cw, ch, spec.layers.len()),
            "data_url": format!("data:image/png;base64,{}", crate::ui_maker::encode_base64(&png))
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
        let png = render_spectrogram_png(&buf, 520, 260);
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

    if !sig.is_empty() {
        if let Ok(mut g) = cache.lock() {
            if g.len() >= 24 {
                g.clear();
            }
            g.insert(sig.to_string(), result.clone());
        }
    }
    Ok(result)
}
